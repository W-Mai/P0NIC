//! Pause overlay: a scrim plus one centred panel — resume (primary, Esc cap
//! inside), abandon, the language switch and a footer hint. Every box wears a
//! [`Surface`]; every text sits in an explicit line box.

use mirui::core::i18n::Phrase;
use mirui::prelude::*;
use mirui::ui::IgnoreHitTest;
use mirui::ui::InteractionFeedback;
use mirui::ui::widgets::Text;

use crate::i18n::{self, Lang};
use crate::model::{Game, Screen};
use crate::theme;
use crate::ui::surface::{Skin, Surface};
use crate::ui::widgets::{
    DIM, LABEL, TITLE, control_height, gap, is_compact, key_cap_on_primary, key_hint, line_box,
    pad, pick, title_size,
};

/// Width of the language switch's segments.
const SEGMENT_W: i32 = 96;
/// Width of the two action buttons.
const ACTION_W: i32 = 200;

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
            padding: @width { pad(width, 12, 24) },
            container: true
        ) {
            Column (
                width: @width { pick(width, Dimension::FULL, Dimension::px(360)) },
                padding: @width { pad(width, 8, 20) },
                row_gap: @width { gap(width, 4, 12) },
                column_gap: @width { gap(width, 4, 12) },
                align: AlignItems::Center
            ) [
                Surface { skin: Skin::Panel, accent: ColorToken::Primary },
            ] {
                Text (
                    style: TITLE,
                    font_size: @width { title_size(width) },
                    height: @width { pick(width, Dimension::px(line_box(theme::TEXT_TITLE)), Dimension::px(line_box(theme::TEXT_HEADLINE))) },
                    text: ${ i18n::PAUSE }
                )
                View (
                    width: Dimension::px(ACTION_W),
                    height: @width { control_height(width) },
                    align: AlignItems::Center,
                    justify: JustifyContent::Center
                ) [
                    Surface { skin: Skin::Primary, accent: ColorToken::Primary },
                    InteractionFeedback,
                ] on Tap { game.toggle_pause(); } {
                    Row (width: Dimension::FULL, height: Dimension::FULL, align: AlignItems::Center) {
                        View (width: Dimension::px(46), height: Dimension::px(1))
                        Text (
                            grow: 1,
                            style: LABEL,
                            font_size: @width { pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY) },
                            height: Dimension::px(line_box(theme::TEXT_BODY)),
                            text_color: ColorToken::OnPrimary,
                            text: ${ i18n::RESUME }
                        )
                        View (
                            width: Dimension::px(46),
                            height: Dimension::px(20),
                            align: AlignItems::Center,
                            justify: JustifyContent::Center
                        ) {
                            key_cap_on_primary ("Esc")
                        }
                    }
                }
                View (
                    width: Dimension::px(ACTION_W),
                    height: @width { control_height(width) },
                    align: AlignItems::Center,
                    justify: JustifyContent::Center
                ) [
                    Surface { skin: Skin::Secondary, accent: ColorToken::Primary },
                    InteractionFeedback,
                ] on Tap { game.abandon(); } {
                    Text (
                        style: LABEL,
                        font_size: @width { pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY) },
                        height: Dimension::px(line_box(theme::TEXT_BODY)),
                        text: ${ i18n::ABANDON }
                    )
                }
                language_switch (game.clone())
                Row (
                    justify: JustifyContent::Center,
                    visible: @width { !is_compact(width) }
                ) [IgnoreHitTest] {
                    key_hint ("Esc", ${ i18n::RESUME })
                }
            }
        }
    }
}

/// Language switch: a well with one raised segment per language, the current
/// one switched by `visible` so the box never changes size.
#[compose]
fn language_switch(game: model!(Game)) -> Entity {
    ui! {
        View (padding: Padding::px(3)) [
            Surface { skin: Skin::Well, accent: ColorToken::Primary },
        ] {
            Row (gap: 3) {
                segment (game.clone(), ${ Lang::Zh }, ${ i18n::LANG_ZH })
                segment (game.clone(), ${ Lang::En }, ${ i18n::LANG_EN })
            }
        }
    }
}

#[compose]
fn segment(game: model!(Game), lang: prop!(Lang), label: prop!(Phrase)) -> Entity {
    ui! {
        View (width: Dimension::px(SEGMENT_W), height: 28) {
            View (
                visible: ${ game.lang() == lang.get() },
                width: Dimension::FULL,
                height: Dimension::FULL,
                align: AlignItems::Center,
                justify: JustifyContent::Center
            ) [
                Surface { skin: Skin::Primary, accent: ColorToken::Primary },
                InteractionFeedback,
            ] on Tap { game.set_lang(lang.get()); } {
                Text (
                    style: LABEL,
                    font_size: theme::TEXT_CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ColorToken::OnPrimary,
                    text: ${ label }
                )
            }
            View (
                visible: ${ game.lang() != lang.get() },
                width: Dimension::FULL,
                height: Dimension::FULL,
                align: AlignItems::Center,
                justify: JustifyContent::Center
            ) [
                Surface { skin: Skin::Key, accent: ColorToken::Primary },
                InteractionFeedback,
            ] on Tap { game.set_lang(lang.get()); } {
                Text (
                    style: LABEL,
                    font_size: theme::TEXT_CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ColorToken::OnSurfaceVariant,
                    text: ${ label }
                )
            }
        }
    }
}
