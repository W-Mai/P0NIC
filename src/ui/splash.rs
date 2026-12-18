//! Animated `mirui` boot splash screen.
//!
//! Renders the published `mirui` dark-ground eye mark and geometric wordmark
//! natively with `mirui`'s vector path pipeline (`FillPath`, `StrokePath`,
//! `PushClip`/`PopClip`, zero per-frame heap allocation):
//!
//! 1. Shutter blades spin out with ghost trails while the crimson iris pops in.
//! 2. Blades pull back and whip 180° into lock, emitting a diamond echo.
//! 3. Iris glances up-right with its white catchlight and performs a crisp blink.
//! 4. Camera pulls back as `m i r u` rise from the baseline, the second `i`
//!    slams in with a spark burst, and the red (`see`) + blue (`ui`) dots drop.
//! 5. A brief playful second blink holds on the finished lockup before fading
//!    cleanly into the Title screen. Any key, click, tap, or gamepad press skips.

use mirui::core::i18n::Phrase;
use mirui::prelude::*;
use mirui::render::command::{DrawCommand, LineCap, LineJoin, Paint};
use mirui::render::path::Path;
use mirui::render::raster::FillRule;
use mirui::types::Transform;
use mirui::ui::IgnoreHitTest;
use mirui::ui::view::PaintCtx;
use mirui::ui::widgets::{ParagraphStyle, Text, TextAlign, TextVerticalAlign};

use crate::i18n;
use crate::model::{Game, Screen};
use crate::theme;
use crate::ui::widgets::{is_compact, line_box, pick};

/// Total splash runtime in milliseconds before advancing automatically to Title.
pub const SPLASH_DURATION_MS: u64 = 3_900;

/// Minimum elapsed time before generic keys skip (Enter/Space/Esc/Tap always skip).
pub const SPLASH_GUARD_MS: u64 = 160;

// Published `mirui` artwork at 1/10th source units, centred on the eye mark.
static LEAD: Path =
    path!("M -4.919 -14.758 L 8.855 -2.952 L -2.952 -8.855 L -7.245 -0.268 L -12.164 -0.268 Z");
static TRAIL: Path =
    path!("M 4.919 14.758 L -8.855 2.952 L 2.952 8.855 L 7.245 0.268 L 12.164 0.268 Z");
static ECHO_DIAMOND: Path =
    path!("M -4.919 -14.758 L 14.758 -4.919 L 4.919 14.758 L -14.758 4.919 Z");
// Iris circle (radius 2.3) and catchlight circle (radius 0.8), centred at origin
// so gaze translation and pupil contraction compose cleanly.
static IRIS_ORIGIN: Path = path!(
    "M 2.3 0 C 2.3 1.27 1.27 2.3 0 2.3 C -1.27 2.3 -2.3 1.27 -2.3 0 C -2.3 -1.27 -1.27 -2.3 0 -2.3 C 1.27 -2.3 2.3 -1.27 2.3 0 Z"
);
static CATCHLIGHT_ORIGIN: Path = path!(
    "M 0.8 0 C 0.8 0.442 0.442 0.8 0 0.8 C -0.442 0.8 -0.8 0.442 -0.8 0 C -0.8 -0.442 -0.442 -0.8 0 -0.8 C 0.442 -0.8 0.8 -0.442 0.8 0 Z"
);
static SPARK_ORIGIN: Path = path!(
    "M 0.5 0 C 0.5 0.276 0.276 0.5 0 0.5 C -0.276 0.5 -0.5 0.276 -0.5 0 C -0.5 -0.276 -0.276 -0.5 0 -0.5 C 0.276 -0.5 0.5 -0.276 0.5 0 Z"
);
// Wordmark letterforms (exact 1/10th source units).
static WORD_M: Path = path!(
    "M 17.7 9.3 L 17.7 0.6 C 17.7 -0.637 18.067 -1.846 18.754 -2.874 C 19.442 -3.902 20.419 -4.703 21.562 -5.176 C 22.705 -5.648 23.962 -5.771 25.175 -5.529 C 26.388 -5.287 27.502 -4.69 28.375 -3.814 C 29.248 -4.69 30.362 -5.287 31.575 -5.529 C 32.788 -5.771 34.045 -5.648 35.188 -5.176 C 36.331 -4.703 37.308 -3.902 37.996 -2.874 C 38.683 -1.846 39.05 -0.637 39.05 0.6 L 39.05 9.3 L 35.4 9.3 L 35.4 0.6 C 35.4 0.051 35.226 -0.484 34.903 -0.928 C 34.581 -1.372 34.126 -1.703 33.603 -1.873 C 33.081 -2.042 32.519 -2.042 31.997 -1.873 C 31.474 -1.703 31.019 -1.372 30.697 -0.928 C 30.374 -0.484 30.2 0.051 30.2 0.6 L 30.2 7.475 L 26.55 9.3 L 26.55 0.6 C 26.55 0.051 26.376 -0.484 26.053 -0.928 C 25.731 -1.372 25.276 -1.703 24.753 -1.873 C 24.231 -2.042 23.669 -2.042 23.147 -1.873 C 22.624 -1.703 22.169 -1.372 21.847 -0.928 C 21.524 -0.484 21.35 0.051 21.35 0.6 L 21.35 7.475 Z"
);
static WORD_I1: Path = path!("M 41.85 -5.4 L 45.5 -5.4 L 45.5 9.3 L 41.85 9.3 Z");
static WORD_R: Path = path!(
    "M 48.3 9.3 L 48.3 0.6 C 48.3 -0.497 48.589 -1.575 49.137 -2.525 C 49.686 -3.475 50.475 -4.264 51.425 -4.813 C 52.375 -5.361 53.453 -5.65 54.55 -5.65 L 54.55 -2 C 54.094 -2 53.645 -1.88 53.25 -1.652 C 52.855 -1.423 52.527 -1.095 52.298 -0.7 C 52.07 -0.305 51.95 0.144 51.95 0.6 L 51.95 7.475 L 48.3 9.3 Z"
);
static WORD_U: Path = path!(
    "M 56.35 -5.4 L 60 -5.4 L 60 3.3 C 60 3.849 60.174 4.384 60.497 4.828 C 60.819 5.272 61.274 5.603 61.797 5.773 C 62.319 5.942 62.881 5.942 63.403 5.773 C 63.926 5.603 64.381 5.272 64.703 4.828 C 65.026 4.384 65.2 3.849 65.2 3.3 L 65.2 -5.4 L 68.85 -7.225 L 68.85 3.3 C 68.85 4.62 68.432 5.906 67.656 6.974 C 66.881 8.041 65.786 8.836 64.531 9.244 C 63.276 9.652 61.924 9.652 60.669 9.244 C 59.414 8.836 58.319 8.041 57.544 6.974 C 56.768 5.906 56.35 4.62 56.35 3.3 Z"
);
static WORD_I2: Path = path!("M 71.55 -5.4 L 75.2 -5.4 L 75.2 9.3 L 71.55 9.3 Z");
static DOT_ORIGIN: Path = path!(
    "M 2.3 0 C 2.3 1.27 1.27 2.3 0 2.3 C -1.27 2.3 -2.3 1.27 -2.3 0 C -2.3 -1.27 -1.27 -2.3 0 -2.3 C 1.27 -2.3 2.3 -1.27 2.3 0 Z"
);

const LOGO_WIDTH: f32 = 87.84;
const LOGO_HEIGHT: f32 = 30.0;
const LOGO_CENTRE_X: f32 = 31.76;
const GAZE_X: f32 = 2.326;
const GAZE_Y: f32 = -1.163;
const CATCH_X: f32 = 0.462;
const CATCH_Y: f32 = -0.926;

const BG_DARK: Color = Color::rgb(17, 18, 22);
const INK: Color = Color::rgb(238, 240, 244);
const SEE: Color = Color::rgb(229, 83, 59);
const UI_BLUE: Color = Color::rgb(111, 130, 255);
const WHITE: Color = Color::rgb(255, 255, 255);

const CAPTION_STYLE: StylePreset<Text> = style! {
    font_size: FontSize::pixels(theme::TEXT_CAPTION),
    text_color: ColorToken::OnSurfaceVariant,
    paragraph: ParagraphStyle::new()
        .with_align(TextAlign::Center)
        .with_vertical_align(TextVerticalAlign::Center),
};

const SKIP_STYLE: StylePreset<Text> = style! {
    font_size: FontSize::pixels(theme::TEXT_CAPTION),
    text_color: ColorToken::OnSurfaceVariant,
    paragraph: ParagraphStyle::new()
        .with_align(TextAlign::End)
        .with_vertical_align(TextVerticalAlign::Center),
};

/// Deterministic slam-burst sparks emitted when the second `i` locks in.
/// `(angle_deg, speed_units, radius_scale, color_kind)` where `0=ink, 1=see, 2=ui`.
const SLAM_SPARKS: [(f32, f32, f32, u8); 12] = [
    (150.0, 9.2, 0.95, 2),
    (168.0, 12.6, 0.82, 0),
    (184.0, 10.8, 1.05, 1),
    (198.0, 13.4, 0.78, 2),
    (212.0, 8.8, 0.90, 0),
    (138.0, 7.4, 0.72, 1),
    (226.0, 7.8, 0.76, 2),
    (160.0, 6.2, 0.68, 0),
    (190.0, 14.5, 0.64, 2),
    (204.0, 6.8, 0.84, 1),
    (174.0, 8.2, 0.74, 0),
    (146.0, 11.2, 0.66, 2),
];

/// Custom canvas widget that paints the animated `mirui` splash stage.
#[component]
pub struct SplashStage {
    pub game: model!(Game),
}

#[inline]
fn prog(t: f32, t0: f32, t1: f32) -> f32 {
    if t1 <= t0 {
        return if t >= t1 { 1.0 } else { 0.0 };
    }
    ((t - t0) / (t1 - t0)).clamp(0.0, 1.0)
}

#[inline]
fn ease_out_quint(x: f32) -> f32 {
    let inv = 1.0 - x;
    1.0 - inv * inv * inv * inv * inv
}

#[inline]
fn ease_in_out(x: f32) -> f32 {
    if x < 0.5 {
        4.0 * x * x * x
    } else {
        let p = -2.0 * x + 2.0;
        1.0 - p * p * p * 0.5
    }
}

#[inline]
fn ease_out_back(x: f32) -> f32 {
    const C1: f32 = 1.701_58;
    const C3: f32 = C1 + 1.0;
    let d = x - 1.0;
    1.0 + C3 * d * d * d + C1 * d * d
}

#[inline]
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Smooth vertical eyelid squeeze (`1.0` open -> `0.07` shut -> `1.0` open)
/// over `[t0, t1]`.
fn blink_factor(t: f32, t0: f32, t1: f32) -> f32 {
    if t <= t0 || t >= t1 {
        return 1.0;
    }
    let u = (t - t0) / (t1 - t0);
    // Close quickly (first 42%), pop open smoothly (remaining 58%).
    let shut = if u < 0.42 {
        ease_in_out(u / 0.42)
    } else {
        1.0 - ease_out_quint((u - 0.42) / 0.58)
    };
    lerp(1.0, 0.07, shut)
}

/// Evaluate blade `(rotation_deg, scale)` at elapsed time `q` (used for both
/// the primary blades and their delayed motion-blur ghost trails).
fn blade_pose(q: f32) -> (f32, f32) {
    if q <= 0.08 {
        return (-270.0, 0.0);
    }
    // 1. Spin out from center: 0.08s .. 0.72s
    let a = prog(q, 0.08, 0.72);
    let mut rot = -270.0 * (1.0 - ease_out_quint(a));
    let mut sc = ease_out_back(a).max(0.0);

    // 2. Shutter pull-back & 180° lock spin: 0.78s .. 1.36s
    if q > 0.78 {
        let lk = prog(q, 0.78, 1.36);
        let sp = if lk < 0.16 {
            -14.0 * ease_in_out(lk / 0.16)
        } else {
            -14.0 + 194.0 * ease_in_out((lk - 0.16) / 0.84)
        };
        let sq = if lk < 0.16 {
            lerp(1.0, 0.94, lk / 0.16)
        } else if lk < 0.55 {
            lerp(0.94, 0.84, (lk - 0.16) / 0.39)
        } else {
            lerp(0.84, 1.0, ease_out_back((lk - 0.55) / 0.45))
        };
        rot += sp;
        sc *= sq;
    }
    (rot, sc)
}

fn fill_path(paint: &mut PaintCtx<'_>, path: &Path, transform: Transform, color: Color, opa: u8) {
    if opa == 0 {
        return;
    }
    paint.draw(&DrawCommand::FillPath {
        path,
        transform,
        paint: &Paint::Color(color.into()),
        opa,
        fill_rule: FillRule::NonZero,
    });
}

#[view(component = SplashStage, name = "SplashStage", priority = 60)]
pub fn paint_splash_stage(
    stage: component!(),
    game: model!(component.game, watch(revision)),
    paint: paint!(),
) {
    let _ = stage;
    let rect = paint.rect();
    let base_tx = paint.transform();
    let elapsed_ms = game.clock_ms.saturating_sub(game.screen_ms);
    let t = (elapsed_ms as f32 / 1000.0).clamp(0.0, SPLASH_DURATION_MS as f32 / 1000.0);

    // 1. Solid dark brand backdrop (#111216).
    paint.draw(&DrawCommand::Fill {
        area: rect,
        transform: base_tx,
        quad: None,
        color: BG_DARK,
        radius: Fixed::ZERO,
        opa: 255,
    });

    // Subtle atmospheric brand radial glow (6 soft wide rings — zero harsh banding).
    let cx = rect.x + rect.w / 2;
    let cy = rect.y + rect.h / 2 - rect.h * Fixed::from_ratio(3, 100);
    let aura_in = ease_in_out(prog(t, 0.20, 1.40));
    let aura_out = 1.0 - ease_in_out(prog(t, 3.35, 3.88));
    let aura = aura_in * aura_out;
    if aura > 0.01 {
        let base_r = rect.w.min(rect.h) * Fixed::from_ratio(46, 100);
        for (mul, ox_pct, col, max_a) in [
            (150i32, -8i32, Color::rgb(229, 83, 59), 4.0f32),
            (118, -8, Color::rgb(229, 83, 59), 5.0),
            (88, -6, Color::rgb(229, 83, 59), 6.0),
            (142, 10, Color::rgb(111, 130, 255), 4.0),
            (108, 10, Color::rgb(111, 130, 255), 5.0),
            (78, 8, Color::rgb(111, 130, 255), 5.0),
        ] {
            let r = base_r * Fixed::from_ratio(mul, 100);
            let ox = rect.w * Fixed::from_ratio(ox_pct, 100);
            let a = (max_a * aura).round().clamp(0.0, 255.0) as u8;
            if a > 0 {
                paint.draw(&DrawCommand::Fill {
                    area: Rect::new(cx + ox - r, cy - r, r * 2, r * 2),
                    transform: base_tx,
                    quad: None,
                    color: Color::rgba(col.r, col.g, col.b, a),
                    radius: r,
                    opa: 255,
                });
            }
        }
    }

    // 2. Camera framing: close on eye mark, then pull back smoothly as the wordmark rises.
    let base_scale = (rect.w.to_f32() * 0.56 / LOGO_WIDTH)
        .min(rect.h.to_f32() * 0.27 / LOGO_HEIGHT)
        .max(1.2);
    let pull = ease_in_out(prog(t, 1.68, 2.28));
    let cam_focus_x = lerp(0.0, LOGO_CENTRE_X, pull);
    let cam_zoom = lerp(1.58, 1.0, pull);
    let scale = base_scale * cam_zoom;

    let world_tx = base_tx
        .compose(&Transform::translate(cx, cy))
        .compose(&Transform::scale(
            Fixed::from_f32(scale),
            Fixed::from_f32(scale),
        ))
        .compose(&Transform::translate(
            Fixed::from_f32(-cam_focus_x),
            Fixed::ZERO,
        ));

    // Combined playful eye blink (first blink right after glance, second subtle blink on lockup).
    let blink_sy = blink_factor(t, 1.48, 1.74) * blink_factor(t, 2.94, 3.16);
    let eye_blink_tx = world_tx.compose(&Transform::scale(Fixed::ONE, Fixed::from_f32(blink_sy)));

    // 3. Expanding square/diamond echo ring when the 180° shutter spin lands.
    let echo_p = prog(t, 1.26, 1.74);
    if echo_p > 0.0 && echo_p < 1.0 {
        let echo_sc = lerp(1.0, 2.05, ease_out_quint(echo_p));
        let echo_opa = ((1.0 - echo_p) * 155.0).round().clamp(0.0, 255.0) as u8;
        if echo_opa > 0 {
            let echo_tx = world_tx.compose(&Transform::scale(
                Fixed::from_f32(echo_sc),
                Fixed::from_f32(echo_sc),
            ));
            paint.draw(&DrawCommand::StrokePath {
                path: &ECHO_DIAMOND,
                transform: echo_tx,
                paint: &Paint::Color(INK.into()),
                width: Fixed::from_f32(0.42),
                opa: echo_opa,
                line_cap: LineCap::Round,
                line_join: LineJoin::Miter,
                miter_limit: Fixed::from_int(4),
                dash: &[],
            });
        }
    }

    // 4. Eye shutter blades (two delayed ghost trails + primary crisp white blades).
    for (lag_s, opa) in [(0.056f32, 36u8), (0.028f32, 78u8), (0.0f32, 255u8)] {
        let (rot, sc) = blade_pose(t - lag_s);
        if sc <= 0.005 {
            continue;
        }
        let b_tx = eye_blink_tx
            .compose(&Transform::rotate_deg(Fixed::from_f32(rot)))
            .compose(&Transform::scale(Fixed::from_f32(sc), Fixed::from_f32(sc)));
        fill_path(paint, &LEAD, b_tx, INK, opa);
        fill_path(paint, &TRAIL, b_tx, INK, opa);
    }

    // 5. Crimson iris + white catchlight (pop -> shutter contraction -> glance up-right + blink).
    let iris_pop = ease_out_back(prog(t, 0.28, 0.60)).max(0.0);
    if iris_pop > 0.005 {
        let pz_p = prog(t, 0.78, 1.38);
        let pupil_sq = if pz_p <= 0.14 || pz_p >= 1.0 {
            1.0
        } else if pz_p < 0.55 {
            lerp(1.0, 0.74, ease_in_out((pz_p - 0.14) / 0.41))
        } else {
            lerp(0.74, 1.0, ease_out_back((pz_p - 0.55) / 0.45))
        };
        let glance = ease_out_back(prog(t, 1.32, 1.62));
        let gx = GAZE_X * glance;
        let gy = GAZE_Y * glance;
        let iris_sc = iris_pop * pupil_sq;
        let iris_tx = eye_blink_tx
            .compose(&Transform::translate(
                Fixed::from_f32(gx),
                Fixed::from_f32(gy),
            ))
            .compose(&Transform::scale(
                Fixed::from_f32(iris_sc),
                Fixed::from_f32(iris_sc),
            ));
        fill_path(paint, &IRIS_ORIGIN, iris_tx, SEE, 255);

        let catch_sc = ease_out_back(prog(t, 1.38, 1.66)).max(0.0);
        if catch_sc > 0.01 {
            let catch_tx = iris_tx
                .compose(&Transform::translate(
                    Fixed::from_f32(CATCH_X),
                    Fixed::from_f32(CATCH_Y),
                ))
                .compose(&Transform::scale(
                    Fixed::from_f32(catch_sc),
                    Fixed::from_f32(catch_sc),
                ));
            fill_path(paint, &CATCHLIGHT_ORIGIN, catch_tx, WHITE, 255);
        }
    }

    // 6. Wordmark pop-up: `m`, `i`, `r`, `u` spring cleanly upward out of the
    //    baseline (anchored scale_y + lift + crisp fade-in, zero PushClip so
    //    every mirui backend renders with zero InvalidScope), then the second
    //    `i` slams in from the right with elastic squash-and-stretch.
    if t >= 1.80 {
        let letters: [(&Path, f32, f32); 4] = [
            (&WORD_M, 28.4, 1.84),
            (&WORD_I1, 43.7, 1.92),
            (&WORD_R, 51.4, 2.00),
            (&WORD_U, 62.6, 2.08),
        ];
        for (letter, pivot_x, start_s) in letters {
            let p = prog(t, start_s, start_s + 0.36);
            if p <= 0.0 {
                continue;
            }
            let e = ease_out_back(p);
            let sy = lerp(0.08, 1.0, e.max(0.0));
            let dy = 6.5 * (1.0 - e);
            let opa = (prog(t, start_s, start_s + 0.09) * 255.0)
                .round()
                .clamp(0.0, 255.0) as u8;
            let l_tx = world_tx
                .compose(&Transform::translate(
                    Fixed::from_f32(pivot_x),
                    Fixed::from_f32(9.3 + dy),
                ))
                .compose(&Transform::scale(Fixed::ONE, Fixed::from_f32(sy)))
                .compose(&Transform::translate(
                    Fixed::from_f32(-pivot_x),
                    Fixed::from_f32(-9.3),
                ));
            fill_path(paint, letter, l_tx, INK, opa);
        }

        // Second `i` slams in from right at 2.20s -> lands at 2.36s with brief squash.
        let slam_in = prog(t, 2.20, 2.36);
        if slam_in > 0.0 {
            let dx = 28.0 * (1.0 - slam_in * slam_in);
            let after = t - 2.36;
            let squash_y = if after > 0.0 && after < 0.28 {
                1.0 - 0.16 * (core::f32::consts::PI * after / 0.28).sin() * (-after * 5.5).exp()
            } else {
                1.0
            };
            let squash_x = 1.0 / squash_y;
            let opa = (prog(t, 2.20, 2.26) * 255.0).round().clamp(0.0, 255.0) as u8;
            let i2_tx = world_tx
                .compose(&Transform::translate(Fixed::from_f32(dx), Fixed::ZERO))
                .compose(&Transform::translate(
                    Fixed::from_f32(73.375),
                    Fixed::from_f32(9.3),
                ))
                .compose(&Transform::scale(
                    Fixed::from_f32(squash_x),
                    Fixed::from_f32(squash_y),
                ))
                .compose(&Transform::translate(
                    Fixed::from_f32(-73.375),
                    Fixed::from_f32(-9.3),
                ));
            fill_path(paint, &WORD_I2, i2_tx, INK, opa);
        }
    }

    // 7. Two signature i-dots drop from above with spring overshoot (red = see, blue = ui).
    for (cx_dot, start_s, color) in [(43.675f32, 2.30f32, SEE), (73.375f32, 2.42f32, UI_BLUE)] {
        let p = prog(t, start_s, start_s + 0.34);
        if p <= 0.0 {
            continue;
        }
        let e = ease_out_back(p);
        let dy = -11.0 * (1.0 - e);
        let sc = lerp(0.45, 1.0, p.min(1.0)) * (0.95 + 0.05 * e.min(1.2));
        let opa = (prog(t, start_s, start_s + 0.08) * 255.0)
            .round()
            .clamp(0.0, 255.0) as u8;
        let d_tx = world_tx
            .compose(&Transform::translate(
                Fixed::from_f32(cx_dot),
                Fixed::from_f32(-8.8 + dy),
            ))
            .compose(&Transform::scale(Fixed::from_f32(sc), Fixed::from_f32(sc)));
        fill_path(paint, &DOT_ORIGIN, d_tx, color, opa);
    }

    // 8. Impact spark burst when the second `i` slams in (2.36s .. 2.94s).
    let spark_p = prog(t, 2.36, 2.94);
    if spark_p > 0.0 && spark_p < 1.0 {
        let travel = ease_out_quint(spark_p);
        let fade = 1.0 - spark_p;
        for &(deg, speed, r_sc, ck) in &SLAM_SPARKS {
            let rad = deg.to_radians();
            let sx = 71.2 + rad.cos() * speed * travel;
            let sy = 1.6 + rad.sin() * speed * travel;
            let sc = r_sc * lerp(1.0, 0.25, spark_p);
            let col = match ck {
                1 => SEE,
                2 => UI_BLUE,
                _ => INK,
            };
            let opa = (fade * 225.0).round().clamp(0.0, 255.0) as u8;
            let s_tx = world_tx
                .compose(&Transform::translate(
                    Fixed::from_f32(sx),
                    Fixed::from_f32(sy),
                ))
                .compose(&Transform::scale(Fixed::from_f32(sc), Fixed::from_f32(sc)));
            fill_path(paint, &SPARK_ORIGIN, s_tx, col, opa);
        }
    }

    // 9. Thin brand accent divider bar beneath the settled lockup (2.55s .. 3.45s).
    let bar_p = ease_out_quint(prog(t, 2.52, 2.96));
    if bar_p > 0.01 {
        let bar_w = Fixed::from_f32(LOGO_WIDTH * base_scale * 0.42 * bar_p);
        let bar_y = cy + Fixed::from_f32(LOGO_HEIGHT * base_scale * 0.72);
        let bar_a = (bar_p * 110.0).round().clamp(0.0, 255.0) as u8;
        paint.draw(&DrawCommand::Fill {
            area: Rect::new(cx - bar_w / 2, bar_y, bar_w, Fixed::from_int(2)),
            transform: base_tx,
            quad: None,
            color: Color::rgba(UI_BLUE.r, UI_BLUE.g, UI_BLUE.b, bar_a),
            radius: Fixed::ZERO,
            opa: 255,
        });
    }

    // 10. Smooth dark curtain fade-out into Title (3.42s .. 3.90s).
    let fade_out = ease_in_out(prog(t, 3.42, 3.88));
    if fade_out > 0.005 {
        let a = (fade_out * 255.0).round().clamp(0.0, 255.0) as u8;
        paint.draw(&DrawCommand::Fill {
            area: rect,
            transform: base_tx,
            quad: None,
            color: Color::rgba(11, 10, 18, a),
            radius: Fixed::ZERO,
            opa: 255,
        });
    }
}

const POWERED_BY: Phrase = Phrase::new("POWERED BY MIRUI", "由 MIRUI 引擎驱动");

/// Full-screen `mirui` splash overlay. Tapping anywhere skips straight to Title.
#[compose]
pub fn splash(game: model!(Game)) -> Entity {
    ui! {
        View (
            visible: ${ game.screen() == Screen::Splash },
            width: Dimension::FULL,
            height: Dimension::FULL
        ) {
            View (
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL
            ) [
                SplashStage { game: game.clone() },
                IgnoreHitTest,
            ]
            splash_labels (game.clone())
        } on Tap { game.skip_splash(); }
    }
}

#[compose]
fn splash_labels(game: model!(Game)) -> Entity {
    ui! {
        View (
            position: Position::Absolute,
            top: ${ crate::ui::safe_area::current().top },
            left: ${ crate::ui::safe_area::current().left },
            width: ${ crate::ui::safe_area::current().width() },
            height: ${ crate::ui::safe_area::current().height() },
            container: true
        ) [
            IgnoreHitTest,
        ] {
            // Subtle "POWERED BY MIRUI" subtitle below the lockup once the wordmark lands.
            Column (
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL,
                align: AlignItems::Center,
                justify: JustifyContent::FlexEnd,
                padding: @width {
                    Padding {
                        top: Dimension::px(0),
                        right: Dimension::px(16),
                        bottom: Dimension::px(pick(width, 28, 126)),
                        left: Dimension::px(16),
                    }
                },
                visible: ${
                    let elapsed = game.clock_ms().saturating_sub(game.screen_ms());
                    (2_550..3_650).contains(&elapsed)
                }
            ) [
                IgnoreHitTest,
            ] {
                Text (
                    style: CAPTION_STYLE,
                    font_size: @width { pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY) },
                    height: @width { Dimension::px(line_box(pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY))) },
                    text: ${ POWERED_BY }
                )
            }
            // Discreet bottom-right skip hint.
            Column (
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL,
                padding: Padding {
                    top: Dimension::px(0),
                    right: Dimension::px(20),
                    bottom: Dimension::px(16),
                    left: Dimension::px(0),
                },
                align: AlignItems::FlexEnd,
                justify: JustifyContent::FlexEnd,
                visible: @width { !is_compact(width) }
            ) [
                IgnoreHitTest,
            ] {
                View (visible: ${ game.clock_ms().saturating_sub(game.screen_ms()) >= 550 }) {
                    Text (
                        style: SKIP_STYLE,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text: ${
                            match game.input_mode() {
                                crate::input::InputMode::Touch => {
                                    mirui::core::i18n::Phrase::new("Tap to skip", "轻触跳过")
                                }
                                crate::input::InputMode::Gamepad => i18n::SPLASH_SKIP_PAD,
                                crate::input::InputMode::Keyboard => i18n::SPLASH_SKIP,
                            }
                        }
                    )
                }
            }
        }
    }
}
