//! Headless checks for the character-select lock state: the model refuses a
//! locked hero, and the screen paints locked cards differently from open ones.

use std::cell::RefCell;

use mirui::core::model::ModelHandle;
use mirui::core::time::mock;
use mirui::prelude::*;
use mirui::surface::framebuf::FramebufSurface;
use mirui::types::{Fixed, PhysicalRect};
use p0nic::data::CharacterId;
use p0nic::install;
use p0nic::model::Screen;
use p0nic::sim::MetaState;

thread_local! {
    static FRAME: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

fn flush(buf: &[u8], _area: PhysicalRect) {
    FRAME.with(|frame| {
        let mut frame = frame.borrow_mut();
        frame.clear();
        frame.extend_from_slice(buf);
    });
}

/// A meta that clears every roster unlock rule.
fn unlocked_meta() -> MetaState {
    let mut meta = MetaState {
        runs: 99,
        boss_kills: 99,
        ..MetaState::default()
    };
    for count in meta.item_count.iter_mut().take(20) {
        *count = 1;
    }
    meta
}

/// Render the character select with `meta` and return the last frame.
fn render(meta: Option<MetaState>) -> Vec<u8> {
    let mut app = App::new(
        FramebufSurface::builder(1280, 720, flush as fn(&[u8], PhysicalRect))
            .scale(Fixed::ONE)
            .build(),
    );
    let game = install(&mut app);
    if let Some(meta) = meta {
        game.update(|state| state.set_meta(meta));
    }
    game.confirm();
    for _ in 0..40 {
        mock::advance_ms(16);
        app.tick();
    }
    FRAME.with(|frame| frame.borrow().clone())
}

#[test]
fn fresh_save_locks_the_roster_tail() {
    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::new(
        FramebufSurface::builder(400, 225, flush as fn(&[u8], PhysicalRect))
            .scale(Fixed::ONE)
            .build(),
    );
    let game = install(&mut app);
    mock::advance_ms(16);
    app.tick();
    game.confirm();
    assert_eq!(game.read(|state| state.screen), Screen::CharSelect);

    let unlocked = game.read(|state| {
        CharacterId::ALL
            .iter()
            .filter(|character| state.character_unlocked(**character))
            .count()
    });
    assert_eq!(unlocked, 6, "a fresh save opens the first six heroes");

    // Picking a locked hero is refused, however it is asked for.
    let before = game.read(|state| state.selected_character);
    game.update(|state| state.select_character(CharacterId::RubberDuck));
    assert_eq!(
        game.read(|state| state.selected_character),
        before,
        "a locked hero cannot be selected"
    );
    game.update(|state| {
        state.set_meta(unlocked_meta());
        state.select_character(CharacterId::RubberDuck);
    });
    assert_eq!(
        game.read(|state| state.selected_character),
        CharacterId::RubberDuck,
        "the same hero is selectable once its rule is met"
    );
}

#[test]
fn locked_cards_paint_differently_from_open_ones() {
    let _clock = mock::install();
    mock::set_ms(0);
    let fresh = render(None);
    let opened = render(Some(unlocked_meta()));
    assert_eq!(fresh.len(), opened.len(), "both frames are the same size");
    let differing = fresh
        .iter()
        .zip(opened.iter())
        .filter(|(a, b)| a != b)
        .count();
    assert!(
        differing > 1_000,
        "the locked roster paints differently ({differing} bytes differ)"
    );
}
