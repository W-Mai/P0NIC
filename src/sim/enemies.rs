//! Enemy instances, AI behavior state machines, death and loot.

use mirui::types::Fixed;

use super::boss_ai::{BossNodeKind, BossRole};
use super::pickups::{Hazard, HazardKind};
use super::projectiles::ProjStyle;
use super::props::SurfaceKind;
use super::{MAX_ENEMIES, Sim, SimEvent, dist};
use crate::data::{ClockPattern, EnemyBehavior, EnemyId, SkyKind};

pub(crate) const ELITE_SCALE: Fixed = Fixed::from_ratio(13, 10);
/// Telegraph windup before a boss bull-rush charge launches.
pub(crate) const BOSS_CHARGE_WINDUP: Fixed = Fixed::from_ratio(11, 20);
/// Snappier re-aim telegraph between chained rushes in a multi-hit combo.
pub(crate) const BOSS_CHARGE_CHAIN_WINDUP: Fixed = Fixed::from_ratio(9, 25);
/// Active high-velocity travel window for a boss bull-rush charge.
pub(crate) const BOSS_CHARGE_DURATION: Fixed = Fixed::from_ratio(31, 50);
/// Horizontal air speed for MilkFrogKing's parabolic high-arc frog leap (`~235u` jump).
pub(crate) const FROG_LEAP_SPEED: Fixed = Fixed::from_int(380);
/// Brief recovery pause after a boss bull-rush charge ends.
pub(crate) const BOSS_CHARGE_RECOVER: Fixed = Fixed::from_ratio(21, 50);
/// Spatial rift telegraph duration before a boss blink materializes.
pub(crate) const BOSS_BLINK_WINDUP: Fixed = Fixed::from_ratio(11, 20);
/// Brief arrival recovery after a boss blink materializes.
pub(crate) const BOSS_BLINK_RECOVER: Fixed = Fixed::from_ratio(7, 25);
/// Readable materialize telegraph window for enemies arriving inside a Tower combat room
/// (no contact damage, movement, or shots while materializing).
pub(crate) const TOWER_SPAWN_TELEGRAPH: Fixed = Fixed::from_ratio(17, 20);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AiState {
    Spawning,
    Chase,
    Windup,
    Dash,
    Recover,
    Shoot,
    Burrowed,
    Emerge,
    Flee,
    Idle,
    Laugh,
    /// Boss spatial-rift teleport windup; target world point lives in `(dash_x, dash_y)`.
    Blink,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Enemy {
    pub uid: u32,
    pub kind: EnemyId,
    pub x: Fixed,
    pub y: Fixed,
    pub vx: Fixed,
    pub vy: Fixed,
    /// Decaying velocity impulse applied by weapon knockback (transient, zeroed on checkpoint load).
    pub kb_vx: Fixed,
    pub kb_vy: Fixed,
    pub hp: Fixed,
    pub max_hp: Fixed,
    pub radius: Fixed,
    pub facing: Fixed,
    pub elite: bool,
    pub state: AiState,
    pub state_time: Fixed,
    pub attack_cd: Fixed,
    pub hit_flash: Fixed,
    pub burn: Fixed,
    pub burn_dps: Fixed,
    pub chill: Fixed,
    pub anim: Fixed,
    pub phase: u8,
    pub dash_x: Fixed,
    pub dash_y: Fixed,
    pub alive: bool,
    /// Special encounter role (Standard, DebtCollector, MergeIncoming, Undefined404).
    pub boss_role: BossRole,
    /// Golden BSOD Stagger posture buildup (`0..=100`).
    pub posture: Fixed,
    /// Remaining BSOD vulnerability and freeze.
    pub stagger_timer: Fixed,
    /// Number of times this boss has already been staggered (scales next threshold +15%).
    pub stagger_count: u8,
    /// Spent damage budget, replenished continuously while fighting.
    pub dps_window: Fixed,
    /// Brief 0.45s phase-gate invulnerability window on crossing a boss's phase threshold.
    pub phase_invuln: Fixed,
    /// Remaining charges in the current chained boss rush combo (`3..=1` for Butcher P2+).
    pub charge_combo: u8,
    /// Total charges in the current chained boss rush combo (`3` for Butcher P2+, `1` normal).
    pub charge_total: u8,
    /// True when this foe emerged from a smashed office prop ambush (awards bonus kill bounty).
    pub prop_ambush: bool,
    /// Origin 6-Ring slot (`0..MAX_WEAPONS`) that applied current `burn`, or `NO_RING_SLOT`.
    pub burn_slot: u8,
}

impl Enemy {
    /// Active `(step, total)` for a multi-hit chained charge combo (e.g. Butcher P2 1/3..3/3).
    pub fn charge_step(&self) -> Option<(u8, u8)> {
        (self.charge_total > 1
            && self.charge_combo > 0
            && matches!(self.state, AiState::Windup | AiState::Dash))
        .then(|| {
            let done = self.charge_total.saturating_sub(self.charge_combo);
            (
                done.saturating_add(1).min(self.charge_total),
                self.charge_total,
            )
        })
    }

    /// Telegraph windup duration for the active charge (snappier on chained follow-up dashes).
    pub(crate) fn charge_windup(&self) -> Fixed {
        if self.charge_total > 1 && self.charge_combo < self.charge_total {
            BOSS_CHARGE_CHAIN_WINDUP
        } else {
            BOSS_CHARGE_WINDUP
        }
    }
    /// The public tell is also the only advance information the bot gets.
    pub(crate) fn clock_warning(&self) -> Option<ClockPattern> {
        let EnemyBehavior::Clock(pattern) = self.kind.def().behavior else {
            return None;
        };
        (self.alive
            && self.hp > Fixed::ZERO
            && self.attack_cd > Fixed::ZERO
            && self.attack_cd <= ClockPattern::WARNING)
            .then_some(pattern)
    }
}

impl Sim {
    /// Spawn an enemy with wave/danger/elite scaling. Returns its uid (0 if full).
    pub(crate) fn spawn_enemy(&mut self, kind: EnemyId, x: Fixed, y: Fixed, elite: bool) -> u32 {
        if self.enemies.len() >= MAX_ENEMIES {
            return 0;
        }
        self.meta.record_enemy_seen(kind);
        let def = kind.def();
        let wdef = self.wave_def();
        let danger = self.config.danger;
        let gamble_hp = if !self.tower.active
            && self.route_fork.progress.enabled
            && self.route_fork.active == super::RouteForkKind::CapitalGamble
        {
            Fixed::from_ratio(13, 10)
        } else {
            Fixed::ONE
        };
        let lap_hp = if self.tower.active && self.tower.lap > 0 {
            let base_lap = Fixed::ONE
                + Fixed::from_int(i32::from(self.tower.lap)) * Fixed::from_ratio(48, 100);
            if self.endless_lap_mutator() == Some(super::EndlessMutator::InfiniteSprint) {
                let extra = i32::from(self.tower.lap.saturating_sub(3)).min(20);
                base_lap * (Fixed::ONE + Fixed::from_int(extra) * Fixed::from_ratio(12, 100))
            } else {
                base_lap
            }
        } else {
            Fixed::ONE
        };
        // Tower floor scaling keeps 1F fair for starter kits while preventing
        // mid/late floors (3F–B2) from melting instantly to compounded builds.
        let tower_mob_hp = if self.tower.active {
            match self.tower.floor {
                0 | 1 => Fixed::ONE,
                2 => Fixed::from_ratio(124, 100),
                3 => Fixed::from_ratio(155, 100),
                4 => Fixed::from_ratio(190, 100),
                5 => Fixed::from_ratio(225, 100),
                6 => Fixed::from_ratio(245, 100),
                _ => Fixed::from_ratio(260, 100),
            }
        } else {
            Fixed::ONE
        };
        // Standard floor bosses climb strongly in base `def.hp` (1850 -> 13800),
        // paired with a measured floor curve and `boss_gear_factor()` (0.95x..2.65x).
        let tower_boss_hp = if self.tower.active {
            match self.tower.floor {
                0 | 1 => Fixed::ONE,
                2 => Fixed::from_ratio(115, 100),
                3 => Fixed::from_ratio(125, 100),
                4 => Fixed::from_ratio(135, 100),
                _ => Fixed::from_ratio(145, 100),
            }
        } else {
            Fixed::ONE
        };
        let hp = if def.boss {
            // A late Classic encounter draws a different loadout from the
            // same boss guarding the very first tower floor.
            let classic = if self.tower.active {
                tower_boss_hp
            } else {
                match kind {
                    EnemyId::TheDeadline => Fixed::from_ratio(3, 2),
                    EnemyId::ScopeCreep | EnemyId::MergeHell => Fixed::from_ratio(7, 5),
                    EnemyId::TheBurnout | EnemyId::ProdOutage | EnemyId::Tyrant => {
                        Fixed::from_ratio(6, 5)
                    }
                    _ => Fixed::ONE,
                }
            };
            def.hp
                * classic
                * lap_hp
                * super::stats::boss_hp_for_danger(danger)
                * self.boss_gear_factor()
                * self.protocol_boss_hp_mult()
        } else {
            def.hp
                * wdef.hp_mult
                * tower_mob_hp
                * lap_hp
                * gamble_hp
                * super::stats::mob_hp_for_danger(danger)
                * if elite {
                    Fixed::from_ratio(5, 2)
                } else {
                    Fixed::ONE
                }
        };
        let radius = def.radius * if elite { ELITE_SCALE } else { Fixed::ONE };
        let (x, y) = self.spawn_position(x, y, radius);
        let uid = self.next_uid;
        self.next_uid += 1;
        self.enemies.push(Enemy {
            uid,
            kind,
            x,
            y,
            vx: Fixed::ZERO,
            vy: Fixed::ZERO,
            kb_vx: Fixed::ZERO,
            kb_vy: Fixed::ZERO,
            hp,
            max_hp: hp,
            radius,
            facing: Fixed::ZERO,
            elite,
            state: AiState::Spawning,
            state_time: Fixed::ZERO,
            // Leave a full readable warning after materialising. Clocks
            // arriving together start on different beats, and ordinary foes
            // stagger their opening shots (`0.6s..1.2s`) instead of volleying in unison.
            attack_cd: match def.behavior {
                EnemyBehavior::Clock(ClockPattern::Cross) => Fixed::from_ratio(5, 4),
                EnemyBehavior::Clock(ClockPattern::Skew) => Fixed::from_ratio(33, 20),
                _ if def.boss => Fixed::ZERO,
                _ => Fixed::from_ratio(6 + (uid % 7) as i32, 10),
            },
            hit_flash: Fixed::ZERO,
            burn: Fixed::ZERO,
            burn_dps: Fixed::ZERO,
            chill: Fixed::ZERO,
            anim: Fixed::ZERO,
            phase: 0,
            dash_x: Fixed::ZERO,
            dash_y: Fixed::ZERO,
            alive: true,
            boss_role: BossRole::Standard,
            posture: Fixed::ZERO,
            stagger_timer: Fixed::ZERO,
            stagger_count: 0,
            dps_window: Fixed::ZERO,
            phase_invuln: Fixed::ZERO,
            charge_combo: 0,
            charge_total: 0,
            prop_ambush: false,
            burn_slot: super::NO_RING_SLOT,
        });
        let idx = self.enemies.len() - 1;
        self.spell_cd[idx] = Fixed::ZERO;
        self.emit(SimEvent::EnemySpawned { uid, kind, x, y });
        if def.boss {
            let has_other_boss = self
                .boss_uid
                .is_some_and(|buid| self.enemies.iter().any(|e| e.alive && e.uid == buid));
            if !has_other_boss {
                self.boss_arena.clear_arena();
                self.boss_uid = Some(uid);
            }
            if kind == EnemyId::PieChartOverlord {
                self.init_pie_arena();
            } else if kind == EnemyId::KunIdol {
                self.init_kun_spotlight();
            }
            self.emit(SimEvent::BossSpawned { kind });
        }
        uid
    }

    pub(crate) fn enemy_damage(&self, e: &Enemy) -> Fixed {
        let def = e.kind.def();
        let wdef = self.wave_def();
        let lap_dmg = if self.tower.active && self.tower.lap > 0 {
            Fixed::ONE + Fixed::from_int(i32::from(self.tower.lap)) * Fixed::from_ratio(18, 100)
        } else {
            Fixed::ONE
        };
        let tower_dmg = if self.tower.active {
            match self.tower.floor {
                0 | 1 => Fixed::ONE,
                2 => Fixed::from_ratio(108, 100),
                3 => Fixed::from_ratio(118, 100),
                4 => Fixed::from_ratio(128, 100),
                _ => Fixed::from_ratio(138, 100),
            }
        } else {
            Fixed::ONE
        };
        def.damage
            * wdef.dmg_mult
            * tower_dmg
            * lap_dmg
            * super::stats::enemy_dmg_for_danger(self.config.danger)
            * if e.elite {
                Fixed::from_ratio(3, 2)
            } else {
                Fixed::ONE
            }
    }

    /// Apply movement while the previous position is still a valid fallback.
    /// The room's next tick is too late for contacts, drawing and checkpoints.
    pub(super) fn move_enemy_to(&mut self, i: usize, x: Fixed, y: Fixed) {
        let e = &self.enemies[i];
        let pos = self.slide_enemy((e.x, e.y), (x, y), e.radius, e.mobility());
        let e = &mut self.enemies[i];
        (e.x, e.y) = pos;
    }

    /// World position enemies chase, route toward, and aim at.
    /// While `DecoyDummy` is active, enemies within `460u` of the decoy switch
    /// aggro and ranged aim onto the decoy instead of the stealthed player.
    pub(crate) fn enemy_target(&self, ex: Fixed, ey: Fixed) -> (Fixed, Fixed) {
        self.enemy_target_for(ex, ey, true)
    }

    /// World position enemies chase, route toward, and aim at.
    /// Non-boss mobs within `140u` of an active `InternAlly` (when closer than
    /// the player) draw slight aggro; bosses always stay locked onto the player
    /// (unless decoyed by `DecoyDummy`).
    pub(crate) fn enemy_target_for(&self, ex: Fixed, ey: Fixed, is_boss: bool) -> (Fixed, Fixed) {
        if self.active.decoy.active {
            let (dx, dy) = (self.active.decoy.x, self.active.decoy.y);
            if dist(ex, ey, dx, dy) <= Fixed::from_int(460) {
                return (dx, dy);
            }
        }
        if !is_boss && self.tower.active && self.intern.active {
            let d_intern = dist(ex, ey, self.intern.x, self.intern.y);
            if d_intern <= Fixed::from_int(140)
                && d_intern < dist(ex, ey, self.player.x, self.player.y)
            {
                return (self.intern.x, self.intern.y);
            }
        }
        (self.player.x, self.player.y)
    }

    pub(crate) fn update_enemies(&mut self, dt: Fixed) {
        let (real_px, real_py) = (self.player.x, self.player.y);
        self.routes.prepare(&self.tower);
        let count = self.enemies.len();
        let (mut alive, mut burning, mut chilled) = (0, 0, 0);
        for i in 0..count {
            if !self.enemies[i].alive {
                continue;
            }
            if self.enemies[i].hp > Fixed::ZERO {
                alive += 1;
                burning += u32::from(self.enemies[i].burn > Fixed::ZERO);
                chilled += u32::from(self.enemies[i].chill > Fixed::ZERO);
            }
            let is_boss =
                self.enemies[i].kind.def().boss || self.enemies[i].boss_role != BossRole::Standard;
            let clock = self.enemies[i].kind.is_clock();
            if self.cinematic && clock {
                continue;
            }
            // Frozen completely during BSOD Stagger!
            if is_boss
                && (self.enemies[i].stagger_timer > Fixed::ZERO || self.enemies[i].merge_frozen())
            {
                self.enemies[i].vx = Fixed::ZERO;
                self.enemies[i].vy = Fixed::ZERO;
                self.enemies[i].kb_vx = Fixed::ZERO;
                self.enemies[i].kb_vy = Fixed::ZERO;
                self.enemies[i].hit_flash = (self.enemies[i].hit_flash - dt).max(Fixed::ZERO);
                continue;
            }
            if self.cinematic && is_boss {
                // Freeze boss attack and spell cooldowns completely during cinematics
                // so a boss can never cast or wind up on frame 1 or during return glide.
                self.enemies[i].attack_cd = self.enemies[i].attack_cd.max(Fixed::from_ratio(1, 4));
            } else {
                let before = self.spell_cd[i];
                self.spell_cd[i] = (before - dt).max(Fixed::ZERO);
                // One counter between spell cards. Use the saved cooldown so
                // a pause, room transition or resumed run cannot double-fire.
                if is_boss && self.boss_uid == Some(self.enemies[i].uid) {
                    // Chargers finish their second dash around 3.5 s. Let
                    // them recover before they take aim from the new centre.
                    let intercept = match self.enemies[i].kind.def().behavior {
                        EnemyBehavior::BossButcher => Fixed::from_int(2),
                        _ => Fixed::from_int(3),
                    };
                    if before > intercept
                        && self.spell_cd[i] <= intercept
                        && self.enemies[i].hp > Fixed::ZERO
                        && self.enemies[i].phase_invuln <= Fixed::ZERO
                    {
                        self.boss_intercept(i);
                    }
                }
                self.enemies[i].attack_cd -= dt;
            }
            self.enemies[i].state_time += dt;
            self.enemies[i].hit_flash = (self.enemies[i].hit_flash - dt).max(Fixed::ZERO);
            let anim_rate = if self.enemies[i].state == AiState::Laugh {
                Fixed::from_int(8)
            } else {
                Fixed::ONE
            };
            self.enemies[i].anim += dt * anim_rate;
            if self.enemies[i].burn > Fixed::ZERO {
                let burn_dps = self.enemies[i].burn_dps;
                let burn_slot = self.enemies[i].burn_slot;
                let tick =
                    self.apply_boss_damage_rules(i, burn_dps * dt, super::boss_ai::BossHit::Direct);
                let hp = self.enemies[i].hp;
                if tick > Fixed::ZERO && hp > Fixed::ZERO {
                    self.feats.wave.dealt_damage = true;
                    self.credit_damage(super::slot_opt(burn_slot), tick.min(hp));
                    if self.feats.poisoned(i) {
                        self.feats.venom += (super::feats::VENOM_DPS * dt).min(tick).min(hp);
                    }
                }
                self.enemies[i].hp -= tick;
                if hp > Fixed::ZERO && self.enemies[i].hp <= Fixed::ZERO {
                    self.last_hit_slot = burn_slot;
                }
                self.enemies[i].burn -= dt;
                if self.enemies[i].merge_frozen() && self.boss_arena.merge_split_done {
                    continue;
                }
            }
            if self.enemies[i].chill > Fixed::ZERO {
                self.enemies[i].chill -= dt;
            }
            // 404: foes occasionally lose the target and stall.
            if self.has_effect(crate::data::ItemEffect::Confuse)
                && self.rng.chance(Fixed::from_ratio(1, 300))
            {
                self.enemies[i].chill = self.enemies[i].chill.max(Fixed::ONE);
            }
            let kind = self.enemies[i].kind;
            let def = kind.def();
            // 班味: the grind slows foes that close in.
            if self.has_effect(crate::data::ItemEffect::WorkSmell)
                && dist(
                    self.player.x,
                    self.player.y,
                    self.enemies[i].x,
                    self.enemies[i].y,
                ) < Fixed::from_int(150)
            {
                self.enemies[i].chill = self.enemies[i].chill.max(Fixed::HALF);
            }
            // Alt+F4: execute weakened normal foes (only while still alive with > 0 HP).
            if !self.sandbox.active
                && self.has_effect(crate::data::ItemEffect::AltF4)
                && !def.boss
                && !self.enemies[i].elite
                && self.enemies[i].hp > Fixed::ZERO
                && self.enemies[i].hp < self.enemies[i].max_hp * Fixed::from_ratio(15, 100)
            {
                self.enemies[i].hp = Fixed::ZERO;
            }
            let gamble_speed = if !self.tower.active
                && self.route_fork.progress.enabled
                && self.route_fork.active == super::RouteForkKind::CapitalGamble
            {
                Fixed::from_ratio(5, 4)
            } else {
                Fixed::ONE
            };
            // Tech Debt >= 30% (Warning / Red-Hot / Overflow): normal foes accelerate +10%.
            // The Swift bounty runner accelerates by 30%.
            let bounty_swift = !self.tower.active
                && self.route_fork.active == super::RouteForkKind::EliteBounty
                && self.route_fork.bounty_uids[0] == self.enemies[i].uid;
            let debt_speed = if self.debt.pct >= 30 && !def.boss {
                Fixed::from_ratio(11, 10)
            } else {
                Fixed::ONE
            } * if bounty_swift {
                Fixed::from_ratio(13, 10)
            } else {
                Fixed::ONE
            };
            let daily_speed = if self.daily_mutator() == Some(super::DailyMutator::SprintCadence) {
                Fixed::from_ratio(11, 10)
            } else {
                Fixed::ONE
            };
            let protocol_speed = if self.kpi_protocol.has(super::KpiProtocol::TEMPO_996) {
                Fixed::from_ratio(118, 100)
            } else {
                Fixed::ONE
            };
            let endless_speed = match self.endless_lap_mutator() {
                Some(super::EndlessMutator::MidnightDeploy) => Fixed::from_ratio(112, 100),
                Some(super::EndlessMutator::InfiniteSprint) => Fixed::from_ratio(108, 100),
                _ => Fixed::ONE,
            };
            let speed = def.speed
                * gamble_speed
                * debt_speed
                * daily_speed
                * protocol_speed
                * endless_speed
                * if self.enemies[i].chill > Fixed::ZERO {
                    Fixed::HALF
                } else {
                    Fixed::ONE
                };
            let (ex, ey, er) = (self.enemies[i].x, self.enemies[i].y, self.enemies[i].radius);
            let (px, py) = self.enemy_target_for(ex, ey, is_boss);
            let d = dist(ex, ey, px, py).max(Fixed::from_ratio(1, 256));
            let route = if clock
                || matches!(def.behavior, EnemyBehavior::Turret)
                || self.enemies[i].state == AiState::Spawning
            {
                None
            } else {
                self.routes.detour(&self.tower, &self.enemies[i], (px, py))
            };
            let (dirx, diry) = if let Some((x, y)) = route {
                let len = dist(ex, ey, x, y).max(Fixed::ONE);
                ((x - ex) / len, (y - ey) / len)
            } else {
                ((px - ex) / d, (py - ey) / d)
            };
            let mut vx = Fixed::ZERO;
            let mut vy = Fixed::ZERO;
            let mut contact = false;

            if self.sandbox.active {
                self.enemies[i].state = AiState::Idle;
                self.enemies[i].attack_cd = Fixed::from_int(99);
                let (ax, ay) = super::sandbox::sandbox_dummy_anchor(self.sandbox.dummy_count, i);
                let ad = dist(ex, ey, ax, ay);
                if ad > Fixed::from_ratio(1, 2) {
                    let spring = (ad * Fixed::from_int(4)).min(Fixed::from_int(260));
                    vx = (ax - ex) / ad * spring;
                    vy = (ay - ey) / ad * spring;
                } else if self.enemies[i].kb_vx == Fixed::ZERO
                    && self.enemies[i].kb_vy == Fixed::ZERO
                {
                    self.enemies[i].x = ax;
                    self.enemies[i].y = ay;
                }
            } else if self.enemies[i].state == AiState::Spawning {
                let spawn_wait = if self.tower.active && !is_boss && !self.enemies[i].prop_ambush {
                    TOWER_SPAWN_TELEGRAPH
                } else {
                    Fixed::from_ratio(1, 5)
                };
                if self.enemies[i].state_time >= spawn_wait {
                    self.enemies[i].state = AiState::Chase;
                    self.enemies[i].state_time = Fixed::ZERO;
                }
            } else if is_boss && self.enemies[i].state == AiState::Blink {
                // Telegraphed spatial blink shared across all agile/high-tier bosses
                // (survives Undefined404 form shifts without leaving a dangling state).
                self.advance_boss_phase(i);
                contact = !self.boss_blink_tick(i);
            } else if matches!(
                self.enemies[i].boss_role,
                BossRole::LegacyMonolith
                    | BossRole::Undefined404
                    | BossRole::NasdaqBehemoth
                    | BossRole::DebtCollector
            ) {
                contact = true;
                self.advance_boss_phase(i);
                if !self.cinematic && self.enemies[i].attack_cd <= Fixed::ZERO {
                    self.boss_spell(i);
                }
                let (svx, svy) = self.special_boss_ai(i, dirx, diry, speed, d, route.is_some());
                vx = svx;
                vy = svy;
            } else {
                match def.behavior {
                    EnemyBehavior::Chaser
                    | EnemyBehavior::Runner
                    | EnemyBehavior::Tank
                    | EnemyBehavior::Swarm => {
                        self.enemies[i].state = AiState::Chase;
                        vx = dirx * speed;
                        vy = diry * speed;
                        contact = true;
                    }
                    EnemyBehavior::Shooter => {
                        contact = false;
                        let screened =
                            route.is_some() && !self.tower.shot_path_clear(ex, ey, px, py);
                        if screened || d > Fixed::from_int(300) {
                            vx = dirx * speed;
                            vy = diry * speed;
                        } else if d < Fixed::from_int(200) {
                            vx = -dirx * speed;
                            vy = -diry * speed;
                        }
                        if !screened
                            && self.enemies[i].attack_cd <= Fixed::ZERO
                            && d < Fixed::from_int(420)
                        {
                            let aim = Fixed::atan2(py - ey, px - ex);
                            self.shooter_danmaku(i, aim);
                            self.enemies[i].attack_cd = Fixed::from_int(2);
                            self.enemies[i].state = AiState::Shoot;
                        } else {
                            self.enemies[i].state = AiState::Chase;
                        }
                    }
                    EnemyBehavior::Turret => {
                        self.enemies[i].state = AiState::Idle;
                        if self.enemies[i].attack_cd <= Fixed::ZERO && d < Fixed::from_int(520) {
                            let aim = Fixed::atan2(py - ey, px - ex);
                            self.shooter_danmaku(i, aim);
                            self.enemies[i].attack_cd = Fixed::from_ratio(3, 2);
                        }
                    }
                    EnemyBehavior::Clock(pattern) => {
                        self.enemies[i].state = AiState::Idle;
                        if self.enemies[i].attack_cd <= Fixed::ZERO
                            && self.enemies[i].hp > Fixed::ZERO
                        {
                            // Keep the fraction beyond the beat across 30/60/120 Hz.
                            self.enemies[i].attack_cd += pattern.interval();
                            self.enemies[i].state = AiState::Shoot;
                            self.clock_volley(i, pattern);
                        }
                    }
                    EnemyBehavior::Charger => {
                        contact = true;
                        self.charger_ai(
                            i,
                            dirx,
                            diry,
                            speed,
                            if route.is_some() { Fixed::MAX } else { d },
                        );
                        vx = self.enemies[i].vx;
                        vy = self.enemies[i].vy;
                    }
                    EnemyBehavior::Exploder => {
                        contact = true;
                        if self.enemies[i].state == AiState::Windup {
                            if self.enemies[i].state_time >= Fixed::from_ratio(2, 5) {
                                let dmg = self.enemy_damage(&self.enemies[i]);
                                self.add_hazard(Hazard {
                                    x: ex,
                                    y: ey,
                                    radius: Fixed::from_int(70),
                                    delay: Fixed::ZERO,
                                    total: Fixed::ZERO,
                                    damage: dmg * Fixed::from_ratio(3, 2),
                                    kind: HazardKind::Explosion,
                                    sky: None,
                                    palm: false,
                                    prop_ambush: false,
                                });
                                self.enemies[i].hp = Fixed::ZERO;
                            }
                        } else {
                            self.enemies[i].state = AiState::Chase;
                            vx = dirx * speed;
                            vy = diry * speed;
                            if d < Fixed::from_int(45) && self.tower.shot_path_clear(ex, ey, px, py)
                            {
                                self.enemies[i].state = AiState::Windup;
                                self.enemies[i].state_time = Fixed::ZERO;
                                vx = Fixed::ZERO;
                                vy = Fixed::ZERO;
                            }
                        }
                    }
                    EnemyBehavior::Splitter => {
                        self.enemies[i].state = AiState::Chase;
                        vx = dirx * speed;
                        vy = diry * speed;
                        contact = true;
                    }
                    EnemyBehavior::Healer => {
                        self.enemies[i].state = AiState::Flee;
                        if d < Fixed::from_int(240) {
                            vx = -dirx * speed;
                            vy = -diry * speed;
                        } else if d > Fixed::from_int(330) {
                            vx = dirx * speed * Fixed::HALF;
                            vy = diry * speed * Fixed::HALF;
                        }
                        if self.enemies[i].attack_cd <= Fixed::ZERO {
                            let uid = self.enemies[i].uid;
                            for j in 0..self.enemies.len() {
                                if self.enemies[j].alive
                                    && self.enemies[j].hp > Fixed::ZERO
                                    && !self.enemies[j].merge_frozen()
                                    && self.enemies[j].uid != uid
                                    && dist(ex, ey, self.enemies[j].x, self.enemies[j].y)
                                        < Fixed::from_int(150)
                                {
                                    let m = self.enemies[j].max_hp;
                                    self.enemies[j].hp =
                                        (self.enemies[j].hp + Fixed::from_int(8)).min(m);
                                }
                            }
                            self.enemies[i].attack_cd = Fixed::from_ratio(5, 2);
                        }
                    }
                    EnemyBehavior::Burrower => {
                        contact = self.enemies[i].state != AiState::Burrowed;
                        match self.enemies[i].state {
                            AiState::Burrowed => {
                                vx = dirx * speed * Fixed::from_ratio(6, 5);
                                vy = diry * speed * Fixed::from_ratio(6, 5);
                                if self.enemies[i].state_time >= Fixed::from_ratio(3, 2) {
                                    let (bw, bh) = self.world_bounds();
                                    let ang = self.rng.range(Fixed::ZERO, Fixed::PI * 2);
                                    // Emerging is a new placement. A jump over
                                    // a closed door must stay in this room.
                                    let x = (px + Fixed::cos_rad(ang) * Fixed::from_int(70))
                                        .clamp(er, bw - er);
                                    let y = (py + Fixed::sin_rad(ang) * Fixed::from_int(70))
                                        .clamp(er, bh - er);
                                    let pos = self.snap_spawn_to_tower_room(x, y);
                                    let e = &mut self.enemies[i];
                                    (e.x, e.y) = pos;
                                    self.enemies[i].state = AiState::Emerge;
                                    self.enemies[i].state_time = Fixed::ZERO;
                                    vx = Fixed::ZERO;
                                    vy = Fixed::ZERO;
                                }
                            }
                            AiState::Emerge => {
                                if self.enemies[i].state_time >= Fixed::from_ratio(2, 5) {
                                    self.enemies[i].state = AiState::Chase;
                                    self.enemies[i].state_time = Fixed::ZERO;
                                }
                            }
                            _ => {
                                self.enemies[i].state = AiState::Chase;
                                vx = dirx * speed;
                                vy = diry * speed;
                                if self.enemies[i].state_time >= Fixed::from_ratio(6, 5) {
                                    self.enemies[i].state = AiState::Burrowed;
                                    self.enemies[i].state_time = Fixed::ZERO;
                                }
                            }
                        }
                    }
                    EnemyBehavior::Wraith => {
                        contact = true;
                        if self.enemies[i].state == AiState::Dash {
                            vx = self.enemies[i].dash_x * speed * Fixed::from_ratio(5, 2);
                            vy = self.enemies[i].dash_y * speed * Fixed::from_ratio(5, 2);
                            if self.enemies[i].state_time >= Fixed::from_ratio(3, 10) {
                                self.enemies[i].state = AiState::Chase;
                                self.enemies[i].state_time = Fixed::ZERO;
                            }
                        } else {
                            self.enemies[i].state = AiState::Chase;
                            vx = dirx * speed;
                            vy = diry * speed;
                            if self.enemies[i].attack_cd <= Fixed::ZERO {
                                self.enemies[i].state = AiState::Dash;
                                self.enemies[i].state_time = Fixed::ZERO;
                                self.enemies[i].dash_x = dirx;
                                self.enemies[i].dash_y = diry;
                                self.enemies[i].attack_cd = Fixed::from_int(2);
                            }
                        }
                    }
                    EnemyBehavior::Hopper => {
                        // A pause, then a short fast leap toward the player.
                        contact = true;
                        if self.enemies[i].state == AiState::Dash {
                            vx = dirx * speed * Fixed::from_ratio(8, 5);
                            vy = diry * speed * Fixed::from_ratio(8, 5);
                            if self.enemies[i].state_time >= Fixed::from_ratio(1, 5) {
                                self.enemies[i].state = AiState::Windup;
                                self.enemies[i].state_time = Fixed::ZERO;
                            }
                        } else {
                            self.enemies[i].state = AiState::Windup;
                            if self.enemies[i].state_time >= Fixed::from_ratio(2, 5) {
                                self.enemies[i].state = AiState::Dash;
                                self.enemies[i].state_time = Fixed::ZERO;
                            }
                        }
                    }
                    EnemyBehavior::Hisser => {
                        // Walks in; inside its reach it stops, winds up and hisses.
                        contact = true;
                        match self.enemies[i].state {
                            AiState::Windup => {
                                if self.enemies[i].state_time >= Fixed::from_ratio(2, 5) {
                                    let dmg = self.enemy_damage(&self.enemies[i]);
                                    self.add_hazard(Hazard {
                                        x: ex,
                                        y: ey,
                                        radius: Fixed::from_int(80),
                                        delay: Fixed::ZERO,
                                        total: Fixed::ZERO,
                                        damage: dmg,
                                        kind: HazardKind::Slam,
                                        sky: None,
                                        palm: false,
                                        prop_ambush: false,
                                    });
                                    self.enemies[i].state = AiState::Recover;
                                    self.enemies[i].state_time = Fixed::ZERO;
                                    self.enemies[i].attack_cd = Fixed::from_int(4);
                                }
                            }
                            AiState::Recover => {
                                if self.enemies[i].state_time >= Fixed::from_ratio(1, 2) {
                                    self.enemies[i].state = AiState::Chase;
                                    self.enemies[i].state_time = Fixed::ZERO;
                                }
                            }
                            _ => {
                                self.enemies[i].state = AiState::Chase;
                                vx = dirx * speed;
                                vy = diry * speed;
                                if d < Fixed::from_int(80)
                                    && self.enemies[i].attack_cd <= Fixed::ZERO
                                {
                                    self.enemies[i].state = AiState::Windup;
                                    self.enemies[i].state_time = Fixed::ZERO;
                                    vx = Fixed::ZERO;
                                    vy = Fixed::ZERO;
                                }
                            }
                        }
                    }
                    EnemyBehavior::Cackler => {
                        // MilkFrog waddles in, then doubles over in a belly laugh
                        // that releases a shockwave around itself.
                        contact = true;
                        match self.enemies[i].state {
                            AiState::Laugh => {
                                vx = Fixed::ZERO;
                                vy = Fixed::ZERO;
                                if self.enemies[i].state_time >= Fixed::from_ratio(3, 5) {
                                    self.enemies[i].state = AiState::Recover;
                                    self.enemies[i].state_time = Fixed::ZERO;
                                }
                            }
                            AiState::Recover => {
                                vx = Fixed::ZERO;
                                vy = Fixed::ZERO;
                                if self.enemies[i].state_time >= Fixed::from_ratio(1, 5) {
                                    self.enemies[i].state = AiState::Chase;
                                    self.enemies[i].state_time = Fixed::ZERO;
                                }
                            }
                            _ => {
                                self.enemies[i].state = AiState::Chase;
                                vx = dirx * speed;
                                vy = diry * speed;
                                if self.enemies[i].attack_cd <= Fixed::ZERO
                                    && d < Fixed::from_int(40)
                                {
                                    self.enemies[i].state = AiState::Laugh;
                                    self.enemies[i].state_time = Fixed::ZERO;
                                    vx = Fixed::ZERO;
                                    vy = Fixed::ZERO;
                                    let dmg = self.enemy_damage(&self.enemies[i]);
                                    self.add_hazard(Hazard {
                                        x: ex,
                                        y: ey,
                                        radius: Fixed::from_int(105),
                                        delay: Fixed::from_ratio(3, 5),
                                        total: Fixed::from_ratio(3, 5),
                                        damage: dmg / 2,
                                        kind: HazardKind::Laugh,
                                        sky: None,
                                        palm: false,
                                        prop_ambush: false,
                                    });
                                    self.enemies[i].attack_cd = Fixed::from_int(4);
                                }
                            }
                        }
                    }
                    EnemyBehavior::Zen => {
                        // Unshakeable: walks in and slowly recovers (never self-revives at <= 0 HP).
                        contact = true;
                        self.enemies[i].state = AiState::Chase;
                        vx = dirx * speed;
                        vy = diry * speed;
                        if self.enemies[i].hp > Fixed::ZERO {
                            let m = self.enemies[i].max_hp;
                            self.enemies[i].hp = (self.enemies[i].hp + dt).min(m);
                        }
                    }
                    EnemyBehavior::Drifter => {
                        // Weaves in from the side and flops down with a slam.
                        contact = true;
                        self.enemies[i].state = AiState::Chase;
                        let sway = Fixed::sin_rad(self.enemies[i].anim * 2);
                        vx = dirx * speed - diry * speed * sway / 2;
                        vy = diry * speed + dirx * speed * sway / 2;
                        if self.enemies[i].attack_cd <= Fixed::ZERO && d < Fixed::from_int(200) {
                            let dmg = self.enemy_damage(&self.enemies[i]);
                            self.add_hazard(Hazard {
                                x: ex,
                                y: ey,
                                radius: Fixed::from_int(80),
                                delay: Fixed::from_ratio(1, 2),
                                total: Fixed::from_ratio(1, 2),
                                damage: dmg,
                                kind: HazardKind::Slam,
                                sky: None,
                                palm: false,
                                prop_ambush: false,
                            });
                            self.enemies[i].attack_cd = Fixed::from_int(4);
                        }
                    }
                    EnemyBehavior::BossButcher => {
                        // Relentless melee bull-rusher: zero orb spam; chains 1/3/3
                        // charges that bulldoze office furniture & finish with returning boomerang cleavers.
                        contact = true;
                        self.advance_boss_phase(i);
                        if !self.cinematic && self.enemies[i].attack_cd <= Fixed::ZERO {
                            self.boss_spell(i);
                        }
                        let sp = speed
                            * (Fixed::ONE
                                + Fixed::from_int(i32::from(self.enemies[i].phase))
                                    * Fixed::from_ratio(12, 100));
                        let sweeping = self.boss_sweeping(self.enemies[i].uid);
                        self.boss_charge_ai(
                            i,
                            dirx,
                            diry,
                            sp,
                            if route.is_some() { Fixed::MAX } else { d },
                            !sweeping,
                            false,
                        );
                        vx = self.enemies[i].vx;
                        vy = self.enemies[i].vy;
                    }
                    EnemyBehavior::BossDeadline => {
                        // Clock Second-Hand Stepper: pauses 0.55s then snaps sharply forward
                        // in a ticking cadence, planting predictive DDL countdown bombs.
                        contact = true;
                        self.advance_boss_phase(i);
                        if !self.cinematic && self.enemies[i].attack_cd <= Fixed::ZERO {
                            self.boss_spell(i);
                        }
                        let phase = self.enemies[i].phase;
                        let sp = speed
                            * (Fixed::ONE
                                + Fixed::from_int(i32::from(phase)) * Fixed::from_ratio(10, 100));
                        let sweeping = self.boss_sweeping(self.enemies[i].uid);
                        let period = Fixed::from_ratio(77, 100).to_bits();
                        let cycle =
                            Fixed::from_bits(self.enemies[i].anim.to_bits().rem_euclid(period));
                        if sweeping {
                            // Hold firm like a clock pedestal while Gantt laser sweeps!
                            self.enemies[i].state = AiState::Idle;
                            vx = dirx * sp * Fixed::from_ratio(1, 5);
                            vy = diry * sp * Fixed::from_ratio(1, 5);
                        } else if cycle < Fixed::from_ratio(55, 100) {
                            self.enemies[i].state = AiState::Idle;
                            vx = Fixed::ZERO;
                            vy = Fixed::ZERO;
                        } else {
                            // Crisp mechanical second-hand snap forward with audible tick!
                            if self.enemies[i].state != AiState::Chase && !self.cinematic {
                                self.emit(SimEvent::BossAccent {
                                    kind: EnemyId::TheDeadline,
                                });
                            }
                            self.enemies[i].state = AiState::Chase;
                            vx = dirx * sp * Fixed::from_ratio(28, 10);
                            vy = diry * sp * Fixed::from_ratio(28, 10);
                        }
                        if !self.cinematic && self.enemies[i].attack_cd <= Fixed::ZERO {
                            let dmg = self.enemy_damage(&self.enemies[i]);
                            let lead_x = px + self.player.vx * Fixed::from_ratio(3, 5);
                            let lead_y = py + self.player.vy * Fixed::from_ratio(3, 5);
                            let (tx, ty) = self.boss_target(lead_x, lead_y);
                            self.add_hazard(Hazard {
                                x: tx,
                                y: ty,
                                radius: Fixed::from_int(76),
                                delay: Fixed::from_ratio(9, 10),
                                total: Fixed::from_ratio(9, 10),
                                damage: dmg * Fixed::from_ratio(3, 4),
                                kind: HazardKind::BossRing,
                                sky: Some(SkyKind::Calendar),
                                palm: false,
                                prop_ambush: false,
                            });
                            self.emit(SimEvent::BossAccent {
                                kind: EnemyId::TheDeadline,
                            });
                            // Crisp ticking Minute-Hand pulse along the fast minute-hand ray
                            // (replaces generic 3-way Kunai spray!).
                            let aim = Fixed::atan2(py - ey, px - ex);
                            let ticks = if phase >= 2 {
                                3
                            } else if phase >= 1 {
                                2
                            } else {
                                1
                            };
                            for step in 0..ticks {
                                self.spawn_enemy_shot(
                                    ex,
                                    ey,
                                    aim,
                                    Fixed::from_int(320 + step * 55),
                                    dmg * Fixed::HALF,
                                    ProjStyle::Needle,
                                );
                            }
                            self.enemies[i].attack_cd = (Fixed::from_ratio(24, 10)
                                - Fixed::from_int(i32::from(phase)) * Fixed::from_ratio(3, 10))
                            .max(Fixed::from_ratio(16, 10));
                        }
                    }
                    EnemyBehavior::BossBrood => {
                        // Anti-Kite Hive Queen: maintains 195–275u mid-range, retreats
                        // while lobbing Acid/Oil puddles + volatile Swarms if approached!
                        contact = true;
                        self.advance_boss_phase(i);
                        if !self.cinematic && self.enemies[i].attack_cd <= Fixed::ZERO {
                            self.boss_spell(i);
                        }
                        let phase = self.enemies[i].phase;
                        let sp = speed
                            * (Fixed::ONE
                                + Fixed::from_int(i32::from(phase)) * Fixed::from_ratio(10, 100));
                        if self.enemies[i].state == AiState::Recover {
                            if self.enemies[i].state_time >= BOSS_BLINK_RECOVER {
                                self.enemies[i].state = AiState::Chase;
                                self.enemies[i].state_time = Fixed::ZERO;
                            }
                        } else {
                            let screened = route.is_some();
                            if !screened && d < Fixed::from_int(175) {
                                // Scuttle backwards away from melee rush!
                                self.enemies[i].state = AiState::Flee;
                                vx = -dirx * sp * Fixed::from_ratio(95, 100);
                                vy = -diry * sp * Fixed::from_ratio(95, 100);
                            } else if screened || d > Fixed::from_int(275) {
                                self.enemies[i].state = AiState::Chase;
                                vx = dirx * sp;
                                vy = diry * sp;
                            } else {
                                // Lateral hive-queen strafe at ideal brooding range.
                                self.enemies[i].state = AiState::Chase;
                                let sway = if ((self.enemies[i].anim.to_int() / 3) & 1) == 0 {
                                    Fixed::ONE
                                } else {
                                    -Fixed::ONE
                                };
                                vx = -diry * sp * sway * Fixed::from_ratio(7, 10);
                                vy = dirx * sp * sway * Fixed::from_ratio(7, 10);
                            }
                            if !self.cinematic && self.enemies[i].attack_cd <= Fixed::ZERO {
                                let dmg = self.enemy_damage(&self.enemies[i]);
                                if d < Fixed::from_int(210) {
                                    // Acidic Oil puddle + 3-way Venom scatter!
                                    let (sx, sy) = self.boss_target(
                                        ex + dirx * Fixed::from_int(75),
                                        ey + diry * Fixed::from_int(75),
                                    );
                                    self.spawn_surface(
                                        SurfaceKind::Oil,
                                        sx,
                                        sy,
                                        Fixed::from_int(78),
                                    );
                                    let aim = Fixed::atan2(py - ey, px - ex);
                                    for k in -1..=1i32 {
                                        self.spawn_enemy_shot(
                                            ex,
                                            ey,
                                            aim + Fixed::from_ratio(k * 28, 100),
                                            Fixed::from_int(255),
                                            dmg * Fixed::from_ratio(3, 5),
                                            ProjStyle::Venom,
                                        );
                                    }
                                    self.enemies[i].attack_cd = Fixed::from_ratio(22, 10);
                                } else {
                                    // Hatchling burst + spore mortar!
                                    let (bw, bh) = self.world_bounds();
                                    for _ in 0..2 {
                                        let ang = self.rng.range(Fixed::ZERO, Fixed::PI * 2);
                                        let sx = (ex + Fixed::cos_rad(ang) * Fixed::from_int(44))
                                            .clamp(Fixed::from_int(12), bw - Fixed::from_int(12));
                                        let sy = (ey + Fixed::sin_rad(ang) * Fixed::from_int(44))
                                            .clamp(Fixed::from_int(12), bh - Fixed::from_int(12));
                                        self.spawn_enemy(EnemyId::Swarm, sx, sy, false);
                                    }
                                    let (tx, ty) = self.boss_target(px, py);
                                    self.add_hazard(Hazard {
                                        x: tx,
                                        y: ty,
                                        radius: Fixed::from_int(66),
                                        delay: Fixed::from_ratio(9, 10),
                                        total: Fixed::from_ratio(9, 10),
                                        damage: dmg * Fixed::from_ratio(3, 5),
                                        kind: HazardKind::Spore,
                                        sky: None,
                                        palm: false,
                                        prop_ambush: false,
                                    });
                                    self.enemies[i].attack_cd = Fixed::from_ratio(27, 10);
                                }
                            }
                        }
                    }
                    EnemyBehavior::BossScopeCreep => {
                        // Zero Swarm spawns! Bloats in speed with active StickyNotes and
                        // fires orthogonal "requirement wall" rows of 5 parallel Ofuda shots!
                        contact = true;
                        self.advance_boss_phase(i);
                        if !self.cinematic && self.enemies[i].attack_cd <= Fixed::ZERO {
                            self.boss_spell(i);
                        }
                        let notes = self
                            .boss_arena
                            .nodes
                            .iter()
                            .filter(|n| n.active && n.kind == BossNodeKind::StickyNote)
                            .count() as i32;
                        let bloat_mult = Fixed::ONE + Fixed::from_ratio(notes * 7, 100);
                        // Physically bloat ScopeCreep radius alongside speed (+5% per note, max +25%)!
                        let size_mult = Fixed::ONE + Fixed::from_ratio((notes * 5).min(25), 100);
                        self.enemies[i].radius = self.enemies[i].kind.def().radius * size_mult;
                        let phase = self.enemies[i].phase;
                        let sp = speed
                            * bloat_mult
                            * (Fixed::ONE
                                + Fixed::from_int(i32::from(phase)) * Fixed::from_ratio(10, 100));
                        if self.enemies[i].state == AiState::Recover {
                            if self.enemies[i].state_time >= BOSS_BLINK_RECOVER {
                                self.enemies[i].state = AiState::Chase;
                                self.enemies[i].state_time = Fixed::ZERO;
                            }
                        } else {
                            self.enemies[i].state = AiState::Chase;
                            vx = dirx * sp;
                            vy = diry * sp;
                            if !self.cinematic && self.enemies[i].attack_cd <= Fixed::ZERO {
                                if phase >= 1
                                    && d >= Fixed::from_int(170)
                                    && self.rng.chance(Fixed::from_ratio(2, 5))
                                    && self.try_start_boss_blink(i)
                                {
                                    vx = Fixed::ZERO;
                                    vy = Fixed::ZERO;
                                } else {
                                    // Orthogonal Requirement-Wall Curtain (5 parallel bullets)!
                                    let dmg = self.enemy_damage(&self.enemies[i])
                                        * Fixed::from_ratio(3, 5);
                                    let horiz = (px - ex).abs() >= (py - ey).abs();
                                    let base_ang = if horiz {
                                        if px >= ex { Fixed::ZERO } else { Fixed::PI }
                                    } else if py >= ey {
                                        Fixed::PI * Fixed::HALF
                                    } else {
                                        -Fixed::PI * Fixed::HALF
                                    };
                                    for k in -2..=2i32 {
                                        let off = Fixed::from_int(k * 34);
                                        let (ox, oy) = if horiz {
                                            (Fixed::ZERO, off)
                                        } else {
                                            (off, Fixed::ZERO)
                                        };
                                        self.spawn_enemy_shot(
                                            ex + ox,
                                            ey + oy,
                                            base_ang,
                                            Fixed::from_int(255),
                                            dmg,
                                            ProjStyle::Ofuda,
                                        );
                                    }
                                    // Creep active StickyNotes slightly toward the player!
                                    let (rx0, ry0, rw, rh) = self.boss_arena_rect();
                                    let pad = Fixed::from_int(56);
                                    for n in &mut self.boss_arena.nodes {
                                        if n.active && n.kind == BossNodeKind::StickyNote {
                                            let nd = dist(n.x, n.y, px, py).max(Fixed::ONE);
                                            n.x = (n.x + (px - n.x) / nd * Fixed::from_int(22))
                                                .clamp(rx0 + pad, rx0 + rw - pad);
                                            n.y = (n.y + (py - n.y) / nd * Fixed::from_int(22))
                                                .clamp(ry0 + pad, ry0 + rh - pad);
                                        }
                                    }
                                    self.enemies[i].attack_cd = Fixed::from_ratio(23, 10);
                                }
                            }
                        }
                    }
                    EnemyBehavior::BossGolem => {
                        // Heavy Siege Tank: periodic footstep micro-quakes, furniture-crushing
                        // heavy charges with post-charge seismic slam, and P3 cover-shatter!
                        contact = true;
                        self.advance_boss_phase(i);
                        if !self.cinematic && self.enemies[i].attack_cd <= Fixed::ZERO {
                            self.boss_spell(i);
                        }
                        let sp = speed
                            * (Fixed::ONE
                                + Fixed::from_int(i32::from(self.enemies[i].phase))
                                    * Fixed::from_ratio(12, 100));
                        let sweeping = self.boss_sweeping(self.enemies[i].uid);
                        let in_charge = matches!(
                            self.enemies[i].state,
                            AiState::Windup | AiState::Dash | AiState::Recover
                        );
                        if in_charge {
                            self.boss_charge_ai(
                                i,
                                dirx,
                                diry,
                                sp,
                                if route.is_some() { Fixed::MAX } else { d },
                                !sweeping,
                                true,
                            );
                            vx = self.enemies[i].vx;
                            vy = self.enemies[i].vy;
                        } else {
                            self.enemies[i].state = AiState::Chase;
                            vx = dirx * sp;
                            vy = diry * sp;
                            if !self.cinematic && self.enemies[i].attack_cd <= Fixed::ZERO {
                                if !sweeping
                                    && route.is_none()
                                    && d >= Fixed::from_int(150)
                                    && d < Fixed::from_int(520)
                                {
                                    self.boss_charge_ai(i, dirx, diry, sp, d, true, true);
                                    vx = self.enemies[i].vx;
                                    vy = self.enemies[i].vy;
                                } else {
                                    // Heavy seismic footstep quake + radial rock debris!
                                    let dmg = self.enemy_damage(&self.enemies[i]);
                                    self.add_hazard(Hazard {
                                        x: ex,
                                        y: ey,
                                        radius: Fixed::from_int(135),
                                        delay: Fixed::from_ratio(3, 4),
                                        total: Fixed::from_ratio(3, 4),
                                        damage: dmg,
                                        kind: HazardKind::Slam,
                                        sky: None,
                                        palm: false,
                                        prop_ambush: false,
                                    });
                                    self.boss_bulldoze_furniture(ex, ey, er + Fixed::from_int(32));
                                    self.enemies[i].attack_cd = Fixed::from_ratio(28, 10);
                                }
                            }
                        }
                    }
                    EnemyBehavior::BossBurnout => {
                        // Dual-State Thermodynamic Engine:
                        // <65% heat: steady ember stalker leaving Oil puddles;
                        // >=65% heat: RED-HOT OVERHEAT (+42% speed, heat rushes, ignites Oil, 6-way flame jets)!
                        contact = true;
                        self.advance_boss_phase(i);
                        if !self.cinematic && self.enemies[i].attack_cd <= Fixed::ZERO {
                            self.boss_spell(i);
                        }
                        let overheated = self.boss_arena.heat_pct >= Fixed::from_int(65);
                        let heat_mult = if overheated {
                            Fixed::from_ratio(142, 100)
                        } else {
                            Fixed::ONE
                        };
                        let phase = self.enemies[i].phase;
                        let sp = speed
                            * heat_mult
                            * (Fixed::ONE
                                + Fixed::from_int(i32::from(phase)) * Fixed::from_ratio(10, 100));
                        let in_charge = matches!(
                            self.enemies[i].state,
                            AiState::Windup | AiState::Dash | AiState::Recover
                        );
                        if in_charge {
                            self.boss_charge_ai(
                                i,
                                dirx,
                                diry,
                                sp,
                                if route.is_some() { Fixed::MAX } else { d },
                                overheated,
                                false,
                            );
                            vx = self.enemies[i].vx;
                            vy = self.enemies[i].vy;
                        } else {
                            self.enemies[i].state = AiState::Chase;
                            vx = dirx * sp;
                            vy = diry * sp;
                            if overheated {
                                // Ignite any Oil puddles near the overheated Burnout boss!
                                for p in &mut self.world_props.patches {
                                    if p.active
                                        && p.kind == SurfaceKind::Oil
                                        && dist(ex, ey, p.x, p.y)
                                            <= er + p.radius + Fixed::from_int(50)
                                    {
                                        p.kind = SurfaceKind::BurningOil;
                                        p.life = Fixed::from_int(6);
                                        p.max_life = Fixed::from_int(6);
                                    }
                                }
                            }
                            if !self.cinematic && self.enemies[i].attack_cd <= Fixed::ZERO {
                                let dmg = self.enemy_damage(&self.enemies[i]);
                                if overheated
                                    && route.is_none()
                                    && d >= Fixed::from_int(145)
                                    && d < Fixed::from_int(460)
                                    && self.rng.chance(Fixed::from_ratio(11, 20))
                                {
                                    self.boss_charge_ai(i, dirx, diry, sp, d, true, false);
                                    vx = self.enemies[i].vx;
                                    vy = self.enemies[i].vy;
                                } else if overheated {
                                    // 6-way orbiting flame-jet eruption + BurningOil trail!
                                    let base = self.enemies[i].anim;
                                    for k in 0..6i32 {
                                        let a = base + Fixed::from_int(k) * Fixed::PI / 3;
                                        self.spawn_enemy_shot(
                                            ex,
                                            ey,
                                            a,
                                            Fixed::from_int(285),
                                            dmg * Fixed::from_ratio(3, 5),
                                            ProjStyle::Fireball,
                                        );
                                    }
                                    self.spawn_surface(
                                        SurfaceKind::BurningOil,
                                        ex,
                                        ey,
                                        Fixed::from_int(76),
                                    );
                                    self.enemies[i].attack_cd = Fixed::from_ratio(19, 10);
                                } else {
                                    // Warm state: steady oil puddle + aimed 3-ember lob.
                                    self.spawn_surface(
                                        SurfaceKind::Oil,
                                        ex,
                                        ey,
                                        Fixed::from_int(72),
                                    );
                                    let aim = Fixed::atan2(py - ey, px - ex);
                                    for k in -1..=1i32 {
                                        self.spawn_enemy_shot(
                                            ex,
                                            ey,
                                            aim + Fixed::from_ratio(k * 20, 100),
                                            Fixed::from_int(250),
                                            dmg * Fixed::HALF,
                                            ProjStyle::Fireball,
                                        );
                                    }
                                    self.enemies[i].attack_cd = Fixed::from_ratio(25, 10);
                                }
                            }
                        }
                    }
                    EnemyBehavior::BossMergeHell => {
                        // Dual-Branch Mirror AI:
                        // - Blue `MergeIncoming`: orbits smoothly at ~215u firing cyan code curtains!
                        // - Red `HEAD`: aggressive melee flanker with brisk shadow-blinks & scissor cuts!
                        contact = true;
                        self.advance_boss_phase(i);
                        if !self.cinematic && self.enemies[i].attack_cd <= Fixed::ZERO {
                            self.boss_spell(i);
                        }
                        let is_incoming = self.enemies[i].boss_role == BossRole::MergeIncoming;
                        let sp = speed
                            * (Fixed::ONE
                                + Fixed::from_int(i32::from(self.enemies[i].phase))
                                    * Fixed::from_ratio(12, 100));
                        if self.enemies[i].state == AiState::Recover {
                            if self.enemies[i].state_time >= BOSS_BLINK_RECOVER {
                                self.enemies[i].state = AiState::Chase;
                                self.enemies[i].state_time = Fixed::ZERO;
                            }
                        } else if is_incoming {
                            // Blue `incoming` branch: orbits at ~215u keeping tension on the Git tether!
                            self.enemies[i].state = AiState::Chase;
                            if route.is_some() || d > Fixed::from_int(265) {
                                vx = dirx * sp;
                                vy = diry * sp;
                            } else if d < Fixed::from_int(165) {
                                vx = -dirx * sp * Fixed::from_ratio(4, 5) - diry * sp * Fixed::HALF;
                                vy = -diry * sp * Fixed::from_ratio(4, 5) + dirx * sp * Fixed::HALF;
                            } else {
                                vx = -diry * sp * Fixed::from_ratio(9, 10);
                                vy = dirx * sp * Fixed::from_ratio(9, 10);
                            }
                            if !self.cinematic && self.enemies[i].attack_cd <= Fixed::ZERO {
                                let aim = Fixed::atan2(py - ey, px - ex);
                                let dmg = self.enemy_damage(&self.enemies[i]) * Fixed::HALF;
                                for k in -2..=2i32 {
                                    self.spawn_enemy_shot(
                                        ex,
                                        ey,
                                        aim + Fixed::from_ratio(k * 16, 100),
                                        Fixed::from_int(265),
                                        dmg,
                                        ProjStyle::Merge,
                                    );
                                }
                                self.enemies[i].attack_cd = Fixed::from_ratio(22, 10);
                            }
                        } else {
                            // Red `HEAD` branch: relentless flanking melee stalker & blink assassin!
                            self.enemies[i].state = AiState::Chase;
                            vx = dirx * sp * Fixed::from_ratio(108, 100);
                            vy = diry * sp * Fixed::from_ratio(108, 100);
                            if !self.cinematic && self.enemies[i].attack_cd <= Fixed::ZERO {
                                if d >= Fixed::from_int(135)
                                    && self.rng.chance(Fixed::from_ratio(13, 20))
                                    && self.try_start_boss_blink(i)
                                {
                                    vx = Fixed::ZERO;
                                    vy = Fixed::ZERO;
                                } else {
                                    let aim = Fixed::atan2(py - ey, px - ex);
                                    let dmg = self.enemy_damage(&self.enemies[i])
                                        * Fixed::from_ratio(3, 5);
                                    for side in [-1i32, 1i32] {
                                        self.spawn_enemy_shot(
                                            ex,
                                            ey,
                                            aim + Fixed::from_ratio(side * 14, 100),
                                            Fixed::from_int(320),
                                            dmg,
                                            ProjStyle::Kunai,
                                        );
                                    }
                                    // P1 Flanking Dash-Clone: project a phantom mirror strike from
                                    // the opposite side of the player!
                                    if self.enemies[i].phase == 0 {
                                        let (rx0, ry0, rw, rh) = self.boss_arena_rect();
                                        let pad = Fixed::from_int(48);
                                        let fx = (px * 2 - ex).clamp(rx0 + pad, rx0 + rw - pad);
                                        let fy = (py * 2 - ey).clamp(ry0 + pad, ry0 + rh - pad);
                                        let faim = Fixed::atan2(py - fy, px - fx);
                                        self.boss_arena.merge_mirror_flash =
                                            Fixed::from_ratio(9, 20);
                                        self.boss_arena.merge_mirror_pos = (fx, fy);
                                        self.emit(SimEvent::Explosion {
                                            x: fx,
                                            y: fy,
                                            radius: Fixed::from_int(52),
                                            friendly: false,
                                        });
                                        for side in [-1i32, 1i32] {
                                            self.spawn_enemy_shot(
                                                fx,
                                                fy,
                                                faim + Fixed::from_ratio(side * 18, 100),
                                                Fixed::from_int(285),
                                                dmg,
                                                ProjStyle::Merge,
                                            );
                                        }
                                    }
                                    self.enemies[i].attack_cd = Fixed::from_ratio(18, 10);
                                }
                            }
                        }
                    }
                    EnemyBehavior::BossOutage => {
                        // Blackout Stalker: ZERO clumsy bull-rushes! Blinks through the dark
                        // room and fires high-priority crimson Rollback Disruptor bolts at any
                        // ServerRack currently being repaired!
                        contact = true;
                        self.advance_boss_phase(i);
                        if !self.cinematic && self.enemies[i].attack_cd <= Fixed::ZERO {
                            self.boss_spell(i);
                        }
                        let sp = speed
                            * (Fixed::ONE
                                + Fixed::from_int(i32::from(self.enemies[i].phase))
                                    * Fixed::from_ratio(10, 100));
                        if self.enemies[i].state == AiState::Recover {
                            if self.enemies[i].state_time >= BOSS_BLINK_RECOVER {
                                self.enemies[i].state = AiState::Chase;
                                self.enemies[i].state_time = Fixed::ZERO;
                            }
                        } else {
                            // Creeps smoothly along shadow flanks (angled 30° off direct line).
                            self.enemies[i].state = AiState::Chase;
                            let flank = if ((self.enemies[i].anim.to_int() / 4) & 1) == 0 {
                                Fixed::from_ratio(4, 10)
                            } else {
                                -Fixed::from_ratio(4, 10)
                            };
                            vx = (dirx - diry * flank) * sp;
                            vy = (diry + dirx * flank) * sp;
                            if !self.cinematic && self.enemies[i].attack_cd <= Fixed::ZERO {
                                let active_rack = self
                                    .boss_arena
                                    .nodes
                                    .iter()
                                    .find(|n| {
                                        n.active
                                            && n.kind == BossNodeKind::ServerRack
                                            && n.aux < Fixed::ONE
                                            && n.timer > Fixed::from_ratio(1, 5)
                                    })
                                    .map(|n| (n.x, n.y));
                                if let Some((rx, ry)) = active_rack {
                                    // Rollback Disruptor volley aimed straight at the rack under repair!
                                    let aim = Fixed::atan2(ry - ey, rx - ex);
                                    let dmg = self.enemy_damage(&self.enemies[i])
                                        * Fixed::from_ratio(3, 5);
                                    for k in -1..=1i32 {
                                        self.spawn_enemy_shot(
                                            ex,
                                            ey,
                                            aim + Fixed::from_ratio(k * 16, 100),
                                            Fixed::from_int(330),
                                            dmg,
                                            ProjStyle::Laser,
                                        );
                                    }
                                    self.emit(SimEvent::BossAccent {
                                        kind: EnemyId::ProdOutage,
                                    });
                                    self.enemies[i].attack_cd = Fixed::from_ratio(17, 10);
                                } else if d >= Fixed::from_int(130)
                                    && self.rng.chance(Fixed::from_ratio(13, 20))
                                    && self.try_start_boss_blink(i)
                                {
                                    self.emit(SimEvent::BossAccent {
                                        kind: EnemyId::ProdOutage,
                                    });
                                    vx = Fixed::ZERO;
                                    vy = Fixed::ZERO;
                                } else {
                                    let aim = Fixed::atan2(py - ey, px - ex);
                                    let dmg = self.enemy_damage(&self.enemies[i])
                                        * Fixed::from_ratio(3, 5);
                                    for k in -1..=1i32 {
                                        self.spawn_enemy_shot(
                                            ex,
                                            ey,
                                            aim + Fixed::from_ratio(k * 20, 100),
                                            Fixed::from_int(310),
                                            dmg,
                                            ProjStyle::Laser,
                                        );
                                    }
                                    self.enemies[i].attack_cd = Fixed::from_ratio(21, 10);
                                }
                            }
                        }
                    }
                    EnemyBehavior::BossTyrant => {
                        // 3-Beat Executive Cycle:
                        // Beat 0: Golden Scepter 7-bolt fan sweep
                        // Beat 1: Furniture-crushing Executive Charge (or tactical Blink)
                        // Beat 2: Redline Layoff Strike (`SkyKind::Sword` targeted blast)
                        contact = true;
                        self.advance_boss_phase(i);
                        if !self.cinematic && self.enemies[i].attack_cd <= Fixed::ZERO {
                            self.boss_spell(i);
                        }
                        let sp = speed
                            * (Fixed::ONE
                                + Fixed::from_int(i32::from(self.enemies[i].phase))
                                    * Fixed::from_ratio(12, 100));
                        let in_charge =
                            matches!(self.enemies[i].state, AiState::Windup | AiState::Dash);
                        if in_charge {
                            self.boss_charge_ai(
                                i,
                                dirx,
                                diry,
                                sp,
                                if route.is_some() { Fixed::MAX } else { d },
                                true,
                                false,
                            );
                            vx = self.enemies[i].vx;
                            vy = self.enemies[i].vy;
                        } else if self.enemies[i].state == AiState::Recover {
                            if self.enemies[i].state_time >= BOSS_BLINK_RECOVER {
                                self.enemies[i].state = AiState::Chase;
                                self.enemies[i].state_time = Fixed::ZERO;
                            }
                        } else {
                            self.enemies[i].state = AiState::Chase;
                            vx = dirx * sp;
                            vy = diry * sp;
                            if !self.cinematic && self.enemies[i].attack_cd <= Fixed::ZERO {
                                let beat = self.boss_arena.step_tick_cd.to_int().rem_euclid(3);
                                self.boss_arena.step_tick_cd = Fixed::from_int((beat + 1) % 3);
                                let dmg = self.enemy_damage(&self.enemies[i]);
                                match beat {
                                    0 => {
                                        // Beat 1: Golden Scepter 7-Bolt Wide Arc Sweep!
                                        let aim = Fixed::atan2(py - ey, px - ex);
                                        for k in -3..=3i32 {
                                            self.spawn_enemy_shot(
                                                ex,
                                                ey,
                                                aim + Fixed::from_ratio(k * 15, 100),
                                                Fixed::from_int(295),
                                                dmg * Fixed::HALF,
                                                ProjStyle::Star,
                                            );
                                        }
                                        self.enemies[i].attack_cd = Fixed::from_ratio(20, 10);
                                    }
                                    1 => {
                                        // Beat 2: Executive Charge or Tactical Blink!
                                        if route.is_none()
                                            && d >= Fixed::from_int(155)
                                            && d < Fixed::from_int(500)
                                        {
                                            self.boss_charge_ai(i, dirx, diry, sp, d, true, false);
                                            vx = self.enemies[i].vx;
                                            vy = self.enemies[i].vy;
                                        } else if !self.try_start_boss_blink(i) {
                                            self.enemies[i].attack_cd = Fixed::from_ratio(16, 10);
                                        }
                                    }
                                    _ => {
                                        // Beat 3: Redline Layoff Strike ahead of player (drops a
                                        // Judgment Sword Slam that plants into the floor for recall!).
                                        let (tx, ty) = self.boss_target(
                                            px + self.player.vx * Fixed::from_ratio(2, 5),
                                            py + self.player.vy * Fixed::from_ratio(2, 5),
                                        );
                                        self.add_hazard(Hazard {
                                            x: tx,
                                            y: ty,
                                            radius: Fixed::from_int(96),
                                            delay: Fixed::from_ratio(17, 20),
                                            total: Fixed::from_ratio(17, 20),
                                            damage: dmg * Fixed::from_ratio(4, 5),
                                            kind: HazardKind::Slam,
                                            sky: Some(SkyKind::Sword),
                                            palm: false,
                                            prop_ambush: false,
                                        });
                                        self.enemies[i].attack_cd = Fixed::from_ratio(21, 10);
                                    }
                                }
                            }
                        }
                    }
                    EnemyBehavior::BossKunIdol => {
                        // Trainee 2.5 (两年半练习生): rhythmic court dribble-strafe,
                        // wall-bouncing basketball shots, and Iron Shoulder Check (`铁山靠`)!
                        contact = true;
                        self.advance_boss_phase(i);
                        if !self.cinematic && self.enemies[i].attack_cd <= Fixed::ZERO {
                            self.boss_spell(i);
                        }
                        let phase = self.enemies[i].phase;
                        let spot_mult = if self.in_stage_spotlight(ex, ey) {
                            Fixed::from_ratio(114, 100)
                        } else {
                            Fixed::ONE
                        };
                        let sp = speed
                            * spot_mult
                            * (Fixed::ONE
                                + Fixed::from_int(i32::from(phase)) * Fixed::from_ratio(12, 100));
                        let in_charge = matches!(
                            self.enemies[i].state,
                            AiState::Windup | AiState::Dash | AiState::Recover
                        );
                        if in_charge {
                            self.boss_charge_ai(
                                i,
                                dirx,
                                diry,
                                sp,
                                if route.is_some() { Fixed::MAX } else { d },
                                true,
                                false,
                            );
                            vx = self.enemies[i].vx;
                            vy = self.enemies[i].vy;
                        } else {
                            // Rhythmic crossover dribble-strafe reversing every ~1.8s!
                            self.enemies[i].state = AiState::Chase;
                            let cross =
                                if ((self.enemies[i].anim * Fixed::from_ratio(5, 9)).to_int() & 1)
                                    == 0
                                {
                                    Fixed::from_ratio(75, 100)
                                } else {
                                    -Fixed::from_ratio(75, 100)
                                };
                            let radial = if d > Fixed::from_int(240) {
                                Fixed::from_ratio(75, 100)
                            } else if d < Fixed::from_int(130) {
                                -Fixed::from_ratio(35, 100)
                            } else {
                                Fixed::from_ratio(25, 100)
                            };
                            vx = (dirx * radial - diry * cross) * sp;
                            vy = (diry * radial + dirx * cross) * sp;
                            if !self.cinematic && self.enemies[i].attack_cd <= Fixed::ZERO {
                                if route.is_none()
                                    && d >= Fixed::from_int(145)
                                    && d < Fixed::from_int(440)
                                    && self.rng.chance(Fixed::from_ratio(9, 20))
                                {
                                    // Iron Shoulder Check (`铁山靠`)!
                                    self.boss_charge_ai(i, dirx, diry, sp, d, true, false);
                                    vx = self.enemies[i].vx;
                                    vy = self.enemies[i].vy;
                                } else {
                                    // Multi-bounce wall-ricochet spinning basketballs (`bounce_left: 2`)!
                                    let aim = Fixed::atan2(py - ey, px - ex);
                                    let dmg = self.enemy_damage(&self.enemies[i])
                                        * Fixed::from_ratio(3, 5);
                                    let count = if phase >= 2 { 3 } else { 2 };
                                    for k in 0..count {
                                        let off =
                                            Fixed::from_ratio((k * 2 - (count - 1)) * 22, 100);
                                        self.spawn_enemy_bouncy_shot(
                                            ex,
                                            ey,
                                            aim + off,
                                            Fixed::from_int(310),
                                            dmg,
                                            ProjStyle::Basketball,
                                            2,
                                        );
                                    }
                                    self.emit(SimEvent::BossAccent {
                                        kind: EnemyId::KunIdol,
                                    });
                                    self.enemies[i].attack_cd = Fixed::from_ratio(19, 10);
                                }
                            }
                        }
                    }
                    EnemyBehavior::BossMilkFrog => {
                        // Grand MilkFrog (终极奶蛙王): Cheek-Inflate Vacuum Inhale -> Gapped
                        // Golden Sonic Laugh-Waves + High-Arc Parabolic Frog Leap-Slam (double-hop
                        // in P3!) crushing office furniture on crater landing!
                        contact = true;
                        self.advance_boss_phase(i);
                        let phase = self.enemies[i].phase;
                        let sp = speed
                            * (Fixed::ONE
                                + Fixed::from_int(i32::from(phase)) * Fixed::from_ratio(10, 100));
                        if self.frog_inhale_active() {
                            // Braced & inflating cheeks while vacuum wind pulls hero inward!
                            self.enemies[i].state = AiState::Idle;
                            vx = Fixed::ZERO;
                            vy = Fixed::ZERO;
                        } else {
                            match self.enemies[i].state {
                                AiState::Laugh => {
                                    // Shakes in place roaring with golden sonic laughter!
                                    vx = Fixed::ZERO;
                                    vy = Fixed::ZERO;
                                    if self.enemies[i].state_time >= Fixed::from_ratio(18, 25) {
                                        self.enemies[i].state = AiState::Recover;
                                        self.enemies[i].state_time = Fixed::ZERO;
                                        self.enemies[i].attack_cd = Fixed::from_ratio(22, 10);
                                    }
                                }
                                AiState::Windup | AiState::Dash | AiState::Recover => {
                                    self.frog_leap_ai(
                                        i,
                                        dirx,
                                        diry,
                                        if route.is_some() { Fixed::MAX } else { d },
                                        true,
                                    );
                                    vx = self.enemies[i].vx;
                                    vy = self.enemies[i].vy;
                                    // Soaring high above floor during parabolic apex!
                                    if self.enemies[i].state == AiState::Dash
                                        && self.enemies[i].state_time > Fixed::from_ratio(3, 25)
                                        && self.enemies[i].state_time < Fixed::from_ratio(1, 2)
                                    {
                                        contact = false;
                                    }
                                }
                                _ => {
                                    if !self.cinematic && self.enemies[i].attack_cd <= Fixed::ZERO {
                                        self.boss_spell(i);
                                    }
                                    if self.frog_inhale_active() {
                                        self.enemies[i].state = AiState::Idle;
                                        vx = Fixed::ZERO;
                                        vy = Fixed::ZERO;
                                    } else {
                                        self.enemies[i].state = AiState::Chase;
                                        vx = dirx * sp;
                                        vy = diry * sp;
                                        if !self.cinematic
                                            && self.enemies[i].attack_cd <= Fixed::ZERO
                                        {
                                            if route.is_none()
                                                && d >= Fixed::from_int(145)
                                                && d < Fixed::from_int(440)
                                                && (d >= Fixed::from_int(230)
                                                    || self.rng.chance(Fixed::from_ratio(11, 20)))
                                            {
                                                // Parabolic High-Arc Frog Leap-Slam (double-hop in P3)!
                                                self.frog_leap_ai(i, dirx, diry, d, true);
                                                vx = self.enemies[i].vx;
                                                vy = self.enemies[i].vy;
                                            } else {
                                                // Cheek-Inflate Vacuum Inhale -> Gapped Sonic Laugh!
                                                self.start_frog_inhale_for(i);
                                                vx = Fixed::ZERO;
                                                vy = Fixed::ZERO;
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    EnemyBehavior::BossPieOverlord => {
                        // PPT Overlord (画饼总监): smooth mid-range Orbital Presenter Glide
                        // (~205u) keeping the dynamic 3-sector Pie Chart centered on the duel,
                        // emitting light divider-spoke shots along the 3 real sector borders!
                        contact = true;
                        self.advance_boss_phase(i);
                        if !self.cinematic && self.enemies[i].attack_cd <= Fixed::ZERO {
                            self.boss_spell(i);
                        }
                        let phase = self.enemies[i].phase;
                        let sp = speed
                            * (Fixed::ONE
                                + Fixed::from_int(i32::from(phase)) * Fixed::from_ratio(10, 100));
                        if self.enemies[i].state == AiState::Recover {
                            if self.enemies[i].state_time >= BOSS_BLINK_RECOVER {
                                self.enemies[i].state = AiState::Chase;
                                self.enemies[i].state_time = Fixed::ZERO;
                            }
                        } else {
                            self.enemies[i].state = AiState::Chase;
                            if route.is_some() || d > Fixed::from_int(255) {
                                vx = dirx * sp;
                                vy = diry * sp;
                            } else if d < Fixed::from_int(155) {
                                vx = -dirx * sp * Fixed::from_ratio(7, 10)
                                    - diry * sp * Fixed::from_ratio(7, 10);
                                vy = -diry * sp * Fixed::from_ratio(7, 10)
                                    + dirx * sp * Fixed::from_ratio(7, 10);
                            } else {
                                // Smooth executive orbit around the audience!
                                vx = -diry * sp;
                                vy = dirx * sp;
                            }
                            if !self.cinematic && self.enemies[i].attack_cd <= Fixed::ZERO {
                                let dmg = self.enemy_damage(&self.enemies[i]);
                                // Secondary pressure: 3 crisp spoke bolts along the live sector dividers
                                // (zero generic BossRing circles!).
                                for spoke in self.pie_divider_angles() {
                                    self.spawn_enemy_shot(
                                        ex,
                                        ey,
                                        spoke,
                                        Fixed::from_int(295),
                                        dmg * Fixed::from_ratio(11, 20),
                                        ProjStyle::Laser,
                                    );
                                }
                                self.emit(SimEvent::BossAccent {
                                    kind: EnemyId::PieChartOverlord,
                                });
                                self.enemies[i].attack_cd = (Fixed::from_ratio(26, 10)
                                    - Fixed::from_int(i32::from(phase)) * Fixed::from_ratio(2, 10))
                                .max(Fixed::from_ratio(20, 10));
                            }
                        }
                    }
                }
            }

            let (bw, bh) = self.world_bounds();
            let old_ex = self.enemies[i].x;
            let old_ey = self.enemies[i].y;
            let (kbx, kby) = (self.enemies[i].kb_vx, self.enemies[i].kb_vy);
            self.enemies[i].vx = vx;
            self.enemies[i].vy = vy;
            let nx = (old_ex + (vx + kbx) * dt).clamp(er, bw - er);
            let ny = (old_ey + (vy + kby) * dt).clamp(er, bh - er);
            self.move_enemy_to(i, nx, ny);
            if kbx != Fixed::ZERO || kby != Fixed::ZERO {
                const KB_DAMP: Fixed = Fixed::from_ratio(82, 100);
                const KB_EPS: Fixed = Fixed::from_int(4);
                let nkx = kbx * KB_DAMP;
                let nky = kby * KB_DAMP;
                if nkx.abs() < KB_EPS && nky.abs() < KB_EPS {
                    self.enemies[i].kb_vx = Fixed::ZERO;
                    self.enemies[i].kb_vy = Fixed::ZERO;
                } else {
                    self.enemies[i].kb_vx = nkx;
                    self.enemies[i].kb_vy = nky;
                }
            }
            // Heavy charging bosses bulldoze destructible office desks, chairs,
            // and cubicle partitions straight into splinters (sparing StonePillar & Shopkeeper)!
            // (MilkFrogKing soars high overhead and crushes furniture on crater landing instead.)
            if is_boss && self.enemies[i].state == AiState::Dash {
                let bulldozer = matches!(
                    self.enemies[i].kind,
                    EnemyId::Butcher | EnemyId::Golem | EnemyId::Tyrant | EnemyId::KunIdol
                ) || (self.enemies[i].kind == EnemyId::TheBurnout
                    && self.boss_arena.heat_pct >= Fixed::from_int(65));
                if bulldozer {
                    self.boss_bulldoze_furniture(
                        self.enemies[i].x,
                        self.enemies[i].y,
                        er + Fixed::from_int(8),
                    );
                }
            }
            // If a rushing/leaping boss slams flat into a solid wall/pillar, continue
            // the chained combo (re-aiming at the player) or transition cleanly into Recover.
            if is_boss
                && self.enemies[i].state == AiState::Dash
                && self.enemies[i].state_time > Fixed::from_ratio(1, 10)
            {
                let intended = dist(Fixed::ZERO, Fixed::ZERO, vx * dt, vy * dt);
                let moved = dist(old_ex, old_ey, self.enemies[i].x, self.enemies[i].y);
                if intended > Fixed::from_int(2) && moved * 4 < intended {
                    let bkind = self.enemies[i].kind;
                    let brole = self.enemies[i].boss_role;
                    let (bx, by) = (self.enemies[i].x, self.enemies[i].y);
                    if brole == BossRole::Standard && bkind == EnemyId::MilkFrogKing {
                        self.boss_bulldoze_furniture(bx, by, er + Fixed::from_int(54));
                        self.emit(SimEvent::Explosion {
                            x: bx,
                            y: by,
                            radius: Fixed::from_int(135),
                            friendly: false,
                        });
                    }
                    if self.enemies[i].charge_combo > 1 {
                        self.enemies[i].charge_combo -= 1;
                        self.enemies[i].state = AiState::Windup;
                        self.enemies[i].state_time = Fixed::ZERO;
                        let rd = dist(self.enemies[i].x, self.enemies[i].y, px, py)
                            .max(Fixed::from_ratio(1, 16));
                        self.enemies[i].dash_x = (px - self.enemies[i].x) / rd;
                        self.enemies[i].dash_y = (py - self.enemies[i].y) / rd;
                        self.enemies[i].vx = Fixed::ZERO;
                        self.enemies[i].vy = Fixed::ZERO;
                    } else {
                        self.enemies[i].charge_combo = 0;
                        self.enemies[i].charge_total = 0;
                        self.enemies[i].state = AiState::Recover;
                        self.enemies[i].state_time = Fixed::ZERO;
                        self.enemies[i].attack_cd = Fixed::from_int(2);
                        // Even when a wall cuts KunIdol's Iron Shoulder Check short,
                        // unleash a 3-way 2-bounce court basketball scatter!
                        if brole == BossRole::Standard && bkind == EnemyId::KunIdol {
                            let aim = Fixed::atan2(py - by, px - bx);
                            let dmg =
                                self.enemy_damage(&self.enemies[i]) * Fixed::from_ratio(11, 20);
                            for k in -1..=1 {
                                self.spawn_enemy_bouncy_shot(
                                    bx,
                                    by,
                                    aim + Fixed::from_ratio(k * 26, 100),
                                    Fixed::from_int(310),
                                    dmg,
                                    ProjStyle::Basketball,
                                    2,
                                );
                            }
                        }
                    }
                }
            }
            if !clock {
                self.enemies[i].facing = if is_boss
                    && matches!(self.enemies[i].state, AiState::Windup | AiState::Dash)
                {
                    Fixed::atan2(self.enemies[i].dash_y, self.enemies[i].dash_x)
                } else if is_boss && self.enemies[i].state == AiState::Blink {
                    Fixed::atan2(
                        self.enemies[i].dash_y - self.enemies[i].y,
                        self.enemies[i].dash_x - self.enemies[i].x,
                    )
                } else {
                    Fixed::atan2(diry, dirx)
                };
            }
            let player_d = dist(ex, ey, real_px, real_py);
            if contact
                && player_d < er + self.player.radius
                && self.tower.shot_path_clear(ex, ey, real_px, real_py)
            {
                let dmg = self.enemy_damage(&self.enemies[i]);
                // Contact distance was tested before the movement step.
                let e = Enemy {
                    x: ex,
                    y: ey,
                    ..self.enemies[i]
                };
                self.hurt_from(super::Threat::Body(e), dmg, ex, ey);
            }
            if contact
                && self.intern.active
                && self.intern.hurt_cd <= Fixed::ZERO
                && dist(ex, ey, self.intern.x, self.intern.y) < er + Fixed::from_int(14)
                && self
                    .tower
                    .shot_path_clear(ex, ey, self.intern.x, self.intern.y)
            {
                let dmg = self.enemy_damage(&self.enemies[i]) * Fixed::HALF;
                self.hurt_intern(dmg);
            }
        }
        self.feats.scores.high(super::RunStat::Crowd, alive);
        self.feats.scores.high(super::RunStat::Burning, burning);
        self.feats.scores.high(super::RunStat::Chilled, chilled);
    }

    /// Emit either the full pattern or none. A half volley would teach
    /// the player that an unsafe lane is safe. One pulse feeds the FX bus.
    fn clock_volley(&mut self, i: usize, pattern: ClockPattern) {
        let directions = pattern.directions();
        if self.projectiles.len() + directions.len() > super::MAX_PROJECTILES {
            return;
        }
        let e = &self.enemies[i];
        let (x, y, damage) = (e.x, e.y, self.enemy_damage(e));
        let speed = pattern.speed();
        let style = match pattern {
            ClockPattern::Cross => ProjStyle::Star,
            ClockPattern::Skew => ProjStyle::Kunai,
        };
        for [dx, dy] in directions {
            self.push_enemy_projectile(x, y, [dx * speed, dy * speed], damage, style);
        }
        self.emit(SimEvent::EnemyShot { x, y });
    }

    /// Distance to the first blocking tile or outer edge along a fixed lane.
    /// Only queried during the warning. Trim the entire ray, including gaps
    /// between dashes, so it can never reappear on the far side of a wall.
    pub(crate) fn clock_reach(
        &self,
        e: &Enemy,
        [dx, dy]: [Fixed; 2],
        pattern: ClockPattern,
    ) -> Fixed {
        let (w, h) = self.world_bounds();
        let mut reach = pattern.speed() * 4;
        for (pos, dir, bound) in [(e.x, dx, w), (e.y, dy, h)] {
            if dir > Fixed::ZERO {
                reach = reach.min((bound - pos) / dir);
            } else if dir < Fixed::ZERO {
                reach = reach.min(-pos / dir);
            }
        }
        self.tower.ray_limit(e.x, e.y, dx, dy, reach)
    }

    /// Dedicated AI for the 4 special/hidden BossRole encounters so they never
    /// copy their underlying hull's movement or attack loops.
    fn special_boss_ai(
        &mut self,
        i: usize,
        dirx: Fixed,
        diry: Fixed,
        speed: Fixed,
        d: Fixed,
        routed: bool,
    ) -> (Fixed, Fixed) {
        let role = self.enemies[i].boss_role;
        let phase = self.enemies[i].phase;
        let (ex, ey) = (self.enemies[i].x, self.enemies[i].y);
        let (px, py) = self.enemy_target(ex, ey);
        let sp =
            speed * (Fixed::ONE + Fixed::from_int(i32::from(phase)) * Fixed::from_ratio(11, 100));

        if self.enemies[i].state == AiState::Recover {
            if self.enemies[i].state_time >= BOSS_BLINK_RECOVER {
                self.enemies[i].state = AiState::Chase;
                self.enemies[i].state_time = Fixed::ZERO;
            }
            return (Fixed::ZERO, Fixed::ZERO);
        }

        match role {
            BossRole::LegacyMonolith => {
                // Immovable Mainframe Fortress: glacial 22% drift, NEVER bull-rushes!
                // Fires rotating 6-spoke emerald prism volleys around its chassis.
                self.enemies[i].state = AiState::Idle;
                let vx = dirx * sp * Fixed::from_ratio(22, 100);
                let vy = diry * sp * Fixed::from_ratio(22, 100);
                if !self.cinematic && self.enemies[i].attack_cd <= Fixed::ZERO {
                    let base = self.enemies[i].anim * Fixed::from_ratio(7, 10);
                    let dmg = self.enemy_damage(&self.enemies[i]) * Fixed::from_ratio(3, 5);
                    for k in 0..6i32 {
                        let a = base + Fixed::from_int(k) * Fixed::PI / 3;
                        self.spawn_enemy_shot(
                            ex,
                            ey,
                            a,
                            Fixed::from_int(240),
                            dmg,
                            ProjStyle::Star,
                        );
                    }
                    self.emit(SimEvent::BossAccent {
                        kind: EnemyId::Golem,
                    });
                    self.enemies[i].attack_cd = Fixed::from_ratio(23, 10);
                }
                (vx, vy)
            }
            BossRole::Undefined404 => {
                // True Glitch Entity: frequent spatial mirror-blinks + wall-rebounding
                // glitch bolts (`bounce_left = 1`) in 4-way diamond bursts!
                self.enemies[i].state = AiState::Chase;
                let jitter = if ((self.enemies[i].anim * 5).to_int() & 1) == 0 {
                    Fixed::from_ratio(35, 100)
                } else {
                    -Fixed::from_ratio(35, 100)
                };
                let mut vx = (dirx - diry * jitter) * sp;
                let mut vy = (diry + dirx * jitter) * sp;
                if !self.cinematic && self.enemies[i].attack_cd <= Fixed::ZERO {
                    if d >= Fixed::from_int(130)
                        && self.rng.chance(Fixed::from_ratio(11, 20))
                        && self.try_start_boss_blink(i)
                    {
                        vx = Fixed::ZERO;
                        vy = Fixed::ZERO;
                    } else {
                        let aim = Fixed::atan2(py - ey, px - ex);
                        let dmg = self.enemy_damage(&self.enemies[i]) * Fixed::from_ratio(3, 5);
                        for k in 0..4i32 {
                            let a = aim + Fixed::from_int(k) * Fixed::PI * Fixed::HALF;
                            self.spawn_enemy_bouncy_shot(
                                ex,
                                ey,
                                a,
                                Fixed::from_int(295),
                                dmg,
                                ProjStyle::Bsod,
                                1,
                            );
                        }
                        self.enemies[i].attack_cd = Fixed::from_ratio(18, 10);
                    }
                }
                (vx, vy)
            }
            BossRole::NasdaqBehemoth => {
                // 6s Bull/Bear K-Line Cycle:
                // Bull (`nasdaq_bull == true`): steady golden-green advance + 5-way rising star spreads
                // Bear (`nasdaq_bull == false`): aggressive +28% speed chase/dash + fast crimson K-line spikes!
                let bull = self.boss_arena.nasdaq_bull;
                let in_charge = matches!(self.enemies[i].state, AiState::Windup | AiState::Dash);
                if in_charge {
                    self.boss_charge_ai(
                        i,
                        dirx,
                        diry,
                        sp * Fixed::from_ratio(128, 100),
                        if routed { Fixed::MAX } else { d },
                        true,
                        false,
                    );
                    return (self.enemies[i].vx, self.enemies[i].vy);
                }
                self.enemies[i].state = AiState::Chase;
                let mult = if bull {
                    Fixed::from_ratio(85, 100)
                } else {
                    Fixed::from_ratio(128, 100)
                };
                let mut vx = dirx * sp * mult;
                let mut vy = diry * sp * mult;
                if !self.cinematic && self.enemies[i].attack_cd <= Fixed::ZERO {
                    let dmg = self.enemy_damage(&self.enemies[i]);
                    if !bull
                        && !routed
                        && d >= Fixed::from_int(160)
                        && d < Fixed::from_int(460)
                        && self.rng.chance(Fixed::HALF)
                    {
                        self.boss_charge_ai(i, dirx, diry, sp * mult, d, true, false);
                        vx = self.enemies[i].vx;
                        vy = self.enemies[i].vy;
                    } else if bull {
                        // Bull Market: 5-way rising emerald-gold star spreads!
                        let aim = Fixed::atan2(py - ey, px - ex);
                        for k in -2..=2i32 {
                            self.spawn_enemy_shot(
                                ex,
                                ey,
                                aim + Fixed::from_ratio(k * 16, 100),
                                Fixed::from_int(255),
                                dmg * Fixed::from_ratio(3, 5),
                                ProjStyle::Star,
                            );
                        }
                        self.enemies[i].attack_cd = Fixed::from_ratio(21, 10);
                    } else {
                        // Bear Market: rapid downward crimson K-line rain from upper ceiling!
                        let (rx0, ry0, rw, _) = self.boss_arena_rect();
                        let top_y = ry0 + Fixed::from_int(34);
                        for k in -2..=2i32 {
                            let sx = (px + Fixed::from_int(k * 76))
                                .clamp(rx0 + Fixed::from_int(44), rx0 + rw - Fixed::from_int(44));
                            self.spawn_enemy_shot(
                                sx,
                                top_y,
                                Fixed::PI * Fixed::HALF,
                                Fixed::from_int(345),
                                dmg * Fixed::from_ratio(3, 5),
                                ProjStyle::Laser,
                            );
                        }
                        self.enemies[i].attack_cd = Fixed::from_ratio(16, 10);
                    }
                }
                (vx, vy)
            }
            BossRole::DebtCollector => {
                // Relentless Audit Hunter: corner-cutting flank blinks + red audit-seal cross volleys!
                self.enemies[i].state = AiState::Chase;
                let mut vx = dirx * sp * Fixed::from_ratio(108, 100);
                let mut vy = diry * sp * Fixed::from_ratio(108, 100);
                if !self.cinematic && self.enemies[i].attack_cd <= Fixed::ZERO {
                    if d >= Fixed::from_int(145)
                        && self.rng.chance(Fixed::from_ratio(13, 20))
                        && self.try_start_boss_blink(i)
                    {
                        vx = Fixed::ZERO;
                        vy = Fixed::ZERO;
                    } else {
                        let aim = Fixed::atan2(py - ey, px - ex);
                        let dmg = self.enemy_damage(&self.enemies[i]) * Fixed::from_ratio(3, 5);
                        let style = if self
                            .boss_arena
                            .nodes
                            .iter()
                            .any(|n| n.active && n.kind == BossNodeKind::BillDrone)
                        {
                            ProjStyle::InterestChain
                        } else {
                            ProjStyle::BossOrb
                        };
                        for k in 0..4i32 {
                            let a = aim + Fixed::from_int(k) * Fixed::PI * Fixed::HALF;
                            self.spawn_enemy_shot(ex, ey, a, Fixed::from_int(305), dmg, style);
                        }
                        self.enemies[i].attack_cd = Fixed::from_ratio(18, 10);
                    }
                }
                (vx, vy)
            }
            _ => (dirx * sp, diry * sp),
        }
    }

    /// True while this boss is actively sweeping its rotating arena laser.
    fn boss_sweeping(&self, uid: u32) -> bool {
        self.boss_arena.laser.active && self.boss_arena.laser_uid == Some(uid)
    }

    /// Bull-rush dash speed for a boss scaled from its effective chase speed.
    fn boss_charge_speed(speed: Fixed) -> Fixed {
        (speed * Fixed::from_ratio(46, 10)).clamp(Fixed::from_int(420), Fixed::from_int(560))
    }

    /// Exact visible and physical length of a charging/leaping boss's trajectory,
    /// trimmed by outer bounds and solid Tower walls.
    pub(crate) fn boss_charge_reach(&self, e: &Enemy) -> Fixed {
        let mut reach = if e.kind == EnemyId::MilkFrogKing && e.boss_role == BossRole::Standard {
            FROG_LEAP_SPEED * BOSS_CHARGE_DURATION
        } else {
            let phase_mult =
                Fixed::ONE + Fixed::from_int(i32::from(e.phase)) * Fixed::from_ratio(12, 100);
            let speed = e.kind.def().speed * phase_mult;
            Self::boss_charge_speed(speed) * BOSS_CHARGE_DURATION
        };
        let (w, h) = self.world_bounds();
        for (pos, dir, bound) in [(e.x, e.dash_x, w), (e.y, e.dash_y, h)] {
            if dir > Fixed::from_ratio(1, 256) {
                reach = reach.min(((bound - e.radius) - pos).max(Fixed::ZERO) / dir);
            } else if dir < -Fixed::from_ratio(1, 256) {
                reach = reach.min((pos - e.radius).max(Fixed::ZERO) / (-dir));
            }
        }
        self.tower.ray_limit(e.x, e.y, e.dash_x, e.dash_y, reach)
    }

    /// Dedicated parabolic High-Arc Frog Leap-Slam for `MilkFrogKing` (replaces generic
    /// Butcher bull-rush!): crouches in `Windup`, launches airborne over floor hazards while
    /// projecting a growing crater shadow at the exact landing spot, crushes nearby office
    /// furniture on touchdown, and performs a crisp double-hop in P3!
    fn frog_leap_ai(&mut self, i: usize, dirx: Fixed, diry: Fixed, d: Fixed, can_start: bool) {
        match self.enemies[i].state {
            AiState::Windup => {
                self.enemies[i].vx = Fixed::ZERO;
                self.enemies[i].vy = Fixed::ZERO;
                let windup = self.enemies[i].charge_windup();
                if self.enemies[i].state_time >= windup {
                    let reach = self.boss_charge_reach(&self.enemies[i]);
                    let (bx, by, dx, dy) = (
                        self.enemies[i].x,
                        self.enemies[i].y,
                        self.enemies[i].dash_x,
                        self.enemies[i].dash_y,
                    );
                    let (lx, ly) = self.boss_target(bx + dx * reach, by + dy * reach);
                    let dmg = self.enemy_damage(&self.enemies[i]);
                    self.enemies[i].state = AiState::Dash;
                    self.enemies[i].state_time = Fixed::ZERO;
                    self.add_hazard(Hazard {
                        x: lx,
                        y: ly,
                        radius: Fixed::from_int(118),
                        delay: BOSS_CHARGE_DURATION,
                        total: BOSS_CHARGE_DURATION,
                        damage: dmg * Fixed::from_ratio(3, 4),
                        kind: HazardKind::Slam,
                        sky: None,
                        palm: false,
                        prop_ambush: false,
                    });
                    self.emit(SimEvent::BossAccent {
                        kind: EnemyId::MilkFrogKing,
                    });
                }
            }
            AiState::Dash => {
                self.enemies[i].vx = self.enemies[i].dash_x * FROG_LEAP_SPEED;
                self.enemies[i].vy = self.enemies[i].dash_y * FROG_LEAP_SPEED;
                if self.enemies[i].state_time >= BOSS_CHARGE_DURATION {
                    let (bx, by, br, phase) = (
                        self.enemies[i].x,
                        self.enemies[i].y,
                        self.enemies[i].radius,
                        self.enemies[i].phase,
                    );
                    // Heavy crater touchdown: crush nearby office furniture into splinters!
                    self.boss_bulldoze_furniture(bx, by, br + Fixed::from_int(54));
                    self.emit(SimEvent::Explosion {
                        x: bx,
                        y: by,
                        radius: Fixed::from_int(135),
                        friendly: false,
                    });
                    if self.enemies[i].charge_combo > 1 {
                        // P3 double-hop: quick re-aim coil into second frog leap!
                        self.enemies[i].charge_combo -= 1;
                        self.enemies[i].state = AiState::Windup;
                        self.enemies[i].state_time = Fixed::ZERO;
                        self.enemies[i].dash_x = dirx;
                        self.enemies[i].dash_y = diry;
                        self.enemies[i].vx = Fixed::ZERO;
                        self.enemies[i].vy = Fixed::ZERO;
                    } else {
                        self.enemies[i].charge_combo = 0;
                        self.enemies[i].charge_total = 0;
                        self.enemies[i].state = AiState::Recover;
                        self.enemies[i].state_time = Fixed::ZERO;
                        self.enemies[i].attack_cd = if phase >= 2 {
                            Fixed::from_ratio(9, 5)
                        } else {
                            Fixed::from_ratio(21, 10)
                        };
                    }
                }
            }
            AiState::Recover => {
                self.enemies[i].vx = Fixed::ZERO;
                self.enemies[i].vy = Fixed::ZERO;
                if self.enemies[i].state_time >= BOSS_CHARGE_RECOVER {
                    self.enemies[i].state = AiState::Chase;
                    self.enemies[i].state_time = Fixed::ZERO;
                }
            }
            _ => {
                if !self.cinematic
                    && can_start
                    && d < Fixed::from_int(460)
                    && self.enemies[i].attack_cd <= Fixed::ZERO
                {
                    let hops = if self.enemies[i].phase >= 2 { 2 } else { 1 };
                    self.enemies[i].charge_total = hops;
                    self.enemies[i].charge_combo = hops;
                    self.enemies[i].state = AiState::Windup;
                    self.enemies[i].state_time = Fixed::ZERO;
                    self.enemies[i].dash_x = dirx;
                    self.enemies[i].dash_y = diry;
                    self.enemies[i].vx = Fixed::ZERO;
                    self.enemies[i].vy = Fixed::ZERO;
                }
            }
        }
    }

    /// Long-range telegraphed bull-rush charge for heavy & predator bosses.
    #[allow(clippy::too_many_arguments)]
    fn boss_charge_ai(
        &mut self,
        i: usize,
        dirx: Fixed,
        diry: Fixed,
        speed: Fixed,
        d: Fixed,
        can_start: bool,
        post_slam: bool,
    ) {
        match self.enemies[i].state {
            AiState::Windup => {
                self.enemies[i].vx = Fixed::ZERO;
                self.enemies[i].vy = Fixed::ZERO;
                let windup = self.enemies[i].charge_windup();
                if self.enemies[i].state_time >= windup {
                    let (bx, by, dx, dy) = (
                        self.enemies[i].x,
                        self.enemies[i].y,
                        self.enemies[i].dash_x,
                        self.enemies[i].dash_y,
                    );
                    self.enemies[i].state = AiState::Dash;
                    self.enemies[i].state_time = Fixed::ZERO;
                    self.emit(SimEvent::BossCharge {
                        x: bx,
                        y: by,
                        dx,
                        dy,
                    });
                }
            }
            AiState::Dash => {
                let cs = Self::boss_charge_speed(speed);
                self.enemies[i].vx = self.enemies[i].dash_x * cs;
                self.enemies[i].vy = self.enemies[i].dash_y * cs;
                if self.enemies[i].state_time >= BOSS_CHARGE_DURATION {
                    let (bx, by, phase) =
                        (self.enemies[i].x, self.enemies[i].y, self.enemies[i].phase);
                    if self.enemies[i].charge_combo > 1 {
                        self.enemies[i].charge_combo -= 1;
                        self.enemies[i].state = AiState::Windup;
                        self.enemies[i].state_time = Fixed::ZERO;
                        self.enemies[i].dash_x = dirx;
                        self.enemies[i].dash_y = diry;
                        self.enemies[i].vx = Fixed::ZERO;
                        self.enemies[i].vy = Fixed::ZERO;
                    } else {
                        self.enemies[i].charge_combo = 0;
                        self.enemies[i].charge_total = 0;
                        self.enemies[i].state = AiState::Recover;
                        self.enemies[i].state_time = Fixed::ZERO;
                        self.enemies[i].attack_cd = (Fixed::from_ratio(13, 5)
                            - Fixed::from_int(i32::from(phase)) * Fixed::from_ratio(3, 10))
                        .max(Fixed::from_int(2));
                        if post_slam
                            && (self.enemies[i].kind == EnemyId::MilkFrogKing
                                || dist(bx, by, self.player.x, self.player.y)
                                    < Fixed::from_int(220))
                        {
                            let dmg = self.enemy_damage(&self.enemies[i]);
                            self.add_hazard(Hazard {
                                x: bx,
                                y: by,
                                radius: Fixed::from_int(125),
                                delay: Fixed::from_ratio(11, 20),
                                total: Fixed::from_ratio(11, 20),
                                damage: dmg,
                                kind: HazardKind::Slam,
                                sky: None,
                                palm: false,
                                prop_ambush: false,
                            });
                            self.boss_bulldoze_furniture(
                                bx,
                                by,
                                self.enemies[i].radius + Fixed::from_int(28),
                            );
                        }
                        // Signature finish volleys on rush completion:
                        // Butcher hurls arcing Returning Boomerang Cleaver(s);
                        // KunIdol scatters a 3-way 2-bounce court basketball fan!
                        let bkind = self.enemies[i].kind;
                        if self.enemies[i].boss_role == BossRole::Standard {
                            let (tx, ty) = self.enemy_target(bx, by);
                            if bkind == EnemyId::Butcher {
                                let aim = Fixed::atan2(ty - by, tx - bx);
                                let dmg =
                                    self.enemy_damage(&self.enemies[i]) * Fixed::from_ratio(4, 5);
                                if phase >= 1 {
                                    for side in [-1i32, 1i32] {
                                        self.spawn_enemy_boomerang_cleaver(
                                            bx,
                                            by,
                                            aim + Fixed::from_ratio(side * 22, 100),
                                            Fixed::from_int(385),
                                            dmg,
                                            side,
                                        );
                                    }
                                } else {
                                    let curve = if (self.enemies[i].anim.to_int() & 1) == 0 {
                                        1
                                    } else {
                                        -1
                                    };
                                    self.spawn_enemy_boomerang_cleaver(
                                        bx,
                                        by,
                                        aim,
                                        Fixed::from_int(380),
                                        dmg,
                                        curve,
                                    );
                                }
                            } else if bkind == EnemyId::KunIdol {
                                let aim = Fixed::atan2(ty - by, tx - bx);
                                let dmg =
                                    self.enemy_damage(&self.enemies[i]) * Fixed::from_ratio(11, 20);
                                for k in -1..=1 {
                                    self.spawn_enemy_bouncy_shot(
                                        bx,
                                        by,
                                        aim + Fixed::from_ratio(k * 26, 100),
                                        Fixed::from_int(310),
                                        dmg,
                                        ProjStyle::Basketball,
                                        2,
                                    );
                                }
                            }
                        }
                    }
                }
            }
            AiState::Recover => {
                self.enemies[i].vx = Fixed::ZERO;
                self.enemies[i].vy = Fixed::ZERO;
                if self.enemies[i].state_time >= BOSS_CHARGE_RECOVER {
                    self.enemies[i].state = AiState::Chase;
                    self.enemies[i].state_time = Fixed::ZERO;
                }
            }
            _ => {
                self.enemies[i].state = AiState::Chase;
                self.enemies[i].vx = dirx * speed;
                self.enemies[i].vy = diry * speed;
                if !self.cinematic
                    && can_start
                    && d < Fixed::from_int(520)
                    && self.enemies[i].attack_cd <= Fixed::ZERO
                {
                    let combo = if self.enemies[i].kind == EnemyId::Butcher
                        && self.enemies[i].boss_role == BossRole::Standard
                        && self.enemies[i].phase >= 1
                    {
                        3
                    } else {
                        1
                    };
                    self.enemies[i].charge_total = combo;
                    self.enemies[i].charge_combo = combo;
                    self.enemies[i].state = AiState::Windup;
                    self.enemies[i].state_time = Fixed::ZERO;
                    self.enemies[i].dash_x = dirx;
                    self.enemies[i].dash_y = diry;
                    self.enemies[i].vx = Fixed::ZERO;
                    self.enemies[i].vy = Fixed::ZERO;
                }
            }
        }
    }

    /// Pick a fair, walkable flank/intercept destination inside the boss arena
    /// with a guaranteed no-telefrag margin around the player.
    fn find_blink_spot(&self, i: usize) -> Option<(Fixed, Fixed)> {
        let e = &self.enemies[i];
        let er = e.radius;
        let mob = e.mobility();
        let (rx0, ry0, rw, rh) = self.boss_arena_rect();
        let pad = (er + Fixed::from_int(14))
            .min(rw * Fixed::HALF - Fixed::from_int(8))
            .min(rh * Fixed::HALF - Fixed::from_int(8))
            .max(er);
        let min_x = rx0 + pad;
        let max_x = (rx0 + rw - pad).max(min_x);
        let min_y = ry0 + pad;
        let max_y = (ry0 + rh - pad).max(min_y);
        let (px, py) = (self.player.x, self.player.y);
        let safe_player = er + self.player.radius + Fixed::from_int(60);
        let min_leap = Fixed::from_int(130);
        // Undefined404 attempts a true spatial mirror-blink across room center first!
        if e.boss_role == BossRole::Undefined404 {
            let rcx = rx0 + rw * Fixed::HALF;
            let rcy = ry0 + rh * Fixed::HALF;
            let mx = (rcx * 2 - px).clamp(min_x, max_x);
            let my = (rcy * 2 - py).clamp(min_y, max_y);
            if dist(mx, my, px, py) >= safe_player
                && dist(mx, my, e.x, e.y) >= min_leap
                && self.tower.fits(mx, my, er, mob)
            {
                let blocked_by_pillar = self.boss_arena.nodes.iter().any(|n| {
                    n.active
                        && matches!(
                            n.kind,
                            super::boss_ai::BossNodeKind::StonePillar
                                | super::boss_ai::BossNodeKind::SupportPillar
                        )
                        && dist(mx, my, n.x, n.y) < er + n.radius + Fixed::from_int(8)
                });
                if !blocked_by_pillar {
                    return Some((mx, my));
                }
            }
        }
        let mut base_angle = if self.player.vx != Fixed::ZERO || self.player.vy != Fixed::ZERO {
            Fixed::atan2(self.player.vy, self.player.vx)
        } else {
            Fixed::atan2(e.y - py, e.x - px) + Fixed::PI
        };
        // ProdOutage stalks from BEHIND the player's back in the dark!
        if e.boss_role == BossRole::Standard && e.kind == EnemyId::ProdOutage {
            base_angle += Fixed::PI;
        }
        let ring = Fixed::from_int(152);
        let offsets = [0i32, 50, -50, 100, -100, 145, -145, 180];
        for deg in offsets {
            let a = base_angle + super::deg_to_rad(Fixed::from_int(deg));
            let cx = (px + Fixed::cos_rad(a) * ring).clamp(min_x, max_x);
            let cy = (py + Fixed::sin_rad(a) * ring).clamp(min_y, max_y);
            if dist(cx, cy, px, py) < safe_player || dist(cx, cy, e.x, e.y) < min_leap {
                continue;
            }
            if !self.tower.fits(cx, cy, er, mob) {
                continue;
            }
            let blocked_by_pillar = self.boss_arena.nodes.iter().any(|n| {
                n.active
                    && matches!(
                        n.kind,
                        super::boss_ai::BossNodeKind::StonePillar
                            | super::boss_ai::BossNodeKind::SupportPillar
                    )
                    && dist(cx, cy, n.x, n.y) < er + n.radius + Fixed::from_int(8)
            });
            if blocked_by_pillar {
                continue;
            }
            return Some((cx, cy));
        }
        None
    }

    /// Begin a telegraphed spatial blink if a valid landing rift exists.
    pub(crate) fn try_start_boss_blink(&mut self, i: usize) -> bool {
        let Some((tx, ty)) = self.find_blink_spot(i) else {
            return false;
        };
        self.enemies[i].state = AiState::Blink;
        self.enemies[i].state_time = Fixed::ZERO;
        self.enemies[i].dash_x = tx;
        self.enemies[i].dash_y = ty;
        self.enemies[i].vx = Fixed::ZERO;
        self.enemies[i].vy = Fixed::ZERO;
        true
    }

    /// Advance a blinking boss; returns true on the exact tick it materializes.
    fn boss_blink_tick(&mut self, i: usize) -> bool {
        self.enemies[i].vx = Fixed::ZERO;
        self.enemies[i].vy = Fixed::ZERO;
        if self.enemies[i].state_time < BOSS_BLINK_WINDUP {
            return false;
        }
        let (old_x, old_y, tx, ty, er, mob, phase) = (
            self.enemies[i].x,
            self.enemies[i].y,
            self.enemies[i].dash_x,
            self.enemies[i].dash_y,
            self.enemies[i].radius,
            self.enemies[i].mobility(),
            self.enemies[i].phase,
        );
        let (fx, fy) = if self.tower.fits(tx, ty, er, mob) {
            (tx, ty)
        } else {
            self.floor_drop(tx, ty, er)
        };
        self.enemies[i].x = fx;
        self.enemies[i].y = fy;
        self.enemies[i].state = AiState::Recover;
        self.enemies[i].state_time = Fixed::ZERO;
        self.enemies[i].hit_flash = Fixed::from_ratio(9, 50);
        let (aim_x, aim_y) = self.enemy_target(fx, fy);
        self.enemies[i].facing = Fixed::atan2(aim_y - fy, aim_x - fx);
        self.enemies[i].attack_cd = (Fixed::from_ratio(16, 5)
            - Fixed::from_int(i32::from(phase)) * Fixed::from_ratio(2, 5))
        .max(Fixed::from_ratio(11, 5));
        self.emit(SimEvent::BossBlink {
            x0: old_x,
            y0: old_y,
            x1: fx,
            y1: fy,
        });
        let aim = Fixed::atan2(aim_y - fy, aim_x - fx);
        let dmg = self.enemy_damage(&self.enemies[i]);
        for k in -1..=1 {
            let a = aim + Fixed::from_ratio(k * 26, 100);
            self.spawn_enemy_shot(
                fx,
                fy,
                a,
                Fixed::from_int(290),
                dmg * Fixed::from_ratio(3, 5),
                ProjStyle::BossOrb,
            );
        }
        true
    }

    /// Shared windup/dash/recover cycle for standard Charger mobs.
    fn charger_ai(&mut self, i: usize, dirx: Fixed, diry: Fixed, speed: Fixed, d: Fixed) {
        match self.enemies[i].state {
            AiState::Windup => {
                self.enemies[i].vx = Fixed::ZERO;
                self.enemies[i].vy = Fixed::ZERO;
                if self.enemies[i].state_time >= Fixed::HALF {
                    self.enemies[i].state = AiState::Dash;
                    self.enemies[i].state_time = Fixed::ZERO;
                }
            }
            AiState::Dash => {
                self.enemies[i].vx = self.enemies[i].dash_x * speed * Fixed::from_int(3);
                self.enemies[i].vy = self.enemies[i].dash_y * speed * Fixed::from_int(3);
                if self.enemies[i].state_time >= Fixed::from_ratio(2, 5) {
                    self.enemies[i].state = AiState::Recover;
                    self.enemies[i].state_time = Fixed::ZERO;
                    self.enemies[i].attack_cd = Fixed::from_ratio(3, 2);
                }
            }
            AiState::Recover => {
                self.enemies[i].vx = Fixed::ZERO;
                self.enemies[i].vy = Fixed::ZERO;
                if self.enemies[i].state_time >= Fixed::from_ratio(3, 5) {
                    self.enemies[i].state = AiState::Chase;
                    self.enemies[i].state_time = Fixed::ZERO;
                }
            }
            _ => {
                self.enemies[i].state = AiState::Chase;
                self.enemies[i].vx = dirx * speed;
                self.enemies[i].vy = diry * speed;
                if !self.cinematic
                    && d < Fixed::from_int(280)
                    && self.enemies[i].attack_cd <= Fixed::ZERO
                {
                    self.enemies[i].state = AiState::Windup;
                    self.enemies[i].state_time = Fixed::ZERO;
                    self.enemies[i].dash_x = dirx;
                    self.enemies[i].dash_y = diry;
                    self.enemies[i].vx = Fixed::ZERO;
                    self.enemies[i].vy = Fixed::ZERO;
                }
            }
        }
    }

    fn advance_boss_phase(&mut self, i: usize) {
        if self.enemies[i].hp <= Fixed::ZERO || self.enemies[i].boss_role == BossRole::Phantom {
            return;
        }
        if self.enemies[i].merge_branch() && self.boss_arena.merge_split_done {
            return;
        }
        let e = &self.enemies[i];
        let p1_hp = super::boss_ai::boss_phase_threshold_hp(e.boss_role, e.kind, e.max_hp, 1);
        let p2_hp = super::boss_ai::boss_phase_threshold_hp(e.boss_role, e.kind, e.max_hp, 2);
        let p = if p2_hp.is_some_and(|th| e.hp <= th) {
            2
        } else if p1_hp.is_some_and(|th| e.hp <= th) {
            1
        } else {
            0
        };
        if p > self.enemies[i].phase {
            self.enemies[i].phase = p;
            // Phase switch: fade out the old barrage so the new card reads clean.
            self.projectiles.retain(|pr| pr.from_player);
            let kind = self.enemies[i].kind;
            self.emit(SimEvent::BossPhase { kind, phase: p });
            self.on_boss_phase_enter(i, p);
        }
    }

    /// Remove dead enemies, grant kills/loot, and split splitters.
    pub(crate) fn reap_enemies(&mut self) {
        let mut i = 0;
        while i < self.enemies.len() {
            if self.enemies[i].alive && self.enemies[i].hp <= Fixed::ZERO {
                if self.sandbox.active {
                    self.enemies[i].hp = super::sandbox::SANDBOX_DUMMY_HP;
                    i += 1;
                    continue;
                }
                if self.boss_arena.merge_split_done && self.enemies[i].merge_branch() {
                    // Exceptional damage (e.g. a burn tick) can cross zero
                    // without using the damage gate. Keep both participants.
                    self.enemies[i].hp = self.enemies[i].merge_floor();
                    i += 1;
                    continue;
                }
                let (uid, kind, x, y, elite, radius, role, prop_ambush) = (
                    self.enemies[i].uid,
                    self.enemies[i].kind,
                    self.enemies[i].x,
                    self.enemies[i].y,
                    self.enemies[i].elite,
                    self.enemies[i].radius,
                    self.enemies[i].boss_role,
                    self.enemies[i].prop_ambush,
                );
                if role == BossRole::MergeIncoming {
                    self.remove_enemy_slot(i);
                    continue;
                }
                let def = kind.def();
                let is_boss_entity =
                    (def.boss || role != BossRole::Standard) && role != BossRole::Phantom;
                self.enemies[i].alive = false;
                self.kills += 1;
                self.track_kill(kind, is_boss_entity);
                self.record_route_kill(uid);
                self.room_kill(uid);
                // Only the real final boss clocks out. The debt collector
                // shares its hull and the summoned phantoms share its arena.
                if kind == EnemyId::Tyrant
                    && role == BossRole::Standard
                    && self.wave == super::WAVE_COUNT
                    && !self.daily_run
                    && !self.tower.active
                    && self.wave_time < self.wave_len
                {
                    self.clocked_out = true;
                }
                self.emit(SimEvent::EnemyKilled {
                    uid,
                    kind,
                    x,
                    y,
                    boss: is_boss_entity,
                });
                if self.boss_uid == Some(uid) {
                    // In DoubleTrouble (two simultaneous bosses), hand the Boss HP bar to the survivor!
                    self.boss_uid = self
                        .enemies
                        .iter()
                        .find(|e| {
                            e.alive
                                && e.uid != uid
                                && (e.kind.def().boss || e.boss_role != BossRole::Standard)
                                && e.boss_role != BossRole::Phantom
                        })
                        .map(|e| e.uid);
                }
                if is_boss_entity {
                    // A collector can take over the HP bar mid-warning.
                    // Cancel only the defeated caster's committed strike.
                    self.hazards
                        .retain(|h| h.kind != HazardKind::Intercept(uid));
                    self.on_boss_killed(kind, role, x, y);
                }
                if !(self.has_effect(crate::data::ItemEffect::MemLeak)
                    && self.rng.chance(Fixed::HALF))
                {
                    self.drop_loot(kind, x, y, elite);
                }
                if prop_ambush {
                    if elite {
                        self.spawn_pickup(super::PickupKind::Crate, x, y, 1);
                        for _ in 0..3 {
                            self.spawn_pickup(super::PickupKind::Material, x, y, 4);
                        }
                        self.emit(SimEvent::PropSurprise {
                            kind: super::PropSurpriseKind::GearCrate,
                            x,
                            y,
                        });
                    } else {
                        for _ in 0..2 {
                            self.spawn_pickup(super::PickupKind::Material, x, y, 3);
                        }
                    }
                }
                // Tech Debt >= 30%: Legacy Bug Mutant elites carry double bounty & Blue Shield!
                if elite && !def.boss && self.debt.pct >= 30 {
                    self.gain_materials(6);
                    self.add_shield(Fixed::from_int(4));
                }
                self.meme_on_kill(x, y);
                // P0NIC 2.0 kill hooks: active charge, Hotfix Macro refill on elites/bosses,
                // ring Kill signal, BOUNTY_KILL, and GC_SINGULARITY black hole.
                self.active.charge_kills = self.active.charge_kills.saturating_add(1);
                if self.active.charge_kills >= 6 {
                    self.active.charge_kills = 0;
                    self.gain_active_charge(1);
                }
                if (elite || def.boss)
                    && self.tainted_kind() == Some(super::tainted::TaintedKind::LeverageBroker)
                {
                    self.gain_materials(if def.boss { 60 } else { 20 });
                    self.reduce_tech_debt(10);
                }
                if self.tainted_kind() == Some(super::tainted::TaintedKind::GcReaper)
                    && self.kills > 0
                    && self.kills.is_multiple_of(8)
                {
                    self.spawn_black_hole(x, y, Fixed::from_int(32), None);
                    self.gain_materials(10);
                }
                if (elite || def.boss) && self.active.macro_slot.is_none() {
                    let pick = self.rng.below(crate::data::HotfixMacroId::COUNT as u32) as usize;
                    let mid = crate::data::HotfixMacroId::ALL[pick];
                    self.active.macro_slot = Some(mid);
                    self.emit(SimEvent::MacroGained { macro_id: mid });
                }
                if usize::from(self.last_hit_slot) < super::MAX_WEAPONS {
                    let kslot = usize::from(self.last_hit_slot);
                    let kspec = self.compiled_ring[kslot];
                    if kspec.flags.contains(super::synergy::AstFlags::BOUNTY_KILL) {
                        self.gain_materials(2);
                        self.add_shield(Fixed::from_int(2));
                    }
                    if kspec
                        .flags
                        .contains(super::synergy::AstFlags::SHIELD_REFLECT)
                    {
                        self.add_shield(Fixed::from_int(2));
                    }
                    if kspec
                        .flags
                        .contains(super::synergy::AstFlags::GC_SINGULARITY)
                    {
                        self.spawn_black_hole(x, y, Fixed::from_int(18), Some(kslot as u8));
                    }
                    if elite || def.boss || kspec.event_loop_kill_back {
                        self.emit_ring_signal(kslot, super::synergy::SignalKind::Kill);
                    }
                }
                if self.has_transformation(crate::data::TransformTag::VoidKernel) {
                    self.void_kill_counter = self.void_kill_counter.saturating_add(1);
                    if self.void_kill_counter >= 6 {
                        self.void_kill_counter = 0;
                        self.spawn_black_hole(x, y, Fixed::from_int(22), None);
                        self.emit(SimEvent::TransformPulse {
                            tag: crate::data::TransformTag::VoidKernel,
                            x,
                            y,
                        });
                    }
                }
                if (elite || def.boss)
                    && self.has_transformation(crate::data::TransformTag::CrunchOverdrive)
                {
                    self.overdrive_timer = Fixed::from_ratio(5, 2);
                }
                self.meta.record_enemy_kill(kind, def.boss);
                if def.behavior == EnemyBehavior::Splitter && radius > Fixed::from_int(10) {
                    let (bw, bh) = self.world_bounds();
                    for _ in 0..2 {
                        let ang = self.rng.range(Fixed::ZERO, Fixed::PI * 2);
                        let sx = (x + Fixed::cos_rad(ang) * Fixed::from_int(16))
                            .clamp(Fixed::from_int(8), bw - Fixed::from_int(8));
                        let sy = (y + Fixed::sin_rad(ang) * Fixed::from_int(16))
                            .clamp(Fixed::from_int(8), bh - Fixed::from_int(8));
                        self.spawn_splitter_child(sx, sy);
                    }
                }
                self.remove_enemy_slot(i);
            } else {
                i += 1;
            }
        }
    }

    pub(super) fn remove_enemy_slot(&mut self, i: usize) {
        let last = self.enemies.len() - 1;
        self.spell_cd[i] = self.spell_cd[last];
        self.spell_cd[last] = Fixed::ZERO;
        self.feats.set_poisoned(i, self.feats.poisoned(last));
        self.feats.set_poisoned(last, false);
        self.enemies.swap_remove(i);
    }

    fn spawn_splitter_child(&mut self, x: Fixed, y: Fixed) {
        if self.enemies.len() >= MAX_ENEMIES {
            return;
        }
        let wdef = self.wave_def();
        let hp =
            Fixed::from_int(8) * wdef.hp_mult * super::stats::mob_hp_for_danger(self.config.danger);
        let (x, y) = self.snap_spawn_to_tower_room(x, y);
        let uid = self.next_uid;
        self.next_uid += 1;
        self.enemies.push(Enemy {
            uid,
            kind: EnemyId::Splitter,
            x,
            y,
            vx: Fixed::ZERO,
            vy: Fixed::ZERO,
            kb_vx: Fixed::ZERO,
            kb_vy: Fixed::ZERO,
            hp,
            max_hp: hp,
            radius: Fixed::from_int(8),
            facing: Fixed::ZERO,
            elite: false,
            state: AiState::Chase,
            state_time: Fixed::ZERO,
            attack_cd: Fixed::ZERO,
            hit_flash: Fixed::ZERO,
            burn: Fixed::ZERO,
            burn_dps: Fixed::ZERO,
            chill: Fixed::ZERO,
            anim: Fixed::ZERO,
            phase: 0,
            dash_x: Fixed::ZERO,
            dash_y: Fixed::ZERO,
            alive: true,
            boss_role: BossRole::Standard,
            posture: Fixed::ZERO,
            stagger_timer: Fixed::ZERO,
            stagger_count: 0,
            dps_window: Fixed::ZERO,
            phase_invuln: Fixed::ZERO,
            charge_combo: 0,
            charge_total: 0,
            prop_ambush: false,
            burn_slot: super::NO_RING_SLOT,
        });
        let idx = self.enemies.len() - 1;
        self.spell_cd[idx] = Fixed::ZERO;
        self.emit(SimEvent::EnemySpawned {
            uid,
            kind: EnemyId::Splitter,
            x,
            y,
        });
    }

    /// A crate grants a permanent passive. Compensate for the growing number
    /// of rolls per encounter, especially in Classic's endless reinforcements.
    pub(super) fn crate_chance(&self, elite: bool) -> Fixed {
        let density = if elite {
            0 // Keep the original reward for hunting elites.
        } else if self.tower.active {
            i32::from(self.tower.floor.saturating_sub(1))
        } else {
            self.wave.saturating_sub(7).min(13) as i32
        };
        let denominator = 100 + density * 45;
        let mut chance = Fixed::from_ratio(3, denominator);
        if self.has_effect(crate::data::ItemEffect::CrateLuck) {
            chance += Fixed::from_ratio(5, denominator);
        }
        if self.tower.active && self.work_order.canary_mode == 1 {
            chance = chance * Fixed::from_int(2);
        }
        match self.endless_lap_mutator() {
            Some(super::EndlessMutator::CrossDeptSwarm) => {
                chance = chance * Fixed::from_int(2);
            }
            Some(super::EndlessMutator::InfiniteSprint) => {
                let extra = i32::from(self.tower.lap.saturating_sub(3)).min(6);
                chance =
                    chance * (Fixed::ONE + Fixed::from_int(extra) * Fixed::from_ratio(25, 100));
            }
            _ => {}
        }
        chance.min(Fixed::ONE)
    }

    fn drop_loot(&mut self, kind: EnemyId, x: Fixed, y: Fixed, elite: bool) {
        let def = kind.def();
        let raw_total = def.drop as i32 * if elite { 2 } else { 1 };
        // Tower floors pack 6+ multi-wave combat rooms (~4x Classic kills per floor),
        // so scale per-mob drops down progressively by floor to prevent cash overflow by 3F.
        let total = if self.tower.active {
            let pct = match self.tower.floor {
                0 | 1 => 80,
                2 => 62,
                3 => 50,
                _ => 42,
            };
            ((raw_total * pct + 50) / 100).max(1)
        } else {
            raw_total
        };
        let total = if self.daily_mutator() == Some(super::DailyMutator::SprintCadence) {
            ((total * 120 + 50) / 100).max(total + 1)
        } else {
            total
        };
        let total = if self.tower.active && self.work_order.canary_mode == 2 {
            ((total * 80 + 50) / 100).max(1)
        } else {
            total
        };
        let total = match self.endless_lap_mutator() {
            Some(super::EndlessMutator::DoubleQuota) => ((total * 135 + 50) / 100).max(total + 1),
            Some(super::EndlessMutator::InfiniteSprint) => {
                let extra = i32::from(self.tower.lap.saturating_sub(3)).min(6);
                ((total * (100 + extra * 10) + 50) / 100).max(total)
            }
            _ => total,
        };
        let count = total.clamp(1, 8);
        let each = (total / count).max(1);
        for _ in 0..count {
            self.spawn_pickup(super::PickupKind::Material, x, y, each);
        }
        if self.rng.chance(Fixed::from_ratio(2, 25)) {
            self.spawn_pickup(super::PickupKind::Health, x, y, 5);
        }
        if def.boss || self.rng.chance(self.crate_chance(elite)) {
            self.spawn_pickup(super::PickupKind::Crate, x, y, 0);
        }
    }
}
