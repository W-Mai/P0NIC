//! A surface wrapper that rasterizes at a reduced internal resolution and
//! presents the result upscaled to the inner surface.
//!
//! The software rasterizer writes the framebuffer the surface hands it, so its
//! cost follows the *physical* pixel count, not the logical layout size. The
//! only way to cut frame time on a HiDPI window is to shrink that framebuffer.
//! [`ScaledSurface`] owns a smaller one, reports it to the framework as the
//! physical size, and nearest-neighbour upscales each damaged region into the
//! inner surface before it presents.
//!
//! Two independent knobs:
//!
//! * `divisor` — internal physical pixels per output pixel along each axis
//!   (`1` keeps the inner framebuffer, `2` renders a quarter of the pixels).
//! * `logical` — the layout size the UI is authored against. Overriding it
//!   makes the UI more compact without touching the framebuffer.

use mirui::render::texture::{ColorFormat, Texture};
use mirui::surface::{
    BackbufferPersistence, DisplayInfo, FramebufferAccess, InputEvent, RedrawStrategy, Surface,
    SurfaceSizeControl,
};
use mirui::types::{Fixed, PhysicalRect};

/// Wraps a CPU-framebuffer surface, optionally rendering at a lower resolution.
pub struct ScaledSurface<S> {
    inner: S,
    divisor: u16,
    logical: Option<(u16, u16)>,
    /// Internal framebuffer; empty while `divisor == 1`, which borrows the inner one.
    buf: Vec<u8>,
    /// One upscaled output row, reused across rows and frames.
    row: Vec<u8>,
    width: u16,
    height: u16,
    out_width: u16,
    out_height: u16,
    inner_logical: (u16, u16),
}

impl<S: FramebufferAccess> ScaledSurface<S> {
    /// `divisor` is the output-to-internal pixel ratio along each axis; 0 picks
    /// the inner surface's own HiDPI factor, so a 2x display renders at 1x
    /// logical. `logical` overrides the layout size the framework sees.
    pub fn new(inner: S, divisor: u16, logical: Option<(u16, u16)>) -> Self {
        let divisor = if divisor == 0 {
            let logical_width: u32 = u32::from(inner.display_info().width);
            let (physical_width, _) = inner.physical_size();
            (physical_width / logical_width.max(1)).clamp(1, 16) as u16
        } else {
            divisor.max(1)
        };
        let mut surface = Self {
            inner,
            divisor,
            logical,
            buf: Vec::new(),
            row: Vec::new(),
            width: 0,
            height: 0,
            out_width: 0,
            out_height: 0,
            inner_logical: (0, 0),
        };
        surface.sync();
        surface
    }

    /// Internal physical size, and the output size it presents to.
    pub fn sizes(&self) -> ((u16, u16), (u16, u16)) {
        ((self.width, self.height), (self.out_width, self.out_height))
    }

    /// Re-derive the internal geometry after the inner surface resized.
    fn sync(&mut self) {
        let (ow, oh) = self.inner.physical_size();
        let (ow, oh) = (
            ow.clamp(1, u32::from(u16::MAX)) as u16,
            oh.clamp(1, u32::from(u16::MAX)) as u16,
        );
        let info = self.inner.display_info();
        if (ow, oh) == (self.out_width, self.out_height)
            && (info.width, info.height) == self.inner_logical
        {
            return;
        }
        let (w, h) = if self.divisor == 1 {
            (ow, oh)
        } else {
            (
                ow.div_ceil(self.divisor).max(1),
                oh.div_ceil(self.divisor).max(1),
            )
        };
        let len = usize::from(w) * usize::from(h) * 4;
        self.buf.clear();
        self.buf.resize(len, 0);
        self.row.clear();
        self.row.resize(usize::from(ow) * 4, 0);
        self.width = w;
        self.height = h;
        self.out_width = ow;
        self.out_height = oh;
        self.inner_logical = (info.width, info.height);
    }

    fn logical_size(&self) -> (u16, u16) {
        self.logical.unwrap_or(self.inner_logical)
    }

    /// Pointer coordinates arrive in the inner surface's logical units; rescale
    /// them when this surface reports a different logical size.
    fn remap(&self, event: InputEvent) -> InputEvent {
        let Some((lw, lh)) = self.logical else {
            return event;
        };
        let (iw, ih) = self.inner_logical;
        if (lw, lh) == (iw, ih) {
            return event;
        }
        let rx = Fixed::from_ratio(i32::from(lw), i32::from(iw.max(1)));
        let ry = Fixed::from_ratio(i32::from(lh), i32::from(ih.max(1)));
        match event {
            InputEvent::PointerDown { kind, id, x, y } => InputEvent::PointerDown {
                kind,
                id,
                x: x * rx,
                y: y * ry,
            },
            InputEvent::PointerMove { kind, id, x, y } => InputEvent::PointerMove {
                kind,
                id,
                x: x * rx,
                y: y * ry,
            },
            InputEvent::PointerUp { kind, id, x, y } => InputEvent::PointerUp {
                kind,
                id,
                x: x * rx,
                y: y * ry,
            },
            InputEvent::PointerCancel { kind, id, x, y } => InputEvent::PointerCancel {
                kind,
                id,
                x: x * rx,
                y: y * ry,
            },
            InputEvent::Wheel { dx, dy, x, y } => InputEvent::Wheel {
                dx,
                dy,
                x: x * rx,
                y: y * ry,
            },
            other => other,
        }
    }
}

impl<S: Surface> mirui::core::cache::InspectCaches for ScaledSurface<S> {}

impl<S: FramebufferAccess> Surface for ScaledSurface<S> {
    fn display_info(&self) -> DisplayInfo {
        let (width, height) = self.logical_size();
        DisplayInfo {
            width,
            height,
            scale: Fixed::from_ratio(i32::from(self.width), i32::from(width.max(1))),
            format: ColorFormat::RGBA8888,
        }
    }

    fn physical_size(&self) -> (u32, u32) {
        (u32::from(self.width), u32::from(self.height))
    }

    fn flush(&mut self, area: PhysicalRect) -> Result<(), mirui::render::RenderError> {
        if self.divisor == 1 {
            return self.inner.flush(area);
        }
        self.sync();
        let d = self.divisor;
        let x0 = area.x().min(self.width);
        let y0 = area.y().min(self.height);
        let x1 = area.right().min(self.width);
        let y1 = area.bottom().min(self.height);
        if x1 <= x0 || y1 <= y0 {
            return Ok(());
        }
        let ox0 = x0 * d;
        let oy0 = y0 * d;
        let ox1 = (x1 * d).min(self.out_width);
        let oy1 = (y1 * d).min(self.out_height);
        if ox1 <= ox0 || oy1 <= oy0 {
            return Ok(());
        }
        {
            let mut target = self.inner.framebuffer();
            let mut pixels = target.pixels_mut()?;
            let dst = pixels.bytes_mut();
            let in_stride = usize::from(self.width) * 4;
            let out_stride = usize::from(self.out_width) * 4;
            let row_bytes = usize::from(ox1 - ox0) * 4;
            let repeat = usize::from(d);
            for iy in y0..y1 {
                let src_start = usize::from(iy) * in_stride + usize::from(x0) * 4;
                let src_end = usize::from(iy) * in_stride + usize::from(x1) * 4;
                let mut written = 0;
                for px in self.buf[src_start..src_end].as_chunks::<4>().0 {
                    for _ in 0..repeat {
                        if written + 4 > row_bytes {
                            break;
                        }
                        self.row[written..written + 4].copy_from_slice(px);
                        written += 4;
                    }
                    if written >= row_bytes {
                        break;
                    }
                }
                let first = usize::from(iy) * repeat;
                for oy in first..(first + repeat).min(usize::from(oy1)) {
                    let start = oy * out_stride + usize::from(ox0) * 4;
                    dst[start..start + row_bytes].copy_from_slice(&self.row[..row_bytes]);
                }
            }
        }
        let Some(rect) = PhysicalRect::new(ox0, oy0, ox1 - ox0, oy1 - oy0) else {
            return Ok(());
        };
        self.inner.flush(rect)
    }

    fn begin_flush(&mut self) -> Result<(), mirui::render::RenderError> {
        self.inner.begin_flush()
    }

    fn end_flush(&mut self) -> Result<(), mirui::render::RenderError> {
        self.inner.end_flush()
    }

    fn abort_flush(&mut self) {
        self.inner.abort_flush();
    }

    fn frame_end(&mut self) -> Result<(), mirui::render::RenderError> {
        self.inner.frame_end()
    }

    fn poll_event(&mut self) -> Option<InputEvent> {
        let event = self.inner.poll_event()?;
        self.sync();
        Some(self.remap(event))
    }

    fn needs_redraw(&self) -> bool {
        self.inner.needs_redraw()
    }

    fn persistence(&self) -> BackbufferPersistence {
        self.inner.persistence()
    }

    fn redraw_strategy(&self) -> RedrawStrategy {
        self.inner.redraw_strategy()
    }

    fn buffer_count(&self) -> usize {
        self.inner.buffer_count()
    }

    fn size_control(&mut self) -> Option<SurfaceSizeControl> {
        self.inner.size_control()
    }

    fn set_text_input(&mut self, state: Option<mirui::ui::text_input::TextInputState>) {
        self.inner.set_text_input(state);
    }

    fn write_clipboard(
        &mut self,
        request: mirui::ui::clipboard::ClipboardWrite,
    ) -> mirui::ui::clipboard::ClipboardDispatch {
        self.inner.write_clipboard(request)
    }

    fn read_clipboard(
        &mut self,
        request: mirui::ui::clipboard::ClipboardRead,
    ) -> mirui::ui::clipboard::ClipboardDispatch {
        self.inner.read_clipboard(request)
    }
}

impl<S: FramebufferAccess> FramebufferAccess for ScaledSurface<S> {
    fn framebuffer(&mut self) -> Texture<'_> {
        if self.divisor == 1 {
            return self.inner.framebuffer();
        }
        Texture::new(
            &mut self.buf,
            self.width,
            self.height,
            ColorFormat::RGBA8888,
        )
        .expect("scaled framebuffer")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mirui::surface::PointerKind;
    use mirui::surface::framebuf::FramebufSurface;
    use std::cell::RefCell;
    use std::rc::Rc;

    type Seen = Rc<RefCell<Vec<u8>>>;

    fn inner(
        width: u16,
        height: u16,
        scale: Fixed,
        seen: Seen,
    ) -> FramebufSurface<impl FnMut(&[u8], PhysicalRect)> {
        FramebufSurface::with_scale(width, height, scale, move |buf, _area| {
            *seen.borrow_mut() = buf.to_vec();
        })
    }

    fn paint_internal<S: FramebufferAccess>(
        surface: &mut S,
        mut write: impl FnMut(usize, &mut [u8]),
    ) {
        let mut target = surface.framebuffer();
        let mut pixels = target.pixels_mut().expect("pixels");
        for (index, px) in pixels
            .bytes_mut()
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .enumerate()
        {
            write(index, px);
        }
    }

    #[test]
    fn flush_repeats_each_internal_pixel_across_the_output() {
        let seen = Seen::default();
        let mut surface = ScaledSurface::new(inner(8, 4, Fixed::ONE, Rc::clone(&seen)), 2, None);
        assert_eq!(surface.sizes(), ((4, 2), (8, 4)));
        paint_internal(&mut surface, |index, px| {
            px.copy_from_slice(&[index as u8, 1, 2, 255]);
        });
        surface
            .flush(PhysicalRect::new(0, 0, 4, 2).expect("rect"))
            .expect("flush");
        let out = seen.borrow();
        assert_eq!(out.len(), 8 * 4 * 4);
        for y in 0..4usize {
            for x in 0..8usize {
                let source = (y / 2) * 4 + (x / 2);
                assert_eq!(out[(y * 8 + x) * 4], source as u8, "pixel {x},{y}");
            }
        }
    }

    #[test]
    fn flush_covers_only_the_damaged_output_region() {
        let seen = Seen::default();
        let mut surface = ScaledSurface::new(inner(8, 4, Fixed::ONE, Rc::clone(&seen)), 2, None);
        paint_internal(&mut surface, |_, px| px.copy_from_slice(&[7, 7, 7, 255]));
        surface
            .flush(PhysicalRect::new(0, 0, 4, 2).expect("rect"))
            .expect("full flush");
        paint_internal(&mut surface, |index, px| {
            px.copy_from_slice(&[index as u8 + 100, 0, 0, 255]);
        });
        surface
            .flush(PhysicalRect::new(1, 0, 2, 1).expect("rect"))
            .expect("partial flush");
        let out = seen.borrow();
        for y in 0..4usize {
            for x in 0..8usize {
                let at = (y * 8 + x) * 4;
                let inside = (2..6).contains(&x) && y < 2;
                let expected = if inside {
                    (y / 2) * 4 + (x / 2) + 100
                } else {
                    7
                };
                assert_eq!(out[at], expected as u8, "pixel {x},{y}");
            }
        }
    }

    #[test]
    fn divisor_one_borrows_the_inner_framebuffer() {
        let seen = Seen::default();
        let mut surface = ScaledSurface::new(inner(8, 4, Fixed::ONE, Rc::clone(&seen)), 1, None);
        assert_eq!(surface.sizes(), ((8, 4), (8, 4)));
        paint_internal(&mut surface, |_, px| px.copy_from_slice(&[9, 9, 9, 255]));
        surface
            .flush(PhysicalRect::new(0, 0, 8, 4).expect("rect"))
            .expect("flush");
        assert_eq!(seen.borrow()[..4], [9, 9, 9, 255]);
    }

    #[test]
    fn logical_override_rescales_pointer_coordinates() {
        let seen = Seen::default();
        let surface = ScaledSurface::new(inner(1280, 720, Fixed::ONE, seen), 1, Some((640, 360)));
        let info = surface.display_info();
        assert_eq!((info.width, info.height), (640, 360));
        assert_eq!(info.scale, Fixed::from_int(2));
        assert_eq!(surface.physical_size(), (1280, 720));
        let event = InputEvent::PointerDown {
            kind: PointerKind::Mouse,
            id: 0,
            x: Fixed::from_int(1280),
            y: Fixed::from_int(720),
        };
        match surface.remap(event) {
            InputEvent::PointerDown { x, y, .. } => {
                assert_eq!(x, Fixed::from_int(640));
                assert_eq!(y, Fixed::from_int(360));
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn uneven_divisor_clips_the_last_output_column() {
        let seen = Seen::default();
        let mut surface = ScaledSurface::new(inner(10, 4, Fixed::ONE, Rc::clone(&seen)), 3, None);
        assert_eq!(surface.sizes(), ((4, 2), (10, 4)));
        paint_internal(&mut surface, |index, px| {
            px.copy_from_slice(&[index as u8, 0, 0, 255]);
        });
        surface
            .flush(PhysicalRect::new(0, 0, 4, 2).expect("rect"))
            .expect("flush");
        let out = seen.borrow();
        assert_eq!(out.len(), 10 * 4 * 4);
        for y in 0..4usize {
            for x in 0..10usize {
                let source = (y / 3).min(1) * 4 + (x / 3).min(3);
                assert_eq!(out[(y * 10 + x) * 4], source as u8, "pixel {x},{y}");
            }
        }
    }
}
