//! Industrial fittings on the same mip chains and world grid as the room.
//! A run of missing tiles shares a single lip, with no walkable-looking
//! seam in the middle. The stripe follows the *outer* edges only.
use std::sync::OnceLock;

use crate::materials::{
    FLOOR_TILE_SIZE, WALL_TILE_SIZE,
    mip::{Filter, Tile},
};
use crate::sim::{TileKind, TowerState};
use mirui::render::texture::{ColorFormat, Texture};

type Rgb = [i32; 3];
const STEEL: Rgb = [68, 77, 108];
const BLACK: Rgb = [9, 11, 24];
const GOLD: Rgb = [234, 161, 60];
fn mix(a: Rgb, b: Rgb, percent: i32) -> Rgb {
    core::array::from_fn(|i| (a[i] * (100 - percent) + b[i] * percent) / 100)
}
fn shade(a: Rgb, pct: i32) -> Rgb {
    mix([0; 3], a, pct)
}
fn rgba(c: Rgb, alpha: u8) -> [u8; 4] {
    [
        c[0].clamp(0, 255) as u8,
        c[1].clamp(0, 255) as u8,
        c[2].clamp(0, 255) as u8,
        alpha,
    ]
}

pub(in crate::view::arena) struct Surface {
    pub mip: Tile,
    pixels: Vec<u8>,
}
impl Surface {
    fn new(n: u16, draw: impl Fn(i32, i32) -> [u8; 4]) -> Self {
        let mut pixels = Vec::with_capacity(usize::from(n).pow(2) * 4);
        for y in 0..i32::from(n) {
            for x in 0..i32::from(n) {
                pixels.extend_from_slice(&draw(x, y));
            }
        }
        let mut mip = Tile::default();
        mip.rebuild(&pixels, n);
        if n != WALL_TILE_SIZE {
            pixels = Vec::new();
        }
        Self { mip, pixels }
    }

    pub(in crate::view::arena) fn face(&self) -> Option<Texture<'_>> {
        Texture::from_ref(
            &self.pixels,
            WALL_TILE_SIZE,
            WALL_TILE_SIZE,
            ColorFormat::RGBA8888,
        )
        .ok()
    }
}

pub(in crate::view::arena) struct Kit {
    gaps: [Tile; 7],
    beds: [Tile; 2],
    liner: Tile,
    plinth: Tile,
    pub pier: Surface,
    pub brace: Surface,
    pub glass: Surface,
    pub cap: Surface,
    pub window: Surface,
    pub pane_cap: Surface,
    pub laser_gate: Surface,
}

pub(in crate::view::arena) fn kit(floor: u8) -> &'static Kit {
    static KITS: [OnceLock<Kit>; 8] = [const { OnceLock::new() }; 8];
    KITS[usize::from(floor).min(7)].get_or_init(|| {
        let accent = match floor {
            1 => [87, 170, 248],
            2 => [51, 222, 216],
            3 => [178, 133, 255],
            4 => [255, 202, 111],
            5 => [251, 104, 68],
            6 => [218, 86, 250],
            7 => [67, 249, 154],
            _ => [91, 190, 239],
        };
        let gap = |i: usize| {
            Surface::new(FLOOR_TILE_SIZE, |x, y| {
                rgba(shaft(x, y, floor, accent, [0, 1, 2, 3, 4, 8, 12][i]), 255)
            })
            .mip
        };
        Kit {
            gaps: core::array::from_fn(gap),
            beds: core::array::from_fn(|i| {
                Surface::new(FLOOR_TILE_SIZE, |x, y| {
                    rgba(well_bed(x, y, floor, accent, i == 1), 255)
                })
                .mip
            }),
            liner: Surface::new(FLOOR_TILE_SIZE, |x, y| {
                rgba(lining(x, y, accent, floor), 255)
            })
            .mip,
            plinth: Surface::new(FLOOR_TILE_SIZE, |x, y| rgba(duct(x, y, accent), 255)).mip,
            pier: Surface::new(WALL_TILE_SIZE, |x, y| rgba(panel(x, y, accent, true), 255)),
            brace: Surface::new(WALL_TILE_SIZE, |x, y| rgba(panel(x, y, accent, false), 255)),
            glass: Surface::new(WALL_TILE_SIZE, |x, y| glazing(x, y, false)),
            cap: Surface::new(WALL_TILE_SIZE, |x, y| rgba(crown(x, y, accent), 255)),
            window: Surface::new(WALL_TILE_SIZE, |x, y| glazing(x, y, true)),
            pane_cap: Surface::new(WALL_TILE_SIZE, frosted_glass_cap),
            laser_gate: Surface::new(WALL_TILE_SIZE, crimson_laser_gate),
        }
    })
}

// Continue each floor ray below the safety lip. A sloping view sees the
// far wall first, then cables and machinery recessed below walking height.
// One cache entry is enough because scanlines visit a cell contiguously.
pub(super) struct Recess {
    bias: [f32; 2],
    slope: f32,
    rise: f32,
    last: (usize, usize),
    bounds: [f32; 4],
    lip: usize,
}

impl Recess {
    pub(super) fn new(
        [x, y, z]: [f64; 3],
        [sx, sy, sz]: [f64; 3],
        perspective: f64,
        floor: u8,
    ) -> Self {
        let depth = match floor {
            6 => 54.,
            1 | 4 | 5 => 28.,
            _ => 16.,
        };
        let fraction = depth / (sy + y * perspective).max(0.001);
        let tile = f64::from(crate::sim::TOWER_TILE);
        Self {
            bias: [sx - x * perspective, sz - z * perspective]
                .map(|s| (s * fraction / tile) as f32),
            slope: (fraction * perspective) as f32,
            rise: (-5.0 / depth) as f32,
            last: (usize::MAX, usize::MAX),
            bounds: [0.; 4],
            lip: 0,
        }
    }

    fn enter(&mut self, t: &TowerState, c: usize, r: usize) {
        let gap = |x, y| t.tile(x, y) == TileKind::Gap;
        let (mut x0, mut x1, mut z0, mut z1) = (c, c + 1, r, r + 1);
        while x0 > 0 && gap(x0 - 1, r) {
            x0 -= 1;
        }
        while gap(x1, r) {
            x1 += 1;
        }
        while z0 > 0 && gap(c, z0 - 1) {
            z0 -= 1;
        }
        while gap(c, z1) {
            z1 += 1;
        }
        let side = usize::from(x0 < c) + 2 * usize::from(x1 > c + 1);
        self.lip = if side != 0 {
            side
        } else {
            match usize::from(z1 > r + 1) + 2 * usize::from(z0 < r) {
                0 => 0,
                n => 3 + n,
            }
        };
        self.last = (c, r);
        // A six-texel rim around the entire run, not each tile.
        self.bounds = [
            x0 as f32 + 0.125,
            x1 as f32 - 0.125,
            z0 as f32 + 0.125,
            z1 as f32 - 0.125,
        ];
    }

    pub(super) fn sample(
        &mut self,
        t: &TowerState,
        kit: &Kit,
        (c, r): (usize, usize),
        (fx, fz): (usize, usize),
        filter: Filter,
    ) -> [u8; 4] {
        let x = c as f32 + fx as f32 / 65536.;
        let z = r as f32 + fz as f32 / 65536.;
        let dx = self.bias[0] + x * self.slope;
        let dz = self.bias[1] + z * self.slope;
        if t.tile(c, r) == TileKind::Plinth {
            // Raise the grate 5 units above its base. Keep the projected
            // lip inside this tile at grazing angles so adjacent floor
            // samples need no extra lookup or depth pass.
            let u = x - c as f32;
            let v = z - r as f32;
            let shift = |d: f32| (d * self.rise).clamp(-0.125, 0.125);
            let (du, dv) = (shift(dx), shift(dz));
            let (ax, az) = (exit(u, du, 0.125, 0.875), exit(v, dv, 0.125, 0.875));
            let at = ax.min(az);
            let (tx, tz) = (u + du * at, v + dv * at);
            if at < 0. || !(0.1249..=0.8751).contains(&tx) || !(0.1249..=0.8751).contains(&tz) {
                let [r, g, b, _] = filter.sample(&kit.plinth, fx, 65535 - fz);
                return [r / 3, g / 3, b / 3, 255];
            }
            if at < 1. {
                let along = if ax < az { tz } else { tx };
                return filter.sample(
                    &kit.liner,
                    (along * 65535.) as usize,
                    ((1. - at) * 35500.) as usize,
                );
            }
            let top = |p: f32| ((p - 0.125) * (65535. / 0.75)).clamp(0., 65535.) as usize;
            return filter.sample(&kit.plinth, top(tx), 65535 - top(tz));
        }
        if self.last != (c, r) {
            self.enter(t, c, r);
        }
        let [left, right, near, far] = self.bounds;
        if x <= left || x >= right || z <= near || z >= far {
            return filter.sample(&kit.gaps[self.lip], fx, 65535 - fz);
        }
        let ax = exit(x, dx, left, right);
        let az = exit(z, dz, near, far);
        let uv = |p: f32| ((p * 65536.) as usize) & 65535;
        let at = ax.min(az);
        if at < 1. {
            let along = if ax < az { z + dz * at } else { x + dx * at };
            return filter.sample(&kit.liner, uv(along), (at * 65535.) as usize);
        }
        let bed = &kit.beds[usize::from((1..=3).contains(&self.lip))];
        filter.sample(bed, uv(x + dx), 65535 - uv(z + dz))
    }
}

// Last point in the slab when approaching its top or bottom along a camera ray.
fn exit(p: f32, delta: f32, lo: f32, hi: f32) -> f32 {
    if delta > 0. && p + delta > hi {
        (hi - p) / delta
    } else if delta < 0. && p + delta < lo {
        (lo - p) / delta
    } else {
        1.
    }
}

// Recessed steel, inset service lights and vertical rails. Mip filter these
// like the floor, so the inner ribs stay steady as the camera turns.
fn lining(x: i32, y: i32, accent: Rgb, floor: u8) -> Rgb {
    let steel = mix(STEEL, accent, 12);
    let u = x % 16;
    let color = match (u, y) {
        (_, 0..=2) => BLACK,
        (_, 3..=5) => shade(steel, 85),
        (0 | 1, _) => shade(steel, 90),
        (2 | 3 | 15, _) => BLACK,
        (5..=11, 9..=12) => accent,
        (5..=13, 8..=14) => BLACK,
        (_, 17..=18) => shade(steel, 68),
        (_, 19..=21) => BLACK,
        (6 | 7, 22..=40) if floor == 6 => accent,
        (8..=10, 25..=36) => shade(steel, 32),
        _ => shade(steel, 55),
    };
    shade(color, 100 - y * 2)
}

// The utility well opens downwards. All pipes are below the black inner
// return; the strong four-pixel hazard lip stays readable on a phone.
fn shaft(x: i32, y: i32, floor: u8, accent: Rgb, joins: i32) -> Rgb {
    let mut d = 48;
    for (edge, bit) in [(x, 1), (47 - x, 2), (y, 4), (47 - y, 8)] {
        if joins & bit == 0 {
            d = d.min(edge);
        }
    }
    let edge = if floor == 6 { [102, 238, 255] } else { GOLD };
    let stripe = if (x + 48 - y) % 10 < 5 {
        edge
    } else {
        [33, 29, 43]
    };
    if d <= 5 {
        return match d {
            0 => shade(STEEL, 44),
            1 => mix(STEEL, accent, 42),
            2 | 3 => stripe,
            4 => shade(stripe, 56),
            _ => BLACK,
        };
    }
    BLACK
}

fn well_bed(x: i32, y: i32, floor: u8, accent: Rgb, horizontal: bool) -> Rgb {
    let mut ink = BLACK;
    let dark = mix(BLACK, accent, 12);
    let edge = [102, 238, 255];
    match floor {
        6 => {
            // dropped fragments of the 404 index
            let n = ((x / 2) * 31 + (y / 2) * 23 + ((x / 2) * (y / 2)) * 7) % 173;
            if n < 4 {
                ink = shade(accent, 68);
            }
            if (y == 18 && (9..18).contains(&x)) || (y == 34 && (29..39).contains(&x)) {
                ink = shade(edge, 64);
            }
            if (x == 21 || x == 33) && y % 9 < 5 {
                ink = shade(accent, 35);
            }
        }
        5 => {
            // Lift gear and a pair of counterweight rails
            let (a, b) = ((x - 23).abs(), (y - 27).abs());
            let r = a * a + b * b;
            let tooth = if a < 3 || b < 3 || (a - b).abs() < 3 {
                204
            } else {
                141
            };
            if (84..tooth).contains(&r) || r < 25 || ((a < 2 || b < 2) && r < 115) {
                ink = if !(13..=117).contains(&r) {
                    shade(GOLD, 54)
                } else {
                    shade(accent, 36)
                };
            }
            if x == 9 || x == 38 {
                ink = dark;
            }
        }
        2 | 3 | 7 | 0 => {
            // Bundled amber data lines and an insulated return pipe
            let (u, v) = if horizontal { (y, x) } else { (x, y) };
            let sag = v.min(47 - v) / 6;
            for (p, c) in [(13, GOLD), (18, accent), (31, accent)] {
                let k = u - p - if p < 24 { sag } else { 0 };
                if (0..=if p == 31 { 5 } else { 2 }).contains(&k) {
                    ink = shade(
                        c,
                        match k {
                            0 => 33,
                            1 => 58,
                            2 => 26,
                            _ => 15,
                        },
                    );
                    if (v + 1) % 16 < 3 {
                        ink = shade(STEEL, 63);
                    }
                }
            }
            if floor == 7 && y > 27 && ((x / 4) * 3 + y) % 10 <= 1 {
                ink = mix(ink, accent, 28);
            }
        }
        _ => {
            // Paired cables and distant lift position lights
            if x == 13 || x == 34 {
                ink = shade(STEEL, 65);
            }
            if (x == 19 || x == 28) && y % 12 < 7 {
                ink = shade(accent, 35);
            }
            if y % 12 == 10 && (21..27).contains(&x) {
                ink = shade(edge, 67);
            }
        }
    }
    ink
}

fn duct(x: i32, y: i32, accent: Rgb) -> Rgb {
    let a = x.min(47 - x);
    let b = y.min(47 - y);
    let steel = mix(STEEL, accent, 15);
    if y > 40 && a > 1 {
        return match y {
            41 => shade(steel, 115),
            43 if (10..38).contains(&x) => accent,
            42..46 => shade(steel, 42),
            _ => BLACK,
        };
    }
    if a < 2 || b < 2 || y == 40 {
        return BLACK;
    }
    if a < 4 || y < 4 {
        return mix(steel, [255; 3], 27);
    }
    if (8..34).contains(&y) && a > 7 {
        if !(10..=21).contains(&a) {
            return shade(steel, 79);
        }
        return match y % 5 {
            1 => shade(steel, 125),
            2 => shade(steel, 62),
            _ => BLACK,
        };
    }
    if y == 36 && a < 14 {
        return accent;
    }
    if (y == 6 || y == 37) && a == 6 {
        return [206, 223, 228];
    }
    steel
}

fn panel(x: i32, y: i32, c: Rgb, tall: bool) -> Rgb {
    let a = x.min(31 - x);
    let b = y.min(31 - y);
    let steel = mix(STEEL, c, 19);
    if a == 0 || b == 0 {
        return BLACK;
    }
    if b == 1 || a == 1 {
        return shade(steel, 142);
    }
    if b == 2 {
        return if a > 4 { c } else { shade(steel, 62) };
    }
    if b == 3 || b == 5 {
        return shade(steel, 49);
    }
    if b < 6 {
        return steel;
    }
    if a == 3 || a == 6 {
        return shade(steel, 47);
    }
    if a == 4 {
        return shade(steel, 120);
    }
    if a == 8 && b > 7 {
        return c;
    }
    if tall {
        if a > 9 && a < 13 {
            return shade(steel, 55);
        }
        if a >= 13 && y == 14 {
            return mix(c, [255; 3], 48);
        }
        if a >= 13 && y == 15 {
            return shade(c, 77);
        }
    } else if a > 9 {
        if (y - 15).abs() <= 2 {
            return if (x + y) % 8 < 4 { GOLD } else { BLACK };
        }
        if y % 4 < 2 {
            return shade(steel, 60);
        }
    }
    steel
}

fn crown(x: i32, y: i32, c: Rgb) -> Rgb {
    let a = x.min(31 - x);
    let b = y.min(31 - y);
    let steel = mix(STEEL, c, 15);
    match a.min(b) {
        0 => BLACK,
        1 => shade(steel, 154),
        3 | 8 => shade(steel, 50),
        4 if a.max(b) < 10 => c,
        9 => shade(steel, 134),
        _ if (a - b).abs() < 2 => shade(steel, 69),
        _ => steel,
    }
}

fn glazing(x: i32, y: i32, top: bool) -> [u8; 4] {
    let a = x.min(31 - x);
    let b = y.min(31 - y);
    if a == 0 || b == 0 {
        return rgba(BLACK, 255);
    }
    if a == 1 || b == 1 {
        return rgba([125, 204, 230], 240);
    }
    if a < 4 || b < 4 {
        return rgba([43, 68, 104], 230);
    }
    if a == 4 && b == 4 {
        return rgba(GOLD, 255);
    }
    if !top && (y == 16 || y == 17) {
        return rgba(if x % 8 < 5 { GOLD } else { STEEL }, 197);
    }
    let gloss = (x + y) % 28;
    rgba(
        [113, 226, 248],
        if (7..=9).contains(&gloss) || gloss == 12 {
            128
        } else {
            45
        },
    )
}

/// Frosted cyan roof cap for breakable `TileKind::WallGlass` blocks: bright
/// aluminum-cyan rim + translucent frosted glass interior matching 2D top-down.
fn frosted_glass_cap(x: i32, y: i32) -> [u8; 4] {
    let a = x.min(31 - x);
    let b = y.min(31 - y);
    if a == 0 || b == 0 {
        return rgba([206, 252, 255], 230);
    }
    if a == 1 || b == 1 {
        return rgba([136, 228, 248], 180);
    }
    let gloss = (x + y) % 24;
    if (6..=8).contains(&gloss) || gloss == 11 {
        rgba([216, 250, 255], 150)
    } else {
        rgba([120, 232, 252], 102)
    }
}

/// Crimson combat-lockout laser barrier (`TileKind::DoorLaser`): twin dark
/// industrial jamb pylons with red hazard bars and 3 crackling crimson beams,
/// visually distinct from the gold `WALL_VAULT_GATE` security shutter.
fn crimson_laser_gate(x: i32, y: i32) -> [u8; 4] {
    let pylon = x <= 4 || x >= 27;
    if pylon {
        let px = if x <= 4 { x } else { x - 27 };
        if px == 0 || px == 4 || y == 0 || y == 31 {
            return [18, 16, 32, 255];
        }
        if (2..30).contains(&y) && (y - 2) % 6 <= 2 {
            return [255, 72, 102, 255];
        }
        return [74, 82, 114, 255];
    }
    for by in [6, 15, 24] {
        if y == by {
            if (7..=25).contains(&x) && (x - 7) % 4 < 2 {
                return [255, 232, 238, 255];
            }
            return [255, 92, 120, 255];
        }
        if (y - by).abs() == 1 {
            return [244, 52, 86, 185];
        }
    }
    [224, 38, 72, 54]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joined_tiles_share_the_same_opening_and_the_near_lip_stays_anchored() {
        let kit = kit(2);
        let mut t = TowerState::default();
        t.set_tile(4, 5, TileKind::Gap);
        t.set_tile(5, 5, TileKind::Gap);
        let mut top = Recess::new([0.; 3], [0., 1., 0.], 0., 2);
        let mut side = Recess::new([0.; 3], [0., 0.5, 0.866], 0., 2);
        let f = Filter::new(FLOOR_TILE_SIZE, 0.5);
        let lip = (25000, 3500);
        assert_eq!(
            top.sample(&t, kit, (4, 5), lip, f),
            side.sample(&t, kit, (4, 5), lip, f)
        );
        let centre = (32768, 32768);
        assert_ne!(
            top.sample(&t, kit, (4, 5), centre, f),
            side.sample(&t, kit, (4, 5), centre, f)
        );
        assert_eq!(top.bounds, [4.125, 5.875, 5.125, 5.875]);
        top.enter(&t, 5, 5);
        assert_eq!(top.bounds, [4.125, 5.875, 5.125, 5.875]);
        assert_eq!(top.lip, 1);
        t.set_tile(4, 5, TileKind::Floor);
        t.set_tile(5, 6, TileKind::Gap);
        top.enter(&t, 5, 5);
        assert_eq!(top.bounds, [5.125, 5.875, 5.125, 6.875]);
        assert_eq!(top.lip, 4);
    }

    #[test]
    fn pane_cap_is_translucent_cyan_and_laser_gate_is_crimson() {
        let kit = kit(1);
        let cap_center = frosted_glass_cap(16, 16);
        assert!(cap_center[2] > cap_center[0], "pane_cap must be cool cyan");
        assert!(
            cap_center[3] > 0 && cap_center[3] < 200,
            "pane_cap must stay translucent"
        );
        assert!(kit.pane_cap.face().is_some());

        let beam = crimson_laser_gate(14, 15);
        assert!(
            beam[0] > 220 && beam[0] > beam[1] + 100,
            "laser_gate beams must be crimson"
        );
        let hazard = crimson_laser_gate(2, 3);
        assert!(
            hazard[0] > 220 && hazard[0] > hazard[1] + 100,
            "laser_gate pylons must have crimson hazard stripes"
        );
        assert!(kit.laser_gate.face().is_some());
    }
}
