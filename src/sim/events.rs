//! One-frame simulation events, drained by the presentation layer.

use mirui::types::Fixed;

use super::pickups::PickupKind;
use super::props::PropKind;
use super::shop::OfferKind;
use crate::data::{
    ActiveArtifactId, EnemyId, HotfixMacroId, ItemId, MiddlewareId, TransformTag, WeaponId,
};

/// Presentation data captured before knockback or removal. Kept out of the
/// public event stream so a hit still takes one slot, including on a kill.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Surface {
    Soft,
    Metal,
    Crystal,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Contact {
    pub direction: [Fixed; 2],
    pub cycle: Fixed,
    pub surface: Surface,
    pub heavy: bool,
}

impl Contact {
    pub fn new(enemy: &super::Enemy, origin: [Fixed; 2], heavy: bool) -> Self {
        let d = super::dist(origin[0], origin[1], enemy.x, enemy.y).max(Fixed::ONE);
        let surface = if enemy.chill > Fixed::ZERO
            || matches!(
                enemy.boss_role,
                super::BossRole::Phantom | super::BossRole::Undefined404
            )
            || enemy.kind == EnemyId::Wraith
        {
            Surface::Crystal
        } else if enemy.kind.def().armor >= Fixed::from_int(2)
            || matches!(enemy.kind, EnemyId::Turret | EnemyId::Golem | EnemyId::Tank)
            || enemy.boss_role == super::BossRole::LegacyMonolith
        {
            Surface::Metal
        } else {
            Surface::Soft
        };
        Self {
            direction: [(enemy.x - origin[0]) / d, (enemy.y - origin[1]) / d],
            cycle: enemy.anim,
            surface,
            heavy,
        }
    }
}

/// Deterministic cross-element ground fusion reaction type (zero-alloc).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ElementReactionKind {
    CoffeeShock,
    IcedAmericano,
    BurningOil,
    SteamMist,
    CryoShatter,
}

/// High-level category of a surprise outcome from smashing destructible office furniture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PropSurpriseKind {
    Coins,
    Jackpot,
    Recovery,
    GearCrate,
    GearPedestal,
    Ambush,
    AmbushElite,
}

/// Lifecycle beat emitted by the 3D companion `InternAlly`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum InternEventKind {
    Recruited = 0,
    Promoted = 1,
    Graduated = 2,
    Resigned = 3,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SimEvent {
    WaveStarted {
        wave: u32,
    },
    WaveCleared {
        wave: u32,
    },
    EnemySpawned {
        uid: u32,
        kind: EnemyId,
        x: Fixed,
        y: Fixed,
    },
    EnemyHit {
        uid: u32,
        x: Fixed,
        y: Fixed,
        amount: Fixed,
        crit: bool,
        weapon: Option<WeaponId>,
    },
    EnemyKilled {
        uid: u32,
        kind: EnemyId,
        x: Fixed,
        y: Fixed,
        boss: bool,
    },
    PlayerHit {
        amount: Fixed,
        x: Fixed,
        y: Fixed,
    },
    PlayerDodged {
        x: Fixed,
        y: Fixed,
    },
    PlayerHealed {
        amount: Fixed,
    },
    PlayerDied,
    PlayerRevived,
    FlightStarted,
    LandingSoon,
    MeleeSwing {
        slot: u8,
        weapon: WeaponId,
        x: Fixed,
        y: Fixed,
        aim: Fixed,
        arc: Fixed,
        thrust: bool,
    },
    ShotFired {
        slot: u8,
        weapon: WeaponId,
        x: Fixed,
        y: Fixed,
        aim: Fixed,
    },
    EnemyShot {
        x: Fixed,
        y: Fixed,
    },
    FieldWarning,
    FieldStrike(super::Hazard),
    FieldDischarged {
        x: Fixed,
        y: Fixed,
    },
    VaultHit {
        x: Fixed,
        y: Fixed,
    },
    CoverImpact {
        x: Fixed,
        y: Fixed,
        glass: bool,
    },
    Explosion {
        x: Fixed,
        y: Fixed,
        radius: Fixed,
        friendly: bool,
    },
    Pickup {
        kind: PickupKind,
        x: Fixed,
        y: Fixed,
        value: i32,
    },
    LevelUp {
        level: u32,
    },
    BossSpawned {
        kind: EnemyId,
    },
    BossPhase {
        kind: EnemyId,
        phase: u8,
    },
    /// A boss launched a long-range bull-rush charge along `(dx, dy)`.
    BossCharge {
        x: Fixed,
        y: Fixed,
        dx: Fixed,
        dy: Fixed,
    },
    /// A boss completed a telegraphed spatial blink from `(x0, y0)` to `(x1, y1)`.
    BossBlink {
        x0: Fixed,
        y0: Fixed,
        x1: Fixed,
        y1: Fixed,
    },
    /// Signature rhythmic audio accent fired by a boss's defining ability.
    BossAccent {
        kind: EnemyId,
    },
    ShopBought {
        offer: usize,
    },
    ShopSold,
    ShopRerolled,
    WeaponMerged {
        weapon: WeaponId,
        tier: u8,
    },
    Recycled(super::Recycling),
    CrateOpened {
        item: ItemId,
        tier: u8,
    },
    StatusApplied {
        uid: u32,
        burn: bool,
        chill: bool,
    },
    Chain {
        x0: Fixed,
        y0: Fixed,
        x1: Fixed,
        y1: Fixed,
        friendly: bool,
    },
    /// An achievement was just completed (id indexes `data::ACHIEVEMENTS`).
    AchievementUnlocked {
        id: u16,
    },
    /// An enemy bullet grazed the player without hitting.
    Graze {
        x: Fixed,
        y: Fixed,
    },
    /// Player triggered a frame-tight Panic Dash Just Dodge (0.14s hitstop + refund).
    JustDodge {
        x: Fixed,
        y: Fixed,
    },
    /// 240+ player projectiles collapsed into a 1.35x OOM Supernova core.
    OomFusion {
        x: Fixed,
        y: Fixed,
        absorbed: u16,
    },
    /// Player reached 3 pieces of a transformation lineage.
    TransformationUnlocked {
        tag: TransformTag,
    },
    /// Tech Debt percentage changed (delta may be positive or negative).
    TechDebtChanged {
        pct: u8,
        delta: i16,
    },
    /// Tech Debt hit 100% OVERFLOW — Debt Collector incoming!
    TechDebtOverflow,
    /// Player chose Hotfix Revive (+35% Tech Debt) on defeat.
    HotfixRevive {
        debt_pct: u8,
    },
    /// Chargeable Active Artifact triggered.
    ActiveUsed {
        artifact: ActiveArtifactId,
    },
    /// Single-use Hotfix Macro triggered.
    MacroUsed {
        macro_id: HotfixMacroId,
    },
    /// Middleware installed or upgraded in a ring slot.
    MiddlewareInstalled {
        id: MiddlewareId,
        tier: u8,
        slot: u8,
    },
    /// Two slots on the 6-slot Execution Ring swapped positions.
    RingSwapped {
        a: u8,
        b: u8,
    },
    /// Blue Slack Shield broke (triggers HardwareOps cryo shockwave if transformed).
    ShieldBroken {
        x: Fixed,
        y: Fixed,
    },
    /// GC Singularity black hole expired and burst homing counter-shots.
    BlackHoleBurst {
        x: Fixed,
        y: Fixed,
        count: u8,
    },
    /// The moving stamp is now a committed, stationary strike.
    StampLocked,
    /// An incoming strike resolved against a room mechanism.
    Countered,
    /// Boss golden posture bar hit 100% -> 3.5s BSOD Stagger (1.6x vuln, dampener lifted).
    BossStaggered {
        uid: u32,
        x: Fixed,
        y: Fixed,
    },
    /// Tech Debt hit 100% OVERFLOW and The Debt Collector broke into the arena.
    CollectorSpawned {
        uid: u32,
        x: Fixed,
        y: Fixed,
    },
    /// Player slew The Debt Collector -> Tech Debt wiped to 0% & Tier 4 RuleBreaker dropped!
    CollectorDefeated {
        x: Fixed,
        y: Fixed,
        reward: ItemId,
        /// Nonzero if the Architect's full rack converted the drop instead.
        converted_materials: i32,
        defeated_total: u8,
    },
    /// A destructible 3D office prop shattered.
    PropDestroyed {
        kind: PropKind,
        x: Fixed,
        y: Fixed,
    },
    /// A shattered office prop yielded a surprise drop, free gear cache, or hidden ambush monster.
    PropSurprise {
        kind: PropSurpriseKind,
        x: Fixed,
        y: Fixed,
    },
    /// Player claimed a 3D glowing artifact pedestal (free, paid, or Force Shipped on debt).
    PedestalClaimed {
        kind: OfferKind,
        /// False when a Recycled receipt replaces the displayed equipment.
        kept: bool,
        x: Fixed,
        y: Fixed,
        with_debt: bool,
    },
    /// Player attempted to pick up a Weapon/Middleware pedestal while the 6-Ring was full.
    RingFull,
    /// A deterministic cross-element ground fusion fired (`Coffee+Shock`, `Coffee+Cryo`, `Oil+Fire`, `Cryo+Fire`, `Cryo+Crit`).
    SurfaceReaction {
        kind: ElementReactionKind,
        x: Fixed,
        y: Fixed,
    },
    /// `VoidProjector` permanently absorbed another Active Artifact to chain-fire on every trigger.
    VoidArtifactAbsorbed {
        artifact: ActiveArtifactId,
    },
    /// `VoidProjector` devoured free pedestals or low-tier gear into permanent stats (`stacks`).
    VoidStatsBoosted {
        stacks: u8,
    },
    /// Player acquired a Hotfix Macro from a blue server or elite drop.
    MacroGained {
        macro_id: HotfixMacroId,
    },
    /// Tower of Crunch floor (or Victory Lap) entered.
    FloorEntered {
        floor: u8,
        lap: u8,
    },
    /// A cracked secret wall was naturally breached (no bombs required!).
    SecretWallBreached {
        x: Fixed,
        y: Fixed,
    },
    /// The first step inside a vault begins its light sweep.
    VaultEntered,
    /// A locked Vault Laser Gate was blasted open, starting the 10s Security Lockdown!
    VaultBreached {
        x: Fixed,
        y: Fixed,
    },
    /// Dark Closet in 3F/4F Secret Room awakened the current hero's Tainted form!
    TaintedUnlocked {
        character: crate::data::CharacterId,
    },
    /// Clean Architecture flawless Boss kill (`real_hp_lost_wave == 0`):
    /// - `debt < 30%` (`debt_refactored == 0`): +20 Blue Shield + Angel Pantry 3-pick (Tower) or T4 relic (Classic).
    /// - `debt >= 30%` (`debt_refactored > 0`): free -25% Tech Debt refactor + +12 Blue Shield + T3 Middleware.
    CleanArchitectureReward {
        x: Fixed,
        y: Fixed,
        reward_item: Option<ItemId>,
        debt_refactored: u8,
    },
    /// Player attacked the Atrium Shopkeeper 3 times: pedestals turn FREE, +20% Debt, Legal enforcer spawns!
    ShopRobbed {
        x: Fixed,
        y: Fixed,
    },
    /// 3D On-Site frontal weakpoint hit on a Boss overhead antenna (3x BSOD posture spike!).
    WeakpointHit {
        x: Fixed,
        y: Fixed,
    },
    /// Signature rule activation burst for one of the 5 three-piece transformations
    /// (laser-cat launch, AGI ring broadcast, Zen Capybara bullet reflect, Mech breach/nova, Capital coin burst).
    TransformPulse {
        tag: TransformTag,
        x: Fixed,
        y: Fixed,
    },
    /// Player stepped into or was shielded by an emerald `ApprovalZone` energy dome.
    BossDomeChime,
    /// Overheated player quenched inside a `TheBurnout` Iced Americano `CoolZone`.
    BossQuenchSizzle,
    /// `PieChartOverlord` projector charge (`ratchet = false`) or mechanical divider squeeze /
    /// accelerating gold-trap flip tick (`ratchet = true`).
    BossPieCue {
        ratchet: bool,
    },
    /// `KunIdol` basketball launched via `CourtBank` or ricocheted off an arena wall.
    BossBallBounce,
    /// Interactive 3D Tower facility used (`outcome` encodes facility-specific branch).
    FacilityUsed {
        kind: PropKind,
        outcome: u8,
        x: Fixed,
        y: Fixed,
    },
    /// 3D companion `InternAlly` recruited, promoted, graduated, or resigned.
    InternEvent {
        kind: InternEventKind,
        x: Fixed,
        y: Fixed,
        level: u8,
    },
}
