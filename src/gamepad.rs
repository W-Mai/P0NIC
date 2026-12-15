//! Gamepad polling for desktop (SDL2 GameController) and web (Web Gamepad API).
//!
//! Translates raw controller snapshots into analog movement/camera axes and
//! edge-triggered [`UiAction`]s (with smooth menu auto-repeat on D-pad and left
//! stick). Zero per-frame heap allocation.

use std::cell::RefCell;

use mirui::types::Fixed;

use crate::input::{AimKeys, InputMode, NavDir, UiAction};
use crate::model::{Game, Screen};

/// Radial inner deadzone for analog sticks (fraction of full throw).
const STICK_DEADZONE: f32 = 0.22;
/// Threshold for treating the left stick as a menu navigation direction.
const NAV_THRESHOLD: f32 = 0.55;
/// Initial hold delay before menu navigation repeats, in milliseconds.
const REPEAT_INITIAL_MS: u64 = 340;
/// Subsequent repeat cadence while holding a direction, in milliseconds.
const REPEAT_STEP_MS: u64 = 115;

/// Bitmask of standard gamepad buttons.
pub mod btn {
    pub const A: u16 = 1 << 0;
    pub const B: u16 = 1 << 1;
    pub const X: u16 = 1 << 2;
    pub const Y: u16 = 1 << 3;
    pub const LB: u16 = 1 << 4;
    pub const RB: u16 = 1 << 5;
    pub const LT: u16 = 1 << 6;
    pub const RT: u16 = 1 << 7;
    pub const BACK: u16 = 1 << 8;
    pub const START: u16 = 1 << 9;
    pub const DPAD_UP: u16 = 1 << 10;
    pub const DPAD_DOWN: u16 = 1 << 11;
    pub const DPAD_LEFT: u16 = 1 << 12;
    pub const DPAD_RIGHT: u16 = 1 << 13;
    pub const L3: u16 = 1 << 14;
    pub const R3: u16 = 1 << 15;
}

/// Raw snapshot from whichever controller is active on this frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct GamepadSnapshot {
    pub connected: bool,
    /// Left stick X/Y in `[-1.0, 1.0]`, `+x` right, `+y` down (hardware convention).
    pub lx: f32,
    pub ly: f32,
    /// Right stick X/Y in `[-1.0, 1.0]`, `+x` right, `+y` down (hardware convention).
    pub rx: f32,
    pub ry: f32,
    pub buttons: u16,
}

impl GamepadSnapshot {
    pub fn any_input(&self) -> bool {
        self.buttons != 0 || stick_active(self.lx, self.ly) || stick_active(self.rx, self.ry)
    }

    fn sync_dpad(&self, keys: &mut AimKeys, in_combat: bool) {
        if !in_combat || !self.connected {
            *keys = AimKeys::default();
            return;
        }
        for (button, dir) in DPAD {
            keys.set(dir, self.buttons & button != 0);
        }
    }
}

/// Stateful edge-detector and menu auto-repeat driver. Pure Rust so unit tests
/// can feed synthetic snapshots without hardware.
#[derive(Default)]
pub struct GamepadDriver {
    prev_buttons: u16,
    nav_held: Option<NavDir>,
    nav_next_ms: u64,
    had_analog: bool,
}

fn stick_active(x: f32, y: f32) -> bool {
    let length_sq = x * x + y * y;
    length_sq.is_finite() && length_sq > STICK_DEADZONE * STICK_DEADZONE
}

/// Rescale a 2D stick with radial deadzone into `[-1, 1]` Fixed values.
/// Hardware `+y` is down; simulation `+y` is up, so `y` is inverted here.
pub fn radial_stick(lx: f32, ly: f32) -> [Fixed; 2] {
    let mag = (lx * lx + ly * ly).sqrt();
    if !mag.is_finite() || mag <= STICK_DEADZONE {
        return [Fixed::ZERO, Fixed::ZERO];
    }
    let scaled = ((mag - STICK_DEADZONE) / (1.0 - STICK_DEADZONE)).clamp(0.0, 1.0);
    let nx = (lx / mag) * scaled;
    let ny = (-ly / mag) * scaled;
    [Fixed::from_f32(nx), Fixed::from_f32(ny)]
}

/// Rescale a 1D axis with deadzone into `[-1, 1]` Fixed.
pub fn deadzone_axis(v: f32) -> Fixed {
    if !v.is_finite() || v.abs() <= STICK_DEADZONE {
        return Fixed::ZERO;
    }
    let scaled = ((v.abs() - STICK_DEADZONE) / (1.0 - STICK_DEADZONE)).clamp(0.0, 1.0);
    Fixed::from_f32(scaled.copysign(v))
}

const DPAD: [(u16, NavDir); 4] = [
    (btn::DPAD_UP, NavDir::Up),
    (btn::DPAD_DOWN, NavDir::Down),
    (btn::DPAD_LEFT, NavDir::Left),
    (btn::DPAD_RIGHT, NavDir::Right),
];

fn stick_nav_dir(snap: &GamepadSnapshot) -> Option<NavDir> {
    for (button, dir) in DPAD {
        if snap.buttons & button != 0 {
            return Some(dir);
        }
    }
    if snap.lx.abs() >= snap.ly.abs() {
        if snap.lx <= -NAV_THRESHOLD {
            Some(NavDir::Left)
        } else if snap.lx >= NAV_THRESHOLD {
            Some(NavDir::Right)
        } else {
            None
        }
    } else if snap.ly <= -NAV_THRESHOLD {
        Some(NavDir::Up)
    } else if snap.ly >= NAV_THRESHOLD {
        Some(NavDir::Down)
    } else {
        None
    }
}

/// Fixed-capacity action list produced by one gamepad tick (zero heap alloc).
pub struct ActionBatch {
    slots: [Option<UiAction>; 8],
    len: usize,
}

impl ActionBatch {
    fn new() -> Self {
        Self {
            slots: [None; 8],
            len: 0,
        }
    }

    fn push(&mut self, action: UiAction) {
        if self.len < self.slots.len() {
            self.slots[self.len] = Some(action);
            self.len += 1;
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = UiAction> + '_ {
        self.slots[..self.len].iter().copied().flatten()
    }
}

impl GamepadDriver {
    /// Process one snapshot and apply analog axes + actions to `game`.
    pub fn apply(
        &mut self,
        snap: GamepadSnapshot,
        now_ms: u64,
        in_combat: bool,
    ) -> ([Fixed; 2], Fixed, bool, ActionBatch) {
        let mut actions = ActionBatch::new();
        if !snap.connected {
            self.prev_buttons = 0;
            self.nav_held = None;
            let clear = self.had_analog;
            self.had_analog = false;
            return ([Fixed::ZERO; 2], Fixed::ZERO, clear, actions);
        }

        let active = snap.any_input();
        let pressed = snap.buttons & !self.prev_buttons;
        self.prev_buttons = snap.buttons;

        // Analog movement & camera turn.
        let move_axis = if in_combat {
            radial_stick(snap.lx, snap.ly)
        } else {
            [Fixed::ZERO; 2]
        };
        let turn_axis = if in_combat {
            deadzone_axis(snap.rx)
        } else {
            Fixed::ZERO
        };

        // Button edges -> semantic actions.
        if pressed & btn::A != 0 {
            if in_combat {
                actions.push(UiAction::InteractPrimary);
            } else {
                actions.push(UiAction::Confirm);
            }
        }
        if pressed & btn::B != 0 {
            if in_combat {
                actions.push(UiAction::InteractTertiary);
            } else {
                actions.push(UiAction::Back);
            }
        }
        if pressed & btn::X != 0 {
            if in_combat {
                actions.push(UiAction::InteractSecondary);
            } else {
                actions.push(UiAction::Reroll);
            }
        }
        if pressed & btn::Y != 0 {
            if in_combat {
                actions.push(UiAction::ToggleCamera);
            } else {
                actions.push(UiAction::Secondary);
            }
        }
        if pressed & btn::START != 0 {
            actions.push(UiAction::Pause);
        }
        if pressed & btn::BACK != 0 {
            actions.push(UiAction::ToggleStats);
        }
        if pressed & btn::LB != 0 {
            if in_combat {
                actions.push(UiAction::UseActive);
            } else {
                actions.push(UiAction::TabPrev);
            }
        }
        if pressed & btn::RB != 0 {
            if in_combat {
                actions.push(UiAction::UseMacro);
            } else {
                actions.push(UiAction::TabNext);
            }
        }
        if pressed & btn::LT != 0 {
            if in_combat {
                actions.push(UiAction::ToggleFullMap);
            } else {
                actions.push(UiAction::PagePrev);
            }
        }
        if pressed & btn::RT != 0 {
            if in_combat {
                actions.push(UiAction::Dash);
            } else {
                actions.push(UiAction::PageNext);
            }
        }
        if pressed & btn::L3 != 0 {
            actions.push(UiAction::CycleTarget);
        }
        if pressed & btn::R3 != 0 {
            actions.push(UiAction::ToggleAim);
        }

        // Menu navigation with smooth auto-repeat when outside live combat.
        if !in_combat {
            let dir = stick_nav_dir(&snap);
            match dir {
                Some(d) if Some(d) != self.nav_held => {
                    self.nav_held = Some(d);
                    self.nav_next_ms = now_ms.saturating_add(REPEAT_INITIAL_MS);
                    actions.push(UiAction::Nav(d));
                }
                Some(d) if now_ms >= self.nav_next_ms => {
                    self.nav_next_ms = now_ms.saturating_add(REPEAT_STEP_MS);
                    actions.push(UiAction::Nav(d));
                }
                None => {
                    self.nav_held = None;
                }
                _ => {}
            }
        } else {
            self.nav_held = None;
        }

        // A vertical aim has no turn component but must be cleared at disconnect.
        self.had_analog =
            move_axis != [Fixed::ZERO; 2] || (in_combat && stick_active(snap.rx, snap.ry));
        (move_axis, turn_axis, active, actions)
    }
}

/// Poll the platform gamepad backend and feed the result into `game`.
pub fn poll_into(game: &mut Game, now_ms: u64) {
    if !game.input.focused || game.input.suspended {
        return;
    }
    let snap = platform_poll();
    let in_combat = crate::input::combat_input_enabled(game);
    snap.sync_dpad(&mut game.input.dpad, in_combat);

    DRIVER.with(|cell| {
        let mut driver = cell.borrow_mut();
        let (move_axis, turn_axis, active, actions) = driver.apply(snap, now_ms, in_combat);
        if active && snap.connected {
            game.set_input_mode(InputMode::Gamepad);
        }
        if snap.connected {
            game.input.set_analog_move(move_axis[0], move_axis[1]);
            game.input.set_analog_turn(turn_axis);
            let aim_axis = if in_combat {
                radial_stick(snap.rx, snap.ry)
            } else {
                [Fixed::ZERO; 2]
            };
            game.input.set_analog_aim(aim_axis[0], aim_axis[1]);
            // On Title screen, right stick smoothly spins the 3D hero showcase!
            if game.screen == Screen::Title
                && !crate::ui::settings::settings_ui().get().open
                && !crate::ui::codex::meta_ui().get().open
            {
                let spin = deadzone_axis(snap.rx);
                if !spin.is_zero() {
                    game.add_title_showcase_yaw(spin * Fixed::from_int(3));
                }
            }
        } else if active {
            // Disconnected after holding an axis: zero it out once.
            game.input.set_analog_move(Fixed::ZERO, Fixed::ZERO);
            game.input.set_analog_turn(Fixed::ZERO);
            game.input.set_analog_aim(Fixed::ZERO, Fixed::ZERO);
        }
        for action in actions.iter() {
            // Fresh confirm/back/pause button press skips BossIntro/Transform cleanly
            // without also pausing; during non-blocking StoryBeat, Start/Pause
            // still pauses immediately while A dismisses the strip.
            let should_skip = match game.cine {
                crate::model::Cine::BossIntro { .. } | crate::model::Cine::Transform { .. } => {
                    matches!(
                        action,
                        UiAction::Confirm
                            | UiAction::InteractPrimary
                            | UiAction::InteractTertiary
                            | UiAction::Back
                            | UiAction::Pause
                    )
                }
                crate::model::Cine::StoryBeat { .. } => {
                    matches!(action, UiAction::Confirm | UiAction::InteractPrimary)
                }
                _ => false,
            };
            if should_skip && game.skip_cine() {
                continue;
            }
            game.dispatch_action(action);
        }
    });
}

thread_local! {
    static DRIVER: RefCell<GamepadDriver> = RefCell::new(GamepadDriver::default());
}

// ------------------------------------------------------------ Web Gamepad API

#[cfg(target_arch = "wasm32")]
fn platform_poll() -> GamepadSnapshot {
    use wasm_bindgen::JsCast;
    let Some(window) = web_sys::window() else {
        return GamepadSnapshot::default();
    };
    let Ok(list) = window.navigator().get_gamepads() else {
        return GamepadSnapshot::default();
    };
    let mut best = GamepadSnapshot::default();
    for i in 0..list.length() {
        let val = list.get(i);
        let Ok(pad) = val.dyn_into::<web_sys::Gamepad>() else {
            continue;
        };
        if !pad.connected() {
            continue;
        }
        let axes = pad.axes();
        let axis = |idx: u32| -> f32 {
            if idx < axes.length() {
                axes.get(idx).as_f64().unwrap_or(0.0) as f32
            } else {
                0.0
            }
        };
        let buttons_arr = pad.buttons();
        let pressed = |idx: u32| -> bool {
            if idx >= buttons_arr.length() {
                return false;
            }
            buttons_arr
                .get(idx)
                .dyn_into::<web_sys::GamepadButton>()
                .is_ok_and(|b| b.pressed() || b.value() > 0.5)
        };
        let mut mask = 0u16;
        if pressed(0) {
            mask |= btn::A;
        }
        if pressed(1) {
            mask |= btn::B;
        }
        if pressed(2) {
            mask |= btn::X;
        }
        if pressed(3) {
            mask |= btn::Y;
        }
        if pressed(4) {
            mask |= btn::LB;
        }
        if pressed(5) {
            mask |= btn::RB;
        }
        if pressed(6) {
            mask |= btn::LT;
        }
        if pressed(7) {
            mask |= btn::RT;
        }
        if pressed(8) {
            mask |= btn::BACK;
        }
        if pressed(9) {
            mask |= btn::START;
        }
        if pressed(10) {
            mask |= btn::L3;
        }
        if pressed(11) {
            mask |= btn::R3;
        }
        if pressed(12) {
            mask |= btn::DPAD_UP;
        }
        if pressed(13) {
            mask |= btn::DPAD_DOWN;
        }
        if pressed(14) {
            mask |= btn::DPAD_LEFT;
        }
        if pressed(15) {
            mask |= btn::DPAD_RIGHT;
        }
        let snap = GamepadSnapshot {
            connected: true,
            lx: axis(0),
            ly: axis(1),
            rx: axis(2),
            ry: axis(3),
            buttons: mask,
        };
        if !best.connected || snap.any_input() {
            best = snap;
            if snap.any_input() {
                break;
            }
        }
    }
    best
}

// ------------------------------------------------------ Desktop SDL2 Backend

#[cfg(all(feature = "desktop", not(target_arch = "wasm32")))]
mod sdl_pad {
    use super::*;
    use sdl2::sys;

    const MAX_PADS: usize = 4;

    struct SdlPads {
        inited: bool,
        handles: [*mut sys::SDL_GameController; MAX_PADS],
    }

    impl SdlPads {
        const fn new() -> Self {
            Self {
                inited: false,
                handles: [core::ptr::null_mut(); MAX_PADS],
            }
        }

        fn ensure_init(&mut self) -> bool {
            if self.inited {
                return true;
            }
            // Only initialize the game-controller subsystem once SDL video is up
            // (so headless tests compiled with `--features desktop` stay clean).
            let video_up = unsafe { sys::SDL_WasInit(sys::SDL_INIT_VIDEO) } != 0;
            if !video_up {
                return false;
            }
            let rc = unsafe { sys::SDL_InitSubSystem(sys::SDL_INIT_GAMECONTROLLER) };
            if rc == 0 {
                self.inited = true;
            }
            self.inited
        }

        fn sync_hotplug(&mut self) {
            // Drop disconnected controllers first.
            for slot in &mut self.handles {
                if !slot.is_null() {
                    let attached = unsafe { sys::SDL_GameControllerGetAttached(*slot) };
                    if attached == sys::SDL_bool::SDL_FALSE {
                        unsafe { sys::SDL_GameControllerClose(*slot) };
                        *slot = core::ptr::null_mut();
                    }
                }
            }
            let num = unsafe { sys::SDL_NumJoysticks() }.max(0);
            for index in 0..num {
                if unsafe { sys::SDL_IsGameController(index) } != sys::SDL_bool::SDL_TRUE {
                    continue;
                }
                let instance_id = unsafe { sys::SDL_JoystickGetDeviceInstanceID(index) };
                if instance_id < 0 {
                    continue;
                }
                let already_open = self.handles.iter().any(|&h| {
                    if h.is_null() {
                        return false;
                    }
                    let joy = unsafe { sys::SDL_GameControllerGetJoystick(h) };
                    !joy.is_null() && unsafe { sys::SDL_JoystickInstanceID(joy) } == instance_id
                });
                if already_open {
                    continue;
                }
                if let Some(empty) = self.handles.iter_mut().find(|h| h.is_null()) {
                    let opened = unsafe { sys::SDL_GameControllerOpen(index) };
                    if !opened.is_null() {
                        *empty = opened;
                    }
                }
            }
        }

        fn poll(&mut self) -> GamepadSnapshot {
            if !self.ensure_init() {
                return GamepadSnapshot::default();
            }
            unsafe { sys::SDL_GameControllerUpdate() };
            self.sync_hotplug();
            let mut best = GamepadSnapshot::default();
            for &pad in &self.handles {
                if pad.is_null() {
                    continue;
                }
                let axis = |a: sys::SDL_GameControllerAxis| -> f32 {
                    let raw = unsafe { sys::SDL_GameControllerGetAxis(pad, a) };
                    (f32::from(raw) / 32767.0).clamp(-1.0, 1.0)
                };
                let down = |b: sys::SDL_GameControllerButton| -> bool {
                    unsafe { sys::SDL_GameControllerGetButton(pad, b) != 0 }
                };
                let mut mask = 0u16;
                if down(sys::SDL_GameControllerButton::SDL_CONTROLLER_BUTTON_A) {
                    mask |= btn::A;
                }
                if down(sys::SDL_GameControllerButton::SDL_CONTROLLER_BUTTON_B) {
                    mask |= btn::B;
                }
                if down(sys::SDL_GameControllerButton::SDL_CONTROLLER_BUTTON_X) {
                    mask |= btn::X;
                }
                if down(sys::SDL_GameControllerButton::SDL_CONTROLLER_BUTTON_Y) {
                    mask |= btn::Y;
                }
                if down(sys::SDL_GameControllerButton::SDL_CONTROLLER_BUTTON_LEFTSHOULDER) {
                    mask |= btn::LB;
                }
                if down(sys::SDL_GameControllerButton::SDL_CONTROLLER_BUTTON_RIGHTSHOULDER) {
                    mask |= btn::RB;
                }
                if axis(sys::SDL_GameControllerAxis::SDL_CONTROLLER_AXIS_TRIGGERLEFT) > 0.45 {
                    mask |= btn::LT;
                }
                if axis(sys::SDL_GameControllerAxis::SDL_CONTROLLER_AXIS_TRIGGERRIGHT) > 0.45 {
                    mask |= btn::RT;
                }
                if down(sys::SDL_GameControllerButton::SDL_CONTROLLER_BUTTON_BACK) {
                    mask |= btn::BACK;
                }
                if down(sys::SDL_GameControllerButton::SDL_CONTROLLER_BUTTON_START) {
                    mask |= btn::START;
                }
                if down(sys::SDL_GameControllerButton::SDL_CONTROLLER_BUTTON_LEFTSTICK) {
                    mask |= btn::L3;
                }
                if down(sys::SDL_GameControllerButton::SDL_CONTROLLER_BUTTON_RIGHTSTICK) {
                    mask |= btn::R3;
                }
                if down(sys::SDL_GameControllerButton::SDL_CONTROLLER_BUTTON_DPAD_UP) {
                    mask |= btn::DPAD_UP;
                }
                if down(sys::SDL_GameControllerButton::SDL_CONTROLLER_BUTTON_DPAD_DOWN) {
                    mask |= btn::DPAD_DOWN;
                }
                if down(sys::SDL_GameControllerButton::SDL_CONTROLLER_BUTTON_DPAD_LEFT) {
                    mask |= btn::DPAD_LEFT;
                }
                if down(sys::SDL_GameControllerButton::SDL_CONTROLLER_BUTTON_DPAD_RIGHT) {
                    mask |= btn::DPAD_RIGHT;
                }
                let snap = GamepadSnapshot {
                    connected: true,
                    lx: axis(sys::SDL_GameControllerAxis::SDL_CONTROLLER_AXIS_LEFTX),
                    ly: axis(sys::SDL_GameControllerAxis::SDL_CONTROLLER_AXIS_LEFTY),
                    rx: axis(sys::SDL_GameControllerAxis::SDL_CONTROLLER_AXIS_RIGHTX),
                    ry: axis(sys::SDL_GameControllerAxis::SDL_CONTROLLER_AXIS_RIGHTY),
                    buttons: mask,
                };
                if !best.connected || snap.any_input() {
                    best = snap;
                    if snap.any_input() {
                        break;
                    }
                }
            }
            best
        }
    }

    thread_local! {
        static PADS: RefCell<SdlPads> = const { RefCell::new(SdlPads::new()) };
    }

    pub(super) fn poll() -> GamepadSnapshot {
        PADS.with(|cell| cell.borrow_mut().poll())
    }
}

#[cfg(all(feature = "desktop", not(target_arch = "wasm32")))]
fn platform_poll() -> GamepadSnapshot {
    sdl_pad::poll()
}

#[cfg(not(any(feature = "desktop", target_arch = "wasm32")))]
fn platform_poll() -> GamepadSnapshot {
    GamepadSnapshot::default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn radial_deadzone_filters_drift_and_inverts_y() {
        assert_eq!(radial_stick(0.1, -0.1), [Fixed::ZERO, Fixed::ZERO]);
        let [x, y] = radial_stick(0.0, -1.0);
        assert_eq!(x, Fixed::ZERO);
        assert!(y > Fixed::from_f32(0.95), "stick up maps to +y in sim");
    }

    #[test]
    fn dpad_aim_is_independent_of_walk_menu_and_disconnect() {
        let mut driver = GamepadDriver::default();
        let mut input = crate::input::InputState::default();
        let mut snap = GamepadSnapshot {
            connected: true,
            buttons: btn::DPAD_LEFT,
            ..Default::default()
        };
        let (axis, _, active, actions) = driver.apply(snap, 0, true);
        assert!(active && actions.iter().next().is_none());
        assert_eq!(axis, [Fixed::ZERO; 2]);
        snap.sync_dpad(&mut input.dpad, true);
        assert_eq!(input.aim_axis(InputMode::Gamepad).unwrap().x, -Fixed::ONE);
        snap.ly = -1.0;
        snap.buttons |= btn::DPAD_DOWN;
        assert_eq!(driver.apply(snap, 16, true).0, [Fixed::ZERO, Fixed::ONE]);
        snap.sync_dpad(&mut input.dpad, true);
        assert_eq!(input.aim_axis(InputMode::Gamepad).unwrap().y, -Fixed::ONE);
        snap.sync_dpad(&mut input.dpad, false);
        assert!(input.aim_axis(InputMode::Gamepad).is_none());
        snap.sync_dpad(&mut input.dpad, true);
        GamepadSnapshot::default().sync_dpad(&mut input.dpad, true);
        assert!(input.aim_axis(InputMode::Gamepad).is_none());
    }

    #[test]
    fn vertical_and_diagonal_aim_are_active_and_clear_once_on_disconnect() {
        let mut driver = GamepadDriver::default();
        for (rx, ry) in [(0.0, -1.0), (0.18, 0.18)] {
            let stick = GamepadSnapshot {
                connected: true,
                rx,
                ry,
                ..Default::default()
            };
            let (_, turn, active, _) = driver.apply(stick, 0, true);
            assert!(active);
            assert!(turn.is_zero());
            assert_ne!(radial_stick(rx, ry), [Fixed::ZERO; 2]);
            assert!(driver.apply(GamepadSnapshot::default(), 16, true).2);
            assert!(!driver.apply(GamepadSnapshot::default(), 32, true).2);
        }
    }

    #[test]
    fn driver_edges_buttons_and_auto_repeats_menu_navigation() {
        let mut driver = GamepadDriver::default();
        let down = GamepadSnapshot {
            connected: true,
            buttons: btn::A | btn::DPAD_RIGHT,
            ..Default::default()
        };
        let (_, _, active, first) = driver.apply(down, 100, false);
        assert!(active);
        let list: Vec<_> = first.iter().collect();
        assert!(list.contains(&UiAction::Confirm));
        assert!(list.contains(&UiAction::Nav(NavDir::Right)));

        // Holding next frame does not re-trigger A or Nav immediately.
        let (_, _, _, held) = driver.apply(down, 200, false);
        assert_eq!(held.iter().count(), 0);

        // After initial delay, Nav repeats while A stays edge-only.
        let (_, _, _, rep) = driver.apply(down, 500, false);
        let list: Vec<_> = rep.iter().collect();
        assert_eq!(list, vec![UiAction::Nav(NavDir::Right)]);
    }
}
