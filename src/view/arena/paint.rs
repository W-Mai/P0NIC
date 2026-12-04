//! A small vector painter over `PaintCtx`, shared by the ground and fx views.
//! Discs are drawn from one static unit-circle path so they stay round at any
//! size and allocate nothing per frame.

use mirui::prelude::*;
use mirui::render::command::DrawCommand;
use mirui::render::path::Path;
use mirui::render::raster::FillRule;
use mirui::render::scene::{LineCap, LineJoin, Paint};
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
            opa: color.a,
        });
    }

    /// Fill a four-corner polygon. Callers keep every corner inside the view:
    /// the rasterizer decides the winding with a Q24.8 shoelace over absolute
    /// physical pixels, which overflows for coordinates far outside the frame,
    /// and a zero-length edge would leave the whole fill half transparent.
    pub fn quad(&mut self, q: [Point; 4], color: Color) {
        let x0 = q[0].x.min(q[1].x).min(q[2].x).min(q[3].x);
        let y0 = q[0].y.min(q[1].y).min(q[2].y).min(q[3].y);
        let x1 = q[0].x.max(q[1].x).max(q[2].x).max(q[3].x);
        let y1 = q[0].y.max(q[1].y).max(q[2].y).max(q[3].y);
        self.paint.draw(&DrawCommand::Fill {
            area: Rect::new(x0, y0, x1 - x0, y1 - y0),
            transform: self.transform,
            quad: Some(q),
            color,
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
            opa: color.a,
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
            opa: color.a,
        });
    }

    /// Filled ellipse centred at `center` with radii `rx`, `ry`.
    pub fn ellipse(&mut self, center: Point, rx: Fixed, ry: Fixed, color: Color) {
        if rx <= Fixed::ZERO || ry <= Fixed::ZERO {
            return;
        }
        let local = Transform::translate(center.x, center.y).compose(&Transform::scale(rx, ry));
        self.paint.draw(&DrawCommand::FillPath {
            path: &UNIT_DISC,
            transform: self.transform.compose(&local),
            paint: &Paint::Color(Color { a: 255, ..color }.into()),
            opa: color.a,
            fill_rule: FillRule::NonZero,
        });
    }

    pub fn disc(&mut self, center: Point, radius: Fixed, color: Color) {
        self.ellipse(center, radius, radius, color);
    }

    /// Stroked circle outline (shockwave rings, hazard telegraphs).
    pub fn ring(&mut self, center: Point, radius: Fixed, color: Color, width: Fixed) {
        if radius <= Fixed::ZERO {
            return;
        }
        let local =
            Transform::translate(center.x, center.y).compose(&Transform::scale(radius, radius));
        self.paint.draw(&DrawCommand::StrokePath {
            path: &UNIT_DISC,
            transform: self.transform.compose(&local),
            paint: &Paint::Color(Color { a: 255, ..color }.into()),
            width,
            opa: color.a,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            miter_limit: Fixed::from_int(4),
            dash: &[],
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
            opa: color.a,
        });
    }
}
