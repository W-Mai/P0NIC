//! Weapon select: a card per starting weapon of the chosen character.

use mirui::prelude::*;
use mirui::ui::IgnoreHitTest;
use mirui::ui::widgets::{Button, Text};

use crate::data::{Stat, WeaponId};
use crate::i18n;
use crate::model::{Game, GameHandle, Screen};
use crate::theme;
use crate::ui::widgets::{
    ACTIONS, BTN_NEUTRAL, BTN_PRIMARY, CARD_BODY, CARD_BUTTON, CARD_HEAD, CARD_NAME, CARD_NOTE,
    GRID, PAGE, STAT_LABEL, STAT_VALUE, SUBTITLE, TITLE, card_height_when_compact, card_width,
    control_height, digit_cap, gap, grid_height_when_compact, is_compact, key_cap, pad, pick,
    swatch, tier_pips, title_size, weapon_damage, weapon_range,
};

/// Every run starts its first weapon at tier I.
const STARTER_TIER: u8 = 1;
/// Cards per grid row: one row of four on a desktop viewport, two rows of two
/// at the headless size, where a weapon name no longer fits four abreast.
const PER_ROW_WIDE: i32 = 4;
const PER_ROW_COMPACT: i32 = 2;
/// Rows the grid needs for the largest starting pool (four weapons).
const ROWS_COMPACT: i32 = 2;
const CARD_H_COMPACT: i32 = 54;

#[compose]
pub fn weapon_select(game: model!(Game)) -> Entity {
    ui! {
        Column (
            visible: ${ game.screen() == Screen::WeaponSelect },
            style: PAGE,
            container: true,
            padding: @width { pad(width, 6, 24) },
            row_gap: @width { gap(width, 4, 16) },
            column_gap: @width { gap(width, 4, 16) }
        ) {
            Text (
                style: TITLE,
                font_size: @width { title_size(width) },
                text: ${ i18n::CHOOSE_WEAPON }
            )
            Text (
                style: SUBTITLE,
                font_size: @width { pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY) },
                text: ${ i18n::phrase(game.selected_character().def().name) }
            )
            Row (
                style: GRID,
                container: true,
                max_width: @width { pick(width, Dimension::FULL, Dimension::px(1008)) },
                height: @width { grid_height_when_compact(width, ROWS_COMPACT, CARD_H_COMPACT) }
            ) {
                walk ${ 0..game.selected_character().def().start_weapons.len() } with slot by slot {
                    weapon_card (game.clone(), slot)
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

/// The weapon a slot offers. Read through the model rather than passed in, so
/// a keyed walk row follows a change of character.
fn slot_weapon(game: &GameHandle, slot: usize) -> WeaponId {
    let pool = game.selected_character().def().start_weapons;
    pool.get(slot).copied().unwrap_or(pool[0])
}

/// One starter weapon card: palette swatch, tier pips, key cap, name, flavour
/// line and the damage / reach it starts with.
#[compose]
fn weapon_card(game: model!(Game), slot: usize) -> Entity {
    ui! {
        Button (
            style: CARD_BUTTON,
            width: @width { card_width(width, pick(width, PER_ROW_COMPACT, PER_ROW_WIDE)) },
            height: @width { card_height_when_compact(width, CARD_H_COMPACT) },
            border_width: 2,
            border_color: ${ if game.selected_weapon() == slot_weapon(&game, slot) { ColorToken::Primary } else { theme::EDGE } },
            normal_color: ${ if game.selected_weapon() == slot_weapon(&game, slot) { theme::CARD_SELECTED } else { theme::CARD } }
        ) {
            Column (
                style: CARD_BODY,
                padding: @width { pad(width, 4, 8) },
                row_gap: @width { gap(width, 2, 4) },
                column_gap: @width { gap(width, 2, 4) }
            ) [IgnoreHitTest] {
                Row (style: CARD_HEAD) {
                    Row (gap: 6, align: AlignItems::Center) {
                        swatch (${ slot_weapon(&game, slot).def().look.palette() })
                        tier_pips (STARTER_TIER)
                    }
                    digit_cap (slot as u8 + 1)
                }
                Text (
                    style: CARD_NAME,
                    font_size: @width { pick(width, theme::TEXT_CAPTION, theme::TEXT_TITLE) },
                    text: ${ i18n::phrase(slot_weapon(&game, slot).def().name) }
                )
                Text (
                    style: CARD_NOTE,
                    visible: @width { !is_compact(width) },
                    text: ${ i18n::phrase(slot_weapon(&game, slot).def().desc) }
                )
                Row (width: Dimension::FULL, align: AlignItems::Center) {
                    Text (style: STAT_LABEL, text: ${ i18n::phrase(Stat::Damage.meta().name) })
                    Text (
                        style: STAT_VALUE,
                        text: ${ format_args!("{}", weapon_damage(slot_weapon(&game, slot), STARTER_TIER)) },
                        capacity: 8
                    )
                }
                Row (width: Dimension::FULL, align: AlignItems::Center, visible: @width { !is_compact(width) }) {
                    Text (style: STAT_LABEL, text: ${ i18n::phrase(Stat::Range.meta().name) })
                    Text (
                        style: STAT_VALUE,
                        text: ${ format_args!("{}", weapon_range(slot_weapon(&game, slot))) },
                        capacity: 8
                    )
                }
            }
        } on Tap { game.select_weapon(slot_weapon(&game, slot)); }
    }
}
