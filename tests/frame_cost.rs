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
    let mut app = App::new(FramebufSurface::with_scale(
        1280 * scale,
        720 * scale,
        Fixed::from_int(i32::from(scale)),
        flush,
    ));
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

/// Seed the same crowd for the density and fusion budget probes.
fn measure_danmaku(scale: u16, bullets: i32, foes: i32, third_person: bool) -> std::time::Duration {
    let _clock = mock::install();
    mock::set_ms(0);
    let flush: fn(&[u8], PhysicalRect) = |_buf, _area| {};
    let mut app = App::new(FramebufSurface::with_scale(
        1280 * scale,
        720 * scale,
        Fixed::from_int(i32::from(scale)),
        flush,
    ));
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
            state.sim.enemies.push(Enemy {
                uid: 910_000 + i as u32,
                kind: EnemyId::Hakimi,
                x: px + Fixed::from_int(gx),
                y: py + Fixed::from_int(gz),
                vx: Fixed::ZERO,
                vy: Fixed::ZERO,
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
            });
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
            let d = Fixed::from_int(40 + (i * 29) % 160);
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
    let mut ticks = [std::time::Duration::ZERO; 30];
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
    println!("first: {first:?}, p95: {:?}", ticks[28]);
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
