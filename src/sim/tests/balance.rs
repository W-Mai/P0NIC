//! Growth, wave composition and counterplay under real simulation timing.

use super::*;
use crate::data::{MoveKind, TransformTag};

#[test]
fn early_levels_and_elite_rewards_survive_late_game_scaling() {
    assert_eq!(
        (1..=7).map(xp_for_level).collect::<Vec<_>>(),
        [6, 11, 16, 21, 26, 31, 36]
    );
    assert!(xp_for_level(20) > xp_for_level(10) * 3);
    assert_eq!(xp_for_level(u32::MAX), i32::MAX);

    let mut sim = Sim::new(cfg(WeaponId::Missile));
    let early = sim.crate_chance(false);
    sim.wave = 7;
    assert_eq!(sim.crate_chance(false), early);
    sim.wave = 20;
    let late = sim.crate_chance(false);
    assert!(late > Fixed::ZERO && late < early);
    assert_eq!(sim.crate_chance(true), early);
    sim.grant_item(ItemId::CrateLuck, 1);
    assert!(sim.crate_chance(false) > late);
    let lucky = sim.crate_chance(true);
    sim.enter_tower_floor(1, 0);
    assert_eq!(sim.crate_chance(false), lucky);
    sim.enter_tower_floor(4, 0);
    assert!(sim.crate_chance(false) < lucky);
    assert_eq!(sim.crate_chance(true), lucky);
}

#[test]
fn saving_materials_has_a_payoff_and_a_ceiling() {
    let mut sim = Sim::new(cfg(WeaponId::Missile));
    sim.transformations |= TransformTag::CapitalDebt.bit();
    let mut hit = |wallet| {
        sim.player.materials = wallet;
        sim.compute_hit(Fixed::from_int(100), WeaponKind::Ranged, Fixed::ONE)
            .0
    };
    assert!(hit(50) > hit(49));
    assert!(hit(250) > hit(249));
    assert_eq!(hit(250), hit(5000));

    sim.grant_item(ItemId::CyberRecon, 1);
    sim.debt.pct = 10;
    sim.settle_recon(false);
    assert_eq!(sim.perm_damage, 10);
    sim.debt.pct = 0;
    sim.settle_recon(false);
    assert_eq!(sim.perm_damage, 30);
    sim.settle_recon(true);
    assert_eq!(sim.perm_damage, 40);
    assert_eq!(sim.player.materials, 5000);
}

#[test]
fn selling_a_clearance_draw_cannot_buy_the_next_one() {
    let mut sim = Sim::new(cfg(WeaponId::Missile));
    sim.enter_shop();
    sim.player.materials = 15;
    sim.buy_clearance_box().unwrap();
    assert!(sim.sell_item(0));
    assert!(sim.buy_clearance_box().is_none());
    assert_eq!(sim.clearance_box_cost(), 30);
    sim.player.materials = 100;
    assert!(sim.reroll());
    assert_eq!(sim.clearance_box_cost(), 30);
    sim.buy_clearance_box().unwrap();
    assert_eq!(sim.clearance_box_cost(), 45);
    assert!(sim.next_wave());
    assert_eq!(sim.clearance_box_cost(), 15);
}

#[test]
fn an_unaffordable_draw_waits_instead_of_rerolling_every_frame() {
    fn lineup(hz: i32) -> Vec<(EnemyId, bool)> {
        let mut sim = Sim::new(cfg(WeaponId::Missile));
        sim.wave = 16;
        sim.wave_len = sim.wave_def().duration;
        // Isolate the spawner. Do not let the low-crowd boost or combat RNG
        // change the budget or the draws between samples.
        for _ in 0..12 {
            sim.spawn_enemy(EnemyId::Chaser, Fixed::ONE, Fixed::ONE, false);
        }
        let mut result = Vec::new();
        for frame in 0..30 * hz {
            let dt = Fixed::from_ratio(frame + 1, hz) - Fixed::from_ratio(frame, hz);
            sim.update_spawner(dt);
            for h in sim.hazards.drain(..) {
                if let HazardKind::Spawn(kind, elite) = h.kind {
                    result.push((kind, elite));
                }
            }
        }
        result
    }
    let expected = lineup(30);
    assert!(expected.iter().any(|(kind, _)| *kind == EnemyId::Tank));
    assert_eq!(lineup(60), expected);
    assert_eq!(lineup(120), expected);
}

fn before_intercept(radius: i32) -> Sim {
    let mut sim = Sim::new(cfg(WeaponId::Missile));
    sim.weapons.clear();
    let (x, y) = (sim.player.x, sim.player.y);
    sim.spawn_enemy(EnemyId::Butcher, x, y, false);
    sim.player.x += Fixed::from_int(radius);
    sim.enemies[0].state = AiState::Chase;
    sim.enemies[0].attack_cd = Fixed::from_int(3);
    sim.spell_cd[0] = Fixed::from_int(2) + FIXED_DT;
    sim
}

#[test]
fn a_locked_warning_catches_the_circle_but_leaves_time_to_turn_away() {
    for radius in [90, 205, 300] {
        for sign in [Fixed::ONE, -Fixed::ONE] {
            for turn in [false, true] {
                let mut sim = before_intercept(radius);
                sim.step(
                    FIXED_DT,
                    MoveInput {
                        x: Fixed::ZERO,
                        y: sign,
                    },
                );
                let mark = sim.hazards[0];
                assert_eq!(mark.sky, Some(SkyKind::Cleaver));
                assert_eq!(mark.total, Fixed::from_ratio(3, 4));
                assert!(mark.damage > Fixed::ZERO);
                for frame in 1..=48 {
                    let boss = sim.enemies[0];
                    let dx = sim.player.x - boss.x;
                    let dy = sim.player.y - boss.y;
                    let d = dist(sim.player.x, sim.player.y, boss.x, boss.y);
                    let correction =
                        ((Fixed::from_int(radius) - d) / 27).clamp(-Fixed::ONE, Fixed::ONE);
                    let direction = if turn && frame >= 16 { -sign } else { sign };
                    let input = MoveInput {
                        x: dx / d * correction - dy / d * direction,
                        y: dy / d * correction + dx / d * direction,
                    };
                    sim.step(FIXED_DT, input);
                    if frame < 47 {
                        assert_eq!((sim.hazards[0].x, sim.hazards[0].y), (mark.x, mark.y));
                        assert_eq!(sim.damage_taken, Fixed::ZERO);
                    }
                }
                assert!(sim.hazards.iter().all(|h| h.sky.is_none()));
                assert_eq!(
                    sim.damage_taken > Fixed::ZERO,
                    !turn,
                    "r={radius}, sign={sign}"
                );
            }
        }
    }
}

#[test]
fn only_the_active_boss_can_intercept_a_running_player() {
    let mut sim = before_intercept(205);
    sim.player.vx = stats::BASE_SPEED;
    sim.boss_intercept(0);
    assert!(sim.hazards.is_empty(), "moving radially");
    sim.player.vx = Fixed::ZERO;
    sim.player.vy = stats::BASE_SPEED;
    sim.dash.timer = Fixed::HALF;
    sim.boss_intercept(0);
    assert!(sim.hazards.is_empty(), "mid-dash");
    sim.dash.timer = Fixed::ZERO;
    sim.cinematic = true;
    sim.update_enemies(FIXED_DT);
    sim.cinematic = false;
    sim.enemies[0].stagger_timer = Fixed::ONE;
    sim.update_enemies(FIXED_DT);
    assert!(sim.hazards.is_empty());
    sim.enemies[0].stagger_timer = Fixed::ZERO;
    let boss = sim.enemies[0];
    sim.spawn_enemy(boss.kind, boss.x, boss.y, false);
    sim.spell_cd[1] = sim.spell_cd[0];
    sim.update_enemies(FIXED_DT);
    sim.update_enemies(FIXED_DT);
    assert_eq!(sim.hazards.len(), 1);
    let mark = sim.hazards[0];
    assert_eq!(mark.kind, HazardKind::Intercept(boss.uid));
    let mut bytes = Vec::new();
    assert!(sim.save_checkpoint(&mut bytes));
    let mut sim = Sim::load_checkpoint(&bytes).unwrap();
    assert_eq!(sim.hazards, [mark]);
    sim.enemies[0].hp = Fixed::ZERO;
    sim.reap_enemies();
    assert!(sim.boss_uid.is_some());
    assert!(sim.hazards.is_empty());
}

#[test]
fn an_interception_respects_approval_zones_and_just_dodge() {
    for dash in [false, true] {
        let mut sim = before_intercept(205);
        sim.player.vy = stats::BASE_SPEED;
        sim.boss_intercept(0);
        let mark = sim.hazards[0];
        sim.player.x = mark.x;
        sim.player.y = mark.y;
        if dash {
            assert!(sim.trigger_dash(MoveInput {
                x: Fixed::ONE,
                y: Fixed::ZERO
            }));
        } else {
            sim.boss_arena.nodes[0] = BossNode {
                active: true,
                kind: BossNodeKind::ApprovalZone,
                x: mark.x,
                y: mark.y,
                radius: Fixed::from_int(50),
                ..Default::default()
            };
        }
        sim.update_hazards(mark.delay);
        assert!(sim.hazards.is_empty());
        assert_eq!(sim.damage_taken, Fixed::ZERO);
        assert_eq!(sim.dash.just_triggered, dash);
    }
}

#[test]
fn tower_spells_land_in_the_locked_hall_in_every_layout() {
    for layout in 0..tower::TOWER_LAYOUT_COUNT {
        for mirror in [true, false] {
            let mut sim = Sim::new_with_options(cfg(WeaponId::Missile), RunMode::Tower, false);
            sim.tower = TowerState::generate_with_layout(4, 0, layout as u8, mirror);
            sim.tower.active_combat_room = Some(6);
            sim.tower.current_room = 0;
            let (x, y) = sim.tower.rooms[6].center_world();
            let (_, _, w, h) = sim.boss_arena_rect();
            sim.player.x = x + w / 2 - sim.player.radius;
            sim.player.y = y + h / 2 - sim.player.radius;
            for kind in WAVES.iter().filter_map(|wave| wave.boss) {
                sim.enemies.clear();
                sim.spawn_enemy(kind, x, y, false);
                for phase in 0..3 {
                    sim.enemies[0].phase = phase;
                    sim.spell_cd[0] = Fixed::ZERO;
                    sim.hazards.clear();
                    sim.boss_spell(0);
                    for h in &sim.hazards {
                        let (col, row) = TowerState::world_to_tile(h.x, h.y);
                        assert_eq!(sim.tower.room_at(h.x, h.y), Some(6));
                        assert!(sim.tower.tile(col, row).walkable());
                        assert!(h.total > Fixed::ZERO);
                    }
                    let card = crate::data::boss_card(kind, phase).unwrap();
                    if matches!(card.mv, MoveKind::CodeRain | MoveKind::SweepLine(_)) {
                        assert!(sim.hazards.iter().any(|h| h.x < x - w / 4));
                        assert!(sim.hazards.iter().any(|h| h.x > x + w / 4));
                    }
                }
            }
        }
    }
}

fn pressure_target() -> Sim {
    let mut s = Sim::new(cfg(WeaponId::ShortArrow));
    s.wave = 10;
    let (x, y) = (s.player.x + Fixed::from_int(100), s.player.y);
    push_enemy(&mut s, EnemyId::Golem, x, y, Fixed::from_int(1000));
    s.boss_uid = Some(s.enemies[0].uid);
    s
}

#[test]
fn burst_capacity_is_per_boss_recovers_and_cannot_be_reset_by_a_volley() {
    use boss_ai::BossHit;
    let mut s = pressure_target();
    let mut volley = s.clone();
    let mut charged = s.clone();
    let hit = Fixed::from_int(500);
    let plain = s.apply_boss_damage_rules(0, hit, BossHit::Direct);
    let mut many = Fixed::ZERO;
    for _ in 0..10 {
        many += volley.apply_boss_damage_rules(0, hit / 10, BossHit::Direct);
    }
    assert!((many - plain).abs() < Fixed::ONE);
    assert!(plain < Fixed::from_int(100));
    let passed = charged.apply_boss_damage_rules(
        0,
        hit,
        BossHit::Weapon {
            weakpoint: false,
            relay: true,
        },
    );
    assert!(passed > plain + Fixed::from_int(40));
    assert!(charged.enemies[0].posture > s.enemies[0].posture);
    assert_eq!(s.enemies[0].dps_window, charged.enemies[0].dps_window);
    let over = s.apply_boss_damage_rules(0, hit / 10, BossHit::Direct);
    assert!(over > Fixed::ZERO && over < hit / 50);
    let (x, y) = (s.enemies[0].x, s.enemies[0].y);
    push_enemy(&mut s, EnemyId::Butcher, x, y, Fixed::from_int(1000));
    assert_eq!(
        s.apply_boss_damage_rules(1, hit / 10, BossHit::Direct),
        hit / 10
    );
    s.update_boss_arena(Fixed::ONE);
    assert_eq!(
        s.apply_boss_damage_rules(0, hit / 10, BossHit::Direct),
        hit / 10
    );
    let before = s.enemies[0].hp;
    s.counter_damage(0, hit / 5);
    assert_eq!(s.enemies[0].hp, before - hit / 5);
    s.counter_damage(0, hit);
    assert_eq!(s.enemies[0].phase, 1);
    let gate = s.enemies[0].hp;
    s.counter_damage(0, hit);
    assert_eq!(s.enemies[0].hp, gate);
}

#[test]
fn boss_cameras_protect_both_sides_without_spending_breaks_or_charges() {
    let mut s = pressure_target();
    s.enemies[0].burn = Fixed::from_int(4);
    s.enemies[0].burn_dps = Fixed::from_int(2000);
    s.enemies[0].dps_window = Fixed::from_int(50);
    s.weapons[0].cooldown = Fixed::ZERO;
    s.ring_hot_cache[0] = Fixed::ONE;
    s.cinematic = true;
    let hp = s.enemies[0].hp;
    for _ in 0..60 {
        s.step(
            FIXED_DT,
            MoveInput {
                x: Fixed::ZERO,
                y: Fixed::ZERO,
            },
        );
    }
    assert_eq!(s.enemies[0].hp, hp);
    assert_eq!(s.enemies[0].dps_window, Fixed::from_int(50));
    assert_eq!(s.weapons[0].cooldown, Fixed::ZERO);
    assert_eq!(s.ring_hot_cache[0], Fixed::ONE);
    s.trigger_boss_stagger(0, BOSS_STAGGER_DURATION);
    s.update_boss_arena(Fixed::ONE);
    assert_eq!(s.enemies[0].stagger_timer, BOSS_STAGGER_DURATION);
    s.cinematic = false;
    s.step(
        FIXED_DT,
        MoveInput {
            x: Fixed::ZERO,
            y: Fixed::ZERO,
        },
    );
    assert!(s.weapons[0].cooldown > Fixed::ZERO);
    assert!(s.enemies[0].stagger_timer < BOSS_STAGGER_DURATION);
}

#[test]
fn repeated_status_hits_and_damage_over_time_share_the_phase_boundary() {
    let mut s = pressure_target();
    s.enemies[0].burn_dps = Fixed::from_int(200_000);
    s.enemies[0].burn = Fixed::from_int(3);
    let gate = boss_phase_threshold_hp(BossRole::Standard, EnemyId::Golem, s.enemies[0].max_hp, 1)
        .expect("Golem P2 threshold");
    s.update_enemies(FIXED_DT);
    assert!(s.enemies[0].hp > gate);
    for _ in 0..10 {
        s.update_enemies(FIXED_DT);
    }
    assert_eq!(s.enemies[0].hp, gate);
    let breaks = s
        .drain_events()
        .filter(|e| matches!(e, SimEvent::BossPhase { .. }))
        .count();
    assert_eq!(breaks, 1);
    let mut s = pressure_target();
    for _ in 0..80 {
        s.damage_enemy(
            0,
            Fixed::ONE,
            false,
            None,
            Fixed::ZERO,
            Fixed::ONE,
            Fixed::ZERO,
            0,
            Fixed::ZERO,
            [s.player.x, s.player.y],
            false,
        );
    }
    assert_eq!(s.enemies[0].stagger_count, 0);
    assert!(s.enemies[0].posture > Fixed::ZERO);
}

#[test]
fn tower_economy_inflation_and_late_floor_scaling_stay_tight() {
    let mut s = Sim::new(cfg(WeaponId::ShortClub));
    s.enter_tower_floor(1, 0);
    assert_eq!(s.price_inflation_pct(), 100);
    let p1 = s.inflate_price(40);
    let r1 = s.reroll_cost();
    let uid1 = s.spawn_enemy(EnemyId::Tank, s.player.x, s.player.y, false);
    let hp1 = s.enemies.iter().find(|e| e.uid == uid1).unwrap().max_hp;
    let dmg1 = s.enemy_damage(s.enemies.iter().find(|e| e.uid == uid1).unwrap());

    s.enter_tower_floor(3, 0);
    assert!(s.price_inflation_pct() >= 150);
    assert!(s.inflate_price(40) > p1);
    assert!(s.reroll_cost() > r1);
    let uid3 = s.spawn_enemy(EnemyId::Tank, s.player.x, s.player.y, false);
    let hp3 = s.enemies.iter().find(|e| e.uid == uid3).unwrap().max_hp;
    let dmg3 = s.enemy_damage(s.enemies.iter().find(|e| e.uid == uid3).unwrap());
    assert!(
        hp3 > hp1 * Fixed::from_int(2),
        "3F Tank HP ({hp3}) should be >2x 1F ({hp1})"
    );
    assert!(dmg3 > dmg1, "3F damage ({dmg3}) should exceed 1F ({dmg1})");

    s.enter_tower_floor(5, 0);
    let uid5 = s.spawn_enemy(EnemyId::Tank, s.player.x, s.player.y, false);
    let hp5 = s.enemies.iter().find(|e| e.uid == uid5).unwrap().max_hp;
    assert!(
        hp5 > hp3 * Fixed::from_ratio(3, 2),
        "5F Tank HP ({hp5}) should keep climbing past 3F ({hp3})"
    );

    // Boss gear factor responds to tiers, passive item stacks, and unlocked sets in [0.95, 2.65].
    let base_gear = s.boss_gear_factor();
    assert!(base_gear >= Fixed::from_ratio(95, 100));
    for _ in 0..20 {
        s.grant_item(ItemId::LifeStone, 2);
    }
    s.transformations |= TransformTag::VoidKernel.bit() | TransformTag::CrunchOverdrive.bit();
    let stacked_gear = s.boss_gear_factor();
    assert!(stacked_gear > base_gear);
    assert!(stacked_gear <= Fixed::from_ratio(265, 100));
}

#[test]
fn danger_curve_scales_smoothly_from_d0_onboarding_to_d5_ceiling() {
    use super::stats::{
        boss_hp_for_danger, enemy_bullet_speed_for_danger, enemy_dmg_for_danger, mob_hp_for_danger,
        spawn_rate_for_danger, tower_room_clear_recovery,
    };

    assert!(mob_hp_for_danger(0) < Fixed::ONE);
    assert!(boss_hp_for_danger(0) < Fixed::ONE);
    assert!(enemy_dmg_for_danger(0) < Fixed::ONE);
    assert!(enemy_bullet_speed_for_danger(0) < Fixed::ONE);
    assert!(spawn_rate_for_danger(0) < Fixed::ONE);
    assert_eq!(mob_hp_for_danger(5), Fixed::from_ratio(9, 4));
    assert_eq!(enemy_dmg_for_danger(5), Fixed::from_int(2));

    for d in 0..5u8 {
        assert!(mob_hp_for_danger(d) < mob_hp_for_danger(d + 1));
        assert!(boss_hp_for_danger(d) < boss_hp_for_danger(d + 1));
        assert!(enemy_dmg_for_danger(d) < enemy_dmg_for_danger(d + 1));
        assert!(enemy_bullet_speed_for_danger(d) < enemy_bullet_speed_for_danger(d + 1));
        assert!(spawn_rate_for_danger(d) < spawn_rate_for_danger(d + 1));
    }

    assert!(tower_room_clear_recovery(0).0 > Fixed::ZERO);
    assert!(tower_room_clear_recovery(0).1 > Fixed::ZERO);
    assert!(tower_room_clear_recovery(1).0 > Fixed::ZERO);
    assert_eq!(tower_room_clear_recovery(2), (Fixed::ZERO, Fixed::ZERO));
    assert_eq!(tower_room_clear_recovery(5), (Fixed::ZERO, Fixed::ZERO));
}

#[test]
fn tower_floor_one_first_room_onboarding_is_fair_for_starter_kits() {
    // 1. D0 1F aligns with wave 1 (no Wave 4 premium) and softens starter room 1.
    let mut d0 = Sim::new_with_mode(cfg(WeaponId::ShortArrow), RunMode::Tower);
    assert_eq!(d0.tower.floor, 1);
    assert_eq!(d0.wave, 1);

    let uid = d0.spawn_enemy(EnemyId::Chaser, d0.player.x, d0.player.y, false);
    let chaser = *d0.enemies.iter().find(|e| e.uid == uid).unwrap();
    let chaser_dmg = d0.enemy_damage(&chaser);
    assert!(
        chaser.max_hp < Fixed::from_int(15),
        "D0 1F Chaser HP ({}) should die in <=3 ShortArrow hits",
        chaser.max_hp
    );
    assert!(
        chaser_dmg < Fixed::from_int(10),
        "D0 1F Chaser damage ({chaser_dmg}) should not two-shot fragile starters"
    );
    d0.enemies.clear();

    // Entering the very first combat room on D0 spawns 4 melee-friendly foes (no Shooters).
    let first_ri = d0
        .tower
        .rooms
        .iter()
        .position(|r| r.active && r.kind == RoomKind::CombatPantry)
        .unwrap();
    (d0.player.x, d0.player.y) = d0.tower.rooms[first_ri].center_world();
    d0.update_tower(Fixed::ZERO);
    assert_eq!(d0.enemies.len(), 4);
    assert!(
        d0.enemies.iter().all(|e| e.kind != EnemyId::Shooter),
        "D0 1F warm-up room must not spawn ranged Shooters"
    );

    // Clearing a non-boss room on D0 restores partial blue shield & red HP.
    d0.player.hp = Fixed::from_int(10);
    d0.player.shield = Fixed::ZERO;
    d0.tower.rooms[first_ri].combat_waves_left = 0;
    d0.enemies.clear();
    d0.update_tower(Fixed::ZERO);
    assert!(d0.tower.rooms[first_ri].cleared);
    assert_eq!(d0.player.hp, Fixed::from_int(14));
    assert!(d0.player.shield > Fixed::ZERO);

    // Second 1F room steps up cleanly from 4 -> 5 foes on D0.
    let second_ri = d0
        .tower
        .rooms
        .iter()
        .position(|r| r.active && r.kind == RoomKind::CombatCubicles)
        .unwrap();
    (d0.player.x, d0.player.y) = d0.tower.rooms[second_ri].center_world();
    d0.update_tower(Fixed::ZERO);
    assert_eq!(d0.enemies.len(), 5);

    // 2. D2 preserves full standard density (6 warm-up -> 7 normal) and 0 free room-clear heal.
    let mut c2 = cfg(WeaponId::ShortArrow);
    c2.danger = 2;
    let mut d2 = Sim::new_with_mode(c2, RunMode::Tower);
    let r1 = d2
        .tower
        .rooms
        .iter()
        .position(|r| r.active && r.kind == RoomKind::CombatPantry)
        .unwrap();
    (d2.player.x, d2.player.y) = d2.tower.rooms[r1].center_world();
    d2.update_tower(Fixed::ZERO);
    assert_eq!(d2.enemies.len(), 6);
    d2.player.hp = Fixed::from_int(10);
    d2.player.shield = Fixed::ZERO;
    d2.tower.rooms[r1].combat_waves_left = 0;
    d2.enemies.clear();
    d2.update_tower(Fixed::ZERO);
    assert_eq!(d2.player.hp, Fixed::from_int(10));
    assert_eq!(d2.player.shield, Fixed::ZERO);

    let r2 = d2
        .tower
        .rooms
        .iter()
        .position(|r| r.active && r.kind == RoomKind::CombatCubicles)
        .unwrap();
    (d2.player.x, d2.player.y) = d2.tower.rooms[r2].center_world();
    d2.update_tower(Fixed::ZERO);
    assert_eq!(d2.enemies.len(), 7);
}
