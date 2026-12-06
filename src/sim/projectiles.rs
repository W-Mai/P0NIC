//! Projectiles for both player weapons and enemy shooters.

use mirui::types::Fixed;

use super::enemies::AiState;
use super::{ARENA_H, ARENA_W, Sim, SimEvent, dist};
use crate::data::WeaponId;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ProjStyle {
    Bullet,
    Pellet,
    Arrow,
    Bolt,
    Orb,
    Fireball,
    IceShard,
    Spark,
    Grenade,
    Spore,
    Venom,
    BossOrb,
    // --- meme round ---
    Keycap,
    Copy,
    Bsod,
    // --- meme round 2 ---
    TuiRing,
    PoDing,
    Regex,
    Merge,
    CtrlF,
    // --- danmaku (presentation-fixed names) ---
    Rice,
    Kunai,
    Scale,
    Star,
    Heart,
    Butterfly,
    Ofuda,
    Magatama,
    Needle,
    Ring,
    BigOrb,
    Laser,
    CurveLaser,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Projectile {
    pub x: Fixed,
    pub y: Fixed,
    pub vx: Fixed,
    pub vy: Fixed,
    pub radius: Fixed,
    pub damage: Fixed,
    pub crit: bool,
    pub pierce_left: u8,
    pub life: Fixed,
    pub from_player: bool,
    pub weapon: Option<WeaponId>,
    pub style: ProjStyle,
    pub explosion: Fixed,
    pub burn: Fixed,
    pub chill: Fixed,
    pub chain: u8,
    pub last_hit: u32,
    pub hit_count: u8,
    /// Laser length (world units); 0 for non-laser bullets.
    pub len: Fixed,
    /// Curve-laser polyline waypoints (world coords); valid up to `path_n`.
    pub path: [(Fixed, Fixed); 8],
    pub path_n: u8,
    /// Speed change per second (accel/decel bullets).
    pub accel: Fixed,
    /// Lateral sine sway amplitude (sine-wave bullets).
    pub sway: Fixed,
    /// Hold time before the bullet starts moving (delayed burst).
    pub delay: Fixed,
}

impl Sim {
    pub(crate) fn update_projectiles(&mut self, dt: Fixed) {
        let (px, py) = (self.player.x, self.player.y);
        let mut i = 0;
        while i < self.projectiles.len() {
            // Delayed burst: hold in place until the fuse burns down.
            if self.projectiles[i].delay > Fixed::ZERO {
                self.projectiles[i].delay -= dt;
                self.projectiles[i].life -= dt;
                i += 1;
                continue;
            }
            // Accel / decel bullets scale their speed along the travel dir.
            if self.projectiles[i].accel != Fixed::ZERO {
                let (vx0, vy0) = (self.projectiles[i].vx, self.projectiles[i].vy);
                let sp = (vx0 * vx0 + vy0 * vy0).sqrt().max(Fixed::ONE);
                let ns = (sp + self.projectiles[i].accel * dt).max(Fixed::ZERO);
                self.projectiles[i].vx = vx0 / sp * ns;
                self.projectiles[i].vy = vy0 / sp * ns;
            }
            let (vx, vy) = (self.projectiles[i].vx, self.projectiles[i].vy);
            self.projectiles[i].x += vx * dt;
            self.projectiles[i].y += vy * dt;
            // Sine-wave bullets sway perpendicular to travel.
            if self.projectiles[i].sway != Fixed::ZERO {
                let sp = (vx * vx + vy * vy).sqrt().max(Fixed::ONE);
                let s =
                    Fixed::sin_rad(self.projectiles[i].life * 6) * self.projectiles[i].sway * dt;
                self.projectiles[i].x += -vy / sp * s;
                self.projectiles[i].y += vx / sp * s;
            }
            self.projectiles[i].life -= dt;
            let (x, y, radius, life) = (
                self.projectiles[i].x,
                self.projectiles[i].y,
                self.projectiles[i].radius,
                self.projectiles[i].life,
            );
            let out = x < -Fixed::from_int(60)
                || x > ARENA_W + Fixed::from_int(60)
                || y < -Fixed::from_int(60)
                || y > ARENA_H + Fixed::from_int(60);
            if life <= Fixed::ZERO || out {
                let from_player = self.projectiles[i].from_player;
                let explosion = self.projectiles[i].explosion;
                if from_player && explosion > Fixed::ZERO {
                    let damage = self.projectiles[i].damage;
                    let weapon = self.projectiles[i].weapon;
                    self.explode(x, y, explosion, damage * Fixed::from_ratio(3, 5), weapon);
                }
                self.projectiles.swap_remove(i);
                continue;
            }
            let from_player = self.projectiles[i].from_player;
            let mut removed = false;
            if from_player {
                let damage = self.projectiles[i].damage;
                let crit = self.projectiles[i].crit;
                let weapon = self.projectiles[i].weapon;
                let burn = self.projectiles[i].burn;
                let chill = self.projectiles[i].chill;
                let chain = self.projectiles[i].chain;
                let explosion = self.projectiles[i].explosion;
                let last_hit = self.projectiles[i].last_hit;
                for j in 0..self.enemies.len() {
                    if !self.enemies[j].alive || self.enemies[j].state == AiState::Burrowed {
                        continue;
                    }
                    let uid = self.enemies[j].uid;
                    if uid == last_hit {
                        continue;
                    }
                    let er = self.enemies[j].radius;
                    if dist(x, y, self.enemies[j].x, self.enemies[j].y) <= radius + er {
                        self.damage_enemy(
                            j,
                            damage,
                            crit,
                            weapon,
                            Fixed::from_int(60),
                            burn,
                            chill,
                            chain,
                            explosion,
                            x,
                            y,
                        );
                        self.projectiles[i].last_hit = uid;
                        self.projectiles[i].hit_count =
                            self.projectiles[i].hit_count.saturating_add(1);
                        if self.projectiles[i].style == ProjStyle::Merge {
                            self.spawn_merge_children(x, y, damage);
                        }
                        if explosion > Fixed::ZERO {
                            removed = true;
                            break;
                        }
                        if self.projectiles[i].pierce_left == 0 {
                            removed = true;
                            break;
                        }
                        self.projectiles[i].pierce_left -= 1;
                    }
                }
            } else {
                let damage = self.projectiles[i].damage;
                if dist(x, y, px, py) <= radius + self.player.radius {
                    self.hurt_player(damage, x, y);
                    removed = true;
                } else if self.projectiles[i].last_hit != u32::MAX
                    && dist(x, y, px, py) <= radius + self.player.radius + Fixed::from_int(14)
                {
                    // Sentinel: enemy bullet already counted as a graze.
                    self.projectiles[i].last_hit = u32::MAX;
                    self.meta.record_graze();
                    self.emit(SimEvent::Graze { x, y });
                }
            }
            if removed {
                self.projectiles.swap_remove(i);
            } else {
                i += 1;
            }
        }
    }

    /// Spawn a projectile aimed from an enemy at the player.
    pub(crate) fn spawn_enemy_shot(
        &mut self,
        x: Fixed,
        y: Fixed,
        aim: Fixed,
        speed: Fixed,
        damage: Fixed,
        style: ProjStyle,
    ) {
        if self.projectiles.len() >= super::MAX_PROJECTILES {
            return;
        }
        let radius = match style {
            ProjStyle::BossOrb => Fixed::from_int(8),
            _ => Fixed::from_int(5),
        };
        self.projectiles.push(Projectile {
            x,
            y,
            vx: Fixed::cos_rad(aim) * speed,
            vy: Fixed::sin_rad(aim) * speed,
            radius,
            damage,
            crit: false,
            pierce_left: 0,
            life: Fixed::from_int(4),
            from_player: false,
            weapon: None,
            style,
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
        });
        self.emit(super::SimEvent::EnemyShot { x, y });
    }
}
