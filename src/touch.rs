//! Multi-touch floating virtual-joystick and 3D look-swipe router.
//!
//! Playfield `PointerDown`/`PointerMove`/`PointerUp`/`PointerCancel` handlers
//! feed logical-pixel touch samples directly into [`apply_sample`], relying on
//! `mirui`'s native hit-testing and per-pointer `RawPointerCapture` to keep
//! HUD buttons and multi-touch thumbs cleanly isolated.

use mirui::types::Fixed;

use crate::input::{InputMode, combat_input_enabled};
use crate::model::Game;

/// Inner deadzone fraction of the joystick radius.
const DEADZONE_RATIO: (i32, i32) = (12, 100);
/// Floating base follows the finger once it stretches beyond this radius ratio.
const FOLLOW_RATIO: (i32, i32) = (135, 100);
/// Outer ring radius in logical pixels on wide and compact viewports.
const RADIUS_WIDE: i32 = 54;
const RADIUS_COMPACT: i32 = 36;
/// Safe margin keeping the floating base away from viewport edges.
const EDGE_MARGIN_WIDE: i32 = 64;
const EDGE_MARGIN_COMPACT: i32 = 42;
/// Pixels of horizontal right-half drag that equal full turn speed for legacy callers.
const LOOK_SENSITIVITY_PX: i32 = 12;
/// Direct 1:1 touch look-swipe sensitivity in degrees per logical pixel.
/// Portrait/compact phones (~180px right-half width) turn ~110° in one swipe;
/// landscape/wide screens turn ~90° across ~200px without dt throttling.
const LOOK_DEG_PER_PX_COMPACT: (i32, i32) = (62, 100);
const LOOK_DEG_PER_PX_WIDE: (i32, i32) = (45, 100);
/// Per-tick cap on direct touch look degrees so synthetic jumps stay smooth.
const LOOK_MAX_STEP_DEG: i32 = 45;
/// Extra ergonomic hit margin around the cyan aim joystick anchor in 3D mode.
const AIM_HIT_PAD_WIDE_PX: i32 = 16;
const AIM_HIT_PAD_MID_PX: i32 = 10;
const AIM_HIT_PAD_SHORT_PX: i32 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TouchPhase {
    Down,
    Move,
    Up,
    Cancel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TouchSample {
    pub phase: TouchPhase,
    pub id: i32,
    pub x: Fixed,
    pub y: Fixed,
}

/// Adaptive scale cap ensuring touch controls stay roomy on portrait phones
/// (`80/100/120%`), bounded on normal landscape (`<= 110%`), and never crowd
/// short landscape phones (`<= 100%`).
pub fn effective_touch_scale(area: crate::ui::safe_area::SafeArea, saved: u8) -> u8 {
    let base = crate::settings::clamp_touch_scale(saved);
    let ch = area.content_height();
    if ch < 340 {
        base.min(100)
    } else if ch < 420 {
        base.min(110)
    } else {
        base
    }
}

/// Scale a logical pixel dimension by an effective percentage (`80..=120`).
#[inline]
pub const fn scale_px(px: i32, scale_pct: u8) -> i32 {
    let v = (px * scale_pct as i32 + 50) / 100;
    if v < 1 { 1 } else { v }
}

/// Computed touch action arc sizing shared by `touch.rs`, `ui::touch_hud`, and `ui::arena`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActionArcMetrics {
    pub edge_pad: i32,
    pub bottom: i32,
    pub gap: i32,
    pub row_arc: bool,
    pub dash_w: i32,
    pub dash_h: i32,
    pub active_w: i32,
    pub active_h: i32,
    pub macro_w: i32,
    pub macro_h: i32,
    pub total_w: i32,
    pub total_h: i32,
}

/// Deterministic layout metrics for the touch action arc given viewport `rect`,
/// active slot occupancy, and effective scale percentage.
pub fn action_arc_metrics(
    rect: mirui::types::Rect,
    has_active_artifact: bool,
    has_macro: bool,
    scale_pct: u8,
) -> ActionArcMetrics {
    let cw = rect.w.to_int().max(1);
    let ch = rect.h.to_int().max(1);
    let portrait = ch > cw;
    let compact = crate::ui::widgets::is_compact(rect.w);
    let short_land = !portrait && ch < 420;
    let narrow_arc = short_land && cw < 410;
    let edge_pad = if compact { 10 } else { 20 };
    let gap = if narrow_arc { 4 } else { 8 };
    let bottom = if !compact && !short_land {
        78
    } else if ch >= 340 {
        66
    } else {
        54
    };
    let use_compact_sizes = compact || short_land;
    let dash_w = scale_px(
        if !use_compact_sizes {
            78
        } else if narrow_arc {
            56
        } else {
            66
        },
        scale_pct,
    );
    let dash_h = scale_px(if !use_compact_sizes { 78 } else { 66 }, scale_pct);
    let active_w = scale_px(
        if !use_compact_sizes {
            64
        } else if narrow_arc {
            50
        } else {
            54
        },
        scale_pct,
    );
    let active_h = scale_px(if !use_compact_sizes { 64 } else { 54 }, scale_pct);
    let macro_w = scale_px(
        if !use_compact_sizes {
            58
        } else if narrow_arc {
            44
        } else {
            48
        },
        scale_pct,
    );
    let macro_h = scale_px(if !use_compact_sizes { 58 } else { 48 }, scale_pct);
    let row_arc = short_land;
    let (total_w, total_h) = if row_arc {
        let w = dash_w
            + if has_active_artifact {
                gap + active_w
            } else {
                0
            }
            + if has_macro { gap + macro_w } else { 0 };
        (w, dash_h)
    } else {
        let col_w = dash_w.max(if has_active_artifact { active_w } else { 0 });
        let col_h = dash_h
            + if has_active_artifact {
                gap + active_h
            } else {
                0
            };
        let w = col_w + if has_macro { gap + macro_w } else { 0 };
        (w, col_h.max(if has_macro { macro_h } else { 0 }))
    };
    ActionArcMetrics {
        edge_pad,
        bottom,
        gap,
        row_arc,
        dash_w,
        dash_h,
        active_w,
        active_h,
        macro_w,
        macro_h,
        total_w,
        total_h,
    }
}

/// Shared resting centre and ring radius `(cx, cy, radius)` for the movement
/// virtual joystick (used by BOTH fixed-stick input in `touch.rs` and idle/fixed
/// painting in `ui::touch_hud`). Strictly enforces `ay <= rect.y + rect.h - 54 - r - 6`.
pub fn move_rest_anchor(
    rect: mirui::types::Rect,
    scale_pct: u8,
    left_handed: bool,
) -> (Fixed, Fixed, Fixed) {
    let compact = crate::ui::widgets::is_compact(rect.w) || rect.h < Fixed::from_int(420);
    let base_r = if compact { 32 } else { 44 };
    let r_px = scale_px(base_r, scale_pct);
    let side_inset = scale_px(if compact { 58 } else { 96 }, scale_pct).max(r_px + 10);
    let ax = if left_handed {
        rect.x + rect.w - Fixed::from_int(side_inset)
    } else {
        rect.x + Fixed::from_int(side_inset)
    };
    let bottom_offset = if compact {
        if rect.h >= Fixed::from_int(340) {
            104
        } else {
            88
        }
    } else {
        124
    };
    let max_ay = rect.y + rect.h - Fixed::from_int(54 + r_px + 6);
    let min_ay = rect.y + Fixed::from_int(68 + r_px);
    let ay = (rect.y + rect.h - Fixed::from_int(bottom_offset))
        .min(max_ay)
        .max(min_ay);
    (ax, ay, Fixed::from_int(r_px))
}

/// Whether the current viewport point lies in the movement joystick half
/// (honoring `left_handed` mirror; portrait flips `52% -> 48%`).
pub fn in_joystick_zone_for(x: Fixed, y: Fixed, vw: Fixed, vh: Fixed, left_handed: bool) -> bool {
    let compact = vw < Fixed::from_int(560) || vh < Fixed::from_int(540);
    let top_clear = Fixed::from_int(if compact { 60 } else { 96 });
    let bottom_clear = Fixed::from_int(if compact { 52 } else { 72 });
    if y <= top_clear || y >= vh - bottom_clear {
        return false;
    }
    if left_handed {
        let split = if vh > vw { 48 } else { 50 };
        x >= vw * Fixed::from_ratio(split, 100)
    } else {
        let split = if vh > vw { 52 } else { 50 };
        x < vw * Fixed::from_ratio(split, 100)
    }
}

/// Whether the current viewport point lies in the look/aim half
/// (honoring `left_handed` mirror; portrait flips `52% -> 48%`).
pub fn in_look_zone_for(x: Fixed, y: Fixed, vw: Fixed, vh: Fixed, left_handed: bool) -> bool {
    let compact = vw < Fixed::from_int(560) || vh < Fixed::from_int(540);
    let top_clear = Fixed::from_int(if compact { 60 } else { 96 });
    let bottom_clear = Fixed::from_int(if compact { 52 } else { 76 });
    if y <= top_clear || y >= vh - bottom_clear {
        return false;
    }
    if left_handed {
        let split = if vh > vw { 48 } else { 50 };
        x < vw * Fixed::from_ratio(split, 100)
    } else {
        let split = if vh > vw { 52 } else { 50 };
        x >= vw * Fixed::from_ratio(split, 100)
    }
}

/// Whether the current viewport point lies in the left combat playfield where
/// the floating virtual movement joystick may spawn (clear of top/bottom HUD).
pub fn in_joystick_zone(x: Fixed, y: Fixed, vw: Fixed, vh: Fixed) -> bool {
    in_joystick_zone_for(x, y, vw, vh, crate::settings::touch_left_handed())
}

/// Whether the point lies in the right-side playfield (clear of HUD buttons)
/// for twin-stick bullet aiming (2D top-down) or camera look + forward aim (3D).
pub fn in_look_zone(x: Fixed, y: Fixed, vw: Fixed, vh: Fixed) -> bool {
    in_look_zone_for(x, y, vw, vh, crate::settings::touch_left_handed())
}

/// Extra hit pad around the 3D cyan Aim Joystick anchor.
pub fn aim_hit_pad_px(rect: mirui::types::Rect) -> i32 {
    let ch = rect.h.to_int();
    let cw = rect.w.to_int();
    if ch < 340 && cw >= ch {
        AIM_HIT_PAD_SHORT_PX
    } else if ch < 420 && cw >= ch {
        AIM_HIT_PAD_MID_PX
    } else {
        AIM_HIT_PAD_WIDE_PX
    }
}

/// Resting centre and ring radius `(cx, cy, radius)` of the 360° cyan Aim
/// Joystick in canvas coordinates, honoring scale, left-handed mirror, and
/// zero-overlap placement across all portrait / normal / short landscape viewports.
pub fn aim_anchor_for(
    rect: mirui::types::Rect,
    has_active_artifact: bool,
    has_macro: bool,
    scale_pct: u8,
    left_handed: bool,
) -> (Fixed, Fixed, Fixed) {
    let cw = rect.w.to_int().max(1);
    let ch = rect.h.to_int().max(1);
    let portrait = ch > cw;
    let short_land = !portrait && ch < 340;
    let compact = crate::ui::widgets::is_compact(rect.w) || ch < 420;
    let arc = action_arc_metrics(rect, has_active_artifact, has_macro, scale_pct);
    let r_px = scale_px(if compact || short_land { 28 } else { 36 }, scale_pct);
    let hit_r = r_px + aim_hit_pad_px(rect);

    if short_land {
        // Short landscape (`640×294` / `594×278` / `548×278`): shift aim stick
        // horizontally inward right beside the action arc, staying completely below
        // the `180°` button (`y <= 150`) and clear of `hud_bottom` (`ch - 54`).
        let inner_offset = arc.edge_pad + arc.total_w + 8 + r_px;
        let ax = if left_handed {
            rect.x + Fixed::from_int(inner_offset)
        } else {
            rect.x + rect.w - Fixed::from_int(inner_offset)
        };
        let ay = rect.y + rect.h - Fixed::from_int(arc.bottom + r_px + 2);
        return (ax, ay, Fixed::from_int(r_px));
    }

    let side_inset = (arc.edge_pad + arc.dash_w / 2).max(r_px + 12);
    let ax = if left_handed {
        rect.x + Fixed::from_int(side_inset)
    } else {
        rect.x + rect.w - Fixed::from_int(side_inset)
    };
    let arc_top = ch - arc.bottom - arc.total_h;
    let ay_rel = (arc_top - hit_r - 6).max(if compact { 120 } else { 150 });
    (ax, rect.y + Fixed::from_int(ay_rel), Fixed::from_int(r_px))
}

/// Resting centre and ring radius `(cx, cy, radius)` of the 360° cyan Aim Joystick.
pub fn aim_anchor(rect: mirui::types::Rect, has_active_artifact: bool) -> (Fixed, Fixed, Fixed) {
    let area = crate::ui::safe_area::current();
    let scale = effective_touch_scale(area, crate::settings::touch_scale());
    aim_anchor_for(
        rect,
        has_active_artifact,
        false,
        scale,
        crate::settings::touch_left_handed(),
    )
}

/// Exact dimensions and offsets `(width, height, bottom_pad, side_pad)` for the
/// 3D `180°` Quick-Turn touch button, verified zero-overlap across all 5 viewports.
pub fn quick_turn_metrics(
    rect: mirui::types::Rect,
    has_active_artifact: bool,
    has_macro: bool,
    scale_pct: u8,
) -> (i32, i32, i32, i32) {
    let cw = rect.w.to_int().max(1);
    let ch = rect.h.to_int().max(1);
    let portrait = ch > cw;
    let arc = action_arc_metrics(rect, has_active_artifact, has_macro, scale_pct);
    if !portrait && ch < 340 {
        // Short landscape: sits directly above outer Dash button (`54 + dash_h + 8`).
        let bottom = arc.bottom + arc.dash_h + 8;
        return (38, 28, bottom, arc.edge_pad);
    }
    if !portrait && ch < 420 {
        // Normal landscape (`844×390`): `y in [122, 150]` strictly below Combo/buffs
        // (`<= 116`) and above `aim_anchor` (`>= 163`).
        let h = 28;
        let bottom = (ch - 150).max(arc.bottom + arc.dash_h + 8);
        return (44, h, bottom, arc.edge_pad);
    }
    // Portrait (`390×844`) & wide tablet: cleanly above `aim_anchor` hit circle.
    let (_, aim_cy, aim_r) = aim_anchor_for(rect, has_active_artifact, has_macro, scale_pct, false);
    let aim_hit_top = (aim_cy - rect.y).to_int() - aim_r.to_int() - aim_hit_pad_px(rect);
    let bottom = (ch - (aim_hit_top - 8)).max(arc.bottom + arc.total_h + 64);
    (44, 32, bottom, arc.edge_pad)
}

/// Whether a canvas-space touch lands on the dedicated 360° Aim Joystick anchor
/// in 3D mode (hidden on short landscape when a context prompt is open).
#[allow(clippy::too_many_arguments)]
pub fn in_aim_anchor_for(
    px: Fixed,
    py: Fixed,
    rect: mirui::types::Rect,
    has_active_artifact: bool,
    has_macro: bool,
    has_context_prompt: bool,
    scale_pct: u8,
    left_handed: bool,
) -> bool {
    let ch = rect.h.to_int();
    let cw = rect.w.to_int();
    if has_context_prompt && ch < 340 && cw >= ch {
        return false;
    }
    let (ax, ay, r) = aim_anchor_for(rect, has_active_artifact, has_macro, scale_pct, left_handed);
    let hit_r = r + Fixed::from_int(aim_hit_pad_px(rect));
    let dx = px - ax;
    let dy = py - ay;
    dx * dx + dy * dy <= hit_r * hit_r
}

/// Whether a canvas-space touch lands on the dedicated 360° Aim Joystick anchor.
pub fn in_aim_anchor(
    px: Fixed,
    py: Fixed,
    rect: mirui::types::Rect,
    has_active_artifact: bool,
) -> bool {
    let area = crate::ui::safe_area::current();
    let scale = effective_touch_scale(area, crate::settings::touch_scale());
    in_aim_anchor_for(
        px,
        py,
        rect,
        has_active_artifact,
        false,
        false,
        scale,
        crate::settings::touch_left_handed(),
    )
}

/// Keep samples and stick positions in full-canvas coordinates. Only the
/// thumb zones and the limits of the floating base move with the HUD.
fn controls(game: &Game) -> mirui::types::Rect {
    let area = crate::ui::safe_area::current();
    mirui::types::Rect::new(
        Fixed::from_int(area.left),
        Fixed::from_int(area.top),
        (game.input.viewport[0] - Fixed::from_int(area.left + area.right)).max(Fixed::ONE),
        (game.input.viewport[1] - Fixed::from_int(area.top + area.bottom)).max(Fixed::ONE),
    )
}

/// Apply one touch sample to `game`. Returns `true` when claimed by a cinematic,
/// the virtual joystick or the look-swipe control.
pub fn apply_sample(game: &mut Game, sample: TouchSample, now_ms: u64) -> bool {
    use crate::input::target::Tap;
    game.set_input_mode(InputMode::Touch);
    if sample.phase == TouchPhase::Down {
        game.skip_cine();
    }

    if !combat_input_enabled(game) {
        game.input.stick.tap = None;
        let had_move = game.input.stick.active;
        let had_aim = game.input.stick.aim_active;
        if had_move || had_aim || game.input.stick.look_pointer_id.is_some() {
            game.input.stick.clear();
            if had_move {
                game.input.stick.fade_ms = now_ms;
            }
            if had_aim {
                game.input.stick.aim_fade_ms = now_ms;
            }
        }
        return false;
    }

    let area = crate::ui::safe_area::current();
    let eff_scale = effective_touch_scale(area, crate::settings::touch_scale());
    let left_handed = crate::settings::touch_left_handed();
    let fixed_stick = crate::settings::touch_fixed_stick();
    let rect = controls(game);
    let (vw, vh) = (rect.w, rect.h);
    let compact = vw < Fixed::from_int(560) || vh < Fixed::from_int(540);
    let base_radius = if compact { RADIUS_COMPACT } else { RADIUS_WIDE };
    let radius = Fixed::from_int(scale_px(base_radius, eff_scale));
    let margin = Fixed::from_int(if compact {
        EDGE_MARGIN_COMPACT
    } else {
        EDGE_MARGIN_WIDE
    });

    let clamp_x = |x: Fixed| x.clamp(rect.x + margin, rect.x + (vw - margin).max(margin));
    let clamp_y = |y: Fixed| y.clamp(rect.y + margin, rect.y + (vh - margin).max(margin));
    match sample.phase {
        TouchPhase::Down => {
            // Skip taps must not start a hidden stick or look swipe. Keep
            // routing moves and releases for a thumb already on the screen.
            if game.cine.hides_hud() {
                return true;
            }
            let (x, y) = (sample.x - rect.x, sample.y - rect.y);
            if x < Fixed::ZERO || x >= vw {
                return false;
            }
            if y >= Fixed::ZERO && y < vh {
                game.input.stick.tap = Some(Tap::begin(sample.id, sample.x, sample.y, now_ms));
            }
            if game.input.stick.pointer_id.is_none() {
                if fixed_stick {
                    let (rx, ry, rr) = move_rest_anchor(rect, eff_scale, left_handed);
                    let claim_r = rr * Fixed::from_ratio(16, 10);
                    let dx = sample.x - rx;
                    let dy = sample.y - ry;
                    if dx * dx + dy * dy <= claim_r * claim_r {
                        let d = (dx * dx + dy * dy).sqrt();
                        let deadzone = rr * Fixed::from_ratio(DEADZONE_RATIO.0, DEADZONE_RATIO.1);
                        let cur = if d > rr && d > Fixed::ZERO {
                            [rx + dx * rr / d, ry + dy * rr / d]
                        } else {
                            [sample.x, sample.y]
                        };
                        let axis = if d <= deadzone || d.is_zero() {
                            [Fixed::ZERO; 2]
                        } else {
                            let span = (rr - deadzone).max(Fixed::ONE);
                            let mag = ((d - deadzone) / span).clamp(Fixed::ZERO, Fixed::ONE);
                            [dx * mag / d, -(dy * mag / d)]
                        };
                        game.input.stick.active = true;
                        game.input.stick.pointer_id = Some(sample.id);
                        game.input.stick.origin = [rx, ry];
                        game.input.stick.current = cur;
                        game.input.stick.radius = rr;
                        game.input.stick.axis = axis;
                        return true;
                    }
                } else if in_joystick_zone_for(x, y, vw, vh, left_handed) {
                    let ox = clamp_x(sample.x);
                    let oy = clamp_y(sample.y);
                    game.input.stick.active = true;
                    game.input.stick.pointer_id = Some(sample.id);
                    game.input.stick.origin = [ox, oy];
                    game.input.stick.current = [ox, oy];
                    game.input.stick.radius = radius;
                    game.input.stick.axis = [Fixed::ZERO; 2];
                    return true;
                }
            }
            if game.fx.rig.third_person {
                // Dedicated 360° cyan aim stick lets 3D mobile players force-aim
                // in ANY direction without hijacking camera look.
                let has_active = game.hud.active_artifact.is_some();
                let has_macro = game.hud.macro_slot.is_some();
                let has_prompt = game.hud.context_prompt != crate::model::ContextPrompt::None;
                if game.input.stick.aim_pointer_id.is_none()
                    && in_aim_anchor_for(
                        sample.x,
                        sample.y,
                        rect,
                        has_active,
                        has_macro,
                        has_prompt,
                        eff_scale,
                        left_handed,
                    )
                {
                    let (ax, ay, aim_r) =
                        aim_anchor_for(rect, has_active, has_macro, eff_scale, left_handed);
                    game.input.stick.aim_active = true;
                    game.input.stick.aim_pointer_id = Some(sample.id);
                    game.input.stick.aim_origin = [ax, ay];
                    game.input.stick.aim_current = [ax, ay];
                    game.input.stick.aim_radius = aim_r;
                    game.input.stick.aim_axis = [Fixed::ZERO; 2];
                    return true;
                }
                if game.input.stick.look_pointer_id.is_none()
                    && in_look_zone_for(x, y, vw, vh, left_handed)
                {
                    game.input.stick.look_pointer_id = Some(sample.id);
                    game.input.stick.look_last_x = sample.x;
                    game.input.stick.look_pos = [sample.x, sample.y];
                    game.input.stick.look_dragging = false;
                    return true;
                }
            } else if game.input.stick.aim_pointer_id.is_none()
                && in_look_zone_for(x, y, vw, vh, left_handed)
            {
                let (_, _, aim_r) = aim_anchor_for(
                    rect,
                    game.hud.active_artifact.is_some(),
                    game.hud.macro_slot.is_some(),
                    eff_scale,
                    left_handed,
                );
                let ox = clamp_x(sample.x);
                let oy = clamp_y(sample.y);
                game.input.stick.aim_active = true;
                game.input.stick.aim_pointer_id = Some(sample.id);
                game.input.stick.aim_origin = [ox, oy];
                game.input.stick.aim_current = [ox, oy];
                game.input.stick.aim_radius = aim_r;
                game.input.stick.aim_axis = [Fixed::ZERO; 2];
                return true;
            }
            false
        }
        TouchPhase::Move => {
            Tap::cancel_drag(&mut game.input.stick.tap, sample.id, sample.x, sample.y);
            if game.input.stick.pointer_id == Some(sample.id) {
                let stick_r = game.input.stick.radius.max(Fixed::ONE);
                let mut ox = game.input.stick.origin[0];
                let mut oy = game.input.stick.origin[1];
                if !fixed_stick {
                    let dx = sample.x - ox;
                    let dy = sample.y - oy;
                    let dist = (dx * dx + dy * dy).sqrt();
                    let follow = stick_r * Fixed::from_ratio(FOLLOW_RATIO.0, FOLLOW_RATIO.1);
                    if dist > follow && dist > Fixed::ZERO {
                        // Gently pull the floating base toward the dragging thumb.
                        let shift = dist - follow;
                        ox = clamp_x(ox + dx * shift / dist);
                        oy = clamp_y(oy + dy * shift / dist);
                        game.input.stick.origin = [ox, oy];
                    }
                }
                let dx = sample.x - ox;
                let dy = sample.y - oy;
                let dist = (dx * dx + dy * dy).sqrt();
                let deadzone = stick_r * Fixed::from_ratio(DEADZONE_RATIO.0, DEADZONE_RATIO.1);
                if dist > stick_r && dist > Fixed::ZERO {
                    game.input.stick.current = [ox + dx * stick_r / dist, oy + dy * stick_r / dist];
                } else {
                    game.input.stick.current = [sample.x, sample.y];
                }
                if dist <= deadzone || dist.is_zero() {
                    game.input.stick.axis = [Fixed::ZERO; 2];
                } else {
                    let span = (stick_r - deadzone).max(Fixed::ONE);
                    let mag = ((dist - deadzone) / span).clamp(Fixed::ZERO, Fixed::ONE);
                    // Screen +y is down; sim +y is up, so invert dy.
                    game.input.stick.axis = [dx * mag / dist, -(dy * mag / dist)];
                }
                return true;
            }
            if game.input.stick.aim_pointer_id == Some(sample.id) {
                let aim_r = game.input.stick.aim_radius.max(Fixed::ONE);
                let mut ox = game.input.stick.aim_origin[0];
                let mut oy = game.input.stick.aim_origin[1];
                if !game.fx.rig.third_person {
                    let dx = sample.x - ox;
                    let dy = sample.y - oy;
                    let dist = (dx * dx + dy * dy).sqrt();
                    let follow = aim_r * Fixed::from_ratio(FOLLOW_RATIO.0, FOLLOW_RATIO.1);
                    if dist > follow && dist > Fixed::ZERO {
                        let shift = dist - follow;
                        ox = clamp_x(ox + dx * shift / dist);
                        oy = clamp_y(oy + dy * shift / dist);
                        game.input.stick.aim_origin = [ox, oy];
                    }
                }
                let dx = sample.x - ox;
                let dy = sample.y - oy;
                let dist = (dx * dx + dy * dy).sqrt();
                let deadzone = aim_r * Fixed::from_ratio(DEADZONE_RATIO.0, DEADZONE_RATIO.1);
                if dist > aim_r && dist > Fixed::ZERO {
                    game.input.stick.aim_current = [ox + dx * aim_r / dist, oy + dy * aim_r / dist];
                } else {
                    game.input.stick.aim_current = [sample.x, sample.y];
                }
                if dist <= deadzone || dist.is_zero() {
                    game.input.stick.aim_axis = [Fixed::ZERO; 2];
                } else {
                    // Normalize to a crisp unit aim direction once past deadzone.
                    game.input.stick.aim_axis = [dx / dist, -(dy / dist)];
                }
                return true;
            }
            if game.input.stick.look_pointer_id == Some(sample.id) {
                let delta = sample.x - game.input.stick.look_last_x;
                game.input.stick.look_last_x = sample.x;
                game.input.stick.look_pos = [sample.x, sample.y];
                let deg_per_px = if compact {
                    Fixed::from_ratio(LOOK_DEG_PER_PX_COMPACT.0, LOOK_DEG_PER_PX_COMPACT.1)
                } else {
                    Fixed::from_ratio(LOOK_DEG_PER_PX_WIDE.0, LOOK_DEG_PER_PX_WIDE.1)
                };
                let max_step = Fixed::from_int(LOOK_MAX_STEP_DEG);
                game.input.stick.look_delta_deg = (game.input.stick.look_delta_deg
                    + delta * deg_per_px)
                    .clamp(-max_step, max_step);
                let turn =
                    (delta / Fixed::from_int(LOOK_SENSITIVITY_PX)).clamp(-Fixed::ONE, Fixed::ONE);
                game.input.stick.look_turn =
                    (game.input.stick.look_turn + turn).clamp(-Fixed::ONE, Fixed::ONE);
                if game.input.stick.tap.is_none() || delta.abs() >= Fixed::from_int(4) {
                    game.input.stick.look_dragging = true;
                }
                return true;
            }
            false
        }
        TouchPhase::Up | TouchPhase::Cancel => {
            let tap = Tap::end(
                &mut game.input.stick.tap,
                sample.id,
                sample.x,
                sample.y,
                now_ms,
            );
            let mut claimed = sample.phase == TouchPhase::Up
                && tap.is_some()
                && crate::input::target::select(game, tap);
            if game.input.stick.pointer_id == Some(sample.id) {
                game.input.stick.active = false;
                game.input.stick.pointer_id = None;
                game.input.stick.axis = [Fixed::ZERO; 2];
                game.input.stick.fade_ms = now_ms;
                claimed = true;
            }
            if game.input.stick.aim_pointer_id == Some(sample.id) {
                game.input.stick.aim_active = false;
                game.input.stick.aim_pointer_id = None;
                game.input.stick.aim_axis = [Fixed::ZERO; 2];
                game.input.stick.aim_fade_ms = now_ms;
                claimed = true;
            }
            if game.input.stick.look_pointer_id == Some(sample.id) {
                game.input.stick.look_pointer_id = None;
                game.input.stick.look_turn = Fixed::ZERO;
                game.input.stick.look_delta_deg = Fixed::ZERO;
                game.input.stick.look_dragging = false;
                claimed = true;
            }
            claimed
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mirui::core::i18n::Locale;
    use mirui::core::reactive::Signal;
    use mirui::prelude::App;

    fn test_game() -> Game {
        let mut app = App::headless(1280, 720);
        let save = crate::save::install(&mut app, None);
        let mut game = Game::new(Signal::new(Locale::ZhCn), save);
        game.start_run();
        game.input.viewport = [Fixed::from_int(1280), Fixed::from_int(720)];
        game
    }

    #[test]
    fn tap_selects_on_both_cameras_without_stealing_a_stick_or_hud_press() {
        use crate::sim::{BossNode, BossNodeKind, RunMode};
        use mirui::types::Rect;
        let mut app = App::headless(1280, 720);
        let save = crate::save::install(&mut app, None);
        let mut g = Game::new(Signal::new(Locale::ZhCn), save);
        g.set_mode(RunMode::Classic);
        g.start_run();
        g.cine = crate::model::Cine::None;
        let f = Fixed::from_int;
        let (x, y) = (g.sim.player.x, g.sim.player.y);
        let n = BossNode {
            active: true,
            kind: BossNodeKind::GoldStickyNote,
            x: x + f(115),
            y: y + f(128),
            radius: f(20),
            hp: f(1),
            max_hp: f(1),
            ..BossNode::default()
        };
        g.sim.boss_arena.nodes[0] = n;
        g.fx.view_rect = Rect::new(f(0), f(0), f(1280), f(720));
        g.fx.follow([x, f(0), y], [f(300), f(200)], [f(1600), f(1000)], 16);
        for third in [false, true] {
            g.fx.rig.restore(third, Fixed::PI / 2);
            let p = crate::view::arena::camera::project(
                g.fx.camera(),
                g.fx.view_rect,
                [n.x, n.radius, n.y],
            )
            .unwrap();
            let thumb = TouchSample {
                phase: TouchPhase::Down,
                id: 1,
                x: f(155),
                y: f(400),
            };
            assert!(apply_sample(&mut g, thumb, 0));
            let down = TouchSample {
                phase: TouchPhase::Down,
                id: 2,
                x: p.x,
                y: p.y,
            };
            let up = TouchSample {
                phase: TouchPhase::Up,
                ..down
            };
            for swipe in [true, false] {
                apply_sample(&mut g, down, 100);
                if swipe {
                    apply_sample(
                        &mut g,
                        TouchSample {
                            phase: TouchPhase::Move,
                            x: p.x + f(30),
                            ..down
                        },
                        130,
                    );
                }
                apply_sample(&mut g, up, 175);
                assert_eq!(
                    g.sim.focus_spot().is_some(),
                    !swipe,
                    "camera={third} target={p:?}"
                );
                assert_eq!(g.input.stick.pointer_id, Some(1));
            }
            g.sim.focus = None;
            apply_sample(&mut g, down, 400);
            apply_sample(&mut g, up, 800);
            assert!(g.sim.focus.is_none());
            apply_sample(
                &mut g,
                TouchSample {
                    phase: TouchPhase::Up,
                    ..thumb
                },
                920,
            );
        }
    }

    #[test]
    fn tapping_a_visible_shutter_only_marks_it_and_a_swipe_does_nothing() {
        use crate::sim::{RunMode, TOWER_TILE, focus::Target};
        use mirui::types::Rect;
        let mut app = App::headless(852, 393);
        let save = crate::save::install(&mut app, None);
        let mut g = Game::new(Signal::new(Locale::ZhCn), save);
        g.set_mode(RunMode::Tower);
        g.start_run();
        g.cine = crate::model::Cine::None;
        let f = Fixed::from_int;
        let ctr = |i: usize| f(i as i32 * TOWER_TILE + TOWER_TILE / 2);
        let (host, (c, r), (a, b)) = g.sim.tower.vault_entrance().unwrap();
        let room = &mut g.sim.tower.rooms[usize::from(host)];
        room.cleared = true;
        room.entered = true;
        room.discovered = true;
        g.sim.tower.current_room = host;
        let (x, z) = (ctr(a), ctr(b));
        (g.sim.player.x, g.sim.player.y) = (x, z);
        let facing = Fixed::atan2(ctr(r) - z, ctr(c) - x);
        g.input.viewport = [f(852), f(393)];
        g.fx.view_rect = Rect::new(f(0), f(0), f(852), f(393));
        let (w, h) = g.sim.world_bounds();
        g.fx.follow([x, f(0), z], [f(300), f(180)], [w, h], 16);
        for third in [false, true] {
            g.fx.rig.restore(third, facing);
            let p = crate::view::arena::camera::project(
                g.fx.camera(),
                g.fx.view_rect,
                [ctr(c), f(if third { 22 } else { 12 }), ctr(r)],
            )
            .unwrap();
            let down = TouchSample {
                phase: TouchPhase::Down,
                id: 2,
                x: p.x,
                y: p.y,
            };
            for dx in [36, 0] {
                g.sim.focus = None;
                apply_sample(&mut g, down, 100);
                apply_sample(
                    &mut g,
                    TouchSample {
                        phase: TouchPhase::Up,
                        x: p.x + f(dx),
                        ..down
                    },
                    165,
                );
                assert_eq!(
                    g.sim.focus.map(|m| m.target),
                    (dx == 0).then_some(Target::Gate(c, r)),
                    "3D={third} at {p:?}"
                );
                assert!(!g.sim.tower.vault_unlocked);
                assert!(g.sim.tower.vault_lockdown_timer.is_zero());
            }
        }
    }

    #[test]
    fn skip_taps_do_not_steer_and_cutscenes_still_accept_releases() {
        use crate::data::EnemyId;
        use crate::model::Cine;
        let mut game = test_game();
        let down = TouchSample {
            phase: TouchPhase::Down,
            id: 1,
            x: Fixed::from_int(220),
            y: Fixed::from_int(400),
        };
        let boss = EnemyId::Butcher;
        game.cine = Cine::BossIntro { boss, major: true };
        game.cine_ms = 0;
        game.cine_len_ms = 1000;
        assert!(apply_sample(&mut game, down, 100));
        assert!(game.cine_ms > 0);
        assert!(!game.input.stick.active);
        game.cine = Cine::PhaseBeat { boss, phase: 2 };
        assert!(apply_sample(&mut game, down, 200));
        assert!(game.input.stick.active);
        game.cine = Cine::BossDeath { boss };
        assert!(apply_sample(
            &mut game,
            TouchSample {
                phase: TouchPhase::Up,
                ..down
            },
            300
        ));
        assert!(!game.input.stick.active);
        assert!(apply_sample(&mut game, down, 400));
        assert!(!game.input.stick.active);
    }

    #[test]
    fn floating_joystick_tracks_drag_and_releases_cleanly() {
        let mut game = test_game();
        let down = TouchSample {
            phase: TouchPhase::Down,
            id: 1,
            x: Fixed::from_int(220),
            y: Fixed::from_int(400),
        };
        assert!(apply_sample(&mut game, down, 100));
        assert!(game.input.stick.active);
        assert_eq!(game.input_mode, InputMode::Touch);

        // Drag up-right: screen -y becomes sim +y.
        let drag = TouchSample {
            phase: TouchPhase::Move,
            id: 1,
            x: Fixed::from_int(260),
            y: Fixed::from_int(360),
        };
        assert!(apply_sample(&mut game, drag, 116));
        let mv = game.input.move_input();
        assert!(mv.x > Fixed::ZERO && mv.y > Fixed::ZERO);

        let up = TouchSample {
            phase: TouchPhase::Up,
            id: 1,
            x: Fixed::from_int(260),
            y: Fixed::from_int(360),
        };
        assert!(apply_sample(&mut game, up, 150));
        assert!(!game.input.stick.active);
        assert_eq!(game.input.move_input().x, Fixed::ZERO);
        assert_eq!(game.input.move_input().y, Fixed::ZERO);
    }

    #[test]
    fn cutout_rejects_new_drags_and_clamps_stick_in_canvas_coordinates() {
        let mut game = test_game();
        crate::ui::safe_area::publish((1280, 720), [0, 0, 32, 80]);
        let down = TouchSample {
            phase: TouchPhase::Down,
            id: 1,
            x: Fixed::from_int(60),
            y: Fixed::from_int(400),
        };
        assert!(!apply_sample(&mut game, down, 100));
        let inside = TouchSample {
            x: Fixed::from_int(90),
            ..down
        };
        assert!(apply_sample(&mut game, inside, 110));
        assert_eq!(
            game.input.stick.origin[0],
            Fixed::from_int(80 + EDGE_MARGIN_WIDE)
        );
        assert!(apply_sample(
            &mut game,
            TouchSample {
                phase: TouchPhase::Up,
                ..down
            },
            120
        ));
        assert!(!game.input.stick.active);
        crate::ui::safe_area::publish((1280, 720), [0; 4]);
    }

    #[test]
    fn top_hud_touches_pass_through_to_buttons() {
        let mut game = test_game();
        let hud_tap = TouchSample {
            phase: TouchPhase::Down,
            id: 2,
            x: Fixed::from_int(100),
            y: Fixed::from_int(30),
        };
        assert!(!apply_sample(&mut game, hud_tap, 100));
        assert!(!game.input.stick.active);
    }

    #[test]
    fn right_half_floating_aim_stick_steers_bullets_independently_of_move_stick() {
        use crate::data::{EnemyId, WeaponId};
        use crate::sim::{AiState, RunMode};
        let mut app = App::headless(1280, 720);
        let save = crate::save::install(&mut app, None);
        let mut game = Game::new(Signal::new(Locale::ZhCn), save);
        game.set_mode(RunMode::Classic);
        game.select_weapon(WeaponId::ShortArrow);
        game.start_run();
        game.cine = crate::model::Cine::None;
        game.input.viewport = [Fixed::from_int(1280), Fixed::from_int(720)];

        let f = Fixed::from_int;
        // Put an enemy WEST of the player while we manually steer bullets EAST!
        game.sim.enemies.clear();
        let (px, py) = (game.sim.player.x, game.sim.player.y);
        game.sim.spawn_enemy(EnemyId::Tank, px - f(120), py, false);
        game.sim.enemies[0].state = AiState::Chase;
        game.sim.weapons[0].cooldown = Fixed::ZERO;
        game.sim.projectiles.clear();

        // Touch 1 on left half walks left; Touch 2 on right half aims right (+x) & slightly up (+y).
        assert!(apply_sample(
            &mut game,
            TouchSample {
                phase: TouchPhase::Down,
                id: 1,
                x: f(220),
                y: f(400)
            },
            100,
        ));
        assert!(apply_sample(
            &mut game,
            TouchSample {
                phase: TouchPhase::Move,
                id: 1,
                x: f(170),
                y: f(400)
            },
            110,
        ));
        assert!(apply_sample(
            &mut game,
            TouchSample {
                phase: TouchPhase::Down,
                id: 2,
                x: f(960),
                y: f(400)
            },
            115,
        ));
        assert!(apply_sample(
            &mut game,
            TouchSample {
                phase: TouchPhase::Move,
                id: 2,
                x: f(1010),
                y: f(385)
            },
            125,
        ));
        assert!(game.input.stick.active);
        assert!(game.input.stick.aim_active);
        assert!(game.input.move_input().x < Fixed::ZERO);
        let aim = game
            .held_aim()
            .expect("touch right stick should produce held_aim");
        assert!(aim.x > Fixed::ZERO && aim.y > Fixed::ZERO);

        // Fire one sim step: bullets MUST fly eastward along the manual aim vector, NOT backward at the west enemy!
        let aim_in = crate::sim::AimInput::Steer(aim);
        game.sim.update_weapons(crate::sim::FIXED_DT, aim_in);
        let shot = game
            .sim
            .projectiles
            .iter()
            .find(|p| p.from_player)
            .expect("twin-stick aim should free-fire along dragged vector");
        assert!(
            shot.vx > Fixed::ZERO && shot.vy > Fixed::ZERO,
            "shot should follow right-stick east-up vector, got ({}, {})",
            shot.vx,
            shot.vy
        );

        // Releasing right stick clears manual aim cleanly while keeping left move stick alive.
        assert!(apply_sample(
            &mut game,
            TouchSample {
                phase: TouchPhase::Up,
                id: 2,
                x: f(1010),
                y: f(385)
            },
            150,
        ));
        assert!(!game.input.stick.aim_active);
        assert!(game.held_aim().is_none());
        assert!(game.input.stick.active);
    }

    #[test]
    fn third_person_right_swipe_turns_camera_directly_and_aim_stick_steers_360() {
        let mut game = test_game();
        game.cine = crate::model::Cine::None;
        game.fx.rig.restore(true, Fixed::ZERO);
        let f = Fixed::from_int;

        // 1. Swiping the open right playfield produces direct 1:1 angular turn
        // without hijacking auto-aim (`held_aim()` stays `None`).
        assert!(apply_sample(
            &mut game,
            TouchSample {
                phase: TouchPhase::Down,
                id: 7,
                x: f(960),
                y: f(360)
            },
            100,
        ));
        assert!(game.input.stick.look_pointer_id == Some(7));
        assert!(game.held_aim().is_none());
        assert!(apply_sample(
            &mut game,
            TouchSample {
                phase: TouchPhase::Move,
                id: 7,
                x: f(1040),
                y: f(360)
            },
            120,
        ));
        // 80px * 0.45 deg/px = 36° direct turn in one swipe (not 2.3°/frame!).
        assert!(
            game.input.stick.look_delta_deg >= f(30),
            "expected smooth 1:1 3D camera turn, got {} deg",
            game.input.stick.look_delta_deg
        );
        assert!(
            game.held_aim().is_none(),
            "3D camera look swipe must not hijack auto-aim"
        );
        assert!(apply_sample(
            &mut game,
            TouchSample {
                phase: TouchPhase::Up,
                id: 7,
                x: f(1040),
                y: f(360)
            },
            160,
        ));
        assert!(game.input.stick.look_pointer_id.is_none());

        // 2. Touching the dedicated cyan Aim Joystick anchor in 3D gives independent
        // 360° manual aim without rotating the camera.
        let rect = controls(&game);
        let (ax, ay, _) = aim_anchor(rect, game.hud.active_artifact.is_some());
        assert!(apply_sample(
            &mut game,
            TouchSample {
                phase: TouchPhase::Down,
                id: 8,
                x: ax,
                y: ay,
            },
            200,
        ));
        assert!(game.input.stick.aim_active);
        assert!(game.input.stick.look_pointer_id.is_none());
        // Drag left-down on the 3D aim stick: steers independently in 360°.
        assert!(apply_sample(
            &mut game,
            TouchSample {
                phase: TouchPhase::Move,
                id: 8,
                x: ax - f(40),
                y: ay + f(20),
            },
            220,
        ));
        let aim = game
            .held_aim()
            .expect("3D aim joystick should produce 360° held_aim");
        assert!(aim.x < Fixed::ZERO && aim.y < Fixed::ZERO);
        assert_eq!(game.input.stick.look_delta_deg, Fixed::ZERO);
        assert!(apply_sample(
            &mut game,
            TouchSample {
                phase: TouchPhase::Up,
                id: 8,
                x: ax - f(40),
                y: ay + f(20),
            },
            260,
        ));
        assert!(!game.input.stick.aim_active);
        assert!(game.held_aim().is_none());
    }

    #[test]
    fn fixed_stick_only_claims_near_rest_anchor_and_leaves_upper_field_for_taps() {
        let mut game = test_game();
        game.cine = crate::model::Cine::None;
        let f = Fixed::from_int;
        crate::ui::safe_area::publish((390, 844), [0; 4]);
        game.input.viewport = [f(390), f(844)];
        crate::settings::apply_extended(100, false, true, false, 100, 100, true, [0; 16]);
        let rect = controls(&game);
        let (rx, ry, rr) = move_rest_anchor(rect, 100, false);

        // Tap high on the left playfield (far from fixed pad): must NOT claim move stick.
        assert!(!apply_sample(
            &mut game,
            TouchSample {
                phase: TouchPhase::Down,
                id: 10,
                x: rx,
                y: f(220),
            },
            100,
        ));
        assert!(!game.input.stick.active);

        // Touch right inside fixed pad radius: locks origin to rest anchor and outputs axis.
        assert!(apply_sample(
            &mut game,
            TouchSample {
                phase: TouchPhase::Down,
                id: 11,
                x: rx + rr,
                y: ry,
            },
            120,
        ));
        assert!(game.input.stick.active);
        assert_eq!(game.input.stick.origin, [rx, ry]);
        assert!(game.input.stick.axis[0] > Fixed::ZERO);

        // Dragging past FOLLOW_RATIO must NEVER pull the fixed stick origin.
        assert!(apply_sample(
            &mut game,
            TouchSample {
                phase: TouchPhase::Move,
                id: 11,
                x: rx + rr * 3,
                y: ry,
            },
            140,
        ));
        assert_eq!(game.input.stick.origin, [rx, ry]);

        // Restore defaults for sibling tests.
        crate::settings::apply_extended(100, false, true, false, 100, 100, false, [0; 16]);
    }

    #[test]
    fn all_five_viewports_and_touch_customizations_have_zero_region_overlap() {
        #[derive(Clone, Copy, Debug)]
        struct Box2 {
            name: &'static str,
            x0: i32,
            y0: i32,
            x1: i32,
            y1: i32,
        }
        impl Box2 {
            fn overlaps(self, other: Self) -> bool {
                self.x0 < other.x1 && self.x1 > other.x0 && self.y0 < other.y1 && self.y1 > other.y0
            }
        }

        let viewports = [
            (390u16, 844u16),
            (844, 390),
            (640, 294),
            (594, 278),
            (548, 278),
        ];
        for (vw, vh) in viewports {
            crate::ui::safe_area::publish((vw, vh), [0; 4]);
            let area = crate::ui::safe_area::current();
            let cw = area.content_width();
            let ch = area.content_height();
            let rect = mirui::types::Rect::new(
                Fixed::ZERO,
                Fixed::ZERO,
                Fixed::from_int(cw),
                Fixed::from_int(ch),
            );
            let portrait = ch > cw;
            let short_land = !portrait && ch < 340;
            let hud_top_h = if portrait {
                172
            } else if ch < 420 {
                116
            } else {
                112
            };
            let hud_top = Box2 {
                name: "hud_top",
                x0: 0,
                y0: 0,
                x1: cw,
                y1: hud_top_h,
            };
            let hud_bottom = Box2 {
                name: "hud_bottom",
                x0: 0,
                y0: ch - 52,
                x1: cw,
                y1: ch,
            };

            for left_handed in [false, true] {
                for saved_scale in [80u8, 100, 120] {
                    let eff_scale = effective_touch_scale(area, saved_scale);
                    for fixed_stick in [false, true] {
                        let _ = fixed_stick;
                        for has_prompt in [false, true] {
                            for has_active in [false, true] {
                                for has_macro in [false, true] {
                                    let mut boxes = vec![hud_top, hud_bottom];

                                    // 1. Move stick resting anchor (used by idle + fixed stick).
                                    let (mx, my, mr) =
                                        move_rest_anchor(rect, eff_scale, left_handed);
                                    let (mx, my, mr) = (mx.to_int(), my.to_int(), mr.to_int());
                                    assert!(
                                        my <= ch - 54 - mr - 6,
                                        "{vw}x{vh} scale={eff_scale} move stick below bottom clear"
                                    );
                                    boxes.push(Box2 {
                                        name: "move_stick",
                                        x0: mx - mr,
                                        y0: my - mr,
                                        x1: mx + mr,
                                        y1: my + mr,
                                    });

                                    // 2. Touch action arc.
                                    let arc =
                                        action_arc_metrics(rect, has_active, has_macro, eff_scale);
                                    let (arc_x0, arc_x1) = if left_handed {
                                        (arc.edge_pad, arc.edge_pad + arc.total_w)
                                    } else {
                                        (cw - arc.edge_pad - arc.total_w, cw - arc.edge_pad)
                                    };
                                    let arc_y1 = ch - arc.bottom;
                                    let arc_y0 = arc_y1 - arc.total_h;
                                    boxes.push(Box2 {
                                        name: "action_arc",
                                        x0: arc_x0,
                                        y0: arc_y0,
                                        x1: arc_x1,
                                        y1: arc_y1,
                                    });

                                    // 3. 3D aim stick anchor (hidden on short landscape when context prompt open).
                                    let show_aim = !(has_prompt && short_land);
                                    if show_aim {
                                        let (ax, ay, ar) = aim_anchor_for(
                                            rect,
                                            has_active,
                                            has_macro,
                                            eff_scale,
                                            left_handed,
                                        );
                                        let (ax, ay, ar) = (ax.to_int(), ay.to_int(), ar.to_int());
                                        boxes.push(Box2 {
                                            name: "aim_anchor",
                                            x0: ax - ar,
                                            y0: ay - ar,
                                            x1: ax + ar,
                                            y1: ay + ar,
                                        });
                                    }

                                    // 4. 3D 180° Quick-Turn button (visible only when context_prompt == None).
                                    if !has_prompt {
                                        let (qtw, qth, qt_bot, qt_side) = quick_turn_metrics(
                                            rect, has_active, has_macro, eff_scale,
                                        );
                                        let (qx0, qx1) = if left_handed {
                                            (qt_side, qt_side + qtw)
                                        } else {
                                            (cw - qt_side - qtw, cw - qt_side)
                                        };
                                        let qy1 = ch - qt_bot;
                                        let qy0 = qy1 - qth;
                                        boxes.push(Box2 {
                                            name: "quick_turn_180",
                                            x0: qx0,
                                            y0: qy0,
                                            x1: qx1,
                                            y1: qy1,
                                        });
                                    }

                                    // Verify all regions sit inside safe_area and have zero pairwise overlap.
                                    for b in &boxes {
                                        assert!(
                                            b.x0 >= 0 && b.y0 >= 0 && b.x1 <= cw && b.y1 <= ch,
                                            "{vw}x{vh} lh={left_handed} sc={saved_scale}->{eff_scale} prompt={has_prompt} act={has_active} mac={has_macro}: {b:?} outside safe area"
                                        );
                                    }
                                    for i in 0..boxes.len() {
                                        for j in (i + 1)..boxes.len() {
                                            assert!(
                                                !boxes[i].overlaps(boxes[j]),
                                                "{vw}x{vh} lh={left_handed} sc={saved_scale}->{eff_scale} prompt={has_prompt} act={has_active} mac={has_macro}: {} ({:?}) overlaps {} ({:?})",
                                                boxes[i].name,
                                                boxes[i],
                                                boxes[j].name,
                                                boxes[j]
                                            );
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        // Reset safe area to desktop default.
        crate::ui::safe_area::publish((1280, 720), [0; 4]);
    }

    #[test]
    fn third_person_aim_stick_keeps_own_radius_and_stable_anchor_on_down_and_move() {
        let f = Fixed::from_int;
        for (vw, vh) in [(1280u16, 720u16), (390, 844), (640, 294)] {
            crate::ui::safe_area::publish((vw, vh), [0; 4]);
            let mut game = test_game();
            game.cine = crate::model::Cine::None;
            game.hud.context_prompt = crate::model::ContextPrompt::None;
            game.fx.rig.restore(true, Fixed::ZERO);
            game.input.viewport = [f(i32::from(vw)), f(i32::from(vh))];
            let rect = controls(&game);
            let area = crate::ui::safe_area::current();
            let eff_scale = effective_touch_scale(area, crate::settings::touch_scale());
            let (ax, ay, aim_r) = aim_anchor_for(
                rect,
                game.hud.active_artifact.is_some(),
                game.hud.macro_slot.is_some(),
                eff_scale,
                false,
            );

            // Touch slightly off-center toward the right screen edge inside the hit ring:
            // must preserve `aim_r` (never balloon to the 1.5x move-stick radius) and
            // lock `aim_origin` to `[ax, ay]` with zero lateral snap.
            let down = TouchSample {
                phase: TouchPhase::Down,
                id: 21,
                x: ax + f(6),
                y: ay,
            };
            assert!(apply_sample(&mut game, down, 100));
            assert!(
                game.input.stick.aim_active,
                "{vw}x{vh}: ax={ax} ay={ay} aim_r={aim_r} rect={rect:?} prompt={:?} stick={:?}",
                game.hud.context_prompt, game.input.stick
            );
            assert_eq!(game.input.stick.aim_radius, aim_r);
            assert_eq!(game.input.stick.aim_origin, [ax, ay]);
            assert_eq!(game.input.stick.aim_current, [ax, ay]);

            // Drag far past FOLLOW_RATIO: anchor stays rock-solid at `[ax, ay]`,
            // radius never inflates, and knob clamps cleanly to `aim_r`.
            let drag = TouchSample {
                phase: TouchPhase::Move,
                id: 21,
                x: ax - f(120),
                y: ay,
            };
            assert!(apply_sample(&mut game, drag, 120));
            assert_eq!(game.input.stick.aim_radius, aim_r);
            assert_eq!(game.input.stick.aim_origin, [ax, ay]);
            let knob_dist = (game.input.stick.aim_current[0] - ax).abs();
            assert!(
                (knob_dist - aim_r).abs() <= Fixed::ONE,
                "{vw}x{vh}: expected knob clamped to aim_r={aim_r}, got dist={knob_dist}"
            );
            assert!(game.input.stick.aim_axis[0] < -Fixed::HALF);

            assert!(apply_sample(
                &mut game,
                TouchSample {
                    phase: TouchPhase::Up,
                    ..drag
                },
                150
            ));
            assert!(!game.input.stick.aim_active);
        }
        crate::ui::safe_area::publish((1280, 720), [0; 4]);
    }
}
