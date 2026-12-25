//! Machined 16-bit pixel-art progress meter (`PixelBar`).
//!
//! Dedicated component painted once at `priority = 60` so every gauge across
//! HUD, Boss bar, weapon cooldowns, Codex, Achievements, Records, Route and
//! Touch HUD renders in a single pass with zero redundant base-widget fill.

use mirui::prelude::*;
use mirui::render::command::DrawCommand;
use mirui::render::font::{Font, FontManager, FontToken};
use mirui::text::{FlowPoint, GlyphId, PositionedGlyph};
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

/// Visual fill style for Concept-B [`GaugeRail`] vitals bars.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum GaugeStyle {
    #[default]
    SegmentedHp,
    Shield,
    HazardDebt,
    Xp,
}

/// Concept-B interlocking metallic pixel gauge rail (optional left jewel icon
/// socket + machined cut-corner steel bezel + cast shadow + faceted segmented HP,
/// glossy plasma Shield, animated 45° diagonal hazard Tech Debt, or slim XP fill,
/// with crisp 1px-outlined ArkPixel digits floating cleanly over full-width bars).
#[component]
pub struct GaugeRail {
    pub game: model!(crate::model::Game),
    pub kind: GaugeStyle,
    pub has_socket: bool,
}

/// Concept-B riveted corner-armored square emblem dock with smooth radial glow,
/// razor-tapered 8-point starburst crest, and bolted bottom-right level plaque.
#[component]
pub struct EmblemDock {
    pub game: model!(crate::model::Game),
}

/// Concept-B riveted corner-capped horizontal metallic capsule (top-right HUD),
/// dynamically themed to the current Tower floor, build synergy, and P0 alert state.
#[component]
pub struct GoldCapsule {
    pub game: model!(crate::model::Game),
}

/// Dynamic corporate-escape HUD ornament palette resolved from floor biome,
/// active 3-piece transformation, 6-Ring closed loop, tainted state, and alerts.
#[derive(Clone, Copy)]
struct HudChromeTheme {
    corner: Color,
    corner_hi: Color,
    corner_lo: Color,
    bevel_hi: Color,
    bevel_lo: Color,
    body: Color,
    cavity: Color,
    emblem: Color,
    emblem_hi: Color,
    emblem_lo: Color,
    closed_loop: bool,
    transformed: bool,
    glitch: bool,
    p0_alert: bool,
    high_debt: bool,
}

fn hud_chrome_theme(game: &crate::model::Game) -> HudChromeTheme {
    use crate::data::TransformTag;

    let hud = &game.hud;
    // 1. Floor biome base chassis & corporate-escape ornament palette.
    let (mut corner, mut corner_hi, mut corner_lo, bevel_hi, bevel_lo, body, cavity) =
        if !hud.tower_active {
            // Classic / Boss Rush: signature corporate badge gold on deep indigo.
            (
                Color::rgb(246, 186, 66),
                Color::rgb(255, 244, 192),
                Color::rgb(148, 92, 22),
                Color::rgb(82, 90, 132),
                Color::rgb(34, 38, 66),
                Color::rgb(24, 26, 48),
                Color::rgb(16, 18, 34),
            )
        } else {
            match hud.tower_floor {
                2 => (
                    // 2F Server / Pantry: cold cyber-teal aluminum chassis.
                    Color::rgb(72, 220, 236),
                    Color::rgb(218, 254, 255),
                    Color::rgb(26, 114, 138),
                    Color::rgb(74, 108, 126),
                    Color::rgb(30, 48, 62),
                    Color::rgb(20, 32, 46),
                    Color::rgb(13, 22, 34),
                ),
                3 => (
                    // 3F Architecture Review: executive violet-amethyst steel.
                    Color::rgb(184, 126, 255),
                    Color::rgb(242, 224, 255),
                    Color::rgb(96, 54, 158),
                    Color::rgb(96, 84, 138),
                    Color::rgb(42, 34, 68),
                    Color::rgb(28, 22, 48),
                    Color::rgb(18, 14, 34),
                ),
                4 => (
                    // 4F Executive Suite: luxury copper-amber vault chrome.
                    Color::rgb(255, 162, 72),
                    Color::rgb(255, 238, 196),
                    Color::rgb(154, 76, 22),
                    Color::rgb(112, 94, 92),
                    Color::rgb(52, 40, 44),
                    Color::rgb(34, 26, 36),
                    Color::rgb(22, 16, 24),
                ),
                5 => (
                    // 5F Nasdaq Bell Tower: stock-ticker emerald & bullion gold.
                    Color::rgb(255, 214, 78),
                    Color::rgb(255, 250, 204),
                    Color::rgb(148, 102, 20),
                    Color::rgb(76, 118, 98),
                    Color::rgb(32, 54, 46),
                    Color::rgb(20, 36, 32),
                    Color::rgb(12, 24, 22),
                ),
                6 => (
                    // 404 Void Escape: glitch cyan-magenta breakaway chrome.
                    Color::rgb(92, 244, 255),
                    Color::rgb(240, 254, 255),
                    Color::rgb(168, 42, 112),
                    Color::rgb(104, 76, 142),
                    Color::rgb(44, 28, 72),
                    Color::rgb(24, 18, 44),
                    Color::rgb(14, 10, 28),
                ),
                7 => (
                    // B2 Underground Bunker: emergency CRT acid-emerald steel.
                    Color::rgb(82, 244, 154),
                    Color::rgb(224, 255, 236),
                    Color::rgb(28, 126, 74),
                    Color::rgb(72, 116, 94),
                    Color::rgb(28, 52, 42),
                    Color::rgb(18, 34, 28),
                    Color::rgb(10, 22, 18),
                ),
                _ => (
                    // 1F Open-Plan Cubicles: signature corporate badge brass-gold.
                    Color::rgb(246, 186, 66),
                    Color::rgb(255, 244, 192),
                    Color::rgb(148, 92, 22),
                    Color::rgb(82, 90, 132),
                    Color::rgb(34, 38, 66),
                    Color::rgb(24, 26, 48),
                    Color::rgb(16, 18, 34),
                ),
            }
        };

    // 2. Active 3-Piece Equipment Transformation shifts the emblem core & accent!
    let mut emblem = corner;
    let mut emblem_hi = corner_hi;
    let mut emblem_lo = corner_lo;
    let mut transformed = false;
    let mut glitch = hud.tainted || (hud.tower_active && hud.tower_floor == 6);
    if hud.transformations != 0 {
        transformed = true;
        let pick_tag = [
            TransformTag::VoidKernel,
            TransformTag::AiCode,
            TransformTag::CrunchOverdrive,
            TransformTag::HardwareOps,
            TransformTag::SlackHeal,
            TransformTag::ElementalAlch,
            TransformTag::CapitalDebt,
            TransformTag::MemeCat,
        ]
        .into_iter()
        .find(|t| (hud.transformations & t.bit()) != 0);
        if let Some(tag) = pick_tag {
            (emblem, emblem_hi, emblem_lo) = match tag {
                TransformTag::AiCode => (
                    Color::rgb(172, 118, 255),
                    Color::rgb(228, 248, 255),
                    Color::rgb(84, 54, 168),
                ),
                TransformTag::SlackHeal => (
                    Color::rgb(96, 240, 174),
                    Color::rgb(232, 255, 242),
                    Color::rgb(34, 138, 94),
                ),
                TransformTag::HardwareOps => (
                    Color::rgb(78, 206, 255),
                    Color::rgb(232, 252, 255),
                    Color::rgb(32, 108, 164),
                ),
                TransformTag::CrunchOverdrive => (
                    Color::rgb(255, 114, 68),
                    Color::rgb(255, 240, 198),
                    Color::rgb(168, 44, 24),
                ),
                TransformTag::VoidKernel => {
                    glitch = true;
                    (
                        Color::rgb(206, 118, 255),
                        Color::rgb(246, 232, 255),
                        Color::rgb(112, 36, 164),
                    )
                }
                TransformTag::ElementalAlch => (
                    Color::rgb(78, 236, 206),
                    Color::rgb(234, 255, 248),
                    Color::rgb(28, 134, 118),
                ),
                TransformTag::CapitalDebt => (
                    Color::rgb(255, 196, 68),
                    Color::rgb(255, 248, 208),
                    Color::rgb(166, 98, 22),
                ),
                TransformTag::MemeCat => (
                    Color::rgb(255, 158, 198),
                    Color::rgb(255, 244, 222),
                    Color::rgb(168, 72, 118),
                ),
            };
        }
    }

    // 3. 6-Ring Closed Loop elevates corners to overclocked bullion gold.
    let closed_loop = hud.ring_closed_loop;
    if closed_loop {
        corner = Color::rgb(255, 214, 78);
        corner_hi = Color::rgb(255, 252, 212);
        corner_lo = Color::rgb(158, 104, 20);
    }

    // 4. P0 Combat Alert (low HP or Audit Collector countdown) or High Tech Debt!
    let p0_alert = (hud.max_hp > 0 && hud.hp * 10 < hud.max_hp * 3) || hud.collector_eta.is_some();
    let high_debt = hud.debt_pct >= 70;
    let blink = ((game.clock_ms / 240) & 1) == 0;
    if p0_alert && blink {
        corner = Color::rgb(255, 68, 98);
        corner_hi = Color::rgb(255, 216, 224);
        corner_lo = Color::rgb(148, 20, 46);
    } else if high_debt && !p0_alert {
        corner = Color::rgb(242, 74, 134);
        corner_hi = Color::rgb(255, 206, 226);
        corner_lo = Color::rgb(136, 26, 68);
    }

    HudChromeTheme {
        corner,
        corner_hi,
        corner_lo,
        bevel_hi,
        bevel_lo,
        body,
        cavity,
        emblem,
        emblem_hi,
        emblem_lo,
        closed_loop,
        transformed,
        glitch,
        p0_alert,
        high_debt,
    }
}

#[inline]
fn fill_px(
    paint: &mut mirui::ui::view::PaintCtx<'_>,
    transform: mirui::types::Transform,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    col: Color,
) {
    if w > 0 && h > 0 && col.a > 0 {
        fill(
            paint,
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
    }
}

#[inline]
fn lift_color(c: Color, delta: i16) -> Color {
    Color::rgba(
        (i16::from(c.r) + delta).clamp(0, 255) as u8,
        (i16::from(c.g) + delta).clamp(0, 255) as u8,
        (i16::from(c.b) + delta).clamp(0, 255) as u8,
        c.a,
    )
}

/// Zero-allocation stack ASCII formatter for unsigned integers.
fn push_u32(buf: &mut [u8; 16], len: &mut usize, mut n: u32) {
    let mut tmp = [0u8; 10];
    let mut k = 0;
    if n == 0 {
        tmp[0] = b'0';
        k = 1;
    } else {
        while n > 0 && k < tmp.len() {
            tmp[k] = b'0' + (n % 10) as u8;
            n /= 10;
            k += 1;
        }
    }
    while k > 0 && *len < buf.len() {
        k -= 1;
        buf[*len] = tmp[k];
        *len += 1;
    }
}

fn push_byte(buf: &mut [u8; 16], len: &mut usize, b: u8) {
    if *len < buf.len() {
        buf[*len] = b;
        *len += 1;
    }
}

fn fmt_pair_ascii(buf: &mut [u8; 16], a: i32, b: i32) -> &str {
    let mut len = 0;
    push_u32(buf, &mut len, a.max(0) as u32);
    push_byte(buf, &mut len, b'/');
    push_u32(buf, &mut len, b.max(0) as u32);
    core::str::from_utf8(&buf[..len]).unwrap_or("0/0")
}

fn fmt_pct_ascii(buf: &mut [u8; 16], pct: u8) -> &str {
    let mut len = 0;
    push_u32(buf, &mut len, u32::from(pct));
    push_byte(buf, &mut len, b'%');
    core::str::from_utf8(&buf[..len]).unwrap_or("0%")
}

fn fmt_u32_ascii(buf: &mut [u8; 16], n: u32) -> &str {
    let mut len = 0;
    push_u32(buf, &mut len, n);
    core::str::from_utf8(&buf[..len]).unwrap_or("1")
}

/// Measure ASCII glyphs into a stack buffer with zero heap allocations.
fn shape_ascii_glyphs(font: &Font, text: &str) -> ([PositionedGlyph; 16], usize, i32) {
    let mut glyphs = [PositionedGlyph::new(GlyphId::new(0), FlowPoint { x: 0, y: 0 }); 16];
    let mut count = 0;
    let mut width = Fixed::ZERO;
    for ch in text.chars() {
        let Some(id) = font.map_char(ch) else {
            continue;
        };
        if count == glyphs.len() {
            break;
        }
        let advance = font.glyph_advance(id, font.size).unwrap_or(Fixed::ZERO);
        glyphs[count] = PositionedGlyph::new(
            id,
            FlowPoint {
                x: width.to_bits(),
                y: 0,
            },
        );
        count += 1;
        width += advance;
    }
    (glyphs, count, width.round().to_int())
}

/// Crisp 16-bit pixel-art text with 8-direction 1px dark obsidian outline +
/// 1px bottom drop pixel so digits float legibly right over vivid gauge fills.
#[allow(clippy::too_many_arguments)]
fn draw_outlined_glyphs(
    paint: &mut mirui::ui::view::PaintCtx<'_>,
    transform: mirui::types::Transform,
    font: &Font,
    glyphs: &[PositionedGlyph],
    x: i32,
    y: i32,
    color: Color,
) {
    if glyphs.is_empty() {
        return;
    }
    let drop = Color::rgba(5, 6, 14, 215);
    let outline = Color::rgba(7, 8, 16, 250);
    // Extra 1px cast shadow below baseline for crisp 16-bit floating depth.
    for (dx, dy) in [(0, 2), (1, 2)] {
        paint.draw(&DrawCommand::GlyphRun {
            pos: Point::new(Fixed::from_int(x + dx), Fixed::from_int(y + dy)),
            transform,
            glyphs,
            font,
            color: drop,
            opa: 255,
        });
    }
    // Full 8-neighbor 1px dark obsidian pixel outline.
    for (dx, dy) in [
        (-1, -1),
        (0, -1),
        (1, -1),
        (-1, 0),
        (1, 0),
        (-1, 1),
        (0, 1),
        (1, 1),
    ] {
        paint.draw(&DrawCommand::GlyphRun {
            pos: Point::new(Fixed::from_int(x + dx), Fixed::from_int(y + dy)),
            transform,
            glyphs,
            font,
            color: outline,
            opa: 255,
        });
    }
    paint.draw(&DrawCommand::GlyphRun {
        pos: Point::new(Fixed::from_int(x), Fixed::from_int(y)),
        transform,
        glyphs,
        font,
        color,
        opa: 255,
    });
}

/// Concept-B machined 1px cut-corner octagonal hardware chassis with 2px cast
/// ground shadow, 3-step metallic steel bevel, and two-tone brushed plate body.
#[allow(clippy::too_many_arguments)]
fn draw_cut_frame(
    paint: &mut mirui::ui::view::PaintCtx<'_>,
    transform: mirui::types::Transform,
    rx: i32,
    ry: i32,
    rw: i32,
    rh: i32,
    th: &HudChromeTheme,
    with_bevel: bool,
) {
    // 1. Cast ground drop shadow underneath and slightly right of the hardware plate.
    fill_px(
        paint,
        transform,
        rx + 2,
        ry + rh,
        (rw - 2).max(1),
        1,
        Color::rgba(4, 5, 12, 168),
    );
    fill_px(
        paint,
        transform,
        rx + 3,
        ry + rh + 1,
        (rw - 4).max(1),
        1,
        Color::rgba(4, 5, 12, 92),
    );
    fill_px(
        paint,
        transform,
        rx + rw,
        ry + 2,
        1,
        (rh - 2).max(1),
        Color::rgba(4, 5, 12, 118),
    );

    // 2. 1px cut-corner octagonal obsidian outer shell (two overlapping rects clip the 4 corners).
    let shell = Color::rgba(8, 9, 18, 248);
    fill_px(paint, transform, rx + 1, ry, rw - 2, rh, shell);
    fill_px(paint, transform, rx, ry + 1, rw, rh - 2, shell);

    if !with_bevel || rw < 6 || rh < 6 {
        return;
    }

    // 3. Machined metallic bevel rim (inset 1px): lit top/left + specular corner + cool shaded bottom/right.
    let rim_hi = lift_color(th.bevel_hi, 14);
    let rim_spec = lift_color(th.bevel_hi, 42);
    fill_px(paint, transform, rx + 2, ry + 1, rw - 4, 1, rim_hi);
    fill_px(paint, transform, rx + 1, ry + 2, 1, rh - 4, rim_hi);
    fill_px(paint, transform, rx + 1, ry + 1, 1, 1, rim_spec);
    fill_px(
        paint,
        transform,
        rx + 2,
        ry + rh - 2,
        rw - 4,
        1,
        th.bevel_lo,
    );
    fill_px(
        paint,
        transform,
        rx + rw - 2,
        ry + 2,
        1,
        rh - 4,
        th.bevel_lo,
    );
    fill_px(paint, transform, rx + rw - 2, ry + 1, 1, 1, th.bevel_hi);
    fill_px(paint, transform, rx + 1, ry + rh - 2, 1, 1, th.bevel_lo);
    fill_px(
        paint,
        transform,
        rx + rw - 2,
        ry + rh - 2,
        1,
        1,
        lift_color(th.bevel_lo, -10),
    );

    // 4. Two-tone brushed metallic plate body (inset 2px).
    let bw = (rw - 4).max(1);
    let bh = (rh - 4).max(1);
    let upper_h = (bh / 2).max(1);
    fill_px(
        paint,
        transform,
        rx + 2,
        ry + 2,
        bw,
        upper_h,
        lift_color(th.body, 7),
    );
    fill_px(
        paint,
        transform,
        rx + 2,
        ry + 2 + upper_h,
        bw,
        bh - upper_h,
        th.body,
    );
}

/// Chunky solid triangular riveted brass/floor-themed corner armor plates
/// bolted onto `EmblemDock` (matching Concept B's corner gussets).
#[allow(clippy::too_many_arguments)]
fn draw_corner_armor_triangles(
    paint: &mut mirui::ui::view::PaintCtx<'_>,
    transform: mirui::types::Transform,
    rx: i32,
    ry: i32,
    rw: i32,
    rh: i32,
    sz: i32,
    th: &HudChromeTheme,
    skip_br: bool,
) {
    let ink = Color::rgba(8, 9, 18, 248);
    let s = sz.max(6);
    // Draw one corner triangle by reflecting offsets `(ox, oy)` from corner `(cx, cy)`.
    let draw_corner = |p: &mut mirui::ui::view::PaintCtx<'_>, flip_x: bool, flip_y: bool| {
        for row in 0..=s {
            let span = s - row;
            for col in 0..=span {
                // Keep the 1px cut outer silhouette corner clean.
                if row == 0 && col == 0 {
                    continue;
                }
                let x = if flip_x { rx + rw - 1 - col } else { rx + col };
                let y = if flip_y { ry + rh - 1 - row } else { ry + row };
                let on_outer = row == 0 || col == 0;
                let on_hyp = row + col == s;
                let c = if on_outer || on_hyp {
                    ink
                } else if row + col == s - 1 {
                    // Inner bronze bevel shadow along diagonal hypotenuse.
                    th.corner_lo
                } else if row == 1 || col == 1 {
                    // Sunlit top/left machined brass rim.
                    if flip_y && (row == 1 || (flip_x && col == 1)) {
                        th.corner_lo
                    } else {
                        th.corner_hi
                    }
                } else if (row == 3 && col == 3) || (row == 2 && col == 2 && s <= 8) {
                    // Dark rivet stud shadow dot.
                    ink
                } else if (row == 2 && col == 2 && s > 8) || (row == 2 && col == 3 && s > 8) {
                    th.corner_hi
                } else {
                    th.corner
                };
                fill_px(p, transform, x, y, 1, 1, c);
            }
        }
    };
    draw_corner(paint, false, false);
    draw_corner(paint, true, false);
    draw_corner(paint, false, true);
    if !skip_br {
        draw_corner(paint, true, true);
    }
}

/// Chunky 2px-face machined wrap-around riveted corner caps for `GoldCapsule`.
#[allow(clippy::too_many_arguments)]
fn draw_capsule_corner_caps(
    paint: &mut mirui::ui::view::PaintCtx<'_>,
    transform: mirui::types::Transform,
    rx: i32,
    ry: i32,
    rw: i32,
    rh: i32,
    arm: i32,
    th: &HudChromeTheme,
) {
    let ink = Color::rgba(8, 9, 18, 248);
    let a = arm.max(6);
    let draw_cap = |p: &mut mirui::ui::view::PaintCtx<'_>, flip_x: bool, flip_y: bool| {
        for row in 0..=a {
            for col in 0..=a {
                // Chunky wrap-around cap: 1px outer ink + 2px solid gold face + 1px inner ink seam.
                let in_arm = row <= 3 || col <= 3;
                if !in_arm || (row == 0 && col == 0) {
                    continue;
                }
                let x = if flip_x { rx + rw - 1 - col } else { rx + col };
                let y = if flip_y { ry + rh - 1 - row } else { ry + row };
                let on_outer = row == 0 || col == 0 || row == a || col == a;
                let on_inner_seam = (row == 3 && col >= 3) || (col == 3 && row >= 3);
                let c = if on_outer || on_inner_seam {
                    ink
                } else if row == 2 && col == 2 {
                    // Recessed dark rivet pinhole in the corner plate elbow.
                    ink
                } else if row == 1 && col == 1 {
                    // Gleaming specular highlight on the corner bevel chamfer.
                    th.corner_hi
                } else if (row == 1 && !flip_y) || (col == 1 && !flip_x) {
                    th.corner_hi
                } else if (row == 2 && flip_y) || (col == 2 && flip_x) {
                    th.corner_lo
                } else {
                    th.corner
                };
                fill_px(p, transform, x, y, 1, 1, c);
            }
        }
    };
    draw_cap(paint, false, false);
    draw_cap(paint, true, false);
    draw_cap(paint, false, true);
    draw_cap(paint, true, true);
}

#[view(component = EmblemDock, name = "EmblemDock", priority = 55)]
pub fn paint_emblem_dock(
    _dock: component!(),
    game: model!(component.game, watch(clock_ms, revision)),
    fonts: res!(FontManager),
    paint: paint!(),
) {
    let rect = paint.rect();
    let rx = rect.x.round().to_int();
    let ry = rect.y.round().to_int();
    let rw = rect.w.round().to_int();
    let rh = rect.h.round().to_int();
    if rw < 16 || rh < 16 {
        return;
    }
    let th = hud_chrome_theme(game);
    let transform = paint.transform();

    // 1. Cut-corner octagonal corporate-escape badge chassis + 2px ground drop shadow.
    draw_cut_frame(&mut *paint, transform, rx, ry, rw, rh, &th, true);

    // 2. Deeply carved inner badge well (1px dark groove + recessed dark cavity + subtle lower lip).
    let pad = if rw >= 44 { 4 } else { 3 };
    let wx = rx + pad;
    let wy = ry + pad;
    let ww = (rw - pad * 2).max(6);
    let wh = (rh - pad * 2).max(6);
    fill_px(
        &mut *paint,
        transform,
        wx - 1,
        wy - 1,
        ww + 2,
        wh + 2,
        Color::rgba(7, 8, 16, 235),
    );
    fill_px(&mut *paint, transform, wx, wy, ww, wh, th.cavity);
    // Inner recessed top shadow & bottom subtle metallic bounce.
    fill_px(
        &mut *paint,
        transform,
        wx,
        wy,
        ww,
        2,
        Color::rgba(0, 0, 0, 118),
    );
    fill_px(
        &mut *paint,
        transform,
        wx,
        wy + wh - 1,
        ww,
        1,
        Color::rgba(192, 206, 255, 28),
    );

    // Subtle corporate ID-card lanyard clip slot at top-center (`#070812` + bottom metallic catch-light).
    let slot_w = (rw / 3).clamp(8, 14);
    let slot_x = rx + (rw - slot_w) / 2;
    fill_px(
        &mut *paint,
        transform,
        slot_x,
        ry + 2,
        slot_w,
        2,
        Color::rgba(7, 8, 16, 235),
    );
    fill_px(
        &mut *paint,
        transform,
        slot_x + 1,
        ry + 4,
        (slot_w - 2).max(1),
        1,
        Color::rgba(208, 220, 255, 42),
    );

    // Ultra-subtle CRT scanlines inside the recessed emblem cavity.
    let mut sy = wy + 2;
    while sy < wy + wh - 1 {
        fill_px(
            &mut *paint,
            transform,
            wx,
            sy,
            ww,
            1,
            Color::rgba(200, 214, 255, 8),
        );
        sy += 3;
    }

    // 3. Smooth diamond-circular pixel radial aura (zero boxy square edges!).
    let cx = rx + rw / 2;
    let cy = ry + rh / 2;
    let phase = ((game.clock_ms / 48) % 60) as i32;
    let breath = 30 - (phase - 30).abs();
    let max_r = (ww.min(wh) * 44 / 100).max(7);
    let outer_a = (20 + (breath * 16) / 30) as u8;
    let mid_a = (38 + (breath * 26) / 30) as u8;
    let core_a = (72 + (breath * 36) / 30) as u8;
    for dy in -max_r..=max_r {
        let ay = dy.abs();
        // Outer soft radial disc
        let r2 = max_r * max_r - ay * ay;
        if r2 > 0 {
            let mut dx = 0;
            while (dx + 1) * (dx + 1) <= r2 {
                dx += 1;
            }
            let x0 = (cx - dx).max(wx);
            let x1 = (cx + dx + 1).min(wx + ww);
            if cy + dy >= wy && cy + dy < wy + wh {
                fill_px(
                    &mut *paint,
                    transform,
                    x0,
                    cy + dy,
                    x1 - x0,
                    1,
                    Color::rgba(th.emblem.r, th.emblem.g, th.emblem.b, outer_a),
                );
            }
        }
        // Mid warm diamond-starburst glow
        let mid_r = max_r * 70 / 100;
        let span_m = mid_r - ay;
        if span_m >= 0 && cy + dy >= wy && cy + dy < wy + wh {
            let x0 = (cx - span_m).max(wx);
            let x1 = (cx + span_m + 1).min(wx + ww);
            fill_px(
                &mut *paint,
                transform,
                x0,
                cy + dy,
                x1 - x0,
                1,
                Color::rgba(th.emblem.r, th.emblem.g, th.emblem.b, mid_a),
            );
        }
        // Inner blazing diamond halo
        let core_r = max_r * 38 / 100;
        let span_c = core_r - ay;
        if span_c >= 0 && cy + dy >= wy && cy + dy < wy + wh {
            let x0 = (cx - span_c).max(wx);
            let x1 = (cx + span_c + 1).min(wx + ww);
            fill_px(
                &mut *paint,
                transform,
                x0,
                cy + dy,
                x1 - x0,
                1,
                Color::rgba(th.emblem_hi.r, th.emblem_hi.g, th.emblem_hi.b, core_a),
            );
        }
    }

    // 4. When 6-Ring Closed Loop is powered, draw an illuminated 6-node pixel circuit halo!
    if th.closed_loop {
        let r = (ww.min(wh) * 41 / 100).max(9);
        let ring_col = Color::rgba(255, 214, 78, 165);
        let node_col = Color::rgb(255, 252, 218);
        fill_px(
            &mut *paint,
            transform,
            cx - r + 3,
            cy - r,
            (r - 3) * 2,
            1,
            ring_col,
        );
        fill_px(
            &mut *paint,
            transform,
            cx - r + 3,
            cy + r,
            (r - 3) * 2,
            1,
            ring_col,
        );
        fill_px(
            &mut *paint,
            transform,
            cx - r,
            cy - r + 3,
            1,
            (r - 3) * 2,
            ring_col,
        );
        fill_px(
            &mut *paint,
            transform,
            cx + r,
            cy - r + 3,
            1,
            (r - 3) * 2,
            ring_col,
        );
        for (nx, ny) in [
            (cx - r / 2, cy - r),
            (cx + r / 2, cy - r),
            (cx + r, cy),
            (cx + r / 2, cy + r),
            (cx - r / 2, cy + r),
            (cx - r, cy),
        ] {
            fill_px(
                &mut *paint,
                transform,
                nx - 1,
                ny - 1,
                2,
                2,
                Color::rgba(10, 10, 20, 220),
            );
            fill_px(&mut *paint, transform, nx, ny, 1, 1, node_col);
        }
    }

    // 5. Sculpted razor-tapered 8-point starburst crest with 1px drop silhouette.
    let ray = (ww.min(wh) * 38 / 100).max(8);
    let diag = (ray * 46 / 100).max(3);
    let star_shadow = Color::rgba(6, 7, 16, 175);
    // Drop shadow behind star (+1, +1) for relief depth.
    for step in 0..=ray {
        let half = if step < ray / 4 {
            2
        } else if step < ray * 3 / 5 {
            1
        } else {
            0
        };
        fill_px(
            &mut *paint,
            transform,
            cx + 1 - half,
            cy + 1 - step,
            half * 2 + 1,
            1,
            star_shadow,
        );
        fill_px(
            &mut *paint,
            transform,
            cx + 1 - half,
            cy + 1 + step,
            half * 2 + 1,
            1,
            star_shadow,
        );
        fill_px(
            &mut *paint,
            transform,
            cx + 1 - step,
            cy + 1 - half,
            1,
            half * 2 + 1,
            star_shadow,
        );
        fill_px(
            &mut *paint,
            transform,
            cx + 1 + step,
            cy + 1 - half,
            1,
            half * 2 + 1,
            star_shadow,
        );
    }
    // 4 crisp 45° diagonal flares tapering to 1px tips.
    for d in 2..=diag {
        let col = if d == diag { th.emblem_lo } else { th.emblem };
        let w = if d <= diag / 2 { 2 } else { 1 };
        fill_px(&mut *paint, transform, cx - d, cy - d, w, w, col);
        fill_px(&mut *paint, transform, cx + d - w + 1, cy - d, w, w, col);
        fill_px(&mut *paint, transform, cx - d, cy + d - w + 1, w, w, col);
        fill_px(
            &mut *paint,
            transform,
            cx + d - w + 1,
            cy + d - w + 1,
            w,
            w,
            col,
        );
    }
    // 4 smoothly tapered cardinal needles (5px -> 3px -> 1px) with sculpted lit/shaded facets!
    for step in 0..=ray {
        let half = if step <= ray / 5 {
            2
        } else if step <= ray * 58 / 100 {
            1
        } else {
            0
        };
        let tip_fade = step >= ray * 78 / 100;
        let main_c = if tip_fade { th.emblem_lo } else { th.emblem };
        // North & South rays (left facet bright, right facet shaded)
        fill_px(
            &mut *paint,
            transform,
            cx - half,
            cy - step,
            half * 2 + 1,
            1,
            main_c,
        );
        fill_px(
            &mut *paint,
            transform,
            cx - half,
            cy + step,
            half * 2 + 1,
            1,
            main_c,
        );
        if half >= 1 {
            fill_px(
                &mut *paint,
                transform,
                cx - half,
                cy - step,
                1,
                1,
                th.emblem_hi,
            );
            fill_px(
                &mut *paint,
                transform,
                cx + half,
                cy + step,
                1,
                1,
                th.emblem_lo,
            );
        }
        // West & East rays (top facet bright, bottom facet shaded)
        fill_px(
            &mut *paint,
            transform,
            cx - step,
            cy - half,
            1,
            half * 2 + 1,
            main_c,
        );
        fill_px(
            &mut *paint,
            transform,
            cx + step,
            cy - half,
            1,
            half * 2 + 1,
            main_c,
        );
        if half >= 1 {
            fill_px(
                &mut *paint,
                transform,
                cx - step,
                cy - half,
                1,
                1,
                th.emblem_hi,
            );
            fill_px(
                &mut *paint,
                transform,
                cx + step,
                cy + half,
                1,
                1,
                th.emblem_lo,
            );
        }
    }
    // Luminous central white-gold diamond heart + inner cross gleams.
    let core_len = (ray / 2).max(4);
    fill_px(
        &mut *paint,
        transform,
        cx,
        cy - core_len,
        1,
        core_len * 2 + 1,
        th.emblem_hi,
    );
    fill_px(
        &mut *paint,
        transform,
        cx - core_len,
        cy,
        core_len * 2 + 1,
        1,
        th.emblem_hi,
    );
    fill_px(
        &mut *paint,
        transform,
        cx - 1,
        cy - 1,
        3,
        3,
        Color::rgb(255, 253, 240),
    );

    // 6. Extra build-state ornament cues: transform gems, 404/tainted glitch sparks, or P0 siren LEDs!
    if th.transformed {
        let g = (ww.min(wh) * 34 / 100).max(7);
        for (gx, gy) in [(cx - g, cy - g), (cx + g - 1, cy - g), (cx - g, cy + g - 1)] {
            fill_px(&mut *paint, transform, gx, gy, 2, 2, th.emblem_hi);
        }
    }
    if th.glitch {
        let shift = if ((game.clock_ms / 180) & 1) == 0 {
            1
        } else {
            -1
        };
        fill_px(
            &mut *paint,
            transform,
            wx + 2,
            wy + 4 + shift,
            5,
            1,
            Color::rgba(92, 244, 255, 195),
        );
        fill_px(
            &mut *paint,
            transform,
            wx + ww - 7,
            wy + wh - 8 - shift,
            5,
            1,
            Color::rgba(255, 76, 152, 195),
        );
    }
    if th.p0_alert {
        let lit = ((game.clock_ms / 220) & 1) == 0;
        let led = if lit {
            Color::rgb(255, 72, 102)
        } else {
            Color::rgb(112, 24, 42)
        };
        fill_px(&mut *paint, transform, rx + 11, ry + 2, 3, 2, led);
        fill_px(&mut *paint, transform, rx + rw - 14, ry + 2, 3, 2, led);
    } else if th.high_debt {
        fill_px(
            &mut *paint,
            transform,
            rx + 11,
            ry + 2,
            3,
            2,
            Color::rgb(242, 74, 134),
        );
    }

    // 7. Three chunky solid triangular riveted corner armor plates (TL, TR, BL) matching Concept B!
    let arm = if rw >= 44 { 11 } else { 7 };
    draw_corner_armor_triangles(&mut *paint, transform, rx, ry, rw, rh, arm, &th, true);

    // 8. Bolted bottom-right square metallic Level plaque (painted cleanly at priority 55!).
    let font = fonts.resolve(FontToken::Default.cache_key());
    let mut lv_buf = [0u8; 16];
    let lv_str = fmt_u32_ascii(&mut lv_buf, game.hud.level.max(1));
    let (glyphs, count, text_w) = shape_ascii_glyphs(&font, lv_str);
    let min_plaque = if rw >= 44 { 17 } else { 14 };
    let pw = (text_w + 8).max(min_plaque).min(rw - 6);
    let ph = min_plaque;
    let px = rx + rw - pw;
    let py = ry + rh - ph;
    // Subtle dark cast relief edge along top & left of the bolted plaque so it sits ON TOP of the dock!
    fill_px(
        &mut *paint,
        transform,
        px - 1,
        py + 1,
        1,
        ph - 1,
        Color::rgba(4, 5, 12, 165),
    );
    fill_px(
        &mut *paint,
        transform,
        px + 1,
        py - 1,
        pw - 1,
        1,
        Color::rgba(4, 5, 12, 165),
    );
    // Plaque outer obsidian cut-corner shell
    let ink = Color::rgba(7, 8, 16, 250);
    fill_px(&mut *paint, transform, px + 1, py, pw - 2, ph, ink);
    fill_px(&mut *paint, transform, px, py + 1, pw, ph - 2, ink);
    // Floor/gold beveled plaque border
    fill_px(
        &mut *paint,
        transform,
        px + 1,
        py + 1,
        pw - 2,
        1,
        th.corner_hi,
    );
    fill_px(
        &mut *paint,
        transform,
        px + 1,
        py + 1,
        1,
        ph - 2,
        th.corner_hi,
    );
    fill_px(
        &mut *paint,
        transform,
        px + 1,
        py + ph - 2,
        pw - 2,
        1,
        th.corner_lo,
    );
    fill_px(
        &mut *paint,
        transform,
        px + pw - 2,
        py + 1,
        1,
        ph - 2,
        th.corner_lo,
    );
    fill_px(&mut *paint, transform, px + 2, py + 1, pw - 4, 1, th.corner);
    fill_px(
        &mut *paint,
        transform,
        px + 1,
        py + 1,
        1,
        1,
        Color::rgb(255, 252, 224),
    );
    // Dark recessed plaque face
    fill_px(
        &mut *paint,
        transform,
        px + 2,
        py + 2,
        (pw - 4).max(1),
        (ph - 4).max(1),
        Color::rgb(18, 20, 38),
    );
    fill_px(
        &mut *paint,
        transform,
        px + 2,
        py + 2,
        (pw - 4).max(1),
        1,
        Color::rgba(0, 0, 0, 110),
    );
    // Crisp outlined warm-gold level digit dead-centered inside the plaque.
    let ascent = font
        .metrics(font.size)
        .ascender
        .round()
        .to_int()
        .clamp(8, 12);
    let gx = px + (pw - text_w) / 2;
    let gy = py + (ph - ascent) / 2 - 1;
    draw_outlined_glyphs(
        &mut *paint,
        transform,
        &font,
        &glyphs[..count],
        gx,
        gy,
        Color::rgb(255, 232, 134),
    );
}

#[view(component = GoldCapsule, name = "GoldCapsule", priority = 55)]
pub fn paint_gold_capsule(
    _cap: component!(),
    game: model!(component.game, watch(clock_ms, revision)),
    paint: paint!(),
) {
    let rect = paint.rect();
    let rx = rect.x.round().to_int();
    let ry = rect.y.round().to_int();
    let rw = rect.w.round().to_int();
    let rh = rect.h.round().to_int();
    if rw < 16 || rh < 12 {
        return;
    }
    let th = hud_chrome_theme(game);
    let transform = paint.transform();

    // 1. Cut-corner machined metallic chassis + 2px drop shadow.
    draw_cut_frame(&mut *paint, transform, rx, ry, rw, rh, &th, true);

    // 2. Crisp top internal sheen line (bullion gold overclock shimmer when 6-Ring closed loop!).
    fill_px(
        &mut *paint,
        transform,
        rx + 7,
        ry + 2,
        (rw - 14).max(1),
        1,
        if th.closed_loop {
            Color::rgba(255, 228, 128, 130)
        } else {
            Color::rgba(204, 216, 255, 50)
        },
    );
    // Subtle lower inner shadow channel for depth.
    fill_px(
        &mut *paint,
        transform,
        rx + 7,
        ry + rh - 3,
        (rw - 14).max(1),
        1,
        Color::rgba(6, 7, 16, 128),
    );

    // 3. Chunky 2px-face machined riveted gold/floor corner wrap caps!
    let arm = if rh >= 30 { 8 } else { 6 };
    draw_capsule_corner_caps(&mut *paint, transform, rx, ry, rw, rh, arm, &th);
}

#[view(component = GaugeRail, name = "GaugeRail", priority = 55)]
pub fn paint_gauge_rail(
    rail: component!(),
    game: model!(component.game, watch(clock_ms, revision)),
    fonts: res!(FontManager),
    paint: paint!(),
) {
    let rect = paint.rect();
    let rx = rect.x.round().to_int();
    let ry = rect.y.round().to_int();
    let rw = rect.w.round().to_int();
    let rh = rect.h.round().to_int();
    if rw < 12 || rh < 4 {
        return;
    }
    let th = hud_chrome_theme(game);
    let hud = &game.hud;
    let transform = paint.transform();

    // 1. Machined cut-corner octagonal frame + 2px cast drop shadow + floor-harmonized steel bevel.
    draw_cut_frame(&mut *paint, transform, rx, ry, rw, rh, &th, rh >= 6);

    let frame = if rh >= 6 { 2 } else { 1 };
    let sw = if rail.has_socket {
        (if rh >= 18 { 20 } else { 14 }).min(rw - frame * 2 - 6)
    } else {
        0
    };

    // 2. Optional integrated left jewel icon socket + colored backlight + 3px steel bridge divider.
    let bar_x = if sw > 0 {
        let sx = rx + frame;
        let sy = ry + frame;
        let sh = (rh - frame * 2).max(1);
        fill_px(&mut *paint, transform, sx, sy, sw, sh, th.cavity);
        // Subtle colored jewel backlight glow matching the socket icon.
        let socket_glow = match rail.kind {
            GaugeStyle::SegmentedHp => Color::rgba(255, 68, 108, 42),
            GaugeStyle::Shield => Color::rgba(62, 214, 255, 42),
            GaugeStyle::HazardDebt => Color::rgba(255, 192, 56, 40),
            GaugeStyle::Xp => Color::rgba(112, 232, 104, 36),
        };
        if sw >= 8 && sh >= 8 {
            fill_px(
                &mut *paint,
                transform,
                sx + 2,
                sy + 2,
                sw - 4,
                sh - 4,
                socket_glow,
            );
        }
        // Top cavity shadow + bottom metallic lip inside the socket well.
        fill_px(
            &mut *paint,
            transform,
            sx,
            sy,
            sw,
            1,
            Color::rgba(0, 0, 0, 145),
        );
        fill_px(
            &mut *paint,
            transform,
            sx,
            sy + sh - 1,
            sw,
            1,
            Color::rgba(196, 210, 255, 32),
        );
        // 3px engraved metallic bridge separating icon socket from gauge well.
        fill_px(
            &mut *paint,
            transform,
            sx + sw,
            ry + 1,
            1,
            rh - 2,
            Color::rgba(7, 8, 16, 245),
        );
        fill_px(
            &mut *paint,
            transform,
            sx + sw + 1,
            ry + 1,
            1,
            rh - 2,
            lift_color(th.bevel_hi, 12),
        );
        fill_px(
            &mut *paint,
            transform,
            sx + sw + 2,
            ry + 1,
            1,
            rh - 2,
            Color::rgba(7, 8, 16, 245),
        );
        sx + sw + 3
    } else {
        rx + frame
    };

    // 3. Recessed dark bar cavity well (inset 1px obsidian inner groove on tall rails).
    let by = ry + frame;
    let bw = (rx + rw - frame - bar_x).max(1);
    let bh = (rh - frame * 2).max(1);
    fill_px(
        &mut *paint,
        transform,
        bar_x,
        by,
        bw,
        bh,
        Color::rgb(13, 15, 28),
    );
    if bh >= 4 {
        fill_px(
            &mut *paint,
            transform,
            bar_x,
            by,
            bw,
            1,
            Color::rgba(0, 0, 0, 172),
        );
        fill_px(
            &mut *paint,
            transform,
            bar_x,
            by + 1,
            bw,
            1,
            Color::rgba(0, 0, 0, 72),
        );
        fill_px(
            &mut *paint,
            transform,
            bar_x,
            by + bh - 1,
            bw,
            1,
            Color::rgba(192, 208, 255, 26),
        );
    }
    // Subtle recessed graduation tick marks inside empty dark cavity.
    if bw >= 48 && bh >= 8 {
        let step = if bw >= 120 { 13 } else { 10 };
        let mut tx = step;
        while tx < bw - 3 {
            fill_px(
                &mut *paint,
                transform,
                bar_x + tx,
                by + 1,
                1,
                bh - 2,
                Color::rgba(176, 190, 240, 16),
            );
            tx += step;
        }
    }

    // 4. Resolve fill ratio straight from live `game.hud` with pure integer rounding.
    let (num, den) = match rail.kind {
        GaugeStyle::SegmentedHp => (hud.hp, hud.max_hp),
        GaugeStyle::Shield => (hud.shield, hud.max_shield),
        GaugeStyle::HazardDebt => (i32::from(hud.debt_pct), 100),
        GaugeStyle::Xp => (hud.xp, hud.xp_next),
    };
    let fill_w = if num <= 0 || den <= 0 {
        0
    } else if num >= den {
        bw
    } else {
        (((i64::from(num) * i64::from(bw) + i64::from(den) / 2) / i64::from(den)) as i32)
            .clamp(1, bw)
    };

    if fill_w > 0 {
        let hi_h = if bh >= 10 { 2 } else { 1 };
        let lo_h = if bh >= 10 { 2 } else { 1 };
        let mid_h = (bh - hi_h - lo_h).max(1);
        let upper_mid_h = (mid_h / 2).max(1);

        match rail.kind {
            GaugeStyle::SegmentedHp => {
                // 4-band cylindrical emerald crystal shading.
                let low_hp = hud.max_hp > 0 && hud.hp * 10 < hud.max_hp * 3;
                let (c_hi, c_up, c_dn, c_lo, c_seam, c_glint) = if low_hp {
                    (
                        Color::rgb(255, 198, 178),
                        Color::rgb(246, 86, 98),
                        Color::rgb(206, 48, 72),
                        Color::rgb(126, 22, 42),
                        Color::rgba(62, 10, 22, 220),
                        Color::rgba(255, 224, 212, 135),
                    )
                } else {
                    (
                        Color::rgb(174, 255, 206),
                        Color::rgb(78, 226, 126),
                        Color::rgb(46, 186, 98),
                        Color::rgb(24, 118, 62),
                        Color::rgba(12, 56, 30, 220),
                        Color::rgba(220, 255, 234, 130),
                    )
                };
                fill_px(&mut *paint, transform, bar_x, by, fill_w, hi_h, c_hi);
                fill_px(
                    &mut *paint,
                    transform,
                    bar_x,
                    by + hi_h,
                    fill_w,
                    upper_mid_h,
                    c_up,
                );
                fill_px(
                    &mut *paint,
                    transform,
                    bar_x,
                    by + hi_h + upper_mid_h,
                    fill_w,
                    (mid_h - upper_mid_h).max(0),
                    c_dn,
                );
                fill_px(
                    &mut *paint,
                    transform,
                    bar_x,
                    by + bh - lo_h,
                    fill_w,
                    lo_h,
                    c_lo,
                );
                // 2px faceted bevel seams between emerald crystal blocks (`1px` groove + `1px` mint catch-light).
                let step = if bw >= 120 { 13 } else { 10 };
                let mut tx = step;
                while tx < fill_w - 1 {
                    fill_px(&mut *paint, transform, bar_x + tx, by, 1, bh, c_seam);
                    if tx + 1 < fill_w {
                        fill_px(
                            &mut *paint,
                            transform,
                            bar_x + tx + 1,
                            by + 1,
                            1,
                            (bh - lo_h - 1).max(1),
                            c_glint,
                        );
                    }
                    tx += step;
                }
            }
            GaugeStyle::Shield => {
                // 4-band cylindrical glowing cyan plasma glass tube.
                fill_px(
                    &mut *paint,
                    transform,
                    bar_x,
                    by,
                    fill_w,
                    hi_h,
                    Color::rgb(220, 252, 255),
                );
                fill_px(
                    &mut *paint,
                    transform,
                    bar_x,
                    by + hi_h,
                    fill_w,
                    upper_mid_h,
                    Color::rgb(86, 222, 255),
                );
                fill_px(
                    &mut *paint,
                    transform,
                    bar_x,
                    by + hi_h + upper_mid_h,
                    fill_w,
                    (mid_h - upper_mid_h).max(0),
                    Color::rgb(38, 166, 240),
                );
                fill_px(
                    &mut *paint,
                    transform,
                    bar_x,
                    by + bh - lo_h,
                    fill_w,
                    lo_h,
                    Color::rgb(18, 94, 162),
                );
                // Gentle travelling diagonal glass sheen sweep across the plasma tube!
                let sweep = (((game.clock_ms / 24) % 150) as i32) * (bw + 24) / 150 - 14;
                if bh >= 8 && sweep > -10 && sweep < fill_w + 10 {
                    for r in 0..bh {
                        let gx = sweep - r / 2;
                        let x0 = gx.max(0);
                        let x1 = (gx + 5).min(fill_w);
                        if x1 > x0 {
                            fill_px(
                                &mut *paint,
                                transform,
                                bar_x + x0,
                                by + r,
                                x1 - x0,
                                1,
                                Color::rgba(244, 254, 255, 84),
                            );
                        }
                    }
                }
            }
            GaugeStyle::HazardDebt => {
                // Sharp 45° industrial caution stripes that slowly march rightward when debt >= 50%!
                let scroll = if hud.debt_pct >= 50 {
                    ((game.clock_ms / 95) % 8) as i32
                } else {
                    0
                };
                fill_px(
                    &mut *paint,
                    transform,
                    bar_x,
                    by,
                    fill_w,
                    bh,
                    Color::rgb(134, 24, 58),
                );
                let stripe_hi = Color::rgb(255, 178, 204);
                let stripe_mid = Color::rgb(244, 72, 120);
                let stripe_dn = Color::rgb(208, 46, 92);
                let stripe_lo = Color::rgb(96, 16, 44);
                for row in 0..bh {
                    let y = by + row;
                    let c = if row < hi_h {
                        stripe_hi
                    } else if row >= bh - lo_h {
                        stripe_lo
                    } else if row < hi_h + upper_mid_h {
                        stripe_mid
                    } else {
                        stripe_dn
                    };
                    let mut col = 0;
                    while col < fill_w {
                        let phase = (col + row - scroll).rem_euclid(8);
                        if phase < 4 {
                            let run = (4 - phase).min(fill_w - col);
                            fill_px(&mut *paint, transform, bar_x + col, y, run, 1, c);
                            col += run;
                        } else {
                            col += (8 - phase).min(fill_w - col);
                        }
                    }
                }
                // Crisp top specular edge & bottom undercut shadow groove.
                fill_px(
                    &mut *paint,
                    transform,
                    bar_x,
                    by,
                    fill_w,
                    1,
                    Color::rgba(255, 224, 238, 145),
                );
                fill_px(
                    &mut *paint,
                    transform,
                    bar_x,
                    by + bh - 1,
                    fill_w,
                    1,
                    Color::rgba(14, 5, 20, 150),
                );
            }
            GaugeStyle::Xp => {
                // Glowing 3-band lime-gold liquid progress bar.
                fill_px(
                    &mut *paint,
                    transform,
                    bar_x,
                    by,
                    fill_w,
                    bh,
                    Color::rgb(108, 226, 94),
                );
                fill_px(
                    &mut *paint,
                    transform,
                    bar_x,
                    by,
                    fill_w,
                    1,
                    Color::rgb(220, 255, 166),
                );
                if bh >= 3 {
                    fill_px(
                        &mut *paint,
                        transform,
                        bar_x,
                        by + bh - 1,
                        fill_w,
                        1,
                        Color::rgb(42, 126, 48),
                    );
                }
            }
        }

        // Crisp luminous live leading-edge cap while partially filled (`0 < value < 1`).
        if fill_w >= 3 && fill_w < bw - 1 {
            let cap_w = if bh >= 8 { 2 } else { 1 };
            fill_px(
                &mut *paint,
                transform,
                bar_x + fill_w - cap_w,
                by,
                cap_w,
                bh,
                Color::rgba(255, 254, 246, 225),
            );
        }
    }

    // 5. Crisp 1px-outlined ArkPixel numeric readout floating cleanly over the full-width bar!
    if matches!(
        rail.kind,
        GaugeStyle::SegmentedHp | GaugeStyle::Shield | GaugeStyle::HazardDebt
    ) {
        let mut buf = [0u8; 16];
        let (text, text_col) = match rail.kind {
            GaugeStyle::SegmentedHp => {
                let low = hud.max_hp > 0 && hud.hp * 10 < hud.max_hp * 3;
                (
                    fmt_pair_ascii(&mut buf, hud.hp, hud.max_hp),
                    if low {
                        Color::rgb(255, 202, 210)
                    } else {
                        Color::rgb(254, 255, 255)
                    },
                )
            }
            GaugeStyle::Shield => (
                fmt_pair_ascii(&mut buf, hud.shield, hud.max_shield),
                Color::rgb(240, 253, 255),
            ),
            GaugeStyle::HazardDebt => (
                fmt_pct_ascii(&mut buf, hud.debt_pct),
                if hud.debt_pct >= 70 {
                    Color::rgb(255, 198, 212)
                } else {
                    Color::rgb(254, 250, 255)
                },
            ),
            GaugeStyle::Xp => ("", Color::rgb(255, 255, 255)),
        };
        let font = fonts.resolve(FontToken::Default.cache_key());
        let (glyphs, count, text_w) = shape_ascii_glyphs(&font, text);
        let ascent = font
            .metrics(font.size)
            .ascender
            .round()
            .to_int()
            .clamp(8, 12);
        let right_pad = if bw >= 120 { 5 } else { 3 };
        let tx = (bar_x + bw - text_w - right_pad).max(bar_x + 2);
        let ty = by + (bh - ascent) / 2 - 1;
        draw_outlined_glyphs(
            &mut *paint,
            transform,
            &font,
            &glyphs[..count],
            tx,
            ty,
            text_col,
        );
    }
}
