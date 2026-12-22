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
pub mod settings;
pub mod shop;
pub mod splash;
pub(crate) mod state;
pub mod surface;
pub mod title;
pub mod touch_hud;
pub mod weapon_select;
pub mod widgets;

use mirui::prelude::*;

use crate::model::{Cine, Game, Outcome, Screen};
use crate::sim::Phase;
use crate::ui::achievements::{achievement_banner, achievements, banner_id};
use crate::ui::aftermath::aftermath;
use crate::ui::arena::arena;
use crate::ui::char_select::char_select;
use crate::ui::cine::cine;
use crate::ui::codex::codex;
use crate::ui::records::records;
use crate::ui::results::results;
use crate::ui::run_change::prompt;
use crate::ui::settings::settings;
use crate::ui::splash::splash;
use crate::ui::title::title;
use crate::ui::weapon_select::weapon_select;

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
            font_size: 12,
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
            if ${
                game.screen() == Screen::Arena
                    && game.hud().phase == Phase::Arena
                    && !game.paused()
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
                game.screen() != Screen::Results
                    && banner_id(&game).is_some()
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
        }
    }
}
