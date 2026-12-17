//! Weapon select: a card per starting weapon of the chosen character, over the
//! menu backdrop.
//!
//! Layout stays on `Column` / `Row` / `View`; every box wears a [`Surface`] in
//! its bracket list, so what a thing is (card, button) decides how it is lit
//! and nothing here writes a colour or a shadow.

use mirui::prelude::*;
use mirui::ui::widgets::Text;
use mirui::ui::{IgnoreHitTest, InteractionFeedback};

use crate::data::{Stat, WeaponId};
use crate::i18n;
use crate::input::InputMode;
use crate::model::{Game, GameHandle, Screen};
use crate::theme;
use crate::ui::char_select::{actions, deal_progress, deal_scale, inner_width, parallax};
use crate::ui::live::Pulse;
use crate::ui::surface::{Backdrop, Skin, Surface};
use crate::ui::widgets::{
    CARD_NAME, CARD_NOTE, STAT_LABEL, STAT_VALUE, SUBTITLE, TITLE, card_width, digit_cap, gap,
    grid_height, is_compact, is_portrait, line_box, pad, pick, swatch, tier_pips, title_size,
    weapon_damage, weapon_range,
};
use crate::view::menu::{CardEntry, CardSlot, SlotEntryData, card_model_fitted};
use crate::view::models::EntryKind;

/// Every run starts its first weapon at tier I.
const STARTER_TIER: u8 = 1;
/// Cards per grid row: one row of four on a desktop viewport, two rows of two
/// at the headless size.
const PER_ROW_WIDE: i32 = 4;
const PER_ROW_COMPACT: i32 = 2;
/// Rows the compact grid needs for the largest starting pool.
const ROWS_COMPACT: i32 = 2;
/// Card height at each size: head, name, two-line note and the two stat rows
/// at the wide size; head, name and the damage row at the compact size.
const CARD_H_COMPACT: i32 = 64;
const CARD_H_PORTRAIT: i32 = 148;
const CARD_H_WIDE: i32 = 142;
/// How far a card rises into place during the entrance deal.
const DEAL_RISE: i32 = 8;
/// Parallax depth of the card field.
const PARALLAX_GRID: i32 = 2;
/// Compact inset that keeps a selected card's halo inside the page margin.
const HALO_INSET: i32 = 10;
/// The weapon's model slot on a card at each size, and where it sits.
const SLOT_WIDE: i32 = 54;
const SLOT_PORTRAIT: i32 = 42;
const SLOT_COMPACT: i32 = 24;
const SLOT_LEFT_WIDE: i32 = 8;
const SLOT_LEFT_PORTRAIT: i32 = 6;
const SLOT_LEFT_COMPACT: i32 = 3;
/// Where the text column starts: clear of the slot and a gap.
const TEXT_LEFT_WIDE: i32 = SLOT_LEFT_WIDE + SLOT_WIDE + 6;
const TEXT_LEFT_PORTRAIT: i32 = SLOT_LEFT_PORTRAIT + SLOT_PORTRAIT + 6;
const TEXT_LEFT_COMPACT: i32 = SLOT_LEFT_COMPACT + SLOT_COMPACT + 3;

fn weapon_card_h(width: Fixed) -> i32 {
    if !is_compact(width) {
        CARD_H_WIDE
    } else if is_portrait() {
        CARD_H_PORTRAIT
    } else {
        CARD_H_COMPACT
    }
}

fn weapon_model_frame() -> [i32; 3] {
    let area = crate::ui::safe_area::current();
    let width = Fixed::from_int(area.content_width());
    if !is_compact(width) {
        [SLOT_WIDE, SLOT_LEFT_WIDE, (CARD_H_WIDE - SLOT_WIDE) / 2]
    } else if area.portrait() {
        [
            SLOT_PORTRAIT,
            SLOT_LEFT_PORTRAIT,
            (CARD_H_PORTRAIT - SLOT_PORTRAIT) / 2,
        ]
    } else {
        [
            SLOT_COMPACT,
            SLOT_LEFT_COMPACT,
            (CARD_H_COMPACT - SLOT_COMPACT) / 2,
        ]
    }
}

/// A card's padding: the text column starts to the right of the model slot.
fn card_padding(width: Fixed) -> Padding {
    if !is_compact(width) {
        Padding {
            top: Dimension::px(10),
            right: Dimension::px(10),
            bottom: Dimension::px(10),
            left: Dimension::px(TEXT_LEFT_WIDE),
        }
    } else if is_portrait() {
        Padding {
            top: Dimension::px(8),
            right: Dimension::px(8),
            bottom: Dimension::px(8),
            left: Dimension::px(TEXT_LEFT_PORTRAIT),
        }
    } else {
        Padding {
            top: Dimension::px(4),
            right: Dimension::px(4),
            bottom: Dimension::px(4),
            left: Dimension::px(TEXT_LEFT_COMPACT),
        }
    }
}

/// Whether the starter weapon cards are on screen.
fn weapon_select_live(game: &Game) -> bool {
    game.screen == Screen::WeaponSelect
}

/// The starter weapon a card slot shows, lit while it is the screen's pick.
fn starter_slot(game: &Game, slot: u8) -> Option<SlotEntryData> {
    let pool = game.selected_character.def().start_weapons;
    let weapon = pool.get(usize::from(slot)).copied()?;
    Some(SlotEntryData {
        kind: EntryKind::Weapon(weapon),
        tier: STARTER_TIER,
        met: true,
        picked: game.selected_weapon == weapon,
    })
}

#[compose]
pub fn weapon_select(game: model!(Game)) -> Entity {
    ui! {
        View (
            visible: ${ game.screen() == Screen::WeaponSelect },
            width: Dimension::FULL,
            height: Dimension::FULL
        ) {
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
                padding: @width { pad(width, 12, 24) },
                row_gap: @width {
                    if !is_compact(width) || is_portrait() {
                        Dimension::px(14)
                    } else {
                        Dimension::px(4)
                    }
                },
                column_gap: @width { gap(width, 4, 12) },
                container: true
            ) {
                Column (align: AlignItems::Center, row_gap: 4, column_gap: 4) {
                    Text (
                        style: TITLE,
                        font_size: @width { title_size(width) },
                        height: @width { Dimension::px(line_box(title_size(width))) },
                        text: ${ i18n::CHOOSE_WEAPON }
                    )
                    Text (
                        style: SUBTITLE,
                        visible: @width { !is_compact(width) || is_portrait() },
                        font_size: @width { pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY) },
                        height: @width { Dimension::px(line_box(pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY))) },
                        text: ${ i18n::phrase(game.selected_character().def().name) }
                    )
                }
                Row (
                    width: Dimension::FULL,
                    wrap: FlexWrap::Wrap,
                    row_gap: @width { gap(width, theme::GAP_SM, theme::GAP_SM) },
                    column_gap: @width { gap(width, theme::GAP_XS, theme::GAP_SM) },
                    padding: @width { Padding::hv_px(pick(width, HALO_INSET, 0), 0) },
                    align: AlignItems::Stretch,
                    justify: JustifyContent::Center,
                    height: @width {
                        if is_compact(width) {
                            grid_height(ROWS_COMPACT, weapon_card_h(width))
                        } else {
                            Dimension::Auto
                        }
                    },
                    translate_x: ${ parallax(&game, PARALLAX_GRID).0 },
                    translate_y: ${ parallax(&game, PARALLAX_GRID).1 },
                    container: true
                ) {
                    walk ${ 0..game.selected_character().def().start_weapons.len() } with slot by slot {
                        weapon_card (game.clone(), slot)
                    }
                }
                actions (game.clone())
            }
        }
    }
}

/// One starter weapon card: the selected and resting skins share this fixed
/// box, so choosing a weapon re-lights the card without moving anything.
#[compose]
fn weapon_card(game: model!(Game), slot: usize) -> Entity {
    ui! {
        View (
            width: @width { card_width(inner_width(width), pick(width, PER_ROW_COMPACT, PER_ROW_WIDE)) },
            height: @width { Dimension::px(weapon_card_h(width)) },
            translate_y: ${ Fixed::from_int(DEAL_RISE) * (Fixed::ONE - deal_progress(&game, slot as u8)) },
            scale_x: ${ deal_scale(&game, slot as u8) },
            scale_y: ${ deal_scale(&game, slot as u8) }
        ) [
            CardSlot {
                slot: slot as u8,
                live: weapon_select_live,
            },
            CardEntry {
                slot: slot as u8,
                resolve: starter_slot,
            },
        ] {
            View (
                visible: ${ game.selected_weapon() == slot_weapon(&game, slot) },
                width: Dimension::FULL,
                height: Dimension::FULL,
                padding: @width { card_padding(width) },
                align: AlignItems::Stretch
            ) [
                Surface { skin: Skin::CardSelected, accent: ColorToken::Primary },
                Pulse { game: game.clone(), accent: ColorToken::Primary, period_ms: 2400 },
                InteractionFeedback,
            ] on Tap { game.select_weapon(slot_weapon(&game, slot)); } {
                weapon_card_body (game.clone(), slot)
            }
            View (
                visible: ${ game.selected_weapon() != slot_weapon(&game, slot) },
                width: Dimension::FULL,
                height: Dimension::FULL,
                padding: @width { card_padding(width) },
                align: AlignItems::Stretch
            ) [
                Surface { skin: Skin::Card, accent: ColorToken::Primary },
                InteractionFeedback,
            ] on Tap { game.select_weapon(slot_weapon(&game, slot)); } {
                weapon_card_body (game.clone(), slot)
            }
            // The skins above paint over earlier children, so the model slot
            // comes last and sits on top of whichever variant is showing.
            card_model_fitted (
                game.clone(),
                slot as u8,
                Some(starter_slot),
                ${ weapon_model_frame() }
            )
        }
    }
}

/// Card content: palette and tier on the head row, then the name, the weapon's
/// own description and the damage / reach it starts with.
#[compose]
fn weapon_card_body(game: model!(Game), slot: usize) -> Entity {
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
                width: Dimension::FULL,
                height: Dimension::px(20),
                align: AlignItems::Center,
                justify: JustifyContent::SpaceBetween
            ) {
                Row (gap: theme::GAP_SM, align: AlignItems::Center) {
                    swatch (${ slot_weapon(&game, slot).def().look.palette() })
                    tier_pips (STARTER_TIER)
                }
                View (visible: ${ game.input_mode() == InputMode::Keyboard }) {
                    digit_cap (slot as u8 + 1)
                }
            }
            Text (
                style: CARD_NAME,
                font_size: @width {
                    if !is_compact(width) || is_portrait() {
                        FontSize::pixels(theme::TEXT_BODY)
                    } else {
                        FontSize::pixels(theme::TEXT_CAPTION)
                    }
                },
                height: @width {
                    Dimension::px(
                        line_box(
                            if !is_compact(width) || is_portrait() {
                                theme::TEXT_BODY
                            } else {
                                theme::TEXT_CAPTION
                            },
                        ),
                    )
                },
                text: ${ i18n::phrase(slot_weapon(&game, slot).def().name) }
            )
            Text (
                style: CARD_NOTE,
                visible: @width { !is_compact(width) || is_portrait() },
                height: Dimension::px(2 * line_box(theme::TEXT_CAPTION)),
                text: ${ i18n::phrase(slot_weapon(&game, slot).def().desc) }
            )
            Row (width: Dimension::FULL, align: AlignItems::Center) {
                Text (
                    style: STAT_LABEL,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text: ${ i18n::phrase(Stat::Damage.meta().name) }
                )
                Text (
                    style: STAT_VALUE,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text: ${ format_args!("{}", weapon_damage(slot_weapon(& game, slot), STARTER_TIER)) },
                    capacity: 8
                )
            }
            Row (
                width: Dimension::FULL,
                align: AlignItems::Center,
                visible: @width { !is_compact(width) || is_portrait() }
            ) {
                Text (
                    style: STAT_LABEL,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text: ${ i18n::phrase(Stat::Range.meta().name) }
                )
                Text (
                    style: STAT_VALUE,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text: ${ format_args!("{}", weapon_range(slot_weapon(& game, slot))) },
                    capacity: 8
                )
            }
        }
    }
}

/// The weapon a slot offers. Read through the model rather than passed in, so
/// a keyed walk row follows a change of character.
fn slot_weapon(game: &GameHandle, slot: usize) -> WeaponId {
    let pool = game.selected_character().def().start_weapons;
    pool.get(slot).copied().unwrap_or(pool[0])
}
