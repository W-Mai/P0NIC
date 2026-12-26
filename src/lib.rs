//! p0nic. A single `install()` drives the desktop SDL, the wasm canvas and
//! the headless test entries; every host supplies its own surface and storage.

pub mod audio;
pub mod data;
pub mod gamepad;
pub mod haptics;
pub mod i18n;
pub mod input;
pub mod materials;
pub mod model;
pub mod receipt_png;
pub mod rumors;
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

use std::cell::{Cell, RefCell};

thread_local! {
    static HOST_MOBILE: Cell<bool> = const { Cell::new(cfg!(any(target_os = "android", target_os = "ios"))) };
    static BUDGET_REDUCED: Cell<bool> = const { Cell::new(false) };
    static MOBILE_BUDGET: RefCell<settings::MobileBudget> = RefCell::new(settings::MobileBudget::default());
}

/// Whether the active host is a touch-first mobile form factor (native
/// Android / iOS, or a coarse-pointer mobile browser).
pub(crate) fn is_mobile_host() -> bool {
    HOST_MOBILE.with(Cell::get)
}

/// Update mobile-host capability from `mirui`'s `HostCapabilities` resource.
pub(crate) fn set_mobile_host(mobile: bool) {
    HOST_MOBILE
        .with(|flag| flag.set(mobile || cfg!(any(target_os = "android", target_os = "ios"))));
}

/// Whether a mobile host is currently throttling the internal world render
/// budget due to sustained frame pressure.
pub(crate) fn is_reduced_mobile_budget() -> bool {
    BUDGET_REDUCED.with(Cell::get)
}

/// Record one pure CPU frame (Layout + Render, excluding VSync Flush) into the
/// adaptive mobile render-budget tracker.
pub(crate) fn record_mobile_work_ms(work_ms: f64) {
    MOBILE_BUDGET.with(|budget| {
        let mut b = budget.borrow_mut();
        b.record(work_ms);
        BUDGET_REDUCED.with(|flag| flag.set(b.reduced));
    });
}

use mirui::app::plugins::GamepadPlugin;
use mirui::core::cache::MaxSize;
use mirui::core::i18n::{I18n, Locale};
use mirui::core::storage::StorageHandle;
use mirui::input::event::input::{Key, PointerDown};
use mirui::input::event::lifecycle::{HostFocusChanged, HostVisibilityChanged, Quit, Suspended};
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

pub(crate) fn ui_font_bytes() -> &'static [u8] {
    static CACHE: OnceLock<&'static [u8]> = OnceLock::new();
    inflate_static(&CACHE, UI_FONT_Z, "UI font atlas")
}

pub(crate) fn patch_font_bytes() -> &'static [u8] {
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
    if app.world.resource::<MonoClock>().is_none() {
        app.add_resource(MonoClock::from_time_source());
    }
    app.request_timings(true);

    app.with_theme(theme::arena());

    // Ark Pixel 12px (Han + ASCII) primary; the patch face backs the glyphs it lacks.
    let ui_font = Font::from_mirx("ArkPixel", 12, ui_font_bytes()).expect("decode UI atlas");
    let patch =
        Font::from_mirx("ArkPixelPatch", 12, patch_font_bytes()).expect("decode patch atlas");
    let fonts = FontManager::new(MaxSize::Unbound, ui_font.clone())
        .with_static(FontToken::Default, ui_font)
        .with_static(FontToken::FALLBACK, patch);
    app.set_fonts(fonts);

    app.add_plugin(SpriteStackPlugin);
    let headless = app
        .world
        .resource::<HostCapabilities>()
        .is_some_and(|c| c.headless);
    haptics::set_disabled(headless || std::env::var_os("P0NIC_SILENT").is_some());
    #[cfg(all(feature = "desktop", not(target_arch = "wasm32")))]
    {
        if headless {
            app.add_plugin(GamepadPlugin::headless().with_deadzone(gamepad::DEADZONE_FIXED));
        } else {
            app.add_plugin(GamepadPlugin::platform().with_deadzone(gamepad::DEADZONE_FIXED));
        }
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = headless;
        app.add_plugin(GamepadPlugin::platform().with_deadzone(gamepad::DEADZONE_FIXED));
    }
    #[cfg(not(any(feature = "desktop", target_arch = "wasm32")))]
    {
        let _ = headless;
        app.add_plugin(GamepadPlugin::headless().with_deadzone(gamepad::DEADZONE_FIXED));
    }

    let i18n = I18n::new(Locale::ZhCn);
    let locale = i18n.locale_signal();
    app.with_i18n(i18n);
    app.add_resource(gamepad::GamepadDriver::new());

    // Persistence and the save model come before the game model.
    let (storage, runs) = save::run::split(storage);
    let save = save::install(app, storage);
    let mut state = Game::new(locale, save);
    state.attach_checkpoints(runs);
    let game = app.add_model(state).finish();
    audio::install(app);
    settings::install(app, &game);

    view::arena::install(app, &game);
    view::menu::install(app, &game);
    app.with_widget(ui::surface::paint_surface::view());
    app.with_widget(ui::results::paint_results_cell::view());
    app.with_widget(ui::pixel_bar::paint_pixel_bar::view());
    app.with_widget(ui::pixel_bar::paint_emblem_dock::view());
    app.with_widget(ui::pixel_bar::paint_gold_capsule::view());
    app.with_widget(ui::pixel_bar::paint_gauge_rail::view());
    app.with_widget(ui::surface::paint_backdrop::view());
    app.with_widget(ui::live::paint_pulse::view());
    app.with_widget(ui::live::paint_glint::view());
    app.with_widget(ui::splash::paint_splash_stage::view());
    app.with_widget(ui::title::paint_title_scrim::view());
    app.with_widget(ui::title::paint_logo_glyph::view());
    app.with_widget(ui::touch_hud::paint_virtual_joystick::view());
    app.with_widget(ui::minimap::paint_minimap::view());
    app.with_widget(ui::widgets::paint_tech_icon::view());
    app.with_widget(ui::widgets::paint_hud_glyph::view());
    app.with_widget(ui::arena::paint_combat_ring_conduit::view());
    app.with_widget(ui::arena::paint_combat_ring_return::view());
    app.with_widget(ui::circuit::paint_ring_bus::view());
    app.with_widget(ui::paint_clipboard_host::view());

    // Aim and hover must see the pointer from this input frame, and the music
    // director must observe state transitions produced by `step_game` on the
    // same frame.
    app.add_system(systems::sync_host_state::system(game.clone()));
    app.add_system(systems::step_game::system(game.clone()));
    app.add_system(systems::flush_clipboard_requests::system(game.clone()));
    audio::install_director(app, &game);
    app.add_system(ui::arena::sync_combat_feedback::system(game.clone()));
    app.add_system(ui::achievements::sync_achievement_banner::system(
        game.clone(),
    ));
    app.add_system(ui::title::step_title_slide::system(game.clone()));
    app.on_event(Key::EVENT, input::key::callback(game.clone()));
    app.on_event(
        PointerDown::EVENT,
        input::pointer_down::callback(game.clone()),
    );
    app.on_event(
        HostFocusChanged::EVENT,
        input::focus::callback(game.clone()),
    );
    app.on_event(
        HostVisibilityChanged::EVENT,
        input::visibility::callback(game.clone()),
    );
    app.on_event(Suspended::EVENT, input::suspended::callback(game.clone()));
    app.on_event(Quit::EVENT, input::quit::callback(game.clone()));

    // Keep the root edge-to-edge so the 3D arena and backdrops fill behind phone
    // cutouts and gesture bars; every UI screen applies `ui::safe_area::current()`
    // explicitly once on Android, iOS, and Web/HarmonyOS.
    let root = app.spawn_root().ignore_safe_area().id();
    app.compose(root, ui::root(game.clone()));
    game
}
