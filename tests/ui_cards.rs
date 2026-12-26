//! The card system's contract: a card screen mounts one model per card, a
//! screen that is down mounts none, the boss plate borrows a stage only while
//! it shows, and the codex's page label follows the data it pages through.

use mirui::core::model::ModelHandle;
use mirui::core::time::mock;
use mirui::prelude::{App, RendererFactory, Surface};
use mirui::surface::framebuf::FramebufSurface;
use mirui::types::{Fixed, PhysicalRect};
use p0nic::data::{CharacterId, EnemyId, ItemId, WeaponId};
use p0nic::install;
use p0nic::model::{Autoplay, Cine};
use p0nic::sim::{AiState, Enemy};
use p0nic::ui::codex;
use p0nic::view::menu::{mounted_card_resolver, mounted_cards};

fn flush(_: &[u8], _area: PhysicalRect) {}

/// A few frames, so layout settles and the card system reconciles.
fn settle<B: Surface, F: RendererFactory<B>>(app: &mut App<B, F>) {
    for _ in 0..8 {
        mock::advance_ms(16);
        app.tick();
    }
}

/// A boss on the field, in its second phase, as the arena's own shots stage it.
fn stage_boss(game: &p0nic::model::GameHandle) {
    game.update(|state| {
        state.sim.enemies.push(Enemy {
            uid: 900_002,
            kind: EnemyId::MergeHell,
            x: Fixed::from_int(610),
            y: Fixed::from_int(360),
            vx: Fixed::ZERO,
            vy: Fixed::ZERO,
            kb_vx: Fixed::ZERO,
            kb_vy: Fixed::ZERO,
            hp: Fixed::from_int(198),
            max_hp: Fixed::from_int(440),
            radius: Fixed::from_int(52),
            facing: Fixed::ZERO,
            elite: false,
            state: AiState::Idle,
            state_time: Fixed::ZERO,
            attack_cd: Fixed::ZERO,
            hit_flash: Fixed::ZERO,
            burn: Fixed::ZERO,
            burn_dps: Fixed::ZERO,
            burn_slot: p0nic::sim::NO_RING_SLOT,
            chill: Fixed::ZERO,
            anim: Fixed::ZERO,
            phase: 1,
            dash_x: Fixed::ZERO,
            dash_y: Fixed::ZERO,
            alive: true,
            boss_role: p0nic::sim::BossRole::Standard,
            posture: Fixed::ZERO,
            stagger_timer: Fixed::ZERO,
            stagger_count: 0,
            dps_window: Fixed::ZERO,
            phase_invuln: Fixed::ZERO,
            charge_combo: 0,
            charge_total: 0,
            prop_ambush: false,
        });
        state.sim.boss_uid = Some(900_002);
    });
}

#[test]
fn a_card_screen_mounts_one_model_per_card() {
    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::new(
        FramebufSurface::builder(1280, 720, flush as fn(&[u8], PhysicalRect))
            .scale(Fixed::ONE)
            .build(),
    );
    let game = install(&mut app);

    settle(&mut app);
    assert_eq!(mounted_cards(), 0, "the title screen has no cards");

    game.confirm();
    settle(&mut app);
    assert_eq!(
        mounted_cards() as usize,
        CharacterId::ALL.len(),
        "one model per hero card"
    );

    game.confirm();
    settle(&mut app);
    let starters = game.selected_character().def().start_weapons.len();
    assert_eq!(
        mounted_cards() as usize,
        starters,
        "one model per starter weapon card"
    );

    game.select_weapon(WeaponId::Missile);
    game.confirm();
    game.confirm();
    settle(&mut app);
    assert_eq!(mounted_cards(), 0, "the arena has no cards");
}

#[test]
fn a_screen_takes_over_a_slot_another_screen_left_a_model_on() {
    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::new(
        FramebufSurface::builder(1280, 720, flush as fn(&[u8], PhysicalRect))
            .scale(Fixed::ONE)
            .build(),
    );
    let game = install(&mut app);

    // Character select, then weapon select: both fill slot 0, with different
    // models. Every screen is laid out by its second visit, so nothing waits
    // on a first layout to tell the two apart.
    game.confirm();
    settle(&mut app);
    let heroes = mounted_card_resolver(0).expect("a hero model on slot 0");
    game.confirm();
    settle(&mut app);
    let weapons = mounted_card_resolver(0).expect("a weapon model on slot 0");
    assert!(
        !std::ptr::fn_addr_eq(heroes, weapons),
        "the weapon card kept the hero model"
    );

    // Back to the title, forward again: the weapon card still names weapons.
    game.back();
    settle(&mut app);
    game.back();
    settle(&mut app);
    assert_eq!(mounted_cards(), 0, "the title screen has no cards");
    assert!(mounted_card_resolver(0).is_none(), "slot 0 is empty");
    game.confirm();
    settle(&mut app);
    assert!(
        std::ptr::fn_addr_eq(
            mounted_card_resolver(0).expect("a hero model again"),
            heroes
        ),
        "the hero card kept the weapon model"
    );
    game.confirm();
    settle(&mut app);
    assert!(
        std::ptr::fn_addr_eq(
            mounted_card_resolver(0).expect("a weapon model again"),
            weapons
        ),
        "the weapon card kept the hero model on the second visit"
    );
}

#[test]
fn the_boss_plate_borrows_a_stage_only_while_it_shows() {
    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::new(
        FramebufSurface::builder(1280, 720, flush as fn(&[u8], PhysicalRect))
            .scale(Fixed::ONE)
            .build(),
    );
    let game = install(&mut app);
    game.set_mode(p0nic::sim::RunMode::Classic);
    game.select_weapon(WeaponId::Missile);
    game.confirm();
    game.confirm();
    game.confirm();
    game.set_autoplay(Autoplay::Off);
    stage_boss(&game);

    settle(&mut app);
    assert_eq!(mounted_cards(), 1, "the portrait is the arena's only model");

    game.update(|state| {
        state.cine = Cine::BossIntro {
            boss: EnemyId::MergeHell,
            major: true,
        };
        // A real entrance runs for its full length. One with no length ends on
        // the next tick and the plate would come straight back.
        state.cine_ms = 0;
        state.cine_len_ms = 2_400;
    });
    settle(&mut app);
    assert_eq!(mounted_cards(), 0, "the plate steps aside for the entrance");
}

#[test]
fn the_codex_page_label_follows_the_data_it_pages() {
    // The label is the tab's length over its page size, rounded up, so a tab
    // that grows cannot keep an old page count.
    assert_eq!(codex::tab_len(0), ItemId::COUNT);
    assert_eq!(
        codex::last_page_of(codex::tab_len(0), codex::COMPACT_PER_PAGE) + 1,
        136
    );
    assert_eq!(
        codex::last_page_of(codex::tab_len(0), codex::WIDE_PER_PAGE) + 1,
        34
    );
    for tab in 0..codex::TABS {
        let pages = codex::tab_len(tab).div_ceil(codex::COMPACT_PER_PAGE);
        assert_eq!(
            codex::last_page_of(codex::tab_len(tab), codex::COMPACT_PER_PAGE) + 1,
            pages,
            "tab {tab} at the compact size"
        );
        let pages = codex::tab_len(tab).div_ceil(codex::WIDE_PER_PAGE);
        assert_eq!(
            codex::last_page_of(codex::tab_len(tab), codex::WIDE_PER_PAGE) + 1,
            pages,
            "tab {tab} at the desktop size"
        );
    }
    assert_eq!(
        codex::last_page_of(0, codex::COMPACT_PER_PAGE),
        0,
        "an empty tab is still one page"
    );
}

#[test]
fn v17_shop_locked_rarity_dps_debt_and_circuit_hover_stability() {
    use mirui::ui::{ComputedRect, Parent, branch::is_hidden_in_tree, widgets::Text};
    use p0nic::i18n::Lang;
    use p0nic::sim::{Offer, OfferKind, Phase, RunMode};
    use p0nic::ui::surface::{Skin, Surface as UiSurface};

    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::new(
        FramebufSurface::builder(1280, 720, flush as fn(&[u8], PhysicalRect))
            .scale(Fixed::ONE)
            .build(),
    );
    let game = install(&mut app);
    game.set_lang(Lang::En);
    game.set_mode(RunMode::Classic);
    game.start_run();
    game.update(|g| {
        g.skip_cine();
        g.sim.phase = Phase::Shop;
        g.sim.player.materials = 0; // force overdraft reroll prompt
        g.sim.add_tech_debt(30, true); // fresh debt locked until next wave clears
        g.sim.shop_fresh_debt = 30;
        g.sim.shop_overdraft_rerolls = 1; // dynamic overdraft cost > 10%
        g.sim.offers = vec![Offer {
            kind: OfferKind::Weapon(WeaponId::Missile, 2),
            price: 40,
            locked: true,
            sold: false,
        }];
    });
    settle(&mut app);
    game.set_shop_hover(Some(0));
    settle(&mut app);

    let hud = game.hud();
    assert!(
        hud.overdraft_debt_cost > 10,
        "escalating overdraft cost should exceed 10% after 1 overdraft reroll"
    );
    assert!(hud.refactor_locked_fresh);

    let expected_overdraft = format!("+{}%", hud.overdraft_debt_cost);
    let mut saw_dynamic_overdraft = false;
    let mut saw_fresh_lock = false;
    let mut saw_dps_inspect = false;
    let mut locked_offer_skin = None;

    for (e, t) in app.world.query::<Text>().iter() {
        if is_hidden_in_tree(&app.world, e) {
            continue;
        }
        let s = t.resolve(None);
        if s.contains(&expected_overdraft) {
            saw_dynamic_overdraft = true;
        }
        if s.contains("Clear 1 wave first") || s.contains("Fresh lock") {
            saw_fresh_lock = true;
        }
        if s.contains("DPS") && (s.contains("Ranged") || s.contains("Melee")) {
            saw_dps_inspect = true;
        }
        if s.contains(WeaponId::Missile.def().name.0) && locked_offer_skin.is_none() {
            // The offer card's background Surface is a sibling of `offer_body` under the card root.
            let mut cur = e;
            for _ in 0..4 {
                let Some(p) = app.world.get::<Parent>(cur) else {
                    break;
                };
                cur = p.0;
                for (se, surf) in app.world.query::<UiSurface>().iter() {
                    if !is_hidden_in_tree(&app.world, se)
                        && app.world.get::<Parent>(se).map(|sp| sp.0) == Some(cur)
                        && matches!(surf.skin, Skin::Rarity | Skin::Card)
                    {
                        locked_offer_skin = Some(surf.skin);
                        break;
                    }
                }
                if locked_offer_skin.is_some() {
                    break;
                }
            }
        }
    }
    assert!(
        saw_dynamic_overdraft,
        "Shop overdraft button must show dynamic {expected_overdraft} debt cost"
    );
    assert!(
        saw_fresh_lock,
        "Refactor Debt button must reflect hud.refactor_locked_fresh"
    );
    assert!(
        saw_dps_inspect,
        "Weapon inspect detail must show Melee/Ranged + estimated DPS"
    );
    assert_eq!(
        locked_offer_skin,
        Some(Skin::Rarity),
        "Locked shop offer must preserve Skin::Rarity border instead of downgrading to Skin::Card"
    );

    // 2. 6-Ring Circuit hover stability: hovering slot 0 (RING_FOCUS_BASE + 0 = 10)
    //    must NOT shift the slot's name text horizontally!
    game.clear_shop_hover();
    game.set_shop_tab(1);
    settle(&mut app);
    let weapon_name = game.read(|g| g.sim.weapons.first().map(|w| w.def.def().name.0).unwrap());
    let find_slot_name = |app: &App<_, _>| {
        app.world
            .query::<Text>()
            .iter()
            .filter(|(e, t)| !is_hidden_in_tree(&app.world, *e) && t.resolve(None) == weapon_name)
            .filter_map(|(e, _)| app.world.get::<ComputedRect>(e).map(|r| r.0))
            .find(|r| r.w > Fixed::ZERO && r.h > Fixed::ZERO)
    };
    let rect_idle = find_slot_name(&app).expect("6-ring slot 0 name text while idle");
    game.set_shop_hover(Some(p0nic::ui::circuit::RING_FOCUS_BASE));
    settle(&mut app);
    let rect_hover = find_slot_name(&app).expect("6-ring slot 0 name text while hovered");
    assert_eq!(
        (rect_idle.x, rect_idle.w),
        (rect_hover.x, rect_hover.w),
        "6-Ring slot hover must not cause horizontal text jump"
    );
}

#[test]
fn v18_archetype_badge_refactor_freeze_and_pause_chips_render_cleanly() {
    use mirui::ui::{ComputedRect, branch::is_hidden_in_tree, widgets::Text};
    use p0nic::i18n::Lang;
    use p0nic::sim::{KpiProtocol, Phase, RingArchetype, RunMode};

    let _clock = mock::install();
    for (w, h, lang) in [
        (1280, 720, Lang::En),
        (1280, 720, Lang::Zh),
        (390, 844, Lang::En),
        (390, 844, Lang::Zh),
    ] {
        mock::set_ms(0);
        let mut app = App::new(
            FramebufSurface::builder(w, h, flush as fn(&[u8], PhysicalRect))
                .scale(Fixed::ONE)
                .build(),
        );
        let game = install(&mut app);
        game.set_lang(lang);
        game.set_mode(RunMode::Tower);
        game.toggle_kpi_protocol(KpiProtocol::REFACTOR_FREEZE);
        game.toggle_kpi_protocol(KpiProtocol::GLASS_KPI);
        game.start_run();
        game.update(|g| {
            g.skip_cine();
            g.sim.enter_tower_floor(1, 2); // Lap 2 -> CrossDeptSwarm
            g.sim.debt.pct = 75; // Triggers RedHotLeverage archetype!
            g.sim.player.materials = 300;
            g.sim.phase = Phase::Shop;
        });
        settle(&mut app);

        assert_eq!(game.hud().ring_archetype, RingArchetype::RedHotLeverage);
        let i18n_res = app.world.resource::<mirui::core::i18n::I18n>();
        let frozen_label = match lang {
            Lang::En => "Frozen",
            Lang::Zh => "禁重构",
        };
        let saw_frozen = app.world.query::<Text>().iter().any(|(e, t)| {
            !is_hidden_in_tree(&app.world, e) && t.resolve(i18n_res).contains(frozen_label)
        });
        assert!(
            saw_frozen,
            "{w}x{h} {lang:?}: Shop must display REFACTOR_FREEZE locked label {frozen_label:?}"
        );

        // Desktop Shop Tab 1 (`execution_ring_deck`): live RingArchetype badge visible & in bounds.
        if w >= 1080 {
            game.switch_shop_tab(1);
            settle(&mut app);
            let i18n_tab1 = app.world.resource::<mirui::core::i18n::I18n>();
            let arch_name = match lang {
                Lang::En => RingArchetype::RedHotLeverage.name().0,
                Lang::Zh => RingArchetype::RedHotLeverage.name().1,
            };
            let arch_rect = app
                .world
                .query::<Text>()
                .iter()
                .find_map(|(e, t)| {
                    (!is_hidden_in_tree(&app.world, e) && t.resolve(i18n_tab1) == arch_name)
                        .then(|| app.world.get::<ComputedRect>(e).map(|r| r.0))
                        .flatten()
                })
                .unwrap_or_else(|| panic!("{w}x{h} {lang:?}: missing archetype badge in circuit"));
            assert!(
                arch_rect.x >= Fixed::ZERO
                    && arch_rect.y >= Fixed::ZERO
                    && arch_rect.x + arch_rect.w <= Fixed::from(w)
                    && arch_rect.y + arch_rect.h <= Fixed::from(h),
                "{w}x{h} {lang:?}: circuit archetype badge {arch_rect:?} clips viewport"
            );
        }

        // Pause screen: Archetype + KPI (+45%) + Endless Mutator (LAP 2) chips all render cleanly!
        game.update(|g| {
            g.sim.phase = Phase::Arena;
            g.toggle_pause();
        });
        settle(&mut app);
        let i18n_pause = app.world.resource::<mirui::core::i18n::I18n>();
        let arch_name = match lang {
            Lang::En => RingArchetype::RedHotLeverage.name().0,
            Lang::Zh => RingArchetype::RedHotLeverage.name().1,
        };
        for needle in [arch_name, "KPI +45%", "LAP 2"] {
            let rect = app
                .world
                .query::<Text>()
                .iter()
                .find_map(|(e, t)| {
                    (!is_hidden_in_tree(&app.world, e) && t.resolve(i18n_pause).contains(needle))
                        .then(|| app.world.get::<ComputedRect>(e).map(|r| r.0))
                        .flatten()
                })
                .unwrap_or_else(|| panic!("{w}x{h} {lang:?}: missing Pause chip {needle:?}"));
            assert!(
                rect.x >= Fixed::ZERO
                    && rect.y >= Fixed::ZERO
                    && rect.x + rect.w <= Fixed::from(w)
                    && rect.y + rect.h <= Fixed::from(h),
                "{w}x{h} {lang:?}: Pause chip {needle:?} {rect:?} clips viewport"
            );
        }
    }
}
