//! Headless check that the roster is fully reachable from the keyboard: the
//! digit keys still pick the first ten, and the arrows walk the rest of the
//! grid a card or a row at a time, clamped at both ends.

use mirui::core::model::ModelHandle;
use mirui::core::time::mock;
use mirui::input::event::input::PhysicalKey;
use mirui::input::event::sim::{SimCommand, SimulatedInput, sim_input_system};
use mirui::prelude::*;
use mirui::surface::InputEvent;
use mirui::surface::framebuf::FramebufSurface;
use mirui::types::{Fixed, PhysicalRect};
use potato_bro::data::CharacterId;
use potato_bro::install;
use potato_bro::model::{CHAR_SELECT_PER_ROW, Screen};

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

#[test]
fn arrows_and_digits_reach_every_character() {
    let mut app = App::new(FramebufSurface::with_scale(400, 225, Fixed::ONE, FLUSH));
    let _clock = mock::install();
    mock::set_ms(0);
    let game = install(&mut app);
    app.add_system(sim_input_system::system());
    mock::advance_ms(33);
    app.tick();

    // Into the character select.
    press(&mut app, PhysicalKey::Enter);
    assert_eq!(game.read(|state| state.screen), Screen::CharSelect);

    let index = || {
        game.read(|state| {
            CharacterId::ALL
                .iter()
                .position(|character| *character == state.selected_character)
                .expect("selection is on the roster")
        })
    };
    assert_eq!(index(), 0, "the roster opens on the first character");

    // Digits still pick the first ten: 5 is the fifth card, 0 the tenth.
    press(&mut app, PhysicalKey::Digit5);
    assert_eq!(index(), 4, "digit 5 selects the fifth card");
    press(&mut app, PhysicalKey::Digit0);
    assert_eq!(index(), 9, "digit 0 selects the tenth card");

    // Arrows walk the grid: one card across, one row up or down.
    press(&mut app, PhysicalKey::ArrowLeft);
    assert_eq!(index(), 8, "left moves one card back");
    press(&mut app, PhysicalKey::ArrowRight);
    assert_eq!(index(), 9, "right moves one card on");
    press(&mut app, PhysicalKey::ArrowDown);
    assert_eq!(index(), 9 + CHAR_SELECT_PER_ROW, "down moves one row");
    press(&mut app, PhysicalKey::ArrowUp);
    assert_eq!(index(), 9, "up moves one row back");

    // The last row is reachable, and both ends clamp instead of wrapping.
    press(&mut app, PhysicalKey::ArrowDown);
    press(&mut app, PhysicalKey::ArrowDown);
    assert_eq!(
        index(),
        CharacterId::ALL.len() - 1,
        "down reaches the last card"
    );
    press(&mut app, PhysicalKey::ArrowRight);
    assert_eq!(
        index(),
        CharacterId::ALL.len() - 1,
        "right clamps at the end"
    );
    for _ in 0..CharacterId::ALL.len() {
        press(&mut app, PhysicalKey::ArrowLeft);
    }
    assert_eq!(index(), 0, "left clamps at the first card");
    press(&mut app, PhysicalKey::ArrowUp);
    assert_eq!(index(), 0, "up clamps on the first row");
}
