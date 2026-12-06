//! Touhou-style danmaku generators. Pure functions over `Fixed`, writing fire
//! commands into a fixed-capacity buffer (zero heap); the sim then spawns them
//! through the shared projectile pool. Patterns: ring, aimed, spiral, rose,
//! cross/X, sine, scatter, multi-layer burst, accel/decel, delayed, laser and
//! curve laser.

use mirui::types::Fixed;

use super::{MAX_PROJECTILES, ProjStyle, Projectile, Sim};
use crate::data::WeaponId;

pub const DANMAKU_CAP: usize = 64;

/// One bullet emission instruction.
#[derive(Clone, Copy, Debug)]
pub struct FireCmd {
    pub angle: Fixed,
    pub speed: Fixed,
    pub style: ProjStyle,
    pub size: Fixed,
    pub len: Fixed,
    pub accel: Fixed,
    pub sway: Fixed,
    pub delay: Fixed,
    pub path: [(Fixed, Fixed); 8],
    pub path_n: u8,
}

impl FireCmd {
    pub const fn new(angle: Fixed, speed: Fixed, style: ProjStyle) -> Self {
        Self {
            angle,
            speed,
            style,
            size: Fixed::from_int(4),
            len: Fixed::ZERO,
            accel: Fixed::ZERO,
            sway: Fixed::ZERO,
            delay: Fixed::ZERO,
            path: [(Fixed::ZERO, Fixed::ZERO); 8],
            path_n: 0,
        }
    }
}

/// Fixed-capacity output buffer for generators.
pub struct DanmakuBuf {
    pub cmds: [FireCmd; DANMAKU_CAP],
    pub n: usize,
}

impl Default for DanmakuBuf {
    fn default() -> Self {
        Self {
            cmds: [FireCmd::new(Fixed::ZERO, Fixed::ZERO, ProjStyle::Rice); DANMAKU_CAP],
            n: 0,
        }
    }
}

fn tau() -> Fixed {
    Fixed::PI * 2
}

impl DanmakuBuf {
    fn push(&mut self, c: FireCmd) {
        if self.n < DANMAKU_CAP {
            self.cmds[self.n] = c;
            self.n += 1;
        }
    }

    /// Equally-spaced ring of `n` bullets.
    pub fn ring(&mut self, n: usize, speed: Fixed, style: ProjStyle, phase: Fixed) {
        for i in 0..n {
            let a = phase + tau() * Fixed::from_int(i as i32) / Fixed::from_int(n as i32);
            self.push(FireCmd::new(a, speed, style));
        }
    }

    /// `n` bullets centred on `aim` within `spread`.
    pub fn aimed(&mut self, n: usize, spread: Fixed, aim: Fixed, speed: Fixed, style: ProjStyle) {
        for i in 0..n {
            let t = if n > 1 {
                Fixed::from_int(i as i32) / Fixed::from_int((n - 1) as i32) - Fixed::HALF
            } else {
                Fixed::ZERO
            };
            self.push(FireCmd::new(aim + t * spread, speed, style));
        }
    }

    /// Multi-arm spiral; `t` advances the rotation (angular velocity baked in).
    pub fn spiral(
        &mut self,
        arms: usize,
        ang_vel: Fixed,
        t: Fixed,
        speed: Fixed,
        style: ProjStyle,
    ) {
        for a in 0..arms {
            let ang =
                t * ang_vel + tau() * Fixed::from_int(a as i32) / Fixed::from_int(arms as i32);
            self.push(FireCmd::new(ang, speed, style));
        }
    }

    /// Rose / flower curve r = cos(k*theta): speed modulated by the petal radius.
    pub fn rose(&mut self, k: i32, n: usize, base: Fixed, speed: Fixed, style: ProjStyle) {
        for i in 0..n {
            let a = tau() * Fixed::from_int(i as i32) / Fixed::from_int(n as i32);
            let r = Fixed::cos_rad(a * Fixed::from_int(k)).abs();
            self.push(FireCmd::new(a, base + speed * r, style));
        }
    }

    /// Cross (+) or X (diagonals).
    pub fn cross(&mut self, speed: Fixed, style: ProjStyle, diagonal: bool) {
        let off = if diagonal { Fixed::PI / 4 } else { Fixed::ZERO };
        for i in 0..4 {
            let a = off + Fixed::PI / 2 * Fixed::from_int(i);
            self.push(FireCmd::new(a, speed, style));
        }
    }

    /// Forward fan with lateral sine sway.
    pub fn sine(&mut self, n: usize, aim: Fixed, speed: Fixed, style: ProjStyle, sway: Fixed) {
        for i in 0..n {
            let t = Fixed::from_int(i as i32) / Fixed::from_int(n.max(1) as i32) - Fixed::HALF;
            let mut c = FireCmd::new(aim + t * Fixed::from_ratio(1, 2), speed, style);
            c.sway = sway;
            self.push(c);
        }
    }

    /// Deterministic scatter with layered speeds (no RNG: index-hashed jitter).
    pub fn scatter(&mut self, n: usize, speed: Fixed, style: ProjStyle) {
        for i in 0..n {
            let j = ((i * 7919) % 13) as i32 - 6;
            let a = tau() * Fixed::from_int(i as i32) / Fixed::from_int(n as i32)
                + Fixed::from_int(j) / 20;
            let layer = Fixed::ONE + Fixed::from_int((i % 3) as i32) / 4;
            self.push(FireCmd::new(a, speed * layer, style));
        }
    }

    /// Concentric layers, each faster than the last.
    pub fn multilayer(
        &mut self,
        layers: usize,
        per: usize,
        speed0: Fixed,
        dspeed: Fixed,
        style: ProjStyle,
    ) {
        for l in 0..layers {
            let sp = speed0 + dspeed * Fixed::from_int(l as i32);
            let phase = Fixed::from_int(l as i32) / 8;
            for i in 0..per {
                let a = phase + tau() * Fixed::from_int(i as i32) / Fixed::from_int(per as i32);
                self.push(FireCmd::new(a, sp, style));
            }
        }
    }

    /// Ring whose bullets accelerate (positive) or decelerate (negative).
    pub fn accel_ring(&mut self, n: usize, speed: Fixed, accel: Fixed, style: ProjStyle) {
        for i in 0..n {
            let a = tau() * Fixed::from_int(i as i32) / Fixed::from_int(n as i32);
            let mut c = FireCmd::new(a, speed, style);
            c.accel = accel;
            self.push(c);
        }
    }

    /// Ring that holds still for `delay` then fires (delayed burst).
    pub fn delayed_ring(&mut self, n: usize, speed: Fixed, style: ProjStyle, delay: Fixed) {
        for i in 0..n {
            let a = tau() * Fixed::from_int(i as i32) / Fixed::from_int(n as i32);
            let mut c = FireCmd::new(a, speed, style);
            c.delay = delay;
            self.push(c);
        }
    }

    /// Straight laser of length `len`.
    pub fn laser(&mut self, aim: Fixed, len: Fixed, speed: Fixed) {
        let mut c = FireCmd::new(aim, speed, ProjStyle::Laser);
        c.len = len;
        c.size = Fixed::from_int(3);
        self.push(c);
    }

    /// Curve laser along a polyline (up to 8 waypoints).
    pub fn curve_laser(&mut self, pts: &[(Fixed, Fixed)]) {
        let mut c = FireCmd::new(Fixed::ZERO, Fixed::ZERO, ProjStyle::CurveLaser);
        let n = pts.len().min(8);
        c.path[..n].copy_from_slice(&pts[..n]);
        c.path_n = n as u8;
        c.size = Fixed::from_int(3);
        self.push(c);
    }
}

impl Sim {
    /// Spawn a generator buffer through the shared projectile pool.
    pub(crate) fn emit_danmaku(
        &mut self,
        buf: &DanmakuBuf,
        x: Fixed,
        y: Fixed,
        from_player: bool,
        damage: Fixed,
        weapon: Option<super::WeaponId>,
    ) {
        for c in &buf.cmds[..buf.n] {
            if self.projectiles.len() >= MAX_PROJECTILES {
                return;
            }
            let (cs, sn) = (Fixed::cos_rad(c.angle), Fixed::sin_rad(c.angle));
            self.projectiles.push(Projectile {
                x: x + cs * Fixed::from_int(14),
                y: y + sn * Fixed::from_int(14),
                vx: cs * c.speed,
                vy: sn * c.speed,
                radius: c.size,
                damage,
                crit: false,
                pierce_left: 0,
                life: Fixed::from_int(4),
                from_player,
                weapon,
                style: c.style,
                explosion: Fixed::ZERO,
                burn: Fixed::ZERO,
                chill: Fixed::ZERO,
                chain: 0,
                last_hit: 0,
                hit_count: 0,
                len: c.len,
                path: c.path,
                path_n: c.path_n,
                accel: c.accel,
                sway: c.sway,
                delay: c.delay,
            });
        }
    }

    /// Build a generator buffer for a pattern id (pure w.r.t. the pool).
    fn pattern_buf(&self, pattern: u8, aim: Fixed, x: Fixed, y: Fixed) -> DanmakuBuf {
        let mut buf = DanmakuBuf::default();
        let t = self.time;
        match pattern {
            1 => buf.spiral(
                3,
                Fixed::from_int(3),
                t,
                Fixed::from_int(220),
                ProjStyle::Rice,
            ),
            2 => buf.ring(12, Fixed::from_int(200), ProjStyle::Ring, t),
            3 => {
                buf.cross(Fixed::from_int(240), ProjStyle::Kunai, false);
                buf.cross(Fixed::from_int(240), ProjStyle::Kunai, true);
            }
            4 => buf.aimed(
                3,
                Fixed::from_ratio(3, 10),
                aim,
                Fixed::from_int(320),
                ProjStyle::Rice,
            ),
            5 => buf.scatter(8, Fixed::from_int(240), ProjStyle::Ofuda),
            6 => buf.rose(
                5,
                16,
                Fixed::from_int(120),
                Fixed::from_int(160),
                ProjStyle::Star,
            ),
            7 => buf.aimed(
                5,
                Fixed::from_ratio(3, 5),
                aim,
                Fixed::from_int(260),
                ProjStyle::Butterfly,
            ),
            8 => buf.laser(aim, Fixed::from_int(300), Fixed::from_int(600)),
            9 => buf.delayed_ring(10, Fixed::from_int(220), ProjStyle::Magatama, Fixed::HALF),
            10 => buf.multilayer(
                3,
                8,
                Fixed::from_int(140),
                Fixed::from_int(60),
                ProjStyle::Scale,
            ),
            11 => {
                let pts = [
                    (x, y),
                    (x + Fixed::from_int(80), y + Fixed::from_int(40)),
                    (x + Fixed::from_int(160), y),
                ];
                buf.curve_laser(&pts);
            }
            _ => buf.ring(8, Fixed::from_int(200), ProjStyle::Rice, t),
        }
        buf
    }

    /// Player danmaku weapon fire.
    pub(crate) fn fire_pattern(
        &mut self,
        pattern: u8,
        id: WeaponId,
        tier: u8,
        aim: Fixed,
        px: Fixed,
        py: Fixed,
    ) {
        let def = id.def();
        let base = def.damage[(tier.saturating_sub(1) as usize).min(3)];
        let (dmg, _crit) = self.compute_hit(base, crate::data::WeaponKind::Ranged, def.crit_mult);
        let buf = self.pattern_buf(pattern, aim, px, py);
        self.emit_danmaku(&buf, px, py, true, dmg, Some(id));
    }

    /// Boss spell card: pick the card whose HP threshold is crossed, fire it.
    pub(crate) fn boss_spell(&mut self, i: usize) {
        if self.wave < 9 || self.spell_cd[i] > Fixed::ZERO {
            return;
        }
        self.spell_cd[i] = Fixed::from_int(4);
        let boss = self.enemies[i]
            .kind
            .roster_id()
            .unwrap_or(self.enemies[i].kind as u16);
        let frac = self.enemies[i].hp / self.enemies[i].max_hp.max(Fixed::ONE);
        let mut pat = 2u8;
        for c in crate::data::SPELL_CARDS.iter() {
            if c.boss == boss && frac <= c.threshold {
                pat = c.pattern;
            }
        }
        let (ex, ey) = (self.enemies[i].x, self.enemies[i].y);
        let aim = Fixed::atan2(self.player.y - ey, self.player.x - ex);
        let dmg = self.enemy_damage(&self.enemies[i]);
        let buf = self.pattern_buf(pat, aim, ex, ey);
        // A mid-boss's cards are a taste of danmaku, not a real boss fight:
        // they hit half as hard as a major's.
        let scale = if boss >= 300 { 8 } else { 4 };
        self.emit_danmaku(&buf, ex, ey, false, dmg / scale, None);
    }

    /// Shooter mobs swap patterns by wave (single shot early, danmaku later).
    pub(crate) fn shooter_danmaku(&mut self, i: usize, aim: Fixed) {
        let (ex, ey) = (self.enemies[i].x, self.enemies[i].y);
        let dmg = self.enemy_damage(&self.enemies[i]);
        if self.wave < 9 {
            self.spawn_enemy_shot(ex, ey, aim, Fixed::from_int(320), dmg, ProjStyle::Bullet);
            return;
        }
        let pat = 4 + (self.wave % 4) as u8; // 4..7 aimed/ring/spiral/rose variety
        let buf = self.pattern_buf(pat, aim, ex, ey);
        self.emit_danmaku(&buf, ex, ey, false, dmg / 4, None);
    }
}
