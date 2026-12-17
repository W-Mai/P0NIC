//! Room-specific floor markings. Pack one stamp and a quarter turn into
//! each floor cell. Ink is premultiplied *before* mip generation, so the
//! far end of a runway fades smoothly through oblique camera angles.
use crate::materials::{
    FLOOR_TILE_SIZE,
    mip::{Filter, Tile},
};
use crate::sim::{FloorZone, FloorZoneKind, RoomDef, RoomKind, TileKind, TowerState};
use std::sync::OnceLock;

#[derive(Clone, Copy)]
#[repr(u8)]
enum Print {
    Exit,
    Runner,
    Velvet,
    Locker,
    Coffee,
    Mosaic,
    Diagram,
    Mat,
    Cable,
    Circuit,
    Slalom,
    Weave,
    Arena,
    Crest,
}

const PRINTS: [Print; 14] = {
    use Print::*;
    [
        Exit, Runner, Velvet, Locker, Coffee, Mosaic, Diagram, Mat, Cable, Circuit, Slalom, Weave,
        Arena, Crest,
    ]
};

pub(super) struct Plan {
    room: RoomDef,
    variant: u8,
}
impl Plan {
    pub(super) fn new(t: &TowerState, room: RoomDef) -> Self {
        Self {
            room,
            variant: t.interior_variant(room),
        }
    }

    pub(super) fn stamp(&self, t: &TowerState, c: usize, r: usize) -> u8 {
        use Print::*;
        use RoomKind::*;
        let rm = self.room;
        if rm.rim(c, r) || t.tile(c, r) != TileKind::Floor {
            return 0;
        }
        let mark = |p: Print, turn: u8| 1 + (p as u8) * 4 + turn;
        // Keep wayfinding independent of the destination's identity. No
        // arrows to sealed vaults or to secret, still-unbroken seams.
        for (turn, (a, b)) in [(c, r - 1), (c + 1, r), (c, r + 1), (c - 1, r)]
            .into_iter()
            .enumerate()
        {
            if rm.rim(a, b) && t.tile(a, b) == TileKind::DoorOpen {
                return mark(Exit, turn as u8);
            }
        }
        let x = c as i32 - i32::from(rm.x0);
        let y = r as i32 - i32::from(rm.y0);
        let (w, h) = (i32::from(rm.w), i32::from(rm.h));
        let (dx, dy) = (2 * x + 1 - w, 2 * y + 1 - h);
        let (a, b) = (dx.abs(), dy.abs());
        let column = (x + i32::from(self.variant)).rem_euclid(4);
        let row = (y + i32::from(self.variant)).rem_euclid(3);
        match rm.kind {
            Atrium if a <= 1 => mark(Runner, 0),
            Atrium if b < 2 && a <= 5 => mark(Mat, 1),
            Vault if b <= 1 => mark(Velvet, 1),
            Vault if a > 4 => mark(Locker, 0),
            Secret if a >= w - 4 => mark(Locker, if dx < 0 { 3 } else { 1 }),
            CombatPantry if column == 1 && b >= h - 4 => mark(Coffee, (y % 4) as u8),
            CombatPantry if self.variant == 1 && a >= w - 4 || self.variant != 1 && b >= h - 4 => {
                mark(Mosaic, 0)
            }
            CombatMeeting if (b >= h - 4 && a <= 4) || (self.variant == 2 && a == w - 3) => {
                mark(Mat, 1)
            }
            CombatMeeting if b <= 1 && (2..=4).contains(&a) => {
                mark(Diagram, if dx < 0 { 0 } else { 2 })
            }
            CombatCubicles if b >= h - 4 && column != 0 => mark(Mat, 1),
            CombatCubicles if a >= 4 && column == 1 => mark(Cable, 0),
            ServerRack if b == h - 3 => mark(Cable, if dy > 0 { 1 } else { 3 }),
            ServerRack if a <= 1 && row != 0 => mark(Circuit, 0),
            EliteTrial if (b == h - 3 && a > 1) || (self.variant == 1 && a == w - 3) => {
                mark(Slalom, if dx > 0 { 3 } else { 1 })
            }
            BreakLounge if b >= h - 4 && a > 1 => mark(Weave, 0),
            BreakLounge if a <= 1 && b <= 1 => mark(Coffee, 0),
            BossHall if b <= 1 && a <= 1 => mark(Crest, 0),
            BossHall if a == w - 3 || b == h - 3 => mark(Arena, u8::from(a != w - 3)),
            BossHall if (3..=6).contains(&a) && b <= 1 => mark(Slalom, if dx > 0 { 3 } else { 1 }),
            _ => 0,
        }
    }

    pub(super) fn stamp_with_zones(
        &self,
        t: &TowerState,
        zones: &[FloorZone],
        c: usize,
        r: usize,
    ) -> u8 {
        let base = self.stamp(t, c, r);
        // Never cover doorway Exit arrows (`1..=4`).
        if (1..=4).contains(&base) {
            return base;
        }
        let cx = (c as i32) * crate::sim::TOWER_TILE + crate::sim::TOWER_TILE / 2;
        let cy = (r as i32) * crate::sim::TOWER_TILE + crate::sim::TOWER_TILE / 2;
        let z_mark = zone_stamp(zones, Some(self.room.id), cx, cy);
        if z_mark != 0 {
            return z_mark;
        }
        // When furniture-bound FloorZones are present in this room, suppress legacy
        // coordinate-hardcoded carpets (keep BossHall crest/arena floor markings intact).
        let has_room_zones = zones.iter().any(|z| z.active && z.room_id == self.room.id);
        if has_room_zones && self.room.kind != RoomKind::BossHall {
            0
        } else {
            base
        }
    }
}

/// Resolve an inlay stamp ID directly from active `FloorZone` rectangles bound to
/// spawned furniture clusters (`0` if the tile center lies outside all zones).
pub(super) fn zone_stamp(zones: &[FloorZone], room_id: Option<u8>, wx: i32, wy: i32) -> u8 {
    use Print::*;
    let mark = |p: Print, turn: u8| 1 + (p as u8) * 4 + turn;
    let mut best = 0u8;
    for z in zones {
        if !z.active {
            continue;
        }
        if let Some(rid) = room_id
            && z.room_id != rid
        {
            continue;
        }
        let x0 = i32::from(z.x);
        let y0 = i32::from(z.y);
        let x1 = x0 + i32::from(z.w);
        let y1 = y0 + i32::from(z.h);
        if wx < x0 || wx >= x1 || wy < y0 || wy >= y1 {
            continue;
        }
        best = match z.kind {
            FloorZoneKind::None => 0,
            FloorZoneKind::CarpetWork => mark(Mat, 1),
            FloorZoneKind::CarpetBoard => {
                let zcx = (x0 + x1) / 2;
                let zcy = (y0 + y1) / 2;
                if (wx - zcx).abs() <= 40 && (wy - zcy).abs() <= 40 {
                    mark(Diagram, 0)
                } else {
                    mark(Velvet, 1)
                }
            }
            FloorZoneKind::TilePantry => mark(Mosaic, 0),
            FloorZoneKind::ColdAisle => mark(Circuit, u8::from(z.w >= z.h)),
            FloorZoneKind::CarpetReception => mark(Runner, 0),
            FloorZoneKind::CarpetLounge => mark(Weave, 0),
            FloorZoneKind::Caution => mark(Slalom, 0),
        };
    }
    best
}

/// Deterministic content hash of active `FloorZone`s for the Classic floor cache key.
pub(super) fn zones_hash(zones: &[FloorZone]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for z in zones {
        if !z.active {
            continue;
        }
        for b in [
            z.kind as u8,
            z.room_id,
            z.x as u8,
            (z.x >> 8) as u8,
            z.y as u8,
            (z.y >> 8) as u8,
            z.w as u8,
            (z.w >> 8) as u8,
            z.h as u8,
            (z.h >> 8) as u8,
        ] {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x100_0000_01b3);
        }
    }
    h
}

/// 4-Act full-floor office zone inlays for Classic 20-Wave (`1600×1000`, `20×12` tiles):
/// when `has_zones` is true (live `FloorZone` carpets bound directly to furniture pods),
/// only paints the clean architectural corridor guides so no phantom mosaic/carpet ever
/// floats away from its matching furniture group.
pub(super) fn classic_stamp(
    wave: u32,
    ix: i32,
    iz: i32,
    aw_tiles: i32,
    ah_tiles: i32,
    has_zones: bool,
) -> u8 {
    use Print::*;
    let mark = |p: Print, turn: u8| 1 + (p as u8) * 4 + turn;
    let act = ((wave.saturating_sub(1)) / 5).min(3) as u8;
    let cx = aw_tiles / 2;
    let cz = ah_tiles / 2;
    let dx = (ix - cx).min(ix - (cx - 1)).abs();
    let dz = (iz - cz).min(iz - (cz - 1)).abs();
    let border = ix == 0 || iz == 0 || ix >= aw_tiles - 1 || iz >= ah_tiles - 1;
    if has_zones {
        return match act {
            0 => {
                if dx == 0 && !border {
                    mark(Runner, 0)
                } else {
                    0
                }
            }
            1 => {
                if dz == 0 && !border {
                    mark(Runner, 1)
                } else {
                    0
                }
            }
            2 => {
                if dx == 0 && !border {
                    mark(Circuit, 0)
                } else if dz == 0 && dx >= 2 && !border {
                    mark(Circuit, 1)
                } else {
                    0
                }
            }
            _ => {
                if dx == 0 && dz == 0 {
                    mark(Crest, 0)
                } else if border {
                    mark(Arena, u8::from(iz == 0 || iz >= ah_tiles - 1))
                } else {
                    0
                }
            }
        };
    }
    match act {
        // Act I (W1–5): Open office carpets + center lobby runner + NE pantry mosaic
        0 => {
            if dx == 0 && !border {
                mark(Runner, 0)
            } else if ix >= cx + 2 && iz <= cz - 2 && !border {
                if ix == cx + 4 && iz == cz - 3 {
                    mark(Coffee, 0)
                } else {
                    mark(Mosaic, 0)
                }
            } else if !border && dx >= 2 && dz >= 2 {
                mark(Mat, 1)
            } else {
                0
            }
        }
        // Act II (W6–10): Boardroom rugs + panoramic cafe mosaic + weave lounge
        1 => {
            if dz == 0 && !border {
                mark(Runner, 1)
            } else if ix >= cx + 2 && iz <= cz - 2 && !border {
                if (ix + iz) % 5 == 0 {
                    mark(Coffee, (ix & 3) as u8)
                } else {
                    mark(Mosaic, 0)
                }
            } else if ix <= cx - 3 && iz >= cz + 2 && !border {
                mark(Weave, 0)
            } else if !border && dx >= 2 && dz >= 2 {
                if dx == 4 && dz == 3 {
                    mark(Diagram, 0)
                } else {
                    mark(Mat, 1)
                }
            } else {
                0
            }
        }
        // Act III (W11–15): Datacenter hot/cold cable trays & central cyan circuit spine
        2 => {
            if dx == 0 && !border {
                mark(Circuit, 0)
            } else if !border && dz >= 2 && (ix == 3 || ix == 6 || ix == 13 || ix == 16) {
                mark(Cable, 0)
            } else if !border && dz == 0 && dx >= 2 {
                mark(Circuit, 1)
            } else {
                0
            }
        }
        // Act IV (W16–20): Executive velvet aisle, central crest & war-room border
        _ => {
            if dx == 0 && dz == 0 {
                mark(Crest, 0)
            } else if (dx == 0 || dz == 0) && !border {
                mark(Velvet, u8::from(dz == 0))
            } else if border {
                mark(Arena, u8::from(iz == 0 || iz >= ah_tiles - 1))
            } else if dx >= 3 && dz >= 2 {
                mark(Mat, 1)
            } else {
                0
            }
        }
    }
}

type Rgb = [u8; 3];
const CLEAR: [u8; 4] = [0; 4];
fn ink(c: Rgb, a: u8) -> [u8; 4] {
    let [r, g, b] = c.map(|s| ((u16::from(s) * u16::from(a) + 128) >> 8) as u8);
    [r, g, b, a]
}

fn draw(p: Print, x: i32, y: i32) -> [u8; 4] {
    use Print::*;
    let (u, v) = ((x - 23).abs(), (y - 23).abs());
    let d = u + v;
    let edge = x.min(47 - x).min(y.min(47 - y));
    let weave = ((x / 3 + y / 3) & 1) as u8;
    const SKY: Rgb = [95, 203, 220];
    const GOLD: Rgb = [237, 179, 98];
    const DARK: Rgb = [18, 22, 41];
    const IVORY: Rgb = [198, 202, 180];
    const RUST: Rgb = [192, 91, 36];
    const MINT: Rgb = [90, 183, 134];
    match p {
        Exit => {
            // A pair of discreet floor arrows. Leave the actual door
            // and any optional sensor signals brighter than the paint.
            if u <= 11 && matches!(y-u/2,14..=16|21..=23) {
                ink(SKY, 106)
            } else if (17..=18).contains(&u) && (9..=33).contains(&y) {
                ink(SKY, 65)
            } else {
                CLEAR
            }
        }
        Runner => {
            if matches!(u, 18 | 21) {
                ink(SKY, 86)
            } else if d == 7 || d == 12 || d <= 2 {
                ink([139, 188, 222], 73)
            } else {
                ink([33, 62, 105], 142 + weave * 10)
            }
        }
        Velvet => {
            if matches!(u, 17 | 18 | 22) || d == 12 || d == 13 || d <= 3 {
                ink(GOLD, 144)
            } else if d == 10 || u == 16 {
                ink([55, 17, 32], 184)
            } else {
                ink([112, 32, 59], 167 + weave * 12)
            }
        }
        Locker => {
            if (3..=6).contains(&edge) && (x - y).rem_euclid(12) < 6 {
                ink(GOLD, 76)
            } else if edge < 8 {
                ink(DARK, 110)
            } else {
                CLEAR
            }
        }
        Coffee => {
            // A broken cup ring with a handle print and two small drips.
            let r = (x - 21).pow(2) * 3 + (y - 25).pow(2) * 4;
            if (476..=618).contains(&r) && !(x < 19 && y > 30)
                || (x - 36).pow(2) + (y - 12).pow(2) < 10
                || (x - 39).pow(2) + (y - 17).pow(2) < 4
            {
                ink([146, 76, 48], 146)
            } else if r < 476 {
                ink([128, 64, 40], 47)
            } else {
                CLEAR
            }
        }
        Mosaic => {
            if x % 12 == 0 || y % 12 == 0 {
                ink([32, 23, 42], 106)
            } else if (x / 12 + y / 12) % 2 == 0 {
                ink([207, 159, 109], 83)
            } else {
                ink([91, 48, 48], 103)
            }
        }
        Diagram => {
            let boxes = [(9, 20), (30, 10), (30, 30)];
            if boxes
                .iter()
                .any(|&(a, b)| ((x - a).abs() - 4).max((y - b).abs() - 4) == 0)
            {
                ink(IVORY, 145)
            } else if x == 20 && (10..=30).contains(&y)
                || matches!(y, 10 | 30) && (20..26).contains(&x)
                || y == 20 && (13..20).contains(&x)
            {
                ink(SKY, 138)
            } else if edge >= 3 {
                ink([37, 59, 76], 107)
            } else {
                CLEAR
            }
        }
        Mat => {
            if edge == 3 && (u > 14 && v > 14) {
                ink([158, 186, 226], 136)
            } else if edge == 2 {
                ink([74, 108, 156], 144)
            } else if edge >= 3 {
                ink([38, 62, 102], 150 + weave * 12)
            } else {
                CLEAR
            }
        }
        Cable => {
            let k = (y - 24).abs().min(18) / 3;
            let rail = if y % 24 < 4 && (10..=36).contains(&x) {
                Some([96, 107, 132])
            } else {
                None
            };
            if let Some(c) = rail {
                ink(c, 144)
            } else if matches!(x-k,12..=14|27..=29) {
                ink(DARK, 212)
            } else if matches!(x - k, 10..=11) {
                ink(RUST, 184)
            } else if matches!(x - k, 25..=26) {
                ink([67, 142, 167], 176)
            } else if (5..=42).contains(&x) {
                ink(DARK, 84)
            } else {
                CLEAR
            }
        }
        Circuit => {
            if ((u - 8).abs() <= 1 && v > 11)
                || (d == 18 && u >= 8)
                || (u == 18 && v <= 2)
                || d == 6
            {
                ink(SKY, 112)
            } else {
                CLEAR
            }
        }
        Slalom => {
            if u <= 13 && matches!(y-u/2,10..=14|20..=24|30..=34) {
                ink([231, 100, 81], 110)
            } else if u == 18 && (6..=42).contains(&y) {
                ink(IVORY, 74)
            } else {
                CLEAR
            }
        }
        Weave => {
            if d == 10 || d == 12 || d == 19 || edge == 3 {
                ink([193, 177, 112], 98)
            } else if d <= 5 && (u < 2 || v < 2) {
                ink(MINT, 172)
            } else {
                ink([21, 89, 84], 144 + weave * 16)
            }
        }
        Arena => {
            if matches!(u, 15..=16 | 20) {
                ink([217, 75, 77], 130)
            } else if u > 16 {
                ink(DARK, 95)
            } else if u < 11 && y > 21 && y < 25 {
                ink([169, 123, 96], 92)
            } else {
                CLEAR
            }
        }
        Crest => {
            if matches!(d,12..=13|18..=19) || (u <= 2 && (v <= 2 || v > 5 && v < 11)) {
                ink(GOLD, 119)
            } else if d < 18 {
                ink([116, 23, 41], 175)
            } else {
                CLEAR
            }
        }
    }
}

pub(super) fn sheets() -> &'static [Tile; PRINTS.len()] {
    static SHEETS: OnceLock<[Tile; PRINTS.len()]> = OnceLock::new();
    SHEETS.get_or_init(|| {
        PRINTS.map(|p| {
            const {
                assert!(FLOOR_TILE_SIZE == 48);
            }
            let mut rgba = Vec::with_capacity(48 * 48 * 4);
            for y in 0..48 {
                for x in 0..48 {
                    rgba.extend_from_slice(&draw(p, x, y));
                }
            }
            let mut mip = Tile::default();
            mip.rebuild(&rgba, FLOOR_TILE_SIZE);
            mip
        })
    })
}

#[inline]
pub(super) fn over(
    tiles: &[Tile],
    id: u8,
    uv: (usize, usize),
    f: Filter,
    base: [u8; 4],
) -> [u8; 4] {
    let tag = id - 1;
    let (x, y) = uv;
    let (u, v) = match tag & 3 {
        1 => (y, 65535 - x),
        2 => (65535 - x, 65535 - y),
        3 => (65535 - y, x),
        _ => (x, y),
    };
    let [r, g, b, a] = f.sample(&tiles[usize::from(tag >> 2)], u, v);
    let back = |i: usize| ((u32::from(base[i]) * (256 - u32::from(a))) >> 8) as u8;
    [
        back(0).saturating_add(r),
        back(1).saturating_add(g),
        back(2).saturating_add(b),
        base[3],
    ]
}
