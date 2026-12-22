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
use p0nic::data::WeaponId;
use p0nic::install;
use p0nic::model::{Autoplay, Cine, GameHandle, Screen};
use p0nic::view::arena::camera::boss_indicator;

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
fn intro_slows_time_and_protects_both_sides() {
    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::headless(400, 225);
    let game = install(&mut app);
    app.add_system(sim_input_system::system());
    game.set_mode(p0nic::sim::RunMode::Classic);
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
    game.update(|g| {
        let boss = g.sim.enemies[0];
        assert!(boss.kind.def().boss);
        g.sim.player.x = boss.x + Fixed::from_int(80);
        g.sim.player.y = boss.y;
        g.sim.weapons[0].cooldown = Fixed::ZERO;
        g.sim.projectiles.clear();
    });
    let boss_hp = game.read(|g| g.sim.enemies[0].hp);
    for _ in 0..20 {
        tick(&mut app, &game);
    }
    assert!(game.time_scale() < Fixed::ONE);
    assert_eq!(game.hud().hp, hp, "player took damage during the beat");
    assert_eq!(game.read(|g| g.sim.enemies[0].hp), boss_hp);
    assert_eq!(game.read(|g| g.sim.weapons[0].cooldown), Fixed::ZERO);
    press(&mut app, PhysicalKey::Space);
    for _ in 0..100 {
        tick(&mut app, &game);
        if game.cine() == Cine::None {
            break;
        }
    }
    assert_eq!(game.cine(), Cine::None);
    game.update(|g| {
        g.sim
            .trigger_boss_stagger(0, p0nic::sim::BOSS_STAGGER_DURATION)
    });
    tick(&mut app, &game);
    let full = game.hud().boss_posture_pct;
    assert!(game.hud().boss_staggered && full > 95);
    for _ in 0..15 {
        tick(&mut app, &game);
    }
    assert!(game.hud().boss_posture_pct < full);
    assert!(game.read(|g| g.sim.weapons[0].cooldown > Fixed::ZERO));
}

#[test]
fn skip_jumps_to_the_return_and_restores_time() {
    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::headless(400, 225);
    let game = install(&mut app);
    app.add_system(sim_input_system::system());
    game.set_mode(p0nic::sim::RunMode::Classic);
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

#[test]
fn transform_cinematic_plays_stages_and_skips_cleanly() {
    use p0nic::data::TransformTag;
    use p0nic::model::{TRANSFORM_HOLD_END_MS, TRANSFORM_ORBIT_LOCK_MS};

    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::headless(400, 225);
    let game = install(&mut app);
    app.add_system(sim_input_system::system());
    game.select_weapon(WeaponId::Missile);
    game.confirm();
    game.confirm();
    game.confirm();
    assert_eq!(game.screen(), Screen::Arena);
    game.update(|g| {
        g.skip_cine();
        g.sim.enemies.clear();
        g.sim.transformations |= TransformTag::MemeCat.bit();
    });
    mock::advance_ms(STEP_MS);
    app.tick();
    assert_eq!(
        game.cine(),
        Cine::Transform {
            tag: TransformTag::MemeCat
        },
        "completing a 3-piece set in Arena must launch Cine::Transform"
    );
    assert!(game.time_scale() < Fixed::ONE);
    // Advance past head lock-in and verify camera pitch blend & zoom engaged.
    for _ in 0..55 {
        mock::advance_ms(STEP_MS);
        app.tick();
    }
    assert!(
        game.read(|g| g.fx.cine_pitch_blend > Fixed::ZERO),
        "showcase 3D camera pitch blend must be active"
    );
    let (ms_before_skip, _) = game.cine_progress();
    assert!(ms_before_skip < TRANSFORM_ORBIT_LOCK_MS);
    // Manual skip with Space jumps monotonically to the smooth exit segment.
    press(&mut app, PhysicalKey::Space);
    let (ms_after_skip, _) = game.cine_progress();
    assert!(
        ms_after_skip >= TRANSFORM_HOLD_END_MS,
        "Space must skip transform cinematic to the return segment ({ms_after_skip} < {TRANSFORM_HOLD_END_MS})"
    );
    for _ in 0..60 {
        if game.cine() == Cine::None {
            break;
        }
        mock::advance_ms(STEP_MS);
        app.tick();
    }
    assert_eq!(game.cine(), Cine::None);
    assert_eq!(game.time_scale(), Fixed::ONE);
    assert_eq!(game.read(|g| g.fx.cine_pitch_blend), Fixed::ZERO);
}

#[test]
fn transform_cinematic_respects_setting_toggle_and_shop_queue() {
    use p0nic::data::TransformTag;
    use p0nic::sim::Phase;

    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::headless(400, 225);
    let game = install(&mut app);
    game.select_weapon(WeaponId::Missile);
    game.confirm();
    game.confirm();
    game.confirm();
    // 1. Turning off `transform_cine` suppresses the cutscene and falls back to banner.
    game.read(|g| g.save.clone())
        .update(|s| s.set_transform_cine(false));
    game.update(|g| {
        g.skip_cine();
        g.sim.enemies.clear();
        g.sim.transformations |= TransformTag::HardwareOps.bit();
    });
    mock::advance_ms(STEP_MS);
    app.tick();
    assert_eq!(
        game.cine(),
        Cine::None,
        "disabled setting must suppress Cine::Transform"
    );
    assert_eq!(
        game.transform_banner_tag(),
        Some(TransformTag::HardwareOps),
        "disabled setting should still display the non-blocking banner"
    );

    // 2. Re-enabling the setting and completing a set inside Shop queues the cinematic
    //    to play automatically the moment the player returns to the Arena!
    game.read(|g| g.save.clone())
        .update(|s| s.set_transform_cine(true));
    game.update(|g| {
        g.sim.phase = Phase::Shop;
        g.sim.transformations |= TransformTag::AiCode.bit();
    });
    mock::advance_ms(STEP_MS);
    app.tick();
    assert_eq!(
        game.cine(),
        Cine::None,
        "must not hijack the Shop screen while shopping"
    );
    game.update(|g| {
        g.sim.phase = Phase::Arena;
    });
    mock::advance_ms(STEP_MS);
    app.tick();
    assert_eq!(
        game.cine(),
        Cine::Transform {
            tag: TransformTag::AiCode
        },
        "queued shop transformation must launch Cine::Transform on Arena entry"
    );
}

fn last_room(game: &GameHandle, boss: bool, levels: u32) {
    use p0nic::sim::{FIXED_DT, MoveInput, RoomKind, RunMode};
    game.set_mode(RunMode::Tower);
    game.set_run_seed(123);
    game.start_run();
    game.update(|g| {
        g.skip_cine();
        let kind = if boss {
            RoomKind::BossHall
        } else {
            RoomKind::CombatCubicles
        };
        let room = g
            .sim
            .tower
            .rooms
            .iter()
            .find(|r| r.active && r.kind == kind)
            .copied()
            .unwrap();
        (g.sim.player.x, g.sim.player.y) = room.center_world();
        g.sim.step(
            FIXED_DT,
            MoveInput {
                x: Fixed::ZERO,
                y: Fixed::ZERO,
            },
        );
        assert_eq!(g.sim.tower.active_combat_room, Some(room.id));
        g.sim.tower.rooms[usize::from(room.id)].combat_waves_left = 0;
        g.sim.pending_levelups = levels;
        drop(g.sim.drain_events());
        if boss {
            g.sim.enemies[0].hp = Fixed::ZERO;
        } else {
            g.sim.enemies.clear();
        }
    });
}

#[test]
fn the_last_hit_stays_visible_until_a_fresh_upgrade_input() {
    use mirui::surface::framebuf::FramebufSurface;
    use p0nic::input::UiAction;
    use p0nic::model::Outcome;
    use p0nic::sim::Phase;
    use std::cell::Cell;
    use std::rc::Rc;

    let _clock = mock::install();
    mock::set_ms(0);
    let lit = Rc::new(Cell::new(0usize));
    let sink = lit.clone();
    let mut app = App::new(
        FramebufSurface::builder(640, 360, move |buf: &[u8], _area: PhysicalRect| {
            // Read only the lower middle. Neither the title nor the HUD can
            // turn an accidentally opaque full-screen curtain into a pass.
            let center = &buf[160 * 640 * 4..260 * 640 * 4];
            let (pixels, _) = center.as_chunks::<4>();
            sink.set(pixels.iter().filter(|px| px[2] > 35).count());
        })
        .scale(Fixed::ONE)
        .build(),
    );
    let game = install(&mut app);
    last_room(&game, false, 2);
    mock::advance_ms(16);
    app.tick();
    let (settled, paid) = game.read(|g| (g.sim.time, g.sim.player.materials));
    assert_eq!(game.aftermath().outcome, Outcome::Room);
    assert_eq!(game.hud().phase, Phase::Arena);
    assert!(game.aftermath().holding());
    game.update(|g| {
        assert_eq!(g.sim.phase, Phase::LevelUp);
        g.on_key(PhysicalKey::Digit1, true, false);
        g.dispatch_action(UiAction::Confirm);
        g.skip_upgrade();
        assert_eq!(g.sim.pending_levelups, 2);
    });
    for _ in 0..25 {
        mock::advance_ms(16);
        app.tick();
    }
    app.render().unwrap();
    assert!(
        lit.get() > 8_000,
        "world was lost under the room title: {}",
        lit.get()
    );
    let elapsed = game.aftermath().elapsed_ms;
    game.set_visible(false);
    mock::advance_ms(1_000);
    app.tick();
    assert_eq!(game.aftermath().elapsed_ms, elapsed);
    game.set_visible(true);
    game.update(|g| {
        g.on_key(PhysicalKey::Enter, true, true);
        assert_eq!(g.sim.pending_levelups, 2);
    });
    for _ in 0..10 {
        mock::advance_ms(16);
        app.tick();
    }
    assert!(game.aftermath().holding(), "repeat skipped the held scene");
    game.update(|g| {
        g.dispatch_action(UiAction::Confirm);
    });
    for _ in 0..6 {
        mock::advance_ms(16);
        app.tick();
    }
    game.update(|g| {
        assert_eq!(g.sim.time, settled);
        assert_eq!(g.sim.player.materials, paid);
        assert_eq!(g.hud.phase, Phase::LevelUp);
        assert!(
            g.clock_ms - g.phase_ms < 100,
            "the card animation aged behind the shot"
        );
        assert_eq!(g.sim.pending_levelups, 2);
        g.choose_upgrade(0);
        assert_eq!(g.sim.pending_levelups, 1);
        assert!(!g.aftermath.holding());
        g.choose_upgrade(0);
        assert_eq!(g.hud.phase, Phase::Arena);
        assert_eq!(
            g.entry_title_ms, None,
            "choosing a card did not change floors"
        );
    });
}

#[test]
fn entrance_titles_follow_real_wave_and_floor_changes_only() {
    use p0nic::sim::{Phase, RunMode};
    let _clock = mock::install();
    for mode in [RunMode::Tower, RunMode::Classic] {
        mock::set_ms(0);
        let mut app = App::headless(640, 360);
        let game = install(&mut app);
        game.set_mode(mode);
        game.start_run();
        game.update(|g| {
            g.skip_cine();
        });
        game.tick(16);
        assert_eq!(game.entry_title_ms(), Some(16));
        game.update(|g| {
            if mode == RunMode::Tower {
                assert!(g.sim.open_tower_workbench());
            } else {
                g.sim.wave_time = g.sim.wave_len;
            }
        });
        for i in 2..=64 {
            game.tick(16 * i);
        }
        assert_eq!(game.hud().phase, Phase::Shop);
        assert_eq!(game.entry_title_ms(), None);
        game.next_wave();
        game.tick(1_040);
        assert_eq!(game.hud().phase, Phase::Arena);
        assert_eq!(
            game.entry_title_ms(),
            (mode == RunMode::Classic).then_some(1_040)
        );
    }
}

#[test]
fn unlocked_doors_do_not_interrupt_movement_or_the_boss_camera() {
    let _clock = mock::install();
    for boss in [false, true] {
        mock::set_ms(0);
        let mut app = App::headless(640, 360);
        let game = install(&mut app);
        last_room(&game, boss, if boss { 1 } else { 0 });
        game.tick(16);
        let first = game.read(|g| g.sim.time);
        game.tick(32);
        if boss {
            assert!(matches!(game.cine(), Cine::BossDeath { .. }));
            assert!(game.aftermath().boss && game.aftermath().holding());
            for i in 3..150 {
                game.tick(i * 16);
            }
            assert_eq!(game.hud().phase, p0nic::sim::Phase::Arena);
            assert!(matches!(game.cine(), Cine::BossDeath { .. }));
            for i in 150..168 {
                game.tick(i * 16);
            }
            assert_eq!(game.hud().phase, p0nic::sim::Phase::LevelUp);
            assert_eq!(game.cine(), Cine::None);
            assert!(!game.aftermath().holding());
        } else {
            assert_eq!(game.aftermath().outcome, p0nic::model::Outcome::Room);
            assert!(!game.aftermath().holding());
            assert!(game.read(|g| g.sim.time > first));
        }
    }
}

#[test]
fn automatic_shop_and_terminal_shots_run_on_presentation_time() {
    use p0nic::audio::{CLEAR, PLAYER_DEATH, VICTORY};
    use p0nic::model::Outcome;
    use p0nic::sim::{Phase, RunMode};
    let _clock = mock::install();
    for step in [8u64, 16, 50] {
        for (phase, outcome) in [
            (Phase::Shop, Outcome::Wave),
            (Phase::Victory, Outcome::Victory),
            (Phase::Defeat, Outcome::Defeat),
        ] {
            mock::set_ms(0);
            let mut app = App::headless(400, 225);
            let game = install(&mut app);
            game.set_mode(RunMode::Classic);
            game.start_run();
            game.update(|g| {
                g.skip_cine();
                if phase == Phase::Defeat {
                    g.sim.player.hp = Fixed::from_int(-1);
                    g.sim.player.revives = 0;
                } else {
                    if phase == Phase::Victory {
                        g.sim.wave = p0nic::data::WAVE_COUNT;
                    }
                    g.sim.wave_time = g.sim.wave_len;
                }
            });
            game.tick(step);
            assert_eq!(game.aftermath().outcome, outcome);
            let cut = u64::from(game.aftermath().cut_ms);
            let (sound, beat) = match phase {
                Phase::Shop => (CLEAR, 160),
                Phase::Victory => (VICTORY, 160),
                Phase::Defeat => (PLAYER_DEATH, 480),
                _ => unreachable!(),
            };
            let heard = || {
                let mut hit = false;
                game.update(|g| hit = g.take_cues().contains(&Some(sound)));
                hit
            };
            assert!(!heard(), "don't bury the resolution in the last impact");
            let mut elapsed = 0;
            while elapsed < cut {
                assert_eq!(game.screen(), Screen::Arena);
                assert!(game.aftermath().holding());
                assert_eq!(game.hud().phase, Phase::Arena);
                elapsed += step;
                game.tick(step + elapsed);
                assert_eq!(heard(), elapsed >= beat && elapsed - step < beat);
            }
            assert!(!game.aftermath().holding());
            assert_eq!(game.hud().phase, phase);
            if phase == Phase::Shop {
                assert_eq!(game.screen(), Screen::Arena);
                assert_eq!(game.focus_index(), 5);
            } else {
                assert_eq!(game.screen(), Screen::Results);
                assert_eq!(game.read(|g| g.save.runs()), 1);
                assert_eq!(game.summary().unwrap().victory, phase == Phase::Victory);
            }
        }
    }
}

#[test]
fn tapping_the_outgoing_scene_cannot_buy_a_choice() {
    use mirui::input::event::input::PointerKind;
    use mirui::surface::framebuf::FramebufSurface;
    use p0nic::input::InputMode;
    use p0nic::sim::Phase;

    let _clock = mock::install();
    for (width, height) in [(780, 360), (390, 780)] {
        mock::set_ms(0);
        let mut app = App::new(
            FramebufSurface::builder(width, height, |_: &[u8], _: PhysicalRect| {})
                .scale(Fixed::ONE)
                .build(),
        );
        let game = install(&mut app);
        app.add_system(sim_input_system::system());
        game.set_input_mode(InputMode::Touch);
        last_room(&game, false, 2);
        let mut frame = |event: Option<InputEvent>| {
            if let Some(event) = event {
                app.add_resource(SimulatedInput::new(vec![SimCommand::at(0, event)]));
            }
            mock::advance_ms(25);
            app.tick();
            app.render().unwrap();
        };
        for _ in 0..14 {
            frame(None);
        }
        let x = Fixed::from_int(i32::from(width)) / 4;
        let y = Fixed::from_int(i32::from(height)) / 2;
        let kind = PointerKind::Touch;
        let down = || InputEvent::PointerDown {
            kind,
            id: 0,
            x,
            y,
            button: mirui::input::event::input::PointerButton::Primary,
        };
        let up = || InputEvent::PointerUp {
            kind,
            id: 0,
            x,
            y,
            button: mirui::input::event::input::PointerButton::Primary,
        };
        assert!(game.aftermath().holding());
        frame(Some(down()));
        frame(Some(up()));
        frame(Some(down()));
        for _ in 0..6 {
            frame(None);
        }
        assert_eq!(
            game.hud().phase,
            Phase::LevelUp,
            "tap did not skip the shot"
        );
        frame(Some(up()));
        frame(None);
        assert_eq!(game.read(|g| g.sim.pending_levelups), 2);
    }
}

#[test]
fn the_final_elevator_uses_the_victory_shot_only_on_the_way_out() {
    use p0nic::model::Outcome;
    use p0nic::sim::{Phase, RunMode};
    let _clock = mock::install();
    for floor in [1, 4] {
        mock::set_ms(0);
        let mut app = App::headless(640, 360);
        let game = install(&mut app);
        game.set_mode(RunMode::Tower);
        game.start_run();
        game.update(|g| {
            g.skip_cine();
            g.sim.enter_tower_floor(floor, 0);
            g.sim.tower.elevator_ready = true;
            g.sim.player.x = g.sim.tower.elevator_x;
            g.sim.player.y = g.sim.tower.elevator_y;
        });
        game.tick(16);
        game.interact_primary();
        if floor == 1 {
            assert_eq!(game.read(|g| g.sim.tower.floor), 2);
            assert_eq!(game.aftermath().outcome, Outcome::None);
        } else {
            assert_eq!(game.read(|g| g.sim.phase), Phase::Victory);
            assert_eq!(game.aftermath().outcome, Outcome::Victory);
            assert_eq!(game.screen(), Screen::Arena);
            for k in 2..100 {
                game.tick(k * 16);
            }
            assert_eq!(game.screen(), Screen::Results);
            assert_eq!(game.read(|g| g.save.victories()), 1);
        }
    }
}
