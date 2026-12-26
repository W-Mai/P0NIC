//! Character select: the roster grid, a read-out for the current pick, the
//! danger switch and the two actions, over the menu backdrop.
//!
//! Layout stays on `Column` / `Row` / `View`; every box wears a [`Surface`] in
//! its bracket list, so what a thing is (card, panel, well, button) decides how
//! it is lit and nothing here writes a colour or a shadow.

use mirui::core::i18n::Phrase;
use mirui::core::model::ModelHandle;
use mirui::prelude::*;
use mirui::ui::layout::FlexDirection;
use mirui::ui::widgets::{
    ParagraphStyle, Placeholder, Text, TextAlign, TextEditing, TextOverflow, TextVerticalAlign,
};
use mirui::ui::{IgnoreHitTest, InteractionFeedback};

use crate::data::{CharacterId, Palette, Stat, UnlockRule, char_unlock};
use crate::i18n;
use crate::input::InputMode;
use crate::model::{Game, GameHandle, Screen};
use crate::sim::KpiProtocol;
use crate::theme;
use crate::ui::live::{Glint, Pulse};
use crate::ui::surface::{Backdrop, Skin, Surface, SurfaceTrim};
use crate::ui::widgets::{
    CAPTION, CAPTION_START, CARD_NAME, FIGURE, LABEL, NOTE, PROMPT_BACK, PROMPT_CONFIRM,
    PROMPT_TAB_NEXT, PROMPT_TAB_PREV, PROMPT_TAINTED, TITLE, card_width, character_mod, gap,
    is_compact, is_portrait, line_box, pad, pick, prompt_cap, prompt_cap_on_primary, rgb, swatch,
    title_size,
};
use crate::view::menu::{CardEntry, CardSlot, SlotEntryData, card_model_fitted};
use crate::view::models::EntryKind;

/// Cards per grid row; eighteen characters fill three rows at either size.
const PER_ROW: i32 = crate::model::CHAR_SELECT_PER_ROW as i32;
/// Card height at each size; the grid declares the matching total. A compact
/// card carries the name alone, so it is short enough for three rows to fit
/// the headless height.
const CARD_H_COMPACT: i32 = 30;
const CARD_H_PORTRAIT: i32 = 58;
const CARD_H_WIDE: i32 = 100;
const CARD_H_WIDE_SHORT: i32 = 86;
/// Danger segment width.
const SEGMENT_W: i32 = 34;
/// Action button geometry.
const ACTION_W_COMPACT: i32 = 152;
const ACTION_W_PORTRAIT: i32 = 156;
const ACTION_W_WIDE: i32 = 200;
const ACTION_H_COMPACT: i32 = 28;
const ACTION_H_PORTRAIT: i32 = 42;
const ACTION_H_WIDE: i32 = 44;
/// Key-cap slot inside an action button: a spacer of this width on the left
/// and the cap on the right keep the label on the button's axis.
const KEY_SLOT_W: i32 = 46;
/// Big palette chips in the detail panel.
const BIG_SWATCH: i32 = 16;
/// Entrance deal: milliseconds between two cards, how long one card takes to
/// settle, and how far it rises into place.
const STAGGER_MS: u64 = 40;
const DEAL_MS: u64 = 300;
const DEAL_RISE: i32 = 8;
/// Parallax depth: the card field and the read-out move by different amounts.
const PARALLAX_GRID: i32 = 2;
const PARALLAX_DETAIL: i32 = 3;
/// Compact inset that keeps a selected card's halo inside the page margin.
const HALO_INSET: i32 = 10;
/// The hero's model slot on a card at each size, and where it sits.
const SLOT_WIDE: i32 = 54;
const SLOT_PORTRAIT: i32 = 28;
const SLOT_COMPACT: i32 = 12;
const SLOT_LEFT_WIDE: i32 = 6;
const SLOT_LEFT_COMPACT: i32 = 2;
const SLOT_TOP_COMPACT: i32 = 0;
/// Where the text column starts: clear of the slot and a gap.
const TEXT_LEFT_WIDE: i32 = SLOT_LEFT_WIDE + SLOT_WIDE + 6;
/// At the compact size the card is ~59px wide, so the model sits above the
/// name instead of beside it and the name keeps the card's whole width.
const TEXT_TOP_COMPACT: i32 = SLOT_TOP_COMPACT + SLOT_COMPACT;
const TEXT_TOP_PORTRAIT: i32 = SLOT_PORTRAIT + 6;

fn short_wide(width: Fixed) -> bool {
    !is_compact(width) && crate::ui::safe_area::current().content_height() < 680
}

fn tiny_landscape() -> bool {
    let safe = crate::ui::safe_area::current();
    is_compact(Fixed::from_int(safe.content_width()))
        && !safe.portrait()
        && safe.content_height() < 260
}

fn char_card_h(width: Fixed) -> i32 {
    if !is_compact(width) {
        if short_wide(width) {
            CARD_H_WIDE_SHORT
        } else {
            CARD_H_WIDE
        }
    } else if is_portrait() {
        CARD_H_PORTRAIT
    } else {
        CARD_H_COMPACT
    }
}

fn char_model_frame() -> [i32; 3] {
    let area = crate::ui::safe_area::current();
    let width = Fixed::from_int(area.content_width());
    if !is_compact(width) {
        let ch = char_card_h(width);
        [SLOT_WIDE, SLOT_LEFT_WIDE, (ch - SLOT_WIDE) / 2]
    } else if area.portrait() {
        let grid_w = Fixed::from_int((area.content_width() - 24).max(120));
        let cw = card_width(inner_width(grid_w), PER_ROW)
            .to_int()
            .max(SLOT_PORTRAIT);
        [SLOT_PORTRAIT, (cw - SLOT_PORTRAIT) / 2, 4]
    } else {
        [SLOT_COMPACT, SLOT_LEFT_COMPACT, SLOT_TOP_COMPACT]
    }
}

/// A card's padding: beside the model on a desktop viewport, under it on mobile.
fn card_padding(width: Fixed) -> Padding {
    if !is_compact(width) {
        let v = if short_wide(width) { 6 } else { 10 };
        Padding {
            top: Dimension::px(v),
            right: Dimension::px(10),
            bottom: Dimension::px(v),
            left: Dimension::px(TEXT_LEFT_WIDE),
        }
    } else if is_portrait() {
        Padding {
            top: Dimension::px(TEXT_TOP_PORTRAIT),
            right: Dimension::px(2),
            bottom: Dimension::px(4),
            left: Dimension::px(2),
        }
    } else {
        Padding {
            top: Dimension::px(TEXT_TOP_COMPACT),
            right: Dimension::px(2),
            bottom: Dimension::px(2),
            left: Dimension::px(2),
        }
    }
}

/// Whether the hero cards are on screen.
fn char_select_live(game: &Game) -> bool {
    game.screen == Screen::CharSelect
}

/// The hero a card slot shows: grey while it is locked, lit while it is the
/// screen's pick.
fn hero_slot(game: &Game, slot: u8) -> Option<SlotEntryData> {
    let character = *CharacterId::ALL.get(usize::from(slot))?;
    Some(SlotEntryData {
        kind: EntryKind::Hero(character),
        tier: 0,
        met: game.character_unlocked(character),
        picked: game.selected_character == character,
    })
}

/// The cap's label.
const SLOT_CAP_TEXT: StylePreset<Text> = style! {
    font_size: FontSize::pixels(theme::TEXT_CAPTION),
    text_color: ColorToken::OnSurface,
    paragraph: ParagraphStyle::new()
        .with_align(TextAlign::Center)
        .with_vertical_align(TextVerticalAlign::Center),
};

/// The key that selects a card: digits 1-9 then 0 for the first ten, and
/// nothing for the rest, which only the arrows reach.
#[compose]
fn slot_cap(game: model!(Game), slot: u8) -> Entity {
    let digit = if slot < 9 { slot + 1 } else { 0 };
    ui! {
        View (
            visible: ${ slot < 10 && game.input_mode() == InputMode::Keyboard },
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
            Text (style: SLOT_CAP_TEXT, text: ${ format_args!("{digit}") }, capacity: 4)
        }
    }
}

/// The unlock condition on a locked card: one line, ellipsis.
const LOCK_LINE: StylePreset<Text> = style! {
    font_size: FontSize::pixels(theme::TEXT_CAPTION),
    text_color: ColorToken::OnSurfaceVariant,
    paragraph: ParagraphStyle::new()
        .with_align(TextAlign::Center)
        .with_vertical_align(TextVerticalAlign::Center)
        .with_max_lines(1)
        .with_overflow(TextOverflow::Ellipsis),
};

/// The condition's leading word: "Finish", "Beat" or "Discover".
fn lock_head(character: CharacterId) -> Phrase {
    match char_unlock(character) {
        UnlockRule::Runs(_) => i18n::LOCK_RUNS_HEAD,
        UnlockRule::Boss(_) => i18n::LOCK_BOSS_HEAD,
        UnlockRule::Discover(_) => i18n::LOCK_DISCOVER_HEAD,
        _ => i18n::LOCK_ACH,
    }
}

/// The condition's unit, which follows the number in both languages.
fn lock_tail(character: CharacterId) -> Phrase {
    match char_unlock(character) {
        UnlockRule::Runs(_) => i18n::LOCK_RUNS_TAIL,
        UnlockRule::Boss(1) => i18n::LOCK_BOSS_TAIL_ONE,
        UnlockRule::Boss(_) => i18n::LOCK_BOSS_TAIL,
        UnlockRule::Discover(_) => i18n::LOCK_DISCOVER_TAIL,
        _ => i18n::LOCK_ACH,
    }
}

/// The number in the condition, or `None` for a rule that has none.
fn lock_number(character: CharacterId) -> Option<u32> {
    match char_unlock(character) {
        UnlockRule::Runs(n) | UnlockRule::Boss(n) | UnlockRule::Discover(n) => Some(n),
        _ => None,
    }
}

/// Whether the card is one the player may pick.
fn unlocked(game: &GameHandle, character: CharacterId) -> bool {
    let _ = game.revision();
    game.read(|state| state.character_unlocked(character))
}

/// Card positioning line: a caption that may wrap to a second line.
const CARD_LINE: StylePreset<Text> = style! {
    font_size: FontSize::pixels(theme::TEXT_CAPTION),
    text_color: ColorToken::OnSurfaceVariant,
    paragraph: ParagraphStyle::new()
        .with_align(TextAlign::Center)
        .with_vertical_align(TextVerticalAlign::Center)
        .with_max_lines(2)
        .with_overflow(TextOverflow::Ellipsis),
};

/// One big palette chip.
const BIG_CHIP: StylePreset = style! {
    frame: (Dimension::px(BIG_SWATCH), Dimension::px(BIG_SWATCH)),
    border_radius: Fixed::ZERO,
};

#[compose]
pub fn char_select(game: model!(Game)) -> Entity {
    ui! {
        View (width: Dimension::FULL, height: Dimension::FULL) {
            View (
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL
            ) [
                Backdrop {
                    glow: true,
                    game: game.clone(),
                },
            ]
            Column (
                position: Position::Absolute,
                top: ${ crate::ui::safe_area::current().top },
                left: ${ crate::ui::safe_area::current().left },
                width: ${ crate::ui::safe_area::current().width() },
                height: ${ crate::ui::safe_area::current().height() },
                align: AlignItems::Center,
                justify: JustifyContent::Center,
                padding: @width {
                    if short_wide(width) {
                        Padding::hv_px(20, 8)
                    } else if is_compact(width) && !is_portrait()
                        && crate::ui::safe_area::current().content_height() < 320
                    {
                        Padding::hv_px(10, 4)
                    } else {
                        pad(width, 12, 20)
                    }
                },
                row_gap: @width {
                    if short_wide(width) {
                        Dimension::px(6)
                    } else if !is_compact(width) || is_portrait() {
                        Dimension::px(8)
                    } else if crate::ui::safe_area::current().content_height() < 260 {
                        Dimension::px(4)
                    } else {
                        Dimension::px(6)
                    }
                },
                column_gap: @width { gap(width, 4, 12) },
                container: true
            ) {
                Text (
                    style: TITLE,
                    visible: @width { !is_compact(width) || is_portrait() },
                    font_size: @width { title_size(width) },
                    height: @width { Dimension::px(line_box(title_size(width))) },
                    text: ${ i18n::CHOOSE_CHARACTER }
                )
                // Compact landscape carries the hero name, trait, and Tainted (`里世界`)
                // toggle right in the header row so mobile landscape players never lose
                // access to Tainted heroes or trait context.
                Row (
                    visible: @width { is_compact(width) && !is_portrait() },
                    width: Dimension::FULL,
                    gap: theme::GAP_SM,
                    align: AlignItems::Center,
                    justify: JustifyContent::Center
                ) {
                    Text (
                        style: TITLE,
                        font_size: @width { title_size(width) },
                        height: @width { Dimension::px(line_box(title_size(width))) },
                        text_color: ${ if game.selected_tainted() { ColorToken::Tertiary } else { ColorToken::OnSurface } },
                        text: ${
                            if game.selected_tainted() {
                                tainted_phrase(game.selected_character()).0
                            } else {
                                i18n::phrase(game.selected_character().def().name)
                            }
                        }
                    )
                    Text (
                        visible: ${ crate::ui::safe_area::current().content_width() >= 520 },
                        style: CAPTION_START,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: ColorToken::OnSurfaceVariant,
                        text: ${ i18n::phrase(game.selected_character().def().trait_id.name()) }
                    )
                    Surface (
                        skin: ${ if game.selected_tainted() { Skin::Secondary } else { Skin::Quiet } },
                        accent: ColorToken::Tertiary,
                        height: Dimension::px(24),
                        padding: Padding::hv_px(8, 0),
                        align: AlignItems::Center,
                        justify: JustifyContent::Center,
                        shrink: 0
                    ) [
                        SurfaceTrim {
                            accent_edge: Some(true),
                            ..Default::default()
                        },
                        InteractionFeedback,
                    ] {
                        Text (
                            style: LABEL,
                            font_size: theme::TEXT_CAPTION,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text_color: ${
                                if game.selected_tainted() {
                                    ColorToken::Tertiary
                                } else if game.read(|g| g.tainted_unlocked(g.selected_character)) {
                                    ColorToken::OnSurface
                                } else {
                                    ColorToken::OnSurfaceVariant
                                }
                            },
                            text: ${
                                if game.selected_tainted() {
                                    i18n::TAINTED_HUD_PILL
                                } else if game.read(|g| g.tainted_unlocked(g.selected_character)) {
                                    i18n::TAINTED_NORMAL
                                } else {
                                    i18n::TAINTED_LOCKED_SHORT
                                }
                            }
                        ) [
                            IgnoreHitTest,
                        ]
                    } on Tap { game.toggle_tainted(); }
                }
                Text (
                    visible: @width {
                        is_compact(width) && !is_portrait()
                            && crate::ui::safe_area::current().content_height() >= 310
                    },
                    style: CAPTION,
                    width: Dimension::FULL,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text: ${
                        if game.selected_tainted() {
                            tainted_phrase(game.selected_character()).1
                        } else {
                            i18n::phrase(game.selected_character().def().desc)
                        }
                    }
                )
                Text (
                    style: CAPTION,
                    visible: @width { !is_compact(width) || is_portrait() },
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text: ${ i18n::PICK_HERO }
                )
                Row (
                    width: Dimension::FULL,
                    wrap: FlexWrap::Wrap,
                    row_gap: @width { gap(width, theme::GAP_XS, theme::GAP_SM) },
                    column_gap: @width { gap(width, theme::GAP_XS, theme::GAP_SM) },
                    padding: @width { Padding::hv_px(pick(width, HALO_INSET, 0), 0) },
                    align: AlignItems::Stretch,
                    justify: JustifyContent::Center,
                    translate_x: ${ parallax(&game, PARALLAX_GRID).0 },
                    translate_y: ${
                        let safe = crate::ui::safe_area::current();
                        if is_compact(Fixed::from_int(safe.content_width())) && !safe.portrait() {
                            Fixed::ZERO
                        } else {
                            parallax(&game, PARALLAX_GRID).1
                        }
                    },
                    container: true
                ) {
                    walk ${ CharacterId::ALL.iter().enumerate() } with entry by entry.0 {
                        character_card (game.clone(), *entry.1, entry.0 as u8)
                    }
                }
                character_detail (game.clone())
                character_detail_portrait (game.clone())
                kpi_protocol_bar (game.clone())
                danger_switch (game.clone())
                actions (game.clone())
            }
        }
    }
}

/// One roster card: the selected and resting skins share this fixed box, so
/// choosing a character re-lights the card without moving anything.
#[compose]
fn character_card(game: model!(Game), character: CharacterId, slot: u8) -> Entity {
    ui! {
        View (
            width: @width { card_width(inner_width(width), PER_ROW) },
            height: @width { Dimension::px(char_card_h(width)) },
            translate_y: ${
                let safe = crate::ui::safe_area::current();
                if is_compact(Fixed::from_int(safe.content_width())) && !safe.portrait() {
                    Fixed::ZERO
                } else {
                    Fixed::from_int(DEAL_RISE) * (Fixed::ONE - deal_progress(&game, slot))
                }
            },
            scale_x: ${ deal_scale(&game, slot) },
            scale_y: ${ deal_scale(&game, slot) }
        ) [
            CardSlot {
                slot,
                live: char_select_live,
            },
            CardEntry {
                slot,
                resolve: hero_slot,
            },
        ] {
            Surface (
                visible: ${ unlocked(&game, character) },
                skin: ${
                    if game.selected_character() == character {
                        Skin::CardSelected
                    } else {
                        Skin::Card
                    }
                },
                accent: ColorToken::Primary,
                width: Dimension::FULL,
                height: Dimension::FULL,
                padding: @width { card_padding(width) },
                align: AlignItems::Stretch
            ) [
                InteractionFeedback,
            ] on Tap { game.select_character(character); } {
                character_card_body (game.clone(), character, slot)
            }
            View (
                visible: ${ game.selected_character() == character },
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL
            ) [
                Pulse { game: game.clone(), accent: ColorToken::Primary, period_ms: 2400 },
                IgnoreHitTest,
            ]
            // A locked card is inert: no tap, no hover feedback, no key cap.
            View (
                visible: ${ !unlocked(&game, character) },
                width: Dimension::FULL,
                height: Dimension::FULL,
                padding: @width { card_padding(width) },
                align: AlignItems::Stretch
            ) [
                Surface { skin: Skin::CardMuted, accent: ColorToken::Primary },
            ] {
                locked_card_body (game.clone(), character)
            }
            // The skins above paint over earlier children, so the model slot
            // comes last and sits on top of whichever variant is showing.
            card_model_fitted (
                game.clone(),
                slot,
                Some(hero_slot),
                ${ char_model_frame() }
            )
        }
    }
}

/// Card content: palette swatch and key cap on the head row, then the name and
/// the character's one-line positioning.
#[compose]
fn character_card_body(game: model!(Game), character: CharacterId, slot: u8) -> Entity {
    let def = character.def();
    ui! {
        Column (
            width: Dimension::FULL,
            height: Dimension::FULL,
            align: AlignItems::Stretch,
            row_gap: @width { gap(width, 2, 4) },
            column_gap: @width { gap(width, 2, 4) }
        ) [
            IgnoreHitTest,
        ] {
            Row (
                visible: @width { !is_compact(width) },
                width: Dimension::FULL,
                height: Dimension::px(20),
                align: AlignItems::Center,
                justify: JustifyContent::SpaceBetween
            ) {
                swatch (def.look.palette())
                slot_cap (game.clone(), slot)
            }
            Text (
                style: CARD_NAME,
                font_size: @width { pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY) },
                height: @width { Dimension::px(line_box(pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY))) },
                text: ${ i18n::phrase(def.name) }
            )
            Text (
                style: CARD_LINE,
                visible: @width { !is_compact(width) },
                height: Dimension::px(2 * line_box(theme::TEXT_CAPTION)),
                text: ${ i18n::phrase(def.trait_id.name()) }
            )
        }
    }
}

/// A locked card: the name, the marker and the condition on a desktop
/// viewport, the marker alone on the compact one, where the card is a single
/// line. The split is by width because a `@width` binding cannot capture the
/// character, so the rule checks have to live in a `${}` binding of their own.
#[compose]
fn locked_card_body(game: model!(Game), character: CharacterId) -> Entity {
    ui! {
        View (width: Dimension::FULL, height: Dimension::FULL) {
            View (
                visible: @width { !is_compact(width) },
                width: Dimension::FULL,
                height: Dimension::FULL
            ) {
                locked_wide (character)
            }
            View (
                visible: @width { is_compact(width) },
                width: Dimension::FULL,
                height: Dimension::FULL
            ) {
                locked_compact ()
            }
        }
    }
}

/// The desktop locked card: palette, name, marker and the condition.
#[compose]
fn locked_wide(character: CharacterId) -> Entity {
    let def = character.def();
    ui! {
        Column (
            width: Dimension::FULL,
            height: Dimension::FULL,
            align: AlignItems::Stretch,
            row_gap: 2,
            column_gap: 2
        ) [
            IgnoreHitTest,
        ] {
            Row (
                width: Dimension::FULL,
                height: Dimension::px(20),
                align: AlignItems::Center,
                justify: JustifyContent::SpaceBetween
            ) {
                swatch (def.look.palette())
            }
            Text (
                style: CARD_NAME,
                font_size: theme::TEXT_BODY,
                height: Dimension::px(line_box(theme::TEXT_BODY)),
                text_color: ColorToken::OnSurfaceVariant,
                text: ${ i18n::phrase(def.name) }
            )
            Text (
                style: LOCK_LINE,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text: ${ i18n::CHAR_LOCKED }
            )
            Text (
                style: LOCK_LINE,
                visible: ${ lock_number(character).is_some() },
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text: ${
                    format_args!(
                        "{} {} {}", lock_head(character).get(), lock_number(character).unwrap_or(0),
                        lock_tail(character).get()
                    )
                },
                capacity: 48
            )
            Text (
                style: LOCK_LINE,
                visible: ${ lock_number(character).is_none() },
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text: ${ i18n::LOCK_ACH },
                capacity: 48
            )
        }
    }
}

/// The compact locked card: the marker alone, on the card's one line.
#[compose]
fn locked_compact() -> Entity {
    ui! {
        Column (
            width: Dimension::FULL,
            height: Dimension::FULL,
            align: AlignItems::Center,
            justify: JustifyContent::Center
        ) [
            IgnoreHitTest,
        ] {
            Text (
                style: LOCK_LINE,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text: ${ i18n::CHAR_LOCKED }
            )
        }
    }
}

/// Read-out for the current pick: responsive 2-row layout so mid-width desktop
/// (`960x640`) never overflows horizontally while keeping palette, name, Tainted
/// toggle, description, starting weapons, career stamps, and stat chips intact.
#[compose]
fn character_detail(game: model!(Game)) -> Entity {
    ui! {
        Surface (
            visible: @width { !is_compact(width) },
            skin: ${ if game.selected_tainted() { Skin::Hero } else { Skin::Panel } },
            accent: ${ if game.selected_tainted() { ColorToken::Tertiary } else { ColorToken::Primary } },
            direction: FlexDirection::Column,
            width: Dimension::FULL,
            translate_x: ${ parallax(&game, PARALLAX_DETAIL).0 },
            translate_y: ${ parallax(&game, PARALLAX_DETAIL).1 },
            padding: Padding::hv_px(12, 8),
            align: AlignItems::Stretch,
            row_gap: 6,
            column_gap: 8
        ) [
            SurfaceTrim {
                accent_edge: Some(true),
                ..Default::default()
            },
            Glint {
                game: game.clone(),
                period_ms: 2600,
            },
        ] {
            View (
                visible: ${ game.selected_tainted() },
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL
            ) [
                Pulse {
                    game: game.clone(),
                    accent: ColorToken::Tertiary,
                    period_ms: 2200,
                },
                IgnoreHitTest,
            ]
            Row (
                width: Dimension::FULL,
                align: AlignItems::Center,
                justify: JustifyContent::SpaceBetween,
                gap: theme::GAP_MD
            ) {
                Row (gap: theme::GAP_SM, align: AlignItems::Center, shrink: 0) {
                    big_swatch (${ game.selected_character().def().look.palette() })
                    Column (align: AlignItems::FlexStart) {
                        Text (
                            style: LABEL,
                            font_size: @width { pick(width, theme::TEXT_BODY, theme::TEXT_HEADLINE) },
                            height: @width {
                                Dimension::px(line_box(pick(width, theme::TEXT_BODY, theme::TEXT_HEADLINE)))
                            },
                            text_color: ${
                                if game.selected_tainted() {
                                    ColorToken::Tertiary
                                } else {
                                    ColorToken::OnSurface
                                }
                            },
                            text: ${
                                if game.selected_tainted() {
                                    tainted_phrase(game.selected_character()).0
                                } else {
                                    i18n::phrase(game.selected_character().def().name)
                                }
                            }
                        )
                        Text (
                            style: CAPTION_START,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text: ${ i18n::phrase(game.selected_character().def().trait_id.name()) }
                        )
                    }
                }
                // Tainted (里世界) form toggle pill (unlocked by victory or 3F/4F Secret Closet!).
                Surface (
                    skin: ${ if game.selected_tainted() { Skin::Secondary } else { Skin::Quiet } },
                    accent: ColorToken::Tertiary,
                    height: Dimension::px(26),
                    padding: (Dimension::px(8), Dimension::px(0)),
                    align: AlignItems::Center,
                    justify: JustifyContent::Center,
                    shrink: 0
                ) [
                    SurfaceTrim {
                        accent_edge: Some(true),
                        ..Default::default()
                    },
                    InteractionFeedback,
                ] on Tap { game.toggle_tainted(); } {
                    Row (gap: 4, align: AlignItems::Center) {
                        Text (
                            style: LABEL,
                            font_size: theme::TEXT_CAPTION,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text_color: ${
                                if game.selected_tainted() {
                                    ColorToken::Tertiary
                                } else if game.read(|g| g.tainted_unlocked(g.selected_character)) {
                                    ColorToken::OnSurface
                                } else {
                                    ColorToken::OnSurfaceVariant
                                }
                            },
                            text: ${
                                if game.selected_tainted() {
                                    i18n::TAINTED_HUD_PILL
                                } else if game.read(|g| g.tainted_unlocked(g.selected_character)) {
                                    i18n::TAINTED_NORMAL
                                } else {
                                    i18n::TAINTED_LOCKED_SHORT
                                }
                            }
                        )
                        prompt_cap (game.clone(), PROMPT_TAINTED)
                    }
                }
                Text (
                    style: NOTE,
                    grow: 1,
                    min_width: 0,
                    height: Dimension::px(2 * line_box(theme::TEXT_CAPTION)),
                    text: ${
                        if game.selected_tainted() {
                            tainted_phrase(game.selected_character()).1
                        } else {
                            i18n::phrase(game.selected_character().def().desc)
                        }
                    }
                )
            }
            Row (
                width: Dimension::FULL,
                align: AlignItems::Center,
                justify: JustifyContent::SpaceBetween,
                gap: theme::GAP_MD,
                wrap: FlexWrap::Wrap
            ) {
                Row (gap: theme::GAP_XS, align: AlignItems::Center) {
                    Text (
                        style: CAPTION_START,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text: ${ i18n::WEAPON }
                    )
                    walk ${ 0..4usize } with slot by slot {
                        weapon_chip (game.clone(), slot)
                    }
                }
                Row (gap: theme::GAP_XS, align: AlignItems::Center) {
                    Text (
                        style: CAPTION_START,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text: ${ i18n::CAREER_STAMPS }
                    )
                    career_stamps_row (game.clone())
                }
                Row (gap: theme::GAP_XS, align: AlignItems::Center) {
                    walk ${ 0..4usize } with slot by slot {
                        stat_chip (game.clone(), slot)
                    }
                }
            }
        }
    }
}

#[compose]
fn career_stamps_row(game: model!(Game)) -> Entity {
    let b0 = crate::sim::meta::STAMP_TOWER_4F;
    let b1 = crate::sim::meta::STAMP_5F_NASDAQ;
    let b2 = crate::sim::meta::STAMP_404_VOID;
    let b3 = crate::sim::meta::STAMP_B2_DROP_DB;
    let b4 = crate::sim::meta::STAMP_DANGER_4;
    let b5 = crate::sim::meta::STAMP_CLEAN_ARCH;
    let b6 = crate::sim::meta::STAMP_BOSS_RUSH;
    let p0 = Phrase::new("4F", "4F");
    let p1 = Phrase::new("5F", "5F");
    let p2 = Phrase::new("404", "404");
    let p3 = Phrase::new("B2", "B2");
    let p4 = Phrase::new("D4+", "D4+");
    let p5 = i18n::STAMP_FLAWLESS;
    let p6 = i18n::STAMP_RUSH;
    let c0 = Color::rgb(96, 212, 248);
    let c1 = Color::rgb(250, 204, 21);
    let c2 = Color::rgb(192, 132, 252);
    let c3 = Color::rgb(74, 222, 128);
    let c4 = Color::rgb(248, 113, 113);
    let c5 = Color::rgb(52, 211, 153);
    let c6 = Color::rgb(251, 146, 60);
    ui! {
        Row (gap: 4, align: AlignItems::Center) {
            stamp_badge (game.clone(), b0, p0, c0)
            stamp_badge (game.clone(), b1, p1, c1)
            stamp_badge (game.clone(), b2, p2, c2)
            stamp_badge (game.clone(), b3, p3, c3)
            stamp_badge (game.clone(), b4, p4, c4)
            stamp_badge (game.clone(), b5, p5, c5)
            stamp_badge (game.clone(), b6, p6, c6)
        }
    }
}

/// One crisp pixel ink stamp on the selected hero's Career Stamp Card ("大厂履历印章纸").
#[compose]
fn stamp_badge(game: model!(Game), bit: u8, label: Phrase, ink: Color) -> Entity {
    ui! {
        SurfaceTrim (
            accent_edge: ${
                let _ = game.revision();
                Some((game.read(|g| g.char_stamps(g.selected_character)) & bit) != 0)
            },
            accent_color: ${
                let _ = game.revision();
                if (game.read(|g| g.char_stamps(g.selected_character)) & bit) != 0 {
                    Some(ink)
                } else {
                    None
                }
            },
            height: Dimension::px(20),
            padding: Padding::hv_px(5, 0),
            align: AlignItems::Center,
            justify: JustifyContent::Center
        ) [
            Surface {
                skin: Skin::Badge,
                accent: ColorToken::Primary,
            },
            IgnoreHitTest,
        ] {
            Text (
                style: LABEL,
                font_size: theme::TEXT_CAPTION,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text_color: ${
                    let _ = game.revision();
                    if (game.read(|g| g.char_stamps(g.selected_character)) & bit) != 0 {
                        ink
                    } else {
                        Color::rgba(118, 128, 158, 140)
                    }
                },
                text: ${ label }
            )
        }
    }
}

/// Portrait mobile character detail panel: lets tall-phone players inspect hero
/// traits, descriptions, starting weapons, stat modifiers, and toggle 里世界!
#[compose]
fn character_detail_portrait(game: model!(Game)) -> Entity {
    ui! {
        Surface (
            visible: ${ is_portrait() },
            skin: ${ if game.selected_tainted() { Skin::Hero } else { Skin::Panel } },
            accent: ${ if game.selected_tainted() { ColorToken::Tertiary } else { ColorToken::Primary } },
            direction: FlexDirection::Column,
            width: Dimension::FULL,
            padding: Padding::px(12),
            align: AlignItems::Stretch,
            row_gap: 8,
            column_gap: 8
        ) [
            Glint {
                game: game.clone(),
                period_ms: 2600,
            },
        ] {
            View (
                visible: ${ game.selected_tainted() },
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL
            ) [
                Pulse {
                    game: game.clone(),
                    accent: ColorToken::Tertiary,
                    period_ms: 2200,
                },
                IgnoreHitTest,
            ]
            Row (
                width: Dimension::FULL,
                align: AlignItems::Center,
                justify: JustifyContent::SpaceBetween,
                gap: 8
            ) {
                Row (gap: 8, align: AlignItems::Center, grow: 1, min_width: 0) {
                    big_swatch (${ game.selected_character().def().look.palette() })
                    Column (
                        grow: 1,
                        min_width: 0,
                        align: AlignItems::FlexStart,
                        row_gap: 2,
                        column_gap: 2
                    ) {
                        Text (
                            width: Dimension::FULL,
                            paragraph: ParagraphStyle::new()
                                .with_align(TextAlign::Start)
                                .with_vertical_align(TextVerticalAlign::Center)
                                .with_max_lines(1)
                                .with_overflow(TextOverflow::Ellipsis),
                            font_size: theme::TEXT_HEADLINE,
                            height: Dimension::px(line_box(theme::TEXT_HEADLINE)),
                            text_color: ${ if game.selected_tainted() { ColorToken::Tertiary } else { ColorToken::OnSurface } },
                            text: ${
                                if game.selected_tainted() {
                                    tainted_phrase(game.selected_character()).0
                                } else {
                                    i18n::phrase(game.selected_character().def().name)
                                }
                            }
                        )
                        Text (
                            width: Dimension::FULL,
                            style: CAPTION_START,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text: ${ i18n::phrase(game.selected_character().def().trait_id.name()) }
                        )
                    }
                }
                Surface (
                    skin: ${ if game.selected_tainted() { Skin::Secondary } else { Skin::Quiet } },
                    accent: ColorToken::Tertiary,
                    height: Dimension::px(32),
                    padding: (Dimension::px(10), Dimension::px(0)),
                    shrink: 0,
                    align: AlignItems::Center,
                    justify: JustifyContent::Center
                ) [
                    SurfaceTrim {
                        accent_edge: Some(true),
                        ..Default::default()
                    },
                    InteractionFeedback,
                ] {
                    Text (
                        style: LABEL,
                        font_size: theme::TEXT_CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: ${
                            if game.selected_tainted() {
                                ColorToken::Tertiary
                            } else if game.read(|g| g.tainted_unlocked(g.selected_character)) {
                                ColorToken::OnSurface
                            } else {
                                ColorToken::OnSurfaceVariant
                            }
                        },
                        text: ${
                            if game.selected_tainted() {
                                i18n::TAINTED_HUD_PILL
                            } else if game.read(|g| g.tainted_unlocked(g.selected_character)) {
                                i18n::TAINTED_NORMAL
                            } else {
                                i18n::TAINTED_LOCKED_SHORT
                            }
                        }
                    ) [
                        IgnoreHitTest,
                    ]
                } on Tap { game.toggle_tainted(); }
            }
            Text (
                style: NOTE,
                width: Dimension::FULL,
                height: Dimension::px(2 * line_box(theme::TEXT_CAPTION)),
                text: ${
                    if game.selected_tainted() {
                        tainted_phrase(game.selected_character()).1
                    } else {
                        i18n::phrase(game.selected_character().def().desc)
                    }
                }
            )
            Row (
                width: Dimension::FULL,
                gap: theme::GAP_XS,
                align: AlignItems::Center,
                wrap: FlexWrap::Wrap
            ) {
                walk ${ 0..4usize } with slot by slot {
                    weapon_chip (game.clone(), slot)
                }
            }
            Row (
                width: Dimension::FULL,
                gap: theme::GAP_XS,
                wrap: FlexWrap::Wrap,
                align: AlignItems::Center,
                justify: JustifyContent::FlexStart
            ) {
                walk ${ 0..4usize } with slot by slot {
                    stat_chip (game.clone(), slot)
                }
            }
        }
    }
}

pub(crate) fn tainted_phrase(character: CharacterId) -> (Phrase, Phrase) {
    match crate::sim::tainted_kind(character) {
        crate::sim::TaintedKind::ZeroMarginIntern => {
            (i18n::TAINTED_INTERN_NAME, i18n::TAINTED_INTERN_DESC)
        }
        crate::sim::TaintedKind::MinimalistArchitect => {
            (i18n::TAINTED_ARCH_NAME, i18n::TAINTED_ARCH_DESC)
        }
        crate::sim::TaintedKind::BerserkMonk => (i18n::TAINTED_MONK_NAME, i18n::TAINTED_MONK_DESC),
        crate::sim::TaintedKind::LeverageBroker => {
            (i18n::TAINTED_BROKER_NAME, i18n::TAINTED_BROKER_DESC)
        }
        crate::sim::TaintedKind::NullGlitchEntity => {
            (i18n::TAINTED_GLITCH_NAME, i18n::TAINTED_GLITCH_DESC)
        }
        crate::sim::TaintedKind::BlueprintPm => (i18n::TAINTED_PM_NAME, i18n::TAINTED_PM_DESC),
        crate::sim::TaintedKind::GhostAssassin => {
            (i18n::TAINTED_GHOST_NAME, i18n::TAINTED_GHOST_DESC)
        }
        crate::sim::TaintedKind::ZenDuck => (i18n::TAINTED_DUCK_NAME, i18n::TAINTED_DUCK_DESC),
        crate::sim::TaintedKind::OvertimePyro => (i18n::TAINTED_PYRO_NAME, i18n::TAINTED_PYRO_DESC),
        crate::sim::TaintedKind::GcReaper => (i18n::TAINTED_GC_NAME, i18n::TAINTED_GC_DESC),
        crate::sim::TaintedKind::IronFirewall => {
            (i18n::TAINTED_FIREWALL_NAME, i18n::TAINTED_FIREWALL_DESC)
        }
        crate::sim::TaintedKind::BloodBanker => {
            (i18n::TAINTED_BLOOD_NAME, i18n::TAINTED_BLOOD_DESC)
        }
        crate::sim::TaintedKind::BountySniper => {
            (i18n::TAINTED_SNIPER_NAME, i18n::TAINTED_SNIPER_DESC)
        }
        crate::sim::TaintedKind::UnpaidClone => {
            (i18n::TAINTED_CLONE_NAME, i18n::TAINTED_CLONE_DESC)
        }
        crate::sim::TaintedKind::ZenAscetic => {
            (i18n::TAINTED_ASCETIC_NAME, i18n::TAINTED_ASCETIC_DESC)
        }
        crate::sim::TaintedKind::MidnightCrawler => {
            (i18n::TAINTED_OWL_NAME, i18n::TAINTED_OWL_DESC)
        }
        crate::sim::TaintedKind::RecursiveMacro => {
            (i18n::TAINTED_STACK_NAME, i18n::TAINTED_STACK_DESC)
        }
        crate::sim::TaintedKind::VoidDeref => (i18n::TAINTED_VOID_NAME, i18n::TAINTED_VOID_DESC),
    }
}

/// `slot`-th starting weapon of the current pick, as a small key-style chip.
/// The chip reads the model itself: a weapon id passed in as a property would
/// keep the first character's pool after the selection moves.
#[compose]
fn weapon_chip(game: model!(Game), slot: usize) -> Entity {
    ui! {
        View (
            visible: ${ slot < game.selected_character().def().start_weapons.len() },
            padding: (Dimension::px(7), Dimension::px(2)),
            align: AlignItems::Center,
            justify: JustifyContent::Center
        ) [
            Surface {
                skin: Skin::Key,
                accent: ColorToken::Primary,
            },
            IgnoreHitTest,
        ] {
            Text (
                style: CAPTION,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text: ${
                    i18n::phrase(
                        game
                            .selected_character()
                            .def()
                            .start_weapons
                            .get(slot)
                            .map_or(("", ""), |w| w.def().name),
                    )
                }
            )
        }
    }
}

/// `slot`-th starting modifier of the current pick, as a caption over a figure.
#[compose]
fn stat_chip(game: model!(Game), slot: usize) -> Entity {
    ui! {
        Column (
            visible: ${ character_mod(game.selected_character(), slot).is_some() },
            padding: (Dimension::px(8), Dimension::px(4)),
            align: AlignItems::Center
        ) [
            Surface {
                skin: Skin::Stat,
                accent: ColorToken::Primary,
            },
        ] {
            Text (
                style: CAPTION,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text: ${ i18n::phrase(mod_stat(game.selected_character(), slot).name) }
            )
            Text (
                style: FIGURE,
                font_size: theme::TEXT_BODY,
                height: Dimension::px(line_box(theme::TEXT_BODY)),
                text: ${ format_args!("{:+}", mod_value(game.selected_character(), slot)) },
                capacity: 8
            )
        }
    }
}

/// The palette at detail size.
#[compose]
fn big_swatch(palette: prop!(Palette)) -> Entity {
    ui! {
        Row (gap: 2, align: AlignItems::Center) [
            IgnoreHitTest,
        ] {
            View (style: BIG_CHIP, bg_color: ${ rgb(palette.get().primary) })
            View (style: BIG_CHIP, bg_color: ${ rgb(palette.get().secondary) })
            View (style: BIG_CHIP, bg_color: ${ rgb(palette.get().accent) })
        }
    }
}

/// Marker identifying the CharSelect seed `TextInput` so `[Set]` / `[Unpin]`
/// buttons can read or clear the active input buffer without extra models.
#[component]
struct SeedInputField;

#[event]
fn on_seed_submit(
    node: entity!(),
    _ev: event!(mirui::ui::widgets::text_editing::Submitted),
    editors: query!(TextEditing),
    game: model!(Game),
    commands: commands!(),
) {
    let Some(ed) = editors.get(node) else {
        return;
    };
    let raw = ed.read(|s| s.to_string());
    game.update(|g| {
        let _ = g.apply_seed_input(&raw);
    });
    commands.blur();
}

#[event]
fn on_seed_apply_tap(
    _ev: event!(Tap),
    fields: query!(SeedInputField, TextEditing),
    game: model!(Game),
    commands: commands!(),
) {
    let raw = fields
        .into_iter()
        .next()
        .map(|(_, ed)| ed.read(|s| s.to_string()))
        .unwrap_or_default();
    game.update(|g| {
        let _ = g.apply_seed_input(&raw);
    });
    commands.blur();
}

#[event]
fn on_seed_clear_tap(
    _ev: event!(Tap),
    fields: query!(SeedInputField, mut TextEditing),
    game: model!(Game),
    commands: commands!(),
) {
    for (_, mut ed) in fields {
        let _ = ed.set_text("");
    }
    game.clear_pinned_seed();
    commands.blur();
}

const fn kpi_bit_bonus(bit: u8) -> u16 {
    KpiProtocol(bit).score_mult_pct().saturating_sub(100)
}

fn kpi_short_name(bit: u8) -> Phrase {
    match bit {
        KpiProtocol::OTS_LOCK => Phrase::new("OTS", "3D"),
        KpiProtocol::LOAN_SHARK => Phrase::new("Debt", "高利债"),
        KpiProtocol::REFACTOR_FREEZE => Phrase::new("NoRef", "禁重构"),
        KpiProtocol::ELITE_QUOTA => Phrase::new("Elite", "全精英"),
        KpiProtocol::TEMPO_996 => Phrase::new("996", "996"),
        KpiProtocol::GLASS_KPI => Phrase::new("Glass", "脆皮"),
        _ => Phrase::new("", ""),
    }
}

fn kpi_chip_label(bit: u8, portrait: bool) -> String {
    let w = crate::ui::safe_area::current().content_width();
    if portrait {
        return format!(
            "{} +{}%",
            i18n::phrase(KpiProtocol::bit_name(bit)).get(),
            kpi_bit_bonus(bit)
        );
    }
    if w >= 800 {
        format!(
            "{} +{}%",
            i18n::phrase(KpiProtocol::bit_name(bit)).get(),
            kpi_bit_bonus(bit)
        )
    } else if w >= 520 {
        i18n::phrase(KpiProtocol::bit_name(bit)).get().to_string()
    } else {
        kpi_short_name(bit).get().to_string()
    }
}

fn kpi_summary_text(game: &GameHandle) -> String {
    let proto = game.kpi_protocol();
    let pct = proto.score_mult_pct();
    let heat = proto.heat_points();
    if proto.0 == 0 {
        format!("{pct}%")
    } else {
        format!("{pct}% · {} {heat}", i18n::KPI_HEAT.get())
    }
}

fn kpi_hint_signal(game: &GameHandle) -> Signal<(Option<u8>, Option<u8>)> {
    game.read(|g| g.ui.char_kpi_hint.clone())
}

fn kpi_desc_text(game: &GameHandle) -> String {
    let (hover, last_tap) = kpi_hint_signal(game).get();
    let focus_bit = hover
        .or_else(|| last_tap.filter(|&b| game.kpi_protocol().has(b)))
        .or_else(|| {
            KpiProtocol::BITS
                .into_iter()
                .find(|&b| game.kpi_protocol().has(b))
        });
    match focus_bit {
        Some(bit) => format!(
            "{}: {}",
            i18n::phrase(KpiProtocol::bit_name(bit)).get(),
            i18n::phrase(KpiProtocol::bit_desc(bit)).get()
        ),
        None => i18n::KPI_IDLE_HINT.get().to_string(),
    }
}

fn kpi_desc_active(game: &GameHandle) -> bool {
    kpi_hint_signal(game).get().0.is_some() || game.kpi_protocol().0 != 0
}

#[event]
fn on_kpi_chip_hover(event: event!(HoverChanged), game: model!(Game), bit: u8) {
    let sig = kpi_hint_signal(game);
    let (cur, tap) = sig.get_untracked();
    if event.hovered {
        if cur != Some(bit) {
            sig.set((Some(bit), tap));
        }
    } else if cur == Some(bit) {
        sig.set((None, tap));
    }
}

const KPI_DESC_STYLE: StylePreset<Text> = style! {
    font_size: FontSize::pixels(theme::TEXT_CAPTION),
    text_color: ColorToken::OnSurfaceVariant,
    paragraph: ParagraphStyle::new()
        .with_align(TextAlign::End)
        .with_vertical_align(TextVerticalAlign::Center)
        .with_max_lines(1)
        .with_overflow(TextOverflow::Ellipsis),
};

const KPI_DESC_START: StylePreset<Text> = style! {
    font_size: FontSize::pixels(theme::TEXT_CAPTION),
    text_color: ColorToken::OnSurfaceVariant,
    paragraph: ParagraphStyle::new()
        .with_align(TextAlign::Start)
        .with_vertical_align(TextVerticalAlign::Center)
        .with_max_lines(1)
        .with_overflow(TextOverflow::Ellipsis),
};

/// Hades-style 6-chip KPI Heat Protocol selector bar (`100%..240%`, `Heat 0..14`).
#[compose]
fn kpi_protocol_bar(game: model!(Game)) -> Entity {
    ui! {
        Column (
            width: Dimension::FULL,
            padding: @width {
                if !is_compact(width) {
                    Padding::hv_px(10, 5)
                } else if is_portrait() {
                    Padding::hv_px(8, 5)
                } else {
                    Padding::hv_px(6, 2)
                }
            },
            row_gap: @width { if is_compact(width) && !is_portrait() { 2 } else { 4 } },
            column_gap: 4,
            align: AlignItems::Stretch
        ) [
            Surface {
                skin: Skin::Well,
                accent: theme::METER_DEBT,
            },
            SurfaceTrim {
                accent_edge: Some(true),
                ..Default::default()
            },
        ] {
            // Header row: KPI Protocol title + live multiplier/heat + Clear pill + inline effect hint.
            Row (
                visible: ${ !tiny_landscape() },
                width: Dimension::FULL,
                gap: theme::GAP_XS,
                align: AlignItems::Center,
                justify: JustifyContent::SpaceBetween
            ) {
                Row (gap: 6, align: AlignItems::Center, shrink: 0) {
                    Text (
                        style: LABEL,
                        font_size: theme::TEXT_CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: theme::COIN,
                        text: ${ i18n::KPI_PROTOCOL }
                    )
                    Text (
                        style: LABEL,
                        font_size: theme::TEXT_CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: ${
                            if game.kpi_protocol().0 != 0 {
                                theme::METER_DEBT
                            } else {
                                ColorToken::OnSurfaceVariant
                            }
                        },
                        text: ${ kpi_summary_text(&game) },
                        capacity: 24
                    )
                    View (
                        visible: ${ game.kpi_protocol().0 != 0 },
                        height: Dimension::px(18),
                        padding: Padding::hv_px(6, 0),
                        align: AlignItems::Center,
                        justify: JustifyContent::Center
                    ) [
                        Surface {
                            skin: Skin::Quiet,
                            accent: theme::COIN,
                        },
                        InteractionFeedback,
                    ] {
                        Text (
                            style: CAPTION,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text_color: theme::COIN,
                            text: ${ i18n::KPI_CLEAR }
                        ) [
                            IgnoreHitTest,
                        ]
                    } on Tap {
                        let sig = kpi_hint_signal(&game);
                        let (cur, _) = sig.get_untracked();
                        sig.set((cur, None));
                        game.clear_kpi_protocol();
                    }
                }
                Text (
                    visible: ${ !is_portrait() && crate::ui::safe_area::current().content_width() >= 600 },
                    grow: 1,
                    min_width: 0,
                    style: KPI_DESC_STYLE,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ${
                        if kpi_desc_active(&game) {
                            ColorToken::OnSurface
                        } else {
                            ColorToken::OnSurfaceVariant
                        }
                    },
                    text: ${ kpi_desc_text(&game) },
                    capacity: 96
                )
            }
            kpi_chips_wide (game.clone())
            kpi_chips_portrait (game.clone())
        }
    }
}

/// Single-row 6-chip KPI selector for desktop & landscape phones.
#[compose]
fn kpi_chips_wide(game: model!(Game)) -> Entity {
    ui! {
        Row (
            visible: ${ !is_portrait() },
            width: Dimension::FULL,
            gap: 4,
            align: AlignItems::Center
        ) {
            Text (
                visible: ${ tiny_landscape() },
                style: LABEL,
                font_size: theme::TEXT_CAPTION,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                shrink: 0,
                text_color: ${ if game.kpi_protocol().0 != 0 { theme::METER_DEBT } else { theme::COIN } },
                text: ${
                    let proto = game.kpi_protocol();
                    if proto.0 == 0 {
                        String::from("KPI")
                    } else {
                        format!("+{}%", proto.score_mult_pct().saturating_sub(100))
                    }
                },
                capacity: 12
            )
            walk ${ KpiProtocol::BITS } with bit by bit {
                kpi_protocol_chip (game.clone(), bit, false)
            }
        }
    }
}

/// 2x3 KPI chip grid + effect subline for portrait phones (`390x844`).
#[compose]
fn kpi_chips_portrait(game: model!(Game)) -> Entity {
    ui! {
        Column (
            visible: ${ is_portrait() },
            width: Dimension::FULL,
            row_gap: 4,
            column_gap: 4,
            align: AlignItems::Stretch
        ) {
            Row (width: Dimension::FULL, gap: 4, align: AlignItems::Center) {
                walk ${ 0..3usize } with idx by idx {
                    kpi_protocol_chip (game.clone(), KpiProtocol::BITS[idx], true)
                }
            }
            Row (width: Dimension::FULL, gap: 4, align: AlignItems::Center) {
                walk ${ 3..6usize } with idx by idx {
                    kpi_protocol_chip (game.clone(), KpiProtocol::BITS[idx], true)
                }
            }
            Text (
                width: Dimension::FULL,
                style: KPI_DESC_START,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text_color: ${
                    if kpi_desc_active(&game) {
                        ColorToken::OnSurface
                    } else {
                        ColorToken::OnSurfaceVariant
                    }
                },
                text: ${ kpi_desc_text(&game) },
                capacity: 96
            )
        }
    }
}

const KPI_CHIP_TEXT: StylePreset<Text> = style! {
    font_size: FontSize::pixels(theme::TEXT_CAPTION),
    text_color: ColorToken::OnSurface,
    paragraph: ParagraphStyle::new()
        .with_align(TextAlign::Center)
        .with_vertical_align(TextVerticalAlign::Center)
        .with_max_lines(1)
        .with_overflow(TextOverflow::Ellipsis),
};

/// One toggleable crimson/gold Plan-B KPI Protocol modifier chip.
#[compose]
fn kpi_protocol_chip(game: model!(Game), bit: u8, portrait: bool) -> Entity {
    ui! {
        Surface (
            skin: ${ if game.kpi_protocol().has(bit) { Skin::CardSelected } else { Skin::Quiet } },
            accent: ${ if game.kpi_protocol().has(bit) { theme::METER_DEBT } else { theme::EDGE_SOFT } },
            grow: 1,
            min_width: 0,
            height: ${ Dimension::px(if portrait { 24 } else if tiny_landscape() { 18 } else { 22 }) },
            padding: Padding::hv_px(4, 0),
            align: AlignItems::Center,
            justify: JustifyContent::Center
        ) [
            SurfaceTrim {
                accent_edge: Some(true),
                ..Default::default()
            },
            InteractionFeedback,
        ] {
            Text (
                style: KPI_CHIP_TEXT,
                width: Dimension::FULL,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text_color: ${ if game.kpi_protocol().has(bit) { theme::COIN } else { ColorToken::OnSurfaceVariant } },
                text: ${ kpi_chip_label(bit, portrait) },
                capacity: 32
            ) [
                IgnoreHitTest,
            ]
        }
            on HoverChanged(on_kpi_chip_hover::callback(game.clone(), bit))
            on Tap {
                let sig = kpi_hint_signal(&game);
                let (cur, _) = sig.get_untracked();
                sig.set((cur, Some(bit)));
                game.toggle_kpi_protocol(bit);
            }
    }
}

/// Danger switch + optional inline Seed input/badge row.
#[compose]
fn danger_switch(game: model!(Game)) -> Entity {
    ui! {
        Row (
            gap: theme::GAP_MD,
            wrap: FlexWrap::Wrap,
            align: AlignItems::Center,
            justify: JustifyContent::Center
        ) {
            Row (gap: theme::GAP_SM, align: AlignItems::Center) {
                Text (
                    style: CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text: ${ i18n::DANGER }
                )
                View (visible: @width { !is_compact(width) }) {
                    prompt_cap (game.clone(), PROMPT_TAB_PREV)
                }
                View (padding: Padding::px(3)) [
                    Surface {
                        skin: Skin::Well,
                        accent: ColorToken::Primary,
                    },
                ] {
                    Row (gap: 3) {
                        walk ${ 0..=5u8 } with level by level {
                            danger_segment (game.clone(), level)
                        }
                    }
                }
                View (visible: @width { !is_compact(width) }) {
                    prompt_cap (game.clone(), PROMPT_TAB_NEXT)
                }
            }
            // Inline 40-bit seed entry (wide desktop, tall portrait, and compact landscape >= 520px).
            Row (
                visible: @width {
                    !is_compact(width) || is_portrait()
                        || crate::ui::safe_area::current().content_width() >= 520
                        || game.pinned_seed().is_some() || game.seed_error()
                },
                gap: theme::GAP_XS,
                align: AlignItems::Center
            ) {
                Text (
                    style: CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ${
                        if game.seed_error() {
                            ColorToken::Error
                        } else if game.pinned_seed().is_some() {
                            theme::COIN
                        } else {
                            ColorToken::OnSurfaceVariant
                        }
                    },
                    text: ${ if game.pinned_seed().is_some() { i18n::SEED_PINNED } else { i18n::SEED_LABEL } }
                )
                TextInput (
                    visible: @width {
                        !is_compact(width) || is_portrait()
                            || crate::ui::safe_area::current().content_width() >= 520
                    },
                    capacity: 96,
                    preedit_capacity: 64,
                    width: @width { pick(width, Dimension::px(116), Dimension::px(148)) },
                    height: Dimension::px(26),
                    font_size: theme::TEXT_CAPTION,
                    bg_color: ColorToken::SurfaceVariant,
                    border_width: 1,
                    border_color: ${ if game.seed_error() { ColorToken::Error } else { ColorToken::Outline } },
                    border_radius: 0
                ) [
                    SeedInputField,
                    Placeholder::new("XXXX-XXXX / ?seed="),
                ] on TextEditing::Submitted(on_seed_submit::callback(game.clone()))
                View (
                    visible: @width {
                        !is_compact(width) || is_portrait()
                            || crate::ui::safe_area::current().content_width() >= 520
                    },
                    height: Dimension::px(26),
                    padding: Padding::hv_px(8, 0),
                    align: AlignItems::Center,
                    justify: JustifyContent::Center
                ) [
                    Surface {
                        skin: Skin::Secondary,
                        accent: ColorToken::Primary,
                    },
                    InteractionFeedback,
                ] {
                    Text (
                        style: LABEL,
                        font_size: theme::TEXT_CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text: ${ i18n::SEED_APPLY }
                    ) [
                        IgnoreHitTest,
                    ]
                } on Tap(on_seed_apply_tap::callback(game.clone()))
                View (
                    visible: ${ game.seed_error() },
                    height: Dimension::px(24),
                    padding: Padding::hv_px(6, 0),
                    align: AlignItems::Center,
                    justify: JustifyContent::Center
                ) [
                    Surface {
                        skin: Skin::Badge,
                        accent: ColorToken::Error,
                    },
                    SurfaceTrim {
                        accent_edge: Some(true),
                        ..Default::default()
                    },
                    IgnoreHitTest,
                ] {
                    Text (
                        style: LABEL,
                        font_size: theme::TEXT_CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: ColorToken::Error,
                        text: ${ i18n::SEED_INVALID }
                    )
                }
                Row (
                    visible: ${ game.pinned_seed().is_some() },
                    gap: 4,
                    align: AlignItems::Center
                ) {
                    Text (
                        style: LABEL,
                        font_size: theme::TEXT_CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: theme::COIN,
                        text: ${ game.pinned_seed().map(crate::sim::seed::format_seed_code).unwrap_or_default() },
                        capacity: 24
                    )
                    View (
                        height: Dimension::px(24),
                        padding: Padding::hv_px(7, 0),
                        align: AlignItems::Center,
                        justify: JustifyContent::Center
                    ) [
                        Surface {
                            skin: Skin::Quiet,
                            accent: theme::COIN,
                        },
                        InteractionFeedback,
                    ] {
                        Text (
                            style: CAPTION,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text_color: theme::COIN,
                            text: ${ i18n::SEED_CLEAR }
                        ) [
                            IgnoreHitTest,
                        ]
                    } on Tap(on_seed_clear_tap::callback(game.clone()))
                }
            }
        }
    }
}

#[compose]
fn danger_segment(game: model!(Game), level: u8) -> Entity {
    ui! {
        Surface (
            skin: ${ if game.danger() == level { Skin::Primary } else { Skin::Key } },
            accent: ColorToken::Primary,
            width: Dimension::px(SEGMENT_W),
            height: @width {
                if !is_compact(width) {
                    Dimension::px(28)
                } else if is_portrait() {
                    Dimension::px(34)
                } else if crate::ui::safe_area::current().content_height() < 260 {
                    Dimension::px(22)
                } else {
                    Dimension::px(26)
                }
            },
            align: AlignItems::Center,
            justify: JustifyContent::Center
        ) [
            InteractionFeedback,
        ] {
            Text (
                style: LABEL,
                font_size: theme::TEXT_CAPTION,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text_color: ${
                    if game.danger() == level {
                        ColorToken::OnPrimary
                    } else {
                        ColorToken::OnSurfaceVariant
                    }
                },
                text: ${ format_args!("{level}") },
                capacity: 4
            )
        } on Tap { game.set_danger(level); }
    }
}

/// Back and confirm, centred as a pair; each button keeps its label on its own
/// axis by balancing the key cap with a spacer of the same width. Shared with
/// weapon select, which ends on the same pair.
#[compose]
pub(crate) fn actions(game: model!(Game)) -> Entity {
    ui! {
        Row (gap: theme::GAP_MD, align: AlignItems::Center, justify: JustifyContent::Center) {
            View (
                width: @width {
                    if !is_compact(width) {
                        Dimension::px(ACTION_W_WIDE)
                    } else if is_portrait() {
                        Dimension::px(ACTION_W_PORTRAIT)
                    } else {
                        Dimension::px(ACTION_W_COMPACT)
                    }
                },
                height: @width {
                    if !is_compact(width) {
                        Dimension::px(ACTION_H_WIDE)
                    } else if is_portrait() {
                        Dimension::px(ACTION_H_PORTRAIT)
                    } else if crate::ui::safe_area::current().content_height() < 260 {
                        Dimension::px(24)
                    } else {
                        Dimension::px(ACTION_H_COMPACT)
                    }
                }
            ) [
                Surface {
                    skin: Skin::Secondary,
                    accent: ColorToken::Primary,
                },
                InteractionFeedback,
            ] {
                Row (width: Dimension::FULL, height: Dimension::FULL, align: AlignItems::Center) {
                    View (
                        visible: ${ game.input_mode() != InputMode::Touch },
                        width: Dimension::px(KEY_SLOT_W),
                        height: Dimension::px(1)
                    )
                    Text (
                        grow: 1,
                        style: LABEL,
                        font_size: @width {
                            if !is_compact(width) || is_portrait() {
                                FontSize::pixels(theme::TEXT_BODY)
                            } else {
                                FontSize::pixels(theme::TEXT_CAPTION)
                            }
                        },
                        height: Dimension::px(line_box(theme::TEXT_BODY)),
                        text: ${ i18n::BACK }
                    )
                    View (
                        visible: ${ game.input_mode() != InputMode::Touch },
                        width: Dimension::px(KEY_SLOT_W),
                        height: Dimension::px(20),
                        align: AlignItems::Center,
                        justify: JustifyContent::Center
                    ) {
                        prompt_cap (game.clone(), PROMPT_BACK)
                    }
                }
            } on Tap { game.back(); }
            View (
                width: @width {
                    if !is_compact(width) {
                        Dimension::px(ACTION_W_WIDE)
                    } else if is_portrait() {
                        Dimension::px(ACTION_W_PORTRAIT)
                    } else {
                        Dimension::px(ACTION_W_COMPACT)
                    }
                },
                height: @width {
                    if !is_compact(width) {
                        Dimension::px(ACTION_H_WIDE)
                    } else if is_portrait() {
                        Dimension::px(ACTION_H_PORTRAIT)
                    } else if crate::ui::safe_area::current().content_height() < 260 {
                        Dimension::px(24)
                    } else {
                        Dimension::px(ACTION_H_COMPACT)
                    }
                }
            ) [
                Surface {
                    skin: Skin::Primary,
                    accent: ColorToken::Primary,
                },
                InteractionFeedback,
            ] {
                Row (width: Dimension::FULL, height: Dimension::FULL, align: AlignItems::Center) {
                    View (
                        visible: ${ game.input_mode() != InputMode::Touch },
                        width: Dimension::px(KEY_SLOT_W),
                        height: Dimension::px(1)
                    )
                    Text (
                        grow: 1,
                        style: LABEL,
                        font_size: @width {
                            if !is_compact(width) || is_portrait() {
                                FontSize::pixels(theme::TEXT_BODY)
                            } else {
                                FontSize::pixels(theme::TEXT_CAPTION)
                            }
                        },
                        height: Dimension::px(line_box(theme::TEXT_BODY)),
                        text_color: ColorToken::OnPrimary,
                        text: ${ i18n::CONFIRM }
                    )
                    View (
                        visible: ${ game.input_mode() != InputMode::Touch },
                        width: Dimension::px(KEY_SLOT_W),
                        height: Dimension::px(20),
                        align: AlignItems::Center,
                        justify: JustifyContent::Center
                    ) {
                        prompt_cap_on_primary (game.clone(), PROMPT_CONFIRM)
                    }
                }
            } on Tap { game.confirm(); }
        }
    }
}

/// Width the grid can lay cards into: the container's box less its own inset.
/// `@width` reports the outer box, so the padding has to come off here.
pub(crate) fn inner_width(width: Fixed) -> Fixed {
    width - Fixed::from_int(2 * pick(width, HALO_INSET, 0))
}

/// 0.0 before a card's turn in the entrance deal, easing to 1.0 once it has
/// settled. Shared with weapon select, which deals its four cards the same way.
pub(crate) fn deal_progress(game: &GameHandle, slot: u8) -> Fixed {
    let since = game
        .clock_ms()
        .saturating_sub(game.screen_ms())
        .saturating_sub(u64::from(slot) * STAGGER_MS);
    let t = Fixed::from_ratio(since.min(DEAL_MS) as i32, DEAL_MS as i32);
    let inv = Fixed::ONE - t;
    Fixed::ONE - inv * inv
}

/// Scale a card has reached in the deal: it pops from slightly small to size.
/// The surface painters ignore a widget's opacity, so the deal reads through
/// position and scale instead of a fade.
pub(crate) fn deal_scale(game: &GameHandle, slot: u8) -> Fixed {
    Fixed::ONE - (Fixed::ONE - deal_progress(game, slot)) * Fixed::from_ratio(14, 100)
}

/// Pointer offset for a layer: the pointer's distance from the screen centre,
/// scaled by `depth` and clamped, so nothing drifts out of its place. Reads the
/// clock as well because the pointer is not an observed field.
pub(crate) fn parallax(game: &GameHandle, depth: i32) -> (Fixed, Fixed) {
    let _ = game.clock_ms();
    let (x, y, vp, present) = game.read(|state| {
        (
            state.input.pointer[0],
            state.input.pointer[1],
            state.input.viewport,
            state.input.pointer_present,
        )
    });
    if !present {
        return (Fixed::ZERO, Fixed::ZERO);
    }
    let half_w = (vp[0] / 2).max(Fixed::ONE);
    let half_h = (vp[1] / 2).max(Fixed::ONE);
    let dx = ((x - half_w) / half_w).clamp(-Fixed::ONE, Fixed::ONE);
    let dy = ((y - half_h) / half_h).clamp(-Fixed::ONE, Fixed::ONE);
    (dx * Fixed::from_int(depth), dy * Fixed::from_int(depth))
}

fn mod_stat(character: CharacterId, slot: usize) -> &'static crate::data::StatMeta {
    character_mod(character, slot).map_or(Stat::MaxHp.meta(), |(stat, _)| stat.meta())
}

fn mod_value(character: CharacterId, slot: usize) -> i32 {
    character_mod(character, slot).map_or(0, |(_, value)| value)
}
