//! Embedded `.mirx` indexed-palette material & sprite assets.
//!
//! All textures are stored as native `mirx` containers (`assets/materials/*.mirx`)
//! in `I4` 4-bit indexed format and embedded via `include_bytes!`, matching
//! `assets/fonts/play_ui.mirx`.
//!
//! Because `mirui::render::texture::Texture::from_indexed` borrows packed index
//! samples directly from the `.mirx` payload alongside a straight-alpha RGBA
//! `ColorTableView`, both steady-state rendering and runtime palette swapping
//! (wave biome tinting, alarm pulse highlights) perform **zero** pixel decoding
//! and **zero** heap allocation.

use std::cell::RefCell;

use mirui::render::texture::Texture;
use mirx::image::{ColorFormat as SampleFormat, ImageRef};
use mirx::palette::ColorTableView;

const TITLE_LOGO_MIRX: &[u8] = include_bytes!("../assets/materials/title_logo.mirx");
const FLOOR_TILES_MIRX: &[u8] = include_bytes!("../assets/materials/floor_tiles.mirx");
const UI_METAL_MIRX: &[u8] = include_bytes!("../assets/materials/ui_metal.mirx");

pub const LOGO_GLYPH_COUNT: usize = 5;
pub const FLOOR_TILE_SIZE: u16 = 48;
pub const FLOOR_TILE_COUNT: usize = 8;
const FLOOR_TILE_BYTES: usize = (FLOOR_TILE_SIZE as usize / 2) * FLOOR_TILE_SIZE as usize;

/// Zero-copy borrowed view of one `I4` indexed image chunk inside a `.mirx` file.
#[derive(Clone, Copy)]
struct IndexedSlice {
    width: u16,
    height: u16,
    samples: &'static [u8],
    palette: &'static [u8],
}

impl IndexedSlice {
    fn from_image(image: ImageRef<'static>) -> Option<Self> {
        let ImageRef::Raw(surface) = image else {
            return None;
        };
        let width = u16::try_from(surface.surface().width()).ok()?;
        let height = u16::try_from(surface.surface().height()).ok()?;
        let samples = surface.plane(0)?.bytes();
        let palette = surface.color_table()?.as_bytes();
        if palette.len() != 16 * 4 {
            return None;
        }
        Some(Self {
            width,
            height,
            samples,
            palette,
        })
    }

    fn texture(self) -> Option<Texture<'static>> {
        let table = ColorTableView::from_rgba_bytes(self.palette)?;
        Texture::from_indexed(
            self.samples,
            self.width,
            self.height,
            SampleFormat::I4,
            table,
        )
        .ok()
    }
}

struct ParsedAssets {
    logo: [Option<IndexedSlice>; LOGO_GLYPH_COUNT],
    floor: Option<IndexedSlice>,
    ui_metal: Option<Texture<'static>>,
}

impl ParsedAssets {
    fn open() -> Self {
        let mut logo = [None; LOGO_GLYPH_COUNT];
        if let Ok(reader) = mirx::Reader::open(TITLE_LOGO_MIRX) {
            let mut slot = 0usize;
            for entry in reader.chunks() {
                if slot >= LOGO_GLYPH_COUNT {
                    break;
                }
                if let Ok(Some(img)) = entry.image() {
                    logo[slot] = IndexedSlice::from_image(img);
                    slot += 1;
                }
            }
        }

        let floor = mirx::Reader::open(FLOOR_TILES_MIRX)
            .ok()
            .and_then(|r| r.primary().ok().flatten())
            .and_then(|c| c.image().ok().flatten())
            .and_then(IndexedSlice::from_image);

        let ui_metal = Texture::from_mirx(UI_METAL_MIRX).ok();

        Self {
            logo,
            floor,
            ui_metal,
        }
    }
}

struct FloorPaletteCache {
    tint: (i32, i32, i32),
    ready: bool,
    rgba: [u8; 16 * 4],
}

impl FloorPaletteCache {
    const EMPTY: Self = Self {
        tint: (0, 0, 0),
        ready: false,
        rgba: [0; 16 * 4],
    };
}

thread_local! {
    static ASSETS: RefCell<Option<ParsedAssets>> = const { RefCell::new(None) };
    static FLOOR_PAL: RefCell<FloorPaletteCache> = const { RefCell::new(FloorPaletteCache::EMPTY) };
}

fn with_assets<R>(f: impl FnOnce(&ParsedAssets) -> R) -> R {
    ASSETS.with(|cell| {
        let mut slot = cell.borrow_mut();
        let assets = slot.get_or_insert_with(ParsedAssets::open);
        f(assets)
    })
}

/// Natural `(width, height)` in pixels of baked title logo glyph `index` (`0..5`).
pub fn logo_glyph_size(index: usize) -> (u16, u16) {
    if index >= LOGO_GLYPH_COUNT {
        return (44, 56);
    }
    with_assets(|assets| {
        assets.logo[index]
            .map(|g| (g.width, g.height))
            .unwrap_or((44, 56))
    })
}

/// Borrow the zero-copy `I4` texture for title logo glyph `index` (`0..5`).
pub fn with_logo_glyph<R>(index: usize, f: impl FnOnce(&Texture<'_>) -> R) -> Option<R> {
    if index >= LOGO_GLYPH_COUNT {
        return None;
    }
    let slice = with_assets(|assets| assets.logo[index])?;
    let tex = slice.texture()?;
    Some(f(&tex))
}

/// Borrow title logo glyph `index` with a zero-copy palette boost (`boost` in
/// `0..=100`) — used to pulse the crimson `⊗` alarm emblem directly in palette
/// space without touching pixel data.
pub fn with_logo_glyph_pulsed<R>(
    index: usize,
    boost: i32,
    f: impl FnOnce(&Texture<'_>) -> R,
) -> Option<R> {
    if index >= LOGO_GLYPH_COUNT {
        return None;
    }
    let slice = with_assets(|assets| assets.logo[index])?;
    if boost <= 0 {
        let tex = slice.texture()?;
        return Some(f(&tex));
    }
    let mut pal = [0u8; 16 * 4];
    pal.copy_from_slice(slice.palette);
    let b = boost.clamp(0, 100);
    for chunk in pal.as_chunks_mut::<4>().0.iter_mut().skip(1) {
        if chunk[3] == 0 {
            continue;
        }
        // Brighten warm crimson/amber tones strongly while keeping dark iron rim crisp.
        let r = i32::from(chunk[0]);
        let g = i32::from(chunk[1]);
        let bl = i32::from(chunk[2]);
        let warmth = (r - bl).max(0);
        if warmth > 28 {
            chunk[0] = (r + (255 - r) * b * 45 / 10_000).clamp(0, 255) as u8;
            chunk[1] = (g + (235 - g) * b * 32 / 10_000).clamp(0, 255) as u8;
            chunk[2] = (bl + (190 - bl) * b * 22 / 10_000).clamp(0, 255) as u8;
        }
    }
    let table = ColorTableView::from_rgba_bytes(&pal)?;
    let tex = Texture::from_indexed(
        slice.samples,
        slice.width,
        slice.height,
        SampleFormat::I4,
        table,
    )
    .ok()?;
    Some(f(&tex))
}

/// Borrow the zero-copy brushed-gunmetal UI surface overlay (`128x64`, `I4`).
pub fn with_ui_metal<R>(f: impl FnOnce(&Texture<'static>) -> R) -> Option<R> {
    with_assets(|assets| assets.ui_metal.as_ref().map(f))
}

/// Borrow one of the 8 baked `48×48` stone floor tiles with zero-copy palette
/// tinting matched to the current wave mood (`target_slab`).
pub fn with_floor_tile<R>(
    variant: usize,
    target_slab: (i32, i32, i32),
    f: impl FnOnce(&Texture<'_>) -> R,
) -> Option<R> {
    let floor = with_assets(|assets| assets.floor)?;
    let idx = variant % FLOOR_TILE_COUNT;
    let start = idx * FLOOR_TILE_BYTES;
    let end = start + FLOOR_TILE_BYTES;
    let tile_samples = floor.samples.get(start..end)?;

    FLOOR_PAL.with(|cell| {
        let mut cache = cell.borrow_mut();
        if !cache.ready || cache.tint != target_slab {
            // Baseline average of the baked indigo-slate floor palette.
            const BASE: (i32, i32, i32) = (68, 62, 100);
            let dr = target_slab.0 - BASE.0;
            let dg = target_slab.1 - BASE.1;
            let db = target_slab.2 - BASE.2;
            cache.rgba.copy_from_slice(floor.palette);
            for c in cache.rgba.as_chunks_mut::<4>().0 {
                c[0] = (i32::from(c[0]) + dr).clamp(0, 255) as u8;
                c[1] = (i32::from(c[1]) + dg).clamp(0, 255) as u8;
                c[2] = (i32::from(c[2]) + db).clamp(0, 255) as u8;
            }
            cache.tint = target_slab;
            cache.ready = true;
        }
        let table = ColorTableView::from_rgba_bytes(&cache.rgba)?;
        let tex = Texture::from_indexed(
            tile_samples,
            FLOOR_TILE_SIZE,
            FLOOR_TILE_SIZE,
            SampleFormat::I4,
            table,
        )
        .ok()?;
        Some(f(&tex))
    })
}
