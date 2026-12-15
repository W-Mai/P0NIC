//! Tight-Knit Open Office Floor (`48 x 32` fixed zero-alloc tile grid),
//! deterministic floor generator (1F..4F + hidden 5F/B2/404 + Victory Lap),
//! natural bomb-free wall breaching, 3-path Vault Door opening (Pay / +15% Debt /
//! Blast -> 10s Security Lockdown), and seamless room combat lockouts.

use mirui::types::Fixed;

use super::props::{PropKind, SurfaceKind};
use super::rng::Rng;
use super::shop::OfferKind;
use super::{Phase, Sim, SimEvent};
use crate::data::{ActiveArtifactId, EnemyId, ItemPool, MiddlewareId, TransformTag};

pub const TOWER_TILE: i32 = 80;
pub const TOWER_COLS: usize = 64;
pub const TOWER_ROWS: usize = 44;
pub const TOWER_CELLS: usize = TOWER_COLS * TOWER_ROWS;
pub const TOWER_W: Fixed = Fixed::from_int(TOWER_COLS as i32 * TOWER_TILE);
pub const TOWER_H: Fixed = Fixed::from_int(TOWER_ROWS as i32 * TOWER_TILE);
pub const MAX_ROOMS: usize = 14;
pub const TOWER_LAYOUT_COUNT: usize = 6;

/// Game mode selector: classic 20-wave arena or seamless Tower of Crunch dungeon.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum RunMode {
    #[default]
    Classic,
    Tower,
}

/// 1-byte tile encoding for the 48x32 fixed floor grid (1,536 bytes total).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum TileKind {
    #[default]
    Void = 0,
    Floor = 1,
    WallSolid = 2,
    WallGlass = 3,
    WallCracked = 4,
    DoorOpen = 5,
    DoorLaser = 6,
    DoorVault = 7,
}

impl TileKind {
    pub const fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Floor,
            2 => Self::WallSolid,
            3 => Self::WallGlass,
            4 => Self::WallCracked,
            5 => Self::DoorOpen,
            6 => Self::DoorLaser,
            7 => Self::DoorVault,
            _ => Self::Void,
        }
    }

    pub const fn walkable(self) -> bool {
        matches!(self, Self::Floor | Self::DoorOpen)
    }

    pub const fn blocks_shot(self) -> bool {
        matches!(
            self,
            Self::WallSolid
                | Self::WallGlass
                | Self::WallCracked
                | Self::DoorLaser
                | Self::DoorVault
        )
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum RoomKind {
    #[default]
    Atrium = 0,
    CombatPantry = 1,
    CombatCubicles = 2,
    CombatMeeting = 3,
    Vault = 4,
    Secret = 5,
    BossHall = 6,
    /// High-risk elite gauntlet (2F+): spawns extra elites, clearing drops a free T3/T4 3D pedestal!
    EliteTrial = 7,
    /// Datacenter server aisle (2F+): dense LootServerBlue racks + Cryo/Battery chain demolition!
    ServerRack = 8,
    /// Peaceful break oasis (3F+): VendingShredder, CoffeeMachine, Heal pickups & half-price pedestal!
    BreakLounge = 9,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RoomDef {
    pub active: bool,
    pub id: u8,
    pub kind: RoomKind,
    pub x0: u8,
    pub y0: u8,
    pub w: u8,
    pub h: u8,
    pub cleared: bool,
    pub entered: bool,
    pub discovered: bool,
    pub combat_waves_left: u8,
}

impl RoomDef {
    pub fn center_world(self) -> (Fixed, Fixed) {
        let cx = (i32::from(self.x0) * 2 + i32::from(self.w)) * TOWER_TILE / 2;
        let cy = (i32::from(self.y0) * 2 + i32::from(self.h)) * TOWER_TILE / 2;
        (Fixed::from_int(cx), Fixed::from_int(cy))
    }

    pub fn contains_tile(self, col: usize, row: usize) -> bool {
        self.active
            && col >= usize::from(self.x0)
            && col < usize::from(self.x0 + self.w)
            && row >= usize::from(self.y0)
            && row < usize::from(self.y0 + self.h)
    }
}

/// Complete fixed-size, zero-alloc state for the active Tower of Crunch floor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TowerState {
    pub active: bool,
    /// Current floor index (`1..=4` regular, `5` = Nasdaq 5F, `6` = 404 Void, `7` = B2 Prod DB).
    pub floor: u8,
    /// Victory Lap count (`0` = first ascent, `1+` = endless Victory Lap!).
    pub lap: u8,
    /// 48x32 tile map stored as compact `u8` (`TileKind`).
    pub tiles: [u8; TOWER_CELLS],
    /// Accumulated breach damage per tile (for natural wall/glass/vault-door destruction).
    pub tile_hp: [u8; TOWER_CELLS],
    pub rooms: [RoomDef; MAX_ROOMS],
    pub room_count: u8,
    pub current_room: u8,
    /// Room currently locked in active combat (`None` when free to roam).
    pub active_combat_room: Option<u8>,
    pub combat_wave_timer: Fixed,
    /// 10-second Security Lockdown fight timer triggered by blasting a `DoorVault`!
    pub vault_lockdown_timer: Fixed,
    pub vault_unlocked: bool,
    pub secret_breached: bool,
    pub boss_defeated_this_floor: bool,
    pub elevator_ready: bool,
    pub elevator_x: Fixed,
    pub elevator_y: Fixed,
    pub glitch_rift_ready: bool,
    pub glitch_rift_x: Fixed,
    pub glitch_rift_y: Fixed,
    pub can_enter_nasdaq_5f: bool,
    pub can_enter_void_404: bool,
    pub can_enter_prod_b2: bool,
    pub nasdaq_5f_defeated: bool,
    pub void_404_defeated: bool,
    pub prod_b2_defeated: bool,
    /// True once the Atrium Shopkeeper workbench has rolled its 4 floor offers.
    pub workbench_opened: bool,
    /// Number of regular combat rooms cleared on this floor (drives 70%+ Code Auditor spawns).
    pub rooms_cleared_count: u8,
    /// Active 70%+ Tech Debt Red-Hot Black-Market Glitch Rift portal.
    pub black_market_rift_ready: bool,
    pub black_market_rift_spawned: bool,
    pub black_market_rift_x: Fixed,
    pub black_market_rift_y: Fixed,
    /// Selected floor architectural blueprint (`0..TOWER_LAYOUT_COUNT`).
    pub layout_id: u8,
    /// Combat room index (`2`, `3`, or `5`) sharing the breachable `WallCracked` with `Secret` (`4`).
    pub secret_host_room: u8,
}

impl Default for TowerState {
    fn default() -> Self {
        Self {
            active: false,
            floor: 1,
            lap: 0,
            tiles: [TileKind::Void as u8; TOWER_CELLS],
            tile_hp: [0; TOWER_CELLS],
            rooms: [RoomDef::default(); MAX_ROOMS],
            room_count: 0,
            current_room: 0,
            active_combat_room: None,
            combat_wave_timer: Fixed::ZERO,
            vault_lockdown_timer: Fixed::ZERO,
            vault_unlocked: false,
            secret_breached: false,
            boss_defeated_this_floor: false,
            elevator_ready: false,
            elevator_x: Fixed::ZERO,
            elevator_y: Fixed::ZERO,
            glitch_rift_ready: false,
            glitch_rift_x: Fixed::ZERO,
            glitch_rift_y: Fixed::ZERO,
            can_enter_nasdaq_5f: false,
            can_enter_void_404: false,
            can_enter_prod_b2: false,
            nasdaq_5f_defeated: false,
            void_404_defeated: false,
            prod_b2_defeated: false,
            workbench_opened: false,
            rooms_cleared_count: 0,
            black_market_rift_ready: false,
            black_market_rift_spawned: false,
            black_market_rift_x: Fixed::ZERO,
            black_market_rift_y: Fixed::ZERO,
            layout_id: 0,
            secret_host_room: 3,
        }
    }
}

impl TowerState {
    #[inline]
    pub fn tile(&self, col: usize, row: usize) -> TileKind {
        if col >= TOWER_COLS || row >= TOWER_ROWS {
            return TileKind::Void;
        }
        TileKind::from_u8(self.tiles[row * TOWER_COLS + col])
    }

    #[inline]
    pub fn set_tile(&mut self, col: usize, row: usize, kind: TileKind) {
        if col >= TOWER_COLS || row >= TOWER_ROWS {
            return;
        }
        let idx = row * TOWER_COLS + col;
        self.tiles[idx] = kind as u8;
        self.tile_hp[idx] = match kind {
            TileKind::WallCracked => 120,
            TileKind::WallGlass => 90,
            TileKind::DoorVault => 120,
            _ => 0,
        };
    }

    /// World position -> `(col, row)` tile coordinates.
    pub fn world_to_tile(x: Fixed, y: Fixed) -> (usize, usize) {
        let c = (x.to_int() / TOWER_TILE).clamp(0, TOWER_COLS as i32 - 1) as usize;
        let r = (y.to_int() / TOWER_TILE).clamp(0, TOWER_ROWS as i32 - 1) as usize;
        (c, r)
    }

    /// Test the exact tiles crossed by a ground-level shot. Cross-products
    /// avoid rounding shallow angles into the wrong tile near a corner.
    pub(super) fn shot_path_clear(&self, x: Fixed, y: Fixed, tx: Fixed, ty: Fixed) -> bool {
        if !self.active {
            return true;
        }
        let (mut col, mut row) = Self::world_to_tile(x, y);
        let (end_col, end_row) = Self::world_to_tile(tx, ty);
        let tile = i64::from(Fixed::from_int(TOWER_TILE).to_bits());
        let axis = |cell: usize, from: Fixed, to: Fixed| {
            let origin = i64::from(from.to_bits());
            let delta = i64::from(to.to_bits()) - origin;
            let edge = (cell as i64 + i64::from(delta > 0)) * tile;
            (delta.signum() as isize, (edge - origin).abs(), delta.abs())
        };
        let (sx, mut left_x, dx) = axis(col, x, tx);
        let (sy, mut left_y, dy) = axis(row, y, ty);
        loop {
            if self.tile(col, row).blocks_shot() {
                return false;
            }
            if (col, row) == (end_col, end_row) {
                return true;
            }
            let cross_x = col != end_col && (row == end_row || left_x * dy <= left_y * dx);
            let cross_y = row != end_row && (col == end_col || left_y * dx <= left_x * dy);
            if cross_x {
                col = col.saturating_add_signed(sx);
                left_x += tile;
            }
            if cross_y {
                row = row.saturating_add_signed(sy);
                left_y += tile;
            }
        }
    }

    /// Deterministically generate a tight-knit 7-zone office floor (`48x32`)
    /// from 6 curated architectural layouts × horizontal mirror (`12` distinct
    /// silhouettes) with zero empty corridors, guaranteed glass wall between
    /// Atrium & Vault, cracked secret wall abutting a combat zone, and 2-tile
    /// clear doorways!
    pub fn generate(floor: u8, lap: u8, seed: u64) -> Self {
        let mut base_rng = Rng::new(seed ^ (u64::from(lap) << 48) ^ 0x544F_5745_5231);
        let base_layout = base_rng.below(TOWER_LAYOUT_COUNT as u32) as usize;
        // Rotate blueprint per floor so consecutive floors inside one run never repeat.
        let layout_id =
            ((base_layout + usize::from(floor.saturating_sub(1))) % TOWER_LAYOUT_COUNT) as u8;
        let mut mirror_rng =
            Rng::new(seed ^ (u64::from(floor) << 32) ^ (u64::from(lap) << 48) ^ 0x4D49_5252);
        let mirror_x = mirror_rng.below(2) == 1;
        Self::generate_with_layout(floor, lap, layout_id, mirror_x)
    }

    /// How many extra expansion wing rooms a given `(floor, lap)` adds on top
    /// of the 7 canonical base zones, so maps grow progressively larger and more
    /// labyrinthine as the run climbs deeper into the corporate tower:
    /// - 1F: 7 rooms (compact onboarding)
    /// - 2F: 9 rooms (+2 branch wings & flanking loops)
    /// - 3F: 10 rooms (+3 wings + interior breakable glass baffles)
    /// - 4F: 11 rooms (+4 wings + multi-loop annex + cover pillars)
    /// - 5F / 404 / B2: 12 rooms (+5 grand citadel wings)
    /// - Victory Lap 1+: 12–13 rooms (full interconnected megacomplex)
    pub const fn extra_rooms_for_floor(floor: u8, lap: u8) -> usize {
        if lap > 0 {
            let extra = 4usize + lap as usize;
            if extra > 6 { 6 } else { extra }
        } else {
            match floor {
                0 | 1 => 0,
                2 => 2,
                3 => 3,
                4 => 4,
                _ => 5,
            }
        }
    }

    /// Total room count for a given `(floor, lap)`.
    pub const fn expected_room_count(floor: u8, lap: u8) -> u8 {
        (7 + Self::extra_rooms_for_floor(floor, lap)) as u8
    }

    /// Generate a specific Tower floor layout (`layout_id: 0..6`, optional horizontal mirror),
    /// progressively expanding with extra branch wings, flanking loops, and interior
    /// tactical glass partitions as `floor` and `lap` climb higher.
    pub fn generate_with_layout(floor: u8, lap: u8, layout_id: u8, mirror_x: bool) -> Self {
        struct FloorBlueprint {
            /// Canonical base 7 zones:
            /// 0: Atrium, 1: Vault, 2: CombatPantry, 3: CombatMeeting,
            /// 4: Secret, 5: CombatCubicles, 6: BossHall.
            rooms: [(RoomKind, u8, u8, u8, u8, u8); 7],
            doors: &'static [(usize, usize)],
            secret_host: usize,
            /// Progressive expansion wing rooms (`7..13`), strictly disjoint and
            /// abutting earlier rooms so each floor unlocks deeper loops & wings.
            extra_rooms: [(RoomKind, u8, u8, u8, u8, u8); 6],
            /// Doors added when each expansion room is unlocked: `(room_index, partner_index)`.
            extra_doors: &'static [(usize, usize)],
        }
        const BLUEPRINTS: [FloorBlueprint; TOWER_LAYOUT_COUNT] = [
            // 0: Classic Cross -> Expanding Corporate Quad (7..13 rooms)
            FloorBlueprint {
                rooms: [
                    (RoomKind::Atrium, 27, 14, 10, 7, 0),
                    (RoomKind::Vault, 27, 9, 10, 5, 0),
                    (RoomKind::CombatPantry, 18, 14, 9, 7, 2),
                    (RoomKind::CombatMeeting, 37, 14, 9, 7, 2),
                    (RoomKind::Secret, 46, 15, 6, 5, 0),
                    (RoomKind::CombatCubicles, 26, 21, 12, 6, 2),
                    (RoomKind::BossHall, 25, 27, 14, 9, 1),
                ],
                doors: &[(0, 2), (0, 3), (0, 5), (5, 6)],
                secret_host: 3,
                extra_rooms: [
                    (RoomKind::ServerRack, 15, 21, 11, 6, 2), // 7: SW Server Aisle
                    (RoomKind::EliteTrial, 38, 21, 11, 6, 2), // 8: SE Elite Trial
                    (RoomKind::BreakLounge, 18, 7, 9, 7, 0),  // 9: NW Break Oasis
                    (RoomKind::ServerRack, 8, 14, 10, 7, 3),  // 10: Far West Server Wing
                    (RoomKind::EliteTrial, 37, 7, 10, 7, 3),  // 11: NE Apex Elite Trial
                    (RoomKind::BreakLounge, 39, 27, 10, 8, 0), // 12: South-East Sanctuary Lounge
                ],
                extra_doors: &[
                    (7, 2),
                    (7, 5),
                    (8, 3),
                    (8, 5),
                    (9, 2),
                    (10, 2),
                    (11, 3),
                    (12, 8),
                ],
            },
            // 1: Courtyard Loop -> Grand Double-Ring Atrium with North Skybridge (7..13 rooms)
            FloorBlueprint {
                rooms: [
                    (RoomKind::Atrium, 26, 14, 10, 8, 0),
                    (RoomKind::Vault, 26, 9, 10, 5, 0),
                    (RoomKind::CombatPantry, 17, 15, 9, 7, 2),
                    (RoomKind::CombatMeeting, 36, 15, 9, 7, 2),
                    (RoomKind::Secret, 11, 16, 6, 5, 0),
                    (RoomKind::CombatCubicles, 20, 22, 22, 6, 2),
                    (RoomKind::BossHall, 24, 28, 14, 9, 1),
                ],
                doors: &[(0, 2), (0, 3), (2, 5), (3, 5), (5, 6)],
                secret_host: 2,
                extra_rooms: [
                    (RoomKind::ServerRack, 36, 8, 9, 7, 2),   // 7: NE Server Aisle
                    (RoomKind::EliteTrial, 45, 15, 10, 8, 2), // 8: East Elite Trial
                    (RoomKind::BreakLounge, 17, 8, 9, 7, 0),  // 9: NW Break Oasis
                    (RoomKind::ServerRack, 10, 22, 10, 7, 3), // 10: SW Server Wing
                    (RoomKind::EliteTrial, 42, 23, 11, 6, 3), // 11: SE Elite Loop
                    (RoomKind::BreakLounge, 21, 2, 20, 6, 0), // 12: North Sanctuary Skybridge
                ],
                extra_doors: &[
                    (7, 3),
                    (8, 3),
                    (9, 2),
                    (10, 5),
                    (11, 5),
                    (11, 8),
                    (12, 9),
                    (12, 7),
                ],
            },
            // 2: Executive East-West Spine -> Multi-Wing Tech Campus (7..13 rooms)
            FloorBlueprint {
                rooms: [
                    (RoomKind::Atrium, 12, 18, 10, 8, 0),
                    (RoomKind::Vault, 12, 13, 10, 5, 0),
                    (RoomKind::CombatPantry, 12, 26, 10, 7, 2),
                    (RoomKind::CombatMeeting, 22, 11, 11, 7, 2),
                    (RoomKind::Secret, 33, 11, 7, 6, 0),
                    (RoomKind::CombatCubicles, 22, 18, 11, 8, 2),
                    (RoomKind::BossHall, 33, 17, 15, 10, 1),
                ],
                doors: &[(0, 2), (0, 5), (5, 3), (5, 6)],
                secret_host: 3,
                extra_rooms: [
                    (RoomKind::ServerRack, 22, 26, 11, 7, 2), // 7: South Server Loop
                    (RoomKind::EliteTrial, 22, 4, 11, 7, 2),  // 8: North Executive Elite Trial
                    (RoomKind::BreakLounge, 2, 18, 10, 8, 0), // 9: West Break Lounge
                    (RoomKind::ServerRack, 2, 26, 10, 7, 3),  // 10: SW Server Loop
                    (RoomKind::EliteTrial, 33, 27, 12, 7, 3), // 11: SE Apex Elite Trial
                    (RoomKind::BreakLounge, 11, 4, 11, 7, 0), // 12: NW Sanctuary Lounge
                ],
                extra_doors: &[
                    (7, 2),
                    (7, 5),
                    (8, 3),
                    (9, 0),
                    (10, 9),
                    (10, 2),
                    (11, 7),
                    (12, 8),
                ],
            },
            // 3: Twin Sanctuary Cascade -> Layered Terraces & North Arch (7..13 rooms)
            FloorBlueprint {
                rooms: [
                    (RoomKind::Atrium, 20, 14, 10, 7, 0),
                    (RoomKind::Vault, 20, 9, 10, 5, 0),
                    (RoomKind::CombatPantry, 11, 14, 9, 7, 2),
                    (RoomKind::CombatMeeting, 30, 14, 10, 7, 2),
                    (RoomKind::Secret, 18, 22, 6, 5, 0),
                    (RoomKind::CombatCubicles, 24, 21, 11, 7, 2),
                    (RoomKind::BossHall, 35, 21, 14, 10, 1),
                ],
                doors: &[(0, 2), (0, 3), (0, 5), (3, 5), (5, 6)],
                secret_host: 5,
                extra_rooms: [
                    (RoomKind::ServerRack, 30, 7, 10, 7, 2), // 7: NE Server Aisle
                    (RoomKind::EliteTrial, 40, 14, 10, 7, 2), // 8: Far East Elite Trial
                    (RoomKind::BreakLounge, 11, 7, 9, 7, 0), // 9: NW Break Oasis
                    (RoomKind::ServerRack, 2, 14, 9, 7, 3),  // 10: Far West Server Wing
                    (RoomKind::EliteTrial, 24, 28, 11, 7, 3), // 11: South Elite Terrace
                    (RoomKind::BreakLounge, 15, 1, 20, 6, 0), // 12: North Sky-Arch Lounge
                ],
                extra_doors: &[(7, 3), (8, 3), (9, 2), (10, 2), (11, 5), (12, 9), (12, 7)],
            },
            // 4: Central Vault Fortress -> Outer Perimeter Bastion (7..13 rooms)
            FloorBlueprint {
                rooms: [
                    (RoomKind::Atrium, 27, 27, 10, 7, 0),
                    (RoomKind::Vault, 27, 22, 10, 5, 0),
                    (RoomKind::CombatPantry, 18, 22, 9, 10, 2),
                    (RoomKind::CombatMeeting, 37, 22, 9, 10, 2),
                    (RoomKind::Secret, 46, 23, 6, 5, 0),
                    (RoomKind::CombatCubicles, 20, 16, 24, 6, 2),
                    (RoomKind::BossHall, 25, 7, 14, 9, 1),
                ],
                doors: &[(0, 2), (0, 3), (2, 5), (3, 5), (5, 6)],
                secret_host: 3,
                extra_rooms: [
                    (RoomKind::ServerRack, 8, 22, 10, 8, 2), // 7: West Server Bastion
                    (RoomKind::EliteTrial, 10, 15, 10, 7, 2), // 8: NW Elite Loop
                    (RoomKind::BreakLounge, 44, 15, 10, 7, 0), // 9: NE Break Oasis
                    (RoomKind::ServerRack, 27, 34, 10, 7, 3), // 10: South Server Promenade
                    (RoomKind::EliteTrial, 17, 32, 10, 7, 3), // 11: SW Elite Loop
                    (RoomKind::BreakLounge, 37, 32, 10, 7, 0), // 12: SE Sanctuary Loop
                ],
                extra_doors: &[
                    (7, 2),
                    (8, 7),
                    (8, 5),
                    (9, 5),
                    (10, 0),
                    (11, 2),
                    (11, 10),
                    (12, 3),
                    (12, 10),
                ],
            },
            // 5: Zigzag Skybridge -> Cascading S-Labyrinth (7..13 rooms)
            FloorBlueprint {
                rooms: [
                    (RoomKind::Atrium, 13, 20, 10, 7, 0),
                    (RoomKind::Vault, 13, 15, 10, 5, 0),
                    (RoomKind::CombatPantry, 23, 22, 9, 7, 2),
                    (RoomKind::CombatMeeting, 32, 19, 9, 8, 2),
                    (RoomKind::Secret, 24, 29, 7, 5, 0),
                    (RoomKind::CombatCubicles, 28, 12, 13, 7, 2),
                    (RoomKind::BossHall, 41, 11, 13, 10, 1),
                ],
                doors: &[(0, 2), (2, 3), (3, 5), (5, 6)],
                secret_host: 2,
                extra_rooms: [
                    (RoomKind::ServerRack, 41, 21, 10, 7, 2), // 7: SE Server Wing
                    (RoomKind::EliteTrial, 28, 5, 13, 7, 2),  // 8: North Elite Trial
                    (RoomKind::BreakLounge, 3, 20, 10, 7, 0), // 9: West Break Lounge
                    (RoomKind::ServerRack, 13, 27, 10, 7, 3), // 10: SW Server Annex
                    (RoomKind::EliteTrial, 32, 27, 9, 7, 3),  // 11: Far SE Elite Trial
                    (RoomKind::BreakLounge, 17, 6, 11, 7, 0), // 12: NW Sanctuary Skybridge
                ],
                extra_doors: &[(7, 3), (8, 5), (9, 0), (10, 0), (11, 3), (12, 8)],
            },
        ];

        let idx = usize::from(layout_id) % TOWER_LAYOUT_COUNT;
        let bp = &BLUEPRINTS[idx];
        let extra_count = Self::extra_rooms_for_floor(floor, lap);
        let total_rooms = 7 + extra_count;
        let mut t = Self {
            active: true,
            floor,
            lap,
            layout_id: idx as u8,
            secret_host_room: bp.secret_host as u8,
            ..Default::default()
        };

        let carve_room = |t: &mut Self, i: usize, spec: (RoomKind, u8, u8, u8, u8, u8)| {
            let (kind, rx0, ry0, rw, rh, base_waves) = spec;
            let x0 = if mirror_x {
                (TOWER_COLS as u8).saturating_sub(rx0 + rw)
            } else {
                rx0
            };
            // On deeper floors (4F+ or Lap 1+), combat rooms keep brisk escalation without slog.
            let waves = if base_waves >= 2 && (floor >= 5 || lap >= 1) && i >= 7 {
                base_waves.max(3)
            } else {
                base_waves
            };
            t.rooms[i] = RoomDef {
                active: true,
                id: i as u8,
                kind,
                x0,
                y0: ry0,
                w: rw,
                h: rh,
                cleared: waves == 0,
                entered: kind == RoomKind::Atrium,
                discovered: kind == RoomKind::Atrium || kind == RoomKind::Vault,
                combat_waves_left: waves,
            };
            for r in usize::from(ry0)..usize::from(ry0 + rh) {
                for c in usize::from(x0)..usize::from(x0 + rw) {
                    let edge = c == usize::from(x0)
                        || c == usize::from(x0 + rw - 1)
                        || r == usize::from(ry0)
                        || r == usize::from(ry0 + rh - 1);
                    if edge {
                        if t.tile(c, r) == TileKind::Void {
                            t.set_tile(c, r, TileKind::WallSolid);
                        }
                    } else {
                        t.set_tile(c, r, TileKind::Floor);
                    }
                }
            }
        };

        for (i, &spec) in bp.rooms.iter().enumerate() {
            carve_room(&mut t, i, spec);
        }
        for (k, &spec) in bp.extra_rooms.iter().enumerate().take(extra_count) {
            carve_room(&mut t, 7 + k, spec);
        }
        t.room_count = total_rooms as u8;

        // 1. Glass wall between Vault (1) & Atrium (0) + centered 2-tile DoorVault.
        t.carve_vault_glass_edge(0, 1);

        // 2. Wide open doorways between abutting base rooms.
        for &(a, b) in bp.doors {
            t.carve_shared_edge(a, b, TileKind::DoorOpen, 2);
        }

        // 3. Doorways connecting every unlocked expansion wing (creates multi-path loops!).
        for &(a, b) in bp.extra_doors {
            if a < total_rooms && b < total_rooms {
                t.carve_shared_edge(a, b, TileKind::DoorOpen, 2);
            }
        }

        // 4. Cracked Secret Wall between host combat room and Secret Room (4).
        t.carve_shared_edge(bp.secret_host, 4, TileKind::WallCracked, 3);

        // 5. Escalating interior tactical architecture on deeper floors (3F+ or Victory Lap):
        //    Carve symmetric breakable frosted-glass partitions inside spacious combat rooms
        //    while strictly keeping room centers and 2-tile perimeter doorway lanes open.
        if floor >= 3 || lap > 0 {
            for ri in 0..total_rooms {
                let rm = t.rooms[ri];
                let is_combat = matches!(
                    rm.kind,
                    RoomKind::CombatPantry
                        | RoomKind::CombatMeeting
                        | RoomKind::CombatCubicles
                        | RoomKind::ServerRack
                        | RoomKind::EliteTrial
                );
                if !is_combat || rm.w < 9 || rm.h < 6 {
                    continue;
                }
                let cx = usize::from(rm.x0) + usize::from(rm.w) / 2;
                let cy = usize::from(rm.y0) + usize::from(rm.h) / 2;
                let offset = if rm.w >= 14 { 3 } else { 2 };
                // Leave a wide central corridor around `(cx, cy)` and >= 1 walkable lane from walls.
                for side in [-1isize, 1isize] {
                    let gx = (cx as isize + side * offset) as usize;
                    if gx >= usize::from(rm.x0) + 2 && gx + 2 < usize::from(rm.x0 + rm.w) {
                        t.set_tile(gx, cy, TileKind::WallGlass);
                        if (floor >= 4 || lap > 0) && rm.h >= 7 && cy >= usize::from(rm.y0) + 3 {
                            t.set_tile(gx, cy - 1, TileKind::WallGlass);
                        }
                    }
                }
            }
        }

        // Elevator spawns at BossHall center.
        let (ex, ey) = t.rooms[6].center_world();
        t.elevator_x = ex;
        t.elevator_y = ey;
        t
    }

    /// Carve a transparent `WallGlass` partition + centered 2-tile `DoorVault`
    /// along the shared horizontal edge between Atrium (`a`) and Vault (`b`).
    fn carve_vault_glass_edge(&mut self, a: usize, b: usize) {
        let ra = self.rooms[a];
        let rb = self.rooms[b];
        let (top, bot) = if rb.y0 + rb.h == ra.y0 {
            (rb, ra)
        } else if ra.y0 + ra.h == rb.y0 {
            (ra, rb)
        } else {
            return;
        };
        let r0 = usize::from(top.y0 + top.h - 1);
        let r1 = usize::from(bot.y0);
        let c_lo = usize::from(top.x0.max(bot.x0)) + 1;
        let c_hi = usize::from((top.x0 + top.w).min(bot.x0 + bot.w)).saturating_sub(2);
        if c_lo > c_hi {
            return;
        }
        for c in c_lo..=c_hi {
            self.set_tile(c, r0, TileKind::WallGlass);
            self.set_tile(c, r1, TileKind::WallGlass);
        }
        let mid = (c_lo + c_hi) / 2;
        for c in mid..=(mid + 1).min(c_hi) {
            self.set_tile(c, r0, TileKind::DoorVault);
            self.set_tile(c, r1, TileKind::DoorVault);
        }
    }

    /// Carve a centered `span`-tile opening of `kind` across the shared 2-tile
    /// abutting boundary between room `a` and room `b` (vertical or horizontal).
    fn carve_shared_edge(&mut self, a: usize, b: usize, kind: TileKind, span: usize) {
        let ra = self.rooms[a];
        let rb = self.rooms[b];
        if ra.x0 + ra.w == rb.x0 || rb.x0 + rb.w == ra.x0 {
            let (left, right) = if ra.x0 + ra.w == rb.x0 {
                (ra, rb)
            } else {
                (rb, ra)
            };
            let c0 = usize::from(left.x0 + left.w - 1);
            let c1 = usize::from(right.x0);
            let r_lo = usize::from(left.y0.max(right.y0)) + 1;
            let r_hi = usize::from((left.y0 + left.h).min(right.y0 + right.h)).saturating_sub(2);
            if r_lo <= r_hi {
                let avail = r_hi - r_lo + 1;
                let w = span.min(avail).max(1);
                let start = r_lo + (avail - w) / 2;
                for r in start..(start + w) {
                    self.set_tile(c0, r, kind);
                    self.set_tile(c1, r, kind);
                }
            }
        } else if ra.y0 + ra.h == rb.y0 || rb.y0 + rb.h == ra.y0 {
            let (top, bot) = if ra.y0 + ra.h == rb.y0 {
                (ra, rb)
            } else {
                (rb, ra)
            };
            let r0 = usize::from(top.y0 + top.h - 1);
            let r1 = usize::from(bot.y0);
            let c_lo = usize::from(top.x0.max(bot.x0)) + 1;
            let c_hi = usize::from((top.x0 + top.w).min(bot.x0 + bot.w)).saturating_sub(2);
            if c_lo <= c_hi {
                let avail = c_hi - c_lo + 1;
                let w = span.min(avail).max(1);
                let start = c_lo + (avail - w) / 2;
                for c in start..(start + w) {
                    self.set_tile(c, r0, kind);
                    self.set_tile(c, r1, kind);
                }
            }
        }
    }

    /// Which room contains world point `(x, y)`.
    pub fn room_at(&self, x: Fixed, y: Fixed) -> Option<usize> {
        let (c, r) = Self::world_to_tile(x, y);
        self.rooms
            .iter()
            .take(usize::from(self.room_count))
            .position(|room| room.contains_tile(c, r))
    }

    /// Lock or unlock all `DoorOpen` / `DoorLaser` tiles on the perimeter of `room_id`.
    pub fn set_room_doors_locked(&mut self, room_id: usize, locked: bool) {
        if room_id >= usize::from(self.room_count) {
            return;
        }
        let room = self.rooms[room_id];
        let x0 = usize::from(room.x0).saturating_sub(1);
        let y0 = usize::from(room.y0).saturating_sub(1);
        let x1 = usize::from(room.x0 + room.w).min(TOWER_COLS - 1);
        let y1 = usize::from(room.y0 + room.h).min(TOWER_ROWS - 1);
        for r in y0..=y1 {
            for c in x0..=x1 {
                let on_rim = c <= usize::from(room.x0)
                    || c + 1 >= usize::from(room.x0 + room.w)
                    || r <= usize::from(room.y0)
                    || r + 1 >= usize::from(room.y0 + room.h);
                if !on_rim {
                    continue;
                }
                let cur = self.tile(c, r);
                if locked && cur == TileKind::DoorOpen {
                    self.set_tile(c, r, TileKind::DoorLaser);
                } else if !locked && cur == TileKind::DoorLaser {
                    self.set_tile(c, r, TileKind::DoorOpen);
                }
            }
        }
    }
}

impl Sim {
    /// Current arena logical bounds (1600x1000 in Classic, 3840x2560 in Tower).
    pub fn world_bounds(&self) -> (Fixed, Fixed) {
        if self.tower.active {
            (TOWER_W, TOWER_H)
        } else {
            (super::ARENA_W, super::ARENA_H)
        }
    }

    /// Initialize or advance to Tower of Crunch floor `floor` (and Victory Lap `lap`).
    pub fn enter_tower_floor(&mut self, floor: u8, lap: u8) {
        self.tower = TowerState::generate(floor, lap, self.config.seed);
        self.room_task = super::RoomTask::default();
        self.clearance_draws = 0;
        self.next_spawn = None;
        self.world_props.clear();
        self.focus = None;
        self.enemies.clear();
        self.feats.poisoned.fill(0);
        self.projectiles.clear();
        self.hazards.clear();
        self.pickups.clear();
        self.reset_boss_arena();
        self.boss_uid = None;
        self.player.real_hp_lost_wave = Fixed::ZERO;
        self.debt.clean_reward_claimed = false;
        self.debt.buck_pass_used = false;
        self.undo_used = false;
        self.active.revert_ring = [super::active::RevertSnapshot::default(); 5];
        self.wave = u32::from(floor) * 4;
        self.wave_time = Fixed::ZERO;
        self.meme_on_wave_start();
        self.recompute_stats();
        // Tower floors are exploration-driven (no wave timeout auto-end).
        self.wave_len = Fixed::from_int(99_999);
        let (sx, sy) = self.tower.rooms[0].center_world();
        self.player.x = sx;
        self.player.y = sy;
        // Replenish 50% blue Slack Shield on entering a new floor.
        let refill = self.player.max_shield * Fixed::HALF;
        self.add_shield(refill);
        self.tainted_wave_or_room_hook();
        self.populate_tower_floor_props();
        self.emit(SimEvent::FloorEntered { floor, lap });
    }

    fn populate_tower_floor_props(&mut self) {
        let floor = self.tower.floor;
        let room_count = usize::from(self.tower.room_count);
        for ri in 0..room_count {
            let room = self.tower.rooms[ri];
            let (cx, cy) = room.center_world();
            match room.kind {
                RoomKind::Atrium => {
                    // Atrium Shopkeeper Workbench (south-center, clear of Vault Laser Gate!)
                    // + 2 affordable/debt-eligible 3D shop pedestals flanking left & right.
                    self.spawn_prop(PropKind::Shopkeeper, cx, cy + Fixed::from_int(75), room.id);
                    let w = self.meta_pick_weapon();
                    let it = self.meta_pick_item_pool(ItemPool::RuleBreaker);
                    let tier = (floor.clamp(1, 3) + self.tower.lap).clamp(1, 4);
                    let wp = w.def().price[(tier - 1) as usize];
                    let ip = it.def().price[(tier - 1) as usize];
                    self.spawn_pedestal(
                        OfferKind::Weapon(w, tier),
                        cx - Fixed::from_int(140),
                        cy - Fixed::from_int(20),
                        if self.world_props.shop_robbed { 0 } else { wp },
                        room.id,
                        false,
                        false,
                    );
                    self.spawn_pedestal(
                        OfferKind::Item(it, tier),
                        cx + Fixed::from_int(140),
                        cy - Fixed::from_int(20),
                        if self.world_props.shop_robbed { 0 } else { ip },
                        room.id,
                        false,
                        false,
                    );
                }
                RoomKind::Vault => {
                    // High-tier Vault 3D pedestal visible straight through the Atrium glass wall!
                    let mw = MiddlewareId::ALL[self.rng.below(MiddlewareId::COUNT as u32) as usize];
                    let tier = (floor + 1).clamp(2, 4);
                    self.spawn_pedestal(
                        OfferKind::Middleware(mw, tier),
                        cx - Fixed::from_int(70),
                        cy,
                        0,
                        room.id,
                        true,
                        false,
                    );
                    let rb = self.meta_pick_item_pool(ItemPool::RuleBreaker);
                    self.spawn_pedestal(
                        OfferKind::Item(rb, tier),
                        cx + Fixed::from_int(70),
                        cy,
                        0,
                        room.id,
                        true,
                        false,
                    );
                    self.spawn_prop(
                        PropKind::VendingShredder,
                        cx,
                        cy - Fixed::from_int(90),
                        room.id,
                    );
                }
                RoomKind::Secret => {
                    // Hidden room behind WallCracked: free Active Artifact + blue shield server!
                    // On 3F and 4F, also spawns the Dark Closet that unlocks the active hero's Tainted form!
                    let art = ActiveArtifactId::ALL
                        [self.rng.below(ActiveArtifactId::COUNT as u32) as usize];
                    self.spawn_pedestal(
                        OfferKind::ActiveArtifact(art),
                        cx,
                        cy,
                        0,
                        room.id,
                        false,
                        false,
                    );
                    self.spawn_prop(
                        PropKind::LootServerBlue,
                        cx - Fixed::from_int(90),
                        cy,
                        room.id,
                    );
                    if floor == 3 || floor == 4 {
                        self.spawn_prop(
                            PropKind::TaintedCloset,
                            cx + Fixed::from_int(90),
                            cy,
                            room.id,
                        );
                    } else {
                        self.spawn_prop(
                            PropKind::LootServerBlue,
                            cx + Fixed::from_int(90),
                            cy,
                            room.id,
                        );
                    }
                }
                RoomKind::CombatPantry => {
                    self.spawn_prop(
                        PropKind::CoffeeMachine,
                        cx - Fixed::from_int(90),
                        cy,
                        room.id,
                    );
                    self.spawn_prop(
                        PropKind::CoffeeMachine,
                        cx + Fixed::from_int(90),
                        cy,
                        room.id,
                    );
                    self.spawn_prop(
                        PropKind::LootServerBlue,
                        cx,
                        cy - Fixed::from_int(85),
                        room.id,
                    );
                    self.spawn_surface(SurfaceKind::Coffee, cx, cy, Fixed::from_int(78));
                }
                RoomKind::CombatMeeting => {
                    self.spawn_prop(
                        PropKind::CubicleDesk,
                        cx - Fixed::from_int(85),
                        cy - Fixed::from_int(55),
                        room.id,
                    );
                    self.spawn_prop(
                        PropKind::CubicleDesk,
                        cx + Fixed::from_int(85),
                        cy + Fixed::from_int(55),
                        room.id,
                    );
                    self.spawn_prop(PropKind::ExplosiveBattery, cx, cy, room.id);
                    self.spawn_prop(
                        PropKind::OilDrum,
                        cx + Fixed::from_int(90),
                        cy - Fixed::from_int(55),
                        room.id,
                    );
                    // Deeper expansion wings earn an extra Loot Server reward.
                    if ri >= 7 {
                        self.spawn_prop(
                            PropKind::LootServerBlue,
                            cx - Fixed::from_int(85),
                            cy + Fixed::from_int(55),
                            room.id,
                        );
                    }
                }
                RoomKind::CombatCubicles => {
                    let spread = if room.w >= 11 { 120 } else { 85 };
                    self.spawn_prop(
                        PropKind::CubicleDesk,
                        cx - Fixed::from_int(spread),
                        cy,
                        room.id,
                    );
                    self.spawn_prop(
                        PropKind::CubicleDesk,
                        cx + Fixed::from_int(spread),
                        cy,
                        room.id,
                    );
                    self.spawn_prop(PropKind::CryoTank, cx, cy - Fixed::from_int(70), room.id);
                    self.spawn_prop(
                        PropKind::ExplosiveBattery,
                        cx,
                        cy + Fixed::from_int(70),
                        room.id,
                    );
                    if ri >= 7 {
                        self.spawn_prop(
                            PropKind::LootServerBlue,
                            cx - Fixed::from_int(spread),
                            cy - Fixed::from_int(70),
                            room.id,
                        );
                    }
                }
                RoomKind::BossHall => {
                    self.spawn_prop(
                        PropKind::StonePillar,
                        cx - Fixed::from_int(220),
                        cy - Fixed::from_int(130),
                        room.id,
                    );
                    self.spawn_prop(
                        PropKind::StonePillar,
                        cx + Fixed::from_int(220),
                        cy - Fixed::from_int(130),
                        room.id,
                    );
                    self.spawn_prop(
                        PropKind::StonePillar,
                        cx - Fixed::from_int(220),
                        cy + Fixed::from_int(130),
                        room.id,
                    );
                    self.spawn_prop(
                        PropKind::StonePillar,
                        cx + Fixed::from_int(220),
                        cy + Fixed::from_int(130),
                        room.id,
                    );
                }
                RoomKind::EliteTrial => {
                    // High-risk trial arena: twin cover pillars + explosive combo barrels.
                    self.spawn_prop(
                        PropKind::StonePillar,
                        cx - Fixed::from_int(120),
                        cy - Fixed::from_int(70),
                        room.id,
                    );
                    self.spawn_prop(
                        PropKind::StonePillar,
                        cx + Fixed::from_int(120),
                        cy + Fixed::from_int(70),
                        room.id,
                    );
                    self.spawn_prop(PropKind::ExplosiveBattery, cx, cy, room.id);
                    self.spawn_prop(
                        PropKind::OilDrum,
                        cx + Fixed::from_int(95),
                        cy - Fixed::from_int(60),
                        room.id,
                    );
                }
                RoomKind::ServerRack => {
                    // High-yield datacenter demolition aisle: 3 blue shield servers + cryo/battery chain!
                    self.spawn_prop(
                        PropKind::LootServerBlue,
                        cx - Fixed::from_int(110),
                        cy - Fixed::from_int(50),
                        room.id,
                    );
                    self.spawn_prop(
                        PropKind::LootServerBlue,
                        cx,
                        cy - Fixed::from_int(65),
                        room.id,
                    );
                    self.spawn_prop(
                        PropKind::LootServerBlue,
                        cx + Fixed::from_int(110),
                        cy - Fixed::from_int(50),
                        room.id,
                    );
                    self.spawn_prop(
                        PropKind::CryoTank,
                        cx - Fixed::from_int(70),
                        cy + Fixed::from_int(60),
                        room.id,
                    );
                    self.spawn_prop(
                        PropKind::ExplosiveBattery,
                        cx + Fixed::from_int(70),
                        cy + Fixed::from_int(60),
                        room.id,
                    );
                }
                RoomKind::BreakLounge => {
                    // Strategic rest oasis (3F+): Shredder reroll kiosk, coffee brewer, heals & discounted relic!
                    self.spawn_prop(
                        PropKind::VendingShredder,
                        cx - Fixed::from_int(115),
                        cy - Fixed::from_int(45),
                        room.id,
                    );
                    self.spawn_prop(
                        PropKind::CoffeeMachine,
                        cx + Fixed::from_int(115),
                        cy - Fixed::from_int(45),
                        room.id,
                    );
                    self.spawn_prop(
                        PropKind::LootServerBlue,
                        cx,
                        cy + Fixed::from_int(75),
                        room.id,
                    );
                    let tier = (floor + self.tower.lap).clamp(2, 4);
                    let item = self.meta_pick_item_pool(ItemPool::RuleBreaker);
                    let half_price = if self.tower.lap > 0 {
                        0
                    } else {
                        (item.def().price[(tier - 1) as usize] / 2).max(12)
                    };
                    self.spawn_pedestal(
                        OfferKind::Item(item, tier),
                        cx,
                        cy - Fixed::from_int(15),
                        half_price,
                        room.id,
                        false,
                        false,
                    );
                    self.spawn_pickup(
                        super::pickups::PickupKind::Health,
                        cx - Fixed::from_int(70),
                        cy + Fixed::from_int(40),
                        10,
                    );
                    self.spawn_pickup(
                        super::pickups::PickupKind::Health,
                        cx + Fixed::from_int(70),
                        cy + Fixed::from_int(40),
                        10,
                    );
                }
            }
        }
    }

    /// Cost to silently open the Vault Laser Gate via Path A (Pay Coins).
    pub fn vault_pay_cost(&self) -> i32 {
        45 + i32::from(self.tower.floor) * 10
    }

    /// True while the player stands close enough to interact with a locked `DoorVault`.
    pub fn near_vault_door(&self) -> bool {
        if !self.tower.active || self.tower.vault_unlocked {
            return false;
        }
        let (px, py) = (self.player.x, self.player.y);
        let (pc, pr) = TowerState::world_to_tile(px, py);
        let r0 = pr.saturating_sub(2);
        let r1 = (pr + 2).min(TOWER_ROWS - 1);
        let c0 = pc.saturating_sub(2);
        let c1 = (pc + 2).min(TOWER_COLS - 1);
        for r in r0..=r1 {
            for c in c0..=c1 {
                if self.tower.tile(c, r) == TileKind::DoorVault {
                    let tx = Fixed::from_int(c as i32 * TOWER_TILE + TOWER_TILE / 2);
                    let ty = Fixed::from_int(r as i32 * TOWER_TILE + TOWER_TILE / 2);
                    if super::dist(px, py, tx, ty) <= Fixed::from_int(125) {
                        return true;
                    }
                }
            }
        }
        false
    }

    /// True while the player stands close to the unlocked Boss Hall Elevator Portal.
    pub fn near_elevator(&self) -> bool {
        if !self.tower.active || !self.tower.elevator_ready {
            return false;
        }
        super::dist(
            self.player.x,
            self.player.y,
            self.tower.elevator_x,
            self.tower.elevator_y,
        ) <= Fixed::from_int(110)
    }

    /// True while the player stands close to the purple 4F Hidden Floor Glitch Rift.
    pub fn near_glitch_rift(&self) -> bool {
        if !self.tower.active || !self.tower.glitch_rift_ready {
            return false;
        }
        super::dist(
            self.player.x,
            self.player.y,
            self.tower.glitch_rift_x,
            self.tower.glitch_rift_y,
        ) <= Fixed::from_int(110)
    }

    /// Enter Hidden Endgame Floor `5F Nasdaq Bell Tower` (`void_404 = false`) or
    /// `404 Undefined Void` (`void_404 = true`, floor `6`).
    pub fn enter_hidden_floor(&mut self, void_404: bool) -> bool {
        if !self.tower.active || !self.tower.glitch_rift_ready {
            return false;
        }
        if void_404 && !self.tower.can_enter_void_404 {
            return false;
        }
        if !void_404 && !self.tower.can_enter_nasdaq_5f {
            return false;
        }
        let target_floor = if void_404 { 6 } else { 5 };
        let lap = self.tower.lap;
        self.enter_tower_floor(target_floor, lap);
        true
    }

    /// Enter Hidden Endgame Floor `B2 Core Prod Database` (`floor = 7`, boss `LegacyMonolith`).
    pub fn enter_prod_b2_floor(&mut self) -> bool {
        if !self.tower.active || !self.tower.glitch_rift_ready || !self.tower.can_enter_prod_b2 {
            return false;
        }
        let lap = self.tower.lap;
        self.feats.scores.mark(super::RunStat::Shortcut);
        self.enter_tower_floor(7, lap);
        true
    }

    /// True while the player stands close to a 70%+ Tech Debt Black-Market Glitch Rift.
    pub fn near_black_market_rift(&self) -> bool {
        if !self.tower.active
            || !self.tower.black_market_rift_ready
            || self.tower.active_combat_room.is_some()
        {
            return false;
        }
        super::dist(
            self.player.x,
            self.player.y,
            self.tower.black_market_rift_x,
            self.tower.black_market_rift_y,
        ) <= Fixed::from_int(110)
    }

    /// Tear open the 70%+ Tech Debt Black-Market Glitch Rift: drops 2 guaranteed
    /// T3/T4 Middleware pedestals (buyable with coins OR Force-Shippable on Debt)!
    pub fn open_black_market_rift(&mut self) -> bool {
        if !self.tower.active || !self.tower.black_market_rift_ready {
            return false;
        }
        let (rx, ry) = (
            self.tower.black_market_rift_x,
            self.tower.black_market_rift_y,
        );
        self.tower.black_market_rift_ready = false;
        for prop in &mut self.world_props.props {
            if prop.active
                && prop.kind == PropKind::GlitchRift
                && super::dist(prop.x, prop.y, rx, ry) <= Fixed::from_int(36)
            {
                prop.active = false;
                break;
            }
        }
        let room_id = self.tower.current_room;
        let py = ry + Fixed::from_int(60);
        for k in 0..2 {
            let tier = if k == 0 { 3 } else { 4 };
            let mw = MiddlewareId::ALL[self.rng.below(MiddlewareId::COUNT as u32) as usize];
            let px = rx + Fixed::from_int(if k == 0 { -56 } else { 56 });
            let price = if tier >= 4 { 115 } else { 80 };
            self.spawn_pedestal(
                OfferKind::Middleware(mw, tier),
                px,
                py,
                price,
                room_id,
                false,
                false,
            );
        }
        self.emit(SimEvent::Explosion {
            x: rx,
            y: ry,
            radius: Fixed::from_int(110),
        });
        true
    }

    /// True while the player stands close to the non-robbed Atrium Shopkeeper Workbench
    /// and no room combat lockout is active.
    pub fn near_shop_workbench(&self) -> bool {
        if !self.tower.active
            || self.tower.active_combat_room.is_some()
            || self.world_props.shop_robbed
        {
            return false;
        }
        let (px, py) = (self.player.x, self.player.y);
        self.world_props.props.iter().any(|p| {
            p.active
                && p.kind == PropKind::Shopkeeper
                && super::dist(px, py, p.x, p.y) <= Fixed::from_int(105)
        })
    }

    /// True while the player stands near the Atrium workbench counter after
    /// robbing the Shopkeeper on the current floor (used to show an explicit
    /// "Closed for this floor — reopens next floor" status card instead of
    /// silently doing nothing).
    pub fn near_robbed_shop_workbench(&self) -> bool {
        if !self.tower.active
            || self.tower.active_combat_room.is_some()
            || !self.world_props.shop_robbed
        {
            return false;
        }
        let (cx, cy) = self.tower.rooms[0].center_world();
        super::dist(self.player.x, self.player.y, cx, cy + Fixed::from_int(75))
            <= Fixed::from_int(105)
    }

    /// Open the 6-Ring & Refactor Workbench shop inside Tower of Crunch.
    /// Rolls 4 floor offers on the first visit per floor; reopening on the same
    /// floor preserves offers so there is no infinite free-reroll exploit.
    pub fn open_tower_workbench(&mut self) -> bool {
        if !self.tower.active
            || self.phase != Phase::Arena
            || self.tower.active_combat_room.is_some()
            || self.world_props.shop_robbed
        {
            return false;
        }
        if !self.tower.workbench_opened {
            self.tower.workbench_opened = true;
            self.enter_shop();
        } else {
            self.feats.visit_shop();
            self.phase = Phase::Shop;
        }
        true
    }

    /// Clamp a displaced actor position `(nx, ny)` so knockback, bowling, or
    /// black-hole pulls can NEVER shove an enemy through Tower walls or into Void.
    pub(crate) fn clamp_pos_to_tower_walkable(
        &self,
        from_x: Fixed,
        from_y: Fixed,
        nx: Fixed,
        ny: Fixed,
    ) -> (Fixed, Fixed) {
        if !self.tower.active {
            return (nx, ny);
        }
        let (tc, tr) = TowerState::world_to_tile(nx, ny);
        if self.tower.tile(tc, tr).walkable() {
            return (nx, ny);
        }
        let (cx, ry) = TowerState::world_to_tile(nx, from_y);
        if self.tower.tile(cx, ry).walkable() {
            return (nx, from_y);
        }
        let (ox, cy) = TowerState::world_to_tile(from_x, ny);
        if self.tower.tile(ox, cy).walkable() {
            return (from_x, ny);
        }
        let (fc, fr) = TowerState::world_to_tile(from_x, from_y);
        if self.tower.tile(fc, fr).walkable() {
            return (from_x, from_y);
        }
        let ri = usize::from(
            self.tower
                .active_combat_room
                .unwrap_or(self.tower.current_room),
        )
        .min(usize::from(self.tower.room_count).saturating_sub(1));
        self.tower.rooms[ri].center_world()
    }

    /// Snap an enemy spawn point `(x, y)` onto a guaranteed walkable tile inside
    /// the active locked combat room (or the player's current room) in Tower mode.
    pub(crate) fn snap_spawn_to_tower_room(&self, x: Fixed, y: Fixed) -> (Fixed, Fixed) {
        if !self.tower.active {
            return (x, y);
        }
        let room_idx = self
            .tower
            .active_combat_room
            .map(usize::from)
            .unwrap_or_else(|| usize::from(self.tower.current_room))
            .min(usize::from(self.tower.room_count).saturating_sub(1));
        let room = self.tower.rooms[room_idx];
        let min_x = Fixed::from_int((i32::from(room.x0) + 1) * TOWER_TILE + 24);
        let max_x = Fixed::from_int((i32::from(room.x0 + room.w) - 1) * TOWER_TILE - 24);
        let min_y = Fixed::from_int((i32::from(room.y0) + 1) * TOWER_TILE + 24);
        let max_y = Fixed::from_int((i32::from(room.y0 + room.h) - 1) * TOWER_TILE - 24);
        let cx = x.clamp(min_x, max_x.max(min_x));
        let cy = y.clamp(min_y, max_y.max(min_y));
        let (tc, tr) = TowerState::world_to_tile(cx, cy);
        if self.tower.tile(tc, tr).walkable() {
            (cx, cy)
        } else {
            room.center_world()
        }
    }

    /// The collector is wider than one tile. A point clamped against a wall
    /// can put it inside both the wall and the player who triggered the audit.
    /// Test its whole footprint once on arrival, inside the locked room.
    pub(super) fn collector_entry(&self, radius: Fixed) -> Option<(Fixed, Fixed)> {
        let t = &self.tower;
        let index = t.active_combat_room.unwrap_or(t.current_room);
        let room = t.rooms.get(usize::from(index))?;
        if !room.active || room.w < 4 || room.h < 4 {
            return None;
        }
        let (left, top) = (usize::from(room.x0) + 2, usize::from(room.y0) + 2);
        let (right, bottom) = (
            left + usize::from(room.w) - 4,
            top + usize::from(room.h) - 4,
        );
        // Candidates straddle four interior cells. Move edge candidates
        // towards the wall so even a small secret room offers a way out.
        let coordinate = |i: usize, first, last| {
            let offset = i32::from(i == last) - i32::from(i == first);
            Fixed::from_int(i as i32 * TOWER_TILE + offset * (TOWER_TILE - radius.to_int() - 2))
        };
        let mut best = None;
        for row in top..=bottom {
            let y = coordinate(row, top, bottom);
            'candidate: for col in left..=right {
                let x = coordinate(col, left, right);
                let d = super::dist(x, y, self.player.x, self.player.y);
                if d <= radius + self.player.radius {
                    continue;
                }
                let mut glass = false;
                for r in row - 1..=row {
                    for c in col - 1..=col {
                        match t.tile(c, r) {
                            TileKind::WallGlass => glass = true,
                            tile if tile.walkable() => {}
                            _ => continue 'candidate,
                        }
                    }
                }
                let clear = !self
                    .world_props
                    .props
                    .iter()
                    .any(|p| p.active && super::dist(x, y, p.x, p.y) <= radius + p.radius);
                // Leave two tiles of reaction space whenever possible. Prefer
                // a real partition to break, then a wall near the usual 220u.
                // Stable row order settles ties without consuming gameplay RNG.
                let edge = col == left || col == right || row == top || row == bottom;
                let score = (
                    d.min(Fixed::from_int(2 * TOWER_TILE)),
                    clear,
                    glass,
                    edge && d <= Fixed::from_int(360),
                    -(d - Fixed::from_int(220)).abs(),
                );
                if best.is_none_or(|(old, _)| score > old) {
                    best = Some((score, (x, y)));
                }
            }
        }
        best.map(|(_, position)| position)
    }

    /// Find the nearest destructible loot/hazard prop or `WallCracked` tile within
    /// `max_range` in Tower mode so default Auto-Aim can naturally breach secret
    /// walls and smash office props when no enemies are alive.
    pub(crate) fn nearest_tower_auto_target(&self, max_range: Fixed) -> Option<(Fixed, Fixed)> {
        if !self.tower.active {
            return None;
        }
        let (px, py) = (self.player.x, self.player.y);
        let mut best: Option<(Fixed, Fixed)> = None;
        let mut best_d = max_range;
        for prop in &self.world_props.props {
            if !prop.destructible()
                || self.is_switch(prop)
                || matches!(prop.kind, PropKind::Shopkeeper | PropKind::StonePillar)
            {
                continue;
            }
            let d = super::dist(px, py, prop.x, prop.y);
            if d <= best_d {
                best_d = d;
                best = Some((prop.x, prop.y));
            }
        }
        let (pc, pr) = TowerState::world_to_tile(px, py);
        let r0 = pr.saturating_sub(3);
        let r1 = (pr + 3).min(TOWER_ROWS - 1);
        let c0 = pc.saturating_sub(3);
        let c1 = (pc + 3).min(TOWER_COLS - 1);
        for r in r0..=r1 {
            for c in c0..=c1 {
                if self.tower.tile(c, r) == TileKind::WallCracked {
                    let tx = Fixed::from_int(c as i32 * TOWER_TILE + TOWER_TILE / 2);
                    let ty = Fixed::from_int(r as i32 * TOWER_TILE + TOWER_TILE / 2);
                    let d = super::dist(px, py, tx, ty);
                    if d <= best_d {
                        best_d = d;
                        best = Some((tx, ty));
                    }
                }
            }
        }
        best
    }

    /// Path A: Pay materials to drop the Vault Laser Gate silently.
    pub fn open_vault_pay(&mut self) -> bool {
        if !self.tower.active || self.tower.vault_unlocked {
            return false;
        }
        let cost = self.vault_pay_cost();
        if self.player.materials < cost {
            return false;
        }
        self.spend_materials(cost);
        self.unlock_vault_doors();
        true
    }

    /// Path B: Hardcode Bypass (+15% Tech Debt) to open the Vault Gate with zero fight.
    pub fn open_vault_debt(&mut self) -> bool {
        if !self.tower.active || self.tower.vault_unlocked || self.debt.pct >= 100 {
            return false;
        }
        self.add_tech_debt(15, true);
        self.unlock_vault_doors();
        true
    }

    /// Unlock all `DoorVault` tiles on the current floor (used by Path A, Path B, Path C, & `chmod 777`!).
    pub fn unlock_vault_doors(&mut self) {
        self.tower.vault_unlocked = true;
        for r in 0..TOWER_ROWS {
            for c in 0..TOWER_COLS {
                if self.tower.tile(c, r) == TileKind::DoorVault {
                    self.tower.set_tile(c, r, TileKind::DoorOpen);
                }
            }
        }
    }

    /// Natural bomb-free wall breaching! Damages `WallCracked`, `WallGlass`, and
    /// `DoorVault` tiles intersecting `(x, y, radius)` (`3x` damage from breach/explosions).
    /// Blasting `DoorVault` triggers Path C: the 10-second Security Lockdown fight!
    pub fn damage_tower_wall(
        &mut self,
        x: Fixed,
        y: Fixed,
        radius: Fixed,
        dmg: Fixed,
        breach: bool,
    ) -> bool {
        if !self.tower.active {
            return false;
        }
        let min_c = ((x - radius).to_int() / TOWER_TILE).clamp(0, TOWER_COLS as i32 - 1) as usize;
        let max_c = ((x + radius).to_int() / TOWER_TILE).clamp(0, TOWER_COLS as i32 - 1) as usize;
        let min_r = ((y - radius).to_int() / TOWER_TILE).clamp(0, TOWER_ROWS as i32 - 1) as usize;
        let max_r = ((y + radius).to_int() / TOWER_TILE).clamp(0, TOWER_ROWS as i32 - 1) as usize;
        let eff = ((if breach { dmg * 3 } else { dmg }).to_int()).clamp(1, 255) as u8;
        let mut broke_any = false;
        let mut broke_vault = false;
        let mut broke_secret = false;

        for r in min_r..=max_r {
            for c in min_c..=max_c {
                let tk = self.tower.tile(c, r);
                if !matches!(
                    tk,
                    TileKind::WallCracked | TileKind::WallGlass | TileKind::DoorVault
                ) {
                    continue;
                }
                let idx = r * TOWER_COLS + c;
                self.tower.tile_hp[idx] = self.tower.tile_hp[idx].saturating_sub(eff);
                if self.tower.tile_hp[idx] == 0 {
                    self.tower.set_tile(c, r, TileKind::Floor);
                    broke_any = true;
                    if tk == TileKind::DoorVault {
                        broke_vault = true;
                    } else if tk == TileKind::WallCracked {
                        broke_secret = true;
                    }
                }
            }
        }

        if broke_secret {
            // Open the full cracked pair so the player walks straight into the Secret Room!
            for r in 0..TOWER_ROWS {
                for c in 0..TOWER_COLS {
                    if self.tower.tile(c, r) == TileKind::WallCracked {
                        self.tower.set_tile(c, r, TileKind::Floor);
                    }
                }
            }
            self.tower.secret_breached = true;
            for room in &mut self.tower.rooms {
                if room.active && room.kind == RoomKind::Secret {
                    room.discovered = true;
                }
            }
            self.emit(SimEvent::SecretWallBreached { x, y });
        }

        if broke_vault && !self.tower.vault_unlocked {
            // Path C: Blasting the Vault Laser Gate triggers 10-second Security Lockdown!
            self.unlock_vault_doors();
            self.tower.vault_lockdown_timer = Fixed::from_int(10);
            let (ax, ay) = self.tower.rooms[0].center_world();
            let offsets = [
                (Fixed::from_int(-130), Fixed::from_int(-45)),
                (Fixed::from_int(130), Fixed::from_int(-45)),
                (Fixed::from_int(-130), Fixed::from_int(45)),
                (Fixed::from_int(130), Fixed::from_int(45)),
            ];
            for (k, (ox, oy)) in offsets.into_iter().enumerate() {
                self.spawn_enemy(EnemyId::Shooter, ax + ox, ay + oy, k == 0);
            }
            self.emit(SimEvent::VaultBreached { x, y });
        }

        broke_any
    }

    /// Resolve player collision against solid/locked tiles in Tower mode.
    pub(crate) fn clamp_player_to_tower(&mut self, old_x: Fixed, old_y: Fixed) {
        if !self.tower.active {
            return;
        }
        let dash_breach = self.dash.timer > Fixed::ZERO
            && (self.has_transformation(TransformTag::HardwareOps)
                || self.active.root_mode_timer > Fixed::ZERO);
        let walk_mech_breach = self.has_transformation(TransformTag::HardwareOps)
            && (self.player.vx != Fixed::ZERO || self.player.vy != Fixed::ZERO);
        let (nx, ny) = (self.player.x, self.player.y);
        let (c, r) = TowerState::world_to_tile(nx, ny);
        let tk = self.tower.tile(c, r);
        if !tk.walkable() {
            let can_smash = (dash_breach
                && matches!(
                    tk,
                    TileKind::WallCracked | TileKind::WallGlass | TileKind::DoorVault
                ))
                || (walk_mech_breach && matches!(tk, TileKind::WallCracked | TileKind::WallGlass));
            if can_smash {
                if self.damage_tower_wall(nx, ny, Fixed::from_int(48), Fixed::from_int(120), true)
                    && self.has_transformation(TransformTag::HardwareOps)
                {
                    self.emit(SimEvent::TransformPulse {
                        tag: TransformTag::HardwareOps,
                        x: nx,
                        y: ny,
                    });
                }
            } else {
                // Slide along X or Y independently so doorways feel silky smooth!
                let (cx, ry) = TowerState::world_to_tile(nx, old_y);
                let (ox, cy) = TowerState::world_to_tile(old_x, ny);
                if self.tower.tile(cx, ry).walkable() {
                    self.player.y = old_y;
                } else if self.tower.tile(ox, cy).walkable() {
                    self.player.x = old_x;
                } else {
                    let (oc, or) = TowerState::world_to_tile(old_x, old_y);
                    if self.tower.tile(oc, or).walkable() {
                        self.player.x = old_x;
                        self.player.y = old_y;
                    } else {
                        // Safety unstuck: if a door/prop ever overlapped the player,
                        // pull smoothly onto the current room's walkable floor center.
                        let ri = usize::from(self.tower.current_room)
                            .min(usize::from(self.tower.room_count).saturating_sub(1));
                        let (rx, ry) = self.tower.rooms[ri].center_world();
                        self.player.x = rx;
                        self.player.y = ry;
                    }
                }
            }
        }
    }

    /// Rehearse in the next unvisited room. On a cleared floor replay an
    /// ordinary room without changing the original door or rewards.
    pub(crate) fn prepare_training_floor(&mut self) {
        let rooms = &self.tower.rooms[..usize::from(self.tower.room_count)];
        let open = |r: &&RoomDef| {
            r.active
                && matches!(
                    r.kind,
                    RoomKind::CombatPantry
                        | RoomKind::CombatCubicles
                        | RoomKind::CombatMeeting
                        | RoomKind::ServerRack
                        | RoomKind::EliteTrial
                )
        };
        if let Some(r) = rooms
            .iter()
            .filter(open)
            .find(|r| !r.entered && !r.cleared)
            .or_else(|| rooms.iter().find(open))
            .copied()
        {
            let ri = usize::from(r.id);
            let (x, y) = r.center_world();
            self.player.x = x;
            self.player.y = y;
            self.tower.active_combat_room = None;
            self.tower.rooms[ri].entered = false;
            self.tower.rooms[ri].cleared = false;
            self.tower.rooms[ri].combat_waves_left = r.combat_waves_left.max(1);
            self.update_tower(Fixed::ZERO);
        }
    }

    pub(crate) fn update_tower(&mut self, dt: Fixed) {
        if !self.tower.active {
            return;
        }

        let decision = self.advance_room_task(dt);
        // 1. Track which room the player is inside and trigger uncleared room encounters.
        if let Some(ri) = self.tower.room_at(self.player.x, self.player.y) {
            self.tower.current_room = ri as u8;
            self.tower.rooms[ri].discovered = true;
            if self.tower.active_combat_room.is_none()
                && !self.tower.rooms[ri].cleared
                && !self.tower.rooms[ri].entered
            {
                // Require stepping cleanly past the 80-unit doorway tile into the
                // walkable interior so DoorLaser can never snap shut on the player.
                let room = self.tower.rooms[ri];
                let (cx, cy) = room.center_world();
                let inset = TOWER_TILE + 16;
                let half_w = Fixed::from_int((i32::from(room.w) * TOWER_TILE / 2 - inset).max(20));
                let half_h = Fixed::from_int((i32::from(room.h) * TOWER_TILE / 2 - inset).max(20));
                if (self.player.x - cx).abs() <= half_w && (self.player.y - cy).abs() <= half_h {
                    self.tower.rooms[ri].entered = true;
                    self.feats.wave = Default::default();
                    self.begin_encounter();
                    self.tower.active_combat_room = Some(ri as u8);
                    self.tower.set_room_doors_locked(ri, true);
                    // Tower dual-mode per-room reset for wave-triggered meme relics.
                    self.wave_time = Fixed::ZERO;
                    self.undo_used = false;
                    self.meme_on_wave_start();
                    let first_uid = self.next_uid;
                    self.spawn_tower_room_wave(ri);
                    self.start_room_task(ri, first_uid);
                }
            }
        }

        // 2. Tick 10-second Vault Security Lockdown reward!
        if self.tower.vault_lockdown_timer > Fixed::ZERO {
            self.tower.vault_lockdown_timer =
                (self.tower.vault_lockdown_timer - dt).max(Fixed::ZERO);
            if self.tower.vault_lockdown_timer <= Fixed::ZERO {
                self.add_shield(Fixed::from_int(16));
                self.gain_materials(25);
            }
        }

        if decision {
            return;
        }
        // 3. Progress active combat room waves -> unlock doors & reward loot!
        if let Some(ri_u8) = self.tower.active_combat_room {
            let ri = usize::from(ri_u8);
            self.tower.combat_wave_timer += dt;
            // Anti-softlock invariant: keep every alive enemy inside the locked
            // room's walkable interior so no foe can ever hide behind walls/void.
            let room = self.tower.rooms[ri];
            let min_x = Fixed::from_int((i32::from(room.x0) + 1) * TOWER_TILE + 16);
            let max_x = Fixed::from_int((i32::from(room.x0 + room.w) - 1) * TOWER_TILE - 16);
            let min_y = Fixed::from_int((i32::from(room.y0) + 1) * TOWER_TILE + 16);
            let max_y = Fixed::from_int((i32::from(room.y0 + room.h) - 1) * TOWER_TILE - 16);
            for e in &mut self.enemies {
                if !e.alive {
                    continue;
                }
                let (ec, er) = TowerState::world_to_tile(e.x, e.y);
                let out_of_room = e.x < min_x || e.x > max_x || e.y < min_y || e.y > max_y;
                if out_of_room || !self.tower.tile(ec, er).walkable() {
                    e.x = e.x.clamp(min_x, max_x.max(min_x));
                    e.y = e.y.clamp(min_y, max_y.max(min_y));
                }
            }
            // Kinetic wave reinforcement on 2F+: trigger the next wave smoothly as
            // soon as <= 2 foes remain so late-floor rooms keep flowing without dead air!
            let hold_wave = matches!(
                self.room_task.beat,
                super::RoomBeat::Speech | super::RoomBeat::Trial
            );
            let reinforce_now = !hold_wave
                && self.tower.rooms[ri].combat_waves_left > 0
                && (self.enemies.is_empty() || (self.tower.floor >= 2 && self.enemies.len() <= 2));
            if reinforce_now {
                self.spawn_tower_room_wave(ri);
            } else if self.enemies.is_empty() {
                if self.tower.rooms[ri].combat_waves_left > 0 {
                    self.spawn_tower_room_wave(ri);
                } else {
                    self.claim_room_bonus(ri);
                    self.finish_encounter();
                    self.tower.rooms[ri].cleared = true;
                    self.tower.active_combat_room = None;
                    self.tower.set_room_doors_locked(ri, false);
                    self.gain_active_charge(1);
                    self.gain_materials(18 + i32::from(self.tower.floor) * 6);
                    self.settle_wave_economy(true);
                    self.tainted_wave_or_room_hook();
                    if self.tower.rooms[ri].kind == RoomKind::BossHall {
                        self.on_tower_boss_cleared();
                    } else {
                        if self.tower.rooms[ri].kind == RoomKind::EliteTrial {
                            // High-risk Elite Trial payoff: guaranteed FREE T3/T4 3D pedestal + bonus bounty!
                            let (rcx, rcy) = self.tower.rooms[ri].center_world();
                            let tier = (self.tower.floor + 1 + self.tower.lap).clamp(3, 4);
                            let offer = if self.rng.below(2) == 0 {
                                let mw = MiddlewareId::ALL
                                    [self.rng.below(MiddlewareId::COUNT as u32) as usize];
                                OfferKind::Middleware(mw, tier)
                            } else {
                                let it = self.meta_pick_item_pool(ItemPool::RuleBreaker);
                                OfferKind::Item(it, tier)
                            };
                            self.spawn_pedestal(
                                offer,
                                rcx,
                                rcy,
                                0,
                                self.tower.rooms[ri].id,
                                false,
                                false,
                            );
                            self.gain_materials(30);
                            self.emit(SimEvent::Explosion {
                                x: rcx,
                                y: rcy,
                                radius: Fixed::from_int(96),
                            });
                        }
                        self.tower.rooms_cleared_count =
                            self.tower.rooms_cleared_count.saturating_add(1);
                        // Tech Debt 70%–99%+ (Red-Hot):
                        // 1) Tear open a Black-Market Middleware Glitch Rift once per floor;
                        // 2) Every 2 cleared rooms, ambush with a high-speed Code Auditor hunter!
                        if self.debt.pct >= 70 {
                            let (rcx, rcy) = self.tower.rooms[ri].center_world();
                            if !self.tower.black_market_rift_spawned {
                                let rift_y = Fixed::from_int(
                                    (i32::from(self.tower.rooms[ri].y0) + 1) * TOWER_TILE + 44,
                                );
                                self.tower.black_market_rift_spawned = true;
                                self.tower.black_market_rift_ready = true;
                                self.tower.black_market_rift_x = rcx;
                                self.tower.black_market_rift_y = rift_y;
                                self.spawn_prop(
                                    PropKind::GlitchRift,
                                    rcx,
                                    rift_y,
                                    self.tower.rooms[ri].id,
                                );
                            }
                            if self.tower.rooms_cleared_count.is_multiple_of(2) {
                                let hx =
                                    (rcx + Fixed::from_int(120)).clamp(min_x, max_x.max(min_x));
                                let hy = rcy.clamp(min_y, max_y.max(min_y));
                                self.spawn_enemy(EnemyId::Wraith, hx, hy, true);
                                self.emit(SimEvent::Explosion {
                                    x: hx,
                                    y: hy,
                                    radius: Fixed::from_int(72),
                                });
                            }
                        }
                    }
                    if self.pending_levelups > 0 && self.phase == Phase::Arena {
                        self.phase = Phase::LevelUp;
                        self.gen_choices();
                    }
                }
            }
        }
    }

    /// Clocks never chase. Give them open floor with room to dodge, clear of
    /// solid furniture, doors, the hero and clocks from a previous wave.
    fn tower_clock_spot(
        &self,
        room: RoomDef,
        kind: EnemyId,
        seed: (Fixed, Fixed),
    ) -> Option<(Fixed, Fixed)> {
        if self.enemies.iter().any(|e| e.alive && e.kind == kind) {
            return None;
        }
        let f = Fixed::from_int;
        let mut best = None;
        let mut score = Fixed::MAX;
        for r in room.y0 + 1..room.y0 + room.h - 1 {
            for c in room.x0 + 1..room.x0 + room.w - 1 {
                if self.tower.tile(c.into(), r.into()) != TileKind::Floor {
                    continue;
                }
                let x = f(i32::from(c) * TOWER_TILE + TOWER_TILE / 2);
                let y = f(i32::from(r) * TOWER_TILE + TOWER_TILE / 2);
                let d = super::dist(seed.0, seed.1, x, y);
                if d >= score
                    || super::dist(self.player.x, self.player.y, x, y) < f(160)
                    || self
                        .world_props
                        .props
                        .iter()
                        .any(|p| p.blocks_actor() && super::dist(x, y, p.x, p.y) < p.radius + f(24))
                    || self.enemies.iter().any(|e| {
                        let clearance = if e.kind.is_clock() {
                            f(160)
                        } else {
                            e.radius + f(18)
                        };
                        e.alive && super::dist(x, y, e.x, e.y) < clearance
                    })
                {
                    continue;
                }
                score = d;
                best = Some((x, y));
            }
        }
        best
    }

    pub(super) fn spawn_tower_room_wave(&mut self, ri: usize) {
        let room = self.tower.rooms[ri];
        if self.tower.rooms[ri].combat_waves_left > 0 {
            self.tower.rooms[ri].combat_waves_left -= 1;
        }
        let (cx, cy) = room.center_world();
        if room.kind == RoomKind::BossHall {
            if self.tower.floor == 5 {
                self.spawn_nasdaq_behemoth(cx, cy);
                return;
            }
            if self.tower.floor == 6 {
                self.spawn_undefined_404(cx, cy);
                return;
            }
            if self.tower.floor == 7 {
                self.spawn_legacy_monolith(cx, cy);
                return;
            }
            let boss = match self.tower.floor {
                1 => {
                    if self.rng.below(2) == 0 {
                        EnemyId::TheDeadline
                    } else {
                        EnemyId::Butcher
                    }
                }
                2 => {
                    if self.rng.below(2) == 0 {
                        EnemyId::ScopeCreep
                    } else {
                        EnemyId::Brood
                    }
                }
                3 => match self.rng.below(3) {
                    0 => EnemyId::TheBurnout,
                    1 => EnemyId::MergeHell,
                    _ => EnemyId::Golem,
                },
                _ => EnemyId::Tyrant,
            };
            self.spawn_enemy(boss, cx, cy, false);
            return;
        }
        // 4F Outpost: CombatMeeting hosts a crisp ProdOutage blackout encounter right before Tyrant!
        if self.tower.floor == 4 && room.kind == RoomKind::CombatMeeting {
            self.tower.rooms[ri].combat_waves_left = 0;
            let uid = self.spawn_enemy(EnemyId::ProdOutage, cx, cy, false);
            if let Some(e) = self.enemies.iter_mut().find(|e| e.uid == uid) {
                e.hp = (e.hp * Fixed::from_ratio(35, 100)).max(Fixed::from_int(420));
                e.max_hp = e.hp;
            }
            return;
        }
        // Curated floor-themed tactical rosters + controlled late-floor density!
        // 1F (Lap 0) stays welcoming at 7 foes; 2F..B2 & Victory Laps escalate
        // cleanly into richer squads without turning rooms into unreadable spam.
        let base_count = if self.tower.floor == 1 && self.tower.lap == 0 {
            7
        } else {
            (6 + usize::from(self.tower.floor) * 3 + usize::from(self.tower.lap) * 4).min(28)
        };
        let count = if room.kind == RoomKind::EliteTrial {
            (base_count + 3).min(30)
        } else {
            base_count
        };
        let pool: &[EnemyId] = match self.tower.floor {
            1 => &[
                EnemyId::Chaser,
                EnemyId::Runner,
                EnemyId::Shooter,
                EnemyId::Hakimi,
                EnemyId::Malou,
            ],
            2 => &[
                EnemyId::Chaser,
                EnemyId::Runner,
                EnemyId::Shooter,
                EnemyId::Charger,
                EnemyId::Splitter,
                EnemyId::Exploder,
                EnemyId::Tank,
                EnemyId::Hakimi,
            ],
            3 => &[
                EnemyId::HeavyChaser,
                EnemyId::Runner,
                EnemyId::Shooter,
                EnemyId::Charger,
                EnemyId::Splitter,
                EnemyId::Wraith,
                EnemyId::Healer,
                EnemyId::Burrower,
                EnemyId::Turret,
            ],
            _ => &[
                EnemyId::BigSwarm,
                EnemyId::HeavyChaser,
                EnemyId::Charger,
                EnemyId::Splitter,
                EnemyId::Wraith,
                EnemyId::Tank,
                EnemyId::Exploder,
                EnemyId::Healer,
                EnemyId::Shooter,
                EnemyId::Burrower,
            ],
        };
        let base_elites = match self.tower.floor {
            0 | 1 => 0usize,
            2 => 1,
            _ => 2,
        };
        let elites = if room.kind == RoomKind::EliteTrial {
            (base_elites + 2).min(count)
        } else {
            base_elites
        };
        let (sx_span, sy_span) = if self.tower.floor <= 1 {
            (180, 120)
        } else {
            (200, 130)
        };
        // Replace ordinary members in-place, preserving the room's total
        // population, elite rolls, event speaker and RNG stream.
        let clocks = match self.tower.floor {
            0 | 1 => 0,
            2 | 3 => 1,
            _ => 2,
        };
        for k in 0..count {
            let ox = self
                .rng
                .range(Fixed::from_int(-sx_span), Fixed::from_int(sx_span));
            let oy = self
                .rng
                .range(Fixed::from_int(-sy_span), Fixed::from_int(sy_span));
            let sx = (cx + ox).clamp(Fixed::from_int(80), TOWER_W - Fixed::from_int(80));
            let sy = (cy + oy).clamp(Fixed::from_int(80), TOWER_H - Fixed::from_int(80));
            let kind = pool[(self.rng.below(pool.len() as u32) as usize + k) % pool.len()];
            if k >= count - clocks {
                let skew = self.tower.floor >= 3
                    && (usize::from(room.combat_waves_left) + count - k).is_multiple_of(2);
                let clock = if skew {
                    EnemyId::SkewClock
                } else {
                    EnemyId::CrossClock
                };
                if let Some((x, y)) = self.tower_clock_spot(room, clock, (sx, sy)) {
                    self.spawn_enemy(clock, x, y, false);
                    continue;
                }
            }
            self.spawn_enemy(kind, sx, sy, k < elites);
        }
        // Tech Debt >= 30%: +1 high-bounty Legacy Bug Mutant elite on first wave of each combat room!
        if self.debt.pct >= 30 && self.tower.rooms[ri].combat_waves_left == 1 {
            let bug_kind = if self.rng.below(2) == 0 {
                EnemyId::Splitter
            } else {
                EnemyId::Wraith
            };
            self.spawn_enemy(bug_kind, cx, cy, true);
        }
    }

    fn on_tower_boss_cleared(&mut self) {
        self.tower.boss_defeated_this_floor = true;
        self.tower.elevator_ready = true;
        let (ex, ey) = (self.tower.elevator_x, self.tower.elevator_y);
        self.spawn_prop(PropKind::ElevatorPortal, ex, ey, 6);
        // On 4F Boss clear: open Hidden Endgame Glitch Rift to 5F Nasdaq / 404 Void / B2 Prod DB!
        if self.tower.floor == 4 {
            if self.debt_history_complete() && self.peak_debt() < 30 {
                self.feats.scores.mark(super::RunStat::CleanTower);
            }
            let can_nasdaq = self.debt.collectors_defeated >= 1
                || self.config.danger >= 3
                || self.player.materials >= 150;
            let can_void = self.oom_fusions_count >= 2 || self.tower.secret_breached;
            let installed_mw = self.middlewares.iter().filter(|m| m.is_some()).count();
            let can_b2 = self.debt.pct < 30 || installed_mw >= 3;
            self.tower.can_enter_nasdaq_5f = can_nasdaq;
            self.tower.can_enter_void_404 = can_void;
            self.tower.can_enter_prod_b2 = can_b2;
            if can_nasdaq || can_void || can_b2 {
                self.tower.glitch_rift_ready = true;
                self.tower.glitch_rift_x = ex + Fixed::from_int(140);
                self.tower.glitch_rift_y = ey;
                self.spawn_prop(
                    PropKind::GlitchRift,
                    self.tower.glitch_rift_x,
                    self.tower.glitch_rift_y,
                    6,
                );
            }
        }
        // Clean Architecture flawless floor reward (`real_hp_lost_wave == 0`):
        // - Tech Debt < 30%: Angel Pantry 3-pick free T4 pedestals + 20 Blue Shield.
        // - Tech Debt >= 30%: Free -25% Tech Debt refactor + 12 Blue Shield + 1 free T3 Middleware pedestal!
        if self.player.real_hp_lost_wave == Fixed::ZERO && !self.debt.clean_reward_claimed {
            self.debt.clean_reward_claimed = true;
            let py = ey - Fixed::from_int(110);
            if self.debt.pct < 30 {
                self.add_shield(Fixed::from_int(20));
                for k in 0..3 {
                    let px = ex + Fixed::from_int((k - 1) * 90);
                    let offer = if k == 1 {
                        let mw =
                            MiddlewareId::ALL[self.rng.below(MiddlewareId::COUNT as u32) as usize];
                        OfferKind::Middleware(mw, 4)
                    } else {
                        let it = self.meta_pick_item_pool(ItemPool::RuleBreaker);
                        OfferKind::Item(it, 4)
                    };
                    self.spawn_pedestal(offer, px, py, 0, 6, false, true);
                }
                self.emit(SimEvent::CleanArchitectureReward {
                    x: ex,
                    y: py,
                    reward_item: None,
                    debt_refactored: 0,
                });
            } else {
                let cut = self.reduce_tech_debt(25);
                self.add_shield(Fixed::from_int(12));
                let mw = MiddlewareId::ALL[self.rng.below(MiddlewareId::COUNT as u32) as usize];
                self.spawn_pedestal(OfferKind::Middleware(mw, 3), ex, py, 0, 6, false, true);
                self.emit(SimEvent::CleanArchitectureReward {
                    x: ex,
                    y: py,
                    reward_item: None,
                    debt_refactored: cut.max(1),
                });
            }
        }
    }

    /// Take the Elevator after clearing a floor boss (`victory_lap = true` restarts
    /// at 1F Lap+1 keeping all gear; otherwise ascends 1F->2F->3F->4F->Victory!).
    pub fn take_tower_elevator(&mut self, victory_lap: bool) -> bool {
        if !self.tower.active || !self.tower.elevator_ready {
            return false;
        }
        // Full 100% floor settlement for Harvest / Interest / Overtime / CyberRecon!
        self.settle_wave_economy(false);
        if victory_lap {
            let next_lap = self.tower.lap.saturating_add(1);
            self.enter_tower_floor(1, next_lap);
            return true;
        }
        if self.tower.floor >= 4 {
            self.phase = Phase::Victory;
            self.emit(SimEvent::WaveCleared {
                wave: super::WAVE_COUNT,
            });
            return true;
        }
        let next_floor = self.tower.floor + 1;
        let lap = self.tower.lap;
        self.enter_tower_floor(next_floor, lap);
        true
    }
}
