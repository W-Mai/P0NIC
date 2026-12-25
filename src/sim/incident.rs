//! HP losses, newest first. Store only three contacts, not the entire run.
//! A rehearsal uses the last attack in isolation, at the recorded location.
//! Moving bodies and shots approach on their final velocity vector.
use super::{
    BossLaser, BossNodeKind, Enemy, Hazard, HazardKind, MoveInput, Phase, Projectile, Sim,
    SimEvent, dist,
};
use mirui::types::Fixed;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Threat {
    Body(Enemy),
    Shot(Projectile),
    Area(Hazard),
    Link(Fixed, Fixed, Fixed, Fixed),
    GitTether(Fixed, Fixed, Fixed, Fixed),
    Heat,
    Sweep(BossLaser),
    Grid(u8),
    Backfire,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Injury {
    pub threat: Threat,
    pub time: Fixed,
    pub px: Fixed,
    pub py: Fixed,
    pub loss: Fixed,
    pub hp: Fixed,
    pub dash_cd: Fixed,
    pub stage: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rehearsal {
    pub remaining: Fixed,
    pub lead: Fixed,
    pub avoided: Option<bool>,
}

impl Threat {
    /// Direction of the source, not the normal of the nearest actor.
    pub fn source(self, px: Fixed, py: Fixed) -> Option<(Fixed, Fixed)> {
        let (dx, dy) = match self {
            Self::Body(e) => (e.x - px, e.y - py),
            Self::Shot(p) if !p.vx.is_zero() || !p.vy.is_zero() => (-p.vx, -p.vy),
            Self::Shot(p) => (p.x - px, p.y - py),
            Self::Area(h) => {
                let (sx, sy) = h.closest(px, py);
                (sx - px, sy - py)
            }
            Self::Sweep(l) => (l.origin_x - px, l.origin_y - py),
            Self::Link(x, y, ..) | Self::GitTether(x, y, ..) => (x - px, y - py),
            Self::Heat | Self::Grid(_) | Self::Backfire => return None,
        };
        (!dx.is_zero() || !dy.is_zero()).then_some((dx, dy))
    }

    fn motion(self) -> Option<(Fixed, Fixed, Fixed, Fixed)> {
        match self {
            Self::Body(e) => Some((e.x, e.y, e.vx, e.vy)),
            Self::Shot(p) => Some((p.x, p.y, p.vx, p.vy)),
            _ => None,
        }
    }

    pub fn can_practice(self) -> bool {
        !matches!(
            self,
            Self::Backfire
                | Self::Area(Hazard {
                    kind: HazardKind::Spawn(..),
                    ..
                })
        )
    }
}

impl Sim {
    pub fn final_hit(&self) -> Option<Injury> {
        self.injuries[0]
            .filter(|h| self.phase == Phase::Defeat && h.time == self.time && h.loss >= h.hp)
    }
    pub(super) fn record_injury(&mut self, threat: Threat, damage: Fixed) {
        let hp = self.player.hp;
        if hp <= Fixed::ZERO || damage <= Fixed::ZERO {
            return;
        }
        self.injuries.rotate_right(1);
        self.injuries[0] = Some(Injury {
            threat,
            time: self.time,
            px: self.player.x,
            py: self.player.y,
            loss: damage.min(hp),
            hp,
            dash_cd: self.dash.cooldown.max(Fixed::ZERO),
            stage: if self.tower.active {
                u32::from(self.tower.floor)
            } else {
                self.wave
            },
        });
        self.hp_hit_pending = true;
    }

    pub(super) fn valid_injuries(&self) -> bool {
        let within = |x: Fixed| x >= Fixed::from_int(-16384) && x <= Fixed::from_int(16384);
        let radius = |r: Fixed| r >= Fixed::ZERO && r <= Fixed::from_int(4096);
        self.injuries.iter().flatten().all(|h| {
            h.time >= Fixed::ZERO
                && h.time <= self.time
                && h.loss > Fixed::ZERO
                && h.loss <= h.hp
                && within(h.px)
                && within(h.py)
                && h.dash_cd >= Fixed::ZERO
                && match h.threat {
                    Threat::Body(e) => {
                        e.alive
                            && e.max_hp > Fixed::ZERO
                            && within(e.x)
                            && within(e.y)
                            && within(e.vx)
                            && within(e.vy)
                            && radius(e.radius)
                    }
                    Threat::Shot(p) => {
                        !p.from_player
                            && within(p.x)
                            && within(p.y)
                            && within(p.vx)
                            && within(p.vy)
                            && radius(p.radius)
                            && usize::from(p.path_n) <= p.path.len()
                            && (usize::from(p.slot) < super::MAX_WEAPONS
                                || p.slot == super::NO_RING_SLOT)
                    }
                    Threat::Area(a) => {
                        a.valid_field()
                            && !matches!(a.kind, HazardKind::Spawn(..))
                            && within(a.x)
                            && within(a.y)
                            && radius(a.radius)
                    }
                    Threat::Link(x, y, u, v) | Threat::GitTether(x, y, u, v) => {
                        [x, y, u, v].into_iter().all(within)
                    }
                    Threat::Heat | Threat::Backfire => true,
                    Threat::Sweep(l) => {
                        within(l.origin_x)
                            && within(l.origin_y)
                            && radius(l.width)
                            && within(l.length)
                            && within(l.angle)
                            && within(l.angular_vel)
                    }
                    Threat::Grid(parity) => parity < 2,
                }
        })
    }

    /// Safe warm-up distance, clamped to the last unobstructed stretch.
    fn approach(&self, threat: Threat) -> Fixed {
        let Some((x, y, vx, vy)) = threat.motion() else {
            return Fixed::ZERO;
        };
        let (w, h) = self.world_bounds();
        let mut lead = Fixed::ZERO;
        for i in 1..=16 {
            let t = Fixed::from_ratio(i, 20);
            let (a, b) = (x - vx * t, y - vy * t);
            if a < Fixed::ZERO
                || a > w
                || b < Fixed::ZERO
                || b > h
                || !self.tower.shot_path_clear(x, y, a, b)
            {
                break;
            }
            lead = t;
        }
        lead
    }

    pub(crate) fn rehearse(&self) -> Option<Self> {
        let hit = self.final_hit()?;
        if !hit.threat.can_practice() || self.daily_run {
            return None;
        }
        let mut s = self.fork_run();
        s.drain_events().for_each(drop);
        s.phase = Phase::Arena;
        s.player.alive = true;
        s.player.hp = hit.hp;
        s.player.x = hit.px;
        s.player.y = hit.py;
        s.player.vx = Fixed::ZERO;
        s.player.vy = Fixed::ZERO;
        s.player.invuln = Fixed::ZERO;
        s.player.hurt_flash = Fixed::ZERO;
        s.player_stun = Fixed::ZERO;
        s.dash = Default::default();
        // Default gear normally grants a rollback and a shield macro. This
        // drill only accepts movement and dashes, even on a fresh profile.
        s.active = super::ActiveState {
            artifact: None,
            macro_slot: None,
            ..Default::default()
        };
        s.cam_shift_slow = Fixed::ZERO;
        s.focus = None;
        s.room_task = Default::default();
        s.intern = Default::default();
        s.route_fork.progress.enabled = false;
        s.enemies.clear();
        s.projectiles.clear();
        s.hazards.clear();
        s.pickups.clear();
        s.pointer_arc_n = 0;
        s.black_holes.fill(Default::default());
        s.boss_uid = None;
        s.boss_arena.laser.active = false;
        s.boss_arena.laser_uid = None;
        s.boss_arena.board.active = false;
        s.boss_arena.sql_grid = super::SqlGridLock::default();
        s.boss_arena.void_rifts = [super::VoidRift::default(); super::MAX_VOID_RIFTS];
        s.boss_arena.locked_ring_slot = None;
        for n in &mut s.boss_arena.nodes {
            n.active &= matches!(
                n.kind,
                BossNodeKind::StonePillar | BossNodeKind::CoolZone | BossNodeKind::ApprovalZone
            );
        }
        let remaining = match hit.threat {
            Threat::Heat => Fixed::from_int(2),
            Threat::Grid(_) => Fixed::from_ratio(11, 10),
            Threat::Area(h) => h
                .total
                .clamp(Fixed::from_ratio(3, 4), Fixed::from_ratio(3, 2)),
            _ => Fixed::from_ratio(5, 4),
        };
        let lead = s.approach(hit.threat);
        match hit.threat {
            Threat::Body(mut e) => {
                e.x -= e.vx * lead;
                e.y -= e.vy * lead;
                e.hp = e.max_hp;
                s.enemies.push(e);
            }
            Threat::Shot(mut p) => {
                p.x -= p.vx * lead;
                p.y -= p.vy * lead;
                p.path_n = 0;
                p.delay = Fixed::ZERO;
                p.life = remaining;
                s.projectiles.push(p);
            }
            Threat::Area(mut h) => {
                h.delay = remaining;
                h.total = remaining;
                s.hazards.push(h);
            }
            Threat::Sweep(mut l) => {
                l.charge_timer = remaining;
                l.angle -= l.angular_vel * remaining;
                s.boss_arena.laser = l;
            }
            Threat::Grid(parity) => {
                s.boss_arena.board = super::BossCheckerboard {
                    active: true,
                    parity,
                    warn_timer: remaining,
                    fire_flash: Fixed::ZERO,
                };
            }
            Threat::Link(x, y, u, v) | Threat::GitTether(x, y, u, v) => {
                let angle = Fixed::atan2(v - y, u - x);
                s.boss_arena.laser = BossLaser {
                    active: true,
                    origin_x: x,
                    origin_y: y,
                    angle,
                    length: dist(x, y, u, v),
                    width: Fixed::from_int(8),
                    charge_timer: remaining,
                    ..Default::default()
                };
            }
            Threat::Heat | Threat::Backfire => {}
        }
        s.drill = Some(Rehearsal {
            remaining,
            lead,
            avoided: None,
        });
        Some(s)
    }

    pub(crate) fn rehearse_tick(&mut self, dt: Fixed, input: MoveInput) {
        let (Some(mut d), Some(h)) = (self.drill, self.injuries[0]) else {
            return;
        };
        let dt = dt.min(Fixed::from_ratio(1, 10));
        self.time += dt;
        if d.avoided.is_some() {
            // Keep the result visible briefly, without leaving a red flash
            // (or a checkerboard pulse) pinned to the screen.
            self.player.hurt_flash = (self.player.hurt_flash - dt).max(Fixed::ZERO);
            let flash = &mut self.boss_arena.board.fire_flash;
            *flash = (*flash - dt).max(Fixed::ZERO);
            return;
        }
        // Always test the original impact point, even across one long frame.
        let step = dt.min(d.remaining);
        self.update_player(step, input);
        self.dash.cooldown = (self.dash.cooldown - step).max(Fixed::ZERO);
        self.dash.just_window = (self.dash.just_window - step).max(Fixed::ZERO);
        for img in &mut self.dash.afterimages {
            img.2 = (img.2 - step).max(Fixed::ZERO);
        }
        d.remaining -= step;
        let left = d.remaining.min(d.lead);
        let (x, y, r) = (self.player.x, self.player.y, self.player.radius);
        let touch = match h.threat {
            Threat::Body(e) => {
                let Some(t) = self.enemies.first_mut() else {
                    return;
                };
                t.x = e.x - e.vx * left;
                t.y = e.y - e.vy * left;
                dist(x, y, t.x, t.y) < e.radius + r
            }
            Threat::Shot(p) => {
                let Some(shot) = self.projectiles.first_mut() else {
                    return;
                };
                shot.x = p.x - p.vx * left;
                shot.y = p.y - p.vy * left;
                dist(x, y, shot.x, shot.y) <= p.radius + r
            }
            Threat::Area(a) => {
                let Some(mark) = self.hazards.first_mut() else {
                    return;
                };
                mark.delay = d.remaining;
                let touched = if matches!(a.kind, HazardKind::Field(_)) {
                    self.field_hit(a, x, y, r)
                } else {
                    dist(x, y, a.x, a.y) <= a.radius + r
                };
                touched
                    && !(matches!(
                        a.kind,
                        HazardKind::Intercept(_) | HazardKind::BossRing | HazardKind::Slam
                    ) && self.player_in_approval_zone())
            }
            Threat::Link(bx, by, u, v) | Threat::GitTether(bx, by, u, v) => {
                self.boss_arena.laser.charge_timer = d.remaining;
                let length = dist(bx, by, u, v).max(Fixed::ONE);
                let (dx, dy) = ((u - bx) / length, (v - by) / length);
                let along = (x - bx) * dx + (y - by) * dy;
                along > Fixed::from_int(16)
                    && along < length - Fixed::from_int(10)
                    && ((x - bx) * dy - (y - by) * dx).abs() <= r + Fixed::from_int(8)
            }
            Threat::Heat => !self.boss_arena.nodes.iter().any(|n| {
                n.active && n.kind == BossNodeKind::CoolZone && dist(x, y, n.x, n.y) <= n.radius
            }),
            Threat::Sweep(l) => {
                self.boss_arena.laser.angle = l.angle - l.angular_vel * d.remaining;
                self.boss_arena.laser.charge_timer = d.remaining;
                let reach = self.laser_occluded_length(l.origin_x, l.origin_y, l.angle, l.length);
                let (dx, dy) = (Fixed::cos_rad(l.angle), Fixed::sin_rad(l.angle));
                let (rx, ry) = (x - l.origin_x, y - l.origin_y);
                let proj = rx * dx + ry * dy;
                proj > Fixed::ZERO
                    && proj <= reach
                    && (rx * dy - ry * dx).abs() <= l.width + r
                    && !self.player_in_approval_zone()
            }
            Threat::Grid(parity) => {
                self.boss_arena.board.warn_timer = d.remaining;
                self.in_judgement(parity)
            }
            Threat::Backfire => false,
        };
        // Moving threats are live for their whole approach. Running
        // straight through a shot before its original impact is a hit too.
        let crossed = touch && d.remaining <= d.lead && h.threat.motion().is_some();
        if crossed || d.remaining.is_zero() {
            d.remaining = Fixed::ZERO;
            let safe =
                !touch || self.dash.just_window > Fixed::ZERO || self.player.invuln > Fixed::ZERO;
            d.avoided = Some(safe);
            if safe {
                self.emit(SimEvent::PlayerDodged { x, y });
            } else {
                self.player.hurt_flash = Fixed::from_ratio(3, 10);
                self.emit(SimEvent::PlayerHit {
                    amount: h.loss,
                    x,
                    y,
                });
            }
            if let Threat::Area(a) = h.threat {
                self.emit(SimEvent::Explosion {
                    x: a.x,
                    y: a.y,
                    radius: a.radius,
                    friendly: false,
                });
                self.hazards.clear();
            }
            self.projectiles.clear();
            if self.boss_arena.board.active {
                self.boss_arena.board.fire_flash = Fixed::from_ratio(3, 10);
            }
        }
        self.drill = Some(d);
    }

    pub(super) fn in_judgement(&self, parity: u8) -> bool {
        if self.mobility() != super::Mobility::Ground {
            return false;
        }
        let (x0, y0, w, h) = self.boss_arena_rect();
        let col = (((self.player.x - x0) * 4 / w.max(Fixed::ONE)).to_int()).clamp(0, 3) as u8;
        let row = (((self.player.y - y0) * 3 / h.max(Fixed::ONE)).to_int()).clamp(0, 2) as u8;
        (col + row) % 2 == parity && !self.player_in_approval_zone()
    }
}
