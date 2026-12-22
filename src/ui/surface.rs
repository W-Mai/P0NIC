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
use mirui::ui::widgets::ProgressBar;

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
    /// Tactical notification banner (loot pickups, merges, elemental reactions):
    /// chamfered brushed-steel plate with glowing top LED + left status pillar.
    Toast,
    /// Compact machined hardware badge / status pill (buffs, set counters, synergy tags).
    Badge,
    /// Critical danger alert banner with diagonal hazard-stripe chrome & rivets.
    Alert,
}

/// Which seamless pixel-art `.mirx` pattern tiles inside a [`Surface`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ChromeKind {
    None,
    Steel,
    Pcb,
    Hazard,
    Gold,
}

/// The lighting and material parameters a skin resolves to.
struct Look {
    tone: ColorToken,
    edge: ColorToken,
    /// Whether `accent` replaces the edge colour.
    accent_edge: bool,
    /// Whether `accent` draws pixel-stepped selection corner brackets.
    accent_glow: bool,
    /// Whether `accent` paints a top-edge metallic header stripe & tint wash.
    accent_band: bool,
    /// Whether `accent` draws a bold 4px left vertical status LED pillar + wash.
    left_pillar: bool,
    /// Carved inset well (inverted top-dark / bottom-light bevel).
    recessed: bool,
    /// Corner metallic pixel brackets & rivets on large panels and HUD plates.
    rivets: bool,
    /// Seamless pixel-art `.mirx` surface texture tiled at integer pixel scale.
    chrome: ChromeKind,
    /// Pixel-stepped chamfer notch in pixels (`0`, `2`, or `4`). Zero smooth curves!
    notch: i32,
    /// Edge width in pixels (always crisp integer 2px on arcade hardware).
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
        left_pillar: false,
        recessed: false,
        rivets: false,
        chrome: ChromeKind::None,
        notch: 0,
        border: 2,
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
            chrome: ChromeKind::Steel,
            notch: 4,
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
            chrome: ChromeKind::Steel,
            notch: 4,
            border: 2,
            lift: 4,
            sheen: 2,
            ..plain
        },
        Skin::Well => Look {
            tone: theme::TRACK,
            edge: theme::EDGE_SOFT,
            recessed: true,
            chrome: ChromeKind::Steel,
            notch: 2,
            border: 2,
            ..plain
        },
        Skin::Card => Look {
            tone: theme::CARD,
            edge: theme::EDGE,
            chrome: ChromeKind::Pcb,
            notch: 2,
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
            chrome: ChromeKind::Pcb,
            notch: 2,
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
            chrome: ChromeKind::Steel,
            notch: 2,
            border: 1,
            ..plain
        },
        Skin::Rarity => Look {
            tone: theme::CARD,
            accent_edge: true,
            accent_band: true,
            chrome: ChromeKind::Pcb,
            notch: 2,
            border: 2,
            lift: 2,
            sheen: 2,
            interactive: true,
            ..plain
        },
        Skin::Primary => Look {
            tone: ColorToken::Primary,
            edge: theme::PRIMARY_EDGE,
            chrome: ChromeKind::Gold,
            notch: 2,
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
            chrome: ChromeKind::Steel,
            notch: 2,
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
            notch: 0,
            border: 1,
            lip: 2,
            sheen: 1,
            interactive: true,
            ..plain
        },
        Skin::Key => Look {
            tone: theme::KEYCAP,
            edge: theme::EDGE,
            notch: 0,
            border: 1,
            lip: 2,
            sheen: 2,
            ..plain
        },
        Skin::KeyOnPrimary => Look {
            tone: theme::PRIMARY_EDGE,
            edge: theme::PRIMARY_EDGE,
            notch: 0,
            border: 1,
            lip: 2,
            sheen: 1,
            ..plain
        },
        Skin::Stat => Look {
            tone: theme::CARD,
            edge: theme::EDGE_SOFT,
            chrome: ChromeKind::Steel,
            notch: 2,
            border: 1,
            lift: 1,
            sheen: 1,
            ..plain
        },
        Skin::Plate => Look {
            tone: theme::PLATE,
            edge: theme::EDGE,
            rivets: true,
            chrome: ChromeKind::Steel,
            notch: 2,
            border: 2,
            lift: 2,
            sheen: 2,
            ..plain
        },
        Skin::Slot => Look {
            tone: theme::PLATE,
            accent_edge: true,
            accent_band: true,
            chrome: ChromeKind::Pcb,
            notch: 2,
            border: 2,
            lift: 1,
            sheen: 1,
            ..plain
        },
        Skin::Toast => Look {
            tone: theme::PLATE,
            edge: theme::EDGE,
            chrome: ChromeKind::Steel,
            notch: 2,
            border: 2,
            lift: 3,
            sheen: 2,
            ..plain
        },
        Skin::Badge => Look {
            tone: theme::CARD,
            accent_edge: true,
            chrome: ChromeKind::Steel,
            notch: 0,
            border: 1,
            lift: 1,
            lip: 1,
            sheen: 2,
            ..plain
        },
        Skin::Alert => Look {
            tone: ColorToken::SurfaceVariant,
            accent_edge: true,
            accent_band: true,
            left_pillar: true,
            rivets: true,
            chrome: ChromeKind::Hazard,
            notch: 2,
            border: 2,
            lift: 3,
            sheen: 2,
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

/// Fill a pixel-stepped chamfered rectangle using strictly axis-aligned zero-radius
/// rects so every corner is a razor-sharp 16-bit pixel stair-step with zero arc blur.
fn pixel_box_fill(
    paint: &mut PaintCtx<'_>,
    transform: Transform,
    r: Rect,
    notch: i32,
    color: Color,
) {
    if color.a == 0 || r.w <= Fixed::ZERO || r.h <= Fixed::ZERO {
        return;
    }
    let n = notch
        .min((r.w.to_int() / 3).max(0))
        .min((r.h.to_int() / 3).max(0));
    if n <= 0 {
        fill_linear(paint, transform, r, color, Fixed::ZERO);
        return;
    }
    let nf = Fixed::from_int(n);
    // Top & bottom inset strips + full-width middle body (non-overlapping so translucent
    // plates like `Skin::Plate` never double-blend at the corners!).
    fill_linear(
        paint,
        transform,
        Rect::new(r.x + nf, r.y, (r.w - nf * 2).max(Fixed::ONE), nf),
        color,
        Fixed::ZERO,
    );
    fill_linear(
        paint,
        transform,
        Rect::new(r.x, r.y + nf, r.w, (r.h - nf * 2).max(Fixed::ONE)),
        color,
        Fixed::ZERO,
    );
    fill_linear(
        paint,
        transform,
        Rect::new(r.x + nf, r.y + r.h - nf, (r.w - nf * 2).max(Fixed::ONE), nf),
        color,
        Fixed::ZERO,
    );
    // Extra 2px intermediate stair-step on 4px chamfered panels/hero frames.
    if n >= 4 {
        let s = Fixed::from_int(2);
        let top_y = r.y + s;
        let bot_y = r.y + r.h - nf;
        fill_linear(
            paint,
            transform,
            Rect::new(r.x + s, top_y, s, s),
            color,
            Fixed::ZERO,
        );
        fill_linear(
            paint,
            transform,
            Rect::new(r.x + r.w - nf, top_y, s, s),
            color,
            Fixed::ZERO,
        );
        fill_linear(
            paint,
            transform,
            Rect::new(r.x + s, bot_y, s, s),
            color,
            Fixed::ZERO,
        );
        fill_linear(
            paint,
            transform,
            Rect::new(r.x + r.w - nf, bot_y, s, s),
            color,
            Fixed::ZERO,
        );
    }
}

/// Stroke a pixel-stepped chamfered border using strictly integer pixel strips.
fn pixel_box_border(
    paint: &mut PaintCtx<'_>,
    transform: Transform,
    r: Rect,
    notch: i32,
    thick: i32,
    color: Color,
) {
    if color.a == 0 || r.w <= Fixed::from_int(2) || r.h <= Fixed::from_int(2) {
        return;
    }
    let t = Fixed::from_int(thick.max(1));
    let n = notch
        .min((r.w.to_int() / 3).max(0))
        .min((r.h.to_int() / 3).max(0));
    if n <= 0 {
        stroke_linear(paint, transform, r, color, t, Fixed::ZERO);
        return;
    }
    let nf = Fixed::from_int(n);
    let h_span = (r.w - nf * 2).max(Fixed::ONE);
    let v_span = (r.h - nf * 2).max(Fixed::ONE);
    // Top, bottom, left, right straight border segments.
    fill_linear(
        paint,
        transform,
        Rect::new(r.x + nf, r.y, h_span, t),
        color,
        Fixed::ZERO,
    );
    fill_linear(
        paint,
        transform,
        Rect::new(r.x + nf, r.y + r.h - t, h_span, t),
        color,
        Fixed::ZERO,
    );
    fill_linear(
        paint,
        transform,
        Rect::new(r.x, r.y + nf, t, v_span),
        color,
        Fixed::ZERO,
    );
    fill_linear(
        paint,
        transform,
        Rect::new(r.x + r.w - t, r.y + nf, t, v_span),
        color,
        Fixed::ZERO,
    );
    // Diagonal pixel stair blocks linking edges cleanly around all 4 chamfered corners.
    let s = Fixed::from_int(2).max(t);
    let step = Fixed::from_int(2).min(nf);
    let far_x = r.x + r.w - step - s;
    let far_y = r.y + r.h - step - s;
    fill_linear(
        paint,
        transform,
        Rect::new(r.x + step, r.y + step, s, s),
        color,
        Fixed::ZERO,
    );
    fill_linear(
        paint,
        transform,
        Rect::new(far_x, r.y + step, s, s),
        color,
        Fixed::ZERO,
    );
    fill_linear(
        paint,
        transform,
        Rect::new(r.x + step, far_y, s, s),
        color,
        Fixed::ZERO,
    );
    fill_linear(
        paint,
        transform,
        Rect::new(far_x, far_y, s, s),
        color,
        Fixed::ZERO,
    );
}

/// Tile a seamless pixel-art `.mirx` UI chrome pattern inside `body` at crisp
/// exact integer pixel scale, using zero-copy row slices so short cards (`40..60px`)
/// and residual panel strips stay 1:1 pixel-crisp from edge to edge with zero squash!
fn tile_ui_chrome(
    paint: &mut PaintCtx<'_>,
    transform: Transform,
    body: Rect,
    chrome: ChromeKind,
    inset: i32,
) {
    let idx = match chrome {
        ChromeKind::None => return,
        ChromeKind::Steel => crate::materials::UI_CHROME_STEEL,
        ChromeKind::Pcb => crate::materials::UI_CHROME_PCB,
        ChromeKind::Hazard => crate::materials::UI_CHROME_HAZARD,
        ChromeKind::Gold => crate::materials::UI_CHROME_GOLD,
    };
    let ins = Fixed::from_int(inset.max(2));
    let x0 = (body.x + ins).floor().to_int();
    let y0 = (body.y + ins).floor().to_int();
    let x1 = (body.x + body.w - ins).ceil().to_int();
    let y1 = (body.y + body.h - ins).ceil().to_int();
    let avail_w = x1 - x0;
    let avail_h = y1 - y0;
    if avail_w < 24 || avail_h < 14 {
        return;
    }
    let dims =
        crate::materials::with_ui_chrome(idx, |t| (i32::from(t.width()), i32::from(t.height())));
    let Some((tw0, th0)) = dims else {
        return;
    };
    if tw0 <= 0 || th0 <= 0 {
        return;
    }
    // Use exact 2x nearest-neighbor pixel scale on large panels so UI grain
    // matches the 2x voxel world pixel grid; 1x on cards/buttons/slots.
    let scale = if avail_w >= tw0 * 3 && avail_h >= th0 * 2 {
        2
    } else {
        1
    };
    let tw = tw0 * scale;
    let th = th0 * scale;
    let cols = (avail_w / tw).clamp(1, 16);
    let draw_w = avail_w.min(tw);
    let ox = if avail_w >= tw {
        x0 + (avail_w - cols * tw) / 2
    } else {
        x0
    };
    let full_rows = (avail_h / th).min(10);
    let rem_h = (avail_h - full_rows * th).max(0);

    if full_rows > 0 {
        crate::materials::with_ui_chrome(idx, |tex| {
            let size = Point::new(Fixed::from_int(draw_w), Fixed::from_int(th));
            for row in 0..full_rows {
                let py = Fixed::from_int(y0 + row * th);
                for col in 0..cols {
                    paint.draw(&DrawCommand::Blit {
                        pos: Point::new(Fixed::from_int(ox + col * tw), py),
                        size,
                        transform,
                        quad: None,
                        texture: tex,
                        src_rect: None,
                        opa: 255,
                        radius: Fixed::ZERO,
                        composite: CompositeMode::SourceOver,
                    });
                }
            }
        });
    }
    if rem_h >= 6 {
        let src_rows = ((rem_h + scale - 1) / scale).clamp(1, th0) as u16;
        let actual_h = (i32::from(src_rows) * scale).min(rem_h);
        let py = Fixed::from_int(y0 + full_rows * th);
        let size = Point::new(Fixed::from_int(draw_w), Fixed::from_int(actual_h));
        crate::materials::with_ui_chrome_slice(idx, src_rows, |slice_tex| {
            for col in 0..cols {
                paint.draw(&DrawCommand::Blit {
                    pos: Point::new(Fixed::from_int(ox + col * tw), py),
                    size,
                    transform,
                    quad: None,
                    texture: slice_tex,
                    src_rect: None,
                    opa: 255,
                    radius: Fixed::ZERO,
                    composite: CompositeMode::SourceOver,
                });
            }
        });
    }
}

#[view(component = Surface, name = "Surface", priority = 60)]
pub fn paint_surface(surface: component!(), theme: res!(Theme), paint: paint!()) {
    paint_skin(surface, &theme, paint);
}

pub(super) fn paint_skin(surface: &Surface, theme: &Theme, paint: &mut PaintCtx<'_>) {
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
            .blend_with(Color::rgb(255, 250, 236), Fixed::from_f32(0.10))
    } else if pressed {
        scale(theme.resolve(look.tone), 86)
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
            .blend_with(Color::rgb(255, 252, 240), Fixed::from_f32(0.45))
    } else {
        theme.resolve_in(edge_token, state)
    };
    let full_lip = Fixed::from_int(look.lip);
    let lip = if pressed { Fixed::ZERO } else { full_lip };
    let press_sink = if pressed && look.lip > 0 {
        Fixed::from_int((look.lip / 2).max(2))
    } else {
        Fixed::ZERO
    };
    let body = Rect::new(
        rect.x.round(),
        (rect.y + press_sink).round(),
        rect.w.round().max(Fixed::ONE),
        (rect.h - lip - press_sink).round().max(Fixed::ONE),
    );
    let notch = look.notch;

    // 1. Crisp hard-edged 16-bit arcade pixel drop shadow (ZERO blurry web shadows!).
    let lift = look.lift + i32::from(hovered && !pressed);
    if lift > 0 && !look.recessed {
        let sx = Fixed::from_int((lift * 2).min(6));
        let sy = Fixed::from_int((lift * 2 + 2).min(8));
        pixel_box_fill(
            &mut *paint,
            transform,
            Rect::new(body.x + sx, body.y + sy, body.w, body.h + lip),
            notch,
            Color::rgba(4, 3, 12, 185),
        );
    }

    // 2. Crisp outer obsidian pixel keyline (1px on compact badges/chips, 2px on panels/cards).
    if !look.recessed && body.w >= Fixed::from_int(10) && body.h >= Fixed::from_int(10) {
        let k = if look.border <= 1 && notch == 0 { 1 } else { 2 };
        let kf = Fixed::from_int(k);
        let chassis = Rect::new(
            body.x - kf,
            body.y - kf,
            body.w + kf * 2,
            body.h + lip + kf * 2,
        );
        pixel_box_fill(
            &mut *paint,
            transform,
            chassis,
            notch + k,
            Color::rgba(6, 5, 16, 232),
        );
    }

    // 3. Mechanical arcade button / keycap solid extruded bottom lip.
    if lip > Fixed::ZERO {
        let lip_rect = Rect::new(
            body.x,
            body.y + Fixed::from_int(2),
            body.w,
            body.h + lip - Fixed::from_int(2),
        );
        pixel_box_fill(&mut *paint, transform, lip_rect, notch, scale(tone, 48));
    }

    // 4. Primary pixel-stepped body fill.
    pixel_box_fill(&mut *paint, transform, body, notch, tone);

    // 5. Crisp 1:1 / 2x tiled pixel-art `.mirx` cyber-steel / PCB / arcade-gold texture.
    tile_ui_chrome(&mut *paint, transform, body, look.chrome, notch.max(2) + 1);

    // 6. Crisp stepped accent header stripe & wash on highlighted/rarity cards & slots.
    let inner_ins = Fixed::from_int(notch.max(2));
    let inner_w = (body.w - inner_ins * 2).max(Fixed::ONE);
    if look.accent_band && body.h >= Fixed::from_int(20) {
        let accent = theme.resolve(surface.accent);
        let wash_h = (body.h * Fixed::from_ratio(28, 100))
            .min(Fixed::from_int(36))
            .round();
        fill_linear(
            &mut *paint,
            transform,
            Rect::new(
                body.x + inner_ins,
                body.y + Fixed::from_int(2),
                inner_w,
                wash_h,
            ),
            alpha(accent, if look.accent_glow { 28 } else { 18 }),
            Fixed::ZERO,
        );
        // Solid 2px crisp pixel accent LED bar across top edge.
        fill_linear(
            &mut *paint,
            transform,
            Rect::new(
                body.x + inner_ins,
                body.y + Fixed::from_int(2),
                inner_w,
                Fixed::from_int(2),
            ),
            alpha(accent, 215),
            Fixed::ZERO,
        );
    }
    if look.left_pillar && body.h >= Fixed::from_int(18) {
        let accent = theme.resolve(surface.accent);
        let ph = (body.h - Fixed::from_int(6)).max(Fixed::from_int(6));
        let py = body.y + Fixed::from_int(3);
        // Subtle left-side glowing accent wash behind badge/icon.
        let wash_w = (body.w / 4).min(Fixed::from_int(64)).round();
        fill_linear(
            &mut *paint,
            transform,
            Rect::new(body.x + Fixed::from_int(6), py, wash_w, ph),
            alpha(accent, 28),
            Fixed::ZERO,
        );
        // Bold 4px vertical glowing LED pillar + bright 1px specular spine.
        fill_linear(
            &mut *paint,
            transform,
            Rect::new(body.x + Fixed::from_int(2), py, Fixed::from_int(4), ph),
            alpha(accent, 240),
            Fixed::ZERO,
        );
        fill_linear(
            &mut *paint,
            transform,
            Rect::new(body.x + Fixed::from_int(2), py, Fixed::ONE, ph),
            Color::rgba(255, 252, 240, 175),
            Fixed::ZERO,
        );
        // Matching 2x6 decorative telemetry pip on right edge.
        let pip_h = ph.min(Fixed::from_int(10));
        fill_linear(
            &mut *paint,
            transform,
            Rect::new(
                body.x + body.w - Fixed::from_int(6),
                body.y + ((body.h - pip_h) / 2).round(),
                Fixed::from_int(2),
                pip_h,
            ),
            alpha(accent, 195),
            Fixed::ZERO,
        );
    }

    // 7. True 4-sided machined pixel bevel shading (top/left warm catchlight,
    // bottom/right cool undercut shadow, plus 3-band stepped vertical hardware sheen).
    let b_off = Fixed::from_int(look.border.max(1));
    let inner_h = (body.h - inner_ins * 2).max(Fixed::ONE);
    if look.recessed || (pressed && look.interactive) {
        // Carved 4-sided recessed well (or physically depressed arcade button):
        // dark top+left inner shadow and bright bottom+right catchlight rim.
        let top_shadow_h = if pressed { 2 } else { 4 };
        fill_linear(
            &mut *paint,
            transform,
            Rect::new(
                body.x + inner_ins,
                body.y + b_off,
                inner_w,
                Fixed::from_int(top_shadow_h),
            ),
            Color::rgba(0, 0, 0, if pressed { 128 } else { 108 }),
            Fixed::ZERO,
        );
        if body.h >= Fixed::from_int(18) {
            fill_linear(
                &mut *paint,
                transform,
                Rect::new(
                    body.x + b_off,
                    body.y + inner_ins,
                    Fixed::from_int(if pressed { 2 } else { 3 }),
                    inner_h,
                ),
                Color::rgba(0, 0, 0, if pressed { 96 } else { 76 }),
                Fixed::ZERO,
            );
            fill_linear(
                &mut *paint,
                transform,
                Rect::new(
                    body.x + body.w - b_off - Fixed::from_int(2),
                    body.y + inner_ins,
                    Fixed::from_int(2),
                    inner_h,
                ),
                Color::rgba(204, 212, 255, if pressed { 44 } else { 28 }),
                Fixed::ZERO,
            );
        }
        fill_linear(
            &mut *paint,
            transform,
            Rect::new(
                body.x + inner_ins,
                body.y + body.h - b_off - Fixed::from_int(2),
                inner_w,
                Fixed::from_int(2),
            ),
            Color::rgba(218, 224, 255, if pressed { 58 } else { 42 }),
            Fixed::ZERO,
        );
    } else if look.sheen > 0 {
        let (rim_hi, rim_lo, top_a, bot_a) = match look.sheen {
            3 => (192u8, 114u8, 38u8, 22u8), // Glossy gold arcade button
            2 => (108u8, 94u8, 20u8, 18u8),  // Hardware panels, cards & secondary buttons
            _ => (66u8, 72u8, 12u8, 12u8),   // Quiet chips & compact slots
        };
        // Top 2px sunlit catchlight + left 2px vertical directional catchlight.
        fill_linear(
            &mut *paint,
            transform,
            Rect::new(
                body.x + inner_ins,
                body.y + b_off,
                inner_w,
                Fixed::from_int(2),
            ),
            Color::rgba(255, 252, 236, rim_hi),
            Fixed::ZERO,
        );
        if body.h >= Fixed::from_int(18) {
            fill_linear(
                &mut *paint,
                transform,
                Rect::new(
                    body.x + b_off,
                    body.y + inner_ins,
                    Fixed::from_int(2),
                    inner_h,
                ),
                Color::rgba(255, 250, 234, ((u16::from(rim_hi) * 65) / 100) as u8),
                Fixed::ZERO,
            );
            fill_linear(
                &mut *paint,
                transform,
                Rect::new(
                    body.x + body.w - b_off - Fixed::from_int(2),
                    body.y + inner_ins,
                    Fixed::from_int(2),
                    inner_h,
                ),
                Color::rgba(4, 3, 14, ((u16::from(rim_lo) * 78) / 100) as u8),
                Fixed::ZERO,
            );
        }
        // 3-band stepped vertical hardware body shading (upper sheen + lower grounded shade).
        if body.h >= Fixed::from_int(24) {
            let band_h = (body.h / 4).min(Fixed::from_int(16)).round();
            fill_linear(
                &mut *paint,
                transform,
                Rect::new(
                    body.x + inner_ins,
                    body.y + b_off + Fixed::from_int(2),
                    inner_w,
                    band_h,
                ),
                Color::rgba(255, 250, 236, top_a),
                Fixed::ZERO,
            );
            fill_linear(
                &mut *paint,
                transform,
                Rect::new(
                    body.x + inner_ins,
                    body.y + body.h - b_off - Fixed::from_int(2) - band_h,
                    inner_w,
                    band_h,
                ),
                Color::rgba(4, 3, 16, bot_a),
                Fixed::ZERO,
            );
        }
        // Bottom 2px deep undercut shadow.
        fill_linear(
            &mut *paint,
            transform,
            Rect::new(
                body.x + inner_ins,
                body.y + body.h - b_off - Fixed::from_int(2),
                inner_w,
                Fixed::from_int(2),
            ),
            Color::rgba(0, 0, 0, rim_lo),
            Fixed::ZERO,
        );
        // Subtle 1px inner dark hardware seam inset on panels and cards.
        if body.w >= Fixed::from_int(72) && body.h >= Fixed::from_int(38) && look.border >= 2 {
            let g = Fixed::from_int(4);
            let gw = (body.w - g * 2).max(Fixed::ONE);
            let gh = (body.h - g * 2).max(Fixed::ONE);
            let groove = Color::rgba(6, 5, 16, 86);
            fill_linear(
                &mut *paint,
                transform,
                Rect::new(body.x + g, body.y + g, gw, Fixed::ONE),
                groove,
                Fixed::ZERO,
            );
            fill_linear(
                &mut *paint,
                transform,
                Rect::new(body.x + g, body.y + g + gh - Fixed::ONE, gw, Fixed::ONE),
                groove,
                Fixed::ZERO,
            );
        }
        // Machined 2x2 bevel corner catchlight (top-left sunlit glint + bottom-right shade)
        // on weapon/shop slots, cards, keycaps, and action buttons for crisp pixel relief.
        if body.w >= Fixed::from_int(20) && body.h >= Fixed::from_int(16) {
            let cx = body.x + b_off;
            let cy = body.y + b_off;
            fill_linear(
                &mut *paint,
                transform,
                Rect::new(cx, cy, Fixed::from_int(2), Fixed::from_int(2)),
                Color::rgba(255, 254, 238, rim_hi.saturating_add(36)),
                Fixed::ZERO,
            );
            fill_linear(
                &mut *paint,
                transform,
                Rect::new(
                    body.x + body.w - b_off - Fixed::from_int(2),
                    body.y + body.h - b_off - Fixed::from_int(2),
                    Fixed::from_int(2),
                    Fixed::from_int(2),
                ),
                Color::rgba(4, 3, 14, rim_lo.saturating_add(36)),
                Fixed::ZERO,
            );
        }
        // Crisp 2px pixel-stepped diagonal gold specular reflection across Primary arcade CTA buttons.
        if surface.skin == Skin::Primary
            && body.w >= Fixed::from_int(64)
            && body.h >= Fixed::from_int(22)
        {
            let glint_x0 = (body.x + body.w * Fixed::from_ratio(16, 100)).round();
            let step_h = Fixed::from_int(4);
            let steps = ((body.h - b_off * 2 - Fixed::from_int(4)) / step_h)
                .to_int()
                .clamp(1, 6);
            for s in 0..steps {
                let gx = glint_x0 + Fixed::from_int(s * 2);
                let gy = body.y + b_off + Fixed::from_int(2 + s * 4);
                fill_linear(
                    &mut *paint,
                    transform,
                    Rect::new(gx, gy, Fixed::from_int(6), step_h),
                    Color::rgba(255, 254, 236, 44),
                    Fixed::ZERO,
                );
            }
        }
    }

    // 8. Crisp pixel-art corner rivets tucked close to the outer bevel so they
    // never bleed into compact panel content.
    if look.rivets && body.w >= Fixed::from_int(120) && body.h >= Fixed::from_int(64) {
        let pad = Fixed::from_int(4);
        let pin = Fixed::from_int(3);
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
                Rect::new(rx, ry, pin, pin),
                Color::rgba(6, 5, 16, 210),
                Fixed::ZERO,
            );
            fill_linear(
                &mut *paint,
                transform,
                Rect::new(rx, ry, Fixed::ONE, Fixed::ONE),
                Color::rgba(255, 250, 232, 165),
                Fixed::ZERO,
            );
            fill_linear(
                &mut *paint,
                transform,
                Rect::new(rx + Fixed::ONE, ry, Fixed::from_int(2), Fixed::ONE),
                alpha(edge, 175),
                Fixed::ZERO,
            );
        }
    }

    // 9. Crisp pixel-stepped metallic outer border.
    pixel_box_border(&mut *paint, transform, body, notch, look.border, edge);

    // 10. Selected / hovered crisp bright L-corner pixel brackets!
    if (look.accent_glow || (hovered && !pressed && look.interactive))
        && body.w >= Fixed::from_int(32)
        && body.h >= Fixed::from_int(20)
    {
        let brk_col = if look.accent_glow {
            theme.resolve(surface.accent)
        } else {
            Color::rgba(255, 250, 224, 215)
        };
        let arm = Fixed::from_int(8)
            .min((body.w / 4).floor())
            .max(Fixed::from_int(4));
        let t = Fixed::from_int(2);
        let ox = body.x - Fixed::from_int(2);
        let oy = body.y - Fixed::from_int(2);
        let ex = body.x + body.w + Fixed::from_int(2);
        let ey = body.y + body.h + Fixed::from_int(2);
        fill_linear(
            &mut *paint,
            transform,
            Rect::new(ox, oy, arm, t),
            brk_col,
            Fixed::ZERO,
        );
        fill_linear(
            &mut *paint,
            transform,
            Rect::new(ox, oy, t, arm),
            brk_col,
            Fixed::ZERO,
        );
        fill_linear(
            &mut *paint,
            transform,
            Rect::new(ex - arm, oy, arm, t),
            brk_col,
            Fixed::ZERO,
        );
        fill_linear(
            &mut *paint,
            transform,
            Rect::new(ex - t, oy, t, arm),
            brk_col,
            Fixed::ZERO,
        );
        fill_linear(
            &mut *paint,
            transform,
            Rect::new(ox, ey - t, arm, t),
            brk_col,
            Fixed::ZERO,
        );
        fill_linear(
            &mut *paint,
            transform,
            Rect::new(ox, ey - arm, t, arm),
            brk_col,
            Fixed::ZERO,
        );
        fill_linear(
            &mut *paint,
            transform,
            Rect::new(ex - arm, ey - t, arm, t),
            brk_col,
            Fixed::ZERO,
        );
        fill_linear(
            &mut *paint,
            transform,
            Rect::new(ex - t, ey - arm, t, arm),
            brk_col,
            Fixed::ZERO,
        );
    }
}

/// Machined 16-bit pixel-art meter renderer mounted at `priority = 65` right
/// over built-in `ProgressBar` (`priority = 60`). Upgrades EVERY gauge across
/// HUD, Boss bar, weapon cooldowns, Codex and Achievements with:
/// - 1px dark obsidian chassis frame + carved recessed cavity & subtle track ticks;
/// - top warm sunlit glass bevel + bottom cool undercut shadow;
/// - crisp 2px pixel-stepped diagonal glass specular bands (zero smooth vectors);
/// - subtle segmented vertical scale ticks & a bright 2px live leading-edge cap.
#[view(component = ProgressBar, name = "PixelProgressBar", priority = 65)]
pub fn paint_pixel_progress_bar(pb: component!(), theme: res!(Theme), paint: paint!()) {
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
    fill_linear(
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
    fill_linear(&mut *paint, transform, inner, track_col, Fixed::ZERO);

    // Top 1px carved cavity shadow + bottom 1px recessed highlight lip on empty track.
    if ih_i >= 3 {
        fill_linear(
            &mut *paint,
            transform,
            Rect::new(ix, iy, Fixed::from_int(iw_i), Fixed::ONE),
            Color::rgba(0, 0, 0, 124),
            Fixed::ZERO,
        );
        fill_linear(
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
            fill_linear(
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
    fill_linear(&mut *paint, transform, fill_rect, fill_col, Fixed::ZERO);

    // Top sunlit bevel highlight & bottom cool undercut shadow.
    let hi_h = if ih_i >= 8 { 2 } else { 1 };
    let lo_h = if ih_i >= 8 { 2 } else { 1 };
    if ih_i >= 3 {
        fill_linear(
            &mut *paint,
            transform,
            Rect::new(ix, iy, fill_w, Fixed::from_int(hi_h)),
            Color::rgba(255, 252, 234, if ih_i >= 6 { 132 } else { 96 }),
            Fixed::ZERO,
        );
        fill_linear(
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
                fill_linear(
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
            fill_linear(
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
        fill_linear(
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
            src_rect: None,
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
            src_rect: None,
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
            src_rect: None,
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
            Rect::new(ex.floor(), ey.floor(), size.ceil(), size.ceil()),
            alpha(warm, a),
            Fixed::ZERO,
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
