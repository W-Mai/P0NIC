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

/// Visual fill style for Concept-B [`GaugeRail`] vitals bars.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum GaugeStyle {
    #[default]
    SegmentedHp,
    Shield,
    HazardDebt,
    Xp,
}

/// Concept-B interlocking metallic pixel gauge rail (optional left icon socket
/// cell + recessed metallic bar well with segmented HP, glossy cyan Shield, or
/// 45° diagonal hazard-striped Tech Debt fill).
#[component]
#[derive(Clone, Copy)]
pub struct GaugeRail {
    #[property]
    pub value: Fixed,
    #[property]
    pub kind: GaugeStyle,
    #[property]
    pub has_socket: bool,
}

impl Default for GaugeRail {
    fn default() -> Self {
        Self {
            value: Fixed::ONE,
            kind: GaugeStyle::SegmentedHp,
            has_socket: false,
        }
    }
}

/// Concept-B riveted gold-cornered square emblem dock with radiant golden pixel star.
#[component]
pub struct EmblemDock {
    pub game: model!(crate::model::Game),
}

/// Concept-B riveted gold-cornered horizontal metallic capsule (top-right HUD),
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

#[allow(clippy::too_many_arguments)]
fn draw_riveted_corners(
    paint: &mut mirui::ui::view::PaintCtx<'_>,
    transform: mirui::types::Transform,
    rx: i32,
    ry: i32,
    rw: i32,
    rh: i32,
    arm: i32,
    col: Color,
    hi: Color,
    shade: Color,
) {
    let ink = Color::rgba(10, 10, 20, 235);
    let px = |p: &mut mirui::ui::view::PaintCtx<'_>, x: i32, y: i32, w: i32, h: i32, c: Color| {
        fill(
            p,
            transform,
            Rect::new(
                Fixed::from_int(x),
                Fixed::from_int(y),
                Fixed::from_int(w),
                Fixed::from_int(h),
            ),
            c,
            Fixed::ZERO,
        );
    };
    let a = arm.max(3);
    // Top-left riveted corner bracket
    px(paint, rx, ry, a + 1, 3, ink);
    px(paint, rx, ry, 3, a + 1, ink);
    px(paint, rx + 1, ry + 1, a - 1, 2, col);
    px(paint, rx + 1, ry + 1, 2, a - 1, col);
    px(paint, rx + 1, ry + 1, 2, 1, hi);
    px(paint, rx + 2, ry + 2, 1, 1, shade);
    // Top-right riveted corner bracket
    px(paint, rx + rw - a - 1, ry, a + 1, 3, ink);
    px(paint, rx + rw - 3, ry, 3, a + 1, ink);
    px(paint, rx + rw - a, ry + 1, a - 1, 2, col);
    px(paint, rx + rw - 3, ry + 1, 2, a - 1, col);
    px(paint, rx + rw - 3, ry + 1, 2, 1, hi);
    px(paint, rx + rw - 3, ry + 2, 1, 1, shade);
    // Bottom-left riveted corner bracket
    px(paint, rx, ry + rh - 3, a + 1, 3, ink);
    px(paint, rx, ry + rh - a - 1, 3, a + 1, ink);
    px(paint, rx + 1, ry + rh - 3, a - 1, 2, col);
    px(paint, rx + 1, ry + rh - a, 2, a - 1, col);
    px(paint, rx + 1, ry + rh - 2, a - 1, 1, shade);
    // Bottom-right riveted corner bracket
    px(paint, rx + rw - a - 1, ry + rh - 3, a + 1, 3, ink);
    px(paint, rx + rw - 3, ry + rh - a - 1, 3, a + 1, ink);
    px(paint, rx + rw - a, ry + rh - 3, a - 1, 2, col);
    px(paint, rx + rw - 3, ry + rh - a, 2, a - 1, col);
    px(paint, rx + rw - a, ry + rh - 2, a - 1, 1, shade);
}

#[view(component = EmblemDock, name = "EmblemDock", priority = 55)]
pub fn paint_emblem_dock(
    _dock: component!(),
    game: model!(component.game, watch(clock_ms, revision)),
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
    let px = |p: &mut mirui::ui::view::PaintCtx<'_>, x: i32, y: i32, w: i32, h: i32, c: Color| {
        if w > 0 && h > 0 {
            fill(
                p,
                transform,
                Rect::new(
                    Fixed::from_int(x),
                    Fixed::from_int(y),
                    Fixed::from_int(w),
                    Fixed::from_int(h),
                ),
                c,
                Fixed::ZERO,
            );
        }
    };

    // 1. Floor-themed corporate-escape badge chassis + subtle ID-card lanyard clip notch on top center.
    px(&mut *paint, rx, ry, rw, rh, Color::rgba(9, 10, 20, 245));
    px(&mut *paint, rx + 1, ry + 1, rw - 2, rh - 2, th.bevel_hi);
    px(&mut *paint, rx + 2, ry + 2, rw - 3, rh - 3, th.bevel_lo);
    px(&mut *paint, rx + 2, ry + 2, rw - 4, rh - 4, th.body);
    px(&mut *paint, rx + 3, ry + 3, rw - 6, rh - 6, th.cavity);
    // Subtle corporate ID-card slot clip notch at top-center (`#0A0B16` slot + metallic rim).
    let slot_w = (rw / 3).clamp(8, 16);
    px(
        &mut *paint,
        rx + (rw - slot_w) / 2,
        ry + 2,
        slot_w,
        2,
        Color::rgba(8, 9, 18, 225),
    );
    // Subtle horizontal cyber CRT scanlines inside the dark well.
    let mut sy = ry + 5;
    while sy < ry + rh - 4 {
        px(
            &mut *paint,
            rx + 4,
            sy,
            rw - 8,
            1,
            Color::rgba(200, 212, 255, 10),
        );
        sy += 3;
    }

    let cx = rx + rw / 2;
    let cy = ry + rh / 2;
    let phase = ((game.clock_ms / 45) % 60) as i32;
    let breath = 30 - (phase - 30).abs();
    let glow_a = (36 + (breath * 30) / 30) as u8;
    let hr = (rw.min(rh) * 32 / 100).max(6);
    px(
        &mut *paint,
        cx - hr,
        cy - hr,
        hr * 2,
        hr * 2,
        Color::rgba(th.emblem.r, th.emblem.g, th.emblem.b, glow_a / 2),
    );
    px(
        &mut *paint,
        cx - hr * 2 / 3,
        cy - hr * 2 / 3,
        hr * 4 / 3,
        hr * 4 / 3,
        Color::rgba(th.emblem_hi.r, th.emblem_hi.g, th.emblem_hi.b, glow_a),
    );

    // 2. When 6-Ring Closed Loop is powered, draw an illuminated 6-node pixel circuit halo around the crest!
    if th.closed_loop {
        let r = (rw.min(rh) * 34 / 100).max(8);
        let ring_col = Color::rgba(255, 214, 78, 175);
        let node_col = Color::rgb(255, 252, 214);
        px(&mut *paint, cx - r + 2, cy - r, (r - 2) * 2, 1, ring_col);
        px(&mut *paint, cx - r + 2, cy + r, (r - 2) * 2, 1, ring_col);
        px(&mut *paint, cx - r, cy - r + 2, 1, (r - 2) * 2, ring_col);
        px(&mut *paint, cx + r, cy - r + 2, 1, (r - 2) * 2, ring_col);
        // 6 circuit socket nodes around the perimeter
        for (nx, ny) in [
            (cx - r / 2, cy - r),
            (cx + r / 2, cy - r),
            (cx + r, cy),
            (cx + r / 2, cy + r),
            (cx - r / 2, cy + r),
            (cx - r, cy),
        ] {
            px(&mut *paint, nx - 1, ny - 1, 2, 2, node_col);
        }
    }

    // 3. Crisp pixel-art radiant 4-point corporate-escape emblem star (tinted to floor + transformation!).
    let ray = (rw.min(rh) * 32 / 100).max(7);
    let diag = (ray * 45 / 100).max(3);
    for d in 2..=diag {
        let col = if d == diag { th.emblem_lo } else { th.emblem };
        px(&mut *paint, cx - d, cy - d, 2, 2, col);
        px(&mut *paint, cx + d - 2, cy - d, 2, 2, col);
        px(&mut *paint, cx - d, cy + d - 2, 2, 2, col);
        px(&mut *paint, cx + d - 2, cy + d - 2, 2, 2, col);
    }
    for step in 0..ray {
        let half_w = ((ray - step) * 2 / ray + 1).max(1);
        let col = if step > ray * 2 / 3 {
            th.emblem_lo
        } else {
            th.emblem
        };
        px(&mut *paint, cx - half_w, cy - step - 1, half_w * 2, 2, col);
        px(&mut *paint, cx - half_w, cy + step - 1, half_w * 2, 2, col);
        px(&mut *paint, cx - step - 1, cy - half_w, 2, half_w * 2, col);
        px(&mut *paint, cx + step - 1, cy - half_w, 2, half_w * 2, col);
    }
    px(&mut *paint, cx - 2, cy - 2, 4, 4, th.emblem_hi);
    px(
        &mut *paint,
        cx - 1,
        cy - ray / 2,
        2,
        ray,
        Color::rgba(th.emblem_hi.r, th.emblem_hi.g, th.emblem_hi.b, 220),
    );
    px(
        &mut *paint,
        cx - ray / 2,
        cy - 1,
        ray,
        2,
        Color::rgba(th.emblem_hi.r, th.emblem_hi.g, th.emblem_hi.b, 220),
    );

    // 4. Extra build-state ornament ticks: transformation corner gems, 404/tainted glitch sparks, or P0 siren LEDs!
    if th.transformed {
        let g = (rw.min(rh) * 30 / 100).max(7);
        for (gx, gy) in [(cx - g, cy - g), (cx + g - 2, cy - g), (cx - g, cy + g - 2)] {
            px(&mut *paint, gx, gy, 2, 2, th.emblem_hi);
        }
    }
    if th.glitch {
        let shift = if ((game.clock_ms / 180) & 1) == 0 {
            1
        } else {
            -1
        };
        px(
            &mut *paint,
            rx + 5,
            ry + 6 + shift,
            4,
            1,
            Color::rgba(92, 244, 255, 185),
        );
        px(
            &mut *paint,
            rx + rw - 9,
            ry + rh - 9 - shift,
            4,
            1,
            Color::rgba(255, 76, 152, 185),
        );
    }
    if th.p0_alert {
        let lit = ((game.clock_ms / 220) & 1) == 0;
        let led = if lit {
            Color::rgb(255, 72, 102)
        } else {
            Color::rgb(112, 24, 42)
        };
        px(&mut *paint, rx + 8, ry + 2, 3, 2, led);
        px(&mut *paint, rx + rw - 11, ry + 2, 3, 2, led);
    } else if th.high_debt {
        px(&mut *paint, rx + 8, ry + 2, 3, 2, Color::rgb(242, 74, 134));
    }

    // 5. Dynamic floor/state riveted corner brackets matching Concept B!
    let arm = if rw >= 44 { 7 } else { 5 };
    draw_riveted_corners(
        &mut *paint,
        transform,
        rx,
        ry,
        rw,
        rh,
        arm,
        th.corner,
        th.corner_hi,
        th.corner_lo,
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
    let px = |p: &mut mirui::ui::view::PaintCtx<'_>, x: i32, y: i32, w: i32, h: i32, c: Color| {
        if w > 0 && h > 0 {
            fill(
                p,
                transform,
                Rect::new(
                    Fixed::from_int(x),
                    Fixed::from_int(y),
                    Fixed::from_int(w),
                    Fixed::from_int(h),
                ),
                c,
                Fixed::ZERO,
            );
        }
    };
    // Floor-harmonized machined metallic capsule chassis.
    px(&mut *paint, rx, ry, rw, rh, Color::rgba(9, 10, 20, 242));
    px(&mut *paint, rx + 1, ry + 1, rw - 2, rh - 2, th.bevel_hi);
    px(&mut *paint, rx + 2, ry + 2, rw - 3, rh - 3, th.bevel_lo);
    px(&mut *paint, rx + 2, ry + 2, rw - 4, rh - 4, th.body);
    // Crisp top internal sheen line (golden overclock sheen when 6-Ring closed loop is active!).
    px(
        &mut *paint,
        rx + 6,
        ry + 2,
        (rw - 12).max(1),
        1,
        if th.closed_loop {
            Color::rgba(255, 228, 128, 110)
        } else {
            Color::rgba(192, 204, 255, 42)
        },
    );
    draw_riveted_corners(
        &mut *paint,
        transform,
        rx,
        ry,
        rw,
        rh,
        5,
        th.corner,
        th.corner_hi,
        th.corner_lo,
    );
}

#[view(component = GaugeRail, name = "GaugeRail", priority = 55)]
pub fn paint_gauge_rail(rail: component!(), paint: paint!()) {
    let rect = paint.rect();
    let rx = rect.x.round().to_int();
    let ry = rect.y.round().to_int();
    let rw = rect.w.round().to_int();
    let rh = rect.h.round().to_int();
    if rw < 12 || rh < 4 {
        return;
    }
    let transform = paint.transform();
    let px = |p: &mut mirui::ui::view::PaintCtx<'_>, x: i32, y: i32, w: i32, h: i32, c: Color| {
        if w > 0 && h > 0 {
            fill(
                p,
                transform,
                Rect::new(
                    Fixed::from_int(x),
                    Fixed::from_int(y),
                    Fixed::from_int(w),
                    Fixed::from_int(h),
                ),
                c,
                Fixed::ZERO,
            );
        }
    };

    // 1. Machined dark-obsidian outer outline + cool-steel metallic bevel frame.
    px(&mut *paint, rx, ry, rw, rh, Color::rgba(9, 10, 20, 244));
    if rh >= 6 {
        px(
            &mut *paint,
            rx + 1,
            ry + 1,
            rw - 2,
            rh - 2,
            Color::rgb(86, 94, 136),
        );
        px(
            &mut *paint,
            rx + 2,
            ry + 2,
            rw - 3,
            rh - 3,
            Color::rgb(38, 42, 70),
        );
    }

    let frame = if rh >= 6 { 2 } else { 1 };
    let sw = if rail.has_socket {
        (if rh >= 18 { 20 } else { 14 }).min(rw - frame * 2 - 4)
    } else {
        0
    };

    // 2. Optional integrated left icon socket compartment + crisp metallic divider.
    let bar_x = if sw > 0 {
        let sx = rx + frame;
        let sy = ry + frame;
        let sh = (rh - frame * 2).max(1);
        px(&mut *paint, sx, sy, sw, sh, Color::rgb(32, 35, 62));
        px(&mut *paint, sx, sy, sw, 1, Color::rgba(196, 208, 255, 44));
        px(
            &mut *paint,
            sx + sw,
            ry + 1,
            1,
            rh - 2,
            Color::rgba(9, 10, 20, 240),
        );
        px(
            &mut *paint,
            sx + sw + 1,
            ry + 1,
            1,
            rh - 2,
            Color::rgb(86, 94, 136),
        );
        sx + sw + 2
    } else {
        rx + frame
    };

    // 3. Recessed dark bar cavity well.
    let by = ry + frame;
    let bw = (rx + rw - frame - bar_x).max(1);
    let bh = (rh - frame * 2).max(1);
    px(&mut *paint, bar_x, by, bw, bh, Color::rgb(15, 16, 32));
    if bh >= 4 {
        px(&mut *paint, bar_x, by, bw, 1, Color::rgba(0, 0, 0, 145));
        px(
            &mut *paint,
            bar_x,
            by + bh - 1,
            bw,
            1,
            Color::rgba(196, 208, 255, 24),
        );
    }

    // 4. Active pixel fill matching Concept B style.
    let frac = rail.value.clamp(Fixed::ZERO, Fixed::ONE);
    let fill_w = if frac <= Fixed::ZERO {
        0
    } else {
        (Fixed::from_int(bw) * frac).round().to_int().clamp(1, bw)
    };
    if fill_w <= 0 {
        return;
    }

    let hi_h = if bh >= 9 { 2 } else { 1 };
    let lo_h = if bh >= 9 { 2 } else { 1 };

    match rail.kind {
        GaugeStyle::SegmentedHp => {
            px(&mut *paint, bar_x, by, fill_w, bh, Color::rgb(74, 218, 120));
            px(
                &mut *paint,
                bar_x,
                by,
                fill_w,
                hi_h,
                Color::rgb(166, 252, 188),
            );
            px(
                &mut *paint,
                bar_x,
                by + bh - lo_h,
                fill_w,
                lo_h,
                Color::rgb(36, 136, 72),
            );
            // Crisp vertical emerald cell dividers matching Concept B's segmented HP cells.
            let step = if bw >= 120 { 13 } else { 10 };
            let mut tx = step;
            while tx < fill_w - 2 {
                px(
                    &mut *paint,
                    bar_x + tx,
                    by,
                    1,
                    bh,
                    Color::rgba(14, 54, 30, 185),
                );
                tx += step;
            }
        }
        GaugeStyle::Shield => {
            px(&mut *paint, bar_x, by, fill_w, bh, Color::rgb(52, 206, 255));
            px(
                &mut *paint,
                bar_x,
                by,
                fill_w,
                hi_h,
                Color::rgb(198, 248, 255),
            );
            px(
                &mut *paint,
                bar_x,
                by + bh - lo_h,
                fill_w,
                lo_h,
                Color::rgb(24, 114, 172),
            );
        }
        GaugeStyle::HazardDebt => {
            // Concept B signature 45° diagonal magenta-crimson hazard stripes!
            px(&mut *paint, bar_x, by, fill_w, bh, Color::rgb(174, 32, 74));
            let stripe_col = Color::rgb(248, 76, 124);
            let stripe_hi = Color::rgb(255, 174, 200);
            for row in 0..bh {
                let y = by + row;
                let mut col = 0;
                while col < fill_w {
                    let phase = (col + row) & 7;
                    if phase < 4 {
                        let run = (4 - phase).min(fill_w - col);
                        let c = if row < hi_h { stripe_hi } else { stripe_col };
                        px(&mut *paint, bar_x + col, y, run, 1, c);
                        col += run;
                    } else {
                        col += (8 - phase).min(fill_w - col);
                    }
                }
            }
            px(
                &mut *paint,
                bar_x,
                by,
                fill_w,
                1,
                Color::rgba(255, 220, 234, 130),
            );
            px(
                &mut *paint,
                bar_x,
                by + bh - lo_h,
                fill_w,
                lo_h,
                Color::rgba(16, 6, 24, 130),
            );
        }
        GaugeStyle::Xp => {
            px(
                &mut *paint,
                bar_x,
                by,
                fill_w,
                bh,
                Color::rgb(112, 232, 104),
            );
            px(&mut *paint, bar_x, by, fill_w, 1, Color::rgb(220, 255, 172));
            if bh >= 3 {
                px(
                    &mut *paint,
                    bar_x,
                    by + bh - 1,
                    fill_w,
                    1,
                    Color::rgb(48, 128, 52),
                );
            }
        }
    }

    // Crisp luminous leading edge cap when partially filled.
    if fill_w >= 3 && fill_w < bw - 1 {
        let cap_w = if bh >= 7 { 2 } else { 1 };
        px(
            &mut *paint,
            bar_x + fill_w - cap_w,
            by,
            cap_w,
            bh,
            Color::rgba(255, 254, 244, 220),
        );
    }
}
