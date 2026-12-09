//! Projected arena floor for a camera that yaws or uses perspective: the same
//! slabs, bevels, flecks, cracks and seams as the top-down path, carried
//! through the camera as polygons, plus the sky and far walls the third-person
//! pose reveals.
//!
//! Every polygon is cut at the camera's near plane, projected, cut to the view
//! and only then submitted, and never as a quad with a zero-length edge. The
//! software rasterizer decides a quad's winding with a shoelace in Q24.8 over
//! absolute physical pixels, which overflows for corners far outside the frame
//! and mis-fills a degenerate quad, so [`emit`] keeps the corners inside the
//! view and splits polygons that grow past [`MAX_EDGE_PX`].

use core::cell::RefCell;

use mirui::prelude::*;
use mirui::render::texture::{ColorFormat, Texture};
use mirui_sprite_stack::Camera;

use crate::model::fixed;
use crate::view::arena::camera::{
    horizon_y, near_depth, placement, project_camera_space, to_camera,
};
use crate::view::arena::ground::{TILE, cell_hash, slab_color, theme};
use crate::view::arena::paint::ArenaPainter;

thread_local! {
    /// Reusable `RGBA8888` scanline buffer for perspective-correct 3D `.mirx`
    /// floor casting (sized once to the pixel-art frame, zero per-frame alloc).
    static FLOOR_BUF: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

/// Corner budget: a convex polygon gains at most two corners per cut, four
/// cuts follow the near plane, and the parity fix may add one more.
const MAX_CORNERS: usize = 16;
/// Longest polygon edge, in physical pixels, the winding test stays exact for:
/// its running sum is bounded by (|x| + |y|) * edge, so 384 px keeps the Q24.8
/// sum inside i32 for frames far wider than 4K.
const MAX_EDGE_PX: i32 = 384;
/// How often a polygon may be quartered to get under [`MAX_EDGE_PX`].
const MAX_SPLITS: u32 = 4;
/// Physical frame area past which a single shoelace product (x * y in Q24.8)
/// leaves i32, so the floor falls back to a flat fill.
const SAFE_AREA: i64 = 8_388_608;
/// Bevel strip along a slab's far and right edges, in world units.
const RIM_WORLD: i32 = 4;
/// A slab narrower than this on screen drops its bevel, flecks and crack.
const DETAIL_MIN_PX: i32 = 44;
/// A fleck's world radius is the slab width over this, plus a hash offset.
const FLECK_DIVISOR: i32 = 22;
/// Far-wall height at full third-person weight, in world units.
const WALL_H: i32 = 56;

/// What every floor helper needs: the camera, the view and the frame's scale.
#[derive(Clone, Copy)]
pub(super) struct Frame {
    cam: Camera,
    view: Rect,
    /// Physical pixels per logical pixel.
    scale: Fixed,
    /// Shallowest depth the projection accepts.
    near: Fixed,
}

impl Frame {
    /// Build a clipped projection frame, or `None` past the 4K rasterizer safety area.
    pub(super) fn new(p: &ArenaPainter<'_, '_>, cam: Camera, view: Rect) -> Option<Self> {
        let scale = p.output_scale().max(Fixed::ONE);
        let area = i64::from((view.w * scale).to_int()) * i64::from((view.h * scale).to_int());
        if area >= SAFE_AREA {
            return None;
        }
        Some(Self {
            cam,
            view,
            scale,
            near: near_depth(cam),
        })
    }
}

/// Publicly accessible clipped & subdivided 3D world quad emitter for Tower walls
/// and other perspective ground geometry so `SwRenderer`'s Q24.8 winding test
/// never overflows near the camera plane or viewport border.
pub(super) fn emit_world_quad(
    p: &mut ArenaPainter<'_, '_>,
    f: Frame,
    world: [[Fixed; 3]; 4],
    color: Color,
) -> bool {
    emit(p, f, world, color, 0)
}

/// Publicly accessible near-plane and viewport-clipped 3D line segment emitter.
pub(super) fn emit_world_segment(
    p: &mut ArenaPainter<'_, '_>,
    f: Frame,
    a: [Fixed; 3],
    b: [Fixed; 3],
    color: Color,
    width: Fixed,
) {
    if let Some((pa, pb)) = world_segment(f, a, b) {
        p.line(pa, pb, color, width);
    }
}

/// A projected polygon in widget pixels.
#[derive(Clone, Copy)]
struct Poly {
    pts: [Point; MAX_CORNERS],
    n: usize,
}

impl Poly {
    fn empty() -> Self {
        Self {
            pts: [Point::new(Fixed::ZERO, Fixed::ZERO); MAX_CORNERS],
            n: 0,
        }
    }

    fn push(&mut self, pt: Point) {
        if self.n < MAX_CORNERS {
            self.pts[self.n] = pt;
            self.n += 1;
        }
    }

    fn bounds(&self) -> Rect {
        let (mut x0, mut y0) = (Fixed::MAX, Fixed::MAX);
        let (mut x1, mut y1) = (Fixed::MIN, Fixed::MIN);
        for pt in &self.pts[..self.n] {
            x0 = x0.min(pt.x);
            y0 = y0.min(pt.y);
            x1 = x1.max(pt.x);
            y1 = y1.max(pt.y);
        }
        Rect::new(x0, y0, x1 - x0, y1 - y0)
    }
}

/// Paint the floor for a camera that is not the plain top-down pose. `blend`
/// is the rig's third-person weight, which raises the walls as it climbs.
///
/// In Tower mode (`tower.is_some()`), void and solid-wall cells are skipped so
/// no purple arena grid bleeds past room walls and no separate void-mask quads
/// ever overlap or pop at the horizon.
pub fn projected_floor(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    blend: Fixed,
    bounds: [Fixed; 2],
    tower: Option<&crate::sim::TowerState>,
    clock: u64,
) {
    backdrop(p, cam, view, tower.is_some());
    let aw = fixed(bounds[0]);
    let ah = fixed(bounds[1]);

    // Primary path: perspective-correct Mode-7 scanline casting of the actual
    // baked `.mirx` pixel-art floor textures (`tower_floors.mirx` 1F..6F or
    // `floor_tiles.mirx`) in ONE single aligned blit per frame (fast on both
    // desktop `SwRenderer` and `WebCanvas`, exact pixel lock to `StackViewport`).
    if rasterize_textured_floor(p, cam, view, aw, ah, tower, clock) {
        if tower.is_none()
            && let Some(f) = Frame::new(p, cam, view)
        {
            walls(
                p,
                f,
                Fixed::from_int(WALL_H) * blend.max(Fixed::ZERO),
                aw,
                ah,
            );
        }
        return;
    }

    let Some(f) = Frame::new(p, cam, view) else {
        // Past 4K no quad is safe: the floor goes flat rather than wrong.
        let flat = if tower.is_some() {
            Color::rgb(10, 12, 22)
        } else {
            theme().flat
        };
        p.fill(view, flat, Fixed::ZERO);
        return;
    };
    let tile = Fixed::from_int(TILE);
    // Clip projected slab loop to the camera's local horizon so large Tower floors stay < 8ms/frame.
    let reach = Fixed::from_int(1120);
    let ix0 = ((cam.center[0] - reach).max(Fixed::ZERO).to_int() / TILE).max(0);
    let ix1 = (((cam.center[0] + reach).min(aw).to_int() + TILE - 1) / TILE)
        .min((aw.to_int() + TILE - 1) / TILE);
    let iz0 = ((cam.center[2] - reach).max(Fixed::ZERO).to_int() / TILE).max(0);
    let iz1 = (((cam.center[2] + reach).min(ah).to_int() + TILE - 1) / TILE)
        .min((ah.to_int() + TILE - 1) / TILE);

    if let Some(t) = tower {
        use crate::sim::TileKind;
        for ix in ix0..ix1 {
            let x = Fixed::from_int(ix * TILE);
            let x1 = (x + tile).min(aw);
            for iz in iz0..iz1 {
                let tk = t.tile(ix as usize, iz as usize);
                if matches!(
                    tk,
                    TileKind::Void | TileKind::WallSolid | TileKind::WallCracked
                ) {
                    continue;
                }
                let z = Fixed::from_int(iz * TILE);
                let z1 = (z + tile).min(ah);
                tower_slab(p, f, t, ix, iz, x, x1, z, z1);
            }
        }
        return;
    }

    apron(p, f, aw, ah);
    for ix in ix0..ix1 {
        let x = Fixed::from_int(ix * TILE);
        let x1 = (x + tile).min(aw);
        for iz in iz0..iz1 {
            let z = Fixed::from_int(iz * TILE);
            let z1 = (z + tile).min(ah);
            slab(p, f, ix, iz, x, x1, z, z1);
        }
    }
    grid(p, f, aw, ah);
    walls(
        p,
        f,
        Fixed::from_int(WALL_H) * blend.max(Fixed::ZERO),
        aw,
        ah,
    );
}

/// Exact perspective-correct scanline floor caster: maps every ground pixel
/// `(y = 0)` of the `StackViewport` frame directly onto the baked `.mirx`
/// pixel-art tiles (`tower_floors.mirx` 1F..6F or tinted `floor_tiles.mirx`),
/// plus 4-sided wall-base contact ambient occlusion, subtle room tints, and
/// horizon depth fog, then submits a single axis-aligned `p.blit`.
#[allow(clippy::too_many_arguments)]
fn rasterize_textured_floor(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    aw: Fixed,
    ah: Fixed,
    tower: Option<&crate::sim::TowerState>,
    clock: u64,
) -> bool {
    let (origin, sx, sy, pixels) = placement(view);
    let fw = usize::from(pixels[0]);
    let fh = usize::from(pixels[1]);
    if fw == 0 || fh == 0 {
        return false;
    }

    let cx = f64::from(cam.center[0].to_f32());
    let cy = f64::from(cam.center[1].to_f32());
    let cz = f64::from(cam.center[2].to_f32());
    let syaw = f64::from(Fixed::sin_deg(cam.yaw).to_f32());
    let cyaw = f64::from(Fixed::cos_deg(cam.yaw).to_f32());
    let sp = f64::from(Fixed::sin_deg(cam.pitch).to_f32());
    let cp = f64::from(Fixed::cos_deg(cam.pitch).to_f32());
    let sc = f64::from(cam.scale.to_f32());
    if sc <= 1e-4 {
        return false;
    }
    let persp = match cam.focal_distance {
        Some(distance) if distance.is_positive() => 1.0 / f64::from(distance.to_f32()),
        _ => 0.0,
    };
    let half_w = fw as f64 * 0.5;
    let half_h = fh as f64 * 0.5;
    let aw_i = aw.to_int();
    let ah_i = ah.to_int();
    let tile_side = usize::from(crate::materials::FLOOR_TILE_SIZE);
    let tile_bytes = tile_side * tile_side * 4;
    const FP_SCALE: f64 = 65536.0;

    if let Some(t) = tower {
        use crate::sim::{RoomKind, TOWER_CELLS, TOWER_COLS, TOWER_ROWS, TileKind};

        // Precompute per-cell room mood + 4-neighbor solid-wall AO bitmask once
        // per frame (1.5 KB stack array, O(1) lookup per pixel).
        let mut cell_meta = [0u8; TOWER_CELLS];
        for r in 0..TOWER_ROWS {
            for c in 0..TOWER_COLS {
                let idx = r * TOWER_COLS + c;
                let tk = t.tile(c, r);
                if matches!(
                    tk,
                    TileKind::Void | TileKind::WallSolid | TileKind::WallCracked
                ) {
                    continue;
                }
                let mut m = 0u8;
                if c > 0
                    && matches!(
                        t.tile(c - 1, r),
                        TileKind::WallSolid | TileKind::WallCracked
                    )
                {
                    m |= 1 << 3;
                }
                if c + 1 < TOWER_COLS
                    && matches!(
                        t.tile(c + 1, r),
                        TileKind::WallSolid | TileKind::WallCracked
                    )
                {
                    m |= 1 << 4;
                }
                if r > 0
                    && matches!(
                        t.tile(c, r - 1),
                        TileKind::WallSolid | TileKind::WallCracked
                    )
                {
                    m |= 1 << 5;
                }
                if r + 1 < TOWER_ROWS
                    && matches!(
                        t.tile(c, r + 1),
                        TileKind::WallSolid | TileKind::WallCracked
                    )
                {
                    m |= 1 << 6;
                }
                cell_meta[idx] = m;
            }
        }
        for rm in t.rooms.iter().take(usize::from(t.room_count)) {
            if !rm.active {
                continue;
            }
            let code = match rm.kind {
                RoomKind::Atrium => 1u8,
                RoomKind::Vault => 2u8,
                RoomKind::CombatPantry => 3u8,
                RoomKind::CombatMeeting => 4u8,
                RoomKind::CombatCubicles => 5u8,
                RoomKind::Secret => 6u8,
                RoomKind::BossHall => 7u8,
            };
            let r_end = usize::from(rm.y0 + rm.h).min(TOWER_ROWS);
            let c_end = usize::from(rm.x0 + rm.w).min(TOWER_COLS);
            for r in usize::from(rm.y0)..r_end {
                for c in usize::from(rm.x0)..c_end {
                    let idx = r * TOWER_COLS + c;
                    cell_meta[idx] = (cell_meta[idx] & !0x07) | code;
                }
            }
        }

        let glitch_tick = (clock / 180) as usize;
        let is_f6 = t.floor == 6;
        let is_b2 = t.floor == 7;
        return crate::materials::with_tower_floor_pixels(t.floor, |tiles| {
            FLOOR_BUF.with(|cell| {
                let mut buf = cell.borrow_mut();
                let needed = fw * fh * 4;
                if buf.len() != needed {
                    buf.resize(needed, 0);
                }
                let mut y_min = fh;
                let mut y_max = 0usize;

                for py in 0..fh {
                    let dy_px = half_h - (py as f64 + 0.5);
                    let a_den = sc * sp - dy_px * cp * persp;
                    if a_den <= 1e-4 {
                        continue;
                    }
                    let b_num = dy_px * (1.0 + cy * sp * persp) + sc * cy * cp;
                    let forward = b_num / a_den;
                    let depth = forward * cp + cy * sp;
                    let denom = 1.0 + depth * persp;
                    if denom < 0.12 || depth > 2600.0 {
                        continue;
                    }
                    if py < y_min {
                        y_min = py;
                    }
                    y_max = py + 1;

                    let step_r = denom / sc;
                    let right_0 = (0.5 - half_w) * step_r;
                    let wx_0 = cx + forward * syaw + right_0 * cyaw;
                    let wz_0 = cz + forward * cyaw - right_0 * syaw;
                    let dwx = (step_r * cyaw * FP_SCALE) as i64;
                    let dwz = (-step_r * syaw * FP_SCALE) as i64;
                    let mut wx_fp = (wx_0 * FP_SCALE) as i64;
                    let mut wz_fp = (wz_0 * FP_SCALE) as i64;

                    // Gentle atmospheric depth fog toward dark architectural void `(10, 12, 22)`.
                    let fog = if depth > 420.0 {
                        (((depth - 420.0) / 960.0).clamp(0.0, 0.56) * 256.0) as i32
                    } else {
                        0
                    };
                    let inv_fog = 256 - fog;

                    let row_out = &mut buf[py * fw * 4..(py + 1) * fw * 4];
                    for px in 0..fw {
                        let wx_i = (wx_fp >> 16) as i32;
                        let wz_i = (wz_fp >> 16) as i32;
                        wx_fp = wx_fp.wrapping_add(dwx);
                        wz_fp = wz_fp.wrapping_add(dwz);
                        let dst = &mut row_out[px * 4..px * 4 + 4];
                        if wx_i < 0 || wz_i < 0 || wx_i >= aw_i || wz_i >= ah_i {
                            dst.copy_from_slice(&[0, 0, 0, 0]);
                            continue;
                        }
                        let ix = (wx_i / TILE) as usize;
                        let iz = (wz_i / TILE) as usize;
                        let cell_idx = iz * TOWER_COLS + ix;
                        let tk = TileKind::from_u8(t.tiles[cell_idx]);
                        if matches!(
                            tk,
                            TileKind::Void | TileKind::WallSolid | TileKind::WallCracked
                        ) {
                            dst.copy_from_slice(&[0, 0, 0, 0]);
                            continue;
                        }
                        let lx = wx_i - (ix as i32) * TILE;
                        let lz = wz_i - (iz as i32) * TILE;
                        let u = ((lx * tile_side as i32) / TILE).clamp(0, tile_side as i32 - 1)
                            as usize;
                        let v = (tile_side as i32
                            - 1
                            - ((lz * tile_side as i32) / TILE).clamp(0, tile_side as i32 - 1))
                            as usize;
                        let variant = (cell_hash(ix as i32, iz as i32) as usize)
                            % crate::materials::TOWER_FLOOR_VARIANTS;
                        let si = (v * tile_side + u) * 4;
                        let src = &tiles[variant][si..si + 4];
                        let mut r = i32::from(src[0]);
                        let mut g = i32::from(src[1]);
                        let mut b = i32::from(src[2]);

                        let meta = cell_meta[cell_idx];
                        match meta & 0x07 {
                            1 => {
                                r = (r * 238 + 82 * 18) >> 8;
                                g = (g * 238 + 128 * 18) >> 8;
                                b = (b * 238 + 198 * 18) >> 8;
                            }
                            2 => {
                                r = (r * 222 + 255 * 34) >> 8;
                                g = (g * 222 + 206 * 34) >> 8;
                                b = (b * 222 + 86 * 34) >> 8;
                            }
                            6 => {
                                r = (r * 220 + 166 * 36) >> 8;
                                g = (g * 220 + 98 * 36) >> 8;
                                b = (b * 220 + 255 * 36) >> 8;
                            }
                            7 => {
                                r = (r * 224 + 210 * 32) >> 8;
                                g = (g * 224 + 56 * 32) >> 8;
                                b = (b * 224 + 78 * 32) >> 8;
                            }
                            _ => {}
                        }
                        if tk == TileKind::DoorOpen {
                            r = (r * 228 + 86 * 28) >> 8;
                            g = (g * 228 + 224 * 28) >> 8;
                            b = (b * 228 + 198 * 28) >> 8;
                        } else if matches!(tk, TileKind::DoorLaser | TileKind::DoorVault) {
                            r = (r * 196 + 218 * 60) >> 8;
                            g = (g * 196 + 52 * 60) >> 8;
                            b = (b * 196 + 76 * 60) >> 8;
                        } else if tk == TileKind::WallGlass {
                            r = (r * 218 + 62 * 38) >> 8;
                            g = (g * 218 + 196 * 38) >> 8;
                            b = (b * 218 + 238 * 38) >> 8;
                        }
                        if is_f6 && ((ix ^ iz) + glitch_tick).is_multiple_of(7) {
                            r = (r * 224 + 218 * 32) >> 8;
                            g = (g * 224 + 62 * 32) >> 8;
                            b = (b * 224 + 245 * 32) >> 8;
                        } else if is_b2 && ((ix + iz * 3) + glitch_tick).is_multiple_of(9) {
                            r = (r * 228 + 46 * 28) >> 8;
                            g = (g * 228 + 244 * 28) >> 8;
                            b = (b * 228 + 152 * 28) >> 8;
                        }

                        // Soft 4-sided 3D wall-base contact ambient occlusion.
                        let ao = (meta & (1 << 3) != 0 && lx < 12)
                            || (meta & (1 << 4) != 0 && lx >= TILE - 12)
                            || (meta & (1 << 5) != 0 && lz < 12)
                            || (meta & (1 << 6) != 0 && lz >= TILE - 12);
                        if ao {
                            r = (r * 188) >> 8;
                            g = (g * 188) >> 8;
                            b = (b * 188) >> 8;
                        }

                        if fog > 0 {
                            r = (r * inv_fog + 10 * fog) >> 8;
                            g = (g * inv_fog + 12 * fog) >> 8;
                            b = (b * inv_fog + 22 * fog) >> 8;
                        }
                        dst[0] = r.clamp(0, 255) as u8;
                        dst[1] = g.clamp(0, 255) as u8;
                        dst[2] = b.clamp(0, 255) as u8;
                        dst[3] = 255;
                    }
                }

                if y_max > y_min {
                    let sub_h = (y_max - y_min) as u16;
                    let slice = &buf[y_min * fw * 4..y_max * fw * 4];
                    if let Ok(tex) =
                        Texture::from_ref(slice, fw as u16, sub_h, ColorFormat::RGBA8888)
                    {
                        let dest = Rect::new(
                            origin.x,
                            origin.y + Fixed::from_int(y_min as i32) * sy,
                            Fixed::from_int(fw as i32) * sx,
                            Fixed::from_int(i32::from(sub_h)) * sy,
                        );
                        p.blit(dest, &tex);
                    }
                }
            });
            true
        })
        .unwrap_or(false);
    }

    // Classic Arena 3D: sample the tinted `floor_tiles.mirx` 8-tile stone atlas
    // plus soft apron haze outside the arena boundary.
    let th = theme();
    let mid_r = ((th.slab_a.0 + th.slab_b.0) / 2).clamp(0, 255);
    let mid_g = ((th.slab_a.1 + th.slab_b.1) / 2).clamp(0, 255);
    let mid_b = ((th.slab_a.2 + th.slab_b.2) / 2).clamp(0, 255);
    let vr = i32::from(th.void.r);
    let vg = i32::from(th.void.g);
    let vb = i32::from(th.void.b);
    let edge_r = i32::from(th.edge.r);
    let edge_g = i32::from(th.edge.g);
    let edge_b = i32::from(th.edge.b);

    crate::materials::with_classic_floor_pixels(th.slab_a, |classic_tiles| {
        FLOOR_BUF.with(|cell| {
            let mut buf = cell.borrow_mut();
            let needed = fw * fh * 4;
            if buf.len() != needed {
                buf.resize(needed, 0);
            }
            let mut y_min = fh;
            let mut y_max = 0usize;

            for py in 0..fh {
                let dy_px = half_h - (py as f64 + 0.5);
                let a_den = sc * sp - dy_px * cp * persp;
                if a_den <= 1e-4 {
                    continue;
                }
                let b_num = dy_px * (1.0 + cy * sp * persp) + sc * cy * cp;
                let forward = b_num / a_den;
                let depth = forward * cp + cy * sp;
                let denom = 1.0 + depth * persp;
                if denom < 0.12 || depth > 2600.0 {
                    continue;
                }
                if py < y_min {
                    y_min = py;
                }
                y_max = py + 1;

                let step_r = denom / sc;
                let right_0 = (0.5 - half_w) * step_r;
                let wx_0 = cx + forward * syaw + right_0 * cyaw;
                let wz_0 = cz + forward * cyaw - right_0 * syaw;
                let dwx = (step_r * cyaw * FP_SCALE) as i64;
                let dwz = (-step_r * syaw * FP_SCALE) as i64;
                let mut wx_fp = (wx_0 * FP_SCALE) as i64;
                let mut wz_fp = (wz_0 * FP_SCALE) as i64;

                let fog = if depth > 460.0 {
                    (((depth - 460.0) / 1100.0).clamp(0.0, 0.45) * 256.0) as i32
                } else {
                    0
                };
                let inv_fog = 256 - fog;

                let row_out = &mut buf[py * fw * 4..(py + 1) * fw * 4];
                for px in 0..fw {
                    let wx_i = (wx_fp >> 16) as i32;
                    let wz_i = (wz_fp >> 16) as i32;
                    wx_fp = wx_fp.wrapping_add(dwx);
                    wz_fp = wz_fp.wrapping_add(dwz);
                    let dst = &mut row_out[px * 4..px * 4 + 4];
                    if wx_i < 0 || wz_i < 0 || wx_i >= aw_i || wz_i >= ah_i {
                        let out_x = if wx_i < 0 {
                            -wx_i
                        } else if wx_i >= aw_i {
                            wx_i - aw_i
                        } else {
                            0
                        };
                        let out_z = if wz_i < 0 {
                            -wz_i
                        } else if wz_i >= ah_i {
                            wz_i - ah_i
                        } else {
                            0
                        };
                        let dist = out_x.max(out_z);
                        if dist >= 192 {
                            dst.copy_from_slice(&[0, 0, 0, 0]);
                        } else {
                            let t = (dist * 256) / 192;
                            let inv = 256 - t;
                            dst[0] = ((mid_r * inv + vr * t) >> 8).clamp(0, 255) as u8;
                            dst[1] = ((mid_g * inv + vg * t) >> 8).clamp(0, 255) as u8;
                            dst[2] = ((mid_b * inv + vb * t) >> 8).clamp(0, 255) as u8;
                            dst[3] = 255;
                        }
                        continue;
                    }
                    // Crisp glowing arena perimeter line right inside the border.
                    if wx_i < 3 || wx_i >= aw_i - 3 || wz_i < 3 || wz_i >= ah_i - 3 {
                        dst[0] = ((edge_r * inv_fog + vr * fog) >> 8) as u8;
                        dst[1] = ((edge_g * inv_fog + vg * fog) >> 8) as u8;
                        dst[2] = ((edge_b * inv_fog + vb * fog) >> 8) as u8;
                        dst[3] = 255;
                        continue;
                    }
                    let ix = wx_i / TILE;
                    let iz = wz_i / TILE;
                    let lx = wx_i - ix * TILE;
                    let lz = wz_i - iz * TILE;
                    let u =
                        ((lx * tile_side as i32) / TILE).clamp(0, tile_side as i32 - 1) as usize;
                    let v = (tile_side as i32
                        - 1
                        - ((lz * tile_side as i32) / TILE).clamp(0, tile_side as i32 - 1))
                        as usize;
                    let h = cell_hash(ix, iz);
                    let variant = if (h % 10) < 7 {
                        (h as usize) % 4
                    } else {
                        4 + ((h >> 4) as usize) % 4
                    };
                    let si = variant * tile_bytes + (v * tile_side + u) * 4;
                    let src = &classic_tiles[si..si + 4];
                    let mut r = i32::from(src[0]);
                    let mut g = i32::from(src[1]);
                    let mut b = i32::from(src[2]);
                    if fog > 0 {
                        r = (r * inv_fog + vr * fog) >> 8;
                        g = (g * inv_fog + vg * fog) >> 8;
                        b = (b * inv_fog + vb * fog) >> 8;
                    }
                    dst[0] = r.clamp(0, 255) as u8;
                    dst[1] = g.clamp(0, 255) as u8;
                    dst[2] = b.clamp(0, 255) as u8;
                    dst[3] = 255;
                }
            }

            if y_max > y_min {
                let sub_h = (y_max - y_min) as u16;
                let slice = &buf[y_min * fw * 4..y_max * fw * 4];
                if let Ok(tex) = Texture::from_ref(slice, fw as u16, sub_h, ColorFormat::RGBA8888) {
                    let dest = Rect::new(
                        origin.x,
                        origin.y + Fixed::from_int(y_min as i32) * sy,
                        Fixed::from_int(fw as i32) * sx,
                        Fixed::from_int(i32::from(sub_h)) * sy,
                    );
                    p.blit(dest, &tex);
                }
            }
        });
        true
    })
    .unwrap_or(false)
}

/// Ground apron beyond the arena footprint: three bands per side fading from
/// the slab tone into the void, so the boundary reads as distance haze instead
/// of a hard dark band when yaw or perspective reveals outside the arena.
/// Projected path only; the top-down rect path stays pixel-identical.
fn apron(p: &mut ArenaPainter<'_, '_>, f: Frame, aw: Fixed, ah: Fixed) {
    let t = theme();
    let mid = Color::rgb(
        ((t.slab_a.0 + t.slab_b.0) / 2).clamp(0, 255) as u8,
        ((t.slab_a.1 + t.slab_b.1) / 2).clamp(0, 255) as u8,
        ((t.slab_a.2 + t.slab_b.2) / 2).clamp(0, 255) as u8,
    );
    let band = Fixed::from_int(96);
    let reach = band * 2;
    for side in 0..4i32 {
        for k in 0..2i32 {
            let d0 = band * k;
            let d1 = band * (k + 1);
            let fade = Fixed::from_int(k + 1) * Fixed::from_ratio(44, 100);
            let color = mix(mid, t.void, fade);
            let quad = match side {
                0 => ground_quad(-d1, -d0, -reach, ah + reach),
                1 => ground_quad(aw + d0, aw + d1, -reach, ah + reach),
                2 => ground_quad(-reach, aw + reach, -d1, -d0),
                _ => ground_quad(-reach, aw + reach, ah + d0, ah + d1),
            };
            emit(p, f, quad, color, 0);
        }
    }
}

/// Linear RGB mix; `t` 0 keeps `a`, 1 keeps `b`.
fn mix(a: Color, b: Color, t: Fixed) -> Color {
    let ch = |x: u8, y: u8| {
        (Fixed::from_int(i32::from(x)) * (Fixed::ONE - t) + Fixed::from_int(i32::from(y)) * t)
            .to_int()
            .clamp(0, 255) as u8
    };
    Color::rgb(ch(a.r, b.r), ch(a.g, b.g), ch(a.b, b.b))
}

/// Void everywhere, then sky bands down to the horizon.
fn backdrop(p: &mut ArenaPainter<'_, '_>, cam: Camera, view: Rect, tower: bool) {
    let void_col = if tower {
        Color::rgb(10, 12, 22)
    } else {
        theme().void
    };
    p.fill(view, void_col, Fixed::ZERO);
    let Some(horizon) = horizon_y(cam, view) else {
        return;
    };
    let height = horizon.min(view.y + view.h) - view.y;
    if height <= Fixed::ZERO {
        return;
    }
    if tower {
        // Dark corporate night ceiling above the horizon in Tower mode.
        let sky = [
            Color::rgb(8, 10, 18),
            Color::rgb(11, 14, 25),
            Color::rgb(15, 19, 34),
            Color::rgb(20, 24, 42),
        ];
        let bands = sky.len() as i32;
        for (i, color) in sky.iter().enumerate() {
            let y0 = view.y + height * Fixed::from_int(i as i32) / Fixed::from_int(bands);
            let y1 = view.y + height * Fixed::from_int(i as i32 + 1) / Fixed::from_int(bands);
            p.fill(
                Rect::new(view.x, y0, view.w, y1 - y0 + Fixed::ONE),
                *color,
                Fixed::ZERO,
            );
        }
        return;
    }
    let bands = theme().sky.len() as i32;
    for (i, color) in theme().sky.iter().enumerate() {
        let y0 = view.y + height * Fixed::from_int(i as i32) / Fixed::from_int(bands);
        let y1 = view.y + height * Fixed::from_int(i as i32 + 1) / Fixed::from_int(bands);
        // A pixel of overlap hides the seam between two bands.
        p.fill(
            Rect::new(view.x, y0, view.w, y1 - y0 + Fixed::ONE),
            *color,
            Fixed::ZERO,
        );
    }
    // A cold moon and three far silhouettes, so the horizon is not empty.
    let t = theme();
    let mx = view.x + view.w * Fixed::from_ratio(78, 100);
    let my = view.y + height * Fixed::from_ratio(22, 100);
    let mr = (view.h * Fixed::from_ratio(4, 100)).max(Fixed::from_int(6));
    p.disc(Point::new(mx, my), mr, Color::rgba(230, 230, 240, 60));
    p.disc(
        Point::new(mx - mr / 3, my - mr / 4),
        mr * Fixed::from_ratio(3, 4),
        t.void,
    );
    for i in 0..3i32 {
        let tx = view.x + view.w * Fixed::from_ratio(18 + i * 31, 100);
        let tw = view.w * Fixed::from_ratio(3, 100);
        let th = height * Fixed::from_ratio(30 + i * 12, 100);
        p.fill(
            Rect::new(tx, horizon - th, tw, th),
            Color { a: 150, ..t.void },
            Fixed::ZERO,
        );
        p.fill(
            Rect::new(tx - tw / 4, horizon - th - tw / 3, tw + tw / 2, tw / 3),
            Color { a: 150, ..t.void },
            Fixed::ZERO,
        );
    }
}

fn ground_quad(x0: Fixed, x1: Fixed, z0: Fixed, z1: Fixed) -> [[Fixed; 3]; 4] {
    [
        [x0, Fixed::ZERO, z0],
        [x1, Fixed::ZERO, z0],
        [x1, Fixed::ZERO, z1],
        [x0, Fixed::ZERO, z1],
    ]
}

/// Per-floor architectural slab tone for 3D Tower view, harmonized with each
/// floor's top-down `.mirx` tile sheet and room identity.
fn tower_slab_palette(tower: &crate::sim::TowerState, ix: i32, iz: i32) -> (Color, Color) {
    use crate::sim::{RoomKind, TileKind};
    let (a, b, seam) = match tower.floor {
        1 => ((46, 54, 82), (40, 48, 72), Color::rgb(26, 32, 52)),
        2 => ((36, 56, 62), (30, 48, 54), Color::rgb(20, 34, 40)),
        3 => ((52, 46, 76), (45, 40, 66), Color::rgb(30, 26, 48)),
        4 => ((58, 50, 44), (50, 43, 38), Color::rgb(34, 29, 25)),
        5 => ((60, 38, 48), (52, 32, 42), Color::rgb(36, 22, 28)),
        _ => ((46, 28, 68), (39, 23, 58), Color::rgb(26, 16, 42)),
    };
    let base = if (ix + iz) & 1 == 0 { a } else { b };
    let jitter = (cell_hash(ix, iz) & 7) as i32 - 3;
    let room_shift = tower
        .rooms
        .iter()
        .take(usize::from(tower.room_count))
        .find(|rm| rm.contains_tile(ix as usize, iz as usize))
        .map(|rm| match rm.kind {
            RoomKind::Vault => (22, 16, -6),
            RoomKind::Secret => (14, -4, 22),
            RoomKind::BossHall => (22, -6, -4),
            RoomKind::Atrium => (4, 8, 12),
            _ => (0, 0, 0),
        })
        .unwrap_or((0, 0, 0));
    let door_shift = match tower.tile(ix as usize, iz as usize) {
        TileKind::DoorOpen => (2, 14, 10),
        TileKind::DoorLaser | TileKind::DoorVault => (20, -4, 2),
        _ => (0, 0, 0),
    };
    let ch = |v: i32| v.clamp(0, 255) as u8;
    let fill = Color::rgb(
        ch(base.0 + jitter + room_shift.0 + door_shift.0),
        ch(base.1 + jitter + room_shift.1 + door_shift.1),
        ch(base.2 + jitter + room_shift.2 + door_shift.2),
    );
    (fill, seam)
}

/// One architectural floor tile in 3D Tower view: cleanly clipped slab plus
/// subtle recessed tile seam, never bleeding into surrounding void tiles.
#[allow(clippy::too_many_arguments)]
fn tower_slab(
    p: &mut ArenaPainter<'_, '_>,
    f: Frame,
    tower: &crate::sim::TowerState,
    ix: i32,
    iz: i32,
    x0: Fixed,
    x1: Fixed,
    z0: Fixed,
    z1: Fixed,
) {
    let (fill, seam) = tower_slab_palette(tower, ix, iz);
    let overlap = Fixed::from_ratio(1, 2);
    if !emit(
        p,
        f,
        ground_quad(x0, x1 + overlap, z0, z1 + overlap),
        fill,
        0,
    ) {
        return;
    }
    let centre = to_camera(f.cam, [(x0 + x1) / 2, Fixed::ZERO, (z0 + z1) / 2]);
    let Some((_, px)) = project_camera_space(f.cam, f.view, centre[0], centre[1], centre[2]) else {
        return;
    };
    if px * Fixed::from_int(TILE) < Fixed::from_int(DETAIL_MIN_PX) {
        return;
    }
    emit_world_segment(
        p,
        f,
        [x0, Fixed::ZERO, z0],
        [x1, Fixed::ZERO, z0],
        seam,
        Fixed::ONE,
    );
    emit_world_segment(
        p,
        f,
        [x0, Fixed::ZERO, z0],
        [x0, Fixed::ZERO, z1],
        seam,
        Fixed::ONE,
    );
}

/// One slab: face, bevel strips, flecks and the occasional crack. Details are
/// dropped where the slab is too small on screen to show them.
#[allow(clippy::too_many_arguments)]
fn slab(
    p: &mut ArenaPainter<'_, '_>,
    f: Frame,
    ix: i32,
    iz: i32,
    x0: Fixed,
    x1: Fixed,
    z0: Fixed,
    z1: Fixed,
) {
    // A hair of overlap hides the antialiasing seam the next slab paints over.
    let overlap = Fixed::from_ratio(1, 2);
    if !emit(
        p,
        f,
        ground_quad(x0, x1 + overlap, z0, z1 + overlap),
        slab_color(ix, iz),
        0,
    ) {
        return;
    }
    let centre = to_camera(f.cam, [(x0 + x1) / 2, Fixed::ZERO, (z0 + z1) / 2]);
    let Some((_, px)) = project_camera_space(f.cam, f.view, centre[0], centre[1], centre[2]) else {
        return;
    };
    if px * Fixed::from_int(TILE) < Fixed::from_int(DETAIL_MIN_PX) {
        return;
    }
    let rim = Fixed::from_int(RIM_WORLD);
    emit(p, f, ground_quad(x0, x1, z1 - rim, z1), theme().rim, 0);
    emit(
        p,
        f,
        ground_quad(x1 - rim, x1, z0, z1 - rim),
        theme().rim,
        0,
    );
    flecks(p, f, ix, iz, x0, x1, z0, z1);
    if cell_hash(ix, iz).is_multiple_of(8) {
        crack(p, f, ix, iz, x0, x1, z0, z1);
    }
}

/// Project a world quad, cut it to the view, quarter it while it is too long
/// for the winding test, and fill it. Returns `true` when at least one quad
/// landed inside the view.
fn emit(
    p: &mut ArenaPainter<'_, '_>,
    f: Frame,
    world: [[Fixed; 3]; 4],
    color: Color,
    level: u32,
) -> bool {
    let Some(mut poly) = project_quad(f, world) else {
        return false;
    };
    cut_to_view(&mut poly, f.view);
    normalize(&mut poly);
    if poly.n < 4 {
        return false;
    }
    let bounds = poly.bounds();
    if bounds.w < Fixed::from_ratio(1, 2) || bounds.h < Fixed::from_ratio(1, 2) {
        return false;
    }
    if bounds.w.max(bounds.h) * f.scale > Fixed::from_int(MAX_EDGE_PX) && level < MAX_SPLITS {
        // Quarter in world space: a planar quad stays exact under bilinear
        // subdivision of its corners, perspective included.
        let mid = |a: [Fixed; 3], b: [Fixed; 3]| {
            [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2, (a[2] + b[2]) / 2]
        };
        let (w0, w1, w2, w3) = (world[0], world[1], world[2], world[3]);
        let (m01, m12, m23, m30) = (mid(w0, w1), mid(w1, w2), mid(w2, w3), mid(w3, w0));
        let c = mid(m01, m23);
        let a = emit(p, f, [w0, m01, c, m30], color, level + 1);
        let b = emit(p, f, [m01, w1, m12, c], color, level + 1);
        let d = emit(p, f, [c, m12, w2, m23], color, level + 1);
        let e = emit(p, f, [m30, c, m23, w3], color, level + 1);
        return a || b || d || e;
    }
    let mut drawn = false;
    let mut i = 1;
    while i + 2 < poly.n {
        p.quad(
            [poly.pts[0], poly.pts[i], poly.pts[i + 1], poly.pts[i + 2]],
            color,
        );
        drawn = true;
        i += 2;
    }
    drawn
}

/// Cut a world quad at the near plane and project what is left. `None` when
/// nothing is in front of the camera.
fn project_quad(f: Frame, world: [[Fixed; 3]; 4]) -> Option<Poly> {
    let mut space = [[Fixed::ZERO; 3]; MAX_CORNERS];
    let mut count = 0;
    let mut prev = to_camera(f.cam, world[3]);
    let mut prev_in = prev[2] >= f.near;
    for corner in &world {
        let cur = to_camera(f.cam, *corner);
        let cur_in = cur[2] >= f.near;
        if cur_in != prev_in {
            // The two ends straddle the plane, so the divisor is not zero.
            let t = (f.near - prev[2]) / (cur[2] - prev[2]);
            space[count] = [
                prev[0] + (cur[0] - prev[0]) * t,
                prev[1] + (cur[1] - prev[1]) * t,
                f.near,
            ];
            count += 1;
        }
        if cur_in {
            space[count] = cur;
            count += 1;
        }
        prev = cur;
        prev_in = cur_in;
    }
    if count < 3 {
        return None;
    }
    let mut poly = Poly::empty();
    for c in &space[..count] {
        let (pt, _) = project_camera_space(f.cam, f.view, c[0], c[1], c[2])?;
        poly.push(pt);
    }
    Some(poly)
}

/// Sutherland–Hodgman against the four view edges, so every corner the
/// rasterizer sees lies inside the frame.
fn cut_to_view(poly: &mut Poly, view: Rect) {
    let left = view.x;
    let right = view.x + view.w;
    let top = view.y;
    let bottom = view.y + view.h;
    let mut out = Poly::empty();
    for edge in 0..4 {
        if poly.n == 0 {
            break;
        }
        out.n = 0;
        let mut prev = poly.pts[poly.n - 1];
        for &cur in &poly.pts[..poly.n] {
            let (prev_in, cur_in) = match edge {
                0 => (prev.x >= left, cur.x >= left),
                1 => (prev.x <= right, cur.x <= right),
                2 => (prev.y >= top, cur.y >= top),
                _ => (prev.y <= bottom, cur.y <= bottom),
            };
            if prev_in != cur_in {
                // Straddling the edge: the divisor is not zero.
                let t = match edge {
                    0 => (left - prev.x) / (cur.x - prev.x),
                    1 => (right - prev.x) / (cur.x - prev.x),
                    2 => (top - prev.y) / (cur.y - prev.y),
                    _ => (bottom - prev.y) / (cur.y - prev.y),
                };
                out.push(Point::new(
                    prev.x + (cur.x - prev.x) * t,
                    prev.y + (cur.y - prev.y) * t,
                ));
            }
            if cur_in {
                out.push(cur);
            }
            prev = cur;
        }
        *poly = out;
    }
}

/// Drop corners that sit on their predecessor and add one on the longest edge
/// when the count is odd, so the polygon fills as quads with no zero-length
/// edge (a degenerate edge leaves the whole quad half transparent).
fn normalize(poly: &mut Poly) {
    let quarter = Fixed::from_ratio(1, 4);
    let gap = |a: Point, b: Point| (b.x - a.x).abs().max((b.y - a.y).abs());
    let mut i = 0;
    while i < poly.n && poly.n > 3 {
        let next = (i + 1) % poly.n;
        if gap(poly.pts[i], poly.pts[next]) >= quarter {
            i += 1;
            continue;
        }
        for k in next..poly.n - 1 {
            poly.pts[k] = poly.pts[k + 1];
        }
        poly.n -= 1;
    }
    if poly.n < 3 {
        poly.n = 0;
        return;
    }
    if poly.n.is_multiple_of(2) {
        return;
    }
    let mut best = 0;
    let mut longest = Fixed::ZERO;
    for k in 0..poly.n {
        let span = gap(poly.pts[k], poly.pts[(k + 1) % poly.n]);
        if span > longest {
            longest = span;
            best = k;
        }
    }
    let a = poly.pts[best];
    let b = poly.pts[(best + 1) % poly.n];
    for k in (best + 1..poly.n).rev() {
        poly.pts[k + 1] = poly.pts[k];
    }
    poly.pts[best + 1] = Point::new((a.x + b.x) / 2, (a.y + b.y) / 2);
    poly.n += 1;
}

/// A world segment cut at the near plane, projected and cut to the view, so the
/// stroker never sees a span outside the frame.
fn world_segment(f: Frame, a: [Fixed; 3], b: [Fixed; 3]) -> Option<(Point, Point)> {
    let (mut ca, mut cb) = (to_camera(f.cam, a), to_camera(f.cam, b));
    if ca[2] < f.near || cb[2] < f.near {
        if ca[2] < f.near && cb[2] < f.near {
            return None;
        }
        let t = (f.near - ca[2]) / (cb[2] - ca[2]);
        let cut = [
            ca[0] + (cb[0] - ca[0]) * t,
            ca[1] + (cb[1] - ca[1]) * t,
            f.near,
        ];
        if ca[2] < f.near {
            ca = cut;
        } else {
            cb = cut;
        }
    }
    let (pa, _) = project_camera_space(f.cam, f.view, ca[0], ca[1], ca[2])?;
    let (pb, _) = project_camera_space(f.cam, f.view, cb[0], cb[1], cb[2])?;
    clip_segment(f.view, pa, pb)
}

/// Liang–Barsky: the part of segment `a`→`b` that lies inside the view.
fn clip_segment(view: Rect, a: Point, b: Point) -> Option<(Point, Point)> {
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let (mut t0, mut t1) = (Fixed::ZERO, Fixed::ONE);
    let edges = [
        (-dx, a.x - view.x),
        (dx, view.x + view.w - a.x),
        (-dy, a.y - view.y),
        (dy, view.y + view.h - a.y),
    ];
    for (p, q) in edges {
        if p.is_zero() {
            if q < Fixed::ZERO {
                return None;
            }
            continue;
        }
        let r = q / p;
        if p < Fixed::ZERO {
            if r > t1 {
                return None;
            }
            t0 = t0.max(r);
        } else {
            if r < t0 {
                return None;
            }
            t1 = t1.min(r);
        }
    }
    Some((
        Point::new(a.x + dx * t0, a.y + dy * t0),
        Point::new(a.x + dx * t1, a.y + dy * t1),
    ))
}

/// Deterministic flecks per slab, sized by the perspective scale where they
/// sit so they shrink with distance.
#[allow(clippy::too_many_arguments)]
fn flecks(
    p: &mut ArenaPainter<'_, '_>,
    f: Frame,
    ix: i32,
    iz: i32,
    x0: Fixed,
    x1: Fixed,
    z0: Fixed,
    z1: Fixed,
) {
    for k in 0..3 {
        let h = cell_hash(ix * 4 + k, iz);
        if h & 3 == 0 {
            continue;
        }
        let world_r =
            Fixed::from_int(TILE) / Fixed::from_int(FLECK_DIVISOR + ((h >> 16) % 28) as i32);
        let u = Fixed::from_ratio((h & 0xFF) as i32, 256);
        let v = Fixed::from_ratio(((h >> 8) & 0xFF) as i32, 256);
        let c = to_camera(f.cam, [x0 + (x1 - x0) * u, Fixed::ZERO, z0 + (z1 - z0) * v]);
        let Some((pt, px)) = project_camera_space(f.cam, f.view, c[0], c[1], c[2]) else {
            continue;
        };
        if pt.x < f.view.x
            || pt.x > f.view.x + f.view.w
            || pt.y < f.view.y
            || pt.y > f.view.y + f.view.h
        {
            continue;
        }
        let r = (world_r * px).max(Fixed::ONE);
        let tone = if (h >> 24) & 1 == 0 {
            theme().fleck_dark
        } else {
            theme().fleck_light
        };
        p.fill(
            Rect::new(pt.x - r, pt.y - r, r * 2, r * 2),
            tone,
            Fixed::ZERO,
        );
    }
}

/// Two-segment crack across one slab, anchored to the cell hash.
#[allow(clippy::too_many_arguments)]
fn crack(
    p: &mut ArenaPainter<'_, '_>,
    f: Frame,
    ix: i32,
    iz: i32,
    x0: Fixed,
    x1: Fixed,
    z0: Fixed,
    z1: Fixed,
) {
    let h = cell_hash(ix + 7919, iz - 104_729);
    let at = |bits: u32| Fixed::from_ratio((bits & 0xFF) as i32, 256);
    let world = [
        [
            x0 + (x1 - x0) * at(h),
            Fixed::ZERO,
            z0 + (z1 - z0) * at(h >> 8),
        ],
        [
            x0 + (x1 - x0) * at(h >> 16),
            Fixed::ZERO,
            z0 + (z1 - z0) * at(h >> 24),
        ],
        [
            x0 + (x1 - x0) * at(h.rotate_left(5)),
            Fixed::ZERO,
            z0 + (z1 - z0) * at(h.rotate_left(13)),
        ],
    ];
    for pair in world.windows(2) {
        let Some((a, b)) = world_segment(f, pair[0], pair[1]) else {
            return;
        };
        p.line(a, b, theme().crack, Fixed::ONE);
    }
}

/// Tile seams over the whole arena: they carry the floor's structure at
/// distances where the bevel strips shrink below a pixel.
fn grid(p: &mut ArenaPainter<'_, '_>, f: Frame, aw: Fixed, ah: Fixed) {
    let tile = Fixed::from_int(TILE);
    let mut x = Fixed::ZERO;
    while x <= aw {
        if let Some((a, b)) = world_segment(f, [x, Fixed::ZERO, Fixed::ZERO], [x, Fixed::ZERO, ah])
        {
            p.line(a, b, theme().grid, Fixed::ONE);
        }
        x += tile;
    }
    let mut z = Fixed::ZERO;
    let mut row = 0;
    while z <= ah {
        if let Some((a, b)) = world_segment(f, [Fixed::ZERO, Fixed::ZERO, z], [aw, Fixed::ZERO, z])
        {
            p.line(a, b, theme().grid, Fixed::ONE);
        }
        // Offset brick courses: half-tile vertical seams on odd rows.
        if theme().seam == 1 && row & 3 == 1 {
            let mut bx = tile / 2;
            while bx < aw {
                if let Some((a, b)) = world_segment(
                    f,
                    [bx, Fixed::ZERO, z],
                    [bx, Fixed::ZERO, (z + tile).min(ah)],
                ) {
                    p.line(a, b, theme().grid, Fixed::ONE);
                }
                bx += tile;
            }
        }
        z += tile;
        row += 1;
    }
}

/// The arena's far walls: the inner faces the eye is in front of, rising with
/// the rig's third-person weight so they grow in as the camera drops. The near
/// wall is left out; it would sit between the eye and the actors, and the
/// vector layer paints under the stage.
fn walls(p: &mut ArenaPainter<'_, '_>, f: Frame, height: Fixed, aw: Fixed, ah: Fixed) {
    let Some(distance) = f.cam.focal_distance else {
        return;
    };
    if height <= Fixed::ONE {
        return;
    }
    let reach = distance * Fixed::cos_deg(f.cam.pitch);
    let eye = [
        f.cam.center[0] - Fixed::sin_deg(f.cam.yaw) * reach,
        f.cam.center[2] - Fixed::cos_deg(f.cam.yaw) * reach,
    ];
    if eye[1] > Fixed::ZERO {
        wall(p, f, [Fixed::ZERO, Fixed::ZERO], [aw, Fixed::ZERO], height);
    }
    if eye[1] < ah {
        wall(p, f, [Fixed::ZERO, ah], [aw, ah], height);
    }
    if eye[0] > Fixed::ZERO {
        wall(p, f, [Fixed::ZERO, Fixed::ZERO], [Fixed::ZERO, ah], height);
    }
    if eye[0] < aw {
        wall(p, f, [aw, Fixed::ZERO], [aw, ah], height);
    }
}

fn wall(p: &mut ArenaPainter<'_, '_>, f: Frame, a: [Fixed; 2], b: [Fixed; 2], height: Fixed) {
    emit(
        p,
        f,
        [
            [a[0], Fixed::ZERO, a[1]],
            [b[0], Fixed::ZERO, b[1]],
            [b[0], height, b[1]],
            [a[0], height, a[1]],
        ],
        theme().wall,
        0,
    );
    // Lit cap along the top edge.
    if let Some((p0, p1)) = world_segment(f, [a[0], height, a[1]], [b[0], height, b[1]]) {
        p.line(p0, p1, theme().wall_cap, Fixed::from_int(2));
    }
}
