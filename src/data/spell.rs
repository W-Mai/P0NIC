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
    // Butcher (14)
    card!(
        14,
        "Cleaver Rain",
        "剁刀雨",
        2,
        100,
        MoveKind::SkyFall(SkyKind::Cleaver)
    ),
    card!(14, "Boning Palms", "剔骨双掌", 3, 66, MoveKind::Palm),
    card!(
        14,
        "Blood Flow",
        "血案横流",
        1,
        33,
        MoveKind::SweepLine(SkyKind::Cleaver)
    ),
    // Brood (15)
    card!(
        15,
        "Egg Fall",
        "孵卵天降",
        5,
        100,
        MoveKind::SkyFall(SkyKind::Egg)
    ),
    card!(15, "Nest Press", "巢压", 6, 66, MoveKind::Palm),
    card!(15, "Swarm Tide", "虫潮环", 9, 33, MoveKind::SpawnRing),
    // Golem (16)
    card!(
        16,
        "Boulder Field",
        "落石阵",
        2,
        100,
        MoveKind::SkyFall(SkyKind::Boulder)
    ),
    card!(16, "Twin Palm Quake", "双掌拍地", 3, 66, MoveKind::Palm),
    card!(
        16,
        "Core Laser",
        "核心激光",
        8,
        33,
        MoveKind::LaserSweep(SkyKind::Boulder)
    ),
    // Tyrant (17)
    card!(
        17,
        "Sword Rain",
        "剑雨",
        7,
        100,
        MoveKind::SkyFall(SkyKind::Sword)
    ),
    card!(17, "King's Palms", "王之双掌", 3, 66, MoveKind::Palm),
    card!(
        17,
        "Doom Curve",
        "灭世曲线",
        11,
        33,
        MoveKind::LaserSweep(SkyKind::Sword)
    ),
    // Mid bosses (roster 300-304)
    card!(
        300,
        "Calendar Fall",
        "日历天降",
        2,
        100,
        MoveKind::SkyFall(SkyKind::Calendar)
    ),
    card!(300, "Reaper Palms", "镰刀收割", 3, 66, MoveKind::Palm),
    card!(
        300,
        "Midnight Bell",
        "午夜钟声",
        8,
        33,
        MoveKind::LaserSweep(SkyKind::Calendar)
    ),
    card!(
        301,
        "Sticky Note Rain",
        "便利贴雨",
        5,
        100,
        MoveKind::SkyFall(SkyKind::StickyNote)
    ),
    card!(
        301,
        "Scope Expansion",
        "需求膨胀",
        6,
        66,
        MoveKind::ExpandRings
    ),
    card!(301, "Change Storm", "变更风暴", 10, 33, MoveKind::MultiRing),
    card!(
        302,
        "Ember Fall",
        "余烬天降",
        2,
        100,
        MoveKind::SkyFall(SkyKind::Ember)
    ),
    card!(302, "Ash Palms", "灰烬双掌", 3, 66, MoveKind::Palm),
    card!(
        302,
        "Burnout Laser",
        "燃尽激光",
        8,
        33,
        MoveKind::LaserSweep(SkyKind::Ember)
    ),
    card!(303, "Code Rain", "代码雨", 3, 100, MoveKind::CodeRain),
    card!(
        303,
        "Merge Conflict",
        "合并冲突",
        1,
        66,
        MoveKind::MergeConflict
    ),
    card!(
        303,
        "Branch Spiral",
        "分支螺旋",
        8,
        33,
        MoveKind::LaserSweep(SkyKind::CodeBlock)
    ),
    card!(
        304,
        "Pager Rain",
        "呼机雨",
        2,
        100,
        MoveKind::SkyFall(SkyKind::Pager)
    ),
    card!(304, "Alarm Palms", "报警双掌", 3, 66, MoveKind::Palm),
    card!(
        304,
        "Downtime Layers",
        "宕机多层",
        10,
        33,
        MoveKind::MultiRing
    ),
];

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
