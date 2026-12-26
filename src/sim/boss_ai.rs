//! Boss durability guardrails, golden BSOD Stagger posture bar, all 9 unique
//! boss arena gimmicks, and the 100% Tech Debt Overflow "Debt Collector" boss.
//! Pure fixed-point, zero heap allocation.

use mirui::types::Fixed;

use super::enemies::{AiState, Enemy};
use super::pickups::{Hazard, HazardKind};
use super::props::SurfaceKind;
use super::{
    ARENA_H, ARENA_W, MAX_ENEMIES, MAX_WEAPONS, ProjStyle, RingEntry, Sim, SimEvent, dist,
};
use crate::data::{
    EnemyId, ItemPool, MiddlewareId, SkyKind, SpellCard, audit_card, boss_card, monolith_card,
    nasdaq_card, void404_card,
};

/// Single source of truth for every boss's active spell card (standard, mid,
/// DebtCollector, NasdaqBehemoth, LegacyMonolith, and Undefined404).
pub fn encounter_card(role: BossRole, kind: EnemyId, phase: u8) -> Option<&'static SpellCard> {
    match role {
        BossRole::DebtCollector => Some(audit_card(phase)),
        BossRole::NasdaqBehemoth => Some(nasdaq_card(phase)),
        BossRole::LegacyMonolith => Some(monolith_card(phase)),
        BossRole::Undefined404 => Some(void404_card(phase)),
        BossRole::Standard | BossRole::MergeIncoming => boss_card(kind, phase),
        BossRole::Phantom => None,
    }
}

/// Number of phase spell cards for this boss encounter (3 for every full boss).
pub fn encounter_card_count(role: BossRole, kind: EnemyId) -> usize {
    match role {
        BossRole::DebtCollector
        | BossRole::NasdaqBehemoth
        | BossRole::LegacyMonolith
        | BossRole::Undefined404 => 3,
        BossRole::Standard | BossRole::MergeIncoming => {
            let mut n = 0;
            for p in 0..3 {
                if boss_card(kind, p).is_some() {
                    n += 1;
                }
            }
            n.max(1)
        }
        BossRole::Phantom => 1,
    }
}

pub const MAX_BOSS_NODES: usize = 12;
pub const BOSS_STAGGER_DURATION: Fixed = Fixed::from_ratio(7, 2); // 3.5s
pub const BOSS_PHASE_INVULN: Fixed = Fixed::from_ratio(9, 20); // 0.45s
/// MilkFrogKing cheek-inflate vacuum inhale duration (`1.15s`) & suction radius (`360u`).
pub const FROG_INHALE_DURATION: Fixed = Fixed::from_ratio(23, 20);
pub const FROG_INHALE_RADIUS: Fixed = Fixed::from_int(360);
/// ScopeCreep floor-colonizing amber sticky tar aura radius around each active `StickyNote`.
pub const STICKY_PATCH_RADIUS: Fixed = Fixed::from_int(72);
/// TheBurnout `CryoCooler` shatter frost-burst radius extinguishing `BurningOil` patches.
pub const CRYO_EXTINGUISH_RADIUS: Fixed = Fixed::from_int(260);
/// Golem pre-telegraphed `StonePillar` red-fracture warning duration before shatter (`1.10s`).
pub const PILLAR_SHATTER_WARN: Fixed = Fixed::from_ratio(11, 10);
/// ProdOutage fluorescent lights-on flashbang duration when all 3 `ServerRack`s come online (`0.65s`).
pub const LIGHTS_ON_FLASH: Fixed = Fixed::from_ratio(13, 20);
/// ProdOutage green power-surge arc flash when an individual `ServerRack` finishes rolling back (`0.40s`).
pub const RACK_REPAIRED_FLASH: Fixed = Fixed::from_ratio(2, 5);
/// Maximum simultaneous floor-planted Tyrant Judgment Swords (zero heap).
pub const MAX_PLANTED_SWORDS: usize = 6;
/// Tyrant Judgment Sword floor-plant duration (`1.65s`; last `0.55s` glows crimson-gold warning).
pub const PLANTED_SWORD_DURATION: Fixed = Fixed::from_ratio(33, 20);
/// Final crimson-gold recall warning window on a `PlantedSword` (`0.55s`).
pub const PLANTED_SWORD_WARN: Fixed = Fixed::from_ratio(11, 20);
/// Tyrant P3 `PayRaisePack` golden counter-shockwave visual duration (`0.45s`) & bullet-wipe radius (`180u`).
pub const PAY_RAISE_BLAST_FLASH: Fixed = Fixed::from_ratio(9, 20);
pub const PAY_RAISE_BLAST_RADIUS: Fixed = Fixed::from_int(180);
/// DebtCollector golden lock-chain snap visual flash (`0.40s`) on popping `BillDrone`.
pub const CHAIN_BREAK_FLASH: Fixed = Fixed::from_ratio(2, 5);
/// NasdaqBehemoth Bull Green <-> Bear Red market flip visual flash (`0.45s`).
pub const MARKET_FLIP_FLASH: Fixed = Fixed::from_ratio(9, 20);
/// Undefined404 chromatic RGB glitch silhouette morph flash (`0.45s`).
pub const GLITCH_MORPH_FLASH: Fixed = Fixed::from_ratio(9, 20);
/// Maximum simultaneous Undefined404 corrupted mosaic floor void holes (zero heap).
pub const MAX_VOID_RIFTS: usize = 4;
/// Undefined404 corrupted mosaic `VoidRift` radius (`68u`), warn telegraph (`0.90s`), & active life (`3.20s`).
pub const VOID_RIFT_RADIUS: Fixed = Fixed::from_int(68);
pub const VOID_RIFT_WARN: Fixed = Fixed::from_ratio(9, 10);
pub const VOID_RIFT_LIFE: Fixed = Fixed::from_ratio(16, 5);
/// LegacyMonolith orthogonal SQL Table-Lock beam half-width (`24u`), warn (`1.05s`), & fire flash (`0.40s`).
pub const SQL_GRID_HALF_WIDTH: Fixed = Fixed::from_int(24);
pub const SQL_GRID_WARN: Fixed = Fixed::from_ratio(21, 20);
pub const SQL_GRID_FIRE_FLASH: Fixed = Fixed::from_ratio(2, 5);
/// LegacyMonolith linked `DbShard` shield-wall shatter visual flash (`0.40s`).
pub const SHARD_BREAK_FLASH: Fixed = Fixed::from_ratio(2, 5);
/// Full-strength damage available over a second of sustained fire.
pub const BOSS_DPS_CAP_PCT: i32 = 5;
const OPEN_DPS_PCT: i32 = 12;

/// Exact HP threshold where a boss transitions into `next_phase` (`1` for P2, `2` for P3),
/// read directly from `encounter_card(role, kind, next_phase).hp_pct`.
pub fn boss_phase_threshold_hp(
    role: BossRole,
    kind: EnemyId,
    max_hp: Fixed,
    next_phase: u8,
) -> Option<Fixed> {
    if next_phase == 0 {
        return None;
    }
    let card = encounter_card(role, kind, next_phase)?;
    if card.hp_pct == 0 || card.hp_pct >= 100 {
        return None;
    }
    Some(scaled(max_hp, i32::from(card.hp_pct), 100))
}

#[derive(Clone, Copy)]
pub(super) enum BossHit {
    Direct,
    Weapon {
        weakpoint: bool,
        relay: bool,
    },
    /// A scripted share of HP, e.g. bringing a server rack back online.
    Objective,
}

// Don't multiply a large HP pool by 100 in Q24.8 or round small percentages
// down to whole percentage points before applying them.
fn scaled(value: Fixed, numerator: i32, denominator: i32) -> Fixed {
    let bits = i64::from(value.to_bits()) * i64::from(numerator) / i64::from(denominator);
    Fixed::from_bits(bits.min(i64::from(i32::MAX)) as i32)
}

pub(super) const AUDIT_DELAY: Fixed = Fixed::from_int(3);
pub const CHAIN_DURATION: Fixed = Fixed::from_int(3);

/// Distinguishes standard bosses from special dual-branch / overflow / secret encounters.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BossRole {
    #[default]
    Standard,
    /// Tech Debt 100% OVERFLOW Debt Collector (reuses Tyrant/Golem voxel hull with crimson audit aura).
    DebtCollector,
    /// MergeHell Phase 2 blue `incoming` branch twin (5s git rebase sync-kill).
    MergeIncoming,
    /// 5F Nasdaq Bell Tower hidden boss (`Valuation Bubble Behemoth`).
    NasdaqBehemoth,
    /// 404 Secret Floor boss (`Undefined Behavior`).
    Undefined404,
    /// B2 Core Prod Database hidden boss (`Legacy Monolith`).
    LegacyMonolith,
    /// Tyrant P3 defeated-boss purple voxel phantom (excluded from boss HP bar & death cine).
    Phantom,
}

/// Interactive arena objects spawned by the 9 bosses & Debt Collector.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BossNodeKind {
    #[default]
    None,
    /// TheDeadline P1/P3: green safe circle shielding from deadline sweep.
    ApprovalZone,
    /// TheDeadline P2: shoot/touch all 3 to trigger instant BSOD Stagger.
    AlarmNode,
    /// Butcher P2: bait Butcher's charge into this pillar to shatter & BSOD Stagger!
    SupportPillar,
    /// ScopeCreep P1: obstacle sticky note granting boss +2 armor.
    StickyNote,
    /// ScopeCreep P2: shoot to chain-detonate all notes, chunk boss 10% & +45 posture!
    GoldStickyNote,
    /// Brood P1/P2: timed egg with violet coupling beam; pop to shred armor & +35 posture!
    BugEgg,
    /// TheBurnout P1/P2: Iced Americano cooling ring (orbits boss in P2).
    CoolZone,
    /// TheBurnout P2: smash to extinguish arena heat & instant BSOD Stagger!
    CryoCooler,
    /// Golem P1-P3: solid boulder that physically blocks Golem's 360° Core Meltdown laser!
    StonePillar,
    /// ProdOutage P1/P2: stand within 84u for 1.5s to Emergency Rollback (-10% boss HP; 3/3 ends blackout + 4s stagger).
    ServerRack,
    /// Tyrant P3: step onto pack for 100% shield refill + 5s ring overclock!
    PayRaisePack,
    /// DebtCollector: shoot to unlock ring slot & +35 posture!
    BillDrone,
    /// LegacyMonolith (B2): linked DB Shard pylon; shatter all 3 to break armor & 4s BSOD Stagger!
    DbShard,
    /// KunIdol (P2+): orbiting Golden Basketball; shoot to Dunk-Counter (-8% HP & +50 posture)!
    GoldenBall,
    /// MilkFrogKing (P2+): 3 golden resonance Frog Totems; shatter all 3 for instant BSOD Stagger!
    FrogTotem,
    /// PieChartOverlord (P1+): gleaming Empty Promise Pie Slice; shoot to backfire (-7% HP + coins) before it explodes!
    PieSlice,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BossNode {
    pub active: bool,
    pub kind: BossNodeKind,
    pub x: Fixed,
    pub y: Fixed,
    pub radius: Fixed,
    pub hp: Fixed,
    pub max_hp: Fixed,
    /// Timer / hatch countdown / rollback progress (`0..1.5s` for ServerRack).
    pub timer: Fixed,
    /// Orbit phase for P2 Burnout CoolZones or completed flag (`>= 1` for repaired ServerRack).
    pub aux: Fixed,
}

impl BossNodeKind {
    // Co-boss routes always select distinct standard bosses. Special roles
    // may share a hull (notably Tyrant and the collector), never an ability.
    pub(crate) fn belongs_to(self, kind: EnemyId, role: BossRole) -> bool {
        use BossNodeKind::*;
        match role {
            BossRole::Standard => match kind {
                EnemyId::TheDeadline => matches!(self, ApprovalZone | AlarmNode),
                EnemyId::Butcher => self == SupportPillar,
                EnemyId::ScopeCreep => matches!(self, StickyNote | GoldStickyNote),
                EnemyId::Brood => self == BugEgg,
                EnemyId::TheBurnout => matches!(self, CryoCooler | CoolZone),
                EnemyId::Golem => self == StonePillar,
                EnemyId::ProdOutage => self == ServerRack,
                EnemyId::Tyrant => matches!(self, ApprovalZone | PayRaisePack),
                EnemyId::KunIdol => self == GoldenBall,
                EnemyId::MilkFrogKing => self == FrogTotem,
                EnemyId::PieChartOverlord => self == PieSlice,
                _ => false,
            },
            BossRole::DebtCollector => self == BillDrone,
            BossRole::LegacyMonolith => self == DbShard,
            BossRole::NasdaqBehemoth => matches!(self, PayRaisePack | BillDrone),
            BossRole::Undefined404 => self == ApprovalZone,
            BossRole::MergeIncoming | BossRole::Phantom => false,
        }
    }
}

impl BossNode {
    pub const fn shootable(self) -> bool {
        self.active
            && matches!(
                self.kind,
                BossNodeKind::AlarmNode
                    | BossNodeKind::StickyNote
                    | BossNodeKind::GoldStickyNote
                    | BossNodeKind::BugEgg
                    | BossNodeKind::CryoCooler
                    | BossNodeKind::BillDrone
                    | BossNodeKind::DbShard
                    | BossNodeKind::GoldenBall
                    | BossNodeKind::FrogTotem
                    | BossNodeKind::PieSlice
            )
    }
}

/// Active rotating Core Meltdown / Gantt Sweep laser with boulder shadow occlusion.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BossLaser {
    pub active: bool,
    pub origin_x: Fixed,
    pub origin_y: Fixed,
    pub angle: Fixed,
    pub angular_vel: Fixed,
    pub charge_timer: Fixed,
    pub active_timer: Fixed,
    pub length: Fixed,
    pub width: Fixed,
    pub tick_cd: Fixed,
    /// When true (TheDeadline P2+ Midnight Clock), reverses `angular_vel` at `half_time`.
    pub oscillate: bool,
    pub half_time: Fixed,
}

/// Tyrant P2 4x3 KPI Judgment Checkerboard state.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BossCheckerboard {
    pub active: bool,
    pub parity: u8,
    pub warn_timer: Fixed,
    pub fire_flash: Fixed,
}

/// Live dynamic 3-sector rotating Pie Chart arena state for `PieChartOverlord`.
/// Sectors in boss-local angle starting from `boss_arena.pie_angle`:
/// - Sector `0` (Cyan Safe): `[0, safe_span_deg)`
/// - Sector `1` (Gold Greed): `[safe_span_deg, safe_span_deg + gold_span_deg)`
/// - Sector `2` (Magenta Danger): `[safe_span_deg + gold_span_deg, 360)`
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BossPieState {
    pub active: bool,
    /// Arena-scale chart radius (`320..=360u`, clamped to fit room half-span).
    pub radius: Fixed,
    /// Cyan safe sector span in degrees (P1 `120°`, P2 `70°`, P3 `55°`; `+25°` per popped `PieSlice`).
    pub safe_span_deg: Fixed,
    /// Gold greed-temptation sector span in degrees (`120°` default, `125°` P2).
    pub gold_span_deg: Fixed,
    /// Active charging wedge: `0` = none, `1` = Magenta Danger, `2` = Gold Greed-Trap.
    pub active_wedge: u8,
    /// Countdown from `charge_total` down to `0` before the whole sector detonates.
    pub charge_timer: Fixed,
    /// Total telegraph duration for the active sector charge (`1.20s` P1, `1.10s` P2, `0.95s` P3).
    pub charge_total: Fixed,
    /// Visual blast flash timer (`0.35s`) right after a sector detonates.
    pub detonate_flash: Fixed,
    /// Which wedge just detonated (`1` = Magenta Danger, `2` = Gold Greed-Trap).
    pub detonate_wedge: u8,
    /// Cooldown between Gold sector coin drips (`0.70s`).
    pub coin_drip_cd: Fixed,
    /// True while hero stands in the Gold sector (not mid-blast) -> `+25%` damage & gilded shots.
    pub gold_buff_active: bool,
    /// Counts Magenta detonations so every 2 Magenta blasts, the next charge targets Gold!
    pub cycle_count: u8,
    /// Breath cooldown between sector charges.
    pub cycle_cd: Fixed,
    /// Visual recoil flash timer (`0.40s`) when a shattered `PieSlice` widens the safe sector.
    pub slice_rebound_flash: Fixed,
    /// World origin `(x, y)` of the shattered `PieSlice` for the energy recoil beam.
    pub slice_rebound_origin: (Fixed, Fixed),
}

impl Default for BossPieState {
    fn default() -> Self {
        Self {
            active: false,
            radius: Fixed::from_int(340),
            safe_span_deg: Fixed::from_int(120),
            gold_span_deg: Fixed::from_int(120),
            active_wedge: 0,
            charge_timer: Fixed::ZERO,
            charge_total: Fixed::from_ratio(6, 5),
            detonate_flash: Fixed::ZERO,
            detonate_wedge: 0,
            coin_drip_cd: Fixed::from_ratio(7, 10),
            gold_buff_active: false,
            cycle_count: 0,
            cycle_cd: Fixed::from_ratio(11, 10),
            slice_rebound_flash: Fixed::ZERO,
            slice_rebound_origin: (Fixed::ZERO, Fixed::ZERO),
        }
    }
}

impl BossPieState {
    /// Remaining Magenta Danger sector span (`360 - safe_span_deg - gold_span_deg`).
    pub fn danger_span_deg(&self) -> Fixed {
        (Fixed::from_int(360) - self.safe_span_deg - self.gold_span_deg).max(Fixed::ZERO)
    }
}

/// Moving neon stage spotlight(s) for `KunIdol` (deterministic figure-8 orbit).
/// Standing inside grants a subtle tempo boost (+14% movement speed to hero & KunIdol).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BossSpotlight {
    pub active: bool,
    pub x: Fixed,
    pub y: Fixed,
    pub radius: Fixed,
    /// Twin counter-orbit spotlight unlocked in KunIdol P3 ("2.5 Encore").
    pub twin_active: bool,
    pub twin_x: Fixed,
    pub twin_y: Fixed,
    /// Deterministic Lissajous phase accumulator (radians).
    pub phase: Fixed,
}

impl Default for BossSpotlight {
    fn default() -> Self {
        Self {
            active: false,
            x: Fixed::ZERO,
            y: Fixed::ZERO,
            radius: Fixed::from_int(105),
            twin_active: false,
            twin_x: Fixed::ZERO,
            twin_y: Fixed::ZERO,
            phase: Fixed::ZERO,
        }
    }
}

/// Tyrant's Judgment Greatsword planted into the arena floor for `1.65s` (last `0.55s`
/// glows crimson-gold warning) before launching straight back toward Tyrant as `ProjStyle::Sword`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlantedSword {
    pub active: bool,
    pub x: Fixed,
    pub y: Fixed,
    pub timer: Fixed,
    pub total: Fixed,
}

/// Corrupted mosaic floor void hole torn open by `Undefined404`.
/// Telegraphs for `warn_timer` (`0.90s`), then tears open for `life` (`3.20s`),
/// damaging unshielded/non-dashing players stepping inside (bypassed inside `ApprovalZone`!).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VoidRift {
    pub active: bool,
    pub x: Fixed,
    pub y: Fixed,
    pub radius: Fixed,
    pub warn_timer: Fixed,
    pub life: Fixed,
}

/// Orthogonal full-room SQL Table-Lock Row/Column beam grid for `LegacyMonolith`
/// (replaces the old rotating laser so it never overlaps with `Golem`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SqlGridLock {
    pub active: bool,
    pub horizontal: bool,
    pub lanes: [Fixed; 3],
    pub lane_count: u8,
    pub half_width: Fixed,
    pub warn_timer: Fixed,
    pub warn_total: Fixed,
    pub fire_flash: Fixed,
}

impl Default for SqlGridLock {
    fn default() -> Self {
        Self {
            active: false,
            horizontal: false,
            lanes: [Fixed::ZERO; 3],
            lane_count: 0,
            half_width: SQL_GRID_HALF_WIDTH,
            warn_timer: Fixed::ZERO,
            warn_total: SQL_GRID_WARN,
            fire_flash: Fixed::ZERO,
        }
    }
}

/// Consolidated zero-alloc arena state for whichever boss fight is live.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BossArenaState {
    pub nodes: [BossNode; MAX_BOSS_NODES],
    pub laser: BossLaser,
    /// Independent of the current HUD boss. Both Golem and Deadline can
    /// cast in the same encounter, including while the collector is alive.
    pub laser_uid: Option<u32>,
    pub board: BossCheckerboard,
    pub gimmick_timer: Fixed,
    /// ProdOutage arena blackout active (flashlight radius 260 around hero).
    pub blackout: bool,
    /// Burnout arena heat gauge (`0..=100`).
    pub heat_pct: Fixed,
    /// Armor shred applied to Brood by popping BugEggs.
    pub armor_shred: Fixed,
    /// DebtCollector Interest Chain locked ring slot (`0..6`) & remaining duration.
    pub locked_ring_slot: Option<u8>,
    pub locked_slot_timer: Fixed,
    /// MergeHell P2 5-second `git rebase` sync-kill countdown while one twin is downed.
    pub merge_rebase_timer: Fixed,
    pub merge_split_done: bool,
    /// Elapsed combat time at 100% debt. At AUDIT_DELAY a full room queues an immediate spawn.
    pub collector_countdown: Fixed,
    /// Total bosses defeated this run (used for Tyrant P3 phantom & 404 memory shift).
    pub defeated_mask: u16,
    /// Deferred flag set when Phase Gate triggers inside `update_projectiles` so
    /// enemy bullets are cleared safely right after the projectile loop.
    pub pending_clear_bullets: bool,
    /// Current shapeshift form index for `BossRole::Undefined404` (`0..8`).
    pub undefined_shift_idx: u8,
    /// True while hero stands inside a Burnout `CoolZone` (+20% attack speed).
    pub player_in_cool_zone: bool,
    /// Cooldown between Brood violet coupling laser damage ticks.
    pub coupling_tick_cd: Fixed,
    /// Throttle for 3D weakpoint antenna posture spikes so rapid-fire weapons don't insta-stagger.
    pub weakpoint_cd: Fixed,
    /// ScopeCreep P2+ periodic respawn timer for a fresh Golden P0 Urgent note.
    pub gold_note_cd: Fixed,
    /// NasdaqBehemoth active market cycle (`true` = Bull/green, `false` = Bear/red).
    pub nasdaq_bull: bool,
    /// Cooldown between MergeHell Git Conflict Laser Tether damage ticks.
    pub tether_cd: Fixed,
    /// Rotating holographic sector angle for PieChartOverlord (radians).
    pub pie_angle: Fixed,
    /// Shared beat/cycle timer for rhythmic bosses (TheDeadline tick-tock / Nasdaq 6s cycle).
    pub step_tick_cd: Fixed,
    /// Live interactive 3-sector Pie Chart state for `PieChartOverlord`.
    pub pie: BossPieState,
    /// Moving stage spotlight(s) for `KunIdol`.
    pub spotlight: BossSpotlight,
    /// Visual ripple timer (`0.35s`) when an emerald `ApprovalZone` dome absorbs a Boss laser/hazard.
    pub approval_block_flash: Fixed,
    /// Visual rebound timer (`0.40s`) when a shattered `GoldenBall` ricochets into `KunIdol`'s head.
    pub kun_rebound_flash: Fixed,
    /// World origin `(x, y)` of the shattered `GoldenBall` for the rebound dunk animation.
    pub kun_rebound_origin: (Fixed, Fixed),
    /// MilkFrogKing active cheek-inflate vacuum inhale remaining countdown (`1.15s -> 0`).
    pub frog_inhale_timer: Fixed,
    /// Total duration of the current MilkFrogKing vacuum inhale (`1.15s`) for progress rendering.
    pub frog_inhale_total: Fixed,
    /// Visual cascade timer (`0.45s`) when shattering `GoldStickyNote` chain-peels all floor notes.
    pub scope_peel_flash: Fixed,
    /// Visual surge timer (`0.45s`) when popping a `BugEgg` backlashes along the umbilical cord.
    pub brood_backlash_flash: Fixed,
    /// World origin `(x, y)` of the popped `BugEgg` for the violet umbilical backlash beam.
    pub brood_backlash_origin: (Fixed, Fixed),
    /// Visual quenching steam burst timer (`0.35s`) when hot hero steps into / cools inside `CoolZone`.
    pub cool_quench_flash: Fixed,
    /// Visual frost-burst timer (`0.55s`) when shattering `CryoCooler` extinguishes `BurningOil`.
    pub cryo_shatter_flash: Fixed,
    /// World origin `(x, y)` of the shattered `CryoCooler` for the frost nova animation.
    pub cryo_shatter_origin: (Fixed, Fixed),
    /// Golem pre-telegraphed `StonePillar` fracture warning countdown (`1.10s -> 0` before shatter).
    pub pillar_shatter_warn: Fixed,
    /// MergeHell translucent blue mirror-phantom slash silhouette flash (`0.55s -> 0`).
    pub merge_mirror_flash: Fixed,
    /// World coordinates `(x, y)` of MergeHell's mirror-phantom reflection across the player.
    pub merge_mirror_pos: (Fixed, Fixed),
    /// ProdOutage fluorescent lights-on flashbang duration (`0.65s`) when 3/3 racks come online.
    pub lights_on_flash: Fixed,
    /// ProdOutage green power-surge arc flash (`0.40s`) when any individual rack finishes rollback.
    pub rack_repaired_flash: Fixed,
    /// World origin `(x, y)` of the just-repaired `ServerRack` for the green power-surge arc.
    pub rack_repaired_origin: (Fixed, Fixed),
    /// Tyrant floor-planted Judgment Greatswords awaiting crimson-gold recall toward Tyrant.
    pub planted_swords: [PlantedSword; MAX_PLANTED_SWORDS],
    /// Tyrant P3 golden `PayRaisePack` counter-shockwave flash (`0.45s`).
    pub pay_raise_blast_flash: Fixed,
    /// World origin `(x, y)` of the collected `PayRaisePack` counter-wave.
    pub pay_raise_blast_origin: (Fixed, Fixed),
    /// DebtCollector golden lock-chain snap visual flash (`0.40s`) on popping `BillDrone`.
    pub chain_break_flash: Fixed,
    /// World origin `(x, y)` of the popped `BillDrone` where the lock chain snapped.
    pub chain_break_origin: (Fixed, Fixed),
    /// NasdaqBehemoth Bull Green <-> Bear Red market flip visual flash (`0.45s`).
    pub market_flip_flash: Fixed,
    /// Undefined404 chromatic RGB glitch silhouette morph flash (`0.45s`).
    pub glitch_morph_flash: Fixed,
    /// Undefined404 corrupted mosaic floor void holes (`MAX_VOID_RIFTS = 4`).
    pub void_rifts: [VoidRift; MAX_VOID_RIFTS],
    /// Cooldown between `VoidRift` floor corruption damage ticks (`0.45s`).
    pub void_rift_tick_cd: Fixed,
    /// LegacyMonolith full-room orthogonal SQL Table-Lock Row/Column scanline grid.
    pub sql_grid: SqlGridLock,
    /// LegacyMonolith `DbShard` shield-wall shatter visual flash (`0.40s`).
    pub shard_break_flash: Fixed,
    /// World origin `(x, y)` of the shattered `DbShard` pylon.
    pub shard_break_origin: (Fixed, Fixed),
}

impl Default for BossArenaState {
    fn default() -> Self {
        Self {
            nodes: [BossNode::default(); MAX_BOSS_NODES],
            laser: BossLaser::default(),
            laser_uid: None,
            board: BossCheckerboard::default(),
            gimmick_timer: Fixed::from_int(2),
            blackout: false,
            heat_pct: Fixed::ZERO,
            armor_shred: Fixed::ZERO,
            locked_ring_slot: None,
            locked_slot_timer: Fixed::ZERO,
            merge_rebase_timer: Fixed::ZERO,
            merge_split_done: false,
            collector_countdown: Fixed::ZERO,
            defeated_mask: 0,
            pending_clear_bullets: false,
            undefined_shift_idx: 0,
            player_in_cool_zone: false,
            coupling_tick_cd: Fixed::ZERO,
            weakpoint_cd: Fixed::ZERO,
            gold_note_cd: Fixed::ZERO,
            nasdaq_bull: true,
            tether_cd: Fixed::ZERO,
            pie_angle: Fixed::ZERO,
            step_tick_cd: Fixed::ZERO,
            pie: BossPieState::default(),
            spotlight: BossSpotlight::default(),
            approval_block_flash: Fixed::ZERO,
            kun_rebound_flash: Fixed::ZERO,
            kun_rebound_origin: (Fixed::ZERO, Fixed::ZERO),
            frog_inhale_timer: Fixed::ZERO,
            frog_inhale_total: Fixed::ZERO,
            scope_peel_flash: Fixed::ZERO,
            brood_backlash_flash: Fixed::ZERO,
            brood_backlash_origin: (Fixed::ZERO, Fixed::ZERO),
            cool_quench_flash: Fixed::ZERO,
            cryo_shatter_flash: Fixed::ZERO,
            cryo_shatter_origin: (Fixed::ZERO, Fixed::ZERO),
            pillar_shatter_warn: Fixed::ZERO,
            merge_mirror_flash: Fixed::ZERO,
            merge_mirror_pos: (Fixed::ZERO, Fixed::ZERO),
            lights_on_flash: Fixed::ZERO,
            rack_repaired_flash: Fixed::ZERO,
            rack_repaired_origin: (Fixed::ZERO, Fixed::ZERO),
            planted_swords: [PlantedSword::default(); MAX_PLANTED_SWORDS],
            pay_raise_blast_flash: Fixed::ZERO,
            pay_raise_blast_origin: (Fixed::ZERO, Fixed::ZERO),
            chain_break_flash: Fixed::ZERO,
            chain_break_origin: (Fixed::ZERO, Fixed::ZERO),
            market_flip_flash: Fixed::ZERO,
            glitch_morph_flash: Fixed::ZERO,
            void_rifts: [VoidRift::default(); MAX_VOID_RIFTS],
            void_rift_tick_cd: Fixed::ZERO,
            sql_grid: SqlGridLock::default(),
            shard_break_flash: Fixed::ZERO,
            shard_break_origin: (Fixed::ZERO, Fixed::ZERO),
        }
    }
}

impl BossArenaState {
    pub fn clear_arena(&mut self) {
        self.nodes = [BossNode::default(); MAX_BOSS_NODES];
        self.laser = BossLaser::default();
        self.laser_uid = None;
        self.board = BossCheckerboard::default();
        self.gimmick_timer = Fixed::from_int(2);
        self.blackout = false;
        self.heat_pct = Fixed::ZERO;
        self.armor_shred = Fixed::ZERO;
        self.locked_ring_slot = None;
        self.locked_slot_timer = Fixed::ZERO;
        self.merge_rebase_timer = Fixed::ZERO;
        self.merge_split_done = false;
        self.pending_clear_bullets = false;
        self.player_in_cool_zone = false;
        self.coupling_tick_cd = Fixed::ZERO;
        self.weakpoint_cd = Fixed::ZERO;
        self.gold_note_cd = Fixed::ZERO;
        self.nasdaq_bull = true;
        self.tether_cd = Fixed::ZERO;
        self.pie_angle = Fixed::ZERO;
        self.step_tick_cd = Fixed::ZERO;
        self.pie = BossPieState::default();
        self.spotlight = BossSpotlight::default();
        self.approval_block_flash = Fixed::ZERO;
        self.kun_rebound_flash = Fixed::ZERO;
        self.kun_rebound_origin = (Fixed::ZERO, Fixed::ZERO);
        self.frog_inhale_timer = Fixed::ZERO;
        self.frog_inhale_total = Fixed::ZERO;
        self.scope_peel_flash = Fixed::ZERO;
        self.brood_backlash_flash = Fixed::ZERO;
        self.brood_backlash_origin = (Fixed::ZERO, Fixed::ZERO);
        self.cool_quench_flash = Fixed::ZERO;
        self.cryo_shatter_flash = Fixed::ZERO;
        self.cryo_shatter_origin = (Fixed::ZERO, Fixed::ZERO);
        self.pillar_shatter_warn = Fixed::ZERO;
        self.merge_mirror_flash = Fixed::ZERO;
        self.merge_mirror_pos = (Fixed::ZERO, Fixed::ZERO);
        self.lights_on_flash = Fixed::ZERO;
        self.rack_repaired_flash = Fixed::ZERO;
        self.rack_repaired_origin = (Fixed::ZERO, Fixed::ZERO);
        self.planted_swords = [PlantedSword::default(); MAX_PLANTED_SWORDS];
        self.pay_raise_blast_flash = Fixed::ZERO;
        self.pay_raise_blast_origin = (Fixed::ZERO, Fixed::ZERO);
        self.chain_break_flash = Fixed::ZERO;
        self.chain_break_origin = (Fixed::ZERO, Fixed::ZERO);
        self.market_flip_flash = Fixed::ZERO;
        self.glitch_morph_flash = Fixed::ZERO;
        self.void_rifts = [VoidRift::default(); MAX_VOID_RIFTS];
        self.void_rift_tick_cd = Fixed::ZERO;
        self.sql_grid = SqlGridLock::default();
        self.shard_break_flash = Fixed::ZERO;
        self.shard_break_origin = (Fixed::ZERO, Fixed::ZERO);
    }
}

impl Enemy {
    /// Role-aware base armor so hidden/special bosses keep distinct armor ratings
    /// even when sharing a hull (or shapeshifting as `Undefined404`).
    pub fn base_armor(&self) -> Fixed {
        match self.boss_role {
            BossRole::DebtCollector => Fixed::from_int(10),
            BossRole::NasdaqBehemoth => Fixed::from_int(15),
            BossRole::LegacyMonolith => Fixed::from_int(18),
            BossRole::Undefined404 => Fixed::from_int(14),
            _ => self.kind.def().armor,
        }
    }

    pub(super) fn guarded_boss(&self) -> bool {
        self.boss_role != BossRole::Phantom
            && (self.kind.def().boss || self.boss_role != BossRole::Standard)
    }

    fn damage_percent(&self, damage: Fixed) -> Fixed {
        let hp = self.max_hp.max(Fixed::ONE);
        scaled(damage.min(hp), Fixed::from_int(100).to_bits(), hp.to_bits())
    }

    fn can_sweep(&self) -> bool {
        self.alive
            && self.hp > Fixed::ZERO
            && self.boss_role == BossRole::Standard
            && matches!(self.kind, EnemyId::Golem | EnemyId::TheDeadline)
    }
}

impl Sim {
    /// Role- and mechanic-aware effective armor for enemy `idx`:
    /// - `MilkFrogKing`: `+4` resonance armor per active `FrogTotem`.
    /// - `ScopeCreep`: `+2` bloat armor per active `StickyNote`.
    /// - `Brood`: `+3` carapace armor per active `BugEgg`, minus accumulated `armor_shred`.
    /// - `PieChartOverlord`: `+4` empty-promise shell armor per active `PieSlice`.
    /// - `DebtCollector`: `+6` golden audit-shell armor while `locked_ring_slot.is_some()`.
    /// - `LegacyMonolith`: `+5` mainframe shield-wall armor per active `DbShard`.
    pub fn effective_enemy_armor(&self, idx: usize) -> Fixed {
        let Some(e) = self.enemies.get(idx) else {
            return Fixed::ZERO;
        };
        let mut armor = e.base_armor();
        match e.boss_role {
            BossRole::Standard => match e.kind {
                EnemyId::MilkFrogKing => {
                    let totems = self
                        .boss_arena
                        .nodes
                        .iter()
                        .filter(|n| n.active && n.kind == BossNodeKind::FrogTotem)
                        .count() as i32;
                    armor += Fixed::from_int(totems * 4);
                }
                EnemyId::ScopeCreep => {
                    let notes = self
                        .boss_arena
                        .nodes
                        .iter()
                        .filter(|n| n.active && n.kind == BossNodeKind::StickyNote)
                        .count() as i32;
                    armor += Fixed::from_int(notes * 2);
                }
                EnemyId::Brood => {
                    let eggs = self
                        .boss_arena
                        .nodes
                        .iter()
                        .filter(|n| n.active && n.kind == BossNodeKind::BugEgg)
                        .count() as i32;
                    armor = (armor + Fixed::from_int(eggs * 3) - self.boss_arena.armor_shred)
                        .max(Fixed::ZERO);
                }
                EnemyId::PieChartOverlord => {
                    let slices = self
                        .boss_arena
                        .nodes
                        .iter()
                        .filter(|n| n.active && n.kind == BossNodeKind::PieSlice)
                        .count() as i32;
                    armor += Fixed::from_int(slices * 4);
                }
                _ => {}
            },
            BossRole::DebtCollector => {
                if self.boss_arena.locked_ring_slot.is_some() {
                    armor += Fixed::from_int(6);
                }
            }
            BossRole::LegacyMonolith => {
                let shards = self
                    .boss_arena
                    .nodes
                    .iter()
                    .filter(|n| n.active && n.kind == BossNodeKind::DbShard)
                    .count() as i32;
                armor += Fixed::from_int(shards * 5);
            }
            _ => {}
        }
        armor
    }

    /// Count of live counterplay shell nodes actively fortifying boss `idx`
    /// (for physical armor-shell presentation with zero text tutorials).
    pub fn boss_mechanic_shell_stacks(&self, idx: usize) -> u8 {
        let Some(e) = self.enemies.get(idx) else {
            return 0;
        };
        if e.boss_role == BossRole::DebtCollector {
            return if self.boss_arena.locked_ring_slot.is_some() {
                2
            } else {
                0
            };
        }
        let node_kind = match (e.boss_role, e.kind) {
            (BossRole::Standard, EnemyId::MilkFrogKing) => BossNodeKind::FrogTotem,
            (BossRole::Standard, EnemyId::ScopeCreep) => BossNodeKind::StickyNote,
            (BossRole::Standard, EnemyId::Brood) => BossNodeKind::BugEgg,
            (BossRole::Standard, EnemyId::PieChartOverlord) => BossNodeKind::PieSlice,
            (BossRole::LegacyMonolith, _) => BossNodeKind::DbShard,
            _ => return 0,
        };
        self.boss_arena
            .nodes
            .iter()
            .filter(|n| n.active && n.kind == node_kind)
            .count()
            .min(u8::MAX as usize) as u8
    }

    pub(crate) fn boss_node_owner(&self, node: BossNodeKind) -> Option<usize> {
        self.enemies
            .iter()
            .position(|e| e.alive && e.hp > Fixed::ZERO && node.belongs_to(e.kind, e.boss_role))
    }

    pub(crate) fn sweep_caster(&self) -> Option<&Enemy> {
        let uid = self.boss_arena.laser_uid?;
        self.enemies.iter().find(|e| e.uid == uid && e.can_sweep())
    }

    // Pre-v11 saves followed the HUD boss, so even the stored origin may
    // have moved. The old sweeps had distinct speeds in Double Trouble.
    pub(super) fn adopt_legacy_sweep(&mut self) {
        if self.boss_arena.laser.active {
            let v = self.boss_arena.laser.angular_vel;
            let golem = v == Fixed::from_ratio(11, 10) || v == Fixed::from_ratio(7, 5);
            self.boss_arena.laser_uid = self
                .enemies
                .iter()
                .filter(|e| e.can_sweep())
                .min_by_key(|e| (e.kind == EnemyId::Golem) != golem)
                .map(|e| e.uid);
            self.boss_arena.laser.active = self.boss_arena.laser_uid.is_some();
        }
    }

    /// Gear-aware boss HP factor clamped strictly in `[0.95, 2.65]` so starter
    /// builds never feel spongy (~1.05..1.10x around 4 tiers) while stacked
    /// 6-ring endgame loadouts (T4 ring + 24 items + 2 sets -> ~2.49..2.65x)
    /// still play full 25–45s signature boss encounters.
    pub(crate) fn boss_gear_factor(&self) -> Fixed {
        let mut total_tiers = 0i32;
        for w in &self.weapons {
            total_tiers += i32::from(w.tier.max(1));
        }
        for m in self.middlewares.iter().flatten() {
            total_tiers += i32::from(m.tier.max(1));
        }
        let item_score = (self.items.len() as i32 / 2).min(20);
        let xform_score = self.transformations.count_ones() as i32 * 4;
        // Two-slope curve keeps early/modest loadouts punchy (~1.05x at 4 tiers, ~1.55x at
        // mid-tier 3-weapon builds) while scaling steeply into [2.45x, 2.65x] for full T4
        // 6-ring + 24-item + multi-set endgame builds.
        let score = total_tiers + item_score + xform_score;
        let pct = if score <= 24 {
            95 + score * 25 / 10
        } else {
            155 + (score - 24) * 45 / 10
        }
        .clamp(95, 265);
        Fixed::from_ratio(pct, 100)
    }

    /// Logical boss-fight bounding box `(x0, y0, w, h)`: full `1600x1000` arena
    /// in Classic mode, or the BossHall room interior in Tower mode.
    pub fn boss_arena_rect(&self) -> (Fixed, Fixed, Fixed, Fixed) {
        if self.tower.active {
            // The door can lock one tick before the navigation room changes.
            let cur = usize::from(
                self.tower
                    .active_combat_room
                    .unwrap_or(self.tower.current_room),
            )
            .min(usize::from(self.tower.room_count).saturating_sub(1));
            let room = if self.tower.rooms[cur].active {
                self.tower.rooms[cur]
            } else {
                self.tower.rooms[6]
            };
            if room.active {
                let t = super::tower::TOWER_TILE;
                let x0 = Fixed::from_int((i32::from(room.x0) + 1) * t);
                let y0 = Fixed::from_int((i32::from(room.y0) + 1) * t);
                let w = Fixed::from_int((i32::from(room.w).saturating_sub(2)).max(2) * t);
                let h = Fixed::from_int((i32::from(room.h).saturating_sub(2)).max(2) * t);
                return (x0, y0, w, h);
            }
        }
        (Fixed::ZERO, Fixed::ZERO, ARENA_W, ARENA_H)
    }

    /// A warning must land on the playable side of a locked door. Use the
    /// same inset as summons so a spawn cannot slide off its warning.
    pub(super) fn boss_target(&self, x: Fixed, y: Fixed) -> (Fixed, Fixed) {
        if self.tower.active {
            self.snap_spawn_to_tower_room(x, y)
        } else {
            (x.clamp(Fixed::ZERO, ARENA_W), y.clamp(Fixed::ZERO, ARENA_H))
        }
    }

    pub(crate) fn live_collector(&self) -> bool {
        self.enemies
            .iter()
            .any(|e| e.alive && e.boss_role == BossRole::DebtCollector)
    }

    fn live_chain_caster(&self) -> bool {
        self.enemies.iter().any(|e| {
            e.alive
                && matches!(
                    e.boss_role,
                    BossRole::DebtCollector | BossRole::NasdaqBehemoth
                )
        })
    }

    /// None outside an alarm. Zero means the collector is waiting for space.
    pub fn collector_eta(&self) -> Option<u8> {
        (!self.sandbox.active && self.debt.pct == 100 && !self.live_collector()).then(|| {
            (AUDIT_DELAY
                - self
                    .boss_arena
                    .collector_countdown
                    .clamp(Fixed::ZERO, AUDIT_DELAY))
            .ceil()
            .to_int() as u8
        })
    }

    /// Spawn the 100% Tech Debt Overflow Debt Collector boss right into the arena!
    pub fn spawn_debt_collector(&mut self) -> u32 {
        if self.enemies.len() >= MAX_ENEMIES || self.live_collector() {
            return 0;
        }
        let wave_scale = Fixed::from_int((self.wave.max(1) as i32 + 3) / 4).max(Fixed::ONE);
        let repeat_scale =
            Fixed::ONE + Fixed::from_ratio(55 * i32::from(self.debt.collectors_defeated), 100);
        let hp = (Fixed::from_int(2400) * wave_scale * repeat_scale)
            * super::stats::boss_hp_for_danger(self.config.danger)
            * self.boss_gear_factor()
            * self.protocol_boss_hp_mult();
        let radius = Fixed::from_int(56);
        let (sx, sy) = if self.tower.active {
            let Some(entry) = self.collector_entry(radius) else {
                // Leave the alarm pending, just like a full enemy pool.
                return 0;
            };
            entry
        } else {
            let (bw, bh) = self.world_bounds();
            let (px, py) = (self.player.x, self.player.y);
            let x = if px < bw * Fixed::HALF {
                (px + Fixed::from_int(220)).min(bw - Fixed::from_int(80))
            } else {
                (px - Fixed::from_int(220)).max(Fixed::from_int(80))
            };
            let y = py.clamp(Fixed::from_int(80), bh - Fixed::from_int(80));
            if self.tower.fits(x, y, radius, super::Mobility::Ground) {
                (x, y)
            } else if let Some(entry) = self.collector_entry(radius) {
                entry
            } else {
                return 0;
            }
        };
        let uid = self.next_uid;
        self.next_uid += 1;
        self.enemies.push(Enemy {
            uid,
            kind: EnemyId::Tyrant,
            x: sx,
            y: sy,
            vx: Fixed::ZERO,
            vy: Fixed::ZERO,
            kb_vx: Fixed::ZERO,
            kb_vy: Fixed::ZERO,
            hp,
            max_hp: hp,
            radius,
            facing: Fixed::ZERO,
            elite: true,
            state: AiState::Spawning,
            state_time: Fixed::ZERO,
            attack_cd: Fixed::from_int(1),
            hit_flash: Fixed::ZERO,
            burn: Fixed::ZERO,
            burn_dps: Fixed::ZERO,
            chill: Fixed::ZERO,
            anim: Fixed::ZERO,
            phase: 0,
            dash_x: Fixed::ZERO,
            dash_y: Fixed::ZERO,
            alive: true,
            boss_role: BossRole::DebtCollector,
            posture: Fixed::ZERO,
            stagger_timer: Fixed::ZERO,
            stagger_count: 0,
            dps_window: Fixed::ZERO,
            phase_invuln: Fixed::ZERO,
            charge_combo: 0,
            charge_total: 0,
            prop_ambush: false,
            burn_slot: super::NO_RING_SLOT,
        });
        let idx = self.enemies.len() - 1;
        self.spell_cd[idx] = Fixed::ZERO;
        self.boss_uid = Some(uid);
        self.debt.collector_active = true;
        self.boss_arena.collector_countdown = Fixed::ZERO;
        // Only breach the space the collector occupies. The larger visual
        // blast must not open the vault or trigger its security fight.
        let impact = if self.tower.active {
            radius
        } else {
            Fixed::from_int(120)
        };
        if self.tower.has_floor() {
            // The entire footprint lands simultaneously. Clear only the
            // ordinary panes accepted by collector_entry, even if one pane
            // would occlude another from a point blast at the centre.
            let (left, top) = super::TowerState::world_to_tile(sx - radius, sy - radius);
            let (right, bottom) = super::TowerState::world_to_tile(sx + radius, sy + radius);
            for row in top..=bottom {
                for col in left..=right {
                    if self.tower.tile(col, row) == super::TileKind::WallGlass {
                        self.tower.set_tile(col, row, super::TileKind::Floor);
                    }
                }
            }
        }
        self.hit_world_prop_opts(sx, sy, impact, Fixed::from_int(90), true, false);
        self.emit(SimEvent::Explosion {
            x: sx,
            y: sy,
            radius: Fixed::from_int(140),
            friendly: false,
        });
        self.emit(SimEvent::EnemySpawned {
            uid,
            kind: EnemyId::Tyrant,
            x: sx,
            y: sy,
        });
        self.emit(SimEvent::BossSpawned {
            kind: EnemyId::Tyrant,
        });
        self.emit(SimEvent::CollectorSpawned { uid, x: sx, y: sy });
        uid
    }

    /// Spawn the hidden 5F Nasdaq Bell Tower Boss (`Valuation Bubble Behemoth`).
    pub fn spawn_nasdaq_behemoth(&mut self, x: Fixed, y: Fixed) -> u32 {
        if self.enemies.len() >= MAX_ENEMIES {
            return 0;
        }
        let lap_mult =
            Fixed::ONE + Fixed::from_int(i32::from(self.tower.lap)) * Fixed::from_ratio(4, 5);
        let floor_mult = if self.tower.active {
            Fixed::from_ratio(145, 100)
        } else {
            Fixed::ONE
        };
        let hp = Fixed::from_int(16500)
            * floor_mult
            * lap_mult
            * super::stats::boss_hp_for_danger(self.config.danger)
            * self.boss_gear_factor()
            * self.protocol_boss_hp_mult();
        let uid = self.next_uid;
        self.next_uid += 1;
        self.enemies.push(Enemy {
            uid,
            kind: EnemyId::Tyrant,
            x,
            y,
            vx: Fixed::ZERO,
            vy: Fixed::ZERO,
            kb_vx: Fixed::ZERO,
            kb_vy: Fixed::ZERO,
            hp,
            max_hp: hp,
            radius: Fixed::from_int(58),
            facing: Fixed::ZERO,
            elite: true,
            state: AiState::Spawning,
            state_time: Fixed::ZERO,
            attack_cd: Fixed::from_int(1),
            hit_flash: Fixed::ZERO,
            burn: Fixed::ZERO,
            burn_dps: Fixed::ZERO,
            chill: Fixed::ZERO,
            anim: Fixed::ZERO,
            phase: 0,
            dash_x: Fixed::ZERO,
            dash_y: Fixed::ZERO,
            alive: true,
            boss_role: BossRole::NasdaqBehemoth,
            posture: Fixed::ZERO,
            stagger_timer: Fixed::ZERO,
            stagger_count: 0,
            dps_window: Fixed::ZERO,
            phase_invuln: Fixed::ZERO,
            charge_combo: 0,
            charge_total: 0,
            prop_ambush: false,
            burn_slot: super::NO_RING_SLOT,
        });
        let idx = self.enemies.len() - 1;
        self.spell_cd[idx] = Fixed::ZERO;
        self.boss_uid = Some(uid);
        self.boss_arena.board = BossCheckerboard {
            active: true,
            parity: 0,
            warn_timer: Fixed::from_ratio(11, 10),
            fire_flash: Fixed::ZERO,
        };
        self.emit(SimEvent::EnemySpawned {
            uid,
            kind: EnemyId::Tyrant,
            x,
            y,
        });
        self.emit(SimEvent::BossSpawned {
            kind: EnemyId::Tyrant,
        });
        uid
    }

    /// Spawn the hidden 404 Undefined Void True Secret Boss (`Undefined Behavior`).
    /// Shapeshifts every 6s across all regular boss forms and rips glitch rings below 25% HP!
    pub fn spawn_undefined_404(&mut self, x: Fixed, y: Fixed) -> u32 {
        if self.enemies.len() >= MAX_ENEMIES {
            return 0;
        }
        let lap_mult =
            Fixed::ONE + Fixed::from_int(i32::from(self.tower.lap)) * Fixed::from_ratio(4, 5);
        let floor_mult = if self.tower.active {
            Fixed::from_ratio(145, 100)
        } else {
            Fixed::ONE
        };
        let hp = Fixed::from_int(21000)
            * floor_mult
            * lap_mult
            * super::stats::boss_hp_for_danger(self.config.danger)
            * self.boss_gear_factor()
            * self.protocol_boss_hp_mult();
        let uid = self.next_uid;
        self.next_uid += 1;
        self.boss_arena.undefined_shift_idx = 0;
        self.enemies.push(Enemy {
            uid,
            kind: EnemyId::ProdOutage,
            x,
            y,
            vx: Fixed::ZERO,
            vy: Fixed::ZERO,
            kb_vx: Fixed::ZERO,
            kb_vy: Fixed::ZERO,
            hp,
            max_hp: hp,
            radius: Fixed::from_int(56),
            facing: Fixed::ZERO,
            elite: true,
            state: AiState::Spawning,
            state_time: Fixed::ZERO,
            attack_cd: Fixed::from_int(1),
            hit_flash: Fixed::ZERO,
            burn: Fixed::ZERO,
            burn_dps: Fixed::ZERO,
            chill: Fixed::ZERO,
            anim: Fixed::ZERO,
            phase: 0,
            dash_x: Fixed::ZERO,
            dash_y: Fixed::ZERO,
            alive: true,
            boss_role: BossRole::Undefined404,
            posture: Fixed::ZERO,
            stagger_timer: Fixed::ZERO,
            stagger_count: 0,
            dps_window: Fixed::ZERO,
            phase_invuln: Fixed::ZERO,
            charge_combo: 0,
            charge_total: 0,
            prop_ambush: false,
            burn_slot: super::NO_RING_SLOT,
        });
        let idx = self.enemies.len() - 1;
        self.spell_cd[idx] = Fixed::ZERO;
        self.boss_uid = Some(uid);
        self.boss_arena.gimmick_timer = Fixed::from_int(6);
        self.emit(SimEvent::EnemySpawned {
            uid,
            kind: EnemyId::ProdOutage,
            x,
            y,
        });
        self.emit(SimEvent::BossSpawned {
            kind: EnemyId::ProdOutage,
        });
        uid
    }

    /// Spawn the hidden B2 Core Prod Database Boss (`Legacy Monolith` / 祖传单体巨石).
    /// Deploys 3 linked DB Shard nodes granting monolithic armor and sweeps emerald Data Flood lasers.
    pub fn spawn_legacy_monolith(&mut self, x: Fixed, y: Fixed) -> u32 {
        if self.enemies.len() >= MAX_ENEMIES {
            return 0;
        }
        let lap_mult =
            Fixed::ONE + Fixed::from_int(i32::from(self.tower.lap)) * Fixed::from_ratio(4, 5);
        let floor_mult = if self.tower.active {
            Fixed::from_ratio(145, 100)
        } else {
            Fixed::ONE
        };
        let hp = Fixed::from_int(18500)
            * floor_mult
            * lap_mult
            * super::stats::boss_hp_for_danger(self.config.danger)
            * self.boss_gear_factor()
            * self.protocol_boss_hp_mult();
        let uid = self.next_uid;
        self.next_uid += 1;
        self.enemies.push(Enemy {
            uid,
            kind: EnemyId::Golem,
            x,
            y,
            vx: Fixed::ZERO,
            vy: Fixed::ZERO,
            kb_vx: Fixed::ZERO,
            kb_vy: Fixed::ZERO,
            hp,
            max_hp: hp,
            radius: Fixed::from_int(58),
            facing: Fixed::ZERO,
            elite: true,
            state: AiState::Spawning,
            state_time: Fixed::ZERO,
            attack_cd: Fixed::from_int(1),
            hit_flash: Fixed::ZERO,
            burn: Fixed::ZERO,
            burn_dps: Fixed::ZERO,
            chill: Fixed::ZERO,
            anim: Fixed::ZERO,
            phase: 0,
            dash_x: Fixed::ZERO,
            dash_y: Fixed::ZERO,
            alive: true,
            boss_role: BossRole::LegacyMonolith,
            posture: Fixed::ZERO,
            stagger_timer: Fixed::ZERO,
            stagger_count: 0,
            dps_window: Fixed::ZERO,
            phase_invuln: Fixed::ZERO,
            charge_combo: 0,
            charge_total: 0,
            prop_ambush: false,
            burn_slot: super::NO_RING_SLOT,
        });
        let idx = self.enemies.len() - 1;
        self.spell_cd[idx] = Fixed::ZERO;
        self.boss_uid = Some(uid);
        self.boss_arena.gimmick_timer = Fixed::from_int(5);
        self.spawn_db_shards(x, y, Fixed::ZERO);
        self.emit(SimEvent::EnemySpawned {
            uid,
            kind: EnemyId::Golem,
            x,
            y,
        });
        self.emit(SimEvent::BossSpawned {
            kind: EnemyId::Golem,
        });
        uid
    }

    fn spawn_db_shards(&mut self, cx: Fixed, cy: Fixed, angle_offset: Fixed) {
        let (rx0, ry0, rw, rh) = self.boss_arena_rect();
        let pad = Fixed::from_int(76);
        let shard_hp = Fixed::from_int(85)
            * (Fixed::ONE + Fixed::from_int(i32::from(self.tower.lap)) * Fixed::from_ratio(1, 2));
        for k in 0..3 {
            let a = angle_offset + Fixed::from_int(k * 2) * Fixed::PI / 3;
            let sx =
                (cx + Fixed::cos_rad(a) * Fixed::from_int(195)).clamp(rx0 + pad, rx0 + rw - pad);
            let sy =
                (cy + Fixed::sin_rad(a) * Fixed::from_int(145)).clamp(ry0 + pad, ry0 + rh - pad);
            self.spawn_boss_node(BossNode {
                active: true,
                kind: BossNodeKind::DbShard,
                x: sx,
                y: sy,
                radius: Fixed::from_int(24),
                hp: shard_hp,
                max_hp: shard_hp,
                timer: Fixed::ZERO,
                aux: Fixed::from_int(k),
            });
        }
    }

    // Starter builds should get a useful break with only one or two weapons.
    fn opening_boss(&self) -> bool {
        if self.tower.active {
            self.tower.floor == 1 && self.tower.lap == 0
        } else {
            self.wave <= 5
        }
    }

    fn pressure_rate(&self, idx: usize) -> Fixed {
        let e = &self.enemies[idx];
        let pct = if e.stagger_timer > Fixed::ZERO {
            OPEN_DPS_PCT
        } else if self.opening_boss() && e.boss_role == BossRole::Standard {
            10
        } else {
            BOSS_DPS_CAP_PCT
        };
        scaled(e.max_hp, pct, 100)
    }

    /// One and a half seconds of burst capacity. A volley and one heavy hit
    /// share the same budget. Overflow still hurts, especially on a shot that
    /// consumed a thermal or electrical charge, but never creates extra debt.
    fn guarded_damage(&mut self, idx: usize, damage: Fixed, relay: bool) -> Fixed {
        let cap = self.pressure_rate(idx) * 3 / 2;
        let e = &mut self.enemies[idx];
        let staggered = e.stagger_timer > Fixed::ZERO;
        let incoming = if staggered {
            scaled(damage, 8, 5)
        } else {
            damage
        };
        let room = (cap - e.dps_window).max(Fixed::ZERO);
        let full = room.min(incoming);
        e.dps_window = e.dps_window.min(cap) + full;
        let pierce = match (staggered, relay) {
            (false, false) => 4,
            (false, true) => 18,
            (true, false) => 8,
            (true, true) => 25,
        };
        let dealt = full + scaled(incoming - full, pierce, 100);
        if e.boss_role == BossRole::LegacyMonolith
            && !staggered
            && self
                .boss_arena
                .nodes
                .iter()
                .any(|n| n.active && n.kind == BossNodeKind::DbShard)
        {
            return scaled(dealt, 65, 100);
        }
        dealt
    }

    /// All damage respects phase and branch boundaries. Only scripted HP
    /// chunks bypass the sustained damage budget and armor.
    pub(super) fn apply_boss_damage_rules(
        &mut self,
        idx: usize,
        raw_dmg: Fixed,
        hit: BossHit,
    ) -> Fixed {
        if idx >= self.enemies.len() || !self.enemies[idx].alive || raw_dmg <= Fixed::ZERO {
            return Fixed::ZERO;
        }
        if !self.enemies[idx].guarded_boss() {
            return raw_dmg;
        }
        // Neither side can score a hit while the camera has control.
        if self.cinematic
            || self.enemies[idx].phase_invuln > Fixed::ZERO
            || self.enemies[idx].merge_frozen()
        {
            return Fixed::ZERO;
        }
        let max_hp = self.enemies[idx].max_hp.max(Fixed::ONE);
        let staggered = self.enemies[idx].stagger_timer > Fixed::ZERO;

        let (weakpoint, relay) = match hit {
            BossHit::Weapon { weakpoint, relay } => (weakpoint, relay),
            BossHit::Direct | BossHit::Objective => (false, false),
        };
        let mut eff = if matches!(hit, BossHit::Objective) {
            raw_dmg
        } else {
            self.guarded_damage(idx, raw_dmg, relay)
        };

        // Both branches stop at the P2 boundary, including on an overkill hit.
        let e = &self.enemies[idx];
        if e.merge_branch() && self.boss_arena.merge_split_done {
            eff = eff.min((e.hp - e.merge_floor()).max(Fixed::ZERO));
        }

        // Clamp overkill to the next asymmetric phase threshold so burst builds
        // never accidentally skip P2 or P3 transitions.
        let cur_phase = self.enemies[idx].phase;
        let gate_hp = boss_phase_threshold_hp(
            self.enemies[idx].boss_role,
            self.enemies[idx].kind,
            max_hp,
            cur_phase + 1,
        );
        if let Some(gate) = gate_hp
            && !(self.enemies[idx].merge_branch() && self.boss_arena.merge_split_done)
            && self.enemies[idx].hp > gate
            && self.enemies[idx].hp - eff <= gate
        {
            eff = (self.enemies[idx].hp - gate).max(Fixed::ZERO);
            let next_phase = cur_phase + 1;
            self.enemies[idx].phase = next_phase;
            self.enemies[idx].phase_invuln = BOSS_PHASE_INVULN;
            // Keep a little more of the first break for a starter loadout.
            let carry = if self.opening_boss() {
                Fixed::from_int(2)
            } else {
                BOSS_PHASE_INVULN
            };
            self.enemies[idx].stagger_timer = self.enemies[idx].stagger_timer.min(carry);
            self.boss_arena.pending_clear_bullets = true;
            let kind = self.enemies[idx].kind;
            self.emit(SimEvent::BossPhase {
                kind,
                phase: next_phase,
            });
            self.on_boss_phase_enter(idx, next_phase);
        }

        // Aimed hits and actual transfers open a punish window sooner.
        if !staggered && eff > Fixed::ZERO {
            let hp_pct = self.enemies[idx].damage_percent(eff);
            let base_gain = if relay {
                hp_pct * 5
            } else {
                hp_pct * Fixed::from_ratio(3, 5)
            };
            let gain = if weakpoint && self.boss_arena.weakpoint_cd <= Fixed::ZERO {
                self.boss_arena.weakpoint_cd = Fixed::from_ratio(7, 10);
                let (bx, by) = (self.enemies[idx].x, self.enemies[idx].y);
                self.emit(SimEvent::WeakpointHit { x: bx, y: by });
                (base_gain * 3).max(Fixed::from_int(10))
            } else if weakpoint {
                base_gain * Fixed::from_ratio(3, 2)
            } else {
                base_gain
            };
            self.add_boss_posture(idx, gain);
        }
        eff
    }

    pub(super) fn status_posture(&mut self, idx: usize, fresh: bool, damage: Fixed) {
        let first = self.opening_boss();
        let gain = if fresh {
            Fixed::from_int(if first { 10 } else { 7 })
        } else {
            let pct = self.enemies[idx].damage_percent(damage);
            if first { pct * 2 } else { pct / 2 }
        };
        self.add_boss_posture(idx, gain);
    }

    /// Add posture buildup to boss `idx` (handles repeat-stagger resistance and 100% BSOD trigger).
    pub fn add_boss_posture(&mut self, idx: usize, raw_gain: Fixed) {
        if idx >= self.enemies.len() || !self.enemies[idx].alive || raw_gain <= Fixed::ZERO {
            return;
        }
        if self.enemies[idx].stagger_timer > Fixed::ZERO {
            return;
        }
        let resist = Fixed::from_int(100)
            / Fixed::from_int(100 + i32::from(self.enemies[idx].stagger_count) * 15);
        self.enemies[idx].posture =
            (self.enemies[idx].posture + raw_gain * resist).min(Fixed::from_int(100));
        if self.enemies[idx].posture >= Fixed::from_int(100) {
            self.trigger_boss_stagger(idx, BOSS_STAGGER_DURATION);
        }
    }

    /// Add posture to the primary live boss (used by Just Dodge `+12%` & `kill -9`).
    pub(crate) fn add_live_boss_posture(&mut self, gain: Fixed) {
        if let Some(uid) = self.boss_uid
            && let Some(idx) = self.enemies.iter().position(|e| e.alive && e.uid == uid)
        {
            self.add_boss_posture(idx, gain);
        }
    }

    /// A break interrupts attacks and refreshes the burst window at 1.6x damage.
    pub fn trigger_boss_stagger(&mut self, idx: usize, duration: Fixed) {
        if idx >= self.enemies.len() || !self.enemies[idx].alive {
            return;
        }
        self.enemies[idx].posture = Fixed::ZERO;
        self.enemies[idx].stagger_timer = duration;
        self.enemies[idx].stagger_count = self.enemies[idx].stagger_count.saturating_add(1);
        self.enemies[idx].dps_window = Fixed::ZERO;
        self.enemies[idx].charge_combo = 0;
        self.enemies[idx].charge_total = 0;
        self.enemies[idx].state = AiState::Recover;
        self.enemies[idx].state_time = Fixed::ZERO;
        if self.boss_arena.laser_uid == Some(self.enemies[idx].uid) {
            self.boss_arena.laser.active = false;
            self.boss_arena.laser_uid = None;
        }
        if self.enemies[idx].boss_role == BossRole::Standard
            && self.enemies[idx].kind == EnemyId::MilkFrogKing
        {
            self.boss_arena.frog_inhale_timer = Fixed::ZERO;
            self.boss_arena.frog_inhale_total = Fixed::ZERO;
        }
        if self.enemies[idx].boss_role == BossRole::LegacyMonolith {
            self.boss_arena.sql_grid = SqlGridLock::default();
            self.boss_arena.step_tick_cd = Fixed::ZERO;
        }
        let (uid, x, y) = (
            self.enemies[idx].uid,
            self.enemies[idx].x,
            self.enemies[idx].y,
        );
        self.emit(SimEvent::BossStaggered { uid, x, y });
    }

    pub(crate) fn clear_enemy_bullets(&mut self) {
        let mut pi = 0;
        while pi < self.projectiles.len() {
            if !self.projectiles[pi].from_player {
                self.projectiles.swap_remove(pi);
            } else {
                pi += 1;
            }
        }
        self.boss_arena.pending_clear_bullets = false;
    }

    pub(super) fn spawn_boss_node(&mut self, node: BossNode) {
        if let Some(i) = self.boss_arena.nodes.iter().position(|n| !n.active) {
            let mut placed = self.claim_column(node);
            // A counter target has to remain reachable when a boss chooses
            // an offset that would put it in a shaft or a structural pier.
            let footprint = placed
                .radius
                .clamp(Fixed::from_int(10), Fixed::from_int(32));
            (placed.x, placed.y) = self.floor_drop(placed.x, placed.y, footprint);
            self.boss_arena.nodes[i] = placed;
        }
    }

    /// Saves through v7 can already be past the phase entry that sets
    /// up a counter. Adopt just the live nodes, without spawning anything
    /// or replaying phase rewards, damage, or the RNG draw.
    pub(super) fn adopt_legacy_encounter(&mut self) {
        for i in 0..MAX_BOSS_NODES {
            let mut node = self.boss_arena.nodes[i];
            if !node.active {
                continue;
            }
            if node.kind == BossNodeKind::GoldStickyNote && node.timer.is_zero() {
                node.timer = super::counter::FOLLOW;
            }
            self.boss_arena.nodes[i] = self.claim_column(node);
        }
        // The original twin could be defeated before its counterpart.
        // Let the normal end-of-tick gate retire or promote the survivor.
        if self
            .enemies
            .iter()
            .any(|e| e.alive && (e.boss_role == BossRole::MergeIncoming || e.merge_branch()))
        {
            self.boss_arena.merge_split_done = true;
        }
    }

    fn claim_column(&mut self, mut node: BossNode) -> BossNode {
        if self.tower.active
            && matches!(
                node.kind,
                BossNodeKind::StonePillar | BossNodeKind::SupportPillar
            )
        {
            // Transfer the existing column to the encounter at its actual centre.
            // Never leave a second, destructible collider under a solid support.
            let room = self
                .tower
                .active_combat_room
                .unwrap_or(self.tower.current_room);
            if let Some(prop) = self.world_props.props.iter_mut().find(|p| {
                p.room_id == room
                    && (p.active || p.hp <= Fixed::ZERO)
                    && p.kind == super::PropKind::StonePillar
                    && dist(p.x, p.y, node.x, node.y) < p.radius + node.radius
            }) {
                if prop.active {
                    prop.active = false;
                    node.x = prop.x;
                    node.y = prop.y;
                } else {
                    // Leave the broken footing readable. The four hall sockets
                    // have an empty reserve bay on the inside of each column.
                    let (cx, _) = self.tower.rooms[room as usize].center_world();
                    node.x = prop.x + Fixed::from_int(if prop.x < cx { 96 } else { -96 });
                    node.y = prop.y;
                }
            }
        }
        node
    }

    /// The telegraph and the damage ray must agree on all cover in the room.
    pub fn laser_cover(&self) -> impl Iterator<Item = (Fixed, Fixed, Fixed)> + '_ {
        let room = self
            .tower
            .active_combat_room
            .unwrap_or(self.tower.current_room);
        let props = self.world_props.props.iter().filter(move |p| {
            p.active
                && p.kind == super::PropKind::StonePillar
                && (!self.tower.active || p.room_id == room)
        });
        self.boss_arena
            .nodes
            .iter()
            .filter(|n| n.active && n.kind == BossNodeKind::StonePillar)
            .map(|n| (n.x, n.y, n.radius))
            .chain(props.map(|p| (p.x, p.y, p.radius)))
    }

    /// Called when a boss enters Phase 2 (`phase == 1`) or Phase 3 (`phase == 2`) to
    /// clear hugging pressure and set up its signature arena props immediately!
    pub(crate) fn on_boss_phase_enter(&mut self, idx: usize, phase: u8) {
        if idx >= self.enemies.len() {
            return;
        }
        let kind = self.enemies[idx].kind;
        let role = self.enemies[idx].boss_role;
        let (bx, by, br) = (
            self.enemies[idx].x,
            self.enemies[idx].y,
            self.enemies[idx].radius,
        );
        // Gently push back a player hugging the Boss on phase transitions so the new
        // phase pattern reads cleanly without unavoidable face-hug trap hits.
        let push_range = br + self.player.radius + Fixed::from_int(44);
        let dp = dist(bx, by, self.player.x, self.player.y);
        if dp < push_range {
            let (ux, uy) = if dp > Fixed::from_ratio(1, 4) {
                ((self.player.x - bx) / dp, (self.player.y - by) / dp)
            } else {
                (Fixed::ONE, Fixed::ZERO)
            };
            let push = (push_range - dp).min(Fixed::from_int(42));
            let (bw, bh) = self.world_bounds();
            let pr = self.player.radius;
            let mob = self.mobility();
            let (ox, oy) = (self.player.x, self.player.y);
            let tx = (ox + ux * push).clamp(pr, bw - pr);
            let ty = (oy + uy * push).clamp(pr, bh - pr);
            if self.tower.shot_path_clear(ox, oy, tx, ty) && self.tower.fits(tx, ty, pr, mob) {
                self.player.x = tx;
                self.player.y = ty;
            } else if self.tower.shot_path_clear(ox, oy, tx, oy) && self.tower.fits(tx, oy, pr, mob)
            {
                self.player.x = tx;
            } else if self.tower.shot_path_clear(ox, oy, ox, ty) && self.tower.fits(ox, ty, pr, mob)
            {
                self.player.y = ty;
            }
        }

        let (rx0, ry0, rw, rh) = self.boss_arena_rect();
        let (rcx, rcy) = (rx0 + rw * Fixed::HALF, ry0 + rh * Fixed::HALF);
        let pad = Fixed::from_int(72);

        if role == BossRole::DebtCollector {
            self.spawn_bill_drone(bx, by);
            return;
        }
        if role == BossRole::NasdaqBehemoth {
            self.spawn_bill_drone(bx, by);
            if phase == 1 {
                // Margin Call (杠杆爆仓潮): fire a 3-way Interest Chain volley!
                self.fire_interest_chains(idx);
            } else if phase >= 2 {
                // Bell Liquidation (敲钟终极清算): drop PayRaisePack + AuditStamp burst!
                self.spawn_boss_node(BossNode {
                    active: true,
                    kind: BossNodeKind::PayRaisePack,
                    x: rcx,
                    y: rcy,
                    radius: Fixed::from_int(26),
                    hp: Fixed::ONE,
                    max_hp: Fixed::ONE,
                    timer: Fixed::from_int(10),
                    aux: Fixed::ZERO,
                });
                let (px, py) = (self.player.x, self.player.y);
                self.stamp_hazard(px, py, Fixed::from_int(20), SkyKind::AuditStamp);
            }
            return;
        }
        if role == BossRole::LegacyMonolith {
            if phase == 1 {
                // Data Flood (核心数据死光): fire 3-lane orthogonal SQL Table-Lock grid immediately!
                self.trigger_sql_grid_lock(1, false);
            } else if phase >= 2 {
                // Core Collapse (主库级联崩溃): re-deploy shards if cleared + alternating H+V SQL cross-lock!
                let active_shards = self
                    .boss_arena
                    .nodes
                    .iter()
                    .filter(|n| n.active && n.kind == BossNodeKind::DbShard)
                    .count();
                if active_shards == 0 {
                    self.spawn_db_shards(bx, by, Fixed::from_ratio(1, 2));
                }
                self.emit(SimEvent::Explosion {
                    x: bx,
                    y: by,
                    radius: Fixed::from_int(145),
                    friendly: false,
                });
                self.trigger_sql_grid_lock(2, true);
            }
            return;
        }
        if role == BossRole::Undefined404 {
            if phase == 1 {
                // Null Cascade (空指针雪崩): immediate glitch morph + 2 CodeBlock stamps!
                self.morph_undefined_404(idx);
                let (px, py) = (self.player.x, self.player.y);
                self.stamp_hazard(px, py, Fixed::from_int(18), SkyKind::CodeBlock);
            } else if phase >= 2 {
                // Segfault Void (段错误虚空): immediate glitch safe zone + 3-stamp void ring!
                self.trigger_404_void_storm(rx0, ry0, rw, rh, pad);
            }
            return;
        }
        if role != BossRole::Standard {
            return;
        }

        match (kind, phase) {
            (EnemyId::TheDeadline, 1) => {
                // Spawn 3 Red Alarm Clock nodes around the arena; smashing all 3 staggers Boss!
                self.spawn_deadline_alarms(rcx, rcy, rx0, ry0, rw, rh, pad);
            }
            (EnemyId::TheDeadline, 2) => {
                // All-Nighter (全员通宵): refresh alarms if none live & accelerate sweep cadence!
                let has_alarm = self
                    .boss_arena
                    .nodes
                    .iter()
                    .any(|n| n.active && n.kind == BossNodeKind::AlarmNode);
                if !has_alarm {
                    self.spawn_deadline_alarms(rcx, rcy, rx0, ry0, rw, rh, pad);
                }
                self.boss_arena.gimmick_timer =
                    self.boss_arena.gimmick_timer.min(Fixed::from_int(2));
            }
            (EnemyId::Butcher, 1) => {
                // Erect 4 3D office support pillars for Butcher's 3-hit Pillar Rampage!
                let offsets = [(-200, -140), (200, -140), (-200, 140), (200, 140)];
                for (ox, oy) in offsets {
                    self.spawn_boss_node(BossNode {
                        active: true,
                        kind: BossNodeKind::SupportPillar,
                        x: (rcx + Fixed::from_int(ox)).clamp(rx0 + pad, rx0 + rw - pad),
                        y: (rcy + Fixed::from_int(oy)).clamp(ry0 + pad, ry0 + rh - pad),
                        radius: Fixed::from_int(30),
                        hp: Fixed::from_int(999),
                        max_hp: Fixed::from_int(999),
                        timer: Fixed::ZERO,
                        aux: Fixed::ZERO,
                    });
                }
                self.enemies[idx].attack_cd =
                    self.enemies[idx].attack_cd.min(Fixed::from_ratio(3, 5));
            }
            (EnemyId::Brood, 1) => {
                // Coupling Beam (耦合死锁线): ensure eggs appear promptly once P2 starts.
                let has_egg = self
                    .boss_arena
                    .nodes
                    .iter()
                    .any(|n| n.active && n.kind == BossNodeKind::BugEgg);
                if !has_egg {
                    self.boss_arena.gimmick_timer =
                        self.boss_arena.gimmick_timer.min(Fixed::from_ratio(1, 2));
                }
            }
            (EnemyId::ScopeCreep, 1) => {
                // Drop a glowing Golden P0 Urgent Sticky Note!
                self.spawn_gold_sticky_note(bx, by, rx0, ry0, rw, rh, pad);
                self.boss_arena.gold_note_cd = Fixed::from_int(11);
            }
            (EnemyId::ScopeCreep, 2) => {
                // Scope Bloat (需求膨胀潮): burst 3 StickyNotes along player flanks / inner perimeter
                // to squeeze clean walking lanes + shockwave!
                self.emit(SimEvent::Explosion {
                    x: bx,
                    y: by,
                    radius: Fixed::from_int(130),
                    friendly: false,
                });
                for _ in 0..3 {
                    self.spawn_scope_sticky_note(bx, by, 2);
                }
            }
            (EnemyId::TheBurnout, 1) => {
                // Spawn Cryo Cooler counterplay object!
                let cx = (rcx + Fixed::from_int(180)).clamp(rx0 + pad, rx0 + rw - pad);
                let cy = rcy;
                self.spawn_boss_node(BossNode {
                    active: true,
                    kind: BossNodeKind::CryoCooler,
                    x: cx,
                    y: cy,
                    radius: Fixed::from_int(24),
                    hp: Fixed::from_int(60),
                    max_hp: Fixed::from_int(60),
                    timer: Fixed::ZERO,
                    aux: Fixed::ZERO,
                });
            }
            (EnemyId::TheBurnout, 2) => {
                // Thermal Runaway (热失控爆炎): heat spike + flare shockwave + ensure CryoCooler!
                self.boss_arena.heat_pct =
                    (self.boss_arena.heat_pct + Fixed::from_int(20)).min(Fixed::from_int(90));
                self.emit(SimEvent::Explosion {
                    x: bx,
                    y: by,
                    radius: Fixed::from_int(140),
                    friendly: false,
                });
                if !self
                    .boss_arena
                    .nodes
                    .iter()
                    .any(|n| n.active && n.kind == BossNodeKind::CryoCooler)
                {
                    let cx = (rcx - Fixed::from_int(170)).clamp(rx0 + pad, rx0 + rw - pad);
                    self.spawn_boss_node(BossNode {
                        active: true,
                        kind: BossNodeKind::CryoCooler,
                        x: cx,
                        y: rcy,
                        radius: Fixed::from_int(24),
                        hp: Fixed::from_int(60),
                        max_hp: Fixed::from_int(60),
                        timer: Fixed::ZERO,
                        aux: Fixed::ZERO,
                    });
                }
            }
            (EnemyId::MergeHell, 1) if !self.boss_arena.merge_split_done => {
                // Split into HEAD (red) + incoming (blue) twin!
                if self.enemies.len() < MAX_ENEMIES {
                    self.boss_arena.merge_split_done = true;
                    self.spawn_merge_incoming_twin(bx, by);
                }
            }
            (EnemyId::Golem, 1) => {
                // Ensure 3 Stone Pillars exist and charge the 360° Core Meltdown laser!
                let existing = self
                    .boss_arena
                    .nodes
                    .iter()
                    .filter(|n| n.active && n.kind == BossNodeKind::StonePillar)
                    .count();
                if existing < 3 {
                    self.spawn_golem_boulders(bx, by);
                }
                self.start_golem_laser(idx);
            }
            (EnemyId::Golem, 2) => {
                // Shatter Quake (碎石震爆): start 1.10s pre-telegraphed red fracture warning
                // on existing StonePillars before shattering them into radial shockwaves &
                // dropping fresh StonePillar cover in rotated spots!
                self.start_pillar_shatter_warn(bx, by);
            }
            (EnemyId::ProdOutage, 1) => {
                // Server Rollback (着火机柜回滚): retire already-repaired racks so P2 never
                // enters a permanent unfixable blackout!
                self.clear_repaired_racks();
                let unfixed = self.unfixed_server_racks();
                if unfixed == 0 {
                    self.spawn_server_racks();
                }
                self.boss_arena.blackout = true;
            }
            (EnemyId::ProdOutage, 2) => {
                // Cascade Meltdown (雪崩级联故障): re-ignite blackout racks with a clean
                // outage shockwave (no legacy purple concentric BossRing circles!).
                self.clear_repaired_racks();
                if self.unfixed_server_racks() == 0 {
                    self.spawn_server_racks();
                }
                self.boss_arena.blackout = true;
                self.emit(SimEvent::Explosion {
                    x: bx,
                    y: by,
                    radius: Fixed::from_int(150),
                    friendly: false,
                });
                self.emit(SimEvent::BossAccent {
                    kind: EnemyId::ProdOutage,
                });
            }
            (EnemyId::Tyrant, 1) => {
                self.open_approval();
                // Activate 4x3 KPI Judgment Checkerboard!
                self.boss_arena.board = BossCheckerboard {
                    active: true,
                    parity: 0,
                    warn_timer: Fixed::from_ratio(11, 10),
                    fire_flash: Fixed::ZERO,
                };
            }
            (EnemyId::Tyrant, 2) => {
                // Final Verdict: disable checkerboard, drop a Pay Raise Pack,
                // and summon 2 purple voxel phantoms of bosses defeated this run!
                self.boss_arena.board.active = false;
                self.spawn_boss_node(BossNode {
                    active: true,
                    kind: BossNodeKind::PayRaisePack,
                    x: rcx,
                    y: rcy,
                    radius: Fixed::from_int(26),
                    hp: Fixed::ONE,
                    max_hp: Fixed::ONE,
                    timer: Fixed::from_int(10),
                    aux: Fixed::ZERO,
                });
                let candidates: [(u16, EnemyId); 11] = [
                    (0, EnemyId::TheDeadline),
                    (1, EnemyId::Butcher),
                    (2, EnemyId::ScopeCreep),
                    (3, EnemyId::Brood),
                    (4, EnemyId::TheBurnout),
                    (5, EnemyId::MergeHell),
                    (6, EnemyId::Golem),
                    (7, EnemyId::ProdOutage),
                    (13, EnemyId::KunIdol),
                    (14, EnemyId::MilkFrogKing),
                    (15, EnemyId::PieChartOverlord),
                ];
                let mut picked = [EnemyId::TheDeadline, EnemyId::Golem];
                let mut pn = 0usize;
                for &(bit, cand) in &candidates {
                    if (self.boss_arena.defeated_mask & (1u16 << bit)) != 0 && pn < 2 {
                        picked[pn] = cand;
                        pn += 1;
                    }
                }
                let offsets = [-150i32, 150i32];
                for (k, &pkind) in picked.iter().enumerate() {
                    let px = (rcx + Fixed::from_int(offsets[k])).clamp(rx0 + pad, rx0 + rw - pad);
                    self.spawn_boss_phantom(pkind, px, rcy);
                }
            }
            (EnemyId::KunIdol, 1) => {
                // Phase 2: launch orbiting Golden Basketball for Dunk-Counterplay!
                self.spawn_golden_ball(bx, by, Fixed::ZERO);
            }
            (EnemyId::KunIdol, 2) => {
                // Phase 3 (2.5 Encore): twin orbiting Golden Basketballs + court shockwave!
                self.spawn_golden_ball(bx, by, Fixed::ZERO);
                self.spawn_golden_ball(bx, by, Fixed::PI);
                self.emit(SimEvent::Explosion {
                    x: bx,
                    y: by,
                    radius: Fixed::from_int(135),
                    friendly: false,
                });
            }
            (EnemyId::MilkFrogKing, 1) => {
                // Phase 2: erect 3 Golden Frog Resonance Totems linked to the King!
                self.spawn_frog_totems(rcx, rcy, rx0, ry0, rw, rh, pad);
            }
            (EnemyId::MilkFrogKing, 2) => {
                // Phase 3: refresh Frog Totems if shattered + roaring Belly-Laugh shockwave!
                let live_totems = self
                    .boss_arena
                    .nodes
                    .iter()
                    .filter(|n| n.active && n.kind == BossNodeKind::FrogTotem)
                    .count();
                if live_totems == 0 {
                    self.spawn_frog_totems(rcx, rcy, rx0, ry0, rw, rh, pad);
                }
                let dmg = self.enemy_damage(&self.enemies[idx]);
                self.add_hazard(Hazard {
                    x: bx,
                    y: by,
                    radius: Fixed::from_int(180),
                    delay: Fixed::from_ratio(7, 10),
                    total: Fixed::from_ratio(7, 10),
                    damage: dmg * Fixed::from_ratio(2, 3),
                    kind: HazardKind::Laugh,
                    sky: None,
                    palm: false,
                    prop_ambush: false,
                });
                self.emit_frog_totem_echoes(dmg);
            }
            (EnemyId::PieChartOverlord, 1) => {
                // Phase 2 (KPI Squeeze / 硬挤绩效线): ratchet Cyan safe sector down to 70°
                // (Gold 125°, Magenta Danger 165°) and pitch 2 shootable PieSlices!
                self.boss_arena.pie.active = true;
                self.boss_arena.pie.safe_span_deg = Fixed::from_int(70);
                self.boss_arena.pie.gold_span_deg = Fixed::from_int(125);
                self.spawn_pie_slices(bx, by, 2, rx0, ry0, rw, rh, pad);
                self.emit(SimEvent::BossPieCue { ratchet: true });
            }
            (EnemyId::PieChartOverlord, 2) => {
                // Phase 3 (All-Hands Sync / 画饼翻红): squeeze safe corridor to 55°
                // (Gold 120°, Magenta Danger 185°) + pitch 3 PieSlices!
                self.boss_arena.pie.active = true;
                self.boss_arena.pie.safe_span_deg = Fixed::from_int(55);
                self.boss_arena.pie.gold_span_deg = Fixed::from_int(120);
                self.spawn_pie_slices(bx, by, 3, rx0, ry0, rw, rh, pad);
                self.emit(SimEvent::BossPieCue { ratchet: true });
                self.emit(SimEvent::Explosion {
                    x: bx,
                    y: by,
                    radius: Fixed::from_int(145),
                    friendly: false,
                });
            }
            _ => {}
        }
    }

    fn spawn_merge_incoming_twin(&mut self, bx: Fixed, by: Fixed) {
        if self.enemies.len() >= MAX_ENEMIES {
            return;
        }
        let hp = Fixed::from_int(3200) * super::stats::boss_hp_for_danger(self.config.danger);
        let uid = self.next_uid;
        self.next_uid += 1;
        let (rx0, _, rw, _) = self.boss_arena_rect();
        let tx = (bx + Fixed::from_int(140))
            .clamp(rx0 + Fixed::from_int(60), rx0 + rw - Fixed::from_int(60));
        self.enemies.push(Enemy {
            uid,
            kind: EnemyId::MergeHell,
            x: tx,
            y: by,
            vx: Fixed::ZERO,
            vy: Fixed::ZERO,
            kb_vx: Fixed::ZERO,
            kb_vy: Fixed::ZERO,
            hp,
            max_hp: hp,
            radius: Fixed::from_int(44),
            facing: Fixed::ZERO,
            elite: true,
            state: AiState::Chase,
            state_time: Fixed::ZERO,
            attack_cd: Fixed::from_int(1),
            hit_flash: Fixed::ZERO,
            burn: Fixed::ZERO,
            burn_dps: Fixed::ZERO,
            chill: Fixed::ZERO,
            anim: Fixed::ZERO,
            phase: 1,
            dash_x: Fixed::ZERO,
            dash_y: Fixed::ZERO,
            alive: true,
            boss_role: BossRole::MergeIncoming,
            posture: Fixed::ZERO,
            stagger_timer: Fixed::ZERO,
            stagger_count: 0,
            dps_window: Fixed::ZERO,
            phase_invuln: Fixed::from_ratio(1, 2),
            charge_combo: 0,
            charge_total: 0,
            prop_ambush: false,
            burn_slot: super::NO_RING_SLOT,
        });
        let idx = self.enemies.len() - 1;
        self.spell_cd[idx] = Fixed::from_int(2);
    }

    /// Spawn a purple voxel defeated-boss phantom for Tyrant Phase 3 (Final Verdict).
    fn spawn_boss_phantom(&mut self, kind: EnemyId, x: Fixed, y: Fixed) {
        if self.enemies.len() >= MAX_ENEMIES {
            return;
        }
        let hp = Fixed::from_int(420) * super::stats::mob_hp_for_danger(self.config.danger);
        let (sx, sy) = self.snap_spawn_to_tower_room(x, y);
        let uid = self.next_uid;
        self.next_uid += 1;
        self.enemies.push(Enemy {
            uid,
            kind,
            x: sx,
            y: sy,
            vx: Fixed::ZERO,
            vy: Fixed::ZERO,
            kb_vx: Fixed::ZERO,
            kb_vy: Fixed::ZERO,
            hp,
            max_hp: hp,
            radius: Fixed::from_int(38),
            facing: Fixed::ZERO,
            elite: true,
            state: AiState::Chase,
            state_time: Fixed::ZERO,
            attack_cd: Fixed::from_ratio(3, 2),
            hit_flash: Fixed::ZERO,
            burn: Fixed::ZERO,
            burn_dps: Fixed::ZERO,
            chill: Fixed::ZERO,
            anim: Fixed::ZERO,
            phase: 1,
            dash_x: Fixed::ZERO,
            dash_y: Fixed::ZERO,
            alive: true,
            boss_role: BossRole::Phantom,
            posture: Fixed::ZERO,
            stagger_timer: Fixed::ZERO,
            stagger_count: 0,
            dps_window: Fixed::ZERO,
            phase_invuln: Fixed::ZERO,
            charge_combo: 0,
            charge_total: 0,
            prop_ambush: false,
            burn_slot: super::NO_RING_SLOT,
        });
        let idx = self.enemies.len() - 1;
        self.spell_cd[idx] = Fixed::from_int(2);
    }

    /// True while the player stands inside any active green `ApprovalZone` (grants
    /// immunity to TheDeadline Gantt sweep lasers and Slam/BossRing hazards!).
    pub fn player_in_approval_zone(&self) -> bool {
        let (px, py) = (self.player.x, self.player.y);
        self.boss_arena.nodes.iter().any(|n| {
            n.active && n.kind == BossNodeKind::ApprovalZone && dist(px, py, n.x, n.y) <= n.radius
        })
    }

    /// True while the player stands inside ANY active ScopeCreep `StickyNote`'s amber
    /// sticky tar perimeter aura (`STICKY_PATCH_RADIUS = 72u`), slowing walk speed by `-28%`.
    pub fn player_in_sticky_patch(&self) -> bool {
        let (px, py) = (self.player.x, self.player.y);
        self.boss_arena.nodes.iter().any(|n| {
            n.active
                && n.kind == BossNodeKind::StickyNote
                && dist(px, py, n.x, n.y) <= STICKY_PATCH_RADIUS
        })
    }

    /// Active standard `MilkFrogKing` currently performing or eligible for vacuum inhale.
    pub fn frog_inhale_caster(&self) -> Option<&Enemy> {
        self.enemies.iter().find(|e| {
            e.alive
                && e.hp > Fixed::ZERO
                && e.boss_role == BossRole::Standard
                && e.kind == EnemyId::MilkFrogKing
                && e.stagger_timer <= Fixed::ZERO
        })
    }

    /// True while `MilkFrogKing` is actively inflating its cheeks and pulling the player inward.
    pub fn frog_inhale_active(&self) -> bool {
        self.boss_arena.frog_inhale_timer > Fixed::ZERO && self.frog_inhale_caster().is_some()
    }

    /// Normalized cheek-inflation progress in `[0, 1]` while `frog_inhale_active()` is true.
    pub fn frog_inhale_progress(&self) -> Fixed {
        let total = self.boss_arena.frog_inhale_total;
        if self.boss_arena.frog_inhale_timer <= Fixed::ZERO || total <= Fixed::ZERO {
            return Fixed::ZERO;
        }
        ((total - self.boss_arena.frog_inhale_timer) / total).clamp(Fixed::ZERO, Fixed::ONE)
    }

    /// True when `TheBurnout` arena heat has crossed the `65%` white-hot furnace threshold.
    pub fn burnout_overheated(&self) -> bool {
        self.boss_arena.heat_pct >= Fixed::from_int(65)
    }

    /// True when hero should visibly billow orange-red heat smoke (`heat_pct >= 35%` outside `CoolZone`).
    pub fn player_overheating(&self) -> bool {
        self.boss_arena.heat_pct >= Fixed::from_int(35) && !self.boss_arena.player_in_cool_zone
    }

    /// Begin `MilkFrogKing`'s `1.15s` cheek-inflate vacuum inhale if a live unstaggered King exists.
    pub(crate) fn start_frog_inhale(&mut self) {
        let Some(fi) = self.enemies.iter().position(|e| {
            e.alive
                && e.hp > Fixed::ZERO
                && e.boss_role == BossRole::Standard
                && e.kind == EnemyId::MilkFrogKing
                && e.stagger_timer <= Fixed::ZERO
        }) else {
            return;
        };
        self.start_frog_inhale_for(fi);
    }

    pub(crate) fn start_frog_inhale_for(&mut self, fi: usize) {
        if fi >= self.enemies.len()
            || !self.enemies[fi].alive
            || self.enemies[fi].stagger_timer > Fixed::ZERO
            || self.boss_arena.frog_inhale_timer > Fixed::ZERO
        {
            return;
        }
        self.boss_arena.frog_inhale_total = FROG_INHALE_DURATION;
        self.boss_arena.frog_inhale_timer = FROG_INHALE_DURATION;
        self.enemies[fi].state = AiState::Idle;
        self.enemies[fi].state_time = Fixed::ZERO;
        self.enemies[fi].vx = Fixed::ZERO;
        self.enemies[fi].vy = Fixed::ZERO;
        self.enemies[fi].charge_combo = 0;
        self.enemies[fi].charge_total = 0;
        self.emit(SimEvent::BossAccent {
            kind: EnemyId::MilkFrogKing,
        });
    }

    /// Every active `FrogTotem` emits a concentric 6-shot golden sonic echo ring when the King laughs!
    pub(crate) fn emit_frog_totem_echoes(&mut self, boss_dmg: Fixed) {
        let echo_dmg = boss_dmg * Fixed::from_ratio(2, 5);
        let step = Fixed::PI / 3; // 60° × 6 shots
        for ni in 0..MAX_BOSS_NODES {
            let n = self.boss_arena.nodes[ni];
            if !n.active || n.kind != BossNodeKind::FrogTotem {
                continue;
            }
            let base = n.aux * Fixed::from_ratio(1, 2);
            for k in 0..6i32 {
                self.spawn_enemy_delayed_shot(
                    n.x,
                    n.y,
                    base + step * Fixed::from_int(k),
                    Fixed::from_int(215),
                    echo_dmg,
                    ProjStyle::Ring,
                    Fixed::from_ratio(4, 25), // 0.16s echo ripple
                    Fixed::ZERO,
                );
            }
            self.emit(SimEvent::Explosion {
                x: n.x,
                y: n.y,
                radius: Fixed::from_int(54),
                friendly: false,
            });
        }
    }

    /// Erupt out of cheek-inflate inhale into 2–3 staggered expanding golden sonic rings
    /// (each carrying an unmistakable ~55°–60° safe corridor rotated per ring) + local
    /// `HazardKind::Laugh` shockwave + P2/P3 `FrogTotem` resonance echoes!
    pub(crate) fn erupt_frog_sonic_laugh(&mut self, fi: usize) {
        if fi >= self.enemies.len() || !self.enemies[fi].alive {
            return;
        }
        let (fx, fy, phase) = (
            self.enemies[fi].x,
            self.enemies[fi].y,
            self.enemies[fi].phase,
        );
        let dmg = self.enemy_damage(&self.enemies[fi]);
        self.enemies[fi].state = AiState::Laugh;
        self.enemies[fi].state_time = Fixed::ZERO;
        self.enemies[fi].vx = Fixed::ZERO;
        self.enemies[fi].vy = Fixed::ZERO;
        self.enemies[fi].attack_cd = Fixed::from_ratio(24, 10);

        self.emit(SimEvent::BossAccent {
            kind: EnemyId::MilkFrogKing,
        });
        self.emit(SimEvent::Explosion {
            x: fx,
            y: fy,
            radius: Fixed::from_int(165),
            friendly: false,
        });
        self.add_hazard(Hazard {
            x: fx,
            y: fy,
            radius: Fixed::from_int(155),
            delay: Fixed::from_ratio(9, 20), // 0.45s crisp close-range laugh blast
            total: Fixed::from_ratio(9, 20),
            damage: dmg * Fixed::from_ratio(3, 4),
            kind: HazardKind::Laugh,
            sky: None,
            palm: false,
            prop_ambush: false,
        });

        // 2 staggered gapped sonic rings in P1, 3 in P2/P3.
        // 18 slots (20° step) with slots 0 and 1 omitted around `gap_angle` creates an exact
        // 60° center-to-center (~55° physical edge-to-edge) safe corridor rotated per ring!
        const SLOTS: i32 = 18;
        let tau = Fixed::PI * 2;
        let step = tau / Fixed::from_int(SLOTS);
        let aim = Fixed::atan2(self.player.y - fy, self.player.x - fx);
        let rot = super::deg_to_rad(Fixed::from_int(55));
        let rings = if phase >= 1 { 3i32 } else { 2i32 };
        let ring_dmg = dmg * Fixed::HALF;
        for r in 0..rings {
            let gap_angle = match r {
                0 => aim,
                1 => aim + rot,
                _ => aim - rot,
            };
            let base = gap_angle - step * Fixed::HALF;
            let delay = Fixed::from_ratio(r * 7, 25); // 0.00s, 0.28s, 0.56s
            let speed = Fixed::from_int(255 + r * 10);
            for s in 2..SLOTS {
                let a = base + step * Fixed::from_int(s);
                self.spawn_enemy_delayed_shot(
                    fx,
                    fy,
                    a,
                    speed,
                    ring_dmg,
                    ProjStyle::Ring,
                    delay,
                    Fixed::ZERO,
                );
            }
        }
        self.emit(SimEvent::EnemyShot { x: fx, y: fy });
        self.emit_frog_totem_echoes(dmg);
    }

    /// Plant a floor-colonizing `StickyNote` for `ScopeCreep` (capped at 7 live notes so
    /// `GoldStickyNote` and co-boss counterplay always retain free node slots).
    /// In P3 (`Scope Bloat`), notes anchor closer to the room's inner perimeter / player flanks.
    pub(crate) fn spawn_scope_sticky_note(&mut self, bx: Fixed, by: Fixed, phase: u8) {
        let live_notes = self
            .boss_arena
            .nodes
            .iter()
            .filter(|n| n.active && n.kind == BossNodeKind::StickyNote)
            .count();
        if live_notes >= 7 {
            return;
        }
        let (rx0, ry0, rw, rh) = self.boss_arena_rect();
        let pad = Fixed::from_int(72);
        let (nx, ny) = if phase >= 2 {
            // P3 Scope Bloat: colonize inner perimeter & player flanking corridors!
            let (px, py) = (self.player.x, self.player.y);
            let slot = (live_notes as i32 + self.rng.below(4) as i32) & 3;
            let (ox, oy) = match slot {
                0 => (Fixed::from_int(145), Fixed::from_int(-85)),
                1 => (Fixed::from_int(-145), Fixed::from_int(85)),
                2 => (Fixed::from_int(95), Fixed::from_int(120)),
                _ => (Fixed::from_int(-95), Fixed::from_int(-120)),
            };
            let flank_x = (px + ox).clamp(rx0 + pad, rx0 + rw - pad);
            let flank_y = (py + oy).clamp(ry0 + pad, ry0 + rh - pad);
            (flank_x, flank_y)
        } else {
            let x = (bx + self.rng.range(Fixed::from_int(-180), Fixed::from_int(180)))
                .clamp(rx0 + pad, rx0 + rw - pad);
            let y = (by + self.rng.range(Fixed::from_int(-140), Fixed::from_int(140)))
                .clamp(ry0 + pad, ry0 + rh - pad);
            (x, y)
        };
        self.spawn_boss_node(BossNode {
            active: true,
            kind: BossNodeKind::StickyNote,
            x: nx,
            y: ny,
            radius: Fixed::from_int(22),
            hp: Fixed::from_int(38),
            max_hp: Fixed::from_int(38),
            timer: Fixed::ZERO,
            aux: Fixed::ZERO,
        });
    }

    fn spawn_golem_boulders(&mut self, bx: Fixed, by: Fixed) {
        self.spawn_golem_boulders_offset(bx, by, Fixed::from_ratio(1, 2));
    }

    fn spawn_golem_boulders_offset(&mut self, bx: Fixed, by: Fixed, angle_offset: Fixed) {
        let (rx0, ry0, rw, rh) = self.boss_arena_rect();
        let pad = Fixed::from_int(80);
        for k in 0..3 {
            let a = Fixed::from_int(k * 2) * Fixed::PI / 3 + angle_offset;
            let rx =
                (bx + Fixed::cos_rad(a) * Fixed::from_int(180)).clamp(rx0 + pad, rx0 + rw - pad);
            let ry =
                (by + Fixed::sin_rad(a) * Fixed::from_int(150)).clamp(ry0 + pad, ry0 + rh - pad);
            self.spawn_boss_node(BossNode {
                active: true,
                kind: BossNodeKind::StonePillar,
                x: rx,
                y: ry,
                radius: Fixed::from_int(34),
                hp: Fixed::from_int(999),
                max_hp: Fixed::from_int(999),
                timer: Fixed::ZERO,
                aux: Fixed::ZERO,
            });
        }
    }

    /// Begin Golem's `1.10s` pre-telegraphed `StonePillar` fracture warning so cover
    /// visibly cracks and glows red before shattering into shockwaves & respawning elsewhere.
    pub(crate) fn start_pillar_shatter_warn(&mut self, bx: Fixed, by: Fixed) {
        let has_pillars = self
            .boss_arena
            .nodes
            .iter()
            .any(|n| n.active && n.kind == BossNodeKind::StonePillar);
        if has_pillars {
            if self.boss_arena.pillar_shatter_warn <= Fixed::ZERO {
                self.boss_arena.pillar_shatter_warn = PILLAR_SHATTER_WARN;
                self.emit(SimEvent::BossAccent {
                    kind: EnemyId::Golem,
                });
            }
        } else {
            self.spawn_golem_boulders(bx, by);
        }
    }

    /// Plant one of Tyrant's Judgment Greatswords into the arena floor for `1.65s`
    /// before it recalls straight back toward Tyrant as a fast `ProjStyle::Sword`.
    pub(crate) fn plant_judgment_sword(&mut self, x: Fixed, y: Fixed) {
        let slot = self
            .boss_arena
            .planted_swords
            .iter()
            .position(|s| !s.active)
            .or_else(|| {
                self.boss_arena
                    .planted_swords
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, s)| s.timer)
                    .map(|(idx, _)| idx)
            });
        if let Some(si) = slot {
            self.boss_arena.planted_swords[si] = PlantedSword {
                active: true,
                x,
                y,
                timer: PLANTED_SWORD_DURATION,
                total: PLANTED_SWORD_DURATION,
            };
        }
    }

    fn start_golem_laser(&mut self, idx: usize) {
        if self.boss_arena.laser.active {
            return;
        }
        let (bx, by) = (self.enemies[idx].x, self.enemies[idx].y);
        self.boss_arena.laser_uid = Some(self.enemies[idx].uid);
        let aim = Fixed::atan2(self.player.y - by, self.player.x - bx) - Fixed::from_ratio(4, 5);
        self.boss_arena.laser = BossLaser {
            active: true,
            origin_x: bx,
            origin_y: by,
            angle: aim,
            // 1.4 rad/s × 4.5s = 6.30 rad ≈ full 361° Core Meltdown sweep!
            angular_vel: Fixed::from_ratio(7, 5),
            charge_timer: Fixed::from_ratio(8, 5), // 1.6s charge-up warning!
            active_timer: Fixed::from_ratio(9, 2), // 4.5s rotating sweep
            length: Fixed::from_int(950),
            width: Fixed::from_int(22),
            tick_cd: Fixed::ZERO,
            oscillate: false,
            half_time: Fixed::ZERO,
        };
    }

    /// True while the player stands inside any active (post-warning) `VoidRift` hole.
    pub fn player_in_void_rift(&self) -> bool {
        let (px, py) = (self.player.x, self.player.y);
        let pr = self.player.radius;
        self.boss_arena.void_rifts.iter().any(|r| {
            r.active
                && r.warn_timer <= Fixed::ZERO
                && r.life > Fixed::ZERO
                && dist(px, py, r.x, r.y) <= r.radius + pr
        })
    }

    /// Normalized `[0, 1]` charge progress for `LegacyMonolith`'s active `SqlGridLock`.
    pub fn sql_grid_progress(&self) -> Fixed {
        let g = self.boss_arena.sql_grid;
        if !g.active || g.warn_total <= Fixed::ZERO {
            return Fixed::ZERO;
        }
        if g.warn_timer <= Fixed::ZERO {
            return Fixed::ONE;
        }
        ((g.warn_total - g.warn_timer) / g.warn_total).clamp(Fixed::ZERO, Fixed::ONE)
    }

    fn sql_grid_hit_lane(&self, x: Fixed, y: Fixed, radius: Fixed) -> Option<Fixed> {
        let g = self.boss_arena.sql_grid;
        if !g.active {
            return None;
        }
        let coord = if g.horizontal { y } else { x };
        let limit = g.half_width + radius;
        let count = usize::from(g.lane_count).min(3);
        let mut best: Option<(Fixed, Fixed)> = None;
        for &lane in &g.lanes[..count] {
            let d = (coord - lane).abs();
            if d <= limit && best.is_none_or(|(bd, _)| d < bd) {
                best = Some((d, lane));
            }
        }
        best.map(|(_, lane)| lane)
    }

    /// True if `(x, y)` with `radius` overlaps any locked lane of the live `SqlGridLock`.
    pub fn point_in_sql_grid_lane(&self, x: Fixed, y: Fixed, radius: Fixed) -> bool {
        self.sql_grid_hit_lane(x, y, radius).is_some()
    }

    /// Initiate `LegacyMonolith`'s orthogonal SQL Table-Lock Row/Column scanline grid:
    /// - P1 (`phase == 0`): 2 lanes spaced `40%` of room span apart.
    /// - P2 (`phase == 1`): 3 lanes spaced `30%` of room span apart.
    /// - P3 (`phase >= 2`): 3 lanes + chains an immediate perpendicular H<->V cross-lock!
    ///
    /// Lanes always leave generous safe corridors between every beam & near walls.
    pub(crate) fn trigger_sql_grid_lock(&mut self, phase: u8, allow_p3_chain: bool) {
        if self.boss_arena.sql_grid.active && self.boss_arena.sql_grid.warn_timer > Fixed::ZERO {
            return;
        }
        let horizontal = !self.boss_arena.sql_grid.horizontal;
        let (rx0, ry0, rw, rh) = self.boss_arena_rect();
        let (start, span, p_coord) = if horizontal {
            (ry0, rh, self.player.y)
        } else {
            (rx0, rw, self.player.x)
        };
        let mut lanes = [Fixed::ZERO; 3];
        let lane_count: u8;
        if phase == 0 {
            lane_count = 2;
            const PATTERNS: [[i32; 2]; 3] = [[22, 62], [30, 70], [38, 78]];
            let mut best_p = PATTERNS[1];
            let mut best_d = Fixed::MAX;
            for pat in PATTERNS {
                let d0 = (p_coord - (start + span * Fixed::from_ratio(pat[0], 100))).abs();
                let d1 = (p_coord - (start + span * Fixed::from_ratio(pat[1], 100))).abs();
                let d = d0.min(d1);
                if d < best_d {
                    best_d = d;
                    best_p = pat;
                }
            }
            lanes[0] = start + span * Fixed::from_ratio(best_p[0], 100);
            lanes[1] = start + span * Fixed::from_ratio(best_p[1], 100);
        } else {
            lane_count = 3;
            const PATTERNS: [[i32; 3]; 3] = [[15, 45, 75], [20, 50, 80], [25, 55, 85]];
            let mut best_p = PATTERNS[1];
            let mut best_d = Fixed::MAX;
            for pat in PATTERNS {
                let d0 = (p_coord - (start + span * Fixed::from_ratio(pat[0], 100))).abs();
                let d1 = (p_coord - (start + span * Fixed::from_ratio(pat[1], 100))).abs();
                let d2 = (p_coord - (start + span * Fixed::from_ratio(pat[2], 100))).abs();
                let d = d0.min(d1).min(d2);
                if d < best_d {
                    best_d = d;
                    best_p = pat;
                }
            }
            for k in 0..3 {
                lanes[k] = start + span * Fixed::from_ratio(best_p[k], 100);
            }
        }
        self.boss_arena.sql_grid = SqlGridLock {
            active: true,
            horizontal,
            lanes,
            lane_count,
            half_width: SQL_GRID_HALF_WIDTH,
            warn_timer: SQL_GRID_WARN,
            warn_total: SQL_GRID_WARN,
            fire_flash: Fixed::ZERO,
        };
        if phase >= 2 && allow_p3_chain {
            self.boss_arena.step_tick_cd = Fixed::ONE;
        }
        self.emit(SimEvent::BossAccent {
            kind: EnemyId::Golem,
        });
    }

    /// Trigger NasdaqBehemoth's Bear Red crash impulse (gently pushing close players
    /// `< 260u` away safely via `tower.fits` + emitting `Explosion`) and drop `pillar_count`
    /// (`3..=4`) descending staircase Bear Candlestick pillars (`HazardKind::Slam` + `AuditStamp`).
    pub(crate) fn trigger_nasdaq_bear_crash(
        &mut self,
        bx: Fixed,
        by: Fixed,
        dmg: Fixed,
        pillar_count: i32,
    ) {
        self.emit(SimEvent::Explosion {
            x: bx,
            y: by,
            radius: Fixed::from_int(260),
            friendly: false,
        });
        let (px, py) = (self.player.x, self.player.y);
        let d = dist(bx, by, px, py);
        if self.dash.timer <= Fixed::ZERO && d > Fixed::from_int(8) && d < Fixed::from_int(260) {
            let ux = (px - bx) / d;
            let uy = (py - by) / d;
            let push = Fixed::from_int(72);
            let (bw, bh) = self.world_bounds();
            let pr = self.player.radius;
            let mob = self.mobility();
            let tx = (px + ux * push).clamp(pr, bw - pr);
            let ty = (py + uy * push).clamp(pr, bh - pr);
            if self.tower.shot_path_clear(px, py, tx, ty) && self.tower.fits(tx, ty, pr, mob) {
                self.player.x = tx;
                self.player.y = ty;
            } else if self.tower.shot_path_clear(px, py, tx, py) && self.tower.fits(tx, py, pr, mob)
            {
                self.player.x = tx;
            } else if self.tower.shot_path_clear(px, py, px, ty) && self.tower.fits(px, ty, pr, mob)
            {
                self.player.y = ty;
            }
        }
        // Descending K-line staircase candlesticks across the room (upper-left -> lower-right)!
        let count = pillar_count.clamp(3, 4);
        let (rx0, ry0, rw, rh) = self.boss_arena_rect();
        let pad_x = (rw * Fixed::from_ratio(16, 100)).max(Fixed::from_int(80));
        let pad_y = (rh * Fixed::from_ratio(18, 100)).max(Fixed::from_int(80));
        let span_x = (rw - pad_x * 2).max(Fixed::from_int(120));
        let span_y = (rh - pad_y * 2).max(Fixed::from_int(100));
        let slam_dmg = dmg * Fixed::from_ratio(11, 20);
        let denom = Fixed::from_int((count - 1).max(1));
        for k in 0..count {
            let frac = Fixed::from_int(k) / denom;
            let cx = rx0 + pad_x + span_x * frac;
            let cy = ry0 + pad_y + span_y * frac;
            let (tx, ty) = self.boss_target(cx, cy);
            let delay = Fixed::from_ratio(13, 20) + Fixed::from_int(k) * Fixed::from_ratio(4, 25);
            self.add_hazard(Hazard {
                x: tx,
                y: ty,
                radius: Fixed::from_int(48),
                delay,
                total: delay,
                damage: slam_dmg,
                kind: HazardKind::Slam,
                sky: Some(SkyKind::AuditStamp),
                palm: false,
                prop_ambush: false,
            });
        }
    }

    /// Flip NasdaqBehemoth between Bull Green (`nasdaq_bull == true`) and Bear Red
    /// (`nasdaq_bull == false`), pulsing `market_flip_flash` (`0.45s`) and triggering
    /// the Bear crash impulse + descending K-line staircase whenever entering Bear!
    pub(crate) fn flip_nasdaq_market(&mut self, bi: usize, reset_cycle: bool) {
        self.boss_arena.nasdaq_bull = !self.boss_arena.nasdaq_bull;
        if reset_cycle {
            self.boss_arena.step_tick_cd = Fixed::ZERO;
        }
        self.boss_arena.market_flip_flash = MARKET_FLIP_FLASH;
        self.emit(SimEvent::BossAccent {
            kind: EnemyId::Golem,
        });
        if !self.boss_arena.nasdaq_bull && bi < self.enemies.len() {
            let (bx, by) = (self.enemies[bi].x, self.enemies[bi].y);
            let dmg = self.enemy_damage(&self.enemies[bi]);
            self.trigger_nasdaq_bear_crash(bx, by, dmg, 3);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn spawn_deadline_alarms(
        &mut self,
        rcx: Fixed,
        rcy: Fixed,
        rx0: Fixed,
        ry0: Fixed,
        rw: Fixed,
        rh: Fixed,
        pad: Fixed,
    ) {
        for k in 0..3 {
            let a = Fixed::from_int(k * 2) * Fixed::PI / 3;
            let nx =
                (rcx + Fixed::cos_rad(a) * Fixed::from_int(220)).clamp(rx0 + pad, rx0 + rw - pad);
            let ny =
                (rcy + Fixed::sin_rad(a) * Fixed::from_int(170)).clamp(ry0 + pad, ry0 + rh - pad);
            self.spawn_boss_node(BossNode {
                active: true,
                kind: BossNodeKind::AlarmNode,
                x: nx,
                y: ny,
                radius: Fixed::from_int(22),
                hp: Fixed::from_int(45),
                max_hp: Fixed::from_int(45),
                timer: Fixed::ZERO,
                aux: Fixed::ZERO,
            });
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn spawn_gold_sticky_note(
        &mut self,
        bx: Fixed,
        by: Fixed,
        rx0: Fixed,
        ry0: Fixed,
        rw: Fixed,
        rh: Fixed,
        pad: Fixed,
    ) {
        let (px, py) = (self.player.x, self.player.y);
        let (dx, dy) = (
            bx + Fixed::from_int(160) - px,
            by + Fixed::from_int(80) - py,
        );
        let scale = Fixed::from_int(240) / dist(px, py, px + dx, py + dy).max(Fixed::from_int(240));
        let gx = (px + dx * scale).clamp(rx0 + pad, rx0 + rw - pad);
        let gy = (py + dy * scale).clamp(ry0 + pad, ry0 + rh - pad);
        if self.boss_arena.nodes.iter().all(|n| n.active)
            && let Some(n) = self
                .boss_arena
                .nodes
                .iter_mut()
                .find(|n| n.kind == BossNodeKind::StickyNote)
        {
            n.active = false;
        }
        self.spawn_boss_node(BossNode {
            active: true,
            kind: BossNodeKind::GoldStickyNote,
            x: gx,
            y: gy,
            radius: Fixed::from_int(24),
            hp: Fixed::from_int(55),
            max_hp: Fixed::from_int(55),
            timer: super::counter::FOLLOW,
            aux: Fixed::ZERO,
        });
    }

    fn shatter_golem_boulders(&mut self, quake_hazards: bool) {
        for ni in 0..MAX_BOSS_NODES {
            if self.boss_arena.nodes[ni].active
                && self.boss_arena.nodes[ni].kind == BossNodeKind::StonePillar
            {
                let (sx, sy) = (self.boss_arena.nodes[ni].x, self.boss_arena.nodes[ni].y);
                self.boss_arena.nodes[ni].active = false;
                self.emit(SimEvent::Explosion {
                    x: sx,
                    y: sy,
                    radius: Fixed::from_int(88),
                    friendly: false,
                });
                if quake_hazards {
                    self.add_hazard(Hazard {
                        x: sx,
                        y: sy,
                        radius: Fixed::from_int(92),
                        delay: Fixed::from_ratio(3, 5),
                        total: Fixed::from_ratio(3, 5),
                        damage: Fixed::from_int(14),
                        kind: HazardKind::Slam,
                        sky: None,
                        palm: false,
                        prop_ambush: false,
                    });
                }
                self.add_shield(Fixed::from_int(6));
                self.spawn_pickup(super::PickupKind::Material, sx, sy, 8);
            }
        }
    }

    fn clear_repaired_racks(&mut self) {
        for n in &mut self.boss_arena.nodes {
            if n.active && n.kind == BossNodeKind::ServerRack && n.aux >= Fixed::ONE {
                n.active = false;
            }
        }
    }

    fn unfixed_server_racks(&self) -> usize {
        self.boss_arena
            .nodes
            .iter()
            .filter(|n| n.active && n.kind == BossNodeKind::ServerRack && n.aux < Fixed::ONE)
            .count()
    }

    fn fire_interest_chains(&mut self, bi: usize) {
        if bi >= self.enemies.len() {
            return;
        }
        let (bx, by) = (self.enemies[bi].x, self.enemies[bi].y);
        let dmg = self.enemy_damage(&self.enemies[bi]);
        let style = if self
            .boss_arena
            .nodes
            .iter()
            .any(|n| n.active && n.kind == BossNodeKind::BillDrone)
        {
            ProjStyle::InterestChain
        } else {
            ProjStyle::BossOrb
        };
        let aim = Fixed::atan2(self.player.y - by, self.player.x - bx);
        for k in -1..=1i32 {
            let a = aim + Fixed::from_ratio(k * 18, 100);
            self.spawn_enemy_shot(
                bx,
                by,
                a,
                Fixed::from_int(300),
                dmg * Fixed::from_ratio(2, 3),
                style,
            );
        }
    }

    pub(crate) fn morph_undefined_404(&mut self, bi: usize) {
        if bi >= self.enemies.len() {
            return;
        }
        let (bx, by) = (self.enemies[bi].x, self.enemies[bi].y);
        let forms = [
            EnemyId::TheDeadline,
            EnemyId::Butcher,
            EnemyId::ScopeCreep,
            EnemyId::Brood,
            EnemyId::TheBurnout,
            EnemyId::MergeHell,
            EnemyId::Golem,
            EnemyId::ProdOutage,
            EnemyId::Tyrant,
            EnemyId::KunIdol,
            EnemyId::MilkFrogKing,
            EnemyId::PieChartOverlord,
        ];
        let mut pool = [EnemyId::Tyrant; 12];
        let mut pn = 0usize;
        for &f in &forms {
            let bit = match f {
                EnemyId::TheDeadline => 0,
                EnemyId::Butcher => 1,
                EnemyId::ScopeCreep => 2,
                EnemyId::Brood => 3,
                EnemyId::TheBurnout => 4,
                EnemyId::MergeHell => 5,
                EnemyId::Golem => 6,
                EnemyId::ProdOutage => 7,
                EnemyId::Tyrant => 8,
                EnemyId::KunIdol => 13,
                EnemyId::MilkFrogKing => 14,
                EnemyId::PieChartOverlord => 15,
                _ => continue,
            };
            if (self.boss_arena.defeated_mask & (1u16 << bit)) != 0 {
                pool[pn] = f;
                pn += 1;
            }
        }
        self.boss_arena.undefined_shift_idx = self.boss_arena.undefined_shift_idx.wrapping_add(1);
        let next_form = if pn > 0 {
            pool[usize::from(self.boss_arena.undefined_shift_idx) % pn]
        } else {
            forms[usize::from(self.boss_arena.undefined_shift_idx) % forms.len()]
        };
        self.enemies[bi].kind = next_form;
        self.enemies[bi].hit_flash = Fixed::from_ratio(1, 4);
        self.boss_arena.glitch_morph_flash = GLITCH_MORPH_FLASH;
        self.emit(SimEvent::Explosion {
            x: bx,
            y: by,
            radius: Fixed::from_int(130),
            friendly: false,
        });
    }

    /// Tear open `count` (`2..=4`) corrupted mosaic `VoidRift` floor patches (`radius = 68u`,
    /// `warn_timer = 0.90s`, active `life = 3.20s`), always accompanied by a live emerald
    /// `ApprovalZone` sanctuary dome that stays clear of the rifts.
    pub(crate) fn spawn_void_rifts(&mut self, count: usize) {
        let (rx0, ry0, rw, rh) = self.boss_arena_rect();
        let (rcx, rcy) = (rx0 + rw * Fixed::HALF, ry0 + rh * Fixed::HALF);
        let pad = Fixed::from_int(80);
        // Ensure a live emerald ApprovalZone sanctuary dome outlives the rifts (5.0s > 0.9s + 3.2s)!
        let safe_xy = if let Some(n) = self
            .boss_arena
            .nodes
            .iter_mut()
            .find(|n| n.active && n.kind == BossNodeKind::ApprovalZone)
        {
            n.timer = n.timer.max(Fixed::from_int(5));
            (n.x, n.y)
        } else {
            let sx = (rcx + self.rng.range(Fixed::from_int(-150), Fixed::from_int(150)))
                .clamp(rx0 + pad, rx0 + rw - pad);
            let sy = (rcy + self.rng.range(Fixed::from_int(-105), Fixed::from_int(105)))
                .clamp(ry0 + pad, ry0 + rh - pad);
            let (sx, sy) = self.boss_target(sx, sy);
            self.spawn_boss_node(BossNode {
                active: true,
                kind: BossNodeKind::ApprovalZone,
                x: sx,
                y: sy,
                radius: Fixed::from_int(72),
                hp: Fixed::ONE,
                max_hp: Fixed::ONE,
                timer: Fixed::from_int(5),
                aux: Fixed::ZERO,
            });
            (sx, sy)
        };
        self.spawn_void_rifts_avoiding(count, rx0, ry0, rw, rh, pad, safe_xy);
    }

    #[allow(clippy::too_many_arguments)]
    fn spawn_void_rifts_avoiding(
        &mut self,
        count: usize,
        rx0: Fixed,
        ry0: Fixed,
        rw: Fixed,
        rh: Fixed,
        pad: Fixed,
        safe_xy: (Fixed, Fixed),
    ) {
        let n = count.clamp(2, MAX_VOID_RIFTS);
        let (rcx, rcy) = (rx0 + rw * Fixed::HALF, ry0 + rh * Fixed::HALF);
        let (px, py) = (self.player.x, self.player.y);
        let base_ang = Fixed::atan2(py - rcy, px - rcx);
        let tau = Fixed::PI * 2;
        let min_safe_sep = Fixed::from_int(116);
        for k in 0..n {
            let (mut cx, mut cy) = if k == 0 {
                (px, py)
            } else {
                let a = base_ang + tau * Fixed::from_int(k as i32) / Fixed::from_int(n as i32);
                let rx_off = (rw * Fixed::from_ratio(24, 100)).min(Fixed::from_int(220));
                let ry_off = (rh * Fixed::from_ratio(24, 100)).min(Fixed::from_int(160));
                (
                    rcx + Fixed::cos_rad(a) * rx_off,
                    rcy + Fixed::sin_rad(a) * ry_off,
                )
            };
            cx = cx.clamp(rx0 + pad, rx0 + rw - pad);
            cy = cy.clamp(ry0 + pad, ry0 + rh - pad);
            // Keep the sanctuary dome unobstructed so players always have a clean safe landing!
            if dist(cx, cy, safe_xy.0, safe_xy.1) < min_safe_sep {
                cx = (rcx * 2 - safe_xy.0).clamp(rx0 + pad, rx0 + rw - pad);
                cy = (rcy * 2 - safe_xy.1).clamp(ry0 + pad, ry0 + rh - pad);
            }
            let (fx, fy) = self.boss_target(cx, cy);
            let slot = self
                .boss_arena
                .void_rifts
                .iter()
                .position(|r| !r.active)
                .unwrap_or(k % MAX_VOID_RIFTS);
            self.boss_arena.void_rifts[slot] = VoidRift {
                active: true,
                x: fx,
                y: fy,
                radius: VOID_RIFT_RADIUS,
                warn_timer: VOID_RIFT_WARN,
                life: VOID_RIFT_LIFE,
            };
        }
    }

    fn trigger_404_void_storm(&mut self, rx0: Fixed, ry0: Fixed, rw: Fixed, rh: Fixed, pad: Fixed) {
        let (rcx, rcy) = (rx0 + rw * Fixed::HALF, ry0 + rh * Fixed::HALF);
        let sx = (rcx + self.rng.range(Fixed::from_int(-160), Fixed::from_int(160)))
            .clamp(rx0 + pad, rx0 + rw - pad);
        let sy = (rcy + self.rng.range(Fixed::from_int(-110), Fixed::from_int(110)))
            .clamp(ry0 + pad, ry0 + rh - pad);
        let (sx, sy) = self.boss_target(sx, sy);
        self.spawn_boss_node(BossNode {
            active: true,
            kind: BossNodeKind::ApprovalZone,
            x: sx,
            y: sy,
            radius: Fixed::from_int(72),
            hp: Fixed::ONE,
            max_hp: Fixed::ONE,
            timer: Fixed::from_int(5),
            aux: Fixed::ZERO,
        });
        let (px, py) = (self.player.x, self.player.y);
        for k in 0..3 {
            let a = Fixed::from_int(k * 2) * Fixed::PI / 3;
            self.stamp_hazard(
                px + Fixed::cos_rad(a) * Fixed::from_int(110),
                py + Fixed::sin_rad(a) * Fixed::from_int(110),
                Fixed::from_int(20),
                SkyKind::CodeBlock,
            );
        }
        self.spawn_void_rifts_avoiding(3, rx0, ry0, rw, rh, pad, (sx, sy));
    }

    fn spawn_server_racks(&mut self) {
        let (rx0, ry0, rw, rh) = self.boss_arena_rect();
        let spots = [
            (
                rx0 + rw * Fixed::from_ratio(1, 4),
                ry0 + rh * Fixed::from_ratio(3, 10),
            ),
            (
                rx0 + rw * Fixed::from_ratio(3, 4),
                ry0 + rh * Fixed::from_ratio(3, 10),
            ),
            (rx0 + rw * Fixed::HALF, ry0 + rh * Fixed::from_ratio(3, 4)),
        ];
        for (rx, ry) in spots {
            self.spawn_boss_node(BossNode {
                active: true,
                kind: BossNodeKind::ServerRack,
                x: rx,
                y: ry,
                radius: Fixed::from_int(26),
                hp: Fixed::from_int(999),
                max_hp: Fixed::from_int(999),
                timer: Fixed::ZERO,
                aux: Fixed::ZERO, // 0 = burning, 1 = repaired
            });
        }
    }

    /// The ring remains intact while a shot is in flight. A hit locks one
    /// occupied slot, never more than one per volley. A locked middleware
    /// stays installed (including its set bonus) but stops modifying attacks.
    pub(crate) fn interest_chain_hit(&mut self) {
        if self.boss_arena.locked_ring_slot.is_some() || !self.live_chain_caster() {
            return;
        }
        // Lock the highest-tier occupied 6-Ring slot (breaking ties deterministically).
        let mut best_slot: Option<(u8, u8)> = None;
        for s in 0..MAX_WEAPONS {
            let tier = match self.ring_entry(s) {
                RingEntry::Empty => continue,
                RingEntry::Weapon(wi) => self.weapons[wi].tier,
                RingEntry::Middleware(m) => m.tier,
            };
            if best_slot.is_none_or(|(_, bt)| tier > bt) {
                best_slot = Some((s as u8, tier));
            }
        }
        if let Some((slot, _)) = best_slot {
            self.boss_arena.locked_ring_slot = Some(slot);
            self.boss_arena.locked_slot_timer = CHAIN_DURATION;
            if self.middlewares[usize::from(slot)].is_some() {
                self.compile_ring();
            }
        }
    }

    fn release_chain(&mut self) {
        self.boss_arena.locked_slot_timer = Fixed::ZERO;
        if let Some(slot) = self.boss_arena.locked_ring_slot.take()
            && self.middlewares[usize::from(slot)].is_some()
        {
            self.compile_ring();
        }
    }

    fn break_chain(&mut self) {
        self.release_chain();
        // A drone can be broken inside the indexed projectile loop. Defuse
        // the rest of its volley in place rather than removing elements.
        for p in &mut self.projectiles {
            if !p.from_player && p.style == ProjStyle::InterestChain {
                p.style = ProjStyle::BossOrb;
            }
        }
    }

    pub(crate) fn reset_boss_arena(&mut self) {
        self.release_chain();
        self.boss_arena.clear_arena();
        self.debt.collector_active = self.debt.pct == 100 || self.live_collector();
    }

    pub(crate) fn spawn_bill_drone(&mut self, bx: Fixed, by: Fixed) {
        let (bw, bh) = self.world_bounds();
        let dx = (bx + Fixed::from_int(110)).clamp(Fixed::from_int(80), bw - Fixed::from_int(80));
        let dy = (by - Fixed::from_int(70)).clamp(Fixed::from_int(80), bh - Fixed::from_int(80));
        let (dx, dy) = self.snap_spawn_to_tower_room(dx, dy);
        self.spawn_boss_node(BossNode {
            active: true,
            kind: BossNodeKind::BillDrone,
            x: dx,
            y: dy,
            radius: Fixed::from_int(20),
            hp: Fixed::from_int(50),
            max_hp: Fixed::from_int(50),
            timer: Fixed::ZERO,
            aux: Fixed::ZERO,
        });
    }

    /// Auto aim can rescue a locked slot. Manual aim, normal enemy priority
    /// and the special targeting of Ctrl-F stay in the player's control.
    pub(super) fn chain_target(&self, range: Fixed, focus_range: Fixed) -> Option<(Fixed, Fixed)> {
        self.boss_arena.locked_ring_slot?;
        let (px, py) = (self.player.x, self.player.y);
        self.boss_arena
            .nodes
            .iter()
            .filter(|n| n.active && n.kind == BossNodeKind::BillDrone)
            .filter_map(|n| {
                let d = dist(px, py, n.x, n.y);
                (d <= focus_range + n.radius
                    && (d <= range + n.radius || self.in_3d_focus_cone(n.x, n.y, 35))
                    && self.tower.shot_path_clear(px, py, n.x, n.y))
                .then_some((d, n.x, n.y))
            })
            .min_by_key(|&(d, _, _)| d)
            .map(|(_, x, y)| (x, y))
    }

    /// Even when the player's only weapon is sealed, a committed dash can
    /// break the drone. Run after wall collision, never at the intended end.
    pub(super) fn dash_into_bill_drone(&mut self) {
        let p = &self.player;
        if let Some(n) = self.boss_arena.nodes.iter_mut().find(|n| {
            n.active
                && n.kind == BossNodeKind::BillDrone
                && dist(p.x, p.y, n.x, n.y) <= p.radius + n.radius
        }) {
            n.active = false;
            n.hp = Fixed::ZERO;
            let (x, y) = (n.x, n.y);
            self.on_boss_node_destroyed(BossNodeKind::BillDrone, x, y);
        }
    }

    /// Damage shootable Boss arena nodes (AlarmNode, StickyNote, GoldStickyNote,
    /// BugEgg, CryoCooler, BillDrone). Returns `true` if a node absorbed the hit!
    pub(crate) fn hit_boss_node(&mut self, x: Fixed, y: Fixed, r: Fixed, dmg: Fixed) -> bool {
        let hit = |n: &BossNode| {
            n.shootable()
                && dist(x, y, n.x, n.y) <= r + n.radius
                && self.tower.shot_path_clear(x, y, n.x, n.y)
        };
        let preferred = self.focus.and_then(|m| match m.target {
            super::focus::Target::Node(i, _, _, _)
                if self.boss_arena.nodes.get(i).is_some_and(hit) && self.focus_spot().is_some() =>
            {
                Some(i)
            }
            _ => None,
        });
        let Some(i) = preferred.or_else(|| self.boss_arena.nodes.iter().position(hit)) else {
            return false;
        };
        let node = &mut self.boss_arena.nodes[i];
        node.hp -= dmg;
        if node.hp <= Fixed::ZERO {
            node.active = false;
            let n = *node;
            self.on_boss_node_destroyed(n.kind, n.x, n.y);
        }
        true
    }

    pub(super) fn on_boss_node_destroyed(&mut self, kind: BossNodeKind, nx: Fixed, ny: Fixed) {
        self.emit(SimEvent::Explosion {
            x: nx,
            y: ny,
            radius: Fixed::from_int(75),
            friendly: false,
        });
        // A collector may have taken over the boss bar since placement.
        let boss_idx = self.boss_node_owner(kind);
        match kind {
            BossNodeKind::AlarmNode => {
                // Smashing an AlarmNode jams & cancels TheDeadline's active clock laser,
                // fires a reverse jam-bolt back into the Boss (-6% HP & heavy posture);
                // all 3 trigger instant BSOD stagger!
                self.alarm_rebound_flash = Fixed::from_ratio(9, 20);
                self.alarm_rebound_origin = (nx, ny);
                let remaining = self
                    .boss_arena
                    .nodes
                    .iter()
                    .filter(|n| n.active && n.kind == BossNodeKind::AlarmNode)
                    .count();
                if let Some(bi) = boss_idx {
                    if self.boss_arena.laser_uid == Some(self.enemies[bi].uid) {
                        self.boss_arena.laser.active = false;
                        self.boss_arena.laser_uid = None;
                    }
                    let chunk = self.enemies[bi].max_hp * Fixed::from_ratio(6, 100);
                    self.counter_damage(bi, chunk);
                    if remaining == 0 {
                        self.trigger_boss_stagger(bi, BOSS_STAGGER_DURATION);
                    } else {
                        self.add_boss_posture(bi, Fixed::from_int(40));
                    }
                }
            }
            BossNodeKind::GoldStickyNote => {
                // Domino chain-peel cascade: pop ALL active StickyNotes on the floor at once,
                // emit paper-peel explosion ripples at each note, shrink ScopeCreep instantly back
                // to base size, chunk 10% Boss HP + +45 posture, and trigger `scope_peel_flash`!
                self.boss_arena.scope_peel_flash = Fixed::from_ratio(9, 20); // 0.45s
                for j in 0..MAX_BOSS_NODES {
                    let node = self.boss_arena.nodes[j];
                    if node.active && node.kind == BossNodeKind::StickyNote {
                        self.boss_arena.nodes[j].active = false;
                        self.emit(SimEvent::Explosion {
                            x: node.x,
                            y: node.y,
                            radius: Fixed::from_int(56),
                            friendly: false,
                        });
                    }
                }
                if let Some(bi) = boss_idx {
                    self.enemies[bi].radius = self.enemies[bi].kind.def().radius;
                    let chunk = self.enemies[bi].max_hp * Fixed::from_ratio(1, 10);
                    self.counter_damage(bi, chunk);
                    self.add_boss_posture(bi, Fixed::from_int(45));
                }
            }
            BossNodeKind::BugEgg => {
                // Umbilical Egg-Backlash: popping a BugEgg flashes a surge along the violet cord
                // back into Brood, burning -6% HP, shredding armor (+2), and injecting +35 posture!
                self.boss_arena.armor_shred += Fixed::from_int(2);
                self.boss_arena.brood_backlash_flash = Fixed::from_ratio(9, 20); // 0.45s
                self.boss_arena.brood_backlash_origin = (nx, ny);
                if let Some(bi) = boss_idx {
                    let (bx, by) = (self.enemies[bi].x, self.enemies[bi].y);
                    let chunk = self.enemies[bi].max_hp * Fixed::from_ratio(6, 100);
                    self.counter_damage(bi, chunk);
                    self.add_boss_posture(bi, Fixed::from_int(35));
                    self.emit(SimEvent::Explosion {
                        x: bx,
                        y: by,
                        radius: Fixed::from_int(86),
                        friendly: false,
                    });
                }
            }
            BossNodeKind::CryoCooler => {
                // Cryo Frost Burst: drop arena heat to 0, extinguish BurningOil within 260u,
                // chill Burnout (3.5s), chunk -10% HP, and trigger instant BSOD Stagger!
                self.boss_arena.heat_pct = Fixed::ZERO;
                self.boss_arena.cryo_shatter_flash = Fixed::from_ratio(11, 20); // 0.55s
                self.boss_arena.cryo_shatter_origin = (nx, ny);
                for p in &mut self.world_props.patches {
                    if p.active
                        && p.kind == SurfaceKind::BurningOil
                        && dist(nx, ny, p.x, p.y) <= CRYO_EXTINGUISH_RADIUS
                    {
                        p.active = false;
                    }
                }
                self.spawn_surface(SurfaceKind::SteamMist, nx, ny, Fixed::from_int(108));
                self.emit(SimEvent::Explosion {
                    x: nx,
                    y: ny,
                    radius: Fixed::from_int(165),
                    friendly: false,
                });
                if let Some(bi) = boss_idx {
                    self.enemies[bi].chill = self.enemies[bi].chill.max(Fixed::from_ratio(7, 2));
                    let chunk = self.enemies[bi].max_hp * Fixed::from_ratio(1, 10);
                    self.counter_damage(bi, chunk);
                    self.trigger_boss_stagger(bi, BOSS_STAGGER_DURATION);
                }
            }
            BossNodeKind::BillDrone => {
                // Unlock Collector's chained ring slot, snap golden lock-chain flash, & +35 posture!
                self.break_chain();
                self.boss_arena.chain_break_flash = CHAIN_BREAK_FLASH;
                self.boss_arena.chain_break_origin = (nx, ny);
                if let Some(bi) = boss_idx {
                    self.add_boss_posture(bi, Fixed::from_int(35));
                }
            }
            BossNodeKind::DbShard => {
                // Cracking each DB Shard snaps its shield-wall link, chunks LegacyMonolith 6% HP
                // & +35 posture; shattering all 3 breaks Monolithic Armor for a 4.0s BSOD Stagger!
                self.boss_arena.shard_break_flash = SHARD_BREAK_FLASH;
                self.boss_arena.shard_break_origin = (nx, ny);
                let remaining = self
                    .boss_arena
                    .nodes
                    .iter()
                    .filter(|n| n.active && n.kind == BossNodeKind::DbShard)
                    .count();
                if let Some(bi) = boss_idx {
                    let chunk = self.enemies[bi].max_hp * Fixed::from_ratio(6, 100);
                    self.counter_damage(bi, chunk);
                    if remaining == 0 {
                        self.trigger_boss_stagger(bi, Fixed::from_int(4));
                    } else {
                        self.add_boss_posture(bi, Fixed::from_int(35));
                    }
                }
            }
            BossNodeKind::GoldenBall => {
                // Dunk-Counter! Popping KunIdol's orbiting Golden Basketball ricochets it
                // straight into KunIdol's head (-8% HP, +50 posture) + rebound visual flash!
                self.boss_arena.kun_rebound_flash = Fixed::from_ratio(2, 5);
                self.boss_arena.kun_rebound_origin = (nx, ny);
                if let Some(bi) = boss_idx {
                    let (kx, ky) = (self.enemies[bi].x, self.enemies[bi].y);
                    let chunk = self.enemies[bi].max_hp * Fixed::from_ratio(8, 100);
                    self.counter_damage(bi, chunk);
                    self.add_boss_posture(bi, Fixed::from_int(50));
                    self.emit(SimEvent::Explosion {
                        x: kx,
                        y: ky,
                        radius: Fixed::from_int(96),
                        friendly: false,
                    });
                }
                self.spawn_pickup(super::PickupKind::Material, nx, ny, 6);
            }
            BossNodeKind::FrogTotem => {
                // Shattering a Frog Totem fires a reverse golden resonance bolt back into
                // MilkFrogKing (-4% HP + 35 posture); breaking all 3 triggers instant BSOD Stagger!
                self.frog_rebound_flash = Fixed::from_ratio(9, 20);
                self.frog_rebound_origin = (nx, ny);
                let remaining = self
                    .boss_arena
                    .nodes
                    .iter()
                    .filter(|n| n.active && n.kind == BossNodeKind::FrogTotem)
                    .count();
                if let Some(bi) = boss_idx {
                    let pct = if remaining == 0 { 10 } else { 4 };
                    let chunk = self.enemies[bi].max_hp * Fixed::from_ratio(pct, 100);
                    self.counter_damage(bi, chunk);
                    if remaining == 0 {
                        self.trigger_boss_stagger(bi, BOSS_STAGGER_DURATION);
                    } else {
                        self.add_boss_posture(bi, Fixed::from_int(35));
                    }
                }
            }
            BossNodeKind::PieSlice => {
                // Calling the PPT Overlord's bluff: popping an Empty Promise Pie Slice
                // backfires (-7% HP, +35 posture), rains gold coins, and physically recoils
                // the Pie Chart dividers wider by +25° (capped at 120°)!
                self.boss_arena.pie.safe_span_deg = (self.boss_arena.pie.safe_span_deg
                    + Fixed::from_int(25))
                .min(Fixed::from_int(120));
                self.boss_arena.pie.slice_rebound_flash = Fixed::from_ratio(2, 5);
                self.boss_arena.pie.slice_rebound_origin = (nx, ny);
                if let Some(bi) = boss_idx {
                    let chunk = self.enemies[bi].max_hp * Fixed::from_ratio(7, 100);
                    self.counter_damage(bi, chunk);
                    self.add_boss_posture(bi, Fixed::from_int(35));
                }
                for k in 0..3i32 {
                    let ox = Fixed::from_int((k - 1) * 18);
                    self.spawn_pickup(super::PickupKind::Material, nx + ox, ny, 4);
                }
            }
            _ => {}
        }
    }

    /// Compute the clipped distance along a ray from `(ox, oy)` at `angle` until
    /// blocked by a partition/pier, `StonePillar` cover, or the outer rim of any
    /// active emerald `ApprovalZone` shield dome. Returns `(clipped_len, hit_approval_dome)`.
    pub fn laser_clip_ray(
        &self,
        ox: Fixed,
        oy: Fixed,
        angle: Fixed,
        max_len: Fixed,
    ) -> (Fixed, bool) {
        let (dx, dy) = (Fixed::cos_rad(angle), Fixed::sin_rad(angle));
        let mut best = self.tower.ray_limit(ox, oy, dx, dy, max_len);
        let mut hit_approval = false;
        for (x, y, radius) in self.laser_cover() {
            let rx = x - ox;
            let ry = y - oy;
            let proj = rx * dx + ry * dy;
            if proj <= Fixed::ZERO || proj >= best {
                continue;
            }
            let perp = (rx * dy - ry * dx).abs();
            if perp <= radius + Fixed::from_int(6) {
                best = proj.max(Fixed::from_int(24));
            }
        }
        // Physical ray-circle clip against active emerald ApprovalZone shield domes!
        for n in &self.boss_arena.nodes {
            if !n.active || n.kind != BossNodeKind::ApprovalZone {
                continue;
            }
            let rx = n.x - ox;
            let ry = n.y - oy;
            let proj = rx * dx + ry * dy;
            let perp = (rx * dy - ry * dx).abs();
            let r = n.radius;
            if perp > r {
                continue;
            }
            let half_chord = (r * r - perp * perp).max(Fixed::ZERO).sqrt();
            let entry = proj - half_chord;
            if entry >= Fixed::ZERO && entry < best {
                best = entry;
                hit_approval = true;
            } else if entry < Fixed::ZERO && proj + half_chord > Fixed::ZERO {
                let clamp_t = Fixed::from_int(16).min(best);
                if clamp_t < best {
                    best = clamp_t;
                    hit_approval = true;
                }
            }
        }
        (best, hit_approval)
    }

    /// Single source of truth for the active `BossLaser`'s clipped length and
    /// whether it terminated against an emerald `ApprovalZone` shield dome.
    pub fn laser_clip_distance(&self) -> (Fixed, bool) {
        let l = self.boss_arena.laser;
        if !l.active {
            return (Fixed::ZERO, false);
        }
        self.laser_clip_ray(l.origin_x, l.origin_y, l.angle, l.length)
    }

    /// Returns `(clipped_len, approval_impact_xy)` for the live `BossLaser` so the
    /// renderer can emit emerald shield-deflection sparks at the exact beam impact rim.
    pub fn laser_clip(&self) -> (Fixed, Option<(Fixed, Fixed)>) {
        let l = self.boss_arena.laser;
        if !l.active {
            return (Fixed::ZERO, None);
        }
        let (len, hit_dome) = self.laser_clip_ray(l.origin_x, l.origin_y, l.angle, l.length);
        let impact = hit_dome.then(|| {
            (
                l.origin_x + Fixed::cos_rad(l.angle) * len,
                l.origin_y + Fixed::sin_rad(l.angle) * len,
            )
        });
        (len, impact)
    }

    /// Compute the distance along a ray from `(ox, oy)` at `angle` until blocked
    /// by a partition, a structural pier, destructible stone cover, or an `ApprovalZone` dome.
    pub fn laser_occluded_length(
        &self,
        ox: Fixed,
        oy: Fixed,
        angle: Fixed,
        max_len: Fixed,
    ) -> Fixed {
        self.laser_clip_ray(ox, oy, angle, max_len).0
    }

    /// Initialize `BossPieState` when `PieChartOverlord` enters the arena.
    pub(crate) fn init_pie_arena(&mut self) {
        let (_, _, rw, rh) = self.boss_arena_rect();
        let radius = (rw.min(rh) * Fixed::from_ratio(58, 100))
            .clamp(Fixed::from_int(320), Fixed::from_int(360));
        self.boss_arena.pie = BossPieState {
            active: true,
            radius,
            ..BossPieState::default()
        };
    }

    /// Initialize `BossSpotlight` when `KunIdol` enters the arena.
    pub(crate) fn init_kun_spotlight(&mut self) {
        let (rx0, ry0, rw, rh) = self.boss_arena_rect();
        let (rcx, rcy) = (rx0 + rw * Fixed::HALF, ry0 + rh * Fixed::HALF);
        self.boss_arena.spotlight = BossSpotlight {
            active: true,
            x: rcx,
            y: rcy,
            radius: Fixed::from_int(105),
            twin_active: false,
            twin_x: rcx,
            twin_y: rcy,
            phase: Fixed::ZERO,
        };
    }

    /// Polar sector classification for `PieChartOverlord` centered at `(bx, by)`:
    /// - `Some(0)` = Cyan Safe `[0, safe_span_deg)`
    /// - `Some(1)` = Gold Greed-Trap `[safe_span_deg, safe_span_deg + gold_span_deg)`
    /// - `Some(2)` = Magenta Danger `[safe_span_deg + gold_span_deg, 360)`
    /// - `None` if outside `pie.radius` or inside dead-center `< 22u`.
    pub fn pie_sector_at(&self, bx: Fixed, by: Fixed, x: Fixed, y: Fixed) -> Option<u8> {
        let pie = &self.boss_arena.pie;
        let d = dist(bx, by, x, y);
        if d < Fixed::from_int(22) || d > pie.radius {
            return None;
        }
        let world_ang = Fixed::atan2(y - by, x - bx);
        let tau = Fixed::PI * 2;
        let mut rel = world_ang - self.boss_arena.pie_angle;
        while rel < Fixed::ZERO {
            rel += tau;
        }
        while rel >= tau {
            rel -= tau;
        }
        let deg = rel * Fixed::from_int(180) / Fixed::PI;
        if deg < pie.safe_span_deg {
            Some(0)
        } else if deg < pie.safe_span_deg + pie.gold_span_deg {
            Some(1)
        } else {
            Some(2)
        }
    }

    /// Record an `ApprovalZone` dome block ripple and emit a throttled chime SFX.
    pub(crate) fn trigger_approval_block(&mut self) {
        if self.boss_arena.approval_block_flash <= Fixed::from_ratio(1, 5) {
            self.emit(SimEvent::BossDomeChime);
        }
        self.boss_arena.approval_block_flash = Fixed::from_ratio(7, 20);
    }

    /// World angles (radians) of the 3 live sector divider spokes for `PieChartOverlord`
    /// using the smooth ratcheted `pie_visual_safe_span_deg` for zero-pop presentation.
    pub fn pie_visual_divider_angles(&self) -> [Fixed; 3] {
        let base = self.boss_arena.pie_angle;
        let safe_rad = super::deg_to_rad(self.pie_visual_safe_span_deg);
        let gold_rad = super::deg_to_rad(self.boss_arena.pie.gold_span_deg);
        [base, base + safe_rad, base + safe_rad + gold_rad]
    }

    /// World angles (radians) of the 3 live sector divider spokes for `PieChartOverlord`.
    pub fn pie_divider_angles(&self) -> [Fixed; 3] {
        let base = self.boss_arena.pie_angle;
        let safe_rad = super::deg_to_rad(self.boss_arena.pie.safe_span_deg);
        let gold_rad = super::deg_to_rad(self.boss_arena.pie.gold_span_deg);
        [base, base + safe_rad, base + safe_rad + gold_rad]
    }

    /// Starts the next Pie Chart sector charge immediately if idle (used by `MoveKind::PieSector`
    /// and the PieChartOverlord cycle loop).
    pub(crate) fn trigger_pie_sector_charge(&mut self, phase: u8) {
        let pie = &mut self.boss_arena.pie;
        if !pie.active || pie.active_wedge != 0 {
            return;
        }
        if pie.cycle_count >= 2 {
            pie.active_wedge = 2; // Gold Greed-Trap flips red!
            pie.cycle_count = 0;
        } else {
            pie.active_wedge = 1; // Magenta Danger sector!
            pie.cycle_count = pie.cycle_count.saturating_add(1);
        }
        let total = match phase {
            0 => Fixed::from_ratio(6, 5),   // 1.20s
            1 => Fixed::from_ratio(11, 10), // 1.10s
            _ => Fixed::from_ratio(19, 20), // 0.95s
        };
        pie.charge_total = total;
        pie.charge_timer = total;
        self.pie_warn_tick_bucket = 0;
        self.emit(SimEvent::BossPieCue { ratchet: false });
    }

    /// True when `(x, y)` stands inside KunIdol's moving neon Stage Spotlight(s).
    pub fn in_stage_spotlight(&self, x: Fixed, y: Fixed) -> bool {
        let s = &self.boss_arena.spotlight;
        if !s.active {
            return false;
        }
        if dist(x, y, s.x, s.y) <= s.radius {
            return true;
        }
        s.twin_active && dist(x, y, s.twin_x, s.twin_y) <= s.radius
    }

    /// Per-frame Boss arena tick: Debt Collector overflow timer, DPS window decay,
    /// BSOD Stagger countdown, Butcher pillar-crash counterplay, Golem occluded
    /// laser, ProdOutage blackout & server rollback, Burnout heat, Tyrant KPI
    /// checkerboard, MergeHell 5s rebase sync-kill, and Collector Interest Chain.
    pub(crate) fn update_boss_arena(&mut self, dt: Fixed) {
        if self.boss_arena.pending_clear_bullets {
            self.clear_enemy_bullets();
        }
        self.boss_arena.weakpoint_cd = (self.boss_arena.weakpoint_cd - dt).max(Fixed::ZERO);
        self.boss_arena.approval_block_flash =
            (self.boss_arena.approval_block_flash - dt).max(Fixed::ZERO);
        self.frog_rebound_flash = (self.frog_rebound_flash - dt).max(Fixed::ZERO);
        self.alarm_rebound_flash = (self.alarm_rebound_flash - dt).max(Fixed::ZERO);
        let in_approval_now = self.player_in_approval_zone();
        if in_approval_now && !self.was_in_approval_zone {
            self.emit(SimEvent::BossDomeChime);
        }
        self.was_in_approval_zone = in_approval_now;
        self.boss_arena.kun_rebound_flash =
            (self.boss_arena.kun_rebound_flash - dt).max(Fixed::ZERO);
        self.boss_arena.scope_peel_flash = (self.boss_arena.scope_peel_flash - dt).max(Fixed::ZERO);
        self.boss_arena.brood_backlash_flash =
            (self.boss_arena.brood_backlash_flash - dt).max(Fixed::ZERO);
        self.boss_arena.cool_quench_flash =
            (self.boss_arena.cool_quench_flash - dt).max(Fixed::ZERO);
        self.boss_arena.cryo_shatter_flash =
            (self.boss_arena.cryo_shatter_flash - dt).max(Fixed::ZERO);
        self.boss_arena.merge_mirror_flash =
            (self.boss_arena.merge_mirror_flash - dt).max(Fixed::ZERO);
        self.boss_arena.lights_on_flash = (self.boss_arena.lights_on_flash - dt).max(Fixed::ZERO);
        self.boss_arena.rack_repaired_flash =
            (self.boss_arena.rack_repaired_flash - dt).max(Fixed::ZERO);
        self.boss_arena.pay_raise_blast_flash =
            (self.boss_arena.pay_raise_blast_flash - dt).max(Fixed::ZERO);
        self.boss_arena.chain_break_flash =
            (self.boss_arena.chain_break_flash - dt).max(Fixed::ZERO);
        self.boss_arena.market_flip_flash =
            (self.boss_arena.market_flip_flash - dt).max(Fixed::ZERO);
        self.boss_arena.glitch_morph_flash =
            (self.boss_arena.glitch_morph_flash - dt).max(Fixed::ZERO);
        self.boss_arena.shard_break_flash =
            (self.boss_arena.shard_break_flash - dt).max(Fixed::ZERO);
        self.boss_arena.void_rift_tick_cd =
            (self.boss_arena.void_rift_tick_cd - dt).max(Fixed::ZERO);
        // 1. Tech Debt 100% OVERFLOW -> Debt Collector spawns after 3s alarm countdown!
        if self.sandbox.active || self.debt.pct < 100 || self.live_collector() {
            self.boss_arena.collector_countdown = Fixed::ZERO;
        } else if !self.cinematic {
            self.boss_arena.collector_countdown =
                (self.boss_arena.collector_countdown + dt).min(AUDIT_DELAY);
            if self.boss_arena.collector_countdown >= AUDIT_DELAY {
                self.spawn_debt_collector();
            }
        }

        // 2. Decay ring slot lock from Debt Collector Interest Chain.
        if !self.cinematic && self.boss_arena.locked_ring_slot.is_some() {
            self.boss_arena.locked_slot_timer =
                (self.boss_arena.locked_slot_timer - dt).max(Fixed::ZERO);
            if self.boss_arena.locked_slot_timer <= Fixed::ZERO {
                self.release_chain();
            }
        }

        // 3. Per-boss timers: phase_invuln, stagger_timer, sliding DPS window decay.
        let mut live_boss_idx: Option<usize> = None;
        let mut brood = None;
        let mut burnout = None;
        let mut merge_head = None;
        let mut merge_incoming = None;
        let mut nasdaq_idx = None;
        let mut pie_idx = None;
        let mut kun_idx = None;
        let mut milk_frog_idx = None;
        let mut golem_idx = None;
        let mut tyrant_idx = None;
        let mut void404_idx = None;
        let mut monolith_idx = None;
        for i in 0..self.enemies.len() {
            if !self.enemies[i].alive || self.enemies[i].hp <= Fixed::ZERO {
                continue;
            }
            if !self.enemies[i].guarded_boss() {
                continue;
            }
            if self.boss_uid == Some(self.enemies[i].uid) || live_boss_idx.is_none() {
                live_boss_idx = Some(i);
            }
            match (self.enemies[i].boss_role, self.enemies[i].kind) {
                (BossRole::Standard, EnemyId::Brood) => brood = Some(i),
                (BossRole::Standard, EnemyId::TheBurnout) => burnout = Some(i),
                (BossRole::Standard, EnemyId::MergeHell) => merge_head = Some(i),
                (BossRole::MergeIncoming, _) => merge_incoming = Some(i),
                (BossRole::NasdaqBehemoth, _) => nasdaq_idx = Some(i),
                (BossRole::Undefined404, _) => void404_idx = Some(i),
                (BossRole::LegacyMonolith, _) => monolith_idx = Some(i),
                (BossRole::Standard, EnemyId::PieChartOverlord) => pie_idx = Some(i),
                (BossRole::Standard, EnemyId::KunIdol) => kun_idx = Some(i),
                (BossRole::Standard, EnemyId::MilkFrogKing) => milk_frog_idx = Some(i),
                (BossRole::Standard, EnemyId::Golem) => golem_idx = Some(i),
                (BossRole::Standard, EnemyId::Tyrant) => tyrant_idx = Some(i),
                _ => {}
            }
            // The phase shield overlaps the camera move. Beyond that shield,
            // watching a shot must neither spend a break nor refill the budget.
            let shield = self.enemies[i].phase_invuln;
            let active = if self.cinematic { dt.min(shield) } else { dt };
            self.enemies[i].phase_invuln = (shield - dt).max(Fixed::ZERO);
            self.enemies[i].stagger_timer =
                (self.enemies[i].stagger_timer - active).max(Fixed::ZERO);
            let decay = self.pressure_rate(i) * active;
            self.enemies[i].dps_window = (self.enemies[i].dps_window - decay).max(Fixed::ZERO);

            if self.cinematic {
                continue;
            }

            // Butcher P2 counterplay: if Butcher dashes into a SupportPillar -> shatter & BSOD Stagger!
            if self.enemies[i].kind == EnemyId::Butcher && self.enemies[i].state == AiState::Dash {
                let (bx, by, br) = (self.enemies[i].x, self.enemies[i].y, self.enemies[i].radius);
                let mut crashed = None;
                for n in &mut self.boss_arena.nodes {
                    if n.active
                        && n.kind == BossNodeKind::SupportPillar
                        && dist(bx, by, n.x, n.y) <= br + n.radius
                    {
                        n.active = false;
                        crashed = Some((n.x, n.y));
                        break;
                    }
                }
                if let Some((px, py)) = crashed {
                    self.emit(SimEvent::Explosion {
                        x: px,
                        y: py,
                        radius: Fixed::from_int(110),
                        friendly: false,
                    });
                    self.trigger_boss_stagger(i, BOSS_STAGGER_DURATION);
                }
            }

            // Golem cover-shatter: if Golem crashes into a StonePillar in P3+, shatter
            // it into a 5-shard directional rock shrapnel cone!
            if self.enemies[i].kind == EnemyId::Golem
                && self.enemies[i].boss_role == BossRole::Standard
                && self.enemies[i].phase >= 2
                && self.enemies[i].state == AiState::Dash
            {
                let (gx, gy, gr) = (self.enemies[i].x, self.enemies[i].y, self.enemies[i].radius);
                let mut hit_rock = None;
                for n in &mut self.boss_arena.nodes {
                    if n.active
                        && n.kind == BossNodeKind::StonePillar
                        && dist(gx, gy, n.x, n.y) <= gr + n.radius
                    {
                        n.active = false;
                        hit_rock = Some((n.x, n.y));
                        break;
                    }
                }
                if let Some((rx, ry)) = hit_rock {
                    self.emit(SimEvent::Explosion {
                        x: rx,
                        y: ry,
                        radius: Fixed::from_int(96),
                        friendly: false,
                    });
                    let base = Fixed::atan2(ry - gy, rx - gx);
                    let dmg = self.enemy_damage(&self.enemies[i]) * Fixed::from_ratio(3, 5);
                    for k in -2..=2i32 {
                        let a = base + Fixed::from_ratio(k * 22, 100);
                        self.spawn_enemy_shot(
                            rx,
                            ry,
                            a,
                            Fixed::from_int(310),
                            dmg,
                            ProjStyle::BigOrb,
                        );
                    }
                    self.add_shield(Fixed::from_int(6));
                }
            }
        }

        let Some(bi) = live_boss_idx else {
            if self.boss_arena.blackout
                || self.boss_arena.laser.active
                || self.boss_arena.board.active
                || self.boss_arena.pie.active
                || self.boss_arena.spotlight.active
                || self.boss_arena.pillar_shatter_warn > Fixed::ZERO
                || self.boss_arena.planted_swords.iter().any(|s| s.active)
                || self.boss_arena.void_rifts.iter().any(|r| r.active)
                || self.boss_arena.sql_grid.active
            {
                self.reset_boss_arena();
            }
            return;
        };

        if self.cinematic {
            return;
        }

        self.guide_stamp(dt);

        // 4. Periodic signature gimmick spawning per live boss.
        let kind = self.enemies[bi].kind;
        let role = self.enemies[bi].boss_role;
        let phase = self.enemies[bi].phase;
        let (bx, by) = (self.enemies[bi].x, self.enemies[bi].y);
        let staggered =
            self.enemies[bi].stagger_timer > Fixed::ZERO || self.enemies[bi].merge_frozen();

        self.boss_arena.gimmick_timer -= dt;
        if !staggered && self.boss_arena.gimmick_timer <= Fixed::ZERO {
            if role == BossRole::DebtCollector {
                self.boss_arena.gimmick_timer = Fixed::from_int(6);
                let (px, py) = (self.player.x, self.player.y);
                let dmg = self.enemy_damage(&self.enemies[bi]);
                // 1) Tracking Audit Red Stamp ("审计红章") slams player's position (+2nd stamp on repeats)!
                self.stamp_hazard(px, py, dmg, SkyKind::AuditStamp);
                if self.debt.collectors_defeated >= 1 {
                    let ox = self.rng.range(Fixed::from_int(-110), Fixed::from_int(110));
                    let oy = self.rng.range(Fixed::from_int(-110), Fixed::from_int(110));
                    self.stamp_hazard(px + ox, py + oy, dmg, SkyKind::AuditStamp);
                }
                // 2) A bill drone gives the player a counter even before
                // impact. If no node slot is available only fire normal orbs.
                self.spawn_bill_drone(bx, by);
                self.fire_interest_chains(bi);
            } else if role == BossRole::NasdaqBehemoth {
                self.boss_arena.gimmick_timer = Fixed::from_ratio(11, 2);
                let (rx0, ry0, rw, rh) = self.boss_arena_rect();
                let (rcx, rcy) = (rx0 + rw * Fixed::HALF, ry0 + rh * Fixed::HALF);
                let pad = Fixed::from_int(80);
                let ax = (rcx + self.rng.range(Fixed::from_int(-180), Fixed::from_int(180)))
                    .clamp(rx0 + pad, rx0 + rw - pad);
                let ay = (rcy + self.rng.range(Fixed::from_int(-120), Fixed::from_int(120)))
                    .clamp(ry0 + pad, ry0 + rh - pad);
                self.spawn_boss_node(BossNode {
                    active: true,
                    kind: BossNodeKind::PayRaisePack,
                    x: ax,
                    y: ay,
                    radius: Fixed::from_int(26),
                    hp: Fixed::ONE,
                    max_hp: Fixed::ONE,
                    timer: Fixed::from_int(9),
                    aux: Fixed::ZERO,
                });
                self.spawn_bill_drone(bx, by);
                if phase >= 1 {
                    self.fire_interest_chains(bi);
                }
                self.stamp_hazard(
                    self.player.x,
                    self.player.y,
                    Fixed::from_int(18),
                    SkyKind::AuditStamp,
                );
            } else if role == BossRole::Undefined404 {
                // Out-of-bounds memory shapeshift every 6.0s! Prefers defeated bosses from this run.
                self.boss_arena.gimmick_timer = Fixed::from_int(6);
                self.morph_undefined_404(bi);
                if self.enemies[bi].phase >= 2 || self.enemies[bi].hp * 4 <= self.enemies[bi].max_hp
                {
                    let (rx0, ry0, rw, rh) = self.boss_arena_rect();
                    self.trigger_404_void_storm(rx0, ry0, rw, rh, Fixed::from_int(80));
                }
            } else if role == BossRole::LegacyMonolith {
                // LegacyMonolith: re-deploy 3 linked DB Shards when shattered + fire orthogonal SQL Table-Lock grid!
                self.boss_arena.gimmick_timer = Fixed::from_ratio(11, 2);
                let active_shards = self
                    .boss_arena
                    .nodes
                    .iter()
                    .filter(|n| n.active && n.kind == BossNodeKind::DbShard)
                    .count();
                if active_shards == 0 {
                    self.spawn_db_shards(bx, by, Fixed::from_ratio(1, 2));
                }
                self.trigger_sql_grid_lock(phase, phase >= 2);
            } else {
                let (rx0, ry0, rw, rh) = self.boss_arena_rect();
                let (rcx, rcy) = (rx0 + rw * Fixed::HALF, ry0 + rh * Fixed::HALF);
                let pad = Fixed::from_int(80);
                match kind {
                    EnemyId::TheDeadline => {
                        self.boss_arena.gimmick_timer = if phase >= 2 {
                            Fixed::from_ratio(9, 2)
                        } else {
                            Fixed::from_int(6)
                        };
                        // Refresh 2 green Approval Safe Zones (stand inside for immunity!)
                        // and launch a Gantt Sweep (P1) or Midnight Pendulum (P2+) laser!
                        for side in [-1i32, 1i32] {
                            let ax = (rcx
                                + Fixed::from_int(side * 160)
                                + self.rng.range(Fixed::from_int(-50), Fixed::from_int(50)))
                            .clamp(rx0 + pad, rx0 + rw - pad);
                            let ay = (rcy
                                + self.rng.range(Fixed::from_int(-110), Fixed::from_int(110)))
                            .clamp(ry0 + pad, ry0 + rh - pad);
                            self.spawn_boss_node(BossNode {
                                active: true,
                                kind: BossNodeKind::ApprovalZone,
                                x: ax,
                                y: ay,
                                radius: Fixed::from_int(74),
                                hp: Fixed::ONE,
                                max_hp: Fixed::ONE,
                                timer: Fixed::from_int(5),
                                aux: Fixed::ZERO,
                            });
                        }
                        if !self.boss_arena.laser.active {
                            let aim = Fixed::atan2(self.player.y - by, self.player.x - bx)
                                - Fixed::from_ratio(3, 5);
                            let pendulum = phase >= 1;
                            self.boss_arena.laser_uid = Some(self.enemies[bi].uid);
                            self.boss_arena.laser = BossLaser {
                                active: true,
                                origin_x: bx,
                                origin_y: by,
                                angle: aim,
                                angular_vel: if pendulum {
                                    Fixed::from_ratio(13, 10)
                                } else {
                                    Fixed::from_ratio(9, 10)
                                },
                                charge_timer: Fixed::from_ratio(7, 5),
                                active_timer: if pendulum {
                                    Fixed::from_ratio(18, 5)
                                } else {
                                    Fixed::from_ratio(16, 5)
                                },
                                length: Fixed::from_int(860),
                                width: Fixed::from_int(20),
                                tick_cd: Fixed::ZERO,
                                oscillate: pendulum,
                                half_time: if pendulum {
                                    Fixed::from_ratio(9, 5)
                                } else {
                                    Fixed::ZERO
                                },
                            };
                        }
                    }
                    EnemyId::ScopeCreep => {
                        self.boss_arena.gimmick_timer = Fixed::from_ratio(9, 2);
                        self.spawn_scope_sticky_note(bx, by, phase);
                    }
                    EnemyId::Brood => {
                        self.boss_arena.gimmick_timer = Fixed::from_int(7);
                        let live_eggs = self
                            .boss_arena
                            .nodes
                            .iter()
                            .filter(|n| n.active && n.kind == BossNodeKind::BugEgg)
                            .count();
                        let to_spawn = 4usize.saturating_sub(live_eggs).min(3);
                        for k in 0..to_spawn {
                            let a = Fixed::from_int(k as i32 * 2) * Fixed::PI / 3
                                + self.rng.range(Fixed::ZERO, Fixed::HALF);
                            let ex = (bx + Fixed::cos_rad(a) * Fixed::from_int(175))
                                .clamp(rx0 + pad, rx0 + rw - pad);
                            let ey = (by + Fixed::sin_rad(a) * Fixed::from_int(135))
                                .clamp(ry0 + pad, ry0 + rh - pad);
                            self.spawn_boss_node(BossNode {
                                active: true,
                                kind: BossNodeKind::BugEgg,
                                x: ex,
                                y: ey,
                                radius: Fixed::from_int(20),
                                hp: Fixed::from_int(40),
                                max_hp: Fixed::from_int(40),
                                timer: Fixed::from_int(10),
                                aux: Fixed::ZERO,
                            });
                        }
                    }
                    EnemyId::TheBurnout => {
                        self.boss_arena.gimmick_timer = Fixed::from_int(7);
                        let cool_n = self
                            .boss_arena
                            .nodes
                            .iter()
                            .filter(|n| n.active && n.kind == BossNodeKind::CoolZone)
                            .count();
                        if cool_n < 2 {
                            self.spawn_boss_node(BossNode {
                                active: true,
                                kind: BossNodeKind::CoolZone,
                                x: (bx + Fixed::from_int(130)).clamp(rx0 + pad, rx0 + rw - pad),
                                y: by.clamp(ry0 + pad, ry0 + rh - pad),
                                radius: Fixed::from_int(68),
                                hp: Fixed::ONE,
                                max_hp: Fixed::ONE,
                                timer: Fixed::from_int(12),
                                aux: Fixed::from_int(cool_n as i32) * Fixed::PI,
                            });
                        }
                        if phase >= 1
                            && !self
                                .boss_arena
                                .nodes
                                .iter()
                                .any(|n| n.active && n.kind == BossNodeKind::CryoCooler)
                        {
                            let cx = (rcx
                                + self.rng.range(Fixed::from_int(-170), Fixed::from_int(170)))
                            .clamp(rx0 + pad, rx0 + rw - pad);
                            let cy = (rcy
                                + self.rng.range(Fixed::from_int(-110), Fixed::from_int(110)))
                            .clamp(ry0 + pad, ry0 + rh - pad);
                            self.spawn_boss_node(BossNode {
                                active: true,
                                kind: BossNodeKind::CryoCooler,
                                x: cx,
                                y: cy,
                                radius: Fixed::from_int(24),
                                hp: Fixed::from_int(60),
                                max_hp: Fixed::from_int(60),
                                timer: Fixed::ZERO,
                                aux: Fixed::ZERO,
                            });
                        }
                    }
                    EnemyId::Golem => {
                        self.boss_arena.gimmick_timer = Fixed::from_int(9);
                        let pillars = self
                            .boss_arena
                            .nodes
                            .iter()
                            .filter(|n| n.active && n.kind == BossNodeKind::StonePillar)
                            .count();
                        if pillars < 3 && self.boss_arena.pillar_shatter_warn <= Fixed::ZERO {
                            self.spawn_golem_boulders(bx, by);
                        } else if phase >= 1 && !self.boss_arena.laser.active {
                            self.start_golem_laser(bi);
                        }
                    }
                    EnemyId::ProdOutage => {
                        self.boss_arena.gimmick_timer = Fixed::from_int(8);
                        if self.unfixed_server_racks() == 0 {
                            self.clear_repaired_racks();
                            self.boss_arena.blackout = true;
                            self.spawn_server_racks();
                        }
                    }
                    EnemyId::Tyrant if phase == 1 => {
                        self.boss_arena.gimmick_timer = Fixed::from_int(6);
                        if !self
                            .boss_arena
                            .nodes
                            .iter()
                            .any(|n| n.active && n.kind == BossNodeKind::ApprovalZone)
                        {
                            self.open_approval();
                        }
                    }
                    EnemyId::Tyrant if phase >= 2 => {
                        self.boss_arena.gimmick_timer = Fixed::from_int(8);
                        let ax = (rcx
                            + self.rng.range(Fixed::from_int(-200), Fixed::from_int(200)))
                        .clamp(rx0 + pad, rx0 + rw - pad);
                        let ay = (rcy
                            + self.rng.range(Fixed::from_int(-140), Fixed::from_int(140)))
                        .clamp(ry0 + pad, ry0 + rh - pad);
                        self.spawn_boss_node(BossNode {
                            active: true,
                            kind: BossNodeKind::PayRaisePack,
                            x: ax,
                            y: ay,
                            radius: Fixed::from_int(26),
                            hp: Fixed::ONE,
                            max_hp: Fixed::ONE,
                            timer: Fixed::from_int(9),
                            aux: Fixed::ZERO,
                        });
                    }
                    EnemyId::KunIdol => {
                        self.boss_arena.gimmick_timer = Fixed::from_int(7);
                        let live_balls = self
                            .boss_arena
                            .nodes
                            .iter()
                            .filter(|n| n.active && n.kind == BossNodeKind::GoldenBall)
                            .count();
                        let cap = if phase >= 2 { 2 } else { 1 };
                        if live_balls < cap {
                            self.spawn_golden_ball(
                                bx,
                                by,
                                Fixed::from_int(live_balls as i32) * Fixed::PI,
                            );
                        }
                    }
                    EnemyId::MilkFrogKing => {
                        self.boss_arena.gimmick_timer = Fixed::from_int(8);
                        let live_totems = self
                            .boss_arena
                            .nodes
                            .iter()
                            .filter(|n| n.active && n.kind == BossNodeKind::FrogTotem)
                            .count();
                        if phase >= 1 && live_totems == 0 {
                            self.spawn_frog_totems(rcx, rcy, rx0, ry0, rw, rh, pad);
                        }
                    }
                    EnemyId::PieChartOverlord => {
                        self.boss_arena.gimmick_timer = Fixed::from_ratio(13, 2);
                        let live_pies = self
                            .boss_arena
                            .nodes
                            .iter()
                            .filter(|n| n.active && n.kind == BossNodeKind::PieSlice)
                            .count();
                        if live_pies < 3 {
                            self.spawn_pie_slices(
                                bx,
                                by,
                                if phase >= 1 { 2 } else { 1 },
                                rx0,
                                ry0,
                                rw,
                                rh,
                                pad,
                            );
                        }
                    }
                    _ => {
                        self.boss_arena.gimmick_timer = Fixed::from_int(5);
                    }
                }
            }
        }

        // 4b. ScopeCreep P2+: periodically respawn a Golden P0 Urgent note (~11s)
        //     whenever none is live so "金色P0急件" stays interactive all phase.
        if !staggered && role == BossRole::Standard && kind == EnemyId::ScopeCreep && phase >= 1 {
            let has_gold = self
                .boss_arena
                .nodes
                .iter()
                .any(|n| n.active && n.kind == BossNodeKind::GoldStickyNote);
            if has_gold {
                self.boss_arena.gold_note_cd = Fixed::from_int(11);
            } else {
                self.boss_arena.gold_note_cd -= dt;
                if self.boss_arena.gold_note_cd <= Fixed::ZERO {
                    let (rx0, ry0, rw, rh) = self.boss_arena_rect();
                    self.spawn_gold_sticky_note(bx, by, rx0, ry0, rw, rh, Fixed::from_int(72));
                    self.boss_arena.gold_note_cd = Fixed::from_int(11);
                }
            }
        }

        // 5. Update active BossNodes (BugEgg hatches, Burnout CoolZones, ProdOutage ServerRack rollback, PayRaisePack).
        let (px, py) = (self.player.x, self.player.y);
        let mut in_cool_zone = false;
        let mut repaired_rack_pos: Option<(Fixed, Fixed)> = None;
        let mut pay_raise_blast_pos: Option<(Fixed, Fixed)> = None;
        for ni in 0..MAX_BOSS_NODES {
            if !self.boss_arena.nodes[ni].active {
                continue;
            }
            match self.boss_arena.nodes[ni].kind {
                BossNodeKind::ApprovalZone => {
                    self.boss_arena.nodes[ni].timer -= dt;
                    if self.boss_arena.nodes[ni].timer <= Fixed::ZERO {
                        self.boss_arena.nodes[ni].active = false;
                    }
                }
                BossNodeKind::BugEgg => {
                    self.boss_arena.nodes[ni].timer -= dt;
                    if self.boss_arena.nodes[ni].timer <= Fixed::ZERO {
                        let (ex, ey) = (self.boss_arena.nodes[ni].x, self.boss_arena.nodes[ni].y);
                        self.boss_arena.nodes[ni].active = false;
                        self.spawn_enemy(EnemyId::Runner, ex, ey, true);
                    }
                }
                BossNodeKind::CoolZone => {
                    if let Some(i) = burnout
                        && self.enemies[i].phase >= 1
                    {
                        let (bx, by) = (self.enemies[i].x, self.enemies[i].y);
                        // Orbit Boss at 140u in P2+ ("贴身冰美式")!
                        let (bw, bh) = self.world_bounds();
                        self.boss_arena.nodes[ni].aux += Fixed::from_ratio(9, 10) * dt;
                        let a = self.boss_arena.nodes[ni].aux;
                        self.boss_arena.nodes[ni].x = (bx
                            + Fixed::cos_rad(a) * Fixed::from_int(140))
                        .clamp(Fixed::from_int(60), bw - Fixed::from_int(60));
                        self.boss_arena.nodes[ni].y = (by
                            + Fixed::sin_rad(a) * Fixed::from_int(140))
                        .clamp(Fixed::from_int(60), bh - Fixed::from_int(60));
                    } else {
                        // In P1, stationary cooling pads expire and relocate cleanly.
                        self.boss_arena.nodes[ni].timer -= dt;
                        if self.boss_arena.nodes[ni].timer <= Fixed::ZERO {
                            self.boss_arena.nodes[ni].active = false;
                            continue;
                        }
                    }
                    if dist(
                        px,
                        py,
                        self.boss_arena.nodes[ni].x,
                        self.boss_arena.nodes[ni].y,
                    ) <= self.boss_arena.nodes[ni].radius
                    {
                        in_cool_zone = true;
                    }
                }
                BossNodeKind::ServerRack => {
                    if self.boss_arena.nodes[ni].aux < Fixed::ONE {
                        if dist(
                            px,
                            py,
                            self.boss_arena.nodes[ni].x,
                            self.boss_arena.nodes[ni].y,
                        ) <= Fixed::from_int(84)
                        {
                            self.boss_arena.nodes[ni].timer += dt;
                            if self.boss_arena.nodes[ni].timer >= Fixed::from_ratio(3, 2) {
                                self.boss_arena.nodes[ni].aux = Fixed::ONE;
                                repaired_rack_pos = Some((
                                    self.boss_arena.nodes[ni].x,
                                    self.boss_arena.nodes[ni].y,
                                ));
                            }
                        } else {
                            self.boss_arena.nodes[ni].timer = (self.boss_arena.nodes[ni].timer
                                - dt * Fixed::HALF)
                                .max(Fixed::ZERO);
                        }
                    }
                }
                BossNodeKind::PayRaisePack => {
                    self.boss_arena.nodes[ni].timer -= dt;
                    if dist(
                        px,
                        py,
                        self.boss_arena.nodes[ni].x,
                        self.boss_arena.nodes[ni].y,
                    ) <= self.boss_arena.nodes[ni].radius + self.player.radius
                    {
                        pay_raise_blast_pos =
                            Some((self.boss_arena.nodes[ni].x, self.boss_arena.nodes[ni].y));
                        self.boss_arena.nodes[ni].active = false;
                        self.player.shield = self.player.max_shield;
                        self.active.root_mode_timer = Fixed::from_int(5);
                    } else if self.boss_arena.nodes[ni].timer <= Fixed::ZERO {
                        self.boss_arena.nodes[ni].active = false;
                    }
                }
                BossNodeKind::AlarmNode => {
                    self.boss_arena.nodes[ni].timer += dt;
                    if dist(
                        px,
                        py,
                        self.boss_arena.nodes[ni].x,
                        self.boss_arena.nodes[ni].y,
                    ) <= self.boss_arena.nodes[ni].radius + self.player.radius
                    {
                        let (nx, ny) = (self.boss_arena.nodes[ni].x, self.boss_arena.nodes[ni].y);
                        self.boss_arena.nodes[ni].active = false;
                        self.on_boss_node_destroyed(BossNodeKind::AlarmNode, nx, ny);
                    }
                }
                BossNodeKind::DbShard => {
                    // LegacyMonolith DbShards slowly orbit the mainframe and fire emerald prism bolts!
                    if let Some(mi) = self.boss_node_owner(BossNodeKind::DbShard)
                        && self.enemies[mi].stagger_timer <= Fixed::ZERO
                    {
                        let (mx, my) = (self.enemies[mi].x, self.enemies[mi].y);
                        let (rx0, ry0, rw, rh) = self.boss_arena_rect();
                        let pad = Fixed::from_int(56);
                        let angle = self.enemies[mi].anim * Fixed::from_ratio(42, 100)
                            + self.boss_arena.nodes[ni].aux * Fixed::from_int(2) * Fixed::PI / 3;
                        let sx = (mx + Fixed::cos_rad(angle) * Fixed::from_int(185))
                            .clamp(rx0 + pad, rx0 + rw - pad);
                        let sy = (my + Fixed::sin_rad(angle) * Fixed::from_int(140))
                            .clamp(ry0 + pad, ry0 + rh - pad);
                        self.boss_arena.nodes[ni].x = sx;
                        self.boss_arena.nodes[ni].y = sy;
                        self.boss_arena.nodes[ni].timer += dt;
                        if !self.cinematic
                            && self.boss_arena.nodes[ni].timer >= Fixed::from_ratio(13, 5)
                        {
                            self.boss_arena.nodes[ni].timer = Fixed::ZERO;
                            let aim = Fixed::atan2(py - sy, px - sx);
                            let dmg =
                                self.enemy_damage(&self.enemies[mi]) * Fixed::from_ratio(9, 20);
                            self.spawn_enemy_shot(
                                sx,
                                sy,
                                aim,
                                Fixed::from_int(260),
                                dmg,
                                ProjStyle::Star,
                            );
                        }
                    }
                }
                BossNodeKind::GoldenBall => {
                    // Orbits KunIdol strictly inside the locked boss arena rect!
                    if let Some(ki) = self.boss_node_owner(BossNodeKind::GoldenBall) {
                        let (kx, ky) = (self.enemies[ki].x, self.enemies[ki].y);
                        let (rx0, ry0, rw, rh) = self.boss_arena_rect();
                        let pad = Fixed::from_int(42);
                        self.boss_arena.nodes[ni].aux += Fixed::from_ratio(17, 10) * dt;
                        let a = self.boss_arena.nodes[ni].aux;
                        self.boss_arena.nodes[ni].x = (kx
                            + Fixed::cos_rad(a) * Fixed::from_int(155))
                        .clamp(rx0 + pad, rx0 + rw - pad);
                        self.boss_arena.nodes[ni].y = (ky
                            + Fixed::sin_rad(a) * Fixed::from_int(120))
                        .clamp(ry0 + pad, ry0 + rh - pad);
                    }
                    self.boss_arena.nodes[ni].timer -= dt;
                    if self.boss_arena.nodes[ni].timer <= Fixed::ZERO {
                        self.boss_arena.nodes[ni].active = false;
                    }
                }
                BossNodeKind::PieSlice => {
                    // Untouched Empty Promise Pie Slices expire into a golden-magenta
                    // hype blast after 4.5s — shoot them first to backfire onto the Overlord!
                    self.boss_arena.nodes[ni].timer -= dt;
                    if self.boss_arena.nodes[ni].timer <= Fixed::ZERO {
                        let (sx, sy) = (self.boss_arena.nodes[ni].x, self.boss_arena.nodes[ni].y);
                        self.boss_arena.nodes[ni].active = false;
                        self.add_hazard(Hazard {
                            x: sx,
                            y: sy,
                            radius: Fixed::from_int(92),
                            delay: Fixed::from_ratio(1, 3),
                            total: Fixed::from_ratio(1, 3),
                            damage: Fixed::from_int(14),
                            kind: HazardKind::Explosion,
                            sky: None,
                            palm: false,
                            prop_ambush: false,
                        });
                    }
                }
                _ => {}
            }
        }
        if let Some((rx, ry)) = repaired_rack_pos
            && let Some(bi) = self.boss_node_owner(BossNodeKind::ServerRack)
        {
            self.boss_arena.rack_repaired_flash = RACK_REPAIRED_FLASH;
            self.boss_arena.rack_repaired_origin = (rx, ry);
            self.emit(SimEvent::Explosion {
                x: rx,
                y: ry,
                radius: Fixed::from_int(88),
                friendly: false,
            });
            let chunk = self.enemies[bi].max_hp * Fixed::from_ratio(1, 10);
            self.counter_damage(bi, chunk);
            if self.unfixed_server_racks() == 0 {
                self.boss_arena.blackout = false;
                self.boss_arena.lights_on_flash = LIGHTS_ON_FLASH;
                self.trigger_boss_stagger(bi, Fixed::from_int(4));
            }
        }
        if let Some((prx, pry)) = pay_raise_blast_pos {
            // Golden Executive Counter-Wave: wipes nearby enemy bullets within 180u
            // and chunks -6% HP & +35 posture on live Bosses!
            self.boss_arena.pay_raise_blast_flash = PAY_RAISE_BLAST_FLASH;
            self.boss_arena.pay_raise_blast_origin = (prx, pry);
            self.emit(SimEvent::Explosion {
                x: prx,
                y: pry,
                radius: PAY_RAISE_BLAST_RADIUS,
                friendly: false,
            });
            let mut pi = 0;
            while pi < self.projectiles.len() {
                if !self.projectiles[pi].from_player
                    && dist(prx, pry, self.projectiles[pi].x, self.projectiles[pi].y)
                        <= PAY_RAISE_BLAST_RADIUS
                {
                    self.projectiles.swap_remove(pi);
                } else {
                    pi += 1;
                }
            }
            let mut hit_bosses = [0usize; 4];
            let mut hn = 0usize;
            for (ei, e) in self.enemies.iter().enumerate() {
                if e.alive && e.hp > Fixed::ZERO && e.guarded_boss() && hn < hit_bosses.len() {
                    hit_bosses[hn] = ei;
                    hn += 1;
                }
            }
            for &ei in &hit_bosses[..hn] {
                let chunk = self.enemies[ei].max_hp * Fixed::from_ratio(6, 100);
                self.counter_damage(ei, chunk);
                self.add_boss_posture(ei, Fixed::from_int(35));
            }
        }

        // 5b. Golem pre-telegraphed StonePillar fracture countdown -> shatter & respawn in new spots.
        if self.boss_arena.pillar_shatter_warn > Fixed::ZERO {
            if let Some(gi) = golem_idx {
                self.boss_arena.pillar_shatter_warn =
                    (self.boss_arena.pillar_shatter_warn - dt).max(Fixed::ZERO);
                if self.boss_arena.pillar_shatter_warn <= Fixed::ZERO {
                    let (gx, gy) = (self.enemies[gi].x, self.enemies[gi].y);
                    let prev_angle = self
                        .boss_arena
                        .nodes
                        .iter()
                        .find(|n| n.active && n.kind == BossNodeKind::StonePillar)
                        .map(|n| Fixed::atan2(n.y - gy, n.x - gx))
                        .unwrap_or(Fixed::from_ratio(1, 2));
                    self.shatter_golem_boulders(true);
                    self.spawn_golem_boulders_offset(gx, gy, prev_angle + Fixed::PI / 3);
                }
            } else {
                self.boss_arena.pillar_shatter_warn = Fixed::ZERO;
            }
        }

        // 5c. Tyrant planted Judgment Greatswords -> crimson-gold recall straight back toward Tyrant!
        if let Some(ti) = tyrant_idx {
            let (tx, ty) = (self.enemies[ti].x, self.enemies[ti].y);
            let sword_dmg = self.enemy_damage(&self.enemies[ti]) * Fixed::from_ratio(3, 5);
            for si in 0..MAX_PLANTED_SWORDS {
                if !self.boss_arena.planted_swords[si].active {
                    continue;
                }
                self.boss_arena.planted_swords[si].timer =
                    (self.boss_arena.planted_swords[si].timer - dt).max(Fixed::ZERO);
                if self.boss_arena.planted_swords[si].timer <= Fixed::ZERO {
                    let sx = self.boss_arena.planted_swords[si].x;
                    let sy = self.boss_arena.planted_swords[si].y;
                    self.boss_arena.planted_swords[si] = PlantedSword::default();
                    let aim = Fixed::atan2(ty - sy, tx - sx);
                    self.spawn_enemy_shot(
                        sx,
                        sy,
                        aim,
                        Fixed::from_int(460),
                        sword_dmg,
                        ProjStyle::Sword,
                    );
                    self.emit(SimEvent::Explosion {
                        x: sx,
                        y: sy,
                        radius: Fixed::from_int(48),
                        friendly: false,
                    });
                }
            }
        } else if self.boss_arena.planted_swords.iter().any(|s| s.active) {
            self.boss_arena.planted_swords = [PlantedSword::default(); MAX_PLANTED_SWORDS];
        }

        // 6. TheBurnout heat buildup / cooling, Brood P2+ violet coupling laser,
        //    MergeHell live red-cyan Git Conflict Laser Tether, Nasdaq Bull/Bear cycle,
        //    MilkFrogKing cheek-inflate vacuum inhale, and PieChartOverlord sector rotation.
        let was_in_cool_zone = self.boss_arena.player_in_cool_zone;
        self.boss_arena.player_in_cool_zone = in_cool_zone;
        self.boss_arena.coupling_tick_cd = (self.boss_arena.coupling_tick_cd - dt).max(Fixed::ZERO);
        self.boss_arena.tether_cd = (self.boss_arena.tether_cd - dt).max(Fixed::ZERO);
        if self.boss_arena.frog_inhale_timer > Fixed::ZERO {
            if let Some(fi) = milk_frog_idx
                && self.enemies[fi].stagger_timer <= Fixed::ZERO
            {
                let (fx, fy, fr) = (
                    self.enemies[fi].x,
                    self.enemies[fi].y,
                    self.enemies[fi].radius,
                );
                let progress = self.frog_inhale_progress();
                if self.dash.timer <= Fixed::ZERO {
                    let d_f = dist(px, py, fx, fy);
                    if d_f > fr + self.player.radius + Fixed::from_int(8)
                        && d_f <= FROG_INHALE_RADIUS
                    {
                        // Strong radial vacuum pull ramping 85 -> 115 u/s while respecting walls!
                        let pull_speed = Fixed::from_int(85) + progress * Fixed::from_int(30);
                        let pull = pull_speed * dt;
                        let (bw, bh) = self.world_bounds();
                        let pr = self.player.radius;
                        let mob = self.mobility();
                        let ux = (fx - px) / d_f;
                        let uy = (fy - py) / d_f;
                        let tx = (px + ux * pull).clamp(pr, bw - pr);
                        let ty = (py + uy * pull).clamp(pr, bh - pr);
                        if self.tower.shot_path_clear(px, py, tx, ty)
                            && self.tower.fits(tx, ty, pr, mob)
                        {
                            self.player.x = tx;
                            self.player.y = ty;
                        } else if self.tower.shot_path_clear(px, py, tx, py)
                            && self.tower.fits(tx, py, pr, mob)
                        {
                            self.player.x = tx;
                        } else if self.tower.shot_path_clear(px, py, px, ty)
                            && self.tower.fits(px, ty, pr, mob)
                        {
                            self.player.y = ty;
                        }
                    }
                }
                self.boss_arena.frog_inhale_timer =
                    (self.boss_arena.frog_inhale_timer - dt).max(Fixed::ZERO);
                if self.boss_arena.frog_inhale_timer <= Fixed::ZERO {
                    self.boss_arena.frog_inhale_total = Fixed::ZERO;
                    self.erupt_frog_sonic_laugh(fi);
                }
            } else {
                self.boss_arena.frog_inhale_timer = Fixed::ZERO;
                self.boss_arena.frog_inhale_total = Fixed::ZERO;
            }
        }
        if let Some(pi_boss) = pie_idx {
            let (pbx, pby) = (self.enemies[pi_boss].x, self.enemies[pi_boss].y);
            let p_phase = self.enemies[pi_boss].phase;
            let p_staggered = self.enemies[pi_boss].stagger_timer > Fixed::ZERO;
            let (_, _, rw, rh) = self.boss_arena_rect();
            let target_r = (rw.min(rh) * Fixed::from_ratio(58, 100))
                .clamp(Fixed::from_int(320), Fixed::from_int(360));
            self.boss_arena.pie.active = true;
            self.boss_arena.pie.radius = target_r;
            // Smoothly ratchet the visual divider span toward `safe_span_deg` (`95°/s`) so
            // P2/P3 squeezes and PieSlice widenings visibly crank across the floor!
            let target_span = self.boss_arena.pie.safe_span_deg;
            let span_step = Fixed::from_int(95) * dt;
            if self.pie_visual_safe_span_deg > target_span {
                let prev_bucket = (self.pie_visual_safe_span_deg / Fixed::from_int(14)).to_int();
                self.pie_visual_safe_span_deg =
                    (self.pie_visual_safe_span_deg - span_step).max(target_span);
                let next_bucket = (self.pie_visual_safe_span_deg / Fixed::from_int(14)).to_int();
                if next_bucket != prev_bucket {
                    self.emit(SimEvent::BossPieCue { ratchet: true });
                }
            } else if self.pie_visual_safe_span_deg < target_span {
                self.pie_visual_safe_span_deg = (self.pie_visual_safe_span_deg
                    + span_step * Fixed::from_ratio(3, 2))
                .min(target_span);
            }
            self.boss_arena.pie.detonate_flash =
                (self.boss_arena.pie.detonate_flash - dt).max(Fixed::ZERO);
            self.boss_arena.pie.slice_rebound_flash =
                (self.boss_arena.pie.slice_rebound_flash - dt).max(Fixed::ZERO);

            if !p_staggered {
                let rot_speed = match p_phase {
                    0 => Fixed::from_ratio(13, 20), // 0.65 rad/s
                    1 => Fixed::from_ratio(4, 5),   // 0.80 rad/s
                    _ => Fixed::from_ratio(19, 20), // 0.95 rad/s
                };
                self.boss_arena.pie_angle += rot_speed * dt;
                if self.boss_arena.pie_angle >= Fixed::PI * 2 {
                    self.boss_arena.pie_angle -= Fixed::PI * 2;
                }
            }

            let sector = self.pie_sector_at(pbx, pby, px, py);
            let gold_mid_blast = self.boss_arena.pie.detonate_flash > Fixed::ZERO
                && self.boss_arena.pie.detonate_wedge == 2;
            if sector == Some(1) && !gold_mid_blast {
                self.boss_arena.pie.gold_buff_active = true;
                self.boss_arena.pie.coin_drip_cd -= dt;
                if self.boss_arena.pie.coin_drip_cd <= Fixed::ZERO {
                    self.boss_arena.pie.coin_drip_cd = Fixed::from_ratio(7, 10);
                    self.spawn_pickup(super::PickupKind::Material, px, py, 2);
                }
            } else {
                self.boss_arena.pie.gold_buff_active = false;
                self.boss_arena.pie.coin_drip_cd = Fixed::from_ratio(7, 10);
            }

            if !p_staggered {
                if self.boss_arena.pie.active_wedge == 0 {
                    self.boss_arena.pie.cycle_cd -= dt;
                    if self.boss_arena.pie.cycle_cd <= Fixed::ZERO {
                        self.trigger_pie_sector_charge(p_phase);
                    }
                } else {
                    self.boss_arena.pie.charge_timer -= dt;
                    // Accelerating tick-tock warning clicks as Gold Greed-Trap cracks red!
                    if self.boss_arena.pie.active_wedge == 2
                        && self.boss_arena.pie.charge_total > Fixed::ZERO
                    {
                        let prog = (Fixed::ONE
                            - self.boss_arena.pie.charge_timer / self.boss_arena.pie.charge_total)
                            .clamp(Fixed::ZERO, Fixed::ONE);
                        let bucket: u8 = if prog >= Fixed::from_ratio(92, 100) {
                            3
                        } else if prog >= Fixed::from_ratio(78, 100) {
                            2
                        } else if prog >= Fixed::from_ratio(62, 100) {
                            1
                        } else {
                            0
                        };
                        if bucket > self.pie_warn_tick_bucket {
                            self.pie_warn_tick_bucket = bucket;
                            self.emit(SimEvent::BossPieCue { ratchet: true });
                        }
                    }
                    if self.boss_arena.pie.charge_timer <= Fixed::ZERO {
                        let detonated = self.boss_arena.pie.active_wedge;
                        let charge_total = self.boss_arena.pie.charge_total;
                        let pie_radius = self.boss_arena.pie.radius;
                        self.boss_arena.pie.active_wedge = 0;
                        self.boss_arena.pie.charge_timer = Fixed::ZERO;
                        self.boss_arena.pie.detonate_wedge = detonated;
                        self.boss_arena.pie.detonate_flash = Fixed::from_ratio(7, 20);
                        self.boss_arena.pie.cycle_cd = match p_phase {
                            0 => Fixed::from_ratio(11, 10),
                            1 => Fixed::from_ratio(9, 10),
                            _ => Fixed::from_ratio(7, 10),
                        };
                        self.emit(SimEvent::Explosion {
                            x: pbx,
                            y: pby,
                            radius: pie_radius,
                            friendly: false,
                        });
                        self.emit(SimEvent::BossAccent {
                            kind: EnemyId::PieChartOverlord,
                        });
                        let target_sector = if detonated == 1 { 2u8 } else { 1u8 };
                        let dmg = self.enemy_damage(&self.enemies[pi_boss]);
                        if sector == Some(target_sector) {
                            if self.player_in_approval_zone() {
                                self.trigger_approval_block();
                            } else {
                                let blast = Hazard {
                                    x: pbx,
                                    y: pby,
                                    radius: pie_radius,
                                    delay: charge_total,
                                    total: charge_total,
                                    damage: dmg,
                                    kind: HazardKind::BossRing,
                                    sky: Some(SkyKind::PieSlice),
                                    palm: false,
                                    prop_ambush: false,
                                };
                                self.hurt_from(super::Threat::Area(blast), dmg, px, py);
                            }
                        }
                        // Crisp divider spoke pressure shots along the 3 real pie divider lines.
                        let dividers = self.pie_divider_angles();
                        for spoke in dividers {
                            self.spawn_enemy_shot(
                                pbx,
                                pby,
                                spoke,
                                Fixed::from_int(290),
                                dmg * Fixed::HALF,
                                ProjStyle::Star,
                            );
                        }
                    }
                }
            }
        } else if self.boss_arena.pie.active {
            self.boss_arena.pie = BossPieState::default();
            self.pie_visual_safe_span_deg = Fixed::from_int(120);
            self.pie_warn_tick_bucket = 0;
        }
        if let Some(ki_boss) = kun_idx {
            let k_phase = self.enemies[ki_boss].phase;
            let (rx0, ry0, rw, rh) = self.boss_arena_rect();
            let (rcx, rcy) = (rx0 + rw * Fixed::HALF, ry0 + rh * Fixed::HALF);
            let amp_x = (rw * Fixed::from_ratio(28, 100)).min(Fixed::from_int(260));
            let amp_y = (rh * Fixed::from_ratio(24, 100)).min(Fixed::from_int(150));
            self.boss_arena.spotlight.active = true;
            self.boss_arena.spotlight.radius = Fixed::from_int(105);
            self.boss_arena.spotlight.phase += Fixed::from_ratio(7, 10) * dt;
            if self.boss_arena.spotlight.phase >= Fixed::PI * 2 {
                self.boss_arena.spotlight.phase -= Fixed::PI * 2;
            }
            let t = self.boss_arena.spotlight.phase;
            let ox = Fixed::sin_rad(t) * amp_x;
            let oy = Fixed::sin_rad(t * 2) * amp_y;
            self.boss_arena.spotlight.x = rcx + ox;
            self.boss_arena.spotlight.y = rcy + oy;
            self.boss_arena.spotlight.twin_active = k_phase >= 2;
            self.boss_arena.spotlight.twin_x = rcx - ox;
            self.boss_arena.spotlight.twin_y = rcy - oy;
        } else if self.boss_arena.spotlight.active {
            self.boss_arena.spotlight = BossSpotlight::default();
        }
        if let Some(ni_boss) = nasdaq_idx
            && self.enemies[ni_boss].stagger_timer <= Fixed::ZERO
        {
            self.boss_arena.step_tick_cd += dt;
            if self.boss_arena.step_tick_cd >= Fixed::from_int(6) {
                self.flip_nasdaq_market(ni_boss, true);
            }
            // Bull Market FOMO Vacuum Pull: unmistakably pulls player AND loose coins
            // toward the Bell Bull while respecting Dash i-frames & walls!
            if self.boss_arena.nasdaq_bull {
                let (nx, ny) = (self.enemies[ni_boss].x, self.enemies[ni_boss].y);
                if self.dash.timer <= Fixed::ZERO {
                    let (cpx, cpy) = (self.player.x, self.player.y);
                    let d_n = dist(cpx, cpy, nx, ny);
                    if d_n > Fixed::from_int(88) && d_n < Fixed::from_int(400) {
                        let pull = Fixed::from_int(48) * dt;
                        let (bw, bh) = self.world_bounds();
                        let pr = self.player.radius;
                        let mob = self.mobility();
                        let tx = (cpx + (nx - cpx) / d_n * pull).clamp(pr, bw - pr);
                        let ty = (cpy + (ny - cpy) / d_n * pull).clamp(pr, bh - pr);
                        if self.tower.shot_path_clear(cpx, cpy, tx, ty)
                            && self.tower.fits(tx, ty, pr, mob)
                        {
                            self.player.x = tx;
                            self.player.y = ty;
                        } else if self.tower.shot_path_clear(cpx, cpy, tx, cpy)
                            && self.tower.fits(tx, cpy, pr, mob)
                        {
                            self.player.x = tx;
                        } else if self.tower.shot_path_clear(cpx, cpy, cpx, ty)
                            && self.tower.fits(cpx, ty, pr, mob)
                        {
                            self.player.y = ty;
                        }
                    }
                }
                for p in &mut self.pickups {
                    if p.kind == super::PickupKind::Material {
                        let dp = dist(p.x, p.y, nx, ny);
                        if dp > Fixed::from_int(48) && dp < Fixed::from_int(380) {
                            let cp = Fixed::from_int(78) * dt;
                            p.x += (nx - p.x) / dp * cp;
                            p.y += (ny - p.y) / dp * cp;
                        }
                    }
                }
            }
        }
        if let (Some(hi), Some(ii)) = (merge_head, merge_incoming)
            && !self.enemies[hi].merge_frozen()
            && !self.enemies[ii].merge_frozen()
            && self.enemies[hi].stagger_timer <= Fixed::ZERO
            && self.enemies[ii].stagger_timer <= Fixed::ZERO
            && self.boss_arena.tether_cd <= Fixed::ZERO
        {
            let (hx, hy) = (self.enemies[hi].x, self.enemies[hi].y);
            let (ix, iy) = (self.enemies[ii].x, self.enemies[ii].y);
            let vx = ix - hx;
            let vy = iy - hy;
            let len = (vx * vx + vy * vy).sqrt();
            if len > Fixed::from_int(24) {
                let ux = vx / len;
                let uy = vy / len;
                let rx = px - hx;
                let ry = py - hy;
                let proj = rx * ux + ry * uy;
                let perp = (rx * uy - ry * ux).abs();
                if proj > Fixed::from_int(18)
                    && proj < len - Fixed::from_int(18)
                    && perp <= self.player.radius + Fixed::from_int(8)
                {
                    self.boss_arena.tether_cd = Fixed::from_ratio(9, 20);
                    self.hurt_from(
                        super::Threat::GitTether(hx, hy, ix, iy),
                        Fixed::from_int(12),
                        px,
                        py,
                    );
                }
            }
        }
        if let Some(i) = brood
            && self.enemies[i].phase >= 1
            && self.enemies[i].stagger_timer <= Fixed::ZERO
            && self.boss_arena.coupling_tick_cd <= Fixed::ZERO
        {
            let (bx, by) = (self.enemies[i].x, self.enemies[i].y);
            for ni in 0..MAX_BOSS_NODES {
                let n = self.boss_arena.nodes[ni];
                if !n.active || n.kind != BossNodeKind::BugEgg {
                    continue;
                }
                let vx = n.x - bx;
                let vy = n.y - by;
                let len = (vx * vx + vy * vy).sqrt();
                if len <= Fixed::from_int(8) {
                    continue;
                }
                let ux = vx / len;
                let uy = vy / len;
                let rx = px - bx;
                let ry = py - by;
                let proj = rx * ux + ry * uy;
                let perp = (rx * uy - ry * ux).abs();
                if proj > Fixed::from_int(16)
                    && proj < len - Fixed::from_int(10)
                    && perp <= self.player.radius + Fixed::from_int(8)
                {
                    self.boss_arena.coupling_tick_cd = Fixed::from_ratio(1, 2);
                    self.hurt_from(
                        super::Threat::Link(bx, by, n.x, n.y),
                        Fixed::from_int(12),
                        px,
                        py,
                    );
                    break;
                }
            }
        }
        if let Some(bi_burn) = burnout {
            if in_cool_zone {
                let heat_before = self.boss_arena.heat_pct;
                self.boss_arena.heat_pct =
                    (self.boss_arena.heat_pct - Fixed::from_int(35) * dt).max(Fixed::ZERO);
                if !was_in_cool_zone && heat_before >= Fixed::from_int(35) {
                    self.boss_arena.cool_quench_flash = Fixed::from_ratio(7, 20); // 0.35s
                    self.emit(SimEvent::BossQuenchSizzle);
                } else if heat_before >= Fixed::from_int(15)
                    && self.boss_arena.cool_quench_flash <= Fixed::ZERO
                {
                    self.boss_arena.cool_quench_flash = Fixed::from_ratio(7, 20);
                    self.emit(SimEvent::BossQuenchSizzle);
                }
            } else {
                // Escalate heat buildup in P3 ("热失控爆炎" / Thermal Runaway): +15/s vs +10/s,
                // plus +10/s extra heat if standing directly in ignited BurningOil!
                let mut heat_rate = if self.enemies[bi_burn].phase >= 2 {
                    Fixed::from_int(15)
                } else {
                    Fixed::from_int(10)
                };
                if self.mobility() == super::Mobility::Ground
                    && self.world_props.patches.iter().any(|p| {
                        p.active
                            && p.kind == SurfaceKind::BurningOil
                            && dist(px, py, p.x, p.y) <= p.radius
                    })
                {
                    heat_rate += Fixed::from_int(10);
                }
                self.boss_arena.heat_pct =
                    (self.boss_arena.heat_pct + heat_rate * dt).min(Fixed::from_int(100));
                if self.boss_arena.heat_pct >= Fixed::from_int(100) {
                    self.boss_arena.heat_pct = Fixed::from_int(75);
                    self.hurt_from(super::Threat::Heat, Fixed::from_int(5), px, py);
                }
            }
        }

        // 7. Golem / Deadline rotating laser (occluded by StonePillars & shielded by ApprovalZone!).
        if self.boss_arena.laser.active {
            let Some(caster) = self.sweep_caster() else {
                self.boss_arena.laser.active = false;
                self.boss_arena.laser_uid = None;
                return;
            };
            let (bx, by) = (caster.x, caster.y);
            let shatter = caster.boss_role == BossRole::Standard
                && caster.kind == EnemyId::Golem
                && caster.phase >= 2;
            self.boss_arena.laser.origin_x = bx;
            self.boss_arena.laser.origin_y = by;
            if self.boss_arena.laser.charge_timer > Fixed::ZERO {
                self.boss_arena.laser.charge_timer =
                    (self.boss_arena.laser.charge_timer - dt).max(Fixed::ZERO);
            } else {
                let prev_t = self.boss_arena.laser.active_timer;
                self.boss_arena.laser.active_timer -= dt;
                if self.boss_arena.laser.oscillate
                    && prev_t > self.boss_arena.laser.half_time
                    && self.boss_arena.laser.active_timer <= self.boss_arena.laser.half_time
                {
                    self.boss_arena.laser.angular_vel = -self.boss_arena.laser.angular_vel;
                }
                self.boss_arena.laser.angle += self.boss_arena.laser.angular_vel * dt;
                self.boss_arena.laser.tick_cd =
                    (self.boss_arena.laser.tick_cd - dt).max(Fixed::ZERO);
                if self.boss_arena.laser.active_timer <= Fixed::ZERO {
                    self.boss_arena.laser.active = false;
                    self.boss_arena.laser_uid = None;
                    // Golem P3 Boulder Shatter loop: pre-telegraph 1.10s fracture before shattering!
                    if shatter {
                        self.start_pillar_shatter_warn(bx, by);
                    }
                } else if self.boss_arena.laser.tick_cd <= Fixed::ZERO {
                    let (occ_len, hit_dome) = self.laser_clip_distance();
                    let dx = Fixed::cos_rad(self.boss_arena.laser.angle);
                    let dy = Fixed::sin_rad(self.boss_arena.laser.angle);
                    let rx = px - bx;
                    let ry = py - by;
                    let proj = rx * dx + ry * dy;
                    let perp = (rx * dy - ry * dx).abs();
                    let in_corridor = proj > Fixed::ZERO
                        && proj <= self.boss_arena.laser.length
                        && perp <= self.boss_arena.laser.width + self.player.radius;
                    if self.player_in_approval_zone() {
                        if in_corridor {
                            self.trigger_approval_block();
                        }
                    } else if proj > Fixed::ZERO
                        && proj <= occ_len
                        && perp <= self.boss_arena.laser.width + self.player.radius
                    {
                        self.boss_arena.laser.tick_cd = Fixed::from_ratio(1, 3);
                        self.hurt_from(
                            super::Threat::Sweep(self.boss_arena.laser),
                            Fixed::from_int(18),
                            px,
                            py,
                        );
                    } else if hit_dome && in_corridor {
                        // Sheltered in the physical shadow behind an emerald ApprovalZone dome!
                        self.trigger_approval_block();
                    }
                }
            }
        }

        // 8. Tyrant P2 / Nasdaq 4x3 KPI Judgment Checkerboard.
        if self.boss_arena.board.active {
            self.boss_arena.board.fire_flash =
                (self.boss_arena.board.fire_flash - dt).max(Fixed::ZERO);
            self.boss_arena.board.warn_timer -= dt;
            if self.boss_arena.board.warn_timer <= Fixed::ZERO {
                let parity = self.boss_arena.board.parity;
                if self.in_judgement(parity) {
                    self.hurt_from(super::Threat::Grid(parity), Fixed::from_int(16), px, py);
                }
                self.boss_arena.board.parity ^= 1;
                self.boss_arena.board.warn_timer = Fixed::from_ratio(11, 10);
                self.boss_arena.board.fire_flash = Fixed::from_ratio(3, 10);
            }
        }

        // 9. Undefined404 corrupted mosaic VoidRift floor holes (0.90s warn -> 3.20s active).
        let (cpx, cpy) = (self.player.x, self.player.y);
        if void404_idx.is_some() {
            let mut handled_rift = false;
            for ri in 0..MAX_VOID_RIFTS {
                if !self.boss_arena.void_rifts[ri].active {
                    continue;
                }
                if self.boss_arena.void_rifts[ri].warn_timer > Fixed::ZERO {
                    self.boss_arena.void_rifts[ri].warn_timer =
                        (self.boss_arena.void_rifts[ri].warn_timer - dt).max(Fixed::ZERO);
                    if self.boss_arena.void_rifts[ri].warn_timer <= Fixed::ZERO {
                        let r = self.boss_arena.void_rifts[ri];
                        self.emit(SimEvent::Explosion {
                            x: r.x,
                            y: r.y,
                            radius: r.radius,
                            friendly: false,
                        });
                    }
                    continue;
                }
                self.boss_arena.void_rifts[ri].life -= dt;
                if self.boss_arena.void_rifts[ri].life <= Fixed::ZERO {
                    self.boss_arena.void_rifts[ri] = VoidRift::default();
                    continue;
                }
                if !handled_rift {
                    let r = self.boss_arena.void_rifts[ri];
                    if dist(cpx, cpy, r.x, r.y) <= r.radius + self.player.radius {
                        if self.player_in_approval_zone() {
                            self.trigger_approval_block();
                            handled_rift = true;
                        } else if self.dash.just_window > Fixed::ZERO {
                            self.try_just_dodge(r.x, r.y);
                            handled_rift = true;
                        } else if self.dash.timer <= Fixed::ZERO
                            && self.boss_arena.void_rift_tick_cd <= Fixed::ZERO
                        {
                            let rift_dmg = Fixed::from_int(14);
                            self.boss_arena.void_rift_tick_cd = Fixed::from_ratio(9, 20);
                            let rift_haz = Hazard {
                                x: r.x,
                                y: r.y,
                                radius: r.radius,
                                delay: VOID_RIFT_WARN,
                                total: VOID_RIFT_WARN,
                                damage: rift_dmg,
                                kind: HazardKind::Slam,
                                sky: Some(SkyKind::CodeBlock),
                                palm: false,
                                prop_ambush: false,
                            };
                            self.hurt_from(super::Threat::Area(rift_haz), rift_dmg, r.x, r.y);
                            handled_rift = true;
                        }
                    }
                }
            }
        } else if self.boss_arena.void_rifts.iter().any(|r| r.active) {
            self.boss_arena.void_rifts = [VoidRift::default(); MAX_VOID_RIFTS];
            self.boss_arena.void_rift_tick_cd = Fixed::ZERO;
        }

        // 10. LegacyMonolith full-room orthogonal SQL Table-Lock Row/Column Grid!
        if self.boss_arena.sql_grid.active {
            if monolith_idx.is_none() {
                self.boss_arena.sql_grid = SqlGridLock::default();
            } else if self.boss_arena.sql_grid.warn_timer > Fixed::ZERO {
                self.boss_arena.sql_grid.warn_timer =
                    (self.boss_arena.sql_grid.warn_timer - dt).max(Fixed::ZERO);
                if self.boss_arena.sql_grid.warn_timer <= Fixed::ZERO {
                    let grid = self.boss_arena.sql_grid;
                    if let Some(lane_coord) = self.sql_grid_hit_lane(cpx, cpy, self.player.radius) {
                        if self.player_in_approval_zone() {
                            self.trigger_approval_block();
                        } else if self.dash.just_window > Fixed::ZERO {
                            self.try_just_dodge(cpx, cpy);
                        } else if self.dash.timer <= Fixed::ZERO {
                            let (hx, hy) = if grid.horizontal {
                                (cpx, lane_coord)
                            } else {
                                (lane_coord, cpy)
                            };
                            let sql_dmg = Fixed::from_int(18);
                            let beam_haz = Hazard {
                                x: hx,
                                y: hy,
                                radius: grid.half_width,
                                delay: grid.warn_total,
                                total: grid.warn_total,
                                damage: sql_dmg,
                                kind: HazardKind::Slam,
                                sky: Some(SkyKind::Boulder),
                                palm: false,
                                prop_ambush: false,
                            };
                            self.hurt_from(super::Threat::Area(beam_haz), sql_dmg, hx, hy);
                        }
                    }
                    self.boss_arena.sql_grid.fire_flash = SQL_GRID_FIRE_FLASH;
                    self.emit(SimEvent::BossAccent {
                        kind: EnemyId::Golem,
                    });
                }
            } else {
                self.boss_arena.sql_grid.fire_flash =
                    (self.boss_arena.sql_grid.fire_flash - dt).max(Fixed::ZERO);
                if self.boss_arena.sql_grid.fire_flash <= Fixed::ZERO {
                    self.boss_arena.sql_grid.active = false;
                    // P3 alternating H <-> V cross-lock follow-up!
                    if let Some(mi) = monolith_idx
                        && self.enemies[mi].phase >= 2
                        && self.enemies[mi].stagger_timer <= Fixed::ZERO
                        && self.boss_arena.step_tick_cd > Fixed::ZERO
                    {
                        self.boss_arena.step_tick_cd = Fixed::ZERO;
                        self.trigger_sql_grid_lock(2, false);
                    }
                }
            }
        }
    }

    /// Called when a boss dies in `reap_enemies`: clears arena gimmicks, and if
    /// it was the Debt Collector, wipes Tech Debt `100% -> 0%`, keeps all
    /// borrowed gear, and drops a guaranteed Tier-4 RuleBreaker item!
    pub(crate) fn on_boss_killed(&mut self, kind: EnemyId, role: BossRole, x: Fixed, y: Fixed) {
        if matches!(role, BossRole::MergeIncoming | BossRole::Phantom) {
            return;
        }
        if role == BossRole::Standard && kind == EnemyId::Tyrant {
            for e in &mut self.enemies {
                if e.boss_role == BossRole::Phantom {
                    e.hp = Fixed::ZERO;
                }
            }
        }
        // Retire only this caster's mechanics. No destruction payouts here.
        if self.enemies.iter().any(|e| {
            e.alive
                && e.hp > Fixed::ZERO
                && e.boss_role != BossRole::Phantom
                && (e.kind.def().boss || e.boss_role != BossRole::Standard)
        }) {
            for n in &mut self.boss_arena.nodes {
                if n.kind.belongs_to(kind, role) {
                    n.active = false;
                }
            }
            if self.boss_arena.laser.active && self.sweep_caster().is_none() {
                self.boss_arena.laser.active = false;
                self.boss_arena.laser_uid = None;
            }
            if role == BossRole::Standard {
                let a = &mut self.boss_arena;
                match kind {
                    EnemyId::TheBurnout => {
                        a.heat_pct = Fixed::ZERO;
                        a.player_in_cool_zone = false;
                        a.cool_quench_flash = Fixed::ZERO;
                        a.cryo_shatter_flash = Fixed::ZERO;
                        a.cryo_shatter_origin = (Fixed::ZERO, Fixed::ZERO);
                    }
                    EnemyId::Brood => {
                        a.armor_shred = Fixed::ZERO;
                        a.coupling_tick_cd = Fixed::ZERO;
                        a.brood_backlash_flash = Fixed::ZERO;
                        a.brood_backlash_origin = (Fixed::ZERO, Fixed::ZERO);
                    }
                    EnemyId::ScopeCreep => {
                        a.scope_peel_flash = Fixed::ZERO;
                    }
                    EnemyId::MilkFrogKing => {
                        a.frog_inhale_timer = Fixed::ZERO;
                        a.frog_inhale_total = Fixed::ZERO;
                    }
                    EnemyId::Golem => {
                        a.pillar_shatter_warn = Fixed::ZERO;
                    }
                    EnemyId::MergeHell => {
                        a.merge_split_done = false;
                        a.merge_rebase_timer = Fixed::ZERO;
                        a.merge_mirror_flash = Fixed::ZERO;
                        a.merge_mirror_pos = (Fixed::ZERO, Fixed::ZERO);
                    }
                    EnemyId::Tyrant => {
                        a.board = BossCheckerboard::default();
                        a.planted_swords = [PlantedSword::default(); MAX_PLANTED_SWORDS];
                        a.pay_raise_blast_flash = Fixed::ZERO;
                        a.pay_raise_blast_origin = (Fixed::ZERO, Fixed::ZERO);
                    }
                    EnemyId::ProdOutage => {
                        a.blackout = false;
                        a.lights_on_flash = Fixed::ZERO;
                        a.rack_repaired_flash = Fixed::ZERO;
                        a.rack_repaired_origin = (Fixed::ZERO, Fixed::ZERO);
                    }
                    EnemyId::PieChartOverlord => a.pie = BossPieState::default(),
                    EnemyId::KunIdol => {
                        a.spotlight = BossSpotlight::default();
                        a.kun_rebound_flash = Fixed::ZERO;
                    }
                    _ => {}
                }
            } else {
                let has_tyrant = self.enemies.iter().any(|e| {
                    e.alive
                        && e.hp > Fixed::ZERO
                        && e.boss_role == BossRole::Standard
                        && e.kind == EnemyId::Tyrant
                });
                let a = &mut self.boss_arena;
                match role {
                    BossRole::DebtCollector => {
                        a.chain_break_flash = Fixed::ZERO;
                        a.chain_break_origin = (Fixed::ZERO, Fixed::ZERO);
                    }
                    BossRole::NasdaqBehemoth => {
                        a.market_flip_flash = Fixed::ZERO;
                        a.nasdaq_bull = true;
                        if !has_tyrant {
                            a.board = BossCheckerboard::default();
                        }
                    }
                    BossRole::Undefined404 => {
                        a.glitch_morph_flash = Fixed::ZERO;
                        a.void_rifts = [VoidRift::default(); MAX_VOID_RIFTS];
                        a.void_rift_tick_cd = Fixed::ZERO;
                    }
                    BossRole::LegacyMonolith => {
                        a.sql_grid = SqlGridLock::default();
                        a.shard_break_flash = Fixed::ZERO;
                        a.shard_break_origin = (Fixed::ZERO, Fixed::ZERO);
                    }
                    _ => {}
                }
            }
        } else {
            self.reset_boss_arena();
        }
        if role == BossRole::DebtCollector {
            self.hazards.retain(|h| h.sky != Some(SkyKind::AuditStamp));
            self.break_chain();
            self.reduce_tech_debt(100);
            self.debt.collectors_defeated = self.debt.collectors_defeated.saturating_add(1);
            let reward = crate::data::ItemId::Disclaimer;
            let before = self.player.materials;
            // The audit has its own payout banner. Emit one receipt only.
            if let Some(receipt) = self.recycling_preview(super::OfferKind::Item(reward, 4), false)
            {
                self.gain_materials(receipt.materials);
            } else {
                self.grant_item(reward, 4);
            }
            self.emit(SimEvent::CollectorDefeated {
                x,
                y,
                reward,
                converted_materials: self.player.materials - before,
                defeated_total: self.debt.collectors_defeated,
            });
        } else if role == BossRole::NasdaqBehemoth {
            self.tower.nasdaq_5f_defeated = true;
            self.gain_materials(120);
            for _ in 0..2 {
                let reward = self.meta_pick_item_pool(ItemPool::RuleBreaker);
                self.grant_item(reward, 4);
            }
            self.boss_arena.defeated_mask |= 1u16 << 10;
        } else if role == BossRole::Undefined404 {
            self.tower.void_404_defeated = true;
            self.gain_materials(180);
            for _ in 0..2 {
                let reward = self.meta_pick_item_pool(ItemPool::RuleBreaker);
                self.grant_item(reward, 4);
            }
            self.boss_arena.defeated_mask |= 1u16 << 11;
        } else if role == BossRole::LegacyMonolith {
            self.tower.prod_b2_defeated = true;
            self.gain_materials(150);
            let reward = self.meta_pick_item_pool(ItemPool::RuleBreaker);
            self.grant_item(reward, 4);
            let mw = MiddlewareId::ALL[self.rng.below(MiddlewareId::COUNT as u32) as usize];
            if !self.grant_middleware(mw, 4) {
                let extra = self.meta_pick_item_pool(ItemPool::RuleBreaker);
                self.grant_item(extra, 4);
            }
            self.boss_arena.defeated_mask |= 1u16 << 12;
        } else {
            let bit = match kind {
                EnemyId::TheDeadline => 0,
                EnemyId::Butcher => 1,
                EnemyId::ScopeCreep => 2,
                EnemyId::Brood => 3,
                EnemyId::TheBurnout => 4,
                EnemyId::MergeHell => 5,
                EnemyId::Golem => 6,
                EnemyId::ProdOutage => 7,
                EnemyId::Tyrant => 8,
                EnemyId::KunIdol => 13,
                EnemyId::MilkFrogKing => 14,
                EnemyId::PieChartOverlord => 15,
                _ => 9,
            };
            self.boss_arena.defeated_mask |= 1u16 << bit;
        }
        // Classic flawless Boss kill reward (Tower uses Angel Pantry / Refactor pedestals in `on_tower_boss_cleared`).
        // Killing DebtCollector only happens at 100% Tech Debt OVERFLOW (which then wipes debt to 0%), so it never qualifies!
        if !self.tower.active
            && role != BossRole::DebtCollector
            // The two bosses are one encounter. The first kill is not a clear.
            && (self.route_fork.active != super::RouteForkKind::DoubleTrouble
                || self.route_fork.progress.kills() == 2)
            && self.player.real_hp_lost_wave == Fixed::ZERO
            && !self.debt.clean_reward_claimed
        {
            self.debt.clean_reward_claimed = true;
            if self.debt.pct < 30 {
                self.meta.rumors_mask |= super::meta::RUMOR_BIT_ANGEL_PANTRY;
                self.add_shield(Fixed::from_int(20));
                let reward = self.meta_pick_item_pool(ItemPool::RuleBreaker);
                let kept = self.grant_item(reward, 4);
                self.emit(SimEvent::CleanArchitectureReward {
                    x,
                    y,
                    reward_item: kept.then_some(reward),
                    debt_refactored: 0,
                });
            } else {
                let cut = self.reduce_tech_debt(25);
                self.add_shield(Fixed::from_int(12));
                let mw = MiddlewareId::ALL[self.rng.below(MiddlewareId::COUNT as u32) as usize];
                let reward_item = if self.grant_middleware(mw, 3) {
                    None
                } else {
                    let it = self.meta_pick_item_pool(ItemPool::RuleBreaker);
                    self.grant_item(it, 3).then_some(it)
                };
                self.emit(SimEvent::CleanArchitectureReward {
                    x,
                    y,
                    reward_item,
                    debt_refactored: cut.max(1),
                });
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn spawn_boss_stamp_hazard(&mut self, x: Fixed, y: Fixed, dmg: Fixed) {
        self.stamp_hazard(x, y, dmg, SkyKind::Calendar);
    }

    fn stamp_hazard(&mut self, x: Fixed, y: Fixed, dmg: Fixed, sky: SkyKind) {
        let (x, y) = self.boss_target(x, y);
        self.add_hazard(Hazard {
            x,
            y,
            radius: Fixed::from_int(96),
            delay: Fixed::from_ratio(4, 5),
            total: Fixed::from_ratio(4, 5),
            damage: dmg,
            kind: HazardKind::BossRing,
            sky: Some(sky),
            palm: false,
            prop_ambush: false,
        });
    }

    fn spawn_golden_ball(&mut self, bx: Fixed, by: Fixed, angle: Fixed) {
        let (rx0, ry0, rw, rh) = self.boss_arena_rect();
        let pad = Fixed::from_int(68);
        let gx =
            (bx + Fixed::cos_rad(angle) * Fixed::from_int(155)).clamp(rx0 + pad, rx0 + rw - pad);
        let gy =
            (by + Fixed::sin_rad(angle) * Fixed::from_int(120)).clamp(ry0 + pad, ry0 + rh - pad);
        self.spawn_boss_node(BossNode {
            active: true,
            kind: BossNodeKind::GoldenBall,
            x: gx,
            y: gy,
            radius: Fixed::from_int(22),
            hp: Fixed::from_int(42),
            max_hp: Fixed::from_int(42),
            timer: Fixed::from_int(12),
            aux: angle,
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn spawn_frog_totems(
        &mut self,
        rcx: Fixed,
        rcy: Fixed,
        rx0: Fixed,
        ry0: Fixed,
        rw: Fixed,
        rh: Fixed,
        pad: Fixed,
    ) {
        for k in 0..3i32 {
            let a = Fixed::from_int(k * 2) * Fixed::PI / 3 + Fixed::from_ratio(1, 3);
            let tx =
                (rcx + Fixed::cos_rad(a) * Fixed::from_int(205)).clamp(rx0 + pad, rx0 + rw - pad);
            let ty =
                (rcy + Fixed::sin_rad(a) * Fixed::from_int(155)).clamp(ry0 + pad, ry0 + rh - pad);
            self.spawn_boss_node(BossNode {
                active: true,
                kind: BossNodeKind::FrogTotem,
                x: tx,
                y: ty,
                radius: Fixed::from_int(24),
                hp: Fixed::from_int(52),
                max_hp: Fixed::from_int(52),
                timer: Fixed::ZERO,
                aux: Fixed::from_int(k),
            });
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn spawn_pie_slices(
        &mut self,
        bx: Fixed,
        by: Fixed,
        count: usize,
        rx0: Fixed,
        ry0: Fixed,
        rw: Fixed,
        rh: Fixed,
        pad: Fixed,
    ) {
        for k in 0..count {
            let a = self.boss_arena.pie_angle
                + Fixed::from_int(k as i32 * 2) * Fixed::PI / Fixed::from_int(count.max(1) as i32)
                + self.rng.range(Fixed::ZERO, Fixed::HALF);
            let sx =
                (bx + Fixed::cos_rad(a) * Fixed::from_int(175)).clamp(rx0 + pad, rx0 + rw - pad);
            let sy =
                (by + Fixed::sin_rad(a) * Fixed::from_int(135)).clamp(ry0 + pad, ry0 + rh - pad);
            self.spawn_boss_node(BossNode {
                active: true,
                kind: BossNodeKind::PieSlice,
                x: sx,
                y: sy,
                radius: Fixed::from_int(23),
                hp: Fixed::from_int(46),
                max_hp: Fixed::from_int(46),
                timer: Fixed::from_ratio(9, 2),
                aux: Fixed::from_int((k % 3) as i32),
            });
        }
    }
}
