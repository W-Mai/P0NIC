//! Floor plans are assembled from small arrangements of real, breakable
//! furniture. Positions are relative to the usable rectangle, so a reading
//! corner remains a group even on the two long skybridges.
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

// Pairs of neighbours are intentional. Keep each room's approach axis free,
// with an unbroken strip behind the arrangement for retreating to the doors.
fn arrangement(kind: RoomKind, plan: u8) -> &'static [(PropKind, i16, i16)] {
    use PropKind::*;
    use RoomKind::*;
    match (kind, plan) {
        // Check-in desk, a split waiting area, or a visitors' briefing.
        (Atrium, 0) => &[
            (Couch, -86, -100),
            (Couch, 86, -100),
            (Planter, -100, 98),
            (Planter, 100, 98),
            (Bollard, -36, 53),
            (Bollard, 36, 53),
        ],
        (Atrium, 1) => &[
            (Planter, -100, -100),
            (Couch, -73, -100),
            (TeaCart, -100, 86),
            (Couch, 78, 100),
            (Planter, 100, -100),
            (Whiteboard, 50, -100),
        ],
        (Atrium, _) => &[
            (Whiteboard, -82, -100),
            (TaskChair, -54, -74),
            (TaskChair, -33, -94),
            (Planter, 96, -100),
            (Couch, 87, 100),
            (Planter, -100, 84),
        ],
        // Display cases with a break in the rope to reach each exhibit.
        (Vault, _) => &[
            (Archive, -97, -94),
            (Archive, 97, -94),
            (Bollard, -49, 67),
            (Bollard, 49, 67),
            (Bollard, -70, 67),
            (Bollard, 70, 67),
        ],
        (Secret, _) => &[
            (Archive, -100, -100),
            (CableReel, 100, 100),
            (Archive, 100, -100),
        ],
        // Serving line / two booth corners / catered event.
        (CombatPantry, 0) => &[
            (TeaCart, -72, -100),
            (TeaCart, -100, -100),
            (Bollard, -100, 72),
            (Bollard, -69, 72),
            (Couch, 99, 87),
            (Planter, 96, -96),
        ],
        (CombatPantry, 1) => &[
            (Couch, -95, 92),
            (TaskChair, -61, 92),
            (TeaCart, -89, -92),
            (Couch, 87, -98),
            (TaskChair, 52, -98),
            (Planter, 99, 85),
        ],
        (CombatPantry, _) => &[
            (Planter, -100, 97),
            (TeaCart, -64, 97),
            (TeaCart, 64, 97),
            (Planter, 100, 97),
            (Whiteboard, -100, -97),
            (TeaCart, 89, -97),
        ],
        // Training room, chairs around an open U, or two interview stations.
        (CombatMeeting, 0) => &[
            (Whiteboard, -70, -100),
            (Whiteboard, 70, -100),
            (TaskChair, -74, 98),
            (TaskChair, -42, 98),
            (TaskChair, 42, 98),
            (TaskChair, 74, 98),
        ],
        (CombatMeeting, 1) => &[
            (Whiteboard, 92, 100),
            (TaskChair, 54, 100),
            (TaskChair, -53, 100),
            (TaskChair, -92, 100),
            (TaskChair, -92, -100),
            (Archive, 92, -100),
        ],
        (CombatMeeting, _) => &[
            (Whiteboard, -96, -100),
            (TaskChair, -57, -100),
            (Planter, -96, 100),
            (TaskChair, 57, 100),
            (Whiteboard, 96, 100),
            (Archive, 96, -100),
        ],
        // Filing stacks / alternating pods / development and cable stations.
        (CombatCubicles, 0) => &[
            (Archive, -99, -98),
            (Archive, -69, -98),
            (TaskChair, -96, 94),
            (TaskChair, 96, -94),
            (Archive, 99, 98),
            (Archive, 69, 98),
        ],
        (CombatCubicles, 1) => &[
            (TaskChair, -100, -96),
            (Planter, -70, -96),
            (Whiteboard, -92, 96),
            (TaskChair, 100, 96),
            (Planter, 70, 96),
            (Whiteboard, 92, -96),
        ],
        (CombatCubicles, _) => &[
            (CableReel, 100, -98),
            (CableReel, 70, -98),
            (Archive, 100, 98),
            (Archive, -100, -98),
            (TaskChair, -100, 98),
            (Whiteboard, -70, 98),
        ],
        // Supply bay or patch panel with cable spools at the other end.
        (ServerRack, 0) => &[
            (Archive, -98, -100),
            (Archive, -68, -100),
            (Bollard, 94, -94),
            (CableReel, 97, 97),
            (CableReel, 66, 97),
            (Bollard, -94, 94),
        ],
        (ServerRack, _) => &[
            (CableReel, -94, -100),
            (CableReel, 94, 100),
            (Bollard, -99, 94),
            (Bollard, -74, 94),
            (Archive, 98, -100),
            (Archive, 68, -100),
        ],
        // Slalom gates bracket the indestructible pier and fragile cover.
        (EliteTrial, 0) => &[
            (Bollard, -100, -96),
            (Bollard, -74, -96),
            (Bollard, 74, 96),
            (Bollard, 100, 96),
            (CableReel, -100, 96),
            (CableReel, 100, -96),
        ],
        (EliteTrial, _) => &[
            (Bollard, -100, -96),
            (Bollard, -100, 96),
            (Bollard, 100, -96),
            (Bollard, 100, 96),
            (Bollard, -45, 96),
            (Bollard, 45, -96),
        ],
        (BreakLounge, 0) => &[
            (Planter, -97, -99),
            (Couch, -97, 99),
            (TeaCart, -57, 99),
            (Planter, 97, -99),
            (Couch, 97, 99),
            (TeaCart, 57, 99),
        ],
        (BreakLounge, _) => &[
            (Couch, -94, -100),
            (Couch, -94, 100),
            (Planter, -55, 100),
            (TeaCart, 95, 96),
            (Planter, 64, 96),
            (TaskChair, 98, -98),
            (TaskChair, 65, -98),
        ],
        // The arena needs all four long dodge lanes. Only mark its corners.
        (BossHall, _) => &[
            (Bollard, -100, -100),
            (Bollard, 100, -100),
            (Bollard, -100, 100),
            (Bollard, 100, 100),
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
            let mut place = |k: PropKind, dx: i16, dy: i16| {
                // Reserve slots for switches, rifts, the lift and event props.
                if free <= MAX_PROPS / 8 {
                    return;
                }
                let x = cx + Fixed::from_int(sign * i32::from(dx) * reach(room.w) / 100);
                let y = cy + Fixed::from_int(i32::from(dy) * reach(room.h) / 100);
                let (_, r) = Self::prop_size(k);
                if self.can_furnish(room, x, y, r) && self.spawn_prop(k, x, y, room.id) {
                    free -= 1;
                }
            };
            let set = arrangement(room.kind, plan);
            for &(k, x, y) in set {
                place(k, x, y);
            }
            if room.w >= 18 {
                // Populate the extra bays on long bridges without stretching
                // the furniture across the central combat lane.
                for side in [-1, 1] {
                    if room.kind == RoomKind::BreakLounge {
                        place(PropKind::Couch, side * 42, -100);
                        place(PropKind::TeaCart, side * 54, -100);
                    } else {
                        place(PropKind::CubicleDesk, side * 47, side * 84);
                        place(PropKind::TaskChair, side * 56, side * 84);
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
                let k = set[j % set.len()].0;
                let (_, r) = Self::prop_size(k);
                let edge = |n| Fixed::from_int(extent(n) - 6) - r;
                let x = cx + edge(room.w) * (sx * sign);
                let y = cy + edge(room.h) * sy;
                if self.can_furnish(room, x, y, r) && self.spawn_prop(k, x, y, room.id) {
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
                p.active && p.room_id == room.id && dist(p.x, p.y, x, y) < r + p.radius + f(12)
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
