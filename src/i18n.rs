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
pub const APP_TITLE: Phrase = Phrase::new("POTATO BRO", "土豆兄弟");
pub const TAGLINE: Phrase = Phrase::new("Arena Survivor", "竞技场生存");
pub const START: Phrase = Phrase::new("Start", "开始");
pub const CONFIRM: Phrase = Phrase::new("Confirm", "确认");
pub const BACK: Phrase = Phrase::new("Back", "返回");
pub const RESUME: Phrase = Phrase::new("Resume", "继续");
pub const PAUSE: Phrase = Phrase::new("Pause", "暂停");
pub const ABANDON: Phrase = Phrase::new("Abandon", "退出");
pub const RESTART: Phrase = Phrase::new("Restart", "重新开始");
pub const TO_TITLE: Phrase = Phrase::new("Back to Title", "返回标题");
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
pub const THIRD_PERSON: Phrase = Phrase::new("Third-person", "第三人称");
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
