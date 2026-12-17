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

#[system(order = Normal)]
fn sync_resolution(
    display: res!(DisplayInfo),
    roots: query!(Entity, Battlefield),
    buffers: query!(Entity, OffscreenRender),
    commands: commands!(),
) {
    let (mobile, reduced) = (crate::is_mobile_host(), crate::is_reduced_mobile_budget());
    let scale = world_scale(
        (display.width, display.height),
        render_choice(),
        mobile,
        reduced,
    );
    let Some((root, _)) = roots.into_iter().next() else {
        return;
    };
    let current = buffers
        .into_iter()
        .find(|(entity, _)| *entity == root)
        .map(|(_, layer)| layer.scale);
    // No extra buffer or copy when a direct draw is already within budget.
    if scale >= display.scale {
        if current.is_some() {
            commands.remove::<OffscreenRender>(root);
        }
    } else if current != Some(scale) {
        commands.insert(root, OffscreenRender::with_scale(scale));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
