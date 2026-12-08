//! Per-frame step system. Drains touch and gamepad inputs, reads the
//! millisecond clock and advances the model; `tick` derives and clamps `dt`
//! internally, then the cues it raised are handed to the audio host. Runs in
//! the animation band, after input settles and before render. No per-frame
//! allocation.

use mirui::audio::AudioHandle;
use mirui::core::model::ModelHandle;
use mirui::core::time::clock_now_ns;
use mirui::input::event::PointerCursor;
use mirui::prelude::*;
use mirui::types::Viewport;

use crate::model::{CUE_SLOTS, Game};

fn now_ms() -> u64 {
    clock_now_ns() / 1_000_000
}

#[system(order = Animation)]
pub fn step_game(
    game: model!(Game),
    audio: res!(optional AudioHandle),
    viewport: res!(optional Viewport),
) {
    let now = now_ms();
    game.update(|state| {
        if let Some(vp) = viewport.as_deref() {
            let (w, h) = vp.logical_size();
            crate::ui::widgets::publish_viewport_size(w, h);
            state.input.viewport = [Fixed::from_int(i32::from(w)), Fixed::from_int(i32::from(h))];
        }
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
    game.update(|state| state.input.set_pointer(cursor.x, cursor.y, cursor.present));
}
