//! Input direction must match the screen. The arena camera renders larger sim
//! `y` toward the top of the viewport, so holding Up has to increase `y`.
//! Regression: Up/Down used to be mapped the other way round, which moved the
//! player down when Up was held.

use mirui::core::model::ModelHandle;
use mirui::core::time::mock;
use mirui::prelude::*;
use mirui::types::Fixed;
use potato_bro::data::WeaponId;
use potato_bro::input::MoveControl;
use potato_bro::install;
use potato_bro::model::Autoplay;
use potato_bro::view::arena::camera::project;
use potato_bro::view::arena::stage::facing_yaw;

#[test]
fn holding_up_moves_the_player_toward_the_top_of_the_screen() {
    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::headless(1280, 720);
    let game = install(&mut app);
    game.select_weapon(WeaponId::Missile);
    game.start_run();
    game.set_autoplay(Autoplay::Off);
    for _ in 0..8 {
        mock::advance_ms(33);
        app.tick();
    }

    // The view: a larger sim y projects higher on screen (smaller widget y).
    let (cam, view, x0, y0) = game.read(|g| {
        (
            g.fx.camera(),
            g.fx.view_rect,
            g.sim.player.x,
            g.sim.player.y,
        )
    });
    let here = project(cam, view, [x0, Fixed::ZERO, y0]).expect("player projects");
    let above = project(cam, view, [x0, Fixed::ZERO, y0 + Fixed::from_int(48)])
        .expect("nearby point projects");
    assert!(
        above.y < here.y,
        "larger sim y must render higher: here {here:?}, above {above:?}"
    );

    // The input: holding Up moves the player that way.
    game.update(|g| g.input.set_move(MoveControl::Up, true));
    for _ in 0..12 {
        game.update(|g| g.sim.player.hp = g.sim.player.max_hp);
        mock::advance_ms(33);
        app.tick();
    }
    let y1 = game.read(|g| g.sim.player.y);
    assert!(
        y1 > y0,
        "Up must move the player up the screen: {y0} -> {y1}"
    );
}

#[test]
fn facing_yaw_turns_the_face_along_the_movement_direction() {
    let tol = Fixed::from_ratio(1, 32);
    for deg in [-180, -135, -90, -45, 0, 45, 90, 135, 180] {
        let f = Fixed::from_int(deg) * Fixed::PI / Fixed::from_int(180);
        let yaw = facing_yaw(f) * Fixed::PI / Fixed::from_int(180);
        // The stage maps a model's face to world (-sin yaw, -cos yaw).
        let face = (-Fixed::sin_rad(yaw), -Fixed::cos_rad(yaw));
        let want = (Fixed::cos_rad(f), Fixed::sin_rad(f));
        assert!(
            (face.0 - want.0).abs() <= tol && (face.1 - want.1).abs() <= tol,
            "facing {deg}: face {face:?} but movement is {want:?}"
        );
    }
}
