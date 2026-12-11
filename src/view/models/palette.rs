//! Shared palette slots and the two lighting banks.
//!
//! Every model indexes the same sixteen slots, so a slot means the same
//! material across the whole cast: slot 0 is always the body, slot 7 always
//! the eye white. A model's table is filled from its `Palette` plus a few fixed
//! neutrals, and both banks are derived from that single table.

use crate::data::Palette;

/// Palette slots per model. Well inside the 127-entry narrow path of the
/// sampled renderer, which packs the lighting bank into the mask tag.
pub(super) const SLOTS: usize = 16;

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

/// Fills the slot table for one look: the three palette colours plus their
/// hue-shifted warm highlights and cool shadows, metallic/neutral materials,
/// and two luminous self-lit slots derived from the accent colour.
pub(super) const fn slots(p: Palette) -> [[u8; 4]; SLOTS] {
    let glow = mix3(p.accent, [255, 254, 238], 148);
    let ember = mix3(p.accent, HOT, 136);
    [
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
    ]
}

/// Self-lit slots keep their colour in the shaded bank so eyes, gems and embers
/// stay vibrant on the dark half of a model.
const fn self_lit(slot: usize) -> bool {
    slot == EYE as usize || slot == GLOW as usize || slot == EMBER as usize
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

/// Shaded bank: punchier cool-shifted sky shadow (red dimmed most, blue kept
/// deeper and richer) so 3D faces separate sharply like crafted pixel-art metal & stone.
pub(super) const fn dark_bank(pal: [[u8; 4]; SLOTS]) -> [u32; SLOTS] {
    let mut out = [0u32; SLOTS];
    let mut i = 0;
    while i < SLOTS {
        let [r, g, b, _] = pal[i];
        out[i] = if self_lit(i) {
            u32::from_le_bytes([r, g, b, 255])
        } else {
            pack([
                (r as i32 * 142 / 256) as u8,
                (g as i32 * 154 / 256) as u8,
                (b as i32 * 182 / 256) as u8,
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
