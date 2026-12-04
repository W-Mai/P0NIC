//! Shop overlay: four offers (buy / lock), reroll, next wave, and selling
//! weapons / items.

use mirui::prelude::*;
use mirui::ui::widgets::{Button, Text};

use crate::i18n;
use crate::model::{Game, Screen};
use crate::sim::Phase;
use crate::theme;
use crate::ui::widgets::{
    BTN_NEUTRAL, BTN_PRIMARY, BTN_QUIET, CARD, CARD_HEAD, CARD_NAME_WRAP, CARD_NOTE, CHIPS, DIM,
    GRID, PANEL, PANEL_FOOT, PANEL_HEAD, PRICE, SECTION, SECTION_LABEL, STAT_LABEL, STAT_VALUE,
    TITLE, card_height_when_compact, card_width, control_height, digit_cap, digit_hint, gap,
    grid_height_when_compact, is_compact, key_cap, offer_grant, offer_grant_stat,
    offer_grant_value, offer_note, offer_phrase, offer_tier, pad, pick, tier_pips,
};

/// Offer cards per row. Four abreast on a desktop viewport and at the headless
/// size, where the offer name wraps to a second line instead of shrinking.
const PER_ROW: i32 = 4;
const CARD_H_COMPACT: i32 = 116;
/// Panel width on a desktop viewport; the compact layout takes the full width.
const PANEL_W_WIDE: i32 = 1040;
/// Longest item modifier list in the data tables.
const GRANT_ROWS: usize = 3;

#[compose]
pub fn shop(game: model!(Game)) -> Entity {
    ui! {
        Column (
            visible: ${ game.screen() == Screen::Arena && game.hud().phase == Phase::Shop },
            position: Position::Absolute,
            top: 0,
            left: 0,
            width: Dimension::FULL,
            height: Dimension::FULL,
            align: AlignItems::Center,
            justify: JustifyContent::Center,
            bg_color: DIM,
            container: true
        ) {
            Column (
                style: PANEL,
                container: true,
                width: @width { pick(width, Dimension::FULL, Dimension::px(PANEL_W_WIDE)) },
                padding: @width { pad(width, 6, 16) },
                row_gap: @width { gap(width, 4, 12) },
                column_gap: @width { gap(width, 4, 12) }
            ) {
                Row (style: PANEL_HEAD) {
                    Text (
                        style: TITLE,
                        font_size: @width { pick(width, theme::TEXT_TITLE, theme::TEXT_HEADLINE) },
                        text: ${ i18n::SHOP }
                    )
                    Text (
                        style: PRICE,
                        font_size: @width { pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY) },
                        text: ${ format_args!("{} {}", i18n::MATERIALS.get(), game.hud().materials) },
                        capacity: 48
                    )
                }
                Row (
                    style: GRID,
                    container: true,
                    height: @width { grid_height_when_compact(width, 1, CARD_H_COMPACT) }
                ) {
                    walk ${ 0..4usize } with index by index {
                        offer_card (game.clone(), index)
                    }
                }
                Row (style: SECTION) {
                    Text (style: SECTION_LABEL, text: ${ i18n::WEAPON })
                    Row (style: CHIPS) {
                        walk ${ 0..6usize } with slot by slot {
                            sell_weapon_chip (game.clone(), slot)
                        }
                    }
                    Spacer ()
                    Text (style: SECTION_LABEL, text: ${ i18n::SELL })
                }
                Row (style: SECTION, visible: ${ game.items().entries().count() > 0 }) {
                    Text (style: SECTION_LABEL, text: ${ i18n::ITEM })
                    Row (style: CHIPS) {
                        walk ${ 0..game.items().entries().count() } with index by index {
                            sell_item_chip (game.clone(), index)
                        }
                    }
                    Spacer ()
                    Text (style: SECTION_LABEL, text: ${ i18n::SELL })
                }
                Row (style: PANEL_FOOT) {
                    Row (gap: theme::GAP_SM, align: AlignItems::Center, visible: @width { !is_compact(width) }) {
                        digit_hint (${ i18n::BUY })
                    }
                    Row (gap: theme::GAP_SM, align: AlignItems::Center) {
                        Text (
                            style: PRICE,
                            font_size: @width { pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY) },
                            text_color: ${
                                if game.hud().materials < game.reroll_cost() {
                                    ColorToken::Error
                                } else {
                                    theme::COIN
                                }
                            },
                            text: ${ format_args!("{}", game.reroll_cost()) },
                            capacity: 12
                        )
                        Button (
                            style: BTN_NEUTRAL,
                            height: @width { control_height(width) },
                            font_size: @width { pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY) },
                            padding: @width { Padding::hv_px(pick(width, 6, 12), 0) },
                            normal_color: ${
                                if game.hud().materials < game.reroll_cost() {
                                    theme::CARD_MUTED
                                } else {
                                    theme::CARD
                                }
                            },
                            text_color: ${
                                if game.hud().materials < game.reroll_cost() {
                                    ColorToken::OnSurfaceVariant
                                } else {
                                    ColorToken::OnSurface
                                }
                            },
                            text: ${ i18n::REROLL }
                        ) on Tap { game.reroll(); }
                        Button (
                            style: BTN_PRIMARY,
                            height: @width { control_height(width) },
                            font_size: @width { pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY) },
                            padding: @width { Padding::hv_px(pick(width, 6, 12), 0) },
                            text: ${ i18n::NEXT_WAVE }
                        ) on Tap { game.next_wave(); }
                        key_cap ("Enter")
                    }
                }
            }
        }
    }
}

/// One shop offer: tier accent, tier pips, key cap, name, flavour line, what
/// it grants, the price and the buy / lock actions.
#[compose]
fn offer_card(game: model!(Game), index: usize) -> Entity {
    ui! {
        Column (
            style: CARD,
            width: @width { card_width(width, PER_ROW) },
            height: @width { card_height_when_compact(width, CARD_H_COMPACT) },
            padding: @width { pad(width, 4, 8) },
            row_gap: @width { gap(width, 2, 4) },
            column_gap: @width { gap(width, 2, 4) },
            border_color: ${ if game.offers()[index].sold { theme::EDGE_SOFT } else { theme::tier(offer_tier(game.offers()[index])) } },
            bg_color: ${ if game.offers()[index].sold { theme::CARD_MUTED } else { theme::CARD } }
        ) {
            Row (style: CARD_HEAD) {
                tier_pips (${ offer_tier(game.offers()[index]) })
                digit_cap (index as u8 + 1)
            }
            Text (
                style: CARD_NAME_WRAP,
                font_size: @width { pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY) },
                text: ${ offer_phrase(game.offers()[index]) }
            )
            Text (
                style: CARD_NOTE,
                visible: @width { !is_compact(width) },
                text: ${ offer_note(game.offers()[index]) }
            )
            Row (
                width: Dimension::FULL,
                align: AlignItems::Center,
                visible: ${ offer_grant(game.offers()[index], 0).is_some() }
            ) {
                Text (
                    style: STAT_LABEL,
                    text: ${ i18n::phrase(offer_grant_stat(game.offers()[index], 0).meta().name) }
                )
                Text (
                    style: STAT_VALUE,
                    text: ${ format_args!("{}", offer_grant_value(game.offers()[index], 0)) },
                    capacity: 8
                )
            }
            Column (width: Dimension::FULL, gap: 2, visible: @width { !is_compact(width) }) {
                walk ${ 1..GRANT_ROWS } with row by row {
                    Row (
                        width: Dimension::FULL,
                        align: AlignItems::Center,
                        visible: ${ offer_grant(game.offers()[index], row).is_some() }
                    ) {
                        Text (
                            style: STAT_LABEL,
                            text: ${ i18n::phrase(offer_grant_stat(game.offers()[index], row).meta().name) }
                        )
                        Text (
                            style: STAT_VALUE,
                            text: ${ format_args!("{}", offer_grant_value(game.offers()[index], row)) },
                            capacity: 8
                        )
                    }
                }
            }
            Text (
                style: PRICE,
                font_size: @width { pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY) },
                text_color: ${
                    if game.offers()[index].sold { theme::EDGE }
                    else if game.hud().materials < game.offers()[index].price { ColorToken::Error }
                    else { theme::COIN }
                },
                text: ${ format_args!("{}", game.offers()[index].price) },
                capacity: 12
            )
            Button (
                style: BTN_PRIMARY,
                width: Dimension::FULL,
                height: @width { pick(width, 18, 28) },
                font_size: @width { pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY) },
                padding: @width { Padding::hv_px(pick(width, 4, 12), 0) },
                normal_color: ${
                    if game.offers()[index].sold || game.hud().materials < game.offers()[index].price {
                        theme::CARD_MUTED
                    } else {
                        ColorToken::Primary
                    }
                },
                text_color: ${
                    if game.offers()[index].sold || game.hud().materials < game.offers()[index].price {
                        ColorToken::OnSurfaceVariant
                    } else {
                        ColorToken::OnPrimary
                    }
                },
                text: ${ if game.offers()[index].sold { i18n::SOLD } else { i18n::BUY } }
            ) on Tap { game.buy(index); }
            Button (
                style: BTN_QUIET,
                width: Dimension::FULL,
                height: @width { pick(width, 14, 24) },
                normal_color: ${ if game.offers()[index].locked { ColorToken::Tertiary } else { theme::CARD_MUTED } },
                text_color: ${ if game.offers()[index].locked { ColorToken::OnTertiary } else { ColorToken::OnSurfaceVariant } },
                text: ${ if game.offers()[index].locked { i18n::LOCKED } else { i18n::LOCK } }
            ) on Tap { game.toggle_lock(index); }
        }
    }
}

/// Loadout weapon chip; tapping it sells the weapon.
#[compose]
fn sell_weapon_chip(game: model!(Game), slot: usize) -> Entity {
    ui! {
        Button (
            style: BTN_QUIET,
            height: 22,
            visible: ${ (slot as u32) < game.weapon_count() },
            text: ${ i18n::phrase(game.weapons()[slot].def.def().name) }
        ) on Tap { game.sell_weapon(slot); }
    }
}

/// Loadout item chip; tapping it sells the item.
#[compose]
fn sell_item_chip(game: model!(Game), index: usize) -> Entity {
    ui! {
        Button (
            style: BTN_QUIET,
            height: 22,
            text: ${ game.items().get(index).map(|item| i18n::phrase(item.def().def().name)).unwrap_or(i18n::SELL) }
        ) on Tap { game.sell_item(index); }
    }
}
