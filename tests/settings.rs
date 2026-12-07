//! The settings bridge: a saved change reaches the runtime sinks, and the
//! scaled surface takes a new render resolution while it is passthrough.

use mirui::core::model::ModelHandle;
use mirui::prelude::*;
use mirui::surface::framebuf::FramebufSurface;
use mirui::types::PhysicalRect;
use potato_bro::install;
use potato_bro::settings;
use potato_bro::settings::RenderChoice;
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
    handle.request(RenderChoice::Height(180));
    assert_eq!(handle.requested(), Some(RenderChoice::Height(180)));
    surface.flush(PhysicalRect::EMPTY).expect("flush");
    assert_eq!(
        surface.sizes().0,
        (320, 180),
        "the width follows the aspect"
    );
    assert_eq!(handle.requested(), None, "the request was consumed");
}

/// A share of the window is a fraction of its pixels, so the internal size
/// moves with the window and never asks for more than it has.
#[test]
fn a_share_of_the_window_renders_a_fraction_of_its_pixels() {
    let mut surface = ScaledSurface::new(headless_surface(640, 360), 1, None);
    let handle = surface.resolution_handle();
    let apply = |surface: &mut ScaledSurface<_>, choice| {
        handle.request(choice);
        surface.flush(PhysicalRect::EMPTY).expect("flush");
        surface.sizes()
    };
    assert_eq!(
        apply(&mut surface, RenderChoice::Scale(50)),
        ((320, 180), (640, 360))
    );
    assert_eq!(
        apply(&mut surface, RenderChoice::Scale(75)),
        ((480, 270), (640, 360))
    );
    assert_eq!(
        apply(&mut surface, RenderChoice::Scale(100)),
        ((640, 360), (640, 360))
    );
    assert!(surface.is_passthrough(), "the whole window is passthrough");
    assert_eq!(
        apply(&mut surface, RenderChoice::Window),
        ((640, 360), (640, 360)),
        "the window follows the host's own default"
    );
    // A share below the floor still renders at the floor, never at nothing.
    assert_eq!(
        apply(&mut surface, RenderChoice::Scale(1)),
        ((64, 36), (640, 360))
    );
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
    assert_eq!(settings::render_choice(), RenderChoice::Height(360));

    save.update(|s| {
        s.set_music(200);
        s.set_render_res(5);
    });
    settings::apply(&game);
    assert_eq!(settings::levels().0, 100, "a level past 100 clamps");
    assert_eq!(settings::render_choice(), RenderChoice::Scale(50));

    save.update(|s| s.set_render_res(9));
    settings::apply(&game);
    assert_eq!(settings::render_res(), 5, "an unknown resolution clamps");
}

#[test]
fn a_resolution_sink_receives_the_saved_choice() {
    let handle = ResolutionHandle::default();
    settings::set_resolution_sink(handle.clone());
    settings::apply_values(80, 80, true, 0, 2);
    assert_eq!(handle.requested(), Some(RenderChoice::Height(540)));
    settings::apply_values(80, 80, true, 0, 5);
    assert_eq!(handle.requested(), Some(RenderChoice::Scale(50)));
    settings::apply_values(80, 80, true, 0, 0);
    assert_eq!(handle.requested(), Some(RenderChoice::Window));
}

#[test]
fn the_overlay_signal_opens_and_closes() {
    settings_ui().update(|state| state.open = true);
    assert!(settings_ui().get().open);
    settings_ui().update(|state| state.open = false);
    assert!(!settings_ui().get().open);
}
