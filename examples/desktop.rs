//! Desktop entry: SDL surface + the shared install() + run loop.
//!
//! Options (all optional):
//!   --auto              hand the run to the built-in bot
//!   --size <W>x<H>      window size in logical pixels (default 1280x720)
//!   --scale <N>         rasterize at 1/N of the window's physical resolution (default: the display's HiDPI factor)
//!   --logical <W>x<H>   lay the UI out against this logical size
//!   --no-vsync          do not block on the display refresh
//!   --fps <N>           cap the tick rate at N frames per second
//!
//! `--scale` shrinks the framebuffer the software rasterizer fills, which is
//! what the frame time follows; `--logical` only changes how compact the UI is.

use mirui::app::plugins::FrameRateCapPlugin;
use mirui::prelude::App;
use mirui::surface::sdl::SdlSurface;
use potato_bro::data::WeaponId;
use potato_bro::install_with_storage;
use potato_bro::model::Autoplay;
use potato_bro::save;
use potato_bro::surface::ScaledSurface;

const USAGE: &str =
    "usage: desktop [--auto] [--size WxH] [--scale N] [--logical WxH] [--no-vsync] [--fps N]";

struct Options {
    auto: bool,
    size: (u16, u16),
    scale: u16,
    logical: Option<(u16, u16)>,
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
    options
}

fn main() {
    let options = parse_options();
    let sdl =
        SdlSurface::new_with_vsync("potato-bro", options.size.0, options.size.1, options.vsync);
    let surface = ScaledSurface::new(sdl, options.scale, options.logical);
    let ((in_w, in_h), (out_w, out_h)) = surface.sizes();
    println!(
        "potato-bro: window {out_w}x{out_h} physical, rendering {in_w}x{in_h}, vsync {}, cap {:?}",
        options.vsync, options.fps
    );
    let mut app = App::new(surface);
    let game = install_with_storage(&mut app, save::open_storage());
    if let Some(fps) = options.fps {
        app.add_plugin(FrameRateCapPlugin::new(fps));
    }
    if options.auto {
        // The default starter cannot carry the bot past wave 3.
        game.select_weapon(WeaponId::Missile);
        game.start_run();
        game.set_autoplay(Autoplay::All);
    }
    app.run();
}
