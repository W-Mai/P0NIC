//! Native mobile entrypoints for Android (`android_main` via `winit`
//! `NativeActivity`) and iOS (`p0nic_ios_main` via `UIApplicationMain` /
//! `MobileHost::run_ios`).
//!
//! Both platforms render P0NIC's shared software RGBA voxel & UI pipeline
//! through `mirui`'s `SoftwareUploadSurface` (Metal on iOS, Vulkan/GLES on
//! Android), route multi-touch combat drags straight into `crate::touch`,
//! publish live notch / cutout safe-area insets, and persist records inside
//! each OS's app sandbox.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use mirui::app::App;
use mirui::core::cache::InspectCaches;
use mirui::core::model::ModelHandle;
use mirui::core::storage::StorageHandle;
use mirui::input::event::input::PointerKind;
use mirui::render::RenderError;
use mirui::render::texture::{ColorFormat, Texture};
use mirui::surface::wgpu_surface::{
    MobileEventFlow, MobileHost, MobileSurface, MobileSurfaceError, SoftwareRenderScale, WgpuConfig,
};
use mirui::surface::wgpu_upload::{SoftwareUploadConfig, SoftwareUploadSurface};
use mirui::surface::{
    BackbufferPersistence, DisplayInfo, FramebufferAccess, InputEvent, SafeAreaInsets, Surface,
};
use mirui::types::{Fixed, PhysicalRect};
use winit::event::WindowEvent;
use winit::window::Window;

use crate::model::GameHandle;
use crate::touch::{self, TouchPhase};

/// Bounded RGBA framebuffer storage on high-DPI phones/tablets (~6 MB keeps
/// text crisp at ~2x while leaving generous CPU headroom for 60 FPS combat).
const MOBILE_FRAMEBUFFER_BUDGET_BYTES: usize = 6 * 1024 * 1024;

/// Compute P0NIC's compact mobile logical viewport from the host window's
/// logical point dimensions (`css`), keeping the camera stable in landscape
/// and giving portrait menus enough logical width (`>= 360px`).
fn mobile_logical_size(css: (u16, u16)) -> (u16, u16) {
    let (w, h) = crate::settings::fit_size(css, 640, 320);
    let zoom = (360.0 / f64::from(w)).max(225.0 / f64::from(h)).max(1.0);
    let scale = |n| (f64::from(n) * zoom).round().clamp(1., 1024.) as u16;
    (scale(w), scale(h))
}

/// Shared state connecting the mobile surface wrapper to the live `GameHandle`
/// once `install_with_storage` finishes.
#[derive(Clone, Default)]
struct MobileBridge {
    game: Rc<RefCell<Option<GameHandle>>>,
}

impl MobileBridge {
    fn attach(&self, game: GameHandle) {
        *self.game.borrow_mut() = Some(game);
    }

    fn save_progress(&self) {
        if let Some(game) = self.game.borrow().as_ref() {
            game.save_progress();
        }
    }
}

/// Wraps `mirui`'s `SoftwareUploadSurface` to provide P0NIC's mobile logical
/// viewport scaling, notch/cutout `SafeArea` publishing, dual-thumb touch
/// steering capture, and suspend-time autosave.
struct MobileGameSurface {
    inner: SoftwareUploadSurface,
    bridge: MobileBridge,
    /// Touch pointer IDs currently owned by the combat joystick / camera drag
    /// so their move/up/cancel events stay isolated from mirui's tap recognizer.
    captured_touches: [Option<u8>; 8],
}

impl MobileGameSurface {
    fn new(inner: SoftwareUploadSurface, bridge: MobileBridge) -> Self {
        Self {
            inner,
            bridge,
            captured_touches: [None; 8],
        }
    }

    fn is_captured(&self, id: u8) -> bool {
        self.captured_touches.contains(&Some(id))
    }

    fn capture_touch(&mut self, id: u8) {
        if !self.is_captured(id)
            && let Some(slot) = self.captured_touches.iter_mut().find(|s| s.is_none())
        {
            *slot = Some(id);
        }
    }

    fn release_touch(&mut self, id: u8) {
        for slot in &mut self.captured_touches {
            if *slot == Some(id) {
                *slot = None;
            }
        }
    }

    fn geometry(&self) -> ((u16, u16), (u16, u16), (u32, u32)) {
        let base = self.inner.display_info();
        let css = (base.width.max(1), base.height.max(1));
        let logical = mobile_logical_size(css);
        let phys = self.inner.physical_size();
        (css, logical, phys)
    }

    fn map_point(&self, x: Fixed, y: Fixed) -> (Fixed, Fixed) {
        let (css, logical, _) = self.geometry();
        let nx = x * Fixed::from_int(i32::from(logical.0)) / Fixed::from_int(i32::from(css.0));
        let ny = y * Fixed::from_int(i32::from(logical.1)) / Fixed::from_int(i32::from(css.1));
        (nx, ny)
    }

    fn scaled_safe_area(&self, css: (u16, u16), logical: (u16, u16)) -> SafeAreaInsets {
        let raw = self.inner.safe_area_insets();
        let edges = crate::ui::safe_area::logical_edges(
            css,
            logical,
            [
                raw.top.ceil().to_int(),
                raw.right.ceil().to_int(),
                raw.bottom.ceil().to_int(),
                raw.left.ceil().to_int(),
            ],
        );
        crate::ui::safe_area::publish(logical, edges);
        SafeAreaInsets {
            top: Fixed::from_int(edges[0]),
            right: Fixed::from_int(edges[1]),
            bottom: Fixed::from_int(edges[2]),
            left: Fixed::from_int(edges[3]),
        }
    }

    fn route_event(&mut self, event: InputEvent) -> Option<InputEvent> {
        match event {
            InputEvent::PointerDown { kind, id, x, y } => {
                let (lx, ly) = self.map_point(x, y);
                if kind == PointerKind::Touch {
                    touch::mark_touch_detected();
                    let capture = self.bridge.game.borrow().as_ref().is_some_and(|g| {
                        g.read(|state| touch::should_capture_combat_touch(state, lx, ly))
                    });
                    touch::push_touch(TouchPhase::Down, i32::from(id), lx, ly);
                    if capture {
                        self.capture_touch(id);
                        return None;
                    }
                }
                Some(InputEvent::PointerDown {
                    kind,
                    id,
                    x: lx,
                    y: ly,
                })
            }
            InputEvent::PointerMove { kind, id, x, y } => {
                let (lx, ly) = self.map_point(x, y);
                if kind == PointerKind::Touch {
                    touch::push_touch(TouchPhase::Move, i32::from(id), lx, ly);
                    if self.is_captured(id) {
                        return None;
                    }
                }
                Some(InputEvent::PointerMove {
                    kind,
                    id,
                    x: lx,
                    y: ly,
                })
            }
            InputEvent::PointerUp { kind, id, x, y } => {
                let (lx, ly) = self.map_point(x, y);
                if kind == PointerKind::Touch {
                    touch::push_touch(TouchPhase::Up, i32::from(id), lx, ly);
                    if self.is_captured(id) {
                        self.release_touch(id);
                        return None;
                    }
                }
                Some(InputEvent::PointerUp {
                    kind,
                    id,
                    x: lx,
                    y: ly,
                })
            }
            InputEvent::PointerCancel { kind, id, x, y } => {
                let (lx, ly) = self.map_point(x, y);
                if kind == PointerKind::Touch {
                    touch::push_touch(TouchPhase::Cancel, i32::from(id), lx, ly);
                    if self.is_captured(id) {
                        self.release_touch(id);
                        return None;
                    }
                }
                Some(InputEvent::PointerCancel {
                    kind,
                    id,
                    x: lx,
                    y: ly,
                })
            }
            InputEvent::Wheel { dx, dy, x, y } => {
                let (lx, ly) = self.map_point(x, y);
                Some(InputEvent::Wheel {
                    dx,
                    dy,
                    x: lx,
                    y: ly,
                })
            }
            other => Some(other),
        }
    }
}

impl InspectCaches for MobileGameSurface {}

impl MobileSurface for MobileGameSurface {
    fn resume_window(&mut self, window: Arc<Window>) -> Result<(), MobileSurfaceError> {
        self.inner.resume_window(window)
    }

    fn suspend_window(&mut self) {
        self.bridge.save_progress();
        self.captured_touches = [None; 8];
        self.inner.suspend_window();
    }

    fn finish_input_batch(&mut self) {
        self.inner.finish_input_batch();
    }

    fn handle_window_event(
        &mut self,
        event: WindowEvent,
    ) -> Result<MobileEventFlow, MobileSurfaceError> {
        self.inner.handle_window_event(event)
    }
}

impl Surface for MobileGameSurface {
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

    fn needs_redraw(&self) -> bool {
        self.inner.needs_redraw()
    }

    fn set_text_input(&mut self, state: Option<mirui::ui::text_input::TextInputState>) {
        self.inner.set_text_input(state);
    }

    fn display_info(&self) -> DisplayInfo {
        let (css, logical, phys) = self.geometry();
        let _ = self.scaled_safe_area(css, logical);
        crate::ui::widgets::publish_viewport_size(logical.0, logical.1);
        let sx = Fixed::from_bits(
            ((i64::from(phys.0) * i64::from(Fixed::ONE.to_bits())) / i64::from(logical.0.max(1)))
                .clamp(1, i64::from(i32::MAX)) as i32,
        );
        let sy = Fixed::from_bits(
            ((i64::from(phys.1) * i64::from(Fixed::ONE.to_bits())) / i64::from(logical.1.max(1)))
                .clamp(1, i64::from(i32::MAX)) as i32,
        );
        DisplayInfo {
            width: logical.0,
            height: logical.1,
            scale: sx.min(sy).max(Fixed::from_ratio(1, 4)),
            format: ColorFormat::RGBA8888,
        }
    }

    fn physical_size(&self) -> (u32, u32) {
        self.inner.physical_size()
    }

    fn safe_area_insets(&self) -> SafeAreaInsets {
        let (css, logical, _) = self.geometry();
        self.scaled_safe_area(css, logical)
    }

    fn begin_flush(&mut self) -> Result<(), RenderError> {
        self.inner.begin_flush()
    }

    fn flush(&mut self, area: PhysicalRect) -> Result<(), RenderError> {
        self.inner.flush(area)
    }

    fn end_flush(&mut self) -> Result<(), RenderError> {
        self.inner.end_flush()
    }

    fn abort_flush(&mut self) {
        self.inner.abort_flush();
    }

    fn frame_end(&mut self) -> Result<(), RenderError> {
        self.inner.frame_end()
    }

    fn poll_event(&mut self) -> Option<InputEvent> {
        while let Some(raw) = self.inner.poll_event() {
            if let Some(ev) = self.route_event(raw) {
                return Some(ev);
            }
        }
        None
    }

    fn persistence(&self) -> BackbufferPersistence {
        self.inner.persistence()
    }
}

impl FramebufferAccess for MobileGameSurface {
    fn framebuffer(&mut self) -> Texture<'_> {
        self.inner.framebuffer()
    }
}

type MobileCreateResult = Result<MobileGameSurface, MobileSurfaceError>;
type P0nicMobileHost<C, B> =
    MobileHost<MobileGameSurface, mirui::render::factory::SwRendererFactory, C, B>;

fn build_mobile_host(
    storage_dir: Option<PathBuf>,
) -> P0nicMobileHost<
    impl FnOnce(Arc<Window>) -> MobileCreateResult,
    impl FnOnce(MobileGameSurface) -> App<MobileGameSurface>,
> {
    touch::mark_touch_detected();
    let bridge = MobileBridge::default();
    let create_bridge = bridge.clone();
    let config = SoftwareUploadConfig {
        gpu: WgpuConfig {
            samples: 1,
            ..Default::default()
        },
        render_scale: SoftwareRenderScale::Device,
        framebuffer_budget_bytes: MOBILE_FRAMEBUFFER_BUDGET_BYTES,
    };
    MobileHost::new(
        "P0NIC",
        move |window| {
            let inner = SoftwareUploadSurface::new(window, config)?;
            Ok(MobileGameSurface::new(inner, create_bridge))
        },
        move |surface| {
            let mut app = App::builder(surface)
                .with_config(crate::view::arena::resolution::app_config())
                .build();
            crate::view::arena::resolution::enable(&mut app);
            let storage: Option<StorageHandle> = storage_dir
                .as_deref()
                .and_then(crate::save::open_storage_in)
                .or_else(crate::save::open_storage);
            let game = crate::install_with_storage(&mut app, storage);
            game.enter_splash();
            bridge.attach(game);
            app
        },
    )
}

/// Native Android `NativeActivity` entry point invoked by `android-activity`.
#[cfg(all(feature = "android", target_os = "android"))]
#[unsafe(no_mangle)]
pub fn android_main(android_app: winit::platform::android::activity::AndroidApp) {
    let storage_dir = android_app.internal_data_path();
    build_mobile_host(storage_dir).run_android(android_app);
}

/// Native iOS entry point invoked from `platforms/ios/Sources/main.m`.
#[cfg(target_os = "ios")]
#[unsafe(no_mangle)]
pub extern "C" fn p0nic_ios_main() {
    build_mobile_host(None).run_ios();
}
