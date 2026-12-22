//! Headless check that the roster is fully reachable from the keyboard: the
//! digit keys still pick the first ten, and the arrows walk the rest of the
//! grid a card or a row at a time, clamped at both ends. A fresh save only
//! opens the first six heroes, so the lock has its own checks here too.

use mirui::core::model::ModelHandle;
use mirui::core::time::mock;
use mirui::input::event::input::PhysicalKey;
use mirui::input::event::sim::{SimCommand, SimulatedInput, sim_input_system};
use mirui::prelude::*;
use mirui::surface::InputEvent;
use mirui::surface::framebuf::FramebufSurface;
use mirui::types::{Fixed, PhysicalRect};
use p0nic::data::CharacterId;
use p0nic::install;
use p0nic::model::{CHAR_SELECT_PER_ROW, GameHandle, Screen};
use p0nic::sim::MetaState;

type Flush = fn(&[u8], PhysicalRect);
const FLUSH: Flush = |_buf, _area| {};

fn key_event(key: PhysicalKey, pressed: bool) -> InputEvent {
    InputEvent::Key {
        physical: Some(key),
        code: 0,
        pressed,
        modifiers: Some(Default::default()),
        repeat: Some(false),
    }
}

fn press<B: Surface, F: RendererFactory<B>>(app: &mut App<B, F>, key: PhysicalKey) {
    app.add_resource(SimulatedInput::new(vec![
        SimCommand::at(0, key_event(key, true)),
        SimCommand::at(0, key_event(key, false)),
    ]));
    app.tick();
}

/// A save that has met every unlock rule: enough runs, boss kills and finds.
fn unlock_all(game: &GameHandle) {
    let mut meta = MetaState {
        runs: 99,
        boss_kills: 99,
        ..Default::default()
    };
    for count in meta.item_count.iter_mut().take(20) {
        *count = 1;
    }
    game.set_meta(meta);
}

fn index(game: &GameHandle) -> usize {
    game.read(|state| {
        CharacterId::ALL
            .iter()
            .position(|character| *character == state.selected_character)
            .expect("selection is on the roster")
    })
}

#[test]
fn arrows_and_digits_reach_every_character() {
    let mut app = App::new(
        FramebufSurface::builder(400, 225, FLUSH)
            .scale(Fixed::ONE)
            .build(),
    );
    let _clock = mock::install();
    mock::set_ms(0);
    let game = install(&mut app);
    app.add_system(sim_input_system::system());
    mock::advance_ms(33);
    app.tick();

    // Into the character select.
    press(&mut app, PhysicalKey::Enter);
    assert_eq!(game.read(|state| state.screen), Screen::CharSelect);
    unlock_all(&game);
    assert_eq!(index(&game), 0, "the roster opens on the first character");

    // Digits still pick the first ten: 5 is the fifth card, 0 the tenth.
    press(&mut app, PhysicalKey::Digit5);
    assert_eq!(index(&game), 4, "digit 5 selects the fifth card");
    press(&mut app, PhysicalKey::Digit0);
    assert_eq!(index(&game), 9, "digit 0 selects the tenth card");

    // Arrows walk the grid: one card across, one row up or down.
    press(&mut app, PhysicalKey::ArrowLeft);
    assert_eq!(index(&game), 8, "left moves one card back");
    press(&mut app, PhysicalKey::ArrowRight);
    assert_eq!(index(&game), 9, "right moves one card on");
    press(&mut app, PhysicalKey::ArrowDown);
    assert_eq!(index(&game), 9 + CHAR_SELECT_PER_ROW, "down moves one row");
    press(&mut app, PhysicalKey::ArrowUp);
    assert_eq!(index(&game), 9, "up moves one row back");

    // The last row is reachable, and neither axis wraps.
    press(&mut app, PhysicalKey::ArrowDown);
    assert_eq!(index(&game), 9 + CHAR_SELECT_PER_ROW, "down moves one row");
    press(&mut app, PhysicalKey::ArrowDown);
    assert_eq!(
        index(&game),
        9 + CHAR_SELECT_PER_ROW,
        "down stays on the last row"
    );
    press(&mut app, PhysicalKey::ArrowRight);
    press(&mut app, PhysicalKey::ArrowRight);
    assert_eq!(
        index(&game),
        CharacterId::ALL.len() - 1,
        "right reaches the last card"
    );
    press(&mut app, PhysicalKey::ArrowRight);
    assert_eq!(
        index(&game),
        CharacterId::ALL.len() - 1,
        "right stops at the end"
    );
    for _ in 0..CharacterId::ALL.len() {
        press(&mut app, PhysicalKey::ArrowLeft);
    }
    assert_eq!(index(&game), 0, "left stops at the first card");
    press(&mut app, PhysicalKey::ArrowUp);
    assert_eq!(index(&game), 0, "up stays on the first row");
}

#[test]
fn locked_heroes_cannot_be_selected() {
    let mut app = App::new(
        FramebufSurface::builder(400, 225, FLUSH)
            .scale(Fixed::ONE)
            .build(),
    );
    let _clock = mock::install();
    mock::set_ms(0);
    let game = install(&mut app);
    app.add_system(sim_input_system::system());
    mock::advance_ms(33);
    app.tick();
    press(&mut app, PhysicalKey::Enter);
    assert_eq!(game.read(|state| state.screen), Screen::CharSelect);

    let guardian = CharacterId::ALL[6];
    assert!(!game.character_unlocked(guardian), "a fresh save locks");
    assert_ne!(guardian, CharacterId::ALL[0]);

    // Digit 7 names a locked card: the selection stays where it was.
    press(&mut app, PhysicalKey::Digit7);
    assert_eq!(index(&game), 0, "a digit on a locked card does nothing");

    // The arrows skip locked cards. On a fresh save the sixth hero is the last
    // playable one, so the walk stops there instead of stepping onto a lock.
    for _ in 0..CharacterId::ALL.len() {
        press(&mut app, PhysicalKey::ArrowRight);
    }
    assert_eq!(index(&game), 5, "the walk stops on the last open hero");
    assert!(game.character_unlocked(CharacterId::ALL[5]));
    press(&mut app, PhysicalKey::ArrowDown);
    assert_eq!(index(&game), 5, "down does not step onto a locked row");

    // A tap on a locked card is refused, and Enter still leaves with the
    // hero that is actually selected.
    game.select_character(guardian);
    assert_eq!(index(&game), 5, "selecting a locked hero is refused");
    press(&mut app, PhysicalKey::Enter);
    assert_eq!(game.read(|state| state.screen), Screen::WeaponSelect);

    // Meeting the rule opens the hero.
    unlock_all(&game);
    assert!(game.character_unlocked(guardian));
    game.select_character(guardian);
    assert_eq!(index(&game), 6);
}
