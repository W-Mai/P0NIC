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

/// Indigo and rose keep normal and high-risk contracts distinct from
/// gold keyboard focus and red failure feedback.
pub const ROUTE_SPRINT: ColorToken = ColorToken::custom("potato.route-sprint");
pub const ROUTE_GAMBLE: ColorToken = ColorToken::custom("potato.route-gamble");
pub const ROUTE_TWINS: ColorToken = ColorToken::custom("potato.route-twins");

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
/// Fill of the blue Slack Shield meter.
pub const METER_SHIELD: ColorToken = ColorToken::custom("potato.meter-shield");
/// Fill of the Tech Debt heat meter.
pub const METER_DEBT: ColorToken = ColorToken::custom("potato.meter-debt");
/// Fill of the experience meter.
pub const METER_XP: ColorToken = ColorToken::custom("potato.meter-xp");
/// Fill of the boss meter.
pub const METER_BOSS: ColorToken = ColorToken::custom("potato.meter-boss");
/// Fill of a weapon slot's recharge meter.
pub const METER_CHARGE: ColorToken = ColorToken::custom("potato.meter-charge");

/// Semi-transparent scrim behind modal overlays: dark enough that nothing
/// behind an overlay reads through it.
pub const SCRIM: Color = Color::rgba(6, 5, 14, 224);
/// Drop copy of display text, painted behind it for depth.
pub const INK_SHADOW: Color = Color::rgba(6, 5, 12, 168);

/// Spacing scale. Menus and the HUD only use these gaps and paddings.
pub const GAP_XS: i32 = 4;
pub const GAP_SM: i32 = 8;
pub const GAP_MD: i32 = 12;
pub const GAP_LG: i32 = 16;
pub const GAP_XL: i32 = 24;

/// Pixel-arcade corner radii: zero smooth anti-aliased curves; `Surface` draws
/// crisp integer pixel-stepped chamfers directly.
pub const RADIUS_CHIP: i32 = 0;
pub const RADIUS_CONTROL: i32 = 0;
pub const RADIUS_CARD: i32 = 0;
pub const RADIUS_PANEL: i32 = 0;
pub const RADIUS_HERO: i32 = 0;

/// Type scale. No screen uses a size outside this set.
pub const TEXT_CAPTION: u16 = 12;
pub const TEXT_BODY: u16 = 16;
pub const TEXT_TITLE: u16 = 16;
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
        // Deep obsidian-indigo dark arcade palette with distinct 5-step elevation.
        (ColorToken::Surface, rgb(15, 13, 28)),
        (ColorToken::OnSurface, rgb(246, 242, 232)),
        (ColorToken::SurfaceVariant, rgb(26, 23, 46)),
        (ColorToken::OnSurfaceVariant, rgb(168, 162, 204)),
        (ColorToken::Outline, rgb(92, 86, 144)),
        (ColorToken::Primary, rgb(248, 190, 62)),
        (ColorToken::OnPrimary, rgb(32, 20, 6)),
        (ColorToken::Secondary, rgb(104, 218, 138)),
        (ColorToken::OnSecondary, rgb(10, 28, 16)),
        (ColorToken::Tertiary, rgb(98, 178, 255)),
        (ColorToken::OnTertiary, rgb(10, 18, 38)),
        (ColorToken::Success, rgb(104, 218, 138)),
        (ColorToken::Error, rgb(242, 88, 78)),
        (ColorToken::Shadow, rgb(6, 5, 14)),
        (TIER[0], rgb(174, 172, 202)),
        (TIER[1], rgb(96, 178, 255)),
        (TIER[2], rgb(204, 128, 255)),
        (TIER[3], rgb(255, 152, 64)),
        (COIN, rgb(255, 210, 88)),
        (ROUTE_SPRINT, rgb(164, 162, 255)),
        (ROUTE_GAMBLE, rgb(255, 134, 213)),
        (ROUTE_TWINS, rgb(255, 118, 124)),
        (CARD, rgb(41, 36, 68)),
        (CARD_SELECTED, rgb(76, 56, 24)),
        (CARD_MUTED, rgb(22, 20, 38)),
        (EDGE, rgb(116, 108, 172)),
        (EDGE_SOFT, rgb(66, 60, 108)),
        (KEYCAP, rgb(52, 46, 86)),
        (KEYCAP_INK, rgb(236, 232, 252)),
        (PRIMARY_EDGE, rgb(166, 106, 20)),
        (PLATE, Color::rgba(15, 13, 30, 224)),
        (TRACK, rgb(10, 9, 20)),
        (METER_HP, rgb(98, 222, 136)),
        (METER_SHIELD, rgb(78, 206, 255)),
        (METER_DEBT, rgb(236, 72, 128)),
        (METER_XP, rgb(96, 178, 255)),
        (METER_BOSS, rgb(242, 86, 78)),
        (METER_CHARGE, rgb(236, 232, 252)),
    ])
}

/// Low-health vignette band along the screen edge, and the hit-direction
/// marker that sits on it. Both breathe with the game clock.
pub const VIGNETTE: Color = Color::rgba(226, 92, 80, 76);
pub const HIT_MARK: Color = Color::rgba(240, 110, 96, 235);

/// Halo behind a card's model, per rarity tier (index `tier - 1`): crisp jewel
/// tones so each 3D voxel relic gleams inside its display bay.
pub const RARITY_GLOW: [Color; 4] = [
    Color::rgba(168, 178, 210, 68),
    Color::rgba(92, 174, 255, 82),
    Color::rgba(202, 126, 255, 90),
    Color::rgba(255, 162, 64, 102),
];
/// The off-screen boss arrow: the boss meter's red, near opaque so it reads
/// over the battlefield.
pub const BOSS_ARROW: Color = Color::rgba(226, 92, 80, 235);
