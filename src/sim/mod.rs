//! Gameplay simulation. Pure Rust apart from mirui's `Fixed` number type, no
//! `unsafe`, no panics on hostile input. Fixed-step friendly; steady-state
//! `step` does not allocate.

#![deny(clippy::float_arithmetic)]

use mirui::types::{Fixed, Fixed64};

pub mod active;
pub mod archetype;
mod architecture;
mod discovery;
pub use discovery::{DoorSignals, Exposure, REVEAL_TIME, Survey};
pub mod boss_ai;
pub mod bot;
pub(crate) mod checkpoint;
pub(crate) mod counter;
pub use counter::CounterHint;
pub mod enemies;
pub mod events;
mod feats;
mod field;
mod formations;
pub use field::{FieldCue, FieldEvent, RELAY_HOLD};
mod incident;
mod interiors;
mod office_stamps;
pub use incident::{Injury, Rehearsal, Threat};
mod loadout;
pub mod rooms;
pub use loadout::{
    EDGE_CRIT, EDGE_HEAT, EDGE_MIDDLEWARE, EDGE_SHOCK, Loadout, RingEdgeFlow, Stance, Tally,
    Transfer,
};
pub use rooms::{RoomBeat, RoomCue, RoomTask};
pub(crate) mod focus;
pub mod pickups;
pub mod player;
pub mod projectiles;
pub mod props;
pub mod protocol;
pub mod rng;
pub mod route_fork;
pub mod sandbox;
pub mod seed;
pub mod shop;
pub mod spawner;
pub mod stats;
pub mod synergy;
pub mod tainted;
mod terrain;
pub mod tower;
mod vault;
pub use terrain::{FLIGHT_DURATION, LANDING_WARNING, Mobility};
pub mod upgrades;
pub mod weapons;
pub mod work_order;

pub mod danmaku;
mod meme;
mod merge;
pub mod meta;
mod navigation;

#[cfg(test)]
mod tests;

pub use crate::data::SkyKind;
pub use active::{
    ActiveState, AimMode, CherryGhost, DashState, DecoyState, RevertSnapshot, TechDebtState,
    WorkerTurret,
};
pub use archetype::RingArchetype;
pub use boss_ai::{
    BOSS_DPS_CAP_PCT, BOSS_PHASE_INVULN, BOSS_STAGGER_DURATION, BossArenaState, BossCheckerboard,
    BossLaser, BossNode, BossNodeKind, BossPieState, BossRole, BossSpotlight, CHAIN_BREAK_FLASH,
    CRYO_EXTINGUISH_RADIUS, FROG_INHALE_DURATION, FROG_INHALE_RADIUS, GLITCH_MORPH_FLASH,
    LIGHTS_ON_FLASH, MARKET_FLIP_FLASH, MAX_BOSS_NODES, MAX_PLANTED_SWORDS, MAX_VOID_RIFTS,
    PAY_RAISE_BLAST_FLASH, PAY_RAISE_BLAST_RADIUS, PILLAR_SHATTER_WARN, PLANTED_SWORD_DURATION,
    PLANTED_SWORD_WARN, PlantedSword, RACK_REPAIRED_FLASH, SHARD_BREAK_FLASH, SQL_GRID_FIRE_FLASH,
    SQL_GRID_HALF_WIDTH, SQL_GRID_WARN, STICKY_PATCH_RADIUS, SqlGridLock, VOID_RIFT_LIFE,
    VOID_RIFT_RADIUS, VOID_RIFT_WARN, VoidRift, boss_phase_threshold_hp, encounter_card,
    encounter_card_count,
};
pub use bot::{bot_menu, bot_move};
pub use danmaku::{DANMAKU_CAP, DanmakuBuf, FireCmd};
pub use enemies::{AiState, Enemy};
pub(crate) use events::{Contact, Surface};
pub use events::{ElementReactionKind, InternEventKind, PropSurpriseKind, SimEvent};
pub use meta::{
    DailySpec, HIST_FLAG_DAILY, HIST_FLAG_TAINTED, HIST_FLAG_TOWER, HIST_FLAG_VICTORY, HISTORY_CAP,
    MetaState, RunCtx, RunHistoryEntry, UNLOCKS_SHOWN, Unlock, Unlocks, daily_challenge_spec,
    daily_day_code, day_code_from_unix_days,
};
pub use pickups::{Hazard, HazardKind, Pickup, PickupKind};
pub use player::Player;
pub use projectiles::{NO_RING_SLOT, ProjStyle, Projectile};
pub use props::{
    ElementStimulus, FloorZone, FloorZoneKind, MAX_FLOOR_ZONES, MAX_PATCHES, MAX_PEDESTALS,
    MAX_PROPS, PROP_AMBUSH_DELAY, Pedestal, Prop, PropKind, ScavengeBudget, SurfaceKind,
    SurfacePatch, WorldPropsState,
};
pub use protocol::{EndlessMutator, KpiProtocol};
pub use rng::Rng;
pub use route_fork::{RouteForkKind, RouteForkState};
pub use sandbox::{SANDBOX_BUCKETS, SandboxDpsSnapshot, SandboxState};
pub use seed::{
    SEED_MASK_40, UrlChallenge, canonical_seed_40, format_seed_code, mode_query_slug,
    parse_seed_code, parse_url_challenge,
};
pub use shop::{Offer, OfferKind, Recycling};
pub use stats::Stats;
pub use synergy::{
    AstFlags, BlackHole, CompiledSlot, MAX_BLACK_HOLES, MAX_POINTER_ARCS, MiddlewareInst,
    OOM_ABSORB_COUNT, OOM_DISASTER_FUSION_CAP, PLAYER_PROJ_FUSION_CAP, PointerArc, RingEntry,
    SignalKind,
};
pub use tainted::{TAINTED_ARCHITECT_ITEM_CAP, TaintedKind, tainted_kind};
pub use tower::{
    DailyMutator, HiddenFloorHint, MAX_ROOMS, RoomDef, RoomKind, RunMode, TOWER_CELLS, TOWER_COLS,
    TOWER_H, TOWER_ROWS, TOWER_TILE, TOWER_W, TileKind, TowerState,
};
pub use upgrades::{UpgradeChoice, UpgradeKind};
pub use weapons::{WeaponInspectStats, WeaponInst};
pub use work_order::{WorkOrderKind, WorkOrderState};

use crate::data::RunStat;
use crate::data::{CharacterId, EffectSpec, ItemEffect, ItemId, STAT_COUNT, Stat, WAVES, WeaponId};
use stats::{
    BASE_CRIT, BASE_PICKUP, BASE_SPEED, DODGE_CAP, PLAYER_RADIUS, armor_multiplier, clamp_stat,
    hurt_invuln_for_danger, hurt_relief_push_for_danger,
};

pub const ARENA_W: Fixed = Fixed::from_int(1600);
pub const ARENA_H: Fixed = Fixed::from_int(1000);
pub const MAX_WEAPONS: usize = 6;
pub const MAX_ENEMIES: usize = 192;
pub const MAX_PROJECTILES: usize = 384;
pub const MAX_PICKUPS: usize = 256;
pub const MAX_HAZARDS: usize = 256;
pub const MAX_EVENTS: usize = 192;
pub use crate::data::WAVE_COUNT;
pub const FIXED_DT: Fixed = Fixed::from_ratio(1, 60);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Arena,
    LevelUp,
    Shop,
    Victory,
    Defeat,
}

/// Desired movement direction; length is clamped to 1 by the sim.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MoveInput {
    pub x: Fixed,
    pub y: Fixed,
}

/// Live input for one step, independent from movement and saved target locks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum AimInput {
    Free,
    Touch,
    /// A camera-relative key or D-pad direction rotated into world space.
    Direction(MoveInput),
    /// Twin-stick touch steering: gently snaps to enemies/props in a narrow cone
    /// around the dragged vector, and free-fires strictly along that vector otherwise.
    Steer(MoveInput),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RunConfig {
    pub character: CharacterId,
    pub weapon: WeaponId,
    pub danger: u8,
    pub seed: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ItemInst {
    pub def: ItemId,
    pub tier: u8,
}

/// Which of the 8 narrative endings a run resolves to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum EndingId {
    /// Secret Victory: cleared Wave 20 while holding DropDb or ShitMountain.
    DropDbEscape = 0,
    /// True Victory: cleared Wave 20 on Danger >= 3.
    HostileTakeover = 1,
    /// Finish 4F below 30% peak debt, or meet the Classic slacker conditions.
    ZenSlacker = 2,
    /// Standard Victory: survived Wave 20 or Tower 4F.
    OvertimeLegend = 3,
    /// Endgame Defeat: fell on Wave >= 15.
    FinalBossFall = 4,
    /// Standard Defeat / Abandon: fell before Wave 15.
    PromotedToCustomer = 5,
    /// Ascension Victory: won on Tower Victory Lap >= 1, or defeated a 100% Debt Collector and won.
    InfiniteLap = 6,
    /// Debt Defeat: fell while Tech Debt >= 100% or under active Debt Collector audit.
    AssetForfeiture = 7,
}

impl EndingId {
    pub const COUNT: usize = 8;
    pub const ALL: [Self; Self::COUNT] = [
        Self::DropDbEscape,
        Self::HostileTakeover,
        Self::ZenSlacker,
        Self::OvertimeLegend,
        Self::FinalBossFall,
        Self::PromotedToCustomer,
        Self::InfiniteLap,
        Self::AssetForfeiture,
    ];

    pub const fn bit(self) -> u32 {
        self as u32
    }

    pub const fn is_victory(self) -> bool {
        matches!(
            self,
            Self::DropDbEscape
                | Self::HostileTakeover
                | Self::ZenSlacker
                | Self::OvertimeLegend
                | Self::InfiniteLap
        )
    }
}

/// Zero-alloc `Copy` 3D Tower companion recruited from an `InternDesk`.
/// Survives with the player through combat rooms (upgrading to Lv.3) and
/// graduates upon clearing the floor BossHall for a permanent +5% AtkSpd boost
/// plus a free T3/T4 pedestal before proudly departing on the next floor.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InternAlly {
    pub active: bool,
    pub x: Fixed,
    pub y: Fixed,
    pub vx: Fixed,
    pub vy: Fixed,
    pub facing: Fixed,
    pub hp: Fixed,
    pub max_hp: Fixed,
    pub level: u8,
    pub rooms_cleared: u8,
    pub shoot_cd: Fixed,
    pub hurt_cd: Fixed,
    pub graduated: bool,
}

#[inline]
pub(crate) const fn intern_max_hp(level: u8) -> Fixed {
    match level {
        0 | 1 => Fixed::from_int(60),
        2 => Fixed::from_int(90),
        _ => Fixed::from_int(125),
    }
}

#[inline]
pub(crate) const fn intern_fire_cd(level: u8) -> Fixed {
    match level {
        0 | 1 => Fixed::from_ratio(75, 100),
        2 => Fixed::from_ratio(55, 100),
        _ => Fixed::from_ratio(40, 100),
    }
}

/// Convert a raw ring slot byte (`0..MAX_WEAPONS` or `NO_RING_SLOT`) to `Option<u8>`.
#[inline]
pub(crate) const fn slot_opt(slot: u8) -> Option<u8> {
    if (slot as usize) < MAX_WEAPONS {
        Some(slot)
    } else {
        None
    }
}

/// Overflow-safe zero-alloc 6-Ring per-slot damage telemetry ledger.
/// Stores raw Q8 fixed bits in `u64` (display integer damage as `>> 8`) so
/// runaway late-game builds never saturate Q24.8 `Fixed::MAX` (~8.38M).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SlotDamageLedger {
    pub slot_total: [u64; MAX_WEAPONS],
    pub slot_encounter: [u64; MAX_WEAPONS],
    pub other_total: u64,
    pub other_encounter: u64,
    pub encounter_time: Fixed,
}

impl SlotDamageLedger {
    pub fn credit(&mut self, origin_slot: Option<u8>, amount: Fixed) {
        let bits = amount.to_bits();
        if bits <= 0 {
            return;
        }
        let q8 = bits as u64;
        if let Some(s) = origin_slot.filter(|&s| usize::from(s) < MAX_WEAPONS) {
            let idx = usize::from(s);
            self.slot_total[idx] = self.slot_total[idx].saturating_add(q8);
            self.slot_encounter[idx] = self.slot_encounter[idx].saturating_add(q8);
        } else {
            self.other_total = self.other_total.saturating_add(q8);
            self.other_encounter = self.other_encounter.saturating_add(q8);
        }
    }

    pub fn total_q8(&self) -> u64 {
        self.slot_total
            .iter()
            .copied()
            .fold(self.other_total, u64::saturating_add)
    }

    pub fn encounter_q8(&self) -> u64 {
        self.slot_encounter
            .iter()
            .copied()
            .fold(self.other_encounter, u64::saturating_add)
    }

    pub fn swap_slots(&mut self, a: usize, b: usize) {
        if a < MAX_WEAPONS && b < MAX_WEAPONS && a != b {
            self.slot_total.swap(a, b);
            self.slot_encounter.swap(a, b);
        }
    }

    pub fn archive_slot(&mut self, slot: usize) {
        if slot < MAX_WEAPONS {
            self.other_total = self.other_total.saturating_add(self.slot_total[slot]);
            self.other_encounter = self
                .other_encounter
                .saturating_add(self.slot_encounter[slot]);
            self.slot_total[slot] = 0;
            self.slot_encounter[slot] = 0;
        }
    }

    pub fn take_slot(&mut self, slot: usize) -> (u64, u64) {
        if slot < MAX_WEAPONS {
            let pair = (self.slot_total[slot], self.slot_encounter[slot]);
            self.slot_total[slot] = 0;
            self.slot_encounter[slot] = 0;
            pair
        } else {
            (0, 0)
        }
    }

    pub fn fold_into(&mut self, dst: usize, total_q8: u64, encounter_q8: u64) {
        if dst < MAX_WEAPONS {
            self.slot_total[dst] = self.slot_total[dst].saturating_add(total_q8);
            self.slot_encounter[dst] = self.slot_encounter[dst].saturating_add(encounter_q8);
        } else {
            self.other_total = self.other_total.saturating_add(total_q8);
            self.other_encounter = self.other_encounter.saturating_add(encounter_q8);
        }
    }

    pub fn clear_encounter(&mut self) {
        self.slot_encounter = [0; MAX_WEAPONS];
        self.other_encounter = 0;
        self.encounter_time = Fixed::ZERO;
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RunSummary {
    pub wave: u32,
    pub kills: u32,
    pub materials: i32,
    pub damage_dealt: Fixed,
    pub damage_taken: Fixed,
    pub level: u32,
    pub time: Fixed,
    pub victory: bool,
    pub clocked_out: bool,
    pub character: CharacterId,
    pub danger: u8,
    pub ending: EndingId,
    pub new_ending: bool,
    pub endings_unlocked: u8,
    pub score: u32,
    pub seed: u64,
    pub custom_seed: bool,
}

// Observed model fields require `Eq`; every member is an integer-backed `Fixed`.
impl Eq for RunSummary {}

#[derive(Clone)]
pub struct Sim {
    pub config: RunConfig,
    pub rng: Rng,
    pub time: Fixed,
    pub phase: Phase,
    pub wave: u32,
    pub wave_time: Fixed,
    pub wave_len: Fixed,
    pub player: Player,
    pub stats: Stats,
    pub weapons: Vec<WeaponInst>,
    pub items: Vec<ItemInst>,
    pub enemies: Vec<Enemy>,
    pub projectiles: Vec<Projectile>,
    pub pickups: Vec<Pickup>,
    pub hazards: Vec<Hazard>,
    pub choices: Vec<UpgradeChoice>,
    pub offers: Vec<Offer>,
    pub pending_levelups: u32,
    pub reroll_count: u32,
    /// Paid clearance boxes since the start of this wave or tower floor.
    pub(crate) clearance_draws: u8,
    pub kills: u32,
    pub damage_dealt: Fixed,
    pub damage_taken: Fixed,
    pub boss_uid: Option<u32>,
    /// Terminal outcome only. The incoming bout starts with no timecard.
    pub clocked_out: bool,
    pub spawn_accum: Fixed,
    /// Sub-step remainder of the spawn budget. `budget * dt` is below one Q24.8
    /// step at 60 Hz, so carrying the remainder keeps the spawn rate independent
    /// of the step size.
    pub(crate) spawn_frac: Fixed64,
    pub(crate) focus: Option<focus::Mark>,
    /// One weighted draw, held until its spawn points have accrued.
    pub(crate) next_spawn: Option<crate::data::EnemyId>,
    pub(crate) events: Vec<SimEvent>,
    contacts: Vec<Option<Contact>>,
    // Keep red damage audible even if the bounded event list fills, the
    // player heals, or a room transition resets the flawless counter.
    pub(crate) hp_hit_pending: bool,
    pub(crate) next_uid: u32,
    pub(crate) upgrade_bonus: [i32; STAT_COUNT],
    pub(crate) boss_pending: bool,
    pub(crate) early_meme_done: bool,
    pub(crate) undo_used: bool,
    pub(crate) free_reroll_used: bool,
    // --- meme round 2 state ---
    pub(crate) streak_time: Fixed,
    pub(crate) kill_stack: i32,
    pub(crate) hotfix_cd: Fixed,
    pub(crate) p0_timer: Fixed,
    pub(crate) deadlock_timer: Fixed,
    pub(crate) player_stun: Fixed,
    pub(crate) grace_timer: Fixed,
    pub(crate) idle_time: Fixed,
    pub(crate) resign_timer: Fixed,
    pub(crate) perm_damage: i32,
    pub(crate) charge_kills: i32,
    pub(crate) dropdb_done: bool,
    pub(crate) breakpoint_mask: u8,
    pub(crate) cardcheck_done: bool,
    pub(crate) accept_done: bool,
    pub(crate) vulnerable_uids: [u32; 8],
    pub(crate) vuln_n: usize,
    /// Out-of-run progression snapshot for this run (fixed-size, copyable).
    pub meta: MetaState,
    /// The snapshot as it stood when the run began: what the run opened up is
    /// the difference to `meta` at the end.
    pub(crate) meta_start: MetaState,
    /// What this run opened up, filled in by `settle_meta`.
    pub unlocks: Unlocks,
    pub(crate) meta_rng: Rng,
    pub(crate) wave_damage_taken: Fixed,
    pub(crate) spell_cd: [Fixed; MAX_ENEMIES],
    /// Number of revives consumed during this run (for ending evaluation).
    pub revives_used: u32,
    /// Set by the model while a camera beat plays: no damage, no spawns, no new boss attacks.
    pub cinematic: bool,
    // --- P0NIC 2.0 Execution Ring, Synergy AST, Tech Debt & Active Controls ---
    pub middlewares: [Option<MiddlewareInst>; MAX_WEAPONS],
    pub compiled_ring: [CompiledSlot; MAX_WEAPONS],
    pub ring_closed_loop: bool,
    pub ring_link_count: u8,
    pub loadout: Loadout,
    pub room_task: RoomTask,
    pub injuries: [Option<Injury>; 3],
    pub drill: Option<Rehearsal>,
    pub(crate) incoming: Option<(Fixed, Fixed)>,
    pub(crate) ring_triggered_mask: u8,
    pub ring_pulse: [Fixed; MAX_WEAPONS],
    pub(crate) ring_hot_cache: [Fixed; MAX_WEAPONS],
    pub(crate) ring_shock_ready: [Fixed; MAX_WEAPONS],
    pub(crate) ring_thermal_ready: [Fixed; MAX_WEAPONS],
    pub black_holes: [BlackHole; MAX_BLACK_HOLES],
    pub pointer_arcs: [PointerArc; MAX_POINTER_ARCS],
    pub pointer_arc_n: usize,
    pub(crate) pointer_arc_tick: Fixed,
    /// Bitmask of unlocked 3-piece Transformations (`TransformTag::bit`).
    pub transformations: u8,
    /// Item + weapon + middleware counts per `TransformTag`.
    pub tag_counts: [u8; crate::data::TransformTag::COUNT],
    pub(crate) agi_broadcast_timer: Fixed,
    pub(crate) cat_missile_cd: Fixed,
    pub(crate) alch_hit_counter: u8,
    pub(crate) alch_puddle_cd: Fixed,
    pub(crate) void_kill_counter: u8,
    pub(crate) overdrive_timer: Fixed,
    pub oom_fusions_count: u32,
    pub debt: TechDebtState,
    pub dash: DashState,
    pub active: ActiveState,
    pub(crate) last_hit_slot: u8,
    pub(crate) extra_shield_bonus: Fixed,
    /// Boss arena gimmicks, rotating occluded laser, KPI checkerboard, blackout & Debt Collector state.
    pub boss_arena: BossArenaState,
    /// Transient edge-detection flag for `ApprovalZone` entry chime (not checkpointed).
    pub(crate) was_in_approval_zone: bool,
    /// Transient warning tick bucket during `PieChartOverlord` gold-trap countdown (not checkpointed).
    pub(crate) pie_warn_tick_bucket: u8,
    /// Transient visual recoil beam flash (`0.45s`) when shattering a `MilkFrogKing` `FrogTotem`.
    pub frog_rebound_flash: Fixed,
    pub frog_rebound_origin: (Fixed, Fixed),
    /// Transient visual jam-bolt flash (`0.45s`) when smashing a `TheDeadline` `AlarmNode`.
    pub alarm_rebound_flash: Fixed,
    pub alarm_rebound_origin: (Fixed, Fixed),
    /// Smoothly ratcheted visual safe-sector span for `PieChartOverlord` dividers (not checkpointed).
    pub pie_visual_safe_span_deg: Fixed,
    /// Synced from camera rig: enables 3D On-Site sniper bonus (+30% range, +1 pierce) & 3x Boss antenna stagger.
    pub in_third_person: bool,
    /// Synced 3D over-the-shoulder forward heading in world radians (`atan2(dy, dx)`).
    pub cam_yaw_rad: Fixed,
    /// Brief enemy-bullet slow buffer (`0.35s`) when toggling 2D ⇄ 3D mid-combat so perspective transitions stay fair.
    pub cam_shift_slow: Fixed,
    /// Classic 20-Wave Arena vs seamless Tower of Crunch dungeon.
    pub mode: RunMode,
    /// 128-slot 3D destructible props, 32-slot elemental surfaces, and 16-slot glowing pedestals.
    pub world_props: WorldPropsState,
    pub(crate) traversal: terrain::Traversal,
    routes: Box<navigation::Routes>,
    /// Fixed zero-alloc Tower of Crunch floor grid & room state.
    pub tower: TowerState,
    /// Classic 20-Wave Arena next-wave 3-choice Route Fork state.
    pub route_fork: RouteForkState,
    /// True when playing the hero's rule-rewriting Tainted (`里世界`) form.
    pub tainted: bool,
    pub(crate) tainted_glitch_epoch: u32,
    pub(crate) tainted_cycle_timer: Fixed,
    /// Blueprint PM (`里·拼装产品经理`) fragment accumulator (`0..4`, forges T4 gear at 4).
    pub blueprint_frags: u8,
    /// True when this run is a Daily Tower fixed-seed challenge.
    pub daily_run: bool,
    /// UTC day of the challenge, retained across midnight and restarts.
    pub(crate) daily_started_on: Option<u32>,
    /// True when launched with an explicit player-selected or shared seed
    /// (uses uniform cross-save RNG & item/weapon pools).
    pub custom_seed: bool,
    /// Zero-alloc 6-Ring per-slot damage & encounter DPS telemetry ledger.
    pub damage_ledger: SlotDamageLedger,
    /// Zero-alloc 3D companion recruited from `PropKind::InternDesk` in Tower mode.
    pub intern: InternAlly,
    /// Transient per-tick flag: true while player actively steers aim
    /// (`AimInput::Steer` / `AimInput::Direction`), enabling touch Shopkeeper robbery.
    pub(crate) explicit_aim_shot: bool,
    /// Transient per-shop anti-arbitrage counters (reset on entering a new shop; zeroed on load).
    pub shop_refactors_used: u8,
    pub shop_fresh_debt: u8,
    pub shop_overdraft_rerolls: u8,
    /// Armed when clearing every 2nd room at Red-Hot debt (`>= 70%`), deferred until
    /// entering the next uncleared combat room so Code Auditor never ambushes on room clear.
    pub(crate) pending_code_auditor: bool,
    /// Toggleable KPI Heat Protocol modifier bitmask (forced NONE on Daily runs).
    pub kpi_protocol: KpiProtocol,
    /// Opt-in Tower Work Order choice encounter state for the current floor.
    pub work_order: WorkOrderState,
    /// Floors cleared during Endless Overtime laps (`lap >= 1`).
    pub endless_floors_cleared: u8,
    /// True once the player elected Endless Overtime after initial victory (prevents double settlement).
    pub endless_continued: bool,
    /// Zero-save-pollution 6-Ring Staging Sandbox state (never checkpointed).
    pub sandbox: SandboxState,
    /// Peak encounter DPS observed across completed encounters in this run (for `best_peak_dps`).
    pub(crate) peak_encounter_dps: u32,
    feats: feats::RunFeats,
}

impl Sim {
    /// Current phase (0-based) of the live boss, for the HUD.
    pub fn boss_phase(&self) -> u8 {
        self.enemies
            .iter()
            .find(|e| e.kind.def().boss)
            .map(|e| e.phase)
            .unwrap_or(0)
    }

    /// Number of phases the live boss has (0 when no boss).
    pub fn boss_phases(&self) -> u8 {
        if self.enemies.iter().any(|e| e.kind.def().boss) {
            3
        } else {
            0
        }
    }

    pub fn new(config: RunConfig) -> Self {
        let mut sim = Sim {
            config,
            rng: Rng::new(config.seed),
            time: Fixed::ZERO,
            phase: Phase::Arena,
            wave: 1,
            wave_time: Fixed::ZERO,
            wave_len: WAVES[0].duration,
            player: Player {
                x: ARENA_W * Fixed::HALF,
                y: ARENA_H * Fixed::HALF,
                vx: Fixed::ZERO,
                vy: Fixed::ZERO,
                facing: Fixed::ZERO,
                hp: Fixed::ONE,
                max_hp: Fixed::ONE,
                shield: Fixed::from_int(10),
                max_shield: Fixed::from_int(20),
                real_hp_lost_wave: Fixed::ZERO,
                radius: PLAYER_RADIUS,
                invuln: Fixed::ZERO,
                hurt_flash: Fixed::ZERO,
                alive: true,
                revives: 0,
                level: 1,
                xp: 0,
                xp_next: xp_for_level(1),
                materials: 0,
                pickup_range: BASE_PICKUP,
                walk_cycle: Fixed::ZERO,
            },
            stats: Stats::zero(),
            weapons: Vec::with_capacity(MAX_WEAPONS),
            items: Vec::new(),
            enemies: Vec::with_capacity(MAX_ENEMIES),
            projectiles: Vec::with_capacity(MAX_PROJECTILES),
            pickups: Vec::with_capacity(MAX_PICKUPS),
            hazards: Vec::with_capacity(MAX_HAZARDS),
            choices: Vec::with_capacity(4),
            offers: Vec::with_capacity(4),
            pending_levelups: 0,
            reroll_count: 0,
            clearance_draws: 0,
            kills: 0,
            damage_dealt: Fixed::ZERO,
            damage_taken: Fixed::ZERO,
            boss_uid: None,
            clocked_out: false,
            spawn_accum: Fixed::ZERO,
            spawn_frac: Fixed64::ZERO,
            focus: None,
            next_spawn: None,
            events: Vec::with_capacity(MAX_EVENTS),
            contacts: Vec::with_capacity(MAX_EVENTS),
            hp_hit_pending: false,
            next_uid: 1,
            upgrade_bonus: [0; STAT_COUNT],
            boss_pending: WAVES[0].boss.is_some(),
            early_meme_done: false,
            undo_used: false,
            free_reroll_used: false,
            streak_time: Fixed::ZERO,
            kill_stack: 0,
            hotfix_cd: Fixed::ZERO,
            p0_timer: Fixed::ZERO,
            deadlock_timer: Fixed::ZERO,
            player_stun: Fixed::ZERO,
            grace_timer: Fixed::ZERO,
            idle_time: Fixed::ZERO,
            resign_timer: Fixed::ZERO,
            perm_damage: 0,
            charge_kills: 0,
            dropdb_done: false,
            breakpoint_mask: 0,
            cardcheck_done: false,
            accept_done: false,
            vulnerable_uids: [0; 8],
            vuln_n: 0,
            meta: MetaState::default(),
            meta_start: MetaState::default(),
            unlocks: Unlocks::default(),
            meta_rng: Rng::new(config.seed),
            wave_damage_taken: Fixed::ZERO,
            spell_cd: [Fixed::ZERO; MAX_ENEMIES],
            revives_used: 0,
            cinematic: false,
            middlewares: [None; MAX_WEAPONS],
            compiled_ring: [CompiledSlot::default(); MAX_WEAPONS],
            ring_closed_loop: false,
            ring_link_count: 0,
            loadout: Loadout::default(),
            room_task: RoomTask::default(),
            injuries: [None; 3],
            drill: None,
            incoming: None,
            ring_triggered_mask: 0,
            ring_pulse: [Fixed::ZERO; MAX_WEAPONS],
            ring_hot_cache: [Fixed::ZERO; MAX_WEAPONS],
            ring_shock_ready: [Fixed::ZERO; MAX_WEAPONS],
            ring_thermal_ready: [Fixed::ZERO; MAX_WEAPONS],
            black_holes: [BlackHole::default(); MAX_BLACK_HOLES],
            pointer_arcs: [PointerArc::default(); MAX_POINTER_ARCS],
            pointer_arc_n: 0,
            pointer_arc_tick: Fixed::ZERO,
            transformations: 0,
            tag_counts: [0; crate::data::TransformTag::COUNT],
            agi_broadcast_timer: Fixed::ZERO,
            cat_missile_cd: Fixed::ZERO,
            alch_hit_counter: 0,
            alch_puddle_cd: Fixed::ZERO,
            void_kill_counter: 0,
            overdrive_timer: Fixed::ZERO,
            oom_fusions_count: 0,
            debt: TechDebtState::default(),
            dash: DashState::default(),
            active: ActiveState::default(),
            last_hit_slot: NO_RING_SLOT,
            extra_shield_bonus: Fixed::ZERO,
            boss_arena: BossArenaState::default(),
            was_in_approval_zone: false,
            pie_warn_tick_bucket: 0,
            frog_rebound_flash: Fixed::ZERO,
            frog_rebound_origin: (Fixed::ZERO, Fixed::ZERO),
            alarm_rebound_flash: Fixed::ZERO,
            alarm_rebound_origin: (Fixed::ZERO, Fixed::ZERO),
            pie_visual_safe_span_deg: Fixed::from_int(120),
            in_third_person: false,
            cam_yaw_rad: Fixed::PI * Fixed::HALF,
            cam_shift_slow: Fixed::ZERO,
            mode: RunMode::Classic,
            world_props: WorldPropsState::default(),
            tower: TowerState::default(),
            route_fork: RouteForkState::default(),
            tainted: false,
            traversal: Default::default(),
            routes: Default::default(),
            tainted_glitch_epoch: 0,
            tainted_cycle_timer: Fixed::ZERO,
            blueprint_frags: 0,
            daily_run: false,
            daily_started_on: None,
            custom_seed: false,
            damage_ledger: SlotDamageLedger::default(),
            intern: InternAlly::default(),
            explicit_aim_shot: false,
            shop_refactors_used: 0,
            shop_fresh_debt: 0,
            shop_overdraft_rerolls: 0,
            pending_code_auditor: false,
            kpi_protocol: KpiProtocol::NONE,
            work_order: WorkOrderState::default(),
            endless_floors_cleared: 0,
            endless_continued: false,
            sandbox: SandboxState::default(),
            peak_encounter_dps: 0,
            feats: feats::RunFeats::default(),
        };
        sim.recompute_stats();
        sim.player.hp = sim.player.max_hp;
        sim.player.shield = Fixed::ZERO;
        sim.grant_weapon(config.weapon, 1);
        sim.emit(SimEvent::WaveStarted { wave: 1 });
        sim
    }

    /// Create a run explicitly configured for either `RunMode::Classic` or `RunMode::Tower`.
    pub fn new_with_mode(config: RunConfig, mode: RunMode) -> Self {
        Self::new_with_options(config, mode, false)
    }

    /// Build a daily run from a single captured UTC date.
    /// Sets `daily_run` and seeds `meta_rng` BEFORE generating 1F so all
    /// profiles get identical layouts and pedestal/shop pools.
    pub fn new_daily(day: u32) -> Self {
        let spec = daily_challenge_spec(day);
        let mut sim = Self::new(RunConfig {
            character: spec.character,
            weapon: spec.weapon,
            danger: spec.danger,
            seed: spec.seed,
        });
        sim.mode = RunMode::Tower;
        sim.tainted = spec.tainted;
        sim.daily_run = true;
        sim.daily_started_on = Some(day);
        sim.meta_rng = Rng::new(spec.seed ^ 0x5EED_C0DE_504E_4943);
        sim.enter_tower_floor(1, 0);
        if spec.tainted {
            sim.recompute_stats();
            sim.apply_tainted_run_start();
        }
        sim
    }

    /// Create a run with explicit `RunMode` and `tainted` (`里世界`) flag.
    pub fn new_with_options(config: RunConfig, mode: RunMode, tainted: bool) -> Self {
        Self::new_with_seeded(config, mode, tainted, false)
    }

    /// Create a run with explicit `RunMode`, `tainted`, and deterministic
    /// `custom_seed` flag (when `true`, `meta_rng` and pools are isolated
    /// from personal meta progress BEFORE generating 1F).
    pub fn new_with_seeded(
        config: RunConfig,
        mode: RunMode,
        tainted: bool,
        custom_seed: bool,
    ) -> Self {
        let mut sim = Self::new(config);
        sim.mode = mode;
        sim.tainted = tainted;
        sim.custom_seed = custom_seed;
        if custom_seed {
            sim.meta_rng = Rng::new(config.seed ^ 0x5EED_C0DE_504E_4943);
        }
        match mode {
            RunMode::Tower => sim.enter_tower_floor(1, 0),
            RunMode::BossRush => sim.init_boss_rush(),
            RunMode::Classic => sim.spawn_classic_wave_props(),
        }
        if tainted {
            sim.recompute_stats();
            sim.apply_tainted_run_start();
        }
        sim
    }

    /// Configure a 6-round curated Boss Rush ("终极述职答辩"): generous
    /// starter kit (materials, bonus T2 weapon, T3 middleware, active artifact,
    /// full blue shield) on the Executive War Room floorplan.
    fn init_boss_rush(&mut self) {
        self.player.materials = self.player.materials.saturating_add(220);
        self.add_shield(Fixed::from_int(20));
        let starters = self.config.character.def().start_weapons;
        let extra_w = starters
            .iter()
            .copied()
            .find(|&w| w != self.config.weapon)
            .unwrap_or(self.config.weapon);
        let _ = self.grant_weapon(extra_w, 2);
        let mw_idx = self.rng.below(crate::data::MiddlewareId::COUNT as u32) as usize;
        let _ = self.grant_middleware(crate::data::MiddlewareId::ALL[mw_idx], 3);
        let arts = [
            crate::data::ActiveArtifactId::CtrlZDice,
            crate::data::ActiveArtifactId::GitRevertHourglass,
            crate::data::ActiveArtifactId::VoidProjector,
        ];
        let art = arts[self.rng.below(arts.len() as u32) as usize];
        self.equip_active_artifact(art);
        self.wave = 1;
        self.wave_time = Fixed::ZERO;
        self.wave_len = Fixed::from_int(75);
        self.boss_pending = true;
        self.dress_classic_office_campus(true);
    }

    pub fn step(&mut self, dt: Fixed, input: MoveInput) {
        self.step_with_focus(dt, input, AimInput::Free);
    }

    pub(crate) fn step_with_focus(&mut self, dt: Fixed, input: MoveInput, aim: AimInput) {
        if dt <= Fixed::ZERO {
            return;
        }
        let dt = dt.min(Fixed::from_ratio(1, 10));
        if self.phase != Phase::Arena {
            return;
        }
        self.time += dt;
        if !self.cinematic {
            self.wave_time += dt;
            if !self.tower.active
                || self.tower.active_combat_room.is_some()
                || !self.enemies.is_empty()
            {
                self.damage_ledger.encounter_time += dt;
            }
        }
        self.explicit_aim_shot = matches!(aim, AimInput::Steer(_) | AimInput::Direction(_));
        if self.cam_shift_slow > Fixed::ZERO {
            self.cam_shift_slow = (self.cam_shift_slow - dt).max(Fixed::ZERO);
        }
        // Just Dodge micro-hitstop or 2D<->3D camera shift slows enemies & enemy bullets
        // while player keeps full responsiveness.
        let enemy_dt = if self.active.hitstop_timer > Fixed::ZERO {
            dt * Fixed::from_ratio(15, 100)
        } else if self.cam_shift_slow > Fixed::ZERO {
            dt * Fixed::from_ratio(45, 100)
        } else {
            dt
        };
        self.tick_flight(dt);
        self.update_player(dt, input);
        self.flashover();
        self.update_world_props(dt);
        self.update_tower(dt);
        self.update_tainted(dt);
        self.update_active(dt);
        self.update_intern(dt);
        // Don't spend a charged shot while a camera beat protects both sides.
        if !self.cinematic || self.boss_uid.is_none() {
            self.update_synergy(dt);
            self.meme_tick(dt);
            self.update_weapons(dt, aim);
        }
        self.update_projectiles(dt, aim);
        self.update_enemies(enemy_dt);
        self.update_boss_arena(enemy_dt);
        self.update_hazards(enemy_dt);
        if !self.sandbox.active {
            self.schedule_field(dt);
        }
        self.update_pickups(dt);
        if !self.tower.active && !self.sandbox.active {
            self.update_spawner(enemy_dt);
        }
        if self.sandbox.active {
            self.tick_sandbox();
        }
        // On-kill explosions can freeze a branch on the last tick of the
        // window. Resolve the gate only after all damage for this tick.
        self.reap_enemies();
        // Sweep enemy shots marked expired by post-projectile `hurt_relief_push`
        // (contact / boss-arena / hazard / field hits after `update_projectiles`).
        self.projectiles.retain(|p| p.life > Fixed::ZERO);
        if self.boss_arena.merge_split_done && !self.cinematic {
            self.sync_branches(dt);
        }
        if self.focus.is_some() && self.focus_spot().is_none() {
            self.focus = None;
        }
        if !self.sandbox.active {
            self.update_route_fork(dt);
        }
        self.check_player_death();
        let boss_rush_done = self.mode == RunMode::BossRush
            && !self.boss_pending
            && self.wave_time >= Fixed::from_int(2)
            && self.enemies.iter().all(|e| !e.alive || !e.kind.def().boss)
            && !self
                .hazards
                .iter()
                .any(|h| matches!(h.kind, pickups::HazardKind::Spawn(k, _) if k.def().boss));
        if self.phase == Phase::Arena
            && !self.cinematic
            && !self.tower.active
            && !self.sandbox.active
            && (self.clocked_out || self.wave_time >= self.wave_len || boss_rush_done)
        {
            self.end_wave();
        }
    }

    pub fn drain_events(&mut self) -> std::vec::Drain<'_, SimEvent> {
        self.hp_hit_pending = false;
        self.contacts.clear();
        self.events.drain(..)
    }

    pub(crate) fn drain_with_contacts(
        &mut self,
    ) -> impl Iterator<Item = (SimEvent, Option<Contact>)> + '_ {
        self.hp_hit_pending = false;
        self.events
            .drain(..)
            .zip(self.contacts.drain(..).chain(std::iter::repeat(None)))
    }

    fn emit_contact(&mut self, event: SimEvent, contact: Contact) {
        if self.events.len() < MAX_EVENTS {
            // Only a prefix ending at the most recent contact needs storage.
            self.contacts.resize(self.events.len(), None);
            self.contacts.push(Some(contact));
        }
        self.emit(event);
    }

    pub fn stat(&self, stat: Stat) -> i32 {
        let mut v = self.stats.values[stat as usize];
        if self.overdrive_timer > Fixed::ZERO {
            match stat {
                Stat::AttackSpeed => v += 35,
                Stat::Speed => v += 20,
                _ => {}
            }
        }
        v
    }

    pub fn wave_time_left(&self) -> Fixed {
        (self.wave_len - self.wave_time).max(Fixed::ZERO)
    }

    /// Determine which of the 8 narrative endings this run earned.
    pub fn evaluate_ending(&self) -> EndingId {
        if self.phase == Phase::Victory {
            let has_item = |id: ItemId| self.items.iter().any(|it| it.def == id);
            if has_item(ItemId::DropDb)
                || has_item(ItemId::ShitMountain)
                || (self.tower.active && self.tower.prod_b2_defeated)
            {
                return EndingId::DropDbEscape;
            }
            if self.tower.active && self.tower.nasdaq_5f_defeated {
                return EndingId::HostileTakeover;
            }
            if (self.tower.active && (self.tower.lap >= 1 || self.tower.void_404_defeated))
                || self.debt.collectors_defeated >= 1
            {
                return EndingId::InfiniteLap;
            }
            if self.tower.active
                && self.tower.floor == 4
                && self.debt_history_complete()
                && self.peak_debt() < 30
            {
                return EndingId::ZenSlacker;
            }
            if self.config.danger >= 3 {
                return EndingId::HostileTakeover;
            }
            let high_hp = self.player.max_hp > Fixed::ZERO
                && self.player.hp * Fixed::from_int(10) >= self.player.max_hp * Fixed::from_int(9);
            if !self.tower.active
                && (has_item(ItemId::Slacking)
                    || has_item(ItemId::LieFlat)
                    || has_item(ItemId::MentalResign)
                    || (high_hp && self.revives_used == 0))
            {
                return EndingId::ZenSlacker;
            }
            EndingId::OvertimeLegend
        } else if self.debt.pct >= 100 || self.debt.collector_active {
            EndingId::AssetForfeiture
        } else if self.wave >= 15 {
            EndingId::FinalBossFall
        } else {
            EndingId::PromotedToCustomer
        }
    }

    /// Canonical run score shared between `MetaState` history and `RunSummary` receipts.
    pub fn run_score(&self) -> u32 {
        let base = self
            .kills
            .saturating_mul(10)
            .saturating_add(self.wave.saturating_mul(120))
            .saturating_add(if self.tower.active {
                u32::from(self.tower.floor) * 350 + u32::from(self.tower.lap) * 1_200
            } else {
                0
            })
            .saturating_add(if self.phase == Phase::Victory {
                2_500
            } else {
                0
            })
            .saturating_add(if self.daily_run { 500 } else { 0 });
        let mult = u64::from(self.kpi_protocol.score_mult_pct());
        ((u64::from(base) * mult) / 100).min(u64::from(u32::MAX)) as u32
    }

    pub fn summary(&self) -> RunSummary {
        let ending = self.evaluate_ending();
        let new_ending = !self.meta_start.has_ending(ending);
        let endings_unlocked = (self.meta.endings | (1u64 << ending.bit())).count_ones() as u8;
        RunSummary {
            wave: self.wave,
            kills: self.kills,
            materials: self.player.materials,
            damage_dealt: self.damage_dealt,
            damage_taken: self.damage_taken,
            level: self.player.level,
            time: self.time,
            victory: self.phase == Phase::Victory,
            clocked_out: self.clocked_out && self.phase == Phase::Victory,
            character: self.config.character,
            danger: self.config.danger,
            ending,
            new_ending,
            endings_unlocked,
            score: self.run_score(),
            seed: self.config.seed,
            custom_seed: self.custom_seed,
        }
    }

    // ---- shared helpers -------------------------------------------------

    pub(crate) fn emit(&mut self, e: SimEvent) {
        self.feats.observe(&e);
        if self.events.len() < MAX_EVENTS {
            self.events.push(e);
        }
    }

    pub(crate) fn danger(&self) -> Fixed {
        Fixed::from_int(self.config.danger.min(5) as i32)
    }

    pub(crate) fn wave_def(&self) -> &'static crate::data::WaveDef {
        let idx = (self.wave.saturating_sub(1) as usize).min(WAVES.len() - 1);
        &WAVES[idx]
    }

    pub(crate) fn count_effect(&self, e: ItemEffect) -> usize {
        self.items
            .iter()
            .filter(|it| it.def.def().effects.contains(&e))
            .count()
    }

    pub(crate) fn has_effect(&self, e: ItemEffect) -> bool {
        self.count_effect(e) > 0
    }

    pub(crate) fn recompute_stats(&mut self) {
        let cdef = self.config.character.def();
        let trait_bonus = cdef.trait_id.bonus();
        let old_max = self.player.max_hp;
        let architect = self.tainted_kind() == Some(TaintedKind::MinimalistArchitect);
        for i in 0..STAT_COUNT {
            let stat = Stat::ALL[i];
            let mut v = stat.meta().base + cdef.stats[i] + trait_bonus[i] + self.upgrade_bonus[i];
            let mut item_sum = 0i32;
            for it in &self.items {
                let tier_idx = (it.tier.saturating_sub(1) as usize).min(3);
                for spec in it.def.def().effects {
                    if let EffectSpec::StatAdd(s, mods) = spec
                        && *s as usize == i
                    {
                        item_sum += mods[tier_idx];
                    }
                }
            }
            if architect && item_sum > 0 {
                item_sum = item_sum * 135 / 100;
            }
            v += item_sum;
            self.stats.values[i] = clamp_stat(stat, v);
        }
        match self.tainted_kind() {
            Some(TaintedKind::LeverageBroker) => {
                let tens = i32::from(self.debt.pct / 10);
                let di = Stat::Damage as usize;
                let ci = Stat::CritChance as usize;
                self.stats.values[di] = clamp_stat(Stat::Damage, self.stats.values[di] + tens * 12);
                self.stats.values[ci] =
                    clamp_stat(Stat::CritChance, self.stats.values[ci] + tens * 5);
            }
            Some(TaintedKind::BountySniper) => {
                let ci = Stat::CritChance as usize;
                let ri = Stat::Range as usize;
                self.stats.values[ci] = clamp_stat(Stat::CritChance, self.stats.values[ci] + 25);
                self.stats.values[ri] = clamp_stat(Stat::Range, self.stats.values[ri] + 35);
            }
            Some(TaintedKind::ZenAscetic) => {
                let di = Stat::Damage as usize;
                self.stats.values[di] = clamp_stat(Stat::Damage, self.stats.values[di] + 35);
            }
            Some(TaintedKind::MidnightCrawler) => {
                let si = Stat::Speed as usize;
                let dgi = Stat::Dodge as usize;
                self.stats.values[si] = clamp_stat(Stat::Speed, self.stats.values[si] + 30);
                self.stats.values[dgi] = clamp_stat(Stat::Dodge, self.stats.values[dgi] + 15);
            }
            _ => {}
        }
        // 内卷: attack speed climbs with the wave count.
        if self.has_effect(ItemEffect::Involution) {
            let i = Stat::AttackSpeed as usize;
            let v = self.stats.values[i] + self.wave as i32 * 2;
            self.stats.values[i] = clamp_stat(Stat::AttackSpeed, v);
        }
        let mut new_max = Fixed::from_int(self.stat(Stat::MaxHp));
        if self.tainted_kind() == Some(TaintedKind::ZeroMarginIntern) {
            new_max = Fixed::ONE;
        } else if self.tainted_kind() == Some(TaintedKind::UnpaidClone) {
            new_max = (new_max * Fixed::from_ratio(75, 100)).max(Fixed::ONE);
        }
        if self.kpi_protocol.has(KpiProtocol::GLASS_KPI) {
            new_max = (new_max * Fixed::from_ratio(75, 100)).max(Fixed::ONE);
        }
        self.player.max_hp = new_max;
        if new_max > old_max {
            self.player.hp += new_max - old_max;
        }
        self.player.hp = self.player.hp.min(new_max);
        let armor_shield = Fixed::from_int(self.stat(Stat::Armor).max(0) * 2);
        let new_max_shield =
            (Fixed::from_int(20) + armor_shield + self.extra_shield_bonus).max(Fixed::from_int(10));
        self.player.max_shield = new_max_shield;
        self.player.shield = self.player.shield.min(new_max_shield);
        let mut pickup = BASE_PICKUP + Fixed::from_int(self.stat(Stat::Range));
        if self.has_effect(ItemEffect::Magnet) {
            pickup = pickup * Fixed::from_ratio(9, 5);
        }
        self.player.pickup_range = pickup;
        self.feats
            .scores
            .high(RunStat::Armor, self.stat(Stat::Armor).max(0) as u32);
        self.feats
            .scores
            .high(RunStat::CritRate, self.crit_percent());
        self.compile_ring();
    }

    /// Grant a weapon, auto-merging identical id+tier up to tier IV.
    /// Returns false only when the 6-slot Execution Ring is full and no merge is possible.
    pub(crate) fn grant_weapon(&mut self, id: WeaponId, mut tier: u8) -> bool {
        self.normalize_ring_slots();
        let mut merged_total = 0u64;
        let mut merged_enc = 0u64;
        loop {
            if let Some(pos) = self
                .weapons
                .iter()
                .position(|w| w.def == id && w.tier == tier)
            {
                if tier >= 4 {
                    if self.ring_used() < MAX_WEAPONS {
                        let dst = self.push_weapon(id, tier);
                        self.damage_ledger.fold_into(dst, merged_total, merged_enc);
                        return true;
                    }
                    // Unreachable in practice because a prior merge freed a slot,
                    // but keep ledger conserved if full at T4.
                    self.damage_ledger
                        .fold_into(MAX_WEAPONS, merged_total, merged_enc);
                    return false;
                }
                let old_slot = usize::from(self.weapons[pos].ring_slot);
                let (t, e) = self.damage_ledger.take_slot(old_slot);
                merged_total = merged_total.saturating_add(t);
                merged_enc = merged_enc.saturating_add(e);
                self.weapons.swap_remove(pos);
                tier += 1;
                self.emit(SimEvent::WeaponMerged { weapon: id, tier });
                continue;
            }
            if self.ring_used() < MAX_WEAPONS {
                let dst = self.push_weapon(id, tier);
                self.damage_ledger.fold_into(dst, merged_total, merged_enc);
                return true;
            }
            self.damage_ledger
                .fold_into(MAX_WEAPONS, merged_total, merged_enc);
            return false;
        }
    }

    fn push_weapon(&mut self, id: WeaponId, tier: u8) -> usize {
        // A same-slot auto-merge of the starter is still a single weapon.
        self.feats.changed_weapon |= !self.weapons.is_empty() || id != self.config.weapon;
        let slot = self
            .first_free_ring_slot()
            .unwrap_or(self.weapons.len().min(MAX_WEAPONS - 1));
        self.weapons.push(WeaponInst {
            def: id,
            tier,
            ring_slot: slot as u8,
            cooldown: Fixed::ZERO,
            cooldown_total: id.def().cooldown[(tier.saturating_sub(1) as usize).min(3)],
            aim: Fixed::ZERO,
            swing: Fixed::ZERO,
            swing_dir: Fixed::ONE,
            idle_angle: Fixed::from_int(slot as i32) * (Fixed::PI * 2 / MAX_WEAPONS as i32),
        });
        self.meta.record_weapon(id, tier);
        self.compile_ring();
        slot
    }

    /// Atomically upgrade one random `< T4` weapon on the 6-Ring by `+1` tier,
    /// updating `cooldown_total`, cascading any same-(id, tier) merges while
    /// folding `SlotDamageLedger`, updating `meta`/`RunStat::Merged`, and
    /// recompiling the ring. Returns `false` when all ring weapons are already T4
    /// (or no weapons exist) so callers can apply the `+12%` damage fallback.
    pub(crate) fn upgrade_ring_weapon_in_place(&mut self) -> bool {
        self.normalize_ring_slots();
        let mut eligible = [0usize; MAX_WEAPONS];
        let mut n = 0usize;
        for (i, w) in self.weapons.iter().enumerate() {
            if w.tier < 4 && n < eligible.len() {
                eligible[n] = i;
                n += 1;
            }
        }
        if n == 0 {
            return false;
        }
        let mut idx = eligible[self.rng.below(n as u32) as usize];
        let def = self.weapons[idx].def;
        let mut tier = (self.weapons[idx].tier + 1).min(4);
        self.weapons[idx].tier = tier;
        self.weapons[idx].cooldown_total =
            def.def().cooldown[(tier.saturating_sub(1) as usize).min(3)];
        self.meta.record_weapon(def, tier);
        self.emit(SimEvent::WeaponMerged { weapon: def, tier });

        // Cascade any same-(def, tier) merge into `idx` while conserving SlotDamageLedger.
        while tier < 4 {
            let Some(other) = self
                .weapons
                .iter()
                .enumerate()
                .position(|(i, w)| i != idx && w.def == def && w.tier == tier)
            else {
                break;
            };
            let other_slot = usize::from(self.weapons[other].ring_slot);
            let keep_slot = usize::from(self.weapons[idx].ring_slot);
            let (t, e) = self.damage_ledger.take_slot(other_slot);
            self.damage_ledger.fold_into(keep_slot, t, e);
            let last = self.weapons.len() - 1;
            self.weapons.swap_remove(other);
            if idx == last {
                idx = other;
            }
            tier = (tier + 1).min(4);
            self.weapons[idx].tier = tier;
            self.weapons[idx].cooldown_total =
                def.def().cooldown[(tier.saturating_sub(1) as usize).min(3)];
            self.meta.record_weapon(def, tier);
            self.emit(SimEvent::WeaponMerged { weapon: def, tier });
        }
        self.compile_ring();
        true
    }

    /// Tick the active 3D `InternAlly` companion: follows `48u` beside the hero
    /// with wall sliding (teleporting across rooms or `> 260u`) and fires support
    /// bolts tagged `NO_RING_SLOT` so Shopkeeper robbery and 6-Ring attribution
    /// stay cleanly isolated.
    pub(crate) fn update_intern(&mut self, dt: Fixed) {
        if !self.tower.active || self.cinematic || !self.intern.active {
            return;
        }
        self.intern.hurt_cd = (self.intern.hurt_cd - dt).max(Fixed::ZERO);
        self.intern.shoot_cd = (self.intern.shoot_cd - dt).max(Fixed::ZERO);

        let (px, py) = (self.player.x, self.player.y);
        let ally_r = Fixed::from_int(14);
        let d_hero = dist(self.intern.x, self.intern.y, px, py);
        let same_room =
            self.tower.room_at(self.intern.x, self.intern.y) == self.tower.room_at(px, py);
        if d_hero > Fixed::from_int(260) || !same_room {
            let (sx, sy) = self.safe_floor_near(px, py, ally_r, Mobility::Ground, false);
            self.intern.x = sx;
            self.intern.y = sy;
            self.intern.vx = Fixed::ZERO;
            self.intern.vy = Fixed::ZERO;
        } else {
            let side_ang = self.player.facing + Fixed::from_ratio(12, 10);
            let tx = px - Fixed::cos_rad(side_ang) * Fixed::from_int(48);
            let ty = py - Fixed::sin_rad(side_ang) * Fixed::from_int(48);
            let td = dist(self.intern.x, self.intern.y, tx, ty);
            if td > Fixed::from_int(10) {
                let speed = Fixed::from_int(215);
                let step = (speed * dt).min(td);
                let vx = (tx - self.intern.x) / td * speed;
                let vy = (ty - self.intern.y) / td * speed;
                let nx = self.intern.x + (tx - self.intern.x) / td * step;
                let ny = self.intern.y + (ty - self.intern.y) / td * step;
                if self.tower.fits(nx, ny, ally_r, Mobility::Ground) {
                    self.intern.x = nx;
                    self.intern.y = ny;
                } else if self.tower.fits(nx, self.intern.y, ally_r, Mobility::Ground) {
                    self.intern.x = nx;
                } else if self.tower.fits(self.intern.x, ny, ally_r, Mobility::Ground) {
                    self.intern.y = ny;
                }
                self.intern.vx = vx;
                self.intern.vy = vy;
                self.intern.facing = Fixed::atan2(vy, vx);
            } else {
                self.intern.vx = Fixed::ZERO;
                self.intern.vy = Fixed::ZERO;
            }
        }

        // Fire support bolts at nearest visible live enemy within 360u.
        if self.intern.shoot_cd <= Fixed::ZERO && self.projectiles.len() < MAX_PROJECTILES {
            let (ix, iy) = (self.intern.x, self.intern.y);
            let mut target: Option<(Fixed, Fixed)> = None;
            let mut best_d = Fixed::from_int(360);
            for e in &self.enemies {
                if !e.alive || e.state == AiState::Spawning || !self.tower.live_at(e.x, e.y) {
                    continue;
                }
                let d = dist(ix, iy, e.x, e.y);
                if d < best_d && self.tower.shot_path_clear(ix, iy, e.x, e.y) {
                    best_d = d;
                    target = Some((e.x, e.y));
                }
            }
            if let Some((tx, ty)) = target {
                let aim = Fixed::atan2(ty - iy, tx - ix);
                self.intern.facing = aim;
                let speed = Fixed::from_int(460);
                let dmg = Fixed::from_int(
                    10 + i32::from(self.intern.level) * 5 + i32::from(self.tower.floor) * 2,
                );
                self.projectiles.push(Projectile {
                    x: ix,
                    y: iy,
                    vx: Fixed::cos_rad(aim) * speed,
                    vy: Fixed::sin_rad(aim) * speed,
                    radius: Fixed::from_int(5),
                    damage: dmg,
                    crit: false,
                    pierce_left: 0,
                    life: Fixed::from_ratio(9, 10),
                    from_player: true,
                    weapon: Some(WeaponId::ShortArrow),
                    style: ProjStyle::Bolt,
                    explosion: Fixed::ZERO,
                    burn: Fixed::ZERO,
                    chill: Fixed::ZERO,
                    chain: 0,
                    last_hit: 0,
                    hit_count: 0,
                    len: Fixed::from_int(14),
                    path: Default::default(),
                    path_n: 0,
                    accel: Fixed::ZERO,
                    sway: Fixed::ZERO,
                    delay: Fixed::ZERO,
                    ast: Default::default(),
                    slot: NO_RING_SLOT,
                    recurse_depth: 0,
                    bounce_left: 0,
                    orbit_timer: Fixed::ZERO,
                    orbit_angle: Fixed::ZERO,
                });
                self.intern.shoot_cd = intern_fire_cd(self.intern.level);
            }
        }
    }

    /// Damage the 3D `InternAlly` companion cleanly (never deducts player HP and
    /// never consumes enemy bullets).
    pub(crate) fn hurt_intern(&mut self, amount: Fixed) {
        if !self.intern.active || self.intern.hurt_cd > Fixed::ZERO || self.cinematic {
            return;
        }
        let dmg = amount.max(Fixed::ONE);
        self.intern.hp = (self.intern.hp - dmg).max(Fixed::ZERO);
        self.intern.hurt_cd = Fixed::from_ratio(6, 10);
        if self.intern.hp <= Fixed::ZERO {
            let (ix, iy, lv) = (self.intern.x, self.intern.y, self.intern.level);
            self.intern.active = false;
            self.emit(SimEvent::InternEvent {
                kind: InternEventKind::Resigned,
                x: ix,
                y: iy,
                level: lv,
            });
        }
    }

    /// Remove the inventory entry and its consumable effects together.
    /// Callers rebuild derived stats once the entire trade is complete.
    fn remove_item(&mut self, index: usize) -> ItemInst {
        let it = self.items.swap_remove(index);
        if it.def.def().effects.contains(&ItemEffect::Revive) {
            self.player.revives = self.player.revives.saturating_sub(1);
        }
        it
    }

    fn capped_slot(&self) -> Option<usize> {
        if self.tainted_kind() != Some(TaintedKind::MinimalistArchitect)
            || self.items.len() < TAINTED_ARCHITECT_ITEM_CAP
        {
            return None;
        }
        self.items
            .iter()
            .enumerate()
            .min_by_key(|(_, it)| it.tier)
            .map(|(i, _)| i)
    }

    /// Use the same cap and dismantling rules in the price preview and the award.
    pub fn recycling_preview(&self, source: OfferKind, pedestal: bool) -> Option<Recycling> {
        if pedestal && self.tainted_kind() == Some(TaintedKind::BlueprintPm) {
            let fragments = if shop::offer_effective_tier(source) >= 2 {
                2
            } else {
                1
            };
            return Some(Recycling {
                source,
                materials: 25,
                fragments,
            });
        }
        if let OfferKind::Item(_, tier) = source
            && let Some(i) = self.capped_slot()
            && tier <= self.items[i].tier
        {
            return Some(Recycling {
                source,
                materials: 15,
                fragments: 0,
            });
        }
        None
    }

    fn recycle(&mut self, mut receipt: Recycling) {
        let before = self.player.materials;
        self.gain_materials(receipt.materials);
        receipt.materials = self.player.materials - before;
        self.emit(SimEvent::Recycled(receipt));
        self.gain_blueprint_frags(receipt.fragments);
    }

    fn grant_crate(&mut self, item: ItemId, tier: u8) -> bool {
        let kept = self.grant_item(item, tier);
        if kept {
            self.emit(SimEvent::CrateOpened { item, tier });
        }
        kept
    }

    /// False if the Minimalist Architect converted a surplus item to materials.
    pub(crate) fn grant_item(&mut self, def: ItemId, tier: u8) -> bool {
        if let Some(receipt) = self.recycling_preview(OfferKind::Item(def, tier), false) {
            self.recycle(receipt);
            return false;
        }
        if let Some(i) = self.capped_slot() {
            self.remove_item(i);
        }
        self.items.push(ItemInst { def, tier });
        self.meta.record_item(def, tier);
        if tier == 4 {
            self.feats.scores.add(RunStat::Legendary, 1);
        }
        if def.def().effects.contains(&ItemEffect::Revive) {
            self.player.revives = self.player.revives.saturating_add(1);
        }
        self.recompute_stats();
        true
    }

    /// Roll a weapon/item tier from wave progress and Luck.
    pub(crate) fn roll_tier(&mut self) -> u8 {
        let mut score = Fixed::ONE
            + Fixed::from_int(self.wave as i32) * 3 / 25
            + Fixed::from_int(self.stat(Stat::Luck)) * 15 / 1000
            + self.rng.next_fixed() * Fixed::from_ratio(3, 2);
        if self.endless_lap_mutator() == Some(EndlessMutator::DoubleQuota) {
            score += Fixed::from_ratio(45, 100);
        }
        score.trunc_to_int().clamp(1, 4) as u8
    }

    pub(crate) fn heal_player(&mut self, amount: Fixed) {
        if amount <= Fixed::ZERO || !self.player.alive {
            return;
        }
        let before = self.player.hp;
        let next = before + amount;
        self.player.hp = next.min(self.player.max_hp);
        if !self.tower.active || self.tower.active_combat_room.is_some() {
            self.feats.wave.healed += (self.player.hp - before).max(Fixed::ZERO);
            self.feats.scores.high(
                RunStat::Healing,
                self.feats.wave.healed.trunc_to_int() as u32,
            );
        }
        // BloodBanker (Tainted Healer): 100% of overheal beyond max HP converts to Blue Shield!
        if self.tainted_kind() == Some(TaintedKind::BloodBanker) && next > self.player.max_hp {
            self.add_shield(next - self.player.max_hp);
        }
    }

    pub(crate) fn gain_xp(&mut self, value: i32) {
        if value <= 0 {
            return;
        }
        let mut mult = if !self.tower.active
            && self.route_fork.progress.enabled
            && self.route_fork.active == RouteForkKind::ServerAnomaly
        {
            2
        } else {
            1
        };
        if self.tainted_kind() == Some(TaintedKind::UnpaidClone) {
            mult *= 2;
        }
        self.player.xp += value * mult;
        while self.player.xp >= self.player.xp_next {
            self.player.xp -= self.player.xp_next;
            self.player.level += 1;
            self.player.xp_next = xp_for_level(self.player.level);
            self.pending_levelups += 1;
            self.emit(SimEvent::LevelUp {
                level: self.player.level,
            });
            self.meme_on_levelup();
            self.tainted_on_levelup();
        }
    }

    #[cfg(test)]
    pub(crate) fn hurt_player(&mut self, amount: Fixed, x: Fixed, y: Fixed) -> bool {
        self.hurt_from(Threat::Backfire, amount, x, y)
    }

    /// Apply a hit to the player: Panic Dash Just Dodge, dodge, UndoCtrlZ, blue Slack Shield, armor, invuln, thorns.
    /// Returns true only when damage connects, including a hit absorbed by a shield.
    fn hurt_from(&mut self, threat: Threat, amount: Fixed, x: Fixed, y: Fixed) -> bool {
        if self.sandbox.active {
            return false;
        }
        if self.cinematic {
            return false;
        }
        if !self.player.alive || amount <= Fixed::ZERO {
            return false;
        }
        // Frame-tight Panic Dash contact triggers Just Dodge during i-frames!
        if self.dash.just_window > Fixed::ZERO {
            self.try_just_dodge(x, y);
            return false;
        }
        if self.player.invuln > Fixed::ZERO {
            return false;
        }
        let amount = if self.has_effect(ItemEffect::Yolo) {
            amount * Fixed::from_ratio(13, 10)
        } else {
            amount
        };
        let mut dodge = (Fixed::from_int(self.stat(Stat::Dodge)) / 100).min(DODGE_CAP);
        if self.world_props.player_steam_dodge {
            dodge = (dodge + Fixed::from_ratio(25, 100)).min(DODGE_CAP);
        }
        if self.has_effect(ItemEffect::Hurried)
            && (self.player.vx != Fixed::ZERO || self.player.vy != Fixed::ZERO)
        {
            dodge = (dodge + Fixed::from_ratio(15, 100)).min(DODGE_CAP);
        }
        if dodge > Fixed::ZERO && self.rng.chance(dodge) {
            self.feats.dodged();
            self.emit(SimEvent::PlayerDodged {
                x: self.player.x,
                y: self.player.y,
            });
            self.meme_on_dodge();
            if self.has_effect(ItemEffect::DodgeBlast) {
                let (px, py) = (self.player.x, self.player.y);
                self.explode(px, py, Fixed::from_int(80), Fixed::from_int(12), None);
            }
            return false;
        }
        // Ctrl+Z: once per wave, undo the incoming hit and restore 30% blue Slack Shield.
        if self.has_effect(ItemEffect::UndoShield) && !self.undo_used {
            self.undo_used = true;
            let boost = self.player.max_shield * Fixed::from_ratio(3, 10);
            self.add_shield(boost);
            self.player.invuln = self.player.invuln.max(Fixed::from_ratio(4, 5));
            return false;
        }
        let armor = Fixed::from_int(self.stat(Stat::Armor));
        let mut dmg = amount * armor_multiplier(armor);
        // 背锅: shoulder the blame, shaving a fifth off the hit.
        if self.has_effect(ItemEffect::BlameShield) {
            dmg = dmg * Fixed::from_ratio(4, 5);
        }
        // 甩锅 / 背锅 2.0 synergy: -30% incoming damage while the Debt Collector is hunting you!
        if self.debt.collector_active
            && (self.has_effect(ItemEffect::BuckPass) || self.has_effect(ItemEffect::BlameShield))
        {
            dmg = dmg * Fixed::from_ratio(7, 10);
        }
        // Blue Slack Shield absorbs damage first (with 50% armor mitigation via half-armor).
        // Shield Gate: shattering a live shield absorbs all overflow from that breaking hit
        // so residual blue shield always prevents single-hit bleed-through into red HP.
        let mut hp_loss = dmg;
        if self.player.shield > Fixed::ZERO {
            let shield_dmg = amount * armor_multiplier(armor * Fixed::HALF);
            if self.player.shield >= shield_dmg {
                self.player.shield -= shield_dmg;
                hp_loss = Fixed::ZERO;
                self.tainted_on_shield_hit();
            } else {
                self.player.shield = Fixed::ZERO;
                hp_loss = Fixed::ZERO;
                let (px, py) = (self.player.x, self.player.y);
                self.emit(SimEvent::ShieldBroken { x: px, y: py });
                self.tainted_on_shield_hit();
                // Firefight Mech transformation: shield break unleashes full-screen cryo shockwave!
                if self.has_transformation(crate::data::TransformTag::HardwareOps) {
                    for ei in 0..self.enemies.len() {
                        if self.enemies[ei].alive
                            && dist(px, py, self.enemies[ei].x, self.enemies[ei].y)
                                <= Fixed::from_int(320)
                        {
                            self.enemies[ei].chill = Fixed::from_int(3);
                            self.apply_direct_damage(ei, Fixed::from_int(36), true, None);
                        }
                    }
                    self.emit(SimEvent::Explosion {
                        x: px,
                        y: py,
                        radius: Fixed::from_int(320),
                        friendly: true,
                    });
                    self.emit(SimEvent::TransformPulse {
                        tag: crate::data::TransformTag::HardwareOps,
                        x: px,
                        y: py,
                    });
                }
            }
        }
        self.incoming = threat.source(self.player.x, self.player.y);
        if hp_loss > Fixed::ZERO {
            self.record_injury(threat, hp_loss);
            self.player.hp -= hp_loss;
            self.player.real_hp_lost_wave += hp_loss;
        }
        self.damage_taken += dmg;
        self.wave_damage_taken += hp_loss;
        self.player.invuln = self.player.invuln.max(self.hurt_invuln());
        self.player.hurt_flash = Fixed::from_ratio(3, 10);
        let (px, py) = (self.player.x, self.player.y);
        self.hurt_relief_push(px, py);
        self.emit(SimEvent::PlayerHit { amount: dmg, x, y });
        if self.has_effect(ItemEffect::Thorns) {
            self.thorns_burst(px, py);
        }
        self.meme_on_hurt(dmg);
        true
    }

    /// Danger-scaled hurt invulnerability duration (1.00s at D0 down to 0.50s at D5).
    pub fn hurt_invuln(&self) -> Fixed {
        hurt_invuln_for_danger(self.config.danger)
    }

    /// Gentle danger-scaled relief push on hurt: nudges tightly crowded non-boss,
    /// non-clock mobs slightly off the player's hitbox (wall-safe via `move_enemy_to`)
    /// and expires stacked non-chain enemy shots directly overlapping the player.
    fn hurt_relief_push(&mut self, px: Fixed, py: Fixed) {
        let (reach, max_push) = hurt_relief_push_for_danger(self.config.danger);
        let count = self.enemies.len();
        for i in 0..count {
            let e = self.enemies[i];
            if !e.alive
                || e.state == AiState::Spawning
                || e.state == AiState::Burrowed
                || e.kind.def().boss
                || e.boss_role != BossRole::Standard
                || e.kind.is_clock()
            {
                continue;
            }
            let lim = reach + e.radius;
            let d = dist(e.x, e.y, px, py);
            if d >= lim {
                continue;
            }
            let (ux, uy) = if d > Fixed::from_ratio(1, 8) {
                ((e.x - px) / d, (e.y - py) / d)
            } else {
                let ang = Fixed::from_int((e.uid as i32 * 53) % 360);
                (Fixed::cos_deg(ang), Fixed::sin_deg(ang))
            };
            let falloff = Fixed::ONE - (d / lim.max(Fixed::ONE)) * Fixed::from_ratio(45, 100);
            let resist = (Fixed::ONE - e.kind.def().knockback_resist).max(Fixed::from_ratio(3, 10));
            let step = max_push * falloff * resist;
            self.move_enemy_to(i, e.x + ux * step, e.y + uy * step);
        }
        // Mark stacked/overlapping non-chain enemy shots in personal space as expired
        // (never mutates `self.projectiles.len()` while `update_projectiles` iterates).
        let clear_pad = self.player.radius + Fixed::from_int(14);
        for p in &mut self.projectiles {
            if !p.from_player
                && p.style != ProjStyle::InterestChain
                && dist(p.x, p.y, px, py) <= clear_pad + p.radius
            {
                p.life = Fixed::ZERO;
            }
        }
    }

    fn thorns_burst(&mut self, x: Fixed, y: Fixed) {
        for i in 0..self.enemies.len() {
            if !self.enemies[i].alive {
                continue;
            }
            let d = dist(self.enemies[i].x, self.enemies[i].y, x, y);
            if d <= Fixed::from_int(70) + self.enemies[i].radius {
                self.apply_direct_damage(i, Fixed::from_int(4), false, None);
            }
        }
    }

    fn check_player_death(&mut self) {
        if self.player.hp <= Fixed::ZERO && self.player.alive {
            if self.player.revives > 0 {
                self.player.revives -= 1;
                self.revives_used = self.revives_used.saturating_add(1);
                self.player.hp = self.player.max_hp * Fixed::HALF;
                self.player.invuln = Fixed::from_int(2);
                self.emit(SimEvent::PlayerRevived);
            } else {
                self.player.alive = false;
                self.phase = Phase::Defeat;
                self.emit(SimEvent::PlayerDied);
            }
        }
    }

    fn update_player(&mut self, dt: Fixed, input: MoveInput) {
        let mut speed = (BASE_SPEED * (Fixed::ONE + Fixed::from_int(self.stat(Stat::Speed)) / 100))
            .max(Fixed::from_int(20));
        if self.world_props.player_cryo_skate || self.world_props.player_iced_americano {
            speed = speed * Fixed::from_ratio(5, 4);
        } else if self.boss_arena.heat_pct >= Fixed::from_int(60)
            && !self.boss_arena.player_in_cool_zone
        {
            // TheBurnout arena overheat slows hero move speed by -15% outside cooling zones!
            speed = speed * Fixed::from_ratio(17, 20);
        }
        if self.in_stage_spotlight(self.player.x, self.player.y) {
            // KunIdol neon Stage Spotlight: subtle +14% tempo boost!
            speed = speed * Fixed::from_ratio(114, 100);
        }
        if self.daily_mutator() == Some(DailyMutator::SprintCadence) {
            speed = speed * Fixed::from_ratio(112, 100);
        }
        match self.endless_lap_mutator() {
            Some(EndlessMutator::MidnightDeploy) => {
                speed = speed * Fixed::from_ratio(112, 100);
            }
            Some(EndlessMutator::InfiniteSprint) => {
                speed = speed * Fixed::from_ratio(108, 100);
            }
            _ => {}
        }
        let (old_x, old_y) = (self.player.x, self.player.y);
        let dashing = self.dash.timer > Fixed::ZERO;
        if dashing {
            self.dash.timer = (self.dash.timer - dt).max(Fixed::ZERO);
            let dash_speed = (speed * Fixed::from_ratio(31, 10)).max(Fixed::from_int(460));
            self.player.vx = self.dash.dir_x * dash_speed;
            self.player.vy = self.dash.dir_y * dash_speed;
        } else {
            // `MoveInput` is a direction of length <= 1; clamping the components keeps
            // hostile values out of the squaring and `atan2`, which overflow on `MIN`.
            let mut ix = input.x.clamp(-Fixed::ONE, Fixed::ONE);
            let mut iy = input.y.clamp(-Fixed::ONE, Fixed::ONE);
            let len = (ix * ix + iy * iy).sqrt();
            if len > Fixed::ONE {
                ix = ix / len;
                iy = iy / len;
            }
            let walk_speed = if self.player_in_sticky_patch() {
                // ScopeCreep amber sticky tar patch slows walk speed by -28% (bypassed by Dash!).
                speed * Fixed::from_ratio(72, 100)
            } else {
                speed
            };
            self.player.vx = ix * walk_speed;
            self.player.vy = iy * walk_speed;
            if ix != Fixed::ZERO || iy != Fixed::ZERO {
                self.player.facing = Fixed::atan2(iy, ix);
                self.player.walk_cycle += walk_speed * dt * Fixed::from_ratio(1, 20);
            }
        }
        let (bw, bh) = self.world_bounds();
        self.player.x = (self.player.x + self.player.vx * dt)
            .clamp(self.player.radius, bw - self.player.radius);
        self.player.y = (self.player.y + self.player.vy * dt)
            .clamp(self.player.radius, bh - self.player.radius);
        self.move_player_on_floor(old_x, old_y, true);
        if !self.cinematic {
            if self.player.x == old_x && self.player.y == old_y {
                self.feats.still += dt;
            } else {
                self.feats.walked +=
                    Fixed64::from_fixed(dist(old_x, old_y, self.player.x, self.player.y));
            }
        }
        if dashing && self.boss_arena.locked_ring_slot.is_some() {
            self.dash_into_bill_drone();
        }
        let mut regen = Fixed::from_int(self.stat(Stat::HpRegen)) / 5;
        // 摸鱼 / 躺平: standing still sips tea; overflow HP converts into blue Slack Shield!
        let slack_still = (self.has_effect(ItemEffect::SlackRegen)
            || self.has_effect(ItemEffect::LieFlat))
            && self.player.vx == Fixed::ZERO
            && self.player.vy == Fixed::ZERO;
        if slack_still {
            regen += Fixed::from_ratio(2, 5);
        }
        if regen > Fixed::ZERO {
            let amt = regen * dt;
            let room = (self.player.max_hp - self.player.hp).max(Fixed::ZERO);
            self.heal_player(amt);
            if slack_still && amt > room {
                self.add_shield(amt - room);
            }
        }
        self.player.invuln = (self.player.invuln - dt).max(Fixed::ZERO);
        self.player.hurt_flash = (self.player.hurt_flash - dt).max(Fixed::ZERO);
    }

    /// Credit real landed damage into the overflow-safe 6-Ring telemetry ledger.
    #[inline]
    pub(crate) fn credit_damage(&mut self, origin_slot: Option<u8>, amount: Fixed) {
        self.damage_ledger.credit(origin_slot, amount);
        if self.sandbox.active {
            self.sandbox_record_damage(origin_slot, amount);
        }
    }

    /// Player-weapon explosion: damages enemies only, never the player.
    pub(crate) fn explode(
        &mut self,
        x: Fixed,
        y: Fixed,
        radius: Fixed,
        damage: Fixed,
        weapon: Option<WeaponId>,
    ) {
        self.explode_from(x, y, radius, damage, weapon, None);
    }

    /// Player-weapon explosion with explicit 6-Ring origin slot attribution.
    pub(crate) fn explode_from(
        &mut self,
        x: Fixed,
        y: Fixed,
        radius: Fixed,
        damage: Fixed,
        weapon: Option<WeaponId>,
        origin_slot: Option<u8>,
    ) {
        let r = radius * (Fixed::ONE + Fixed::from_int(self.stat(Stat::Explosion)) / 100);
        self.feats.scores.add(RunStat::Explosions, 1);
        self.emit(SimEvent::Explosion {
            x,
            y,
            radius: r,
            friendly: true,
        });
        // A direct explosive hit already paid its breach bonus on impact.
        // Splash still breaks glass and cracked walls, but cannot choose a
        // vault or hit the other shutter on behalf of an unrelated shot.
        self.hit_world_prop_opts(x, y, r, damage, true, false);
        self.splash_walls(x, y, r, damage);
        self.react_surface_at(x, y, ElementStimulus::PhysicalCrit, damage);
        self.react_surface_at(x, y, ElementStimulus::Fire, damage);
        for i in 0..self.enemies.len() {
            if !self.enemies[i].alive {
                continue;
            }
            let d = dist(self.enemies[i].x, self.enemies[i].y, x, y);
            let reach = r + self.enemies[i].radius;
            if d <= reach
                && self
                    .tower
                    .shot_path_clear(x, y, self.enemies[i].x, self.enemies[i].y)
            {
                let falloff =
                    Fixed::ONE - (d / reach.max(Fixed::ONE)).min(Fixed::ONE) * Fixed::HALF;
                self.damage_from_slot(
                    i,
                    damage * falloff,
                    false,
                    weapon,
                    Some([x, y]),
                    origin_slot,
                );
            }
        }
    }

    /// Simplified damage (no knockback/status/chain/explosion) for AoE effects.
    pub(crate) fn apply_direct_damage(
        &mut self,
        idx: usize,
        amount: Fixed,
        crit: bool,
        weapon: Option<WeaponId>,
    ) {
        self.apply_direct_damage_from(idx, amount, crit, weapon, None);
    }

    /// Simplified AoE/direct damage attributed to an explicit 6-Ring slot (or `None` -> other).
    pub(crate) fn apply_direct_damage_from(
        &mut self,
        idx: usize,
        amount: Fixed,
        crit: bool,
        weapon: Option<WeaponId>,
        origin_slot: Option<u8>,
    ) {
        self.damage_from_slot(
            idx,
            amount,
            crit,
            weapon,
            Some([self.player.x, self.player.y]),
            origin_slot,
        );
    }

    fn damage_from(
        &mut self,
        idx: usize,
        amount: Fixed,
        crit: bool,
        weapon: Option<WeaponId>,
        source: Option<[Fixed; 2]>,
    ) {
        self.damage_from_slot(idx, amount, crit, weapon, source, None);
    }

    fn damage_from_slot(
        &mut self,
        idx: usize,
        amount: Fixed,
        crit: bool,
        weapon: Option<WeaponId>,
        source: Option<[Fixed; 2]>,
        origin_slot: Option<u8>,
    ) {
        if idx >= self.enemies.len() || !self.enemies[idx].alive || amount <= Fixed::ZERO {
            return;
        }
        let armor = self.effective_enemy_armor(idx);
        let dmg = amount * armor_multiplier(armor);
        let uid = self.enemies[idx].uid;
        let (ex, ey) = (self.enemies[idx].x, self.enemies[idx].y);
        let mut dmg = if self.is_vulnerable(uid) {
            dmg * Fixed::from_ratio(5, 4)
        } else {
            dmg
        };
        // Void Kernel 3-piece: +25% crit damage against foes near an active black hole.
        if crit
            && self.has_transformation(crate::data::TransformTag::VoidKernel)
            && self
                .black_holes
                .iter()
                .any(|bh| bh.active && dist(ex, ey, bh.x, bh.y) <= Fixed::from_int(135))
        {
            dmg = dmg * Fixed::from_ratio(5, 4);
        }
        let dmg = self.apply_boss_damage_rules(idx, dmg, boss_ai::BossHit::Direct);
        if dmg <= Fixed::ZERO {
            return;
        }
        self.last_hit_slot = origin_slot.unwrap_or(NO_RING_SLOT);
        self.record_damage(idx, dmg, crit, weapon, source, origin_slot);
        // Tri-Phase Alchemist 3-piece: every 5th hit spawns a rotating Coffee/Oil/Cryo puddle.
        if weapon.is_some() && self.has_transformation(crate::data::TransformTag::ElementalAlch) {
            self.alch_hit_counter = self.alch_hit_counter.wrapping_add(1);
            if self.alch_hit_counter.is_multiple_of(5) && self.alch_puddle_cd <= Fixed::ZERO {
                self.alch_puddle_cd = Fixed::from_ratio(45, 100);
                let surf = match (self.alch_hit_counter / 5) % 3 {
                    0 => SurfaceKind::Coffee,
                    1 => SurfaceKind::Oil,
                    _ => SurfaceKind::Cryo,
                };
                self.spawn_surface(surf, ex, ey, Fixed::from_int(44));
                self.emit(SimEvent::TransformPulse {
                    tag: crate::data::TransformTag::ElementalAlch,
                    x: ex,
                    y: ey,
                });
            }
        }
    }

    /// Objective rewards and one-use effects take a scripted share of HP.
    /// They obey the same phase and branch boundaries as other attacks.
    fn counter_damage(&mut self, idx: usize, amount: Fixed) {
        let hit = boss_ai::BossHit::Objective;
        let dmg = self.apply_boss_damage_rules(idx, amount, hit);
        if dmg > Fixed::ZERO {
            self.last_hit_slot = NO_RING_SLOT;
            self.record_damage(
                idx,
                dmg,
                true,
                None,
                Some([self.player.x, self.player.y]),
                None,
            );
        }
    }

    fn record_damage(
        &mut self,
        idx: usize,
        dmg: Fixed,
        crit: bool,
        weapon: Option<WeaponId>,
        source: Option<[Fixed; 2]>,
        origin_slot: Option<u8>,
    ) {
        let (x, y, uid) = (
            self.enemies[idx].x,
            self.enemies[idx].y,
            self.enemies[idx].uid,
        );
        self.feats.landed(dmg, self.enemies[idx].hp, None);
        self.enemies[idx].hp -= dmg;
        self.enemies[idx].hit_flash = Fixed::from_ratio(3, 20);
        self.damage_dealt += dmg;
        self.credit_damage(origin_slot, dmg);
        let event = SimEvent::EnemyHit {
            uid,
            x,
            y,
            amount: dmg,
            crit,
            weapon,
        };
        if let Some(origin) = source {
            self.emit_contact(event, Contact::new(&self.enemies[idx], origin, crit));
        } else {
            self.emit(event);
        }
    }

    // ---- wave flow ------------------------------------------------------

    pub const OVERTIME_SECS: i32 = 30;

    /// Start a fixed-length score attack on a fork of an already banked
    /// victory. It inherits the actual build and HP, with no second Tyrant.
    pub(crate) fn overtime(&self) -> Option<Self> {
        if self.phase != Phase::Victory
            || self.tower.active
            || self.daily_run
            || self.wave != WAVE_COUNT
            || !self.clocked_out
        {
            return None;
        }
        let mut s = self.fork_run();
        s.drain_events().for_each(drop);
        s.phase = Phase::Arena;
        s.clocked_out = false;
        s.boss_pending = false;
        s.wave_time = Fixed::ZERO;
        s.wave_len = Fixed::from_int(Self::OVERTIME_SECS);
        s.spawn_accum = Fixed::ZERO;
        s.spawn_frac = Fixed64::ZERO;
        s.pending_levelups = 0;
        s.projectiles.clear();
        s.pickups.clear();
        s.begin_encounter();
        Some(s)
    }

    fn end_wave(&mut self) {
        self.finish_encounter();
        self.settle_recon(false);
        if self.wave_damage_taken == Fixed::ZERO {
            self.meta.no_dmg_waves = self.meta.no_dmg_waves.saturating_add(1);
            // Clean-wave bonus: +1 active charge and 50% blue Slack Shield refill!
            self.gain_active_charge(1);
            let shield_refill = self.player.max_shield * Fixed::HALF;
            self.add_shield(shield_refill);
        }
        self.wave_damage_taken = Fixed::ZERO;
        self.player.real_hp_lost_wave = Fixed::ZERO;
        self.idle_time = Fixed::ZERO;
        self.resign_timer = Fixed::ZERO;
        self.debt.clean_reward_claimed = false;
        self.debt.buck_pass_used = false;
        // Clear black holes and boss arena gimmicks between waves.
        self.black_holes = [BlackHole::default(); MAX_BLACK_HOLES];
        self.pointer_arc_n = 0;
        // Clear the field: enemies and enemy projectiles despawn, hazards drop.
        self.focus = None;
        self.next_spawn = None;
        self.enemies.clear();
        self.feats.poisoned.fill(0);
        self.reset_boss_arena();
        self.boss_uid = None;
        let mut i = 0;
        while i < self.projectiles.len() {
            if self.projectiles[i].from_player {
                i += 1;
            } else {
                self.projectiles.swap_remove(i);
            }
        }
        self.hazards.clear();
        // Suck up all remaining materials.
        let mut j = 0;
        while j < self.pickups.len() {
            if self.pickups[j].kind == PickupKind::Material {
                let v = self.pickups[j].value;
                self.collect_material(v);
                self.pickups.swap_remove(j);
            } else {
                j += 1;
            }
        }
        // Harvest + interest income.
        let mut income = self.stat(Stat::Harvest);
        if self.has_effect(ItemEffect::HarvestBonus) {
            income += 5 + self.wave as i32;
        }

        // 加班: overtime pays out extra materials.
        if self.has_effect(ItemEffect::Overtime) {
            income += 3 + self.wave as i32;
        }
        let income = self.with_interest(income, false);
        if income > 0 {
            self.earn_wave_income(income);
        }
        self.apply_active_route_fork_reward();
        if self.mode == RunMode::BossRush {
            self.earn_wave_income(140);
        }
        self.emit(SimEvent::WaveCleared { wave: self.wave });
        let final_wave = if self.mode == RunMode::BossRush {
            tower::BOSS_RUSH_WAVES
        } else {
            WAVE_COUNT
        };
        if self.wave >= final_wave {
            self.projectiles.clear();
            self.phase = Phase::Victory;
        } else {
            if !self.tower.active
                && (self.config.danger <= 2 || self.mode == RunMode::BossRush)
                && self.player.alive
            {
                self.player.hp = self.player.max_hp;
            }
            if self.pending_levelups > 0 {
                self.phase = Phase::LevelUp;
                self.gen_choices();
            } else {
                self.enter_shop();
            }
        }
    }

    pub(crate) fn enter_shop(&mut self) {
        self.feats.visit_shop();
        self.phase = Phase::Shop;
        self.reroll_count = 0;
        self.shop_refactors_used = 0;
        self.shop_fresh_debt = 0;
        self.shop_overdraft_rerolls = 0;
        self.gen_offers();
        if !self.tower.active && self.mode != RunMode::BossRush {
            self.roll_route_forks();
        }
    }
}

/// Leave the first few upgrades alone. After level 7, account for the
/// increasingly dense waves whose uncollected materials also award XP.
pub fn xp_for_level(level: u32) -> i32 {
    let level = u64::from(level.max(1));
    let extra = level.saturating_sub(6);
    (6 + (level - 1) * 5 + extra * extra / 2).min(i32::MAX as u64) as i32
}

/// Overflow-safe Euclidean distance across the full `3840x2560` Tower map.
/// Computes `dx^2 + dy^2` in widened `u64` Q16 fixed bits before taking `isqrt`,
/// so two points 4,600u apart can never overflow Q24.8 `Fixed::MAX`.
pub(crate) fn dist(x0: Fixed, y0: Fixed, x1: Fixed, y1: Fixed) -> Fixed {
    let dx = i64::from(x1.to_bits()) - i64::from(x0.to_bits());
    let dy = i64::from(y1.to_bits()) - i64::from(y0.to_bits());
    let sq = (dx * dx + dy * dy) as u64;
    Fixed::from_bits(sq.isqrt().min(i32::MAX as u64) as i32)
}

/// Normalize an angle difference into `[-pi, pi]`.
pub(crate) fn angle_diff(a: Fixed, b: Fixed) -> Fixed {
    let mut d = a - b;
    while d > Fixed::PI {
        d -= Fixed::PI * 2;
    }
    while d < -Fixed::PI {
        d += Fixed::PI * 2;
    }
    d
}

/// `exp(-x)` for `x >= 0`, Taylor series to `x^5`. `step` clamps `dt` to 0.1,
/// so the argument stays inside `[0, 0.6]` where the truncation error is < 1e-4.
pub(crate) fn exp_neg(x: Fixed) -> Fixed {
    let x = x.max(Fixed::ZERO);
    let x2 = x * x;
    let x3 = x2 * x;
    let x4 = x2 * x2;
    let x5 = x4 * x;
    (Fixed::ONE - x + x2 / 2 - x3 / 6 + x4 / 24 - x5 / 120).max(Fixed::ZERO)
}

/// Degrees to radians.
pub(crate) fn deg_to_rad(deg: Fixed) -> Fixed {
    deg * Fixed::PI / Fixed::from_int(180)
}

/// Base crit chance accessor for tests.
pub fn base_crit() -> Fixed {
    BASE_CRIT
}
