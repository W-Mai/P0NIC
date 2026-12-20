//! Shared palette slots and the two lighting banks.
//!
//! Every model indexes the same sixteen slots, so a slot means the same
//! material across the whole cast: slot 0 is always the body, slot 7 always
//! the eye white. A model's table is filled from its `Palette` plus a few fixed
//! neutrals, and both banks are derived from that single table.

use crate::data::Palette;

/// Base material slots authored by every sculpt (`0..16`).
pub(super) const BASE_SLOTS: usize = 16;
/// Bank offset for cool sky-shaded flanks & crevices (`16..32`).
pub(super) const SHADE_OFFSET: u8 = BASE_SLOTS as u8;
/// Bank offset for deep hue-carrying pixel silhouette rims & contact AO (`32..48`).
pub(super) const RIM_OFFSET: u8 = (BASE_SLOTS * 2) as u8;

/// Total palette slots per baked model (`48 <= 64` stage cap, and well inside
/// the 127-entry narrow mask path of `mirui-sprite-stack`).
///
/// Layout:
/// - `0..16`: warm key-lit materials (roofs, front-left faces, self-lit accents)
/// - `16..32`: cool indigo-shifted sky shadows across every material
/// - `32..48`: deep hue-carrying pixel silhouette rims, overhangs & ground AO
pub(super) const SLOTS: usize = BASE_SLOTS * 3;

pub(super) const BODY: u8 = 0;
pub(super) const BODY_HI: u8 = 1;
pub(super) const BODY_LO: u8 = 2;
pub(super) const TRIM: u8 = 3;
pub(super) const TRIM_HI: u8 = 4;
pub(super) const ACCENT: u8 = 5;
pub(super) const ACCENT_HI: u8 = 6;
pub(super) const EYE: u8 = 7;
pub(super) const PUPIL: u8 = 8;
pub(super) const INK: u8 = 9;
pub(super) const STEEL: u8 = 10;
pub(super) const STEEL_LO: u8 = 11;
pub(super) const BONE: u8 = 12;
pub(super) const GLOW: u8 = 13;
pub(super) const EMBER: u8 = 14;
pub(super) const GOLD: u8 = 15;

/// A shared lacquer, gold trim and warm metal highlights. Rebuild both
/// shadow banks from the materials so the silhouette stays dark on a hit.
const fn elite(flash: bool) -> [[u8; 4]; SLOTS] {
    let colors = slots(Palette::new([171, 81, 247], [248, 160, 38], [255, 222, 88]));
    let mut base = [[0; 4]; BASE_SLOTS];
    let mut i = 0;
    while i < BASE_SLOTS {
        let [r, g, b, _] = match i as u8 {
            STEEL => rgba([255, 198, 76]),
            STEEL_LO => rgba([78, 43, 121]),
            BONE => rgba([255, 224, 156]),
            _ => colors[i],
        };
        base[i] = if flash && i != INK as usize && i != PUPIL as usize {
            rgba(lighten([r, g, b], 148))
        } else {
            rgba([r, g, b])
        };
        i += 1;
    }
    expand_slots(base)
}

pub(crate) static ELITE_COLORS: [[[u8; 4]; SLOTS]; 2] = [elite(false), elite(true)];

const EYE_WHITE: [u8; 3] = [254, 252, 244];
const PUPIL_INK: [u8; 3] = [20, 16, 28];
const MOUTH_INK: [u8; 3] = [34, 28, 44];
const STEEL_LIGHT: [u8; 3] = [216, 228, 248];
const STEEL_DARK: [u8; 3] = [46, 56, 86];
const BONE_CREAM: [u8; 3] = [246, 236, 206];
const GOLD_LEAF: [u8; 3] = [255, 214, 72];
const HOT: [u8; 3] = [255, 134, 42];
/// Warm sunlit key-light target for hue-shifted pixel-art highlights.
const SUN_WARM: [u8; 3] = [255, 248, 212];
/// Cool deep indigo-obsidian target for rich pixel-art shadow crevices.
const SHADOW_COOL: [u8; 3] = [14, 10, 36];

/// `k` is the share of `b` in 256ths.
const fn mix8(a: u8, b: u8, k: i32) -> u8 {
    ((a as i32 * (256 - k) + b as i32 * k + 128) / 256) as u8
}

const fn mix3(a: [u8; 3], b: [u8; 3], k: i32) -> [u8; 3] {
    [
        mix8(a[0], b[0], k),
        mix8(a[1], b[1], k),
        mix8(a[2], b[2], k),
    ]
}

/// Hue-shifted highlight: warms toward sunlit cream-gold instead of chalky grey-white.
const fn lighten(c: [u8; 3], k: i32) -> [u8; 3] {
    mix3(c, SUN_WARM, k)
}

/// Hue-shifted shadow: deepens toward cool obsidian-indigo for rich metallic/jewel contrast.
const fn darken(c: [u8; 3], k: i32) -> [u8; 3] {
    mix3(c, SHADOW_COOL, k)
}

const fn rgba(c: [u8; 3]) -> [u8; 4] {
    [c[0], c[1], c[2], 255]
}

const fn pack(c: [u8; 3]) -> u32 {
    u32::from_le_bytes([c[0], c[1], c[2], 255])
}

/// Expands a 16-slot base material palette into the full 48-slot baked
/// three-tier shading table (`0..16` key-lit, `16..32` cool sky-shadow,
/// `32..48` deep hue-carrying pixel silhouette rim).
pub(super) const fn expand_slots(base: [[u8; 4]; BASE_SLOTS]) -> [[u8; 4]; SLOTS] {
    let mut out = [[0, 0, 0, 255]; SLOTS];
    let mut i = 0;
    while i < BASE_SLOTS {
        let [r, g, b, _] = base[i];
        out[i] = [r, g, b, 255];
        // Cool sky-shaded bank (`16..32`): dim red strongest, keep blue deep so
        // every material (skin, steel, gold, cloth, bone) gains crisp 3D volume.
        out[i + BASE_SLOTS] = if self_lit(i) || i == PUPIL as usize || i == INK as usize {
            [r, g, b, 255]
        } else {
            [
                ((r as i32 * 142 + SHADOW_COOL[0] as i32 * 22) / 256) as u8,
                ((g as i32 * 152 + SHADOW_COOL[1] as i32 * 22) / 256) as u8,
                ((b as i32 * 178 + SHADOW_COOL[2] as i32 * 26) / 256) as u8,
                255,
            ]
        };
        // Deep silhouette rim & ground-contact AO bank (`32..48`): carries ~24%
        // of the local material hue inside deep obsidian-indigo so pale models
        // pop crisply off bright floor tiles without harsh muddy black edges.
        out[i + BASE_SLOTS * 2] = if self_lit(i) {
            [r, g, b, 255]
        } else if i == PUPIL as usize || i == INK as usize {
            [
                (r as i32 * 200 / 256) as u8,
                (g as i32 * 200 / 256) as u8,
                (b as i32 * 212 / 256) as u8,
                255,
            ]
        } else {
            [
                ((r as i32 * 60 + SHADOW_COOL[0] as i32 * 168) / 256) as u8,
                ((g as i32 * 62 + SHADOW_COOL[1] as i32 * 168) / 256) as u8,
                ((b as i32 * 78 + SHADOW_COOL[2] as i32 * 174) / 256) as u8,
                255,
            ]
        };
        i += 1;
    }
    out
}

/// Fills the 48-slot table for one look: the three palette colours plus their
/// hue-shifted warm highlights, cool shadows, metallic/neutral materials, and
/// two luminous self-lit slots, automatically expanded into lit/shaded/rim banks.
pub(super) const fn slots(p: Palette) -> [[u8; 4]; SLOTS] {
    let glow = mix3(p.accent, [255, 254, 238], 148);
    let ember = mix3(p.accent, HOT, 136);
    expand_slots([
        rgba(p.primary),
        rgba(lighten(p.primary, 88)),
        rgba(darken(p.primary, 118)),
        rgba(p.secondary),
        rgba(lighten(p.secondary, 88)),
        rgba(p.accent),
        rgba(lighten(p.accent, 118)),
        rgba(EYE_WHITE),
        rgba(PUPIL_INK),
        rgba(MOUTH_INK),
        rgba(STEEL_LIGHT),
        rgba(STEEL_DARK),
        rgba(BONE_CREAM),
        rgba(glow),
        rgba(ember),
        rgba(GOLD_LEAF),
    ])
}

/// Studio palette matching the beloved MilkFrog / Nailong wall murals:
/// sunny butter-yellow body, smooth pale cream oval belly, mint-green eye rims,
/// dark olive-brown hands & webbed feet (`STEEL_LO`), deep maroon laughing
/// mouth (`INK`), coral-pink tongue (`EMBER`), and warm royal gold crown.
pub(super) const fn milk_frog_palette() -> [[u8; 4]; SLOTS] {
    expand_slots([
        rgba([246, 208, 56]),  // BODY: warm butter-yellow pear skin
        rgba([255, 234, 114]), // BODY_HI: sunlit yellow top glow
        rgba([206, 166, 36]),  // BODY_LO: soft warm golden-ochre crown base & shade
        rgba([238, 222, 192]), // TRIM: pale cream oval belly (matches mural #ede2cf)
        rgba([250, 240, 218]), // TRIM_HI: sunlit cream belly highlight
        rgba([86, 204, 100]),  // ACCENT: bright mint-green eye rim (matches mural #4ade80)
        rgba([136, 234, 146]), // ACCENT_HI: mint rim highlight
        rgba([254, 252, 248]), // EYE: gleaming white sclera & upper laughing teeth
        rgba([20, 16, 24]),    // PUPIL: glossy jet-black frog pupils
        rgba([46, 12, 22]),    // INK: deep maroon laughing mouth cavity (matches mural #290710)
        rgba([116, 106, 86]),  // STEEL: warm olive-grey highlight on hands & feet (#6b655a)
        rgba([78, 68, 52]),    // STEEL_LO: dark olive-brown hands & webbed feet (#575248)
        rgba([246, 236, 206]), // BONE: light warm neutral
        rgba([92, 246, 148]),  // GLOW: radiant emerald crown centerpiece jewel
        rgba([238, 108, 134]), // EMBER: bright coral-pink tongue (matches mural #f47292)
        rgba([255, 208, 48]),  // GOLD: gleaming royal crown gold
    ])
}

/// Studio palette for the tall humanoid `KunIdol` (两年半练习生 / 蔡徐坤):
/// obsidian-black stage sweater (`BODY`), tailored cool light-grey trousers (`TRIM`),
/// vibrant NBA orange basketball (`ACCENT`), luminous silver-grey middle-parted
/// curtain hair (`STEEL` / `STEEL_LO`), fair peach idol skin (`BONE`), crisp pure-white
/// Y-suspenders & sneakers (`EYE`), jet-black hair parting & basketball seams (`PUPIL`).
pub(super) const fn kun_idol_palette() -> [[u8; 4]; SLOTS] {
    expand_slots([
        rgba([34, 36, 46]),    // BODY: sleek obsidian-black stage knit sweater
        rgba([62, 66, 82]),    // BODY_HI: black knit shoulder highlight
        rgba([18, 20, 28]),    // BODY_LO: deep black fold shadow
        rgba([144, 148, 160]), // TRIM: tailored light-grey stage trousers
        rgba([182, 186, 198]), // TRIM_HI: trouser highlight
        rgba([246, 132, 34]),  // ACCENT: vibrant orange basketball
        rgba([255, 180, 82]),  // ACCENT_HI: basketball highlight
        rgba([254, 252, 248]), // EYE: pure white Y-suspenders, stage sneakers & sclera
        rgba([18, 16, 26]),    // PUPIL: crisp dark hair parting, eyes, brows & ball seams
        rgba([38, 28, 36]),    // INK: dark brow/mouth accent & hair crevice
        rgba([214, 220, 234]), // STEEL: bright silver-grey middle-parted curtain hair
        rgba([126, 132, 148]), // STEEL_LO: silver-grey hair midtone shadow
        rgba([254, 222, 196]), // BONE: bright fair warm peach idol skin tone
        rgba([234, 244, 255]), // GLOW: bright silver hair sheen & chest chain pendant
        rgba([232, 128, 128]), // EMBER: subtle natural idol lip / warm cheek tint
        rgba([244, 202, 78]),  // GOLD: brass Y-suspender back clasp & belt buckle
    ])
}

/// Self-lit slots keep their colour in the shaded bank so eyes, gems and embers
/// stay vibrant on the dark half of a model.
const fn self_lit(slot: usize) -> bool {
    let base = slot % BASE_SLOTS;
    base == EYE as usize || base == GLOW as usize || base == EMBER as usize
}

/// Lit bank: the slot table itself, packed RGBA.
pub(super) const fn light_bank(pal: [[u8; 4]; SLOTS]) -> [u32; SLOTS] {
    let mut out = [0u32; SLOTS];
    let mut i = 0;
    while i < SLOTS {
        out[i] = u32::from_le_bytes(pal[i]);
        i += 1;
    }
    out
}

/// Shaded bank for orthographic `SampledStyle` portraits: deepens the lit bank
/// (`0..16`) into cool sky shadow while gently stepping already-baked shadow
/// (`16..32`) and rim (`32..48`) slots so portraits keep crisp contrast without
/// crushing to flat black.
pub(super) const fn dark_bank(pal: [[u8; 4]; SLOTS]) -> [u32; SLOTS] {
    let mut out = [0u32; SLOTS];
    let mut i = 0;
    while i < SLOTS {
        let [r, g, b, _] = pal[i];
        out[i] = if self_lit(i) {
            u32::from_le_bytes([r, g, b, 255])
        } else if i < BASE_SLOTS {
            pack([
                (r as i32 * 142 / 256) as u8,
                (g as i32 * 154 / 256) as u8,
                (b as i32 * 182 / 256) as u8,
            ])
        } else if i < BASE_SLOTS * 2 {
            pack([
                (r as i32 * 212 / 256) as u8,
                (g as i32 * 216 / 256) as u8,
                (b as i32 * 228 / 256) as u8,
            ])
        } else {
            pack([
                (r as i32 * 226 / 256) as u8,
                (g as i32 * 228 / 256) as u8,
                (b as i32 * 236 / 256) as u8,
            ])
        };
        i += 1;
    }
    out
}

/// Silhouette outline: a dark tone that still carries the model's own hues.
pub(super) const fn outline_color(pal: [[u8; 4]; SLOTS]) -> u32 {
    let [pr, pg, pb, _] = pal[BODY as usize];
    let [sr, sg, sb, _] = pal[TRIM as usize];
    pack([
        ((pr as i32 * 20 + sr as i32 * 12) / 100) as u8,
        ((pg as i32 * 20 + sg as i32 * 12) / 100) as u8,
        ((pb as i32 * 20 + sb as i32 * 12) / 100) as u8,
    ])
}
