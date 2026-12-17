//! Real clustered office floor plans for Tower rooms (adapted across compact `9×7..12×6`, standard
//! `11×8..13×8`, and wide skybridge `18..24×6` Tower rooms).
//!
//! Uses shared `office_stamps` primitives so every room features genuine joined
//! workstation rows, walnut conference suites with surrounding chairs, mosaic
//! pantry bars with lounge booths, and opposing hot/cold datacenter server aisles
//! while keeping doorways (`100u`), pedestals, switches, and combat lanes 100% open.

use super::office_stamps::{
    ColSide, OfficeTheme, PodSide, StampCtx, stamp_conference_suite, stamp_cubicle_col,
    stamp_cubicle_pod, stamp_lounge_booth, stamp_pantry_bar, stamp_secondary_bay,
    stamp_server_aisle,
};
use super::{FloorZoneKind, PropKind, RoomDef, RoomKind, Sim, TOWER_TILE, TileKind, TowerState};

fn has_door_on_side(tower: &TowerState, room: RoomDef, side: u8) -> bool {
    let is_door = |c: usize, r: usize| {
        matches!(
            tower.tile(c, r),
            TileKind::DoorOpen | TileKind::DoorVault | TileKind::WallCracked
        )
    };
    let (x0, y0, w, h) = (
        usize::from(room.x0),
        usize::from(room.y0),
        usize::from(room.w),
        usize::from(room.h),
    );
    match side {
        // North wall
        0 => (x0 + 1..x0 + w - 1).any(|c| is_door(c, y0)),
        // South wall
        1 => (x0 + 1..x0 + w - 1).any(|c| is_door(c, y0 + h - 1)),
        // West wall
        2 => (y0 + 1..y0 + h - 1).any(|r| is_door(x0, r)),
        // East wall
        _ => (y0 + 1..y0 + h - 1).any(|r| is_door(x0 + w - 1, r)),
    }
}

impl TowerState {
    /// Deterministic 3-way architectural plan per room (`0..3`).
    /// No draws from shop or combat RNG, and opening a door or breaking furniture
    /// never changes the plan.
    pub(crate) fn interior_variant(&self, room: RoomDef) -> u8 {
        let v = self.rooms[1];
        let key = [self.layout_id, self.floor, self.lap, v.x0, v.y0, room.id]
            .into_iter()
            .fold(21u32, |h, b| h.wrapping_mul(16777619) ^ u32::from(b));
        ((key ^ (key >> 16)) % 3) as u8
    }
}

impl Sim {
    pub(super) fn dress_rooms(&mut self) {
        let room_count = usize::from(self.tower.room_count);
        for i in 0..room_count {
            let room = self.tower.rooms[i];
            let plan = self.tower.interior_variant(room);
            let sign = if (room.x0 ^ room.y0 ^ self.tower.lap) & 1 == 0 {
                1
            } else {
                -1
            };
            self.dress_single_tower_room(room, plan, sign);
        }
    }

    fn dress_single_tower_room(&mut self, room: RoomDef, plan: u8, sign: i32) {
        use PropKind::*;
        let iw = (i32::from(room.w) - 2) * TOWER_TILE;
        let ih = (i32::from(room.h) - 2) * TOWER_TILE;
        let half_w = iw / 2;
        let half_h = ih / 2;
        let wide = room.w >= 18;
        let tall = room.h >= 8;

        // Keep center open in rooms that host player spawns, room-task triggers, or
        // the 4F CombatMeeting mini-boss.
        let center_clear = match room.kind {
            RoomKind::BossHall => 120,
            RoomKind::CombatMeeting => 50,
            RoomKind::Atrium | RoomKind::CombatPantry => 58,
            RoomKind::Vault | RoomKind::Secret => 56,
            _ => 52,
        };
        let ctx = StampCtx::tower_room(room, sign, center_clear);
        let roll = u32::from(plan)
            .wrapping_add(u32::from(room.id) * 5)
            .wrapping_add(u32::from(self.tower.floor) * 3);

        match room.kind {
            // ── 1. Atrium / Lobby: welcome carpet axis + reception desk + lounge booths ──
            RoomKind::Atrium => {
                ctx.add_zone(self, FloorZoneKind::CarpetReception, 0, 0, 108, ih - 24);
                let nx = (half_w - 84).max(120);
                let ny = (half_h - 36).max(108);
                let place_reception = |sim: &mut Self, prefs: &[(i32, i32, u8)]| {
                    for &(rx, ry, rf) in prefs {
                        if ctx.place(sim, ReceptionDesk, rx, ry, rf) {
                            return;
                        }
                    }
                };
                match plan {
                    0 => {
                        place_reception(
                            self,
                            &[
                                (0, -ny, 1),
                                (-nx + 8, -ny, 1),
                                (nx - 8, -ny, 1),
                                (-nx + 8, ny, 3),
                                (nx - 8, ny, 3),
                            ],
                        );
                        ctx.place(self, Bollard, -56, -24, 1);
                        ctx.place(self, Bollard, 56, -24, 1);
                        stamp_lounge_booth(self, &ctx, -nx + 12, ny - 14, false);
                        stamp_lounge_booth(self, &ctx, nx - 12, ny - 14, false);
                        ctx.place(self, Whiteboard, -nx + 10, -ny, 1);
                        ctx.place(self, WaterDispenser, nx - 28, -ny, 1);
                        ctx.place(self, Planter, nx + 24, -ny, 1);
                    }
                    1 => {
                        place_reception(
                            self,
                            &[
                                (nx - 8, -ny, 1),
                                (-nx + 8, -ny, 1),
                                (0, -ny, 1),
                                (nx - 8, ny, 3),
                            ],
                        );
                        stamp_lounge_booth(self, &ctx, -nx + 14, -ny + 14, true);
                        ctx.place(self, Couch, nx - 14, ny - 4, 3);
                        ctx.place(self, TeaCart, nx - 14, ny - 40, 1);
                        ctx.place(self, WaterDispenser, -nx + 14, ny - 6, 3);
                        ctx.place(self, Planter, -nx - 24, ny - 6, 3);
                        ctx.place(self, Whiteboard, 20, -ny, 1);
                        ctx.place(self, Bollard, -56, 32, 1);
                        ctx.place(self, Bollard, 56, 32, 1);
                    }
                    _ => {
                        place_reception(
                            self,
                            &[
                                (-nx + 8, ny, 3),
                                (nx - 8, ny, 3),
                                (0, -ny, 1),
                                (-nx + 8, -ny, 1),
                            ],
                        );
                        ctx.place(self, Whiteboard, -nx + 12, -ny, 1);
                        ctx.place(self, TaskChair, -nx + 12, -ny + 32, 3);
                        ctx.place(self, TaskChair, -nx + 44, -ny + 32, 3);
                        ctx.place(self, WaterDispenser, nx - 36, -ny, 1);
                        ctx.place(self, Planter, nx + 18, -ny, 1);
                        stamp_lounge_booth(self, &ctx, nx - 14, ny - 22, false);
                        stamp_lounge_booth(self, &ctx, -nx + 14, ny - 22, false);
                        ctx.place(self, Planter, -nx - 24, -ny, 1);
                    }
                }
                // Ensure every Atrium lobby always has at least one welcoming waiting couch
                // opposite the reception counter even when doors occupy two walls.
                let has_couch = self
                    .world_props
                    .props
                    .iter()
                    .any(|p| p.active && p.room_id == room.id && p.kind == Couch);
                if !has_couch {
                    for &(lx, ly, f) in &[
                        (-nx + 4, ny - 4, 3),
                        (nx - 4, ny - 4, 3),
                        (-nx + 4, -ny + 4, 1),
                        (nx - 4, -ny + 4, 1),
                        (0, -ny + 4, 1),
                    ] {
                        if ctx.place(self, Couch, lx, ly, f) {
                            ctx.place(self, TeaCart, lx, ly + if f == 1 { 36 } else { -36 }, 4 - f);
                            break;
                        }
                    }
                }
            }

            // ── 2. Open Cubicles: real multi-desk workstation pods + partitions + chairs ──
            RoomKind::CombatCubicles => {
                let e_a = match roll % 3 {
                    0 => CoffeeMachine,
                    1 => ExplosiveBattery,
                    _ => WaterDispenser,
                };
                let e_b = match (roll + 1) % 3 {
                    0 => OilDrum,
                    1 => CryoTank,
                    _ => CoffeeMachine,
                };

                if wide {
                    // Long skybridges (18..24 × 6): 4 full inward-facing workstation rows
                    // lining both north and south bays with a wide central combat highway!
                    let y_n = -(half_h - 20);
                    let y_s = half_h - 20;
                    let outer_x = (half_w - 175).max(330);
                    let inner_x = 165;
                    let cols_n = if room.w >= 22 { 3 } else { 2 };
                    stamp_cubicle_pod(
                        self,
                        &ctx,
                        -outer_x,
                        y_n,
                        cols_n,
                        PodSide::SouthOfSpine,
                        Some(Planter),
                        Some(e_a),
                    );
                    stamp_cubicle_pod(
                        self,
                        &ctx,
                        outer_x,
                        y_n,
                        cols_n,
                        PodSide::SouthOfSpine,
                        Some(CryoTank),
                        Some(Planter),
                    );
                    stamp_cubicle_pod(
                        self,
                        &ctx,
                        -outer_x,
                        y_s,
                        cols_n,
                        PodSide::NorthOfSpine,
                        Some(Planter),
                        Some(ExplosiveBattery),
                    );
                    stamp_cubicle_pod(
                        self,
                        &ctx,
                        outer_x,
                        y_s,
                        cols_n,
                        PodSide::NorthOfSpine,
                        Some(e_b),
                        Some(Planter),
                    );
                    // Mid-bridge clusters (variant-differentiated)
                    if plan == 0 {
                        stamp_cubicle_pod(
                            self,
                            &ctx,
                            -inner_x,
                            y_n,
                            2,
                            PodSide::SouthOfSpine,
                            None,
                            None,
                        );
                        stamp_cubicle_pod(
                            self,
                            &ctx,
                            inner_x,
                            y_s,
                            2,
                            PodSide::NorthOfSpine,
                            None,
                            None,
                        );
                    } else if plan == 1 {
                        stamp_conference_suite(self, &ctx, -inner_x, y_s - 22, 2, false, e_a);
                        stamp_conference_suite(self, &ctx, inner_x, y_n + 22, 2, false, e_b);
                    } else {
                        stamp_lounge_booth(self, &ctx, -inner_x, y_s - 24, false);
                        stamp_cubicle_pod(
                            self,
                            &ctx,
                            inner_x,
                            y_n,
                            2,
                            PodSide::SouthOfSpine,
                            None,
                            Some(Whiteboard),
                        );
                    }
                } else if room.h <= 6 {
                    // Compact 12×6 (`ih = 256`): north & south wall-hugging workstation bays
                    // leave a crisp ~76u central E-W highway + central N-S aisle!
                    let y_n = -(half_h - 18);
                    let y_s = half_h - 18;
                    let wing_x = (half_w - 132).max(150);
                    match plan {
                        0 => {
                            stamp_cubicle_pod(
                                self,
                                &ctx,
                                -wing_x,
                                y_n,
                                3,
                                PodSide::SouthOfSpine,
                                Some(Planter),
                                Some(e_a),
                            );
                            stamp_cubicle_pod(
                                self,
                                &ctx,
                                wing_x,
                                y_s,
                                3,
                                PodSide::NorthOfSpine,
                                Some(e_b),
                                Some(Planter),
                            );
                            stamp_cubicle_pod(
                                self,
                                &ctx,
                                wing_x,
                                y_n,
                                2,
                                PodSide::SouthOfSpine,
                                None,
                                Some(Archive),
                            );
                            stamp_cubicle_pod(
                                self,
                                &ctx,
                                -wing_x,
                                y_s,
                                2,
                                PodSide::NorthOfSpine,
                                Some(Archive),
                                None,
                            );
                        }
                        1 => {
                            stamp_cubicle_pod(
                                self,
                                &ctx,
                                -wing_x,
                                y_n,
                                3,
                                PodSide::SouthOfSpine,
                                Some(Planter),
                                Some(ExplosiveBattery),
                            );
                            stamp_cubicle_pod(
                                self,
                                &ctx,
                                wing_x,
                                y_n,
                                3,
                                PodSide::SouthOfSpine,
                                Some(CryoTank),
                                Some(Planter),
                            );
                            stamp_cubicle_pod(
                                self,
                                &ctx,
                                -wing_x,
                                y_s,
                                2,
                                PodSide::NorthOfSpine,
                                Some(Whiteboard),
                                None,
                            );
                            stamp_cubicle_pod(
                                self,
                                &ctx,
                                wing_x,
                                y_s,
                                2,
                                PodSide::NorthOfSpine,
                                None,
                                Some(WaterDispenser),
                            );
                        }
                        _ => {
                            stamp_cubicle_pod(
                                self,
                                &ctx,
                                -wing_x,
                                y_n,
                                3,
                                PodSide::SouthOfSpine,
                                Some(Archive),
                                Some(e_a),
                            );
                            stamp_cubicle_pod(
                                self,
                                &ctx,
                                wing_x,
                                y_s,
                                3,
                                PodSide::NorthOfSpine,
                                Some(e_b),
                                Some(Archive),
                            );
                            ctx.place(self, Whiteboard, wing_x, y_n + 14, 1);
                            ctx.place(self, TaskChair, wing_x - 24, y_n + 46, 3);
                            ctx.place(self, TaskChair, wing_x + 24, y_n + 46, 3);
                            stamp_lounge_booth(self, &ctx, -wing_x, y_s - 22, false);
                        }
                    }
                } else {
                    // Standard 11×7, 11×8, 13×7 (`ih = 320..384`): full clustered workstation islands!
                    let wing_x = (half_w * 54 / 100).max(145);
                    let row_y = if tall { 98 } else { 84 };
                    let edge_n = -(half_h - 20);
                    let edge_s = half_h - 20;
                    let cnt = if room.w >= 11 { 3 } else { 2 };
                    match plan {
                        0 => {
                            // Twin back-to-back diagonal pods (if h>=8) or deep inward pods + standup corner!
                            if tall {
                                stamp_cubicle_pod(
                                    self,
                                    &ctx,
                                    -wing_x,
                                    -row_y,
                                    cnt,
                                    PodSide::Double,
                                    Some(Planter),
                                    Some(e_a),
                                );
                                stamp_cubicle_pod(
                                    self,
                                    &ctx,
                                    wing_x,
                                    row_y,
                                    cnt,
                                    PodSide::Double,
                                    Some(e_b),
                                    Some(Planter),
                                );
                            } else {
                                stamp_cubicle_pod(
                                    self,
                                    &ctx,
                                    -wing_x,
                                    edge_n,
                                    cnt,
                                    PodSide::SouthOfSpine,
                                    Some(Planter),
                                    Some(e_a),
                                );
                                stamp_cubicle_pod(
                                    self,
                                    &ctx,
                                    wing_x,
                                    edge_s,
                                    cnt,
                                    PodSide::NorthOfSpine,
                                    Some(e_b),
                                    Some(Planter),
                                );
                                stamp_cubicle_pod(
                                    self,
                                    &ctx,
                                    -wing_x,
                                    edge_s,
                                    2,
                                    PodSide::NorthOfSpine,
                                    Some(Archive),
                                    None,
                                );
                            }
                            // Agile standup whiteboard bay in NE
                            ctx.add_zone(
                                self,
                                FloorZoneKind::CarpetWork,
                                wing_x,
                                edge_n + 36,
                                132,
                                84,
                            );
                            ctx.place(self, Whiteboard, wing_x, edge_n + 14, 1);
                            ctx.place(self, TaskChair, wing_x - 28, edge_n + 48, 3);
                            ctx.place(self, TaskChair, wing_x + 28, edge_n + 48, 3);
                            ctx.place(self, WaterDispenser, wing_x + 62, edge_n + 20, 2);
                            // Archive pair in SW
                            ctx.place(self, Archive, -wing_x - 20, edge_s - 12, 3);
                            ctx.place(self, Archive, -wing_x + 18, edge_s - 12, 3);
                        }
                        1 => {
                            // 4-quadrant tech office bays (all 4 corners packed with desks & chairs!)
                            stamp_cubicle_pod(
                                self,
                                &ctx,
                                -wing_x,
                                edge_n,
                                cnt,
                                PodSide::SouthOfSpine,
                                Some(Planter),
                                Some(e_a),
                            );
                            stamp_cubicle_pod(
                                self,
                                &ctx,
                                wing_x,
                                edge_n,
                                cnt,
                                PodSide::SouthOfSpine,
                                Some(CryoTank),
                                Some(Planter),
                            );
                            stamp_cubicle_pod(
                                self,
                                &ctx,
                                -wing_x,
                                edge_s,
                                cnt,
                                PodSide::NorthOfSpine,
                                Some(Planter),
                                Some(ExplosiveBattery),
                            );
                            stamp_cubicle_pod(
                                self,
                                &ctx,
                                wing_x,
                                edge_s,
                                cnt,
                                PodSide::NorthOfSpine,
                                Some(e_b),
                                Some(Planter),
                            );
                        }
                        _ => {
                            // Quadrant vertical workstation columns hugging the 4 corner bays
                            // (naturally clears all 4 mid-wall doorways even on 4-door hubs!)
                            let col_x = half_w - 20;
                            let col_y = (half_h - 62).max(94);
                            stamp_cubicle_col(
                                self,
                                &ctx,
                                -col_x,
                                -col_y,
                                2,
                                ColSide::EastOfSpine,
                                None,
                                Some(e_a),
                            );
                            stamp_cubicle_col(
                                self,
                                &ctx,
                                col_x,
                                col_y,
                                2,
                                ColSide::WestOfSpine,
                                Some(e_b),
                                None,
                            );
                            stamp_cubicle_pod(
                                self,
                                &ctx,
                                wing_x,
                                edge_n,
                                cnt,
                                PodSide::SouthOfSpine,
                                Some(Whiteboard),
                                Some(Planter),
                            );
                            stamp_cubicle_pod(
                                self,
                                &ctx,
                                -wing_x,
                                edge_s,
                                cnt,
                                PodSide::NorthOfSpine,
                                Some(Planter),
                                Some(ExplosiveBattery),
                            );
                            // Add opposite-corner short pod so 4-door + secret-wall rooms stay lush!
                            stamp_cubicle_pod(
                                self,
                                &ctx,
                                wing_x,
                                edge_s,
                                2,
                                PodSide::NorthOfSpine,
                                Some(Archive),
                                None,
                            );
                        }
                    }
                }
            }

            // ── 3. Meeting Room: joined walnut conference suites + surrounding chairs + whiteboards ──
            RoomKind::CombatMeeting => {
                let drink = if (roll & 1) == 0 {
                    CoffeeMachine
                } else {
                    WaterDispenser
                };
                let north_door = has_door_on_side(&self.tower, room, 0);
                let south_door = has_door_on_side(&self.tower, room, 1);
                let secs = if room.w >= 11 { 3 } else { 2 };
                let row_y = (half_h - 54).clamp(84, 152);
                let wing_x = (half_w - 64).max(120);
                let bx = (half_w - 92).clamp(124, 150);
                if north_door || south_door {
                    // Door on N/S axis: keep the central N-S lane open and place opposing
                    // walnut conference suites cleanly in the corner bays!
                    stamp_conference_suite(self, &ctx, -bx, -row_y, 2, false, drink);
                    stamp_conference_suite(self, &ctx, bx, row_y, 2, false, drink);
                    if plan == 0 {
                        stamp_conference_suite(self, &ctx, bx, -row_y, 2, false, drink);
                        stamp_lounge_booth(self, &ctx, -bx, row_y, false);
                    } else if plan == 1 {
                        stamp_lounge_booth(self, &ctx, bx, -row_y, true);
                        stamp_conference_suite(self, &ctx, -bx, row_y, 2, false, drink);
                    } else {
                        stamp_conference_suite(self, &ctx, -bx, row_y, 2, false, drink);
                        ctx.place(self, Whiteboard, bx, -row_y - 16, 1);
                        ctx.place(self, TaskChair, bx - 22, -row_y + 18, 3);
                        ctx.place(self, TaskChair, bx + 22, -row_y + 18, 3);
                        ctx.place(self, Archive, bx - 20, -row_y - 44, 1);
                    }
                    ctx.place(self, ExplosiveBattery, -wing_x, 0, 4);
                    ctx.place(self, OilDrum, wing_x, 0, 2);
                } else {
                    match plan {
                        0 => {
                            stamp_conference_suite(self, &ctx, 0, -row_y, secs, true, drink);
                            stamp_conference_suite(self, &ctx, 0, row_y, secs, false, drink);
                            ctx.place(self, ExplosiveBattery, -wing_x, row_y, 4);
                            ctx.place(self, OilDrum, wing_x, -row_y, 2);
                            ctx.place(self, Planter, -wing_x, -row_y, 1);
                            ctx.place(self, Planter, wing_x, row_y, 3);
                        }
                        1 => {
                            stamp_conference_suite(self, &ctx, 0, -row_y, secs, true, drink);
                            stamp_conference_suite(self, &ctx, -bx, row_y, 2, false, drink);
                            stamp_lounge_booth(self, &ctx, bx, row_y, false);
                            ctx.place(self, ExplosiveBattery, -wing_x, -row_y + 34, 4);
                            ctx.place(self, OilDrum, wing_x, -row_y + 34, 2);
                        }
                        _ => {
                            stamp_conference_suite(self, &ctx, -bx, -row_y, 2, false, drink);
                            stamp_conference_suite(self, &ctx, bx, row_y, 2, false, drink);
                            ctx.place(self, Whiteboard, bx, -row_y - 16, 1);
                            ctx.place(self, TaskChair, bx - 24, -row_y + 18, 3);
                            ctx.place(self, TaskChair, bx + 24, -row_y + 18, 3);
                            ctx.place(self, Archive, -bx - 20, row_y + 16, 3);
                            ctx.place(self, Archive, -bx + 18, row_y + 16, 3);
                            ctx.place(self, ExplosiveBattery, -bx, row_y - 26, 4);
                            ctx.place(self, OilDrum, bx, -row_y + 42, 2);
                        }
                    }
                }
            }

            // ── 4. Pantry: mosaic coffee bar + dual cozy lounge booths + elemental triangle ──
            RoomKind::CombatPantry => {
                let north_door = has_door_on_side(&self.tower, room, 0);
                let bar_y = (half_h - 54).clamp(84, 152);
                let wing_x = (half_w - 86).max(115);
                if north_door {
                    // North doorway opens toward the BreakLounge wing: vary NW/NE flanking bars
                    // & south seating across all 3 plans so layouts stay genuinely distinct!
                    let flip = if plan == 1 { -1 } else { 1 };
                    ctx.add_zone(self, FloorZoneKind::TilePantry, -wing_x, -bar_y, 132, 82);
                    ctx.add_zone(self, FloorZoneKind::TilePantry, wing_x, -bar_y, 132, 82);
                    ctx.place(
                        self,
                        CoffeeMachine,
                        -wing_x * flip - 22 * flip,
                        -bar_y - 12,
                        1,
                    );
                    ctx.place(
                        self,
                        WaterDispenser,
                        -wing_x * flip + 22 * flip,
                        -bar_y - 12,
                        1,
                    );
                    ctx.place(self, TeaCart, -wing_x * flip, -bar_y + 24, 3);
                    ctx.place(
                        self,
                        CoffeeMachine,
                        wing_x * flip - 22 * flip,
                        -bar_y - 12,
                        1,
                    );
                    ctx.place(
                        self,
                        LootServerBlue,
                        wing_x * flip + 22 * flip,
                        -bar_y - 12,
                        1,
                    );
                    ctx.place(self, OilDrum, wing_x * flip, -bar_y + 26, 3);
                    if plan == 2 {
                        ctx.add_zone(self, FloorZoneKind::TilePantry, -wing_x, bar_y, 136, 82);
                        ctx.place(self, CoffeeMachine, -wing_x - 24, bar_y, 3);
                        ctx.place(self, TeaCart, -wing_x + 18, bar_y, 3);
                        ctx.place(self, Planter, -wing_x - 56, bar_y + 18, 3);
                        stamp_lounge_booth(self, &ctx, wing_x, bar_y, false);
                    } else {
                        stamp_lounge_booth(self, &ctx, -wing_x, bar_y, false);
                        stamp_lounge_booth(self, &ctx, wing_x, bar_y, false);
                    }
                    // Ensure at least 2 coffee machines even when an off-center north door clips one bay.
                    let coffee_n = self
                        .world_props
                        .props
                        .iter()
                        .filter(|p| p.active && p.room_id == room.id && p.kind == CoffeeMachine)
                        .count();
                    if coffee_n < 2 {
                        for &(cx_off, cy_off, f) in &[
                            (-wing_x - 20, 0, 4),
                            (wing_x + 20, 0, 2),
                            (0, -bar_y, 1),
                            (-wing_x, bar_y - 46, 1),
                            (wing_x, bar_y - 46, 1),
                        ] {
                            if ctx.place(self, CoffeeMachine, cx_off, cy_off, f) {
                                break;
                            }
                        }
                    }
                } else {
                    match plan {
                        0 => {
                            stamp_pantry_bar(self, &ctx, 0, -bar_y, false);
                            stamp_lounge_booth(self, &ctx, -wing_x, bar_y, false);
                            stamp_lounge_booth(self, &ctx, wing_x, bar_y, false);
                            ctx.place(self, OilDrum, -wing_x - 36, -bar_y, 4);
                            ctx.place(self, LootServerBlue, wing_x + 32, -bar_y, 2);
                        }
                        1 => {
                            stamp_pantry_bar(self, &ctx, -wing_x + 30, -bar_y, false);
                            stamp_lounge_booth(self, &ctx, wing_x, -bar_y, true);
                            stamp_lounge_booth(self, &ctx, -wing_x, bar_y, false);
                            ctx.place(self, CoffeeMachine, wing_x, bar_y - 12, 3);
                            ctx.place(self, WaterDispenser, wing_x - 42, bar_y - 12, 3);
                            ctx.place(self, TeaCart, wing_x, bar_y + 22, 1);
                            ctx.place(self, OilDrum, wing_x + 38, bar_y, 2);
                            ctx.place(self, Planter, -wing_x - 44, -bar_y, 1);
                        }
                        _ => {
                            stamp_pantry_bar(self, &ctx, 0, -bar_y, false);
                            ctx.add_zone(self, FloorZoneKind::TilePantry, -wing_x, bar_y, 140, 82);
                            ctx.place(self, CoffeeMachine, -wing_x - 24, bar_y, 3);
                            ctx.place(self, TeaCart, -wing_x + 18, bar_y, 3);
                            ctx.place(self, Planter, -wing_x - 56, bar_y + 18, 3);
                            stamp_lounge_booth(self, &ctx, wing_x, bar_y, false);
                            ctx.place(self, Whiteboard, -wing_x - 10, -bar_y - 18, 1);
                            ctx.place(self, LootServerBlue, wing_x + 28, -bar_y, 2);
                        }
                    }
                }
            }

            // ── 5. Server Rack: opposing hot/cold server aisles flanking the central core lane ──
            RoomKind::ServerRack => {
                // Note: `tower.rs` spawns the room-task switch `LootServerBlue` at `(cx, cy - 65)`.
                // Flanking aisles keep the central discharge lane (`x = cx ± 68`) open!
                let wing_x = (half_w - 86).max(148);
                let row_y = (half_h - 52).clamp(80, 128);
                match plan {
                    0 => {
                        if room.w <= 9 {
                            // Narrow 9-wide server annex: north & south horizontal rack banks
                            // avoid both E/W door aprons and mid-row Gap/WallGlass tiles!
                            let y_n = -(half_h - 30);
                            let y_s = half_h - 30;
                            let hx = (half_w - 86).max(118);
                            ctx.add_zone(self, FloorZoneKind::ColdAisle, 0, y_n + 26, iw - 64, 52);
                            ctx.add_zone(self, FloorZoneKind::ColdAisle, 0, y_s - 26, iw - 64, 52);
                            for dx in [-40, 0, 40] {
                                ctx.place(self, LootServerBlue, -hx + dx, y_n, 1);
                                ctx.place(self, LootServerBlue, hx + dx, y_n, 1);
                                ctx.place(self, LootServerBlue, -hx + dx, y_s, 3);
                                ctx.place(self, LootServerBlue, hx + dx, y_s, 3);
                            }
                            ctx.place(self, CryoTank, -hx + 40, y_n + 44, 1);
                            ctx.place(self, ExplosiveBattery, hx - 40, y_s - 44, 3);
                            ctx.place(self, CableReel, hx - 40, y_n + 44, 1);
                            ctx.place(self, Archive, -hx + 40, y_s - 44, 3);
                        } else {
                            // Dual vertical hot/cold aisles on west & east wings (up to 12 racks!)
                            let cnt = if room.h >= 8 { 4 } else { 3 };
                            stamp_server_aisle(self, &ctx, -wing_x, 0, cnt, false);
                            stamp_server_aisle(self, &ctx, wing_x, 0, cnt, false);
                            ctx.place(self, CableReel, -wing_x + 48, row_y + 14, 3);
                            ctx.place(self, CableReel, wing_x - 48, -row_y - 14, 1);
                            ctx.place(self, Bollard, -92, row_y + 16, 3);
                            ctx.place(self, Bollard, 92, -row_y - 16, 1);
                        }
                    }
                    1 => {
                        // Horizontal hot/cold server aisles + ops monitoring desk bay
                        let cnt = if room.w >= 11 { 3 } else { 2 };
                        let hx = (half_w - 110).max(128);
                        if room.h <= 6 {
                            // Compact 6-tile height (`half_h = 128`): center both opposing
                            // horizontal aisles vertically (`y = ±44`, edges `±63 <= 122`)!
                            stamp_server_aisle(self, &ctx, -hx, 0, cnt, true);
                            stamp_server_aisle(self, &ctx, hx, 0, cnt, true);
                            ctx.place(self, CableReel, -hx, -(half_h - 24), 1);
                            ctx.place(self, Archive, hx, half_h - 24, 3);
                        } else {
                            let sy = (half_h - 72).clamp(56, 84);
                            stamp_server_aisle(self, &ctx, -hx, -sy, cnt, true);
                            stamp_server_aisle(self, &ctx, hx, sy, cnt, true);
                            stamp_secondary_bay(self, &ctx, hx, -sy, OfficeTheme::Server, 0);
                            stamp_secondary_bay(self, &ctx, -hx, sy, OfficeTheme::Server, 1);
                        }
                    }
                    _ => {
                        // 4-bank corner compute clusters + cable reels + protective bollards
                        let hx = (half_w - 94).max(132);
                        for &sy in &[-1, 1] {
                            let y_outer = sy * (half_h - 30);
                            let y_inner = sy * (half_h - 72);
                            let f = if sy < 0 { 1 } else { 3 };
                            ctx.add_zone(
                                self,
                                FloorZoneKind::ColdAisle,
                                -hx,
                                sy * (half_h - 50),
                                136,
                                56,
                            );
                            ctx.add_zone(
                                self,
                                FloorZoneKind::ColdAisle,
                                hx,
                                sy * (half_h - 50),
                                136,
                                56,
                            );
                            for dx in [-40, 0, 40] {
                                ctx.place(self, LootServerBlue, -hx + dx, y_outer, f);
                                ctx.place(self, LootServerBlue, hx + dx, y_outer, f);
                            }
                            if sy < 0 {
                                ctx.place(self, CryoTank, -hx + 40, y_inner, f);
                                ctx.place(self, ExplosiveBattery, hx - 40, y_inner, f);
                                ctx.place(self, CableReel, -hx, y_inner, f);
                                ctx.place(self, Archive, hx, y_inner, f);
                            } else {
                                ctx.place(self, ExplosiveBattery, -hx + 40, y_inner, f);
                                ctx.place(self, CryoTank, hx - 40, y_inner, f);
                                ctx.place(self, Archive, -hx, y_inner, f);
                                ctx.place(self, CableReel, hx, y_inner, f);
                            }
                        }
                    }
                }
                // Guarantee every ServerRack room meets the spec minimum (>= 6 servers, >= 1 CryoTank,
                // >= 1 ExplosiveBattery) even on compact rooms where off-center doors clip an aisle.
                let count_sr = |s: &Sim, k: PropKind| {
                    s.world_props
                        .props
                        .iter()
                        .filter(|p| p.active && p.room_id == room.id && p.kind == k)
                        .count()
                };
                let candidates = [
                    (-wing_x, -(half_h - 32), 1),
                    (wing_x, -(half_h - 32), 1),
                    (-wing_x, half_h - 32, 3),
                    (wing_x, half_h - 32, 3),
                    (-wing_x + 42, -(half_h - 32), 1),
                    (wing_x - 42, -(half_h - 32), 1),
                    (-wing_x + 42, half_h - 32, 3),
                    (wing_x - 42, half_h - 32, 3),
                    (-(half_w - 36), 0, 4),
                    (half_w - 36, 0, 2),
                    (-(half_w - 36), -44, 4),
                    (half_w - 36, 44, 2),
                ];
                if count_sr(self, CryoTank) == 0 {
                    for &(ox, oy, f) in &candidates {
                        if ctx.place(self, CryoTank, ox, oy, f) {
                            break;
                        }
                    }
                }
                if count_sr(self, ExplosiveBattery) == 0 {
                    for &(ox, oy, f) in &candidates {
                        if ctx.place(self, ExplosiveBattery, ox, oy, f) {
                            break;
                        }
                    }
                }
                for &(ox, oy, f) in &candidates {
                    if count_sr(self, LootServerBlue) >= 6 {
                        break;
                    }
                    ctx.place(self, LootServerBlue, ox, oy, f);
                }
            }

            // ── 6. Elite Trial: symmetric stress-test lab with bollards, partitions & monitors ──
            RoomKind::EliteTrial => {
                let wing_x = (half_w - 92).max(145);
                let row_y = (half_h - 32).clamp(80, 128);
                ctx.add_zone(self, FloorZoneKind::Caution, 0, 0, 210, 150);
                for &(sx, sy) in &[(-1, -1), (1, -1), (-1, 1), (1, 1)] {
                    let f = if sy < 0 { 1 } else { 3 };
                    ctx.place(self, Bollard, sx * (wing_x + 36), sy * row_y, f);
                    ctx.place(self, Bollard, sx * wing_x, sy * row_y, f);
                }
                if plan == 0 {
                    stamp_cubicle_pod(
                        self,
                        &ctx,
                        -wing_x,
                        -(half_h - 20),
                        2,
                        PodSide::SouthOfSpine,
                        None,
                        Some(CableReel),
                    );
                    stamp_cubicle_pod(
                        self,
                        &ctx,
                        wing_x,
                        half_h - 20,
                        2,
                        PodSide::NorthOfSpine,
                        Some(Archive),
                        None,
                    );
                    ctx.place(self, CubiclePartition, wing_x, -(half_h - 22), 1);
                    ctx.place(self, CubiclePartition, -wing_x, half_h - 22, 3);
                } else {
                    stamp_secondary_bay(self, &ctx, -wing_x, -row_y + 18, OfficeTheme::Server, 0);
                    stamp_secondary_bay(self, &ctx, wing_x, row_y - 18, OfficeTheme::Server, 1);
                    ctx.place(self, CubiclePartition, wing_x, -row_y + 8, 1);
                    ctx.place(self, CubiclePartition, -wing_x, row_y - 8, 3);
                }
            }

            // ── 7. Break Lounge: plush woven carpet oasis with dual lounge booths & cafe bar ──
            RoomKind::BreakLounge => {
                ctx.add_zone(
                    self,
                    FloorZoneKind::CarpetLounge,
                    0,
                    0,
                    (iw * 74 / 100).max(260),
                    (ih * 68 / 100).max(160),
                );
                let wing_x = (half_w - 102).max(122);
                let row_y = (half_h - 46).clamp(76, 128);
                if wide {
                    let outer_x = (half_w - 190).max(290);
                    stamp_lounge_booth(self, &ctx, -outer_x, row_y, false);
                    stamp_lounge_booth(self, &ctx, outer_x, row_y, false);
                    stamp_lounge_booth(self, &ctx, -outer_x, -row_y, true);
                    stamp_lounge_booth(self, &ctx, outer_x, -row_y, true);
                    stamp_pantry_bar(self, &ctx, 0, -row_y, false);
                    ctx.place(self, Planter, -150, row_y, 3);
                    ctx.place(self, Planter, 150, row_y, 3);
                } else if plan == 0 {
                    stamp_lounge_booth(self, &ctx, -wing_x, row_y, false);
                    stamp_lounge_booth(self, &ctx, wing_x, row_y, false);
                    ctx.place(self, WaterDispenser, wing_x, -row_y, 1);
                    ctx.place(self, Planter, wing_x + 42, -row_y, 1);
                    ctx.place(self, Planter, -wing_x - 42, -row_y, 1);
                    ctx.place(self, Whiteboard, 0, -row_y - 6, 1);
                } else {
                    stamp_lounge_booth(self, &ctx, -wing_x, -row_y + 6, true);
                    stamp_lounge_booth(self, &ctx, wing_x, row_y - 6, false);
                    ctx.place(self, Couch, -wing_x, row_y, 3);
                    ctx.place(self, Planter, -wing_x + 48, row_y, 3);
                    ctx.place(self, WaterDispenser, wing_x - 10, -row_y, 1);
                    ctx.place(self, TaskChair, wing_x + 34, -row_y, 2);
                }
            }

            // ── 8. Boss Hall: ceremonial corner fixtures + central crest carpet; lanes 100% open ──
            RoomKind::BossHall => {
                let zone_kind = if self.tower.floor == 7 {
                    FloorZoneKind::ColdAisle
                } else {
                    FloorZoneKind::CarpetBoard
                };
                ctx.add_zone(self, zone_kind, 0, 0, 320, 200);
                let cx_out = half_w - 38;
                let cy_out = half_h - 32;
                let corner_prop = if self.tower.floor == 7 {
                    LootServerBlue
                } else {
                    Couch
                };
                for &(sx, sy) in &[(-1, -1), (1, -1), (-1, 1), (1, 1)] {
                    let f = if sy < 0 { 1 } else { 3 };
                    ctx.place(self, Bollard, sx * cx_out, sy * cy_out, f);
                    ctx.place(self, corner_prop, sx * (cx_out - 56), sy * cy_out, f);
                    ctx.place(self, Planter, sx * cx_out, sy * (cy_out - 48), f);
                }
            }

            // ── 9. Vault: executive archive stacks + velvet-rope bollards ──
            RoomKind::Vault => {
                ctx.add_zone(self, FloorZoneKind::CarpetBoard, 0, 0, iw - 96, 112);
                let wx = half_w - 36;
                let wy = half_h - 26;
                ctx.place(self, Archive, -wx, -wy, 1);
                ctx.place(self, Archive, -wx + 36, -wy, 1);
                ctx.place(self, Archive, wx, -wy, 1);
                ctx.place(self, Archive, wx - 36, -wy, 1);
                for &bx in &[-92, -52, 52, 92] {
                    ctx.place(self, Bollard, bx, wy - 14, 1);
                }
            }

            // ── 10. Secret Closet: tucked archives, partition & cable spool ──
            RoomKind::Secret => {
                let wx = half_w - 28;
                let wy = half_h - 24;
                ctx.place(self, Archive, -wx, -wy, 1);
                ctx.place(self, Archive, wx, -wy, 1);
                ctx.place(self, CubiclePartition, -wx, wy, 3);
                ctx.place(self, CableReel, wx, wy, 3);
            }
        }
    }
}
