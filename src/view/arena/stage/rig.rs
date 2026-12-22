//! Articulated multi-part 3D voxel rig engine, hierarchical socket math,
//! multi-frame keyframe pose selection, and procedural kinematics for all
//! 18 heroes, all 16 bosses, and signature mobs.
//!
//! All rescaled & hit-flashed stacks are lazily baked once in `OnceLock` pools
//! so steady-state arena rendering remains allocation-free.

use std::sync::OnceLock;

use mirui::types::Fixed;
use mirui_sprite_stack::{Pose, PreparedSpriteStack};

use crate::data::{CharacterId, EnemyBehavior, EnemyId, WeaponId, WeaponKind, WeaponLook};
use crate::model::Game;
use crate::sim::{AiState, BossRole, Enemy};
use crate::view::models::{self, ModelKind, RigModelId, rig_model};
use crate::view::mutations::TINTS;

use super::{
    Actor, ENEMY_BUCKETS, ENEMY_SCALES, FLASH_STRENGTH, FLASH_TINT, HeroFrame, SCALE_BUCKETS,
    SCALE_MIN_Q, SCALE_STEP, TINT_SLOTS, TINT_STRENGTH, build_anisotropic_variant, build_variant,
    enemy_role_stack, enemy_stack, facing_yaw, frog_inhale_stack, gait, variant,
};

// ============================================================================
// Hierarchical 3D Rig Root & Socket Transform Math
// ============================================================================

/// World transform of an articulated character root, matching the exact Euler
/// rotation order (`pitch -> roll -> yaw`) of [`Actor::transform`].
#[derive(Clone, Copy)]
pub(super) struct RigRoot {
    pub pos: [Fixed; 3],
    pub yaw: Fixed,
    pub pitch: Fixed,
    pub roll: Fixed,
    pub scale: Fixed,
}

impl RigRoot {
    /// Transforms a local unscaled offset `[right, up, fwd]` (where `+right` is
    /// scratch `+x`, `+up` is scratch `+z`, and `+fwd` is face direction = local `-z`)
    /// into world coordinates.
    pub(super) fn local_to_world(&self, right: Fixed, up: Fixed, fwd: Fixed) -> [Fixed; 3] {
        let mut x = right * self.scale;
        let mut y = up * self.scale;
        let mut z = -fwd * self.scale;
        let (sp, cp) = (Fixed::sin_deg(self.pitch), Fixed::cos_deg(self.pitch));
        let (sr, cr) = (Fixed::sin_deg(self.roll), Fixed::cos_deg(self.roll));
        let (sy, cy) = (Fixed::sin_deg(self.yaw), Fixed::cos_deg(self.yaw));
        // Exact same order as Actor::transform: pitch around X, roll around Z, yaw around Y.
        let (y1, z1) = (y * cp + z * sp, z * cp - y * sp);
        y = y1;
        z = z1;
        let (x2, y2) = (x * cr - y * sr, x * sr + y * cr);
        x = x2;
        y = y2;
        let wx = x * cy + z * sy;
        let wz = z * cy - x * sy;
        [self.pos[0] + wx, self.pos[1] + y, self.pos[2] + wz]
    }

    /// Computes a child `Pose` rigidly mounted on this root with local Euler deltas.
    pub(super) fn socket(
        &self,
        right: Fixed,
        up: Fixed,
        fwd: Fixed,
        dyaw: Fixed,
        dpitch: Fixed,
        droll: Fixed,
    ) -> Pose {
        Pose {
            position: self.local_to_world(right, up, fwd),
            yaw: self.yaw + dyaw,
            pitch: self.pitch + dpitch,
            roll: self.roll + droll,
            scale: [Fixed::ONE; 3],
        }
    }

    /// Computes a child `Pose` positioned on this root with explicit world angles.
    pub(super) fn world_socket(
        &self,
        right: Fixed,
        up: Fixed,
        fwd: Fixed,
        yaw: Fixed,
        pitch: Fixed,
        roll: Fixed,
    ) -> Pose {
        Pose {
            position: self.local_to_world(right, up, fwd),
            yaw,
            pitch,
            roll,
            scale: [Fixed::ONE; 3],
        }
    }
}

#[inline]
fn fi(v: i32) -> Fixed {
    Fixed::from_int(v)
}

#[inline]
fn fr(n: i32, d: i32) -> Fixed {
    Fixed::from_ratio(n, d)
}

#[inline]
fn deg_from_clock(clock_ms: u64, period_ms: u64) -> Fixed {
    let p = period_ms.max(1);
    Fixed::from_ratio((clock_ms % p) as i32 * 360, p as i32)
}

#[inline]
fn rad_to_deg(rad: Fixed) -> Fixed {
    rad * fi(180) / Fixed::PI
}

// ============================================================================
// Zero-Allocation Variant Caches (Rig Models, Hero Strides, Hero 3D Weapons)
// ============================================================================

const RIG_POOL_LEN: usize = RigModelId::COUNT * 2 * ENEMY_BUCKETS;
static RIG_VARIANTS: OnceLock<Box<[OnceLock<&'static PreparedSpriteStack<'static>>]>> =
    OnceLock::new();

/// Resolves a rescaled, optionally hit-flashed stack for any [`RigModelId`]
/// without allocating after first warm-up.
pub(super) fn rig_stack(
    id: RigModelId,
    scale: Fixed,
    flash: bool,
) -> &'static PreparedSpriteStack<'static> {
    let model = rig_model(id);
    let wanted = scale.to_bits();
    let bucket = ENEMY_SCALES
        .iter()
        .enumerate()
        .min_by_key(|(_, scale_q)| (*scale_q - wanted).abs())
        .map_or(0, |(bucket, _)| bucket);
    let scale_q = ENEMY_SCALES[bucket];
    if scale_q == 256 && !flash {
        return model.stack;
    }
    let pool = RIG_VARIANTS.get_or_init(|| {
        (0..RIG_POOL_LEN)
            .map(|_| OnceLock::new())
            .collect::<Vec<_>>()
            .into_boxed_slice()
    });
    let index = (id as usize * 2 + usize::from(flash)) * ENEMY_BUCKETS + bucket;
    pool[index].get_or_init(|| {
        let tint = if flash { Some(FLASH_TINT) } else { None };
        let strength = if flash { FLASH_STRENGTH } else { TINT_STRENGTH };
        build_variant(model, scale_q, tint, strength)
    })
}

/// Cached horizontally-puffed voxel stacks for `MilkFrogKing`'s crown-free torso
/// during cheek-inflate vacuum inhale (so his detached golden crown can bounce
/// independently above his inflating head!).
const FROG_PUFF_XY: [i32; 4] = [407, 430, 453, 476];
const FROG_PUFF_Z: [i32; 4] = [384, 380, 376, 372];
static FROG_RIG_PUFF_VARIANTS: OnceLock<[OnceLock<&'static PreparedSpriteStack<'static>>; 8]> =
    OnceLock::new();

fn frog_rig_inhale_stack(progress: Fixed, flash: bool) -> &'static PreparedSpriteStack<'static> {
    let bucket = ((progress * fi(4)).to_int()).clamp(0, 3) as usize;
    let index = bucket * 2 + usize::from(flash);
    let pool = FROG_RIG_PUFF_VARIANTS.get_or_init(|| core::array::from_fn(|_| OnceLock::new()));
    pool[index].get_or_init(|| {
        let model = rig_model(RigModelId::FrogKingWalkL);
        let tint = if flash { Some(FLASH_TINT) } else { None };
        let strength = if flash { FLASH_STRENGTH } else { TINT_STRENGTH };
        build_anisotropic_variant(
            model,
            FROG_PUFF_XY[bucket],
            FROG_PUFF_Z[bucket],
            tint,
            strength,
        )
    })
}

const CORE_HERO_STRIDE_POOL: usize = 20 * TINT_SLOTS * SCALE_BUCKETS;
static HERO_STRIDE_VARIANTS: OnceLock<Box<[OnceLock<&'static PreparedSpriteStack<'static>>]>> =
    OnceLock::new();

/// Resolves the hero's body stack, selecting 2-frame marching boots & swinging
/// arms (`WalkL` / `WalkR`) whenever a core hero is actively running.
pub(super) fn hero_body_stack(
    frame: &HeroFrame,
    base_slot: usize,
) -> &'static PreparedSpriteStack<'static> {
    let scale = frame.look.scale * frame.motion.squash;
    if frame.stride_step != 0
        && let Some(stride_model) =
            models::hero_stride_model(frame.character, frame.stride_step > 0)
    {
        let bucket = ((scale.to_bits() - SCALE_MIN_Q) / SCALE_STEP)
            .clamp(0, SCALE_BUCKETS as i32 - 1) as usize;
        let scale_q = SCALE_MIN_Q + bucket as i32 * SCALE_STEP;
        let tint_slot = frame
            .look
            .tint
            .and_then(|tint| TINTS.iter().position(|known| *known == tint))
            .map_or(0, |index| index + 1);
        if scale_q == 256 && tint_slot == 0 {
            return stride_model.stack;
        }
        let core_idx = core_hero_slot(frame.character);
        let pose_slot = core_idx * 2 + usize::from(frame.stride_step > 0);
        let index = (pose_slot * TINT_SLOTS + tint_slot) * SCALE_BUCKETS + bucket;
        let pool = HERO_STRIDE_VARIANTS.get_or_init(|| {
            (0..CORE_HERO_STRIDE_POOL)
                .map(|_| OnceLock::new())
                .collect::<Vec<_>>()
                .into_boxed_slice()
        });
        return pool[index]
            .get_or_init(|| build_variant(stride_model, scale_q, frame.look.tint, TINT_STRENGTH));
    }
    let model = models::model(ModelKind::Player(frame.character));
    variant(model, base_slot, scale, frame.look.tint)
}

fn core_hero_slot(id: CharacterId) -> usize {
    match id {
        CharacterId::Allrounder => 0,
        CharacterId::Warrior => 1,
        CharacterId::Mage => 2,
        CharacterId::Ranger => 3,
        CharacterId::Tank => 4,
        CharacterId::Assassin => 5,
        CharacterId::Guardian => 6,
        CharacterId::Healer => 7,
        CharacterId::Engineer => 8,
        CharacterId::Hunter => 9,
        _ => 0,
    }
}

/// Crisp `0.69×` cached stack per `WeaponId` for live 3D wielded hero weapons.
static WIELDED_WEAPON_STACKS: OnceLock<Box<[OnceLock<&'static PreparedSpriteStack<'static>>]>> =
    OnceLock::new();
const WIELDED_WEAPON_SCALE_Q: i32 = 176; // ~0.69x chunky handheld voxel size

fn wielded_weapon_stack(
    id: WeaponId,
) -> (
    &'static PreparedSpriteStack<'static>,
    Option<&'static [[u8; 4]]>,
) {
    let prop = models::entry_prop(models::EntryKind::Weapon(id));
    let pool = WIELDED_WEAPON_STACKS.get_or_init(|| {
        (0..WeaponId::COUNT)
            .map(|_| OnceLock::new())
            .collect::<Vec<_>>()
            .into_boxed_slice()
    });
    let stack = pool[id as usize]
        .get_or_init(|| build_variant(prop.model, WIELDED_WEAPON_SCALE_Q, None, 0));
    (*stack, prop.palette)
}

// ============================================================================
// Stage 2: Hero Live 3D Wielded Weapons (Up to 6 Aiming / Swinging / Recoiling)
// ============================================================================

/// Emits up to 6 live articulated 3D wielded weapon actors flanking the hero,
/// oriented toward their live `aim`, performing 3D melee slashes/thrusts on
/// `swing > 0` and ranged recoil kickbacks on fire.
pub(super) fn emit_hero_attachments(frame: &HeroFrame, game: &Game, out: &mut Vec<Actor>) {
    if game.aftermath.falling() || game.sim.weapons.is_empty() {
        return;
    }
    let hero_model = models::model(ModelKind::Player(frame.character));
    let scale = frame.look.scale.clamp(fr(7, 10), fr(16, 10));
    let count = game.sim.weapons.len().min(crate::sim::MAX_WEAPONS);
    let base_radius = (hero_model.radius + fi(7)) * scale;
    let base_y = frame.motion.bob + fi(7) * scale;
    let clock = game.clock_ms;
    let in_cine = frame.transform_ms.is_some();

    for (idx, w) in game.sim.weapons.iter().take(count).enumerate() {
        let def = w.def.def();
        let (stack, palette) = wielded_weapon_stack(w.def);

        // Place equipped weapons in balanced flanking arcs around the hero so
        // left & right hands hold weapons symmetrically without occluding the face.
        let side = if idx % 2 == 0 { fi(1) } else { fi(-1) };
        let tier_rank = (idx / 2) as i32; // 0 = foreground hands, 1 = shoulders, 2 = upper flank
        let flank_angle = frame.facing + side * (fr(13, 10) + fi(tier_rank) * fr(42, 100));
        let (mut ox, mut oz) = (
            Fixed::cos_rad(flank_angle) * base_radius,
            Fixed::sin_rad(flank_angle) * base_radius,
        );
        let hover_phase = deg_from_clock(clock + idx as u64 * 230, 1400);
        let mut oy = base_y + fi(tier_rank * 2) * scale + Fixed::sin_deg(hover_phase) * fr(3, 2);

        let aim = if in_cine { frame.facing } else { w.aim };
        let (aim_x, aim_z) = (Fixed::cos_rad(aim), Fixed::sin_rad(aim));

        // Base orientation depends on weapon silhouette in `props.rs`:
        // - Gun & Bow point along local `+x` -> `yaw = -rad_to_deg(aim)`
        // - Sword, Hammer, Spear, Staff stand upright -> `yaw = facing_yaw(aim)`
        // - Orbs / Flames / Shards / Sparks / Bombs spin gently while aiming.
        let is_horizontal_ranged = matches!(
            def.look,
            WeaponLook::Pistol
                | WeaponLook::ShortBow
                | WeaponLook::LongBow
                | WeaponLook::FireBow
                | WeaponLook::IceBow
                | WeaponLook::ShockBow
                | WeaponLook::MultiBow
        );
        let is_orb = matches!(
            def.look,
            WeaponLook::FireOrb
                | WeaponLook::IceOrb
                | WeaponLook::ShockOrb
                | WeaponLook::LightOrb
                | WeaponLook::BurstShell
        );

        let mut wyaw = if is_horizontal_ranged {
            -rad_to_deg(aim)
        } else if is_orb {
            deg_from_clock(clock + idx as u64 * 310, 2200)
        } else {
            facing_yaw(aim)
        };
        let mut wpitch = if def.kind == WeaponKind::Melee {
            fi(12)
        } else {
            Fixed::ZERO
        };
        let mut wroll = Fixed::ZERO;
        let mut wflash = frame.invuln_flash;

        if !in_cine {
            if def.kind == WeaponKind::Melee && w.swing > Fixed::ZERO {
                // Crisp 3D melee thrust or arc slash!
                let p = (w.swing / fr(18, 100)).clamp(Fixed::ZERO, Fixed::ONE);
                let pulse = Fixed::sin_rad(p * Fixed::PI);
                if def.thrust {
                    let thrust = pulse * fi(16) * scale;
                    ox += aim_x * thrust;
                    oz += aim_z * thrust;
                    wpitch = fi(26) * pulse;
                } else {
                    let dir = if w.swing_dir >= Fixed::ZERO {
                        fi(1)
                    } else {
                        fi(-1)
                    };
                    let sweep_rad = (Fixed::HALF - p) * dir * fr(18, 10);
                    let ang = aim + sweep_rad;
                    let reach =
                        (base_radius + fi(11) * scale) * (fr(85, 100) + pulse * fr(35, 100));
                    ox = Fixed::cos_rad(ang) * reach;
                    oz = Fixed::sin_rad(ang) * reach;
                    wyaw = facing_yaw(ang);
                    wpitch = fi(22) * pulse;
                    wroll = dir * fi(22) * pulse;
                }
                wflash = wflash.max(pulse * fr(35, 100));
            } else if w.cooldown_total > Fixed::ZERO && w.cooldown > Fixed::ZERO {
                // Ranged fire recoil kickback in the first 0.16s after triggering!
                let since = (w.cooldown_total - w.cooldown).max(Fixed::ZERO);
                let recoil_win = fr(16, 100);
                if since < recoil_win {
                    let kick = Fixed::ONE - since / recoil_win;
                    let kick2 = kick * kick;
                    if is_orb {
                        // Elemental orbs lunge forward on cast!
                        ox += aim_x * kick2 * fi(7) * scale;
                        oz += aim_z * kick2 * fi(7) * scale;
                        oy += kick2 * fi(3);
                    } else {
                        // Guns & bows snap back along -aim with crisp muzzle climb!
                        ox -= aim_x * kick2 * fi(6) * scale;
                        oz -= aim_z * kick2 * fi(6) * scale;
                        wroll = kick2 * fi(16);
                    }
                    wflash = wflash.max(kick2 * fr(45, 100));
                }
            }
        }

        let mut actor = Actor::new(
            stack,
            Pose {
                position: [frame.x + ox, oy, frame.z + oz],
                yaw: wyaw,
                pitch: wpitch,
                roll: wroll,
                scale: [Fixed::ONE; 3],
            },
        )
        .with_hero_part(true)
        .with_flash(wflash.clamp(Fixed::ZERO, Fixed::ONE))
        .with_hidden(frame.blink_hidden);
        if let Some(pal) = palette {
            actor.palette = pal;
        }
        out.push(actor);
    }
}

// ============================================================================
// Shared Enemy Rig Root Resolution (Primary Body + Articulated Attachments)
// ============================================================================

struct EnemyRigState {
    root: RigRoot,
    flashing: bool,
    elite: bool,
    cycle: Fixed,
    squash: Fixed,
    frog_inhaling: bool,
    frog_inhale_p: Fixed,
    void_morphed: bool,
}

fn compute_enemy_rig_state(game: &Game, e: &Enemy) -> EnemyRigState {
    let kind = ModelKind::Enemy(e.kind);
    let role = e.boss_role;
    let pulse = game.fx.impacts.get(e.uid);
    let (cycle, [dx, dy], squash) =
        pulse.map_or((e.anim, [Fixed::ZERO; 2], Fixed::ZERO), |p| p.pose(e.anim));
    let (mut bob, mut roll, _, sy) = gait(kind, cycle, squash, e.state == AiState::Laugh);
    if e.kind.flies() {
        bob += fi(6) + Fixed::sin_rad(cycle) * 2;
    }
    let elite = e.elite && !e.kind.def().boss && role == BossRole::Standard;
    let is_boss = e.kind.def().boss || role != BossRole::Standard;
    let phase_scale = if is_boss {
        Fixed::ONE + fr(i32::from(e.phase) * 3, 100)
    } else {
        Fixed::ONE
    };
    let bloat_scale = if e.kind == EnemyId::ScopeCreep && role == BossRole::Standard {
        (e.radius / e.kind.def().radius.max(Fixed::ONE)).clamp(Fixed::ONE, fr(5, 4))
    } else {
        Fixed::ONE
    };
    let mut scale = models::enemy_scale(e) * sy * phase_scale * bloat_scale;
    let mut stagger_dx = Fixed::ZERO;
    if is_boss && e.stagger_timer > Fixed::ZERO {
        let jit = if ((game.clock_ms / 45) & 1) == 0 {
            2
        } else {
            -2
        };
        stagger_dx = fi(jit);
    }
    let tower_spawning =
        game.sim.tower.active && !is_boss && !e.prop_ambush && e.state == AiState::Spawning;
    if tower_spawning {
        let p = (e.state_time / crate::sim::enemies::TOWER_SPAWN_TELEGRAPH)
            .clamp(Fixed::ZERO, Fixed::ONE);
        scale = scale * (fr(42, 100) + fr(58, 100) * p);
        bob += (Fixed::ONE - p) * fi(10);
    }
    let frog_inhaling = is_boss
        && role == BossRole::Standard
        && e.kind == EnemyId::MilkFrogKing
        && game.sim.frog_inhale_active();
    let frog_inhale_p = if frog_inhaling {
        game.sim.frog_inhale_progress()
    } else {
        Fixed::ZERO
    };
    if frog_inhaling {
        bob -= frog_inhale_p * fi(3);
        if frog_inhale_p > fr(65, 100) {
            let jit = if ((game.clock_ms / 40) & 1) == 0 {
                1
            } else {
                -1
            };
            stagger_dx += fi(jit);
        }
    }
    if is_boss && e.state == AiState::Windup {
        bob -= fi(if e.kind == EnemyId::MilkFrogKing {
            4
        } else {
            2
        });
    } else if is_boss && e.kind == EnemyId::MilkFrogKing && e.state == AiState::Dash {
        let p = (e.state_time / crate::sim::enemies::BOSS_CHARGE_DURATION)
            .clamp(Fixed::ZERO, Fixed::ONE);
        bob += Fixed::sin_rad(p * Fixed::PI) * fi(44);
    } else if is_boss && e.state == AiState::Blink {
        bob += fi(6);
        let shrink =
            (e.state_time / crate::sim::enemies::BOSS_BLINK_WINDUP).clamp(Fixed::ZERO, Fixed::ONE);
        scale = scale * (Fixed::ONE - shrink * fr(3, 10));
    }

    let telegraph_flash = is_boss
        && ((e.state == AiState::Windup && ((game.clock_ms / 85) & 1) == 0)
            || (e.state == AiState::Blink && ((game.clock_ms / 55) & 1) == 0)
            || (e.stagger_timer > Fixed::ZERO && ((game.clock_ms / 95) & 3) == 0));
    let flashing = pulse.is_some_and(|p| p.bright())
        || telegraph_flash
        || (tower_spawning && ((game.clock_ms / 75) & 1) == 0)
        || (role == BossRole::Undefined404 && e.hit_flash > fr(21, 100));

    let void_morphed = role == BossRole::Undefined404
        && game.sim.boss_arena.undefined_shift_idx > 0
        && e.hit_flash <= fr(14, 100);

    let mut yaw = facing_yaw(e.facing);
    let mut pitch = Fixed::ZERO;

    // --- Procedural Body Kinematics (Pitch, Roll, Yaw twist) ---
    // Keep tall 50..59-layer boss torso pitch/roll compact (±5°..±8°) so slices
    // never stair-step in 3D perspective; keyframe poses & detached 3D limbs
    // carry the big dramatic arcs!
    if is_boss && e.stagger_timer > Fixed::ZERO {
        let sway = Fixed::sin_deg(deg_from_clock(game.clock_ms, 700));
        roll += sway * fi(5);
        pitch = fi(5);
    } else if role == BossRole::Undefined404 && !void_morphed {
        let phase = Fixed::from_int((game.clock_ms % 3600) as i32) * fr(1, 10);
        yaw = phase;
        bob += fi(4) + Fixed::sin_deg(phase * fi(2)) * fi(3);
        roll = Fixed::sin_deg(phase) * fi(5);
        pitch = Fixed::cos_deg(phase * fi(2)) * fi(4);
    } else if role == BossRole::DebtCollector {
        let phase = Fixed::from_int((game.clock_ms % 1800) as i32) * fr(1, 5);
        bob += fi(2) + Fixed::sin_deg(phase) * fi(2);
        pitch = match e.state {
            AiState::Windup => fi(-5),
            AiState::Dash => fi(8),
            _ => fi(3),
        };
    } else if role == BossRole::LegacyMonolith {
        let phase = Fixed::from_int((game.clock_ms % 2400) as i32) * fr(3, 20);
        bob += Fixed::sin_deg(phase).abs() * fr(3, 2);
        if game.sim.boss_arena.sql_grid.active {
            let shake = if ((game.clock_ms / 40) & 1) == 0 {
                fi(2)
            } else {
                fi(-2)
            };
            roll += shake;
        }
    } else if role == BossRole::NasdaqBehemoth {
        pitch = match e.state {
            AiState::Windup => fi(5),
            AiState::Dash => fi(8),
            _ => Fixed::sin_rad(cycle * 2).abs() * fi(3),
        };
        roll += Fixed::sin_rad(cycle) * fi(3);
    } else if is_boss {
        match e.kind {
            EnemyId::KunIdol => match e.state {
                AiState::Windup => {
                    // `铁山靠` windup: pivot sideways aggressively, shoulder cocked!
                    yaw += fi(56);
                    roll += fi(5);
                    pitch = fi(4);
                }
                AiState::Dash => {
                    // `铁山靠` full shoulder-ram charge!
                    yaw += fi(64);
                    roll += fi(6);
                    pitch = fi(5);
                }
                AiState::Recover => {
                    // Stylish jump-shot follow-through lean-back!
                    pitch = fi(-5);
                }
                _ => {
                    // Rhythmic hip-hop dribble bounce & shoulder swagger!
                    let beat = Fixed::sin_rad(cycle * 2);
                    bob += beat.abs() * fr(5, 2);
                    roll += Fixed::sin_rad(cycle) * fi(4);
                    yaw += Fixed::sin_rad(cycle) * fi(8);
                }
            },
            EnemyId::MilkFrogKing => {
                if frog_inhaling {
                    pitch = -frog_inhale_p * fi(3);
                } else if e.state == AiState::Laugh {
                    // `捧腹仰天大笑`: joyous side-to-side belly rock & bounce (keep pitch 0
                    // so the 59-layer cream belly stays silky smooth in 3D perspective!).
                    let osc = Fixed::sin_rad(cycle * 4);
                    pitch = Fixed::ZERO;
                    roll += osc * fi(7);
                    bob += osc.abs() * fi(6);
                } else if e.state == AiState::Windup {
                    pitch = fi(4);
                } else if e.state == AiState::Dash {
                    let p = (e.state_time / crate::sim::enemies::BOSS_CHARGE_DURATION)
                        .clamp(Fixed::ZERO, Fixed::ONE);
                    pitch = (p - Fixed::HALF) * fi(10);
                } else {
                    roll += Fixed::sin_rad(cycle * 2) * fi(5);
                    yaw += Fixed::sin_rad(cycle * 2) * fi(6);
                }
            }
            EnemyId::MergeHell => {
                let slither = Fixed::sin_rad(cycle * 2);
                roll += slither * fi(6);
                yaw += slither * fi(14);
                pitch = match e.state {
                    AiState::Windup => fi(-7),
                    AiState::Dash => fi(9),
                    _ => Fixed::ZERO,
                };
            }
            EnemyId::Butcher | EnemyId::Tyrant | EnemyId::Golem | EnemyId::TheBurnout => {
                let stomp = Fixed::sin_rad(cycle);
                roll += stomp * fi(4);
                pitch = match e.state {
                    AiState::Windup => fi(-5),
                    AiState::Dash => fi(8),
                    _ => stomp.abs() * fi(2),
                };
            }
            EnemyId::Brood => {
                roll += Fixed::sin_rad(cycle * 3) * fi(4);
                pitch = match e.state {
                    AiState::Windup => fi(-4),
                    AiState::Dash => fi(8),
                    _ => Fixed::ZERO,
                };
            }
            EnemyId::TheDeadline | EnemyId::PieChartOverlord | EnemyId::ProdOutage => {
                let sway = Fixed::sin_rad(cycle);
                roll += sway * fi(3);
                pitch = match e.state {
                    AiState::Dash => fi(7),
                    AiState::Windup => fi(-4),
                    _ => Fixed::ZERO,
                };
            }
            _ => {}
        }
    } else {
        // --- Regular Mobs: Dynamic Charge Lean, Hop Tilt & Hit-Recoil ---
        if e.kind == EnemyId::MilkFrog && e.state == AiState::Laugh {
            pitch = fi(-10) + Fixed::sin_rad(cycle * 4) * fi(4);
        } else if e.state == AiState::Dash {
            pitch = fi(15);
        } else if e.state == AiState::Windup {
            pitch = fi(-8);
        } else if matches!(
            e.kind.def().behavior,
            EnemyBehavior::Charger | EnemyBehavior::Chaser | EnemyBehavior::Swarm
        ) && (e.vx * e.vx + e.vy * e.vy) > fi(900)
        {
            pitch = fi(6);
            yaw += Fixed::sin_rad(cycle * 2) * fi(6);
        }
        if squash > Fixed::ZERO {
            pitch -= squash * fi(12);
        }
    }

    EnemyRigState {
        root: RigRoot {
            pos: [e.x + dx + stagger_dx, bob, e.y + dy],
            yaw,
            pitch,
            roll,
            scale,
        },
        flashing,
        elite,
        cycle,
        squash,
        frog_inhaling,
        frog_inhale_p,
        void_morphed,
    }
}

/// Selects the primary body stack for an enemy (using articulated stripped torsos
/// or multi-frame keyframe poses wherever rigged).
fn select_enemy_body_stack(
    game: &Game,
    e: &Enemy,
    st: &EnemyRigState,
) -> &'static PreparedSpriteStack<'static> {
    let flash = st.flashing && !st.elite;
    let role = e.boss_role;

    // Special Endgame Bosses first
    match role {
        BossRole::DebtCollector => return rig_stack(RigModelId::DebtBody, st.root.scale, flash),
        BossRole::NasdaqBehemoth => {
            return rig_stack(RigModelId::NasdaqBody, st.root.scale, flash);
        }
        BossRole::LegacyMonolith => {
            return rig_stack(RigModelId::MonolithBody, st.root.scale, flash);
        }
        BossRole::Undefined404 if !st.void_morphed => {
            return rig_stack(RigModelId::Void404Body, st.root.scale, flash);
        }
        BossRole::Undefined404 => {
            // Morphed into a defeated boss! Let it animate as that boss's live articulated rig!
        }
        BossRole::Standard | BossRole::MergeIncoming | BossRole::Phantom => {}
    }

    // Standard & Roster Bosses + Signature Mobs
    match e.kind {
        EnemyId::KunIdol => {
            let pose = if e.stagger_timer > Fixed::ZERO {
                RigModelId::KunStagger
            } else if matches!(e.state, AiState::Windup | AiState::Dash) {
                RigModelId::KunIronShoulder
            } else if Fixed::sin_rad(st.cycle * 2) >= Fixed::ZERO {
                RigModelId::KunDribbleUp
            } else {
                RigModelId::KunDribbleDown
            };
            rig_stack(pose, st.root.scale, flash)
        }
        EnemyId::MilkFrogKing => {
            if st.frog_inhaling && st.frog_inhale_p >= fr(1, 16) {
                frog_rig_inhale_stack(st.frog_inhale_p, flash)
            } else {
                let pose = if e.state == AiState::Dash {
                    RigModelId::FrogKingLeap
                } else if e.state == AiState::Laugh || e.stagger_timer > Fixed::ZERO {
                    RigModelId::FrogKingLaugh
                } else if Fixed::sin_rad(st.cycle * 2) >= Fixed::ZERO {
                    RigModelId::FrogKingWalkL
                } else {
                    RigModelId::FrogKingWalkR
                };
                rig_stack(pose, st.root.scale, flash)
            }
        }
        EnemyId::MilkFrog => {
            let pose = if e.state == AiState::Laugh {
                RigModelId::FrogMobLaugh
            } else if Fixed::sin_rad(st.cycle * 2) >= Fixed::ZERO {
                RigModelId::FrogMobWalkL
            } else {
                RigModelId::FrogMobWalkR
            };
            rig_stack(pose, st.root.scale, flash)
        }
        EnemyId::Capybara => rig_stack(RigModelId::CapyBody, st.root.scale, flash),
        EnemyId::Butcher => rig_stack(RigModelId::ButcherBody, st.root.scale, flash),
        EnemyId::Tyrant => rig_stack(RigModelId::TyrantBody, st.root.scale, flash),
        EnemyId::TheDeadline => rig_stack(RigModelId::DeadlineBody, st.root.scale, flash),
        EnemyId::PieChartOverlord => rig_stack(RigModelId::PieBody, st.root.scale, flash),
        EnemyId::Golem => rig_stack(RigModelId::GolemBody, st.root.scale, flash),
        EnemyId::TheBurnout => rig_stack(RigModelId::BurnoutBody, st.root.scale, flash),
        EnemyId::ProdOutage => rig_stack(RigModelId::OutageBody, st.root.scale, flash),
        EnemyId::ScopeCreep => rig_stack(RigModelId::ScopeBody, st.root.scale, flash),
        EnemyId::Brood => {
            let pose = if Fixed::sin_rad(st.cycle * 3) >= Fixed::ZERO {
                RigModelId::BroodWalkA
            } else {
                RigModelId::BroodWalkB
            };
            rig_stack(pose, st.root.scale, flash)
        }
        _ => {
            if st.frog_inhaling && st.frog_inhale_p >= fr(1, 16) {
                frog_inhale_stack(st.frog_inhale_p, st.flashing)
            } else if st.void_morphed {
                enemy_stack(e.kind, st.root.scale, st.flashing)
            } else {
                let _ = game;
                enemy_role_stack(e.kind, role, st.root.scale, flash)
            }
        }
    }
}

/// Builds the primary body [`Actor`] for live enemy `e`.
pub(super) fn enemy_body_actor(game: &Game, e: &Enemy) -> Actor {
    let st = compute_enemy_rig_state(game, e);
    let stack = select_enemy_body_stack(game, e, &st);
    let mut actor = Actor::new(
        stack,
        Pose {
            position: st.root.pos,
            yaw: st.root.yaw,
            pitch: st.root.pitch,
            roll: st.root.roll,
            scale: [Fixed::ONE; 3],
        },
    )
    .with_enemy(e.kind);
    if st.elite {
        actor.palette = &models::ELITE_COLORS[usize::from(st.flashing)];
    }
    actor
}

// ============================================================================
// Stages 3, 4 & 5: Articulated Boss & Mob Sub-Part Emitters
// ============================================================================

/// Emits all detached articulated 3D sub-parts for enemy `e` into `out`.
pub(super) fn emit_enemy_attachments(game: &Game, e: &Enemy, out: &mut Vec<Actor>) {
    let role = e.boss_role;
    let needs_parts = matches!(
        role,
        BossRole::DebtCollector
            | BossRole::NasdaqBehemoth
            | BossRole::Undefined404
            | BossRole::LegacyMonolith
    ) || matches!(
        e.kind,
        EnemyId::KunIdol
            | EnemyId::MilkFrogKing
            | EnemyId::Butcher
            | EnemyId::Tyrant
            | EnemyId::TheDeadline
            | EnemyId::PieChartOverlord
            | EnemyId::Golem
            | EnemyId::TheBurnout
            | EnemyId::ProdOutage
            | EnemyId::ScopeCreep
            | EnemyId::MergeHell
            | EnemyId::Capybara
    );
    if !needs_parts {
        return;
    }

    let st = compute_enemy_rig_state(game, e);
    let root = st.root;
    let flash = st.flashing && !st.elite;
    let clock = game.clock_ms;

    let push_part = |out: &mut Vec<Actor>, id: RigModelId, scale: Fixed, pose: Pose| {
        let mut a = Actor::new(rig_stack(id, scale, flash), pose);
        if st.elite {
            a.palette = &models::ELITE_COLORS[usize::from(st.flashing)];
        }
        out.push(a);
    };

    // --- 4 Endgame Special Bosses ---
    match role {
        BossRole::DebtCollector => {
            emit_debt_collector_parts(e, root, st.cycle, clock, &push_part, out);
            return;
        }
        BossRole::NasdaqBehemoth => {
            emit_nasdaq_parts(game, e, root, clock, &push_part, out);
            return;
        }
        BossRole::Undefined404 if !st.void_morphed => {
            emit_void404_parts(e, root, clock, &push_part, out);
            return;
        }
        BossRole::LegacyMonolith => {
            emit_monolith_parts(game, e, root, clock, &push_part, out);
            return;
        }
        _ => {}
    }

    // --- Flagship & Standard Bosses + Capybara ---
    match e.kind {
        EnemyId::KunIdol => emit_kun_idol_parts(e, root, st.cycle, clock, &push_part, out),
        EnemyId::MilkFrogKing => {
            emit_frog_king_parts(
                e,
                root,
                st.cycle,
                st.frog_inhaling,
                st.frog_inhale_p,
                clock,
                &push_part,
                out,
            );
        }
        EnemyId::Butcher => emit_butcher_parts(e, root, st.cycle, &push_part, out),
        EnemyId::Tyrant => emit_tyrant_parts(game, e, root, st.cycle, clock, &push_part, out),
        EnemyId::TheDeadline => emit_deadline_parts(e, root, st.cycle, clock, &push_part, out),
        EnemyId::PieChartOverlord => {
            emit_pie_parts(game, e, root, st.cycle, clock, &push_part, out)
        }
        EnemyId::Golem => emit_golem_parts(game, e, root, st.cycle, &push_part, out),
        EnemyId::TheBurnout => emit_burnout_parts(e, root, st.cycle, clock, &push_part, out),
        EnemyId::ProdOutage => emit_outage_parts(game, e, root, clock, &push_part, out),
        EnemyId::ScopeCreep => emit_scope_parts(e, root, st.cycle, clock, &push_part, out),
        EnemyId::MergeHell => {
            let bob = Fixed::sin_deg(deg_from_clock(clock, 1200)) * fi(3);
            let spin = deg_from_clock(clock, 3600);
            let pose = root.socket(fi(0), fi(52) + bob, fi(-4), spin, Fixed::ZERO, Fixed::ZERO);
            push_part(out, RigModelId::MergeCrest, root.scale, pose);
        }
        EnemyId::Capybara => {
            let bounce = Fixed::sin_rad(st.cycle * 2).abs() * fr(5, 2) + st.squash * fi(4);
            let wobble = Fixed::sin_rad(st.cycle * 2) * fi(8);
            let pose = root.socket(
                fi(0),
                fi(21) + bounce,
                fr(15, 2),
                Fixed::ZERO,
                Fixed::ZERO,
                wobble,
            );
            push_part(out, RigModelId::CapyTangerine, root.scale, pose);
        }
        _ => {}
    }
}

fn emit_kun_idol_parts(
    e: &Enemy,
    root: RigRoot,
    cycle: Fixed,
    clock: u64,
    push: &impl Fn(&mut Vec<Actor>, RigModelId, Fixed, Pose),
    out: &mut Vec<Actor>,
) {
    let spin_yaw = deg_from_clock(clock, 750);
    let spin_pitch = deg_from_clock(clock, 1100);
    let pose = if e.stagger_timer > Fixed::ZERO {
        // Basketball rolls loose near his feet while staggered!
        let drift = Fixed::sin_deg(deg_from_clock(clock, 1600)) * fi(6);
        root.world_socket(
            fi(22) + drift,
            fi(7),
            fi(10),
            spin_yaw,
            Fixed::ZERO,
            Fixed::ZERO,
        )
    } else if matches!(e.state, AiState::Windup | AiState::Dash) {
        // `铁山靠`: basketball whips tightly behind his flared right arm & spins fast!
        let fast_spin = deg_from_clock(clock, 340);
        root.world_socket(fi(26), fi(27), fi(-12), fast_spin, spin_pitch, Fixed::ZERO)
    } else if e.state == AiState::Recover {
        // Stylish follow-through jump-shot arc above his raised fingertips!
        let p = (e.state_time / crate::sim::enemies::BOSS_CHARGE_RECOVER)
            .clamp(Fixed::ZERO, Fixed::ONE);
        let arc = Fixed::sin_rad(p * Fixed::PI);
        root.world_socket(
            fi(18),
            fi(32) + arc * fi(18),
            fi(12) + arc * fi(8),
            spin_yaw,
            Fixed::ZERO,
            Fixed::ZERO,
        )
    } else {
        // Smooth rhythmic dribble bouncing cleanly between floor (`y=7`) and palming right hand (`y=27`)!
        let wave = Fixed::sin_rad(cycle * 2); // -1..+1
        let height = fi(7) + ((wave + Fixed::ONE) * Fixed::HALF) * fi(20);
        let ball_roll = Fixed::sin_deg(deg_from_clock(clock, 600)) * fi(12);
        root.world_socket(fi(21), height, fi(7), spin_yaw, Fixed::ZERO, ball_roll)
    };
    push(out, RigModelId::KunBall, root.scale, pose);
}

#[allow(clippy::too_many_arguments)]
fn emit_frog_king_parts(
    e: &Enemy,
    root: RigRoot,
    cycle: Fixed,
    inhaling: bool,
    inhale_p: Fixed,
    clock: u64,
    push: &impl Fn(&mut Vec<Actor>, RigModelId, Fixed, Pose),
    out: &mut Vec<Actor>,
) {
    let crown_up;
    let mut crown_fwd = fr(1, 2);
    let mut dyaw = Fixed::ZERO;
    let mut dpitch = Fixed::ZERO;
    let droll;

    if e.stagger_timer > Fixed::ZERO {
        // BSOD Stagger: royal crown knocked comically askew on one side!
        crown_up = fi(48);
        droll = fi(20);
        dpitch = fi(8);
    } else if inhaling {
        // Pressurized cheek-inflate: crown floats up & jitters rapidly!
        let jit = Fixed::sin_deg(deg_from_clock(clock, 180));
        crown_up = fi(48) + inhale_p * fi(4) + jit.abs() * fi(2);
        droll = jit * fi(8);
    } else if e.state == AiState::Dash {
        // Parabolic frog leap: spring-lagged crown pops above dome & tilts excitedly!
        let p = (e.state_time / crate::sim::enemies::BOSS_CHARGE_DURATION)
            .clamp(Fixed::ZERO, Fixed::ONE);
        let pop = Fixed::sin_rad(p * Fixed::PI);
        crown_up = fi(48) + pop * fi(8);
        crown_fwd = -pop * fi(2);
        droll = Fixed::sin_rad(p * Fixed::PI * 3) * fi(12);
    } else if e.state == AiState::Laugh {
        // `捧腹仰天大笑`: crown hops rhythmically with every belly-laugh bounce!
        let osc = Fixed::sin_rad(cycle * 4);
        crown_up = fi(47) + osc.abs() * fi(4);
        droll = -osc * fi(10);
        dyaw = osc * fi(10);
    } else {
        // Subtle secondary spring-lag bounce trailing his waddle!
        let lag = Fixed::sin_rad(cycle * 2 - Fixed::HALF);
        crown_up = fi(47) + lag.abs() * fr(3, 2);
        droll = -lag * fi(5);
    }

    let pose = root.socket(fi(0), crown_up, crown_fwd, dyaw, dpitch, droll);
    push(out, RigModelId::FrogCrown, root.scale, pose);
}

fn emit_butcher_parts(
    e: &Enemy,
    root: RigRoot,
    cycle: Fixed,
    push: &impl Fn(&mut Vec<Actor>, RigModelId, Fixed, Pose),
    out: &mut Vec<Actor>,
) {
    let stride = Fixed::sin_rad(cycle);
    let (cleaver_up, cleaver_fwd, cleaver_pitch, cleaver_roll, hook_up, hook_pitch) =
        if e.stagger_timer > Fixed::ZERO {
            (fi(16), fi(4), fi(20), fi(-12), fi(18), fi(14))
        } else if e.state == AiState::Windup {
            // Raises towering butcher cleaver high overhead before bull-rush cleave!
            (fi(35), fi(0), fi(-22), fi(12), fi(28), fi(-16))
        } else if e.state == AiState::Dash {
            // Slashes giant cleaver forward aggressively!
            (fi(22), fi(12), fi(26), fi(-14), fi(22), fi(18))
        } else {
            // Heavy menacing stride counter-swing!
            (
                fi(24) + stride * fi(3),
                fi(4) + stride * fi(4),
                stride * fi(18),
                stride * fi(6),
                fi(23) - stride * fi(2),
                -stride * fi(16),
            )
        };

    let cleaver_pose = root.socket(
        fi(20),
        cleaver_up,
        cleaver_fwd,
        Fixed::ZERO,
        cleaver_pitch,
        cleaver_roll,
    );
    push(out, RigModelId::ButcherCleaver, root.scale, cleaver_pose);

    let hook_pose = root.socket(
        fi(-20),
        hook_up,
        fi(5) - stride * fi(3),
        Fixed::ZERO,
        hook_pitch,
        Fixed::ZERO,
    );
    push(out, RigModelId::ButcherHook, root.scale, hook_pose);
}

fn emit_tyrant_parts(
    game: &Game,
    e: &Enemy,
    root: RigRoot,
    cycle: Fixed,
    clock: u64,
    push: &impl Fn(&mut Vec<Actor>, RigModelId, Fixed, Pose),
    out: &mut Vec<Actor>,
) {
    let stride = Fixed::sin_rad(cycle);
    let recalling_swords = game
        .sim
        .boss_arena
        .planted_swords
        .iter()
        .any(|s| s.active && s.timer <= crate::sim::PLANTED_SWORD_WARN);

    // 1. Towering Crimson-Gold Judgment Greatsword held in right hand!
    let (sw_up, sw_fwd, sw_yaw, sw_pitch, sw_roll) = if e.stagger_timer > Fixed::ZERO {
        (fi(16), fi(5), fi(12), fi(22), fi(-10))
    } else if e.state == AiState::Windup || recalling_swords {
        // Hoists Judgment Greatsword dramatically skyward!
        (fi(36), fi(4), fi(-10), fi(-14), fi(10))
    } else if e.state == AiState::Dash {
        // Sweeping royal cleave forward!
        (fi(24), fi(14), fi(28), fi(24), fi(-16))
    } else {
        (
            fi(22) + stride * fi(2),
            fi(6) + stride * fi(3),
            stride * fi(10),
            fi(10) + stride * fi(10),
            fi(-6),
        )
    };
    let sword_pose = root.socket(fi(23), sw_up, sw_fwd, sw_yaw, sw_pitch, sw_roll);
    push(out, RigModelId::TyrantSword, root.scale, sword_pose);

    // 2. Levitating Royal Crown above Tyrant's horned brow!
    let hover = Fixed::sin_deg(deg_from_clock(clock, 1800)) * fi(2);
    let (cr_up, cr_roll) = if e.stagger_timer > Fixed::ZERO {
        (fi(49), fi(18))
    } else {
        (fi(50) + hover, Fixed::ZERO)
    };
    let crown_pose = root.socket(
        fi(0),
        cr_up,
        fi(2),
        deg_from_clock(clock, 6000),
        Fixed::ZERO,
        cr_roll,
    );
    push(out, RigModelId::TyrantCrown, root.scale, crown_pose);
}

fn emit_deadline_parts(
    e: &Enemy,
    root: RigRoot,
    cycle: Fixed,
    clock: u64,
    push: &impl Fn(&mut Vec<Actor>, RigModelId, Fixed, Pose),
    out: &mut Vec<Actor>,
) {
    // 1. Live Rotating Clock Hands mounted right on the dial hub!
    //    Accelerate in P2/P3, tick crazily backward when BSOD Staggered!
    let speed_div = match e.phase {
        0 => 2400u64,
        1 => 1400u64,
        _ => 850u64,
    };
    let dir = if e.stagger_timer > Fixed::ZERO {
        fi(-1)
    } else {
        fi(1)
    };
    let minute_roll = dir * deg_from_clock(clock, speed_div);
    let hour_roll = dir * deg_from_clock(clock, speed_div * 6);
    let hub_up = fi(29);
    let hub_fwd = fi(9);
    push(
        out,
        RigModelId::DeadlineHandLong,
        root.scale,
        root.socket(
            fi(0),
            hub_up,
            hub_fwd,
            Fixed::ZERO,
            Fixed::ZERO,
            minute_roll,
        ),
    );
    push(
        out,
        RigModelId::DeadlineHandShort,
        root.scale,
        root.socket(
            fi(0),
            hub_up,
            hub_fwd + Fixed::ONE,
            Fixed::ZERO,
            Fixed::ZERO,
            hour_roll,
        ),
    );

    // 2. Flapping Calendar-Page Wings hinged behind the circular clock rim!
    let flap = Fixed::sin_deg(deg_from_clock(clock, if e.phase > 0 { 680 } else { 980 })) * fi(20);
    push(
        out,
        RigModelId::DeadlineWingL,
        root.scale,
        root.socket(fi(-16), fi(32), fi(-6), -flap, Fixed::ZERO, flap * fr(1, 3)),
    );
    push(
        out,
        RigModelId::DeadlineWingR,
        root.scale,
        root.socket(fi(16), fi(32), fi(-6), flap, Fixed::ZERO, -flap * fr(1, 3)),
    );

    // 3. Dual Reaping Scythe Arms sweeping outward on Windup & inward on Dash!
    let sweep = if e.state == AiState::Windup {
        fi(-22)
    } else if e.state == AiState::Dash {
        fi(24)
    } else {
        Fixed::sin_rad(cycle * 2) * fi(14)
    };
    push(
        out,
        RigModelId::DeadlineScytheL,
        root.scale,
        root.socket(
            fi(-19),
            fi(26),
            fi(2),
            -sweep,
            sweep * fr(2, 3),
            Fixed::ZERO,
        ),
    );
    push(
        out,
        RigModelId::DeadlineScytheR,
        root.scale,
        root.socket(fi(19), fi(26), fi(2), sweep, sweep * fr(2, 3), Fixed::ZERO),
    );
}

fn emit_pie_parts(
    game: &Game,
    e: &Enemy,
    root: RigRoot,
    cycle: Fixed,
    clock: u64,
    push: &impl Fn(&mut Vec<Actor>, RigModelId, Fixed, Pose),
    out: &mut Vec<Actor>,
) {
    // 1. Live Spinning 3D Top Holographic Pie synced directly to `sim.boss_arena.pie_angle`!
    let pie_deg = -rad_to_deg(game.sim.boss_arena.pie_angle);
    let hover = Fixed::sin_deg(deg_from_clock(clock, 1300)) * fi(2);
    push(
        out,
        RigModelId::PieHolo,
        root.scale,
        root.world_socket(
            fi(0),
            fi(54) + hover,
            fi(0),
            pie_deg,
            Fixed::ZERO,
            Fixed::ZERO,
        ),
    );

    // 2. Anti-Phase Floating Gantt-Bar Wings flanking left & right!
    let gantt_bob = Fixed::sin_deg(deg_from_clock(clock, 1100)) * fi(4);
    let gantt_yaw = Fixed::cos_deg(deg_from_clock(clock, 1100)) * fi(14);
    push(
        out,
        RigModelId::PieWingL,
        root.scale,
        root.socket(
            fi(-17),
            fi(28) + gantt_bob,
            fi(-2),
            -gantt_yaw,
            Fixed::ZERO,
            Fixed::ZERO,
        ),
    );
    push(
        out,
        RigModelId::PieWingR,
        root.scale,
        root.socket(
            fi(17),
            fi(28) - gantt_bob,
            fi(-2),
            gantt_yaw,
            Fixed::ZERO,
            Fixed::ZERO,
        ),
    );

    // 3. Aiming Crimson Laser-Pointer Scepter jabbing forward during sector sweep!
    let jab = if e.state == AiState::Windup || e.state == AiState::Dash {
        fi(18)
    } else {
        Fixed::sin_rad(cycle * 2) * fi(10)
    };
    push(
        out,
        RigModelId::PieLaser,
        root.scale,
        root.socket(
            fi(21),
            fi(25),
            fi(8),
            Fixed::ZERO,
            fi(12) + jab,
            Fixed::ZERO,
        ),
    );
}

fn emit_golem_parts(
    game: &Game,
    e: &Enemy,
    root: RigRoot,
    cycle: Fixed,
    push: &impl Fn(&mut Vec<Actor>, RigModelId, Fixed, Pose),
    out: &mut Vec<Actor>,
) {
    let stomp = Fixed::sin_rad(cycle);
    let shattering = game.sim.boss_arena.pillar_shatter_warn > Fixed::ZERO;
    let (l_up, r_up, l_fwd, r_fwd, l_pitch, r_pitch) = if e.stagger_timer > Fixed::ZERO {
        (fi(31), fi(31), fi(2), fi(2), fi(14), fi(14))
    } else if e.state == AiState::Windup || shattering {
        // Keep shoulders socket-pinned while hoisting BOTH colossal magma fists high!
        (fi(37), fi(37), fi(6), fi(6), fi(-42), fi(-42))
    } else if e.state == AiState::Dash {
        // Slams both fists forward & low!
        (fi(31), fi(31), fi(8), fi(8), fi(26), fi(26))
    } else {
        // Alternating heavy gorilla stomp!
        (
            fi(34) + stomp * fi(2),
            fi(34) - stomp * fi(2),
            fi(3) + stomp * fi(3),
            fi(3) - stomp * fi(3),
            stomp * fi(20),
            -stomp * fi(20),
        )
    };
    push(
        out,
        RigModelId::GolemFistL,
        root.scale,
        root.socket(fi(-21), l_up, l_fwd, Fixed::ZERO, l_pitch, Fixed::ZERO),
    );
    push(
        out,
        RigModelId::GolemFistR,
        root.scale,
        root.socket(fi(21), r_up, r_fwd, Fixed::ZERO, r_pitch, Fixed::ZERO),
    );
}

fn emit_burnout_parts(
    e: &Enemy,
    root: RigRoot,
    cycle: Fixed,
    clock: u64,
    push: &impl Fn(&mut Vec<Actor>, RigModelId, Fixed, Pose),
    out: &mut Vec<Actor>,
) {
    let trudge = Fixed::sin_rad(cycle);
    let (l_up, r_up, l_fwd, r_fwd, l_pitch, r_pitch) = if e.state == AiState::Windup {
        (fi(36), fi(36), fi(5), fi(5), fi(-38), fi(-38))
    } else if e.state == AiState::Dash {
        (fi(31), fi(31), fi(7), fi(7), fi(24), fi(24))
    } else {
        (
            fi(32) + trudge * fi(2),
            fi(32) - trudge * fi(2),
            fi(3) + trudge * fi(2),
            fi(3) - trudge * fi(2),
            trudge * fi(18),
            -trudge * fi(18),
        )
    };
    push(
        out,
        RigModelId::BurnoutFistL,
        root.scale,
        root.socket(fi(-21), l_up, l_fwd, Fixed::ZERO, l_pitch, Fixed::ZERO),
    );
    push(
        out,
        RigModelId::BurnoutFistR,
        root.scale,
        root.socket(fi(21), r_up, r_fwd, Fixed::ZERO, r_pitch, Fixed::ZERO),
    );
    // Swirling volcanic ash smoke crown rising higher in P2/P3!
    let smoke_spin = deg_from_clock(clock, if e.phase > 0 { 1600 } else { 2600 });
    let smoke_rise = fi(48 + i32::from(e.phase) * 3) + Fixed::sin_deg(smoke_spin * fi(2)) * fi(2);
    push(
        out,
        RigModelId::BurnoutSmoke,
        root.scale,
        root.socket(
            fi(0),
            smoke_rise,
            fi(-2),
            smoke_spin,
            Fixed::ZERO,
            Fixed::ZERO,
        ),
    );
}

fn emit_outage_parts(
    game: &Game,
    e: &Enemy,
    root: RigRoot,
    clock: u64,
    push: &impl Fn(&mut Vec<Actor>, RigModelId, Fixed, Pose),
    out: &mut Vec<Actor>,
) {
    // 1. Continuously spinning crimson Siren Dome (2.5× frantic speed during Blackout!)
    let siren_period = if e.stagger_timer > Fixed::ZERO {
        4800
    } else if game.sim.boss_arena.blackout {
        360
    } else {
        920
    };
    let siren_spin = deg_from_clock(clock, siren_period);
    push(
        out,
        RigModelId::OutageSiren,
        root.scale,
        root.socket(fi(0), fi(42), fi(0), siren_spin, Fixed::ZERO, Fixed::ZERO),
    );

    // 2. 4 Orbiting 3D Pagers revolving in staggered rings around ProdOutage's chassis!
    let base_orbit = deg_from_clock(
        clock,
        if game.sim.boss_arena.blackout {
            1500
        } else {
            2600
        },
    );
    for i in 0..4 {
        let ang = base_orbit + fi(i * 90);
        let r = fi(26);
        let ox = Fixed::cos_deg(ang) * r;
        let ofwd = Fixed::sin_deg(ang) * r;
        let oup = fi(20 + (i % 2) * 14) + Fixed::sin_deg(ang * fi(2)) * fi(4);
        push(
            out,
            RigModelId::OutagePager,
            root.scale,
            root.world_socket(ox, oup, ofwd, -ang, Fixed::ZERO, Fixed::ZERO),
        );
    }
}

fn emit_scope_parts(
    e: &Enemy,
    root: RigRoot,
    cycle: Fixed,
    clock: u64,
    push: &impl Fn(&mut Vec<Actor>, RigModelId, Fixed, Pose),
    out: &mut Vec<Actor>,
) {
    let snap = if matches!(e.state, AiState::Windup | AiState::Dash) {
        fi(16)
    } else {
        Fixed::ZERO
    };
    let h0 = Fixed::sin_deg(deg_from_clock(clock, 950));
    let h1 = Fixed::sin_deg(deg_from_clock(clock + 310, 1120));
    let h2 = Fixed::sin_deg(deg_from_clock(clock + 640, 840));
    // Left, Right & Towering Center Sticky-Note Hydra Heads bobbing & snapping independently!
    push(
        out,
        RigModelId::ScopeHeadGold,
        root.scale,
        root.socket(
            fi(-11) + h0 * fi(2),
            fi(32) + h0 * fi(3),
            fi(6) + snap * fr(1, 3),
            h0 * fi(16),
            snap + h0 * fi(8),
            h0 * fi(10),
        ),
    );
    push(
        out,
        RigModelId::ScopeHeadCyan,
        root.scale,
        root.socket(
            fi(11) - h1 * fi(2),
            fi(32) + h1 * fi(3),
            fi(6) + snap * fr(1, 3),
            -h1 * fi(16),
            snap + h1 * fi(8),
            -h1 * fi(10),
        ),
    );
    push(
        out,
        RigModelId::ScopeHeadEmber,
        root.scale,
        root.socket(
            h2 * fi(3),
            fi(42) + Fixed::sin_rad(cycle * 2) * fi(3),
            fi(10) + snap * fr(1, 2),
            h2 * fi(14),
            snap + h2 * fi(10),
            h2 * fi(8),
        ),
    );
}

fn emit_debt_collector_parts(
    e: &Enemy,
    root: RigRoot,
    cycle: Fixed,
    clock: u64,
    push: &impl Fn(&mut Vec<Actor>, RigModelId, Fixed, Pose),
    out: &mut Vec<Actor>,
) {
    let stride = Fixed::sin_rad(cycle);
    // 1. Towering Red Audit Scythe in right hand!
    let (sc_up, sc_fwd, sc_yaw, sc_pitch) = if e.stagger_timer > Fixed::ZERO {
        (fi(18), fi(4), fi(10), fi(20))
    } else if e.state == AiState::Windup {
        (fi(34), fi(2), fi(-18), fi(-20))
    } else if e.state == AiState::Dash {
        (fi(22), fi(14), fi(26), fi(24))
    } else {
        (
            fi(26) + stride * fi(2),
            fi(6),
            stride * fi(12),
            fi(8) + stride * fi(10),
        )
    };
    push(
        out,
        RigModelId::DebtScythe,
        root.scale,
        root.socket(fi(19), sc_up, sc_fwd, sc_yaw, sc_pitch, Fixed::ZERO),
    );

    // 2. Floating Golden Debt Ledger beside left hand!
    let ledger_bob = Fixed::sin_deg(deg_from_clock(clock, 1200)) * fi(3);
    let ledger_spin = Fixed::sin_deg(deg_from_clock(clock, 2200)) * fi(18);
    push(
        out,
        RigModelId::DebtLedger,
        root.scale,
        root.socket(
            fi(-19),
            fi(24) + ledger_bob,
            fi(8),
            ledger_spin,
            Fixed::ZERO,
            fi(6),
        ),
    );

    // 3. Spinning Golden-Red Audit Seal Halo Crown overhead!
    let halo_spin = deg_from_clock(clock, 2000);
    let halo_bob = Fixed::cos_deg(deg_from_clock(clock, 1500)) * fi(2);
    push(
        out,
        RigModelId::DebtHalo,
        root.scale,
        root.socket(
            fi(0),
            fi(52) + halo_bob,
            fi(0),
            halo_spin,
            Fixed::ZERO,
            Fixed::ZERO,
        ),
    );
}

fn emit_nasdaq_parts(
    game: &Game,
    _e: &Enemy,
    root: RigRoot,
    clock: u64,
    push: &impl Fn(&mut Vec<Actor>, RigModelId, Fixed, Pose),
    out: &mut Vec<Actor>,
) {
    let bull = game.sim.boss_arena.nasdaq_bull;
    let pulse = Fixed::sin_deg(deg_from_clock(clock, 720));
    // Active market regime candle surges tall & pulses brightly while the opposite retracts!
    let (bull_up, bear_up) = if bull {
        (fi(36) + pulse.abs() * fi(5), fi(28) - pulse.abs() * fi(2))
    } else {
        (fi(28) - pulse.abs() * fi(2), fi(36) + pulse.abs() * fi(5))
    };
    push(
        out,
        RigModelId::NasdaqBullCandle,
        root.scale,
        root.socket(
            fi(-9),
            bull_up,
            fi(-2),
            Fixed::ZERO,
            Fixed::ZERO,
            Fixed::ZERO,
        ),
    );
    push(
        out,
        RigModelId::NasdaqBearCandle,
        root.scale,
        root.socket(
            fi(9),
            bear_up,
            fi(-2),
            Fixed::ZERO,
            Fixed::ZERO,
            Fixed::ZERO,
        ),
    );
}

fn emit_void404_parts(
    e: &Enemy,
    root: RigRoot,
    clock: u64,
    push: &impl Fn(&mut Vec<Actor>, RigModelId, Fixed, Pose),
    out: &mut Vec<Actor>,
) {
    // 1. 4 Independently Orbiting Tilted Glitch Shards around the tumbling octahedron!
    let orbit = deg_from_clock(clock, if e.phase > 0 { 1600 } else { 2400 });
    for i in 0..4 {
        let ang = orbit + fi(i * 90 + 45);
        let r = fi(23);
        let ox = Fixed::cos_deg(ang) * r;
        let ofwd = Fixed::sin_deg(ang) * r;
        let oup = fi(24) + Fixed::sin_deg(ang * fi(2)) * fi(10);
        let id = if i % 2 == 0 {
            RigModelId::Void404ShardCyan
        } else {
            RigModelId::Void404ShardMagenta
        };
        let tilt = Fixed::sin_deg(ang) * fi(16);
        push(
            out,
            id,
            root.scale,
            root.world_socket(ox, oup, ofwd, -ang * fi(2), tilt, -tilt),
        );
    }

    // 2. Counter-Rotating Broken Glitch Crown Ring floating above apex!
    let crown_spin = -deg_from_clock(clock, 1800);
    let crown_bob = Fixed::sin_deg(deg_from_clock(clock, 1100)) * fi(2);
    push(
        out,
        RigModelId::Void404Crown,
        root.scale,
        root.world_socket(
            fi(0),
            fi(52) + crown_bob,
            fi(0),
            crown_spin,
            Fixed::ZERO,
            Fixed::ZERO,
        ),
    );
}

fn emit_monolith_parts(
    game: &Game,
    e: &Enemy,
    root: RigRoot,
    clock: u64,
    push: &impl Fn(&mut Vec<Actor>, RigModelId, Fixed, Pose),
    out: &mut Vec<Actor>,
) {
    // Twin Vintage Magnetic Tape Reels spinning on top of the mainframe deck!
    // Accelerate frantically during SQL Grid Lock warning/fire, halt on BSOD Stagger!
    let (spin_l, spin_r) = if e.stagger_timer > Fixed::ZERO {
        (fi(15), fi(-25))
    } else if game.sim.boss_arena.sql_grid.active
        || game.sim.boss_arena.sql_grid.fire_flash > Fixed::ZERO
    {
        (
            deg_from_clock(clock, 320),
            -deg_from_clock(clock, 320) + fi(40),
        )
    } else {
        (
            deg_from_clock(clock, 1300),
            deg_from_clock(clock, 1750) + fi(90),
        )
    };
    push(
        out,
        RigModelId::MonolithReel,
        root.scale,
        root.socket(fi(-10), fi(50), fi(0), spin_l, Fixed::ZERO, Fixed::ZERO),
    );
    push(
        out,
        RigModelId::MonolithReel,
        root.scale,
        root.socket(fi(10), fi(50), fi(0), spin_r, Fixed::ZERO, Fixed::ZERO),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rig_root_socket_matches_facing_axes() {
        // Facing yaw = 0° -> local +right is +X, +up is +Y, +fwd is -Z.
        let root = RigRoot {
            pos: [fi(100), fi(10), fi(200)],
            yaw: Fixed::ZERO,
            pitch: Fixed::ZERO,
            roll: Fixed::ZERO,
            scale: fr(3, 2),
        };
        let p = root.local_to_world(fi(10), fi(20), fi(6));
        assert_eq!(p[0], fi(115));
        assert_eq!(p[1], fi(40));
        assert_eq!(p[2], fi(191));
    }

    #[test]
    fn rig_root_positive_pitch_tilts_top_forward() {
        // Verify positive pitch tilts local +up toward local -z (+fwd), matching Actor::transform.
        let root = RigRoot {
            pos: [Fixed::ZERO; 3],
            yaw: Fixed::ZERO,
            pitch: fi(30),
            roll: Fixed::ZERO,
            scale: Fixed::ONE,
        };
        let top = root.local_to_world(Fixed::ZERO, fi(20), Fixed::ZERO);
        assert!(
            top[1] > fi(16) && top[1] < fi(18),
            "cos(30)*20 ~ 17.3: {:?}",
            top[1]
        );
        assert!(
            top[2] < fi(-9) && top[2] > fi(-11),
            "-sin(30)*20 = -10: {:?}",
            top[2]
        );
    }

    #[test]
    fn rig_stack_cache_is_stable_and_every_boss_emits_articulated_parts() {
        let s1 = rig_stack(RigModelId::KunBall, models::BOSS_SCALE, false);
        let s2 = rig_stack(RigModelId::KunBall, models::BOSS_SCALE, false);
        assert!(core::ptr::eq(s1, s2), "rig_stack must reuse cached stack");
        let sf = rig_stack(RigModelId::KunBall, models::BOSS_SCALE, true);
        assert!(!core::ptr::eq(s1, sf), "hit-flash variant must be distinct");

        let mut app = mirui::prelude::App::headless(1280, 720);
        let save = crate::save::install(&mut app, None);
        let mut game = Game::new(
            mirui::prelude::Signal::new(mirui::core::i18n::Locale::ZhCn),
            save,
        );
        game.sim.phase = crate::sim::Phase::Arena;
        let make = |kind: EnemyId, role: BossRole, state: AiState, anim: Fixed| Enemy {
            uid: 7000,
            kind,
            x: fi(400),
            y: fi(400),
            vx: Fixed::ZERO,
            vy: Fixed::ZERO,
            hp: fi(500),
            max_hp: fi(500),
            radius: kind.def().radius,
            facing: Fixed::ZERO,
            elite: false,
            state,
            state_time: fr(2, 10),
            attack_cd: fi(5),
            hit_flash: Fixed::ZERO,
            burn: Fixed::ZERO,
            burn_dps: Fixed::ZERO,
            chill: Fixed::ZERO,
            anim,
            phase: 1,
            dash_x: Fixed::ZERO,
            dash_y: Fixed::ZERO,
            alive: true,
            boss_role: role,
            posture: Fixed::ZERO,
            stagger_timer: Fixed::ZERO,
            stagger_count: 0,
            dps_window: Fixed::ZERO,
            phase_invuln: Fixed::ZERO,
            charge_combo: 0,
            charge_total: 0,
            prop_ambush: false,
        };

        let multi_part_cases: &[(EnemyId, BossRole, usize)] = &[
            (EnemyId::KunIdol, BossRole::Standard, 1),
            (EnemyId::MilkFrogKing, BossRole::Standard, 1),
            (EnemyId::Butcher, BossRole::Standard, 2),
            (EnemyId::Tyrant, BossRole::Standard, 2),
            (EnemyId::TheDeadline, BossRole::Standard, 6),
            (EnemyId::PieChartOverlord, BossRole::Standard, 4),
            (EnemyId::Golem, BossRole::Standard, 2),
            (EnemyId::TheBurnout, BossRole::Standard, 3),
            (EnemyId::ProdOutage, BossRole::Standard, 5),
            (EnemyId::ScopeCreep, BossRole::Standard, 3),
            (EnemyId::MergeHell, BossRole::Standard, 1),
            (EnemyId::Tyrant, BossRole::DebtCollector, 3),
            (EnemyId::Golem, BossRole::NasdaqBehemoth, 2),
            (EnemyId::TheDeadline, BossRole::Undefined404, 5),
            (EnemyId::Golem, BossRole::LegacyMonolith, 2),
            (EnemyId::Capybara, BossRole::Standard, 1),
        ];
        let mut out = Vec::new();
        for &(kind, role, expected_parts) in multi_part_cases {
            out.clear();
            let e = make(kind, role, AiState::Windup, Fixed::ONE);
            emit_enemy_attachments(&game, &e, &mut out);
            assert_eq!(
                out.len(),
                expected_parts,
                "{kind:?}/{role:?} expected {expected_parts} articulated parts, got {}",
                out.len()
            );
        }

        // Verify keyframe pose switching for KunIdol, MilkFrogKing, Brood & MilkFrog.
        let kun_dribble = enemy_body_actor(
            &game,
            &make(
                EnemyId::KunIdol,
                BossRole::Standard,
                AiState::Chase,
                fr(8, 10),
            ),
        );
        let kun_iron = enemy_body_actor(
            &game,
            &make(
                EnemyId::KunIdol,
                BossRole::Standard,
                AiState::Dash,
                fr(8, 10),
            ),
        );
        assert!(
            !core::ptr::eq(kun_dribble.stack, kun_iron.stack),
            "KunIdol switches to IronShoulder pose"
        );

        let frog_walk = enemy_body_actor(
            &game,
            &make(
                EnemyId::MilkFrogKing,
                BossRole::Standard,
                AiState::Chase,
                fr(8, 10),
            ),
        );
        let frog_laugh = enemy_body_actor(
            &game,
            &make(
                EnemyId::MilkFrogKing,
                BossRole::Standard,
                AiState::Laugh,
                fr(8, 10),
            ),
        );
        let frog_leap = enemy_body_actor(
            &game,
            &make(
                EnemyId::MilkFrogKing,
                BossRole::Standard,
                AiState::Dash,
                fr(8, 10),
            ),
        );
        assert!(
            !core::ptr::eq(frog_walk.stack, frog_laugh.stack),
            "MilkFrogKing switches to BellyLaugh pose"
        );
        assert!(
            !core::ptr::eq(frog_walk.stack, frog_leap.stack),
            "MilkFrogKing switches to Leap pose"
        );

        let brood_a = enemy_body_actor(
            &game,
            &make(
                EnemyId::Brood,
                BossRole::Standard,
                AiState::Chase,
                fr(5, 10),
            ),
        );
        let brood_b = enemy_body_actor(
            &game,
            &make(
                EnemyId::Brood,
                BossRole::Standard,
                AiState::Chase,
                fr(15, 10),
            ),
        );
        assert!(
            !core::ptr::eq(brood_a.stack, brood_b.stack),
            "Brood alternates 6-leg tripod scuttle"
        );

        // Verify hero wielded 3D weapons emit as `hero_part = true` attachments!
        game.sim.weapons.clear();
        for (i, id) in [WeaponId::Sweep, WeaponId::Missile, WeaponId::Fireball]
            .into_iter()
            .enumerate()
        {
            game.sim.weapons.push(crate::sim::WeaponInst {
                def: id,
                tier: 1,
                ring_slot: i as u8,
                cooldown: fr(4, 10),
                cooldown_total: fr(6, 10),
                aim: Fixed::ZERO,
                swing: fr(1, 10),
                swing_dir: Fixed::ONE,
                idle_angle: Fixed::ZERO,
            });
        }
        let hero = HeroFrame::of(&game);
        out.clear();
        emit_hero_attachments(&hero, &game, &mut out);
        assert_eq!(
            out.len(),
            3,
            "hero must emit 1 articulated 3D weapon actor per equipped weapon"
        );
    }
}
