//! Scene-following music. The director holds one looping voice per part of the
//! current scene and swaps the whole set when the scene changes.
//!
//! `install` registers the system and starts the menu layers, so the title
//! has music from the first frame. The system also needs the game handle,
//! which `install` cannot see because the model is registered after it: it
//! takes the handle from the first `queue_ui` call (`attach`), or from
//! `install_with_game` when the caller already has it.

use std::cell::RefCell;

use mirui::audio::AudioHandle;
use mirui::prelude::*;

use super::{
    ACHIEVEMENT, BATTLE_ARP, BATTLE_BASS, BATTLE_DRUMS, BATTLE_LEAD, BOSS_ARP, BOSS_BASS,
    BOSS_DRUMS, BOSS_LEAD, CueId, MENU_BASS, MENU_LEAD, MENU_PAD, MENU_SHAKER, MUSIC, RESULTS_LOSE,
    RESULTS_WIN, SHOP_ARP, SHOP_BASS, SHOP_DRUMS, SHOP_LEAD,
};
use crate::model::{GameHandle, Screen};
use crate::sim::Phase;

/// The music a screen and phase call for.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Scene {
    Menu,
    Battle,
    Boss,
    Shop,
    Results,
}

/// Maps the game's screen, arena phase and boss presence to a scene. The level
/// up screen keeps whatever the arena was playing.
pub const fn scene_of(screen: Screen, phase: Phase, boss: bool) -> Scene {
    match screen {
        Screen::Title | Screen::CharSelect | Screen::WeaponSelect => Scene::Menu,
        Screen::Results => Scene::Results,
        Screen::Arena => match phase {
            Phase::Shop => Scene::Shop,
            Phase::Victory | Phase::Defeat => Scene::Results,
            _ => {
                if boss {
                    Scene::Boss
                } else {
                    Scene::Battle
                }
            }
        },
    }
}

/// One looping part and the gain the director plays it at. The gains sit
/// around half scale so the effects, which play at full scale, read over the
/// music.
#[derive(Clone, Copy, Debug)]
pub struct Layer {
    pub cue: CueId,
    pub gain: u8,
}

const fn layer(cue: CueId, gain: u8) -> Layer {
    Layer { cue, gain }
}

pub const MENU_LAYERS: &[Layer] = &[
    layer(MUSIC, 70),
    layer(MENU_PAD, 60),
    layer(MENU_BASS, 72),
    layer(MENU_LEAD, 70),
    layer(MENU_SHAKER, 56),
];
pub const BATTLE_LAYERS: &[Layer] = &[
    layer(BATTLE_BASS, 76),
    layer(BATTLE_ARP, 56),
    layer(BATTLE_LEAD, 66),
    layer(BATTLE_DRUMS, 84),
];
pub const BOSS_LAYERS: &[Layer] = &[
    layer(BOSS_BASS, 70),
    layer(BOSS_ARP, 54),
    layer(BOSS_LEAD, 64),
    layer(BOSS_DRUMS, 86),
];
pub const SHOP_LAYERS: &[Layer] = &[
    layer(SHOP_BASS, 76),
    layer(SHOP_ARP, 60),
    layer(SHOP_LEAD, 64),
    layer(SHOP_DRUMS, 64),
];

/// The looping parts of a scene. Results has none: it plays one phrase.
pub const fn layers(scene: Scene) -> &'static [Layer] {
    match scene {
        Scene::Menu => MENU_LAYERS,
        Scene::Battle => BATTLE_LAYERS,
        Scene::Boss => BOSS_LAYERS,
        Scene::Shop => SHOP_LAYERS,
        Scene::Results => &[],
    }
}

/// The phrase the results screen plays, if the run has a summary.
pub const fn results_cue(victory: Option<bool>) -> Option<CueId> {
    match victory {
        Some(true) => Some(RESULTS_WIN),
        Some(false) => Some(RESULTS_LOSE),
        None => None,
    }
}

struct Director {
    game: Option<GameHandle>,
    scene: Scene,
}

thread_local! {
    static DIRECTOR: RefCell<Director> = const {
        RefCell::new(Director {
            game: None,
            scene: Scene::Menu,
        })
    };
}

/// Forgets the followed game and returns to the menu scene, which is what a
/// fresh install has just started.
pub(super) fn reset() {
    DIRECTOR.with(|director| {
        *director.borrow_mut() = Director {
            game: None,
            scene: Scene::Menu,
        };
    });
}

/// Remembers the game the director follows, the first time it is offered.
pub(super) fn attach(game: &GameHandle) {
    DIRECTOR.with(|director| {
        let mut director = director.borrow_mut();
        if director.game.is_none() {
            director.game = Some(game.clone());
        }
    });
}

/// Starts the looping parts of `scene`.
pub(super) fn start(audio: &AudioHandle, scene: Scene) {
    for part in layers(scene) {
        audio.play_with_gain(part.cue, part.gain);
    }
}

fn stop(audio: &AudioHandle, scene: Scene) {
    for part in layers(scene) {
        audio.stop(part.cue);
    }
}

/// Swaps the music whenever the game's scene changes.
#[system(order = Animation)]
pub fn direct_music(audio: res!(optional AudioHandle)) {
    let Some(audio) = audio.as_deref() else {
        return;
    };
    let game = DIRECTOR.with(|director| director.borrow().game.clone());
    if let Some(game) = game {
        follow(&game, audio);
    }
}

/// The director's step: reads the game's scene and, when it has changed since
/// the last call, stops the old layers, starts the new ones and plays the
/// results phrase if the run has ended. It also stops an achievement phrase
/// that has run its course.
pub(super) fn follow(game: &GameHandle, audio: &AudioHandle) {
    follow_at(game, audio, super::now_ms());
}

/// `follow` at an explicit time.
pub(super) fn follow_at(game: &GameHandle, audio: &AudioHandle, now_ms: u64) {
    let hud = game.hud();
    let boss = hud.boss_name.is_some() || hud.boss_hp_pct > 0;
    let scene = scene_of(game.screen(), hud.phase, boss);
    DIRECTOR.with(|director| {
        let mut director = director.borrow_mut();
        if director.scene == scene {
            return;
        }
        stop(audio, director.scene);
        start(audio, scene);
        if let Some(cue) = results_cue(game.summary().map(|summary| summary.victory)) {
            audio.play(cue);
        }
        director.scene = scene;
    });
    if super::achievement_due(now_ms) {
        audio.stop(ACHIEVEMENT);
    }
}
