//! Headless playthrough: drive the whole screen flow with simulated key events
//! and a mock clock, asserting screen / phase transitions and HUD mirrors.
//! Model handles and input events only — no direct World access.

use mirui::core::model::ModelHandle;
use mirui::core::time::mock;
use mirui::input::event::input::PhysicalKey;
use mirui::input::event::sim::{SimCommand, SimulatedInput, sim_input_system};
use mirui::prelude::*;
use mirui::surface::InputEvent;
use mirui::types::Fixed;
use p0nic::data::{CharacterId, WeaponId};
use p0nic::install;
use p0nic::model::{Autoplay, DEFAULT_RUN_SEED, GameHandle, Screen};
use p0nic::sim::{Phase, RunMode};

const STEP_MS: u64 = 33;
const DIGITS: [PhysicalKey; 4] = [
    PhysicalKey::Digit1,
    PhysicalKey::Digit2,
    PhysicalKey::Digit3,
    PhysicalKey::Digit4,
];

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

fn tick<B: Surface, F: RendererFactory<B>>(app: &mut App<B, F>) {
    mock::advance_ms(STEP_MS);
    app.tick();
}

/// Advances until `done` holds. A wave that ends without a level-up lands in
/// the shop, where Enter starts the next wave exactly as a player would.
fn run_until<B: Surface, F: RendererFactory<B>>(
    app: &mut App<B, F>,
    game: &GameHandle,
    what: &str,
    max_ticks: u32,
    mut done: impl FnMut(&GameHandle) -> bool,
) {
    for _ in 0..max_ticks {
        if done(game) {
            return;
        }
        if game.hud().phase == Phase::Shop {
            press(app, PhysicalKey::Enter);
            continue;
        }
        tick(app);
    }
    panic!(
        "never reached {what}: screen {:?}, phase {:?}, wave {}, level {}",
        game.screen(),
        game.hud().phase,
        game.hud().wave,
        game.hud().level
    );
}

#[test]
fn full_flow_title_to_restart() {
    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::headless(400, 225);
    let game = install(&mut app);
    app.add_system(sim_input_system::system());
    app.tick();
    assert_eq!(game.screen(), Screen::Title);
    // Classic 20-wave flow test: switch explicitly from default Tower mode.
    game.set_mode(RunMode::Classic);

    // Title -> CharSelect; the digit keys move the selection.
    press(&mut app, PhysicalKey::Enter);
    assert_eq!(game.screen(), Screen::CharSelect);
    press(&mut app, PhysicalKey::Digit2);
    assert_eq!(game.selected_character(), CharacterId::ALL[1]);
    press(&mut app, PhysicalKey::Digit1);
    assert_eq!(game.selected_character(), CharacterId::ALL[0]);

    // CharSelect -> WeaponSelect; Digit3 takes the ranged starter -> Arena.
    press(&mut app, PhysicalKey::Enter);
    assert_eq!(game.screen(), Screen::WeaponSelect);
    press(&mut app, PhysicalKey::Digit3);
    assert_eq!(game.selected_weapon(), WeaponId::Missile);
    press(&mut app, PhysicalKey::Enter);
    assert_eq!(game.screen(), Screen::Arena);
    assert_eq!(game.hud().phase, Phase::Arena);
    assert_eq!(game.hud().wave, 1);
    assert!(game.hud().hp > 0);
    let materials_start = game.hud().materials;

    // Pause freezes the simulation; Tab toggles the stats panel.
    press(&mut app, PhysicalKey::Escape);
    assert!(game.paused());
    let sim_time = game.read(|g| g.sim.time);
    tick(&mut app);
    assert_eq!(
        game.read(|g| g.sim.time),
        sim_time,
        "a paused game must not step"
    );
    press(&mut app, PhysicalKey::Escape);
    assert!(!game.paused());
    press(&mut app, PhysicalKey::Tab);
    assert!(game.stats_panel());
    press(&mut app, PhysicalKey::Tab);
    assert!(!game.stats_panel());

    // A held movement key drives the simulation player.
    let x0 = game.read(|g| g.sim.player.x);
    app.add_resource(SimulatedInput::new(vec![SimCommand::at(
        0,
        key_event(PhysicalKey::KeyD, true),
    )]));
    for _ in 0..10 {
        tick(&mut app);
    }
    assert!(
        game.read(|g| g.sim.player.x) > x0,
        "held key must move the player"
    );
    app.add_resource(SimulatedInput::new(vec![SimCommand::at(
        0,
        key_event(PhysicalKey::KeyD, false),
    )]));
    app.tick();

    // The bot steers until the first level-up; menus stay on real key presses.
    game.set_autoplay(Autoplay::Move);
    run_until(&mut app, &game, "level up", 12_000, |g| {
        g.hud().phase == Phase::LevelUp
    });
    assert!(game.hud().level >= 2);
    assert!(game.hud().materials > materials_start);
    game.set_autoplay(Autoplay::Off);

    // Digit1 picks an upgrade; queued level-ups repeat the prompt.
    let mut picks = 0;
    while game.hud().phase == Phase::LevelUp && picks < 8 {
        press(&mut app, PhysicalKey::Digit1);
        picks += 1;
    }
    assert_eq!(game.hud().phase, Phase::Shop);

    // Buy the first affordable offer with its digit key.
    let materials_before = game.hud().materials;
    let affordable = (0..4).find(|&index| {
        let offer = game.offers()[index];
        !offer.sold && offer.price > 0 && offer.price <= materials_before
    });
    if let Some(index) = affordable {
        press(&mut app, DIGITS[index]);
        assert!(
            game.hud().materials < materials_before,
            "buying must spend materials"
        );
    }

    // Enter opens the three contracts. Digit1 now selects a route, not stock.
    let wave = game.hud().wave;
    let coins = game.hud().materials;
    press(&mut app, PhysicalKey::Enter);
    assert_eq!(game.hud().phase, Phase::Shop);
    assert_eq!(game.route_picker(), Some(0));
    press(&mut app, PhysicalKey::Digit1);
    assert_eq!(game.hud().materials, coins);
    assert_eq!(game.route_picker(), None);
    assert_eq!(game.hud().phase, Phase::Arena);
    assert_eq!(game.hud().wave, wave + 1);

    // The score settles immediately. Input still belongs to the last shot.
    // HP goes well below zero so regeneration cannot rescue the player.
    game.update(|g| {
        g.sim.player.hp = Fixed::from_int(-1000);
        g.sim.player.revives = 0;
    });
    tick(&mut app);
    assert_eq!(game.screen(), Screen::Arena);
    assert_eq!(game.aftermath().outcome, p0nic::model::Outcome::Defeat);
    press(&mut app, PhysicalKey::Enter);
    assert!(game.aftermath().holding());
    run_until(&mut app, &game, "defeat", 60, |g| {
        g.screen() == Screen::Results
    });
    assert_eq!(game.screen(), Screen::Results);
    assert_eq!(game.hud().phase, Phase::Defeat);
    assert!(!game.summary().expect("summary on results").victory);

    // Enter restarts a fresh run.
    press(&mut app, PhysicalKey::Enter);
    assert_eq!(game.screen(), Screen::Arena);
    assert_eq!(game.hud().wave, 1);
    assert!(game.hud().hp > 0);
}

#[test]
fn abandon_from_pause_reaches_results() {
    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::headless(400, 225);
    let game = install(&mut app);
    app.add_system(sim_input_system::system());
    app.tick();
    press(&mut app, PhysicalKey::Enter);
    press(&mut app, PhysicalKey::Enter);
    press(&mut app, PhysicalKey::Enter);
    assert_eq!(game.screen(), Screen::Arena);
    game.abandon();
    assert_eq!(game.screen(), Screen::Results);
    assert!(!game.summary().unwrap().victory);
    game.back_to_title();
    assert_eq!(game.screen(), Screen::Title);
    // Classic 20-wave flow test: switch explicitly from default Tower mode.
    game.set_mode(RunMode::Classic);
}

/// Model-level full run: `tick` is called on the handle without the frame
/// pipeline, so the whole game fits in a normal `cargo test`. Whether the bot
/// wins is the twenty-seed share in `sim_run`, and the app-level replay below
/// plays several seeds; one seed's outcome is luck. This checks that a run
/// plays out to the results screen and gets deep into the game.
#[test]
fn autoplay_run_reaches_the_results_screen() {
    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::headless(64, 36);
    let game = install(&mut app);
    game.set_mode(RunMode::Classic);
    game.select_weapon(WeaponId::Missile);
    game.set_run_seed(DEFAULT_RUN_SEED);
    game.start_run();
    game.set_autoplay(Autoplay::All);

    let mut now = 0u64;
    for _ in 0..80_000 {
        if game.screen() == Screen::Results {
            break;
        }
        now += STEP_MS;
        game.tick(now);
    }
    assert_eq!(game.screen(), Screen::Results, "the run must end");
    let summary = game.summary().expect("summary on results");
    println!(
        "autoplay: wave {}, level {}, kills {}, victory {}",
        summary.wave, summary.level, summary.kills, summary.victory
    );
    assert!(
        summary.wave >= 15,
        "the default bot only reached wave {}",
        summary.wave
    );
}

/// Left unpinned, every run takes a fresh seed, so two runs in a row do not
/// replay the same shop and drops; a pinned seed does replay.
#[test]
fn each_unpinned_run_takes_a_fresh_seed() {
    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::headless(64, 36);
    let game = install(&mut app);
    game.start_run();
    let first = game.read(|state| state.run_seed);
    game.start_run();
    let second = game.read(|state| state.run_seed);
    assert_ne!(first, second, "two unpinned runs share a seed");
    assert!(first != 0 && second != 0, "xorshift cannot leave zero");

    game.set_run_seed(DEFAULT_RUN_SEED);
    game.start_run();
    assert_eq!(game.read(|state| state.run_seed), DEFAULT_RUN_SEED);
    game.start_run();
    assert_eq!(
        game.read(|state| state.run_seed),
        DEFAULT_RUN_SEED,
        "a pinned seed must replay"
    );
}

/// App-level full runs: every tick goes through the real frame pipeline, which
/// costs minutes in a debug build. Run with
/// `cargo test --release --test playthrough -- --ignored --nocapture`.
/// Every seed must play out to the results screen and at least one must be a
/// win, since one seed's outcome is luck.
#[test]
#[ignore = "drives three whole runs through the UI pipeline"]
fn autoplay_completes_a_full_run() {
    let mut victories = 0;
    for seed in [None, Some(1), Some(2)] {
        let _clock = mock::install();
        mock::set_ms(0);
        let mut app = App::headless(400, 225);
        let game = install(&mut app);
        game.set_mode(RunMode::Classic);
        app.add_system(sim_input_system::system());
        app.tick();
        press(&mut app, PhysicalKey::Enter);
        press(&mut app, PhysicalKey::Enter);
        press(&mut app, PhysicalKey::Digit3);
        game.set_run_seed(seed.unwrap_or(DEFAULT_RUN_SEED));
        press(&mut app, PhysicalKey::Enter);
        assert_eq!(game.screen(), Screen::Arena);
        game.set_autoplay(Autoplay::All);

        // With `All`, the bot settles level-ups and the shop inside the same tick,
        // so progress is observed through the wave counter.
        let mut last_wave = game.hud().wave;
        let mut wave_changes = 0u32;
        for _ in 0..80_000 {
            if game.screen() == Screen::Results {
                break;
            }
            let wave = game.hud().wave;
            if wave != last_wave {
                wave_changes += 1;
                last_wave = wave;
            }
            tick(&mut app);
        }
        assert_eq!(game.screen(), Screen::Results, "the run must end");
        let summary = game.summary().expect("summary on results");
        println!(
            "autoplay seed {seed:?}: wave {}, level {}, kills {}, victory {}, waves entered {}",
            summary.wave, summary.level, summary.kills, summary.victory, wave_changes
        );
        assert!(
            wave_changes >= 1,
            "the run must advance past the first wave"
        );
        if summary.victory {
            victories += 1;
        }
    }
    assert!(victories >= 1, "the bot lost all three seeds");
}
