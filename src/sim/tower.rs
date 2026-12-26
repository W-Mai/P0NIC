//! Tight-Knit Open Office Floor (`64 x 44` fixed zero-alloc tile grid),
//! deterministic floor generator (1F..4F + hidden 5F/B2/404 + Victory Lap),
//! natural bomb-free wall breaching, 3-path Vault Door opening (Pay / Credit /
//! Blast -> 10s Security Lockdown), and seamless room combat lockouts.

use mirui::types::Fixed;

use super::props::{PropKind, SurfaceKind};
use super::rng::Rng;
use super::shop::OfferKind;
use super::{Phase, Sim, SimEvent};
use crate::data::{ActiveArtifactId, EnemyId, ItemId, ItemPool, MiddlewareId, WeaponId};

pub const TOWER_TILE: i32 = 80;
pub const TOWER_COLS: usize = 64;
pub const TOWER_ROWS: usize = 44;
pub const TOWER_CELLS: usize = TOWER_COLS * TOWER_ROWS;
pub const TOWER_W: Fixed = Fixed::from_int(TOWER_COLS as i32 * TOWER_TILE);
pub const TOWER_H: Fixed = Fixed::from_int(TOWER_ROWS as i32 * TOWER_TILE);
pub const MAX_ROOMS: usize = 14;
pub(crate) const GATE_HP: u8 = 120;
pub const TOWER_LAYOUT_COUNT: usize = 6;

/// Number of curated boss rounds in Boss Rush ("终极述职答辩").
pub const BOSS_RUSH_WAVES: u32 = 6;

/// Deterministic Daily Tower flavor mutator derived from the daily seed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DailyMutator {
    HighLeverage,
    MiddlewareSurge,
    SprintCadence,
}

/// Subtle read-only readiness signals for hidden Tower floors (`5F / 404 / B2`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HiddenFloorHint {
    pub floor_5f_ready: bool,
    pub floor_404_primed: bool,
    pub floor_b2_primed: bool,
}

impl Sim {
    /// Active deterministic Daily Tower mutator derived from the daily seed (zero RNG draw).
    pub fn daily_mutator(&self) -> Option<DailyMutator> {
        if !self.daily_run {
            return None;
        }
        let mix = self
            .config
            .seed
            .wrapping_mul(0x9E37_79B9_7F4A_7C15)
            .rotate_left(17)
            ^ self
                .daily_started_on
                .map_or(0, |d| u64::from(d).wrapping_mul(0xBF58_476D_1CE4_E5B9));
        Some(match (mix >> 32) % 3 {
            0 => DailyMutator::HighLeverage,
            1 => DailyMutator::MiddlewareSurge,
            _ => DailyMutator::SprintCadence,
        })
    }

    /// Read-only readiness signals for hidden Tower floors (`5F / 404 / B2`).
    pub fn hidden_floor_hint(&self) -> HiddenFloorHint {
        if !self.tower.active {
            return HiddenFloorHint::default();
        }
        let installed_mw = self.middlewares.iter().filter(|m| m.is_some()).count();
        HiddenFloorHint {
            floor_5f_ready: self.tower.can_enter_nasdaq_5f
                || self.debt.collectors_defeated >= 1
                || self.config.danger >= 3
                || self.player.materials >= 150,
            floor_404_primed: self.tower.can_enter_void_404
                || self.oom_fusions_count >= 1
                || self.tower.secret_breached,
            floor_b2_primed: self.tower.can_enter_prod_b2
                || installed_mw >= 2
                || (self.tower.floor >= 3 && self.debt.pct < 30),
        }
    }
}

/// Game mode selector: classic 20-wave arena, Tower of Crunch dungeon, or 6-round Boss Rush.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum RunMode {
    #[default]
    Classic,
    Tower,
    BossRush,
}

/// Stable one-byte checkpoint tags. Interior holes are distinct from outer void.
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
    Gap = 8,
    Pillar = 9,
    Bulkhead = 10,
    ArmoredGlass = 11,
    Plinth = 12,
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
            8 => Self::Gap,
            9 => Self::Pillar,
            10 => Self::Bulkhead,
            11 => Self::ArmoredGlass,
            12 => Self::Plinth,
            _ => Self::Void,
        }
    }

    pub const fn walkable(self) -> bool {
        self.admits(super::Mobility::Ground)
    }

    pub const fn blocks_shot(self) -> bool {
        matches!(
            self,
            Self::WallSolid
                | Self::WallGlass
                | Self::WallCracked
                | Self::DoorLaser
                | Self::DoorVault
                | Self::Pillar
                | Self::Bulkhead
                | Self::ArmoredGlass
        )
    }

    pub const fn is_structure(self) -> bool {
        matches!(
            self,
            Self::Gap | Self::Pillar | Self::Bulkhead | Self::ArmoredGlass | Self::Plinth
        )
    }

    pub const fn admits(self, mode: super::Mobility) -> bool {
        match self {
            Self::Floor | Self::DoorOpen => true,
            Self::Plinth => !matches!(mode, super::Mobility::Ground),
            Self::Gap => matches!(mode, super::Mobility::Flight),
            _ => false,
        }
    }

    /// Opaque height shared by actor culling, silhouettes and terrain drawing.
    pub const fn opaque_height(self) -> i32 {
        match self {
            Self::Pillar => 152,
            Self::Bulkhead => 80,
            Self::WallSolid | Self::WallCracked => 44,
            _ => 0,
        }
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
    /// Fixed tile map stored as compact `u8` (`TileKind`).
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
    pub survey: super::Survey,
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
            survey: Default::default(),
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
            TileKind::DoorVault => GATE_HP,
            _ => 0,
        };
    }

    /// World position -> `(col, row)` tile coordinates.
    pub fn world_to_tile(x: Fixed, y: Fixed) -> (usize, usize) {
        let c = (x.to_int() / TOWER_TILE).clamp(0, TOWER_COLS as i32 - 1) as usize;
        let r = (y.to_int() / TOWER_TILE).clamp(0, TOWER_ROWS as i32 - 1) as usize;
        (c, r)
    }

    /// Deterministically generate a tight-knit 7-zone office floor (`64x44`)
    /// from 6 curated architectural layouts × horizontal mirror (`12` distinct
    /// silhouettes). The vault is attached to an exposed face of a combat
    /// room after all the wings have been placed.
    pub fn generate(floor: u8, lap: u8, seed: u64) -> Self {
        let mut base_rng = Rng::new(seed ^ (u64::from(lap) << 48) ^ 0x544F_5745_5231);
        let base_layout = base_rng.below(TOWER_LAYOUT_COUNT as u32) as usize;
        // Rotate blueprint per floor so consecutive floors inside one run never repeat.
        let layout_id =
            ((base_layout + usize::from(floor.saturating_sub(1))) % TOWER_LAYOUT_COUNT) as u8;
        let mut mirror_rng =
            Rng::new(seed ^ (u64::from(floor) << 32) ^ (u64::from(lap) << 48) ^ 0x4D49_5252);
        let mirror_x = mirror_rng.below(2) == 1;
        Self::build_floor(floor, lap, layout_id, mirror_x, seed)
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
        Self::build_floor(floor, lap, layout_id, mirror_x, u64::from(layout_id))
    }

    fn build_floor(floor: u8, lap: u8, layout_id: u8, mirror_x: bool, seed: u64) -> Self {
        struct FloorBlueprint {
            /// Reserve id 1 for the roaming vault. The other ids are stable:
            /// 0: Atrium, 2: CombatPantry, 3: CombatMeeting,
            /// 4: Secret, 5: CombatCubicles, 6: BossHall.
            rooms: [(RoomKind, u8, u8, u8, u8, u8); 6],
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
            let x0 = if mirror_x && kind != RoomKind::Vault {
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
                discovered: kind == RoomKind::Atrium,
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
            carve_room(&mut t, i + usize::from(i > 0), spec);
        }
        for (k, &spec) in bp.extra_rooms.iter().enumerate().take(extra_count) {
            carve_room(&mut t, 7 + k, spec);
        }
        t.room_count = total_rooms as u8;

        // The site is already in mirrored map coordinates. Only the gate
        // can be breached, not the display windows on either side of it.
        let (host, x, y) = t.vault_site(seed);
        carve_room(&mut t, 1, (RoomKind::Vault, x, y, 10, 6, 0));
        t.carve_shared_edge(host, 1, TileKind::ArmoredGlass, usize::MAX);
        t.carve_shared_edge(host, 1, TileKind::DoorVault, 2);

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

        // 5. Each room owns its partitions, firing lanes and machinery.
        for ri in 0..total_rooms {
            t.furnish_structure(t.rooms[ri]);
        }
        // Elevator spawns at BossHall center.
        let (ex, ey) = t.rooms[6].center_world();
        t.elevator_x = ex;
        t.elevator_y = ey;
        t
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
        self.shop_refactors_used = 0;
        self.shop_fresh_debt = 0;
        self.shop_overdraft_rerolls = 0;
        self.pending_code_auditor = false;
        self.prepare_floor_work_order(floor, lap);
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
        // Align each Tower floor with its real player power curve instead of
        // jumping 1F starter kits straight onto Classic Wave 4 multipliers:
        // 1F -> wave 1 (1.00x), 2F -> wave 5, 3F -> wave 9, 4F -> wave 13, 5F -> wave 17.
        self.wave = match floor {
            0 | 1 => 1,
            f => (u32::from(f - 1) * 4 + 1).min(super::WAVE_COUNT),
        };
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
        // One-contract graduation: a graduated Intern proudly departs on the next
        // floor; an active non-graduated Intern rides the elevator alongside the hero.
        if self.intern.active {
            if self.intern.graduated {
                self.intern = super::InternAlly::default();
            } else {
                let (ix, iy) = self.safe_floor_near(
                    sx - Fixed::from_int(36),
                    sy,
                    Fixed::from_int(14),
                    super::Mobility::Ground,
                    false,
                );
                self.intern.x = ix;
                self.intern.y = iy;
                self.intern.vx = Fixed::ZERO;
                self.intern.vy = Fixed::ZERO;
                self.intern.hurt_cd = Fixed::ONE;
            }
        }
        self.tainted_wave_or_room_hook();
        self.populate_tower_floor_props();
        self.emit(SimEvent::FloorEntered { floor, lap });
    }

    pub(super) fn populate_tower_floor_props(&mut self) {
        let floor = self.tower.floor;
        let room_count = usize::from(self.tower.room_count);
        for ri in 0..room_count {
            let room = self.tower.rooms[ri];
            let (cx, cy) = room.center_world();
            match room.kind {
                RoomKind::Atrium => {
                    // Atrium shopkeeper's workbench.
                    // + 2 affordable/debt-eligible 3D shop pedestals flanking left & right.
                    self.spawn_prop(PropKind::Shopkeeper, cx, cy + Fixed::from_int(75), room.id);
                    let mut w = self.meta_pick_weapon();
                    let mut it = self.meta_pick_item_pool(ItemPool::RuleBreaker);
                    // One paid traversal option before the cable trenches,
                    // the other at the broken bridges. Keep both normal rolls
                    // so that this substitution never shifts later loot.
                    if matches!(floor, 2 | 6)
                        && !self.flight_equipped()
                        && self.mobility() != super::Mobility::Flight
                        && w != WeaponId::LevitationStone
                        && it != ItemId::SkyCity
                    {
                        if self.config.seed.is_multiple_of(2) == (floor == 2) {
                            w = WeaponId::LevitationStone;
                        } else {
                            it = ItemId::SkyCity;
                        }
                    }
                    // A rotating paid scouting tool on odd floors. Keep both
                    // normal draws so the other rooms see the same loot RNG.
                    if matches!(floor, 1 | 3 | 5) {
                        let tools = [
                            ItemId::VaultScanner,
                            ItemId::ThermalScope,
                            ItemId::FloorPlan,
                        ];
                        // Reduce before narrowing so 32-bit WebAssembly and
                        // native runs offer the same item for a 64-bit seed.
                        let first = ((self.config.seed % tools.len() as u64) as usize
                            + usize::from(floor / 2)
                            + usize::from(self.tower.lap))
                            % tools.len();
                        if let Some(tool) = tools
                            .iter()
                            .cycle()
                            .skip(first)
                            .take(tools.len())
                            .find(|&&tool| !self.items.iter().any(|i| i.def == tool))
                        {
                            it = *tool;
                        }
                    }
                    let tier = (floor.clamp(1, 3) + self.tower.lap).clamp(1, 4);
                    let wp = self.inflate_price(w.def().price[(tier - 1) as usize]);
                    let ip = self.inflate_price(it.def().price[(tier - 1) as usize]);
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
                    // Roll once per floor. Keep both offers private until the player enters.
                    for (dx, offer) in [-70, 70].into_iter().zip(self.vault_pair()) {
                        self.spawn_pedestal(
                            offer,
                            cx + Fixed::from_int(dx),
                            cy,
                            0,
                            room.id,
                            true,
                            false,
                        );
                    }
                    self.spawn_prop(
                        PropKind::VendingShredder,
                        cx,
                        cy - Fixed::from_int(90),
                        room.id,
                    );
                }
                RoomKind::Secret => {
                    // Hidden room behind WallCracked: free Active Artifact (excluding equipped)
                    // + blue shield server! On 3F/4F, also spawns the Dark Closet for Tainted form.
                    let equipped = self.active.artifact;
                    let mut choices = ActiveArtifactId::ALL
                        .into_iter()
                        .filter(|&id| Some(id) != equipped);
                    let pick = self.rng.below(choices.clone().count() as u32);
                    let art = choices
                        .nth(pick as usize)
                        .unwrap_or(ActiveArtifactId::ALL[0]);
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
                    // Center espresso spill drives the room's Pantry short-circuit encounter;
                    // the mosaic bar, twin coffee brewers, water cooler & lounge booths are
                    // furnished cohesively by `interiors::dress_rooms`.
                    self.spawn_surface(SurfaceKind::Coffee, cx, cy, Fixed::from_int(78));
                }
                RoomKind::CombatMeeting => {
                    // Walnut conference suites, inward-facing chairs, whiteboards & hazard
                    // corners are furnished cohesively by `interiors::dress_rooms`.
                }
                RoomKind::CombatCubicles => {
                    // Multi-desk workstation pods, partitions, chairs & endcap elemental
                    // props are furnished cohesively by `interiors::dress_rooms`.
                    if ri >= 7 {
                        let spread = if room.w >= 11 { 120 } else { 85 };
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
                    // Retain breakable cover opposite the structural pier.
                    let sign = if ri == 8 { -1 } else { 1 };
                    self.spawn_prop(
                        PropKind::StonePillar,
                        cx + Fixed::from_int(120 * sign),
                        cy + Fixed::from_int(70 * sign),
                        room.id,
                    );
                    self.spawn_prop(
                        PropKind::ExplosiveBattery,
                        cx - Fixed::from_int(74 * sign),
                        cy + Fixed::from_int(64),
                        room.id,
                    );
                    self.spawn_prop(
                        PropKind::OilDrum,
                        cx - Fixed::from_int(95 * sign),
                        cy - Fixed::from_int(60),
                        room.id,
                    );
                }
                RoomKind::ServerRack => {
                    // Keep the central powered core switch on `x == cx` for the room's
                    // overload-lane encounter; opposing flanking hot/cold server rack aisles
                    // are furnished cohesively by `interiors::dress_rooms`.
                    self.spawn_prop(
                        PropKind::LootServerBlue,
                        cx,
                        cy - Fixed::from_int(65),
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
                        (self.inflate_price(item.def().price[(tier - 1) as usize]) / 2).max(14)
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
        self.dress_rooms();
        if floor == 1 && self.tower.lap == 0 {
            self.place_first_floor_discovery_clusters();
        }
        if floor == 1 {
            self.place_first_floor_facility();
        } else if floor >= 2 {
            self.place_tower_facilities();
        }
    }

    /// Place 1 early-friendly facility (`InternDesk` or `PerformanceRoulette`, never
    /// `RefactorTerminal`) on 1F strictly AFTER `dress_rooms()` and 1F discovery clusters,
    /// using a private deterministic RNG and full clearance (`>= p.radius + 58`).
    fn place_first_floor_facility(&mut self) {
        const FACILITY_1F_SALT: u64 = 0x4641_4331_465F_5341;
        let mut frng =
            Rng::new(self.config.seed ^ FACILITY_1F_SALT ^ (u64::from(self.tower.lap) << 16));
        let kind = if frng.below(2) == 0 {
            PropKind::InternDesk
        } else {
            PropKind::PerformanceRoulette
        };
        let room_order = if frng.below(2) == 0 {
            [
                RoomKind::CombatCubicles,
                RoomKind::CombatMeeting,
                RoomKind::Atrium,
            ]
        } else {
            [
                RoomKind::CombatMeeting,
                RoomKind::CombatCubicles,
                RoomKind::Atrium,
            ]
        };
        let room_count = usize::from(self.tower.room_count);
        for gap in [68i32, 58] {
            for rk in room_order {
                for ri in 0..room_count {
                    let room = self.tower.rooms[ri];
                    if room.active
                        && room.kind == rk
                        && self.try_place_facility_gap(kind, ri, &mut frng, gap)
                    {
                        return;
                    }
                }
            }
        }
    }

    /// Place up to 3 indestructible interactive Tower facilities (`PerformanceRoulette`,
    /// `RefactorTerminal`, `InternDesk`) on `2F+` strictly AFTER `dress_rooms()`, using a
    /// private deterministic RNG and full player-footprint clearance (`>= p.radius + 58`).
    fn place_tower_facilities(&mut self) {
        let floor = self.tower.floor;
        let mut frng = Rng::new(
            self.config.seed
                ^ 0x4641_4349_4C49_5459
                ^ (u64::from(floor) << 8)
                ^ u64::from(self.tower.lap),
        );
        let room_count = usize::from(self.tower.room_count);
        let find_rooms = |sim: &Self, kind: RoomKind| -> [Option<usize>; MAX_ROOMS] {
            let mut out = [None; MAX_ROOMS];
            let mut n = 0;
            for (ri, room) in sim.tower.rooms.iter().enumerate().take(room_count) {
                if room.active && room.kind == kind {
                    out[n] = Some(ri);
                    n += 1;
                }
            }
            out
        };

        // 1. PerformanceRoulette (`2F+`): CombatMeeting or CombatCubicles (max 1/floor).
        let roulette_order = if frng.below(2) == 0 {
            [RoomKind::CombatMeeting, RoomKind::CombatCubicles]
        } else {
            [RoomKind::CombatCubicles, RoomKind::CombatMeeting]
        };
        'roulette: for rk in roulette_order {
            for ri in find_rooms(self, rk).into_iter().flatten() {
                if self.try_place_facility(PropKind::PerformanceRoulette, ri, &mut frng) {
                    break 'roulette;
                }
            }
        }

        // 2. RefactorTerminal (`2F`: ServerRack; `3F+`: BreakLounge -> ServerRack -> Atrium corner).
        let refactor_order: &[RoomKind] = if floor == 2 {
            &[RoomKind::ServerRack, RoomKind::Atrium]
        } else {
            &[
                RoomKind::BreakLounge,
                RoomKind::ServerRack,
                RoomKind::Atrium,
            ]
        };
        'refactor: for &rk in refactor_order {
            for ri in find_rooms(self, rk).into_iter().flatten() {
                if self.try_place_facility(PropKind::RefactorTerminal, ri, &mut frng) {
                    break 'refactor;
                }
            }
        }

        // 3. InternDesk (`2F`: 100%, `3F+`: 45%): CombatCubicles or BreakLounge.
        let want_intern = floor == 2 || frng.below(100) < 45;
        if want_intern {
            let intern_order: &[RoomKind] = if floor == 2 || frng.below(2) == 0 {
                &[RoomKind::CombatCubicles, RoomKind::BreakLounge]
            } else {
                &[RoomKind::BreakLounge, RoomKind::CombatCubicles]
            };
            'intern: for &rk in intern_order {
                for ri in find_rooms(self, rk).into_iter().flatten() {
                    if self.try_place_facility(PropKind::InternDesk, ri, &mut frng) {
                        break 'intern;
                    }
                }
            }
        }
    }

    fn try_place_facility(&mut self, kind: PropKind, room_idx: usize, frng: &mut Rng) -> bool {
        self.try_place_facility_gap(kind, room_idx, frng, 68)
    }

    fn try_place_facility_gap(
        &mut self,
        kind: PropKind,
        room_idx: usize,
        frng: &mut Rng,
        prop_gap: i32,
    ) -> bool {
        use super::{MAX_PROPS, Mobility, dist};
        let free = self.world_props.props.iter().filter(|p| !p.active).count();
        if free <= MAX_PROPS / 8 {
            return false;
        }
        let room = self.tower.rooms[room_idx];
        let (rcx, rcy) = room.center_world();
        let f = Fixed::from_int;
        let r = f(22);

        // Collect interior tile candidates and iterate from a deterministic rotated offset
        // so facilities sit naturally in varied open corners/bays with guaranteed reachability.
        let mut cands = [(0u8, 0u8); 128];
        let mut cand_n = 0usize;
        for tr in (room.y0 + 1)..(room.y0 + room.h).saturating_sub(1) {
            for tc in (room.x0 + 1)..(room.x0 + room.w).saturating_sub(1) {
                if cand_n < cands.len() {
                    cands[cand_n] = (tc, tr);
                    cand_n += 1;
                }
            }
        }
        if cand_n == 0 {
            return false;
        }
        let start = frng.below(cand_n as u32) as usize;
        for step in 0..cand_n {
            let (tc, tr) = cands[(start + step) % cand_n];
            if self.tower.tile(usize::from(tc), usize::from(tr)) != TileKind::Floor {
                continue;
            }
            let x = f(i32::from(tc) * TOWER_TILE + TOWER_TILE / 2);
            let y = f(i32::from(tr) * TOWER_TILE + TOWER_TILE / 2);
            if !self.tower.fits(x, y, r, Mobility::Ground) {
                continue;
            }
            // Keep clear of interior architectural obstacles (`Gap`, `Pillar`, `Bulkhead`,
            // `WallGlass`) so the facility never pinches a walkable corridor.
            let mut near_interior_obstacle = false;
            for dr in -1..=1i32 {
                for dc in -1..=1i32 {
                    if dr == 0 && dc == 0 {
                        continue;
                    }
                    let nc = (i32::from(tc) + dc) as usize;
                    let nr = (i32::from(tr) + dr) as usize;
                    let in_interior = nc > usize::from(room.x0)
                        && nc + 1 < usize::from(room.x0 + room.w)
                        && nr > usize::from(room.y0)
                        && nr + 1 < usize::from(room.y0 + room.h);
                    if in_interior && self.tower.tile(nc, nr) != TileKind::Floor {
                        near_interior_obstacle = true;
                    }
                }
            }
            if near_interior_obstacle {
                continue;
            }
            if dist(x, y, rcx, rcy) < f(90) {
                continue;
            }
            if room.kind == RoomKind::CombatPantry && dist(x, y, rcx, rcy + f(96)) < f(96) {
                continue;
            }
            // Keep >= p.radius + 68u from every prop (ensures wide open walkway on
            // the 16px player-footprint flood grid) and >= 155u from the Atrium Shopkeeper.
            let prop_blocked = self.world_props.props.iter().any(|p| {
                if !p.active {
                    return false;
                }
                let min_gap = if p.kind == PropKind::Shopkeeper {
                    f(155)
                } else {
                    p.radius + f(prop_gap)
                };
                dist(x, y, p.x, p.y) < min_gap
            });
            if prop_blocked {
                continue;
            }
            if self
                .world_props
                .pedestals
                .iter()
                .any(|ped| ped.active && dist(x, y, ped.x, ped.y) < f(68))
            {
                continue;
            }
            // Keep >= 128u from every doorway / vault gate / cracked wall around the room perimeter.
            let mut near_door = false;
            let ry0 = usize::from(room.y0);
            let ry1 = usize::from(room.y0 + room.h - 1);
            let rx0 = usize::from(room.x0);
            let rx1 = usize::from(room.x0 + room.w - 1);
            'door_scan: for pr in ry0..=ry1 {
                for pc in rx0..=rx1 {
                    let on_edge = pr == ry0 || pr == ry1 || pc == rx0 || pc == rx1;
                    if !on_edge {
                        continue;
                    }
                    let tk = self.tower.tile(pc, pr);
                    if matches!(
                        tk,
                        TileKind::DoorOpen
                            | TileKind::DoorVault
                            | TileKind::DoorLaser
                            | TileKind::WallCracked
                    ) {
                        let dx = f(pc as i32 * TOWER_TILE + TOWER_TILE / 2);
                        let dy = f(pr as i32 * TOWER_TILE + TOWER_TILE / 2);
                        if dist(x, y, dx, dy) < f(128) {
                            near_door = true;
                            break 'door_scan;
                        }
                    }
                }
            }
            if near_door {
                continue;
            }
            // Face the machine's interactive front toward the room center.
            let dx = rcx - x;
            let dy = rcy - y;
            let facing = if dx.abs() > dy.abs() {
                if dx > Fixed::ZERO { 4 } else { 2 }
            } else if dy > Fixed::ZERO {
                1
            } else {
                3
            };
            return self.spawn_prop_faced(kind, x, y, room.id, facing);
        }
        false
    }

    /// 1F natural discovery micro-moments (strictly `floor == 1 && lap == 0`,
    /// private deterministic RNG so `self.rng` and `self.meta_rng` stay untouched):
    /// 1. `CombatPantry`: ensure a `CoffeeMachine` sits within `<= 120u` of the
    ///    circuit switch `(cx, cy + 96)` without adding a second battery.
    /// 2. `CombatCubicles` / `CombatMeeting`: ensure at least one `(ExplosiveBattery,
    ///    OilDrum)` pair sits within `<= 135u` with clear sightline.
    /// 3. Secret-host room: unless an existing battery already reaches `WallCracked`
    ///    within `<= 145u` (e.g. BP5 Pantry), place 1 `ExplosiveBattery` `124..=134u`
    ///    inside with verified `first_cover` hitting `WallCracked`.
    fn place_first_floor_discovery_clusters(&mut self) {
        use super::{MAX_PROPS, Mobility, dist};
        const DIRS_12: [(i32, i32); 12] = [
            (100, 0),
            (87, 50),
            (50, 87),
            (0, 100),
            (-50, 87),
            (-87, 50),
            (-100, 0),
            (-87, -50),
            (-50, -87),
            (0, -100),
            (50, -87),
            (87, -50),
        ];
        let f = Fixed::from_int;
        let mut drng = Rng::new(self.config.seed ^ 0x4449_5343_4F56_4552);
        let dir_offset = drng.below(DIRS_12.len() as u32) as usize;
        let room_count = usize::from(self.tower.room_count);

        let can_place = |sim: &Self,
                         room: RoomDef,
                         x: Fixed,
                         y: Fixed,
                         kind: PropKind,
                         extra_gap: i32,
                         check_cracked_apron: bool|
         -> bool {
            let free = sim.world_props.props.iter().filter(|p| !p.active).count();
            if free <= MAX_PROPS / 8 {
                return false;
            }
            let (_, r) = Self::prop_size(kind);
            let min_x = f((i32::from(room.x0) + 1) * TOWER_TILE + 6) + r;
            let max_x = f((i32::from(room.x0 + room.w) - 1) * TOWER_TILE - 6) - r;
            let min_y = f((i32::from(room.y0) + 1) * TOWER_TILE + 6) + r;
            let max_y = f((i32::from(room.y0 + room.h) - 1) * TOWER_TILE - 6) - r;
            if x < min_x || x > max_x || y < min_y || y > max_y {
                return false;
            }
            let (cx, cy) = room.center_world();
            if dist(x, y, cx, cy) < r + f(56) {
                return false;
            }
            if room.kind == RoomKind::CombatPantry && dist(x, y, cx, cy + f(96)) < f(66) {
                return false;
            }
            if !sim.tower.fits(x, y, r.max(f(21)), Mobility::Ground) {
                return false;
            }
            if sim
                .world_props
                .pedestals
                .iter()
                .any(|p| p.active && p.room_id == room.id && dist(p.x, p.y, x, y) < r + f(56))
                || sim.pickups.iter().any(|p| dist(p.x, p.y, x, y) < r + f(28))
            {
                return false;
            }
            // Keep doorway aprons (`118u`) cleanly open.
            for r_off in 0..room.h {
                for c_off in 0..room.w {
                    let c = usize::from(room.x0 + c_off);
                    let row = usize::from(room.y0 + r_off);
                    if !room.rim(c, row) {
                        continue;
                    }
                    let tk = sim.tower.tile(c, row);
                    let is_apron = matches!(tk, TileKind::DoorOpen | TileKind::DoorVault)
                        || (check_cracked_apron && tk == TileKind::WallCracked);
                    if is_apron {
                        let dcx = f(c as i32 * TOWER_TILE + TOWER_TILE / 2);
                        let dcy = f(row as i32 * TOWER_TILE + TOWER_TILE / 2);
                        if dist(x, y, dcx, dcy) < f(118) {
                            return false;
                        }
                    }
                }
            }
            let gap = f(extra_gap);
            !sim.world_props.props.iter().any(|p| {
                p.active && p.room_id == room.id && dist(p.x, p.y, x, y) < p.radius + r + gap
            })
        };

        // 1. CombatPantry: ensure >= 1 CoffeeMachine sits within <= 120u of (cx, cy + 96).
        for ri in 0..room_count {
            let room = self.tower.rooms[ri];
            if !room.active || room.kind != RoomKind::CombatPantry {
                continue;
            }
            let (cx, cy) = room.center_world();
            let (sx, sy) = (cx, cy + f(96));
            let has_close_coffee = self.world_props.props.iter().any(|p| {
                p.active
                    && p.room_id == room.id
                    && p.kind == PropKind::CoffeeMachine
                    && dist(p.x, p.y, sx, sy) <= f(120)
                    && self.tower.shot_path_clear(sx, sy, p.x, p.y)
            });
            if has_close_coffee {
                continue;
            }
            'pantry: for extra_gap in [38, 4] {
                for d in [86, 98, 110, 116] {
                    for step in 0..DIRS_12.len() {
                        let (dx, dy) = DIRS_12[(dir_offset + step) % DIRS_12.len()];
                        let x = sx + f(dx * d / 100);
                        let y = sy + f(dy * d / 100);
                        if dist(x, y, sx, sy) <= f(120)
                            && self.tower.shot_path_clear(sx, sy, x, y)
                            && can_place(self, room, x, y, PropKind::CoffeeMachine, extra_gap, true)
                        {
                            self.spawn_prop(PropKind::CoffeeMachine, x, y, room.id);
                            break 'pantry;
                        }
                    }
                }
            }
        }

        // 2. 1F CombatCubicles / CombatMeeting: ensure >= 1 (ExplosiveBattery, OilDrum)
        //    pair within <= 135u with clear sightline.
        let mut has_oil_combo = false;
        for ri in 0..room_count {
            let room = self.tower.rooms[ri];
            if !room.active
                || !matches!(
                    room.kind,
                    RoomKind::CombatCubicles | RoomKind::CombatMeeting
                )
            {
                continue;
            }
            for p in &self.world_props.props {
                if !p.active || p.room_id != room.id || p.kind != PropKind::ExplosiveBattery {
                    continue;
                }
                if self.world_props.props.iter().any(|q| {
                    q.active
                        && q.room_id == room.id
                        && q.kind == PropKind::OilDrum
                        && dist(p.x, p.y, q.x, q.y) <= f(135)
                        && self.tower.shot_path_clear(p.x, p.y, q.x, q.y)
                }) {
                    has_oil_combo = true;
                    break;
                }
            }
            if has_oil_combo {
                break;
            }
        }
        if !has_oil_combo {
            'oil_search: for extra_gap in [38, 4] {
                for ri in 0..room_count {
                    let room = self.tower.rooms[ri];
                    if !room.active
                        || !matches!(
                            room.kind,
                            RoomKind::CombatCubicles | RoomKind::CombatMeeting
                        )
                    {
                        continue;
                    }
                    let mut bats = [(Fixed::ZERO, Fixed::ZERO); 6];
                    let mut bat_n = 0usize;
                    for p in &self.world_props.props {
                        if p.active
                            && p.room_id == room.id
                            && p.kind == PropKind::ExplosiveBattery
                            && bat_n < bats.len()
                        {
                            bats[bat_n] = (p.x, p.y);
                            bat_n += 1;
                        }
                    }
                    for &(bx, by) in &bats[..bat_n] {
                        for d in [96, 108, 118, 88, 124] {
                            for step in 0..DIRS_12.len() {
                                let (dx, dy) = DIRS_12[(dir_offset + step) % DIRS_12.len()];
                                let x = bx + f(dx * d / 100);
                                let y = by + f(dy * d / 100);
                                let dd = dist(bx, by, x, y);
                                if dd >= f(85)
                                    && dd <= f(125)
                                    && self.tower.shot_path_clear(bx, by, x, y)
                                    && can_place(
                                        self,
                                        room,
                                        x,
                                        y,
                                        PropKind::OilDrum,
                                        extra_gap,
                                        true,
                                    )
                                {
                                    self.spawn_prop(PropKind::OilDrum, x, y, room.id);
                                    break 'oil_search;
                                }
                            }
                        }
                    }
                }
            }
        }

        // 3. 1F WallCracked guide battery: skip if any existing battery in secret_host_room
        //    already reaches a WallCracked tile within <= 145u (e.g. BP5 CombatPantry).
        let host_idx = usize::from(self.tower.secret_host_room);
        if host_idx >= room_count {
            return;
        }
        let host = self.tower.rooms[host_idx];
        if !host.active {
            return;
        }
        let mut cracked = [(0usize, 0usize); 6];
        let mut cracked_n = 0usize;
        for r_off in 0..host.h {
            for c_off in 0..host.w {
                let c = usize::from(host.x0 + c_off);
                let row = usize::from(host.y0 + r_off);
                if host.rim(c, row)
                    && self.tower.tile(c, row) == TileKind::WallCracked
                    && cracked_n < cracked.len()
                {
                    cracked[cracked_n] = (c, row);
                    cracked_n += 1;
                }
            }
        }
        if cracked_n == 0 {
            return;
        }
        let already_covered = self.world_props.props.iter().any(|p| {
            p.active
                && p.room_id == host.id
                && p.kind == PropKind::ExplosiveBattery
                && cracked[..cracked_n].iter().any(|&(tc, tr)| {
                    let wx = f(tc as i32 * TOWER_TILE + TOWER_TILE / 2);
                    let wy = f(tr as i32 * TOWER_TILE + TOWER_TILE / 2);
                    dist(p.x, p.y, wx, wy) <= f(145)
                        && self
                            .tower
                            .first_cover(p.x, p.y, wx, wy)
                            .is_some_and(|h| self.tower.tile(h.col, h.row) == TileKind::WallCracked)
                })
        });
        if already_covered {
            return;
        }
        // Try center WallCracked tile first, then ±1 neighbors to clear pillars/bulkheads/glass.
        let mid = cracked_n / 2;
        let mut order = [0usize; 6];
        let mut order_n = 0usize;
        order[order_n] = mid;
        order_n += 1;
        for delta in 1..cracked_n {
            if mid >= delta && order_n < cracked_n {
                order[order_n] = mid - delta;
                order_n += 1;
            }
            if mid + delta < cracked_n && order_n < cracked_n {
                order[order_n] = mid + delta;
                order_n += 1;
            }
        }
        'cracked_bat: for extra_gap in [38, 4] {
            for &oi in &order[..order_n] {
                let (tc, tr) = cracked[oi];
                let wx = f(tc as i32 * TOWER_TILE + TOWER_TILE / 2);
                let wy = f(tr as i32 * TOWER_TILE + TOWER_TILE / 2);
                let (nx, ny) = if tc == usize::from(host.x0) {
                    (1, 0)
                } else if tc == usize::from(host.x0 + host.w - 1) {
                    (-1, 0)
                } else if tr == usize::from(host.y0) {
                    (0, 1)
                } else {
                    (0, -1)
                };
                let (tx, ty) = (-ny, nx);
                for &(depth, lat) in &[
                    (126, 0),
                    (130, 0),
                    (124, 0),
                    (134, 0),
                    (126, -18),
                    (126, 18),
                    (128, -28),
                    (128, 28),
                ] {
                    let x = wx + f(nx * depth + tx * lat);
                    let y = wy + f(ny * depth + ty * lat);
                    let dd = dist(x, y, wx, wy);
                    if dd >= f(122)
                        && dd <= f(138)
                        && can_place(
                            self,
                            host,
                            x,
                            y,
                            PropKind::ExplosiveBattery,
                            extra_gap,
                            false,
                        )
                        && self
                            .tower
                            .first_cover(x, y, wx, wy)
                            .is_some_and(|h| self.tower.tile(h.col, h.row) == TileKind::WallCracked)
                    {
                        self.spawn_prop(PropKind::ExplosiveBattery, x, y, host.id);
                        break 'cracked_bat;
                    }
                }
            }
        }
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
            let base_price = if tier >= 4 { 115 } else { 80 };
            let price = self.inflate_price(base_price);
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
            friendly: true,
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

    /// Snap an enemy spawn point `(x, y)` onto a guaranteed walkable tile inside
    /// the active locked combat room (or the player's current room) in Tower mode.
    pub(crate) fn snap_spawn_to_tower_room(&self, x: Fixed, y: Fixed) -> (Fixed, Fixed) {
        self.spawn_position(x, y, Fixed::from_int(24))
    }

    pub(super) fn spawn_position(&self, x: Fixed, y: Fixed, radius: Fixed) -> (Fixed, Fixed) {
        if !self.tower.has_floor() {
            return (x, y);
        }
        let mode = super::Mobility::Ground;
        if !self.tower.active {
            return if self.tower.fits(x, y, radius, mode) {
                (x, y)
            } else {
                self.safe_floor_near(x, y, radius, mode, false)
            };
        }
        let room_idx = self
            .tower
            .active_combat_room
            .map(usize::from)
            .unwrap_or_else(|| usize::from(self.tower.current_room))
            .min(usize::from(self.tower.room_count).saturating_sub(1));
        let room = self.tower.rooms[room_idx];
        let pad = radius.max(Fixed::from_int(24));
        let min_x = Fixed::from_int((i32::from(room.x0) + 1) * TOWER_TILE) + pad;
        let max_x = Fixed::from_int((i32::from(room.x0 + room.w) - 1) * TOWER_TILE) - pad;
        let min_y = Fixed::from_int((i32::from(room.y0) + 1) * TOWER_TILE) + pad;
        let max_y = Fixed::from_int((i32::from(room.y0 + room.h) - 1) * TOWER_TILE) - pad;
        let cx = x.clamp(min_x, max_x.max(min_x));
        let cy = y.clamp(min_y, max_y.max(min_y));
        if self.tower.fits(cx, cy, radius, mode) {
            (cx, cy)
        } else {
            self.safe_floor_near(cx, cy, radius, mode, false)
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
        let (bw, bh) = self.world_bounds();
        let mut best = None;
        for row in top..=bottom {
            let y = coordinate(row, top, bottom);
            if y + radius > bh {
                continue;
            }
            'candidate: for col in left..=right {
                let x = coordinate(col, left, right);
                if x + radius > bw {
                    continue;
                }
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

    /// Auto-fire can collect ordinary loot or uncover a seam in a quiet
    /// room. Leave cover, volatile containers and interaction points alone
    /// unless the player deliberately attacks them.
    pub(crate) fn nearest_tower_auto_target(&self, max_range: Fixed) -> Option<(Fixed, Fixed)> {
        if !self.tower.active {
            return None;
        }
        let (px, py) = (self.player.x, self.player.y);
        let mut best: Option<(Fixed, Fixed)> = None;
        let mut best_d = max_range;
        for prop in &self.world_props.props {
            if !prop.destructible()
                || !matches!(
                    prop.kind,
                    PropKind::LootServerBlue | PropKind::CoffeeMachine | PropKind::CryoTank
                )
                || !self.tower.live_at(prop.x, prop.y)
                || self.is_switch(prop)
            {
                continue;
            }
            let d = super::dist(px, py, prop.x, prop.y);
            if d <= best_d && self.tower.shot_path_clear(px, py, prop.x, prop.y) {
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
                    if d <= best_d
                        && self
                            .tower
                            .first_cover(px, py, tx, ty)
                            .is_some_and(|h| (h.col, h.row) == (c, r))
                    {
                        best_d = d;
                        best = Some((tx, ty));
                    }
                }
            }
        }
        best
    }

    /// Unlock all `DoorVault` tiles on the current floor (used by Path A, Path B, Path C, & `chmod 777`!).
    pub fn unlock_vault_doors(&mut self) {
        // A macro can pay for a gate while the host is in combat. Keep
        // the combat seal in place until that particular room clears.
        let sealed = self.tower.active_combat_room.is_some_and(|ri| {
            self.tower
                .vault_entrance()
                .is_some_and(|(host, _, _)| host == ri)
                && !matches!(
                    self.room_task.beat,
                    super::RoomBeat::Break | super::RoomBeat::Shorted
                )
        });
        self.tower.vault_unlocked = true;
        for r in 0..TOWER_ROWS {
            for c in 0..TOWER_COLS {
                if self.tower.tile(c, r) == TileKind::DoorVault {
                    self.tower.set_tile(
                        c,
                        r,
                        if sealed {
                            TileKind::DoorLaser
                        } else {
                            TileKind::DoorOpen
                        },
                    );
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
        self.damage_wall_contact(x, y, radius, dmg, breach, self.aiming_at_gate())
    }

    // Area effects have no selected panel. This includes passive explosions
    // while in manual mode and splash from a projectile fired before a mark.
    pub(super) fn splash_walls(&mut self, x: Fixed, y: Fixed, radius: Fixed, damage: Fixed) {
        self.damage_wall_contact(x, y, radius, damage, true, false);
    }

    pub(super) fn damage_wall_contact(
        &mut self,
        x: Fixed,
        y: Fixed,
        radius: Fixed,
        dmg: Fixed,
        breach: bool,
        directed: bool,
    ) -> bool {
        if !self.tower.active || dmg <= Fixed::ZERO {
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

        let mut secret_sum_x = 0i64;
        let mut secret_sum_y = 0i64;
        let mut secret_count = 0i64;
        for r in min_r..=max_r {
            for c in min_c..=max_c {
                let tk = self.tower.tile(c, r);
                if tk == TileKind::DoorVault && (!directed || !self.can_breach_vault(c, r)) {
                    continue;
                }
                if !matches!(
                    tk,
                    TileKind::WallCracked | TileKind::WallGlass | TileKind::DoorVault
                ) {
                    continue;
                }
                let (tx, ty) = (
                    super::terrain::tile_center(c),
                    super::terrain::tile_center(r),
                );
                if self
                    .tower
                    .first_cover(x, y, tx, ty)
                    .is_some_and(|h| (h.col, h.row) != (c, r))
                {
                    continue;
                }
                let idx = r * TOWER_COLS + c;
                let old = self.tower.tile_hp[idx];
                self.tower.tile_hp[idx] = old.saturating_sub(eff);
                if tk == TileKind::DoorVault && self.tower.tile_hp[idx] > 0 {
                    self.sustain_gate_focus(c, r);
                }
                // Metal taps and sparks at first contact and each new crack.
                // Saturating the audio mixer with every pellet hides the alarm.
                if tk == TileKind::DoorVault
                    && self.tower.tile_hp[idx] > 0
                    && (old == GATE_HP
                        || old.div_ceil(GATE_HP / 4)
                            != self.tower.tile_hp[idx].div_ceil(GATE_HP / 4))
                {
                    self.emit(SimEvent::VaultHit { x: tx, y: ty });
                }
                if self.tower.tile_hp[idx] == 0 {
                    broke_any = true;
                    if tk == TileKind::DoorVault {
                        broke_vault = true;
                    } else {
                        self.tower.set_tile(c, r, TileKind::Floor);
                        if tk == TileKind::WallCracked {
                            broke_secret = true;
                            secret_sum_x +=
                                c as i64 * i64::from(TOWER_TILE) + i64::from(TOWER_TILE / 2);
                            secret_sum_y +=
                                r as i64 * i64::from(TOWER_TILE) + i64::from(TOWER_TILE / 2);
                            secret_count += 1;
                        }
                    }
                }
            }
        }

        if broke_secret {
            // Open the full cracked wall seam and emit VFX at its exact midpoint!
            for r in 0..TOWER_ROWS {
                for c in 0..TOWER_COLS {
                    if self.tower.tile(c, r) == TileKind::WallCracked {
                        secret_sum_x +=
                            c as i64 * i64::from(TOWER_TILE) + i64::from(TOWER_TILE / 2);
                        secret_sum_y +=
                            r as i64 * i64::from(TOWER_TILE) + i64::from(TOWER_TILE / 2);
                        secret_count += 1;
                        self.tower.set_tile(c, r, TileKind::Floor);
                    }
                }
            }
            let (bx, by) = if secret_count > 0 {
                (
                    Fixed::from_int((secret_sum_x / secret_count) as i32),
                    Fixed::from_int((secret_sum_y / secret_count) as i32),
                )
            } else {
                (x, y)
            };
            self.tower.secret_breached = true;
            self.tower.survey.secret_hint = true;
            self.emit(SimEvent::SecretWallBreached { x: bx, y: by });
        }

        if broke_vault && !self.tower.vault_unlocked {
            self.start_vault_lockdown();
            self.emit(SimEvent::VaultBreached { x, y });
        }

        broke_any
    }

    /// Rehearse in the next unvisited room. On a cleared floor replay an
    /// ordinary room without changing the original door or rewards.
    pub(crate) fn prepare_training_floor(&mut self) {
        self.intern = super::InternAlly::default();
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
        // The reveal belongs to the first step inside, never to payment
        // or a camera pass. Discovery also survives a mid-sweep save.
        let unseen_vault = self.tower.vault_unlocked && !self.tower.rooms[1].discovered;
        let visit = self.tower.visit(self.player.x, self.player.y, dt);
        if unseen_vault && self.tower.rooms[1].discovered {
            self.emit(SimEvent::VaultEntered);
        }
        // Enter combat only after the full threshold and the short light sweep.
        if let Some(ri) = visit
            && self.tower.active_combat_room.is_none()
            && !self.tower.rooms[ri].cleared
            && !self.tower.rooms[ri].entered
        {
            self.tower.rooms[ri].entered = true;
            self.feats.wave = Default::default();
            self.begin_encounter();
            self.tower.active_combat_room = Some(ri as u8);
            self.tower.combat_wave_timer = Fixed::ZERO;
            self.tower.set_room_doors_locked(ri, true);
            self.wave_time = Fixed::ZERO;
            self.undo_used = false;
            self.meme_on_wave_start();
            let first_uid = self.next_uid;
            self.spawn_tower_room_wave(ri);
            self.start_room_task(ri, first_uid);
            // Work Order (DualDirectorPoach): deploy poached elites cleanly on entering next combat room.
            if self.work_order.poached_elites > 0 && self.tower.rooms[ri].kind != RoomKind::BossHall
            {
                let extra = self.work_order.poached_elites;
                self.work_order.poached_elites = 0;
                let room = self.tower.rooms[ri];
                let kinds = [EnemyId::Charger, EnemyId::HeavyChaser];
                for k in 0..usize::from(extra) {
                    let kind = kinds[k % kinds.len()];
                    let ox = if k.is_multiple_of(2) {
                        Fixed::HALF
                    } else {
                        -Fixed::HALF
                    };
                    let oy = if k.is_multiple_of(2) {
                        -Fixed::HALF
                    } else {
                        Fixed::HALF
                    };
                    let (x, y) = self.room_entry(room, 20 + k, kind, true, [ox, oy]);
                    self.spawn_enemy(kind, x, y, true);
                }
            }
            // Deferred Code Auditor ambush arrives safely at the start of the next combat room
            // (never colliding with room-clear door unlocks or Phase::LevelUp popups).
            let auditor_from_work_order = self.work_order.resolved
                && self.work_order.kind == super::WorkOrderKind::DebtSecuritization;
            if self.pending_code_auditor && self.tower.rooms[ri].kind != RoomKind::BossHall {
                self.pending_code_auditor = false;
                if self.debt.pct >= 70 || auditor_from_work_order {
                    let room = self.tower.rooms[ri];
                    let (rcx, rcy) = room.center_world();
                    let seed = (rcx + Fixed::from_int(140), rcy);
                    let (hx, hy) = self
                        .deployment_spot(room, EnemyId::Wraith, seed)
                        .unwrap_or_else(|| {
                            self.room_entry(
                                room,
                                0,
                                EnemyId::Wraith,
                                true,
                                [Fixed::HALF, Fixed::ZERO],
                            )
                        });
                    self.spawn_enemy(EnemyId::Wraith, hx, hy, true);
                    self.emit(SimEvent::Explosion {
                        x: hx,
                        y: hy,
                        radius: Fixed::from_int(72),
                        friendly: false,
                    });
                }
            }
        }
        if self.tick_vault_lockdown(dt) {
            return;
        }
        if decision {
            return;
        }
        // 3. Progress active combat room waves -> unlock doors & reward loot!
        if let Some(ri_u8) = self.tower.active_combat_room {
            let ri = usize::from(ri_u8);
            if !self.cinematic {
                self.tower.combat_wave_timer += dt;
            }
            // Anti-softlock invariant: keep every alive enemy inside the locked
            // room's walkable interior so no foe can ever hide behind walls/void.
            let room = self.tower.rooms[ri];
            let min_x = Fixed::from_int((i32::from(room.x0) + 1) * TOWER_TILE + 16);
            let max_x = Fixed::from_int((i32::from(room.x0 + room.w) - 1) * TOWER_TILE - 16);
            let min_y = Fixed::from_int((i32::from(room.y0) + 1) * TOWER_TILE + 16);
            let max_y = Fixed::from_int((i32::from(room.y0 + room.h) - 1) * TOWER_TILE - 16);
            for i in 0..self.enemies.len() {
                let e = &self.enemies[i];
                if !e.alive {
                    continue;
                }
                let out_of_room = e.x < min_x || e.x > max_x || e.y < min_y || e.y > max_y;
                if out_of_room || !self.tower.fits(e.x, e.y, e.radius, e.mobility()) {
                    let (sx, sy) = self.spawn_position(e.x, e.y, e.radius);
                    self.enemies[i].x = sx;
                    self.enemies[i].y = sy;
                }
            }
            // Let 1F–2F finish each wave cleanly without mid-fight pile-ups; on 3F
            // overlap only once <= 1 foe remains (>= 3s), and on 4F+ endgame floors
            // keep momentum once <= 2 foes remain (>= 4s).
            let hold_wave = matches!(
                self.room_task.beat,
                super::RoomBeat::Speech | super::RoomBeat::Trial
            );
            let overlap_ready = (self.tower.floor == 3
                && self.enemies.len() <= 1
                && self.tower.combat_wave_timer >= Fixed::from_int(3))
                || (self.tower.floor >= 4
                    && self.enemies.len() <= 2
                    && self.tower.combat_wave_timer >= Fixed::from_int(4));
            let reinforce_now = !hold_wave
                && self.tower.rooms[ri].combat_waves_left > 0
                && (self.enemies.is_empty() || overlap_ready);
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
                    // Satisfying room-clear coin vacuum: magnetize loose material drops in this room.
                    let room_def = self.tower.rooms[ri];
                    for p in &mut self.pickups {
                        if p.kind == super::PickupKind::Material {
                            let (c, r) = TowerState::world_to_tile(p.x, p.y);
                            if room_def.contains_tile(c, r) {
                                p.magnet = true;
                            }
                        }
                    }
                    self.gain_active_charge(1);
                    let clear_gold = 6 + i32::from(self.tower.floor) * 2;
                    let clear_gold = if self.work_order.canary_mode == 2 {
                        ((clear_gold * 80 + 50) / 100).max(1)
                    } else {
                        clear_gold
                    };
                    self.gain_materials(clear_gold);
                    if self.tower.rooms[ri].kind != RoomKind::BossHall {
                        let (shield_ratio, hp_heal) =
                            super::stats::tower_room_clear_recovery(self.config.danger);
                        if shield_ratio > Fixed::ZERO {
                            self.add_shield(self.player.max_shield * shield_ratio);
                        }
                        if hp_heal > Fixed::ZERO && self.player.hp < self.player.max_hp {
                            self.player.hp = (self.player.hp + hp_heal).min(self.player.max_hp);
                        }
                    }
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
                            self.gain_materials(15);
                            self.emit(SimEvent::Explosion {
                                x: rcx,
                                y: rcy,
                                radius: Fixed::from_int(96),
                                friendly: true,
                            });
                        }
                        self.tower.rooms_cleared_count =
                            self.tower.rooms_cleared_count.saturating_add(1);
                        self.shop_fresh_debt = 0;
                        if self.intern.active {
                            self.intern.rooms_cleared = self.intern.rooms_cleared.saturating_add(1);
                            if self.intern.level < 3 {
                                self.intern.level += 1;
                                self.intern.max_hp = super::intern_max_hp(self.intern.level);
                                self.intern.hp =
                                    (self.intern.hp + Fixed::from_int(25)).min(self.intern.max_hp);
                                self.emit(SimEvent::InternEvent {
                                    kind: super::InternEventKind::Promoted,
                                    x: self.intern.x,
                                    y: self.intern.y,
                                    level: self.intern.level,
                                });
                            }
                        }
                        // Tech Debt 70%–99%+ (Red-Hot):
                        // 1) Tear open a Black-Market Middleware Glitch Rift once per floor;
                        // 2) Every 2 cleared rooms, ambush with a high-speed Code Auditor hunter!
                        if self.debt.pct >= 70 {
                            let (rcx, _rcy) = self.tower.rooms[ri].center_world();
                            if !self.tower.black_market_rift_spawned {
                                let rift_y = Fixed::from_int(
                                    (i32::from(self.tower.rooms[ri].y0) + 1) * TOWER_TILE + 44,
                                );
                                self.tower.black_market_rift_spawned = true;
                                self.tower.black_market_rift_ready = true;
                                self.tower.black_market_rift_x = rcx;
                                self.tower.black_market_rift_y = rift_y;
                                self.meta.rumors_mask |= super::meta::RUMOR_BIT_BLACK_MARKET;
                                self.spawn_prop(
                                    PropKind::GlitchRift,
                                    rcx,
                                    rift_y,
                                    self.tower.rooms[ri].id,
                                );
                            }
                            if self.tower.rooms_cleared_count.is_multiple_of(2) {
                                // Arm Code Auditor for the next uncleared combat room instead of
                                // spawning on room-clear / Phase::LevelUp!
                                self.pending_code_auditor = true;
                            }
                        }
                        if self.work_order.canary_mode == 1 {
                            let (rcx, rcy) = self.tower.rooms[ri].center_world();
                            self.spawn_pickup(super::PickupKind::Crate, rcx, rcy, 0);
                        }
                        self.try_activate_work_order(ri);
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
    pub(super) fn deployment_spot(
        &self,
        room: RoomDef,
        kind: EnemyId,
        seed: (Fixed, Fixed),
    ) -> Option<(Fixed, Fixed)> {
        if kind.is_clock() && self.enemies.iter().any(|e| e.alive && e.kind == kind) {
            return None;
        }
        let f = Fixed::from_int;
        let mut best = None;
        let mut score = (true, Fixed::MAX);
        // Aim a fixed diagonal through the open bridge without ever
        // retargeting at the player. Safety and spawn clearance come first.
        let bridge = self.tower.floor == 6
            && room.kind == RoomKind::CombatCubicles
            && kind == EnemyId::SkewClock;
        for r in room.y0 + 1..room.y0 + room.h - 1 {
            for c in room.x0 + 1..room.x0 + room.w - 1 {
                if self.tower.tile(c.into(), r.into()) != TileKind::Floor {
                    continue;
                }
                let x = f(i32::from(c) * TOWER_TILE + TOWER_TILE / 2);
                let y = f(i32::from(r) * TOWER_TILE + TOWER_TILE / 2);
                let dx = c.abs_diff(room.x0 + room.w / 2);
                let dy = r.abs_diff(room.y0 + room.h / 2);
                let off_bridge = bridge && (dy == 0 || dx.abs_diff(dy) > 1);
                let rank = (off_bridge, super::dist(seed.0, seed.1, x, y));
                if rank >= score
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
                score = rank;
                best = Some((x, y));
            }
        }
        best
    }

    pub(super) fn spawn_tower_room_wave(&mut self, ri: usize) {
        let room = self.tower.rooms[ri];
        self.tower.combat_wave_timer = Fixed::ZERO;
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
                1 => match self.rng.below(3) {
                    0 => EnemyId::TheDeadline,
                    1 => EnemyId::Butcher,
                    _ => EnemyId::KunIdol,
                },
                2 => match self.rng.below(4) {
                    0 => EnemyId::ScopeCreep,
                    1 => EnemyId::Brood,
                    2 => EnemyId::KunIdol,
                    _ => EnemyId::MilkFrogKing,
                },
                3 => match self.rng.below(5) {
                    0 => EnemyId::TheBurnout,
                    1 => EnemyId::MergeHell,
                    2 => EnemyId::Golem,
                    3 => EnemyId::MilkFrogKing,
                    _ => EnemyId::PieChartOverlord,
                },
                _ => {
                    let mut brng = Rng::new(
                        self.config.seed
                            ^ 0x3446_424F_5353_504F
                            ^ (u64::from(self.tower.lap) << 32),
                    );
                    match brng.below(100) {
                        0..50 => EnemyId::Tyrant,
                        50..70 => EnemyId::PieChartOverlord,
                        70..85 => EnemyId::Golem,
                        _ => EnemyId::MergeHell,
                    }
                }
            };
            let uid = self.spawn_enemy(boss, cx, cy, false);
            if self.tower.floor == 4
                && boss != EnemyId::Tyrant
                && let Some(e) = self.enemies.iter_mut().find(|e| e.uid == uid)
            {
                e.hp = e.hp * Fixed::from_ratio(145, 100);
                e.max_hp = e.hp;
            }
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
        // Curated floor-themed tactical rosters + danger-scaled onboarding!
        // On 1F (Lap 0), the very first combat room acts as a fair warm-up for
        // single-weapon starter kits (D0: 4 melee-biased foes/wave, D1: 5, D2+: 6),
        // then subsequent 1F rooms step up smoothly (D0: 5, D1: 6, D2+: 7).
        let first_room_warmup =
            self.tower.floor == 1 && self.tower.lap == 0 && self.tower.rooms_cleared_count == 0;
        let base_count = if self.tower.floor == 1 && self.tower.lap == 0 {
            if first_room_warmup {
                match self.config.danger {
                    0 => 4,
                    1 => 5,
                    _ => 6,
                }
            } else {
                match self.config.danger {
                    0 => 5,
                    1 => 6,
                    _ => 7,
                }
            }
        } else {
            let raw =
                (6 + usize::from(self.tower.floor) * 3 + usize::from(self.tower.lap) * 4).min(28);
            if self.config.danger == 0 {
                raw.saturating_sub(1).max(7)
            } else {
                raw
            }
        };
        let mut count = if room.kind == RoomKind::EliteTrial {
            (base_count + 3).min(30)
        } else {
            base_count
        };
        match self.endless_lap_mutator() {
            Some(super::EndlessMutator::DoubleQuota) => {
                count = ((count * 5) / 4).min(34);
            }
            Some(super::EndlessMutator::InfiniteSprint) => {
                count = ((count * 115) / 100).min(36);
            }
            _ => {}
        }
        let pool: &[EnemyId] = match self.tower.floor {
            1 if first_room_warmup && self.config.danger <= 1 => &[
                EnemyId::Chaser,
                EnemyId::Chaser,
                EnemyId::Malou,
                EnemyId::Malou,
                EnemyId::Runner,
            ],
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
                EnemyId::Swarm,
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
            // The exchange rewards reading a charge. The void favours
            // phasing enemies and the database protects its healers.
            5 => &[
                EnemyId::Runner,
                EnemyId::Meeting,
                EnemyId::Ticket,
                EnemyId::Ping,
                EnemyId::RaceCondition,
                EnemyId::Charger,
                EnemyId::Mambo,
                EnemyId::Tank,
                EnemyId::Inbox,
                EnemyId::Overflow,
            ],
            6 => &[
                EnemyId::Wraith,
                EnemyId::Daemon,
                EnemyId::ZombieProc,
                EnemyId::Segfault,
                EnemyId::Underflow,
                EnemyId::Panic,
                EnemyId::Swarm,
                EnemyId::Runner,
                EnemyId::RaceCondition,
                EnemyId::Shooter,
            ],
            7 => &[
                EnemyId::Deprecated,
                EnemyId::Legacy,
                EnemyId::HeavyChaser,
                EnemyId::Mutex,
                EnemyId::Fragment,
                EnemyId::Leak,
                EnemyId::Tank,
                EnemyId::Assert,
                EnemyId::Charger,
                EnemyId::BigSwarm,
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
        let mut elites = if room.kind == RoomKind::EliteTrial {
            (base_elites + 2).min(count)
        } else {
            base_elites
        };
        match self.endless_lap_mutator() {
            Some(super::EndlessMutator::CrossDeptSwarm) => {
                elites = (elites + 2).min(count);
            }
            Some(super::EndlessMutator::InfiniteSprint) => {
                elites = (elites + 1).min(count);
            }
            _ => {}
        }
        if self.kpi_protocol.has(super::KpiProtocol::ELITE_QUOTA) {
            elites = (elites.max(1) * 2).min(count);
        }
        if self.work_order.canary_mode == 1 {
            elites = (elites.max(1) * 2).min(count);
        }
        // Replace ordinary members in-place, preserving the room's total
        // population, elite rolls, event speaker and RNG stream.
        let clocks = match self.tower.floor {
            0 | 1 => 0,
            2 | 3 => 1,
            _ => 2,
        };
        let cross_dept = self.endless_lap_mutator() == Some(super::EndlessMutator::CrossDeptSwarm);
        const CROSS_DEPT_ROSTER: [EnemyId; 5] = [
            EnemyId::Charger,
            EnemyId::Wraith,
            EnemyId::Shooter,
            EnemyId::Tank,
            EnemyId::Splitter,
        ];
        for k in 0..count {
            let ox = self.rng.range(-Fixed::ONE, Fixed::ONE);
            let oy = self.rng.range(-Fixed::ONE, Fixed::ONE);
            let draw = pool[(self.rng.below(pool.len() as u32) as usize + k) % pool.len()];
            let mut kind = self.room_specialist(room, k, draw);
            if cross_dept && k < count - clocks && k % 3 == 1 {
                kind = CROSS_DEPT_ROSTER
                    [(k + usize::from(self.tower.floor)) % CROSS_DEPT_ROSTER.len()];
            }
            if k >= count - clocks {
                let skew = self.tower.floor >= 3
                    && (usize::from(room.combat_waves_left) + count - k).is_multiple_of(2);
                let clock = if skew {
                    EnemyId::SkewClock
                } else {
                    EnemyId::CrossClock
                };
                if let Some((x, y)) =
                    self.deployment_spot(room, clock, (cx + ox * 200, cy + oy * 130))
                {
                    self.spawn_enemy(clock, x, y, false);
                    continue;
                }
            }
            let (x, y) = self.room_entry(room, k, kind, k < elites, [ox, oy]);
            self.spawn_enemy(kind, x, y, k < elites);
        }
        // Tech Debt >= 30%: +1 high-bounty Legacy Bug Mutant elite on first wave of each combat room!
        if self.debt.pct >= 30 && self.tower.rooms[ri].combat_waves_left == 1 {
            let bug_kind = if self.rng.below(2) == 0 {
                EnemyId::Splitter
            } else {
                EnemyId::Wraith
            };
            let (x, y) = self.room_entry(room, count, bug_kind, true, [Fixed::HALF, -Fixed::HALF]);
            self.spawn_enemy(bug_kind, x, y, true);
        }
    }

    fn on_tower_boss_cleared(&mut self) {
        self.tower.boss_defeated_this_floor = true;
        self.tower.elevator_ready = true;
        if self.tower.lap >= 1 {
            self.endless_floors_cleared = self.endless_floors_cleared.saturating_add(1);
        }
        let (ex, ey) = (self.tower.elevator_x, self.tower.elevator_y);
        self.spawn_prop(PropKind::ElevatorPortal, ex, ey, 6);
        // Surviving InternAlly graduates on clearing the floor BossHall!
        // Grants permanent +5% AttackSpeed + 1 free T3/T4 pedestal at `(ex, ey + 110)`
        // (south of the elevator, clear of the `(ex, ey - 110)` Angel Pantry pedestals).
        if self.intern.active && !self.intern.graduated {
            self.intern.graduated = true;
            self.upgrade_bonus[crate::data::Stat::AttackSpeed as usize] += 5;
            self.recompute_stats();
            let tier = if self.intern.level >= 3 || self.tower.floor >= 3 {
                4
            } else {
                3
            };
            let grad_y = ey + Fixed::from_int(110);
            let offer = if self.rng.below(2) == 0 {
                let mw = MiddlewareId::ALL[self.rng.below(MiddlewareId::COUNT as u32) as usize];
                OfferKind::Middleware(mw, tier)
            } else {
                let it = self.meta_pick_item_pool(ItemPool::RuleBreaker);
                OfferKind::Item(it, tier)
            };
            if !self.spawn_pedestal(offer, ex, grad_y, 0, 6, false, false) {
                let it = self.meta_pick_item_pool(ItemPool::RuleBreaker);
                self.grant_crate(it, tier);
            }
            self.emit(SimEvent::InternEvent {
                kind: super::InternEventKind::Graduated,
                x: self.intern.x,
                y: self.intern.y,
                level: self.intern.level,
            });
        }
        // On 4F Boss clear: open Hidden Endgame Glitch Rift to 5F Nasdaq / 404 Void / B2 Prod DB!
        if self.tower.floor == 4 {
            if self.debt_history_complete() && self.peak_debt() < 30 {
                self.feats.scores.mark(super::RunStat::CleanTower);
            }
            self.refresh_endgame_rift_gates();
        }
        // Clean Architecture flawless floor reward (`real_hp_lost_wave == 0`):
        // - Tech Debt < 30%: Angel Pantry 3-pick free T4 pedestals + 20 Blue Shield.
        // - Tech Debt >= 30%: Free -25% Tech Debt refactor + 12 Blue Shield + 1 free T3 Middleware pedestal!
        if self.player.real_hp_lost_wave == Fixed::ZERO && !self.debt.clean_reward_claimed {
            self.debt.clean_reward_claimed = true;
            let py = ey - Fixed::from_int(110);
            if self.debt.pct < 30 {
                self.meta.rumors_mask |= super::meta::RUMOR_BIT_ANGEL_PANTRY;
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

    pub(super) fn refresh_endgame_rift_gates(&mut self) {
        if !self.tower.active || self.tower.floor != 4 || !self.tower.boss_defeated_this_floor {
            return;
        }
        // Include BossHall's freshly dropped / vacuuming material coins so beating the
        // 4F Boss counts its own bounty immediately instead of missing the threshold by 0.2s.
        let boss_room = self.tower.rooms[6];
        let pending_boss_materials: i32 = self
            .pickups
            .iter()
            .filter(|p| {
                p.kind == super::PickupKind::Material
                    && (p.magnet || {
                        let (c, r) = TowerState::world_to_tile(p.x, p.y);
                        boss_room.contains_tile(c, r)
                    })
            })
            .map(|p| p.value)
            .sum();
        let can_nasdaq = self.debt.collectors_defeated >= 1
            || self.config.danger >= 3
            || self.player.materials.saturating_add(pending_boss_materials) >= 150;
        let can_void = self.oom_fusions_count >= 2 || self.tower.secret_breached;
        let installed_mw = self.middlewares.iter().filter(|m| m.is_some()).count();
        let can_b2 = self.debt.pct < 30 || installed_mw >= 3;
        self.tower.can_enter_nasdaq_5f |= can_nasdaq;
        self.tower.can_enter_void_404 |= can_void;
        self.tower.can_enter_prod_b2 |= can_b2;
        if !self.tower.glitch_rift_ready
            && (self.tower.can_enter_nasdaq_5f
                || self.tower.can_enter_void_404
                || self.tower.can_enter_prod_b2)
        {
            let (ex, ey) = (self.tower.elevator_x, self.tower.elevator_y);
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
