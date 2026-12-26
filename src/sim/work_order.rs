//! Tower Work Order choice encounters (opt-in floor beacon, private RNG).

use mirui::types::Fixed;

use super::Sim;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum WorkOrderKind {
    #[default]
    HrInterview = 0,
    DualDirectorPoach = 1,
    CanaryRollout = 2,
    OutsourcingContract = 3,
    DebtSecuritization = 4,
    ShadowSpecReview = 5,
}

impl WorkOrderKind {
    pub const ALL: [Self; 6] = [
        Self::HrInterview,
        Self::DualDirectorPoach,
        Self::CanaryRollout,
        Self::OutsourcingContract,
        Self::DebtSecuritization,
        Self::ShadowSpecReview,
    ];

    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::HrInterview),
            1 => Some(Self::DualDirectorPoach),
            2 => Some(Self::CanaryRollout),
            3 => Some(Self::OutsourcingContract),
            4 => Some(Self::DebtSecuritization),
            5 => Some(Self::ShadowSpecReview),
            _ => None,
        }
    }

    pub const fn name(self) -> (&'static str, &'static str) {
        match self {
            Self::HrInterview => ("HR Interview Room", "HR谈话室"),
            Self::DualDirectorPoach => ("Dual Director Poach", "双总监抢人"),
            Self::CanaryRollout => ("Canary Rollout Switch", "灰度发布开关"),
            Self::OutsourcingContract => ("Outsourcing Contract", "外包血汗合同"),
            Self::DebtSecuritization => ("Debt Securitization", "技术债证券化"),
            Self::ShadowSpecReview => ("Shadow Spec Review", "神秘需求评审"),
        }
    }

    pub const fn subtitle(self) -> (&'static str, &'static str) {
        match self {
            Self::HrInterview => (
                "HR slides two folders across the desk.",
                "HR推来两份文件夹, 让你当场二选一.",
            ),
            Self::DualDirectorPoach => (
                "Two VPs offer headcount and enemy turf.",
                "两位总监抢着挖你, 另一边必来找茬.",
            ),
            Self::CanaryRollout => (
                "Traffic flag sits on the prod switch.",
                "生产环境灰度开关就在眼前.",
            ),
            Self::OutsourcingContract => (
                "Headcount freeze meets urgent sprint.",
                "编制冻结, 但需求今晚必须上线.",
            ),
            Self::DebtSecuritization => (
                "Finance wants to repackage your bugs.",
                "财务想把你的技术债打包上市.",
            ),
            Self::ShadowSpecReview => (
                "Unlisted PRD leaks from the floor printer.",
                "打印机吐出一份未公开的需求文档.",
            ),
        }
    }

    pub const fn option_label(self, opt: u8) -> (&'static str, &'static str) {
        match (self, opt) {
            (Self::HrInterview, 0) => ("Take N+1 Severance", "拿N+1赔偿"),
            (Self::HrInterview, 1) => ("Sign Non-Compete", "硬签竞业协议"),
            (Self::HrInterview, _) => ("Leave On Read", "已读不回"),

            (Self::DualDirectorPoach, 0) => ("Side With Arch VP", "站队架构总监"),
            (Self::DualDirectorPoach, 1) => ("Side With Biz VP", "站队业务总监"),
            (Self::DualDirectorPoach, _) => ("Play Dumb", "两边装傻"),

            (Self::CanaryRollout, 0) => ("Full Canary Load", "全量灰度加压"),
            (Self::CanaryRollout, 1) => ("Emergency Rollback", "紧急回滚止损"),
            (Self::CanaryRollout, _) => ("Hold Baseline", "维持现状"),

            (Self::OutsourcingContract, 0) => ("Sign Outsourced Intern", "签外包实习生"),
            (Self::OutsourcingContract, 1) => ("Crunch Solo", "自己卷到底"),
            (Self::OutsourcingContract, _) => ("Reject Ticket", "退回流程"),

            (Self::DebtSecuritization, 0) => ("Sell Debt Bundle", "打包卖给投资人"),
            (Self::DebtSecuritization, 1) => ("Cash Buyback", "现金回购降杠杆"),
            (Self::DebtSecuritization, _) => ("Hold Position", "暂不操作"),

            (Self::ShadowSpecReview, 0) => ("Refactor T1 Stack", "重构低阶库存"),
            (Self::ShadowSpecReview, 1) => ("Leak Blueprints", "潜入拿机密"),
            (Self::ShadowSpecReview, _) => ("Quietly Adjourn", "低调散会"),
        }
    }

    pub const fn option_detail(self, opt: u8) -> (&'static str, &'static str) {
        match (self, opt) {
            (Self::HrInterview, 0) => (
                "Clear Debt + Gold, lose 1 item",
                "清零债务+大额材料, 拆1件被动",
            ),
            (Self::HrInterview, 1) => (
                "+35% Debt, gain T3/T4 RuleBreaker",
                "+35%债, 立得T3/T4破局道具",
            ),
            (Self::HrInterview, _) => ("Heal 15% Max HP", "回复15%最大生命"),

            (Self::DualDirectorPoach, 0) => (
                "Gain T2-T4 Middleware, +2 next elites",
                "得高阶中间件, 下房+2精英",
            ),
            (Self::DualDirectorPoach, 1) => (
                "Upgrade 1 weapon + 60 Gold, +2 elites",
                "随机武器升阶+60材料, 下房+2精英",
            ),
            (Self::DualDirectorPoach, _) => ("+12 Shield", "+12蓝盾离开"),

            (Self::CanaryRollout, 0) => (
                "Floor DMG +20%, 2x elites + Hotfix",
                "本层伤害+20%, 精英掉箱翻倍+热修宏",
            ),
            (Self::CanaryRollout, 1) => (
                "Heal 60% + Full Shield, floor Gold -20%",
                "回60%血+满盾, 剩余房材料-20%",
            ),
            (Self::CanaryRollout, _) => ("+25 Gold", "+25材料离开"),

            (Self::OutsourcingContract, 0) => (
                "-65 Gold (or +20% Debt), recruit/upgrade Intern",
                "65材料(不足+20%债), 招募/升级实习生",
            ),
            (Self::OutsourcingContract, 1) => (
                "Perm +12% ASPD/SPD, Max HP -10%",
                "永久+12%攻速移速, 最大生命-10%",
            ),
            (Self::OutsourcingContract, _) => ("+10 Shield", "+10蓝盾离开"),

            (Self::DebtSecuritization, 0) => (
                "+28 Gold per 10% Debt, Auditor ambush",
                "每10%债换+28材料, 下房审计官来袭",
            ),
            (Self::DebtSecuritization, 1) => (
                "-50 Gold: -30% Debt & +12 Max Shield",
                "50材料: -30%债 +12最大蓝盾",
            ),
            (Self::DebtSecuritization, _) => ("+20 Gold", "+20材料离开"),

            (Self::ShadowSpecReview, 0) => (
                "Upgrade all T1 items to random T2",
                "全部T1道具原位升级为随机T2",
            ),
            (Self::ShadowSpecReview, 1) => (
                "Reveal entire floor map + 1 Blueprint",
                "点亮本层全图含密室 +1蓝图碎片",
            ),
            (Self::ShadowSpecReview, _) => ("+25 Gold", "+25材料离开"),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WorkOrderState {
    pub active: bool,
    pub resolved: bool,
    pub room_id: u8,
    pub kind: WorkOrderKind,
    pub x: Fixed,
    pub y: Fixed,
    pub poached_elites: u8,
    pub canary_mode: u8,
}

impl Sim {
    pub fn near_work_order(&self) -> bool {
        false
    }

    pub fn open_work_order(&self) -> bool {
        false
    }

    pub fn work_order_option_enabled(&self, _option: u8) -> bool {
        false
    }

    pub fn resolve_work_order(&mut self, _option: u8) -> bool {
        false
    }
}
