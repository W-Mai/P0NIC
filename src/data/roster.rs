//! Roster definitions for the NEXT content pass: 8 new protagonists, 24 new
//! mobs and 5 new bosses. Pure data (IDs, bilingual names, one-line voxel
//! appearance briefs, base stats) so the model agent can build voxels now.
//! These are deliberately NOT yet wired into `CharacterId`/`EnemyId` (the view
//! model match is exhaustive); integration lands with the content fill.

use super::Text;

pub struct RosterCharDef {
    pub id: u16,
    pub name: Text,
    /// One-line appearance brief for the voxel model agent.
    pub look: Text,
    pub passive: Text,
    pub base_hp: i32,
    pub base_speed: i32,
}

pub struct RosterEnemyDef {
    pub id: u16,
    pub name: Text,
    pub look: Text,
    pub hp: i32,
    pub speed: i32,
    pub damage: i32,
    pub radius: i32,
    pub boss: bool,
}

macro_rules! rchar {
    ($id:expr, $en:expr, $zh:expr, $len:expr, $lzh:expr, $pen:expr, $pzh:expr, $hp:expr, $spd:expr) => {
        RosterCharDef {
            id: $id,
            name: ($en, $zh),
            look: ($len, $lzh),
            passive: ($pen, $pzh),
            base_hp: $hp,
            base_speed: $spd,
        }
    };
}

macro_rules! rfoe {
    ($id:expr, $en:expr, $zh:expr, $len:expr, $lzh:expr, $hp:expr, $spd:expr, $dmg:expr, $r:expr, $boss:expr) => {
        RosterEnemyDef {
            id: $id,
            name: ($en, $zh),
            look: ($len, $lzh),
            hp: $hp,
            speed: $spd,
            damage: $dmg,
            radius: $r,
            boss: $boss,
        }
    };
}

pub const ROSTER_CHAR_COUNT: usize = 8;
pub static ROSTER_CHARS: [RosterCharDef; ROSTER_CHAR_COUNT] = [
    rchar!(
        100,
        "Intern",
        "实习生",
        "Oversized hoodie, lanyard badge, dark eye-rings; laptop held like a shield.",
        "宽大卫衣、挂绳工牌、黑眼圈；把笔记本当盾牌抱。",
        "Learns fast: +XP gain.",
        "学得快：经验加成。",
        18,
        240
    ),
    rchar!(
        101,
        "Overtime Monk",
        "加班僧",
        "Bald, coffee-bean prayer beads, grey robe; a glowing keyboard halo.",
        "光头、咖啡豆佛珠、灰袍；头顶发光键盘光环。",
        "Meditates: regen while still.",
        "打坐：静止回血。",
        24,
        210
    ),
    rchar!(
        102,
        "Burnout",
        "燃尽",
        "Ash-grey skin with ember cracks, slumped posture, trailing smoke.",
        "灰白皮肤带余烬裂纹、佝偻、拖烟。",
        "Smoulders: burn aura, low max HP.",
        "余烬：灼烧光环，血上限低。",
        14,
        230
    ),
    rchar!(
        103,
        "Night Owl",
        "夜枭",
        "Feathered hood, huge round glasses, moon-pale cape; perched stance.",
        "羽毛兜帽、大圆眼镜、月白披风；栖姿。",
        "Nocturnal: crit up at low HP.",
        "夜行：低血暴击提升。",
        20,
        250
    ),
    rchar!(
        104,
        "Rubber Duck",
        "橡皮鸭",
        "Yellow duck-head helm, orange beak visor, bath-robe body.",
        "黄鸭头头盔、橙喙面罩、浴袍身。",
        "Debugs: reveals enemy weak points.",
        "调试：显示敌人弱点。",
        22,
        220
    ),
    rchar!(
        105,
        "Stack Frame",
        "栈帧",
        "Boxy segmented torso like stacked frames, pointer-arrow arms, mono-eye.",
        "分段方形躯干如堆栈帧、指针箭头臂、单眼。",
        "Unwinds: extra pierce.",
        "展开：额外穿透。",
        26,
        200
    ),
    rchar!(
        106,
        "Null Pointer",
        "空指针",
        "Translucent hollow body, dangling arrow tail, void-black core.",
        "半透明空心身体、垂坠箭头尾、虚空黑核。",
        "Dereferences: chance to nullify a hit.",
        "解引用：几率无效化一次攻击。",
        16,
        260
    ),
    rchar!(
        107,
        "Garbage Collector",
        "回收者",
        "Green hazmat suit, broom-like sweeper arm, bin backpack.",
        "绿色防护服、扫帚臂、垃圾桶背包。",
        "Reclaims: materials from kills.",
        "回收：击杀回材料。",
        28,
        190
    ),
];

pub const ROSTER_MOB_COUNT: usize = 24;
pub static ROSTER_MOBS: [RosterEnemyDef; ROSTER_MOB_COUNT] = [
    rfoe!(
        200,
        "Deadline",
        "死线",
        "A running clock-face with scythe hands.",
        "奔跑的钟面，镰刀指针。",
        16,
        120,
        8,
        10,
        false
    ),
    rfoe!(
        201,
        "Meeting",
        "会议",
        "A blob of stacked chairs with one talking mouth.",
        "堆叠椅子组成的团块，一张说话的嘴。",
        30,
        60,
        10,
        14,
        false
    ),
    rfoe!(
        202,
        "Inbox",
        "收件箱",
        "Envelope-bodied, overflowing paper hair.",
        "信封身体，溢出的纸张头发。",
        20,
        80,
        8,
        12,
        false
    ),
    rfoe!(
        203,
        "Ticket",
        "工单",
        "Paper-slip ghost with a barcode face.",
        "纸条幽灵，条码脸。",
        12,
        110,
        6,
        9,
        false
    ),
    rfoe!(
        204,
        "Ping",
        ".ping",
        "Small sonar disc emitting rings.",
        "小声呐盘，发出圆环。",
        10,
        90,
        6,
        8,
        false
    ),
    rfoe!(
        205,
        "Lag",
        "延迟",
        "Stuttering translucent cube, motion-blur trails.",
        "卡顿半透明立方体，拖影。",
        18,
        70,
        8,
        11,
        false
    ),
    rfoe!(
        206,
        "Cache",
        "缓存",
        "Boxy hoarder carrying stale crates.",
        "方盒囤积者，搬旧箱子。",
        34,
        55,
        10,
        14,
        false
    ),
    rfoe!(
        207,
        "Leak",
        "泄漏",
        "Dripping pipe creature, puddle feet.",
        "滴水管生物，水洼脚。",
        22,
        75,
        8,
        12,
        false
    ),
    rfoe!(
        208,
        "Fragment",
        "碎片",
        "Shattered polygon shard cluster.",
        "破碎多边形碎片簇。",
        14,
        130,
        7,
        9,
        false
    ),
    rfoe!(
        209,
        "Daemon",
        "守护进程",
        "Horned background imp with a lantern.",
        "长角后台小恶魔，提灯笼。",
        24,
        95,
        9,
        11,
        false
    ),
    rfoe!(
        210,
        "Zombie Proc",
        "僵尸进程",
        "Grey process husk, X eyes, parent leash.",
        "灰色进程空壳，X 眼，父进程牵绳。",
        26,
        65,
        9,
        12,
        false
    ),
    rfoe!(
        211,
        "Orphan Proc",
        "孤儿进程",
        "Small lost process, no parent, wandering.",
        "迷失的小进程，无父，游荡。",
        12,
        100,
        6,
        9,
        false
    ),
    rfoe!(
        212,
        "Semaphore",
        "信号量",
        "Two-armed gatekeeper with counter flags.",
        "双臂守门人，计数旗。",
        32,
        60,
        10,
        13,
        false
    ),
    rfoe!(
        213,
        "Mutex",
        "互斥锁",
        "Padlock-bodied, single key eye.",
        "挂锁身体，单钥匙眼。",
        36,
        50,
        11,
        14,
        false
    ),
    rfoe!(
        214,
        "Race Condition",
        "竞态",
        "Twin-headed sprinter, split body.",
        "双头短跑者，分裂身体。",
        18,
        150,
        8,
        10,
        false
    ),
    rfoe!(
        215,
        "Overflow",
        "溢出",
        "Bucket-headed, spilling stack blocks.",
        "桶头，洒出堆栈块。",
        28,
        70,
        10,
        13,
        false
    ),
    rfoe!(
        216,
        "Underflow",
        "下溢",
        "Hollow bucket, sucking void.",
        "空桶，吸入虚空。",
        24,
        80,
        9,
        12,
        false
    ),
    rfoe!(
        217,
        "Segfault",
        "段错误",
        "Cracked core-dump ghost, SIGSEGV tag.",
        "开裂 core dump 幽灵，SIGSEGV 标签。",
        20,
        105,
        9,
        11,
        false
    ),
    rfoe!(
        218,
        "Panic",
        "恐慌",
        "Red exclamation imp, unwinding trail.",
        "红色感叹号小恶魔，展开拖尾。",
        16,
        125,
        8,
        10,
        false
    ),
    rfoe!(
        219,
        "Assert",
        "断言",
        "Stern judge with gavel and true/false scales.",
        "严肃法官，法槌与真假天平。",
        30,
        65,
        10,
        13,
        false
    ),
    rfoe!(
        220,
        "Todo",
        "待办",
        "Sticky-note swarm, never-done face.",
        "便利贴群，永远做不完的脸。",
        14,
        115,
        7,
        9,
        false
    ),
    rfoe!(
        221,
        "Fixme",
        "待修",
        "Bandaged note creature, wrench limb.",
        "绷带纸条生物，扳手肢。",
        22,
        85,
        8,
        11,
        false
    ),
    rfoe!(
        222,
        "Deprecated",
        "弃用",
        "Strikethrough ghost, fading opacity.",
        "删除线幽灵，透明度渐隐。",
        18,
        90,
        8,
        10,
        false
    ),
    rfoe!(
        223,
        "Legacy",
        "遗留",
        "Cobwebbed monolith, COBOL runes.",
        "结网独石，COBOL 符文。",
        40,
        45,
        12,
        15,
        false
    ),
];

pub const ROSTER_BOSS_COUNT: usize = 8;
pub static ROSTER_BOSSES: [RosterEnemyDef; ROSTER_BOSS_COUNT] = [
    rfoe!(
        300,
        "The Deadline",
        "最终死线",
        "Giant clock titan, calendar-page wings, scythe hands.",
        "巨型时钟泰坦，日历页翅膀，镰刀手。",
        500,
        55,
        24,
        34,
        true
    ),
    rfoe!(
        301,
        "Scope Creep",
        "需求蔓延",
        "Hydra of growing requirement heads, each a sticky note.",
        "不断长出的需求头九头蛇，每个是便利贴。",
        620,
        45,
        26,
        36,
        true
    ),
    rfoe!(
        302,
        "The Burnout",
        "燃尽之主",
        "Colossal ash golem, ember core, smoke crown.",
        "巨大灰烬魔像，余烬核心，烟冠。",
        700,
        40,
        28,
        38,
        true
    ),
    rfoe!(
        303,
        "Merge Hell",
        "合并地狱",
        "Tangled branch serpent, conflict markers as scales.",
        "纠缠分支蛇，冲突标记作鳞。",
        660,
        60,
        26,
        35,
        true
    ),
    rfoe!(
        304,
        "Prod Outage",
        "生产事故",
        "Siren-headed giant, red status-light body, pager swarm.",
        "警报头巨人，红色状态灯身体，呼机群。",
        800,
        50,
        30,
        40,
        true
    ),
    rfoe!(
        305,
        "Trainee 2.5",
        "两年半练习生",
        "Silver-parted stage idol in white suspenders spinning a glowing basketball.",
        "银发中分、白背带裤，手转炽热篮球的铁山靠宗师。",
        600,
        62,
        24,
        34,
        true
    ),
    rfoe!(
        306,
        "Grand MilkFrog",
        "终极奶蛙王",
        "Colossal crowned butter-yellow MilkFrog clutching its round belly mid-laugh.",
        "头戴金冠、捧腹狂笑的巨型圆滚滚奶蛙尊者。",
        760,
        52,
        26,
        38,
        true
    ),
    rfoe!(
        307,
        "PPT Overlord",
        "画饼总监",
        "Holographic executive mech built of a spinning 3-color pie chart and laser pointer.",
        "三色大饼图机身、悬浮甘特图双翼的 PPT 架构魔尊。",
        840,
        54,
        28,
        38,
        true
    ),
];
