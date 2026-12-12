//! Arena presentation: a shared follow camera, a scalable pixel-art ground,
//! a stage-only sprite-stack viewport for the voxel actors, and a vector fx layer
//! on top. The ground is painted before the viewport so the transparent stage
//! blits over it with `SourceOver`; the fx view paints after.

pub mod camera;
pub mod effects;
pub mod floor;
pub mod fx;
pub mod ground;
mod impact;
pub mod optics;
pub mod paint;
pub mod resolution;
pub mod stage;
mod visibility;

pub use fx::Fx;

use mirui::core::model::ModelHandle;
use mirui::prelude::*;
use mirui_sprite_stack::{Camera, StackViewport};

use crate::model::{Game, GameHandle, fixed};
use mirui::ui::ComputedRect;

/// Register the arena's custom views and stage systems.
pub fn install<B: Surface, F: RendererFactory<B>>(app: &mut App<B, F>, game: &GameHandle) {
    app.with_widget(ground::paint_ground::view());
    app.with_widget(effects::paint_effects::view());
    app.with_widget(effects::paint_readouts::view());
    app.add_system(stage::camera_follow::system(game.clone()));
    app.add_system(stage::reconcile::system(game.clone()));
    app.add_system(stage::track_portrait::system(game.clone()));
    app.add_system(stage::reconcile_portrait::system(game.clone()));
    app.add_system(boss_marker::system(game.clone()));
}

/// The shared camera for the viewport, re-read each frame via the revision watch.
fn camera_of(game: &GameHandle) -> Camera {
    let _ = game.revision();
    game.read(|g| g.fx.camera())
}

/// Ground, voxel viewport and effects, filling the parent container in paint
/// order. No `ViewportContent`: the stage stays `AlphaMode::Blend` so the vector
/// ground shows through.
#[compose]
pub fn layers(game: model!(Game)) -> Entity {
    let stage = game.stage();
    ui! {
        View (
            grow: 1,
            width: Dimension::FULL,
            height: Dimension::FULL,
            clip_children: true
        ) [
            resolution::Battlefield,
        ] {
            View (position: Position::Absolute, top: 0, left: 0, width: Dimension::FULL, height: Dimension::FULL) [
                ground::ArenaGround { game: game.clone() },
            ]
            StackViewport (
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL,
                stage: stage,
                camera: ${ camera_of(&game) },
                resolution: camera::resolution()
            )
            View (position: Position::Absolute, top: 0, left: 0, width: Dimension::FULL, height: Dimension::FULL) [
                effects::ArenaEffects { game: game.clone() },
            ]
        }
    }
}

/// Publish the off-screen boss marker for the UI arrow: project the live boss
/// (or incoming BossWarn spawn hazard) with this frame's camera into widget
/// pixels, including behind-camera fallback in third-person perspective.
#[system(order = Normal)]
pub fn boss_marker(game: model!(Game), grounds: query!(ground::ArenaGround, ComputedRect)) {
    let mut rect = Rect::new(
        Fixed::ZERO,
        Fixed::ZERO,
        Fixed::from_int(1280),
        Fixed::from_int(720),
    );
    if let Some((_, computed)) = grounds.into_iter().next() {
        rect = computed.0;
    }
    let ind = game.read(|g| {
        if g.screen != crate::model::Screen::Arena || g.sim.phase != crate::sim::Phase::Arena {
            return None;
        }
        let world_pos = g
            .sim
            .enemies
            .iter()
            .find(|e| e.alive && e.kind.def().boss)
            .map(|b| [fixed(b.x), Fixed::ZERO, fixed(b.y)])
            .or_else(|| {
                g.sim.hazards.iter().find_map(|h| match h.kind {
                    crate::sim::HazardKind::Spawn(k, _) if k.def().boss => {
                        Some([fixed(h.x), Fixed::ZERO, fixed(h.y)])
                    }
                    _ => None,
                })
            })?;
        let cam = g.fx.camera();
        let cx = rect.x + rect.w / 2;
        let cy = rect.y + rect.h / 2;
        let m = Fixed::from_int(24);
        if let Some(p) = camera::project(cam, rect, world_pos) {
            let on_screen = p.x >= rect.x + m
                && p.x <= rect.x + rect.w - m
                && p.y >= rect.y + m
                && p.y <= rect.y + rect.h - m;
            Some(camera::BossIndicator {
                x: p.x,
                y: p.y,
                on_screen,
                angle: Fixed::atan2(p.y - cy, p.x - cx),
            })
        } else {
            // Boss sits behind the third-person camera near plane: derive
            // screen direction from camera-space (right, -up) pushed down to
            // the bottom/side viewport edge so the arrow stays reliable.
            let [right, up, _depth] = camera::to_camera(cam, world_pos);
            let dx = right;
            let dy = (-up).max(Fixed::from_int(40));
            let angle = Fixed::atan2(dy, dx);
            let span = rect.w.max(rect.h);
            Some(camera::BossIndicator {
                x: cx + Fixed::cos_rad(angle) * span,
                y: cy + Fixed::sin_rad(angle) * span,
                on_screen: false,
                angle,
            })
        }
    });
    camera::publish_boss_indicator(ind);
}
