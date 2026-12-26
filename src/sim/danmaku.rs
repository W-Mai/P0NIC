//! Touhou-style danmaku generators. Pure functions over `Fixed`, writing fire
//! commands into a fixed-capacity buffer (zero heap); the sim then spawns them
//! through the shared projectile pool. Patterns: ring, aimed, spiral, rose,
//! cross/X, sine, scatter, multi-layer burst, accel/decel, delayed, laser and
//! curve laser.

use mirui::types::Fixed;

use super::pickups::{Hazard, HazardKind};
use super::props::SurfaceKind;
use super::{MAX_HAZARDS, MAX_PROJECTILES, ProjStyle, Projectile, Sim, SimEvent, dist};
use crate::data::{EnemyId, MoveKind, SkyKind, WeaponId};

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
        let speed_mult = if from_player {
            Fixed::ONE
        } else {
            super::stats::enemy_bullet_speed_for_danger(self.config.danger)
                * self.enemy_bullet_speed_mult()
        };
        for c in &buf.cmds[..buf.n] {
            if self.projectiles.len() >= MAX_PROJECTILES {
                return;
            }
            let (cs, sn) = (Fixed::cos_rad(c.angle), Fixed::sin_rad(c.angle));
            let speed = c.speed * speed_mult;
            let void_pierce =
                if from_player && self.has_transformation(crate::data::TransformTag::VoidKernel) {
                    1
                } else {
                    0
                };
            self.projectiles.push(Projectile {
                x: x + cs * Fixed::from_int(14),
                y: y + sn * Fixed::from_int(14),
                vx: cs * speed,
                vy: sn * speed,
                radius: c.size,
                damage,
                crit: false,
                pierce_left: void_pierce,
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
                ast: super::synergy::AstFlags::EMPTY,
                slot: super::NO_RING_SLOT,
                recurse_depth: 0,
                bounce_left: 0,
                orbit_timer: Fixed::ZERO,
                orbit_angle: Fixed::ZERO,
            });
        }
    }

    /// Build a generator buffer for a pattern id (pure w.r.t. the pool).
    pub(crate) fn pattern_buf(&self, pattern: u8, aim: Fixed, x: Fixed, y: Fixed) -> DanmakuBuf {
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
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn fire_pattern_in_slot(
        &mut self,
        pattern: u8,
        id: WeaponId,
        tier: u8,
        rslot: usize,
        aim: Fixed,
        px: Fixed,
        py: Fixed,
    ) {
        let def = id.def();
        let spec = self.compiled_ring[rslot.min(super::MAX_WEAPONS - 1)];
        let base = def.damage[(tier.saturating_sub(1) as usize).min(3)] * spec.dmg_mult;
        let (dmg, crit) =
            self.compute_hit_for_slot(base, crate::data::WeaponKind::Ranged, def.crit_mult, rslot);
        let buf = self.pattern_buf(pattern, aim, px, py);
        let start = self.projectiles.len();
        self.emit_danmaku(&buf, px, py, true, dmg, Some(id));
        if self.projectiles.len() > start {
            self.emit(SimEvent::ShotFired {
                slot: rslot as u8,
                weapon: id,
                x: px,
                y: py,
                aim,
            });
        }
        let fired = self.fired_flags(spec.flags);
        for p in &mut self.projectiles[start..] {
            p.crit = crit;
            p.ast = fired;
            p.slot = rslot as u8;
            p.recurse_depth = spec.recurse_depth;
            p.bounce_left = spec.bounce_left;
            p.life = p.life * spec.life_mult;
            if spec
                .flags
                .contains(super::synergy::AstFlags::HOT_RELOAD_RAY)
            {
                p.pierce_left = p.pierce_left.max(4);
            }
            if spec.flags.contains(super::synergy::AstFlags::ORBITAL_LOCK) {
                p.orbit_timer = Fixed::from_int(2);
                p.orbit_angle = Fixed::atan2(p.vy, p.vx);
            }
        }
        self.check_oom_fusion();
    }

    /// Boss spell card: pick the card whose HP threshold is crossed, fire it.
    pub(crate) fn boss_spell(&mut self, i: usize) {
        if self.spell_cd[i] > Fixed::ZERO {
            return;
        }
        let kind = self.enemies[i].kind;
        let role = self.enemies[i].boss_role;
        let phase = self.enemies[i].phase;
        let Some(card) = super::boss_ai::encounter_card(role, kind, phase) else {
            return;
        };
        let base_cd = if role == super::boss_ai::BossRole::DebtCollector {
            6 - i32::from(self.debt.collectors_defeated.min(2))
        } else {
            6
        };
        self.spell_cd[i] = Fixed::from_int(base_cd);
        let (ex, ey) = (self.enemies[i].x, self.enemies[i].y);
        let dmg = self.enemy_damage(&self.enemies[i]);
        self.cast_move(card.mv, i, ex, ey, dmg, phase);
        // Repeat Debt Collectors escalate with thematic flanking AuditStamp gavels
        // and a delayed golden InterestChain pincer per prior defeat!
        if role == super::boss_ai::BossRole::DebtCollector && self.debt.collectors_defeated >= 1 {
            let (px, py) = self.enemy_target(ex, ey);
            let aim = Fixed::atan2(py - ey, px - ex);
            let perp = aim + Fixed::PI * Fixed::HALF;
            let extra_gavels = i32::from(self.debt.collectors_defeated.min(2));
            for k in 0..extra_gavels {
                let sign = if (k & 1) == 0 { 1 } else { -1 };
                let dist_off = Fixed::from_int(108 * sign);
                self.push_hazard(
                    px + Fixed::cos_rad(perp) * dist_off,
                    py + Fixed::sin_rad(perp) * dist_off,
                    Fixed::from_int(44),
                    Fixed::from_ratio(19, 20) + Fixed::from_int(k) * Fixed::from_ratio(3, 25),
                    dmg * Fixed::HALF,
                    HazardKind::Slam,
                    Some(SkyKind::AuditStamp),
                    false,
                );
            }
            let style = if self
                .boss_arena
                .nodes
                .iter()
                .any(|n| n.active && n.kind == super::BossNodeKind::BillDrone)
            {
                ProjStyle::InterestChain
            } else {
                ProjStyle::BossOrb
            };
            for side in [-1i32, 1i32] {
                self.spawn_enemy_delayed_shot(
                    ex,
                    ey,
                    aim + Fixed::from_ratio(side * 28, 100),
                    Fixed::from_int(325),
                    dmg * Fixed::HALF,
                    style,
                    Fixed::from_ratio(11, 50),
                    Fixed::ZERO,
                );
            }
        }
    }

    /// Read lateral motion once. Integrating a turning velocity over the
    /// warning gives a chord, so both tight and wide circles are vulnerable.
    /// The marker never follows the player after this point.
    pub(super) fn boss_intercept(&mut self, i: usize) {
        let boss = &self.enemies[i];
        let (px, py) = (self.player.x, self.player.y);
        let (vx, vy) = (self.player.vx, self.player.vy);
        let r = super::dist(px, py, boss.x, boss.y).max(Fixed::from_int(64));
        let lateral = (px - boss.x) / r * vy - (py - boss.y) / r * vx;
        if (boss.kind == EnemyId::ScopeCreep && self.urgent_note().is_some())
            || lateral.abs() < Fixed::from_int(90)
            || self.dash.timer > Fixed::ZERO
            || self
                .hazards
                .iter()
                .any(|h| matches!(h.kind, HazardKind::Intercept(_)))
        {
            return;
        }
        let sky = match boss.boss_role {
            super::boss_ai::BossRole::DebtCollector | super::boss_ai::BossRole::NasdaqBehemoth => {
                SkyKind::AuditStamp
            }
            super::boss_ai::BossRole::LegacyMonolith => SkyKind::Boulder,
            super::boss_ai::BossRole::Undefined404 => SkyKind::CodeBlock,
            _ => match boss.kind {
                EnemyId::Butcher => SkyKind::Cleaver,
                EnemyId::Brood => SkyKind::Egg,
                EnemyId::Golem => SkyKind::Boulder,
                EnemyId::Tyrant => SkyKind::Sword,
                EnemyId::TheDeadline => SkyKind::Calendar,
                EnemyId::ScopeCreep => SkyKind::StickyNote,
                EnemyId::TheBurnout => SkyKind::Ember,
                EnemyId::MergeHell => SkyKind::CodeBlock,
                EnemyId::ProdOutage => SkyKind::Pager,
                EnemyId::KunIdol => SkyKind::Basketball,
                EnemyId::MilkFrogKing => SkyKind::FrogCrown,
                EnemyId::PieChartOverlord => SkyKind::PieSlice,
                _ => return,
            },
        };
        let delay = super::counter::IMPACT;
        let turn = (lateral * delay / r).clamp(-Fixed::PI, Fixed::PI);
        let half = turn / 2;
        let (sin, cos) = (Fixed::sin_rad(half), Fixed::cos_rad(half));
        // sin(a) / a tends to 1 on a nearly straight path.
        let travel = if half.abs() < Fixed::from_ratio(1, 10) {
            delay
        } else {
            delay * (sin / half)
        };
        let x = px + (vx * cos - vy * sin) * travel;
        let y = py + (vy * cos + vx * sin) * travel;
        self.push_hazard(
            x,
            y,
            super::counter::RADIUS,
            delay,
            self.enemy_damage(boss) * 3 / 4,
            HazardKind::Intercept(boss.uid),
            Some(sky),
            false,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn push_hazard(
        &mut self,
        x: Fixed,
        y: Fixed,
        radius: Fixed,
        delay: Fixed,
        damage: Fixed,
        kind: HazardKind,
        sky: Option<SkyKind>,
        palm: bool,
    ) {
        if self.hazards.len() >= MAX_HAZARDS {
            return;
        }
        let (x, y) = self.boss_target(x, y);
        self.hazards.push(Hazard {
            x,
            y,
            radius,
            delay,
            total: delay,
            damage,
            kind,
            sky,
            palm,
            prop_ambush: false,
        });
    }

    /// Emit `lines` radial ground magma fissure lines racing outward from `(ex, ey)`.
    /// Each fissure line places 3 staggered `HazardKind::Slam` quake eruptions at
    /// `95u / 185u / 275u` with `0.50s / 0.72s / 0.94s` cascading delays.
    fn cast_magma_fissures(&mut self, ex: Fixed, ey: Fixed, dmg: Fixed, lines: i32) {
        let f = Fixed::from_int;
        let (tx, ty) = self.enemy_target(ex, ey);
        let base = Fixed::atan2(ty - ey, tx - ex);
        let steps: [(i32, Fixed, i32); 3] = [
            (95, Fixed::HALF, 38),                // 95u @ 0.50s
            (185, Fixed::from_ratio(18, 25), 42), // 185u @ 0.72s
            (275, Fixed::from_ratio(47, 50), 46), // 275u @ 0.94s
        ];
        let quake_dmg = dmg * Fixed::from_ratio(11, 20);
        for line in 0..lines {
            let a = base + tau() * f(line) / f(lines);
            let (ca, sa) = (Fixed::cos_rad(a), Fixed::sin_rad(a));
            for &(dist_u, delay, rad) in &steps {
                self.push_hazard(
                    ex + ca * f(dist_u),
                    ey + sa * f(dist_u),
                    f(rad),
                    delay,
                    quake_dmg,
                    HazardKind::Slam,
                    None,
                    false,
                );
            }
        }
    }

    /// Resolve a spell card's signature move into telegraphed hazards or signature projectiles.
    fn cast_move(
        &mut self,
        mv: MoveKind,
        boss_idx: usize,
        ex: Fixed,
        ey: Fixed,
        dmg: Fixed,
        phase: u8,
    ) {
        let (px, py) = self.enemy_target(ex, ey);
        let f = Fixed::from_int;
        match mv {
            MoveKind::SkyFall(k) => {
                for _ in 0..3 {
                    let ox = f(self.rng.range_i32(-120, 120));
                    let oy = f(self.rng.range_i32(-120, 120));
                    self.push_hazard(
                        px + ox,
                        py + oy,
                        f(44),
                        f(9) / 10,
                        dmg / 2,
                        HazardKind::Slam,
                        Some(k),
                        false,
                    );
                }
            }
            MoveKind::Palm => {
                self.push_hazard(
                    px,
                    py,
                    f(140),
                    f(14) / 10,
                    dmg / 6,
                    HazardKind::Slam,
                    None,
                    true,
                );
            }
            MoveKind::CodeRain => {
                let (x0, y0, w, h) = self.boss_arena_rect();
                for row in 0..3i32 {
                    let gap = row % 6;
                    for col in 0..6i32 {
                        if col == gap {
                            continue;
                        }
                        self.push_hazard(
                            x0 + w * (2 * col + 1) / 12,
                            y0 + h * (2 * row + 1) / 6,
                            f(32),
                            f(5) / 10 + f(row) * 35 / 100,
                            dmg / 3,
                            HazardKind::Slam,
                            Some(SkyKind::CodeBlock),
                            false,
                        );
                    }
                }
            }
            MoveKind::MergeConflict => {
                for j in 0..4i32 {
                    let y = py - f(150) + f(j) * 100;
                    let d = f(4) / 10 + f(j) * 15 / 100;
                    self.push_hazard(
                        px - f(200),
                        y,
                        f(30),
                        d,
                        dmg / 3,
                        HazardKind::Slam,
                        Some(SkyKind::CodeBlock),
                        false,
                    );
                    self.push_hazard(
                        px + f(200),
                        y,
                        f(30),
                        d,
                        dmg / 3,
                        HazardKind::Slam,
                        Some(SkyKind::CodeBlock),
                        false,
                    );
                }
                self.push_hazard(
                    px,
                    py,
                    f(120),
                    f(15) / 10,
                    dmg / 6,
                    HazardKind::Slam,
                    None,
                    true,
                );
            }
            MoveKind::LaserSweep(k) => {
                let aim = Fixed::atan2(py - ey, px - ex);
                for j in 0..8i32 {
                    let a = aim + f(j) * 12 / 100;
                    let r = f(60 + j * 50);
                    self.push_hazard(
                        ex + Fixed::cos_rad(a) * r,
                        ey + Fixed::sin_rad(a) * r,
                        f(34),
                        Fixed::HALF + f(j) * 12 / 100,
                        dmg / 3,
                        HazardKind::Slam,
                        Some(k),
                        false,
                    );
                }
            }
            MoveKind::ExpandRings => {
                for j in 0..3i32 {
                    self.push_hazard(
                        ex,
                        ey,
                        f(60 + j * 40),
                        f(j + 1) * 3 / 10,
                        dmg / 2,
                        HazardKind::BossRing,
                        None,
                        false,
                    );
                }
            }
            MoveKind::SpawnRing => {
                for j in 0..8i32 {
                    let a = f(j) * 628 / 100 / 8;
                    self.push_hazard(
                        ex + Fixed::cos_rad(a) * f(120),
                        ey + Fixed::sin_rad(a) * f(120),
                        f(12),
                        f(8) / 10,
                        Fixed::ZERO,
                        HazardKind::Spawn(crate::data::EnemyId::Swarm, false),
                        None,
                        false,
                    );
                }
            }
            MoveKind::MultiRing => {
                for j in 0..4i32 {
                    self.push_hazard(
                        ex,
                        ey,
                        f(50 + j * 40),
                        f(j + 1) * 25 / 100,
                        dmg / 2,
                        HazardKind::BossRing,
                        None,
                        false,
                    );
                }
            }
            MoveKind::SweepLine(k) => {
                let (x0, _, w, _) = self.boss_arena_rect();
                for j in 0..8i32 {
                    self.push_hazard(
                        x0 + w * (2 * j + 1) / 16,
                        py,
                        f(36),
                        Fixed::HALF + f(j) * 10 / 100,
                        dmg / 2,
                        HazardKind::Slam,
                        Some(k),
                        false,
                    );
                }
            }
            MoveKind::CrossSlash(k) => {
                // Two perpendicular arms (`+` or `×`) intersecting at the player's position.
                let base = if self.rng.below(2) == 0 {
                    Fixed::ZERO
                } else {
                    Fixed::PI / 4
                };
                let (c0, s0) = (Fixed::cos_rad(base), Fixed::sin_rad(base));
                let (c1, s1) = (-s0, c0);
                for s in -3..=3i32 {
                    let dist_s = f(s * 68);
                    let delay = Fixed::from_ratio(11, 20) + f(s.abs()) * 8 / 100;
                    self.push_hazard(
                        px + c0 * dist_s,
                        py + s0 * dist_s,
                        f(36),
                        delay,
                        dmg / 2,
                        HazardKind::Slam,
                        Some(k),
                        false,
                    );
                    if s != 0 {
                        self.push_hazard(
                            px + c1 * dist_s,
                            py + s1 * dist_s,
                            f(36),
                            delay,
                            dmg / 2,
                            HazardKind::Slam,
                            Some(k),
                            false,
                        );
                    }
                }
            }
            MoveKind::BoxTrap(k) => {
                // Four-sided rectangular perimeter trap closing around the player.
                let hw = f(155);
                let hh = f(125);
                for col in 0..4i32 {
                    let ox = -hw + hw * 2 * col / 3;
                    let d = Fixed::from_ratio(3, 5) + f(col) * 6 / 100;
                    self.push_hazard(
                        px + ox,
                        py - hh,
                        f(34),
                        d,
                        dmg * 2 / 5,
                        HazardKind::Slam,
                        Some(k),
                        false,
                    );
                    self.push_hazard(
                        px + ox,
                        py + hh,
                        f(34),
                        d,
                        dmg * 2 / 5,
                        HazardKind::Slam,
                        Some(k),
                        false,
                    );
                }
                for row in [-1i32, 1i32] {
                    let oy = f(row * 42);
                    let d = Fixed::from_ratio(17, 25) + f(i32::from(row > 0)) * 8 / 100;
                    self.push_hazard(
                        px - hw,
                        py + oy,
                        f(34),
                        d,
                        dmg * 2 / 5,
                        HazardKind::Slam,
                        Some(k),
                        false,
                    );
                    self.push_hazard(
                        px + hw,
                        py + oy,
                        f(34),
                        d,
                        dmg * 2 / 5,
                        HazardKind::Slam,
                        Some(k),
                        false,
                    );
                }
            }
            MoveKind::PieSector => {
                // Trigger an immediate interactive Pie Chart sector charge (if idle)
                // plus 3 crisp divider-spoke shots — zero generic ring/box clutter!
                if self.boss_arena.pie.active && self.boss_arena.pie.active_wedge == 0 {
                    self.trigger_pie_sector_charge(phase);
                }
                for spoke in self.pie_divider_angles() {
                    self.spawn_enemy_shot(
                        ex,
                        ey,
                        spoke,
                        f(300),
                        dmg * Fixed::HALF,
                        ProjStyle::Star,
                    );
                }
            }
            MoveKind::ClockHand => {
                // Fast ticking Minute-Hand pulse ray stepping outward from TheDeadline
                // (tight clockwork ray instead of generic MultiRing / horizontal SweepLine).
                let aim = Fixed::atan2(py - ey, px - ex);
                for j in 0..5i32 {
                    let r = f(64 + j * 64);
                    let delay = Fixed::from_ratio(9, 20) + f(j) * 8 / 100;
                    self.push_hazard(
                        ex + Fixed::cos_rad(aim) * r,
                        ey + Fixed::sin_rad(aim) * r,
                        f(32),
                        delay,
                        dmg * 2 / 5,
                        HazardKind::Slam,
                        Some(SkyKind::Calendar),
                        false,
                    );
                }
                if phase >= 2 {
                    // P3 All-Nighter: second converging quarter-hour hand angled +60°!
                    let second = aim + Fixed::PI / 3;
                    for j in 0..4i32 {
                        let r = f(72 + j * 68);
                        let delay = Fixed::from_ratio(11, 20) + f(j) * 8 / 100;
                        self.push_hazard(
                            ex + Fixed::cos_rad(second) * r,
                            ey + Fixed::sin_rad(second) * r,
                            f(30),
                            delay,
                            dmg * 2 / 5,
                            HazardKind::Slam,
                            Some(SkyKind::Calendar),
                            false,
                        );
                    }
                }
            }
            MoveKind::BoomerangCleaver => {
                // Pure physical melee juggernaut: giant returning boomerang cleaver(s)
                // arcing out and whipping back toward Butcher (zero magic rings!).
                let aim = Fixed::atan2(py - ey, px - ex);
                if phase >= 1 {
                    for side in [-1i32, 1i32] {
                        self.spawn_enemy_boomerang_cleaver(
                            ex,
                            ey,
                            aim + Fixed::from_ratio(side * 24, 100),
                            f(390),
                            dmg * 3 / 4,
                            side,
                        );
                    }
                } else {
                    let sign = if (self.time.to_int() & 1) == 0 { 1 } else { -1 };
                    self.spawn_enemy_boomerang_cleaver(ex, ey, aim, f(380), dmg * 3 / 4, sign);
                }
            }
            MoveKind::CourtBank => {
                // Cross-court 2-bounce wall-ricochet basketball array (zero SkyFall/BoxTrap!).
                let aim = Fixed::atan2(py - ey, px - ex);
                let count = if phase >= 2 { 4i32 } else { 3i32 };
                for k in 0..count {
                    let off = Fixed::from_ratio((k * 2 - (count - 1)) * 22, 100);
                    self.spawn_enemy_bouncy_shot(
                        ex,
                        ey,
                        aim + off,
                        f(320),
                        dmg * 3 / 5,
                        ProjStyle::Basketball,
                        2,
                    );
                }
                self.emit(SimEvent::BossBallBounce);
            }
            MoveKind::FrogInhale => {
                // MilkFrogKing: plant in place and open cheek-inflate vacuum inhale (1.15s) ->
                // erupts into staggered gapped golden sonic laugh-waves + FrogTotem echoes!
                self.start_frog_inhale();
            }
            MoveKind::StickyWave => {
                // ScopeCreep: orthogonal Requirement-Wall curtain of parallel Ofuda notes
                // + plants a live floor-colonizing StickyNote node!
                let horiz = (px - ex).abs() >= (py - ey).abs();
                let base_ang = if horiz {
                    if px >= ex { Fixed::ZERO } else { Fixed::PI }
                } else if py >= ey {
                    Fixed::PI * Fixed::HALF
                } else {
                    -Fixed::PI * Fixed::HALF
                };
                let shot_dmg = dmg * Fixed::from_ratio(11, 20);
                for k in -2..=2i32 {
                    let off = f(k * 36);
                    let (ox, oy) = if horiz {
                        (Fixed::ZERO, off)
                    } else {
                        (off, Fixed::ZERO)
                    };
                    self.spawn_enemy_shot(
                        ex + ox,
                        ey + oy,
                        base_ang,
                        f(255),
                        shot_dmg,
                        ProjStyle::Ofuda,
                    );
                }
                if phase >= 2 {
                    // P3 Scope Bloat: staggered perpendicular cross-curtain of 3 Ofuda flankers!
                    let perp_ang = if !horiz {
                        if px >= ex { Fixed::ZERO } else { Fixed::PI }
                    } else if py >= ey {
                        Fixed::PI * Fixed::HALF
                    } else {
                        -Fixed::PI * Fixed::HALF
                    };
                    for k in -1..=1i32 {
                        let off = f(k * 44);
                        let (ox, oy) = if !horiz {
                            (Fixed::ZERO, off)
                        } else {
                            (off, Fixed::ZERO)
                        };
                        self.spawn_enemy_delayed_shot(
                            ex + ox,
                            ey + oy,
                            perp_ang,
                            f(245),
                            shot_dmg,
                            ProjStyle::Ofuda,
                            Fixed::from_ratio(7, 20), // 0.35s follow-up wall
                            Fixed::ZERO,
                        );
                    }
                }
                self.spawn_scope_sticky_note(ex, ey, phase);
            }
            MoveKind::BurrowTunnel => {
                // Brood: 2 (P1/P2) or 3 (P3) subterranean larva burrow trails racing from Brood
                // toward flanking points around the player with cascading 0.45s -> 0.70s -> 0.95s
                // eruption delays, bursting into toxic venom & Swarms!
                let base_aim = Fixed::atan2(py - ey, px - ex);
                let lane_len = dist(ex, ey, px, py).clamp(f(180), f(340));
                let lane_offsets: &[Fixed] = if phase >= 2 {
                    &[
                        Fixed::from_ratio(-21, 50),
                        Fixed::ZERO,
                        Fixed::from_ratio(21, 50),
                    ]
                } else {
                    &[Fixed::from_ratio(-8, 25), Fixed::from_ratio(8, 25)]
                };
                let steps: [(i32, Fixed, i32); 3] = [
                    (40, Fixed::from_ratio(9, 20), 38),   // 0.45s mound
                    (72, Fixed::from_ratio(7, 10), 44),   // 0.70s mound
                    (104, Fixed::from_ratio(19, 20), 52), // 0.95s eruption mound
                ];
                let mound_dmg = dmg * Fixed::from_ratio(11, 20);
                for &ang_off in lane_offsets {
                    let a = base_aim + ang_off;
                    let (ca, sa) = (Fixed::cos_rad(a), Fixed::sin_rad(a));
                    for &(pct, delay, rad) in &steps {
                        let r = lane_len * f(pct) / f(100);
                        self.push_hazard(
                            ex + ca * r,
                            ey + sa * r,
                            f(rad),
                            delay,
                            mound_dmg,
                            HazardKind::Spore,
                            None,
                            false,
                        );
                    }
                    // Larva Swarm breaks out of the terminal eruption mound!
                    let end_r = lane_len * f(104) / f(100);
                    self.push_hazard(
                        ex + ca * end_r,
                        ey + sa * end_r,
                        f(14),
                        Fixed::from_ratio(19, 20),
                        Fixed::ZERO,
                        HazardKind::Spawn(EnemyId::Swarm, false),
                        None,
                        false,
                    );
                }
            }
            MoveKind::FlameVortex => {
                // TheBurnout: ignites Oil puddles into BurningOil + rotating spiral vortex of
                // swirling Fireballs (zero generic SkyFall / LaserSweep circle spam!).
                let mut ignited = [(Fixed::ZERO, Fixed::ZERO); 8];
                let mut ign_n = 0usize;
                for p in &mut self.world_props.patches {
                    if p.active && p.kind == SurfaceKind::Oil && dist(ex, ey, p.x, p.y) <= f(420) {
                        p.kind = SurfaceKind::BurningOil;
                        p.life = f(6);
                        p.max_life = f(6);
                        if ign_n < ignited.len() {
                            ignited[ign_n] = (p.x, p.y);
                            ign_n += 1;
                        }
                    }
                }
                for &(ix, iy) in &ignited[..ign_n] {
                    self.emit(SimEvent::Explosion {
                        x: ix,
                        y: iy,
                        radius: Fixed::from_int(72),
                        friendly: false,
                    });
                }
                let aim = Fixed::atan2(py - ey, px - ex);
                let (drop_x, drop_y) = self.boss_target(
                    ex + Fixed::cos_rad(aim) * f(92),
                    ey + Fixed::sin_rad(aim) * f(92),
                );
                let surf = if self.burnout_overheated() || phase >= 1 {
                    SurfaceKind::BurningOil
                } else {
                    SurfaceKind::Oil
                };
                self.spawn_surface(surf, drop_x, drop_y, f(74));

                let arms = if phase >= 2 {
                    6i32
                } else if phase >= 1 {
                    5i32
                } else {
                    4i32
                };
                let waves = if phase >= 2 { 3i32 } else { 2i32 };
                let sway = if phase >= 1 { f(36) } else { Fixed::ZERO };
                let fire_dmg = dmg * Fixed::from_ratio(11, 20);
                for w in 0..waves {
                    let delay = Fixed::from_ratio(w * 11, 50); // 0.00s, 0.22s, 0.44s
                    let speed = f(230 + w * 28);
                    let twist = Fixed::from_ratio(w * 7, 20);
                    for a_idx in 0..arms {
                        let a = aim + tau() * f(a_idx) / f(arms) + twist;
                        self.spawn_enemy_delayed_shot(
                            ex,
                            ey,
                            a,
                            speed,
                            fire_dmg,
                            ProjStyle::Fireball,
                            delay,
                            sway,
                        );
                    }
                }
                self.emit(SimEvent::EnemyShot { x: ex, y: ey });
            }
            MoveKind::MagmaFissure => {
                // Golem P1/P2: 4–6 radial ground magma fissure lines racing outward across the room!
                let lines = if phase >= 2 {
                    6
                } else if phase >= 1 {
                    5
                } else {
                    4
                };
                self.cast_magma_fissures(ex, ey, dmg, lines);
                self.emit(SimEvent::BossAccent {
                    kind: EnemyId::Golem,
                });
            }
            MoveKind::ShatterQuake => {
                // Golem P3: pre-telegraphed 1.10s fracture warning on existing StonePillars
                // + 4 radial magma fissure lines racing outward!
                self.start_pillar_shatter_warn(ex, ey);
                self.cast_magma_fissures(ex, ey, dmg, 4);
            }
            MoveKind::MirrorSlash => {
                // MergeHell P1: symmetrical red/blue pincer double-slash from BOTH MergeHell
                // AND exact mirror reflection `(2*px - ex, 2*py - ey)` across the player!
                let (rx0, ry0, rw, rh) = self.boss_arena_rect();
                let pad = f(48);
                let mx = (px * 2 - ex).clamp(rx0 + pad, rx0 + rw - pad);
                let my = (py * 2 - ey).clamp(ry0 + pad, ry0 + rh - pad);
                self.boss_arena.merge_mirror_flash = Fixed::from_ratio(11, 20); // 0.55s
                self.boss_arena.merge_mirror_pos = (mx, my);
                let aim_r = Fixed::atan2(py - ey, px - ex);
                let aim_b = Fixed::atan2(py - my, px - mx);
                let cut_dmg = dmg * Fixed::from_ratio(11, 20);
                for k in -1..=1i32 {
                    let off = Fixed::from_ratio(k * 22, 100);
                    self.spawn_enemy_shot(ex, ey, aim_r + off, f(325), cut_dmg, ProjStyle::Kunai);
                    self.spawn_enemy_shot(mx, my, aim_b + off, f(325), cut_dmg, ProjStyle::Merge);
                }
                self.emit(SimEvent::BossAccent {
                    kind: EnemyId::MergeHell,
                });
            }
            MoveKind::ForcePush => {
                // MergeHell P3 ("Force Push" / "强推主干"): radial pushback shockwave + knockback
                // + converging red/blue twin burst (zero generic spiral circles!).
                self.emit(SimEvent::Explosion {
                    x: ex,
                    y: ey,
                    radius: f(180),
                    friendly: false,
                });
                let d = dist(ex, ey, px, py);
                if d > f(8) && d < f(240) {
                    let ux = (px - ex) / d;
                    let uy = (py - ey) / d;
                    let push = f(96);
                    let (bw, bh) = self.world_bounds();
                    let pr = self.player.radius;
                    let tx = (px + ux * push).clamp(pr, bw - pr);
                    let ty = (py + uy * push).clamp(pr, bh - pr);
                    if self.tower.shot_path_clear(px, py, tx, ty)
                        && self.tower.fits(tx, ty, pr, self.mobility())
                    {
                        self.player.x = tx;
                        self.player.y = ty;
                    }
                }
                let (npx, npy) = (self.player.x, self.player.y);
                let (rx0, ry0, rw, rh) = self.boss_arena_rect();
                let pad = f(48);
                let mx = (npx * 2 - ex).clamp(rx0 + pad, rx0 + rw - pad);
                let my = (npy * 2 - ey).clamp(ry0 + pad, ry0 + rh - pad);
                self.boss_arena.merge_mirror_flash = Fixed::from_ratio(9, 20); // 0.45s
                self.boss_arena.merge_mirror_pos = (mx, my);
                let aim_r = Fixed::atan2(npy - ey, npx - ex);
                let aim_b = Fixed::atan2(npy - my, npx - mx);
                let burst_dmg = dmg * Fixed::from_ratio(11, 20);
                for k in -2..=2i32 {
                    self.spawn_enemy_shot(
                        ex,
                        ey,
                        aim_r + Fixed::from_ratio(k * 17, 100),
                        f(335),
                        burst_dmg,
                        ProjStyle::Kunai,
                    );
                }
                for k in -1..=1i32 {
                    self.spawn_enemy_delayed_shot(
                        mx,
                        my,
                        aim_b + Fixed::from_ratio(k * 20, 100),
                        f(315),
                        burst_dmg,
                        ProjStyle::Merge,
                        Fixed::from_ratio(9, 50), // 0.18s converging echo
                        Fixed::ZERO,
                    );
                }
                self.emit(SimEvent::BossAccent {
                    kind: EnemyId::MergeHell,
                });
            }
            MoveKind::BlackoutSnipe => {
                // ProdOutage: shadow-flank blink + high-priority crimson Rollback Disruptor burst
                // aimed at any burning ServerRack under repair, or 3 narrow crimson alert beams
                // sweeping cleanly across the player's flashlight position!
                let repairing_rack = self
                    .boss_arena
                    .nodes
                    .iter()
                    .filter(|n| {
                        n.active
                            && n.kind == super::BossNodeKind::ServerRack
                            && n.aux < Fixed::ONE
                            && n.timer > Fixed::ZERO
                    })
                    .max_by_key(|n| n.timer)
                    .map(|n| (n.x, n.y));
                let snipe_dmg = dmg * Fixed::from_ratio(11, 20);
                if let Some((rx, ry)) = repairing_rack {
                    let aim = Fixed::atan2(ry - ey, rx - ex);
                    let half = if phase >= 2 { 2i32 } else { 1i32 };
                    for k in -half..=half {
                        self.spawn_enemy_shot(
                            ex,
                            ey,
                            aim + Fixed::from_ratio(k * 9, 100),
                            f(355),
                            snipe_dmg,
                            ProjStyle::Laser,
                        );
                    }
                } else {
                    let aim = Fixed::atan2(py - ey, px - ex);
                    let offsets: [(i32, Fixed); 3] = [
                        (-18, Fixed::ZERO),
                        (0, Fixed::from_ratio(7, 50)),   // 0.14s
                        (18, Fixed::from_ratio(14, 50)), // 0.28s
                    ];
                    for &(ang_c, delay) in &offsets {
                        self.spawn_enemy_delayed_shot(
                            ex,
                            ey,
                            aim + Fixed::from_ratio(ang_c, 100),
                            f(340),
                            snipe_dmg,
                            ProjStyle::Laser,
                            delay,
                            Fixed::ZERO,
                        );
                    }
                    if phase >= 2 {
                        for side in [-34i32, 34i32] {
                            self.spawn_enemy_delayed_shot(
                                ex,
                                ey,
                                aim + Fixed::from_ratio(side, 100),
                                f(340),
                                snipe_dmg,
                                ProjStyle::Laser,
                                Fixed::from_ratio(21, 100),
                                Fixed::ZERO,
                            );
                        }
                    }
                    self.emit(SimEvent::EnemyShot { x: ex, y: ey });
                }
                if boss_idx < self.enemies.len()
                    && self.enemies[boss_idx].kind == EnemyId::ProdOutage
                    && self.enemies[boss_idx].state == super::AiState::Chase
                {
                    let _ = self.try_start_boss_blink(boss_idx);
                }
                self.emit(SimEvent::BossAccent {
                    kind: EnemyId::ProdOutage,
                });
            }
            MoveKind::SwordRecall => {
                // Tyrant P1/P3: drops 4 (P1) or 5 (P3) Judgment Swords (`HazardKind::Slam` +
                // `SkyKind::Sword`) around the player; each plants into the floor for 1.65s
                // before launching straight back toward Tyrant as `ProjStyle::Sword`!
                let count = if phase >= 2 { 5i32 } else { 4i32 };
                let base = Fixed::atan2(ey - py, ex - px) + Fixed::PI / f(count);
                let slam_dmg = dmg * Fixed::from_ratio(11, 20);
                for k in 0..count {
                    let a = base + tau() * f(k) / f(count);
                    let sx = px + Fixed::cos_rad(a) * f(148);
                    let sy = py + Fixed::sin_rad(a) * f(148);
                    let delay = Fixed::from_ratio(11, 20) + f(k) * 8 / 100;
                    self.push_hazard(
                        sx,
                        sy,
                        f(38),
                        delay,
                        slam_dmg,
                        HazardKind::Slam,
                        Some(SkyKind::Sword),
                        false,
                    );
                }
                self.emit(SimEvent::BossAccent {
                    kind: EnemyId::Tyrant,
                });
            }
            MoveKind::KpiVerdict => {
                // Tyrant P2: accelerates the 4×3 KPI Checkerboard parity flip + fires Tyrant's
                // Golden Scepter 7-bolt fan arc (zero generic purple MultiRing clutter!).
                if self.boss_arena.board.active {
                    self.boss_arena.board.warn_timer = self
                        .boss_arena
                        .board
                        .warn_timer
                        .min(Fixed::from_ratio(7, 20));
                } else {
                    self.boss_arena.board = super::BossCheckerboard {
                        active: true,
                        parity: 0,
                        warn_timer: Fixed::from_ratio(11, 20),
                        fire_flash: Fixed::ZERO,
                    };
                }
                let aim = Fixed::atan2(py - ey, px - ex);
                let bolt_dmg = dmg * Fixed::HALF;
                for k in -3..=3i32 {
                    self.spawn_enemy_shot(
                        ex,
                        ey,
                        aim + Fixed::from_ratio(k * 15, 100),
                        f(295),
                        bolt_dmg,
                        ProjStyle::Star,
                    );
                }
                self.emit(SimEvent::BossAccent {
                    kind: EnemyId::Tyrant,
                });
            }
            MoveKind::DebtAudit => {
                // DebtCollector signature card: crisp golden InterestChain sweep + targeted
                // AuditStamp gavel strike(s), scaling cleanly with `collectors_defeated`!
                let has_drone = self
                    .boss_arena
                    .nodes
                    .iter()
                    .any(|n| n.active && n.kind == super::BossNodeKind::BillDrone);
                if !has_drone
                    && boss_idx < self.enemies.len()
                    && self.enemies[boss_idx].boss_role == super::BossRole::DebtCollector
                {
                    self.spawn_bill_drone(ex, ey);
                }
                let chain_style = if self
                    .boss_arena
                    .nodes
                    .iter()
                    .any(|n| n.active && n.kind == super::BossNodeKind::BillDrone)
                {
                    ProjStyle::InterestChain
                } else {
                    ProjStyle::BossOrb
                };
                let defeated = i32::from(self.debt.collectors_defeated.min(3));
                let aim = Fixed::atan2(py - ey, px - ex);
                let half = 1 + i32::from(phase >= 1) + i32::from(defeated >= 1);
                let speed = f(305 + i32::from(phase) * 15 + defeated * 15);
                let chain_dmg = dmg * Fixed::from_ratio(11, 20);
                for k in -half..=half {
                    let step = k + half;
                    let a = aim + Fixed::from_ratio(k * 16, 100);
                    let delay = Fixed::from_ratio(step * 7, 100);
                    self.spawn_enemy_delayed_shot(
                        ex,
                        ey,
                        a,
                        speed,
                        chain_dmg,
                        chain_style,
                        delay,
                        Fixed::ZERO,
                    );
                }
                // Targeted AuditStamp gavel strike(s): 1 in P1, 2 in P2, 3 in P3.
                let gavel_dmg = dmg * Fixed::from_ratio(3, 5);
                self.push_hazard(
                    px,
                    py,
                    f(50),
                    Fixed::from_ratio(4, 5),
                    gavel_dmg,
                    HazardKind::Slam,
                    Some(SkyKind::AuditStamp),
                    false,
                );
                let perp = aim + Fixed::PI * Fixed::HALF;
                if phase == 1 {
                    self.push_hazard(
                        px + Fixed::cos_rad(aim) * f(96),
                        py + Fixed::sin_rad(aim) * f(96),
                        f(44),
                        Fixed::from_ratio(24, 25),
                        gavel_dmg * Fixed::from_ratio(4, 5),
                        HazardKind::Slam,
                        Some(SkyKind::AuditStamp),
                        false,
                    );
                } else if phase >= 2 {
                    for side in [-1i32, 1i32] {
                        let off = f(side * 112);
                        self.push_hazard(
                            px + Fixed::cos_rad(perp) * off,
                            py + Fixed::sin_rad(perp) * off,
                            f(44),
                            Fixed::from_ratio(47, 50),
                            gavel_dmg * Fixed::from_ratio(4, 5),
                            HazardKind::Slam,
                            Some(SkyKind::AuditStamp),
                            false,
                        );
                    }
                }
                self.emit(SimEvent::BossAccent {
                    kind: EnemyId::Tyrant,
                });
            }
            MoveKind::MarketFlip => {
                // NasdaqBehemoth P1/P2: forces a Bull Green <-> Bear Red market flip!
                self.flip_nasdaq_market(boss_idx, true);
                let aim = Fixed::atan2(py - ey, px - ex);
                if self.boss_arena.nasdaq_bull {
                    // Bull Green rally: rising emerald-gold Star fan spread!
                    let half = if phase >= 1 { 3i32 } else { 2i32 };
                    let rally_dmg = dmg * Fixed::from_ratio(11, 20);
                    for k in -half..=half {
                        self.spawn_enemy_shot(
                            ex,
                            ey,
                            aim + Fixed::from_ratio(k * 14, 100),
                            f(270),
                            rally_dmg,
                            ProjStyle::Star,
                        );
                    }
                } else if phase >= 1 {
                    // Bear Red P2 Margin Call: 3-bolt chain / laser follow-up alongside the crash!
                    let style = if self
                        .boss_arena
                        .nodes
                        .iter()
                        .any(|n| n.active && n.kind == super::BossNodeKind::BillDrone)
                    {
                        ProjStyle::InterestChain
                    } else {
                        ProjStyle::Laser
                    };
                    for k in -1..=1i32 {
                        self.spawn_enemy_shot(
                            ex,
                            ey,
                            aim + Fixed::from_ratio(k * 18, 100),
                            f(310),
                            dmg * Fixed::from_ratio(11, 20),
                            style,
                        );
                    }
                }
            }
            MoveKind::BearCrash => {
                // NasdaqBehemoth P3 ("Bell Liquidation"): forces Bear Red, blasts outward
                // crash impulse + drops 4 descending staircase Bear Candlestick pillars
                // + 5-column crimson K-line laser plunge!
                self.boss_arena.nasdaq_bull = false;
                self.boss_arena.step_tick_cd = Fixed::ZERO;
                self.boss_arena.market_flip_flash = super::MARKET_FLIP_FLASH;
                self.emit(SimEvent::BossAccent {
                    kind: EnemyId::Golem,
                });
                self.trigger_nasdaq_bear_crash(ex, ey, dmg, 4);
                let (rx0, ry0, rw, _) = self.boss_arena_rect();
                let top_y = ry0 + f(34);
                let plunge_dmg = dmg * Fixed::from_ratio(11, 20);
                for k in -2..=2i32 {
                    let sx = (px + f(k * 84)).clamp(rx0 + f(44), rx0 + rw - f(44));
                    self.spawn_enemy_delayed_shot(
                        sx,
                        top_y,
                        Fixed::PI * Fixed::HALF,
                        f(345),
                        plunge_dmg,
                        ProjStyle::Laser,
                        Fixed::from_ratio((k + 2) * 3, 50),
                        Fixed::ZERO,
                    );
                }
            }
            MoveKind::GlitchMorph => {
                // Undefined404 P1/P2: chromatic RGB glitch silhouette shift + wall-rebounding
                // BSOD glitch shards + spatial mirror-blink!
                if boss_idx < self.enemies.len()
                    && self.enemies[boss_idx].boss_role == super::BossRole::Undefined404
                {
                    self.morph_undefined_404(boss_idx);
                }
                let aim = Fixed::atan2(py - ey, px - ex);
                let count = if phase >= 1 { 8i32 } else { 6i32 };
                let shard_dmg = dmg * Fixed::from_ratio(11, 20);
                for k in 0..count {
                    let a = aim + tau() * f(k) / f(count);
                    self.spawn_enemy_bouncy_shot(ex, ey, a, f(295), shard_dmg, ProjStyle::Bsod, 1);
                }
                if phase >= 1 {
                    for k in -1..=1i32 {
                        self.spawn_enemy_delayed_shot(
                            ex,
                            ey,
                            aim + Fixed::from_ratio(k * 16, 100),
                            f(330),
                            shard_dmg,
                            ProjStyle::Bsod,
                            Fixed::from_ratio(6, 25),
                            Fixed::ZERO,
                        );
                    }
                }
                if boss_idx < self.enemies.len()
                    && self.enemies[boss_idx].state == super::AiState::Chase
                {
                    let _ = self.try_start_boss_blink(boss_idx);
                }
                self.emit(SimEvent::BossAccent {
                    kind: EnemyId::ProdOutage,
                });
            }
            MoveKind::VoidCorrupt => {
                // Undefined404 P3 ("Segfault Void"): tears open 3–4 corrupted mosaic VoidRift
                // floor holes accompanied by a live emerald ApprovalZone sanctuary dome!
                let rift_count = if phase >= 2 { 4 } else { 3 };
                self.spawn_void_rifts(rift_count);
                let base = Fixed::PI / 4;
                let shard_dmg = dmg * Fixed::from_ratio(11, 20);
                for k in 0..4i32 {
                    self.spawn_enemy_bouncy_shot(
                        ex,
                        ey,
                        base + Fixed::PI * Fixed::HALF * f(k),
                        f(295),
                        shard_dmg,
                        ProjStyle::Bsod,
                        1,
                    );
                }
                self.emit(SimEvent::BossAccent {
                    kind: EnemyId::ProdOutage,
                });
            }
            MoveKind::SqlGridLock => {
                // LegacyMonolith: full-room orthogonal SQL Table-Lock Row/Column Grid
                // (2 lanes P1 -> 3 lanes P2 -> alternating H+V cross-locks P3) + 4-way
                // orthogonal emerald prism bolts!
                self.trigger_sql_grid_lock(phase, phase >= 2);
                let bolt_dmg = dmg * Fixed::HALF;
                for k in 0..4i32 {
                    self.spawn_enemy_shot(
                        ex,
                        ey,
                        Fixed::PI * Fixed::HALF * f(k),
                        f(265),
                        bolt_dmg,
                        ProjStyle::Star,
                    );
                }
            }
        }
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
