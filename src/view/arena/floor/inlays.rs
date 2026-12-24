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
    // 1F Atrium zero-text Isaac-style floor tutorial inlays (4 tiles × 3 input modes).
    TutKeyMove,
    TutKeyDash,
    TutKeyAim,
    TutKeyCam,
    TutTouchMove,
    TutTouchDash,
    TutTouchAim,
    TutTouchCam,
    TutPadMove,
    TutPadDash,
    TutPadAim,
    TutPadCam,
}

const PRINTS: [Print; 26] = {
    use Print::*;
    [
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
        TutKeyMove,
        TutKeyDash,
        TutKeyAim,
        TutKeyCam,
        TutTouchMove,
        TutTouchDash,
        TutTouchAim,
        TutTouchCam,
        TutPadMove,
        TutPadDash,
        TutPadAim,
        TutPadCam,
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
        tutorial: Option<crate::input::InputMode>,
        c: usize,
        r: usize,
    ) -> u8 {
        let base = self.stamp(t, c, r);
        // Never cover doorway Exit arrows (`1..=4`).
        if (1..=4).contains(&base) {
            return base;
        }
        // 1F Lap-0 Atrium onboarding: stamp 4 compact 1x1 icon-only floor guides on
        // the 4 open inner tiles directly above & below the left/right pedestals.
        // Guaranteed visible on Desktop 16:9, Mobile Landscape, Portrait Phone, and 3D.
        if let Some(mode) = tutorial
            && self.room.kind == RoomKind::Atrium
            && t.floor == 1
            && t.lap == 0
            && !self.room.rim(c, r)
            && t.tile(c, r) == TileKind::Floor
        {
            let lx = c as i32 - i32::from(self.room.x0);
            let ly = r as i32 - i32::from(self.room.y0);
            let (w, h) = (i32::from(self.room.w), i32::from(self.room.h));
            let left_col = 3;
            let right_col = w - 4;
            let top_row = h - 3;
            let bot_row = 2;
            let slot = if lx == left_col && ly == top_row {
                Some(0usize)
            } else if lx == left_col && ly == bot_row {
                Some(1)
            } else if lx == right_col && ly == top_row {
                Some(2)
            } else if lx == right_col && ly == bot_row {
                Some(3)
            } else {
                None
            };
            if let Some(slot) = slot {
                use crate::input::InputMode;
                use Print::*;
                let prints = match mode {
                    InputMode::Keyboard => [TutKeyMove, TutKeyDash, TutKeyAim, TutKeyCam],
                    InputMode::Touch => [TutTouchMove, TutTouchDash, TutTouchAim, TutTouchCam],
                    InputMode::Gamepad => [TutPadMove, TutPadDash, TutPadAim, TutPadCam],
                };
                return 1 + (prints[slot] as u8) * 4;
            }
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
        TutKeyMove | TutKeyDash | TutKeyAim | TutKeyCam | TutTouchMove | TutTouchDash
        | TutTouchAim | TutTouchCam | TutPadMove | TutPadDash | TutPadAim | TutPadCam => CLEAR,
    }
}

/// Tiny 48×48 straight-RGBA pixel canvas for baking crisp 1F Atrium floor tutorial
/// icons once at startup, then premultiplying into mipmapped `Tile` sheets.
struct Canvas48 {
    px: [[u8; 4]; 48 * 48],
}

impl Canvas48 {
    fn new() -> Self {
        Self {
            px: [[0; 4]; 48 * 48],
        }
    }

    /// Plot pixel in visual upright coords (`x = 0..48` left→right, `vy = 0..48` top→bottom).
    fn set(&mut self, x: i32, vy: i32, c: [u8; 4]) {
        if !(0..48).contains(&x) || !(0..48).contains(&vy) || c[3] == 0 {
            return;
        }
        // In `floor.rs`, tile `y = 0` is South (bottom in 2D) and `y = 47` is North (top in 2D).
        let idx = ((47 - vy) as usize) * 48 + (x as usize);
        let dst = self.px[idx];
        let sa = u32::from(c[3]);
        if sa == 255 || dst[3] == 0 {
            self.px[idx] = c;
            return;
        }
        let da = u32::from(dst[3]);
        let inv = 255 - sa;
        let out_a = sa + ((da * inv + 127) / 255);
        if out_a == 0 {
            return;
        }
        let blend = |sc: u8, dc: u8| -> u8 {
            ((u32::from(sc) * sa + (u32::from(dc) * da * inv + 127) / 255) / out_a).min(255) as u8
        };
        self.px[idx] = [
            blend(c[0], dst[0]),
            blend(c[1], dst[1]),
            blend(c[2], dst[2]),
            out_a.min(255) as u8,
        ];
    }

    fn fill_rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, c: [u8; 4]) {
        for y in y0..=y1 {
            for x in x0..=x1 {
                self.set(x, y, c);
            }
        }
    }

    fn hline(&mut self, x0: i32, x1: i32, y: i32, c: [u8; 4]) {
        let (a, b) = if x0 <= x1 { (x0, x1) } else { (x1, x0) };
        for x in a..=b {
            self.set(x, y, c);
        }
    }

    fn vline(&mut self, x: i32, y0: i32, y1: i32, c: [u8; 4]) {
        let (a, b) = if y0 <= y1 { (y0, y1) } else { (y1, y0) };
        for y in a..=b {
            self.set(x, y, c);
        }
    }

    fn line(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, c: [u8; 4]) {
        let (mut x, mut y) = (x0, y0);
        let dx = (x1 - x0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let dy = -(y1 - y0).abs();
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut err = dx + dy;
        loop {
            self.set(x, y, c);
            if x == x1 && y == y1 {
                break;
            }
            let e2 = err * 2;
            if e2 >= dy {
                err += dy;
                x += sx;
            }
            if e2 <= dx {
                err += dx;
                y += sy;
            }
        }
    }

    fn disc(&mut self, cx: i32, cy: i32, r: i32, c: [u8; 4]) {
        let r2 = r * r + r;
        for dy in -r..=r {
            for dx in -r..=r {
                if dx * dx + dy * dy <= r2 {
                    self.set(cx + dx, cy + dy, c);
                }
            }
        }
    }

    fn ring(&mut self, cx: i32, cy: i32, r: i32, c: [u8; 4]) {
        let hi = r * r + r;
        let lo = (r - 1) * (r - 1);
        for dy in -r..=r {
            for dx in -r..=r {
                let d2 = dx * dx + dy * dy;
                if d2 <= hi && d2 >= lo {
                    self.set(cx + dx, cy + dy, c);
                }
            }
        }
    }

    fn keycap(&mut self, [x, y, w, h]: [i32; 4], label: &str, col: [u8; 4]) {
        let fill = [18, 23, 42, 95];
        self.fill_rect(x + 1, y + 1, x + w - 2, y + h - 2, fill);
        self.hline(x + 1, x + w - 2, y, col);
        self.hline(x + 1, x + w - 2, y + h - 1, col);
        self.vline(x, y + 1, y + h - 2, col);
        self.vline(x + w - 1, y + 1, y + h - 2, col);
        self.hline(
            x + 2,
            x + w - 3,
            y + h - 2,
            [col[0], col[1], col[2], col[3] / 2],
        );
        if !label.is_empty() {
            let tw = bitmap_width(label);
            let tx = x + (w - tw) / 2;
            let ty = y + (h - 5) / 2;
            self.text(tx, ty, label, col);
        }
    }

    fn text(&mut self, x: i32, y: i32, s: &str, c: [u8; 4]) {
        let mut cx = x;
        for ch in s.bytes() {
            let rows = glyph_5(ch);
            let gw = glyph_width(ch);
            for (ry, &bits) in rows.iter().enumerate() {
                for rx in 0..gw {
                    if (bits >> (gw - 1 - rx)) & 1 != 0 {
                        self.set(cx + rx, y + ry as i32, c);
                    }
                }
            }
            cx += gw + 1;
        }
    }

    fn arrow(&mut self, cx: i32, cy: i32, dx: i32, dy: i32, c: [u8; 4]) {
        match (dx, dy) {
            (1, 0) => {
                self.hline(cx - 2, cx + 2, cy, c);
                self.set(cx, cy - 2, c);
                self.set(cx + 1, cy - 1, c);
                self.set(cx + 1, cy + 1, c);
                self.set(cx, cy + 2, c);
            }
            (-1, 0) => {
                self.hline(cx - 2, cx + 2, cy, c);
                self.set(cx, cy - 2, c);
                self.set(cx - 1, cy - 1, c);
                self.set(cx - 1, cy + 1, c);
                self.set(cx, cy + 2, c);
            }
            (0, -1) => {
                self.vline(cx, cy - 2, cy + 2, c);
                self.set(cx - 2, cy, c);
                self.set(cx - 1, cy - 1, c);
                self.set(cx + 1, cy - 1, c);
                self.set(cx + 2, cy, c);
            }
            _ => {
                self.vline(cx, cy - 2, cy + 2, c);
                self.set(cx - 2, cy, c);
                self.set(cx - 1, cy + 1, c);
                self.set(cx + 1, cy + 1, c);
                self.set(cx + 2, cy, c);
            }
        }
    }

    fn frame(&mut self) {
        self.fill_rect(2, 2, 45, 45, [14, 18, 34, 62]);
        let br = [152, 192, 236, 128];
        for (cx, cy, sx, sy) in [
            (1, 1, 1, 1),
            (46, 1, -1, 1),
            (1, 46, 1, -1),
            (46, 46, -1, -1),
        ] {
            self.hline(cx, cx + sx * 5, cy, br);
            self.vline(cx, cy, cy + sy * 5, br);
        }
        self.hline(7, 40, 25, [148, 186, 232, 72]);
    }

    fn hero(&mut self, cx: i32, cy: i32) {
        let gold = [255, 214, 110, 238];
        let chalk = [232, 242, 255, 235];
        self.disc(cx, cy, 2, [255, 214, 110, 120]);
        self.ring(cx, cy, 3, gold);
        self.set(cx - 1, cy - 1, chalk);
        self.set(cx + 1, cy - 1, chalk);
    }

    fn target(&mut self, cx: i32, cy: i32, col: [u8; 4]) {
        self.ring(cx, cy, 4, col);
        self.hline(cx - 6, cx - 3, cy, col);
        self.hline(cx + 3, cx + 6, cy, col);
        self.vline(cx, cy - 6, cy - 3, col);
        self.vline(cx, cy + 3, cy + 6, col);
        self.set(cx, cy, col);
    }

    fn joystick(&mut self, cx: i32, cy: i32, ring_col: [u8; 4], crosshair: bool) {
        self.disc(cx, cy, 7, [18, 23, 42, 92]);
        self.ring(cx, cy, 8, ring_col);
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            self.set(cx + dx * 6, cy + dy * 6, ring_col);
            self.set(cx + dx * 7, cy + dy * 7, ring_col);
        }
        let (kx, ky) = (cx + 3, cy - 2);
        self.line(cx, cy, kx, ky, ring_col);
        self.disc(kx, ky, 3, [ring_col[0], ring_col[1], ring_col[2], 150]);
        self.ring(kx, ky, 3, ring_col);
        if crosshair {
            let w = [232, 248, 255, 240];
            self.hline(kx - 2, kx + 2, ky, w);
            self.vline(kx, ky - 2, ky + 2, w);
        }
    }

    fn bottom_autofire(&mut self) {
        let cyan = [104, 238, 255, 235];
        let cyan_soft = [86, 206, 240, 140];
        let red = [255, 104, 118, 235];
        self.hero(9, 36);
        for x in (14..=30).step_by(3) {
            self.set(x, 36, cyan_soft);
        }
        self.disc(17, 36, 1, cyan);
        self.disc(22, 36, 1, cyan);
        self.disc(28, 36, 2, cyan);
        self.target(38, 36, red);
    }

    fn bottom_dash(&mut self) {
        let gold = [255, 214, 110, 238];
        let gold_soft = [246, 186, 72, 130];
        let red = [255, 104, 118, 238];
        let green = [118, 244, 170, 235];
        self.hline(5, 20, 33, gold_soft);
        self.hline(6, 24, 36, gold_soft);
        self.hline(5, 20, 39, gold_soft);
        self.ring(8, 36, 2, [104, 236, 255, 120]);
        self.ring(15, 36, 2, [104, 236, 255, 195]);
        // Incoming red bullet + emerald invuln shield ring right around it
        self.vline(23, 28, 33, [255, 92, 110, 145]);
        self.disc(23, 36, 2, red);
        self.ring(23, 36, 5, green);
        self.hero(34, 36);
        self.arrow(41, 36, 1, 0, gold);
    }

    fn bottom_aim(&mut self) {
        let cyan = [104, 238, 255, 238];
        let cone = [86, 206, 240, 95];
        self.line(12, 37, 33, 29, cone);
        self.line(12, 40, 36, 36, cone);
        self.line(12, 38, 34, 32, cyan);
        self.line(12, 39, 34, 33, cyan);
        self.hero(9, 39);
        self.target(38, 32, cyan);
        // Dim ignored secondary enemy below to communicate directional override
        self.ring(28, 41, 2, [164, 194, 234, 125]);
    }

    fn bottom_2d3d(&mut self) {
        let chalk = [224, 238, 255, 220];
        let dim = [156, 188, 228, 130];
        let gold = [255, 214, 110, 235];
        let cyan = [104, 238, 255, 235];
        // Left: flat 2D 2x2 floor grid
        self.fill_rect(7, 31, 17, 41, [18, 23, 42, 95]);
        self.hline(7, 17, 31, chalk);
        self.hline(7, 17, 41, chalk);
        self.vline(7, 31, 41, chalk);
        self.vline(17, 31, 41, chalk);
        self.hline(8, 16, 36, dim);
        self.vline(12, 32, 40, dim);
        self.set(12, 36, gold);
        // Center: <-> swap arrows
        self.arrow(23, 34, 1, 0, gold);
        self.arrow(23, 39, -1, 0, cyan);
        // Right: isometric 3D voxel cube (cx=35, top_y=29, half_w=6, half_h=3, side_h=7)
        let (cx, ty) = (35, 29);
        for dy in 0..=6 {
            let span = if dy <= 3 { dy * 2 } else { (6 - dy) * 2 };
            for dx in -span..=span {
                self.set(cx + dx, ty + dy, [104, 236, 255, 100]);
            }
        }
        for sy in 1..=7 {
            for dx in -6..=0 {
                let y0 = ty + 3 + (6 + dx) / 2;
                self.set(cx + dx, y0 + sy, [72, 130, 196, 82]);
            }
            for dx in 1..=6 {
                let y0 = ty + 3 + (6 - dx) / 2;
                self.set(cx + dx, y0 + sy, [255, 214, 110, 86]);
            }
        }
        // Crisp cube edges
        self.line(cx, ty, cx + 6, ty + 3, cyan);
        self.line(cx, ty, cx - 6, ty + 3, cyan);
        self.line(cx - 6, ty + 3, cx, ty + 6, cyan);
        self.line(cx + 6, ty + 3, cx, ty + 6, cyan);
        self.vline(cx - 6, ty + 3, ty + 10, chalk);
        self.vline(cx, ty + 6, ty + 13, chalk);
        self.vline(cx + 6, ty + 3, ty + 10, gold);
        self.line(cx - 6, ty + 10, cx, ty + 13, chalk);
        self.line(cx + 6, ty + 10, cx, ty + 13, gold);
    }

    fn into_premultiplied(self) -> Vec<u8> {
        let mut out = Vec::with_capacity(48 * 48 * 4);
        for [r, g, b, a] in self.px {
            out.extend_from_slice(&ink([r, g, b], a));
        }
        out
    }
}

fn glyph_width(ch: u8) -> i32 {
    match ch {
        b'W' | b'V' | b'Y' => 5,
        b'Q' => 4,
        _ => 3,
    }
}

fn glyph_5(ch: u8) -> [u8; 5] {
    match ch {
        b'W' => [0b10001, 0b10001, 0b10101, 0b11011, 0b10001],
        b'V' => [0b10001, 0b10001, 0b01010, 0b01010, 0b00100],
        b'Y' => [0b10001, 0b01010, 0b00100, 0b00100, 0b00100],
        b'Q' => [0b0110, 0b1001, 0b1001, 0b1011, 0b0111],
        b'A' => [0b010, 0b101, 0b111, 0b101, 0b101],
        b'B' => [0b110, 0b101, 0b110, 0b101, 0b110],
        b'D' => [0b110, 0b101, 0b101, 0b101, 0b110],
        b'E' => [0b111, 0b100, 0b110, 0b100, 0b111],
        b'F' => [0b111, 0b100, 0b110, 0b100, 0b100],
        b'H' => [0b101, 0b101, 0b111, 0b101, 0b101],
        b'I' => [0b111, 0b010, 0b010, 0b010, 0b111],
        b'L' => [0b100, 0b100, 0b100, 0b100, 0b111],
        b'R' => [0b110, 0b101, 0b110, 0b101, 0b101],
        b'S' => [0b011, 0b100, 0b010, 0b001, 0b110],
        b'T' => [0b111, 0b010, 0b010, 0b010, 0b010],
        _ => [0; 5],
    }
}

fn bitmap_width(s: &str) -> i32 {
    let bytes = s.as_bytes();
    let mut w = 0;
    for (i, &b) in bytes.iter().enumerate() {
        w += glyph_width(b) + i32::from(i + 1 < bytes.len());
    }
    w
}

fn bake_tutorial(p: Print) -> Option<Vec<u8>> {
    use Print::*;
    let gold = [255, 214, 110, 238];
    let cyan = [104, 238, 255, 238];
    let chalk = [224, 238, 255, 224];
    let dim = [164, 194, 234, 155];
    let mut c = Canvas48::new();
    match p {
        TutKeyMove => {
            c.frame();
            c.keycap([19, 4, 11, 9], "W", gold);
            c.keycap([8, 14, 10, 9], "A", gold);
            c.keycap([19, 14, 10, 9], "S", gold);
            c.keycap([30, 14, 10, 9], "D", gold);
            c.bottom_autofire();
        }
        TutKeyDash => {
            c.frame();
            c.keycap([8, 8, 32, 12], "SHIFT", gold);
            c.bottom_dash();
        }
        TutKeyAim => {
            c.frame();
            c.keycap([14, 5, 9, 9], "", cyan);
            c.arrow(18, 9, 0, -1, cyan);
            c.keycap([5, 14, 9, 9], "", cyan);
            c.arrow(9, 18, -1, 0, cyan);
            c.keycap([14, 14, 9, 9], "", cyan);
            c.arrow(18, 18, 0, 1, cyan);
            c.keycap([23, 14, 9, 9], "", cyan);
            c.arrow(27, 18, 1, 0, cyan);
            // Tiny pixel mouse beside arrow cluster
            c.fill_rect(35, 8, 41, 19, [18, 23, 42, 95]);
            c.hline(36, 40, 7, chalk);
            c.hline(36, 40, 20, chalk);
            c.vline(34, 9, 18, chalk);
            c.vline(42, 9, 18, chalk);
            c.hline(35, 41, 13, dim);
            c.vline(38, 8, 13, dim);
            c.fill_rect(35, 9, 37, 12, cyan);
            c.bottom_aim();
        }
        TutKeyCam => {
            c.frame();
            c.keycap([6, 7, 13, 13], "V", gold);
            c.keycap([22, 9, 10, 10], "Q", dim);
            c.keycap([33, 9, 10, 10], "E", dim);
            c.bottom_2d3d();
        }
        TutTouchMove => {
            c.frame();
            c.joystick(24, 14, gold, false);
            c.bottom_autofire();
        }
        TutTouchDash => {
            c.frame();
            c.keycap([14, 7, 20, 14], "", gold);
            c.arrow(21, 14, 1, 0, gold);
            c.arrow(26, 14, 1, 0, gold);
            c.line(11, 8, 14, 5, [246, 186, 72, 150]);
            c.bottom_dash();
        }
        TutTouchAim => {
            c.frame();
            c.joystick(24, 14, cyan, true);
            c.bottom_aim();
        }
        TutTouchCam => {
            c.frame();
            c.disc(24, 14, 4, [255, 214, 110, 60]);
            c.ring(24, 14, 5, gold);
            c.set(24, 14, gold);
            c.arrow(13, 14, -1, 0, gold);
            c.arrow(35, 14, 1, 0, gold);
            c.bottom_2d3d();
        }
        TutPadMove => {
            c.frame();
            c.disc(24, 14, 7, [18, 23, 42, 95]);
            c.ring(24, 14, 8, gold);
            c.text(23, 12, "L", gold);
            c.bottom_autofire();
        }
        TutPadDash => {
            c.frame();
            c.disc(24, 14, 7, [18, 23, 42, 95]);
            c.ring(24, 14, 8, gold);
            c.text(23, 12, "B", gold);
            c.bottom_dash();
        }
        TutPadAim => {
            c.frame();
            c.disc(24, 14, 7, [18, 23, 42, 95]);
            c.ring(24, 14, 8, cyan);
            c.text(23, 12, "R", cyan);
            c.bottom_aim();
        }
        TutPadCam => {
            c.frame();
            c.disc(24, 14, 7, [18, 23, 42, 95]);
            c.ring(24, 14, 8, gold);
            c.text(22, 12, "Y", gold);
            c.bottom_2d3d();
        }
        _ => return None,
    }
    Some(c.into_premultiplied())
}

pub(super) fn sheets() -> &'static [Tile; PRINTS.len()] {
    static SHEETS: OnceLock<[Tile; PRINTS.len()]> = OnceLock::new();
    SHEETS.get_or_init(|| {
        PRINTS.map(|p| {
            const {
                assert!(FLOOR_TILE_SIZE == 48);
            }
            let rgba = bake_tutorial(p).unwrap_or_else(|| {
                let mut buf = Vec::with_capacity(48 * 48 * 4);
                for y in 0..48 {
                    for x in 0..48 {
                        buf.extend_from_slice(&draw(p, x, y));
                    }
                }
                buf
            });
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::InputMode;

    #[test]
    fn atrium_floor_tutorials_stamp_by_input_mode_only_on_first_floor_lap_zero() {
        let tower = TowerState::generate(1, 0, 1);
        let atrium = tower.rooms[0];
        assert_eq!(atrium.kind, RoomKind::Atrium);
        let plan = Plan::new(&tower, atrium);
        let left = usize::from(atrium.x0) + 3;
        let right = usize::from(atrium.x0 + atrium.w) - 4;
        let top = usize::from(atrium.y0 + atrium.h) - 3;
        let bot = usize::from(atrium.y0) + 2;
        let coords = [(left, top), (left, bot), (right, top), (right, bot)];

        let read = |t: &TowerState, mode: Option<InputMode>| -> [u8; 4] {
            let p = Plan::new(t, t.rooms[0]);
            coords.map(|(c, r)| p.stamp_with_zones(t, &[], mode, c, r))
        };

        let kb = read(&tower, Some(InputMode::Keyboard));
        let touch = read(&tower, Some(InputMode::Touch));
        let pad = read(&tower, Some(InputMode::Gamepad));
        assert!(kb.iter().all(|&id| id > 4));
        assert!(touch.iter().all(|&id| id > 4));
        assert!(pad.iter().all(|&id| id > 4));
        assert_ne!(kb, touch);
        assert_ne!(kb, pad);
        assert_ne!(touch, pad);

        // Verify baked tutorial sheets actually paint visible ink via `over`.
        let s = sheets();
        let f = Filter::new(FLOOR_TILE_SIZE, 0.5);
        for id in kb.into_iter().chain(touch).chain(pad) {
            let mut lit = 0usize;
            for step in 0..16usize {
                let uv = (step * 4096 + 2048, step * 4096 + 2048);
                let px = over(s, id, uv, f, [0, 0, 0, 255]);
                if px[0] > 0 || px[1] > 0 || px[2] > 0 {
                    lit += 1;
                }
            }
            assert!(lit > 0, "tutorial stamp {id} must render visible ink");
        }

        // Disabled on 2F, Lap 1+, or when tutorial is None.
        let f2 = TowerState::generate(2, 0, 1);
        let lap1 = TowerState::generate(1, 1, 1);
        assert_ne!(read(&f2, Some(InputMode::Keyboard)), kb);
        assert_ne!(read(&lap1, Some(InputMode::Keyboard)), kb);
        assert_eq!(
            plan.stamp_with_zones(&tower, &[], None, left, top),
            plan.stamp(&tower, left, top)
        );
    }
}
