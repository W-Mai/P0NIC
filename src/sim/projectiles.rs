//! Projectiles for both player weapons and enemy shooters.

use mirui::types::Fixed;

use super::props::{ElementStimulus, SurfaceKind};
use super::synergy::{AstFlags, SignalKind};
use super::{AimInput, AimMode, MAX_PROJECTILES, Sim, SimEvent, dist};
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
    // --- P0NIC 2.0 synergy styles ---
    OomSupernova,
    MiniCat,
    ReflectedBolt,
    /// A live debt-collector link. Ordinary boss orbs never seal a slot.
    InterestChain,
    /// KunIdol's spinning orange wall-bouncing basketball.
    Basketball,
    /// Butcher's giant arcing returning boomerang cleaver.
    Cleaver,
    /// Tyrant's crimson-gold recalling Judgment Greatsword.
    Sword,
}

/// Sentinel `Projectile::slot` / `BlackHole::origin_slot` / `Enemy::burn_slot` /
/// `Sim::last_hit_slot` marking damage that did NOT originate from a weapon ring slot.
pub const NO_RING_SLOT: u8 = u8::MAX;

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
    /// P0NIC 2.0 Attack Synergy AST modifier flags.
    pub ast: AstFlags,
    /// Origin clockwise ring slot `0..MAX_WEAPONS` for signal emission.
    pub slot: u8,
    /// Remaining recursive split depth (max 2).
    pub recurse_depth: u8,
    /// Remaining wall/obstacle bounces.
    pub bounce_left: u8,
    /// Remaining orbital-lock time around the hero (`ORBITAL_LOCK`).
    pub orbit_timer: Fixed,
    /// Current orbital angle around the hero.
    pub orbit_angle: Fixed,
}

impl Sim {
    pub(crate) fn update_projectiles(&mut self, dt: Fixed, input: AimInput) {
        let mut guided = None;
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
            let is_cleaver =
                !self.projectiles[i].from_player && self.projectiles[i].style == ProjStyle::Cleaver;
            // Accel / decel bullets scale their speed along the travel dir
            // (Boomerang cleavers manage their own curved outbound + return velocity below).
            if !is_cleaver && self.projectiles[i].accel != Fixed::ZERO {
                let (vx0, vy0) = (self.projectiles[i].vx, self.projectiles[i].vy);
                let sp = (vx0 * vx0 + vy0 * vy0).sqrt().max(Fixed::ONE);
                let ns = (sp + self.projectiles[i].accel * dt).max(Fixed::ZERO);
                self.projectiles[i].vx = vx0 / sp * ns;
                self.projectiles[i].vy = vy0 / sp * ns;
            }
            let (vx, vy) = (self.projectiles[i].vx, self.projectiles[i].vy);
            let (old_x, old_y) = (self.projectiles[i].x, self.projectiles[i].y);
            let mut cleaver_caught = false;
            // Orbital-lock shots circle the player first, then sling outward along tangent.
            if self.projectiles[i].from_player && self.projectiles[i].orbit_timer > Fixed::ZERO {
                self.projectiles[i].orbit_timer =
                    (self.projectiles[i].orbit_timer - dt).max(Fixed::ZERO);
                self.projectiles[i].orbit_angle += Fixed::from_int(5) * dt;
                let a = self.projectiles[i].orbit_angle;
                let orbit_r = Fixed::from_int(56);
                self.projectiles[i].x = px + Fixed::cos_rad(a) * orbit_r;
                self.projectiles[i].y = py + Fixed::sin_rad(a) * orbit_r;
                if self.projectiles[i].orbit_timer <= Fixed::ZERO {
                    let sp = (vx * vx + vy * vy).sqrt().max(Fixed::from_int(380));
                    let tangent = a + Fixed::PI * Fixed::HALF;
                    self.projectiles[i].vx = Fixed::cos_rad(tangent) * sp;
                    self.projectiles[i].vy = Fixed::sin_rad(tangent) * sp;
                }
            } else if is_cleaver {
                // Butcher's Returning Boomerang Cleaver: arcs outward, decelerates to apex,
                // then curves cleanly back toward Butcher (and gets caught on return!).
                let move_dt = if self.active.hitstop_timer > Fixed::ZERO {
                    dt * Fixed::from_ratio(15, 100)
                } else if self.cam_shift_slow > Fixed::ZERO {
                    dt * Fixed::from_ratio(45, 100)
                } else {
                    dt
                };
                let (cx, cy) = (self.projectiles[i].x, self.projectiles[i].y);
                if self.projectiles[i].orbit_timer > Fixed::ZERO {
                    // Outbound arc: decelerate along velocity + lateral curve via `sway`.
                    self.projectiles[i].orbit_timer =
                        (self.projectiles[i].orbit_timer - move_dt).max(Fixed::ZERO);
                    let sp = (vx * vx + vy * vy).sqrt().max(Fixed::ONE);
                    let ux = vx / sp;
                    let uy = vy / sp;
                    let ns = (sp + self.projectiles[i].accel * move_dt).max(Fixed::from_int(40));
                    let curve = self.projectiles[i].sway * move_dt;
                    let nvx = ux * ns - uy * curve;
                    let nvy = uy * ns + ux * curve;
                    self.projectiles[i].vx = nvx;
                    self.projectiles[i].vy = nvy;
                    self.projectiles[i].x += nvx * move_dt;
                    self.projectiles[i].y += nvy * move_dt;
                } else {
                    // Return arc: curve and whip back toward live Butcher (or launch reverse).
                    let butcher = self
                        .enemies
                        .iter()
                        .find(|e| e.alive && e.kind == crate::data::EnemyId::Butcher)
                        .map(|e| (e.x, e.y, e.radius));
                    let (tx, ty, catch_r) = match butcher {
                        Some((bx, by, br)) => (bx, by, br + Fixed::from_int(14)),
                        None => {
                            let rev = self.projectiles[i].orbit_angle + Fixed::PI;
                            (
                                cx + Fixed::cos_rad(rev) * Fixed::from_int(260),
                                cy + Fixed::sin_rad(rev) * Fixed::from_int(260),
                                Fixed::ZERO,
                            )
                        }
                    };
                    let desired = Fixed::atan2(ty - cy, tx - cx);
                    let sp = (vx * vx + vy * vy).sqrt();
                    let target_sp = (sp + Fixed::from_int(520) * move_dt).min(Fixed::from_int(380));
                    let turn = Fixed::from_ratio(22, 100);
                    let nvx = vx * (Fixed::ONE - turn) + Fixed::cos_rad(desired) * target_sp * turn;
                    let nvy = vy * (Fixed::ONE - turn) + Fixed::sin_rad(desired) * target_sp * turn;
                    // Re-normalize toward target_sp so return feels crisp & snappy.
                    let nlen = (nvx * nvx + nvy * nvy).sqrt().max(Fixed::ONE);
                    let fvx = nvx / nlen * target_sp;
                    let fvy = nvy / nlen * target_sp;
                    self.projectiles[i].vx = fvx;
                    self.projectiles[i].vy = fvy;
                    self.projectiles[i].x += fvx * move_dt;
                    self.projectiles[i].y += fvy * move_dt;
                    if catch_r > Fixed::ZERO
                        && dist(self.projectiles[i].x, self.projectiles[i].y, tx, ty) <= catch_r
                    {
                        cleaver_caught = true;
                    }
                }
            } else {
                // Homing steering (OOM Supernova, MiniCat, ReflectedBolt, HOMING AST).
                if self.projectiles[i].from_player
                    && self.projectiles[i].ast.contains(AstFlags::HOMING)
                {
                    let (cx, cy) = (self.projectiles[i].x, self.projectiles[i].y);
                    let nova = self.projectiles[i].style == ProjStyle::OomSupernova;
                    let range = Fixed::from_int(if nova { 900 } else { 420 });
                    // A homing upgrade must not immediately turn a directed
                    // volley back toward the previous mark. Acquire once per
                    // step, keeping the original seek radius of each shot.
                    let lane = if !nova
                        && self.active.aim_mode == AimMode::Auto
                        && let AimInput::Direction(dir) | AimInput::Steer(dir) = input
                    {
                        *guided.get_or_insert_with(|| {
                            self.directional_targets(dir, range, range, false)
                                .0
                                .map(|j| (self.enemies[j].x, self.enemies[j].y))
                        })
                    } else {
                        None
                    };
                    let target = lane
                        .filter(|&(x, y)| dist(cx, cy, x, y) <= range)
                        .or_else(|| {
                            self.focus_spot()
                                .filter(|s| dist(cx, cy, s.x, s.y) <= range)
                                .map(|s| (s.x, s.y))
                        })
                        .or_else(|| {
                            let ti = if nova {
                                self.max_hp_enemy(cx, cy, range)
                            } else {
                                self.nearest_enemy(cx, cy, range)
                            }?;
                            Some((self.enemies[ti].x, self.enemies[ti].y))
                        });
                    if let Some((tx, ty)) = target {
                        let desired = Fixed::atan2(ty - cy, tx - cx);
                        let sp = (vx * vx + vy * vy).sqrt().max(Fixed::from_int(160));
                        let turn = Fixed::from_ratio(18, 100);
                        let nx = vx * (Fixed::ONE - turn) + Fixed::cos_rad(desired) * sp * turn;
                        let ny = vy * (Fixed::ONE - turn) + Fixed::sin_rad(desired) * sp * turn;
                        self.projectiles[i].vx = nx;
                        self.projectiles[i].vy = ny;
                    }
                }
                let (vx2, vy2) = (self.projectiles[i].vx, self.projectiles[i].vy);
                let move_dt = if !self.projectiles[i].from_player {
                    if self.active.hitstop_timer > Fixed::ZERO {
                        dt * Fixed::from_ratio(15, 100)
                    } else if self.cam_shift_slow > Fixed::ZERO {
                        dt * Fixed::from_ratio(45, 100)
                    } else {
                        dt
                    }
                } else {
                    dt
                };
                self.projectiles[i].x += vx2 * move_dt;
                self.projectiles[i].y += vy2 * move_dt;
            }
            let (bw, bh) = self.world_bounds();
            // Wall bounce for `WALL_BOUNCE` / `MEMORY_LEAK` player shots.
            if self.projectiles[i].from_player && self.projectiles[i].bounce_left > 0 {
                let mut bounced = false;
                if self.projectiles[i].x < Fixed::from_int(16)
                    && self.projectiles[i].vx < Fixed::ZERO
                {
                    self.projectiles[i].x = Fixed::from_int(16);
                    self.projectiles[i].vx = -self.projectiles[i].vx;
                    bounced = true;
                } else if self.projectiles[i].x > bw - Fixed::from_int(16)
                    && self.projectiles[i].vx > Fixed::ZERO
                {
                    self.projectiles[i].x = bw - Fixed::from_int(16);
                    self.projectiles[i].vx = -self.projectiles[i].vx;
                    bounced = true;
                }
                if self.projectiles[i].y < Fixed::from_int(16)
                    && self.projectiles[i].vy < Fixed::ZERO
                {
                    self.projectiles[i].y = Fixed::from_int(16);
                    self.projectiles[i].vy = -self.projectiles[i].vy;
                    bounced = true;
                } else if self.projectiles[i].y > bh - Fixed::from_int(16)
                    && self.projectiles[i].vy > Fixed::ZERO
                {
                    self.projectiles[i].y = bh - Fixed::from_int(16);
                    self.projectiles[i].vy = -self.projectiles[i].vy;
                    bounced = true;
                }
                if bounced && !self.projectiles[i].ast.contains(AstFlags::MEMORY_LEAK) {
                    self.projectiles[i].bounce_left -= 1;
                }
                if bounced && self.projectiles[i].ast.contains(AstFlags::MIRROR_SPLIT) {
                    // First mirror bounce splits into twin ±18° prism bolts!
                    self.projectiles[i].ast =
                        AstFlags(self.projectiles[i].ast.0 & !AstFlags::MIRROR_SPLIT.0);
                    let parent = self.projectiles[i];
                    let speed = (parent.vx * parent.vx + parent.vy * parent.vy)
                        .sqrt()
                        .max(Fixed::from_int(120));
                    let base_ang = Fixed::atan2(parent.vy, parent.vx);
                    let spread = super::deg_to_rad(Fixed::from_int(18));
                    // Deflect parent slightly right and spawn mirrored twin slightly left.
                    let a_right = base_ang + spread;
                    self.projectiles[i].vx = Fixed::cos_rad(a_right) * speed;
                    self.projectiles[i].vy = Fixed::sin_rad(a_right) * speed;
                    if self.projectiles.len() < MAX_PROJECTILES {
                        let a_left = base_ang - spread;
                        let mut twin = parent;
                        twin.vx = Fixed::cos_rad(a_left) * speed;
                        twin.vy = Fixed::sin_rad(a_left) * speed;
                        twin.damage = (parent.damage * Fixed::from_ratio(3, 4)).max(Fixed::ONE);
                        twin.bounce_left = parent.bounce_left.min(1);
                        twin.ast = AstFlags(parent.ast.0 & !AstFlags::DIRECTED.0);
                        self.projectiles.push(twin);
                    }
                }
            } else if !self.projectiles[i].from_player && self.projectiles[i].bounce_left > 0 {
                // Enemy rebounding shots (KunIdol basketballs & Undefined404 glitch bolts)
                // ricochet crisply off boss room boundaries!
                let (rx0, ry0, rw, rh) = self.boss_arena_rect();
                let pad = Fixed::from_int(14);
                let (min_x, max_x) = (rx0 + pad, rx0 + rw - pad);
                let (min_y, max_y) = (ry0 + pad, ry0 + rh - pad);
                let mut bounced = false;
                if self.projectiles[i].x < min_x && self.projectiles[i].vx < Fixed::ZERO {
                    self.projectiles[i].x = min_x;
                    self.projectiles[i].vx = -self.projectiles[i].vx;
                    bounced = true;
                } else if self.projectiles[i].x > max_x && self.projectiles[i].vx > Fixed::ZERO {
                    self.projectiles[i].x = max_x;
                    self.projectiles[i].vx = -self.projectiles[i].vx;
                    bounced = true;
                }
                if self.projectiles[i].y < min_y && self.projectiles[i].vy < Fixed::ZERO {
                    self.projectiles[i].y = min_y;
                    self.projectiles[i].vy = -self.projectiles[i].vy;
                    bounced = true;
                } else if self.projectiles[i].y > max_y && self.projectiles[i].vy > Fixed::ZERO {
                    self.projectiles[i].y = max_y;
                    self.projectiles[i].vy = -self.projectiles[i].vy;
                    bounced = true;
                }
                if bounced {
                    self.projectiles[i].bounce_left -= 1;
                    if self.projectiles[i].style == ProjStyle::Basketball {
                        self.emit(SimEvent::BossBallBounce);
                    }
                }
            }
            // Sine-wave bullets sway perpendicular to travel.
            if !is_cleaver && self.projectiles[i].sway != Fixed::ZERO {
                let sp = (vx * vx + vy * vy).sqrt().max(Fixed::ONE);
                let s =
                    Fixed::sin_rad(self.projectiles[i].life * 6) * self.projectiles[i].sway * dt;
                self.projectiles[i].x += -vy / sp * s;
                self.projectiles[i].y += vx / sp * s;
            }
            // During Just Dodge hitstop or 2D<->3D shift, enemy bullets decay slower to stay readable.
            let proj_dt = if !self.projectiles[i].from_player {
                if self.active.hitstop_timer > Fixed::ZERO {
                    dt * Fixed::from_ratio(15, 100)
                } else if self.cam_shift_slow > Fixed::ZERO {
                    dt * Fixed::from_ratio(45, 100)
                } else {
                    dt
                }
            } else {
                dt
            };
            self.projectiles[i].life -= proj_dt;
            let (x, y, radius, life) = (
                self.projectiles[i].x,
                self.projectiles[i].y,
                self.projectiles[i].radius,
                self.projectiles[i].life,
            );
            let impact = self.tower.first_cover(old_x, old_y, x, y);
            let out = x < -Fixed::from_int(60)
                || x > bw + Fixed::from_int(60)
                || y < -Fixed::from_int(60)
                || y > bh + Fixed::from_int(60);
            if cleaver_caught || life <= Fixed::ZERO || out || impact.is_some() {
                let from_player = self.projectiles[i].from_player;
                let explosion = self.projectiles[i].explosion;
                let ast = self.projectiles[i].ast;
                let damage = self.projectiles[i].damage;
                let weapon = self.projectiles[i].weapon;
                let (fx, fy) = if let Some(hit) = impact {
                    if from_player {
                        let breach = explosion > Fixed::ZERO
                            || ast.contains(AstFlags::BREACH_FORCE)
                            || ast.contains(AstFlags::OIL_IGNITE);
                        // A fast shot may end a full cell behind the barrier.
                        // Only the first surface receives a direct hit.
                        self.damage_wall_contact(
                            super::terrain::tile_center(hit.col),
                            super::terrain::tile_center(hit.row),
                            Fixed::ONE,
                            damage,
                            breach,
                            ast.contains(AstFlags::DIRECTED),
                        );
                    }
                    let fx = old_x + hit.before(x - old_x);
                    let fy = old_y + hit.before(y - old_y);
                    let tile = self.tower.tile(hit.col, hit.row);
                    // Preserve space for damage, loot and encounter events in a dense volley.
                    if tile.is_structure()
                        && explosion <= Fixed::ZERO
                        && self.events.len() < super::MAX_EVENTS / 2
                    {
                        self.emit(SimEvent::CoverImpact {
                            x: fx,
                            y: fy,
                            glass: tile == super::TileKind::ArmoredGlass,
                        });
                    }
                    (fx, fy)
                } else {
                    (x, y)
                };
                let raw_slot = self.projectiles[i].slot;
                if from_player && explosion > Fixed::ZERO {
                    self.explode_from(
                        fx,
                        fy,
                        explosion,
                        damage * Fixed::from_ratio(3, 5),
                        weapon,
                        super::slot_opt(raw_slot),
                    );
                }
                if from_player && ast.contains(AstFlags::GC_SINGULARITY) {
                    self.spawn_black_hole(fx, fy, damage, super::slot_opt(raw_slot));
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
                let ast = self.projectiles[i].ast;
                let raw_slot = self.projectiles[i].slot;
                let rslot = usize::from(raw_slot);
                let breach = explosion > Fixed::ZERO || ast.contains(AstFlags::BREACH_FORCE);
                // Player projectiles can destroy shootable Boss Arena Nodes & 3D World Props!
                // Shopkeeper robbery requires an intentional weapon shot (manual aim OR
                // touch twin-stick / directional steer), never stray auto/orbit/turret fire.
                let allow_shopkeeper = rslot < super::MAX_WEAPONS
                    && (self.active.aim_mode == super::active::AimMode::Manual
                        || self.explicit_aim_shot
                        || ast.contains(AstFlags::DIRECTED));
                let stopped = self.hit_boss_node(x, y, radius, damage)
                    || self
                        .hit_world_prop_kind(x, y, radius, damage, breach, allow_shopkeeper)
                        .is_some_and(|k| !k.shot_pass_through());
                if stopped {
                    if explosion > Fixed::ZERO {
                        self.explode_from(
                            x,
                            y,
                            explosion,
                            damage * Fixed::from_ratio(3, 5),
                            weapon,
                            super::slot_opt(raw_slot),
                        );
                        removed = true;
                    } else if self.projectiles[i].pierce_left == 0 {
                        removed = true;
                    } else {
                        self.projectiles[i].pierce_left -= 1;
                    }
                }
                if !removed {
                    for j in 0..self.enemies.len() {
                        if !self.enemies[j].targetable() {
                            continue;
                        }
                        let uid = self.enemies[j].uid;
                        if uid == last_hit {
                            continue;
                        }
                        let er = self.enemies[j].radius;
                        if dist(x, y, self.enemies[j].x, self.enemies[j].y) <= radius + er {
                            self.last_hit_slot = raw_slot;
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
                                [x, y],
                                ast.contains(AstFlags::RELAY),
                            );
                            if crit {
                                self.on_player_crit(rslot, x, y, damage);
                                self.react_surface_at(x, y, ElementStimulus::PhysicalCrit, damage);
                            }
                            if ast.contains(AstFlags::COFFEE_SPLASH) {
                                self.emit_ring_signal(rslot, SignalKind::Wet);
                                let covered = self.world_props.patches.iter().any(|p| {
                                    p.active
                                        && p.kind == SurfaceKind::Coffee
                                        && dist(x, y, p.x, p.y) < Fixed::from_int(56)
                                });
                                if !covered {
                                    self.spawn_surface(
                                        SurfaceKind::Coffee,
                                        x,
                                        y,
                                        Fixed::from_int(72),
                                    );
                                }
                            } else if ast.contains(AstFlags::OIL_IGNITE) || burn > Fixed::ZERO {
                                self.emit_ring_signal(rslot, SignalKind::Ignite);
                                self.react_surface_at(x, y, ElementStimulus::Fire, damage);
                            }
                            if chain > 0
                                || ast.contains(AstFlags::POINTER_ARC)
                                || self.projectiles[i].style == ProjStyle::Spark
                            {
                                self.react_surface_at(x, y, ElementStimulus::Lightning, damage);
                            }
                            if chill > Fixed::ZERO || ast.contains(AstFlags::CRYO_FREEZE) {
                                self.react_surface_at(x, y, ElementStimulus::Cryo, damage);
                            }
                            self.projectiles[i].last_hit = uid;
                            self.projectiles[i].hit_count =
                                self.projectiles[i].hit_count.saturating_add(1);
                            if self.projectiles[i].style == ProjStyle::Merge {
                                self.spawn_merge_children(x, y, damage, raw_slot);
                            }
                            if ast.contains(AstFlags::RECURSE_SPLIT)
                                && self.projectiles[i].recurse_depth > 0
                            {
                                let snapshot = self.projectiles[i];
                                self.projectiles[i].recurse_depth = 0;
                                self.spawn_recurse_children(snapshot, uid);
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
                }
            } else {
                let damage = self.projectiles[i].damage;
                let style = self.projectiles[i].style;
                // Enemy bullets damage an active InternAlly on touch WITHOUT
                // being consumed (`removed` stays false -> zero bullet-shield abuse!).
                if self.intern.active
                    && self.intern.hurt_cd <= Fixed::ZERO
                    && dist(x, y, self.intern.x, self.intern.y) <= radius + Fixed::from_int(14)
                {
                    self.hurt_intern(damage * Fixed::from_ratio(3, 5));
                }
                if dist(x, y, px, py) <= radius + self.player.radius {
                    let chain = style == ProjStyle::InterestChain;
                    if self.dash.just_window > Fixed::ZERO {
                        self.try_just_dodge(x, y);
                        removed = chain;
                    } else {
                        if self.hurt_from(super::Threat::Shot(self.projectiles[i]), damage, x, y)
                            && chain
                        {
                            self.interest_chain_hit();
                        }
                        removed = true;
                    }
                } else if style == ProjStyle::Laser {
                    // ProdOutage Rollback Disruptor bolts physically roll back any
                    // ServerRack currently being repaired on contact!
                    for ni in 0..super::boss_ai::MAX_BOSS_NODES {
                        let n = self.boss_arena.nodes[ni];
                        if n.active
                            && n.kind == super::boss_ai::BossNodeKind::ServerRack
                            && n.aux < Fixed::ONE
                            && n.timer > Fixed::ZERO
                            && dist(x, y, n.x, n.y) <= radius + n.radius
                        {
                            self.boss_arena.nodes[ni].timer = (self.boss_arena.nodes[ni].timer
                                - Fixed::from_ratio(13, 20))
                            .max(Fixed::ZERO);
                            self.emit(SimEvent::CoverImpact {
                                x: n.x,
                                y: n.y,
                                glass: false,
                            });
                            removed = true;
                            break;
                        }
                    }
                    if !removed
                        && self.projectiles[i].last_hit != u32::MAX
                        && dist(x, y, px, py) <= radius + self.player.radius + Fixed::from_int(14)
                    {
                        self.projectiles[i].last_hit = u32::MAX;
                        self.meta.record_graze();
                        self.try_just_dodge(x, y);
                        self.emit(SimEvent::Graze { x, y });
                    }
                } else if self.projectiles[i].last_hit != u32::MAX
                    && dist(x, y, px, py) <= radius + self.player.radius + Fixed::from_int(14)
                {
                    // Sentinel: enemy bullet already counted as a graze.
                    self.projectiles[i].last_hit = u32::MAX;
                    self.meta.record_graze();
                    self.try_just_dodge(x, y);
                    self.emit(SimEvent::Graze { x, y });
                }
            }
            if removed {
                self.projectiles.swap_remove(i);
            } else {
                i += 1;
            }
        }
        // Clean up any stacked enemy bullets marked expired during hurt relief push.
        self.projectiles.retain(|p| p.life > Fixed::ZERO);
        // Drain deferred Phase-Gate enemy bullet wipes and OOM Supernova fusion
        // safely outside the indexed projectile loop.
        if self.boss_arena.pending_clear_bullets {
            self.clear_enemy_bullets();
        }
        self.check_oom_fusion();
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
        let speed = speed
            * super::stats::enemy_bullet_speed_for_danger(self.config.danger)
            * self.enemy_bullet_speed_mult();
        self.push_enemy_projectile(
            x,
            y,
            [Fixed::cos_rad(aim) * speed, Fixed::sin_rad(aim) * speed],
            damage,
            style,
        );
        self.emit(super::SimEvent::EnemyShot { x, y });
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn spawn_enemy_bouncy_shot(
        &mut self,
        x: Fixed,
        y: Fixed,
        aim: Fixed,
        speed: Fixed,
        damage: Fixed,
        style: ProjStyle,
        bounces: u8,
    ) {
        if self.projectiles.len() >= super::MAX_PROJECTILES {
            return;
        }
        let speed = speed
            * super::stats::enemy_bullet_speed_for_danger(self.config.danger)
            * self.enemy_bullet_speed_mult();
        self.push_enemy_projectile(
            x,
            y,
            [Fixed::cos_rad(aim) * speed, Fixed::sin_rad(aim) * speed],
            damage,
            style,
        );
        if let Some(p) = self.projectiles.last_mut() {
            p.bounce_left = bounces;
        }
        self.emit(super::SimEvent::EnemyShot { x, y });
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn spawn_enemy_boomerang_cleaver(
        &mut self,
        x: Fixed,
        y: Fixed,
        aim: Fixed,
        speed: Fixed,
        damage: Fixed,
        curve_sign: i32,
    ) {
        if self.projectiles.len() >= super::MAX_PROJECTILES {
            return;
        }
        let speed = speed * self.enemy_bullet_speed_mult();
        self.push_enemy_projectile(
            x,
            y,
            [Fixed::cos_rad(aim) * speed, Fixed::sin_rad(aim) * speed],
            damage,
            ProjStyle::Cleaver,
        );
        if let Some(p) = self.projectiles.last_mut() {
            p.life = Fixed::from_ratio(16, 5); // 3.2s total boomerang arc
            p.accel = Fixed::from_int(-360);
            p.sway = Fixed::from_int(curve_sign * 130);
            p.orbit_timer = Fixed::from_ratio(19, 20); // 0.95s outbound before whipping back
            p.orbit_angle = aim;
        }
        self.emit(super::SimEvent::EnemyShot { x, y });
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn spawn_enemy_delayed_shot(
        &mut self,
        x: Fixed,
        y: Fixed,
        aim: Fixed,
        speed: Fixed,
        damage: Fixed,
        style: ProjStyle,
        delay: Fixed,
        sway: Fixed,
    ) {
        if self.projectiles.len() >= super::MAX_PROJECTILES {
            return;
        }
        let speed = speed
            * super::stats::enemy_bullet_speed_for_danger(self.config.danger)
            * self.enemy_bullet_speed_mult();
        self.push_enemy_projectile(
            x,
            y,
            [Fixed::cos_rad(aim) * speed, Fixed::sin_rad(aim) * speed],
            damage,
            style,
        );
        if let Some(p) = self.projectiles.last_mut() {
            p.delay = delay;
            p.sway = sway;
            p.life = Fixed::from_int(4) + delay;
        }
    }

    pub(super) fn push_enemy_projectile(
        &mut self,
        x: Fixed,
        y: Fixed,
        [vx, vy]: [Fixed; 2],
        damage: Fixed,
        style: ProjStyle,
    ) {
        debug_assert!(self.projectiles.len() < super::MAX_PROJECTILES);
        let radius = match style {
            ProjStyle::Cleaver => Fixed::from_int(13),
            ProjStyle::Sword => Fixed::from_int(12),
            ProjStyle::Basketball => Fixed::from_int(10),
            ProjStyle::BossOrb | ProjStyle::InterestChain => Fixed::from_int(8),
            _ => Fixed::from_int(5),
        };
        self.projectiles.push(Projectile {
            x,
            y,
            vx,
            vy,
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
            ast: AstFlags::EMPTY,
            slot: NO_RING_SLOT,
            recurse_depth: 0,
            bounce_left: 0,
            orbit_timer: Fixed::ZERO,
            orbit_angle: Fixed::ZERO,
        });
    }
}
