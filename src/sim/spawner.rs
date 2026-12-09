//! Wave spawning: budget-driven spawn telegraphs, boss entry, hazard resolution.

use mirui::types::Fixed;

use super::pickups::{Hazard, HazardKind};
use super::{ARENA_H, ARENA_W, MAX_ENEMIES, MAX_HAZARDS, Sim, SimEvent, dist};
use crate::data::EnemyId;
use mirui::types::Fixed64;

/// Spawn-point cost of an enemy, derived from its threat.
pub fn spawn_cost(kind: EnemyId) -> Fixed {
    let def = kind.def();
    Fixed::ONE + def.hp * Fixed::from_ratio(3, 100) + def.damage * Fixed::from_ratio(2, 25)
}

impl Sim {
    /// Queue the current wave's boss telegraph (used by tests and shot scenes).
    pub fn summon_boss(&mut self) {
        self.boss_pending = true;
    }

    pub(crate) fn update_spawner(&mut self, dt: Fixed) {
        let wdef = self.wave_def();
        if self.cinematic {
            return;
        }
        if self.boss_pending {
            if let Some(boss) = wdef.boss {
                let (x, y) = self.edge_point();
                let r = boss.def().radius;
                self.add_hazard(Hazard {
                    x,
                    y,
                    radius: r,
                    delay: Fixed::ONE,
                    total: Fixed::ONE,
                    damage: Fixed::ZERO,
                    kind: HazardKind::Spawn(boss, false),
                    sky: None,
                    palm: false,
                });
            }
            self.boss_pending = false;
        }
        let budget = Fixed64::from_fixed(wdef.budget) * Fixed64::from_fixed(dt) + self.spawn_frac;
        let whole = budget.to_fixed();
        self.spawn_frac = budget - Fixed64::from_fixed(whole);
        self.spawn_accum += whole;
        let mut pending = self
            .hazards
            .iter()
            .filter(|h| matches!(h.kind, HazardKind::Spawn(..)))
            .count();
        loop {
            if self.enemies.len() + pending >= MAX_ENEMIES {
                break;
            }
            let Some(&picked) = self.rng.weighted(wdef.pool) else {
                break;
            };
            let cost = spawn_cost(picked);
            if self.spawn_accum < cost {
                break;
            }
            self.spawn_accum -= cost;
            // Guarantee a meme guest on waves 1-3 by re-skinning the first
            // basic enemy as its meme counterpart. Each guest is stat- and
            // behavior-identical to the enemy it replaces (MilkFrog=Chaser,
            // Hakimi=Runner, same collision radius), so the relabel consumes no
            // extra RNG and leaves the tuned balance and view models untouched.
            let mut kind = picked;
            if self.wave <= 3 && !self.early_meme_done {
                let guest = match picked {
                    EnemyId::Chaser => Some(EnemyId::MilkFrog),
                    EnemyId::Runner => Some(EnemyId::Hakimi),
                    _ => None,
                };
                if let Some(g) = guest {
                    kind = g;
                    self.early_meme_done = true;
                }
            }
            let debt_elite_bonus = if self.debt.pct >= 30 {
                Fixed::from_ratio(2, 25)
            } else {
                Fixed::ZERO
            };
            let elite = self.rng.chance(wdef.elite_chance + debt_elite_bonus);
            let (x, y) = self.edge_point();
            let r = kind.def().radius;
            self.add_hazard(Hazard {
                x,
                y,
                radius: r,
                delay: Fixed::from_ratio(4, 5),
                total: Fixed::from_ratio(4, 5),
                damage: Fixed::ZERO,
                kind: HazardKind::Spawn(kind, elite),
                sky: None,
                palm: false,
            });
            pending += 1;
        }
    }

    /// A point just inside a random arena edge.
    pub(crate) fn edge_point(&mut self) -> (Fixed, Fixed) {
        let side = self.rng.below(4);
        let t = self.rng.next_fixed();
        match side {
            0 => (t * ARENA_W, Fixed::from_int(20)),
            1 => (t * ARENA_W, ARENA_H - Fixed::from_int(20)),
            2 => (Fixed::from_int(20), t * ARENA_H),
            _ => (ARENA_W - Fixed::from_int(20), t * ARENA_H),
        }
    }

    pub(crate) fn add_hazard(&mut self, h: Hazard) {
        if self.hazards.len() < MAX_HAZARDS {
            self.hazards.push(h);
        }
    }

    pub(crate) fn update_hazards(&mut self, dt: Fixed) {
        let mut i = 0;
        while i < self.hazards.len() {
            self.hazards[i].delay -= dt;
            if self.hazards[i].delay > Fixed::ZERO {
                i += 1;
                continue;
            }
            let h = self.hazards[i];
            match h.kind {
                HazardKind::Spawn(kind, elite) => {
                    self.spawn_enemy(kind, h.x, h.y, elite);
                }
                HazardKind::Laugh => {
                    let d = dist(self.player.x, self.player.y, h.x, h.y);
                    if !self.cinematic && d <= h.radius + self.player.radius {
                        self.hurt_player(h.damage, h.x, h.y);
                        // The laugh shockwave shoves the player away from the frog.
                        let (bw, bh) = self.world_bounds();
                        let (old_x, old_y) = (self.player.x, self.player.y);
                        let dd = d.max(Fixed::from_ratio(1, 4));
                        let push = Fixed::from_int(12);
                        let kx = (old_x - h.x) / dd * push;
                        let ky = (old_y - h.y) / dd * push;
                        self.player.x =
                            (old_x + kx).clamp(self.player.radius, bw - self.player.radius);
                        self.player.y =
                            (old_y + ky).clamp(self.player.radius, bh - self.player.radius);
                        self.clamp_player_to_tower(old_x, old_y);
                    }
                    self.emit(SimEvent::Explosion {
                        x: h.x,
                        y: h.y,
                        radius: h.radius,
                    });
                }
                _ => {
                    let d = dist(self.player.x, self.player.y, h.x, h.y);
                    let shielded_by_approval =
                        matches!(h.kind, HazardKind::BossRing | HazardKind::Slam)
                            && self.player_in_approval_zone();
                    if !self.cinematic
                        && !shielded_by_approval
                        && d <= h.radius + self.player.radius
                    {
                        self.hurt_player(h.damage, h.x, h.y);
                        if h.palm {
                            let (bw, bh) = self.world_bounds();
                            let (old_x, old_y) = (self.player.x, self.player.y);
                            let dd = d.max(Fixed::from_ratio(1, 4));
                            let pull = Fixed::from_int(6);
                            let kx = (h.x - old_x) / dd * pull;
                            let ky = (h.y - old_y) / dd * pull;
                            self.player.x =
                                (old_x + kx).clamp(self.player.radius, bw - self.player.radius);
                            self.player.y =
                                (old_y + ky).clamp(self.player.radius, bh - self.player.radius);
                            self.clamp_player_to_tower(old_x, old_y);
                        }
                    }
                    self.emit(SimEvent::Explosion {
                        x: h.x,
                        y: h.y,
                        radius: h.radius,
                    });
                }
            }
            self.hazards.swap_remove(i);
        }
    }
}
