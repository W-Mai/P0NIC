//! Frame-cost probe (ignored by default): prints the average tick time so
//! floor and material changes can be judged against the frame budget.

use mirui::core::time::mock;
use mirui::prelude::*;
use mirui::surface::framebuf::FramebufSurface;
use mirui::types::{Fixed, PhysicalRect};
use potato_bro::data::WeaponId;
use potato_bro::install;
use potato_bro::model::Autoplay;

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
