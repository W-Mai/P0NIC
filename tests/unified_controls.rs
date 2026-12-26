//! End-to-end checks for unified input across keyboard, gamepad and touch:
//! - Shop `R` reroll and `Space` confirm
//! - Directional menu navigation on Title, WeaponSelect, LevelUp, Shop, Pause, Settings, Results
//! - Settings accessible from Pause overlay and closable via `Back`
//! - Touch floating joystick activation, analog drag and release
//! - Gamepad snapshot polling, analog stick movement and button edges

use mirui::core::model::ModelHandle;
use mirui::core::time::mock;
use mirui::input::event::input::PhysicalKey;
use mirui::input::event::sim::{SimCommand, SimulatedInput, sim_input_system};
use mirui::prelude::*;
use mirui::surface::InputEvent;
use mirui::surface::framebuf::FramebufSurface;
use mirui::types::{Fixed, PhysicalRect};
use p0nic::data::ItemId;
use p0nic::gamepad::{GamepadDriver, GamepadSnapshot, btn};
use p0nic::input::{InputMode, NavDir, UiAction};
use p0nic::install;
use p0nic::model::{
    Screen, TITLE_FOCUS_ACH, TITLE_FOCUS_CODEX, TITLE_FOCUS_MODE, TITLE_FOCUS_QUICK,
    TITLE_FOCUS_RECORDS, TITLE_FOCUS_SETTINGS, TITLE_FOCUS_START,
};
use p0nic::sim::{Offer, OfferKind, Phase, RunMode};
use p0nic::touch::{TouchPhase, TouchSample, apply_sample};

type Flush = fn(&[u8], PhysicalRect);
const FLUSH: Flush = |_buf, _area| {};

fn key_event(key: PhysicalKey, pressed: bool) -> InputEvent {
    InputEvent::Key {
        physical: Some(key),
        code: 0,
        pressed,
        modifiers: Some(Default::default()),
        repeat: Some(false),
    }
}

fn press<B: Surface, F: RendererFactory<B>>(app: &mut App<B, F>, key: PhysicalKey) {
    app.add_resource(SimulatedInput::new(vec![
        SimCommand::at(0, key_event(key, true)),
        SimCommand::at(0, key_event(key, false)),
    ]));
    app.tick();
}

#[test]
fn unified_keyboard_navigation_works_across_screens_and_overlays() {
    let mut app = App::new(
        FramebufSurface::builder(400, 225, FLUSH)
            .scale(Fixed::ONE)
            .build(),
    );
    let _clock = mock::install();
    mock::set_ms(0);
    let game = install(&mut app);
    app.add_system(sim_input_system::system());
    mock::advance_ms(33);
    app.tick();

    // Title -> CharSelect via Space (unified confirm)
    press(&mut app, PhysicalKey::Space);
    assert_eq!(game.screen(), Screen::CharSelect);

    // Danger level via E / Q on CharSelect
    press(&mut app, PhysicalKey::KeyE);
    assert_eq!(game.danger(), 1);
    press(&mut app, PhysicalKey::KeyQ);
    assert_eq!(game.danger(), 0);

    // CharSelect -> WeaponSelect -> navigate weapons with D / A -> Arena
    press(&mut app, PhysicalKey::Space);
    assert_eq!(game.screen(), Screen::WeaponSelect);
    let w0 = game.selected_weapon();
    press(&mut app, PhysicalKey::KeyD);
    assert_ne!(game.selected_weapon(), w0, "D steps to next starter weapon");
    press(&mut app, PhysicalKey::KeyA);
    assert_eq!(game.selected_weapon(), w0, "A steps back to first weapon");

    press(&mut app, PhysicalKey::Enter);
    assert_eq!(game.screen(), Screen::Arena);

    // Pause -> open Settings via Down + Space -> adjust Music -> Esc closes Settings
    // and resets focus to Resume -> Down to Abandon, yet Enter still Resumes!
    press(&mut app, PhysicalKey::Escape);
    assert!(game.paused());
    press(&mut app, PhysicalKey::KeyS);
    assert_eq!(game.focus_index(), 0, "WASD does not hijack Pause focus");
    press(&mut app, PhysicalKey::ArrowDown);
    assert_eq!(game.focus_index(), 1, "Pause focus moves to Settings");
    press(&mut app, PhysicalKey::Space);
    assert!(
        game.settings_ui().get().open,
        "Space opens focused Settings from Pause"
    );

    let before_music = game.read(|g| g.save.music());
    press(&mut app, PhysicalKey::ArrowLeft);
    assert_ne!(
        game.read(|g| g.save.music()),
        before_music,
        "Left arrow adjusts focused Music row"
    );
    press(&mut app, PhysicalKey::Escape);
    assert!(!game.settings_ui().get().open, "Esc closes Settings");
    assert!(game.paused(), "Game remains paused after closing Settings");
    assert_eq!(
        game.focus_index(),
        0,
        "Closing Settings resets focus back to primary Resume button"
    );
    press(&mut app, PhysicalKey::ArrowDown);
    press(&mut app, PhysicalKey::ArrowDown);
    assert_eq!(game.focus_index(), 2, "Pause focus moves to Abandon");
    press(&mut app, PhysicalKey::Enter);
    assert!(
        !game.paused(),
        "Enter always executes Resume [Enter] even when Abandon is focused"
    );
    assert_eq!(
        game.screen(),
        Screen::Arena,
        "Enter on Pause never abandons run"
    );
}

#[test]
fn compact_shop_keeps_debt_labels_in_four_distinct_cards() {
    use mirui::ui::{ComputedRect, widgets::Text};
    use p0nic::i18n::{FORCE_SHIP, Lang};
    use p0nic::ui::shop::ShopHoverTarget;

    let _clock = mock::install();
    for (width, height, lang) in [
        (548, 278, Lang::Zh),
        (360, 660, Lang::Zh),
        (570, 227, Lang::En),
    ] {
        mock::set_ms(0);
        let mut app = App::new(
            FramebufSurface::builder(width, height, FLUSH)
                .scale(Fixed::ONE)
                .build(),
        );
        let game = install(&mut app);
        game.start_run();
        game.update(|g| {
            g.set_lang(lang);
            g.set_input_mode(InputMode::Touch);
            g.sim.phase = Phase::Shop;
            g.sim.player.materials = 0;
            g.sim.offers.clear();
            for i in 0..4 {
                g.sim.offers.push(Offer {
                    kind: OfferKind::Item(ItemId::LifeStone, 1),
                    price: 120,
                    locked: i == 1,
                    sold: false,
                });
            }
        });
        for _ in 0..4 {
            mock::advance_ms(160);
            app.tick();
            app.render().unwrap();
        }
        let visible_rect = |e| {
            app.world
                .get::<ComputedRect>(e)
                .map(|r| r.0)
                .filter(|r| r.w > Fixed::ZERO && r.h > Fixed::ZERO)
        };
        let mut cards = app
            .world
            .query::<ShopHoverTarget>()
            .iter()
            .filter(|(_, target)| target.focus < 4)
            .filter_map(|(e, target)| Some((target.focus, visible_rect(e)?)))
            .collect::<Vec<_>>();
        cards.sort_by_key(|&(index, _)| index);
        assert_eq!(cards.len(), 4);
        let labels = app
            .world
            .query::<Text>()
            .iter()
            .filter(|(_, text)| {
                let label = text.resolve(None);
                label
                    .strip_prefix(FORCE_SHIP.pick(lang.locale()))
                    .is_some_and(|s| s.starts_with('+'))
                    && label.ends_with('%')
            })
            .filter_map(|(e, _)| visible_rect(e))
            .collect::<Vec<_>>();
        assert_eq!(labels.len(), 4);
        for (i, &(_, card)) in cards.iter().enumerate() {
            if i % 2 == 1 {
                let left = cards[i - 1].1;
                assert!(left.x + left.w < card.x);
            }
            if i >= 2 {
                let above = cards[i - 2].1;
                assert!(above.y + above.h < card.y);
            }
            let inside = labels.iter().filter(|r| {
                r.x >= card.x
                    && r.x + r.w <= card.x + card.w
                    && r.y >= card.y + Fixed::from_int(20)
                    && r.y + r.h <= card.y + card.h
            });
            assert_eq!(inside.count(), 1, "{width}x{height}: {card:?}, {labels:?}");
        }
    }
}

#[test]
fn shop_applies_a_whole_frame_of_shifts_and_buys_in_order() {
    use PhysicalKey::*;
    use p0nic::data::MiddlewareId::*;
    use p0nic::ui::circuit::RING_FOCUS_BASE;

    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::headless(710, 363);
    let game = install(&mut app);
    app.add_system(sim_input_system::system());
    game.set_mode(RunMode::Classic);
    game.start_run();
    game.update(|g| {
        g.skip_cine();
        g.sim.phase = Phase::Shop;
        g.sim.player.materials = 120;
        g.sim.offers.clear();
        for id in [RecurseProxy, MemoryLeak, PointerBus, HotReloadBeam] {
            assert!(g.sim.grant_middleware(id, 1));
            g.sim.offers.push(Offer {
                kind: OfferKind::Middleware(id, 1),
                price: 30,
                locked: false,
                sold: false,
            });
        }
        assert!(g.sim.grant_middleware(EventLoop, 1));
        assert_eq!(g.sim.ring_used(), 6);
    });
    mock::advance_ms(33);
    app.tick();
    let first = game.ring_slots()[0].kind;
    // Backlogged input must not wait for a render or a modal transition.
    let keys = [KeyQ, KeyQ, KeyQ, KeyE, Digit1, Digit2, Digit3, Digit4];
    game.switch_shop_tab(1);
    game.tap_ring_slot(0);
    app.add_resource(SimulatedInput::new(
        keys.into_iter()
            .flat_map(|key| {
                [
                    SimCommand::at(0, key_event(key, true)),
                    SimCommand::at(0, key_event(key, false)),
                ]
            })
            .collect(),
    ));
    mock::advance_ms(33);
    app.tick();
    assert!(game.plan().is_none());
    assert_eq!(game.hud().materials, 0);
    assert!(game.offers().iter().all(|o| o.sold));
    assert_eq!(game.ring_slots()[4].kind, first);
    assert_eq!(game.selected_ring_slot(), Some(4));
    assert_eq!(game.focus_index(), RING_FOCUS_BASE + 4);
    press(&mut app, KeyE);
    assert_eq!(game.ring_slots()[5].kind, first);
}

#[test]
fn shop_supports_r_reroll_and_directional_focus() {
    let mut app = App::new(
        FramebufSurface::builder(1280, 720, FLUSH)
            .scale(Fixed::ONE)
            .build(),
    );
    let _clock = mock::install();
    mock::set_ms(0);
    let game = install(&mut app);
    app.add_system(sim_input_system::system());
    game.start_run();
    game.update(|g| {
        g.sim.phase = Phase::Shop;
        g.sim.player.materials = 200;
        g.sim.offers.clear();
        for _ in 0..4 {
            g.sim.offers.push(Offer {
                kind: OfferKind::Item(ItemId::LifeStone, 1),
                price: 15,
                locked: false,
                sold: false,
            });
        }
        g.sim.reroll();
    });
    mock::advance_ms(33);
    app.tick();
    assert_eq!(game.hud().phase, Phase::Shop);
    assert_eq!(game.focus_index(), 5, "Shop opens focused on Next Wave");

    // R rerolls shop directly and spends materials
    let mat_before = game.hud().materials;
    press(&mut app, PhysicalKey::KeyR);
    assert!(
        game.hud().materials < mat_before,
        "R key rerolls shop and deducts cost"
    );

    // WASD does not hijack Shop focus; Pause (P) + Esc unpause restores focus to Next Wave (5).
    press(&mut app, PhysicalKey::KeyW);
    assert_eq!(game.focus_index(), 5, "WASD does not hijack Shop focus");
    press(&mut app, PhysicalKey::KeyP);
    assert!(game.paused());
    press(&mut app, PhysicalKey::Escape);
    assert!(!game.paused());
    assert_eq!(
        game.focus_index(),
        5,
        "Unpausing in Shop restores focus to Next Wave instead of offer 0"
    );

    // ArrowUp moves focus to offer cards, L locks focused offer, Space buys focused offer,
    // and Enter ALWAYS continues to the next wave without buying the focused offer!
    press(&mut app, PhysicalKey::ArrowUp);
    assert!(game.focus_index() <= 3);
    let slot = usize::from(game.focus_index());
    assert!(!game.offers()[slot].locked);
    press(&mut app, PhysicalKey::KeyL);
    assert!(game.offers()[slot].locked, "L locks focused shop offer");

    let mat_before_enter = game.hud().materials;
    let sold_before_enter = game.offers()[slot].sold;
    press(&mut app, PhysicalKey::Enter);
    assert_eq!(
        game.hud().phase,
        Phase::Arena,
        "Enter in Shop always continues to next wave even when an offer card is focused"
    );
    assert_eq!(
        game.hud().materials,
        mat_before_enter,
        "Enter in Shop never purchases the focused item"
    );
    assert_eq!(
        game.offers()[slot].sold,
        sold_before_enter,
        "Focused shop offer remains unsold after pressing Enter to continue"
    );
}

#[test]
fn esc_exits_shop_and_overlays_before_opening_pause_menu() {
    let mut app = App::new(
        FramebufSurface::builder(1280, 720, FLUSH)
            .scale(Fixed::ONE)
            .build(),
    );
    let _clock = mock::install();
    mock::set_ms(0);
    let game = install(&mut app);
    app.add_system(sim_input_system::system());
    game.set_mode(RunMode::Tower);
    game.start_run();
    game.update(|g| {
        g.skip_cine();
        g.sim.phase = Phase::Shop;
    });
    mock::advance_ms(32);
    app.tick();

    // 1. Tower Shop (Market tab): Esc exits Shop back to the floor without pausing.
    assert_eq!(game.hud().phase, Phase::Shop);
    press(&mut app, PhysicalKey::Escape);
    assert_eq!(
        game.hud().phase,
        Phase::Arena,
        "Esc in Tower Shop exits Shop cleanly"
    );
    assert!(
        !game.paused(),
        "Esc exiting Shop must never open Pause menu"
    );

    // 2. Tower Shop (Loadout tab): Keyboard Esc also exits Shop directly without pausing.
    game.update(|g| g.sim.phase = Phase::Shop);
    mock::advance_ms(32);
    app.tick();
    game.switch_shop_tab(1);
    assert_eq!(game.shop_tab(), 1);
    press(&mut app, PhysicalKey::Escape);
    assert_eq!(
        game.hud().phase,
        Phase::Arena,
        "Keyboard Esc on Loadout tab exits Shop directly"
    );
    assert!(!game.paused());

    // 3. Arena overlays peel off one by one before Esc opens Pause menu.
    press(&mut app, PhysicalKey::Tab);
    assert!(game.stats_panel());
    press(&mut app, PhysicalKey::Escape);
    assert!(
        !game.stats_panel() && !game.paused(),
        "Esc closes Stats panel before opening Pause"
    );

    press(&mut app, PhysicalKey::KeyM);
    assert!(game.full_map_open());
    press(&mut app, PhysicalKey::Escape);
    assert!(
        !game.full_map_open() && !game.paused(),
        "Esc closes Full Map before opening Pause"
    );

    // 4. LevelUp overlay: Esc closes stats if open, never pops Pause over LevelUp.
    game.update(|g| {
        g.sim.phase = Phase::LevelUp;
        g.stats_panel = true;
    });
    mock::advance_ms(32);
    app.tick();
    press(&mut app, PhysicalKey::Escape);
    assert!(!game.stats_panel() && !game.paused());
    press(&mut app, PhysicalKey::Escape);
    assert!(
        !game.paused(),
        "Esc never opens Pause menu while LevelUp overlay is active"
    );

    // 5. With nothing open in Arena, Esc opens Pause menu and second Esc resumes.
    game.update(|g| g.sim.phase = Phase::Arena);
    mock::advance_ms(32);
    app.tick();
    press(&mut app, PhysicalKey::Escape);
    assert!(
        game.paused(),
        "Esc opens Pause menu when no overlay or Shop is open"
    );
    press(&mut app, PhysicalKey::Escape);
    assert!(!game.paused(), "Esc closes Pause menu to resume");
}

#[test]
fn enter_always_triggers_primary_button_on_title_and_results() {
    let mut app = App::new(
        FramebufSurface::builder(1280, 720, FLUSH)
            .scale(Fixed::ONE)
            .build(),
    );
    let _clock = mock::install();
    mock::set_ms(0);
    let game = install(&mut app);
    app.add_system(sim_input_system::system());
    mock::advance_ms(33);
    app.tick();

    // Fresh Title starts focused on Play (TITLE_FOCUS_START) in Tower mode.
    assert_eq!(game.focus_index(), TITLE_FOCUS_START);
    assert_eq!(game.selected_mode(), RunMode::Tower);

    // Left/Right switches Classic/Tower from any row on Title (matching the footer hint).
    press(&mut app, PhysicalKey::ArrowRight);
    assert_eq!(game.selected_mode(), RunMode::Classic);
    press(&mut app, PhysicalKey::ArrowLeft);
    assert_eq!(game.selected_mode(), RunMode::Tower);

    // ArrowUp steps to Mode Selector (TITLE_FOCUS_MODE) and clamps at the top
    // instead of wrapping around to Quit Game; Enter on Mode starts instead of flipping mode.
    press(&mut app, PhysicalKey::ArrowUp);
    assert_eq!(game.focus_index(), TITLE_FOCUS_MODE);
    press(&mut app, PhysicalKey::ArrowUp);
    assert_eq!(
        game.focus_index(),
        TITLE_FOCUS_MODE,
        "Up at the top of Title clamps instead of wrapping into Quit"
    );
    press(&mut app, PhysicalKey::ArrowRight);
    assert_eq!(game.selected_mode(), RunMode::Classic);
    press(&mut app, PhysicalKey::Enter);
    assert_eq!(
        game.screen(),
        Screen::CharSelect,
        "Enter on Mode Selector enters CharSelect without toggling mode back"
    );
    assert_eq!(game.selected_mode(), RunMode::Classic);
    press(&mut app, PhysicalKey::Escape);
    assert_eq!(game.screen(), Screen::Title);
    assert_eq!(
        game.focus_index(),
        TITLE_FOCUS_START,
        "Backing out of CharSelect restores Title focus to the primary Play row"
    );
    press(&mut app, PhysicalKey::ArrowUp);
    assert_eq!(game.focus_index(), TITLE_FOCUS_MODE);
    press(&mut app, PhysicalKey::ArrowLeft);
    assert_eq!(game.selected_mode(), RunMode::Tower);

    // ArrowDown walks the unified vertical menu spine: Start -> Records -> Codex -> Ach -> Settings.
    press(&mut app, PhysicalKey::ArrowDown);
    assert_eq!(game.focus_index(), TITLE_FOCUS_START);
    press(&mut app, PhysicalKey::ArrowDown);
    assert_eq!(game.focus_index(), TITLE_FOCUS_RECORDS);
    press(&mut app, PhysicalKey::ArrowDown);
    assert_eq!(game.focus_index(), TITLE_FOCUS_CODEX);
    press(&mut app, PhysicalKey::Enter);
    assert!(
        game.meta_ui().get().open && !game.meta_ui().get().records,
        "Enter on focused Codex row opens Codex cleanly"
    );
    press(&mut app, PhysicalKey::Escape);
    assert!(!game.meta_ui().get().open);

    press(&mut app, PhysicalKey::ArrowDown);
    assert_eq!(game.focus_index(), TITLE_FOCUS_ACH);
    press(&mut app, PhysicalKey::ArrowDown);
    assert_eq!(game.focus_index(), TITLE_FOCUS_SETTINGS);

    // Press R to open dedicated Career & Records overlay, Esc closes it.
    press(&mut app, PhysicalKey::KeyR);
    assert!(
        game.meta_ui().get().open && game.meta_ui().get().records,
        "R opens Career & Records overlay"
    );
    press(&mut app, PhysicalKey::Escape);
    assert!(!game.meta_ui().get().open);

    // Splash screen plays and skips cleanly to Title on Space/Enter.
    game.enter_splash();
    assert_eq!(game.screen(), Screen::Splash);
    press(&mut app, PhysicalKey::Space);
    assert_eq!(game.screen(), Screen::Title);

    // Returning save promotes Quick Deploy (TITLE_FOCUS_QUICK) and launches directly into Arena.
    game.update(|g| {
        g.sim.meta.runs = 3;
        g.focus_index = g.default_title_focus();
    });
    assert_eq!(game.focus_index(), TITLE_FOCUS_QUICK);
    press(&mut app, PhysicalKey::Enter);
    assert_eq!(
        game.screen(),
        Screen::Arena,
        "Enter on Quick Deploy jumps directly into combat with remembered loadout"
    );

    // Results: move focus to Back-to-Title (1), Enter still restarts instead of returning to Title.
    game.update(|g| {
        g.screen = Screen::Results;
        g.focus_index = 0;
    });
    mock::advance_ms(33);
    app.tick();
    press(&mut app, PhysicalKey::KeyD);
    assert_eq!(game.focus_index(), 0, "WASD does not move Results focus");
    press(&mut app, PhysicalKey::ArrowRight);
    assert_eq!(game.focus_index(), 1);
    press(&mut app, PhysicalKey::Enter);
    assert_eq!(
        game.screen(),
        Screen::Arena,
        "Enter on Results always restarts instead of returning to Title"
    );
}

#[test]
fn gamepad_and_touch_switch_input_mode_and_drive_combat() {
    let mut app = App::new(
        FramebufSurface::builder(1280, 720, FLUSH)
            .scale(Fixed::ONE)
            .build(),
    );
    let _clock = mock::install();
    mock::set_ms(0);
    let game = install(&mut app);
    game.start_run();
    mock::advance_ms(33);
    app.tick();

    // Touch activates floating joystick and switches InputMode::Touch
    game.update(|g| {
        g.input.viewport = [Fixed::from_int(1280), Fixed::from_int(720)];
        assert!(apply_sample(
            g,
            TouchSample {
                phase: TouchPhase::Down,
                id: 7,
                x: Fixed::from_int(180),
                y: Fixed::from_int(420),
            },
            100,
        ));
        assert!(apply_sample(
            g,
            TouchSample {
                phase: TouchPhase::Move,
                id: 7,
                x: Fixed::from_int(230),
                y: Fixed::from_int(420),
            },
            116,
        ));
        assert!(g.input.move_input().x > Fixed::from_f32(0.8));
        assert!(apply_sample(
            g,
            TouchSample {
                phase: TouchPhase::Up,
                id: 7,
                x: Fixed::from_int(230),
                y: Fixed::from_int(420),
            },
            140,
        ));
    });
    assert_eq!(game.input_mode(), InputMode::Touch);

    // Gamepad snapshot drives analog movement & actions
    let mut driver = GamepadDriver::default();
    let snap = GamepadSnapshot {
        connected: true,
        lx: 0.0,
        ly: -0.9,
        rx: 0.7,
        ry: 0.0,
        buttons: btn::Y,
    };
    let (mv, turn, active, actions) = driver.apply(snap, 200, true);
    assert!(active);
    assert!(mv[1] > Fixed::from_f32(0.8));
    assert!(turn > Fixed::from_f32(0.5));
    let collected: Vec<UiAction> = actions.iter().collect();
    assert_eq!(collected, vec![UiAction::ToggleCamera]);

    // Menu D-pad navigation routes cleanly
    let mut nav_driver = GamepadDriver::default();
    let (_, _, _, nav_actions) = nav_driver.apply(
        GamepadSnapshot {
            connected: true,
            buttons: btn::DPAD_LEFT,
            ..Default::default()
        },
        300,
        false,
    );
    let nav_list: Vec<UiAction> = nav_actions.iter().collect();
    assert_eq!(nav_list, vec![UiAction::Nav(NavDir::Left)]);
}

#[test]
fn mirx_materials_load_and_swap_palettes() {
    use p0nic::materials;

    for i in 0..materials::LOGO_GLYPH_COUNT {
        let (w, h) = materials::logo_glyph_size(i);
        assert!(w >= 16 && h == 56, "glyph {i} size {w}x{h}");
        let mut seen = false;
        materials::with_logo_glyph(i, |tex| {
            assert_eq!(tex.width(), w);
            assert_eq!(tex.height(), h);
            seen = true;
        });
        assert!(seen, "logo glyph {i} failed to load from .mirx");
    }

    // Logo glyphs are borrowed zero-copy as native I4 indexed textures, and
    // pulsing repalettes on the stack without decoding to RGBA8888.
    let mut base_r = 0u64;
    let mut pulsed_r = 0u64;
    let sum_opaque_red = |px: &mirui::render::texture::TexturePixels<'_>| -> u64 {
        let mut sum = 0u64;
        for y in 0..i32::from(px.height()) {
            for x in 0..i32::from(px.width()) {
                let c = px.get_pixel(x, y);
                if c.a > 0 {
                    sum += u64::from(c.r);
                }
            }
        }
        sum
    };
    materials::with_logo_glyph(1, |tex| {
        assert_eq!(
            tex.indexed_format(),
            Some(mirui::render::texture::IndexedFormat::I4)
        );
        let px = tex.read_pixels().unwrap();
        base_r = sum_opaque_red(&px);
    });
    materials::with_logo_glyph_pulsed(1, 100, |tex| {
        assert_eq!(
            tex.indexed_format(),
            Some(mirui::render::texture::IndexedFormat::I4)
        );
        let px = tex.read_pixels().unwrap();
        pulsed_r = sum_opaque_red(&px);
    });
    assert!(
        pulsed_r > base_r,
        "pulsed palette should brighten crimson badge"
    );

    // Floor tiles decode into cached opaque RGBA8888 buffers and swap wave palettes.
    let mut base_tile = [0u8; 4];
    let mut boss_tile = [0u8; 4];
    materials::with_floor_tile(0, (74, 68, 112), |tex| {
        let px = tex.read_pixels().unwrap();
        assert_eq!(
            px.direct_format(),
            Some(mirui::render::texture::ColorFormat::RGBA8888)
        );
        let c = px.get_pixel(10, 10);
        base_tile = [c.r, c.g, c.b, c.a];
    });
    materials::with_floor_tile(0, (140, 62, 72), |tex| {
        let px = tex.read_pixels().unwrap();
        let c = px.get_pixel(10, 10);
        boss_tile = [c.r, c.g, c.b, c.a];
    });
    assert_ne!(
        base_tile, boss_tile,
        "floor tile palette swap should change tinted colors"
    );

    // UI brushed gunmetal borrows zero-copy I4 indexed samples; procedural radial
    // lantern glow stays packed RGBA8888.
    let mut metal_ok = false;
    materials::with_ui_metal(|tex| {
        assert_eq!((tex.width(), tex.height()), (128, 64));
        assert_eq!(
            tex.indexed_format(),
            Some(mirui::render::texture::IndexedFormat::I4)
        );
        metal_ok = true;
    });
    assert!(metal_ok);
    let mut lantern_ok = false;
    materials::with_lantern_glow(|tex| {
        assert_eq!((tex.width(), tex.height()), (96, 96));
        assert_eq!(
            tex.read_pixels().unwrap().direct_format(),
            Some(mirui::render::texture::ColorFormat::RGBA8888)
        );
        lantern_ok = true;
    });
    assert!(lantern_ok);
}

#[test]
fn title_logo_wave_animates_across_frames() {
    use std::cell::RefCell;

    const W: usize = 1280;
    const H: usize = 720;

    thread_local! {
        static FB: RefCell<Vec<u8>> = RefCell::new(vec![0u8; W * H * 4]);
    }

    fn capture(buf: &[u8], area: PhysicalRect) {
        FB.with(|cell| {
            let mut fb = cell.borrow_mut();
            let aw = usize::from(area.width());
            let ah = usize::from(area.height());
            let ax = area.x() as usize;
            let ay = area.y() as usize;
            for row in 0..ah {
                let dst = ((ay + row) * W + ax) * 4;
                let src = row * aw * 4;
                if dst + aw * 4 <= fb.len() && src + aw * 4 <= buf.len() {
                    fb[dst..dst + aw * 4].copy_from_slice(&buf[src..src + aw * 4]);
                }
            }
        });
    }

    let mut app = App::new(
        FramebufSurface::builder(W as u16, H as u16, capture as Flush)
            .scale(Fixed::ONE)
            .build(),
    );
    let _clock = mock::install();
    mock::set_ms(100);
    let _game = install(&mut app);

    let tick_ms = |app: &mut App<_>, ms: u64| {
        mock::advance_ms(ms);
        app.tick();
    };

    tick_ms(&mut app, 60);
    tick_ms(&mut app, 60);
    let frame_a = FB.with(|cell| cell.borrow().clone());

    // Advance 450 ms (~1/4 of the 1800 ms wave period) so letters shift vertically.
    for _ in 0..9 {
        tick_ms(&mut app, 50);
    }
    let frame_b = FB.with(|cell| cell.borrow().clone());

    // Sample the 'P' glyph column band (x = 370..470, y = 40..280) — away from
    // the pulsing center badge — to prove the wave transform genuinely moves pixels.
    let mut diff_px = 0usize;
    for y in 40..280 {
        for x in 370..470 {
            let i = (y * W + x) * 4;
            let dr = frame_a[i].abs_diff(frame_b[i]);
            let dg = frame_a[i + 1].abs_diff(frame_b[i + 1]);
            let db = frame_a[i + 2].abs_diff(frame_b[i + 2]);
            if dr > 8 || dg > 8 || db > 8 {
                diff_px += 1;
            }
        }
    }
    assert!(
        diff_px > 500,
        "expected logo 'P' glyph to move visibly across frames, only {diff_px} pixels changed"
    );
}

#[test]
fn boss_cine_monotonic_skip_death_focus_and_endings() {
    use p0nic::audio::{self, PHASE_BEAT_2, PHASE_BEAT_3};
    use p0nic::data::{CharacterId, EnemyId, WeaponId};
    use p0nic::model::Cine;
    use p0nic::sim::{EndingId, ItemInst, MetaState, RunConfig, Sim};

    // 1. PhaseBeat audio mapping (1-based phase 2 & 3 both reachable).
    assert_eq!(
        audio::cine_cue(Cine::PhaseBeat {
            boss: EnemyId::Butcher,
            phase: 2,
        }),
        Some(PHASE_BEAT_2)
    );
    assert_eq!(
        audio::cine_cue(Cine::PhaseBeat {
            boss: EnemyId::Butcher,
            phase: 3,
        }),
        Some(PHASE_BEAT_3)
    );

    // 2. BossIntro skip is monotonic & gamepad stick never soft-locks it;
    //    Title gamepad X/Y/Start open Codex/Achievements/Settings;
    //    Pause blocks digit keys behind Shop.
    let mut app = App::new(
        FramebufSurface::builder(400, 225, FLUSH)
            .scale(Fixed::ONE)
            .build(),
    );
    let _clock = mock::install();
    mock::set_ms(0);
    let game = install(&mut app);
    mock::advance_ms(33);
    app.tick();

    // Title gamepad shortcuts X/Y/Start (Reroll/Secondary/Pause)
    game.update(|g| {
        assert!(g.dispatch_action(UiAction::Reroll));
    });
    assert!(game.meta_ui().get().open);
    assert!(!game.meta_ui().get().achievements);
    game.meta_ui().update(|s| s.open = false);

    game.update(|g| {
        assert!(g.dispatch_action(UiAction::Secondary));
    });
    assert!(game.meta_ui().get().open);
    assert!(game.meta_ui().get().achievements);
    game.meta_ui().update(|s| s.open = false);

    game.update(|g| {
        assert!(g.dispatch_action(UiAction::Pause));
    });
    assert!(game.settings_ui().get().open);
    game.settings_ui().update(|s| s.open = false);

    // Start run -> Wave 1 StoryBeat plays and is skippable cleanly.
    game.update(|g| g.start_run());
    assert_eq!(game.cine(), Cine::StoryBeat { act: 1 });
    game.update(|g| {
        assert!(g.skip_cine());
    });
    assert_eq!(game.cine(), Cine::None);

    // Trigger BossIntro and advance past 78% -> skip_cine() must NOT rewind!
    game.update(|g| {
        g.cine = Cine::BossIntro {
            boss: EnemyId::Butcher,
            major: true,
        };
        g.cine_len_ms = 2400;
        g.cine_ms = 2100; // 87.5%
        assert!(!g.skip_cine());
        assert_eq!(g.cine_ms, 2100);
    });
    // Advance 350ms -> BossIntro finishes cleanly (never stuck at 78%).
    for _ in 0..12 {
        mock::advance_ms(33);
        app.tick();
    }
    assert_eq!(game.cine(), Cine::None);

    // Pause blocks digit keys in Shop.
    game.update(|g| {
        g.sim.phase = Phase::Shop;
        g.sim.player.materials = 500;
        g.sim.offers = vec![Offer {
            kind: OfferKind::Item(ItemId::LifeStone, 1),
            price: 10,
            locked: false,
            sold: false,
        }];
        g.toggle_pause();
        g.on_key(PhysicalKey::Digit1, true, false);
        assert!(!g.sim.offers[0].sold, "digit key must not buy behind pause");
    });

    // 3. All 6 endings evaluate cleanly and persist in MetaState codec v3.
    let make_sim = |danger: u8, wave: u32, phase: Phase| {
        let mut s = Sim::new(RunConfig {
            character: CharacterId::Allrounder,
            weapon: WeaponId::ShortClub,
            danger,
            seed: 42,
        });
        s.wave = wave;
        s.phase = phase;
        s
    };

    let mut s_drop = make_sim(0, 20, Phase::Victory);
    s_drop.items.push(ItemInst {
        def: ItemId::DropDb,
        tier: 1,
    });
    assert_eq!(s_drop.evaluate_ending(), EndingId::DropDbEscape);

    let s_takeover = make_sim(3, 20, Phase::Victory);
    assert_eq!(s_takeover.evaluate_ending(), EndingId::HostileTakeover);

    let mut s_slacker = make_sim(0, 20, Phase::Victory);
    s_slacker.items.push(ItemInst {
        def: ItemId::LieFlat,
        tier: 1,
    });
    assert_eq!(s_slacker.evaluate_ending(), EndingId::ZenSlacker);

    let mut s_clock = make_sim(0, 20, Phase::Victory);
    s_clock.player.hp = s_clock.player.max_hp * Fixed::HALF;
    assert_eq!(s_clock.evaluate_ending(), EndingId::OvertimeLegend);

    let s_fall = make_sim(0, 18, Phase::Defeat);
    assert_eq!(s_fall.evaluate_ending(), EndingId::FinalBossFall);

    let s_cust = make_sim(0, 4, Phase::Defeat);
    assert_eq!(s_cust.evaluate_ending(), EndingId::PromotedToCustomer);

    let mut s_lap = make_sim(0, 20, Phase::Victory);
    s_lap.debt.collectors_defeated = 1;
    assert_eq!(s_lap.evaluate_ending(), EndingId::InfiniteLap);

    let mut s_debt = make_sim(0, 8, Phase::Defeat);
    s_debt.debt.pct = 100;
    assert_eq!(s_debt.evaluate_ending(), EndingId::AssetForfeiture);

    let mut meta = MetaState::default();
    for e in EndingId::ALL {
        meta.record_ending(e);
    }
    assert_eq!(meta.endings_count(), EndingId::COUNT as u8);
    let encoded = meta.encode();
    let decoded = MetaState::decode(&encoded).expect("MetaState v4 decode");
    assert_eq!(decoded.endings, meta.endings);
}

#[test]
fn mobile_fov_and_orientation_layout() {
    use p0nic::ui::widgets::{is_compact, is_portrait, publish_viewport_size};
    use p0nic::view::arena::camera::{camera, resolution_for, viewport_fov_scale, visible_half};

    // Desktop 1280x720 keeps exact 2x pixel grid (640x360), 1.0 zoom, and wide layout.
    let desktop = Rect::new(0, 0, 1280, 720);
    let desk_fit = resolution_for([1280, 720]).fit([1280, 720]);
    assert_eq!(desk_fit.integer_scale().unwrap().get(), 2);
    assert_eq!(desk_fit.pixels(), [640, 360]);
    assert_eq!(viewport_fov_scale(desktop), Fixed::ONE);
    publish_viewport_size(1280, 720);
    assert!(!is_compact(Fixed::from_int(1280)));
    assert!(!is_portrait());

    // Mobile landscape 844x390 renders at 1x logical grid (844x390, 4x more pixels
    // than 422x195) with crisp 1.0 voxel scale and wide desktop-equivalent FOV,
    // while switching to compact vertical UI.
    let landscape = Rect::new(0, 0, 844, 390);
    let land_fit = resolution_for([844, 390]).fit([844, 390]);
    assert_eq!(land_fit.integer_scale().unwrap().get(), 1);
    assert_eq!(land_fit.pixels(), [844, 390]);
    let land_fov = viewport_fov_scale(landscape);
    assert_eq!(land_fov, Fixed::ONE);
    let mut land_cam = camera([Fixed::ZERO; 3]);
    land_cam.scale = land_cam.scale * land_fov;
    let land_half = visible_half(land_cam, landscape);
    assert!(
        land_half[0] >= Fixed::from_int(300) && land_half[1] >= Fixed::from_int(180),
        "landscape mobile visible half too small: {land_half:?}"
    );
    publish_viewport_size(844, 390);
    assert!(
        is_compact(Fixed::from_int(844)),
        "844x390 landscape phone must use compact vertical UI"
    );
    assert!(
        !is_portrait(),
        "844x390 landscape phone must not enter portrait layout"
    );

    // Mobile portrait 390x844 renders at 1x logical grid (390x844) with crisp 1.0
    // voxel scale and wide horizontal dodge room without cropping.
    let portrait = Rect::new(0, 0, 390, 844);
    let fit = resolution_for([390, 844]).fit([390, 844]);
    let scale = fit.integer_scale().unwrap().get();
    assert_eq!(scale, 1, "portrait mobile uses crisp 1x logical grid");
    assert_eq!(fit.pixels(), [390, 844]);
    let port_fov = viewport_fov_scale(portrait);
    assert_eq!(port_fov, Fixed::ONE);
    let mut port_cam = camera([Fixed::ZERO; 3]);
    port_cam.scale = port_cam.scale * port_fov;
    let port_half = visible_half(port_cam, portrait);
    assert!(
        port_half[0] >= Fixed::from_int(190),
        "portrait visible horizontal half should give dodge room: {port_half:?}"
    );
    publish_viewport_size(390, 844);
    assert!(is_compact(Fixed::from_int(390)));
    assert!(
        is_portrait(),
        "390x844 tall phone must activate portrait layout"
    );

    // Very small compact viewports (400x225) still zoom out smoothly via viewport_fov_scale.
    let tiny = Rect::new(0, 0, 400, 225);
    let tiny_fov = viewport_fov_scale(tiny);
    assert!(
        tiny_fov < Fixed::from_ratio(70, 100) && tiny_fov >= Fixed::from_ratio(60, 100),
        "400x225 compact viewport should still zoom out cleanly: {tiny_fov:?}"
    );

    // Restore desktop viewport height for sibling tests on the same thread.
    publish_viewport_size(1280, 720);
}

#[test]
fn shop_safe_inspect_move_sell_melt_and_gamepad_full_coverage() {
    let mut app = App::new(
        FramebufSurface::builder(1280, 720, FLUSH)
            .scale(Fixed::ONE)
            .build(),
    );
    let _clock = mock::install();
    mock::set_ms(100);
    let game = install(&mut app);
    game.set_mode(RunMode::Classic);
    game.start_run();
    game.update(|g| {
        g.skip_cine();
        g.sim.wave = 3;
        g.sim.phase = Phase::Shop;
        g.sim.player.materials = 20;
        g.sim.debt.pct = 30;
        g.sim.weapons.clear();
        g.sim.offers.clear();
        g.sim.player.materials = 500;
        g.sim.offers.push(Offer {
            kind: OfferKind::Weapon(p0nic::data::WeaponId::ShortClub, 1),
            price: 0,
            locked: false,
            sold: false,
        });
        g.sim.offers.push(Offer {
            kind: OfferKind::Weapon(p0nic::data::WeaponId::Missile, 1),
            price: 0,
            locked: false,
            sold: false,
        });
        g.sim.buy(0);
        g.sim.buy(1);
        g.sim.player.materials = 20;
        let _ = g
            .sim
            .grant_middleware(p0nic::data::MiddlewareId::RecurseProxy, 2);
        for _ in 0..16 {
            g.sim.items.push(p0nic::sim::ItemInst {
                def: ItemId::LifeStone,
                tier: 1,
            });
        }
        g.sim.compile_ring();
        g.sim.offers.clear();
        g.sim.offers.push(Offer {
            kind: OfferKind::Item(ItemId::Overclock, 2),
            price: 99,
            locked: false,
            sold: false,
        });
        for _ in 0..3 {
            g.sim.offers.push(Offer {
                kind: OfferKind::Item(ItemId::LifeStone, 1),
                price: 15,
                locked: false,
                sold: false,
            });
        }
    });
    mock::advance_ms(20);
    app.tick();

    // 1. Selecting an owned item NEVER sells or melts it on first click!
    let items_before = game.read(|g| g.sim.items.len());
    game.select_owned_item(0);
    assert_eq!(game.read(|g| g.sim.items.len()), items_before);
    assert_eq!(game.selected_item_index(), Some(0));

    // Explicit melt removes exactly 1 item, reduces debt by 8% (T1), and adds shield.
    let debt_before = game.hud().debt_pct;
    game.melt_selected_item();
    assert_eq!(game.read(|g| g.sim.items.len()), items_before - 1);
    assert_eq!(game.hud().debt_pct, debt_before - 8);

    // Explicit sell removes 1 item and grants exact `item_sell_value` coins.
    let refund = game.read(|g| g.sim.item_sell_value(0));
    let mat_before = game.hud().materials;
    game.select_owned_item(0);
    game.sell_selected_item();
    assert_eq!(game.hud().materials, mat_before + refund);

    // 2. Selecting a 6-Ring slot inspects without accidental swap; move_ring_slot wraps #1 <-> #6!
    game.tap_ring_slot(0);
    let slot0_kind = game.ring_slots()[0].kind;
    game.tap_ring_slot(1);
    assert_eq!(
        game.ring_slots()[0].kind,
        slot0_kind,
        "tapping slot 1 inspects it instead of accidentally swapping with slot 0"
    );
    game.tap_ring_slot(0);
    game.move_ring_slot(-1);
    assert_eq!(game.selected_ring_slot(), Some(5));
    assert_eq!(game.ring_slots()[5].kind, slot0_kind);
    // Wrapping back clockwise restores slot 0 so slot 0 is occupied for step 3!
    game.move_ring_slot(1);
    assert_eq!(game.selected_ring_slot(), Some(0));
    assert_eq!(game.ring_slots()[0].kind, slot0_kind);

    // 3. Gamepad Two-Tab Shop navigation:
    // - Tab 0 (Market): Offers (A Force Ship!) -> Workbench (all 3 inspectable!) -> Route Forks (A selects!).
    // - RB / View switches cleanly to Tab 1 (Loadout): 6-Ring (LB/RB shifts!) -> 2x6 Owned Items Grid
    //   (2D Down Row1->Row2 & Right/Left auto-paging across 12-tile pages!) -> B returns cleanly to Market!
    game.update(|g| {
        g.set_input_mode(InputMode::Gamepad);
        g.set_shop_tab(0);
        g.focus_index = 0;
        let debt_0 = g.sim.debt.pct;
        // Offer 0 costs 99 (> materials), so Gamepad Confirm (A) smart-buys with Tech Debt!
        assert!(g.dispatch_action(UiAction::Confirm));
        assert!(g.sim.offers[0].sold, "Gamepad A should Force Ship offer 0");
        assert!(g.sim.debt.pct > debt_0);

        // Tab 0 Down: Offers (0) -> Workbench (34..=36, all 3 reachable via Left/Right!) -> Route Forks (40..=42)!
        assert!(g.dispatch_action(UiAction::Nav(NavDir::Down)));
        assert_eq!(g.focus_index, p0nic::ui::shop::SHOP_FOCUS_BOX);
        assert!(g.dispatch_action(UiAction::Nav(NavDir::Right)));
        assert_eq!(g.focus_index, p0nic::ui::shop::SHOP_FOCUS_DEBT);
        assert!(g.dispatch_action(UiAction::Nav(NavDir::Right)));
        assert_eq!(g.focus_index, p0nic::ui::shop::SHOP_FOCUS_MERGE);
        assert!(g.dispatch_action(UiAction::Nav(NavDir::Left)));
        assert!(g.dispatch_action(UiAction::Nav(NavDir::Left)));
        assert_eq!(g.focus_index, p0nic::ui::shop::SHOP_FOCUS_BOX);

        // Mouse hover latch clears automatically the instant keyboard/gamepad Nav fires!
        g.set_shop_hover(Some(p0nic::ui::shop::SHOP_FOCUS_MERGE));
        assert!(g.dispatch_action(UiAction::Nav(NavDir::Down)));
        assert_eq!(g.shop_hover().get(), None);
        assert_eq!(g.focus_index, p0nic::ui::shop::SHOP_FOCUS_FORK_BASE);
        assert!(g.dispatch_action(UiAction::Nav(NavDir::Right)));
        assert!(g.dispatch_action(UiAction::Confirm));
        assert_eq!(
            g.selected_fork, 1,
            "Gamepad must select Classic Route Forks on Market tab"
        );

        // RB (TabNext) on Market switches cleanly to Loadout tab focused on 6-Ring slot #1!
        assert!(g.dispatch_action(UiAction::TabNext));
        assert_eq!(g.shop_tab(), 1);
        assert_eq!(g.focus_index, p0nic::ui::circuit::RING_FOCUS_BASE);
        let before = g.ring_slots[0].kind;
        assert!(g.dispatch_action(UiAction::TabNext));
        assert_eq!(g.focus_index, p0nic::ui::circuit::RING_FOCUS_BASE + 1);
        assert_eq!(g.ring_slots[1].kind, before);

        // Down from 6-Ring slot #2 drops into matching col 1 of 2x6 Owned Items Row 1 -> Down drops into Row 2 (+6)!
        assert!(g.dispatch_action(UiAction::Nav(NavDir::Down)));
        assert_eq!(g.focus_index, p0nic::ui::shop::SHOP_FOCUS_ITEM_BASE + 1);
        assert!(g.dispatch_action(UiAction::Nav(NavDir::Down)));
        assert_eq!(g.focus_index, p0nic::ui::shop::SHOP_FOCUS_ITEM_BASE + 7);
        // Step Right from slot 7 across remaining 4 tiles into page 1 automatically (>12 items)!
        assert_eq!(g.item_page, 0);
        for _ in 0..5 {
            assert!(g.dispatch_action(UiAction::Nav(NavDir::Right)));
        }
        assert_eq!(
            g.item_page, 1,
            "Right on last visible tile of 2x6 grid must auto-page to page 1"
        );
        assert_eq!(g.focus_index, p0nic::ui::shop::SHOP_FOCUS_ITEM_BASE);
        // Step Left at page 1 slot 0 turns back to page 0 slot 11!
        assert!(g.dispatch_action(UiAction::Nav(NavDir::Left)));
        assert_eq!(g.item_page, 0);
        assert_eq!(g.focus_index, p0nic::ui::shop::SHOP_FOCUS_ITEM_BASE + 11);

        // Gamepad B (Back) on Loadout pops cleanly back to Market AND restores remembered focus!
        assert!(g.dispatch_action(UiAction::Back));
        assert_eq!(g.shop_tab(), 0);
        assert_eq!(
            g.focus_index,
            p0nic::ui::shop::SHOP_FOCUS_FORK_BASE + 1,
            "Returning to Market restores the player's previous Market focus"
        );
        assert!(
            !g.paused,
            "B on Loadout tab returns to Market without pausing"
        );

        // Rolling a Clearance Box immediately announces the newly gained item via Toast!
        g.sim.player.materials = 100;
        g.buy_clearance_box();
        assert!(
            matches!(g.toasts[0].kind, p0nic::model::ToastKind::ItemGained { .. }),
            "Clearance Box must immediately show ItemGained toast on Market tab"
        );
    });

    // 4. Gamepad in Tower Combat: A interacts with 3D Pedestal, LT toggles Full Floor Map,
    // R3 toggles Manual Aim, and B NEVER accidentally pauses combat!
    game.set_mode(RunMode::Tower);
    game.start_run();
    game.update(|g| {
        g.skip_cine();
        g.set_input_mode(InputMode::Gamepad);
        g.sim.enemies.clear();
        let (cx, cy) = g.sim.tower.rooms[0].center_world();
        g.sim.player.x = cx;
        g.sim.player.y = cy;
        g.sim.spawn_pedestal(
            OfferKind::Item(ItemId::Overclock, 2),
            cx + Fixed::from_int(20),
            cy,
            0,
            0,
            false,
            false,
        );
    });
    mock::advance_ms(20);
    app.tick();
    let count_before = game.read(|g| g.sim.items.len());
    game.update(|g| {
        assert!(g.dispatch_action(UiAction::InteractPrimary));
        assert_eq!(
            g.sim.items.len(),
            count_before + 1,
            "Gamepad A claims 3D Pedestal"
        );
        assert!(g.dispatch_action(UiAction::ToggleFullMap));
        assert!(g.full_map_open, "Gamepad LT opens Tower Full Floor Map");
        assert!(g.dispatch_action(UiAction::Back));
        assert!(
            !g.full_map_open && !g.paused,
            "Gamepad B closes map without pausing"
        );
        assert!(g.dispatch_action(UiAction::ToggleAim));
        assert_eq!(g.sim.active.aim_mode, p0nic::sim::AimMode::Manual);
        assert!(g.dispatch_action(UiAction::InteractTertiary));
        assert!(
            !g.paused,
            "Gamepad B in combat must never accidentally pause"
        );
    });
}

#[test]
fn combat_b_dashes_except_while_closing_stats_or_choosing_a_rift() {
    use p0nic::model::ContextPrompt;
    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::headless(1280, 720);
    let game = install(&mut app);
    game.set_mode(RunMode::Classic);
    game.start_run();
    let mut pad = GamepadDriver::default();
    let (_, _, _, edges) = pad.apply(
        GamepadSnapshot {
            connected: true,
            buttons: btn::B,
            ..Default::default()
        },
        16,
        true,
    );
    let action = edges.iter().next().expect("one B press");
    game.update(|g| {
        g.set_input_mode(InputMode::Gamepad);
        g.skip_cine();
        g.toggle_stats();
        assert!(g.dispatch_action(action));
        assert!(!g.stats_panel && g.sim.dash.cooldown.is_zero());
        g.hud.context_prompt = ContextPrompt::GlitchRift {
            can_nasdaq: true,
            can_void_404: true,
            can_prod_b2: true,
        };
        assert!(g.dispatch_action(action));
        assert!(g.sim.dash.cooldown.is_zero());
        g.hud.context_prompt = ContextPrompt::None;
        assert!(g.dispatch_action(action));
        assert!(g.sim.dash.cooldown.is_positive());
        assert!(!g.paused);
    });
}

#[test]
fn deterministic_toasts_and_surface_reactions_fire_cleanly() {
    let mut app = App::new(
        FramebufSurface::builder(1280, 720, FLUSH)
            .scale(Fixed::ONE)
            .build(),
    );
    let _clock = mock::install();
    mock::set_ms(100);
    let game = install(&mut app);
    game.set_mode(RunMode::Classic);
    game.start_run();
    game.update(|g| {
        g.skip_cine();
        g.sim.enemies.clear();
        let (px, py) = (g.sim.player.x, g.sim.player.y);
        // Trigger Coffee + Cryo -> Iced Americano fusion right under the player!
        g.sim
            .spawn_surface(p0nic::sim::SurfaceKind::Coffee, px, py, Fixed::from_int(80));
        g.sim
            .spawn_surface(p0nic::sim::SurfaceKind::Cryo, px, py, Fixed::from_int(80));
    });
    mock::advance_ms(20);
    app.tick();
    assert_ne!(
        game.hud().surface_buffs & p0nic::model::SURFACE_BUFF_AMERICANO,
        0,
        "standing on fused Iced Americano must expose HUD surface buff bit"
    );
    assert!(
        game.toasts().iter().any(|t| t.kind
            == p0nic::model::ToastKind::SurfaceReaction(
                p0nic::sim::ElementReactionKind::IcedAmericano
            )),
        "Coffee+Cryo fusion must emit deterministic IcedAmericano toast: {:?}",
        game.toasts()
    );
}

#[cfg(feature = "desktop")]
#[test]
fn fullscreen_keys_toggle_once_without_confirming_the_menu() {
    use mirui::input::event::input::KeyModifiers;
    use p0nic::settings::take_fullscreen_toggle;

    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::new(
        FramebufSurface::builder(400, 225, FLUSH)
            .scale(Fixed::ONE)
            .build(),
    );
    let game = install(&mut app);
    app.add_system(sim_input_system::system());
    app.tick();
    press(&mut app, PhysicalKey::F11);
    assert!(take_fullscreen_toggle());
    assert!(!take_fullscreen_toggle());
    let enter = |pressed, repeat| InputEvent::Key {
        physical: Some(PhysicalKey::Enter),
        code: 13,
        pressed,
        modifiers: Some(KeyModifiers {
            alt: true,
            ..Default::default()
        }),
        repeat: Some(repeat),
    };
    app.add_resource(SimulatedInput::new(vec![
        SimCommand::at(0, enter(true, false)),
        SimCommand::at(0, enter(true, true)),
        SimCommand::at(0, enter(false, false)),
    ]));
    app.tick();
    assert!(take_fullscreen_toggle());
    assert_eq!(game.screen(), Screen::Title);
}

#[test]
fn compact_loadout_keeps_six_slots_and_a_separate_inspector_after_paging() {
    use mirui::ui::{ComputedRect, widgets::Text};
    use p0nic::view::menu::CardSlot;

    let _clock = mock::install();
    for (width, height) in [(548, 278), (360, 680), (570, 227), (400, 225)] {
        mock::set_ms(10);
        let mut app = App::new(
            FramebufSurface::builder(width, height, FLUSH)
                .scale(Fixed::ONE)
                .build(),
        );
        let game = install(&mut app);
        app.add_system(sim_input_system::system());
        game.start_run();
        game.update(|g| {
            g.skip_cine();
            g.set_input_mode(InputMode::Touch);
            g.sim.phase = Phase::Shop;
            g.sim.items.clear();
            if width == 400 {
                use p0nic::data::MiddlewareId::*;
                for id in [RecurseProxy, EventLoop, EspressoPump] {
                    assert!(g.sim.grant_middleware(id, 2));
                }
            }
            for _ in 0..7 {
                g.sim.items.push(p0nic::sim::ItemInst {
                    def: ItemId::LifeStone,
                    tier: 1,
                });
            }
        });
        app.tick();
        game.switch_shop_tab(1);
        game.tap_ring_slot(0);
        for gear in [false, true] {
            if gear {
                game.select_owned_item(6);
            }
            for _ in 0..3 {
                mock::advance_ms(100);
                app.tick();
                app.render().unwrap();
            }
            let rect = |e| {
                app.world
                    .get::<ComputedRect>(e)
                    .map(|r| r.0)
                    .filter(|r| r.w > Fixed::ZERO && r.h > Fixed::ZERO)
            };
            let mut board = app
                .world
                .query::<CardSlot>()
                .iter()
                .filter(|(_, card)| game.read(|g| (card.live)(g)))
                .filter_map(|(e, card)| Some((card.slot, rect(e)?)))
                .collect::<Vec<_>>();
            board.sort_by_key(|c| c.0);
            assert_eq!(board.len(), 6, "{width}x{height}");
            let detail = app
                .world
                .query::<Text>()
                .iter()
                .find_map(|(e, t)| {
                    let label = t.resolve(None);
                    (if gear {
                        label == "2 / 2"
                    } else {
                        label.starts_with("#1 ") && label.contains(" T")
                    })
                    .then(|| rect(e))
                    .flatten()
                })
                .expect("visible inspector heading or current gear page");
            for (i, &(slot, r)) in board.iter().enumerate() {
                assert_eq!(slot as usize, i);
                assert!(
                    r.x >= Fixed::ZERO
                        && r.y >= Fixed::ZERO
                        && r.x + r.w <= Fixed::from(width)
                        && r.y + r.h <= Fixed::from(height)
                );
                assert!(r.h >= Fixed::from_int(32));
                if i % 2 == 1 {
                    let left = board[i - 1].1;
                    assert!(left.x + left.w < r.x);
                }
                if i >= 2 {
                    let above = board[i - 2].1;
                    assert!(above.y + above.h < r.y);
                }
                assert!(r.x + r.w < detail.x || r.y + r.h < detail.y);
            }
            if width == 400 && !gear {
                use mirui::input::event::{
                    input::PointerKind,
                    scroll::{ScrollBounds, ScrollOffset},
                };
                let (e, r) = app
                    .world
                    .query::<ScrollBounds>()
                    .iter()
                    .find_map(|(e, b)| {
                        (b.max_y > Fixed::ZERO && rect(e)?.x >= detail.x - Fixed::from_int(8))
                            .then_some((e, rect(e)?))
                    })
                    .expect("a long list of links can scroll within the inspector");
                let x = r.x + r.w / 2;
                let y = r.y + r.h - Fixed::from_int(6);
                let kind = PointerKind::Touch;
                for event in [
                    InputEvent::PointerDown {
                        kind,
                        id: 0,
                        x,
                        y,
                        button: mirui::input::event::input::PointerButton::Primary,
                    },
                    InputEvent::PointerMove {
                        kind,
                        id: 0,
                        x,
                        y: y - Fixed::from_int(15),
                    },
                    InputEvent::PointerMove {
                        kind,
                        id: 0,
                        x,
                        y: y - Fixed::from_int(35),
                    },
                    InputEvent::PointerUp {
                        kind,
                        id: 0,
                        x,
                        y: y - Fixed::from_int(35),
                        button: mirui::input::event::input::PointerButton::Primary,
                    },
                ] {
                    app.add_resource(SimulatedInput::new(vec![SimCommand::at(0, event)]));
                    mock::advance_ms(16);
                    app.tick();
                    app.render().unwrap();
                }
                assert!(app.world.get::<ScrollOffset>(e).unwrap().y > Fixed::ZERO);
                assert_eq!(game.selected_ring_slot(), Some(0));
            }
        }
    }
}

#[test]
fn route_picker_keeps_shop_shortcuts_isolated_and_commits_only_on_confirm() {
    use p0nic::sim::RouteForkKind::*;
    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::headless(710, 369);
    let game = install(&mut app);
    app.add_system(sim_input_system::system());
    game.set_mode(RunMode::Classic);
    game.start_run();
    game.update(|g| {
        g.skip_cine();
        g.sim.phase = Phase::Shop;
        g.sim.route_fork.choices = [StandardSprint, EliteBounty, PantryIncident];
        g.sim.offers = vec![
            Offer {
                kind: OfferKind::Item(ItemId::LifeStone, 1),
                price: 10,
                locked: false,
                sold: false,
            };
            4
        ];
        g.sim.player.materials = 200;
    });
    mock::advance_ms(32);
    app.tick();
    game.select_route_fork(1);
    press(&mut app, PhysicalKey::Enter);
    assert_eq!(game.route_picker(), Some(1));
    for key in [
        PhysicalKey::KeyR,
        PhysicalKey::KeyL,
        PhysicalKey::Digit4,
        PhysicalKey::Tab,
    ] {
        press(&mut app, key);
    }
    assert_eq!(game.route_picker(), Some(1));
    assert_eq!(game.hud().materials, 200);
    assert_eq!(game.read(|g| g.sim.reroll_count), 0);
    assert_eq!(game.shop_tab(), 0);
    press(&mut app, PhysicalKey::ArrowRight);
    assert_eq!(game.route_picker(), Some(2));
    press(&mut app, PhysicalKey::Escape);
    assert!(!game.paused());
    assert_eq!(game.route_picker(), None);
    assert_eq!(game.selected_fork(), 1);
    assert_eq!(game.hud().wave, 1);

    game.update(|g| {
        g.set_input_mode(InputMode::Gamepad);
        g.focus_index = 5;
        assert!(g.dispatch_action(UiAction::Confirm));
        assert_eq!(g.route_picker, Some(1));
        assert!(g.dispatch_action(UiAction::Nav(NavDir::Right)));
        assert!(g.dispatch_action(UiAction::Confirm));
        assert_eq!(g.sim.route_fork.active, PantryIncident);
        assert_eq!(g.sim.phase, Phase::Arena);
        assert_eq!(g.sim.wave, 2);
        assert!(g.hud.route.is_some());
        assert!(g.route_picker.is_none());

        g.sim.phase = Phase::Shop;
        g.sim.wave = 4;
        g.request_next_wave();
        assert_eq!(g.sim.phase, Phase::Arena);
        assert_eq!(g.sim.wave, 5);
        assert!(g.hud.route.is_none());
        assert!(g.route_picker.is_none());
    });
}

#[test]
fn route_cards_fit_in_both_orientations_and_touch_starts_the_tapped_contract() {
    use mirui::input::event::input::PointerKind;
    use mirui::ui::{ComputedRect, widgets::Text};
    use p0nic::i18n::{self, Lang};
    use p0nic::sim::RouteForkKind::*;
    use p0nic::view::menu::CardSlot;
    let _clock = mock::install();
    for (width, height, lang) in [
        (400, 225, Lang::Zh),
        (710, 369, Lang::En),
        (390, 758, Lang::En),
        (632, 326, Lang::Zh),
        (320, 568, Lang::Zh),
        (1280, 720, Lang::En),
    ] {
        mock::set_ms(0);
        let mut app = App::new(
            FramebufSurface::builder(width, height, FLUSH)
                .scale(Fixed::ONE)
                .build(),
        );
        let game = install(&mut app);
        app.add_system(sim_input_system::system());
        game.set_mode(RunMode::Classic);
        game.start_run();
        game.update(|g| {
            g.skip_cine();
            g.set_lang(lang);
            g.set_input_mode(InputMode::Touch);
            g.sim.phase = Phase::Shop;
            g.sim.route_fork.choices = [StandardSprint, EliteBounty, CapitalGamble];
        });
        mock::advance_ms(33);
        app.tick();
        game.request_next_wave();
        for _ in 0..4 {
            mock::advance_ms(32);
            app.tick();
            app.render().unwrap();
        }
        let rect = |e| app.world.get::<ComputedRect>(e).map(|c| c.0);
        let mut cards = app
            .world
            .query::<CardSlot>()
            .iter()
            .filter(|(_, c)| game.read(|g| (c.live)(g)))
            .map(|(e, c)| (c.slot, rect(e).unwrap()))
            .collect::<Vec<_>>();
        cards.sort_by_key(|(slot, _)| *slot);
        assert_eq!(cards.len(), 3);
        let titles = [
            i18n::FORK_SPRINT_NAME,
            i18n::FORK_BOUNTY_NAME,
            i18n::FORK_GAMBLE_NAME,
        ];
        for (i, &(slot, r)) in cards.iter().enumerate() {
            assert_eq!(slot as usize, i);
            assert!(r.x >= Fixed::ZERO && r.x + r.w <= Fixed::from(width));
            assert!(r.y >= Fixed::ZERO && r.y + r.h <= Fixed::from(height));
            assert!(r.h >= Fixed::from_int(44));
            if i != 0 {
                let prev = cards[i - 1].1;
                assert!(prev.x + prev.w < r.x || prev.y + prev.h < r.y);
            }
            let title = titles[i].pick(lang.locale());
            let visible = app
                .world
                .query::<Text>()
                .iter()
                .filter(|(_, text)| text.resolve(None) == title)
                .filter_map(|(e, _)| rect(e))
                .any(|t| {
                    t.w > Fixed::ZERO
                        && t.h > Fixed::ZERO
                        && t.x >= r.x
                        && t.x + t.w <= r.x + r.w
                        && t.y >= r.y
                        && t.y + t.h <= r.y + r.h
                });
            assert!(visible, "{width}x{height} missing title {title} in {r:?}");
        }
        let r = cards[2].1;
        let (x, y) = (r.x + r.w / 2, r.y + r.h / 2);
        let kind = PointerKind::Touch;
        for event in [
            InputEvent::PointerDown {
                kind,
                id: 0,
                x,
                y,
                button: mirui::input::event::input::PointerButton::Primary,
            },
            InputEvent::PointerUp {
                kind,
                id: 0,
                x,
                y,
                button: mirui::input::event::input::PointerButton::Primary,
            },
        ] {
            app.add_resource(SimulatedInput::new(vec![SimCommand::at(0, event)]));
            mock::advance_ms(16);
            app.tick();
            app.render().unwrap();
        }
        assert_eq!(game.hud().phase, Phase::Arena, "{width}x{height}");
        assert_eq!(game.hud().wave, 2);
        assert_eq!(game.read(|g| g.sim.route_fork.active), CapitalGamble);
    }
}

#[test]
fn simultaneous_bosses_keep_the_nameplate_hit_camera_and_surviving_hp_bar_in_sync() {
    use p0nic::model::Cine;
    use p0nic::sim::RouteForkKind::*;
    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::headless(400, 225);
    let game = install(&mut app);
    game.set_mode(RunMode::Classic);
    game.start_run();
    game.update(|g| {
        g.skip_cine();
        g.sim.phase = Phase::Shop;
        g.sim.wave = 10;
        g.sim.route_fork.choices = [StandardSprint, EliteBounty, DoubleTrouble];
    });
    mock::advance_ms(32);
    app.tick();
    game.request_next_wave();
    game.start_route(2);
    mock::advance_ms(33);
    app.tick();
    let (primary, partner, first_kind) = game.read(|g| {
        let [first, second] = g.sim.route_fork.double_uids;
        let boss = g.sim.enemies.iter().find(|e| e.uid == first).unwrap();
        let kind = boss.kind;
        assert_eq!(g.sim.boss_uid, Some(first));
        assert!(matches!(g.cine, Cine::BossIntro { boss, .. } if boss == kind));
        assert_eq!(g.cine_focus(), Some([boss.x, boss.y]));
        (first, second, kind)
    });
    game.update(|g| assert!(g.skip_cine()));
    for _ in 0..24 {
        mock::advance_ms(33);
        app.tick();
    }
    game.update(|g| {
        let boss = g.sim.enemies.iter_mut().find(|e| e.uid == primary).unwrap();
        boss.hp = Fixed::ZERO;
        boss.chill = Fixed::ONE;
    });
    let death = game.read(|g| {
        let boss = g.sim.enemies.iter().find(|e| e.uid == primary).unwrap();
        [boss.x, boss.y]
    });
    mock::advance_ms(33);
    app.tick();
    game.read(|g| {
        assert_eq!(g.sim.boss_uid, Some(partner));
        assert_eq!(g.cine, Cine::BossDeath { boss: first_kind });
        let [x, y] = g.cine_focus().unwrap();
        // A final sim step can move the boss a few units before reaping.
        assert!((x - death[0]).abs() < Fixed::from_int(12));
        assert!((y - death[1]).abs() < Fixed::from_int(12));
    });
}

#[test]
fn audit_countdown_and_receipt_track_the_real_encounter_on_both_layouts() {
    use mirui::ui::{ComputedRect, widgets::Text};
    use p0nic::i18n::Lang;
    use p0nic::model::{AuditReward, Cine};

    let _clock = mock::install();
    for (width, height) in [(400, 225), (1280, 720)] {
        mock::set_ms(0);
        let mut app = App::headless(width, height);
        let game = install(&mut app);
        game.set_mode(RunMode::Classic);
        game.start_run();
        game.update(|g| {
            g.skip_cine();
            g.set_lang(Lang::En);
            if width < 500 {
                g.set_input_mode(InputMode::Touch);
            }
            g.sim.add_tech_debt(100, false);
            g.sim.player.invuln = Fixed::from_int(16);
            g.sim.weapons[0].cooldown = Fixed::from_int(12);
        });
        let frames = |app: &mut App<_, _>, n: usize| {
            for _ in 0..n {
                mock::advance_ms(32);
                app.tick();
            }
        };
        let visible = |app: &App<_, _>, name: &str| {
            app.world.query::<Text>().iter().any(|(e, t)| {
                // Child rectangles can survive a parent becoming hidden.
                t.resolve(None).contains(name)
                    && !mirui::ui::branch::is_hidden_in_tree(&app.world, e)
                    && app.world.get::<ComputedRect>(e).is_some_and(|c| {
                        let r = c.0;
                        r.w > Fixed::ZERO
                            && r.h > Fixed::ZERO
                            && r.x >= Fixed::ZERO
                            && r.y >= Fixed::ZERO
                            && r.x + r.w <= Fixed::from(width)
                            && r.y + r.h <= Fixed::from(height)
                    })
            })
        };
        let touch_dash_visible = |app: &App<_, _>| {
            app.world
                .query::<p0nic::ui::touch_hud::TouchHudButton>()
                .iter()
                .any(|(e, b)| {
                    b.role == p0nic::ui::touch_hud::TouchHudRole::Dash
                        && !mirui::ui::branch::is_hidden_in_tree(&app.world, e)
                        && app.world.get::<ComputedRect>(e).is_some_and(|c| {
                            let r = c.0;
                            r.w > Fixed::ZERO
                                && r.h > Fixed::ZERO
                                && r.x >= Fixed::ZERO
                                && r.y >= Fixed::ZERO
                                && r.x + r.w <= Fixed::from(width)
                                && r.y + r.h <= Fixed::from(height)
                        })
                })
        };
        frames(&mut app, 8);
        if width < 500 {
            assert!(touch_dash_visible(&app));
        }
        for sec in [3, 2, 1] {
            assert_eq!(game.hud().collector_eta, Some(sec));
            assert!(
                visible(&app, &format!("Audit {sec}s")),
                "{width}x{height}: audit {sec}"
            );
            frames(&mut app, 32);
        }
        assert!(game.hud().boss_is_collector);
        assert_eq!(game.hud().collector_eta, None);
        assert!(!visible(&app, "Audit 1s"));
        assert!(game.read(|g| matches!(g.cine, Cine::BossIntro { .. })));
        if width < 500 {
            assert!(!touch_dash_visible(&app));
        }
        game.update(|g| {
            g.skip_cine();
        });
        frames(&mut app, 35);
        if width < 500 {
            assert!(touch_dash_visible(&app));
        }
        assert!(visible(
            &app,
            if width < 500 { "Audit" } else { "Seal Rain" }
        ));
        game.update(|g| {
            g.sim.boss_arena.locked_ring_slot = Some(0);
            g.sim.boss_arena.locked_slot_timer = Fixed::from_int(3);
        });
        frames(&mut app, 4);
        assert!(
            game.read(|g| g.ring_slots[0].locked),
            "{width}x{height} locked ring slot"
        );
        assert!(
            !visible(&app, "Hit drone"),
            "{width}x{height} must not render tutorial instruction text"
        );
        game.update(|g| {
            let uid = g.sim.boss_uid.unwrap();
            g.sim.enemies.iter_mut().find(|e| e.uid == uid).unwrap().hp = Fixed::ZERO;
        });
        frames(&mut app, 10);
        game.read(|g| {
            assert!(matches!(g.cine, Cine::BossDeath { .. }));
            assert_eq!(g.sim.debt.pct, 0);
            assert_eq!(g.sim.debt.collectors_defeated, 1);
            let item = g.sim.items.last().unwrap();
            assert_eq!(item.tier, 4);
            assert_eq!(item.def, p0nic::data::ItemId::Disclaimer);
            assert_eq!(g.audit_reward, Some(AuditReward::Item(item.def)));
            assert_eq!(g.items.as_ref(), g.sim.items.as_slice());
        });
        assert!(visible(&app, "DEBT CLEARED"));
        if width < 500 {
            assert!(!visible(&app, "Dash"));
        }
        assert!(visible(&app, "T4  ·"));
        frames(&mut app, 86);
        assert_eq!(game.audit_reward(), None);
        assert!(!visible(&app, "DEBT CLEARED"));
        if width < 500 {
            assert!(touch_dash_visible(&app));
        }
    }
}

#[test]
fn passing_a_level_consumes_one_roll_and_keeps_the_grid_inside_the_screen() {
    use mirui::input::event::input::PointerKind;
    use mirui::ui::{ComputedRect, widgets::Text};
    use p0nic::i18n::Lang;
    use p0nic::view::menu::CardSlot;
    let _clock = mock::install();
    for (width, height, lang, columns) in [
        (320, 240, Lang::En, 2),
        (400, 225, Lang::Zh, 2),
        (390, 758, Lang::Zh, 1),
        (710, 363, Lang::En, 2),
        (834, 540, Lang::En, 2),
        (1280, 720, Lang::Zh, 4),
    ] {
        mock::set_ms(0);
        let mut app = App::new(
            FramebufSurface::builder(width, height, FLUSH)
                .scale(Fixed::ONE)
                .build(),
        );
        let game = install(&mut app);
        app.add_system(sim_input_system::system());
        game.set_mode(RunMode::Classic);
        game.start_run();
        game.update(|g| {
            g.skip_cine();
            g.set_lang(lang);
            g.set_input_mode(InputMode::Touch);
            g.sim.wave_time = g.sim.wave_len;
            g.sim.pending_levelups = 4;
        });
        // Countdown ends, the wave resolves, then the four cards deal in.
        for _ in 0..46 {
            mock::advance_ms(32);
            app.tick();
        }
        app.render().unwrap();
        assert_eq!(game.hud().phase, Phase::LevelUp);
        let baseline = game.read(|g| (g.sim.stats, g.sim.weapons.len()));
        let rect = |e| app.world.get::<ComputedRect>(e).map(|r| r.0);
        let mut cards = app
            .world
            .query::<CardSlot>()
            .iter()
            .filter(|(_, c)| game.read(|g| (c.live)(g)))
            .map(|(e, c)| (c.slot, rect(e).unwrap()))
            .collect::<Vec<_>>();
        cards.sort_by_key(|c| c.0);
        assert_eq!(cards.len(), 4);
        let button = app
            .world
            .query::<Text>()
            .iter()
            .find(|(_, t)| matches!(t.resolve(None).as_ref(), "放弃本次" | "Pass once"))
            .and_then(|(e, _)| rect(e))
            .expect("touch pass action");
        assert!(
            button.x >= Fixed::ZERO
                && button.x + button.w <= Fixed::from(width)
                && button.y >= Fixed::ZERO
        );
        for (i, (_, r)) in cards.iter().enumerate() {
            assert!(
                r.x >= Fixed::ZERO && r.x + r.w <= Fixed::from(width),
                "{width}x{height} {r:?}"
            );
            assert!(
                r.y >= button.y + button.h && r.y + r.h <= Fixed::from(height),
                "{width}x{height} {r:?} vs {button:?}"
            );
            assert_eq!(
                i < columns,
                r.y == cards[0].1.y,
                "{width}x{height} {cards:?}"
            );
            for (_, other) in &cards[..i] {
                assert!(r.x >= other.x + other.w || r.y >= other.y + other.h);
            }
        }
        let (x, y) = (button.x + button.w / 2, button.y + button.h / 2);
        let kind = PointerKind::Touch;
        for event in [
            InputEvent::PointerDown {
                kind,
                id: 0,
                x,
                y,
                button: mirui::input::event::input::PointerButton::Primary,
            },
            InputEvent::PointerUp {
                kind,
                id: 0,
                x,
                y,
                button: mirui::input::event::input::PointerButton::Primary,
            },
        ] {
            app.add_resource(SimulatedInput::new(vec![SimCommand::at(0, event)]));
            mock::advance_ms(16);
            app.tick();
            app.render().unwrap();
        }
        assert_eq!(game.read(|g| g.sim.pending_levelups), 3);
        press(&mut app, PhysicalKey::KeyL);
        assert_eq!(game.read(|g| g.sim.pending_levelups), 2);
        let mut driver = GamepadDriver::default();
        let (_, _, _, actions) = driver.apply(
            GamepadSnapshot {
                connected: true,
                buttons: btn::Y,
                ..Default::default()
            },
            100,
            false,
        );
        game.update(|g| {
            g.set_input_mode(InputMode::Gamepad);
            g.set_focus_index(0);
            assert!(g.dispatch_action(UiAction::Nav(NavDir::Down)));
            assert_eq!(g.focus_index, if columns == 2 { 2 } else { 1 });
            for action in actions.iter() {
                assert!(g.dispatch_action(action));
            }
        });
        assert_eq!(game.read(|g| g.sim.pending_levelups), 1);
        assert_eq!(game.read(|g| (g.sim.stats, g.sim.weapons.len())), baseline);
        press(&mut app, PhysicalKey::Digit1);
        assert_eq!(game.hud().phase, Phase::Shop);
        assert_eq!(game.read(|g| g.sim.pending_levelups), 0);
    }
}

#[test]
fn a_tower_finish_reports_the_floor_without_inflating_classic_bests() {
    use mirui::ui::{ComputedRect, widgets::Text};
    use p0nic::i18n::Lang;
    let _clock = mock::install();
    for (width, height, floor, badge) in [
        (1280, 720, 4, "4F"),
        (710, 363, 6, "404"),
        (390, 758, 7, "B2"),
    ] {
        mock::set_ms(0);
        let mut app = App::headless(width, height);
        let game = install(&mut app);
        game.set_mode(RunMode::Tower);
        game.start_run();
        game.update(|g| {
            g.skip_cine();
            g.set_lang(Lang::En);
            g.sim.enter_tower_floor(floor, 0);
            g.sim.add_tech_debt(79, false);
            g.sim.reduce_tech_debt(100);
            g.sim.tower.elevator_ready = true;
            assert!(g.sim.take_tower_elevator(false));
        });
        for _ in 0..26 {
            mock::advance_ms(32);
            app.tick();
        }
        app.render().unwrap();
        assert_eq!(game.screen(), Screen::Results);
        game.read(|g| {
            assert_eq!(g.save.best_waves()[g.sim.config.character as usize], 0);
            assert_eq!(g.sim.meta.best_wave, 0);
            assert_eq!(g.sim.meta.tower_best_floor, floor);
            assert_eq!(g.sim.meta.max_debt_survived, 79);
            assert_eq!(g.save.victories(), 1);
        });
        let shown = |needle: &str| {
            app.world.query::<Text>().iter().any(|(e, t)| {
                t.resolve(None).contains(needle)
                    && app
                        .world
                        .get::<ComputedRect>(e)
                        .is_some_and(|r| r.0.w > Fixed::ZERO && r.0.h > Fixed::ZERO)
            })
        };
        assert!(shown(badge), "{width}x{height} missing {badge}");
        assert!(shown("Peak 79%"), "{width}x{height} missing debt peak");
    }
}

#[test]
fn paging_a_loadout_moves_inspection_and_the_next_trade_together() {
    use p0nic::sim::ItemInst;
    use p0nic::ui::shop::{ITEMS_PER_PAGE_COMPACT, ITEMS_PER_PAGE_WIDE, SHOP_FOCUS_ITEM_BASE};
    let _clock = mock::install();
    mock::set_ms(0);
    for (width, height, per) in [
        (1280, 720, ITEMS_PER_PAGE_WIDE),
        (390, 758, ITEMS_PER_PAGE_COMPACT),
        (710, 363, ITEMS_PER_PAGE_COMPACT),
    ] {
        let mut app = App::headless(width, height);
        let game = install(&mut app);
        game.set_mode(RunMode::Classic);
        game.start_run();
        game.update(|g| {
            g.skip_cine();
            g.set_input_mode(InputMode::Gamepad);
            g.sim.phase = Phase::Shop;
            g.sim.debt.pct = 50;
            g.sim.items = vec![
                ItemInst {
                    def: ItemId::LifeStone,
                    tier: 1
                };
                2 * per
            ];
            g.sim.items[per + 3] = ItemInst {
                def: ItemId::Overclock,
                tier: 4,
            };
            g.sim.items.push(ItemInst {
                def: ItemId::Magnet,
                tier: 3,
            });
        });
        for _ in 0..4 {
            mock::advance_ms(20);
            app.tick();
        }
        game.switch_shop_tab(1);
        game.select_owned_item(3);
        let before = game.items();
        assert_eq!(before.len(), 2 * per + 1);
        game.update(|g| {
            assert!(g.dispatch_action(UiAction::PageNext));
            assert_eq!(g.selected_item_index, Some(per + 3));
            assert_eq!(
                g.focus_index,
                SHOP_FOCUS_ITEM_BASE + ((per + 3) % ITEMS_PER_PAGE_WIDE) as u8
            );
            assert!(g.dispatch_action(UiAction::TabNext));
            assert_eq!(g.selected_item_index, Some(2 * per));
            assert!(g.dispatch_action(UiAction::Secondary));
            assert!(g.sim.items.iter().all(|it| it.def != ItemId::Magnet));
            assert_eq!(g.selected_item_index, Some(2 * per - 1));
            g.select_owned_item(3);
            assert!(g.dispatch_action(UiAction::PageNext));
            assert!(g.dispatch_action(UiAction::Reroll));
            assert_eq!(g.sim.debt.pct, 35, "{width}x{height}");
            assert!(g.sim.items.iter().all(|it| it.def == ItemId::LifeStone));
        });
        assert_eq!(game.items().len(), 2 * per - 1);
        assert_eq!(before.len(), 2 * per + 1);
        // Replacing an item at capacity can change its identity, but not length.
        game.update(|g| {
            g.sim.items[3] = ItemInst {
                def: ItemId::Magnet,
                tier: 4,
            }
        });
        mock::advance_ms(32);
        app.tick();
        assert_eq!(game.items()[3].def, ItemId::Magnet);
        assert_eq!(game.items()[3].tier, 4);
    }
}

#[test]
fn shop_controls_stay_inside_windows_between_phone_and_full_desktop() {
    use mirui::ui::{ComputedRect, branch::is_hidden_in_tree, widgets::Text};
    use p0nic::{i18n::Lang, ui::shop::ShopHoverTarget, view::menu::CardSlot};
    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::headless(1280, 720);
    let game = install(&mut app);
    game.set_mode(RunMode::Classic);
    game.start_run();
    game.update(|g| {
        g.skip_cine();
        g.set_input_mode(InputMode::Touch);
        g.set_lang(Lang::En);
        g.sim.phase = Phase::Shop;
        g.sim.player.materials = 1127;
        g.sim.offers = vec![
            Offer {
                kind: OfferKind::Item(ItemId::LifeStone, 1),
                price: 123,
                locked: false,
                sold: false
            };
            4
        ];
        g.sim.items = vec![
            p0nic::sim::ItemInst {
                def: ItemId::Magnet,
                tier: 2
            };
            67
        ];
    });
    for (w, h) in [
        (1280, 720),
        (1080, 640),
        (1080, 580),
        (1080, 640),
        (1024, 642),
        (960, 720),
        (834, 540),
        (568, 540),
        (710, 363),
        (548, 278),
        (390, 758),
        (320, 240),
        (400, 225),
        (1280, 720),
    ] {
        app.resize(w, h);
        for tab in [0, 1] {
            game.switch_shop_tab(tab);
            if tab == 1 {
                game.select_owned_item(66);
            }
            for _ in 0..6 {
                mock::advance_ms(100);
                app.tick();
            }
            app.render().unwrap();
            let bounds = |e| {
                let r = app.world.get::<ComputedRect>(e)?.0;
                if is_hidden_in_tree(&app.world, e) || r.w <= Fixed::ZERO || r.h <= Fixed::ZERO {
                    return None;
                }
                assert!(
                    r.x >= Fixed::ZERO
                        && r.y >= Fixed::ZERO
                        && r.x + r.w <= Fixed::from(w)
                        && r.y + r.h <= Fixed::from(h),
                    "{w}x{h} tab {tab}: {r:?}"
                );
                Some(r)
            };
            let mut targets = app
                .world
                .query::<ShopHoverTarget>()
                .iter()
                .filter(|(_, t)| t.focus < 4)
                .filter_map(|(e, t)| Some((t.focus, bounds(e)?)))
                .collect::<Vec<_>>();
            targets.sort_by_key(|t| t.0);
            assert_eq!(
                targets.len(),
                if tab == 0 { 4 } else { 0 },
                "{w}x{h} tab {tab}"
            );
            let label = |name: &str| {
                app.world
                    .query::<Text>()
                    .iter()
                    .filter(|(_, t)| t.resolve(None) == name)
                    .find_map(|(e, _)| bounds(e))
                    .unwrap_or_else(|| panic!("{w}x{h} tab {tab}: missing {name}"))
            };
            let header = label("Loadout");
            let next = label("Pick route");
            assert!(header.y + header.h <= next.y, "{w}x{h}");
            for (i, (_, r)) in targets.iter().enumerate() {
                assert!(
                    r.y >= header.y + header.h && r.y + r.h <= next.y,
                    "{w}x{h}: {r:?}"
                );
                for (_, prev) in &targets[..i] {
                    assert!(r.x >= prev.x + prev.w || r.y >= prev.y + prev.h);
                }
            }
            if tab == 1 && (w < 1080 || h < 640) {
                let cards = app
                    .world
                    .query::<CardSlot>()
                    .iter()
                    .filter(|(_, c)| game.read(|g| (c.live)(g)))
                    .filter_map(|(e, _)| bounds(e))
                    .collect::<Vec<_>>();
                assert_eq!(cards.len(), 6, "{w}x{h}: {cards:?}");
                assert!(
                    cards
                        .iter()
                        .all(|r| r.y >= header.y + header.h && r.y + r.h <= next.y)
                );
                label("12 / 12");
                let name = p0nic::data::item_transform_tag(ItemId::Magnet)
                    .expect("Magnet carries CapitalDebt set tag")
                    .def()
                    .name
                    .0;
                assert!(
                    app.world.query::<Text>().iter().any(|(e, t)| {
                        !is_hidden_in_tree(&app.world, e)
                            && t.resolve(None).starts_with(name)
                            && t.resolve(None).contains("/3\n")
                    }),
                    "{w}x{h} missing set breakdown"
                );
            }
        }
    }
}

#[test]
fn recycled_box_does_not_announce_or_select_the_last_owned_item() {
    use p0nic::{
        data::CharacterId,
        model::ToastKind,
        sim::{ItemInst, TAINTED_ARCHITECT_ITEM_CAP},
    };
    let _clock = mock::install();
    mock::set_ms(100);
    let mut app = App::headless(710, 363);
    let game = install(&mut app);
    game.set_mode(RunMode::Classic);
    game.start_run();
    game.update(|g| {
        g.skip_cine();
        g.sim.config.character = CharacterId::Ranger;
        g.sim.tainted = true;
        g.sim.items = vec![
            ItemInst {
                def: ItemId::LifeStone,
                tier: 4
            };
            TAINTED_ARCHITECT_ITEM_CAP
        ];
        g.sim.phase = Phase::Shop;
        g.sim.player.materials = 300;
    });
    app.tick();
    game.update(|g| {
        let spent = g.sim.clearance_box_cost();
        g.buy_clearance_box();
        assert_eq!(g.sim.player.materials, 300 - spent + 15);
        assert_eq!(g.sim.items.len(), TAINTED_ARCHITECT_ITEM_CAP);
        assert!(
            !matches!(g.toasts[0].kind, ToastKind::ItemGained { .. }),
            "{:?}",
            g.toasts
        );
        assert!(g.selected_item_index.is_none());
    });
    mock::advance_ms(20);
    app.tick();
    assert!(
        matches!(
            game.toasts()[0].kind,
            ToastKind::Recycled(p0nic::sim::Recycling {
                materials: 15,
                fragments: 0,
                ..
            })
        ),
        "{:?}",
        game.toasts()
    );
    let first = game.toasts()[0];
    mock::advance_ms(20);
    app.tick();
    assert_eq!(game.toasts()[0], first);
    assert!(
        !game
            .toasts()
            .iter()
            .any(|t| matches!(t.kind, ToastKind::ItemGained { .. }))
    );
}

#[test]
fn recycled_pedestal_only_announces_the_real_blueprint_payout() {
    use p0nic::{data::CharacterId, model::ToastKind};
    let _clock = mock::install();
    mock::set_ms(100);
    let mut app = App::headless(710, 363);
    let game = install(&mut app);
    game.set_mode(RunMode::Classic);
    game.start_run();
    game.update(|g| {
        g.skip_cine();
        g.sim.config.character = CharacterId::Tank;
        g.sim.tainted = true;
        g.sim.enemies.clear();
        let (x, y) = (g.sim.player.x, g.sim.player.y);
        assert!(
            g.sim
                .spawn_pedestal(OfferKind::Item(ItemId::Magnet, 3), x, y, 0, 0, false, false)
        );
        assert!(g.sim.interact_nearest_pedestal(false));
        assert_eq!(g.sim.blueprint_frags, 2);
        assert!(!g.sim.items.iter().any(|i| i.def == ItemId::Magnet));
    });
    mock::advance_ms(20);
    app.tick();
    assert!(
        matches!(
            game.toasts()[0].kind,
            ToastKind::Recycled(p0nic::sim::Recycling {
                source: OfferKind::Item(ItemId::Magnet, 3),
                materials: 25,
                fragments: 2
            })
        ),
        "{:?}",
        game.toasts()
    );
    assert!(
        !game.toasts().iter().any(|t| matches!(
            t.kind,
            ToastKind::ItemGained {
                item: ItemId::Magnet,
                ..
            }
        )),
        "{:?}",
        game.toasts()
    );
}

#[test]
fn drag_ring_accepts_only_a_mouse_release_on_the_same_visible_board() {
    use mirui::input::event::input::PointerKind;
    use mirui::ui::{ComputedRect, branch::is_hidden_in_tree};
    use p0nic::data::MiddlewareId;
    use p0nic::model::RingSlotKind;
    use p0nic::ui::circuit::drag::{Board, RingCell};

    let _clock = mock::install();
    for (width, height, pause) in [(1280, 720, false), (710, 363, false), (1280, 720, true)] {
        mock::set_ms(10);
        let mut app = App::headless(width, height);
        let game = install(&mut app);
        app.add_system(sim_input_system::system());
        game.set_mode(RunMode::Classic);
        game.start_run();
        game.update(|g| {
            g.skip_cine();
            g.sim.phase = Phase::Shop;
            assert!(g.sim.grant_middleware(MiddlewareId::RecurseProxy, 2));
            g.sim.items.push(p0nic::sim::ItemInst {
                def: ItemId::LifeStone,
                tier: 1,
            });
        });
        app.tick();
        game.switch_shop_tab(1);
        if pause {
            game.toggle_pause();
        }
        for _ in 0..4 {
            mock::advance_ms(32);
            app.tick();
            app.render().unwrap();
        }
        let mut centres = [None; 6];
        for (e, cell) in app.world.query::<RingCell>().iter() {
            // The shop remains painted beneath the pause overlay.
            if matches!(cell.board, Board::Pause | Board::PauseStrip) == pause
                && !is_hidden_in_tree(&app.world, e)
            {
                let r = app.world.get::<ComputedRect>(e).unwrap().0;
                let point = (r.x + r.w / 2, r.y + r.h / 2);
                assert!(r.w > Fixed::ZERO && r.h > Fixed::ZERO);
                assert!(
                    centres[usize::from(cell.slot)].replace(point).is_none(),
                    "{width} paused={pause}, duplicate {cell:?}"
                );
            }
        }
        let coords = centres.map(Option::unwrap);
        let send = |app: &mut App<_, _>, event| {
            app.add_resource(SimulatedInput::new(vec![SimCommand::at(0, event)]));
            mock::advance_ms(16);
            app.tick();
            app.render().unwrap();
        };
        let drag = |app: &mut App<_, _>, kind: PointerKind, from: usize, to: usize| {
            let (x, y) = coords[from];
            send(
                app,
                InputEvent::PointerDown {
                    kind,
                    id: 0,
                    x,
                    y,
                    button: mirui::input::event::input::PointerButton::Primary,
                },
            );
            let (x, y) = coords[to];
            send(app, InputEvent::PointerMove { kind, id: 0, x, y });
        };
        let kind = PointerKind::Mouse;
        let release = |slot: usize| {
            let (x, y) = coords[slot];
            InputEvent::PointerUp {
                kind,
                id: 0,
                x,
                y,
                button: mirui::input::event::input::PointerButton::Primary,
            }
        };
        let kinds = || game.ring_slots().map(|s| s.kind);
        let before = kinds();
        assert!(matches!(before[0], RingSlotKind::Weapon(_)));
        assert!(matches!(before[1], RingSlotKind::Middleware(_)));
        let money = game.hud().materials;
        drag(&mut app, kind, 0, 1);
        assert!(
            game.ring_drag().is_some(),
            "{width} pause={pause} {coords:?}"
        );
        assert_eq!(kinds(), before);
        send(&mut app, release(1));
        assert!(game.ring_drag().is_none());
        let mut expected = before;
        expected.swap(0, 1);
        assert_eq!(kinds(), expected);
        assert_eq!(game.selected_ring_slot(), Some(1));
        assert_eq!(game.focus_index(), p0nic::ui::circuit::RING_FOCUS_BASE + 1);

        // Drop coordinates win over the preceding hover, including when
        // the destination is an empty socket or outside the panel.
        drag(&mut app, kind, 1, 0);
        send(&mut app, release(5));
        expected.swap(1, 5);
        assert_eq!(kinds(), expected);
        drag(&mut app, kind, 5, 0);
        send(
            &mut app,
            InputEvent::PointerUp {
                kind,
                id: 0,
                x: Fixed::ONE,
                y: Fixed::ONE,
                button: mirui::input::event::input::PointerButton::Primary,
            },
        );
        assert_eq!(kinds(), expected);
        assert!(game.ring_drag().is_none());
        drag(&mut app, kind, 5, 1);
        let (x, y) = coords[1];
        send(&mut app, InputEvent::PointerCancel { kind, id: 0, x, y });
        assert!(game.ring_drag().is_none());
        assert_eq!(kinds(), expected);
        drag(&mut app, kind, 5, 1);
        assert!(game.ring_drag().is_some());
        send(&mut app, key_event(PhysicalKey::Escape, true));
        send(&mut app, key_event(PhysicalKey::Escape, false));
        send(&mut app, release(1));
        assert!(game.ring_drag().is_none());
        assert_eq!(game.paused(), pause);
        assert_eq!(game.shop_tab(), 1);
        assert_eq!(kinds(), expected);
        drag(&mut app, kind, 1, 0);
        assert!(game.ring_drag().is_none(), "empty origin");
        send(&mut app, release(0));
        drag(&mut app, PointerKind::Touch, 0, 1);
        send(
            &mut app,
            InputEvent::PointerUp {
                kind: PointerKind::Touch,
                id: 0,
                x,
                y,
                button: mirui::input::event::input::PointerButton::Primary,
            },
        );
        assert_eq!(kinds(), expected);
        if width < 1000 {
            game.select_owned_item(0);
            drag(&mut app, kind, 0, 1);
            assert!(game.ring_drag().is_none(), "inventory shares the grid");
            send(&mut app, release(1));
            assert_eq!(game.selected_item_index(), Some(0));
        } else {
            drag(&mut app, kind, 0, 1);
            game.set_focus(false);
            send(&mut app, release(1));
            assert!(game.ring_drag().is_none());
            game.set_focus(true);
        }
        assert_eq!(kinds(), expected);
        assert_eq!(game.hud().materials, money);
    }
}

#[test]
fn choosing_a_ring_target_keeps_the_origin_until_confirm_or_cancel() {
    use p0nic::ui::circuit::RING_FOCUS_BASE as BASE;
    let _clock = mock::install();
    for (width, height, paused, down) in [
        (1280, 720, false, 1),
        (710, 363, false, 2),
        (1280, 720, true, 1),
        (710, 363, true, 3),
    ] {
        mock::set_ms(1);
        let mut app = App::headless(width, height);
        let game = install(&mut app);
        game.set_mode(RunMode::Classic);
        game.start_run();
        game.update(|g| {
            g.skip_cine();
            g.sim.phase = Phase::Shop;
        });
        app.tick();
        game.switch_shop_tab(1);
        if paused {
            game.toggle_pause();
        }
        game.update(|g| {
            g.set_input_mode(InputMode::Gamepad);
            g.tap_ring_slot(0);
            let old = g.ring_slots;
            assert!(g.dispatch_action(UiAction::Confirm));
            assert!(g.dispatch_action(UiAction::Nav(NavDir::Down)));
            assert!(g.ring_swap_armed);
            assert_eq!(g.focus_index, BASE + down);
            assert_eq!(g.selected_ring_slot, Some(0));
            assert_eq!(g.ring_slots, old);
            assert!(g.dispatch_action(UiAction::Back));
            assert_eq!(g.focus_index, BASE);
            assert_eq!(g.paused, paused);
            assert!(!g.ring_swap_armed);
            assert_eq!(g.ring_slots, old);
            assert_eq!(g.shop_tab(), 1);

            assert!(g.dispatch_action(UiAction::Confirm));
            assert!(g.dispatch_action(UiAction::Nav(NavDir::Left)));
            assert_eq!(g.focus_index, BASE + 5);
            assert_eq!(g.selected_ring_slot, Some(0));
            assert!(g.dispatch_action(UiAction::Confirm));
            assert_eq!(g.ring_slots[5].kind, old[0].kind);
            assert_eq!(g.ring_slots[0].kind, old[5].kind);
            assert_eq!(g.selected_ring_slot, Some(5));
            assert!(!g.ring_swap_armed);

            g.set_input_mode(InputMode::Keyboard);
            for key in [
                PhysicalKey::Space,
                PhysicalKey::ArrowRight,
                PhysicalKey::Space,
            ] {
                assert!(g.on_key(key, true, false));
                g.on_key(key, false, false);
            }
            assert_eq!(g.ring_slots[0].kind, old[0].kind);
            assert_eq!(g.selected_ring_slot, Some(0));
            assert_eq!(g.focus_index, BASE);
        });
    }
}

#[test]
fn gamepad_x_quick_turns_in_3d_without_prompt_and_respects_prompt_priority() {
    let _clock = mock::install();
    mock::set_ms(100);
    let mut app = App::headless(1280, 720);
    let game = install(&mut app);
    game.set_mode(RunMode::Classic);
    game.start_run();
    game.update(|g| {
        g.skip_cine();
        g.set_input_mode(InputMode::Gamepad);
        g.toggle_camera();
        assert!(g.fx.rig.third_person);
        g.hud.context_prompt = p0nic::model::ContextPrompt::None;
    });
    for _ in 0..20 {
        mock::advance_ms(33);
        app.tick();
    }
    let yaw_before = game.read(|g| g.fx.rig.yaw().to_f32());
    game.update(|g| {
        assert!(g.dispatch_action(UiAction::InteractSecondary));
    });
    for _ in 0..16 {
        mock::advance_ms(20);
        app.tick();
    }
    let yaw_after = game.read(|g| g.fx.rig.yaw().to_f32());
    assert!(
        (yaw_after - yaw_before).abs() > 120.0,
        "Gamepad X without context prompt in 3D should trigger 180° quick-turn: before={yaw_before} after={yaw_after}"
    );

    // With an active context prompt, Gamepad X must NOT trigger quick-turn (priority goes to interact_secondary).
    let yaw_mid = game.read(|g| g.fx.rig.yaw().to_f32());
    game.update(|g| {
        g.hud.context_prompt = p0nic::model::ContextPrompt::TrialWave;
        assert!(g.dispatch_action(UiAction::InteractSecondary));
    });
    for _ in 0..16 {
        mock::advance_ms(20);
        app.tick();
    }
    let yaw_end = game.read(|g| g.fx.rig.yaw().to_f32());
    assert!(
        (yaw_end - yaw_mid).abs() < 30.0,
        "Gamepad X with active context prompt must not fire 180° quick-turn: mid={yaw_mid} end={yaw_end}"
    );
}

#[test]
fn touch_combat_actions_trigger_on_pointer_down_without_leaking_to_playfield() {
    use mirui::input::event::input::{PointerButton, PointerKind};
    use mirui::ui::{ComputedRect, branch::is_hidden_in_tree};
    use p0nic::data::{ActiveArtifactId, HotfixMacroId};
    use p0nic::ui::touch_hud::{TouchHudButton, TouchHudRole};

    let _clock = mock::install();
    mock::set_ms(100);
    let mut app = App::headless(844, 390);
    let game = install(&mut app);
    app.add_system(sim_input_system::system());
    game.set_mode(RunMode::Classic);
    game.start_run();
    game.update(|g| {
        g.skip_cine();
        g.set_input_mode(InputMode::Touch);
        g.sim.player.facing = Fixed::ZERO;
        g.toggle_camera();
        for _ in 0..40 {
            g.fx.rig.step(16);
        }
        g.sim.active.artifact = Some(ActiveArtifactId::RollbackShield);
        g.sim.active.max_charge = 4;
        g.sim.active.charge = 4;
        g.sim.active.macro_slot = Some(HotfixMacroId::Kill9);
        g.sim.dash.cooldown = Fixed::ZERO;
    });
    for _ in 0..4 {
        mock::advance_ms(32);
        app.tick();
        app.render().unwrap();
    }

    let button_center = |app: &App<_, _>, role: TouchHudRole| -> (Fixed, Fixed) {
        for (entity, btn) in app.world.query::<TouchHudButton>().iter() {
            if btn.role == role && !is_hidden_in_tree(&app.world, entity) {
                let rect = app.world.get::<ComputedRect>(entity).unwrap().0;
                if rect.w > Fixed::ZERO && rect.h > Fixed::ZERO {
                    return (rect.x + rect.w / 2, rect.y + rect.h / 2);
                }
            }
        }
        panic!("touch HUD button {role:?} not visible or unlaid out");
    };

    let send_touch = |app: &mut App<_, _>, ev: InputEvent| {
        app.add_resource(SimulatedInput::new(vec![SimCommand::at(0, ev)]));
        mock::advance_ms(16);
        app.tick();
    };

    // 1. Secondary mouse click on Active must NOT trigger the touch action.
    let (ax, ay) = button_center(&app, TouchHudRole::Active);
    send_touch(
        &mut app,
        InputEvent::PointerDown {
            kind: PointerKind::Mouse,
            id: 90,
            button: PointerButton::Secondary,
            x: ax,
            y: ay,
        },
    );
    send_touch(
        &mut app,
        InputEvent::PointerUp {
            kind: PointerKind::Mouse,
            id: 90,
            button: PointerButton::Secondary,
            x: ax,
            y: ay,
        },
    );
    assert_eq!(
        game.hud().active_charge,
        4,
        "secondary mouse button must not fire Active touch button"
    );
    game.set_input_mode(InputMode::Touch);
    mock::advance_ms(16);
    app.tick();
    app.render().unwrap();

    // 2. Single PointerDown (NO PointerUp!) on Dash + 30px drag-out triggers immediately
    //    AND never leaks to ArenaGround::playfield_down (aim_active/look_pointer_id stay clear).
    game.update(|g| {
        g.sim.dash.cooldown = Fixed::ZERO;
        g.sim.dash.timer = Fixed::ZERO;
    });
    mock::advance_ms(16);
    app.tick();
    app.render().unwrap();
    let (dx, dy) = button_center(&app, TouchHudRole::Dash);
    send_touch(
        &mut app,
        InputEvent::PointerDown {
            kind: PointerKind::Touch,
            id: 1,
            button: PointerButton::Primary,
            x: dx,
            y: dy,
        },
    );
    assert!(
        game.hud().dash_ready_pct < 100,
        "Dash must fire immediately on PointerDown without PointerUp"
    );
    game.read(|g| {
        assert!(!g.input.stick.aim_active, "Dash must not leak to aim stick");
        assert!(
            g.input.stick.look_pointer_id.is_none(),
            "Dash must not leak to 3D look swipe"
        );
    });
    // Drag 30px out and release: action already fired and playfield stays untouched.
    send_touch(
        &mut app,
        InputEvent::PointerMove {
            kind: PointerKind::Touch,
            id: 1,
            x: dx - Fixed::from_int(30),
            y: dy - Fixed::from_int(30),
        },
    );
    send_touch(
        &mut app,
        InputEvent::PointerUp {
            kind: PointerKind::Touch,
            id: 1,
            button: PointerButton::Primary,
            x: dx - Fixed::from_int(30),
            y: dy - Fixed::from_int(30),
        },
    );
    game.read(|g| {
        assert!(!g.input.stick.aim_active);
        assert!(g.input.stick.look_pointer_id.is_none());
    });

    // 3. Single PointerDown on Active triggers immediately without leaking.
    let (ax, ay) = button_center(&app, TouchHudRole::Active);
    send_touch(
        &mut app,
        InputEvent::PointerDown {
            kind: PointerKind::Touch,
            id: 2,
            button: PointerButton::Primary,
            x: ax,
            y: ay,
        },
    );
    assert_eq!(
        game.hud().active_charge,
        0,
        "Active must fire immediately on PointerDown without PointerUp"
    );
    game.read(|g| {
        assert!(!g.input.stick.aim_active);
        assert!(g.input.stick.look_pointer_id.is_none());
    });

    // 4. Single PointerDown on Macro triggers immediately without leaking.
    let (mx, my) = button_center(&app, TouchHudRole::Macro);
    send_touch(
        &mut app,
        InputEvent::PointerDown {
            kind: PointerKind::Touch,
            id: 3,
            button: PointerButton::Primary,
            x: mx,
            y: my,
        },
    );
    assert!(
        game.hud().macro_slot.is_none(),
        "Macro must fire immediately on PointerDown without PointerUp"
    );
    game.read(|g| {
        assert!(!g.input.stick.aim_active);
        assert!(g.input.stick.look_pointer_id.is_none());
    });

    // 5. Single PointerDown on QuickTurn triggers 180° turn immediately without leaking.
    mock::advance_ms(16);
    app.tick();
    app.render().unwrap();
    let heading_before = game.read(|g| g.fx.rig.heading());
    let (qx, qy) = button_center(&app, TouchHudRole::QuickTurn);
    send_touch(
        &mut app,
        InputEvent::PointerDown {
            kind: PointerKind::Touch,
            id: 4,
            button: PointerButton::Primary,
            x: qx,
            y: qy,
        },
    );
    let heading_after = game.read(|g| g.fx.rig.heading());
    assert!(
        (heading_after - heading_before).abs() >= Fixed::from_int(170),
        "QuickTurn must trigger 180° immediately on PointerDown: {heading_before} -> {heading_after}"
    );
    game.read(|g| {
        assert!(!g.input.stick.aim_active);
        assert!(g.input.stick.look_pointer_id.is_none());
    });
}

#[test]
fn custom_esdf_keybinds_release_symmetrically_without_clearing_held_direction() {
    use p0nic::settings::{CombatAction, rebind_action};

    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::headless(1280, 720);
    let game = install(&mut app);
    game.set_mode(RunMode::Classic);
    game.start_run();

    // 1. Standard ESDF (`E/S/D/F`): holding F (Right) + D (Down) and releasing D
    //    must keep Right == +1; holding D (Down) + S (Left) and releasing S must keep Down == -1.
    let mut kb = [0u8; 16];
    assert!(rebind_action(
        &mut kb,
        CombatAction::MoveUp as usize,
        PhysicalKey::KeyE
    ));
    assert!(rebind_action(
        &mut kb,
        CombatAction::MoveLeft as usize,
        PhysicalKey::KeyS
    ));
    assert!(rebind_action(
        &mut kb,
        CombatAction::MoveDown as usize,
        PhysicalKey::KeyD
    ));
    assert!(rebind_action(
        &mut kb,
        CombatAction::MoveRight as usize,
        PhysicalKey::KeyF
    ));

    game.update(|g| {
        g.skip_cine();
        g.save.set_keybinds(kb);
        // Hold F (Right) + D (Down), then release D: Right must stay +1!
        assert!(g.on_key(PhysicalKey::KeyF, true, false));
        assert!(g.on_key(PhysicalKey::KeyD, true, false));
        g.on_key(PhysicalKey::KeyD, false, false);
        let mv = g.input.move_input();
        assert_eq!(
            mv.x,
            Fixed::ONE,
            "releasing ESDF Down (D) must not clear Right (F)"
        );
        assert_eq!(mv.y, Fixed::ZERO);
        g.on_key(PhysicalKey::KeyF, false, false);

        // Hold D (Down) + S (Left), then release S: Down must stay -1!
        assert!(g.on_key(PhysicalKey::KeyD, true, false));
        assert!(g.on_key(PhysicalKey::KeyS, true, false));
        g.on_key(PhysicalKey::KeyS, false, false);
        let mv2 = g.input.move_input();
        assert_eq!(
            mv2.y,
            -Fixed::ONE,
            "releasing ESDF Left (S) must not clear Down (D)"
        );
        assert_eq!(mv2.x, Fixed::ZERO);
        g.on_key(PhysicalKey::KeyD, false, false);

        // Releasing a custom movement key must never clear a held Arrow aim key.
        assert!(g.on_key(PhysicalKey::ArrowRight, true, false));
        assert!(g.on_key(PhysicalKey::KeyF, true, false));
        g.on_key(PhysicalKey::KeyF, false, false);
        assert_eq!(
            g.input.move_input().x,
            Fixed::ZERO,
            "custom movement key released cleanly"
        );
        assert!(
            g.on_key(PhysicalKey::KeyE, true, false),
            "custom Up key still active alongside arrows"
        );
        g.on_key(PhysicalKey::KeyE, false, false);
        g.on_key(PhysicalKey::ArrowRight, false, false);
    });

    // 2. Partial rebind (`MoveRight = KeyD`, `MoveLeft = KeyS`): hold D + S, release S -> right stays +1.
    let mut kb2 = [0u8; 16];
    assert!(rebind_action(
        &mut kb2,
        CombatAction::MoveUp as usize,
        PhysicalKey::KeyE
    ));
    assert!(rebind_action(
        &mut kb2,
        CombatAction::MoveDown as usize,
        PhysicalKey::KeyC
    ));
    assert!(rebind_action(
        &mut kb2,
        CombatAction::MoveLeft as usize,
        PhysicalKey::KeyS
    ));
    assert!(rebind_action(
        &mut kb2,
        CombatAction::MoveRight as usize,
        PhysicalKey::KeyD
    ));
    game.update(|g| {
        g.save.set_keybinds(kb2);
        assert!(g.on_key(PhysicalKey::KeyD, true, false));
        assert!(g.on_key(PhysicalKey::KeyS, true, false));
        g.on_key(PhysicalKey::KeyS, false, false);
        assert_eq!(
            g.input.move_input().x,
            Fixed::ONE,
            "holding D + S and releasing S must keep right movement at +1"
        );
        g.on_key(PhysicalKey::KeyD, false, false);
        assert_eq!(g.input.move_input().x, Fixed::ZERO);
    });
}

#[test]
fn custom_camera_keybind_does_not_hijack_shop_shortcuts() {
    use p0nic::settings::{CombatAction, rebind_action};

    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::headless(1280, 720);
    let game = install(&mut app);
    app.add_system(sim_input_system::system());
    game.set_mode(RunMode::Classic);
    game.start_run();

    let mut kb = [0u8; 16];
    assert!(rebind_action(
        &mut kb,
        CombatAction::Camera as usize,
        PhysicalKey::KeyR
    ));
    game.update(|g| {
        g.skip_cine();
        g.save.set_keybinds(kb);
        g.sim.phase = Phase::Shop;
        g.sim.player.materials = 200;
        g.sim.offers.clear();
        for _ in 0..4 {
            g.sim.offers.push(Offer {
                kind: OfferKind::Item(ItemId::LifeStone, 1),
                price: 15,
                locked: false,
                sold: false,
            });
        }
        g.sim.reroll();
    });
    mock::advance_ms(33);
    app.tick();
    assert_eq!(game.hud().phase, Phase::Shop);
    assert!(!game.read(|g| g.fx.rig.third_person));

    // In Shop: pressing R must reroll the shop, NOT toggle 3D camera!
    let mat_before = game.hud().materials;
    press(&mut app, PhysicalKey::KeyR);
    assert!(
        game.hud().materials < mat_before,
        "R must reroll Shop even when Camera is rebound to R"
    );
    assert!(
        !game.read(|g| g.fx.rig.third_person),
        "Camera custom keybind must never fire inside Shop"
    );

    // Return to live Arena: pressing R now toggles 3D camera cleanly!
    game.update(|g| g.sim.phase = Phase::Arena);
    mock::advance_ms(33);
    app.tick();
    assert_eq!(game.hud().phase, Phase::Arena);
    press(&mut app, PhysicalKey::KeyR);
    assert!(
        game.read(|g| g.fx.rig.third_person),
        "R toggles camera in live Arena combat"
    );
}

#[test]
fn gamepad_3d_manual_aim_rotates_camera_yaw_and_2d_auto_aim_overrides_with_right_stick() {
    use p0nic::data::WeaponId;
    use p0nic::gamepad::{deadzone_axis, radial_stick};
    use p0nic::sim::{AiState, AimMode};

    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::headless(1280, 720);
    let game = install(&mut app);
    game.set_mode(RunMode::Classic);
    game.select_weapon(WeaponId::ShortArrow);
    game.start_run();

    // 1. 3D + Manual Aim + Gamepad: 10 frames of rx = +0.8 produces substantial camera_yaw change.
    game.update(|g| {
        g.skip_cine();
        g.set_input_mode(InputMode::Gamepad);
        g.sim.player.facing = Fixed::ZERO;
        g.toggle_camera();
        for _ in 0..120 {
            g.fx.rig.step(16);
        }
        g.sim.active.aim_mode = AimMode::Manual;
    });
    let yaw_start = game.read(|g| g.fx.rig.yaw().to_f32());
    let rx_turn = deadzone_axis(0.8);
    let [ax, ay] = radial_stick(0.8, 0.0);
    for _ in 0..10 {
        game.update(|g| {
            g.input.set_analog_turn(rx_turn);
            g.input.set_analog_aim(ax, ay);
        });
        mock::advance_ms(33);
        app.tick();
    }
    let yaw_end = game.read(|g| g.fx.rig.yaw().to_f32());
    assert!(
        yaw_end - yaw_start > 15.0,
        "3D Gamepad Manual Aim rx=+0.8 over 10 frames must substantially rotate camera_yaw: {yaw_start} -> {yaw_end}"
    );

    // 2. 2D + Auto Aim + Gamepad: right stick (1.0, 0.0) overrides aim direction to east (+x);
    //    inside deadzone (<= 0.25) or released smoothly returns to Auto Aim.
    game.update(|g| {
        g.toggle_camera();
        for _ in 0..120 {
            g.fx.rig.step(16);
        }
        g.sim.active.aim_mode = AimMode::Auto;
        g.set_input_mode(InputMode::Gamepad);
        g.input.set_analog_turn(Fixed::ZERO);
        g.input.set_analog_aim(Fixed::ZERO, Fixed::ZERO);
    });
    for _ in 0..80 {
        if game.read(|g| !g.sim.enemies.is_empty()) {
            break;
        }
        game.update(|g| g.sim.player.hp = g.sim.player.max_hp);
        mock::advance_ms(33);
        app.tick();
    }
    assert!(
        game.read(|g| !g.sim.enemies.is_empty()),
        "classic wave should spawn at least one enemy"
    );
    game.update(|g| {
        g.sim.enemies.truncate(1);
        g.sim.hazards.clear();
        g.sim.world_props = Default::default();
        let (px, py) = (g.sim.player.x, g.sim.player.y);
        g.sim.enemies[0].x = px - Fixed::from_int(120);
        g.sim.enemies[0].y = py;
        g.sim.enemies[0].hp = Fixed::from_int(9999);
        g.sim.enemies[0].max_hp = Fixed::from_int(9999);
        g.sim.enemies[0].state = AiState::Chase;
        g.sim.player.hp = g.sim.player.max_hp;
        g.input.set_analog_aim(Fixed::ONE, Fixed::ZERO);
        g.sim.weapons[0].cooldown = Fixed::ZERO;
        g.sim.projectiles.clear();
    });
    mock::advance_ms(33);
    app.tick();
    game.read(|g| {
        let shot = g
            .sim
            .projectiles
            .iter()
            .find(|p| p.from_player)
            .expect("2D Gamepad right-stick override should fire");
        assert!(
            shot.vx > Fixed::ZERO && shot.vy.abs() < Fixed::from_int(40),
            "2D Gamepad right stick (1, 0) must fire straight right (+x), got ({}, {})",
            shot.vx,
            shot.vy
        );
    });

    // Release right stick (or hold inside <= 0.25 deadzone): returns cleanly to Auto Aim (west enemy).
    game.update(|g| {
        let (px, py) = (g.sim.player.x, g.sim.player.y);
        g.sim.enemies[0].x = px - Fixed::from_int(120);
        g.sim.enemies[0].y = py;
        g.input.set_analog_aim(Fixed::from_f32(0.2), Fixed::ZERO);
        g.sim.weapons[0].cooldown = Fixed::ZERO;
        g.sim.projectiles.clear();
    });
    mock::advance_ms(33);
    app.tick();
    game.read(|g| {
        let shot = g
            .sim
            .projectiles
            .iter()
            .find(|p| p.from_player)
            .expect("Auto Aim should resume when right stick returns inside deadzone");
        assert!(
            shot.vx < Fixed::ZERO,
            "Auto Aim should target the west enemy once right stick is inside deadzone, got vx={}",
            shot.vx
        );
    });
}

#[test]
fn camera_3d_to_2d_transition_smoothly_holds_world_movement_axes() {
    use p0nic::input::MoveControl;

    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::headless(1280, 720);
    let game = install(&mut app);
    game.set_mode(RunMode::Classic);
    game.start_run();
    game.update(|g| {
        g.skip_cine();
        // Enter 3D facing East (`yaw = 90°`: Up walks along +x).
        g.sim.player.facing = Fixed::ZERO;
        g.toggle_camera();
        for _ in 0..160 {
            g.fx.rig.step(16);
        }
        g.sim.player.hp = g.sim.player.max_hp;
        g.input.set_move(MoveControl::Up, true);
    });
    assert!(
        (game.read(|g| g.fx.rig.yaw()) - Fixed::from_int(90)).abs() <= Fixed::ONE,
        "3D yaw should settle to 90 deg"
    );

    // Toggle 3D -> 2D while holding Up: immediate early-spring frames must NOT snap 90° to +y!
    let (x0, y0) = game.read(|g| (g.sim.player.x, g.sim.player.y));
    game.toggle_camera();
    for _ in 0..3 {
        game.update(|g| g.sim.player.hp = g.sim.player.max_hp);
        mock::advance_ms(16);
        app.tick();
    }
    let (x1, y1) = game.read(|g| (g.sim.player.x, g.sim.player.y));
    let dx = (x1 - x0).to_f32();
    let dy = (y1 - y0).to_f32();
    assert!(
        dx > 4.0 && dx > dy.abs() * 2.0,
        "early 3D->2D spring frames should keep moving primarily east (+x), not snap sideways: dx={dx}, dy={dy}"
    );

    // Changing input direction mid-transition immediately adopts pure 2D screen axes (-x for Left).
    game.update(|g| {
        g.input.set_move(MoveControl::Up, false);
        g.input.set_move(MoveControl::Left, true);
    });
    let x_before_left = game.read(|g| g.sim.player.x);
    for _ in 0..4 {
        game.update(|g| g.sim.player.hp = g.sim.player.max_hp);
        mock::advance_ms(16);
        app.tick();
    }
    let x_after_left = game.read(|g| g.sim.player.x);
    assert!(
        x_after_left < x_before_left - Fixed::from_int(2),
        "changing directional input mid-transition releases hold cleanly to 2D axes: {x_before_left} -> {x_after_left}"
    );
}

#[test]
fn cursor_intent_ecs_resource_tracks_crosshair_text_pointer_and_touch() {
    use mirui::input::event::{focus::FocusState, input::PointerKind};
    use mirui::ui::widgets::TextEditing;
    use p0nic::model::CursorIntent;
    use p0nic::sim::AimMode;

    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::headless(1280, 720);
    let game = install(&mut app);
    app.add_system(sim_input_system::system());
    game.set_mode(RunMode::Classic);
    game.start_run();
    game.update(|g| {
        g.skip_cine();
    });
    mock::advance_ms(33);
    app.tick();

    // Auto Aim over open battlefield -> Default.
    assert_eq!(
        app.world.resource::<CursorIntent>().copied(),
        Some(CursorIntent::Default)
    );

    // Manual Aim over open battlefield -> Crosshair.
    game.update(|g| g.sim.active.aim_mode = AimMode::Manual);
    mock::advance_ms(33);
    app.tick();
    assert_eq!(
        app.world.resource::<CursorIntent>().copied(),
        Some(CursorIntent::Crosshair)
    );

    // Touch mode suppresses cursor shape back to Default.
    game.set_input_mode(InputMode::Touch);
    mock::advance_ms(33);
    app.tick();
    assert_eq!(
        app.world.resource::<CursorIntent>().copied(),
        Some(CursorIntent::Default)
    );

    // Focusing CharSelect seed TextEditing widget -> Text cursor.
    game.set_input_mode(InputMode::Keyboard);
    game.update(|g| g.screen = Screen::CharSelect);
    mock::advance_ms(33);
    app.tick();
    app.render().unwrap();
    let editor_entity = app
        .world
        .query::<TextEditing>()
        .iter()
        .next()
        .map(|(e, _)| e)
        .expect("CharSelect should mount a TextEditing seed field");
    app.world.insert_resource(FocusState {
        focused: Some(editor_entity),
    });
    app.add_resource(SimulatedInput::new(vec![SimCommand::at(
        0,
        InputEvent::PointerMove {
            kind: PointerKind::Mouse,
            id: 0,
            x: Fixed::from_int(10),
            y: Fixed::from_int(10),
        },
    )]));
    mock::advance_ms(33);
    app.tick();
    assert_eq!(
        app.world.resource::<CursorIntent>().copied(),
        Some(CursorIntent::Text)
    );
}

#[test]
fn wave1_bridges_hitstop_sfx_roulette_toast_hud_and_seed_error_work() {
    use p0nic::save::{Save, SaveImportError};

    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::headless(1280, 720);
    let game = install(&mut app);
    game.set_mode(RunMode::Classic);

    // Seed validation error flag lifecycle.
    assert!(!game.seed_error());
    game.update(|g| assert!(!g.apply_seed_input("INVALID!!!")));
    assert!(game.seed_error());
    game.clear_seed_error();
    assert!(!game.seed_error());
    game.update(|g| assert!(!g.apply_seed_input("BAD-SEED!")));
    assert!(game.seed_error());
    game.update(|g| assert!(g.apply_seed_input("K7M2-9P4Q")));
    assert!(!game.seed_error());

    // Wave 2 Save export/import codec & Fullscreen host bridge.
    let default_code = Save::default().export_code();
    assert!(default_code.starts_with("P0N1-"));
    assert!(Save::decode_export_code(&default_code).is_ok());
    assert!(matches!(
        Save::decode_export_code("anything"),
        Err(SaveImportError::InvalidFormat)
    ));
    let game_code = game.export_save_code();
    assert!(game_code.starts_with("P0N1-"));
    assert_eq!(
        game.import_save_code("anything").unwrap_err(),
        SaveImportError::InvalidFormat
    );
    assert!(!game.is_fullscreen());
    game.toggle_fullscreen();
    assert!(game.is_fullscreen());
    game.toggle_fullscreen();
    assert!(!game.is_fullscreen());

    // Start run: drain initial WaveStarted event, then verify hitstop preserved when screen shake is disabled and new HudView fields.
    game.start_run();
    game.update(|g| {
        g.skip_cine();
    });
    mock::advance_ms(16);
    app.tick();
    game.update(|g| {
        g.save.set_shake(false);
        g.fx.shake = 6.0;
        g.fx.hitstop_ms = 32;
        g.fx.combo_count = 10;
        g.fx.combo_ms = 1_300;
    });
    mock::advance_ms(16);
    app.tick();
    game.read(|g| {
        assert_eq!(g.fx.shake, 0.0, "disabling shake still zeroes fx.shake");
        assert!(
            g.fx.hitstop_ms > 0 && g.fx.hitstop_ms < 32,
            "disabling shake must preserve hitstop countdown, got {}",
            g.fx.hitstop_ms
        );
        assert!(
            g.hud.combo_timer_pct >= 45 && g.hud.combo_timer_pct <= 55,
            "combo_timer_pct should map combo_ms/2600 (~50%), got {}",
            g.hud.combo_timer_pct
        );
        assert!(g.hud.overdraft_debt_cost > 0);
        assert!(!g.hud.can_refactor_debt);
        assert!(!g.hud.refactor_locked_fresh);
        assert!(g.hud.daily_mutator.is_none());
        assert_eq!(
            g.hud.hidden_floor_hint,
            p0nic::sim::HiddenFloorHint::default()
        );
    });
}

#[test]
fn v18_sandbox_work_order_kpi_ots_and_cursor_controls() {
    use p0nic::data::CharacterId;
    use p0nic::model::{CursorIntent, Exercise, Screen};
    use p0nic::sim::{KpiProtocol, RunMode};

    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::headless(1280, 720);
    let game = install(&mut app);

    // 1. Sandbox entry via GameHandle from Title + Tab drawer + Escape 2-step exit.
    game.start_sandbox(CharacterId::ALL[0]);
    assert!(game.sandbox_active());
    assert!(game.hud().sandbox_active);
    assert_eq!(game.practice(), Some(Exercise::Sandbox));
    assert_eq!(game.screen(), Screen::Arena);
    mock::advance_ms(33);
    app.tick();
    assert!(game.sandbox_active());

    game.update(|g| assert!(g.on_key(PhysicalKey::Tab, true, false)));
    assert!(game.sandbox_drawer_open());
    game.update(|g| assert!(g.on_key(PhysicalKey::Escape, true, false)));
    assert!(!game.sandbox_drawer_open());
    assert!(game.sandbox_active());
    game.update(|g| assert!(g.on_key(PhysicalKey::Escape, true, false)));
    assert!(!game.sandbox_active());
    assert_eq!(game.screen(), Screen::Title);

    // 2. KPI OTS_LOCK locks camera to 3D and rejects toggle_camera back to 2D.
    game.toggle_kpi_protocol(KpiProtocol::OTS_LOCK);
    assert!(game.kpi_protocol().has(KpiProtocol::OTS_LOCK));
    game.set_mode(RunMode::Tower);
    game.start_run();
    game.update(|g| {
        g.skip_cine();
    });
    game.toggle_aim();
    assert!(game.read(|g| g.fx.rig.third_person && g.sim.in_third_person));
    game.toggle_camera();
    assert!(
        game.read(|g| g.fx.rig.third_person && g.sim.in_third_person),
        "OTS_LOCK must keep 3D camera locked"
    );

    // 3. Work Order modal pauses sim.time AND clears Crosshair cursor in systems.rs.
    mock::advance_ms(33);
    app.tick();
    assert_eq!(
        app.world.resource::<CursorIntent>().copied(),
        Some(CursorIntent::Crosshair)
    );
    let time_before_modal = game.read(|g| g.sim.time);
    game.update(|g| {
        g.work_order_open = true;
    });
    assert!(game.work_order_open());
    for _ in 0..5 {
        mock::advance_ms(33);
        app.tick();
    }
    assert_eq!(
        game.read(|g| g.sim.time),
        time_before_modal,
        "Work Order modal must pause Sim::step inside App::tick"
    );
    assert_ne!(
        app.world.resource::<CursorIntent>().copied(),
        Some(CursorIntent::Crosshair),
        "Work Order modal must suppress combat Crosshair cursor"
    );
    game.close_work_order();
    assert!(!game.work_order_open());
    mock::advance_ms(33);
    app.tick();
    assert!(game.read(|g| g.sim.time) > time_before_modal);
}
