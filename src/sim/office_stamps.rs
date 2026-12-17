#![allow(dead_code)]
//! Shared clustered office furniture stamps used by BOTH Tower rooms
//! (`interiors.rs`) and Classic 20-Wave / Boss Rush campuses (`props.rs`).
//!
//! Pure fixed-point, zero heap allocation, deterministic under horizontal and
//! vertical mirroring, and strictly preserving `dist(p, q) >= p.radius + q.radius`
//! zero-overlap and door / spawn clearance invariants.

use mirui::types::Fixed;

use super::{
    FloorZoneKind, MAX_PROPS, Mobility, PropKind, RoomDef, RoomKind, Sim, TOWER_TILE, TileKind,
    TowerState, dist,
};

/// Architectural theme tag used by secondary bays and perimeter trim.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum OfficeTheme {
    Office,
    Pantry,
    Server,
    Exec,
}

/// Mirror a 4-way prop facing (`1 = S/0°`, `2 = W/-90°`, `3 = N/180°`, `4 = E/90°`).
pub(super) const fn mirror_facing(facing: u8, flip_x: i32, flip_y: i32) -> u8 {
    let fx = if flip_x < 0 {
        match facing {
            2 => 4,
            4 => 2,
            o => o,
        }
    } else {
        facing
    };
    if flip_y < 0 {
        match fx {
            1 => 3,
            3 => 1,
            o => o,
        }
    } else {
        fx
    }
}

/// Placement frame shared by all reusable office cluster stamps.
#[derive(Clone, Copy)]
pub(super) struct StampCtx {
    pub cx: Fixed,
    pub cy: Fixed,
    pub flip_x: i32,
    pub flip_y: i32,
    pub room: Option<RoomDef>,
    pub room_id: u8,
    pub min_x: Fixed,
    pub max_x: Fixed,
    pub min_y: Fixed,
    pub max_y: Fixed,
    /// Optional keep-out radius around `(cx, cy)` (used in Classic spawn sanctuary
    /// or Tower rooms whose center hosts a mission/boss trigger).
    pub center_clear_r: i32,
    /// Optional keep-out radius around the live player position (Classic waves).
    pub player_clear_r: i32,
    /// Keep-out radius around doorway tiles (`100u`).
    pub door_apron: i32,
    /// Minimum free slots left reserved in `world_props.props`.
    pub reserve_slots: usize,
    /// Optional extra pixel buffer beyond `r1 + r2` (`1` inside tight clusters).
    pub extra_gap: i32,
}

impl StampCtx {
    /// Build a Tower room stamping context from `room`, mirroring horizontally by `sign` (`±1`).
    pub(super) fn tower_room(room: RoomDef, sign: i32, center_clear_r: i32) -> Self {
        let f = Fixed::from_int;
        let (cx, cy) = room.center_world();
        let min_x = f((i32::from(room.x0) + 1) * TOWER_TILE + 6);
        let max_x = f((i32::from(room.x0 + room.w) - 1) * TOWER_TILE - 6);
        let min_y = f((i32::from(room.y0) + 1) * TOWER_TILE + 6);
        let max_y = f((i32::from(room.y0 + room.h) - 1) * TOWER_TILE - 6);
        Self {
            cx,
            cy,
            flip_x: if sign >= 0 { 1 } else { -1 },
            flip_y: 1,
            room: Some(room),
            room_id: room.id,
            min_x,
            max_x,
            min_y,
            max_y,
            center_clear_r,
            player_clear_r: 0,
            door_apron: 100,
            reserve_slots: MAX_PROPS / 8,
            extra_gap: 1,
        }
    }

    /// Build a Classic 20-Wave / Boss Rush full-campus (`1600×1000`) stamping context.
    pub(super) fn classic_campus(flip_x: i32, flip_y: i32) -> Self {
        let f = Fixed::from_int;
        let cx = super::ARENA_W * Fixed::HALF;
        let cy = super::ARENA_H * Fixed::HALF;
        Self {
            cx,
            cy,
            flip_x,
            flip_y,
            room: None,
            room_id: 0,
            min_x: f(28),
            max_x: super::ARENA_W - f(28),
            min_y: f(28),
            max_y: super::ARENA_H - f(28),
            center_clear_r: 118,
            player_clear_r: 108,
            door_apron: 0,
            reserve_slots: 16,
            extra_gap: 1,
        }
    }

    /// Register a mirrored functional floor inlay rectangle centered at `(ox, oy)` relative to `(cx, cy)`.
    pub(super) fn add_zone(
        &self,
        sim: &mut Sim,
        kind: FloorZoneKind,
        ox: i32,
        oy: i32,
        w: i32,
        h: i32,
    ) {
        let zx = self.cx.to_int() + ox * self.flip_x - w / 2;
        let zy = self.cy.to_int() + oy * self.flip_y - h / 2;
        let x0 = zx.max(self.min_x.to_int());
        let y0 = zy.max(self.min_y.to_int());
        let x1 = (zx + w).min(self.max_x.to_int());
        let y1 = (zy + h).min(self.max_y.to_int());
        if x1 - x0 >= 24 && y1 - y0 >= 24 {
            sim.add_floor_zone(kind, self.room_id, x0, y0, x1 - x0, y1 - y0);
        }
    }

    /// Try to place one prop at `(ox, oy)` relative to `(cx, cy)` with tight cluster spacing.
    pub(super) fn place(
        &self,
        sim: &mut Sim,
        kind: PropKind,
        ox: i32,
        oy: i32,
        facing: u8,
    ) -> bool {
        let free = sim.world_props.props.iter().filter(|p| !p.active).count();
        if free <= self.reserve_slots {
            return false;
        }
        let f = Fixed::from_int;
        let x = self.cx + f(ox * self.flip_x);
        let y = self.cy + f(oy * self.flip_y);
        let (_, r) = Sim::prop_size(kind);
        if x < self.min_x + r || x > self.max_x - r || y < self.min_y + r || y > self.max_y - r {
            return false;
        }
        if self.center_clear_r > 0 && dist(x, y, self.cx, self.cy) < r + f(self.center_clear_r) {
            return false;
        }
        if self.player_clear_r > 0
            && dist(x, y, sim.player.x, sim.player.y) < r + f(self.player_clear_r)
        {
            return false;
        }
        if sim.tower.has_floor() && !sim.tower.fits(x, y, r + f(3), Mobility::Ground) {
            return false;
        }
        if let Some(room) = self.room {
            // Keep Pantry spill / mission marker south of center reachable.
            if room.kind == RoomKind::CombatPantry
                && dist(self.cx, self.cy + f(96), x, y) < r + f(48)
            {
                return false;
            }
            // Keep pedestals & floor pickups clear.
            if sim
                .world_props
                .pedestals
                .iter()
                .any(|p| p.active && p.room_id == room.id && dist(p.x, p.y, x, y) < r + f(56))
                || sim.pickups.iter().any(|p| dist(p.x, p.y, x, y) < r + f(28))
            {
                return false;
            }
            // Keep every doorway apron (`door_apron = 100u`) cleanly walkable.
            if self.door_apron > 0 {
                let (col, row) = TowerState::world_to_tile(x, y);
                for c in col.saturating_sub(2)..=col + 2 {
                    for z in row.saturating_sub(2)..=row + 2 {
                        if room.rim(c, z)
                            && matches!(
                                sim.tower.tile(c, z),
                                TileKind::DoorOpen | TileKind::WallCracked | TileKind::DoorVault
                            )
                        {
                            let dcx = f((c as i32) * TOWER_TILE + TOWER_TILE / 2);
                            let dcy = f((z as i32) * TOWER_TILE + TOWER_TILE / 2);
                            if dist(x, y, dcx, dcy) < f(self.door_apron) + r {
                                return false;
                            }
                        }
                    }
                }
            }
        }
        let gap = f(self.extra_gap);
        let overlap = sim.world_props.props.iter().any(|p| {
            p.active
                && (self.room.is_none() || p.room_id == self.room_id)
                && dist(p.x, p.y, x, y) < p.radius + r + gap
        });
        if overlap {
            return false;
        }
        let faced = mirror_facing(facing, self.flip_x, self.flip_y);
        sim.spawn_prop_faced(kind, x, y, self.room_id, faced)
    }
}

/// Side mode for horizontal cubicle workstation pods.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PodSide {
    /// Back-to-back desks & chairs on BOTH north and south sides of the partition spine.
    Double,
    /// Single row on the SOUTH side of a north-hugging partition spine (desks face S, chairs face N).
    SouthOfSpine,
    /// Single row on the NORTH side of a south-hugging partition spine (desks face N, chairs face S).
    NorthOfSpine,
}

/// 1. Horizontal cubicle workstation pod (back-to-back or single-sided):
///    partition spine + desks + chairs strictly facing their desk monitor + optional endcaps.
#[allow(clippy::too_many_arguments)]
pub(super) fn stamp_cubicle_pod(
    sim: &mut Sim,
    ctx: &StampCtx,
    ox: i32,
    oy: i32,
    count_x: i32,
    side: PodSide,
    end_a: Option<PropKind>,
    end_b: Option<PropKind>,
) -> usize {
    use PropKind::{CubicleDesk, CubiclePartition, TaskChair};
    let step = 44;
    let start_x = ox - ((count_x - 1) * step) / 2;
    let zw = count_x * step + 54;
    let (zh, zy_off) = match side {
        PodSide::Double => (138, 0),
        PodSide::SouthOfSpine => (82, 28),
        PodSide::NorthOfSpine => (82, -28),
    };
    ctx.add_zone(sim, FloorZoneKind::CarpetWork, ox, oy + zy_off, zw, zh);

    let mut placed = 0;
    for i in 0..count_x {
        let dx = start_x + i * step;
        placed += usize::from(ctx.place(sim, CubiclePartition, dx, oy, 1));
        if matches!(side, PodSide::Double | PodSide::NorthOfSpine) {
            // North side of partition: monitor faces North (3), worker chair sits north facing South (1).
            placed += usize::from(ctx.place(sim, CubicleDesk, dx, oy - 29, 3));
            placed += usize::from(ctx.place(sim, TaskChair, dx, oy - 59, 1));
        }
        if matches!(side, PodSide::Double | PodSide::SouthOfSpine) {
            // South side of partition: monitor faces South (1), worker chair sits south facing North (3).
            placed += usize::from(ctx.place(sim, CubicleDesk, dx, oy + 29, 1));
            placed += usize::from(ctx.place(sim, TaskChair, dx, oy + 59, 3));
        }
    }
    let end_y = oy
        + match side {
            PodSide::Double => 0,
            PodSide::SouthOfSpine => 24,
            PodSide::NorthOfSpine => -24,
        };
    if let Some(k) = end_a {
        placed += usize::from(ctx.place(sim, k, start_x - 42, end_y, 4));
    }
    if let Some(k) = end_b {
        placed += usize::from(ctx.place(sim, k, start_x + (count_x - 1) * step + 42, end_y, 2));
    }
    placed
}

/// Side mode for vertical cubicle workstation columns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ColSide {
    Double,
    EastOfSpine,
    WestOfSpine,
}

/// 2. Vertical cubicle workstation column (back-to-back or single-sided).
#[allow(clippy::too_many_arguments)]
pub(super) fn stamp_cubicle_col(
    sim: &mut Sim,
    ctx: &StampCtx,
    ox: i32,
    oy: i32,
    count_y: i32,
    side: ColSide,
    end_top: Option<PropKind>,
    end_bot: Option<PropKind>,
) -> usize {
    use PropKind::{CubicleDesk, CubiclePartition, TaskChair};
    let step = 44;
    let start_y = oy - ((count_y - 1) * step) / 2;
    let zh = count_y * step + 54;
    let (zw, zx_off) = match side {
        ColSide::Double => (138, 0),
        ColSide::EastOfSpine => (82, 28),
        ColSide::WestOfSpine => (82, -28),
    };
    ctx.add_zone(sim, FloorZoneKind::CarpetWork, ox + zx_off, oy, zw, zh);

    let mut placed = 0;
    for i in 0..count_y {
        let dy = start_y + i * step;
        placed += usize::from(ctx.place(sim, CubiclePartition, ox, dy, 2));
        if matches!(side, ColSide::Double | ColSide::WestOfSpine) {
            // West side of partition: monitor faces West (2), worker chair sits west facing East (4).
            placed += usize::from(ctx.place(sim, CubicleDesk, ox - 29, dy, 2));
            placed += usize::from(ctx.place(sim, TaskChair, ox - 59, dy, 4));
        }
        if matches!(side, ColSide::Double | ColSide::EastOfSpine) {
            // East side of partition: monitor faces East (4), worker chair sits east facing West (2).
            placed += usize::from(ctx.place(sim, CubicleDesk, ox + 29, dy, 4));
            placed += usize::from(ctx.place(sim, TaskChair, ox + 59, dy, 2));
        }
    }
    let end_x = ox
        + match side {
            ColSide::Double => 0,
            ColSide::EastOfSpine => 24,
            ColSide::WestOfSpine => -24,
        };
    if let Some(k) = end_top {
        placed += usize::from(ctx.place(sim, k, end_x, start_y - 42, 3));
    }
    if let Some(k) = end_bot {
        placed += usize::from(ctx.place(sim, k, end_x, start_y + (count_y - 1) * step + 42, 1));
    }
    placed
}

/// 3. Walnut conference table suite: `sections` joined tables + `2*sections` inward-facing
///    task chairs + optional lectern whiteboard & refreshment endcap.
pub(super) fn stamp_conference_suite(
    sim: &mut Sim,
    ctx: &StampCtx,
    ox: i32,
    oy: i32,
    sections: i32,
    with_lectern: bool,
    drink: PropKind,
) -> usize {
    use PropKind::{ConferenceTable, TaskChair, TeaCart, Whiteboard};
    let step = 48;
    let start_x = ox - ((sections - 1) * step) / 2;
    let zw = sections * step + if with_lectern { 104 } else { 44 };
    ctx.add_zone(sim, FloorZoneKind::CarpetBoard, ox, oy, zw, 128);

    let mut placed = 0;
    for i in 0..sections {
        let dx = start_x + i * step;
        placed += usize::from(ctx.place(sim, ConferenceTable, dx, oy, 1));
        placed += usize::from(ctx.place(sim, TaskChair, dx, oy - 35, 1));
        placed += usize::from(ctx.place(sim, TaskChair, dx, oy + 35, 3));
    }
    if with_lectern {
        let end_x = start_x + (sections - 1) * step;
        placed += usize::from(ctx.place(sim, Whiteboard, start_x - 52, oy, 4));
        placed += usize::from(ctx.place(sim, drink, end_x + 54, oy - 22, 2));
        placed += usize::from(ctx.place(sim, TeaCart, end_x + 54, oy + 22, 2));
    }
    placed
}

/// 4. Mosaic pantry bar: twin coffee brewers + chilled water dispenser + twin tea carts
///    + optional shredding kiosk.
pub(super) fn stamp_pantry_bar(
    sim: &mut Sim,
    ctx: &StampCtx,
    ox: i32,
    oy: i32,
    with_shredder: bool,
) -> usize {
    use PropKind::{CoffeeMachine, TeaCart, VendingShredder, WaterDispenser};
    ctx.add_zone(sim, FloorZoneKind::TilePantry, ox, oy, 224, 92);

    let mut placed = 0;
    placed += usize::from(ctx.place(sim, CoffeeMachine, ox - 58, oy - 16, 1));
    placed += usize::from(ctx.place(sim, WaterDispenser, ox, oy - 16, 1));
    placed += usize::from(ctx.place(sim, CoffeeMachine, ox + 58, oy - 16, 1));
    placed += usize::from(ctx.place(sim, TeaCart, ox - 30, oy + 22, 3));
    placed += usize::from(ctx.place(sim, TeaCart, ox + 30, oy + 22, 3));
    if with_shredder {
        placed += usize::from(ctx.place(sim, VendingShredder, ox + 100, oy - 10, 2));
    }
    placed
}

/// 5. Cozy lounge booth: couch + facing tea cart + flanking planter & armchair.
pub(super) fn stamp_lounge_booth(
    sim: &mut Sim,
    ctx: &StampCtx,
    ox: i32,
    oy: i32,
    facing_down: bool,
) -> usize {
    use PropKind::{Couch, Planter, TaskChair, TeaCart};
    ctx.add_zone(sim, FloorZoneKind::CarpetLounge, ox, oy, 146, 86);
    let (couch_dir, cart_dir, sign) = if facing_down { (1, 3, -1) } else { (3, 1, 1) };
    let mut placed = 0;
    placed += usize::from(ctx.place(sim, Couch, ox, oy + 18 * sign, couch_dir));
    placed += usize::from(ctx.place(sim, TeaCart, ox, oy - 18 * sign, cart_dir));
    placed += usize::from(ctx.place(sim, Planter, ox - 50, oy, 4));
    placed += usize::from(ctx.place(sim, TaskChair, ox + 48, oy, 2));
    placed
}

/// 6. Hot/cold datacenter server aisle: opposing server rack rows facing a glowing
///    cold aisle + cryo cooling unit & overheated UPS battery at opposite ends.
pub(super) fn stamp_server_aisle(
    sim: &mut Sim,
    ctx: &StampCtx,
    ox: i32,
    oy: i32,
    count: i32,
    horizontal: bool,
) -> usize {
    use PropKind::{CryoTank, ExplosiveBattery, LootServerBlue};
    let step = 40;
    let mut placed = 0;
    if horizontal {
        let start_x = ox - ((count - 1) * step) / 2;
        ctx.add_zone(sim, FloorZoneKind::ColdAisle, ox, oy, count * step + 44, 58);
        for i in 0..count {
            let dx = start_x + i * step;
            placed += usize::from(ctx.place(sim, LootServerBlue, dx, oy - 44, 1));
            placed += usize::from(ctx.place(sim, LootServerBlue, dx, oy + 44, 3));
        }
        placed += usize::from(ctx.place(sim, CryoTank, start_x - 42, oy - 40, 4));
        placed += usize::from(ctx.place(
            sim,
            ExplosiveBattery,
            start_x + (count - 1) * step + 42,
            oy + 40,
            2,
        ));
    } else {
        let start_y = oy - ((count - 1) * step) / 2;
        ctx.add_zone(sim, FloorZoneKind::ColdAisle, ox, oy, 58, count * step + 44);
        for i in 0..count {
            let dy = start_y + i * step;
            placed += usize::from(ctx.place(sim, LootServerBlue, ox - 44, dy, 4));
            placed += usize::from(ctx.place(sim, LootServerBlue, ox + 44, dy, 2));
        }
        placed += usize::from(ctx.place(sim, CryoTank, ox - 40, start_y - 40, 1));
        placed += usize::from(ctx.place(
            sim,
            ExplosiveBattery,
            ox + 40,
            start_y + (count - 1) * step + 40,
            3,
        ));
    }
    placed
}

/// 7. Seeded 3-way secondary wing bay (swaps organically across waves/rooms).
pub(super) fn stamp_secondary_bay(
    sim: &mut Sim,
    ctx: &StampCtx,
    ox: i32,
    oy: i32,
    theme: OfficeTheme,
    roll: u32,
) -> usize {
    use PropKind::*;
    match theme {
        OfficeTheme::Office => match roll % 3 {
            0 => stamp_lounge_booth(sim, ctx, ox, oy, oy < 0),
            1 => {
                ctx.add_zone(sim, FloorZoneKind::CarpetWork, ox, oy, 136, 84);
                let mut n = 0;
                n += usize::from(ctx.place(sim, Whiteboard, ox, oy - 22, 1));
                n += usize::from(ctx.place(sim, TaskChair, ox - 30, oy + 14, 3));
                n += usize::from(ctx.place(sim, TaskChair, ox + 30, oy + 14, 3));
                let drink = if (roll & 1) == 0 {
                    CoffeeMachine
                } else {
                    WaterDispenser
                };
                n += usize::from(ctx.place(sim, drink, ox + 52, oy - 16, 2));
                n
            }
            _ => {
                ctx.add_zone(sim, FloorZoneKind::TilePantry, ox, oy, 148, 80);
                let mut n = 0;
                n += usize::from(ctx.place(sim, VendingShredder, ox - 38, oy - 12, 1));
                n += usize::from(ctx.place(sim, CoffeeMachine, ox + 8, oy - 12, 1));
                n += usize::from(ctx.place(sim, Archive, ox + 50, oy - 12, 1));
                n += usize::from(ctx.place(sim, Planter, ox - 52, oy + 22, 4));
                n
            }
        },
        OfficeTheme::Pantry => match roll % 3 {
            0 => stamp_lounge_booth(sim, ctx, ox, oy, oy < 0),
            1 => stamp_pantry_bar(sim, ctx, ox, oy, false),
            _ => {
                ctx.add_zone(sim, FloorZoneKind::CarpetBoard, ox, oy, 150, 92);
                let mut n = 0;
                n += usize::from(ctx.place(sim, ConferenceTable, ox, oy, 1));
                n += usize::from(ctx.place(sim, TaskChair, ox - 18, oy - 34, 1));
                n += usize::from(ctx.place(sim, TaskChair, ox + 18, oy + 34, 3));
                n += usize::from(ctx.place(sim, Planter, ox + 54, oy, 2));
                n
            }
        },
        OfficeTheme::Server | OfficeTheme::Exec => match roll % 2 {
            0 => {
                ctx.add_zone(sim, FloorZoneKind::CarpetWork, ox, oy, 156, 92);
                let mut n = 0;
                n += usize::from(ctx.place(sim, CubicleDesk, ox - 22, oy, 1));
                n += usize::from(ctx.place(sim, CubicleDesk, ox + 22, oy, 1));
                n += usize::from(ctx.place(sim, TaskChair, ox - 22, oy - 30, 1));
                n += usize::from(ctx.place(sim, TaskChair, ox + 22, oy - 30, 1));
                n += usize::from(ctx.place(sim, Whiteboard, ox, oy + 34, 3));
                n
            }
            _ => {
                ctx.add_zone(sim, FloorZoneKind::Caution, ox, oy, 150, 84);
                let mut n = 0;
                n += usize::from(ctx.place(sim, ExplosiveBattery, ox - 38, oy, 4));
                n += usize::from(ctx.place(sim, CableReel, ox, oy, 1));
                n += usize::from(ctx.place(sim, CryoTank, ox + 38, oy, 2));
                n
            }
        },
    }
}

/// 8. Classic 1600×1000 wall-hugging perimeter office trim (keeps the main N/S and E/W
///    avenues clear while dressing the outer walls with real office fixtures).
pub(super) fn stamp_perimeter_office_trim(
    sim: &mut Sim,
    ctx: &StampCtx,
    theme: OfficeTheme,
) -> usize {
    use PropKind::*;
    let mut placed = 0;
    for &wx in &[-640, -340, 340, 640] {
        match theme {
            OfficeTheme::Office => {
                placed += usize::from(ctx.place(sim, Archive, wx - 18, -445, 1));
                placed += usize::from(ctx.place(sim, Archive, wx + 18, -445, 1));
                let south = if wx < 0 { Planter } else { Whiteboard };
                placed += usize::from(ctx.place(sim, south, wx, 445, 3));
            }
            OfficeTheme::Pantry => {
                let north = if wx.abs() > 500 { Planter } else { Couch };
                let south = if wx.abs() > 500 { Archive } else { Whiteboard };
                placed += usize::from(ctx.place(sim, north, wx, -445, 1));
                placed += usize::from(ctx.place(sim, south, wx, 445, 3));
            }
            OfficeTheme::Server => {
                placed += usize::from(ctx.place(sim, CableReel, wx, -445, 1));
                placed += usize::from(ctx.place(sim, Archive, wx, 445, 3));
            }
            OfficeTheme::Exec => {
                placed += usize::from(ctx.place(sim, Planter, wx, -445, 1));
                placed += usize::from(ctx.place(sim, Bollard, wx, 445, 3));
            }
        }
    }
    for &wy in &[-310, 310] {
        let side = match theme {
            OfficeTheme::Server => LootServerBlue,
            OfficeTheme::Pantry => VendingShredder,
            OfficeTheme::Office | OfficeTheme::Exec => Archive,
        };
        placed += usize::from(ctx.place(sim, side, -738, wy, 4));
        placed += usize::from(ctx.place(sim, side, 738, wy, 2));
    }
    placed
}
