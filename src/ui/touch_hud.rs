//! Floating virtual joystick painter and touch-mode combat overlay.
//!
//! Appears only when `InputMode::Touch` is active during live combat:
//! - While dragging the left half of the screen, renders an obsidian-and-gold
//!   metallic ring around the touch origin, directional ticks, a directional
//!   amber glow arc, and a beveled thumb knob tracking the finger.
//! - On release, smoothly fades out over 240 ms.
//! - When idle in touch mode, shows a subtle breathing anchor ring at the
//!   bottom-left so mobile players immediately discover the drag zone.

use mirui::prelude::*;
use mirui::render::command::DrawCommand;
use mirui::ui::IgnoreHitTest;

use crate::input::InputMode;
use crate::model::{Game, Screen};
use crate::sim::Phase;
use crate::theme;

const FADE_MS: u64 = 240;

#[component]
pub struct VirtualJoystick {
    pub game: model!(Game),
}

fn draw_circle(
    paint: &mut mirui::ui::view::PaintCtx<'_>,
    transform: mirui::types::Transform,
    cx: Fixed,
    cy: Fixed,
    radius: Fixed,
    color: Color,
) {
    if color.a == 0 {
        return;
    }
    let d = radius * 2;
    paint.draw(&DrawCommand::Fill {
        area: Rect::new(cx - radius, cy - radius, d, d),
        transform,
        quad: None,
        color: Color::rgb(color.r, color.g, color.b),
        radius,
        opa: color.a,
    });
}

fn draw_ring(
    paint: &mut mirui::ui::view::PaintCtx<'_>,
    transform: mirui::types::Transform,
    cx: Fixed,
    cy: Fixed,
    radius: Fixed,
    width: Fixed,
    color: Color,
) {
    if color.a == 0 {
        return;
    }
    let d = radius * 2;
    paint.draw(&DrawCommand::Border {
        area: Rect::new(cx - radius, cy - radius, d, d),
        transform,
        quad: None,
        color: Color::rgb(color.r, color.g, color.b),
        width,
        radius,
        opa: color.a,
    });
}

#[view(component = VirtualJoystick, name = "VirtualJoystick", priority = 70)]
pub fn paint_virtual_joystick(
    _stick: component!(),
    game: model!(component.game, watch(revision)),
    paint: paint!(),
) {
    if game.input_mode != InputMode::Touch
        || game.screen != Screen::Arena
        || game.hud.phase != Phase::Arena
        || game.paused
    {
        return;
    }

    let rect = paint.rect();
    let transform = paint.transform();
    let st = game.input.stick;
    let compact = crate::ui::widgets::is_compact(rect.w);

    let (cx, cy, tx, ty, radius, alpha_pct) = if st.active {
        (
            st.origin[0],
            st.origin[1],
            st.current[0],
            st.current[1],
            st.radius,
            100i32,
        )
    } else if st.fade_ms > 0 && game.clock_ms.saturating_sub(st.fade_ms) < FADE_MS {
        let elapsed = game.clock_ms.saturating_sub(st.fade_ms);
        let pct = ((FADE_MS - elapsed) * 100 / FADE_MS) as i32;
        (
            st.origin[0],
            st.origin[1],
            st.origin[0],
            st.origin[1],
            st.radius,
            pct.clamp(0, 100),
        )
    } else {
        // Subtle idle anchor hint in bottom-left combat margin.
        let r = Fixed::from_int(if compact { 32 } else { 44 });
        let ax = rect.x + Fixed::from_int(if compact { 58 } else { 96 });
        let ay = rect.y + rect.h - Fixed::from_int(if compact { 66 } else { 118 });
        let phase = Fixed::from_ratio((game.clock_ms % 2200) as i32, 2200);
        let pulse = (Fixed::sin_rad(phase * Fixed::PI * 2) + Fixed::ONE) / 2;
        let pct = 28 + (pulse * Fixed::from_int(14)).to_int();
        (ax, ay, ax, ay, r, pct)
    };

    let scale_a = |base: u8| -> u8 { ((i32::from(base) * alpha_pct) / 100).clamp(0, 255) as u8 };

    // 1. Outer obsidian base plate + soft drop halo.
    draw_circle(
        &mut *paint,
        transform,
        cx,
        cy + Fixed::from_int(2),
        radius + Fixed::from_int(4),
        Color::rgba(6, 5, 14, scale_a(96)),
    );
    draw_circle(
        &mut *paint,
        transform,
        cx,
        cy,
        radius,
        Color::rgba(18, 16, 34, scale_a(135)),
    );

    // 2. Concentric inner guide ring & cardinal ticks.
    draw_ring(
        &mut *paint,
        transform,
        cx,
        cy,
        radius * Fixed::from_ratio(58, 100),
        Fixed::ONE,
        Color::rgba(150, 142, 204, scale_a(64)),
    );
    let tick_in = radius - Fixed::from_int(7);
    let tick_out = radius - Fixed::from_int(2);
    let tick_col = Color::rgba(206, 198, 240, scale_a(110));
    for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
        let fdx = Fixed::from_int(dx);
        let fdy = Fixed::from_int(dy);
        paint.draw(&DrawCommand::Line {
            p1: Point::new(cx + fdx * tick_in, cy + fdy * tick_in),
            p2: Point::new(cx + fdx * tick_out, cy + fdy * tick_out),
            transform,
            color: Color::rgb(tick_col.r, tick_col.g, tick_col.b),
            width: Fixed::from_int(2),
            opa: tick_col.a,
        });
    }

    // 3. Outer metallic bezel ring (amber when pushed, slate-indigo at rest).
    let engaged = !st.axis[0].is_zero() || !st.axis[1].is_zero();
    let ring_col = if engaged {
        Color::rgba(246, 186, 66, scale_a(210))
    } else {
        Color::rgba(136, 126, 196, scale_a(160))
    };
    draw_ring(
        &mut *paint,
        transform,
        cx,
        cy,
        radius,
        Fixed::from_int(2),
        ring_col,
    );

    // 4. Directional vector tether from centre to thumb when active.
    if engaged {
        let tether_a = scale_a(140);
        paint.draw(&DrawCommand::Line {
            p1: Point::new(cx, cy),
            p2: Point::new(tx, ty),
            transform,
            color: Color::rgb(246, 186, 66),
            width: Fixed::from_int(3),
            opa: tether_a,
        });
    }

    // 5. Metallic beveled thumb knob with warm gold core.
    let knob_r = (radius * Fixed::from_ratio(40, 100)).max(Fixed::from_int(12));
    draw_circle(
        &mut *paint,
        transform,
        tx,
        ty + Fixed::from_int(2),
        knob_r + Fixed::from_int(2),
        Color::rgba(6, 5, 14, scale_a(130)),
    );
    draw_circle(
        &mut *paint,
        transform,
        tx,
        ty,
        knob_r,
        Color::rgba(52, 46, 86, scale_a(228)),
    );
    draw_circle(
        &mut *paint,
        transform,
        tx,
        ty - Fixed::from_int(2),
        knob_r * Fixed::from_ratio(72, 100),
        Color::rgba(255, 248, 232, scale_a(36)),
    );
    draw_circle(
        &mut *paint,
        transform,
        tx,
        ty,
        knob_r * Fixed::from_ratio(44, 100),
        Color::rgba(246, 186, 66, scale_a(if engaged { 245 } else { 185 })),
    );
    draw_ring(
        &mut *paint,
        transform,
        tx,
        ty,
        knob_r,
        Fixed::from_int(2),
        if engaged {
            Color::rgba(255, 214, 118, scale_a(240))
        } else {
            Color::rgba(178, 170, 216, scale_a(190))
        },
    );
}

/// Overlay layer mounted inside the arena screen for the floating virtual
/// joystick. Never intercepts hit-testing (raw multi-touch is routed by
/// `crate::touch`).
#[compose]
pub fn virtual_joystick(game: model!(Game)) -> Entity {
    ui! {
        View (
            position: Position::Absolute,
            top: 0,
            left: 0,
            width: Dimension::FULL,
            height: Dimension::FULL,
            visible: ${
                game.input_mode() == InputMode::Touch
                    && game.screen() == Screen::Arena
                    && game.hud().phase == Phase::Arena
                    && !game.paused()
            }
        ) [
            VirtualJoystick { game: game.clone() },
            IgnoreHitTest,
        ]
    }
}

/// Keeps `theme` referenced cleanly when tweaking mobile overlay metrics.
#[allow(dead_code)]
const _TOUCH_GAP: i32 = theme::GAP_SM;
