//! Tower P0 Work Order choice modal overlay (Spec 03 §3.2).
//!
//! Mounted above Arena HUD and below Pause/Settings only while
//! `game.screen() == Screen::Arena && game.hud().work_order_open && !game.paused()`.
//! Split into compact `#[compose]` sub-components to keep WASM functions well
//! under Safari's 100 KB OMG JIT ceiling.

use mirui::core::i18n::Phrase;
use mirui::core::model::ModelHandle;
use mirui::prelude::*;
use mirui::ui::layout::FlexDirection;
use mirui::ui::widgets::{ParagraphStyle, Text, TextAlign, TextOverflow, TextVerticalAlign};
use mirui::ui::{HitTarget, IgnoreHitTest, InteractionFeedback};

use crate::input::InputMode;
use crate::model::{Game, GameHandle};
use crate::theme;
use crate::ui::live::{Glint, Pulse};
use crate::ui::safe_area;
use crate::ui::surface::{Skin, Surface, SurfaceTrim};
use crate::ui::widgets::{
    CAPTION, DIM, LABEL, digit_cap, gap, is_compact, is_portrait, key_cap, line_box, pick,
};

/// Layout marker on the Work Order modal panel for headless viewport tests.
#[component]
pub struct WorkOrderModal;

/// Layout marker on each selectable Work Order option card (`0..=2`).
#[component]
pub struct WorkOrderOptionCard {
    pub index: u8,
}

const OPTION_TITLE_STYLE: StylePreset<Text> = style! {
    font_size: FontSize::pixels(theme::TEXT_CAPTION),
    text_color: ColorToken::OnSurface,
    paragraph: ParagraphStyle::new()
        .with_align(TextAlign::Start)
        .with_vertical_align(TextVerticalAlign::Center)
        .with_max_lines(1)
        .with_overflow(TextOverflow::Ellipsis),
};

const OPTION_DETAIL_WRAP: StylePreset<Text> = style! {
    font_size: FontSize::pixels(theme::TEXT_CAPTION),
    text_color: ColorToken::OnSurfaceVariant,
    paragraph: ParagraphStyle::new()
        .with_align(TextAlign::Start)
        .with_vertical_align(TextVerticalAlign::Center)
        .with_max_lines(2)
        .with_overflow(TextOverflow::Ellipsis),
};

const OPTION_DETAIL_SINGLE: StylePreset<Text> = style! {
    font_size: FontSize::pixels(theme::TEXT_CAPTION),
    text_color: ColorToken::OnSurfaceVariant,
    paragraph: ParagraphStyle::new()
        .with_align(TextAlign::Start)
        .with_vertical_align(TextVerticalAlign::Center)
        .with_max_lines(1)
        .with_overflow(TextOverflow::Ellipsis),
};

fn active_kind(game: &GameHandle) -> crate::sim::WorkOrderKind {
    let _ = game.revision();
    let _ = game.hud();
    game.read(|g| g.sim.work_order.kind)
}

fn work_order_title(game: &GameHandle) -> Phrase {
    let (en, zh) = active_kind(game).name();
    Phrase::new(en, zh)
}

fn work_order_subtitle(game: &GameHandle) -> Phrase {
    let (en, zh) = active_kind(game).subtitle();
    Phrase::new(en, zh)
}

fn work_order_option_label(game: &GameHandle, opt: u8) -> Phrase {
    let (en, zh) = active_kind(game).option_label(opt);
    Phrase::new(en, zh)
}

fn work_order_option_detail(game: &GameHandle, opt: u8) -> Phrase {
    let (en, zh) = active_kind(game).option_detail(opt);
    Phrase::new(en, zh)
}

fn option_enabled(game: &GameHandle, opt: u8) -> bool {
    let _ = game.revision();
    game.read(|g| g.sim.work_order_option_enabled(opt))
}

fn option_accent(opt: u8, enabled: bool) -> ColorToken {
    if !enabled {
        return theme::EDGE_SOFT;
    }
    match opt {
        0 => ColorToken::Error,
        1 => theme::METER_SHIELD,
        _ => ColorToken::Secondary,
    }
}

fn option_focused(game: &GameHandle, opt: u8) -> bool {
    game.input_mode() != InputMode::Touch && game.focus_index().min(2) == opt
}

/// Full-screen Work Order choice modal overlay (backdrop scrim + centered panel).
#[compose]
pub fn overlay(game: model!(Game)) -> Entity {
    ui! {
        Column (
            position: Position::Absolute,
            top: 0,
            left: 0,
            width: Dimension::FULL,
            height: Dimension::FULL,
            bg_color: DIM,
            container: true
        ) [
            HitTarget,
        ] {
            Column (
                style: ${ safe_area::inset_style() },
                align: AlignItems::Center,
                justify: JustifyContent::Center,
                padding: @width { Padding::px(pick(width, 6, 16)) },
                container: true
            ) {
                work_order_panel (game.clone())
            }
        }
    }
}

#[compose]
fn work_order_panel(game: model!(Game)) -> Entity {
    ui! {
        Column (
            width: @width { Dimension::px((width.to_int() - pick(width, 16, 48)).clamp(260, 560)) },
            padding: @width { Padding::px(pick(width, 8, 14)) },
            row_gap: @width { gap(width, 4, 10) },
            column_gap: @width { gap(width, 4, 10) },
            align: AlignItems::Stretch,
            container: true
        ) [
            WorkOrderModal,
            Surface {
                skin: Skin::Panel,
                accent: ColorToken::Error,
            },
            SurfaceTrim {
                accent_edge: Some(true),
                accent_band: Some(true),
                ..Default::default()
            },
            Glint {
                game: game.clone(),
                period_ms: 4200,
            },
            HitTarget,
        ] {
            work_order_header (game.clone())
            Text (
                visible: ${ is_portrait() },
                width: Dimension::FULL,
                style: OPTION_DETAIL_WRAP,
                height: Dimension::px(line_box(theme::TEXT_CAPTION) * 2),
                text_color: ColorToken::OnSurface,
                text: ${ work_order_subtitle(&game) }
            )
            Text (
                visible: ${ !is_portrait() },
                width: Dimension::FULL,
                style: OPTION_DETAIL_SINGLE,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text_color: ColorToken::OnSurface,
                text: ${ work_order_subtitle(&game) }
            )
            Column (
                width: Dimension::FULL,
                row_gap: @width { gap(width, 4, 8) },
                column_gap: @width { gap(width, 4, 8) },
                align: AlignItems::Stretch
            ) {
                work_order_option_card (game.clone(), 0)
                work_order_option_card (game.clone(), 1)
                work_order_option_card (game.clone(), 2)
            }
            work_order_footer (game.clone())
        }
    }
}

#[compose]
fn work_order_header(game: model!(Game)) -> Entity {
    ui! {
        Row (
            width: Dimension::FULL,
            gap: theme::GAP_XS,
            align: AlignItems::Center,
            justify: JustifyContent::SpaceBetween
        ) {
            Row (
                grow: 1,
                min_width: 0,
                gap: theme::GAP_XS,
                align: AlignItems::Center
            ) [
                IgnoreHitTest,
            ] {
                Surface (
                    skin: Skin::Badge,
                    accent: ColorToken::Error,
                    height: Dimension::px(20),
                    padding: Padding::hv_px(6, 0),
                    align: AlignItems::Center,
                    justify: JustifyContent::Center,
                    shrink: 0
                ) [
                    SurfaceTrim {
                        accent_edge: Some(true),
                        ..Default::default()
                    },
                    IgnoreHitTest,
                ] {
                    Text (
                        style: LABEL,
                        font_size: theme::TEXT_CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: theme::COIN,
                        text: ${ Phrase::new("P0 WORK ORDER", "P0 突发工单") }
                    )
                }
                Text (
                    grow: 1,
                    min_width: 0,
                    style: OPTION_TITLE_STYLE,
                    font_size: @width { pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY) },
                    height: @width { Dimension::px(line_box(pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY))) },
                    text_color: theme::COIN,
                    text: ${ work_order_title(&game) }
                )
            }
            Surface (
                skin: Skin::Quiet,
                accent: theme::EDGE,
                height: Dimension::px(22),
                padding: Padding::hv_px(6, 0),
                gap: 4,
                shrink: 0,
                align: AlignItems::Center,
                justify: JustifyContent::Center
            ) [
                InteractionFeedback,
            ] {
                Text (
                    style: CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ColorToken::OnSurfaceVariant,
                    text: ${ Phrase::new("Close", "关闭") }
                ) [
                    IgnoreHitTest,
                ]
                View (visible: ${ game.input_mode() != InputMode::Touch }) [
                    IgnoreHitTest,
                ] {
                    key_cap ("Esc")
                }
            } on Tap { game.close_work_order(); }
        }
    }
}

#[compose]
fn work_order_option_card(game: model!(Game), opt: u8) -> Entity {
    ui! {
        Surface (
            skin: ${
                let enabled = option_enabled(&game, opt);
                if !enabled {
                    Skin::CardMuted
                } else if option_focused(&game, opt) {
                    Skin::CardSelected
                } else {
                    Skin::Card
                }
            },
            accent: ${ option_accent(opt, option_enabled(&game, opt)) },
            direction: FlexDirection::Row,
            width: Dimension::FULL,
            padding: @width { Padding::hv_px(pick(width, 8, 12), pick(width, 4, 8)) },
            gap: theme::GAP_SM,
            align: AlignItems::Center
        ) [
            WorkOrderOptionCard { index: opt },
            SurfaceTrim {
                left_pillar: Some(true),
                accent_edge: Some(true),
                ..Default::default()
            },
            InteractionFeedback,
        ] {
            View (
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL,
                visible: ${ option_enabled(&game, opt) && option_focused(&game, opt) }
            ) [
                Pulse {
                    game: game.clone(),
                    accent: ColorToken::Primary,
                    period_ms: 1600,
                },
                IgnoreHitTest,
            ]
            View (
                visible: ${ game.input_mode() != InputMode::Touch },
                shrink: 0
            ) [
                IgnoreHitTest,
            ] {
                digit_cap (opt + 1)
            }
            Column (
                grow: 1,
                min_width: 0,
                row_gap: 2,
                column_gap: 2,
                align: AlignItems::Stretch
            ) [
                IgnoreHitTest,
            ] {
                Row (
                    width: Dimension::FULL,
                    gap: theme::GAP_XS,
                    align: AlignItems::Center,
                    justify: JustifyContent::SpaceBetween
                ) [
                    IgnoreHitTest,
                ] {
                    Text (
                        grow: 1,
                        min_width: 0,
                        style: OPTION_TITLE_STYLE,
                        font_size: @width { pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY) },
                        height: @width { Dimension::px(line_box(pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY))) },
                        text_color: ${
                            if !option_enabled(&game, opt) {
                                ColorToken::OnSurfaceVariant
                            } else if opt == 0 && option_focused(&game, opt) {
                                theme::COIN
                            } else {
                                option_accent(opt, true)
                            }
                        },
                        text: ${ work_order_option_label(&game, opt) }
                    )
                    Surface (
                        visible: ${ !option_enabled(&game, opt) },
                        skin: Skin::Badge,
                        accent: theme::EDGE_SOFT,
                        height: Dimension::px(18),
                        padding: Padding::hv_px(5, 0),
                        align: AlignItems::Center,
                        justify: JustifyContent::Center,
                        shrink: 0
                    ) [
                        IgnoreHitTest,
                    ] {
                        Text (
                            style: CAPTION,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text_color: ColorToken::OnSurfaceVariant,
                            text: ${ Phrase::new("Locked", "条件不足") }
                        )
                    }
                }
                Text (
                    visible: ${ is_portrait() },
                    width: Dimension::FULL,
                    style: OPTION_DETAIL_WRAP,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION) * 2),
                    text_color: ${
                        if option_enabled(&game, opt) {
                            ColorToken::OnSurface
                        } else {
                            ColorToken::OnSurfaceVariant
                        }
                    },
                    text: ${ work_order_option_detail(&game, opt) }
                )
                Text (
                    visible: ${ !is_portrait() },
                    width: Dimension::FULL,
                    style: OPTION_DETAIL_SINGLE,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ${
                        if option_enabled(&game, opt) {
                            ColorToken::OnSurface
                        } else {
                            ColorToken::OnSurfaceVariant
                        }
                    },
                    text: ${ work_order_option_detail(&game, opt) }
                )
            }
        } on Tap {
            if option_enabled(&game, opt) {
                game.resolve_work_order(opt);
            }
        }
    }
}

#[compose]
fn work_order_footer(game: model!(Game)) -> Entity {
    ui! {
        Row (
            visible: @width { !is_compact(width) && game.input_mode() != InputMode::Touch },
            width: Dimension::FULL,
            gap: theme::GAP_XS,
            align: AlignItems::Center,
            justify: JustifyContent::Center
        ) [
            IgnoreHitTest,
        ] {
            Text (
                style: CAPTION,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text_color: ColorToken::OnSurfaceVariant,
                text: ${
                    Phrase::new(
                        "[1/2/3] Choose  ·  [Esc] Leave Beacon",
                        "[1/2/3] 选择  ·  [Esc] 暂不处理",
                    )
                }
            )
        }
    }
}
