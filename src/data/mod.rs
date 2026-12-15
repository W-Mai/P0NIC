//! Static content tables. Pure Rust apart from mirui's `Fixed` number type,
//! zero heap.
//!
//! Every identifier is a fieldless enum whose discriminant indexes a parallel
//! `const`/`static` table. `Text` is a bilingual `(english, chinese)` pair; the
//! chinese strings only use glyphs present in the pre-baked UI font atlas.

#![deny(clippy::float_arithmetic)]

mod character;
mod enemy;
mod item;
mod look;
mod meta;
mod middleware;
mod roster;
mod spell;
mod wave;
mod weapon;

pub use character::{CharacterDef, CharacterId, Trait, Unlock};
pub use enemy::{ClockPattern, EnemyBehavior, EnemyDef, EnemyId};
pub use item::{EffectSpec, ItemDef, ItemEffect, ItemId, RETIRED_ITEMS};
pub use look::{Accessory, CharacterLook, EnemyLook, Hat, Palette, WeaponLook};
pub use meta::{
    ACH_COUNT, ACHIEVEMENTS, AchCond, AchReward, AchievementDef, RunStat, UnlockRule, char_unlock,
    item_unlock, weapon_unlock,
};
pub use middleware::{
    ACTIVE_ARTIFACTS, ActiveArtifactDef, ActiveArtifactId, HOTFIX_MACROS, HotfixMacroDef,
    HotfixMacroId, ItemPool, MIDDLEWARES, MiddlewareDef, MiddlewareId, MiddlewareScope, TRANSFORMS,
    TransformDef, TransformTag, item_pool, item_transform_tag, weapon_transform_tag,
};
pub use roster::{
    ROSTER_BOSS_COUNT, ROSTER_BOSSES, ROSTER_CHAR_COUNT, ROSTER_CHARS, ROSTER_MOB_COUNT,
    ROSTER_MOBS, RosterCharDef, RosterEnemyDef,
};
pub use spell::{MoveKind, SkyKind, boss_card};
pub use spell::{SPELL_CARD_COUNT, SPELL_CARDS, SpellCard};
pub(crate) use spell::{audit_card, monolith_card, nasdaq_card, void404_card};
pub use wave::{WAVES, WaveDef};
pub use weapon::{WeaponDef, WeaponId, WeaponKind, WeaponTag};

/// Bilingual copy: `(english, chinese)`.
pub type Text = (&'static str, &'static str);

/// Number of tracked stats; indexes every `[i32; STAT_COUNT]` array.
pub const STAT_COUNT: usize = 15;
/// Total waves in a run.
pub const WAVE_COUNT: u32 = 20;

/// A character attribute. Discriminant order matches `STAT_META`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Stat {
    MaxHp,
    HpRegen,
    LifeSteal,
    Damage,
    MeleeDamage,
    RangedDamage,
    AttackSpeed,
    CritChance,
    Armor,
    Dodge,
    Speed,
    Luck,
    Harvest,
    Range,
    Explosion,
}

impl Stat {
    pub const COUNT: usize = STAT_COUNT;
    pub const ALL: [Self; STAT_COUNT] = [
        Stat::MaxHp,
        Stat::HpRegen,
        Stat::LifeSteal,
        Stat::Damage,
        Stat::MeleeDamage,
        Stat::RangedDamage,
        Stat::AttackSpeed,
        Stat::CritChance,
        Stat::Armor,
        Stat::Dodge,
        Stat::Speed,
        Stat::Luck,
        Stat::Harvest,
        Stat::Range,
        Stat::Explosion,
    ];

    pub fn meta(self) -> &'static StatMeta {
        &STAT_META[self as usize]
    }

    /// Alias for `meta`, matching the `def()` convention of the content IDs.
    pub fn def(self) -> &'static StatMeta {
        self.meta()
    }
}

/// Display + clamping metadata for one stat.
pub struct StatMeta {
    pub id: Stat,
    pub name: Text,
    pub desc: Text,
    pub percent: bool,
    pub base: i32,
    pub min: i32,
    pub max: i32,
}

pub static STAT_META: [StatMeta; STAT_COUNT] = [
    StatMeta {
        id: Stat::MaxHp,
        name: ("Max HP", "最大生命"),
        desc: ("Maximum health.", "最大生命。"),
        percent: false,
        base: 20,
        min: 1,
        max: 999,
    },
    StatMeta {
        id: Stat::HpRegen,
        name: ("HP Regen", "生命回复"),
        desc: (
            "Regenerates 0.2 HP per point each second.",
            "每点每秒回复 0.2 生命。",
        ),
        percent: false,
        base: 0,
        min: 0,
        max: 50,
    },
    StatMeta {
        id: Stat::LifeSteal,
        name: ("Life Steal", "生命偷取"),
        desc: (
            "Chance to heal 1 HP on each hit.",
            "命中时几率回复 1 点生命。",
        ),
        percent: true,
        base: 0,
        min: 0,
        max: 100,
    },
    StatMeta {
        id: Stat::Damage,
        name: ("Damage", "伤害"),
        desc: ("Increases all damage dealt.", "提升全部伤害。"),
        percent: true,
        base: 0,
        min: -50,
        max: 500,
    },
    StatMeta {
        id: Stat::MeleeDamage,
        name: ("Melee Damage", "近战伤害"),
        desc: ("Increases melee damage.", "提升近战伤害。"),
        percent: true,
        base: 0,
        min: -50,
        max: 500,
    },
    StatMeta {
        id: Stat::RangedDamage,
        name: ("Ranged Damage", "远程伤害"),
        desc: ("Increases ranged damage.", "提升远程伤害。"),
        percent: true,
        base: 0,
        min: -50,
        max: 500,
    },
    StatMeta {
        id: Stat::AttackSpeed,
        name: ("Attack Speed", "攻击速度"),
        desc: ("Weapons attack faster.", "攻击更快。"),
        percent: true,
        base: 0,
        min: -50,
        max: 300,
    },
    StatMeta {
        id: Stat::CritChance,
        name: ("Crit Chance", "暴击率"),
        desc: ("Chance to deal a critical hit.", "暴击几率。"),
        percent: true,
        base: 0,
        min: 0,
        max: 100,
    },
    StatMeta {
        id: Stat::Armor,
        name: ("Armor", "护甲"),
        desc: ("Reduces damage taken.", "降低受到的伤害。"),
        percent: false,
        base: 0,
        min: -30,
        max: 100,
    },
    StatMeta {
        id: Stat::Dodge,
        name: ("Dodge", "闪避"),
        desc: ("Chance to avoid a hit entirely.", "几率完全躲避一次攻击。"),
        percent: true,
        base: 0,
        min: 0,
        max: 60,
    },
    StatMeta {
        id: Stat::Speed,
        name: ("Speed", "移动速度"),
        desc: ("Moves faster.", "移动更快。"),
        percent: true,
        base: 0,
        min: -50,
        max: 200,
    },
    StatMeta {
        id: Stat::Luck,
        name: ("Luck", "运气"),
        desc: ("Better drops and shop tiers.", "提升掉落与品级。"),
        percent: true,
        base: 0,
        min: 0,
        max: 500,
    },
    StatMeta {
        id: Stat::Harvest,
        name: ("Harvest", "收获"),
        desc: ("Bonus materials at wave end.", "每波额外材料。"),
        percent: false,
        base: 0,
        min: 0,
        max: 200,
    },
    StatMeta {
        id: Stat::Range,
        name: ("Range", "范围"),
        desc: ("Pickup and attack reach.", "提升拾取与攻击范围。"),
        percent: false,
        base: 0,
        min: 0,
        max: 400,
    },
    StatMeta {
        id: Stat::Explosion,
        name: ("Explosion", "爆炸"),
        desc: ("Larger explosion radius.", "爆炸范围更大。"),
        percent: true,
        base: 0,
        min: 0,
        max: 300,
    },
];
