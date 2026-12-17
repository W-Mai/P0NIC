//! Boss spell cards: each boss has 3 cards triggered by HP-fraction thresholds
//! (100% / 66% / 33%). `boss` is `EnemyId as u16` for the four main bosses, or a
//! roster id (300+) for the five mid bosses. `mv` is the card's main large-area
//! move (see `sim::danmaku`).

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
}

pub struct SpellCard {
    pub boss: u16,
    pub name: Text,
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
            threshold: Fixed::from_ratio($th, 100),
            mv: $mv,
        }
    };
}

pub const SPELL_CARD_COUNT: usize = 36;
pub static SPELL_CARDS: [SpellCard; SPELL_CARD_COUNT] = [
    // Butcher (14) — Redline Cleave + 3-Hit Pillar Rampage + Cross Cleaver
    card!(
        14,
        "Redline Cleave",
        "红毯斩击线",
        100,
        MoveKind::SweepLine(SkyKind::Cleaver)
    ),
    card!(
        14,
        "Pillar Rampage",
        "三连撞柱狂冲",
        66,
        MoveKind::ExpandRings
    ),
    card!(
        14,
        "Cross Cleaver",
        "血案十字斩",
        33,
        MoveKind::CrossSlash(SkyKind::Cleaver)
    ),
    // Brood (15) — Egg Matrix + Violet Coupling Beams + Swarm Tide
    card!(
        15,
        "Egg Matrix",
        "虫卵矩阵",
        100,
        MoveKind::SkyFall(SkyKind::Egg)
    ),
    card!(15, "Coupling Beam", "耦合死锁线", 66, MoveKind::ExpandRings),
    card!(15, "Swarm Tide", "屎山虫潮", 33, MoveKind::SpawnRing),
    // Golem (16) — Boulder Cover + 360 Core Laser + Shatter Quake
    card!(
        16,
        "Gravity Boulders",
        "重力巨石阵",
        100,
        MoveKind::SkyFall(SkyKind::Boulder)
    ),
    card!(
        16,
        "Core Meltdown",
        "核心360死光",
        66,
        MoveKind::LaserSweep(SkyKind::Boulder)
    ),
    card!(16, "Shatter Quake", "碎石震爆", 33, MoveKind::MultiRing),
    // Tyrant (17) — Algorithm Box + KPI Checkerboard + Layoff Verdict
    card!(
        17,
        "Algorithm Box",
        "算法黑盒考场",
        100,
        MoveKind::BoxTrap(SkyKind::Sword)
    ),
    card!(
        17,
        "KPI Checkerboard",
        "KPI审判棋盘",
        66,
        MoveKind::MultiRing
    ),
    card!(
        17,
        "Final Verdict",
        "裁员终审",
        33,
        MoveKind::LaserSweep(SkyKind::Sword)
    ),
    // Mid bosses (roster 300-304)
    // TheDeadline (300) — Gantt Line + Midnight Pendulum + All-Nighter
    card!(
        300,
        "Gantt Sweep",
        "排期红线扫场",
        100,
        MoveKind::SweepLine(SkyKind::Calendar)
    ),
    card!(
        300,
        "Midnight Clock",
        "午夜钟摆节点",
        66,
        MoveKind::LaserSweep(SkyKind::Calendar)
    ),
    card!(300, "All-Nighter", "全员通宵", 33, MoveKind::MultiRing),
    // ScopeCreep (301) — Sticky Wall + Gold P0 Note + Scope Blackhole
    card!(
        301,
        "Sticky Siege",
        "便签围城",
        100,
        MoveKind::SkyFall(SkyKind::StickyNote)
    ),
    card!(
        301,
        "Gold P0 Urgent",
        "金色P0急件",
        66,
        MoveKind::ExpandRings
    ),
    card!(301, "Scope Bloat", "需求膨胀潮", 33, MoveKind::MultiRing),
    // TheBurnout (302) — Overheat + Orbiting Cool Zones + Thermal Runaway
    card!(
        302,
        "Thermal Overload",
        "全场红温过载",
        100,
        MoveKind::SkyFall(SkyKind::Ember)
    ),
    card!(
        302,
        "Iced Americano",
        "贴身冰美式",
        66,
        MoveKind::SkyFall(SkyKind::Ember)
    ),
    card!(
        302,
        "Thermal Runaway",
        "热失控爆炎",
        33,
        MoveKind::LaserSweep(SkyKind::Ember)
    ),
    // MergeHell (303) — Code Rain + Dual Branch Split + Force Push
    card!(303, "Code Rain", "冲突代码雨", 100, MoveKind::CodeRain),
    card!(
        303,
        "Merge Conflict",
        "双分支死斗",
        66,
        MoveKind::MergeConflict
    ),
    card!(
        303,
        "Force Push",
        "强推主干",
        33,
        MoveKind::LaserSweep(SkyKind::CodeBlock)
    ),
    // ProdOutage (304) — Blackout + Emergency Server Rollback + Cascade
    card!(
        304,
        "Site Blackout",
        "全站停电宕机",
        100,
        MoveKind::SkyFall(SkyKind::Pager)
    ),
    card!(
        304,
        "Server Rollback",
        "着火机柜回滚",
        66,
        MoveKind::ExpandRings
    ),
    card!(
        304,
        "Cascade Meltdown",
        "雪崩级联故障",
        33,
        MoveKind::MultiRing
    ),
    // KunIdol (305) — Spinning Layup + Iron Shoulder + 2.5 Encore
    card!(
        305,
        "Spinning Layup",
        "唱跳篮球阵",
        100,
        MoveKind::SkyFall(SkyKind::Basketball)
    ),
    card!(
        305,
        "Iron Shoulder",
        "宗师铁山靠",
        66,
        MoveKind::CrossSlash(SkyKind::Basketball)
    ),
    card!(
        305,
        "2.5 Encore",
        "两年半终演",
        33,
        MoveKind::BoxTrap(SkyKind::Basketball)
    ),
    // MilkFrogKing (306) — Frog Kung-Fu + Belly Laugh Quake + Crawling Stampede
    card!(306, "Frog Kung-Fu", "奶蛙功夫掌", 100, MoveKind::Palm),
    card!(
        306,
        "Belly Laugh Quake",
        "捧腹震全场",
        66,
        MoveKind::ExpandRings
    ),
    card!(
        306,
        "Frog Stampede",
        "全员趴地狂奔",
        33,
        MoveKind::SweepLine(SkyKind::FrogCrown)
    ),
    // PieChartOverlord (307) — Q4 Roadmap + Laser Pointer + All-Hands Sync
    card!(
        307,
        "Q4 Roadmap",
        "下季度大饼图",
        100,
        MoveKind::SkyFall(SkyKind::PieSlice)
    ),
    card!(
        307,
        "Laser Pointer",
        "PPT指点江山",
        66,
        MoveKind::LaserSweep(SkyKind::PieSlice)
    ),
    card!(
        307,
        "All-Hands Sync",
        "全员对齐大闭环",
        33,
        MoveKind::BoxTrap(SkyKind::PieSlice)
    ),
];

/// The Collector shares the Tyrant's health thresholds and timing. The
/// attack, HUD and phase callout must all select the same role-specific card.
pub(crate) fn audit_card(phase: u8) -> &'static SpellCard {
    static CARDS: [SpellCard; 3] = [
        card!(
            EnemyId::Tyrant as u16,
            "Seal Rain",
            "审计章雨",
            100,
            MoveKind::SkyFall(SkyKind::AuditStamp)
        ),
        card!(
            EnemyId::Tyrant as u16,
            "Interest",
            "复利震荡",
            66,
            MoveKind::MultiRing
        ),
        card!(
            EnemyId::Tyrant as u16,
            "Seizure",
            "强制清算",
            33,
            MoveKind::LaserSweep(SkyKind::AuditStamp)
        ),
    ];
    &CARDS[usize::from(phase.min(2))]
}

/// 5F Nasdaq Bell Tower hidden boss (`Valuation Behemoth`) spell cards.
pub(crate) fn nasdaq_card(phase: u8) -> &'static SpellCard {
    static CARDS: [SpellCard; 3] = [
        card!(
            EnemyId::Tyrant as u16,
            "Valuation Grid",
            "估值审判盘",
            100,
            MoveKind::SkyFall(SkyKind::AuditStamp)
        ),
        card!(
            EnemyId::Tyrant as u16,
            "Margin Call",
            "杠杆爆仓潮",
            66,
            MoveKind::MultiRing
        ),
        card!(
            EnemyId::Tyrant as u16,
            "Bell Liquidation",
            "敲钟终极清算",
            33,
            MoveKind::LaserSweep(SkyKind::AuditStamp)
        ),
    ];
    &CARDS[usize::from(phase.min(2))]
}

/// B2 Core Prod Database hidden boss (`Legacy Monolith`) spell cards.
pub(crate) fn monolith_card(phase: u8) -> &'static SpellCard {
    static CARDS: [SpellCard; 3] = [
        card!(
            EnemyId::Golem as u16,
            "Schema Lock",
            "祖传表锁死",
            100,
            MoveKind::SkyFall(SkyKind::Boulder)
        ),
        card!(
            EnemyId::Golem as u16,
            "Data Flood",
            "核心数据死光",
            66,
            MoveKind::LaserSweep(SkyKind::Boulder)
        ),
        card!(
            EnemyId::Golem as u16,
            "Core Collapse",
            "主库级联崩溃",
            33,
            MoveKind::MultiRing
        ),
    ];
    &CARDS[usize::from(phase.min(2))]
}

/// 6F 404 Secret Floor hidden boss (`404 Undefined Behavior`) spell cards.
pub(crate) fn void404_card(phase: u8) -> &'static SpellCard {
    static CARDS: [SpellCard; 3] = [
        card!(
            EnemyId::ProdOutage as u16,
            "Memory Shift",
            "越界形态变换",
            100,
            MoveKind::CodeRain
        ),
        card!(
            EnemyId::ProdOutage as u16,
            "Null Cascade",
            "空指针雪崩",
            66,
            MoveKind::CrossSlash(SkyKind::CodeBlock)
        ),
        card!(
            EnemyId::ProdOutage as u16,
            "Segfault Void",
            "段错误虚空",
            33,
            MoveKind::MergeConflict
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
