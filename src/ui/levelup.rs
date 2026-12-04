//! Level-up overlay: four upgrade choices, pick with a click or digits 1-4.
//!
//! The overlay keeps its scrim and centred panel. Every box wears a [`Surface`]
//! and every label sits in a line box, so the four cards read as one family
//! with the rest of the menus. A card's width comes from the panel's content
//! width, never from its own content, so the panel cannot be pushed wider than
//! the viewport.

use mirui::prelude::*;
use mirui::ui::IgnoreHitTest;
use mirui::ui::widgets::Text;

use crate::data::Stat;
use crate::i18n;
use crate::model::{Game, GameHandle, Screen};
use crate::sim::Phase;
use crate::theme;
use crate::ui::surface::{Skin, Surface};
use crate::ui::widgets::{
    CAPTION, CARD_NAME, CARD_NOTE, DIM, FIGURE, STAT_LABEL, STAT_VALUE, TITLE, card_width,
    choice_grant, choice_is_stat, choice_note, choice_phrase, digit_cap, digit_hint, gap,
    grid_height, is_compact, line_box, pad, pick, tier_pips, title_size, weapon_damage,
};

/// Cards per row: four abreast on a desktop viewport, two rows of two at the
/// headless size.
const PER_ROW_WIDE: i32 = 4;
const PER_ROW_COMPACT: i32 = 2;
const ROWS_COMPACT: i32 = 2;
/// Card height at each size: head, name, figure and a two-line note on a
/// desktop viewport; head-with-name and figure at the headless size.
const CARD_H_COMPACT: i32 = 56;
const CARD_H_WIDE: i32 = 138;
/// Panel width on a desktop viewport; the compact layout takes the full width.
const PANEL_W_WIDE: i32 = 920;

#[compose]
pub fn levelup(game: model!(Game)) -> Entity {
    ui! {
        View (
            visible: ${ game.screen() == Screen::Arena && game.hud().phase == Phase::LevelUp },
            position: Position::Absolute,
            top: 0,
            left: 0,
            width: Dimension::FULL,
            height: Dimension::FULL,
            align: AlignItems::Center,
            justify: JustifyContent::Center,
            padding: @width { pad(width, theme::GAP_XS, 0) },
            bg_color: DIM,
            container: true
        ) {
            Column (
                width: @width { pick(width, Dimension::FULL, Dimension::px(PANEL_W_WIDE)) },
                min_width: 0,
                padding: @width { pad(width, theme::GAP_XS, theme::GAP_LG) },
                row_gap: @width { gap(width, theme::GAP_XS, theme::GAP_MD) },
                column_gap: @width { gap(width, theme::GAP_XS, theme::GAP_MD) },
                align: AlignItems::Stretch,
                container: true
            ) [
                Surface { skin: Skin::Panel, accent: ColorToken::Primary },
            ] {
                Row (
                    width: Dimension::FULL,
                    align: AlignItems::Center,
                    justify: JustifyContent::SpaceBetween
                ) {
                    Text (
                        style: TITLE,
                        font_size: @width { title_size(width) },
                        height: @width { Dimension::px(line_box(title_size(width))) },
                        text: ${ i18n::LEVEL_UP }
                    )
                    Text (
                        style: CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text: ${ i18n::CHOOSE_UPGRADE }
                    )
                }
                Row (
                    width: Dimension::FULL,
                    row_gap: theme::GAP_SM,
                    column_gap: theme::GAP_SM,
                    wrap: FlexWrap::Wrap,
                    justify: JustifyContent::Center,
                    height: @width { pick(width, grid_height(ROWS_COMPACT, CARD_H_COMPACT), Dimension::px(CARD_H_WIDE)) },
                    container: true
                ) {
                    walk ${ 0..4usize } with index by index {
                        choice_card (game.clone(), index)
                    }
                }
                Row (
                    width: Dimension::FULL,
                    align: AlignItems::Center,
                    justify: JustifyContent::Center,
                    visible: @width { !is_compact(width) }
                ) {
                    digit_hint (${ i18n::CHOOSE_UPGRADE })
                }
            }
        }
    }
}

/// One upgrade choice. The rarity skin follows the choice's tier, so the
/// fixed-size holder carries one variant per accent; the visible one owns the
/// body and takes the tap.
#[compose]
fn choice_card(game: model!(Game), index: usize) -> Entity {
    ui! {
        View (
            width: @width { card_width(width, pick(width, PER_ROW_COMPACT, PER_ROW_WIDE)) },
            min_width: 0,
            height: @width { Dimension::px(pick(width, CARD_H_COMPACT, CARD_H_WIDE)) }
        ) {
            View (
                visible: ${ game.choices()[index].tier <= 1 },
                width: Dimension::FULL,
                height: Dimension::FULL
            ) [
                Surface { skin: Skin::Rarity, accent: theme::TIER[0] },
            ] on Tap { game.choose_upgrade(index); } {
                choice_body (game.clone(), index)
            }
            View (
                visible: ${ game.choices()[index].tier == 2 },
                width: Dimension::FULL,
                height: Dimension::FULL
            ) [
                Surface { skin: Skin::Rarity, accent: theme::TIER[1] },
            ] on Tap { game.choose_upgrade(index); } {
                choice_body (game.clone(), index)
            }
            View (
                visible: ${ game.choices()[index].tier == 3 },
                width: Dimension::FULL,
                height: Dimension::FULL
            ) [
                Surface { skin: Skin::Rarity, accent: theme::TIER[2] },
            ] on Tap { game.choose_upgrade(index); } {
                choice_body (game.clone(), index)
            }
            View (
                visible: ${ game.choices()[index].tier >= 4 },
                width: Dimension::FULL,
                height: Dimension::FULL
            ) [
                Surface { skin: Skin::Rarity, accent: theme::TIER[3] },
            ] on Tap { game.choose_upgrade(index); } {
                choice_body (game.clone(), index)
            }
        }
    }
}

/// What a choice card shows: tier pips, key cap, what it is, what it grants
/// and the definition's own flavour line. At the headless size the name shares
/// the head's line and the note is dropped.
#[compose]
fn choice_body(game: model!(Game), index: usize) -> Entity {
    ui! {
        Column (
            width: Dimension::FULL,
            height: Dimension::FULL,
            padding: @width { pad(width, theme::GAP_XS, theme::GAP_SM) },
            row_gap: @width { gap(width, theme::GAP_XS, theme::GAP_SM) },
            column_gap: @width { gap(width, theme::GAP_XS, theme::GAP_SM) },
            align: AlignItems::Stretch
        ) [IgnoreHitTest] {
            Row (
                width: Dimension::FULL,
                align: AlignItems::Center,
                justify: JustifyContent::SpaceBetween,
                visible: @width { !is_compact(width) }
            ) {
                tier_pips (${ game.choices()[index].tier })
                digit_cap (index as u8 + 1)
            }
            Row (
                width: Dimension::FULL,
                gap: theme::GAP_XS,
                align: AlignItems::Center,
                visible: @width { is_compact(width) }
            ) {
                tier_pips (${ game.choices()[index].tier })
                digit_cap (index as u8 + 1)
                Text (
                    grow: 1,
                    min_width: 0,
                    style: CARD_NAME,
                    font_size: theme::TEXT_CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text: ${ choice_phrase(game.choices()[index]) }
                )
            }
            Text (
                style: CARD_NAME,
                font_size: theme::TEXT_BODY,
                height: Dimension::px(line_box(theme::TEXT_BODY)),
                visible: @width { !is_compact(width) },
                text: ${ choice_phrase(game.choices()[index]) }
            )
            Text (
                style: FIGURE,
                visible: ${ choice_is_stat(game.choices()[index]) },
                height: Dimension::px(line_box(theme::TEXT_TITLE)),
                text: ${ format_args!("{}", choice_grant(game.choices()[index])) },
                capacity: 12
            )
            Row (
                width: Dimension::FULL,
                height: Dimension::px(line_box(theme::TEXT_TITLE)),
                align: AlignItems::Center,
                visible: ${ !choice_is_stat(game.choices()[index]) }
            ) {
                Text (
                    style: STAT_LABEL,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text: ${ i18n::phrase(Stat::Damage.meta().name) }
                )
                Text (
                    style: STAT_VALUE,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text: ${ format_args!("{}", weapon_damage_of(&game, index)) },
                    capacity: 8
                )
            }
            Text (
                style: CARD_NOTE,
                visible: @width { !is_compact(width) },
                height: Dimension::px(line_box(theme::TEXT_CAPTION) * 2),
                text: ${ choice_note(game.choices()[index]) }
            )
        }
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
