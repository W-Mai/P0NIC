//! The follow camera builds one bounded batch from the visible actor IDs.
//! Both views draw that batch directly into a colour/depth canvas. Tower
//! walls can therefore depth-test each sample. Portraits still use Mirui's
//! retained stage, sharing the same poses, tints and rescaled variants.

use core::cell::Cell;
use std::sync::OnceLock;

use mirui::core::model::ModelHandle;
use mirui::prelude::*;
use mirui::surface::DisplayInfo;
use mirui::ui::ComputedRect;
use mirui_sprite_stack::{
    Camera, Geometry, Pose, PreparedSpriteStack, SparseLevel, StackSample, StackStageCommands,
    StackStageHandle, StackVisual,
};

use crate::data::CharacterId;
use crate::model::{Game, GameHandle, fixed};
use crate::sim::MAX_ENEMIES;
use crate::sim::props::{MAX_PEDESTALS, MAX_PROPS, PropKind};
use crate::view::arena::camera::{self, project, visible_half};
use crate::view::arena::ground::ArenaGround;
use crate::view::models::{self, ModelKind};
use crate::view::mutations::{self, Gait, Look, TINTS};

/// Sentinel uid for the player (enemy uids start at 1).
pub const PLAYER_UID: u32 = u32::MAX;
/// The uid a mutated hero carries in the shared visible list. The list still
/// counts the hero's member, but the ground view and the effects do not know
/// this uid, so the stage keeps the hero's shadow to itself.
pub const MUTATED_UID: u32 = u32::MAX - 1;
/// The hero's parts ride the same list under uids nothing else answers to.
pub(crate) const PART_UID_BASE: u32 = MUTATED_UID - PART_SLOTS as u32;
/// Sentinel uids for active 3D world props (`sim.world_props.props[slot]`).
pub const PROP_UID_BASE: u32 = PART_UID_BASE - MAX_PROPS as u32;
/// Sentinel uids for 3D pedestal plinths (`sim.world_props.pedestals[slot]`).
pub const PEDESTAL_PLINTH_UID_BASE: u32 = PROP_UID_BASE - MAX_PEDESTALS as u32;
/// Sentinel uids for floating 3D pedestal rewards (`sim.world_props.pedestals[slot]`).
pub const PEDESTAL_REWARD_UID_BASE: u32 = PEDESTAL_PLINTH_UID_BASE - MAX_PEDESTALS as u32;
/// Sentinel uids for solid 3D BossArena structures (`StonePillar`, `SupportPillar`, `ServerRack`, `CryoCooler`).
pub const BOSS_NODE_UID_BASE: u32 = PEDESTAL_REWARD_UID_BASE - crate::sim::MAX_BOSS_NODES as u32;
/// Maximum visible 3D world props mounted concurrently inside `CAP`.
const MAX_VISIBLE_PROPS: usize = 96;
/// Maximum visible 3D pedestals mounted concurrently (2 members each: plinth + reward).
const MAX_VISIBLE_PEDESTALS: usize = 8;
/// Maximum simultaneous stage members (player + nearest enemies + office props + hero's parts).
pub const CAP: usize = 192;
/// The hero's own stage members: shadow, base head/back (non-set items),
/// 8 layered set heads, 8 layered set backs, up to 5 orbiters, 6 aura cubes,
/// and 4 pop sparkles (`34 <= 63`, fitting cleanly in `u64` portrait masks).
pub const HERO_PARTS: usize = 34;
/// Actors the stage shows at once, leaving room for the hero's parts inside `CAP`.
const ACTOR_CAP: usize = CAP - HERO_PARTS;

const PART_SHADOW: u8 = 0;
const PART_HEAD: u8 = 1;
const PART_BACK: u8 = 2;
const PART_SET_HEAD: u8 = 3;
const SET_SLOTS: u8 = crate::data::TransformTag::COUNT as u8;
const PART_SET_BACK: u8 = PART_SET_HEAD + SET_SLOTS;
const PART_ORBIT: u8 = PART_SET_BACK + SET_SLOTS;
const ORBIT_SLOTS: u8 = 5;
const PART_AURA: u8 = PART_ORBIT + ORBIT_SLOTS;
const AURA_CUBES: u8 = 6;
const PART_SPARK: u8 = PART_AURA + AURA_CUBES;
const SPARKS: u8 = 4;

const PART_SLOTS: u8 = PART_SPARK + SPARKS;

/// How long the morph pop lasts, in milliseconds.
const POP_MS: u64 = 260;

/// Model slots the variant pool keeps: the heroes first, then the hero's parts,
/// then the enemies.
const HERO_SLOTS: usize = 18;
const PART_MODEL_SLOTS: usize = ACCESSORY_COUNT + AURA_COUNT + 2;
const ENEMY_SLOTS: usize = crate::data::EnemyId::COUNT;
const SPECIAL_BOSS_SLOTS: usize = 4;
const TINT_SLOTS: usize = TINTS.len() + 1;
/// The enemies only ever take two palettes: their own and the hit flash.
const ENEMY_TINTS: usize = 2;
/// Scale buckets, in Q8 steps of `SCALE_STEP` between `SCALE_MIN_Q` and
/// `SCALE_MAX_Q`.
const SCALE_MIN_Q: i32 = 128;
const SCALE_MAX_Q: i32 = 384;
const SCALE_STEP: i32 = 8;
const SCALE_BUCKETS: usize = ((SCALE_MAX_Q - SCALE_MIN_Q) / SCALE_STEP) as usize;
/// The scales an enemy member is drawn at, in Q8: its own size, the hit squash,
/// the bounces, the boss enlargement and the products of the two.
const ENEMY_SCALES: [i32; 7] = [256, 218, 320, 327, 333, 384, 480];
const ENEMY_BUCKETS: usize = ENEMY_SCALES.len();
/// The white a flashing enemy is repainted toward, and how hard.
const FLASH_TINT: [u8; 3] = [255, 255, 255];
const FLASH_STRENGTH: i32 = 128;
/// How far a tint pulls a palette, in 256ths.
const TINT_STRENGTH: i32 = 116;

const HERO_REGION: usize = HERO_SLOTS * TINT_SLOTS * SCALE_BUCKETS;
const PART_REGION: usize = PART_MODEL_SLOTS * SCALE_BUCKETS;
const ENEMY_REGION: usize = ENEMY_SLOTS * ENEMY_TINTS * ENEMY_BUCKETS;
const SPECIAL_BOSS_REGION: usize = SPECIAL_BOSS_SLOTS * ENEMY_TINTS * ENEMY_BUCKETS;
const POOL: usize = HERO_REGION + PART_REGION + ENEMY_REGION + SPECIAL_BOSS_REGION;

/// The shadow disc's own radius, in world units.
const SHADOW_RADIUS: Fixed = Fixed::from_int(20);

/// Smooth the follow camera toward the player and record the viewport rect.
/// Runs in `Normal` (after `step_game`'s `fx.tick`) so the cull sees the same
/// post-shake camera the stage and the vector layers paint with.
#[system(order = Normal)]
pub fn camera_follow(game: model!(Game), grounds: query!(ArenaGround, ComputedRect)) {
    let mut rect = Rect::new(
        Fixed::ZERO,
        Fixed::ZERO,
        Fixed::from_int(1280),
        Fixed::from_int(720),
    );
    if let Some((_, computed)) = grounds.into_iter().next() {
        rect = computed.0;
    }
    game.update(|g| {
        let resized = g.fx.view_rect != rect;
        g.fx.view_rect = rect;
        // A restored game can start paused with no previous camera or batch.
        // Prepare the first frame (and rotations) without advancing gameplay.
        if g.screen != crate::model::Screen::Arena
            || (g.paused && !resized && !g.fx.actors.is_empty())
        {
            return;
        }
        let player = &g.sim.player;
        let target = [fixed(player.x), Fixed::ZERO, fixed(player.y)];
        // Match the on-screen controls, including touch on hybrid devices.
        g.fx.rig.touch = g.input_mode == crate::input::InputMode::Touch;
        // Let the apron come into view at the boundary. The full half-view
        // inset put the hero's feet at the edge and clipped their head,
        // especially after switching from touch to a keyboard or gamepad.
        let inset = if g.fx.rig.touch {
            Fixed::from_ratio(1, 4)
        } else if rect.w.min(rect.h) < Fixed::from_int(360) {
            Fixed::from_ratio(3, 8)
        } else {
            Fixed::HALF
        };
        let free = Fixed::ONE - g.fx.rig.blend().clamp(Fixed::ZERO, Fixed::ONE);
        let cine_relax = (Fixed::ONE
            - g.fx.cine_w.clamp(Fixed::ZERO, Fixed::ONE) * Fixed::from_ratio(45, 100))
            * (Fixed::ONE - g.fx.cine_pitch_blend.clamp(Fixed::ZERO, Fixed::ONE));
        let mut zoom_cam = camera::camera(target);
        zoom_cam.scale = g.fx.rig.zoom().max(Fixed::ONE) * camera::viewport_fov_scale(rect);
        let full_half = visible_half(zoom_cam, rect);
        let half = full_half.map(|extent| extent * inset);
        let dt_ms = g.last_step_ms.clamp(1, 50);
        let (bw, bh) = g.sim.world_bounds();
        let framing = tactical_framing(g, full_half);
        g.fx.airborne = g.sim.mobility() != crate::sim::Mobility::Ground;
        g.fx.follow_framed(
            target,
            framing,
            free * cine_relax,
            [half[0] * free * cine_relax, half[1] * free * cine_relax],
            [bw, bh],
            dt_ms,
        );
        // This tick fired through the camera the player saw at input time.
        // Reproject for the new view so the marker and next shot don't trail
        // a stationary pointer as the player runs.
        if !g.paused
            && g.sim.phase == crate::sim::Phase::Arena
            && g.sim.active.aim_mode == crate::sim::AimMode::Manual
        {
            g.update_manual_aim();
        }
        let (visible, count) = visible_set(g);
        g.fx.visible = visible;
        g.fx.visible_count = count;
        cast::prepare(g);
    });
}

/// Zero-allocation tactical framing analyzer ("大框套小框" upgraded):
/// - Priority 1: Live non-phantom Boss centroid (opposing-side framing).
/// - Priority 2: Concentration-gated mob pack bias (pulls gently toward one-sided
///   waves; returns to centered when surrounded so 360° bullets stay readable).
/// - Priority 3: Subtle manual-aim cursor peek, clamped inside the Player Safe-Box.
fn tactical_framing(g: &Game, full_half: [Fixed; 2]) -> camera::FramingSpec {
    use crate::data::EnemyBehavior;
    use crate::sim::{AimMode, BossRole, Phase};
    let (px, py) = (g.sim.player.x, g.sim.player.y);
    let mut boss_sx = 0.0_f32;
    let mut boss_sy = 0.0_f32;
    let mut boss_n = 0_u32;
    let mut mob_ux = 0.0_f32;
    let mut mob_uy = 0.0_f32;
    let mut mob_w_sum = 0.0_f32;

    if g.sim.phase == Phase::Arena {
        for e in &g.sim.enemies {
            if !e.alive || !g.sim.tower.live_at(e.x, e.y) {
                continue;
            }
            let def = e.kind.def();
            let is_boss =
                (def.boss || e.boss_role != BossRole::Standard) && e.boss_role != BossRole::Phantom;
            if is_boss {
                boss_sx += e.x.to_f32();
                boss_sy += e.y.to_f32();
                boss_n += 1;
                continue;
            }
            if boss_n > 0 {
                continue;
            }
            let dx = (e.x - px).to_f32();
            let dy = (e.y - py).to_f32();
            let dist = dx.hypot(dy);
            if !(36.0..=480.0).contains(&dist) {
                continue;
            }
            let base_w = if e.elite {
                4.0_f32
            } else if matches!(
                def.behavior,
                EnemyBehavior::Shooter
                    | EnemyBehavior::Charger
                    | EnemyBehavior::Turret
                    | EnemyBehavior::Cackler
                    | EnemyBehavior::Clock(_)
            ) {
                2.0_f32
            } else {
                1.0_f32
            };
            let dist_w = 1.0 / (1.0 + dist * 0.0035);
            let w = base_w * dist_w;
            mob_ux += (dx / dist) * w;
            mob_uy += (dy / dist) * w;
            mob_w_sum += w;
        }
    }

    let boss = (boss_n > 0).then(|| {
        let inv = 1.0 / (boss_n as f32);
        [
            Fixed::from_f32(boss_sx * inv),
            Fixed::from_f32(boss_sy * inv),
        ]
    });

    let mob_bias = if boss.is_none() && mob_w_sum >= 1.5 {
        let mag = mob_ux.hypot(mob_uy);
        let concentration = mag / mob_w_sum;
        if concentration > 0.30 && mag > 1e-4 {
            let t = ((concentration - 0.30) / 0.42).clamp(0.0, 1.0);
            let gain = t * t * (3.0 - 2.0 * t);
            [
                Fixed::from_f32((mob_ux / mag) * gain),
                Fixed::from_f32((mob_uy / mag) * gain),
            ]
        } else {
            [Fixed::ZERO; 2]
        }
    } else {
        [Fixed::ZERO; 2]
    };

    let manual_aim =
        (!g.paused && g.sim.phase == Phase::Arena && g.sim.active.aim_mode == AimMode::Manual)
            .then_some([g.sim.active.manual_aim_x, g.sim.active.manual_aim_y]);

    camera::compute_framing(camera::FramingInput {
        player: [px, py],
        boss,
        mob_bias,
        manual_aim,
        view_half: full_half,
        touch: g.fx.rig.touch,
    })
}

/// The hero's parts this frame, as a bitmask over the part slots.
/// During `Cine::Transform { tag }`, all previously worn sets stay mounted from
/// frame 0 while ONLY `tag`'s new modules fly in across Stages 1..3!
fn wanted_parts(game: &Game) -> u64 {
    if !game.sim.player.alive && !game.aftermath.falling() {
        return 0;
    }
    let look = hero_look(game);
    let assembling = match game.cine {
        crate::model::Cine::Transform { tag } => Some((tag, game.cine_ms)),
        _ => None,
    };
    // The stage only draws the shadow the ground view has let go of.
    let mut wanted = if ground_shadows_hero(game) {
        0u64
    } else {
        1u64 << PART_SHADOW
    };
    if look.transformations == 0 {
        if look.head.is_some() {
            wanted |= 1u64 << PART_HEAD;
        }
        if look.back.is_some() {
            wanted |= 1u64 << PART_BACK;
        }
    } else {
        for tag in crate::data::TransformTag::ALL {
            let idx = tag as usize;
            let is_new = assembling.is_some_and(|(t, _)| t == tag);
            let ms = assembling.map_or(u32::MAX, |(_, m)| m);
            if look.set_heads[idx].is_some()
                && (!is_new || ms >= crate::model::TRANSFORM_HEAD_START_MS)
            {
                wanted |= 1u64 << (PART_SET_HEAD + idx as u8);
            }
            if look.set_backs[idx].is_some()
                && (!is_new || ms >= crate::model::TRANSFORM_BACK_START_MS)
            {
                wanted |= 1u64 << (PART_SET_BACK + idx as u8);
            }
        }
    }
    for index in 0..ORBIT_SLOTS {
        let i = usize::from(index);
        if look.orbit_ring[i].is_some() {
            let is_new = assembling.is_some_and(|(t, _)| look.orbit_tags[i] == Some(t));
            let ms = assembling.map_or(u32::MAX, |(_, m)| m);
            if !is_new || ms >= crate::model::TRANSFORM_ORBIT_START_MS {
                wanted |= 1u64 << (PART_ORBIT + index);
            }
        }
    }
    for index in 0..AURA_CUBES {
        let i = usize::from(index);
        if look.aura_cubes[i].is_some() {
            let is_new = assembling.is_some_and(|(t, _)| look.aura_tags[i] == Some(t));
            let ms = assembling.map_or(u32::MAX, |(_, m)| m);
            if !is_new || ms >= crate::model::TRANSFORM_ORBIT_START_MS {
                wanted |= 1u64 << (PART_AURA + index);
            }
        }
    }
    if pop(game.clock_ms, game.sim.items.len() as u32) > Fixed::ZERO
        || assembling.is_some_and(|(_, ms)| transform_beat_pop(ms) > Fixed::ZERO)
    {
        for index in 0..SPARKS {
            wanted |= 1u64 << (PART_SPARK + index);
        }
    }
    wanted
}

/// Outward sparkle pop (`1 -> 0`) triggered at each of the 3 transformation lock-in beats.
fn transform_beat_pop(ms: u32) -> Fixed {
    const BEATS: [(u32, u32); 3] = [
        (crate::model::TRANSFORM_HEAD_LOCK_MS, 240),
        (crate::model::TRANSFORM_BACK_LOCK_MS, 240),
        (crate::model::TRANSFORM_ORBIT_LOCK_MS, 320),
    ];
    let mut best = Fixed::ZERO;
    for (start, dur) in BEATS {
        if ms >= start && ms < start + dur {
            let p = Fixed::ONE - Fixed::from_ratio((ms - start) as i32, dur as i32);
            best = best.max(p);
        }
    }
    best
}

fn ease_out_cubic(t: Fixed) -> Fixed {
    let u = (Fixed::ONE - t).clamp(Fixed::ZERO, Fixed::ONE);
    Fixed::ONE - u * u * u
}

fn segment_progress(ms: u32, start: u32, end: u32) -> Fixed {
    if ms <= start {
        Fixed::ZERO
    } else if ms >= end {
        Fixed::ONE
    } else {
        Fixed::from_ratio((ms - start) as i32, (end - start) as i32)
    }
}

/// The nearest on-screen enemies, capped at `ACTOR_CAP`, plus the hero while the
/// ground view is the one drawing its shadow.
pub fn visible_set(game: &Game) -> ([u32; CAP], usize) {
    let mut out = [0u32; CAP];
    let mut count = 0;
    if game.sim.player.alive || game.aftermath.falling() {
        out[0] = if ground_shadows_hero(game) {
            PLAYER_UID
        } else {
            MUTATED_UID
        };
        count = 1;
    }
    let cam = game.fx.camera();
    let flat = camera::is_flat(cam);
    let half = visible_half(cam, game.fx.view_rect);
    let px = fixed(game.sim.player.x);
    let pz = fixed(game.sim.player.y);
    let mut candidates = [(0u32, Fixed::MAX); MAX_ENEMIES];
    let mut n = 0;
    for enemy in game.sim.enemies.iter().take(MAX_ENEMIES) {
        if !enemy.alive || !game.sim.tower.live_at(enemy.x, enemy.y) {
            continue;
        }
        let ex = fixed(enemy.x);
        let ez = fixed(enemy.y);
        if flat {
            // Keep a generous world margin so giant bosses do not pop in/out
            // abruptly at the viewport border during camera pans.
            let margin = Fixed::from_int(72);
            if (ex - cam.center[0]).abs() > half[0] + margin
                || (ez - cam.center[2]).abs() > half[1] + margin
            {
                continue;
            }
        } else {
            // Yaw and perspective turn the visible ground into a wedge, so the
            // cull asks the projection instead of a world rectangle.
            let head = models::enemy_height(enemy);
            if !actor_in_view(cam, game.fx.view_rect, ex, ez, head) {
                continue;
            }
        }
        let dx = ex - px;
        let dz = ez - pz;
        candidates[n] = (enemy.uid, dx * dx + dz * dz);
        n += 1;
    }
    // Insertion sort by distance (nearest first); fixed storage, no allocation.
    for i in 1..n {
        let key = candidates[i];
        let mut j = i;
        while j > 0 && candidates[j - 1].1 > key.1 {
            candidates[j] = candidates[j - 1];
            j -= 1;
        }
        candidates[j] = key;
    }
    // Gather nearest on-screen 3D room props and pedestals first so we know
    // exactly how many stage slots remain for enemies inside `ACTOR_CAP`.
    let mut prop_cands = [(0u32, Fixed::MAX); MAX_PROPS];
    let mut prop_n = 0;
    for (idx, prop) in game.sim.world_props.props.iter().enumerate() {
        if !prop.active || !game.sim.tower.live_at(prop.x, prop.y) {
            continue;
        }
        let ex = fixed(prop.x);
        let ez = fixed(prop.y);
        if flat {
            let margin = Fixed::from_int(84);
            if (ex - cam.center[0]).abs() > half[0] + margin
                || (ez - cam.center[2]).abs() > half[1] + margin
            {
                continue;
            }
        } else {
            let model = models::prop_model(prop.kind);
            let head = Fixed::from_int(i32::from(model.layers))
                * Fixed::from_ratio(model.stack.spacing_q8(), 256);
            if !actor_in_view(cam, game.fx.view_rect, ex, ez, head) {
                continue;
            }
        }
        let dx = ex - px;
        let dz = ez - pz;
        prop_cands[prop_n] = (PROP_UID_BASE + idx as u32, dx * dx + dz * dz);
        prop_n += 1;
    }
    for i in 1..prop_n {
        let key = prop_cands[i];
        let mut j = i;
        while j > 0 && prop_cands[j - 1].1 > key.1 {
            prop_cands[j] = prop_cands[j - 1];
            j -= 1;
        }
        prop_cands[j] = key;
    }
    let keep_props = prop_n.min(MAX_VISIBLE_PROPS);

    let mut ped_cands = [(0usize, Fixed::MAX); MAX_PEDESTALS];
    let mut ped_n = 0;
    for (idx, ped) in game.sim.world_props.pedestals.iter().enumerate() {
        if !game.sim.pedestal_visible(ped) {
            continue;
        }
        let ex = fixed(ped.x);
        let ez = fixed(ped.y);
        if flat {
            let margin = Fixed::from_int(84);
            if (ex - cam.center[0]).abs() > half[0] + margin
                || (ez - cam.center[2]).abs() > half[1] + margin
            {
                continue;
            }
        } else if !actor_in_view(cam, game.fx.view_rect, ex, ez, Fixed::from_int(44)) {
            continue;
        }
        let dx = ex - px;
        let dz = ez - pz;
        ped_cands[ped_n] = (idx, dx * dx + dz * dz);
        ped_n += 1;
    }
    for i in 1..ped_n {
        let key = ped_cands[i];
        let mut j = i;
        while j > 0 && ped_cands[j - 1].1 > key.1 {
            ped_cands[j] = ped_cands[j - 1];
            j -= 1;
        }
        ped_cands[j] = key;
    }
    let keep_peds = ped_n.min(MAX_VISIBLE_PEDESTALS);
    let mut bnode_cands = [0usize; crate::sim::MAX_BOSS_NODES];
    let mut bnode_n = 0usize;
    for (idx, node) in game.sim.boss_arena.nodes.iter().enumerate() {
        if !node.active
            || !game.sim.tower.live_at(node.x, node.y)
            || boss_node_prop_kind(node.kind).is_none()
        {
            continue;
        }
        let ex = fixed(node.x);
        let ez = fixed(node.y);
        if flat {
            let margin = Fixed::from_int(84);
            if (ex - cam.center[0]).abs() > half[0] + margin
                || (ez - cam.center[2]).abs() > half[1] + margin
            {
                continue;
            }
        } else if !actor_in_view(cam, game.fx.view_rect, ex, ez, Fixed::from_int(44)) {
            continue;
        }
        bnode_cands[bnode_n] = idx;
        bnode_n += 1;
    }
    let prop_slots = keep_props + keep_peds * 2 + bnode_n;
    let enemy_budget = ACTOR_CAP.saturating_sub(prop_slots);

    for &(uid, _) in &candidates[..n] {
        if count >= enemy_budget {
            break;
        }
        out[count] = uid;
        count += 1;
    }
    for &(uid, _) in &prop_cands[..keep_props] {
        if count >= ACTOR_CAP {
            break;
        }
        out[count] = uid;
        count += 1;
    }
    for &(idx, _) in &ped_cands[..keep_peds] {
        if count + 2 > ACTOR_CAP {
            break;
        }
        out[count] = PEDESTAL_PLINTH_UID_BASE + idx as u32;
        out[count + 1] = PEDESTAL_REWARD_UID_BASE + idx as u32;
        count += 2;
    }
    for &idx in &bnode_cands[..bnode_n] {
        if count >= ACTOR_CAP {
            break;
        }
        out[count] = BOSS_NODE_UID_BASE + idx as u32;
        count += 1;
    }
    // The hero's parts are members too, and every member has a uid in the list
    // the ground and the effects read.
    if game.sim.player.alive || game.aftermath.falling() {
        let wanted = wanted_parts(game);
        for slot in 0..PART_SLOTS {
            if wanted & (1u64 << slot) != 0 && count < CAP {
                out[count] = PART_UID_BASE + u32::from(slot);
                count += 1;
            }
        }
    }
    (out, count)
}

/// Whether the ground view still draws the hero's shadow: it does while the
/// hero is the size and gait it started the run with.
fn ground_shadows_hero(game: &Game) -> bool {
    let look = hero_look(game);
    look.scale == Fixed::ONE && look.gait == Gait::Walk
}

/// Whether an actor of the given height reaches into the view: its feet or its
/// head projects inside the frame, with a margin for the body's width.
fn actor_in_view(cam: Camera, view: Rect, x: Fixed, z: Fixed, head: Fixed) -> bool {
    let margin = Fixed::from_int(96);
    let inside = |pt: Point| {
        pt.x >= view.x - margin
            && pt.x <= view.x + view.w + margin
            && pt.y >= view.y - margin
            && pt.y <= view.y + view.h + margin
    };
    // A hidden midpoint says nothing about a raised head or a shoulder
    // outside the wall's silhouette. Let the pixel depth test decide.
    project(cam, view, [x, Fixed::ZERO, z]).is_some_and(inside)
        || project(cam, view, [x, head, z]).is_some_and(inside)
}

mod cast;
mod flat;
mod perspective;
mod shell;
pub(super) use cast::{Actor, ActorPass};

fn actor_visual(game: &Game, uid: u32) -> Actor {
    if (PROP_UID_BASE..PART_UID_BASE).contains(&uid) {
        return world_prop_visual(game, (uid - PROP_UID_BASE) as usize);
    }
    if (PEDESTAL_PLINTH_UID_BASE..PROP_UID_BASE).contains(&uid) {
        return pedestal_plinth_visual(game, (uid - PEDESTAL_PLINTH_UID_BASE) as usize);
    }
    if (PEDESTAL_REWARD_UID_BASE..PEDESTAL_PLINTH_UID_BASE).contains(&uid) {
        return pedestal_reward_visual(game, (uid - PEDESTAL_REWARD_UID_BASE) as usize);
    }
    if (BOSS_NODE_UID_BASE..PEDESTAL_REWARD_UID_BASE).contains(&uid) {
        return boss_node_visual(game, (uid - BOSS_NODE_UID_BASE) as usize);
    }
    let Some(e) = game.sim.enemies.iter().find(|e| e.uid == uid && e.alive) else {
        return retired_part_visual(0);
    };
    let kind = ModelKind::Enemy(e.kind);
    let role = e.boss_role;
    let pulse = game.fx.impacts.get(uid);
    let (cycle, [dx, dy], squash) =
        pulse.map_or((e.anim, [Fixed::ZERO; 2], Fixed::ZERO), |p| p.pose(e.anim));
    let (mut bob, mut roll, _, sy) =
        gait(kind, cycle, squash, e.state == crate::sim::AiState::Laugh);
    if e.kind.flies() {
        bob += Fixed::from_int(6) + Fixed::sin_rad(cycle) * 2;
    }
    let elite = e.elite && !e.kind.def().boss && role == crate::sim::BossRole::Standard;
    let is_boss = e.kind.def().boss || role != crate::sim::BossRole::Standard;
    let phase_scale = if is_boss {
        Fixed::ONE + Fixed::from_ratio(i32::from(e.phase) * 3, 100)
    } else {
        Fixed::ONE
    };
    let bloat_scale = if e.kind == crate::data::EnemyId::ScopeCreep
        && role == crate::sim::BossRole::Standard
    {
        (e.radius / e.kind.def().radius.max(Fixed::ONE)).clamp(Fixed::ONE, Fixed::from_ratio(5, 4))
    } else {
        Fixed::ONE
    };
    let mut scale = models::enemy_scale(e) * sy * phase_scale * bloat_scale;
    let mut stagger_dx = Fixed::ZERO;
    if is_boss && e.stagger_timer > Fixed::ZERO {
        // BSOD Stagger electric micro-tremor jitter!
        let jit = if ((game.clock_ms / 45) & 1) == 0 {
            2
        } else {
            -2
        };
        stagger_dx = Fixed::from_int(jit);
    }
    let tower_spawning = game.sim.tower.active
        && !is_boss
        && !e.prop_ambush
        && e.state == crate::sim::AiState::Spawning;
    if tower_spawning {
        let p = (e.state_time / crate::sim::enemies::TOWER_SPAWN_TELEGRAPH)
            .clamp(Fixed::ZERO, Fixed::ONE);
        scale = scale * (Fixed::from_ratio(42, 100) + Fixed::from_ratio(58, 100) * p);
        bob += (Fixed::ONE - p) * Fixed::from_int(10);
    }
    let frog_inhaling = is_boss
        && role == crate::sim::BossRole::Standard
        && e.kind == crate::data::EnemyId::MilkFrogKing
        && game.sim.frog_inhale_active();
    let frog_inhale_p = if frog_inhaling {
        game.sim.frog_inhale_progress()
    } else {
        Fixed::ZERO
    };
    if frog_inhaling {
        // Squat slightly & vibrate with cheek pressure right before the laugh eruption!
        bob -= frog_inhale_p * Fixed::from_int(3);
        if frog_inhale_p > Fixed::from_ratio(65, 100) {
            let jit = if ((game.clock_ms / 40) & 1) == 0 {
                1
            } else {
                -1
            };
            stagger_dx += Fixed::from_int(jit);
        }
    }
    if is_boss && e.state == crate::sim::AiState::Windup {
        // Coil crouch before bull-rush charge or frog leap!
        bob -= Fixed::from_int(if e.kind == crate::data::EnemyId::MilkFrogKing {
            4
        } else {
            2
        });
    } else if is_boss
        && e.kind == crate::data::EnemyId::MilkFrogKing
        && e.state == crate::sim::AiState::Dash
    {
        // Grand MilkFrog true vertical parabolic hop-leap arc!
        let p = (e.state_time / crate::sim::enemies::BOSS_CHARGE_DURATION)
            .clamp(Fixed::ZERO, Fixed::ONE);
        bob += Fixed::sin_rad(p * Fixed::PI) * Fixed::from_int(44);
    } else if is_boss && e.state == crate::sim::AiState::Blink {
        // Phase-out levitation and flicker as boss teleports to rift.
        bob += Fixed::from_int(6);
        let shrink =
            (e.state_time / crate::sim::enemies::BOSS_BLINK_WINDUP).clamp(Fixed::ZERO, Fixed::ONE);
        scale = scale * (Fixed::ONE - shrink * Fixed::from_ratio(3, 10));
    }
    // The 404 morph has no hit event. Keep its own short flash.
    let telegraph_flash = is_boss
        && ((e.state == crate::sim::AiState::Windup && ((game.clock_ms / 85) & 1) == 0)
            || (e.state == crate::sim::AiState::Blink && ((game.clock_ms / 55) & 1) == 0)
            || (e.stagger_timer > Fixed::ZERO && ((game.clock_ms / 95) & 3) == 0));
    let flashing = pulse.is_some_and(|p| p.bright())
        || telegraph_flash
        || (tower_spawning && ((game.clock_ms / 75) & 1) == 0)
        || (role == crate::sim::BossRole::Undefined404 && e.hit_flash > Fixed::from_ratio(21, 100));
    // Undefined404 real 3D model morphing: opens as the 404 hypercube, flashes
    // back to the hypercube briefly during each morph glitch, and otherwise
    // manifests the morphed defeated boss's real 3D voxel model!
    let stack = if frog_inhaling && frog_inhale_p >= Fixed::from_ratio(1, 16) {
        frog_inhale_stack(frog_inhale_p, flashing)
    } else if role == crate::sim::BossRole::Undefined404
        && game.sim.boss_arena.undefined_shift_idx > 0
        && e.hit_flash <= Fixed::from_ratio(14, 100)
    {
        enemy_stack(e.kind, scale, flashing)
    } else {
        enemy_role_stack(e.kind, role, scale, flashing && !elite)
    };
    let mut yaw = facing_yaw(e.facing);
    match role {
        crate::sim::BossRole::Undefined404 => {
            // Levitating cyber-anomaly slowly spins and hovers eerily above ground.
            let phase = Fixed::from_int((game.clock_ms % 3600) as i32) * Fixed::from_ratio(1, 10);
            yaw = phase;
            bob += Fixed::from_int(4)
                + Fixed::sin_deg(phase * Fixed::from_int(2)) * Fixed::from_int(3);
            roll = Fixed::sin_deg(phase) * Fixed::from_int(6);
        }
        crate::sim::BossRole::DebtCollector => {
            let phase = Fixed::from_int((game.clock_ms % 1800) as i32) * Fixed::from_ratio(1, 5);
            bob += Fixed::from_int(2) + Fixed::sin_deg(phase) * Fixed::from_int(2);
        }
        crate::sim::BossRole::LegacyMonolith => {
            // Heavy monolithic server spire hums with low tectonic vibration.
            let phase = Fixed::from_int((game.clock_ms % 2400) as i32) * Fixed::from_ratio(3, 20);
            bob += Fixed::sin_deg(phase).abs() * Fixed::from_ratio(3, 2);
        }
        _ => {}
    }
    let mut actor = Actor::new(
        stack,
        Pose {
            position: [e.x + dx + stagger_dx, bob, e.y + dy],
            yaw,
            pitch: Fixed::ZERO,
            roll,
        },
    )
    .with_enemy(e.kind);
    if elite {
        actor.palette = &models::ELITE_COLORS[usize::from(flashing)];
    }
    actor
}

/// One interactive 3D voxel room prop (desk, server rack, battery, coffee
/// machine, pillar, shopkeeper counter, elevator portal, glitch rift, closet).
fn world_prop_visual(game: &Game, slot: usize) -> Actor {
    let Some(prop) = game.sim.world_props.props.get(slot).filter(|p| p.active) else {
        return retired_part_visual(0);
    };
    let variant = if prop.kind == PropKind::StonePillar {
        let h = (prop.x.to_int().wrapping_mul(31))
            ^ (prop.y.to_int().wrapping_mul(17))
            ^ (i32::from(prop.room_id).wrapping_mul(13));
        match h.rem_euclid(8) {
            0 | 1 => 0, // 25% plain industrial bumper
            2..=4 => 1, // 37.5% Poster A (MilkFrog / Doge)
            _ => 2,     // 37.5% Poster B (This Is Fine / Hazard)
        }
    } else {
        0
    };
    let model = models::prop_model_variant(prop.kind, variant);
    let mut x = fixed(prop.x);
    let mut y = Fixed::ZERO;
    let z = fixed(prop.y);
    let mut yaw = match prop.facing {
        1 => Fixed::ZERO,
        2 => Fixed::from_int(-90),
        3 => Fixed::from_int(180),
        4 => Fixed::from_int(90),
        _ => Fixed::ZERO,
    };
    let mut flash = Fixed::ZERO;

    match prop.kind {
        k if prop.facing == 0
            && game.sim.tower.active
            && (k.furnishing() || k == PropKind::CubicleDesk) =>
        {
            // Turn furniture into its aisle, including on mirrored wings.
            let room = game
                .sim
                .tower
                .rooms
                .get(usize::from(prop.room_id))
                .copied()
                .unwrap_or_default();
            let (cx, cy) = room.center_world();
            let dx = prop.x - cx;
            let dy = prop.y - cy;
            let side = dx.abs() * i32::from(room.h) > dy.abs() * i32::from(room.w);
            yaw = Fixed::from_int(if side {
                if dx > Fixed::ZERO { 90 } else { -90 }
            } else if dy < Fixed::ZERO {
                180
            } else {
                0
            });
        }
        PropKind::ExplosiveBattery if prop.timer > Fixed::ZERO => {
            // Primed lithium battery rattles and flashes brightly before blast!
            let phase = (game.clock_ms / 55) as i32;
            let jitter = if phase % 2 == 0 {
                Fixed::from_int(2)
            } else {
                Fixed::from_int(-2)
            };
            x += jitter;
            y = Fixed::from_int((phase.abs() % 2) * 2);
            if (game.clock_ms / 85).is_multiple_of(2) {
                flash = Fixed::from_ratio(85, 100);
            }
        }
        PropKind::GlitchRift => {
            // Hidden 5F/404 crystal rift hovers and slowly rotates in place.
            let spin = Fixed::from_int(((game.clock_ms / 16) as i32 + slot as i32 * 40) % 360);
            y = Fixed::from_int(4) + Fixed::sin_deg(spin * 2) * Fixed::from_int(3);
            yaw = spin;
        }
        PropKind::Shopkeeper => {
            // Subtle idle bob + flash when the player hits him during robbery.
            let breath = Fixed::from_int((game.clock_ms / 14) as i32 % 360);
            y = Fixed::sin_deg(breath).abs() * Fixed::from_ratio(3, 2);
            if prop.hits > 0 && (game.clock_ms / 120).is_multiple_of(4) {
                flash = Fixed::from_ratio(35, 100);
            }
        }
        _ => {}
    }

    Actor::new(
        model.stack,
        Pose {
            position: [x, y, z],
            yaw,
            pitch: Fixed::ZERO,
            roll: Fixed::ZERO,
        },
    )
    .with_flash(flash)
}

/// 3D obsidian & neon altar plinth under an active world pedestal.
fn pedestal_plinth_visual(game: &Game, slot: usize) -> Actor {
    let Some(ped) = game
        .sim
        .world_props
        .pedestals
        .get(slot)
        .filter(|p| p.active)
    else {
        return retired_part_visual(0);
    };
    Actor::new(
        models::pedestal_model().stack,
        Pose {
            position: [fixed(ped.x), Fixed::ZERO, fixed(ped.y)],
            yaw: Fixed::ZERO,
            pitch: Fixed::ZERO,
            roll: Fixed::ZERO,
        },
    )
}

/// Map solid BossArena structures onto existing 3D voxel prop sculptures so
/// Golem/Butcher pillars, ProdOutage server racks, and Burnout cryo coolers
/// render as true depth-sorted 3D voxel objects on the arena stage!
const fn boss_node_prop_kind(kind: crate::sim::BossNodeKind) -> Option<PropKind> {
    use crate::sim::BossNodeKind;
    match kind {
        BossNodeKind::StonePillar | BossNodeKind::SupportPillar => Some(PropKind::StonePillar),
        BossNodeKind::ServerRack => Some(PropKind::LootServerBlue),
        BossNodeKind::CryoCooler => Some(PropKind::CryoTank),
        _ => None,
    }
}

/// One solid 3D voxel BossArena structure mounted on the stage.
fn boss_node_visual(game: &Game, slot: usize) -> Actor {
    use crate::sim::BossNodeKind;
    let Some(node) = game.sim.boss_arena.nodes.get(slot).filter(|n| n.active) else {
        return retired_part_visual(0);
    };
    let Some(prop_kind) = boss_node_prop_kind(node.kind) else {
        return retired_part_visual(0);
    };
    let model = match node.kind {
        BossNodeKind::ServerRack if node.aux < Fixed::ONE => models::server_rack_burning_model(),
        BossNodeKind::ServerRack => models::server_rack_online_model(),
        _ => models::prop_model(prop_kind),
    };
    let mut x = fixed(node.x);
    let mut y = Fixed::ZERO;
    let mut z = fixed(node.y);
    let mut flash = Fixed::ZERO;
    let mut roll = Fixed::ZERO;
    match node.kind {
        BossNodeKind::StonePillar if game.sim.boss_arena.pillar_shatter_warn > Fixed::ZERO => {
            // Escalating rapid seismic tremor & crimson-hot fracture pulse before Golem shatters the cover!
            let prog = (Fixed::ONE
                - (game.sim.boss_arena.pillar_shatter_warn / crate::sim::PILLAR_SHATTER_WARN))
                .clamp(Fixed::ZERO, Fixed::ONE);
            let tick = ((game.clock_ms / 24) as usize).wrapping_add(slot * 7);
            let amp = Fixed::from_ratio(9, 10) + prog * Fixed::from_ratio(22, 10);
            x += if (tick & 1) == 0 { amp } else { -amp };
            z += if (tick & 2) == 0 {
                amp * Fixed::HALF
            } else {
                -amp * Fixed::HALF
            };
            let lean = Fixed::from_int(2) + prog * Fixed::from_int(4);
            roll = if (tick & 2) == 0 { lean } else { -lean };
            let strobe_div = if prog > Fixed::from_ratio(65, 100) {
                38
            } else {
                72
            };
            if ((game.clock_ms / strobe_div) + slot as u64).is_multiple_of(2) {
                flash = Fixed::from_ratio(16, 100) + prog * Fixed::from_ratio(44, 100);
            }
        }
        BossNodeKind::ServerRack if node.aux < Fixed::ONE => {
            // Subtle thermal tremor + rare short-circuit flicker so the charred
            // molten 3D voxel chassis reads cleanly without flat white washout.
            let tick = ((game.clock_ms / 70) as usize).wrapping_add(slot * 5);
            if tick.is_multiple_of(7) {
                x += if tick.is_multiple_of(2) {
                    Fixed::from_ratio(1, 2)
                } else {
                    -Fixed::from_ratio(1, 2)
                };
                roll = if tick.is_multiple_of(14) {
                    Fixed::from_int(2)
                } else {
                    -Fixed::from_int(2)
                };
            }
            if tick.is_multiple_of(11) {
                flash = Fixed::from_ratio(16, 100);
            }
        }
        BossNodeKind::CryoCooler => {
            let phase = Fixed::from_int(((game.clock_ms / 14) as i32 + slot as i32 * 60) % 360);
            y = Fixed::sin_deg(phase).abs() * Fixed::from_ratio(3, 2);
        }
        _ => {}
    }
    Actor::new(
        model.stack,
        Pose {
            position: [x, y, z],
            yaw: Fixed::ZERO,
            pitch: Fixed::ZERO,
            roll,
        },
    )
    .with_flash(flash)
}

/// Levitating, rotating 3D reward model hovering above its pedestal plinth.
fn pedestal_reward_visual(game: &Game, slot: usize) -> Actor {
    let Some(ped) = game
        .sim
        .world_props
        .pedestals
        .get(slot)
        .filter(|p| p.active)
    else {
        return retired_part_visual(0);
    };
    let prop = models::offer_prop(ped.kind);
    let phase = ((game.clock_ms / 8) as i32 + slot as i32 * 53) % 360;
    let bob = Fixed::sin_deg(Fixed::from_int(phase * 2 % 360)) * Fixed::from_int(3);
    let mut visual = Actor::new(
        prop.model.stack,
        Pose {
            position: [fixed(ped.x), Fixed::from_int(21) + bob, fixed(ped.y)],
            yaw: Fixed::from_int(phase),
            pitch: Fixed::ZERO,
            roll: Fixed::ZERO,
        },
    );
    if let Some(palette) = prop.palette {
        visual.palette = palette;
    }
    visual
}

/// Where the hero stands this frame and what it wears: everything the body and
/// its parts are placed from. The arena builds one from the sim; the results
/// portrait builds its own at the origin.
struct HeroFrame {
    x: Fixed,
    z: Fixed,
    /// Sim facing in radians; the stage yaw follows from it.
    facing: Fixed,
    character: CharacterId,
    look: Look,
    motion: Motion,
    /// Degrees the orbiters and the aura ring have turned.
    spin: Fixed,
    /// The morph pop, for the sparkles.
    pop: Fixed,
    flash: Fixed,
    /// Invulnerability blink pulse synced across hero body & worn accessories.
    invuln_flash: Fixed,
    blink_hidden: bool,
    /// Active `Cine::Transform` elapsed milliseconds & target set (drives additive piece-by-piece assembly).
    transform_ms: Option<u32>,
    transform_tag: Option<crate::data::TransformTag>,
}

impl HeroFrame {
    /// The hero in the arena: where the sim says it is, walking its gait.
    fn of(game: &Game) -> Self {
        let mut look = hero_look(game);
        let player = &game.sim.player;
        let mut pop = pop(game.clock_ms, game.sim.items.len() as u32);
        let mut flash = fixed(player.hurt_flash);
        let mut invuln_flash = Fixed::ZERO;
        let mut blink_hidden = false;
        let mut facing = player.facing;
        let (transform_tag, transform_ms) = match game.cine {
            crate::model::Cine::Transform { tag } => (Some(tag), Some(game.cine_ms)),
            _ => (None, None),
        };
        if let (Some(tag), Some(ms)) = (transform_tag, transform_ms) {
            // Preserve previously worn sets' scale & tint until the NEW set's
            // Back Chassis locks on at `TRANSFORM_BACK_LOCK_MS`!
            if ms < crate::model::TRANSFORM_BACK_LOCK_MS {
                let prev_xforms = look.transformations & !tag.bit();
                let prev_look = mutations::look_for_hero_layered(
                    &game.sim.items,
                    &game.sim.weapons,
                    prev_xforms,
                    game.sim.tainted,
                    None,
                );
                look.tint = prev_look.tint;
                look.scale = prev_look.scale;
            }
            let beat_pop = transform_beat_pop(ms);
            pop = pop.max(beat_pop);
            // Crisp white lock-in impact flash on every module snap.
            flash =
                flash.max((beat_pop * Fixed::from_ratio(85, 100)).clamp(Fixed::ZERO, Fixed::ONE));
            // Face cleanly toward the orbiting showcase camera (-PI/2 faces south/+front)
            // with a gentle heroic sway so face, headgear, wings/cape, and orbiters all shine.
            let sway = Fixed::sin_deg(Fixed::from_int((ms / 12) as i32 % 360))
                * Fixed::from_ratio(22, 100);
            facing = -Fixed::PI * Fixed::HALF + sway;
        }
        let mut motion = hero_motion(look.gait, player.walk_cycle, pop, flash);
        if game.sim.mobility() != crate::sim::Mobility::Ground {
            let air = hero_motion(
                Gait::Float,
                Fixed::from_int((game.clock_ms % 3200) as i32) * Fixed::PI / 800,
                pop,
                flash,
            );
            let remaining = game.sim.flight_left();
            let amount = if remaining > Fixed::ZERO {
                ((crate::sim::FLIGHT_DURATION - remaining) * 4)
                    .min(remaining * 3)
                    .clamp(Fixed::ZERO, Fixed::ONE)
            } else {
                Fixed::ONE
            };
            let extra = if game.sim.mobility() == crate::sim::Mobility::Flight {
                Fixed::from_int(12)
            } else {
                Fixed::ZERO
            };
            // A timed lift starts and ends at hover height if the hero owns
            // both types of gear. Never dip to the walking gait mid-air.
            if game.sim.base_mobility() == crate::sim::Mobility::Hover {
                motion.bob = air.bob;
                motion.roll = air.roll;
            }
            motion.bob += (air.bob + extra - motion.bob) * amount;
            motion.hover = motion.bob;
            motion.roll += (air.roll - motion.roll) * amount;
        }
        if game.aftermath.falling() {
            // Keep the full loadout together through the impact, then let the
            // silhouette fold in before the last pixels leave the ground.
            let ms = game.aftermath.elapsed_ms;
            let fall = segment_progress(ms, 85, crate::model::Aftermath::FALL_MS);
            let fold = fall * fall;
            let recoil = Fixed::sin_rad(fall * Fixed::PI);
            look.scale = look.scale * (Fixed::ONE - fold * Fixed::HALF);
            motion.roll += fold * 28;
            motion.bob = motion.bob * (Fixed::ONE - fall) + recoil * 5;
            motion.hover = motion.bob;
            flash = (Fixed::ONE - segment_progress(ms, 25, 180)).max(fold);
        }
        if let Some(ms) = transform_ms {
            // Subtle heroic levitation during the assembly showcase + recoil bounce on snap.
            let lift_in = ease_out_cubic(segment_progress(ms, 0, 420));
            let lift_out = Fixed::ONE
                - segment_progress(
                    ms,
                    crate::model::TRANSFORM_HOLD_END_MS,
                    crate::model::TRANSFORM_CINE_MS,
                );
            let hover_env = lift_in.min(lift_out);
            motion.bob += Fixed::from_int(5) * hover_env;
            motion.hover += Fixed::from_int(5) * hover_env;
            let beat_pop = transform_beat_pop(ms);
            if beat_pop > Fixed::ZERO {
                motion.squash = (motion.squash
                    * (Fixed::ONE - beat_pop * Fixed::from_ratio(12, 100)))
                .max(Fixed::from_ratio(82, 100));
            }
        }
        if player.invuln > Fixed::ZERO && transform_ms.is_none() && !game.aftermath.falling() {
            if player.hurt_flash > Fixed::from_ratio(18, 100) {
                // Crisp full impact flash right on taking a hit.
                invuln_flash = Fixed::from_ratio(85, 100);
                flash = Fixed::ONE;
            } else if player.invuln <= Fixed::from_ratio(25, 100) {
                // Final 0.25s: accelerate blink cadence to telegraph i-frames ending.
                let slot = game.clock_ms % 96;
                if slot < 38 {
                    blink_hidden = true;
                } else {
                    invuln_flash = Fixed::from_ratio(86, 100);
                    flash = flash.max(invuln_flash);
                }
            } else {
                // Main i-frame window: clear retro blink (hidden -> white flash -> normal).
                let slot = game.clock_ms % 140;
                if slot < 44 {
                    blink_hidden = true;
                } else if slot < 100 {
                    invuln_flash = Fixed::from_ratio(72, 100);
                    flash = flash.max(invuln_flash);
                }
            }
        } else if game.sim.active.decoy.active
            && transform_ms.is_none()
            && !game.aftermath.falling()
        {
            // DecoyDummy stealth cloak: crisp phantom ghost flicker while the decoy holds aggro!
            let slot = game.clock_ms % 120;
            if slot < 38 {
                blink_hidden = true;
            } else {
                invuln_flash = Fixed::from_ratio(42, 100);
                flash = flash.max(invuln_flash);
            }
        }
        Self {
            x: fixed(player.x),
            z: fixed(player.y),
            facing,
            character: game.sim.config.character,
            look,
            motion,
            spin: Fixed::from_int((game.clock_ms / 6) as i32 % 360),
            pop,
            flash: flash.clamp(Fixed::ZERO, Fixed::ONE),
            invuln_flash,
            blink_hidden,
            transform_ms,
            transform_tag,
        }
    }
}

/// World-space crown elevation (`y`) of the player hero including model height,
/// walk/hover/flight lift, scale, and worn headgear so overhead readouts float
/// tightly above the hero's head in both top-down and third-person views.
pub(crate) fn hero_crown_height(game: &Game) -> Fixed {
    let frame = HeroFrame::of(game);
    let hero = models::model(ModelKind::Player(frame.character));
    let spacing = Fixed::from_ratio(hero.stack.spacing_q8(), 256);
    let body_top = Fixed::from_int(i32::from(hero.layers)) * spacing * frame.look.scale;
    let hat_extra = if frame.look.head.is_some() || frame.look.transformations != 0 {
        Fixed::from_int(5)
    } else {
        Fixed::ZERO
    };
    frame.motion.bob + body_top + hat_extra
}

/// The hero itself: its model at the look's scale, in the look's tint, moving
/// the look's gait.
fn body_stack(frame: &HeroFrame) -> Actor {
    let model = models::model(ModelKind::Player(frame.character));
    let stack = variant(
        model,
        hero_slot(frame.character),
        frame.look.scale * frame.motion.squash,
        frame.look.tint,
    );
    Actor::new(
        stack,
        Pose {
            position: [frame.x, frame.motion.bob, frame.z],
            yaw: facing_yaw(frame.facing),
            pitch: Fixed::ZERO,
            roll: frame.motion.roll,
        },
    )
    .with_flash(frame.flash)
    .with_hidden(frame.blink_hidden)
}

fn part_stack(frame: &HeroFrame, slot: u8) -> Actor {
    let look = &frame.look;
    let hero = models::model(ModelKind::Player(frame.character));
    let spacing = Fixed::from_ratio(hero.stack.spacing_q8(), 256);
    let height = Fixed::from_int(i32::from(hero.layers)) * spacing * look.scale;
    let radius = hero.radius * look.scale;
    let motion = &frame.motion;
    let [x, z] = [frame.x, frame.z];
    let (fwd_x, fwd_z) = (Fixed::cos_rad(frame.facing), Fixed::sin_rad(frame.facing));
    let yaw = facing_yaw(frame.facing);
    let spin = frame.spin;

    let mut part_flash = Fixed::ZERO;
    let (model, model_slot, pose, scale) = if slot == PART_SHADOW {
        // The shadow shrinks as the hero leaves the ground.
        let lift = (motion.hover / Fixed::from_int(16)).clamp(Fixed::ZERO, Fixed::from_ratio(1, 2));
        (
            models::shadow_model(),
            HERO_SLOTS + SHADOW_SLOT,
            Pose {
                position: [x, Fixed::ZERO, z],
                yaw: Fixed::ZERO,
                pitch: Fixed::ZERO,
                roll: Fixed::ZERO,
            },
            look.scale * hero.radius / SHADOW_RADIUS * (Fixed::ONE - lift),
        )
    } else if slot == PART_HEAD || slot == PART_BACK || (PART_SET_HEAD..PART_ORBIT).contains(&slot)
    {
        let (is_head, set_idx, part) = if slot == PART_HEAD {
            (true, None, look.head)
        } else if slot == PART_BACK {
            (false, None, look.back)
        } else if slot < PART_SET_BACK {
            let ti = usize::from(slot - PART_SET_HEAD);
            (true, Some(ti), look.set_heads[ti])
        } else {
            let ti = usize::from(slot - PART_SET_BACK);
            (false, Some(ti), look.set_backs[ti])
        };
        let Some(part) = part else {
            return retired_part_visual(slot);
        };
        let (up, out) = part.mount_layered(look.transformations);
        let mut px = x + fwd_x * out * look.scale;
        let mut py = motion.bob + height * up;
        let mut pz = z + fwd_z * out * look.scale;
        let mut pyaw = yaw;
        let animate_this = frame.transform_ms.is_some()
            && frame
                .transform_tag
                .is_some_and(|t| set_idx == Some(t as usize));
        if animate_this && let Some(ms) = frame.transform_ms {
            if is_head {
                let e = ease_out_cubic(segment_progress(
                    ms,
                    crate::model::TRANSFORM_HEAD_START_MS,
                    crate::model::TRANSFORM_HEAD_LOCK_MS,
                ));
                let rem = Fixed::ONE - e;
                py += rem * Fixed::from_int(58);
                pyaw += rem * Fixed::from_int(360);
                if (crate::model::TRANSFORM_HEAD_LOCK_MS
                    ..crate::model::TRANSFORM_HEAD_LOCK_MS + 180)
                    .contains(&ms)
                {
                    part_flash = Fixed::ONE
                        - Fixed::from_ratio(
                            (ms - crate::model::TRANSFORM_HEAD_LOCK_MS) as i32,
                            180,
                        );
                }
            } else {
                let e = ease_out_cubic(segment_progress(
                    ms,
                    crate::model::TRANSFORM_BACK_START_MS,
                    crate::model::TRANSFORM_BACK_LOCK_MS,
                ));
                let rem = Fixed::ONE - e;
                px -= fwd_x * rem * Fixed::from_int(52);
                py += rem * Fixed::from_int(26);
                pz -= fwd_z * rem * Fixed::from_int(52);
                pyaw += rem * Fixed::from_int(180);
                if (crate::model::TRANSFORM_BACK_LOCK_MS
                    ..crate::model::TRANSFORM_BACK_LOCK_MS + 180)
                    .contains(&ms)
                {
                    part_flash = Fixed::ONE
                        - Fixed::from_ratio(
                            (ms - crate::model::TRANSFORM_BACK_LOCK_MS) as i32,
                            180,
                        );
                }
            }
        }
        let worn_count = look.transformations.count_ones();
        let armor_scale = if worn_count >= 3 {
            (look.scale * Fixed::from_ratio(74, 100)).min(Fixed::from_ratio(92, 100))
        } else if worn_count == 2 {
            (look.scale * Fixed::from_ratio(86, 100)).min(Fixed::from_ratio(102, 100))
        } else {
            look.scale.min(Fixed::from_ratio(112, 100))
        };
        (
            models::accessory_model(part),
            HERO_SLOTS + usize::from(part as u8),
            Pose {
                position: [px, py, pz],
                yaw: pyaw,
                pitch: Fixed::ZERO,
                roll: motion.roll,
            },
            armor_scale,
        )
    } else if slot < PART_AURA {
        let index = usize::from(slot - PART_ORBIT);
        let Some(part) = look.orbit_ring.get(index).copied().flatten() else {
            return retired_part_visual(slot);
        };
        let worn_count = look.transformations.count_ones();
        let step_deg = 360 / i32::from(look.orbit_count.max(1));
        let mut phase = Fixed::from_int(index as i32 * step_deg) + spin;
        let extra_ring = (i32::from(look.orbit_count).saturating_sub(3)) * 4;
        let mut ring = radius + Fixed::from_int(14 + extra_ring);
        let mut lift = Fixed::ZERO;
        let animate_this = frame.transform_ms.is_some()
            && frame.transform_tag.is_some()
            && look.orbit_tags[index] == frame.transform_tag;
        if animate_this && let Some(ms) = frame.transform_ms {
            let e = ease_out_cubic(segment_progress(
                ms,
                crate::model::TRANSFORM_ORBIT_START_MS,
                crate::model::TRANSFORM_ORBIT_LOCK_MS,
            ));
            let rem = Fixed::ONE - e;
            ring += rem * Fixed::from_int(62);
            lift += rem * Fixed::from_int(28);
            phase += rem * Fixed::from_int(240);
            if (crate::model::TRANSFORM_ORBIT_LOCK_MS..crate::model::TRANSFORM_ORBIT_LOCK_MS + 220)
                .contains(&ms)
            {
                part_flash = Fixed::ONE
                    - Fixed::from_ratio((ms - crate::model::TRANSFORM_ORBIT_LOCK_MS) as i32, 220);
            }
        }
        let (s, c) = (Fixed::sin_deg(phase), Fixed::cos_deg(phase));
        let orbit_scale = if worn_count >= 2 {
            (look.scale * Fixed::from_ratio(80, 100)).min(Fixed::from_ratio(96, 100))
        } else {
            look.scale.min(Fixed::from_ratio(108, 100))
        };
        (
            models::accessory_model(part),
            HERO_SLOTS + usize::from(part as u8),
            Pose {
                position: [
                    x + c * ring,
                    motion.bob + height * Fixed::from_ratio(45, 100) + lift,
                    z + s * ring,
                ],
                yaw: phase,
                pitch: Fixed::ZERO,
                roll: Fixed::ZERO,
            },
            orbit_scale,
        )
    } else if slot < PART_AURA + AURA_CUBES {
        let index = usize::from(slot - PART_AURA);
        let Some(aura) = look.aura_cubes[index] else {
            return retired_part_visual(slot);
        };
        let phase = Fixed::from_int(index as i32 * 60) - spin;
        let (s, c) = (Fixed::sin_deg(phase), Fixed::cos_deg(phase));
        let mut ring = radius + Fixed::from_int(9);
        let animate_this = frame.transform_ms.is_some()
            && frame.transform_tag.is_some()
            && look.aura_tags[index] == frame.transform_tag;
        if animate_this && let Some(ms) = frame.transform_ms {
            let e = ease_out_cubic(segment_progress(
                ms,
                crate::model::TRANSFORM_ORBIT_START_MS,
                crate::model::TRANSFORM_ORBIT_LOCK_MS,
            ));
            ring = ring * (Fixed::from_ratio(2, 10) + Fixed::from_ratio(8, 10) * e);
        }
        let aura_scale = (look.scale * Fixed::from_ratio(72, 100)).min(Fixed::from_ratio(88, 100));
        (
            models::aura_model(aura),
            HERO_SLOTS + ACCESSORY_COUNT + usize::from(aura as u8),
            Pose {
                position: [x + c * ring, Fixed::from_int(4), z + s * ring],
                yaw: phase,
                pitch: Fixed::ZERO,
                roll: Fixed::ZERO,
            },
            aura_scale,
        )
    } else {
        // The morph pop's sparkles fly outward and shrink as the pop runs out.
        let index = slot - PART_SPARK;
        let left = frame.pop;
        let phase = Fixed::from_int(i32::from(index) * 90 + 45);
        let (s, c) = (Fixed::sin_deg(phase), Fixed::cos_deg(phase));
        let out = radius + Fixed::from_int(4) + (Fixed::ONE - left) * Fixed::from_int(18);
        (
            models::sparkle_model(),
            HERO_SLOTS + SHADOW_SLOT + 1,
            Pose {
                position: [
                    x + c * out,
                    motion.bob + height * Fixed::from_ratio(60, 100),
                    z + s * out,
                ],
                yaw: phase,
                pitch: Fixed::ZERO,
                roll: Fixed::ZERO,
            },
            Fixed::ONE + left * Fixed::from_ratio(40, 100),
        )
    };
    let sync_blink = slot != PART_SHADOW && slot < PART_ORBIT;
    if sync_blink {
        part_flash = part_flash.max(frame.invuln_flash);
    }
    Actor::new(variant(model, model_slot, scale, None), pose)
        .with_flash(part_flash.clamp(Fixed::ZERO, Fixed::ONE))
        .with_hidden(sync_blink && frame.blink_hidden)
}

/// Off-screen placeholder for a part slot whose item was just sold or replaced
/// before `reconcile` despawns its entity on the `Normal` system pass.
fn retired_part_visual(_slot: u8) -> Actor {
    Actor::new(
        models::sparkle_model().stack,
        Pose {
            position: [
                Fixed::from_int(-10_000),
                Fixed::from_int(-10_000),
                Fixed::from_int(-10_000),
            ],
            yaw: Fixed::ZERO,
            pitch: Fixed::ZERO,
            roll: Fixed::ZERO,
        },
    )
}

/// How many accessory and aura models the part slots cover.
const ACCESSORY_COUNT: usize = mutations::Accessory::COUNT;
const AURA_COUNT: usize = 4;
/// Part-slot offset of the shadow and the sparkle inside the part models.
const SHADOW_SLOT: usize = ACCESSORY_COUNT + AURA_COUNT;

/// Rescaled, retinted copies of the stage's stacks, one per model, tint and
/// scale bucket, built on first use and kept for the rest of the run.
static VARIANTS: OnceLock<Box<[OnceLock<&'static PreparedSpriteStack<'static>>]>> = OnceLock::new();

/// The stack a mutated member is drawn from: `model` at `scale`, in `tint`.
fn variant(
    model: &'static models::VoxelModel,
    slot: usize,
    scale: Fixed,
    tint: Option<[u8; 3]>,
) -> &'static PreparedSpriteStack<'static> {
    let bucket =
        ((scale.to_bits() - SCALE_MIN_Q) / SCALE_STEP).clamp(0, SCALE_BUCKETS as i32 - 1) as usize;
    let scale_q = SCALE_MIN_Q + bucket as i32 * SCALE_STEP;
    let tint_slot = tint
        .and_then(|tint| TINTS.iter().position(|known| *known == tint))
        .map_or(0, |index| index + 1);
    let index = if slot < HERO_SLOTS {
        (slot * TINT_SLOTS + tint_slot) * SCALE_BUCKETS + bucket
    } else {
        HERO_REGION + (slot - HERO_SLOTS) * SCALE_BUCKETS + bucket
    };
    pooled(index, model, scale_q, tint, TINT_STRENGTH)
}

/// The stack an enemy member is drawn from, honoring special/hidden boss
/// sculptures (`DebtCollector`, `NasdaqBehemoth`, `Undefined404`).
pub fn enemy_role_stack(
    kind: crate::data::EnemyId,
    role: crate::sim::BossRole,
    scale: Fixed,
    flash: bool,
) -> &'static PreparedSpriteStack<'static> {
    let Some(special_slot) = models::special_boss_slot(role) else {
        return enemy_stack(kind, scale, flash);
    };
    let model = models::enemy_model(kind, role);
    let wanted = scale.to_bits();
    let bucket = ENEMY_SCALES
        .iter()
        .enumerate()
        .min_by_key(|(_, scale_q)| (*scale_q - wanted).abs())
        .map_or(0, |(bucket, _)| bucket);
    let scale_q = ENEMY_SCALES[bucket];
    let tint = if flash { Some(FLASH_TINT) } else { None };
    let index = HERO_REGION
        + PART_REGION
        + ENEMY_REGION
        + (special_slot * ENEMY_TINTS + usize::from(flash)) * ENEMY_BUCKETS
        + bucket;
    let strength = if flash { FLASH_STRENGTH } else { TINT_STRENGTH };
    pooled(index, model, scale_q, tint, strength)
}

/// The stack an enemy member is drawn from: its own at its own size with no
/// flash, a resampled copy at any other scale, and a white-tinted copy while it
/// flashes.
pub fn enemy_stack(
    kind: crate::data::EnemyId,
    scale: Fixed,
    flash: bool,
) -> &'static PreparedSpriteStack<'static> {
    let model = models::model(ModelKind::Enemy(kind));
    let wanted = scale.to_bits();
    let bucket = ENEMY_SCALES
        .iter()
        .enumerate()
        .min_by_key(|(_, scale_q)| (*scale_q - wanted).abs())
        .map_or(0, |(bucket, _)| bucket);
    let scale_q = ENEMY_SCALES[bucket];
    let tint = if flash { Some(FLASH_TINT) } else { None };
    let slot = crate::data::EnemyId::ALL
        .iter()
        .position(|id| *id == kind)
        .unwrap_or(0);
    let index = HERO_REGION
        + PART_REGION
        + (slot * ENEMY_TINTS + usize::from(flash)) * ENEMY_BUCKETS
        + bucket;
    let strength = if flash { FLASH_STRENGTH } else { TINT_STRENGTH };
    pooled(index, model, scale_q, tint, strength)
}

/// The pool behind both: a model's own stack when nothing about it changed, a
/// cached copy otherwise.
fn pooled(
    index: usize,
    model: &'static models::VoxelModel,
    scale_q: i32,
    tint: Option<[u8; 3]>,
    strength: i32,
) -> &'static PreparedSpriteStack<'static> {
    if scale_q == 256 && tint.is_none() {
        return model.stack;
    }
    let pool = VARIANTS.get_or_init(|| {
        (0..POOL)
            .map(|_| OnceLock::new())
            .collect::<Vec<_>>()
            .into_boxed_slice()
    });
    pool[index].get_or_init(|| build_variant(model, scale_q, tint, strength))
}

/// Cached horizontally-puffed voxel stacks for `MilkFrogKing`'s cheek-inflate vacuum inhale
/// (`1.06× -> 1.12× -> 1.18× -> 1.24×` horizontal width relative to `BOSS_SCALE = 384`,
/// keeping height compact so the cheeks visibly balloon sideways before the laugh roar!).
const FROG_PUFF_XY: [i32; 4] = [407, 430, 453, 476];
const FROG_PUFF_Z: [i32; 4] = [384, 380, 376, 372];
static FROG_PUFF_VARIANTS: OnceLock<[OnceLock<&'static PreparedSpriteStack<'static>>; 8]> =
    OnceLock::new();

fn frog_inhale_stack(progress: Fixed, flash: bool) -> &'static PreparedSpriteStack<'static> {
    let bucket = ((progress * Fixed::from_int(4)).to_int()).clamp(0, 3) as usize;
    let index = bucket * 2 + usize::from(flash);
    let pool = FROG_PUFF_VARIANTS.get_or_init(|| core::array::from_fn(|_| OnceLock::new()));
    pool[index].get_or_init(|| {
        let model = models::model(ModelKind::Enemy(crate::data::EnemyId::MilkFrogKing));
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

/// One rescaled stack. The stage-only viewport draws a member one world unit
/// per cell, so a bigger member is the same sculpt spread over a bigger grid:
/// every destination cell takes the colour of the source cell it sits on.
fn build_variant(
    model: &'static models::VoxelModel,
    scale_q: i32,
    tint: Option<[u8; 3]>,
    strength: i32,
) -> &'static PreparedSpriteStack<'static> {
    build_anisotropic_variant(model, scale_q, scale_q, tint, strength)
}

fn build_anisotropic_variant(
    model: &'static models::VoxelModel,
    scale_xy_q: i32,
    scale_z_q: i32,
    tint: Option<[u8; 3]>,
    strength: i32,
) -> &'static PreparedSpriteStack<'static> {
    let src = model.stack;
    let [w, d, h] = src.extent();
    let grow_xy = |v: u16| ((i32::from(v) * scale_xy_q + 128) / 256).max(1) as u16;
    let grow_z = |v: u16| ((i32::from(v) * scale_z_q + 128) / 256).max(1) as u16;
    let [w2, d2, h2] = [grow_xy(w), grow_xy(d), grow_z(h)];
    let level = src.levels()[0];
    let mut scratch = vec![EMPTY; usize::from(w) * usize::from(d)];
    let mut offsets: Vec<usize> = Vec::with_capacity(usize::from(h2) + 1);
    let mut samples: Vec<StackSample> = Vec::new();
    offsets.push(0);
    for z in 0..h2 {
        let sz = usize::from(z) * usize::from(h) / usize::from(h2);
        scratch.fill(EMPTY);
        if let Some(layer) = level.layer(sz) {
            for sample in layer {
                scratch[usize::from(sample.y) * usize::from(w) + usize::from(sample.x)] =
                    sample.color;
            }
        }
        for y in 0..d2 {
            let sy = usize::from(y) * usize::from(d) / usize::from(d2);
            for x in 0..w2 {
                let sx = usize::from(x) * usize::from(w) / usize::from(w2);
                let color = scratch[sy * usize::from(w) + sx];
                if color != EMPTY {
                    samples.push(StackSample {
                        x: x as u8,
                        y: y as u8,
                        color,
                    });
                }
            }
        }
        offsets.push(samples.len());
    }
    let palette: &'static [[u8; 4]] = match tint {
        Some(tint) => {
            let keep = 256 - strength;
            let tinted: Vec<[u8; 4]> = src
                .palette()
                .iter()
                .enumerate()
                .map(|(slot, rgba)| {
                    // Leave the baked outline and contact AO dark during a hit.
                    if strength == FLASH_STRENGTH && slot >= 32 {
                        return *rgba;
                    }
                    let mix = |a: u8, b: u8| {
                        ((u32::from(a) * keep as u32 + u32::from(b) * strength as u32) / 256) as u8
                    };
                    [
                        mix(rgba[0], tint[0]),
                        mix(rgba[1], tint[1]),
                        mix(rgba[2], tint[2]),
                        255,
                    ]
                })
                .collect();
            Box::leak(tinted.into_boxed_slice())
        }
        None => src.palette(),
    };
    let offsets: &'static [usize] = Box::leak(offsets.into_boxed_slice());
    let samples: &'static [StackSample] = Box::leak(samples.into_boxed_slice());
    let level = SparseLevel::new(1, offsets, samples).expect("a resampled level is still valid");
    let levels: &'static [SparseLevel<'static>] = Box::leak(vec![level].into_boxed_slice());
    let stack = PreparedSpriteStack::new(
        [w2, d2, h2],
        [i32::from(w2) * 128, i32::from(d2) * 128, 0],
        src.spacing_q8(),
        palette,
        levels,
    )
    .expect("a rescaled copy of a baked stack is still valid");
    Box::leak(Box::new(stack))
}

/// Marks an empty cell in the resample scratch.
const EMPTY: u8 = 0xff;

/// The pool slot a hero's model takes.
fn hero_slot(character: CharacterId) -> usize {
    CharacterId::ALL
        .iter()
        .position(|id| *id == character)
        .unwrap_or(0)
}

/// The hero's look, folded once per frame and shared by every part that reads it.
fn hero_look(game: &Game) -> Look {
    #[derive(Clone, Copy)]
    struct LookCache {
        clock: u64,
        items: u32,
        weapons: u32,
        xforms: u8,
        tainted: bool,
        latest: Option<crate::data::TransformTag>,
        look: Look,
    }
    const IDLE: LookCache = LookCache {
        clock: u64::MAX,
        items: 0,
        weapons: 0,
        xforms: 0,
        tainted: false,
        latest: None,
        look: Look {
            scale: Fixed::ONE,
            tint: None,
            gait: Gait::Walk,
            head: None,
            back: None,
            orbit: [None; 3],
            aura: None,
            transformations: 0,
            set_heads: [None; crate::data::TransformTag::COUNT],
            set_backs: [None; crate::data::TransformTag::COUNT],
            orbit_ring: [None; 5],
            orbit_tags: [None; 5],
            orbit_count: 3,
            aura_cubes: [None; 6],
            aura_tags: [None; 6],
        },
    };
    thread_local! {
        static CACHED: Cell<LookCache> = const { Cell::new(IDLE) };
    }
    CACHED.with(|slot| {
        let cached = slot.get();
        let visible_xforms = game.sim.transformations & !game.pending_transform_queue;
        let now_latest = match game.cine {
            crate::model::Cine::Transform { tag } => Some(tag),
            _ => game.latest_transform,
        };
        let (now_items, now_weapons, now_xforms, now_tainted) = (
            game.sim.items.len() as u32,
            game.sim.weapons.len() as u32,
            visible_xforms,
            game.sim.tainted,
        );
        if cached.clock == game.clock_ms
            && cached.items == now_items
            && cached.weapons == now_weapons
            && cached.xforms == now_xforms
            && cached.tainted == now_tainted
            && cached.latest == now_latest
        {
            return cached.look;
        }
        let look = mutations::look_for_hero_layered(
            &game.sim.items,
            &game.sim.weapons,
            now_xforms,
            now_tainted,
            now_latest,
        );
        slot.set(LookCache {
            clock: game.clock_ms,
            items: now_items,
            weapons: now_weapons,
            xforms: now_xforms,
            tainted: now_tainted,
            latest: now_latest,
            look,
        });
        look
    })
}

/// The morph pop: 1 at the moment the item count changes, easing to 0 over
/// `POP_MS`. The first count the stage sees arms it without popping.
fn pop(clock_ms: u64, items: u32) -> Fixed {
    #[derive(Clone, Copy)]
    struct Morph {
        items: u32,
        at_ms: u64,
        armed: bool,
    }
    const IDLE: Morph = Morph {
        items: 0,
        at_ms: 0,
        armed: false,
    };
    thread_local! {
        static MORPH: Cell<Morph> = const { Cell::new(IDLE) };
    }
    MORPH.with(|slot| {
        let mut morph = slot.get();
        if morph.items != items {
            let armed = morph.armed;
            morph = Morph {
                items,
                at_ms: if armed { clock_ms } else { 0 },
                armed: true,
            };
            slot.set(morph);
        }
        if !morph.armed || morph.at_ms == 0 {
            return Fixed::ZERO;
        }
        let elapsed = clock_ms.saturating_sub(morph.at_ms);
        if elapsed >= POP_MS {
            Fixed::ZERO
        } else {
            Fixed::from_ratio((POP_MS - elapsed) as i32, POP_MS as i32)
        }
    })
}

/// How the hero stands in the air this frame.
struct Motion {
    bob: Fixed,
    roll: Fixed,
    /// One scale for the whole body: a stack's cell size is the only scale the
    /// stage-only viewport reads, so a squash and a stretch meet in the middle.
    squash: Fixed,
    /// Height above the ground, which is what shrinks the shadow.
    hover: Fixed,
}

/// The gait the look asks for, plus the hurt squash and the morph pop.
fn hero_motion(gait: Gait, cycle: Fixed, pop: Fixed, flash: Fixed) -> Motion {
    let (bob, roll, sx, sy) = match gait {
        Gait::Walk => (
            Fixed::sin_rad(cycle).abs() * Fixed::from_ratio(3, 2),
            Fixed::ZERO,
            Fixed::ONE,
            Fixed::ONE,
        ),
        Gait::Hop => {
            let step = Fixed::sin_rad(cycle * 2).abs();
            (
                step * Fixed::from_int(4),
                Fixed::ZERO,
                Fixed::ONE,
                Fixed::ONE + step * Fixed::from_ratio(8, 100),
            )
        }
        Gait::Float => {
            let drift = Fixed::sin_rad(cycle * Fixed::from_ratio(1, 2));
            (
                Fixed::from_int(7) + drift * Fixed::from_ratio(3, 2),
                drift * 3,
                Fixed::ONE,
                Fixed::ONE,
            )
        }
        Gait::Stomp => {
            let step = Fixed::sin_rad(cycle * Fixed::from_ratio(1, 2)).abs();
            let land = Fixed::ONE - step;
            (
                step * Fixed::from_ratio(5, 2),
                Fixed::ZERO,
                Fixed::ONE + land * Fixed::from_ratio(10, 100),
                Fixed::ONE - land * Fixed::from_ratio(12, 100),
            )
        }
        Gait::Skitter => (
            Fixed::sin_rad(cycle * 3).abs() * Fixed::from_ratio(8, 10),
            Fixed::sin_rad(cycle * 2) * 4,
            Fixed::ONE,
            Fixed::ONE,
        ),
    };
    let punch = Fixed::ONE + pop * Fixed::from_ratio(22, 100);
    let (mut sx, mut sy) = (sx * punch, sy * punch);
    if flash > Fixed::ZERO {
        sx += flash * Fixed::from_ratio(25, 100);
        sy -= flash * Fixed::from_ratio(30, 100);
    }
    Motion {
        bob,
        roll,
        squash: ((sx + sy) / 2).max(Fixed::from_ratio(5, 10)),
        hover: bob,
    }
}

/// Per-family gait: hop, float, crawl, pre-explode inflate; plus a hit squash.
/// Returns (bob, roll degrees, scale x, scale y).
fn gait(
    kind: ModelKind,
    cycle: Fixed,
    flash: Fixed,
    laughing: bool,
) -> (Fixed, Fixed, Fixed, Fixed) {
    let mut bob = Fixed::sin_rad(cycle).abs() * Fixed::from_ratio(3, 2);
    let mut roll = Fixed::ZERO;
    let mut sx = Fixed::ONE;
    let mut sy = Fixed::ONE;
    if let ModelKind::Enemy(k) = kind {
        use crate::data::EnemyId as E;
        match k {
            E::CrossClock | E::SkewClock => bob = Fixed::ZERO,
            E::Runner | E::Chaser | E::HeavyChaser => {
                bob = Fixed::sin_rad(cycle * 2).abs() * 3;
            }
            E::Wraith | E::Shooter => {
                bob = Fixed::from_int(2) + Fixed::sin_rad(cycle) * Fixed::from_ratio(3, 2);
                roll = Fixed::sin_rad(cycle) * 3;
            }
            E::Burrower | E::Swarm | E::BigSwarm | E::Splitter => {
                bob = Fixed::sin_rad(cycle * 3).abs() * Fixed::from_ratio(6, 10);
                roll = Fixed::sin_rad(cycle * 2) * 4;
            }
            E::Exploder | E::Brood => {
                let inflate = Fixed::sin_rad(cycle * 4).abs() * Fixed::from_ratio(12, 100);
                sx = Fixed::ONE + inflate;
                sy = Fixed::ONE + inflate;
                bob = Fixed::sin_rad(cycle * 6).abs();
            }
            E::Tank | E::Golem | E::Turret => {
                bob = Fixed::sin_rad(cycle * Fixed::from_ratio(1, 2)).abs();
            }
            E::MilkFrog if laughing => {
                // Exaggerated belly laugh: big vertical squash-and-stretch bounce
                // (~±25%) with a ±12° lean-back, driven by the fast laugh anim.
                let osc = Fixed::sin_rad(cycle * 4);
                sy = Fixed::ONE + osc * Fixed::from_ratio(25, 100);
                sx = Fixed::ONE - osc * Fixed::from_ratio(10, 100);
                roll = osc * Fixed::from_int(12);
                bob = Fixed::sin_rad(cycle * 4).abs() * Fixed::from_int(6);
            }
            _ => {}
        }
    }
    if flash > Fixed::ZERO {
        sx += flash * Fixed::from_ratio(25, 100);
        sy -= flash * Fixed::from_ratio(30, 100);
    }
    (
        bob,
        roll,
        sx.max(Fixed::from_ratio(5, 10)),
        sy.max(Fixed::from_ratio(5, 10)),
    )
}

/// Stage yaw that turns a model's face along the sim facing `facing` (radians,
/// 0 = +x, 90° = +y). A model's face points along its local -z and the stage
/// rotates local +z to world (sin yaw, 0, cos yaw), so the face lands on world
/// (-sin yaw, 0, -cos yaw); matching (cos f, 0, sin f) needs yaw = -(f + 90°).
pub fn facing_yaw(facing: Fixed) -> Fixed {
    -(facing * Fixed::from_int(180) / Fixed::PI + Fixed::from_int(90))
}

// --- Results portrait ------------------------------------------------------
//
// The results screen shows the hero as the run left it: the same body and the
// same parts the arena draws, on a stage of its own, standing at the origin.

/// Portrait slot of the body; the hero's parts follow at `1 + part slot`.
const PORTRAIT_BODY: u8 = 0;
/// Members the portrait stage holds: the body and every part.
pub const PORTRAIT_CAPACITY: usize = 1 + HERO_PARTS;
/// One turn of the victory turntable, and the breath of its idle gait.
const PORTRAIT_SPIN_MS: u64 = 6_400;
const PORTRAIT_BREATH_MS: u64 = 1_200;
/// Where the hero faces when no pointer is there to look at: a win turns on
/// the turntable, a loss stands three quarters to the camera. Facing is the
/// sim's angle: zero is screen right and a negative quarter turn is toward the
/// camera, which looks along world +z.
const PORTRAIT_FACING_DEG: i32 = -62;
/// How far down the camera looks on the hero. Low angles show the edge of
/// every layer of the stack; this is the title stage's angle, where the slices
/// overlap enough to read as one body.
const PORTRAIT_PITCH_DEG: i32 = 34;
/// The arc the hero may turn through while it watches the pointer, in degrees
/// from screen right: from one profile to the other through the camera, never
/// its back.
const PORTRAIT_TURN_MIN_DEG: i32 = -168;
const PORTRAIT_TURN_MAX_DEG: i32 = -12;
/// Easing time constant of the turn, in milliseconds.
const PORTRAIT_TURN_TAU_MS: i32 = 140;

#[component]
struct PortraitMember {
    slot: u8,
}

/// Marks the results portrait's plate, so the hero knows where it stands.
/// `wide` is the layout the plate belongs to: both layouts mount one and the
/// other is hidden.
#[component]
pub struct PortraitPlate {
    pub wide: bool,
}

thread_local! {
    static PORTRAIT_MOUNTED: Cell<u64> = const { Cell::new(0) };
    /// Where the hero has turned to, in radians, and the clock it eased on.
    static PORTRAIT_TURN: Cell<Fixed> = const { Cell::new(Fixed::ZERO) };
    static PORTRAIT_TICK: Cell<u64> = const { Cell::new(0) };
}

fn radians(degrees: i32) -> Fixed {
    Fixed::from_int(degrees) * Fixed::PI / Fixed::from_int(180)
}

/// The direction from the plate's centre to the pointer, on the ground the
/// hero stands on: screen right is world x, and the camera's pitch squashes
/// world z into screen y. The camera looks along world +z, so a pointer below
/// the hero is in front of it and the facing angle is negative.
fn portrait_look_at(centre: [Fixed; 2], pointer: [Fixed; 2]) -> Fixed {
    let (dx, dy) = (pointer[0] - centre[0], pointer[1] - centre[1]);
    if dx * dx + dy * dy < Fixed::from_int(12 * 12) {
        // The pointer is on the hero: hold the three-quarter pose.
        return radians(PORTRAIT_FACING_DEG);
    }
    let squash = Fixed::sin_deg(Fixed::from_int(PORTRAIT_PITCH_DEG)).max(Fixed::from_ratio(1, 10));
    let angle = Fixed::atan2(-dy / squash, dx);
    if angle > Fixed::ZERO {
        // Behind the hero: hold the profile on the pointer's side.
        return radians(if dx >= Fixed::ZERO {
            PORTRAIT_TURN_MAX_DEG
        } else {
            PORTRAIT_TURN_MIN_DEG
        });
    }
    angle.clamp(
        radians(PORTRAIT_TURN_MIN_DEG),
        radians(PORTRAIT_TURN_MAX_DEG),
    )
}

/// Where the hero faces with no pointer to watch.
fn portrait_resting_facing(game: &Game) -> Fixed {
    if game.summary.as_ref().is_some_and(|summary| summary.victory) {
        radians((game.clock_ms % PORTRAIT_SPIN_MS) as i32 * 360 / PORTRAIT_SPIN_MS as i32)
    } else {
        radians(PORTRAIT_FACING_DEG)
    }
}

/// Turns the results hero toward the pointer, eased, so its front follows the
/// mouse. With no pointer it falls back to the turntable or the still pose.
#[system(order = Normal)]
pub fn track_portrait(
    game: model!(Game),
    display: res!(DisplayInfo),
    plates: query!(Entity, PortraitPlate, ComputedRect),
) {
    // Only the layout the screen is using has a plate on screen; the other
    // one keeps a stale rect.
    let wide = !crate::ui::widgets::is_compact(Fixed::from_int(i32::from(display.width)));
    let mut centre = None;
    for (_, plate, rect) in plates {
        let rect = rect.0;
        if plate.wide == wide && rect.w > Fixed::ZERO {
            centre = Some([rect.x + rect.w / 2, rect.y + rect.h / 2]);
        }
    }
    let target = game.read(|g| match centre {
        Some(centre) if g.input.pointer_present => portrait_look_at(centre, g.input.pointer),
        _ => portrait_resting_facing(g),
    });
    let clock = game.clock_ms();
    let dt = clock.saturating_sub(PORTRAIT_TICK.with(Cell::get)).min(100) as i32;
    PORTRAIT_TICK.with(|tick| tick.set(clock));
    PORTRAIT_TURN.with(|turn| {
        let current = turn.get();
        // Coming off the turntable the gap is most of a circle: jump rather
        // than sweep the hero's back past the camera.
        let next = if (target - current).abs() > radians(100) {
            target
        } else {
            current + (target - current) * Fixed::from_ratio(dt, PORTRAIT_TURN_TAU_MS)
        };
        turn.set(next);
    });
}

/// How many members the results portrait holds this tick.
pub fn portrait_mounted() -> u64 {
    PORTRAIT_MOUNTED.with(Cell::get)
}

/// Where the results hero has turned to, in radians: zero faces screen right,
/// a quarter turn faces the camera.
pub fn portrait_facing() -> Fixed {
    PORTRAIT_TURN.with(Cell::get)
}

/// The stage the portrait draws in.
pub fn portrait_stage(game: &GameHandle) -> StackStageHandle {
    game.portrait_stage()
}

/// The portrait's camera: framed on the dressed hero, parts included.
pub fn portrait_camera(game: &GameHandle, size: i32) -> Camera {
    let _ = game.revision();
    game.read(|g| {
        let look = hero_look(g);
        let model = models::model(ModelKind::Player(g.sim.config.character));
        let spacing = Fixed::from_ratio(model.stack.spacing_q8(), 256);
        let height = Fixed::from_int(i32::from(model.layers)) * spacing * look.scale;
        // Leave generous headroom so 3-piece transformation wings, halo, and
        // multi-set orbiters frame cleanly inside the portrait plate without clipping.
        let worn = g.sim.transformations.count_ones();
        let extra = if worn >= 4 {
            Fixed::from_int(18)
        } else if worn >= 2 {
            Fixed::from_int(14)
        } else if worn == 1 {
            Fixed::from_int(9)
        } else {
            Fixed::ZERO
        };
        let center_y = if worn >= 2 {
            height * Fixed::from_ratio(58, 100)
        } else {
            height / 2
        };
        let reach = (model.radius * look.scale + Fixed::from_int(15) + extra)
            .max(height / 2 + Fixed::from_int(12) + extra);
        Camera {
            center: [Fixed::ZERO, center_y, Fixed::ZERO],
            yaw: Fixed::ZERO,
            pitch: Fixed::from_int(PORTRAIT_PITCH_DEG),
            scale: Fixed::from_int(size.max(1)) / (reach * 2),
            focal_distance: None,
            range: Fixed::from_int(128),
        }
    })
}

/// Dress the portrait while the results screen is up: the body and every part
/// the look carries, spawned once and despawned when the screen goes down.
#[system(order = Normal)]
pub fn reconcile_portrait(
    game: model!(Game),
    members: query!(Entity, PortraitMember),
    commands: commands!(),
) {
    let (up, wanted) =
        game.read(|g| (g.screen == crate::model::Screen::Results, portrait_parts(g)));
    let mut mounted = 0u64;
    for (entity, member) in members {
        if up && wanted & (1u64 << member.slot) != 0 {
            mounted |= 1u64 << member.slot;
        } else {
            commands.despawn(entity);
        }
    }
    if up {
        let stage = game.portrait_stage();
        for slot in 0..=PART_SLOTS {
            if wanted & (1u64 << slot) != 0 && mounted & (1u64 << slot) == 0 {
                commands.stage(&stage).spawn(
                    PortraitMember { slot },
                    StackVisual::from_model(game, move |handle| {
                        handle.revision();
                        handle.read(|data| portrait_visual(data, slot))
                    }),
                );
            }
        }
    }
    PORTRAIT_MOUNTED.with(|count| count.set(if up { mounted | wanted } else { 0 }));
}

/// The portrait's members as a bitmask: the body, the shadow and every part
/// the look carries. No sparkles: the morph pop is over by then.
fn portrait_parts(game: &Game) -> u64 {
    let look = hero_look(game);
    let mut wanted = 1u64 << PORTRAIT_BODY | 1u64 << (1 + PART_SHADOW);
    if look.transformations == 0 {
        if look.head.is_some() {
            wanted |= 1u64 << (1 + PART_HEAD);
        }
        if look.back.is_some() {
            wanted |= 1u64 << (1 + PART_BACK);
        }
    } else {
        for idx in 0..SET_SLOTS {
            let i = usize::from(idx);
            if look.set_heads[i].is_some() {
                wanted |= 1u64 << (1 + PART_SET_HEAD + idx);
            }
            if look.set_backs[i].is_some() {
                wanted |= 1u64 << (1 + PART_SET_BACK + idx);
            }
        }
    }
    for index in 0..ORBIT_SLOTS {
        if look.orbit_ring[usize::from(index)].is_some() {
            wanted |= 1u64 << (1 + PART_ORBIT + index);
        }
    }
    for index in 0..AURA_CUBES {
        if look.aura_cubes[usize::from(index)].is_some() {
            wanted |= 1u64 << (1 + PART_AURA + index);
        }
    }
    wanted
}

/// The hero as the run left it: it turns to face the pointer, a win breathes
/// in its own gait and a loss stands still. With no pointer a win turns on the
/// slow turntable and a loss stands three quarters to the camera.
fn portrait_frame(game: &Game) -> HeroFrame {
    let look = hero_look(game);
    let victory = game.summary.as_ref().is_some_and(|summary| summary.victory);
    let clock = game.clock_ms;
    let cycle = if victory {
        Fixed::from_ratio(
            (clock % PORTRAIT_BREATH_MS) as i32,
            PORTRAIT_BREATH_MS as i32,
        ) * Fixed::PI
            * 2
    } else {
        Fixed::ZERO
    };
    // No roll: a rolled stack shears its slices apart, and the hero reads as
    // layers sliding rather than as a body that fell over.
    let motion = hero_motion(look.gait, cycle, Fixed::ZERO, Fixed::ZERO);
    HeroFrame {
        x: Fixed::ZERO,
        z: Fixed::ZERO,
        facing: PORTRAIT_TURN.with(Cell::get),
        character: game.sim.config.character,
        look,
        motion,
        spin: Fixed::from_int((clock / 6) as i32 % 360),
        pop: Fixed::ZERO,
        flash: Fixed::ZERO,
        invuln_flash: Fixed::ZERO,
        blink_hidden: false,
        transform_ms: None,
        transform_tag: None,
    }
}

fn portrait_visual(game: &Game, slot: u8) -> StackVisual {
    let frame = portrait_frame(game);
    if slot == PORTRAIT_BODY {
        body_stack(&frame).visual()
    } else {
        part_stack(&frame, slot - 1).visual()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn degrees(angle: Fixed) -> i32 {
        (angle * Fixed::from_int(180) / Fixed::PI).to_int()
    }

    /// The hero's front follows the pointer around the plate and never turns
    /// its back to the camera. Facing is negative in front of the hero: the
    /// camera looks along world +z, so toward the camera is a negative quarter
    /// turn.
    #[test]
    fn the_portrait_hero_turns_toward_the_pointer() {
        let centre = [Fixed::from_int(100), Fixed::from_int(100)];
        let at =
            |x: i32, y: i32| portrait_look_at(centre, [Fixed::from_int(x), Fixed::from_int(y)]);
        // Beside the plate: a profile, turned the right way.
        assert_eq!(degrees(at(300, 100)), PORTRAIT_TURN_MAX_DEG);
        assert_eq!(degrees(at(-100, 100)), PORTRAIT_TURN_MIN_DEG);
        // In front of the plate: square to the camera.
        assert!((degrees(at(100, 300)) + 90).abs() <= 1);
        // Behind it: held at the edge of the arc on the pointer's side.
        assert_eq!(degrees(at(160, -100)), PORTRAIT_TURN_MAX_DEG);
        assert_eq!(degrees(at(40, -100)), PORTRAIT_TURN_MIN_DEG);
        // On the hero itself: the three-quarter pose.
        assert_eq!(degrees(at(104, 103)), PORTRAIT_FACING_DEG);
    }

    #[test]
    fn elites_match_their_collision_scale_and_keep_a_distinct_palette_on_hit() {
        use crate::data::{EnemyId, WeaponId};
        use crate::sim::{RunConfig, Sim};
        let mut sim = Sim::new(RunConfig {
            character: CharacterId::Allrounder,
            weapon: WeaponId::Missile,
            seed: 10,
            danger: 0,
        });
        for kind in EnemyId::ALL.into_iter().filter(|id| !id.def().boss) {
            sim.enemies.clear();
            sim.spawn_enemy(kind, Fixed::from_int(300), Fixed::from_int(400), true);
            let e = &sim.enemies[0];
            let scale = models::enemy_scale(e);
            assert_eq!(e.radius, kind.def().radius * scale);
            let normal = enemy_stack(kind, Fixed::ONE, false);
            let elite = enemy_stack(kind, scale, false);
            assert!(elite.extent()[0] > normal.extent()[0], "{kind:?}");
            for colors in &models::ELITE_COLORS {
                assert_eq!(normal.palette().len(), colors.len(), "{kind:?}");
                assert_ne!(normal.palette(), colors, "{kind:?}");
            }
        }
        assert_ne!(models::ELITE_COLORS[0], models::ELITE_COLORS[1]);
    }

    #[test]
    fn special_boss_variants_rescale_and_flash_cleanly() {
        use crate::data::EnemyId;
        use crate::sim::BossRole;
        for role in [
            BossRole::DebtCollector,
            BossRole::NasdaqBehemoth,
            BossRole::Undefined404,
            BossRole::LegacyMonolith,
        ] {
            let base = enemy_role_stack(EnemyId::TheBurnout, role, Fixed::ONE, false);
            let boss = enemy_role_stack(EnemyId::TheBurnout, role, models::BOSS_SCALE, false);
            let flash = enemy_role_stack(EnemyId::TheBurnout, role, models::BOSS_SCALE, true);
            assert!(boss.extent()[0] > base.extent()[0]);
            assert_eq!(flash.extent(), boss.extent());
            assert!(!std::ptr::eq(boss, flash));
        }
    }

    #[test]
    fn all_accessories_and_transformations_fit_part_pool() {
        for (i, &part) in mutations::Accessory::ALL.iter().enumerate() {
            assert_eq!(usize::from(part as u8), i);
            let model = models::accessory_model(part);
            assert!(model.layers > 0, "accessory {part:?} must have voxels");
            let scaled = variant(model, HERO_SLOTS + i, Fixed::from_ratio(120, 100), None);
            assert!(scaled.extent()[0] > 0);
        }
        for tag in crate::data::TransformTag::ALL {
            let look = mutations::look_for_hero(&[], &[], tag.bit(), false);
            assert!(look.head.is_some(), "{tag:?} missing head sculpt");
            assert!(look.back.is_some(), "{tag:?} missing back sculpt");
            assert!(
                look.orbit.iter().all(Option::is_some),
                "{tag:?} should project a full 3-orbiter halo"
            );
        }
    }

    #[test]
    fn milk_frog_inhale_puffs_horizontally_to_1_24x() {
        use crate::data::EnemyId;
        let base = enemy_stack(EnemyId::MilkFrogKing, models::BOSS_SCALE, false);
        let mid = frog_inhale_stack(Fixed::from_ratio(4, 10), false);
        let peak = frog_inhale_stack(Fixed::from_ratio(95, 100), false);
        assert!(mid.extent()[0] > base.extent()[0]);
        assert!(peak.extent()[0] > mid.extent()[0]);
        // Peak horizontal width should be ~1.24× normal boss width while vertical height stays compact.
        let ratio_pct = i32::from(peak.extent()[0]) * 100 / i32::from(base.extent()[0]);
        assert!(
            (120..=128).contains(&ratio_pct),
            "expected ~124% horizontal cheek puff, got {ratio_pct}% ({:?} vs {:?})",
            peak.extent(),
            base.extent()
        );
        assert!(peak.extent()[2] <= base.extent()[2]);
    }
}
