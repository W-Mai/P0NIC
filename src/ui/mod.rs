//! Screen tree. Each screen is a `#[compose]` subtree toggled by
//! `visible: ${ game.screen() == Screen::X }`; the arena hosts the level-up,
//! shop and pause overlays. Font size and text colour inherit from the root.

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
pub mod surface;
pub mod title;
pub mod touch_hud;
pub mod weapon_select;
pub mod widgets;

use mirui::prelude::*;

use crate::model::Game;
use crate::ui::achievements::{achievement_banner, achievements};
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
            splash (game.clone())
            title (game.clone())
            char_select (game.clone())
            weapon_select (game.clone())
            arena (game.clone())
            cine (game.clone())
            results (game.clone())
            codex (game.clone())
            achievements (game.clone())
            records (game.clone())
            settings (game.clone())
            achievement_banner (game.clone())
            prompt (game.clone())
            aftermath (game.clone())
        }
    }
}
