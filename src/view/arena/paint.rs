//! A crisp pixel-stepped arena painter over `PaintCtx`, shared by the ground
//! and fx views. Circles, rings, ellipses, and splats snap to `StackViewport`'s
//! 2px voxel pixel grid using strictly non-overlapping axis-aligned spans so
//! every effect matches the 3D voxel models and runs fast on both software and
//! web renderers with zero per-frame heap allocation.

use mirui::prelude::*;
use mirui::render::command::{CompositeMode, DrawCommand};
use mirui::render::texture::Texture;
use mirui::types::Transform;
use mirui::ui::view::PaintCtx;

/// Longest stroke piece in physical pixels. The stroker normalises a segment
/// with `dx² + dy²` in Q24.8, which wraps past ~2900 px and can then divide by
/// a zero length.
const MAX_STROKE_SPAN: Fixed = Fixed::from_int(1024);

/// Snap an integer coordinate down to the 2px voxel pixel grid.
#[inline]
const fn snap2(v: i32) -> i32 {
    v & !1
}

/// Snap a positive half-extent to the nearest even pixel (`>= min_px`).
#[inline]
fn snap2_extent(v: Fixed, min_px: i32) -> i32 {
    ((v.to_int() + 1) & !1).max(min_px)
}

/// Integer circle half-width at vertical offset `ym` for ellipse radii `(hx, hy)`,
/// snapped to the 2px voxel grid.
#[inline]
fn ellipse_span_hw(hx: i32, hy: i32, ym: i32) -> i32 {
    if ym >= hy || hy <= 0 || hx <= 0 {
        return 0;
    }
    let hy2 = (hy as u128) * (hy as u128);
    let rem = hy2.saturating_sub((ym as u128) * (ym as u128));
    let hw = ((rem * (hx as u128) * (hx as u128)) / hy2).isqrt() as i32;
    ((hw + 1) & !1).min(hx)
}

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
        if color.a == 0 {
            return;
        }
        self.paint.draw(&DrawCommand::Fill {
            area,
            transform: self.transform,
            quad: None,
            color: Color::rgb(color.r, color.g, color.b),
            radius,
            opa: color.a,
        });
    }

    /// Blit a cached RGBA texture into `area` (`opa: 255`, `radius: 0` for full
    /// compatibility across software and web-canvas renderers).
    pub fn blit(&mut self, area: Rect, texture: &Texture<'_>) {
        self.blit_alpha(area, texture, 255);
    }

    /// Blit a cached RGBA texture into `area` with per-draw alpha opacity `opa`.
    pub fn blit_alpha(&mut self, area: Rect, texture: &Texture<'_>, opa: u8) {
        if area.w <= Fixed::ZERO || area.h <= Fixed::ZERO || opa == 0 {
            return;
        }
        self.paint.draw(&DrawCommand::Blit {
            pos: Point::new(area.x, area.y),
            size: Point::new(area.w, area.h),
            transform: self.transform,
            quad: None,
            texture,
            opa,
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
        if color.a == 0 {
            return;
        }
        self.paint.draw(&DrawCommand::Border {
            area,
            transform: self.transform,
            quad: None,
            color: Color::rgb(color.r, color.g, color.b),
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
        if color.a == 0 {
            return;
        }
        self.paint.draw(&DrawCommand::Line {
            p1,
            p2,
            transform: self.transform,
            color: Color::rgb(color.r, color.g, color.b),
            width,
            opa: color.a,
        });
    }

    /// Crisp 2px-stepped pixel-art filled ellipse centred at `center` with
    /// radii `rx`, `ry`. Strictly non-overlapping horizontal pixel bands keep
    /// translucent glows completely free of double-alpha seams while locking
    /// every silhouette to `StackViewport`'s 2px voxel grid.
    pub fn ellipse(&mut self, center: Point, rx: Fixed, ry: Fixed, color: Color) {
        if rx <= Fixed::ZERO || ry <= Fixed::ZERO || color.a == 0 {
            return;
        }
        let cx = snap2(center.x.to_int());
        let cy = snap2(center.y.to_int());
        if rx < Fixed::from_int(2) && ry < Fixed::from_int(2) {
            self.fill(
                Rect::new(
                    Fixed::from_int(cx),
                    Fixed::from_int(cy),
                    Fixed::from_int(2),
                    Fixed::from_int(2),
                ),
                color,
                Fixed::ZERO,
            );
            return;
        }
        let hx = snap2_extent(rx, 2);
        let hy = snap2_extent(ry, 2);
        if hy <= 2 {
            self.fill(
                Rect::new(
                    Fixed::from_int(cx - hx),
                    Fixed::from_int(cy - hy),
                    Fixed::from_int(hx * 2),
                    Fixed::from_int(hy * 2),
                ),
                color,
                Fixed::ZERO,
            );
            return;
        }
        let step_y = if hy <= 16 {
            2
        } else if hy <= 40 {
            4
        } else if hy <= 88 {
            6
        } else {
            8
        };
        let mut y_lo = 0i32;
        while y_lo < hy {
            let y_hi = (y_lo + step_y).min(hy);
            let ym = (y_lo + y_hi) / 2;
            let hw = ellipse_span_hw(hx, hy, ym).max(if y_lo == 0 { 2 } else { 0 });
            if hw >= 2 {
                let band_h = y_hi - y_lo;
                if y_lo == 0 {
                    // Combine center upper+lower bands into one seamless strip.
                    self.fill(
                        Rect::new(
                            Fixed::from_int(cx - hw),
                            Fixed::from_int(cy - y_hi),
                            Fixed::from_int(hw * 2),
                            Fixed::from_int(band_h * 2),
                        ),
                        color,
                        Fixed::ZERO,
                    );
                } else {
                    self.fill(
                        Rect::new(
                            Fixed::from_int(cx - hw),
                            Fixed::from_int(cy - y_hi),
                            Fixed::from_int(hw * 2),
                            Fixed::from_int(band_h),
                        ),
                        color,
                        Fixed::ZERO,
                    );
                    self.fill(
                        Rect::new(
                            Fixed::from_int(cx - hw),
                            Fixed::from_int(cy + y_lo),
                            Fixed::from_int(hw * 2),
                            Fixed::from_int(band_h),
                        ),
                        color,
                        Fixed::ZERO,
                    );
                }
            }
            y_lo = y_hi;
        }
    }

    pub fn disc(&mut self, center: Point, radius: Fixed, color: Color) {
        self.ellipse(center, radius, radius, color);
    }

    /// Crisp 2px pixel-art ground splat: a stepped pixel core surrounded by
    /// detached 4x4/6x4 pixel chunks and 2x2 droplets (no smooth rounded blobs).
    pub fn stain(
        &mut self,
        center: Point,
        rx: Fixed,
        ry: Fixed,
        color: Color,
        life: Fixed,
        seed: u32,
    ) {
        if rx <= Fixed::ZERO || ry <= Fixed::ZERO || life <= Fixed::ZERO {
            return;
        }
        let s = Fixed::from_ratio(55, 100) + life * Fixed::from_ratio(45, 100);
        let a_outer = (Fixed::from_int(76) * life).to_int().clamp(0, 255) as u8;
        let a_core = (Fixed::from_int(138) * life).to_int().clamp(0, 255) as u8;
        self.ellipse(
            center,
            rx * s * Fixed::from_ratio(86, 100),
            ry * s * Fixed::from_ratio(86, 100),
            Color {
                a: a_outer,
                ..color
            },
        );
        self.ellipse(
            center,
            rx * s * Fixed::from_ratio(48, 100),
            ry * s * Fixed::from_ratio(48, 100),
            Color { a: a_core, ..color },
        );
        let a_drop = (Fixed::from_int(115) * life).to_int().clamp(0, 255) as u8;
        let drop_col = Color { a: a_drop, ..color };
        for k in 0..4u32 {
            let ang = Fixed::from_int(((seed >> (k * 4)) % 360) as i32 + k as i32 * 90);
            let d = Fixed::from_int(62 + ((seed >> (k * 3)) % 38) as i32) / 100;
            let bx = snap2((center.x + Fixed::cos_deg(ang) * rx * s * d).to_int());
            let by = snap2((center.y + Fixed::sin_deg(ang) * ry * s * d).to_int());
            let bw = if (k & 1) == 0 { 6 } else { 4 };
            let bh = 4;
            self.fill(
                Rect::new(
                    Fixed::from_int(bx - bw / 2),
                    Fixed::from_int(by - bh / 2),
                    Fixed::from_int(bw),
                    Fixed::from_int(bh),
                ),
                drop_col,
                Fixed::ZERO,
            );
        }
        for k in 0..3u32 {
            let ang = Fixed::from_int(((seed >> (k * 5 + 2)) % 360) as i32);
            let bx = snap2(
                (center.x + Fixed::cos_deg(ang) * rx * s * Fixed::from_ratio(108, 100)).to_int(),
            );
            let by = snap2(
                (center.y + Fixed::sin_deg(ang) * ry * s * Fixed::from_ratio(108, 100)).to_int(),
            );
            self.fill(
                Rect::new(
                    Fixed::from_int(bx),
                    Fixed::from_int(by),
                    Fixed::from_int(2),
                    Fixed::from_int(2),
                ),
                drop_col,
                Fixed::ZERO,
            );
        }
    }

    /// Crisp 2px pixel-stepped ring with a subtle outer retro neon pixel rim
    /// (replaces 3 overlapping smooth anti-aliased vector arcs).
    pub fn soft_ring(&mut self, center: Point, radius: Fixed, color: Color, width: Fixed) {
        self.soft_ring_ellipse(center, radius, radius, color, width);
    }

    /// Crisp 2px pixel-stepped perspective-squashed elliptical ring with a subtle
    /// outer pixel halo so ground shockwaves & telegraphs hug the 3D floor plane!
    pub fn soft_ring_ellipse(
        &mut self,
        center: Point,
        rx: Fixed,
        ry: Fixed,
        color: Color,
        width: Fixed,
    ) {
        if rx <= Fixed::ZERO || ry <= Fixed::ZERO || color.a == 0 {
            return;
        }
        let halo = Color {
            a: color.a / 3,
            ..color
        };
        self.pixel_ring_ellipse(
            center,
            rx + Fixed::from_int(2),
            ry + Fixed::from_int(2),
            halo,
            Fixed::from_int(2),
        );
        self.pixel_ring_ellipse(center, rx, ry, color, width);
    }

    /// Crisp 2px pixel-stepped circular ring outline.
    pub fn ring(&mut self, center: Point, radius: Fixed, color: Color, width: Fixed) {
        self.pixel_ring_ellipse(center, radius, radius, color, width);
    }

    /// Crisp 2px pixel-stepped elliptical ring outline built from strictly
    /// non-overlapping horizontal pixel spans (zero AA vector arcs, zero
    /// double-alpha corner seams).
    pub fn pixel_ring_ellipse(
        &mut self,
        center: Point,
        rx: Fixed,
        ry: Fixed,
        color: Color,
        width: Fixed,
    ) {
        if rx <= Fixed::ZERO || ry <= Fixed::ZERO || color.a == 0 {
            return;
        }
        let cx = snap2(center.x.to_int());
        let cy = snap2(center.y.to_int());
        let hx_out = snap2_extent(rx, 4);
        let hy_out = snap2_extent(ry, 4);
        let t = snap2_extent(width, 2);
        let tx = t.min(hx_out);
        let ty = t.min(hy_out);
        let hx_in = (hx_out - tx).max(0);
        let hy_in = (hy_out - ty).max(0);
        let step_y = if hy_out <= 24 {
            2
        } else if hy_out <= 72 {
            4
        } else {
            6
        };
        let mut y_lo = 0i32;
        while y_lo < hy_out {
            let y_hi = (y_lo + step_y).min(hy_out);
            let ym = (y_lo + y_hi) / 2;
            let hw_out = ellipse_span_hw(hx_out, hy_out, ym).max(2);
            let hw_next = if y_hi < hy_out {
                let ym_next = (y_hi + (y_hi + step_y).min(hy_out)) / 2;
                ellipse_span_hw(hx_out, hy_out, ym_next)
            } else {
                0
            };
            let mut hw_in = ellipse_span_hw(hx_in, hy_in, ym);
            // Bridge cleanly to the next scanline's outer span so shallow top/bottom
            // curves stay 100% continuous with zero dotted gaps!
            let bridge_w = (hw_out - hw_next).max(tx);
            if hw_in > 0 {
                hw_in = hw_in.min((hw_out - bridge_w).max(0));
            }
            let band_h = y_hi - y_lo;
            if hw_in <= 0 {
                if y_lo == 0 {
                    self.fill(
                        Rect::new(
                            Fixed::from_int(cx - hw_out),
                            Fixed::from_int(cy - y_hi),
                            Fixed::from_int(hw_out * 2),
                            Fixed::from_int(band_h * 2),
                        ),
                        color,
                        Fixed::ZERO,
                    );
                } else {
                    self.fill(
                        Rect::new(
                            Fixed::from_int(cx - hw_out),
                            Fixed::from_int(cy - y_hi),
                            Fixed::from_int(hw_out * 2),
                            Fixed::from_int(band_h),
                        ),
                        color,
                        Fixed::ZERO,
                    );
                    self.fill(
                        Rect::new(
                            Fixed::from_int(cx - hw_out),
                            Fixed::from_int(cy + y_lo),
                            Fixed::from_int(hw_out * 2),
                            Fixed::from_int(band_h),
                        ),
                        color,
                        Fixed::ZERO,
                    );
                }
            } else {
                let side_w = (hw_out - hw_in).max(bridge_w).min(hw_out);
                if y_lo == 0 {
                    self.fill(
                        Rect::new(
                            Fixed::from_int(cx - hw_out),
                            Fixed::from_int(cy - y_hi),
                            Fixed::from_int(side_w),
                            Fixed::from_int(band_h * 2),
                        ),
                        color,
                        Fixed::ZERO,
                    );
                    self.fill(
                        Rect::new(
                            Fixed::from_int(cx + hw_out - side_w),
                            Fixed::from_int(cy - y_hi),
                            Fixed::from_int(side_w),
                            Fixed::from_int(band_h * 2),
                        ),
                        color,
                        Fixed::ZERO,
                    );
                } else {
                    for &sy in &[cy - y_hi, cy + y_lo] {
                        self.fill(
                            Rect::new(
                                Fixed::from_int(cx - hw_out),
                                Fixed::from_int(sy),
                                Fixed::from_int(side_w),
                                Fixed::from_int(band_h),
                            ),
                            color,
                            Fixed::ZERO,
                        );
                        self.fill(
                            Rect::new(
                                Fixed::from_int(cx + hw_out - side_w),
                                Fixed::from_int(sy),
                                Fixed::from_int(side_w),
                                Fixed::from_int(band_h),
                            ),
                            color,
                            Fixed::ZERO,
                        );
                    }
                }
            }
            y_lo = y_hi;
        }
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
