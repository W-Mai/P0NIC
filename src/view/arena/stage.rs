//! Sprite-stack stage: one `StackVisual` member per visible actor, reconciled
//! against the simulation each frame with a presence-bitmask diff, capped to the
//! nearest actors and culled off-screen. Also drives the smoothed follow camera.

use mirui::core::model::ModelHandle;
use mirui::prelude::*;
use mirui::ui::ComputedRect;
use mirui_sprite_stack::raster::sprites::SpritePaint;
use mirui_sprite_stack::{
    Camera, Geometry, LayerEntrance, Pose, SampledStyle, StackStageCommands, StackVisual,
};

use crate::data::CharacterId;
use crate::model::{Game, fixed};
use crate::sim::MAX_ENEMIES;
use crate::view::arena::camera::{self, project, visible_half};
use crate::view::arena::ground::ArenaGround;
use crate::view::models::{self, ModelKind};

/// Sentinel uid for the player (enemy uids start at 1).
pub const PLAYER_UID: u32 = u32::MAX;
/// Maximum simultaneous stage members (player + nearest enemies).
pub const CAP: usize = 128;

#[component]
struct ArenaMember {
    uid: u32,
}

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
        let player = &g.sim.player;
        let target = [fixed(player.x), Fixed::ZERO, fixed(player.y)];
        // The top-down view is clamped to the arena; the third-person camera
        // follows the player out to the edge, so the clamp fades with the blend.
        let free = Fixed::ONE - g.fx.rig.blend().clamp(Fixed::ZERO, Fixed::ONE);
        let half = visible_half(camera::camera(target), rect);
        g.fx.follow(target, [half[0] * free, half[1] * free], 16);
        g.fx.view_rect = rect;
        let (visible, count) = visible_set(g);
        g.fx.visible = visible;
        g.fx.visible_count = count;
    });
}

/// Keep one stage member per visible actor; spawn missing, despawn gone.
#[system(order = Normal)]
pub fn reconcile(
    game: model!(Game),
    members: query!(Entity, ArenaMember, StackVisual),
    commands: commands!(),
) {
    let (desired, count) = game.read(|g| (g.fx.visible, g.fx.visible_count));
    let mut present = [0u64; 2];
    for (entity, member, _) in members {
        if let Some(pos) = desired[..count].iter().position(|&uid| uid == member.uid) {
            present[pos / 64] |= 1u64 << (pos % 64);
        } else {
            commands.despawn(entity);
        }
    }
    let stage = game.stage();
    for pos in 0..count {
        if present[pos / 64] & (1u64 << (pos % 64)) == 0 {
            let uid = desired[pos];
            commands.stage(&stage).spawn(
                ArenaMember { uid },
                StackVisual::from_model(game, move |handle| {
                    handle.revision();
                    handle.read(|data| actor_visual(data, uid))
                }),
            );
        }
    }
}

/// Player + the nearest on-screen enemies, capped at `CAP`.
pub fn visible_set(game: &Game) -> ([u32; CAP], usize) {
    let mut out = [0u32; CAP];
    let mut count = 0;
    if game.sim.player.alive {
        out[0] = PLAYER_UID;
        count = 1;
    }
    let cam = game.fx.camera();
    let flat = camera::is_flat(cam);
    let half = visible_half(cam, game.fx.view_rect);
    let px = fixed(game.sim.player.x);
    let pz = fixed(game.sim.player.y);
    let mut candidates = [(0u32, Fixed::MAX); MAX_ENEMIES];
    let mut n = 0;
    for enemy in &game.sim.enemies {
        if !enemy.alive {
            continue;
        }
        let ex = fixed(enemy.x);
        let ez = fixed(enemy.y);
        if flat {
            if (ex - cam.center[0]).abs() > half[0] || (ez - cam.center[2]).abs() > half[1] {
                continue;
            }
        } else {
            // Yaw and perspective turn the visible ground into a wedge, so the
            // cull asks the projection instead of a world rectangle.
            let model = models::model(ModelKind::Enemy(enemy.kind));
            let head = Fixed::from_int(i32::from(model.layers))
                * Fixed::from_ratio(model.stack.spacing_q8(), 256);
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
    for &(uid, _) in &candidates[..n] {
        if count >= CAP {
            break;
        }
        out[count] = uid;
        count += 1;
    }
    (out, count)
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
    project(cam, view, [x, Fixed::ZERO, z]).is_some_and(inside)
        || project(cam, view, [x, head, z]).is_some_and(inside)
}

fn actor_visual(game: &Game, uid: u32) -> mirui_sprite_stack::SampledVisual {
    let (kind, x, y, facing, flash, cycle, laughing) = if uid == PLAYER_UID {
        let p = &game.sim.player;
        (
            ModelKind::Player(game.sim.config.character),
            p.x,
            p.y,
            p.facing,
            p.hurt_flash,
            p.walk_cycle,
            false,
        )
    } else {
        match game.sim.enemies.iter().find(|e| e.uid == uid && e.alive) {
            Some(e) => (
                ModelKind::Enemy(e.kind),
                e.x,
                e.y,
                e.facing,
                e.hit_flash,
                e.anim,
                e.state == crate::sim::AiState::Laugh,
            ),
            None => (
                ModelKind::Player(CharacterId::ALL[0]),
                Fixed::ZERO,
                Fixed::ZERO,
                Fixed::ZERO,
                Fixed::ZERO,
                Fixed::ZERO,
                false,
            ),
        }
    };
    let model = models::model(kind);
    let (bob, roll, sx, sy) = gait(kind, cycle, fixed(flash), laughing);
    // The sim grows boss collision radius ~1.5x; the voxel pose follows so the
    // body, its shadow and the hazard rings agree. Boss sculpts are the coarse
    // (2-world-unit) grids, normal foes the 1-unit ones.
    let boss = matches!(kind, ModelKind::Enemy(k) if k.def().boss);
    let (sx, sy) = if boss {
        (sx * models::BOSS_SCALE, sy * models::BOSS_SCALE)
    } else {
        (sx, sy)
    };
    let pose = Pose {
        position: [fixed(x), bob, fixed(y)],
        yaw: facing_yaw(facing),
        pitch: Fixed::ZERO,
        roll,
    };
    let spacing = Fixed::from_ratio(model.stack.spacing_q8(), 256);
    let style = SampledStyle {
        axes: [
            [Fixed::ONE, Fixed::ZERO, Fixed::ZERO],
            [Fixed::ZERO, Fixed::ZERO, Fixed::ONE],
            [Fixed::ZERO, Fixed::ONE, Fixed::ZERO],
        ],
        scale: spacing * sx,
        layer_spacing: spacing * sy,
        depth_radius: (model.radius + Fixed::from_int(i32::from(model.layers)) * spacing)
            * if boss { models::BOSS_SCALE } else { Fixed::ONE },
        // Boss cells are coarse (2 world units) and project past 4 px; the
        // default budget would switch them to an empty coarse LOD level and
        // the boss would vanish. Keep the fine level for bosses.
        max_cell_pixels: if boss {
            Fixed::from_int(16)
        } else {
            Fixed::from_int(4)
        },
        cull_margin: Fixed::ZERO,
        entrance: LayerEntrance {
            elapsed: Fixed::ONE,
            delay_per_layer: Fixed::ZERO,
            duration: Fixed::ONE,
            viewport_height_scale: Fixed::ZERO,
            distance: Fixed::ZERO,
        },
        paint: SpritePaint {
            depth_bias: Fixed::ZERO,
            opacity: Fixed::ONE,
            outline: Some(model.outline),
        },
        palettes: [model.light, model.dark],
    };
    StackVisual::new(Geometry::Sampled(model.stack))
        .at(pose)
        .with_flash(fixed(flash).clamp(Fixed::ZERO, Fixed::ONE))
        .with_sampled_style(style)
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
