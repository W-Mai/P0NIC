//! Run-local evidence. Count resolved actions even when the presentation
//! queue is full. Nothing here rolls RNG or allocates in the fixed step.
use super::{Fixed, Fixed64, MAX_ENEMIES, Phase, Sim, SimEvent};
use crate::data::{EnemyId, RunStat as R, Stat, WAVES};

pub(super) const VENOM_DPS: Fixed = Fixed::from_int(3);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct WaveTrack {
    pub incomplete: bool,
    pub hit: bool,
    pub dealt_damage: bool,
    pub noncrit: bool,
    pub picked_up: bool,
    pub kills: u32,
    pub dodges: u32,
    pub crits: u32,
    pub healed: Fixed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Scores {
    pub values: [u32; R::COUNT],
}

impl Default for Scores {
    fn default() -> Self {
        Self {
            values: [0; R::COUNT],
        }
    }
}

impl Scores {
    pub fn high(&mut self, stat: R, value: u32) {
        let old = &mut self.values[stat as usize];
        *old = (*old).max(value);
    }

    pub fn add(&mut self, stat: R, amount: u32) {
        let old = &mut self.values[stat as usize];
        *old = old.saturating_add(amount);
    }

    pub fn mark(&mut self, stat: R) {
        self.high(stat, 1);
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct RunFeats {
    pub scores: Scores,
    pub wave: WaveTrack,
    // Runs resumed from v1..4 can't prove "never" or "always".
    pub incomplete: bool,
    pub peak_debt: u8,
    pub hitless: u32,
    pub dodge_streak: u32,
    pub crit_streak: u32,
    pub walked: Fixed64,
    pub still: Fixed,
    pub venom: Fixed,
    // Mirrors the enemy pool, like spell_cd. Only the 3 DPS venom component
    // of a mixed burn is poison, never oil or fire damage.
    pub poisoned: [u64; MAX_ENEMIES.div_ceil(64)],
    pub saw_boss: bool,
    pub defeated_boss_waves: u32,
    pub shopped: bool,
    pub rooms_since_shop: u32,
    pub upgraded: bool,
    pub changed_weapon: bool,
    pub recent_stock: u16,
    pub stock_count: u8,
}

impl RunFeats {
    pub fn landed(&mut self, damage: Fixed, hp: Fixed, primary_crit: Option<bool>) {
        if hp <= Fixed::ZERO || damage <= Fixed::ZERO {
            return;
        }
        self.wave.dealt_damage = true;
        self.scores.high(R::Hit, damage.trunc_to_int() as u32);
        self.scores.high(
            R::Overkill,
            (damage - hp).max(Fixed::ZERO).trunc_to_int() as u32,
        );
        // Splash, reflected damage and damage over time don't roll a crit.
        match primary_crit {
            Some(true) => {
                self.crit_streak = self.crit_streak.saturating_add(1);
                self.scores.high(R::CritStreak, self.crit_streak);
                self.wave.crits = self.wave.crits.saturating_add(1);
                self.scores.high(R::Crits, self.wave.crits);
            }
            Some(false) => {
                self.crit_streak = 0;
                self.wave.noncrit = true;
            }
            None => {}
        }
    }

    pub fn dodged(&mut self) {
        self.dodge_streak = self.dodge_streak.saturating_add(1);
        self.scores.high(R::DodgeStreak, self.dodge_streak);
        self.wave.dodges = self.wave.dodges.saturating_add(1);
        self.scores.high(R::Dodges, self.wave.dodges);
    }

    pub fn observe(&mut self, event: &SimEvent) {
        match event {
            SimEvent::BossSpawned { .. } => self.saw_boss = true,
            SimEvent::PlayerHit { .. } => {
                self.dodge_streak = 0;
                self.wave.hit = true;
            }
            // PlayerDodged also fires on *starting* an uncontested dash.
            SimEvent::JustDodge { .. } => self.dodged(),
            SimEvent::WeaponMerged { tier: 4, .. } => self.scores.mark(R::Merged),
            SimEvent::ShopBought { .. } => self.scores.add(R::Purchases, 1),
            _ => {}
        }
    }

    pub fn poisoned(&self, index: usize) -> bool {
        (self.poisoned[index / 64] >> (index % 64)) & 1 != 0
    }

    pub fn set_poisoned(&mut self, index: usize, enabled: bool) {
        let bit = 1 << (index % 64);
        let word = &mut self.poisoned[index / 64];
        *word = (*word & !bit) | if enabled { bit } else { 0 };
    }

    pub fn visit_shop(&mut self) {
        self.shopped = true;
        self.rooms_since_shop = 0;
    }

    /// Rolling window of *new* offers. Locked stock and reopening the shop
    /// must not let the same tier IV item count twice.
    pub fn roll_stock(&mut self, tier: u8) {
        self.recent_stock = ((self.recent_stock << 1) | u16::from(tier == 4)) & 0x3ff;
        self.stock_count = (self.stock_count + 1).min(10);
        if self.stock_count == 10 {
            self.scores
                .high(R::LuckyTen, self.recent_stock.count_ones());
        }
    }
}

impl Sim {
    /// A lower bound for a pre-v5 run. A real collector required an overflow.
    pub fn peak_debt(&self) -> u8 {
        if self.debt.collector_active || self.debt.collectors_defeated > 0 {
            100
        } else {
            self.feats.peak_debt.max(self.debt.pct)
        }
    }

    pub fn debt_history_complete(&self) -> bool {
        !self.feats.incomplete
    }

    pub(super) fn gain_materials(&mut self, amount: i32) {
        let before = self.player.materials;
        self.player.materials = before.saturating_add(amount);
        self.meta.materials_earned = self
            .meta
            .materials_earned
            .saturating_add(self.player.materials.saturating_sub(before).max(0) as u32);
        if self.tower.active && self.tower.floor == 4 && self.tower.boss_defeated_this_floor {
            self.refresh_endgame_rift_gates();
        }
    }

    pub(super) fn spend_materials(&mut self, cost: i32) {
        self.player.materials = self.player.materials.saturating_sub(cost);
        if cost > 0 && self.player.materials == 0 {
            self.feats.scores.mark(R::Broke);
        }
    }

    pub(super) fn track_kill(&mut self, kind: EnemyId, boss: bool) {
        let f = &mut self.feats;
        if self.kills == 1 && self.time <= Fixed::from_int(5) {
            f.scores.mark(R::QuickKill);
        }
        if self.player.hp > Fixed::ZERO && self.player.hp * 10 < self.player.max_hp {
            f.scores.add(R::LastStand, 1);
        }
        if boss {
            f.saw_boss = true;
            f.scores.add(R::Bosses, 1);
            if !self.tower.active
                && self.wave > 0
                && WAVES
                    .get(self.wave as usize - 1)
                    .is_some_and(|w| w.boss == Some(kind))
            {
                f.defeated_boss_waves |= 1 << (self.wave - 1);
            }
        }
        if !self.tower.active || self.tower.active_combat_room.is_some() {
            f.wave.kills = f.wave.kills.saturating_add(1);
            f.scores.high(R::WaveKills, f.wave.kills);
        }
    }

    /// Only call on a real clear, before vacuuming material and paying income.
    /// Tower rooms count as encounters; their scaling wave isn't a Classic clear.
    pub(super) fn finish_encounter(&mut self) {
        if !self.sandbox.active {
            let enc_dps = self.current_encounter_dps();
            self.peak_encounter_dps = self.peak_encounter_dps.max(enc_dps);
        }
        let armor = self.stat(Stat::Armor);
        let f = &mut self.feats;
        let w = std::mem::take(&mut f.wave);
        if !self.tower.active {
            f.scores.high(R::Waves, self.wave);
        }
        if w.incomplete || !self.player.alive || self.player.hp <= Fixed::ZERO {
            f.hitless = 0;
            return;
        }
        if self.tower.active {
            f.rooms_since_shop = f.rooms_since_shop.saturating_add(1);
            f.scores.high(R::ShopStreak, f.rooms_since_shop);
        }
        f.hitless = if w.hit {
            0
        } else {
            f.hitless.saturating_add(1)
        };
        f.scores.high(R::Untouched, f.hitless);
        if self.player.hp == Fixed::ONE {
            f.scores.mark(R::OneHp);
        }
        if armor == 0 {
            f.scores.mark(R::Unarmored);
        }
        if !self.tower.active && self.wave == 10 && self.player.hp == self.player.max_hp {
            f.scores.mark(R::FullTen);
        }
        if !w.dealt_damage {
            f.scores.mark(R::Pacifist);
        }
        if !w.picked_up {
            f.scores.mark(R::NoLoot);
        }
        if w.crits > 0 && !w.noncrit {
            f.scores.mark(R::AllCrit);
        }
    }

    /// Defeats may be undone with a hotfix. Fold end-only facts into a copy
    /// so a provisional result can't survive a revive.
    pub(super) fn finish_scores(&self) -> Scores {
        let f = &self.feats;
        let mut s = f.scores;
        s.high(R::Revives, self.revives_used);
        s.high(R::Kills, self.kills);
        s.high(R::Minutes, self.time.trunc_to_int().max(0) as u32 / 60);
        s.high(R::Savings, self.player.materials.max(0) as u32);
        s.high(
            R::Distance,
            f.walked.to_int().clamp(0, i64::from(u32::MAX)) as u32,
        );
        s.high(R::Venom, f.venom.trunc_to_int().max(0) as u32);
        if !f.incomplete
            && !f.saw_boss
            && (s.values[R::Waves as usize] > 0 || s.values[R::ShopStreak as usize] > 0)
        {
            s.mark(R::NoBoss);
        }
        if self.phase == Phase::Victory {
            if self.config.danger == 5 {
                s.mark(R::DangerFive);
            }
            if self.config.danger == 0
                && !self.tower.active
                && WAVES
                    .iter()
                    .enumerate()
                    .all(|(i, w)| w.boss.is_none() || f.defeated_boss_waves & (1 << i) != 0)
            {
                s.mark(R::AllBosses);
            }
            s.high(R::StillWin, f.still.trunc_to_int().max(0) as u32);
            if !f.incomplete {
                if !f.shopped {
                    s.mark(R::NoShop);
                }
                if !f.upgraded {
                    s.mark(R::NoUpgrades);
                }
                if !f.changed_weapon
                    && self.weapons.len() == 1
                    && self.weapons[0].def == self.config.weapon
                {
                    s.mark(R::OneWeapon);
                }
            }
        }
        s
    }
}
