//! Blend the world on the same integer grid used by the floor and actors.
//! A single opaque blit crosses into the host renderer. Text, bars and
//! menus still go directly to the host at the display's own pixel density.
use std::cell::Cell;

use mirui::prelude::*;
use mirui::render::texture::{ColorFormat, Texture};

use crate::view::arena::camera::placement;

// Includes the padding at either edge of odd-sized views.
const MAX_SIDE: usize = 642;

thread_local! {
    static BUFFER: Cell<Vec<u8>> = const { Cell::new(Vec::new()) };
}

pub(super) struct Grid {
    rgba: Vec<u8>,
    step: i32,
    width: i32,
    height: i32,
    origin: Point,
    view: Rect,
}

/// Metrics of the active integer voxel grid exposed to world-plane pixel shaders.
#[derive(Clone, Copy)]
pub(crate) struct GridMetrics {
    pub origin: Point,
    pub step: i32,
    pub width: i32,
}

// Local to a falling attack. Save the already depth-tested scene, including
// any nearer walls, so a second hazard cannot make the player disappear.
// The radius is in world-buffer pixels, independent of DPR.
const MAX_RADIUS: i32 = 48;
pub(super) struct Underlay {
    center: [i32; 2],
    radius: i32,
    pixels: [[u8; 4]; (4 * MAX_RADIUS * MAX_RADIUS) as usize],
}

impl Underlay {
    fn rows(&self, grid: &Grid) -> impl Iterator<Item = (usize, usize, usize, i32, i32)> + use<> {
        let [x, y] = self.center;
        let r = self.radius;
        let left = (x - r).max(0);
        let count = ((x + r).min(grid.width) - left).max(0) as usize;
        let stride = grid.width;
        ((y - r).max(0)..(y + r).min(grid.height))
            .enumerate()
            .map(move |(i, row)| {
                (
                    i * count,
                    (row * stride + left) as usize,
                    count,
                    left - x,
                    row - y,
                )
            })
    }

    pub(super) fn capture(grid: &Grid, at: Point, radius: Fixed) -> Option<Self> {
        let to_cell = |v: Fixed| (v / grid.step).round().to_int();
        let x = to_cell(at.x - grid.origin.x);
        let y = to_cell(at.y - grid.origin.y);
        let radius = to_cell(radius).clamp(2, MAX_RADIUS);
        if x + radius <= 0
            || y + radius <= 0
            || x - radius >= grid.width
            || y - radius >= grid.height
        {
            return None;
        }
        let mut patch = Self {
            center: [x, y],
            radius,
            pixels: [[0; 4]; (4 * MAX_RADIUS * MAX_RADIUS) as usize],
        };
        let (src, _) = grid.rgba.as_chunks::<4>();
        for (i, j, n, _, _) in patch.rows(grid) {
            patch.pixels[i..i + n].copy_from_slice(&src[j..j + n]);
        }
        Some(patch)
    }

    pub(super) fn reveal(&self, grid: &mut Grid) {
        let outer = self.radius * self.radius;
        let fade = (outer * 3 / 5).max(1);
        for (i, j, n, x, y) in self.rows(grid) {
            let row = &mut grid.rgba.as_chunks_mut::<4>().0[j..j + n];
            for (k, pixel) in row.iter_mut().enumerate() {
                let old = self.pixels[i + k];
                if *pixel == old {
                    continue;
                }
                let dx = x + k as i32;
                let weight = (outer - dx * dx - y * y).clamp(0, fade);
                if weight > 0 {
                    blend(pixel, old, (weight * 212 / fade) as u8);
                }
            }
        }
    }
}

impl Grid {
    pub(super) fn new(view: Rect) -> Option<Self> {
        let (origin, sx, sy, _) = placement(view);
        let step = sx.to_int();
        if step < 1 || sx != sy || sx != Fixed::from_int(step) {
            return None;
        }
        // Pad the texture on odd-sized viewports. The actor grid stays
        // aligned to the camera and the view clips the extra pixels.
        let x = if origin.x > view.x {
            origin.x - sx
        } else {
            origin.x
        };
        let y = if origin.y > view.y {
            origin.y - sy
        } else {
            origin.y
        };
        let width = ((view.x + view.w - x).ceil().to_int() + step - 1) / step;
        let height = ((view.y + view.h - y).ceil().to_int() + step - 1) / step;
        if !(1..=MAX_SIDE as i32).contains(&width) || !(1..=MAX_SIDE as i32).contains(&height) {
            return None;
        }
        let mut rgba = BUFFER.take();
        rgba.resize((width * height * 4) as usize, 0);
        // Both the sky and the top-down floor start with an opaque backdrop.
        Some(Self {
            rgba,
            step,
            width,
            height,
            origin: Point::new(x, y),
            view,
        })
    }

    pub(super) fn present(self, p: &mut super::ArenaPainter<'_, '_>) {
        let w = self.width as u16;
        let h = self.height as u16;
        let tex = Texture::from_ref(&self.rgba, w, h, ColorFormat::RGBA8888)
            .expect("world buffer is sized in RGBA pixels");
        let area = Rect::new(
            self.origin.x,
            self.origin.y,
            Fixed::from(w) * self.step,
            Fixed::from(h) * self.step,
        );
        p.blit(area, &tex);
        BUFFER.set(self.rgba);
    }

    #[inline]
    fn bounds(&self, area: Rect) -> [i32; 4] {
        let q = |v: Fixed| (v.to_bits() + self.step * 128).div_euclid(self.step * 256);
        let x = area.x - self.origin.x;
        let y = area.y - self.origin.y;
        let left = q(x);
        let top = q(y);
        [
            left,
            top,
            q(x + area.w).max(left + 1),
            q(y + area.h).max(top + 1),
        ]
    }

    pub(super) fn fill(&mut self, area: Rect, color: Color, border: Option<Fixed>) {
        let [mut l, mut t, mut r, mut b] = self.bounds(area);
        // An edge touching the view covers its padding texel too. Keep
        // interior edges shared, including between adjacent translucent bands.
        let v = self.view;
        if area.x <= v.x {
            l = l.min(0);
        }
        if area.y <= v.y {
            t = t.min(0);
        }
        if area.x + area.w >= v.x + v.w {
            r = r.max(self.width);
        }
        if area.y + area.h >= v.y + v.h {
            b = b.max(self.height);
        }
        if let Some(width) = border {
            let n = (width.to_int() / self.step).max(1);
            if l + 2 * n < r && t + 2 * n < b {
                self.rect(l, t, r, t + n, color);
                self.rect(l, b - n, r, b, color);
                self.rect(l, t + n, l + n, b - n, color);
                self.rect(r - n, t + n, r, b - n, color);
                return;
            }
        }
        self.rect(l, t, r, b, color);
    }

    #[inline]
    fn rect(&mut self, l: i32, t: i32, r: i32, b: i32, c: Color) {
        let (l, r) = (l.max(0), r.min(self.width));
        if r <= l {
            return;
        }
        let rgba = [c.r, c.g, c.b, c.a];
        for y in t.max(0)..b.min(self.height) {
            let start = (y * self.width + l) as usize * 4;
            let end = (y * self.width + r) as usize * 4;
            let pixels = self.rgba[start..end].as_chunks_mut::<4>().0;
            if c.a == 255 {
                pixels.fill(rgba);
            } else {
                for d in pixels {
                    blend(d, rgba, c.a);
                }
            }
        }
    }

    pub(super) fn shade(
        &mut self,
        bounds: Rect,
        mut paint_rows: impl FnMut(GridMetrics, i32, i32, i32, i32, &mut [u8]),
    ) {
        let [l, t, r, b] = self.bounds(bounds);
        let (x0, x1) = (l.max(0), r.min(self.width));
        let (y0, y1) = (t.max(0), b.min(self.height));
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let metrics = GridMetrics {
            origin: self.origin,
            step: self.step,
            width: self.width,
        };
        paint_rows(metrics, x0, y0, x1, y1, &mut self.rgba);
    }

    pub(super) fn blit(&mut self, area: Rect, texture: &Texture<'_>, opacity: u8) {
        let [l, t, r, b] = self.bounds(area);
        let (x0, x1) = (l.max(0), r.min(self.width));
        let (y0, y1) = (t.max(0), b.min(self.height));
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let Ok(pixels) = texture.read_pixels() else {
            return;
        };
        let (w, h) = (i32::from(pixels.width()), i32::from(pixels.height()));
        let direct = pixels.direct_format() == Some(ColorFormat::RGBA8888);
        let aligned = direct && w == r - l && opacity == 255;
        // Scale light masks and FX once per axis instead of one division and
        // a texture format dispatch per pixel. The map is clipped to the grid.
        let sample = |i: i32, size: i32, span: i32| {
            ((i64::from(i) * 2 + 1) * i64::from(size) / (2 * i64::from(span))) as usize
        };
        let mut columns = [0_u16; MAX_SIDE];
        let columns = &mut columns[..(x1 - x0) as usize];
        if !aligned {
            for (x, col) in (x0..x1).zip(&mut *columns) {
                *col = sample(x - l, w, r - l) as u16;
            }
        }
        for y in y0..y1 {
            let row = (y * self.width + x0) as usize * 4;
            let len = columns.len() * 4;
            let out = &mut self.rgba[row..row + len];
            let sy = sample(y - t, h, b - t);
            if aligned {
                let i = sy * pixels.stride() + (x0 - l) as usize * 4;
                blit_line(out, &pixels.bytes()[i..i + len]);
            } else if direct {
                let i = sy * pixels.stride();
                let src = pixels.bytes()[i..i + w as usize * 4].as_chunks::<4>().0;
                for (&x, d) in columns.iter().zip(out.as_chunks_mut::<4>().0) {
                    over(d, src[usize::from(x)], opacity);
                }
            } else {
                for (&x, d) in columns.iter().zip(out.as_chunks_mut::<4>().0) {
                    let c = pixels.get_pixel(i32::from(x), sy as i32);
                    over(d, [c.r, c.g, c.b, c.a], opacity);
                }
            }
        }
    }
}

// Most world layers have long fully opaque or fully transparent runs. Inspect
// eight alpha bytes at once. Only mixed blocks need per-pixel compositing.
fn blit_line(dst: &mut [u8], src: &[u8]) {
    const ALPHA: u64 = 0xff00_0000_ff00_0000;
    let (blocks, rest) = src.as_chunks::<32>();
    let (out, tail) = dst.as_chunks_mut::<32>();
    for (s, d) in blocks.iter().zip(out) {
        let [a, b, c, e] = s
            .as_chunks::<8>()
            .0
            .first_chunk::<4>()
            .unwrap()
            .map(u64::from_le_bytes);
        if (a | b | c | e) & ALPHA == 0 {
            continue;
        }
        if (a & b & c & e) & ALPHA == ALPHA {
            *d = *s;
        } else {
            blit_mixed(d, s);
        }
    }
    blit_mixed(tail, rest);
}

#[inline]
fn blit_mixed(dst: &mut [u8], src: &[u8]) {
    for (s, d) in src
        .as_chunks::<4>()
        .0
        .iter()
        .zip(dst.as_chunks_mut::<4>().0)
    {
        over(d, *s, 255);
    }
}

#[inline]
fn over(dst: &mut [u8; 4], src: [u8; 4], opacity: u8) {
    match ((u16::from(src[3]) * u16::from(opacity) + 127) / 255) as u8 {
        0 => {}
        255 => *dst = src,
        a => blend(dst, src, a),
    }
}

#[inline]
pub(crate) fn blend(dst: &mut [u8; 4], src: [u8; 4], alpha: u8) {
    let a = u16::from(alpha);
    for i in 0..3 {
        let n = u16::from(src[i]) * a + u16::from(dst[i]) * (255 - a) + 127;
        dst[i] = ((n + (n >> 8)) >> 8) as u8;
    }
    dst[3] = 255;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(w: i32, h: i32) -> Rect {
        Rect::new(
            Fixed::ZERO,
            Fixed::ZERO,
            Fixed::from_int(w),
            Fixed::from_int(h),
        )
    }

    #[test]
    fn falling_shapes_reveal_the_composited_scene_once_and_only_near_the_player() {
        let mut grid = Grid::new(view(641, 359)).unwrap();
        let scene = Color::rgb(230, 128, 28);
        let rock = Color::rgb(30, 14, 48);
        let center = Point::new(Fixed::from_int(320), Fixed::from_int(180));
        grid.fill(grid.view, scene, None);
        let before = grid.rgba.clone();
        let patch = Underlay::capture(&grid, center, Fixed::from_int(48)).unwrap();
        // Capture + reveal without an overlap must be byte-identical.
        patch.reveal(&mut grid);
        assert_eq!(grid.rgba, before);
        for _ in 0..3 {
            grid.fill(grid.view, rock, None);
        }
        patch.reveal(&mut grid);
        let [x, y] = patch.center;
        let at = |offset| grid.rgba[((y * grid.width + x + offset) * 4) as usize];
        assert!((190..210).contains(&at(0)));
        assert!(at(patch.radius - 1) < at(0));
        assert_eq!(at(patch.radius), rock.r);
        assert_eq!(at(-patch.radius), rock.r);
        // Corner clipping and a very close perspective projection.
        for x in [-8, 648] {
            for y in [-8, 368] {
                let c = Point::new(Fixed::from_int(x), Fixed::from_int(y));
                Underlay::capture(&grid, c, Fixed::from_int(800))
                    .unwrap()
                    .reveal(&mut grid);
            }
        }
        let off = Point::new(Fixed::from_int(-150), Fixed::ZERO);
        assert!(Underlay::capture(&grid, off, Fixed::from_int(32)).is_none());
    }

    #[test]
    fn backdrop_covers_odd_edges_and_keeps_the_voxel_grid_aligned() {
        for v in [
            view(1280, 720),
            view(1279, 719),
            view(845, 391),
            view(391, 845),
            view(640, 293),
        ] {
            let mut g = Grid::new(v).unwrap();
            g.rgba.fill(39);
            g.fill(v, Color::rgb(1, 2, 3), None);
            assert!(
                g.rgba
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .all(|&s| s == [1, 2, 3, 255])
            );
            let (origin, sx, sy, [w, h]) = placement(v);
            let [l, t, r, b] = g.bounds(Rect::new(
                origin.x,
                origin.y,
                sx * i32::from(w),
                sy * i32::from(h),
            ));
            assert!(l >= 0 && t >= 0 && r <= g.width && b <= g.height);
            assert_eq!((r - l, b - t), (i32::from(w), i32::from(h)));
        }
    }

    #[test]
    fn scaled_and_aligned_blits_match_clipped_pixel_centres() {
        let v = view(1280, 720);
        let mut g = Grid::new(v).unwrap();
        let (width, height) = (37, 13);
        let pixels: Vec<_> = (0..width * height)
            .flat_map(|i| {
                let alpha = match i / 8 % 4 {
                    0 => 0,
                    1 => 255,
                    _ => (i * 19) as u8,
                };
                [i as u8, 16, 95, alpha]
            })
            .collect();
        let tex = Texture::from_ref(&pixels, width, height, ColorFormat::RGBA8888).unwrap();
        for (x, y, w, h, opa) in [
            (0, 0, 37, 13, 255),
            (-5, -1, 37, 13, 255),
            (-17, 2, 197, 49, 255),
            (620, 310, 39, 82, 127),
            (3, -2, 18, 6, 70),
        ] {
            g.fill(v, Color::rgb(220, 171, 10), None);
            let mut rect = view(2 * w, 2 * h);
            rect.x = Fixed::from_int(x * 2);
            rect.y = Fixed::from_int(y * 2);
            g.blit(rect, &tex, opa);
            for (i, d) in g.rgba.as_chunks::<4>().0.iter().enumerate() {
                let dx = i as i32 % g.width - x;
                let dy = i as i32 / g.width - y;
                let mut expected = [220, 171, 10, 255];
                if (0..w).contains(&dx) && (0..h).contains(&dy) {
                    let sx = (2 * dx + 1) * i32::from(width) / (2 * w);
                    let sy = (2 * dy + 1) * i32::from(height) / (2 * h);
                    let s = pixels.as_chunks::<4>().0[(sy * i32::from(width) + sx) as usize];
                    let a = ((u16::from(s[3]) * u16::from(opa) + 127) / 255) as u8;
                    blend(&mut expected, s, a);
                }
                assert_eq!(*d, expected);
            }
        }
    }

    #[test]
    fn clipped_translucent_art_and_borders_composite_once() {
        let v = view(1280, 720);
        let mut g = Grid::new(v).unwrap();
        g.fill(v, Color::rgb(0, 0, 0), None);
        let rgba = [17, 9, 2, 0, 250, 0, 0, 128, 0, 0, 0, 0, 0, 250, 0, 255];
        let texture = Texture::from_ref(&rgba, 2, 2, ColorFormat::RGBA8888).unwrap();
        let mut a = view(4, 4);
        a.x = Fixed::from_int(-2);
        g.blit(a, &texture, 255);
        assert_eq!(g.rgba[..4], [125, 0, 0, 255]);
        let n = g.width as usize * 4;
        assert_eq!(g.rgba[n..n + 4], [0, 250, 0, 255]);
        g.blit(a, &texture, 128);
        assert_eq!(g.rgba[..4], [156, 0, 0, 255]);
        g.fill(
            view(10, 10),
            Color::rgba(0, 0, 250, 128),
            Some(Fixed::from_int(2)),
        );
        assert_eq!(g.rgba[2], 125);
        assert_eq!(g.rgba[18], 125);
        assert_eq!(g.rgba[n + 6], 0);
    }
}
