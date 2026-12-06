//! Runtime settings: the bridge from the saved record to the audio mixer, the
//! host's frame pacing and the internal render resolution.
//!
//! `Save` is the source of truth. [`apply`] pushes it into the sinks that live
//! outside the model — the audio host, the host's frame loop and the scaled
//! surface — at startup and after every change; [`apply_values`] does the same
//! from raw values, for the one caller that has no game handle yet.

use std::cell::{Cell, RefCell};

use mirui::core::model::ModelHandle;

use crate::audio;
use crate::model::GameHandle;
use crate::surface::ResolutionHandle;

/// Frame-rate caps the settings screen offers, in frames per second; 0 is
/// uncapped.
pub const FPS_CAPS: [u8; 3] = [0, 60, 120];
/// Internal render heights the settings screen offers; index 0 follows the
/// window. A `u8` cannot hold 720, so the save stores the index.
pub const RENDER_HEIGHTS: [u16; 4] = [0, 720, 540, 360];

thread_local! {
    static LEVELS: Cell<(u8, u8)> = const { Cell::new((100, 100)) };
    static SHAKE: Cell<bool> = const { Cell::new(true) };
    static FPS: Cell<u8> = const { Cell::new(0) };
    static RES: Cell<u8> = const { Cell::new(0) };
    static SINK: RefCell<Option<ResolutionHandle>> = const { RefCell::new(None) };
}

/// Pushes the saved settings into every runtime sink. Call it at startup and
/// after each change.
pub fn apply(game: &GameHandle) {
    let save = game.read(|state| state.save.clone());
    let (music, sfx, shake, fps_cap, render_res) =
        save.read(|s| (s.music, s.sfx, s.shake, s.fps_cap, s.render_res));
    apply_values(music, sfx, shake, fps_cap, render_res);
    if !shake {
        // The model only clears the amplitude while it ticks, so a switch
        // thrown from a menu has to drop the leftover itself.
        game.update(|g| g.fx.shake = 0.0);
    }
}

/// [`apply`] from raw values, for a caller that has no game handle yet.
pub fn apply_values(music: u8, sfx: u8, shake: bool, fps_cap: u8, render_res: u8) {
    let (music, sfx) = (music.min(100), sfx.min(100));
    let render_res = render_res.min(RENDER_HEIGHTS.len() as u8 - 1);
    LEVELS.with(|levels| levels.set((music, sfx)));
    SHAKE.with(|on| on.set(shake));
    FPS.with(|fps| fps.set(fps_cap));
    RES.with(|res| res.set(render_res));
    audio::set_volumes(music, sfx);
    let sink = SINK.with(|sink| sink.borrow().clone());
    if let Some(sink) = sink {
        sink.request_height(RENDER_HEIGHTS[usize::from(render_res)]);
    }
}

/// The music and sound-effect levels the audio host was last given.
pub fn levels() -> (u8, u8) {
    LEVELS.with(Cell::get)
}

/// Whether screen shake is on.
pub fn shake() -> bool {
    SHAKE.with(Cell::get)
}

/// The frame-rate cap the host paces its loop to; 0 is uncapped.
pub fn fps_cap() -> u8 {
    FPS.with(Cell::get)
}

/// The saved render-resolution index; 0 follows the window.
pub fn render_res() -> u8 {
    RES.with(Cell::get)
}

/// The internal render height the index stands for; 0 follows the window.
pub fn render_height() -> u16 {
    RENDER_HEIGHTS[usize::from(render_res())]
}

/// Hands the settings a way to reach the scaled surface the app owns.
pub fn set_resolution_sink(sink: ResolutionHandle) {
    SINK.with(|slot| *slot.borrow_mut() = Some(sink));
    let height = render_height();
    sink_request(height);
}

fn sink_request(height: u16) {
    let sink = SINK.with(|sink| sink.borrow().clone());
    if let Some(sink) = sink {
        sink.request_height(height);
    }
}
