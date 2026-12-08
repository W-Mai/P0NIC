//! A small vector painter over `PaintCtx`, shared by the ground and fx views.
//! Discs are drawn from one static unit-circle path so they stay round at any
//! size and allocate nothing per frame.

use mirui::prelude::*;
use mirui::render::command::{CompositeMode, DrawCommand};
use mirui::render::path::Path;
use mirui::render::raster::FillRule;
use mirui::render::scene::Paint;
use mirui::render::texture::Texture;
use mirui::types::Transform;
use mirui::ui::view::PaintCtx;

/// Radius-one circle, scaled per draw.
static UNIT_DISC: Path = mirui::path!(
    "M 1 0 C 1 0.5523 0.5523 1 0 1 C -0.5523 1 -1 0.5523 -1 0 C -1 -0.5523 -0.5523 -1 0 -1 C 0.5523 -1 1 -0.5523 1 0 Z"
);

/// Longest stroke piece in physical pixels. The stroker normalises a segment
/// with `dx² + dy²` in Q24.8, which wraps past ~2900 px and can then divide by
/// a zero length.
const MAX_STROKE_SPAN: Fixed = Fixed::from_int(1024);

pub struct ArenaPainter<'paint, 'frame> {
    paint: &'paint mut PaintCtx<'frame>,
    transform: Transform,
}

impl<'paint, 'frame> ArenaPainter<'paint, 'frame> {
    pub fn new(paint: &'paint mut PaintCtx<'frame>) -> Self {
        let transform = paint.transform();
        Self { paint, transform }
    }

    pub fn draw(&mut self, command: &DrawCommand<'_>) {
        self.paint.draw(command);
    }

    pub fn transform(&self) -> Transform {
        self.transform
    }

    /// Physical pixels per logical pixel for the current frame.
    pub fn output_scale(&self) -> Fixed {
        self.paint.output_scale()
    }

    pub fn fill(&mut self, area: Rect, color: Color, radius: Fixed) {
        self.paint.draw(&DrawCommand::Fill {
            area,
            transform: self.transform,
            quad: None,
            color,
            radius,
            opa: 255,
        });
    }

    /// Blit a cached RGBA texture into `area` (`opa: 255`, `radius: 0` for full
    /// compatibility across software and web-canvas renderers).
    pub fn blit(&mut self, area: Rect, texture: &Texture<'_>) {
        if area.w <= Fixed::ZERO || area.h <= Fixed::ZERO {
            return;
        }
        self.paint.draw(&DrawCommand::Blit {
            pos: Point::new(area.x, area.y),
            size: Point::new(area.w, area.h),
            transform: self.transform,
            quad: None,
            texture,
            opa: 255,
            radius: Fixed::ZERO,
            composite: CompositeMode::SourceOver,
        });
    }

    /// Fill a four-corner polygon. Callers keep every corner inside the view:
    /// the rasterizer decides the winding with a Q24.8 shoelace over absolute
    /// physical pixels, which overflows for coordinates far outside the frame,
    /// and a zero-length edge would leave the whole fill half transparent.
    ///
    /// Note: `SwRenderer`'s quad fill gates alpha blending on `opa`, so we
    /// hoist `color.a` into `opa` and pass an opaque RGB `color` so translucent
    /// quads alpha-blend identically on both `SwRenderer` and `WebCanvas`.
    pub fn quad(&mut self, q: [Point; 4], color: Color) {
        if color.a == 0 {
            return;
        }
        let x0 = q[0].x.min(q[1].x).min(q[2].x).min(q[3].x);
        let y0 = q[0].y.min(q[1].y).min(q[2].y).min(q[3].y);
        let x1 = q[0].x.max(q[1].x).max(q[2].x).max(q[3].x);
        let y1 = q[0].y.max(q[1].y).max(q[2].y).max(q[3].y);
        self.paint.draw(&DrawCommand::Fill {
            area: Rect::new(x0, y0, x1 - x0, y1 - y0),
            transform: self.transform,
            quad: Some(q),
            color: Color::rgb(color.r, color.g, color.b),
            radius: Fixed::ZERO,
            opa: color.a,
        });
    }

    pub fn border(&mut self, area: Rect, color: Color, width: Fixed, radius: Fixed) {
        self.paint.draw(&DrawCommand::Border {
            area,
            transform: self.transform,
            quad: None,
            color,
            width,
            radius,
            opa: 255,
        });
    }

    /// Stroke a segment as pieces no longer than [`MAX_STROKE_SPAN`] physical
    /// pixels, so the stroker's Q24.8 length normalisation stays in range.
    pub fn line(&mut self, p1: Point, p2: Point, color: Color, width: Fixed) {
        let dx = p2.x - p1.x;
        let dy = p2.y - p1.y;
        let span = dx.abs().max(dy.abs());
        if span < Fixed::ONE {
            return;
        }
        let budget = (MAX_STROKE_SPAN / self.paint.output_scale().max(Fixed::ONE)).max(Fixed::ONE);
        let pieces = (span / budget).ceil().to_int().clamp(1, 256);
        if pieces == 1 {
            self.stroke(p1, p2, color, width);
            return;
        }
        let step_x = dx / Fixed::from_int(pieces);
        let step_y = dy / Fixed::from_int(pieces);
        let mut prev = p1;
        for i in 1..pieces {
            let next = Point::new(
                p1.x + step_x * Fixed::from_int(i),
                p1.y + step_y * Fixed::from_int(i),
            );
            self.stroke(prev, next, color, width);
            prev = next;
        }
        self.stroke(prev, p2, color, width);
    }

    fn stroke(&mut self, p1: Point, p2: Point, color: Color, width: Fixed) {
        self.paint.draw(&DrawCommand::Line {
            p1,
            p2,
            transform: self.transform,
            color,
            width,
            opa: 255,
        });
    }

    /// Filled ellipse centred at `center` with radii `rx`, `ry`. The colour's
    /// own alpha is what makes it translucent: the rasterizer multiplies it
    /// with `opa`, so forcing the paint opaque here would turn every glow,
    /// shadow and ring into a flat sticker.
    pub fn ellipse(&mut self, center: Point, rx: Fixed, ry: Fixed, color: Color) {
        if rx <= Fixed::ZERO || ry <= Fixed::ZERO {
            return;
        }
        let local = Transform::translate(center.x, center.y).compose(&Transform::scale(rx, ry));
        self.paint.draw(&DrawCommand::FillPath {
            path: &UNIT_DISC,
            transform: self.transform.compose(&local),
            paint: &Paint::Color(color.into()),
            opa: 255,
            fill_rule: FillRule::NonZero,
        });
    }

    pub fn disc(&mut self, center: Point, radius: Fixed, color: Color) {
        self.ellipse(center, radius, radius, color);
    }

    /// Layered ground stain: three concentric translucent fills plus offset
    /// blobs and radial streaks, so the silhouette stays soft and irregular
    /// instead of a hard rounded slab. Fill squares alpha, so these alphas
    /// compound to at most ~31% darkening at the core; `life` shrinks and fades.
    pub fn stain(
        &mut self,
        center: Point,
        rx: Fixed,
        ry: Fixed,
        color: Color,
        life: Fixed,
        seed: u32,
    ) {
        let s = Fixed::from_ratio(55, 100) + life * Fixed::from_ratio(45, 100);
        for (rf, af) in [(100i32, 40i32), (72, 80), (45, 120)] {
            let fx = rx * s * Fixed::from_int(rf) / 100;
            let fy = ry * s * Fixed::from_int(rf) / 100;
            self.fill(
                Rect::new(center.x - fx, center.y - fy, fx * 2, fy * 2),
                Color {
                    a: (Fixed::from_int(af) * life).to_int().clamp(0, 255) as u8,
                    ..color
                },
                fy,
            );
        }
        for k in 0..4u32 {
            let ang = Fixed::from_int(((seed >> (k * 4)) % 360) as i32 + k as i32 * 90);
            let d = Fixed::from_int(55 + ((seed >> (k * 3)) % 35) as i32) / 100;
            let bx = center.x + Fixed::cos_deg(ang) * rx * s * d;
            let by = center.y + Fixed::sin_deg(ang) * ry * s * d;
            let br = rx * s * Fixed::from_ratio(3, 10);
            let bh = br * Fixed::from_ratio(1, 2);
            self.fill(
                Rect::new(bx - br, by - bh, br * 2, bh * 2),
                Color {
                    a: (Fixed::from_int(50) * life).to_int().clamp(0, 255) as u8,
                    ..color
                },
                bh,
            );
        }
        for k in 0..3u32 {
            let ang = Fixed::from_int(((seed >> (k * 5 + 2)) % 360) as i32);
            let (sn, cs) = (Fixed::sin_deg(ang), Fixed::cos_deg(ang));
            self.line(
                Point::new(
                    center.x + cs * rx * s * Fixed::from_ratio(5, 10),
                    center.y + sn * ry * s * Fixed::from_ratio(5, 10),
                ),
                Point::new(
                    center.x + cs * rx * s * Fixed::from_ratio(95, 100),
                    center.y + sn * ry * s * Fixed::from_ratio(95, 100),
                ),
                Color {
                    a: (Fixed::from_int(45) * life).to_int().clamp(0, 255) as u8,
                    ..color
                },
                Fixed::from_int(2),
            );
        }
    }

    /// A shock ring drawn as a soft band: three concentric strokes with an
    /// alpha gradient, so it reads as a wave instead of a hairline sketch.
    pub fn soft_ring(&mut self, center: Point, radius: Fixed, color: Color, width: Fixed) {
        self.ring(
            center,
            radius,
            Color {
                a: color.a / 3,
                ..color
            },
            width,
        );
        self.ring(
            center,
            radius * Fixed::from_ratio(94, 100),
            Color {
                a: (u16::from(color.a) * 2 / 3) as u8,
                ..color
            },
            width,
        );
        self.ring(
            center,
            radius * Fixed::from_ratio(88, 100),
            color,
            width * Fixed::from_ratio(2, 3),
        );
    }

    /// Stroked circle outline (shockwave rings, hazard telegraphs).
    ///
    /// A native arc, not a unit disc scaled by the radius: the web canvas
    /// applies the widget transform to the stroke width as well, so a scaled
    /// path would come out as a ring hundreds of pixels thick there.
    pub fn ring(&mut self, center: Point, radius: Fixed, color: Color, width: Fixed) {
        if radius <= Fixed::ZERO {
            return;
        }
        self.paint.draw(&DrawCommand::Arc {
            center,
            transform: self.transform,
            radius,
            start_angle: Fixed::ZERO,
            end_angle: Fixed::from_int(360),
            color,
            width,
            opa: 255,
        });
    }

    pub fn arc(
        &mut self,
        center: Point,
        radius: Fixed,
        start_angle: Fixed,
        end_angle: Fixed,
        color: Color,
        width: Fixed,
    ) {
        self.paint.draw(&DrawCommand::Arc {
            center,
            transform: self.transform,
            radius,
            start_angle,
            end_angle,
            color,
            width,
            opa: 255,
        });
    }
}
