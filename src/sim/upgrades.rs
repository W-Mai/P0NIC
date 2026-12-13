//! Level-up choices: stat boosts or a new weapon, four at a time.

use mirui::types::Fixed;

use super::{Phase, Sim};
use crate::data::{STAT_COUNT, Stat, WeaponId};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpgradeKind {
    Stat(Stat),
    Weapon(WeaponId, u8),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UpgradeChoice {
    pub kind: UpgradeKind,
    pub tier: u8,
    pub delta: i32,
}

/// Stat gain for an upgrade of the given tier.
pub fn stat_delta(stat: Stat, tier: u8) -> i32 {
    let base = match stat {
        Stat::MaxHp => 4,
        Stat::HpRegen => 1,
        Stat::LifeSteal => 2,
        Stat::Damage => 4,
        Stat::MeleeDamage => 5,
        Stat::RangedDamage => 5,
        Stat::AttackSpeed => 4,
        Stat::CritChance => 2,
        Stat::Armor => 1,
        Stat::Dodge => 2,
        Stat::Speed => 4,
        Stat::Luck => 6,
        Stat::Harvest => 3,
        Stat::Range => 12,
        Stat::Explosion => 6,
    };
    base * tier as i32
}

impl Sim {
    pub(crate) fn gen_choices(&mut self) {
        self.choices.clear();
        for _ in 0..4 {
            let c = self.roll_upgrade();
            self.choices.push(c);
        }
    }

    fn roll_upgrade(&mut self) -> UpgradeChoice {
        let full = self.ring_used() >= super::MAX_WEAPONS;
        if !full && self.rng.chance(Fixed::from_ratio(7, 20)) {
            let id = if self.wave < 6 {
                WeaponId::ALL[self.rng.below(24) as usize]
            } else {
                self.meta_pick_weapon()
            };
            let tier = self.roll_tier();
            UpgradeChoice {
                kind: UpgradeKind::Weapon(id, tier),
                tier,
                delta: 0,
            }
        } else {
            let idx = self.rng.below(STAT_COUNT as u32) as usize;
            let stat = Stat::ALL[idx];
            let tier = self.roll_tier();
            let delta = stat_delta(stat, tier);
            UpgradeChoice {
                kind: UpgradeKind::Stat(stat),
                tier,
                delta,
            }
        }
    }

    pub fn choose_upgrade(&mut self, index: usize) -> bool {
        if self.phase != Phase::LevelUp || index >= self.choices.len() {
            return false;
        }
        let c = self.choices[index];
        match c.kind {
            UpgradeKind::Stat(s) => {
                self.upgrade_bonus[s as usize] += c.delta;
                self.recompute_stats();
            }
            UpgradeKind::Weapon(id, tier) => {
                if !self.grant_weapon(id, tier) {
                    return false;
                }
            }
        }
        self.feats.upgraded = true;
        self.finish_upgrade();
        true
    }

    /// Decline just this roll. Pending levels still receive their own choices.
    pub fn skip_upgrade(&mut self) -> bool {
        if self.phase != Phase::LevelUp || self.pending_levelups == 0 {
            return false;
        }
        self.finish_upgrade();
        true
    }

    fn finish_upgrade(&mut self) {
        self.pending_levelups = self.pending_levelups.saturating_sub(1);
        if self.pending_levelups > 0 {
            self.gen_choices();
        } else if self.tower.active {
            self.phase = Phase::Arena;
        } else {
            self.enter_shop();
        }
    }
}
