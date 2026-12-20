//! On-demand runtime voxel sculpting backed by [`std::sync::LazyLock`].
//!
//! Every model is painted into one transient scratch grid by shape primitives,
//! trimmed to its occupied bounds and packed tightly into a single sparse
//! level on first access. This eliminates megabytes of zero-padded `.rodata`
//! from binaries and WebAssembly while keeping steady-state lookups O(1) and
//! allocation-free.
//!
//! Shape primitives take half-cell units: cell `(x, y, z)` spans `[x, x+1)` on
//! each axis and its centre is `(2x+1, 2y+1, 2z+1)`, so doubling lets a centre
//! or radius sit between two cells. Scratch axes: `x` runs right, `y` runs from
//! the front (`y = 0`, where faces look) to the back, and `z` is the layer
//! index with `0` on the ground. The stage's own `y` grows toward the camera,
//! so [`bake_runtime`] mirrors the rows on the way out.

use mirui::types::Fixed;
use mirui_sprite_stack::{PreparedSpriteStack, SparseLevel, StackSample};

use super::palette::{
    ACCENT, ACCENT_HI, BODY, BODY_HI, BODY_LO, EMBER, EYE, GLOW, INK, PUPIL, RIM_OFFSET,
    SHADE_OFFSET, SLOTS, STEEL, STEEL_LO, TRIM, TRIM_HI, dark_bank, light_bank, outline_color,
};

/// Marks an empty cell. Palette slots stay below this value.
pub(super) const EMPTY: u8 = 0xff;
/// How far a painted face reaches into the surface behind it.
const FACE_DEPTH: i32 = 3;
/// Scratch extent. Trimmed regular models stay within 64x64x32.
pub(super) const W: usize = 56;
pub(super) const D: usize = 56;
pub(super) const H: usize = 32;
pub(super) type Scratch = [[[u8; W]; D]; H];

/// Tall boss scratch height (`60 <= 64`) so bosses sculpt at full towering 3D
/// stature without horizontal pancake squashing.
pub(super) const BH: usize = 60;
pub(super) type BossScratch = [[[u8; W]; D]; BH];

/// Grid centre on the X and Y axes, in half-cells.
pub(super) const CX: i32 = W as i32;
pub(super) const CY: i32 = D as i32;

/// Heap-allocated blank tall boss grid (avoids placing 184 KiB on the WASM stack).
pub(super) fn boss_blank() -> Box<BossScratch> {
    vec![[[EMPTY; W]; D]; BH]
        .into_boxed_slice()
        .try_into()
        .expect("boss scratch height")
}

const fn min(a: i32, b: i32) -> i32 {
    if a < b { a } else { b }
}

const fn max(a: i32, b: i32) -> i32 {
    if a > b { a } else { b }
}

const fn clamp_i(v: i32, lo: i32, hi: i32) -> i32 {
    if v < lo {
        lo
    } else if v > hi {
        hi
    } else {
        v
    }
}

/// Half-cell coordinate to the cell that contains it.
pub(super) const fn cell(v: i32) -> i32 {
    if v >= 0 { v / 2 } else { (v - 1) / 2 }
}

pub(super) const fn blank() -> Scratch {
    [[[EMPTY; W]; D]; H]
}

const fn inside<const GH: usize>(x: i32, y: i32, z: i32) -> bool {
    x >= 0 && y >= 0 && z >= 0 && (x as usize) < W && (y as usize) < D && (z as usize) < GH
}

pub(super) const fn get<const GW: usize, const GD: usize, const GH: usize>(
    g: &[[[u8; GW]; GD]; GH],
    x: i32,
    y: i32,
    z: i32,
) -> u8 {
    if x >= 0 && y >= 0 && z >= 0 && (x as usize) < GW && (y as usize) < GD && (z as usize) < GH {
        g[z as usize][y as usize][x as usize]
    } else {
        EMPTY
    }
}

/// Writes a cell, replacing whatever was there.
pub(super) const fn put<const GH: usize>(
    g: &mut [[[u8; W]; D]; GH],
    x: i32,
    y: i32,
    z: i32,
    col: u8,
) {
    if inside::<GH>(x, y, z) {
        g[z as usize][y as usize][x as usize] = col;
    }
}

/// Inclusive cell box.
#[inline(never)]
pub(super) const fn block<const GH: usize>(
    g: &mut [[[u8; W]; D]; GH],
    lo: [i32; 3],
    hi: [i32; 3],
    col: u8,
) {
    let mut z = lo[2];
    while z <= hi[2] {
        let mut y = lo[1];
        while y <= hi[1] {
            let mut x = lo[0];
            while x <= hi[0] {
                put(g, x, y, z, col);
                x += 1;
            }
            y += 1;
        }
        z += 1;
    }
}

/// Clears an inclusive cell box.
#[inline(never)]
pub(super) const fn carve<const GH: usize>(g: &mut [[[u8; W]; D]; GH], lo: [i32; 3], hi: [i32; 3]) {
    block(g, lo, hi, EMPTY);
}

/// Normalised superellipse test: `(dx/rx)^p + (dy/ry)^p + (dz/rz)^p <= 1`.
const fn fits(dx: i32, rx: i32, dy: i32, ry: i32, dz: i32, rz: i32, power: i32) -> bool {
    // Normalise to 1/1024 and clamp: anything past twice the radius is outside
    // anyway, and the clamp keeps the fourth power inside i64.
    let nx = clamp_i(dx * 1024 / rx, -2048, 2048) as i64;
    let ny = clamp_i(dy * 1024 / ry, -2048, 2048) as i64;
    let nz = clamp_i(dz * 1024 / rz, -2048, 2048) as i64;
    if power <= 2 {
        nx * nx + ny * ny + nz * nz <= 1024 * 1024
    } else {
        let (ax, ay, az) = (nx * nx, ny * ny, nz * nz);
        ax * ax + ay * ay + az * az <= 1024 * 1024 * 1024 * 1024
    }
}

/// Blob limited to layers `z0..=z1`. `power` is 2 for an ellipsoid and 4 for a
/// rounded box; `taper` is the percentage the horizontal radii grow per radius
/// of height below the centre (negative narrows the base).
// The parameters are the shape itself: centre, radii, roundness, taper, layer
// range and colour.
#[allow(clippy::too_many_arguments)]
#[inline(never)]
pub(super) const fn blob_z<const GH: usize>(
    g: &mut [[[u8; W]; D]; GH],
    c: [i32; 3],
    r: [i32; 3],
    power: i32,
    taper: i32,
    z0: i32,
    z1: i32,
    col: u8,
) {
    let mut z = max(z0, 0);
    while z <= min(z1, GH as i32 - 1) {
        let dz = 2 * z + 1 - c[2];
        let k = 100 + taper * (c[2] - (2 * z + 1)) / r[2];
        let rx = r[0] * k / 100;
        let ry = r[1] * k / 100;
        if rx > 0 && ry > 0 {
            let mut y = max(cell(c[1] - ry), 0);
            while y <= min(cell(c[1] + ry), D as i32 - 1) {
                let dy = 2 * y + 1 - c[1];
                let mut x = max(cell(c[0] - rx), 0);
                while x <= min(cell(c[0] + rx), W as i32 - 1) {
                    let dx = 2 * x + 1 - c[0];
                    if fits(dx, rx, dy, ry, dz, r[2], power) {
                        g[z as usize][y as usize][x as usize] = col;
                    }
                    x += 1;
                }
                y += 1;
            }
        }
        z += 1;
    }
}

/// Ellipsoid (`power == 2`) or rounded box (`power == 4`).
#[inline(never)]
pub(super) const fn blob<const GH: usize>(
    g: &mut [[[u8; W]; D]; GH],
    c: [i32; 3],
    r: [i32; 3],
    power: i32,
    col: u8,
) {
    blob_z(g, c, r, power, 0, 0, GH as i32 - 1, col);
}

/// Vertical elliptical annulus from layer `z0` to `z1`. Radii are `[x, y]`
/// half-cells; a non-positive inner radius fills the whole ellipse.
#[inline(never)]
pub(super) const fn ring<const GH: usize>(
    g: &mut [[[u8; W]; D]; GH],
    c: [i32; 2],
    r_in: [i32; 2],
    r_out: [i32; 2],
    z0: i32,
    z1: i32,
    col: u8,
) {
    let mut z = max(z0, 0);
    while z <= min(z1, GH as i32 - 1) {
        let mut y = max(cell(c[1] - r_out[1]), 0);
        while y <= min(cell(c[1] + r_out[1]), D as i32 - 1) {
            let dy = 2 * y + 1 - c[1];
            let mut x = max(cell(c[0] - r_out[0]), 0);
            while x <= min(cell(c[0] + r_out[0]), W as i32 - 1) {
                let dx = 2 * x + 1 - c[0];
                let ox = (dx * 1024 / r_out[0]) as i64;
                let oy = (dy * 1024 / r_out[1]) as i64;
                if ox * ox + oy * oy <= 1024 * 1024 {
                    let hole = if r_in[0] <= 0 || r_in[1] <= 0 {
                        false
                    } else {
                        let ix = (dx * 1024 / r_in[0]) as i64;
                        let iy = (dy * 1024 / r_in[1]) as i64;
                        ix * ix + iy * iy > 1024 * 1024
                    };
                    if !hole {
                        g[z as usize][y as usize][x as usize] = col;
                    }
                }
                x += 1;
            }
            y += 1;
        }
        z += 1;
    }
}

/// Cylinder along `axis` (0 = x, 1 = y, 2 = z) spanning cells `lo..=hi`.
/// `c` holds the centre on the two remaining axes in ascending order.
#[inline(never)]
pub(super) const fn cyl<const GH: usize>(
    g: &mut [[[u8; W]; D]; GH],
    axis: usize,
    c: [i32; 2],
    r: i32,
    lo: i32,
    hi: i32,
    col: u8,
) {
    let mut z = 0;
    while z < GH as i32 {
        let mut y = 0;
        while y < D as i32 {
            let mut x = 0;
            while x < W as i32 {
                let along = match axis {
                    0 => x,
                    1 => y,
                    _ => z,
                };
                if along >= lo && along <= hi {
                    let (a, b) = match axis {
                        0 => (2 * y + 1 - c[0], 2 * z + 1 - c[1]),
                        1 => (2 * x + 1 - c[0], 2 * z + 1 - c[1]),
                        _ => (2 * x + 1 - c[0], 2 * y + 1 - c[1]),
                    };
                    if a * a + b * b <= r * r {
                        g[z as usize][y as usize][x as usize] = col;
                    }
                }
                x += 1;
            }
            y += 1;
        }
        z += 1;
    }
}

/// Vertical cone frustum: radii `r0` at layer `z0` growing to `r1` at `z1`.
#[inline(never)]
pub(super) const fn cone<const GH: usize>(
    g: &mut [[[u8; W]; D]; GH],
    c: [i32; 2],
    r0: [i32; 2],
    r1: [i32; 2],
    z0: i32,
    z1: i32,
    col: u8,
) {
    let span = max(z1 - z0, 1);
    let mut z = max(z0, 0);
    while z <= min(z1, GH as i32 - 1) {
        let t = z - z0;
        let r = [
            r0[0] + (r1[0] - r0[0]) * t / span,
            r0[1] + (r1[1] - r0[1]) * t / span,
        ];
        if r[0] > 0 && r[1] > 0 {
            ring(g, c, [0, 0], r, z, z, col);
        }
        z += 1;
    }
}

/// Capsule from `a` to `b` with radius `r`, all in half-cells.
#[inline(never)]
pub(super) const fn limb<const GH: usize>(
    g: &mut [[[u8; W]; D]; GH],
    a: [i32; 3],
    b: [i32; 3],
    r: i32,
    col: u8,
) {
    let ab = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let den =
        ab[0] as i64 * ab[0] as i64 + ab[1] as i64 * ab[1] as i64 + ab[2] as i64 * ab[2] as i64;
    let mut z = max(cell(min(a[2], b[2]) - r), 0);
    while z <= min(cell(max(a[2], b[2]) + r), GH as i32 - 1) {
        let mut y = max(cell(min(a[1], b[1]) - r), 0);
        while y <= min(cell(max(a[1], b[1]) + r), D as i32 - 1) {
            let mut x = max(cell(min(a[0], b[0]) - r), 0);
            while x <= min(cell(max(a[0], b[0]) + r), W as i32 - 1) {
                let ap = [2 * x + 1 - a[0], 2 * y + 1 - a[1], 2 * z + 1 - a[2]];
                let num = ap[0] as i64 * ab[0] as i64
                    + ap[1] as i64 * ab[1] as i64
                    + ap[2] as i64 * ab[2] as i64;
                let t = if den == 0 || num <= 0 {
                    0
                } else if num >= den {
                    1024
                } else {
                    (num * 1024 / den) as i32
                };
                let mut d2 = 0i64;
                let mut i = 0;
                while i < 3 {
                    let q = ap[i] as i64 - ab[i] as i64 * t as i64 / 1024;
                    d2 += q * q;
                    i += 1;
                }
                if d2 <= r as i64 * r as i64 {
                    g[z as usize][y as usize][x as usize] = col;
                }
                x += 1;
            }
            y += 1;
        }
        z += 1;
    }
}

/// Recolours `from` cells by height: layers at or above `hi` become `to_hi`,
/// layers at or below `lo` become `to_lo`. Reads as a soft top light.
#[inline(never)]
pub(super) const fn bands<const GH: usize>(
    g: &mut [[[u8; W]; D]; GH],
    from: u8,
    to_hi: u8,
    to_lo: u8,
    hi: i32,
    lo: i32,
) {
    let mut z = 0;
    while z < GH as i32 {
        let to = if z >= hi {
            to_hi
        } else if z <= lo {
            to_lo
        } else {
            from
        };
        if to != from {
            let mut y = 0;
            while y < D {
                let mut x = 0;
                while x < W {
                    if g[z as usize][y][x] == from {
                        g[z as usize][y][x] = to;
                    }
                    x += 1;
                }
                y += 1;
            }
        }
        z += 1;
    }
}

/// Highest occupied layer of an `(x, y)` column, or `-1`.
pub(super) const fn top_of<const GH: usize>(g: &[[[u8; W]; D]; GH], x: i32, y: i32) -> i32 {
    if x < 0 || y < 0 || (x as usize) >= W || (y as usize) >= D {
        return -1;
    }
    let mut z = GH as i32 - 1;
    while z >= 0 {
        if g[z as usize][y as usize][x as usize] != EMPTY {
            return z;
        }
        z -= 1;
    }
    -1
}

/// Frontmost occupied cell of an `(x, z)` column, or `-1`.
pub(super) const fn front_of<const GH: usize>(g: &[[[u8; W]; D]; GH], x: i32, z: i32) -> i32 {
    if x < 0 || z < 0 || (x as usize) >= W || (z as usize) >= GH {
        return -1;
    }
    let mut y = 0;
    while y < D as i32 {
        if g[z as usize][y as usize][x as usize] != EMPTY {
            return y;
        }
        y += 1;
    }
    -1
}

/// Backmost occupied cell of an `(x, z)` column, or `-1`.
pub(super) const fn back_of<const GH: usize>(g: &[[[u8; W]; D]; GH], x: i32, z: i32) -> i32 {
    if x < 0 || z < 0 || (x as usize) >= W || (z as usize) >= GH {
        return -1;
    }
    let mut y = D as i32 - 1;
    while y >= 0 {
        if g[z as usize][y as usize][x as usize] != EMPTY {
            return y;
        }
        y -= 1;
    }
    -1
}

/// Paints the front of every `(x, z)` column in the rectangle: `bulge` cells in
/// front of the surface and `FACE_DEPTH` cells into it. The depth matters on a
/// receding wall, where one layer's face would otherwise leave a gap of body
/// colour before the next layer's.
#[inline(never)]
pub(super) const fn paint_front<const GH: usize>(
    g: &mut [[[u8; W]; D]; GH],
    x0: i32,
    x1: i32,
    z0: i32,
    z1: i32,
    bulge: i32,
    col: u8,
) {
    let mut z = z0;
    while z <= z1 {
        let mut x = x0;
        while x <= x1 {
            let y = front_of(g, x, z);
            if y >= 0 {
                let mut k = -bulge;
                while k <= FACE_DEPTH {
                    put(g, x, y + k, z, col);
                    k += 1;
                }
            }
            x += 1;
        }
        z += 1;
    }
}

/// Front row of a flat plate over the rectangle, `bulge` cells in front of the
/// nearest surface point. Returns `-1` when the rectangle has no surface. Pass
/// the result to [`paint_at`] so every part of one face shares a plane: a brow
/// painted on its own plane would sit behind the eye and leave the eye's top
/// face showing.
pub(super) const fn face_plane<const GH: usize>(
    g: &[[[u8; W]; D]; GH],
    x0: i32,
    x1: i32,
    z0: i32,
    z1: i32,
    bulge: i32,
) -> i32 {
    let mut nearest = D as i32;
    let mut z = z0;
    while z <= z1 {
        let mut x = x0;
        while x <= x1 {
            let y = front_of(g, x, z);
            if y >= 0 && y < nearest {
                nearest = y;
            }
            x += 1;
        }
        z += 1;
    }
    if nearest >= D as i32 {
        -1
    } else {
        nearest - bulge
    }
}

/// Paints a flat plate at `plane` across the rectangle, filling back into the
/// wall so a receding surface leaves no gap behind the plate.
#[inline(never)]
pub(super) const fn paint_at<const GH: usize>(
    g: &mut [[[u8; W]; D]; GH],
    x0: i32,
    x1: i32,
    z0: i32,
    z1: i32,
    plane: i32,
    col: u8,
) {
    if plane < 0 {
        return;
    }
    let mut z = z0;
    while z <= z1 {
        let mut x = x0;
        while x <= x1 {
            let y = front_of(g, x, z);
            if y >= 0 {
                let mut k = plane;
                while k <= y + FACE_DEPTH {
                    put(g, x, k, z, col);
                    k += 1;
                }
            }
            x += 1;
        }
        z += 1;
    }
}

/// [`paint_at`] on a plane of its own, for details that do not share a face.
#[inline(never)]
pub(super) const fn paint_plate<const GH: usize>(
    g: &mut [[[u8; W]; D]; GH],
    x0: i32,
    x1: i32,
    z0: i32,
    z1: i32,
    bulge: i32,
    col: u8,
) {
    let plane = face_plane(g, x0, x1, z0, z1, bulge);
    paint_at(g, x0, x1, z0, z1, plane, col);
}

/// Two eyes on the front wall: `w` x `h` white plates `dx` cells either side of
/// the centre line, each with a pupil in its lower inner corner. The white
/// above and outside the pupil is what makes an eye read at gameplay scale.
/// Returns the shared face plane for [`brow`].
#[inline(never)]
pub(super) const fn eyes<const GH: usize>(
    g: &mut [[[u8; W]; D]; GH],
    z: i32,
    dx: i32,
    w: i32,
    h: i32,
    bulge: i32,
) -> i32 {
    let mid = W as i32 / 2;
    let plane = face_plane(g, mid - dx - w, mid + dx + w - 1, z, z + h - 1, bulge);
    let pw = if w > 2 { 2 } else { 1 };
    let ph = if h > 2 { 2 } else { 1 };
    let mut side = -1;
    while side <= 1 {
        let x0 = if side < 0 { mid - dx - w } else { mid + dx };
        paint_at(g, x0, x0 + w - 1, z, z + h - 1, plane, EYE);
        let px = if side < 0 { x0 + w - pw } else { x0 };
        paint_at(g, px, px + pw - 1, z, z + ph - 1, plane, PUPIL);
        side += 2;
    }
    plane
}

/// Angry brows: a plate over each eye whose inner end drops one cell into the
/// top of the eye. `plane` comes from [`eyes`], so the brow covers the eye's
/// top face instead of sitting behind it.
#[inline(never)]
pub(super) const fn brow<const GH: usize>(
    g: &mut [[[u8; W]; D]; GH],
    z: i32,
    dx: i32,
    w: i32,
    col: u8,
    plane: i32,
) {
    let mid = W as i32 / 2;
    let mut side = -1;
    while side <= 1 {
        let x0 = if side < 0 { mid - dx - w } else { mid + dx };
        paint_at(g, x0, x0 + w - 1, z, z, plane, col);
        let inner = if side < 0 { x0 + w - 1 } else { x0 };
        paint_at(g, inner, inner, z - 1, z - 1, plane, col);
        side += 2;
    }
}

/// Paints the back of every `(x, z)` column in the rectangle: `bulge` cells
/// behind the surface and `FACE_DEPTH` cells into it.
#[inline(never)]
pub(super) const fn paint_back<const GH: usize>(
    g: &mut [[[u8; W]; D]; GH],
    x0: i32,
    x1: i32,
    z0: i32,
    z1: i32,
    bulge: i32,
    col: u8,
) {
    let mut z = z0;
    while z <= z1 {
        let mut x = x0;
        while x <= x1 {
            let y = back_of(g, x, z);
            if y >= 0 {
                let mut k = -FACE_DEPTH;
                while k <= bulge {
                    put(g, x, y + k, z, col);
                    k += 1;
                }
            }
            x += 1;
        }
        z += 1;
    }
}

/// Paints the topmost `depth + 1` occupied cells of every `(x, y)` column in
/// the rectangle.
#[inline(never)]
pub(super) const fn paint_top<const GH: usize>(
    g: &mut [[[u8; W]; D]; GH],
    x0: i32,
    x1: i32,
    y0: i32,
    y1: i32,
    depth: i32,
    col: u8,
) {
    let mut y = y0;
    while y <= y1 {
        let mut x = x0;
        while x <= x1 {
            let t = top_of(g, x, y);
            if t >= 0 {
                let mut k = 0;
                while k <= depth {
                    put(g, x, y, t - k, col);
                    k += 1;
                }
            }
            x += 1;
        }
        y += 1;
    }
}

/// Materials that emit light or carry facial ink and must never be dimmed.
const fn preserve_slot(col: u8) -> bool {
    col == EYE || col == PUPIL || col == INK || col == GLOW || col == EMBER
}

/// One step lighter for a material that has a warm sunlit highlight tone.
const fn roof_tone(col: u8) -> u8 {
    match col {
        BODY_LO => BODY,
        BODY => BODY_HI,
        TRIM => TRIM_HI,
        ACCENT => ACCENT_HI,
        STEEL_LO => STEEL,
        other => other,
    }
}

/// Cool indigo-shifted sky shadow across EVERY non-emissive material (`16..32`).
const fn shade_tone(col: u8) -> u8 {
    if col < SHADE_OFFSET && !preserve_slot(col) {
        col + SHADE_OFFSET
    } else {
        col
    }
}

/// Deep hue-carrying pixel silhouette rim / ground-contact AO (`32..48`).
const fn rim_tone(col: u8) -> u8 {
    if col < SHADE_OFFSET && !preserve_slot(col) {
        col + RIM_OFFSET
    } else {
        col
    }
}

/// Bakes studio-grade 3-tier pixel-art lighting & silhouette separation into
/// every compiled 3D voxel model at zero runtime cost:
///
/// - **Sunlit Roofs & Risers (`0..16` promoted via `roof_tone`)**: exposed tops
///   and front stair risers catch warm overhead key light.
/// - **Full-Material Cool Sky Shadows (`16..32`)**: right- and rear-facing walls
///   plus front walls tucked under overhanging brims/hats shift into cool
///   indigo-tinted shadow across EVERY material (`BODY`, `TRIM`, `ACCENT`,
///   `STEEL`, `BONE`, `GOLD`).
/// - **Deep Hue-Carrying Silhouette Rims & Ground AO (`32..48`)**: ground-contact
///   perimeters (`z == 0`), underside overhangs/chins (`!below`), and outer
///   back-right vertical silhouette contours receive a crisp dark pixel rim so
///   pale characters and props never float or blend into bright tiles.
#[inline(never)]
fn roof_in_place<const GW: usize, const GD: usize, const GH: usize>(g: &mut [[[u8; GW]; GD]; GH]) {
    // Every neighbour test only checks occupancy (`!= EMPTY`), and tone mapping
    // never converts an occupied cell to `EMPTY`, so mutating in place produces
    // bit-for-bit identical output without cloning the scratch grid.
    let mut y = 0;
    while y < GD as i32 {
        let mut x = 0;
        while x < GW as i32 {
            let mut z = 0;
            while z < GH as i32 {
                let col = get(g, x, y, z);
                if col != EMPTY && !preserve_slot(col) {
                    let above = get(g, x, y, z + 1) != EMPTY;
                    let below = z > 0 && get(g, x, y, z - 1) != EMPTY;
                    let nx_m = get(g, x - 1, y, z) != EMPTY;
                    let nx_p = get(g, x + 1, y, z) != EMPTY;
                    let ny_m = get(g, x, y - 1, z) != EMPTY;
                    let ny_p = get(g, x, y + 1, z) != EMPTY;
                    let is_perimeter = !nx_m || !nx_p || !ny_m || !ny_p;
                    let riser = ny_m && get(g, x, y - 1, z + 1) == EMPTY;
                    let under_brim = !ny_m && get(g, x, y - 1, z + 1) != EMPTY;

                    if !above {
                        // Exposed column top: always lit brighter than shaded walls.
                        g[z as usize][y as usize][x as usize] = roof_tone(col);
                    } else if z == 0 && is_perimeter {
                        // Ground-contact perimeter foot rim: anchors actor firmly to floor.
                        g[z as usize][y as usize][x as usize] = rim_tone(col);
                    } else if !below && z > 0 {
                        // Underside overhang / chin / collar crease: crisp separation line.
                        g[z as usize][y as usize][x as usize] = rim_tone(col);
                    } else if ((!nx_p && !ny_p) || (!nx_p && z <= 2) || (!ny_p && z <= 1))
                        && (nx_m || ny_m)
                        && ny_m
                    {
                        // Outer back-right silhouette contour & lower shaded skirt
                        // (guarded by `ny_m` so front faces stay crisp & legible).
                        g[z as usize][y as usize][x as usize] = rim_tone(col);
                    } else if (!nx_p && nx_m) || (!ny_p && ny_m) || under_brim {
                        // Right flank, rear flank, or front face shadowed under a brim.
                        g[z as usize][y as usize][x as usize] = shade_tone(col);
                    } else if riser {
                        // Front-facing stair riser catches warm overhead bounce.
                        g[z as usize][y as usize][x as usize] = roof_tone(col);
                    } else if !nx_m && !ny_m && z <= 1 && (nx_p || ny_p) {
                        // Front-left ankle bevel bridges smoothly into the dark base rim.
                        g[z as usize][y as usize][x as usize] = shade_tone(col);
                    }
                }
                z += 1;
            }
            x += 1;
        }
        y += 1;
    }
}

/// Heap-allocated nearest-neighbour resample of trimmed region `b` into an
/// `OW × OD × OH` grid, centred like the source. Allocates directly on the heap
/// so tall boss grids (`OH` up to `60`) never pressure the WASM call stack.
#[inline(never)]
pub(super) fn resample_boxed<
    const SW: usize,
    const SD: usize,
    const SH: usize,
    const OW: usize,
    const OD: usize,
    const OH: usize,
>(
    g: &[[[u8; SW]; SD]; SH],
    b: [i32; 6],
) -> Box<[[[u8; OW]; OD]; OH]> {
    let (sw, sd, sh) = (b[3] - b[0] + 1, b[4] - b[1] + 1, b[5] - b[2] + 1);
    let mut out: Box<[[[u8; OW]; OD]; OH]> = vec![[[EMPTY; OW]; OD]; OH]
        .into_boxed_slice()
        .try_into()
        .expect("resampled grid height");
    let mut z = 0;
    while z < OH as i32 {
        let sz = b[2] + z * sh / OH as i32;
        let mut y = 0;
        while y < OD as i32 {
            let sy = b[1] + y * sd / OD as i32;
            let mut x = 0;
            while x < OW as i32 {
                let sx = b[0] + x * sw / OW as i32;
                out[z as usize][y as usize][x as usize] = g[sz as usize][sy as usize][sx as usize];
                x += 1;
            }
            y += 1;
        }
        z += 1;
    }
    out
}

/// Nearest-neighbour resample of the trimmed region `b` into an `OW` x `OD` x
/// `OH` grid, centred like the source.
#[inline(never)]
#[allow(dead_code)]
pub(super) const fn resample<
    const SW: usize,
    const SD: usize,
    const SH: usize,
    const OW: usize,
    const OD: usize,
    const OH: usize,
>(
    g: &[[[u8; SW]; SD]; SH],
    b: [i32; 6],
) -> [[[u8; OW]; OD]; OH] {
    let (sw, sd, sh) = (b[3] - b[0] + 1, b[4] - b[1] + 1, b[5] - b[2] + 1);
    let mut out = [[[EMPTY; OW]; OD]; OH];
    let mut z = 0;
    while z < OH as i32 {
        let sz = b[2] + z * sh / OH as i32;
        let mut y = 0;
        while y < OD as i32 {
            let sy = b[1] + y * sd / OD as i32;
            let mut x = 0;
            while x < OW as i32 {
                let sx = b[0] + x * sw / OW as i32;
                out[z as usize][y as usize][x as usize] = g[sz as usize][sy as usize][sx as usize];
                x += 1;
            }
            y += 1;
        }
        z += 1;
    }
    out
}

/// Region `[x0, y0, z0, x1, y1, z1]` containing only occupied cells, trimmed
/// tightly on all six sides (used for detached articulated rig sub-parts).
pub(super) const fn trim_bounds<const GW: usize, const GD: usize, const GH: usize>(
    g: &[[[u8; GW]; GD]; GH],
) -> [i32; 6] {
    let mut x0 = GW as i32;
    let mut y0 = GD as i32;
    let mut z0 = GH as i32;
    let mut x1 = -1i32;
    let mut y1 = -1i32;
    let mut z1 = -1i32;
    let mut z = 0;
    while z < GH as i32 {
        let mut y = 0;
        while y < GD as i32 {
            let mut x = 0;
            while x < GW as i32 {
                if g[z as usize][y as usize][x as usize] != EMPTY {
                    if x < x0 {
                        x0 = x;
                    }
                    if x > x1 {
                        x1 = x;
                    }
                    if y < y0 {
                        y0 = y;
                    }
                    if y > y1 {
                        y1 = y;
                    }
                    if z < z0 {
                        z0 = z;
                    }
                    if z > z1 {
                        z1 = z;
                    }
                }
                x += 1;
            }
            y += 1;
        }
        z += 1;
    }
    assert!(z1 >= 0, "empty voxel part");
    [x0, y0, z0, x1, y1, z1]
}

/// Region `[x0, y0, z0, x1, y1, z1]` to bake: the occupied cells plus the
/// mirror padding that keeps the extent centred on the sculpt centre, so the
/// stack pivot lands on the actor position even when a horn or a tail sticks
/// out on one side. Layers start at the ground.
pub(super) const fn window<const GW: usize, const GD: usize, const GH: usize>(
    g: &[[[u8; GW]; GD]; GH],
) -> [i32; 6] {
    let mid_x = GW as i32 / 2;
    let mid_y = GD as i32 / 2;
    let mut half_x = 0;
    let mut half_y = 0;
    let mut top = -1;
    let mut z = 0;
    while z < GH as i32 {
        let mut y = 0;
        while y < GD as i32 {
            let mut x = 0;
            while x < GW as i32 {
                if g[z as usize][y as usize][x as usize] != EMPTY {
                    half_x = max(half_x, if x >= mid_x { x - mid_x + 1 } else { mid_x - x });
                    half_y = max(half_y, if y >= mid_y { y - mid_y + 1 } else { mid_y - y });
                    top = max(top, z);
                }
                x += 1;
            }
            y += 1;
        }
        z += 1;
    }
    assert!(top >= 0, "empty voxel model");
    [
        mid_x - half_x,
        mid_y - half_y,
        0,
        mid_x - 1 + half_x,
        mid_y - 1 + half_y,
        top,
    ]
}

const fn isqrt(v: i64) -> i64 {
    if v <= 0 {
        return 0;
    }
    let mut x = v;
    let mut y = (x + 1) / 2;
    while y < x {
        x = y;
        y = (x + v / x) / 2;
    }
    x
}

/// Farthest occupied cell centre from the pivot, in world units. The pivot is
/// the sculpt centre, which `window` keeps at the middle of the extent. This
/// is the ground shadow radius.
pub(super) const fn footprint_radius<const GW: usize, const GD: usize, const GH: usize>(
    g: &[[[u8; GW]; GD]; GH],
    spacing_q8: i32,
) -> Fixed {
    let cx = GW as i32;
    let cy = GD as i32;
    let mut best = 0i64;
    let mut z = 0;
    while z < GH as i32 {
        let mut y = 0;
        while y < GD as i32 {
            let mut x = 0;
            while x < GW as i32 {
                if g[z as usize][y as usize][x as usize] != EMPTY {
                    let dx = (2 * x + 1 - cx) as i64;
                    let dy = (2 * y + 1 - cy) as i64;
                    let d2 = dx * dx + dy * dy;
                    if d2 > best {
                        best = d2;
                    }
                }
                x += 1;
            }
            y += 1;
        }
        z += 1;
    }
    // `best` counts half-cells squared; `spacing_q8` is Q8 world units per cell.
    Fixed::from_ratio((isqrt(best) * spacing_q8 as i64) as i32, 512)
}

/// Bakes a sculpted voxel grid once on first access into tightly packed
/// `'static` slices, avoiding megabytes of zero-padded compile-time `.rodata`.
#[inline(never)]
pub(super) fn bake_runtime<const GW: usize, const GD: usize, const GH: usize>(
    mut grid: [[[u8; GW]; GD]; GH],
    spacing: i32,
    palette: [[u8; 4]; SLOTS],
) -> super::VoxelModel {
    bake_runtime_ref(&mut grid, spacing, palette)
}

/// Heap-backed variant of [`bake_runtime`] for tall boss grids.
#[inline(never)]
pub(super) fn bake_runtime_boxed<const GW: usize, const GD: usize, const GH: usize>(
    mut grid: Box<[[[u8; GW]; GD]; GH]>,
    spacing: i32,
    palette: [[u8; 4]; SLOTS],
) -> super::VoxelModel {
    bake_runtime_ref(&mut grid, spacing, palette)
}

/// Pivot policy when baking a tightly-trimmed articulated rig sub-part.
#[derive(Clone, Copy)]
pub(super) enum PartPivot {
    /// Bottom center `[w/2, d/2, 0]` (crowns, floating rings, toppers).
    Base,
    /// Exact geometric center `[w/2, d/2, (h-1)/2]` (spinning spheres, orbs, shards).
    Center,
    /// Explicit joint in scratch half-cells `[hx, hy, hz]` (hilts, shoulders, wing hinges).
    Joint([i32; 3]),
}

/// Bakes a tightly-trimmed detached rig part with a custom joint pivot.
#[inline(never)]
pub(super) fn bake_part<const GW: usize, const GD: usize, const GH: usize>(
    mut grid: [[[u8; GW]; GD]; GH],
    spacing: i32,
    palette: [[u8; 4]; SLOTS],
    pivot_mode: PartPivot,
) -> super::VoxelModel {
    bake_part_ref(&mut grid, spacing, palette, pivot_mode)
}

/// Heap-backed variant of [`bake_part`] for large detached boss weapons/limbs.
#[inline(never)]
#[allow(dead_code)]
pub(super) fn bake_part_boxed<const GW: usize, const GD: usize, const GH: usize>(
    mut grid: Box<[[[u8; GW]; GD]; GH]>,
    spacing: i32,
    palette: [[u8; 4]; SLOTS],
    pivot_mode: PartPivot,
) -> super::VoxelModel {
    bake_part_ref(&mut grid, spacing, palette, pivot_mode)
}

#[inline(never)]
fn bake_part_ref<const GW: usize, const GD: usize, const GH: usize>(
    grid: &mut [[[u8; GW]; GD]; GH],
    spacing: i32,
    palette: [[u8; 4]; SLOTS],
    pivot_mode: PartPivot,
) -> super::VoxelModel {
    roof_in_place(grid);
    let b = trim_bounds(grid);
    let mw = (b[3] - b[0] + 1) as usize;
    let md = (b[4] - b[1] + 1) as usize;
    let mh = (b[5] - b[2] + 1) as usize;

    let mut offsets = Vec::with_capacity(mh + 1);
    offsets.push(0);
    let mut cells = Vec::new();
    for layer in 0..mh {
        let z = (b[2] + layer as i32) as usize;
        for y in b[1]..=b[4] {
            let row = &grid[z][y as usize];
            for x in b[0]..=b[3] {
                let col = row[x as usize];
                if col != EMPTY {
                    cells.push(StackSample {
                        x: (x - b[0]) as u8,
                        y: (b[4] - y) as u8,
                        color: col,
                    });
                }
            }
        }
        offsets.push(cells.len());
    }
    assert!(
        !cells.is_empty(),
        "a baked rig part must carry at least one voxel"
    );

    let pivot_q8 = match pivot_mode {
        PartPivot::Base => [mw as i32 * 128, md as i32 * 128, 0],
        PartPivot::Center => [
            mw as i32 * 128,
            md as i32 * 128,
            mh.saturating_sub(1) as i32 * 128,
        ],
        PartPivot::Joint([hx, hy, hz]) => [
            (hx - 2 * b[0]) * 128,
            (2 * (b[4] + 1) - hy) * 128,
            (hz - 2 * b[2] - 1) * 128,
        ],
    };

    let offsets: &'static [usize] = Box::leak(offsets.into_boxed_slice());
    let cells: &'static [StackSample] = Box::leak(cells.into_boxed_slice());
    let levels: &'static [SparseLevel<'static>] =
        Box::leak(Box::new([
            SparseLevel::new(1, offsets, cells).expect("runtime rig part sparse level")
        ]));
    let pal: &'static [[u8; 4]] = Box::leak(Box::new(palette));
    let light: &'static [u32] = Box::leak(Box::new(light_bank(palette)));
    let dark: &'static [u32] = Box::leak(Box::new(dark_bank(palette)));
    let stack: &'static PreparedSpriteStack<'static> = Box::leak(Box::new(
        PreparedSpriteStack::new(
            [mw as u16, md as u16, mh as u16],
            pivot_q8,
            spacing,
            pal,
            levels,
        )
        .expect("runtime rig part model"),
    ));
    let rad_cells = (mw.max(md) as i32).max(1);
    let radius = Fixed::from_ratio(rad_cells * spacing, 512);
    super::VoxelModel {
        stack,
        light,
        dark,
        outline: outline_color(palette),
        layers: mh as u16,
        radius,
    }
}

#[inline(never)]
fn bake_runtime_ref<const GW: usize, const GD: usize, const GH: usize>(
    grid: &mut [[[u8; GW]; GD]; GH],
    spacing: i32,
    palette: [[u8; 4]; SLOTS],
) -> super::VoxelModel {
    roof_in_place(grid);
    let b = window(grid);
    let mw = (b[3] - b[0] + 1) as usize;
    let md = (b[4] - b[1] + 1) as usize;
    let mh = (b[5] - b[2] + 1) as usize;

    let mut offsets = Vec::with_capacity(mh + 1);
    offsets.push(0);
    let mut cells = Vec::new();
    for layer in 0..mh {
        let z = (b[2] + layer as i32) as usize;
        for y in b[1]..=b[4] {
            let row = &grid[z][y as usize];
            for x in b[0]..=b[3] {
                let col = row[x as usize];
                if col != EMPTY {
                    cells.push(StackSample {
                        x: (x - b[0]) as u8,
                        // The stage's `y` grows toward the camera.
                        y: (b[4] - y) as u8,
                        color: col,
                    });
                }
            }
        }
        offsets.push(cells.len());
    }
    assert!(
        !cells.is_empty(),
        "a baked model must carry at least one voxel"
    );

    let offsets: &'static [usize] = Box::leak(offsets.into_boxed_slice());
    let cells: &'static [StackSample] = Box::leak(cells.into_boxed_slice());
    let levels: &'static [SparseLevel<'static>] =
        Box::leak(Box::new([
            SparseLevel::new(1, offsets, cells).expect("runtime voxel sparse level")
        ]));
    let pal: &'static [[u8; 4]] = Box::leak(Box::new(palette));
    let light: &'static [u32] = Box::leak(Box::new(light_bank(palette)));
    let dark: &'static [u32] = Box::leak(Box::new(dark_bank(palette)));
    let stack: &'static PreparedSpriteStack<'static> = Box::leak(Box::new(
        PreparedSpriteStack::new(
            [mw as u16, md as u16, mh as u16],
            [mw as i32 * 128, md as i32 * 128, 0],
            spacing,
            pal,
            levels,
        )
        .expect("runtime voxel model"),
    ));
    let radius = footprint_radius(grid, spacing);
    super::VoxelModel {
        stack,
        light,
        dark,
        outline: outline_color(palette),
        layers: mh as u16,
        radius,
    }
}

/// Declares one lazily baked voxel model. `$grid` paints the scratch grid of
/// type `$dims`, `$palette` fills the shared slot table and `$spacing` is the
/// Q8 size of one cell in world units.
macro_rules! voxel_model {
    ($name:ident, $grid:expr, $spacing:literal, $palette:expr $(,)?) => {
        voxel_model!(@bake $name, Scratch, $grid, $spacing, $palette);
    };
    ($name:ident, $grid:expr, $spacing:literal, $palette:expr, $dims:ty $(,)?) => {
        voxel_model!(@bake $name, $dims, $grid, $spacing, $palette);
    };
    (@bake $name:ident, $dims:ty, $grid:expr, $spacing:literal, $palette:expr) => {
        pub(super) static $name: std::sync::LazyLock<super::VoxelModel> =
            std::sync::LazyLock::new(|| {
                let grid: $dims = $grid;
                crate::view::models::sculpt::bake_runtime(grid, $spacing, $palette)
            });
    };
}
pub(super) use voxel_model;

/// Declares one lazily baked tall boss model built in a heap-boxed grid.
macro_rules! voxel_model_boxed {
    ($name:ident, $grid:expr, $spacing:literal, $palette:expr $(,)?) => {
        pub(super) static $name: std::sync::LazyLock<super::VoxelModel> =
            std::sync::LazyLock::new(|| {
                let grid = $grid;
                crate::view::models::sculpt::bake_runtime_boxed(grid, $spacing, $palette)
            });
    };
}
pub(super) use voxel_model_boxed;

/// Declares one lazily baked tightly-trimmed articulated rig sub-part.
macro_rules! voxel_part {
    ($name:ident, $grid:expr, $spacing:literal, $palette:expr, $pivot:expr $(,)?) => {
        pub(super) static $name: std::sync::LazyLock<super::VoxelModel> =
            std::sync::LazyLock::new(|| {
                let grid = $grid;
                crate::view::models::sculpt::bake_part(grid, $spacing, $palette, $pivot)
            });
    };
}
pub(super) use voxel_part;

/// Heap-backed variant of `voxel_part!` for tall articulated boss weapons/limbs.
#[allow(unused_macros)]
macro_rules! voxel_part_boxed {
    ($name:ident, $grid:expr, $spacing:literal, $palette:expr, $pivot:expr $(,)?) => {
        pub(super) static $name: std::sync::LazyLock<super::VoxelModel> =
            std::sync::LazyLock::new(|| {
                let grid = $grid;
                crate::view::models::sculpt::bake_part_boxed(grid, $spacing, $palette, $pivot)
            });
    };
}
#[allow(unused_imports)]
pub(super) use voxel_part_boxed;
