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
