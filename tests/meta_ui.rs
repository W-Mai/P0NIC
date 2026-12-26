//! Headless checks for the collection screens: every keyboard shortcut, the
//! unlock banner's rise and fall, and a save that has already made progress.
//!
//! Drive simulated input and inspect the resulting card and label bounds.

use mirui::core::model::ModelHandle;
use mirui::core::time::mock;
use mirui::input::event::input::PhysicalKey;
use mirui::input::event::sim::{SimCommand, SimulatedInput, sim_input_system};
use mirui::prelude::*;
use mirui::surface::InputEvent;
use mirui::surface::framebuf::FramebufSurface;
use mirui::types::{Fixed, PhysicalRect};
use p0nic::data::{CharacterId, EnemyId, ItemId, WeaponId};
use p0nic::install;
use p0nic::sim::MetaState;
use p0nic::ui::achievements::banner_showing;
use p0nic::ui::codex::{WIDE_PER_PAGE, last_page_of};

type Flush = fn(&[u8], PhysicalRect);
const FLUSH: Flush = |_buf, _area| {};

const STEP_MS: u64 = 33;
/// The banner stays up for 4.5 s; step well past it before asserting it fell.
const BANNER_GONE_TICKS: u32 = 150;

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

fn tick<B: Surface, F: RendererFactory<B>>(app: &mut App<B, F>) {
    mock::advance_ms(STEP_MS);
    app.tick();
}

/// A save with progress: discoveries, kills, runs and a few achievements.
fn progress_meta() -> MetaState {
    let mut meta = MetaState {
        runs: 9,
        wins: 2,
        playtime_ms: 3_600_000,
        best_wave: 14,
        boss_kills: 1,
        graze: 120,
        ..MetaState::default()
    };
    for (index, id) in ItemId::ALL.iter().enumerate().take(40) {
        meta.record_item(*id, 1 + (index % 4) as u8);
    }
    for (index, id) in WeaponId::ALL.iter().enumerate().take(20) {
        meta.record_weapon(*id, 1 + (index % 3) as u8);
    }
    for (index, id) in EnemyId::ALL.iter().enumerate().take(12) {
        meta.record_enemy_seen(*id);
        for _ in 0..(index as u32 * 7 + 3) {
            meta.record_enemy_kill(*id, false);
        }
    }
    for (index, _) in CharacterId::ALL.iter().enumerate() {
        meta.char_runs[index] = index as u16 + 1;
        meta.char_wins[index] = index as u16 / 3;
        meta.char_best[index] = 4 + index as u16 * 2;
    }
    meta.ach[0] = 0b1011;
    meta
}

#[test]
fn title_shortcuts_open_and_close_both_screens() {
    let mut app = App::new(
        FramebufSurface::builder(400, 225, FLUSH)
            .scale(Fixed::ONE)
            .build(),
    );
    let _clock = mock::install();
    mock::set_ms(0);
    let game = install(&mut app);
    app.add_system(sim_input_system::system());
    tick(&mut app);

    press(&mut app, PhysicalKey::KeyC);
    let state = game.meta_ui().get();
    assert!(state.open, "C opens the codex");
    assert!(!state.achievements, "C opens the codex, not achievements");

    press(&mut app, PhysicalKey::Escape);
    assert!(!game.meta_ui().get().open, "Esc closes the codex");

    press(&mut app, PhysicalKey::KeyA);
    let state = game.meta_ui().get();
    assert!(state.open, "A opens achievements");
    assert!(state.achievements, "A opens achievements, not the codex");

    press(&mut app, PhysicalKey::Escape);
    assert!(!game.meta_ui().get().open, "Esc closes achievements");
}

#[test]
fn codex_arrows_turn_pages_and_walk_tabs() {
    let mut app = App::new(
        FramebufSurface::builder(400, 225, FLUSH)
            .scale(Fixed::ONE)
            .build(),
    );
    let _clock = mock::install();
    mock::set_ms(0);
    let game = install(&mut app);
    app.add_system(sim_input_system::system());
    tick(&mut app);

    press(&mut app, PhysicalKey::KeyC);
    assert_eq!(game.meta_ui().get().page, 0);

    press(&mut app, PhysicalKey::ArrowRight);
    assert_eq!(game.meta_ui().get().page, 1, "right arrow turns one page");
    press(&mut app, PhysicalKey::ArrowRight);
    assert_eq!(game.meta_ui().get().page, 2);

    press(&mut app, PhysicalKey::ArrowLeft);
    assert_eq!(
        game.meta_ui().get().page,
        1,
        "left arrow turns one page back"
    );
    press(&mut app, PhysicalKey::ArrowLeft);
    press(&mut app, PhysicalKey::ArrowLeft);
    assert_eq!(game.meta_ui().get().page, 0, "the first page is the floor");

    press(&mut app, PhysicalKey::ArrowDown);
    assert_eq!(
        game.meta_ui().get().tab,
        1,
        "down arrow walks to the next tab"
    );
    assert_eq!(game.meta_ui().get().page, 0, "a new tab starts on page one");
    press(&mut app, PhysicalKey::ArrowUp);
    assert_eq!(game.meta_ui().get().tab, 0, "up arrow walks back");
}

#[test]
fn codex_filters_and_fast_jumps() {
    use p0nic::ui::codex::{COMPACT_PER_PAGE, slot_entry};
    use p0nic::view::models::EntryKind;

    let mut app = App::new(
        FramebufSurface::builder(400, 225, FLUSH)
            .scale(Fixed::ONE)
            .build(),
    );
    let _clock = mock::install();
    mock::set_ms(0);
    let game = install(&mut app);
    app.add_system(sim_input_system::system());
    tick(&mut app);

    press(&mut app, PhysicalKey::KeyC);

    press(&mut app, PhysicalKey::KeyR);
    assert_eq!(game.meta_ui().get().rarity, 1, "R walks the rarity filter");
    for _ in 0..4 {
        press(&mut app, PhysicalKey::KeyR);
    }
    assert_eq!(
        game.meta_ui().get().rarity,
        0,
        "the filter wraps back to all"
    );

    press(&mut app, PhysicalKey::KeyX);
    assert!(
        game.meta_ui().get().exclusive,
        "X turns the exclusive filter on"
    );
    press(&mut app, PhysicalKey::KeyX);
    assert!(!game.meta_ui().get().exclusive, "X turns it off again");

    // The whole items tab, in the wide layout's pages.
    let last = last_page_of(ItemId::ALL.len(), WIDE_PER_PAGE) as u8;
    assert!(last > 5, "the jumps below need more than five pages");

    press(&mut app, PhysicalKey::PageDown);
    assert_eq!(game.meta_ui().get().page, 5, "PageDown jumps five pages");
    press(&mut app, PhysicalKey::Home);
    assert_eq!(game.meta_ui().get().page, 0, "Home goes to the first page");
    press(&mut app, PhysicalKey::End);
    assert_eq!(game.meta_ui().get().page, last, "End goes to the last page");
    // The new survey items start a partial compact page beyond index 127.
    let compact = last_page_of(ItemId::COUNT, COMPACT_PER_PAGE);
    assert_eq!(usize::from(game.meta_ui().get().page_compact), compact);
    for (slot, &id) in ItemId::ALL[compact * COMPACT_PER_PAGE..].iter().enumerate() {
        assert_eq!(slot_entry(&game, slot, true).0, EntryKind::Item(id));
    }
    press(&mut app, PhysicalKey::PageUp);
    assert_eq!(
        game.meta_ui().get().page,
        last - 5,
        "PageUp jumps five pages back"
    );
    press(&mut app, PhysicalKey::PageDown);
    press(&mut app, PhysicalKey::PageDown);
    assert_eq!(
        game.meta_ui().get().page,
        last,
        "PageDown clamps at the last page"
    );
    press(&mut app, PhysicalKey::Home);
    press(&mut app, PhysicalKey::PageUp);
    assert_eq!(
        game.meta_ui().get().page,
        0,
        "PageUp clamps at the first page"
    );
}

#[test]
fn banner_rises_on_unlock_and_falls_again() {
    let mut app = App::new(
        FramebufSurface::builder(400, 225, FLUSH)
            .scale(Fixed::ONE)
            .build(),
    );
    let _clock = mock::install();
    mock::set_ms(0);
    let game = install(&mut app);
    app.add_system(sim_input_system::system());
    // A real load settles the save and the live meta together.
    let meta = progress_meta();
    game.update(|state| {
        state.save.update(|save| save.meta_bytes = meta.encode());
        state.sim.set_meta(meta);
    });
    for _ in 0..4 {
        tick(&mut app);
    }
    assert_eq!(
        banner_showing(&game),
        None,
        "a save that already holds achievements does not fire a banner"
    );

    // Unlock achievement 9 while the app runs.
    game.update(|state| state.sim.meta.ach[0] |= 1 << 9);
    for _ in 0..4 {
        tick(&mut app);
    }
    assert_eq!(
        banner_showing(&game),
        Some(9),
        "the banner shows the new unlock"
    );

    for _ in 0..BANNER_GONE_TICKS {
        tick(&mut app);
    }
    assert_eq!(
        banner_showing(&game),
        None,
        "the banner comes down after 4.5 s"
    );
}

#[test]
fn a_filter_bounds_the_pages_it_leaves() {
    let mut app = App::new(
        FramebufSurface::builder(400, 225, FLUSH)
            .scale(Fixed::ONE)
            .build(),
    );
    let _clock = mock::install();
    mock::set_ms(0);
    let game = install(&mut app);
    app.add_system(sim_input_system::system());
    tick(&mut app);

    press(&mut app, PhysicalKey::KeyC);
    // What the items tab keeps, counted the way the screen's own filter does.
    let kept = |rarity: u8, exclusive: bool| {
        ItemId::ALL
            .iter()
            .filter(|id| {
                let def = id.def();
                (rarity == 0 || def.rarity == rarity) && (!exclusive || def.owner.is_some())
            })
            .count()
    };

    // One rarity tier: End lands on that tier's last page, and a step back
    // leaves it, instead of on an index the unfiltered table would have had.
    press(&mut app, PhysicalKey::KeyR);
    assert_eq!(game.meta_ui().get().rarity, 1);
    let tier = kept(1, false);
    assert!(
        tier > 0 && tier < ItemId::ALL.len(),
        "tier one is a real subset: {tier}"
    );
    let last = last_page_of(tier, WIDE_PER_PAGE) as u8;
    press(&mut app, PhysicalKey::End);
    assert_eq!(
        game.meta_ui().get().page,
        last,
        "End lands on the filtered tab's last page"
    );
    press(&mut app, PhysicalKey::ArrowLeft);
    assert_eq!(
        game.meta_ui().get().page,
        last.saturating_sub(1),
        "left steps back off the filtered last page"
    );

    // The exclusive filter on its own.
    for _ in 0..4 {
        press(&mut app, PhysicalKey::KeyR);
    }
    assert_eq!(game.meta_ui().get().rarity, 0);
    press(&mut app, PhysicalKey::KeyX);
    let exclusive = kept(0, true);
    assert!(exclusive > 0, "the exclusive filter has something to show");
    let last = last_page_of(exclusive, WIDE_PER_PAGE) as u8;
    press(&mut app, PhysicalKey::End);
    assert_eq!(
        game.meta_ui().get().page,
        last,
        "End lands on the exclusive tab's last page"
    );
}

#[test]
fn the_rarity_chips_match_the_item_data() {
    let mut tiers = [0_usize; 5];
    let mut exclusive = 0_usize;
    for id in ItemId::ALL.iter() {
        let def = id.def();
        assert!(
            (1..=4).contains(&def.rarity),
            "{id:?} has rarity {}, which no chip selects",
            def.rarity
        );
        tiers[usize::from(def.rarity)] += 1;
        exclusive += usize::from(def.owner.is_some());
    }
    assert_eq!(ItemId::ALL.len(), ItemId::COUNT);
    for (tier, count) in tiers.iter().enumerate().skip(1) {
        assert!(
            *count * 50 >= ItemId::ALL.len() && *count * 10 <= ItemId::ALL.len() * 7,
            "tier {tier} holds {count} of {} items, which makes the filter meaningless: {tiers:?}",
            ItemId::ALL.len()
        );
    }
    assert!(exclusive > 0, "the exclusive filter has something to show");
}

/// A tap pins a card's description: it stays after the pointer leaves, and a
/// second tap on the same card lets go of it.
#[test]
fn a_tap_pins_a_card_until_it_is_tapped_again() {
    use mirui::anim::ease;
    use mirui::input::event::sim::{SimAction, SimTimeline, sim_timeline_system};
    use p0nic::view::menu::card_focus;

    let mut app = App::new(
        FramebufSurface::builder(1280, 720, FLUSH)
            .scale(Fixed::ONE)
            .build(),
    );
    let _clock = mock::install();
    mock::set_ms(0);
    let _game = install(&mut app);
    app.add_system(sim_input_system::system());
    tick(&mut app);
    press(&mut app, PhysicalKey::KeyC);
    assert_eq!(
        card_focus(),
        None,
        "nothing is focused before the pointer arrives"
    );

    app.add_system(sim_timeline_system::system());
    // The first card of the wide layout in a 1280x720 surface, and the empty
    // strip under the panel. Absolute points: percentage points resolve to
    // (0,0) on a headless surface.
    let card = Point::new(Fixed::from_int(262), Fixed::from_int(248));
    let away = Point::new(Fixed::from_int(640), Fixed::from_int(690));
    let visit = vec![
        SimAction::move_to(away, card, 200, ease::ease_out_quad),
        SimAction::wait(400),
        SimAction::tap(card),
        SimAction::wait(200),
        SimAction::move_to(card, away, 200, ease::ease_out_quad),
        SimAction::wait(600),
    ];
    app.add_resource(SimTimeline::new(visit.clone()));
    for _ in 0..60 {
        tick(&mut app);
    }
    assert!(
        card_focus().is_some(),
        "the tapped card stays pinned after the pointer leaves"
    );

    app.add_resource(SimTimeline::new(visit));
    for _ in 0..60 {
        tick(&mut app);
    }
    assert_eq!(
        card_focus(),
        None,
        "a second tap on the same card lets go of it"
    );
}

#[test]
fn codex_tech_tab_lists_all_41_tech_entries_and_pages_cleanly() {
    use p0nic::ui::codex::{COMPACT_PER_PAGE, TABS, TECH_COUNT, slot_entry, tab_len};
    use p0nic::view::models::EntryKind;

    let mut app = App::new(
        FramebufSurface::builder(400, 225, FLUSH)
            .scale(Fixed::ONE)
            .build(),
    );
    let _clock = mock::install();
    mock::set_ms(0);
    let game = install(&mut app);
    app.add_system(sim_input_system::system());
    tick(&mut app);

    assert_eq!(TABS, 5);
    assert_eq!(TECH_COUNT, 41);
    assert_eq!(tab_len(4), 41);

    press(&mut app, PhysicalKey::KeyC);
    // ArrowUp from tab 0 wraps straight to tab 4 (Tech Stack).
    press(&mut app, PhysicalKey::ArrowUp);
    assert_eq!(
        game.meta_ui().get().tab,
        4,
        "up from tab 0 wraps to Tech tab"
    );
    assert_eq!(game.meta_ui().get().page, 0);

    // Slot 0 on page 1 must be a Set Transformation and already met (readable reference).
    let (first_kind, first_met) = slot_entry(&game, 0, false);
    assert!(matches!(first_kind, EntryKind::Transform(_)));
    assert!(first_met);
    // Slot 8 on page 1 must be a Middleware plugin (after 8 transformations).
    let (mw_kind, mw_met) = slot_entry(&game, 8, false);
    assert!(matches!(mw_kind, EntryKind::Middleware(_)));
    assert!(mw_met);

    // Turning to the last page must reach page 1 wide (24+17=41) and page 6 compact (6*6+5=41).
    press(&mut app, PhysicalKey::End);
    assert_eq!(
        game.meta_ui().get().page,
        last_page_of(TECH_COUNT, WIDE_PER_PAGE) as u8
    );
    assert_eq!(
        game.meta_ui().get().page_compact,
        last_page_of(TECH_COUNT, COMPACT_PER_PAGE) as u8
    );
    // Last entry on wide page 2 (slot 16 -> index 40) must be a HotfixMacro.
    let last_slot = (TECH_COUNT - 1) % WIDE_PER_PAGE;
    let (macro_kind, macro_met) = slot_entry(&game, last_slot, false);
    assert!(matches!(macro_kind, EntryKind::Macro(_)));
    assert!(macro_met);
}

fn open_meta_label<B: Surface, F: RendererFactory<B>>(
    app: &App<B, F>,
    name: &str,
) -> Option<mirui::types::Rect> {
    use mirui::ui::{ComputedRect, widgets::Text};
    app.world
        .query::<Text>()
        .iter()
        .filter_map(|(e, text)| {
            let r = app.world.get::<ComputedRect>(e)?.0;
            (!mirui::ui::branch::is_hidden_in_tree(&app.world, e)
                && r.w > Fixed::ZERO
                && r.h > Fixed::ZERO
                && text.resolve(None).as_ref() == name)
                .then_some(r)
        })
        .max_by_key(|r| r.y)
}

fn touch_label<B: Surface, F: RendererFactory<B>>(app: &mut App<B, F>, name: &str) {
    use mirui::input::event::input::PointerKind;
    let r = open_meta_label(app, name).unwrap_or_else(|| panic!("missing {name}"));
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
        tick(app);
        app.render().unwrap();
    }
    tick(app);
    app.render().unwrap();
}

#[test]
fn trophy_grid_reflows_and_keeps_the_inspector_and_pager_reachable() {
    use mirui::ui::ComputedRect;
    use p0nic::{data::ACHIEVEMENTS, i18n::Lang, input::InputMode, view::menu::CardSlot};
    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::headless(390, 758);
    let game = install(&mut app);
    app.add_system(sim_input_system::system());
    tick(&mut app);
    game.update(|g| {
        g.set_lang(Lang::En);
        g.set_input_mode(InputMode::Touch);
    });
    game.meta_ui().update(|s| s.show(true));
    for (w, h, columns) in [
        (390, 758, 1),
        (710, 363, 2),
        (320, 240, 1),
        (400, 225, 1),
        (540, 282, 2),
        (844, 390, 2),
        (1280, 720, 2),
        (390, 758, 1),
    ] {
        app.resize(w, h);
        settle_trophies(&mut app);
        let visible = |text: &str| {
            open_meta_label(&app, text).unwrap_or_else(|| panic!("{w}x{h}: {text} not visible"))
        };
        let title = visible("Achievements");
        let filters = visible("Rewards");
        let next = visible(">");
        let mut cards = app
            .world
            .query::<CardSlot>()
            .iter()
            .filter(|(_, c)| game.read(|g| (c.live)(g)))
            .filter_map(|(e, c)| app.world.get::<ComputedRect>(e).map(|r| (c.slot, r.0)))
            .collect::<Vec<_>>();
        cards.sort_by_key(|c| c.0);
        let per = cards.len();
        assert!(per >= 2 && (w != 390 || per >= 9), "{w}x{h}: {per} cards");
        let state = game.meta_ui().get();
        let anchor = usize::from(state.page) * usize::from(state.ach_page_size);
        let start = anchor / per * per;
        let detail = visible(ACHIEVEMENTS[start].desc.0);
        for r in [
            title,
            filters,
            detail,
            next,
            visible("Back"),
            visible("<"),
            visible("<<"),
            visible(">>"),
        ] {
            assert!(
                r.x >= Fixed::ZERO
                    && r.y >= Fixed::ZERO
                    && r.x + r.w <= Fixed::from(w)
                    && r.y + r.h <= Fixed::from(h),
                "{w}x{h} control offscreen {r:?}"
            );
        }
        assert!(detail.y + detail.h <= next.y);
        for (i, (slot, r)) in cards.iter().enumerate() {
            assert_eq!(usize::from(*slot), i);
            assert!(
                r.w > Fixed::ZERO && r.x >= Fixed::ZERO && r.x + r.w <= Fixed::from(w),
                "{w}x{h} {r:?}"
            );
            assert!(
                r.h > Fixed::ZERO && r.y >= filters.y + filters.h && r.y + r.h <= detail.y,
                "{w}x{h} {r:?} vs {filters:?} / {detail:?}"
            );
            assert_eq!(i < columns, r.y == cards[0].1.y, "{w}x{h}: {cards:?}");
            for (_, other) in &cards[..i] {
                assert!(r.x >= other.x + other.w || r.y >= other.y + other.h);
            }
        }
        touch_label(&mut app, ">");
        assert!(
            open_meta_label(&app, ACHIEVEMENTS[start + per].desc.0).is_some(),
            "{w}x{h} next page didn't advance"
        );
    }
    touch_label(&mut app, "Unlocked");
    assert!(open_meta_label(&app, "No achievements match this filter.").is_some());
    touch_label(&mut app, "Locked");
    assert!(open_meta_label(&app, ACHIEVEMENTS[0].desc.0).is_some());
    touch_label(&mut app, "Back");
    assert!(!game.meta_ui().get().open);
}

#[test]
fn all_trophies_are_on_exactly_one_page_and_the_last_page_clamps() {
    use p0nic::{data::ACHIEVEMENTS, i18n::Lang, view::menu::CardSlot};
    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::headless(710, 363);
    let game = install(&mut app);
    app.add_system(sim_input_system::system());
    tick(&mut app);
    game.update(|g| g.set_lang(Lang::En));
    game.meta_ui().update(|s| s.show(true));
    let mut checked = 0;
    while checked < ACHIEVEMENTS.len() {
        settle_trophies(&mut app);
        let count = app
            .world
            .query::<CardSlot>()
            .iter()
            .filter(|(_, c)| game.read(|g| (c.live)(g)))
            .count();
        assert!(count > 0);
        for def in &ACHIEVEMENTS[checked..checked + count] {
            assert!(
                open_meta_label(&app, def.name.0).is_some(),
                "missing {}",
                def.name.0
            );
        }
        checked += count;
        press(&mut app, PhysicalKey::ArrowRight);
    }
    let last = game.meta_ui().get().page;
    assert!(last > 1);
    touch_label(&mut app, ">");
    assert_eq!(game.meta_ui().get().page, last);
    press(&mut app, PhysicalKey::Home);
    assert_eq!(game.meta_ui().get().page, 0);
    touch_label(&mut app, ">>");
    assert_eq!(game.meta_ui().get().page, 5);
    press(&mut app, PhysicalKey::End);
    assert_eq!(game.meta_ui().get().page, last);
}

#[test]
fn paging_between_identical_trophy_models_releases_the_previous_pin() {
    use p0nic::{data::ACHIEVEMENTS, i18n::Lang, input::InputMode};
    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::headless(320, 240);
    let game = install(&mut app);
    app.add_system(sim_input_system::system());
    tick(&mut app);
    game.update(|g| {
        g.set_lang(Lang::En);
        g.set_input_mode(InputMode::Touch);
    });
    game.meta_ui().update(|s| s.show(true));
    settle_trophies(&mut app);
    // Warm Up and Wave 5 in slot 1 both use the bronze trophy.
    touch_label(&mut app, ACHIEVEMENTS[1].name.0);
    settle_trophies(&mut app);
    assert!(open_meta_label(&app, ACHIEVEMENTS[1].desc.0).is_some());
    touch_label(&mut app, ">");
    settle_trophies(&mut app);
    assert!(open_meta_label(&app, ACHIEVEMENTS[3].desc.0).is_some());
}

fn settle_trophies<B: Surface, F: RendererFactory<B>>(app: &mut App<B, F>) {
    for _ in 0..4 {
        tick(app);
    }
    app.render().unwrap();
}

#[test]
fn v17_char_select_records_and_pause_mid_width_layout_and_guards() {
    use mirui::ui::{ComputedRect, branch::is_hidden_in_tree, widgets::Text};
    use p0nic::i18n::Lang;

    let _clock = mock::install();

    // 1. CharSelect at 960x640: zero horizontal/vertical overflow, locked Tainted short hint,
    //    and red invalid-seed feedback badge.
    mock::set_ms(0);
    let mut app = App::headless(960, 640);
    let game = install(&mut app);
    game.set_lang(Lang::En);
    game.confirm(); // Title -> CharSelect
    game.update(|g| {
        assert!(!g.apply_seed_input("NOT-A-VALID-SEED!!!"));
    });
    for _ in 0..6 {
        tick(&mut app);
    }
    assert!(game.seed_error());
    let mut saw_invalid = false;
    let mut saw_tainted_lock = false;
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
        let s = t.resolve(None);
        if s == "Invalid seed" {
            saw_invalid = true;
        }
        if s == "Win/Secret" {
            saw_tainted_lock = true;
        }
        assert!(
            r.x >= Fixed::ZERO
                && r.y >= Fixed::ZERO
                && r.x + r.w <= Fixed::from_int(960)
                && r.y + r.h <= Fixed::from_int(640),
            "CharSelect 960x640 text '{s}' overflowed: {r:?}"
        );
    }
    assert!(saw_invalid, "invalid seed red error badge must be visible");
    assert!(
        saw_tainted_lock,
        "locked Tainted button must display clear short unlock hint"
    );

    // 2. CharSelect at 640x294 compact landscape: Seed Apply button stays reachable.
    app.resize(640, 294);
    for _ in 0..6 {
        tick(&mut app);
    }
    let set_btn = app
        .world
        .query::<Text>()
        .iter()
        .find(|(e, t)| !is_hidden_in_tree(&app.world, *e) && t.resolve(None) == "Set")
        .and_then(|(e, _)| app.world.get::<ComputedRect>(e).map(|r| r.0))
        .expect("Seed Apply button must be reachable on 640x294 compact landscape");
    assert!(
        set_btn.x + set_btn.w <= Fixed::from_int(640)
            && set_btn.y + set_btn.h <= Fixed::from_int(294)
    );

    // 3. Records at 960x640 (zero horizontal overflow) & 390x844 portrait (3 Ending Seals visible).
    game.back(); // CharSelect -> Title
    game.meta_ui().update(|s| s.show_records());
    app.resize(960, 640);
    for _ in 0..6 {
        tick(&mut app);
    }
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
            r.x >= Fixed::ZERO && r.x + r.w <= Fixed::from_int(960),
            "Records 960x640 text '{}' overflowed horizontally: {r:?}",
            t.resolve(None)
        );
    }
    app.resize(390, 844);
    for _ in 0..6 {
        tick(&mut app);
    }
    for seal in [
        "5F Hostile Takeover",
        "B2 Drop Prod DB",
        "404 Infinite Loop",
    ] {
        let r = app
            .world
            .query::<Text>()
            .iter()
            .find(|(e, t)| !is_hidden_in_tree(&app.world, *e) && t.resolve(None) == seal)
            .and_then(|(e, _)| app.world.get::<ComputedRect>(e).map(|c| c.0))
            .unwrap_or_else(|| panic!("portrait Records must keep Ending Seal '{seal}' visible"));
        assert!(r.w > Fixed::ZERO && r.x + r.w <= Fixed::from_int(390));
    }

    // 4. Pause at 960x640: zero horizontal overflow.
    game.meta_ui().update(|s| s.open = false);
    app.resize(960, 640);
    game.start_run();
    game.update(|g| {
        g.skip_cine();
    });
    game.toggle_pause();
    for _ in 0..6 {
        tick(&mut app);
    }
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
                && r.x + r.w <= Fixed::from_int(960)
                && r.y + r.h <= Fixed::from_int(640),
            "Pause 960x640 text '{}' overflowed: {r:?}",
            t.resolve(None)
        );
    }
}

#[test]
fn v18_sandbox_entries_kpi_protocol_chips_and_records_v16_layout() {
    use mirui::ui::{ComputedRect, branch::is_hidden_in_tree, widgets::Text};
    use p0nic::i18n::Lang;
    use p0nic::model::Screen;
    use p0nic::sim::KpiProtocol;
    use p0nic::ui::codex::TABS;

    let _clock = mock::install();
    assert_eq!(TABS, 5, "Codex tab count invariant must stay 5");

    let assert_all_text_in_bounds = |app: &App<_, _>, w: u16, h: u16, ctx: &str| {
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
                "{ctx} ({w}x{h}): text '{}' overflowed viewport: {r:?}",
                t.resolve(None)
            );
        }
    };

    // 1. Title & Codex [Sandbox / 靶场试配] pills launch Sandbox and return cleanly to origin.
    for (w, h) in [(1280, 720), (390, 844), (640, 294)] {
        mock::set_ms(0);
        let mut app = App::headless(w, h);
        let game = install(&mut app);
        app.add_system(sim_input_system::system());
        game.set_lang(Lang::En);
        for _ in 0..6 {
            tick(&mut app);
        }

        // Title pill tap -> enters Sandbox -> exit restores Title.
        let pill = open_meta_label(&app, "Sandbox")
            .unwrap_or_else(|| panic!("Title {w}x{h}: missing Sandbox pill"));
        assert!(
            pill.x >= Fixed::ZERO
                && pill.y >= Fixed::ZERO
                && pill.x + pill.w <= Fixed::from_int(i32::from(w))
                && pill.y + pill.h <= Fixed::from_int(i32::from(h)),
            "Title {w}x{h}: Sandbox pill overflowed {pill:?}"
        );
        touch_label(&mut app, "Sandbox");
        assert!(
            game.sandbox_active(),
            "Title {w}x{h}: tapping Sandbox pill must launch Staging Sandbox"
        );
        assert_eq!(game.screen(), Screen::Arena);
        game.exit_sandbox();
        for _ in 0..4 {
            tick(&mut app);
        }
        assert!(!game.sandbox_active());
        assert_eq!(game.screen(), Screen::Title);

        // Codex header pill tap -> enters Sandbox -> exit restores Codex overlay open!
        game.meta_ui().update(|s| s.show(false));
        for _ in 0..6 {
            tick(&mut app);
        }
        let codex_pill = open_meta_label(&app, "Sandbox")
            .unwrap_or_else(|| panic!("Codex {w}x{h}: missing Sandbox pill"));
        assert!(
            codex_pill.x >= Fixed::ZERO
                && codex_pill.y >= Fixed::ZERO
                && codex_pill.x + codex_pill.w <= Fixed::from_int(i32::from(w))
                && codex_pill.y + codex_pill.h <= Fixed::from_int(i32::from(h)),
            "Codex {w}x{h}: Sandbox pill overflowed {codex_pill:?}"
        );
        touch_label(&mut app, "Sandbox");
        assert!(
            game.sandbox_active(),
            "Codex {w}x{h}: tapping Sandbox pill must launch Staging Sandbox"
        );
        assert!(!game.meta_ui().get().open);
        game.exit_sandbox();
        for _ in 0..4 {
            tick(&mut app);
        }
        assert!(!game.sandbox_active());
        assert_eq!(game.screen(), Screen::Title);
        assert!(
            game.meta_ui().get().open
                && !game.meta_ui().get().achievements
                && !game.meta_ui().get().records,
            "Codex {w}x{h}: exiting Sandbox must restore Codex overlay"
        );
    }

    // 2. CharSelect 6 KPI Heat Protocol chips toggle game.kpi_protocol() & stay in bounds across all 6 viewports.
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
        app.add_system(sim_input_system::system());
        game.set_lang(Lang::En);
        game.confirm(); // Title -> CharSelect
        for _ in 0..6 {
            tick(&mut app);
        }
        assert_eq!(game.screen(), Screen::CharSelect);
        assert_eq!(game.kpi_protocol(), KpiProtocol::NONE);
        assert!(
            open_meta_label(&app, "Confirm").is_some(),
            "CharSelect {w}x{h}: Confirm CTA must remain visible"
        );
        assert_all_text_in_bounds(&app, w, h, "CharSelect idle");

        // Tap 2 protocol chips on desktop & portrait & landscape.
        let (chip_a, chip_b) = if w >= 800 || h > w {
            ("OTS Lock +25%", "Glass KPI +25%")
        } else if w >= 520 {
            ("OTS Lock", "Glass KPI")
        } else {
            ("OTS", "Glass")
        };
        touch_label(&mut app, chip_a);
        assert!(
            game.kpi_protocol().has(KpiProtocol::OTS_LOCK),
            "CharSelect {w}x{h}: tapping '{chip_a}' must toggle OTS_LOCK"
        );
        touch_label(&mut app, chip_b);
        assert!(
            game.kpi_protocol().has(KpiProtocol::GLASS_KPI),
            "CharSelect {w}x{h}: tapping '{chip_b}' must toggle GLASS_KPI"
        );
        assert_eq!(game.kpi_protocol().score_mult_pct(), 150);
        assert_eq!(game.kpi_protocol().heat_points(), 5);
        assert_all_text_in_bounds(&app, w, h, "CharSelect active KPI");

        if h >= 260 {
            assert!(
                open_meta_label(&app, "150% · Heat 5").is_some(),
                "CharSelect {w}x{h}: live multiplier & heat readout must appear"
            );
            // Compact landscape (`640x294`): Row 3 hero cards must clear the KPI bar cleanly
            // without any entrance-stagger overlap.
            if w == 640 && h == 294 {
                let kpi_label = open_meta_label(&app, "KPI Protocol")
                    .expect("640x294: KPI Protocol header visible");
                let max_card_bottom = app
                    .world
                    .query::<p0nic::view::menu::CardSlot>()
                    .iter()
                    .filter(|(_, c)| game.read(|g| (c.live)(g)))
                    .filter_map(|(e, _)| app.world.get::<ComputedRect>(e).map(|r| r.0.y + r.0.h))
                    .max()
                    .expect("640x294: hero cards visible");
                assert!(
                    max_card_bottom <= kpi_label.y,
                    "640x294: Row 3 bottom ({max_card_bottom}) overlapped KPI bar ({kpi_label:?})"
                );
            }
            touch_label(&mut app, "Clear");
            assert_eq!(
                game.kpi_protocol(),
                KpiProtocol::NONE,
                "CharSelect {w}x{h}: Clear pill must reset kpi_protocol"
            );
        }
    }

    // 2b. Verify multi-App isolation for CharSelect KPI hint (no thread_local! state leak).
    {
        let mut app_a = App::headless(1280, 720);
        let game_a = install(&mut app_a);
        app_a.add_system(sim_input_system::system());
        game_a.set_lang(Lang::En);
        game_a.confirm();
        for _ in 0..6 {
            tick(&mut app_a);
        }
        touch_label(&mut app_a, "Glass KPI +25%");
        assert!(
            open_meta_label(&app_a, "Glass KPI: Max HP -25%, Crit DMG +35% (+25%)").is_some(),
            "App A should display Glass KPI hint after tap"
        );

        let mut app_b = App::headless(1280, 720);
        let game_b = install(&mut app_b);
        game_b.set_lang(Lang::En);
        game_b.confirm();
        for _ in 0..6 {
            tick(&mut app_b);
        }
        assert!(
            open_meta_label(&app_b, "Glass KPI: Max HP -25%, Crit DMG +35% (+25%)").is_none(),
            "App B must not inherit App A's KPI hint state"
        );
    }

    // 3. Records v16 Endgame stats (Best Endless Lap, Endless Floors, Peak KPI Heat, Peak DPS)
    //    render accurately with zero overflow across all 6 viewports + ZH localization.
    let mut meta = progress_meta();
    meta.best_endless_lap = 3;
    meta.best_endless_floor = 12;
    meta.best_protocol_heat = 11;
    meta.best_peak_dps = 4250;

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
        game.update(|g| g.set_meta(meta));
        game.meta_ui().update(|s| s.show_records());
        for _ in 0..6 {
            tick(&mut app);
        }
        assert_all_text_in_bounds(&app, w, h, "Records v16 EN");
        if h >= 250 {
            for expected in [
                "Best Endless Lap",
                "Lap 3",
                "Endless Floors",
                "12",
                "Peak KPI Heat",
                "11/14",
                "Peak DPS",
                "4.2k",
            ] {
                assert!(
                    open_meta_label(&app, expected).is_some(),
                    "Records {w}x{h}: missing v16 stat '{expected}'"
                );
            }
        }
        game.set_lang(Lang::Zh);
        for _ in 0..4 {
            tick(&mut app);
        }
        assert_all_text_in_bounds(&app, w, h, "Records v16 ZH");
        if h >= 250 {
            for expected in ["无尽最高周目", "无尽通关层数", "最高协议热度", "巅峰秒伤"]
            {
                assert!(
                    open_meta_label(&app, expected).is_some(),
                    "Records ZH {w}x{h}: missing v16 label '{expected}'"
                );
            }
        }
    }
}
