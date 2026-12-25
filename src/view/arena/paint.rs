//! A crisp pixel-stepped arena painter over `PaintCtx`, shared by the ground
//! and fx views. Every geometric primitive — circles, rings, ellipses, splats,
//! lines, and arbitrary quads/polygons — snaps to `StackViewport`'s 2px voxel
//! pixel grid using strictly non-overlapping axis-aligned pixel runs so zero
//! anti-aliased vector diagonals ever appear inside the 3D pixel arena, with
//! zero per-frame heap allocation on both software and web renderers.

mod grid;

pub(crate) use grid::{GridMetrics, blend as blend_pixel};

use mirui::prelude::*;
use mirui::render::command::{CompositeMode, DrawCommand};
use mirui::render::texture::Texture;
use mirui::types::Transform;
use mirui::ui::view::PaintCtx;

/// Snap an integer coordinate down to the active voxel pixel grid (`1px` on
/// compact mobile viewports, `2px` on wide desktop viewports).
#[inline]
const fn snap_grid(v: i32, step: i32) -> i32 {
    if step <= 1 {
        v
    } else if step == 2 {
        v & !1
    } else {
        v.div_euclid(step) * step
    }
}

/// Snap a positive half-extent to the active voxel grid (`>= min_cells * step`).
#[inline]
fn snap_extent(v: Fixed, step: i32, min_cells: i32) -> i32 {
    let step = step.max(1);
    let min_px = min_cells.max(1) * step;
    if step == 1 {
        v.round().to_int().max(min_px)
    } else if step == 2 {
        ((v.to_int() + 1) & !1).max(min_px)
    } else {
        let raw = v.to_int() + step - 1;
        (raw.div_euclid(step) * step).max(min_px)
    }
}

#[cfg(test)]
#[inline]
const fn snap2(v: i32) -> i32 {
    snap_grid(v, 2)
}

#[cfg(test)]
#[inline]
fn snap2_extent(v: Fixed, min_px: i32) -> i32 {
    snap_extent(v, 2, (min_px / 2).max(1))
}

/// Liang-Barsky 2D segment clip against `[min_x, max_x] × [min_y, max_y]`.
/// Returns clipped `(x0, y0, x1, y1)` or `None` if completely outside.
#[inline]
pub(super) fn clip_segment(
    mut x0: f32,
    mut y0: f32,
    mut x1: f32,
    mut y1: f32,
    bounds: [f32; 4],
) -> Option<(f32, f32, f32, f32)> {
    let [min_x, min_y, max_x, max_y] = bounds;
    let dx = x1 - x0;
    let dy = y1 - y0;
    let mut t0 = 0.0f32;
    let mut t1 = 1.0f32;
    for &(p, q) in &[
        (-dx, x0 - min_x),
        (dx, max_x - x0),
        (-dy, y0 - min_y),
        (dy, max_y - y0),
    ] {
        if p == 0.0 {
            if q < 0.0 {
                return None;
            }
        } else {
            let r = q / p;
            if p < 0.0 {
                if r > t1 {
                    return None;
                }
                if r > t0 {
                    t0 = r;
                }
            } else {
                if r < t0 {
                    return None;
                }
                if r < t1 {
                    t1 = r;
                }
            }
        }
    }
    let ox0 = x0;
    let oy0 = y0;
    x0 = ox0 + t0 * dx;
    y0 = oy0 + t0 * dy;
    x1 = ox0 + t1 * dx;
    y1 = oy0 + t1 * dy;
    Some((x0, y0, x1, y1))
}

/// Integer circle half-width at vertical offset `ym` for ellipse radii `(hx, hy)`,
/// snapped to the active voxel grid step.
#[inline]
fn ellipse_span_hw(hx: i32, hy: i32, ym: i32, step: i32) -> i32 {
    if ym >= hy || hy <= 0 || hx <= 0 {
        return 0;
    }
    let hy2 = (hy as u128) * (hy as u128);
    let rem = hy2.saturating_sub((ym as u128) * (ym as u128));
    let hw = ((rem * (hx as u128) * (hx as u128)) / hy2).isqrt() as i32;
    if step <= 1 {
        hw.min(hx)
    } else if step == 2 {
        ((hw + 1) & !1).min(hx)
    } else {
        ((hw + step - 1) / step * step).min(hx)
    }
}

#[inline]
pub(super) const fn scale_alpha(a: u8, scale: u8) -> u8 {
    if scale == 255 || a == 0 {
        a
    } else {
        ((a as u16 * scale as u16 + 127) / 255) as u8
    }
}

pub struct ArenaPainter<'paint, 'frame> {
    paint: &'paint mut PaintCtx<'frame>,
    transform: Transform,
    clip: Rect,
    grid: Option<grid::Grid>,
    pub(super) sight: Option<super::visibility::Sight<'paint>>,
    alpha_scale: u8,
}

impl<'paint, 'frame> ArenaPainter<'paint, 'frame> {
    pub fn new(paint: &'paint mut PaintCtx<'frame>) -> Self {
        let transform = paint.transform();
        let clip = paint.rect();
        Self {
            paint,
            transform,
            clip,
            grid: None,
            sight: None,
            alpha_scale: 255,
        }
    }

    pub(super) fn world(paint: &'paint mut PaintCtx<'frame>) -> Self {
        let mut painter = Self::new(paint);
        painter.grid = grid::Grid::new(painter.clip);
        painter
    }

    #[inline]
    pub(super) fn grid_step(&self) -> i32 {
        self.grid.as_ref().map_or(2, |g| g.step().max(1))
    }

    #[inline]
    pub(crate) fn alpha_scale(&self) -> u8 {
        self.alpha_scale
    }

    #[inline]
    pub(crate) fn set_alpha_scale(&mut self, scale: u8) -> u8 {
        let prev = self.alpha_scale;
        self.alpha_scale = scale_alpha(prev, scale);
        prev
    }

    #[inline]
    pub(crate) fn restore_alpha_scale(&mut self, prev: u8) {
        self.alpha_scale = prev;
    }

    /// Temporarily scale alpha across `fill`, `border`, `blit_alpha` (and
    /// `blit` via `blit_alpha`), and `floor_shader::shade_floor_quad`. Restores
    /// the previous scale unconditionally on exit.
    pub fn with_alpha_scale<R>(&mut self, scale: u8, f: impl FnOnce(&mut Self) -> R) -> R {
        let prev = self.set_alpha_scale(scale);
        let out = f(self);
        self.restore_alpha_scale(prev);
        out
    }

    pub(super) fn finish(mut self) {
        if let Some(grid) = self.grid.take() {
            grid.present(&mut self);
        }
    }

    /// Record the 3D scene's per-pixel camera-space depth buffer (actors and
    /// solid walls) so subsequent airborne 3D VFX depth-test cleanly against
    /// bosses, heroes, and walls.
    pub(super) fn write_scene_depth(&mut self, area: Rect, depth: &[Fixed], w: usize, h: usize) {
        if let Some(grid) = &mut self.grid {
            grid.write_depth(area, depth, w, h);
        }
    }

    #[inline]
    pub(super) fn has_3d_depth(&self) -> bool {
        self.grid.as_ref().is_some_and(grid::Grid::has_depth)
    }

    /// Temporarily test all drawn pixels against a constant camera-space depth
    /// (smaller depth = closer to the camera). No-op when 3D depth is inactive.
    pub(super) fn with_depth<R>(&mut self, depth: Fixed, f: impl FnOnce(&mut Self) -> R) -> R {
        let Some(grid) = &mut self.grid else {
            return f(self);
        };
        if !grid.has_depth() {
            return f(self);
        }
        let prev = grid.set_depth_test(Some(grid::DepthTest::Constant(depth)));
        let out = f(self);
        if let Some(grid) = &mut self.grid {
            grid.set_depth_test(prev);
        }
        out
    }

    /// Temporarily test all drawn pixels against the camera-space depth of a
    /// 3D world point plus `bias` (negative bias brings surface effects slightly
    /// forward toward the camera). No-op in top-down orthographic mode.
    pub(super) fn with_world_depth<R>(
        &mut self,
        cam: mirui_sprite_stack::Camera,
        world: [Fixed; 3],
        bias: Fixed,
        f: impl FnOnce(&mut Self) -> R,
    ) -> R {
        if !self.has_3d_depth() {
            return f(self);
        }
        let [_, _, depth] = super::camera::to_camera(cam, world);
        self.with_depth(depth + bias, f)
    }

    /// Temporarily test all drawn pixels against the perspective-correct
    /// interpolated depth along a 3D world segment `a -> b` (for Boss lasers,
    /// SQL beams, Git conflict tethers, and chain lightning).
    pub(super) fn with_segment_depth<R>(
        &mut self,
        cam: mirui_sprite_stack::Camera,
        view: Rect,
        a: [Fixed; 3],
        b: [Fixed; 3],
        bias: Fixed,
        f: impl FnOnce(&mut Self) -> R,
    ) -> R {
        if !self.has_3d_depth() {
            return f(self);
        }
        let Some(focal) = cam.focal_distance else {
            return f(self);
        };
        let focal_f = focal.to_f32();
        if focal_f <= 1e-3 {
            return f(self);
        }
        let near = super::camera::near_depth(cam);
        let (mut ca, mut cb) = (
            super::camera::to_camera(cam, a),
            super::camera::to_camera(cam, b),
        );
        if ca[2] < near || cb[2] < near {
            if ca[2] < near && cb[2] < near {
                return f(self);
            }
            let denom = cb[2] - ca[2];
            if denom.is_zero() {
                return f(self);
            }
            let t = (near - ca[2]) / denom;
            let cut = [
                ca[0] + (cb[0] - ca[0]) * t,
                ca[1] + (cb[1] - ca[1]) * t,
                near,
            ];
            if ca[2] < near {
                ca = cut;
            } else {
                cb = cut;
            }
        }
        let Some((pa, _)) = super::camera::project_camera_space(cam, view, ca[0], ca[1], ca[2])
        else {
            return f(self);
        };
        let Some((pb, _)) = super::camera::project_camera_space(cam, view, cb[0], cb[1], cb[2])
        else {
            return f(self);
        };
        let test = {
            let Some(grid) = &self.grid else {
                return f(self);
            };
            let (x0, y0) = grid.grid_point(pa);
            let (x1, y1) = grid.grid_point(pb);
            let dx = x1 - x0;
            let dy = y1 - y0;
            let len2 = dx * dx + dy * dy;
            if len2 < 0.25 {
                grid::DepthTest::Constant(ca[2].min(cb[2]) + bias)
            } else {
                let persp = 1.0 / focal_f;
                let iw0 = 1.0 / (1.0 + ca[2].to_f32() * persp).max(0.12);
                let iw1 = 1.0 / (1.0 + cb[2].to_f32() * persp).max(0.12);
                grid::DepthTest::Segment {
                    x0,
                    y0,
                    dx,
                    dy,
                    inv_len2: 1.0 / len2,
                    iw0,
                    iw1,
                    persp,
                    bias: bias.to_f32(),
                }
            }
        };
        let prev = self.grid.as_mut().unwrap().set_depth_test(Some(test));
        let out = f(self);
        if let Some(grid) = &mut self.grid {
            grid.set_depth_test(prev);
        }
        out
    }

    pub(super) fn occluded(&self, point: [Fixed; 3]) -> bool {
        self.sight.is_some_and(|s| s.blocked(point))
    }

    /// Keep the overlap translucent even when many shapes land together.
    /// Only the airborne attack pass is affected. Walls and warnings remain
    /// in the saved scene and foreground bullets are drawn afterwards.
    #[inline(never)]
    pub(super) fn over_subject(&mut self, at: Point, radius: Fixed, paint: impl FnOnce(&mut Self)) {
        let saved = self
            .grid
            .as_ref()
            .and_then(|g| grid::Underlay::capture(g, at, radius));
        paint(self);
        if let (Some(patch), Some(grid)) = (saved, &mut self.grid) {
            patch.reveal(grid);
        }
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

    /// Crisp pixel-art axis-aligned fill (forces `radius = 0` so no smooth
    /// anti-aliased rounded rectangles appear inside the pixel arena).
    pub fn fill(&mut self, area: Rect, mut color: Color, _radius: Fixed) {
        color.a = scale_alpha(color.a, self.alpha_scale);
        if color.a == 0 || area.w <= Fixed::ZERO || area.h <= Fixed::ZERO {
            return;
        }
        if let Some(grid) = &mut self.grid {
            return grid.fill(area, color, None);
        }
        self.paint.draw(&DrawCommand::Fill {
            area,
            transform: self.transform,
            quad: None,
            color: Color::rgb(color.r, color.g, color.b),
            radius: Fixed::ZERO,
            opa: color.a,
        });
    }

    /// Run a direct zero-allocation voxel-pixel shader over the clipped screen
    /// `bounds` on the active integer grid buffer. Returns `false` only if no
    /// integer grid is active (non-integer viewport scaling).
    pub(crate) fn shade_grid(
        &mut self,
        bounds: Rect,
        paint_rows: impl FnMut(GridMetrics, i32, i32, i32, i32, &mut [u8]),
    ) -> bool {
        if let Some(grid) = &mut self.grid {
            grid.shade(bounds, paint_rows);
            true
        } else {
            false
        }
    }

    /// Blit a cached RGBA texture into `area` (`opa: 255`, `radius: 0` for full
    /// compatibility across software and web-canvas renderers).
    pub fn blit(&mut self, area: Rect, texture: &Texture<'_>) {
        self.blit_alpha(area, texture, 255);
    }

    /// Blit a cached RGBA texture into `area` with per-draw alpha opacity `opa`.
    /// Note: `blit()` delegates here with `opa = 255`, so scaling ONLY here
    /// avoids double-dimming.
    pub fn blit_alpha(&mut self, area: Rect, texture: &Texture<'_>, opa: u8) {
        let opa = scale_alpha(opa, self.alpha_scale);
        if area.w <= Fixed::ZERO || area.h <= Fixed::ZERO || opa == 0 {
            return;
        }
        if let Some(grid) = &mut self.grid {
            return grid.blit(area, texture, opa);
        }
        self.paint.draw(&DrawCommand::Blit {
            pos: Point::new(area.x, area.y),
            size: Point::new(area.w, area.h),
            transform: self.transform,
            quad: None,
            texture,
            src_rect: None,
            opa,
            radius: Fixed::ZERO,
            composite: CompositeMode::SourceOver,
        });
    }

    /// Fill a four-corner polygon rasterized onto `StackViewport`'s exact 2px
    /// voxel pixel grid via non-overlapping row-merged horizontal pixel spans.
    /// Supports convex quads, degenerate triangles, and concave chevrons
    /// (even-odd scanline rule), with zero smooth vector diagonals, zero
    /// double-alpha seams, and zero heap allocations.
    pub fn quad(&mut self, q: [Point; 4], color: Color) {
        if color.a == 0 {
            return;
        }
        let vx = [
            q[0].x.to_f32(),
            q[1].x.to_f32(),
            q[2].x.to_f32(),
            q[3].x.to_f32(),
        ];
        let vy = [
            q[0].y.to_f32(),
            q[1].y.to_f32(),
            q[2].y.to_f32(),
            q[3].y.to_f32(),
        ];
        let min_x_f = vx[0].min(vx[1]).min(vx[2]).min(vx[3]);
        let max_x_f = vx[0].max(vx[1]).max(vx[2]).max(vx[3]);
        let min_y_f = vy[0].min(vy[1]).min(vy[2]).min(vy[3]);
        let max_y_f = vy[0].max(vy[1]).max(vy[2]).max(vy[3]);

        let step = self.grid_step();
        let step_f = step as f32;
        let half_step = step_f * 0.5;
        let inv_step = 1.0 / step_f;
        let clip_x0 = snap_grid(self.clip.x.to_int(), step) - step * 2;
        let clip_y0 = snap_grid(self.clip.y.to_int(), step) - step * 2;
        let clip_x1 = snap_grid((self.clip.x + self.clip.w).to_int() + step - 1, step) + step * 2;
        let clip_y1 = snap_grid((self.clip.y + self.clip.h).to_int() + step - 1, step) + step * 2;

        if max_x_f < clip_x0 as f32
            || min_x_f > clip_x1 as f32
            || max_y_f < clip_y0 as f32
            || min_y_f > clip_y1 as f32
        {
            return;
        }

        let row_start = snap_grid(min_y_f.floor() as i32, step).max(clip_y0);
        let row_end = snap_grid((max_y_f.ceil() as i32) + step - 1, step).min(clip_y1);
        if max_y_f - min_y_f < step_f || row_end <= row_start {
            let x0 = snap_grid(min_x_f.floor() as i32, step).max(clip_x0);
            let x1 = snap_grid((max_x_f.ceil() as i32) + step - 1, step)
                .min(clip_x1)
                .max((x0 + step).min(clip_x1));
            if x1 > x0 {
                self.fill(
                    Rect::new(
                        Fixed::from_int(x0),
                        Fixed::from_int(row_start),
                        Fixed::from_int(x1 - x0),
                        Fixed::from_int(step),
                    ),
                    color,
                    Fixed::ZERO,
                );
            }
            return;
        }

        let mut run_active = false;
        let mut run_y = 0i32;
        let mut run_h = 0i32;
        let mut run_x0 = 0i32;
        let mut run_x1 = 0i32;

        let mut y = row_start;
        while y < row_end {
            let yc = (y as f32) + half_step;
            let mut xs = [0.0f32; 4];
            let mut n = 0usize;
            for i in 0..4usize {
                let j = (i + 1) & 3;
                let (y0, y1) = (vy[i], vy[j]);
                if (y0 <= yc && y1 > yc) || (y1 <= yc && y0 > yc) {
                    let t = (yc - y0) / (y1 - y0);
                    xs[n] = vx[i] + t * (vx[j] - vx[i]);
                    n += 1;
                }
            }
            for a in 1..n {
                let mut b = a;
                while b > 0 && xs[b - 1] > xs[b] {
                    xs.swap(b - 1, b);
                    b -= 1;
                }
            }
            if n == 2 {
                let (x_lo, x_hi) = (xs[0], xs[1]);
                let mut x0 = (((x_lo - half_step) * inv_step).ceil() as i32) * step;
                let mut x1 = (((x_hi - half_step) * inv_step).ceil() as i32) * step;
                if x1 <= x0 && (x_hi - x_lo) >= 0.35 {
                    x0 = snap_grid(((x_lo + x_hi) * 0.5).floor() as i32, step);
                    x1 = x0 + step;
                }
                x0 = x0.max(clip_x0);
                x1 = x1.min(clip_x1);
                if x1 > x0 {
                    if run_active && run_x0 == x0 && run_x1 == x1 && run_y + run_h == y {
                        run_h += step;
                    } else {
                        if run_active {
                            self.fill(
                                Rect::new(
                                    Fixed::from_int(run_x0),
                                    Fixed::from_int(run_y),
                                    Fixed::from_int(run_x1 - run_x0),
                                    Fixed::from_int(run_h),
                                ),
                                color,
                                Fixed::ZERO,
                            );
                        }
                        run_active = true;
                        run_y = y;
                        run_h = step;
                        run_x0 = x0;
                        run_x1 = x1;
                    }
                }
            } else if n >= 4 {
                if run_active {
                    self.fill(
                        Rect::new(
                            Fixed::from_int(run_x0),
                            Fixed::from_int(run_y),
                            Fixed::from_int(run_x1 - run_x0),
                            Fixed::from_int(run_h),
                        ),
                        color,
                        Fixed::ZERO,
                    );
                    run_active = false;
                }
                for pair in 0..2 {
                    let (x_lo, x_hi) = (xs[pair * 2], xs[pair * 2 + 1]);
                    let mut x0 = (((x_lo - half_step) * inv_step).ceil() as i32) * step;
                    let mut x1 = (((x_hi - half_step) * inv_step).ceil() as i32) * step;
                    if x1 <= x0 && (x_hi - x_lo) >= 0.35 {
                        x0 = snap_grid(((x_lo + x_hi) * 0.5).floor() as i32, step);
                        x1 = x0 + step;
                    }
                    x0 = x0.max(clip_x0);
                    x1 = x1.min(clip_x1);
                    if x1 > x0 {
                        self.fill(
                            Rect::new(
                                Fixed::from_int(x0),
                                Fixed::from_int(y),
                                Fixed::from_int(x1 - x0),
                                Fixed::from_int(step),
                            ),
                            color,
                            Fixed::ZERO,
                        );
                    }
                }
            }
            y += step;
        }
        if run_active {
            self.fill(
                Rect::new(
                    Fixed::from_int(run_x0),
                    Fixed::from_int(run_y),
                    Fixed::from_int(run_x1 - run_x0),
                    Fixed::from_int(run_h),
                ),
                color,
                Fixed::ZERO,
            );
        }
    }

    /// Crisp 2px-grid pixel-art rectangle border (zero rounded corners).
    pub fn border(&mut self, area: Rect, mut color: Color, width: Fixed, _radius: Fixed) {
        color.a = scale_alpha(color.a, self.alpha_scale);
        if color.a == 0 {
            return;
        }
        let step = self.grid_step();
        let w = Fixed::from_int(snap_extent(width, step, 1));
        if let Some(grid) = &mut self.grid {
            return grid.fill(area, color, Some(w));
        }
        self.paint.draw(&DrawCommand::Border {
            area,
            transform: self.transform,
            quad: None,
            color: Color::rgb(color.r, color.g, color.b),
            width: w,
            radius: Fixed::ZERO,
            opa: color.a,
        });
    }

    /// Rasterize a segment strictly onto `StackViewport`'s active voxel pixel grid:
    /// - Thin lines (`<= step`): run-length-merged integer Bresenham staircase
    ///   (1 exact voxel-pixel wide, zero overlap, zero anti-aliasing).
    /// - Thick lines (`>= 2 * step`): oriented rectangle delegated to `quad()` so
    ///   beams, lightning halos, and energy conduits share the exact grid.
    pub fn line(&mut self, p1: Point, p2: Point, color: Color, width: Fixed) {
        if color.a == 0 {
            return;
        }
        let step = self.grid_step();
        let w_px = snap_extent(width, step, 1);
        let pad = (w_px as f32) + (step * 2) as f32;
        let min_x = self.clip.x.to_f32() - pad;
        let min_y = self.clip.y.to_f32() - pad;
        let max_x = (self.clip.x + self.clip.w).to_f32() + pad;
        let max_y = (self.clip.y + self.clip.h).to_f32() + pad;
        let Some((x0, y0, x1, y1)) = clip_segment(
            p1.x.to_f32(),
            p1.y.to_f32(),
            p2.x.to_f32(),
            p2.y.to_f32(),
            [min_x, min_y, max_x, max_y],
        ) else {
            return;
        };

        if w_px <= step {
            self.pixel_line_grid(
                (x0.floor() as i32).div_euclid(step),
                (y0.floor() as i32).div_euclid(step),
                (x1.floor() as i32).div_euclid(step),
                (y1.floor() as i32).div_euclid(step),
                step,
                color,
            );
            return;
        }

        let dx = x1 - x0;
        let dy = y1 - y0;
        let len = (dx * dx + dy * dy).sqrt();
        if len < 1.0 {
            let cx = snap_grid(x0.floor() as i32, step);
            let cy = snap_grid(y0.floor() as i32, step);
            self.fill(
                Rect::new(
                    Fixed::from_int(cx - w_px / 2),
                    Fixed::from_int(cy - w_px / 2),
                    Fixed::from_int(w_px),
                    Fixed::from_int(w_px),
                ),
                color,
                Fixed::ZERO,
            );
            return;
        }
        if dy.abs() < 1.0 {
            let lx = snap_grid(x0.min(x1).floor() as i32, step);
            let rx = snap_grid(x0.max(x1).ceil() as i32 + step - 1, step).max(lx + step);
            let cy = snap_grid(((y0 + y1) * 0.5).floor() as i32, step);
            self.fill(
                Rect::new(
                    Fixed::from_int(lx),
                    Fixed::from_int(cy - w_px / 2),
                    Fixed::from_int(rx - lx),
                    Fixed::from_int(w_px),
                ),
                color,
                Fixed::ZERO,
            );
            return;
        }
        if dx.abs() < 1.0 {
            let ty = snap_grid(y0.min(y1).floor() as i32, step);
            let by = snap_grid(y0.max(y1).ceil() as i32 + step - 1, step).max(ty + step);
            let cx = snap_grid(((x0 + x1) * 0.5).floor() as i32, step);
            self.fill(
                Rect::new(
                    Fixed::from_int(cx - w_px / 2),
                    Fixed::from_int(ty),
                    Fixed::from_int(w_px),
                    Fixed::from_int(by - ty),
                ),
                color,
                Fixed::ZERO,
            );
            return;
        }

        let half = (w_px as f32) * 0.5;
        let nx = (-dy / len) * half;
        let ny = (dx / len) * half;
        let corners = [
            Point::new(Fixed::from_f32(x0 + nx), Fixed::from_f32(y0 + ny)),
            Point::new(Fixed::from_f32(x1 + nx), Fixed::from_f32(y1 + ny)),
            Point::new(Fixed::from_f32(x1 - nx), Fixed::from_f32(y1 - ny)),
            Point::new(Fixed::from_f32(x0 - nx), Fixed::from_f32(y0 - ny)),
        ];
        self.quad(corners, color);
    }

    /// Run-length-merged integer Bresenham line in voxel-cell coordinates
    /// (`gx = x.div_euclid(step)`, `gy = y.div_euclid(step)`). Every cell is
    /// emitted exactly once with zero overlap and minimal draw commands.
    fn pixel_line_grid(
        &mut self,
        mut gx0: i32,
        mut gy0: i32,
        mut gx1: i32,
        mut gy1: i32,
        step: i32,
        color: Color,
    ) {
        let dx = (gx1 - gx0).abs();
        let dy = (gy1 - gy0).abs();
        if dx == 0 && dy == 0 {
            self.fill(
                Rect::new(
                    Fixed::from_int(gx0 * step),
                    Fixed::from_int(gy0 * step),
                    Fixed::from_int(step),
                    Fixed::from_int(step),
                ),
                color,
                Fixed::ZERO,
            );
            return;
        }
        if dx >= dy {
            if gx0 > gx1 {
                core::mem::swap(&mut gx0, &mut gx1);
                core::mem::swap(&mut gy0, &mut gy1);
            }
            let sy = if gy1 >= gy0 { 1 } else { -1 };
            let mut err = dx / 2;
            let mut y = gy0;
            let mut run_x = gx0;
            let mut run_y = gy0;
            for x in gx0..=gx1 {
                if y != run_y {
                    self.fill(
                        Rect::new(
                            Fixed::from_int(run_x * step),
                            Fixed::from_int(run_y * step),
                            Fixed::from_int((x - run_x) * step),
                            Fixed::from_int(step),
                        ),
                        color,
                        Fixed::ZERO,
                    );
                    run_x = x;
                    run_y = y;
                }
                err -= dy;
                if err < 0 {
                    y += sy;
                    err += dx;
                }
            }
            self.fill(
                Rect::new(
                    Fixed::from_int(run_x * step),
                    Fixed::from_int(run_y * step),
                    Fixed::from_int((gx1 + 1 - run_x) * step),
                    Fixed::from_int(step),
                ),
                color,
                Fixed::ZERO,
            );
        } else {
            if gy0 > gy1 {
                core::mem::swap(&mut gx0, &mut gx1);
                core::mem::swap(&mut gy0, &mut gy1);
            }
            let sx = if gx1 >= gx0 { 1 } else { -1 };
            let mut err = dy / 2;
            let mut x = gx0;
            let mut run_x = gx0;
            let mut run_y = gy0;
            for y in gy0..=gy1 {
                if x != run_x {
                    self.fill(
                        Rect::new(
                            Fixed::from_int(run_x * step),
                            Fixed::from_int(run_y * step),
                            Fixed::from_int(step),
                            Fixed::from_int((y - run_y) * step),
                        ),
                        color,
                        Fixed::ZERO,
                    );
                    run_x = x;
                    run_y = y;
                }
                err -= dx;
                if err < 0 {
                    x += sx;
                    err += dy;
                }
            }
            self.fill(
                Rect::new(
                    Fixed::from_int(run_x * step),
                    Fixed::from_int(run_y * step),
                    Fixed::from_int(step),
                    Fixed::from_int((gy1 + 1 - run_y) * step),
                ),
                color,
                Fixed::ZERO,
            );
        }
    }

    /// Crisp pixel-art filled ellipse centred at `center` with radii `rx`, `ry`.
    /// Strictly non-overlapping horizontal pixel bands keep translucent glows
    /// completely free of double-alpha seams while locking every silhouette to
    /// `StackViewport`'s active voxel grid.
    pub fn ellipse(&mut self, center: Point, rx: Fixed, ry: Fixed, color: Color) {
        if rx <= Fixed::ZERO || ry <= Fixed::ZERO || color.a == 0 {
            return;
        }
        let step = self.grid_step();
        let cx = snap_grid(center.x.to_int(), step);
        let cy = snap_grid(center.y.to_int(), step);
        if rx < Fixed::from_int(step) && ry < Fixed::from_int(step) {
            self.fill(
                Rect::new(
                    Fixed::from_int(cx),
                    Fixed::from_int(cy),
                    Fixed::from_int(step),
                    Fixed::from_int(step),
                ),
                color,
                Fixed::ZERO,
            );
            return;
        }
        let hx = snap_extent(rx, step, 1);
        let hy = snap_extent(ry, step, 1);
        if hy <= step {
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
        let cells_y = hy / step;
        let step_y = step
            * if cells_y <= 8 {
                1
            } else if cells_y <= 20 {
                2
            } else if cells_y <= 44 {
                3
            } else {
                4
            };
        let mut y_lo = 0i32;
        while y_lo < hy {
            let y_hi = (y_lo + step_y).min(hy);
            let ym = (y_lo + y_hi) / 2;
            let hw = ellipse_span_hw(hx, hy, ym, step).max(if y_lo == 0 { step } else { 0 });
            if hw >= step {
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

    /// Crisp pixel-art ground splat: a stepped pixel core surrounded by
    /// detached chunks and droplets (no smooth rounded blobs).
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
        let step = self.grid_step();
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
            let bx = snap_grid((center.x + Fixed::cos_deg(ang) * rx * s * d).to_int(), step);
            let by = snap_grid((center.y + Fixed::sin_deg(ang) * ry * s * d).to_int(), step);
            let bw = if (k & 1) == 0 { step * 3 } else { step * 2 };
            let bh = step * 2;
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
            let bx = snap_grid(
                (center.x + Fixed::cos_deg(ang) * rx * s * Fixed::from_ratio(108, 100)).to_int(),
                step,
            );
            let by = snap_grid(
                (center.y + Fixed::sin_deg(ang) * ry * s * Fixed::from_ratio(108, 100)).to_int(),
                step,
            );
            self.fill(
                Rect::new(
                    Fixed::from_int(bx),
                    Fixed::from_int(by),
                    Fixed::from_int(step),
                    Fixed::from_int(step),
                ),
                drop_col,
                Fixed::ZERO,
            );
        }
    }

    /// Crisp pixel-stepped ring with a subtle outer retro neon pixel rim
    /// (replaces 3 overlapping smooth anti-aliased vector arcs).
    pub fn soft_ring(&mut self, center: Point, radius: Fixed, color: Color, width: Fixed) {
        self.soft_ring_ellipse(center, radius, radius, color, width);
    }

    /// Crisp pixel-stepped perspective-squashed elliptical ring with a subtle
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
        let step = Fixed::from_int(self.grid_step());
        let halo = Color {
            a: color.a / 3,
            ..color
        };
        self.pixel_ring_ellipse(center, rx + step, ry + step, halo, step);
        self.pixel_ring_ellipse(center, rx, ry, color, width);
    }

    /// Crisp pixel-stepped circular ring outline.
    pub fn ring(&mut self, center: Point, radius: Fixed, color: Color, width: Fixed) {
        self.pixel_ring_ellipse(center, radius, radius, color, width);
    }

    /// Crisp pixel-stepped elliptical ring outline built from strictly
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
        let step = self.grid_step();
        let cx = snap_grid(center.x.to_int(), step);
        let cy = snap_grid(center.y.to_int(), step);
        let hx_out = snap_extent(rx, step, 2);
        let hy_out = snap_extent(ry, step, 2);
        let t = snap_extent(width, step, 1);
        let tx = t.min(hx_out);
        let ty = t.min(hy_out);
        let hx_in = (hx_out - tx).max(0);
        let hy_in = (hy_out - ty).max(0);
        let cells_y = hy_out / step;
        let step_y = step
            * if cells_y <= 12 {
                1
            } else if cells_y <= 36 {
                2
            } else {
                3
            };
        let mut y_lo = 0i32;
        while y_lo < hy_out {
            let y_hi = (y_lo + step_y).min(hy_out);
            let ym = (y_lo + y_hi) / 2;
            let hw_out = ellipse_span_hw(hx_out, hy_out, ym, step).max(step);
            let hw_next = if y_hi < hy_out {
                let ym_next = (y_hi + (y_hi + step_y).min(hy_out)) / 2;
                ellipse_span_hw(hx_out, hy_out, ym_next, step)
            } else {
                0
            };
            let mut hw_in = ellipse_span_hw(hx_in, hy_in, ym, step);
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clip_segment_keeps_inside_and_trims_outside() {
        let bounds = [0.0, 0.0, 100.0, 100.0];
        let hit = clip_segment(-50.0, 50.0, 150.0, 50.0, bounds).expect("crosses clip");
        assert!((hit.0 - 0.0).abs() < 1e-3 && (hit.2 - 100.0).abs() < 1e-3);
        assert!(clip_segment(-50.0, -20.0, -10.0, -20.0, bounds).is_none());
    }

    #[test]
    fn snap2_locks_to_even_voxel_grid() {
        assert_eq!(snap2(0), 0);
        assert_eq!(snap2(1), 0);
        assert_eq!(snap2(3), 2);
        assert_eq!(snap2(-1), -2);
        assert_eq!(snap2_extent(Fixed::ONE, 2), 2);
        assert_eq!(snap2_extent(Fixed::from_int(3), 2), 4);
    }

    #[test]
    fn scale_alpha_preserves_full_opacity_and_scales_linearly() {
        for a in 0..=255u8 {
            assert_eq!(scale_alpha(a, 255), a, "100% scale must be bit-exact");
        }
        assert_eq!(scale_alpha(0, 128), 0);
        assert_eq!(scale_alpha(255, 128), 128);
        assert_eq!(scale_alpha(255, 64), 64);
        assert_eq!(scale_alpha(200, 128), 100);
        assert_eq!(scale_alpha(255, 0), 0);
    }
}
