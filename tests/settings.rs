//! The settings bridge: a saved change reaches the runtime sinks, and the
//! scaled surface takes a new internal resolution while it is passthrough.

use mirui::core::model::ModelHandle;
use mirui::prelude::*;
use mirui::surface::framebuf::FramebufSurface;
use mirui::types::PhysicalRect;
use potato_bro::install;
use potato_bro::settings;
use potato_bro::surface::{ResolutionHandle, ScaledSurface};
use potato_bro::ui::settings::settings_ui;

fn headless_surface(width: u16, height: u16) -> FramebufSurface<fn(&[u8], PhysicalRect)> {
    fn noop(_buf: &[u8], _area: PhysicalRect) {}
    FramebufSurface::new(width, height, noop)
}

#[test]
fn a_passthrough_surface_takes_a_runtime_resolution_and_gives_it_back() {
    let mut surface = ScaledSurface::new(headless_surface(640, 360), 1, None);
    assert!(surface.is_passthrough(), "divisor 1 starts passthrough");

    surface.set_internal_size(320, 180);
    assert_eq!(surface.sizes(), ((320, 180), (640, 360)));
    assert!(
        !surface.is_passthrough(),
        "a smaller buffer stops passthrough"
    );

    surface.set_internal_size(0, 0);
    assert_eq!(surface.sizes(), ((640, 360), (640, 360)));
    assert!(surface.is_passthrough(), "following the window again");
}

#[test]
fn a_handle_request_reaches_the_surface_on_the_next_flush() {
    let mut surface = ScaledSurface::new(headless_surface(640, 360), 1, None);
    let handle = surface.resolution_handle();
    handle.request_height(180);
    assert_eq!(handle.requested(), Some(180));
    surface.flush(PhysicalRect::EMPTY).expect("flush");
    assert_eq!(
        surface.sizes().0,
        (320, 180),
        "the width follows the aspect"
    );
    assert_eq!(handle.requested(), None, "the request was consumed");
}

#[test]
fn apply_pushes_the_saved_values_into_the_runtime() {
    let mut app = App::headless(400, 225);
    let game = install(&mut app);
    let save = game.read(|state| state.save.clone());

    save.update(|s| {
        s.set_music(35);
        s.set_sfx(60);
        s.set_shake(false);
        s.set_fps_cap(120);
        s.set_render_res(3);
    });
    settings::apply(&game);
    assert_eq!(settings::levels(), (35, 60));
    assert!(!settings::shake());
    assert_eq!(settings::fps_cap(), 120);
    assert_eq!(settings::render_res(), 3);
    assert_eq!(settings::render_height(), 360);

    save.update(|s| {
        s.set_music(200);
        s.set_render_res(9);
    });
    settings::apply(&game);
    assert_eq!(settings::levels().0, 100, "a level past 100 clamps");
    assert_eq!(settings::render_res(), 3, "an unknown resolution clamps");
}

#[test]
fn a_resolution_sink_receives_the_saved_height() {
    let handle = ResolutionHandle::default();
    settings::set_resolution_sink(handle.clone());
    settings::apply_values(80, 80, true, 0, 2);
    assert_eq!(handle.requested(), Some(540));
    settings::apply_values(80, 80, true, 0, 0);
    assert_eq!(handle.requested(), Some(0), "auto follows the window");
}

#[test]
fn the_overlay_signal_opens_and_closes() {
    settings_ui().update(|state| state.open = true);
    assert!(settings_ui().get().open);
    settings_ui().update(|state| state.open = false);
    assert!(!settings_ui().get().open);
}
