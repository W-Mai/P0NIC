//! Unified input state: keyboard, gamepad and touch virtual joystick.
//!
//! Global `on_event` callbacks forward keyboard and lifecycle events into the
//! `Game` model; gamepad and touch polling feed analog axes and unified
//! [`UiAction`]s into the same state before each simulation tick.

use mirui::core::model::ModelHandle;
use mirui::core::time::clock_now_ns;
use mirui::input::event::BubbleControl;
use mirui::input::event::focus::FocusState;
use mirui::input::event::input::{
    Key, PhysicalKey, PointerButton, PointerCancel, PointerDown, PointerKind, PointerMove,
    PointerUp,
};
use mirui::input::event::lifecycle::{HostFocusChanged, HostVisibilityChanged, Quit, Suspended};
use mirui::prelude::*;
use mirui::ui::widgets::TextEditing;

use crate::model::{Game, Screen};
use crate::sim::{MoveInput, Phase};
use crate::touch::{TouchPhase, TouchSample};

pub(crate) mod target;
pub(crate) fn combat_input_enabled(game: &Game) -> bool {
    game.screen == Screen::Arena
        && game.hud.phase == Phase::Arena
        && !game.aftermath.holding()
        && !game.paused
        && !game.full_map_open
        && !game.settings_ui().get().open
        && !game.meta_ui().get().open
}

/// Active input device, used to adapt on-screen prompts and touch controls.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InputMode {
    #[default]
    Keyboard,
    Gamepad,
    Touch,
}

/// Screen-relative cardinal direction shared by aim and menu navigation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavDir {
    Up,
    Down,
    Left,
    Right,
}

/// Keep the most recent *press* at the front. Rolling from right to up
/// fires straight up, and releasing up restores right without a new press.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct AimKeys([Option<NavDir>; 4]);

impl AimKeys {
    pub(crate) fn set(&mut self, dir: NavDir, down: bool) {
        if let Some(i) = self.0.iter().position(|&key| key == Some(dir)) {
            if !down {
                self.0[i..].rotate_left(1);
                self.0[3] = None;
            }
        } else if down {
            self.0.rotate_right(1);
            self.0[0] = Some(dir);
        }
    }

    pub(crate) fn axis(self) -> Option<MoveInput> {
        let (x, y) = match self.0[0]? {
            NavDir::Up => (0, 1),
            NavDir::Down => (0, -1),
            NavDir::Left => (-1, 0),
            NavDir::Right => (1, 0),
        };
        Some(MoveInput {
            x: Fixed::from_int(x),
            y: Fixed::from_int(y),
        })
    }
}

/// High-level semantic UI and combat actions shared by keyboard, gamepad and
/// touch controls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiAction {
    Nav(NavDir),
    /// Focus-sensitive confirm (`Space` / Gamepad `A`): activates whichever
    /// control currently holds `focus_index`.
    Confirm,
    /// Dedicated primary action (`Enter` on keyboard): always triggers the
    /// screen's `[Enter]`-badged primary button (Start, Continue/Next Wave,
    /// Resume, Restart) instead of whatever secondary item holds focus.
    PrimaryConfirm,
    Back,
    Pause,
    ToggleStats,
    ToggleCamera,
    QuickTurn,
    Reroll,
    Secondary,
    TabPrev,
    TabNext,
    PagePrev,
    PageNext,
    OpenCodex,
    OpenAchievements,
    OpenSettings,
    Dash,
    UseActive,
    UseMacro,
    ToggleAim,
    CycleTarget,
    InteractPrimary,
    InteractSecondary,
    InteractTertiary,
    ToggleFullMap,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoveControl {
    Up,
    Down,
    Left,
    Right,
}

impl MoveControl {
    pub(crate) fn bit(self) -> u8 {
        1 << self as u8
    }
}

/// Held camera turn, for the third-person view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TurnControl {
    Left,
    Right,
}

impl TurnControl {
    pub(crate) fn bit(self) -> u8 {
        1 << (self as u8 + 4)
    }
}

/// Visual and mechanical state of the floating virtual joystick in touch mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TouchStickState {
    pub(crate) tap: Option<target::Tap>,
    pub active: bool,
    pub pointer_id: Option<i32>,
    /// Floating base centre in logical viewport pixels.
    pub origin: [Fixed; 2],
    /// Thumb position in logical viewport pixels, clamped to the outer ring.
    pub current: [Fixed; 2],
    /// Outer ring radius in logical pixels.
    pub radius: Fixed,
    /// Normalized simulation-space movement vector (`+x` right, `+y` up).
    pub axis: [Fixed; 2],
    /// Clock timestamp when the stick was last released, for smooth fade-out.
    pub fade_ms: u64,
    /// Right-half swipe pointer for third-person camera rotation.
    pub look_pointer_id: Option<i32>,
    pub look_last_x: Fixed,
    /// Last touch position of an active 3D look swipe (for tactile HUD cue).
    pub look_pos: [Fixed; 2],
    /// Accumulated horizontal swipe turn rate for legacy/combiner callers (`-1..=1`).
    pub look_turn: Fixed,
    /// Direct 1:1 angular displacement (degrees) accumulated from 3D touch look-drag
    /// since the last tick, applied without `dt * TURN_RATE` throttling.
    pub look_delta_deg: Fixed,
    /// True once a 3D look touch has actively dragged past tap threshold.
    pub look_dragging: bool,
    /// Right-half floating twin-stick aim joystick (2D top-down manual bullet steering).
    pub aim_active: bool,
    pub aim_pointer_id: Option<i32>,
    pub aim_origin: [Fixed; 2],
    pub aim_current: [Fixed; 2],
    pub aim_radius: Fixed,
    /// Normalized screen-space aim direction (`+x` right, `+y` up).
    pub aim_axis: [Fixed; 2],
    pub aim_fade_ms: u64,
}

impl Default for TouchStickState {
    fn default() -> Self {
        Self {
            tap: None,
            active: false,
            pointer_id: None,
            origin: [Fixed::ZERO; 2],
            current: [Fixed::ZERO; 2],
            radius: Fixed::from_int(46),
            axis: [Fixed::ZERO; 2],
            fade_ms: 0,
            look_pointer_id: None,
            look_last_x: Fixed::ZERO,
            look_pos: [Fixed::ZERO; 2],
            look_turn: Fixed::ZERO,
            look_delta_deg: Fixed::ZERO,
            look_dragging: false,
            aim_active: false,
            aim_pointer_id: None,
            aim_origin: [Fixed::ZERO; 2],
            aim_current: [Fixed::ZERO; 2],
            aim_radius: Fixed::from_int(46),
            aim_axis: [Fixed::ZERO; 2],
            aim_fade_ms: 0,
        }
    }
}

impl TouchStickState {
    pub fn clear(&mut self) {
        self.tap = None;
        self.active = false;
        self.pointer_id = None;
        self.axis = [Fixed::ZERO; 2];
        self.look_pointer_id = None;
        self.look_pos = [Fixed::ZERO; 2];
        self.look_turn = Fixed::ZERO;
        self.look_delta_deg = Fixed::ZERO;
        self.look_dragging = false;
        self.aim_active = false;
        self.aim_pointer_id = None;
        self.aim_axis = [Fixed::ZERO; 2];
    }
}

/// Non-observed input latch. Combines digital keyboard bits, gamepad analog
/// axes and the floating touch joystick into a single movement and camera-turn
/// source read by the step system each frame.
#[derive(Clone, Copy, Debug)]
pub struct InputState {
    pub held: u8,
    /// Physical keys currently latching held move/turn bits so key releases stay
    /// symmetric under custom keybinds (e.g. ESDF) and live rebind changes.
    pub(crate) held_keys: [Option<(PhysicalKey, u8)>; 8],
    pub(crate) arrows: AimKeys,
    pub(crate) dpad: AimKeys,
    pub focused: bool,
    pub suspended: bool,
    /// Pointer position in logical pixels, and whether it is over the surface.
    pub pointer: [Fixed; 2],
    pub pointer_present: bool,
    /// Gamepad left-stick analog movement (`+x` right, `+y` up).
    pub analog_move: [Fixed; 2],
    /// Gamepad right-stick horizontal turn (`-1..=1`).
    pub analog_turn: Fixed,
    /// Gamepad right-stick 2D aim vector (`+x` right, `+y` up) for twin-stick Manual Aim.
    pub analog_aim: [Fixed; 2],
    /// Floating virtual joystick & touch camera swipe state.
    pub stick: TouchStickState,
    /// Pending primary mouse/pen tap on the combat playfield (for focus targeting).
    pub(crate) mouse_tap: Option<target::Tap>,
    /// Last observed logical viewport size, used for touch hit-zone layout.
    pub viewport: [Fixed; 2],
}

impl Default for InputState {
    fn default() -> Self {
        Self {
            held: 0,
            held_keys: [None; 8],
            arrows: AimKeys::default(),
            dpad: AimKeys::default(),
            focused: true,
            suspended: false,
            pointer: [Fixed::ZERO; 2],
            pointer_present: false,
            analog_move: [Fixed::ZERO; 2],
            analog_turn: Fixed::ZERO,
            analog_aim: [Fixed::ZERO; 2],
            stick: TouchStickState::default(),
            mouse_tap: None,
            viewport: [Fixed::from_int(1280), Fixed::from_int(720)],
        }
    }
}

impl InputState {
    pub fn set_move(&mut self, control: MoveControl, pressed: bool) {
        if pressed {
            self.held |= control.bit();
        } else {
            self.held &= !control.bit();
        }
    }

    pub fn set_turn(&mut self, control: TurnControl, pressed: bool) {
        if pressed {
            self.held |= control.bit();
        } else {
            self.held &= !control.bit();
        }
    }

    pub(crate) fn set_move_key(&mut self, key: PhysicalKey, control: MoveControl, pressed: bool) {
        self.set_control_key(key, control.bit(), pressed);
    }

    pub(crate) fn set_turn_key(&mut self, key: PhysicalKey, control: TurnControl, pressed: bool) {
        self.set_control_key(key, control.bit(), pressed);
    }

    fn set_control_key(&mut self, key: PhysicalKey, bit: u8, pressed: bool) {
        if pressed {
            let mut empty = None;
            let mut found = false;
            for (i, slot) in self.held_keys.iter().enumerate() {
                match *slot {
                    Some((k, b)) if k == key && b == bit => {
                        found = true;
                        break;
                    }
                    None if empty.is_none() => empty = Some(i),
                    _ => {}
                }
            }
            if !found && let Some(i) = empty {
                self.held_keys[i] = Some((key, bit));
            }
            self.held |= bit;
        } else {
            self.release_control_key(key, Some(bit));
        }
    }

    /// Release any held move/turn bit latched by `key`, plus `active_bit` from
    /// the current custom keybind table, without clearing bits still held by
    /// other physical keys.
    pub(crate) fn release_control_key(&mut self, key: PhysicalKey, active_bit: Option<u8>) {
        let mut cleared = active_bit.unwrap_or(0);
        for slot in &mut self.held_keys {
            if let Some((k, b)) = *slot
                && k == key
            {
                cleared |= b;
                *slot = None;
            }
        }
        if cleared == 0 {
            return;
        }
        let mut still_held = 0u8;
        for (_, b) in self.held_keys.into_iter().flatten() {
            still_held |= b;
        }
        self.held &= !(cleared & !still_held);
    }

    /// -1, 0 or +1: discrete camera turn direction (kept for existing callers).
    pub fn turn_input(&self) -> i8 {
        i8::from(self.held & TurnControl::Right.bit() != 0)
            - i8::from(self.held & TurnControl::Left.bit() != 0)
    }

    /// Smooth camera turn in `[-1, 1]` combining keyboard, gamepad right stick
    /// and touch swipe.
    pub fn turn_input_fixed(&self) -> Fixed {
        self.camera_turn(false)
    }

    /// Smooth camera turn in `[-1, 1]` combining keyboard, gamepad right stick
    /// (active in both Auto and Manual Aim for 3D over-the-shoulder control),
    /// and touch swipes.
    pub(crate) fn camera_turn(&self, _manual: bool) -> Fixed {
        let key = Fixed::from_int(i32::from(self.turn_input()));
        (key + self.analog_turn + self.stick.look_turn).clamp(-Fixed::ONE, Fixed::ONE)
    }

    /// Direct angular degrees accumulated by touch look-drag since last tick.
    pub(crate) fn touch_look_delta_deg(&self) -> Fixed {
        self.stick.look_delta_deg
    }

    /// Camera turn rate from keyboard/gamepad (plus legacy `look_turn` only when
    /// direct `look_delta_deg` is not active).
    pub(crate) fn camera_turn_rate(&self, _manual: bool) -> Fixed {
        let key = Fixed::from_int(i32::from(self.turn_input()));
        let touch = if self.stick.look_delta_deg.is_zero() {
            self.stick.look_turn
        } else {
            Fixed::ZERO
        };
        (key + self.analog_turn + touch).clamp(-Fixed::ONE, Fixed::ONE)
    }

    /// Decay single-frame touch swipe turn after the camera consumes it.
    pub fn consume_touch_turn(&mut self) {
        self.stick.look_turn = Fixed::ZERO;
        self.stick.look_delta_deg = Fixed::ZERO;
    }

    pub fn clear(&mut self) {
        self.held = 0;
        self.held_keys = [None; 8];
        self.arrows = AimKeys::default();
        self.dpad = AimKeys::default();
        self.analog_move = [Fixed::ZERO; 2];
        self.analog_turn = Fixed::ZERO;
        self.analog_aim = [Fixed::ZERO; 2];
        self.mouse_tap = None;
        self.stick.clear();
    }

    pub fn set_pointer(&mut self, x: Fixed, y: Fixed, present: bool) {
        self.pointer = [x, y];
        self.pointer_present = present;
    }

    pub fn set_analog_move(&mut self, x: Fixed, y: Fixed) {
        self.analog_move = [x, y];
    }

    pub fn set_analog_turn(&mut self, x: Fixed) {
        self.analog_turn = x.clamp(-Fixed::ONE, Fixed::ONE);
    }

    pub fn set_analog_aim(&mut self, x: Fixed, y: Fixed) {
        self.analog_aim = [x, y];
    }

    /// Normalized right-stick aim direction when magnitude exceeds `0.25`
    /// deadzone (used in 2D Auto Aim for twin-stick temporary override).
    pub(crate) fn analog_aim_override(&self) -> Option<MoveInput> {
        let [ax, ay] = self.analog_aim;
        let len_sq = ax * ax + ay * ay;
        if len_sq > Fixed::from_ratio(1, 16) {
            let len = len_sq.sqrt();
            if len > Fixed::ZERO {
                return Some(MoveInput {
                    x: ax / len,
                    y: ay / len,
                });
            }
        }
        None
    }

    pub(crate) fn aim_axis(&self, mode: InputMode) -> Option<MoveInput> {
        match mode {
            InputMode::Touch => {
                // Dedicated 360° cyan aim stick works identically in 2D and 3D.
                // Open right-half 3D camera look-swipes never hijack auto-aim.
                let [ax, ay] = self.stick.aim_axis;
                if !ax.is_zero() || !ay.is_zero() {
                    Some(MoveInput { x: ax, y: ay })
                } else {
                    None
                }
            }
            InputMode::Keyboard => self.arrows.axis().or_else(|| self.dpad.axis()),
            InputMode::Gamepad => self
                .dpad
                .axis()
                .or_else(|| self.analog_aim_override())
                .or_else(|| self.arrows.axis()),
        }
    }

    pub fn move_input(&self) -> MoveInput {
        let kx = i8::from(self.held & MoveControl::Right.bit() != 0)
            - i8::from(self.held & MoveControl::Left.bit() != 0);
        // The arena camera renders larger sim `y` toward the top of the screen
        // (world z is its forward axis), so "up" is +y and "down" is -y.
        let ky = i8::from(self.held & MoveControl::Up.bit() != 0)
            - i8::from(self.held & MoveControl::Down.bit() != 0);
        let mut fx = Fixed::from_int(i32::from(kx)) + self.analog_move[0] + self.stick.axis[0];
        let mut fy = Fixed::from_int(i32::from(ky)) + self.analog_move[1] + self.stick.axis[1];
        let len = (fx * fx + fy * fy).sqrt();
        if len > Fixed::ONE {
            fx = fx / len;
            fy = fy / len;
        }
        MoveInput { x: fx, y: fy }
    }
}

#[event]
pub fn key(
    event: event!(Key),
    game: model!(Game),
    window_mode: res!(optional WindowModeControl),
    focus: res!(optional FocusState),
    editors: query!(TextEditing),
    commands: commands!(),
) -> bool {
    let Some(key) = event.physical else {
        return false;
    };
    #[cfg(target_arch = "wasm32")]
    if key == PhysicalKey::F11
        || (matches!(key, PhysicalKey::Enter | PhysicalKey::NumpadEnter)
            && event.modifiers.is_some_and(|mods| mods.alt))
    {
        if event.pressed && event.repeat != Some(true) {
            let fs = crate::web::toggle_fullscreen();
            game.update(|g| g.fullscreen = fs);
        }
        return true;
    }
    #[cfg(all(feature = "desktop", not(target_arch = "wasm32")))]
    if key == PhysicalKey::F11
        || (matches!(key, PhysicalKey::Enter | PhysicalKey::NumpadEnter)
            && event.modifiers.is_some_and(|mods| mods.alt))
    {
        if event.pressed && event.repeat != Some(true) {
            if let Some(ctrl) = window_mode.as_deref() {
                let _ = ctrl.toggle_fullscreen();
            } else {
                crate::settings::toggle_fullscreen();
            }
        }
        return true;
    }
    #[cfg(not(all(feature = "desktop", not(target_arch = "wasm32"))))]
    let _ = window_mode;
    // While a TextInput (such as the CharSelect seed box) holds keyboard focus,
    // let typing, Enter/Submitted, and Ctrl/Cmd+A/C/V/X reach TextEditing; only
    // Escape blurs focus back to game navigation.
    let editing_focused = focus
        .as_deref()
        .and_then(|f| f.focused)
        .is_some_and(|e| editors.get(e).is_some());
    if editing_focused {
        if key == PhysicalKey::Escape {
            if event.pressed && event.repeat != Some(true) {
                commands.blur();
            }
            return true;
        }
        return false;
    }
    let mut handled = false;
    game.update(|game| {
        if event.pressed {
            game.set_input_mode(InputMode::Keyboard);
            if event.repeat != Some(true) {
                let is_skip_key = match game.cine {
                    crate::model::Cine::BossIntro { .. } | crate::model::Cine::Transform { .. } => {
                        matches!(
                            key,
                            PhysicalKey::Space | PhysicalKey::Enter | PhysicalKey::Escape
                        )
                    }
                    crate::model::Cine::StoryBeat { .. } => {
                        matches!(key, PhysicalKey::Space | PhysicalKey::Enter)
                    }
                    _ => false,
                };
                if is_skip_key
                    && game.pending_run_change.is_none()
                    && !game.settings_ui().get().open
                    && game.skip_cine()
                {
                    handled = true;
                    return;
                }
            }
        }
        handled = game.on_key(key, event.pressed, event.repeat == Some(true));
    });
    handled
}

#[event]
pub fn focus(event: event!(HostFocusChanged), game: model!(Game)) {
    game.set_focus(event.focused);
}

#[event]
pub fn visibility(event: event!(HostVisibilityChanged), game: model!(Game)) {
    if !event.visible {
        game.save_progress();
    }
    game.set_visible(event.visible);
}

#[event]
pub fn suspended(_event: event!(Suspended), game: model!(Game)) {
    game.save_progress();
}

#[event]
pub fn quit(_event: event!(Quit), game: model!(Game)) {
    game.save_progress();
}

/// App-level raw pointer press fallback:
/// - Switches `InputMode::Touch` when any touch hits menus or HUD buttons
///   without preventing the button's `Tap` gesture.
/// - Handles right-click (Dash) and middle-click (Toggle Aim) anywhere during
///   live combat using native `PointerButton`, replacing SDL/DOM mouse hacks.
#[event]
pub fn pointer_down(event: event!(PointerDown), game: model!(Game)) -> bool {
    match event.kind {
        PointerKind::Touch => {
            game.update(|g| g.set_input_mode(InputMode::Touch));
            false
        }
        PointerKind::Mouse | PointerKind::Pen => {
            if !matches!(
                event.button,
                PointerButton::Secondary | PointerButton::Middle
            ) {
                return false;
            }
            let mut handled = false;
            game.update(|g| {
                if !g.input.focused || g.input.suspended || !combat_input_enabled(g) {
                    return;
                }
                g.set_input_mode(InputMode::Keyboard);
                g.input.set_pointer(event.x, event.y, true);
                match event.button {
                    PointerButton::Secondary => {
                        g.dispatch_action(UiAction::Dash);
                        handled = true;
                    }
                    PointerButton::Middle => {
                        g.dispatch_action(UiAction::ToggleAim);
                        handled = true;
                    }
                    _ => {}
                }
            });
            handled
        }
        PointerKind::Unknown => false,
    }
}

/// Playfield `PointerDown` handler mounted below `combat_hud`. Returning
/// `BubbleControl::Prevent` engages `mirui`'s per-pointer `RawPointerCapture`
/// so combat thumb drags stay locked to the playfield while another finger
/// taps HUD buttons concurrently.
#[event]
pub fn playfield_down(event: event!(PointerDown), game: model!(Game)) -> BubbleControl {
    let now_ms = clock_now_ns() / 1_000_000;
    let mut capture = false;
    game.update(|g| match event.kind {
        PointerKind::Touch => {
            if !g.input.focused || g.input.suspended {
                return;
            }
            let sample = TouchSample {
                phase: TouchPhase::Down,
                id: i32::from(event.id),
                x: event.x,
                y: event.y,
            };
            let claimed = crate::touch::apply_sample(g, sample, now_ms);
            let tap_started = g
                .input
                .stick
                .tap
                .is_some_and(|t| t.id() == i32::from(event.id));
            capture = claimed || tap_started;
        }
        PointerKind::Mouse | PointerKind::Pen => {
            if !g.input.focused || g.input.suspended || !combat_input_enabled(g) {
                return;
            }
            g.set_input_mode(InputMode::Keyboard);
            g.input.set_pointer(event.x, event.y, true);
            match event.button {
                PointerButton::Secondary => {
                    g.dispatch_action(UiAction::Dash);
                    capture = true;
                }
                PointerButton::Middle => {
                    g.dispatch_action(UiAction::ToggleAim);
                    capture = true;
                }
                PointerButton::Primary => {
                    if !g.cine.hides_hud() {
                        g.input.mouse_tap = Some(target::Tap::begin(
                            i32::from(event.id),
                            event.x,
                            event.y,
                            now_ms,
                        ));
                        capture = true;
                    }
                }
            }
        }
        PointerKind::Unknown => {}
    });
    if capture {
        BubbleControl::Prevent
    } else {
        BubbleControl::Allow
    }
}

#[event]
pub fn playfield_move(event: event!(PointerMove), game: model!(Game)) -> BubbleControl {
    let now_ms = clock_now_ns() / 1_000_000;
    let mut handled = false;
    game.update(|g| match event.kind {
        PointerKind::Touch => {
            let sample = TouchSample {
                phase: TouchPhase::Move,
                id: i32::from(event.id),
                x: event.x,
                y: event.y,
            };
            handled = crate::touch::apply_sample(g, sample, now_ms);
        }
        PointerKind::Mouse | PointerKind::Pen => {
            target::Tap::cancel_drag(
                &mut g.input.mouse_tap,
                i32::from(event.id),
                event.x,
                event.y,
            );
        }
        PointerKind::Unknown => {}
    });
    if handled {
        BubbleControl::Prevent
    } else {
        BubbleControl::Allow
    }
}

#[event]
pub fn playfield_up(event: event!(PointerUp), game: model!(Game)) -> BubbleControl {
    let now_ms = clock_now_ns() / 1_000_000;
    let mut handled = false;
    game.update(|g| match event.kind {
        PointerKind::Touch => {
            let sample = TouchSample {
                phase: TouchPhase::Up,
                id: i32::from(event.id),
                x: event.x,
                y: event.y,
            };
            handled = crate::touch::apply_sample(g, sample, now_ms);
        }
        PointerKind::Mouse | PointerKind::Pen => {
            if event.button == PointerButton::Primary {
                let click = target::Tap::end(
                    &mut g.input.mouse_tap,
                    i32::from(event.id),
                    event.x,
                    event.y,
                    now_ms,
                );
                if click.is_some() && g.input.focused && !g.input.suspended {
                    target::select(g, click);
                    handled = true;
                }
            }
        }
        PointerKind::Unknown => {}
    });
    if handled {
        BubbleControl::Prevent
    } else {
        BubbleControl::Allow
    }
}

#[event]
pub fn playfield_cancel(event: event!(PointerCancel), game: model!(Game)) -> BubbleControl {
    let now_ms = clock_now_ns() / 1_000_000;
    let mut handled = false;
    game.update(|g| match event.kind {
        PointerKind::Touch => {
            let sample = TouchSample {
                phase: TouchPhase::Cancel,
                id: i32::from(event.id),
                x: event.x,
                y: event.y,
            };
            handled = crate::touch::apply_sample(g, sample, now_ms);
        }
        PointerKind::Mouse | PointerKind::Pen => {
            g.input.mouse_tap = None;
        }
        PointerKind::Unknown => {}
    });
    if handled {
        BubbleControl::Prevent
    } else {
        BubbleControl::Allow
    }
}

/// Map a physical key to a movement control, if it is one.
pub fn move_control(key: PhysicalKey) -> Option<MoveControl> {
    match key {
        PhysicalKey::KeyW => Some(MoveControl::Up),
        PhysicalKey::KeyS => Some(MoveControl::Down),
        PhysicalKey::KeyA => Some(MoveControl::Left),
        PhysicalKey::KeyD => Some(MoveControl::Right),
        _ => None,
    }
}

/// Map a physical key to a menu navigation direction (arrows + WASD).
pub fn nav_dir(key: PhysicalKey) -> Option<NavDir> {
    match key {
        PhysicalKey::ArrowUp | PhysicalKey::KeyW => Some(NavDir::Up),
        PhysicalKey::ArrowDown | PhysicalKey::KeyS => Some(NavDir::Down),
        PhysicalKey::ArrowLeft | PhysicalKey::KeyA => Some(NavDir::Left),
        PhysicalKey::ArrowRight | PhysicalKey::KeyD => Some(NavDir::Right),
        _ => None,
    }
}

/// Map arrow keys only to a menu navigation direction (used on Shop, Pause,
/// Title, and Results so leftover combat `WASD` taps cannot hijack menu focus).
pub fn arrow_nav_dir(key: PhysicalKey) -> Option<NavDir> {
    match key {
        PhysicalKey::ArrowUp => Some(NavDir::Up),
        PhysicalKey::ArrowDown => Some(NavDir::Down),
        PhysicalKey::ArrowLeft => Some(NavDir::Left),
        PhysicalKey::ArrowRight => Some(NavDir::Right),
        _ => None,
    }
}

/// Map a physical key to a camera turn, if it is one.
pub fn turn_control(key: PhysicalKey) -> Option<TurnControl> {
    match key {
        PhysicalKey::KeyQ => Some(TurnControl::Left),
        PhysicalKey::KeyE => Some(TurnControl::Right),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn move_input_clamps_combined_keyboard_and_analog_vector() {
        let mut state = InputState::default();
        state.set_analog_move(Fixed::from_f32(0.8), Fixed::from_f32(0.8));
        let m = state.move_input();
        let len = (m.x * m.x + m.y * m.y).sqrt();
        assert!(len <= Fixed::from_f32(1.02));
        assert!(m.x > Fixed::ZERO && m.y > Fixed::ZERO);
    }

    #[test]
    fn turn_input_fixed_combines_sources_and_clamps() {
        let mut state = InputState::default();
        state.set_analog_turn(Fixed::from_f32(0.6));
        state.stick.look_turn = Fixed::from_f32(0.7);
        assert_eq!(state.turn_input_fixed(), Fixed::ONE);
        state.consume_touch_turn();
        assert!(state.turn_input_fixed() < Fixed::ONE);
    }

    #[test]
    fn secondary_and_middle_mouse_buttons_fire_only_in_live_combat() {
        use crate::sim::{AimMode, RunMode};
        use mirui::input::event::sim::{SimCommand, SimulatedInput, sim_input_system};
        use mirui::surface::InputEvent;

        let mut app = App::headless(800, 500);
        let game = crate::install(&mut app);
        app.add_system(sim_input_system::system());
        let send_at = |app: &mut App<_, _>, button: PointerButton, x: i32, y: i32| {
            let x = Fixed::from_int(x);
            let y = Fixed::from_int(y);
            app.add_resource(SimulatedInput::new(vec![
                SimCommand::at(
                    0,
                    InputEvent::PointerDown {
                        kind: PointerKind::Mouse,
                        id: 0,
                        button,
                        x,
                        y,
                    },
                ),
                SimCommand::at(
                    0,
                    InputEvent::PointerUp {
                        kind: PointerKind::Mouse,
                        id: 0,
                        button,
                        x,
                        y,
                    },
                ),
            ]));
            app.tick();
        };
        let send = |app: &mut App<_, _>, button: PointerButton| send_at(app, button, 400, 250);

        // Outside battle (Title): ignored.
        send(&mut app, PointerButton::Middle);
        send(&mut app, PointerButton::Secondary);

        game.set_mode(RunMode::Classic);
        game.start_run();
        game.update(|g| {
            g.skip_cine();
        });
        app.tick();
        app.render().unwrap();

        game.read(|g| {
            assert_eq!(g.sim.active.aim_mode, AimMode::Auto);
            assert!(g.sim.dash.cooldown.is_zero());
        });

        // Primary click does not dash or toggle aim.
        send(&mut app, PointerButton::Primary);
        game.read(|g| {
            assert_eq!(g.sim.active.aim_mode, AimMode::Auto);
            assert!(g.sim.dash.cooldown.is_zero());
        });

        // Middle click toggles manual aim and switches mode back to Keyboard.
        game.update(|g| g.set_input_mode(InputMode::Gamepad));
        send(&mut app, PointerButton::Middle);
        game.read(|g| {
            assert_eq!(g.input_mode, InputMode::Keyboard);
            assert_eq!(g.sim.active.aim_mode, AimMode::Manual);
        });

        // Right click north of center dashes straight north (+y in sim).
        send_at(&mut app, PointerButton::Secondary, 400, 100);
        game.read(|g| {
            assert!(g.sim.dash.cooldown.is_positive());
            assert!(g.sim.dash.dir_y > Fixed::from_ratio(99, 100));
        });

        // Paused: secondary and middle clicks are ignored.
        game.update(|g| {
            g.sim.dash = Default::default();
            g.toggle_pause();
        });
        app.tick();
        send(&mut app, PointerButton::Middle);
        send(&mut app, PointerButton::Secondary);
        game.read(|g| {
            assert!(g.paused);
            assert_eq!(g.sim.active.aim_mode, AimMode::Manual);
            assert!(g.sim.dash.cooldown.is_zero());
        });
    }
}
