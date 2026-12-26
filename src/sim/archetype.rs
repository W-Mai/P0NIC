//! 12 corporate 6-Ring build archetypes (pure integer, zero float).

use super::Sim;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum RingArchetype {
    #[default]
    StandardPipeline = 0,
    MicroserviceAvalanche = 1,
    InfiniteRecursion = 2,
    DropDbNuke = 3,
    RedHotLeverage = 4,
    MeleeDownsize = 5,
    KpiVolley = 6,
    TriPhaseAlchemist = 7,
    VoidConsumer = 8,
    Overclock996 = 9,
    SlackPerpetual = 10,
    InternOutsourcing = 11,
}

impl RingArchetype {
    pub const ALL: [Self; 12] = [
        Self::StandardPipeline,
        Self::MicroserviceAvalanche,
        Self::InfiniteRecursion,
        Self::DropDbNuke,
        Self::RedHotLeverage,
        Self::MeleeDownsize,
        Self::KpiVolley,
        Self::TriPhaseAlchemist,
        Self::VoidConsumer,
        Self::Overclock996,
        Self::SlackPerpetual,
        Self::InternOutsourcing,
    ];

    /// `(en, zh)` display name for HUD badges, Codex/Sandbox, Results and Receipt PNG.
    pub const fn name(self) -> (&'static str, &'static str) {
        match self {
            Self::StandardPipeline => ("Standard Pipeline", "标准流水线"),
            Self::MicroserviceAvalanche => ("Microservice Avalanche", "微服务雪崩流"),
            Self::InfiniteRecursion => ("Infinite Recursion", "全栈无限递归流"),
            Self::DropDbNuke => ("Drop-DB Nuke", "删库跑路核爆流"),
            Self::RedHotLeverage => ("Red-Hot Leverage", "红温杠杆狂暴流"),
            Self::MeleeDownsize => ("Melee Downsize", "近战连打裁员流"),
            Self::KpiVolley => ("KPI Volley", "箭雨KPI穿刺流"),
            Self::TriPhaseAlchemist => ("Tri-Phase Alchemist", "三相元素炼金流"),
            Self::VoidConsumer => ("Void Consumer", "虚空吞噬黑洞流"),
            Self::Overclock996 => ("996 Overclock", "996极速过载流"),
            Self::SlackPerpetual => ("Slack Perpetual", "摸鱼护盾永动流"),
            Self::InternOutsourcing => ("Intern Outsourcing", "实习生外包人海流"),
        }
    }
}

impl Sim {
    /// Classify the current 6-Ring loadout into one of 12 corporate archetypes.
    pub fn ring_archetype(&self) -> RingArchetype {
        RingArchetype::StandardPipeline
    }
}
