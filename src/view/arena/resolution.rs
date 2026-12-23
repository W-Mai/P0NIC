//! The arena owns a single retained colour buffer. Layout, text rasterisation
//! and input stay in the host viewport even when the arena budget changes.
use mirui::prelude::*;
use mirui::surface::DisplayInfo;
use mirui::ui::OffscreenRender;

use crate::settings::{RenderChoice, render_choice};

#[component]
pub(super) struct Battlefield;

/// Offscreen pool byte budget for the retained world colour buffer (1800 x 720 RGBA + resize overlap).
pub const OFFSCREEN_POOL_BUDGET: usize = 12 * 1024 * 1024;

/// Initial `AppConfig` reserving [`OFFSCREEN_POOL_BUDGET`] before widget construction.
pub fn app_config() -> mirui::app::AppConfig {
    mirui::app::AppConfig::default().offscreen_pool_budget(OFFSCREEN_POOL_BUDGET)
}

/// Opt in before installing the UI. Other hosts (e.g. headless snapshots)
/// can still draw everything directly at their requested scale.
pub fn enable<B: Surface, F: RendererFactory<B>>(app: &mut App<B, F>) {
    app.add_system(sync_resolution::system());
}

fn world_scale(size: (u16, u16), choice: RenderChoice) -> Fixed {
    let target = choice.render_size(size);
    // OffscreenRender uses logical pixels, independent of the parent DPI.
    // Round the shared scale down so outward pixel rounding stays in budget.
    let ratio = |out: u16, logical: u16| {
        Fixed::from_bits(i32::from(out) * Fixed::ONE.to_bits() / i32::from(logical.max(1)))
    };
    ratio(target.0, size.0)
        .min(ratio(target.1, size.1))
        .max(Fixed::ONE / 8)
}

fn desired_offscreen_scale(display: &DisplayInfo, choice: RenderChoice) -> Option<Fixed> {
    if choice == RenderChoice::Window {
        // Under Auto, `grid::Grid` + `camera::resolution_for` already size the
        // 3D world to <= 640×640 on desktop (`scale = 2`), 1× logical pixels
        // on mobile (`scale = 1`, stepping cleanly to `scale = 2` under
        // `is_reduced_mobile_budget()`), and present via aligned integer blit.
        // Attaching an intermediate `OffscreenRender` under Auto would only add
        // an extra buffer copy + fractional resampling blur without saving any
        // `Grid` rasterization work.
        return None;
    }
    let scale = world_scale((display.width, display.height), choice);
    (scale < display.scale).then_some(scale)
}

#[system(order = Normal)]
fn sync_resolution(
    display: res!(DisplayInfo),
    roots: query!(Entity, Battlefield),
    buffers: query!(Entity, OffscreenRender),
    commands: commands!(),
) {
    let target = desired_offscreen_scale(&display, render_choice());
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
    fn auto_skips_redundant_offscreen_while_explicit_presets_still_engage() {
        for (width, height, scale) in [
            (831, 374, Fixed::ONE),
            (374, 831, Fixed::ONE),
            (390, 844, Fixed::from_int(2)),
            (844, 390, Fixed::from_int(2)),
            (412, 915, Fixed::from_int(2)),
        ] {
            let info = DisplayInfo {
                width,
                height,
                scale,
                format: ColorFormat::RGBA8888,
            };
            assert_eq!(
                desired_offscreen_scale(&info, RenderChoice::Window),
                None,
                "Auto should draw Grid directly via integer blit without fractional offscreen"
            );
        }
        // Explicit user presets still engage OffscreenRender when below display.scale.
        let hidpi = DisplayInfo {
            width: 390,
            height: 844,
            scale: Fixed::from_int(2),
            format: ColorFormat::RGBA8888,
        };
        assert!(desired_offscreen_scale(&hidpi, RenderChoice::Height(360)).is_some());
        // Desktop 1x/2x fullscreen draws directly under Auto, while explicit presets still engage it.
        for (width, height, scale) in [
            (1920, 1080, Fixed::ONE),
            (1280, 720, Fixed::from_int(2)),
            (1536, 864, Fixed::ONE),
        ] {
            let desktop = DisplayInfo {
                width,
                height,
                scale,
                format: ColorFormat::RGBA8888,
            };
            assert_eq!(
                desired_offscreen_scale(&desktop, RenderChoice::Window),
                None
            );
            assert!(desired_offscreen_scale(&desktop, RenderChoice::Height(360)).is_some());
        }
    }
}
