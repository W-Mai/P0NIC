//! Time-driven embellishments layered on a [`Surface`]: a halo that breathes
//! behind it and a glint that runs along its top edge. Both read the game's
//! clock, so a surface only costs a repaint while it is on screen.

use mirui::prelude::*;
use mirui::ui::Theme;

use crate::model::Game;
use crate::ui::surface::{alpha, fill};

/// Breathing halo behind a surface: the call to action's pulse, a selected
/// card's glow.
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
    for (spread, lo, hi) in [(10, 10, 34), (6, 22, 60), (3, 40, 96)] {
        let s = Fixed::from_int(spread);
        let a = Fixed::from_int(lo) + Fixed::from_int(hi - lo) * breath;
        fill(
            &mut *paint,
            transform,
            Rect::new(rect.x - s, rect.y - s, rect.w + s * 2, rect.h + s * 2),
            alpha(color, a.to_int().clamp(0, 255) as u8),
            s + Fixed::from_int(8),
        );
    }
}

/// A glint that runs along a surface's top edge once per period, then rests.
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
    let bar = Fixed::from_int(64);
    let x = rect.x - bar + (rect.w + bar * 2) * travel;
    // The glint stays on its own surface: every band is clipped to the rect,
    // so a narrow button never spills light onto its neighbour.
    for (inset, a) in [(0, 40), (12, 90), (26, 210)] {
        let from = (x + Fixed::from_int(inset)).max(rect.x);
        let to = (x + bar - Fixed::from_int(inset)).min(rect.x + rect.w);
        if to <= from {
            continue;
        }
        fill(
            &mut *paint,
            transform,
            Rect::new(from, rect.y + Fixed::ONE, to - from, Fixed::from_int(2)),
            Color::rgba(255, 255, 255, a),
            Fixed::ONE,
        );
    }
}
