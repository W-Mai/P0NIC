//! One live run can survive a restart. Replacing it always defaults to Cancel.
use mirui::core::i18n::Phrase;
use mirui::prelude::*;
use mirui::ui::widgets::Text;
use mirui::ui::{HitTarget, IgnoreHitTest, InteractionFeedback};

use crate::i18n;
use crate::input::InputMode;
use crate::model::{Game, RunChange};
use crate::theme;
use crate::ui::live::Pulse;
use crate::ui::safe_area;
use crate::ui::surface::{Skin, Surface};
use crate::ui::widgets::{CAPTION, DIM, LABEL, TITLE, line_box};

const NEW: Phrase = Phrase::new("Start a new run?", "开始新的一局？");
const DAILY: Phrase = Phrase::new("Start Daily Tower?", "开始每日冲塔？");
const LEAVE: Phrase = Phrase::new("Abandon this run?", "放弃本局？");
const REPLACE_NOTE: Phrase =
    Phrase::new("This replaces your saved run.", "新的一局将覆盖上局进度。");
const LEAVE_NOTE: Phrase = Phrase::new(
    "You will lose this run's progress.",
    "本局进度将被清除，无法继续。",
);
const CANCEL: Phrase = Phrase::new("Cancel", "取消");
const REPLACE: Phrase = Phrase::new("Replace", "覆盖并开始");

#[compose]
pub(super) fn prompt(game: model!(Game)) -> Entity {
    ui! {
        // A painted scrim alone is transparent to hit testing. Consume taps
        // anywhere outside the buttons, including over the old title CTA.
        View (
            visible: ${ game.pending_run_change().is_some() },
            position: Position::Absolute,
            top: 0,
            left: 0,
            width: Dimension::FULL,
            height: Dimension::FULL,
            bg_color: DIM
        ) [
            HitTarget,
        ] {
            // Only the controls are inset. Dim the whole viewport behind them.
            Column (
                position: Position::Absolute,
                top: ${ safe_area::current().top },
                left: ${ safe_area::current().left },
                width: ${ safe_area::current().width() },
                height: ${ safe_area::current().height() },
                align: AlignItems::Center,
                justify: JustifyContent::Center,
                container: true
            ) {
                Column (
                    width: @width { Dimension::px((width.to_int() - 16).clamp(1, 336)) },
                    padding: Padding::px(14),
                    row_gap: 8,
                    column_gap: 8,
                    align: AlignItems::Stretch
                ) [
                    Surface {
                        skin: Skin::Panel,
                        accent: ColorToken::Primary,
                    },
                ] {
                    Text (
                        style: TITLE,
                        font_size: theme::TEXT_BODY,
                        height: Dimension::px(line_box(theme::TEXT_BODY)),
                        text: ${
                            match game.pending_run_change() {
                                Some(RunChange::Daily) => DAILY,
                                Some(RunChange::Abandon) => LEAVE,
                                _ => NEW,
                            }
                        }
                    )
                    Text (
                        style: CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text: ${
                            if game.pending_run_change() == Some(RunChange::Abandon) {
                                LEAVE_NOTE
                            } else {
                                REPLACE_NOTE
                            }
                        }
                    )
                    Row (width: Dimension::FULL, gap: 10, align: AlignItems::Center) {
                        choice (game.clone(), false)
                        choice (game.clone(), true)
                    }
                }
            }
        }
    }
}

#[compose]
fn choice(game: model!(Game), discard: bool) -> Entity {
    let accent = if discard {
        ColorToken::Error
    } else {
        ColorToken::Primary
    };
    ui! {
        View (
            grow: 1,
            height: Dimension::px(34),
            align: AlignItems::Center,
            justify: JustifyContent::Center
        ) [
            Surface {
                skin: Skin::Secondary,
                accent,
            },
            InteractionFeedback,
        ] {
            View (
                visible: ${ game.discard_selected() == discard && game.input_mode() != InputMode::Touch },
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL
            ) [
                Pulse {
                    game: game.clone(),
                    accent,
                    period_ms: 1400,
                },
                IgnoreHitTest,
            ]
            Text (
                style: LABEL,
                font_size: theme::TEXT_BODY,
                height: Dimension::px(line_box(theme::TEXT_BODY)),
                text_color: accent,
                text: ${
                    match (discard, game.pending_run_change()) {
                        (false, _) => CANCEL,
                        (true, Some(RunChange::Abandon)) => i18n::ABANDON,
                        _ => REPLACE,
                    }
                }
            )
        } on Tap { game.resolve_run_change(discard); }
    }
}
