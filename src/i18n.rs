//! Language selection and bilingual UI copy.
//!
//! App-level strings use mirui's reactive `Phrase` (`tr!`), which follows the
//! installed `I18n` locale. `Lang` is the observed model-side selection; it maps
//! onto `mirui::core::i18n::Locale`. Data-layer bilingual `Text` tuples convert
//! to a `Phrase` with [`phrase`].

use mirui::core::i18n::{Locale, Phrase};

use crate::data::Text;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Lang {
    #[default]
    Zh,
    En,
}

impl Lang {
    pub const ALL: [Self; 2] = [Self::Zh, Self::En];

    pub fn locale(self) -> Locale {
        match self {
            Self::Zh => Locale::ZhCn,
            Self::En => Locale::EnUs,
        }
    }

    pub fn from_locale(locale: Locale) -> Self {
        match locale {
            Locale::ZhCn => Self::Zh,
            _ => Self::En,
        }
    }

    pub fn toggle(self) -> Self {
        match self {
            Self::Zh => Self::En,
            Self::En => Self::Zh,
        }
    }
}

/// Convert a data-layer bilingual tuple into a reactive UI phrase.
pub fn phrase(text: Text) -> Phrase {
    Phrase::new(text.0, text.1)
}

// Shared navigation copy. Screen-specific strings use `mirui::tr!` inline.
pub const APP_TITLE: Phrase = Phrase::new("P0NIC", "P0NIC");
pub const TAGLINE: Phrase = Phrase::new("Office Crucible Survivor", "公司修罗场生存");
pub const START: Phrase = Phrase::new("Start", "开始");
pub const CONFIRM: Phrase = Phrase::new("Confirm", "确认");
pub const BACK: Phrase = Phrase::new("Back", "返回");
pub const RESUME: Phrase = Phrase::new("Resume", "继续");
pub const PAUSE: Phrase = Phrase::new("Pause", "暂停");
pub const ABANDON: Phrase = Phrase::new("Abandon", "放弃本局");
pub const SAVE_RETURN: Phrase = Phrase::new("Save & Exit", "保存返回");
pub const CONTINUE_RUN: Phrase = Phrase::new("Continue", "继续上局");
pub const RETRY_SAVE: Phrase = Phrase::new("Retry save", "重试保存");
pub const SAVE_FAILED: Phrase = Phrase::new("Save failed", "保存失败");
pub const RESTART: Phrase = Phrase::new("Restart", "重新开始");
pub const UNLOCKED: Phrase = Phrase::new("Unlocked", "解锁");
pub const LIST_SEP: Phrase = Phrase::new(", ", "、");
pub const TO_TITLE: Phrase = Phrase::new("Back to Title", "返回标题");
pub const PICK_ROUTE: Phrase = Phrase::new("Pick route", "选择路线");
pub const NEXT_WAVE: Phrase = Phrase::new("Next Wave", "下一波");
pub const LEVEL_UP: Phrase = Phrase::new("Level Up", "升级");
pub const SHOP: Phrase = Phrase::new("Shop", "商店");
pub const BUY: Phrase = Phrase::new("Buy", "购买");
pub const SELL: Phrase = Phrase::new("Sell", "出售");
pub const REROLL: Phrase = Phrase::new("Reroll", "刷新");
pub const LOCK: Phrase = Phrase::new("Lock", "锁定");
pub const LOCKED: Phrase = Phrase::new("Locked", "已锁定");
pub const SOLD: Phrase = Phrase::new("Sold", "已售出");
pub const RESULTS: Phrase = Phrase::new("Results", "结算");
pub const VICTORY: Phrase = Phrase::new("Victory", "胜利");
pub const DEFEAT: Phrase = Phrase::new("Defeat", "失败");
pub const CHARACTER: Phrase = Phrase::new("Character", "角色");
pub const WEAPON: Phrase = Phrase::new("Weapon", "武器");
pub const ITEM: Phrase = Phrase::new("Item", "道具");
pub const DANGER: Phrase = Phrase::new("Danger", "危险");
pub const STATS: Phrase = Phrase::new("Stats", "属性");
pub const HP: Phrase = Phrase::new("HP", "生命");
pub const LEVEL: Phrase = Phrase::new("Level", "等级");
pub const XP: Phrase = Phrase::new("XP", "经验");
pub const RECYCLED: Phrase = Phrase::new("Salvage", "拆解");
pub const MATERIALS: Phrase = Phrase::new("Materials", "材料");
pub const WAVE: Phrase = Phrase::new("Wave", "波次");
pub const TIME: Phrase = Phrase::new("Time", "时间");
pub const KILLS: Phrase = Phrase::new("Kills", "击杀");
/// Lifetime tally, told apart from a single run's kills on the results panel.
pub const TOTAL_KILLS: Phrase = Phrase::new("Total kills", "累计击杀");
/// Heading of the saved-records panel on the title screen.
pub const RECORDS: Phrase = Phrase::new("Records", "战绩");
/// Camera toggle on the arena HUD, and the two views it switches between.
pub const TOP_DOWN: Phrase = Phrase::new("Top-down", "俯视");
pub const THIRD_PERSON: Phrase = Phrase::new("3D View", "第三人称");
pub const SPEED_1X: Phrase = Phrase::new("1x", "1x");
pub const SPEED_2X: Phrase = Phrase::new("2x", "2x");
pub const COMBAT_SPEED_1X: Phrase = Phrase::new("Speed: 1x", "速度: 1x");
pub const COMBAT_SPEED_2X: Phrase = Phrase::new("Speed: 2x", "速度: 2x");
pub const BOSS: Phrase = Phrase::new("Boss", "首领");
pub const ENEMIES: Phrase = Phrase::new("Enemies", "敌人");
pub const CHOOSE_CHARACTER: Phrase = Phrase::new("Choose Character", "选择角色");
/// Hint under the character-select title.
pub const PICK_HERO: Phrase = Phrase::new("Pick a hero", "选择一位角色");
pub const CHOOSE_WEAPON: Phrase = Phrase::new("Choose Weapon", "选择武器");
pub const CHOOSE_UPGRADE: Phrase = Phrase::new("Choose Upgrade", "选择升级");
pub const RUNS: Phrase = Phrase::new("Runs", "局数");
pub const LANG_ZH: Phrase = Phrase::new("Chinese", "中文");
pub const LANG_EN: Phrase = Phrase::new("English", "EN");

// Meme cast copy. The names themselves live in the enemy table; these are the
// one-liners a bestiary or a wave banner can show next to them.
pub const MEME_HAKIMI: Phrase = Phrase::new(
    "Hakimi: honey in Japanese, a cat on the Chinese internet. It hops.",
    "哈基米：日语蜂蜜的空耳，网上是猫。蹦着过来。",
);
pub const MEME_MAO_DIE: Phrase = Phrase::new(
    "Round-head Cat Dad: an orange stray that never opens its eyes. It hisses.",
    "圆头耄耋：从不睁眼的橘猫，哈气是它的问候。",
);
pub const MEME_MILK_FROG: Phrase = Phrase::new(
    "Milk Frog: yellow, round-eyed, green in the whites. It cackles.",
    "奶蛙：黄皮圆眼，眼白发绿，笑声很魔性。",
);
pub const MEME_CAPYBARA: Phrase = Phrase::new(
    "Capybara: nothing bothers it. It heals while it walks.",
    "卡皮巴拉：情绪稳定，边走边回血。",
);
pub const MEME_MALOU: Phrase = Phrase::new(
    "Malou: a monkey with a job. It comes in numbers.",
    "吗喽：打工的猴子，成群结队。",
);
pub const MEME_MAMBO: Phrase = Phrase::new(
    "Mambo: the sunfish. It drifts, then flops.",
    "曼波：翻车鱼，漂着漂着就拍下来。",
);

// Meme gear copy: one-liners for the programmer-meme items and attack styles.
pub const GEAR_SLACKING: Phrase = Phrase::new(
    "Slacking: stand still, sip tea, heal. Master the art of doing nothing.",
    "摸鱼：站着不动喝茶回血，鱼就是这么摸的。",
);
pub const GEAR_404: Phrase = Phrase::new(
    "404: the enemy looked for you and got Not Found.",
    "404：敌人找你，返回 Not Found。",
);
pub const GEAR_CTRLZ: Phrase = Phrase::new(
    "Ctrl+Z: undo the last mistake, once per wave.",
    "Ctrl+Z：撤销上一次的失误，每波一次。",
);
pub const GEAR_PIE: Phrase = Phrase::new(
    "Pie Promise: the boss paints a pie; one free reroll.",
    "画饼：老板画的饼，兑现一次免费刷新。",
);
pub const GEAR_INVOLUTION: Phrase = Phrase::new(
    "Involution: everyone else grinds, so you grind faster.",
    "内卷：别人都在卷，你只能卷得更快。",
);
pub const GEAR_BLAME: Phrase = Phrase::new(
    "Take the Blame: you carry the pot, and the damage.",
    "背锅：锅你背，伤害也你背一点。",
);
pub const GEAR_BUG: Phrase = Phrase::new(
    "Legacy Bug: nobody dares touch it; it crits and bites.",
    "祖传 Bug：没人敢动，会暴击也会咬人。",
);
pub const GEAR_OVERTIME: Phrase = Phrase::new(
    "Overtime: 996 pays materials, collects your hair and HP.",
    "加班：996 换材料，收走头发和血上限。",
);
pub const GEAR_LIEFLAT: Phrase = Phrase::new(
    "Lie Flat: stop trying, get tanky, move slowly.",
    "躺平：不努力了，变硬但变慢。",
);
pub const GEAR_BUCK: Phrase = Phrase::new(
    "Pass the Buck: the damage is someone else's problem now.",
    "甩锅：这伤害现在是别人的问题了。",
);
pub const GEAR_HAIR: Phrase = Phrase::new(
    "Hair Loss: stronger with every strand gone.",
    "脱发：每掉一根头发，就变强一点。",
);
pub const GEAR_LOOP: Phrase = Phrase::new(
    "Infinite Loop: the shot never exits; it keeps bouncing.",
    "死循环：弹道没有出口，一直弹。",
);
pub const GEAR_KEYBOARD: Phrase = Phrase::new(
    "Keyboard Warrior: spray keycaps, win the argument.",
    "键盘侠：喷出一排键帽，吵赢为止。",
);
pub const GEAR_CTRLCV: Phrase = Phrase::new(
    "Ctrl+C/V: the last attack, copied and pasted.",
    "Ctrl+C/V：上一次攻击，复制粘贴再来一遍。",
);
pub const GEAR_BSOD: Phrase = Phrase::new(
    "Blue Screen: the enemy stops responding.",
    "蓝屏：敌人停止响应。",
);

// Meme gear copy, batch 2.
pub const GEAR_TUI: Phrase = Phrase::new(
    "Tui Tui Tui: the internet's exorcism shout; everything backs off.",
    "退退退：全网驱邪喊话，全都给我退后。",
);
pub const GEAR_PODING: Phrase = Phrase::new(
    "Break The Cauldron: a Nezha line; charge it with kills.",
    "助我破鼎：哪吒台词，用击杀给它蓄力。",
);
pub const GEAR_REGEX: Phrase = Phrase::new(
    "Regex: matches everything, except when it doesn't.",
    "正则：匹配一切，除了匹配失败的时候。",
);
pub const GEAR_MERGE: Phrase = Phrase::new(
    "Merge Conflict: one hit, two branches, no resolution.",
    "合并冲突：一次命中，两个分支，无法解决。",
);
pub const GEAR_CTRLF: Phrase = Phrase::new(
    "Ctrl+F: find the biggest problem on screen and highlight it.",
    "Ctrl+F：找出屏幕上最大的问题并高亮。",
);
pub const GEAR_DROPDB: Phrase = Phrase::new(
    "Drop & Run: rm -rf the arena, then run with half the loot.",
    "删库跑路：rm -rf 全场，带走一半材料跑路。",
);
pub const GEAR_IFITRUNS: Phrase = Phrase::new(
    "If It Runs: do not touch it; the streak is the build.",
    "能跑就别动：别碰它，不受伤就在叠输出。",
);
pub const GEAR_SHIT: Phrase = Phrase::new(
    "Legacy Heap: nobody knows why it explodes, it just does.",
    "屎山：没人知道为什么炸，反正就是炸。",
);
pub const GEAR_P0: Phrase = Phrase::new(
    "P0 Incident: everyone pages, everyone stuns.",
    "P0 事故：全员被叫起来，全员眩晕。",
);
pub const GEAR_HOTFIX: Phrase = Phrase::new(
    "Hotfix: patch prod directly, heal on hit.",
    "热修复：直接线上打补丁，受伤即回血。",
);
pub const GEAR_BREAKPOINT: Phrase = Phrase::new(
    "Breakpoint: the whole world pauses at line 15 and 30.",
    "断点：第 15/30 秒，全世界暂停。",
);
pub const GEAR_ALTF4: Phrase = Phrase::new(
    "Alt+F4: close the weak ones without saving.",
    "Alt+F4：不保存直接关掉残血的。",
);
pub const GEAR_STACK: Phrase = Phrase::new(
    "Stack Overflow: kills push frames until you get hit.",
    "栈溢出：击杀一直压栈，受伤就清空。",
);
pub const GEAR_MEMLEAK: Phrase = Phrase::new(
    "Memory Leak: grows all wave, never frees, drops less.",
    "内存泄漏：整波只涨不释放，掉落变少。",
);
pub const GEAR_DEADLOCK: Phrase = Phrase::new(
    "Deadlock: three threads waiting on each other, forever.",
    "死锁：三个线程互相等待，永远不动。",
);
pub const GEAR_YOLO: Phrase = Phrase::new(
    "YOLO Mode: push to prod on Friday, take the hit.",
    "YOLO 模式：周五直接上生产，挨打也认。",
);
pub const GEAR_ACCEPTALL: Phrase = Phrase::new(
    "Accept All: merge every suggestion without reading.",
    "全部接受：不看内容全部合并。",
);
pub const GEAR_WOMM: Phrase = Phrase::new(
    "Works On My Machine: the bug is someone else's now.",
    "在我电脑上没问题：这 bug 现在是别人的了。",
);
pub const GEAR_WORKSMELL: Phrase = Phrase::new(
    "Office Aura: the grind clings to you and slows them.",
    "班味：班味缠身，靠近的敌人都被拖慢。",
);
pub const GEAR_CRYING: Phrase = Phrase::new(
    "Already Crying: the lower the HP, the faster the tears.",
    "你已急哭：血越少，手越快。",
);
pub const GEAR_HERETIC: Phrase = Phrase::new(
    "Heretic Path: steal life, pay with your own cap.",
    "邪修：吸别人的血，扣自己的上限。",
);
pub const GEAR_FRICTION: Phrase = Phrase::new(
    "External Friction: your pain becomes their problem.",
    "外耗：你的痛苦变成周围敌人的问题。",
);
pub const GEAR_CARDCHECK: Phrase = Phrase::new(
    "Card Check: inspect one foe at the door each wave.",
    "验牌：每波开局门口验一个敌人。",
);
pub const GEAR_LEISURELY: Phrase = Phrase::new(
    "Unhurried: stand still, sip tea, hit harder.",
    "从从容容：站着不动喝茶，输出更高。",
);
pub const GEAR_HURRIED: Phrase = Phrase::new(
    "Scrambling: roll and crawl, dodge everything.",
    "匆匆忙忙连滚带爬：连滚带爬，闪避拉满。",
);
pub const GEAR_GRACEFUL: Phrase = Phrase::new(
    "Graceful: one dodge, double tempo for two seconds.",
    "曼妙：一次闪避，两秒攻速翻倍。",
);
pub const GEAR_RESIGN: Phrase = Phrase::new(
    "Quiet Quitting: present but offline; invulnerable, idle.",
    "精神离职：人在工位心已离职，无敌但不出手。",
);
pub const GEAR_GOODS: Phrase = Phrase::new(
    "Merch Drop: every reroll is a permanent pull.",
    "谷子：每次刷新都是一次永久抽卡。",
);
pub const GEAR_OLDSELF: Phrase = Phrase::new(
    "Old Self: level up and remember to heal.",
    "老己：升级时记得抱抱自己回口血。",
);
pub const GEAR_CYBER: Phrase = Phrase::new(
    "Cyber Ledger counts up to 100 saved coins per payout.",
    "赛博对账每次结算最多计入 100 枚摸鱼币。",
);

/// Character select: the marker on a card the player has not unlocked, and
/// the one-line condition that unlocks it. The condition reads
/// `<head> <n> <tail>`, which orders the same way in both languages.
pub const CHAR_LOCKED: Phrase = Phrase::new("Locked", "未解锁");
pub const LOCK_RUNS_HEAD: Phrase = Phrase::new("Finish", "完成");
pub const LOCK_RUNS_TAIL: Phrase = Phrase::new("runs", "局");
pub const LOCK_BOSS_HEAD: Phrase = Phrase::new("Beat", "击败");
pub const LOCK_BOSS_TAIL: Phrase = Phrase::new("bosses", "个 Boss");
pub const LOCK_BOSS_TAIL_ONE: Phrase = Phrase::new("boss", "个 Boss");
pub const LOCK_DISCOVER_HEAD: Phrase = Phrase::new("Discover", "发现");
pub const LOCK_DISCOVER_TAIL: Phrase = Phrase::new("items", "件道具");
pub const LOCK_ACH: Phrase = Phrase::new("Earn an achievement", "达成一项成就");

/// The three figures the codex shows for an enemy, which has no description.
pub const ENEMY_HP: Phrase = Phrase::new("HP", "生命");
pub const ENEMY_SPD: Phrase = Phrase::new("SPD", "速度");
pub const ENEMY_DMG: Phrase = Phrase::new("DMG", "伤害");

// Settings screen and combat-feedback copy.
pub const SETTINGS: Phrase = Phrase::new("Settings", "设置");
pub const SECTION_AUDIO: Phrase = Phrase::new("Audio", "音频");
pub const SECTION_DISPLAY: Phrase = Phrase::new("Display", "画面");
pub const MUSIC: Phrase = Phrase::new("Music", "音乐");
pub const SFX: Phrase = Phrase::new("Sound", "音效");
pub const SCREEN_SHAKE: Phrase = Phrase::new("Screen shake", "屏幕震动");
pub const DAMAGE_NUMBERS: Phrase = Phrase::new("Damage numbers", "伤害数字");
pub const TRANSFORM_CINE: Phrase = Phrase::new("Transform intro", "变身运镜动画");
pub const FPS_CAP: Phrase = Phrase::new("FPS cap", "帧率上限");
pub const RENDER_RES: Phrase = Phrase::new("Render", "渲染");
pub const LANGUAGE: Phrase = Phrase::new("Language", "语言");
pub const ON: Phrase = Phrase::new("On", "开");
pub const OFF: Phrase = Phrase::new("Off", "关");
pub const AUTO: Phrase = Phrase::new("Auto", "自动");
/// Heading of the build recap on the pause and results panels.
pub const BUILD: Phrase = Phrase::new("Build", "配置");

// Cinematic beats (运镜 A). Taglines reuse glyphs already in the play atlas.
pub const CINE_WARNING: Phrase = Phrase::new("WARNING", "P0 警报");
pub const CINE_SKIP: Phrase = Phrase::new("Space / Enter / Tap to skip", "空格 / 回车 / 点击跳过");
pub const CINE_SKIP_GAMEPAD: Phrase = Phrase::new("A / Start to skip", "按 A / Start 跳过");
pub const CINE_SKIP_TOUCH: Phrase = Phrase::new("Tap to skip", "点击屏幕跳过");
pub const CINE_BOSS_CLEARED: Phrase = Phrase::new("THREAT NEUTRALIZED", "P0 警报暂缓");
pub const CINE_BOSS_CLEARED_SUB: Phrase = Phrase::new(
    "One step closer to clocking out.",
    "危机压制，离准点下班又近了一步。",
);
pub const CINE_TAG_BUTCHER: Phrase =
    Phrase::new("The cleaver never rests.", "血案横流，代码验收开始。");
pub const CINE_TAG_BROOD: Phrase = Phrase::new("The nest is always hungry.", "需求虫潮涌入队列。");
pub const CINE_TAG_GOLEM: Phrase =
    Phrase::new("Stone remembers every blow.", "十年前的祖传石像苏醒了。");
pub const CINE_TAG_TYRANT: Phrase =
    Phrase::new("A crown of falling swords.", "全链路雪崩，暴君降临。");
pub const CINE_TAG_DEADLINE: Phrase =
    Phrase::new("The date is always today.", "截止日期永远是今天。");
pub const CINE_TAG_SCOPE: Phrase =
    Phrase::new("One more small change.", "就改一个小需求，很快的。");
pub const CINE_TAG_BURNOUT: Phrase = Phrase::new("Everything left is ash.", "燃尽之后，只剩余烬。");
pub const CINE_TAG_MERGE: Phrase =
    Phrase::new("Resolve this if you can.", "九百个冲突等你手动解决。");
pub const CINE_TAG_OUTAGE: Phrase =
    Phrase::new("Somebody is getting paged.", "线上报警响彻整栋写字楼。");
pub const CINE_TAG_KUN: Phrase = Phrase::new(
    "Two and a half years of training.",
    "练习时长两年半，铁山靠起手！",
);
pub const CINE_TAG_FROGK: Phrase = Phrase::new(
    "Clutching its belly before you even miss.",
    "还没出手，尊者已经捧腹大笑了。",
);
pub const CINE_TAG_PIE: Phrase = Phrase::new(
    "Next quarter's raise is on slide 48.",
    "下季度加薪已经画在第 48 页 PPT 里了。",
);
pub const CINE_TAG_COLLECTOR: Phrase = Phrase::new(
    "Overdue compound interest. Enforcement begins.",
    "逾期复利滚雪球，强制清算现在开始。",
);
pub const CINE_TAG_NASDAQ: Phrase = Phrase::new(
    "Valuation bubble critical. Bell tower breaches.",
    "估值泡沫失控，估值泡沫巨兽降临。",
);
pub const CINE_TAG_404: Phrase = Phrase::new(
    "Runtime collapsed. Undefined behavior manifests.",
    "代码世界坍塌，404 未定义行为现身。",
);
pub const CINE_TAG_B2: Phrase = Phrase::new(
    "Legacy schema locked. Core database awakens.",
    "祖传表结构锁死，核心生产库巨石苏醒。",
);
pub const CINE_BADGE_COLLECTOR: Phrase = Phrase::new("DEBT 100% · AUDIT", "技术债 100% · 强行清算");
pub const CINE_BADGE_NASDAQ: Phrase =
    Phrase::new("5F HIDDEN · NASDAQ BELL", "5F 隐藏层 · 纳斯达克钟楼");
pub const CINE_BADGE_404: Phrase = Phrase::new("6F TRUE END · VOID 404", "6F 真结局 · 404 虚空");
pub const CINE_BADGE_B2: Phrase = Phrase::new("B2 HIDDEN · CORE PROD DB", "B2 隐藏层 · 核心生产库");

// Act narrative beats (5-Act office apocalypse arc).
pub const ACT_1_TITLE: Phrase = Phrase::new("ACT I · FRIDAY 17:30", "第一幕 · 周五 17:30");
pub const ACT_1_LINE: Phrase = Phrase::new(
    "Everyone left. You are locked on the floor -- prod just lit up red.",
    "全员已溜，你被锁在工位阵里——生产环境的红灯刚亮。",
);
pub const ACT_2_BADGE: Phrase = Phrase::new("ACT II · SPRINT REVIEW", "第二幕 · 迭代验收");
pub const ACT_3_BADGE: Phrase = Phrase::new("ACT III · MID-YEAR AUDIT", "第三幕 · 年中大考");
pub const ACT_4_BADGE: Phrase = Phrase::new("ACT IV · CODE FREEZE", "第四幕 · 架构冻结");
pub const ACT_5_BADGE: Phrase = Phrase::new("FINAL ACT · P0 MELTDOWN", "终幕 · 全链路雪崩");
pub const ACT_MID_BADGE: Phrase = Phrase::new("P1 INCIDENT · ESCALATED", "P1 突发事件");

// Six-ending system (多结局).
pub const ENDINGS_LABEL: Phrase = Phrase::new("Endings", "结局收集");
pub const ENDING_NEW: Phrase = Phrase::new("NEW ENDING!", "新结局解锁!");

pub const ENDING_TAG_SECRET: Phrase = Phrase::new("SECRET ENDING", "隐藏结局");
pub const ENDING_TAG_TRUE: Phrase = Phrase::new("TRUE ENDING", "真结局");
pub const ENDING_TAG_SPECIAL: Phrase = Phrase::new("SPECIAL ENDING", "特殊结局");
pub const ENDING_TAG_NORMAL: Phrase = Phrase::new("ENDING", "常规结局");
pub const ENDING_TAG_FALL: Phrase = Phrase::new("BAD ENDING", "遗憾结局");
pub const ENDING_TAG_DEFEAT: Phrase = Phrase::new("BAD ENDING", "普通败北");
pub const ENDING_TAG_LAP: Phrase = Phrase::new("ASCENSION ENDING", "轮回飞升结局");
pub const ENDING_TAG_DEBT: Phrase = Phrase::new("DEBT ENDING", "技术债结局");

pub const ENDING_LAP_NAME: Phrase = Phrase::new("Infinite Victory Lap", "无限迭代飞升");
pub const ENDING_LAP_DESC: Phrase = Phrase::new(
    "You cleared the tower, beat the audit, and looped back stronger. The codebase bows to you.",
    "你打穿大楼又反杀审计官，带着满身神装开启无限轮回。整座机房从此听你调度。",
);
pub const ENDING_DEBT_NAME: Phrase = Phrase::new("Asset Forfeiture", "资不抵债");
pub const ENDING_DEBT_DESC: Phrase = Phrase::new(
    "Overdue Tech Debt hit 100% and the collector froze your badge. Next run, pay it back with bullets.",
    "技术债爆表触发强制清算，工牌被审计官当场冻结。下局把债主反杀平账。",
);

pub const ENDING_DROPDB_NAME: Phrase = Phrase::new("DROP DATABASE Escape", "删库跑路");
pub const ENDING_DROPDB_DESC: Phrase = Phrase::new(
    "One final command silenced the whole datacenter. Your one-way ticket is already booked.",
    "最后一行指令敲下，机房彻底安静。你拎起电脑买好了飞往海岛的单程票。",
);

pub const ENDING_TAKEOVER_NAME: Phrase = Phrase::new("Hostile Takeover", "反向收购");
pub const ENDING_TAKEOVER_DESC: Phrase = Phrase::new(
    "The board sent a new contract overnight. You bought the firm: rule one, power cuts at 17:00.",
    "暴君倒下后董事会连夜发来任命书。你买下公司，第一条铁律：周五五点准时断电。",
);

pub const ENDING_SLACKER_NAME: Phrase = Phrase::new("Grandmaster of Slacking", "摸鱼宗师");
pub const ENDING_SLACKER_DESC: Phrase = Phrase::new(
    "Twenty waves roared past and not a drop spilled from your mug. A cubicle legend is born.",
    "二十波修罗场呼啸而过，你的茶杯没洒一滴。工位从此流传着摸鱼仙人的传说。",
);

pub const ENDING_CLOCKOUT_NAME: Phrase = Phrase::new("Clock Out On Time", "准点下班");
pub const ENDING_CLOCKOUT_DESC: Phrase = Phrase::new(
    "The last P0 siren goes dark. Night breeze outside feels great -- double egg for supper.",
    "最后一盏 P0 红灯熄灭，打卡机滴声清脆。夜风刚好，今晚的宵夜决定加双份蛋。",
);

pub const ENDING_FALL_NAME: Phrase = Phrase::new("One Commit Short", "倒在黎明前");
pub const ENDING_FALL_DESC: Phrase = Phrase::new(
    "Seconds from shipping, rollback flashed red. Close the lid, breathe, and clear them tomorrow.",
    "离发布成功只差最后几秒，屏幕弹出刺眼回滚提示。明天回来，把需求全清零。",
);

pub const ENDING_CUSTOMER_NAME: Phrase = Phrase::new("Promoted to Customer", "毕业大礼包");
pub const ENDING_CUSTOMER_DESC: Phrase = Phrase::new(
    "Your badge just turned red at the gate. Good news: no more legacy code. One more run?",
    "门禁卡变成刺眼的红色。好消息是不用再改祖传代码了，坏消息是排期还没算完。",
);

// P0NIC 2.0 HUD, Execution Ring, Tech Debt, Active Controls & Refactor Bench.
pub const SHIELD: Phrase = Phrase::new("Shield", "蓝盾");
pub const TECH_DEBT: Phrase = Phrase::new("Debt", "技术债");
pub const RING_SLOT_LOCKED: Phrase = Phrase::new("LOCK", "锁定");
pub const CLEAN_ARCH_PILL: Phrase = Phrase::new("CLEAN", "无伤");
pub const RESIGN_PHASE_PILL: Phrase = Phrase::new("QUIET QUIT (NO ATK)", "精神离职 · 无敌停火");
pub const CLEAN_ARCH_BADGE: Phrase = Phrase::new("CLEAN ARCHITECTURE", "无伤低债 · 架构奖励");
pub const CLEAN_ARCH_TOWER_TITLE: Phrase = Phrase::new("Angel Pantry Unlocked", "天使茶水间已开启");
pub const CLEAN_ARCH_TOWER_DESC: Phrase = Phrase::new(
    "Flawless & low debt · Pick 1 of 3 free T4 pedestals (+20 Shield)",
    "无红血损耗且技术债<30% · 免费3选1 T4底座 (+20蓝盾)",
);
pub const CLEAN_ARCH_CLASSIC_TITLE: Phrase = Phrase::new("Clean Boss Clear", "无伤架构奖");
pub const CLEAN_ARCH_RECYCLED_DESC: Phrase = Phrase::new(
    "Full inventory · T4 salvaged (+20 Shield)",
    "道具已满 · T4神装已拆解 (+20蓝盾)",
);
pub const CLEAN_ARCH_CLASSIC_DESC: Phrase = Phrase::new(
    "Flawless Boss kill · Granted free T4 RuleBreaker (+20 Shield)",
    "无红血损耗击杀Boss · 获赠T4神装 (+20蓝盾)",
);
pub const CLEAN_ARCH_REFACTOR_TITLE: Phrase = Phrase::new("Flawless Refactor", "无伤代码重构");
pub const CLEAN_ARCH_REFACTOR_DESC: Phrase = Phrase::new(
    "Flawless clear · Free -25% Tech Debt + T3 Middleware (+12 Shield)",
    "无红血损耗通关 · 免费消25%债 + T3中间件 (+12蓝盾)",
);
pub const CTX_BLACK_RIFT_TITLE: Phrase =
    Phrase::new("Black-Market Glitch Rift", "黑市中间件故障裂隙");
pub const CTX_BLACK_RIFT_OPEN: Phrase = Phrase::new("Tear Open [G]", "撕开黑市裂隙 [G]");
pub const CTX_BLACK_RIFT_DESC: Phrase = Phrase::new(
    "Drops 2 guaranteed T3/T4 Middleware pedestals (Coins or Debt)",
    "撕开掉落 2 座 T3/T4 黑市中间件底座（可用币买或挂账）",
);
pub const CTX_SHREDDER_TITLE: Phrase = Phrase::new("Vending Shredder", "碎纸重随台");
pub const CTX_SHREDDER_USE: Phrase = Phrase::new("Reroll Room [G]", "重随底座 [G]");
pub const CTX_SHREDDER_DESC: Phrase = Phrase::new(
    "Rerolls every unclaimed 3D pedestal in this room cleanly",
    "无损重随本房内所有未拾取的 3D 底座奖励",
);
pub const CTX_ROULETTE_TITLE: Phrase = Phrase::new("KPI Roulette", "绩效摇号机");
pub const CTX_ROULETTE_DESC: Phrase = Phrase::new(
    "Upgrade a ring weapon +1 tier (25% bonus plugin, 10% +40c)",
    "随机武器直升+1阶（25%附赠插件底座，10%保底+40经费）",
);
pub const CTX_ROULETTE_DONE: Phrase = Phrase::new("Spins exhausted", "本机次数已用尽");
pub const CTX_ROULETTE_HP: Phrase = Phrase::new("Crunch [G]", "拼命冲刺 [G]");
pub const CTX_ROULETTE_DEBT: Phrase = Phrase::new("Bluff [H]", "挂账吹牛 [H]");
pub const CTX_REFACTOR_TITLE: Phrase = Phrase::new("Refactor CLI", "代码重构终端");
pub const CTX_REFACTOR_EMPTY: Phrase =
    Phrase::new("No eligible passive item", "无可重构的非核心道具");
pub const CTX_REFACTOR_DONE: Phrase = Phrase::new("Terminal exhausted", "本终端次数已用尽");
pub const CTX_REFACTOR_DEBT: Phrase = Phrase::new("Cut Debt [G]", "重构减债 [G]");
pub const CTX_REFACTOR_STAT: Phrase = Phrase::new("Extract [H]", "压榨提纯 [H]");
pub const CTX_INTERN_TITLE: Phrase = Phrase::new("Intern Desk", "实习生工位");
pub const CTX_INTERN_DESC_NEW: Phrase = Phrase::new(
    "Recruit a 3D Intern ally; clear Boss together for T3/T4 reward",
    "招募3D随行实习生，带其打赢本层Boss解锁转正T3/T4奖励",
);
pub const CTX_INTERN_DESC_UP: Phrase = Phrase::new(
    "Promote +1 Lv and heal your Intern to full HP",
    "花费25经费为在场实习生升1级并回满血",
);
pub const CTX_INTERN_RECRUIT: Phrase = Phrase::new("Hire Free [G]", "免费签约 [G]");
pub const CTX_INTERN_PROMOTE: Phrase = Phrase::new("Train [G]", "培训升级 [G]");
pub const CTX_INTERN_MAXED: Phrase = Phrase::new("Max Level", "已满级");
pub const CTX_INTERN_GRADUATED: Phrase = Phrase::new("Graduated", "已转正");
pub const CTX_INTERN_DONE: Phrase = Phrase::new("Desk claimed", "本工位已签约");
pub const TAINTED_UNLOCK_BADGE: Phrase = Phrase::new("DARK FORM AWAKENED", "里世界形态已觉醒");
pub const TAINTED_UNLOCK_DESC: Phrase = Phrase::new(
    "Tainted kit permanently unlocked in Hero Select!",
    "已在选角界面永久解锁该角色的里世界形态！",
);
pub const PAUSE_TAB_MENU: Phrase = Phrase::new("Menu", "菜单");
pub const SHOP_ROB_BADGE: Phrase = Phrase::new("LEGAL ENFORCEMENT", "中庭黑店警报");
pub const SHOP_ROB_TITLE: Phrase = Phrase::new("Shopkeeper Robbed!", "强抢中庭商店！");
pub const SHOP_ROB_DESC: Phrase = Phrase::new(
    "Atrium pedestals are now FREE · Legal Enforcer deployed (+20% Debt)",
    "本层中庭底座全部免费 · 精英执法官出动 (+20%技术债)",
);
pub const FORCE_SHIP: Phrase = Phrase::new("Debt", "挂账");
pub const OVERDRAFT_REROLL: Phrase = Phrase::new("Debt Reroll", "透支刷新");
pub const REFACTOR_DEBT: Phrase = Phrase::new("Refactor -20%", "重构 -20%债");
pub const REFACTOR_MERGE: Phrase = Phrase::new("3->1 Synth", "3合1升维");
pub const CLEARANCE_BOX: Phrase = Phrase::new("Blind Box", "清仓盲盒");
pub const ITEM_MODE_DEBT: Phrase = Phrase::new("Melt -Debt", "拆解消债");
pub const RING_CIRCUIT: Phrase = Phrase::new("6-Ring", "6环电路");
pub const RING_SWAP_HINT: Phrase = Phrase::new(
    "Drag to swap · Q/E to move",
    "拖动换位 · Q/E 移位 · 点空槽直移",
);
pub const RING_DRAG_HINT: Phrase =
    Phrase::new("Drop on a slot · Esc cancels", "拖到目标格 · Esc 取消");
pub const RING_SWAP_PAD_HINT: Phrase =
    Phrase::new("LB/RB to move · A to swap", "LB/RB 移位 · A 换位");
pub const RING_SWAP_TOUCH_HINT: Phrase = Phrase::new("Tap Swap, then a slot", "点换位，再点目标格");
pub const CLOSED_LOOP: Phrase = Phrase::new("LOOP -15% CD", "闭环 -15%CD");
pub const RING_ACTIVE_COMBOS: Phrase = Phrase::new("Live Links", "生效联动");
pub const SYN_RECURSE: Phrase = Phrase::new("Split x2", "递归分裂");
pub const SYN_LEAK: Phrase = Phrase::new("Leak Bounce", "弹墙泄漏");
pub const SYN_ARC: Phrase = Phrase::new("Arc Net", "高压电弧");
pub const SYN_GC: Phrase = Phrase::new("Black Hole", "GC黑洞");
pub const SYN_RAY: Phrase = Phrase::new("Pierce Ray", "穿透死光");
pub const SYN_FORK: Phrase = Phrase::new("Fork +2", "并发弹幕");
pub const SYN_HOMING: Phrase = Phrase::new("Homing", "智能追踪");
pub const SYN_COFFEE: Phrase = Phrase::new("Espresso", "咖啡感电");
pub const SYN_IGNITE: Phrase = Phrase::new("Ignite", "燃焰爆裂");
pub const SYN_CRYO: Phrase = Phrase::new("Cryo", "液氮冰冻");
pub const SYN_BREACH: Phrase = Phrase::new("Breach", "强拆破墙");
pub const SYN_EVENT_LOOP: Phrase = Phrase::new("CD Loop", "循环减CD");
pub const SYN_OOM_160: Phrase = Phrase::new("OOM 160", "OOM 160弹");
pub const UNSAFE_CAST_BTN: Phrase = Phrase::new("Unsafe Cast +20%", "强行硬合 +20%债");
pub const SCOPE_DOWNSTREAM: Phrase = Phrase::new("Next ->", "下游 ->");
pub const SCOPE_BOTH: Phrase = Phrase::new("<- Both ->", "两邻 <->");
pub const RING_INSPECT_WEAPON_HINT: Phrase = Phrase::new(
    "Tap another slot to swap position on the 6-Ring.",
    "点另一格无损换位，将插件排在武器左侧激活联动。",
);
pub const RING_INSPECT_CAST_HINT: Phrase = Phrase::new(
    "Same-tier weapon found! Tap Unsafe Cast to fuse +1 tier.",
    "发现同阶武器：点右上强行硬合，+20%债升阶随机武器。",
);
pub const DASH_LABEL: Phrase = Phrase::new("Dash", "闪避");
pub const FLIGHT_READY: Phrase = Phrase::new("Lift ready", "飞行就绪");
pub const FLIGHT_SPENT: Phrase = Phrase::new("Lift used", "飞行已用");
pub const FLIGHT_ACTIVE: Phrase = Phrase::new("Flight", "飞行");
pub const FLIGHT_LANDING: Phrase = Phrase::new("Land", "落地");
pub const HOVER_ACTIVE: Phrase = Phrase::new("Hover", "悬浮");
pub const ACTIVE_LABEL: Phrase = Phrase::new("Active", "主动");
pub const MACRO_LABEL: Phrase = Phrase::new("Macro", "宏");
pub const AIM_AUTO: Phrase = Phrase::new("Auto", "自动");
pub const AIM_MANUAL: Phrase = Phrase::new("Aim", "手瞄");
pub const AIM_TOGGLE: Phrase = Phrase::new("Toggle aim", "切换瞄准");
pub const AIM_KEYS: Phrase = Phrase::new(
    "WASD move  ·  Hold arrows to steer auto aim or fire straight in manual",
    "WASD 移动  ·  按住方向键，自动模式优先选敌，手动模式直射",
);
pub const AIM_PAD: Phrase = Phrase::new(
    "LS move  ·  Hold D-pad to steer auto aim or fire straight in manual",
    "左摇杆移动  ·  按住十字键，自动模式优先选敌，手动模式直射",
);
pub const HOTFIX_REVIVE: Phrase = Phrase::new("Hotfix Revive", "热修复复活");
pub const MIDDLEWARE_TAG: Phrase = Phrase::new("PLUG", "插件");
pub const EMPTY_SLOT: Phrase = Phrase::new("Empty", "空槽");
pub const DEBT_COLLECTOR: Phrase = Phrase::new("Debt Collector", "终极审计官");
pub const BSOD_STAGGER: Phrase = Phrase::new("BSOD STAGGER x1.6!", "系统蓝屏硬直 x1.6!");
pub const POSTURE_LABEL: Phrase = Phrase::new("BSOD", "过载");

// Dual-mode entry, Classic Route Forks, Tower Minimap & 3D Context Hover Cards.
pub const MODE_CLASSIC: Phrase = Phrase::new("Classic 20W", "经典20波");
pub const MODE_TOWER: Phrase = Phrase::new("Tower of Crunch", "大厂爬塔");
pub const MODE_BOSS_RUSH: Phrase = Phrase::new("Boss Rush", "述职答辩");
pub const MODE_HINT_CLASSIC: Phrase =
    Phrase::new("20-wave arena + Route Forks", "20波极速爽局 + 三选一路线");
pub const MODE_HINT_TOWER: Phrase =
    Phrase::new("Open office floors + Vaults", "无缝办公楼层 + 破门宝库");

pub const ROUTE_FORK_TITLE: Phrase = Phrase::new("Next Wave Route", "下波路线选择");
pub const FORK_SPRINT_NAME: Phrase = Phrase::new("Standard Sprint", "常规加薪");
pub const FORK_SPRINT_DESC: Phrase = Phrase::new("+15% on wave income", "本波收入 +15%");
pub const FORK_BOUNTY_NAME: Phrase = Phrase::new("P0 Bounty", "P0悬赏");
pub const FORK_BOUNTY_DESC: Phrase = Phrase::new(
    "Hunt 2 elites for a T3 plugin",
    "限时击杀 2 名精英得 T3 插件",
);
pub const FORK_PANTRY_NAME: Phrase = Phrase::new("Pantry Leak", "茶水故障");
pub const FORK_PANTRY_DESC: Phrase =
    Phrase::new("Hold 4s for shield + an item", "占点 4 秒得满盾和道具");
pub const FORK_GAMBLE_NAME: Phrase = Phrase::new("Capital Bet", "资本对赌");
pub const FORK_GAMBLE_DESC: Phrase = Phrase::new(
    "+100 coins · -25% debt · 30% off",
    "+100 币 · 清 25% 债 · 七折",
);
pub const FORK_SERVER_NAME: Phrase = Phrase::new("Server Cryo", "机房异常");
pub const FORK_SERVER_DESC: Phrase = Phrase::new("2x XP + Cryo/Bombs", "双倍经验+液氮炸桶");
pub const FORK_DOUBLE_NAME: Phrase = Phrase::new("Double Boss", "双王压测");
pub const FORK_DOUBLE_DESC: Phrase = Phrase::new("2 Boss -> 2x T4", "双Boss掉2件T4");

pub const MAP_TITLE: Phrase = Phrase::new("Floor Blueprint", "楼层蓝图");
pub const MAP_HINT: Phrase = Phrase::new("Tap or M to close", "点击或按 M 关闭");
pub const MAP_TERRAIN: Phrase = Phrase::new(
    "Fly over gaps  ·  Hover over vents  ·  Pillars and glass block shots",
    "沟槽需飞行  ·  矮台可悬浮  ·  高柱、隔墙和玻璃挡弹",
);
pub const MAP_TERRAIN_SMALL: Phrase = Phrase::new(
    "Fly gaps  ·  Hover vents  ·  Cover stops shots",
    "飞行跨沟  ·  悬浮过台  ·  柱墙和玻璃挡弹",
);
pub const MAP_LEGEND: Phrase = Phrase::new(
    "Blue Atrium  Gold Vault  Violet Secret  Red Boss  Orange Elite  Green Lounge",
    "蓝:中庭  金:宝库  紫:暗室  红:Boss厅  橙:精英  绿:补给",
);
pub const CTX_PICK_FREE: Phrase = Phrase::new("Pick [G]", "拾取 [G]");
pub const CTX_BUY: Phrase = Phrase::new("Buy [G]", "购买 [G]");
pub const CTX_DEBT_BUY: Phrase = Phrase::new("Debt [H]", "挂账 [H]");
pub const CTX_VAULT_TITLE: Phrase = Phrase::new("Vault", "宝库");
pub const CTX_VAULT_PAY: Phrase = Phrase::new("Pay [G]", "开门 [G]");
pub const CTX_VAULT_DEBT: Phrase = Phrase::new("Debt [H]", "挂账 [H]");
pub const CTX_ELEV_TITLE: Phrase = Phrase::new("Floor Elevator", "楼层电梯");
pub const CTX_ELEV_NEXT: Phrase = Phrase::new("Ascend [G]", "前往上层 [G]");
pub const CTX_ELEV_CLOCKOUT: Phrase = Phrase::new("Clock Out [G]", "准点下班 [G]");
pub const CTX_ELEV_LAP: Phrase = Phrase::new("Victory Lap [H]", "二周目轮回 [H]");
pub const CTX_BENCH_TITLE: Phrase = Phrase::new("Atrium Workbench", "中庭6环重构台");
pub const CTX_BENCH_OPEN: Phrase = Phrase::new("6-Ring & Shop [G]", "打开6环商店 [G]");
pub const CTX_BENCH_ROBBED_TITLE: Phrase = Phrase::new("Workbench Closed", "中庭商店暂停开放");
pub const CTX_BENCH_ROBBED_DESC: Phrase = Phrase::new(
    "Robbed on this floor · Reopens next floor",
    "本层已被强抢 · 下一层恢复开放",
);
pub const RESUME_FLOOR: Phrase = Phrase::new("Back to Floor", "返回楼层");
pub const LOCKDOWN_BADGE: Phrase = Phrase::new("LOCKDOWN", "安保封锁");
pub const SHOP_DISCOUNT: Phrase = Phrase::new("-30% OFF", "全场7折");

// 3-Piece Voxel Transformation unlock banners & assembly cinematics.
pub const XFORM_BADGE: Phrase = Phrase::new("TRANSFORMATION UNLOCKED", "三件套形态蜕变");
pub const CINE_XFORM_STAGE_0: Phrase = Phrase::new(
    "3/3 SET RESONANCE · INITIATING",
    "三件套共鸣锁定 · 形态蜕变启动",
);
pub const CINE_XFORM_STAGE_1: Phrase =
    Phrase::new("[1/3] HEAD MODULE LOCKED", "[1/3] 头部组件装配完成");
pub const CINE_XFORM_STAGE_2: Phrase =
    Phrase::new("[2/3] BACK CHASSIS ONLINE", "[2/3] 背部核心装配完成");
pub const CINE_XFORM_STAGE_3: Phrase =
    Phrase::new("[3/3] ORBITERS ENGAGED", "[3/3] 浮游模块全链路激活");
pub const XFORM_CAT_NAME: Phrase = Phrase::new("Cyber Cat God", "赛博猫神");
pub const XFORM_CAT_DESC: Phrase = Phrase::new(
    "Permanent Flight + Crits spawn homing laser cats",
    "永久浮空飞行 + 暴击召唤追踪自爆激光猫",
);
pub const XFORM_AGI_NAME: Phrase = Phrase::new("AGI Singularity", "AGI 奇点");
pub const XFORM_AGI_DESC: Phrase = Phrase::new(
    "Hover + Ring CD -20% every 5s",
    "低空悬浮 · 每5秒全槽减20%冷却",
);
pub const XFORM_CAPY_NAME: Phrase = Phrase::new("Zen Capybara", "禅意水豚王");
pub const XFORM_CAPY_DESC: Phrase = Phrase::new(
    "Hover + Still grants +6 Shield/s & 4x reflect",
    "低空悬浮 · 站立每秒+6蓝盾并4倍反弹",
);
pub const XFORM_MECH_NAME: Phrase = Phrase::new("P0 Firefight Mech", "P0 救火机甲");
pub const XFORM_MECH_DESC: Phrase = Phrase::new(
    "Dash breaks weak walls + Shield break cryo nova",
    "冲刺拆脆墙道具 + 破盾触发全屏液氮冲击",
);
pub const XFORM_REAPER_NAME: Phrase = Phrase::new("Capital Reaper", "资本收割者");
pub const XFORM_REAPER_DESC: Phrase = Phrase::new(
    "+8% DMG per 50 coins (max +40%) · Debt gain -25%",
    "每50币增伤8%（上限40%）· 技术债涨幅-25%",
);
pub const XFORM_ALCH_NAME: Phrase = Phrase::new("Tri-Phase Alchemist", "三相炼金师");
pub const XFORM_ALCH_DESC: Phrase = Phrase::new(
    "5th hit spills puddle · Reactions +45% DMG",
    "每5次命中轮泼元素滩 · 元素反应+45%伤害",
);
pub const XFORM_VOID_NAME: Phrase = Phrase::new("Void Kernel", "虚空内核");
pub const XFORM_VOID_DESC: Phrase = Phrase::new(
    "Hover · 6 kills spawn void well · +1 pierce",
    "低空悬浮 · 每6杀生成黑洞吞弹 · 弹幕+1穿透",
);
pub const XFORM_OVERDRIVE_NAME: Phrase = Phrase::new("996 Overdrive", "996 狂暴引擎");
pub const XFORM_OVERDRIVE_DESC: Phrase = Phrase::new(
    "Dash CD -30% · Shockwave + 2.5s ASPD/SPD+",
    "冲刺冷却-30% · 冲击波 + 2.5秒攻速+35%移速+20%",
);
pub const COMBO_SECTION: Phrase = Phrase::new("Set Combos", "套装组合");
pub const COMBO_HINT: Phrase = Phrase::new(
    "Collect 3 distinct matching pieces to unlock",
    "同系不同武器/插件/道具集满3种激活蜕变",
);
pub const XFORM_INSPECT_HINT: Phrase = Phrase::new(
    "Press [Tab] anytime to inspect combos",
    "按 [Tab] 随时查看已激活套装",
);
pub const COMBO_CLOSED_LOOP: Phrase = Phrase::new(
    "6-Ring Closed Loop: All ring slot CD -15%",
    "6环闭环：全环武器冷却 -15%",
);
pub const COMBO_OOM_RESONANCE: Phrase = Phrase::new(
    "OOM Resonance: Supernova fusion drops to 160",
    "OOM 共鸣：超新星融合降为 160",
);

// Hidden endgame floors & secret bosses (5F Nasdaq Bell Tower / 404 Undefined Void / B2 Core Prod DB).
pub const NASDAQ_BEHEMOTH: Phrase = Phrase::new("Valuation Behemoth", "估值泡沫巨兽");
pub const UNDEFINED_404: Phrase = Phrase::new("404 Undefined Behavior", "404 未定义行为");
pub const LEGACY_MONOLITH: Phrase = Phrase::new("Legacy Monolith", "祖传单体巨石");
pub const CTX_RIFT_TITLE: Phrase = Phrase::new("Hidden Floor Rift", "隐藏楼层裂隙");
pub const CTX_RIFT_NASDAQ: Phrase = Phrase::new("5F Nasdaq Tower [G]", "5F 纳斯达克塔 [G]");
pub const CTX_RIFT_VOID: Phrase = Phrase::new("404 Undefined Void [H]", "404 未定义虚空 [H]");
pub const CTX_RIFT_B2: Phrase = Phrase::new("B2 Prod Database [B]", "B2 核心数据库 [B]");

// Tainted Roster (里世界黑化角色).
pub const TAINTED_NORMAL: Phrase = Phrase::new("Standard", "表世界");
pub const TAINTED_DARK: Phrase = Phrase::new("Tainted [T]", "里世界 [T]");
pub const TAINTED_LOCKED_HINT: Phrase = Phrase::new(
    "Win a run with this hero or breach 3F/4F Secret Closet to unlock Tainted form",
    "用该角色通关一次或轰开爬塔3F/4F暗室壁橱解锁里世界形态",
);
pub const TAINTED_INTERN_NAME: Phrase = Phrase::new("Zero-Margin Intern", "里·背锅实习生");
pub const TAINTED_INTERN_DESC: Phrase = Phrase::new(
    "1 Max HP, permanent flight, Ctrl+Z Dice, +20 Shield every wave/room, shop debt caps at 89%",
    "真实血锁1、永久浮空、自带Ctrl+Z骰子、每波/每房回满20蓝盾、挂账上限锁89%",
);
pub const TAINTED_ARCH_NAME: Phrase = Phrase::new("Minimalist Architect", "里·极简架构师");
pub const TAINTED_ARCH_DESC: Phrase = Phrase::new(
    "Item cap 8 with +35% amplified stats; Tower 3D pedestals cycle every 1.5s",
    "道具上限锁8但每件属性放大+35%，爬塔3D底座每1.5秒高频轮换",
);
pub const TAINTED_MONK_NAME: Phrase = Phrase::new("Berserk Code Monk", "里·疯魔代码僧");
pub const TAINTED_MONK_DESC: Phrase = Phrase::new(
    "Melee +60% range, +80% dmg, 3x bowling knockback & wall-smashing shockwaves",
    "近战范围+60%、伤害+80%、3倍保龄球击退并附带破墙震荡波",
);
pub const TAINTED_BROKER_NAME: Phrase = Phrase::new("Leverage Broker", "里·资本操盘手");
pub const TAINTED_BROKER_DESC: Phrase = Phrase::new(
    "Starts 50% Debt + 200 coins; +12% Dmg/+5% Crit per 10% Debt; Elite/Boss kills cut -10% Debt",
    "开局50%债+200币，每10%债加12%伤与5%暴击，击杀精英/Boss双倍币并消10%债",
);
pub const TAINTED_GLITCH_NAME: Phrase = Phrase::new("Null-Glitch Entity", "里·空指针异常体");
pub const TAINTED_PM_NAME: Phrase = Phrase::new("Blueprint PM", "里·拼装产品经理");
pub const TAINTED_PM_DESC: Phrase = Phrase::new(
    "Dismantles pedestals & rooms into Blueprints; every 4 forges a guaranteed T4 Middleware/Relic +12 Shield",
    "拆解3D底座与房间获蓝图碎片，每集满4片自动手搓1件T4中间件/破局神装并+12蓝盾",
);
pub const TAINTED_GHOST_NAME: Phrase = Phrase::new("Ghost Assassin", "里·暗影分身");
pub const TAINTED_GHOST_DESC: Phrase = Phrase::new(
    "Starts Rollback Shield & -35% Dash CD; every Dash drops a live Decoy +4 Shield",
    "开局回滚盾且闪避冷却-35%，每次冲刺留下摸鱼替身并+4蓝盾",
);
pub const TAINTED_DUCK_NAME: Phrase = Phrase::new("Zen Rubber Duck", "里·玄学橡皮鸭");
pub const TAINTED_DUCK_DESC: Phrase = Phrase::new(
    "Starts T2 Coffee Pump; each room spawns Iced Americano, puddles regen +4 Shield/s",
    "开局T2咖啡因泵，进房脚下生冰美式滩，站液洼每秒+4蓝盾",
);
pub const TAINTED_PYRO_NAME: Phrase = Phrase::new("Overtime Pyro", "里·红温自燃体");
pub const TAINTED_PYRO_DESC: Phrase = Phrase::new(
    "Starts T2 Overheat +10 Max Shield; Dash drops Burning Oil, shield hits blast fire",
    "开局T2助燃+10盾上限，冲刺留燃焰油池，蓝盾受击爆发烈焰",
);
pub const TAINTED_GC_NAME: Phrase = Phrase::new("GC Reaper", "里·内存收割者");
pub const TAINTED_GC_DESC: Phrase = Phrase::new(
    "Starts T2 GC Singularity; every 8 kills collapses a Black Hole and yields +10 coins",
    "开局T2黑洞插件，每击杀8名敌人自动坍缩黑洞并回收+10材料",
);
pub const TAINTED_HUD_PILL: Phrase = Phrase::new("DARK", "里世界");
pub const BLUEPRINT_FRAGS: Phrase = Phrase::new("BP", "蓝图");
pub const TAINTED_GLITCH_DESC: Phrase = Phrase::new(
    "Every 6-ring weapon mutates random glitch AST flags each wave or floor",
    "每波/每层6环全武器随机突变故障代码词条（分裂/追踪/电弧/黑洞）",
);
pub const TAINTED_FIREWALL_NAME: Phrase = Phrase::new("Iron Firewall", "里·铁壁防火墙");
pub const TAINTED_FIREWALL_DESC: Phrase = Phrase::new(
    "+18 Max Shield & Rollback Shield; shield hits unleash 150u Cryo shockwave & reflect 24 dmg",
    "开局+18蓝盾上限与回滚盾，蓝盾受击爆发液氮急冻冲击并反伤周围敌人",
);
pub const TAINTED_BLOOD_NAME: Phrase = Phrase::new("Blood Banker", "里·血库治疗者");
pub const TAINTED_BLOOD_DESC: Phrase = Phrase::new(
    "100% overheal converts to Blue Shield; each wave/room blasts 180u pulse +6 Shield",
    "过量回血全额转为蓝盾，每波/每房释放全屏冲击并回盾+6",
);
pub const TAINTED_SNIPER_NAME: Phrase = Phrase::new("Bounty Sniper", "里·赏金猎手");
pub const TAINTED_SNIPER_DESC: Phrase = Phrase::new(
    "Starts T2 Homing Router, +25% Crit & +35% Range; crit kills drop +3 coins & trim Dash CD",
    "开局T2追踪路由，暴击率+25%且射程+35%，暴击击杀额外掉落+3材料",
);
pub const TAINTED_CLONE_NAME: Phrase = Phrase::new("Unpaid Clone", "里·外包卷王");
pub const TAINTED_CLONE_DESC: Phrase = Phrase::new(
    "Starts T2 Recursion Split, 2x XP, -25% Max HP; every Level Up blasts shockwave +8 Shield",
    "开局T2递归分裂，经验翻倍但最大生命-25%，每次升级爆发震荡波并+8蓝盾",
);
pub const TAINTED_ASCETIC_NAME: Phrase = Phrase::new("Zen Ascetic", "里·通宵禅僧");
pub const TAINTED_ASCETIC_DESC: Phrase = Phrase::new(
    "+35% Damage; standing still 0.5s+ enters Zen mode and regens +3 Blue Shield/s",
    "伤害+35%，静止0.5秒进入通宵禅定：每秒+3蓝盾",
);
pub const TAINTED_OWL_NAME: Phrase = Phrase::new("Midnight Crawler", "里·深夜猎枭");
pub const TAINTED_OWL_DESC: Phrase = Phrase::new(
    "Starts T2 Pointer Bus & SudoSu, +30% Speed/+15% Dodge; Dash zaps 4 foes with lightning",
    "开局T2指针总线与超管宏，移速+30%/闪避+15%，冲刺释放高压雷链",
);
pub const TAINTED_STACK_NAME: Phrase = Phrase::new("Recursive Macro", "里·递归栈帧");
pub const TAINTED_STACK_DESC: Phrase = Phrase::new(
    "Starts T2 Event Loop & Kill-9; every cleared wave/room refills an empty Hotfix Macro slot",
    "开局T2事件循环与强杀宏，每波/每房结束空槽自动生成一枚热修复宏",
);
pub const TAINTED_VOID_NAME: Phrase = Phrase::new("Void Deref", "里·虚空解引用");
pub const TAINTED_VOID_DESC: Phrase = Phrase::new(
    "Starts Void Projector & T2 Memory Leak; Dash extends invuln and spawns stealth Steam cloud",
    "开局虚空投影仪与T2内存泄漏，冲刺延长无敌并生成隐身蒸汽云",
);

// Splash screen, redesigned Title menu & Career Records copy.
pub const SPLASH_SKIP: Phrase = Phrase::new("Space / Click to skip", "按空格或点击跳过");
pub const SPLASH_SKIP_PAD: Phrase = Phrase::new("A / Start to skip", "按 A 或 Start 跳过");
pub const QUICK_DEPLOY: Phrase = Phrase::new("Quick Deploy", "快速出击");
pub const NEW_LOADOUT: Phrase = Phrase::new("Select Hero & Gear", "选角与整备");
pub const START_GAME: Phrase = Phrase::new("Play", "开始游戏");
pub const CAREER_RECORDS: Phrase = Phrase::new("Career & Records", "档案与战绩");
pub const QUIT_GAME: Phrase = Phrase::new("Quit Game", "退出游戏");
pub const MODE_BADGE_MAIN: Phrase = Phrase::new("2.0", "主推");
pub const MODE_TOWER_SHORT: Phrase = Phrase::new("7F · 6-Ring", "箱庭 · 6环");
pub const MODE_CLASSIC_SHORT: Phrase = Phrase::new("20W · Arcade", "20波 · 爽局");
pub const MODE_BOSS_RUSH_SHORT: Phrase = Phrase::new("6 Bosses", "6连首领");
pub const CAREER_STAMPS: Phrase = Phrase::new("Career Stamps", "履历印章");
pub const STAMP_FLAWLESS: Phrase = Phrase::new("Clean", "无伤");
pub const STAMP_RUSH: Phrase = Phrase::new("Rush", "答辩");
pub const TOWER_BEST: Phrase = Phrase::new("Tower Best", "爬塔最高");
pub const BEST_WAVE_SHORT: Phrase = Phrase::new("Best Wave", "最高波次");
pub const ENDING_SEALS: Phrase = Phrase::new("Ending Seals", "终局印章");
pub const HERO_ROSTER_LOG: Phrase = Phrase::new("Hero Dossier", "角色战绩档案");
pub const TAINTED_AWAKENED: Phrase = Phrase::new("Dark Forms", "里世界觉醒");
pub const ENDING_TAKEOVER: Phrase = Phrase::new("5F Hostile Takeover", "5F 恶意收购");
pub const ENDING_DROP_DB: Phrase = Phrase::new("B2 Drop Prod DB", "B2 删库跑路");
pub const ENDING_VOID_LOOP: Phrase = Phrase::new("404 Infinite Loop", "404 无限轮回");
pub const ENDING_LOCKED: Phrase = Phrase::new("Unclaimed", "未达成");
pub const ENDING_CLAIMED: Phrase = Phrase::new("Cleared", "已达成");
pub const STAGE_DRAG_HINT: Phrase = Phrase::new(
    "Drag hero to spin · Click cast",
    "拖动旋转主角 · 点击角色互动",
);
pub const STAGE_DRAG_HINT_PAD: Phrase = Phrase::new(
    "Right Stick spin hero · D-Pad menu",
    "右摇杆旋转主角 · 方向键选单",
);
pub const TITLE_HINT_KB: Phrase = Phrase::new(
    "Arrows Move · Left/Right Mode · Enter Confirm · L Lang",
    "方向键选择 · 左右切模式 · Enter确认 · L切换语言",
);
pub const TITLE_HINT_PAD: Phrase = Phrase::new(
    "D-Pad Move · LB/RB Mode · A Confirm · X Records · Y Ach · View Lang",
    "方向键选单 · LB/RB模式 · A确认 · X战绩 · Y成就 · View语言",
);
pub const BANTER_HERO: Phrase = Phrase::new("Ready for tonight's P0!", "今晚的 P0 放马过来！");
pub const BANTER_BOSS_TOWER: Phrase =
    Phrase::new("Production DB awaits...", "生产库已就绪，来战。");
pub const BANTER_BOSS_CLASSIC: Phrase =
    Phrase::new("Survive 20 waves first.", "先熬过20波再说吧。");
pub const BANTER_HAKIMI: Phrase = Phrase::new("Hakimi bounces in!", "哈基米蹦着来了！");
pub const BANTER_MAO_DIE: Phrase = Phrase::new("Hiss... don't touch me.", "哈气……别碰橘猫。");
pub const BANTER_MILK_FROG: Phrase = Phrase::new("Hehehe... overtime!", "桀桀桀，该加班了！");
pub const BANTER_CAPYBARA: Phrase = Phrase::new("Zero panic. Just soak.", "情绪稳定，先泡个澡。");
pub const BANTER_MALOU: Phrase = Phrase::new("Clocking in on time!", "吗喽准点打卡报到！");
pub const BANTER_MAMBO: Phrase = Phrase::new("Drifting... flop!", "漂着漂着就拍下来！");
pub const ENGINE_FOOTER: Phrase = Phrase::new(
    concat!(
        "P0NIC v",
        env!("CARGO_PKG_VERSION_MAJOR"),
        ".",
        env!("CARGO_PKG_VERSION_MINOR"),
        " · mirui"
    ),
    concat!(
        "P0NIC v",
        env!("CARGO_PKG_VERSION_MAJOR"),
        ".",
        env!("CARGO_PKG_VERSION_MINOR"),
        " · mirui"
    ),
);

// Redesigned Shop UX, Safe Equipment Inspector & Deterministic Feedback copy.
pub const RING_MOVE_LEFT: Phrase = Phrase::new("< Left", "< 左移");
pub const RING_MOVE_RIGHT: Phrase = Phrase::new("Right >", "右移 >");
pub const RING_SWAP_BTN: Phrase = Phrase::new("Swap", "换位");
pub const RING_SWAP_ARMED: Phrase = Phrase::new("Pick Target...", "点目标格...");
pub const RING_WRAP_LOOP: Phrase = Phrase::new("-> #1", "-> #1");
pub const RING_UNLINKED: Phrase = Phrase::new("Idle", "未连");
pub const RING_INSPECT_EMPTY: Phrase = Phrase::new(
    "Select any weapon, plugin, or owned item to inspect & configure.",
    "点击任意武器、插件或已购道具即可查看详情、移位、硬合或安全出售。",
);
pub const RING_LINKS_PROGRESS: Phrase = Phrase::new("Links", "闭环链");
pub const RING_MODIFIED_BY: Phrase = Phrase::new("Buffed by", "生效插件");
pub const RING_NO_BUFFS: Phrase = Phrase::new(
    "No plugin buffs yet (move a plugin left of this weapon).",
    "暂无插件联动（将中间件移至本武器左侧即可生效）。",
);
pub const RING_TARGETS_PREFIX: Phrase = Phrase::new("Targets", "当前强化");
pub const RING_NO_TARGETS: Phrase =
    Phrase::new("No weapon on ring to buff!", "警告：6环上暂无武器可强化！");
pub const OFFER_AUTO_MERGE: Phrase = Phrase::new("Auto-Merge", "自动升星");
pub const OFFER_SET_COMPLETE: Phrase = Phrase::new("TRANSFORM!", "买即变身!");
pub const OFFER_SET_DUP: Phrase = Phrase::new("Owned", "同款");
pub const SET_NEUTRAL: Phrase = Phrase::new("Base", "通用");
pub const OFFER_CHARGE_UNIT: Phrase = Phrase::new("Charge", "充能");
pub const OWNED_ITEMS_LABEL: Phrase = Phrase::new("Gear", "已购道具");
pub const DEBT_TIER_CLEAN: Phrase = Phrase::new("<30% Clean Angel", "<30% 无伤天使房");
pub const DEBT_TIER_WARN: Phrase = Phrase::new("Crit+ · Foes+10%", "暴伤增幅 · 怪速+10%");
pub const DEBT_TIER_HOT: Phrase = Phrase::new("70%+ Black Market", "70%+ 黑市与审计");
pub const DEBT_TIER_MAX: Phrase = Phrase::new("100% OVERFLOW!", "100% 追债爆仓!");
pub const SHOP_PAD_HINT: Phrase = Phrase::new(
    "D-Pad Browse · A Buy/Select · Y Lock/Sell · LB/RB Move Ring · X Reroll/Cast",
    "方向键浏览 · A 买/选中 · Y 锁/售 · LB/RB 移槽 · X 刷/硬合",
);
pub const SHOP_KB_HINT: Phrase = Phrase::new(
    "1-4 Buy · Click Slot/Gear to Inspect · R Reroll · Enter Go",
    "1-4 购买 · 点击槽位/道具检视与移位 · R 刷新 · Enter 出发",
);
pub const LEVELUP_PAD_HINT: Phrase = Phrase::new(
    "D-Pad Pick · A Confirm · View Stats",
    "方向键选择 · A 确认升级 · View 属性",
);
pub const MAP_HINT_PAD: Phrase = Phrase::new("Press B or LT to close", "按 B 或 LT 关闭");
pub const XFORM_INSPECT_HINT_PAD: Phrase = Phrase::new(
    "Press [View] anytime to inspect combos",
    "按 [View] 随时查看已激活套装",
);
pub const CODEX_PAD_HINT: Phrase = Phrase::new(
    "A Inspect · Left/Right Page · LB/RB Tab · B Back",
    "A 检视详情 · 左右翻页 · LB/RB 切页签 · B 返回",
);
pub const CODEX_KB_HINT: Phrase = Phrase::new(
    "Arrows Tab/Page · Space Inspect · R/X Filter · Esc Back",
    "方向键 切页/翻页 · Space 检视 · R/X 筛选 · Esc 返回",
);
pub const ACH_PAD_HINT: Phrase = Phrase::new(
    "A Inspect · Left/Right Page · LB/RB Filter · B Back",
    "A 检视详情 · 左右翻页 · LB/RB 筛选 · B 返回",
);
pub const ACH_KB_HINT: Phrase = Phrase::new(
    "Left/Right Page · Q/E Filter · Space Inspect · Esc Back",
    "左右翻页 · Q/E 筛选 · Space 检视 · Esc 返回",
);

// Live acquisition / fusion toasts, elemental standing buffs & tactical clarity legends.
pub const TOAST_RING_FULL: Phrase = Phrase::new(
    "6-Ring Full! Sell or merge a slot in Shop first.",
    "6环已满！请先在商店出售或合成槽位。",
);
pub const REACT_COFFEE_SHOCK: Phrase =
    Phrase::new("Coffee+Shock -> 300% Chain!", "咖啡+电击 -> 300%连锁感电");
pub const REACT_ICED_AMERICANO: Phrase = Phrase::new(
    "Coffee+Cryo -> Iced Americano (+Spd/+AS)",
    "咖啡+液氮 -> 冰美式(+移速/+攻速)",
);
pub const REACT_BURNING_OIL: Phrase = Phrase::new(
    "Oil+Fire -> Burning Oil (3% HP/s)",
    "油污+火焰 -> 燃焰油池(3%血/秒)",
);
pub const REACT_STEAM_MIST: Phrase = Phrase::new(
    "Cryo+Fire -> Steam Cloud (+25% Dodge)",
    "液氮+火焰 -> 蒸汽云(+25%闪避)",
);
pub const REACT_CRYO_SHATTER: Phrase = Phrase::new(
    "Cryo+Crit -> 6 Piercing Shards!",
    "液氮+暴击 -> 6向穿透冰晶",
);
pub const BUFF_COFFEE: Phrase = Phrase::new("Coffee +12% AS", "咖啡 +12%攻速");
pub const BUFF_CRYO: Phrase = Phrase::new("Cryo +25% Spd", "液氮 +25%移速");
pub const BUFF_STEAM: Phrase = Phrase::new("Steam +25% Dodge", "蒸汽 +25%闪避");
pub const BUFF_AMERICANO: Phrase = Phrase::new("Iced Americano!", "冰美式 极速散热");
pub const CAMERA_3D_BONUS: Phrase = Phrase::new(
    "3D: +30% Range · +1 Pierce · 3x Stagger",
    "3D加成：+30%射程 · +1穿透 · 3倍首领破防",
);
pub const PEDESTAL_RING_FULL: Phrase = Phrase::new("6-Ring Full", "6环已满");

// Daily Tower Challenge & Career 10-Run History Log.
pub const DAILY_TOWER: Phrase = Phrase::new("Daily Tower", "每日冲塔");
pub const DAILY_CLEARED: Phrase = Phrase::new("CLEARED", "已通关");
pub const DAILY_UNCLAIMED: Phrase = Phrase::new("OPEN", "未完成");
pub const DAILY_SCORE: Phrase = Phrase::new("Score", "得分");
pub const DAILY_HUD_BADGE: Phrase = Phrase::new("DAILY", "每日");
pub const RECORDS_TAB_HEROES: Phrase = Phrase::new("Hero Dossier", "角色档案");
pub const RECORDS_TAB_HISTORY: Phrase = Phrase::new("Recent 10 Runs", "最近10局");
pub const RECORDS_HISTORY_EMPTY: Phrase = Phrase::new(
    "Complete any run to record your career log.",
    "完成任意一局后将自动记录战绩。",
);

// Refactored Zero-Jump Shop: Workbench cards, Fixed Inspector, and contextual hotkeys.
pub const SHOP_WORKBENCH_LABEL: Phrase = Phrase::new("Workbench", "工坊服务");
pub const WB_BOX_TITLE: Phrase = Phrase::new("Clearance Box", "清仓盲盒");
pub const WB_BOX_SUB: Phrase = Phrase::new("Random item, +15 per draw", "随机道具，每抽涨价 15");
pub const WB_BOX_DETAIL: Phrase = Phrase::new(
    "Draw a T1/T2 item for sets or synthesis. Each draw raises the price by 15 until the next wave or floor.",
    "随机抽取 1 件 T1/T2 道具凑套装或合成。每抽涨价 15 材料，下一波或下一层重置。",
);
pub const WB_DEBT_TITLE: Phrase = Phrase::new("Refactor Debt", "债务重构");
pub const WB_DEBT_SUB: Phrase = Phrase::new("Clear -20% Tech Debt", "花材料清除 -20% 技术债");
pub const WB_DEBT_NONE: Phrase = Phrase::new("0% Debt", "当前无债");
pub const WB_DEBT_DETAIL: Phrase = Phrase::new(
    "Pay coins to cut -20% Tech Debt, slowing foes and staying under <30% for flawless Angel Pantry rewards.",
    "花材料立即偿还 20% 技术债，降低敌人移速，并保持在 <30% 区间冲击无伤天使茶水间奖励。",
);
pub const WB_MERGE_TITLE: Phrase = Phrase::new("3->1 Synth", "3合1 合成");
pub const WB_MERGE_NEED: Phrase = Phrase::new("Need 3 T1/T2 items", "需 3 件 T1/T2 低阶道具");
pub const WB_MERGE_DETAIL: Phrase = Phrase::new(
    "Burns 3 lowest-tier items to forge a guaranteed T3/T4 rule-breaker matching your dominant 3-piece set.",
    "自动消耗背包中 3 件低阶道具，稳定合成你当前数量最多套装系的 T3/T4 破局道具。",
);
pub const WB_READY_TAG: Phrase = Phrase::new("READY", "可执行");
pub const WB_EXEC_BTN: Phrase = Phrase::new("Execute", "执行");
pub const SHOP_ITEMS_EMPTY_HINT: Phrase = Phrase::new(
    "Buy items to hover-inspect, sell for coins, or melt to cut Tech Debt.",
    "购买道具后在此悬停预览详情，支持出售换钱或拆解还债。",
);
pub const SHOP_SYNERGY_IDLE: Phrase = Phrase::new(
    "Place plugins beside weapons on the 6-Ring to trigger combos.",
    "将插件放在武器相邻槽位即可激活电路联动。",
);
pub const SHOP_INSPECT_IDLE_TITLE: Phrase = Phrase::new("Tactical Inspector", "战术检视台");
pub const SHOP_INSPECT_IDLE_DESC: Phrase = Phrase::new(
    "Hover or highlight any offer, 6-Ring slot, owned item, or Workbench service to preview exact outcomes.",
    "悬停或用方向键选中任意货架、6环槽位、已购道具或工坊服务，即可预览精确效果与快捷操作。",
);
pub const SHOP_DEBT_GUIDE_TITLE: Phrase = Phrase::new("Tech Debt Thresholds", "技术债阶段说明");
pub const SHOP_DEBT_GUIDE_DESC: Phrase = Phrase::new(
    "<30% Flawless Angel · 30%+ Crit+/Foes+10% · 70%+ Black Market · 100% Debt Collector!",
    "<30% 无伤天使房 · 30%+ 暴伤增幅/怪速+10% · 70%+ 黑市审计 · 100% 追债官降临！",
);
pub const SHOP_RING_EMPTY_DETAIL: Phrase = Phrase::new(
    "Open 6-Ring bay — buy a weapon/plugin to mount, or pick a filled slot and tap here to relocate.",
    "空槽位 — 购买武器或插件自动装配，或选中已有槽位后点击此处直接移入。",
);
pub const SHOP_TAB_MARKET: Phrase = Phrase::new("Market", "商店货架");
pub const SHOP_TAB_LOADOUT: Phrase = Phrase::new("Loadout", "构型编排");
pub const SHOP_BACK_MARKET: Phrase = Phrase::new("< Market", "< 返回货架");
pub const SHOP_TOWER_REST_BANNER: Phrase = Phrase::new(
    "Tower Rest — Switch to Loadout [Tab] to tune 6-Ring & gear, or press Enter to resume floor.",
    "爬塔商店休整 — 按 Tab 切至构型编排整理 6环与道具，或按 Enter 继续探索。",
);
pub const SHOP_BOSS_ROUTE_HINT: Phrase = Phrase::new(
    "Boss next wave. No route modifiers.",
    "下一波为固定首领战，不叠加路线效果。",
);
pub const SHOP_UNLINKED_ALERT: Phrase = Phrase::new("Unlinked!", "插件未联动!");
pub const SHOP_SET_IDLE_HINT: Phrase = Phrase::new(
    "Collect 3 matching set tags to trigger a 3D transformation.",
    "凑齐 3 件同系套装即可触发 3D 变身。",
);
pub const SHOP_BUILD_OK_LINK: Phrase = Phrase::new("Tune 6-Ring ->", "整理 6环 ->");
pub const FREE_PRICE: Phrase = Phrase::new("FREE", "免费");
pub const SHOP_HINT_OFFER_KB: Phrase = Phrase::new(
    "1-4/Space Buy · B Try · L Lock · R Reroll · Tab Loadout · Esc Exit",
    "1-4/Space 买 · B 试装 · L 锁 · R 刷 · Tab 构型 · Esc 退出",
);
pub const SHOP_HINT_OFFER_PAD: Phrase = Phrase::new(
    "A Buy · L3 Try · Y Lock · X Reroll · RB Loadout · B Exit",
    "A 买/挂账 · L3 试装 · Y 锁 · X 刷 · RB 构型 · B 退出",
);
pub const SHOP_HINT_RING_KB: Phrase = Phrase::new(
    "←/→ Slot · Q/E Shift · Space Swap · R Cast · L Sell · Esc Exit",
    "←/→ 选槽 · Q/E 移位 · Space 换 · R 硬合 · L 售 · Esc 退出",
);
pub const SHOP_HINT_RING_PAD: Phrase = Phrase::new(
    "D-Pad Slot · LB/RB Shift · A Swap · X Cast · Y Sell · B Market",
    "方向键选槽 · LB/RB 移 · A 换 · X 硬合 · Y 售 · B 货架",
);
pub const SHOP_HINT_ITEM_KB: Phrase = Phrase::new(
    "Arrows Grid · Q/E Page · R Melt · L Sell · Tab Market · Esc Exit",
    "方向键选道具 · Q/E 翻页 · R 拆解 · L 出售 · Tab 货架 · Esc 退出",
);
pub const SHOP_HINT_ITEM_PAD: Phrase = Phrase::new(
    "D-Pad Grid · LT/RT Page · X Melt · Y Sell · B Market",
    "方向键道具 · LT/RT 翻页 · X 拆解 · Y 售 · B 货架",
);
pub const SHOP_HINT_WB_KB: Phrase = Phrase::new(
    "←/→ Service · Space Execute · R Reroll · Tab Loadout · Esc Exit",
    "←/→ 选工坊服务 · Space 执行 · R 刷新 · Tab 构型 · Esc 退出",
);
pub const SHOP_HINT_WB_PAD: Phrase = Phrase::new(
    "D-Pad Service · A Execute · X Reroll · RB Loadout · B Exit",
    "方向键工坊 · A 执行 · X 刷新 · RB 构型 · B 退出",
);
// Destructible office prop surprise toasts (high-impact moments only).
pub const PROP_SURPRISE_JACKPOT: Phrase = Phrase::new("Petty cash jackpot!", "爆出私房钱!");
pub const PROP_SURPRISE_PEDESTAL: Phrase = Phrase::new("Hidden office gear!", "翻出隐藏装备!");
pub const PROP_SURPRISE_AMBUSH: Phrase = Phrase::new("Startled office critter!", "惊出摸鱼怪!");
pub const PROP_SURPRISE_AMBUSH_ELITE: Phrase =
    Phrase::new("Paid slacker ambush!", "惊出带薪精英怪!");

// v1.6 Settings tabs, clarity, haptics, touch layout, and quick-turn labels.
pub const SETTINGS_TAB_AUDIO: Phrase = Phrase::new("Audio & Display", "画面与音效");
pub const SETTINGS_TAB_COMBAT: Phrase = Phrase::new("Combat & Clarity", "战斗与可读");
pub const SETTINGS_TAB_CONTROLS: Phrase = Phrase::new("Controls & Touch", "操作与触屏");
pub const FRIENDLY_VFX_ALPHA: Phrase = Phrase::new("Friendly VFX", "友方特效透明");
pub const ENEMY_BULLET_CONTRAST: Phrase = Phrase::new("Enemy Shot Outline", "敌弹高对比框");
pub const HAPTICS: Phrase = Phrase::new("Haptics / Rumble", "微震动反馈");
pub const SUB_TOUCH_LAYOUT: Phrase = Phrase::new("Touch Layout", "触屏布局");
pub const SUB_KEYBINDS: Phrase = Phrase::new("Keybinds", "键盘改键");
pub const TOUCH_LEFT_HANDED: Phrase = Phrase::new("Left-Handed HUD", "左右手镜像");
pub const TOUCH_SCALE: Phrase = Phrase::new("Control Scale", "摇杆与按钮缩放");
pub const TOUCH_OPACITY: Phrase = Phrase::new("HUD Opacity", "触控透明度");
pub const TOUCH_STICK_MODE: Phrase = Phrase::new("Move Stick", "左摇杆模式");
pub const STICK_FLOATING: Phrase = Phrase::new("Floating", "浮动");
pub const STICK_FIXED: Phrase = Phrase::new("Fixed", "固定");
pub const RESET_TOUCH_DEFAULTS: Phrase = Phrase::new("Reset Touch Defaults", "恢复触屏默认");
pub const RESET_KEYBINDS: Phrase = Phrase::new("Reset Default Keys", "恢复默认按键");

// v1.6 Seeds, receipts, clipboard, 6-ring damage telemetry, and Office Rumors.
pub const SEED_LABEL: Phrase = Phrase::new("Seed", "种子");
pub const SEED_PINNED: Phrase = Phrase::new("Pinned Seed", "固定种子");
pub const SEED_CLEAR: Phrase = Phrase::new("Unpin", "取消固定");
pub const SEED_APPLY: Phrase = Phrase::new("Set", "应用");
pub const SEED_INVALID: Phrase = Phrase::new("Invalid seed", "种子无效");
pub const SEED_SHARED_TITLE: Phrase = Phrase::new("Shared Seed", "链接种子局");
pub const SEED_SHARED_PLAY: Phrase = Phrase::new("Play Seed", "启动种子局");
pub const COPY_RECEIPT: Phrase = Phrase::new("Copy Receipt", "复制战报");
pub const COPY_RECEIPT_SHORT: Phrase = Phrase::new("Copy", "复制战报");
pub const COPY_SEED: Phrase = Phrase::new("Copy Seed", "复制种子");
pub const COPIED_OK: Phrase = Phrase::new("Copied!", "已复制!");
pub const COPY_MODAL_TITLE: Phrase =
    Phrase::new("Run Receipt (Manual Copy)", "战报文本 (手动复制)");
pub const COPY_MODAL_CLOSE: Phrase = Phrase::new("Close", "关闭");
pub const RING_TELEMETRY_RUN: Phrase = Phrase::new("Run", "本局");
pub const RING_TELEMETRY_DPS: Phrase = Phrase::new("DPS", "秒伤");
pub const RING_TELEMETRY_OTHER: Phrase = Phrase::new("Other", "其他");
pub const RUMORS_TITLE: Phrase = Phrase::new("Office Rumor", "公司传闻");
pub const RUMORS_PROGRESS: Phrase = Phrase::new("Rumors", "已破译传闻");
pub const RUMORS_ALL_SOLVED: Phrase = Phrase::new(
    "All 12 office secrets uncovered!",
    "12 条公司传闻已全部破译!",
);
pub const RING_FIRST_MW_GUIDE: Phrase = Phrase::new(
    "Order matters: plugins boost the next clockwise weapon — drag or tap < > to swap free.",
    "顺序决定传递：中间件会强化顺时针下一把武器，拖拽或点 < > 免费换位",
);
pub const RING_GUIDE_NEW: Phrase = Phrase::new("NEW", "NEW");
pub const KEYBIND_PRESS_KEY: Phrase = Phrase::new("Press...", "请按键...");

// v1.7 Polish: Combo Heat, Roulette Penalty, Daily Mutators, Hidden Floor hints,
// Shop Debt lock / weapon tags, Tainted lock hints, Pause/Settings confirm, Fullscreen & Save I/O.
pub const COMBO_HOTFIX: Phrase = Phrase::new("HOTFIX", "热修");
pub const COMBO_ROLLBACK: Phrase = Phrase::new("ROLLBACK", "回滚");
pub const COMBO_FORCE_PUSH: Phrase = Phrase::new("FORCE PUSH", "强推");
pub const COMBO_P0: Phrase = Phrase::new("P0!", "P0!");

pub const ROULETTE_PENALTY_BADGE: Phrase = Phrase::new("PIP WARN", "绩效警告");
pub const ROULETTE_PENALTY_TITLE: Phrase =
    Phrase::new("PIP Review: +10G / +12% Debt", "绩效约谈: +10金 / +12%债");
pub const ROULETTE_PENALTY_DESC: Phrase = Phrase::new(
    "Roulette backfired · overtime penalty",
    "轮盘翻车 · 加班罚单已入账",
);

pub const MUTATOR_HIGH_LEVERAGE: Phrase = Phrase::new("High Leverage", "高杠杆");
pub const MUTATOR_MIDDLEWARE_SURGE: Phrase = Phrase::new("Plugin Surge", "插件热潮");
pub const MUTATOR_SPRINT_CADENCE: Phrase = Phrase::new("Sprint Pace", "冲刺节奏");

pub const HINT_5F_READY: Phrase = Phrase::new("5F READY", "5F就绪");
pub const HINT_404_PRIMED: Phrase = Phrase::new("404 SIGNAL", "404信号");
pub const HINT_B2_PRIMED: Phrase = Phrase::new("B2 SIGNAL", "B2信号");

pub const WB_DEBT_FRESH_LOCK: Phrase = Phrase::new("Clear 1 wave first", "新借债需过一关");
pub const WB_DEBT_FRESH_SHORT: Phrase = Phrase::new("Fresh lock", "新债锁定");
pub const WB_DEBT_LIMIT: Phrase = Phrase::new("Shop limit (2/2)", "本店已达上限");
pub const WB_DEBT_LIMIT_SHORT: Phrase = Phrase::new("Max 2/2", "本轮上限");
pub const WEAPON_MELEE_TAG: Phrase = Phrase::new("Melee", "近战");
pub const WEAPON_RANGED_TAG: Phrase = Phrase::new("Ranged", "远程");

pub const TAINTED_LOCKED_SHORT: Phrase = Phrase::new("Win/Secret", "通关/密室解锁");

pub const CONFIRM_ABANDON: Phrase = Phrase::new("Confirm?", "确认放弃?");
pub const CONFIRM_RESET: Phrase = Phrase::new("Confirm Reset?", "再次点击确认重置");
pub const FULLSCREEN: Phrase = Phrase::new("Display Mode", "全屏显示");
pub const FULLSCREEN_ON: Phrase = Phrase::new("Fullscreen", "全屏");
pub const FULLSCREEN_OFF: Phrase = Phrase::new("Windowed", "窗口");

pub const SETTINGS_TAB_SAVE: Phrase = Phrase::new("Save", "存档");
pub const SAVE_EXPORT: Phrase = Phrase::new("Export Backup", "导出存档码");
pub const SAVE_EXPORT_BTN: Phrase = Phrase::new("Export", "导出");
pub const SAVE_IMPORT_BTN: Phrase = Phrase::new("Import", "导入");
pub const SAVE_CODE_LABEL: Phrase = Phrase::new("Transfer Code", "存档代码");
pub const SAVE_IDLE_HINT: Phrase = Phrase::new(
    "Export to copy backup code, or paste code to restore.",
    "点击导出生成备份码，或粘贴存档码一键恢复进度。",
);
pub const SAVE_EXPORTED_OK: Phrase =
    Phrase::new("Save code exported & copied!", "存档码已导出并复制!");
pub const SAVE_IMPORTED_OK: Phrase = Phrase::new("Save imported!", "存档导入成功!");
pub const SAVE_ERR_FORMAT: Phrase = Phrase::new("Invalid save code format.", "存档码格式无效。");
pub const SAVE_ERR_CHECKSUM: Phrase = Phrase::new(
    "Checksum mismatch - save kept intact.",
    "校验失败，原存档未受影响。",
);
pub const SAVE_ERR_VERSION: Phrase = Phrase::new("Unsupported save version.", "不支持的存档版本。");
pub const SAVE_ERR_DECODE: Phrase = Phrase::new(
    "Corrupted save data - restore aborted.",
    "存档解析失败，已保留原存档。",
);

pub const UPGRADE_MIDDLEWARE_TAG: Phrase = Phrase::new("Ring Plugin", "6环插件");
pub const AUDIT_INCOMING: Phrase = Phrase::new("Audit", "审计");
pub const AUDIT_STANDBY: Phrase = Phrase::new("Audit!", "审计待命");

// v1.8 Soul & Virality: Receipt PNG, Staging Sandbox, KPI Heat Protocols,
// True Endless Overtime, 6-Ring Archetypes & Records v16.
pub const RECEIPT_PNG: Phrase = Phrase::new("Receipt PNG", "保存小票");
pub const RECEIPT_PNG_SAVED: Phrase = Phrase::new("PNG Saved", "已保存小票");
pub const RECEIPT_PNG_SHARED: Phrase = Phrase::new("PNG Shared", "已分享小票");
pub const RECEIPT_PNG_FAILED: Phrase = Phrase::new("Export Failed", "保存失败");

pub const SANDBOX_ENTRY: Phrase = Phrase::new("Sandbox", "靶场试配");

pub const KPI_PROTOCOL: Phrase = Phrase::new("KPI Protocol", "KPI协议");
pub const KPI_HEAT: Phrase = Phrase::new("Heat", "热");
pub const KPI_CLEAR: Phrase = Phrase::new("Clear", "清空");
pub const KPI_IDLE_HINT: Phrase = Phrase::new(
    "Toggle modifiers for higher score multiplier (up to 240%)",
    "勾选词条叠加更高积分倍率（最高240%）",
);

pub const ENDLESS_CONTINUE: Phrase = Phrase::new("Endless", "继续无尽加班");
pub const ENDLESS_CONTINUE_SHORT: Phrase = Phrase::new("Endless", "无尽加班");
pub const RING_ARCHETYPE_LABEL: Phrase = Phrase::new("Build", "流派");

pub const RECORDS_ENDLESS_SECTION: Phrase = Phrase::new("Endless & Heat Records", "无尽与热度记录");
pub const RECORDS_BEST_LAP: Phrase = Phrase::new("Best Endless Lap", "无尽最高周目");
pub const RECORDS_ENDLESS_FLOORS: Phrase = Phrase::new("Endless Floors", "无尽通关层数");
pub const RECORDS_PEAK_HEAT: Phrase = Phrase::new("Peak KPI Heat", "最高协议热度");
pub const RECORDS_PEAK_DPS: Phrase = Phrase::new("Peak DPS", "巅峰秒伤");
