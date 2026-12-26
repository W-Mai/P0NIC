//! Level-up choices: stat boosts, weapons (or full-ring merges), and middlewares, four at a time.

use mirui::types::Fixed;

use super::{MAX_WEAPONS, Phase, Sim};
use crate::data::{MiddlewareId, STAT_COUNT, Stat, WeaponId};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpgradeKind {
    Stat(Stat),
    Weapon(WeaponId, u8),
    Middleware(MiddlewareId, u8),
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
    fn choice_conflicts(&self, candidate: UpgradeKind) -> bool {
        self.choices
            .iter()
            .any(|existing| match (existing.kind, candidate) {
                (UpgradeKind::Stat(a), UpgradeKind::Stat(b)) => a == b,
                (UpgradeKind::Weapon(a, _), UpgradeKind::Weapon(b, _)) => a == b,
                (UpgradeKind::Middleware(a, _), UpgradeKind::Middleware(b, _)) => a == b,
                _ => false,
            })
    }

    pub(crate) fn gen_choices(&mut self) {
        self.choices.clear();
        for _ in 0..4 {
            let mut picked = None;
            for _ in 0..24 {
                let c = self.roll_upgrade();
                if !self.choice_conflicts(c.kind) {
                    picked = Some(c);
                    break;
                }
            }
            let choice = picked.unwrap_or_else(|| {
                let start = self.rng.below(STAT_COUNT as u32) as usize;
                let mut stat = Stat::ALL[start];
                for step in 0..STAT_COUNT {
                    let s = Stat::ALL[(start + step) % STAT_COUNT];
                    if !self.choice_conflicts(UpgradeKind::Stat(s)) {
                        stat = s;
                        break;
                    }
                }
                let tier = self.roll_tier();
                UpgradeChoice {
                    kind: UpgradeKind::Stat(stat),
                    tier,
                    delta: stat_delta(stat, tier),
                }
            });
            self.choices.push(choice);
        }
    }

    fn roll_upgrade(&mut self) -> UpgradeChoice {
        let full = self.ring_used() >= MAX_WEAPONS;
        let mw_unlocked = self.tower.active || self.wave >= 2;

        let mut merge_weapons = [(WeaponId::ShortClub, 1u8); MAX_WEAPONS];
        let mut merge_weapon_n = 0usize;
        if full {
            for w in &self.weapons {
                if w.tier < 4
                    && merge_weapon_n < MAX_WEAPONS
                    && !merge_weapons[..merge_weapon_n]
                        .iter()
                        .any(|&(id, t)| id == w.def && t == w.tier)
                {
                    merge_weapons[merge_weapon_n] = (w.def, w.tier);
                    merge_weapon_n += 1;
                }
            }
        }

        let mut merge_mws = [(MiddlewareId::ALL[0], 1u8); MAX_WEAPONS];
        let mut merge_mw_n = 0usize;
        if full && mw_unlocked {
            for m in self.middlewares.iter().flatten() {
                if m.tier < 4
                    && merge_mw_n < MAX_WEAPONS
                    && !merge_mws[..merge_mw_n]
                        .iter()
                        .any(|&(id, t)| id == m.id && t == m.tier)
                {
                    merge_mws[merge_mw_n] = (m.id, m.tier);
                    merge_mw_n += 1;
                }
            }
        }

        let can_offer_mw = mw_unlocked && (!full || merge_mw_n > 0);
        let can_offer_weapon = !full || merge_weapon_n > 0;
        let mw_pct = if self.daily_mutator() == Some(super::DailyMutator::MiddlewareSurge) {
            20
        } else {
            12
        };
        let mw_cut = if can_offer_mw { mw_pct } else { 0 };
        let roll = self.rng.below(100);

        if roll < mw_cut {
            let (id, tier) = if full {
                merge_mws[self.rng.below(merge_mw_n as u32) as usize]
            } else {
                let id = MiddlewareId::ALL[self.rng.below(MiddlewareId::COUNT as u32) as usize];
                let tier = self.roll_tier().max(id.def().rarity.min(2));
                (id, tier)
            };
            return UpgradeChoice {
                kind: UpgradeKind::Middleware(id, tier),
                tier,
                delta: 0,
            };
        }

        if can_offer_weapon && roll < mw_cut + 35 {
            let (id, tier) = if full {
                merge_weapons[self.rng.below(merge_weapon_n as u32) as usize]
            } else {
                let id = if self.tower.active {
                    if self.tower.floor <= 1 {
                        if self.rng.chance(Fixed::from_ratio(25, 100)) {
                            self.meta_pick_weapon()
                        } else {
                            WeaponId::ALL[self.rng.below(24) as usize]
                        }
                    } else {
                        self.meta_pick_weapon()
                    }
                } else if self.wave < 6 {
                    WeaponId::ALL[self.rng.below(24) as usize]
                } else {
                    self.meta_pick_weapon()
                };
                (id, self.roll_tier())
            };
            return UpgradeChoice {
                kind: UpgradeKind::Weapon(id, tier),
                tier,
                delta: 0,
            };
        }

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
            UpgradeKind::Middleware(id, tier) => {
                if !self.grant_middleware(id, tier) {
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
