//! Tactile surfaces: one vector painter behind every panel, card, button and
//! key cap, plus the menu backdrop.
//!
//! A surface is drawn rather than filled: a soft stacked shadow, a body with
//! stepped light-to-dark bands, a top light and a bottom shade, an edge, and
//! for buttons a darker lip that sinks when pressed. A [`Skin`] names one look
//! and resolves entirely through theme tokens, so screens say what a thing is
//! (`Skin::Primary`, `Skin::CardSelected`) and never how it is lit.
//! Everything is plain fills and strokes: no offscreen pass, no blur, nothing
//! allocated per frame.

use std::cell::RefCell;

use mirui::prelude::*;
use mirui::render::command::{CompositeMode, DrawCommand};
use mirui::render::texture::{ColorFormat, Texture};
use mirui::types::{Transform, TransformClass};
use mirui::ui::Theme;
use mirui::ui::theme::WidgetState;
use mirui::ui::view::PaintCtx;

use crate::model::Game;
use crate::theme;

/// The looks a [`Surface`] can take. Each one fixes tone, edge, radius,
/// shadow depth, lip and sheen; `accent` only swaps the edge and glow colour
/// where the skin asks for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Skin {
    /// Modal panel.
    Panel,
    /// The title's hero panel: the largest, deepest surface.
    Hero,
    /// Inset well: a track that holds segmented controls or a detail strip.
    Well,
    /// Selectable card, resting.
    Card,
    /// Selectable card, current selection: accent edge and glow.
    CardSelected,
    /// Choice or offer card, edged in its rarity accent.
    Rarity,
    /// Inert card (sold, locked, unavailable).
    CardMuted,
    /// Primary action: gold, raised, with a lip.
    Primary,
    /// Secondary action.
    Secondary,
    /// Compact in-card action.
    Quiet,
    /// Key cap.
    Key,
    /// Key cap sitting on a primary button.
    KeyOnPrimary,
    /// Stat tile (results, records).
    Stat,
    /// HUD plate: translucent, over the battlefield.
    Plate,
    /// HUD weapon slot: translucent, edged in the weapon's tier accent.
    Slot,
}

/// The lighting and material parameters a skin resolves to.
struct Look {
    tone: ColorToken,
    edge: ColorToken,
    /// Whether `accent` replaces the edge colour.
    accent_edge: bool,
    /// Whether `accent` is drawn as a glow around the surface.
    accent_glow: bool,
    /// Whether `accent` paints a top-edge metallic header gleam & tint wash.
    accent_band: bool,
    /// Carved inset well (inverted top-dark / bottom-light bevel).
    recessed: bool,
    /// Corner metallic rivets on large panels and HUD plates.
    rivets: bool,
    /// Opacity of the pre-baked brushed-slate micro-grain texture (`0` = none).
    grain: u8,
    radius: i32,
    /// Edge width in pixels: the large surfaces take a crisp outline, chips a
    /// hairline.
    border: i32,
    lift: i32,
    lip: i32,
    sheen: i32,
    interactive: bool,
}

const fn look(skin: Skin) -> Look {
    let plain = Look {
        tone: ColorToken::Surface,
        edge: ColorToken::Outline,
        accent_edge: false,
        accent_glow: false,
        accent_band: false,
        recessed: false,
        rivets: false,
        grain: 0,
        radius: 0,
        border: 1,
        lift: 0,
        lip: 0,
        sheen: 0,
        interactive: false,
    };
    match skin {
        Skin::Panel => Look {
            tone: ColorToken::SurfaceVariant,
            edge: theme::EDGE,
            rivets: true,
            grain: 190,
            radius: theme::RADIUS_PANEL,
            border: 2,
            lift: 3,
            sheen: 2,
            ..plain
        },
        Skin::Hero => Look {
            tone: ColorToken::SurfaceVariant,
            edge: theme::EDGE,
            accent_band: true,
            rivets: true,
            grain: 210,
            radius: theme::RADIUS_HERO,
            border: 2,
            lift: 4,
            sheen: 2,
            ..plain
        },
        Skin::Well => Look {
            tone: theme::TRACK,
            edge: theme::EDGE_SOFT,
            recessed: true,
            grain: 90,
            radius: theme::RADIUS_CONTROL,
            ..plain
        },
        Skin::Card => Look {
            tone: theme::CARD,
            edge: theme::EDGE,
            grain: 155,
            radius: theme::RADIUS_CARD,
            border: 2,
            lift: 2,
            sheen: 1,
            interactive: true,
            ..plain
        },
        Skin::CardSelected => Look {
            tone: theme::CARD_SELECTED,
            accent_edge: true,
            accent_glow: true,
            accent_band: true,
            grain: 140,
            radius: theme::RADIUS_CARD,
            border: 2,
            lift: 3,
            sheen: 2,
            interactive: true,
            ..plain
        },
        Skin::CardMuted => Look {
            tone: theme::CARD_MUTED,
            edge: theme::EDGE_SOFT,
            recessed: true,
            grain: 80,
            radius: theme::RADIUS_CARD,
            ..plain
        },
        Skin::Rarity => Look {
            tone: theme::CARD,
            accent_edge: true,
            accent_band: true,
            grain: 160,
            radius: theme::RADIUS_CARD,
            border: 2,
            lift: 2,
            sheen: 2,
            interactive: true,
            ..plain
        },
        Skin::Primary => Look {
            tone: ColorToken::Primary,
            edge: theme::PRIMARY_EDGE,
            radius: theme::RADIUS_CONTROL,
            border: 2,
            lift: 2,
            lip: 4,
            sheen: 3,
            interactive: true,
            ..plain
        },
        Skin::Secondary => Look {
            tone: theme::CARD,
            edge: theme::EDGE,
            grain: 110,
            radius: theme::RADIUS_CONTROL,
            border: 2,
            lift: 1,
            lip: 3,
            sheen: 2,
            interactive: true,
            ..plain
        },
        Skin::Quiet => Look {
            tone: theme::CARD_MUTED,
            edge: theme::EDGE_SOFT,
            grain: 80,
            radius: theme::RADIUS_CHIP,
            lip: 2,
            sheen: 1,
            interactive: true,
            ..plain
        },
        Skin::Key => Look {
            tone: theme::KEYCAP,
            edge: theme::EDGE,
            radius: theme::RADIUS_CHIP,
            lip: 2,
            sheen: 2,
            ..plain
        },
        Skin::KeyOnPrimary => Look {
            tone: theme::PRIMARY_EDGE,
            edge: theme::PRIMARY_EDGE,
            radius: theme::RADIUS_CHIP,
            lip: 2,
            sheen: 1,
            ..plain
        },
        Skin::Stat => Look {
            tone: theme::CARD,
            edge: theme::EDGE_SOFT,
            grain: 130,
            radius: theme::RADIUS_CARD,
            border: 1,
            lift: 1,
            sheen: 1,
            ..plain
        },
        Skin::Plate => Look {
            tone: theme::PLATE,
            edge: theme::EDGE,
            rivets: true,
            grain: 120,
            radius: theme::RADIUS_CARD,
            border: 2,
            lift: 2,
            sheen: 2,
            ..plain
        },
        Skin::Slot => Look {
            tone: theme::PLATE,
            accent_edge: true,
            accent_band: true,
            grain: 100,
            radius: theme::RADIUS_CONTROL,
            border: 2,
            lift: 1,
            sheen: 1,
            ..plain
        },
    }
}

/// The painted skin of a panel, card, button or key cap. Use it as a tag with
/// its own layout, children and `on Tap`, or attach it to a `View`.
#[component]
#[derive(Clone, Copy)]
pub struct Surface {
    pub skin: Skin,
    /// Edge and glow colour for the skins that take one.
    pub accent: ColorToken,
}

impl Default for Surface {
    fn default() -> Self {
        Self {
            skin: Skin::Panel,
            accent: ColorToken::Primary,
        }
    }
}

/// Menu backdrop: the page colour, a faint floor grid that strengthens toward
/// the frame edge, a warm glow behind the content and a dark vignette.
#[component]
pub struct Backdrop {
    /// Whether the warm centre glow is drawn.
    pub glow: bool,
    /// Time and pointer: the grid leans with the pointer and embers drift.
    pub game: model!(Game),
}

pub(super) fn fill(
    paint: &mut PaintCtx<'_>,
    transform: Transform,
    area: Rect,
    color: Color,
    radius: Fixed,
) {
    paint.draw(&DrawCommand::Fill {
        area,
        transform,
        quad: None,
        color,
        radius,
        opa: color.a,
    });
}

/// Linear-alpha fill: puts `color.a` in `opa` and keeps `color` opaque so every
/// renderer path (axis-aligned, transformed, rounded, software and web canvas)
/// applies exact linear alpha without squaring or ignoring `color.a`.
pub(super) fn fill_linear(
    paint: &mut PaintCtx<'_>,
    transform: Transform,
    area: Rect,
    color: Color,
    radius: Fixed,
) {
    if color.a == 0 {
        return;
    }
    paint.draw(&DrawCommand::Fill {
        area,
        transform,
        quad: None,
        color: Color::rgb(color.r, color.g, color.b),
        radius,
        opa: color.a,
    });
}

/// Linear-alpha border stroke (see [`fill_linear`]).
pub(super) fn stroke_linear(
    paint: &mut PaintCtx<'_>,
    transform: Transform,
    area: Rect,
    color: Color,
    width: Fixed,
    radius: Fixed,
) {
    if color.a == 0 {
        return;
    }
    paint.draw(&DrawCommand::Border {
        area,
        transform,
        quad: None,
        color: Color::rgb(color.r, color.g, color.b),
        width,
        radius,
        opa: color.a,
    });
}

/// Linear-alpha stroke for the backdrop grid. See [`fill_linear`].
fn line_linear(
    paint: &mut PaintCtx<'_>,
    transform: Transform,
    p1: Point,
    p2: Point,
    color: Color,
    width: Fixed,
) {
    paint.draw(&DrawCommand::Line {
        p1,
        p2,
        transform,
        color,
        width,
        opa: 255,
    });
}

/// Scale a colour's channels by `percent` (100 leaves it unchanged).
fn scale(color: Color, percent: i32) -> Color {
    let channel = |v: u8| (i32::from(v) * percent / 100).clamp(0, 255) as u8;
    Color {
        r: channel(color.r),
        g: channel(color.g),
        b: channel(color.b),
        a: color.a,
    }
}

/// The same colour at another alpha.
pub(super) fn alpha(color: Color, a: u8) -> Color {
    Color { a, ..color }
}

/// Pre-baked 256×128 fine brushed-slate / anodized-metal micro-grain texture
/// with softly feathered edges so it blits cleanly with `radius: Fixed::ZERO`
/// on every renderer backend without chunky texels or corner overflow.
fn bake_slate_grain() -> Option<Texture<'static>> {
    const W: usize = 256;
    const H: usize = 128;
    let mut px = vec![0u8; W * H * 4];
    for y in 0..H {
        // Ultra-fine horizontal anodized-metal brushed scanline variation.
        let h = ((y as u32).wrapping_mul(2_654_435_761) >> 24) as i32;
        let row_bias = (h % 5) - 2;
        // Softly feather 4 px from top/bottom edges.
        let ey = y.min(H - 1 - y).min(4) as i32;
        for x in 0..W {
            let ex = x.min(W - 1 - x).min(4) as i32;
            let edge_w = (ex * ey).min(16);
            let mut seed = (x as u32).wrapping_mul(374_761_393)
                ^ (y as u32).wrapping_mul(668_265_263)
                ^ 0x51A7_E001;
            seed = (seed ^ (seed >> 13)).wrapping_mul(1_274_126_177);
            let grain = ((seed >> 24) as i32 % 11) - 5;
            // Subtle vertical lighting falloff (brighter upper half, darker base).
            let v_grad = 3 - (y as i32 * 6 / H as i32);
            let v = row_bias + grain + v_grad;
            let i = (y * W + x) * 4;
            if v >= 0 {
                px[i] = 236;
                px[i + 1] = 232;
                px[i + 2] = 255;
                px[i + 3] = ((v * 5 * edge_w) / 48).clamp(0, 12) as u8;
            } else {
                px[i] = 6;
                px[i + 1] = 4;
                px[i + 2] = 14;
                px[i + 3] = (((-v) * 6 * edge_w) / 48).clamp(0, 14) as u8;
            }
        }
    }
    Texture::from_vec(px, W as u16, H as u16, ColorFormat::RGBA8888).ok()
}

thread_local! {
    static SLATE_GRAIN: RefCell<Option<Texture<'static>>> = const { RefCell::new(None) };
}

fn blit_slate_grain(
    paint: &mut PaintCtx<'_>,
    transform: Transform,
    body: Rect,
    radius: Fixed,
    opa: u8,
) {
    if opa == 0 || body.w < Fixed::from_int(16) || body.h < Fixed::from_int(16) {
        return;
    }
    // Inset slightly past the border and corner arc so `radius: Fixed::ZERO`
    // stays cleanly inside rounded surfaces across all renderer backends.
    let inset = (radius * Fixed::from_ratio(30, 100)).max(Fixed::from_int(2));
    let w = body.w - inset * 2;
    let h = body.h - inset * 2;
    if w < Fixed::from_int(8) || h < Fixed::from_int(8) {
        return;
    }
    SLATE_GRAIN.with(|cell| {
        let mut slot = cell.borrow_mut();
        if slot.is_none() {
            *slot = bake_slate_grain();
        }
        let Some(tex) = slot.as_ref() else {
            return;
        };
        paint.draw(&DrawCommand::Blit {
            pos: Point::new(body.x + inset, body.y + inset),
            size: Point::new(w, h),
            transform,
            quad: None,
            texture: tex,
            opa: 255,
            radius: Fixed::ZERO,
            composite: CompositeMode::SourceOver,
        });
    });
}

#[view(component = Surface, name = "Surface", priority = 60)]
pub fn paint_surface(surface: component!(), theme: res!(Theme), paint: paint!()) {
    let look = look(surface.skin);
    let rect = paint.rect();
    let transform = paint.transform();
    let state = if look.interactive {
        paint.state()
    } else {
        WidgetState::Enabled
    };
    let pressed = state == WidgetState::Pressed;
    let hovered = state == WidgetState::Hovered;
    let tone = if hovered {
        theme
            .resolve(look.tone)
            .blend_with(Color::rgb(255, 250, 236), Fixed::from_f32(0.08))
    } else if pressed {
        scale(theme.resolve(look.tone), 88)
    } else {
        theme.resolve_in(look.tone, state)
    };
    let edge_token = if look.accent_edge {
        surface.accent
    } else {
        look.edge
    };
    let edge = if hovered {
        theme
            .resolve(edge_token)
            .blend_with(Color::rgb(255, 252, 240), Fixed::from_f32(0.42))
    } else {
        theme.resolve_in(edge_token, state)
    };
    let full_lip = Fixed::from_int(look.lip);
    let lip = if pressed { Fixed::ZERO } else { full_lip };
    let press_sink = if pressed && look.lip > 0 {
        Fixed::from_int((look.lip / 2).max(1))
    } else {
        Fixed::ZERO
    };
    let body = Rect::new(
        rect.x,
        rect.y + press_sink,
        rect.w,
        (rect.h - lip - press_sink).max(Fixed::ONE),
    );
    let radius = Fixed::from_int(look.radius).min(body.h / 2);

    // 1. Soft multi-pass ambient + contact drop shadow (linear alpha).
    let mut depth = look.lift + i32::from(hovered && !pressed);
    while depth > 0 {
        let spread = Fixed::from_int(depth * 2);
        let drop = Fixed::from_int(depth * 2 + 1);
        let a = (46 / depth).clamp(10, 44) as u8;
        fill_linear(
            &mut *paint,
            transform,
            Rect::new(
                body.x - spread,
                body.y - spread + drop,
                body.w + spread * 2,
                body.h + spread * 2,
            ),
            Color::rgba(4, 3, 12, a),
            radius + spread,
        );
        depth -= 1;
    }

    // 2. Selection glow: warm luminous bloom hugging selected cards.
    if look.accent_glow {
        let glow = theme.resolve(surface.accent);
        for (spread, a) in [(7, 16u8), (4, 32), (2, 54)] {
            let s = Fixed::from_int(spread);
            fill_linear(
                &mut *paint,
                transform,
                Rect::new(body.x - s, body.y - s, body.w + s * 2, body.h + s * 2),
                alpha(glow, a),
                radius + s,
            );
        }
    }

    // 3. Hover halo: crisp rim glow.
    if hovered && !pressed {
        for (spread, a) in [(7, 16u8), (4, 34), (2, 62)] {
            let s = Fixed::from_int(spread);
            fill_linear(
                &mut *paint,
                transform,
                Rect::new(body.x - s, body.y - s, body.w + s * 2, body.h + s * 2),
                alpha(edge, a),
                radius + s,
            );
        }
    }

    // 4. Outer dark chassis frame (1px obsidian keyline makes metallic edges pop).
    if !look.recessed && body.w >= Fixed::from_int(10) && body.h >= Fixed::from_int(10) {
        let chassis = Rect::new(
            rect.x - Fixed::ONE,
            rect.y + press_sink - Fixed::ONE,
            rect.w + Fixed::from_int(2),
            (rect.h - press_sink).max(Fixed::ONE) + Fixed::from_int(2),
        );
        fill_linear(
            &mut *paint,
            transform,
            chassis,
            Color::rgba(5, 4, 12, 180),
            radius + Fixed::ONE,
        );
    }

    // 5. Button / keycap 3D extruded metallic lip.
    if lip > Fixed::ZERO {
        let lip_rect = Rect::new(rect.x, rect.y, rect.w, rect.h);
        fill_linear(&mut *paint, transform, lip_rect, scale(tone, 52), radius);
    }

    // 6. Primary body fill.
    fill_linear(&mut *paint, transform, body, tone, radius);

    // 7. Brushed-slate / anodized-metal micro-grain texture.
    if look.grain > 0 {
        blit_slate_grain(&mut *paint, transform, body, radius, look.grain);
    }

    // 8. Smooth stepped accent atmospheric wash & metallic top gleam bar.
    if look.accent_band && body.h >= Fixed::from_int(20) {
        let accent = theme.resolve(surface.accent);
        let inset = (radius * Fixed::from_ratio(6, 10)).max(Fixed::from_int(2));
        let band_w = (body.w - inset * 2).max(Fixed::ONE);
        let max_wash = (body.h * Fixed::from_ratio(36, 100)).min(Fixed::from_int(52));
        let step_a = if look.accent_glow { 9u8 } else { 6u8 };
        for step in 1..=4 {
            let h = (max_wash * Fixed::from_int(step) / Fixed::from_int(4)).max(Fixed::ONE);
            fill_linear(
                &mut *paint,
                transform,
                Rect::new(body.x + inset, body.y + Fixed::from_int(2), band_w, h),
                alpha(accent, step_a),
                Fixed::ZERO,
            );
        }
        // Crisp 2px metallic accent header line along top inside edge.
        fill_linear(
            &mut *paint,
            transform,
            Rect::new(
                body.x + inset,
                body.y + Fixed::from_int(2),
                band_w,
                Fixed::from_int(2),
            ),
            alpha(accent, 165),
            Fixed::ONE,
        );
    }

    // 9. Recessed carved-well shading vs raised metallic bevel shading.
    let inset = (radius * Fixed::from_ratio(65, 100)).max(Fixed::from_int(2));
    let inner_w = (body.w - inset * 2).max(Fixed::ONE);
    if look.recessed {
        // Deep top inner shadow + faint bottom catch-light.
        let top_shadow_h = (body.h / 4).clamp(Fixed::from_int(2), Fixed::from_int(6));
        fill_linear(
            &mut *paint,
            transform,
            Rect::new(body.x + inset, body.y + Fixed::ONE, inner_w, top_shadow_h),
            Color::rgba(0, 0, 0, 74),
            Fixed::ZERO,
        );
        fill_linear(
            &mut *paint,
            transform,
            Rect::new(
                body.x + inset,
                body.y + body.h - Fixed::from_int(2),
                inner_w,
                Fixed::ONE,
            ),
            Color::rgba(220, 215, 255, 24),
            Fixed::ZERO,
        );
    } else if look.sheen > 0 {
        let (hi_top, lo_bot, rim_hi, rim_lo) = match look.sheen {
            3 => (26u8, 22u8, 128u8, 72u8), // Glossy gold primary button
            2 => (16u8, 22u8, 68u8, 62u8),  // Panels, cards, secondary buttons
            _ => (10u8, 16u8, 40u8, 44u8),  // Subtle cards & quiet chips
        };
        // Smooth stepped upper specular light + lower grounding shade.
        for step in 0..3 {
            let h = (body.h * Fixed::from_int(step + 1) / Fixed::from_int(8)).max(Fixed::ONE);
            fill_linear(
                &mut *paint,
                transform,
                Rect::new(body.x + inset, body.y + Fixed::from_int(2), inner_w, h),
                Color::rgba(255, 250, 240, hi_top / 3),
                Fixed::ZERO,
            );
            fill_linear(
                &mut *paint,
                transform,
                Rect::new(
                    body.x + inset,
                    body.y + body.h - Fixed::from_int(2) - h,
                    inner_w,
                    h,
                ),
                Color::rgba(4, 3, 12, lo_bot / 3),
                Fixed::ZERO,
            );
        }
        // Machined inner bevel lines: bright top catch-light + dark bottom undercut.
        fill_linear(
            &mut *paint,
            transform,
            Rect::new(
                body.x + inset,
                body.y + Fixed::from_int(look.border.max(1)),
                inner_w,
                Fixed::ONE,
            ),
            Color::rgba(255, 252, 242, rim_hi),
            Fixed::ZERO,
        );
        fill_linear(
            &mut *paint,
            transform,
            Rect::new(
                body.x + inset,
                body.y + body.h - Fixed::from_int(look.border.max(1) + 1),
                inner_w,
                Fixed::ONE,
            ),
            Color::rgba(0, 0, 0, rim_lo),
            Fixed::ZERO,
        );
    }

    // 10. Machined inner frame groove + subtle metallic corner rivets on panels & plates.
    if look.rivets && body.w >= Fixed::from_int(80) && body.h >= Fixed::from_int(44) {
        let groove = Rect::new(
            body.x + Fixed::from_int(4),
            body.y + Fixed::from_int(4),
            body.w - Fixed::from_int(8),
            body.h - Fixed::from_int(8),
        );
        stroke_linear(
            &mut *paint,
            transform,
            groove,
            Color::rgba(210, 205, 250, 22),
            Fixed::ONE,
            (radius - Fixed::from_int(3)).max(Fixed::from_int(2)),
        );
        let pin = Fixed::from_int(3);
        let pad = Fixed::from_int(8);
        let corners = [
            (body.x + pad, body.y + pad),
            (body.x + body.w - pad - pin, body.y + pad),
            (body.x + pad, body.y + body.h - pad - pin),
            (body.x + body.w - pad - pin, body.y + body.h - pad - pin),
        ];
        for (rx, ry) in corners {
            fill_linear(
                &mut *paint,
                transform,
                Rect::new(rx, ry + Fixed::ONE, pin, pin),
                Color::rgba(0, 0, 0, 120),
                Fixed::ONE,
            );
            fill_linear(
                &mut *paint,
                transform,
                Rect::new(rx, ry, pin, pin),
                alpha(edge, 145),
                Fixed::ONE,
            );
            fill_linear(
                &mut *paint,
                transform,
                Rect::new(rx, ry, Fixed::ONE, Fixed::ONE),
                Color::rgba(255, 252, 240, 160),
                Fixed::ZERO,
            );
        }
    }

    // 11. Outer metallic bevel border.
    stroke_linear(
        &mut *paint,
        transform,
        body,
        edge,
        Fixed::from_int(look.border),
        radius,
    );
}

/// Backdrop layers that never change between frames, baked once per frame
/// size: the four warm glow washes and the twenty vignette bands. Together
/// they are most of a menu frame's fill cost, and both are pure functions of
/// the frame size, so they are rasterised once and blitted after that. The
/// glow still breathes and trails the pointer, because the baked layer is
/// blitted scaled and offset rather than redrawn.
struct BackdropLayers {
    size: (u16, u16),
    glow: Layer,
    shafts: Layer,
    vignette: Option<Texture<'static>>,
}

impl BackdropLayers {
    const EMPTY: Self = Self {
        size: (0, 0),
        glow: Layer::Unavailable,
        shafts: Layer::Unavailable,
        vignette: None,
    };

    fn bake(size: (u16, u16), warm: Color) -> Self {
        Self {
            size,
            glow: bake_glow(size, warm),
            shafts: bake_shafts(size),
            vignette: bake_vignette(size),
        }
    }
}

thread_local! {
    static LAYERS: RefCell<BackdropLayers> = const { RefCell::new(BackdropLayers::EMPTY) };
}

/// Largest glow layer, as a percentage of the frame. The baked texture covers
/// exactly this rect at `grow == 100`; breathing scales the blit around it.
const GLOW_PERCENT: i32 = 62;
/// Eight thin washes instead of four thick ones: with linear alpha each step
/// adds ~1/255, so the halo reads as a soft bloom without concentric banding.
const GLOW_WASHES: [(i32, u8); 8] = [
    (62, 3),
    (54, 4),
    (46, 5),
    (38, 6),
    (30, 7),
    (22, 8),
    (14, 9),
    (8, 10),
];
const VIGNETTE_BANDS: i32 = 5;
/// The light shaft: five fixed bands, each `SHAFT_WIDTH` wide, that slide
/// across the frame together.
const SHAFT_BANDS: [(i32, u8); 5] = [(0, 4), (40, 6), (90, 8), (150, 6), (220, 4)];
const SHAFT_WIDTH: i32 = 40;
const SHAFT_SPAN: i32 = 260;

/// The alpha a wash of `a` actually lands at. The backdrop draws with
/// [`fill_linear`] / [`line_linear`] (`opa: 255`), so a wash lands at `a`
/// itself. Baking has to use the same number or the cached layers come out
/// stronger than the live ones they replace.
fn wash_alpha(a: u8) -> u8 {
    a
}

/// `extent` scaled by `percent` and then by `grow`, a percentage around 100.
///
/// The two factors are folded before they touch the extent. A Q24.8 `Fixed`
/// has eight fractional bits, so a pixel-sized extent times a whole-number
/// percent overflows its `i32` past a few hundred pixels and wraps: at 1320
/// wide the title glow came out with a negative width, which the web canvas
/// rejects, and every frame failed.
fn scaled(extent: Fixed, percent: i32, grow: Fixed) -> Fixed {
    extent * (Fixed::from_ratio(percent, 100) * grow / Fixed::from_int(100))
}

/// A baked backdrop layer. `Blank` means it rasterised to nothing visible, so
/// the frame can skip it rather than pay for a no-op.
enum Layer {
    Baked(Texture<'static>),
    Blank,
    Unavailable,
}

impl Layer {
    fn from_texture(texture: Option<Texture<'static>>, blank: bool) -> Self {
        match texture {
            Some(texture) => Self::Baked(texture),
            None if blank => Self::Blank,
            None => Self::Unavailable,
        }
    }
}

/// Rasterise the light shaft's bands into one transparent strip.
fn bake_shafts(size: (u16, u16)) -> Layer {
    let h = usize::from(size.1);
    let w = SHAFT_SPAN as usize;
    if h == 0 {
        return Layer::Unavailable;
    }
    let mut px = vec![0u8; w * h * 4];
    let mut visible = false;
    for (offset, a) in SHAFT_BANDS {
        let a = wash_alpha(a);
        visible |= a > 0;
        for y in 0..h {
            for x in offset as usize..(offset + SHAFT_WIDTH) as usize {
                let i = (y * w + x) * 4;
                px[i..i + 4].copy_from_slice(&[255, 240, 200, a]);
            }
        }
    }
    Layer::from_texture(
        Texture::from_vec(px, w as u16, size.1, ColorFormat::RGBA8888).ok(),
        !visible,
    )
}

/// Rasterise the glow washes into a transparent texture at `grow == 100`.
fn bake_glow(size: (u16, u16), warm: Color) -> Layer {
    let (vw, vh) = (f32::from(size.0), f32::from(size.1));
    let (gw, gh) = (
        vw * GLOW_PERCENT as f32 / 100.0,
        vh * GLOW_PERCENT as f32 / 100.0,
    );
    let (tw, th) = (gw.ceil() as usize, gh.ceil() as usize);
    if tw == 0 || th == 0 || tw > u16::MAX as usize || th > u16::MAX as usize {
        return Layer::Unavailable;
    }
    let mut px = vec![0u8; tw * th * 4];
    let (cx, cy) = (gw / 2.0, gh / 2.0);
    let mut visible = false;
    for (percent, a) in GLOW_WASHES {
        let a = wash_alpha(a);
        visible |= a > 0;
        let (lw, lh) = (vw * percent as f32 / 100.0, vh * percent as f32 / 100.0);
        let r = lh / 2.0;
        let (hx, hy) = (lw / 2.0 - r, lh / 2.0 - r);
        let wash = f32::from(a) / 255.0;
        for y in 0..th {
            for x in 0..tw {
                // Rounded-box signed distance: 0.5 - d is the pixel coverage.
                let qx = (x as f32 + 0.5 - cx).abs() - hx;
                let qy = (y as f32 + 0.5 - cy).abs() - hy;
                let d = (qx.max(0.0) * qx.max(0.0) + qy.max(0.0) * qy.max(0.0)).sqrt()
                    + qx.max(qy).min(0.0)
                    - r;
                let cover = (0.5 - d).clamp(0.0, 1.0);
                if cover <= 0.0 {
                    continue;
                }
                let src_a = wash * cover;
                let i = (y * tw + x) * 4;
                let dst_a = f32::from(px[i + 3]) / 255.0;
                let out_a = src_a + dst_a * (1.0 - src_a);
                for (c, channel) in [warm.r, warm.g, warm.b].into_iter().enumerate() {
                    let src = f32::from(channel) * src_a;
                    let dst = f32::from(px[i + c]) * dst_a * (1.0 - src_a);
                    px[i + c] = ((src + dst) / out_a).round().clamp(0.0, 255.0) as u8;
                }
                px[i + 3] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    Layer::from_texture(
        Texture::from_vec(px, tw as u16, th as u16, ColorFormat::RGBA8888).ok(),
        !visible,
    )
}

/// Rasterise the vignette into a transparent black texture. Every band is a
/// flat black wash, so a pixel's alpha is one minus the product of the
/// (1 - a) of every band that covers it, counted once per edge. The product
/// runs in f32: twenty truncating integer steps drift far enough to darken
/// the corners visibly.
fn bake_vignette(size: (u16, u16)) -> Option<Texture<'static>> {
    let (w, h) = (usize::from(size.0), usize::from(size.1));
    if w == 0 || h == 0 {
        return None;
    }
    let mut px = vec![0u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let mut keep = 1.0f32;
            for band in 0..VIGNETTE_BANDS {
                let reach = (band * 22 + 14) as usize;
                let wash = 1.0 - f32::from(wash_alpha((10 + band * 7) as u8)) / 255.0;
                if y < reach {
                    keep *= wash;
                }
                if y + reach >= h {
                    keep *= wash;
                }
                if x < reach {
                    keep *= wash;
                }
                if x + reach >= w {
                    keep *= wash;
                }
            }
            px[(y * w + x) * 4 + 3] = ((1.0 - keep) * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }
    Texture::from_vec(px, size.0, size.1, ColorFormat::RGBA8888).ok()
}

/// Blit the baked glow, scaled by `grow` (percent) and centred on `(gx, gy)`.
/// Returns false when the cache cannot serve this frame, so the caller can
/// fall back to drawing the washes directly.
fn blit_glow(
    paint: &mut PaintCtx<'_>,
    transform: Transform,
    view: Rect,
    warm: Color,
    grow: Fixed,
    gx: Fixed,
    gy: Fixed,
) -> bool {
    if !matches!(
        transform.classify(),
        TransformClass::Identity | TransformClass::Translate
    ) {
        return false;
    }
    let size = frame_size(view);
    let w = scaled(view.w, GLOW_PERCENT, grow);
    let h = scaled(view.h, GLOW_PERCENT, grow);
    LAYERS.with(|cell| {
        let mut layers = cell.borrow_mut();
        if layers.size != size {
            *layers = BackdropLayers::bake(size, warm);
        }
        let layer = match &layers.glow {
            Layer::Baked(layer) => layer,
            Layer::Blank => return true,
            Layer::Unavailable => return false,
        };
        paint.draw(&DrawCommand::Blit {
            pos: Point::new(gx - w / 2, gy - h / 2),
            size: Point::new(w, h),
            transform,
            quad: None,
            texture: layer,
            opa: 255,
            radius: Fixed::ZERO,
            composite: CompositeMode::SourceOver,
        });
        true
    })
}

/// Blit the baked light shaft at the sweep position. See [`blit_glow`].
fn blit_shafts(
    paint: &mut PaintCtx<'_>,
    transform: Transform,
    view: Rect,
    warm: Color,
    sx: Fixed,
) -> bool {
    if !matches!(
        transform.classify(),
        TransformClass::Identity | TransformClass::Translate
    ) {
        return false;
    }
    let size = frame_size(view);
    LAYERS.with(|cell| {
        let mut layers = cell.borrow_mut();
        if layers.size != size {
            *layers = BackdropLayers::bake(size, warm);
        }
        let layer = match &layers.shafts {
            Layer::Baked(layer) => layer,
            Layer::Blank => return true,
            Layer::Unavailable => return false,
        };
        paint.draw(&DrawCommand::Blit {
            pos: Point::new(sx, view.y),
            size: Point::new(Fixed::from_int(SHAFT_SPAN), view.h),
            transform,
            quad: None,
            texture: layer,
            opa: 255,
            radius: Fixed::ZERO,
            composite: CompositeMode::SourceOver,
        });
        true
    })
}

/// Blit the baked vignette over the frame. See [`blit_glow`] for the fallback.
fn blit_vignette(paint: &mut PaintCtx<'_>, transform: Transform, view: Rect, warm: Color) -> bool {
    if !matches!(
        transform.classify(),
        TransformClass::Identity | TransformClass::Translate
    ) {
        return false;
    }
    let size = frame_size(view);
    LAYERS.with(|cell| {
        let mut layers = cell.borrow_mut();
        if layers.size != size {
            *layers = BackdropLayers::bake(size, warm);
        }
        let Some(layer) = layers.vignette.as_ref() else {
            return false;
        };
        paint.draw(&DrawCommand::Blit {
            pos: Point::new(view.x, view.y),
            size: Point::new(view.w, view.h),
            transform,
            quad: None,
            texture: layer,
            opa: 255,
            radius: Fixed::ZERO,
            composite: CompositeMode::SourceOver,
        });
        true
    })
}

/// Cache key: the frame size in whole pixels, clamped to the texture range.
fn frame_size(view: Rect) -> (u16, u16) {
    (
        view.w.to_int().clamp(1, i32::from(u16::MAX)) as u16,
        view.h.to_int().clamp(1, i32::from(u16::MAX)) as u16,
    )
}

#[view(component = Backdrop, name = "Backdrop", priority = 60)]
pub fn paint_backdrop(
    backdrop: component!(),
    game: model!(component.game, watch(revision)),
    theme: res!(Theme),
    paint: paint!(),
) {
    let view = paint.rect();
    let transform = paint.transform();
    let (clock, pointer, present) = (
        game.clock_ms,
        game.input.pointer,
        game.input.pointer_present,
    );
    let cx = view.x + view.w / 2;
    let cy = view.y + view.h / 2;
    // Where the pointer sits in the frame, -1..1 on each axis.
    let (lean_x, lean_y) = if present {
        (
            ((pointer[0] - cx) / (view.w / 2)).clamp(-Fixed::ONE, Fixed::ONE),
            ((pointer[1] - cy) / (view.h / 2)).clamp(-Fixed::ONE, Fixed::ONE),
        )
    } else {
        (Fixed::ZERO, Fixed::ZERO)
    };
    let warm = theme.resolve(ColorToken::Primary);

    fill(
        &mut *paint,
        transform,
        view,
        theme.resolve(ColorToken::Surface),
        Fixed::ZERO,
    );

    // Floor grid: slides against the pointer, stronger toward the frame edge.
    const STEP: i32 = 48;
    let drift_x = -lean_x * Fixed::from_int(14);
    let drift_y = -lean_y * Fixed::from_int(9);
    let mut x =
        view.x + Fixed::from_int(view.w.to_int() % STEP / 2) + drift_x - Fixed::from_int(STEP);
    while x <= view.x + view.w + Fixed::from_int(STEP) {
        let far = ((x - cx).abs() / (view.w / 2)).to_int().clamp(0, 100);
        line_linear(
            &mut *paint,
            transform,
            Point::new(x, view.y),
            Point::new(x, view.y + view.h),
            Color::rgba(255, 255, 255, (5 + far * 13 / 100) as u8),
            Fixed::ONE,
        );
        x += Fixed::from_int(STEP);
    }
    let mut y =
        view.y + Fixed::from_int(view.h.to_int() % STEP / 2) + drift_y - Fixed::from_int(STEP);
    while y <= view.y + view.h + Fixed::from_int(STEP) {
        let far = ((y - cy).abs() / (view.h / 2)).to_int().clamp(0, 100);
        line_linear(
            &mut *paint,
            transform,
            Point::new(view.x, y),
            Point::new(view.x + view.w, y),
            Color::rgba(255, 255, 255, (5 + far * 13 / 100) as u8),
            Fixed::ONE,
        );
        y += Fixed::from_int(STEP);
    }

    // Warm glow behind the content: it breathes, and trails the pointer.
    if backdrop.glow {
        let breath = Fixed::sin_rad(Fixed::PI * 2 * Fixed::from_ratio((clock % 5200) as i32, 5200));
        let grow = Fixed::from_int(100) + breath * Fixed::from_int(3);
        let gx = cx + lean_x * Fixed::from_int(22);
        let gy = cy + lean_y * Fixed::from_int(12);
        if !blit_glow(&mut *paint, transform, view, warm, grow, gx, gy) {
            for (percent, a) in GLOW_WASHES {
                let w = scaled(view.w, percent, grow);
                let h = scaled(view.h, percent, grow);
                fill_linear(
                    &mut *paint,
                    transform,
                    Rect::new(gx - w / 2, gy - h / 2, w, h),
                    alpha(warm, a),
                    h / 2,
                );
            }
        }
    }

    // Embers: motes rising from the floor, pushed aside by the pointer.
    let span = (view.h.to_int() + 40) as u64;
    for i in 0..40i32 {
        let seed = (i as u64).wrapping_mul(7919).wrapping_add(104_729);
        let speed = 10 + seed % 23;
        let rise = ((clock / 1000).wrapping_mul(speed).wrapping_add(seed % 977) % span) as i32;
        let sway = Fixed::sin_rad(
            Fixed::PI * 2 * Fixed::from_ratio((clock % 4000) as i32, 4000)
                + Fixed::from_int(i * 13),
        ) * Fixed::from_int(10);
        let mut ex = view.x + view.w * Fixed::from_ratio(((seed >> 8) % 1000) as i32, 1000) + sway;
        let mut ey = view.y + view.h - Fixed::from_int(rise);
        if present {
            let (dx, dy) = (ex - pointer[0], ey - pointer[1]);
            let reach = Fixed::from_int(120);
            let d2 = dx * dx + dy * dy;
            if d2 < reach * reach {
                let d = d2.sqrt().max(Fixed::ONE);
                let push = (Fixed::ONE - d / reach) * Fixed::from_int(26);
                ex += dx / d * push;
                ey += dy / d * push;
            }
        }
        let twinkle = Fixed::sin_rad(
            Fixed::PI * 2 * Fixed::from_ratio(((clock + seed * 37) % 1900) as i32, 1900),
        );
        let size = Fixed::from_int(2 + (seed % 3) as i32);
        let a = (Fixed::from_int(80) + twinkle * Fixed::from_int(50))
            .to_int()
            .clamp(20, 140) as u8;
        fill_linear(
            &mut *paint,
            transform,
            Rect::new(ex, ey, size, size),
            alpha(warm, a),
            size / 2,
        );
    }

    // A slow shaft of light crossing the floor, left to right.
    let sweep = Fixed::from_ratio((clock % 9000) as i32, 9000);
    let sx = view.x - Fixed::from_int(260) + (view.w + Fixed::from_int(520)) * sweep;
    if !blit_shafts(&mut *paint, transform, view, warm, sx) {
        for (offset, a) in SHAFT_BANDS {
            fill_linear(
                &mut *paint,
                transform,
                Rect::new(
                    sx + Fixed::from_int(offset),
                    view.y,
                    Fixed::from_int(SHAFT_WIDTH),
                    view.h,
                ),
                Color::rgba(255, 240, 200, a),
                Fixed::ZERO,
            );
        }
    }

    // Vignette: dark bands stacking toward the four edges, so the corners
    // come out darkest.
    if !blit_vignette(&mut *paint, transform, view, warm) {
        for band in 0..VIGNETTE_BANDS {
            let thickness = Fixed::from_int(band * 22 + 14);
            let shade = Color::rgba(0, 0, 0, (10 + band * 7) as u8);
            fill_linear(
                &mut *paint,
                transform,
                Rect::new(view.x, view.y, view.w, thickness),
                shade,
                Fixed::ZERO,
            );
            fill_linear(
                &mut *paint,
                transform,
                Rect::new(view.x, view.y + view.h - thickness, view.w, thickness),
                shade,
                Fixed::ZERO,
            );
            fill_linear(
                &mut *paint,
                transform,
                Rect::new(view.x, view.y, thickness, view.h),
                shade,
                Fixed::ZERO,
            );
            fill_linear(
                &mut *paint,
                transform,
                Rect::new(view.x + view.w - thickness, view.y, thickness, view.h),
                shade,
                Fixed::ZERO,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A percentage of a frame extent has to stay a percentage at every frame
    /// size. The plain `extent * percent` form wrapped past a few hundred
    /// pixels and came out negative at 1320 wide.
    #[test]
    fn a_percentage_of_a_frame_extent_survives_wide_frames() {
        for width in [320, 400, 720, 1280, 1300, 1320, 1920, 2560, 3840, 5120] {
            for grow in [
                Fixed::from_int(97),
                Fixed::from_int(100),
                Fixed::from_int(103),
            ] {
                let extent = Fixed::from_int(width);
                let got = scaled(extent, GLOW_PERCENT, grow);
                let want = f64::from(width) * f64::from(GLOW_PERCENT) / 100.0
                    * grow.to_f32() as f64
                    / 100.0;
                assert!(
                    got > Fixed::ZERO,
                    "{width} wide at {grow:?} scaled to {got:?}"
                );
                let drift = (f64::from(got.to_f32()) - want).abs();
                assert!(drift <= 0.02 * want, "{width} wide: {got:?} vs {want}");
            }
        }
    }
}
