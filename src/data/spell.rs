//! Boss spell cards: each boss has 3 cards triggered by HP-fraction thresholds
//! (100% / 66% / 33%). `boss` is `EnemyId as u16` for the four main bosses, or a
//! roster id (300+) for the five mid bosses. `pattern` selects a supplementary
//! danmaku generator; `mv` is the card's main large-area move (see `sim::danmaku`).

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
}

pub struct SpellCard {
    pub boss: u16,
    pub name: Text,
    /// Supplementary danmaku generator pattern id.
    pub pattern: u8,
    /// Activates when HP fraction drops to/below this value.
    pub threshold: Fixed,
    /// The card's main large-area move.
    pub mv: MoveKind,
}

macro_rules! card {
    ($boss:expr, $en:expr, $zh:expr, $pat:expr, $th:expr, $mv:expr) => {
        SpellCard {
            boss: $boss,
            name: ($en, $zh),
            pattern: $pat,
            threshold: Fixed::from_ratio($th, 100),
            mv: $mv,
        }
    };
}

pub const SPELL_CARD_COUNT: usize = 27;
pub static SPELL_CARDS: [SpellCard; SPELL_CARD_COUNT] = [
    // Butcher (14) — Redline Charge + 3D Support Pillars + Cross Cleaver
    card!(
        14,
        "Redline Charge",
        "红毯锁链冲锋",
        2,
        100,
        MoveKind::SweepLine(SkyKind::Cleaver)
    ),
    card!(
        14,
        "Pillar Rampage",
        "三连撞柱狂冲",
        3,
        66,
        MoveKind::ExpandRings
    ),
    card!(
        14,
        "Cross Cleaver",
        "血案十字斩",
        1,
        33,
        MoveKind::LaserSweep(SkyKind::Cleaver)
    ),
    // Brood (15) — Egg Matrix + Violet Coupling Beams + Swarm Tide
    card!(
        15,
        "Egg Matrix",
        "虫卵矩阵",
        5,
        100,
        MoveKind::SkyFall(SkyKind::Egg)
    ),
    card!(
        15,
        "Coupling Beam",
        "耦合死锁线",
        6,
        66,
        MoveKind::ExpandRings
    ),
    card!(15, "Swarm Tide", "屎山虫潮", 9, 33, MoveKind::SpawnRing),
    // Golem (16) — Boulder Cover + 360 Core Laser + Shatter Quake
    card!(
        16,
        "Gravity Boulders",
        "重力巨石阵",
        2,
        100,
        MoveKind::SkyFall(SkyKind::Boulder)
    ),
    card!(
        16,
        "Core Meltdown",
        "核心360死光",
        8,
        66,
        MoveKind::LaserSweep(SkyKind::Boulder)
    ),
    card!(16, "Shatter Quake", "碎石震爆", 3, 33, MoveKind::MultiRing),
    // Tyrant (17) — Algorithm Spiral + KPI Checkerboard + Layoff Verdict
    card!(
        17,
        "Algorithm Box",
        "算法黑盒考场",
        7,
        100,
        MoveKind::SkyFall(SkyKind::Sword)
    ),
    card!(
        17,
        "KPI Checkerboard",
        "KPI审判棋盘",
        3,
        66,
        MoveKind::MultiRing
    ),
    card!(
        17,
        "Final Verdict",
        "裁员终审",
        11,
        33,
        MoveKind::LaserSweep(SkyKind::Sword)
    ),
    // Mid bosses (roster 300-304)
    // TheDeadline (300) — Gantt Line + Midnight Pendulum + All-Nighter
    card!(
        300,
        "Gantt Sweep",
        "排期红线扫场",
        2,
        100,
        MoveKind::SweepLine(SkyKind::Calendar)
    ),
    card!(
        300,
        "Midnight Clock",
        "午夜钟摆节点",
        8,
        66,
        MoveKind::LaserSweep(SkyKind::Calendar)
    ),
    card!(300, "All-Nighter", "全员通宵", 3, 33, MoveKind::MultiRing),
    // ScopeCreep (301) — Sticky Wall + Gold P0 Note + Scope Blackhole
    card!(
        301,
        "Sticky Siege",
        "便签围城",
        5,
        100,
        MoveKind::SkyFall(SkyKind::StickyNote)
    ),
    card!(
        301,
        "Gold P0 Urgent",
        "金色P0急件",
        6,
        66,
        MoveKind::ExpandRings
    ),
    card!(
        301,
        "Scope Bloat",
        "需求膨胀潮",
        10,
        33,
        MoveKind::MultiRing
    ),
    // TheBurnout (302) — Overheat + Orbiting Cool Zones + Thermal Runaway
    card!(
        302,
        "Thermal Overload",
        "全场红温过载",
        2,
        100,
        MoveKind::ExpandRings
    ),
    card!(
        302,
        "Iced Americano",
        "贴身冰美式",
        3,
        66,
        MoveKind::SkyFall(SkyKind::Ember)
    ),
    card!(
        302,
        "Thermal Runaway",
        "热失控爆炎",
        8,
        33,
        MoveKind::LaserSweep(SkyKind::Ember)
    ),
    // MergeHell (303) — Code Rain + Dual Branch Split + Force Push
    card!(303, "Code Rain", "冲突代码雨", 3, 100, MoveKind::CodeRain),
    card!(
        303,
        "Merge Conflict",
        "双分支死斗",
        1,
        66,
        MoveKind::MergeConflict
    ),
    card!(
        303,
        "Force Push",
        "强推主干",
        8,
        33,
        MoveKind::LaserSweep(SkyKind::CodeBlock)
    ),
    // ProdOutage (304) — Blackout + Emergency Server Rollback + Cascade
    card!(
        304,
        "Site Blackout",
        "全站停电宕机",
        2,
        100,
        MoveKind::SkyFall(SkyKind::Pager)
    ),
    card!(
        304,
        "Server Rollback",
        "着火机柜回滚",
        3,
        66,
        MoveKind::ExpandRings
    ),
    card!(
        304,
        "Cascade Meltdown",
        "雪崩级联故障",
        10,
        33,
        MoveKind::MultiRing
    ),
];

/// The Collector shares the Tyrant's health thresholds and timing. The
/// attack, HUD and phase callout must all select the same role-specific card.
pub(crate) fn audit_card(phase: u8) -> &'static SpellCard {
    static CARDS: [SpellCard; 3] = [
        card!(
            EnemyId::Tyrant as u16,
            "Seal rain",
            "审计章雨",
            7,
            100,
            MoveKind::SkyFall(SkyKind::AuditStamp)
        ),
        card!(
            EnemyId::Tyrant as u16,
            "Interest",
            "复利震荡",
            3,
            66,
            MoveKind::MultiRing
        ),
        card!(
            EnemyId::Tyrant as u16,
            "Seizure",
            "强制清算",
            11,
            33,
            MoveKind::LaserSweep(SkyKind::AuditStamp)
        ),
    ];
    &CARDS[usize::from(phase.min(2))]
}

/// The card for `kind` at `phase` (0 = 100%, 1 = 66%, 2 = 33%), if any.
pub fn boss_card(kind: EnemyId, phase: u8) -> Option<&'static SpellCard> {
    let boss = kind.roster_id().unwrap_or(kind as u16);
    let th = match phase {
        0 => 100,
        1 => 66,
        _ => 33,
    };
    let want = Fixed::from_ratio(th, 100);
    SPELL_CARDS
        .iter()
        .find(|c| c.boss == boss && c.threshold == want)
}
