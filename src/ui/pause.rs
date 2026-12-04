//! Pause overlay: resume, abandon and the language toggle.

use mirui::prelude::*;
use mirui::ui::widgets::{Button, Text};

use crate::i18n::{self, Lang};
use crate::model::{Game, Screen};
use crate::ui::widgets::{
    ACTIONS, BTN_NEUTRAL, BTN_PRIMARY, BTN_QUIET, DIM, PANEL, PANEL_FOOT, PANEL_HEAD, TITLE,
    control_height, gap, is_compact, key_hint, pad, pick, title_size,
};

#[compose]
pub fn pause(game: model!(Game)) -> Entity {
    ui! {
        Column (
            visible: ${ game.screen() == Screen::Arena && game.paused() },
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
                padding: @width { pad(width, 10, 20) },
                row_gap: @width { gap(width, 6, 12) },
                column_gap: @width { gap(width, 6, 12) }
            ) {
                Row (style: PANEL_HEAD, justify: JustifyContent::Center) {
                    Text (
                        style: TITLE,
                        font_size: @width { title_size(width) },
                        text: ${ i18n::PAUSE }
                    )
                }
                Row (style: ACTIONS) {
                    Button (
                        style: BTN_PRIMARY,
                        width: 200,
                        height: @width { control_height(width) },
                        text: ${ i18n::RESUME }
                    ) on Tap { game.toggle_pause(); }
                }
                Button (
                    style: BTN_NEUTRAL,
                    width: 200,
                    height: @width { control_height(width) },
                    text: ${ i18n::ABANDON }
                ) on Tap { game.abandon(); }
                Row (style: PANEL_FOOT, justify: JustifyContent::Center, visible: @width { !is_compact(width) }) {
                    key_hint ("Esc", ${ i18n::RESUME })
                }
                Row (style: ACTIONS) {
                    Button (
                        style: BTN_QUIET,
                        width: 96,
                        height: @width { pick(width, 22, 26) },
                        normal_color: ${ if game.lang() == Lang::Zh { ColorToken::Primary } else { crate::theme::CARD_MUTED } },
                        text_color: ${ if game.lang() == Lang::Zh { ColorToken::OnPrimary } else { ColorToken::OnSurfaceVariant } },
                        text: ${ i18n::LANG_ZH }
                    ) on Tap { game.set_lang(Lang::Zh); }
                    Button (
                        style: BTN_QUIET,
                        width: 96,
                        height: @width { pick(width, 22, 26) },
                        normal_color: ${ if game.lang() == Lang::En { ColorToken::Primary } else { crate::theme::CARD_MUTED } },
                        text_color: ${ if game.lang() == Lang::En { ColorToken::OnPrimary } else { ColorToken::OnSurfaceVariant } },
                        text: ${ i18n::LANG_EN }
                    ) on Tap { game.set_lang(Lang::En); }
                }
            }
        }
    }
}
