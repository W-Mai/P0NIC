//! Runtime settings: the bridge from the saved record to the audio mixer, the
//! host's frame pacing and the render resolution.
//!
//! `Save` is the source of truth. [`apply`] pushes it into the sinks that live
//! outside the model — the audio host, the host's frame loop and whatever owns
//! the render resolution — at startup and after every change; [`apply_values`]
//! does the same from raw values, for the one caller that has no game handle
//! yet.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use mirui::core::model::ModelHandle;
use mirui::core::reactive::Effect;
use mirui::input::event::input::PhysicalKey;
use mirui::prelude::*;

use crate::audio;
use crate::model::GameHandle;
use crate::surface::ResolutionHandle;

/// Frame-rate caps the settings screen offers, in frames per second; 0 is
/// uncapped.
pub const FPS_CAPS: [u8; 4] = [0, 30, 60, 120];
/// Opacity steps for friendly combat VFX (percent).
pub const FRIENDLY_VFX_ALPHAS: [u8; 4] = [100, 75, 50, 25];
/// Scale presets for touch HUD controls (percent).
pub const TOUCH_SCALES: [u8; 3] = [80, 100, 120];
/// Opacity presets for touch HUD controls (percent).
pub const TOUCH_OPACITIES: [u8; 3] = [40, 70, 100];

pub const fn clamp_friendly_vfx_alpha(pct: u8) -> u8 {
    match pct {
        0..=37 => 25,
        38..=62 => 50,
        63..=87 => 75,
        _ => 100,
    }
}

pub const fn clamp_touch_scale(pct: u8) -> u8 {
    match pct {
        0..=90 => 80,
        91..=110 => 100,
        _ => 120,
    }
}

pub const fn clamp_touch_opacity(pct: u8) -> u8 {
    match pct {
        0..=55 => 40,
        56..=85 => 70,
        _ => 100,
    }
}

/// Internal render target, independent of the UI coordinate system.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RenderChoice {
    /// Fit the logical window inside a 1280×720 budget, rotated in portrait.
    Window,
    /// Older saves can request a percentage of the automatic target.
    Scale(u8),
    /// Fixed short edge, keeping the window aspect across resizes and rotations.
    Height(u16),
}

/// Fit without upscaling. The same bounds work in either orientation.
pub(crate) fn fit_size((w, h): (u16, u16), max_long: u16, max_short: u16) -> (u16, u16) {
    let (w, h) = (w.max(1), h.max(1));
    let (mw, mh) = if w >= h {
        (max_long, max_short)
    } else {
        (max_short, max_long)
    };
    let scale = (f64::from(mw) / f64::from(w))
        .min(f64::from(mh) / f64::from(h))
        .min(1.0);
    let scaled = |n| (f64::from(n) * scale).round().max(1.0) as u16;
    (scaled(w), scaled(h))
}

/// The UI gets a stable display-density canvas. Prefer integer multiples of
/// the logical bitmap fonts and bound large monitors and high-DPI tablets.
#[cfg(test)]
pub(crate) fn ui_pixels(css: (u16, u16), logical: (u16, u16), dpr: f64) -> (u16, u16) {
    let pixels = |n| (f64::from(n) * dpr).round().clamp(1., f64::from(u16::MAX)) as u16;
    let (w, h) = fit_size((pixels(css.0), pixels(css.1)), 2560, 1440);
    let (lw, lh) = logical;
    let scale = (w / lw.max(1)).min(h / lh.max(1)).clamp(1, 3);
    (lw.saturating_mul(scale), lh.saturating_mul(scale))
}

impl RenderChoice {
    /// Input is the CSS or desktop logical extent, never device-pixel dimensions.
    pub fn render_size(self, window: (u16, u16)) -> (u16, u16) {
        match self {
            Self::Window => fit_size(window, 1280, 720),
            Self::Scale(percent) => {
                let (w, h) = Self::Window.render_size(window);
                let share = |n: u16| {
                    ((u32::from(n) * u32::from(percent.clamp(10, 100)) + 50) / 100).max(1) as u16
                };
                (share(w), share(h))
            }
            Self::Height(short) => {
                // Bound the long edge too: a one-pixel-high window must not
                // request a framebuffer thousands of times wider than normal.
                let (w, h) = (window.0.max(1), window.1.max(1));
                let short = f64::from(short.max(1));
                let scale = (short / f64::from(w.min(h))).min(2.5 * short / f64::from(w.max(h)));
                let scaled = |n| (f64::from(n) * scale).round().max(1.0) as u16;
                (scaled(w), scaled(h))
            }
        }
    }
}

/// Save indices are stable, including the two legacy percentage presets.
pub const RENDER_CHOICES: [RenderChoice; 6] = [
    RenderChoice::Window,
    RenderChoice::Height(720),
    RenderChoice::Height(540),
    RenderChoice::Height(360),
    RenderChoice::Scale(75),
    RenderChoice::Scale(50),
];

/// Whatever owns the render resolution: the scaled surface on the desktop,
/// the canvas on the web.
type RenderSink = Rc<dyn Fn(RenderChoice)>;

thread_local! {
    static LEVELS: Cell<(u8, u8)> = const { Cell::new((100, 100)) };
    static SHAKE: Cell<bool> = const { Cell::new(true) };
    static TRANSFORM_CINE: Cell<bool> = const { Cell::new(true) };
    static FRIENDLY_VFX_ALPHA: Cell<u8> = const { Cell::new(100) };
    static ENEMY_BULLET_CONTRAST: Cell<bool> = const { Cell::new(false) };
    static HAPTICS: Cell<bool> = const { Cell::new(true) };
    static TOUCH_LEFT_HANDED: Cell<bool> = const { Cell::new(false) };
    static TOUCH_SCALE: Cell<u8> = const { Cell::new(100) };
    static TOUCH_OPACITY: Cell<u8> = const { Cell::new(100) };
    static TOUCH_FIXED_STICK: Cell<bool> = const { Cell::new(false) };
    static KEYBINDS: Cell<[u8; 16]> = const { Cell::new([0; 16]) };
    static FULLSCREEN_TOGGLE: Cell<bool> = const { Cell::new(false) };
    static FPS: Cell<u8> = const { Cell::new(0) };
    static FPS_LOCK: Cell<Option<u32>> = const { Cell::new(None) };
    static RES: Cell<u8> = const { Cell::new(0) };
    static SINK: RefCell<Option<RenderSink>> = const { RefCell::new(None) };
}

/// Holds the reactive settings effect as an ECS resource so its lifetime
/// matches `App` and it is disposed cleanly when `App` drops.
struct SettingsSync(#[allow(dead_code)] Effect);

/// Subscribes a reactive [`Effect`] to the persisted settings fields on
/// `SaveHandle` so any save mutation automatically pushes updated audio
/// volumes, screen shake, clarity, touch, keybinds, FPS cap, and render
/// resolution into the runtime sinks.
pub(crate) fn install<B: Surface, F: RendererFactory<B>>(app: &mut App<B, F>, game: &GameHandle) {
    let save = game.read(|state| state.save.clone());
    let game = game.clone();
    let effect = Effect::new(move || {
        let music = save.music();
        let sfx = save.sfx();
        let shake = save.shake();
        let transform_cine = save.transform_cine();
        let fps_cap = save.fps_cap();
        let render_res = save.render_res();
        let friendly_vfx_alpha = save.friendly_vfx_alpha();
        let enemy_bullet_contrast = save.enemy_bullet_contrast();
        let haptics = save.haptics();
        let touch_left_handed = save.touch_left_handed();
        let touch_scale = save.touch_scale();
        let touch_opacity = save.touch_opacity();
        let touch_fixed_stick = save.touch_fixed_stick();
        let keybinds = save.keybinds();
        apply_values(music, sfx, shake, fps_cap, render_res);
        set_transform_cine(transform_cine);
        apply_extended(
            friendly_vfx_alpha,
            enemy_bullet_contrast,
            haptics,
            touch_left_handed,
            touch_scale,
            touch_opacity,
            touch_fixed_stick,
            keybinds,
        );
        if !shake && game.read(|g| g.fx.shake != 0.0) {
            // The model only clears the amplitude while it ticks, so a switch
            // thrown from a menu has to drop the leftover itself.
            game.update(|g| g.fx.shake = 0.0);
        }
    });
    app.add_resource(SettingsSync(effect));
}

/// Pushes the saved settings into every runtime sink. Call it at startup and
/// after each change.
pub fn apply(game: &GameHandle) {
    let save = game.read(|state| state.save.clone());
    let (
        music,
        sfx,
        shake,
        transform_cine,
        fps_cap,
        render_res,
        friendly_vfx_alpha,
        enemy_bullet_contrast,
        haptics,
        touch_left_handed,
        touch_scale,
        touch_opacity,
        touch_fixed_stick,
        keybinds,
    ) = save.read(|s| {
        (
            s.music,
            s.sfx,
            s.shake,
            s.transform_cine,
            s.fps_cap,
            s.render_res,
            s.friendly_vfx_alpha,
            s.enemy_bullet_contrast,
            s.haptics,
            s.touch_left_handed,
            s.touch_scale,
            s.touch_opacity,
            s.touch_fixed_stick,
            s.keybinds,
        )
    });
    apply_values(music, sfx, shake, fps_cap, render_res);
    set_transform_cine(transform_cine);
    apply_extended(
        friendly_vfx_alpha,
        enemy_bullet_contrast,
        haptics,
        touch_left_handed,
        touch_scale,
        touch_opacity,
        touch_fixed_stick,
        keybinds,
    );
    if !shake {
        // The model only clears the amplitude while it ticks, so a switch
        // thrown from a menu has to drop the leftover itself.
        game.update(|g| g.fx.shake = 0.0);
    }
}

/// Push the extended v1.6 clarity, haptics, touch layout, and keybind settings
/// into thread-local runtime sinks.
#[allow(clippy::too_many_arguments)]
pub fn apply_extended(
    friendly_vfx_alpha: u8,
    enemy_bullet_contrast: bool,
    haptics: bool,
    touch_left_handed: bool,
    touch_scale: u8,
    touch_opacity: u8,
    touch_fixed_stick: bool,
    keybinds: [u8; 16],
) {
    FRIENDLY_VFX_ALPHA.with(|c| c.set(clamp_friendly_vfx_alpha(friendly_vfx_alpha)));
    ENEMY_BULLET_CONTRAST.with(|c| c.set(enemy_bullet_contrast));
    HAPTICS.with(|c| c.set(haptics));
    TOUCH_LEFT_HANDED.with(|c| c.set(touch_left_handed));
    TOUCH_SCALE.with(|c| c.set(clamp_touch_scale(touch_scale)));
    TOUCH_OPACITY.with(|c| c.set(clamp_touch_opacity(touch_opacity)));
    TOUCH_FIXED_STICK.with(|c| c.set(touch_fixed_stick));
    KEYBINDS.with(|c| c.set(keybinds));
}

/// [`apply`] from raw values, for a caller that has no game handle yet.
pub fn apply_values(music: u8, sfx: u8, shake: bool, fps_cap: u8, render_res: u8) {
    let (music, sfx) = (music.min(100), sfx.min(100));
    let render_res = render_res.min(RENDER_CHOICES.len() as u8 - 1);
    LEVELS.with(|levels| levels.set((music, sfx)));
    SHAKE.with(|on| on.set(shake));
    FPS.with(|fps| fps.set(fps_cap));
    RES.with(|res| res.set(render_res));
    audio::set_volumes(music, sfx);
    push(render_choice());
}

/// The music and sound-effect levels the audio host was last given.
pub fn levels() -> (u8, u8) {
    LEVELS.with(Cell::get)
}

/// Whether screen shake is on.
pub fn shake() -> bool {
    SHAKE.with(Cell::get)
}

/// Whether 3-piece transformation assembly cinematics are on.
pub fn transform_cine() -> bool {
    TRANSFORM_CINE.with(Cell::get)
}

/// Update the runtime transformation-cinematic toggle.
pub fn set_transform_cine(on: bool) {
    TRANSFORM_CINE.with(|slot| slot.set(on));
}

/// Friendly combat VFX opacity percent (`25 | 50 | 75 | 100`).
pub fn friendly_vfx_alpha() -> u8 {
    FRIENDLY_VFX_ALPHA.with(Cell::get)
}

/// Friendly combat VFX alpha multiplier in `0..=255` (`255` = 100% untouched).
pub fn friendly_vfx_alpha_u8() -> u8 {
    match friendly_vfx_alpha() {
        25 => 64,
        50 => 128,
        75 => 191,
        _ => 255,
    }
}

/// Whether high-contrast white+ink enemy bullet outlines are enabled.
pub fn enemy_bullet_contrast() -> bool {
    ENEMY_BULLET_CONTRAST.with(Cell::get)
}

/// Whether micro-haptics / gamepad rumble are enabled.
pub fn haptics() -> bool {
    HAPTICS.with(Cell::get)
}

/// Whether touch HUD layout is mirrored for left-handed play.
pub fn touch_left_handed() -> bool {
    TOUCH_LEFT_HANDED.with(Cell::get)
}

/// Saved touch control scale percent (`80 | 100 | 120`).
pub fn touch_scale() -> u8 {
    TOUCH_SCALE.with(Cell::get)
}

/// Saved touch HUD opacity percent (`40 | 70 | 100`).
pub fn touch_opacity() -> u8 {
    TOUCH_OPACITY.with(Cell::get)
}

/// Whether the left movement joystick stays anchored instead of floating.
pub fn touch_fixed_stick() -> bool {
    TOUCH_FIXED_STICK.with(Cell::get)
}

/// Saved combat keybind table (`0` = default).
pub fn keybinds() -> [u8; 16] {
    KEYBINDS.with(Cell::get)
}

/// Authoritative 16 rebindable combat actions (`Save::keybinds` slot order).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum CombatAction {
    MoveUp = 0,
    MoveDown = 1,
    MoveLeft = 2,
    MoveRight = 3,
    Dash = 4,
    Active = 5,
    Macro = 6,
    Camera = 7,
    QuickTurn = 8,
    Aim = 9,
    TurnLeft = 10,
    TurnRight = 11,
    Interact1 = 12,
    Interact2 = 13,
    Map = 14,
    Speed = 15,
}

impl CombatAction {
    pub const COUNT: usize = 16;
    pub const ALL: [Self; Self::COUNT] = [
        Self::MoveUp,
        Self::MoveDown,
        Self::MoveLeft,
        Self::MoveRight,
        Self::Dash,
        Self::Active,
        Self::Macro,
        Self::Camera,
        Self::QuickTurn,
        Self::Aim,
        Self::TurnLeft,
        Self::TurnRight,
        Self::Interact1,
        Self::Interact2,
        Self::Map,
        Self::Speed,
    ];

    pub const fn from_index(index: usize) -> Option<Self> {
        match index {
            0 => Some(Self::MoveUp),
            1 => Some(Self::MoveDown),
            2 => Some(Self::MoveLeft),
            3 => Some(Self::MoveRight),
            4 => Some(Self::Dash),
            5 => Some(Self::Active),
            6 => Some(Self::Macro),
            7 => Some(Self::Camera),
            8 => Some(Self::QuickTurn),
            9 => Some(Self::Aim),
            10 => Some(Self::TurnLeft),
            11 => Some(Self::TurnRight),
            12 => Some(Self::Interact1),
            13 => Some(Self::Interact2),
            14 => Some(Self::Map),
            15 => Some(Self::Speed),
            _ => None,
        }
    }

    pub const fn default_key(self) -> PhysicalKey {
        match self {
            Self::MoveUp => PhysicalKey::KeyW,
            Self::MoveDown => PhysicalKey::KeyS,
            Self::MoveLeft => PhysicalKey::KeyA,
            Self::MoveRight => PhysicalKey::KeyD,
            Self::Dash => PhysicalKey::ShiftLeft,
            Self::Active => PhysicalKey::Space,
            Self::Macro => PhysicalKey::KeyR,
            Self::Camera => PhysicalKey::KeyV,
            Self::QuickTurn => PhysicalKey::KeyX,
            Self::Aim => PhysicalKey::KeyF,
            Self::TurnLeft => PhysicalKey::KeyQ,
            Self::TurnRight => PhysicalKey::KeyE,
            Self::Interact1 => PhysicalKey::KeyG,
            Self::Interact2 => PhysicalKey::KeyH,
            Self::Map => PhysicalKey::KeyM,
            Self::Speed => PhysicalKey::KeyT,
        }
    }

    pub const fn default_code(self) -> u8 {
        match encode_key_raw(self.default_key()) {
            Some(c) => c,
            None => 0,
        }
    }
}

/// Stable `KeyCodeByte` wire encoding (`1..=69`; `0` = action default).
/// Rejects reserved system/navigation keys (`Escape`, `Enter`, `Tab`, `KeyP`,
/// `KeyB`, `F1..=F12`, `Super/Meta`).
pub const fn encode_bindable_key(key: PhysicalKey) -> Option<u8> {
    if matches!(
        key,
        PhysicalKey::Escape
            | PhysicalKey::Enter
            | PhysicalKey::NumpadEnter
            | PhysicalKey::Tab
            | PhysicalKey::KeyP
            | PhysicalKey::KeyB
            | PhysicalKey::SuperLeft
            | PhysicalKey::SuperRight
            | PhysicalKey::F1
            | PhysicalKey::F2
            | PhysicalKey::F3
            | PhysicalKey::F4
            | PhysicalKey::F5
            | PhysicalKey::F6
            | PhysicalKey::F7
            | PhysicalKey::F8
            | PhysicalKey::F9
            | PhysicalKey::F10
            | PhysicalKey::F11
            | PhysicalKey::F12
    ) {
        return None;
    }
    encode_key_raw(key)
}

const fn encode_key_raw(key: PhysicalKey) -> Option<u8> {
    use PhysicalKey::*;
    Some(match key {
        KeyA => 1,
        KeyB => 2,
        KeyC => 3,
        KeyD => 4,
        KeyE => 5,
        KeyF => 6,
        KeyG => 7,
        KeyH => 8,
        KeyI => 9,
        KeyJ => 10,
        KeyK => 11,
        KeyL => 12,
        KeyM => 13,
        KeyN => 14,
        KeyO => 15,
        KeyP => 16,
        KeyQ => 17,
        KeyR => 18,
        KeyS => 19,
        KeyT => 20,
        KeyU => 21,
        KeyV => 22,
        KeyW => 23,
        KeyX => 24,
        KeyY => 25,
        KeyZ => 26,
        Digit0 => 27,
        Digit1 => 28,
        Digit2 => 29,
        Digit3 => 30,
        Digit4 => 31,
        Digit5 => 32,
        Digit6 => 33,
        Digit7 => 34,
        Digit8 => 35,
        Digit9 => 36,
        Space => 37,
        ShiftLeft => 38,
        ShiftRight => 39,
        ControlLeft => 40,
        ControlRight => 41,
        AltLeft => 42,
        AltRight => 43,
        ArrowUp => 44,
        ArrowDown => 45,
        ArrowLeft => 46,
        ArrowRight => 47,
        Backspace => 48,
        BracketLeft => 49,
        BracketRight => 50,
        Semicolon => 51,
        Quote => 52,
        Comma => 53,
        Period => 54,
        Slash => 55,
        Backslash => 56,
        Minus => 57,
        Equal => 58,
        Backquote => 59,
        Numpad0 => 60,
        Numpad1 => 61,
        Numpad2 => 62,
        Numpad3 => 63,
        Numpad4 => 64,
        Numpad5 => 65,
        Numpad6 => 66,
        Numpad7 => 67,
        Numpad8 => 68,
        Numpad9 => 69,
        _ => return None,
    })
}

/// Decode a stable `KeyCodeByte` back to [`PhysicalKey`].
pub const fn decode_key_code(code: u8) -> Option<PhysicalKey> {
    use PhysicalKey::*;
    Some(match code {
        1 => KeyA,
        2 => KeyB,
        3 => KeyC,
        4 => KeyD,
        5 => KeyE,
        6 => KeyF,
        7 => KeyG,
        8 => KeyH,
        9 => KeyI,
        10 => KeyJ,
        11 => KeyK,
        12 => KeyL,
        13 => KeyM,
        14 => KeyN,
        15 => KeyO,
        16 => KeyP,
        17 => KeyQ,
        18 => KeyR,
        19 => KeyS,
        20 => KeyT,
        21 => KeyU,
        22 => KeyV,
        23 => KeyW,
        24 => KeyX,
        25 => KeyY,
        26 => KeyZ,
        27 => Digit0,
        28 => Digit1,
        29 => Digit2,
        30 => Digit3,
        31 => Digit4,
        32 => Digit5,
        33 => Digit6,
        34 => Digit7,
        35 => Digit8,
        36 => Digit9,
        37 => Space,
        38 => ShiftLeft,
        39 => ShiftRight,
        40 => ControlLeft,
        41 => ControlRight,
        42 => AltLeft,
        43 => AltRight,
        44 => ArrowUp,
        45 => ArrowDown,
        46 => ArrowLeft,
        47 => ArrowRight,
        48 => Backspace,
        49 => BracketLeft,
        50 => BracketRight,
        51 => Semicolon,
        52 => Quote,
        53 => Comma,
        54 => Period,
        55 => Slash,
        56 => Backslash,
        57 => Minus,
        58 => Equal,
        59 => Backquote,
        60 => Numpad0,
        61 => Numpad1,
        62 => Numpad2,
        63 => Numpad3,
        64 => Numpad4,
        65 => Numpad5,
        66 => Numpad6,
        67 => Numpad7,
        68 => Numpad8,
        69 => Numpad9,
        _ => return None,
    })
}

/// Short ASCII HUD badge label (`<= 6` chars) for a stable `KeyCodeByte`.
pub const fn key_code_short_label(code: u8) -> &'static str {
    match code {
        1 => "A",
        2 => "B",
        3 => "C",
        4 => "D",
        5 => "E",
        6 => "F",
        7 => "G",
        8 => "H",
        9 => "I",
        10 => "J",
        11 => "K",
        12 => "L",
        13 => "M",
        14 => "N",
        15 => "O",
        16 => "P",
        17 => "Q",
        18 => "R",
        19 => "S",
        20 => "T",
        21 => "U",
        22 => "V",
        23 => "W",
        24 => "X",
        25 => "Y",
        26 => "Z",
        27 => "0",
        28 => "1",
        29 => "2",
        30 => "3",
        31 => "4",
        32 => "5",
        33 => "6",
        34 => "7",
        35 => "8",
        36 => "9",
        37 => "Space",
        38 => "Shift",
        39 => "RShift",
        40 => "Ctrl",
        41 => "RCtrl",
        42 => "Alt",
        43 => "RAlt",
        44 => "Up",
        45 => "Down",
        46 => "Left",
        47 => "Right",
        48 => "Bksp",
        49 => "[",
        50 => "]",
        51 => ";",
        52 => "'",
        53 => ",",
        54 => ".",
        55 => "/",
        56 => "\\",
        57 => "-",
        58 => "=",
        59 => "`",
        60 => "Num0",
        61 => "Num1",
        62 => "Num2",
        63 => "Num3",
        64 => "Num4",
        65 => "Num5",
        66 => "Num6",
        67 => "Num7",
        68 => "Num8",
        69 => "Num9",
        _ => "?",
    }
}

/// Active `KeyCodeByte` for `action` (falling back to default when `0` or invalid).
pub const fn effective_key_code(keybinds: &[u8; 16], action: CombatAction) -> u8 {
    let raw = keybinds[action as usize];
    if let Some(pk) = decode_key_code(raw)
        && encode_bindable_key(pk).is_some()
    {
        raw
    } else {
        action.default_code()
    }
}

/// Short ASCII HUD badge label (`<= 6` chars) for `action` under `keybinds`.
pub const fn action_key_label(keybinds: &[u8; 16], action: CombatAction) -> &'static str {
    key_code_short_label(effective_key_code(keybinds, action))
}

/// True when `action` still uses its default binding (`keybinds[action] == 0` or matches default).
pub const fn is_default_bound(keybinds: &[u8; 16], action: CombatAction) -> bool {
    effective_key_code(keybinds, action) == action.default_code()
}

/// Look up which [`CombatAction`] is currently bound to `key`, if any.
pub fn action_for_key(keybinds: &[u8; 16], key: PhysicalKey) -> Option<CombatAction> {
    let code = encode_bindable_key(key)?;
    CombatAction::ALL
        .into_iter()
        .find(|&act| effective_key_code(keybinds, act) == code)
}

/// Rebind `action_idx` (`0..16`) to `key`, rejecting forbidden keys and
/// automatically swapping with any conflicting combat action.
pub fn rebind_action(keybinds: &mut [u8; 16], action_idx: usize, key: PhysicalKey) -> bool {
    let Some(action) = CombatAction::from_index(action_idx) else {
        return false;
    };
    let Some(new_code) = encode_bindable_key(key) else {
        return false;
    };
    let old_code = effective_key_code(keybinds, action);
    if old_code == new_code {
        return true;
    }
    for other in CombatAction::ALL {
        let oi = other as usize;
        if oi != action_idx && effective_key_code(keybinds, other) == new_code {
            keybinds[oi] = if old_code == other.default_code() {
                0
            } else {
                old_code
            };
        }
    }
    keybinds[action_idx] = if new_code == action.default_code() {
        0
    } else {
        new_code
    };
    true
}

/// The frame-rate cap the host paces its loop to; 0 is uncapped.
pub fn fps_cap() -> u8 {
    FPS.with(Cell::get)
}

/// Optional host CLI frame-rate override that takes precedence over saved settings.
pub fn lock_fps_cap(fps: Option<u32>) {
    FPS_LOCK.with(|slot| slot.set(fps));
}

/// Effective frame-rate cap (`0` = uncapped), honoring any CLI lock.
pub(crate) fn effective_fps_cap() -> u32 {
    FPS_LOCK
        .with(Cell::get)
        .unwrap_or_else(|| u32::from(fps_cap()))
}

/// The saved render-resolution index; 0 selects automatic sizing.
pub fn render_res() -> u8 {
    RES.with(Cell::get)
}

/// The render resolution the saved index stands for.
pub fn render_choice() -> RenderChoice {
    RENDER_CHOICES[usize::from(render_res())]
}

/// Hands the settings a way to reach the scaled surface the app owns.
pub fn set_resolution_sink(sink: ResolutionHandle) {
    set_render_sink(move |choice| sink.request(choice));
}

/// Hands the settings a way to reach whatever owns the render resolution: the
/// scaled surface on the desktop, the canvas on the web.
pub fn set_render_sink(sink: impl Fn(RenderChoice) + 'static) {
    SINK.with(|slot| *slot.borrow_mut() = Some(Rc::new(sink)));
    push(render_choice());
}

fn push(choice: RenderChoice) {
    let sink = SINK.with(|sink| sink.borrow().clone());
    if let Some(sink) = sink {
        sink(choice);
    }
}

/// Apply the toggle between frames, outside input dispatch and rendering.
#[cfg(feature = "desktop")]
pub(crate) fn toggle_fullscreen() {
    FULLSCREEN_TOGGLE.with(|flag| flag.set(!flag.get()));
}

pub fn take_fullscreen_toggle() -> bool {
    FULLSCREEN_TOGGLE.with(|flag| flag.replace(false))
}

/// Use sustained game work, not RAF spacing (a 30 Hz display can be idle
/// between frames). Recovery requires much more headroom than downshifting.
#[derive(Default)]
pub(crate) struct MobileBudget {
    pub reduced: bool,
    pressure: u16,
}

impl MobileBudget {
    pub fn record(&mut self, work_ms: f64) {
        let switch = if self.reduced {
            work_ms < 14.0
        } else {
            work_ms > 24.0
        };
        if switch {
            self.pressure += 1;
        } else {
            self.pressure = self.pressure.saturating_sub(2);
        }
        if self.pressure >= if self.reduced { 90 } else { 24 } {
            self.reduced = !self.reduced;
            self.pressure = 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{MobileBudget, ui_pixels};

    #[test]
    fn retina_text_uses_integer_logical_pixels_with_a_bounded_canvas() {
        assert_eq!(ui_pixels((874, 402), (640, 294), 3.), (1920, 882));
        assert_eq!(ui_pixels((402, 874), (360, 784), 3.), (1080, 2352));
        assert_eq!(ui_pixels((2560, 1440), (1280, 720), 3.), (2560, 1440));
        assert_eq!(ui_pixels((640, 360), (640, 360), 1.), (640, 360));
    }

    #[test]
    fn mobile_budget_ignores_spikes_and_recovers_only_with_sustained_headroom() {
        let mut budget = MobileBudget::default();
        for _ in 0..120 {
            budget.record(45.0);
            budget.record(8.0);
        }
        assert!(!budget.reduced);
        for _ in 0..24 {
            budget.record(28.0);
        }
        assert!(budget.reduced);
        for _ in 0..180 {
            budget.record(16.0);
        }
        for _ in 0..89 {
            budget.record(12.0);
        }
        assert!(budget.reduced);
        budget.record(12.0);
        assert!(!budget.reduced);
    }

    #[test]
    fn reactive_settings_sync_updates_runtime_sinks_without_manual_apply() {
        use mirui::core::model::ModelHandle;
        use mirui::prelude::App;

        let mut app = App::headless(400, 225);
        let game = crate::install(&mut app);
        let save = game.read(|state| state.save.clone());
        game.update(|g| g.fx.shake = 8.0);

        save.update(|s| {
            s.set_music(45);
            s.set_sfx(70);
            s.set_shake(false);
            s.set_transform_cine(false);
            s.set_fps_cap(60);
            s.set_render_res(2);
        });
        app.tick();

        assert_eq!(super::levels(), (45, 70));
        assert!(!super::shake());
        assert!(!super::transform_cine());
        assert_eq!(super::fps_cap(), 60);
        assert_eq!(super::render_res(), 2);
        assert_eq!(game.read(|g| g.fx.shake), 0.0);
    }

    #[test]
    fn key_code_byte_roundtrips_labels_swap_conflicts_and_rejects_forbidden_keys() {
        use super::*;
        use mirui::input::event::input::PhysicalKey;

        // Every encoded key code roundtrips cleanly and has an ASCII label <= 6 chars.
        for code in 1..=69u8 {
            let pk = decode_key_code(code).expect("valid key code");
            let label = key_code_short_label(code);
            assert!(
                !label.is_empty() && label.len() <= 6 && label.is_ascii(),
                "code {code} label {label:?}"
            );
            if matches!(pk, PhysicalKey::KeyB | PhysicalKey::KeyP) {
                assert!(encode_bindable_key(pk).is_none());
            } else {
                assert_eq!(encode_bindable_key(pk), Some(code));
            }
        }
        // Forbidden system/menu keys are rejected cleanly.
        for bad in [
            PhysicalKey::Escape,
            PhysicalKey::Enter,
            PhysicalKey::NumpadEnter,
            PhysicalKey::Tab,
            PhysicalKey::KeyP,
            PhysicalKey::KeyB,
            PhysicalKey::F1,
            PhysicalKey::F12,
            PhysicalKey::SuperLeft,
            PhysicalKey::SuperRight,
        ] {
            let mut kb = [0u8; 16];
            assert!(!rebind_action(&mut kb, CombatAction::Dash as usize, bad));
            assert_eq!(kb, [0u8; 16]);
        }
        // Default labels match legacy arena expectations (`Shift`, `Space`, `R`).
        let defaults = [0u8; 16];
        assert_eq!(action_key_label(&defaults, CombatAction::Dash), "Shift");
        assert_eq!(action_key_label(&defaults, CombatAction::Active), "Space");
        assert_eq!(action_key_label(&defaults, CombatAction::Macro), "R");

        // Conflict auto-swap: binding Dash to Space swaps Active to ShiftLeft!
        let mut kb = [0u8; 16];
        assert!(rebind_action(
            &mut kb,
            CombatAction::Dash as usize,
            PhysicalKey::Space
        ));
        assert_eq!(action_key_label(&kb, CombatAction::Dash), "Space");
        assert_eq!(action_key_label(&kb, CombatAction::Active), "Shift");
        assert_eq!(
            action_for_key(&kb, PhysicalKey::Space),
            Some(CombatAction::Dash)
        );
        assert_eq!(
            action_for_key(&kb, PhysicalKey::ShiftLeft),
            Some(CombatAction::Active)
        );
    }
}
