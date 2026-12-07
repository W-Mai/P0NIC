//! Arena presentation: a shared follow camera, a full-resolution vector ground,
//! a stage-only sprite-stack viewport for the voxel actors, and a vector fx layer
//! on top. The ground is painted before the viewport so the transparent stage
//! blits over it with `SourceOver`; the fx view paints after.

pub mod camera;
pub mod effects;
pub mod floor;
pub mod fx;
pub mod ground;
pub mod paint;
pub mod stage;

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
        ) {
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
/// with this frame's camera into widget pixels.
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
        let boss = g.sim.enemies.iter().find(|e| e.kind.def().boss)?;
        let cam = g.fx.camera();
        let p = camera::project(cam, rect, [fixed(boss.x), Fixed::ZERO, fixed(boss.y)])?;
        let cx = rect.x + rect.w / 2;
        let cy = rect.y + rect.h / 2;
        let m = Fixed::from_int(24);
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
    });
    camera::publish_boss_indicator(ind);
}
