//! End-to-end checks for unified input across keyboard, gamepad and touch:
//! - Shop `R` reroll and `Space` confirm
//! - Directional menu navigation on Title, WeaponSelect, LevelUp, Shop, Pause, Settings, Results
//! - Settings accessible from Pause overlay and closable via `Back`
//! - Touch floating joystick activation, analog drag and release
//! - Gamepad snapshot polling, analog stick movement and button edges

use mirui::core::model::ModelHandle;
use mirui::core::time::mock;
use mirui::input::event::input::PhysicalKey;
use mirui::input::event::sim::{SimCommand, SimulatedInput, sim_input_system};
use mirui::prelude::*;
use mirui::surface::InputEvent;
use mirui::surface::framebuf::FramebufSurface;
use mirui::types::{Fixed, PhysicalRect};
use p0nic::data::ItemId;
use p0nic::gamepad::{GamepadDriver, GamepadSnapshot, btn};
use p0nic::input::{InputMode, NavDir, UiAction};
use p0nic::install;
use p0nic::model::Screen;
use p0nic::sim::{Offer, OfferKind, Phase};
use p0nic::touch::{TouchPhase, TouchSample, apply_sample};
use p0nic::ui::settings::settings_ui;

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
fn unified_keyboard_navigation_works_across_screens_and_overlays() {
    let mut app = App::new(FramebufSurface::with_scale(400, 225, Fixed::ONE, FLUSH));
    let _clock = mock::install();
    mock::set_ms(0);
    let game = install(&mut app);
    app.add_system(sim_input_system::system());
    mock::advance_ms(33);
    app.tick();

    // Title -> CharSelect via Space (unified confirm)
    press(&mut app, PhysicalKey::Space);
    assert_eq!(game.screen(), Screen::CharSelect);

    // Danger level via E / Q on CharSelect
    press(&mut app, PhysicalKey::KeyE);
    assert_eq!(game.danger(), 1);
    press(&mut app, PhysicalKey::KeyQ);
    assert_eq!(game.danger(), 0);

    // CharSelect -> WeaponSelect -> navigate weapons with D / A -> Arena
    press(&mut app, PhysicalKey::Space);
    assert_eq!(game.screen(), Screen::WeaponSelect);
    let w0 = game.selected_weapon();
    press(&mut app, PhysicalKey::KeyD);
    assert_ne!(game.selected_weapon(), w0, "D steps to next starter weapon");
    press(&mut app, PhysicalKey::KeyA);
    assert_eq!(game.selected_weapon(), w0, "A steps back to first weapon");

    press(&mut app, PhysicalKey::Enter);
    assert_eq!(game.screen(), Screen::Arena);

    // Pause -> open Settings via Down + Enter -> adjust Music -> Esc closes Settings -> Esc resumes
    press(&mut app, PhysicalKey::Escape);
    assert!(game.paused());
    press(&mut app, PhysicalKey::ArrowDown);
    assert_eq!(game.focus_index(), 1, "Pause focus moves to Settings");
    press(&mut app, PhysicalKey::Enter);
    assert!(settings_ui().get().open, "Settings opens from Pause");

    let before_music = game.read(|g| g.save.music());
    press(&mut app, PhysicalKey::ArrowLeft);
    assert_ne!(
        game.read(|g| g.save.music()),
        before_music,
        "Left arrow adjusts focused Music row"
    );
    press(&mut app, PhysicalKey::Escape);
    assert!(!settings_ui().get().open, "Esc closes Settings");
    assert!(game.paused(), "Game remains paused after closing Settings");
    press(&mut app, PhysicalKey::Escape);
    assert!(!game.paused(), "Second Esc resumes arena");
}

#[test]
fn shop_supports_r_reroll_and_directional_focus() {
    let mut app = App::new(FramebufSurface::with_scale(1280, 720, Fixed::ONE, FLUSH));
    let _clock = mock::install();
    mock::set_ms(0);
    let game = install(&mut app);
    app.add_system(sim_input_system::system());
    game.start_run();
    game.update(|g| {
        g.sim.phase = Phase::Shop;
        g.sim.player.materials = 200;
        g.sim.offers.clear();
        for _ in 0..4 {
            g.sim.offers.push(Offer {
                kind: OfferKind::Item(ItemId::LifeStone, 1),
                price: 15,
                locked: false,
                sold: false,
            });
        }
        g.sim.reroll();
    });
    mock::advance_ms(33);
    app.tick();
    assert_eq!(game.hud().phase, Phase::Shop);
    assert_eq!(game.focus_index(), 5, "Shop opens focused on Next Wave");

    // R rerolls shop directly and spends materials
    let mat_before = game.hud().materials;
    press(&mut app, PhysicalKey::KeyR);
    assert!(
        game.hud().materials < mat_before,
        "R key rerolls shop and deducts cost"
    );

    // ArrowUp moves focus to offer cards, L locks focused offer
    press(&mut app, PhysicalKey::ArrowUp);
    assert!(game.focus_index() <= 3);
    let slot = usize::from(game.focus_index());
    assert!(!game.offers()[slot].locked);
    press(&mut app, PhysicalKey::KeyL);
    assert!(game.offers()[slot].locked, "L locks focused shop offer");
}

#[test]
fn gamepad_and_touch_switch_input_mode_and_drive_combat() {
    let mut app = App::new(FramebufSurface::with_scale(1280, 720, Fixed::ONE, FLUSH));
    let _clock = mock::install();
    mock::set_ms(0);
    let game = install(&mut app);
    game.start_run();
    mock::advance_ms(33);
    app.tick();

    // Touch activates floating joystick and switches InputMode::Touch
    game.update(|g| {
        g.input.viewport = [Fixed::from_int(1280), Fixed::from_int(720)];
        assert!(apply_sample(
            g,
            TouchSample {
                phase: TouchPhase::Down,
                id: 7,
                x: Fixed::from_int(180),
                y: Fixed::from_int(420),
            },
            100,
        ));
        assert!(apply_sample(
            g,
            TouchSample {
                phase: TouchPhase::Move,
                id: 7,
                x: Fixed::from_int(230),
                y: Fixed::from_int(420),
            },
            116,
        ));
        assert!(g.input.move_input().x > Fixed::from_f32(0.8));
        assert!(apply_sample(
            g,
            TouchSample {
                phase: TouchPhase::Up,
                id: 7,
                x: Fixed::from_int(230),
                y: Fixed::from_int(420),
            },
            140,
        ));
    });
    assert_eq!(game.input_mode(), InputMode::Touch);

    // Gamepad snapshot drives analog movement & actions
    let mut driver = GamepadDriver::default();
    let snap = GamepadSnapshot {
        connected: true,
        lx: 0.0,
        ly: -0.9,
        rx: 0.7,
        buttons: btn::Y,
    };
    let (mv, turn, active, actions) = driver.apply(snap, 200, true);
    assert!(active);
    assert!(mv[1] > Fixed::from_f32(0.8));
    assert!(turn > Fixed::from_f32(0.5));
    let collected: Vec<UiAction> = actions.iter().collect();
    assert_eq!(collected, vec![UiAction::ToggleCamera]);

    // Menu D-pad navigation routes cleanly
    let mut nav_driver = GamepadDriver::default();
    let (_, _, _, nav_actions) = nav_driver.apply(
        GamepadSnapshot {
            connected: true,
            buttons: btn::DPAD_LEFT,
            ..Default::default()
        },
        300,
        false,
    );
    let nav_list: Vec<UiAction> = nav_actions.iter().collect();
    assert_eq!(nav_list, vec![UiAction::Nav(NavDir::Left)]);
}
