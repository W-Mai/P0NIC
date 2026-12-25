//! Per-frame step system. Mirrors the pointer, drains touch and gamepad
//! inputs, reads the millisecond clock and advances the model; `tick` derives
//! and clamps `dt` internally, then the cues it raised are handed to the audio
//! host. Runs in the animation band, after input settles and before render. No
//! per-frame allocation.

use mirui::app::{FpsLimit, RenderViewport};
use mirui::audio::AudioHandle;
use mirui::core::model::ModelHandle;
use mirui::core::time::clock_now_ns;
use mirui::ecs::FrameTimings;
use mirui::input::event::{PointerCursor, input::PointerKind};
use mirui::input::gamepad::Gamepads;
use mirui::prelude::*;

use crate::input::InputMode;
use crate::model::{CUE_SLOTS, Game};

fn now_ms() -> u64 {
    clock_now_ns() / 1_000_000
}

/// Syncs host capabilities, pure-CPU frame budget timings, safe-area insets,
/// live FPS cap, and quit requests with `mirui`'s native ECS resources.
#[system(order = Animation)]
pub fn sync_host_state(
    game: model!(Game),
    viewport: res!(RenderViewport),
    caps: res!(optional HostCapabilities),
    timings: res!(optional FrameTimings),
    safe_area: res!(optional SafeAreaInsets),
    fps_limit: res!(mut FpsLimit),
    commands: commands!(),
) {
    if let Some(caps) = caps.as_deref() {
        crate::set_mobile_host(caps.coarse_pointer || (caps.touch_capable && !caps.headless));
    }
    if crate::is_mobile_host()
        && let Some(t) = timings.as_deref()
        && t.clock_valid()
        && let Some(render_ns) = t.render_ns()
    {
        let cpu_ns = t.systems_ns().unwrap_or(0) + t.layout_ns().unwrap_or(0) + render_ns;
        if cpu_ns > 0 {
            crate::record_mobile_work_ms(cpu_ns as f64 / 1_000_000.0);
        }
    }
    let desired = FpsLimit::capped(crate::settings::effective_fps_cap());
    if *fps_limit != desired {
        *fps_limit = desired;
    }
    let (vp_w, vp_h) = viewport.0.logical_size();
    if let Some(insets) = safe_area.as_deref() {
        crate::ui::safe_area::sync_from_host((vp_w, vp_h), *insets);
    }
    if game.quit_requested() {
        game.save_progress();
        commands.request_exit();
    }
}

/// Polls deferred clipboard copy requests queued by `Game` and dispatches them
/// through `mirui 0.64`'s always-mounted root [`ClipboardHost`](crate::ui::ClipboardHost).
#[system(order = Animation)]
pub fn flush_clipboard_requests(
    game: model!(Game),
    hosts: query!(Entity, crate::ui::ClipboardHost),
    commands: commands!(),
) {
    let mut should_copy = false;
    game.update(|state| {
        if state.pending_copy_request {
            state.pending_copy_request = false;
            should_copy = true;
        }
    });
    if !should_copy {
        return;
    }
    if let Some((host, _)) = hosts.into_iter().next() {
        commands.clipboard().copy(host);
    } else {
        game.update(|state| {
            state.on_clipboard_finished(Err(mirui::ui::clipboard::ClipboardError::Unavailable));
        });
    }
}

#[system(order = Animation)]
pub fn step_game(
    game: model!(Game),
    audio: res!(optional AudioHandle),
    viewport: res!(RenderViewport),
    cursor: res!(optional PointerCursor),
    gamepads: res!(optional Gamepads),
    gamepad_driver: res!(mut crate::gamepad::GamepadDriver),
) {
    let (vp_w, vp_h) = viewport.0.logical_size();
    let now = now_ms();
    game.update(|state| {
        crate::ui::widgets::publish_viewport_size(vp_w, vp_h);
        state.input.viewport = [Fixed::from(vp_w), Fixed::from(vp_h)];
        if let Some(cursor) = cursor.as_deref() {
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
        }
        crate::gamepad::poll_into(state, &mut gamepad_driver, gamepads.as_deref(), now);
    });
    game.tick(now);
    let Some(audio) = audio.as_deref() else {
        return;
    };
    let mut cues = [None; CUE_SLOTS];
    game.update(|state| cues = state.take_cues());
    // Leave room for tails between ticks. Damage and counters are queued first.
    for cue in cues.into_iter().flatten().take(3) {
        crate::audio::arm_achievement_stop(cue, now);
        audio.play_on_bus(cue, crate::audio::cue_bus(cue));
    }
}
