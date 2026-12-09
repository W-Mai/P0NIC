//! Web entry: the wasm-bindgen start hook that mounts the shared `install()`
//! on a `WebCanvasSurface`, attaches multi-touch listeners for the floating
//! virtual joystick, and drives frames from `requestAnimationFrame`.
//!
//! Only compiled for `wasm32`; native builds and `cargo fmt` see this file
//! without needing the wasm toolchain.

use mirui::app::App;
use mirui::core::model::ModelHandle;
use mirui::render::web_canvas::WebCanvasRendererFactory;
use mirui::surface::web_canvas::WebCanvasSurface;
use mirui::types::Fixed;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use web_sys::{HtmlCanvasElement, PointerEvent, TouchEvent};

use crate::model::GameHandle;
use crate::settings::RenderChoice;
use crate::touch::{self, TouchPhase};

/// Mounts the game on `<canvas id="mirui">` and starts the frame loop.
#[wasm_bindgen(start)]
pub fn start() {
    let canvas = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.get_element_by_id("mirui"))
        .and_then(|element| element.dyn_into::<HtmlCanvasElement>().ok())
        .expect("a <canvas id=\"mirui\"> element");
    // Leave logical_size unset so WebCanvasSurface tracks the live CSS viewport
    // every frame — portrait <-> landscape rotations and browser resizes reflow
    // the UI and arena camera immediately without stale aspect locks.
    // Publish the live viewport before install() mounts the UI tree so initial
    // `@width` responsive bindings see short mobile landscape heights on frame 0.
    let init_w = canvas.client_width().clamp(1, i32::from(u16::MAX)) as u16;
    let init_h = canvas.client_height().clamp(1, i32::from(u16::MAX)) as u16;
    crate::ui::widgets::publish_viewport_size(init_w, init_h);
    let surface = WebCanvasSurface::new(canvas.clone());
    let mut app = App::with_factory(surface, WebCanvasRendererFactory::new());
    // Registered before install, so the restored save reaches the canvas.
    crate::settings::set_render_sink(apply_render_choice);
    let game = crate::install_with_storage(&mut app, crate::save::open_storage());
    game.enter_splash();
    attach_touch_listeners(&canvas, game);
    app.prepare_text_layout()
        .expect("prepare text layout capacity");
    app.into_runner().start_animation_frame();
}

/// Maps a client-space touch point onto the canvas's live logical coordinate space.
fn client_to_logical(canvas: &HtmlCanvasElement, cx: f64, cy: f64) -> (Fixed, Fixed) {
    let rect = canvas.get_bounding_client_rect();
    let w = rect.width().max(1.0);
    let h = rect.height().max(1.0);
    let lw = f64::from(canvas.client_width().max(1));
    let lh = f64::from(canvas.client_height().max(1));
    let lx = ((cx - rect.left()) / w * lw) as f32;
    let ly = ((cy - rect.top()) / h * lh) as f32;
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
                let (lx, ly) =
                    client_to_logical(&canvas_cl, f64::from(t.client_x()), f64::from(t.client_y()));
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

    // Also catch pointerdown with pointerType == "touch" for hybrid devices.
    let pointer_cb = Closure::<dyn FnMut(PointerEvent)>::new(move |ev: PointerEvent| {
        if ev.pointer_type() == "touch" {
            touch::mark_touch_detected();
        }
    });
    let _ =
        canvas.add_event_listener_with_callback("pointerdown", pointer_cb.as_ref().unchecked_ref());
    pointer_cb.forget();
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
