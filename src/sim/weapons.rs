//! Weapon instances and auto-attack logic (melee sweeps/thrusts, ranged fire).

use mirui::types::Fixed;

use super::enemies::AiState;
use super::projectiles::{ProjStyle, Projectile};
use super::stats::{BASE_CRIT, armor_multiplier};
use super::{MAX_PROJECTILES, Sim, SimEvent, angle_diff, deg_to_rad, dist};
use crate::data::{ItemEffect, Stat, WeaponId, WeaponKind};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WeaponInst {
    pub def: WeaponId,
    pub tier: u8,
    pub cooldown: Fixed,
    pub cooldown_total: Fixed,
    pub aim: Fixed,
    pub swing: Fixed,
    pub swing_dir: Fixed,
    pub idle_angle: Fixed,
}

/// Visual style for a weapon's projectile.
pub fn proj_style(id: WeaponId) -> ProjStyle {
    match id {
        WeaponId::ShortArrow | WeaponId::LongArrow | WeaponId::MultiArrow | WeaponId::IceArrow => {
            ProjStyle::Arrow
        }
        WeaponId::ShockArrow => ProjStyle::Bolt,
        WeaponId::FireArrow | WeaponId::Fireball => ProjStyle::Fireball,
        WeaponId::Missile => ProjStyle::Bullet,
        WeaponId::IceShard => ProjStyle::IceShard,
        WeaponId::SparkOrb => ProjStyle::Spark,
        WeaponId::LightOrb => ProjStyle::Orb,
        WeaponId::BurstShell => ProjStyle::Grenade,
        WeaponId::KeyboardWarrior => ProjStyle::Keycap,
        WeaponId::CopyPaste => ProjStyle::Copy,
        WeaponId::Bsod => ProjStyle::Bsod,
        WeaponId::TuiTuiTui => ProjStyle::TuiRing,
        WeaponId::PoDing => ProjStyle::PoDing,
        WeaponId::Regex => ProjStyle::Regex,
        WeaponId::MergeConflict => ProjStyle::Merge,
        WeaponId::CtrlF => ProjStyle::CtrlF,
        _ => ProjStyle::Bullet,
    }
}

impl Sim {
    pub(crate) fn update_weapons(&mut self, dt: Fixed) {
        let (px, py) = (self.player.x, self.player.y);
        let as_mult = (Fixed::ONE + Fixed::from_int(self.stat(Stat::AttackSpeed)) / 100)
            .max(Fixed::from_ratio(1, 5))
            * self.meme_as_mult();
        let range_bonus = Fixed::from_int(self.stat(Stat::Range));
        for slot in 0..self.weapons.len() {
            self.weapons[slot].cooldown -= dt;
            self.weapons[slot].swing = (self.weapons[slot].swing - dt).max(Fixed::ZERO);
            if self.weapons[slot].cooldown > Fixed::ZERO {
                continue;
            }
            if !self.meme_can_attack() {
                self.weapons[slot].cooldown = Fixed::ZERO;
                continue;
            }
            let id = self.weapons[slot].def;
            let tier = self.weapons[slot].tier;
            let def = id.def();
            let range = def.range + range_bonus;
            let ti = if id == WeaponId::CtrlF {
                self.max_hp_enemy(px, py, range)
            } else {
                self.nearest_enemy(px, py, range)
            };
            let Some(ti) = ti else {
                self.weapons[slot].cooldown = Fixed::ZERO;
                continue;
            };
            let (tx, ty) = (self.enemies[ti].x, self.enemies[ti].y);
            let aim = Fixed::atan2(ty - py, tx - px);
            self.weapons[slot].aim = aim;
            let cd = def.cooldown[(tier.saturating_sub(1) as usize).min(3)] / as_mult;
            self.weapons[slot].cooldown = cd;
            self.weapons[slot].cooldown_total = cd;
            if self.meme_fire_special(id, tier, px, py, tx, ty) {
                continue;
            }
            if def.pattern != 0 {
                self.fire_pattern(def.pattern, id, tier, aim, px, py);
                continue;
            }
            if def.kind == WeaponKind::Melee {
                self.weapons[slot].swing = Fixed::from_ratio(1, 4);
                self.weapons[slot].swing_dir = -self.weapons[slot].swing_dir;
                self.emit(SimEvent::MeleeSwing {
                    slot: slot as u8,
                    weapon: id,
                    x: px,
                    y: py,
                    aim,
                    arc: deg_to_rad(def.arc_deg),
                    thrust: def.thrust,
                });
                self.melee_hit(id, tier, aim, range, px, py);
            } else {
                self.emit(SimEvent::ShotFired {
                    slot: slot as u8,
                    weapon: id,
                    x: px,
                    y: py,
                    aim,
                });
                self.fire_projectiles(id, tier, aim, px, py);
            }
        }
    }

    pub(crate) fn nearest_enemy(&self, px: Fixed, py: Fixed, range: Fixed) -> Option<usize> {
        let mut best = None;
        let mut best_d = Fixed::MAX;
        for (i, e) in self.enemies.iter().enumerate() {
            if !e.alive || e.state == AiState::Burrowed {
                continue;
            }
            let d = dist(px, py, e.x, e.y);
            if d <= range + e.radius && d < best_d {
                best_d = d;
                best = Some(i);
            }
        }
        best
    }

    /// Base damage scaled by Damage% and the melee/ranged%, then a crit roll.
    pub(crate) fn compute_hit(
        &mut self,
        base: Fixed,
        kind: WeaponKind,
        crit_mult: Fixed,
    ) -> (Fixed, bool) {
        let dmg_pct = Fixed::from_int(self.stat(Stat::Damage)) / 100;
        let kind_stat = match kind {
            WeaponKind::Melee => Stat::MeleeDamage,
            WeaponKind::Ranged => Stat::RangedDamage,
        };
        let kind_pct = Fixed::from_int(self.stat(kind_stat)) / 100;
        let mut dmg = base * (Fixed::ONE + dmg_pct) * (Fixed::ONE + kind_pct);
        dmg = dmg * self.meme_damage_mult();
        let crit_chance = BASE_CRIT + Fixed::from_int(self.stat(Stat::CritChance)) / 100;
        let crit = self.rng.chance(crit_chance);
        if crit {
            dmg = dmg * crit_mult;
        }
        (dmg.max(Fixed::ZERO), crit)
    }

    fn melee_hit(
        &mut self,
        id: WeaponId,
        tier: u8,
        aim: Fixed,
        range: Fixed,
        px: Fixed,
        py: Fixed,
    ) {
        let def = id.def();
        let base = def.damage[(tier.saturating_sub(1) as usize).min(3)];
        let half_arc = deg_to_rad(def.arc_deg) / 2;
        let (cos, sin) = (Fixed::cos_rad(aim), Fixed::sin_rad(aim));
        for i in 0..self.enemies.len() {
            if !self.enemies[i].alive || self.enemies[i].state == AiState::Burrowed {
                continue;
            }
            let (ex, ey, er) = (self.enemies[i].x, self.enemies[i].y, self.enemies[i].radius);
            let d = dist(px, py, ex, ey);
            if d > range + er {
                continue;
            }
            let hit = if def.thrust {
                let dx = ex - px;
                let dy = ey - py;
                let forward = dx * cos + dy * sin;
                let perp = (-dx * sin + dy * cos).abs();
                forward >= Fixed::ZERO && forward <= range + er && perp <= er + Fixed::from_int(14)
            } else {
                let ang = Fixed::atan2(ey - py, ex - px);
                angle_diff(ang, aim).abs() <= half_arc
            };
            if !hit {
                continue;
            }
            let (dmg, crit) = self.compute_hit(base, WeaponKind::Melee, def.crit_mult);
            self.damage_enemy(
                i,
                dmg,
                crit,
                Some(id),
                def.knockback,
                def.burn,
                def.chill,
                def.chain,
                def.explosion_radius,
                px,
                py,
            );
        }
    }

    fn fire_projectiles(&mut self, id: WeaponId, tier: u8, aim: Fixed, px: Fixed, py: Fixed) {
        let def = id.def();
        let base = def.damage[(tier.saturating_sub(1) as usize).min(3)];
        let mut pellets = def.pellets;
        if self.has_effect(ItemEffect::ExtraProjectile) {
            pellets = pellets.saturating_add(1);
        }
        let mut pierce = def.pierce;
        // 死循环: shots keep looping through extra foes.
        if self.has_effect(ItemEffect::LoopPierce) {
            pierce = pierce.saturating_add(2);
        }
        let spread = deg_to_rad(def.spread_deg);
        let style = proj_style(id);
        let speed = def.projectile_speed.max(Fixed::ONE);
        let life =
            (def.range + Fixed::from_int(self.stat(Stat::Range)) + Fixed::from_int(40)) / speed;
        for k in 0..pellets {
            if self.projectiles.len() >= MAX_PROJECTILES {
                break;
            }
            let offset = if pellets > 1 {
                (Fixed::from_int(k as i32) / (pellets - 1) as i32 - Fixed::HALF) * spread
            } else {
                Fixed::ZERO
            };
            let a = aim + offset;
            let (mut dmg, crit) = self.compute_hit(base, WeaponKind::Ranged, def.crit_mult);
            // 正则: 20% of matches fail and the shot whiffs.
            if id == WeaponId::Regex && self.rng.chance(Fixed::from_ratio(1, 5)) {
                dmg = Fixed::ZERO;
            }
            self.projectiles.push(Projectile {
                x: px + Fixed::cos_rad(a) * Fixed::from_int(20),
                y: py + Fixed::sin_rad(a) * Fixed::from_int(20),
                vx: Fixed::cos_rad(a) * speed,
                vy: Fixed::sin_rad(a) * speed,
                radius: def.proj_radius,
                damage: dmg,
                crit,
                pierce_left: pierce,
                life,
                from_player: true,
                weapon: Some(id),
                style,
                explosion: def.explosion_radius,
                burn: def.burn,
                chill: def.chill,
                chain: def.chain,
                last_hit: 0,
                hit_count: 0,
                len: Fixed::ZERO,
                path: [(Fixed::ZERO, Fixed::ZERO); 8],
                path_n: 0,
                accel: Fixed::ZERO,
                sway: Fixed::ZERO,
                delay: Fixed::ZERO,
            });
        }
    }

    /// Full-featured enemy hit: armor, knockback, status, life steal, explosion, chain.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn damage_enemy(
        &mut self,
        idx: usize,
        amount: Fixed,
        crit: bool,
        weapon: Option<WeaponId>,
        knockback: Fixed,
        burn: Fixed,
        chill: Fixed,
        chain: u8,
        explosion: Fixed,
        from_x: Fixed,
        from_y: Fixed,
    ) {
        if idx >= self.enemies.len() || !self.enemies[idx].alive || amount <= Fixed::ZERO {
            return;
        }
        let armor = self.enemies[idx].kind.def().armor;
        let dmg = amount * armor_multiplier(armor);
        let (x, y, uid, kb_resist) = (
            self.enemies[idx].x,
            self.enemies[idx].y,
            self.enemies[idx].uid,
            self.enemies[idx].kind.def().knockback_resist,
        );
        let dmg = if self.is_vulnerable(uid) {
            dmg * Fixed::from_ratio(5, 4)
        } else {
            dmg
        };
        self.enemies[idx].hp -= dmg;
        self.enemies[idx].hit_flash = Fixed::from_ratio(3, 20);
        self.damage_dealt += dmg;
        if knockback > Fixed::ZERO {
            let d = dist(from_x, from_y, x, y).max(Fixed::ONE);
            let push =
                knockback * (Fixed::ONE - kb_resist).max(Fixed::ZERO) * Fixed::from_ratio(3, 50);
            self.enemies[idx].x = (x + (x - from_x) / d * push).clamp(Fixed::ZERO, super::ARENA_W);
            self.enemies[idx].y = (y + (y - from_y) / d * push).clamp(Fixed::ZERO, super::ARENA_H);
        }
        let burn = burn
            + if self.has_effect(ItemEffect::BurnOnHit) {
                Fixed::from_int(3)
            } else {
                Fixed::ZERO
            };
        let chill = chill
            + if self.has_effect(ItemEffect::ChillOnHit) {
                Fixed::from_ratio(2, 5)
            } else {
                Fixed::ZERO
            };
        let applied_burn = burn > Fixed::ZERO;
        let applied_chill = chill > Fixed::ZERO;
        if applied_burn {
            self.enemies[idx].burn = Fixed::from_int(3);
            self.enemies[idx].burn_dps = burn;
        }
        if applied_chill {
            self.enemies[idx].chill = Fixed::from_int(2);
        }
        if applied_burn || applied_chill {
            self.emit(SimEvent::StatusApplied {
                uid,
                burn: applied_burn,
                chill: applied_chill,
            });
        }
        let ls = Fixed::from_int(self.stat(Stat::LifeSteal)) / 100;
        if ls > Fixed::ZERO && self.rng.chance(ls) {
            self.heal_player(Fixed::ONE);
            self.emit(SimEvent::PlayerHealed { amount: Fixed::ONE });
        }
        self.emit(SimEvent::EnemyHit {
            uid,
            x,
            y,
            amount: dmg,
            crit,
            weapon,
        });
        if explosion > Fixed::ZERO {
            self.explode(x, y, explosion, amount * 3 / 5, weapon);
        }
        if chain > 0 {
            self.chain_lightning(idx, chain, amount / 2, weapon);
        }
        // 甩锅: pass half the hit on to a nearby enemy.
        if self.has_effect(ItemEffect::BuckPass) {
            let mut best = usize::MAX;
            let mut best_d = Fixed::from_int(140);
            for (j, e) in self.enemies.iter().enumerate() {
                if j == idx || !e.alive {
                    continue;
                }
                let d = dist(x, y, e.x, e.y);
                if d < best_d {
                    best_d = d;
                    best = j;
                }
            }
            if best != usize::MAX {
                self.apply_direct_damage(best, dmg / 2, false, weapon);
            }
        }
        // 祖传Bug: the ancestral bug occasionally bites back (never during cinematics).
        if !self.cinematic
            && self.has_effect(ItemEffect::LegacyBug)
            && self.rng.chance(Fixed::from_ratio(1, 25))
        {
            self.player.hp = (self.player.hp - Fixed::ONE).max(Fixed::ZERO);
            self.emit(SimEvent::PlayerHit {
                amount: Fixed::ONE,
                x: self.player.x,
                y: self.player.y,
            });
        }
    }

    fn chain_lightning(
        &mut self,
        from_idx: usize,
        chains: u8,
        damage: Fixed,
        weapon: Option<WeaponId>,
    ) {
        let mut hit = [0u32; 8];
        let mut n = 1usize;
        hit[0] = self.enemies[from_idx].uid;
        let mut current = from_idx;
        let mut remaining = chains;
        while remaining > 0 && n < hit.len() {
            let (cx, cy) = (self.enemies[current].x, self.enemies[current].y);
            let mut best = usize::MAX;
            let mut best_d = Fixed::from_int(160);
            for (j, e) in self.enemies.iter().enumerate() {
                if !e.alive {
                    continue;
                }
                if hit[..n].contains(&e.uid) {
                    continue;
                }
                let d = dist(cx, cy, e.x, e.y);
                if d < best_d {
                    best_d = d;
                    best = j;
                }
            }
            if best == usize::MAX {
                break;
            }
            let (nx, ny) = (self.enemies[best].x, self.enemies[best].y);
            self.emit(SimEvent::Chain {
                x0: cx,
                y0: cy,
                x1: nx,
                y1: ny,
            });
            self.apply_direct_damage(best, damage, false, weapon);
            hit[n] = self.enemies[best].uid;
            n += 1;
            current = best;
            remaining -= 1;
        }
    }
}
