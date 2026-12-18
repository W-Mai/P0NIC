//! p0nic. A single `install()` drives the desktop SDL, the wasm canvas and
//! the headless test entries; every host supplies its own surface and storage.

pub mod audio;
pub mod data;
pub mod gamepad;
pub mod i18n;
pub mod input;
pub mod materials;
pub mod model;
pub mod save;
pub mod settings;
pub mod sim;
pub mod surface;
pub mod systems;
pub mod theme;
pub mod touch;
pub mod ui;
pub mod view;

#[cfg(all(feature = "mobile", any(target_os = "android", target_os = "ios")))]
pub mod mobile;
#[cfg(target_arch = "wasm32")]
pub mod web;

/// Whether the active host is a touch-first mobile form factor (native
/// Android / iOS, or a coarse-pointer mobile browser).
pub(crate) fn is_mobile_host() -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        web::touch_host()
    }
    #[cfg(any(target_os = "android", target_os = "ios"))]
    {
        true
    }
    #[cfg(not(any(target_arch = "wasm32", target_os = "android", target_os = "ios")))]
    {
        false
    }
}

/// Whether a mobile host is currently throttling the internal world render
/// budget due to sustained frame pressure.
pub(crate) fn is_reduced_mobile_budget() -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        web::reduced()
    }
    #[cfg(all(feature = "mobile", any(target_os = "android", target_os = "ios")))]
    {
        mobile::reduced()
    }
    #[cfg(not(any(
        target_arch = "wasm32",
        all(feature = "mobile", any(target_os = "android", target_os = "ios"))
    )))]
    {
        false
    }
}

use mirui::app::plugins::StdInstantClockPlugin;
use mirui::core::cache::MaxSize;
use mirui::core::i18n::{I18n, Locale};
use mirui::core::storage::StorageHandle;
use mirui::input::event::input::Key;
use mirui::input::event::lifecycle::{HostFocusChanged, HostVisibilityChanged};
use mirui::prelude::*;
use mirui::render::font::{Font, FontManager, FontToken};
use mirui_sprite_stack::SpriteStackPlugin;

use crate::model::{Game, GameHandle};

use std::sync::OnceLock;

const UI_FONT_Z: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/play_ui.mirx.z"));
const PATCH_FONT_Z: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/play_ui_patch.mirx.z"));

fn inflate_static(
    slot: &'static OnceLock<&'static [u8]>,
    compressed: &[u8],
    label: &str,
) -> &'static [u8] {
    slot.get_or_init(|| {
        let raw = miniz_oxide::inflate::decompress_to_vec_zlib(compressed)
            .unwrap_or_else(|e| panic!("inflate {label}: {e:?}"));
        Box::leak(raw.into_boxed_slice())
    })
}

fn ui_font_bytes() -> &'static [u8] {
    static CACHE: OnceLock<&'static [u8]> = OnceLock::new();
    inflate_static(&CACHE, UI_FONT_Z, "UI font atlas")
}

fn patch_font_bytes() -> &'static [u8] {
    static CACHE: OnceLock<&'static [u8]> = OnceLock::new();
    inflate_static(&CACHE, PATCH_FONT_Z, "patch font atlas")
}

/// Install without persistence (tests, snapshots).
pub fn install<B: Surface, F: RendererFactory<B>>(app: &mut App<B, F>) -> GameHandle {
    install_with_storage(app, None)
}

/// Install the whole app: theme, fonts, i18n, plugins, models, step system, key
/// and lifecycle events, custom views and the screen tree. Returns the model
/// handle so entries and tests can drive it.
pub fn install_with_storage<B: Surface, F: RendererFactory<B>>(
    app: &mut App<B, F>,
    storage: Option<StorageHandle>,
) -> GameHandle {
    let (vp_w, vp_h) = app.viewport().logical_size();
    ui::widgets::publish_viewport_size(vp_w, vp_h);

    app.with_theme(theme::arena());
    app.with_default_systems();

    // Ark Pixel 12px (Han + ASCII) primary; the patch face backs the glyphs it lacks.
    let limits = &mirx::reader::PayloadLimits::HOST;
    let ui_font =
        Font::from_mirx("ArkPixel", 12, ui_font_bytes(), limits).expect("decode UI atlas");
    let patch = Font::from_mirx("ArkPixelPatch", 12, patch_font_bytes(), limits)
        .expect("decode patch atlas");
    let fonts = FontManager::new(MaxSize::Unbound, ui_font.clone())
        .with_static(FontToken::Default, ui_font)
        .with_static(FontToken::FALLBACK, patch);
    app.set_fonts(fonts);

    app.add_plugin(StdInstantClockPlugin);
    app.add_plugin(SpriteStackPlugin);

    let i18n = I18n::new(Locale::ZhCn);
    let locale = i18n.locale_signal();
    app.add_resource(i18n);

    // Persistence and the save model come before the game model.
    let (storage, runs) = save::run::split(storage);
    let save = save::install(app, storage);
    let mut state = Game::new(locale, save);
    state.attach_checkpoints(runs);
    let game = app.add_model(state).finish();
    audio::install_with_game(app, &game);

    view::arena::install(app, &game);
    view::menu::install(app, &game);
    app.with_widget(ui::surface::paint_surface::view());
    app.with_widget(ui::results::paint_results_cell::view());
    app.with_widget(ui::surface::paint_pixel_progress_bar::view());
    app.with_widget(ui::surface::paint_backdrop::view());
    app.with_widget(ui::live::paint_pulse::view());
    app.with_widget(ui::live::paint_glint::view());
    app.with_widget(ui::aftermath::paint_curtain::view());
    app.with_widget(ui::splash::paint_splash_stage::view());
    app.with_widget(ui::title::paint_title_scrim::view());
    app.with_widget(ui::title::paint_panic_mark::view());
    app.with_widget(ui::title::paint_logo_glyph::view());
    app.with_widget(ui::touch_hud::paint_virtual_joystick::view());
    app.with_widget(ui::minimap::paint_minimap::view());
    app.with_widget(ui::widgets::paint_tech_icon::view());

    // Aim and hover must see the pointer from this input frame.
    app.add_system(systems::track_pointer::system(game.clone()));
    app.add_system(systems::step_game::system(game.clone()));
    app.add_system(ui::title::sync_title_hover::system(game.clone()));
    app.add_system(ui::shop::sync_shop_hover::system(game.clone()));
    app.on_event(Key::EVENT, input::key::callback(game.clone()));
    app.on_event(
        HostFocusChanged::EVENT,
        input::focus::callback(game.clone()),
    );
    app.on_event(
        HostVisibilityChanged::EVENT,
        input::visibility::callback(game.clone()),
    );

    // Keep the root edge-to-edge so the 3D arena and backdrops fill behind phone
    // cutouts and gesture bars; every UI screen applies `ui::safe_area::current()`
    // explicitly once on Android, iOS, and Web/HarmonyOS.
    let root = app.spawn_root().ignore_safe_area().id();
    app.compose(root, ui::root(game.clone()));
    game
}
