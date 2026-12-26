//! Shared UI vocabulary: the page / panel / card / HUD presets every screen is
//! built from, the small leaf widgets they repeat (key caps, tier pips, palette
//! swatches, key hints) and the bilingual label resolution for upgrade choices
//! and shop offers.
//!
//! Screens compose these instead of hand-rolling boxes, so a card looks the
//! same on character select, weapon select, level-up and the shop. Every preset
//! is `const` and folds its geometry from [`crate::theme`], so adopting one
//! costs no allocation and no per-frame work.
//!
//! Three rules keep the system consistent:
//!
//! * colour and size come from [`crate::theme`] only — the macro can fold a
//!   constant when it is wrapped in the constructor path it recognises
//!   (`Dimension::px`, `Padding::px`, `Fixed::from_int`, `FontSize::pixels`,
//!   `ThemedColor::Token`), and a reactive `${ … }` binding passes the bare
//!   token;
//! * a screen marks its page, panel and grid `container: true`, which is what
//!   the responsive `@width` bindings resolve against. Cards size themselves
//!   with [`card_width`] and drop secondary rows with [`is_compact`];
//! * an overlay is a scrim plus a panel with three bands — head, body, foot —
//!   so the primary action and the key hints always sit in the same place.

use mirui::core::i18n::Phrase;
use mirui::core::model::ModelHandle;
use mirui::prelude::*;
use mirui::ui::IgnoreHitTest;
use mirui::ui::widgets::{
    Button, ParagraphStyle, Text, TextAlign, TextOverflow, TextVerticalAlign,
};

use crate::data::{ItemDef, Palette, Stat, WeaponId};
use crate::i18n;
use crate::input::InputMode;
use crate::model::{ChoiceView, Game, OfferView};
use crate::sim::{OfferKind, UpgradeKind};
use crate::theme;
use crate::ui::surface::{Skin, Surface};

/// Semi-transparent scrim behind modal overlays.
pub const DIM: Color = theme::SCRIM;

/// Viewport width below which a screen switches to its compact layout. The
/// headless tests drive the app at 400x225; desktop windows are far wider.
pub const COMPACT_WIDTH: i32 = 560;
/// Viewport height below which a screen also switches to compact layout (e.g.
/// mobile landscape 844×390 where width is wide but vertical room is short).
pub const COMPACT_HEIGHT: i32 = 540;

/// Publish the live logical viewport size so responsive compact checks adapt
/// immediately to mobile portrait <-> landscape rotations.
pub fn publish_viewport_size(width: u16, height: u16) {
    if width != 0 && height != 0 {
        super::safe_area::publish_viewport((width, height));
    }
}

/// `true` while the live viewport is vertically short (landscape phones).
pub fn viewport_is_short() -> bool {
    super::safe_area::current().viewport_height() < COMPACT_HEIGHT
}

/// Gap between cards in a wrapping grid.
pub const GRID_GAP: i32 = theme::GAP_SM;

/// `true` while the nearest container is narrower than [`COMPACT_WIDTH`] or
/// the live viewport is shorter than [`COMPACT_HEIGHT`] (mobile landscape).
pub fn is_compact(width: Fixed) -> bool {
    width < Fixed::from_int(COMPACT_WIDTH) || viewport_is_short()
}

/// `true` while the live viewport is a tall portrait mobile layout
/// (`w < 560 && h >= 480 && h > w`).
pub fn is_portrait() -> bool {
    super::safe_area::current().portrait()
}

/// `compact` on the headless size, `wide` on a desktop viewport.
pub fn pick<T: Copy>(width: Fixed, compact: T, wide: T) -> T {
    if is_compact(width) { compact } else { wide }
}

/// The smallest window, in CSS pixels, the wide layout is used for. Below it
/// the compact layout is scaled up instead.
const WIDE_MIN: (i32, i32) = (960, 720);
/// The compact layout, the one the headless tests drive.
const COMPACT_SIZE: (u16, u16) = (400, 225);

/// The size the game lays out at, in logical pixels, for a window of `width`
/// by `height` CSS pixels at `dpr` device pixels per CSS pixel for hosts
/// opting into integer scaling. The live web host uses DPR-independent sizing.
///
/// Without it the framework lays out at one logical pixel per CSS pixel, so a
/// maximised window shows the interface at the size it has on a small laptop.
/// Here a window gets the largest whole number of device pixels per logical
/// pixel that still leaves the wide layout at least [`WIDE_MIN`] — so the
/// pixel font never lands between two strikes' sizes — and a window too small
/// for that gets the compact layout.
pub fn logical_size_for(width: i32, height: i32, dpr: f32) -> (u16, u16) {
    let dpr = if dpr.is_finite() { dpr.max(1.0) } else { 1.0 };
    if width <= 0 || height <= 0 {
        return COMPACT_SIZE;
    }
    if width < WIDE_MIN.0 || height < WIDE_MIN.1 {
        // Aspect-matched compact viewport: fills modern mobile landscape and
        // portrait screens without 16:9 letterboxing while staying below
        // COMPACT_WIDTH (560) so compact UI geometry never clips vertically.
        let aspect = width as f32 / height as f32;
        let base_aspect = f32::from(COMPACT_SIZE.0) / f32::from(COMPACT_SIZE.1);
        let (lw, lh) = if aspect >= base_aspect {
            let h = f32::from(COMPACT_SIZE.1);
            let w = (h * aspect).min((COMPACT_WIDTH - 8) as f32);
            let h = (w / aspect).max(f32::from(COMPACT_SIZE.1));
            (w, h)
        } else {
            let w = f32::from(COMPACT_SIZE.0);
            let h = (w / aspect).clamp(f32::from(COMPACT_SIZE.1), 960.0);
            (w, h)
        };
        return (
            lw.round().clamp(1.0, 65535.0) as u16,
            lh.round().clamp(1.0, 65535.0) as u16,
        );
    }
    let room = (width as f32 / WIDE_MIN.0 as f32).min(height as f32 / WIDE_MIN.1 as f32);
    let whole = (room * dpr).floor().max(dpr);
    let scale = whole / dpr;
    let logical = |css: i32| (css as f32 / scale).round().clamp(1.0, 65535.0) as u16;
    (logical(width), logical(height))
}

/// Responsive uniform padding.
pub fn pad(width: Fixed, compact: i32, wide: i32) -> Padding {
    Padding::px(pick(width, compact, wide))
}

/// Responsive gap; bind it to `row_gap` and `column_gap`.
pub fn gap(width: Fixed, compact: i32, wide: i32) -> Dimension {
    Dimension::px(pick(width, compact, wide))
}

/// Width of one card in a wrapping grid of `per_row` cards.
pub fn card_width(available: Fixed, per_row: i32) -> Fixed {
    (available - Fixed::from_int(GRID_GAP * (per_row - 1))) / per_row
}

/// Standard control height at the current size.
pub fn control_height(width: Fixed) -> i32 {
    pick(width, theme::CONTROL_H_COMPACT, theme::CONTROL_H)
}

/// Screen title size at the current size.
pub fn title_size(width: Fixed) -> u16 {
    pick(width, theme::TEXT_BODY, theme::TEXT_HEADLINE)
}

/// Line box for a type-scale size. Every label sits centred in its box, so a
/// row of mixed sizes shares one optical centre instead of a ragged baseline.
pub const fn line_box(size: u16) -> i32 {
    match size {
        theme::TEXT_CAPTION => 16,
        theme::TEXT_BODY => 22,
        theme::TEXT_HEADLINE => 32,
        theme::TEXT_DISPLAY => 56,
        _ => size as i32 + 6,
    }
}

/// `tier - 1`, clamped into the four-entry per-tier tables.
pub fn tier_index(tier: u8) -> usize {
    (tier.saturating_sub(1) as usize).min(3)
}

/// One palette slot as a colour.
pub fn rgb(slot: [u8; 3]) -> Color {
    Color::rgb(slot[0], slot[1], slot[2])
}

/// A `0.0..=1.0` meter fraction that never divides by zero.
pub fn ratio(part: i32, whole: i32) -> f32 {
    if whole <= 0 {
        0.0
    } else {
        (part as f32 / whole as f32).clamp(0.0, 1.0)
    }
}

// ---------------------------------------------------------------- containers

/// Full-bleed page behind a menu screen. Mark it `container: true` so the
/// responsive `@width` bindings inside resolve against the page.
pub const PAGE: StylePreset = style! {
    grow: 1,
    width: Dimension::FULL,
    height: Dimension::FULL,
    align: AlignItems::Center,
    justify: JustifyContent::Center,
    gap: Dimension::px(theme::GAP_LG),
    padding: Padding::px(theme::GAP_XL),
    bg_color: ColorToken::Surface,
};

/// Modal panel: the surface an overlay sits on. Compose its three bands with
/// [`PANEL_HEAD`], the content itself, and [`PANEL_FOOT`].
pub const PANEL: StylePreset = style! {
    gap: Dimension::px(theme::GAP_MD),
    padding: Padding::px(theme::GAP_LG),
    align: AlignItems::Center,
    bg_color: ColorToken::Surface,
    border: (ColorToken::Outline, 1),
    border_radius: Fixed::from_int(theme::RADIUS_PANEL),
};

/// Panel title band: the screen's name and its one-line context.
pub const PANEL_HEAD: StylePreset = style! {
    width: Dimension::FULL,
    gap: Dimension::px(theme::GAP_XS),
    align: AlignItems::Center,
    justify: JustifyContent::SpaceBetween,
};

/// Panel footer band: key hints, with the primary action on the right.
pub const PANEL_FOOT: StylePreset = style! {
    width: Dimension::FULL,
    gap: Dimension::px(theme::GAP_MD),
    align: AlignItems::Center,
    justify: JustifyContent::SpaceBetween,
};

/// Card: the unit every selectable entry is built from. Override `bg_color`
/// and `border_color` per card for the selected / inert states.
pub const CARD: StylePreset = style! {
    padding: Padding::px(theme::GAP_SM),
    gap: Dimension::px(theme::GAP_XS),
    align: AlignItems::Stretch,
    bg_color: ThemedColor::Token(theme::CARD),
    border: (ThemedColor::Token(theme::EDGE), 2),
    border_radius: Fixed::from_int(theme::RADIUS_CARD),
};

/// Card body inside a tappable card. Fills the button and owns the padding so
/// every card lines its content up the same way.
pub const CARD_BODY: StylePreset = style! {
    grow: 1,
    width: Dimension::FULL,
    gap: Dimension::px(theme::GAP_XS),
    padding: Padding::px(theme::GAP_SM),
    align: AlignItems::Stretch,
};

/// Header strip inside a card: swatch / pips on the left, key cap on the right.
pub const CARD_HEAD: StylePreset = style! {
    width: Dimension::FULL,
    gap: Dimension::px(theme::GAP_XS),
    align: AlignItems::Center,
    justify: JustifyContent::SpaceBetween,
};

/// Wrapping grid of cards. Mark it `container: true` so each card's
/// `width: @width { card_width(width, n) }` resolves against the grid.
pub const GRID: StylePreset = style! {
    width: Dimension::FULL,
    wrap: FlexWrap::Wrap,
    row_gap: Dimension::px(theme::GAP_SM),
    column_gap: Dimension::px(theme::GAP_SM),
    align: AlignItems::Stretch,
    justify: JustifyContent::Center,
};

/// Detail strip under a grid: the selected entry's full read-out.
pub const DETAIL: StylePreset = style! {
    width: Dimension::FULL,
    gap: Dimension::px(theme::GAP_MD),
    padding: Padding::px(theme::GAP_MD),
    align: AlignItems::Center,
    justify: JustifyContent::SpaceBetween,
    bg_color: ThemedColor::Token(theme::CARD_MUTED),
    border: (ThemedColor::Token(theme::EDGE_SOFT), 1),
    border_radius: Fixed::from_int(theme::RADIUS_CARD),
};

/// Row of action buttons under a panel or page.
pub const ACTIONS: StylePreset = style! {
    gap: Dimension::px(theme::GAP_SM),
    align: AlignItems::Center,
    justify: JustifyContent::Center,
};

/// Inset row inside a panel: section label on the left, entries after it.
pub const SECTION: StylePreset = style! {
    width: Dimension::FULL,
    gap: Dimension::px(theme::GAP_SM),
    align: AlignItems::Center,
};

/// Wrapping row of chips (loadout entries, stat modifiers). Grows into the
/// space a section row leaves rather than claiming the whole row.
pub const CHIPS: StylePreset = style! {
    grow: 1,
    min_width: 0,
    wrap: FlexWrap::Wrap,
    row_gap: Dimension::px(theme::GAP_XS),
    column_gap: Dimension::px(theme::GAP_XS),
    align: AlignItems::Center,
};

/// One chip: a small pill that carries a label and, optionally, an action.
pub const CHIP: StylePreset = style! {
    height: Dimension::px(22),
    padding: (Dimension::px(theme::GAP_SM), Dimension::px(0)),
    gap: Dimension::px(theme::GAP_XS),
    border_radius: Fixed::from_int(theme::RADIUS_CHIP),
    align: AlignItems::Center,
    bg_color: ThemedColor::Token(theme::CARD_MUTED),
    border: (ThemedColor::Token(theme::EDGE_SOFT), 1),
};

// ------------------------------------------------------------------- the HUD

/// HUD plate: a translucent bar pinned to a screen edge.
pub const HUD_PLATE: StylePreset = style! {
    gap: Dimension::px(theme::GAP_LG),
    padding: (Dimension::px(theme::GAP_MD), Dimension::px(theme::GAP_SM)),
    align: AlignItems::Center,
    bg_color: ThemedColor::Token(theme::PLATE),
    border_radius: Fixed::from_int(theme::RADIUS_CARD),
};

/// A cluster of related read-outs inside a plate.
pub const HUD_CLUSTER: StylePreset = style! {
    gap: Dimension::px(theme::GAP_SM),
    align: AlignItems::Center,
};

/// A labelled meter: caption above, bar below.
pub const METER: StylePreset = style! {
    gap: Dimension::px(theme::GAP_XS),
    align: AlignItems::Stretch,
};

/// The bar itself. `track_color` and `fill_color` are `PixelBar` component
/// fields rather than style fields, so each meter sets them at the call site.
pub const METER_BAR: StylePreset = style! {
    width: Dimension::FULL,
    height: Dimension::px(theme::METER_H),
    border: (ThemedColor::Token(theme::EDGE_SOFT), 1),
    border_radius: Fixed::from_int(theme::RADIUS_CHIP),
};

/// Weapon slot in the bottom strip.
pub const SLOT: StylePreset = style! {
    width: Dimension::px(88),
    gap: Dimension::px(theme::GAP_XS),
    padding: Padding::px(theme::GAP_XS),
    align: AlignItems::Stretch,
    bg_color: ThemedColor::Token(theme::PLATE),
    border: (ThemedColor::Token(theme::EDGE_SOFT), 1),
    border_radius: Fixed::from_int(theme::RADIUS_CONTROL),
};

// ---------------------------------------------------------------------- text

/// Screen title.
pub const TITLE: StylePreset<Text> = style! {
    font_size: FontSize::pixels(theme::TEXT_HEADLINE),
    text_color: ColorToken::Primary,
    paragraph: ParagraphStyle::new()
        .with_align(TextAlign::Center)
        .with_vertical_align(TextVerticalAlign::Center),
};

/// Secondary line under a title.
pub const SUBTITLE: StylePreset<Text> = style! {
    font_size: FontSize::pixels(theme::TEXT_BODY),
    text_color: ColorToken::OnSurfaceVariant,
    paragraph: ParagraphStyle::new()
        .with_align(TextAlign::Center)
        .with_vertical_align(TextVerticalAlign::Center),
};

/// Single-line label, centred in its line box.
pub const LABEL: StylePreset<Text> = style! {
    font_size: FontSize::pixels(theme::TEXT_BODY),
    text_color: ColorToken::OnSurface,
    paragraph: ParagraphStyle::new()
        .with_align(TextAlign::Center)
        .with_vertical_align(TextVerticalAlign::Center),
};

/// Small dim label, centred in its line box.
pub const CAPTION: StylePreset<Text> = style! {
    font_size: FontSize::pixels(theme::TEXT_CAPTION),
    text_color: ColorToken::OnSurfaceVariant,
    paragraph: ParagraphStyle::new()
        .with_align(TextAlign::Center)
        .with_vertical_align(TextVerticalAlign::Center),
};

/// Small dim label, start aligned: section headings and list rows.
pub const CAPTION_START: StylePreset<Text> = style! {
    font_size: FontSize::pixels(theme::TEXT_CAPTION),
    text_color: ColorToken::OnSurfaceVariant,
    paragraph: ParagraphStyle::new()
        .with_align(TextAlign::Start)
        .with_vertical_align(TextVerticalAlign::Center),
};

/// The figure a tile leads with: value over caption.
/// Uses `TEXT_HEADLINE` (24px = exact 2× integer multiple of the 12px pixel font)
/// so numeric readouts stay razor-sharp with zero 1.5× scanline dropouts.
pub const FIGURE: StylePreset<Text> = style! {
    font_size: FontSize::pixels(theme::TEXT_HEADLINE),
    text_color: ColorToken::Primary,
    paragraph: ParagraphStyle::new()
        .with_align(TextAlign::Center)
        .with_vertical_align(TextVerticalAlign::Center),
};

/// Card name: one line, ellipsised rather than clipped.
pub const CARD_NAME: StylePreset<Text> = style! {
    font_size: FontSize::pixels(theme::TEXT_BODY),
    text_color: ColorToken::OnSurface,
    paragraph: ParagraphStyle::label().with_overflow(TextOverflow::Ellipsis),
};

/// Card name that may wrap to a second line: shop offers carry the longest
/// names in the game.
pub const CARD_NAME_WRAP: StylePreset<Text> = style! {
    font_size: FontSize::pixels(theme::TEXT_BODY),
    text_color: ColorToken::OnSurface,
    paragraph: ParagraphStyle::new()
        .with_align(TextAlign::Center)
        .with_vertical_align(TextVerticalAlign::Center)
        .with_max_lines(2)
        .with_overflow(TextOverflow::Ellipsis),
};

/// Card flavour line: wrapped, capped at two lines.
pub const CARD_NOTE: StylePreset<Text> = style! {
    font_size: FontSize::pixels(theme::TEXT_CAPTION),
    text_color: ColorToken::OnSurfaceVariant,
    paragraph: ParagraphStyle::new()
        .with_align(TextAlign::Center)
        .with_vertical_align(TextVerticalAlign::Center)
        .with_max_lines(2)
        .with_overflow(TextOverflow::Ellipsis),
};

/// Detail / panel note: wrapped, capped at two lines, start aligned.
pub const NOTE: StylePreset<Text> = style! {
    font_size: FontSize::pixels(theme::TEXT_CAPTION),
    text_color: ColorToken::OnSurfaceVariant,
    paragraph: ParagraphStyle::new()
        .with_align(TextAlign::Start)
        .with_vertical_align(TextVerticalAlign::Center)
        .with_max_lines(2)
        .with_overflow(TextOverflow::Ellipsis),
};

/// Stat label inside a card row.
pub const STAT_LABEL: StylePreset<Text> = style! {
    grow: 1,
    font_size: FontSize::pixels(theme::TEXT_CAPTION),
    text_color: ColorToken::OnSurfaceVariant,
    paragraph: ParagraphStyle::label_start(),
};

/// Stat value inside a card row, right aligned.
pub const STAT_VALUE: StylePreset<Text> = style! {
    font_size: FontSize::pixels(theme::TEXT_CAPTION),
    text_color: ColorToken::OnSurface,
    paragraph: ParagraphStyle::label_end(),
};

/// The number a card grants: the one large figure on a choice or offer.
pub const GRANT: StylePreset<Text> = style! {
    font_size: FontSize::pixels(theme::TEXT_HEADLINE),
    text_color: ColorToken::Primary,
    paragraph: ParagraphStyle::label(),
};

/// Price or materials figure.
pub const PRICE: StylePreset<Text> = style! {
    font_size: FontSize::pixels(theme::TEXT_BODY),
    text_color: ThemedColor::Token(theme::COIN),
    paragraph: ParagraphStyle::label(),
};

/// Section label in a panel row.
pub const SECTION_LABEL: StylePreset<Text> = style! {
    shrink: 0,
    font_size: FontSize::pixels(theme::TEXT_CAPTION),
    text_color: ColorToken::OnSurfaceVariant,
    paragraph: ParagraphStyle::label_start(),
};

/// A settings row's label: body size, start aligned, taking the space the
/// row's control leaves.
pub const ROW_LABEL: StylePreset<Text> = style! {
    grow: 1,
    font_size: FontSize::pixels(theme::TEXT_BODY),
    text_color: ColorToken::OnSurface,
    paragraph: ParagraphStyle::label_start(),
};

/// Caption above a HUD meter.
pub const METER_LABEL: StylePreset<Text> = style! {
    font_size: FontSize::pixels(theme::TEXT_CAPTION),
    text_color: ColorToken::OnSurfaceVariant,
    paragraph: ParagraphStyle::label_start(),
};

/// Figure beside a HUD meter.
pub const METER_VALUE: StylePreset<Text> = style! {
    font_size: FontSize::pixels(theme::TEXT_CAPTION),
    text_color: ColorToken::OnSurface,
    paragraph: ParagraphStyle::label_end(),
};

/// The one large read-out on a HUD plate (wave, timer).
pub const HUD_FIGURE: StylePreset<Text> = style! {
    font_size: FontSize::pixels(theme::TEXT_HEADLINE),
    text_color: ColorToken::OnSurface,
    paragraph: ParagraphStyle::label(),
};

/// Label next to a key cap in a footer hint.
pub const HINT_LABEL: StylePreset<Text> = style! {
    font_size: FontSize::pixels(theme::TEXT_CAPTION),
    text_color: ColorToken::OnSurfaceVariant,
    paragraph: ParagraphStyle::label_start(),
};

// ------------------------------------------------------------------ controls

/// Tappable card: a `Button` that fills its grid cell.
pub const CARD_BUTTON: StylePreset<Button> = style! {
    padding: 0,
    border_radius: Fixed::from_int(theme::RADIUS_CARD),
    normal_color: ThemedColor::Token(theme::CARD),
    pressed_color: ColorToken::Outline,
};

// ------------------------------------------------------------- leaf widgets

/// Key-cap ink.
const KEYCAP_TEXT: StylePreset<Text> = style! {
    font_size: FontSize::pixels(theme::TEXT_CAPTION),
    text_color: ThemedColor::Token(theme::KEYCAP_INK),
    paragraph: ParagraphStyle::new()
        .with_align(TextAlign::Center)
        .with_vertical_align(TextVerticalAlign::Center)
        .with_max_lines(1),
};

/// Key-cap ink on a primary button.
const KEYCAP_TEXT_ON_PRIMARY: StylePreset<Text> = style! {
    font_size: FontSize::pixels(theme::TEXT_CAPTION),
    text_color: ColorToken::OnPrimary,
    paragraph: ParagraphStyle::new()
        .with_align(TextAlign::Center)
        .with_vertical_align(TextVerticalAlign::Center)
        .with_max_lines(1),
};

/// One tier pip.
const PIP: StylePreset = style! {
    frame: (Dimension::px(6), Dimension::px(6)),
    border_radius: Fixed::ZERO,
    bg_color: ThemedColor::Token(theme::EDGE_SOFT),
};

/// One palette chip.
const SWATCH: StylePreset = style! {
    frame: (Dimension::px(10), Dimension::px(10)),
    border_radius: Fixed::ZERO,
};

/// Digit key cap for the `1..=4` shortcuts. Cards past the fourth carry no
/// cap: the model only binds digits 1-4.
#[compose]
pub fn digit_cap(digit: u8) -> Entity {
    ui! {
        View (
            visible: ${ digit <= 4 },
            height: Dimension::px(20),
            min_width: Dimension::px(20),
            padding: (Dimension::px(5), Dimension::px(0)),
            align: AlignItems::Center,
            justify: JustifyContent::Center
        ) [
            Surface {
                skin: Skin::Key,
                accent: ColorToken::Primary,
            },
            IgnoreHitTest,
        ] {
            Text (style: KEYCAP_TEXT, text: ${ format_args!("{digit}") }, capacity: 4)
        }
    }
}

/// Named key cap (`Esc`, `Enter`) next to the action it triggers.
#[compose]
pub fn key_cap(label: &'static str) -> Entity {
    ui! {
        View (
            height: Dimension::px(20),
            padding: (Dimension::px(6), Dimension::px(0)),
            align: AlignItems::Center,
            justify: JustifyContent::Center,
            shrink: 0
        ) [
            Surface {
                skin: Skin::Key,
                accent: ColorToken::Primary,
            },
            IgnoreHitTest,
        ] {
            Text (style: KEYCAP_TEXT, text: label, shrink: 0)
        }
    }
}

/// Semantic button prompt that adapts its badge to Keyboard, Gamepad or Touch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PromptKind {
    Confirm,
    Back,
    Pause,
    Camera,
    Stats,
    Reroll,
    Lock,
    Codex,
    Records,
    Achievements,
    Settings,
    Turn,
    Dash,
    Active,
    Macro,
    Aim,
    Map,
    Interact1,
    Interact2,
    Interact3,
    Tainted,
    TabPrev,
    TabNext,
}

pub const PROMPT_CONFIRM: PromptKind = PromptKind::Confirm;
pub const PROMPT_BACK: PromptKind = PromptKind::Back;
pub const PROMPT_PAUSE: PromptKind = PromptKind::Pause;
pub const PROMPT_CAMERA: PromptKind = PromptKind::Camera;
pub const PROMPT_STATS: PromptKind = PromptKind::Stats;
pub const PROMPT_REROLL: PromptKind = PromptKind::Reroll;
pub const PROMPT_CODEX: PromptKind = PromptKind::Codex;
pub const PROMPT_RECORDS: PromptKind = PromptKind::Records;
pub const PROMPT_ACHIEVEMENTS: PromptKind = PromptKind::Achievements;
pub const PROMPT_SETTINGS: PromptKind = PromptKind::Settings;
pub const PROMPT_DASH: PromptKind = PromptKind::Dash;
pub const PROMPT_ACTIVE: PromptKind = PromptKind::Active;
pub const PROMPT_MACRO: PromptKind = PromptKind::Macro;
pub const PROMPT_AIM: PromptKind = PromptKind::Aim;
pub const PROMPT_MAP: PromptKind = PromptKind::Map;
pub const PROMPT_TAINTED: PromptKind = PromptKind::Tainted;
pub const PROMPT_TAB_PREV: PromptKind = PromptKind::TabPrev;
pub const PROMPT_TAB_NEXT: PromptKind = PromptKind::TabNext;

/// Short ASCII badge text for the current input mode and active combat keybinds
/// (empty when hidden on Touch).
pub fn prompt_text_for(mode: InputMode, kind: PromptKind, keybinds: &[u8; 16]) -> String {
    use crate::settings::{CombatAction, action_key_label};
    match mode {
        InputMode::Touch => String::new(),
        InputMode::Keyboard => match kind {
            PromptKind::Confirm => "Enter".to_string(),
            PromptKind::Back => "Esc".to_string(),
            PromptKind::Pause => "Esc".to_string(),
            PromptKind::Camera => action_key_label(keybinds, CombatAction::Camera).to_string(),
            PromptKind::Stats => "Tab".to_string(),
            PromptKind::Reroll => "R".to_string(),
            PromptKind::Lock => "L".to_string(),
            PromptKind::Codex => "C".to_string(),
            PromptKind::Records => "R".to_string(),
            PromptKind::Achievements => "A".to_string(),
            PromptKind::Settings => "S".to_string(),
            PromptKind::Turn => format!(
                "{} / {}",
                action_key_label(keybinds, CombatAction::TurnLeft),
                action_key_label(keybinds, CombatAction::TurnRight)
            ),
            PromptKind::Dash => action_key_label(keybinds, CombatAction::Dash).to_string(),
            PromptKind::Active => action_key_label(keybinds, CombatAction::Active).to_string(),
            PromptKind::Macro => action_key_label(keybinds, CombatAction::Macro).to_string(),
            PromptKind::Aim => action_key_label(keybinds, CombatAction::Aim).to_string(),
            PromptKind::Map => action_key_label(keybinds, CombatAction::Map).to_string(),
            PromptKind::Interact1 => {
                action_key_label(keybinds, CombatAction::Interact1).to_string()
            }
            PromptKind::Interact2 => {
                action_key_label(keybinds, CombatAction::Interact2).to_string()
            }
            PromptKind::Interact3 => "B".to_string(),
            PromptKind::Tainted => "T".to_string(),
            PromptKind::TabPrev => "Q".to_string(),
            PromptKind::TabNext => "E".to_string(),
        },
        InputMode::Gamepad => match kind {
            PromptKind::Confirm => "A",
            PromptKind::Back => "B",
            PromptKind::Pause => "Start",
            PromptKind::Camera => "Y",
            PromptKind::Stats => "View",
            PromptKind::Reroll => "X",
            PromptKind::Lock => "Y",
            PromptKind::Codex => "A",
            PromptKind::Records => "X",
            PromptKind::Achievements => "Y",
            PromptKind::Settings => "Start",
            PromptKind::Turn => "RS",
            PromptKind::Dash => "RT",
            PromptKind::Active => "LB",
            PromptKind::Macro => "RB",
            PromptKind::Aim => "R3",
            PromptKind::Map => "LT",
            PromptKind::Interact1 => "A",
            PromptKind::Interact2 => "X",
            PromptKind::Interact3 => "B",
            PromptKind::Tainted => "Y",
            PromptKind::TabPrev => "LB",
            PromptKind::TabNext => "RB",
        }
        .to_string(),
    }
}

/// Short ASCII badge text for the current input mode using live runtime keybinds.
pub fn prompt_text(mode: InputMode, kind: PromptKind) -> String {
    prompt_text_for(mode, kind, &crate::settings::keybinds())
}

/// Reactive input badge that automatically switches between Keyboard and
/// Gamepad legends, and hides itself in Touch mode.
#[compose]
pub fn prompt_cap(game: model!(Game), kind: PromptKind) -> Entity {
    ui! {
        View (
            visible: ${ game.input_mode() != InputMode::Touch },
            height: Dimension::px(20),
            min_width: Dimension::px(22),
            padding: (Dimension::px(6), Dimension::px(0)),
            align: AlignItems::Center,
            justify: JustifyContent::Center,
            shrink: 0
        ) [
            Surface {
                skin: Skin::Key,
                accent: ColorToken::Primary,
            },
            IgnoreHitTest,
        ] {
            Text (
                style: KEYCAP_TEXT,
                text: ${ prompt_text_for(game.input_mode(), kind, &game.read(|g| g.save.clone()).keybinds()) },
                capacity: 16,
                shrink: 0
            )
        }
    }
}

/// Reactive input badge sitting on a gold primary button.
#[compose]
pub fn prompt_cap_on_primary(game: model!(Game), kind: PromptKind) -> Entity {
    ui! {
        View (
            visible: ${ game.input_mode() != InputMode::Touch },
            height: Dimension::px(20),
            min_width: Dimension::px(22),
            padding: (Dimension::px(6), Dimension::px(0)),
            align: AlignItems::Center,
            justify: JustifyContent::Center,
            shrink: 0
        ) [
            Surface {
                skin: Skin::KeyOnPrimary,
                accent: ColorToken::Primary,
            },
            IgnoreHitTest,
        ] {
            Text (
                style: KEYCAP_TEXT_ON_PRIMARY,
                text: ${ prompt_text_for(game.input_mode(), kind, &game.read(|g| g.save.clone()).keybinds()) },
                capacity: 16,
                shrink: 0
            )
        }
    }
}

/// Key cap that sits inside a primary button.
#[compose]
pub fn key_cap_on_primary(label: &'static str) -> Entity {
    ui! {
        View (
            height: Dimension::px(20),
            padding: (Dimension::px(6), Dimension::px(0)),
            align: AlignItems::Center,
            justify: JustifyContent::Center,
            shrink: 0
        ) [
            Surface {
                skin: Skin::KeyOnPrimary,
                accent: ColorToken::Primary,
            },
            IgnoreHitTest,
        ] {
            Text (style: KEYCAP_TEXT_ON_PRIMARY, text: label, shrink: 0)
        }
    }
}

/// One footer hint: a key cap and the action it triggers.
#[compose]
pub fn key_hint(key: &'static str, label: prop!(Phrase)) -> Entity {
    ui! {
        Row (gap: theme::GAP_XS, align: AlignItems::Center) [
            IgnoreHitTest,
        ] {
            key_cap (key)
            Text (style: HINT_LABEL, text: ${ label })
        }
    }
}

/// A footer hint for the `1..=4` group: the four caps and one label.
#[compose]
pub fn digit_hint(label: prop!(Phrase)) -> Entity {
    ui! {
        Row (gap: theme::GAP_XS, align: AlignItems::Center) [
            IgnoreHitTest,
        ] {
            digit_cap (1)
            digit_cap (2)
            digit_cap (3)
            digit_cap (4)
            Text (style: HINT_LABEL, text: ${ label })
        }
    }
}

/// Four tier pips, `tier` of them filled in that tier's accent. Pass
/// `${ … }` when the tier follows the model.
#[compose]
pub fn tier_pips(tier: prop!(u8)) -> Entity {
    ui! {
        Row (gap: 2, align: AlignItems::Center) [
            IgnoreHitTest,
        ] {
            walk ${ 0..4u8 } with pip by pip {
                View (
                    style: PIP,
                    bg_color: ${ if pip < tier.get() { theme::tier(tier.get()) } else { theme::EDGE_SOFT } }
                )
            }
        }
    }
}

/// Palette swatch: the three colours a voxel model is tinted with. Pass
/// `${ … }` when the palette follows a selection.
#[compose]
pub fn swatch(palette: prop!(Palette)) -> Entity {
    ui! {
        Row (gap: 2, align: AlignItems::Center) [
            IgnoreHitTest,
        ] {
            View (style: SWATCH, bg_color: ${ rgb(palette.get().primary) })
            View (style: SWATCH, bg_color: ${ rgb(palette.get().secondary) })
            View (style: SWATCH, bg_color: ${ rgb(palette.get().accent) })
        }
    }
}

// --------------------------------------------------------------- label logic

pub fn choice_phrase(choice: ChoiceView) -> Phrase {
    match choice.kind {
        UpgradeKind::Stat(stat) => i18n::phrase(stat.meta().name),
        UpgradeKind::Weapon(id, _) => i18n::phrase(id.def().name),
        UpgradeKind::Middleware(id, _) => i18n::phrase(id.def().name),
    }
}

pub fn offer_phrase(offer: OfferView) -> Phrase {
    match offer.kind {
        OfferKind::Weapon(id, _) => i18n::phrase(id.def().name),
        OfferKind::Item(id, _) => i18n::phrase(id.def().name),
        OfferKind::Middleware(id, _) => i18n::phrase(id.def().name),
        OfferKind::ActiveArtifact(id) => i18n::phrase(id.def().name),
    }
}

/// Flavour line for an upgrade choice: the stat's or the weapon's own copy.
pub fn choice_note(choice: ChoiceView) -> Phrase {
    match choice.kind {
        UpgradeKind::Stat(stat) => i18n::phrase(stat.meta().desc),
        UpgradeKind::Weapon(id, _) => i18n::phrase(id.def().desc),
        UpgradeKind::Middleware(id, _) => i18n::phrase(id.def().desc),
    }
}

/// Flavour line for a shop offer.
pub fn offer_note(offer: OfferView) -> Phrase {
    match offer.kind {
        OfferKind::Weapon(id, _) => i18n::phrase(id.def().desc),
        OfferKind::Item(id, _) => i18n::phrase(id.def().desc),
        OfferKind::Middleware(id, _) => i18n::phrase(id.def().desc),
        OfferKind::ActiveArtifact(id) => i18n::phrase(id.def().desc),
    }
}

/// Tier a shop offer sells at.
pub fn offer_tier(offer: OfferView) -> u8 {
    match offer.kind {
        OfferKind::Weapon(_, tier) | OfferKind::Item(_, tier) | OfferKind::Middleware(_, tier) => {
            tier
        }
        OfferKind::ActiveArtifact(_) => 3,
    }
}

/// Damage of a weapon at a tier, rounded for display.
pub fn weapon_damage(id: WeaponId, tier: u8) -> i32 {
    crate::model::fixed(id.def().damage[tier_index(tier)]).to_int()
}

/// Reach of a weapon, rounded for display.
pub fn weapon_range(id: WeaponId) -> i32 {
    crate::model::fixed(id.def().range).to_int()
}

/// Format live effective weapon inspect stats (`dmg × pellets | rate/s | est DPS | Melee/Ranged`).
pub fn format_weapon_inspect(
    stats: crate::sim::WeaponInspectStats,
    lang: crate::i18n::Lang,
) -> String {
    let kind_tag = if stats.is_melee {
        i18n::WEAPON_MELEE_TAG.pick(lang.locale())
    } else {
        i18n::WEAPON_RANGED_TAG.pick(lang.locale())
    };
    let rate_whole = stats.shots_per_sec_tenths / 10;
    let rate_frac = stats.shots_per_sec_tenths % 10;
    match lang {
        crate::i18n::Lang::Zh => {
            if stats.pellets > 1 {
                format!(
                    "[{kind_tag}] 伤害 {}x{} | {rate_whole}.{rate_frac}/s | 约 {} DPS",
                    stats.dmg_per_hit, stats.pellets, stats.est_dps
                )
            } else {
                format!(
                    "[{kind_tag}] 伤害 {} | {rate_whole}.{rate_frac}/s | 约 {} DPS",
                    stats.dmg_per_hit, stats.est_dps
                )
            }
        }
        crate::i18n::Lang::En => {
            if stats.pellets > 1 {
                format!(
                    "[{kind_tag}] DMG {}x{} | {rate_whole}.{rate_frac}/s | ~{} DPS",
                    stats.dmg_per_hit, stats.pellets, stats.est_dps
                )
            } else {
                format!(
                    "[{kind_tag}] DMG {} | {rate_whole}.{rate_frac}/s | ~{} DPS",
                    stats.dmg_per_hit, stats.est_dps
                )
            }
        }
    }
}

/// What an upgrade choice grants, as a figure: the stat delta with a sign and
/// a `%` for percentage stats, or the new weapon's damage at its tier.
#[derive(Clone, Copy)]
pub struct Grant {
    pub value: i32,
    pub signed: bool,
    pub percent: bool,
}

impl core::fmt::Display for Grant {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        if self.signed {
            write!(f, "{:+}", self.value)?;
        } else {
            write!(f, "{}", self.value)?;
        }
        if self.percent {
            f.write_str("%")?;
        }
        Ok(())
    }
}

/// The figure a level-up choice grants.
pub fn choice_grant(choice: ChoiceView) -> Grant {
    match choice.kind {
        UpgradeKind::Stat(stat) => Grant {
            value: choice.delta,
            signed: true,
            percent: stat.meta().percent,
        },
        UpgradeKind::Weapon(id, tier) => Grant {
            value: weapon_damage(id, tier),
            signed: false,
            percent: false,
        },
        UpgradeKind::Middleware(_, tier) => Grant {
            value: i32::from(tier),
            signed: false,
            percent: false,
        },
    }
}

/// `true` when a choice is a stat boost rather than a new weapon.
pub fn choice_is_stat(choice: ChoiceView) -> bool {
    matches!(choice.kind, UpgradeKind::Stat(_))
}

/// `n`-th line of what an offer grants: a weapon shows damage then reach, an
/// item shows its stat modifiers at the offered tier. `None` past the last line.
pub fn offer_grant(offer: OfferView, n: usize) -> Option<(Stat, i32)> {
    match offer.kind {
        OfferKind::Weapon(id, tier) => match n {
            0 => Some((Stat::Damage, weapon_damage(id, tier))),
            1 => Some((Stat::Range, weapon_range(id))),
            _ => None,
        },
        OfferKind::Item(id, tier) => item_mod(id.def(), tier, n),
        OfferKind::Middleware(_, _) | OfferKind::ActiveArtifact(_) => None,
    }
}

/// Stat whose name labels the `n`-th grant line.
pub fn offer_grant_stat(offer: OfferView, n: usize) -> Stat {
    offer_grant(offer, n).map_or(Stat::MaxHp, |(stat, _)| stat)
}

/// Figure on the `n`-th grant line.
pub fn offer_grant_value(offer: OfferView, n: usize) -> i32 {
    offer_grant(offer, n).map_or(0, |(_, value)| value)
}

/// `n`-th stat an item modifies at `tier`, skipping entries that are zero at
/// that tier. `None` once the item has no further modifiers.
pub fn item_mod(def: &'static ItemDef, tier: u8, n: usize) -> Option<(Stat, i32)> {
    let index = tier_index(tier);
    def.mods
        .iter()
        .filter(|(_, values)| values[index] != 0)
        .nth(n)
        .map(|(stat, values)| (*stat, values[index]))
}

/// `n`-th non-zero modifier a character starts with: its own array plus the
/// trait bonus. `None` once the character has no further modifiers.
pub fn character_mod(character: crate::data::CharacterId, n: usize) -> Option<(Stat, i32)> {
    let def = character.def();
    let bonus = def.trait_id.bonus();
    Stat::ALL
        .iter()
        .filter_map(|stat| {
            let value = def.stats[*stat as usize] + bonus[*stat as usize];
            (value != 0).then_some((*stat, value))
        })
        .nth(n)
}

/// Crisp `24×24` baked `.mirx` pixel-art icon widget for Middleware plugins,
/// Active Artifacts, and Hotfix Macros (zero per-frame heap allocation).
#[component]
pub struct TechIcon {
    pub game: model!(Game),
    pub slot: usize,
    pub resolve: fn(&Game, usize) -> Option<usize>,
}

#[view(component = TechIcon, invalidation = Visual)]
pub fn paint_tech_icon(
    icon: component!(),
    game: model!(component.game, watch(revision)),
    paint: paint!(),
) {
    let Some(idx) = (icon.resolve)(game, icon.slot) else {
        return;
    };
    let rect = paint.rect();
    if rect.w <= Fixed::ZERO || rect.h <= Fixed::ZERO {
        return;
    }
    let dst = Rect::new(
        rect.x.round(),
        rect.y.round(),
        rect.w.round().max(Fixed::ONE),
        rect.h.round().max(Fixed::ONE),
    );
    let _ = crate::materials::with_tech_icon(idx, |tex| paint.blit(tex, dst, 255));
}

/// Crisp integer-scaled pixel-art HUD glyph kinds (zero-text combat controls).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HudGlyphKind {
    /// U-turn turnaround arrow for 3D quick-turn.
    QuickTurn,
    /// Kinetic speed-trail double-chevron forward dash.
    Dash,
    /// Isometric 3D cube for third-person perspective.
    Camera3d,
    /// Top-down 2D tactical grid with center hero pip.
    Camera2d,
    /// Manual crosshair target reticle.
    AimManual,
    /// Smart corner-bracket auto-lock reticle.
    AimAuto,
    /// Classic twin vertical pause bars.
    Pause,
    /// Left-arrow doorway exit icon for practice mode.
    Exit,
    /// Three-bar RPG stat equalizer sliders.
    Stats,
    /// Ruby pixel heart for player HP.
    Heart,
    /// Beveled cyan heater shield for Blue Slack Shield.
    Shield,
    /// Warning hazard triangle for Tech Debt.
    Debt,
    /// Golden RPG star for Level / XP.
    LevelStar,
    /// Battle pennant flag for Wave number.
    WaveFlag,
    /// Skyscraper silhouette for Tower floor readout (`1F`..`404`).
    TowerFloor,
    /// Pixel hourglass for Classic / Lockdown timer.
    Hourglass,
    /// Faceted gold chip coin for Materials currency.
    Coin,
    /// Crisp pixel skull for Kill count.
    Skull,
    /// Menacing pixel invader for active Foe count.
    Foes,
    /// Pixel architectural blueprint scroll for Blueprint fragments.
    Blueprint,
}

/// Resolved visual style for a [`HudGlyph`]: pixel bitmap kind + 3-tone palette.
#[derive(Clone, Copy, Debug)]
pub struct HudGlyphStyle {
    pub kind: HudGlyphKind,
    pub primary: Color,
    pub highlight: Color,
    pub shade: Color,
    pub shadow: Option<Color>,
}

/// Zero-allocation pixel-art HUD icon widget replacing prose text labels on
/// combat buttons (Quick-Turn, Dash, 2D/3D Camera, Aim, Pause, Stats).
#[component]
pub struct HudGlyph {
    pub game: model!(Game),
    pub resolve: fn(&Game, &Theme) -> HudGlyphStyle,
}

fn hud_glyph_bitmap(kind: HudGlyphKind) -> &'static [&'static [u8]] {
    match kind {
        // 10x9 bold U-turn turnaround arrow (rises on right, arches top, drops into downward arrowhead).
        HudGlyphKind::QuickTurn => &[
            b"...#####..",
            b"..#+++++#.",
            b"..##...##.",
            b"..##...##.",
            b"..##...##.",
            b"######.##.",
            b".####..##.",
            b"..##...##.",
            b".......##.",
        ],
        // 13x9 kinetic speed streaks + forward double-chevron dash (`>>`).
        HudGlyphKind::Dash => &[
            b"...##..##....",
            b"....##..##...",
            b".##..##..##..",
            b"......##..##.",
            b"####...##..##",
            b"......##..##.",
            b".##..##..##..",
            b"....##..##...",
            b"...##..##....",
        ],
        // 11x11 3-tone isometric 3D cube.
        HudGlyphKind::Camera3d => &[
            b".....+.....",
            b"...+++++...",
            b".+++++++++.",
            b".##+++++::.",
            b".####+::::.",
            b".#####::::.",
            b".#####::::.",
            b".#####::::.",
            b".#####::::.",
            b"...###::...",
            b".....#.....",
        ],
        // 11x11 flat 2D tactical top-down blueprint grid + glowing hero center.
        HudGlyphKind::Camera2d => &[
            b"###########",
            b"#....:....#",
            b"#....:....#",
            b"#....:....#",
            b"#...+++...#",
            b"#:::+++:::#",
            b"#...+++...#",
            b"#....:....#",
            b"#....:....#",
            b"#....:....#",
            b"###########",
        ],
        // 11x11 manual crosshair reticle.
        HudGlyphKind::AimManual => &[
            b".....#.....",
            b"...#####...",
            b"..#..#..#..",
            b".#.......#.",
            b".#.......#.",
            b"###..+..###",
            b".#.......#.",
            b".#.......#.",
            b"..#..#..#..",
            b"...#####...",
            b".....#.....",
        ],
        // 11x11 smart auto-lock corner brackets + center diamond.
        HudGlyphKind::AimAuto => &[
            b"###.....###",
            b"#.........#",
            b"#.........#",
            b".....+.....",
            b"....+++....",
            b"...++#++...",
            b"....+++....",
            b".....+.....",
            b"#.........#",
            b"#.........#",
            b"###.....###",
        ],
        // 9x9 bold twin pause bars.
        HudGlyphKind::Pause => &[
            b".##...##.",
            b".#+...#+.",
            b".#+...#+.",
            b".##...##.",
            b".##...##.",
            b".##...##.",
            b".##...##.",
            b".##...##.",
            b".##...##.",
        ],
        // 9x9 left-pointing exit door arrow.
        HudGlyphKind::Exit => &[
            b"....#####",
            b"...#....#",
            b"..##....#",
            b".##.....#",
            b"#######.#",
            b".##.....#",
            b"..##....#",
            b"...#....#",
            b"....#####",
        ],
        // 11x9 RPG 3-bar stat equalizer sliders.
        HudGlyphKind::Stats => &[
            b"...++......",
            b"###++######",
            b"...++......",
            b".......++..",
            b"#######++##",
            b".......++..",
            b"..++.......",
            b"##++#######",
            b"..++.......",
        ],
        // 9x9 ruby-red pixel heart with specular highlight.
        HudGlyphKind::Heart => &[
            b".##...##.",
            b"#++#.#::#",
            b"#+#####:#",
            b"########:",
            b"#######::",
            b".#####::.",
            b"..###::..",
            b"...#::...",
            b"....#....",
        ],
        // 9x9 beveled cyan heater shield.
        HudGlyphKind::Shield => &[
            b".#######.",
            b"#+++###:#",
            b"#++###::#",
            b"#+###:::#",
            b"#####:::#",
            b".####::#.",
            b"..###:#..",
            b"...###...",
            b"....#....",
        ],
        // 9x9 warning hazard triangle with crisp `!`.
        HudGlyphKind::Debt => &[
            b"....#....",
            b"...###...",
            b"..##+##..",
            b"..##+##..",
            b".###+###.",
            b".#######.",
            b"####+####",
            b"#########",
            b".........",
        ],
        // 9x9 golden RPG level star.
        HudGlyphKind::LevelStar => &[
            b"....+....",
            b"...#+#...",
            b"###+++###",
            b".##++###.",
            b"..#####..",
            b"..##:##..",
            b".###.###.",
            b".##...##.",
            b".........",
        ],
        // 9x9 battle pennant flag for Wave count.
        HudGlyphKind::WaveFlag => &[
            b".#+####..",
            b".##++###.",
            b".######:.",
            b".#######.",
            b".#####::.",
            b".#.......",
            b".#.......",
            b".#.......",
            b"###......",
        ],
        // 9x9 corporate office tower with lit floors for Tower Floor readout.
        HudGlyphKind::TowerFloor => &[
            b"....+....",
            b"..#####..",
            b"..#+#+#..",
            b"..#####..",
            b"..#+#+#..",
            b"..#####..",
            b"..#+#+#..",
            b"..#####..",
            b".#######.",
        ],
        // 9x9 gleaming pixel hourglass for Timer / Lockdown.
        HudGlyphKind::Hourglass => &[
            b"#########",
            b".#+++++#.",
            b"..#+++#..",
            b"...#+#...",
            b"....#....",
            b"...#:#...",
            b"..#:+:#..",
            b".#:+++:#.",
            b"#########",
        ],
        // 9x9 faceted golden material coin.
        HudGlyphKind::Coin => &[
            b"..#####..",
            b".#+++###.",
            b"#++####:#",
            b"#+#+###:#",
            b"#+#+###:#",
            b"###+###:#",
            b"######::#",
            b".#####::.",
            b"..#####..",
        ],
        // 9x9 crisp pixel skull for Kill count.
        HudGlyphKind::Skull => &[
            b"..#####..",
            b".#++####.",
            b"#+#######",
            b"##..#..##",
            b"##..#..##",
            b".###.###.",
            b"..#####..",
            b"..#.#.#..",
            b".........",
        ],
        // 9x9 pixel invader for live Foe count.
        HudGlyphKind::Foes => &[
            b"..#...#..",
            b"...#.#...",
            b"..#####..",
            b".##+#+##.",
            b"#########",
            b"#.#####.#",
            b"#.#...#.#",
            b"...#.#...",
            b".........",
        ],
        // 9x9 architectural blueprint scroll with white schematic grid lines.
        HudGlyphKind::Blueprint => &[
            b".#######.",
            b"#+++++++#",
            b"#+#####:#",
            b"#+#+++#:#",
            b"#+#+#+#+#",
            b"#+#+++#:#",
            b"#+#####:#",
            b"#:::::::#",
            b".#######.",
        ],
    }
}

#[view(component = HudGlyph, invalidation = Visual)]
pub fn paint_hud_glyph(
    glyph: component!(),
    game: model!(component.game, watch(revision)),
    theme: res!(Theme),
    paint: paint!(),
) {
    let rect = paint.rect();
    let rw = rect.w.round().to_int();
    let rh = rect.h.round().to_int();
    if rw <= 0 || rh <= 0 {
        return;
    }
    let style = (glyph.resolve)(game, &theme);
    let rows = hud_glyph_bitmap(style.kind);
    let nrows = rows.len() as i32;
    let ncols = rows.first().map_or(0, |r| r.len()) as i32;
    if nrows == 0 || ncols == 0 {
        return;
    }
    let scale = (rw / ncols).min(rh / nrows).max(1);
    let ox = rect.x.round().to_int() + (rw - ncols * scale) / 2;
    let oy = rect.y.round().to_int() + (rh - nrows * scale) / 2;
    let transform = paint.transform();
    let ps = Fixed::from_int(scale);

    // Optional crisp 1px-grid dark ink outline + drop shadow so pixel icons pop cleanly off chrome.
    if let Some(sh) = style.shadow {
        for (ry, row) in rows.iter().enumerate() {
            for (rx, &cell) in row.iter().enumerate() {
                if cell == b'.' {
                    continue;
                }
                let px = ox + rx as i32 * scale;
                let py = oy + ry as i32 * scale;
                crate::ui::surface::fill(
                    &mut *paint,
                    transform,
                    Rect::new(
                        Fixed::from_int(px - 1),
                        Fixed::from_int(py - 1),
                        Fixed::from_int(scale + 2),
                        Fixed::from_int(scale + 2),
                    ),
                    sh,
                    Fixed::ZERO,
                );
            }
        }
    }

    for (ry, row) in rows.iter().enumerate() {
        for (rx, &cell) in row.iter().enumerate() {
            let color = match cell {
                b'#' => style.primary,
                b'+' => style.highlight,
                b':' => style.shade,
                _ => continue,
            };
            crate::ui::surface::fill(
                &mut *paint,
                transform,
                Rect::new(
                    Fixed::from_int(ox + rx as i32 * scale),
                    Fixed::from_int(oy + ry as i32 * scale),
                    ps,
                    ps,
                ),
                color,
                Fixed::ZERO,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_gets_the_layout_its_size_calls_for() {
        // One device pixel per logical pixel until the window is big enough
        // for two, and so on: the pixel font stays on whole device pixels.
        assert_eq!(logical_size_for(1280, 720, 1.0), (1280, 720));
        assert_eq!(logical_size_for(1920, 1080, 1.0), (1920, 1080));
        assert_eq!(logical_size_for(2560, 1440, 1.0), (1280, 720));
        assert_eq!(logical_size_for(3840, 2160, 1.0), (1280, 720));
        // Retina: the same rule counted in device pixels.
        assert_eq!(logical_size_for(1280, 720, 2.0), (1280, 720));
        assert_eq!(logical_size_for(1512, 982, 2.0), (1512, 982));
        assert_eq!(logical_size_for(1920, 1080, 2.0), (1280, 720));
        assert_eq!(logical_size_for(2560, 1440, 2.0), (1280, 720));
        // A window's shape survives; an ultrawide one is 720 high.
        assert_eq!(logical_size_for(1440, 900, 1.0), (1440, 900));
        assert_eq!(logical_size_for(3440, 1440, 1.0), (1720, 720));
        // Small and mobile viewports preserve aspect ratio inside the compact
        // layout band instead of forcing 16:9 letterboxing.
        assert_eq!(logical_size_for(640, 360, 2.0), (400, 225));
        assert_eq!(logical_size_for(800, 600, 2.0), (400, 300));
        assert_eq!(logical_size_for(844, 390, 3.0), (487, 225));
        assert_eq!(logical_size_for(390, 844, 3.0), (400, 866));
        assert_eq!(logical_size_for(0, 0, 1.0), (400, 225));
    }
}
