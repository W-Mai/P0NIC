//! The camera rig: the springs settle on the pose they are sent to (with the
//! overshoot that makes the swing read as a spring), the yaw spring takes the
//! short way home, and third-person steering follows the camera's own basis.

use mirui::core::model::ModelHandle;
use mirui::core::time::mock;
use mirui::input::event::{
    input::PointerKind,
    sim::{SimCommand, SimulatedInput, sim_input_system},
};
use mirui::prelude::*;
use mirui::surface::InputEvent;
use mirui::types::Fixed;
use p0nic::data::WeaponId;
use p0nic::input::MoveControl;
use p0nic::install;
use p0nic::model::Autoplay;
use p0nic::view::arena::camera::{CameraRig, Threat, camera, is_flat, project, rig_camera};

fn settle(rig: &mut CameraRig) {
    for _ in 0..240 {
        rig.step(16);
    }
}

#[test]
fn springs_settle_on_both_poses() {
    let mut rig = CameraRig::new();
    let origin = [Fixed::ZERO; 3];
    assert!(
        is_flat(rig_camera(origin, &rig)),
        "rest pose is the flat camera"
    );

    // Facing +x puts the third-person camera behind the player, looking +x.
    rig.toggle(Fixed::ZERO);
    settle(&mut rig);
    assert!(rig.third_person);
    assert_eq!(rig.blend(), Fixed::ONE);
    assert_eq!(rig.yaw(), Fixed::from_int(90));
    let third = rig_camera(origin, &rig);
    assert!(!is_flat(third));
    assert!(
        third.focal_distance.is_some(),
        "third person uses perspective"
    );
    assert!(
        third.pitch_deg < camera(origin).pitch_deg,
        "third person looks lower"
    );

    rig.toggle(Fixed::ZERO);
    settle(&mut rig);
    assert_eq!(rig.blend(), Fixed::ZERO);
    assert_eq!(rig.yaw(), Fixed::ZERO);
    assert!(
        is_flat(rig_camera(origin, &rig)),
        "back on the rectangle fast path"
    );
}

#[test]
fn spring_overshoots_a_little_then_settles() {
    let mut rig = CameraRig::new();
    rig.toggle(Fixed::ZERO);
    let mut peak = Fixed::ZERO;
    let mut last = Fixed::ZERO;
    let mut passed = false;
    for _ in 0..60 {
        rig.step(16);
        let blend = rig.blend();
        if !passed {
            assert!(blend >= last, "blend rises until it passes the goal");
            passed = blend >= Fixed::ONE;
        }
        peak = peak.max(blend);
        last = blend;
    }
    assert!(
        peak > Fixed::ONE,
        "an under-damped spring overshoots: {peak}"
    );
    assert!(peak < Fixed::from_ratio(6, 5), "but only a little: {peak}");
    settle(&mut rig);
    assert_eq!(rig.blend(), Fixed::ONE);
}

#[test]
fn yaw_returns_the_short_way_round() {
    let mut rig = CameraRig::new();
    rig.toggle(Fixed::ZERO);
    settle(&mut rig);
    // Swing past the half turn, then go home: the spring must not unwind it.
    rig.turn(Fixed::from_int(100));
    settle(&mut rig);
    assert_eq!(rig.yaw(), Fixed::from_int(190));
    rig.toggle(Fixed::ZERO);
    rig.step(16);
    let yaw = rig.yaw();
    assert!(
        yaw > Fixed::from_int(-170) && yaw <= Fixed::ZERO,
        "the return swing starts from the folded angle: {yaw}"
    );
    settle(&mut rig);
    assert_eq!(rig.yaw(), Fixed::ZERO);
}

#[test]
fn turn_is_ignored_in_the_top_down_view() {
    let mut rig = CameraRig::new();
    rig.turn(Fixed::from_int(90));
    settle(&mut rig);
    assert_eq!(rig.yaw(), Fixed::ZERO);
    assert_eq!(rig.blend(), Fixed::ZERO);
}

#[test]
fn third_person_forward_and_right_match_the_projection() {
    let mut rig = CameraRig::new();
    rig.toggle(Fixed::ZERO);
    settle(&mut rig);
    let cam = rig_camera([Fixed::ZERO; 3], &rig);
    let view = Rect::new(
        Fixed::ZERO,
        Fixed::ZERO,
        Fixed::from_int(1280),
        Fixed::from_int(720),
    );
    let look = project(cam, view, cam.center).expect("look-at point projects");
    // Ground level right under the look-at point: the row a floor point shares.
    let ground = project(cam, view, [cam.center[0], Fixed::ZERO, cam.center[2]])
        .expect("ground under the look-at point projects");
    // Heading 90°: forward is +x and right is -z, by the camera's own basis.
    let ahead = project(
        cam,
        view,
        [
            cam.center[0] + Fixed::from_int(100),
            Fixed::ZERO,
            cam.center[2],
        ],
    )
    .expect("point ahead projects");
    let right = project(
        cam,
        view,
        [
            cam.center[0],
            Fixed::ZERO,
            cam.center[2] - Fixed::from_int(100),
        ],
    )
    .expect("point to the right projects");
    let tol = Fixed::from_int(2);
    assert!(
        (ahead.x - look.x).abs() <= tol,
        "ahead stays on the centre column"
    );
    assert!(ahead.y < ground.y, "ahead is further, so higher on screen");
    assert!(right.x > ground.x, "right is to the right");
    assert!(
        (right.y - ground.y).abs() <= tol,
        "right stays on the ground row"
    );
}

#[test]
fn drift_waits_then_eases_toward_the_fight() {
    let mut rig = CameraRig::new();
    rig.toggle(Fixed::ZERO);
    settle(&mut rig);
    let threat = Threat {
        sector: 6,
        heading: Fixed::from_int(-90),
        boss: false,
    };
    for _ in 0..100 {
        rig.drift(16, Some(threat));
        rig.step(16);
    }
    assert!(!rig.auto_aiming(), "still inside the quiet window");
    assert_eq!(rig.heading(), Fixed::from_int(90));

    for _ in 0..600 {
        rig.drift(16, Some(threat));
        rig.step(16);
    }
    assert!(rig.auto_aiming());
    let off = ((rig.yaw().to_int() + 90 + 180).rem_euclid(360) - 180).abs();
    assert!(off <= 1, "the camera looks at the fight: yaw {}", rig.yaw());
}

#[test]
fn manual_turn_holds_the_drift_off() {
    let mut rig = CameraRig::new();
    rig.toggle(Fixed::ZERO);
    settle(&mut rig);
    let threat = Threat {
        sector: 3,
        heading: Fixed::ZERO,
        boss: false,
    };
    for _ in 0..300 {
        rig.drift(16, Some(threat));
        rig.step(16);
    }
    assert!(
        rig.heading() < Fixed::from_int(60),
        "drifted toward 0 from 90: {}",
        rig.heading()
    );
    rig.turn(Fixed::from_int(30));
    let held = rig.heading();
    for _ in 0..100 {
        rig.drift(16, Some(threat));
        rig.step(16);
    }
    assert_eq!(
        rig.heading(),
        held,
        "a manual turn restarts the quiet window"
    );
}

#[test]
fn a_rival_sector_must_lead_before_the_drift_switches() {
    let mut rig = CameraRig::new();
    rig.toggle(Fixed::ZERO);
    settle(&mut rig);
    let first = Threat {
        sector: 6,
        heading: Fixed::from_int(-90),
        boss: false,
    };
    for _ in 0..400 {
        rig.drift(16, Some(first));
        rig.step(16);
    }
    let settled = rig.heading();
    let rival = Threat {
        sector: 0,
        heading: Fixed::ZERO,
        boss: false,
    };
    for _ in 0..10 {
        rig.drift(16, Some(rival));
        rig.step(16);
    }
    let moved = (rig.heading() - settled).abs();
    assert!(
        moved < Fixed::from_int(3),
        "a brief lead does not turn the camera: moved {moved}"
    );
    for _ in 0..600 {
        rig.drift(16, Some(rival));
        rig.step(16);
    }
    assert!((rig.heading() - Fixed::ZERO).abs() < Fixed::ONE);
}

#[test]
fn camera_turns_toward_the_biggest_cluster() {
    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::headless(640, 360);
    let game = install(&mut app);
    game.set_mode(p0nic::sim::RunMode::Classic);
    game.select_weapon(WeaponId::Missile);
    game.start_run();
    game.set_autoplay(Autoplay::Off);
    for _ in 0..8 {
        mock::advance_ms(33);
        app.tick();
    }
    // Face west so the camera starts looking away from the pack, then hold the
    // pack east of the player for the whole run.
    game.update(|g| g.sim.player.facing = Fixed::PI);
    game.toggle_camera();
    for _ in 0..220 {
        game.update(|g| {
            g.sim.player.hp = g.sim.player.max_hp;
            let (px, pz) = (g.sim.player.x, g.sim.player.y);
            for (i, enemy) in g.sim.enemies.iter_mut().enumerate() {
                if !enemy.alive {
                    continue;
                }
                enemy.x = px + Fixed::from_int(150 + (i % 5) as i32 * 16);
                enemy.y = pz + Fixed::from_int([0, 16, -16, 32, -32, 48, -48][i % 7]);
                enemy.hp = enemy.max_hp;
            }
        });
        mock::advance_ms(33);
        app.tick();
    }
    let yaw = game.read(|g| g.fx.rig.yaw()).to_int();
    let off = (yaw - 90 + 180).rem_euclid(360) - 180;
    assert!(
        off.abs() <= 6,
        "the camera looks east at the pack: yaw {yaw}"
    );
}

#[test]
fn third_person_steering_is_camera_relative() {
    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::headless(640, 360);
    let game = install(&mut app);
    game.set_mode(p0nic::sim::RunMode::Classic);
    game.select_weapon(WeaponId::Missile);
    game.start_run();
    game.set_autoplay(Autoplay::Off);
    for _ in 0..8 {
        mock::advance_ms(33);
        app.tick();
    }
    // Face +x so the third-person camera looks along +x, then let it settle
    // with the camera held by hand so the drift toward the fight stays off.
    game.update(|g| g.sim.player.facing = Fixed::ZERO);
    game.toggle_camera();
    for _ in 0..60 {
        game.update(|g| {
            g.sim.player.hp = g.sim.player.max_hp;
            g.fx.rig.turn(Fixed::ZERO);
        });
        mock::advance_ms(33);
        app.tick();
    }
    let (x0, y0, yaw) = game.read(|g| (g.sim.player.x, g.sim.player.y, g.fx.rig.yaw()));
    assert_eq!(yaw, Fixed::from_int(90));
    game.update(|g| g.input.set_move(MoveControl::Up, true));
    for _ in 0..12 {
        game.update(|g| {
            g.sim.player.hp = g.sim.player.max_hp;
            g.fx.rig.turn(Fixed::ZERO);
        });
        mock::advance_ms(33);
        app.tick();
    }
    let (x1, y1) = game.read(|g| (g.sim.player.x, g.sim.player.y));
    assert!(
        x1 > x0 + Fixed::from_int(20),
        "Up walks away from the camera, along +x: {x0} -> {x1}"
    );
    assert!(
        (y1 - y0).abs() < Fixed::from_int(20),
        "and does not drift sideways: {y0} -> {y1}"
    );
}

#[test]
fn touch_camera_keeps_corners_and_third_person_clear_of_thumb_controls() {
    use p0nic::input::InputMode;
    let _clock = mock::install();
    for (w, h) in [(640, 294), (360, 784)] {
        mock::set_ms(0);
        let mut app = App::headless(w, h);
        let game = install(&mut app);
        game.set_mode(p0nic::sim::RunMode::Classic);
        game.start_run();
        game.set_input_mode(InputMode::Touch);
        let player_point = || {
            game.read(|g| {
                let view = g.fx.view_rect;
                let torso = [g.sim.player.x, Fixed::from_int(12), g.sim.player.y];
                let p = project(g.fx.camera(), view, torso).unwrap();
                (p.x / view.w, p.y / view.h)
            })
        };
        for (x, y) in [(20, 20), (1580, 980), (800, 500)] {
            game.update(|g| {
                g.skip_cine();
                g.sim.player.x = Fixed::from_int(x);
                g.sim.player.y = Fixed::from_int(y);
            });
            mock::advance_ms(16);
            app.tick();
            let (x, y) = player_point();
            for axis in [x, y] {
                assert!(
                    (axis - Fixed::HALF).abs() < Fixed::from_ratio(15, 100),
                    "{w}x{h}: {x}, {y}"
                );
            }
        }
        game.toggle_camera();
        for _ in 0..80 {
            mock::advance_ms(16);
            app.tick();
        }
        let (x, y) = player_point();
        assert!((x - Fixed::HALF).abs() < Fixed::from_ratio(3, 100));
        assert!((y - Fixed::HALF).abs() < Fixed::from_ratio(6, 100));
    }
}

#[test]
fn switching_from_touch_keeps_the_whole_hero_visible_at_the_map_boundary() {
    use p0nic::input::InputMode;
    let _clock = mock::install();
    for (w, h) in [(400, 225), (874, 402), (1280, 720), (390, 844)] {
        mock::set_ms(0);
        let mut app = App::headless(w, h);
        let game = install(&mut app);
        game.set_mode(p0nic::sim::RunMode::Classic);
        game.start_run();
        game.update(|g| {
            g.skip_cine();
        });
        for (x, y) in [(16, 16), (1584, 16), (1584, 984), (16, 984)] {
            game.update(|g| {
                g.sim.player.x = Fixed::from_int(x);
                g.sim.player.y = Fixed::from_int(y);
            });
            for mode in [InputMode::Touch, InputMode::Keyboard, InputMode::Gamepad] {
                game.set_input_mode(mode);
                for _ in 0..5 {
                    mock::advance_ms(33);
                    app.tick();
                }
                game.read(|g| {
                    let view = g.fx.view_rect;
                    let player = &g.sim.player;
                    for height in [0, 40] {
                        let subject = [player.x, Fixed::from_int(height), player.y];
                        let p = project(g.fx.camera(), view, subject).unwrap();
                        for fraction in [p.x / view.w, p.y / view.h] {
                            assert!(
                                (fraction - Fixed::HALF).abs() < Fixed::from_ratio(38, 100),
                                "{mode:?} {w}x{h} at {x}, {y} projected to {p:?}"
                            );
                        }
                    }
                });
            }
        }
    }
}

#[test]
fn g_at_a_cleared_elevator_pans_and_replays_the_floor_title() {
    use mirui::input::event::input::PhysicalKey;
    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::headless(640, 360);
    let game = install(&mut app);
    game.set_mode(p0nic::sim::RunMode::Tower);
    game.set_run_seed(42);
    game.start_run();
    game.update(|g| {
        g.skip_cine();
        let tower = &mut g.sim.tower;
        tower.rooms[6].cleared = true;
        tower.boss_defeated_this_floor = true;
        tower.elevator_ready = true;
        g.sim.player.x = tower.elevator_x;
        g.sim.player.y = tower.elevator_y;
    });
    mock::advance_ms(16);
    app.tick();
    mock::advance_ms(5_000);
    app.tick();
    let origin = game.read(|g| g.fx.camera().center);
    game.update(|g| {
        assert!(g.on_key(PhysicalKey::KeyG, true, false));
        g.on_key(PhysicalKey::KeyG, false, false);
        assert_eq!(g.sim.tower.floor, 2);
    });
    mock::advance_ms(16);
    app.tick();
    let first = game.read(|g| {
        assert_eq!(g.phase_ms, g.clock_ms);
        assert_eq!(g.entry_title_ms, Some(g.clock_ms));
        g.fx.camera().center
    });
    for _ in 0..32 {
        mock::advance_ms(16);
        app.tick();
    }
    game.read(|g| {
        let dest = g.fx.camera().center;
        assert_eq!((dest[0], dest[2]), (g.sim.player.x, g.sim.player.y));
        assert_ne!(first, origin);
        assert_ne!(first, dest);
        assert!(g.clock_ms - g.phase_ms >= 500);
        assert!(g.clock_ms - g.entry_title_ms.unwrap() >= 500);
    });
}

#[test]
fn manual_cursor_aims_at_the_projected_world_point_in_both_views() {
    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::headless(1280, 720);
    let game = install(&mut app);
    game.set_mode(p0nic::sim::RunMode::Classic);
    game.start_run();
    game.update(|g| {
        g.skip_cine();
        g.toggle_aim();
        let (px, py) = (g.sim.player.x, g.sim.player.y);
        for (i, (w, h)) in [(1280, 720), (711, 363), (390, 758)]
            .into_iter()
            .enumerate()
        {
            let view = Rect::new(
                Fixed::from_int(7),
                Fixed::from_int(12),
                Fixed::from_int(w),
                Fixed::from_int(h),
            );
            g.fx.view_rect = view;
            g.input.viewport = [view.w + view.x * 2, view.h + view.y * 2];
            if i == 1 {
                g.fx.rig.toggle(Fixed::ZERO);
            }
            if i == 2 {
                g.fx.rig.turn(Fixed::from_int(38));
            }
            settle(&mut g.fx.rig);
            // Aiming should survive an off-centre camera and a rotated phone.
            g.fx.follow(
                [px + Fixed::from_int(15), Fixed::ZERO, py],
                [Fixed::ZERO; 2],
                [Fixed::from_int(1600), Fixed::from_int(900)],
                33,
            );
            let cam = g.fx.camera();
            let wanted = [
                px + Fixed::from_int(48),
                Fixed::from_int(8),
                py - Fixed::from_int(24),
            ];
            let cursor = project(cam, view, wanted).unwrap();
            g.input.set_pointer(cursor.x, cursor.y, true);
            g.tick(16 * (i as u64 + 1));
            let aim = [
                g.sim.active.manual_aim_x,
                wanted[1],
                g.sim.active.manual_aim_y,
            ];
            let drawn = project(cam, view, aim).unwrap();
            assert!(
                (drawn.x - cursor.x).abs() < Fixed::from_int(2)
                    && (drawn.y - cursor.y).abs() < Fixed::from_int(2),
                "view {i}: cursor {cursor:?}, crosshair {drawn:?}, wanted {wanted:?}, aim {aim:?}"
            );
        }
    });
}

fn mouse_motion(x: Fixed, y: Fixed) -> SimulatedInput {
    let event = InputEvent::PointerMove {
        kind: PointerKind::Mouse,
        id: 0,
        x,
        y,
    };
    SimulatedInput::new(vec![SimCommand::at(0, event)])
}

#[test]
fn a_stationary_cursor_stays_on_target_during_camera_follow() {
    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::headless(1280, 720);
    let game = install(&mut app);
    game.set_mode(p0nic::sim::RunMode::Classic);
    game.start_run();
    let x = Fixed::from_int(814);
    let y = Fixed::from_int(338);
    app.add_system(sim_input_system::system());
    game.update(|g| {
        g.skip_cine();
        g.toggle_aim();
    });
    app.add_resource(mouse_motion(x, y));
    for third in [false, true] {
        if third {
            game.update(|g| {
                g.fx.rig.toggle(Fixed::ZERO);
                settle(&mut g.fx.rig);
            });
        }
        mock::advance_ms(16);
        app.tick();
        let start = game.read(|g| g.fx.camera().center);
        game.update(|g| g.input.set_move(MoveControl::Right, true));
        for frame in 0..24 {
            mock::advance_ms(33);
            app.tick();
            game.read(|g| {
                let ac = &g.sim.active;
                let marker = project(
                    g.fx.camera(),
                    g.fx.view_rect,
                    [ac.manual_aim_x, Fixed::from_int(8), ac.manual_aim_y],
                )
                .unwrap();
                assert!(
                    (marker.x - x).abs() < Fixed::from_int(2)
                        && (marker.y - y).abs() < Fixed::from_int(2),
                    "third {third}, frame {frame}, cursor ({x:?}, {y:?}), crosshair {marker:?}"
                );
            });
        }
        game.update(|g| g.input.set_move(MoveControl::Right, false));
        assert_ne!(start, game.read(|g| g.fx.camera().center));
    }
}

#[test]
fn arrows_fire_on_screen_axes_while_wasd_walks_independently() {
    use mirui::input::event::input::PhysicalKey::*;
    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::headless(640, 360);
    let game = install(&mut app);
    game.set_mode(p0nic::sim::RunMode::Classic);
    game.select_weapon(WeaponId::Missile);
    game.start_run();
    game.update(|g| {
        g.skip_cine();
        g.toggle_aim();
        g.input
            .set_pointer(Fixed::from_int(123), Fixed::from_int(80), true);
        let mut time = 0;
        for third in [false, true] {
            if third {
                g.fx.rig.toggle(Fixed::ZERO);
                settle(&mut g.fx.rig);
            }
            for (key, dx, dy) in [
                (ArrowRight, 1, 0),
                (ArrowUp, 0, 1),
                (ArrowLeft, -1, 0),
                (ArrowDown, 0, -1),
            ] {
                assert!(g.on_key(key, true, false));
                let movement = g.input.move_input();
                assert!(movement.x.is_zero() && movement.y.is_zero());
                assert!(g.on_key(KeyD, true, false));
                assert_eq!(g.input.move_input().x, Fixed::ONE);
                g.sim.projectiles.clear();
                g.sim.weapons[0].cooldown = Fixed::ZERO;
                time += 32;
                g.tick(time);
                let shot = g.sim.projectiles.iter().find(|p| p.from_player).unwrap();
                let (x, y) = if third { (dy, -dx) } else { (dx, dy) };
                assert!(shot.vx * x + shot.vy * y > Fixed::from_int(100));
                assert!((shot.vx * y - shot.vy * x).abs() < Fixed::ONE);
                g.on_key(KeyD, false, false);
                g.on_key(key, false, false);
            }
        }
        // Rolling between keys takes the newest press, not OS key repeat.
        g.on_key(ArrowUp, true, false);
        g.on_key(ArrowLeft, true, false);
        g.on_key(ArrowUp, true, true);
        g.tick(time + 16);
        assert!(g.sim.active.manual_aim_y > g.sim.player.y + Fixed::from_int(100));
        g.on_key(ArrowLeft, false, false);
        g.tick(time + 32);
        assert!(g.sim.active.manual_aim_x > g.sim.player.x + Fixed::from_int(100));
        g.set_focus(false);
        g.set_focus(true);
        g.input.set_analog_aim(Fixed::ONE, Fixed::ZERO);
        g.tick(time + 48);
        assert!(g.sim.active.manual_aim_y < g.sim.player.y - Fixed::from_int(100));
    });
}

#[test]
fn manual_right_stick_turns_3d_camera_without_snapping_to_the_mouse() {
    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::headless(1280, 720);
    let game = install(&mut app);
    game.set_mode(p0nic::sim::RunMode::Classic);
    game.start_run();
    game.update(|g| {
        g.skip_cine();
        g.fx.rig.toggle(Fixed::ZERO);
        settle(&mut g.fx.rig);
        g.set_input_mode(p0nic::input::InputMode::Gamepad);
        g.input
            .set_pointer(Fixed::from_int(21), Fixed::from_int(31), true);
        g.toggle_aim();
        let px = g.sim.player.x;
        let yaw = g.fx.rig.heading();
        assert_eq!(yaw, Fixed::from_int(90));
        g.input.set_analog_aim(Fixed::ONE, Fixed::ZERO);
        g.input.set_analog_turn(Fixed::ONE);
        g.tick(16);
        let turned = g.fx.rig.heading();
        assert!(
            turned > yaw,
            "3D Gamepad Manual Aim right stick must rotate camera yaw: {yaw} -> {turned}"
        );
        let aimed = (g.sim.active.manual_aim_x, g.sim.active.manual_aim_y);
        assert!(
            aimed.0 > px + Fixed::from_int(100),
            "3D Gamepad Manual Aim keeps reticle in forward tactical band: {aimed:?} vs px={px}"
        );
        g.input.set_analog_aim(Fixed::ZERO, Fixed::ZERO);
        g.input.set_analog_turn(Fixed::ZERO);
        g.tick(32);
        assert_eq!(g.fx.rig.heading(), turned);
        assert!(
            (g.sim.active.manual_aim_x - aimed.0).abs() < Fixed::from_int(24)
                && (g.sim.active.manual_aim_y - aimed.1).abs() < Fixed::from_int(24),
            "releasing stick must hold forward tactical aim without snapping to resting mouse"
        );
        g.toggle_aim();
        g.input.set_analog_turn(Fixed::ONE);
        g.tick(48);
        assert!(g.fx.rig.heading() > turned);
    });
}

#[test]
fn real_pointer_motion_reclaims_aim_on_that_frame_and_touch_resumes_auto() {
    use p0nic::{input::InputMode, sim::AimMode};

    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::headless(1280, 720);
    let game = install(&mut app);
    app.add_system(sim_input_system::system());
    game.set_mode(p0nic::sim::RunMode::Classic);
    game.start_run();
    game.update(|g| {
        g.skip_cine();
    });
    for _ in 0..4 {
        mock::advance_ms(16);
        app.tick();
    }
    game.set_input_mode(InputMode::Gamepad);
    game.toggle_aim();
    let x = Fixed::from_int(737);
    let y = Fixed::from_int(325);
    app.add_resource(mouse_motion(x, y));
    mock::advance_ms(16);
    app.tick();
    game.read(|g| {
        assert_eq!(g.input_mode, InputMode::Keyboard);
        let ac = &g.sim.active;
        let marker = project(
            g.fx.camera(),
            g.fx.view_rect,
            [ac.manual_aim_x, Fixed::from_int(8), ac.manual_aim_y],
        )
        .unwrap();
        assert!(
            (marker.x - x).abs() < Fixed::from_int(2) && (marker.y - y).abs() < Fixed::from_int(2),
            "{marker:?}"
        );
    });
    game.set_input_mode(InputMode::Gamepad);
    mock::advance_ms(16);
    app.tick();
    assert_eq!(game.input_mode(), InputMode::Gamepad);
    game.set_input_mode(InputMode::Touch);
    mock::advance_ms(16);
    app.tick();
    game.read(|g| assert_eq!(g.sim.active.aim_mode, AimMode::Auto));
}

#[test]
fn third_person_autoplay_steers_away_from_the_wall_in_world_coordinates() {
    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::headless(1280, 720);
    let game = install(&mut app);
    game.set_mode(p0nic::sim::RunMode::Classic);
    game.start_run();
    game.update(|g| {
        g.skip_cine();
        g.set_autoplay(Autoplay::Move);
        g.fx.rig.toggle(Fixed::ZERO);
        settle(&mut g.fx.rig);
        let x = Fixed::from_int(50);
        g.sim.player.x = x;
        let desired = p0nic::sim::bot_move(&g.sim);
        assert!(desired.x > desired.y.abs());
        let y = g.sim.player.y;
        g.tick(32);
        assert!(
            g.sim.player.x - x > (g.sim.player.y - y).abs(),
            "the bot should move right"
        );
    });
}

#[test]
fn swapping_from_touch_to_keyboard_drops_center_preference_on_the_next_attack() {
    use p0nic::{
        input::InputMode,
        sim::{FIXED_DT, MoveInput},
    };
    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::headless(640, 294);
    let game = install(&mut app);
    game.set_run_seed(42);
    game.set_mode(p0nic::sim::RunMode::Classic);
    game.select_weapon(WeaponId::Missile);
    game.start_run();
    game.update(|g| {
        g.skip_cine();
        g.sim.weapons[0].cooldown = Fixed::from_int(20);
        for _ in 0..400 {
            if g.sim.enemies.len() >= 2 {
                break;
            }
            g.sim.step(
                FIXED_DT,
                MoveInput {
                    x: Fixed::ZERO,
                    y: Fixed::ZERO,
                },
            );
            g.sim.drain_events().for_each(drop);
        }
        g.sim.enemies.truncate(2);
        assert_eq!(g.sim.enemies.len(), 2);
        g.fx.rig.toggle(Fixed::ZERO);
        settle(&mut g.fx.rig);
        for (ms, mode) in [(16, InputMode::Touch), (32, InputMode::Keyboard)] {
            g.set_input_mode(mode);
            let (px, py) = (g.sim.player.x, g.sim.player.y);
            for (e, (dx, dy)) in g.sim.enemies.iter_mut().zip([(0, 80), (155, 0)]) {
                e.x = px + Fixed::from_int(dx);
                e.y = py + Fixed::from_int(dy);
            }
            g.sim.weapons[0].cooldown = Fixed::ZERO;
            g.tick(ms);
            let shot = g.sim.weapons[0];
            assert!(shot.cooldown.is_positive());
            if mode == InputMode::Touch {
                assert!(shot.aim.abs() < Fixed::from_ratio(1, 100));
            } else {
                assert!(shot.aim > Fixed::ONE);
            }
        }
    });
}

#[test]
fn boss_drift_locks_faster_than_mobs_and_yields_to_manual_turn() {
    let mut rig = CameraRig::new();
    rig.toggle(Fixed::ZERO);
    settle(&mut rig);
    let boss_threat = Threat {
        sector: 6,
        heading: Fixed::from_int(-90),
        boss: true,
    };
    // Boss auto-drift activates after 650 ms (vs 2000 ms for mobs).
    for _ in 0..50 {
        rig.drift(16, Some(boss_threat));
        rig.step(16);
    }
    assert!(rig.auto_aiming(), "boss drift should engage within 800 ms");
    // Give it ~1.5s more to rotate strongly toward the Boss.
    for _ in 0..95 {
        rig.drift(16, Some(boss_threat));
        rig.step(16);
    }
    assert!(
        (rig.heading() - Fixed::from_int(90)).abs() > Fixed::from_int(60),
        "boss drift should swing decisively toward the Boss: {}",
        rig.heading()
    );
    // Manual camera turn immediately takes precedence and restarts the quiet window.
    rig.turn(Fixed::from_int(25));
    let held = rig.heading();
    for _ in 0..30 {
        rig.drift(16, Some(boss_threat));
        rig.step(16);
    }
    assert!(!rig.auto_aiming(), "manual turn pauses Boss drift");
    assert_eq!(rig.heading(), held);
}

fn make_test_enemy(uid: u32, kind: p0nic::data::EnemyId, x: i32, y: i32) -> p0nic::sim::Enemy {
    let def = kind.def();
    p0nic::sim::Enemy {
        uid,
        kind,
        x: Fixed::from_int(x),
        y: Fixed::from_int(y),
        vx: Fixed::ZERO,
        vy: Fixed::ZERO,
        kb_vx: Fixed::ZERO,
        kb_vy: Fixed::ZERO,
        hp: Fixed::from_int(5000),
        max_hp: Fixed::from_int(5000),
        radius: def.radius,
        facing: Fixed::ZERO,
        elite: false,
        state: p0nic::sim::AiState::Chase,
        state_time: Fixed::ZERO,
        attack_cd: Fixed::from_int(9),
        hit_flash: Fixed::ZERO,
        burn: Fixed::ZERO,
        burn_dps: Fixed::ZERO,
        burn_slot: p0nic::sim::NO_RING_SLOT,
        chill: Fixed::ZERO,
        anim: Fixed::ZERO,
        phase: 0,
        dash_x: Fixed::ZERO,
        dash_y: Fixed::ZERO,
        alive: true,
        boss_role: p0nic::sim::BossRole::Standard,
        posture: Fixed::ZERO,
        stagger_timer: Fixed::ZERO,
        stagger_count: 0,
        dps_window: Fixed::ZERO,
        phase_invuln: Fixed::ZERO,
        charge_combo: 0,
        charge_total: 0,
        prop_ambush: false,
    }
}

#[test]
fn top_down_boss_framing_puts_boss_opposite_hero_within_safe_box() {
    use p0nic::data::EnemyId;
    use p0nic::view::arena::camera::boss_indicator;

    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::headless(1280, 720);
    let game = install(&mut app);
    game.set_mode(p0nic::sim::RunMode::Classic);
    game.start_run();
    game.update(|g| {
        g.skip_cine();
        g.sim.enemies.clear();
        g.sim.hazards.clear();
        g.sim.player.x = Fixed::from_int(600);
        g.sim.player.y = Fixed::from_int(500);
        g.sim.player.max_hp = Fixed::from_int(9999);
        g.sim.player.hp = Fixed::from_int(9999);
        let uid = 9001;
        g.sim
            .enemies
            .push(make_test_enemy(uid, EnemyId::Butcher, 980, 500));
        g.sim.boss_uid = Some(uid);
    });
    for _ in 0..80 {
        game.update(|g| {
            g.sim.player.x = Fixed::from_int(600);
            g.sim.player.y = Fixed::from_int(500);
            if let Some(b) = g
                .sim
                .enemies
                .iter_mut()
                .find(|e| e.alive && e.kind.def().boss)
            {
                b.x = Fixed::from_int(980);
                b.y = Fixed::from_int(500);
            }
        });
        mock::advance_ms(16);
        app.tick();
    }
    game.read(|g| {
        let cam = g.fx.camera();
        let view = g.fx.view_rect;
        // Camera shifted toward the Boss on the right, keeping BOTH hero (left)
        // and Boss (right, 380u away — off-screen without framing!) inside view.
        assert!(
            cam.center[0] > g.sim.player.x + Fixed::from_int(100),
            "camera center should shift toward Boss: cam={:?}, player_x={}",
            cam.center,
            g.sim.player.x
        );
        let p_hero = project(cam, view, [g.sim.player.x, Fixed::ZERO, g.sim.player.y]).unwrap();
        let p_boss = project(
            cam,
            view,
            [Fixed::from_int(980), Fixed::ZERO, Fixed::from_int(500)],
        )
        .unwrap();
        let hx = (p_hero.x / view.w).to_f32();
        let bx = (p_boss.x / view.w).to_f32();
        assert!(
            (0.25..=0.40).contains(&hx),
            "hero should sit comfortably on the left side inside Safe-Box: hx={hx}"
        );
        assert!(
            (0.65..=0.96).contains(&bx),
            "Boss 380u away should stay visible on the opposite right side: bx={bx}"
        );
        assert!(boss_indicator().is_some_and(|ind| ind.on_screen));
    });

    // Move Boss far off-screen (900u right): hero MUST stay inside Safe-Box and
    // boss_indicator flips to off-screen!
    for _ in 0..60 {
        game.update(|g| {
            g.sim.player.x = Fixed::from_int(600);
            g.sim.player.y = Fixed::from_int(500);
            if let Some(b) = g
                .sim
                .enemies
                .iter_mut()
                .find(|e| e.alive && e.kind.def().boss)
            {
                b.x = Fixed::from_int(1500);
                b.y = Fixed::from_int(500);
            }
        });
        mock::advance_ms(16);
        app.tick();
    }
    game.read(|g| {
        let cam = g.fx.camera();
        let view = g.fx.view_rect;
        let p_hero = project(cam, view, [g.sim.player.x, Fixed::ZERO, g.sim.player.y]).unwrap();
        let hx = (p_hero.x / view.w).to_f32();
        assert!(
            hx >= 0.24,
            "hard Player Safe-Box must hold even for far Bosses: hx={hx}"
        );
        assert!(boss_indicator().is_some_and(|ind| !ind.on_screen));
    });
}

#[test]
fn mob_wave_bias_shifts_toward_one_sided_pack_and_centers_when_surrounded() {
    use p0nic::data::EnemyId;

    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::headless(1280, 720);
    let game = install(&mut app);
    game.set_mode(p0nic::sim::RunMode::Classic);
    game.start_run();
    game.update(|g| {
        g.skip_cine();
        g.sim.enemies.clear();
        g.sim.hazards.clear();
        g.sim.player.x = Fixed::from_int(800);
        g.sim.player.y = Fixed::from_int(500);
        g.sim.player.max_hp = Fixed::from_int(9999);
        g.sim.player.hp = Fixed::from_int(9999);
        for (i, dy) in [-60, -30, 0, 30, 60].into_iter().enumerate() {
            g.sim.enemies.push(make_test_enemy(
                9100 + i as u32,
                EnemyId::Shooter,
                1040,
                500 + dy,
            ));
        }
    });
    for _ in 0..90 {
        game.update(|g| {
            g.sim.player.x = Fixed::from_int(800);
            g.sim.player.y = Fixed::from_int(500);
            for (i, e) in g.sim.enemies.iter_mut().enumerate() {
                e.x = Fixed::from_int(1040);
                e.y = Fixed::from_int(440 + (i as i32) * 30);
            }
        });
        mock::advance_ms(16);
        app.tick();
    }
    let one_sided_dx = game.read(|g| (g.fx.camera().center[0] - g.sim.player.x).to_f32());
    assert!(
        one_sided_dx > 40.0 && one_sided_dx <= 90.0,
        "one-sided mob pack should pull camera gently toward the heavy side: dx={one_sided_dx}"
    );

    // Surround the hero equally from the opposite side: concentration drops < 0.30,
    // so the camera eases smoothly back to centered for 360° danmaku reading.
    game.update(|g| {
        for (i, dy) in [-60, -30, 0, 30, 60].into_iter().enumerate() {
            g.sim.enemies.push(make_test_enemy(
                9200 + i as u32,
                EnemyId::Shooter,
                560,
                500 + dy,
            ));
        }
    });
    for _ in 0..150 {
        game.update(|g| {
            g.sim.player.x = Fixed::from_int(800);
            g.sim.player.y = Fixed::from_int(500);
            for (i, e) in g.sim.enemies.iter_mut().enumerate() {
                if i < 5 {
                    e.x = Fixed::from_int(1040);
                    e.y = Fixed::from_int(440 + (i as i32) * 30);
                } else {
                    e.x = Fixed::from_int(560);
                    e.y = Fixed::from_int(440 + ((i - 5) as i32) * 30);
                }
            }
        });
        mock::advance_ms(16);
        app.tick();
    }
    let surrounded_dx = game.read(|g| (g.fx.camera().center[0] - g.sim.player.x).abs().to_f32());
    assert!(
        surrounded_dx < 16.0,
        "surrounded hero should ease back to centered camera: |dx|={surrounded_dx}"
    );
}

#[test]
fn third_person_toggle_and_pitch_adapt_dynamically_to_live_boss() {
    use p0nic::data::EnemyId;
    use p0nic::sim::AiState;

    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::headless(1280, 720);
    let game = install(&mut app);
    game.set_mode(p0nic::sim::RunMode::Classic);
    game.start_run();
    game.set_autoplay(Autoplay::Off);
    game.update(|g| {
        g.skip_cine();
        g.sim.enemies.clear();
        g.sim.hazards.clear();
        g.sim.player.x = Fixed::from_int(600);
        g.sim.player.y = Fixed::from_int(500);
        // Hero faces WEST, while the Boss spawns EAST: pressing `V` should
        // still swing the 3D camera directly toward the Boss!
        g.sim.player.facing = Fixed::PI;
        g.sim.player.max_hp = Fixed::from_int(9999);
        g.sim.player.hp = Fixed::from_int(9999);
        let mut boss = make_test_enemy(9901, EnemyId::MilkFrogKing, 940, 500);
        boss.hp = Fixed::from_int(99_999);
        boss.max_hp = Fixed::from_int(99_999);
        g.sim.boss_uid = Some(boss.uid);
        g.sim.enemies.push(boss);
    });

    game.toggle_camera();
    let heading_after_toggle = game.read(|g| g.fx.rig.heading().to_f32());
    assert!(
        (heading_after_toggle - 90.0).abs() <= 2.0,
        "toggling into 3D during a Boss fight should orient toward the east Boss: heading={heading_after_toggle}"
    );

    // 1. Far Boss (340u): pitch steepens to expose the dodge floor.
    for _ in 0..80 {
        game.update(|g| {
            g.sim.player.x = Fixed::from_int(600);
            g.sim.player.y = Fixed::from_int(500);
            g.sim.player.hp = g.sim.player.max_hp;
            if let Some(b) = g.sim.enemies.first_mut() {
                b.x = Fixed::from_int(940);
                b.y = Fixed::from_int(500);
                b.state = AiState::Chase;
            }
        });
        mock::advance_ms(16);
        app.tick();
    }
    let far_pitch = game.read(|g| g.fx.camera().pitch_deg.to_f32());

    // 2. Close Boss (90u): pitch tilts UP cleanly to frame the towering Boss.
    for _ in 0..90 {
        game.update(|g| {
            g.sim.player.x = Fixed::from_int(600);
            g.sim.player.y = Fixed::from_int(500);
            g.sim.player.hp = g.sim.player.max_hp;
            if let Some(b) = g.sim.enemies.first_mut() {
                b.x = Fixed::from_int(690);
                b.y = Fixed::from_int(500);
                b.state = AiState::Chase;
            }
        });
        mock::advance_ms(16);
        app.tick();
    }
    let (close_pitch, close_crown_frac, close_hero_frac) = game.read(|g| {
        let cam = g.fx.camera();
        let view = g.fx.view_rect;
        let crown = project(
            cam,
            view,
            [
                Fixed::from_int(690),
                Fixed::from_int(90),
                Fixed::from_int(500),
            ],
        )
        .unwrap();
        let hero = project(
            cam,
            view,
            [Fixed::from_int(600), Fixed::ZERO, Fixed::from_int(500)],
        )
        .unwrap();
        (
            cam.pitch_deg.to_f32(),
            (crown.y / view.h).to_f32(),
            (hero.y / view.h).to_f32(),
        )
    });
    assert!(
        far_pitch > 24.0 && close_pitch < 19.5 && far_pitch - close_pitch > 5.5,
        "3D pitch must dynamically adapt with Boss distance: far={far_pitch} close={close_pitch}"
    );
    assert!(
        (0.10..=0.55).contains(&close_crown_frac) && (0.55..=0.90).contains(&close_hero_frac),
        "both Boss crown ({close_crown_frac}) and hero feet ({close_hero_frac}) must stay well framed"
    );

    // 3. MilkFrogKing mid-leap peak (+44u): tilts further UP to keep crown clear of top HUD.
    for _ in 0..90 {
        game.update(|g| {
            g.sim.player.x = Fixed::from_int(600);
            g.sim.player.y = Fixed::from_int(500);
            g.sim.player.hp = g.sim.player.max_hp;
            if let Some(b) = g.sim.enemies.first_mut() {
                b.x = Fixed::from_int(690);
                b.y = Fixed::from_int(500);
                b.state = AiState::Dash;
                b.state_time = Fixed::from_ratio(31, 100);
            }
        });
        mock::advance_ms(16);
        app.tick();
    }
    let leap_pitch = game.read(|g| g.fx.camera().pitch_deg.to_f32());
    assert!(
        leap_pitch < close_pitch - 1.2,
        "leaping Boss should tilt camera further up: leap={leap_pitch} close={close_pitch}"
    );

    // 4. Clearing the Boss eases pitch smoothly back toward neutral 22°.
    game.update(|g| {
        g.sim.enemies.clear();
        g.sim.boss_uid = None;
    });
    for _ in 0..160 {
        game.update(|g| g.sim.player.hp = g.sim.player.max_hp);
        mock::advance_ms(16);
        app.tick();
    }
    let neutral_pitch = game.read(|g| g.fx.camera().pitch_deg.to_f32());
    assert!(
        (neutral_pitch - 22.0).abs() < 0.6,
        "after Boss dies, pitch should ease smoothly back to neutral 22°: {neutral_pitch}"
    );
}

#[test]
fn turn_direct_snaps_yaw_immediately_without_spring_lag() {
    let mut rig = CameraRig::new();
    rig.toggle(Fixed::ZERO);
    settle(&mut rig);
    let before = rig.yaw();

    rig.turn_direct(Fixed::from_int(35));
    assert_eq!(
        rig.yaw(),
        before + Fixed::from_int(35),
        "turn_direct updates visible yaw on the same frame"
    );
    assert_eq!(
        rig.heading(),
        before + Fixed::from_int(35),
        "turn_direct keeps target heading locked to visible yaw"
    );

    // Stepping afterwards must not overshoot or bounce back.
    for _ in 0..30 {
        rig.step(16);
        assert_eq!(
            rig.yaw(),
            before + Fixed::from_int(35),
            "turn_direct leaves zero spring velocity so yaw never overshoots"
        );
    }
}

#[test]
fn moving_in_third_person_pauses_auto_drift_until_idle() {
    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::headless(640, 360);
    let game = install(&mut app);
    game.set_mode(p0nic::sim::RunMode::Classic);
    game.select_weapon(WeaponId::Missile);
    game.start_run();
    game.set_autoplay(Autoplay::Off);
    for _ in 0..8 {
        mock::advance_ms(33);
        app.tick();
    }
    // Face west so the 3D camera looks west while enemies are held east.
    game.update(|g| {
        g.sim.player.facing = Fixed::PI;
        g.sim.player.max_hp = Fixed::from_int(9999);
        g.sim.player.hp = Fixed::from_int(9999);
    });
    game.toggle_camera();
    // Let the toggle transition settle while holding movement right.
    game.update(|g| g.input.set_move(MoveControl::Up, true));
    for _ in 0..60 {
        game.update(|g| {
            let (px, pz) = (g.sim.player.x, g.sim.player.y);
            for (i, enemy) in g.sim.enemies.iter_mut().enumerate() {
                if !enemy.alive {
                    continue;
                }
                enemy.x = px + Fixed::from_int(150 + (i % 5) as i32 * 16);
                enemy.y = pz + Fixed::from_int([0, 16, -16, 32, -32, 48, -48][i % 7]);
                enemy.hp = enemy.max_hp;
            }
        });
        mock::advance_ms(33);
        app.tick();
    }
    let settled_while_moving = game.read(|g| g.fx.rig.yaw());

    // Continue walking for ~4 seconds: auto-drift must stay paused so steering never swerves.
    for _ in 0..120 {
        game.update(|g| {
            let (px, pz) = (g.sim.player.x, g.sim.player.y);
            for (i, enemy) in g.sim.enemies.iter_mut().enumerate() {
                if !enemy.alive {
                    continue;
                }
                enemy.x = px + Fixed::from_int(150 + (i % 5) as i32 * 16);
                enemy.y = pz + Fixed::from_int([0, 16, -16, 32, -32, 48, -48][i % 7]);
                enemy.hp = enemy.max_hp;
            }
        });
        mock::advance_ms(33);
        app.tick();
    }
    let after_walking = game.read(|g| g.fx.rig.yaw());
    assert!(
        (after_walking - settled_while_moving).abs() <= Fixed::from_int(1),
        "auto-drift must stay paused while walking: before={settled_while_moving} after={after_walking}"
    );

    // Release movement: once idle past the quiet window, gentle drift resumes toward the east pack.
    game.update(|g| g.input.set_move(MoveControl::Up, false));
    for _ in 0..220 {
        game.update(|g| {
            let (px, pz) = (g.sim.player.x, g.sim.player.y);
            for (i, enemy) in g.sim.enemies.iter_mut().enumerate() {
                if !enemy.alive {
                    continue;
                }
                enemy.x = px + Fixed::from_int(150 + (i % 5) as i32 * 16);
                enemy.y = pz + Fixed::from_int([0, 16, -16, 32, -32, 48, -48][i % 7]);
                enemy.hp = enemy.max_hp;
            }
        });
        mock::advance_ms(33);
        app.tick();
    }
    let yaw = game.read(|g| g.fx.rig.yaw()).to_int();
    let off = (yaw - 90 + 180).rem_euclid(360) - 180;
    assert!(
        off.abs() <= 6,
        "after releasing movement, idle drift should resume toward east pack: yaw={yaw}"
    );
}
