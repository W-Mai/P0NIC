// Desktop entry: SDL surface + the shared install() + App::run().
//
// `--res` / `--res-preset` pick the internal render resolution; the frame is
// upscaled to the window with nearest-neighbour sampling. `--scale` does the
// same thing as a divisor of the window size, and `--logical` only changes
// how compact the UI is.

use mirui::prelude::*;
use mirui::surface::sdl::SdlSurface;
use p0nic::data::WeaponId;
use p0nic::install_with_storage;
use p0nic::model::{Autoplay, CursorIntent};
use p0nic::save;
use p0nic::settings;
use p0nic::sim::RunMode;
use p0nic::surface::ScaledSurface;
use sdl2::mouse::{Cursor as SdlCursor, SystemCursor};

const USAGE: &str = "\
usage: desktop [options]

  --fullscreen          start in borderless desktop fullscreen (F11 or Alt+Enter toggles)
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
  --seed <CODE>         pin a custom run seed (XXXX-XXXX, 0x..., or ?seed= URL)

--res and --res-preset are mutually exclusive; both override --scale.";

const PRESETS: [(&str, u16); 4] = [
    ("1440p", 1440),
    ("1080p", 1080),
    ("720p", 720),
    ("540p", 540),
];

struct Options {
    auto: bool,
    fullscreen: bool,
    size: (u16, u16),
    scale: u16,
    logical: Option<(u16, u16)>,
    res: Option<(u16, u16)>,
    res_preset: Option<String>,
    vsync: bool,
    fps: Option<u32>,
    seed: Option<u64>,
}

fn parse_pair(text: &str) -> Option<(u16, u16)> {
    let (w, h) = text.split_once(['x', 'X'])?;
    Some((w.parse().ok()?, h.parse().ok()?))
}

fn parse_options() -> Options {
    let mut options = Options {
        auto: false,
        fullscreen: false,
        size: (1280, 720),
        scale: 0,
        logical: None,
        res: None,
        res_preset: None,
        vsync: true,
        fps: None,
        seed: None,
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
            "--fullscreen" => options.fullscreen = true,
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
            "--seed" => {
                let text = value("--seed");
                let parsed = p0nic::sim::seed::parse_seed_code(&text).unwrap_or_else(|| {
                    eprintln!("{USAGE}\ninvalid --seed {text}");
                    std::process::exit(2);
                });
                options.seed = Some(parsed);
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
    let mode = if options.fullscreen {
        WindowMode::FullscreenDesktop
    } else {
        WindowMode::Windowed
    };
    let explicit = options.res.is_some() || options.res_preset.is_some() || options.scale != 0;
    let use_scaled_wrapper = options.scale != 0 || options.logical.is_some();

    if let Some(fps) = options.fps {
        settings::lock_fps_cap(Some(fps));
    }

    if use_scaled_wrapper {
        let sdl = SdlSurface::builder()
            .title("p0nic")
            .size(options.size.0, options.size.1)
            .vsync(options.vsync)
            .window_mode(mode)
            .keep_screen_on(true)
            .present_filter(PresentFilter::Nearest)
            .build()
            .expect("create SDL surface");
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
        let surface = if explicit {
            ScaledSurface::new(sdl, divisor, options.logical)
        } else {
            ScaledSurface::for_ui(sdl, options.logical)
        };
        let surface = match internal_size(&options, window) {
            Some((width, height)) => surface.with_internal_size(width, height),
            None => surface,
        };
        let mut app = if explicit {
            App::new(surface)
        } else {
            App::builder(surface)
                .config(p0nic::view::arena::resolution::app_config())
                .build()
        };
        run_desktop(&mut app, &options, explicit);
        return;
    }

    let policy = if let Some((w, h)) = options.res {
        ScalePolicy::virtual_stretch(w.max(1), h.max(1))
    } else if let Some(preset) = options.res_preset.as_deref() {
        if preset == "native" {
            ScalePolicy::Native
        } else {
            let (w, h) = internal_size(&options, options.size).unwrap_or(options.size);
            ScalePolicy::virtual_stretch(w, h)
        }
    } else {
        ScalePolicy::Native
    };

    let sdl = SdlSurface::builder()
        .title("p0nic")
        .size(options.size.0, options.size.1)
        .vsync(options.vsync)
        .window_mode(mode)
        .keep_screen_on(true)
        .scale_policy(policy)
        .present_filter(PresentFilter::Nearest)
        .build()
        .expect("create SDL surface");

    let mut app = if explicit {
        App::new(sdl)
    } else {
        App::builder(sdl)
            .config(p0nic::view::arena::resolution::app_config())
            .build()
    };
    run_desktop(&mut app, &options, explicit);
}

#[derive(Default)]
struct SdlCursorCache {
    last: Option<CursorIntent>,
    arrow: Option<SdlCursor>,
    hand: Option<SdlCursor>,
    ibeam: Option<SdlCursor>,
    size_all: Option<SdlCursor>,
    crosshair: Option<SdlCursor>,
}

impl SdlCursorCache {
    fn apply(&mut self, intent: CursorIntent) {
        if self.last == Some(intent) {
            return;
        }
        let (slot, sys) = match intent {
            CursorIntent::Default => (&mut self.arrow, SystemCursor::Arrow),
            CursorIntent::Pointer | CursorIntent::Grab => (&mut self.hand, SystemCursor::Hand),
            CursorIntent::Text => (&mut self.ibeam, SystemCursor::IBeam),
            CursorIntent::Grabbing => (&mut self.size_all, SystemCursor::SizeAll),
            CursorIntent::Crosshair => (&mut self.crosshair, SystemCursor::Crosshair),
        };
        if slot.is_none() {
            *slot = SdlCursor::from_system(sys).ok();
        }
        if let Some(cursor) = slot.as_ref() {
            cursor.set();
        }
        self.last = Some(intent);
    }
}

#[system(order = Animation)]
fn apply_sdl_cursor(intent: res!(optional CursorIntent), cache: res!(mut SdlCursorCache)) {
    if let Some(&desired) = intent.as_deref() {
        cache.apply(desired);
    }
}

fn run_desktop<B: Surface, F: RendererFactory<B>>(
    app: &mut App<B, F>,
    options: &Options,
    explicit: bool,
) {
    if !explicit {
        p0nic::view::arena::resolution::enable(app);
    }
    let game = install_with_storage(app, save::open_storage());
    app.add_resource(SdlCursorCache::default());
    app.add_system(apply_sdl_cursor::system());
    if let Some(fps) = options.fps {
        app.set_max_fps(fps);
    } else {
        app.set_max_fps(u32::from(settings::fps_cap()));
    }
    if let Some(seed) = options.seed {
        game.pin_custom_seed(seed);
    }
    if options.auto {
        // The default starter cannot carry the bot past wave 3.
        game.set_mode(RunMode::Classic);
        game.select_weapon(WeaponId::Missile);
        game.start_run();
        game.set_autoplay(Autoplay::All);
    } else {
        game.enter_splash();
    }
    app.run();
}
