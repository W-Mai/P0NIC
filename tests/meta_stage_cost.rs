//! Frame cost of a collection page with a model on every card, at the size
//! the desktop layout uses. Run it against each stage structure to compare
//! them: `cargo test --release --test meta_stage_cost -- --nocapture`.

use std::time::Instant;

use mirui::core::model::ModelHandle;
use mirui::core::time::mock;
use mirui::prelude::*;
use mirui::surface::framebuf::FramebufSurface;
use mirui::types::{Fixed, PhysicalRect};
use potato_bro::data::ItemId;
use potato_bro::install;
use potato_bro::sim::MetaState;
use potato_bro::ui::codex::meta_ui;

fn flush(_: &[u8], _area: PhysicalRect) {}

#[test]
fn a_codex_page_costs_a_known_frame() {
    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::new(FramebufSurface::with_scale(
        1280,
        720,
        Fixed::ONE,
        flush as fn(&[u8], PhysicalRect),
    ));
    let game = install(&mut app);
    let mut meta = MetaState::default();
    for id in ItemId::ALL {
        meta.record_item(id, 1);
    }
    game.update(|state| state.set_meta(meta));
    meta_ui().update(|state| {
        state.show(false);
        state.tab = 0;
    });
    for _ in 0..40 {
        mock::advance_ms(50);
        app.tick();
    }
    let frames = 200;
    let start = Instant::now();
    for _ in 0..frames {
        mock::advance_ms(50);
        app.tick();
    }
    let ms = start.elapsed().as_secs_f64() * 1000.0 / f64::from(frames);
    println!("codex items page, 1280x720: {ms:.3} ms/frame");
    assert!(ms > 0.0);
}
