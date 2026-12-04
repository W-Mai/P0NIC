//! Long-lived arena effect state. The model ticks this every frame and feeds it
//! simulation events; the fx view draws the pools. Everything is fixed-capacity
//! ring storage — steady-state frames allocate nothing. Simulation numbers enter
//! only through `crate::model::fixed`.

use mirui::prelude::*;

use crate::model::fixed;
use crate::sim::{PickupKind, SimEvent};

use super::camera::CameraRig;

const SPARKS: usize = 96;
const RINGS: usize = 24;
const NUMBERS: usize = 48;
const CHAINS: usize = 16;

#[derive(Clone, Copy)]
struct Spark {
    x: Fixed,
    y: Fixed,
    vx: Fixed,
    vy: Fixed,
    life: Fixed,
    total: Fixed,
    color: Color,
}

#[derive(Clone, Copy)]
struct Ring {
    x: Fixed,
    y: Fixed,
    radius: Fixed,
    life: Fixed,
    total: Fixed,
    color: Color,
}

#[derive(Clone, Copy)]
pub struct Number {
    pub x: Fixed,
    pub y: Fixed,
    pub value: i32,
    pub life: Fixed,
    pub total: Fixed,
    pub crit: bool,
    pub heal: bool,
}

#[derive(Clone, Copy)]
struct Chain {
    x0: Fixed,
    y0: Fixed,
    x1: Fixed,
    y1: Fixed,
    life: Fixed,
}

const SPARK: Spark = Spark {
    x: Fixed::ZERO,
    y: Fixed::ZERO,
    vx: Fixed::ZERO,
    vy: Fixed::ZERO,
    life: Fixed::ZERO,
    total: Fixed::ONE,
    color: Color::rgb(0, 0, 0),
};
const RING: Ring = Ring {
    x: Fixed::ZERO,
    y: Fixed::ZERO,
    radius: Fixed::ZERO,
    life: Fixed::ZERO,
    total: Fixed::ONE,
    color: Color::rgb(0, 0, 0),
};
const NUMBER: Number = Number {
    x: Fixed::ZERO,
    y: Fixed::ZERO,
    value: 0,
    life: Fixed::ZERO,
    total: Fixed::ONE,
    crit: false,
    heal: false,
};
const CHAIN: Chain = Chain {
    x0: Fixed::ZERO,
    y0: Fixed::ZERO,
    x1: Fixed::ZERO,
    y1: Fixed::ZERO,
    life: Fixed::ZERO,
};

/// Longest shake in world units: stacked explosions must not push the whole
/// arena around.
const MAX_SHAKE: f32 = 3.0;
/// Wobble period in milliseconds; the two axes run at 1× and 2× so the motion
/// is not a straight line.
const SHAKE_PERIOD_MS: u32 = 50;

/// Arena effect state plus the smoothed follow-camera centre.
#[derive(Clone)]
pub struct Fx {
    pub shake: f32,
    /// Top-down / third-person rig and its springs.
    pub rig: CameraRig,
    shake_ms: u32,
    cam: [Fixed; 3],
    cam_ready: bool,
    player: [Fixed; 3],
    pub view_rect: Rect,
    /// Visible actor uids (player sentinel + nearest on-screen enemies), shared
    /// by the ground shadows and the stage reconciliation so they never disagree.
    pub visible: [u32; 128],
    pub visible_count: usize,
    pub hurt: Fixed,
    pub level: Fixed,
    sparks: [Spark; SPARKS],
    spark_head: usize,
    rings: [Ring; RINGS],
    ring_head: usize,
    numbers: [Number; NUMBERS],
    number_head: usize,
    chains: [Chain; CHAINS],
    chain_head: usize,
}

impl Default for Fx {
    fn default() -> Self {
        Self {
            shake: 0.0,
            rig: CameraRig::new(),
            shake_ms: 0,
            cam: [Fixed::from_int(800), Fixed::ZERO, Fixed::from_int(500)],
            cam_ready: false,
            player: [Fixed::ZERO; 3],
            view_rect: Rect::new(
                Fixed::ZERO,
                Fixed::ZERO,
                Fixed::from_int(1280),
                Fixed::from_int(720),
            ),
            visible: [0u32; 128],
            visible_count: 0,
            hurt: Fixed::ZERO,
            level: Fixed::ZERO,
            sparks: [SPARK; SPARKS],
            spark_head: 0,
            rings: [RING; RINGS],
            ring_head: 0,
            numbers: [NUMBER; NUMBERS],
            number_head: 0,
            chains: [CHAIN; CHAINS],
            chain_head: 0,
        }
    }
}

impl Fx {
    pub fn new() -> Self {
        Self::default()
    }

    /// Advance effect lifetimes and decay the screen flashes. Called by the model.
    pub fn tick(&mut self, dt_ms: u32) {
        self.rig.step(dt_ms);
        let dt = Fixed::from_ratio(dt_ms.min(1000) as i32, 1000);
        // Shake decays in about a fifth of a second; the phase keeps running so
        // the wobble stays smooth however often this is called.
        self.shake = (self.shake - dt_ms as f32 / 60.0).max(0.0);
        self.shake_ms = self.shake_ms.wrapping_add(dt_ms);
        self.hurt = (self.hurt - dt * 3).max(Fixed::ZERO);
        self.level = (self.level - dt * 2).max(Fixed::ZERO);
        for spark in &mut self.sparks {
            if spark.life > Fixed::ZERO {
                spark.life -= dt;
                spark.x += spark.vx * dt;
                spark.y += spark.vy * dt;
                spark.vx = spark.vx * (Fixed::ONE - dt * 4).max(Fixed::ZERO);
                spark.vy = spark.vy * (Fixed::ONE - dt * 4).max(Fixed::ZERO);
            }
        }
        for ring in &mut self.rings {
            ring.life -= dt;
        }
        for number in &mut self.numbers {
            if number.life > Fixed::ZERO {
                number.life -= dt;
                number.y -= dt * 26;
            }
        }
        for chain in &mut self.chains {
            chain.life -= dt;
        }
    }

    /// Smooth the follow camera toward the player, clamped to the arena.
    pub fn follow(&mut self, target: [Fixed; 3], half: [Fixed; 2], dt_ms: u32) {
        self.player = target;
        let goal = super::camera::clamp_center(target, half);
        if !self.cam_ready {
            self.cam = goal;
            self.cam_ready = true;
            return;
        }
        let t = (Fixed::from_ratio(dt_ms.min(1000) as i32, 1000) * 8).min(Fixed::ONE);
        for axis in 0..3 {
            self.cam[axis] += (goal[axis] - self.cam[axis]) * t;
        }
    }

    /// The shared scene camera, with shake applied as a translation (stage-only
    /// mode cannot roll).
    pub fn camera(&self) -> mirui_sprite_stack::Camera {
        // A time-based wobble rather than a per-tick sign flip: flipping every
        // frame strobes between two positions, which reads as a doubled image
        // on high-refresh displays.
        let mag = fixed(self.shake);
        let t = Fixed::from_ratio(
            (self.shake_ms % SHAKE_PERIOD_MS) as i32,
            SHAKE_PERIOD_MS as i32,
        );
        let tau = Fixed::PI * 2;
        let ox = mag * Fixed::sin_rad(tau * t) * Fixed::from_ratio(3, 2);
        let oz = mag * Fixed::sin_rad(tau * t * 2 + Fixed::ONE);
        super::camera::rig_camera([self.cam[0] + ox, self.cam[1], self.cam[2] + oz], &self.rig)
    }

    pub fn add_shake(&mut self, amount: f32) {
        self.shake = (self.shake + amount).min(MAX_SHAKE);
    }

    fn spark(&mut self, x: Fixed, y: Fixed, color: Color, speed: Fixed) {
        // Deterministic spread from the running head index (no RNG allocation).
        let angle = Fixed::from_int((self.spark_head as i32 * 137) % 360);
        let vx = Fixed::cos_deg(angle) * speed;
        let vy = Fixed::sin_deg(angle) * speed;
        self.sparks[self.spark_head] = Spark {
            x,
            y,
            vx,
            vy,
            life: Fixed::from_ratio(3, 10),
            total: Fixed::from_ratio(3, 10),
            color,
        };
        self.spark_head = (self.spark_head + 1) % SPARKS;
    }

    fn burst(&mut self, x: Fixed, y: Fixed, color: Color, count: usize, speed: Fixed) {
        for _ in 0..count {
            self.spark(x, y, color, speed);
        }
    }

    fn ring(&mut self, x: Fixed, y: Fixed, radius: Fixed, color: Color, life: Fixed) {
        self.rings[self.ring_head] = Ring {
            x,
            y,
            radius,
            life,
            total: life,
            color,
        };
        self.ring_head = (self.ring_head + 1) % RINGS;
    }

    fn number(&mut self, x: Fixed, y: Fixed, value: i32, crit: bool, heal: bool) {
        self.numbers[self.number_head] = Number {
            x,
            y,
            value,
            life: Fixed::from_ratio(7, 10),
            total: Fixed::from_ratio(7, 10),
            crit,
            heal,
        };
        self.number_head = (self.number_head + 1) % NUMBERS;
    }

    /// Map a simulation event into effect state.
    pub fn ingest(&mut self, event: &SimEvent) {
        match *event {
            SimEvent::EnemyHit {
                x, y, amount, crit, ..
            } => {
                let (x, y) = (fixed(x), fixed(y));
                self.burst(
                    x,
                    y,
                    Color::rgb(255, 220, 130),
                    if crit { 5 } else { 2 },
                    fixed(90.0),
                );
                self.number(x, y, amount.to_int(), crit, false);
            }
            SimEvent::EnemyKilled { x, y, boss, .. } => {
                let (x, y) = (fixed(x), fixed(y));
                self.burst(
                    x,
                    y,
                    Color::rgb(240, 150, 90),
                    if boss { 16 } else { 6 },
                    fixed(140.0),
                );
                if boss {
                    self.ring(
                        x,
                        y,
                        fixed(120.0),
                        Color::rgb(250, 180, 90),
                        Fixed::from_ratio(6, 10),
                    );
                    self.add_shake(2.4);
                }
            }
            SimEvent::PlayerHit { amount, x, y } => {
                self.number(fixed(x), fixed(y), amount.to_int(), false, false);
                self.hurt = Fixed::ONE;
                self.add_shake(1.8);
            }
            SimEvent::PlayerHealed { amount } => {
                self.number(self.player[0], self.player[2], amount.to_int(), false, true);
            }
            SimEvent::Explosion { x, y, radius } => {
                self.ring(
                    fixed(x),
                    fixed(y),
                    fixed(radius),
                    Color::rgb(255, 170, 80),
                    Fixed::from_ratio(4, 10),
                );
                self.burst(
                    fixed(x),
                    fixed(y),
                    Color::rgb(255, 200, 120),
                    8,
                    fixed(180.0),
                );
                self.add_shake(1.0);
            }
            SimEvent::LevelUp { .. } => {
                self.level = Fixed::ONE;
                self.ring(
                    self.player[0],
                    self.player[2],
                    fixed(90.0),
                    Color::rgb(250, 220, 120),
                    Fixed::from_ratio(6, 10),
                );
            }
            SimEvent::MeleeSwing { x, y, .. } => {
                self.burst(
                    fixed(x),
                    fixed(y),
                    Color::rgb(230, 230, 250),
                    3,
                    fixed(120.0),
                );
            }
            SimEvent::ShotFired { x, y, .. } | SimEvent::EnemyShot { x, y } => {
                self.spark(fixed(x), fixed(y), Color::rgb(255, 240, 180), fixed(60.0));
            }
            SimEvent::BossSpawned { .. } => {
                self.add_shake(3.0);
                self.ring(
                    self.player[0],
                    self.player[2],
                    fixed(160.0),
                    Color::rgb(200, 120, 230),
                    Fixed::from_ratio(8, 10),
                );
            }
            SimEvent::BossPhase { .. } => {
                self.add_shake(2.2);
            }
            SimEvent::Chain { x0, y0, x1, y1 } => {
                self.chains[self.chain_head] = Chain {
                    x0: fixed(x0),
                    y0: fixed(y0),
                    x1: fixed(x1),
                    y1: fixed(y1),
                    life: Fixed::from_ratio(2, 10),
                };
                self.chain_head = (self.chain_head + 1) % CHAINS;
            }
            SimEvent::Pickup { kind, x, y, .. } => {
                let color = match kind {
                    PickupKind::Material => Color::rgb(150, 220, 250),
                    PickupKind::Health => Color::rgb(150, 230, 150),
                    PickupKind::Crate => Color::rgb(240, 200, 120),
                };
                self.spark(fixed(x), fixed(y), color, fixed(50.0));
            }
            _ => {}
        }
    }

    pub fn sparks(&self) -> impl Iterator<Item = (Point, Fixed, Color)> + '_ {
        self.sparks
            .iter()
            .filter(|s| s.life > Fixed::ZERO)
            .map(|s| {
                let t = s.life / s.total;
                (Point::new(s.x, s.y), t, s.color)
            })
    }

    pub fn rings(&self) -> impl Iterator<Item = (Point, Fixed, Fixed, Color)> + '_ {
        self.rings.iter().filter(|r| r.life > Fixed::ZERO).map(|r| {
            let t = r.life / r.total;
            (Point::new(r.x, r.y), r.radius, t, r.color)
        })
    }

    pub fn numbers(&self) -> impl Iterator<Item = &Number> + '_ {
        self.numbers.iter().filter(|n| n.life > Fixed::ZERO)
    }

    pub fn chains(&self) -> impl Iterator<Item = (Point, Point, Fixed)> + '_ {
        self.chains
            .iter()
            .filter(|c| c.life > Fixed::ZERO)
            .map(|c| (Point::new(c.x0, c.y0), Point::new(c.x1, c.y1), c.life))
    }
}
