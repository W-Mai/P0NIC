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

use crate::audio;
use crate::model::GameHandle;
use crate::surface::ResolutionHandle;

/// Frame-rate caps the settings screen offers, in frames per second; 0 is
/// uncapped.
pub const FPS_CAPS: [u8; 3] = [0, 60, 120];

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
    static FPS: Cell<u8> = const { Cell::new(0) };
    static RES: Cell<u8> = const { Cell::new(0) };
    static SINK: RefCell<Option<RenderSink>> = const { RefCell::new(None) };
}

/// Pushes the saved settings into every runtime sink. Call it at startup and
/// after each change.
pub fn apply(game: &GameHandle) {
    let save = game.read(|state| state.save.clone());
    let (music, sfx, shake, transform_cine, fps_cap, render_res) = save.read(|s| {
        (
            s.music,
            s.sfx,
            s.shake,
            s.transform_cine,
            s.fps_cap,
            s.render_res,
        )
    });
    apply_values(music, sfx, shake, fps_cap, render_res);
    set_transform_cine(transform_cine);
    if !shake {
        // The model only clears the amplitude while it ticks, so a switch
        // thrown from a menu has to drop the leftover itself.
        game.update(|g| g.fx.shake = 0.0);
    }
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

/// The frame-rate cap the host paces its loop to; 0 is uncapped.
pub fn fps_cap() -> u8 {
    FPS.with(Cell::get)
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
