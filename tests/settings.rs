//! The settings bridge: a saved change reaches the runtime sinks, and the
//! scaled surface takes a new render resolution while it is passthrough.

use mirui::core::model::ModelHandle;
use mirui::prelude::*;
use mirui::surface::framebuf::FramebufSurface;
use mirui::types::PhysicalRect;
use p0nic::install;
use p0nic::settings;
use p0nic::settings::RenderChoice;
use p0nic::surface::{ResolutionHandle, ScaledSurface};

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
    let mut app_a = App::headless(320, 180);
    let game_a = install(&mut app_a);
    let mut app_b = App::headless(320, 180);
    let game_b = install(&mut app_b);

    game_a.settings_ui().update(|state| state.open = true);
    game_a.meta_ui().update(|state| state.show(true));
    game_a.set_shop_tab(1);
    game_a.set_shop_hover(Some(3));
    game_a.toggle_pause_compact_tab();

    assert!(game_a.settings_ui().get().open);
    assert!(game_a.meta_ui().get().open && game_a.meta_ui().get().achievements);
    assert_eq!(game_a.shop_tab(), 1);
    assert_eq!(game_a.shop_hover().get(), Some(3));
    assert_eq!(game_a.pause_compact_tab().get(), 1);

    assert!(
        !game_b.settings_ui().get().open
            && !game_b.meta_ui().get().open
            && game_b.shop_tab() == 0
            && game_b.shop_hover().get().is_none()
            && game_b.pause_compact_tab().get() == 0,
        "per-Game UiState must isolate overlay and tab state across Apps"
    );

    game_a.settings_ui().update(|state| state.open = false);
    assert!(!game_a.settings_ui().get().open);

    // Tick both Apps on the same thread while on different screens to verify
    // reactive `match`/`if` branches and `GamepadDriver` resources stay isolated.
    game_a.start_run();
    app_a.tick();
    app_b.tick();
    assert_eq!(game_a.screen(), p0nic::model::Screen::Arena);
    assert_eq!(game_b.screen(), p0nic::model::Screen::Title);
}

#[test]
fn automatic_resolution_ignores_device_pixels_and_caps_both_axes() {
    let auto = RenderChoice::Window;
    for (window, expected) in [
        ((3840, 2160), (1280, 720)),
        ((2560, 1440), (1280, 720)),
        ((390, 844), (390, 844)),
        ((844, 390), (844, 390)),
        ((1080, 2400), (576, 1280)),
        ((3440, 1440), (1280, 536)),
        ((0, 0), (1, 1)),
    ] {
        assert_eq!(auto.render_size(window), expected);
    }
    for scale in [1, 2, 3, 4] {
        let inner =
            FramebufSurface::builder(390 * scale, 844 * scale, |_: &[u8], _: PhysicalRect| {})
                .scale(Fixed::from_int(i32::from(scale)))
                .build();
        let mut surface = ScaledSurface::new(inner, 0, None);
        surface.resolution_handle().request(auto);
        surface.poll_event();
        assert_eq!(surface.sizes().0, (390, 844));
    }
}

#[test]
fn presets_preserve_orientation_and_limit_extreme_aspects() {
    for (p, target) in [(720, (1280, 720)), (540, (960, 540)), (360, (640, 360))] {
        let choice = RenderChoice::Height(p);
        assert_eq!(choice.render_size((3840, 2160)), target);
        assert_eq!(choice.render_size((960, 540)), target);
        assert_eq!(choice.render_size((540, 960)), (target.1, target.0));
        assert_eq!(choice.render_size((u16::MAX, 1)), (p * 5 / 2, 1));
    }
    assert_eq!(
        RenderChoice::Scale(75).render_size((3840, 2160)),
        (960, 540)
    );
    assert_eq!(
        RenderChoice::Scale(50).render_size((3840, 2160)),
        (640, 360)
    );
}

#[test]
fn resolution_row_cycles_fixed_sizes_and_accepts_old_saves() {
    let mut app = App::headless(400, 225);
    let game = install(&mut app);
    let save = game.read(|g| g.save.clone());
    for index in [1, 2, 3, 0] {
        game.update(|g| p0nic::ui::settings::step_row_in_tab(g, 0, 2, 1));
        assert_eq!(save.render_res(), index);
        assert_eq!(settings::render_res(), index);
    }
    for index in [4, 5] {
        save.update(|s| s.set_render_res(index));
        game.update(|g| p0nic::ui::settings::step_row_in_tab(g, 0, 2, -1));
        assert_eq!(settings::render_choice(), RenderChoice::Height(360));
    }
}

#[test]
fn three_tab_settings_syncs_extended_clarity_and_touch_fields() {
    let mut app = App::headless(400, 225);
    let game = install(&mut app);
    let save = game.read(|g| g.save.clone());

    // Tab 1 row 3 = Friendly VFX opacity (`100 -> 75 -> 50 -> 25`), row 4 = Enemy Shot Outline.
    game.update(|g| p0nic::ui::settings::step_row_in_tab(g, 1, 3, 1));
    assert_eq!(save.friendly_vfx_alpha(), 75);
    assert_eq!(settings::friendly_vfx_alpha_u8(), 191);
    game.update(|g| p0nic::ui::settings::step_row_in_tab(g, 1, 4, 1));
    assert!(save.enemy_bullet_contrast());
    assert!(settings::enemy_bullet_contrast());

    // Tab 2 Touch sub-mode: left-handed toggle + Reset Touch row is confirm-only.
    game.open_settings();
    game.settings_ui().update(|s| {
        s.tab = 2;
        s.controls_sub = p0nic::ui::settings::CONTROLS_SUB_TOUCH;
    });
    game.update(|g| p0nic::ui::settings::step_row_in_tab(g, 2, 1, 1));
    assert!(save.touch_left_handed());
    // Left/Right on Row 5 must NOT accidentally reset touch defaults.
    game.update(|g| p0nic::ui::settings::step_row_in_tab(g, 2, 5, 1));
    assert!(save.touch_left_handed());
    // Confirm on Row 5 uses two-step confirm: first arms confirm_reset without wiping,
    // second executes reset and clears confirm_reset.
    game.update(|g| p0nic::ui::settings::confirm_row(g, 5));
    assert!(game.settings_ui().get().confirm_reset);
    assert!(
        save.touch_left_handed(),
        "first confirm must arm reset without wiping"
    );
    game.update(|g| p0nic::ui::settings::confirm_row(g, 5));
    assert!(!game.settings_ui().get().confirm_reset);
    assert!(!save.touch_left_handed());
}

#[test]
fn input_and_compact_layout_use_the_logical_viewport() {
    let _clock = mirui::core::time::mock::install();
    let surface = ScaledSurface::new(headless_surface(1688, 780), 1, Some((844, 390)));
    let handle = surface.resolution_handle();
    let mut app = App::new(surface);
    let game = install(&mut app);
    for preset in [RenderChoice::Height(720), RenderChoice::Height(360)] {
        handle.request(preset);
        mirui::core::time::mock::advance_ms(16);
        app.tick();
        assert_eq!(
            game.read(|g| g.input.viewport),
            [Fixed::from_int(844), Fixed::from_int(390)]
        );
        assert!(p0nic::ui::widgets::viewport_is_short());
    }
}

#[test]
fn changing_world_quality_preserves_ui_pixels_and_input_coordinates() {
    use mirui::core::time::mock;
    use mirui::ui::{OffscreenRender, Outputs, WidgetTexture};

    let _clock = mock::install();
    mock::set_ms(0);
    let surface = FramebufSurface::builder(1280, 720, |_, _| {})
        .scale(Fixed::from_int(2))
        .build();
    let mut app = App::builder(ScaledSurface::for_ui(surface, None))
        .config(p0nic::view::arena::resolution::app_config())
        .build();
    p0nic::view::arena::resolution::enable(&mut app);
    let game = install(&mut app);
    game.start_run();
    for (choice, expected) in [(0, None), (5, Some((320, 180))), (0, None)] {
        settings::apply_values(0, 0, false, 0, choice);
        for _ in 0..3 {
            mock::advance_ms(16);
            app.tick();
        }
        app.render().unwrap();
        assert_eq!(app.viewport().logical_size(), (640, 360));
        assert_eq!(app.viewport().physical_size(), (1280, 720));
        let offscreens = app.world.query::<OffscreenRender>();
        let offscreen = offscreens.iter().next();
        match expected {
            None => assert!(
                offscreen.is_none(),
                "Auto world quality draws Grid directly without redundant OffscreenRender"
            ),
            Some(size) => {
                let (entity, _) = offscreen.expect("battlefield");
                let outputs = app.world.resource::<Outputs<WidgetTexture>>().unwrap();
                let world = outputs.get(entity).expect("published world texture");
                assert_eq!((world.texture().width(), world.texture().height()), size);
            }
        }
    }
}

#[test]
fn keybind_capture_swap_cancel_and_live_combat_routing() {
    use mirui::input::event::input::PhysicalKey;
    use p0nic::input::InputMode;
    use p0nic::settings::{self, CombatAction};
    use p0nic::ui::widgets::{PromptKind, prompt_text_for};

    let mut app = App::headless(640, 360);
    let game = install(&mut app);
    let save = game.read(|g| g.save.clone());

    game.open_settings();
    game.settings_ui().update(|s| {
        s.tab = 2;
        s.controls_sub = p0nic::ui::settings::CONTROLS_SUB_KEYS;
        s.keybind_page = 1; // Actions 4..8 -> row 1 is Dash (idx 4), row 2 is Active (idx 5)
    });

    // Confirm row 1 arms capture for Dash (idx 4).
    game.update(|g| p0nic::ui::settings::confirm_row(g, 1));
    assert_eq!(game.settings_ui().get().capture_action, Some(4));

    // Escape cancels capture WITHOUT closing Settings.
    game.update(|g| {
        g.on_key(PhysicalKey::Escape, true, false);
    });
    assert!(game.settings_ui().get().open);
    assert_eq!(game.settings_ui().get().capture_action, None);

    // Re-arm Dash capture, press forbidden key (F1) -> stays armed; then press KeyZ -> binds cleanly.
    game.update(|g| p0nic::ui::settings::confirm_row(g, 1));
    game.update(|g| {
        g.on_key(PhysicalKey::F1, true, false);
    });
    assert_eq!(game.settings_ui().get().capture_action, Some(4));
    game.update(|g| {
        g.on_key(PhysicalKey::KeyZ, true, false);
    });
    assert_eq!(game.settings_ui().get().capture_action, None);
    let kb = save.keybinds();
    assert_eq!(settings::action_key_label(&kb, CombatAction::Dash), "Z");
    assert_eq!(
        prompt_text_for(InputMode::Keyboard, PromptKind::Dash, &kb),
        "Z"
    );

    // Rebind Dash onto Space (conflicts with Active) -> auto-swaps Active to Z!
    game.update(|g| p0nic::ui::settings::confirm_row(g, 1));
    game.update(|g| {
        g.on_key(PhysicalKey::Space, true, false);
    });
    let kb2 = save.keybinds();
    assert_eq!(
        settings::action_key_label(&kb2, CombatAction::Dash),
        "Space"
    );
    assert_eq!(settings::action_key_label(&kb2, CombatAction::Active), "Z");

    // Start a run and verify rebound Space triggers Dash in live combat while unbound ShiftLeft does not.
    game.close_settings();
    game.start_run();
    game.update(|g| {
        assert!(g.sim.dash.cooldown == Fixed::ZERO);
        // Unbound default ShiftLeft must NOT dash.
        g.on_key(PhysicalKey::ShiftLeft, true, false);
        assert_eq!(g.sim.dash.timer, Fixed::ZERO);
        // Bound Space MUST trigger Dash.
        g.on_key(PhysicalKey::Space, true, false);
        assert!(g.sim.dash.timer > Fixed::ZERO);
    });

    // Reset Keybinds on Row 5 uses two-step confirm before restoring defaults.
    game.open_settings();
    game.settings_ui().update(|s| {
        s.tab = 2;
        s.controls_sub = p0nic::ui::settings::CONTROLS_SUB_KEYS;
    });
    game.update(|g| p0nic::ui::settings::confirm_row(g, 5));
    assert!(game.settings_ui().get().confirm_reset);
    assert_eq!(
        settings::action_key_label(&save.keybinds(), CombatAction::Dash),
        "Space",
        "first confirm arms keybind reset without wiping"
    );
    game.update(|g| p0nic::ui::settings::confirm_row(g, 5));
    assert!(!game.settings_ui().get().confirm_reset);
    let kb3 = save.keybinds();
    assert_eq!(
        settings::action_key_label(&kb3, CombatAction::Dash),
        "Shift"
    );
    assert_eq!(
        settings::action_key_label(&kb3, CombatAction::Active),
        "Space"
    );
}

#[test]
fn v17_settings_fullscreen_save_transfer_vu_targets_and_zero_overflow() {
    use mirui::core::time::mock;
    use mirui::ui::{ComputedRect, branch::is_hidden_in_tree, widgets::Text};
    use p0nic::i18n::Lang;
    use p0nic::ui::settings::{SaveTransferStatus, TAB_COUNT, save_transfer_status};

    let _clock = mock::install();
    assert_eq!(TAB_COUNT, 4, "Settings exposes 4 tabs including Save");

    // 1. Verify Fullscreen row (Tab 0 Row 5) & Save Transfer status feedback.
    mock::set_ms(0);
    let mut app = App::headless(1280, 720);
    let game = install(&mut app);
    game.open_settings();
    assert_eq!(game.settings_ui().get().row_count(), 6);

    let initial_fs = game.is_fullscreen();
    game.update(|g| p0nic::ui::settings::step_row_in_tab(g, 0, 5, 1));
    assert_ne!(game.is_fullscreen(), initial_fs, "Row 5 toggles fullscreen");
    game.update(|g| p0nic::ui::settings::step_row_in_tab(g, 0, 5, 1));
    assert_eq!(game.is_fullscreen(), initial_fs, "Row 5 toggles back");

    game.settings_ui().update(|s| s.tab = 3);
    assert_eq!(save_transfer_status(&game), SaveTransferStatus::Idle);
    game.update(|g| p0nic::ui::settings::confirm_row(g, 0));
    assert_eq!(save_transfer_status(&game), SaveTransferStatus::Exported);
    assert!(game.import_save_code("INVALID_PAYLOAD").is_err());

    // 2. Verify zero overflow across all 4 tabs on extreme & standard viewports,
    //    plus >= 28px touch/click height on desktop volume controls.
    for (w, h) in [(400, 225), (640, 294), (390, 844), (960, 640), (1280, 720)] {
        mock::set_ms(0);
        let mut app = App::headless(w, h);
        let game = install(&mut app);
        game.set_lang(Lang::En);
        game.open_settings();
        for tab in 0..TAB_COUNT {
            game.settings_ui().update(|s| s.tab = tab);
            for _ in 0..4 {
                mock::advance_ms(16);
                app.tick();
            }
            let world = &app.world;
            for (entity, text) in world.query::<Text>().iter() {
                if is_hidden_in_tree(world, entity) {
                    continue;
                }
                let Some(rect) = world.get::<ComputedRect>(entity).map(|r| r.0) else {
                    continue;
                };
                if rect.w <= Fixed::ZERO || rect.h <= Fixed::ZERO {
                    continue;
                }
                assert!(
                    rect.x >= Fixed::ZERO
                        && rect.y >= Fixed::ZERO
                        && rect.x + rect.w <= Fixed::from(w)
                        && rect.y + rect.h <= Fixed::from(h),
                    "{w}x{h} tab {tab}: text '{}' overflowed viewport: {rect:?}",
                    text.resolve(None)
                );
            }
            if tab == 0 && w >= 960 {
                let plus_rect = world
                    .query::<Text>()
                    .iter()
                    .find(|(e, t)| !is_hidden_in_tree(world, *e) && t.resolve(None) == "+")
                    .and_then(|(e, _)| world.get::<mirui::ui::Parent>(e).map(|p| p.0))
                    .and_then(|p| world.get::<ComputedRect>(p).map(|r| r.0))
                    .expect("desktop volume + button");
                assert!(
                    plus_rect.h >= Fixed::from_int(28),
                    "{w}x{h}: volume control button height must be >= 28px (got {:?})",
                    plus_rect.h
                );
            }
        }
    }
}

#[test]
fn v17_settings_save_code_input_handles_veteran_codes_over_512_chars() {
    use mirui::core::time::mock;
    use mirui::input::event::input::{InputEvent, PointerButton, PointerKind};
    use mirui::input::event::sim::{SimCommand, SimulatedInput, sim_input_system};
    use mirui::ui::{
        ComputedRect,
        branch::is_hidden_in_tree,
        widgets::{Text, TextEditing},
    };
    use p0nic::data::{CharacterId, EnemyId, ItemId, WeaponId};
    use p0nic::sim::{MetaState, RunHistoryEntry};
    use p0nic::ui::settings::{SaveCodeInputField, SaveTransferStatus, save_transfer_status};

    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::headless(1280, 720);
    app.add_system(sim_input_system::system());
    let game = install(&mut app);

    // Build a realistic high-entropy veteran MetaState whose exported P0N1- transfer code exceeds 512 chars.
    let mut prng = 0x5EED_CAFEu32;
    let mut next_u32 = || {
        prng = prng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        prng
    };
    let mut veteran = MetaState {
        runs: 120,
        wins: 47,
        playtime_ms: 98_765_432,
        best_wave: 20,
        boss_kills: 63,
        graze: 4_321,
        ..MetaState::default()
    };
    for (i, id) in ItemId::ALL.iter().enumerate() {
        veteran.record_item(*id, (next_u32() % 4 + 1) as u8);
        veteran.item_count[i] = (next_u32() % 500 + 1) as u16;
    }
    for (i, id) in WeaponId::ALL.iter().enumerate() {
        veteran.record_weapon(*id, (next_u32() % 4 + 1) as u8);
        veteran.weapon_count[i] = (next_u32() % 400 + 1) as u16;
    }
    for (i, id) in EnemyId::ALL.iter().enumerate() {
        veteran.record_enemy_seen(*id);
        veteran.enemy_kills[i] = next_u32() % 9_000 + 17;
    }
    for i in 0..CharacterId::ALL.len() {
        veteran.char_runs[i] = (next_u32() % 300 + 1) as u16;
        veteran.char_wins[i] = (next_u32() % 90 + 1) as u16;
        veteran.char_best[i] = (next_u32() % 20 + 1) as u16;
        veteran.char_stamps[i] = (next_u32() & 0x7F) as u8;
    }
    for i in 0..10u32 {
        veteran.push_history(RunHistoryEntry {
            character: (next_u32() % 18) as u8,
            mode_flags: (next_u32() & 0xFF) as u8,
            reached: (next_u32() % 40 + 1) as u16,
            kills: next_u32() % 50_000 + i,
            ending: (next_u32() % 6) as u8,
            score: next_u32() % 999_999,
        });
    }
    let veteran_bytes = veteran.encode();
    game.update(|g| {
        g.save.update(|s| {
            s.runs = 120;
            s.victories = 47;
            s.total_kills = 9_999;
            s.meta_bytes = veteran_bytes.clone();
        });
        g.sim.set_meta(veteran);
    });
    let expected_code = game.read(|g| g.save.read(|s| s.export_code()));
    assert!(
        expected_code.starts_with("P0N1-"),
        "expected P0N1- prefix, got {}",
        &expected_code[..expected_code.len().min(12)]
    );
    assert!(
        expected_code.len() > 512,
        "veteran save code must exceed old 512-byte TextInput cap (got {} chars)",
        expected_code.len()
    );

    // Open Settings Tab 3 and verify Export populates the full untruncated code into SaveCodeInputField.
    game.settings_ui().update(|s| {
        s.open = true;
        s.tab = 3;
    });
    for _ in 0..4 {
        mock::advance_ms(16);
        app.tick();
        app.render().unwrap();
    }

    let tap_entity = |app: &mut App<_, _>, entity: mirui::ecs::Entity| {
        let rect = app
            .world
            .get::<ComputedRect>(entity)
            .expect("button rect")
            .0;
        let x = rect.x + rect.w / 2;
        let y = rect.y + rect.h / 2;
        for event in [
            InputEvent::PointerDown {
                id: 1,
                x,
                y,
                kind: PointerKind::Mouse,
                button: PointerButton::Primary,
            },
            InputEvent::PointerUp {
                id: 1,
                x,
                y,
                kind: PointerKind::Mouse,
                button: PointerButton::Primary,
            },
        ] {
            app.add_resource(SimulatedInput::new(vec![SimCommand::at(0, event)]));
            mock::advance_ms(16);
            app.tick();
            app.render().unwrap();
        }
    };

    let (export_btn, import_btn) = {
        let world = &app.world;
        let find_btn = |label: &str| {
            world
                .query::<Text>()
                .iter()
                .find(|(e, t)| !is_hidden_in_tree(world, *e) && t.resolve(None) == label)
                .and_then(|(e, _)| world.get::<mirui::ui::Parent>(e).map(|p| p.0))
                .expect("Tab 3 button")
        };
        (find_btn("导出"), find_btn("导入"))
    };

    tap_entity(&mut app, export_btn);
    // Headless has no OS clipboard so export opens the fallback copy modal; close it before tapping Import.
    if game.copy_modal_open() {
        game.close_copy_modal();
        mock::advance_ms(16);
        app.tick();
    }

    let field_text = {
        let world = &app.world;
        let field = world
            .query::<SaveCodeInputField>()
            .iter()
            .next()
            .map(|(e, _)| e)
            .expect("SaveCodeInputField");
        world
            .get::<TextEditing>(field)
            .expect("TextEditing")
            .read(|s| s.to_string())
    };
    assert_eq!(
        field_text.len(),
        expected_code.len(),
        "SaveCodeInputField must not truncate veteran save codes > 512 chars"
    );
    assert_eq!(field_text, expected_code);

    // Wipe live save to fresh defaults, then tap Import using the full field text!
    game.update(|g| {
        g.save.update(|s| {
            s.runs = 0;
            s.victories = 0;
            s.total_kills = 0;
            s.meta_bytes.clear();
        });
        g.sim.set_meta(MetaState::default());
    });
    tap_entity(&mut app, import_btn);

    assert_eq!(
        save_transfer_status(&game),
        SaveTransferStatus::Imported,
        "importing full >512-char veteran save code must succeed"
    );
    game.read(|g| {
        assert_eq!(g.save.runs(), 120);
        assert_eq!(g.save.victories(), 47);
        assert_eq!(g.save.total_kills(), 9_999);
        assert_eq!(g.save.meta_bytes(), veteran_bytes);
    });
}
