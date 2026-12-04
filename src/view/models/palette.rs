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

const EYE_WHITE: [u8; 3] = [250, 248, 240];
const PUPIL_INK: [u8; 3] = [26, 22, 30];
const MOUTH_INK: [u8; 3] = [44, 36, 48];
const STEEL_LIGHT: [u8; 3] = [178, 186, 198];
const STEEL_DARK: [u8; 3] = [96, 102, 116];
const BONE_CREAM: [u8; 3] = [238, 228, 202];
const GOLD_LEAF: [u8; 3] = [250, 204, 72];
const HOT: [u8; 3] = [255, 126, 48];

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

const fn lighten(c: [u8; 3], k: i32) -> [u8; 3] {
    mix3(c, [255, 255, 255], k)
}

const fn darken(c: [u8; 3], k: i32) -> [u8; 3] {
    mix3(c, [0, 0, 0], k)
}

const fn rgba(c: [u8; 3]) -> [u8; 4] {
    [c[0], c[1], c[2], 255]
}

const fn pack(c: [u8; 3]) -> u32 {
    u32::from_le_bytes([c[0], c[1], c[2], 255])
}

/// Fills the slot table for one look: the three palette colours plus their
/// lighter and darker tones, the fixed neutrals, and two self-lit slots derived
/// from the accent colour.
pub(super) const fn slots(p: Palette) -> [[u8; 4]; SLOTS] {
    let glow = lighten(p.accent, 140);
    let ember = mix3(p.accent, HOT, 128);
    [
        rgba(p.primary),
        rgba(lighten(p.primary, 56)),
        rgba(darken(p.primary, 60)),
        rgba(p.secondary),
        rgba(lighten(p.secondary, 64)),
        rgba(p.accent),
        rgba(lighten(p.accent, 96)),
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

/// Self-lit slots keep their colour in the shaded bank so eyes and embers stay
/// readable on the dark half of a model.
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

/// Shaded bank: lit x 0.62 with a slight cool shift (red dimmed most, blue
/// least), which reads as sky fill rather than a flat multiply.
pub(super) const fn dark_bank(pal: [[u8; 4]; SLOTS]) -> [u32; SLOTS] {
    let mut out = [0u32; SLOTS];
    let mut i = 0;
    while i < SLOTS {
        let [r, g, b, _] = pal[i];
        out[i] = if self_lit(i) {
            u32::from_le_bytes([r, g, b, 255])
        } else {
            pack([
                (r as i32 * 158 / 256) as u8,
                (g as i32 * 166 / 256) as u8,
                (b as i32 * 178 / 256) as u8,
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
