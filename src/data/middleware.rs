//! P0NIC 2.0 combat-rule content tables:
//! - 16 Execution-Ring Middleware plugins (`MiddlewareId`)
//! - 6 Chargeable Active Artifacts (`ActiveArtifactId`)
//! - 8 Hotfix Macros (`HotfixMacroId`)
//! - 8 Three-Piece Voxel Transformations (`TransformTag`)
//! - Stratified loot pools and curated transformation tags so sets feel earned.

use super::{ItemId, Text, WeaponId};

/// Which of the 8 three-piece transformation lineages a curated weapon,
/// middleware, active artifact, or signature item contributes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum TransformTag {
    MemeCat = 0,
    AiCode = 1,
    SlackHeal = 2,
    HardwareOps = 3,
    CapitalDebt = 4,
    ElementalAlch = 5,
    VoidKernel = 6,
    CrunchOverdrive = 7,
}

impl TransformTag {
    pub const COUNT: usize = 8;
    pub const ALL: [Self; Self::COUNT] = [
        Self::MemeCat,
        Self::AiCode,
        Self::SlackHeal,
        Self::HardwareOps,
        Self::CapitalDebt,
        Self::ElementalAlch,
        Self::VoidKernel,
        Self::CrunchOverdrive,
    ];

    pub const fn bit(self) -> u8 {
        1u8 << (self as u8)
    }

    pub fn def(self) -> &'static TransformDef {
        &TRANSFORMS[self as usize]
    }
}

pub struct TransformDef {
    pub tag: TransformTag,
    pub name: Text,
    pub short: Text,
    pub desc: Text,
}

pub static TRANSFORMS: [TransformDef; TransformTag::COUNT] = [
    TransformDef {
        tag: TransformTag::MemeCat,
        name: ("Cyber Cat God", "赛博猫神"),
        short: ("Cat", "猫神"),
        desc: (
            "Permanent flight; crits launch homing Hakimi mini-cats.",
            "永久浮空飞行，暴击发射追踪哈基米自爆猫。",
        ),
    },
    TransformDef {
        tag: TransformTag::AiCode,
        name: ("AGI Singularity", "AGI 奇点"),
        short: ("AGI", "奇点"),
        desc: (
            "Hover. Every 5s all slots get -20% CD. Crits call code bolts.",
            "低空悬浮。每 5 秒全环减 20% 冷却，暴击召唤代码雷击。",
        ),
    },
    TransformDef {
        tag: TransformTag::SlackHeal,
        name: ("Zen Capybara", "禅意水豚王"),
        short: ("Zen", "水豚"),
        desc: (
            "Hover. Still for 0.6s grants +6 shield/s and 4x bullet reflect.",
            "低空悬浮。静止 0.6 秒后每秒 +6 蓝盾并 4 倍反弹敌弹。",
        ),
    },
    TransformDef {
        tag: TransformTag::HardwareOps,
        name: ("Firefight Mech", "P0 救火机甲"),
        short: ("Mech", "机甲"),
        desc: (
            "Breach obstacles on dash/contact; shield break triggers full cryo blast.",
            "冲刺直接破障，蓝盾击破时释放全屏液氮冰冻冲击波。",
        ),
    },
    TransformDef {
        tag: TransformTag::CapitalDebt,
        name: ("Capital Reaper", "资本收割者"),
        short: ("Cap", "资本"),
        desc: (
            "+8% damage per 50 materials (max +40%). Gain 25% less Tech Debt.",
            "每 50 材料全伤 +8%（最多 +40%），技术债涨幅减免 25%。",
        ),
    },
    TransformDef {
        tag: TransformTag::ElementalAlch,
        name: ("Tri-Phase Alchemist", "三相炼金师"),
        short: ("Alch", "三相"),
        desc: (
            "Every 5th hit spills Coffee/Oil/Cryo; reactions +45% dmg & +30% range.",
            "每 5 次命中泼洒咖啡/油污/液氮，元素反应伤害 +45% 范围 +30%。",
        ),
    },
    TransformDef {
        tag: TransformTag::VoidKernel,
        name: ("Void Kernel", "虚空内核"),
        short: ("Void", "虚空"),
        desc: (
            "Hover. Every 6 kills collapses a void well; +1 pierce & +25% crit dmg inside.",
            "低空悬浮。每 6 杀生成黑洞吸怪吞弹，弹幕 +1 穿透且黑洞内暴伤 +25%。",
        ),
    },
    TransformDef {
        tag: TransformTag::CrunchOverdrive,
        name: ("996 Overdrive", "996 狂暴引擎"),
        short: ("Rush", "狂暴"),
        desc: (
            "Dash CD -30%; dashing fires a shockwave & grants +35% ASPD +20% SPD for 2.5s.",
            "冲刺冷却 -30%，冲刺释放冲击波并获得 2.5 秒攻速 +35% 移速 +20%。",
        ),
    },
];

/// Which neighboring slots a Middleware plugin rewrites on the 6-slot ring.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MiddlewareScope {
    /// Rewrites the next occupied weapon clockwise on the ring.
    Downstream,
    /// Rewrites both the previous and next occupied weapons on the ring.
    BothNeighbors,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum MiddlewareId {
    RecurseProxy = 0,
    MemoryLeak = 1,
    PointerBus = 2,
    GcBlackHole = 3,
    HotReloadBeam = 4,
    ForkThread = 5,
    EventLoop = 6,
    EspressoPump = 7,
    CryoPipe = 8,
    OrbitMiddleware = 9,
    BountyHook = 10,
    DemolitionDriver = 11,
    HomingRouter = 12,
    FlameBarrel = 13,
    CritCompiler = 14,
    ShieldProxy = 15,
    MirrorProxy = 16,
    KillPipeline = 17,
    QuantumSync = 18,
}

impl MiddlewareId {
    pub const COUNT: usize = 19;
    pub const ALL: [Self; Self::COUNT] = [
        Self::RecurseProxy,
        Self::MemoryLeak,
        Self::PointerBus,
        Self::GcBlackHole,
        Self::HotReloadBeam,
        Self::ForkThread,
        Self::EventLoop,
        Self::EspressoPump,
        Self::CryoPipe,
        Self::OrbitMiddleware,
        Self::BountyHook,
        Self::DemolitionDriver,
        Self::HomingRouter,
        Self::FlameBarrel,
        Self::CritCompiler,
        Self::ShieldProxy,
        Self::MirrorProxy,
        Self::KillPipeline,
        Self::QuantumSync,
    ];

    pub fn def(self) -> &'static MiddlewareDef {
        &MIDDLEWARES[self as usize]
    }
}

pub struct MiddlewareDef {
    pub id: MiddlewareId,
    pub name: Text,
    pub desc: Text,
    pub short: Text,
    pub rarity: u8,
    pub price: [i32; 4],
    pub scope: MiddlewareScope,
    pub tag: TransformTag,
}

pub static MIDDLEWARES: [MiddlewareDef; MiddlewareId::COUNT] = [
    MiddlewareDef {
        id: MiddlewareId::RecurseProxy,
        name: ("Recursion Proxy", "递归代理"),
        desc: (
            "Next weapon splits on hit into 2 children (55% dmg, T4 splits twice).",
            "下游武器命中分裂 2 颗子体（55% 伤，IV 阶双层递归）。",
        ),
        short: ("Split x2", "分裂 x2"),
        rarity: 3,
        price: [48, 72, 108, 156],
        scope: MiddlewareScope::Downstream,
        tag: TransformTag::AiCode,
    },
    MiddlewareDef {
        id: MiddlewareId::MemoryLeak,
        name: ("Memory Leak Plug", "内存泄漏插槽"),
        desc: (
            "Next weapon shots live 2.5x longer and bounce off walls until OOM fusion.",
            "下游弹体寿命 x2.5 并持续弹墙，直达 OOM 超新星聚变。",
        ),
        short: ("Leak+Bounce", "泄漏弹墙"),
        rarity: 4,
        price: [60, 88, 128, 180],
        scope: MiddlewareScope::Downstream,
        tag: TransformTag::VoidKernel,
    },
    MiddlewareDef {
        id: MiddlewareId::PointerBus,
        name: ("Pointer Bus", "指针总线"),
        desc: (
            "Live bullets from adjacent weapons arc high-voltage lightning between them.",
            "上下游活弹之间拉起高压电弧网，持续切伤穿过敌人。",
        ),
        short: ("Arc Net", "高压电弧"),
        rarity: 3,
        price: [50, 74, 110, 158],
        scope: MiddlewareScope::BothNeighbors,
        tag: TransformTag::CapitalDebt,
    },
    MiddlewareDef {
        id: MiddlewareId::GcBlackHole,
        name: ("GC Singularity", "GC 黑洞核"),
        desc: (
            "Next weapon kills spawn a 1.4s black hole pulling foes and eating enemy shots.",
            "下游击杀生成 1.4 秒引力黑洞，吸怪吞弹后反打金弹。",
        ),
        short: ("Black Hole", "吞弹黑洞"),
        rarity: 4,
        price: [62, 90, 130, 184],
        scope: MiddlewareScope::Downstream,
        tag: TransformTag::VoidKernel,
    },
    MiddlewareDef {
        id: MiddlewareId::HotReloadBeam,
        name: ("Hot-Reload Ray", "热更新死光"),
        desc: (
            "Next ranged weapon fires piercing refraction beams (+50% stagger in 3D).",
            "下游远程覆写为瞬时穿透死光，3D 视角对首领破防 +50%。",
        ),
        short: ("Pierce Ray", "穿透死光"),
        rarity: 4,
        price: [58, 86, 124, 176],
        scope: MiddlewareScope::Downstream,
        tag: TransformTag::SlackHeal,
    },
    MiddlewareDef {
        id: MiddlewareId::ForkThread,
        name: ("Multi-Thread Fork", "多线程 Fork"),
        desc: (
            "Next weapon fires +2 fan copies at 70% damage (-10% attack speed).",
            "下游额外并发 2 道扇形副本（70% 伤），攻速 -10%。",
        ),
        short: ("Fan +2", "三线程并发"),
        rarity: 3,
        price: [46, 70, 104, 150],
        scope: MiddlewareScope::Downstream,
        tag: TransformTag::AiCode,
    },
    MiddlewareDef {
        id: MiddlewareId::EventLoop,
        name: ("Event Loop", "事件循环加速"),
        desc: (
            "Upstream crits cut next CD -40%; downstream kills cut prev CD -30%.",
            "上游暴击令下游减 40% 冷却，下游击杀反向令上游减 30%。",
        ),
        short: ("CD Loop", "双向减CD"),
        rarity: 2,
        price: [36, 56, 86, 124],
        scope: MiddlewareScope::BothNeighbors,
        tag: TransformTag::CrunchOverdrive,
    },
    MiddlewareDef {
        id: MiddlewareId::EspressoPump,
        name: ("Espresso Pump", "咖啡因注入泵"),
        desc: (
            "Next weapon splashes coffee. Follow with lightning for 3x damage and faster boss breaks.",
            "下游泼洒咖啡，再接雷系打出 3 倍感电伤害，加速首领过载。",
        ),
        short: ("Wet Coffee", "潮湿感电"),
        rarity: 2,
        price: [34, 52, 80, 118],
        scope: MiddlewareScope::Downstream,
        tag: TransformTag::ElementalAlch,
    },
    MiddlewareDef {
        id: MiddlewareId::CryoPipe,
        name: ("Cryo Pipeline", "液氮散热管"),
        desc: (
            "Next weapon chills and freezes non-bosses, leaving slick cryo zones.",
            "下游命中强力减速并冻结小怪，同时加速首领蓝屏过载。",
        ),
        short: ("Cryo Chill", "液氮冻结"),
        rarity: 2,
        price: [34, 52, 80, 118],
        scope: MiddlewareScope::Downstream,
        tag: TransformTag::ElementalAlch,
    },
    MiddlewareDef {
        id: MiddlewareId::OrbitMiddleware,
        name: ("Orbital Wrapper", "轨道卫星化"),
        desc: (
            "Next weapon bullets orbit around you first before slinging outward.",
            "下游弹幕先高速绕身公转护体，随后沿切线甩出。",
        ),
        short: ("Orbit Shot", "绕身公转"),
        rarity: 3,
        price: [46, 68, 100, 146],
        scope: MiddlewareScope::Downstream,
        tag: TransformTag::MemeCat,
    },
    MiddlewareDef {
        id: MiddlewareId::BountyHook,
        name: ("Bounty Hook", "审计挂钩"),
        desc: (
            "Next weapon kills drop bonus materials & shield; +12% crit dmg per 10% debt.",
            "下游击杀爆额外材料与蓝盾，每 10% 技术债暴伤 +12%。",
        ),
        short: ("Debt Crit", "借债暴击"),
        rarity: 2,
        price: [38, 58, 88, 128],
        scope: MiddlewareScope::Downstream,
        tag: TransformTag::CapitalDebt,
    },
    MiddlewareDef {
        id: MiddlewareId::DemolitionDriver,
        name: ("Breach Driver", "强拆驱动"),
        desc: (
            "Adjacent weapons gain 300% breach force against obstacles and secret walls.",
            "两邻武器获得 300% 物理破障力，直接轰碎掩体与暗墙。",
        ),
        short: ("Breach 3x", "强拆破墙"),
        rarity: 2,
        price: [36, 54, 82, 120],
        scope: MiddlewareScope::BothNeighbors,
        tag: TransformTag::HardwareOps,
    },
    MiddlewareDef {
        id: MiddlewareId::HomingRouter,
        name: ("Homing Router", "追踪路由插件"),
        desc: (
            "Next weapon shots home onto enemies with +20% range and bullet life.",
            "下游弹幕自动追踪敌人，并使射程与寿命 +20%。",
        ),
        short: ("Homing", "自动追踪"),
        rarity: 3,
        price: [48, 72, 108, 154],
        scope: MiddlewareScope::Downstream,
        tag: TransformTag::MemeCat,
    },
    MiddlewareDef {
        id: MiddlewareId::FlameBarrel,
        name: ("Thermal Igniter", "过热助燃插槽"),
        desc: (
            "Next weapon gains +25% damage and ignites oil. Follow with blast or blunt hits to break bosses faster.",
            "下游伤害 +25% 并点燃油面，再接爆炸或钝击加速首领过载。",
        ),
        short: ("Burn +25%", "过热引爆"),
        rarity: 2,
        price: [36, 56, 86, 124],
        scope: MiddlewareScope::Downstream,
        tag: TransformTag::HardwareOps,
    },
    MiddlewareDef {
        id: MiddlewareId::CritCompiler,
        name: ("JIT Crit Core", "JIT 暴击编译核"),
        desc: (
            "Adjacent weapons get -12% cooldown and broadcast Crit haste clockwise.",
            "两邻武器冷却 -12%，暴击时沿 6 环广播加速信号。",
        ),
        short: ("Crit -12%", "暴击加速"),
        rarity: 3,
        price: [50, 74, 110, 158],
        scope: MiddlewareScope::BothNeighbors,
        tag: TransformTag::CrunchOverdrive,
    },
    MiddlewareDef {
        id: MiddlewareId::ShieldProxy,
        name: ("Zero-Trust Proxy", "零信任护盾代理"),
        desc: (
            "Adjacent weapons deal +15% dmg; crits and kills restore +2 blue shield.",
            "两邻武器伤害 +15%，暴击或击杀回复 +2 蓝盾并反弹近身敌弹。",
        ),
        short: ("Shield +15%", "护盾反制"),
        rarity: 3,
        price: [46, 68, 102, 148],
        scope: MiddlewareScope::BothNeighbors,
        tag: TransformTag::SlackHeal,
    },
    MiddlewareDef {
        id: MiddlewareId::MirrorProxy,
        name: ("Mirror Proxy", "镜面折跃代理"),
        desc: (
            "Next weapon bullets bounce off walls and split into twin prism bolts on first bounce.",
            "下游弹幕获得多次弹墙，首次折跃分裂为双联棱镜射线。",
        ),
        short: ("Mirror x2", "弹墙分裂"),
        rarity: 4,
        price: [62, 92, 134, 188],
        scope: MiddlewareScope::Downstream,
        tag: TransformTag::AiCode,
    },
    MiddlewareDef {
        id: MiddlewareId::KillPipeline,
        name: ("Kill Pipeline", "斩杀零冷回流"),
        desc: (
            "Adjacent kills immediately zero-reset the next clockwise weapon cooldown (+10% dmg).",
            "两邻武器伤害 +10%，击杀立即清零下游冷却并激活热缓存。",
        ),
        short: ("Kill 0CD", "斩杀零冷"),
        rarity: 4,
        price: [64, 94, 138, 192],
        scope: MiddlewareScope::BothNeighbors,
        tag: TransformTag::CrunchOverdrive,
    },
    MiddlewareDef {
        id: MiddlewareId::QuantumSync,
        name: ("Quantum Sync", "量子同步总线"),
        desc: (
            "Adjacent ranged weapons fire an extra synced flank shot (+15% dmg) and pulse Crit.",
            "两邻武器伤害 +15%，远程发射同步触发侧翼联射并沿环广播暴击信号。",
        ),
        short: ("Sync Twin", "量子联射"),
        rarity: 4,
        price: [66, 96, 140, 196],
        scope: MiddlewareScope::BothNeighbors,
        tag: TransformTag::ElementalAlch,
    },
];

/// Chargeable active artifacts (1 slot, triggered with Space / LB / satellite button).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum ActiveArtifactId {
    CtrlZDice = 0,
    GitRevertHourglass = 1,
    SudoRmRfTerminal = 2,
    DecoyDummy = 3,
    RollbackShield = 4,
    VoidProjector = 5,
}

impl ActiveArtifactId {
    pub const COUNT: usize = 6;
    pub const ALL: [Self; Self::COUNT] = [
        Self::CtrlZDice,
        Self::GitRevertHourglass,
        Self::SudoRmRfTerminal,
        Self::DecoyDummy,
        Self::RollbackShield,
        Self::VoidProjector,
    ];

    pub fn def(self) -> &'static ActiveArtifactDef {
        &ACTIVE_ARTIFACTS[self as usize]
    }
}

pub struct ActiveArtifactDef {
    pub id: ActiveArtifactId,
    pub name: Text,
    pub desc: Text,
    pub charge_cost: u8,
    pub price: i32,
    pub tag: TransformTag,
}

pub static ACTIVE_ARTIFACTS: [ActiveArtifactDef; ActiveArtifactId::COUNT] = [
    ActiveArtifactDef {
        id: ActiveArtifactId::CtrlZDice,
        name: ("Ctrl+Z Dice", "Ctrl+Z 重随骰"),
        desc: (
            "Reroll nearby pedestals, or grant a free shop reroll + lucky crate.",
            "原地重随当前底座；战斗中触发免费重随并空投幸运箱。",
        ),
        charge_cost: 6,
        price: 70,
        tag: TransformTag::MemeCat,
    },
    ActiveArtifactDef {
        id: ActiveArtifactId::GitRevertHourglass,
        name: ("git revert", "时光回滚沙漏"),
        desc: (
            "Rollback HP, shield, position and Tech Debt to 5s ago.",
            "将生命、蓝盾、位置与技术债瞬间回滚到 5 秒前状态。",
        ),
        charge_cost: 3,
        price: 65,
        tag: TransformTag::AiCode,
    },
    ActiveArtifactDef {
        id: ActiveArtifactId::SudoRmRfTerminal,
        name: ("sudo rm -rf", "核弹终端"),
        desc: (
            "Wipe non-boss foes and enemy bullets, breaching all walls nearby.",
            "清空非首领怪与全屏敌弹，并轰碎周围全部可破坏墙体。",
        ),
        charge_cost: 12,
        price: 110,
        tag: TransformTag::HardwareOps,
    },
    ActiveArtifactDef {
        id: ActiveArtifactId::DecoyDummy,
        name: ("Punch-In Decoy", "打卡替身假人"),
        desc: (
            "Drop a 5s taunt decoy; you gain stealth and +40% crit chance.",
            "放下 5 秒高嘲讽替身吸仇恨，本体隐身且暴击率 +40%。",
        ),
        charge_cost: 2,
        price: 55,
        tag: TransformTag::SlackHeal,
    },
    ActiveArtifactDef {
        id: ActiveArtifactId::RollbackShield,
        name: ("Rollback Ward", "紧急回滚护盾"),
        desc: (
            "3.5s omni-reflect field: enemy shots bounce back as 3x homing bolts.",
            "展开 3.5 秒全向反弹力场，敌弹变为 3 倍追踪反击弹。",
        ),
        charge_cost: 4,
        price: 75,
        tag: TransformTag::CrunchOverdrive,
    },
    ActiveArtifactDef {
        id: ActiveArtifactId::VoidProjector,
        name: ("Void Projector", "虚空会议投影"),
        desc: (
            "Absorb loose crates/lowest item into permanent Attack Speed, Crit & Shield.",
            "吞噬多余道具转化为永久攻速、暴击与蓝盾上限加成。",
        ),
        charge_cost: 6,
        price: 80,
        tag: TransformTag::VoidKernel,
    },
];

/// Single-use programmer Hotfix Macros (replaces medieval tarot cards & pills).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum HotfixMacroId {
    Kill9 = 0,
    GitCherryPick = 1,
    Chmod777 = 2,
    OomKiller = 3,
    HotfixShield = 4,
    RefactorClean = 5,
    SudoSu = 6,
    DockerComposeUp = 7,
}

impl HotfixMacroId {
    pub const COUNT: usize = 8;
    pub const ALL: [Self; Self::COUNT] = [
        Self::Kill9,
        Self::GitCherryPick,
        Self::Chmod777,
        Self::OomKiller,
        Self::HotfixShield,
        Self::RefactorClean,
        Self::SudoSu,
        Self::DockerComposeUp,
    ];

    pub fn def(self) -> &'static HotfixMacroDef {
        &HOTFIX_MACROS[self as usize]
    }
}

pub struct HotfixMacroDef {
    pub id: HotfixMacroId,
    pub name: Text,
    pub desc: Text,
}

pub static HOTFIX_MACROS: [HotfixMacroDef; HotfixMacroId::COUNT] = [
    HotfixMacroDef {
        id: HotfixMacroId::Kill9,
        name: ("kill -9", "kill -9"),
        desc: (
            "Execute highest-HP non-boss enemy, or hit boss for +12% stagger & stun.",
            "瞬间处决血量最高非首领怪，或对首领造成高额破防硬直。",
        ),
    },
    HotfixMacroDef {
        id: HotfixMacroId::GitCherryPick,
        name: ("git cherry-pick", "git cherry-pick"),
        desc: (
            "Clone your highest-tier weapon as a floating ghost firing for 15s.",
            "复制你最高阶武器为悬浮幽灵副本，协同开火 15 秒。",
        ),
    },
    HotfixMacroDef {
        id: HotfixMacroId::Chmod777,
        name: ("chmod 777", "chmod 777"),
        desc: (
            "Unlock all locked laser gates on this floor and reveal secret walls.",
            "免费解锁本层全部激光门禁并高亮隐藏暗墙（经典模式掉宝箱）。",
        ),
    },
    HotfixMacroDef {
        id: HotfixMacroId::OomKiller,
        name: ("oom-killer", "oom-killer"),
        desc: (
            "Clear all enemy bullets; each cleared bullet grants +2 materials & +1 shield.",
            "清空全屏敌弹，每清除 1 颗转化为 +2 材料与 +1 蓝盾。",
        ),
    },
    HotfixMacroDef {
        id: HotfixMacroId::HotfixShield,
        name: ("hotfix --shield", "hotfix --shield"),
        desc: (
            "Instantly refill blue Slack Shield to 100% and clear slow/stun.",
            "瞬间补满蓝色摸鱼护盾，并清除眩晕与减速状态。",
        ),
    },
    HotfixMacroDef {
        id: HotfixMacroId::RefactorClean,
        name: ("refactor --clean", "refactor --clean"),
        desc: (
            "Reduce Tech Debt by 35% for free without spending materials.",
            "零花费直接削减 35% 技术债，临近爆雷时的救命宏。",
        ),
    },
    HotfixMacroDef {
        id: HotfixMacroId::SudoSu,
        name: ("sudo su", "sudo su"),
        desc: (
            "For 8s: ring weapon cooldowns halved and all attacks breach walls.",
            "8 秒内全 6 环武器冷却减半，且所有攻击附带物理破墙。",
        ),
    },
    HotfixMacroDef {
        id: HotfixMacroId::DockerComposeUp,
        name: ("docker up", "docker up"),
        desc: (
            "Deploy 3 autonomous worker turrets around you for 20s.",
            "原地部署 3 台自动炮塔协同作战 20 秒。",
        ),
    },
];

/// Three loot pools shared by the shop, pedestals and crates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemPool {
    /// Hand-crafted rule-breakers and character exclusives.
    RuleBreaker,
    /// Original 28 core stat/utility items (36 minus 8 RETIRED_ITEMS).
    CoreUtility,
    /// 707 `Cat*` cultural / workplace / meme micro-mod catalog items.
    CatalogMicro,
}

/// Classify each item into its stratified loot pool.
pub fn item_pool(id: ItemId) -> ItemPool {
    let def = id.def();
    if def.owner.is_some() || matches!(id, ItemId::Disclaimer | ItemId::SkyCity) {
        return ItemPool::RuleBreaker;
    }
    let idx = id as usize;
    if idx < 36
        || matches!(
            id,
            ItemId::VaultScanner | ItemId::ThermalScope | ItemId::FloorPlan
        )
    {
        ItemPool::CoreUtility
    } else if idx < 73 {
        ItemPool::RuleBreaker
    } else {
        ItemPool::CatalogMicro
    }
}

/// Map curated signature / rule-breaker items onto one of the 8 transformation
/// sets. Generic stat stones and all 707 `Cat*` micro-mod items return `None`,
/// so three-piece transformations must be intentionally built rather than
/// stumbling into multiple sets by buying random stat filler.
pub const fn item_transform_tag(id: ItemId) -> Option<TransformTag> {
    match id {
        // 0. Cyber Cat God (赛博猫神)
        ItemId::Yolo
        | ItemId::AlreadyCrying
        | ItemId::Goods
        | ItemId::Graceful
        | ItemId::BuckPass
        | ItemId::TrackerMark
        | ItemId::BeastTrophy
        | ItemId::EagleEye
        | ItemId::QuiverOfPlenty => Some(TransformTag::MemeCat),

        // 1. AGI Singularity (AGI 奇点)
        ItemId::IfItRuns
        | ItemId::ShitMountain
        | ItemId::StackOverflow
        | ItemId::Breakpoint
        | ItemId::LegacyBug
        | ItemId::AcceptAll
        | ItemId::JackOfAll
        | ItemId::VersatileCharm => Some(TransformTag::AiCode),

        // 2. Zen Capybara (禅意水豚王)
        ItemId::Slacking
        | ItemId::LieFlat
        | ItemId::Leisurely
        | ItemId::MentalResign
        | ItemId::OldSelf
        | ItemId::UndoCtrlZ
        | ItemId::Revive
        | ItemId::HealingTouch
        | ItemId::MercyGrace
        | ItemId::GuardianOath
        | ItemId::SanctuaryWard => Some(TransformTag::SlackHeal),

        // 3. P0 Firefight Mech (P0 救火机甲)
        ItemId::P0Incident
        | ItemId::BlameShield
        | ItemId::Hotfix
        | ItemId::ExternalFriction
        | ItemId::Thorns
        | ItemId::ExtraShot
        | ItemId::IronSkin
        | ItemId::StoneHeart
        | ItemId::SpareParts => Some(TransformTag::HardwareOps),

        // 4. Capital Reaper (资本收割者)
        ItemId::PiePromise
        | ItemId::CyberRecon
        | ItemId::CardCheck
        | ItemId::Disclaimer
        | ItemId::Interest
        | ItemId::Magnet => Some(TransformTag::CapitalDebt),

        // 5. Tri-Phase Alchemist (三相炼金师)
        ItemId::WorkSmell
        | ItemId::WorksOnMyMachine
        | ItemId::Heretic
        | ItemId::FireSeed
        | ItemId::IceSeed
        | ItemId::BlastRing
        | ItemId::ManaFont
        | ItemId::SpellEcho
        | ItemId::DeadlyPoison => Some(TransformTag::ElementalAlch),

        // 6. Void Kernel (虚空内核)
        ItemId::NotFound404
        | ItemId::DropDb
        | ItemId::MemLeak
        | ItemId::Deadlock
        | ItemId::AltF4
        | ItemId::LoopHole
        | ItemId::SkyCity
        | ItemId::ShadowCloak => Some(TransformTag::VoidKernel),

        // 7. 996 Overdrive (996 狂暴引擎)
        ItemId::Overtime
        | ItemId::Involution
        | ItemId::Hurried
        | ItemId::HairLoss
        | ItemId::DodgeBlast
        | ItemId::SpeedRing
        | ItemId::WarPaint
        | ItemId::BerserkHeart
        | ItemId::Overclock => Some(TransformTag::CrunchOverdrive),

        _ => None,
    }
}

/// Map curated signature weapons onto one of the 8 transformation sets.
/// Basic starter clubs/arrows and `Cat*` catalog variants return `None`.
pub const fn weapon_transform_tag(id: WeaponId) -> Option<TransformTag> {
    match id {
        // 0. Cyber Cat God
        WeaponId::TuiTuiTui
        | WeaponId::PoDing
        | WeaponId::ButterflyHoming
        | WeaponId::StarOrbit
        | WeaponId::HawkEye
        | WeaponId::TwinFang
        | WeaponId::BeastSnare
        | WeaponId::TrophyRifle => Some(TransformTag::MemeCat),

        // 1. AGI Singularity
        WeaponId::KeyboardWarrior
        | WeaponId::CopyPaste
        | WeaponId::Regex
        | WeaponId::MergeConflict
        | WeaponId::CtrlF
        | WeaponId::BalanceBlade
        | WeaponId::AdaptableOrb
        | WeaponId::FrameSpike => Some(TransformTag::AiCode),

        // 2. Zen Capybara
        WeaponId::LightOrb
        | WeaponId::OfudaScatter
        | WeaponId::RiceBurst
        | WeaponId::PrayerBead
        | WeaponId::MercyCaduceus
        | WeaponId::LifeBloom
        | WeaponId::SanctuaryBell
        | WeaponId::SqueakBolt => Some(TransformTag::SlackHeal),

        // 3. P0 Firefight Mech
        WeaponId::Burst
        | WeaponId::BurstShell
        | WeaponId::Missile
        | WeaponId::HeavyClub
        | WeaponId::LaserBeam
        | WeaponId::BulwarkHammer
        | WeaponId::IronWall
        | WeaponId::AegisMace
        | WeaponId::GearLauncher => Some(TransformTag::HardwareOps),

        // 4. Capital Reaper
        WeaponId::MultiArrow
        | WeaponId::CrossDanmaku
        | WeaponId::StaplerShot
        | WeaponId::ScrapShot => Some(TransformTag::CapitalDebt),

        // 5. Tri-Phase Alchemist
        WeaponId::FireStrike
        | WeaponId::IceStrike
        | WeaponId::FireArrow
        | WeaponId::IceArrow
        | WeaponId::Fireball
        | WeaponId::IceShard
        | WeaponId::ArcaneBolt
        | WeaponId::ManaNova
        | WeaponId::EmberFlick => Some(TransformTag::ElementalAlch),

        // 6. Void Kernel
        WeaponId::Bsod
        | WeaponId::SpiralDanmaku
        | WeaponId::RingDanmaku
        | WeaponId::NullDart
        | WeaponId::LevitationStone
        | WeaponId::ShadowDagger
        | WeaponId::VenomKiss
        | WeaponId::NightArrow => Some(TransformTag::VoidKernel),

        // 7. 996 Overdrive
        WeaponId::Shock
        | WeaponId::ShockArrow
        | WeaponId::SparkOrb
        | WeaponId::FastClub
        | WeaponId::Combo
        | WeaponId::WarCleaver
        | WeaponId::BloodAxe
        | WeaponId::TeslaCoil => Some(TransformTag::CrunchOverdrive),

        _ => None,
    }
}
