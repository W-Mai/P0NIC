//! Multi-size asymmetric pixel-art Meme wall murals (`1×1` & seamless `2×1`)
//! and load-bearing pillar vertical posters.
//!
//! Baked once into a fixed `OnceLock` atlas of `32×32` `RGBA8888` buffers plus
//! prefiltered mip chains (`Tile`), so the exact same crisp pixel art overlays
//! transparently on:
//! - Tower 2.5D top-down walls & pillars (`ground.rs`)
//! - Tower 3D perspective walls & pillars (`floor.rs`, all 4 faces)
//! - Classic 20-Wave perimeter walls (`floor.rs` & `ground.rs`)
//!
//! Zero per-frame heap allocation.

use std::sync::OnceLock;

use mirui::render::texture::{ColorFormat, Texture};

use crate::materials::mip::Tile;
use crate::sim::{RoomKind, TOWER_COLS, TOWER_ROWS, TileKind, TowerState};

const SZ: usize = 32;
const BYTES: usize = SZ * SZ * 4;

/// One baked `32×32` transparent decal ready for both 2D `Texture` blits and
/// 3D mipmapped `Tile` wall rasterization.
pub(crate) struct MuralDecal {
    raw: [u8; BYTES],
    pub(crate) mip: Tile,
}

impl MuralDecal {
    pub(crate) fn texture(&self) -> Option<Texture<'_>> {
        Texture::from_ref(&self.raw, SZ as u16, SZ as u16, ColorFormat::RGBA8888).ok()
    }
}

/// Every single `32×32` decal slot baked into the `OnceLock` atlas.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
enum Slot {
    // ── Wide 2×1 Panoramas (Left + Right seamless halves) ──────────────────
    WideKunL = 0,
    WideKunR,
    WideFrogTrioL,
    WideFrogTrioR,
    WideSkylineL,
    WideSkylineR,
    WideStonksL,
    WideStonksR,
    WideNyanL,
    WideNyanR,
    WideTelemetryL,
    WideTelemetryR,
    WideNeonP0L,
    WideNeonP0R,
    // ── Solo 1×1 Murals (with organic hang-height offsets built in) ────────
    MemeFrogLaugh,
    MemeFrogStare,
    MemeFrogKungFu,
    MemeFrogCrawl,
    MemeKunChick,
    MemeTieShanKao,
    MemeDoge,
    MemeThisIsFine,
    MemeHakimi,
    MemePepe,
    MemeCapybara,
    MemeMalou,
    MemeCatTable,
    MemeMambo,
    KanbanBoard,
    CoffeeMenu,
    GalleryA,
    GalleryB,
    // ── Load-bearing Pillar vertical taped posters + hazard bumper ─────────
    PillarFrogLaugh,
    PillarFrogStare,
    PillarKunChick,
    PillarTieShanKao,
    PillarFine,
    PillarMalou,
    PillarDoge,
    PillarHazard,
    PillarPlain,
}

const SLOT_COUNT: usize = Slot::PillarPlain as usize + 1;

/// Simple fixed-size software pixel painter (`W × 32`) used once at startup.
struct Canvas<const W: usize> {
    px: Vec<u8>,
}

impl<const W: usize> Canvas<W> {
    fn new() -> Self {
        Self {
            px: vec![0u8; W * SZ * 4],
        }
    }

    #[inline]
    fn put(&mut self, x: i32, y: i32, rgba: [u8; 4]) {
        if x < 0 || y < 0 || x >= W as i32 || y >= SZ as i32 {
            return;
        }
        let i = (y as usize * W + x as usize) * 4;
        if rgba[3] >= 250 {
            self.px[i..i + 4].copy_from_slice(&rgba);
        } else if rgba[3] > 0 {
            let a = u16::from(rgba[3]);
            let inv = 255 - a;
            let da = u16::from(self.px[i + 3]);
            if da == 0 {
                self.px[i..i + 4].copy_from_slice(&rgba);
            } else {
                for c in 0..3 {
                    self.px[i + c] =
                        ((u16::from(rgba[c]) * a + u16::from(self.px[i + c]) * inv) / 255) as u8;
                }
                self.px[i + 3] = (a + (da * inv) / 255).min(255) as u8;
            }
        }
    }

    #[inline]
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        let rgba = rgb(c);
        for dy in 0..h {
            for dx in 0..w {
                self.put(x + dx, y + dy, rgba);
            }
        }
    }

    #[inline]
    fn rect_a(&mut self, x: i32, y: i32, w: i32, h: i32, rgba: [u8; 4]) {
        for dy in 0..h {
            for dx in 0..w {
                self.put(x + dx, y + dy, rgba);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn frame(&mut self, x0: i32, y0: i32, fw: i32, fh: i32, outer: u32, inner: u32, bg: u32) {
        self.rect_a(x0 + 1, y0 + 2, fw, fh, [8, 10, 18, 130]);
        self.rect(x0, y0, fw, fh, 0x120f1a);
        self.rect(x0 + 1, y0 + 1, fw - 2, fh - 2, outer);
        self.rect(x0 + 2, y0 + 2, fw - 4, fh - 4, inner);
        self.rect(x0 + 3, y0 + 3, fw - 6, fh - 6, bg);
    }

    fn slice_decal(&self, x_off: usize) -> MuralDecal {
        let mut raw = [0u8; BYTES];
        for y in 0..SZ {
            let src = (y * W + x_off) * 4;
            let dst = y * SZ * 4;
            raw[dst..dst + SZ * 4].copy_from_slice(&self.px[src..src + SZ * 4]);
        }
        let mut mip = Tile::default();
        mip.rebuild(&raw, SZ as u16);
        MuralDecal { raw, mip }
    }
}

#[inline]
const fn rgb(hex: u32) -> [u8; 4] {
    [
        ((hex >> 16) & 0xff) as u8,
        ((hex >> 8) & 0xff) as u8,
        (hex & 0xff) as u8,
        255,
    ]
}

// ---------------------------------------------------------------------------
// Sub-sprite painters (exact pixel art approved in layout previews v6 & v7!)
// ---------------------------------------------------------------------------

/// Redrawn 24×20 portrait of MilkFrog doubled over laughing (hunched pear
/// leaning forward-left, crescent squinted eyes, diagonal maroon mouth with
/// crisp white teeth, cream belly hollow, dual dark olive-grey hands clutching
/// belly — exact match to approved v7 preview!).
fn paint_frog_laugh_24<const W: usize>(g: &mut Canvas<W>, ox: i32, oy: i32) {
    let mut px = |x: i32, y: i32, w: i32, h: i32, c: u32| g.rect(ox + x, oy + y, w, h, c);
    // Soft bright studio backdrop
    px(0, 0, 24, 20, 0xeceef2);
    px(0, 16, 24, 4, 0xdde1e8);
    // Legs braced at bottom
    px(6, 16, 4, 4, 0xc9a63a);
    px(6, 16, 2, 4, 0xdfc04d);
    px(9, 16, 2, 3, 0xa68428);
    px(15, 16, 4, 4, 0xc9a63a);
    px(15, 16, 2, 4, 0xdfc04d);
    px(18, 16, 1, 4, 0xa68428);
    // Hunched pear-bean yellow torso + arched right back
    px(3, 1, 7, 3, 0xe5cc58);
    px(2, 3, 11, 5, 0xe8ce5c);
    px(10, 2, 6, 4, 0xe5c852);
    px(13, 4, 6, 5, 0xe2c34b);
    px(16, 7, 5, 7, 0xd9b740);
    px(17, 10, 4, 5, 0xc49d31);
    px(5, 13, 14, 4, 0xd3af3c);
    px(7, 15, 10, 2, 0xb38e2b);
    // Top-back lighting highlight
    px(4, 1, 5, 1, 0xf4e37c);
    px(11, 2, 4, 2, 0xf3df75);
    px(15, 5, 3, 2, 0xefd668);
    // Pale cream round belly
    px(6, 8, 9, 6, 0xe2d3bc);
    px(7, 9, 7, 4, 0xede2cf);
    px(6, 13, 8, 2, 0xcab69b);
    // Squinted crescent laughing eyes
    px(2, 6, 3, 2, 0xcfa939);
    px(2, 3, 2, 1, 0x1c1917);
    px(7, 2, 2, 1, 0x1c1917);
    px(6, 3, 1, 1, 0x1c1917);
    // Massive diagonal open laughing mouth + white upper teeth + lower teeth glint
    px(4, 4, 5, 4, 0x290710);
    px(5, 7, 4, 2, 0x3d0c1a);
    px(8, 5, 1, 3, 0x1a040a);
    px(4, 4, 4, 1, 0xf8fafc);
    px(7, 4, 1, 1, 0xe2e8f0);
    px(6, 6, 2, 2, 0x6e1d30);
    px(6, 7, 2, 1, 0xd8c5cc);
    px(5, 9, 4, 1, 0xcfa838);
    // Left arm & dark olive-grey hand clutching belly
    px(2, 7, 3, 5, 0xdfc04c);
    px(2, 7, 1, 4, 0xebd364);
    px(3, 11, 3, 2, 0xc8a336);
    px(5, 11, 3, 3, 0x575248);
    px(6, 11, 3, 1, 0x6b655a);
    px(8, 12, 1, 1, 0x3f3b34);
    px(6, 13, 3, 1, 0x3f3b34);
    // Right arm & dark hand meeting left hand on belly
    px(14, 7, 4, 4, 0xe3c54f);
    px(12, 10, 5, 3, 0xd7b43f);
    px(15, 7, 2, 2, 0xf0d86c);
    px(10, 11, 3, 3, 0x575248);
    px(9, 11, 2, 1, 0x6b655a);
    px(9, 12, 1, 2, 0x3f3b34);
    px(10, 13, 2, 1, 0x3f3b34);
}

fn paint_frog_stare_18<const W: usize>(g: &mut Canvas<W>, ox: i32, oy: i32) {
    let mut px = |x: i32, y: i32, w: i32, h: i32, c: u32| g.rect(ox + x, oy + y, w, h, c);
    px(0, 0, 18, 20, 0xeef2f6);
    px(6, 1, 6, 5, 0xfacc15);
    px(4, 5, 10, 10, 0xfacc15);
    px(12, 6, 2, 9, 0xeab308);
    px(4, 7, 7, 7, 0xf3dfc1);
    px(7, 2, 3, 3, 0x4ade80);
    px(8, 3, 1, 1, 0x111827);
    px(5, 4, 3, 1, 0x78350f);
    px(5, 9, 4, 2, 0x5c4d2e);
    px(6, 15, 2, 3, 0xca8a04);
    px(10, 15, 2, 3, 0xca8a04);
    px(4, 18, 4, 1, 0x4a3d24);
    px(9, 18, 4, 1, 0x4a3d24);
}

fn paint_frog_kungfu_18<const W: usize>(g: &mut Canvas<W>, ox: i32, oy: i32) {
    let mut px = |x: i32, y: i32, w: i32, h: i32, c: u32| g.rect(ox + x, oy + y, w, h, c);
    px(0, 0, 18, 20, 0xeef2f6);
    px(7, 2, 6, 5, 0xfacc15);
    px(6, 6, 9, 8, 0xfacc15);
    px(6, 8, 7, 6, 0xf3dfc1);
    px(7, 3, 2, 2, 0x4ade80);
    px(10, 3, 2, 2, 0x4ade80);
    px(7, 3, 1, 1, 0x111111);
    px(10, 3, 1, 1, 0x111111);
    px(2, 7, 5, 2, 0xeab308);
    px(1, 6, 2, 2, 0x4a351c);
    px(10, 10, 3, 2, 0x4a351c);
    px(4, 13, 3, 4, 0xeab308);
    px(12, 13, 3, 4, 0xeab308);
    px(2, 17, 4, 2, 0x4a351c);
    px(13, 17, 4, 2, 0x4a351c);
}

/// Crawling all-fours tongue-out MilkFrog on grass (from user GIF!).
fn paint_frog_crawl_20<const W: usize>(g: &mut Canvas<W>, ox: i32, oy: i32) {
    let mut px = |x: i32, y: i32, w: i32, h: i32, c: u32| g.rect(ox + x, oy + y, w, h, c);
    px(0, 0, 20, 16, 0x4d6b38);
    px(0, 11, 20, 5, 0x3b542a);
    // Plump arched yellow body + cream underside
    px(2, 2, 12, 9, 0xf2c230);
    px(4, 1, 7, 3, 0xfce05b);
    px(10, 3, 8, 8, 0xf5ca38);
    px(10, 10, 6, 3, 0xead4ae);
    // Bulging mint-green-rimmed eyes
    px(11, 4, 3, 3, 0x6cc666);
    px(15, 4, 3, 3, 0x6cc666);
    px(12, 5, 1, 1, 0x111111);
    px(16, 5, 1, 1, 0x111111);
    // Happy wide mouth + pink tongue sticking out!
    px(12, 7, 5, 2, 0x290b10);
    px(13, 8, 3, 2, 0xf47292);
    // Front & back yellow legs + olive webbed feet
    px(2, 10, 3, 3, 0xd8a320);
    px(1, 13, 3, 2, 0x5d4c2c);
    px(8, 10, 3, 4, 0xe5b228);
    px(7, 14, 4, 1, 0x5d4c2c);
    px(15, 10, 3, 4, 0xd8a320);
    px(15, 14, 4, 1, 0x5d4c2c);
}

fn paint_kun_chick<const W: usize>(g: &mut Canvas<W>, ox: i32, oy: i32) {
    let mut px = |x: i32, y: i32, w: i32, h: i32, c: u32| g.rect(ox + x, oy + y, w, h, c);
    px(0, 0, 20, 16, 0xd8f3f8);
    for i in 0..8 {
        px(0, i, 8 - i, 1, 0x8ad6ee);
    }
    for i in 0..6 {
        px(2 + i, 0, 3, (7 - i).min(6), 0xf48fb1);
    }
    // Basketball on left
    px(0, 9, 5, 7, 0xb45309);
    px(1, 10, 4, 5, 0xea580c);
    px(0, 12, 5, 1, 0x18181b);
    px(2, 9, 1, 7, 0x18181b);
    // Black outfit + white straps + pendant tag
    px(5, 12, 13, 4, 0x111827);
    px(6, 13, 2, 3, 0xe5e7eb);
    px(15, 13, 2, 3, 0xe5e7eb);
    px(9, 14, 5, 1, 0xcbd5e1);
    px(11, 15, 2, 1, 0xcbd5e1);
    // Yellow round chick face + red cheeks + eyes + orange beak
    px(6, 5, 11, 7, 0xfde047);
    px(6, 9, 3, 3, 0xef4444);
    px(15, 9, 2, 3, 0xef4444);
    px(9, 6, 3, 3, 0xffffff);
    px(13, 6, 3, 3, 0xffffff);
    px(11, 7, 1, 2, 0x0f172a);
    px(15, 7, 1, 2, 0x0f172a);
    px(11, 9, 3, 2, 0xf97316);
    // Silver-grey center-parted hair
    px(4, 2, 15, 5, 0x18181b);
    px(4, 6, 4, 3, 0x18181b);
    px(16, 6, 3, 3, 0x18181b);
    px(5, 2, 5, 5, 0x9ca3af);
    px(12, 2, 6, 5, 0x9ca3af);
    px(6, 3, 3, 3, 0xe5e7eb);
    px(13, 3, 3, 3, 0xe5e7eb);
    px(10, 3, 2, 2, 0x18181b);
}

fn paint_tieshankao<const W: usize>(g: &mut Canvas<W>, ox: i32, oy: i32) {
    let mut px = |x: i32, y: i32, w: i32, h: i32, c: u32| g.rect(ox + x, oy + y, w, h, c);
    px(0, 0, 20, 16, 0xeef2ff);
    for i in 0..6 {
        px(i, 8 + i, 4, 2, 0x7dd3fc);
    }
    px(0, 13, 20, 3, 0xc8b6a6);
    px(9, 1, 5, 3, 0x3f3f46);
    px(12, 2, 2, 2, 0xfca5a5);
    px(5, 4, 9, 5, 0x111827);
    px(4, 5, 2, 3, 0x111827);
    px(13, 5, 2, 4, 0x111827);
    // Iconic white Y-shaped suspenders + brass clasp
    px(8, 4, 1, 2, 0xf8fafc);
    px(9, 5, 2, 2, 0xf8fafc);
    px(11, 5, 2, 1, 0xf8fafc);
    px(9, 7, 2, 2, 0xf8fafc);
    px(9, 6, 2, 1, 0xd97706);
    // Wide-stance grey trousers
    px(6, 9, 8, 3, 0x78716c);
    px(4, 11, 3, 5, 0x78716c);
    px(13, 11, 3, 5, 0x78716c);
    px(5, 12, 1, 4, 0x57534e);
    px(14, 12, 1, 4, 0x57534e);
}

fn paint_pillar_bumper(g: &mut Canvas<32>) {
    for bx in (2..30).step_by(4) {
        let col = if ((bx >> 2) & 1) == 0 {
            0xeab308
        } else {
            0x18181b
        };
        g.rect(bx, 25, 4, 5, col);
    }
    g.rect(2, 24, 28, 1, 0x111827);
}

#[inline(never)]
fn build_wide_murals(out: &mut [Option<MuralDecal>]) {
    let mut put = |s: Slot, d: MuralDecal| out[s as usize] = Some(d);

    // ── Wide 2×1 Panoramas (64×32 -> split into L/R 32×32) ─────────────────
    {
        let mut g = Canvas::<64>::new();
        g.frame(2, 2, 60, 22, 0xbe185d, 0x38bdf8, 0xd8f3f8);
        paint_kun_chick(&mut g, 5, 5);
        g.rect(26, 5, 12, 16, 0x1e1b4b);
        g.rect(29, 7, 6, 6, 0xea580c);
        g.rect(29, 10, 6, 1, 0x18181b);
        g.rect(32, 7, 1, 6, 0x18181b);
        g.rect(28, 15, 8, 2, 0xf472b6);
        g.rect(28, 18, 8, 1, 0x38bdf8);
        paint_tieshankao(&mut g, 39, 5);
        put(Slot::WideKunL, g.slice_decal(0));
        put(Slot::WideKunR, g.slice_decal(32));
    }
    {
        // WideFrogTrio: Stare -> KungFu -> Redrawn 24×20 Laughing Frog!
        let mut g = Canvas::<64>::new();
        g.frame(1, 1, 62, 24, 0xa16207, 0xfde047, 0x1e293b);
        paint_frog_stare_18(&mut g, 3, 3);
        g.rect(21, 3, 1, 20, 0x0f172a);
        paint_frog_kungfu_18(&mut g, 22, 3);
        g.rect(40, 3, 1, 20, 0x0f172a);
        // Crop 20px of the redrawn 24×20 laughing frog cleanly into x=41..61
        let mut tmp = Canvas::<24>::new();
        paint_frog_laugh_24(&mut tmp, 0, 0);
        for y in 0..20 {
            for x in 0..20 {
                let si = (y * 24 + (x + 1)) * 4;
                g.put(
                    41 + x as i32,
                    3 + y as i32,
                    [tmp.px[si], tmp.px[si + 1], tmp.px[si + 2], tmp.px[si + 3]],
                );
            }
        }
        put(Slot::WideFrogTrioL, g.slice_decal(0));
        put(Slot::WideFrogTrioR, g.slice_decal(32));
    }
    {
        let mut g = Canvas::<64>::new();
        g.frame(3, 2, 58, 22, 0x475569, 0x94a3b8, 0x0f1c3a);
        g.rect(6, 13, 52, 8, 0x1d3261);
        for [bx, by, bw, bh] in [
            [7, 11, 6, 10],
            [14, 7, 7, 14],
            [22, 12, 5, 9],
            [29, 6, 8, 15],
            [38, 10, 6, 11],
            [45, 8, 7, 13],
            [53, 13, 5, 8],
        ] {
            g.rect(bx, by, bw, bh, 0x091022);
            let mut wy = by + 2;
            while wy < 20 {
                g.rect(bx + 1, wy, 1, 1, 0xfde047);
                g.rect(bx + bw - 2, wy + 1, 1, 1, 0xfde047);
                wy += 3;
            }
        }
        g.rect(32, 5, 2, 1, 0xef4444);
        g.rect(21, 5, 2, 16, 0x475569);
        g.rect(42, 5, 2, 16, 0x475569);
        put(Slot::WideSkylineL, g.slice_decal(0));
        put(Slot::WideSkylineR, g.slice_decal(32));
    }
    {
        let mut g = Canvas::<64>::new();
        g.frame(3, 2, 58, 22, 0x92400e, 0xfbbf24, 0x0b1528);
        for i in 0..38 {
            let col = if i > 26 { 0xfacc15 } else { 0xf97316 };
            let py = (19 - (i * 34) / 100).max(6);
            g.rect(18 + i, py, 2, 2, col);
        }
        g.rect(51, 5, 6, 2, 0xfef08a);
        g.rect(55, 5, 2, 6, 0xfef08a);
        g.rect(9, 7, 7, 8, 0xcbd5e1);
        g.rect(7, 15, 12, 6, 0x1e293b);
        g.rect(12, 16, 2, 5, 0xef4444);
        put(Slot::WideStonksL, g.slice_decal(0));
        put(Slot::WideStonksR, g.slice_decal(32));
    }
    {
        let mut g = Canvas::<64>::new();
        g.frame(3, 3, 58, 20, 0x312e81, 0x818cf8, 0x0d2550);
        let rb = [0xef4444, 0xf97316, 0xfacc15, 0x22c55e, 0x38bdf8, 0xa855f7];
        for rx in (6..42).step_by(4) {
            let shift = if ((rx >> 2) & 1) == 0 { 1 } else { 0 };
            for (i, &col) in rb.iter().enumerate() {
                g.rect(rx, 9 + i as i32 + shift, 4, 1, col);
            }
        }
        g.rect(40, 8, 11, 9, 0xf5d0a9);
        g.rect(41, 9, 9, 7, 0xf472b6);
        g.rect(49, 10, 7, 6, 0x94a3b8);
        g.rect(53, 12, 1, 1, 0x111111);
        g.rect(55, 12, 1, 1, 0x111111);
        put(Slot::WideNyanL, g.slice_decal(0));
        put(Slot::WideNyanR, g.slice_decal(32));
    }
    {
        let mut g = Canvas::<64>::new();
        g.frame(2, 3, 60, 20, 0x334155, 0x475569, 0x050b14);
        for sx in (6..=46).step_by(13) {
            g.rect(sx, 6, 11, 14, 0x071b18);
            let col = if sx == 45 {
                0xef4444
            } else if sx == 32 {
                0x38bdf8
            } else {
                0x10b981
            };
            g.rect(sx + 1, 8, 8, 2, col);
            g.rect(sx + 2, 14, 2, 4, col);
            g.rect(sx + 5, 11, 2, 7, col);
        }
        put(Slot::WideTelemetryL, g.slice_decal(0));
        put(Slot::WideTelemetryR, g.slice_decal(32));
    }
    {
        let mut g = Canvas::<64>::new();
        g.frame(4, 4, 56, 18, 0x1e293b, 0x38bdf8, 0x090d16);
        g.rect(9, 8, 2, 10, 0x22d3ee);
        g.rect(11, 8, 4, 2, 0x22d3ee);
        g.rect(15, 9, 2, 3, 0x22d3ee);
        g.rect(11, 12, 4, 2, 0x22d3ee);
        g.rect(20, 8, 7, 2, 0xfbbf24);
        g.rect(20, 16, 7, 2, 0xfbbf24);
        g.rect(20, 8, 2, 10, 0xfbbf24);
        g.rect(25, 8, 2, 10, 0xfbbf24);
        g.rect(23, 12, 2, 2, 0xef4444);
        g.rect(30, 8, 2, 10, 0x22d3ee);
        g.rect(32, 10, 2, 2, 0x22d3ee);
        g.rect(34, 12, 2, 2, 0x22d3ee);
        g.rect(36, 8, 2, 10, 0x22d3ee);
        g.rect(41, 8, 2, 10, 0x22d3ee);
        g.rect(46, 8, 6, 2, 0x22d3ee);
        g.rect(46, 16, 6, 2, 0x22d3ee);
        g.rect(46, 8, 2, 10, 0x22d3ee);
        put(Slot::WideNeonP0L, g.slice_decal(0));
        put(Slot::WideNeonP0R, g.slice_decal(32));
    }
}

#[inline(never)]
fn build_solo_murals(out: &mut [Option<MuralDecal>]) {
    let mut put = |s: Slot, d: MuralDecal| out[s as usize] = Some(d);

    // ── Solo 1×1 Murals (varied frame sizes & hang heights!) ───────────────
    {
        // Redrawn 24×20 MilkFrog Laughing!
        let mut g = Canvas::<32>::new();
        g.rect_a(3, 3, 28, 24, [8, 10, 18, 130]);
        g.rect(2, 1, 28, 24, 0x120f1a);
        g.rect(3, 2, 26, 22, 0xb45309);
        g.rect(4, 3, 24, 20, 0xfde047);
        paint_frog_laugh_24(&mut g, 4, 3);
        put(Slot::MemeFrogLaugh, g.slice_decal(0));
    }
    {
        let mut g = Canvas::<32>::new();
        g.frame(4, 2, 24, 24, 0x4d7c0f, 0xa3e635, 0xeef2f6);
        paint_frog_stare_18(&mut g, 7, 4);
        put(Slot::MemeFrogStare, g.slice_decal(0));
    }
    {
        let mut g = Canvas::<32>::new();
        g.frame(4, 1, 24, 24, 0xb45309, 0xfacc15, 0xeef2f6);
        paint_frog_kungfu_18(&mut g, 7, 3);
        put(Slot::MemeFrogKungFu, g.slice_decal(0));
    }
    {
        let mut g = Canvas::<32>::new();
        g.frame(3, 4, 26, 22, 0x15803d, 0x86efac, 0x4d6b38);
        paint_frog_crawl_20(&mut g, 6, 7);
        put(Slot::MemeFrogCrawl, g.slice_decal(0));
    }
    {
        let mut g = Canvas::<32>::new();
        g.frame(3, 2, 26, 22, 0x0284c7, 0xf472b6, 0xd8f3f8);
        paint_kun_chick(&mut g, 6, 5);
        put(Slot::MemeKunChick, g.slice_decal(0));
    }
    {
        let mut g = Canvas::<32>::new();
        g.frame(3, 3, 26, 22, 0x334155, 0xe2e8f0, 0xeef2ff);
        paint_tieshankao(&mut g, 6, 6);
        put(Slot::MemeTieShanKao, g.slice_decal(0));
    }
    {
        let mut g = Canvas::<32>::new();
        g.frame(3, 2, 26, 21, 0xd97706, 0xfde047, 0xfef3c7);
        g.rect(10, 7, 3, 4, 0xd98a36);
        g.rect(19, 7, 3, 4, 0xd98a36);
        g.rect(9, 10, 14, 9, 0xd98a36);
        g.rect(10, 14, 12, 5, 0xf8e7c2);
        g.rect(11, 12, 3, 2, 0xffffff);
        g.rect(18, 12, 3, 2, 0xffffff);
        g.rect(13, 12, 1, 2, 0x111111);
        g.rect(20, 12, 1, 2, 0x111111);
        g.rect(15, 15, 3, 2, 0x111111);
        put(Slot::MemeDoge, g.slice_decal(0));
    }
    {
        let mut g = Canvas::<32>::new();
        g.frame(3, 4, 26, 21, 0x7f1d1d, 0xf59e0b, 0xdc2626);
        g.rect(7, 11, 5, 10, 0xf97316);
        g.rect(20, 10, 5, 11, 0xf97316);
        g.rect(13, 9, 6, 2, 0x18181b);
        g.rect(14, 7, 4, 2, 0x18181b);
        g.rect(12, 11, 8, 7, 0xeab308);
        g.rect(20, 17, 3, 4, 0xffffff);
        put(Slot::MemeThisIsFine, g.slice_decal(0));
    }
    {
        let mut g = Canvas::<32>::new();
        g.frame(4, 3, 24, 19, 0x9a3412, 0xfdba74, 0x1e293b);
        g.rect(9, 7, 3, 4, 0xea8a33);
        g.rect(19, 7, 3, 4, 0xea8a33);
        g.rect(9, 10, 13, 9, 0xea8a33);
        g.rect(11, 14, 9, 5, 0xfff7ed);
        g.rect(11, 12, 2, 2, 0x111111);
        g.rect(18, 12, 2, 2, 0x111111);
        g.rect(23, 7, 2, 4, 0x38bdf8);
        put(Slot::MemeHakimi, g.slice_decal(0));
    }
    {
        let mut g = Canvas::<32>::new();
        g.frame(4, 2, 24, 20, 0x14532d, 0x4ade80, 0x1e3a5f);
        g.rect(8, 10, 16, 9, 0x4d9b44);
        g.rect(10, 7, 5, 4, 0x4d9b44);
        g.rect(17, 7, 5, 4, 0x4d9b44);
        g.rect(10, 9, 4, 2, 0xffffff);
        g.rect(17, 9, 4, 2, 0xffffff);
        g.rect(12, 9, 2, 2, 0x111111);
        g.rect(19, 9, 2, 2, 0x111111);
        g.rect(10, 15, 12, 2, 0xc26d5a);
        put(Slot::MemePepe, g.slice_decal(0));
    }
    {
        let mut g = Canvas::<32>::new();
        g.frame(3, 3, 26, 21, 0x854d0e, 0xfacc15, 0x0f4c5c);
        g.rect(6, 19, 20, 2, 0x38bdf8);
        g.rect(9, 12, 14, 7, 0xb07a4f);
        g.rect(11, 10, 10, 3, 0xb07a4f);
        g.rect(12, 14, 3, 1, 0x18181b);
        g.rect(18, 14, 3, 1, 0x18181b);
        g.rect(14, 7, 4, 3, 0xf97316);
        g.rect(16, 6, 2, 1, 0x22c55e);
        put(Slot::MemeCapybara, g.slice_decal(0));
    }
    {
        let mut g = Canvas::<32>::new();
        g.frame(4, 2, 24, 21, 0x57534e, 0xa8a29e, 0x334155);
        g.rect(10, 7, 12, 9, 0x7c5338);
        g.rect(11, 9, 10, 6, 0xf1cca7);
        g.rect(13, 10, 2, 2, 0x111111);
        g.rect(17, 10, 2, 2, 0x111111);
        g.rect(10, 16, 12, 4, 0xe2e8f0);
        g.rect(14, 16, 1, 3, 0x3b82f6);
        g.rect(17, 16, 1, 3, 0x3b82f6);
        g.rect(14, 18, 4, 2, 0xfacc15);
        put(Slot::MemeMalou, g.slice_decal(0));
    }
    {
        // Smudge white cat at dinner table
        let mut g = Canvas::<32>::new();
        g.frame(4, 4, 24, 20, 0x475569, 0x94a3b8, 0x1e293b);
        g.rect(9, 8, 3, 4, 0xf1f5f9);
        g.rect(19, 8, 3, 4, 0xf1f5f9);
        g.rect(9, 10, 13, 7, 0xf8fafc);
        g.rect(11, 12, 3, 1, 0x111111);
        g.rect(17, 12, 3, 1, 0x111111);
        g.rect(14, 14, 3, 2, 0xfda4af);
        g.rect(7, 17, 18, 4, 0xe2e8f0);
        g.rect(11, 17, 9, 2, 0x22c55e);
        put(Slot::MemeCatTable, g.slice_decal(0));
    }
    {
        // Mambo mascot poster
        let mut g = Canvas::<32>::new();
        g.frame(4, 2, 24, 22, 0x7e22ce, 0xe879f9, 0x2e1065);
        g.rect(10, 7, 12, 11, 0xfef08a);
        g.rect(9, 5, 14, 4, 0x60a5fa);
        g.rect(12, 10, 2, 2, 0x111111);
        g.rect(18, 10, 2, 2, 0x111111);
        g.rect(14, 13, 4, 2, 0xf43f5e);
        g.rect(8, 18, 16, 3, 0xc084fc);
        put(Slot::MemeMambo, g.slice_decal(0));
    }
    {
        // Agile Kanban sticky-note board
        let mut g = Canvas::<32>::new();
        g.frame(2, 3, 28, 20, 0x475569, 0xcbd5e1, 0xf1f5f9);
        g.rect(11, 6, 1, 14, 0x94a3b8);
        g.rect(20, 6, 1, 14, 0x94a3b8);
        g.rect(6, 7, 4, 4, 0xfde047);
        g.rect(6, 12, 4, 4, 0xf472b6);
        g.rect(13, 8, 5, 4, 0x38bdf8);
        g.rect(13, 14, 5, 4, 0xfb923c);
        g.rect(22, 7, 4, 4, 0x4ade80);
        g.rect(22, 13, 4, 4, 0x4ade80);
        put(Slot::KanbanBoard, g.slice_decal(0));
    }
    {
        // Coffee chalkboard menu
        let mut g = Canvas::<32>::new();
        g.frame(3, 3, 26, 20, 0x78350f, 0xd97706, 0x14261c);
        g.rect(7, 7, 12, 2, 0xfef3c7);
        g.rect(7, 11, 9, 1, 0xcbd5e1);
        g.rect(7, 14, 11, 1, 0xcbd5e1);
        g.rect(7, 17, 8, 1, 0xcbd5e1);
        g.rect(20, 12, 5, 6, 0xfde68a);
        g.rect(21, 10, 1, 2, 0x94a3b8);
        g.rect(23, 9, 1, 3, 0x94a3b8);
        put(Slot::CoffeeMenu, g.slice_decal(0));
    }
    {
        // Casual Gallery A: mini KunChick + wall clock + sticky notes!
        let mut g = Canvas::<32>::new();
        g.frame(2, 2, 14, 14, 0x0284c7, 0xf472b6, 0xd8f3f8);
        g.rect(6, 7, 6, 5, 0xfde047);
        g.rect(5, 5, 8, 3, 0x9ca3af);
        g.rect(6, 10, 2, 2, 0xef4444);
        g.rect(20, 3, 9, 9, 0x0f172a);
        g.rect(21, 4, 7, 7, 0xf8fafc);
        g.rect(24, 5, 1, 3, 0x111111);
        g.rect(24, 7, 3, 1, 0x111111);
        g.rect(16, 16, 5, 5, 0xfde047);
        g.rect(23, 15, 5, 5, 0xf472b6);
        g.rect(19, 20, 5, 4, 0x38bdf8);
        g.rect(5, 18, 6, 5, 0x4ade80);
        put(Slot::GalleryA, g.slice_decal(0));
    }
    {
        // Casual Gallery B: mini MilkFrog + This Is Fine + notes!
        let mut g = Canvas::<32>::new();
        g.frame(15, 2, 15, 14, 0xca8a04, 0xfde047, 0xf3f4f6);
        g.rect(19, 6, 7, 7, 0xfacc15);
        g.rect(19, 8, 4, 4, 0xf3dfc1);
        g.rect(21, 7, 2, 2, 0x4ade80);
        g.frame(2, 9, 11, 13, 0x7f1d1d, 0xf59e0b, 0xdc2626);
        g.rect(5, 13, 5, 5, 0xeab308);
        g.rect(17, 18, 6, 5, 0xfde047);
        g.rect(24, 17, 5, 5, 0x38bdf8);
        put(Slot::GalleryB, g.slice_decal(0));
    }
}

#[inline(never)]
fn build_pillar_murals(out: &mut [Option<MuralDecal>]) {
    let mut put = |s: Slot, d: MuralDecal| out[s as usize] = Some(d);

    // ── Pillar Vertical Taped Posters + Bottom Yellow-Black Safety Bumper ──
    {
        let mut g = Canvas::<32>::new();
        paint_pillar_bumper(&mut g);
        g.rect(5, 3, 22, 20, 0x111827);
        let mut tmp = Canvas::<24>::new();
        paint_frog_laugh_24(&mut tmp, 0, 0);
        for y in 0..18 {
            for x in 0..20 {
                let si = (y * 24 + (x + 2)) * 4;
                g.put(
                    6 + x as i32,
                    4 + y as i32,
                    [tmp.px[si], tmp.px[si + 1], tmp.px[si + 2], tmp.px[si + 3]],
                );
            }
        }
        g.rect(5, 3, 2, 2, 0xcbd5e1);
        g.rect(25, 3, 2, 2, 0xcbd5e1);
        put(Slot::PillarFrogLaugh, g.slice_decal(0));
    }
    {
        let mut g = Canvas::<32>::new();
        paint_pillar_bumper(&mut g);
        g.rect(7, 4, 18, 18, 0x111827);
        g.rect(8, 5, 16, 16, 0xeef2f6);
        g.rect(13, 6, 5, 5, 0xfacc15);
        g.rect(11, 10, 9, 8, 0xfacc15);
        g.rect(11, 11, 5, 6, 0xf3dfc1);
        g.rect(13, 7, 3, 3, 0x4ade80);
        g.rect(14, 8, 1, 1, 0x111111);
        g.rect(12, 13, 3, 2, 0x5c4d2e);
        g.rect(11, 19, 3, 1, 0x5c4d2e);
        g.rect(16, 19, 3, 1, 0x5c4d2e);
        g.rect(7, 4, 2, 2, 0xcbd5e1);
        g.rect(23, 4, 2, 2, 0xcbd5e1);
        put(Slot::PillarFrogStare, g.slice_decal(0));
    }
    {
        let mut g = Canvas::<32>::new();
        paint_pillar_bumper(&mut g);
        g.rect(7, 4, 18, 18, 0x111827);
        g.rect(8, 5, 16, 16, 0xd8f3f8);
        g.rect(8, 5, 6, 4, 0xf48fb1);
        g.rect(8, 14, 4, 6, 0xea580c);
        g.rect(11, 10, 10, 6, 0xfde047);
        g.rect(11, 13, 2, 3, 0xef4444);
        g.rect(19, 13, 2, 3, 0xef4444);
        g.rect(10, 7, 5, 5, 0x9ca3af);
        g.rect(16, 7, 6, 5, 0x9ca3af);
        g.rect(11, 16, 10, 4, 0x111827);
        g.rect(12, 17, 2, 3, 0xffffff);
        g.rect(18, 17, 2, 3, 0xffffff);
        g.rect(7, 4, 2, 2, 0xcbd5e1);
        g.rect(23, 4, 2, 2, 0xcbd5e1);
        put(Slot::PillarKunChick, g.slice_decal(0));
    }
    {
        let mut g = Canvas::<32>::new();
        paint_pillar_bumper(&mut g);
        g.rect(7, 4, 18, 18, 0x111827);
        g.rect(8, 5, 16, 16, 0xeef2ff);
        g.rect(8, 14, 6, 4, 0x7dd3fc);
        g.rect(14, 6, 4, 3, 0x3f3f46);
        g.rect(11, 9, 8, 5, 0x111827);
        g.rect(14, 9, 1, 2, 0xf8fafc);
        g.rect(15, 10, 2, 2, 0xf8fafc);
        g.rect(15, 12, 2, 2, 0xf8fafc);
        g.rect(11, 14, 8, 3, 0x78716c);
        g.rect(10, 16, 3, 4, 0x78716c);
        g.rect(17, 16, 3, 4, 0x78716c);
        g.rect(7, 4, 2, 2, 0xcbd5e1);
        g.rect(23, 4, 2, 2, 0xcbd5e1);
        put(Slot::PillarTieShanKao, g.slice_decal(0));
    }
    {
        let mut g = Canvas::<32>::new();
        paint_pillar_bumper(&mut g);
        g.rect(7, 4, 18, 18, 0x111827);
        g.rect(8, 5, 16, 16, 0xdc2626);
        g.rect(9, 9, 14, 11, 0xf97316);
        g.rect(13, 10, 6, 6, 0xeab308);
        g.rect(14, 8, 4, 2, 0x18181b);
        g.rect(7, 4, 2, 2, 0xcbd5e1);
        g.rect(23, 4, 2, 2, 0xcbd5e1);
        put(Slot::PillarFine, g.slice_decal(0));
    }
    {
        let mut g = Canvas::<32>::new();
        paint_pillar_bumper(&mut g);
        g.rect(7, 4, 18, 18, 0x111827);
        g.rect(8, 5, 16, 16, 0x334155);
        g.rect(12, 7, 8, 7, 0x7c5338);
        g.rect(13, 9, 6, 4, 0xf1cca7);
        g.rect(11, 14, 10, 5, 0xe2e8f0);
        g.rect(14, 14, 4, 4, 0x3b82f6);
        g.rect(7, 4, 2, 2, 0xcbd5e1);
        g.rect(23, 4, 2, 2, 0xcbd5e1);
        put(Slot::PillarMalou, g.slice_decal(0));
    }
    {
        let mut g = Canvas::<32>::new();
        paint_pillar_bumper(&mut g);
        g.rect(7, 4, 18, 18, 0x111827);
        g.rect(8, 5, 16, 16, 0xfef3c7);
        g.rect(11, 8, 3, 3, 0xd98a36);
        g.rect(18, 8, 3, 3, 0xd98a36);
        g.rect(10, 10, 12, 8, 0xd98a36);
        g.rect(11, 14, 10, 4, 0xf8e7c2);
        g.rect(12, 12, 2, 2, 0x111111);
        g.rect(18, 12, 2, 2, 0x111111);
        g.rect(15, 15, 2, 2, 0x111111);
        g.rect(7, 4, 2, 2, 0xcbd5e1);
        g.rect(23, 4, 2, 2, 0xcbd5e1);
        put(Slot::PillarDoge, g.slice_decal(0));
    }
    {
        let mut g = Canvas::<32>::new();
        paint_pillar_bumper(&mut g);
        g.rect(7, 4, 18, 18, 0x111827);
        g.rect(8, 5, 16, 16, 0xfacc15);
        g.rect(10, 7, 12, 12, 0x18181b);
        g.rect(16, 8, 2, 4, 0xfacc15);
        g.rect(14, 11, 4, 3, 0xfacc15);
        g.rect(15, 13, 2, 4, 0xfacc15);
        put(Slot::PillarHazard, g.slice_decal(0));
    }
    {
        let mut g = Canvas::<32>::new();
        paint_pillar_bumper(&mut g);
        put(Slot::PillarPlain, g.slice_decal(0));
    }
}

#[inline(never)]
fn build_atlas() -> Vec<MuralDecal> {
    let mut out: Vec<Option<MuralDecal>> = (0..SLOT_COUNT).map(|_| None).collect();
    build_wide_murals(&mut out);
    build_solo_murals(&mut out);
    build_pillar_murals(&mut out);
    out.into_iter().map(Option::unwrap).collect()
}

fn atlas() -> &'static [MuralDecal] {
    static ATLAS: OnceLock<Vec<MuralDecal>> = OnceLock::new();
    ATLAS.get_or_init(build_atlas)
}

#[inline]
const fn hash32(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^ (x >> 16)
}

/// Choose a room-flavored Wide 2×1 pair `(Left, Right)`.
const fn pick_wide(theme_id: u8, h: u32) -> (Slot, Slot) {
    use Slot::*;
    let pool: &[(Slot, Slot)] = match theme_id {
        // Cubicles / Act I
        0 => &[
            (WideKunL, WideKunR),
            (WideFrogTrioL, WideFrogTrioR),
            (WideSkylineL, WideSkylineR),
            (WideNyanL, WideNyanR),
        ],
        // Pantry / Lounge / Act II
        1 => &[
            (WideFrogTrioL, WideFrogTrioR),
            (WideKunL, WideKunR),
            (WideNyanL, WideNyanR),
            (WideSkylineL, WideSkylineR),
        ],
        // Meeting / Atrium / Executive / Act IV
        2 => &[
            (WideStonksL, WideStonksR),
            (WideNeonP0L, WideNeonP0R),
            (WideSkylineL, WideSkylineR),
            (WideKunL, WideKunR),
        ],
        // Server / Datacenter / Elite / Act III
        _ => &[
            (WideTelemetryL, WideTelemetryR),
            (WideNeonP0L, WideNeonP0R),
            (WideStonksL, WideStonksR),
            (WideFrogTrioL, WideFrogTrioR),
        ],
    };
    pool[(h as usize) % pool.len()]
}

/// Choose a room-flavored Solo 1×1 mural.
const fn pick_solo(theme_id: u8, h: u32) -> Slot {
    use Slot::*;
    let pool: &[Slot] = match theme_id {
        0 => &[
            MemeKunChick,
            MemeFrogLaugh,
            MemeTieShanKao,
            MemeFrogStare,
            MemeDoge,
            MemePepe,
            MemeMalou,
            KanbanBoard,
            MemeCatTable,
            MemeMambo,
        ],
        1 => &[
            MemeFrogLaugh,
            MemeFrogCrawl,
            MemeFrogKungFu,
            MemeThisIsFine,
            MemeCapybara,
            MemeHakimi,
            CoffeeMenu,
            MemeKunChick,
            MemeCatTable,
        ],
        2 => &[
            MemeKunChick,
            MemeTieShanKao,
            MemeFrogLaugh,
            MemeDoge,
            MemeCapybara,
            MemeMalou,
            KanbanBoard,
            MemeMambo,
        ],
        _ => &[
            MemeThisIsFine,
            MemePepe,
            MemeFrogStare,
            MemeFrogKungFu,
            MemeMalou,
            MemeDoge,
            MemeTieShanKao,
            MemeFrogLaugh,
        ],
    };
    pool[(h as usize) % pool.len()]
}

/// Organic semi-structured layout along a contiguous run of wall tiles
/// (`0..run_len`): mixes `Wide 2×1` spans, `Solo 1×1` frames, `Gallery`
/// collages, and deliberate blank breathing tiles! Zero allocation, O(run_len).
fn resolve_run_slot(seed: u32, theme_id: u8, run_len: usize, pos: usize) -> Option<Slot> {
    if run_len == 0 || pos >= run_len {
        return None;
    }
    let mut i = 0usize;
    let mut step = 0u32;
    while i < run_len {
        let h =
            hash32(seed ^ step.wrapping_mul(0x9e37_79b9) ^ (i as u32).wrapping_mul(0x045d_9f3b));
        let rem = run_len - i;
        let roll = h % 100;
        if rem >= 2 && roll < 32 {
            // Wide 2×1 mural spanning `i` (Left) and `i + 1` (Right)
            let (l, r) = pick_wide(theme_id, h >> 8);
            if pos == i {
                return Some(l);
            }
            if pos == i + 1 {
                return Some(r);
            }
            // Leave a 1-tile breathing gap after a wide panorama ~65% of the time
            i += if ((h >> 16) % 100) < 65 { 3 } else { 2 };
        } else if roll < 72 {
            // Solo 1×1 Meme portrait
            if pos == i {
                return Some(pick_solo(theme_id, h >> 8));
            }
            i += if ((h >> 16) % 100) < 42 { 2 } else { 1 };
        } else if roll < 86 {
            // Casual multi-item Gallery collage
            if pos == i {
                return Some(if (h & 256) == 0 {
                    Slot::GalleryA
                } else {
                    Slot::GalleryB
                });
            }
            i += 2;
        } else {
            // Intentional blank breathing bay
            i += 1;
        }
        step = step.wrapping_add(1);
    }
    None
}

fn room_theme(kind: RoomKind) -> u8 {
    match kind {
        RoomKind::CombatCubicles | RoomKind::Secret => 0,
        RoomKind::CombatPantry | RoomKind::BreakLounge => 1,
        RoomKind::Atrium | RoomKind::CombatMeeting | RoomKind::Vault | RoomKind::BossHall => 2,
        RoomKind::ServerRack | RoomKind::EliteTrial => 3,
    }
}

/// Resolve the mural decal on an exposed `WallSolid` face in Tower mode.
/// `face`: `0 = South (viewed from r-1, u goes +c)`, `1 = North (viewed from r+1, u goes -c)`,
/// `2 = West (viewed from c-1, u goes -r)`, `3 = East (viewed from c+1, u goes +r)`.
pub(crate) fn tower_wall_decal(
    tower: &TowerState,
    c: usize,
    r: usize,
    face: u8,
) -> Option<&'static MuralDecal> {
    if tower.tile(c, r) != TileKind::WallSolid {
        return None;
    }
    // Check that the tile directly in front of this face is an interior walkable floor
    // (never decorate outer void faces or corridors pinched against doors).
    let (fc, fr) = match face {
        0 => (c, r.checked_sub(1)?),
        1 => (c, (r + 1 < TOWER_ROWS).then_some(r + 1)?),
        2 => (c.checked_sub(1)?, r),
        _ => ((c + 1 < TOWER_COLS).then_some(c + 1)?, r),
    };
    if !matches!(
        tower.tile(fc, fr),
        TileKind::Floor | TileKind::Gap | TileKind::Plinth
    ) {
        return None;
    }
    // Identify contiguous run of eligible `WallSolid` tiles along this wall plane.
    let eligible = |tc: usize, tr: usize| -> bool {
        if tc >= TOWER_COLS || tr >= TOWER_ROWS || tower.tile(tc, tr) != TileKind::WallSolid {
            return false;
        }
        let (nc, nr) = match face {
            0 => (tc, tr.wrapping_sub(1)),
            1 => (tc, tr + 1),
            2 => (tc.wrapping_sub(1), tr),
            _ => (tc + 1, tr),
        };
        if nc >= TOWER_COLS || nr >= TOWER_ROWS {
            return false;
        }
        matches!(
            tower.tile(nc, nr),
            TileKind::Floor | TileKind::Gap | TileKind::Plinth
        )
    };
    if !eligible(c, r) {
        return None;
    }
    let horizontal = face <= 1;
    let (mut start, mut end) = if horizontal { (c, c) } else { (r, r) };
    while start > 0 {
        let prev = start - 1;
        if (horizontal && eligible(prev, r)) || (!horizontal && eligible(c, prev)) {
            start = prev;
        } else {
            break;
        }
    }
    let limit = if horizontal { TOWER_COLS } else { TOWER_ROWS };
    while end + 1 < limit {
        let next = end + 1;
        if (horizontal && eligible(next, r)) || (!horizontal && eligible(c, next)) {
            end = next;
        } else {
            break;
        }
    }
    // Trim 1 tile on each end of runs >= 4 so murals never crowd doorways or corners.
    let (run_start, run_end) = if end - start >= 3 {
        (start + 1, end - 1)
    } else {
        (start, end)
    };
    let coord = if horizontal { c } else { r };
    if coord < run_start || coord > run_end {
        return None;
    }
    let run_len = run_end - run_start + 1;
    // Map `pos` strictly along left-to-right viewer `u` direction so 2×1 panoramas
    // ALWAYS read left-to-right from all 4 wall orientations!
    let pos = match face {
        0 | 3 => coord - run_start,
        _ => run_end - coord,
    };
    // Find owning room theme from the walkable front cell `(fc, fr)`.
    let theme_id = tower
        .rooms
        .iter()
        .take(usize::from(tower.room_count))
        .find(|rm| {
            rm.active
                && fc >= usize::from(rm.x0)
                && fc < usize::from(rm.x0 + rm.w)
                && fr >= usize::from(rm.y0)
                && fr < usize::from(rm.y0 + rm.h)
        })
        .map_or(0, |rm| room_theme(rm.kind));

    let plane = if horizontal { r } else { c } as u32;
    let seed = hash32(
        (u32::from(tower.layout_id) << 16)
            ^ (u32::from(tower.floor) << 8)
            ^ (u32::from(tower.lap) << 4)
            ^ u32::from(face)
            ^ plane.wrapping_mul(131)
            ^ (run_start as u32).wrapping_mul(37),
    );
    let slot = resolve_run_slot(seed, theme_id, run_len, pos)?;
    Some(&atlas()[slot as usize])
}

/// Resolve the vertical taped poster + yellow-black safety bumper on a
/// `TileKind::Pillar` face (~75% taped Meme/Hazard poster, ~25% clean bumper).
pub(crate) fn tower_pillar_decal(
    tower: &TowerState,
    c: usize,
    r: usize,
    face: u8,
) -> Option<&'static MuralDecal> {
    if tower.tile(c, r) != TileKind::Pillar {
        return None;
    }
    let h = hash32(
        (c as u32).wrapping_mul(73)
            ^ (r as u32).wrapping_mul(151)
            ^ u32::from(face).wrapping_mul(29)
            ^ u32::from(tower.floor).wrapping_mul(19)
            ^ u32::from(tower.layout_id).wrapping_mul(41),
    );
    let pool = [
        Slot::PillarFrogLaugh,
        Slot::PillarFrogStare,
        Slot::PillarKunChick,
        Slot::PillarTieShanKao,
        Slot::PillarFine,
        Slot::PillarMalou,
        Slot::PillarDoge,
        Slot::PillarHazard,
        Slot::PillarPlain,
        Slot::PillarPlain,
        Slot::PillarPlain,
    ];
    let slot = pool[(h as usize) % pool.len()];
    Some(&atlas()[slot as usize])
}

/// Resolve the mural decal for one `80u` Classic 20-Wave perimeter wall bay.
/// `act`: `0..=3` (Waves 1–5, 6–10, 11–15, 16–20), `side`: `0=North(z=h)`,
/// `1=South(z=0)`, `2=West(x=0)`, `3=East(x=w)`, `pos` goes left-to-right along `u`.
pub(crate) fn classic_wall_decal(
    wave: u32,
    side: u8,
    bay_count: usize,
    pos: usize,
) -> Option<&'static MuralDecal> {
    if bay_count < 4 || pos == 0 || pos + 1 >= bay_count {
        return None;
    }
    let act = ((wave.saturating_sub(1)) / 5).min(3) as u8;
    let theme_id = match act {
        0 => 0,
        1 => 1,
        2 => 3,
        _ => 2,
    };
    let seed = hash32(
        0xC1A5_51C0u32 ^ u32::from(act).wrapping_mul(977) ^ u32::from(side).wrapping_mul(313),
    );
    let slot = resolve_run_slot(seed, theme_id, bay_count - 2, pos - 1)?;
    Some(&atlas()[slot as usize])
}
