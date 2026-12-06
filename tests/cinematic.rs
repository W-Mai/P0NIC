//! Headless cinematic checks: the boss beat state machine, slow motion, skip,
//! damage immunity and the off-screen boss marker. Model handles and simulated
//! input only — no direct World access. The wave-5 boss is summoned the way the
//! screenshot scenes set up their cast, so the beat is reached deterministically.

use mirui::core::model::ModelHandle;
use mirui::core::time::mock;
use mirui::input::event::input::PhysicalKey;
use mirui::input::event::sim::{SimCommand, SimulatedInput, sim_input_system};
use mirui::prelude::*;
use mirui::surface::InputEvent;
use mirui::types::Fixed;
use potato_bro::data::WeaponId;
use potato_bro::install;
use potato_bro::model::{Autoplay, Cine, GameHandle, Screen};
use potato_bro::view::arena::camera::boss_indicator;

const STEP_MS: u64 = 16;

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

fn tick<B: Surface, F: RendererFactory<B>>(app: &mut App<B, F>, game: &GameHandle) {
    // Keep only the boss so the telegraph second cannot chip the player.
    game.update(|g| {
        g.sim.enemies.retain(|e| e.kind.def().boss);
    });
    mock::advance_ms(STEP_MS);
    app.tick();
}

#[test]
fn intro_slows_time_and_shields_the_player() {
    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::headless(400, 225);
    let game = install(&mut app);
    app.add_system(sim_input_system::system());
    game.select_weapon(WeaponId::Missile);
    game.confirm();
    game.confirm();
    game.confirm();
    game.set_autoplay(Autoplay::Move);
    assert_eq!(game.screen(), Screen::Arena);
    assert!(boss_indicator().is_none());
    game.update(|g| {
        g.sim.wave = 5;
        g.sim.summon_boss();
        g.sim.enemies.clear();
        g.sim.hazards.clear();
    });
    let mut saw_warn = false;
    for _ in 0..600 {
        if matches!(game.cine(), Cine::BossIntro { .. }) {
            break;
        }
        saw_warn |= matches!(game.cine(), Cine::BossWarn { .. });
        tick(&mut app, &game);
    }
    assert!(saw_warn, "the telegraph second never raised BossWarn");
    assert!(matches!(game.cine(), Cine::BossIntro { major: true, .. }));
    assert!(boss_indicator().is_some());
    let hp = game.hud().hp;
    for _ in 0..20 {
        tick(&mut app, &game);
    }
    assert!(game.time_scale() < Fixed::ONE);
    assert_eq!(game.hud().hp, hp, "player took damage during the beat");
}

#[test]
fn skip_jumps_to_the_return_and_restores_time() {
    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::headless(400, 225);
    let game = install(&mut app);
    app.add_system(sim_input_system::system());
    game.select_weapon(WeaponId::Missile);
    game.confirm();
    game.confirm();
    game.confirm();
    game.set_autoplay(Autoplay::Move);
    game.update(|g| {
        g.sim.wave = 5;
        g.sim.summon_boss();
        g.sim.enemies.clear();
        g.sim.hazards.clear();
    });
    for _ in 0..600 {
        if matches!(game.cine(), Cine::BossIntro { .. }) {
            break;
        }
        tick(&mut app, &game);
    }
    assert!(matches!(game.cine(), Cine::BossIntro { .. }));
    let (_, len) = game.cine_progress();
    press(&mut app, PhysicalKey::Space);
    let (ms, _) = game.cine_progress();
    assert!(
        ms >= len * 78 / 100,
        "skip did not jump to the return segment"
    );
    for _ in 0..400 {
        if game.cine() == Cine::None {
            break;
        }
        tick(&mut app, &game);
    }
    assert_eq!(game.cine(), Cine::None);
    assert_eq!(game.time_scale(), Fixed::ONE);
}
