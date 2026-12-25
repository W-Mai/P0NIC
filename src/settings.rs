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
}
