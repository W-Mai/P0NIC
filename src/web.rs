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
use std::cell::Cell;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use web_sys::{HtmlCanvasElement, PointerEvent, TouchEvent};

use crate::input::mouse::{Button, Buttons};
use crate::model::GameHandle;
use crate::settings;
use crate::touch::{self, TouchPhase};

thread_local! {
    static TOUCH_HOST: Cell<bool> = const { Cell::new(false) };
    static REDUCED: Cell<bool> = const { Cell::new(false) };
}

pub(crate) fn touch_host() -> bool {
    TOUCH_HOST.with(Cell::get)
}

pub(crate) fn reduced() -> bool {
    REDUCED.with(Cell::get)
}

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
    let touch = canvas.has_attribute("data-touch");
    TOUCH_HOST.with(|v| v.set(touch));
    let surface = GameCanvas {
        mouse: attach_mouse_buttons(&canvas),
        safe_area: canvas
            .owner_document()
            .and_then(|doc| doc.get_element_by_id("safe-area"))
            .and_then(|node| node.dyn_into::<web_sys::HtmlElement>().ok()),
        inner: WebCanvasSurface::new(canvas.clone()),
        touch,
    };
    canvas.set_hidden(false);
    let mut app = App::builder(surface)
        .with_factory(GameRenderer(WebCanvasRendererFactory::new()))
        .with_config(crate::view::arena::resolution::app_config())
        .build();
    crate::view::arena::resolution::enable(&mut app);
    let game = crate::install_with_storage(&mut app, crate::save::open_storage());
    game.enter_splash();
    attach_save_listeners(&game);
    attach_touch_listeners(&canvas, game);
    app.prepare_text_layout()
        .expect("prepare text layout capacity");
    if touch {
        // Auto follows the browser refresh rate. Pressure changes the world
        // buffer only, never the text resolution or the user's frame cap.
        use std::{cell::RefCell, rc::Rc};
        type Frame = Closure<dyn FnMut(f64)>;
        let frame = Rc::new(RefCell::new(None::<Frame>));
        let next = frame.clone();
        let window = web_sys::window().expect("browser");
        let host = window.clone();
        let mut deadline = 0.0_f64;
        let perf = window.performance().expect("browser performance timer");
        let mut budget = settings::MobileBudget::default();
        *frame.borrow_mut() = Some(Closure::new(move |now: f64| {
            let cap = settings::fps_cap();
            if cap == 0 || now + 0.5 >= deadline {
                let start = perf.now();
                if app.tick() {
                    return;
                }
                budget.record(perf.now() - start);
                REDUCED.with(|flag| flag.set(budget.reduced));
                if cap == 0 {
                    deadline = now;
                } else {
                    let step = 1000.0 / f64::from(cap);
                    deadline = if now - deadline >= step {
                        now + step
                    } else {
                        deadline + step
                    };
                }
            }
            let cb = next.borrow();
            let _ = host.request_animation_frame(cb.as_ref().unwrap().as_ref().unchecked_ref());
        }));
        let cb = frame.borrow();
        let _ = window.request_animation_frame(cb.as_ref().unwrap().as_ref().unchecked_ref());
    } else {
        app.into_runner().start_animation_frame();
    }
}

// A backgrounded tab may never get another animation frame to drain
// queued lifecycle events. Write directly before WebKit suspends it.
fn attach_save_listeners(game: &GameHandle) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let Some(document) = window.document() else {
        return;
    };
    let page = document.clone();
    let handle = game.clone();
    let hidden = Closure::<dyn FnMut()>::new(move || {
        if page.hidden() {
            handle.save_progress();
        }
    });
    if document
        .add_event_listener_with_callback("visibilitychange", hidden.as_ref().unchecked_ref())
        .is_ok()
    {
        hidden.forget();
    }
    let handle = game.clone();
    let leave = Closure::<dyn FnMut()>::new(move || handle.save_progress());
    if window
        .add_event_listener_with_callback("pagehide", leave.as_ref().unchecked_ref())
        .is_ok()
    {
        leave.forget();
    }
}

/// Maps a client-space touch point onto the canvas's live logical coordinate space.
fn client_to_logical(canvas: &HtmlCanvasElement, cx: f64, cy: f64) -> (Fixed, Fixed) {
    let rect = canvas.get_bounding_client_rect();
    let w = rect.width().max(1.0);
    let h = rect.height().max(1.0);
    let (lw, lh) = logical_size(canvas_size(canvas), touch_host());
    let lx = ((cx - rect.left()) / w * f64::from(lw)) as f32;
    let ly = ((cy - rect.top()) / h * f64::from(lh)) as f32;
    (Fixed::from_f32(lx), Fixed::from_f32(ly))
}

/// Mirror the button identity before the canvas host flattens it to a pointer.
/// The original event supplies capture, focus and logical coordinates.
fn attach_mouse_buttons(canvas: &HtmlCanvasElement) -> std::rc::Rc<Buttons> {
    let buttons = std::rc::Rc::new(Buttons::new());
    for (name, down) in [("pointerdown", true), ("pointerup", false)] {
        let edges = buttons.clone();
        let listener = Closure::<dyn FnMut(PointerEvent)>::new(move |ev: PointerEvent| {
            if ev.pointer_type() == "mouse" {
                edges.record(
                    down,
                    match ev.button() {
                        0 => Button::Primary,
                        1 => Button::Middle,
                        2 => Button::Right,
                        _ => Button::Other,
                    },
                );
            }
        });
        let _ = canvas.add_event_listener_with_callback_and_bool(
            name,
            listener.as_ref().unchecked_ref(),
            true,
        );
        listener.forget();
    }
    let prevent =
        Closure::<dyn FnMut(web_sys::Event)>::new(|ev: web_sys::Event| ev.prevent_default());
    for name in ["contextmenu", "auxclick"] {
        let _ = canvas.add_event_listener_with_callback(name, prevent.as_ref().unchecked_ref());
    }
    prevent.forget();
    buttons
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

    // Route a steering finger to the raw touch queue alone. If mirui sees
    // that pointerdown too, its single tap recognizer cancels the other
    // thumb's Dash / Artifact / Macro tap as a multi-finger gesture.
    // A control press or menu tap still follows the normal pointer path.
    let canvas_cl = canvas.clone();
    let pointer_cb = Closure::<dyn FnMut(PointerEvent)>::new(move |ev: PointerEvent| {
        if ev.pointer_type() == "touch" {
            touch::mark_touch_detected();
            let (x, y) = client_to_logical(
                &canvas_cl,
                f64::from(ev.client_x()),
                f64::from(ev.client_y()),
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

fn canvas_size(canvas: &HtmlCanvasElement) -> (u16, u16) {
    let extent = |n: i32| n.clamp(1, i32::from(u16::MAX)) as u16;
    (
        extent(canvas.client_width()),
        extent(canvas.client_height()),
    )
}

// Stop desktop HUD elements shrinking on very large screens. The extra
// horizontal room keeps ultrawide desktops out of the phone layout.
fn logical_size(css: (u16, u16), touch: bool) -> (u16, u16) {
    if touch {
        // Keep the camera stable and enough logical width for portrait menus.
        let (w, h) = settings::fit_size(css, 640, 320);
        let zoom = (360.0 / f64::from(w)).max(225.0 / f64::from(h)).max(1.0);
        let scale = |n| (f64::from(n) * zoom).round().clamp(1., 1024.) as u16;
        (scale(w), scale(h))
    } else {
        settings::fit_size(css, 1920, 720)
    }
}

/// Keep mirui's input queue and 2D renderer, but own the backing dimensions.
/// Calling WebCanvasSurface::display_info or needs_redraw would reapply DPR.
struct GameCanvas {
    mouse: std::rc::Rc<Buttons>,
    safe_area: Option<web_sys::HtmlElement>,
    inner: WebCanvasSurface,
    touch: bool,
}

impl InspectCaches for GameCanvas {}

impl Surface for GameCanvas {
    fn display_info(&self) -> DisplayInfo {
        let canvas = self.inner.canvas();
        let css = canvas_size(canvas);
        let (width, height) = logical_size(css, self.touch);
        // Read all four sides independently. Rotating from one landscape
        // orientation to the other can swap insets without a size change.
        let edges = self.safe_area.as_ref().map_or([0; 4], |probe| {
            let left = probe.offset_left();
            let top = probe.offset_top();
            let right = i32::from(css.0) - left - probe.offset_width();
            let bottom = i32::from(css.1) - top - probe.offset_height();
            crate::ui::safe_area::logical_edges(css, (width, height), [top, right, bottom, left])
        });
        crate::ui::safe_area::publish((width, height), edges);
        let raw_dpr = web_sys::window().map_or(1.0, |window| window.device_pixel_ratio());
        // Cap touch/mobile Web & HarmonyOS NEXT ArkWeb canvases at 2x Retina
        // instead of 3x (cutting 2D Canvas backing-store fill by 2.25x while
        // keeping bitmap text crisp).
        let dpr = if self.touch {
            raw_dpr.min(2.0)
        } else {
            raw_dpr
        };
        let (w, h) = settings::ui_pixels(css, (width, height), dpr);
        self.inner.set_logical_size(Some((width, height)));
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
        self.inner.physical_size()
    }

    fn poll_event(&mut self) -> Option<InputEvent> {
        self.inner
            .poll_event()
            .map(|event| self.mouse.translate(event))
            .inspect(crate::input::mouse::observe)
    }

    fn flush(&mut self, area: PhysicalRect) -> Result<(), RenderError> {
        self.inner.flush(area)
    }

    fn set_text_input(&mut self, state: Option<mirui::ui::text_input::TextInputState>) {
        self.inner.set_text_input(state);
    }

    fn write_clipboard(
        &mut self,
        request: mirui::ui::clipboard::ClipboardWrite,
    ) -> mirui::ui::clipboard::ClipboardDispatch {
        self.inner.write_clipboard(request)
    }

    fn read_clipboard(
        &mut self,
        request: mirui::ui::clipboard::ClipboardRead,
    ) -> mirui::ui::clipboard::ClipboardDispatch {
        self.inner.read_clipboard(request)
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
        self.0.make(&mut surface.inner, viewport)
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
