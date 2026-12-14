//! Exercise progression at simulation boundaries, not by injecting unlocks.
use super::*;
use crate::data::{ACH_COUNT, ACHIEVEMENTS, AchCond, RunStat as R};

fn fresh() -> Sim {
    Sim::new(cfg(WeaponId::ShortClub))
}

fn resume(sim: &Sim) -> Sim {
    let mut bytes = Vec::new();
    assert!(sim.save_checkpoint(&mut bytes));
    let loaded = Sim::load_checkpoint(&bytes).unwrap();
    assert_eq!(loaded.feats, sim.feats);
    loaded
}

fn settle(sim: &mut Sim, victory: bool) {
    sim.phase = if victory {
        Phase::Victory
    } else {
        Phase::Defeat
    };
    sim.settle_meta();
}

fn clear_four(sim: &mut Sim) {
    let boss = sim
        .tower
        .rooms
        .iter()
        .position(|r| r.active && r.kind == RoomKind::BossHall)
        .unwrap();
    sim.tower.rooms[boss].combat_waves_left = 0;
    sim.tower.active_combat_room = Some(boss as u8);
    sim.update_tower(FIXED_DT);
    assert!(sim.tower.elevator_ready);
}

fn hit(sim: &mut Sim, i: usize, damage: i32, crit: bool, weapon: WeaponId) {
    sim.damage_enemy(
        i,
        Fixed::from_int(damage),
        crit,
        Some(weapon),
        Fixed::ZERO,
        Fixed::ZERO,
        Fixed::ZERO,
        0,
        Fixed::ZERO,
        [sim.player.x, sim.player.y],
        false,
    );
}

fn foe(sim: &mut Sim, hp: i32) {
    push_enemy(
        sim,
        EnemyId::Chaser,
        Fixed::from_int(400),
        Fixed::from_int(400),
        Fixed::from_int(hp),
    );
}

#[test]
fn no_free_achievements_for_starting_dying_or_owning_an_old_profile() {
    assert_eq!(ACH_COUNT, 121);
    let mut sim = fresh();
    sim.meta.runs = 100_000;
    for (id, a) in ACHIEVEMENTS.iter().enumerate() {
        assert_eq!(a.id as usize, id);
        assert!(sim.meta.ach_progress(a.id).1 > 0, "empty target {id}");
        if id >= 64 {
            assert!(!matches!(a.cond, AchCond::Runs(_) | AchCond::Wave(_)));
        }
    }
    settle(&mut sim, false);
    for id in 64..ACH_COUNT {
        assert!(!sim.meta.ach_done(id as u16), "unearned {id}");
    }
    assert_eq!(sim.meta.no_dmg_waves, 0);
    assert!(!sim.meta.ach_done(13));
}

#[test]
fn four_floor_certification_requires_full_history_and_survives_repayment_and_reload() {
    for (peak, clean) in [(29, true), (30, false), (100, false)] {
        let mut sim = Sim::new_with_mode(cfg(WeaponId::ShortClub), RunMode::Tower);
        sim.enter_tower_floor(4, 0);
        sim.add_tech_debt(peak, false);
        let mut sim = resume(&sim);
        sim.reduce_tech_debt(100);
        let mut sim = resume(&sim);
        assert_eq!(sim.debt.pct, 0);
        assert_eq!(sim.peak_debt(), peak);
        clear_four(&mut sim);
        let mut sim = resume(&sim);
        assert!(sim.take_tower_elevator(false));
        assert_eq!(sim.evaluate_ending() == EndingId::ZenSlacker, clean);
        sim.settle_meta();
        assert_eq!(sim.meta.ach_done(120), clean);
        assert_eq!(sim.meta.max_debt_survived, peak);
        assert!(!sim.meta.ach_done(101));
        assert!(!sim.meta.ach_done(4));
        assert_eq!(sim.meta, MetaState::decode(&sim.meta.encode()).unwrap());
    }
    let mut sim = Sim::new_with_mode(cfg(WeaponId::ShortClub), RunMode::Tower);
    sim.enter_tower_floor(4, 0);
    clear_four(&mut sim);
    assert!(sim.enter_prod_b2_floor());
    sim.add_tech_debt(60, false);
    settle(&mut sim, false);
    assert!(sim.meta.ach_done(112) && sim.meta.ach_done(120));
}

#[test]
fn hitless_is_stricter_than_hp_loss_and_perfect_waves_need_real_hits() {
    let mut sim = fresh();
    sim.player.shield = Fixed::from_int(20);
    sim.hurt_player(Fixed::ONE, Fixed::ZERO, Fixed::ZERO);
    sim.end_wave();
    settle(&mut sim, false);
    assert!(sim.meta.ach_done(13));
    assert!(sim.meta.ach_done(90));
    assert!(!sim.meta.ach_done(65) && !sim.meta.ach_done(118));
    assert!(sim.meta.ach_done(101) && sim.meta.ach_done(70));
    let mut s = fresh();
    for n in 1..=20 {
        s.wave = n;
        if n == 10 {
            s.player.invuln = Fixed::ZERO;
            s.player.shield = Fixed::from_int(2);
            s.hurt_player(Fixed::ONE, Fixed::ZERO, Fixed::ZERO);
        }
        if n == 11 {
            s.player.hp = Fixed::ONE;
        }
        s.end_wave();
        if n == 14 {
            s = resume(&s);
        }
        if n == 19 {
            assert_eq!(s.finish_scores().values[R::Untouched as usize], 9);
        }
    }
    s.settle_meta();
    for id in [65, 66, 67, 75, 101, 102, 103, 104, 105] {
        assert!(s.meta.ach_done(id), "{id}");
    }
    assert!(!s.meta.ach_done(107));
}

#[test]
fn event_pressure_cannot_turn_a_hit_into_a_dodge_or_drop_a_streak() {
    let mut s = fresh();
    s.events.resize(MAX_EVENTS, SimEvent::ShopSold);
    for _ in 0..9 {
        s.dash.just_window = Fixed::ONE;
        s.dash.just_triggered = false;
        assert!(s.try_just_dodge(Fixed::ZERO, Fixed::ZERO));
    }
    s.dash.just_window = Fixed::ZERO;
    s.player.invuln = Fixed::ZERO;
    s.hurt_player(Fixed::ONE, Fixed::ZERO, Fixed::ZERO);
    assert_eq!(s.feats.dodge_streak, 0);
    for _ in 0..10 {
        s.emit(SimEvent::PlayerDodged {
            x: Fixed::ZERO,
            y: Fixed::ZERO,
        });
    }
    assert_eq!(s.feats.dodge_streak, 0);
    for _ in 0..11 {
        s.dash.just_window = Fixed::ONE;
        s.dash.just_triggered = false;
        assert!(s.try_just_dodge(Fixed::ZERO, Fixed::ZERO));
    }
    s.end_wave();
    settle(&mut s, false);
    assert!(!s.meta.ach_done(65));
    assert!(s.meta.ach_done(72) && s.meta.ach_done(73));
}

#[test]
fn health_distance_and_time_track_actual_play_including_revives() {
    let mut s = fresh();
    s.heal_player(Fixed::from_int(200));
    assert_eq!(s.feats.wave.healed, Fixed::ZERO);
    s.player.max_hp = Fixed::from_int(300);
    s.player.hp = Fixed::ONE;
    s.heal_player(Fixed::from_int(200));
    s.player.hp = Fixed::ONE;
    for _ in 0..20 {
        foe(&mut s, 0);
    }
    s.reap_enemies();
    s.player.revives = 3;
    for _ in 0..3 {
        s.player.hp = Fixed::ZERO;
        s.check_player_death();
    }
    let still = MoveInput {
        x: Fixed::ZERO,
        y: Fixed::ZERO,
    };
    s.cinematic = true;
    s.update_player(Fixed::ONE, still);
    assert_eq!(s.feats.still, Fixed::ZERO);
    s.cinematic = false;
    for _ in 0..300 {
        s.update_player(Fixed::ONE, still);
    }
    let walk = MoveInput {
        x: Fixed::ONE,
        y: Fixed::ZERO,
    };
    for _ in 0..800 {
        s.player.x = Fixed::from_int(50);
        s.update_player(Fixed::ONE, walk);
    }
    s.time = Fixed::from_int(3600);
    let mut s = resume(&s);
    settle(&mut s, true);
    for id in [64, 68, 69, 74, 76, 109, 110] {
        assert!(s.meta.ach_done(id), "{id}");
    }
}

#[test]
fn real_hits_crit_chains_and_overkill_do_not_include_corpses_or_splash() {
    let mut s = fresh();
    s.upgrade_bonus[Stat::CritChance as usize] = 95;
    s.upgrade_bonus[Stat::Armor as usize] = 100;
    s.recompute_stats();
    for _ in 0..2048 {
        assert!(s.compute_hit(Fixed::ONE, WeaponKind::Melee, Fixed::ONE).1);
    }
    foe(&mut s, 2000);
    s.events.resize(MAX_EVENTS, SimEvent::ShopSold);
    for _ in 0..50 {
        hit(&mut s, 0, 1, true, WeaponId::ShortClub);
        s.apply_direct_damage(0, Fixed::ONE, false, None);
    }
    hit(&mut s, 0, 9999, true, WeaponId::ShortClub);
    hit(&mut s, 0, 15000, false, WeaponId::ShortClub);
    s.end_wave();
    settle(&mut s, false);
    for id in [71, 80, 81, 82, 83, 89, 118] {
        assert!(s.meta.ach_done(id), "{id}");
    }
    assert_eq!(s.meta.ach_progress(80), (9999, 9999));
    assert!(!s.meta.ach_done(90));
    let mut s = fresh();
    foe(&mut s, 500);
    for _ in 0..2 {
        for _ in 0..9 {
            hit(&mut s, 0, 1, true, WeaponId::ShortClub);
        }
        hit(&mut s, 0, 1, false, WeaponId::ShortClub);
    }
    s.end_wave();
    settle(&mut s, false);
    assert_eq!(s.meta.ach_progress(81), (9, 10));
    assert!(!s.meta.ach_done(118));
}

#[test]
fn elemental_targets_are_distinct_simultaneous_and_alive() {
    let mut s = fresh();
    let p = Fixed::from_int(400);
    for _ in 0..2 {
        s.spawn_surface(SurfaceKind::Coffee, p, p, Fixed::from_int(100));
    }
    for _ in 0..9 {
        foe(&mut s, 1000);
    }
    assert!(s.react_surface_at(p, p, ElementStimulus::Lightning, Fixed::ONE));
    assert_eq!(s.feats.scores.values[R::Chain as usize], 9);
    for _ in 9..190 {
        foe(&mut s, 1000);
    }
    assert!(s.react_surface_at(p, p, ElementStimulus::Lightning, Fixed::ONE));
    for e in s.enemies.iter_mut().take(20) {
        e.burn = Fixed::ONE;
    }
    s.enemies[0].hp = Fixed::ZERO;
    s.update_enemies(FIXED_DT);
    assert_eq!(s.feats.scores.values[R::Burning as usize], 19);
    s.enemies[0].hp = Fixed::ONE;
    s.update_enemies(FIXED_DT);
    for _ in 0..500 {
        s.explode(Fixed::ZERO, Fixed::ZERO, Fixed::ONE, Fixed::ONE, None);
    }
    settle(&mut s, false);
    for id in [84, 85, 86, 87, 117] {
        assert!(s.meta.ach_done(id), "{id}");
    }
}

#[test]
fn venom_follows_the_enemy_through_swap_remove_and_does_not_count_an_ordinary_burn() {
    let mut s = fresh();
    foe(&mut s, 0);
    foe(&mut s, 10000);
    hit(&mut s, 1, 1, false, WeaponId::VenomKiss);
    assert!(s.feats.poisoned(1));
    s.reap_enemies();
    assert!(s.feats.poisoned(0) && !s.feats.poisoned(1));
    let mut s = resume(&s);
    s.update_enemies(Fixed::ONE);
    assert_eq!(s.feats.venom, Fixed::from_int(3));
    s.grant_item(ItemId::FireSeed, 1);
    hit(&mut s, 0, 1, false, WeaponId::ShortClub);
    assert!(!s.feats.poisoned(0));
    s.update_enemies(Fixed::ONE);
    assert_eq!(s.feats.venom, Fixed::from_int(3));
    s.grant_item(ItemId::DeadlyPoison, 1);
    hit(&mut s, 0, 1, false, WeaponId::ShortClub);
    assert!(s.feats.poisoned(0));
    s.feats.venom = Fixed::from_int(4999);
    s.enemies[0].hp = Fixed::ONE;
    s.update_enemies(Fixed::ONE);
    assert_eq!(s.feats.venom, Fixed::from_int(5000));
    settle(&mut s, false);
    assert!(s.meta.ach_done(88));
}

#[test]
fn real_deaths_and_material_pickups_are_separate_from_money_and_wave_cleanup() {
    let mut s = fresh();
    let (x, y) = (s.player.x, s.player.y);
    s.spawn_pickup(PickupKind::Material, x, y, 35);
    s.update_pickups(FIXED_DT);
    for _ in 0..50 {
        foe(&mut s, 0);
    }
    s.reap_enemies();
    s.end_wave();
    settle(&mut s, false);
    assert!(!s.meta.ach_done(116));
    assert!(s.meta.ach_done(114));
    assert!(!s.meta.ach_done(47));
    let earned = s.meta.materials_earned;
    assert!((35..100).contains(&earned));
    let mut other = fresh();
    other.set_meta(MetaState::decode(&s.meta.encode()).unwrap());
    for _ in 0..50 {
        foe(&mut other, 0);
    }
    other.reap_enemies();
    other.spawn_pickup(PickupKind::Material, x, y, 65);
    other.end_wave();
    settle(&mut other, false);
    assert!(other.meta.ach_done(91) && other.meta.ach_done(116));
    assert!(!other.meta.ach_done(47) && !other.meta.ach_done(77));
    assert_eq!(other.meta.ach_progress(47), (50, 100));
    let mut many = fresh();
    many.set_meta(other.meta);
    for _ in 0..10 {
        for _ in 0..100 {
            foe(&mut many, 0);
        }
        many.reap_enemies();
    }
    settle(&mut many, false);
    for id in [47, 77, 78] {
        assert!(many.meta.ach_done(id), "{id}");
    }
    assert!(!many.meta.ach_done(79));
}

#[test]
fn shop_counts_actual_transactions_interest_and_fresh_offers_only() {
    let mut s = fresh();
    s.enter_shop();
    assert!(!s.buy(1));
    assert!(!s.reroll());
    assert_eq!(s.feats.scores.values[R::Purchases as usize], 0);
    assert_eq!(s.feats.scores.values[R::Broke as usize], 0);
    s.offers[0].kind = OfferKind::Item(ItemId::FireSeed, 4);
    s.offers[0].locked = true;
    s.gain_materials(2000);
    for _ in 0..20 {
        assert!(s.reroll());
    }
    assert_eq!(s.feats.scores.values[R::LuckyTen as usize], 0);
    let mut s = resume(&s);
    for batch in 0..5 {
        if batch > 0 {
            assert!(s.reroll());
        }
        for i in 0..4 {
            s.offers[i].kind = OfferKind::Item(ItemId::LifeStone, 4);
            s.offers[i].price = 1;
            if batch == 0 && i == 2 {
                assert!(s.buy_with_debt(i));
            } else {
                assert!(s.buy(i));
            }
            assert!(!s.buy(i));
        }
    }
    let cost = s.reroll_cost();
    s.player.materials = cost;
    assert!(s.reroll());
    assert_eq!(s.player.materials, 0);
    assert!(s.grant_item(ItemId::Interest, 1));
    s.gain_materials(200);
    for _ in 0..9 {
        s.settle_wave_economy(true);
    }
    assert_eq!(s.feats.scores.values[R::Interest as usize], 90);
    s.settle_wave_economy(false);
    assert_eq!(s.feats.scores.values[R::Interest as usize], 110);
    assert!(s.grant_weapon(WeaponId::ShortClub, 3));
    assert!(s.grant_weapon(WeaponId::ShortClub, 3));
    settle(&mut s, false);
    for id in [91, 92, 93, 94, 95, 96, 98, 99, 100] {
        assert!(s.meta.ach_done(id), "{id}");
    }
    assert!(!s.meta.ach_done(97));
    let mut ten = fresh();
    for tier in [4, 4, 1, 1, 1, 1, 1, 1, 1] {
        ten.feats.roll_stock(tier);
    }
    assert_eq!(ten.feats.scores.values[R::LuckyTen as usize], 0);
    let mut ten = resume(&ten);
    ten.feats.roll_stock(2);
    settle(&mut ten, false);
    assert!(ten.meta.ach_done(97));
}

#[test]
fn winning_build_checks_history_including_sold_gear_and_skipped_choices() {
    let mut s = Sim::new_with_mode(cfg(WeaponId::ShortClub), RunMode::Tower);
    s.config.danger = 5;
    for _ in 0..65 {
        s.grant_item(ItemId::LifeStone, 1);
    }
    s.grant_item(ItemId::Yolo, 1);
    // An automatic merge keeps the single starter. Declining a roll isn't
    // an upgrade, and doesn't discard the other pending level.
    s.grant_weapon(WeaponId::ShortClub, 1);
    assert!(!s.skip_upgrade());
    s.phase = Phase::LevelUp;
    s.pending_levelups = 2;
    s.gen_choices();
    let old = s.upgrade_bonus;
    assert!(!s.choose_upgrade(4));
    assert!(s.skip_upgrade());
    assert_eq!(s.pending_levelups, 1);
    assert_eq!(s.phase, Phase::LevelUp);
    let mut s = resume(&s);
    assert!(s.skip_upgrade());
    assert!(!s.skip_upgrade());
    assert_eq!(s.phase, Phase::Arena);
    assert_eq!(s.upgrade_bonus, old);
    for _ in 0..10 {
        s.finish_encounter();
    }
    settle(&mut s, true);
    for id in [36, 106, 107, 108, 115, 119] {
        assert!(s.meta.ach_done(id), "{id}");
    }
    let mut s = fresh();
    s.phase = Phase::LevelUp;
    s.pending_levelups = 1;
    s.gen_choices();
    assert!(s.choose_upgrade(0));
    assert_eq!(s.phase, Phase::Shop);
    assert!(s.grant_weapon(WeaponId::Missile, 1));
    let slot = s
        .weapons
        .iter()
        .position(|w| w.def == WeaponId::Missile)
        .unwrap();
    assert!(s.sell_weapon(slot));
    let mut s = resume(&s);
    settle(&mut s, true);
    for id in [106, 107, 108, 119] {
        assert!(!s.meta.ach_done(id), "{id}");
    }
    let mut s = fresh();
    s.grant_item(ItemId::Yolo, 1);
    s.grant_item(ItemId::Revive, 1);
    settle(&mut s, false);
    assert!(!s.meta.ach_done(36));
}

#[test]
fn every_scheduled_boss_must_die_and_arena_cleanup_does_not_count() {
    for miss in [false, true] {
        let mut s = fresh();
        for (i, w) in WAVES.iter().enumerate() {
            s.wave = i as u32 + 1;
            if let Some(kind) = w.boss {
                push_enemy(
                    &mut s,
                    kind,
                    Fixed::from_int(220),
                    Fixed::from_int(220),
                    Fixed::ZERO,
                );
                if !miss || s.wave != 20 {
                    s.reap_enemies();
                }
            }
            s.end_wave();
        }
        s.settle_meta();
        assert_eq!(s.meta.ach_done(111), !miss);
        assert!(s.meta.ach_done(113));
        assert!(!s.meta.ach_done(114));
    }
}

#[test]
fn old_achievement_bits_survive_and_a_provisional_defeat_cannot_pad_record_highs() {
    let mut s = fresh();
    let mut profile = MetaState::default();
    profile.ach[1] = 1 << (119 - 64);
    let old = profile.encode();
    assert_eq!(old[0], 7);
    s.set_meta(MetaState::decode(&old).unwrap());
    s.gain_materials(220);
    let before = s.meta;
    settle(&mut s, false);
    assert!(s.meta.ach_done(92));
    assert!(s.hotfix_revive());
    s.meta = before;
    s.spend_materials(200);
    settle(&mut s, false);
    assert_eq!(s.meta.ach_progress(92), (20, 200));
    assert_eq!(s.meta.ach_progress(119), (1, 1));
    assert_eq!(s.meta.runs, 1);
    let encoded = s.meta.encode();
    assert_eq!(encoded[0], 9);
    assert_eq!(MetaState::decode(&encoded), Some(s.meta));
    assert!(MetaState::decode(&encoded[..encoded.len() - 1]).is_none());
}
