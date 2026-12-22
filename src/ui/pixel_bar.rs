//! Machined 16-bit pixel-art progress meter (`PixelBar`).
//!
//! Dedicated component painted once at `priority = 60` so every gauge across
//! HUD, Boss bar, weapon cooldowns, Codex, Achievements, Records, Route and
//! Touch HUD renders in a single pass with zero redundant base-widget fill.

use mirui::prelude::*;
use mirui::ui::Theme;

use crate::ui::surface::fill;

/// Dedicated machined 16-bit pixel-art progress gauge.
#[component]
#[derive(Clone, Copy)]
pub struct PixelBar {
    /// Filled fraction in `0..=1`.
    #[property]
    pub value: Fixed,
    #[property]
    pub track_color: ThemedColor,
    #[property]
    pub fill_color: ThemedColor,
}

impl Default for PixelBar {
    fn default() -> Self {
        Self {
            value: Fixed::ZERO,
            track_color: ThemedColor::Token(ColorToken::SurfaceVariant),
            fill_color: ThemedColor::Token(ColorToken::Primary),
        }
    }
}

/// Machined 16-bit pixel-art meter renderer at `priority = 60`.
/// Renders EVERY gauge across HUD, Boss bar, weapon cooldowns, Codex,
/// Achievements, Records, Route and Touch HUD with:
/// - 1px dark obsidian chassis frame + carved recessed cavity & subtle track ticks;
/// - top warm sunlit glass bevel + bottom cool undercut shadow;
/// - crisp 2px pixel-stepped diagonal glass specular bands (zero smooth vectors);
/// - subtle segmented vertical scale ticks & a bright 2px live leading-edge cap.
#[view(component = PixelBar, name = "PixelBar", priority = 60)]
pub fn paint_pixel_bar(pb: component!(), theme: res!(Theme), paint: paint!()) {
    let rect = paint.rect();
    let rx = rect.x.round();
    let ry = rect.y.round();
    let rw = rect.w.round();
    let rh = rect.h.round();
    let rw_i = rw.to_int();
    let rh_i = rh.to_int();
    if rw_i < 4 || rh_i < 2 {
        return;
    }
    let transform = paint.transform();
    let state = paint.state();
    let track_col = pb.track_color.resolve_in(&theme, state);
    let fill_col = pb.fill_color.resolve_in(&theme, state);
    let frac = pb.value.clamp(Fixed::ZERO, Fixed::ONE);

    // 1. Crisp 1px outer obsidian hardware border + carved recessed track body.
    let outer = Rect::new(rx, ry, rw, rh);
    fill(
        &mut *paint,
        transform,
        outer,
        Color::rgba(6, 5, 16, 238),
        Fixed::ZERO,
    );
    let inset = if rh_i >= 4 { 1 } else { 0 };
    let ix = rx + Fixed::from_int(inset);
    let iy = ry + Fixed::from_int(inset);
    let iw_i = (rw_i - inset * 2).max(1);
    let ih_i = (rh_i - inset * 2).max(1);
    let inner = Rect::new(ix, iy, Fixed::from_int(iw_i), Fixed::from_int(ih_i));
    fill(&mut *paint, transform, inner, track_col, Fixed::ZERO);

    // Top 1px carved cavity shadow + bottom 1px recessed highlight lip on empty track.
    if ih_i >= 3 {
        fill(
            &mut *paint,
            transform,
            Rect::new(ix, iy, Fixed::from_int(iw_i), Fixed::ONE),
            Color::rgba(0, 0, 0, 124),
            Fixed::ZERO,
        );
        fill(
            &mut *paint,
            transform,
            Rect::new(
                ix,
                iy + Fixed::from_int(ih_i - 1),
                Fixed::from_int(iw_i),
                Fixed::ONE,
            ),
            Color::rgba(196, 206, 255, 28),
            Fixed::ZERO,
        );
    }
    // Subtle recessed scale notches inside empty track on wide tall gauges.
    if iw_i >= 64 && ih_i >= 6 {
        let step = 20;
        let mut tx = step;
        while tx < iw_i - 4 {
            fill(
                &mut *paint,
                transform,
                Rect::new(
                    ix + Fixed::from_int(tx),
                    iy + Fixed::ONE,
                    Fixed::ONE,
                    Fixed::from_int(ih_i - 2),
                ),
                Color::rgba(196, 204, 248, 18),
                Fixed::ZERO,
            );
            tx += step;
        }
    }

    // 2. Active pixel-art gauge fill.
    let fill_w_i = if frac <= Fixed::ZERO {
        0
    } else {
        (Fixed::from_int(iw_i) * frac)
            .round()
            .to_int()
            .clamp(1, iw_i)
    };
    if fill_w_i <= 0 {
        return;
    }
    let fill_w = Fixed::from_int(fill_w_i);
    let fill_rect = Rect::new(ix, iy, fill_w, Fixed::from_int(ih_i));
    fill(&mut *paint, transform, fill_rect, fill_col, Fixed::ZERO);

    // Top sunlit bevel highlight & bottom cool undercut shadow.
    let hi_h = if ih_i >= 8 { 2 } else { 1 };
    let lo_h = if ih_i >= 8 { 2 } else { 1 };
    if ih_i >= 3 {
        fill(
            &mut *paint,
            transform,
            Rect::new(ix, iy, fill_w, Fixed::from_int(hi_h)),
            Color::rgba(255, 252, 234, if ih_i >= 6 { 132 } else { 96 }),
            Fixed::ZERO,
        );
        fill(
            &mut *paint,
            transform,
            Rect::new(
                ix,
                iy + Fixed::from_int(ih_i - lo_h),
                fill_w,
                Fixed::from_int(lo_h),
            ),
            Color::rgba(6, 4, 18, if ih_i >= 6 { 114 } else { 88 }),
            Fixed::ZERO,
        );
    }

    // Crisp 2px pixel-stepped diagonal glass specular glints across tall bars.
    if ih_i >= 6 && fill_w_i >= 14 {
        let mut bx = 8;
        let band_h = (ih_i - hi_h - lo_h).max(2);
        let rows = (band_h / 2).max(1);
        while bx < fill_w_i - 6 {
            for r in 0..rows {
                let gx = bx + r * 2;
                let gw = 4.min(fill_w_i - gx);
                if gw <= 0 {
                    break;
                }
                fill(
                    &mut *paint,
                    transform,
                    Rect::new(
                        ix + Fixed::from_int(gx),
                        iy + Fixed::from_int(hi_h + r * 2),
                        Fixed::from_int(gw),
                        Fixed::from_int(2.min(band_h - r * 2)),
                    ),
                    Color::rgba(255, 254, 240, 56),
                    Fixed::ZERO,
                );
            }
            bx += 26;
        }
    }

    // Segmented 1px tactical graduation ticks across wide tall fills.
    if iw_i >= 84 && ih_i >= 6 {
        let step = 20;
        let mut tx = step;
        while tx < fill_w_i - 3 {
            fill(
                &mut *paint,
                transform,
                Rect::new(
                    ix + Fixed::from_int(tx),
                    iy + Fixed::ONE,
                    Fixed::ONE,
                    Fixed::from_int(ih_i - 2),
                ),
                Color::rgba(6, 5, 18, 84),
                Fixed::ZERO,
            );
            tx += step;
        }
    }

    // Bright 2px live energy leading-edge cap while partially filled (`0 < value < 1`).
    if fill_w_i >= 4 && fill_w_i < iw_i - 1 {
        let cap_w = if ih_i >= 6 { 2 } else { 1 };
        fill(
            &mut *paint,
            transform,
            Rect::new(
                ix + Fixed::from_int(fill_w_i - cap_w),
                iy,
                Fixed::from_int(cap_w),
                Fixed::from_int(ih_i),
            ),
            Color::rgba(255, 254, 244, 215),
            Fixed::ZERO,
        );
    }
}
