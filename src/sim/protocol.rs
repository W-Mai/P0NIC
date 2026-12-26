//! KPI Heat Protocols (6 toggleable modifiers) and Endless Overtime lap mutators.

use mirui::types::Fixed;

use super::Sim;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct KpiProtocol(pub u8);

impl KpiProtocol {
    pub const NONE: Self = Self(0);
    pub const OTS_LOCK: u8 = 1 << 0;
    pub const LOAN_SHARK: u8 = 1 << 1;
    pub const REFACTOR_FREEZE: u8 = 1 << 2;
    pub const ELITE_QUOTA: u8 = 1 << 3;
    pub const TEMPO_996: u8 = 1 << 4;
    pub const GLASS_KPI: u8 = 1 << 5;
    pub const ALL_MASK: u8 = 0b0011_1111;
    pub const BITS: [u8; 6] = [
        Self::OTS_LOCK,
        Self::LOAN_SHARK,
        Self::REFACTOR_FREEZE,
        Self::ELITE_QUOTA,
        Self::TEMPO_996,
        Self::GLASS_KPI,
    ];

    pub const fn has(self, bit: u8) -> bool {
        (self.0 & bit) != 0
    }

    pub const fn toggle(self, bit: u8) -> Self {
        Self((self.0 ^ bit) & Self::ALL_MASK)
    }

    pub const fn active_count(self) -> u8 {
        (self.0 & Self::ALL_MASK).count_ones() as u8
    }

    /// Total score multiplier percentage (`100..=240`).
    pub const fn score_mult_pct(self) -> u16 {
        let mut pct = 100u16;
        if self.has(Self::OTS_LOCK) {
            pct += 25;
        }
        if self.has(Self::LOAN_SHARK) {
            pct += 20;
        }
        if self.has(Self::REFACTOR_FREEZE) {
            pct += 20;
        }
        if self.has(Self::ELITE_QUOTA) {
            pct += 30;
        }
        if self.has(Self::TEMPO_996) {
            pct += 20;
        }
        if self.has(Self::GLASS_KPI) {
            pct += 25;
        }
        pct
    }

    /// Total KPI heat points (`0..=14`).
    pub const fn heat_points(self) -> u8 {
        let mut heat = 0u8;
        if self.has(Self::OTS_LOCK) {
            heat += 2;
        }
        if self.has(Self::LOAN_SHARK) {
            heat += 2;
        }
        if self.has(Self::REFACTOR_FREEZE) {
            heat += 2;
        }
        if self.has(Self::ELITE_QUOTA) {
            heat += 3;
        }
        if self.has(Self::TEMPO_996) {
            heat += 2;
        }
        if self.has(Self::GLASS_KPI) {
            heat += 3;
        }
        heat
    }

    /// `(en, zh)` short title for one protocol bit.
    pub const fn bit_name(bit: u8) -> (&'static str, &'static str) {
        match bit {
            Self::OTS_LOCK => ("OTS Lock", "强制3D"),
            Self::LOAN_SHARK => ("Loan Shark", "高利技术债"),
            Self::REFACTOR_FREEZE => ("No Refactor", "禁现金重构"),
            Self::ELITE_QUOTA => ("Elite Quota", "全员精英"),
            Self::TEMPO_996 => ("996 Tempo", "996加速"),
            Self::GLASS_KPI => ("Glass KPI", "脆皮绩效"),
            _ => ("None", "无"),
        }
    }

    /// `(en, zh)` effect summary for one protocol bit.
    pub const fn bit_desc(bit: u8) -> (&'static str, &'static str) {
        match bit {
            Self::OTS_LOCK => ("3D camera locked (+25%)", "锁定3D越肩视角 (+25%)"),
            Self::LOAN_SHARK => ("Tech Debt +50% faster (+20%)", "技术债涨幅+50% (+20%)"),
            Self::REFACTOR_FREEZE => (
                "Shop cash refactor disabled (+20%)",
                "商店禁用现金重构 (+20%)",
            ),
            Self::ELITE_QUOTA => (
                "2x elites, Boss HP +25% (+30%)",
                "精英率翻倍, Boss血+25% (+30%)",
            ),
            Self::TEMPO_996 => ("Enemy & shot speed +18% (+20%)", "敌移速与弹速+18% (+20%)"),
            Self::GLASS_KPI => (
                "Max HP -25%, Crit DMG +35% (+25%)",
                "生命-25%, 暴伤+35% (+25%)",
            ),
            _ => ("", ""),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum EndlessMutator {
    DoubleQuota = 0,
    CrossDeptSwarm = 1,
    MidnightDeploy = 2,
    InfiniteSprint = 3,
}

impl EndlessMutator {
    pub const fn name(self) -> (&'static str, &'static str) {
        match self {
            Self::DoubleQuota => ("Double Quota", "双倍绩效"),
            Self::CrossDeptSwarm => ("Cross-Dept Swarm", "跨部门联动"),
            Self::MidnightDeploy => ("Midnight Deploy", "通宵发布"),
            Self::InfiniteSprint => ("Infinite Sprint", "无限冲刺"),
        }
    }

    pub const fn desc(self) -> (&'static str, &'static str) {
        match self {
            Self::DoubleQuota => (
                "Swarm +25%, Gold +35%, higher tiers",
                "敌群+25%, 掉金+35%, 高阶上浮",
            ),
            Self::CrossDeptSwarm => ("Mixed elite squads & extra crates", "多精英混编, 掉箱提升"),
            Self::MidnightDeploy => (
                "All units +12% speed, stronger Debt",
                "全员提速+12%, 债效与压力双增",
            ),
            Self::InfiniteSprint => (
                "Escalating HP & loot every lap",
                "每圈持续叠层, 血量与暴击掉率上浮",
            ),
        }
    }
}

impl Sim {
    pub fn set_kpi_protocol(&mut self, protocol: KpiProtocol) {
        self.kpi_protocol = if self.daily_run {
            KpiProtocol::NONE
        } else {
            KpiProtocol(protocol.0 & KpiProtocol::ALL_MASK)
        };
    }

    pub fn endless_lap_mutator(&self) -> Option<EndlessMutator> {
        None
    }

    pub fn can_continue_endless(&self) -> bool {
        false
    }

    pub fn continue_endless_lap(&mut self) -> bool {
        false
    }

    pub fn settle_endless_extension(&mut self) {}

    pub fn enemy_bullet_speed_mult(&self) -> Fixed {
        Fixed::ONE
    }
}
