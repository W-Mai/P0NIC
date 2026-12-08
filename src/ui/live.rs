//! Time-driven embellishments layered on a [`Surface`]: a luminous halo that
//! breathes behind it and a specular glint that sweeps along its top bevel.
//! Both use linear alpha (`opa: 255`) so low-alpha blooms render cleanly without
//! quadratic wash-out.

use mirui::prelude::*;
use mirui::ui::Theme;

use crate::model::Game;
use crate::ui::surface::{alpha, fill_linear, stroke_linear};

/// Breathing halo behind a surface: the call to action's pulse, a selected
/// card's glow, or a focused menu control's accent rim.
#[component]
pub struct Pulse {
    pub game: model!(Game),
    pub accent: ColorToken,
    /// One breath in milliseconds.
    pub period_ms: u32,
}

#[view(component = Pulse, name = "Pulse", priority = 59)]
pub fn paint_pulse(
    pulse: component!(),
    game: model!(component.game, watch(revision)),
    theme: res!(Theme),
    paint: paint!(),
) {
    let rect = paint.rect();
    let transform = paint.transform();
    let clock = game.clock_ms;
    let period = u64::from(pulse.period_ms.max(1));
    let phase = Fixed::from_ratio((clock % period) as i32, period as i32);
    let breath = (Fixed::sin_rad(phase * Fixed::PI * 2) + Fixed::ONE) / 2;
    let color = theme.resolve(pulse.accent);

    // Three soft linear-alpha bloom rings + a crisp breathing rim outline.
    for (spread, lo, hi) in [(8, 8, 22), (4, 18, 42), (2, 32, 68)] {
        let s = Fixed::from_int(spread);
        let a = Fixed::from_int(lo) + Fixed::from_int(hi - lo) * breath;
        fill_linear(
            &mut *paint,
            transform,
            Rect::new(rect.x - s, rect.y - s, rect.w + s * 2, rect.h + s * 2),
            alpha(color, a.to_int().clamp(0, 255) as u8),
            s + Fixed::from_int(8),
        );
    }
    let rim_a = (Fixed::from_int(110) + Fixed::from_int(115) * breath)
        .to_int()
        .clamp(0, 255) as u8;
    stroke_linear(
        &mut *paint,
        transform,
        Rect::new(
            rect.x - Fixed::ONE,
            rect.y - Fixed::ONE,
            rect.w + Fixed::from_int(2),
            rect.h + Fixed::from_int(2),
        ),
        alpha(color, rim_a),
        Fixed::from_int(2),
        Fixed::from_int(10).min(rect.h / 2),
    );
}

/// A specular glint that runs along a surface's top metallic bevel once per
/// period, then rests.
#[component]
pub struct Glint {
    pub game: model!(Game),
    pub period_ms: u32,
}

#[view(component = Glint, name = "Glint", priority = 61)]
pub fn paint_glint(
    glint: component!(),
    game: model!(component.game, watch(revision)),
    paint: paint!(),
) {
    let rect = paint.rect();
    let transform = paint.transform();
    let clock = game.clock_ms;
    let period = u64::from(glint.period_ms.max(1));
    let travel = Fixed::from_ratio((clock % period) as i32, period as i32) * 2;
    if travel > Fixed::ONE {
        return;
    }
    let bar = Fixed::from_int(76);
    let x = rect.x - bar + (rect.w + bar * 2) * travel;
    // Soft metallic streak along the top inner bevel, clipped to the surface.
    let clip_left = rect.x + Fixed::from_int(4);
    let clip_right = rect.x + rect.w - Fixed::from_int(4);
    if clip_right <= clip_left {
        return;
    }
    for (inset, a, h) in [(0, 22u8, 2), (14, 58, 2), (28, 140, 1)] {
        let from = (x + Fixed::from_int(inset)).max(clip_left);
        let to = (x + bar - Fixed::from_int(inset)).min(clip_right);
        if to <= from {
            continue;
        }
        fill_linear(
            &mut *paint,
            transform,
            Rect::new(
                from,
                rect.y + Fixed::from_int(2),
                to - from,
                Fixed::from_int(h),
            ),
            Color::rgba(255, 250, 232, a),
            Fixed::ONE,
        );
    }
}
