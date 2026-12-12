//! Web entry: the wasm-bindgen start hook that mounts the shared `install()`
//! on a `WebCanvasSurface`, attaches multi-touch listeners for the floating
//! virtual joystick, and drives frames from `requestAnimationFrame`.
//!
//! Only compiled for `wasm32`; native builds and `cargo fmt` see this file
//! without needing the wasm toolchain.

use mirui::app::App;
use mirui::core::cache::InspectCaches;
use mirui::core::model::ModelHandle;
use mirui::render::web_canvas::WebCanvasRendererFactory;
use mirui::render::{RenderError, RendererFactory, texture::ColorFormat};
use mirui::surface::web_canvas::WebCanvasSurface;
use mirui::surface::{DisplayInfo, InputEvent, Surface};
use mirui::types::{Fixed, PhysicalRect, Viewport};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use web_sys::{HtmlCanvasElement, PointerEvent, TouchEvent};

use crate::model::GameHandle;
use crate::settings;
use crate::touch::{self, TouchPhase};

/// Mounts the game on `<canvas id="mirui">` and starts the frame loop.
#[wasm_bindgen(start)]
pub fn start() {
    let canvas = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.get_element_by_id("mirui"))
        .and_then(|element| element.dyn_into::<HtmlCanvasElement>().ok())
        .expect("a <canvas id=\"mirui\"> element");
    // The stock constructor immediately allocates client size × DPR. Hide
    // only during construction so even the first allocation stays tiny.
    canvas.set_hidden(true);
    let surface = GameCanvas(WebCanvasSurface::new(canvas.clone()));
    canvas.set_hidden(false);
    let mut app = App::with_factory(surface, GameRenderer(WebCanvasRendererFactory::new()));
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
    let (lw, lh) = logical_size(canvas_size(canvas));
    let lx = ((cx - rect.left()) / w * f64::from(lw)) as f32;
    let ly = ((cy - rect.top()) / h * f64::from(lh)) as f32;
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

fn canvas_size(canvas: &HtmlCanvasElement) -> (u16, u16) {
    let extent = |n: i32| n.clamp(1, i32::from(u16::MAX)) as u16;
    (
        extent(canvas.client_width()),
        extent(canvas.client_height()),
    )
}

// Stop desktop HUD elements shrinking on very large screens. The extra
// horizontal room keeps ultrawide desktops out of the phone layout.
fn logical_size(css: (u16, u16)) -> (u16, u16) {
    settings::fit_size(css, 1920, 720)
}

/// Keep mirui's input queue and 2D renderer, but own the backing dimensions.
/// Calling WebCanvasSurface::display_info or needs_redraw would reapply DPR.
struct GameCanvas(WebCanvasSurface);

impl InspectCaches for GameCanvas {}

impl Surface for GameCanvas {
    fn display_info(&self) -> DisplayInfo {
        let canvas = self.0.canvas();
        let css = canvas_size(canvas);
        let (width, height) = logical_size(css);
        let (w, h) = settings::render_choice().render_size(css);
        self.0.set_logical_size(Some((width, height)));
        // Responsive bindings may run during input layout, before step_game.
        crate::ui::widgets::publish_viewport_size(width, height);
        // Resizing resets the 2D context. The app invalidates the whole
        // viewport when physical dimensions or layout change.
        if canvas.width() != u32::from(w) {
            canvas.set_width(u32::from(w));
        }
        if canvas.height() != u32::from(h) {
            canvas.set_height(u32::from(h));
        }
        DisplayInfo {
            width,
            height,
            scale: Fixed::from_ratio(i32::from(w.max(h)), i32::from(width.max(height))),
            format: ColorFormat::RGBA8888,
        }
    }

    fn physical_size(&self) -> (u32, u32) {
        self.0.physical_size()
    }

    fn poll_event(&mut self) -> Option<InputEvent> {
        self.0.poll_event()
    }

    fn flush(&mut self, area: PhysicalRect) -> Result<(), RenderError> {
        self.0.flush(area)
    }

    fn set_text_input(&mut self, state: Option<mirui::ui::text_input::TextInputState>) {
        self.0.set_text_input(state);
    }

    fn write_clipboard(
        &mut self,
        request: mirui::ui::clipboard::ClipboardWrite,
    ) -> mirui::ui::clipboard::ClipboardDispatch {
        self.0.write_clipboard(request)
    }

    fn read_clipboard(
        &mut self,
        request: mirui::ui::clipboard::ClipboardRead,
    ) -> mirui::ui::clipboard::ClipboardDispatch {
        self.0.read_clipboard(request)
    }
}

struct GameRenderer(WebCanvasRendererFactory);

impl InspectCaches for GameRenderer {}

impl RendererFactory<GameCanvas> for GameRenderer {
    type Renderer<'a> =
        <WebCanvasRendererFactory as RendererFactory<WebCanvasSurface>>::Renderer<'a>;

    fn make<'a>(
        &'a mut self,
        surface: &'a mut GameCanvas,
        viewport: &Viewport,
    ) -> Self::Renderer<'a> {
        self.0.make(&mut surface.0, viewport)
    }

    fn prepare_text_raster_scratch(
        &mut self,
        viewport: &Viewport,
        w: u16,
        h: u16,
        runs: usize,
    ) -> Result<(), RenderError> {
        self.0.prepare_text_raster_scratch(viewport, w, h, runs)
    }

    fn trim_memory(&mut self) {
        self.0.trim_memory();
    }
}
