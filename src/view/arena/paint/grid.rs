//! Blend the world on the same integer grid used by the floor and actors.
//! A single opaque blit crosses into the host renderer. Text, bars and
//! menus still go directly to the host at the display's own pixel density.
use std::cell::Cell;

use mirui::prelude::*;
use mirui::render::texture::{ColorFormat, Texture};

use crate::view::arena::camera::placement;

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
        if !(1..=642).contains(&width) || !(1..=642).contains(&height) {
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
        // Floor, actor and wall textures are already at the grid resolution.
        // Avoid both coordinate division and sampling transparent actor texels.
        for y in y0..y1 {
            let row = (y * self.width + x0) as usize * 4;
            let len = (x1 - x0) as usize * 4;
            let out = &mut self.rgba[row..row + len];
            let sy = ((i64::from(y - t) * 2 + 1) * i64::from(h) / (2 * i64::from(b - t))) as i32;
            if direct && w == r - l && opacity == 255 {
                let i = sy as usize * pixels.stride() + (x0 - l) as usize * 4;
                let src = &pixels.bytes()[i..i + len];
                for (s, d) in src
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .zip(out.as_chunks_mut::<4>().0)
                {
                    match s[3] {
                        0 => {}
                        255 => *d = *s,
                        a => blend(d, *s, a),
                    }
                }
            } else {
                for (x, d) in (x0..x1).zip(out.as_chunks_mut::<4>().0) {
                    let sx =
                        ((i64::from(x - l) * 2 + 1) * i64::from(w) / (2 * i64::from(r - l))) as i32;
                    let c = pixels.get_pixel(sx, sy);
                    let a = ((u16::from(c.a) * u16::from(opacity) + 127) / 255) as u8;
                    if a > 0 {
                        blend(d, [c.r, c.g, c.b, c.a], a);
                    }
                }
            }
        }
    }
}

#[inline]
fn blend(dst: &mut [u8; 4], src: [u8; 4], alpha: u8) {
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
            assert!(g.rgba.chunks_exact(4).all(|s| s == [1, 2, 3, 255]));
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
