//! Results overlay: a scrim plus one centred panel — the victory / defeat
//! headline, four stat tiles, the character / best-wave and lifetime rows, and
//! a centred footer with restart (primary, Enter cap inside) and back-to-title.

use mirui::core::model::ModelHandle;
use mirui::prelude::*;
use mirui::ui::InteractionFeedback;
use mirui::ui::widgets::Text;

use crate::audio;
use crate::i18n;
use crate::model::{Game, Screen, fixed};
use crate::theme;
use crate::ui::surface::{Skin, Surface};
use crate::ui::widgets::{
    CAPTION, DIM, FIGURE, LABEL, TITLE, control_height, gap, key_cap, key_cap_on_primary, line_box,
    pad, pick,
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
                width: @width { pick(width, Dimension::FULL, Dimension::px(420)) },
                padding: @width { pad(width, 8, 24) },
                row_gap: @width { gap(width, 4, 12) },
                column_gap: @width { gap(width, 4, 12) },
                align: AlignItems::Center
            ) [
                Surface { skin: Skin::Panel, accent: ColorToken::Primary },
            ] {
                Text (
                    style: TITLE,
                    font_size: theme::TEXT_HEADLINE,
                    height: Dimension::px(line_box(theme::TEXT_HEADLINE)),
                    text_color: ${
                        if game.summary().map(|s| s.victory).unwrap_or(false) {
                            ColorToken::Success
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
                Row (width: Dimension::FULL, gap: theme::GAP_SM, align: AlignItems::Stretch) {
                    stat_tile (
                        ${ game.summary().map(|s| count(s.wave)).unwrap_or(0) },
                        ${ i18n::WAVE },
                        ${ ColorToken::Primary }
                    )
                    stat_tile (
                        ${ game.summary().map(|s| count(s.kills)).unwrap_or(0) },
                        ${ i18n::KILLS },
                        ${ ColorToken::Primary }
                    )
                    stat_tile (
                        ${ game.summary().map(|s| count(s.level)).unwrap_or(0) },
                        ${ i18n::LEVEL },
                        ${ ColorToken::Primary }
                    )
                    stat_tile (
                        ${ game.summary().map(|s| count(s.materials)).unwrap_or(0) },
                        ${ i18n::MATERIALS },
                        ${ theme::COIN }
                    )
                }
                Text (
                    style: CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text: ${ format_args!("{} · {} {}", game.summary().map(|s| i18n::phrase(s.character.def().name)).unwrap_or(i18n::CHARACTER), i18n::WAVE.get(), game.summary().and_then(|s| game.read(|g| g.save.best_wave().get(s.character as usize).copied())).unwrap_or(0)) },
                    capacity: 48
                )
                Text (
                    style: CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text: ${ format_args!("{} {} · {} {} · {} {}", i18n::TOTAL_KILLS.get(), game.read(|g| g.save.total_kills()), i18n::RUNS, game.read(|g| g.save.runs()), i18n::VICTORY.get(), game.read(|g| g.save.victories())) },
                    capacity: 64
                )
                Row (
                    width: Dimension::FULL,
                    gap: theme::GAP_SM,
                    align: AlignItems::Center,
                    justify: JustifyContent::Center
                ) {
                    View (
                        width: @width { pick(width, 160, 200) },
                        height: @width { control_height(width) },
                        align: AlignItems::Center,
                        justify: JustifyContent::Center
                    ) [
                        Surface { skin: Skin::Primary, accent: ColorToken::Primary },
                        InteractionFeedback,
                    ] on Tap { audio::queue_ui(&game, audio::UI_CONFIRM); game.confirm(); } {
                        Row (width: Dimension::FULL, height: Dimension::FULL, align: AlignItems::Center) {
                            View (width: Dimension::px(46), height: Dimension::px(1))
                            Text (
                                grow: 1,
                                style: LABEL,
                                font_size: @width { pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY) },
                                height: Dimension::px(line_box(theme::TEXT_BODY)),
                                text_color: ColorToken::OnPrimary,
                                text: ${ i18n::RESTART }
                            )
                            View (
                                width: Dimension::px(46),
                                height: Dimension::px(20),
                                align: AlignItems::Center,
                                justify: JustifyContent::Center
                            ) {
                                key_cap_on_primary ("Enter")
                            }
                        }
                    }
                    View (
                        height: @width { control_height(width) },
                        padding: (Dimension::px(theme::GAP_MD), Dimension::px(0)),
                        align: AlignItems::Center,
                        justify: JustifyContent::Center
                    ) [
                        Surface { skin: Skin::Secondary, accent: ColorToken::Primary },
                        InteractionFeedback,
                    ] on Tap { audio::queue_ui(&game, audio::UI_MOVE); game.back_to_title(); } {
                        Row (gap: theme::GAP_XS, align: AlignItems::Center) {
                            Text (
                                style: LABEL,
                                font_size: @width { pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY) },
                                height: Dimension::px(line_box(theme::TEXT_BODY)),
                                text: ${ i18n::TO_TITLE }
                            )
                            key_cap ("Esc")
                        }
                    }
                }
            }
        }
    }
}

/// One run summary tile: the figure over its caption on a stat surface.
#[compose]
fn stat_tile(
    value: prop!(i32),
    label: prop!(mirui::core::i18n::Phrase),
    ink: prop!(ColorToken),
) -> Entity {
    ui! {
        Column (
            grow: 1,
            padding: (Dimension::px(theme::GAP_SM), Dimension::px(6)),
            align: AlignItems::Center,
            row_gap: 2,
            column_gap: 2
        ) [
            Surface { skin: Skin::Stat, accent: ColorToken::Primary },
        ] {
            Text (
                style: FIGURE,
                height: Dimension::px(line_box(theme::TEXT_TITLE)),
                text_color: ${ ink.get() },
                text: ${ format_args!("{}", value.get()) },
                capacity: 16
            )
            Text (
                style: CAPTION,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text: ${ label }
            )
        }
    }
}
