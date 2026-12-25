//! Merge Hell has one shared phase boundary. A branch at the boundary is
//! inert until the end-of-tick gate retires the duplicate, without loot.
use super::{AiState, BOSS_STAGGER_DURATION, BossRole, Enemy, Sim, SimEvent};
use crate::data::EnemyId;
use mirui::types::Fixed;

impl Enemy {
    pub fn merge_branch(&self) -> bool {
        self.kind == EnemyId::MergeHell
            && self.phase == 1
            && matches!(self.boss_role, BossRole::Standard | BossRole::MergeIncoming)
    }

    pub(crate) fn merge_floor(&self) -> Fixed {
        let pct = i32::from(
            super::boss_ai::encounter_card(BossRole::Standard, EnemyId::MergeHell, 2)
                .map_or(20, |c| c.hp_pct),
        );
        (self.max_hp * Fixed::from_ratio(pct, 100)).max(Fixed::ONE)
    }

    pub fn merge_frozen(&self) -> bool {
        self.merge_branch() && self.hp <= self.merge_floor()
    }

    pub(crate) fn targetable(&self) -> bool {
        self.alive
            && self.hp > Fixed::ZERO
            && self.state != AiState::Burrowed
            && !self.merge_frozen()
    }

    /// The original branch starts at its split threshold (80%), the incoming copy at full HP.
    pub fn branch_percent(&self) -> i32 {
        let split_pct = i32::from(
            super::boss_ai::encounter_card(BossRole::Standard, EnemyId::MergeHell, 1)
                .map_or(80, |c| c.hp_pct),
        );
        let start = if self.boss_role == BossRole::MergeIncoming {
            self.max_hp
        } else {
            self.max_hp * Fixed::from_ratio(split_pct, 100)
        };
        let span = (start - self.merge_floor()).max(Fixed::ONE);
        (((self.hp - self.merge_floor()).max(Fixed::ZERO) / span) * 100)
            .ceil()
            .to_int()
            .clamp(0, 100)
    }
}

impl Sim {
    pub fn merge_pair(&self) -> Option<[usize; 2]> {
        if !self.boss_arena.merge_split_done {
            return None;
        }
        let find = |role| {
            self.enemies
                .iter()
                .position(|e| e.alive && e.merge_branch() && e.boss_role == role)
        };
        Some([find(BossRole::Standard)?, find(BossRole::MergeIncoming)?])
    }

    /// Returns `(survivor_xy, downed_xy, progress_0_to_1)` whenever one MergeHell twin
    /// is frozen/downed at its P2 sync-kill floor and the surviving twin is actively
    /// channeling the 5-second `git rebase` revival beam!
    #[allow(clippy::type_complexity)]
    pub fn merge_revival_link(&self) -> Option<((Fixed, Fixed), (Fixed, Fixed), Fixed)> {
        let [head, incoming] = self.merge_pair()?;
        let h = &self.enemies[head];
        let inc = &self.enemies[incoming];
        let (survivor, downed) = match (h.merge_frozen(), inc.merge_frozen()) {
            (true, false) => (inc, h),
            (false, true) => (h, inc),
            _ => return None,
        };
        let total = Fixed::from_int(5);
        let rem = self.boss_arena.merge_rebase_timer;
        let progress = if rem <= Fixed::ZERO {
            Fixed::ZERO
        } else {
            ((total - rem) / total).clamp(Fixed::ZERO, Fixed::ONE)
        };
        Some(((survivor.x, survivor.y), (downed.x, downed.y), progress))
    }

    pub(super) fn sync_branches(&mut self, dt: Fixed) {
        let Some([head, incoming]) = self.merge_pair() else {
            // Saves from the independent phase gates may already have sent
            // one branch to P3. Retire the duplicate without another payout.
            self.boss_arena.merge_rebase_timer = Fixed::ZERO;
            self.boss_arena.merge_split_done = false;
            let head = self.enemies.iter().position(|e| {
                e.alive && e.kind == EnemyId::MergeHell && e.boss_role == BossRole::Standard
            });
            if let Some(i) = self
                .enemies
                .iter()
                .position(|e| e.alive && e.boss_role == BossRole::MergeIncoming)
            {
                if let Some(h) = head {
                    self.boss_uid = Some(self.enemies[h].uid);
                    self.remove_enemy_slot(i);
                } else {
                    self.enemies[i].boss_role = BossRole::Standard;
                    self.boss_uid = Some(self.enemies[i].uid);
                }
            }
            for e in &mut self.enemies {
                if e.alive && e.merge_branch() {
                    e.phase = 2;
                    e.hp = e.hp.min(e.merge_floor());
                }
            }
            return;
        };
        let down = [
            self.enemies[head].merge_frozen(),
            self.enemies[incoming].merge_frozen(),
        ];
        for i in [head, incoming] {
            let e = &mut self.enemies[i];
            if e.merge_frozen() {
                // Covers burn and exceptional direct health deductions, too.
                e.hp = e.merge_floor();
                e.vx = Fixed::ZERO;
                e.vy = Fixed::ZERO;
                e.burn = Fixed::ZERO;
                e.hit_flash = Fixed::ZERO;
                e.stagger_timer = Fixed::ZERO;
                e.posture = Fixed::ZERO;
                e.state = AiState::Recover;
                e.state_time = Fixed::ZERO;
            }
        }
        let timer = &mut self.boss_arena.merge_rebase_timer;
        match down {
            [false, false] => *timer = Fixed::ZERO,
            [true, true] => {
                *timer = Fixed::ZERO;
                self.boss_arena.merge_split_done = false;
                // No second boss kill, drops, charges, or victory notification.
                self.enemies[head].phase = 2;
                self.enemies[head].phase_invuln = Fixed::ZERO;
                self.spell_cd[head] = Fixed::ZERO;
                self.boss_uid = Some(self.enemies[head].uid);
                self.clear_enemy_bullets();
                self.emit(SimEvent::BossPhase {
                    kind: EnemyId::MergeHell,
                    phase: 2,
                });
                self.trigger_boss_stagger(head, BOSS_STAGGER_DURATION);
                // Removing a slot can move the head. No indexed access after this.
                self.remove_enemy_slot(incoming);
            }
            _ if *timer <= Fixed::ZERO => *timer = Fixed::from_int(5),
            _ => {
                *timer = (*timer - dt).max(Fixed::ZERO);
                if *timer == Fixed::ZERO {
                    let i = if down[0] { head } else { incoming };
                    let e = &mut self.enemies[i];
                    e.hp = (e.max_hp * Fixed::from_ratio(2, 5)).max(e.merge_floor() + Fixed::ONE);
                    e.dps_window = Fixed::ZERO;
                    e.state = AiState::Chase;
                    e.attack_cd = Fixed::from_ratio(1, 2);
                    self.emit(SimEvent::Explosion {
                        x: self.enemies[i].x,
                        y: self.enemies[i].y,
                        radius: Fixed::from_int(64),
                        friendly: false,
                    });
                }
            }
        }
    }
}
