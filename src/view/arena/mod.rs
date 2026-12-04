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

use crate::model::{Game, GameHandle};

/// Register the arena's custom views and stage systems.
pub fn install<B: Surface, F: RendererFactory<B>>(app: &mut App<B, F>, game: &GameHandle) {
    app.with_widget(ground::paint_ground::view());
    app.with_widget(effects::paint_effects::view());
    app.add_system(stage::camera_follow::system(game.clone()));
    app.add_system(stage::reconcile::system(game.clone()));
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
