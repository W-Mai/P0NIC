//! The results portrait watches the pointer: its hero turns its front toward
//! the mouse and never shows its back.

use mirui::anim::ease;
use mirui::core::time::mock;
use mirui::input::event::sim::{SimAction, SimTimeline, sim_timeline_system};
use mirui::prelude::App;
use mirui::types::{Fixed, Point};
use p0nic::data::WeaponId;
use p0nic::install;
use p0nic::model::{Autoplay, GameHandle};
use p0nic::view::arena::stage::portrait_facing;

fn degrees(angle: Fixed) -> i32 {
    (angle * Fixed::from_int(180) / Fixed::PI).to_int()
}

/// A finished run on the results screen, with the pointer parked at
/// `(to_x, to_y)` and the turn left to settle.
fn settled_facing(to_x: i32, to_y: i32) -> i32 {
    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::headless(1280, 720);
    let game: GameHandle = install(&mut app);
    game.select_weapon(WeaponId::Missile);
    game.set_mode(p0nic::sim::RunMode::Classic);
    game.confirm();
    game.confirm();
    game.confirm();
    game.set_autoplay(Autoplay::Move);
    game.abandon();
    app.add_system(sim_timeline_system::system());
    app.add_resource(SimTimeline::new(vec![
        SimAction::move_to(
            Point::new(Fixed::from_int(640), Fixed::from_int(690)),
            Point::new(Fixed::from_int(to_x), Fixed::from_int(to_y)),
            200,
            ease::ease_out_quad,
        ),
        SimAction::wait(5000),
    ]));
    for _ in 0..40 {
        mock::advance_ms(33);
        app.tick();
    }
    degrees(portrait_facing())
}

#[test]
fn the_hero_turns_its_front_toward_the_pointer() {
    // The portrait plate sits left of centre, so "right" is the far edge of
    // the screen and "left" is the screen's left edge. Facing is negative in
    // front of the hero: zero is screen right, -90 is square to the camera.
    let right = settled_facing(1200, 330);
    let left = settled_facing(20, 330);
    let front = settled_facing(368, 700);
    assert!(right > -30 && right < 0, "pointer right: {right} degrees");
    assert!(left < -150, "pointer left: {left} degrees");
    assert!((front + 90).abs() <= 3, "pointer in front: {front} degrees");
}
