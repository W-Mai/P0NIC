//! Boss spell cards: each boss has 3 cards triggered by asymmetric HP-percentage
//! thresholds (stored in `hp_pct` & `threshold`). `boss` is `EnemyId as u16`
//! for the four main bosses, or a roster id (300+) for mid/meme bosses. `mv`
//! is the card's main signature move (see `sim::danmaku`).

use super::{EnemyId, Text};
use mirui::types::Fixed;

/// Themed object that falls from the sky for a `SkyFall` hazard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkyKind {
    Cleaver,
    Egg,
    Boulder,
    Sword,
    Calendar,
    StickyNote,
    Ember,
    CodeBlock,
    Pager,
    AuditStamp,
    Basketball,
    FrogCrown,
    PieSlice,
}

/// The large-area move a spell card casts. All of them resolve into circular
/// `Hazard`s so the presentation layer can telegraph them uniformly.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoveKind {
    /// Warning rings, then themed objects fall on the player's area.
    SkyFall(SkyKind),
    /// Two giant palms slam a big circle centred on the player, pulling inward.
    Palm,
    /// Rows of gapped code blocks sweep the field (Merge Hell).
    CodeRain,
    /// Two closing columns of code blocks plus a central palm (Merge Hell P3).
    MergeConflict,
    /// A rotating beam of themed impacts sweeping out from the boss.
    LaserSweep(SkyKind),
    /// Three expanding rings of increasing radius.
    ExpandRings,
    /// A ring of incoming swarm spawns.
    SpawnRing,
    /// Concentric delayed rings (multi-layer downtime).
    MultiRing,
    /// A horizontal line of themed impacts sweeping across the arena.
    SweepLine(SkyKind),
    /// Two perpendicular intersecting lines (`+` / `×`) of themed impacts.
    CrossSlash(SkyKind),
    /// Four-sided rectangular perimeter trap closing around the player.
    BoxTrap(SkyKind),
    /// PieChartOverlord: triggers an interactive angular sector charge + divider spokes.
    PieSector,
    /// TheDeadline: fast ticking minute-hand radial pulse line (no generic ring clutter).
    ClockHand,
    /// Butcher: heavy arcing returning boomerang cleaver(s) (pure melee, zero magic rings).
    BoomerangCleaver,
    /// KunIdol: cross-court 2-bounce bank-shot basketball array.
    CourtBank,
    /// MilkFrogKing: cheek-inflate vacuum inhale -> staggered gapped golden sonic laugh-waves.
    FrogInhale,
    /// ScopeCreep: orthogonal requirement-wall curtain of parallel Ofuda notes + plants a StickyNote.
    StickyWave,
    /// Brood: 2–3 cascading subterranean burrowing larva trails erupting into toxic venom & Swarms.
    BurrowTunnel,
    /// TheBurnout: ignites Oil puddles into BurningOil + rotating spiral vortex of fireballs.
    FlameVortex,
    /// Golem: 4–6 radial ground magma fissure lines racing outward (3 staggered Slam quakes each).
    MagmaFissure,
    /// Golem P3: starts 1.10s pre-telegraphed StonePillar fracture warning + radial magma fissures.
    ShatterQuake,
    /// MergeHell P1: symmetrical red/blue mirror double-slash from boss + exact reflection across player.
    MirrorSlash,
    /// MergeHell P3: radial Force Push knockback shockwave + converging red/blue twin burst.
    ForcePush,
    /// ProdOutage: shadow-flank blink + high-priority crimson ServerRack disruptor / 3-beam alert sweep.
    BlackoutSnipe,
    /// Tyrant P1/P3: drops 4–5 Judgment Swords that plant into the floor and later recall toward Tyrant.
    SwordRecall,
    /// Tyrant P2: accelerates 4×3 KPI Checkerboard parity flip + Golden Scepter star arc.
    KpiVerdict,
    /// DebtCollector: golden InterestChain sweeps + targeted AuditStamp gavel strike(s), scaling with prior defeats.
    DebtAudit,
    /// NasdaqBehemoth P1/P2: forces Bull Green <-> Bear Red market flip with FOMO rally or Bear crash impulse & K-line pillars.
    MarketFlip,
    /// NasdaqBehemoth P3: forced Bear Red liquidation impulse + 4 descending staircase K-line candlestick pillars.
    BearCrash,
    /// Undefined404 P1/P2: chromatic RGB glitch silhouette morph + wall-rebounding BSOD glitch burst.
    GlitchMorph,
    /// Undefined404 P3: tears open corrupted mosaic VoidRift floor holes paired with an emerald ApprovalZone sanctuary dome.
    VoidCorrupt,
    /// LegacyMonolith: full-room orthogonal SQL Table-Lock row/column beams (2 lanes P1 -> 3 lanes P2 -> H+V cross-locks P3).
    SqlGridLock,
}

pub struct SpellCard {
    pub boss: u16,
    pub name: Text,
    /// Exact integer HP-percentage threshold (`100` for P1, asymmetric P2/P3 per boss).
    pub hp_pct: u8,
    /// Activates when HP fraction drops to/below this value.
    pub threshold: Fixed,
    /// The card's main large-area move.
    pub mv: MoveKind,
}

macro_rules! card {
    ($boss:expr, $en:expr, $zh:expr, $th:expr, $mv:expr) => {
        SpellCard {
            boss: $boss,
            name: ($en, $zh),
            hp_pct: $th,
            threshold: Fixed::from_ratio($th, 100),
            mv: $mv,
        }
    };
}

pub const SPELL_CARD_COUNT: usize = 36;
pub static SPELL_CARDS: [SpellCard; SPELL_CARD_COUNT] = [
    // Butcher (14) — 100% -> 78% -> 28%: Boomerang Cleaver + Pillar Rampage + Cross Cleaver
    card!(
        14,
        "Boomerang Cleaver",
        "回旋重砍刀",
        100,
        MoveKind::BoomerangCleaver
    ),
    card!(
        14,
        "Pillar Rampage",
        "三连撞柱狂冲",
        78,
        MoveKind::BoomerangCleaver
    ),
    card!(
        14,
        "Cross Cleaver",
        "血案十字斩",
        28,
        MoveKind::CrossSlash(SkyKind::Cleaver)
    ),
    // Brood (15) — 100% -> 68% -> 24%: Burrowing Larva Tunnels + Violet Coupling Beams + Triple-Lane Ambush
    card!(
        15,
        "Egg Matrix",
        "虫卵矩阵",
        100,
        MoveKind::BurrowTunnel
    ),
    card!(15, "Coupling Beam", "耦合死锁线", 68, MoveKind::BurrowTunnel),
    card!(15, "Swarm Tide", "屎山虫潮", 24, MoveKind::BurrowTunnel),
    // Golem (16) — 100% -> 70% -> 26%: Radial Magma Fissures + 360 Core Laser + Pre-Telegraphed Shatter Quake
    card!(
        16,
        "Magma Fissure",
        "岩浆地裂",
        100,
        MoveKind::MagmaFissure
    ),
    card!(
        16,
        "Core Meltdown",
        "核心360死光",
        70,
        MoveKind::MagmaFissure
    ),
    card!(16, "Shatter Quake", "碎石震爆", 26, MoveKind::ShatterQuake),
    // Tyrant (17) — 100% -> 72% -> 34%: Planted Sword Recall + KPI Checkerboard + Final Verdict
    card!(
        17,
        "Sword Recall",
        "裁员剑阵",
        100,
        MoveKind::SwordRecall
    ),
    card!(
        17,
        "KPI Checkerboard",
        "KPI审判棋盘",
        72,
        MoveKind::KpiVerdict
    ),
    card!(
        17,
        "Final Verdict",
        "裁员终审",
        34,
        MoveKind::SwordRecall
    ),
    // Mid bosses (roster 300-304)
    // TheDeadline (300) — 100% -> 72% -> 30%: Clockwork Hour/Minute Hands + Alarm Clocks
    card!(
        300,
        "Gantt Sweep",
        "排期红线扫场",
        100,
        MoveKind::ClockHand
    ),
    card!(
        300,
        "Midnight Clock",
        "午夜钟摆节点",
        72,
        MoveKind::ClockHand
    ),
    card!(300, "All-Nighter", "全员通宵", 30, MoveKind::ClockHand),
    // ScopeCreep (301) — 100% -> 75% -> 32%: Sticky Requirement Wall + Gold P0 Chain-Peel + Scope Bloat
    card!(
        301,
        "Sticky Siege",
        "便签围城",
        100,
        MoveKind::StickyWave
    ),
    card!(
        301,
        "Gold P0 Urgent",
        "金色P0急件",
        75,
        MoveKind::StickyWave
    ),
    card!(301, "Scope Bloat", "需求膨胀潮", 32, MoveKind::StickyWave),
    // TheBurnout (302) — 100% -> 74% -> 30%: Flame Vortex + Orbiting Cool Zones + Thermal Runaway
    card!(
        302,
        "Thermal Overload",
        "全场红温过载",
        100,
        MoveKind::FlameVortex
    ),
    card!(
        302,
        "Iced Americano",
        "贴身冰美式",
        74,
        MoveKind::FlameVortex
    ),
    card!(
        302,
        "Thermal Runaway",
        "热失控爆炎",
        30,
        MoveKind::FlameVortex
    ),
    // MergeHell (303) — 100% -> 80% (rapid split) -> 20% (Force Push sprint)
    card!(303, "Mirror Slash", "镜像双斩", 100, MoveKind::MirrorSlash),
    card!(
        303,
        "Merge Conflict",
        "双分支死斗",
        80,
        MoveKind::MergeConflict
    ),
    card!(303, "Force Push", "强推主干", 20, MoveKind::ForcePush),
    // ProdOutage (304) — 100% -> 78% -> 35%: Blackout Snipe + Emergency Server Rollback + Cascade
    card!(
        304,
        "Site Blackout",
        "全站停电宕机",
        100,
        MoveKind::BlackoutSnipe
    ),
    card!(
        304,
        "Server Rollback",
        "着火机柜回滚",
        78,
        MoveKind::BlackoutSnipe
    ),
    card!(
        304,
        "Cascade Meltdown",
        "雪崩级联故障",
        35,
        MoveKind::BlackoutSnipe
    ),
    // KunIdol (305) — 100% -> 70% -> 25%: 2-Bounce Court Bank + Iron Shoulder + 2.5 Encore
    card!(
        305,
        "Spinning Layup",
        "唱跳篮球阵",
        100,
        MoveKind::CourtBank
    ),
    card!(
        305,
        "Iron Shoulder",
        "宗师铁山靠",
        70,
        MoveKind::CourtBank
    ),
    card!(305, "2.5 Encore", "两年半终演", 25, MoveKind::CourtBank),
    // MilkFrogKing (306) — 100% -> 74% -> 28%: Cheek-Inflate Vacuum Inhale + Gapped Sonic Laugh + Totem Resonance
    card!(306, "Cheek Inhale", "鼓腮向心吸", 100, MoveKind::FrogInhale),
    card!(
        306,
        "Belly Laugh Quake",
        "捧腹震全场",
        74,
        MoveKind::FrogInhale
    ),
    card!(
        306,
        "Frog Resonance",
        "蛙王共鸣潮",
        28,
        MoveKind::FrogInhale
    ),
    // PieChartOverlord (307) — 100% -> 74% -> 28%: Pure Dynamic 3-Sector Pie Chart!
    card!(
        307,
        "Q4 Roadmap",
        "下季度大饼图",
        100,
        MoveKind::PieSector
    ),
    card!(
        307,
        "KPI Squeeze",
        "硬挤绩效线",
        74,
        MoveKind::PieSector
    ),
    card!(
        307,
        "All-Hands Sync",
        "画饼翻红",
        28,
        MoveKind::PieSector
    ),
];

/// Tech Debt Auditor (`DebtCollector`) — 100% -> 65% -> 25%.
pub(crate) fn audit_card(phase: u8) -> &'static SpellCard {
    static CARDS: [SpellCard; 3] = [
        card!(
            EnemyId::Tyrant as u16,
            "Seal Rain",
            "审计章雨",
            100,
            MoveKind::DebtAudit
        ),
        card!(
            EnemyId::Tyrant as u16,
            "Interest",
            "复利震荡",
            65,
            MoveKind::DebtAudit
        ),
        card!(
            EnemyId::Tyrant as u16,
            "Seizure",
            "强制清算",
            25,
            MoveKind::DebtAudit
        ),
    ];
    &CARDS[usize::from(phase.min(2))]
}

/// 5F Nasdaq Bell Tower hidden boss (`Valuation Behemoth`) — 100% -> 68% -> 30%.
pub(crate) fn nasdaq_card(phase: u8) -> &'static SpellCard {
    static CARDS: [SpellCard; 3] = [
        card!(
            EnemyId::Tyrant as u16,
            "Valuation Grid",
            "估值审判盘",
            100,
            MoveKind::MarketFlip
        ),
        card!(
            EnemyId::Tyrant as u16,
            "Margin Call",
            "杠杆爆仓潮",
            68,
            MoveKind::MarketFlip
        ),
        card!(
            EnemyId::Tyrant as u16,
            "Bell Liquidation",
            "敲钟终极清算",
            30,
            MoveKind::BearCrash
        ),
    ];
    &CARDS[usize::from(phase.min(2))]
}

/// B2 Core Prod Database hidden boss (`Legacy Monolith`) — 100% -> 70% -> 32%.
pub(crate) fn monolith_card(phase: u8) -> &'static SpellCard {
    static CARDS: [SpellCard; 3] = [
        card!(
            EnemyId::Golem as u16,
            "Schema Lock",
            "祖传表锁死",
            100,
            MoveKind::SqlGridLock
        ),
        card!(
            EnemyId::Golem as u16,
            "Data Flood",
            "核心数据死光",
            70,
            MoveKind::SqlGridLock
        ),
        card!(
            EnemyId::Golem as u16,
            "Core Collapse",
            "主库级联崩溃",
            32,
            MoveKind::SqlGridLock
        ),
    ];
    &CARDS[usize::from(phase.min(2))]
}

/// 6F 404 Secret Floor hidden boss (`404 Undefined Behavior`) — 100% -> 72% -> 36%.
pub(crate) fn void404_card(phase: u8) -> &'static SpellCard {
    static CARDS: [SpellCard; 3] = [
        card!(
            EnemyId::ProdOutage as u16,
            "Memory Shift",
            "越界形态变换",
            100,
            MoveKind::GlitchMorph
        ),
        card!(
            EnemyId::ProdOutage as u16,
            "Null Cascade",
            "空指针雪崩",
            72,
            MoveKind::GlitchMorph
        ),
        card!(
            EnemyId::ProdOutage as u16,
            "Segfault Void",
            "段错误虚空",
            36,
            MoveKind::VoidCorrupt
        ),
    ];
    &CARDS[usize::from(phase.min(2))]
}

/// The card for `kind` at `phase` (0 = opening, 1 = P2, 2 = P3), if any.
pub fn boss_card(kind: EnemyId, phase: u8) -> Option<&'static SpellCard> {
    let boss = kind.roster_id().unwrap_or(kind as u16);
    SPELL_CARDS
        .iter()
        .filter(|c| c.boss == boss)
        .nth(usize::from(phase))
}
