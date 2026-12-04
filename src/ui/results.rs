//! Results screen: victory / defeat banner, run summary, saved records,
//! restart / title.

use mirui::core::model::ModelHandle;
use mirui::prelude::*;
use mirui::ui::widgets::{Button, Text};

use crate::audio;
use crate::i18n;
use crate::model::{Game, Screen, fixed};
use crate::save::Save;
use crate::theme;
use crate::ui::widgets::{
    ACTIONS, BTN_NEUTRAL, BTN_PRIMARY, HUD_FIGURE, METER_LABEL, PAGE, PANEL, PANEL_HEAD, SUBTITLE,
    TITLE, control_height, gap, is_compact, key_cap, pad, pick, title_size,
};

/// A summary field as a whole number, whatever numeric type the simulation uses.
fn count<T: Into<Fixed>>(value: T) -> i32 {
    fixed(value).to_int()
}

#[compose]
pub fn results(game: model!(Game)) -> Entity {
    ui! {
        Column (
            visible: ${ game.screen() == Screen::Results },
            style: PAGE,
            container: true,
            padding: @width { pad(width, 6, 24) },
            row_gap: @width { gap(width, 4, 16) },
            column_gap: @width { gap(width, 4, 16) }
        ) {
            Column (
                style: PANEL,
                width: @width { pick(width, Dimension::FULL, Dimension::px(420)) },
                align: AlignItems::Center,
                padding: @width { pad(width, 10, 24) },
                row_gap: @width { gap(width, 6, 12) },
                column_gap: @width { gap(width, 6, 12) }
            ) {
                Row (style: PANEL_HEAD, justify: JustifyContent::Center) {
                    Text (
                        style: TITLE,
                        font_size: @width { title_size(width) },
                        text_color: ${
                            if game.summary().map(|s| s.victory).unwrap_or(false) {
                                ColorToken::Secondary
                            } else {
                                ColorToken::Error
                            }
                        },
                        text: ${
                            if game.summary().map(|s| s.victory).unwrap_or(false) {
                                i18n::VICTORY
                            } else {
                                i18n::DEFEAT
                            }
                        }
                    )
                }
                Text (
                    style: SUBTITLE,
                    visible: @width { !is_compact(width) },
                    text: ${ i18n::RESULTS }
                )
                Row (gap: theme::GAP_XL, align: AlignItems::Center) {
                    Column (gap: 0, align: AlignItems::Center) {
                        Text (style: METER_LABEL, text: ${ i18n::WAVE })
                        Text (
                            style: HUD_FIGURE,
                            text: ${ format_args!("{}", game.summary().map(|s| count(s.wave)).unwrap_or(0)) },
                            capacity: 16
                        )
                    }
                    Column (gap: 0, align: AlignItems::Center) {
                        Text (style: METER_LABEL, text: ${ i18n::KILLS })
                        Text (
                            style: HUD_FIGURE,
                            text: ${ format_args!("{}", game.summary().map(|s| count(s.kills)).unwrap_or(0)) },
                            capacity: 16
                        )
                    }
                    Column (gap: 0, align: AlignItems::Center) {
                        Text (style: METER_LABEL, text: ${ i18n::LEVEL })
                        Text (
                            style: HUD_FIGURE,
                            text: ${ format_args!("{}", game.summary().map(|s| count(s.level)).unwrap_or(0)) },
                            capacity: 16
                        )
                    }
                    Column (gap: 0, align: AlignItems::Center) {
                        Text (style: METER_LABEL, text: ${ i18n::MATERIALS })
                        Text (
                            style: HUD_FIGURE,
                            text_color: theme::COIN,
                            text: ${ format_args!("{}", game.summary().map(|s| count(s.materials)).unwrap_or(0)) },
                            capacity: 16
                        )
                    }
                }
                records (game.read(|state| state.save.clone()), game.clone())
            }
            Row (style: ACTIONS) {
                Button (
                    style: BTN_PRIMARY,
                    height: @width { control_height(width) },
                    font_size: @width { pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY) },
                    text: ${ i18n::RESTART }
                ) on Tap { audio::queue_ui(&game, audio::UI_CONFIRM); game.confirm(); }
                key_cap ("Enter")
                Button (
                    style: BTN_NEUTRAL,
                    height: @width { control_height(width) },
                    font_size: @width { pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY) },
                    text: ${ i18n::TO_TITLE }
                ) on Tap { audio::queue_ui(&game, audio::UI_MOVE); game.back_to_title(); }
                key_cap ("Esc")
            }
        }
    }
}

/// The records as they stand after the run that just ended.
#[compose]
fn records(save: model!(Save), game: model!(Game)) -> Entity {
    ui! {
        Column (gap: 6, align: AlignItems::Center) {
            Text (
                text: ${ format_args!("{} · {} {}", game.summary().map(|s| i18n::phrase(s.character.def().name)).unwrap_or(i18n::CHARACTER), i18n::WAVE.get(), game.summary().and_then(|s| save.best_wave().get(s.character as usize).copied()).unwrap_or(0)) },
                capacity: 48, font_size: 14, height: 22, text_color: ColorToken::OnSurfaceVariant
            )
            Text (
                text: ${ format_args!("{} {} · {} {} · {} {}", i18n::TOTAL_KILLS.get(), save.total_kills(), i18n::RUNS, save.runs(), i18n::VICTORY.get(), save.victories()) },
                capacity: 64, font_size: 14, height: 22, text_color: ColorToken::OnSurfaceVariant
            )
        }
    }
}
