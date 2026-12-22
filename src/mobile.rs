//! Native mobile entrypoints for Android (`android_main` via `winit`
//! `NativeActivity`) and iOS (`p0nic_ios_main` via `UIApplicationMain` /
//! `MobileHost::run_ios`).
//!
//! Both platforms present P0NIC's shared software RGBA voxel & UI pipeline
//! directly through `mirui`'s native `SoftwareUploadSurface` with
//! `ScalePolicy::ByteBudget` and `PresentFilter::Nearest`.

use std::path::PathBuf;
use std::sync::Arc;

use mirui::core::model::ModelHandle;
use mirui::core::storage::StorageHandle;
use mirui::prelude::*;
use mirui::surface::wgpu_surface::{
    MobileHost, MobileSurfaceError, PowerPreference, PresentMode,
};
use mirui::surface::wgpu_upload::SoftwareUploadSurface;
use winit::window::Window;

use crate::input::InputMode;

/// Bounded 1:1 RGBA software framebuffer (~1.19 MiB = 311,296 px).
///
/// Sized so portrait phones up to 21:9 keep logical width >= 360 px
/// (e.g. `374×831` on 20:9, `365×852` on 21:9) while landscape phones
/// (`831×374` on 20:9, `743×418` on 16:9) stay in compact mobile layout
/// with exact `scale = 1.0`.
const MOBILE_FRAMEBUFFER_BUDGET_BYTES: usize = 1_216 * 1024;

/// Live physical-pixel safe-area insets pushed from Android's `MainActivity`
/// `OnApplyWindowInsetsListener`. `NativeActivity::content_rect()` stays
/// full-screen in edge-to-edge immersive mode, so this zero-dependency atomic
/// channel feeds real punch-hole / gesture-bar / rounded-corner margins into
/// `ui::safe_area`.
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

    pub(super) fn logical_edges(logical: (u16, u16)) -> [i32; 4] {
        let _ = REVISION.load(Ordering::Acquire);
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

pub(crate) fn android_logical_edges(logical: (u16, u16)) -> [i32; 4] {
    android_insets::logical_edges(logical)
}

type MobileCreateResult = Result<SoftwareUploadSurface, MobileSurfaceError>;
type P0nicMobileHost<C, B> =
    MobileHost<SoftwareUploadSurface, mirui::render::factory::SwRendererFactory, C, B>;

fn build_mobile_host(
    storage_dir: Option<PathBuf>,
) -> P0nicMobileHost<
    impl FnOnce(Arc<Window>) -> MobileCreateResult,
    impl FnOnce(SoftwareUploadSurface) -> App<SoftwareUploadSurface>,
> {
    crate::set_mobile_host(true);
    MobileHost::new(
        "P0NIC",
        move |window| {
            SoftwareUploadSurface::builder(window)
                .present_mode(PresentMode::AutoVsync)
                .power_preference(PowerPreference::HighPerformance)
                .maximum_frame_latency(2)
                .framebuffer_budget(MOBILE_FRAMEBUFFER_BUDGET_BYTES)
                .scale_policy(ScalePolicy::byte_budget(MOBILE_FRAMEBUFFER_BUDGET_BYTES))
                .present_filter(PresentFilter::Nearest)
                .build()
        },
        move |surface| {
            let mut app = App::builder(surface)
                .config(crate::view::arena::resolution::app_config())
                .build();
            crate::view::arena::resolution::enable(&mut app);
            let storage: Option<StorageHandle> = storage_dir
                .as_deref()
                .and_then(crate::save::open_storage_in)
                .or_else(crate::save::open_storage);
            let game = crate::install_with_storage(&mut app, storage);
            game.update(|g| g.set_input_mode(InputMode::Touch));
            game.enter_splash();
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
