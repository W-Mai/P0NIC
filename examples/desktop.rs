//! Desktop entry: SDL surface + the shared install() + run loop.
//! `--auto` hands the run to the built-in bot.

use mirui::prelude::App;
use mirui::surface::sdl::SdlSurface;
use potato_bro::data::WeaponId;
use potato_bro::install_with_storage;
use potato_bro::model::Autoplay;
use potato_bro::save;

fn main() {
    let mut app = App::new(SdlSurface::new("potato-bro", 1280, 720));
    let game = install_with_storage(&mut app, save::open_storage());
    if std::env::args().any(|arg| arg == "--auto") {
        // The default starter cannot carry the bot past wave 3.
        game.select_weapon(WeaponId::Missile);
        game.start_run();
        game.set_autoplay(Autoplay::All);
    }
    app.run();
}
