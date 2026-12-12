// Desktop entry: SDL surface + the shared install() + run loop.
//
// `--res` / `--res-preset` pick the internal render resolution; the frame is
// upscaled to the window with nearest-neighbour sampling. `--scale` does the
// same thing as a divisor of the window size, and `--logical` only changes
// how compact the UI is.

use std::time::{Duration, Instant};

use mirui::core::model::ModelHandle;
use mirui::prelude::{App, RendererFactory};
use mirui::surface::Surface;
use mirui::surface::sdl::SdlSurface;
use p0nic::data::WeaponId;
use p0nic::install_with_storage;
use p0nic::model::{Autoplay, GameHandle};
use p0nic::save;
use p0nic::settings;
use p0nic::sim::RunMode;
use p0nic::surface::ScaledSurface;

const USAGE: &str = "\
usage: desktop [options]

  --auto                hand the run to the built-in bot
  --size <W>x<H>        window size in logical pixels (default 1280x720)
  --res <W>x<H>         internal render resolution, upscaled to the window
                        (e.g. 960x540); keep the window's aspect or it stretches
  --res-preset <name>   internal render resolution by name: native (the
                        window's physical size), 1440p, 1080p, 720p, 540p;
                        the width follows the window's aspect
  --scale <N>           rasterize at 1/N of the window's physical resolution
                        (default: the display's HiDPI factor)
  --logical <W>x<H>     lay the UI out against this logical size
  --no-vsync            do not block on the display refresh
  --fps <N>             cap the tick rate at N frames per second, overriding
                        the saved setting for this run

--res and --res-preset are mutually exclusive; both override --scale.";

const PRESETS: [(&str, u16); 4] = [
    ("1440p", 1440),
    ("1080p", 1080),
    ("720p", 720),
    ("540p", 540),
];

struct Options {
    auto: bool,
    size: (u16, u16),
    scale: u16,
    logical: Option<(u16, u16)>,
    res: Option<(u16, u16)>,
    res_preset: Option<String>,
    vsync: bool,
    fps: Option<u32>,
}

fn parse_pair(text: &str) -> Option<(u16, u16)> {
    let (w, h) = text.split_once(['x', 'X'])?;
    Some((w.parse().ok()?, h.parse().ok()?))
}

fn parse_options() -> Options {
    let mut options = Options {
        auto: false,
        size: (1280, 720),
        scale: 0,
        logical: None,
        res: None,
        res_preset: None,
        vsync: true,
        fps: None,
    };
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let (name, inline) = match arg.split_once('=') {
            Some((name, value)) => (name.to_string(), Some(value.to_string())),
            None => (arg.clone(), None),
        };
        let mut value = |what: &str| {
            inline.clone().or_else(|| args.next()).unwrap_or_else(|| {
                eprintln!("{USAGE}\nmissing value for {what}");
                std::process::exit(2);
            })
        };
        match name.as_str() {
            "--auto" => options.auto = true,
            "--no-vsync" => options.vsync = false,
            "--size" => {
                let text = value("--size");
                options.size = parse_pair(&text).unwrap_or_else(|| {
                    eprintln!("{USAGE}\nbad --size {text}");
                    std::process::exit(2);
                });
            }
            "--logical" => {
                let text = value("--logical");
                options.logical = Some(parse_pair(&text).unwrap_or_else(|| {
                    eprintln!("{USAGE}\nbad --logical {text}");
                    std::process::exit(2);
                }));
            }
            "--res" => {
                let text = value("--res");
                options.res = Some(parse_pair(&text).unwrap_or_else(|| {
                    eprintln!("{USAGE}\nbad --res {text}");
                    std::process::exit(2);
                }));
            }
            "--res-preset" => {
                let text = value("--res-preset");
                if text != "native" && !PRESETS.iter().any(|(name, _)| *name == text) {
                    eprintln!("{USAGE}\nunknown --res-preset {text}");
                    std::process::exit(2);
                }
                options.res_preset = Some(text);
            }
            "--scale" => {
                let text = value("--scale");
                options.scale = text
                    .parse::<u16>()
                    .ok()
                    .filter(|n| *n >= 1)
                    .unwrap_or_else(|| {
                        eprintln!("{USAGE}\n--scale takes a whole number >= 1, got {text}");
                        std::process::exit(2);
                    });
            }
            "--fps" => {
                let text = value("--fps");
                options.fps = Some(text.parse::<u32>().ok().filter(|n| *n >= 1).unwrap_or_else(
                    || {
                        eprintln!("{USAGE}\n--fps takes a whole number >= 1, got {text}");
                        std::process::exit(2);
                    },
                ));
            }
            other => {
                eprintln!("{USAGE}\nunknown option {other}");
                std::process::exit(2);
            }
        }
    }
    if options.res.is_some() && options.res_preset.is_some() {
        eprintln!("{USAGE}\n--res and --res-preset cannot be combined");
        std::process::exit(2);
    }
    options
}

/// The internal framebuffer size, or `None` for the window's own resolution.
fn internal_size(options: &Options, window: (u16, u16)) -> Option<(u16, u16)> {
    if let Some(size) = options.res {
        return Some((size.0.max(1), size.1.max(1)));
    }
    let preset = options.res_preset.as_deref()?;
    if preset == "native" {
        return None;
    }
    let height = PRESETS
        .iter()
        .find(|(name, _)| *name == preset)
        .map(|(_, height)| *height)?;
    // Keep the window's aspect so the upscaled frame is not stretched, and
    // never ask for more pixels than the window has.
    let height = height.min(window.1).max(1);
    let width = (u32::from(height) * u32::from(window.0) / u32::from(window.1.max(1))).max(1);
    Some((u16::try_from(width).unwrap_or(u16::MAX), height))
}

fn main() {
    let options = parse_options();
    let sdl = SdlSurface::new_with_vsync("p0nic", options.size.0, options.size.1, options.vsync);
    let (window_width, window_height) = sdl.physical_size();
    let window = (
        u16::try_from(window_width).unwrap_or(u16::MAX),
        u16::try_from(window_height).unwrap_or(u16::MAX),
    );
    let divisor = if options.res_preset.as_deref() == Some("native") {
        1
    } else {
        options.scale
    };
    let surface = ScaledSurface::new(sdl, divisor, options.logical);
    // Explicit CLI sizing wins over the saved render resolution.
    let explicit = options.res.is_some() || options.res_preset.is_some() || options.scale != 0;
    let surface = match internal_size(&options, window) {
        Some((width, height)) => surface.with_internal_size(width, height),
        None => surface,
    };
    let resolution = surface.resolution_handle();
    let ((in_w, in_h), (out_w, out_h)) = surface.sizes();
    let (upscale_x, upscale_y) = surface.upscale();
    println!(
        "p0nic: window {out_w}x{out_h} physical, rendering {in_w}x{in_h} (x{:.2} by x{:.2} upscale{}), vsync {}, fps cap {:?}",
        upscale_x.to_f32(),
        upscale_y.to_f32(),
        if surface.is_passthrough() {
            ", direct"
        } else {
            ""
        },
        options.vsync,
        options.fps
    );
    let mut app = App::new(surface);
    if !explicit {
        // Registered before install, so the restored save reaches the surface.
        settings::set_resolution_sink(resolution);
    }
    let game = install_with_storage(&mut app, save::open_storage());
    if options.auto {
        // The default starter cannot carry the bot past wave 3.
        game.set_mode(RunMode::Classic);
        game.select_weapon(WeaponId::Missile);
        game.start_run();
        game.set_autoplay(Autoplay::All);
    } else {
        game.enter_splash();
    }
    run_loop(&mut app, &game, options.fps);
}

/// The frame loop. `FrameRateCapPlugin` cannot change its target at runtime, so
/// the host paces itself from the live cap; vsync still blocks inside the
/// surface, so the cap only ever lowers the rate.
fn run_loop<B: Surface, F: RendererFactory<B>>(
    app: &mut App<B, F>,
    game: &GameHandle,
    cli_fps: Option<u32>,
) {
    let mut next = Instant::now();
    loop {
        let cap = cli_fps.unwrap_or_else(|| u32::from(settings::fps_cap()));
        if app.step() {
            return;
        }
        if game.quit_requested() {
            let save = game.read(|state| state.save.clone());
            let _ = app.persistence().save(&save);
            return;
        }
        if cap == 0 {
            next = Instant::now();
            continue;
        }
        next += Duration::from_nanos(1_000_000_000 / u64::from(cap));
        let now = Instant::now();
        if next > now {
            std::thread::sleep(next - now);
        } else {
            next = now;
        }
    }
}
