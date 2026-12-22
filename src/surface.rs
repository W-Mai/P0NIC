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
//! Three independent knobs:
//!
//! * `divisor` — internal physical pixels per output pixel along each axis
//!   (`1` keeps the inner framebuffer, `2` renders a quarter of the pixels).
//! * a fixed internal size ([`ScaledSurface::with_internal_size`]) — render
//!   into exactly that framebuffer whatever the window is, upscaled to the
//!   window with nearest-neighbour sampling. The ratio may be fractional, and
//!   a window resize leaves the internal resolution alone.
//! * `logical` — the layout size the UI is authored against. Overriding it
//!   makes the UI more compact without touching the framebuffer.

use std::cell::Cell;
use std::rc::Rc;

use mirui::render::texture::{ColorFormat, Texture};
use mirui::surface::{
    BackbufferPersistence, DisplayInfo, FramebufferAccess, InputEvent, RedrawStrategy, Surface,
    SurfaceSizeControl,
};
use mirui::types::{Fixed, PhysicalRect};

use crate::settings::RenderChoice;

/// A cheap handle a host keeps to change the internal resolution while the
/// surface itself lives inside the app. The request lands on the next `sync`.
#[derive(Clone, Default)]
pub struct ResolutionHandle(Rc<Cell<Option<RenderChoice>>>);

impl ResolutionHandle {
    /// Asks for a render resolution; the surface applies it on its next sync.
    pub fn request(&self, choice: RenderChoice) {
        self.0.set(Some(choice));
    }

    /// The choice a host asked for and the surface has not applied yet.
    pub fn requested(&self) -> Option<RenderChoice> {
        self.0.get()
    }

    fn take(&self) -> Option<RenderChoice> {
        self.0.take()
    }
}

/// Wraps a CPU-framebuffer surface, optionally rendering at a lower resolution.
pub struct ScaledSurface<S> {
    // Drop the watch before dropping SDL itself.
    #[cfg(all(feature = "desktop", not(target_arch = "wasm32")))]
    mouse: Option<crate::input::mouse::desktop::Registration>,
    inner: S,
    divisor: u16,
    ui_only: bool,
    logical: Option<(u16, u16)>,
    /// Internal framebuffer size that does not follow the window.
    fixed: Option<(u16, u16)>,
    /// Keep the preset itself so aspect changes can recompute its long edge.
    preset: Option<RenderChoice>,
    /// Render resolution a host asked for while the app owns this surface.
    pending: ResolutionHandle,
    /// Whether the inner framebuffer is handed to the framework unchanged.
    passthrough: bool,
    /// Internal framebuffer; empty while `passthrough`.
    buf: Vec<u8>,
    /// One upscaled output row, reused across rows and frames.
    row: Vec<u8>,
    /// Output column to internal column, and the first output column of each
    /// internal column. Both are rebuilt only when the geometry changes.
    xmap: Vec<u16>,
    ymap: Vec<u16>,
    xfirst: Vec<u16>,
    yfirst: Vec<u16>,
    width: u16,
    height: u16,
    out_width: u16,
    out_height: u16,
    inner_logical: (u16, u16),
}

#[cfg(all(feature = "desktop", not(target_arch = "wasm32")))]
impl ScaledSurface<mirui::surface::sdl::SdlSurface> {
    /// Route auxiliary mouse buttons separately from taps on the game's SDL window.
    pub fn with_combat_mouse(mut self) -> Self {
        self.mouse = Some(crate::input::mouse::desktop::Registration::new());
        self
    }
}

impl<S: FramebufferAccess> ScaledSurface<S> {
    /// `divisor` is the output-to-internal pixel ratio along each axis; 0 picks
    /// automatic sizing based on the inner surface's logical dimensions.
    /// `logical` overrides the layout size the framework sees.
    pub fn new(inner: S, divisor: u16, logical: Option<(u16, u16)>) -> Self {
        Self::build(inner, divisor, logical, false)
    }

    /// A stable, bounded presentation surface for UI and text, independent
    /// of the world texture chosen in the settings menu.
    pub fn for_ui(inner: S, logical: Option<(u16, u16)>) -> Self {
        Self::build(inner, 1, logical, true)
    }

    fn build(inner: S, divisor: u16, logical: Option<(u16, u16)>, ui_only: bool) -> Self {
        let preset = (divisor == 0).then_some(RenderChoice::Window);
        let divisor = if divisor == 0 {
            let logical_width: u32 = u32::from(inner.display_info().width);
            let (physical_width, _) = inner.physical_size();
            (physical_width / logical_width.max(1)).clamp(1, 16) as u16
        } else {
            divisor.max(1)
        };
        let mut surface = Self {
            #[cfg(all(feature = "desktop", not(target_arch = "wasm32")))]
            mouse: None,
            inner,
            divisor,
            ui_only,
            logical,
            fixed: None,
            preset,
            pending: ResolutionHandle::default(),
            passthrough: false,
            buf: Vec::new(),
            row: Vec::new(),
            xmap: Vec::new(),
            ymap: Vec::new(),
            xfirst: Vec::new(),
            yfirst: Vec::new(),
            width: 0,
            height: 0,
            out_width: 0,
            out_height: 0,
            inner_logical: (0, 0),
        };
        surface.sync();
        surface
    }

    /// Render into exactly `width` x `height` physical pixels and upscale to
    /// the window, whatever size the window is or becomes. Overrides `divisor`
    /// and any share of the window.
    pub fn with_internal_size(mut self, width: u16, height: u16) -> Self {
        self.fixed = Some((width.max(1), height.max(1)));
        self.preset = None;
        self.resync();
        self
    }

    /// Internal physical size, and the output size it presents to.
    pub fn sizes(&self) -> ((u16, u16), (u16, u16)) {
        ((self.width, self.height), (self.out_width, self.out_height))
    }

    /// A handle that changes the internal size while the app owns this
    /// surface. The width follows the window's aspect.
    pub fn resolution_handle(&self) -> ResolutionHandle {
        self.pending.clone()
    }

    /// Render into exactly `width` x `height` physical pixels from the next
    /// frame on; `(0, 0)` goes back to following the window. Works while the
    /// surface is passthrough: the internal framebuffer is allocated, or
    /// released, here.
    pub fn set_internal_size(&mut self, width: u16, height: u16) {
        self.fixed = if width == 0 || height == 0 {
            None
        } else {
            Some((width.max(1), height.max(1)))
        };
        self.preset = None;
        self.resync();
    }

    /// Whether the inner framebuffer is used directly, without a copy.
    pub fn is_passthrough(&self) -> bool {
        self.passthrough
    }

    /// Output pixels per internal pixel along each axis.
    pub fn upscale(&self) -> (Fixed, Fixed) {
        (
            Fixed::from_ratio(i32::from(self.out_width), i32::from(self.width.max(1))),
            Fixed::from_ratio(i32::from(self.out_height), i32::from(self.height.max(1))),
        )
    }

    /// Drop the cached geometry so the next `sync` rebuilds it.
    fn resync(&mut self) {
        self.out_width = 0;
        self.out_height = 0;
        self.inner_logical = (0, 0);
        self.sync();
    }

    /// Re-derive the internal geometry after the inner surface resized. A
    /// fixed internal size survives the resize; only the sampling maps change.
    fn sync(&mut self) {
        if let Some(choice) = self.pending.take()
            && self.preset != Some(choice)
        {
            self.fixed = None;
            self.preset = Some(choice);
            self.out_width = 0;
        }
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
        let logical = self.logical.unwrap_or((info.width, info.height));
        let (w, h) = if let Some(preset) = self.preset {
            preset.render_size((info.width, info.height))
        } else if let Some(fixed) = self.fixed {
            fixed
        } else if self.ui_only {
            ui_surface_size((ow, oh), logical)
        } else {
            (ow.div_ceil(self.divisor), oh.div_ceil(self.divisor))
        };
        let passthrough = (w, h) == (ow, oh);
        if passthrough {
            self.buf = Vec::new();
        } else {
            self.buf.clear();
            self.buf.resize(usize::from(w) * usize::from(h) * 4, 0);
        }
        self.row.clear();
        self.row.resize(usize::from(ow) * 4, 0);
        build_axis(ow, w, &mut self.xmap, &mut self.xfirst);
        build_axis(oh, h, &mut self.ymap, &mut self.yfirst);
        self.width = w;
        self.height = h;
        self.passthrough = passthrough;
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
            InputEvent::PointerDown {
                kind,
                id,
                button,
                x,
                y,
            } => InputEvent::PointerDown {
                kind,
                id,
                button,
                x: x * rx,
                y: y * ry,
            },
            InputEvent::PointerMove { kind, id, x, y } => InputEvent::PointerMove {
                kind,
                id,
                x: x * rx,
                y: y * ry,
            },
            InputEvent::PointerUp {
                kind,
                id,
                button,
                x,
                y,
            } => InputEvent::PointerUp {
                kind,
                id,
                button,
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
        self.sync();
        if self.passthrough {
            return self.inner.flush(area);
        }
        let x0 = area.x().min(self.width);
        let y0 = area.y().min(self.height);
        let x1 = area.right().min(self.width);
        let y1 = area.bottom().min(self.height);
        if x1 <= x0 || y1 <= y0 {
            return Ok(());
        }
        let ox0 = self.xfirst[usize::from(x0)];
        let ox1 = self.xfirst[usize::from(x1)];
        let oy0 = self.yfirst[usize::from(y0)];
        let oy1 = self.yfirst[usize::from(y1)];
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
            if self.out_width == self.width.saturating_mul(2)
                && self.out_height == self.height.saturating_mul(2)
            {
                // Exact 2× Retina fast path: write duplicated 8-byte pixel pairs
                // directly into row 0 and memcpy into row 1 without table lookups.
                let sx0 = usize::from(x0);
                let sx1 = usize::from(x1);
                let dx_off = usize::from(ox0) * 4;
                for iy in usize::from(y0)..usize::from(y1) {
                    let src_row = &self.buf[iy * in_stride + sx0 * 4..iy * in_stride + sx1 * 4];
                    let row0 = (iy * 2) * out_stride + dx_off;
                    let row1 = row0 + out_stride;
                    for (pair, px) in dst[row0..row0 + row_bytes]
                        .as_chunks_mut::<8>()
                        .0
                        .iter_mut()
                        .zip(src_row.as_chunks::<4>().0.iter())
                    {
                        pair[0..4].copy_from_slice(px);
                        pair[4..8].copy_from_slice(px);
                    }
                    dst.copy_within(row0..row0 + row_bytes, row1);
                }
            } else {
                let mut built: Option<u16> = None;
                for oy in oy0..oy1 {
                    let iy = self.ymap[usize::from(oy)];
                    if built != Some(iy) {
                        let source = usize::from(iy) * in_stride;
                        let src = &self.buf[source..source + in_stride];
                        for (offset, px) in self.row[..row_bytes]
                            .as_chunks_mut::<4>()
                            .0
                            .iter_mut()
                            .enumerate()
                        {
                            let ix = usize::from(self.xmap[usize::from(ox0) + offset]);
                            px.copy_from_slice(&src[ix * 4..ix * 4 + 4]);
                        }
                        built = Some(iy);
                    }
                    let start = usize::from(oy) * out_stride + usize::from(ox0) * 4;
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
        let event = self.inner.poll_event();
        self.sync();
        let event = self.remap(event?);
        #[cfg(all(feature = "desktop", not(target_arch = "wasm32")))]
        let event = match &self.mouse {
            Some(watch) => watch.translate(event),
            None => event,
        };
        #[cfg(any(feature = "desktop", target_arch = "wasm32", test))]
        crate::input::mouse::observe(&event);
        match event {
            InputEvent::PointerDown {
                kind: mirui::surface::PointerKind::Touch,
                id,
                x,
                y,
                ..
            } => crate::touch::push_touch(crate::touch::TouchPhase::Down, i32::from(id), x, y),
            InputEvent::PointerMove {
                kind: mirui::surface::PointerKind::Touch,
                id,
                x,
                y,
            } => crate::touch::push_touch(crate::touch::TouchPhase::Move, i32::from(id), x, y),
            InputEvent::PointerUp {
                kind: mirui::surface::PointerKind::Touch,
                id,
                x,
                y,
                ..
            } => crate::touch::push_touch(crate::touch::TouchPhase::Up, i32::from(id), x, y),
            InputEvent::PointerCancel {
                kind: mirui::surface::PointerKind::Touch,
                id,
                x,
                y,
            } => crate::touch::push_touch(crate::touch::TouchPhase::Cancel, i32::from(id), x, y),
            _ => {}
        }
        Some(event)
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

impl<S: FramebufferAccess> mirui::render::factory::DefaultRenderer for ScaledSurface<S> {
    type Factory = mirui::render::factory::SwRendererFactory;

    fn default_renderer(&self) -> Self::Factory {
        mirui::render::factory::SwRendererFactory::default()
    }
}

impl<S: FramebufferAccess> FramebufferAccess for ScaledSurface<S> {
    fn framebuffer(&mut self) -> Texture<'_> {
        self.sync();
        if self.passthrough {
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

/// Pick a bounded UI framebuffer size (`<= 2560×1440`) that prefers an exact
/// integer multiple (`1×` or `2×`) of the logical viewport. This prevents
/// Windows 125%/150% DPI laptops, MacBook Pro 14"/16" fullscreen, and 4K
/// fullscreen windows from landing on fractional `display.scale` values that
/// force `SwRenderer::blit_fractional` every frame, while preserving crisp
/// integer bitmap glyphs and unlocking `ScaledSurface`'s 2× Retina fast path.
fn ui_surface_size(physical: (u16, u16), logical: (u16, u16)) -> (u16, u16) {
    let (cw, ch) = crate::settings::fit_size(physical, 2560, 1440);
    let (lw, lh) = (logical.0.max(1), logical.1.max(1));
    let scale = (cw / lw).min(ch / lh).clamp(1, 2);
    let (sw, sh) = (lw.saturating_mul(scale), lh.saturating_mul(scale));
    if sw <= cw && sh <= ch {
        (sw, sh)
    } else {
        (cw, ch)
    }
}

/// Nearest-neighbour sampling of `inner` output pixels over `outer` output
/// pixels, plus the first output pixel that maps to each internal pixel.
fn build_axis(outer: u16, inner: u16, map: &mut Vec<u16>, first: &mut Vec<u16>) {
    map.clear();
    map.reserve(usize::from(outer));
    for index in 0..outer {
        map.push((u32::from(index) * u32::from(inner) / u32::from(outer)) as u16);
    }
    first.clear();
    first.reserve(usize::from(inner) + 1);
    let mut next = 0usize;
    for index in 0..=inner {
        while next < map.len() && usize::from(map[next]) < usize::from(index) {
            next += 1;
        }
        first.push(next as u16);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mirui::surface::PointerKind;
    use mirui::surface::framebuf::FramebufSurface;
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    type Seen = Rc<RefCell<Vec<u8>>>;

    fn inner(
        width: u16,
        height: u16,
        scale: Fixed,
        seen: Seen,
    ) -> FramebufSurface<impl FnMut(&[u8], PhysicalRect)> {
        FramebufSurface::builder(width, height, move |buf, _area| {
            *seen.borrow_mut() = buf.to_vec();
        })
        .scale(scale)
        .build()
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
            button: mirui::input::event::input::PointerButton::Primary,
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
    fn uneven_divisor_samples_nearest_neighbour() {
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
                let source = (y * 2 / 4) * 4 + (x * 4 / 10);
                assert_eq!(out[(y * 10 + x) * 4], source as u8, "pixel {x},{y}");
            }
        }
    }
    /// A surface whose physical size the test can change, to exercise resizes.
    struct Resizable {
        size: Rc<Cell<(u16, u16)>>,
        buf: Vec<u8>,
        seen: Seen,
    }

    impl mirui::core::cache::InspectCaches for Resizable {}

    impl Surface for Resizable {
        fn display_info(&self) -> DisplayInfo {
            let (width, height) = self.size.get();
            DisplayInfo {
                width,
                height,
                scale: Fixed::ONE,
                format: ColorFormat::RGBA8888,
            }
        }

        fn physical_size(&self) -> (u32, u32) {
            let (width, height) = self.size.get();
            (u32::from(width), u32::from(height))
        }

        fn flush(&mut self, _area: PhysicalRect) -> Result<(), mirui::render::RenderError> {
            *self.seen.borrow_mut() = self.buf.clone();
            Ok(())
        }

        fn poll_event(&mut self) -> Option<InputEvent> {
            None
        }
    }

    impl FramebufferAccess for Resizable {
        fn framebuffer(&mut self) -> Texture<'_> {
            let (width, height) = self.size.get();
            let needed = usize::from(width) * usize::from(height) * 4;
            if self.buf.len() != needed {
                self.buf.resize(needed, 0);
            }
            Texture::new(&mut self.buf, width, height, ColorFormat::RGBA8888)
                .expect("test framebuffer")
        }
    }

    #[test]
    fn fixed_internal_size_samples_nearest_neighbour() {
        let seen = Seen::default();
        let mut surface = ScaledSurface::new(inner(10, 4, Fixed::ONE, Rc::clone(&seen)), 1, None)
            .with_internal_size(3, 2);
        assert_eq!(surface.sizes(), ((3, 2), (10, 4)));
        paint_internal(&mut surface, |index, px| {
            px.copy_from_slice(&[index as u8, 0, 0, 255]);
        });
        surface
            .flush(PhysicalRect::new(0, 0, 3, 2).expect("rect"))
            .expect("flush");
        let out = seen.borrow();
        let mut sampled = [false; 6];
        for y in 0..4usize {
            for x in 0..10usize {
                let value = usize::from(out[(y * 10 + x) * 4]);
                assert!(value < 6, "pixel {x},{y} came from {value}");
                sampled[value] = true;
            }
        }
        assert!(
            sampled.iter().all(|hit| *hit),
            "every internal pixel is sampled"
        );
        assert_eq!(out[0], 0, "top-left corner");
        assert_eq!(out[(3 * 10 + 9) * 4], 5, "bottom-right corner");
    }

    #[test]
    fn runtime_preset_survives_resize_and_recomputes_aspect() {
        let size = Rc::new(Cell::new((1280, 720)));
        let inner = Resizable {
            size: Rc::clone(&size),
            buf: Vec::new(),
            seen: Seen::default(),
        };
        let mut surface = ScaledSurface::new(inner, 1, None);
        surface
            .resolution_handle()
            .request(RenderChoice::Height(540));
        for (window, target) in [
            ((1280, 720), (960, 540)),
            ((1920, 1080), (960, 540)),
            ((1024, 768), (720, 540)),
            ((768, 1024), (540, 720)),
        ] {
            size.set(window);
            assert!(surface.poll_event().is_none());
            assert_eq!(surface.sizes(), (target, window));
            assert_eq!(surface.viewport().logical_size(), window);
        }
    }

    #[test]
    fn fixed_internal_size_survives_a_window_resize() {
        let seen = Seen::default();
        let size = Rc::new(Cell::new((10u16, 4u16)));
        let inner = Resizable {
            size: Rc::clone(&size),
            buf: Vec::new(),
            seen: Rc::clone(&seen),
        };
        let mut surface = ScaledSurface::new(inner, 1, None).with_internal_size(3, 2);
        assert_eq!(surface.sizes(), ((3, 2), (10, 4)));
        size.set((20, 8));
        surface.sync();
        assert_eq!(surface.sizes(), ((3, 2), (20, 8)), "internal size is fixed");
        paint_internal(&mut surface, |index, px| {
            px.copy_from_slice(&[index as u8, 0, 0, 255]);
        });
        surface
            .flush(PhysicalRect::new(0, 0, 3, 2).expect("rect"))
            .expect("flush");
        let out = seen.borrow();
        assert_eq!(out.len(), 20 * 8 * 4);
        for y in 0..8usize {
            for x in 0..20usize {
                let value = usize::from(out[(y * 20 + x) * 4]);
                assert!(value < 6, "pixel {x},{y} came from {value}");
            }
        }
        assert_eq!(out[0], 0, "top-left corner");
        assert_eq!(out[(7 * 20 + 19) * 4], 5, "bottom-right corner");
    }

    #[test]
    fn fixed_size_equal_to_the_window_is_passthrough() {
        let seen = Seen::default();
        let mut surface = ScaledSurface::new(inner(8, 4, Fixed::ONE, Rc::clone(&seen)), 1, None)
            .with_internal_size(8, 4);
        assert!(surface.is_passthrough());
        assert_eq!(surface.upscale(), (Fixed::ONE, Fixed::ONE));
        paint_internal(&mut surface, |_, px| px.copy_from_slice(&[9, 9, 9, 255]));
        surface
            .flush(PhysicalRect::new(0, 0, 8, 4).expect("rect"))
            .expect("flush");
        assert_eq!(seen.borrow()[..4], [9, 9, 9, 255]);
    }

    #[test]
    fn for_ui_snaps_fractional_desktop_dpi_and_fullscreen_to_integer_scale() {
        // Retina 1280x720 window (2x) stays passthrough at 2560x1440.
        assert_eq!(ui_surface_size((2560, 1440), (1280, 720)), (2560, 1440));
        // 1080p @ 100% DPI stays passthrough.
        assert_eq!(ui_surface_size((1920, 1080), (1920, 1080)), (1920, 1080));
        // Windows 1080p @ 150% / 125% DPI snaps to crisp 1x instead of fractional 1.5x / 1.25x.
        assert_eq!(ui_surface_size((1920, 1080), (1280, 720)), (1280, 720));
        assert_eq!(ui_surface_size((1920, 1080), (1536, 864)), (1536, 864));
        // MacBook Pro 14"/16" and 4K @ 200% fullscreen snap to 1x, unlocking exact 2x flush.
        assert_eq!(ui_surface_size((3024, 1964), (1512, 982)), (1512, 982));
        assert_eq!(ui_surface_size((3456, 2234), (1728, 1117)), (1728, 1117));
        assert_eq!(ui_surface_size((3840, 2160), (1920, 1080)), (1920, 1080));
        // 4K @ 100% DPI remains capped at 2560x1440.
        assert_eq!(ui_surface_size((3840, 2160), (3840, 2160)), (2560, 1440));
    }
}
