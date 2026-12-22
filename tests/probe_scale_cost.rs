//! Perf probe (ignored by default): frame cost per screen and per render
//! resolution, including the `ScaledSurface` internal-resolution path.
//!
//! `cargo test --release --test probe_scale_cost -- --ignored --nocapture`

use std::time::Duration;

use mirui::core::time::mock;
use mirui::prelude::*;
use mirui::surface::framebuf::FramebufSurface;
use mirui::types::{Fixed, PhysicalRect};
use p0nic::data::WeaponId;
use p0nic::install;
use p0nic::model::Autoplay;
use p0nic::surface::ScaledSurface;

type Flush = fn(&[u8], PhysicalRect);
const FLUSH: Flush = |_buf, _area| {};

fn measure<B: Surface, F: RendererFactory<B>>(
    mut app: App<B, F>,
    arena: bool,
    animate: bool,
) -> Duration {
    let _clock = mock::install();
    mock::set_ms(0);
    let game = install(&mut app);
    if arena {
        game.select_weapon(WeaponId::Missile);
        game.start_run();
        game.set_autoplay(Autoplay::All);
    }
    for _ in 0..10 {
        mock::advance_ms(16);
        app.tick();
    }
    let start = std::time::Instant::now();
    for _ in 0..30 {
        if animate {
            mock::advance_ms(16);
        }
        app.tick();
    }
    start.elapsed() / 30
}

fn row(label: &str, arena: bool, cost: Duration) {
    println!(
        "{label:<52} {:<12} {:>9.3} ms  {:>6.1} fps",
        if arena { "arena" } else { "title" },
        cost.as_secs_f64() * 1000.0,
        1000.0 / (cost.as_secs_f64() * 1000.0)
    );
}

#[test]
#[ignore = "perf probe"]
fn probe_frame_cost_matrix() {
    for (label, phys, scale) in [
        (
            "1280x720 phys, 1280x720 logical (1x)",
            (1280u16, 720u16),
            Fixed::ONE,
        ),
        (
            "2560x1440 phys, 1280x720 logical (2x)",
            (2560, 1440),
            Fixed::from_int(2),
        ),
        (
            "2560x1440 phys, 640x360 logical (4x)",
            (2560, 1440),
            Fixed::from_int(4),
        ),
    ] {
        for arena in [false, true] {
            let app = App::new(
                FramebufSurface::builder(phys.0, phys.1, FLUSH)
                    .scale(scale)
                    .build(),
            );
            row(label, arena, measure(app, arena, true));
        }
        let app = App::new(
            FramebufSurface::builder(phys.0, phys.1, FLUSH)
                .scale(scale)
                .build(),
        );
        row(label, false, measure(app, false, false));
    }
    for (label, divisor, logical) in [
        (
            "scaled /2 -> 1280x720 internal, 1280x720 logical",
            2u16,
            None,
        ),
        ("scaled /3 -> 854x480 internal, 1280x720 logical", 3, None),
        ("scaled /4 -> 640x360 internal, 1280x720 logical", 4, None),
        (
            "scaled /2 -> 1280x720 internal, 960x540 logical",
            2,
            Some((960u16, 540u16)),
        ),
        (
            "scaled /1 -> 2560x1440 internal, 960x540 logical",
            1,
            Some((960, 540)),
        ),
    ] {
        for arena in [false, true] {
            let inner = FramebufSurface::builder(2560, 1440, FLUSH)
                .scale(Fixed::from_int(2))
                .build();
            let app = App::new(ScaledSurface::new(inner, divisor, logical));
            row(label, arena, measure(app, arena, true));
        }
    }
}
