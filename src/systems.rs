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
use mirui::input::event::{PointerCursor, focus::FocusState, input::PointerKind};
use mirui::input::gamepad::Gamepads;
use mirui::prelude::*;
use mirui::ui::{InteractionState, widgets::TextEditing};

use crate::input::InputMode;
use crate::model::{CUE_SLOTS, CursorIntent, Game, RingSlotKind, Screen};
use crate::sim::Phase;
use crate::ui::circuit::drag::{Board, RingCell};

fn now_ms() -> u64 {
    clock_now_ns() / 1_000_000
}

/// Syncs host capabilities, pure-CPU frame budget timings, safe-area insets,
/// fullscreen state (`WindowModeControl` on desktop / `documentElement` on Web),
/// live FPS cap, and quit requests with `mirui`'s native ECS resources.
#[system(order = Animation)]
pub fn sync_host_state(
    game: model!(Game),
    viewport: res!(RenderViewport),
    caps: res!(optional HostCapabilities),
    timings: res!(optional FrameTimings),
    safe_area: res!(optional SafeAreaInsets),
    window_mode: res!(optional WindowModeControl),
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
    #[cfg(target_arch = "wasm32")]
    {
        let _ = window_mode;
        crate::web::poll_housekeeping();
        let fs = crate::web::is_fullscreen();
        if game.read(|g| g.fullscreen) != fs {
            game.update(|g| g.fullscreen = fs);
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        if let Some(ctrl) = window_mode.as_deref() {
            let mut want_toggle = false;
            game.update(|g| {
                if g.pending_fullscreen_toggle {
                    g.pending_fullscreen_toggle = false;
                    want_toggle = true;
                }
            });
            if crate::settings::take_fullscreen_toggle() {
                want_toggle = true;
            }
            if want_toggle {
                let _ = ctrl.toggle_fullscreen();
            }
            let state = ctrl.state_untracked();
            let actual = state.requested.unwrap_or(state.actual) == WindowMode::FullscreenDesktop;
            if game.read(|g| g.fullscreen) != actual {
                game.update(|g| g.fullscreen = actual);
            }
        }
    }
    if game.quit_requested() {
        game.save_progress();
        commands.request_exit();
    }
}

fn ring_cell_draggable(game: &Game, cell: RingCell) -> bool {
    if game.screen != Screen::Arena
        || game.pending_run_change.is_some()
        || game.plan.is_some()
        || !game.input.focused
        || game.input.suspended
        || game.settings_ui().get().open
        || game.meta_ui().get().open
        || game.work_order_open
    {
        return false;
    }
    let board_active = match cell.board {
        Board::Pause | Board::PauseStrip => game.paused,
        _ => {
            !game.paused
                && game.sim.phase == Phase::Shop
                && game.route_picker.is_none()
                && game.shop_tab() == 1
                && (cell.board != Board::Cards || game.selected_item_index.is_none())
        }
    };
    board_active
        && game
            .ring_slots
            .get(usize::from(cell.slot))
            .is_some_and(|s| s.kind != RingSlotKind::Empty)
}

fn compute_cursor_intent(
    game: &Game,
    focused_editor: bool,
    hovered_text: bool,
    hovered_ring_cell: Option<RingCell>,
    any_hovered: bool,
) -> CursorIntent {
    if game.input_mode == InputMode::Touch {
        return CursorIntent::Default;
    }
    if game.ring_drag.is_some() {
        return CursorIntent::Grabbing;
    }
    if focused_editor || hovered_text {
        return CursorIntent::Text;
    }
    if let Some(cell) = hovered_ring_cell
        && ring_cell_draggable(game, cell)
    {
        return CursorIntent::Grab;
    }
    if any_hovered {
        return CursorIntent::Pointer;
    }
    if crate::input::combat_input_enabled(game)
        && !game.work_order_open
        && game.hud.aim_manual
        && !game.cine.hides_hud()
    {
        return CursorIntent::Crosshair;
    }
    CursorIntent::Default
}

fn scan_cursor_intent<'a>(
    game: &Game,
    focused_editor: bool,
    interactive: impl IntoIterator<Item = (Entity, &'a InteractionState, Option<&'a RingCell>)>,
    mut is_editor: impl FnMut(Entity) -> bool,
) -> CursorIntent {
    let mut hovered_text = false;
    let mut hovered_ring_cell = None;
    let mut any_hovered = false;
    for (entity, state, cell) in interactive {
        if matches!(state, InteractionState::Hovered | InteractionState::Pressed) {
            any_hovered = true;
            if is_editor(entity) {
                hovered_text = true;
            }
            if let Some(&ring_cell) = cell {
                hovered_ring_cell = Some(ring_cell);
            }
        }
    }
    compute_cursor_intent(
        game,
        focused_editor,
        hovered_text,
        hovered_ring_cell,
        any_hovered,
    )
}

fn publish_cursor_intent(
    next: CursorIntent,
    current: Option<CursorIntent>,
    insert: impl FnOnce(CursorIntent),
) {
    if current != Some(next) {
        insert(next);
        #[cfg(target_arch = "wasm32")]
        crate::web::apply_cursor(next);
    }
}

/// Computes the desired host mouse cursor shape from ECS `FocusState` /
/// `TextEditing` / `InteractionState` plus `Game` manual-aim & 6-ring drag
/// state, updating the [`CursorIntent`] ECS resource only when it changes.
#[system(order = Animation)]
pub fn sync_cursor_intent(
    game: model!(Game),
    focus: res!(optional FocusState),
    current_cursor: res!(optional CursorIntent),
    editors: query!(TextEditing),
    interactive: query!(Entity, InteractionState, optional RingCell),
    commands: commands!(),
) {
    let focused_editor = focus
        .as_deref()
        .and_then(|f| f.focused)
        .is_some_and(|e| editors.get(e).is_some());
    let next = game
        .read(|g| scan_cursor_intent(g, focused_editor, interactive, |e| editors.get(e).is_some()));
    publish_cursor_intent(next, current_cursor.as_deref().copied(), |c| {
        commands.insert_resource(c);
    });
}

/// Polls deferred clipboard copy requests queued by `Game` and dispatches them
/// through `mirui 0.64`'s always-mounted root [`ClipboardHost`](crate::ui::ClipboardHost),
/// and refreshes the [`CursorIntent`] ECS resource on every animation frame.
#[system(order = Animation)]
pub fn flush_clipboard_requests(
    game: model!(Game),
    hosts: query!(Entity, crate::ui::ClipboardHost),
    focus: res!(optional FocusState),
    current_cursor: res!(optional CursorIntent),
    editors: query!(TextEditing),
    interactive: query!(Entity, InteractionState, optional RingCell),
    commands: commands!(),
) {
    let focused_editor = focus
        .as_deref()
        .and_then(|f| f.focused)
        .is_some_and(|e| editors.get(e).is_some());
    let next_cursor = game
        .read(|g| scan_cursor_intent(g, focused_editor, interactive, |e| editors.get(e).is_some()));
    publish_cursor_intent(next_cursor, current_cursor.as_deref().copied(), |c| {
        commands.insert_resource(c);
    });

    let mut should_copy = false;
    game.update(|state| {
        if state.pending_copy_request {
            state.pending_copy_request = false;
            should_copy = true;
        }
    });
    if should_copy {
        if let Some((host, _)) = hosts.into_iter().next() {
            commands.clipboard().copy(host);
        } else {
            game.update(|state| {
                state.on_clipboard_finished(Err(mirui::ui::clipboard::ClipboardError::Unavailable));
            });
        }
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
