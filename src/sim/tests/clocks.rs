use super::*;
use crate::data::{ClockPattern, EnemyBehavior};

const CLOCKS: [EnemyId; 2] = [EnemyId::CrossClock, EnemyId::SkewClock];

fn resume(sim: &Sim) -> Sim {
    let mut checkpoint = Vec::new();
    assert!(sim.save_checkpoint(&mut checkpoint));
    Sim::load_checkpoint(&checkpoint).unwrap()
}

#[test]
fn volleys_stay_on_beat_and_on_world_axes_when_the_hero_moves_or_the_camera_turns() {
    let f = Fixed::from_int;
    for (kind, first, period) in [(CLOCKS[0], 1250, 2400), (CLOCKS[1], 1650, 1800)] {
        let EnemyBehavior::Clock(pattern) = kind.def().behavior else {
            unreachable!()
        };
        for hz in [30, 60, 120] {
            let mut s = Sim::new(cfg(WeaponId::Missile));
            s.spawn_enemy(kind, f(800), f(500), hz == 60);
            let mut shot = 0;
            let mut first_warning = None;
            let mut previous = Fixed::ZERO;
            for frame in 1..=hz * 20 {
                let t = Fixed::from_ratio(frame, hz);
                s.player.x = if frame % 2 == 0 { f(1550) } else { f(355) };
                s.player.y = if frame % 3 == 0 { f(950) } else { f(86) };
                s.cam_yaw_rad = t;
                s.in_third_person = frame % 2 == 1;
                s.update_enemies(t - previous);
                previous = t;
                let e = s.enemies[0];
                assert_eq!((e.x, e.y, e.facing), (f(800), f(500), Fixed::ZERO));
                if e.attack_cd <= ClockPattern::WARNING {
                    first_warning.get_or_insert(t);
                }
                if s.projectiles.is_empty() {
                    continue;
                }
                let expected = Fixed::from_ratio(first + shot * period, 1000);
                assert!(
                    (expected - t).abs() <= Fixed::from_ratio(1, hz) + Fixed::from_bits(12),
                    "{kind:?} at {hz} Hz volley {shot} fired at {t:?}"
                );
                assert!(t - first_warning.take().unwrap() >= Fixed::from_ratio(7, 10));
                assert_eq!(s.projectiles.len(), 4);
                for (p, [dx, dy]) in s.projectiles.iter().zip(pattern.directions()) {
                    assert_eq!([p.vx, p.vy], [dx * pattern.speed(), dy * pattern.speed()]);
                    assert!(!p.from_player && p.damage > Fixed::ZERO);
                    if kind == CLOCKS[0] {
                        assert_ne!(p.vx.is_zero(), p.vy.is_zero());
                    } else {
                        assert!(p.vx.abs() == p.vy.abs() && !p.vx.is_zero());
                    }
                }
                s.projectiles.clear();
                shot += 1;
            }
            assert_eq!(shot, 1 + (20000 - first) / period);
        }
    }
}

#[test]
fn autoplay_steps_off_the_visible_lane_but_respects_cover_and_warning_time() {
    let f = Fixed::from_int;
    for (kind, dz) in [(CLOCKS[0], 0), (CLOCKS[1], 160)] {
        let mut s = Sim::new(cfg(WeaponId::Missile));
        s.player.x = f(840);
        s.player.y = f(520 + dz);
        s.player.invuln = Fixed::ZERO;
        s.spawn_enemy(kind, f(680), f(520), false);
        let straight = bot_move(&s);
        assert_eq!(straight.y * 160, straight.x * dz);
        s.enemies[0].attack_cd = ClockPattern::WARNING;
        let step = bot_move(&s);
        assert_ne!(step.y * 160, step.x * dz);
        s.player.invuln = f(3);
        assert_eq!(bot_move(&s), straight);
        s.player.invuln = Fixed::ZERO;
        s.tower.active = true;
        s.tower
            .set_tile(9, 6 + dz as usize / 160, TileKind::WallSolid);
        assert_eq!(bot_move(&s), straight);
        s.tower
            .set_tile(9, 6 + dz as usize / 160, TileKind::DoorOpen);
        assert_eq!(bot_move(&s), step);
        s.enemies[0].attack_cd = Fixed::ZERO;
        assert_eq!(bot_move(&s), straight);
    }
}

#[test]
fn a_resumed_warning_and_a_full_pool_cannot_fire_twice_or_leak_a_partial_volley() {
    let f = Fixed::from_int;
    let mut s = Sim::new(cfg(WeaponId::Missile));
    s.spawn_enemy(CLOCKS[1], f(460), f(300), true);
    for _ in 0..80 {
        s.update_enemies(FIXED_DT);
    }
    let cd = s.enemies[0].attack_cd;
    assert!(cd > Fixed::ZERO && cd < ClockPattern::WARNING);
    s.cinematic = true;
    s.update_enemies(FIXED_DT);
    assert_eq!(s.enemies[0].attack_cd, cd);
    s.cinematic = false;
    let mut restored = resume(&s);
    assert_eq!(restored.enemies, s.enemies);
    for _ in 0..36 {
        s.update_enemies(FIXED_DT);
        restored.update_enemies(FIXED_DT);
    }
    assert_eq!(restored.projectiles, s.projectiles);
    assert_eq!(restored.projectiles.len(), 4);
    let exemplar = s.projectiles[0];
    s.projectiles.resize(MAX_PROJECTILES - 3, exemplar);
    s.enemies[0].attack_cd = FIXED_DT;
    s.update_enemies(FIXED_DT);
    assert_eq!(s.projectiles.len(), MAX_PROJECTILES - 3);
    s.projectiles.clear();
    s.update_enemies(FIXED_DT);
    assert!(s.projectiles.is_empty());
    s.enemies[0].hp = Fixed::ZERO;
    s.enemies[0].attack_cd = Fixed::ZERO;
    s.update_enemies(FIXED_DT);
    assert!(s.projectiles.is_empty());
}

#[test]
fn a_warning_and_its_shot_stop_at_the_same_wall_even_on_a_diagonal_step() {
    let f = Fixed::from_int;
    let mut s = Sim::new(cfg(WeaponId::Missile));
    s.spawn_enemy(CLOCKS[1], f(150), f(149), false);
    s.tower.active = true;
    let pattern = ClockPattern::Skew;
    let dir = pattern.directions()[0];
    for tile in [
        TileKind::WallGlass,
        TileKind::WallCracked,
        TileKind::WallSolid,
        TileKind::DoorLaser,
    ] {
        s.tower.set_tile(2, 1, tile);
        let reach = s.clock_reach(&s.enemies[0], dir, pattern);
        assert!(reach >= f(13) && reach <= f(15));
        s.push_enemy_projectile(f(150), f(149), [f(190); 2], Fixed::ONE, ProjStyle::Kunai);
        s.update_projectiles(Fixed::from_ratio(1, 10), AimInput::Free);
        assert!(s.projectiles.is_empty());
    }
    s.tower.set_tile(2, 1, TileKind::DoorOpen);
    assert!(s.clock_reach(&s.enemies[0], dir, pattern) > f(300));
    s.push_enemy_projectile(f(150), f(149), [f(190); 2], Fixed::ONE, ProjStyle::Kunai);
    s.update_projectiles(Fixed::from_ratio(1, 10), AimInput::Free);
    assert_eq!(s.projectiles.len(), 1);
}

#[test]
fn classic_introductions_use_the_normal_budget_and_reserve_pending_lanes() {
    for (wave, kind) in [(6, CLOCKS[0]), (8, CLOCKS[1])] {
        let mut s = Sim::new(cfg(WeaponId::Missile));
        s.wave = wave - 1;
        s.phase = Phase::Shop;
        assert!(s.next_wave());
        assert_eq!(s.next_spawn, Some(kind));
        let mut s = resume(&s);
        s.update_spawner(FIXED_DT);
        assert!(s.hazards.is_empty());
        s.spawn_accum = Fixed::from_int(100);
        s.update_spawner(FIXED_DT);
        let h = s.hazards[0];
        assert!(matches!(h.kind, HazardKind::Spawn(k,_) if k==kind));
        assert!(dist(h.x, h.y, s.player.x, s.player.y) > Fixed::from_int(280));
        assert_eq!(
            s.hazards
                .iter()
                .filter(|h| matches!(h.kind,HazardKind::Spawn(k,_) if CLOCKS.contains(&k)))
                .count(),
            1
        );
    }
    for (i, w) in WAVES.iter().enumerate() {
        if i < 5 || w.boss.is_some() {
            assert!(!w.pool.iter().any(|(k, _)| CLOCKS.contains(k)));
        }
    }
}

#[test]
fn a_stationary_spawn_moves_off_a_blocking_prop_before_the_telegraph() {
    let first = |blocked: Option<(Fixed, Fixed)>| {
        let mut s = Sim::new(cfg(WeaponId::Missile));
        s.wave = 6;
        s.next_spawn = Some(CLOCKS[0]);
        s.world_props.clear();
        if let Some((x, y)) = blocked {
            assert!(s.spawn_prop(PropKind::StonePillar, x, y, 0));
        }
        s.spawn_accum = Fixed::from_int(3);
        s.update_spawner(FIXED_DT);
        let h = s.hazards[0];
        let HazardKind::Spawn(EnemyId::CrossClock, elite) = h.kind else {
            panic!("missing first clock");
        };
        s.update_hazards(h.total + FIXED_DT);
        let e = s.enemies[0];
        assert_eq!((h.x, h.y, h.radius, elite), (e.x, e.y, e.radius, e.elite));
        (e.x, e.y, e.radius)
    };
    let (x, y, _) = first(None);
    let (sx, sy, radius) = first(Some((x, y)));
    assert!(dist(sx, sy, x, y) >= Fixed::from_int(30) + radius);
}

#[test]
fn boxed_in_clocks_find_a_second_arc_or_refund_the_slot_for_a_shooter() {
    let f = Fixed::from_int;
    for sealed in [false, true] {
        let mut s = Sim::new(cfg(WeaponId::Missile));
        s.player.x = f(20);
        s.player.y = f(20);
        s.wave = 6;
        s.next_spawn = Some(EnemyId::CrossClock);
        s.world_props.clear();
        // Only two octants face into the room. Block both, then block
        // the more distant fallback positions too.
        for (x, y) in [(308, 110), (308, 170), (388, 100), (372, 196)] {
            if !sealed && x > 308 {
                continue;
            }
            assert!(s.spawn_prop(PropKind::StonePillar, f(x), f(y), 0));
            assert!(s.spawn_prop(PropKind::StonePillar, f(y), f(x), 0));
        }
        let budget = spawner::spawn_cost(EnemyId::CrossClock);
        s.spawn_accum = budget;
        s.update_spawner(Fixed::ZERO);
        assert_eq!(s.hazards.len(), 1);
        let h = s.hazards[0];
        let HazardKind::Spawn(kind, _) = h.kind else {
            unreachable!()
        };
        if sealed {
            assert_eq!(kind, EnemyId::Shooter);
        } else {
            assert_eq!(kind, EnemyId::CrossClock);
            assert!(dist(h.x, h.y, s.player.x, s.player.y) >= f(350));
        }
        assert_eq!(s.spawn_accum, budget - spawner::spawn_cost(kind));
    }
}

#[test]
fn tower_replaces_slots_without_stacking_sentries_or_disturbing_elites() {
    for floor in 1..=7 {
        let mut s = Sim::new_with_mode(cfg(WeaponId::Missile), RunMode::Tower);
        s.enter_tower_floor(floor, 0);
        let room = *s
            .tower
            .rooms
            .iter()
            .find(|r| r.active && r.kind == RoomKind::CombatCubicles)
            .unwrap();
        (s.player.x, s.player.y) = room.center_world();
        s.update_tower(Fixed::ZERO);
        let count = if floor == 1 {
            4
        } else {
            (6 + 3 * floor as usize) - 1
        };
        assert_eq!(s.enemies.len(), count);
        assert_eq!(
            s.enemies.iter().filter(|e| e.elite).count(),
            usize::from((floor - 1).min(2))
        );
        let sentries: Vec<_> = s
            .enemies
            .iter()
            .filter(|e| CLOCKS.contains(&e.kind))
            .copied()
            .collect();
        assert_eq!(
            sentries.len(),
            match floor {
                1 => 0,
                2 | 3 => 1,
                _ => 2,
            },
            "{floor}F"
        );
        for e in &sentries {
            assert!(dist(e.x, e.y, s.player.x, s.player.y) >= Fixed::from_int(160));
            assert!(
                s.world_props
                    .props
                    .iter()
                    .all(|p| !p.blocks_actor() || dist(e.x, e.y, p.x, p.y) >= e.radius + p.radius)
            );
            assert_eq!(s.tower.room_at(e.x, e.y), Some(usize::from(room.id)));
        }
        s.enemies.retain(|e| CLOCKS.contains(&e.kind));
        s.spawn_tower_room_wave(usize::from(room.id));
        for kind in CLOCKS {
            assert!(s.enemies.iter().filter(|e| e.kind == kind).count() <= 1);
        }
    }
}
