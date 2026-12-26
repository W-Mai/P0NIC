//! The results screen shows the run: the hero as its items left it, and one
//! model per weapon and item it collected. Both are gone once it leaves.

use mirui::core::model::ModelHandle;
use mirui::core::time::mock;
use mirui::prelude::{App, RendererFactory, Surface};
use mirui::surface::framebuf::FramebufSurface;
use mirui::types::{Fixed, PhysicalRect};
use p0nic::data::{ItemId, WeaponId};
use p0nic::install;
use p0nic::model::Autoplay;
use p0nic::sim::{ItemInst, WeaponInst};
use p0nic::view::arena::stage::portrait_mounted;
use p0nic::view::menu::mounted_cards;

fn flush(_: &[u8], _area: PhysicalRect) {}

/// A few frames, so layout settles and the stages reconcile.
fn settle<B: Surface, F: RendererFactory<B>>(app: &mut App<B, F>) {
    for _ in 0..8 {
        mock::advance_ms(16);
        app.tick();
    }
}

fn weapon(def: WeaponId) -> WeaponInst {
    WeaponInst {
        def,
        tier: 2,
        ring_slot: 0,
        cooldown: Fixed::ZERO,
        cooldown_total: Fixed::ONE,
        aim: Fixed::ZERO,
        swing: Fixed::ZERO,
        swing_dir: Fixed::ZERO,
        idle_angle: Fixed::ZERO,
    }
}

#[test]
fn results_show_the_dressed_hero_and_what_the_run_collected() {
    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::new(
        FramebufSurface::builder(1280, 720, flush as fn(&[u8], PhysicalRect))
            .scale(Fixed::ONE)
            .build(),
    );
    let game = install(&mut app);
    game.select_weapon(WeaponId::Missile);
    game.set_mode(p0nic::sim::RunMode::Classic);
    game.confirm();
    game.confirm();
    game.confirm();
    game.set_autoplay(Autoplay::Off);
    game.update(|state| {
        state.sim.weapons.clear();
        for def in [WeaponId::Missile, WeaponId::FireStrike] {
            state.sim.weapons.push(weapon(def));
        }
        for (def, tier) in [
            (ItemId::FireSeed, 0),
            (ItemId::LieFlat, 0),
            (ItemId::Magnet, 0),
        ] {
            state.sim.items.push(ItemInst { def, tier });
        }
    });
    settle(&mut app);
    assert_eq!(mounted_cards(), 0, "the arena shows no collected cells");
    assert_eq!(portrait_mounted(), 0, "the arena shows no portrait");

    game.abandon();
    settle(&mut app);
    assert!(
        portrait_mounted() >= 2,
        "the portrait holds the body and its shadow"
    );
    assert_eq!(
        mounted_cards(),
        5,
        "one model per weapon and item the run held"
    );

    game.back_to_title();
    settle(&mut app);
    assert_eq!(mounted_cards(), 0, "the cells leave with the screen");
    assert_eq!(portrait_mounted(), 0, "the portrait leaves with the screen");
}

#[test]
fn gear_page_reuses_the_same_sockets_when_the_phone_rotates() {
    use mirui::ui::ComputedRect;
    use p0nic::model::ResultsTab;
    use p0nic::sim::{Phase, RunMode};
    use p0nic::view::menu::CardSlot;

    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::headless(390, 758);
    let game = install(&mut app);
    game.set_mode(RunMode::Classic);
    game.start_run();
    game.update(|g| {
        g.skip_cine();
        for i in 0..8 {
            g.sim.items.push(ItemInst {
                def: ItemId::ALL[i],
                tier: 1 + (i % 4) as u8,
            });
        }
    });
    settle(&mut app);
    assert_eq!(mounted_cards(), 0);
    game.update(|g| g.sim.phase = Phase::Defeat);
    settle(&mut app);
    game.show_results_tab(ResultsTab::Gear(1));

    let mut socket = None;
    for (width, height, side) in [
        (390, 758, 46),
        (320, 240, 24),
        (568, 278, 34),
        (710, 363, 46),
    ] {
        app.resize(width, height);
        settle(&mut app);
        assert_eq!(game.results_tab(), ResultsTab::Gear(1));
        assert_eq!(mounted_cards(), 3, "one weapon and two items on page two");
        let slots = app.world.query::<CardSlot>();
        let mut visible = slots
            .iter()
            .filter(|(_, c)| c.slot == 6 && game.read(|g| (c.live)(g)))
            .filter_map(|(e, _)| app.world.get::<ComputedRect>(e).map(|r| (e, r.0)))
            .filter(|(_, r)| r.w > Fixed::ZERO && r.h > Fixed::ZERO);
        let (entity, rect) = visible.next().expect("first item socket on page two");
        assert!(
            visible.next().is_none(),
            "duplicate item cell after rotation"
        );
        assert_eq!(rect.w, Fixed::from_int(side));
        assert_eq!(rect.h, rect.w);
        assert_eq!(
            *socket.get_or_insert(entity),
            entity,
            "the same socket should resize in place"
        );
    }
}

#[test]
fn small_results_keep_revival_and_notifications_separate_and_inspect_the_last_item() {
    use mirui::input::event::input::PointerKind;
    use mirui::input::event::sim::{SimCommand, SimulatedInput, sim_input_system};
    use mirui::surface::InputEvent;
    use mirui::ui::{ComputedRect, widgets::Text};
    use p0nic::input::{InputMode, NavDir, UiAction};
    use p0nic::model::{ResultsTab, Screen};
    use p0nic::sim::{Phase, RunMode};
    use p0nic::view::menu::{CardSlot, card_focus};

    let _clock = mock::install();
    for (w, h) in [(320, 240), (400, 225), (540, 278), (390, 844), (800, 540)] {
        mock::set_ms(0);
        let mut app = App::new(
            FramebufSurface::builder(w, h, flush as fn(&[u8], PhysicalRect))
                .scale(Fixed::ONE)
                .build(),
        );
        let game = install(&mut app);
        app.add_system(sim_input_system::system());
        game.set_mode(RunMode::Classic);
        game.start_run();
        game.update(|g| {
            g.skip_cine();
            g.set_lang(p0nic::i18n::Lang::En);
            g.set_input_mode(InputMode::Touch);
            for i in 0..19 {
                g.sim.items.push(ItemInst {
                    def: if i == 18 {
                        ItemId::Magnet
                    } else {
                        ItemId::FireSeed
                    },
                    tier: 2,
                });
            }
            g.sim.kills = 150;
            g.sim.player.hp = Fixed::ZERO;
            g.sim.phase = Phase::Defeat;
        });
        settle(&mut app);
        assert_eq!(game.screen(), Screen::Results);
        assert_eq!(game.results_tab(), ResultsTab::Report);
        let label = |app: &App<_, _>, name: &str| {
            app.world
                .query::<Text>()
                .iter()
                .filter(|(_, t)| t.resolve(None) == name)
                .filter_map(|(e, _)| app.world.get::<ComputedRect>(e).map(|c| c.0))
                .find(|r| r.w > Fixed::ZERO && r.h > Fixed::ZERO)
                .unwrap_or_else(|| panic!("{w}x{h}: missing {name}"))
        };
        let tap = |app: &mut App<_, _>, r: mirui::types::Rect| {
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
            }
            settle(app);
        };
        let title = label(&app, "Defeat");
        let notice = label(&app, "Achievement");
        let restart = label(&app, "Restart");
        let revive = label(&app, "Revive +35% debt");
        let back = label(&app, "Title");
        assert!(title.y + title.h < notice.y && notice.y + notice.h < revive.y);
        assert!(revive.x >= restart.x + restart.w && revive.x + revive.w <= back.x);
        assert!(back.x + back.w <= Fixed::from(w));
        assert!(revive.y + revive.h <= Fixed::from(h));
        game.update(|g| {
            for (dir, expected) in [
                (NavDir::Right, 2),
                (NavDir::Right, 1),
                (NavDir::Left, 2),
                (NavDir::Left, 0),
            ] {
                assert!(g.dispatch_action(UiAction::Nav(dir)));
                assert_eq!(g.focus_index, expected);
            }
        });
        let build = label(&app, "Build");
        tap(&mut app, build);
        assert_eq!(game.results_tab(), ResultsTab::Gear(0));
        for i in 1..=3 {
            let advance = label(&app, ">");
            tap(&mut app, advance);
            assert_eq!(game.results_tab(), ResultsTab::Gear(i));
            let marker = label(&app, &format!("{}/4", i + 1));
            assert!(marker.y + marker.h <= notice.y);
        }
        assert_eq!(
            mounted_cards(),
            2,
            "one weapon and one item on the last page"
        );
        let cell = app
            .world
            .query::<CardSlot>()
            .iter()
            .filter(|(_, c)| c.slot == 6 && game.read(|g| (c.live)(g)))
            .filter_map(|(e, _)| app.world.get::<ComputedRect>(e).map(|c| c.0))
            .find(|r| r.w > Fixed::ZERO && r.h > Fixed::ZERO)
            .unwrap();
        tap(&mut app, cell);
        assert_eq!(card_focus(), Some(6));
        let magnet = p0nic::i18n::phrase(ItemId::Magnet.def().name);
        label(&app, magnet.pick(p0nic::i18n::Lang::En.locale()));
        game.update(|g| assert!(g.dispatch_action(UiAction::TabNext)));
        settle(&mut app);
        assert_eq!(game.results_tab(), ResultsTab::Records);
        game.update(|g| assert!(g.dispatch_action(UiAction::TabPrev)));
        assert_eq!(game.results_tab(), ResultsTab::Gear(3));
        mock::advance_ms(120_000);
        settle(&mut app);
        assert_eq!(revive, label(&app, "Revive +35% debt"));
        tap(&mut app, revive);
        assert_eq!(game.screen(), Screen::Arena);
        assert_eq!(game.hud().debt_pct, 35);
        assert_eq!(p0nic::ui::achievements::banner_showing(&game), None);
    }
}

#[test]
fn revival_previews_the_effective_charge_and_does_not_consume_the_pass() {
    use mirui::ui::{ComputedRect, widgets::Text};
    use p0nic::sim::{Phase, RunMode};

    let _clock = mock::install();
    for (width, height, pass) in [(390, 844, true), (400, 225, false), (1280, 720, false)] {
        mock::set_ms(0);
        let mut app = App::headless(width, height);
        let game = install(&mut app);
        game.set_mode(RunMode::Classic);
        game.start_run();
        game.update(|g| {
            g.skip_cine();
            g.set_lang(p0nic::i18n::Lang::En);
            g.sim.add_tech_debt(90, false);
            if pass {
                g.sim.items.push(ItemInst {
                    def: ItemId::BuckPass,
                    tier: 1,
                });
            }
            g.sim.player.hp = Fixed::ZERO;
            g.sim.phase = Phase::Defeat;
        });
        settle(&mut app);
        let amount = if pass { 0 } else { 10 };
        let label = format!("+{amount}%");
        assert!(
            app.world.query::<Text>().iter().any(|(e, t)| {
                let text = t.resolve(None);
                text.contains("Revive")
                    && text.contains(&label)
                    && app
                        .world
                        .get::<ComputedRect>(e)
                        .is_some_and(|c| c.0.w > Fixed::ZERO && c.0.h > Fixed::ZERO)
            }),
            "{width}x{height}: preview {label}"
        );
        assert!(!game.read(|g| g.sim.debt.buck_pass_used));
        game.hotfix_revive();
        settle(&mut app);
        assert_eq!(game.hud().debt_pct, 90 + amount);
        assert_eq!(game.read(|g| g.sim.debt.buck_pass_used), pass);
    }
}

#[test]
fn abandoning_never_offers_a_phantom_revive_or_awards_a_new_ending() {
    use mirui::ui::{ComputedRect, widgets::Text};
    use p0nic::input::UiAction;
    use p0nic::model::Screen;
    for (w, h) in [(400, 225), (1280, 720)] {
        let _clock = mock::install();
        mock::set_ms(0);
        let mut app = App::headless(w, h);
        let game = install(&mut app);
        game.set_mode(p0nic::sim::RunMode::Classic);
        game.start_run();
        game.set_lang(p0nic::i18n::Lang::En);
        settle(&mut app);
        game.abandon();
        settle(&mut app);
        assert_eq!(game.screen(), Screen::Results);
        assert!(!game.read(|g| g.sim.can_hotfix_revive()));
        game.update(|g| {
            g.dispatch_action(UiAction::Reroll);
            assert_eq!(g.screen, Screen::Results);
            assert_eq!(g.save.runs(), 0);
            assert_eq!(g.sim.meta.endings, 0);
        });
        let visible = |needle: &str| {
            app.world.query::<Text>().iter().any(|(e, t)| {
                t.resolve(None).contains(needle)
                    && app
                        .world
                        .get::<ComputedRect>(e)
                        .is_some_and(|c| c.0.w > Fixed::ZERO && c.0.h > Fixed::ZERO)
            })
        };
        assert!(visible("Retired"));
        assert!(!visible("Revive"));
        assert!(!visible("Promoted to Customer"));
    }
}

#[test]
fn result_awards_share_space_with_the_report_and_end_when_leaving_it() {
    use mirui::ui::{branch::is_hidden_in_tree, widgets::Text};
    use p0nic::{
        i18n::Lang,
        input::InputMode,
        model::Screen,
        sim::{Phase, RunMode},
        ui::achievements::banner_showing,
    };
    let _clock = mock::install();
    for restart in [true, false] {
        mock::set_ms(0);
        let mut app = App::headless(320, 240);
        let game = install(&mut app);
        game.set_mode(RunMode::Classic);
        game.start_run();
        game.update(|g| {
            g.skip_cine();
            g.set_lang(Lang::En);
            g.set_input_mode(InputMode::Touch);
            g.sim.add_tech_debt(56, false);
            g.sim.reduce_tech_debt(56);
            g.sim.meta.runs = 20;
            g.sim.kills = 300;
            g.sim.player.hp = Fixed::ZERO;
            g.sim.phase = Phase::Defeat;
        });
        settle(&mut app);
        app.render().unwrap();
        let visible = |app: &App<_, _>, name: &str| {
            app.world
                .query::<Text>()
                .iter()
                .any(|(e, t)| !is_hidden_in_tree(&app.world, e) && t.resolve(None).contains(name))
        };
        assert_eq!(game.screen(), Screen::Results);
        assert!(visible(&app, "Achievement"));
        let first = banner_showing(&game).unwrap();
        mock::advance_ms(2700);
        settle(&mut app);
        app.render().unwrap();
        assert!(visible(&app, "Peak 56%"));
        mock::advance_ms(2000);
        settle(&mut app);
        app.render().unwrap();
        assert!(visible(&app, "Achievement"));
        assert_ne!(banner_showing(&game), Some(first));
        if restart {
            game.confirm();
        } else {
            game.back_to_title();
        }
        for _ in 0..4 {
            settle(&mut app);
            app.render().unwrap();
            assert_ne!(game.screen(), Screen::Results);
            assert_eq!(banner_showing(&game), None);
            assert!(!visible(&app, "Achievement unlocked"));
            mock::advance_ms(5000);
        }
    }
}

#[test]
fn v17_mobile_portrait_results_keeps_outcome_headline_when_review_is_present() {
    use mirui::ui::{ComputedRect, branch::is_hidden_in_tree, widgets::Text};
    use p0nic::i18n::Lang;
    use p0nic::input::InputMode;
    use p0nic::model::Screen;
    use p0nic::sim::{Phase, RunMode};

    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::headless(390, 844);
    let game = install(&mut app);
    game.set_mode(RunMode::Classic);
    game.start_run();
    game.update(|g| {
        g.skip_cine();
        g.set_lang(Lang::En);
        g.set_input_mode(InputMode::Touch);
        g.sim.clocked_out = true;
        g.sim.phase = Phase::Victory;
    });
    settle(&mut app);
    assert_eq!(game.screen(), Screen::Results);
    assert!(game.read(p0nic::model::Game::has_review));

    let find_visible = |needle: &str| {
        app.world
            .query::<Text>()
            .iter()
            .filter(|(e, t)| !is_hidden_in_tree(&app.world, *e) && t.resolve(None) == needle)
            .filter_map(|(e, _)| app.world.get::<ComputedRect>(e).map(|r| r.0))
            .find(|r| r.w > Fixed::ZERO && r.h > Fixed::ZERO)
    };
    let headline = find_visible("Clocked out").expect("bold portrait outcome headline");
    let review_btn = find_visible("Win · OT").expect("overtime review card button");
    assert!(
        headline.y + headline.h <= review_btn.y,
        "portrait outcome headline ({headline:?}) must stay clear above tabs/review ({review_btn:?})"
    );
    assert!(headline.h >= Fixed::from_int(28));
}

#[test]
fn v18_results_receipt_png_endless_overtime_and_badges_across_viewports() {
    use mirui::input::event::input::{PointerButton, PointerKind};
    use mirui::input::event::sim::{SimCommand, SimulatedInput, sim_input_system};
    use mirui::surface::InputEvent;
    use mirui::ui::{ComputedRect, branch::is_hidden_in_tree, widgets::Text};
    use p0nic::i18n::Lang;
    use p0nic::input::InputMode;
    use p0nic::model::Screen;
    use p0nic::receipt_png::ReceiptPngStatus;
    use p0nic::sim::{KpiProtocol, Phase, RunMode};

    let _clock = mock::install();

    let find_visible_text = |app: &App<_, _>, needle: &str| {
        app.world
            .query::<Text>()
            .iter()
            .filter(|(e, t)| !is_hidden_in_tree(&app.world, *e) && t.resolve(None) == needle)
            .filter_map(|(e, _)| app.world.get::<ComputedRect>(e).map(|r| r.0))
            .find(|r| r.w > Fixed::ZERO && r.h > Fixed::ZERO)
    };

    let tap_rect = |app: &mut App<_, _>, r: mirui::types::Rect| {
        let (x, y) = (r.x + r.w / 2, r.y + r.h / 2);
        for event in [
            InputEvent::PointerDown {
                kind: PointerKind::Touch,
                id: 0,
                x,
                y,
                button: PointerButton::Primary,
            },
            InputEvent::PointerUp {
                kind: PointerKind::Touch,
                id: 0,
                x,
                y,
                button: PointerButton::Primary,
            },
        ] {
            app.add_resource(SimulatedInput::new(vec![SimCommand::at(0, event)]));
            mock::advance_ms(16);
            app.tick();
        }
        settle(app);
    };

    // 1. Desktop (1280x720) & Portrait Phone (390x844): Receipt PNG export status,
    //    Archetype + KPI Heat badges, Endless Lap 1 CTA -> Arena Lap 1, and hiding after death.
    for (w, h, input_mode) in [
        (1280, 720, InputMode::Keyboard),
        (390, 844, InputMode::Touch),
    ] {
        mock::set_ms(0);
        let mut app = App::headless(w, h);
        let game = install(&mut app);
        app.add_system(sim_input_system::system());
        game.set_lang(Lang::En);
        game.set_mode(RunMode::Tower);
        game.toggle_kpi_protocol(KpiProtocol::ELITE_QUOTA);
        game.toggle_kpi_protocol(KpiProtocol::GLASS_KPI);
        game.start_run();
        game.update(|g| {
            g.skip_cine();
            g.set_input_mode(input_mode);
            g.sim.items.push(ItemInst {
                def: ItemId::DropDb,
                tier: 4,
            });
            g.sim.phase = Phase::Victory;
        });
        settle(&mut app);
        assert_eq!(game.screen(), Screen::Results, "{w}x{h}: should be Results");
        assert!(
            game.hud().can_continue_endless,
            "{w}x{h}: Tower victory while alive must allow Endless Lap"
        );

        // Verify 6-Ring Archetype & KPI Heat badges are visible and on-screen.
        let arch = find_visible_text(&app, "Build: Drop-DB Nuke")
            .unwrap_or_else(|| panic!("{w}x{h}: missing Archetype badge"));
        let kpi = find_visible_text(&app, "KPI +55% · Heat 6")
            .unwrap_or_else(|| panic!("{w}x{h}: missing KPI Heat badge"));
        for (name, r) in [("Archetype", arch), ("KPI", kpi)] {
            assert!(
                r.x >= Fixed::ZERO
                    && r.y >= Fixed::ZERO
                    && r.x + r.w <= Fixed::from_int(i32::from(w))
                    && r.y + r.h <= Fixed::from_int(i32::from(h)),
                "{w}x{h}: {name} badge overflowed: {r:?}"
            );
        }

        // Verify Receipt PNG button and dynamic status feedback on tap + Shared/Failed states.
        let png_btn = find_visible_text(&app, "Receipt PNG")
            .unwrap_or_else(|| panic!("{w}x{h}: missing Receipt PNG button"));
        assert!(
            png_btn.x >= Fixed::ZERO
                && png_btn.y >= Fixed::ZERO
                && png_btn.x + png_btn.w <= Fixed::from_int(i32::from(w))
                && png_btn.y + png_btn.h <= Fixed::from_int(i32::from(h)),
            "{w}x{h}: Receipt PNG button overflowed: {png_btn:?}"
        );
        assert_eq!(game.receipt_png_status(), ReceiptPngStatus::Idle);
        tap_rect(&mut app, png_btn);
        assert_ne!(
            game.receipt_png_status(),
            ReceiptPngStatus::Idle,
            "{w}x{h}: tapping Receipt PNG must invoke export_receipt_png"
        );
        let expected_after = match game.receipt_png_status() {
            ReceiptPngStatus::Saved => "PNG Saved",
            ReceiptPngStatus::Shared => "PNG Shared",
            ReceiptPngStatus::Failed => "Export Failed",
            ReceiptPngStatus::Idle => unreachable!(),
        };
        assert!(
            find_visible_text(&app, expected_after).is_some(),
            "{w}x{h}: button should reflect status '{expected_after}'"
        );
        for (status, label) in [
            (ReceiptPngStatus::Shared, "PNG Shared"),
            (ReceiptPngStatus::Failed, "Export Failed"),
            (ReceiptPngStatus::Idle, "Receipt PNG"),
        ] {
            game.update(|g| g.receipt_png_status = status);
            settle(&mut app);
            assert!(
                find_visible_text(&app, label).is_some(),
                "{w}x{h}: status {status:?} should display '{label}'"
            );
        }

        // Verify Chinese localization of Endless + Receipt PNG + Archetype + KPI badges.
        game.set_lang(Lang::Zh);
        settle(&mut app);
        assert!(find_visible_text(&app, "保存小票").is_some());
        assert!(find_visible_text(&app, "流派: 删库跑路核爆流").is_some());
        assert!(find_visible_text(&app, "KPI +55% · 热 6").is_some());
        let expected_zh_endless = if w >= 960 {
            "继续无尽加班 Lap 1"
        } else {
            "无尽加班 Lap 1"
        };
        assert!(
            find_visible_text(&app, expected_zh_endless).is_some(),
            "{w}x{h}: missing zh endless button '{expected_zh_endless}'"
        );

        // Switch back to EN and tap Endless Lap 1 -> returns to Arena Lap 1!
        game.set_lang(Lang::En);
        settle(&mut app);
        let endless_btn = find_visible_text(&app, "Endless Lap 1")
            .unwrap_or_else(|| panic!("{w}x{h}: missing Endless Lap 1 button"));
        assert!(
            endless_btn.x >= Fixed::ZERO
                && endless_btn.y >= Fixed::ZERO
                && endless_btn.x + endless_btn.w <= Fixed::from_int(i32::from(w))
                && endless_btn.y + endless_btn.h <= Fixed::from_int(i32::from(h)),
            "{w}x{h}: Endless button overflowed: {endless_btn:?}"
        );
        tap_rect(&mut app, endless_btn);
        assert_eq!(
            game.screen(),
            Screen::Arena,
            "{w}x{h}: tapping Endless Lap 1 must return to Arena"
        );
        assert_eq!(game.read(|g| g.sim.tower.lap), 1);
        assert!(game.hud().endless_continued);

        // Dying during Endless Overtime hides the Endless Lap CTA on Results!
        game.update(|g| {
            g.skip_cine();
            g.sim.player.hp = Fixed::ZERO;
            g.sim.player.alive = false;
            g.sim.phase = Phase::Defeat;
        });
        settle(&mut app);
        assert_eq!(game.screen(), Screen::Results);
        assert!(
            !game.hud().can_continue_endless,
            "{w}x{h}: dead endless run must disable Endless continuation"
        );
        assert!(
            find_visible_text(&app, "Endless Lap 2").is_none()
                && find_visible_text(&app, "Endless Lap 1").is_none(),
            "{w}x{h}: Endless Lap CTA must be hidden after death"
        );
    }

    // 2. Verify zero text overflow across all 6 target viewports on Victory Results.
    for (w, h) in [
        (1280, 720),
        (960, 640),
        (390, 844),
        (844, 390),
        (640, 294),
        (400, 225),
    ] {
        mock::set_ms(0);
        let mut app = App::headless(w, h);
        let game = install(&mut app);
        game.set_lang(Lang::En);
        game.set_mode(RunMode::Tower);
        game.toggle_kpi_protocol(KpiProtocol::TEMPO_996);
        game.start_run();
        game.update(|g| {
            g.skip_cine();
            g.sim.phase = Phase::Victory;
        });
        settle(&mut app);
        assert_eq!(game.screen(), Screen::Results);
        assert!(
            find_visible_text(&app, "Receipt PNG").is_some(),
            "{w}x{h}: Receipt PNG button must be visible"
        );
        assert!(
            find_visible_text(&app, "Endless Lap 1").is_some(),
            "{w}x{h}: Endless Lap 1 button must be visible"
        );
        for (e, t) in app.world.query::<Text>().iter() {
            if is_hidden_in_tree(&app.world, e) {
                continue;
            }
            let Some(r) = app.world.get::<ComputedRect>(e).map(|c| c.0) else {
                continue;
            };
            if r.w <= Fixed::ZERO || r.h <= Fixed::ZERO {
                continue;
            }
            assert!(
                r.x >= Fixed::ZERO
                    && r.y >= Fixed::ZERO
                    && r.x + r.w <= Fixed::from_int(i32::from(w))
                    && r.y + r.h <= Fixed::from_int(i32::from(h)),
                "Results {w}x{h}: text '{}' overflowed viewport: {r:?}",
                t.resolve(None)
            );
        }

        // Desktop footer parent-containment check (EN + ZH + "Export Failed"):
        // guarantees keycaps (`Enter`, `Esc`, `C`) and labels never clip past their button edges.
        if w >= 1024 {
            for (lang, labels) in [
                (
                    Lang::En,
                    &[
                        "Restart",
                        "Enter",
                        "Copy Receipt",
                        "Export Failed",
                        "Back to Title",
                        "Esc",
                    ][..],
                ),
                (
                    Lang::Zh,
                    &[
                        "重新开始",
                        "Enter",
                        "复制战报",
                        "保存失败",
                        "返回标题",
                        "Esc",
                    ][..],
                ),
            ] {
                game.set_lang(lang);
                game.update(|g| {
                    g.receipt_png_status = p0nic::receipt_png::ReceiptPngStatus::Failed;
                });
                settle(&mut app);
                let i18n_res = app.world.resource::<mirui::core::i18n::I18n>();
                for &needle in labels {
                    let found = app.world.query::<Text>().iter().find_map(|(e, t)| {
                        if is_hidden_in_tree(&app.world, e) {
                            return None;
                        }
                        if t.resolve(i18n_res).as_ref() != needle {
                            return None;
                        }
                        let tr = app.world.get::<ComputedRect>(e)?.0;
                        if tr.w <= Fixed::ZERO || tr.h <= Fixed::ZERO {
                            return None;
                        }
                        // Walk ancestors up to the enclosing footer button (`w >= 90`).
                        let mut cur = e;
                        let mut btn_rect = None;
                        while let Some(p) = app.world.get::<mirui::ui::Parent>(cur).map(|p| p.0) {
                            if let Some(pr) = app.world.get::<ComputedRect>(p).map(|c| c.0)
                                && pr.w >= Fixed::from_int(90)
                                && pr.h >= Fixed::from_int(28)
                                && pr.h <= Fixed::from_int(56)
                            {
                                btn_rect = Some(pr);
                                break;
                            }
                            cur = p;
                        }
                        Some((tr, btn_rect))
                    });
                    let (tr, btn) = found.unwrap_or_else(|| {
                        panic!("Results {w}x{h} {lang:?}: missing footer label '{needle}'")
                    });
                    let btn = btn.unwrap_or_else(|| {
                        panic!("Results {w}x{h} {lang:?}: no enclosing button for '{needle}'")
                    });
                    assert!(
                        tr.x >= btn.x && tr.x + tr.w <= btn.x + btn.w,
                        "Results {w}x{h} {lang:?}: footer '{needle}' {tr:?} clipped outside button {btn:?}"
                    );
                }
            }
        }
    }
}
