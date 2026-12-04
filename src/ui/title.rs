//! Title screen: logo, tagline, start, language toggle, and saved records.

use mirui::core::model::ModelHandle;
use mirui::prelude::*;
use mirui::ui::widgets::{Button, Text};

use crate::audio;
use crate::data::CharacterId;
use crate::i18n::{self, Lang};
use crate::model::{Game, Screen};
use crate::save::Save;
use crate::theme;
use crate::ui::widgets::{
    ACTIONS, BTN_PRIMARY, BTN_QUIET, PAGE, PANEL, SUBTITLE, TITLE, control_height, gap, is_compact,
    key_cap, pad, pick,
};

#[compose]
pub fn title(game: model!(Game)) -> Entity {
    ui! {
        Column (
            visible: ${ game.screen() == Screen::Title },
            style: PAGE,
            container: true,
            padding: @width { pad(width, 6, 24) },
            row_gap: @width { gap(width, 4, 16) },
            column_gap: @width { gap(width, 4, 16) }
        ) {
            Column (
                style: PANEL,
                width: @width { pick(width, Dimension::FULL, Dimension::px(520)) },
                align: AlignItems::Center,
                padding: @width { pad(width, 12, 32) },
                row_gap: @width { gap(width, 8, 12) },
                column_gap: @width { gap(width, 8, 12) }
            ) {
                View (
                    width: @width { pick(width, Dimension::px(48), Dimension::px(96)) },
                    height: Dimension::px(4),
                    border_radius: 2,
                    bg_color: ColorToken::Primary
                )
                Text (
                    style: TITLE,
                    font_size: @width { pick(width, theme::TEXT_TITLE, theme::TEXT_DISPLAY) },
                    text: ${ i18n::APP_TITLE }
                )
                Text (
                    style: SUBTITLE,
                    visible: @width { !is_compact(width) },
                    text: ${ i18n::TAGLINE }
                )
                Row (style: ACTIONS) {
                    Button (
                        style: BTN_PRIMARY,
                        width: @width { pick(width, 120, 240) },
                        height: @width { control_height(width) },
                        font_size: @width { pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY) },
                        text: ${ i18n::START }
                    ) on Tap { audio::queue_ui(&game, audio::UI_CONFIRM); game.confirm(); }
                    key_cap ("Enter")
                }
            }
            Row (style: ACTIONS) {
                Button (
                    style: BTN_QUIET,
                    width: 96,
                    height: @width { pick(width, 22, 26) },
                    normal_color: ${ if game.lang() == Lang::Zh { ColorToken::Primary } else { theme::CARD_MUTED } },
                    text_color: ${ if game.lang() == Lang::Zh { ColorToken::OnPrimary } else { ColorToken::OnSurfaceVariant } },
                    text: ${ i18n::LANG_ZH }
                ) on Tap { audio::queue_ui(&game, audio::UI_MOVE); game.set_lang(Lang::Zh); }
                Button (
                    style: BTN_QUIET,
                    width: 96,
                    height: @width { pick(width, 22, 26) },
                    normal_color: ${ if game.lang() == Lang::En { ColorToken::Primary } else { theme::CARD_MUTED } },
                    text_color: ${ if game.lang() == Lang::En { ColorToken::OnPrimary } else { ColorToken::OnSurfaceVariant } },
                    text: ${ i18n::LANG_EN }
                ) on Tap { audio::queue_ui(&game, audio::UI_MOVE); game.set_lang(Lang::En); }
            }
            records (game.read(|state| state.save.clone()))
        }
    }
}

/// Saved totals and the best wave per character, hidden until a run is
/// recorded. Two rows of five keep the grid inside a 320 px content width;
/// the cells grow up to a cap on wider canvases.
#[compose]
fn records(save: model!(Save)) -> Entity {
    ui! {
        Column (visible: ${ save.runs() > 0 }, width: Dimension::FULL, gap: 6, align: AlignItems::Center) {
            Row (width: Dimension::FULL, gap: 8, justify: JustifyContent::Center) {
                walk ${ CharacterId::ALL[..5].iter().enumerate() } with entry by entry.0 {
                    best_wave_cell (save.clone(), *entry.1)
                }
            }
            Row (width: Dimension::FULL, gap: 8, justify: JustifyContent::Center) {
                walk ${ CharacterId::ALL[5..].iter().enumerate() } with entry by entry.0 {
                    best_wave_cell (save.clone(), *entry.1)
                }
            }
            Text (
                text: ${ format_args!("{} {} · {} {} · {} {}", i18n::TOTAL_KILLS.get(), save.total_kills(), i18n::RUNS, save.runs(), i18n::VICTORY.get(), save.victories()) },
                capacity: 64, font_size: 14, height: 22, text_color: ColorToken::OnSurfaceVariant
            )
        }
    }
}

/// One character's best wave.
#[compose]
fn best_wave_cell(save: model!(Save), character: CharacterId) -> Entity {
    let index = character as usize;
    ui! {
        Column (min_width: 56, max_width: 96, grow: 1, gap: 2, align: AlignItems::Center) {
            Text (text: ${ i18n::phrase(character.def().name) }, font_size: 12, height: 18, text_color: ColorToken::OnSurfaceVariant)
            Text (
                text: ${ format_args!("{} {}", i18n::WAVE.get(), save.best_wave()[index]) },
                capacity: 16, font_size: 14, height: 20, text_color: ColorToken::OnSurface
            )
        }
    }
}
