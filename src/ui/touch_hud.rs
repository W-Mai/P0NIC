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
use mirui::prelude::*;
use mirui::render::command::DrawCommand;
use mirui::ui::{IgnoreHitTest, InteractionFeedback};

use crate::i18n;
use crate::input::InputMode;
use crate::model::{Game, Screen};
use crate::sim::Phase;
use crate::theme;
use crate::ui::pixel_bar::PixelBar;
use crate::ui::surface::{Skin, Surface};
use crate::ui::widgets::{CAPTION, LABEL, TechIcon, line_box, pick, ratio};
use crate::view::arena::paint::ArenaPainter;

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
        // Clear idle anchor hint strictly above the bottom HUD / context dock
        // (`52px` tall) so the joystick ring never clips behind bottom buttons.
        let r = Fixed::from_int(if compact { 32 } else { 44 });
        let ax = rect.x + Fixed::from_int(if compact { 58 } else { 96 });
        let bottom_offset = if compact {
            if rect.h >= Fixed::from_int(340) {
                104
            } else {
                88
            }
        } else {
            124
        };
        let ay = rect.y + rect.h - Fixed::from_int(bottom_offset);
        let phase = Fixed::from_ratio((game.clock_ms % 2200) as i32, 2200);
        let pulse = (Fixed::sin_rad(phase * Fixed::PI * 2) + Fixed::ONE) / 2;
        let pct = 44 + (pulse * Fixed::from_int(18)).to_int();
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
            100i32,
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
            pct.clamp(0, 100),
        ))
    } else {
        let (ax, ay, r) = crate::touch::aim_anchor(rect, game.hud.active_artifact.is_some());
        let phase = Fixed::from_ratio(((game.clock_ms + 700) % 2400) as i32, 2400);
        let pulse = (Fixed::sin_rad(phase * Fixed::PI * 2) + Fixed::ONE) / 2;
        let base_pct = if game.fx.rig.third_person { 48 } else { 38 };
        let pct = base_pct + (pulse * Fixed::from_int(16)).to_int();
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

fn narrow_arc() -> bool {
    let area = crate::ui::safe_area::current();
    area.short_landscape() && area.content_width() < 410
}

/// Right-hand ergonomic Touch Action Arc (visible ONLY in `InputMode::Touch`
/// during live combat): 1 large primary Dash button + up to 2 satellite buttons
/// (Active Artifact + Hotfix Macro, auto-hidden when empty) so 75%+ of the
/// viewport stays completely open on portrait & landscape phones.
#[compose]
pub fn touch_action_arc(game: model!(Game)) -> Entity {
    ui! {
        Column (
            position: Position::Absolute,
            top: 0,
            left: 0,
            width: Dimension::FULL,
            height: Dimension::FULL,
            align: AlignItems::FlexEnd,
            justify: JustifyContent::FlexEnd,
            padding: @width {
                Padding {
                    top: Dimension::px(0),
                    right: Dimension::px(pick(width, 10, 20)),
                    bottom: Dimension::px(
                        if !crate::ui::widgets::is_compact(width) {
                            78
                        } else if crate::ui::safe_area::current().content_height() >= 340 {
                            66
                        } else {
                            54
                        },
                    ),
                    left: Dimension::px(0),
                }
            },
            visible: ${
                game.input_mode() == InputMode::Touch && game.screen() == Screen::Arena
                    && game.hud().phase == Phase::Arena && !game.paused() && !game.cine().hides_hud()
            }
        ) [
            IgnoreHitTest,
        ] {
            Row (
                column_gap: ${ if narrow_arc() { theme::GAP_XS } else { theme::GAP_SM } },
                align: AlignItems::FlexEnd
            ) {
                // Satellite #2: Single-use Hotfix Macro pixel arcade button (auto-hidden when empty).
                View (
                    visible: ${ game.hud().macro_slot.is_some() },
                    width: @width { pick(width, if narrow_arc() { 44 } else { 48 }, 58) },
                    height: @width { pick(width, 48, 58) },
                    padding: (Dimension::px(4), Dimension::px(4)),
                    align: AlignItems::Center,
                    justify: JustifyContent::Center
                ) [
                    Surface { skin: Skin::Quiet, accent: ColorToken::Tertiary },
                    InteractionFeedback,
                ] on Tap { game.use_macro(); } {
                    Column (align: AlignItems::Center, row_gap: 2, column_gap: 0) [IgnoreHitTest] {
                        View (
                            width: @width { Dimension::px(pick(width, 20, 24)) },
                            height: @width { Dimension::px(pick(width, 20, 24)) },
                            shrink: 0
                        ) [
                            TechIcon {
                                game: game.clone(),
                                slot: 0,
                                resolve: touch_macro_tech_icon,
                            },
                            IgnoreHitTest,
                        ]
                        Text (
                            style: CAPTION,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text_color: ColorToken::Tertiary,
                            text: ${ i18n::MACRO_LABEL }
                        )
                    }
                }
                // A vertical stack reaches the pause and stats buttons when
                // browser chrome leaves only a shallow landscape viewport.
                View (
                    direction: ${
                        let area = crate::ui::safe_area::current();
                        if area.short_landscape() || (area.content_width() >= 500 && crate::ui::widgets::viewport_is_short()) {
                            mirui::ui::layout::FlexDirection::Row
                        } else {
                            mirui::ui::layout::FlexDirection::Column
                        }
                    },
                    row_gap: theme::GAP_SM,
                    column_gap: ${ if narrow_arc() { theme::GAP_XS } else { theme::GAP_SM } },
                    align: AlignItems::FlexEnd
                ) {
                    // Satellite #1: Chargeable Active Artifact pixel arcade button + charge meter.
                    View (
                        visible: ${ game.hud().active_artifact.is_some() },
                        width: @width { pick(width, if narrow_arc() { 50 } else { 54 }, 64) },
                        height: @width { pick(width, 54, 64) },
                        padding: (Dimension::px(4), Dimension::px(4)),
                        align: AlignItems::Center,
                        justify: JustifyContent::Center
                    ) [
                        Surface { skin: Skin::Secondary, accent: ColorToken::Primary },
                        InteractionFeedback,
                    ] on Tap { game.use_active(); } {
                        Column (width: Dimension::FULL, align: AlignItems::Center, row_gap: 2, column_gap: 0) [IgnoreHitTest] {
                            View (
                                width: @width { Dimension::px(pick(width, 20, 24)) },
                                height: @width { Dimension::px(pick(width, 20, 24)) },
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
                                    if game.hud().active_charge >= game.hud().active_max_charge && game.hud().active_max_charge > 0 {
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
                                    if game.hud().active_charge >= game.hud().active_max_charge && game.hud().active_max_charge > 0 {
                                        theme::COIN
                                    } else {
                                        theme::METER_SHIELD
                                    }
                                },
                                value: ${ ratio(i32::from(game.hud().active_charge), i32::from(game.hud().active_max_charge.max(1))) }
                            )
                        }
                    }
                    // Primary large Panic Dash pixel arcade keycap button + cooldown bar.
                    View (
                        width: @width { pick(width, if narrow_arc() { 56 } else { 66 }, 78) },
                        height: @width { pick(width, 66, 78) },
                        padding: (Dimension::px(6), Dimension::px(6)),
                        align: AlignItems::Center,
                        justify: JustifyContent::Center
                    ) [
                        Surface { skin: Skin::Primary, accent: ColorToken::Primary },
                        InteractionFeedback,
                    ] on Tap { game.dash(); } {
                        Column (width: Dimension::FULL, align: AlignItems::Center, row_gap: 2, column_gap: 0) [IgnoreHitTest] {
                            Text (
                                style: LABEL,
                                font_size: theme::TEXT_CAPTION,
                                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                                text_color: ColorToken::OnPrimary,
                                text: ${ i18n::DASH_LABEL }
                            )
                            Text (
                                style: CAPTION,
                                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                                text_color: ColorToken::OnPrimary,
                                text: ${ format_args!("{}%", game.hud().dash_ready_pct) },
                                capacity: 8
                            )
                            PixelBar (
                                width: Dimension::FULL,
                                height: Dimension::px(4),
                                border_radius: Fixed::ZERO,
                                track_color: ColorToken::Surface,
                                fill_color: ColorToken::OnPrimary,
                                value: ${ ratio(game.hud().dash_ready_pct, 100) }
                            )
                        }
                    }
                }
            }
        }
    }
}

/// Machined 3D 180-degree Quick-Turn touch pill, visible ONLY in third-person
/// combat when no context prompt is active, anchored strictly inside the
/// thumb action zone (zero overlap with `hud_top`, `tower_minimap`, `Combo`,
/// `vitals`, `aim_anchor`, `touch_action_arc`, or `hud_bottom`).
#[compose]
pub fn touch_quick_turn_button(game: model!(Game)) -> Entity {
    ui! {
        Column (
            position: Position::Absolute,
            top: 0,
            left: 0,
            width: Dimension::FULL,
            height: Dimension::FULL,
            align: AlignItems::FlexEnd,
            justify: JustifyContent::FlexEnd,
            padding: @width {
                let area = crate::ui::safe_area::current();
                let ch = area.content_height();
                let bottom = if ch < 340 {
                    // Short landscape: directly above outer Dash button (54 + 66 + 8 = 128).
                    128
                } else if ch < 420 {
                    // Normal landscape (844x390): sits cleanly at y in [122, 150]
                    // below Combo (112) and above aim_anchor (180).
                    (ch - 150).max(168)
                } else {
                    // Portrait (390x844): thumb-reachable just above aim_anchor.
                    284
                };
                Padding {
                    top: Dimension::px(0),
                    right: Dimension::px(pick(width, 10, 20)),
                    bottom: Dimension::px(bottom),
                    left: Dimension::px(0),
                }
            },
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
                width: ${
                    let ch = crate::ui::safe_area::current().content_height();
                    Dimension::px(if ch < 340 { 38 } else { 44 })
                },
                height: ${
                    let ch = crate::ui::safe_area::current().content_height();
                    Dimension::px(if ch < 340 { 28 } else { 32 })
                },
                align: AlignItems::Center,
                justify: JustifyContent::Center
            ) [
                Surface {
                    skin: Skin::Quiet,
                    accent: theme::METER_SHIELD,
                },
                InteractionFeedback,
            ] {
                Text (
                    style: LABEL,
                    font_size: theme::TEXT_CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: theme::METER_SHIELD,
                    text: ${ i18n::QUICK_TURN_180 }
                )
            } on Tap { game.trigger_quick_turn(); }
        }
    }
}

/// Keeps `theme` referenced cleanly when tweaking mobile overlay metrics.
#[allow(dead_code)]
const _TOUCH_GAP: i32 = theme::GAP_SM;
