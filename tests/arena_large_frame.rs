//! Regression: a large physical frame must not overflow the software
//! rasterizer's Q24.8 shoelace while painting the arena floor.
//!
//! The desktop app on a HiDPI display renders 1280×720 logical at 2× physical,
//! which used to panic in `mirui::render::backends::sw::quad_aa::shoelace_is_cw`
//! while `paint_ground` filled the floor. A 3840×2160 headless frame reaches the
//! same quad magnitudes at output scale 1, so it covers the defect class.

use mirui::core::time::mock;
use mirui::prelude::*;
use mirui::surface::framebuf::FramebufSurface;
use mirui::types::{Fixed, PhysicalRect};
use p0nic::data::WeaponId;
use p0nic::install;

#[test]
fn arena_paints_on_a_large_physical_frame() {
    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::headless(3840, 2160);
    let game = install(&mut app);
    game.select_weapon(WeaponId::Missile);
    game.start_run();
    for _ in 0..6 {
        mock::advance_ms(33);
        app.tick();
    }
    let frame = app
        .snapshot()
        .expect("snapshot the large frame")
        .expect("a rendered frame");
    assert!(frame.width() > 0 && frame.height() > 0);
}

/// The desktop crash itself: 1280×720 logical rendered at 2× physical, which is
/// what a Retina display produces.
#[test]
fn arena_paints_on_a_hidpi_frame() {
    let _clock = mock::install();
    mock::set_ms(0);
    let flush: fn(&[u8], PhysicalRect) = |_buf, _area| {};
    let mut app = App::new(
        FramebufSurface::builder(2560, 1440, flush)
            .scale(Fixed::from_int(2))
            .build(),
    );
    let game = install(&mut app);
    game.select_weapon(WeaponId::Missile);
    game.start_run();
    for _ in 0..6 {
        mock::advance_ms(33);
        app.tick();
    }
    let frame = app
        .snapshot()
        .expect("snapshot the hidpi frame")
        .expect("a rendered frame");
    assert!(frame.width() > 0 && frame.height() > 0);
}

/// The third-person floor is the path that still submits projected quads: at
/// 3840×2160 the slabs nearest the camera are thousands of pixels long, so this
/// covers the split-and-clip guards around the shoelace.
#[test]
fn third_person_paints_on_a_large_physical_frame() {
    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::headless(3840, 2160);
    let game = install(&mut app);
    game.select_weapon(WeaponId::Missile);
    game.start_run();
    game.toggle_camera();
    for _ in 0..10 {
        mock::advance_ms(33);
        app.tick();
    }
    let frame = app
        .snapshot()
        .expect("snapshot the large frame")
        .expect("a rendered frame");
    assert!(frame.width() > 0 && frame.height() > 0);
}

/// Past the 4K ceiling the floor falls back to a flat axis-aligned fill; this
/// keeps that fallback covered and guards the rasterizer's Q24.8 limits for the
/// HUD quads that still reach it at 5120×2880 physical.
#[test]
fn arena_paints_on_a_5k_frame() {
    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::headless(5120, 2880);
    let game = install(&mut app);
    game.select_weapon(WeaponId::Missile);
    game.start_run();
    for _ in 0..6 {
        mock::advance_ms(33);
        app.tick();
    }
    let frame = app
        .snapshot()
        .expect("snapshot the 5k frame")
        .expect("a rendered frame");
    assert!(frame.width() > 0 && frame.height() > 0);
}
