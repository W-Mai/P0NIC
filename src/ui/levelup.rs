//! Level-up overlay: four upgrade choices, pick with a click or digits 1-4.

use mirui::prelude::*;
use mirui::ui::IgnoreHitTest;
use mirui::ui::widgets::{Button, Text};

use crate::data::Stat;
use crate::i18n;
use crate::model::{Game, GameHandle, Screen};
use crate::sim::Phase;
use crate::theme;
use crate::ui::widgets::{
    CARD_BODY, CARD_BUTTON, CARD_HEAD, CARD_NAME, CARD_NOTE, DIM, GRANT, GRID, PANEL, PANEL_FOOT,
    PANEL_HEAD, STAT_LABEL, STAT_VALUE, SUBTITLE, TITLE, card_height_when_compact, card_width,
    choice_grant, choice_is_stat, choice_note, choice_phrase, digit_cap, digit_hint, gap,
    grid_height_when_compact, is_compact, pad, pick, tier_pips, title_size, weapon_damage,
};

/// Cards per row: four abreast on a desktop viewport, two rows of two at the
/// headless size, where a stat name no longer fits four abreast.
const PER_ROW_WIDE: i32 = 4;
const PER_ROW_COMPACT: i32 = 2;
const ROWS_COMPACT: i32 = 2;
const CARD_H_COMPACT: i32 = 60;
/// Panel width on a desktop viewport; the compact layout takes the full width.
const PANEL_W_WIDE: i32 = 920;

#[compose]
pub fn levelup(game: model!(Game)) -> Entity {
    ui! {
        Column (
            visible: ${ game.screen() == Screen::Arena && game.hud().phase == Phase::LevelUp },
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
                padding: @width { pad(width, 8, 16) },
                row_gap: @width { gap(width, 4, 12) },
                column_gap: @width { gap(width, 4, 12) }
            ) {
                Row (style: PANEL_HEAD) {
                    Text (
                        style: TITLE,
                        font_size: @width { title_size(width) },
                        text: ${ i18n::LEVEL_UP }
                    )
                    Text (
                        style: SUBTITLE,
                        visible: @width { !is_compact(width) },
                        text: ${ i18n::CHOOSE_UPGRADE }
                    )
                }
                Row (
                    style: GRID,
                    container: true,
                    height: @width { grid_height_when_compact(width, ROWS_COMPACT, CARD_H_COMPACT) }
                ) {
                    walk ${ 0..4usize } with index by index {
                        choice_card (game.clone(), index)
                    }
                }
                Row (style: PANEL_FOOT, visible: @width { !is_compact(width) }) {
                    digit_hint (${ i18n::CHOOSE_UPGRADE })
                }
            }
        }
    }
}

/// One upgrade choice: rarity accent, tier pips, key cap, what it is, what it
/// grants and the definition's own flavour line.
#[compose]
fn choice_card(game: model!(Game), index: usize) -> Entity {
    ui! {
        Button (
            style: CARD_BUTTON,
            width: @width { card_width(width, pick(width, PER_ROW_COMPACT, PER_ROW_WIDE)) },
            height: @width { card_height_when_compact(width, CARD_H_COMPACT) },
            border_width: 2,
            border_color: ${ theme::tier(game.choices()[index].tier) }
        ) {
            Column (
                style: CARD_BODY,
                padding: @width { pad(width, 4, 8) },
                row_gap: @width { gap(width, 2, 4) },
                column_gap: @width { gap(width, 2, 4) }
            ) [IgnoreHitTest] {
                Row (style: CARD_HEAD) {
                    tier_pips (${ game.choices()[index].tier })
                    digit_cap (index as u8 + 1)
                }
                Text (
                    style: CARD_NAME,
                    font_size: @width { pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY) },
                    text: ${ choice_phrase(game.choices()[index]) }
                )
                Text (
                    style: GRANT,
                    visible: ${ choice_is_stat(game.choices()[index]) },
                    text: ${ format_args!("{}", choice_grant(game.choices()[index])) },
                    capacity: 12
                )
                Row (
                    width: Dimension::FULL,
                    height: 24,
                    align: AlignItems::Center,
                    visible: ${ !choice_is_stat(game.choices()[index]) }
                ) {
                    Text (style: STAT_LABEL, text: ${ i18n::phrase(Stat::Damage.meta().name) })
                    Text (
                        style: STAT_VALUE,
                        text: ${ format_args!("{}", weapon_damage_of(&game, index)) },
                        capacity: 8
                    )
                }
                Text (
                    style: CARD_NOTE,
                    visible: @width { !is_compact(width) },
                    text: ${ choice_note(game.choices()[index]) }
                )
            }
        } on Tap { game.choose_upgrade(index); }
    }
}

/// Damage of the weapon a choice grants.
fn weapon_damage_of(game: &GameHandle, index: usize) -> i32 {
    let choice = game.choices()[index];
    match choice.kind {
        crate::sim::UpgradeKind::Weapon(id, tier) => weapon_damage(id, tier),
        crate::sim::UpgradeKind::Stat(_) => 0,
    }
}
