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

    // Crisp pixel-stepped breathing rim + 4 corner target L-brackets (zero blurry web arcs).
    let outer_a = (Fixed::from_int(28) + Fixed::from_int(44) * breath)
        .to_int()
        .clamp(0, 255) as u8;
    let rim_a = (Fixed::from_int(145) + Fixed::from_int(105) * breath)
        .to_int()
        .clamp(0, 255) as u8;
    let x = rect.x.round();
    let y = rect.y.round();
    let w = rect.w.round();
    let h = rect.h.round();
    stroke_linear(
        &mut *paint,
        transform,
        Rect::new(
            x - Fixed::from_int(4),
            y - Fixed::from_int(4),
            w + Fixed::from_int(8),
            h + Fixed::from_int(8),
        ),
        alpha(color, outer_a),
        Fixed::from_int(2),
        Fixed::ZERO,
    );
    stroke_linear(
        &mut *paint,
        transform,
        Rect::new(
            x - Fixed::from_int(2),
            y - Fixed::from_int(2),
            w + Fixed::from_int(4),
            h + Fixed::from_int(4),
        ),
        alpha(color, rim_a),
        Fixed::from_int(2),
        Fixed::ZERO,
    );
    // 4 crisp corner pixel brackets that step outward slightly on each breath.
    let step = Fixed::from_int(if breath > Fixed::HALF { 4 } else { 2 });
    let arm = Fixed::from_int(8)
        .min((w / 4).floor())
        .max(Fixed::from_int(4));
    let t = Fixed::from_int(2);
    let col_b = alpha(color, rim_a);
    let lx = x - step;
    let rx = x + w + step;
    let ty = y - step;
    let by = y + h + step;
    // Top-left
    fill_linear(
        &mut *paint,
        transform,
        Rect::new(lx, ty, arm, t),
        col_b,
        Fixed::ZERO,
    );
    fill_linear(
        &mut *paint,
        transform,
        Rect::new(lx, ty, t, arm),
        col_b,
        Fixed::ZERO,
    );
    // Top-right
    fill_linear(
        &mut *paint,
        transform,
        Rect::new(rx - arm, ty, arm, t),
        col_b,
        Fixed::ZERO,
    );
    fill_linear(
        &mut *paint,
        transform,
        Rect::new(rx - t, ty, t, arm),
        col_b,
        Fixed::ZERO,
    );
    // Bottom-left
    fill_linear(
        &mut *paint,
        transform,
        Rect::new(lx, by - t, arm, t),
        col_b,
        Fixed::ZERO,
    );
    fill_linear(
        &mut *paint,
        transform,
        Rect::new(lx, by - arm, t, arm),
        col_b,
        Fixed::ZERO,
    );
    // Bottom-right
    fill_linear(
        &mut *paint,
        transform,
        Rect::new(rx - arm, by - t, arm, t),
        col_b,
        Fixed::ZERO,
    );
    fill_linear(
        &mut *paint,
        transform,
        Rect::new(rx - t, by - arm, t, arm),
        col_b,
        Fixed::ZERO,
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
