//! Screen tree. Exclusive top-level screens switch through reactive `match`
//! branches, and cross-screen overlays mount through reactive `if` branches so
//! inactive subtrees defer display bindings, layout, hit-testing, and paint.
//! Font size and text colour inherit from the root.

pub mod achievements;
pub(crate) mod aftermath;
pub mod arena;
pub mod char_select;
pub mod cine;
pub mod circuit;
pub mod codex;
pub mod levelup;
pub mod live;
pub mod minimap;
pub mod pause;
pub mod pixel_bar;
pub mod records;
pub mod results;
mod route;
mod run_change;
pub mod safe_area;
pub mod sandbox;
pub mod settings;
pub mod shop;
pub mod splash;
pub(crate) mod state;
pub mod surface;
pub mod title;
pub mod touch_hud;
pub mod weapon_select;
pub mod widgets;
pub mod work_order;

use mirui::core::model::ModelHandle;
use mirui::prelude::*;
use mirui::ui::clipboard::{
    ClipboardData, ClipboardError, ClipboardFinished, CopySelection, InspectSelection,
    SelectionState,
};
use mirui::ui::widgets::{ParagraphStyle, Text, TextAlign, TextVerticalAlign};
use mirui::ui::{HitTarget, IgnoreHitTest, InteractionFeedback};

use crate::i18n;
use crate::model::{Cine, Game, Outcome, Screen};
use crate::sim::Phase;
use crate::theme;
use crate::ui::achievements::{achievement_banner, achievements, banner_id};
use crate::ui::aftermath::aftermath;
use crate::ui::arena::arena;
use crate::ui::char_select::char_select;
use crate::ui::cine::cine;
use crate::ui::codex::codex;
use crate::ui::records::records;
use crate::ui::results::results;
use crate::ui::run_change::prompt;
use crate::ui::sandbox::overlay as sandbox_overlay;
use crate::ui::settings::settings;
use crate::ui::splash::splash;
use crate::ui::surface::{Skin, Surface};
use crate::ui::title::title;
use crate::ui::weapon_select::weapon_select;
use crate::ui::widgets::{CAPTION, DIM, LABEL, line_box};
use crate::ui::work_order::overlay as work_order_overlay;

/// Always-visible 0x0 root clipboard host serving both Results receipt copy and
/// Pause seed copy through `mirui 0.64`'s native clipboard pipeline.
#[component]
pub struct ClipboardHost {
    pub game: model!(Game),
}

#[event]
fn inspect_clipboard(
    node: entity!(),
    _request: event!(InspectSelection),
    hosts: query!(ClipboardHost),
) -> Result<SelectionState, ClipboardError> {
    let host = hosts.get(node).ok_or(ClipboardError::Unavailable)?;
    let (selected, serial) = host
        .game
        .read(|g| (!g.pending_copy_text.is_empty(), g.copy_serial));
    Ok(SelectionState::new(selected, serial))
}

#[event]
fn copy_clipboard(
    node: entity!(),
    _request: event!(CopySelection),
    hosts: query!(ClipboardHost),
) -> Result<ClipboardData, ClipboardError> {
    let host = hosts.get(node).ok_or(ClipboardError::Unavailable)?;
    let text = host.game.read(|g| g.pending_copy_text.clone());
    if text.is_empty() {
        return Err(ClipboardError::Unavailable);
    }
    ClipboardData::text(&text)
}

#[view(
    component = ClipboardHost,
    name = "ClipboardHost",
    invalidation = Visual,
    input = (
        inspect_clipboard::callback(),
        copy_clipboard::callback(),
    ),
)]
pub fn paint_clipboard_host(_host: component!(), _paint: paint!()) {}

#[event]
fn on_clipboard_finished(event: event!(ClipboardFinished), game: model!(Game)) {
    let result = event.result;
    game.update(|g| g.on_clipboard_finished(result));
}

const RECEIPT_MODAL_TEXT: StylePreset<Text> = style! {
    font_size: FontSize::pixels(theme::TEXT_CAPTION),
    text_color: ColorToken::OnSurface,
    paragraph: ParagraphStyle::new()
        .with_align(TextAlign::Start)
        .with_vertical_align(TextVerticalAlign::Start),
};

#[compose]
fn copy_modal(game: model!(Game)) -> Entity {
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
                padding: Padding::px(16)
            ) {
                Column (
                    width: @width { Dimension::px((width.to_int() - 32).clamp(240, 560)) },
                    padding: Padding::px(14),
                    row_gap: 10,
                    column_gap: 10,
                    align: AlignItems::Stretch
                ) [
                    Surface {
                        skin: Skin::Panel,
                        accent: theme::COIN,
                    },
                ] {
                    Text (
                        style: LABEL,
                        height: Dimension::px(line_box(theme::TEXT_BODY)),
                        text_color: theme::COIN,
                        text: ${ i18n::COPY_MODAL_TITLE }
                    )
                    Column (
                        width: Dimension::FULL,
                        padding: Padding::px(10),
                        align: AlignItems::Stretch
                    ) [
                        Surface {
                            skin: Skin::Well,
                            accent: theme::EDGE_SOFT,
                        },
                    ] {
                        Text (
                            style: RECEIPT_MODAL_TEXT,
                            width: Dimension::FULL,
                            height: Dimension::px(130),
                            text: ${
                                let _ = game.revision();
                                game.read(|g| g.pending_copy_text.clone())
                            },
                            capacity: 8192
                        )
                    }
                    Row (width: Dimension::FULL, justify: JustifyContent::Center) {
                        View (
                            width: Dimension::px(140),
                            height: Dimension::px(34),
                            align: AlignItems::Center,
                            justify: JustifyContent::Center
                        ) [
                            Surface {
                                skin: Skin::Secondary,
                                accent: ColorToken::Primary,
                            },
                            InteractionFeedback,
                        ] {
                            Text (
                                style: CAPTION,
                                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                                text_color: ColorToken::OnSurface,
                                text: ${ i18n::COPY_MODAL_CLOSE }
                            ) [
                                IgnoreHitTest,
                            ]
                        } on Tap { game.close_copy_modal(); }
                    }
                }
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RootScreen {
    Splash,
    Title,
    Codex,
    Achievements,
    Records,
    CharSelect,
    WeaponSelect,
    Arena,
    Results,
}

fn root_screen(game: &crate::model::GameHandle) -> RootScreen {
    match game.screen() {
        Screen::Splash => RootScreen::Splash,
        Screen::Title => {
            let meta = game.meta_ui().get();
            if !meta.open {
                RootScreen::Title
            } else if meta.records {
                RootScreen::Records
            } else if meta.achievements {
                RootScreen::Achievements
            } else {
                RootScreen::Codex
            }
        }
        Screen::CharSelect => RootScreen::CharSelect,
        Screen::WeaponSelect => RootScreen::WeaponSelect,
        Screen::Arena => RootScreen::Arena,
        Screen::Results => RootScreen::Results,
    }
}

#[compose]
pub fn root(game: model!(Game)) -> Entity {
    ui! {
        Column (
            grow: 1,
            width: Dimension::FULL,
            height: Dimension::FULL,
            font_size: theme::TEXT_CAPTION,
            text_color: ColorToken::OnSurface,
            bg_color: ColorToken::Surface,
            container: true
        ) {
            match ${ root_screen(&game) } {
                RootScreen::Splash => {
                    splash (game.clone())
                }
                RootScreen::Title => {
                    title (game.clone())
                }
                RootScreen::Codex => {
                    codex (game.clone())
                }
                RootScreen::Achievements => {
                    achievements (game.clone())
                }
                RootScreen::Records => {
                    records (game.clone())
                }
                RootScreen::CharSelect => {
                    char_select (game.clone())
                }
                RootScreen::WeaponSelect => {
                    weapon_select (game.clone())
                }
                RootScreen::Arena => {
                    arena (game.clone())
                }
                RootScreen::Results => {
                    results (game.clone())
                }
            }
            if ${ game.screen() == Screen::Arena && game.hud().sandbox_active && !game.paused() } {
                sandbox_overlay (game.clone())
            }
            if ${
                game.screen() == Screen::Arena
                    && (game.hud().work_order_open || game.work_order_open()) && !game.paused()
            } {
                work_order_overlay (game.clone())
            }
            if ${
                game.screen() == Screen::Arena && game.hud().phase == Phase::Arena && !game.paused()
                    && game.cine() != Cine::None
            } {
                cine (game.clone())
            }
            if ${
                game.settings_ui().get().open
                    && (game.screen() == Screen::Title
                        || (game.screen() == Screen::Arena && game.paused()))
            } {
                settings (game.clone())
            }
            if ${
                game.screen() != Screen::Results && banner_id(&game).is_some()
                    && !game.meta_ui().get().open
            } {
                achievement_banner (game.clone())
            }
            if ${ game.pending_run_change().is_some() } {
                prompt (game.clone())
            }
            if ${ game.aftermath().outcome != Outcome::None && !game.paused() } {
                aftermath (game.clone())
            }
            if ${ game.copy_modal_open() } {
                copy_modal (game.clone())
            }
            // Always-visible 0x0 root clipboard host (visible: true so mirui's
            // InputBranch::scan always resolves InspectSelection / CopySelection).
            View (
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::px(0),
                height: Dimension::px(0)
            ) [
                ClipboardHost {
                    game: game.clone(),
                },
                IgnoreHitTest,
            ] on ClipboardFinished(on_clipboard_finished::callback(game.clone()))
        }
    }
}
