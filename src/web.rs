//! Web entry: the wasm-bindgen start hook that mounts the shared `install()`
//! on a `WebCanvasSurface` and drives frames from `requestAnimationFrame`.
//!
//! Only compiled for `wasm32`; native builds and `cargo fmt` see this file
//! without needing the wasm toolchain.

use mirui::app::App;
use mirui::render::web_canvas::WebCanvasRendererFactory;
use mirui::surface::web_canvas::WebCanvasSurface;
use wasm_bindgen::prelude::*;
use web_sys::HtmlCanvasElement;

/// Mounts the game on `<canvas id="mirui">` and starts the frame loop.
#[wasm_bindgen(start)]
pub fn start() {
    let canvas = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.get_element_by_id("mirui"))
        .and_then(|element| element.dyn_into::<HtmlCanvasElement>().ok())
        .expect("a <canvas id=\"mirui\"> element");
    let mut app = App::with_factory(
        WebCanvasSurface::new(canvas),
        WebCanvasRendererFactory::new(),
    );
    crate::install_with_storage(&mut app, crate::save::open_storage());
    app.prepare_text_layout()
        .expect("prepare text layout capacity");
    app.into_runner().start_animation_frame();
}
