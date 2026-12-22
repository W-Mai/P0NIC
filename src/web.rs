//! Web entry: the wasm-bindgen start hook that mounts the shared `install()`
//! on `mirui`'s native `WebCanvasSurface` with presentation scaling, game
//! input switches, and `requestAnimationFrame` runner.
//!
//! Only compiled for `wasm32`; native builds and `cargo fmt` see this file
//! without needing the wasm toolchain.

use mirui::core::model::ModelHandle;
use mirui::prelude::*;
use mirui::surface::web_canvas::WebCanvasSurface;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use web_sys::HtmlCanvasElement;

use crate::input::InputMode;

/// Mounts the game on `<canvas id="mirui">` and starts the frame loop.
#[wasm_bindgen(start)]
pub fn start() {
    let canvas = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.get_element_by_id("mirui"))
        .and_then(|element| element.dyn_into::<HtmlCanvasElement>().ok())
        .expect("a <canvas id=\"mirui\"> element");
    let touch = canvas.has_attribute("data-touch");
    crate::set_mobile_host(touch);

    // Cap mobile Web & ArkWeb backing stores at 2x Retina and keep desktop
    // bitmap fonts snapped to integer logical scales.
    let policy = if touch {
        ScalePolicy::integer_capped(2, 1920 * 1080)
    } else {
        ScalePolicy::integer_capped(2, 2560 * 1440)
    };
    let surface = WebCanvasSurface::builder(canvas)
        .scale_policy(policy)
        .present_filter(PresentFilter::Nearest)
        .prevent_context_menu(true)
        .capture_navigation_keys(true)
        .build()
        .expect("initialize WebCanvasSurface");

    let mut app = App::builder(surface)
        .config(crate::view::arena::resolution::app_config())
        .build();
    crate::view::arena::resolution::enable(&mut app);
    let game = crate::install_with_storage(&mut app, crate::save::open_storage());
    if touch {
        game.update(|g| g.set_input_mode(InputMode::Touch));
    }
    app.set_max_fps(u32::from(crate::settings::fps_cap()));
    game.enter_splash();
    app.prepare_text_layout()
        .expect("prepare text layout capacity");
    app.into_runner().start_animation_frame();
}
