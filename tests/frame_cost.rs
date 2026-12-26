//! Frame-cost probe (ignored by default): prints the average tick time so
//! floor and material changes can be judged against the frame budget.

use mirui::core::model::ModelHandle;
use mirui::core::time::mock;
use mirui::prelude::*;
use mirui::surface::framebuf::FramebufSurface;
use mirui::types::{Fixed, PhysicalRect};
use p0nic::data::{EnemyId, WeaponId};
use p0nic::install;
use p0nic::model::Autoplay;
use p0nic::sim::{AiState, Enemy, ProjStyle, Projectile};

fn measure(scale: u16, third_person: bool) -> std::time::Duration {
    let _clock = mock::install();
    mock::set_ms(0);
    let flush: fn(&[u8], PhysicalRect) = |_buf, _area| {};
    let mut app = App::new(
        FramebufSurface::builder(1280 * scale, 720 * scale, flush)
            .scale(Fixed::from_int(i32::from(scale)))
            .build(),
    );
    let game = install(&mut app);
    game.set_mode(p0nic::sim::RunMode::Classic);
    game.select_weapon(WeaponId::Missile);
    game.start_run();
    game.set_autoplay(Autoplay::All);
    for _ in 0..10 {
        mock::advance_ms(16);
        app.tick();
    }
    if third_person {
        game.toggle_camera();
        for _ in 0..90 {
            mock::advance_ms(16);
            app.tick();
        }
    }
    let start = std::time::Instant::now();
    for _ in 0..30 {
        mock::advance_ms(16);
        app.tick();
    }
    start.elapsed() / 30
}

#[test]
#[ignore = "perf probe"]
fn frame_cost_1x() {
    println!("top-down, scale 1: {:?} per frame", measure(1, false));
}

#[test]
#[ignore = "perf probe"]
fn frame_cost_2x() {
    println!("top-down, scale 2: {:?} per frame", measure(2, false));
}

#[test]
#[ignore = "perf probe"]
fn frame_cost_third_person_1x() {
    println!("third person, scale 1: {:?} per frame", measure(1, true));
}

#[test]
#[ignore = "perf probe"]
fn frame_cost_third_person_2x() {
    println!("third person, scale 2: {:?} per frame", measure(2, true));
}

fn foe(uid: u32, kind: EnemyId, x: Fixed, y: Fixed) -> Enemy {
    Enemy {
        uid,
        kind,
        x,
        y,
        vx: Fixed::ZERO,
        vy: Fixed::ZERO,
        kb_vx: Fixed::ZERO,
        kb_vy: Fixed::ZERO,
        hp: Fixed::from_int(500),
        max_hp: Fixed::from_int(500),
        radius: Fixed::from_int(10),
        facing: Fixed::ZERO,
        elite: false,
        state: AiState::Idle,
        state_time: Fixed::ZERO,
        attack_cd: Fixed::from_int(99),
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

/// Seed the same crowd for the density and fusion budget probes.
fn measure_danmaku(scale: u16, bullets: i32, foes: i32, third_person: bool) -> std::time::Duration {
    let _clock = mock::install();
    mock::set_ms(0);
    let flush: fn(&[u8], PhysicalRect) = |_buf, _area| {};
    let mut app = App::new(
        FramebufSurface::builder(1280 * scale, 720 * scale, flush)
            .scale(Fixed::from_int(i32::from(scale)))
            .build(),
    );
    let game = install(&mut app);
    game.set_mode(p0nic::sim::RunMode::Classic);
    game.select_weapon(WeaponId::Missile);
    game.start_run();
    game.set_autoplay(Autoplay::Off);
    for _ in 0..10 {
        mock::advance_ms(16);
        app.tick();
    }
    if third_person {
        game.toggle_camera();
        for _ in 0..90 {
            mock::advance_ms(16);
            app.tick();
        }
    }
    game.update(|state| {
        state.sim.enemies.clear();
        state.sim.projectiles.clear();
        let (px, py) = (state.sim.player.x, state.sim.player.y);
        for i in 0..foes {
            let gx = (i % 16) * 40 - 320;
            let gz = (i / 16) * 40 - 240;
            state.sim.enemies.push(foe(
                910_000 + i as u32,
                EnemyId::Hakimi,
                px + Fixed::from_int(gx),
                py + Fixed::from_int(gz),
            ));
        }
        let styles = [
            ProjStyle::Rice,
            ProjStyle::Kunai,
            ProjStyle::Scale,
            ProjStyle::Star,
            ProjStyle::Heart,
            ProjStyle::Butterfly,
            ProjStyle::Ofuda,
            ProjStyle::Magatama,
            ProjStyle::Needle,
            ProjStyle::Ring,
            ProjStyle::BigOrb,
            ProjStyle::Laser,
            ProjStyle::CurveLaser,
        ];
        for i in 0..bullets {
            let a = Fixed::from_int(i * 137 % 360);
            let (sn, cs) = (Fixed::sin_deg(a), Fixed::cos_deg(a));
            let d = Fixed::from_int(40 + (i * 29) % 96);
            let style = styles[(i as usize) % styles.len()];
            state.sim.projectiles.push(Projectile {
                x: px + cs * d,
                y: py + sn * d,
                vx: cs * Fixed::from_int(30),
                vy: sn * Fixed::from_int(30),
                radius: Fixed::from_int(if style == ProjStyle::BigOrb { 8 } else { 4 }),
                damage: Fixed::from_int(5),
                crit: false,
                pierce_left: 0,
                life: Fixed::from_int(10),
                from_player: true,
                weapon: None,
                style,
                explosion: Fixed::ZERO,
                burn: Fixed::ZERO,
                chill: Fixed::ZERO,
                chain: 0,
                last_hit: 0,
                hit_count: 0,
                len: Fixed::ZERO,
                path: [(Fixed::ZERO, Fixed::ZERO); 8],
                path_n: 0,
                accel: Fixed::ZERO,
                sway: Fixed::ZERO,
                delay: Fixed::ZERO,
                ast: p0nic::sim::AstFlags::EMPTY,
                slot: 0,
                recurse_depth: 0,
                bounce_left: 0,
                orbit_timer: Fixed::ZERO,
                orbit_angle: Fixed::ZERO,
            });
        }
    });
    let mut ticks = [std::time::Duration::ZERO; 60];
    for dt in &mut ticks {
        mock::advance_ms(16);
        let start = std::time::Instant::now();
        app.tick();
        *dt = start.elapsed();
    }
    assert!(
        game.read(|g| g.sim.oom_fusions_count > 0 && g.sim.phase == p0nic::sim::Phase::Arena),
        "the stress probe must trigger an OOM fusion and stay in combat"
    );
    let first = ticks[0];
    ticks.sort_unstable();
    println!("first: {first:?}, p95: {:?}", ticks[56]);
    ticks.iter().sum::<std::time::Duration>() / ticks.len() as u32
}

#[test]
#[ignore = "perf probe"]
fn frame_cost_fusion_240_1x() {
    for (foes, third) in [(0, false), (96, false), (192, false), (192, true)] {
        let mean = measure_danmaku(1, 240, foes, third);
        println!("240 shots + {foes} foes, third person {third}: {mean:?} per frame");
    }
}

#[test]
#[ignore = "perf probe"]
fn frame_cost_danmaku_300_1x() {
    println!(
        "danmaku 300 bullets + 192 foes, scale 1: {:?} per frame",
        measure_danmaku(1, 300, 192, false)
    );
}

#[test]
#[ignore = "perf probe"]
fn frame_cost_danmaku_300_2x() {
    println!(
        "danmaku 300 bullets + 192 foes, scale 2: {:?} per frame",
        measure_danmaku(2, 300, 192, false)
    );
}

/// The additional 1x scenes from the engineering performance budget.
/// Exercise the tower both at rest and with a continuously moving camera.
/// Each runs a live simulation and asserts the mechanic was still on screen.
#[test]
#[ignore = "perf probe"]
fn frame_cost_tower_and_bosses_1x() {
    use p0nic::sim::{BossLaser, BossNode, BossNodeKind, RunMode};
    for (label, boss) in [
        ("tower", None),
        ("tower moving", None),
        ("laser", Some(EnemyId::Golem)),
        ("blackout", Some(EnemyId::ProdOutage)),
    ] {
        let _clock = mock::install();
        mock::set_ms(0);
        let flush: fn(&[u8], PhysicalRect) = |_, _| {};
        let mut app = App::new(
            FramebufSurface::builder(1280, 720, flush)
                .scale(Fixed::ONE)
                .build(),
        );
        let game = install(&mut app);
        game.set_mode(if boss.is_some() {
            RunMode::Classic
        } else {
            RunMode::Tower
        });
        game.set_run_seed(0x5eed);
        game.start_run();
        game.update(|g| {
            g.skip_cine();
        });
        if boss == Some(EnemyId::Golem) {
            game.toggle_camera();
        }
        for _ in 0..90 {
            mock::advance_ms(16);
            app.tick();
        }
        if let Some(kind) = boss {
            game.update(|g| {
                let sim = &mut g.sim;
                let x = sim.player.x;
                let y = sim.player.y + Fixed::from_int(160);
                let mut e = foe(9001, kind, x, y);
                e.radius = Fixed::from_int(48);
                e.phase = 1;
                e.hp = Fixed::from_int(1450);
                e.max_hp = Fixed::from_int(2600);
                sim.enemies.clear();
                sim.enemies.push(e);
                sim.boss_uid = Some(e.uid);
                sim.boss_arena.gimmick_timer = Fixed::from_int(5);
                let dark = kind == EnemyId::ProdOutage;
                sim.boss_arena.blackout = dark;
                for (slot, (dx, dy)) in [(15, -86), (-110, -82), (0, 118)].into_iter().enumerate() {
                    sim.boss_arena.nodes[slot] = BossNode {
                        active: true,
                        kind: if dark {
                            BossNodeKind::ServerRack
                        } else {
                            BossNodeKind::StonePillar
                        },
                        x: x + Fixed::from_int(dx),
                        y: y + Fixed::from_int(dy),
                        radius: Fixed::from_int(27),
                        hp: Fixed::from_int(999),
                        max_hp: Fixed::from_int(999),
                        timer: Fixed::ONE,
                        aux: Fixed::ZERO,
                    };
                }
                sim.boss_arena.laser_uid = (!dark).then_some(e.uid);
                sim.boss_arena.laser = BossLaser {
                    active: !dark,
                    origin_x: x,
                    origin_y: y,
                    angle: -Fixed::PI / 2,
                    angular_vel: Fixed::from_ratio(4, 10),
                    charge_timer: Fixed::ZERO,
                    active_timer: Fixed::from_int(5),
                    length: Fixed::from_int(860),
                    width: Fixed::from_int(22),
                    tick_cd: Fixed::from_int(5),
                    oscillate: false,
                    half_time: Fixed::ZERO,
                };
            });
        }
        let moving = label == "tower moving";
        if moving {
            game.update(|g| g.input.set_move(p0nic::input::MoveControl::Right, true));
        }
        let mut centre = game.read(|g| g.fx.camera().center);
        let mut moved = 0;
        let mut times = [std::time::Duration::ZERO; 60];
        for dt in &mut times {
            mock::advance_ms(16);
            let start = std::time::Instant::now();
            app.tick();
            *dt = start.elapsed();
            if moving {
                let next = game.read(|g| g.fx.camera().center);
                moved += usize::from(next != centre);
                centre = next;
            }
        }
        assert!(
            !moving || moved >= 45,
            "camera moved on only {moved} of 60 frames"
        );
        game.read(|g| {
            assert_eq!(g.sim.phase, p0nic::sim::Phase::Arena);
            match boss {
                None => assert!(g.sim.tower.active),
                Some(EnemyId::Golem) => {
                    let beam = g.sim.boss_arena.laser;
                    assert!(beam.active && g.fx.rig.third_person);
                    let length = g.sim.laser_occluded_length(
                        beam.origin_x,
                        beam.origin_y,
                        beam.angle,
                        beam.length,
                    );
                    assert!(length < beam.length, "the boss beam must hit cover");
                }
                _ => assert!(g.sim.boss_arena.blackout),
            }
        });
        times.sort_unstable();
        let mean = times.iter().sum::<std::time::Duration>() / times.len() as u32;
        println!("{label}, 1x: {mean:?} per frame, p95: {:?}", times[56]);
    }
}

/// Compare Android mobile framebuffer layouts under Touch combat (VirtualJoystick
/// active + combat + optional OffscreenRender) so mobile FPS gains are measured
/// directly rather than guessed.
#[test]
#[ignore = "perf probe"]
fn frame_cost_mobile_profiles() {
    use p0nic::input::InputMode;
    use p0nic::view::arena::resolution;

    let cases: &[(&str, u16, u16, Fixed, bool, i32, i32)] = &[
        // Current Android v1.1.0 (6 MB budget on 2400x1080 dpr=3): 1864x839 @ 2.9125x + OffscreenRender
        (
            "old android 1864x839@2.91x (classic)",
            1864,
            839,
            Fixed::from_ratio(1864, 640),
            true,
            0,
            0,
        ),
        (
            "old android 1864x839@2.91x (danmaku)",
            1864,
            839,
            Fixed::from_ratio(1864, 640),
            true,
            240,
            120,
        ),
        // Alternative 2x integer: 1280x576 @ 2.0x + OffscreenRender
        (
            "alt android 1280x576@2.00x (classic)",
            1280,
            576,
            Fixed::from_int(2),
            true,
            0,
            0,
        ),
        (
            "alt android 1280x576@2.00x (danmaku)",
            1280,
            576,
            Fixed::from_int(2),
            true,
            240,
            120,
        ),
        // Proposed 1x exact integer: 831x374 @ 1.0x, direct draw (no OffscreenRender)
        (
            "new android 831x374@1.00x (classic)",
            831,
            374,
            Fixed::ONE,
            false,
            0,
            0,
        ),
        (
            "new android 831x374@1.00x (danmaku)",
            831,
            374,
            Fixed::ONE,
            false,
            240,
            120,
        ),
        // Proposed 1x portrait: 374x831 @ 1.0x, direct draw
        (
            "new android 374x831@1.00x (portrait)",
            374,
            831,
            Fixed::ONE,
            false,
            240,
            120,
        ),
    ];

    for &(label, pw, ph, scale, use_offscreen, bullets, foes) in cases {
        let _clock = mock::install();
        mock::set_ms(0);
        let flush: fn(&[u8], PhysicalRect) = |_buf, _area| {};
        let mut app = App::builder(FramebufSurface::builder(pw, ph, flush).scale(scale).build())
            .config(resolution::app_config())
            .build();
        if use_offscreen {
            resolution::enable(&mut app);
        }
        let game = install(&mut app);
        game.set_mode(p0nic::sim::RunMode::Classic);
        game.select_weapon(WeaponId::Missile);
        game.start_run();
        game.set_autoplay(if bullets > 0 {
            Autoplay::Off
        } else {
            Autoplay::All
        });
        game.update(|g| {
            g.set_input_mode(InputMode::Touch);
            g.input.stick.active = true;
            g.input.stick.origin = [Fixed::from_int(90), Fixed::from_int(200)];
            g.input.stick.current = [Fixed::from_int(118), Fixed::from_int(188)];
            g.input.stick.axis = [Fixed::from_ratio(8, 10), Fixed::from_ratio(-3, 10)];
        });
        for _ in 0..10 {
            mock::advance_ms(16);
            app.tick();
        }
        if bullets > 0 || foes > 0 {
            game.update(|state| {
                state.sim.enemies.clear();
                state.sim.projectiles.clear();
                let (px, py) = (state.sim.player.x, state.sim.player.y);
                for i in 0..foes {
                    let gx = (i % 15) * 40 - 280;
                    let gz = (i / 15) * 40 - 160;
                    state.sim.enemies.push(foe(
                        920_000 + i as u32,
                        EnemyId::Hakimi,
                        px + Fixed::from_int(gx),
                        py + Fixed::from_int(gz),
                    ));
                }
                let styles = [
                    ProjStyle::Rice,
                    ProjStyle::Kunai,
                    ProjStyle::Star,
                    ProjStyle::BigOrb,
                    ProjStyle::Laser,
                ];
                for i in 0..bullets {
                    let a = Fixed::from_int(i * 137 % 360);
                    let (sn, cs) = (Fixed::sin_deg(a), Fixed::cos_deg(a));
                    let d = Fixed::from_int(40 + (i * 29) % 96);
                    let style = styles[(i as usize) % styles.len()];
                    state.sim.projectiles.push(Projectile {
                        x: px + cs * d,
                        y: py + sn * d,
                        vx: cs * Fixed::from_int(30),
                        vy: sn * Fixed::from_int(30),
                        radius: Fixed::from_int(if style == ProjStyle::BigOrb { 8 } else { 4 }),
                        damage: Fixed::from_int(5),
                        crit: false,
                        pierce_left: 0,
                        life: Fixed::from_int(10),
                        from_player: true,
                        weapon: None,
                        style,
                        explosion: Fixed::ZERO,
                        burn: Fixed::ZERO,
                        chill: Fixed::ZERO,
                        chain: 0,
                        last_hit: 0,
                        hit_count: 0,
                        len: Fixed::ZERO,
                        path: [(Fixed::ZERO, Fixed::ZERO); 8],
                        path_n: 0,
                        accel: Fixed::ZERO,
                        sway: Fixed::ZERO,
                        delay: Fixed::ZERO,
                        ast: p0nic::sim::AstFlags::EMPTY,
                        slot: 0,
                        recurse_depth: 0,
                        bounce_left: 0,
                        orbit_timer: Fixed::ZERO,
                        orbit_angle: Fixed::ZERO,
                    });
                }
            });
        }
        let mut times = [std::time::Duration::ZERO; 60];
        for dt in &mut times {
            mock::advance_ms(16);
            let start = std::time::Instant::now();
            app.tick();
            *dt = start.elapsed();
        }
        times.sort_unstable();
        let mean = times.iter().sum::<std::time::Duration>() / times.len() as u32;
        println!(
            "{label}: mean {mean:?}, p95 {:?} (fb {:.2} MB)",
            times[56],
            f64::from(pw) * f64::from(ph) * 4.0 / (1024.0 * 1024.0),
        );
    }
}

/// Compare fractional-DPI desktop laptops (Windows 150%), MacBook Pro 14"
/// fullscreen, and 4K@200% fullscreen before vs after integer `for_ui` snap.
#[test]
#[ignore = "perf probe"]
fn frame_cost_desktop_dpi_profiles() {
    use p0nic::surface::ScaledSurface;
    use p0nic::view::arena::resolution;

    let legacy: &[(&str, u16, u16, Fixed)] = &[
        (
            "old Win 1080p@150% (1920x1080@1.50x)",
            1920,
            1080,
            Fixed::from_ratio(3, 2),
        ),
        (
            "old MBP14 full (2217x1440@1.47x)",
            2217,
            1440,
            Fixed::from_ratio(2217, 1512),
        ),
        (
            "old 4K@200% full (2560x1440@1.33x)",
            2560,
            1440,
            Fixed::from_ratio(2560, 1920),
        ),
    ];
    for &(label, pw, ph, scale) in legacy {
        let _clock = mock::install();
        mock::set_ms(0);
        let flush: fn(&[u8], PhysicalRect) = |_buf, _area| {};
        let mut app = App::builder(FramebufSurface::builder(pw, ph, flush).scale(scale).build())
            .config(resolution::app_config())
            .build();
        resolution::enable(&mut app);
        let game = install(&mut app);
        game.set_mode(p0nic::sim::RunMode::Classic);
        game.select_weapon(WeaponId::Missile);
        game.start_run();
        game.set_autoplay(Autoplay::All);
        for _ in 0..10 {
            mock::advance_ms(16);
            app.tick();
        }
        let mut times = [std::time::Duration::ZERO; 40];
        for dt in &mut times {
            mock::advance_ms(16);
            let start = std::time::Instant::now();
            app.tick();
            *dt = start.elapsed();
        }
        times.sort_unstable();
        let mean = times.iter().sum::<std::time::Duration>() / times.len() as u32;
        println!("{label}: mean {mean:?}, p95 {:?}", times[37]);
    }

    // New `ScaledSurface::for_ui` integer-snapped + full nearest/2x flush cost!
    let modern: &[(&str, u16, u16, Fixed)] = &[
        (
            "new Win 1080p@150% (for_ui -> 1280x720@1x + flush)",
            1920,
            1080,
            Fixed::from_ratio(3, 2),
        ),
        (
            "new MBP14 full (for_ui -> 1512x982@1x + 2x flush)",
            3024,
            1964,
            Fixed::from_int(2),
        ),
        (
            "new 4K@200% full (for_ui -> 1920x1080@1x + 2x flush)",
            3840,
            2160,
            Fixed::from_int(2),
        ),
    ];
    for &(label, pw, ph, scale) in modern {
        let _clock = mock::install();
        mock::set_ms(0);
        let flush: fn(&[u8], PhysicalRect) = |_buf, _area| {};
        let inner = FramebufSurface::builder(pw, ph, flush).scale(scale).build();
        let surface = ScaledSurface::for_ui(inner, None);
        let mut app = App::builder(surface)
            .config(resolution::app_config())
            .build();
        resolution::enable(&mut app);
        let game = install(&mut app);
        game.set_mode(p0nic::sim::RunMode::Classic);
        game.select_weapon(WeaponId::Missile);
        game.start_run();
        game.set_autoplay(Autoplay::All);
        for _ in 0..10 {
            mock::advance_ms(16);
            app.tick();
        }
        let mut times = [std::time::Duration::ZERO; 40];
        for dt in &mut times {
            mock::advance_ms(16);
            let start = std::time::Instant::now();
            app.tick();
            *dt = start.elapsed();
        }
        times.sort_unstable();
        let mean = times.iter().sum::<std::time::Duration>() / times.len() as u32;
        println!("{label}: mean {mean:?}, p95 {:?}", times[37]);
    }
}
