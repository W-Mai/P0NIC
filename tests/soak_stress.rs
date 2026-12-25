//! Headless regressions for arena rendering at screen edges and during combat.
//! Run the longer debug soak with `cargo test --test soak_stress -- --include-ignored`.

use std::time::Instant;

use mirui::core::model::ModelHandle;
use mirui::core::time::mock;
use mirui::prelude::*;
use mirui::surface::framebuf::FramebufSurface;
use mirui::types::PhysicalRect;
use p0nic::data::{ItemId, WeaponId};
use p0nic::model::{Autoplay, Screen};
use p0nic::sim::{BlackHole, BossRole, ElementReactionKind, Phase, RunMode, SimEvent, SurfaceKind};
use p0nic::view::arena::optics::OpticsField;

fn flush_noop(_buf: &[u8], _area: PhysicalRect) {}

#[test]
fn black_hole_just_outside_left_edge() {
    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::headless(1280, 720);
    let game = p0nic::install(&mut app);
    game.set_mode(RunMode::Classic);
    game.start_run();
    game.update(|g| {
        g.skip_cine();
    });
    for _ in 0..4 {
        mock::advance_ms(16);
        app.tick();
    }
    game.update(|g| {
        let cam = g.fx.camera();
        // 320px half-width + 155px projected radius + 4px offscreen.
        g.sim.black_holes[0] = BlackHole {
            active: true,
            x: cam.center[0] - Fixed::from_int(479),
            y: cam.center[2],
            radius: Fixed::from_int(115),
            life: Fixed::ONE,
            damage: Fixed::from_int(12),
            absorbed: 0,
            origin_slot: p0nic::sim::NO_RING_SLOT,
        };
        let field = OpticsField::collect(cam, g.fx.view_rect, g);
        assert!(
            field.lenses[..field.lens_n]
                .iter()
                .any(|lens| lens.cx + lens.rx < -1)
        );
    });
    mock::advance_ms(16);
    app.tick();
    assert!(app.snapshot().unwrap().is_some());
}

#[test]
fn simultaneous_frost_and_burn_render_on_a_visible_boss() {
    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::headless(1280, 720);
    let game = p0nic::install(&mut app);
    game.set_mode(RunMode::Classic);
    game.start_run();
    game.update(|g| {
        g.skip_cine();
        let uid = g.sim.spawn_debt_collector();
        let boss = g.sim.enemies.iter_mut().find(|e| e.uid == uid).unwrap();
        boss.chill = Fixed::ONE;
        boss.burn = Fixed::ONE;
    });
    for _ in 0..4 {
        mock::advance_ms(16);
        app.tick();
    }
    assert!(game.read(|g| g.fx.visible[..g.fx.visible_count].contains(&g.sim.boss_uid.unwrap())));
}

#[test]
#[cfg_attr(debug_assertions, ignore = "690-frame combat soak")]
fn classic_and_tower_camera_soak() {
    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::new(FramebufSurface::new(1280, 720, flush_noop));
    let game = p0nic::install(&mut app);

    // 1. Classic combat, shop and camera transitions.
    game.set_mode(RunMode::Classic);
    game.select_weapon(WeaponId::KeyboardWarrior);
    game.start_run();
    game.set_autoplay(Autoplay::All);
    game.update(|g| {
        g.skip_cine();
        g.sim.player.max_hp = Fixed::from_int(400);
        g.sim.player.hp = Fixed::from_int(320);
        g.sim.player.max_shield = Fixed::from_int(60);
        g.sim.player.shield = Fixed::from_int(40);
    });

    let mut max_frame_ms = 0.0f64;
    let mut worst_frame = 0usize;

    for frame in 0..480usize {
        if matches!(frame, 40 | 220 | 300 | 400) {
            game.toggle_camera();
        }
        if frame == 80 {
            // Stress burning oil, cryo, coffee shock, black hole, explosions & 100% debt in 3D!
            game.update(|g| {
                let (px, py) = (g.sim.player.x, g.sim.player.y);
                g.sim.spawn_surface(
                    SurfaceKind::BurningOil,
                    px - Fixed::from_int(60),
                    py,
                    Fixed::from_int(65),
                );
                g.sim.spawn_surface(
                    SurfaceKind::Cryo,
                    px + Fixed::from_int(55),
                    py + Fixed::from_int(30),
                    Fixed::from_int(60),
                );
                g.sim.spawn_surface(
                    SurfaceKind::Coffee,
                    px,
                    py - Fixed::from_int(50),
                    Fixed::from_int(55),
                );
                g.sim.black_holes[0] = BlackHole {
                    active: true,
                    x: px + Fixed::from_int(70),
                    y: py - Fixed::from_int(40),
                    radius: Fixed::from_int(72),
                    life: Fixed::from_int(5),
                    damage: Fixed::from_int(15),
                    absorbed: 8,
                    origin_slot: p0nic::sim::NO_RING_SLOT,
                };
                g.sim.debt.pct = 100;
                g.fx.ingest(&SimEvent::Explosion {
                    x: px + Fixed::from_int(30),
                    y: py + Fixed::from_int(20),
                    radius: Fixed::from_int(95),
                    friendly: true,
                });
                g.fx.ingest(&SimEvent::OomFusion {
                    x: px - Fixed::from_int(40),
                    y: py - Fixed::from_int(30),
                    absorbed: 10,
                });
                g.fx.ingest(&SimEvent::SurfaceReaction {
                    kind: ElementReactionKind::CryoShatter,
                    x: px + Fixed::from_int(55),
                    y: py + Fixed::from_int(30),
                });
                g.fx.ingest(&SimEvent::ShopRobbed { x: px, y: py });
            });
        }
        if frame == 180 {
            // Trigger near-plane 3D explosion/ring directly near the camera eye!
            game.update(|g| {
                let cam = g.fx.camera();
                let (sy, cy) = (Fixed::sin_deg(cam.yaw_deg), Fixed::cos_deg(cam.yaw_deg));
                let near_x = cam.center[0] - sy * Fixed::from_int(215);
                let near_z = cam.center[2] - cy * Fixed::from_int(215);
                g.fx.ingest(&SimEvent::Explosion {
                    x: near_x,
                    y: near_z,
                    radius: Fixed::from_int(150),
                    friendly: true,
                });
                g.fx.ingest(&SimEvent::OomFusion {
                    x: near_x,
                    y: near_z,
                    absorbed: 20,
                });
                g.sim.black_holes[1] = BlackHole {
                    active: true,
                    x: near_x,
                    y: near_z,
                    radius: Fixed::from_int(120),
                    life: Fixed::from_int(3),
                    damage: Fixed::from_int(10),
                    absorbed: 12,
                    origin_slot: p0nic::sim::NO_RING_SLOT,
                };
                // Grant several items for mutation + transformation visual stress.
                for &item in ItemId::ALL.iter().take(6) {
                    g.sim
                        .items
                        .push(p0nic::sim::ItemInst { def: item, tier: 1 });
                }
            });
        }
        if frame == 280 {
            game.update(|g| {
                g.sim.player.materials = 500;
                g.sim.phase = Phase::Shop;
                g.screen = Screen::Arena;
            });
        }
        if frame == 300 {
            game.update(|g| {
                if g.sim.phase == Phase::Shop {
                    g.sim.phase = Phase::Arena;
                }
            });
        }
        if frame == 360 {
            // Spawn special bosses (DebtCollector + Undefined404) with stagger/chill/burn!
            game.update(|g| {
                g.sim.spawn_debt_collector();
                if let Some(e) = g.sim.enemies.last_mut() {
                    e.stagger_timer = Fixed::from_int(3);
                    e.chill = Fixed::from_int(3);
                    e.burn = Fixed::from_int(3);
                }
                if let Some(first) = g.sim.enemies.first_mut() {
                    first.boss_role = BossRole::Undefined404;
                }
            });
        }

        let t0 = Instant::now();
        mock::advance_ms(16);
        app.tick();
        let ms = t0.elapsed().as_secs_f64() * 1000.0;
        if ms > max_frame_ms {
            max_frame_ms = ms;
            worst_frame = frame;
        }
        game.update(|g| {
            g.skip_cine();
            if g.sim.player.hp < Fixed::from_int(40) {
                g.sim.player.hp = g.sim.player.max_hp;
            }
        });
    }
    println!("classic soak max_frame_ms = {max_frame_ms:.2} ms (frame {worst_frame})");

    // 2. Switch cameras during the seven-floor tower run.
    game.set_mode(RunMode::Tower);
    game.start_run();
    game.set_autoplay(Autoplay::All);
    for floor in 1u8..=7 {
        game.update(|g| {
            g.skip_cine();
            g.sim.enter_tower_floor(floor, 0);
            g.sim.player.max_hp = Fixed::from_int(500);
            g.sim.player.hp = Fixed::from_int(500);
        });
        if floor % 2 == 1 {
            game.toggle_camera();
        }
        for _ in 0..30 {
            let t0 = Instant::now();
            mock::advance_ms(16);
            app.tick();
            let ms = t0.elapsed().as_secs_f64() * 1000.0;
            if ms > max_frame_ms {
                max_frame_ms = ms;
            }
            game.update(|g| {
                g.skip_cine();
                g.sim.player.hp = g.sim.player.max_hp;
            });
        }
    }
    println!("classic+tower soak max_frame_ms = {max_frame_ms:.2} ms");
}

#[test]
fn tiny_viewports_render_with_optics() {
    let _clock = mock::install();
    for &(w, h) in &[(1u16, 1u16), (2, 2), (16, 16), (400, 225)] {
        mock::set_ms(0);
        let mut app = App::new(FramebufSurface::new(w, h, flush_noop));
        let game = p0nic::install(&mut app);
        game.set_mode(RunMode::Classic);
        game.start_run();
        game.toggle_camera();
        game.update(|g| {
            g.skip_cine();
            g.sim.debt.pct = 100;
            g.sim.spawn_surface(
                SurfaceKind::BurningOil,
                g.sim.player.x,
                g.sim.player.y,
                Fixed::from_int(60),
            );
            g.fx.ingest(&SimEvent::Explosion {
                x: g.sim.player.x,
                y: g.sim.player.y,
                radius: Fixed::from_int(80),
                friendly: true,
            });
        });
        for _ in 0..6 {
            mock::advance_ms(16);
            app.tick();
        }
    }
}
