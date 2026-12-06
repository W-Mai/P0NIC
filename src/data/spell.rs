//! Boss spell cards: each boss has 3 cards triggered by HP-fraction thresholds.
//! `boss` is `EnemyId as u16` for the four playable bosses, or a roster id
//! (300+) for the five upcoming bosses (data-only until the roster is wired).
//! `pattern` selects a danmaku generator (see `sim::danmaku`).

use super::Text;

pub struct SpellCard {
    pub boss: u16,
    pub name: Text,
    /// Danmaku generator pattern id.
    pub pattern: u8,
    /// Activates when HP fraction drops to/below this value.
    pub threshold: Fixed,
}

use mirui::types::Fixed;

macro_rules! card {
    ($boss:expr, $en:expr, $zh:expr, $pat:expr, $th:expr) => {
        SpellCard {
            boss: $boss,
            name: ($en, $zh),
            pattern: $pat,
            threshold: Fixed::from_ratio($th, 100),
        }
    };
}

pub const SPELL_CARD_COUNT: usize = 27;
pub static SPELL_CARDS: [SpellCard; SPELL_CARD_COUNT] = [
    // Butcher (14)
    card!(14, "Cleaver Ring", "劈刀环", 2, 100),
    card!(14, "Blood Spiral", "血螺旋", 1, 66),
    card!(14, "Slaughter Cross", "屠戮十字", 3, 33),
    // Brood (15)
    card!(15, "Spawn Scatter", "孵散射", 5, 100),
    card!(15, "Brood Rose", "巢玫瑰", 6, 66),
    card!(15, "Swarm Delay", "群迟爆", 9, 33),
    // Golem (16)
    card!(16, "Stone Ring", "石环", 2, 100),
    card!(16, "Quake Layers", "震多层", 10, 66),
    card!(16, "Core Laser", "核激光", 8, 33),
    // Tyrant (17)
    card!(17, "Tyrant Fan", "暴君扇", 7, 100),
    card!(17, "Orb Spiral", "珠螺旋", 1, 66),
    card!(17, "Doom Curve", "灭曲线", 11, 33),
    // Roster bosses (data-only)
    card!(300, "Deadline Ring", "死线环", 2, 100),
    card!(300, "Hour Spiral", "时螺旋", 1, 66),
    card!(300, "Final Tick", "终刻", 9, 33),
    card!(301, "Creep Scatter", "蔓延散射", 5, 100),
    card!(301, "Scope Rose", "范围玫瑰", 6, 66),
    card!(301, "Hydra Layers", "九头多层", 10, 33),
    card!(302, "Ash Ring", "烬环", 2, 100),
    card!(302, "Ember Spiral", "余烬螺旋", 1, 66),
    card!(302, "Burnout Curve", "燃尽曲线", 11, 33),
    card!(303, "Conflict Cross", "冲突十字", 3, 100),
    card!(303, "Branch Spiral", "分支螺旋", 1, 66),
    card!(303, "Merge Laser", "合并激光", 8, 33),
    card!(304, "Siren Ring", "警报环", 2, 100),
    card!(304, "Outage Layers", "事故多层", 10, 66),
    card!(304, "Blackout Curve", "黑幕曲线", 11, 33),
];
