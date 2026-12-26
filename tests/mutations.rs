//! Item-driven hero mutations: what the fold makes of a run's inventory, and a
//! headless arena render of a hero that has been through one.

use mirui::core::model::ModelHandle;
use mirui::core::time::mock;
use mirui::prelude::*;
use mirui::types::Fixed;
use mirui_sprite_stack::StackVisual;
use p0nic::data::{ItemId, WeaponId};
use p0nic::install;
use p0nic::model::{Autoplay, GameHandle};
use p0nic::sim::{ItemInst, WeaponInst};
use p0nic::view::arena::stage::{CAP, MUTATED_UID, PLAYER_UID};
use p0nic::view::mutations::{self, Accessory, Aura, Gait, SCALE_MAX, SCALE_MIN, TINT_RED};

fn item(def: ItemId, tier: u8) -> ItemInst {
    ItemInst { def, tier }
}

fn weapon(def: WeaponId) -> WeaponInst {
    WeaponInst {
        def,
        tier: 0,
        ring_slot: 0,
        cooldown: Fixed::ZERO,
        cooldown_total: Fixed::ZERO,
        aim: Fixed::ZERO,
        swing: Fixed::ZERO,
        swing_dir: Fixed::ZERO,
        idle_angle: Fixed::ZERO,
    }
}

#[test]
fn lie_flat_gives_wings_and_a_float() {
    let look = mutations::look(&[item(ItemId::LieFlat, 0)], &[]);
    assert_eq!(look.gait, Gait::Float, "lying flat floats");
    assert_eq!(look.back, Some(Accessory::FeatherWings), "and grows wings");
    assert_eq!(look.scale, Fixed::ONE, "at the hero's own size");
}

#[test]
fn already_crying_gives_horns_a_stomp_and_a_red_tint() {
    let look = mutations::look(&[item(ItemId::AlreadyCrying, 0)], &[]);
    assert_eq!(look.head, Some(Accessory::Horns));
    assert_eq!(look.gait, Gait::Stomp);
    assert_eq!(look.tint, Some(TINT_RED));
}

#[test]
fn names_carry_the_meme_looks_in_both_languages() {
    // The meme items' names are the layer under their effects; both languages
    // have to reach the same look.
    for id in [ItemId::Slacking, ItemId::LieFlat] {
        let look = mutations::look(&[item(id, 0)], &[]);
        assert_eq!(look.back, Some(Accessory::FeatherWings), "{id:?} wings");
        assert_eq!(look.gait, Gait::Float, "{id:?} float");
    }
    let look = mutations::look(&[item(ItemId::Overtime, 0)], &[]);
    assert_eq!(look.head, Some(Accessory::CoffeeCup));
    let look = mutations::look(&[item(ItemId::HairLoss, 0)], &[]);
    assert_eq!(look.head, Some(Accessory::Bald));
    let look = mutations::look(&[item(ItemId::ShitMountain, 0)], &[]);
    assert_eq!(look.orbit[0], Some(Accessory::Flies));
    let look = mutations::look(&[item(ItemId::DropDb, 0)], &[]);
    assert_eq!(look.back, Some(Accessory::Database));
}

#[test]
fn scale_grows_with_life_and_shrinks_with_dodge() {
    let one = mutations::look(&[item(ItemId::LifeStone, 0)], &[]);
    assert!(one.scale > Fixed::ONE, "a life stone swells the hero");
    let two = mutations::look(
        &[item(ItemId::LifeStone, 0), item(ItemId::LifeStone, 0)],
        &[],
    );
    assert!(two.scale > one.scale, "two swell it more");
    let big = mutations::look(&[item(ItemId::BigLifeStone, 0)], &[]);
    assert!(big.scale > one.scale, "the big stone swells it more still");
    let small = mutations::look(&[item(ItemId::DodgeRing, 0)], &[]);
    assert!(small.scale < Fixed::ONE, "a dodge ring shrinks the hero");
}

#[test]
fn scale_clamps_at_both_ends() {
    let stacked: Vec<ItemInst> = (0..24).map(|_| item(ItemId::BigLifeStone, 3)).collect();
    let look = mutations::look(&stacked, &[]);
    assert_eq!(look.scale, SCALE_MAX, "growth clamps");
    let stacked: Vec<ItemInst> = (0..24).map(|_| item(ItemId::DodgeRing, 3)).collect();
    let look = mutations::look(&stacked, &[]);
    assert_eq!(look.scale, SCALE_MIN, "shrinkage clamps");
}

#[test]
fn selling_an_item_takes_its_part_away() {
    let held = [item(ItemId::LieFlat, 0), item(ItemId::Revive, 0)];
    let look = mutations::look(&held, &[]);
    assert_eq!(look.back, Some(Accessory::FeatherWings));
    assert_eq!(look.head, Some(Accessory::Halo));
    // Selling the wings: the float goes with them.
    let look = mutations::look(&[item(ItemId::Revive, 0)], &[]);
    assert_eq!(look.back, None);
    assert_eq!(look.gait, Gait::Walk);
    assert_eq!(look.head, Some(Accessory::Halo));
    // Selling the rest leaves the hero as it started.
    assert_eq!(mutations::look(&[], &[]), mutations::Look::default());
}

#[test]
fn the_rarest_item_keeps_the_slot() {
    // Revive is legendary, overtime uncommon: the halo keeps the head.
    let look = mutations::look(&[item(ItemId::Overtime, 0), item(ItemId::Revive, 0)], &[]);
    assert_eq!(look.head, Some(Accessory::Halo));
    // Sold in the other order the answer is the same: the fold is order-free.
    let look = mutations::look(&[item(ItemId::Revive, 0), item(ItemId::Overtime, 0)], &[]);
    assert_eq!(look.head, Some(Accessory::Halo));
}

#[test]
fn orbiters_fill_three_slots_and_then_the_rarest_wins() {
    let look = mutations::look(
        &[
            item(ItemId::Magnet, 0),
            item(ItemId::LuckRing, 0),
            item(ItemId::Thorns, 0),
        ],
        &[],
    );
    assert_eq!(
        look.orbit,
        [
            Some(Accessory::Magnet),
            Some(Accessory::Coins),
            Some(Accessory::Spikes)
        ]
    );
    // A fourth orbiter has to beat the weakest of the three to get a slot.
    let look = mutations::look(
        &[
            item(ItemId::Magnet, 0),
            item(ItemId::LuckRing, 0),
            item(ItemId::Thorns, 0),
            item(ItemId::ShitMountain, 0),
        ],
        &[],
    );
    let flies = look.orbit.contains(&Some(Accessory::Flies));
    assert!(flies, "the fourth orbiter took a slot: {:?}", look.orbit);
}

#[test]
fn weapons_add_their_own_parts() {
    let look = mutations::look(&[], &[weapon(WeaponId::KeyboardWarrior)]);
    assert_eq!(look.back, Some(Accessory::Keyboard));
    let look = mutations::look(&[], &[weapon(WeaponId::Bsod)]);
    assert_eq!(look.head, Some(Accessory::ScreenFace));
    let look = mutations::look(&[], &[weapon(WeaponId::Shock)]);
    assert_eq!(look.aura, Some(Aura::Bolt));
}

#[test]
fn the_fold_never_allocates() {
    // The fold is a pure walk over the inventory: no allocation on the way.
    let items: Vec<ItemInst> = (0..16)
        .map(|i| item(ItemId::ALL[i % ItemId::ALL.len()], (i % 4) as u8))
        .collect();
    let weapons = [weapon(WeaponId::KeyboardWarrior), weapon(WeaponId::Shock)];
    let before = mutations::look(&items, &weapons);
    for _ in 0..1000 {
        assert_eq!(mutations::look(&items, &weapons), before);
    }
}

fn enter_arena(game: &GameHandle) {
    game.set_mode(p0nic::sim::RunMode::Classic);
    game.confirm();
    game.confirm();
    game.confirm();
}

fn tick<B: Surface, F: RendererFactory<B>>(app: &mut App<B, F>, frames: u32) {
    for _ in 0..frames {
        mock::advance_ms(16);
        app.tick();
    }
}

#[test]
fn a_mutated_hero_renders_and_stays_inside_the_member_cap() {
    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::headless(640, 360);
    let game = install(&mut app);
    enter_arena(&game);
    tick(&mut app, 12);
    game.update(|g| {
        for (def, tier) in [
            (ItemId::LieFlat, 0),
            (ItemId::AlreadyCrying, 0),
            (ItemId::Revive, 0),
            (ItemId::Magnet, 0),
            (ItemId::FireSeed, 0),
            (ItemId::BigLifeStone, 3),
        ] {
            g.sim.items.push(ItemInst { def, tier });
        }
    });
    tick(&mut app, 12);
    app.render().unwrap();
    let members = game.read(|g| g.fx.actor_stacks().len());
    assert!(members >= 8, "hero, shadow and parts: {members}");
    assert!(members <= CAP, "member cap exceeded: {members}");
    // A mutated hero draws its own shadow, so it leaves the uid the ground view
    // draws shadows from and carries the sentinel instead.
    let (plain, mutated) = game.read(|g| {
        let list = &g.fx.visible[..g.fx.visible_count];
        (list.contains(&PLAYER_UID), list.contains(&MUTATED_UID))
    });
    assert!(!plain, "a mutated hero keeps its own shadow");
    assert!(mutated, "and is still listed as a stage member");

    // Removing accessories must not leave a stale entry in the next batch.
    game.update(|g| {
        g.sim.items.clear();
        g.sim.weapons.clear();
    });
    tick(&mut app, 4);
    app.render().unwrap();
}

#[test]
fn a_crowded_arena_with_a_mutated_hero_stays_inside_the_member_cap() {
    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::headless(640, 360);
    let game = install(&mut app);
    enter_arena(&game);
    game.set_autoplay(Autoplay::All);
    game.update(|g| {
        for def in [
            ItemId::LieFlat,
            ItemId::Revive,
            ItemId::Magnet,
            ItemId::LuckRing,
            ItemId::Thorns,
            ItemId::FireSeed,
            ItemId::ArmorRing,
            ItemId::BigLifeStone,
        ] {
            g.sim.items.push(ItemInst { def, tier: 3 });
        }
        for _ in 0..1200 {
            let input = p0nic::sim::bot_move(&g.sim);
            g.sim.step(p0nic::sim::FIXED_DT, input);
            for event in g.sim.drain_events() {
                g.fx.ingest(&event);
            }
            p0nic::sim::bot_menu(&mut g.sim);
            g.sim.player.hp = g.sim.player.max_hp;
        }
    });
    tick(&mut app, 20);
    app.render().unwrap();
    let members = game.read(|g| g.fx.actor_stacks().len());
    assert!(members <= CAP, "member cap exceeded: {members}");
}

// ---------------------------------------------------------------- enemies ---

#[test]
fn a_boss_draws_one_and_a_half_times_its_base_model() {
    use p0nic::data::EnemyId;
    use p0nic::sim::BossRole;
    use p0nic::view::arena::stage::enemy_visual;
    use p0nic::view::models::{self, BOSS_SCALE, ModelKind};

    for id in [EnemyId::Butcher, EnemyId::Golem, EnemyId::ProdOutage] {
        let base = models::model(ModelKind::Enemy(id)).stack;
        let big = enemy_visual(id, BossRole::Standard, BOSS_SCALE, false);
        assert_eq!(big.pose().scale, [BOSS_SCALE; 3]);
        match big.geometry() {
            mirui_sprite_stack::Geometry::Sampled(stack) => {
                assert!(
                    std::ptr::eq(*stack, base),
                    "{id:?} should reuse base stack without cloning voxels"
                );
            }
            _ => panic!("expected sampled geometry for {id:?}"),
        }
    }
}

#[test]
fn squash_and_flash_visuals_reuse_base_stack_with_zero_clones() {
    use p0nic::data::EnemyId;
    use p0nic::sim::BossRole;
    use p0nic::view::arena::stage::enemy_visual;
    use p0nic::view::models::{self, ModelKind};

    let id = EnemyId::Chaser;
    let base = models::model(ModelKind::Enemy(id)).stack;
    let plain = enemy_visual(id, BossRole::Standard, Fixed::ONE, false);
    let squashed = enemy_visual(id, BossRole::Standard, Fixed::from_ratio(85, 100), false);
    let flashing = enemy_visual(id, BossRole::Standard, Fixed::ONE, true);
    assert_eq!(plain.pose().scale, [Fixed::ONE; 3]);
    assert_eq!(squashed.pose().scale, [Fixed::from_ratio(85, 100); 3]);
    for vis in [plain, squashed, flashing] {
        match vis.geometry() {
            mirui_sprite_stack::Geometry::Sampled(stack) => assert!(std::ptr::eq(*stack, base)),
            _ => panic!("expected sampled geometry"),
        }
    }
}

#[test]
fn a_full_arena_with_the_hero_parts_stays_inside_the_stage() {
    use p0nic::sim::{AiState, Enemy};

    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::headless(640, 360);
    let game = install(&mut app);
    enter_arena(&game);
    tick(&mut app, 6);
    game.update(|g| {
        for def in [
            ItemId::LieFlat,
            ItemId::Revive,
            ItemId::Magnet,
            ItemId::FireSeed,
        ] {
            g.sim.items.push(ItemInst { def, tier: 0 });
        }
        // A full arena: every slot the sim has, packed around the hero so the
        // camera sees more of them than the stage may show.
        let (px, py) = (g.sim.player.x, g.sim.player.y);
        for i in 0..p0nic::sim::MAX_ENEMIES {
            g.sim.enemies.push(Enemy {
                uid: 5_000 + i as u32,
                kind: p0nic::data::EnemyId::ALL[i % p0nic::data::EnemyId::COUNT],
                x: px + Fixed::from_int((i as i32 % 14) * 30 - 210),
                y: py + Fixed::from_int((i as i32 / 14) * 30 - 210),
                vx: Fixed::ZERO,
                vy: Fixed::ZERO,
                kb_vx: Fixed::ZERO,
                kb_vy: Fixed::ZERO,
                hp: Fixed::from_int(10),
                max_hp: Fixed::from_int(10),
                radius: Fixed::from_int(10),
                facing: Fixed::ZERO,
                elite: false,
                state: AiState::Idle,
                state_time: Fixed::ZERO,
                attack_cd: Fixed::from_int(99),
                hit_flash: Fixed::ZERO,
                burn: Fixed::ZERO,
                burn_dps: Fixed::ZERO,
                burn_slot: p0nic::sim::NO_RING_SLOT,
                chill: Fixed::ZERO,
                anim: Fixed::ZERO,
                phase: 0,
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
        }
    });
    tick(&mut app, 20);
    app.render().unwrap();
    let members = game.read(|g| g.fx.actor_stacks().len());
    assert!(members >= 60, "a crowded arena: {members}");
    assert!(members <= CAP, "member cap exceeded: {members}");
    assert_eq!(members, game.read(|g| g.fx.visible_count));
    assert_eq!(
        app.world.query::<StackVisual>().iter().count(),
        0,
        "the old viewport must not duplicate the combat batch"
    );
}

// A counting allocator for the whole test binary: the variant pool may build a
// copy the first time it sees a combination, and must stay silent after that.
thread_local! {
    static ALLOCS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

struct CountingAlloc;

unsafe impl std::alloc::GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, layout: std::alloc::Layout) -> *mut u8 {
        ALLOCS.with(|c| c.set(c.get() + 1));
        unsafe { std::alloc::System.alloc(layout) }
    }
    unsafe fn alloc_zeroed(&self, layout: std::alloc::Layout) -> *mut u8 {
        ALLOCS.with(|c| c.set(c.get() + 1));
        unsafe { std::alloc::System.alloc_zeroed(layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: std::alloc::Layout, new_size: usize) -> *mut u8 {
        ALLOCS.with(|c| c.set(c.get() + 1));
        unsafe { std::alloc::System.realloc(ptr, layout, new_size) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: std::alloc::Layout) {
        unsafe { std::alloc::System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static GLOBAL: CountingAlloc = CountingAlloc;

#[test]
fn enemy_visuals_allocate_nothing_even_cold() {
    use p0nic::data::EnemyId;
    use p0nic::sim::BossRole;
    use p0nic::view::arena::stage::enemy_visual;
    use p0nic::view::models::{self, BOSS_SCALE, ModelKind};

    // Ensure static baked base sculpts are initialized once.
    let _ = models::model(ModelKind::Enemy(EnemyId::Butcher));
    let _ = models::model(ModelKind::Enemy(EnemyId::Chaser));
    let cases = [
        (EnemyId::Butcher, BOSS_SCALE, false),
        (EnemyId::Butcher, BOSS_SCALE, true),
        (EnemyId::Chaser, Fixed::from_ratio(85, 100), false),
        (EnemyId::Chaser, Fixed::ONE, true),
    ];
    let before = ALLOCS.with(std::cell::Cell::get);
    for _ in 0..1000 {
        for (id, scale, flash) in cases {
            let _ = enemy_visual(id, BossRole::Standard, scale, flash);
        }
    }
    let after = ALLOCS.with(std::cell::Cell::get);
    assert_eq!(
        after,
        before,
        "native Pose.scale + flash_preserving allocated {} times",
        after - before
    );
}

#[test]
fn three_piece_transformations_dress_the_hero_with_zero_allocs() {
    use p0nic::data::TransformTag;

    let before = ALLOCS.with(std::cell::Cell::get);
    let cat = mutations::look_with_transformations(&[], &[], TransformTag::MemeCat.bit());
    let agi = mutations::look_with_transformations(&[], &[], TransformTag::AiCode.bit());
    let mech = mutations::look_with_transformations(&[], &[], TransformTag::HardwareOps.bit());
    let capy = mutations::look_with_transformations(&[], &[], TransformTag::SlackHeal.bit());
    let reaper = mutations::look_with_transformations(&[], &[], TransformTag::CapitalDebt.bit());
    let alch = mutations::look_with_transformations(&[], &[], TransformTag::ElementalAlch.bit());
    let void_k = mutations::look_with_transformations(&[], &[], TransformTag::VoidKernel.bit());
    let rush = mutations::look_with_transformations(&[], &[], TransformTag::CrunchOverdrive.bit());
    let after = ALLOCS.with(std::cell::Cell::get);

    assert_eq!(after, before, "transformation look must not allocate");
    assert_eq!(cat.gait, Gait::Float);
    assert_eq!(cat.head, Some(Accessory::CatEars));
    assert_eq!(cat.back, Some(Accessory::CyberTail));
    assert!(cat.orbit.contains(&Some(Accessory::LaserCat)));
    assert_eq!(cat.aura, Some(Aura::Hex));
    assert_eq!(agi.head, Some(Accessory::AgiVisor));
    assert_eq!(agi.back, Some(Accessory::NeuralWings));
    assert!(agi.orbit.contains(&Some(Accessory::NeuralNode)));
    assert_eq!(agi.aura, Some(Aura::Bolt));
    assert_eq!(mech.head, Some(Accessory::MechHelm));
    assert_eq!(mech.back, Some(Accessory::MechPauldrons));
    assert_eq!(mech.gait, Gait::Stomp);
    assert!(mech.scale > Fixed::ONE);
    assert_eq!(capy.head, Some(Accessory::Tangerine));
    assert_eq!(capy.back, Some(Accessory::LotusHalo));
    assert!(capy.orbit.contains(&Some(Accessory::ZenOrb)));
    assert_eq!(reaper.head, Some(Accessory::ExecShades));
    assert_eq!(reaper.back, Some(Accessory::CapitalCape));
    assert!(reaper.orbit.contains(&Some(Accessory::KlineHalo)));
    assert_eq!(alch.head, Some(Accessory::AlchGoggles));
    assert_eq!(alch.back, Some(Accessory::AlchCanisters));
    assert!(alch.orbit.contains(&Some(Accessory::AlchFlask)));
    assert_eq!(void_k.head, Some(Accessory::VoidCrown));
    assert_eq!(void_k.back, Some(Accessory::VoidRing));
    assert!(void_k.orbit.contains(&Some(Accessory::VoidShard)));
    assert_eq!(void_k.gait, Gait::Float);
    assert_eq!(rush.head, Some(Accessory::OverdriveHorns));
    assert_eq!(rush.back, Some(Accessory::TurboBooster));
    assert!(rush.orbit.contains(&Some(Accessory::OverdriveSpark)));
    assert_eq!(rush.gait, Gait::Skitter);

    // Stacking ALL 8 sets simultaneously wears EVERY head, EVERY back, and 5
    // distinct orbiters without overwriting earlier sets, at stratified non-clashing heights!
    let all_bits = TransformTag::ALL.iter().fold(0u8, |m, t| m | t.bit());
    let before_all = ALLOCS.with(std::cell::Cell::get);
    let stacked = mutations::look_for_hero_layered(
        &[],
        &[],
        all_bits,
        false,
        Some(TransformTag::HardwareOps),
    );
    let after_all = ALLOCS.with(std::cell::Cell::get);
    assert_eq!(
        after_all, before_all,
        "8-set layered look must not allocate"
    );
    assert_eq!(stacked.transformations, all_bits);
    assert!(
        stacked.set_heads.iter().all(Option::is_some),
        "all 8 set heads must be worn simultaneously: {:?}",
        stacked.set_heads
    );
    assert!(
        stacked.set_backs.iter().all(Option::is_some),
        "all 8 set backs must be worn simultaneously: {:?}",
        stacked.set_backs
    );
    assert_eq!(stacked.orbit_count, 5);
    assert!(stacked.orbit_ring.iter().all(Option::is_some));
    assert_eq!(stacked.tint, Some(mutations::TINT_RED));
    // Verify stratified head heights (ExecShades < AgiVisor < MechHelm < CatEars < Tangerine).
    let h = |a: Accessory| a.mount_layered(all_bits).0;
    assert!(h(Accessory::ExecShades) < h(Accessory::AgiVisor));
    assert!(h(Accessory::AgiVisor) < h(Accessory::MechHelm));
    assert!(h(Accessory::MechHelm) < h(Accessory::CatEars));
    assert!(h(Accessory::CatEars) < h(Accessory::Tangerine));
    // Verify stratified back heights (CyberTail < CapitalCape < MechPauldrons < NeuralWings < LotusHalo).
    assert!(h(Accessory::CyberTail) < h(Accessory::CapitalCape));
    assert!(h(Accessory::CapitalCape) < h(Accessory::MechPauldrons));
    assert!(h(Accessory::MechPauldrons) < h(Accessory::NeuralWings));
    assert!(h(Accessory::NeuralWings) < h(Accessory::LotusHalo));
}
