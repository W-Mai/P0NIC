//! Arena palette and the shared UI scale.
//!
//! Every colour a screen paints resolves through a token declared here, and
//! every size comes from the scale below — no screen writes an RGB literal or
//! an ad-hoc pixel value. `ui::widgets` folds these constants into its `style!`
//! presets through the constructor paths the macro can evaluate at compile
//! time (`Dimension::px`, `Padding::px`, `Fixed::from_int`,
//! `FontSize::pixels`, `ThemedColor::Token`).

use mirui::prelude::{Color, ColorToken, Theme};

/// Tier accents, lowest to highest: grey, blue, purple, amber. Card edges, tier
/// pips and rarity bars; index `tier - 1`.
pub const TIER: [ColorToken; 4] = [
    ColorToken::custom("potato.tier1"),
    ColorToken::custom("potato.tier2"),
    ColorToken::custom("potato.tier3"),
    ColorToken::custom("potato.tier4"),
];

/// Tier accent for a `1..=4` tier, clamped into range.
pub fn tier(tier: u8) -> ColorToken {
    TIER[(tier.max(1) as usize - 1).min(3)]
}

/// Materials and prices. Gold, deliberately distinct from the amber tier-IV
/// accent and from `Primary`, which marks the current selection.
pub const COIN: ColorToken = ColorToken::custom("potato.coin");

/// Resting card fill, one step above `Surface`.
pub const CARD: ColorToken = ColorToken::custom("potato.card");
/// Card fill for the current selection.
pub const CARD_SELECTED: ColorToken = ColorToken::custom("potato.card-selected");
/// Card fill for sold or otherwise inert entries.
pub const CARD_MUTED: ColorToken = ColorToken::custom("potato.card-muted");
/// Resting card edge.
pub const EDGE: ColorToken = ColorToken::custom("potato.edge");
/// Hairline used inside a card (row separators, empty tier pips).
pub const EDGE_SOFT: ColorToken = ColorToken::custom("potato.edge-soft");
/// Key-cap chip fill behind a keyboard hint.
pub const KEYCAP: ColorToken = ColorToken::custom("potato.keycap");
/// Key-cap chip ink.
pub const KEYCAP_INK: ColorToken = ColorToken::custom("potato.keycap-ink");
/// Edge and lip of the gold primary button, and of the key cap that sits on it.
pub const PRIMARY_EDGE: ColorToken = ColorToken::custom("potato.primary-edge");
/// HUD plate: translucent so the battlefield stays readable underneath.
pub const PLATE: ColorToken = ColorToken::custom("potato.plate");
/// Empty part of a meter.
pub const TRACK: ColorToken = ColorToken::custom("potato.track");
/// Fill of the health meter.
pub const METER_HP: ColorToken = ColorToken::custom("potato.meter-hp");
/// Fill of the experience meter.
pub const METER_XP: ColorToken = ColorToken::custom("potato.meter-xp");
/// Fill of the boss meter.
pub const METER_BOSS: ColorToken = ColorToken::custom("potato.meter-boss");
/// Fill of a weapon slot's recharge meter.
pub const METER_CHARGE: ColorToken = ColorToken::custom("potato.meter-charge");

/// Semi-transparent scrim behind modal overlays: dark enough that nothing
/// behind an overlay reads through it.
pub const SCRIM: Color = Color::rgba(8, 6, 16, 236);
/// Drop copy of display text, painted behind it for depth.
pub const INK_SHADOW: Color = Color::rgba(8, 6, 12, 140);

/// Spacing scale. Menus and the HUD only use these gaps and paddings.
pub const GAP_XS: i32 = 4;
pub const GAP_SM: i32 = 8;
pub const GAP_MD: i32 = 12;
pub const GAP_LG: i32 = 16;
pub const GAP_XL: i32 = 24;

/// Corner radii: chips, controls, cards, panels, the title hero.
pub const RADIUS_CHIP: i32 = 4;
pub const RADIUS_CONTROL: i32 = 8;
pub const RADIUS_CARD: i32 = 10;
pub const RADIUS_PANEL: i32 = 14;
pub const RADIUS_HERO: i32 = 18;

/// Type scale. No screen uses a size outside this set.
pub const TEXT_CAPTION: u16 = 12;
pub const TEXT_BODY: u16 = 16;
pub const TEXT_TITLE: u16 = 18;
pub const TEXT_HEADLINE: u16 = 24;
/// The title logo, the only size above the screen-title scale.
pub const TEXT_DISPLAY: u16 = 48;

/// Control heights.
pub const CONTROL_H: i32 = 36;
pub const CONTROL_H_COMPACT: i32 = 28;
pub const CONTROL_H_QUIET: i32 = 24;

/// Meter geometry.
pub const METER_H: i32 = 8;
pub const METER_H_THIN: i32 = 4;

pub fn arena() -> Theme {
    let rgb = Color::rgb;
    Theme::dark().with_many([
        (ColorToken::Surface, rgb(28, 23, 48)),
        (ColorToken::OnSurface, rgb(244, 238, 226)),
        (ColorToken::SurfaceVariant, rgb(46, 39, 76)),
        (ColorToken::OnSurfaceVariant, rgb(178, 170, 208)),
        (ColorToken::Outline, rgb(100, 90, 156)),
        (ColorToken::Primary, rgb(246, 186, 66)),
        (ColorToken::OnPrimary, rgb(38, 26, 10)),
        (ColorToken::Secondary, rgb(126, 214, 140)),
        (ColorToken::OnSecondary, rgb(12, 32, 18)),
        (ColorToken::Tertiary, rgb(124, 168, 250)),
        (ColorToken::OnTertiary, rgb(12, 20, 40)),
        (ColorToken::Success, rgb(126, 214, 140)),
        (ColorToken::Error, rgb(236, 98, 86)),
        (ColorToken::Shadow, rgb(8, 6, 16)),
        (TIER[0], rgb(172, 166, 194)),
        (TIER[1], rgb(124, 168, 250)),
        (TIER[2], rgb(198, 138, 246)),
        (TIER[3], rgb(246, 146, 76)),
        (COIN, rgb(250, 204, 92)),
        (CARD, rgb(46, 39, 78)),
        (CARD_SELECTED, rgb(86, 66, 30)),
        (CARD_MUTED, rgb(34, 29, 58)),
        (EDGE, rgb(108, 97, 166)),
        (EDGE_SOFT, rgb(72, 63, 116)),
        (KEYCAP, rgb(66, 57, 108)),
        (KEYCAP_INK, rgb(228, 222, 246)),
        (PRIMARY_EDGE, rgb(156, 104, 24)),
        (PLATE, Color::rgba(20, 16, 38, 216)),
        (TRACK, rgb(12, 10, 24)),
        (METER_HP, rgb(126, 214, 140)),
        (METER_XP, rgb(124, 168, 250)),
        (METER_BOSS, rgb(236, 98, 86)),
        (METER_CHARGE, rgb(228, 222, 246)),
    ])
}

/// Low-health vignette band along the screen edge, and the hit-direction
/// marker that sits on it. Both breathe with the game clock.
pub const VIGNETTE: Color = Color::rgba(226, 92, 80, 76);
pub const HIT_MARK: Color = Color::rgba(240, 110, 96, 235);

/// Halo behind a card's model, per rarity tier (index `tier - 1`): the tier
/// accent at a quarter opacity, so the model sits in its own colour.
pub const RARITY_GLOW: [Color; 4] = [
    Color::rgba(168, 160, 150, 70),
    Color::rgba(122, 162, 247, 78),
    Color::rgba(192, 132, 240, 86),
    Color::rgba(240, 140, 70, 94),
];
/// The off-screen boss arrow: the boss meter's red, near opaque so it reads
/// over the battlefield.
pub const BOSS_ARROW: Color = Color::rgba(226, 92, 80, 235);
