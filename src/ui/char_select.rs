//! Character select: a grid of character cards, a read-out for the selected
//! one, the danger selector and back / confirm.

use mirui::prelude::*;
use mirui::ui::IgnoreHitTest;
use mirui::ui::widgets::{Button, Text};

use crate::data::{CharacterId, Stat};
use crate::i18n;
use crate::model::{Game, Screen};
use crate::theme;
use crate::ui::widgets::{
    ACTIONS, BTN_NEUTRAL, BTN_PRIMARY, BTN_QUIET, CARD_BODY, CARD_BUTTON, CARD_HEAD, CARD_NAME,
    CARD_NOTE, CHIP, DETAIL, GRID, NOTE, PAGE, SECTION_LABEL, STAT_LABEL, STAT_VALUE, TITLE,
    card_width, character_mod, control_height, digit_cap, gap, grid_height, is_compact, key_cap,
    pad, pick, swatch, title_size,
};

/// Cards per grid row. Ten characters fill two rows at either size.
const PER_ROW: i32 = 5;
const ROWS: i32 = 2;
/// Card height at each size; the grid declares the matching total.
const CARD_H_COMPACT: i32 = 40;
const CARD_H_WIDE: i32 = 72;

#[compose]
pub fn char_select(game: model!(Game)) -> Entity {
    ui! {
        Column (
            visible: ${ game.screen() == Screen::CharSelect },
            style: PAGE,
            container: true,
            padding: @width { pad(width, 6, 24) },
            row_gap: @width { gap(width, 4, 16) },
            column_gap: @width { gap(width, 4, 16) }
        ) {
            Text (
                style: TITLE,
                font_size: @width { title_size(width) },
                text: ${ i18n::CHOOSE_CHARACTER }
            )
            Row (
                style: GRID,
                container: true,
                height: @width { grid_height(ROWS, pick(width, CARD_H_COMPACT, CARD_H_WIDE)) }
            ) {
                walk ${ CharacterId::ALL.iter().enumerate() } with entry by entry.0 {
                    character_card (game.clone(), *entry.1, entry.0 as u8)
                }
            }
            character_detail (game.clone())
            Row (style: ACTIONS) {
                Text (style: SECTION_LABEL, text: ${ i18n::DANGER })
                walk ${ 0..=5u8 } with level by level {
                    Button (
                        style: BTN_QUIET,
                        width: 28,
                        text: ${ format_args!("{level}") },
                        capacity: 4,
                        normal_color: ${ if game.danger() == level { ColorToken::Primary } else { theme::CARD_MUTED } },
                        text_color: ${ if game.danger() == level { ColorToken::OnPrimary } else { ColorToken::OnSurfaceVariant } }
                    ) on Tap { game.set_danger(level); }
                }
            }
            Row (style: ACTIONS) {
                Button (
                    style: BTN_NEUTRAL,
                    height: @width { control_height(width) },
                    text: ${ i18n::BACK }
                ) on Tap { game.back(); }
                key_cap ("Esc")
                Button (
                    style: BTN_PRIMARY,
                    height: @width { control_height(width) },
                    text: ${ i18n::CONFIRM }
                ) on Tap { game.confirm(); }
                key_cap ("Enter")
            }
        }
    }
}

/// One character card: palette swatch, key cap, name and trait.
#[compose]
fn character_card(game: model!(Game), character: CharacterId, slot: u8) -> Entity {
    let def = character.def();
    ui! {
        Button (
            style: CARD_BUTTON,
            width: @width { card_width(width, PER_ROW) },
            height: @width { pick(width, CARD_H_COMPACT, CARD_H_WIDE) },
            border_width: 2,
            border_color: ${ if game.selected_character() == character { ColorToken::Primary } else { theme::EDGE } },
            normal_color: ${ if game.selected_character() == character { theme::CARD_SELECTED } else { theme::CARD } }
        ) {
            Column (
                style: CARD_BODY,
                padding: @width { pad(width, 4, 8) },
                row_gap: @width { gap(width, 2, 4) },
                column_gap: @width { gap(width, 2, 4) }
            ) [IgnoreHitTest] {
                Row (style: CARD_HEAD) {
                    swatch (def.look.palette())
                    digit_cap (slot + 1)
                }
                Text (
                    style: CARD_NAME,
                    font_size: @width { pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY) },
                    text: ${ i18n::phrase(def.name) }
                )
                Text (
                    style: CARD_NOTE,
                    visible: @width { !is_compact(width) },
                    text: ${ i18n::phrase(def.trait_id.name()) }
                )
            }
        } on Tap { game.select_character(character); }
    }
}

/// Read-out for the selected character: name, trait, flavour line and the
/// stat modifiers it starts with. Collapses to the flavour line when compact.
#[compose]
fn character_detail(game: model!(Game)) -> Entity {
    ui! {
        Row (style: DETAIL, padding: @width { pad(width, 4, 10) }) {
            Row (gap: 8, align: AlignItems::Center, visible: @width { !is_compact(width) }) {
                swatch (${ game.selected_character().def().look.palette() })
                Text (
                    style: CARD_NAME,
                    font_size: theme::TEXT_TITLE,
                    text: ${ i18n::phrase(game.selected_character().def().name) }
                )
                Text (
                    style: NOTE,
                    text: ${ i18n::phrase(game.selected_character().def().trait_id.name()) }
                )
            }
            Text (
                style: NOTE,
                grow: 1,
                text: ${ i18n::phrase(game.selected_character().def().desc) }
            )
            Row (gap: 4, align: AlignItems::Center, visible: @width { !is_compact(width) }) {
                walk ${ 0..4usize } with slot by slot {
                    character_mod_chip (game.clone(), slot)
                }
            }
        }
    }
}

/// `slot`-th starting modifier of the selected character as a chip.
#[compose]
fn character_mod_chip(game: model!(Game), slot: usize) -> Entity {
    ui! {
        Row (
            style: CHIP,
            visible: ${ character_mod(game.selected_character(), slot).is_some() }
        ) {
            Text (style: STAT_LABEL, grow: 0, text: ${ i18n::phrase(mod_stat(game.selected_character(), slot).name) })
            Text (
                style: STAT_VALUE,
                text: ${ format_args!("{}", mod_value(game.selected_character(), slot)) },
                capacity: 8
            )
        }
    }
}

fn mod_stat(character: CharacterId, slot: usize) -> &'static crate::data::StatMeta {
    character_mod(character, slot).map_or(Stat::MaxHp.meta(), |(stat, _)| stat.meta())
}

fn mod_value(character: CharacterId, slot: usize) -> i32 {
    character_mod(character, slot).map_or(0, |(_, value)| value)
}
