//! Real clustered office floor plans built from breakable 3D furniture pods
//! (cubicle pods with partitions/desks/chairs, walnut conference suites,
//! L-shaped reception lobbies, pantry bars, lounge booths, and datacenter bays).
//! Positions are expressed in normalized room coordinates so pods hold together
//! on both compact annexes and wide skybridges while keeping main lanes open.
use super::{
    MAX_PROPS, Mobility, PropKind, RoomDef, RoomKind, Sim, TOWER_TILE, TileKind, TowerState, dist,
};
use mirui::types::Fixed;

impl TowerState {
    /// Also selects the floor inlay. No draws from shop or combat RNG, and
    /// opening a door or breaking a piece of furniture never changes the plan.
    pub(crate) fn interior_variant(&self, room: RoomDef) -> u8 {
        let v = self.rooms[1];
        let key = [self.layout_id, self.floor, self.lap, v.x0, v.y0, room.id]
            .into_iter()
            .fold(21u32, |h, b| h.wrapping_mul(16777619) ^ u32::from(b));
        ((key ^ (key >> 16)) % 3) as u8
    }
}

/// Facing helper: `0 = auto`, `1 = S (0°)`, `2 = W (-90°)`, `3 = N (180°)`, `4 = E (90°)`.
const fn flip_facing_x(facing: u8, sign: i32) -> u8 {
    if sign >= 0 {
        return facing;
    }
    match facing {
        2 => 4,
        4 => 2,
        other => other,
    }
}

// Each entry is `(PropKind, dx_pct, dy_pct, facing)`.
// Clusters stay grouped inside quadrant bays while preserving the room's
// center, door aprons (>= 128u), and outer retreat lanes.
fn arrangement(kind: RoomKind, plan: u8) -> &'static [(PropKind, i16, i16, u8)] {
    use PropKind::*;
    use RoomKind::*;
    match (kind, plan) {
        // ── Lobby / Atrium: L-shaped reception + waiting couches + stanchions ──
        (Atrium, 0) => &[
            (ReceptionDesk, -84, -98, 1),
            (Couch, 84, -98, 1),
            (WaterDispenser, 42, -98, 1),
            (Planter, -100, 96, 3),
            (Planter, 100, 96, 3),
            (Bollard, -36, 54, 1),
            (Bollard, 36, 54, 1),
        ],
        (Atrium, 1) => &[
            (ReceptionDesk, 78, -98, 1),
            (Planter, -100, -98, 1),
            (Couch, -66, -98, 1),
            (TeaCart, -98, 88, 4),
            (Couch, 76, 98, 3),
            (WaterDispenser, -58, 96, 3),
            (Whiteboard, 36, -98, 1),
        ],
        (Atrium, _) => &[
            (ReceptionDesk, -78, 96, 3),
            (Whiteboard, -84, -98, 1),
            (TaskChair, -50, -96, 1),
            (WaterDispenser, 56, -98, 1),
            (Planter, 96, -98, 1),
            (Couch, 84, 98, 3),
            (Planter, -100, 96, 3),
        ],
        // ── Vault: executive archive stacks + velvet-rope bollards ──
        (Vault, _) => &[
            (Archive, -96, -94, 1),
            (Archive, 96, -94, 1),
            (Bollard, -48, 68, 1),
            (Bollard, 48, 68, 1),
            (Bollard, -70, 68, 1),
            (Bollard, 70, 68, 1),
        ],
        // ── Secret Closet: tucked archives, partition & cable spool ──
        (Secret, _) => &[
            (Archive, -100, -98, 1),
            (CubiclePartition, -100, 98, 3),
            (CableReel, 100, 98, 1),
            (Archive, 100, -98, 1),
        ],
        // ── Pantry: serving bar + water cooler + cozy cafe booths ──
        (CombatPantry, 0) => &[
            (TeaCart, -72, -98, 1),
            (WaterDispenser, -100, -98, 1),
            (Bollard, -100, 74, 4),
            (Bollard, -68, 74, 4),
            (Couch, 98, 88, 3),
            (Planter, 96, -96, 1),
        ],
        (CombatPantry, 1) => &[
            (Couch, -94, 92, 3),
            (TaskChair, -58, 92, 3),
            (TeaCart, -88, -94, 1),
            (WaterDispenser, -56, -96, 1),
            (Couch, 86, -98, 1),
            (TaskChair, 50, -98, 1),
            (Planter, 98, 88, 3),
        ],
        (CombatPantry, _) => &[
            (Planter, -100, 96, 3),
            (TeaCart, -64, 96, 3),
            (TeaCart, 64, 96, 3),
            (Planter, 100, 96, 3),
            (Whiteboard, -96, -96, 1),
            (WaterDispenser, 96, -96, 1),
        ],
        // ── Meeting Room: walnut conference suites + chairs + whiteboards ──
        (CombatMeeting, 0) => &[
            (ConferenceTable, -74, -98, 1),
            (ConferenceTable, 74, -98, 1),
            (Whiteboard, -94, 98, 3),
            (TaskChair, -54, 96, 3),
            (TaskChair, 54, 96, 3),
            (Whiteboard, 94, 98, 3),
        ],
        (CombatMeeting, 1) => &[
            (ConferenceTable, 84, -98, 1),
            (Whiteboard, 92, 98, 3),
            (TaskChair, 52, 98, 3),
            (TaskChair, -52, 98, 3),
            (ConferenceTable, -86, 98, 3),
            (Archive, -94, -98, 1),
        ],
        (CombatMeeting, _) => &[
            (ConferenceTable, -84, -98, 1),
            (TaskChair, -46, -96, 1),
            (Planter, -96, 98, 3),
            (TaskChair, 56, 98, 3),
            (Whiteboard, 94, 98, 3),
            (Archive, 94, -98, 1),
        ],
        // ── Open Cubicles: workstation pods tucked cleanly along north/south bays ──
        (CombatCubicles, 0) => &[
            (CubiclePartition, -98, -98, 1),
            (Archive, -66, -98, 1),
            (TaskChair, -96, 94, 3),
            (WaterDispenser, -64, 96, 3),
            (CubiclePartition, 98, 98, 3),
            (Archive, 66, 98, 3),
            (TaskChair, 96, -94, 1),
        ],
        (CombatCubicles, 1) => &[
            (CubiclePartition, -98, -96, 1),
            (Planter, -66, -96, 1),
            (Whiteboard, -92, 96, 3),
            (CubiclePartition, 98, 96, 3),
            (Planter, 66, 96, 3),
            (Whiteboard, 92, -96, 1),
            (TaskChair, -58, 96, 3),
        ],
        (CombatCubicles, _) => &[
            (CubiclePartition, -98, -98, 1),
            (Archive, -66, -98, 1),
            (CableReel, 98, -98, 1),
            (CableReel, 68, -98, 1),
            (CubiclePartition, 98, 98, 3),
            (Archive, 66, 98, 3),
            (TaskChair, -98, 96, 3),
        ],
        // ── Server Room: hot/cold aisle baffles, archives, cable reels & crash bollards ──
        (ServerRack, 0) => &[
            (Archive, -98, -98, 1),
            (Archive, -66, -98, 1),
            (Bollard, 94, -94, 1),
            (CableReel, 96, 96, 3),
            (CableReel, 66, 96, 3),
            (Bollard, -94, 94, 3),
        ],
        (ServerRack, _) => &[
            (CableReel, -94, -98, 1),
            (CableReel, 94, 98, 3),
            (Bollard, -98, 94, 3),
            (Bollard, -72, 94, 3),
            (Archive, 98, -98, 1),
            (Archive, 66, -98, 1),
        ],
        // ── Elite Trial: slalom bollards + breakable partition screens ──
        (EliteTrial, 0) => &[
            (Bollard, -98, -96, 1),
            (Bollard, -72, -96, 1),
            (CubiclePartition, -98, 96, 3),
            (Bollard, 72, 96, 3),
            (Bollard, 98, 96, 3),
            (CableReel, 98, -96, 1),
        ],
        (EliteTrial, _) => &[
            (Bollard, -98, -96, 1),
            (Bollard, -98, 96, 3),
            (Bollard, 98, -96, 1),
            (Bollard, 98, 96, 3),
            (CubiclePartition, -48, 96, 3),
            (CubiclePartition, 48, -96, 1),
        ],
        // ── Break Lounge: plush couches, tea carts, water cooler & planters ──
        (BreakLounge, 0) => &[
            (Planter, -96, -98, 1),
            (Couch, -96, 98, 3),
            (TeaCart, -56, 98, 3),
            (WaterDispenser, -58, -98, 1),
            (Planter, 96, -98, 1),
            (Couch, 96, 98, 3),
            (TeaCart, 56, 98, 3),
        ],
        (BreakLounge, _) => &[
            (Couch, -94, -98, 1),
            (Couch, -94, 98, 3),
            (Planter, -54, 98, 3),
            (TeaCart, 94, 96, 3),
            (Planter, 62, 96, 3),
            (TaskChair, 96, -96, 1),
            (WaterDispenser, 62, -96, 1),
        ],
        // ── Boss Hall: crisp corner bollards + outer planters; dodge lanes 100% open ──
        (BossHall, _) => &[
            (Bollard, -100, -100, 1),
            (Bollard, 100, -100, 1),
            (Bollard, -100, 100, 3),
            (Bollard, 100, 100, 3),
            (Planter, -76, -100, 1),
            (Planter, 76, 100, 3),
        ],
    }
}

impl Sim {
    pub(super) fn dress_rooms(&mut self) {
        let mut free = self.world_props.props.iter().filter(|p| !p.active).count();
        for i in 0..usize::from(self.tower.room_count) {
            let room = self.tower.rooms[i];
            let (cx, cy) = room.center_world();
            let plan = self.tower.interior_variant(room);
            let sign = if (room.x0 ^ room.y0 ^ self.tower.lap) & 1 == 0 {
                1
            } else {
                -1
            };
            let before = free;
            let extent = |n: u8| (i32::from(n) - 2) * TOWER_TILE / 2;
            let reach = |n: u8| extent(n) - 72;
            let mut place = |k: PropKind, dx: i16, dy: i16, facing: u8| {
                // Reserve slots for switches, rifts, the lift and event props.
                if free <= MAX_PROPS / 8 {
                    return;
                }
                let x = cx + Fixed::from_int(sign * i32::from(dx) * reach(room.w) / 100);
                let y = cy + Fixed::from_int(i32::from(dy) * reach(room.h) / 100);
                let (_, r) = Self::prop_size(k);
                let f = flip_facing_x(facing, sign);
                if self.can_furnish(room, x, y, r) && self.spawn_prop_faced(k, x, y, room.id, f) {
                    free -= 1;
                }
            };
            let set = arrangement(room.kind, plan);
            for &(k, x, y, facing) in set {
                place(k, x, y, facing);
            }
            if room.w >= 18 {
                // Populate the extra bays on long bridges with cohesive office pods
                // without narrowing the central combat highway.
                for side in [-1, 1] {
                    match room.kind {
                        RoomKind::BreakLounge => {
                            place(PropKind::Couch, side * 42, -98, 1);
                            place(PropKind::TeaCart, side * 54, -98, 1);
                        }
                        RoomKind::CombatMeeting => {
                            place(PropKind::ConferenceTable, side * 48, side * 88, 1);
                            place(PropKind::TaskChair, side * 58, side * 88, 1);
                        }
                        _ => {
                            place(PropKind::CubiclePartition, side * 40, side * 90, 1);
                            place(PropKind::CubicleDesk, side * 48, side * 84, 1);
                            place(PropKind::TaskChair, side * 57, side * 84, 1);
                        }
                    }
                }
            }
            // A corner pair against the wall can fit a short room with
            // doors on three sides even when its main bay had to be omitted.
            let target = if room.kind == RoomKind::Secret { 2 } else { 4 };
            for (j, (sx, sy)) in [(-1, -1), (1, 1), (-1, 1), (1, -1)].into_iter().enumerate() {
                if free <= MAX_PROPS / 8 || before - free >= target {
                    break;
                }
                let (k, _, _, facing) = set[j % set.len()];
                let (_, r) = Self::prop_size(k);
                let edge = |n| Fixed::from_int(extent(n) - 6) - r;
                let x = cx + edge(room.w) * (sx * sign);
                let y = cy + edge(room.h) * sy;
                let f = flip_facing_x(facing, sign);
                if self.can_furnish(room, x, y, r) && self.spawn_prop_faced(k, x, y, room.id, f) {
                    free -= 1;
                }
            }
        }
    }

    fn can_furnish(&self, room: RoomDef, x: Fixed, y: Fixed, r: Fixed) -> bool {
        let f = Fixed::from_int;
        let (cx, cy) = room.center_world();
        if !self.tower.fits(x, y, r + f(4), Mobility::Ground)
            || dist(cx, cy, x, y) < r + f(65)
            || room.kind == RoomKind::CombatPantry && dist(cx, cy + f(96), x, y) < r + f(52)
            || self.world_props.props.iter().any(|p| {
                p.active && p.room_id == room.id && dist(p.x, p.y, x, y) < r + p.radius + f(14)
            })
            || self
                .world_props
                .pedestals
                .iter()
                .any(|p| p.active && p.room_id == room.id && dist(p.x, p.y, x, y) < r + f(66))
            || self
                .pickups
                .iter()
                .any(|p| dist(p.x, p.y, x, y) < r + f(32))
        {
            return false;
        }
        // Widen the approach to each exit, including undiscovered seams.
        let (col, row) = TowerState::world_to_tile(x, y);
        for c in col.saturating_sub(2)..=col + 2 {
            for z in row.saturating_sub(2)..=row + 2 {
                if room.rim(c, z)
                    && matches!(
                        self.tower.tile(c, z),
                        TileKind::DoorOpen | TileKind::WallCracked | TileKind::DoorVault
                    )
                {
                    let centre = |i: usize| f((i as i32) * TOWER_TILE + TOWER_TILE / 2);
                    let dx = (x - centre(c)).abs();
                    let dy = (y - centre(z)).abs();
                    let (side, depth) =
                        if c == usize::from(room.x0) || c + 1 == usize::from(room.x0 + room.w) {
                            (dy, dx)
                        } else {
                            (dx, dy)
                        };
                    if side < f(TOWER_TILE / 2 + 18) + r && depth < f(128) + r {
                        return false;
                    }
                }
            }
        }
        true
    }
}
