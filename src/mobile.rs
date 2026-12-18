//! Native mobile entrypoints for Android (`android_main` via `winit`
//! `NativeActivity`) and iOS (`p0nic_ios_main` via `UIApplicationMain` /
//! `MobileHost::run_ios`).
//!
//! Both platforms render P0NIC's shared software RGBA voxel & UI pipeline
//! through `mirui`'s `SoftwareUploadSurface` (Metal on iOS, Vulkan/GLES on
//! Android), route multi-touch combat drags straight into `crate::touch`,
//! publish live notch / cutout safe-area insets, and persist records inside
//! each OS's app sandbox.

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use mirui::app::App;
use mirui::core::cache::InspectCaches;
use mirui::core::model::ModelHandle;
use mirui::core::storage::StorageHandle;
use mirui::input::event::input::PointerKind;
use mirui::render::RenderError;
use mirui::render::texture::{ColorFormat, Texture};
use mirui::surface::wgpu_surface::{
    MobileEventFlow, MobileHost, MobileSurface, MobileSurfaceError, PowerPreference, PresentMode,
    SoftwareRenderScale, WgpuConfig,
};
use mirui::surface::wgpu_upload::{SoftwareUploadConfig, SoftwareUploadSurface};
use mirui::surface::{
    BackbufferPersistence, DisplayInfo, FramebufferAccess, InputEvent, SafeAreaInsets, Surface,
};
use mirui::types::{Fixed, PhysicalRect};
use winit::event::WindowEvent;
use winit::window::Window;

use crate::model::GameHandle;
use crate::settings::MobileBudget;
use crate::touch::{self, TouchPhase};

/// Bounded 1:1 RGBA software framebuffer (~1.19 MiB = 311,296 px).
///
/// Sized so portrait phones up to 21:9 keep logical width >= 360 px
/// (e.g. `374×831` on 20:9, `365×852` on 21:9) while landscape phones
/// (`831×374` on 20:9, `743×418` on 16:9) stay in compact mobile layout
/// with exact `scale = 1.0` — eliminating `OffscreenRender`, CPU
/// `blit_fractional` resampling, and 6 MiB/frame GPU texture uploads.
const MOBILE_FRAMEBUFFER_BUDGET_BYTES: usize = 1_216 * 1024;

thread_local! {
    static REDUCED: Cell<bool> = const { Cell::new(false) };
}

pub(crate) fn reduced() -> bool {
    REDUCED.with(Cell::get)
}

/// Map the backing software framebuffer physical size directly to a crisp 1:1
/// logical viewport (`scale == Fixed::ONE`). Every bitmap glyph, HUD panel,
/// and 2× voxel blit stays pixel-aligned while the mobile GPU performs the
/// final fullscreen stretch in hardware.
fn mobile_logical_from_physical(phys: (u32, u32)) -> (u16, u16) {
    (
        phys.0.clamp(1, u32::from(u16::MAX)) as u16,
        phys.1.clamp(1, u32::from(u16::MAX)) as u16,
    )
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

/// Live physical-pixel safe-area insets pushed from Android's `MainActivity`
/// `OnApplyWindowInsetsListener`. `NativeActivity::content_rect()` stays
/// full-screen in edge-to-edge immersive mode, so this zero-dependency atomic
/// channel feeds real punch-hole / gesture-bar / rounded-corner margins into
/// `MobileGameSurface`.
mod android_insets {
    use std::sync::atomic::{AtomicI32, AtomicU64, Ordering};

    static WIN_W: AtomicI32 = AtomicI32::new(0);
    static WIN_H: AtomicI32 = AtomicI32::new(0);
    static TOP: AtomicI32 = AtomicI32::new(0);
    static RIGHT: AtomicI32 = AtomicI32::new(0);
    static BOTTOM: AtomicI32 = AtomicI32::new(0);
    static LEFT: AtomicI32 = AtomicI32::new(0);
    static REVISION: AtomicU64 = AtomicU64::new(0);

    #[cfg(any(all(feature = "android", target_os = "android"), test))]
    pub(super) fn store(win_w: i32, win_h: i32, top: i32, right: i32, bottom: i32, left: i32) {
        WIN_W.store(win_w.max(0), Ordering::Relaxed);
        WIN_H.store(win_h.max(0), Ordering::Relaxed);
        TOP.store(top.max(0), Ordering::Relaxed);
        RIGHT.store(right.max(0), Ordering::Relaxed);
        BOTTOM.store(bottom.max(0), Ordering::Relaxed);
        LEFT.store(left.max(0), Ordering::Relaxed);
        REVISION.fetch_add(1, Ordering::Release);
    }

    pub(super) fn revision() -> u64 {
        REVISION.load(Ordering::Acquire)
    }

    pub(super) fn logical_edges(logical: (u16, u16)) -> [i32; 4] {
        let _ = revision();
        let win_w = WIN_W.load(Ordering::Relaxed);
        let win_h = WIN_H.load(Ordering::Relaxed);
        if win_w <= 0 || win_h <= 0 {
            return [0; 4];
        }
        // Ignore stale insets from the previous orientation mid-rotation.
        if (win_w >= win_h) != (logical.0 >= logical.1) {
            return [0; 4];
        }
        let src = (
            win_w.clamp(1, i32::from(u16::MAX)) as u16,
            win_h.clamp(1, i32::from(u16::MAX)) as u16,
        );
        crate::ui::safe_area::logical_edges(
            src,
            logical,
            [
                TOP.load(Ordering::Relaxed),
                RIGHT.load(Ordering::Relaxed),
                BOTTOM.load(Ordering::Relaxed),
                LEFT.load(Ordering::Relaxed),
            ],
        )
    }
}

#[derive(Clone, Copy, Default)]
struct CachedSafeArea {
    css: (u16, u16),
    logical: (u16, u16),
    android_rev: u64,
    insets: SafeAreaInsets,
}

/// Wraps `mirui`'s `SoftwareUploadSurface` to provide P0NIC's 1:1 mobile
/// logical viewport, cached notch/cutout `SafeArea` publishing, dual-thumb
/// touch steering capture, live CPU frame-budget throttling, and suspend-time
/// autosave.
struct MobileGameSurface {
    inner: SoftwareUploadSurface,
    bridge: MobileBridge,
    /// Touch pointer IDs currently owned by the combat joystick / camera drag
    /// so their move/up/cancel events stay isolated from mirui's tap recognizer.
    captured_touches: [Option<u8>; 8],
    /// Cached logical safe-area insets to avoid redundant JNI/NDK `content_rect`
    /// queries across multiple `display_info()` calls per frame.
    cached_safe_area: Cell<CachedSafeArea>,
    safe_area_dirty: Cell<bool>,
    /// Start timestamp of pure CPU frame rasterization + texture upload
    /// (`begin_flush` → entry of `end_flush`, strictly excluding VSync wait).
    render_start: Option<Instant>,
    budget: MobileBudget,
}

impl MobileGameSurface {
    fn new(inner: SoftwareUploadSurface, bridge: MobileBridge) -> Self {
        Self {
            inner,
            bridge,
            captured_touches: [None; 8],
            cached_safe_area: Cell::new(CachedSafeArea::default()),
            safe_area_dirty: Cell::new(true),
            render_start: None,
            budget: MobileBudget::default(),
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
        let phys = self.inner.physical_size();
        let logical = mobile_logical_from_physical(phys);
        (css, logical, phys)
    }

    fn map_point(&self, x: Fixed, y: Fixed) -> (Fixed, Fixed) {
        let (css, logical, _) = self.geometry();
        let nx = x * Fixed::from_int(i32::from(logical.0)) / Fixed::from_int(i32::from(css.0));
        let ny = y * Fixed::from_int(i32::from(logical.1)) / Fixed::from_int(i32::from(css.1));
        (nx, ny)
    }

    fn scaled_safe_area(&self, css: (u16, u16), logical: (u16, u16)) -> SafeAreaInsets {
        let android_rev = android_insets::revision();
        let cached = self.cached_safe_area.get();
        if !self.safe_area_dirty.get()
            && cached.css == css
            && cached.logical == logical
            && cached.android_rev == android_rev
        {
            return cached.insets;
        }
        let raw = self.inner.safe_area_insets();
        let mirui_edges = crate::ui::safe_area::logical_edges(
            css,
            logical,
            [
                raw.top.ceil().to_int(),
                raw.right.ceil().to_int(),
                raw.bottom.ceil().to_int(),
                raw.left.ceil().to_int(),
            ],
        );
        let native_edges = android_insets::logical_edges(logical);
        let max_v = i32::from(logical.1) / 4;
        let max_h = i32::from(logical.0) / 4;
        let edges = [
            mirui_edges[0].max(native_edges[0]).clamp(0, max_v),
            mirui_edges[1].max(native_edges[1]).clamp(0, max_h),
            mirui_edges[2].max(native_edges[2]).clamp(0, max_v),
            mirui_edges[3].max(native_edges[3]).clamp(0, max_h),
        ];
        crate::ui::safe_area::publish(logical, edges);
        let insets = SafeAreaInsets {
            top: Fixed::from_int(edges[0]),
            right: Fixed::from_int(edges[1]),
            bottom: Fixed::from_int(edges[2]),
            left: Fixed::from_int(edges[3]),
        };
        self.cached_safe_area.set(CachedSafeArea {
            css,
            logical,
            android_rev,
            insets,
        });
        self.safe_area_dirty.set(false);
        insets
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
        self.safe_area_dirty.set(true);
        self.inner.resume_window(window)
    }

    fn suspend_window(&mut self) {
        self.bridge.save_progress();
        self.captured_touches = [None; 8];
        self.render_start = None;
        self.safe_area_dirty.set(true);
        self.inner.suspend_window();
    }

    fn finish_input_batch(&mut self) {
        self.inner.finish_input_batch();
    }

    fn handle_window_event(
        &mut self,
        event: WindowEvent,
    ) -> Result<MobileEventFlow, MobileSurfaceError> {
        if matches!(
            event,
            WindowEvent::Resized(_)
                | WindowEvent::ScaleFactorChanged { .. }
                | WindowEvent::Focused(true)
                | WindowEvent::Occluded(false)
        ) {
            self.safe_area_dirty.set(true);
        }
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
        let (css, logical, _) = self.geometry();
        let _ = self.scaled_safe_area(css, logical);
        crate::ui::widgets::publish_viewport_size(logical.0, logical.1);
        DisplayInfo {
            width: logical.0,
            height: logical.1,
            scale: Fixed::ONE,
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
        self.inner.begin_flush()?;
        self.render_start = Some(Instant::now());
        Ok(())
    }

    fn flush(&mut self, area: PhysicalRect) -> Result<(), RenderError> {
        self.inner.flush(area)
    }

    fn end_flush(&mut self) -> Result<(), RenderError> {
        // Measure pure CPU rasterization + `write_texture` upload strictly
        // before `present()`, which blocks on hardware VSync.
        if let Some(start) = self.render_start.take() {
            let work_ms = start.elapsed().as_secs_f64() * 1000.0;
            self.budget.record(work_ms);
            REDUCED.with(|flag| flag.set(self.budget.reduced));
        }
        self.inner.end_flush()
    }

    fn abort_flush(&mut self) {
        self.render_start = None;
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
            present_mode: Some(PresentMode::AutoVsync),
            power_preference: PowerPreference::HighPerformance,
            maximum_frame_latency: 2,
            samples: 1,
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

/// Receives live Android `WindowInsets` (cutout + gesture/system-bar +
/// rounded-corner margins) in physical window pixels from `MainActivity`.
#[cfg(all(feature = "android", target_os = "android"))]
#[unsafe(no_mangle)]
pub extern "C" fn Java_host_benign_p0nic_MainActivity_nativeSetSafeAreaInsets(
    _env: *mut core::ffi::c_void,
    _class: *mut core::ffi::c_void,
    win_w: i32,
    win_h: i32,
    top: i32,
    right: i32,
    bottom: i32,
    left: i32,
) {
    android_insets::store(win_w, win_h, top, right, bottom, left);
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
