//! Per-frame step system. Drains touch and gamepad inputs, reads the
//! millisecond clock and advances the model; `tick` derives and clamps `dt`
//! internally, then the cues it raised are handed to the audio host. Runs in
//! the animation band, after input settles and before render. No per-frame
//! allocation.

use mirui::app::RenderViewport;
use mirui::audio::AudioHandle;
use mirui::core::model::ModelHandle;
use mirui::core::time::clock_now_ns;
use mirui::input::event::{PointerCursor, input::PointerKind};
use mirui::prelude::*;
use mirui::ui::{ComputedRect, Hidden, Parent};

use crate::input::InputMode;
use crate::model::{CUE_SLOTS, Game};
use crate::ui::touch_hud::CombatButton;

fn now_ms() -> u64 {
    clock_now_ns() / 1_000_000
}

#[system(order = Animation)]
pub fn step_game(
    game: model!(Game),
    audio: res!(optional AudioHandle),
    viewport: res!(RenderViewport),
    buttons: query!(Entity, CombatButton, ComputedRect),
    parents: query!(Parent),
    hidden: query!(Hidden),
) {
    let now = now_ms();
    game.update(|state| {
        let (w, h) = viewport.0.logical_size();
        crate::ui::widgets::publish_viewport_size(w, h);
        state.input.viewport = [Fixed::from(w), Fixed::from(h)];
        // Use the actual last frame, including rotation, cutouts and any
        // missing action slots. Never approximate the arc by a dead corner.
        state.input.touch_buttons.fill(Rect::ZERO);
        if crate::input::combat_input_enabled(state) {
            let mut slots = state.input.touch_buttons.iter_mut();
            // Switching docks hides their parent, but the retained child
            // buttons still have last frame's rectangles. They must not
            // swallow a shot or swipe over the now-visible playfield.
            'buttons: for (entity, _, rect) in buttons {
                let mut node = entity;
                loop {
                    if hidden.get(node).is_some() {
                        continue 'buttons;
                    }
                    let Some(parent) = parents.get(node) else {
                        break;
                    };
                    node = parent.0;
                }
                let Some(slot) = slots.next() else { break };
                *slot = rect.0;
            }
        }
        #[cfg(any(feature = "desktop", target_arch = "wasm32", test))]
        crate::input::mouse::drain_into(state);
        crate::touch::drain_into(state, now);
        crate::gamepad::poll_into(state, now);
    });
    game.tick(now);
    let Some(audio) = audio.as_deref() else {
        return;
    };
    let mut cues = [None; CUE_SLOTS];
    game.update(|state| cues = state.take_cues());
    // One tick may raise several cues; the mixer has eight voices, so keep it sparse.
    for cue in cues.into_iter().flatten().take(3) {
        crate::audio::arm_achievement_stop(cue, now);
        audio.play(cue);
    }
}

/// Mirrors the pointer into the model, so views can lean toward it.
#[system(order = Animation)]
pub fn track_pointer(game: model!(Game), cursor: res!(optional PointerCursor)) {
    let Some(cursor) = cursor else {
        return;
    };
    game.update(|state| {
        // A resting cursor must not steal aim when the right stick centres.
        // An actual mouse/pen move can take over on the same input frame.
        if state.input_mode == InputMode::Gamepad
            && cursor.present
            && matches!(cursor.kind, PointerKind::Mouse | PointerKind::Pen)
            && (!state.input.pointer_present || state.input.pointer != [cursor.x, cursor.y])
        {
            state.set_input_mode(InputMode::Keyboard);
        }
        state.input.set_pointer(cursor.x, cursor.y, cursor.present);
    });
}
