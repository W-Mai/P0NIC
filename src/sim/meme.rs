//! Batch-2 meme item / weapon hooks. Every effect is gated behind owning the
//! item (or firing the weapon), and the new pool only enters from wave 6, so
//! the opening waves keep their original RNG and balance.

use mirui::types::Fixed;

use super::{Sim, SimEvent, dist};
use crate::data::{ItemEffect, STAT_COUNT, WeaponId};

/// Standing still for this long triggers Quiet Quitting (`MentalResign`).
pub(crate) const RESIGN_IDLE: Fixed = Fixed::from_ratio(3, 2);
/// Active phase-out duration for Quiet Quitting (invulnerable, cannot attack).
pub(crate) const RESIGN_DURATION: Fixed = Fixed::from_int(3);
/// Cooldown after Quiet Quitting ends or is cancelled by movement.
pub(crate) const RESIGN_COOLDOWN: Fixed = Fixed::from_int(10);

impl Sim {
    /// True while Quiet Quitting (`MentalResign`) is actively phasing the hero out.
    pub fn resign_active(&self) -> bool {
        self.resign_timer > Fixed::ZERO
    }

    /// Remaining active Quiet Quitting seconds (`0` when inactive or cooling down).
    pub fn resign_left(&self) -> Fixed {
        self.resign_timer.max(Fixed::ZERO)
    }

    /// Remaining Quiet Quitting cooldown seconds (`0` when ready or active).
    pub fn resign_cooldown(&self) -> Fixed {
        (-self.resign_timer).max(Fixed::ZERO)
    }

    /// Global damage multiplier contributed by meme items (1.0 = none).
    pub(crate) fn meme_damage_mult(&self) -> Fixed {
        let mut pct = self.perm_damage.min(200);
        if self.has_effect(ItemEffect::IfItRuns) {
            pct += (self.streak_time.to_int() * 5).min(100);
        }
        if self.has_effect(ItemEffect::StackOverflow) {
            pct += (self.kill_stack * 4).min(100);
        }
        if self.has_effect(ItemEffect::MemLeak) {
            pct += (self.wave_time.to_int() * 3).min(60);
        }
        if self.has_effect(ItemEffect::Leisurely)
            && self.player.vx == Fixed::ZERO
            && self.player.vy == Fixed::ZERO
        {
            pct += 30;
        }
        if self.has_effect(ItemEffect::Yolo) {
            pct += 50;
        }
        Fixed::ONE + Fixed::from_int(pct) / 100
    }

    /// Attack-speed multiplier from meme items.
    pub(crate) fn meme_as_mult(&self) -> Fixed {
        let mut m = Fixed::ONE;
        if self.has_effect(ItemEffect::AlreadyCrying) && self.player.max_hp > Fixed::ZERO {
            let hp_pct = self.player.hp * 100 / self.player.max_hp;
            m += (Fixed::from_int(100) - hp_pct).max(Fixed::ZERO) / 100;
        }
        if self.has_effect(ItemEffect::Graceful) && self.grace_timer > Fixed::ZERO {
            m = m * 2;
        }
        m
    }

    /// False while stunned (P0) or quietly quitting (cannot attack).
    pub(crate) fn meme_can_attack(&self) -> bool {
        self.player_stun <= Fixed::ZERO && self.resign_timer <= Fixed::ZERO
    }

    pub(crate) fn is_vulnerable(&self, uid: u32) -> bool {
        self.vulnerable_uids[..self.vuln_n].contains(&uid)
    }

    /// 合并冲突: a hitting shot forks into two random-direction children.
    pub(crate) fn spawn_merge_children(&mut self, x: Fixed, y: Fixed, damage: Fixed, slot: u8) {
        for _ in 0..2 {
            if self.projectiles.len() >= super::MAX_PROJECTILES {
                return;
            }
            let a = self.rng.range(Fixed::ZERO, Fixed::PI * 2);
            let speed = Fixed::from_int(500);
            self.projectiles.push(super::Projectile {
                x,
                y,
                vx: Fixed::cos_rad(a) * speed,
                vy: Fixed::sin_rad(a) * speed,
                radius: Fixed::from_int(3),
                damage: damage / 2,
                crit: false,
                pierce_left: 0,
                life: Fixed::from_ratio(3, 5),
                from_player: true,
                weapon: Some(WeaponId::MergeConflict),
                style: super::ProjStyle::Bullet,
                explosion: Fixed::ZERO,
                burn: Fixed::ZERO,
                chill: Fixed::ZERO,
                chain: 0,
                last_hit: 0,
                hit_count: 0,
                len: Fixed::ZERO,
                path: [(Fixed::ZERO, Fixed::ZERO); 8],
                path_n: 0,
                accel: Fixed::ZERO,
                sway: Fixed::ZERO,
                delay: Fixed::ZERO,
                ast: super::synergy::AstFlags::EMPTY,
                slot,
                recurse_depth: 0,
                bounce_left: 0,
                orbit_timer: Fixed::ZERO,
                orbit_angle: Fixed::ZERO,
            });
        }
    }

    /// Ctrl+F: pick the highest-HP enemy in range.
    pub(crate) fn max_hp_enemy(&self, px: Fixed, py: Fixed, range: Fixed) -> Option<usize> {
        let mut best = None;
        let mut best_hp = Fixed::ZERO;
        for (i, e) in self.enemies.iter().enumerate() {
            if !e.targetable() {
                continue;
            }
            if dist(px, py, e.x, e.y) > range + e.radius {
                continue;
            }
            if e.hp > best_hp && self.tower.shot_path_clear(px, py, e.x, e.y) {
                best_hp = e.hp;
                best = Some(i);
            }
        }
        best
    }

    /// Per-frame timers and periodic meme effects.
    pub(crate) fn meme_tick(&mut self, dt: Fixed) {
        self.hotfix_cd = (self.hotfix_cd - dt).max(Fixed::ZERO);
        self.grace_timer = (self.grace_timer - dt).max(Fixed::ZERO);
        self.player_stun = (self.player_stun - dt).max(Fixed::ZERO);
        self.streak_time += dt;
        let moving = self.player.vx != Fixed::ZERO || self.player.vy != Fixed::ZERO;
        let prev_idle = self.idle_time;
        if moving {
            self.idle_time = Fixed::ZERO;
            if self.resign_timer > Fixed::ZERO {
                // Moving immediately cancels Quiet Quitting so weapons fire on this tick
                // and monsters resume engaging cleanly instead of locking in a stalemate.
                let leftover = self.resign_timer;
                let floor = if self.dash.timer > Fixed::ZERO {
                    super::active::DASH_INVULN
                } else {
                    Fixed::ZERO
                };
                if self.player.invuln <= leftover {
                    self.player.invuln = floor;
                }
                self.resign_timer = -RESIGN_COOLDOWN;
            }
        } else {
            self.idle_time += dt;
        }
        if self.resign_timer > Fixed::ZERO {
            self.resign_timer -= dt;
            if self.resign_timer <= Fixed::ZERO {
                self.resign_timer = -RESIGN_COOLDOWN;
            }
        } else if self.resign_timer < Fixed::ZERO {
            self.resign_timer = (self.resign_timer + dt).min(Fixed::ZERO);
        }
        if self.has_effect(ItemEffect::MentalResign)
            && !moving
            && prev_idle < RESIGN_IDLE
            && self.idle_time >= RESIGN_IDLE
            && self.resign_timer == Fixed::ZERO
        {
            self.resign_timer = RESIGN_DURATION;
            self.player.invuln = self.player.invuln.max(RESIGN_DURATION);
        }
        let (px, py) = (self.player.x, self.player.y);
        if self.has_effect(ItemEffect::P0Incident) {
            self.p0_timer += dt;
            if self.p0_timer >= Fixed::from_int(45) {
                self.p0_timer = Fixed::ZERO;
                // P0Incident 2.0 synergy: carries BREACH_FORCE to smash props, cracked walls & ignite oil!
                // Never harms the Atrium Shopkeeper (passive blast must not accidentally rob the shop).
                self.hit_world_prop_opts(
                    px,
                    py,
                    Fixed::from_int(400),
                    Fixed::from_int(80),
                    true,
                    false,
                );
                self.splash_walls(px, py, Fixed::from_int(400), Fixed::from_int(80));
                self.react_surface_at(
                    px,
                    py,
                    super::props::ElementStimulus::Fire,
                    Fixed::from_int(40),
                );
                for i in 0..self.enemies.len() {
                    self.apply_direct_damage(i, Fixed::from_int(40), false, None);
                }
                self.player_stun = Fixed::HALF;
                self.emit(SimEvent::Explosion {
                    x: px,
                    y: py,
                    radius: Fixed::from_int(400),
                    friendly: true,
                });
            }
        }
        if self.has_effect(ItemEffect::Deadlock) {
            self.deadlock_timer += dt;
            if self.deadlock_timer >= Fixed::from_int(6) {
                self.deadlock_timer = Fixed::ZERO;
                let mut picked = [usize::MAX; 3];
                for slot in 0..3 {
                    let mut best = usize::MAX;
                    let mut best_d = Fixed::MAX;
                    for (j, e) in self.enemies.iter().enumerate() {
                        if !e.alive || picked.contains(&j) {
                            continue;
                        }
                        let d = dist(px, py, e.x, e.y);
                        if d < best_d {
                            best_d = d;
                            best = j;
                        }
                    }
                    if best == usize::MAX {
                        break;
                    }
                    picked[slot] = best;
                    self.enemies[best].chill = Fixed::from_int(2);
                    let (ex, ey) = (self.enemies[best].x, self.enemies[best].y);
                    self.react_surface_at(
                        ex,
                        ey,
                        super::props::ElementStimulus::Cryo,
                        Fixed::from_int(10),
                    );
                    if self.enemies[best].kind.def().boss
                        || self.enemies[best].boss_role != super::boss_ai::BossRole::Standard
                    {
                        self.add_boss_posture(best, Fixed::from_int(8));
                    }
                }
            }
        }
        if self.has_effect(ItemEffect::Breakpoint) {
            let mut trig = false;
            if self.wave_time >= Fixed::from_int(15) && self.breakpoint_mask & 1 == 0 {
                self.breakpoint_mask |= 1;
                trig = true;
            }
            if self.wave_time >= Fixed::from_int(30) && self.breakpoint_mask & 2 == 0 {
                self.breakpoint_mask |= 2;
                trig = true;
            }
            if trig {
                for i in 0..self.enemies.len() {
                    if !self.enemies[i].alive {
                        continue;
                    }
                    self.enemies[i].chill = Fixed::from_ratio(3, 2);
                    let (ex, ey) = (self.enemies[i].x, self.enemies[i].y);
                    self.react_surface_at(
                        ex,
                        ey,
                        super::props::ElementStimulus::Cryo,
                        Fixed::from_int(10),
                    );
                    if self.enemies[i].kind.def().boss
                        || self.enemies[i].boss_role != super::boss_ai::BossRole::Standard
                    {
                        self.add_boss_posture(i, Fixed::from_int(8));
                    }
                }
            }
        }
        if self.has_effect(ItemEffect::DropDb)
            && !self.dropdb_done
            && self.wave_time >= Fixed::from_int(10)
            && (!self.tower.active || self.tower.active_combat_room.is_some())
        {
            self.dropdb_done = true;
            // Wipe non-boss enemies; against bosses, chunk 25% max HP + 40% BSOD posture!
            for i in 0..self.enemies.len() {
                if !self.enemies[i].alive {
                    continue;
                }
                if self.enemies[i].guarded_boss() {
                    let chunk = self.enemies[i].max_hp * Fixed::from_ratio(1, 4);
                    self.counter_damage(i, chunk);
                    self.add_boss_posture(i, Fixed::from_int(40));
                } else {
                    self.enemies[i].hp = Fixed::ZERO;
                }
            }
            self.player.materials /= 2;
            // DropDb 2.0 synergy: wiping the database also wipes 50% of current Tech Debt!
            let debt_cut = self.debt.pct / 2;
            if debt_cut > 0 {
                self.reduce_tech_debt(debt_cut);
            }
            self.emit(SimEvent::Explosion {
                x: px,
                y: py,
                radius: Fixed::from_int(400),
                friendly: true,
            });
        }
        if self.has_effect(ItemEffect::CardCheck)
            && !self.cardcheck_done
            && self.wave_time >= Fixed::ONE
            && !self.enemies.is_empty()
        {
            self.cardcheck_done = true;
            let idx = self.rng.below(self.enemies.len() as u32) as usize;
            if self.enemies[idx].guarded_boss() || self.enemies[idx].elite {
                let chunk = self.enemies[idx].hp / 5;
                self.counter_damage(idx, chunk);
                if self.vuln_n < self.vulnerable_uids.len() {
                    self.vulnerable_uids[self.vuln_n] = self.enemies[idx].uid;
                    self.vuln_n += 1;
                }
            } else {
                self.enemies[idx].hp = Fixed::ZERO;
            }
        }
        if self.has_effect(ItemEffect::AcceptAll)
            && !self.accept_done
            && self.wave_time >= Fixed::HALF
        {
            self.accept_done = true;
            let i = self.rng.below(STAT_COUNT as u32) as usize;
            self.upgrade_bonus[i] += 3;
            self.recompute_stats();
        }
    }

    /// Called right after the player takes a hit.
    pub(crate) fn meme_on_hurt(&mut self, dmg: Fixed) {
        self.streak_time = Fixed::ZERO;
        self.kill_stack = 0;
        let (px, py) = (self.player.x, self.player.y);
        if self.has_effect(ItemEffect::Hotfix) && self.hotfix_cd <= Fixed::ZERO {
            self.hotfix_cd = Fixed::from_int(20);
            let heal = self.player.max_hp * Fixed::from_ratio(1, 5);
            self.heal_player(heal);
        }
        if self.has_effect(ItemEffect::WorksOnMyMachine)
            && let Some(ti) = self.nearest_enemy(px, py, Fixed::from_int(400))
        {
            self.apply_direct_damage(ti, dmg / 4, false, None);
        }
        if self.has_effect(ItemEffect::ExternalFriction) {
            self.explode(
                px,
                py,
                Fixed::from_int(120),
                dmg * Fixed::from_ratio(3, 10),
                None,
            );
        }
    }

    /// Called when an enemy dies.
    pub(crate) fn meme_on_kill(&mut self, x: Fixed, y: Fixed) {
        self.kill_stack += 1;
        self.charge_kills += 1;
        if self.has_effect(ItemEffect::ShitMountain) {
            self.explode(x, y, Fixed::from_int(70), Fixed::from_int(8), None);
        }
    }

    pub(crate) fn meme_on_dodge(&mut self) {
        if self.has_effect(ItemEffect::Graceful) {
            self.grace_timer = Fixed::from_int(2);
        }
    }

    pub(crate) fn meme_on_levelup(&mut self) {
        if self.has_effect(ItemEffect::OldSelf) {
            let heal = self.player.max_hp * Fixed::from_ratio(1, 5);
            self.heal_player(heal);
        }
    }

    pub(crate) fn meme_on_reroll(&mut self) {
        if self.has_effect(ItemEffect::Goods) {
            self.perm_damage = (self.perm_damage + 2).min(200);
        }
    }

    pub(super) fn settle_recon(&mut self, half: bool) {
        if self.has_effect(ItemEffect::CyberRecon) {
            // Only the first 100 saved materials earn permanent damage per
            // settlement. Clean architecture doubles it, rooms pay half.
            let rate = if self.debt.pct == 0 { 5 } else { 10 };
            let gain = self.player.materials.min(100) / rate;
            self.perm_damage = (self.perm_damage + if half { gain / 2 } else { gain }).min(200);
        }
    }

    /// Use the actual marginal payout, including rounding in partial-pay rooms.
    /// Tower clears pay 1/3 per combat room (plus 100% at the floor elevator) so
    /// multi-room floors don't print 4x wave economy.
    pub(super) fn with_interest(&mut self, base: i32, half: bool) -> i32 {
        let tower_room = half && self.tower.active;
        let payout = |gross: i32| {
            if tower_room && gross > 0 {
                (gross + 1) / 3
            } else if half && gross > 0 {
                (gross + 1) / 2
            } else {
                gross.max(0)
            }
        };
        if !self.has_effect(ItemEffect::Interest) {
            return payout(base);
        }
        let income = payout(base + (self.player.materials / 10).min(20));
        self.feats.scores.add(
            super::RunStat::Interest,
            (income - payout(base)).max(0) as u32,
        );
        income
    }

    /// Dual-mode Tower settlement for wave-triggered economy items (`Interest`,
    /// `HarvestBonus`, `Overtime`, `CyberRecon`, plus `Stat::Harvest`):
    /// `half = true` pays a partial room share on clearing a combat room;
    /// `half = false` pays 100% on floor elevator / Classic wave end!
    pub(crate) fn settle_wave_economy(&mut self, half: bool) {
        let mut income = self.stat(crate::data::Stat::Harvest);
        let tier_scale = if self.tower.active {
            i32::from(self.tower.floor) * 2
        } else {
            self.wave as i32
        };
        if self.has_effect(ItemEffect::HarvestBonus) {
            income += 5 + tier_scale;
        }

        if self.has_effect(ItemEffect::Overtime) {
            income += 3 + tier_scale;
        }
        let income = self.with_interest(income, half);
        if income > 0 {
            self.gain_materials(income);
        }
        self.settle_recon(half);
    }

    pub(crate) fn meme_on_wave_start(&mut self) {
        self.traversal.spent = false;
        self.traversal.remaining = Fixed::ZERO;
        self.idle_time = Fixed::ZERO;
        self.resign_timer = Fixed::ZERO;
        self.dropdb_done = false;
        self.breakpoint_mask = 0;
        self.cardcheck_done = false;
        self.accept_done = false;
        self.vuln_n = 0;
    }

    /// Special weapon fire (ring shout / charged cauldron). Returns true when
    /// the weapon was handled here and normal projectile fire should skip.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn meme_fire_special(
        &mut self,
        id: WeaponId,
        tier: u8,
        rslot: u8,
        px: Fixed,
        py: Fixed,
        tx: Fixed,
        ty: Fixed,
    ) -> bool {
        let def = id.def();
        let base = def.damage[(tier.saturating_sub(1) as usize).min(3)];
        let origin = super::slot_opt(rslot);
        match id {
            WeaponId::TuiTuiTui => {
                let r = def.range;
                self.emit(SimEvent::Explosion {
                    x: px,
                    y: py,
                    radius: r,
                    friendly: true,
                });
                for i in 0..self.enemies.len() {
                    if !self.enemies[i].alive {
                        continue;
                    }
                    let (ex, ey) = (self.enemies[i].x, self.enemies[i].y);
                    let d = dist(px, py, ex, ey);
                    if d <= r + self.enemies[i].radius {
                        let (bw, bh) = self.world_bounds();
                        let dd = d.max(Fixed::ONE);
                        let push = def.knockback * Fixed::from_ratio(3, 50);
                        let nx = (ex + (ex - px) / dd * push).clamp(Fixed::ZERO, bw);
                        let ny = (ey + (ey - py) / dd * push).clamp(Fixed::ZERO, bh);
                        self.move_enemy_to(i, nx, ny);
                        self.enemies[i].chill = def.chill.max(self.enemies[i].chill);
                        self.apply_direct_damage_from(i, base, false, Some(id), origin);
                    }
                }
                true
            }
            WeaponId::PoDing => {
                let bonus = base * (Fixed::ONE + Fixed::from_int(self.charge_kills.min(20)) / 10);
                self.charge_kills = 0;
                let r = def.explosion_radius;
                self.emit(SimEvent::Explosion {
                    x: tx,
                    y: ty,
                    radius: r,
                    friendly: true,
                });
                for i in 0..self.enemies.len() {
                    if !self.enemies[i].alive {
                        continue;
                    }
                    let d = dist(self.enemies[i].x, self.enemies[i].y, tx, ty);
                    if d <= r + self.enemies[i].radius {
                        // Ignore armor, but respect phase and branch boundaries.
                        let bonus =
                            self.apply_boss_damage_rules(i, bonus, super::boss_ai::BossHit::Direct);
                        if bonus <= Fixed::ZERO {
                            continue;
                        }
                        let uid = self.enemies[i].uid;
                        let (ex, ey) = (self.enemies[i].x, self.enemies[i].y);
                        self.last_hit_slot = rslot;
                        self.feats.landed(bonus, self.enemies[i].hp, None);
                        self.enemies[i].hp -= bonus;
                        self.enemies[i].hit_flash = Fixed::from_ratio(3, 20);
                        self.damage_dealt += bonus;
                        self.credit_damage(origin, bonus);
                        self.emit_contact(
                            SimEvent::EnemyHit {
                                uid,
                                x: ex,
                                y: ey,
                                amount: bonus,
                                crit: false,
                                weapon: Some(id),
                            },
                            super::Contact::new(&self.enemies[i], [tx, ty], true),
                        );
                    }
                }
                true
            }
            _ => false,
        }
    }
}
