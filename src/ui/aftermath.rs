//! A short in-world cadence between the last hit and the next decision.
//! The fade covers the viewport. Only the type sits inside the safe area.
use mirui::core::i18n::Phrase;
use mirui::core::model::ModelHandle;
use mirui::prelude::*;
use mirui::ui::IgnoreHitTest;
use mirui::ui::widgets::Text;

use super::safe_area::current;
use super::surface::fill_linear;
use super::widgets::{LABEL, line_box};
use crate::model::{Aftermath, Game, Outcome};
use crate::theme;

fn title(kind: Outcome) -> Phrase {
    match kind {
        Outcome::Room => Phrase::new("ROOM CLEAR", "房间清空"),
        Outcome::Wave => Phrase::new("WAVE OVER", "本波结束"),
        Outcome::Exit => Phrase::new("EXIT OPEN", "出口开启"),
        Outcome::Victory => Phrase::new("RUN COMPLETE", "任务完成"),
        Outcome::Defeat => Phrase::new("PROCESS ENDED", "进程终止"),
        Outcome::Practice => Phrase::new("TRIAL OVER", "演练结束"),
        Outcome::None => Phrase::new("", ""),
    }
}

fn accent(a: Aftermath) -> ColorToken {
    match a.outcome {
        Outcome::Defeat => ColorToken::Error,
        Outcome::Victory => theme::COIN,
        Outcome::Room | Outcome::Wave => ColorToken::Success,
        _ => theme::METER_SHIELD,
    }
}

fn size(a: Aftermath) -> u16 {
    let bounds = current();
    if !a.blocking || bounds.content_width() < 320 {
        theme::TEXT_BODY
    } else if bounds.short_landscape() || bounds.content_width() < 600 {
        theme::TEXT_TITLE
    } else {
        theme::TEXT_HEADLINE
    }
}

fn ramp(ms: u32, duration: u32) -> u8 {
    let t = ms.min(duration) * 255 / duration;
    (t * t * (765 - 2 * t) / (255 * 255)) as u8
}

fn lettering(a: Aftermath) -> u8 {
    if a.boss || a.outcome == Outcome::None {
        return 0;
    }
    let start = if a.outcome == Outcome::Defeat {
        480
    } else {
        110
    };
    ramp(a.elapsed_ms.saturating_sub(start), 155)
        .min(ramp(a.cut_ms.saturating_sub(a.elapsed_ms), 160))
}

fn shade(a: Aftermath) -> u8 {
    if !a.blocking {
        return 0;
    }
    let terminal = matches!(a.outcome, Outcome::Defeat | Outcome::Victory);
    let peak = if terminal { 255 } else { 148 };
    let opacity = if a.holding() {
        let left = a.cut_ms - a.elapsed_ms;
        let tail: u32 = if terminal { 585 } else { 260 };
        ramp(tail.saturating_sub(left), tail)
    } else {
        ramp(
            a.reveal_ms().saturating_sub(a.elapsed_ms - a.cut_ms),
            a.reveal_ms(),
        )
    };
    (u32::from(opacity) * peak / 255) as u8
}

fn wing(a: Aftermath) -> i32 {
    let width = ((current().content_width() - 180) / 2).clamp(0, 92);
    width * i32::from(lettering(a)) / 255
}

// View background fills don't inherit the opacity of their own element.
// Feed the actual alpha to the renderer at native resolution.
#[component]
pub struct Curtain {
    pub game: model!(Game),
}

#[view(component = Curtain, name = "Curtain", priority = 59)]
pub fn paint_curtain(
    _curtain: component!(),
    game: model!(component.game, watch(aftermath)),
    paint: paint!(),
) {
    let a = game.aftermath;
    let alpha = shade(a);
    if alpha == 0 {
        return;
    }
    let area = paint.rect();
    let transform = paint.transform();
    fill_linear(
        &mut *paint,
        transform,
        area,
        Color::rgba(10, 9, 20, alpha),
        Fixed::ZERO,
    );
}

#[compose]
pub(super) fn aftermath(game: model!(Game)) -> Entity {
    ui! {
        View (
            visible: ${ game.aftermath().outcome != Outcome::None && !game.paused() },
            position: Position::Absolute,
            top: 0,
            left: 0,
            width: Dimension::FULL,
            height: Dimension::FULL
        ) [
            IgnoreHitTest,
        ] {
            View (
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL
            ) [
                Curtain { game: game.clone() },
                IgnoreHitTest,
            ]
            Row (
                visible: ${ lettering(game.aftermath()) > 0 },
                position: Position::Absolute,
                top: ${
                    current().top
                        + current().content_height() * if game.aftermath().blocking { 23 } else { 34 }
                            / 100
                },
                left: ${ current().left },
                width: ${ current().width() },
                justify: JustifyContent::Center,
                align: AlignItems::Center,
                gap: 6,
                opacity: ${ lettering(game.aftermath()) }
            ) [
                IgnoreHitTest,
            ] {
                View (
                    width: ${ wing(game.aftermath()) },
                    height: 2,
                    bg_color: ${ accent(game.aftermath()) }
                ) [
                    IgnoreHitTest,
                ]
                Column (
                    align: AlignItems::Center,
                    padding: Padding::hv_px(12, 5),
                    bg_color: theme::SCRIM
                ) [
                    IgnoreHitTest,
                ] {
                    Text (
                        style: LABEL,
                        font_size: ${ size(game.aftermath()) },
                        height: ${ line_box(size(game.aftermath())) },
                        text_color: ${ accent(game.aftermath()) },
                        text: ${ title(game.aftermath().outcome) }
                    )
                }
                View (
                    width: ${ wing(game.aftermath()) },
                    height: 2,
                    bg_color: ${ accent(game.aftermath()) }
                ) [
                    IgnoreHitTest,
                ]
            }
            View (
                visible: ${ game.aftermath().holding() },
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL
            ) on Tap { game.update(|g| g.skip_aftermath()); }
        }
    }
}
