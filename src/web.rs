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

use crate::settings::RenderChoice;

/// Mounts the game on `<canvas id="mirui">` and starts the frame loop.
#[wasm_bindgen(start)]
pub fn start() {
    let canvas = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.get_element_by_id("mirui"))
        .and_then(|element| element.dyn_into::<HtmlCanvasElement>().ok())
        .expect("a <canvas id=\"mirui\"> element");
    let dpr = web_sys::window()
        .map(|window| window.device_pixel_ratio() as f32)
        .unwrap_or(1.0);
    let logical =
        crate::ui::widgets::logical_size_for(canvas.client_width(), canvas.client_height(), dpr);
    // The page reads this back and fits the canvas to the window at the same
    // shape, so the frame is scaled, not stretched.
    let _ = canvas.set_attribute(
        "data-potato-logical",
        &format!("{}x{}", logical.0, logical.1),
    );
    let surface = WebCanvasSurface::new(canvas);
    surface.set_logical_size(Some(logical));
    let mut app = App::with_factory(surface, WebCanvasRendererFactory::new());
    // Registered before install, so the restored save reaches the canvas.
    crate::settings::set_render_sink(apply_render_choice);
    crate::install_with_storage(&mut app, crate::save::open_storage());
    app.prepare_text_layout()
        .expect("prepare text layout capacity");
    app.into_runner().start_animation_frame();
}

/// Applies a render resolution to the canvas. The page fits the canvas to the
/// window, so shrinking its CSS box by the share and scaling it back up makes
/// the backing store, and with it every frame, that much smaller: fewer pixels
/// to rasterize, upscaled by the browser.
fn apply_render_choice(choice: RenderChoice) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let Some(canvas) = window
        .document()
        .and_then(|document| document.get_element_by_id("mirui"))
    else {
        return;
    };
    let factor = match choice {
        RenderChoice::Window => 1.0,
        RenderChoice::Scale(percent) => f32::from(percent.clamp(10, 100)) / 100.0,
        RenderChoice::Height(height) => {
            // The fixed heights predate the web build; take one as a share of
            // the window's own pixel height.
            let full = window
                .inner_height()
                .ok()
                .and_then(|height| height.as_f64())
                .unwrap_or(720.0)
                .max(1.0)
                * window.device_pixel_ratio().max(1.0);
            (f32::from(height) / full as f32).clamp(0.1, 1.0)
        }
    };
    let _ = canvas.set_attribute("data-potato-scale", &format!("{factor}"));
    // The page owns the fitting; a resize event asks it to run again.
    if let Ok(event) = web_sys::Event::new("resize") {
        let _ = window.dispatch_event(&event);
    }
}
