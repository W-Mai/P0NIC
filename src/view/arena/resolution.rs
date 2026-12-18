//! The arena owns a single retained colour buffer. Layout, text rasterisation
//! and input stay in the host viewport even when the arena budget changes.
use mirui::prelude::*;
use mirui::surface::DisplayInfo;
use mirui::ui::OffscreenRender;

use crate::settings::{RenderChoice, fit_size, render_choice};

#[component]
pub(super) struct Battlefield;

/// Offscreen pool byte budget for the retained world colour buffer (1800 x 720 RGBA + resize overlap).
pub const OFFSCREEN_POOL_BUDGET: usize = 12 * 1024 * 1024;

/// Initial `AppConfig` reserving [`OFFSCREEN_POOL_BUDGET`] before widget construction.
pub fn app_config() -> mirui::app::AppConfig {
    mirui::app::AppConfig::default().with_offscreen_pool_budget(OFFSCREEN_POOL_BUDGET)
}

/// Opt in before installing the UI. Other hosts (e.g. headless snapshots)
/// can still draw everything directly at their requested scale.
pub fn enable<B: Surface, F: RendererFactory<B>>(app: &mut App<B, F>) {
    app.add_system(sync_resolution::system());
}

fn world_scale(size: (u16, u16), choice: RenderChoice, mobile: bool, reduced: bool) -> Fixed {
    let target = match choice {
        RenderChoice::Window if mobile && reduced => fit_size(size, 512, 256),
        RenderChoice::Window if mobile => fit_size(size, 640, 320),
        _ => choice.render_size(size),
    };
    // OffscreenRender uses logical pixels, independent of the parent DPI.
    // Round the shared scale down so outward pixel rounding stays in budget.
    let ratio = |out: u16, logical: u16| {
        Fixed::from_bits(i32::from(out) * Fixed::ONE.to_bits() / i32::from(logical.max(1)))
    };
    ratio(target.0, size.0)
        .min(ratio(target.1, size.1))
        .max(Fixed::ONE / 8)
}

/// Max logical pixel area on a 1:1 native mobile surface that renders directly
/// without allocating a fractional `OffscreenRender` intermediate buffer.
const DIRECT_MOBILE_PIXELS: u32 = 320_000;

fn desired_offscreen_scale(
    display: &DisplayInfo,
    choice: RenderChoice,
    mobile: bool,
    reduced: bool,
) -> Option<Fixed> {
    if choice == RenderChoice::Window && display.scale <= Fixed::ONE {
        if !mobile {
            // Desktop `grid::Grid` already bounds the 3D world to <= 640×640
            // integer-locked pixels and presents via aligned integer blit.
            // Attaching a fractional <1.0 OffscreenRender on 1080p/MBP/4K
            // 1x surfaces would only add an extra buffer + slow blit_fractional.
            return None;
        }
        let pixels = u32::from(display.width) * u32::from(display.height);
        if !reduced && pixels <= DIRECT_MOBILE_PIXELS {
            return None;
        }
        if reduced {
            // Exact 1/2 scale stays aligned to `SwRenderer::blit_2to2_fast`
            // instead of falling into slow fractional resampling on mobile CPUs.
            return Some(Fixed::HALF);
        }
    }
    let scale = world_scale((display.width, display.height), choice, mobile, reduced);
    (scale < display.scale).then_some(scale)
}

#[system(order = Normal)]
fn sync_resolution(
    display: res!(DisplayInfo),
    roots: query!(Entity, Battlefield),
    buffers: query!(Entity, OffscreenRender),
    commands: commands!(),
) {
    let (mobile, reduced) = (crate::is_mobile_host(), crate::is_reduced_mobile_budget());
    let target = desired_offscreen_scale(&display, render_choice(), mobile, reduced);
    let Some((root, _)) = roots.into_iter().next() else {
        return;
    };
    let current = buffers
        .into_iter()
        .find(|(entity, _)| *entity == root)
        .map(|(_, layer)| layer.scale);
    // No extra buffer or copy when a direct draw is already within budget.
    match target {
        None => {
            if current.is_some() {
                commands.remove::<OffscreenRender>(root);
            }
        }
        Some(scale) if current != Some(scale) => {
            commands.insert(root, OffscreenRender::with_scale(scale));
        }
        Some(_) => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mirui::render::texture::ColorFormat;

    #[test]
    fn mobile_budget_bounds_the_world_only_in_both_orientations() {
        for (w, h) in [(640, 294), (360, 784), (640, 243)] {
            let normal = world_scale((w, h), RenderChoice::Window, true, false);
            let reduced = world_scale((w, h), RenderChoice::Window, true, true);
            assert!(normal > reduced);
            for (scale, long, short) in [(normal, 640, 320), (reduced, 512, 256)] {
                assert!(scale * i32::from(w.max(h)) <= Fixed::from_int(long));
                assert!(scale * i32::from(w.min(h)) <= Fixed::from_int(short));
            }
            assert_eq!(
                world_scale((w, h), RenderChoice::Height(360), true, false),
                world_scale((w, h), RenderChoice::Height(360), true, true)
            );
        }
    }

    #[test]
    fn direct_1x_mobile_skips_offscreen_and_reduced_uses_half_scale() {
        for (width, height) in [(831, 374), (374, 831), (743, 418)] {
            let info = DisplayInfo {
                width,
                height,
                scale: Fixed::ONE,
                format: ColorFormat::RGBA8888,
            };
            assert_eq!(
                desired_offscreen_scale(&info, RenderChoice::Window, true, false),
                None
            );
            assert_eq!(
                desired_offscreen_scale(&info, RenderChoice::Window, true, true),
                Some(Fixed::HALF)
            );
        }
        // High-DPI mobile canvas (e.g. Web DPR 3x) still caps world via OffscreenRender.
        let hidpi = DisplayInfo {
            width: 640,
            height: 294,
            scale: Fixed::from_int(3),
            format: ColorFormat::RGBA8888,
        };
        assert_eq!(
            desired_offscreen_scale(&hidpi, RenderChoice::Window, true, false),
            Some(Fixed::ONE)
        );
        // Desktop 1x fullscreen (1080p, MBP 14", 4K@200% snapped to 1x) draws directly
        // without fractional OffscreenRender, while explicit presets still engage it.
        for (width, height) in [(1920, 1080), (1512, 982), (1536, 864)] {
            let desktop = DisplayInfo {
                width,
                height,
                scale: Fixed::ONE,
                format: ColorFormat::RGBA8888,
            };
            assert_eq!(
                desired_offscreen_scale(&desktop, RenderChoice::Window, false, false),
                None
            );
            assert!(
                desired_offscreen_scale(&desktop, RenderChoice::Height(360), false, false)
                    .is_some()
            );
        }
    }
}
