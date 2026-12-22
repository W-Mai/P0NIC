//! The hosts flatten all mouse buttons to one pointer. Preserve the edges in
//! delivery order so a fast click between two frames still works. Only left
//! clicks reach the UI tap recognizer. Auxiliary edges still move the cursor.
use std::cell::Cell;
use std::collections::VecDeque;
use std::sync::Mutex;

use super::target::Tap;
use mirui::surface::{InputEvent, PointerKind};
use mirui::types::Fixed;

use super::{InputMode, UiAction, combat_input_enabled};
use crate::model::Game;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Button {
    Primary,
    Middle,
    Right,
    Other,
}

const CAPACITY: usize = 64;
pub(crate) struct Buttons(Mutex<VecDeque<(bool, Button)>>);

impl Buttons {
    pub(crate) fn new() -> Self {
        Self(Mutex::new(VecDeque::with_capacity(CAPACITY)))
    }

    pub(crate) fn record(&self, down: bool, button: Button) {
        if let Ok(mut events) = self.0.lock() {
            if events.len() == CAPACITY {
                events.pop_front();
            }
            events.push_back((down, button));
        }
    }

    pub(crate) fn translate(&self, event: InputEvent) -> InputEvent {
        let (down, kind, id, x, y) = match event {
            InputEvent::PointerDown { kind, id, x, y, .. } => (true, kind, id, x, y),
            InputEvent::PointerUp { kind, id, x, y, .. } => (false, kind, id, x, y),
            _ => return event,
        };
        if kind != PointerKind::Mouse {
            return event;
        }
        let Ok(mut queue) = self.0.lock() else {
            return event;
        };
        let Some((edge, button)) = queue.pop_front() else {
            return event;
        };
        if edge != down || button == Button::Primary {
            return event;
        }
        if down {
            PRESSES.with(|pending| {
                let (aim, dash) = pending.get();
                pending.set((
                    aim ^ (button == Button::Middle),
                    dash || button == Button::Right,
                ));
            });
        }
        InputEvent::PointerMove { kind, id, x, y }
    }
}

// Consume once on the game thread, after the pointer and keys have settled.
thread_local! {
    static PRESSES: Cell<(bool,bool)> = const { Cell::new((false,false)) };
    static PRESS: Cell<Option<Tap>> = const {Cell::new(None)};
    static CLICK: Cell<Option<[Fixed;2]>> = const {Cell::new(None)};
}

// Observe the final logical coordinates, after surface scaling and
// conversion of secondary button edges into pointer movement.
pub(crate) fn observe(event: &InputEvent) {
    use PointerKind::{Mouse, Pen};
    let now = || mirui::core::time::clock_now_ns() / 1_000_000;
    PRESS.with(|press| {
        let mut tap = press.get();
        match *event {
            InputEvent::PointerDown {
                kind: Mouse | Pen,
                id,
                x,
                y,
                ..
            } => tap = Some(Tap::begin(i32::from(id), x, y, now())),
            InputEvent::PointerMove {
                kind: Mouse | Pen,
                id,
                x,
                y,
            } => Tap::cancel_drag(&mut tap, i32::from(id), x, y),
            InputEvent::PointerUp {
                kind: Mouse | Pen,
                id,
                x,
                y,
                ..
            } => CLICK.with(|click| click.set(Tap::end(&mut tap, i32::from(id), x, y, now()))),
            InputEvent::PointerCancel {
                kind: Mouse | Pen, ..
            } => tap = None,
            _ => return,
        }
        press.set(tap);
    });
}

pub(crate) fn drain_into(game: &mut Game) {
    let click = CLICK.with(Cell::take);
    let (aim, dash) = PRESSES.with(Cell::take);
    if !(aim || dash || click.is_some())
        || !game.input.focused
        || game.input.suspended
        || !combat_input_enabled(game)
    {
        return;
    }
    game.set_input_mode(InputMode::Keyboard);
    if click.is_some() && !dash && !aim {
        super::target::select(game, click);
    }
    if aim {
        game.dispatch_action(UiAction::ToggleAim);
    }
    if dash {
        game.dispatch_action(UiAction::Dash);
    }
}

#[cfg(all(feature = "desktop", not(target_arch = "wasm32")))]
pub(crate) mod desktop {
    use super::{Button, Buttons};
    use sdl2::sys;
    use std::ffi::{c_int, c_void};
    use std::sync::Arc;

    // Inspect only button events. Decoding a full SDL event here would take
    // ownership of e.g. dropped file paths that still belong to the surface.
    unsafe extern "C" fn watch(data: *mut c_void, event: *mut sys::SDL_Event) -> c_int {
        // SAFETY: SDL supplies a live tagged event for this callback.
        let kind = unsafe { (*event).type_ };
        let down = kind == sys::SDL_EventType::SDL_MOUSEBUTTONDOWN as u32;
        if down || kind == sys::SDL_EventType::SDL_MOUSEBUTTONUP as u32 {
            // SAFETY: the tag selects the button member. Registration holds
            // the allocation stable and the queue accepts other producer threads.
            let raw = unsafe { (*event).button.button };
            let buttons = unsafe { &*data.cast::<Buttons>() };
            buttons.record(
                down,
                match u32::from(raw) {
                    sys::SDL_BUTTON_LEFT => Button::Primary,
                    sys::SDL_BUTTON_MIDDLE => Button::Middle,
                    sys::SDL_BUTTON_RIGHT => Button::Right,
                    _ => Button::Other,
                },
            );
        }
        1
    }

    pub(crate) struct Registration(Arc<Buttons>);

    impl Registration {
        pub(crate) fn new() -> Self {
            let buttons = Arc::new(Buttons::new());
            // SAFETY: the matching watch is removed before the last Arc is dropped.
            unsafe { sys::SDL_AddEventWatch(Some(watch), Arc::as_ptr(&buttons).cast_mut().cast()) };
            Self(buttons)
        }

        pub(crate) fn translate(
            &self,
            event: mirui::surface::InputEvent,
        ) -> mirui::surface::InputEvent {
            self.0.translate(event)
        }
    }

    impl Drop for Registration {
        fn drop(&mut self) {
            // SAFETY: same function and userdata pair as registration. SDL
            // synchronizes deletion with active watches before we release the queue.
            unsafe { sys::SDL_DelEventWatch(Some(watch), Arc::as_ptr(&self.0).cast_mut().cast()) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::{AimMode, RunMode};
    use mirui::core::model::ModelHandle;
    use mirui::prelude::{App, Fixed};

    fn edge(down: bool, kind: PointerKind) -> InputEvent {
        let x = Fixed::from_int(400);
        let y = Fixed::from_int(250);
        if down {
            InputEvent::PointerDown {
                kind,
                id: 0,
                button: mirui::input::event::input::PointerButton::Primary,
                x,
                y,
            }
        } else {
            InputEvent::PointerUp {
                kind,
                id: 0,
                button: mirui::input::event::input::PointerButton::Primary,
                x,
                y,
            }
        }
    }

    #[test]
    fn secondary_clicks_leave_taps_alone_and_fire_once_only_in_battle() {
        let mut app = App::headless(800, 500);
        let game = crate::install(&mut app);
        let mouse = Buttons::new();
        let click = |button| {
            // The entire physical click can land within one frame.
            mouse.record(true, button);
            mouse.record(false, button);
            for down in [true, false] {
                let translated = mouse.translate(edge(down, PointerKind::Mouse));
                assert!(matches!(translated, InputEvent::PointerMove { .. }));
            }
        };
        click(Button::Middle);
        click(Button::Right);
        game.update(drain_into);
        game.set_mode(RunMode::Classic);
        game.start_run();
        game.update(|g| {
            g.skip_cine();
            drain_into(g);
            assert_eq!(g.sim.active.aim_mode, AimMode::Auto);
            assert!(g.sim.dash.cooldown.is_zero());
            mouse.record(true, Button::Primary);
            assert!(matches!(
                mouse.translate(edge(true, PointerKind::Touch)),
                InputEvent::PointerDown { .. }
            ));
            assert!(matches!(
                mouse.translate(edge(true, PointerKind::Mouse)),
                InputEvent::PointerDown { .. }
            ));
            mouse.record(false, Button::Primary);
            assert!(matches!(
                mouse.translate(edge(false, PointerKind::Mouse)),
                InputEvent::PointerUp { .. }
            ));
            drain_into(g);
            assert_eq!(g.sim.active.aim_mode, AimMode::Auto);
            assert!(g.sim.dash.cooldown.is_zero());
            g.set_input_mode(InputMode::Gamepad);
            click(Button::Middle);
            drain_into(g);
            assert_eq!(g.input_mode, InputMode::Keyboard);
            assert_eq!(g.sim.active.aim_mode, AimMode::Manual);
            g.sim
                .set_manual_aim(g.sim.player.x, g.sim.player.y + Fixed::from_int(150));
            click(Button::Right);
            drain_into(g);
            assert!(g.sim.dash.cooldown.is_positive());
            assert!(g.sim.dash.dir_y > Fixed::from_ratio(99, 100));
            g.sim.dash = Default::default();
            drain_into(g);
            assert!(g.sim.dash.cooldown.is_zero());
            g.toggle_pause();
            click(Button::Middle);
            click(Button::Right);
            drain_into(g);
            assert!(g.paused);
            g.toggle_pause();
            drain_into(g);
            assert_eq!(g.sim.active.aim_mode, AimMode::Manual);
            assert!(g.sim.dash.cooldown.is_zero());
        });
    }
}
