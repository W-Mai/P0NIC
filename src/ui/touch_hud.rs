//! Floating virtual joystick painter and touch-mode combat overlay.
//!
//! Appears only when `InputMode::Touch` is active during live combat:
//! - While dragging the left half of the screen, renders an obsidian-and-gold
//!   metallic ring around the touch origin, directional ticks, a directional
//!   amber glow arc, and a beveled thumb knob tracking the finger.
//! - On release, smoothly fades out over 240 ms.
//! - When idle in touch mode, shows a subtle breathing anchor ring at the
//!   bottom-left so mobile players immediately discover the drag zone.

use mirui::core::model::ModelHandle;
use mirui::input::event::{
    BubbleControl,
    input::{PointerButton, PointerDown, PointerKind},
};
use mirui::prelude::*;
use mirui::render::command::DrawCommand;
use mirui::ui::{IgnoreHitTest, InteractionFeedback};

use crate::input::InputMode;
use crate::model::{Game, Screen};
use crate::sim::Phase;
use crate::theme;
use crate::ui::pixel_bar::PixelBar;
use crate::ui::surface::{Skin, Surface, SurfaceTrim, fill};
use crate::ui::widgets::{
    CAPTION, HudGlyph, HudGlyphKind, HudGlyphStyle, TechIcon, line_box, pick, ratio,
};
use crate::view::arena::paint::ArenaPainter;

/// Role tag attached to each interactive touch HUD button for clean geometric
/// lookup in tests without requiring prose text labels on icon buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TouchHudRole {
    Dash,
    Active,
    Macro,
    QuickTurn,
}

#[component]
pub struct TouchHudButton {
    pub role: TouchHudRole,
}

/// Concept-B corner hardware brackets painted over each touch action keycap at
/// `priority = 61` (pure visual chrome; zero impact on Wave 1 `PointerDown` or layout).
#[view(component = TouchHudButton, name = "TouchHudButton", priority = 61)]
pub fn paint_touch_hud_button(btn: component!(), theme: res!(Theme), paint: paint!()) {
    let rect = paint.rect();
    let rx = rect.x.round().to_int();
    let ry = rect.y.round().to_int();
    let rw = rect.w.round().to_int();
    let rh = rect.h.round().to_int();
    if rw < 20 || rh < 20 {
        return;
    }
    let transform = paint.transform();
    let accent = match btn.role {
        TouchHudRole::Dash => Color::rgb(255, 244, 192),
        TouchHudRole::Active => theme.resolve(ColorToken::Primary),
        TouchHudRole::Macro => theme.resolve(ColorToken::Tertiary),
        TouchHudRole::QuickTurn => theme.resolve(theme::METER_SHIELD),
    };
    let ink = Color::rgba(7, 8, 16, 220);
    let arm = 5;
    let draw =
        |p: &mut mirui::ui::view::PaintCtx<'_>, x: i32, y: i32, w: i32, h: i32, col: Color| {
            fill(
                p,
                transform,
                Rect::new(
                    Fixed::from_int(x),
                    Fixed::from_int(y),
                    Fixed::from_int(w),
                    Fixed::from_int(h),
                ),
                col,
                Fixed::ZERO,
            );
        };
    // Crisp 1px Concept-B corner brackets & inset micro-rivet pins on all 4 corners.
    draw(&mut *paint, rx + 2, ry + 1, arm, 1, accent);
    draw(&mut *paint, rx + 1, ry + 2, 1, arm, accent);
    draw(&mut *paint, rx + rw - 2 - arm, ry + 1, arm, 1, accent);
    draw(&mut *paint, rx + rw - 2, ry + 2, 1, arm, accent);
    draw(&mut *paint, rx + 2, ry + rh - 5, arm, 1, accent);
    draw(&mut *paint, rx + 1, ry + rh - 5 - arm, 1, arm, accent);
    draw(&mut *paint, rx + rw - 2 - arm, ry + rh - 5, arm, 1, accent);
    draw(&mut *paint, rx + rw - 2, ry + rh - 5 - arm, 1, arm, accent);
    for (px, py) in [
        (rx + 3, ry + 3),
        (rx + rw - 5, ry + 3),
        (rx + 3, ry + rh - 7),
        (rx + rw - 5, ry + rh - 7),
    ] {
        draw(&mut *paint, px, py, 2, 2, ink);
        draw(&mut *paint, px, py, 1, 1, accent);
    }
}

fn touch_dash_glyph(game: &Game, theme: &Theme) -> HudGlyphStyle {
    let ready = game.hud.dash_ready_pct >= 100;
    let ink = theme.resolve(ColorToken::OnPrimary);
    let primary = if ready {
        ink
    } else {
        Color::rgba(ink.r, ink.g, ink.b, 145)
    };
    HudGlyphStyle {
        kind: HudGlyphKind::Dash,
        primary,
        highlight: primary,
        shade: primary,
        shadow: Some(Color::rgba(255, 236, 168, if ready { 72 } else { 32 })),
    }
}

fn touch_quick_turn_glyph(_game: &Game, theme: &Theme) -> HudGlyphStyle {
    let cyan = theme.resolve(theme::METER_SHIELD);
    HudGlyphStyle {
        kind: HudGlyphKind::QuickTurn,
        primary: cyan,
        highlight: Color::rgb(232, 252, 255),
        shade: cyan,
        shadow: Some(Color::rgba(6, 10, 20, 190)),
    }
}

fn touch_active_tech_icon(game: &Game, _slot: usize) -> Option<usize> {
    game.hud
        .active_artifact
        .map(crate::materials::active_icon_index)
}

fn touch_macro_tech_icon(game: &Game, _slot: usize) -> Option<usize> {
    game.hud.macro_slot.map(crate::materials::macro_icon_index)
}

const FADE_MS: u64 = 240;

#[component]
pub struct VirtualJoystick {
    pub game: model!(Game),
}

fn draw_circle(
    paint: &mut mirui::ui::view::PaintCtx<'_>,
    _transform: mirui::types::Transform,
    cx: Fixed,
    cy: Fixed,
    radius: Fixed,
    color: Color,
) {
    if color.a == 0 {
        return;
    }
    let mut ap = ArenaPainter::new(paint);
    ap.disc(Point::new(cx, cy), radius, color);
}

fn draw_ring(
    paint: &mut mirui::ui::view::PaintCtx<'_>,
    _transform: mirui::types::Transform,
    cx: Fixed,
    cy: Fixed,
    radius: Fixed,
    width: Fixed,
    color: Color,
) {
    if color.a == 0 {
        return;
    }
    let mut ap = ArenaPainter::new(paint);
    ap.ring(Point::new(cx, cy), radius, color, width);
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
    let area = crate::ui::safe_area::current();
    let eff_scale = crate::touch::effective_touch_scale(area, crate::settings::touch_scale());
    let left_handed = crate::settings::touch_left_handed();
    let opacity_pct = i32::from(crate::settings::touch_opacity());
    let active_opacity = opacity_pct.max(55);

    let (cx, cy, tx, ty, radius, alpha_pct) = if st.active {
        (
            st.origin[0],
            st.origin[1],
            st.current[0],
            st.current[1],
            st.radius,
            active_opacity,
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
            ((pct * active_opacity) / 100).clamp(0, 100),
        )
    } else {
        // Clear idle anchor hint strictly above the bottom HUD / context dock
        // (`54px` tall) using shared `move_rest_anchor` geometry.
        let (ax, ay, r) = crate::touch::move_rest_anchor(rect, eff_scale, left_handed);
        let phase = Fixed::from_ratio((game.clock_ms % 2200) as i32, 2200);
        let pulse = (Fixed::sin_rad(phase * Fixed::PI * 2) + Fixed::ONE) / 2;
        let base_pct = 44 + (pulse * Fixed::from_int(18)).to_int();
        let pct = ((base_pct * opacity_pct) / 100).clamp(14, 100);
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

    // 6. Right-side Twin-Stick Floating Aim Joystick (active in BOTH 2D and 3D!).
    // In 2D, touching anywhere in the open right playfield spawns it; in 3D,
    // touching this cyan crosshair anchor aims 360° while swiping open right space
    // rotates the 3D camera 1:1 without interrupting auto-aim.
    let aim_visual = if st.aim_active {
        Some((
            st.aim_origin[0],
            st.aim_origin[1],
            st.aim_current[0],
            st.aim_current[1],
            st.aim_radius,
            active_opacity,
        ))
    } else if st.aim_fade_ms > 0 && game.clock_ms.saturating_sub(st.aim_fade_ms) < FADE_MS {
        let elapsed = game.clock_ms.saturating_sub(st.aim_fade_ms);
        let pct = ((FADE_MS - elapsed) * 100 / FADE_MS) as i32;
        Some((
            st.aim_origin[0],
            st.aim_origin[1],
            st.aim_origin[0],
            st.aim_origin[1],
            st.aim_radius,
            ((pct * active_opacity) / 100).clamp(0, 100),
        ))
    } else if rect.h < Fixed::from_int(340)
        && rect.w >= rect.h
        && game.hud.context_prompt != crate::model::ContextPrompt::None
    {
        // Hide idle aim ring on short landscape while a context prompt card is open
        // so the floating card has an unobstructed thumb corridor.
        None
    } else {
        let (ax, ay, r) = crate::touch::aim_anchor_for(
            rect,
            game.hud.active_artifact.is_some(),
            game.hud.macro_slot.is_some(),
            eff_scale,
            left_handed,
        );
        let phase = Fixed::from_ratio(((game.clock_ms + 700) % 2400) as i32, 2400);
        let pulse = (Fixed::sin_rad(phase * Fixed::PI * 2) + Fixed::ONE) / 2;
        let base_pct = if game.fx.rig.third_person { 48 } else { 38 };
        let pct = (((base_pct + (pulse * Fixed::from_int(16)).to_int()) * opacity_pct) / 100)
            .clamp(12, 100);
        Some((ax, ay, ax, ay, r, pct))
    };

    if let Some((acx, acy, atx, aty, ar, a_pct)) = aim_visual {
        let a_scale = |base: u8| -> u8 { ((i32::from(base) * a_pct) / 100).clamp(0, 255) as u8 };
        let aim_engaged = !st.aim_axis[0].is_zero() || !st.aim_axis[1].is_zero();
        draw_circle(
            &mut *paint,
            transform,
            acx,
            acy + Fixed::from_int(2),
            ar + Fixed::from_int(3),
            Color::rgba(6, 10, 20, a_scale(88)),
        );
        draw_circle(
            &mut *paint,
            transform,
            acx,
            acy,
            ar,
            Color::rgba(14, 22, 40, a_scale(130)),
        );
        draw_ring(
            &mut *paint,
            transform,
            acx,
            acy,
            ar * Fixed::from_ratio(58, 100),
            Fixed::ONE,
            Color::rgba(92, 212, 246, a_scale(66)),
        );
        // Cardinal crosshair ticks around outer aim ring.
        let t_in = ar - Fixed::from_int(6);
        let t_out = ar - Fixed::from_int(1);
        let t_col = Color::rgba(132, 232, 255, a_scale(128));
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let fdx = Fixed::from_int(dx);
            let fdy = Fixed::from_int(dy);
            paint.draw(&DrawCommand::Line {
                p1: Point::new(acx + fdx * t_in, acy + fdy * t_in),
                p2: Point::new(acx + fdx * t_out, acy + fdy * t_out),
                transform,
                color: Color::rgb(t_col.r, t_col.g, t_col.b),
                width: Fixed::from_int(2),
                opa: t_col.a,
            });
        }
        draw_ring(
            &mut *paint,
            transform,
            acx,
            acy,
            ar,
            Fixed::from_int(2),
            if aim_engaged {
                Color::rgba(82, 232, 255, a_scale(225))
            } else {
                Color::rgba(96, 188, 232, a_scale(155))
            },
        );
        if aim_engaged {
            paint.draw(&DrawCommand::Line {
                p1: Point::new(acx, acy),
                p2: Point::new(atx, aty),
                transform,
                color: Color::rgb(82, 232, 255),
                width: Fixed::from_int(3),
                opa: a_scale(155),
            });
        }
        let a_knob = (ar * Fixed::from_ratio(38, 100)).max(Fixed::from_int(11));
        draw_circle(
            &mut *paint,
            transform,
            atx,
            aty + Fixed::from_int(2),
            a_knob + Fixed::from_int(2),
            Color::rgba(6, 10, 20, a_scale(120)),
        );
        draw_circle(
            &mut *paint,
            transform,
            atx,
            aty,
            a_knob,
            Color::rgba(26, 48, 78, a_scale(228)),
        );
        // Miniature reticle `+` inside the aim knob so players immediately distinguish Move vs Aim.
        let cross = (a_knob * Fixed::from_ratio(48, 100)).max(Fixed::from_int(5));
        let cross_col = Color::rgba(188, 248, 255, a_scale(if aim_engaged { 245 } else { 190 }));
        for (p1, p2) in [
            (Point::new(atx - cross, aty), Point::new(atx + cross, aty)),
            (Point::new(atx, aty - cross), Point::new(atx, aty + cross)),
        ] {
            paint.draw(&DrawCommand::Line {
                p1,
                p2,
                transform,
                color: Color::rgb(cross_col.r, cross_col.g, cross_col.b),
                width: Fixed::from_int(2),
                opa: cross_col.a,
            });
        }
        draw_ring(
            &mut *paint,
            transform,
            atx,
            aty,
            a_knob,
            Fixed::from_int(2),
            if aim_engaged {
                Color::rgba(156, 246, 255, a_scale(245))
            } else {
                Color::rgba(116, 206, 240, a_scale(185))
            },
        );
    }

    // 7. Subtle horizontal pan chevrons `< · >` under the thumb while actively
    // rotating the 3D camera so look-swipes feel distinct from the aim stick.
    if game.fx.rig.third_person && st.look_pointer_id.is_some() && st.look_dragging {
        let [lx, ly] = st.look_pos;
        let col = Color::rgb(246, 214, 134);
        draw_ring(
            &mut *paint,
            transform,
            lx,
            ly,
            Fixed::from_int(14),
            Fixed::from_int(2),
            Color::rgba(246, 214, 134, 150),
        );
        for side in [-1, 1] {
            let s = Fixed::from_int(side);
            let tip = Point::new(lx + s * Fixed::from_int(24), ly);
            for dy in [-5, 5] {
                paint.draw(&DrawCommand::Line {
                    p1: tip,
                    p2: Point::new(lx + s * Fixed::from_int(18), ly + Fixed::from_int(dy)),
                    transform,
                    color: col,
                    width: Fixed::from_int(2),
                    opa: 185,
                });
            }
        }
    }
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
                game.input_mode() == InputMode::Touch && game.screen() == Screen::Arena
                    && game.hud().phase == Phase::Arena && !game.paused() && !game.cine().hides_hud()
            }
        ) [
            VirtualJoystick {
                game: game.clone(),
            },
            IgnoreHitTest,
        ]
    }
}

#[derive(Clone, Copy, Debug)]
struct TouchButtonRect {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

#[derive(Clone, Copy, Debug)]
struct TouchHudPlacement {
    dash: TouchButtonRect,
    active: TouchButtonRect,
    macro_btn: TouchButtonRect,
    quick_turn: TouchButtonRect,
    opacity: u8,
}

fn touch_hud_placement(game: &crate::model::GameHandle) -> TouchHudPlacement {
    let area = crate::ui::safe_area::current();
    let cw = area.content_width().max(1);
    let ch = area.content_height().max(1);
    let rect = Rect::new(
        Fixed::ZERO,
        Fixed::ZERO,
        Fixed::from_int(cw),
        Fixed::from_int(ch),
    );
    let save = game.read(|g| g.save.clone());
    let left_handed = save.touch_left_handed();
    let eff_scale = crate::touch::effective_touch_scale(area, save.touch_scale());
    let opacity = ((u16::from(save.touch_opacity()) * 255) / 100).min(255) as u8;
    let hud = game.hud();
    let has_active = hud.active_artifact.is_some();
    let has_macro = hud.macro_slot.is_some();
    let arc = crate::touch::action_arc_metrics(rect, has_active, has_macro, eff_scale);

    let dash_y = ch - arc.bottom - arc.dash_h;
    let dash_x = if left_handed {
        arc.edge_pad
    } else {
        cw - arc.edge_pad - arc.dash_w
    };

    let (active_x, active_y) = if arc.row_arc {
        let ay = ch - arc.bottom - arc.active_h;
        let ax = if left_handed {
            dash_x + arc.dash_w + arc.gap
        } else {
            dash_x - arc.gap - arc.active_w
        };
        (ax, ay)
    } else {
        let ay = dash_y - arc.gap - arc.active_h;
        let ax = if left_handed {
            arc.edge_pad
        } else {
            cw - arc.edge_pad - arc.active_w
        };
        (ax, ay)
    };

    let macro_y = ch - arc.bottom - arc.macro_h;
    let macro_x = if arc.row_arc {
        let inward = arc.dash_w
            + if has_active {
                arc.gap + arc.active_w
            } else {
                0
            };
        if left_handed {
            arc.edge_pad + inward + arc.gap
        } else {
            cw - arc.edge_pad - inward - arc.gap - arc.macro_w
        }
    } else {
        let col_w = arc.dash_w.max(if has_active { arc.active_w } else { 0 });
        if left_handed {
            arc.edge_pad + col_w + arc.gap
        } else {
            cw - arc.edge_pad - col_w - arc.gap - arc.macro_w
        }
    };

    let (qtw, qth, qt_bot, qt_side) =
        crate::touch::quick_turn_metrics(rect, has_active, has_macro, eff_scale);
    let qt_y = ch - qt_bot - qth;
    let qt_x = if left_handed {
        qt_side
    } else {
        cw - qt_side - qtw
    };

    TouchHudPlacement {
        dash: TouchButtonRect {
            x: dash_x,
            y: dash_y,
            w: arc.dash_w,
            h: arc.dash_h,
        },
        active: TouchButtonRect {
            x: active_x,
            y: active_y,
            w: arc.active_w,
            h: arc.active_h,
        },
        macro_btn: TouchButtonRect {
            x: macro_x,
            y: macro_y,
            w: arc.macro_w,
            h: arc.macro_h,
        },
        quick_turn: TouchButtonRect {
            x: qt_x,
            y: qt_y,
            w: qtw,
            h: qth,
        },
        opacity,
    }
}

fn is_primary_or_touch(event: &PointerDown) -> bool {
    event.kind == PointerKind::Touch || event.button == PointerButton::Primary
}

#[event]
fn on_touch_macro_down(event: event!(PointerDown), game: model!(Game)) -> BubbleControl {
    if !is_primary_or_touch(event) {
        return BubbleControl::Allow;
    }
    game.use_macro();
    BubbleControl::Prevent
}

#[event]
fn on_touch_active_down(event: event!(PointerDown), game: model!(Game)) -> BubbleControl {
    if !is_primary_or_touch(event) {
        return BubbleControl::Allow;
    }
    game.use_active();
    BubbleControl::Prevent
}

#[event]
fn on_touch_dash_down(event: event!(PointerDown), game: model!(Game)) -> BubbleControl {
    if !is_primary_or_touch(event) {
        return BubbleControl::Allow;
    }
    game.dash();
    BubbleControl::Prevent
}

#[event]
fn on_touch_quick_turn_down(event: event!(PointerDown), game: model!(Game)) -> BubbleControl {
    if !is_primary_or_touch(event) {
        return BubbleControl::Allow;
    }
    game.trigger_quick_turn();
    BubbleControl::Prevent
}

/// Ergonomic Touch Action Arc (visible ONLY in `InputMode::Touch` during live
/// combat): 1 large primary Dash button + up to 2 satellite buttons (Active
/// Artifact + Hotfix Macro, auto-hidden when empty), honoring left-handed
/// mirror, effective scale, and opacity settings.
#[compose]
pub fn touch_action_arc(game: model!(Game)) -> Entity {
    ui! {
        View (
            position: Position::Absolute,
            top: 0,
            left: 0,
            width: Dimension::FULL,
            height: Dimension::FULL,
            opacity: ${ touch_hud_placement(&game).opacity },
            visible: ${
                game.input_mode() == InputMode::Touch && game.screen() == Screen::Arena
                    && game.hud().phase == Phase::Arena && !game.paused() && !game.cine().hides_hud()
            }
        ) [
            IgnoreHitTest,
        ] {
            // Satellite #2: Single-use Hotfix Macro pixel arcade icon button (auto-hidden when empty).
            View (
                position: Position::Absolute,
                visible: ${ game.hud().macro_slot.is_some() },
                left: ${ Dimension::px(touch_hud_placement(&game).macro_btn.x) },
                top: ${ Dimension::px(touch_hud_placement(&game).macro_btn.y) },
                width: ${ Dimension::px(touch_hud_placement(&game).macro_btn.w) },
                height: ${ Dimension::px(touch_hud_placement(&game).macro_btn.h) },
                padding: (Dimension::px(4), Dimension::px(4)),
                align: AlignItems::Center,
                justify: JustifyContent::Center
            ) [
                Surface {
                    skin: Skin::Secondary,
                    accent: ColorToken::Tertiary,
                },
                SurfaceTrim {
                    accent_edge: Some(true),
                    ..Default::default()
                },
                TouchHudButton {
                    role: TouchHudRole::Macro,
                },
                InteractionFeedback,
            ] {
                View (
                    width: @width { Dimension::px(pick(width, 28, 32)) },
                    height: @width { Dimension::px(pick(width, 28, 32)) },
                    shrink: 0
                ) [
                    TechIcon {
                        game: game.clone(),
                        slot: 0,
                        resolve: touch_macro_tech_icon,
                    },
                    IgnoreHitTest,
                ]
            } on PointerDown(on_touch_macro_down::callback(game.clone()))
            // Satellite #1: Chargeable Active Artifact pixel arcade button + charge meter.
            View (
                position: Position::Absolute,
                visible: ${ game.hud().active_artifact.is_some() },
                left: ${ Dimension::px(touch_hud_placement(&game).active.x) },
                top: ${ Dimension::px(touch_hud_placement(&game).active.y) },
                width: ${ Dimension::px(touch_hud_placement(&game).active.w) },
                height: ${ Dimension::px(touch_hud_placement(&game).active.h) },
                padding: (Dimension::px(4), Dimension::px(4)),
                align: AlignItems::Center,
                justify: JustifyContent::Center
            ) [
                Surface {
                    skin: Skin::Secondary,
                    accent: ColorToken::Primary,
                },
                SurfaceTrim {
                    accent_edge: Some(true),
                    ..Default::default()
                },
                TouchHudButton {
                    role: TouchHudRole::Active,
                },
                InteractionFeedback,
            ] {
                Column (
                    width: Dimension::FULL,
                    align: AlignItems::Center,
                    row_gap: 2,
                    column_gap: 0
                ) [
                    IgnoreHitTest,
                ] {
                    View (
                        width: @width { Dimension::px(pick(width, 22, 26)) },
                        height: @width { Dimension::px(pick(width, 22, 26)) },
                        shrink: 0
                    ) [
                        TechIcon {
                            game: game.clone(),
                            slot: 0,
                            resolve: touch_active_tech_icon,
                        },
                        IgnoreHitTest,
                    ]
                    Text (
                        style: CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: ${
                            if game.hud().active_charge >= game.hud().active_max_charge
                                && game.hud().active_max_charge > 0
                            {
                                theme::COIN
                            } else {
                                ColorToken::OnSurfaceVariant
                            }
                        },
                        text: ${ format_args!("{}/{}", game.hud().active_charge, game.hud().active_max_charge) },
                        capacity: 8
                    )
                    PixelBar (
                        width: Dimension::FULL,
                        height: Dimension::px(4),
                        border_radius: Fixed::ZERO,
                        track_color: theme::TRACK,
                        fill_color: ${
                            if game.hud().active_charge >= game.hud().active_max_charge
                                && game.hud().active_max_charge > 0
                            {
                                theme::COIN
                            } else {
                                theme::METER_SHIELD
                            }
                        },
                        value: ${
                            ratio(
                                i32::from(game.hud().active_charge),
                                i32::from(game.hud().active_max_charge.max(1)),
                            )
                        }
                    )
                }
            } on PointerDown(on_touch_active_down::callback(game.clone()))
            // Primary large Panic Dash pixel-art icon arcade button + cooldown bar.
            View (
                position: Position::Absolute,
                left: ${ Dimension::px(touch_hud_placement(&game).dash.x) },
                top: ${ Dimension::px(touch_hud_placement(&game).dash.y) },
                width: ${ Dimension::px(touch_hud_placement(&game).dash.w) },
                height: ${ Dimension::px(touch_hud_placement(&game).dash.h) },
                padding: (Dimension::px(6), Dimension::px(6)),
                align: AlignItems::Center,
                justify: JustifyContent::Center
            ) [
                Surface {
                    skin: Skin::Primary,
                    accent: ColorToken::Primary,
                },
                TouchHudButton {
                    role: TouchHudRole::Dash,
                },
                InteractionFeedback,
            ] {
                Column (
                    width: Dimension::FULL,
                    align: AlignItems::Center,
                    row_gap: 6,
                    column_gap: 0
                ) [
                    IgnoreHitTest,
                ] {
                    View (
                        width: Dimension::px(26),
                        height: Dimension::px(18),
                        shrink: 0
                    ) [
                        HudGlyph {
                            game: game.clone(),
                            resolve: touch_dash_glyph,
                        },
                        IgnoreHitTest,
                    ]
                    PixelBar (
                        width: Dimension::FULL,
                        height: Dimension::px(5),
                        border_radius: Fixed::ZERO,
                        track_color: ColorToken::Surface,
                        fill_color: ColorToken::OnPrimary,
                        value: ${ ratio(game.hud().dash_ready_pct, 100) }
                    )
                }
            } on PointerDown(on_touch_dash_down::callback(game.clone()))
        }
    }
}

/// Machined 3D Quick-Turn U-turn icon button, visible ONLY in third-person
/// combat when no context prompt is active, anchored strictly inside the
/// thumb action zone (zero overlap across all 5 viewports and touch settings).
#[compose]
pub fn touch_quick_turn_button(game: model!(Game)) -> Entity {
    ui! {
        View (
            position: Position::Absolute,
            top: 0,
            left: 0,
            width: Dimension::FULL,
            height: Dimension::FULL,
            opacity: ${ touch_hud_placement(&game).opacity },
            visible: ${
                let _ = game.revision();
                game.input_mode() == InputMode::Touch && game.screen() == Screen::Arena
                    && game.hud().phase == Phase::Arena && game.read(|g| g.fx.rig.third_person)
                    && game.hud().context_prompt == crate::model::ContextPrompt::None
                    && !game.paused() && !game.cine().hides_hud()
            }
        ) [
            IgnoreHitTest,
        ] {
            View (
                position: Position::Absolute,
                left: ${ Dimension::px(touch_hud_placement(&game).quick_turn.x) },
                top: ${ Dimension::px(touch_hud_placement(&game).quick_turn.y) },
                width: ${ Dimension::px(touch_hud_placement(&game).quick_turn.w) },
                height: ${ Dimension::px(touch_hud_placement(&game).quick_turn.h) },
                align: AlignItems::Center,
                justify: JustifyContent::Center
            ) [
                Surface {
                    skin: Skin::Secondary,
                    accent: theme::METER_SHIELD,
                },
                SurfaceTrim {
                    accent_edge: Some(true),
                    ..Default::default()
                },
                TouchHudButton {
                    role: TouchHudRole::QuickTurn,
                },
                InteractionFeedback,
            ] {
                View (
                    width: Dimension::px(20),
                    height: Dimension::px(18),
                    shrink: 0
                ) [
                    HudGlyph {
                        game: game.clone(),
                        resolve: touch_quick_turn_glyph,
                    },
                    IgnoreHitTest,
                ]
            } on PointerDown(on_touch_quick_turn_down::callback(game.clone()))
        }
    }
}

/// Keeps `theme` referenced cleanly when tweaking mobile overlay metrics.
#[allow(dead_code)]
const _TOUCH_GAP: i32 = theme::GAP_SM;
