//! Embedded `.mirx` indexed-palette material & sprite assets.
//!
//! All textures are stored as native `mirx` containers (`assets/materials/*.mirx`)
//! in `I4` 4-bit indexed format and embedded via `include_bytes!`, matching
//! `assets/fonts/play_ui.mirx`.
//!
//! At runtime, non-relieved `.mirx` `I4` UI assets (`title_logo`, `tech_icons`,
//! `ui_metal`) are borrowed zero-copy as native indexed `Texture::from_indexed`
//! views (with zero-alloc `Texture::repaletted` for logo pulsing), hitting
//! `SwRenderer`'s fast stack-LUT indexed blit paths with 8× lower RAM usage.
//! Relief-shaded floors/walls/chrome and arena `Grid` FX keep cached `RGBA8888`
//! buffers for direct pixel compositing and mipmap generation.

pub(crate) mod mip;
use std::cell::RefCell;
use std::sync::OnceLock;

use mirui::render::texture::{ColorFormat, IndexedFormat, IndexedPalette, Texture};
use mirx::image::ImageView;

const TITLE_LOGO_MIRX_Z: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/title_logo.mirx.z"));
const FLOOR_TILES_MIRX_Z: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/floor_tiles.mirx.z"));
const UI_METAL_MIRX_Z: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/ui_metal.mirx.z"));
const UI_CHROME_MIRX_Z: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/ui_chrome.mirx.z"));
const TOWER_FLOORS_MIRX_Z: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/tower_floors.mirx.z"));
const TOWER_WALLS_MIRX_Z: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/tower_walls.mirx.z"));
const TECH_ICONS_MIRX_Z: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/tech_icons.mirx.z"));
const PIXEL_FX_MIRX_Z: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/pixel_fx.mirx.z"));

fn inflate_material(
    slot: &'static OnceLock<Vec<u8>>,
    compressed: &[u8],
    label: &str,
) -> &'static [u8] {
    slot.get_or_init(|| {
        miniz_oxide::inflate::decompress_to_vec_zlib(compressed)
            .unwrap_or_else(|e| panic!("inflate material {label}: {e:?}"))
    })
    .as_slice()
}

fn title_logo_mirx() -> &'static [u8] {
    static CACHE: OnceLock<Vec<u8>> = OnceLock::new();
    inflate_material(&CACHE, TITLE_LOGO_MIRX_Z, "title_logo.mirx")
}

fn floor_tiles_mirx() -> &'static [u8] {
    static CACHE: OnceLock<Vec<u8>> = OnceLock::new();
    inflate_material(&CACHE, FLOOR_TILES_MIRX_Z, "floor_tiles.mirx")
}

fn ui_metal_mirx() -> &'static [u8] {
    static CACHE: OnceLock<Vec<u8>> = OnceLock::new();
    inflate_material(&CACHE, UI_METAL_MIRX_Z, "ui_metal.mirx")
}

fn ui_chrome_mirx() -> &'static [u8] {
    static CACHE: OnceLock<Vec<u8>> = OnceLock::new();
    inflate_material(&CACHE, UI_CHROME_MIRX_Z, "ui_chrome.mirx")
}

fn tower_floors_mirx() -> &'static [u8] {
    static CACHE: OnceLock<Vec<u8>> = OnceLock::new();
    inflate_material(&CACHE, TOWER_FLOORS_MIRX_Z, "tower_floors.mirx")
}

fn tower_walls_mirx() -> &'static [u8] {
    static CACHE: OnceLock<Vec<u8>> = OnceLock::new();
    inflate_material(&CACHE, TOWER_WALLS_MIRX_Z, "tower_walls.mirx")
}

fn tech_icons_mirx() -> &'static [u8] {
    static CACHE: OnceLock<Vec<u8>> = OnceLock::new();
    inflate_material(&CACHE, TECH_ICONS_MIRX_Z, "tech_icons.mirx")
}

fn pixel_fx_mirx() -> &'static [u8] {
    static CACHE: OnceLock<Vec<u8>> = OnceLock::new();
    inflate_material(&CACHE, PIXEL_FX_MIRX_Z, "pixel_fx.mirx")
}

pub const LOGO_GLYPH_COUNT: usize = 5;
pub const FLOOR_TILE_SIZE: u16 = 48;
pub const FLOOR_TILE_COUNT: usize = 8;
pub const TOWER_FLOOR_COUNT: usize = 7;
pub const TOWER_FLOOR_VARIANTS: usize = 4;
pub const TECH_ICON_COUNT: usize = crate::data::MiddlewareId::COUNT
    + crate::data::ActiveArtifactId::COUNT
    + crate::data::HotfixMacroId::COUNT;
pub const UI_CHROME_COUNT: usize = 4;
pub const WALL_TILE_SIZE: u16 = 32;
pub const WALL_TILE_COUNT: usize = 12;
pub const PIXEL_FX_COUNT: usize = 87;
pub const FX_EXPLOSION_FRAMES: usize = 16;
pub const FX_IMPACT_FRAMES: usize = 8;
pub const FX_FLAME_FRAMES: usize = 12;
pub const FX_POOF_FRAMES: usize = 8;
pub const FX_VORTEX_FRAMES: usize = 12;

/// Named indices into `ui_chrome.mirx`.
pub const UI_CHROME_STEEL: usize = 0;
pub const UI_CHROME_PCB: usize = 1;
pub const UI_CHROME_HAZARD: usize = 2;
pub const UI_CHROME_GOLD: usize = 3;

/// Named indices into `tower_walls.mirx` (`0..7` are floor panels `1F..7F`).
pub const WALL_CRACKED: usize = 7;
pub const WALL_ROOF: usize = 8;
pub const WALL_GLASS: usize = 9;
pub const WALL_VAULT_GATE: usize = 10;
pub const WALL_CLASSIC_BRICK: usize = 11;

/// Named indices into `pixel_fx.mirx`.
pub const FX_PICKUP_MAT: usize = 0;
pub const FX_PICKUP_HEAL: usize = 1;
pub const FX_PICKUP_CRATE: usize = 2;
pub const FX_PROJ_ENEMY: usize = 3;
pub const FX_PROJ_BOSS: usize = 4;
pub const FX_PROJ_PLAYER: usize = 5;
pub const FX_PROJ_FIRE: usize = 6;
pub const FX_PROJ_ICE: usize = 7;
pub const FX_PROJ_BOLT: usize = 8;
pub const FX_PROJ_VOID: usize = 9;
pub const FX_PROJ_VENOM: usize = 10;
pub const FX_EXPLOSION_BASE: usize = 11;
pub const FX_PUDDLE_COFFEE: usize = 27;
pub const FX_PUDDLE_OIL: usize = 28;
pub const FX_PUDDLE_CRYO: usize = 29;
pub const FX_PUDDLE_BURN_OIL: usize = 30;
pub const FX_PUDDLE_STEAM: usize = 31;
pub const FX_PUDDLE_ICED_AMERICANO: usize = 32;
pub const FX_DECAL_SCORCH: usize = 33;
pub const FX_DECAL_FROST: usize = 34;
pub const FX_DECAL_BOLT: usize = 35;
pub const FX_IMPACT_BASE: usize = 36;
pub const FX_FLAME_BASE: usize = 44;
pub const FX_POOF_BASE: usize = 56;
pub const FX_VORTEX_BASE: usize = 64;
pub const FX_ICE_SPIKE: usize = 76;
pub const FX_NODE_ALARM: usize = 77;
pub const FX_NODE_STICKY: usize = 78;
pub const FX_NODE_STICKY_GOLD: usize = 79;
pub const FX_NODE_BUG_EGG: usize = 80;
pub const FX_NODE_BILL_DRONE: usize = 81;
pub const FX_NODE_PAY_RAISE: usize = 82;
pub const FX_TACTICAL_DECOY: usize = 83;
pub const FX_TACTICAL_TURRET: usize = 84;
pub const FX_PROJ_MINICAT: usize = 85;
pub const FX_COIN_GOLD: usize = 86;

/// Elemental palette banks pre-decoded at startup for the 8-frame `64×64` explosions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FxPalette {
    Fire = 0,
    Cryo = 1,
    Electric = 2,
    Void = 3,
}

/// Color-matched palette banks pre-decoded at startup for the 4-frame `32×32` death poofs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PoofPalette {
    Warm = 0,
    Crimson = 1,
    Cyber = 2,
}
const FLOOR_TILE_BYTES: usize = (FLOOR_TILE_SIZE as usize / 2) * FLOOR_TILE_SIZE as usize;
const FLOOR_TILE_RGBA_BYTES: usize = (FLOOR_TILE_SIZE as usize) * (FLOOR_TILE_SIZE as usize) * 4;

/// Zero-copy borrowed view of one `I4` indexed image chunk inside a `.mirx` file.
#[derive(Clone, Copy)]
struct IndexedSlice {
    width: u16,
    height: u16,
    samples: &'static [u8],
    palette: &'static [u8],
}

impl IndexedSlice {
    fn from_image(image: ImageView<'static>) -> Option<Self> {
        let ImageView::Raw(surface) = image else {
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

    fn decode_rgba(self, palette: &[u8; 16 * 4], out: &mut Vec<u8>) {
        decode_i4_to_rgba(
            self.samples,
            usize::from(self.width),
            usize::from(self.height),
            palette,
            out,
        );
    }

    fn to_rgba_texture_with_palette(self, palette: &[u8; 16 * 4]) -> Option<Texture<'static>> {
        let mut rgba = Vec::new();
        self.decode_rgba(palette, &mut rgba);
        Texture::from_vec(rgba, self.width, self.height, ColorFormat::RGBA8888)
            .ok()
            .map(|t| t.with_transient(false))
    }

    fn to_rgba_texture_soft_outline(
        self,
        palette: Option<&[u8; 16 * 4]>,
        halo_rgba: [u8; 4],
        lum_thresh: i32,
    ) -> Option<Texture<'static>> {
        let mut pal = [0u8; 16 * 4];
        if let Some(p) = palette {
            pal.copy_from_slice(p);
        } else {
            pal.copy_from_slice(self.palette);
        }
        let mut rgba = Vec::new();
        self.decode_rgba(&pal, &mut rgba);
        // Replace harsh opaque black cartoon outlines on emissive/luminous VFX
        // (flames, energy bursts, glowing crystals) with a hue-matched translucent
        // halo or deep tinted rim so effects blend organically into the 3D arena.
        for px in rgba.as_chunks_mut::<4>().0 {
            if px[3] >= 180 {
                let lum =
                    (i32::from(px[0]) * 30 + i32::from(px[1]) * 59 + i32::from(px[2]) * 11) / 100;
                if lum <= lum_thresh {
                    *px = halo_rgba;
                }
            }
        }
        Texture::from_vec(rgba, self.width, self.height, ColorFormat::RGBA8888)
            .ok()
            .map(|t| t.with_transient(false))
    }

    fn to_indexed_texture(self) -> Option<Texture<'static>> {
        Texture::from_indexed(
            self.samples,
            self.width,
            self.height,
            IndexedFormat::I4,
            self.palette,
        )
        .ok()
        .map(|t| t.with_transient(false))
    }

    fn to_rgba_texture(self) -> Option<Texture<'static>> {
        let mut pal = [0u8; 16 * 4];
        pal.copy_from_slice(self.palette);
        self.to_rgba_texture_with_palette(&pal)
    }
}

/// Unpack MSB-first `I4` indexed pixels into tight `RGBA8888` bytes.
fn decode_i4_to_rgba(
    samples: &[u8],
    width: usize,
    height: usize,
    palette: &[u8; 16 * 4],
    out: &mut Vec<u8>,
) {
    let needed = width * height * 4;
    out.clear();
    out.resize(needed, 0);
    let stride = width.div_ceil(2);
    for y in 0..height {
        let src_row = &samples[y * stride..(y + 1) * stride];
        let dst_row = &mut out[y * width * 4..(y + 1) * width * 4];
        for x in 0..width {
            let byte = src_row[x >> 1];
            let idx = if (x & 1) == 0 {
                (byte >> 4) as usize
            } else {
                (byte & 0x0F) as usize
            };
            let p = idx * 4;
            let d = x * 4;
            dst_row[d..d + 4].copy_from_slice(&palette[p..p + 4]);
        }
    }
}

/// Decode-time directional pixel-art relief & warm/cool hue-shifted bevel shading.
/// Runs ONCE on load or biome palette swap — zero per-frame cost!
fn apply_pixel_relief(
    rgba: &mut [u8],
    w: usize,
    h: usize,
    strength: i32,
    wrap: bool,
    tile_seam: bool,
) {
    if w == 0 || h == 0 || rgba.len() < w * h * 4 {
        return;
    }
    let src = rgba.to_vec();
    let lum_at = |x: usize, y: usize| -> i32 {
        let i = (y * w + x) * 4;
        if src[i + 3] < 24 {
            return -1;
        }
        (i32::from(src[i]) * 30 + i32::from(src[i + 1]) * 59 + i32::from(src[i + 2]) * 11) / 100
    };
    for y in 0..h {
        let py = if y > 0 {
            y - 1
        } else if wrap {
            h - 1
        } else {
            0
        };
        let ny = if y + 1 < h {
            y + 1
        } else if wrap {
            0
        } else {
            h - 1
        };
        for x in 0..w {
            let i = (y * w + x) * 4;
            if src[i + 3] < 24 {
                continue;
            }
            let px = if x > 0 {
                x - 1
            } else if wrap {
                w - 1
            } else {
                0
            };
            let nx = if x + 1 < w {
                x + 1
            } else if wrap {
                0
            } else {
                w - 1
            };
            let lc = lum_at(x, y);
            let ll = lum_at(px, y);
            let lu = lum_at(x, py);
            let lr = lum_at(nx, y);
            let ld = lum_at(x, ny);
            let mut grad = 0i32;
            if ll >= 0 {
                grad += lc - ll;
            }
            if lu >= 0 {
                grad += lc - lu;
            }
            if lr >= 0 {
                grad += (lc - lr) / 3;
            }
            if ld >= 0 {
                grad += (lc - ld) / 3;
            }
            let delta = (grad * strength / 100).clamp(-26, 26);

            let mut r = i32::from(src[i]);
            let mut g = i32::from(src[i + 1]);
            let mut b = i32::from(src[i + 2]);

            // Warm top-left catchlight / cool bottom-right crevice hue shift.
            if delta > 0 {
                r += (delta * 11) / 10;
                g += delta;
                b += (delta * 7) / 10;
            } else if delta < 0 {
                let d = -delta;
                r -= (d * 11) / 10;
                g -= d;
                b -= (d * 6) / 10;
            }

            if tile_seam {
                // Crisp machined architectural grout groove on north/west tile edge
                // paired with 1px sunlit inner catchlight and subtle surface micro-grit.
                if x == 0 || y == 0 {
                    r = (r * 82) / 100 - 2;
                    g = (g * 83) / 100 - 2;
                    b = (b * 88) / 100;
                } else if x == 1 || y == 1 {
                    r += 11;
                    g += 10;
                    b += 7;
                } else if x + 1 == w || y + 1 == h {
                    r = (r * 92) / 100;
                    g = (g * 92) / 100;
                    b = (b * 95) / 100;
                } else if delta.abs() <= 2 {
                    let h = ((x as u32).wrapping_mul(73_856_093)
                        ^ (y as u32).wrapping_mul(19_349_663))
                        >> 12;
                    let grit = (h & 3) as i32 - 1;
                    r += grit * 2;
                    g += grit * 2;
                    b += grit * 2;
                }
            }

            rgba[i] = r.clamp(0, 255) as u8;
            rgba[i + 1] = g.clamp(0, 255) as u8;
            rgba[i + 2] = b.clamp(0, 255) as u8;
        }
    }
}

/// Amplify tactile grain & subtle scanline relief on baked `.mirx` UI chrome sheets
/// once on load so machined metal, PCB traces, hazard stripes and gold plates pop.
fn enhance_ui_chrome(rgba: &mut [u8], w: usize, h: usize) {
    if w == 0 || h == 0 || rgba.len() < w * h * 4 {
        return;
    }
    for y in 0..h {
        let scan_boost = if (y & 3) == 0 {
            6
        } else if (y & 3) == 2 {
            -4
        } else {
            0
        };
        for x in 0..w {
            let i = (y * w + x) * 4;
            let a = i32::from(rgba[i + 3]);
            if a == 0 {
                continue;
            }
            let r = i32::from(rgba[i]);
            let g = i32::from(rgba[i + 1]);
            let b = i32::from(rgba[i + 2]);
            let lum = (r * 30 + g * 59 + b * 11) / 100;
            // Push highlights warmer and recesses crisper while lifting overlay visibility gently.
            let boost = if lum > 130 { 14 } else { -6 } + scan_boost;
            rgba[i] = (r + boost).clamp(0, 255) as u8;
            rgba[i + 1] = (g + boost).clamp(0, 255) as u8;
            rgba[i + 2] = (b + (boost * 9) / 10).clamp(0, 255) as u8;
            rgba[i + 3] = ((a * 135) / 100).clamp(a, 148) as u8;
        }
    }
}

/// Bake a smooth, Bayer-dithered two-zone warm lantern halo once (`96×96` `RGBA8888`)
/// so the arena ground blits a single aligned texture with rich cream-to-amber falloff
/// and zero 8-bit concentric banding.
fn bake_lantern_glow() -> Option<Texture<'static>> {
    const SIZE: usize = 96;
    const BAYER4: [f32; 16] = [
        -0.46, 0.04, -0.34, 0.16, 0.29, -0.21, 0.41, -0.09, -0.28, 0.22, -0.40, 0.10, 0.47, -0.03,
        0.35, -0.15,
    ];
    let mut px = vec![0u8; SIZE * SIZE * 4];
    let half = SIZE as f32 * 0.5;
    for y in 0..SIZE {
        let v = (y as f32 + 0.5 - half) / half;
        for x in 0..SIZE {
            let u = (x as f32 + 0.5 - half) / half;
            let d2 = u * u + v * v;
            if d2 >= 1.0 {
                continue;
            }
            let t = 1.0 - d2;
            let dither = BAYER4[((y & 3) << 2) | (x & 3)];
            let a = (t * t * 44.0 + dither).round().clamp(0.0, 255.0) as u8;
            if a == 0 {
                continue;
            }
            // Warm cream core smoothly shifting to deeper amber-ochre outer rim.
            let core = t * t;
            let r = (232.0 + 23.0 * core).round() as u8;
            let g = (172.0 + 66.0 * core).round() as u8;
            let b = (102.0 + 88.0 * core).round() as u8;
            let i = (y * SIZE + x) * 4;
            px[i..i + 4].copy_from_slice(&[r, g, b, a]);
        }
    }
    Texture::from_vec(px, SIZE as u16, SIZE as u16, ColorFormat::RGBA8888)
        .ok()
        .map(|t| t.with_transient(false))
}

const fn flatten_pal(p: [[u8; 4]; 16]) -> [u8; 16 * 4] {
    let mut out = [0u8; 16 * 4];
    let mut i = 0;
    while i < 16 {
        out[i * 4] = p[i][0];
        out[i * 4 + 1] = p[i][1];
        out[i * 4 + 2] = p[i][2];
        out[i * 4 + 3] = p[i][3];
        i += 1;
    }
    out
}

/// Cryo / Frost 8-frame `64×64` explosion palette bank.
const EXPLOSION_CRYO_PAL: [u8; 16 * 4] = flatten_pal([
    [0, 0, 0, 0],
    [14, 22, 48, 255],    // 1: glacial navy ink
    [32, 60, 102, 240],   // 2: deep frost shadow mist
    [58, 108, 162, 240],  // 3: mid frost vapor
    [118, 178, 224, 238], // 4: top-left lit ice cloud
    [76, 134, 194, 132],  // 5: translucent frost wisp
    [24, 92, 176, 255],   // 6: deep sapphire fracture
    [38, 142, 224, 255],  // 7: vivid glacial blue
    [58, 192, 246, 255],  // 8: bright cryo cyan
    [106, 226, 255, 255], // 9: icy sky flash
    [168, 244, 255, 255], // 10: diamond ice highlight
    [220, 252, 255, 255], // 11: pale frost glare
    [252, 255, 255, 255], // 12: blinding ice-white core
    [102, 224, 255, 200], // 13: frost spark rim
    [54, 138, 206, 236],  // 14: under-lit frost mist
    [152, 236, 255, 118], // 15: translucent starburst halo
]);

/// Electric / Plasma 8-frame `64×64` explosion palette bank.
const EXPLOSION_ELECTRIC_PAL: [u8; 16 * 4] = flatten_pal([
    [0, 0, 0, 0],
    [14, 14, 40, 255],    // 1: storm indigo ink
    [36, 40, 82, 242],    // 2: dark ozone cloud
    [62, 72, 128, 242],   // 3: mid storm cloud
    [112, 134, 194, 240], // 4: lit ozone top-left
    [72, 92, 152, 136],   // 5: translucent storm wisp
    [32, 74, 198, 255],   // 6: deep electric cobalt
    [48, 132, 246, 255],  // 7: vibrant arc blue
    [72, 206, 255, 255],  // 8: neon electric cyan
    [142, 242, 255, 255], // 9: high-voltage cyan-white
    [248, 232, 118, 255], // 10: crackling plasma gold
    [255, 248, 192, 255], // 11: solar plasma glare
    [255, 255, 252, 255], // 12: blinding arc core
    [98, 224, 255, 205],  // 13: electric spark rim
    [56, 116, 206, 236],  // 14: blue-lit storm cloud belly
    [122, 232, 255, 122], // 15: translucent discharge fringe
]);

/// Void / OOM Supernova 8-frame `64×64` explosion palette bank.
const EXPLOSION_VOID_PAL: [u8; 16 * 4] = flatten_pal([
    [0, 0, 0, 0],
    [18, 8, 34, 255],     // 1: obsidian void ink
    [42, 22, 68, 244],    // 2: deep void smoke
    [74, 42, 112, 244],   // 3: mid violet nebula
    [122, 76, 168, 240],  // 4: lit lavender plume
    [82, 46, 128, 138],   // 5: translucent void wisp
    [104, 26, 164, 255],  // 6: deep arcane purple
    [156, 46, 232, 255],  // 7: vivid neon violet
    [216, 76, 248, 255],  // 8: blazing orchid magenta
    [248, 128, 236, 255], // 9: radiant fuchsia plasma
    [255, 204, 88, 255],  // 10: singularity gold flare
    [255, 242, 178, 255], // 11: pale supernova gold
    [255, 254, 248, 255], // 12: incandescent singularity core
    [224, 98, 255, 205],  // 13: magenta spark rim
    [126, 52, 176, 238],  // 14: violet under-lit smoke belly
    [214, 118, 255, 122], // 15: translucent void flash
]);

/// Cyan 8-frame `24×24` impact burst palette bank (weakpoint / electric / ice hits).
/// Slot 1 is a soft translucent electric halo instead of a harsh black cartoon outline.
const IMPACT_CYAN_PAL: [u8; 16 * 4] = flatten_pal([
    [0, 0, 0, 0],
    [42, 174, 255, 92],
    [26, 94, 168, 220],
    [46, 166, 236, 245],
    [86, 222, 255, 255],
    [158, 244, 255, 255],
    [218, 252, 255, 255],
    [255, 255, 255, 255],
    [76, 212, 255, 138],
    [164, 242, 255, 174],
    [0, 0, 0, 0],
    [0, 0, 0, 0],
    [0, 0, 0, 0],
    [0, 0, 0, 0],
    [0, 0, 0, 0],
    [0, 0, 0, 0],
]);

/// Crimson-charred 4-frame `32×32` death poof bank (flesh/fire/boss kills).
const POOF_CRIMSON_PAL: [u8; 16 * 4] = flatten_pal([
    [0, 0, 0, 0],
    [24, 10, 20, 255],
    [78, 28, 44, 242],
    [126, 44, 62, 242],
    [186, 74, 86, 242],
    [246, 134, 124, 245],
    [255, 212, 118, 255],
    [255, 252, 238, 255],
    [118, 42, 62, 136],
    [255, 122, 68, 238],
    [0, 0, 0, 0],
    [0, 0, 0, 0],
    [0, 0, 0, 0],
    [0, 0, 0, 0],
    [0, 0, 0, 0],
    [0, 0, 0, 0],
]);

/// Cyber cyan-violet 4-frame `32×32` death poof bank (bots / glitch / cold enemies).
const POOF_CYBER_PAL: [u8; 16 * 4] = flatten_pal([
    [0, 0, 0, 0],
    [14, 16, 38, 255],
    [42, 52, 98, 242],
    [68, 96, 154, 242],
    [104, 166, 218, 242],
    [168, 232, 255, 245],
    [206, 148, 255, 255],
    [248, 254, 255, 255],
    [74, 112, 174, 136],
    [102, 238, 255, 238],
    [0, 0, 0, 0],
    [0, 0, 0, 0],
    [0, 0, 0, 0],
    [0, 0, 0, 0],
    [0, 0, 0, 0],
    [0, 0, 0, 0],
]);

const LOGO_PULSE_STEPS: usize = 8;

struct ParsedAssets {
    floor_mips: [[mip::Tile; TOWER_FLOOR_VARIANTS]; TOWER_FLOOR_COUNT],
    wall_mips: [mip::Tile; WALL_TILE_COUNT],
    logo_tex: [Option<Texture<'static>>; LOGO_GLYPH_COUNT],
    logo_pulse_palettes: Box<[[[u8; 16 * 4]; LOGO_PULSE_STEPS]; LOGO_GLYPH_COUNT]>,
    floor: Option<IndexedSlice>,
    tower_floors: [[Option<Texture<'static>>; TOWER_FLOOR_VARIANTS]; TOWER_FLOOR_COUNT],
    tower_floor_rgba: [[Vec<u8>; TOWER_FLOOR_VARIANTS]; TOWER_FLOOR_COUNT],
    tower_walls: [Option<Texture<'static>>; WALL_TILE_COUNT],
    tower_wall_rgba: [Vec<u8>; WALL_TILE_COUNT],
    tech_icons: [Option<Texture<'static>>; TECH_ICON_COUNT],
    ui_chrome: [Option<Texture<'static>>; UI_CHROME_COUNT],
    pixel_fx: [Option<Texture<'static>>; PIXEL_FX_COUNT],
    explosion_fx: [[Option<Texture<'static>>; FX_EXPLOSION_FRAMES]; 4],
    impact_fx: [[Option<Texture<'static>>; FX_IMPACT_FRAMES]; 2],
    poof_fx: [[Option<Texture<'static>>; FX_POOF_FRAMES]; 3],
    ui_metal: Option<Texture<'static>>,
    lantern_glow: Option<Texture<'static>>,
}

impl ParsedAssets {
    fn open() -> Self {
        let mut logo_tex: [Option<Texture<'static>>; LOGO_GLYPH_COUNT] =
            core::array::from_fn(|_| None);
        let mut logo_pulse_palettes =
            Box::new([[[0u8; 16 * 4]; LOGO_PULSE_STEPS]; LOGO_GLYPH_COUNT]);
        if let Ok(reader) = mirx::Reader::open(title_logo_mirx()) {
            let mut slot = 0usize;
            for entry in reader.chunks() {
                if slot >= LOGO_GLYPH_COUNT {
                    break;
                }
                if let Ok(Some(img)) = entry.image() {
                    if let Some(slice) = IndexedSlice::from_image(img) {
                        if slice.palette.len() == 16 * 4 {
                            for (step, pal) in logo_pulse_palettes[slot].iter_mut().enumerate() {
                                let b = ((step + 1) * 100 / LOGO_PULSE_STEPS) as i32;
                                pal.copy_from_slice(slice.palette);
                                for chunk in pal.as_chunks_mut::<4>().0.iter_mut().skip(1) {
                                    if chunk[3] == 0 {
                                        continue;
                                    }
                                    let r = i32::from(chunk[0]);
                                    let g = i32::from(chunk[1]);
                                    let bl = i32::from(chunk[2]);
                                    if (r - bl).max(0) > 28 {
                                        chunk[0] =
                                            (r + (255 - r) * b * 45 / 10_000).clamp(0, 255) as u8;
                                        chunk[1] =
                                            (g + (235 - g) * b * 32 / 10_000).clamp(0, 255) as u8;
                                        chunk[2] =
                                            (bl + (190 - bl) * b * 22 / 10_000).clamp(0, 255) as u8;
                                    }
                                }
                            }
                        }
                        logo_tex[slot] = slice.to_indexed_texture();
                    }
                    slot += 1;
                }
            }
        }

        let floor = mirx::Reader::open(floor_tiles_mirx())
            .ok()
            .and_then(|r| r.primary())
            .and_then(|c| c.image().ok().flatten())
            .and_then(IndexedSlice::from_image);

        let mut tower_floors: [[Option<Texture<'static>>; TOWER_FLOOR_VARIANTS];
            TOWER_FLOOR_COUNT] = core::array::from_fn(|_| core::array::from_fn(|_| None));
        let mut tower_floor_rgba: [[Vec<u8>; TOWER_FLOOR_VARIANTS]; TOWER_FLOOR_COUNT] =
            core::array::from_fn(|_| core::array::from_fn(|_| Vec::new()));
        if let Ok(reader) = mirx::Reader::open(tower_floors_mirx()) {
            let mut fl = 0usize;
            for entry in reader.chunks() {
                if fl >= TOWER_FLOOR_COUNT {
                    break;
                }
                if let Ok(Some(img)) = entry.image()
                    && let Some(slice) = IndexedSlice::from_image(img)
                {
                    let mut pal = [0u8; 16 * 4];
                    pal.copy_from_slice(slice.palette);
                    for v in 0..TOWER_FLOOR_VARIANTS {
                        let s0 = v * FLOOR_TILE_BYTES;
                        if let Some(tile_samples) = slice.samples.get(s0..s0 + FLOOR_TILE_BYTES) {
                            let mut rgba = Vec::with_capacity(FLOOR_TILE_RGBA_BYTES);
                            decode_i4_to_rgba(
                                tile_samples,
                                usize::from(FLOOR_TILE_SIZE),
                                usize::from(FLOOR_TILE_SIZE),
                                &pal,
                                &mut rgba,
                            );
                            apply_pixel_relief(
                                &mut rgba,
                                usize::from(FLOOR_TILE_SIZE),
                                usize::from(FLOOR_TILE_SIZE),
                                38,
                                true,
                                true,
                            );
                            tower_floor_rgba[fl][v] = rgba.clone();
                            tower_floors[fl][v] = Texture::from_vec(
                                rgba,
                                FLOOR_TILE_SIZE,
                                FLOOR_TILE_SIZE,
                                ColorFormat::RGBA8888,
                            )
                            .ok()
                            .map(|t| t.with_transient(false));
                        }
                    }
                    fl += 1;
                }
            }
        }
        // Fallback: if an older 6-chunk `tower_floors.mirx` is ever loaded, synthesize B2.
        if tower_floor_rgba[6][0].is_empty() {
            for v in 0..TOWER_FLOOR_VARIANTS {
                let src = &tower_floor_rgba[2][v];
                if src.len() >= FLOOR_TILE_RGBA_BYTES {
                    let mut b2 = vec![0u8; src.len()];
                    for (dst_px, src_px) in b2
                        .as_chunks_mut::<4>()
                        .0
                        .iter_mut()
                        .zip(src.as_chunks::<4>().0)
                    {
                        let lum = (i32::from(src_px[0]) * 30
                            + i32::from(src_px[1]) * 59
                            + i32::from(src_px[2]) * 11)
                            / 100;
                        if lum >= 104 {
                            dst_px[0] = ((lum - 60) / 3).clamp(16, 86) as u8;
                            dst_px[1] = (lum + 62).clamp(96, 236) as u8;
                            dst_px[2] = (lum * 72 / 100).clamp(56, 174) as u8;
                        } else {
                            dst_px[0] = (lum * 24 / 100).clamp(10, 42) as u8;
                            dst_px[1] = (lum * 54 / 100 + 8).clamp(18, 76) as u8;
                            dst_px[2] = (lum * 42 / 100 + 6).clamp(16, 62) as u8;
                        }
                        dst_px[3] = src_px[3];
                    }
                    tower_floor_rgba[6][v] = b2.clone();
                    tower_floors[6][v] = Texture::from_vec(
                        b2,
                        FLOOR_TILE_SIZE,
                        FLOOR_TILE_SIZE,
                        ColorFormat::RGBA8888,
                    )
                    .ok()
                    .map(|t| t.with_transient(false));
                }
            }
        }

        let mut tower_walls: [Option<Texture<'static>>; WALL_TILE_COUNT] =
            core::array::from_fn(|_| None);
        let mut tower_wall_rgba: [Vec<u8>; WALL_TILE_COUNT] = core::array::from_fn(|_| Vec::new());
        if let Ok(reader) = mirx::Reader::open(tower_walls_mirx()) {
            let mut idx = 0usize;
            for entry in reader.chunks() {
                if idx >= WALL_TILE_COUNT {
                    break;
                }
                if let Ok(Some(img)) = entry.image()
                    && let Some(slice) = IndexedSlice::from_image(img)
                {
                    let mut pal = [0u8; 16 * 4];
                    pal.copy_from_slice(slice.palette);
                    let mut rgba = Vec::new();
                    slice.decode_rgba(&pal, &mut rgba);
                    if idx != WALL_GLASS && idx != WALL_VAULT_GATE {
                        apply_pixel_relief(
                            &mut rgba,
                            usize::from(slice.width),
                            usize::from(slice.height),
                            44,
                            false,
                            idx == WALL_ROOF,
                        );
                    }
                    tower_wall_rgba[idx] = rgba.clone();
                    tower_walls[idx] =
                        Texture::from_vec(rgba, slice.width, slice.height, ColorFormat::RGBA8888)
                            .ok()
                            .map(|t| t.with_transient(false));
                    idx += 1;
                }
            }
        }

        let mut ui_chrome: [Option<Texture<'static>>; UI_CHROME_COUNT] =
            core::array::from_fn(|_| None);
        if let Ok(reader) = mirx::Reader::open(ui_chrome_mirx()) {
            let mut idx = 0usize;
            for entry in reader.chunks() {
                if idx >= UI_CHROME_COUNT {
                    break;
                }
                if let Ok(Some(img)) = entry.image()
                    && let Some(slice) = IndexedSlice::from_image(img)
                {
                    let mut pal = [0u8; 16 * 4];
                    pal.copy_from_slice(slice.palette);
                    let mut rgba = Vec::new();
                    slice.decode_rgba(&pal, &mut rgba);
                    enhance_ui_chrome(
                        &mut rgba,
                        usize::from(slice.width),
                        usize::from(slice.height),
                    );
                    ui_chrome[idx] =
                        Texture::from_vec(rgba, slice.width, slice.height, ColorFormat::RGBA8888)
                            .ok()
                            .map(|t| t.with_transient(false));
                    idx += 1;
                }
            }
        }

        let mut pixel_fx: [Option<Texture<'static>>; PIXEL_FX_COUNT] =
            core::array::from_fn(|_| None);
        let mut explosion_fx: [[Option<Texture<'static>>; FX_EXPLOSION_FRAMES]; 4] =
            core::array::from_fn(|_| core::array::from_fn(|_| None));
        let mut impact_fx: [[Option<Texture<'static>>; FX_IMPACT_FRAMES]; 2] =
            core::array::from_fn(|_| core::array::from_fn(|_| None));
        let mut poof_fx: [[Option<Texture<'static>>; FX_POOF_FRAMES]; 3] =
            core::array::from_fn(|_| core::array::from_fn(|_| None));
        if let Ok(reader) = mirx::Reader::open(pixel_fx_mirx()) {
            let mut idx = 0usize;
            for entry in reader.chunks() {
                if idx >= PIXEL_FX_COUNT {
                    break;
                }
                if let Ok(Some(img)) = entry.image()
                    && let Some(slice) = IndexedSlice::from_image(img)
                {
                    if (FX_EXPLOSION_BASE..FX_EXPLOSION_BASE + FX_EXPLOSION_FRAMES).contains(&idx) {
                        let f = idx - FX_EXPLOSION_BASE;
                        explosion_fx[FxPalette::Fire as usize][f] = slice.to_rgba_texture();
                        explosion_fx[FxPalette::Cryo as usize][f] =
                            slice.to_rgba_texture_with_palette(&EXPLOSION_CRYO_PAL);
                        explosion_fx[FxPalette::Electric as usize][f] =
                            slice.to_rgba_texture_with_palette(&EXPLOSION_ELECTRIC_PAL);
                        explosion_fx[FxPalette::Void as usize][f] =
                            slice.to_rgba_texture_with_palette(&EXPLOSION_VOID_PAL);
                    } else if (FX_IMPACT_BASE..FX_IMPACT_BASE + FX_IMPACT_FRAMES).contains(&idx) {
                        let f = idx - FX_IMPACT_BASE;
                        impact_fx[0][f] =
                            slice.to_rgba_texture_soft_outline(None, [255, 118, 42, 92], 46);
                        impact_fx[1][f] = slice.to_rgba_texture_with_palette(&IMPACT_CYAN_PAL);
                    } else if (FX_POOF_BASE..FX_POOF_BASE + FX_POOF_FRAMES).contains(&idx) {
                        let f = idx - FX_POOF_BASE;
                        poof_fx[PoofPalette::Warm as usize][f] = slice.to_rgba_texture();
                        poof_fx[PoofPalette::Crimson as usize][f] =
                            slice.to_rgba_texture_with_palette(&POOF_CRIMSON_PAL);
                        poof_fx[PoofPalette::Cyber as usize][f] =
                            slice.to_rgba_texture_with_palette(&POOF_CYBER_PAL);
                    }
                    pixel_fx[idx] =
                        if (FX_FLAME_BASE..FX_FLAME_BASE + FX_FLAME_FRAMES).contains(&idx) {
                            // Soften black cartoon outlines on dancing flames into warm ember glow.
                            slice.to_rgba_texture_soft_outline(None, [186, 46, 22, 96], 46)
                        } else if idx == FX_PICKUP_MAT {
                            // Replace flat black pickup border with a hue-matched sapphire rim.
                            slice.to_rgba_texture_soft_outline(None, [26, 48, 98, 220], 34)
                        } else if idx == FX_PICKUP_HEAL {
                            slice.to_rgba_texture_soft_outline(None, [22, 74, 52, 220], 34)
                        } else if idx == FX_PICKUP_CRATE {
                            slice.to_rgba_texture_soft_outline(None, [68, 44, 24, 228], 34)
                        } else {
                            slice.to_rgba_texture()
                        };
                    idx += 1;
                }
            }
        }

        let mut tech_icons: [Option<Texture<'static>>; TECH_ICON_COUNT] =
            core::array::from_fn(|_| None);
        if let Ok(reader) = mirx::Reader::open(tech_icons_mirx()) {
            let mut idx = 0usize;
            for entry in reader.chunks() {
                if idx >= TECH_ICON_COUNT {
                    break;
                }
                if let Ok(Some(img)) = entry.image() {
                    tech_icons[idx] =
                        IndexedSlice::from_image(img).and_then(IndexedSlice::to_indexed_texture);
                    idx += 1;
                }
            }
        }

        let ui_metal = mirx::Reader::open(ui_metal_mirx())
            .ok()
            .and_then(|r| r.primary())
            .and_then(|c| c.image().ok().flatten())
            .and_then(IndexedSlice::from_image)
            .and_then(IndexedSlice::to_indexed_texture);

        let lantern_glow = bake_lantern_glow();

        Self {
            logo_tex,
            logo_pulse_palettes,
            floor,
            tower_floors,
            floor_mips: tower_floor_rgba.each_ref().map(|bank| {
                bank.each_ref().map(|pixels| {
                    let mut tile = mip::Tile::default();
                    tile.rebuild(pixels, FLOOR_TILE_SIZE);
                    tile
                })
            }),
            wall_mips: tower_wall_rgba.each_ref().map(|pixels| {
                let mut tile = mip::Tile::default();
                tile.rebuild(pixels, WALL_TILE_SIZE);
                tile
            }),
            tower_floor_rgba,
            tower_walls,
            tower_wall_rgba,
            tech_icons,
            ui_chrome,
            pixel_fx,
            explosion_fx,
            impact_fx,
            poof_fx,
            ui_metal,
            lantern_glow,
        }
    }
}

struct FloorRgbaCache {
    mips: Vec<mip::Tile>,
    tint: (i32, i32, i32),
    ready: bool,
    rgba: [u8; 16 * 4],
    tiles: Vec<u8>,
}

impl FloorRgbaCache {
    const EMPTY: Self = Self {
        tint: (0, 0, 0),
        ready: false,
        rgba: [0; 16 * 4],
        tiles: Vec::new(),
        mips: Vec::new(),
    };
}

thread_local! {
    static ASSETS: RefCell<Option<ParsedAssets>> = const { RefCell::new(None) };
    static FLOOR_CACHE: RefCell<FloorRgbaCache> = const { RefCell::new(FloorRgbaCache::EMPTY) };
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
        assets.logo_tex[index]
            .as_ref()
            .map(|t| (t.width(), t.height()))
            .unwrap_or((44, 56))
    })
}

/// Borrow the zero-copy `I4` indexed texture for title logo glyph `index` (`0..5`).
pub fn with_logo_glyph<R>(index: usize, f: impl FnOnce(&Texture<'_>) -> R) -> Option<R> {
    if index >= LOGO_GLYPH_COUNT {
        return None;
    }
    with_assets(|assets| assets.logo_tex[index].as_ref().map(f))
}

/// Borrow title logo glyph `index` with a zero-alloc palette-space boost
/// (`boost` in `0..=100`) via `Texture::repaletted` — pulses the crimson `⊗`
/// alarm emblem directly on `SwRenderer`'s indexed blit fast path.
pub fn with_logo_glyph_pulsed<R>(
    index: usize,
    boost: i32,
    f: impl FnOnce(&Texture<'_>) -> R,
) -> Option<R> {
    if index >= LOGO_GLYPH_COUNT {
        return None;
    }
    let b = boost.clamp(0, 100);
    if b <= 0 {
        return with_logo_glyph(index, f);
    }
    with_assets(|assets| {
        let base = assets.logo_tex[index].as_ref()?;
        let step = ((b as usize * LOGO_PULSE_STEPS + 50) / 100).clamp(1, LOGO_PULSE_STEPS) - 1;
        let palette = IndexedPalette::from_rgba_bytes(&assets.logo_pulse_palettes[index][step])?;
        let repaletted = base.repaletted(palette).ok()?.with_transient(false);
        Some(f(&repaletted))
    })
}

/// Borrow the cached brushed-gunmetal UI surface overlay (`128x64`, `RGBA8888`).
pub fn with_ui_metal<R>(f: impl FnOnce(&Texture<'static>) -> R) -> Option<R> {
    with_assets(|assets| assets.ui_metal.as_ref().map(f))
}

/// Borrow the cached smooth radial lantern halo (`96×96`, `RGBA8888`).
pub fn with_lantern_glow<R>(f: impl FnOnce(&Texture<'static>) -> R) -> Option<R> {
    with_assets(|assets| assets.lantern_glow.as_ref().map(f))
}

/// Refresh the cached 8 Classic stone floor tiles for `target_slab` with
/// luminance-preserving biome tinting (keeping mortar crevices deep!) and
/// decode-time directional pixel relief.
fn refresh_floor_cache(
    cache: &mut FloorRgbaCache,
    floor: IndexedSlice,
    target_slab: (i32, i32, i32),
) -> Option<()> {
    if cache.ready && cache.tint == target_slab {
        return Some(());
    }
    const BASE: (i32, i32, i32) = (68, 62, 100);
    let dr = target_slab.0 - BASE.0;
    let dg = target_slab.1 - BASE.1;
    let db = target_slab.2 - BASE.2;
    cache.rgba.copy_from_slice(floor.palette);
    for c in cache.rgba.as_chunks_mut::<4>().0 {
        let lum = (i32::from(c[0]) * 30 + i32::from(c[1]) * 59 + i32::from(c[2]) * 11) / 100;
        // Preserve deep mortar shadows while tinting mid/bright slab stone richly.
        let weight = (56 + (lum * 200) / 110).clamp(56, 256);
        c[0] = (i32::from(c[0]) + (dr * weight) / 256).clamp(0, 255) as u8;
        c[1] = (i32::from(c[1]) + (dg * weight) / 256).clamp(0, 255) as u8;
        c[2] = (i32::from(c[2]) + (db * weight) / 256).clamp(0, 255) as u8;
        c[3] = 255;
    }
    let total_bytes = FLOOR_TILE_COUNT * FLOOR_TILE_RGBA_BYTES;
    if cache.tiles.len() != total_bytes {
        cache.tiles.resize(total_bytes, 0);
    }
    let pal = &cache.rgba;
    cache.mips.resize_with(FLOOR_TILE_COUNT, mip::Tile::default);
    let tiles = &mut cache.tiles;
    let side = usize::from(FLOOR_TILE_SIZE);
    let stride = side / 2;
    for tile in 0..FLOOR_TILE_COUNT {
        let s0 = tile * FLOOR_TILE_BYTES;
        let tile_samples = floor.samples.get(s0..s0 + FLOOR_TILE_BYTES)?;
        let dst = &mut tiles[tile * FLOOR_TILE_RGBA_BYTES..(tile + 1) * FLOOR_TILE_RGBA_BYTES];
        for y in 0..side {
            let src_row = &tile_samples[y * stride..(y + 1) * stride];
            let dst_row = &mut dst[y * side * 4..(y + 1) * side * 4];
            for x in 0..side {
                let byte = src_row[x >> 1];
                let pi = if (x & 1) == 0 {
                    (byte >> 4) as usize
                } else {
                    (byte & 0x0F) as usize
                } * 4;
                let di = x * 4;
                dst_row[di..di + 4].copy_from_slice(&pal[pi..pi + 4]);
            }
        }
        apply_pixel_relief(dst, side, side, 42, true, true);
        cache.mips[tile].rebuild(dst, FLOOR_TILE_SIZE);
    }
    cache.tint = target_slab;
    cache.ready = true;
    Some(())
}

/// Borrow one of the 8 baked `48×48` stone floor tiles decoded as opaque
/// `RGBA8888` and tinted to the current wave mood (`target_slab`). The cache
/// refreshes only when `target_slab` changes (once per 5-wave biome or boss).
pub fn with_floor_tile<R>(
    variant: usize,
    target_slab: (i32, i32, i32),
    f: impl FnOnce(&Texture<'_>) -> R,
) -> Option<R> {
    let floor = with_assets(|assets| assets.floor)?;
    let idx = variant % FLOOR_TILE_COUNT;

    FLOOR_CACHE.with(|cell| {
        let mut cache = cell.borrow_mut();
        refresh_floor_cache(&mut cache, floor, target_slab)?;
        let start = idx * FLOOR_TILE_RGBA_BYTES;
        let tile_rgba = cache.tiles.get_mut(start..start + FLOOR_TILE_RGBA_BYTES)?;
        let tex = Texture::new(
            tile_rgba,
            FLOOR_TILE_SIZE,
            FLOOR_TILE_SIZE,
            ColorFormat::RGBA8888,
        )
        .ok()?;
        Some(f(&tex))
    })
}

/// Ensure the tinted Classic stone floor RGBA cache matches `target_slab`, then
/// borrow all 8 contiguous `48×48×4` tile slices at once for 3D floor casting.
pub fn with_classic_floor_pixels<R>(
    target_slab: (i32, i32, i32),
    f: impl FnOnce(&[u8]) -> R,
) -> Option<R> {
    let floor = with_assets(|assets| assets.floor)?;
    FLOOR_CACHE.with(|cell| {
        let mut cache = cell.borrow_mut();
        refresh_floor_cache(&mut cache, floor, target_slab)?;
        if cache.tiles.len() < FLOOR_TILE_COUNT * FLOOR_TILE_RGBA_BYTES {
            return None;
        }
        Some(f(&cache.tiles))
    })
}

pub(crate) fn classic_mips<R>(
    tint: (i32, i32, i32),
    f: impl FnOnce(&[mip::Tile]) -> R,
) -> Option<R> {
    let floor = with_assets(|assets| assets.floor)?;
    FLOOR_CACHE.with(|cell| {
        let mut cache = cell.borrow_mut();
        refresh_floor_cache(&mut cache, floor, tint)?;
        Some(f(&cache.mips))
    })
}

pub(crate) fn tower_mips<R>(floor: u8, f: impl FnOnce(&[mip::Tile]) -> R) -> Option<R> {
    with_assets(|assets| {
        let bank =
            &assets.floor_mips[usize::from(floor.saturating_sub(1)).min(TOWER_FLOOR_COUNT - 1)];
        bank.iter().all(mip::Tile::ready).then(|| f(bank))
    })
}

pub(crate) fn wall_mips<R>(f: impl FnOnce(&[mip::Tile]) -> R) -> Option<R> {
    with_assets(|assets| {
        assets
            .wall_mips
            .iter()
            .all(mip::Tile::ready)
            .then(|| f(&assets.wall_mips))
    })
}

/// Borrow one of the 4 baked `48×48` pixel-art floor textures for Tower floor
/// `floor` (`1..=6`: 1F..4F, 5F Nasdaq, 404 Void). Zero per-frame allocation.
pub fn with_tower_floor_tile<R>(
    floor: u8,
    variant: usize,
    f: impl FnOnce(&Texture<'static>) -> R,
) -> Option<R> {
    let fl = usize::from(floor.saturating_sub(1)).min(TOWER_FLOOR_COUNT - 1);
    let v = variant % TOWER_FLOOR_VARIANTS;
    with_assets(|assets| assets.tower_floors[fl][v].as_ref().map(f))
}

/// Borrow all 4 decoded `48×48×4` RGBA pixel buffers for Tower floor `floor`
/// (`1..=6`) in a single call for fast perspective 3D floor casting.
pub fn with_tower_floor_pixels<R>(
    floor: u8,
    f: impl FnOnce([&[u8]; TOWER_FLOOR_VARIANTS]) -> R,
) -> Option<R> {
    let fl = usize::from(floor.saturating_sub(1)).min(TOWER_FLOOR_COUNT - 1);
    with_assets(|assets| {
        let bank = &assets.tower_floor_rgba[fl];
        if bank.iter().any(|b| b.len() < FLOOR_TILE_RGBA_BYTES) {
            return None;
        }
        Some(f([
            bank[0].as_slice(),
            bank[1].as_slice(),
            bank[2].as_slice(),
            bank[3].as_slice(),
        ]))
    })
}

/// Chunk index inside `tech_icons.mirx` for a Middleware plugin (`0..19`).
pub const fn middleware_icon_index(id: crate::data::MiddlewareId) -> usize {
    id as usize
}

/// Chunk index inside `tech_icons.mirx` for an Active Artifact (`19..25`).
pub const fn active_icon_index(id: crate::data::ActiveArtifactId) -> usize {
    crate::data::MiddlewareId::COUNT + id as usize
}

/// Chunk index inside `tech_icons.mirx` for a Hotfix Macro (`25..33`).
pub const fn macro_icon_index(id: crate::data::HotfixMacroId) -> usize {
    crate::data::MiddlewareId::COUNT + crate::data::ActiveArtifactId::COUNT + id as usize
}

/// Borrow a cached `24×24` `RGBA8888` pixel-art tech icon (`0..33`).
pub fn with_tech_icon<R>(index: usize, f: impl FnOnce(&Texture<'static>) -> R) -> Option<R> {
    if index >= TECH_ICON_COUNT {
        return None;
    }
    with_assets(|assets| assets.tech_icons[index].as_ref().map(f))
}

/// Borrow a cached seamless pixel-art UI chrome texture (`ui_chrome.mirx`, `0..4`).
pub fn with_ui_chrome<R>(index: usize, f: impl FnOnce(&Texture<'static>) -> R) -> Option<R> {
    if index >= UI_CHROME_COUNT {
        return None;
    }
    with_assets(|assets| assets.ui_chrome[index].as_ref().map(f))
}

/// Borrow a cached `32×32` `RGBA8888` architectural wall/roof/glass texture (`tower_walls.mirx`).
pub fn with_wall_tile<R>(index: usize, f: impl FnOnce(&Texture<'static>) -> R) -> Option<R> {
    if index >= WALL_TILE_COUNT {
        return None;
    }
    with_assets(|assets| assets.tower_walls[index].as_ref().map(f))
}

/// Borrow raw `RGBA8888` pixels (`32×32×4`) of all 12 architectural wall textures
/// for zero-alloc perspective-correct 3D pixel wall rasterization.
pub fn with_wall_pixels<R>(f: impl FnOnce(&[Vec<u8>; WALL_TILE_COUNT]) -> R) -> Option<R> {
    with_assets(|assets| {
        if assets.tower_wall_rgba.iter().any(|b| b.len() < 32 * 32 * 4) {
            return None;
        }
        Some(f(&assets.tower_wall_rgba))
    })
}

/// Borrow a cached `RGBA8888` pixel-art arena FX sprite (`pixel_fx.mirx`, `0..55`).
pub fn with_pixel_fx<R>(index: usize, f: impl FnOnce(&Texture<'static>) -> R) -> Option<R> {
    if index >= PIXEL_FX_COUNT {
        return None;
    }
    with_assets(|assets| assets.pixel_fx[index].as_ref().map(f))
}

/// Borrow a pre-decoded `64×64` sculpted explosion frame (`0..8`) for elemental `palette`.
/// Zero per-frame allocation.
pub fn with_explosion_fx<R>(
    palette: FxPalette,
    frame: usize,
    f: impl FnOnce(&Texture<'static>) -> R,
) -> Option<R> {
    let f_idx = frame.min(FX_EXPLOSION_FRAMES - 1);
    with_assets(|assets| assets.explosion_fx[palette as usize][f_idx].as_ref().map(f))
}

/// Borrow a pre-decoded `24×24` animated impact spark frame (`0..4`, Gold or Cyan).
/// Zero per-frame allocation.
pub fn with_impact_fx<R>(
    cyan: bool,
    frame: usize,
    f: impl FnOnce(&Texture<'static>) -> R,
) -> Option<R> {
    let f_idx = frame.min(FX_IMPACT_FRAMES - 1);
    let bank = usize::from(cyan);
    with_assets(|assets| assets.impact_fx[bank][f_idx].as_ref().map(f))
}

/// Borrow a pre-decoded `32×32` animated enemy death poof frame (`0..4`, Warm / Crimson / Cyber).
/// Zero per-frame allocation.
pub fn with_poof_fx<R>(
    palette: PoofPalette,
    frame: usize,
    f: impl FnOnce(&Texture<'static>) -> R,
) -> Option<R> {
    let f_idx = frame.min(FX_POOF_FRAMES - 1);
    with_assets(|assets| assets.poof_fx[palette as usize][f_idx].as_ref().map(f))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tower_floors_and_tech_icons_decode_cleanly() {
        for floor in 1..=7u8 {
            for variant in 0..TOWER_FLOOR_VARIANTS {
                let dims = with_tower_floor_tile(floor, variant, |tex| (tex.width(), tex.height()));
                assert_eq!(
                    dims,
                    Some((FLOOR_TILE_SIZE, FLOOR_TILE_SIZE)),
                    "tower floor {floor} variant {variant}"
                );
            }
        }
        for idx in 0..TECH_ICON_COUNT {
            let dims = with_tech_icon(idx, |tex| (tex.width(), tex.height()));
            assert_eq!(dims, Some((24, 24)), "tech icon {idx}");
        }
        // Every Middleware, ActiveArtifact, and HotfixMacro must map to a unique,
        // non-overlapping icon slot inside `0..TECH_ICON_COUNT`.
        let mut seen = [false; TECH_ICON_COUNT];
        for id in crate::data::MiddlewareId::ALL {
            let idx = middleware_icon_index(id);
            assert!(
                !seen[idx],
                "duplicate icon index {idx} for middleware {id:?}"
            );
            seen[idx] = true;
        }
        for id in crate::data::ActiveArtifactId::ALL {
            let idx = active_icon_index(id);
            assert!(!seen[idx], "duplicate icon index {idx} for active {id:?}");
            seen[idx] = true;
        }
        for id in crate::data::HotfixMacroId::ALL {
            let idx = macro_icon_index(id);
            assert!(!seen[idx], "duplicate icon index {idx} for macro {id:?}");
            seen[idx] = true;
        }
        assert!(
            seen.iter().all(|&used| used),
            "every tech_icons.mirx chunk must be mapped"
        );
        for idx in 0..UI_CHROME_COUNT {
            assert!(with_ui_chrome(idx, |t| t.width() > 0).unwrap_or(false));
        }
        for idx in 0..WALL_TILE_COUNT {
            let dims = with_wall_tile(idx, |tex| (tex.width(), tex.height()));
            assert_eq!(dims, Some((WALL_TILE_SIZE, WALL_TILE_SIZE)), "wall {idx}");
        }
        for idx in 0..PIXEL_FX_COUNT {
            assert!(with_pixel_fx(idx, |t| t.width() >= 16).unwrap_or(false));
        }
        for pal in [
            FxPalette::Fire,
            FxPalette::Cryo,
            FxPalette::Electric,
            FxPalette::Void,
        ] {
            for f in 0..FX_EXPLOSION_FRAMES {
                assert_eq!(
                    with_explosion_fx(pal, f, |t| (t.width(), t.height())),
                    Some((64, 64))
                );
            }
        }
        for cyan in [false, true] {
            for f in 0..FX_IMPACT_FRAMES {
                assert_eq!(
                    with_impact_fx(cyan, f, |t| (t.width(), t.height())),
                    Some((24, 24))
                );
            }
        }
        for pal in [PoofPalette::Warm, PoofPalette::Crimson, PoofPalette::Cyber] {
            for f in 0..FX_POOF_FRAMES {
                assert_eq!(
                    with_poof_fx(pal, f, |t| (t.width(), t.height())),
                    Some((32, 32))
                );
            }
        }
    }
}
