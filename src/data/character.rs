//! Playable characters: initial stats, starter weapon pool, trait, unlock gate.

use super::look::CharacterLook;
use super::weapon::WeaponId;
use super::{STAT_COUNT, Stat, Text};

/// Build a stat-modifier array from `(stat, value)` pairs at compile time.
const fn stats(mods: &[(Stat, i32)]) -> [i32; STAT_COUNT] {
    let mut a = [0i32; STAT_COUNT];
    let mut i = 0;
    while i < mods.len() {
        a[mods[i].0 as usize] = mods[i].1;
        i += 1;
    }
    a
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CharacterId {
    Allrounder,
    Warrior,
    Mage,
    Ranger,
    Tank,
    Assassin,
    Guardian,
    Healer,
    Engineer,
    Hunter,
}

impl CharacterId {
    pub const COUNT: usize = 10;
    pub const ALL: [Self; 10] = [
        CharacterId::Allrounder,
        CharacterId::Warrior,
        CharacterId::Mage,
        CharacterId::Ranger,
        CharacterId::Tank,
        CharacterId::Assassin,
        CharacterId::Guardian,
        CharacterId::Healer,
        CharacterId::Engineer,
        CharacterId::Hunter,
    ];

    pub fn def(self) -> &'static CharacterDef {
        &CHARACTERS[self as usize]
    }
}

/// A character's signature passive, applied as extra stat bonuses.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Trait {
    Balanced,
    Berserk,
    Arcane,
    Sniper,
    Tough,
    Swift,
    Guardian,
    Regenerate,
    Scavenger,
    Lucky,
}

impl Trait {
    /// Stat bonuses granted by the trait, added on top of the character array.
    pub const fn bonus(self) -> [i32; STAT_COUNT] {
        let mut b = [0i32; STAT_COUNT];
        match self {
            Trait::Balanced => {
                b[Stat::MaxHp as usize] = 3;
            }
            Trait::Berserk => {
                b[Stat::Damage as usize] = 15;
                b[Stat::Armor as usize] = -2;
            }
            Trait::Arcane => {
                b[Stat::RangedDamage as usize] = 20;
                b[Stat::Explosion as usize] = 10;
            }
            Trait::Sniper => {
                b[Stat::Range as usize] = 30;
                b[Stat::RangedDamage as usize] = 15;
            }
            Trait::Tough => {
                b[Stat::Armor as usize] = 4;
                b[Stat::MaxHp as usize] = 8;
            }
            Trait::Swift => {
                b[Stat::Speed as usize] = 20;
                b[Stat::CritChance as usize] = 10;
            }
            Trait::Guardian => {
                b[Stat::MaxHp as usize] = 8;
                b[Stat::Armor as usize] = 3;
                b[Stat::HpRegen as usize] = 3;
            }
            Trait::Regenerate => {
                b[Stat::HpRegen as usize] = 4;
                b[Stat::LifeSteal as usize] = 5;
            }
            Trait::Scavenger => {
                b[Stat::Harvest as usize] = 10;
                b[Stat::Luck as usize] = 15;
            }
            Trait::Lucky => {
                b[Stat::Luck as usize] = 25;
                b[Stat::Harvest as usize] = 10;
            }
        }
        b
    }

    pub fn name(self) -> Text {
        match self {
            Trait::Balanced => ("Balanced", "全能"),
            Trait::Berserk => ("Berserk", "狂战"),
            Trait::Arcane => ("Arcane", "奥术"),
            Trait::Sniper => ("Sniper", "狙击"),
            Trait::Tough => ("Tough", "坚韧"),
            Trait::Swift => ("Swift", "迅捷"),
            Trait::Guardian => ("Guardian", "守护"),
            Trait::Regenerate => ("Regenerate", "再生"),
            Trait::Scavenger => ("Scavenger", "拾荒"),
            Trait::Lucky => ("Lucky", "运气"),
        }
    }
}

/// How a character becomes available.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unlock {
    Always,
    ReachWave(u32),
    TotalKills(u32),
}

pub struct CharacterDef {
    pub id: CharacterId,
    pub name: Text,
    pub desc: Text,
    pub stats: [i32; STAT_COUNT],
    pub start_weapons: &'static [WeaponId],
    pub trait_id: Trait,
    pub unlock: Unlock,
    pub look: CharacterLook,
}

pub static CHARACTERS: [CharacterDef; CharacterId::COUNT] = [
    CharacterDef {
        id: CharacterId::Allrounder,
        name: ("Allrounder", "全能者"),
        desc: (
            "A balanced starter with no weakness.",
            "全能新手，没有短板。",
        ),
        stats: stats(&[(Stat::MaxHp, 5), (Stat::Damage, 5), (Stat::Speed, 5)]),
        start_weapons: &[
            WeaponId::ShortClub,
            WeaponId::ShortArrow,
            WeaponId::Missile,
            WeaponId::Sweep,
        ],
        trait_id: Trait::Balanced,
        unlock: Unlock::Always,
        look: CharacterLook::Squire,
    },
    CharacterDef {
        id: CharacterId::Warrior,
        name: ("Warrior", "战士"),
        desc: (
            "Strong melee, high damage, low armor.",
            "近战好手，伤害高，护甲低。",
        ),
        stats: stats(&[(Stat::MaxHp, 8), (Stat::MeleeDamage, 15), (Stat::Speed, -5)]),
        start_weapons: &[
            WeaponId::ShortClub,
            WeaponId::HeavyClub,
            WeaponId::Sweep,
            WeaponId::Thrust,
        ],
        trait_id: Trait::Berserk,
        unlock: Unlock::Always,
        look: CharacterLook::Brute,
    },
    CharacterDef {
        id: CharacterId::Mage,
        name: ("Mage", "法师"),
        desc: ("High ranged damage, fragile.", "远程伤害高，生命低。"),
        stats: stats(&[
            (Stat::MaxHp, -3),
            (Stat::RangedDamage, 10),
            (Stat::AttackSpeed, 5),
        ]),
        start_weapons: &[
            WeaponId::LightOrb,
            WeaponId::Fireball,
            WeaponId::IceShard,
            WeaponId::SparkOrb,
        ],
        trait_id: Trait::Arcane,
        unlock: Unlock::Always,
        look: CharacterLook::Mage,
    },
    CharacterDef {
        id: CharacterId::Ranger,
        name: ("Ranger", "游侠"),
        desc: ("Ranged specialist with long reach.", "远程好手，射程远。"),
        stats: stats(&[
            (Stat::RangedDamage, 10),
            (Stat::Speed, 5),
            (Stat::MaxHp, -2),
        ]),
        start_weapons: &[
            WeaponId::ShortArrow,
            WeaponId::LongArrow,
            WeaponId::MultiArrow,
            WeaponId::Missile,
        ],
        trait_id: Trait::Sniper,
        unlock: Unlock::Always,
        look: CharacterLook::Ranger,
    },
    CharacterDef {
        id: CharacterId::Tank,
        name: ("Bulwark", "重装"),
        desc: ("High health and armor, slow.", "生命与护甲高，移动慢。"),
        stats: stats(&[
            (Stat::MaxHp, 15),
            (Stat::Armor, 3),
            (Stat::Speed, -15),
            (Stat::Damage, -5),
        ]),
        start_weapons: &[WeaponId::HeavyClub, WeaponId::StoneClub, WeaponId::Sweep],
        trait_id: Trait::Tough,
        unlock: Unlock::ReachWave(3),
        look: CharacterLook::Bulwark,
    },
    CharacterDef {
        id: CharacterId::Assassin,
        name: ("Shadow", "刺客"),
        desc: ("Fast, high crit, fragile.", "移动快，暴击高，生命低。"),
        stats: stats(&[
            (Stat::CritChance, 10),
            (Stat::MeleeDamage, 15),
            (Stat::MaxHp, -5),
        ]),
        start_weapons: &[WeaponId::FastClub, WeaponId::Combo, WeaponId::Thrust],
        trait_id: Trait::Swift,
        unlock: Unlock::ReachWave(5),
        look: CharacterLook::Shadow,
    },
    CharacterDef {
        id: CharacterId::Guardian,
        name: ("Warden", "守护者"),
        desc: ("Durable with steady recovery.", "生命与护甲高，能回复。"),
        stats: stats(&[(Stat::MaxHp, 10), (Stat::Armor, 2), (Stat::HpRegen, 2)]),
        start_weapons: &[WeaponId::StoneClub, WeaponId::HeavyClub, WeaponId::Sweep],
        trait_id: Trait::Guardian,
        unlock: Unlock::ReachWave(7),
        look: CharacterLook::Warden,
    },
    CharacterDef {
        id: CharacterId::Healer,
        name: ("Medic", "治疗者"),
        desc: (
            "Constant recovery and life steal.",
            "持续回复生命，命中偷取生命。",
        ),
        stats: stats(&[(Stat::HpRegen, 3), (Stat::MaxHp, 5), (Stat::LifeSteal, 5)]),
        start_weapons: &[
            WeaponId::ShortClub,
            WeaponId::ShortArrow,
            WeaponId::LightOrb,
        ],
        trait_id: Trait::Regenerate,
        unlock: Unlock::TotalKills(150),
        look: CharacterLook::Medic,
    },
    CharacterDef {
        id: CharacterId::Engineer,
        name: ("Tinker", "工程师"),
        desc: ("High harvest and luck.", "收获与运气高。"),
        stats: stats(&[
            (Stat::Harvest, 8),
            (Stat::Luck, 10),
            (Stat::RangedDamage, 5),
        ]),
        start_weapons: &[WeaponId::Missile, WeaponId::BurstShell, WeaponId::SparkOrb],
        trait_id: Trait::Scavenger,
        unlock: Unlock::TotalKills(300),
        look: CharacterLook::Tinker,
    },
    CharacterDef {
        id: CharacterId::Hunter,
        name: ("Stalker", "猎人"),
        desc: ("Lucky, fast, high crit.", "运气高，移动快，暴击高。"),
        stats: stats(&[(Stat::Luck, 15), (Stat::Speed, 10), (Stat::CritChance, 5)]),
        start_weapons: &[
            WeaponId::LongArrow,
            WeaponId::MultiArrow,
            WeaponId::Missile,
            WeaponId::ShortArrow,
        ],
        trait_id: Trait::Lucky,
        unlock: Unlock::ReachWave(10),
        look: CharacterLook::Stalker,
    },
];
