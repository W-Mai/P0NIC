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
use web_sys::{HtmlCanvasElement, PointerEvent, TouchEvent};

use crate::model::GameHandle;
use crate::touch::{self, TouchPhase};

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
    let surface = WebCanvasSurface::builder(canvas.clone())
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
    app.set_max_fps(u32::from(crate::settings::fps_cap()));
    game.enter_splash();
    attach_touch_listeners(&canvas, game);
    app.prepare_text_layout()
        .expect("prepare text layout capacity");
    app.into_runner().start_animation_frame();
}

/// Maps a client-space touch point onto the canvas's live logical coordinate space.
fn client_to_logical(canvas: &HtmlCanvasElement, cx: f64, cy: f64, game: &GameHandle) -> (Fixed, Fixed) {
    let rect = canvas.get_bounding_client_rect();
    let w = rect.width().max(1.0);
    let h = rect.height().max(1.0);
    let [lw, lh] = game.read(|g| g.input.viewport);
    let lx = ((cx - rect.left()) / w * f64::from(lw.to_f32())) as f32;
    let ly = ((cy - rect.top()) / h * f64::from(lh.to_f32())) as f32;
    (Fixed::from_f32(lx), Fixed::from_f32(ly))
}

/// Attaches multi-touch listeners on `<canvas id="mirui">` so touch devices
/// automatically reveal the floating virtual joystick in combat while keeping
/// menu and HUD taps passing cleanly into mirui.
fn attach_touch_listeners(canvas: &HtmlCanvasElement, game: GameHandle) {
    let register = |event_name: &str, phase: TouchPhase| {
        let canvas_cl = canvas.clone();
        let game_cl = game.clone();
        let closure = Closure::<dyn FnMut(TouchEvent)>::new(move |ev: TouchEvent| {
            let list = ev.changed_touches();
            let mut captured = false;
            for i in 0..list.length() {
                let Some(t) = list.item(i) else {
                    continue;
                };
                let (lx, ly) = client_to_logical(
                    &canvas_cl,
                    f64::from(t.client_x()),
                    f64::from(t.client_y()),
                    &game_cl,
                );
                if phase == TouchPhase::Down {
                    let claim = game_cl.read(|g| touch::should_capture_combat_touch(g, lx, ly));
                    captured |= claim;
                } else if phase == TouchPhase::Move {
                    let active = game_cl.read(|g| {
                        g.input.stick.pointer_id == Some(t.identifier())
                            || g.input.stick.look_pointer_id == Some(t.identifier())
                    });
                    captured |= active;
                }
                touch::push_touch(phase, t.identifier(), lx, ly);
            }
            if captured {
                ev.prevent_default();
            }
        });
        let _ =
            canvas.add_event_listener_with_callback(event_name, closure.as_ref().unchecked_ref());
        closure.forget();
    };

    register("touchstart", TouchPhase::Down);
    register("touchmove", TouchPhase::Move);
    register("touchend", TouchPhase::Up);
    register("touchcancel", TouchPhase::Cancel);

    let canvas_cl = canvas.clone();
    let pointer_cb = Closure::<dyn FnMut(PointerEvent)>::new(move |ev: PointerEvent| {
        if ev.pointer_type() == "touch" {
            touch::mark_touch_detected();
            let (x, y) = client_to_logical(
                &canvas_cl,
                f64::from(ev.client_x()),
                f64::from(ev.client_y()),
                &game,
            );
            if game.read(|g| touch::should_capture_combat_touch(g, x, y)) {
                ev.stop_immediate_propagation();
            }
        }
    });
    let _ = canvas.add_event_listener_with_callback_and_bool(
        "pointerdown",
        pointer_cb.as_ref().unchecked_ref(),
        true,
    );
    pointer_cb.forget();
}
