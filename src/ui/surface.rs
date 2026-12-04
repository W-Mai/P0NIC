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

use mirui::prelude::*;
use mirui::render::command::DrawCommand;
use mirui::types::Transform;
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

/// The lighting parameters a skin resolves to.
struct Look {
    tone: ColorToken,
    edge: ColorToken,
    /// Whether `accent` replaces the edge colour.
    accent_edge: bool,
    /// Whether `accent` is drawn as a glow around the surface.
    accent_glow: bool,
    radius: i32,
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
        radius: 0,
        lift: 0,
        lip: 0,
        sheen: 0,
        interactive: false,
    };
    match skin {
        Skin::Panel => Look {
            tone: ColorToken::SurfaceVariant,
            radius: theme::RADIUS_PANEL,
            lift: 2,
            sheen: 1,
            ..plain
        },
        Skin::Hero => Look {
            tone: ColorToken::SurfaceVariant,
            radius: theme::RADIUS_HERO,
            lift: 3,
            sheen: 2,
            ..plain
        },
        Skin::Well => Look {
            tone: theme::TRACK,
            edge: theme::EDGE_SOFT,
            radius: theme::RADIUS_CONTROL,
            ..plain
        },
        Skin::Card => Look {
            tone: theme::CARD,
            edge: theme::EDGE,
            radius: theme::RADIUS_CARD,
            lift: 1,
            sheen: 1,
            interactive: true,
            ..plain
        },
        Skin::CardSelected => Look {
            tone: theme::CARD_SELECTED,
            accent_edge: true,
            accent_glow: true,
            radius: theme::RADIUS_CARD,
            lift: 2,
            sheen: 2,
            interactive: true,
            ..plain
        },
        Skin::CardMuted => Look {
            tone: theme::CARD_MUTED,
            edge: theme::EDGE_SOFT,
            radius: theme::RADIUS_CARD,
            ..plain
        },
        Skin::Rarity => Look {
            tone: theme::CARD,
            accent_edge: true,
            radius: theme::RADIUS_CARD,
            lift: 1,
            sheen: 1,
            interactive: true,
            ..plain
        },
        Skin::Primary => Look {
            tone: ColorToken::Primary,
            edge: theme::PRIMARY_EDGE,
            radius: theme::RADIUS_CONTROL,
            lift: 1,
            lip: 4,
            sheen: 2,
            interactive: true,
            ..plain
        },
        Skin::Secondary => Look {
            tone: theme::CARD,
            edge: theme::EDGE,
            radius: theme::RADIUS_CONTROL,
            lift: 1,
            lip: 3,
            sheen: 1,
            interactive: true,
            ..plain
        },
        Skin::Quiet => Look {
            tone: theme::CARD_MUTED,
            edge: theme::EDGE_SOFT,
            radius: theme::RADIUS_CHIP,
            lip: 2,
            sheen: 1,
            interactive: true,
            ..plain
        },
        Skin::Key => Look {
            tone: theme::KEYCAP,
            edge: theme::EDGE_SOFT,
            radius: theme::RADIUS_CHIP,
            lip: 2,
            sheen: 1,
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
            radius: theme::RADIUS_CARD,
            lift: 1,
            sheen: 1,
            ..plain
        },
        Skin::Plate => Look {
            tone: theme::PLATE,
            edge: theme::EDGE_SOFT,
            radius: theme::RADIUS_CARD,
            lift: 1,
            sheen: 1,
            ..plain
        },
        Skin::Slot => Look {
            tone: theme::PLATE,
            accent_edge: true,
            radius: theme::RADIUS_CONTROL,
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

pub(super) fn stroke(
    paint: &mut PaintCtx<'_>,
    transform: Transform,
    area: Rect,
    color: Color,
    width: Fixed,
    radius: Fixed,
) {
    paint.draw(&DrawCommand::Border {
        area,
        transform,
        quad: None,
        color,
        width,
        radius,
        opa: color.a,
    });
}

pub(super) fn line(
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
        opa: color.a,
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
            .blend_with(Color::rgb(255, 255, 255), Fixed::from_f32(0.07))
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
            .blend_with(Color::rgb(255, 255, 255), Fixed::from_f32(0.55))
    } else {
        theme.resolve_in(edge_token, state)
    };
    let lip = if pressed {
        Fixed::ZERO
    } else {
        Fixed::from_int(look.lip)
    };
    let body = Rect::new(rect.x, rect.y, rect.w, (rect.h - lip).max(Fixed::ONE));
    let radius = Fixed::from_int(look.radius).min(body.h / 2);

    // Shadow: stacked translucent rounds, widest first, dropping with depth.
    // A hovered surface floats a step higher.
    let mut depth = look.lift + i32::from(hovered && !pressed);
    while depth > 0 {
        let spread = Fixed::from_int(depth * 3);
        let drop = Fixed::from_int(depth * 2);
        fill(
            &mut *paint,
            transform,
            Rect::new(
                body.x - spread,
                body.y - spread + drop,
                body.w + spread * 2,
                body.h + spread * 2,
            ),
            Color::rgba(0, 0, 0, (70 / depth).clamp(12, 70) as u8),
            radius + spread,
        );
        depth -= 1;
    }

    // Selection glow: three accent rounds hugging the body.
    if look.accent_glow {
        let glow = theme.resolve(surface.accent);
        for (spread, a) in [(7, 24), (4, 42), (2, 70)] {
            let s = Fixed::from_int(spread);
            fill(
                &mut *paint,
                transform,
                Rect::new(body.x - s, body.y - s, body.w + s * 2, body.h + s * 2),
                alpha(glow, a),
                radius + s,
            );
        }
    }

    // Hover halo: three rounds of the edge colour hugging the body.
    if hovered && !pressed {
        for (spread, a) in [(10, 28), (6, 60), (3, 110)] {
            let s = Fixed::from_int(spread);
            fill(
                &mut *paint,
                transform,
                Rect::new(body.x - s, body.y - s, body.w + s * 2, body.h + s * 2),
                alpha(edge, a),
                radius + s,
            );
        }
    }

    // Lip: the button's thickness, darker than the body.
    if lip > Fixed::ZERO {
        fill(&mut *paint, transform, rect, scale(tone, 55), radius);
    }
    fill(&mut *paint, transform, body, tone, radius);

    if look.sheen > 0 {
        let inset = radius * Fixed::from_ratio(7, 10);
        let (light, dark) = if look.sheen >= 2 { (24, 30) } else { (12, 20) };
        let inner = Rect::new(
            body.x + inset,
            body.y,
            (body.w - inset * 2).max(Fixed::ONE),
            body.h,
        );
        // Stepped light from the top and shade from the bottom: each step
        // covers one more seventh, so the layers stack toward the edge.
        for step in 0..3 {
            let h = inner.h * Fixed::from_int(step + 1) / Fixed::from_int(7);
            fill(
                &mut *paint,
                transform,
                Rect::new(inner.x, inner.y + Fixed::ONE, inner.w, h),
                Color::rgba(255, 255, 255, (light / 3) as u8),
                Fixed::ZERO,
            );
            fill(
                &mut *paint,
                transform,
                Rect::new(inner.x, inner.y + inner.h - Fixed::ONE - h, inner.w, h),
                Color::rgba(0, 0, 0, (dark / 3) as u8),
                Fixed::ZERO,
            );
        }
        // The crisp pair: a light line under the top edge, a shade above the
        // bottom one.
        fill(
            &mut *paint,
            transform,
            Rect::new(inner.x, inner.y + Fixed::ONE, inner.w, Fixed::ONE),
            Color::rgba(255, 255, 255, (light * 2) as u8),
            Fixed::ZERO,
        );
        fill(
            &mut *paint,
            transform,
            Rect::new(
                inner.x,
                inner.y + inner.h - Fixed::from_int(2),
                inner.w,
                Fixed::ONE,
            ),
            Color::rgba(0, 0, 0, (dark * 2) as u8),
            Fixed::ZERO,
        );
    }

    stroke(&mut *paint, transform, body, edge, Fixed::ONE, radius);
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
        line(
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
        line(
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
        for (percent, a) in [(62, 7), (48, 9), (36, 11), (24, 13)] {
            let p = Fixed::from_int(percent) * grow / Fixed::from_int(100);
            let w = view.w * p / Fixed::from_int(100);
            let h = view.h * p / Fixed::from_int(100);
            fill(
                &mut *paint,
                transform,
                Rect::new(gx - w / 2, gy - h / 2, w, h),
                alpha(warm, a),
                h / 2,
            );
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
        let mut ex = view.x
            + view.w * Fixed::from_int(((seed >> 8) % 1000) as i32) / Fixed::from_int(1000)
            + sway;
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
        fill(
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
    for (offset, a) in [(0, 4), (40, 6), (90, 8), (150, 6), (220, 4)] {
        fill(
            &mut *paint,
            transform,
            Rect::new(
                sx + Fixed::from_int(offset),
                view.y,
                Fixed::from_int(40),
                view.h,
            ),
            Color::rgba(255, 240, 200, a),
            Fixed::ZERO,
        );
    }

    // Vignette: dark bands stacking toward the four edges, so the corners
    // come out darkest.
    for band in 0..5 {
        let thickness = Fixed::from_int(band * 22 + 14);
        let shade = Color::rgba(0, 0, 0, (10 + band * 7) as u8);
        fill(
            &mut *paint,
            transform,
            Rect::new(view.x, view.y, view.w, thickness),
            shade,
            Fixed::ZERO,
        );
        fill(
            &mut *paint,
            transform,
            Rect::new(view.x, view.y + view.h - thickness, view.w, thickness),
            shade,
            Fixed::ZERO,
        );
        fill(
            &mut *paint,
            transform,
            Rect::new(view.x, view.y, thickness, view.h),
            shade,
            Fixed::ZERO,
        );
        fill(
            &mut *paint,
            transform,
            Rect::new(view.x + view.w - thickness, view.y, thickness, view.h),
            shade,
            Fixed::ZERO,
        );
    }
}
