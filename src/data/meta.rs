//! Meta-progression data: unlock rules and the achievement table. Pure static
//! data; the counters live in `sim::meta::MetaState` and persist via `save`.

use super::{CharacterId, ItemId, Text, WeaponId};

/// How a content entry becomes available in the pools.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnlockRule {
    Always,
    Runs(u32),
    Ach(u16),
    Boss(u32),
    Discover(u32),
}

/// Index in the saved high-score table. Append only, independent of achievement IDs.
/// A score of one represents success for yes/no challenges.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum RunStat {
    Revives,
    Untouched,
    OneHp,
    Healing,
    LastStand,
    Unarmored,
    Armor,
    Dodges,
    DodgeStreak,
    Distance,
    FullTen,
    QuickKill,
    WaveKills,
    Kills,
    Hit,
    CritStreak,
    Crits,
    CritRate,
    Explosions,
    Chain,
    Burning,
    Chilled,
    Venom,
    Overkill,
    Pacifist,
    Savings,
    Broke,
    Interest,
    Purchases,
    SoldOut,
    LuckyTen,
    Rerolls,
    Legendary,
    Merged,
    Waves,
    DangerFive,
    NoShop,
    NoUpgrades,
    Minutes,
    StillWin,
    AllBosses,
    Shortcut,
    Bosses,
    NoBoss,
    ShopStreak,
    NoLoot,
    Crowd,
    AllCrit,
    OneWeapon,
    CleanTower,
}

impl RunStat {
    pub const COUNT: usize = Self::CleanTower as usize + 1;
}

/// What an achievement measures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AchCond {
    Kills(u32),
    Wave(u32),
    Time(u32),
    Boss(u32),
    NoDmgWave(u32),
    Items(u32),
    ItemLevel(u8),
    Discover(u32),
    Runs(u32),
    Wins(u32),
    Damage(u32),
    Taken(u32),
    Graze(u32),
    Combo(ItemId, ItemId),
    WinWith(ItemId),
    Materials(u32),
    Run(RunStat, u32),
}

/// What achieving unlocks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AchReward {
    None,
    Item(ItemId),
    Weapon(WeaponId),
    Character(CharacterId),
}

pub struct AchievementDef {
    pub id: u16,
    pub name: Text,
    pub desc: Text,
    pub cond: AchCond,
    pub reward: AchReward,
}

pub const ACH_COUNT: usize = 121;

macro_rules! ach {
    ($id:expr, $en:expr, $zh:expr, $den:expr, $dzh:expr, $cond:expr, $reward:expr) => {
        AchievementDef {
            id: $id,
            name: ($en, $zh),
            desc: ($den, $dzh),
            cond: $cond,
            reward: $reward,
        }
    };
}

pub static ACHIEVEMENTS: [AchievementDef; ACH_COUNT] = [
    ach!(
        0,
        "First Blood",
        "第一滴血",
        "Kill 1 enemy.",
        "击杀 1 个敌人。",
        AchCond::Kills(1),
        AchReward::None
    ),
    ach!(
        1,
        "Warm Up",
        "热身",
        "Kill 50 enemies.",
        "击杀 50 个敌人。",
        AchCond::Kills(50),
        AchReward::None
    ),
    ach!(
        2,
        "Exterminator",
        "灭杀者",
        "Kill 500 enemies.",
        "击杀 500 个敌人。",
        AchCond::Kills(500),
        AchReward::Item(ItemId::WarPaint)
    ),
    ach!(
        3,
        "Clean Sweep",
        "清场局",
        "Kill 2000 enemies.",
        "击杀 2000 个敌人。",
        AchCond::Kills(2000),
        AchReward::None
    ),
    ach!(
        4,
        "Wave 5",
        "第五波",
        "Reach wave 5.",
        "到达第 5 波。",
        AchCond::Wave(5),
        AchReward::None
    ),
    ach!(
        5,
        "Wave 10",
        "第十波",
        "Reach wave 10.",
        "到达第 10 波。",
        AchCond::Wave(10),
        AchReward::Weapon(WeaponId::BalanceBlade)
    ),
    ach!(
        6,
        "Wave 15",
        "第十五波",
        "Reach wave 15.",
        "到达第 15 波。",
        AchCond::Wave(15),
        AchReward::None
    ),
    ach!(
        7,
        "Wave 20",
        "第二十波",
        "Reach wave 20.",
        "到达第 20 波。",
        AchCond::Wave(20),
        AchReward::Item(ItemId::JackOfAll)
    ),
    ach!(
        8,
        "Survivor",
        "幸存者",
        "Survive 10 minutes total.",
        "累计存活 10 分钟。",
        AchCond::Time(600),
        AchReward::None
    ),
    ach!(
        9,
        "Marathon",
        "马拉松",
        "Survive 60 minutes total.",
        "累计存活 60 分钟。",
        AchCond::Time(3600),
        AchReward::Item(ItemId::Overclock)
    ),
    ach!(
        10,
        "Boss Slayer",
        "屠 Boss 者",
        "Defeat 1 boss.",
        "击败 1 个 Boss。",
        AchCond::Boss(1),
        AchReward::None
    ),
    ach!(
        11,
        "Boss Hunter",
        "Boss 猎人",
        "Defeat 5 bosses.",
        "击败 5 个 Boss。",
        AchCond::Boss(5),
        AchReward::Weapon(WeaponId::TrophyRifle)
    ),
    ach!(
        12,
        "Boss Nemesis",
        "Boss 克星",
        "Defeat 15 bosses.",
        "击败 15 个 Boss。",
        AchCond::Boss(15),
        AchReward::None
    ),
    ach!(
        13,
        "Untouched",
        "无伤",
        "Clear a wave without damage.",
        "无伤过一波。",
        AchCond::NoDmgWave(1),
        AchReward::Item(ItemId::ShadowCloak)
    ),
    ach!(
        14,
        "Flawless",
        "完美",
        "Clear 5 waves without damage.",
        "无伤过 5 波。",
        AchCond::NoDmgWave(5),
        AchReward::None
    ),
    ach!(
        15,
        "Collector",
        "收集者",
        "Hold 10 items in one run.",
        "单局持有 10 个道具。",
        AchCond::Items(10),
        AchReward::None
    ),
    ach!(
        16,
        "Hoarder",
        "囤积者",
        "Hold 20 items in one run.",
        "单局持有 20 个道具。",
        AchCond::Items(20),
        AchReward::Item(ItemId::SpareParts)
    ),
    ach!(
        17,
        "Maxed",
        "满级",
        "Reach item level 4.",
        "道具达到 4 级。",
        AchCond::ItemLevel(4),
        AchReward::None
    ),
    ach!(
        18,
        "Curious",
        "好奇",
        "Discover 10 item types.",
        "发现 10 种道具。",
        AchCond::Discover(10),
        AchReward::None
    ),
    ach!(
        19,
        "Cataloguer",
        "编目者",
        "Discover 30 item types.",
        "发现 30 种道具。",
        AchCond::Discover(30),
        AchReward::Item(ItemId::EagleEye)
    ),
    ach!(
        20,
        "Completionist",
        "全收集",
        "Discover 60 item types.",
        "发现 60 种道具。",
        AchCond::Discover(60),
        AchReward::None
    ),
    ach!(
        21,
        "Regular",
        "常客",
        "Play 5 runs.",
        "游玩 5 局。",
        AchCond::Runs(5),
        AchReward::None
    ),
    ach!(
        22,
        "Veteran",
        "老兵",
        "Play 20 runs.",
        "游玩 20 局。",
        AchCond::Runs(20),
        AchReward::Weapon(WeaponId::AdaptableOrb)
    ),
    ach!(
        23,
        "Addict",
        "上瘾",
        "Play 50 runs.",
        "游玩 50 局。",
        AchCond::Runs(50),
        AchReward::None
    ),
    ach!(
        24,
        "First Win",
        "首胜",
        "Win 1 run.",
        "赢 1 局。",
        AchCond::Wins(1),
        AchReward::None
    ),
    ach!(
        25,
        "Champion",
        "冠军",
        "Win 5 runs.",
        "赢 5 局。",
        AchCond::Wins(5),
        AchReward::Item(ItemId::VersatileCharm)
    ),
    ach!(
        26,
        "Legend",
        "传奇",
        "Win 15 runs.",
        "赢 15 局。",
        AchCond::Wins(15),
        AchReward::None
    ),
    ach!(
        27,
        "Damage Dealer",
        "输出手",
        "Deal 10000 damage total.",
        "累计造成 10000 伤害。",
        AchCond::Damage(10000),
        AchReward::None
    ),
    ach!(
        28,
        "Overkill",
        "溢出",
        "Deal 100000 damage total.",
        "累计造成 100000 伤害。",
        AchCond::Damage(100000),
        AchReward::Weapon(WeaponId::WarCleaver)
    ),
    ach!(
        29,
        "Punching Bag",
        "沙包",
        "Take 5000 damage total.",
        "累计承受 5000 伤害。",
        AchCond::Taken(5000),
        AchReward::Item(ItemId::IronSkin)
    ),
    ach!(
        30,
        "Iron Will",
        "钢铁意志",
        "Take 20000 damage total.",
        "累计承受 20000 伤害。",
        AchCond::Taken(20000),
        AchReward::None
    ),
    ach!(
        31,
        "Graze Novice",
        "擦弹新手",
        "Graze 50 bullets.",
        "擦弹 50 次。",
        AchCond::Graze(50),
        AchReward::None
    ),
    ach!(
        32,
        "Graze Master",
        "擦弹大师",
        "Graze 500 bullets.",
        "擦弹 500 次。",
        AchCond::Graze(500),
        AchReward::Item(ItemId::ShadowCloak)
    ),
    ach!(
        33,
        "Fire And Ice",
        "冰与火",
        "Hold Burn and Chill items together.",
        "同时持有燃烧与冰冻道具。",
        AchCond::Combo(ItemId::FireSeed, ItemId::IceSeed),
        AchReward::None
    ),
    ach!(
        34,
        "Bug Hunter",
        "捉虫人",
        "Hold Legacy Bug and Hotfix.",
        "同时持有祖传Bug与热修复。",
        AchCond::Combo(ItemId::LegacyBug, ItemId::Hotfix),
        AchReward::Item(ItemId::SpellEcho)
    ),
    ach!(
        35,
        "Work Life",
        "打工人生",
        "Hold Overtime and Slacking.",
        "同时持有加班与摸鱼。",
        AchCond::Combo(ItemId::Overtime, ItemId::Slacking),
        AchReward::None
    ),
    ach!(
        36,
        "Yolo Survivor",
        "YOLO 幸存者",
        "Win a run holding YOLO.",
        "持有 YOLO 赢一局。",
        AchCond::WinWith(ItemId::Yolo),
        AchReward::None
    ),
    ach!(
        37,
        "Engineer",
        "工程师",
        "Hold Overclock and Spare Parts.",
        "同时持有超频与备件。",
        AchCond::Combo(ItemId::Overclock, ItemId::SpareParts),
        AchReward::Weapon(WeaponId::GearLauncher)
    ),
    ach!(
        38,
        "Healer",
        "治疗师",
        "Hold Healing Touch and Mercy Grace.",
        "同时持有治疗之触与仁慈恩。",
        AchCond::Combo(ItemId::HealingTouch, ItemId::MercyGrace),
        AchReward::Weapon(WeaponId::MercyCaduceus)
    ),
    ach!(
        39,
        "Guardian",
        "守护者",
        "Hold Guardian Oath and Sanctuary Ward.",
        "同时持有守护誓与圣域结。",
        AchCond::Combo(ItemId::GuardianOath, ItemId::SanctuaryWard),
        AchReward::Weapon(WeaponId::AegisMace)
    ),
    ach!(
        40,
        "Assassin",
        "刺客",
        "Hold Shadow Cloak and Deadly Poison.",
        "同时持有影披与剧毒。",
        AchCond::Combo(ItemId::ShadowCloak, ItemId::DeadlyPoison),
        AchReward::Weapon(WeaponId::ShadowDagger)
    ),
    ach!(
        41,
        "Ranger",
        "游侠",
        "Hold Eagle Eye and Quiver Of Plenty.",
        "同时持有鹰眼与丰饶箭袋。",
        AchCond::Combo(ItemId::EagleEye, ItemId::QuiverOfPlenty),
        AchReward::Weapon(WeaponId::HawkEye)
    ),
    ach!(
        42,
        "Mage",
        "法师",
        "Hold Mana Font and Spell Echo.",
        "同时持有法力泉与法术回响。",
        AchCond::Combo(ItemId::ManaFont, ItemId::SpellEcho),
        AchReward::Weapon(WeaponId::ArcaneBolt)
    ),
    ach!(
        43,
        "Warrior",
        "战士",
        "Hold War Paint and Berserk Heart.",
        "同时持有战纹与狂战之心。",
        AchCond::Combo(ItemId::WarPaint, ItemId::BerserkHeart),
        AchReward::Weapon(WeaponId::BloodAxe)
    ),
    ach!(
        44,
        "Tank",
        "坦克",
        "Hold Iron Skin and Stone Heart.",
        "同时持有铁皮与石心。",
        AchCond::Combo(ItemId::IronSkin, ItemId::StoneHeart),
        AchReward::Weapon(WeaponId::BulwarkHammer)
    ),
    ach!(
        45,
        "Hunter",
        "猎人",
        "Hold Tracker Mark and Beast Trophy.",
        "同时持有追踪标记与兽战利品。",
        AchCond::Combo(ItemId::TrackerMark, ItemId::BeastTrophy),
        AchReward::Weapon(WeaponId::BeastSnare)
    ),
    ach!(
        46,
        "Allrounder",
        "全能者",
        "Hold Jack Of All and Versatile Charm.",
        "同时持有万事通与应变符。",
        AchCond::Combo(ItemId::JackOfAll, ItemId::VersatileCharm),
        AchReward::None
    ),
    ach!(
        47,
        "Kill 100",
        "百杀",
        "Kill 100 enemies in one run.",
        "单局击杀 100。",
        AchCond::Run(RunStat::Kills, 100),
        AchReward::None
    ),
    ach!(
        48,
        "Wave 8",
        "第八波",
        "Reach wave 8.",
        "到达第 8 波。",
        AchCond::Wave(8),
        AchReward::None
    ),
    ach!(
        49,
        "Half Hour",
        "半小时",
        "Survive 30 minutes total.",
        "累计存活 30 分钟。",
        AchCond::Time(1800),
        AchReward::None
    ),
    ach!(
        50,
        "Boss 3",
        "三 Boss",
        "Defeat 3 bosses.",
        "击败 3 个 Boss。",
        AchCond::Boss(3),
        AchReward::None
    ),
    ach!(
        51,
        "Items 5",
        "五道具",
        "Hold 5 items in one run.",
        "单局持有 5 个道具。",
        AchCond::Items(5),
        AchReward::None
    ),
    ach!(
        52,
        "Discover 20",
        "发现 20",
        "Discover 20 item types.",
        "发现 20 种道具。",
        AchCond::Discover(20),
        AchReward::None
    ),
    ach!(
        53,
        "Runs 10",
        "十局",
        "Play 10 runs.",
        "游玩 10 局。",
        AchCond::Runs(10),
        AchReward::None
    ),
    ach!(
        54,
        "Wins 3",
        "三胜",
        "Win 3 runs.",
        "赢 3 局。",
        AchCond::Wins(3),
        AchReward::None
    ),
    ach!(
        55,
        "Damage 1000",
        "千伤",
        "Deal 1000 damage total.",
        "累计造成 1000 伤害。",
        AchCond::Damage(1000),
        AchReward::None
    ),
    ach!(
        56,
        "Taken 500",
        "承伤 500",
        "Take 500 damage total.",
        "累计承受 500 伤害。",
        AchCond::Taken(500),
        AchReward::None
    ),
    ach!(
        57,
        "Graze 10",
        "擦弹 10",
        "Graze 10 bullets.",
        "擦弹 10 次。",
        AchCond::Graze(10),
        AchReward::None
    ),
    ach!(
        58,
        "Level 3",
        "三级",
        "Reach item level 3.",
        "道具达到 3 级。",
        AchCond::ItemLevel(3),
        AchReward::None
    ),
    ach!(
        59,
        "No Dmg 3",
        "无伤 3",
        "Clear 3 waves without damage.",
        "无伤过 3 波。",
        AchCond::NoDmgWave(3),
        AchReward::None
    ),
    ach!(
        60,
        "Kill 1000",
        "千杀",
        "Kill 1000 enemies.",
        "击杀 1000 个敌人。",
        AchCond::Kills(1000),
        AchReward::None
    ),
    ach!(
        61,
        "Wave 12",
        "第十二波",
        "Reach wave 12.",
        "到达第 12 波。",
        AchCond::Wave(12),
        AchReward::None
    ),
    ach!(
        62,
        "Wins 10",
        "十胜",
        "Win 10 runs.",
        "赢 10 局。",
        AchCond::Wins(10),
        AchReward::None
    ),
    ach!(
        63,
        "Discover 40",
        "发现 40",
        "Discover 40 item types.",
        "发现 40 种道具。",
        AchCond::Discover(40),
        AchReward::None
    ),
    ach!(
        64,
        "Reborn",
        "浴火",
        "Revive three times in one run.",
        "单局内复活 3 次。",
        AchCond::Run(RunStat::Revives, 3),
        AchReward::None
    ),
    ach!(
        65,
        "Untouched Wave",
        "无伤波次",
        "Clear a wave without a single hit.",
        "整波未被击中，护盾也未受击。",
        AchCond::Run(RunStat::Untouched, 1),
        AchReward::None
    ),
    ach!(
        66,
        "Untouched Ten",
        "无伤十波",
        "Clear 10 waves in a row without a hit.",
        "连续 10 波未被击中。",
        AchCond::Run(RunStat::Untouched, 10),
        AchReward::None
    ),
    ach!(
        67,
        "One HP",
        "一血",
        "Clear a wave with exactly 1 HP.",
        "以 1 点生命过一波。",
        AchCond::Run(RunStat::OneHp, 1),
        AchReward::None
    ),
    ach!(
        68,
        "Master Healer",
        "回血大师",
        "Restore 200 HP in one wave.",
        "单波实际回复 200 生命。",
        AchCond::Run(RunStat::Healing, 200),
        AchReward::None
    ),
    ach!(
        69,
        "Comeback",
        "残血反杀",
        "Get 20 kills under 10% HP in a run.",
        "单局在不足 10% 生命时击杀 20 个敌人。",
        AchCond::Run(RunStat::LastStand, 20),
        AchReward::None
    ),
    ach!(
        70,
        "No Armor",
        "零护甲",
        "Clear a wave with zero armor.",
        "以 0 护甲过一波。",
        AchCond::Run(RunStat::Unarmored, 1),
        AchReward::None
    ),
    ach!(
        71,
        "Full Armor",
        "满护甲",
        "Reach the armor cap of 100.",
        "护甲达到上限 100。",
        AchCond::Run(RunStat::Armor, 100),
        AchReward::None
    ),
    ach!(
        72,
        "Dodger",
        "闪避大师",
        "Dodge 20 incoming hits in one wave.",
        "单波成功闪避 20 次攻击。",
        AchCond::Run(RunStat::Dodges, 20),
        AchReward::None
    ),
    ach!(
        73,
        "Perfect Dodge",
        "完美闪避",
        "Dodge 10 hits in a row.",
        "连续闪避 10 次攻击。",
        AchCond::Run(RunStat::DodgeStreak, 10),
        AchReward::None
    ),
    ach!(
        74,
        "Footwork God",
        "走位之神",
        "Travel 100000 units in one run.",
        "单局移动 100000 距离。",
        AchCond::Run(RunStat::Distance, 100000),
        AchReward::None
    ),
    ach!(
        75,
        "Full HP Clear",
        "满生命通关",
        "Clear wave 10 at full HP.",
        "满血通过第 10 波。",
        AchCond::Run(RunStat::FullTen, 1),
        AchReward::None
    ),
    ach!(
        76,
        "Quick Draw",
        "先发制人",
        "Get your first kill within 5 seconds.",
        "开局 5 秒内完成首杀。",
        AchCond::Run(RunStat::QuickKill, 1),
        AchReward::None
    ),
    ach!(
        77,
        "Wave Reaper",
        "百人斩",
        "Get 100 kills in one wave.",
        "单波击杀 100 个敌人。",
        AchCond::Run(RunStat::WaveKills, 100),
        AchReward::None
    ),
    ach!(
        78,
        "Thousand Kills",
        "千人斩",
        "Get 1000 kills in one run.",
        "单局击杀 1000 个敌人。",
        AchCond::Run(RunStat::Kills, 1000),
        AchReward::None
    ),
    ach!(
        79,
        "Ten Thousand Kills",
        "万人斩",
        "Defeat 10000 enemies in total.",
        "累计击杀 10000 个敌人。",
        AchCond::Kills(10000),
        AchReward::None
    ),
    ach!(
        80,
        "One Shot",
        "一击必杀",
        "Deal 9999 damage in a single hit.",
        "一次命中造成 9999 伤害。",
        AchCond::Run(RunStat::Hit, 9999),
        AchReward::None
    ),
    ach!(
        81,
        "Crit Streak",
        "暴击连击",
        "Land 10 critical hits in a row.",
        "连续 10 次命中暴击。",
        AchCond::Run(RunStat::CritStreak, 10),
        AchReward::None
    ),
    ach!(
        82,
        "Crit Machine",
        "暴击机器",
        "Land 50 critical hits in a wave.",
        "单波暴击 50 次。",
        AchCond::Run(RunStat::Crits, 50),
        AchReward::None
    ),
    ach!(
        83,
        "Max Crit",
        "满暴击",
        "Reach 100% critical chance.",
        "暴击率达到 100%。",
        AchCond::Run(RunStat::CritRate, 100),
        AchReward::None
    ),
    ach!(
        84,
        "Explosion Fanatic",
        "爆炸狂人",
        "Trigger 500 blasts in one run.",
        "单局引发 500 次爆炸。",
        AchCond::Run(RunStat::Explosions, 500),
        AchReward::None
    ),
    ach!(
        85,
        "Chain Master",
        "连锁大师",
        "Chain one shock through 10 enemies.",
        "单次电击连锁命中 10 个敌人。",
        AchCond::Run(RunStat::Chain, 10),
        AchReward::None
    ),
    ach!(
        86,
        "Burn Everything",
        "点燃全场",
        "Set 20 enemies ablaze at once.",
        "同时点燃 20 个敌人。",
        AchCond::Run(RunStat::Burning, 20),
        AchReward::None
    ),
    ach!(
        87,
        "Freeze All",
        "冰封全场",
        "Chill 15 enemies at once.",
        "同时冰冻 15 个敌人。",
        AchCond::Run(RunStat::Chilled, 15),
        AchReward::None
    ),
    ach!(
        88,
        "Poisoner",
        "毒师",
        "Deal 5000 venom damage in one run.",
        "单局以毒吻或剧毒累计造成 5000 毒伤。",
        AchCond::Run(RunStat::Venom, 5000),
        AchReward::None
    ),
    ach!(
        89,
        "Overkill",
        "伤害溢出",
        "Deal 1000 excess damage in one hit.",
        "单次命中溢出 1000 伤害。",
        AchCond::Run(RunStat::Overkill, 1000),
        AchReward::None
    ),
    ach!(
        90,
        "Zero Damage",
        "零伤害",
        "Clear a wave without dealing damage.",
        "整波未造成伤害并存活。",
        AchCond::Run(RunStat::Pacifist, 1),
        AchReward::None
    ),
    ach!(
        91,
        "First Pot of Gold",
        "第一桶金",
        "Earn 100 materials in total.",
        "累计获得 100 材料。",
        AchCond::Materials(100),
        AchReward::None
    ),
    ach!(
        92,
        "Savings",
        "小有积蓄",
        "End a run with 200 materials.",
        "单局结束时持有 200 材料。",
        AchCond::Run(RunStat::Savings, 200),
        AchReward::None
    ),
    ach!(
        93,
        "Bankrupt",
        "破产",
        "Spend your last material.",
        "花光手中的材料。",
        AchCond::Run(RunStat::Broke, 1),
        AchReward::None
    ),
    ach!(
        94,
        "Interest Life",
        "利息生活",
        "Earn 100 interest in a single run.",
        "单局通过利息获得 100 材料。",
        AchCond::Run(RunStat::Interest, 100),
        AchReward::None
    ),
    ach!(
        95,
        "Shopaholic",
        "购物狂",
        "Make 20 purchases in one run.",
        "单局购买 20 件商品。",
        AchCond::Run(RunStat::Purchases, 20),
        AchReward::None
    ),
    ach!(
        96,
        "Shop Cleared",
        "清空商店",
        "Buy all four offers in one stock.",
        "买光同一批的 4 件商品。",
        AchCond::Run(RunStat::SoldOut, 1),
        AchReward::None
    ),
    ach!(
        97,
        "Ten Pull Gold",
        "十连出金",
        "Roll 2 tier IV offers in 10 draws.",
        "连续 10 件新商品中出现 2 件四阶。",
        AchCond::Run(RunStat::LuckyTen, 2),
        AchReward::None
    ),
    ach!(
        98,
        "Reroll Broke",
        "刷到破产",
        "Reroll 20 times in one shop visit.",
        "同一次商店内刷新 20 次。",
        AchCond::Run(RunStat::Rerolls, 20),
        AchReward::None
    ),
    ach!(
        99,
        "Legend Collector",
        "传说收藏",
        "Get 3 tier IV items in one run.",
        "单局获得 3 件四阶道具。",
        AchCond::Run(RunStat::Legendary, 3),
        AchReward::None
    ),
    ach!(
        100,
        "Merge",
        "合成",
        "Merge gear to tier IV.",
        "合成一件四阶装备。",
        AchCond::Run(RunStat::Merged, 1),
        AchReward::None
    ),
    ach!(
        101,
        "Wave One",
        "第一波",
        "Clear wave 1 in Classic.",
        "经典模式通过第 1 波。",
        AchCond::Run(RunStat::Waves, 1),
        AchReward::None
    ),
    ach!(
        102,
        "Wave Five",
        "第五波",
        "Clear wave 5 in Classic.",
        "经典模式通过第 5 波。",
        AchCond::Run(RunStat::Waves, 5),
        AchReward::None
    ),
    ach!(
        103,
        "Wave Ten",
        "第十波",
        "Clear wave 10 in Classic.",
        "经典模式通过第 10 波。",
        AchCond::Run(RunStat::Waves, 10),
        AchReward::None
    ),
    ach!(
        104,
        "Wave Fifteen",
        "第十五波",
        "Clear wave 15 in Classic.",
        "经典模式通过第 15 波。",
        AchCond::Run(RunStat::Waves, 15),
        AchReward::None
    ),
    ach!(
        105,
        "Wave Twenty",
        "第二十波",
        "Clear wave 20 in Classic.",
        "经典模式通过第 20 波。",
        AchCond::Run(RunStat::Waves, 20),
        AchReward::None
    ),
    ach!(
        106,
        "Danger Five",
        "难度五",
        "Win on danger 5.",
        "在危险度 5 通关。",
        AchCond::Run(RunStat::DangerFive, 1),
        AchReward::None
    ),
    ach!(
        107,
        "No Shop Clear",
        "无商店通关",
        "Win without visiting the shop.",
        "全程不进商店通关。",
        AchCond::Run(RunStat::NoShop, 1),
        AchReward::None
    ),
    ach!(
        108,
        "No Upgrade Clear",
        "不升级通关",
        "Win without taking an upgrade.",
        "全程不选升级通关。",
        AchCond::Run(RunStat::NoUpgrades, 1),
        AchReward::None
    ),
    ach!(
        109,
        "Hour Shift",
        "超长加班",
        "Survive 60 minutes in one run.",
        "单局生存 60 分钟。",
        AchCond::Run(RunStat::Minutes, 60),
        AchReward::None
    ),
    ach!(
        110,
        "AFK Clear",
        "挂机通关",
        "Win with 5 minutes spent still.",
        "累计静止 5 分钟后通关。",
        AchCond::Run(RunStat::StillWin, 300),
        AchReward::None
    ),
    ach!(
        111,
        "Danger Zero",
        "危险度零",
        "Defeat every Classic boss on danger 0.",
        "危险度 0 击败经典模式所有波次首领。",
        AchCond::Run(RunStat::AllBosses, 1),
        AchReward::None
    ),
    ach!(
        112,
        "Skip Ahead",
        "越级",
        "Jump from 4F directly to B2.",
        "从 4F 裂隙直达 B2。",
        AchCond::Run(RunStat::Shortcut, 1),
        AchReward::None
    ),
    ach!(
        113,
        "Boss Hunter",
        "首领猎手",
        "Beat 4 bosses in one run.",
        "单局击败 4 个首领。",
        AchCond::Run(RunStat::Bosses, 4),
        AchReward::None
    ),
    ach!(
        114,
        "No Boss",
        "无 Boss",
        "Finish before a boss after one clear.",
        "至少过一波，结算前未遇首领。",
        AchCond::Run(RunStat::NoBoss, 1),
        AchReward::None
    ),
    ach!(
        115,
        "Room Streak",
        "闭店连胜",
        "Clear 10 rooms without shopping.",
        "连续通过 10 个战斗房且不进商店。",
        AchCond::Run(RunStat::ShopStreak, 10),
        AchReward::None
    ),
    ach!(
        116,
        "No Pickup",
        "零拾取",
        "Clear a wave without picking up scrap.",
        "一整波不主动拾取材料。",
        AchCond::Run(RunStat::NoLoot, 1),
        AchReward::None
    ),
    ach!(
        117,
        "Full Screen",
        "满屏",
        "Face 190 living enemies at once.",
        "场上同时存活 190 个敌人。",
        AchCond::Run(RunStat::Crowd, 190),
        AchReward::None
    ),
    ach!(
        118,
        "All Crit Wave",
        "全暴击波",
        "Crit on every weapon hit for a wave.",
        "单波武器命中全部暴击。",
        AchCond::Run(RunStat::AllCrit, 1),
        AchReward::None
    ),
    ach!(
        119,
        "One Blade",
        "一刀流",
        "Win with only your starting weapon.",
        "全程只装备初始武器通关。",
        AchCond::Run(RunStat::OneWeapon, 1),
        AchReward::None
    ),
    ach!(
        120,
        "Zen Slacker",
        "禅系摆烂王",
        "Clear 4F with debt always below 30%.",
        "全程技术债低于 30% 打通 4F。",
        AchCond::Run(RunStat::CleanTower, 1),
        AchReward::None
    ),
];

/// Unlock rule for an item (most are always available once in the pool).
pub const fn item_unlock(i: ItemId) -> UnlockRule {
    match i {
        ItemId::JackOfAll | ItemId::VersatileCharm => UnlockRule::Runs(3),
        ItemId::WarPaint | ItemId::BerserkHeart => UnlockRule::Runs(3),
        ItemId::ManaFont | ItemId::SpellEcho => UnlockRule::Runs(3),
        ItemId::EagleEye | ItemId::QuiverOfPlenty => UnlockRule::Runs(3),
        ItemId::IronSkin | ItemId::StoneHeart => UnlockRule::Runs(3),
        ItemId::ShadowCloak | ItemId::DeadlyPoison => UnlockRule::Runs(3),
        ItemId::GuardianOath | ItemId::SanctuaryWard => UnlockRule::Runs(3),
        ItemId::HealingTouch | ItemId::MercyGrace => UnlockRule::Runs(3),
        ItemId::Overclock | ItemId::SpareParts => UnlockRule::Runs(3),
        ItemId::TrackerMark | ItemId::BeastTrophy => UnlockRule::Runs(3),
        _ => UnlockRule::Always,
    }
}

pub const fn weapon_unlock(w: WeaponId) -> UnlockRule {
    match w {
        WeaponId::BalanceBlade | WeaponId::AdaptableOrb => UnlockRule::Runs(2),
        WeaponId::WarCleaver | WeaponId::BloodAxe => UnlockRule::Runs(2),
        WeaponId::ArcaneBolt | WeaponId::ManaNova => UnlockRule::Runs(2),
        WeaponId::HawkEye | WeaponId::TwinFang => UnlockRule::Runs(2),
        WeaponId::BulwarkHammer | WeaponId::IronWall => UnlockRule::Runs(2),
        WeaponId::ShadowDagger | WeaponId::VenomKiss => UnlockRule::Runs(2),
        WeaponId::AegisMace | WeaponId::SanctuaryBell => UnlockRule::Runs(2),
        WeaponId::MercyCaduceus | WeaponId::LifeBloom => UnlockRule::Runs(2),
        WeaponId::GearLauncher | WeaponId::TeslaCoil => UnlockRule::Runs(2),
        WeaponId::BeastSnare | WeaponId::TrophyRifle => UnlockRule::Runs(2),
        _ => UnlockRule::Always,
    }
}

pub const fn char_unlock(c: CharacterId) -> UnlockRule {
    match c {
        CharacterId::Guardian => UnlockRule::Runs(5),
        CharacterId::Healer => UnlockRule::Runs(5),
        CharacterId::Engineer => UnlockRule::Runs(8),
        CharacterId::Hunter => UnlockRule::Runs(8),
        CharacterId::Intern => UnlockRule::Runs(1),
        CharacterId::OvertimeMonk => UnlockRule::Runs(3),
        CharacterId::Burnout => UnlockRule::Boss(1),
        CharacterId::NightOwl => UnlockRule::Runs(5),
        CharacterId::RubberDuck => UnlockRule::Discover(20),
        CharacterId::StackFrame => UnlockRule::Runs(8),
        CharacterId::NullPointer => UnlockRule::Boss(3),
        CharacterId::GarbageCollector => UnlockRule::Runs(12),
        _ => UnlockRule::Always,
    }
}
