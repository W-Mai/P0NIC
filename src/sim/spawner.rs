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
            if self.mode == super::RunMode::BossRush {
                // 4-variant seed rotation drawing from ALL 12 standard Bosses while
                // guaranteeing Wave 1 = TheDeadline and 2+ Meme Bosses on every run!
                let v = (self.config.seed % 4) as usize;
                let lineup: &[EnemyId] = match self.wave {
                    1 => &[EnemyId::TheDeadline],
                    2 => match v {
                        0 | 2 => &[EnemyId::KunIdol],
                        _ => &[EnemyId::Butcher],
                    },
                    3 => match v {
                        1 | 2 => &[EnemyId::MilkFrogKing],
                        _ => &[EnemyId::ScopeCreep],
                    },
                    4 => match v {
                        0 => &[EnemyId::Brood],
                        1 => &[EnemyId::MergeHell],
                        2 => &[EnemyId::TheBurnout],
                        _ => &[EnemyId::MilkFrogKing],
                    },
                    5 => match v {
                        0 | 3 => &[EnemyId::PieChartOverlord],
                        1 => &[EnemyId::TheBurnout],
                        _ => &[EnemyId::Golem],
                    },
                    _ => match v {
                        0 => &[EnemyId::ProdOutage, EnemyId::Golem],
                        1 => &[EnemyId::PieChartOverlord, EnemyId::Tyrant],
                        2 => &[EnemyId::MergeHell, EnemyId::ProdOutage],
                        _ => &[EnemyId::KunIdol, EnemyId::Tyrant],
                    },
                };
                for (bi, &boss) in lineup.iter().enumerate() {
                    let bx = if lineup.len() > 1 {
                        if bi == 0 {
                            ARENA_W * Fixed::from_ratio(1, 4)
                        } else {
                            ARENA_W * Fixed::from_ratio(3, 4)
                        }
                    } else {
                        ARENA_W * Fixed::HALF
                    };
                    let by = Fixed::from_int(180);
                    let r = boss.def().radius;
                    self.add_hazard(Hazard {
                        x: bx,
                        y: by,
                        radius: r,
                        delay: Fixed::ONE,
                        total: Fixed::ONE,
                        damage: Fixed::ZERO,
                        kind: HazardKind::Spawn(boss, false),
                        sky: None,
                        palm: false,
                        prop_ambush: false,
                    });
                }
            } else if let Some(base_boss) = wdef.boss {
                // Classic mid-boss waves (W9, W12, W17) rotate in the 3 Meme Bosses by seed
                // while keeping W5/W10/W15/W20 Act Boss anchors untouched!
                let swap = ((self.config.seed ^ u64::from(self.wave)) & 1) == 1;
                let boss = if swap {
                    match self.wave {
                        9 => EnemyId::KunIdol,
                        12 => EnemyId::MilkFrogKing,
                        17 => EnemyId::PieChartOverlord,
                        _ => base_boss,
                    }
                } else {
                    base_boss
                };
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
                    prop_ambush: false,
                });
            }
            self.boss_pending = false;
        }
        // While the scheduled boss is up, keep the base budget, danger and
        // final surge, but give its attacks space instead of refilling every
        // gap the player opens. Restore crowd pressure when it falls.
        let in_boss_fight = wdef.boss.is_some() && self.boss_uid.is_some();
        let wave_mult = if in_boss_fight {
            Fixed::ONE
        } else if self.wave >= 15 {
            Fixed::from_ratio(165, 100)
        } else if self.wave >= 10 {
            Fixed::from_ratio(135, 100)
        } else if self.wave >= 6 {
            Fixed::from_ratio(115, 100)
        } else {
            Fixed::ONE
        };
        let danger_mult = super::stats::spawn_rate_for_danger(self.config.danger);
        let climax_mult = if self.wave >= 6
            && self.wave_len > Fixed::ZERO
            && self.wave_time >= self.wave_len * Fixed::from_ratio(65, 100)
        {
            Fixed::from_ratio(13, 10)
        } else {
            Fixed::ONE
        };
        let mut pending = self
            .hazards
            .iter()
            .filter(|h| matches!(h.kind, HazardKind::Spawn(..)))
            .count();
        let floor_target = (4 + (self.wave / 3) as usize).min(12);
        let drought_mult = if !in_boss_fight
            && self.wave >= 8
            && self.enemies.len() + pending < floor_target
            && self.wave_len - self.wave_time >= Fixed::from_int(4)
        {
            Fixed::from_ratio(3, 2)
        } else {
            Fixed::ONE
        };
        let mut eff_rate = wdef.budget * wave_mult * danger_mult * climax_mult * drought_mult;
        if self.mode == super::RunMode::BossRush {
            eff_rate = eff_rate * Fixed::from_ratio(35, 100);
        }
        let budget = Fixed64::from_fixed(eff_rate) * Fixed64::from_fixed(dt) + self.spawn_frac;
        let whole = budget.to_fixed();
        self.spawn_frac = budget - Fixed64::from_fixed(whole);
        self.spawn_accum += whole;
        // Keep active Classic crowd readable & blazing fast well below MAX_ENEMIES.
        let classic_cap = if self.wave >= 10 { 96 } else { MAX_ENEMIES };
        loop {
            if self.enemies.len() + pending >= classic_cap || self.hazards.len() >= MAX_HAZARDS {
                break;
            }
            // Re-rolling every frame spends a tank's budget on the first
            // cheap enemy we can afford. The bias gets worse at higher Hz.
            let Some(picked) = self
                .next_spawn
                .or_else(|| self.rng.weighted(wdef.pool).copied())
            else {
                break;
            };
            // Count the telegraph too. There can be only one of each clock,
            // and no new clock competing with a contract boss.
            let picked = if picked.is_clock()
                && (self.boss_uid.is_some()
                    || self.enemies.iter().any(|e| e.alive && e.kind == picked)
                    || self
                        .hazards
                        .iter()
                        .any(|h| matches!(h.kind, HazardKind::Spawn(k, _) if k == picked)))
            {
                EnemyId::Shooter
            } else {
                picked
            };
            let cost = spawn_cost(picked);
            if self.spawn_accum < cost {
                self.next_spawn = Some(picked);
                break;
            }
            self.next_spawn = None;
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
            let mut elite_chance = wdef.elite_chance + debt_elite_bonus;
            if self.kpi_protocol.has(super::KpiProtocol::ELITE_QUOTA) {
                elite_chance = (elite_chance * Fixed::from_int(2)).min(Fixed::ONE);
            }
            let elite = self.rng.chance(elite_chance);
            let r = kind.def().radius
                * if elite {
                    super::enemies::ELITE_SCALE
                } else {
                    Fixed::ONE
                };
            let (x, y) = if kind.is_clock() {
                let Some(spot) = self.clock_entry(r) else {
                    // A mobile shooter can enter from the edge. Reprice it
                    // through the normal budget instead of forcing a clock
                    // into furniture or right on top of the player.
                    self.spawn_accum += cost;
                    self.next_spawn = Some(EnemyId::Shooter);
                    continue;
                };
                spot
            } else {
                self.wave_entry()
            };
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
                prop_ambush: false,
            });
            pending += 1;

            // Wave 8+: form cohesive 3-unit flanking squads for fodder mobs instead of
            // isolated 1-by-1 trickles — deeply satisfying to cleave without random spam!
            let squad_fodder = matches!(
                kind,
                EnemyId::Chaser
                    | EnemyId::Runner
                    | EnemyId::Swarm
                    | EnemyId::BigSwarm
                    | EnemyId::MilkFrog
                    | EnemyId::Hakimi
                    | EnemyId::Malou
            );
            if self.wave >= 8
                && !elite
                && squad_fodder
                && self.enemies.len() + pending + 2 <= classic_cap
                && self.hazards.len() + 2 <= MAX_HAZARDS
                && self.rng.chance(Fixed::from_ratio(45, 100))
            {
                let wing_cost = cost * Fixed::from_ratio(3, 4);
                for side in [-1i32, 1i32] {
                    if self.spawn_accum < wing_cost {
                        break;
                    }
                    self.spawn_accum -= wing_cost;
                    let sx = (x + Fixed::from_int(side * 34))
                        .clamp(Fixed::from_int(20), ARENA_W - Fixed::from_int(20));
                    let sy = (y + Fixed::from_int(-side * 24))
                        .clamp(Fixed::from_int(20), ARENA_H - Fixed::from_int(20));
                    self.add_hazard(Hazard {
                        x: sx,
                        y: sy,
                        radius: r,
                        delay: Fixed::from_ratio(4, 5),
                        total: Fixed::from_ratio(4, 5),
                        damage: Fixed::ZERO,
                        kind: HazardKind::Spawn(kind, false),
                        sky: None,
                        palm: false,
                        prop_ambush: false,
                    });
                    pending += 1;
                }
            }
        }
    }

    /// A stationary foe placed on a distant edge would spend the wave
    /// shooting out of play. Telegraph an interior position off the hero's
    /// axes, outside melee range and away from the other clock.
    fn clock_entry(&mut self, radius: Fixed) -> Option<(Fixed, Fixed)> {
        let f = Fixed::from_int;
        let start = self.rng.below(8);
        let offset = self.rng.range(f(72), f(168));
        let (px, py) = (self.player.x, self.player.y);
        // In a corner, only two orientations may be inside the arena.
        // Try a second arc without consuming extra random draws.
        for (far, near) in [(f(288), offset), (f(368), f(80)), (f(352), f(176))] {
            for i in 0..8 {
                let side = (start + i) % 8;
                let (a, b) = if side < 4 { (far, near) } else { (near, far) };
                let x = px + if side & 1 == 0 { a } else { -a };
                let y = py + if side & 2 == 0 { b } else { -b };
                if self.clock_spot_clear(x, y, radius) {
                    return Some((x, y));
                }
            }
        }
        None
    }

    fn clock_spot_clear(&self, x: Fixed, y: Fixed, radius: Fixed) -> bool {
        let margin = Fixed::from_int(48);
        if x < margin || x > ARENA_W - margin || y < margin || y > ARENA_H - margin {
            return false;
        }
        let nearby = |ox, oy| dist(x, y, ox, oy) < Fixed::from_int(128);
        !self
            .enemies
            .iter()
            .any(|e| e.alive && e.kind.is_clock() && nearby(e.x, e.y))
            && !self.hazards.iter().any(|h| {
                matches!(h.kind, HazardKind::Spawn(k, _) if k.is_clock()) && nearby(h.x, h.y)
            })
            && !self
                .world_props
                .props
                .iter()
                .any(|p| p.blocks_actor() && dist(x, y, p.x, p.y) < p.radius + radius)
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
            if let HazardKind::Field(event) = self.hazards[i].kind {
                if self.tick_field(i, event, dt) {
                    self.hazards.swap_remove(i);
                } else {
                    i += 1;
                }
                continue;
            }
            if self.cinematic && matches!(self.hazards[i].kind, HazardKind::Intercept(_)) {
                i += 1;
                continue;
            }
            self.hazards[i].delay -= dt;
            if self.hazards[i].delay > Fixed::ZERO {
                i += 1;
                continue;
            }
            let h = self.hazards[i];
            match h.kind {
                HazardKind::Spawn(kind, elite) => {
                    let uid = self.spawn_enemy(kind, h.x, h.y, elite);
                    if h.prop_ambush
                        && uid != 0
                        && let Some(idx) = self.enemies.iter().position(|e| e.uid == uid)
                    {
                        self.enemies[idx].prop_ambush = true;
                        if self.tower.active && self.tower.active_combat_room.is_none() {
                            let r = self.enemies[idx].radius;
                            let (sx, sy) = self.floor_drop(h.x, h.y, r);
                            self.enemies[idx].x = sx;
                            self.enemies[idx].y = sy;
                        }
                    }
                }
                HazardKind::Laugh => {
                    let d = dist(self.player.x, self.player.y, h.x, h.y);
                    if !self.cinematic && d <= h.radius + self.player.radius {
                        if self.player_in_approval_zone() {
                            self.trigger_approval_block();
                        } else {
                            self.hurt_from(super::Threat::Area(h), h.damage, h.x, h.y);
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
                    }
                    self.emit(SimEvent::Explosion {
                        x: h.x,
                        y: h.y,
                        radius: h.radius,
                        friendly: false,
                    });
                }
                _ => {
                    let d = dist(self.player.x, self.player.y, h.x, h.y);
                    let shielded_by_approval = matches!(
                        h.kind,
                        HazardKind::BossRing
                            | HazardKind::Slam
                            | HazardKind::Explosion
                            | HazardKind::Intercept(_)
                    ) && self.player_in_approval_zone();
                    if !self.cinematic
                        && h.reaches(self.mobility())
                        && d <= h.radius + self.player.radius
                    {
                        if shielded_by_approval {
                            self.trigger_approval_block();
                        } else {
                            self.hurt_from(super::Threat::Area(h), h.damage, h.x, h.y);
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
                    }
                    self.emit(SimEvent::Explosion {
                        x: h.x,
                        y: h.y,
                        radius: h.radius,
                        friendly: false,
                    });
                    if h.kind == HazardKind::Slam && h.sky.is_none() && !h.palm {
                        // Ground magma fissures & seismic quakes crush destructible office furniture!
                        self.boss_bulldoze_furniture(h.x, h.y, h.radius);
                    }
                    if h.kind == HazardKind::Slam
                        && h.sky == Some(crate::data::SkyKind::Sword)
                        && self.enemies.iter().any(|e| {
                            e.alive
                                && e.hp > Fixed::ZERO
                                && e.boss_role == super::BossRole::Standard
                                && e.kind == EnemyId::Tyrant
                        })
                    {
                        // Tyrant's Judgment Swords plant into the floor on impact for crimson recall!
                        self.plant_judgment_sword(h.x, h.y);
                    }
                    if h.kind == HazardKind::Spore
                        && h.radius >= Fixed::from_int(50)
                        && h.damage > Fixed::ZERO
                    {
                        let aim = Fixed::atan2(self.player.y - h.y, self.player.x - h.x);
                        let vdmg = h.damage * Fixed::HALF;
                        for k in -1..=1i32 {
                            self.spawn_enemy_shot(
                                h.x,
                                h.y,
                                aim + Fixed::from_ratio(k * 11, 20),
                                Fixed::from_int(220),
                                vdmg,
                                super::ProjStyle::Venom,
                            );
                        }
                    }
                }
            }
            self.hazards.swap_remove(i);
            if let HazardKind::Intercept(uid) = h.kind {
                self.counter_strike(uid, h);
            }
        }
    }
}
