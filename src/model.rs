//! Application state. The UI observes the `#[observe]` fields; every mutation
//! goes through a `#[model] impl Game` method so snapshot comparison publishes
//! changes. The simulation is a non-observed field driven only inside `tick`.

mod aftermath;
pub use aftermath::{Aftermath, Outcome};
mod planner;
mod practice;
use mirui::core::i18n::Locale;
use mirui::core::model::ModelHandle;
use mirui::core::reactive::Signal;
use mirui::core::time::clock_now_ns;
use mirui::input::event::input::PhysicalKey;
use mirui::prelude::*;
use mirui::types::Fixed64;
use mirui_sprite_stack::StackStage;
pub(crate) use planner::Trade;
pub use planner::{Plan, Undo};
pub use practice::{Exercise, RetryResult, Shift};
use std::rc::Rc;

use crate::audio::CueId;
use crate::data::{
    ActiveArtifactId, CharacterId, EnemyId, HotfixMacroId, ItemId, MiddlewareId, STAT_COUNT,
    TransformTag, WeaponId,
};
use crate::i18n::Lang;
use crate::input::{self, InputMode, InputState, NavDir, UiAction};
use crate::receipt_png::{ReceiptPngInput, ReceiptPngStatus, ReceiptRingSlot};
use crate::save::SaveHandle;
use crate::sim::{
    AimInput, AimMode, BossRole, ElementReactionKind, EndlessMutator, KpiProtocol, MetaState,
    OfferKind, Phase, PropSurpriseKind, RingArchetype, RingEntry, RouteForkKind, RunConfig,
    RunMode, RunSummary, SandboxDpsSnapshot, Sim, SimEvent, Unlocks, UpgradeKind, WorkOrderKind,
};
use crate::view::Fx;
use crate::view::arena::camera::Threat;

/// Seed a run falls back to when the caller pins none. A pinned seed replays
/// exactly; an unpinned run takes a fresh one (see `Game::next_seed`).
pub const DEFAULT_RUN_SEED: u64 = 0x504F_5441_544F_4252;

/// Cards per row in the character-select grid. The arrow keys move by one row
/// at a time, so the model and the screen share this.
pub const CHAR_SELECT_PER_ROW: usize = 6;

/// Longest step one frame may advance the simulation, in milliseconds.
const MAX_STEP_MS: u64 = 33;
/// How often a menu screen repaints. `revision` invalidates every watching
/// view, so bumping it costs a full-screen repaint; menus only drift, so they
/// take it at 20 Hz and the frames in between are free.
const MENU_TICK_MS: u64 = 50;
/// Camera turn rate in degrees per second while Q / E is held.
const TURN_RATE: i32 = 140;

/// Presentation boundary: the arena view converts simulation numbers to mirui's
/// `Fixed` here. The simulation already speaks `Fixed`, so this is an identity
/// for sim values and stays generic for the `f32` a caller may still hold.
/// Presentation tint for a boss's landing ring / shatter bits.
fn boss_color(boss: EnemyId) -> mirui::prelude::Color {
    boss_palette(boss)[0]
}

/// Three palette colours for a boss's death shatter.
fn boss_palette(boss: EnemyId) -> [mirui::prelude::Color; 3] {
    use mirui::prelude::Color;
    match boss {
        EnemyId::Butcher => [
            Color::rgba(214, 84, 66, 255),
            Color::rgba(150, 46, 40, 255),
            Color::rgba(240, 150, 120, 255),
        ],
        EnemyId::Brood => [
            Color::rgba(156, 190, 89, 255),
            Color::rgba(96, 128, 52, 255),
            Color::rgba(210, 230, 150, 255),
        ],
        EnemyId::Golem => [
            Color::rgba(150, 150, 160, 255),
            Color::rgba(96, 96, 108, 255),
            Color::rgba(200, 200, 210, 255),
        ],
        EnemyId::Tyrant => [
            Color::rgba(190, 90, 200, 255),
            Color::rgba(120, 50, 140, 255),
            Color::rgba(230, 160, 240, 255),
        ],
        EnemyId::TheDeadline => [
            Color::rgba(230, 180, 70, 255),
            Color::rgba(150, 110, 40, 255),
            Color::rgba(250, 220, 140, 255),
        ],
        EnemyId::ScopeCreep => [
            Color::rgba(240, 210, 90, 255),
            Color::rgba(160, 140, 50, 255),
            Color::rgba(255, 240, 160, 255),
        ],
        EnemyId::TheBurnout => [
            Color::rgba(240, 120, 60, 255),
            Color::rgba(150, 70, 35, 255),
            Color::rgba(255, 180, 120, 255),
        ],
        EnemyId::MergeHell => [
            Color::rgba(110, 160, 230, 255),
            Color::rgba(60, 100, 160, 255),
            Color::rgba(170, 210, 250, 255),
        ],
        EnemyId::KunIdol => [
            Color::rgba(245, 145, 52, 255),
            Color::rgba(165, 86, 26, 255),
            Color::rgba(255, 215, 130, 255),
        ],
        EnemyId::MilkFrogKing => [
            Color::rgba(248, 216, 76, 255),
            Color::rgba(176, 146, 36, 255),
            Color::rgba(146, 240, 128, 255),
        ],
        EnemyId::PieChartOverlord => [
            Color::rgba(242, 108, 178, 255),
            Color::rgba(68, 198, 236, 255),
            Color::rgba(252, 214, 96, 255),
        ],
        _ => [
            Color::rgba(230, 90, 90, 255),
            Color::rgba(150, 50, 50, 255),
            Color::rgba(250, 160, 160, 255),
        ],
    }
}

pub fn fixed<T: Into<Fixed>>(value: T) -> Fixed {
    value.into()
}

/// Pure vertical wave + kick-hop offset for title logo glyph `index`, in
/// logical pixels. Exposed as a free function so reactive `ui!` bindings can
/// pass `game.clock_ms()` and `game.logo_kick_ms()` directly and subscribe to
/// those `#[observe]` signals on every frame.
pub fn logo_lift_at(clock_ms: u64, logo_kick_ms: u64, index: usize) -> Fixed {
    let wave = Fixed::sin_rad(
        Fixed::PI * 2 * Fixed::from_ratio((clock_ms % 1_800) as i32, 1_800)
            + Fixed::from_ratio(index as i32 * 9, 10),
    ) * Fixed::from_int(7);
    let since = clock_ms.saturating_sub(logo_kick_ms);
    let hop = if logo_kick_ms > 0 && since < 720 {
        let t = Fixed::from_ratio(since as i32, 720);
        Fixed::sin_rad(t * Fixed::PI * 3) * (Fixed::ONE - t) * Fixed::from_int(12)
    } else {
        Fixed::ZERO
    };
    wave - hop
}

/// Sound cues raised by one tick, drained by the step system.
#[derive(Clone, Copy, Debug, Default)]
pub struct CueQueue {
    slots: [Option<CueId>; CUE_SLOTS],
    len: usize,
}

pub const CUE_SLOTS: usize = 8;

impl CueQueue {
    pub fn push(&mut self, cue: CueId) {
        if self.len < CUE_SLOTS {
            self.slots[self.len] = Some(cue);
            self.len += 1;
        }
    }

    /// Insert a high-priority cue (boss cinematics, achievements) at the front
    /// so per-frame `.take(3)` budgets never drop it behind routine hit SFX.
    pub fn push_front(&mut self, cue: CueId) {
        let shift = self.len.min(CUE_SLOTS - 1);
        for i in (0..shift).rev() {
            self.slots[i + 1] = self.slots[i];
        }
        self.slots[0] = Some(cue);
        if self.len < CUE_SLOTS {
            self.len += 1;
        }
    }

    pub fn take(&mut self) -> [Option<CueId>; CUE_SLOTS] {
        let out = self.slots;
        self.slots = [None; CUE_SLOTS];
        self.len = 0;
        out
    }
}

/// Title-screen vertical menu focus slots shared between `model.rs` and `ui/title.rs`.
pub const TITLE_FOCUS_MODE: u8 = 0;
pub const TITLE_FOCUS_QUICK: u8 = 1;
pub const TITLE_FOCUS_START: u8 = 2;
pub const TITLE_FOCUS_RECORDS: u8 = 3;
pub const TITLE_FOCUS_CODEX: u8 = 4;
pub const TITLE_FOCUS_ACH: u8 = 5;
pub const TITLE_FOCUS_SETTINGS: u8 = 6;
pub const TITLE_FOCUS_QUIT: u8 = 7;
pub const TITLE_FOCUS_DAILY: u8 = 8;

/// Desired host mouse cursor shape, updated each frame from ECS hover/focus
/// and live combat/drag state (consumed by Wave 2 platform cursor adapters).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CursorIntent {
    #[default]
    Default,
    Pointer,
    Text,
    Grab,
    Grabbing,
    Crosshair,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Splash,
    Title,
    CharSelect,
    WeaponSelect,
    Arena,
    Results,
}

/// Who drives the potato. `Move` lets the built-in bot steer while menus stay
/// under player control; `All` also lets it pick upgrades, shop and start waves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Autoplay {
    Off,
    Move,
    All,
}

/// Non-overlapping 3D context interaction prompt shown cleanly above the bottom HUD.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ContextPrompt {
    #[default]
    None,
    TrialWave,
    Pedestal {
        kind: OfferKind,
        vault_choice: bool,
        price: i32,
        debt_cost: u8,
        can_afford: bool,
        can_debt: bool,
    },
    VaultGate {
        pay_cost: i32,
        debt_cost: u8,
        can_afford: bool,
        can_debt: bool,
    },
    Elevator {
        floor: u8,
        lap: u8,
    },
    GlitchRift {
        can_nasdaq: bool,
        can_void_404: bool,
        can_prod_b2: bool,
    },
    BlackMarketRift,
    VendingShredder {
        cost: i32,
        can_afford: bool,
    },
    PerformanceRoulette {
        uses_left: u8,
        uses_shield: bool,
        vital_cost: i32,
        can_vital: bool,
        debt_cost: u8,
        can_debt: bool,
    },
    RefactorTerminal {
        uses_left: u8,
        candidate: Option<(ItemId, u8)>,
        can_debt: bool,
        can_extract: bool,
    },
    InternDesk {
        uses_left: u8,
        cost: i32,
        can_use: bool,
        already_maxed: bool,
        graduated: bool,
        has_intern: bool,
    },
    ShopBench,
    ShopBenchRobbed,
    WorkOrder {
        kind: crate::sim::WorkOrderKind,
    },
}

/// Live acquisition, fusion & clarity toast entry (fixed-size, zero heap alloc).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ToastKind {
    #[default]
    None,
    Recycled(crate::sim::Recycling),
    ItemGained {
        item: ItemId,
        tier: u8,
    },
    WeaponGained {
        weapon: WeaponId,
        tier: u8,
    },
    WeaponMerged {
        weapon: WeaponId,
        tier: u8,
    },
    MiddlewareInstalled {
        id: MiddlewareId,
        tier: u8,
        slot: u8,
    },
    ActiveEquipped {
        id: ActiveArtifactId,
    },
    MacroGained {
        id: HotfixMacroId,
    },
    RingFull,
    SurfaceReaction(ElementReactionKind),
    CheckpointFailed,
    VoidAbsorbed(ActiveArtifactId),
    VoidBoosted(u8),
    PropSurprise(PropSurpriseKind),
    InternBeat {
        kind: crate::sim::InternEventKind,
        level: u8,
    },
    /// Performance Roulette backfired (`outcome == 4`): +10G consolation, +12% Tech Debt.
    RoulettePenalty,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ToastEntry {
    pub kind: ToastKind,
    pub at_ms: u64,
}

/// Bit flags for `HudView::surface_buffs`.
pub const SURFACE_BUFF_COFFEE: u8 = 1 << 0;
pub const SURFACE_BUFF_CRYO: u8 = 1 << 1;
pub const SURFACE_BUFF_STEAM: u8 = 1 << 2;
pub const SURFACE_BUFF_AMERICANO: u8 = 1 << 3;

/// A small, quantized objective snapshot. No live entity references or
/// growing text buffers cross from the fixed-step sim into the HUD.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RouteView {
    Sprint { bonus: i32 },
    Bounty { kills: u32, seconds: i32 },
    BountyPaid(crate::sim::route_fork::BountyPrize),
    Capture { tenths: i32, inside: bool },
    Repaired { tier: u8 },
    Gamble { repaid: u8 },
    Anomaly,
    Twins { kills: u32 },
    Drops { remaining: u8 },
}

impl RouteView {
    fn read(sim: &Sim) -> Option<Self> {
        use crate::sim::route_fork::{CAPTURE_RADIUS, CAPTURE_TIME};
        let r = sim.route_fork;
        let p = r.progress;
        if !p.enabled {
            return None;
        }
        let live = sim.phase == Phase::Arena;
        Some(match r.active {
            RouteForkKind::StandardSprint => Self::Sprint {
                bonus: p.sprint_bonus(),
            },
            RouteForkKind::EliteBounty if r.bounty_done => Self::BountyPaid(p.bounty_prize),
            RouteForkKind::EliteBounty => Self::Bounty {
                kills: p.kills(),
                seconds: if live {
                    r.bounty_timer.min(sim.wave_time_left()).ceil().to_int()
                } else {
                    0
                },
            },
            RouteForkKind::PantryIncident if r.pantry_done => Self::Repaired {
                tier: p.pantry_tier,
            },
            RouteForkKind::PantryIncident => Self::Capture {
                tenths: (r.pantry_progress.min(CAPTURE_TIME) * 10).trunc_to_int(),
                inside: crate::sim::dist(
                    sim.player.x,
                    sim.player.y,
                    crate::sim::ARENA_W * Fixed::HALF,
                    crate::sim::ARENA_H * Fixed::HALF,
                ) <= CAPTURE_RADIUS,
            },
            RouteForkKind::CapitalGamble => Self::Gamble {
                repaid: p.debt_paid,
            },
            RouteForkKind::ServerAnomaly => Self::Anomaly,
            RouteForkKind::DoubleTrouble if r.double_done => Self::Drops {
                remaining: (0..crate::sim::MAX_PEDESTALS)
                    .filter(|&i| sim.is_twin_drop(i))
                    .count() as u8,
            },
            RouteForkKind::DoubleTrouble => Self::Twins { kills: p.kills() },
        })
    }
}

/// The actual payout of an audit, displayed during the defeat animation
/// while the regular loot feed is hidden.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AuditReward {
    Item(ItemId),
    Materials(i32),
}

/// Plain read-only HUD mirror of the simulation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HudView {
    pub character: CharacterId,
    pub hp: i32,
    pub max_hp: i32,
    pub shield: i32,
    pub max_shield: i32,
    pub debt_pct: u8,
    pub debt_tier: u8,
    pub collector_eta: Option<u8>,
    pub lock_pct: u8,
    pub clean_arch_ready: bool,
    pub mobility: crate::sim::Mobility,
    pub flight_charge: Option<bool>,
    pub flight_tenths: u8,
    pub resign_tenths: u8,
    pub tainted: bool,
    pub blueprint_pm: bool,
    pub blueprint_frags: u8,
    /// Rapid kill-streak Combo Heat counter (`>= 5` activates HUD pill), tier (`0..=4`),
    /// and remaining decay window percentage (`0..=100`, `0` when `combo_count < 5`).
    pub combo_count: u16,
    pub combo_tier: u8,
    pub combo_timer_pct: u8,
    pub dash_ready_pct: i32,
    pub active_artifact: Option<ActiveArtifactId>,
    pub active_charge: u8,
    pub active_max_charge: u8,
    pub macro_slot: Option<HotfixMacroId>,
    pub aim_manual: bool,
    pub ring_closed_loop: bool,
    pub ring_link_count: u8,
    pub ring_active_flags: u32,
    pub transformations: u8,
    pub tag_counts: [u8; TransformTag::COUNT],
    pub oom_disaster_resonance: bool,
    pub oom_fusions: u32,
    pub refactor_cost: i32,
    pub refactor_merge_ready: bool,
    pub overdraft_debt_cost: u8,
    pub can_refactor_debt: bool,
    pub refactor_locked_fresh: bool,
    pub clearance_cost: i32,
    pub tower_active: bool,
    pub tower_floor: u8,
    pub tower_lap: u8,
    pub tower_vault_unlocked: bool,
    pub tower_lockdown_secs: u8,
    pub tower_elevator_ready: bool,
    pub shop_discount_pct: u8,
    pub route: Option<RouteView>,
    /// Standing elemental surface buffs bitmask (`SURFACE_BUFF_*`).
    pub surface_buffs: u8,
    pub context_prompt: ContextPrompt,
    pub room_cue: Option<crate::sim::RoomCue>,
    pub room_signal: u8,
    pub field_cue: Option<crate::sim::FieldCue>,
    pub level: u32,
    pub xp: i32,
    pub xp_next: i32,
    pub materials: i32,
    pub wave: u32,
    pub time_left_tenths: i32,
    pub phase: Phase,
    pub boss_hp_pct: i32,
    pub branch_hp: Option<[i32; 2]>,
    pub rebase_secs: i32,
    pub counter: Option<crate::sim::CounterHint>,
    pub boss_name: Option<EnemyId>,
    /// Authoritative 1-based boss phase (`1..=3`) when a boss is alive, `0` otherwise.
    pub boss_phase: u8,
    /// Golden BSOD Stagger posture bar (`0..=100`).
    /// Builds towards a break, then counts down the remaining damage window.
    pub boss_posture_pct: i32,
    /// True while the live boss is frozen in BSOD Stagger (`1.6x` vulnerability).
    pub boss_staggered: bool,
    /// True when the live boss is the 100% Tech Debt Overflow Debt Collector.
    pub boss_is_collector: bool,
    pub boss_role: crate::sim::BossRole,
    /// Burnout arena heat gauge (`0..=100`, strictly populated during `TheBurnout`).
    pub boss_heat_pct: u8,
    /// True while hero stands inside a Burnout cooling zone (`CoolZone`).
    pub boss_in_cool_zone: bool,
    /// Live chained boss rush step (`1..=3`) and total (`3` for Butcher P2+).
    pub boss_charge_step: u8,
    pub boss_charge_total: u8,
    /// Live boss arena objective progress `(current, total)` (pillars, alarms, racks, shards, eggs).
    pub boss_obj_cur: u8,
    pub boss_obj_max: u8,
    /// Active ScopeCreep `StickyNote` armor-buff stack count.
    pub boss_sticky_count: u8,
    /// Active Brood flat armor-shred stacks from popped `BugEgg`s.
    pub boss_armor_shred: u8,
    pub enemy_count: u32,
    pub kills: u32,
    /// True when the active run is today's fixed-seed Daily Tower Challenge.
    pub daily_run: bool,
    /// Active deterministic Daily Tower flavor mutator (when `daily_run == true`).
    pub daily_mutator: Option<crate::sim::DailyMutator>,
    /// Subtle read-only readiness signals for hidden Tower floors (`5F / 404 / B2`).
    pub hidden_floor_hint: crate::sim::HiddenFloorHint,
    /// Active simulation seed (authoritative source for Pause & Results display).
    pub seed: u64,
    /// True when the active run was started with an explicit user/URL seed.
    pub custom_seed: bool,
    /// Current 6-Ring corporate build archetype classification.
    pub ring_archetype: RingArchetype,
    /// Active KPI Heat Protocol modifier bitmask for the live run.
    pub kpi_protocol: KpiProtocol,
    /// Active Endless Overtime lap mutator (`None` on Lap 0 / non-endless).
    pub endless_mutator: Option<EndlessMutator>,
    /// True while inside the zero-save-pollution 6-Ring Staging Sandbox.
    pub sandbox_active: bool,
    /// True while the Tower Work Order choice modal is open (sim paused).
    pub work_order_open: bool,
    /// Active floor Work Order encounter kind.
    pub work_order_kind: WorkOrderKind,
    /// Active boss banter `(boss, role, 1-based phase)` when HUD is not hidden by a cinematic.
    pub boss_banter: Option<(EnemyId, BossRole, u8)>,
    /// True when the current victorious Tower run can continue into Endless Overtime.
    pub can_continue_endless: bool,
    /// True once the current run has entered Endless Overtime (`Victory Lap++`).
    pub endless_continued: bool,
}

impl Default for HudView {
    fn default() -> Self {
        Self {
            character: CharacterId::ALL[0],
            hp: 0,
            max_hp: 0,
            shield: 0,
            max_shield: 20,
            debt_pct: 0,
            debt_tier: 0,
            collector_eta: None,
            lock_pct: 0,
            clean_arch_ready: false,
            mobility: crate::sim::Mobility::Ground,
            flight_charge: None,
            flight_tenths: 0,
            resign_tenths: 0,
            tainted: false,
            blueprint_pm: false,
            blueprint_frags: 0,
            combo_count: 0,
            combo_tier: 0,
            combo_timer_pct: 0,
            dash_ready_pct: 100,
            active_artifact: None,
            active_charge: 0,
            active_max_charge: 0,
            macro_slot: None,
            aim_manual: false,
            ring_closed_loop: false,
            ring_link_count: 0,
            ring_active_flags: 0,
            transformations: 0,
            tag_counts: [0; TransformTag::COUNT],
            oom_disaster_resonance: false,
            oom_fusions: 0,
            refactor_cost: 30,
            refactor_merge_ready: false,
            overdraft_debt_cost: 12,
            can_refactor_debt: false,
            refactor_locked_fresh: false,
            clearance_cost: 15,
            tower_active: false,
            tower_floor: 1,
            tower_lap: 0,
            tower_vault_unlocked: false,
            tower_lockdown_secs: 0,
            tower_elevator_ready: false,
            shop_discount_pct: 0,
            route: None,
            surface_buffs: 0,
            context_prompt: ContextPrompt::None,
            room_cue: None,
            room_signal: 0,
            field_cue: None,
            level: 0,
            xp: 0,
            xp_next: 0,
            materials: 0,
            wave: 0,
            time_left_tenths: 0,
            phase: Phase::Arena,
            boss_hp_pct: 0,
            branch_hp: None,
            rebase_secs: 0,
            counter: None,
            boss_name: None,
            boss_phase: 0,
            boss_posture_pct: 0,
            boss_staggered: false,
            boss_is_collector: false,
            boss_role: crate::sim::BossRole::Standard,
            boss_heat_pct: 0,
            boss_in_cool_zone: false,
            boss_charge_step: 0,
            boss_charge_total: 0,
            boss_obj_cur: 0,
            boss_obj_max: 0,
            boss_sticky_count: 0,
            boss_armor_shred: 0,
            enemy_count: 0,
            kills: 0,
            daily_run: false,
            daily_mutator: None,
            hidden_floor_hint: crate::sim::HiddenFloorHint::default(),
            seed: DEFAULT_RUN_SEED,
            custom_seed: false,
            ring_archetype: RingArchetype::default(),
            kpi_protocol: KpiProtocol::NONE,
            endless_mutator: None,
            sandbox_active: false,
            work_order_open: false,
            work_order_kind: WorkOrderKind::default(),
            boss_banter: None,
            can_continue_endless: false,
            endless_continued: false,
        }
    }
}

/// Decoupled per-slot damage & DPS telemetry (kept off `RingSlotView` so live
/// combat ticks never trigger 6-ring drag/signal churn).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SlotTelemetry {
    pub total: u64,
    pub share_pct: u8,
    pub encounter_dps: u32,
}

/// What sits in one clockwise slot (`0..6`) of the 6-Slot Execution Ring.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RingSlotKind {
    #[default]
    Empty,
    Weapon(WeaponId),
    Middleware(MiddlewareId),
}

/// UI mirror of one slot on the 6-Slot Execution Ring.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RingSlotView {
    pub kind: RingSlotKind,
    pub tier: u8,
    pub cooldown_pct: i32,
    pub linked_next: bool,
    pub pulsed: bool,
    pub locked: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChoiceView {
    pub kind: UpgradeKind,
    pub tier: u8,
    pub delta: i32,
}

impl Default for ChoiceView {
    fn default() -> Self {
        Self {
            kind: UpgradeKind::Stat(crate::data::Stat::MaxHp),
            tier: 0,
            delta: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OfferView {
    pub kind: OfferKind,
    pub price: i32,
    pub locked: bool,
    pub sold: bool,
}

impl Default for OfferView {
    fn default() -> Self {
        Self {
            kind: OfferKind::Item(ItemId::LifeStone, 1),
            price: 0,
            locked: false,
            sold: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WeaponView {
    pub def: WeaponId,
    pub tier: u8,
    pub cooldown_pct: i32,
}

impl Default for WeaponView {
    fn default() -> Self {
        Self {
            def: WeaponId::ShortClub,
            tier: 0,
            cooldown_pct: 0,
        }
    }
}

/// Read-only inventory entries retain the same identity and tier as in the simulation.
pub type ItemView = crate::sim::ItemInst;

/// Signature accent colour for each 3-piece Transformation (assembly FX + cinema plate).
pub fn transform_color(tag: TransformTag) -> Color {
    match tag {
        TransformTag::MemeCat => Color::rgb(218, 112, 255),
        TransformTag::AiCode => Color::rgb(76, 232, 255),
        TransformTag::SlackHeal => Color::rgb(255, 206, 84),
        TransformTag::HardwareOps => Color::rgb(255, 92, 68),
        TransformTag::CapitalDebt => Color::rgb(255, 168, 56),
        TransformTag::ElementalAlch => Color::rgb(68, 236, 178),
        TransformTag::VoidKernel => Color::rgb(154, 108, 255),
        TransformTag::CrunchOverdrive => Color::rgb(255, 78, 128),
    }
}

/// Timing milestones (`ms`) for the piece-by-piece 3D Transformation assembly cinematic.
pub const TRANSFORM_CINE_MS: u32 = 3_400;
pub const TRANSFORM_HEAD_START_MS: u32 = 450;
pub const TRANSFORM_HEAD_LOCK_MS: u32 = 780;
pub const TRANSFORM_BACK_START_MS: u32 = 1_100;
pub const TRANSFORM_BACK_LOCK_MS: u32 = 1_430;
pub const TRANSFORM_ORBIT_START_MS: u32 = 1_750;
pub const TRANSFORM_ORBIT_LOCK_MS: u32 = 2_080;
pub const TRANSFORM_HOLD_END_MS: u32 = 2_856;

/// A story beat the camera plays over the fight: a boss arriving, a boss
/// changing phase, a boss dying, or a 3-piece voxel transformation assembling.
/// `None` is the ordinary follow camera.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Cine {
    #[default]
    None,
    /// A boss has landed: the world slows, the camera visits it and a name
    /// card shows. `major` is a wave 5/10/15/20 boss rather than a mid-boss.
    BossIntro { boss: EnemyId, major: bool },
    /// A boss changed phase: a short punch toward it.
    PhaseBeat { boss: EnemyId, phase: u8 },
    /// A boss died: slow motion on the kill.
    BossDeath { boss: EnemyId },
    /// The telegraph second before a boss lands: WARNING stripe + edge arrow.
    BossWarn { boss: EnemyId },
    /// Non-blocking P0 dispatch story beat on Wave 1 (skippable, fades cleanly).
    StoryBeat { act: u8 },
    /// Piece-by-piece 3D hero transformation assembly showcase (skippable & toggleable).
    Transform { tag: TransformTag },
}

impl Cine {
    /// These shots replace the combat HUD. Warnings, phase punches and
    /// story beats leave the controls live.
    pub(crate) fn hides_hud(self) -> bool {
        matches!(
            self,
            Self::BossIntro { .. } | Self::BossDeath { .. } | Self::Transform { .. }
        )
    }
}

/// The small results view keeps the item page separate from the shop and
/// the larger desktop grid. Rotation must not discard the inspected group.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ResultsTab {
    #[default]
    Report,
    Gear(u16),
    Records,
}

/// A user action that would replace or remove a live checkpoint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunChange {
    New,
    Daily,
    Abandon,
}

#[model]
pub struct Game {
    #[observe]
    pub screen: Screen,
    #[observe]
    pub lang: Lang,
    #[observe]
    pub paused: bool,
    /// Player-controlled `2x` combat speed mode (steps sim cleanly in 2 physics-safe substeps).
    #[observe]
    pub fast_speed: bool,
    #[observe]
    pub stats_panel: bool,
    /// Last active input device (drives keycap/gamepad/touch prompts).
    #[observe]
    pub input_mode: InputMode,
    /// Focused menu item index for unified keyboard/gamepad navigation.
    #[observe]
    pub focus_index: u8,
    #[observe]
    pub frame: u32,
    /// Wall clock of the last tick: the time source every animated view reads.
    #[observe]
    pub clock_ms: u64,
    /// Language-switch thumb, eased toward the selected segment each tick.
    #[observe]
    pub lang_thumb: Fixed,
    /// When the logo was last kicked, for its hop.
    #[observe]
    pub logo_kick_ms: u64,
    /// When the current screen, and the arena phase under it, was entered:
    /// entrance animations count from here.
    #[observe]
    pub screen_ms: u64,
    #[observe]
    pub phase_ms: u64,
    /// Only a wave or floor entrance starts a title. Menus share the arena
    /// phase clock, so using that clock here would reannounce the same floor.
    #[observe]
    pub entry_title_ms: Option<u64>,
    #[observe]
    pub aftermath: Aftermath,
    /// When the shop was last rerolled: its offers deal in again from here.
    #[observe]
    pub reroll_ms: u64,
    last_screen: Option<Screen>,
    last_phase: Option<Phase>,
    #[observe]
    pub revision: u64,
    #[observe]
    pub selected_character: CharacterId,
    #[observe]
    pub selected_weapon: WeaponId,
    #[observe]
    pub selected_mode: RunMode,
    #[observe]
    pub selected_tainted: bool,
    /// Desktop clean-exit request read by the SDL host loop (ignored on web).
    #[observe]
    pub quit_requested: bool,
    /// Manual horizontal spin offset (degrees) for the right-side 3D showcase hero on Title.
    #[observe]
    pub title_showcase_yaw: Fixed,
    /// Highest splash choreography audio beat triggered (`0..=2`).
    splash_beat: u8,
    #[observe]
    pub full_map_open: bool,
    #[observe]
    pub route_forks: [RouteForkKind; 3],
    #[observe]
    pub selected_fork: u8,
    /// Local focus while comparing the three contracts. Back leaves the
    /// saved shop selection and inventory untouched.
    #[observe]
    pub route_picker: Option<u8>,
    /// Newly unlocked 3-piece Transformation banner tag & clock timestamp.
    #[observe]
    pub transform_banner_tag: Option<TransformTag>,
    #[observe]
    pub transform_banner_ms: u64,
    /// Bitmask of newly unlocked 3-piece transformations waiting to play their
    /// assembly cinematic on Arena entry (never drops a 2nd simultaneous unlock!).
    pub(crate) pending_transform_queue: u8,
    /// Most recently unlocked 3-piece transformation (drives multi-set chassis tint).
    pub(crate) latest_transform: Option<TransformTag>,
    /// Highest assembly beat fired (`0..=3`) during active `Cine::Transform`.
    transform_cine_stage: u8,
    /// Clean Architecture flawless Boss reward banner timestamp, bonus item & debt refactored.
    #[observe]
    pub clean_arch_banner_ms: u64,
    #[observe]
    pub clean_arch_reward_item: Option<ItemId>,
    #[observe]
    pub clean_arch_debt_cut: u8,
    /// Atrium Shopkeeper Robbery crimson alert banner timestamp.
    #[observe]
    pub shop_robbed_banner_ms: u64,
    /// 3F/4F Secret Closet Tainted awakening dark flashback banner timestamp & hero.
    #[observe]
    pub tainted_unlock_ms: u64,
    #[observe]
    pub tainted_unlock_char: Option<CharacterId>,
    #[observe]
    pub danger: u8,
    /// The camera's story beat, if one is playing.
    #[observe]
    pub cine: Cine,
    /// Encounter role captured when `cine` began, keeping special/co-boss callouts accurate.
    #[observe]
    pub cine_role: Option<crate::sim::BossRole>,
    #[observe]
    pub audit_reward: Option<AuditReward>,
    /// How long the beat has run, and how long it lasts, in milliseconds.
    #[observe]
    pub cine_ms: u32,
    #[observe]
    pub cine_len_ms: u32,
    /// Cached world focus for beats whose boss is not yet spawned (`BossWarn`)
    /// or has just been reaped (`BossDeath`).
    cine_target: Option<[Fixed; 2]>,
    /// Wave index that has already fired `BossWarn`, preventing repeat alarms.
    boss_warned_wave: u32,
    /// Last frame step duration in milliseconds (shared with `camera_follow`).
    pub last_step_ms: u32,
    /// RNG seed the next run starts from. Fresh on every run until a caller
    /// pins one with `set_run_seed`; a pinned seed replays exactly.
    pub run_seed: u64,
    /// Private PRNG state for unpinned 40-bit seeds (protects `run_seed` tests).
    seed_rng_state: u64,
    /// Whether `run_seed` was pinned via test/legacy `set_run_seed` (64-bit, `custom_seed = false`).
    seed_pinned: bool,
    /// Explicit player-pinned seed (`XXXX-XXXX`, CLI `--seed`, or clicked `?seed=` link).
    #[observe]
    pub pinned_seed: Option<u64>,
    /// True when the last submitted custom seed string failed validation.
    #[observe]
    pub seed_error: bool,
    /// Host fullscreen state mirrored for Settings UI & Wave 2 host adapters.
    #[observe]
    pub fullscreen: bool,
    /// Pending fullscreen toggle requested via `toggle_fullscreen`.
    pub(crate) pending_fullscreen_toggle: bool,
    /// World-axis hold latched on 3D -> 2D camera toggle: `(captured_input, captured_yaw)`.
    cam_exit_move_hold: Option<(crate::sim::MoveInput, Fixed)>,
    /// Transient Web `?seed=&mode=&d=` URL challenge (never mutates `Save` preferences).
    #[observe]
    pub pending_url_challenge: Option<crate::sim::seed::UrlChallenge>,
    /// True while transient mode/danger overrides from a clicked URL challenge are active.
    url_challenge_active: bool,
    /// Decoupled 6-ring damage & DPS telemetry synced on pause / non-Arena / throttled stats panel.
    #[observe]
    pub ring_telemetry: [SlotTelemetry; 6],
    /// Non-weapon-slot damage (reactions, actives, macros, turrets, sold slots, etc.).
    #[observe]
    pub other_damage: u64,
    /// Wall-clock deadline (`clock_ms`) while the "Copied!" feedback state is lit.
    #[observe]
    pub copy_feedback_until_ms: u64,
    /// Desktop/headless manual-copy modal fallback when OS clipboard write fails.
    #[observe]
    pub copy_modal_open: bool,
    /// Contextual Office Rumor index (`0..12`) chosen on entering Results.
    #[observe]
    pub results_rumor: Option<u8>,
    /// Selected KPI Heat Protocol modifiers configured in CharSelect (forced `NONE` on Daily).
    #[observe]
    pub kpi_protocol: KpiProtocol,
    /// True while the Tower Work Order choice modal is open (pauses `Sim::step`).
    #[observe]
    pub work_order_open: bool,
    /// Last Thermal Exit Receipt PNG export outcome (reset to `Idle` on new run / summary change).
    #[observe]
    pub receipt_png_status: ReceiptPngStatus,
    /// Last saved desktop Thermal Exit Receipt PNG file path for status/toast display.
    #[observe]
    pub receipt_png_path: String,
    /// True while the Staging Sandbox 6-Ring hot-swap drawer is expanded.
    #[observe]
    pub sandbox_drawer_open: bool,
    /// Selected 6-Ring slot (`0..6`) inside the Staging Sandbox hot-swap drawer.
    #[observe]
    pub sandbox_selected_slot: usize,
    pub(crate) pending_copy_text: String,
    pub(crate) pending_copy_request: bool,
    pub(crate) copy_serial: u64,
    #[observe]
    pub hud: HudView,
    #[observe]
    pub choices: [ChoiceView; 4],
    #[observe]
    pub offers: [OfferView; 4],
    #[observe]
    pub weapons: [WeaponView; 6],
    #[observe]
    pub weapon_count: u32,
    #[observe]
    pub ring_slots: [RingSlotView; 6],
    /// Selected ring slot index (`0..6`) for safe inspection, move, cast or sell.
    #[observe]
    pub selected_ring_slot: Option<u8>,
    /// True when the player explicitly armed 2-tap direct target swap on the 6-Ring.
    #[observe]
    pub ring_swap_armed: bool,
    #[observe]
    pub plan: Option<Plan>,
    #[observe]
    pub undo_order: Option<Undo>,
    #[observe]
    pub practice: Option<Exercise>,
    #[observe]
    pub practice_seconds: i32,
    #[observe]
    pub review_open: bool,
    #[observe]
    pub shift: Option<Shift>,
    #[observe]
    pub retry_result: Option<RetryResult>,
    pub(crate) proposal: Option<Box<Sim>>,
    origin: Option<Box<practice::Origin>>,
    /// A mouse placement preview. Never part of a saved run.
    #[observe]
    pub ring_drag: Option<crate::ui::circuit::RingDrag>,
    /// Selected owned item index (`0..items.len()`) for safe inspection / sell / melt.
    #[observe]
    pub selected_item_index: Option<usize>,
    /// Current page (`0..`) of owned items shown in the Shop inventory strip.
    #[observe]
    pub item_page: usize,
    #[observe]
    pub results_tab: ResultsTab,
    /// Remembered Tab 0 (`Market`) focus index so `Market -> Loadout -> Market` restores your exact spot.
    last_market_focus: u8,
    /// Up to 3 recent non-intrusive acquisition/fusion/clarity toasts (zero heap alloc).
    #[observe]
    pub toasts: [ToastEntry; 3],
    /// Per-reaction throttle timestamps (`ms`) so repeated puddle hits never spam toasts.
    reaction_toast_ms: [u64; 5],
    /// One immutable slice per inventory change. Keeping thousands of
    /// individual reactive child models active penalizes every arena tick.
    #[observe]
    pub items: Rc<[ItemView]>,
    #[observe]
    pub stats: [i32; STAT_COUNT],
    #[observe]
    pub reroll_cost: i32,
    #[observe]
    pub summary: Option<RunSummary>,
    /// What the run that just ended opened up; shown on the results screen.
    #[observe]
    pub unlocks: Unlocks,
    #[observe]
    pub autoplay: Autoplay,
    pub sim: Sim,
    pub input: InputState,
    pub fx: Fx,
    pub cues: CueQueue,
    combat_audio: crate::audio::CombatAudio,
    /// Persistent records and settings.
    pub save: SaveHandle,
    #[observe]
    pub can_resume: bool,
    #[observe]
    pub checkpoint_failed: bool,
    #[observe]
    pub pending_run_change: Option<RunChange>,
    #[observe]
    pub discard_selected: bool,
    pub(crate) checkpoints: crate::save::run::Checkpoints,
    before_defeat: Option<crate::save::BeforeDefeat>,
    /// Shared with the installed `I18n` resource; `set_lang` flips it.
    pub locale: Signal<Locale>,
    /// Per-instance UI signals and transient overlay state (no `thread_local!`).
    pub(crate) ui: crate::ui::state::UiState,
    /// Voxel stage for the results portrait: the dressed hero and its parts.
    pub portrait_stage: model!(owned StackStage),
    last_ms: u64,
    /// Sub-step remainder of the frame delta. `ms / 1000` is below one Q24.8
    /// step at high refresh rates, so carrying the remainder keeps game speed
    /// independent of the frame rate.
    dt_frac: Fixed64,
}

impl Game {
    pub(crate) fn attach_checkpoints(&mut self, backend: Option<crate::save::run::Shared>) {
        self.checkpoints = crate::save::run::Checkpoints::open(backend, self.sim.meta.runs);
        self.can_resume = self.checkpoints.preview.is_some();
        self.focus_index = self.default_title_focus();
    }

    fn enter_run(&mut self, restored: bool) {
        self.plan_cancel();
        self.undo_order = None;
        self.practice = None;
        self.review_open = false;
        self.shift = None;
        self.retry_result = None;
        self.origin = None;
        self.pending_run_change = None;
        self.aftermath = Aftermath::default();
        self.entry_title_ms = None;
        self.clear_cine();
        self.boss_warned_wave = 0;
        self.stats_panel = false;
        self.close_settings();
        self.meta_ui().update(|s| s.open = false);
        self.full_map_open = false;
        self.transform_banner_tag = None;
        self.transform_banner_ms = 0;
        self.pending_transform_queue = 0;
        self.latest_transform = None;
        self.transform_cine_stage = 0;
        self.clean_arch_banner_ms = 0;
        self.clean_arch_reward_item = None;
        self.clean_arch_debt_cut = 0;
        self.shop_robbed_banner_ms = 0;
        self.tainted_unlock_ms = 0;
        self.tainted_unlock_char = None;
        self.route_picker = None;
        self.selected_ring_slot = None;
        self.ring_swap_armed = false;
        self.ring_drag = None;
        self.selected_item_index = None;
        self.item_page = 0;
        self.toasts = [ToastEntry::default(); 3];
        self.reaction_toast_ms = [0; 5];
        self.summary = None;
        self.unlocks = Unlocks::default();
        self.copy_modal_open = false;
        self.results_rumor = None;
        self.work_order_open = false;
        self.receipt_png_status = ReceiptPngStatus::Idle;
        self.receipt_png_path.clear();
        self.sandbox_drawer_open = false;
        self.sandbox_selected_slot = 0;
        self.seed_error = false;
        self.cam_exit_move_hold = None;
        self.fx.reset_run();
        self.combat_audio = Default::default();
        self.before_defeat = None;
        self.last_phase = None;
        self.dt_frac = Fixed64::ZERO;
        self.screen = Screen::Arena;
        self.input.clear();
        self.last_ms = clock_now_ns() / 1_000_000;
        self.paused = restored && self.sim.phase == Phase::Arena;
        if restored {
            // Discard old UI state and camera motion. Never replay an unlock,
            // entrance or transformation just because the host restarted.
            if !self.sim.daily_run {
                self.selected_character = self.sim.config.character;
                self.selected_weapon = self.sim.config.weapon;
                self.selected_mode = self.sim.mode;
                self.selected_tainted = self.sim.tainted;
                self.danger = self.sim.config.danger;
                self.kpi_protocol = self.sim.kpi_protocol;
            } else {
                self.sim.set_kpi_protocol(KpiProtocol::NONE);
            }
            self.pinned_seed = if self.sim.custom_seed {
                Some(self.sim.config.seed)
            } else {
                None
            };
            self.hud.transformations = self.sim.transformations;
            self.fx
                .rig
                .restore(self.sim.in_third_person, self.sim.cam_yaw_rad);
            self.selected_fork = self.sim.route_fork.selected;
            if self.sim.boss_uid.is_some()
                || self
                    .sim
                    .hazards
                    .iter()
                    .any(|h| matches!(h.kind, crate::sim::HazardKind::Spawn(k, _) if k.def().boss))
            {
                self.boss_warned_wave = self.sim.wave;
            }
        } else {
            let protocol = if self.sim.daily_run {
                KpiProtocol::NONE
            } else {
                self.kpi_protocol
            };
            self.sim.set_kpi_protocol(protocol);
            self.checkpoints.begin();
            self.can_resume = false;
            self.sync_camera();
            if self.autoplay != Autoplay::All {
                self.cine = Cine::StoryBeat { act: 1 };
                self.cine_ms = 0;
                self.cine_len_ms = 5_500;
            }
        }
        if !self.sandbox_active() && self.sim.kpi_protocol.has(KpiProtocol::OTS_LOCK) {
            if !self.fx.rig.third_person {
                let facing = if restored {
                    self.sim.cam_yaw_rad
                } else {
                    self.sim.player.facing
                };
                self.fx.rig.restore(true, facing);
            }
            self.fx.rig.third_person = true;
            self.sim.in_third_person = true;
            self.sync_camera();
        }
        self.sync_ring_telemetry();
        self.refresh();
    }

    fn sync_camera(&mut self) {
        self.sim.in_third_person = self.fx.rig.third_person;
        let yaw = self.fx.rig.yaw();
        self.sim.cam_yaw_rad = Fixed::atan2(Fixed::cos_deg(yaw), Fixed::sin_deg(yaw));
    }

    fn autosave_run(&mut self, force: bool) {
        if self.practice.is_some() {
            return;
        }
        if self.screen != Screen::Arena
            || !matches!(self.sim.phase, Phase::Arena | Phase::Shop | Phase::LevelUp)
        {
            return;
        }
        if self
            .checkpoints
            .write(&self.sim, &self.save, self.clock_ms, force)
        {
            self.push_toast(ToastKind::CheckpointFailed);
        }
        self.checkpoint_failed = self.checkpoints.failed();
        // Keep the pause menu's retry action available even on the first write.
        self.can_resume = self.checkpoints.preview.is_some() || self.checkpoint_failed;
    }

    fn clear_run_save(&mut self) {
        self.checkpoints.finish();
        self.can_resume = false;
        self.checkpoint_failed = false;
    }

    pub fn new(locale: Signal<Locale>, save: SaveHandle) -> Self {
        let lang = Lang::from_locale(locale.get_untracked());
        let selected_character = CharacterId::ALL[0];
        let selected_weapon = selected_character.def().start_weapons[0];
        let mut sim = Sim::new(RunConfig {
            character: selected_character,
            weapon: selected_weapon,
            danger: 0,
            seed: DEFAULT_RUN_SEED,
        });
        // The collection screens read the live meta on the title screen, so the
        // save's snapshot has to be in place before the first paint — starting
        // a run is not what loads it.
        let mut selected_mode = RunMode::Tower;
        let mut selected_tainted = false;
        let mut danger = 0u8;
        let mut initial_char = selected_character;
        let mut initial_weapon = selected_weapon;
        if let Some(meta) = save.read(|s| MetaState::decode(&s.meta_bytes)) {
            sim.set_meta(meta);
            selected_mode = match meta.last_mode {
                1 => RunMode::Classic,
                3 => RunMode::BossRush,
                _ => RunMode::Tower,
            };
            if let Some(&c) = CharacterId::ALL.get(usize::from(meta.last_character))
                && meta.char_unlocked(c)
            {
                initial_char = c;
            }
            let starters = initial_char.def().start_weapons;
            if let Some(&w) = WeaponId::ALL.get(usize::from(meta.last_weapon))
                && starters.contains(&w)
            {
                initial_weapon = w;
            } else {
                initial_weapon = starters[0];
            }
            danger = meta.last_danger.min(5);
            selected_tainted = meta.last_tainted && meta.has_tainted(initial_char);
        }
        let has_runs = save.runs() > 0 || sim.meta.runs > 0;
        let initial_focus = if has_runs {
            TITLE_FOCUS_QUICK
        } else {
            TITLE_FOCUS_START
        };
        let mut game = Self {
            screen: Screen::Title,
            lang,
            paused: false,
            fast_speed: false,
            stats_panel: false,
            input_mode: InputMode::Keyboard,
            focus_index: initial_focus,
            frame: 0,
            clock_ms: 0,
            lang_thumb: if lang == Lang::En {
                Fixed::ONE
            } else {
                Fixed::ZERO
            },
            logo_kick_ms: 0,
            screen_ms: 0,
            phase_ms: 0,
            entry_title_ms: None,
            aftermath: Aftermath::default(),
            reroll_ms: 0,
            last_screen: None,
            last_phase: None,
            last_market_focus: 0,
            revision: 1,
            selected_character: initial_char,
            selected_weapon: initial_weapon,
            selected_mode,
            selected_tainted,
            quit_requested: false,
            title_showcase_yaw: Fixed::ZERO,
            splash_beat: 0,
            full_map_open: false,
            route_forks: [
                RouteForkKind::StandardSprint,
                RouteForkKind::EliteBounty,
                RouteForkKind::PantryIncident,
            ],
            selected_fork: 0,
            route_picker: None,
            transform_banner_tag: None,
            transform_banner_ms: 0,
            pending_transform_queue: 0,
            latest_transform: None,
            transform_cine_stage: 0,
            clean_arch_banner_ms: 0,
            clean_arch_reward_item: None,
            clean_arch_debt_cut: 0,
            shop_robbed_banner_ms: 0,
            tainted_unlock_ms: 0,
            tainted_unlock_char: None,
            danger,
            cine: Cine::None,
            cine_role: None,
            audit_reward: None,
            cine_ms: 0,
            cine_len_ms: 0,
            cine_target: None,
            boss_warned_wave: 0,
            last_step_ms: 16,
            run_seed: DEFAULT_RUN_SEED,
            seed_rng_state: DEFAULT_RUN_SEED,
            seed_pinned: false,
            pinned_seed: None,
            seed_error: false,
            fullscreen: false,
            pending_fullscreen_toggle: false,
            cam_exit_move_hold: None,
            pending_url_challenge: None,
            url_challenge_active: false,
            ring_telemetry: [SlotTelemetry::default(); 6],
            other_damage: 0,
            copy_feedback_until_ms: 0,
            copy_modal_open: false,
            results_rumor: None,
            kpi_protocol: KpiProtocol::NONE,
            work_order_open: false,
            receipt_png_status: ReceiptPngStatus::Idle,
            receipt_png_path: String::new(),
            sandbox_drawer_open: false,
            sandbox_selected_slot: 0,
            pending_copy_text: String::new(),
            pending_copy_request: false,
            copy_serial: 0,
            hud: HudView::default(),
            choices: [ChoiceView::default(); 4],
            offers: [OfferView::default(); 4],
            weapons: [WeaponView::default(); 6],
            weapon_count: 0,
            ring_slots: [RingSlotView::default(); 6],
            selected_ring_slot: None,
            ring_swap_armed: false,
            plan: None,
            undo_order: None,
            practice: None,
            practice_seconds: 0,
            review_open: false,
            shift: None,
            retry_result: None,
            proposal: None,
            origin: None,
            ring_drag: None,
            selected_item_index: None,
            item_page: 0,
            results_tab: ResultsTab::Report,
            toasts: [ToastEntry::default(); 3],
            reaction_toast_ms: [0; 5],
            items: Rc::default(),
            stats: sim.stats.values,
            reroll_cost: sim.reroll_cost(),
            summary: None,
            unlocks: Unlocks::default(),
            autoplay: Autoplay::Off,
            sim,
            input: InputState::default(),
            fx: Fx::new(),
            cues: CueQueue::default(),
            combat_audio: Default::default(),
            save,
            can_resume: false,
            checkpoint_failed: false,
            pending_run_change: None,
            discard_selected: false,
            checkpoints: Default::default(),
            before_defeat: None,
            locale,
            ui: crate::ui::state::UiState::default(),
            portrait_stage: StackStage::bounded(crate::view::arena::stage::PORTRAIT_CAPACITY)
                .into(),
            last_ms: 0,
            dt_frac: Fixed64::ZERO,
        };
        game.sync_hud();
        game.sync_menus();
        game
    }
}

#[model]
impl Game {
    /// Per-frame advance. `dt` is derived from the millisecond clock and clamped
    /// to 1/30 s. The simulation only steps while fighting in the arena.
    pub fn tick(&mut self, now_ms: u64) {
        let menu_tick = now_ms / MENU_TICK_MS != self.last_ms / MENU_TICK_MS;
        let frame_ms = now_ms.saturating_sub(self.last_ms);
        let elapsed_ms = frame_ms.min(MAX_STEP_MS) as u32;
        self.last_step_ms = elapsed_ms.max(1);
        let delta = Fixed64::from_int(elapsed_ms as i64) / Fixed64::from_int(1000) + self.dt_frac;
        let dt = delta.to_fixed();
        self.dt_frac = delta - Fixed64::from_fixed(dt);
        self.last_ms = now_ms;
        self.clock_ms = now_ms;
        // Keep the edit on wall time even below 30 FPS, but never skip a
        // whole beat when the host wakes up after a suspension.
        if self.tick_aftermath(frame_ms.min(100) as u32) {
            return;
        }
        if self.practice.is_some() {
            self.practice_tick(dt, elapsed_ms);
            return;
        }
        let screen_changed = self.last_screen != Some(self.screen);
        if screen_changed {
            self.last_screen = Some(self.screen);
            self.screen_ms = now_ms;
            self.focus_index = if self.screen == Screen::Title {
                self.default_title_focus()
            } else {
                0
            };
            if self.screen == Screen::Splash {
                self.splash_beat = 0;
            }
            if self.screen != Screen::Arena {
                self.clear_cine();
            }
        }
        if self.screen == Screen::Splash {
            let elapsed_splash = now_ms.saturating_sub(self.screen_ms);
            if elapsed_splash >= 1_240 && self.splash_beat < 1 {
                self.splash_beat = 1;
                self.cues.push(crate::audio::UI_MOVE);
            }
            if elapsed_splash >= 2_360 && self.splash_beat < 2 {
                self.splash_beat = 2;
                self.cues.push(crate::audio::UI_CONFIRM);
            }
            if elapsed_splash >= crate::ui::splash::SPLASH_DURATION_MS {
                self.skip_splash();
            }
        }
        if self.last_phase != Some(self.sim.phase) {
            self.last_phase = Some(self.sim.phase);
            self.route_picker = None;
            self.phase_ms = now_ms;
            self.focus_index = if self.sim.phase == Phase::Shop { 5 } else { 0 };
            if self.sim.phase == Phase::Shop {
                self.stats_panel = false;
                self.set_shop_tab(0);
                self.clear_shop_hover();
                self.last_market_focus = 0;
            }
            if self.sim.phase != Phase::Arena {
                self.clear_cine();
            }
        }
        let goal = if self.lang == Lang::En {
            Fixed::ONE
        } else {
            Fixed::ZERO
        };
        let slide = Fixed::from_ratio(elapsed_ms as i32, 140);
        self.lang_thumb = if self.lang_thumb < goal {
            (self.lang_thumb + slide).min(goal)
        } else {
            (self.lang_thumb - slide).max(goal)
        };
        self.frame = self.frame.wrapping_add(1);
        // `revision` is what invalidates every watching view, so bumping it
        // repaints the whole screen. The fight moves every frame and needs
        // that; a menu only drifts — embers, sway, breathing, the logo wave —
        // so it repaints on a coarse grid instead and the frames in between
        // cost nothing at all.
        if matches!(self.screen, Screen::Arena | Screen::Splash) || menu_tick || screen_changed {
            self.revision = self.revision.wrapping_add(1);
        }
        if self.screen == Screen::Arena
            && !self.paused
            && !self.work_order_open
            && self.input.focused
            && !self.input.suspended
        {
            let fast_combat =
                self.fast_speed && self.sim.phase == Phase::Arena && !self.blocks_sim_cine();
            let sub_steps = if fast_combat { 2usize } else { 1usize };
            self.fx
                .tick_scaled(elapsed_ms.saturating_mul(sub_steps as u32), elapsed_ms);
            let banter_unblocked = self.cine == Cine::None && self.sim.phase == Phase::Arena;
            if self.cine != Cine::None {
                self.cine_ms = self.cine_ms.saturating_add(elapsed_ms);
                self.tick_transform_cine_beats();
                if self.cine_ms >= self.cine_len_ms {
                    self.clear_cine();
                }
            }
            if banter_unblocked {
                self.fx.tick_boss_banter(elapsed_ms);
            }
            if matches!(self.cine, Cine::None | Cine::StoryBeat { .. })
                && self.sim.phase == Phase::Arena
                && self.pending_transform_queue != 0
                && let Some(tag) = TransformTag::ALL
                    .into_iter()
                    .find(|t| (self.pending_transform_queue & t.bit()) != 0)
            {
                self.pending_transform_queue &= !tag.bit();
                self.latest_transform = Some(tag);
                if self.save.read(|s| s.transform_cine) {
                    self.start_cine(Cine::Transform { tag }, TRANSFORM_CINE_MS);
                } else {
                    self.transform_banner_tag = Some(tag);
                    self.transform_banner_ms = self.clock_ms;
                }
            }
            if matches!(self.cine, Cine::None | Cine::StoryBeat { .. })
                && self.sim.phase == Phase::Arena
                && self.boss_warned_wave != self.sim.wave
                && let Some((boss, hx, hy)) = self.sim.hazards.iter().find_map(|h| match h.kind {
                    crate::sim::HazardKind::Spawn(k, _)
                        if k.def().boss && h.delay >= Fixed::from_ratio(4, 5) =>
                    {
                        Some((k, h.x, h.y))
                    }
                    _ => None,
                })
            {
                self.boss_warned_wave = self.sim.wave;
                self.cine_target = Some([hx, hy]);
                self.cine_role = Some(crate::sim::BossRole::Standard);
                self.start_cine(Cine::BossWarn { boss }, 2_200);
            }
            self.sim.cinematic = self.blocks_sim_cine();
            self.sync_cine_camera();

            let fighting = self.sim.phase == Phase::Arena;
            let locked_room = self.sim.tower.active_combat_room;
            let prev_boss_role = self.hud.boss_role;
            let mut hp_damaged = false;
            let mut trig_intro: Option<EnemyId> = None;
            let mut trig_phase: Option<(EnemyId, u8)> = None;
            let mut trig_death: Option<(EnemyId, crate::sim::BossRole, Fixed, Fixed)> = None;
            let mut audit = None;
            let mut player_hit = false;
            let mut shield_broke = false;
            let mut merged_this_tick = false;
            let mut pending_toasts = [ToastKind::None; 6];
            let mut pending_toast_n = 0usize;
            let mut regular_cues = [None; CUE_SLOTS];
            let mut regular_n = 0usize;
            if self.sim.phase == Phase::Arena {
                // Touch controls have no manual-aim toggle. A resumed keyboard
                // or controller run must never leave them locked to a stale point.
                if self.input_mode == InputMode::Touch {
                    self.sim.active.aim_mode = AimMode::Auto;
                }
                let manual = self.sim.active.aim_mode == AimMode::Manual;
                let look_delta = self.input.touch_look_delta_deg();
                if !look_delta.is_zero() {
                    self.fx.rig.turn_direct(look_delta);
                } else if self.input.stick.look_pointer_id.is_some() {
                    self.fx.rig.hold_drift();
                }
                let turn = self.input.camera_turn_rate(manual);
                if !turn.is_zero() {
                    self.fx.rig.turn(turn * Fixed::from_int(TURN_RATE) * dt);
                }
                self.input.consume_touch_turn();

                let move_input = match self.autoplay {
                    Autoplay::Off => self.player_move(),
                    // The bot already steers in world coordinates.
                    Autoplay::Move | Autoplay::All => crate::sim::bot_move(&self.sim),
                };
                if manual {
                    self.update_manual_aim();
                }
                self.sync_camera();
                let step_dt = dt * self.time_scale();
                // Layered tactile micro-hitstop (heavy crits, BSOD shatter, boss kills,
                // weakpoint hits). Skipped during cinematics or autoplay/bot tests;
                // intentionally preserved even when screen shake is disabled.
                let hitstopped = if self.fx.hitstop_ms > 0 {
                    if self.autoplay == Autoplay::Off && !self.blocks_sim_cine() {
                        self.fx.hitstop_ms = self.fx.hitstop_ms.saturating_sub(elapsed_ms);
                        true
                    } else {
                        self.fx.hitstop_ms = 0;
                        false
                    }
                } else {
                    false
                };
                // Physics-safe 2x sub-stepping: runs 2 equal sim steps and drains
                // events between sub-steps so fire-rate, dodge windows, collision,
                // and MAX_EVENTS stay 100% lossless!
                for sub in 0..if hitstopped { 0 } else { sub_steps } {
                    if sub > 0 && (self.sim.phase != Phase::Arena || self.blocks_sim_cine()) {
                        break;
                    }
                    self.sim
                        .step_with_focus(step_dt, move_input, self.aim_input());
                    let step_hp_hit = self.sim.hp_hit_pending;
                    hp_damaged |= step_hp_hit;
                    for (event, contact) in self.sim.drain_with_contacts() {
                        self.fx.ingest_contact(&event, contact);
                        let suppress_plain = matches!(
                            event,
                            SimEvent::BossSpawned { .. }
                                | SimEvent::EnemyKilled { boss: true, .. }
                                | SimEvent::PlayerHit { .. }
                                | SimEvent::ShieldBroken { .. }
                                | SimEvent::PlayerDied
                                | SimEvent::WaveCleared { .. }
                        );
                        if !suppress_plain
                            && !self.combat_audio.collect(&event, contact)
                            && let Some(cue) = crate::audio::cue_for(&event)
                            && regular_n < CUE_SLOTS
                        {
                            regular_cues[regular_n] = Some(cue);
                            regular_n += 1;
                        }
                        match event {
                            SimEvent::FloorEntered { .. } => {
                                // The elevator changes the arena without going
                                // through a menu. Preserve its phase clock too.
                                self.phase_ms = now_ms;
                                self.entry_title_ms = Some(now_ms);
                                self.fx.clear_boss_banter();
                            }
                            SimEvent::WaveStarted { .. } => {
                                self.entry_title_ms = Some(now_ms);
                                self.fx.clear_boss_banter();
                            }
                            SimEvent::PlayerHit { amount, x, y } => {
                                player_hit = true;
                                self.fx.player_hit_number(
                                    amount.round().to_int().max(1),
                                    x,
                                    y,
                                    !step_hp_hit,
                                );
                            }
                            SimEvent::ShieldBroken { .. } => shield_broke = true,
                            SimEvent::WeaponMerged { weapon, tier } => {
                                merged_this_tick = true;
                                if pending_toast_n < pending_toasts.len() {
                                    pending_toasts[pending_toast_n] =
                                        ToastKind::WeaponMerged { weapon, tier };
                                    pending_toast_n += 1;
                                }
                                if regular_n < CUE_SLOTS {
                                    regular_cues[regular_n] = Some(crate::audio::SHOP_BUY);
                                    regular_n += 1;
                                }
                            }
                            SimEvent::Recycled(receipt)
                                if pending_toast_n < pending_toasts.len() =>
                            {
                                pending_toasts[pending_toast_n] = ToastKind::Recycled(receipt);
                                pending_toast_n += 1;
                            }
                            SimEvent::CrateOpened { item, tier } => {
                                if pending_toast_n < pending_toasts.len() {
                                    pending_toasts[pending_toast_n] =
                                        ToastKind::ItemGained { item, tier };
                                    pending_toast_n += 1;
                                }
                                if regular_n < CUE_SLOTS {
                                    regular_cues[regular_n] = Some(crate::audio::CRATE);
                                    regular_n += 1;
                                }
                            }
                            SimEvent::MiddlewareInstalled { id, tier, slot } => {
                                if pending_toast_n < pending_toasts.len() {
                                    pending_toasts[pending_toast_n] =
                                        ToastKind::MiddlewareInstalled { id, tier, slot };
                                    pending_toast_n += 1;
                                }
                            }
                            SimEvent::PedestalClaimed {
                                kind, kept: true, ..
                            } => {
                                let tk = match kind {
                                    OfferKind::Weapon(weapon, tier) if !merged_this_tick => {
                                        ToastKind::WeaponGained { weapon, tier }
                                    }
                                    OfferKind::Item(item, tier) => {
                                        ToastKind::ItemGained { item, tier }
                                    }
                                    OfferKind::ActiveArtifact(id) => {
                                        ToastKind::ActiveEquipped { id }
                                    }
                                    _ => ToastKind::None,
                                };
                                if tk != ToastKind::None && pending_toast_n < pending_toasts.len() {
                                    pending_toasts[pending_toast_n] = tk;
                                    pending_toast_n += 1;
                                }
                            }
                            SimEvent::RingFull => {
                                if pending_toast_n < pending_toasts.len() {
                                    pending_toasts[pending_toast_n] = ToastKind::RingFull;
                                    pending_toast_n += 1;
                                }
                            }
                            SimEvent::SurfaceReaction { kind, .. } => {
                                if pending_toast_n < pending_toasts.len() {
                                    pending_toasts[pending_toast_n] =
                                        ToastKind::SurfaceReaction(kind);
                                    pending_toast_n += 1;
                                }
                            }
                            SimEvent::VoidArtifactAbsorbed { artifact } => {
                                if pending_toast_n < pending_toasts.len() {
                                    pending_toasts[pending_toast_n] =
                                        ToastKind::VoidAbsorbed(artifact);
                                    pending_toast_n += 1;
                                }
                            }
                            SimEvent::VoidStatsBoosted { stacks } => {
                                if pending_toast_n < pending_toasts.len() {
                                    pending_toasts[pending_toast_n] =
                                        ToastKind::VoidBoosted(stacks);
                                    pending_toast_n += 1;
                                }
                            }
                            SimEvent::MacroGained { macro_id } => {
                                if pending_toast_n < pending_toasts.len() {
                                    pending_toasts[pending_toast_n] =
                                        ToastKind::MacroGained { id: macro_id };
                                    pending_toast_n += 1;
                                }
                            }
                            SimEvent::PropSurprise { kind, .. }
                                if matches!(
                                    kind,
                                    PropSurpriseKind::Jackpot
                                        | PropSurpriseKind::GearPedestal
                                        | PropSurpriseKind::Ambush
                                        | PropSurpriseKind::AmbushElite
                                ) =>
                            {
                                if pending_toast_n < pending_toasts.len() {
                                    pending_toasts[pending_toast_n] = ToastKind::PropSurprise(kind);
                                    pending_toast_n += 1;
                                }
                            }
                            SimEvent::BossSpawned { kind } => {
                                // Simultaneous twins share one intro. The first
                                // spawn owns the main HP bar until it dies.
                                trig_intro.get_or_insert(kind);
                            }
                            SimEvent::BossPhase { kind, phase } => {
                                crate::haptics::queue(crate::haptics::BOSS_IMPACT);
                                trig_phase = Some((kind, phase));
                            }
                            SimEvent::JustDodge { .. } => {
                                crate::haptics::queue(crate::haptics::JUST_DODGE);
                            }
                            SimEvent::WeakpointHit { .. } => {
                                self.fx.hitstop_ms = self.fx.hitstop_ms.max(28);
                                crate::haptics::queue(crate::haptics::HapticPulse {
                                    low: 0x3800,
                                    high: 0x9000,
                                    duration_ms: 45,
                                    phone_ms: 12,
                                });
                            }
                            SimEvent::BossStaggered { .. } => {
                                crate::haptics::queue(crate::haptics::BOSS_IMPACT);
                            }
                            SimEvent::TransformationUnlocked { .. } => {
                                crate::haptics::queue(crate::haptics::TRANSFORM);
                            }
                            SimEvent::SecretWallBreached { .. } | SimEvent::OomFusion { .. } => {
                                crate::haptics::queue(crate::haptics::MAJOR_BREACH);
                            }
                            SimEvent::CollectorDefeated {
                                x,
                                y,
                                reward,
                                converted_materials,
                                ..
                            } => {
                                let payout = if converted_materials > 0 {
                                    AuditReward::Materials(converted_materials)
                                } else {
                                    AuditReward::Item(reward)
                                };
                                audit = Some((x, y, payout));
                            }
                            SimEvent::EnemyKilled {
                                boss: true,
                                kind,
                                x,
                                y,
                                ..
                            } => {
                                let role = if prev_boss_role != crate::sim::BossRole::Standard
                                    && prev_boss_role != crate::sim::BossRole::DebtCollector
                                {
                                    prev_boss_role
                                } else {
                                    crate::sim::BossRole::Standard
                                };
                                trig_death = Some((kind, role, x, y));
                            }
                            SimEvent::CleanArchitectureReward {
                                reward_item,
                                debt_refactored,
                                ..
                            } => {
                                self.clean_arch_banner_ms = self.clock_ms.max(1);
                                self.clean_arch_reward_item = reward_item;
                                self.clean_arch_debt_cut = debt_refactored;
                            }
                            SimEvent::ShopRobbed { .. } => {
                                self.shop_robbed_banner_ms = self.clock_ms.max(1);
                            }
                            SimEvent::TaintedUnlocked { character } => {
                                self.tainted_unlock_ms = self.clock_ms.max(1);
                                self.tainted_unlock_char = Some(character);
                            }
                            SimEvent::InternEvent { kind, level, .. }
                                if pending_toast_n < pending_toasts.len() =>
                            {
                                pending_toasts[pending_toast_n] =
                                    ToastKind::InternBeat { kind, level };
                                pending_toast_n += 1;
                            }
                            SimEvent::FacilityUsed {
                                kind: crate::sim::PropKind::PerformanceRoulette,
                                outcome: 4,
                                ..
                            } if pending_toast_n < pending_toasts.len() => {
                                pending_toasts[pending_toast_n] = ToastKind::RoulettePenalty;
                                pending_toast_n += 1;
                            }
                            _ => {}
                        }
                    }
                }
            } else if self.autoplay == Autoplay::All {
                crate::sim::bot_menu(&mut self.sim);
            }
            // Dynamically couple third-person pitch, elevation, look-ahead, and
            // framing zoom to any live Boss in the active room (works in both
            // Auto and Manual aim modes and during Boss cinematics).
            let boss_framing = self.boss_framing_3d();
            self.fx.rig.update_boss_framing(elapsed_ms, boss_framing);
            // Left alone (and not actively steering movement or holding look),
            // the camera eases gently toward wherever the fight is.
            if !self.has_camera_cine() {
                let raw_move = self.input.move_input();
                let player_moving = self.autoplay == Autoplay::Off
                    && (!raw_move.x.is_zero() || !raw_move.y.is_zero() || self.input.stick.active);
                let holding_look = self.input.stick.look_pointer_id.is_some();
                if player_moving || holding_look {
                    // Pause auto-drift while moving or touching look so the 3D
                    // camera never swerves the player's left-stick direction mid-dodge.
                    self.fx.rig.hold_drift();
                } else if self.sim.active.aim_mode == AimMode::Auto
                    && !matches!(
                        self.aim_input(),
                        AimInput::Direction(_) | AimInput::Steer(_)
                    )
                {
                    let threat = self.threat();
                    self.fx.rig.drift(elapsed_ms, threat);
                }
            } else if let Some([bx, by]) = self.cine_focus() {
                let [px, py] = self.player_pos();
                // Camera heading 0 deg looks along +z (+y in sim), 90 deg along +x.
                let deg = Fixed::atan2(bx - px, by - py) * Fixed::from_int(180) / Fixed::PI;
                self.fx.rig.cine_look(deg, elapsed_ms);
            }
            // Drain any residual events emitted outside `Phase::Arena` (e.g. menu/bot actions).
            for (event, contact) in self.sim.drain_with_contacts() {
                self.fx.ingest_contact(&event, contact);
                if matches!(event, SimEvent::FloorEntered { .. }) {
                    self.phase_ms = now_ms;
                    self.entry_title_ms = Some(now_ms);
                    self.fx.clear_boss_banter();
                }
                if matches!(event, SimEvent::WaveStarted { .. }) {
                    self.entry_title_ms = Some(now_ms);
                    self.fx.clear_boss_banter();
                }
                if let SimEvent::Recycled(receipt) = event
                    && pending_toast_n < pending_toasts.len()
                {
                    pending_toasts[pending_toast_n] = ToastKind::Recycled(receipt);
                    pending_toast_n += 1;
                }
                if !self.combat_audio.collect(&event, contact)
                    && let Some(cue) = crate::audio::cue_for(&event)
                    && regular_n < CUE_SLOTS
                {
                    regular_cues[regular_n] = Some(cue);
                    regular_n += 1;
                }
            }
            for tk in pending_toasts.into_iter().take(pending_toast_n) {
                self.push_toast(tk);
            }
            // Trigger at most one highest-priority beat per tick so audio cues
            // never duplicate or stomp each other.
            if self.sim.phase == Phase::Defeat {
                // The lethal hit wins even on a simultaneous boss kill.
                self.clear_cine();
                self.fx.clear_boss_banter();
            } else if let Some((x, y, payout)) = audit {
                // The collector uses the Tyrant hull. Keep the encounter role
                // from the event, since the live HP bar may now name a twin.
                self.audit_reward = Some(payout);
                self.cine_role = Some(crate::sim::BossRole::DebtCollector);
                self.cine_target = Some([x, y]);
                self.fx.clear_boss_banter();
                self.start_cine(
                    Cine::BossDeath {
                        boss: EnemyId::Tyrant,
                    },
                    2_600,
                );
            } else if let Some((kind, role, x, y)) = trig_death {
                self.audit_reward = None;
                self.cine_role = Some(role);
                self.cine_target = Some([x, y]);
                self.fx.clear_boss_banter();
                self.start_cine(Cine::BossDeath { boss: kind }, 2_600);
            } else if let Some(kind) = trig_intro {
                let role = self
                    .sim
                    .boss_uid
                    .and_then(|uid| {
                        self.sim
                            .enemies
                            .iter()
                            .find(|e| e.uid == uid && e.kind == kind)
                    })
                    .or_else(|| {
                        self.sim
                            .enemies
                            .iter()
                            .rev()
                            .find(|e| e.alive && e.kind == kind)
                    })
                    .map(|e| e.boss_role)
                    .unwrap_or(crate::sim::BossRole::Standard);
                self.cine_role = Some(role);
                self.cine_target = None;
                let major = self.sim.tower.active || matches!(self.sim.wave, 5 | 10 | 15 | 20);
                self.start_cine(
                    Cine::BossIntro { boss: kind, major },
                    if major { 3_800 } else { 2_800 },
                );
                self.fx.trigger_boss_banter(kind, role, 1);
            } else if let Some((kind, phase)) = trig_phase {
                // `SimEvent::BossPhase` uses 0-based phase (1 = Phase 2, 2 = Phase 3);
                // `Cine::PhaseBeat` and Boss Banter use 1-based phase (2 or 3).
                let role = self
                    .sim
                    .boss_uid
                    .and_then(|uid| {
                        self.sim
                            .enemies
                            .iter()
                            .find(|e| e.uid == uid && e.kind == kind)
                    })
                    .or_else(|| {
                        self.sim
                            .enemies
                            .iter()
                            .find(|e| e.alive && e.kind == kind && e.phase == phase)
                    })
                    .or_else(|| {
                        self.sim
                            .enemies
                            .iter()
                            .rev()
                            .find(|e| e.alive && e.kind == kind)
                    })
                    .map(|e| e.boss_role)
                    .unwrap_or(crate::sim::BossRole::Standard);
                let beat_phase = phase.saturating_add(1);
                self.cine_role = Some(role);
                self.start_cine(
                    Cine::PhaseBeat {
                        boss: kind,
                        phase: beat_phase,
                    },
                    2_200,
                );
                self.fx.trigger_boss_banter(kind, role, beat_phase);
                if let Some([bx, by]) = self.cine_focus() {
                    self.fx
                        .cine_phase(fixed(bx), fixed(by), boss_color(kind), phase);
                }
            }
            for cue in regular_cues.into_iter().take(regular_n).flatten() {
                self.cues.push(cue);
            }
            self.combat_audio.flush(now_ms, &mut self.cues);
            // High-priority hero hurt & shield-break feedback: always placed at
            // the front of the cue queue so the 3-cue per-frame budget never
            // swallows player damage feedback behind routine gunfire/pickups.
            if hp_damaged || player_hit || shield_broke {
                if hp_damaged {
                    crate::haptics::queue(crate::haptics::PLAYER_HP_HIT);
                }
                let hero = self.sim.config.character;
                if shield_broke {
                    if hp_damaged {
                        self.cues
                            .push_front(crate::audio::player_hurt_cue(hero, false));
                    }
                    self.cues.push_front(crate::audio::shield_break_cue());
                } else {
                    self.cues
                        .push_front(crate::audio::player_hurt_cue(hero, !hp_damaged));
                }
            }
            if self.autoplay == Autoplay::Off {
                crate::haptics::flush(self.input_mode, now_ms);
            }
            if fighting
                && (self.sim.phase != Phase::Arena
                    || (locked_room.is_some() && self.sim.tower.active_combat_room.is_none()))
            {
                self.begin_aftermath();
            }
            // Re-sync immediately so the newly started cinematic takes effect
            // on the very same frame (zero 1-frame camera/sim lag).
            self.sim.cinematic = self.blocks_sim_cine();
            self.sync_cine_camera();
            if !self.save.read(|s| s.shake) {
                self.fx.shake = 0.0;
            }
            let hp_frac = if self.sim.player.max_hp > Fixed::ZERO {
                self.sim.player.hp / self.sim.player.max_hp
            } else {
                Fixed::ZERO
            };
            self.fx.sync_hero_hp_trail(hp_frac, elapsed_ms);
            self.sync_hud();
            if self.sim.phase == Phase::Arena
                && !hp_damaged
                && !player_hit
                && !shield_broke
                && let Some(cue) =
                    crate::audio::low_hp_warning(self.hud.hp, self.hud.max_hp, self.frame)
            {
                self.cues.push_front(cue);
            }
            self.sync_menus();
            self.check_run_end();
            self.autosave_run(false);
        }
    }

    /// Hands steering (and, with `All`, menu decisions) to the built-in bot.
    pub fn set_autoplay(&mut self, mode: Autoplay) {
        self.autoplay = mode;
    }

    /// Swap between the top-down and the third-person camera.
    pub fn toggle_camera(&mut self) {
        let entering_3d = !self.fx.rig.third_person;
        if !entering_3d
            && !self.sandbox_active()
            && self.sim.kpi_protocol.has(KpiProtocol::OTS_LOCK)
        {
            return;
        }
        if entering_3d {
            self.cam_exit_move_hold = None;
        } else {
            let cur_move = self.input.move_input();
            if !cur_move.x.is_zero() || !cur_move.y.is_zero() {
                self.cam_exit_move_hold = Some((cur_move, self.fx.rig.yaw()));
            } else {
                self.cam_exit_move_hold = None;
            }
        }
        let boss_framing = self.boss_framing_3d();
        let facing = if entering_3d
            && let Some(bf) = boss_framing
            && bf.dist >= Fixed::from_int(36)
        {
            // Point the initial 3D camera straight at the active Boss so
            // pressing `V` opens directly into a Boss-framed shot.
            Fixed::from_int(90) - bf.heading
        } else {
            self.sim.player.facing * Fixed::from_int(180) / Fixed::PI
        };
        self.fx.rig.toggle(facing);
        self.fx
            .rig
            .snap_boss_framing(if entering_3d { boss_framing } else { None });
        self.input.stick.aim_active = false;
        self.input.stick.aim_pointer_id = None;
        self.input.stick.aim_axis = [Fixed::ZERO; 2];
        self.input.stick.look_pointer_id = None;
        self.input.stick.look_turn = Fixed::ZERO;
        self.input.stick.look_delta_deg = Fixed::ZERO;
        self.input.stick.look_dragging = false;
        self.sync_camera();
        if self.screen == Screen::Arena && self.sim.phase == Phase::Arena && !self.paused {
            self.sim.cam_shift_slow = Fixed::from_ratio(35, 100);
        }
        self.cues.push(crate::audio::UI_MOVE);
    }

    /// Smooth 180-degree third-person quick-turn (`KeyX` / Gamepad `X` fallback /
    /// 3D touch button). No-op in top-down view or while on its 260ms cooldown.
    pub fn trigger_quick_turn(&mut self) {
        if self.fx.rig.quick_turn_180() {
            self.sync_camera();
            self.cues.push(crate::audio::UI_MOVE);
        }
    }

    #[model(local)]
    fn player_move(&mut self) -> crate::sim::MoveInput {
        let input = self.input.move_input();
        if self.fx.rig.third_person {
            self.cam_exit_move_hold = None;
            return Self::camera_relative(input, self.fx.rig.yaw());
        }
        // During a 3D -> 2D camera spring transition, smoothly hold/blend world
        // movement axes until the player changes directional input or the spring
        // passes 75% (`blend <= 0.25`) so held forward motion never snaps sideways.
        if let Some((held_in, held_yaw)) = self.cam_exit_move_hold {
            let blend = self.fx.rig.blend().clamp(Fixed::ZERO, Fixed::ONE);
            let progress = Fixed::ONE - blend;
            let input_zero = input.x.is_zero() && input.y.is_zero();
            let dot = input.x * held_in.x + input.y * held_in.y;
            let len_sq = input.x * input.x + input.y * input.y;
            let held_sq = held_in.x * held_in.x + held_in.y * held_in.y;
            let changed_dir =
                input_zero || dot <= Fixed::ZERO || dot * dot < len_sq * held_sq * Fixed::HALF;
            if changed_dir || progress >= Fixed::from_ratio(3, 4) {
                self.cam_exit_move_hold = None;
            } else {
                let t = (progress * 4 / 3).clamp(Fixed::ZERO, Fixed::ONE);
                let ease = t * t * (Fixed::from_int(3) - t * 2);
                let eff_yaw = held_yaw * (Fixed::ONE - ease);
                return Self::camera_relative(input, eff_yaw);
            }
        }
        input
    }

    #[model(local)]
    pub(crate) fn held_aim(&self) -> Option<crate::sim::MoveInput> {
        if self.autoplay != Autoplay::Off {
            return None;
        }
        if self.input_mode == InputMode::Gamepad && self.fx.rig.third_person {
            // In 3D over-the-shoulder view the gamepad right stick rotates
            // `camera_yaw`; only D-pad / arrows override directional aim.
            self.input.dpad.axis().or_else(|| self.input.arrows.axis())
        } else {
            self.input.aim_axis(self.input_mode)
        }
    }

    fn aim_input(&self) -> AimInput {
        if let Some(axis) = self.held_aim() {
            let world_dir = Self::camera_relative(axis, self.fx.rig.yaw());
            let gamepad_stick_override = self.input_mode == InputMode::Gamepad
                && !self.fx.rig.third_person
                && self.input.dpad.axis().is_none()
                && self.input.analog_aim_override().is_some();
            return if self.input_mode == InputMode::Touch || gamepad_stick_override {
                AimInput::Steer(world_dir)
            } else {
                AimInput::Direction(world_dir)
            };
        }
        if self.input_mode == InputMode::Touch && self.autoplay == Autoplay::Off {
            return AimInput::Touch;
        }
        AimInput::Free
    }

    #[model(local)]
    pub(crate) fn update_manual_aim(&mut self) {
        use crate::view::arena::camera;
        let player = [self.sim.player.x, self.sim.player.y];
        let (bw, bh) = self.sim.world_bounds();
        let [x, y] = self.input.analog_aim;
        let target = if self.input_mode == InputMode::Gamepad && self.fx.rig.third_person {
            match self.aim_input() {
                AimInput::Direction(dir) | AimInput::Steer(dir) => {
                    let ray = [dir.x, dir.y].map(|v| f64::from(v.to_f32()) * 220.0);
                    Some(camera::clip_aim(player, ray, [bw, bh]))
                }
                _ => {
                    // In 3D Manual Aim with Gamepad, right-stick `rx` turns the
                    // 3D camera yaw while the reticle tracks the forward tactical
                    // aim band and `ry` fine-tunes forward aim depth.
                    let fwd = Self::camera_relative(
                        crate::sim::MoveInput {
                            x: Fixed::ZERO,
                            y: Fixed::ONE,
                        },
                        self.fx.rig.yaw(),
                    );
                    let dist = (220.0 + f64::from(y.to_f32()) * 110.0).clamp(90.0, 340.0);
                    let ray = [fwd.x, fwd.y].map(|v| f64::from(v.to_f32()) * dist);
                    Some(camera::clip_aim(player, ray, [bw, bh]))
                }
            }
        } else {
            let direction = match self.aim_input() {
                AimInput::Direction(dir) | AimInput::Steer(dir) => Some(dir),
                _ if !x.is_zero() || !y.is_zero() => Some(Self::camera_relative(
                    crate::sim::MoveInput { x, y },
                    self.fx.rig.yaw(),
                )),
                _ => None,
            };
            if let Some(dir) = direction {
                let ray = [dir.x, dir.y].map(|v| f64::from(v.to_f32()) * 220.0);
                Some(camera::clip_aim(player, ray, [bw, bh]))
            } else if self.input.pointer_present && self.input_mode == InputMode::Keyboard {
                camera::pointer_aim(
                    self.fx.camera(),
                    self.fx.view_rect,
                    self.input.pointer,
                    player,
                    [bw, bh],
                )
            } else {
                None
            }
        };
        if let Some([x, y]) = target {
            self.sim.set_manual_aim(x, y);
        }
    }

    /// Rotate a screen-relative move (right, forward) into world axes for a
    /// camera heading `yaw`: right is (cos, -sin) and forward (sin, cos).
    fn camera_relative(input: crate::sim::MoveInput, yaw: Fixed) -> crate::sim::MoveInput {
        let (s, c) = (Fixed::sin_deg(yaw), Fixed::cos_deg(yaw));
        crate::sim::MoveInput {
            x: input.x * c + input.y * s,
            y: -input.x * s + input.y * c,
        }
    }

    /// Live Boss geometry for dynamic third-person camera pitch & framing.
    pub(crate) fn boss_framing_3d(&self) -> Option<crate::view::arena::camera::BossFraming3D> {
        let (px, pz) = (self.sim.player.x, self.sim.player.y);
        let is_primary_boss = |e: &crate::sim::Enemy| {
            e.alive
                && self.sim.tower.live_at(e.x, e.y)
                && (e.kind.def().boss || e.boss_role != crate::sim::BossRole::Standard)
                && e.boss_role != crate::sim::BossRole::Phantom
        };
        let boss = self
            .sim
            .boss_uid
            .and_then(|uid| {
                self.sim
                    .enemies
                    .iter()
                    .find(|e| e.uid == uid && is_primary_boss(e))
            })
            .or_else(|| {
                self.sim
                    .enemies
                    .iter()
                    .filter(|e| is_primary_boss(e))
                    .min_by_key(|e| {
                        let dx = (e.x - px).to_f32();
                        let dz = (e.y - pz).to_f32();
                        (dx * dx + dz * dz).to_bits()
                    })
            })?;
        let dx = boss.x - px;
        let dz = boss.y - pz;
        let dist = Fixed::from_f32(dx.to_f32().hypot(dz.to_f32()));
        let heading = if dist >= Fixed::from_int(8) {
            Fixed::atan2(dx, dz) * Fixed::from_int(180) / Fixed::PI
        } else {
            self.fx.rig.heading()
        };
        let mut top_y = crate::view::models::enemy_height(boss);
        if boss.kind == EnemyId::MilkFrogKing && boss.state == crate::sim::AiState::Dash {
            let p = (boss.state_time / crate::sim::enemies::BOSS_CHARGE_DURATION)
                .clamp(Fixed::ZERO, Fixed::ONE);
            top_y += Fixed::sin_rad(p * Fixed::PI) * Fixed::from_int(44);
        }
        Some(crate::view::arena::camera::BossFraming3D {
            dist,
            top_y,
            heading,
        })
    }

    /// Where the fight is: the 30° sector around the player that holds the most
    /// enemies (a live non-phantom boss counts for 24, an elite for 3), refined
    /// to the mean direction of that sector and its neighbours. `None` while
    /// nothing is alive in the active room.
    fn threat(&self) -> Option<Threat> {
        const SECTORS: usize = 12;
        let (px, pz) = (self.sim.player.x, self.sim.player.y);
        let mut dirs = [(Fixed::ZERO, Fixed::ZERO); SECTORS];
        for (i, dir) in dirs.iter_mut().enumerate() {
            let degrees = Fixed::from_int(i as i32 * 30);
            *dir = (Fixed::cos_deg(degrees), Fixed::sin_deg(degrees));
        }
        let mut weight = [Fixed::ZERO; SECTORS];
        let mut sum = [(Fixed::ZERO, Fixed::ZERO); SECTORS];
        let mut has_boss = false;
        for enemy in &self.sim.enemies {
            if !enemy.alive || !self.sim.tower.live_at(enemy.x, enemy.y) {
                continue;
            }
            let (dx, dz) = (enemy.x - px, enemy.y - pz);
            if dx * dx + dz * dz < Fixed::from_int(256) {
                continue;
            }
            let mut sector = 0;
            let mut best = Fixed::MIN;
            for (i, dir) in dirs.iter().enumerate() {
                let dot = dx * dir.0 + dz * dir.1;
                if dot > best {
                    best = dot;
                    sector = i;
                }
            }
            let is_boss = (enemy.kind.def().boss
                || enemy.boss_role != crate::sim::BossRole::Standard)
                && enemy.boss_role != crate::sim::BossRole::Phantom;
            let w = if is_boss {
                has_boss = true;
                Fixed::from_int(24)
            } else if enemy.elite {
                Fixed::from_int(3)
            } else {
                Fixed::ONE
            };
            weight[sector] += w;
            sum[sector] = (sum[sector].0 + dx * w, sum[sector].1 + dz * w);
        }
        let mut top = 0;
        for i in 1..SECTORS {
            if weight[i] > weight[top] {
                top = i;
            }
        }
        if weight[top].is_zero() {
            return None;
        }
        let (mut sx, mut sz) = (Fixed::ZERO, Fixed::ZERO);
        for offset in [SECTORS - 1, 0, 1] {
            let i = (top + offset) % SECTORS;
            sx += sum[i].0;
            sz += sum[i].1;
        }
        // The camera looks along (sin yaw, cos yaw) in (x, z).
        let heading = Fixed::atan2(sx, sz) * Fixed::from_int(180) / Fixed::PI;
        Some(Threat {
            sector: top as u8,
            heading,
            boss: has_boss,
        })
    }

    /// Sound cues raised by the last tick.
    #[model(local)]
    pub fn take_cues(&mut self) -> [Option<CueId>; CUE_SLOTS] {
        // FloorEntered and WaveStarted can announce the same entrance.
        // Compare after scaling direct menu IDs, keeping the priority order
        // and all three dispatch slots available for distinct sounds.
        let mut unique = [None; CUE_SLOTS];
        let mut count = 0;
        for id in self.cues.take().into_iter().flatten() {
            let cue = Some(id);
            if !unique[..count].contains(&cue) {
                unique[count] = cue;
                count += 1;
            }
        }
        unique
    }

    pub fn set_input_mode(&mut self, mode: InputMode) {
        if self.input_mode != mode {
            self.input_mode = mode;
        }
    }

    pub fn set_focus_index(&mut self, index: u8) {
        if self.focus_index != index {
            self.focus_index = index;
        }
    }

    pub fn toggle_stats(&mut self) {
        if self.screen == Screen::Arena {
            self.stats_panel = !self.stats_panel;
            self.cues.push(crate::audio::UI_MOVE);
        }
    }

    /// Unified semantic action dispatcher shared by keyboard, gamepad and touch.
    #[model(local)]
    pub fn dispatch_action(&mut self, action: UiAction) -> bool {
        if self.aftermath.holding() {
            if matches!(action, UiAction::Confirm | UiAction::PrimaryConfirm) {
                self.skip_aftermath();
            }
            return true;
        }
        if self.practice.is_none() && self.plan_action(action) {
            return true;
        }
        if self.practice.is_some() && matches!(action, UiAction::Back | UiAction::Pause) {
            if self.practice == Some(Exercise::Sandbox) && self.sandbox_drawer_open {
                self.sandbox_drawer_open = false;
                self.cues.push(crate::audio::UI_MOVE);
            } else {
                self.finish_practice();
            }
            return true;
        }
        if self.ring_drag.take().is_some() && action == UiAction::Back {
            return true;
        }
        if self.pending_run_change.is_some() {
            match action {
                UiAction::Back | UiAction::Pause => self.resolve_run_change(false),
                UiAction::Confirm | UiAction::PrimaryConfirm => {
                    self.resolve_run_change(self.discard_selected)
                }
                UiAction::Nav(dir) => {
                    let discard = matches!(dir, NavDir::Right | NavDir::Down);
                    if self.discard_selected != discard {
                        self.discard_selected = discard;
                        self.cues.push(crate::audio::UI_MOVE);
                    }
                }
                _ => {}
            }
            return true;
        }
        // 1. Settings overlay takes top priority (can open from Title or Pause).
        if self.settings_ui().get().open {
            match action {
                UiAction::Back => {
                    if crate::ui::settings::cancel_capture(self) {
                        return true;
                    }
                    self.close_settings();
                    // Return focus to the primary Start/Quick/Resume action instead of
                    // leaving it stranded on the Settings button.
                    self.focus_index = if self.screen == Screen::Title {
                        self.default_title_focus()
                    } else {
                        0
                    };
                    self.cues.push(crate::audio::UI_MOVE);
                }
                UiAction::Pause => {
                    crate::ui::settings::cancel_capture(self);
                    self.close_settings();
                    self.focus_index = if self.screen == Screen::Title {
                        self.default_title_focus()
                    } else {
                        0
                    };
                    self.cues.push(crate::audio::UI_MOVE);
                }
                UiAction::TabPrev => crate::ui::settings::step_tab(self, -1),
                UiAction::TabNext => crate::ui::settings::step_tab(self, 1),
                UiAction::PagePrev => crate::ui::settings::step_keybind_page(self, -1),
                UiAction::PageNext => crate::ui::settings::step_keybind_page(self, 1),
                UiAction::Nav(NavDir::Up) => {
                    let prev = self.focus_index;
                    self.focus_index = self.focus_index.saturating_sub(1);
                    if self.focus_index != prev {
                        self.cues.push(crate::audio::UI_MOVE);
                    }
                }
                UiAction::Nav(NavDir::Down) => {
                    let prev = self.focus_index;
                    let max_row = crate::ui::settings::row_count_for(self.settings_ui().get())
                        .saturating_sub(1);
                    self.focus_index = (self.focus_index + 1).min(max_row);
                    if self.focus_index != prev {
                        self.cues.push(crate::audio::UI_MOVE);
                    }
                }
                UiAction::Nav(NavDir::Left) => {
                    crate::ui::settings::step_row(self, self.focus_index, -1);
                }
                UiAction::Nav(NavDir::Right) => {
                    crate::ui::settings::step_row(self, self.focus_index, 1);
                }
                UiAction::Confirm | UiAction::PrimaryConfirm => {
                    crate::ui::settings::confirm_row(self, self.focus_index);
                }
                _ => {}
            }
            return true;
        }

        // 2. Codex / Achievements overlay.
        if self.meta_ui().get().open {
            return crate::ui::codex::handle_meta_action(self, action);
        }

        // 3. Screen-level routing.
        match self.screen {
            Screen::Splash => match action {
                UiAction::Confirm | UiAction::PrimaryConfirm | UiAction::Back | UiAction::Pause => {
                    self.skip_splash();
                    true
                }
                _ => {
                    let elapsed = self.clock_ms.saturating_sub(self.screen_ms);
                    if elapsed >= crate::ui::splash::SPLASH_GUARD_MS {
                        self.skip_splash();
                    }
                    true
                }
            },
            Screen::Title => match action {
                UiAction::OpenCodex => {
                    self.meta_ui().update(|s| s.show(false));
                    self.cues.push(crate::audio::UI_MOVE);
                    true
                }
                UiAction::OpenAchievements | UiAction::Secondary => {
                    self.meta_ui().update(|s| s.show(true));
                    self.cues.push(crate::audio::UI_MOVE);
                    true
                }
                UiAction::Reroll => {
                    self.meta_ui().update(|s| s.show_records());
                    self.cues.push(crate::audio::UI_MOVE);
                    true
                }
                UiAction::ToggleStats => {
                    self.set_lang(self.lang.toggle());
                    self.cues.push(crate::audio::UI_MOVE);
                    true
                }
                UiAction::OpenSettings | UiAction::Pause => {
                    self.open_settings();
                    self.cues.push(crate::audio::UI_MOVE);
                    true
                }
                UiAction::TabPrev => {
                    let prev = match self.selected_mode {
                        RunMode::BossRush => RunMode::Classic,
                        RunMode::Classic | RunMode::Tower => RunMode::Tower,
                    };
                    self.set_mode(prev);
                    true
                }
                UiAction::TabNext => {
                    let next = match self.selected_mode {
                        RunMode::Tower => RunMode::Classic,
                        RunMode::Classic | RunMode::BossRush => RunMode::BossRush,
                    };
                    self.set_mode(next);
                    true
                }
                UiAction::Nav(dir) => {
                    match dir {
                        NavDir::Down => {
                            self.step_title_focus(1);
                        }
                        NavDir::Up => {
                            self.step_title_focus(-1);
                        }
                        NavDir::Left => {
                            self.clear_title_hover();
                            let prev = match self.selected_mode {
                                RunMode::BossRush => RunMode::Classic,
                                RunMode::Classic | RunMode::Tower => RunMode::Tower,
                            };
                            self.set_mode(prev);
                        }
                        NavDir::Right => {
                            self.clear_title_hover();
                            let next = match self.selected_mode {
                                RunMode::Tower => RunMode::Classic,
                                RunMode::Classic | RunMode::BossRush => RunMode::BossRush,
                            };
                            self.set_mode(next);
                        }
                    }
                    true
                }
                UiAction::PrimaryConfirm => {
                    if self.focus_index == TITLE_FOCUS_MODE {
                        if self.has_quick_deploy() {
                            self.quick_deploy();
                        } else {
                            self.confirm();
                            self.cues.push(crate::audio::UI_CONFIRM);
                        }
                    } else {
                        self.activate_title_focus();
                    }
                    true
                }
                UiAction::Confirm => {
                    self.activate_title_focus();
                    true
                }
                _ => false,
            },
            Screen::CharSelect => match action {
                UiAction::Nav(dir) => {
                    let step = match dir {
                        NavDir::Left => -1,
                        NavDir::Right => 1,
                        NavDir::Up => -(CHAR_SELECT_PER_ROW as isize),
                        NavDir::Down => CHAR_SELECT_PER_ROW as isize,
                    };
                    self.char_select_step(step);
                    true
                }
                UiAction::Secondary | UiAction::Reroll => {
                    self.toggle_tainted();
                    true
                }
                UiAction::TabPrev => {
                    if self.danger > 0 {
                        self.set_danger(self.danger - 1);
                        self.cues.push(crate::audio::UI_MOVE);
                    }
                    true
                }
                UiAction::TabNext => {
                    if self.danger < 5 {
                        self.set_danger(self.danger + 1);
                        self.cues.push(crate::audio::UI_MOVE);
                    }
                    true
                }
                UiAction::Confirm | UiAction::PrimaryConfirm => {
                    self.confirm();
                    self.cues.push(crate::audio::UI_CONFIRM);
                    true
                }
                UiAction::Back => {
                    self.screen = Screen::Title;
                    self.focus_index = self.default_title_focus();
                    self.cues.push(crate::audio::UI_MOVE);
                    true
                }
                _ => false,
            },
            Screen::WeaponSelect => match action {
                UiAction::Nav(dir) => {
                    let pool = self.selected_character.def().start_weapons;
                    if let Some(pos) = pool.iter().position(|w| *w == self.selected_weapon) {
                        let next = match dir {
                            NavDir::Left | NavDir::Up => pos.saturating_sub(1),
                            NavDir::Right | NavDir::Down => {
                                (pos + 1).min(pool.len().saturating_sub(1))
                            }
                        };
                        if next != pos {
                            self.select_weapon(pool[next]);
                            self.cues.push(crate::audio::UI_MOVE);
                        }
                    }
                    true
                }
                UiAction::Confirm | UiAction::PrimaryConfirm => {
                    self.confirm();
                    self.cues.push(crate::audio::UI_CONFIRM);
                    true
                }
                UiAction::Back => {
                    self.screen = Screen::CharSelect;
                    self.cues.push(crate::audio::UI_MOVE);
                    true
                }
                _ => false,
            },
            Screen::Arena => {
                if self.ring_swap_armed && self.pick_ring_target(action) {
                    return true;
                }
                if self.paused {
                    let ring_base = crate::ui::circuit::RING_FOCUS_BASE;
                    match action {
                        UiAction::Nav(NavDir::Up) => {
                            let prev = self.focus_index;
                            if prev >= ring_base {
                                self.focus_index = 4;
                            } else if prev == 5 {
                                self.focus_index = 1;
                            } else {
                                self.focus_index = prev.saturating_sub(1);
                            }
                            if self.focus_index != prev {
                                self.ui.pause_abandon_armed.set(false);
                                self.cues.push(crate::audio::UI_MOVE);
                            }
                            true
                        }
                        UiAction::Nav(NavDir::Down) => {
                            let prev = self.focus_index;
                            if prev == 5 {
                                self.focus_index = 3;
                            } else if prev < 4 {
                                self.focus_index = prev + 1;
                            } else if prev == 4 {
                                self.focus_index = ring_base;
                                self.selected_ring_slot = Some(0);
                                self.ring_swap_armed = false;
                            }
                            if self.focus_index != prev {
                                self.ui.pause_abandon_armed.set(false);
                                self.cues.push(crate::audio::UI_MOVE);
                            }
                            true
                        }
                        UiAction::Nav(NavDir::Left | NavDir::Right)
                            if self.can_resume && matches!(self.focus_index, 2 | 5) =>
                        {
                            self.focus_index = if self.focus_index == 2 { 5 } else { 2 };
                            self.cues.push(crate::audio::UI_MOVE);
                            true
                        }
                        UiAction::Nav(NavDir::Left) if self.focus_index == 3 => {
                            self.set_lang(Lang::Zh);
                            self.cues.push(crate::audio::UI_MOVE);
                            true
                        }
                        UiAction::Nav(NavDir::Right) if self.focus_index == 3 => {
                            self.set_lang(Lang::En);
                            self.cues.push(crate::audio::UI_MOVE);
                            true
                        }
                        UiAction::Nav(NavDir::Left) if self.focus_index == 4 => {
                            if self.fast_speed {
                                self.toggle_speed();
                            }
                            true
                        }
                        UiAction::Nav(NavDir::Right) if self.focus_index == 4 => {
                            if !self.fast_speed {
                                self.toggle_speed();
                            }
                            true
                        }
                        UiAction::Nav(NavDir::Left) if self.focus_index >= ring_base => {
                            let slot = (self.focus_index - ring_base).min(5);
                            let next = (slot + 5) % 6;
                            self.focus_index = ring_base + next;
                            self.selected_ring_slot = Some(next);
                            self.ring_swap_armed = false;
                            self.cues.push(crate::audio::UI_MOVE);
                            true
                        }
                        UiAction::Nav(NavDir::Right) if self.focus_index >= ring_base => {
                            let slot = (self.focus_index - ring_base).min(5);
                            let next = (slot + 1) % 6;
                            self.focus_index = ring_base + next;
                            self.selected_ring_slot = Some(next);
                            self.ring_swap_armed = false;
                            self.cues.push(crate::audio::UI_MOVE);
                            true
                        }
                        UiAction::TabPrev => {
                            if self.focus_index >= ring_base || self.selected_ring_slot.is_some() {
                                self.move_ring_slot(-1);
                                if let Some(s) = self.selected_ring_slot {
                                    self.focus_index = ring_base + s;
                                }
                            } else {
                                self.toggle_pause_compact_tab();
                                self.cues.push(crate::audio::UI_MOVE);
                            }
                            true
                        }
                        UiAction::TabNext => {
                            if self.focus_index >= ring_base || self.selected_ring_slot.is_some() {
                                self.move_ring_slot(1);
                                if let Some(s) = self.selected_ring_slot {
                                    self.focus_index = ring_base + s;
                                }
                            } else {
                                self.toggle_pause_compact_tab();
                                self.cues.push(crate::audio::UI_MOVE);
                            }
                            true
                        }
                        UiAction::PrimaryConfirm => {
                            self.toggle_pause();
                            self.cues.push(crate::audio::UI_CONFIRM);
                            true
                        }
                        UiAction::Confirm => {
                            if self.focus_index >= ring_base {
                                let slot = usize::from((self.focus_index - ring_base).min(5));
                                if self.ring_swap_armed {
                                    self.tap_ring_slot(slot);
                                    if let Some(s) = self.selected_ring_slot {
                                        self.focus_index = ring_base + s;
                                    }
                                } else {
                                    self.selected_ring_slot = Some(slot as u8);
                                    self.toggle_ring_swap_arm();
                                }
                                return true;
                            }
                            match self.focus_index {
                                1 => {
                                    self.open_settings();
                                    self.cues.push(crate::audio::UI_MOVE);
                                }
                                2 if self.can_resume => self.save_to_title(),
                                2 | 5 => {
                                    if !self.can_resume && !self.ui.pause_abandon_armed.get() {
                                        self.ui.pause_abandon_armed.set(true);
                                        self.cues.push(crate::audio::UI_MOVE);
                                    } else {
                                        self.ui.pause_abandon_armed.set(false);
                                        self.request_run_change(RunChange::Abandon);
                                    }
                                }
                                3 => {
                                    self.set_lang(self.lang.toggle());
                                    self.cues.push(crate::audio::UI_MOVE);
                                }
                                4 => {
                                    self.toggle_speed();
                                }
                                _ => {
                                    self.toggle_pause();
                                    self.cues.push(crate::audio::UI_CONFIRM);
                                }
                            }
                            true
                        }
                        UiAction::ToggleStats => {
                            self.toggle_stats();
                            true
                        }
                        UiAction::Back | UiAction::Pause => {
                            self.toggle_pause();
                            self.cues.push(crate::audio::UI_MOVE);
                            true
                        }
                        _ => false,
                    }
                } else if self.work_order_open {
                    match action {
                        UiAction::Nav(dir) => {
                            let prev = self.focus_index.min(2);
                            let next = match dir {
                                NavDir::Up | NavDir::Left => prev.saturating_sub(1),
                                NavDir::Down | NavDir::Right => (prev + 1).min(2),
                            };
                            if next != prev {
                                self.focus_index = next;
                                self.cues.push(crate::audio::UI_MOVE);
                            }
                            true
                        }
                        UiAction::Confirm | UiAction::PrimaryConfirm => {
                            self.resolve_work_order(self.focus_index.min(2));
                            true
                        }
                        UiAction::Back | UiAction::Pause => {
                            self.close_work_order();
                            true
                        }
                        _ => true,
                    }
                } else if self.sim.phase == Phase::LevelUp {
                    match action {
                        UiAction::Nav(dir) => {
                            let prev = self.focus_index.min(3);
                            let stride = crate::ui::levelup::columns() as u8;
                            let step = if stride == 4 { 1 } else { stride };
                            let next = match dir {
                                NavDir::Left => prev.saturating_sub(1),
                                NavDir::Right => (prev + 1).min(3),
                                NavDir::Up => prev.saturating_sub(step),
                                NavDir::Down => (prev + step).min(3),
                            };
                            self.focus_index = next;
                            if next != prev {
                                self.cues.push(crate::audio::UI_MOVE);
                            }
                            true
                        }
                        UiAction::Confirm | UiAction::PrimaryConfirm => {
                            self.choose_upgrade(usize::from(self.focus_index.min(3)));
                            self.cues.push(crate::audio::UI_CONFIRM);
                            true
                        }
                        UiAction::Secondary => {
                            self.skip_upgrade();
                            true
                        }
                        UiAction::Back => {
                            if self.stats_panel {
                                self.stats_panel = false;
                                self.cues.push(crate::audio::UI_MOVE);
                            }
                            true
                        }
                        UiAction::Pause => {
                            self.toggle_pause();
                            true
                        }
                        UiAction::ToggleStats => {
                            self.toggle_stats();
                            true
                        }
                        _ => false,
                    }
                } else if self.sim.phase == Phase::Shop {
                    self.dispatch_shop_action(action)
                } else if self.full_map_open {
                    match action {
                        UiAction::Back
                        | UiAction::Pause
                        | UiAction::ToggleFullMap
                        | UiAction::InteractTertiary
                        | UiAction::Confirm => {
                            self.toggle_full_map();
                            true
                        }
                        _ => true,
                    }
                } else {
                    match action {
                        UiAction::InteractPrimary => {
                            self.interact_primary();
                            true
                        }
                        UiAction::InteractSecondary => {
                            if self.hud.context_prompt != ContextPrompt::None {
                                self.interact_secondary();
                            } else if self.fx.rig.third_person {
                                self.trigger_quick_turn();
                            }
                            true
                        }
                        UiAction::InteractTertiary => {
                            if matches!(
                                self.hud.context_prompt,
                                ContextPrompt::GlitchRift {
                                    can_void_404: true,
                                    can_prod_b2: true,
                                    ..
                                }
                            ) {
                                self.interact_tertiary();
                            } else if self.stats_panel {
                                self.toggle_stats();
                            } else {
                                self.dash();
                            }
                            true
                        }
                        UiAction::ToggleFullMap => {
                            if self.sim.tower.active {
                                self.toggle_full_map();
                            } else {
                                self.toggle_stats();
                            }
                            true
                        }
                        UiAction::ToggleCamera => {
                            self.toggle_camera();
                            true
                        }
                        UiAction::QuickTurn => {
                            self.trigger_quick_turn();
                            true
                        }
                        UiAction::Dash => {
                            self.dash();
                            true
                        }
                        UiAction::UseActive => {
                            self.use_active();
                            true
                        }
                        UiAction::UseMacro => {
                            self.use_macro();
                            true
                        }
                        UiAction::CycleTarget => crate::input::target::select(self, None),
                        UiAction::ToggleAim => {
                            self.toggle_aim();
                            true
                        }
                        UiAction::Back if self.stats_panel => {
                            self.stats_panel = false;
                            self.cues.push(crate::audio::UI_MOVE);
                            true
                        }
                        UiAction::Pause | UiAction::Back => {
                            self.toggle_pause();
                            true
                        }
                        UiAction::ToggleStats => {
                            self.toggle_stats();
                            true
                        }
                        _ => false,
                    }
                }
            }
            Screen::Results => {
                if self.review_open {
                    match action {
                        UiAction::Back | UiAction::Pause => self.close_review(),
                        UiAction::PrimaryConfirm | UiAction::Confirm | UiAction::Secondary => {
                            self.start_exercise()
                        }
                        _ => {}
                    }
                    return true;
                }
                if action == UiAction::Secondary && self.has_review() {
                    self.open_review();
                    return true;
                }
                let can_revive = self.sim.can_hotfix_revive();
                match action {
                    UiAction::Nav(dir) => {
                        let prev = self.focus_index;
                        let in_row = can_revive && crate::ui::results::compact();
                        let next = match dir {
                            NavDir::Right if in_row && prev == 0 => 2,
                            NavDir::Left if in_row && prev == 1 => 2,
                            NavDir::Up if can_revive => 2,
                            NavDir::Down if prev == 2 => 0,
                            NavDir::Left | NavDir::Up => 0,
                            NavDir::Right | NavDir::Down => 1,
                        };
                        self.focus_index = next;
                        if next != prev {
                            self.cues.push(crate::audio::UI_MOVE);
                        }
                        true
                    }
                    UiAction::Reroll if can_revive => {
                        self.hotfix_revive();
                        true
                    }
                    UiAction::PrimaryConfirm => {
                        self.confirm();
                        self.cues.push(crate::audio::UI_CONFIRM);
                        true
                    }
                    UiAction::Confirm => {
                        if self.focus_index == 2 && can_revive {
                            self.hotfix_revive();
                        } else if self.focus_index == 1 {
                            self.back_to_title();
                            self.cues.push(crate::audio::UI_MOVE);
                        } else {
                            self.confirm();
                            self.cues.push(crate::audio::UI_CONFIRM);
                        }
                        true
                    }
                    UiAction::TabPrev | UiAction::TabNext => {
                        let next = action == UiAction::TabNext;
                        if crate::ui::results::compact() {
                            use ResultsTab::*;
                            let last = crate::ui::results::last_gear_page(self.sim.items.len());
                            self.show_results_tab(match (self.results_tab, next) {
                                (Report, true) => Gear(0),
                                (Records, false) => Gear(last),
                                (Gear(i), true) if i < last => Gear(i + 1),
                                (Gear(i), false) if i > 0 => Gear(i - 1),
                                (Gear(_), true) | (Report, false) => Records,
                                _ => Report,
                            });
                        } else {
                            self.step_item_page(if next { 1 } else { -1 }, 18);
                        }
                        true
                    }
                    UiAction::Back => {
                        self.back_to_title();
                        self.cues.push(crate::audio::UI_MOVE);
                        true
                    }
                    _ => false,
                }
            }
        }
    }

    /// Two-tab Shop navigation shared by keyboard & gamepad:
    /// - Tab 0 (`Market`): Offers (`0..=3`) <-> Workbench (`34..=36`) <-> Classic Route Forks (`40..=42`) <-> Footer (`4` Reroll, `5` Next Wave).
    /// - Tab 1 (`Loadout`): 6-Ring (`10..=15`) <-> 2×6 Owned Items Grid (`20..=31`, auto-paging across 12-tile pages) <-> Footer (`4` Back to Market, `5` Next Wave).
    /// - `Tab` / Gamepad `View` toggles tabs from anywhere; `RB`/`E` on Tab 0 enters Loadout; `B` on Tab 1 returns to Market.
    #[model(local)]
    fn dispatch_shop_action(&mut self, action: UiAction) -> bool {
        if action == UiAction::CycleTarget && self.route_picker.is_none() {
            self.preview_focused();
            return true;
        }
        use crate::ui::circuit::RING_FOCUS_BASE;
        use crate::ui::shop::{
            ITEMS_GRID_COLS, ITEMS_PER_PAGE_WIDE, SHOP_FOCUS_BOX, SHOP_FOCUS_DEBT,
            SHOP_FOCUS_FORK_BASE, SHOP_FOCUS_ITEM_BASE, SHOP_FOCUS_MERGE,
        };

        if let Some(slot) = self.route_picker {
            match action {
                UiAction::Nav(dir) => {
                    let step = match dir {
                        NavDir::Left | NavDir::Up => 2,
                        NavDir::Right | NavDir::Down => 1,
                    };
                    self.route_picker = Some((slot + step) % 3);
                    self.cues.push(crate::audio::UI_MOVE);
                }
                UiAction::Confirm | UiAction::PrimaryConfirm => self.start_route(usize::from(slot)),
                UiAction::Back | UiAction::Pause => self.close_routes(),
                _ => {}
            }
            return true;
        }

        let tab = self.shop_tab();
        let has_items = !self.sim.items.is_empty();
        let has_forks = crate::sim::route_fork::offers_routes(self.sim.tower.active, self.sim.wave);
        let per_page = ITEMS_PER_PAGE_WIDE;
        let cols = ITEMS_GRID_COLS as u8;
        let page_count = self.sim.items.len().div_ceil(per_page).max(1);
        let visible_items_on_page = |current: usize, count: usize| -> u8 {
            let pages = count.div_ceil(per_page).max(1);
            let page = current.min(pages - 1);
            count.saturating_sub(page * per_page).min(per_page) as u8
        };

        match action {
            UiAction::Nav(dir) => {
                self.clear_shop_hover();
                let prev = self.focus_index;
                let prev_page = self.item_page;
                let item_len = self.sim.items.len();
                let vis = visible_items_on_page(self.item_page, item_len);
                let next = if tab == 0 {
                    match dir {
                        NavDir::Left => match prev {
                            0..=3 => prev.saturating_sub(1),
                            34..=36 => SHOP_FOCUS_BOX + (prev - SHOP_FOCUS_BOX).saturating_sub(1),
                            40..=42 => {
                                SHOP_FOCUS_FORK_BASE
                                    + (prev - SHOP_FOCUS_FORK_BASE).saturating_sub(1)
                            }
                            4 | 5 => 4,
                            _ => 0,
                        },
                        NavDir::Right => match prev {
                            0..=3 => (prev + 1).min(3),
                            34..=36 => SHOP_FOCUS_BOX + ((prev - SHOP_FOCUS_BOX) + 1).min(2),
                            40..=42 => {
                                SHOP_FOCUS_FORK_BASE + ((prev - SHOP_FOCUS_FORK_BASE) + 1).min(2)
                            }
                            4 | 5 => 5,
                            _ => 3,
                        },
                        NavDir::Up => match prev {
                            // Entering Shop starts on Next Wave (5): 1 tap Up goes right to Offers!
                            4 => 0,
                            5 => 3,
                            0..=3 => prev,
                            34..=36 => (prev - SHOP_FOCUS_BOX).min(3),
                            40..=42 => SHOP_FOCUS_BOX + (prev - SHOP_FOCUS_FORK_BASE).min(2),
                            _ => 0,
                        },
                        NavDir::Down => match prev {
                            0..=3 => SHOP_FOCUS_BOX + (prev * 3 / 4).min(2),
                            34..=36 => {
                                if has_forks {
                                    SHOP_FOCUS_FORK_BASE + (prev - SHOP_FOCUS_BOX).min(2)
                                } else if prev >= SHOP_FOCUS_MERGE {
                                    5
                                } else {
                                    4
                                }
                            }
                            40..=42 => {
                                if prev >= SHOP_FOCUS_FORK_BASE + 2 {
                                    5
                                } else {
                                    4
                                }
                            }
                            4 | 5 => 0,
                            _ => 5,
                        },
                    }
                } else {
                    match dir {
                        NavDir::Left => match prev {
                            10..=15 => RING_FOCUS_BASE + ((prev - RING_FOCUS_BASE) + 5) % 6,
                            20..=31 => {
                                let slot = prev - SHOP_FOCUS_ITEM_BASE;
                                if slot > 0 {
                                    prev - 1
                                } else if self.item_page > 0 {
                                    self.item_page -= 1;
                                    self.revision = self.revision.wrapping_add(1);
                                    let last_slot = visible_items_on_page(self.item_page, item_len)
                                        .saturating_sub(1);
                                    SHOP_FOCUS_ITEM_BASE + last_slot
                                } else {
                                    prev
                                }
                            }
                            4 | 5 => 4,
                            _ => RING_FOCUS_BASE,
                        },
                        NavDir::Right => match prev {
                            10..=15 => RING_FOCUS_BASE + ((prev - RING_FOCUS_BASE) + 1) % 6,
                            20..=31 => {
                                let slot = prev - SHOP_FOCUS_ITEM_BASE;
                                let max_slot = vis.saturating_sub(1);
                                if slot < max_slot {
                                    prev + 1
                                } else if self.item_page + 1 < page_count {
                                    self.item_page += 1;
                                    self.revision = self.revision.wrapping_add(1);
                                    SHOP_FOCUS_ITEM_BASE
                                } else {
                                    prev
                                }
                            }
                            4 | 5 => 5,
                            _ => RING_FOCUS_BASE,
                        },
                        NavDir::Up => match prev {
                            10..=15 => prev,
                            20..=31 => {
                                let slot = prev - SHOP_FOCUS_ITEM_BASE;
                                if slot >= cols {
                                    SHOP_FOCUS_ITEM_BASE + (slot - cols)
                                } else {
                                    RING_FOCUS_BASE + slot.min(5)
                                }
                            }
                            4 | 5 => {
                                if vis > cols {
                                    SHOP_FOCUS_ITEM_BASE + if prev == 5 { vis - 1 } else { cols }
                                } else if vis > 0 {
                                    SHOP_FOCUS_ITEM_BASE + if prev == 5 { vis - 1 } else { 0 }
                                } else {
                                    RING_FOCUS_BASE + if prev == 5 { 5 } else { 0 }
                                }
                            }
                            _ => RING_FOCUS_BASE,
                        },
                        NavDir::Down => match prev {
                            10..=15 => {
                                if vis > 0 {
                                    let col = (prev - RING_FOCUS_BASE).min(cols - 1);
                                    SHOP_FOCUS_ITEM_BASE + col.min(vis - 1)
                                } else if prev >= RING_FOCUS_BASE + 3 {
                                    5
                                } else {
                                    4
                                }
                            }
                            20..=31 => {
                                let slot = prev - SHOP_FOCUS_ITEM_BASE;
                                if slot < cols && vis > cols {
                                    SHOP_FOCUS_ITEM_BASE + (slot + cols).min(vis - 1)
                                } else if (slot % cols) >= 3 {
                                    5
                                } else {
                                    4
                                }
                            }
                            4 | 5 => RING_FOCUS_BASE,
                            _ => RING_FOCUS_BASE,
                        },
                    }
                };
                self.focus_index = next;
                // Keep live inspector synced to whatever section holds keyboard/gamepad focus!
                if tab == 1 && (RING_FOCUS_BASE..RING_FOCUS_BASE + 6).contains(&next) {
                    self.selected_item_index = None;
                    self.selected_ring_slot = Some(next - RING_FOCUS_BASE);
                    self.ring_swap_armed = false;
                } else if tab == 1
                    && (SHOP_FOCUS_ITEM_BASE..SHOP_FOCUS_ITEM_BASE + per_page as u8).contains(&next)
                {
                    let page = self.item_page;
                    let idx = page * per_page + usize::from(next - SHOP_FOCUS_ITEM_BASE);
                    if idx < self.sim.items.len() {
                        self.selected_ring_slot = None;
                        self.ring_swap_armed = false;
                        self.selected_item_index = Some(idx);
                    }
                } else {
                    self.selected_ring_slot = None;
                    self.selected_item_index = None;
                    self.ring_swap_armed = false;
                }
                if next != prev || self.item_page != prev_page {
                    self.cues.push(crate::audio::UI_MOVE);
                }
                true
            }
            UiAction::PrimaryConfirm => {
                self.request_next_wave();
                true
            }
            UiAction::Confirm => {
                match self.focus_index {
                    0..=3 if tab == 0 => {
                        self.smart_buy(usize::from(self.focus_index));
                    }
                    4 => {
                        if tab == 0 {
                            self.smart_reroll();
                        } else {
                            self.switch_shop_tab(0);
                        }
                    }
                    5 => {
                        self.request_next_wave();
                    }
                    10..=15 if tab == 1 => {
                        let slot = usize::from(self.focus_index - RING_FOCUS_BASE);
                        if self.ring_swap_armed {
                            self.tap_ring_slot(slot);
                            if let Some(s) = self.selected_ring_slot {
                                self.focus_index = RING_FOCUS_BASE + s;
                            }
                        } else {
                            self.selected_ring_slot = Some(slot as u8);
                            self.toggle_ring_swap_arm();
                        }
                    }
                    20..=31 if tab == 1 => {
                        let page = self.item_page;
                        let idx =
                            page * per_page + usize::from(self.focus_index - SHOP_FOCUS_ITEM_BASE);
                        self.select_owned_item(idx);
                    }
                    SHOP_FOCUS_BOX if tab == 0 => self.buy_clearance_box(),
                    SHOP_FOCUS_DEBT if tab == 0 => self.refactor_debt(),
                    SHOP_FOCUS_MERGE if tab == 0 => self.refactor_merge_three(),
                    40..=42 if tab == 0 => {
                        self.select_route_fork(usize::from(
                            self.focus_index - SHOP_FOCUS_FORK_BASE,
                        ));
                    }
                    _ => {
                        self.request_next_wave();
                    }
                }
                true
            }
            UiAction::Reroll => {
                if tab == 1 {
                    if (RING_FOCUS_BASE..RING_FOCUS_BASE + 6).contains(&self.focus_index) {
                        self.unsafe_cast_selected();
                    } else if (SHOP_FOCUS_ITEM_BASE..SHOP_FOCUS_ITEM_BASE + per_page as u8)
                        .contains(&self.focus_index)
                    {
                        self.melt_selected_item();
                    }
                } else {
                    self.smart_reroll();
                }
                true
            }
            UiAction::Secondary => {
                if tab == 0 && self.focus_index <= 3 {
                    self.toggle_lock(usize::from(self.focus_index));
                    self.cues.push(crate::audio::UI_MOVE);
                } else if tab == 1
                    && (RING_FOCUS_BASE..RING_FOCUS_BASE + 6).contains(&self.focus_index)
                {
                    let slot = usize::from(self.focus_index - RING_FOCUS_BASE);
                    self.sell_ring_slot(slot);
                } else if tab == 1
                    && (SHOP_FOCUS_ITEM_BASE..SHOP_FOCUS_ITEM_BASE + per_page as u8)
                        .contains(&self.focus_index)
                {
                    self.sell_selected_item();
                }
                true
            }
            UiAction::TabPrev => {
                if tab == 1 && (RING_FOCUS_BASE..RING_FOCUS_BASE + 6).contains(&self.focus_index) {
                    self.clear_shop_hover();
                    self.move_ring_slot(-1);
                } else if tab == 1
                    && (SHOP_FOCUS_ITEM_BASE..SHOP_FOCUS_ITEM_BASE + per_page as u8)
                        .contains(&self.focus_index)
                {
                    self.page_loadout(-1);
                } else {
                    self.toggle_shop_tab_action();
                }
                true
            }
            UiAction::TabNext => {
                if tab == 1 && (RING_FOCUS_BASE..RING_FOCUS_BASE + 6).contains(&self.focus_index) {
                    self.clear_shop_hover();
                    self.move_ring_slot(1);
                } else if tab == 1
                    && (SHOP_FOCUS_ITEM_BASE..SHOP_FOCUS_ITEM_BASE + per_page as u8)
                        .contains(&self.focus_index)
                {
                    self.page_loadout(1);
                } else {
                    self.toggle_shop_tab_action();
                }
                true
            }
            UiAction::PagePrev => {
                if tab == 1 && has_items {
                    self.page_loadout(-1);
                } else if tab == 1 {
                    self.switch_shop_tab(0);
                }
                true
            }
            UiAction::PageNext => {
                if tab == 1 && has_items {
                    self.page_loadout(1);
                } else if tab == 0 {
                    self.switch_shop_tab(1);
                }
                true
            }
            UiAction::Back => {
                if tab == 1 && self.input_mode == InputMode::Gamepad {
                    self.switch_shop_tab(0);
                } else {
                    self.request_next_wave();
                }
                true
            }
            UiAction::Pause => {
                self.toggle_pause();
                true
            }
            UiAction::ToggleStats => {
                self.toggle_shop_tab_action();
                true
            }
            _ => false,
        }
    }

    #[model(local)]
    pub fn on_key(&mut self, key: PhysicalKey, pressed: bool, repeat: bool) -> bool {
        // Always process key releases first so held move/turn/aim keys never stick
        // across screen transitions, overlays, or live keybind changes.
        if !pressed {
            if let Some(dir) = input::arrow_nav_dir(key) {
                self.input.arrows.set(dir, false);
            }
            let keybinds = self.save.read(|s| s.keybinds);
            let active_bit = crate::settings::action_for_key(&keybinds, key).and_then(|action| {
                use crate::settings::CombatAction;
                match action {
                    CombatAction::MoveUp => Some(input::MoveControl::Up.bit()),
                    CombatAction::MoveDown => Some(input::MoveControl::Down.bit()),
                    CombatAction::MoveLeft => Some(input::MoveControl::Left.bit()),
                    CombatAction::MoveRight => Some(input::MoveControl::Right.bit()),
                    CombatAction::TurnLeft => Some(input::TurnControl::Left.bit()),
                    CombatAction::TurnRight => Some(input::TurnControl::Right.bit()),
                    _ => None,
                }
            });
            self.input.release_control_key(key, active_bit);
        }
        if self.settings_ui().get().open && self.settings_ui().get().capture_action.is_some() {
            if pressed && !repeat {
                crate::ui::settings::handle_capture_key(self, key);
            }
            return true;
        }
        if self.aftermath.holding() {
            if pressed
                && !repeat
                && matches!(
                    key,
                    PhysicalKey::Space | PhysicalKey::Enter | PhysicalKey::NumpadEnter
                )
            {
                self.skip_aftermath();
            }
            return true;
        }
        if self.copy_modal_open {
            if pressed
                && !repeat
                && matches!(
                    key,
                    PhysicalKey::Escape
                        | PhysicalKey::Backspace
                        | PhysicalKey::Enter
                        | PhysicalKey::Space
                )
            {
                self.close_copy_modal();
            }
            return true;
        }
        if self.screen == Screen::Results
            && !self.review_open
            && key == PhysicalKey::KeyC
            && pressed
            && !repeat
        {
            self.request_copy_receipt();
            return true;
        }
        if self.screen == Screen::Results
            && (self.review_open || (self.has_review() && key == PhysicalKey::KeyT))
        {
            if pressed && !repeat {
                match key {
                    PhysicalKey::Escape => self.close_review(),
                    PhysicalKey::KeyT => {
                        self.dispatch_action(UiAction::Secondary);
                    }
                    PhysicalKey::Enter | PhysicalKey::Space => self.start_exercise(),
                    _ => {}
                }
            }
            return true;
        }
        if self.planner_key(key, pressed, repeat) {
            return true;
        }
        let in_combat = self.screen == Screen::Arena
            && self.sim.phase == Phase::Arena
            && !self.paused
            && !self.work_order_open
            && !self.full_map_open
            && !self.settings_ui().get().open
            && !self.meta_ui().get().open;

        if self.sandbox_active()
            && pressed
            && !repeat
            && !self.settings_ui().get().open
            && !self.meta_ui().get().open
        {
            if key == PhysicalKey::Tab {
                self.toggle_sandbox_drawer();
                return true;
            }
            if key == PhysicalKey::Escape {
                if self.sandbox_drawer_open {
                    self.sandbox_drawer_open = false;
                    self.cues.push(crate::audio::UI_MOVE);
                } else {
                    self.exit_sandbox();
                }
                return true;
            }
        }

        if in_combat {
            let keybinds = self.save.read(|s| s.keybinds);
            if let Some(action) = crate::settings::action_for_key(&keybinds, key) {
                use crate::settings::CombatAction;
                match action {
                    CombatAction::MoveUp => {
                        self.input
                            .set_move_key(key, input::MoveControl::Up, pressed);
                        return true;
                    }
                    CombatAction::MoveDown => {
                        self.input
                            .set_move_key(key, input::MoveControl::Down, pressed);
                        return true;
                    }
                    CombatAction::MoveLeft => {
                        self.input
                            .set_move_key(key, input::MoveControl::Left, pressed);
                        return true;
                    }
                    CombatAction::MoveRight => {
                        self.input
                            .set_move_key(key, input::MoveControl::Right, pressed);
                        return true;
                    }
                    CombatAction::TurnLeft => {
                        self.input
                            .set_turn_key(key, input::TurnControl::Left, pressed);
                        if pressed
                            && !repeat
                            && !self.fx.rig.third_person
                            && key == PhysicalKey::KeyQ
                            && crate::settings::is_default_bound(&keybinds, CombatAction::TurnLeft)
                        {
                            return self.dispatch_action(UiAction::UseMacro);
                        }
                        return true;
                    }
                    CombatAction::TurnRight => {
                        self.input
                            .set_turn_key(key, input::TurnControl::Right, pressed);
                        if pressed
                            && !repeat
                            && !self.fx.rig.third_person
                            && key == PhysicalKey::KeyE
                            && self.hud.context_prompt != ContextPrompt::None
                            && crate::settings::is_default_bound(&keybinds, CombatAction::TurnRight)
                        {
                            self.interact_primary();
                        }
                        return true;
                    }
                    _ => {}
                }
                if repeat || !pressed {
                    return false;
                }
                return match action {
                    CombatAction::Dash => self.dispatch_action(UiAction::Dash),
                    CombatAction::Active => self.dispatch_action(UiAction::UseActive),
                    CombatAction::Macro => self.dispatch_action(UiAction::UseMacro),
                    CombatAction::Camera => self.dispatch_action(UiAction::ToggleCamera),
                    CombatAction::QuickTurn => self.dispatch_action(UiAction::QuickTurn),
                    CombatAction::Aim => self.dispatch_action(UiAction::ToggleAim),
                    CombatAction::Interact1 => {
                        self.interact_primary();
                        true
                    }
                    CombatAction::Interact2 => {
                        self.interact_secondary();
                        true
                    }
                    CombatAction::Map => {
                        if self.sim.tower.active {
                            self.toggle_full_map();
                            true
                        } else {
                            false
                        }
                    }
                    CombatAction::Speed => {
                        self.toggle_speed();
                        true
                    }
                    _ => false,
                };
            }
            if let Some(dir) = input::arrow_nav_dir(key) {
                if pressed && !repeat {
                    self.input.arrows.set(dir, true);
                }
                return true;
            }
            if pressed
                && !repeat
                && key == PhysicalKey::ShiftRight
                && crate::settings::is_default_bound(&keybinds, crate::settings::CombatAction::Dash)
            {
                return self.dispatch_action(UiAction::Dash);
            }
        }
        if repeat || !pressed {
            return false;
        }

        // Splash screen: Enter/Space/Esc skip immediately; any other key skips
        // once the brief launch guard passes so an accidental boot keypress never
        // eats the logo animation prematurely.
        if self.screen == Screen::Splash {
            let explicit = matches!(
                key,
                PhysicalKey::Enter | PhysicalKey::Space | PhysicalKey::Escape
            );
            let elapsed = self.clock_ms.saturating_sub(self.screen_ms);
            if explicit || elapsed >= crate::ui::splash::SPLASH_GUARD_MS {
                self.skip_splash();
            }
            return true;
        }

        // Modal overlays own every press, including title and inventory shortcuts.
        if self.pending_run_change.is_some() || self.settings_ui().get().open {
            // D opens the daily prompt and S normally opens settings. Neither
            // title shortcut may double as navigation to the destructive choice.
            if self.pending_run_change == Some(RunChange::Daily)
                && matches!(key, PhysicalKey::KeyD | PhysicalKey::KeyS)
            {
                return true;
            }
            if let Some(dir) = input::nav_dir(key) {
                return self.dispatch_action(UiAction::Nav(dir));
            }
            return match key {
                PhysicalKey::Escape | PhysicalKey::Backspace => {
                    self.dispatch_action(UiAction::Back)
                }
                PhysicalKey::Enter => self.dispatch_action(UiAction::PrimaryConfirm),
                PhysicalKey::Space => self.dispatch_action(UiAction::Confirm),
                PhysicalKey::KeyQ | PhysicalKey::BracketLeft => {
                    self.dispatch_action(UiAction::TabPrev)
                }
                PhysicalKey::KeyE | PhysicalKey::BracketRight => {
                    self.dispatch_action(UiAction::TabNext)
                }
                PhysicalKey::PageUp => self.dispatch_action(UiAction::PagePrev),
                PhysicalKey::PageDown => self.dispatch_action(UiAction::PageNext),
                _ => true,
            };
        }

        // Codex / Achievements overlay (handled cleanly in one place).
        if self.meta_ui().get().open {
            if let Some(dir) = input::nav_dir(key) {
                return self.dispatch_action(UiAction::Nav(dir));
            }
            return match key {
                PhysicalKey::Escape | PhysicalKey::Backspace => {
                    self.dispatch_action(UiAction::Back)
                }
                PhysicalKey::Space | PhysicalKey::Enter => self.dispatch_action(UiAction::Confirm),
                PhysicalKey::PageDown => self.dispatch_action(UiAction::PageNext),
                PhysicalKey::PageUp => self.dispatch_action(UiAction::PagePrev),
                PhysicalKey::Home => {
                    crate::ui::codex::jump_meta_end(self, false);
                    true
                }
                PhysicalKey::End => {
                    crate::ui::codex::jump_meta_end(self, true);
                    true
                }
                PhysicalKey::KeyR => self.dispatch_action(UiAction::Reroll),
                PhysicalKey::KeyX | PhysicalKey::KeyF => self.dispatch_action(UiAction::Secondary),
                PhysicalKey::KeyQ => self.dispatch_action(UiAction::TabPrev),
                PhysicalKey::KeyE => self.dispatch_action(UiAction::TabNext),
                _ => false,
            };
        }

        // Tower Work Order modal consumes number shortcuts (`1`/`2`/`3`), nav and Escape.
        if self.work_order_open && self.screen == Screen::Arena && !self.paused {
            if let Some(dir) = input::nav_dir(key) {
                return self.dispatch_action(UiAction::Nav(dir));
            }
            match key {
                PhysicalKey::Digit1 | PhysicalKey::Numpad1 => self.resolve_work_order(0),
                PhysicalKey::Digit2 | PhysicalKey::Numpad2 => self.resolve_work_order(1),
                PhysicalKey::Digit3 | PhysicalKey::Numpad3 => self.resolve_work_order(2),
                PhysicalKey::Enter | PhysicalKey::Space => {
                    self.resolve_work_order(self.focus_index.min(2));
                }
                PhysicalKey::Escape | PhysicalKey::Backspace => self.close_work_order(),
                _ => {}
            }
            return true;
        }

        // Title shortcuts (`C`, `A`, `R`, `S`, `M`, `L`) stay ahead of WASD on Title
        // so single-key accelerators always work reliably.
        if self.screen == Screen::Title {
            match key {
                PhysicalKey::KeyC => return self.dispatch_action(UiAction::OpenCodex),
                PhysicalKey::KeyA => return self.dispatch_action(UiAction::OpenAchievements),
                PhysicalKey::KeyR => return self.dispatch_action(UiAction::Reroll),
                PhysicalKey::KeyS => return self.dispatch_action(UiAction::OpenSettings),
                PhysicalKey::KeyD => {
                    self.request_run_change(RunChange::Daily);
                    return true;
                }
                PhysicalKey::KeyM => {
                    self.toggle_mode();
                    return true;
                }
                PhysicalKey::KeyL => {
                    self.set_lang(self.lang.toggle());
                    self.cues.push(crate::audio::UI_MOVE);
                    return true;
                }
                _ => {
                    if let Some(dir) = input::arrow_nav_dir(key) {
                        return self.dispatch_action(UiAction::Nav(dir));
                    }
                }
            }
        } else if self.route_picker.is_some() && !self.paused && self.screen == Screen::Arena {
            // Consume every shop shortcut here. A hidden stock card must
            // never buy, lock, or reroll while the player compares routes.
            if let Some(dir) = input::arrow_nav_dir(key) {
                return self.dispatch_action(UiAction::Nav(dir));
            }
            match key {
                PhysicalKey::Escape | PhysicalKey::Backspace => self.close_routes(),
                PhysicalKey::Enter | PhysicalKey::Space => self.request_next_wave(),
                PhysicalKey::Digit1 | PhysicalKey::Numpad1 => self.start_route(0),
                PhysicalKey::Digit2 | PhysicalKey::Numpad2 => self.start_route(1),
                PhysicalKey::Digit3 | PhysicalKey::Numpad3 => self.start_route(2),
                _ => {}
            }
            return true;
        } else if !in_combat {
            let arrow_only = self.paused
                || self.screen == Screen::Results
                || (self.screen == Screen::Arena && self.sim.phase == Phase::Shop);
            let dir = if arrow_only {
                input::arrow_nav_dir(key)
            } else {
                input::nav_dir(key)
            };
            if let Some(dir) = dir {
                return self.dispatch_action(UiAction::Nav(dir));
            }
        }

        if self.screen == Screen::CharSelect && key == PhysicalKey::KeyT {
            self.toggle_tainted();
            return true;
        }

        // Allow closing the full map overlay with the bound Map key while
        // still in live Arena phase; all other custom combat keybinds (including
        // Camera) stay strictly gated to live combat so they never hijack menu
        // or Shop shortcuts.
        if self.screen == Screen::Arena
            && self.sim.phase == Phase::Arena
            && self.hud.phase == Phase::Arena
            && !self.paused
            && self.full_map_open
            && self.sim.tower.active
        {
            let keybinds = self.save.read(|s| s.keybinds);
            if crate::settings::action_for_key(&keybinds, key)
                == Some(crate::settings::CombatAction::Map)
            {
                self.toggle_full_map();
                return true;
            }
        }

        match key {
            PhysicalKey::KeyB if in_combat => {
                if matches!(
                    self.hud.context_prompt,
                    ContextPrompt::GlitchRift {
                        can_prod_b2: true,
                        ..
                    }
                ) {
                    self.interact_tertiary();
                } else {
                    self.dispatch_action(UiAction::InteractTertiary);
                }
                true
            }
            PhysicalKey::KeyR if !in_combat => self.dispatch_action(UiAction::Reroll),
            PhysicalKey::KeyL if !in_combat => self.dispatch_action(UiAction::Secondary),
            PhysicalKey::KeyQ if !in_combat => self.dispatch_action(UiAction::TabPrev),
            PhysicalKey::KeyE if !in_combat => self.dispatch_action(UiAction::TabNext),
            PhysicalKey::Escape => self.dispatch_action(UiAction::Back),
            PhysicalKey::Backspace if !in_combat => self.dispatch_action(UiAction::Back),
            PhysicalKey::KeyP => {
                if self.screen == Screen::Arena {
                    self.toggle_pause();
                }
                true
            }
            PhysicalKey::Tab => {
                if self.sandbox_active() {
                    self.toggle_sandbox_drawer();
                    return true;
                }
                if self.screen == Screen::Arena && !self.paused {
                    if self.sim.phase == Phase::Shop {
                        self.toggle_shop_tab_action();
                    } else {
                        self.stats_panel = !self.stats_panel;
                    }
                    return true;
                }
                false
            }
            PhysicalKey::Enter => self.dispatch_action(UiAction::PrimaryConfirm),
            PhysicalKey::Space if !in_combat => self.dispatch_action(UiAction::Confirm),
            PhysicalKey::Digit1 | PhysicalKey::Numpad1 => {
                self.key_select(0);
                true
            }
            PhysicalKey::Digit2 | PhysicalKey::Numpad2 => {
                self.key_select(1);
                true
            }
            PhysicalKey::Digit3 | PhysicalKey::Numpad3 => {
                self.key_select(2);
                true
            }
            PhysicalKey::Digit4 | PhysicalKey::Numpad4 => {
                self.key_select(3);
                true
            }
            PhysicalKey::Digit5 | PhysicalKey::Numpad5 => {
                self.key_select(4);
                true
            }
            PhysicalKey::Digit6 | PhysicalKey::Numpad6 => {
                self.key_select(5);
                true
            }
            PhysicalKey::Digit7 | PhysicalKey::Numpad7 => {
                self.key_select(6);
                true
            }
            PhysicalKey::Digit8 | PhysicalKey::Numpad8 => {
                self.key_select(7);
                true
            }
            PhysicalKey::Digit9 | PhysicalKey::Numpad9 => {
                self.key_select(8);
                true
            }
            PhysicalKey::Digit0 | PhysicalKey::Numpad0 => {
                self.key_select(9);
                true
            }
            _ => false,
        }
    }

    pub fn start_run(&mut self) {
        let seed = self.next_seed();
        let custom_seed = self.pinned_seed.is_some();
        let tainted = self.selected_tainted && self.tainted_unlocked(self.selected_character);
        self.sim = Sim::new_with_seeded(
            RunConfig {
                character: self.selected_character,
                weapon: self.selected_weapon,
                danger: self.danger,
                seed,
            },
            self.selected_mode,
            tainted,
            custom_seed,
        );
        let (decoded_meta, corrupt_meta) = self.save.read(|s| {
            if s.meta_bytes.is_empty() {
                (MetaState::default(), false)
            } else if let Some(m) = MetaState::decode(&s.meta_bytes) {
                (m, false)
            } else {
                (MetaState::default(), true)
            }
        });
        let mut meta = decoded_meta;
        if corrupt_meta {
            mirui::warn!(
                "p0nic meta_bytes unreadable on start_run; keeping stored bytes untouched and starting with default MetaState in memory"
            );
        }
        if !custom_seed {
            meta.last_mode = match self.selected_mode {
                RunMode::Classic => 1,
                RunMode::Tower => 2,
                RunMode::BossRush => 3,
            };
            meta.last_character = self.selected_character as u8;
            meta.last_weapon = self.selected_weapon as u8;
            meta.last_danger = self.danger.min(5);
            meta.last_tainted = tainted;
            if !corrupt_meta {
                let encoded_meta = meta.encode();
                self.save.update(|s| s.meta_bytes = encoded_meta);
            }
        }
        self.sim.set_meta(meta);
        self.sim.set_kpi_protocol(self.kpi_protocol);
        self.enter_run(false);
    }

    pub fn choose_upgrade(&mut self, index: usize) {
        if !self.aftermath.holding() && self.sim.choose_upgrade(index) {
            self.refresh();
        }
    }

    pub fn skip_upgrade(&mut self) {
        if self.screen == Screen::Arena
            && !self.paused
            && !self.stats_panel
            && !self.aftermath.holding()
            && self.sim.skip_upgrade()
        {
            self.cues.push(crate::audio::UI_MOVE);
            self.refresh();
        }
    }

    pub fn buy(&mut self, offer: usize) {
        if !self.aftermath.holding() && self.sim.buy(offer) {
            self.finish_purchase();
        }
    }

    pub fn buy_with_debt(&mut self, offer: usize) {
        if !self.aftermath.holding() && self.sim.buy_with_debt(offer) {
            self.cues.push(crate::audio::SHOP_BUY);
            self.finish_purchase();
        }
    }

    fn finish_purchase(&mut self) {
        self.ring_swap_armed = false;
        self.ring_drag = None;
        // A number-key purchase is also possible while arranging the ring.
        // Keep Q/E attached to the focused socket on that tab.
        if self.shop_tab() == 0 {
            self.selected_ring_slot = None;
            self.selected_item_index = None;
        }
        self.refresh();
    }

    /// Buy immediately. Only a full ring with no matching merge needs a
    /// destination. The labelled shop action can also authorize Force Ship.
    pub fn smart_buy(&mut self, offer: usize) {
        self.purchase_offer(offer, true);
    }

    fn purchase_offer(&mut self, offer: usize, allow_debt: bool) {
        if self.plan.is_some()
            || self.route_picker.is_some()
            || self.paused
            || self.practice.is_some()
            || self.screen != Screen::Arena
            || self.sim.phase != Phase::Shop
        {
            return;
        }
        let Some(&o) = self.sim.offers.get(offer).filter(|o| !o.sold) else {
            return;
        };
        if self.sim.needs_trade_in(o.kind) {
            self.choose_trade_in(offer);
        } else if self.sim.player.materials >= o.price {
            self.buy(offer);
        } else if allow_debt && self.sim.debt.pct < 100 {
            self.buy_with_debt(offer);
        } else if self.shop_tab() == 0 {
            // A fast sequence of number keys must never borrow silently.
            self.clear_shop_hover();
            self.focus_index = offer as u8;
        }
    }

    /// Unified Reroll / Overdraft Reroll used by mouse, keyboard and gamepad.
    pub fn smart_reroll(&mut self) {
        if self.sim.player.materials >= self.sim.reroll_cost() {
            self.reroll();
        } else if self.sim.debt.pct < 100 {
            self.overdraft_reroll();
        }
    }

    pub fn overdraft_reroll(&mut self) {
        if self.sim.overdraft_reroll() {
            self.reroll_ms = self.clock_ms;
            self.cues.push(crate::audio::SHOP_REROLL);
            self.refresh();
        }
    }

    pub fn refactor_debt(&mut self) {
        if self.sim.refactor_debt() {
            self.cues.push(crate::audio::SHOP_SELL);
            self.refresh();
        }
    }

    pub fn refactor_merge_three(&mut self) {
        if self.sim.refactor_merge_three() {
            self.selected_item_index = None;
            self.cues.push(crate::audio::LEVEL_UP);
            self.clamp_item_selection();
            if let Some(inst) = self.sim.items.last().copied() {
                self.push_toast(ToastKind::ItemGained {
                    item: inst.def,
                    tier: inst.tier,
                });
            }
            self.refresh();
        }
    }

    pub fn refactor_item_for_debt(&mut self, index: usize) {
        if self.sim.refactor_item_for_debt(index) {
            self.cues.push(crate::audio::SHOP_SELL);
            self.clamp_item_selection();
            self.refresh();
        }
    }

    pub fn buy_clearance_box(&mut self) {
        if let Some((inst, kept)) = self.sim.roll_clearance_box() {
            self.cues.push(crate::audio::SHOP_BUY);
            // A converted box leaves the inventory untouched. Its Recycled
            // event supplies the receipt in the next menu or combat tick.
            if kept {
                let last = self.sim.items.len() - 1;
                self.push_toast(ToastKind::ItemGained {
                    item: inst.def,
                    tier: inst.tier,
                });
                self.selected_ring_slot = None;
                self.ring_swap_armed = false;
                self.selected_item_index = Some(last);
                self.item_page = last / crate::ui::shop::ITEMS_PER_PAGE_WIDE;
            }
            self.refresh();
        }
    }

    /// Switch Shop active tab (`0` = Market, `1` = Loadout Studio) with smart continuity:
    /// - Entering Loadout auto-focuses the first unlinked middleware (if any) so you can
    ///   immediately shift it next to a weapon in 1 tap!
    /// - Returning to Market restores your remembered Market focus (`last_market_focus`).
    pub fn switch_shop_tab(&mut self, tab: u8) {
        self.ring_drag = None;
        let prev_tab = self.shop_tab();
        let next = tab.min(1);
        if prev_tab == 0
            && next == 1
            && (self.focus_index <= 3
                || (crate::ui::shop::SHOP_FOCUS_BOX..=crate::ui::shop::SHOP_FOCUS_MERGE)
                    .contains(&self.focus_index)
                || (crate::ui::shop::SHOP_FOCUS_FORK_BASE
                    ..crate::ui::shop::SHOP_FOCUS_FORK_BASE + 3)
                    .contains(&self.focus_index))
        {
            self.last_market_focus = self.focus_index;
        }
        self.clear_shop_hover();
        self.set_shop_tab(next);
        self.ring_swap_armed = false;
        if next == 1 {
            self.selected_item_index = None;
            let unlinked = (0..6usize).find(|&s| {
                matches!(self.sim.ring_entry(s), RingEntry::Middleware(_))
                    && self.sim.ring_slot_targets(s) == [None, None]
            });
            let slot = unlinked
                .map(|s| s as u8)
                .unwrap_or_else(|| self.selected_ring_slot.unwrap_or(0).min(5));
            self.selected_ring_slot = Some(slot);
            self.focus_index = crate::ui::circuit::RING_FOCUS_BASE + slot;
        } else {
            self.selected_ring_slot = None;
            self.selected_item_index = None;
            self.focus_index = self.last_market_focus;
        }
        self.revision = self.revision.wrapping_add(1);
        self.cues.push(crate::audio::UI_MOVE);
    }

    /// Flip between Shop Market (`0`) and Loadout Studio (`1`).
    pub fn toggle_shop_tab_action(&mut self) {
        let next = if self.shop_tab() == 0 { 1 } else { 0 };
        self.switch_shop_tab(next);
    }

    /// While choosing a destination, navigation moves the focus only. The
    /// selected slot is the source until confirm, back or leaving this board.
    #[model(local)]
    fn pick_ring_target(&mut self, action: UiAction) -> bool {
        use crate::ui::circuit::RING_FOCUS_BASE;
        let Some(source) = self.selected_ring_slot else {
            self.ring_swap_armed = false;
            return false;
        };
        if !self.paused
            && (self.sim.phase != Phase::Shop
                || self.route_picker.is_some()
                || self.shop_tab() != 1)
        {
            self.ring_swap_armed = false;
            return false;
        }
        self.clear_shop_hover();
        match action {
            UiAction::Nav(dir) => {
                let pos = self
                    .focus_index
                    .checked_sub(RING_FOCUS_BASE)
                    .filter(|&s| s < 6)
                    .unwrap_or(source);
                let vertical_step = if self.paused {
                    if crate::ui::widgets::is_compact(self.input.viewport[0]) {
                        3
                    } else {
                        1
                    }
                } else if crate::ui::shop::compact() {
                    2
                } else {
                    1
                };
                let delta = match dir {
                    NavDir::Left => 5,
                    NavDir::Right => 1,
                    NavDir::Up => 6 - vertical_step,
                    NavDir::Down => vertical_step,
                };
                self.focus_index = RING_FOCUS_BASE + (pos + delta) % 6;
                self.cues.push(crate::audio::UI_MOVE);
                true
            }
            UiAction::Back | UiAction::Secondary => {
                self.ring_swap_armed = false;
                self.focus_index = RING_FOCUS_BASE + source;
                self.cues.push(crate::audio::UI_MOVE);
                true
            }
            _ => false,
        }
    }

    /// Safe Select-to-Inspect on the 6-Slot Execution Ring:
    /// - Clicking any slot inspects it without accidental swaps;
    /// - Clicking an empty slot while an occupied slot is selected moves it there;
    /// - Clicking any target slot while `ring_swap_armed` is active swaps them!
    pub fn tap_ring_slot(&mut self, slot: usize) {
        if slot >= 6 {
            return;
        }
        self.selected_item_index = None;
        if let Some(prev) = self.selected_ring_slot {
            let prev = usize::from(prev);
            let target_empty = self.sim.ring_entry(slot) == RingEntry::Empty;
            let prev_occupied = self.sim.ring_entry(prev) != RingEntry::Empty;
            if prev != slot && (self.ring_swap_armed || (prev_occupied && target_empty)) {
                self.ring_swap_armed = false;
                if self.quick_swap(prev, slot) {
                    self.selected_ring_slot = Some(slot as u8);
                    self.focus_index = crate::ui::circuit::RING_FOCUS_BASE + slot as u8;
                    self.cues.push(crate::audio::UI_MOVE);
                    self.refresh();
                    return;
                }
            }
        }
        self.ring_swap_armed = false;
        self.selected_ring_slot = Some(slot as u8);
        self.focus_index = crate::ui::circuit::RING_FOCUS_BASE + slot as u8;
        self.cues.push(crate::audio::UI_MOVE);
    }

    /// Swap a module with the socket at a signed offset. Both a one-step
    /// shift and a drag keep selection, focus and shop hover on the module.
    pub fn move_ring_slot_at(&mut self, slot: usize, delta: i8) {
        if slot >= 6 || self.sim.ring_entry(slot) == RingEntry::Empty {
            return;
        }
        self.selected_item_index = None;
        self.selected_ring_slot = Some(slot as u8);
        self.move_ring_slot(delta);
        if self.shop_hover().get().is_some() {
            self.set_shop_hover(Some(self.focus_index));
        }
    }

    /// Arm (or toggle) 2-tap jump-swap for a specific 6-Ring slot directly from
    /// hover or click in the Unified Inspector Dock.
    pub fn arm_ring_swap_at(&mut self, slot: usize) {
        if slot >= 6 || self.sim.ring_entry(slot) == RingEntry::Empty {
            return;
        }
        self.selected_item_index = None;
        if self.selected_ring_slot == Some(slot as u8) {
            self.ring_swap_armed = !self.ring_swap_armed;
        } else {
            self.selected_ring_slot = Some(slot as u8);
            self.ring_swap_armed = true;
        }
        self.focus_index = crate::ui::circuit::RING_FOCUS_BASE + slot as u8;
        self.cues.push(crate::audio::UI_MOVE);
    }

    /// Unsafe Cast (`强行硬合`) on a specific hovered/selected 6-Ring slot.
    pub fn unsafe_cast_ring_slot(&mut self, slot: usize) {
        if slot >= 6 {
            return;
        }
        self.selected_ring_slot = Some(slot as u8);
        self.unsafe_cast_selected();
        if self.sim.ring_entry(slot) == RingEntry::Empty {
            self.clear_shop_hover();
        }
    }

    /// Sell a specific hovered/selected owned item index (`price / 2`).
    pub fn sell_item_at(&mut self, index: usize) {
        if index >= self.sim.items.len() {
            return;
        }
        self.focus_owned_item(index);
        self.sell_selected_item();
        if index >= self.sim.items.len() {
            self.clear_shop_hover();
        }
    }

    /// Melt a specific hovered/selected owned item index for `-8%/-15%` Tech Debt + Shield.
    pub fn melt_item_at(&mut self, index: usize) {
        if index >= self.sim.items.len() {
            return;
        }
        self.focus_owned_item(index);
        self.melt_selected_item();
        if index >= self.sim.items.len() {
            self.clear_shop_hover();
        }
    }

    /// Bump UI revision for reactive `watch(revision)` widgets (e.g. `TechIcon`) on hover transition.
    pub fn bump_ui_revision(&mut self) {
        self.revision = self.revision.wrapping_add(1);
    }

    /// Move the currently selected 6-Ring slot 1 step clockwise (`+1`) or
    /// counter-clockwise (`-1`), wrapping `#1 <-> #6`, and keep focus on it.
    pub fn move_ring_slot(&mut self, delta: i8) {
        let Some(sel) = self.selected_ring_slot else {
            return;
        };
        let cur = usize::from(sel);
        if cur >= 6 || self.sim.ring_entry(cur) == RingEntry::Empty {
            return;
        }
        let next = ((cur as i8 + delta).rem_euclid(6)) as usize;
        self.ring_swap_armed = false;
        if self.quick_swap(cur, next) {
            self.selected_ring_slot = Some(next as u8);
            self.focus_index = crate::ui::circuit::RING_FOCUS_BASE + next as u8;
            self.cues.push(crate::audio::UI_MOVE);
            self.refresh();
        }
    }

    /// Toggle 2-tap jump-swap mode for the currently selected 6-Ring slot.
    pub fn toggle_ring_swap_arm(&mut self) {
        if let Some(sel) = self.selected_ring_slot
            && self.sim.ring_entry(usize::from(sel)) != RingEntry::Empty
        {
            self.ring_swap_armed = !self.ring_swap_armed;
            self.cues.push(crate::audio::UI_MOVE);
        }
    }

    /// Safely select an owned item chip for inspection (never destroys on 1st click!).
    pub fn select_owned_item(&mut self, index: usize) {
        if index >= self.sim.items.len() {
            return;
        }
        self.focus_owned_item(index);
        self.cues.push(crate::audio::UI_MOVE);
    }

    // The focus ID identifies a tile on the twelve-slot desktop grid. The
    // compact board shows one half of that grid at a time. Keep the complete
    // inventory index for operations and derive both views from it.
    #[model(local)]
    fn focus_owned_item(&mut self, index: usize) {
        use crate::ui::shop::{ITEMS_PER_PAGE_WIDE, SHOP_FOCUS_ITEM_BASE};
        self.selected_ring_slot = None;
        self.ring_swap_armed = false;
        self.selected_item_index = Some(index);
        self.item_page = index / ITEMS_PER_PAGE_WIDE;
        self.focus_index = SHOP_FOCUS_ITEM_BASE + (index % ITEMS_PER_PAGE_WIDE) as u8;
    }

    /// Keep the same tile under the cursor on a page turn. The last
    /// (possibly short) page clamps the cursor to its last actual item.
    #[model(local)]
    fn page_loadout(&mut self, delta: i8) {
        use crate::ui::shop::{ITEMS_PER_PAGE_COMPACT, ITEMS_PER_PAGE_WIDE};
        let count = self.sim.items.len();
        if count == 0 {
            return;
        }
        let per = if crate::ui::shop::compact() {
            ITEMS_PER_PAGE_COMPACT
        } else {
            ITEMS_PER_PAGE_WIDE
        };
        let old = self
            .selected_item_index
            .unwrap_or(self.item_page * ITEMS_PER_PAGE_WIDE);
        let next = (old / per)
            .saturating_add_signed(isize::from(delta))
            .min((count - 1) / per);
        let index = (next * per + old % per).min(count - 1);
        if Some(index) != self.selected_item_index {
            self.clear_shop_hover();
            self.select_owned_item(index);
            self.revision = self.revision.wrapping_add(1);
        }
    }

    /// Step the inventory page on the desktop Shop or Results screen.
    pub fn step_item_page(&mut self, delta: i8, per_page: usize) {
        let count = self.sim.items.len();
        if self.screen == Screen::Arena
            && self.sim.phase == Phase::Shop
            && self.selected_item_index.is_some()
        {
            self.page_loadout(delta);
            return;
        }
        let last = count.saturating_sub(1) / per_page.max(1);
        let next = self
            .item_page
            .saturating_add_signed(isize::from(delta))
            .min(last);
        if next != self.item_page {
            self.item_page = next;
            self.revision = self.revision.wrapping_add(1);
            self.cues.push(crate::audio::UI_MOVE);
        }
    }

    /// Explicitly sell the currently inspected owned item for coins (`price / 2`).
    pub fn sell_selected_item(&mut self) {
        let Some(idx) = self.selected_item_index else {
            return;
        };
        if self.sim.sell_item(idx) {
            self.cues.push(crate::audio::SHOP_SELL);
            self.clamp_item_selection();
            self.refresh();
        }
    }

    /// Explicitly melt the currently inspected owned item for `-8%/-15%` Tech Debt + Shield.
    pub fn melt_selected_item(&mut self) {
        let Some(idx) = self.selected_item_index else {
            return;
        };
        if self.sim.debt.pct > 0 && self.sim.refactor_item_for_debt(idx) {
            self.cues.push(crate::audio::SHOP_SELL);
            self.clamp_item_selection();
            self.refresh();
        }
    }

    fn clamp_item_selection(&mut self) {
        let count = self.sim.items.len();
        if count == 0 {
            if self.selected_item_index.take().is_some() {
                self.focus_index = crate::ui::circuit::RING_FOCUS_BASE;
                self.selected_ring_slot = Some(0);
            }
            self.item_page = 0;
        } else if let Some(index) = self.selected_item_index {
            self.focus_owned_item(index.min(count - 1));
        } else {
            self.item_page = self
                .item_page
                .min((count - 1) / crate::ui::shop::ITEMS_PER_PAGE_WIDE);
        }
    }

    pub fn sell_ring_slot(&mut self, slot: usize) {
        self.ring_swap_armed = false;
        if self.sim.sell_ring_slot(slot) {
            self.selected_ring_slot = None;
            self.cues.push(crate::audio::SHOP_SELL);
            self.refresh();
        }
    }

    /// Unsafe Cast (`强行硬合`, +20% Tech Debt): fuse the selected T1-T3 weapon
    /// slot with another same-tier weapon slot on the 6-Ring into a T+1 weapon.
    pub fn unsafe_cast_selected(&mut self) {
        let Some(sel) = self.selected_ring_slot else {
            return;
        };
        let s = usize::from(sel);
        if let Some((p, _, _)) = self.sim.unsafe_cast_partner(s)
            && self.sim.unsafe_cast_weapons(s, p)
        {
            self.selected_ring_slot = None;
            self.ring_swap_armed = false;
            self.cues.push(crate::audio::LEVEL_UP);
            self.refresh();
        }
    }

    pub fn set_mode(&mut self, mode: RunMode) {
        if self.selected_mode != mode {
            self.selected_mode = mode;
            self.cues.push(crate::audio::UI_MOVE);
        }
    }

    pub fn toggle_mode(&mut self) {
        let next = match self.selected_mode {
            RunMode::Tower => RunMode::Classic,
            RunMode::Classic => RunMode::BossRush,
            RunMode::BossRush => RunMode::Tower,
        };
        self.set_mode(next);
    }

    #[model(local)]
    pub fn char_stamps(&self, character: CharacterId) -> u8 {
        self.sim.meta.char_stamps(character)
    }

    pub fn set_tainted(&mut self, tainted: bool) {
        if tainted && !self.tainted_unlocked(self.selected_character) {
            return;
        }
        if self.selected_tainted != tainted {
            self.selected_tainted = tainted;
            self.cues.push(crate::audio::UI_MOVE);
        }
    }

    pub fn toggle_tainted(&mut self) {
        let next = !self.selected_tainted;
        self.set_tainted(next);
    }

    pub fn toggle_full_map(&mut self) {
        if self.practice.is_some() {
            return;
        }
        if self.screen == Screen::Arena && self.sim.tower.active {
            self.full_map_open = !self.full_map_open;
            if self.full_map_open {
                self.input.stick.clear();
            }
            self.cues.push(crate::audio::UI_MOVE);
        }
    }

    /// Keep the shop phase (and its autosave) until a card actually starts
    /// combat. Scripted encounters and the tower skip the chooser entirely.
    pub fn request_next_wave(&mut self) {
        if self.plan.is_some() || self.practice.is_some() {
            return;
        }
        if self.screen != Screen::Arena || self.paused || self.sim.phase != Phase::Shop {
            return;
        }
        if let Some(slot) = self.route_picker {
            self.start_route(usize::from(slot));
        } else if crate::sim::route_fork::offers_routes(self.sim.tower.active, self.sim.wave) {
            self.clear_shop_hover();
            self.route_picker = Some(self.sim.route_fork.selected);
            self.cues.push(crate::audio::UI_MOVE);
        } else {
            self.next_wave();
            self.cues.push(crate::audio::UI_CONFIRM);
        }
    }

    pub fn close_routes(&mut self) {
        if self.route_picker.take().is_some() {
            self.cues.push(crate::audio::UI_MOVE);
        }
    }

    pub fn start_route(&mut self, index: usize) {
        if self.route_picker.is_some() && !self.paused && self.sim.select_route_fork(index) {
            self.next_wave();
            self.cues.push(crate::audio::UI_CONFIRM);
        }
    }

    pub fn select_route_fork(&mut self, index: usize) {
        if self.sim.select_route_fork(index) {
            self.cues.push(crate::audio::UI_MOVE);
            self.refresh();
        }
    }

    /// Primary 3D context interaction (`[G]` / button): Pick or Buy pedestal,
    /// Pay Vault Laser Gate, or Ascend / Clock Out at Floor Elevator.
    pub fn interact_primary(&mut self) {
        if self.practice.is_some() || self.work_order_open {
            return;
        }
        if self.screen != Screen::Arena || self.paused || self.sim.phase != Phase::Arena {
            return;
        }
        let ok = match self.hud.context_prompt {
            ContextPrompt::Pedestal { .. } => self.sim.interact_nearest_pedestal(false),
            ContextPrompt::TrialWave => self.sim.continue_trial(),
            ContextPrompt::VaultGate { .. } => self.sim.open_vault_pay(),
            ContextPrompt::Elevator { .. } => self.sim.take_tower_elevator(false),
            ContextPrompt::GlitchRift {
                can_nasdaq,
                can_void_404,
                can_prod_b2,
            } => {
                if can_nasdaq {
                    self.sim.enter_hidden_floor(false)
                } else if can_void_404 {
                    self.sim.enter_hidden_floor(true)
                } else if can_prod_b2 {
                    self.sim.enter_prod_b2_floor()
                } else {
                    false
                }
            }
            ContextPrompt::BlackMarketRift => self.sim.open_black_market_rift(),
            ContextPrompt::VendingShredder { .. } => self.sim.use_vending_shredder(),
            ContextPrompt::PerformanceRoulette { .. } => self.sim.use_performance_roulette(false),
            ContextPrompt::RefactorTerminal { .. } => self.sim.use_refactor_terminal(false),
            ContextPrompt::InternDesk { .. } => self.sim.use_intern_desk(),
            ContextPrompt::ShopBench => {
                let opened = self.sim.open_tower_workbench();
                if opened {
                    self.input.clear();
                }
                opened
            }
            ContextPrompt::WorkOrder { .. } => {
                if self.sim.open_work_order() {
                    self.work_order_open = true;
                    self.focus_index = 0;
                    self.input.clear();
                    self.cues.push(crate::audio::UI_MOVE);
                    self.sync_hud();
                    self.revision = self.revision.wrapping_add(1);
                }
                return;
            }
            ContextPrompt::ShopBenchRobbed | ContextPrompt::None => false,
        };
        if ok {
            self.finish_interaction();
        }
    }

    /// Secondary 3D context interaction (`[H]` / button): Force Ship pedestal
    /// on Tech Debt, finance the vault gate, or Victory Lap!
    pub fn interact_secondary(&mut self) {
        if self.practice.is_some() || self.work_order_open {
            return;
        }
        if self.screen != Screen::Arena || self.paused || self.sim.phase != Phase::Arena {
            return;
        }
        let ok = match self.hud.context_prompt {
            ContextPrompt::Pedestal { .. } => self.sim.interact_nearest_pedestal(true),
            ContextPrompt::VaultGate { .. } => self.sim.open_vault_debt(),
            ContextPrompt::PerformanceRoulette { .. } => self.sim.use_performance_roulette(true),
            ContextPrompt::RefactorTerminal { .. } => self.sim.use_refactor_terminal(true),
            ContextPrompt::Elevator { floor, .. } if floor >= 4 => {
                self.sim.take_tower_elevator(true)
            }
            ContextPrompt::GlitchRift {
                can_void_404: true, ..
            } => self.sim.enter_hidden_floor(true),
            ContextPrompt::GlitchRift {
                can_nasdaq: true,
                can_void_404: false,
                can_prod_b2: true,
            } => self.sim.enter_prod_b2_floor(),
            _ => false,
        };
        if ok {
            self.finish_interaction();
        }
    }

    /// Descend into the production database through a rift.
    pub fn interact_tertiary(&mut self) {
        if self.practice.is_some() || self.work_order_open {
            return;
        }
        if self.screen != Screen::Arena || self.paused || self.sim.phase != Phase::Arena {
            return;
        }
        let ok = match self.hud.context_prompt {
            ContextPrompt::GlitchRift {
                can_prod_b2: true, ..
            } => self.sim.enter_prod_b2_floor(),
            _ => false,
        };
        if ok {
            self.finish_interaction();
        }
    }

    fn finish_interaction(&mut self) {
        if matches!(self.sim.phase, Phase::Victory | Phase::Defeat) {
            self.begin_aftermath();
            self.check_run_end();
        } else {
            self.cues.push(crate::audio::SHOP_BUY);
        }
        self.refresh();
    }

    pub fn dash(&mut self) {
        if self.screen != Screen::Arena
            || self.paused
            || self.work_order_open
            || self.sim.phase != Phase::Arena
        {
            return;
        }
        if self.sim.active.aim_mode == AimMode::Manual {
            self.update_manual_aim();
        }
        let move_dir = self.player_move();
        if self.sim.trigger_dash(move_dir) {
            self.cues.push(crate::audio::UI_MOVE);
            self.refresh();
        }
    }

    pub fn use_active(&mut self) {
        if self.screen != Screen::Arena
            || self.paused
            || self.work_order_open
            || self.sim.phase != Phase::Arena
        {
            return;
        }
        if self.sim.trigger_active_artifact() {
            self.cues.push(crate::audio::SHOP_BUY);
            self.refresh();
        }
    }

    pub fn use_macro(&mut self) {
        if self.screen != Screen::Arena
            || self.paused
            || self.work_order_open
            || self.sim.phase != Phase::Arena
        {
            return;
        }
        if self.sim.trigger_hotfix_macro() {
            self.cues.push(crate::audio::LEVEL_UP);
            self.refresh();
        }
    }

    pub fn toggle_aim(&mut self) {
        if self.screen != Screen::Arena || self.paused || self.work_order_open {
            return;
        }
        self.sim.toggle_aim_mode();
        self.cues.push(crate::audio::UI_MOVE);
        self.refresh();
    }

    pub fn show_results_tab(&mut self, tab: ResultsTab) {
        if self.screen != Screen::Results {
            return;
        }
        let tab = match tab {
            ResultsTab::Gear(i) => {
                ResultsTab::Gear(i.min(crate::ui::results::last_gear_page(self.sim.items.len())))
            }
            other => other,
        };
        if tab != self.results_tab {
            self.results_tab = tab;
            self.revision = self.revision.wrapping_add(1);
            self.cues.push(crate::audio::UI_MOVE);
        }
    }

    /// Explicit Hotfix Revive, charged at the cost shown on the defeat screen.
    pub fn hotfix_revive(&mut self) {
        if self.screen != Screen::Results || self.review_open {
            return;
        }
        if self.sim.hotfix_revive() {
            if let Some(before) = self.before_defeat.take() {
                self.sim.meta = before.meta;
                crate::ui::achievements::restore_unlocks(self);
                self.save.update(|s| before.undo(s));
                self.checkpoints.flush_profile(&self.save);
                self.sim.unlocks = Unlocks::default();
                self.unlocks = Unlocks::default();
            }
            self.summary = None;
            self.receipt_png_status = ReceiptPngStatus::Idle;
            self.receipt_png_path.clear();
            self.work_order_open = false;
            self.aftermath = Aftermath::default();
            self.screen = Screen::Arena;
            self.paused = false;
            self.input.clear();
            self.last_ms = clock_now_ns() / 1_000_000;
            self.cues.push(crate::audio::LEVEL_UP);
            self.refresh();
        }
    }

    pub fn sell_weapon(&mut self, slot: usize) {
        self.selected_ring_slot = None;
        if self.sim.sell_weapon(slot) {
            self.refresh();
        }
    }

    pub fn sell_item(&mut self, index: usize) {
        if self.sim.sell_item(index) {
            self.clamp_item_selection();
            self.refresh();
        }
    }

    pub fn reroll(&mut self) {
        if self.sim.reroll() {
            self.reroll_ms = self.clock_ms;
            self.refresh();
        }
    }

    pub fn toggle_lock(&mut self, offer: usize) {
        if self.sim.toggle_lock(offer) {
            self.refresh();
        }
    }

    pub fn next_wave(&mut self) {
        self.clear_shop_hover();
        self.set_shop_tab(0);
        if self.sim.next_wave() {
            self.refresh();
            self.check_run_end();
        }
    }

    pub fn toggle_pause(&mut self) {
        if self.aftermath.holding() {
            return;
        }
        if self.practice.is_some() {
            if self.practice == Some(Exercise::Sandbox) && self.sandbox_drawer_open {
                self.sandbox_drawer_open = false;
                self.cues.push(crate::audio::UI_MOVE);
            } else {
                self.finish_practice();
            }
            return;
        }
        if self.work_order_open {
            self.close_work_order();
            return;
        }
        if self.plan.is_some() {
            self.plan_cancel();
            return;
        }
        if self.screen == Screen::Arena {
            self.ring_drag = None;
            self.ring_swap_armed = false;
            self.ui.pause_abandon_armed.set(false);
            self.paused = !self.paused;
            if self.paused {
                self.sync_ring_telemetry();
                self.save_progress();
                self.focus_index = 0;
            } else {
                if self.ring_guide_active() {
                    self.mark_ring_guide_seen();
                }
                self.close_settings();
                self.focus_index = if self.sim.phase == Phase::Shop { 5 } else { 0 };
            }
            self.input.clear();
            self.last_ms = clock_now_ns() / 1_000_000;
        }
    }

    /// Toggle `1x / 2x` physics-safe combat speed mode.
    pub fn toggle_speed(&mut self) {
        if self.practice.is_some() {
            return;
        }
        self.fast_speed = !self.fast_speed;
        self.cues.push(crate::audio::UI_MOVE);
    }

    /// Vertical offset of the logo's `index`-th letter in pixels: an idle
    /// wave, plus a damped hop for a moment after the logo is kicked.
    pub fn logo_lift(&self, index: usize) -> Fixed {
        logo_lift_at(self.clock_ms, self.logo_kick_ms, index)
    }

    /// Kick the logo: its letters hop for a moment.
    pub fn kick_logo(&mut self) {
        self.logo_kick_ms = self.clock_ms.max(1);
    }

    pub fn set_lang(&mut self, lang: Lang) {
        self.lang = lang;
        self.locale.set(lang.locale());
        self.save.set_lang(lang as u8);
    }

    /// Whether the save lets this hero be played.
    pub fn character_unlocked(&self, character: CharacterId) -> bool {
        self.sim.meta.char_unlocked(character)
    }

    pub fn tainted_unlocked(&self, character: CharacterId) -> bool {
        self.sim.meta.has_tainted(character)
    }

    /// How far the beat has run: elapsed and total milliseconds.
    pub fn cine_progress(&self) -> (u32, u32) {
        (self.cine_ms, self.cine_len_ms)
    }

    /// A kill belongs to the defeated boss even when the HP bar and edge
    /// indicator have already been handed off to its surviving partner.
    pub fn cine_focus(&self) -> Option<[Fixed; 2]> {
        let kind = match self.cine {
            Cine::Transform { .. } => return Some([self.sim.player.x, self.sim.player.y]),
            Cine::BossDeath { .. } | Cine::BossWarn { .. } => return self.cine_target,
            Cine::BossIntro { boss, .. } | Cine::PhaseBeat { boss, .. } => Some(boss),
            _ => None,
        };
        self.sim
            .enemies
            .iter()
            .filter(|e| e.alive && e.boss_role != crate::sim::BossRole::Phantom)
            .filter(|e| kind.map_or(Some(e.uid) == self.sim.boss_uid, |k| e.kind == k))
            .max_by_key(|e| Some(e.uid) == self.sim.boss_uid)
            .map(|enemy| [enemy.x, enemy.y])
            .or(self.cine_target)
    }

    /// Whether the active beat pauses/protects combat simulation.
    fn blocks_sim_cine(&self) -> bool {
        matches!(
            self.cine,
            Cine::BossIntro { .. }
                | Cine::PhaseBeat { .. }
                | Cine::BossDeath { .. }
                | Cine::Transform { .. }
        )
    }

    /// Whether the active beat drives cinematic camera focus/pan.
    fn has_camera_cine(&self) -> bool {
        matches!(
            self.cine,
            Cine::BossIntro { .. }
                | Cine::PhaseBeat { .. }
                | Cine::BossDeath { .. }
                | Cine::Transform { .. }
        )
    }

    fn clear_cine(&mut self) {
        let was_duckable = matches!(
            self.cine,
            Cine::BossIntro { .. } | Cine::BossDeath { .. } | Cine::Transform { .. }
        );
        let was_transform = matches!(self.cine, Cine::Transform { .. });
        self.cine = Cine::None;
        self.cine_role = None;
        self.audit_reward = None;
        self.cine_ms = 0;
        self.cine_len_ms = 0;
        self.cine_target = None;
        self.transform_cine_stage = 0;
        self.sim.cinematic = false;
        self.fx.cine_w = Fixed::ZERO;
        self.fx.cine_zoom = Fixed::ONE;
        self.fx.cine_orbit_deg = Fixed::ZERO;
        self.fx.cine_pitch_blend = Fixed::ZERO;
        self.fx.cine_focus = None;
        self.fx.rig.set_zoom_target(Fixed::ONE);
        if was_transform {
            // Post-transformation grace so resuming combat never costs a cheap hit.
            self.sim.player.invuln = self.sim.player.invuln.max(Fixed::ONE);
        }
        if was_duckable {
            crate::audio::end_cine_duck();
        }
    }

    /// Fire piece-by-piece impact sparks, rings, flash, and metallic snap SFX
    /// exactly once as `Cine::Transform` crosses each assembly milestone.
    fn tick_transform_cine_beats(&mut self) {
        let Cine::Transform { tag } = self.cine else {
            return;
        };
        let (px, py) = (fixed(self.sim.player.x), fixed(self.sim.player.y));
        let col = transform_color(tag);
        if self.transform_cine_stage < 1 && self.cine_ms >= TRANSFORM_HEAD_LOCK_MS {
            self.transform_cine_stage = 1;
            self.fx.cine_transform_beat(px, py, col, 1);
            self.cues.push_front(crate::audio::CRIT);
        }
        if self.transform_cine_stage < 2 && self.cine_ms >= TRANSFORM_BACK_LOCK_MS {
            self.transform_cine_stage = 2;
            self.fx.cine_transform_beat(px, py, col, 2);
            self.cues.push_front(crate::audio::PHASE_BEAT_2);
        }
        if self.transform_cine_stage < 3 && self.cine_ms >= TRANSFORM_ORBIT_LOCK_MS {
            self.transform_cine_stage = 3;
            self.fx.cine_transform_beat(px, py, col, 3);
            self.cues.push_front(crate::audio::LEVEL_UP);
        }
    }

    /// How fast the world runs: one unless a beat slows it.
    pub fn time_scale(&self) -> Fixed {
        let (ms, len) = self.cine_progress();
        if len == 0 {
            return Fixed::ONE;
        }
        let p = Fixed::from_ratio(ms.min(len) as i32, len as i32);
        match self.cine {
            Cine::BossIntro { .. } => {
                let hold = Fixed::from_ratio(78, 100);
                if p <= hold {
                    Fixed::from_ratio(1, 10)
                } else {
                    let t = (p - hold) / (Fixed::ONE - hold);
                    Fixed::from_ratio(1, 10) + Fixed::from_ratio(9, 10) * t
                }
            }
            Cine::Transform { .. } => {
                let hold = Fixed::from_ratio(84, 100);
                if p <= hold {
                    Fixed::from_ratio(5, 100)
                } else {
                    let t = (p - hold) / (Fixed::ONE - hold);
                    Fixed::from_ratio(5, 100) + Fixed::from_ratio(95, 100) * t
                }
            }
            Cine::BossDeath { .. } => {
                let hold = Fixed::from_ratio(60, 100);
                if p <= hold {
                    Fixed::from_ratio(25, 100)
                } else {
                    let t = (p - hold) / (Fixed::ONE - hold);
                    Fixed::from_ratio(25, 100) + Fixed::from_ratio(75, 100) * t
                }
            }
            _ => Fixed::ONE,
        }
    }

    /// Skip the active skippable beat cleanly and monotonically (never rewinds
    /// `cine_ms` backward). Returns `true` if a beat was skipped so callers
    /// can avoid double-processing the button press.
    #[model(local)]
    pub fn skip_cine(&mut self) -> bool {
        if self.paused || self.screen != Screen::Arena || self.cine_len_ms == 0 {
            return false;
        }
        match self.cine {
            Cine::StoryBeat { .. } => {
                self.clear_cine();
                true
            }
            Cine::BossIntro { .. } => {
                let target = self.cine_len_ms * 78 / 100;
                if self.cine_ms < target {
                    self.cine_ms = target;
                    crate::audio::end_cine_duck();
                    true
                } else {
                    false
                }
            }
            Cine::Transform { .. } => {
                let target = TRANSFORM_HOLD_END_MS.min(self.cine_len_ms);
                if self.cine_ms < target {
                    self.cine_ms = target;
                    self.transform_cine_stage = 3;
                    self.sim.player.invuln = self.sim.player.invuln.max(Fixed::ONE);
                    crate::audio::end_cine_duck();
                    true
                } else {
                    false
                }
            }
            _ => false,
        }
    }

    /// Begin a beat with the contract's precedence rules.
    fn start_cine(&mut self, next: Cine, len_ms: u32) {
        let allowed = match next {
            Cine::BossIntro { .. } => true,
            Cine::BossDeath { .. } => match self.cine {
                Cine::BossDeath { .. } => self.cine_ms >= 300,
                _ => true,
            },
            Cine::Transform { .. } => matches!(
                self.cine,
                Cine::None | Cine::StoryBeat { .. } | Cine::PhaseBeat { .. }
            ),
            Cine::PhaseBeat { .. } | Cine::BossWarn { .. } => {
                matches!(self.cine, Cine::None | Cine::StoryBeat { .. })
            }
            Cine::StoryBeat { .. } => self.cine == Cine::None,
            Cine::None => false,
        };
        if !allowed {
            return;
        }
        self.cine = next;
        self.cine_ms = 0;
        self.cine_len_ms = len_ms;
        self.transform_cine_stage = 0;
        if let Some(cue) = crate::audio::cine_cue(next) {
            self.cues.push_front(cue);
        }
        if let Some([x, y]) = self.cine_focus() {
            let (fx, fy) = (fixed(x), fixed(y));
            match next {
                Cine::BossIntro { boss, .. } => {
                    let c = boss_color(boss);
                    self.fx.cine_intro(fx, fy, c);
                }
                Cine::BossDeath { boss } => {
                    let pal = if self.audit_reward.is_some() {
                        use mirui::prelude::Color;
                        [
                            Color::rgb(255, 194, 54),
                            Color::rgb(255, 239, 157),
                            Color::rgb(255, 250, 221),
                        ]
                    } else {
                        boss_palette(boss)
                    };
                    self.fx.cine_death(fx, fy, pal);
                }
                Cine::Transform { tag } => {
                    self.fx.cine_transform_beat(fx, fy, transform_color(tag), 0);
                }
                _ => {}
            }
        }
    }

    /// Drive the follow weight / zoom / focus / showcase orbit for the current beat.
    fn sync_cine_camera(&mut self) {
        let (ms, len) = self.cine_progress();
        let p = if len == 0 {
            Fixed::ZERO
        } else {
            Fixed::from_ratio(ms.min(len) as i32, len as i32)
        };
        let mut orbit_deg = Fixed::ZERO;
        let mut pitch_blend = Fixed::ZERO;
        let (w, zoom) = match self.cine {
            Cine::BossIntro { .. } => {
                let a = Fixed::from_ratio(28, 100);
                let b = Fixed::from_ratio(78, 100);
                let w = if p < a {
                    p / a
                } else if p <= b {
                    Fixed::ONE
                } else {
                    (Fixed::ONE - p) / (Fixed::ONE - b)
                };
                (w, Fixed::ONE + Fixed::from_ratio(28, 100) * w)
            }
            Cine::Transform { .. } => {
                // Fast swoop-in (0..14%), dramatic close-up orbit hold (14%..84%), smooth release (84%..100%).
                let a = Fixed::from_ratio(14, 100);
                let b = Fixed::from_ratio(84, 100);
                let env = if p < a {
                    p / a
                } else if p <= b {
                    Fixed::ONE
                } else {
                    (Fixed::ONE - p) / (Fixed::ONE - b)
                };
                let sweep = (p / b).clamp(Fixed::ZERO, Fixed::ONE);
                orbit_deg = Fixed::from_int(-34) + Fixed::from_int(68) * sweep;
                pitch_blend = env;
                (env, Fixed::ONE + Fixed::from_ratio(78, 100) * env)
            }
            Cine::PhaseBeat { .. } => {
                let s = Fixed::sin_rad(p * Fixed::PI).max(Fixed::ZERO);
                (
                    Fixed::from_ratio(28, 100) * s,
                    Fixed::ONE + Fixed::from_ratio(12, 100) * s,
                )
            }
            Cine::BossDeath { .. } => {
                // Smooth ease-in -> hold -> ease-out so camera never snaps back.
                let a = Fixed::from_ratio(20, 100);
                let b = Fixed::from_ratio(70, 100);
                let env = if p < a {
                    p / a
                } else if p <= b {
                    Fixed::ONE
                } else {
                    (Fixed::ONE - p) / (Fixed::ONE - b)
                };
                (
                    Fixed::from_ratio(65, 100) * env,
                    Fixed::ONE + Fixed::from_ratio(24, 100) * env,
                )
            }
            _ => (Fixed::ZERO, Fixed::ONE),
        };
        self.fx.cine_w = w.clamp(Fixed::ZERO, Fixed::ONE);
        self.fx.cine_zoom = zoom;
        self.fx.cine_orbit_deg = orbit_deg;
        self.fx.cine_pitch_blend = pitch_blend.clamp(Fixed::ZERO, Fixed::ONE);
        self.fx.rig.set_zoom_target(zoom);
        self.fx.cine_focus = if self.has_camera_cine() {
            self.cine_focus()
                .map(|[x, y]| [fixed(x), Fixed::ZERO, fixed(y)])
        } else {
            None
        };
    }

    /// Where the player stands, in world units.
    pub fn player_pos(&self) -> [Fixed; 2] {
        [self.sim.player.x, self.sim.player.y]
    }

    /// Whether damage numbers are drawn.
    pub fn damage_numbers(&self) -> bool {
        self.save.read(|s| s.dmg_numbers)
    }

    /// Replace the progression snapshot: the live one the collection screens
    /// read and the bytes the next run starts from.
    pub fn set_meta(&mut self, meta: MetaState) {
        self.save.update(|s| s.meta_bytes = meta.encode());
        self.sim.set_meta(meta);
    }

    /// Take a hero. A locked one is refused, so every path that can land on a
    /// card — tap, digit, arrow — ends on a hero the player may play.
    pub fn select_character(&mut self, character: CharacterId) {
        if !self.character_unlocked(character) {
            return;
        }
        self.selected_character = character;
        if !self.tainted_unlocked(character) {
            self.selected_tainted = false;
        }
        let pool = character.def().start_weapons;
        if !pool.contains(&self.selected_weapon) {
            self.selected_weapon = pool.first().copied().unwrap_or(WeaponId::ALL[0]);
        }
    }

    pub fn select_weapon(&mut self, weapon: WeaponId) {
        self.selected_weapon = weapon;
    }

    pub fn set_danger(&mut self, danger: u8) {
        self.danger = danger.min(5);
    }

    /// Pin the seed the next run starts from; the run in progress keeps its
    /// own. Every run after it replays the same until the pin is lifted.
    pub fn set_run_seed(&mut self, seed: u64) {
        self.run_seed = seed;
        self.seed_pinned = true;
    }

    /// Lift the pin: runs take a fresh seed again.
    pub fn unpin_run_seed(&mut self) {
        self.seed_pinned = false;
    }

    /// Keep the existing run until the final confirmation. Browsing another
    /// loadout, changing focus, or pressing Enter twice can't discard it.
    pub fn request_run_change(&mut self, action: RunChange) {
        if self.pending_run_change.is_some() {
            return;
        }
        self.pending_run_change = Some(action);
        self.discard_selected = false;
        if !self.can_resume {
            self.resolve_run_change(true);
        }
    }

    pub fn resolve_run_change(&mut self, discard: bool) {
        let Some(action) = self.pending_run_change.take() else {
            return;
        };
        self.discard_selected = false;
        if !discard {
            self.cues.push(crate::audio::UI_MOVE);
            return;
        }
        match (action, self.screen) {
            (RunChange::New, Screen::WeaponSelect) => self.start_run(),
            (RunChange::Daily, Screen::Title) => self.start_daily_challenge(),
            (RunChange::Abandon, Screen::Arena) if self.paused => {
                self.abandon();
                self.cues.push(crate::audio::UI_MOVE);
            }
            _ => {}
        }
    }

    pub fn abandon(&mut self) {
        if self.screen == Screen::Arena {
            self.clear_run_save();
            self.clear_cine();
            self.fx.clear_boss_banter();
            self.work_order_open = false;
            self.receipt_png_status = ReceiptPngStatus::Idle;
            self.receipt_png_path.clear();
            if self.sim.endless_continued {
                // Voluntarily ending Endless Overtime preserves the base victory
                // honor and persists endless high-water records without re-settling.
                self.before_defeat = None;
                self.sim.settle_endless_extension();
                self.sim.player.alive = false;
                self.sim.phase = Phase::Victory;
                let mut s = self.sim.summary();
                s.victory = true;
                s.ending = crate::sim::EndingId::InfiniteLap;
                self.summary = Some(s);
                let meta_bytes = self.sim.meta.encode();
                self.save.update(|save| save.meta_bytes = meta_bytes);
                let _ = self.checkpoints.flush_profile(&self.save);
            } else {
                self.summary = Some(self.sim.summary());
                // Restore persisted meta so abandoned discoveries do not ghost into Codex.
                if let Some(meta) = self.save.read(|s| MetaState::decode(&s.meta_bytes)) {
                    self.sim.set_meta(meta);
                }
            }
            self.sync_ring_telemetry();
            self.results_rumor =
                crate::rumors::pick_rumor(&self.sim.meta, Some(&self.sim), self.sim.config.seed);
            self.results_tab = ResultsTab::Report;
            self.item_page = 0;
            self.unlocks = Unlocks::default();
            self.screen = Screen::Results;
            self.paused = false;
            self.stats_panel = false;
            self.close_settings();
            self.meta_ui().update(|s| s.open = false);
            self.input.clear();
            self.sync_hud();
        }
    }

    pub fn enter_splash(&mut self) {
        self.screen = Screen::Splash;
        self.last_screen = Some(Screen::Splash);
        self.screen_ms = self.clock_ms;
        self.splash_beat = 0;
        self.revision = self.revision.wrapping_add(1);
    }

    pub fn skip_splash(&mut self) {
        if self.screen != Screen::Splash {
            return;
        }
        self.screen = Screen::Title;
        self.last_screen = Some(Screen::Title);
        self.screen_ms = self.clock_ms;
        self.focus_index = self.default_title_focus();
        self.input.clear();
        self.revision = self.revision.wrapping_add(1);
    }

    /// Whether the save has a prior run ready for 1-click Quick Deploy.
    pub fn has_quick_deploy(&self) -> bool {
        self.can_resume || self.save.runs() > 0 || self.sim.meta.runs > 0
    }

    /// Default focused vertical menu item on entering Title.
    pub fn default_title_focus(&self) -> u8 {
        if self.has_quick_deploy() {
            TITLE_FOCUS_QUICK
        } else {
            TITLE_FOCUS_START
        }
    }

    /// Valid vertical focus slots on Title in top-to-bottom order.
    fn title_focus_slots(&self) -> ([u8; 9], usize) {
        let mut slots = [0u8; 9];
        let mut n = 0usize;
        slots[n] = TITLE_FOCUS_MODE;
        n += 1;
        if self.has_quick_deploy() {
            slots[n] = TITLE_FOCUS_QUICK;
            n += 1;
        }
        slots[n] = TITLE_FOCUS_START;
        n += 1;
        slots[n] = TITLE_FOCUS_RECORDS;
        n += 1;
        slots[n] = TITLE_FOCUS_CODEX;
        n += 1;
        slots[n] = TITLE_FOCUS_ACH;
        n += 1;
        slots[n] = TITLE_FOCUS_SETTINGS;
        n += 1;
        slots[n] = TITLE_FOCUS_DAILY;
        n += 1;
        #[cfg(not(target_arch = "wasm32"))]
        {
            slots[n] = TITLE_FOCUS_QUIT;
            n += 1;
        }
        (slots, n)
    }

    fn step_title_focus(&mut self, delta: isize) {
        self.clear_title_hover();
        let (slots, len) = self.title_focus_slots();
        let pos = slots[..len]
            .iter()
            .position(|&s| s == self.focus_index)
            .unwrap_or(0);
        let next = (pos as isize + delta).clamp(0, len.saturating_sub(1) as isize) as usize;
        if slots[next] != self.focus_index {
            self.focus_index = slots[next];
            self.cues.push(crate::audio::UI_MOVE);
        }
    }

    /// Sync Title focus to a hovered menu row (silent no-op if already focused).
    pub fn set_title_focus(&mut self, slot: u8) {
        if self.screen != Screen::Title {
            return;
        }
        let (slots, len) = self.title_focus_slots();
        if slots[..len].contains(&slot) && self.focus_index != slot {
            self.focus_index = slot;
            self.cues.push(crate::audio::UI_MOVE);
        }
    }

    /// Silently restore Title focus to the primary Play / Continue row (e.g.
    /// after clicking a mode card so pressing Enter starts immediately).
    pub fn reset_title_focus_to_default(&mut self) {
        if self.screen == Screen::Title {
            self.focus_index = self.default_title_focus();
        }
    }

    /// Launch today's deterministic fixed-seed Daily Tower Challenge directly
    /// into Arena (preserves personal `last_*` Quick Deploy configuration).
    pub fn start_daily_challenge(&mut self) {
        self.sim = Sim::new_daily(crate::sim::daily_day_code());
        let meta = self
            .save
            .read(|s| MetaState::decode(&s.meta_bytes).unwrap_or_default());
        self.sim.set_meta(meta);
        self.sim.set_kpi_protocol(KpiProtocol::NONE);
        self.cues.push(crate::audio::UI_CONFIRM);
        self.enter_run(false);
    }

    /// Continue the suspended run first. With no checkpoint this remains
    /// one-click deployment of the selected loadout.
    pub fn quick_deploy(&mut self) {
        if self.screen == Screen::Title && self.can_resume {
            if let Some(sim) = self.checkpoints.restore() {
                self.sim = sim;
                self.cues.push(crate::audio::UI_CONFIRM);
                self.enter_run(true);
            }
            return;
        }
        if !self.character_unlocked(self.selected_character) {
            self.selected_character = CharacterId::ALL[0];
        }
        let starters = self.selected_character.def().start_weapons;
        if !starters.contains(&self.selected_weapon) {
            self.selected_weapon = starters[0];
        }
        if self.selected_tainted && !self.tainted_unlocked(self.selected_character) {
            self.selected_tainted = false;
        }
        self.cues.push(crate::audio::UI_CONFIRM);
        self.start_run();
    }

    /// Request a clean shutdown of the desktop host loop.
    pub fn request_quit(&mut self) {
        self.quit_requested = true;
    }

    /// Add horizontal drag rotation (degrees) to the Title 3D hero showcase.
    pub fn add_title_showcase_yaw(&mut self, delta_deg: Fixed) {
        let turn = Fixed::from_int(360);
        let mut y = self.title_showcase_yaw + delta_deg;
        while y >= turn {
            y -= turn;
        }
        while y < Fixed::ZERO {
            y += turn;
        }
        self.title_showcase_yaw = y;
    }

    fn activate_title_focus(&mut self) {
        match self.focus_index {
            TITLE_FOCUS_MODE => self.toggle_mode(),
            TITLE_FOCUS_QUICK if self.has_quick_deploy() => self.quick_deploy(),
            TITLE_FOCUS_RECORDS => {
                self.meta_ui().update(|s| s.show_records());
                self.cues.push(crate::audio::UI_MOVE);
            }
            TITLE_FOCUS_CODEX => {
                self.meta_ui().update(|s| s.show(false));
                self.cues.push(crate::audio::UI_MOVE);
            }
            TITLE_FOCUS_ACH => {
                self.meta_ui().update(|s| s.show(true));
                self.cues.push(crate::audio::UI_MOVE);
            }
            TITLE_FOCUS_SETTINGS => {
                self.open_settings();
                self.cues.push(crate::audio::UI_MOVE);
            }
            TITLE_FOCUS_DAILY => self.request_run_change(RunChange::Daily),
            TITLE_FOCUS_QUIT => {
                #[cfg(not(target_arch = "wasm32"))]
                {
                    self.cues.push(crate::audio::UI_MOVE);
                    self.request_quit();
                }
            }
            _ => {
                self.confirm();
                self.cues.push(crate::audio::UI_CONFIRM);
            }
        }
    }

    /// Host lifecycle hooks use this directly, even if no further tick is due.
    pub fn save_progress(&mut self) {
        self.autosave_run(true);
    }

    pub fn save_to_title(&mut self) {
        if self.screen != Screen::Arena || !self.paused || !self.can_resume {
            return;
        }
        self.back_to_title();
        if self.screen == Screen::Title {
            self.cues.push(crate::audio::UI_CONFIRM);
        }
    }

    pub fn back_to_title(&mut self) {
        if self.practice.is_some() {
            self.finish_practice();
            return;
        }
        self.plan_cancel();
        if self.screen == Screen::Arena {
            self.save_progress();
            if self.checkpoint_failed {
                return;
            }
            if let Some(meta) = self.save.read(|s| MetaState::decode(&s.meta_bytes)) {
                self.sim.set_meta(meta);
            }
        }
        self.before_defeat = None;
        self.aftermath = Aftermath::default();
        self.clear_cine();
        self.fx.clear_boss_banter();
        self.work_order_open = false;
        self.receipt_png_status = ReceiptPngStatus::Idle;
        self.receipt_png_path.clear();
        self.pinned_seed = None;
        self.seed_error = false;
        self.copy_modal_open = false;
        self.results_rumor = None;
        // Restore personal mode/danger preferences only if a transient URL challenge overrode them.
        if self.url_challenge_active {
            self.url_challenge_active = false;
            if let Some(meta) = self.save.read(|s| MetaState::decode(&s.meta_bytes)) {
                self.selected_mode = match meta.last_mode {
                    1 => RunMode::Classic,
                    3 => RunMode::BossRush,
                    _ => RunMode::Tower,
                };
                self.danger = meta.last_danger.min(5);
            }
        }
        self.screen = Screen::Title;
        self.paused = false;
        self.stats_panel = false;
        self.summary = None;
        self.focus_index = self.default_title_focus();
        self.close_settings();
        self.meta_ui().update(|s| {
            s.open = false;
            s.records = false;
        });
        self.input.clear();
    }

    pub fn back(&mut self) {
        match self.screen {
            Screen::CharSelect => {
                self.screen = Screen::Title;
                self.focus_index = self.default_title_focus();
            }
            Screen::WeaponSelect => self.screen = Screen::CharSelect,
            Screen::Results => self.back_to_title(),
            _ => {}
        }
    }

    pub fn set_focus(&mut self, focused: bool) {
        self.input.focused = focused;
        if !focused {
            self.ring_drag = None;
            self.save_progress();
            self.input.clear();
        }
    }

    pub fn set_visible(&mut self, visible: bool) {
        self.input.suspended = !visible;
        if !visible {
            self.ring_drag = None;
            self.save_progress();
            self.input.clear();
        }
    }

    pub fn confirm(&mut self) {
        if self.aftermath.holding() {
            self.skip_aftermath();
            return;
        }
        match self.screen {
            Screen::Splash => self.skip_splash(),
            Screen::Title => self.screen = Screen::CharSelect,
            Screen::CharSelect => {
                if self.character_unlocked(self.selected_character) {
                    self.screen = Screen::WeaponSelect;
                }
            }
            Screen::WeaponSelect => self.request_run_change(RunChange::New),
            Screen::Arena => {
                if self.paused {
                    self.toggle_pause();
                } else if self.sim.phase == Phase::Shop {
                    self.request_next_wave();
                }
            }
            Screen::Results => self.start_run(),
        }
    }

    /// Move the character selection `step` cards through the roster: one card
    /// across, or one row up or down. Left and right run along the roster and
    /// stop at its ends; up and down stay in their column and do nothing past
    /// the first or last row. Locked heroes are skipped, so the arrows always
    /// land somewhere playable.
    fn char_select_step(&mut self, step: isize) {
        let Some(index) = CharacterId::ALL
            .iter()
            .position(|character| *character == self.selected_character)
        else {
            return;
        };
        let last = CharacterId::ALL.len() as isize - 1;
        let target = index as isize + step;
        let mut next = if step.abs() > 1 {
            if target < 0 || target > last {
                return;
            }
            target
        } else {
            target.clamp(0, last)
        };
        while !self.character_unlocked(CharacterId::ALL[next as usize]) {
            next += step.signum();
            if next < 0 || next > last {
                return;
            }
        }
        self.select_character(CharacterId::ALL[next as usize]);
        self.cues.push(crate::audio::UI_MOVE);
    }

    /// Keyboard selection. The selection screens raise `UI_MOVE` here only
    /// when the choice actually moved: their tap handlers drive
    /// `select_character` / `select_weapon` directly and the title / results
    /// taps queue their own cues.
    fn key_select(&mut self, index: usize) {
        if self.choose_index(index) {
            self.cues.push(crate::audio::UI_MOVE);
        }
    }

    fn check_run_end(&mut self) {
        if self.practice.is_some() {
            return;
        }
        if self.screen == Screen::Arena
            && self.summary.is_none()
            && matches!(self.sim.phase, Phase::Victory | Phase::Defeat)
        {
            if !self.aftermath.holding() {
                self.clear_cine();
            }
            self.fx.clear_boss_banter();
            self.work_order_open = false;
            self.receipt_png_status = ReceiptPngStatus::Idle;
            self.receipt_png_path.clear();

            let summary = if self.sim.endless_continued {
                // Endless Overtime continuation: the base Tower clear already
                // settled runs/victories/kills/history once. Only update
                // high-water records and preserve the run's victory honor.
                self.before_defeat = None;
                let fell_in_endless = self.sim.phase == Phase::Defeat;
                self.sim.settle_endless_extension();
                if fell_in_endless {
                    self.sim.player.alive = false;
                    self.sim.phase = Phase::Victory;
                }
                let mut s = self.sim.summary();
                s.victory = true;
                if fell_in_endless {
                    s.ending = crate::sim::EndingId::InfiniteLap;
                }
                self.unlocks = Unlocks::default();
                let mut unlocked_any = false;
                for event in self.sim.drain_events() {
                    if let SimEvent::AchievementUnlocked { id } = event {
                        crate::ui::achievements::enqueue_unlocked(
                            &mut self.ui.achievement_banner.borrow_mut(),
                            id,
                        );
                        unlocked_any = true;
                    }
                }
                if self.aftermath.holding() {
                    self.aftermath.achievement = unlocked_any;
                } else if unlocked_any {
                    self.cues.push_front(crate::audio::MEDAL);
                }
                let meta_bytes = self.sim.meta.encode();
                self.save.update(|save| save.meta_bytes = meta_bytes);
                if self.checkpoints.flush_profile(&self.save) {
                    self.clear_run_save();
                } else {
                    self.checkpoints.begin();
                    self.can_resume = false;
                    self.checkpoint_failed = false;
                }
                s
            } else {
                self.before_defeat = self.sim.can_hotfix_revive().then(|| {
                    self.save
                        .read(|s| crate::save::BeforeDefeat::capture(s, self.sim.meta))
                });
                self.sim.settle_meta();
                let summary = self.sim.summary();
                self.unlocks = self.sim.unlocks;
                // Drain newly emitted achievement unlocks so both SFX and unlock
                // banners fire reliably instead of being swallowed by save sync.
                let mut unlocked_any = false;
                for event in self.sim.drain_events() {
                    if let SimEvent::AchievementUnlocked { id } = event {
                        crate::ui::achievements::enqueue_unlocked(
                            &mut self.ui.achievement_banner.borrow_mut(),
                            id,
                        );
                        unlocked_any = true;
                    }
                }
                if self.aftermath.holding() {
                    self.aftermath.achievement = unlocked_any;
                } else if unlocked_any {
                    self.cues.push_front(crate::audio::MEDAL);
                }
                let meta_bytes = self.sim.meta.encode();
                self.save.update(|s| s.meta_bytes = meta_bytes);
                self.save.record_run(
                    summary.character,
                    // A tower's scaling wave is not a Classic personal best.
                    if self.sim.tower.active {
                        0
                    } else {
                        summary.wave
                    },
                    summary.kills,
                    summary.victory,
                );
                if self.checkpoints.flush_profile(&self.save) {
                    self.clear_run_save();
                } else {
                    // Leave the last known-good run on disk if the profile write
                    // failed. A later profile autosave invalidates it by run count.
                    self.checkpoints.begin();
                    self.can_resume = false;
                    self.checkpoint_failed = false;
                }
                summary
            };
            self.summary = Some(summary);
            self.sync_ring_telemetry();
            self.results_rumor =
                crate::rumors::pick_rumor(&self.sim.meta, Some(&self.sim), self.sim.config.seed);
            self.item_page = 0;
            self.results_tab = ResultsTab::Report;
            self.retry_result = None;
            self.review_open = false;
            if !self.aftermath.holding() {
                self.screen = Screen::Results;
            }
            self.paused = false;
            self.stats_panel = false;
            self.close_settings();
            self.meta_ui().update(|s| s.open = false);
            self.input.clear();
            self.sync_hud();
        }
    }

    fn refresh(&mut self) {
        // Title/collection screens read the live meta; refresh it from the save
        // so a restored archive is reflected without starting a run.
        if self.screen == Screen::Title
            && let Some(meta) = self.save.read(|s| MetaState::decode(&s.meta_bytes))
            && (meta.runs != self.sim.meta.runs
                || meta.ach != self.sim.meta.ach
                || meta.endings != self.sim.meta.endings
                || meta.last_mode != self.sim.meta.last_mode)
        {
            self.sim.set_meta(meta);
            if meta.last_mode == 1 {
                self.selected_mode = RunMode::Classic;
            } else if meta.last_mode == 2 {
                self.selected_mode = RunMode::Tower;
            } else if meta.last_mode == 3 {
                self.selected_mode = RunMode::BossRush;
            }
            if let Some(&c) = CharacterId::ALL.get(usize::from(meta.last_character))
                && meta.char_unlocked(c)
            {
                self.selected_character = c;
                let starters = c.def().start_weapons;
                if let Some(&w) = WeaponId::ALL.get(usize::from(meta.last_weapon))
                    && starters.contains(&w)
                {
                    self.selected_weapon = w;
                } else {
                    self.selected_weapon = starters[0];
                }
            }
            self.danger = meta.last_danger.min(5);
            self.selected_tainted = meta.last_tainted && meta.has_tainted(self.selected_character);
            if self.has_quick_deploy() && self.focus_index == TITLE_FOCUS_START {
                self.focus_index = TITLE_FOCUS_QUICK;
            }
        }

        self.sync_hud();
        self.sync_menus();
        self.autosave_run(self.sim.phase != Phase::Arena);
        self.revision = self.revision.wrapping_add(1);
    }

    fn sync_hud(&mut self) {
        if self.sim.phase != Phase::Arena || self.sim.tower.active_combat_room.is_some() {
            self.entry_title_ms = None;
        }
        let prev_xforms = self.hud.transformations;
        let now_xforms = self.sim.transformations;
        let newly = now_xforms & !prev_xforms;
        if newly != 0 && self.practice.is_none() {
            let cine_enabled = self.save.read(|s| s.transform_cine);
            let mut started_now = false;
            for tag in TransformTag::ALL {
                if (newly & tag.bit()) != 0 {
                    if cine_enabled
                        && self.screen == Screen::Arena
                        && self.autoplay != Autoplay::All
                    {
                        if !started_now
                            && self.sim.phase == Phase::Arena
                            && matches!(
                                self.cine,
                                Cine::None | Cine::StoryBeat { .. } | Cine::PhaseBeat { .. }
                            )
                        {
                            self.latest_transform = Some(tag);
                            self.start_cine(Cine::Transform { tag }, TRANSFORM_CINE_MS);
                            self.sim.cinematic = self.blocks_sim_cine();
                            self.sync_cine_camera();
                            started_now = true;
                        } else {
                            // Completed inside Shop/LevelUp or simultaneously with another set:
                            // enqueue in the 5-bit mask so EVERY set gets its additive assembly!
                            self.pending_transform_queue |= tag.bit();
                        }
                    } else {
                        self.latest_transform = Some(tag);
                        self.transform_banner_tag = Some(tag);
                        self.transform_banner_ms = self.clock_ms;
                        self.cues.push_front(crate::audio::LEVEL_UP);
                    }
                }
            }
        }
        let player = &self.sim.player;
        let boss = self
            .sim
            .boss_uid
            .and_then(|uid| self.sim.enemies.iter().find(|enemy| enemy.uid == uid));
        if self.last_phase != Some(self.sim.phase) {
            self.last_phase = Some(self.sim.phase);
            self.route_picker = None;
            self.phase_ms = self.clock_ms;
            self.focus_index = if self.sim.phase == Phase::Shop { 5 } else { 0 };
            if self.sim.phase == Phase::Shop {
                self.stats_panel = false;
                self.set_shop_tab(0);
                self.clear_shop_hover();
                self.last_market_focus = 0;
            }
            self.selected_ring_slot = None;
            self.ring_swap_armed = false;
            self.selected_item_index = None;
            self.item_page = 0;
        }
        let dash_ready_pct = if self.sim.dash.cooldown_max > Fixed::ZERO {
            ((Fixed::ONE
                - (self.sim.dash.cooldown / self.sim.dash.cooldown_max)
                    .clamp(Fixed::ZERO, Fixed::ONE))
                * 100)
                .round()
                .to_int()
        } else {
            100
        };
        let context_prompt = if self.sim.phase == Phase::Arena
            && self.practice.is_none()
            && !self.work_order_open
        {
            if self.sim.can_continue_trial() {
                ContextPrompt::TrialWave
            } else if let Some(pi) = self.sim.nearest_pedestal() {
                let ped = self.sim.world_props.pedestals[pi];
                let tier = crate::sim::shop::offer_effective_tier(ped.kind);
                let debt_cost = self
                    .sim
                    .preview_tech_debt(crate::sim::shop::debt_cost_for_tier(tier), true);
                ContextPrompt::Pedestal {
                    kind: ped.kind,
                    vault_choice: ped.is_vault,
                    price: ped.price,
                    debt_cost,
                    can_afford: ped.price <= 0 || player.materials >= ped.price,
                    can_debt: ped.price > 0 && self.sim.debt.pct < 100,
                }
            } else if self.sim.near_vault_door() {
                let pay_cost = self.sim.vault_pay_cost();
                let (debt_cost, can_debt) = self.sim.vault_credit();
                ContextPrompt::VaultGate {
                    pay_cost,
                    debt_cost,
                    can_afford: player.materials >= pay_cost,
                    can_debt,
                }
            } else if self.sim.near_black_market_rift() {
                ContextPrompt::BlackMarketRift
            } else if let Some(fidx) = self.sim.near_facility() {
                let prop = self.sim.world_props.props[fidx];
                match prop.kind {
                    crate::sim::PropKind::PerformanceRoulette => {
                        let (uses_shield, vital_cost, can_vital, debt_cost, can_debt, uses_left) =
                            self.sim.performance_roulette_terms(fidx);
                        ContextPrompt::PerformanceRoulette {
                            uses_left,
                            uses_shield,
                            vital_cost,
                            can_vital,
                            debt_cost,
                            can_debt,
                        }
                    }
                    crate::sim::PropKind::RefactorTerminal => {
                        let uses_left = 2u8.saturating_sub(prop.hits);
                        let candidate = self.sim.refactor_candidate().map(|(_, id, t)| (id, t));
                        let has_item = candidate.is_some();
                        ContextPrompt::RefactorTerminal {
                            uses_left,
                            candidate,
                            can_debt: uses_left > 0 && has_item && self.sim.debt.pct > 0,
                            can_extract: uses_left > 0 && has_item,
                        }
                    }
                    crate::sim::PropKind::InternDesk => {
                        let (uses_left, cost, can_use, already_maxed, graduated) =
                            self.sim.intern_desk_status(fidx);
                        ContextPrompt::InternDesk {
                            uses_left,
                            cost,
                            can_use,
                            already_maxed,
                            graduated,
                            has_intern: self.sim.intern.active,
                        }
                    }
                    _ => ContextPrompt::None,
                }
            } else if self.sim.near_vending_shredder().is_some() {
                ContextPrompt::VendingShredder {
                    cost: 20,
                    can_afford: player.materials >= 20,
                }
            } else if self.sim.near_glitch_rift() {
                ContextPrompt::GlitchRift {
                    can_nasdaq: self.sim.tower.can_enter_nasdaq_5f,
                    can_void_404: self.sim.tower.can_enter_void_404,
                    can_prod_b2: self.sim.tower.can_enter_prod_b2,
                }
            } else if self.sim.near_elevator() {
                ContextPrompt::Elevator {
                    floor: self.sim.tower.floor,
                    lap: self.sim.tower.lap,
                }
            } else if self.sim.near_work_order() {
                ContextPrompt::WorkOrder {
                    kind: self.sim.work_order.kind,
                }
            } else if self.sim.near_shop_workbench() {
                ContextPrompt::ShopBench
            } else if self.sim.near_robbed_shop_workbench() {
                ContextPrompt::ShopBenchRobbed
            } else {
                ContextPrompt::None
            }
        } else {
            ContextPrompt::None
        };
        let lockdown_secs = self
            .sim
            .tower
            .vault_lockdown_timer
            .ceil()
            .to_int()
            .clamp(0, 255) as u8;
        self.hud = HudView {
            character: self.sim.config.character,
            hp: player.hp.round().to_int(),
            max_hp: player.max_hp.round().to_int(),
            shield: player.shield.round().to_int(),
            max_shield: player.max_shield.round().to_int(),
            debt_pct: self.sim.debt.pct,
            debt_tier: self.sim.debt.tier(),
            collector_eta: self.sim.collector_eta(),
            lock_pct: (self.sim.boss_arena.locked_slot_timer / crate::sim::boss_ai::CHAIN_DURATION
                * 100)
                .ceil()
                .to_int()
                .clamp(0, 100) as u8,
            mobility: self.sim.mobility(),
            flight_charge: self.sim.flight_equipped().then(|| self.sim.flight_ready()),
            flight_tenths: (self.sim.flight_left() * 10).ceil().to_int() as u8,
            resign_tenths: (self.sim.resign_left() * 10).ceil().to_int().clamp(0, 255) as u8,
            clean_arch_ready: self.sim.debt.pct < 30
                && self.sim.player.real_hp_lost_wave == Fixed::ZERO
                && !self.sim.debt.clean_reward_claimed,
            tainted: self.sim.tainted,
            blueprint_pm: self.sim.tainted_kind() == Some(crate::sim::TaintedKind::BlueprintPm),
            blueprint_frags: self.sim.blueprint_frags,
            combo_count: if self.fx.combo_tier() > 0 {
                self.fx.combo_count
            } else {
                0
            },
            combo_tier: self.fx.combo_tier(),
            combo_timer_pct: if self.fx.combo_count >= 5 {
                ((u64::from(self.fx.combo_ms) * 100 + 1_300) / 2_600).min(100) as u8
            } else {
                0
            },
            dash_ready_pct,
            active_artifact: self.sim.active.artifact,
            active_charge: self.sim.active.charge,
            active_max_charge: self.sim.active.max_charge,
            macro_slot: self.sim.active.macro_slot,
            aim_manual: self.sim.active.aim_mode == AimMode::Manual,
            ring_closed_loop: self.sim.ring_closed_loop,
            ring_link_count: self.sim.ring_link_count,
            ring_active_flags: self.sim.active_ring_synergy_mask(),
            transformations: self.sim.transformations,
            tag_counts: self.sim.tag_counts,
            oom_disaster_resonance: self.sim.has_oom_disaster_resonance(),
            oom_fusions: self.sim.oom_fusions_count,
            refactor_cost: self.sim.refactor_debt_cost(),
            refactor_merge_ready: self.sim.refactor_merge_ready(),
            overdraft_debt_cost: self.sim.overdraft_reroll_debt_cost(),
            can_refactor_debt: self.sim.can_refactor_debt(),
            refactor_locked_fresh: self.sim.debt.pct > 0 && self.sim.refactorable_debt() == 0,
            clearance_cost: self.sim.clearance_box_cost(),
            tower_active: self.sim.tower.active,
            tower_floor: self.sim.tower.floor,
            tower_lap: self.sim.tower.lap,
            tower_vault_unlocked: self.sim.tower.vault_unlocked,
            tower_lockdown_secs: lockdown_secs,
            tower_elevator_ready: self.sim.tower.elevator_ready,
            shop_discount_pct: self.sim.route_fork.shop_discount_pct,
            route: RouteView::read(&self.sim),
            surface_buffs: (u8::from(self.sim.world_props.player_coffee_haste)
                * SURFACE_BUFF_COFFEE)
                | (u8::from(self.sim.world_props.player_cryo_skate) * SURFACE_BUFF_CRYO)
                | (u8::from(self.sim.world_props.player_steam_dodge) * SURFACE_BUFF_STEAM)
                | (u8::from(self.sim.world_props.player_iced_americano) * SURFACE_BUFF_AMERICANO),
            context_prompt,
            room_cue: self.sim.room_cue(),
            room_signal: self.sim.room_signal(),
            field_cue: self.sim.field_cue(),
            level: player.level,
            xp: player.xp,
            xp_next: player.xp_next,
            materials: player.materials,
            wave: self.sim.wave,
            time_left_tenths: (self.sim.wave_time_left() * 10).round().to_int(),
            // HUD, menus and the music director follow the visible scene.
            phase: if self.aftermath.holding() {
                Phase::Arena
            } else {
                self.sim.phase
            },
            branch_hp: self
                .sim
                .merge_pair()
                .map(|pair| pair.map(|i| self.sim.enemies[i].branch_percent())),
            counter: self.sim.counter_hint(),
            rebase_secs: self.sim.boss_arena.merge_rebase_timer.ceil().to_int(),
            boss_hp_pct: boss
                .map(|b| {
                    let fraction =
                        b.hp.clamp(Fixed::ZERO, b.max_hp) / b.max_hp.max(Fixed::from_ratio(1, 256));
                    (fraction * 100)
                        .round()
                        .to_int()
                        .max(i32::from(b.hp > Fixed::ZERO))
                })
                .unwrap_or(0),
            boss_name: boss.map(|b| b.kind),
            boss_phase: boss.map(|b| b.phase.saturating_add(1)).unwrap_or(0),
            boss_posture_pct: boss
                .map(|b| {
                    if b.stagger_timer > Fixed::ZERO {
                        // Extra time from arena objectives holds at full.
                        let span = crate::sim::BOSS_STAGGER_DURATION;
                        (b.stagger_timer.min(span) * 100 / span).ceil().to_int()
                    } else {
                        b.posture.round().to_int().clamp(0, 100)
                    }
                })
                .unwrap_or(0),
            boss_staggered: boss.is_some_and(|b| b.stagger_timer > Fixed::ZERO),
            boss_is_collector: boss
                .is_some_and(|b| b.boss_role == crate::sim::BossRole::DebtCollector),
            boss_role: boss
                .map(|b| b.boss_role)
                .unwrap_or(crate::sim::BossRole::Standard),
            boss_heat_pct: if boss.is_some_and(|b| {
                b.boss_role == crate::sim::BossRole::Standard && b.kind == EnemyId::TheBurnout
            }) {
                self.sim.boss_arena.heat_pct.round().to_int().clamp(0, 100) as u8
            } else {
                0
            },
            boss_in_cool_zone: self.sim.boss_arena.player_in_cool_zone,
            boss_charge_step: boss.and_then(|b| b.charge_step()).map_or(0, |(s, _)| s),
            boss_charge_total: boss.and_then(|b| b.charge_step()).map_or(0, |(_, t)| t),
            boss_obj_cur: {
                use crate::sim::{BossNodeKind, BossRole};
                match boss.map(|b| (b.boss_role, b.kind)) {
                    Some((BossRole::Standard, EnemyId::Butcher)) => {
                        self.sim
                            .boss_arena
                            .nodes
                            .iter()
                            .filter(|n| n.active && n.kind == BossNodeKind::SupportPillar)
                            .count() as u8
                    }
                    Some((BossRole::Standard, EnemyId::TheDeadline)) => {
                        self.sim
                            .boss_arena
                            .nodes
                            .iter()
                            .filter(|n| n.active && n.kind == BossNodeKind::AlarmNode)
                            .count() as u8
                    }
                    Some((BossRole::Standard, EnemyId::ProdOutage)) => self
                        .sim
                        .boss_arena
                        .nodes
                        .iter()
                        .filter(|n| {
                            n.active && n.kind == BossNodeKind::ServerRack && n.aux >= Fixed::ONE
                        })
                        .count()
                        as u8,
                    Some((BossRole::LegacyMonolith, _)) => self
                        .sim
                        .boss_arena
                        .nodes
                        .iter()
                        .filter(|n| n.active && n.kind == BossNodeKind::DbShard)
                        .count() as u8,
                    Some((BossRole::Standard, EnemyId::Brood)) => {
                        self.sim
                            .boss_arena
                            .nodes
                            .iter()
                            .filter(|n| n.active && n.kind == BossNodeKind::BugEgg)
                            .count() as u8
                    }
                    Some((BossRole::Standard, EnemyId::KunIdol)) => {
                        self.sim
                            .boss_arena
                            .nodes
                            .iter()
                            .filter(|n| n.active && n.kind == BossNodeKind::GoldenBall)
                            .count() as u8
                    }
                    Some((BossRole::Standard, EnemyId::MilkFrogKing)) => {
                        self.sim
                            .boss_arena
                            .nodes
                            .iter()
                            .filter(|n| n.active && n.kind == BossNodeKind::FrogTotem)
                            .count() as u8
                    }
                    Some((BossRole::Standard, EnemyId::PieChartOverlord)) => {
                        self.sim
                            .boss_arena
                            .nodes
                            .iter()
                            .filter(|n| n.active && n.kind == BossNodeKind::PieSlice)
                            .count() as u8
                    }
                    _ => 0,
                }
            },
            boss_obj_max: {
                use crate::sim::{BossNodeKind, BossRole};
                match boss.map(|b| (b.boss_role, b.kind)) {
                    Some((BossRole::Standard, EnemyId::Butcher)) => 4,
                    Some((BossRole::Standard, EnemyId::TheDeadline))
                    | Some((BossRole::Standard, EnemyId::MilkFrogKing))
                    | Some((BossRole::LegacyMonolith, _)) => 3,
                    Some((BossRole::Standard, EnemyId::ProdOutage)) => {
                        self.sim
                            .boss_arena
                            .nodes
                            .iter()
                            .filter(|n| n.active && n.kind == BossNodeKind::ServerRack)
                            .count() as u8
                    }
                    _ => 0,
                }
            },
            boss_sticky_count: if boss.is_some_and(|b| {
                b.boss_role == crate::sim::BossRole::Standard && b.kind == EnemyId::ScopeCreep
            }) {
                self.sim
                    .boss_arena
                    .nodes
                    .iter()
                    .filter(|n| n.active && n.kind == crate::sim::BossNodeKind::StickyNote)
                    .count() as u8
            } else {
                0
            },
            boss_armor_shred: if boss.is_some_and(|b| {
                b.boss_role == crate::sim::BossRole::Standard && b.kind == EnemyId::Brood
            }) {
                self.sim
                    .boss_arena
                    .armor_shred
                    .round()
                    .to_int()
                    .clamp(0, 99) as u8
            } else {
                0
            },
            enemy_count: self.sim.enemies.len() as u32,
            kills: self.battle_kills(),
            daily_run: self.sim.daily_run,
            daily_mutator: self.sim.daily_mutator(),
            hidden_floor_hint: self.sim.hidden_floor_hint(),
            seed: self.sim.config.seed,
            custom_seed: self.sim.custom_seed,
            ring_archetype: self.sim.ring_archetype(),
            kpi_protocol: self.sim.kpi_protocol,
            endless_mutator: self.sim.endless_lap_mutator(),
            sandbox_active: self.sandbox_active(),
            work_order_open: self.work_order_open,
            work_order_kind: self.sim.work_order.kind,
            boss_banter: if !self.cine.hides_hud() {
                self.fx
                    .active_boss_banter()
                    .map(|b| (b.boss, b.role, b.phase))
            } else {
                None
            },
            can_continue_endless: self.sim.can_continue_endless(),
            endless_continued: self.sim.endless_continued,
        };
        if self.paused
            || self.sim.phase != Phase::Arena
            || (self.stats_panel && self.frame.is_multiple_of(12))
        {
            self.sync_ring_telemetry();
        }
    }

    /// Pin a custom seed for upcoming runs (`XXXX-XXXX`, CLI `--seed`, or `?seed=` URL).
    pub fn pin_custom_seed(&mut self, seed: u64) {
        self.pinned_seed = Some(seed.max(1));
        self.seed_error = false;
    }

    /// Clear any explicitly pinned custom seed, returning to fresh 40-bit random seeds.
    pub fn clear_pinned_seed(&mut self) {
        self.pinned_seed = None;
        self.seed_error = false;
    }

    /// Clear any custom-seed validation error banner on CharSelect.
    pub fn clear_seed_error(&mut self) {
        self.seed_error = false;
    }

    /// Toggle fullscreen state across desktop (`WindowModeControl`) and Web
    /// (`document.documentElement`).
    pub fn toggle_fullscreen(&mut self) {
        #[cfg(target_arch = "wasm32")]
        {
            self.fullscreen = crate::web::toggle_fullscreen();
            self.pending_fullscreen_toggle = false;
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.fullscreen = !self.fullscreen;
            self.pending_fullscreen_toggle = true;
            #[cfg(feature = "desktop")]
            crate::settings::toggle_fullscreen();
        }
    }

    /// Store a parsed Web `?seed=&mode=&d=` URL challenge without touching saved preferences.
    pub fn set_url_challenge(&mut self, challenge: Option<crate::sim::seed::UrlChallenge>) {
        self.pending_url_challenge = challenge;
    }

    /// Launch a pending URL challenge into `CharSelect` with transient mode, danger, and seed.
    pub fn start_url_challenge(&mut self) {
        let Some(challenge) = self.pending_url_challenge else {
            return;
        };
        self.pinned_seed = Some(challenge.seed.max(1));
        self.seed_error = false;
        self.url_challenge_active = true;
        if let Some(mode) = challenge.mode {
            self.selected_mode = mode;
        }
        if let Some(danger) = challenge.danger {
            self.danger = danger.min(5);
        }
        self.screen = Screen::CharSelect;
        self.cues.push(crate::audio::UI_CONFIRM);
    }

    /// Queue copying the formatted cyber-terminal Run Receipt to the host clipboard.
    pub fn request_copy_receipt(&mut self) {
        let text = self.format_run_receipt();
        self.queue_clipboard_copy(text);
    }

    /// Queue copying the active run's canonical seed code to the host clipboard.
    pub fn request_copy_seed(&mut self) {
        let text = crate::sim::seed::format_seed_code(self.sim.config.seed);
        self.queue_clipboard_copy(text);
    }

    /// Dismiss the desktop/headless manual-copy modal.
    pub fn close_copy_modal(&mut self) {
        self.copy_modal_open = false;
    }

    /// Toggle one KPI Heat Protocol modifier bit on CharSelect.
    pub fn toggle_kpi_protocol(&mut self, bit: u8) {
        let next = self.kpi_protocol.toggle(bit);
        if next != self.kpi_protocol {
            self.kpi_protocol = next;
            self.cues.push(crate::audio::UI_MOVE);
        }
    }

    /// Clear all selected KPI Heat Protocol modifiers.
    pub fn clear_kpi_protocol(&mut self) {
        if self.kpi_protocol != KpiProtocol::NONE {
            self.kpi_protocol = KpiProtocol::NONE;
            self.cues.push(crate::audio::UI_MOVE);
        }
    }

    /// Resolve the active Tower Work Order modal with option `0 | 1 | 2`.
    pub fn resolve_work_order(&mut self, option: u8) {
        if !self.work_order_open {
            return;
        }
        if self.sim.resolve_work_order(option) {
            self.work_order_open = false;
            self.input.clear();
            self.last_ms = clock_now_ns() / 1_000_000;
            self.cues.push(crate::audio::UI_CONFIRM);
            self.sync_hud();
            self.sync_menus();
            self.check_run_end();
            self.autosave_run(true);
            self.revision = self.revision.wrapping_add(1);
        }
    }

    /// Close the Tower Work Order modal without resolving it (leaves beacon intact).
    pub fn close_work_order(&mut self) {
        if self.work_order_open {
            self.work_order_open = false;
            self.input.clear();
            self.last_ms = clock_now_ns() / 1_000_000;
            self.cues.push(crate::audio::UI_MOVE);
            self.sync_hud();
            self.revision = self.revision.wrapping_add(1);
        }
    }

    /// Launch the zero-save-pollution 6-Ring Staging Sandbox with `character`.
    pub fn start_sandbox(&mut self, character: CharacterId) {
        self.begin_sandbox(character);
    }

    /// Convenience alias launching the Staging Sandbox with the currently selected character.
    pub fn enter_sandbox(&mut self) {
        self.begin_sandbox(self.selected_character);
    }

    /// Exit the 6-Ring Staging Sandbox and restore the exact origin screen & meta overlay.
    pub fn exit_sandbox(&mut self) {
        if self.practice == Some(Exercise::Sandbox) {
            self.finish_practice();
        }
    }

    /// Toggle the 6-Ring hot-swap drawer inside the Staging Sandbox.
    pub fn toggle_sandbox_drawer(&mut self) {
        if self.sandbox_active() {
            self.sandbox_drawer_open = !self.sandbox_drawer_open;
            self.cues.push(crate::audio::UI_MOVE);
        }
    }

    /// Select a 6-Ring slot (`0..6`) inside the Staging Sandbox hot-swap drawer.
    pub fn sandbox_select_slot(&mut self, slot: usize) {
        if self.sandbox_active() && slot < 6 {
            self.sandbox_selected_slot = slot;
            self.cues.push(crate::audio::UI_MOVE);
        }
    }

    /// Set the number of immortal Tank target dummies (`1..=3`) in the Staging Sandbox.
    pub fn sandbox_set_dummy_count(&mut self, count: u8) {
        if self.sandbox_active() {
            self.sim.sandbox_set_dummy_count(count);
            self.sync_hud();
            self.sync_menus();
            self.cues.push(crate::audio::UI_MOVE);
            self.revision = self.revision.wrapping_add(1);
        }
    }

    /// Set the player's Tech Debt percentage (`0..=100`) in the Staging Sandbox.
    pub fn sandbox_set_debt(&mut self, pct: u8) {
        if self.sandbox_active() {
            self.sim.sandbox_set_debt(pct);
            self.sync_hud();
            self.sync_menus();
            self.cues.push(crate::audio::UI_MOVE);
            self.revision = self.revision.wrapping_add(1);
        }
    }

    /// Hot-swap a weapon (`id`, `tier`) into 6-Ring `slot` in the Staging Sandbox.
    pub fn sandbox_set_slot_weapon(&mut self, slot: usize, id: WeaponId, tier: u8) {
        if self.sandbox_active() && slot < 6 {
            self.sim.sandbox_set_slot_weapon(slot, id, tier);
            self.sandbox_selected_slot = slot;
            self.sync_hud();
            self.sync_menus();
            self.cues.push(crate::audio::SHOP_BUY);
            self.revision = self.revision.wrapping_add(1);
        }
    }

    /// Hot-swap a middleware (`id`, `tier`) into 6-Ring `slot` in the Staging Sandbox.
    pub fn sandbox_set_slot_middleware(&mut self, slot: usize, id: MiddlewareId, tier: u8) {
        if self.sandbox_active() && slot < 6 {
            self.sim.sandbox_set_slot_middleware(slot, id, tier);
            self.sandbox_selected_slot = slot;
            self.sync_hud();
            self.sync_menus();
            self.cues.push(crate::audio::SHOP_BUY);
            self.revision = self.revision.wrapping_add(1);
        }
    }

    /// Clear 6-Ring `slot` in the Staging Sandbox.
    pub fn sandbox_clear_slot(&mut self, slot: usize) {
        if self.sandbox_active() && slot < 6 {
            self.sim.sandbox_clear_slot(slot);
            self.sandbox_selected_slot = slot;
            self.sync_hud();
            self.sync_menus();
            self.cues.push(crate::audio::SHOP_SELL);
            self.revision = self.revision.wrapping_add(1);
        }
    }

    /// Reset the 30-bucket 5-second rolling DPS meter in the Staging Sandbox.
    pub fn sandbox_reset_dps(&mut self) {
        if self.sandbox_active() {
            self.sim.sandbox_reset_dps();
            self.sync_hud();
            self.cues.push(crate::audio::UI_MOVE);
            self.revision = self.revision.wrapping_add(1);
        }
    }

    fn sync_menus(&mut self) {
        if self.practice.is_none() {
            self.validate_order()
        }
        let mut choices = [ChoiceView::default(); 4];
        for (slot, choice) in self.sim.choices.iter().take(4).enumerate() {
            choices[slot] = ChoiceView {
                kind: choice.kind,
                tier: choice.tier,
                delta: choice.delta,
            };
        }
        self.choices = choices;

        let mut offers = [OfferView::default(); 4];
        for (slot, offer) in self.sim.offers.iter().take(4).enumerate() {
            offers[slot] = OfferView {
                kind: offer.kind,
                price: offer.price,
                locked: offer.locked,
                sold: offer.sold,
            };
        }
        self.offers = offers;

        let mut weapons = [WeaponView::default(); 6];
        for (slot, weapon) in self.sim.weapons.iter().take(6).enumerate() {
            let cooldown_pct = if weapon.cooldown_total > Fixed::ZERO {
                (weapon.cooldown / weapon.cooldown_total * 100)
                    .round()
                    .to_int()
            } else {
                0
            };
            weapons[slot] = WeaponView {
                def: weapon.def,
                tier: weapon.tier,
                cooldown_pct,
            };
        }
        self.weapons = weapons;
        self.weapon_count = self.sim.weapons.len() as u32;

        let mut ring_slots = [RingSlotView::default(); 6];
        let mut seen_weapons = 0u8;
        for (slot, dst) in ring_slots.iter_mut().enumerate() {
            let pulsed = self.sim.ring_pulse[slot] > Fixed::ZERO;
            let locked = self.sim.boss_arena.locked_ring_slot == Some(slot as u8);
            *dst = match self.sim.ring_entry(slot) {
                RingEntry::Empty => RingSlotView {
                    kind: RingSlotKind::Empty,
                    tier: 0,
                    cooldown_pct: 0,
                    linked_next: false,
                    pulsed: false,
                    locked,
                },
                RingEntry::Weapon(wi) => {
                    if wi < 8 {
                        seen_weapons |= 1u8 << wi;
                    }
                    let w = self.sim.weapons[wi];
                    let cd_pct = if w.cooldown_total > Fixed::ZERO {
                        (w.cooldown / w.cooldown_total * 100).round().to_int()
                    } else {
                        0
                    };
                    RingSlotView {
                        kind: RingSlotKind::Weapon(w.def),
                        tier: w.tier,
                        cooldown_pct: cd_pct,
                        linked_next: self.sim.transfer(slot).active(),
                        pulsed,
                        locked,
                    }
                }
                RingEntry::Middleware(m) => RingSlotView {
                    kind: RingSlotKind::Middleware(m.id),
                    tier: m.tier,
                    cooldown_pct: 0,
                    linked_next: self.sim.transfer(slot).active(),
                    pulsed,
                    locked,
                },
            };
        }
        // Defensively surface any weapon sharing a colliding `ring_slot` into an open bay.
        for (wi, w) in self.sim.weapons.iter().enumerate().take(6) {
            if (seen_weapons & (1u8 << wi)) == 0
                && let Some(dst) = ring_slots
                    .iter_mut()
                    .find(|s| s.kind == RingSlotKind::Empty)
            {
                dst.kind = RingSlotKind::Weapon(w.def);
                dst.tier = w.tier;
            }
        }
        self.ring_slots = ring_slots;
        self.route_forks = self.sim.route_fork.choices;
        self.selected_fork = self.sim.route_fork.selected;
        self.stats = self.sim.stats.values;
        self.reroll_cost = self.sim.reroll_cost();
        // A capped loadout can replace an item without changing the length.
        if self.items.as_ref() != self.sim.items.as_slice() {
            self.items = Rc::from(self.sim.items.as_slice());
        }
    }
}

// Helpers that hand a value back. The `#[model]` block above wraps every
// method on the handle and returns unit, so anything with a return value lives
// here.
impl Game {
    /// Push a non-intrusive live toast into the 3-slot fixed ring buffer.
    /// Surface-reaction toasts are throttled per kind (`18s` after first pop)
    /// and duplicate kinds refresh in place instead of stacking over the fight.
    pub fn push_toast(&mut self, kind: ToastKind) {
        if kind == ToastKind::None {
            return;
        }
        let now = self.clock_ms.max(1);
        if let ToastKind::SurfaceReaction(rk) = kind {
            let idx = match rk {
                ElementReactionKind::CoffeeShock => 0,
                ElementReactionKind::IcedAmericano => 1,
                ElementReactionKind::BurningOil => 2,
                ElementReactionKind::SteamMist => 3,
                ElementReactionKind::CryoShatter => 4,
            };
            if self.reaction_toast_ms[idx] != 0
                && now.saturating_sub(self.reaction_toast_ms[idx]) < 18_000
            {
                return;
            }
            self.reaction_toast_ms[idx] = now;
        }
        // Promote an identical toast in place so repeated triggers never clone rows.
        if let Some(pos) = self.toasts.iter().position(|e| e.kind == kind) {
            for i in (1..=pos).rev() {
                self.toasts[i] = self.toasts[i - 1];
            }
            self.toasts[0] = ToastEntry { kind, at_ms: now };
            return;
        }
        self.toasts[2] = self.toasts[1];
        self.toasts[1] = self.toasts[0];
        self.toasts[0] = ToastEntry { kind, at_ms: now };
    }

    /// The seed this run starts from. Explicit custom pins take priority,
    /// followed by test/legacy `set_run_seed` pins, otherwise a fresh 40-bit
    /// canonical seed representable as `XXXX-XXXX`.
    fn next_seed(&mut self) -> u64 {
        if let Some(seed) = self.pinned_seed {
            return seed.max(1);
        }
        if self.seed_pinned {
            return self.run_seed.max(1);
        }
        let mixed = clock_now_ns() ^ self.seed_rng_state.rotate_left(23);
        self.seed_rng_state = mixed
            .wrapping_mul(0x9E37_79B9_7F4A_7C15)
            .wrapping_add(0xD1B5_4A32_D192_ED03);
        let seed = crate::sim::seed::canonical_seed_40(self.seed_rng_state);
        self.run_seed = seed;
        seed
    }

    /// Sync decoupled per-slot damage totals, percentage shares, and encounter DPS
    /// from the simulation's Q8 fixed-point `SlotDamageLedger`.
    pub(crate) fn sync_ring_telemetry(&mut self) {
        let ledger = &self.sim.damage_ledger;
        let total_q8 = ledger.total_q8();
        let enc_time_q8 = ledger.encounter_time.to_bits().max(0) as u64;
        let mut out = [SlotTelemetry::default(); 6];
        for (slot, dst) in out.iter_mut().enumerate() {
            let slot_q8 = ledger.slot_total[slot];
            let share_pct = slot_q8
                .saturating_mul(100)
                .saturating_add(total_q8 / 2)
                .checked_div(total_q8)
                .map_or(0, |p| p.min(100) as u8);
            let encounter_dps = if enc_time_q8 >= 64 {
                // slot_encounter is Q8 damage, enc_time_q8 is Q8 seconds, so
                // (slot_encounter / enc_time_q8) is whole damage/sec directly!
                (ledger.slot_encounter[slot] / enc_time_q8).min(u32::MAX as u64) as u32
            } else {
                0
            };
            *dst = SlotTelemetry {
                total: slot_q8 >> 8,
                share_pct,
                encounter_dps,
            };
        }
        self.ring_telemetry = out;
        self.other_damage = ledger.other_total >> 8;
    }

    /// Parse and apply a user-entered seed string (empty string unpins).
    pub fn apply_seed_input(&mut self, raw: &str) -> bool {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            self.pinned_seed = None;
            self.seed_error = false;
            return true;
        }
        if let Some(seed) = crate::sim::seed::parse_seed_code(trimmed) {
            self.pinned_seed = Some(seed);
            self.seed_error = false;
            self.cues.push(crate::audio::UI_CONFIRM);
            true
        } else {
            self.seed_error = true;
            false
        }
    }

    /// Whether the last submitted custom seed string failed validation.
    pub fn seed_error(&self) -> bool {
        self.seed_error
    }

    /// Whether the host window/document is currently fullscreen.
    pub fn is_fullscreen(&self) -> bool {
        self.fullscreen
    }

    /// Store `text` for clipboard copy, attempting a synchronous gesture write
    /// on Web before falling back to the async `mirui` clipboard pipeline.
    fn queue_clipboard_copy(&mut self, text: String) {
        self.pending_copy_text = text;
        self.copy_serial = self.copy_serial.wrapping_add(1);
        #[cfg(target_arch = "wasm32")]
        {
            if crate::web::try_copy_text_sync(&self.pending_copy_text) {
                self.pending_copy_request = false;
                self.copy_feedback_until_ms = self.clock_ms.saturating_add(2_200);
                self.cues.push(crate::audio::UI_CONFIRM);
                return;
            }
        }
        self.pending_copy_request = true;
    }

    /// Export persistent save into a portable transfer code and trigger clipboard
    /// copy (with synchronous Web gesture attempt / fallback copy sheet).
    pub fn export_save_code(&mut self) -> String {
        let code = self.save.read(|s| s.export_code());
        if !code.is_empty() {
            self.queue_clipboard_copy(code.clone());
        }
        code
    }

    /// Validate and apply a portable save transfer code into persistent storage,
    /// refreshing `MetaState`, language, runtime settings, and HUD state.
    pub fn import_save_code(&mut self, raw: &str) -> Result<(), crate::save::SaveImportError> {
        let decoded = crate::save::Save::decode_export_code(raw)?;
        let lang = Lang::ALL
            .get(usize::from(decoded.lang))
            .copied()
            .unwrap_or_default();
        let music = decoded.music;
        let sfx = decoded.sfx;
        let shake = decoded.shake;
        let transform_cine = decoded.transform_cine;
        let fps_cap = decoded.fps_cap;
        let render_res = decoded.render_res;
        let friendly_vfx_alpha = decoded.friendly_vfx_alpha;
        let enemy_bullet_contrast = decoded.enemy_bullet_contrast;
        let haptics = decoded.haptics;
        let touch_left_handed = decoded.touch_left_handed;
        let touch_scale = decoded.touch_scale;
        let touch_opacity = decoded.touch_opacity;
        let touch_fixed_stick = decoded.touch_fixed_stick;
        let keybinds = decoded.keybinds;

        let meta = if !decoded.meta_bytes.is_empty() {
            MetaState::decode(&decoded.meta_bytes).unwrap_or_default()
        } else {
            let char_best = decoded.best_waves();
            let best_wave = char_best.iter().copied().max().unwrap_or(0) as u32;
            MetaState {
                runs: decoded.runs,
                wins: decoded.victories,
                best_wave,
                char_best,
                ..MetaState::default()
            }
        };

        self.save.update(|s| {
            s.apply_from(decoded);
            if s.meta_bytes.is_empty() {
                s.meta_bytes = meta.encode();
            }
        });
        self.sim.set_meta(meta);
        self.lang = lang;
        self.locale.set(lang.locale());
        self.lang_thumb = if lang == Lang::En {
            Fixed::ONE
        } else {
            Fixed::ZERO
        };
        crate::settings::apply_values(music, sfx, shake, fps_cap, render_res);
        crate::settings::set_transform_cine(transform_cine);
        crate::settings::apply_extended(
            friendly_vfx_alpha,
            enemy_bullet_contrast,
            haptics,
            touch_left_handed,
            touch_scale,
            touch_opacity,
            touch_fixed_stick,
            keybinds,
        );
        if !shake {
            self.fx.shake = 0.0;
        }
        let _ = self.checkpoints.flush_profile(&self.save);
        self.sync_hud();
        self.sync_menus();
        self.revision = self.revision.wrapping_add(1);
        self.cues.push(crate::audio::UI_CONFIRM);
        Ok(())
    }

    /// Handle completion of a `mirui 0.64` clipboard copy operation.
    pub(crate) fn on_clipboard_finished(
        &mut self,
        result: Result<
            mirui::ui::clipboard::ClipboardOutcome,
            mirui::ui::clipboard::ClipboardError,
        >,
    ) {
        match result {
            Ok(mirui::ui::clipboard::ClipboardOutcome::Copied) => {
                self.copy_feedback_until_ms = self.clock_ms.saturating_add(2_200);
                self.cues.push(crate::audio::UI_CONFIRM);
            }
            _ => {
                #[cfg(target_arch = "wasm32")]
                {
                    crate::web::open_copy_sheet(&self.pending_copy_text, self.lang == Lang::Zh);
                }
                #[cfg(not(target_arch = "wasm32"))]
                {
                    self.copy_modal_open = true;
                }
            }
        }
    }

    /// True while the recent clipboard copy confirmation pill should show "Copied!".
    pub fn copy_feedback_active(&self) -> bool {
        self.copy_feedback_until_ms > 0 && self.clock_ms < self.copy_feedback_until_ms
    }

    /// Build a font-coverage-safe cyber-terminal Run Receipt suitable for clipboard sharing.
    pub fn format_run_receipt(&self) -> String {
        let zh = self.lang == Lang::Zh;
        let summary = self.summary.unwrap_or_else(|| self.sim.summary());
        let seed_code = crate::sim::seed::format_seed_code(summary.seed);
        let danger = summary.danger;
        let secs = summary.time.to_int().max(0);
        let mins = secs / 60;
        let rem_secs = secs % 60;

        let mode_str = if self.sim.daily_run {
            let day = self
                .sim
                .daily_started_on
                .unwrap_or_else(crate::sim::daily_day_code);
            let yyyy = day / 10_000;
            let mm = (day / 100) % 100;
            let dd = day % 100;
            let floor = crate::ui::records::tower_floor_badge(self.sim.tower.floor);
            if zh {
                format!("每日爬塔 {yyyy:04}-{mm:02}-{dd:02} {floor} (D{danger})")
            } else {
                format!("Daily Tower {yyyy:04}-{mm:02}-{dd:02} {floor} (D{danger})")
            }
        } else {
            match self.sim.mode {
                RunMode::Tower => {
                    let floor = crate::ui::records::tower_floor_badge(self.sim.tower.floor);
                    if zh {
                        format!("爬塔 {floor} (D{danger})")
                    } else {
                        format!("Tower {floor} (D{danger})")
                    }
                }
                RunMode::Classic => {
                    if zh {
                        format!("经典 第 {} 波 (D{danger})", summary.wave)
                    } else {
                        format!("Classic Wave {} (D{danger})", summary.wave)
                    }
                }
                RunMode::BossRush => {
                    let stage = summary.wave.min(6);
                    if zh {
                        format!("述职答辩 {stage}/6 (D{danger})")
                    } else {
                        format!("Boss Rush {stage}/6 (D{danger})")
                    }
                }
            }
        };

        let ending_str = match self.sim.phase {
            Phase::Victory | Phase::Defeat => {
                let p = match summary.ending {
                    crate::sim::EndingId::DropDbEscape => crate::i18n::ENDING_DROPDB_NAME,
                    crate::sim::EndingId::HostileTakeover => crate::i18n::ENDING_TAKEOVER_NAME,
                    crate::sim::EndingId::ZenSlacker => crate::i18n::ENDING_SLACKER_NAME,
                    crate::sim::EndingId::OvertimeLegend => crate::i18n::ENDING_CLOCKOUT_NAME,
                    crate::sim::EndingId::FinalBossFall => crate::i18n::ENDING_FALL_NAME,
                    crate::sim::EndingId::PromotedToCustomer => crate::i18n::ENDING_CUSTOMER_NAME,
                    crate::sim::EndingId::InfiniteLap => crate::i18n::ENDING_LAP_NAME,
                    crate::sim::EndingId::AssetForfeiture => crate::i18n::ENDING_DEBT_NAME,
                };
                if zh { p.zh } else { p.en }
            }
            _ => {
                if zh {
                    "已放弃"
                } else {
                    "Abandoned"
                }
            }
        };

        let header = if self.sim.daily_run {
            let day = self
                .sim
                .daily_started_on
                .unwrap_or_else(crate::sim::daily_day_code);
            let yyyy = day / 10_000;
            let mm = (day / 100) % 100;
            let dd = day % 100;
            format!("[P0NIC DAILY {yyyy:04}-{mm:02}-{dd:02}] {ending_str} | {mode_str}")
        } else if zh {
            format!(
                concat!(
                    "[P0NIC v",
                    env!("CARGO_PKG_VERSION_MAJOR"),
                    ".",
                    env!("CARGO_PKG_VERSION_MINOR"),
                    " // 战报] {} | {}"
                ),
                ending_str, mode_str
            )
        } else {
            format!(
                concat!(
                    "[P0NIC v",
                    env!("CARGO_PKG_VERSION_MAJOR"),
                    ".",
                    env!("CARGO_PKG_VERSION_MINOR"),
                    " // RECEIPT] {} | {}"
                ),
                ending_str, mode_str
            )
        };

        let hero_def = summary.character.def();
        let hero_name = if zh { hero_def.name.1 } else { hero_def.name.0 };
        let tainted_tag = if self.sim.tainted {
            if zh { " [里]" } else { " [T]" }
        } else {
            ""
        };
        let line_hero = if zh {
            format!(
                "角色: {hero_name}{tainted_tag} | 击杀 {} | 耗时 {:02}:{:02} | 得分 {}",
                summary.kills, mins, rem_secs, summary.score
            )
        } else {
            format!(
                "Hero: {hero_name}{tainted_tag} | Kills {} | Time {:02}:{:02} | Score {}",
                summary.kills, mins, rem_secs, summary.score
            )
        };

        // Top 3 weapon slots sorted by run damage share.
        let mut ranked: Vec<(usize, WeaponId, u8, u8)> = Vec::new();
        for slot in 0..6 {
            if let RingSlotKind::Weapon(wid) = self.ring_slots[slot].kind {
                ranked.push((
                    slot,
                    wid,
                    self.ring_slots[slot].tier.max(1),
                    self.ring_telemetry[slot].share_pct,
                ));
            }
        }
        ranked.sort_by(|a, b| {
            self.ring_telemetry[b.0]
                .total
                .cmp(&self.ring_telemetry[a.0].total)
                .then_with(|| a.0.cmp(&b.0))
        });
        let mut ring_parts = Vec::new();
        for (slot, wid, tier, pct) in ranked.into_iter().take(3) {
            let wname = if zh {
                wid.def().name.1
            } else {
                wid.def().name.0
            };
            ring_parts.push(format!("#{} {wname} T{tier} ({pct}%)", slot + 1));
        }
        if self.sim.ring_closed_loop {
            ring_parts.push(if zh {
                "闭环超频".to_string()
            } else {
                "Closed Loop".to_string()
            });
        }
        let ring_joined = if ring_parts.is_empty() {
            "--".to_string()
        } else {
            ring_parts.join(" | ")
        };
        let line_ring = if zh {
            format!("核心 6 环: {ring_joined}")
        } else {
            format!("Core 6-Ring: {ring_joined}")
        };

        // Transformations + peak tech debt.
        let mut xform_names = Vec::new();
        for tag in TransformTag::ALL {
            if (self.sim.transformations & tag.bit()) != 0 {
                let n = tag.def().name;
                xform_names.push(if zh { n.1 } else { n.0 });
            }
        }
        let peak_debt = self.sim.peak_debt();
        let line_meta = if xform_names.is_empty() {
            if zh {
                format!("技术债峰值 {peak_debt}%")
            } else {
                format!("Peak Tech Debt {peak_debt}%")
            }
        } else if zh {
            format!(
                "三件套变身: {} | 技术债峰值 {peak_debt}%",
                xform_names.join(" + ")
            )
        } else {
            format!(
                "Transformations: {} | Peak Debt {peak_debt}%",
                xform_names.join(" + ")
            )
        };

        let line_seed = if self.sim.daily_run {
            if zh {
                "每日挑战: https://benign.host/P0NIC/".to_string()
            } else {
                "Play Daily: https://benign.host/P0NIC/".to_string()
            }
        } else {
            let slug = crate::sim::seed::mode_query_slug(self.sim.mode);
            let url = format!("https://benign.host/P0NIC/?seed={seed_code}&mode={slug}&d={danger}");
            if zh {
                format!("同种挑战: {seed_code} -> {url}")
            } else {
                format!("Replay Seed: {seed_code} -> {url}")
            }
        };

        format!("{header}\n{line_hero}\n{line_ring}\n{line_meta}\n{line_seed}")
    }

    /// Take the `index`-th choice on the current screen. `true` when a
    /// selection screen's choice moved.
    fn choose_index(&mut self, index: usize) -> bool {
        match self.screen {
            Screen::CharSelect => {
                let Some(&character) = CharacterId::ALL.get(index) else {
                    return false;
                };
                if character == self.selected_character || !self.character_unlocked(character) {
                    return false;
                }
                self.select_character(character);
                true
            }
            Screen::WeaponSelect => {
                let Some(&weapon) = self.selected_character.def().start_weapons.get(index) else {
                    return false;
                };
                if weapon == self.selected_weapon {
                    return false;
                }
                self.select_weapon(weapon);
                true
            }
            Screen::Arena => {
                if self.paused {
                    return false;
                }
                if self.sandbox_active() && self.sandbox_drawer_open && index < 6 {
                    self.sandbox_selected_slot = index;
                    return true;
                }
                match self.sim.phase {
                    Phase::LevelUp => self.choose_upgrade(index),
                    Phase::Shop if self.route_picker.is_some() => self.start_route(index),
                    Phase::Shop => self.purchase_offer(index, false),
                    _ => {}
                }
                false
            }
            _ => false,
        }
    }

    /// Per-instance Codex / Achievements / Records modal signal.
    pub fn meta_ui(&self) -> Signal<crate::ui::codex::MetaUi> {
        self.ui.meta.clone()
    }

    /// Per-instance Settings overlay signal.
    pub fn settings_ui(&self) -> Signal<crate::ui::settings::SettingsUi> {
        self.ui.settings.clone()
    }

    /// Open the Settings overlay, resetting tab, focus, and selecting the
    /// default Tab 2 sub-mode matching the active host/input mode.
    pub fn open_settings(&mut self) {
        let prefer_touch = self.input_mode == InputMode::Touch || crate::is_mobile_host();
        self.focus_index = 0;
        self.ui.settings.update(|s| s.open_for(prefer_touch));
    }

    /// Close the Settings overlay and reset transient tab/page state.
    pub fn close_settings(&mut self) {
        self.ui.settings.update(|s| s.close());
    }

    /// True while the player owns at least one Middleware plugin and has not yet
    /// completed or dismissed the zero-popup 6-Ring light guide.
    pub fn ring_guide_active(&self) -> bool {
        !self.save.read(|s| s.ring_guide_seen) && self.sim.middlewares.iter().any(Option::is_some)
    }

    /// Persist completion of the first-middleware 6-Ring light guide.
    pub fn mark_ring_guide_seen(&self) {
        if self.ring_guide_active() {
            self.save.update(|s| s.set_ring_guide_seen(true));
        }
    }

    /// Current active Shop tab (`0` = Market, `1` = Loadout).
    pub fn shop_tab(&self) -> u8 {
        self.ui.shop_tab.get()
    }

    /// Set active Shop tab (`0` = Market, `1` = Loadout).
    pub fn set_shop_tab(&self, tab: u8) {
        let clamped = tab.min(1);
        let prev = self.ui.shop_tab.get_untracked();
        if prev != clamped {
            if prev == 1 && clamped == 0 {
                self.mark_ring_guide_seen();
            }
            self.ui.shop_tab.set(clamped);
        }
    }

    /// Toggle between Shop tab `0` (Market) and `1` (Loadout).
    pub fn toggle_shop_tab(&self) {
        self.set_shop_tab(if self.ui.shop_tab.get_untracked() == 0 {
            1
        } else {
            0
        });
    }

    /// Signal exposing the currently hovered Shop target focus ID.
    pub fn shop_hover(&self) -> Signal<Option<u8>> {
        self.ui.shop_hover.clone()
    }

    /// Set the hovered Shop target directly (returns `true` if the value changed).
    pub fn set_shop_hover(&self, target: Option<u8>) -> bool {
        if self.ui.shop_hover.get_untracked() != target {
            self.ui.shop_hover.set(target);
            true
        } else {
            false
        }
    }

    /// Clear any active Shop hover latch (called on keyboard/gamepad navigation or leaving Shop).
    pub fn clear_shop_hover(&self) {
        self.ui.shop_hover_tracker.borrow_mut().pending_leave = None;
        let _ = self.set_shop_hover(None);
    }

    /// Per-instance compact Pause tab signal (`0` = Menu, `1` = 6-Ring Circuit).
    pub fn pause_compact_tab(&self) -> Signal<u8> {
        self.ui.pause_compact_tab.clone()
    }

    /// Flip compact Pause tab between `0` (Menu) and `1` (6-Ring) for Gamepad LB/RB.
    pub fn toggle_pause_compact_tab(&self) {
        let next = if self.ui.pause_compact_tab.get_untracked() == 0 {
            1
        } else {
            0
        };
        self.ui.pause_compact_tab.set(next);
    }

    /// Clear Title mouse-hover state when keyboard or gamepad takes over navigation.
    pub fn clear_title_hover(&self) {
        if self.ui.title_mode_hover.get_untracked().is_some() {
            self.ui.title_mode_hover.set(None);
        }
        self.ui.title_hover_driven_quit.set(false);
    }

    /// True while inside the 6-Ring Staging Sandbox.
    pub fn sandbox_active(&self) -> bool {
        self.practice == Some(Exercise::Sandbox) || self.sim.sandbox.active
    }

    /// Live 5-second rolling DPS and slot breakdown snapshot for the Staging Sandbox.
    pub fn sandbox_dps(&self) -> SandboxDpsSnapshot {
        self.sim.sandbox_dps()
    }

    /// Continue a victorious Tower run into Endless Overtime (`Victory Lap++`).
    pub fn continue_endless_lap(&mut self) -> bool {
        if !self.sim.continue_endless_lap() {
            return false;
        }
        self.summary = None;
        self.receipt_png_status = ReceiptPngStatus::Idle;
        self.receipt_png_path.clear();
        self.aftermath = Aftermath::default();
        self.clear_cine();
        self.fx.clear_boss_banter();
        self.before_defeat = None;
        self.review_open = false;
        self.work_order_open = false;
        self.paused = false;
        self.stats_panel = false;
        self.full_map_open = false;
        self.close_settings();
        self.meta_ui().update(|s| s.open = false);
        self.screen = Screen::Arena;
        self.last_screen = Some(Screen::Arena);
        self.last_phase = Some(self.sim.phase);
        self.phase_ms = self.clock_ms;
        self.entry_title_ms = Some(self.clock_ms);
        self.input.clear();
        self.last_ms = clock_now_ns() / 1_000_000;
        self.checkpoints.begin();
        self.cues.push(crate::audio::LEVEL_UP);
        self.sync_hud();
        self.sync_menus();
        self.autosave_run(true);
        self.revision = self.revision.wrapping_add(1);
        true
    }

    /// Build the complete input structure for rendering a 480x760 Thermal Exit Receipt PNG.
    pub fn build_receipt_png_input(&self) -> Option<ReceiptPngInput> {
        let summary = self.summary?;
        let ledger = &self.sim.damage_ledger;
        let total_q8 = ledger.total_q8();
        let mut slots = [ReceiptRingSlot::default(); 6];
        for (slot, dst) in slots.iter_mut().enumerate() {
            let slot_q8 = ledger.slot_total[slot];
            let damage = slot_q8 >> 8;
            let share_pct = slot_q8
                .saturating_mul(100)
                .saturating_add(total_q8 / 2)
                .checked_div(total_q8)
                .map_or(0, |p| p.min(100) as u8);
            *dst = match self.sim.ring_entry(slot) {
                RingEntry::Empty => ReceiptRingSlot {
                    kind: 0,
                    tier: 0,
                    weapon: None,
                    middleware: None,
                    damage,
                    share_pct,
                },
                RingEntry::Weapon(wi) => {
                    let w = self.sim.weapons[wi];
                    ReceiptRingSlot {
                        kind: 1,
                        tier: w.tier.max(1),
                        weapon: Some(w.def),
                        middleware: None,
                        damage,
                        share_pct,
                    }
                }
                RingEntry::Middleware(m) => ReceiptRingSlot {
                    kind: 2,
                    tier: m.tier.max(1),
                    weapon: None,
                    middleware: Some(m.id),
                    damage,
                    share_pct,
                },
            };
        }
        let summary_dmg = summary.damage_dealt.to_int().max(0) as u64;
        let ledger_dmg = total_q8 >> 8;
        Some(ReceiptPngInput {
            lang: self.lang,
            version: concat!(
                env!("CARGO_PKG_VERSION_MAJOR"),
                ".",
                env!("CARGO_PKG_VERSION_MINOR")
            ),
            character: summary.character,
            tainted: self.sim.tainted,
            mode: self.sim.mode,
            victory: summary.victory,
            clocked_out: summary.clocked_out,
            ending: summary.ending,
            floor: self.sim.tower.floor,
            wave: summary.wave,
            lap: self.sim.tower.lap,
            kills: summary.kills,
            materials: summary.materials,
            peak_debt: self.sim.peak_debt(),
            damage_dealt: summary_dmg.max(ledger_dmg),
            duration_secs: summary.time.to_int().max(0) as u32,
            score: summary.score,
            seed_code: crate::sim::seed::format_seed_code(summary.seed),
            seed_bits: summary.seed,
            archetype: self.sim.ring_archetype(),
            protocol: self.sim.kpi_protocol,
            closed_loop: self.sim.ring_closed_loop,
            slots,
        })
    }

    /// Render and export (share/download on Web, write to `<app_data_dir>/receipts/` on Desktop)
    /// the current run's 480x760 Thermal Exit Receipt PNG.
    pub fn export_receipt_png(&mut self) -> ReceiptPngStatus {
        let Some(input) = self.build_receipt_png_input() else {
            self.receipt_png_status = ReceiptPngStatus::Failed;
            return ReceiptPngStatus::Failed;
        };
        let png = crate::receipt_png::render_receipt_png(&input);
        if png.is_empty() {
            self.receipt_png_status = ReceiptPngStatus::Failed;
            return ReceiptPngStatus::Failed;
        }
        let filename = format!("p0nic-{}.png", input.seed_code);
        #[cfg(target_arch = "wasm32")]
        {
            match crate::web::share_or_download_png(&filename, &png) {
                Ok(crate::receipt_png::ReceiptShareOutcome::Shared) => {
                    self.receipt_png_status = ReceiptPngStatus::Shared;
                    self.cues.push(crate::audio::UI_CONFIRM);
                }
                Ok(crate::receipt_png::ReceiptShareOutcome::Downloaded) => {
                    self.receipt_png_status = ReceiptPngStatus::Saved;
                    self.cues.push(crate::audio::UI_CONFIRM);
                }
                Err(()) => {
                    self.receipt_png_status = ReceiptPngStatus::Failed;
                }
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let dest = mirui::core::storage::FileStorage::app_data_dir("p0nic")
                .map(|d| d.join("receipts").join(&filename));
            let ok = dest.as_ref().is_some_and(|path| {
                path.parent()
                    .is_none_or(|p| std::fs::create_dir_all(p).is_ok())
                    && std::fs::write(path, &png).is_ok()
            });
            if ok && let Some(path) = dest {
                self.receipt_png_path = path.to_string_lossy().into_owned();
                self.receipt_png_status = ReceiptPngStatus::Saved;
                self.cues.push(crate::audio::UI_CONFIRM);
            } else {
                self.receipt_png_status = ReceiptPngStatus::Failed;
            }
        }
        self.receipt_png_status
    }
}

impl GameHandle {
    /// Per-instance Codex / Achievements / Records modal signal.
    pub fn meta_ui(&self) -> Signal<crate::ui::codex::MetaUi> {
        self.read(Game::meta_ui)
    }

    /// Per-instance Settings overlay signal.
    pub fn settings_ui(&self) -> Signal<crate::ui::settings::SettingsUi> {
        self.read(Game::settings_ui)
    }

    /// Open the Settings overlay cleanly from any UI tap or shortcut.
    pub fn open_settings(&self) {
        self.update(Game::open_settings);
    }

    /// Close the Settings overlay cleanly from any UI tap or shortcut.
    pub fn close_settings(&self) {
        self.update(Game::close_settings);
    }

    /// True while the player owns at least one Middleware and has not yet seen the 6-Ring guide.
    pub fn ring_guide_active(&self) -> bool {
        let _ = self.revision();
        let save = self.read(|g| g.save.clone());
        !save.ring_guide_seen() && self.read(|g| g.sim.middlewares.iter().any(Option::is_some))
    }

    /// Current active Shop tab (`0` = Market, `1` = Loadout).
    pub fn shop_tab(&self) -> u8 {
        self.read(|g| g.ui.shop_tab.clone()).get()
    }

    /// Set active Shop tab (`0` = Market, `1` = Loadout).
    pub fn set_shop_tab(&self, tab: u8) {
        self.read(|g| g.set_shop_tab(tab));
    }

    /// Toggle between Shop tab `0` (Market) and `1` (Loadout).
    pub fn toggle_shop_tab(&self) {
        self.read(Game::toggle_shop_tab);
    }

    /// Signal exposing the currently hovered Shop target focus ID.
    pub fn shop_hover(&self) -> Signal<Option<u8>> {
        self.read(Game::shop_hover)
    }

    /// Set the hovered Shop target directly (returns `true` if the value changed).
    pub fn set_shop_hover(&self, target: Option<u8>) -> bool {
        let signal = self.read(|g| g.ui.shop_hover.clone());
        if signal.get_untracked() != target {
            signal.set(target);
            true
        } else {
            false
        }
    }

    /// Clear any active Shop hover latch (called on keyboard/gamepad navigation or leaving Shop).
    pub fn clear_shop_hover(&self) {
        self.read(|g| g.ui.shop_hover_tracker.borrow_mut().pending_leave = None);
        let _ = self.set_shop_hover(None);
    }

    /// Per-instance compact Pause tab signal (`0` = Menu, `1` = 6-Ring Circuit).
    pub fn pause_compact_tab(&self) -> Signal<u8> {
        self.read(Game::pause_compact_tab)
    }

    /// Flip compact Pause tab between `0` (Menu) and `1` (6-Ring) for Gamepad LB/RB.
    pub fn toggle_pause_compact_tab(&self) {
        let signal = self.read(|g| g.ui.pause_compact_tab.clone());
        signal.set(if signal.get_untracked() == 0 { 1 } else { 0 });
    }

    /// Clear Title mouse-hover state when keyboard or gamepad takes over navigation.
    pub fn clear_title_hover(&self) {
        let signal = self.read(|g| {
            g.ui.title_hover_driven_quit.set(false);
            g.ui.title_mode_hover.clone()
        });
        if signal.get_untracked().is_some() {
            signal.set(None);
        }
    }

    /// Whether the host window/document is currently fullscreen (reactive).
    pub fn is_fullscreen(&self) -> bool {
        self.fullscreen()
    }

    /// Export persistent save into a portable transfer code.
    pub fn export_save_code(&self) -> String {
        let mut out = String::new();
        self.update(|g| out = g.export_save_code());
        out
    }

    /// Validate and apply a portable save transfer code.
    pub fn import_save_code(&self, raw: &str) -> Result<(), crate::save::SaveImportError> {
        let mut out = Err(crate::save::SaveImportError::DecodeFailed);
        self.update(|g| out = g.import_save_code(raw));
        out
    }

    /// True while inside the 6-Ring Staging Sandbox (reactive).
    pub fn sandbox_active(&self) -> bool {
        let _ = self.revision();
        self.read(Game::sandbox_active)
    }

    /// Live 5-second rolling DPS snapshot for the Staging Sandbox (reactive).
    pub fn sandbox_dps(&self) -> SandboxDpsSnapshot {
        let _ = self.revision();
        self.read(Game::sandbox_dps)
    }

    /// Continue a victorious Tower run into Endless Overtime (`Victory Lap++`).
    pub fn continue_endless_lap(&self) -> bool {
        let mut out = false;
        self.update(|g| out = g.continue_endless_lap());
        out
    }

    /// Build the input structure for rendering a 480x760 Thermal Exit Receipt PNG.
    pub fn build_receipt_png_input(&self) -> Option<ReceiptPngInput> {
        self.read(Game::build_receipt_png_input)
    }

    /// Render and export the current run's 480x760 Thermal Exit Receipt PNG.
    pub fn export_receipt_png(&self) -> ReceiptPngStatus {
        let mut out = ReceiptPngStatus::Failed;
        self.update(|g| out = g.export_receipt_png());
        out
    }
}

#[cfg(test)]
mod v17_bridge_tests {
    use super::*;
    use crate::audio;
    use crate::sim::PropKind;

    #[test]
    fn weakpoint_crate_and_roulette_outcome_4_wire_hitstop_sfx_and_toast() {
        let mut app = App::headless(1280, 720);
        let save = crate::save::install(&mut app, None);
        let mut g = Game::new(Signal::new(Locale::ZhCn), save);
        g.set_mode(RunMode::Classic);
        g.start_run();
        g.cine = Cine::None;
        g.fx.hitstop_ms = 0;
        g.cues.take();

        // Drain initial WaveStarted event cleanly first.
        let t0 = g.clock_ms.saturating_add(16);
        g.tick(t0);
        g.fx.hitstop_ms = 0;
        g.cues.take();

        // 1. CrateOpened alone must play audio::CRATE (and NOT audio::SHOP_BUY).
        g.sim.emit(SimEvent::CrateOpened {
            item: ItemId::LifeStone,
            tier: 1,
        });
        let t1 = g.clock_ms.saturating_add(16);
        g.tick(t1);
        let crate_cues = g.cues.take();
        assert!(
            crate_cues.contains(&Some(audio::CRATE)),
            "CrateOpened must play audio::CRATE, got {crate_cues:?}"
        );
        assert!(
            !crate_cues.contains(&Some(audio::SHOP_BUY)),
            "CrateOpened must no longer play audio::SHOP_BUY, got {crate_cues:?}"
        );

        // 2. WeakpointHit + PerformanceRoulette outcome = 4 + Combo timer HUD.
        g.fx.hitstop_ms = 0;
        g.sim.emit(SimEvent::WeakpointHit {
            x: g.sim.player.x,
            y: g.sim.player.y,
        });
        g.sim.emit(SimEvent::FacilityUsed {
            kind: PropKind::PerformanceRoulette,
            outcome: 4,
            x: g.sim.player.x,
            y: g.sim.player.y,
        });
        g.fx.combo_count = 10;
        g.fx.combo_ms = 1_300;

        let t2 = g.clock_ms.saturating_add(16);
        g.tick(t2);

        assert!(
            g.fx.hitstop_ms >= 28,
            "WeakpointHit must trigger >=28ms micro-hitstop, got {}",
            g.fx.hitstop_ms
        );
        assert!(
            g.toasts
                .iter()
                .any(|t| t.kind == ToastKind::RoulettePenalty),
            "PerformanceRoulette outcome=4 must push ToastKind::RoulettePenalty: {:?}",
            g.toasts
        );
        assert!(
            g.hud.combo_timer_pct >= 45 && g.hud.combo_timer_pct <= 55,
            "combo_timer_pct should map combo_ms/2600 (~50%), got {}",
            g.hud.combo_timer_pct
        );

        // When combo_count < 5, combo_timer_pct must be 0.
        g.fx.combo_count = 4;
        g.fx.combo_ms = 2_600;
        g.sync_hud();
        assert_eq!(g.hud.combo_timer_pct, 0);
    }
}

#[cfg(test)]
mod v18_bridge_tests {
    use super::*;
    use crate::sim::EndingId;
    use mirui::core::time::mock;

    fn with_game(f: impl FnOnce(&mut Game)) {
        let mut app = App::headless(1280, 720);
        let save = crate::save::install(&mut app, None);
        let mut game = Game::new(Signal::new(Locale::ZhCn), save);
        f(&mut game);
    }

    #[test]
    fn boss_banter_phase_conversion_and_cine_frozen_timer() {
        let _clock = mock::install();
        mock::set_ms(0);
        with_game(|g| {
            g.set_mode(RunMode::Classic);
            g.start_run();
            g.clear_cine();
            g.tick(16);

            // 1. BossSpawned starts Cine::BossIntro and phase-1 banter frozen at 2400ms.
            g.sim.emit(SimEvent::BossSpawned {
                kind: EnemyId::Butcher,
            });
            let mut now = g.clock_ms + 16;
            g.tick(now);
            assert!(matches!(
                g.cine,
                Cine::BossIntro {
                    boss: EnemyId::Butcher,
                    ..
                }
            ));
            let banter =
                g.fx.active_boss_banter()
                    .expect("BossSpawned must trigger banter");
            assert_eq!(banter.boss, EnemyId::Butcher);
            assert_eq!(banter.role, BossRole::Standard);
            assert_eq!(banter.phase, 1);
            assert_eq!(
                banter.remaining_ms,
                crate::view::arena::banter::BOSS_BANTER_MS
            );
            assert_eq!(
                g.hud.boss_banter, None,
                "HUD must hide banter while Cine::BossIntro hides HUD"
            );

            // Ticking while Cine::BossIntro plays must NEVER drain remaining_ms.
            for _ in 0..40 {
                now += 30;
                g.tick(now);
            }
            assert!(matches!(g.cine, Cine::BossIntro { .. }));
            assert_eq!(
                g.fx.active_boss_banter().unwrap().remaining_ms,
                crate::view::arena::banter::BOSS_BANTER_MS,
                "Cine::BossIntro must freeze banter countdown at 2400ms"
            );
            assert_eq!(g.hud.boss_banter, None);

            // Advance until Cine::BossIntro completes.
            for _ in 0..200 {
                now += 30;
                g.tick(now);
                if g.cine == Cine::None {
                    break;
                }
            }
            assert_eq!(g.cine, Cine::None);
            assert_eq!(
                g.fx.active_boss_banter().unwrap().remaining_ms,
                crate::view::arena::banter::BOSS_BANTER_MS
            );
            assert_eq!(
                g.hud.boss_banter,
                Some((EnemyId::Butcher, BossRole::Standard, 1))
            );

            // Once Cine::None is active, ticks count down remaining_ms.
            now += 20;
            g.tick(now);
            assert_eq!(
                g.fx.active_boss_banter().unwrap().remaining_ms,
                crate::view::arena::banter::BOSS_BANTER_MS - 20
            );

            // 2. BossPhase uses 0-based phase: 1 -> 1-based 2, 2 -> 1-based 3.
            g.sim.emit(SimEvent::BossPhase {
                kind: EnemyId::Butcher,
                phase: 1,
            });
            now += 16;
            g.tick(now);
            let b2 = g.fx.active_boss_banter().expect("phase 2 banter");
            assert_eq!(b2.phase, 2);
            assert_eq!(b2.remaining_ms, crate::view::arena::banter::BOSS_BANTER_MS);
            assert_eq!(
                g.hud.boss_banter,
                Some((EnemyId::Butcher, BossRole::Standard, 2))
            );

            g.clear_cine();
            g.sim.emit(SimEvent::BossPhase {
                kind: EnemyId::Butcher,
                phase: 2,
            });
            now += 16;
            g.tick(now);
            let b3 = g.fx.active_boss_banter().expect("phase 3 banter");
            assert_eq!(b3.phase, 3);
            assert_eq!(b3.remaining_ms, crate::view::arena::banter::BOSS_BANTER_MS);
            assert_eq!(
                g.hud.boss_banter,
                Some((EnemyId::Butcher, BossRole::Standard, 3))
            );

            // 3. Boss death clears banter immediately.
            g.clear_cine();
            g.sim.emit(SimEvent::EnemyKilled {
                uid: 1,
                kind: EnemyId::Butcher,
                x: g.sim.player.x,
                y: g.sim.player.y,
                boss: true,
            });
            now += 16;
            g.tick(now);
            assert!(g.fx.active_boss_banter().is_none());
            assert_eq!(g.hud.boss_banter, None);

            // 4. FloorEntered also clears banter.
            g.clear_cine();
            g.fx.trigger_boss_banter(EnemyId::Tyrant, BossRole::NasdaqBehemoth, 2);
            g.sim.emit(SimEvent::FloorEntered { floor: 2, lap: 0 });
            now += 16;
            g.tick(now);
            assert!(g.fx.active_boss_banter().is_none());
        });
    }

    #[test]
    fn sandbox_never_auto_exits_and_restores_origin_without_save_pollution() {
        let _clock = mock::install();
        mock::set_ms(0);
        with_game(|g| {
            g.meta_ui().update(|m| {
                m.show(false);
                m.tab = 2;
                m.page = 1;
            });
            let saved_runs = g.save.runs();
            let saved_victories = g.save.victories();
            let saved_meta_bytes = g.save.read(|s| s.meta_bytes.clone());
            let saved_sim_meta = g.sim.meta;
            let saved_can_resume = g.can_resume;

            g.start_sandbox(CharacterId::ALL[0]);
            assert_eq!(g.practice, Some(Exercise::Sandbox));
            assert!(g.sandbox_active());
            assert!(g.hud.sandbox_active);
            assert_eq!(g.screen, Screen::Arena);
            assert!(!g.meta_ui().get().open);
            assert!(!g.sandbox_drawer_open);

            // Ticking far past normal practice/wave duration must NEVER auto-exit Sandbox.
            let mut now = g.clock_ms;
            for _ in 0..1_200 {
                now += 30;
                g.tick(now);
            }
            assert_eq!(g.practice, Some(Exercise::Sandbox));
            assert!(g.sandbox_active());
            assert_eq!(g.screen, Screen::Arena);
            assert!(!g.aftermath.holding());

            // Sandbox controls + Tab drawer + Escape 2-step close/exit.
            g.sandbox_set_dummy_count(3);
            assert_eq!(g.sandbox_dps().dummy_count, 3);
            g.sandbox_select_slot(4);
            assert_eq!(g.sandbox_selected_slot, 4);
            g.sandbox_reset_dps();

            assert!(g.on_key(PhysicalKey::Tab, true, false));
            assert!(g.sandbox_drawer_open);
            // First Escape closes the drawer without exiting sandbox.
            assert!(g.on_key(PhysicalKey::Escape, true, false));
            assert!(!g.sandbox_drawer_open);
            assert!(g.sandbox_active());
            // Second Escape exits sandbox cleanly and restores Title + Codex meta_ui state.
            assert!(g.on_key(PhysicalKey::Escape, true, false));
            assert!(!g.sandbox_active());
            assert_eq!(g.practice, None);
            assert_eq!(g.screen, Screen::Title);
            let restored_meta = g.meta_ui().get();
            assert!(restored_meta.open);
            assert_eq!(restored_meta.tab, 2);
            assert_eq!(restored_meta.page, 1);

            // Zero Save / MetaState / Checkpoint pollution.
            assert_eq!(g.save.runs(), saved_runs);
            assert_eq!(g.save.victories(), saved_victories);
            assert_eq!(g.save.read(|s| s.meta_bytes.clone()), saved_meta_bytes);
            assert_eq!(g.sim.meta, saved_sim_meta);
            assert_eq!(g.can_resume, saved_can_resume);
        });
    }

    #[test]
    fn work_order_modal_pauses_sim_and_closes_on_escape() {
        let _clock = mock::install();
        mock::set_ms(0);
        with_game(|g| {
            g.set_mode(RunMode::Tower);
            g.start_run();
            g.clear_cine();

            let mut now = g.clock_ms + 20;
            g.tick(now);
            assert!(g.sim.time > Fixed::ZERO);

            // Open Work Order modal: sim.time must freeze completely across ticks.
            g.work_order_open = true;
            g.sync_hud();
            assert!(g.hud.work_order_open);
            let frozen_time = g.sim.time;
            for _ in 0..20 {
                now += 25;
                g.tick(now);
            }
            assert_eq!(
                g.sim.time, frozen_time,
                "Sim::step must stay paused while work_order_open is true"
            );

            // Escape closes without resolving and allows sim.time to resume.
            assert!(g.on_key(PhysicalKey::Escape, true, false));
            assert!(!g.work_order_open);
            assert!(!g.hud.work_order_open);
            now += 25;
            g.tick(now);
            assert!(g.sim.time > frozen_time);
        });
    }

    #[test]
    fn kpi_ots_lock_blocks_leaving_3d_and_daily_clears_protocol() {
        let _clock = mock::install();
        mock::set_ms(0);
        with_game(|g| {
            g.toggle_kpi_protocol(KpiProtocol::OTS_LOCK);
            g.toggle_kpi_protocol(KpiProtocol::GLASS_KPI);
            assert!(g.kpi_protocol.has(KpiProtocol::OTS_LOCK));
            assert!(g.kpi_protocol.has(KpiProtocol::GLASS_KPI));

            // Normal run locks camera into 3D and refuses leaving 3D.
            g.start_run();
            assert_eq!(g.sim.kpi_protocol, g.kpi_protocol);
            assert_eq!(g.hud.kpi_protocol, g.kpi_protocol);
            assert!(g.fx.rig.third_person);
            assert!(g.sim.in_third_person);
            g.toggle_camera();
            assert!(
                g.fx.rig.third_person && g.sim.in_third_person,
                "OTS_LOCK must refuse switching back to 2D"
            );

            // Daily Challenge clears KPI protocol on the sim and does not lock camera.
            g.start_daily_challenge();
            assert_eq!(g.sim.kpi_protocol, KpiProtocol::NONE);
            assert_eq!(g.hud.kpi_protocol, KpiProtocol::NONE);
            g.toggle_camera();
            assert!(!g.fx.rig.third_person);

            // Sandbox never blocks camera toggling even if kpi_protocol still has OTS_LOCK.
            g.start_sandbox(CharacterId::ALL[0]);
            g.toggle_camera();
            assert!(g.fx.rig.third_person);
            g.toggle_camera();
            assert!(!g.fx.rig.third_person);
            g.exit_sandbox();

            g.clear_kpi_protocol();
            assert_eq!(g.kpi_protocol, KpiProtocol::NONE);
        });
    }

    #[test]
    fn endless_overtime_never_double_settles_and_builds_receipt_input() {
        let _clock = mock::install();
        mock::set_ms(0);
        with_game(|g| {
            g.set_mode(RunMode::Tower);
            g.start_run();
            g.clear_cine();

            // Before run ends, build_receipt_png_input is None.
            assert!(g.build_receipt_png_input().is_none());

            // Settle base Tower victory once.
            g.sim.kills = 42;
            g.sim.phase = Phase::Victory;
            g.check_run_end();

            let runs_once = g.save.runs();
            let victories_once = g.save.victories();
            let save_kills_once = g.save.total_kills();
            let meta_runs_once = g.sim.meta.runs;
            let meta_wins_once = g.sim.meta.wins;
            let history_len_once = g.sim.meta.history_len;
            assert_eq!(runs_once, 1);
            assert_eq!(victories_once, 1);
            assert_eq!(save_kills_once, 42);
            assert_eq!(meta_runs_once, 1);
            assert_eq!(meta_wins_once, 1);
            assert_eq!(history_len_once, 1);

            // Continue into Endless Overtime (Lap 1) and later fall in Arena.
            g.sim.endless_continued = true;
            g.sim.tower.lap = 1;
            g.sim.phase = Phase::Arena;
            g.screen = Screen::Arena;
            g.summary = None;
            g.sim.kills += 35;

            g.sim.phase = Phase::Defeat;
            g.check_run_end();

            // Anti-double-settlement invariant: none of these may increment a second time.
            assert_eq!(g.save.runs(), runs_once);
            assert_eq!(g.save.victories(), victories_once);
            assert_eq!(g.save.total_kills(), save_kills_once);
            assert_eq!(g.sim.meta.runs, meta_runs_once);
            assert_eq!(g.sim.meta.wins, meta_wins_once);
            assert_eq!(g.sim.meta.history_len, history_len_once);

            // Victory honor is preserved for Endless Overtime continuation without
            // split-brain Defeat HUD, hotfix revive, or re-continuing after death.
            let summary = g.summary.expect("endless summary populated");
            assert!(summary.victory);
            assert_eq!(summary.ending, EndingId::InfiniteLap);
            assert_eq!(g.hud.phase, Phase::Victory);
            assert!(!g.sim.can_hotfix_revive());
            assert!(!g.sim.can_continue_endless());
            assert!(!g.hud.can_continue_endless);
            assert!(g.sim.meta.best_endless_lap >= 1);

            // Receipt PNG input mirrors summary + sim state accurately (no leading 'v').
            let input = g
                .build_receipt_png_input()
                .expect("receipt input available when summary exists");
            assert!(!input.version.starts_with('v'));
            assert!(input.victory);
            assert_eq!(input.lap, 1);
            assert_eq!(input.kills, 77);
            assert_eq!(input.seed_bits, g.sim.config.seed);
            assert_eq!(
                input.seed_code,
                crate::sim::seed::format_seed_code(g.sim.config.seed)
            );
            assert_eq!(input.slots.len(), 6);
            assert_eq!(input.slots[0].kind, 1);
        });
    }

    #[test]
    fn endless_overtime_abandon_preserves_victory_and_persists_records() {
        let _clock = mock::install();
        mock::set_ms(0);
        with_game(|g| {
            g.set_mode(RunMode::Tower);
            g.start_run();
            g.clear_cine();

            // Settle initial Tower victory once.
            g.sim.kills = 25;
            g.sim.phase = Phase::Victory;
            g.check_run_end();
            let runs_once = g.save.runs();
            let victories_once = g.save.victories();
            let kills_once = g.save.total_kills();
            let hist_once = g.sim.meta.history_len;

            // Continue into Lap 2 Endless Overtime, clear 3 endless floors, then abandon.
            assert!(g.continue_endless_lap());
            g.sim.tower.lap = 2;
            g.sim.endless_floors_cleared = 3;
            g.paused = true;
            g.abandon();

            assert_eq!(g.screen, Screen::Results);
            assert_eq!(g.hud.phase, Phase::Victory);
            assert!(!g.sim.can_hotfix_revive());
            assert!(!g.sim.can_continue_endless());
            let summary = g.summary.expect("abandoned endless summary");
            assert!(summary.victory);
            assert_eq!(summary.ending, EndingId::InfiniteLap);

            // Zero double-settlement on counters, while endless high-water marks persist.
            assert_eq!(g.save.runs(), runs_once);
            assert_eq!(g.save.victories(), victories_once);
            assert_eq!(g.save.total_kills(), kills_once);
            assert_eq!(g.sim.meta.history_len, hist_once);
            assert!(g.sim.meta.best_endless_lap >= 2);
            assert!(g.sim.meta.best_endless_floor >= 3);
            let saved_meta = g
                .save
                .read(|s| MetaState::decode(&s.meta_bytes))
                .expect("meta persisted after endless abandon");
            assert!(saved_meta.best_endless_lap >= 2);
            assert!(saved_meta.best_endless_floor >= 3);
        });
    }
}
