use super::super::terrain::tile_center;
use super::*;
use crate::data::{ClockPattern, TransformTag};

const F: fn(i32) -> Fixed = Fixed::from_int;
const STEP: Fixed = Fixed::from_ratio(1, 60);

fn arena() -> Sim {
    let mut s = Sim::new_with_mode(cfg(WeaponId::Missile), RunMode::Tower);
    s.tower = TowerState {
        active: true,
        floor: 1,
        room_count: 1,
        secret_host_room: 0,
        ..Default::default()
    };
    s.tower.rooms[0] = RoomDef {
        active: true,
        x0: 1,
        y0: 1,
        w: 11,
        h: 9,
        cleared: true,
        ..Default::default()
    };
    for y in 1..10 {
        for x in 1..12 {
            s.tower.set_tile(x, y, TileKind::Floor);
        }
    }
    (s.player.x, s.player.y) = (F(280), F(440));
    s.world_props.clear();
    s.drain_events().for_each(drop);
    s
}
fn move_to_x(s: &mut Sim, x: i32, voluntary: bool) {
    let (px, py) = (s.player.x, s.player.y);
    s.player.x = F(x);
    s.move_player_on_floor(px, py, voluntary);
}

#[test]
fn breach_pierce_squeeze_and_corner_grazes_obey_the_same_cover() {
    for tk in [
        TileKind::Pillar,
        TileKind::Bulkhead,
        TileKind::ArmoredGlass,
        TileKind::Plinth,
        TileKind::Gap,
    ] {
        let mut s = arena();
        s.tower.set_tile(5, 5, tk);
        let (x, y) = (s.player.x, s.player.y);
        let to = F(625);
        let clear = matches!(tk, TileKind::Plinth | TileKind::Gap);
        push_enemy(&mut s, EnemyId::Chaser, to, y, F(10));
        assert_eq!(s.nearest_enemy(x, y, F(800)).is_some(), clear);
        assert_eq!(s.tower.shot_path_clear(x, y, to, y), clear);
        assert_eq!(s.tower.shot_path_clear(to, y, x, y), clear);
        assert_eq!(
            s.tower.shot_path_clear(F(360), F(440), F(440), F(360)),
            clear
        );
        assert_eq!(
            s.tower.shot_path_clear(F(440), F(360), F(360), F(440)),
            clear
        );
        let clock = s.clock_reach(
            &s.enemies[0],
            [-Fixed::ONE, Fixed::ZERO],
            ClockPattern::Cross,
        );
        if clear {
            assert_eq!(clock, to);
        } else {
            assert!((clock - F(145)).abs() <= Fixed::ONE);
        }
        let beam = s.laser_occluded_length(x, y, Fixed::ZERO, F(480));
        if clear {
            assert_eq!(beam, F(480));
        } else {
            assert!((beam - F(120)).abs() <= Fixed::ONE);
        }
        assert!(!s.damage_tower_wall(F(440), y, F(4), F(999), true));
        s.transformations = TransformTag::HardwareOps.bit();
        s.dash.timer = Fixed::ONE;
        s.active.root_mode_timer = Fixed::ONE;
        move_to_x(&mut s, 687, true);
        assert_eq!(s.player.x, F(400) - s.player.radius, "{tk:?}");
        assert_eq!(s.tower.tile(5, 5), tk);
        assert_eq!(
            s.slide_enemy((to, y), (x, y), F(11), Mobility::Ground).0,
            F(491)
        );
        s.tainted = true;
        move_to_x(&mut s, 687, true);
        assert_eq!(
            s.player.x,
            if clear {
                F(687)
            } else {
                F(400) - s.player.radius
            },
            "{tk:?}"
        );
    }
    let mut s = arena();
    s.tower.set_tile(5, 5, TileKind::WallGlass);
    s.transformations = TransformTag::HardwareOps.bit();
    move_to_x(&mut s, 645, true);
    assert_eq!(s.player.x, F(645));
    assert_eq!(s.tower.tile(5, 5), TileKind::Floor);
}

#[test]
fn floating_items_hover_clear_of_hazards_but_only_flight_crosses_a_shaft() {
    for id in [
        ItemId::Slacking,
        ItemId::LieFlat,
        ItemId::MentalResign,
        ItemId::MonkTea,
        ItemId::HealingTouch,
    ] {
        let mut s = arena();
        assert!(s.grant_item(id, 1));
        assert_eq!(s.mobility(), Mobility::Hover, "{id:?}");
        s.tower.set_tile(5, 5, TileKind::Plinth);
        s.tower.set_tile(7, 5, TileKind::Gap);
        move_to_x(&mut s, 740, true);
        assert_eq!(s.player.x, F(560) - s.player.radius);
        s.spawn_surface(SurfaceKind::Cryo, s.player.x, s.player.y, F(32));
        s.update_world_props(STEP);
        assert!(!s.world_props.player_cryo_skate);
        s.items.clear();
        s.recompute_stats();
        s.update_world_props(STEP);
        assert_eq!(s.mobility(), Mobility::Ground);
        assert!(s.world_props.player_cryo_skate);
    }
    for (tag, m) in [
        (TransformTag::MemeCat, Mobility::Flight),
        (TransformTag::AiCode, Mobility::Hover),
        (TransformTag::SlackHeal, Mobility::Hover),
    ] {
        let mut s = arena();
        s.transformations = tag.bit();
        assert_eq!(s.mobility(), m);
    }
}

#[test]
fn a_shared_lift_charge_survives_a_checkpoint_warns_once_and_lands_on_solid_ground() {
    let mut s = arena();
    s.tower.set_tile(5, 5, TileKind::Gap);
    s.tower.set_tile(6, 5, TileKind::Pillar);
    s.grant_item(ItemId::SkyCity, 2);
    assert!(s.flight_ready());
    s.weapons[0].def = WeaponId::LevitationStone;
    s.compile_ring();
    move_to_x(&mut s, 450, false);
    assert!(s.flight_ready(), "a shove must not spend a charge");
    assert_eq!(s.player.x, F(400) - s.player.radius);
    move_to_x(&mut s, 440, true);
    assert_eq!(s.player.x, F(440));
    assert_eq!(s.flight_left(), FLIGHT_DURATION);
    assert_eq!(
        s.drain_events()
            .filter(|e| matches!(e, SimEvent::FlightStarted))
            .count(),
        1
    );
    s.tick_flight(F(3));
    s.cinematic = true;
    s.tick_flight(F(2));
    s.cinematic = false;
    assert_eq!(s.flight_left(), F(2));
    let mut checkpoint = Vec::new();
    assert!(s.save_checkpoint(&mut checkpoint));
    let mut s = Sim::load_checkpoint(&checkpoint).unwrap();
    assert_eq!(s.flight_left(), F(2));
    assert_eq!(s.mobility(), Mobility::Flight);
    for _ in 0..140 {
        let last = (s.player.x, s.player.y);
        s.tick_flight(STEP);
        assert!(
            dist(last.0, last.1, s.player.x, s.player.y) < F(6),
            "abrupt landing"
        );
    }
    assert_eq!(
        s.drain_events()
            .filter(|e| matches!(e, SimEvent::LandingSoon))
            .count(),
        1
    );
    assert_eq!(s.mobility(), Mobility::Ground);
    assert!(
        s.tower
            .fits(s.player.x, s.player.y, s.player.radius, Mobility::Ground)
    );
    assert!(s.player.x < F(480));
    assert!(s.player.invuln > Fixed::ZERO);
    assert!(!s.flight_ready());
    s.items.clear();
    s.recompute_stats();
    assert!(!s.flight_ready());
    s.meme_on_wave_start();
    assert!(
        s.flight_ready(),
        "the stone alone can power the next encounter"
    );
}

#[test]
fn pursuit_flanks_from_both_ends_and_ghosts_only_ignore_the_gap() {
    for kind in [EnemyId::Chaser, EnemyId::Swarm, EnemyId::Wraith] {
        for obstacle in [TileKind::Gap, TileKind::Pillar] {
            let mut sides = [0; 2];
            for (n, side) in sides.iter_mut().enumerate() {
                let mut s = arena();
                for y in 4..=6 {
                    s.tower.set_tile(5, y, obstacle);
                }
                s.next_uid = 10 + n as u32;
                s.player.x = F(680);
                push_enemy(&mut s, kind, F(280), F(440), F(100));
                let mut near = false;
                for _ in 0..1200 {
                    s.update_enemies(STEP);
                    let e = s.enemies[0];
                    assert!(
                        s.tower.fits(e.x, e.y, e.radius, e.mobility()),
                        "{kind:?} leaked through {obstacle:?}"
                    );
                    if (F(400)..F(480)).contains(&e.x) {
                        if e.y < F(320) {
                            *side = -1;
                        }
                        if e.y > F(560) {
                            *side = 1;
                        }
                    }
                    if dist(e.x, e.y, s.player.x, s.player.y) < F(70) {
                        near = true;
                        break;
                    }
                }
                assert!(
                    near,
                    "{kind:?} stuck against {obstacle:?} at {:?}, {:?}",
                    s.enemies[0].x, s.enemies[0].y
                );
            }
            if kind.flies() && obstacle == TileKind::Gap {
                assert_eq!(sides, [0; 2]);
            } else {
                assert_eq!(
                    sides[0] * sides[1],
                    -1,
                    "{kind:?} at {obstacle:?} {sides:?}"
                );
            }
        }
    }
}

#[test]
fn every_layout_keeps_walking_routes_to_both_ends_all_objectives_and_the_lift() {
    use std::collections::VecDeque;
    for floor in 1..=7 {
        for lap in [0, 2] {
            for layout in 0..tower::TOWER_LAYOUT_COUNT as u8 {
                for mirror in [false, true] {
                    let t = TowerState::generate_with_layout(floor, lap, layout, mirror);
                    for room in &t.rooms[..t.room_count as usize] {
                        let where_ = (floor, lap, layout, mirror, room.kind, room.id);
                        let (x, y) = room.center_world();
                        assert!(
                            t.fits(x, y, F(14), Mobility::Ground),
                            "centre blocked {where_:?}"
                        );
                        let start = TowerState::world_to_tile(x, y);
                        let mut seen = [false; TOWER_CELLS];
                        let mut queue = VecDeque::from([start]);
                        while let Some((c, r)) = queue.pop_front() {
                            if !room.contains_tile(c, r)
                                || !t.tile(c, r).walkable()
                                || seen[r * TOWER_COLS + c]
                            {
                                continue;
                            }
                            seen[r * TOWER_COLS + c] = true;
                            queue.extend([
                                (c.wrapping_sub(1), r),
                                (c + 1, r),
                                (c, r.wrapping_sub(1)),
                                (c, r + 1),
                            ]);
                        }
                        for r in room.y0..room.y0 + room.h {
                            for c in room.x0..room.x0 + room.w {
                                let (c, r) = (c as usize, r as usize);
                                if t.tile(c, r).walkable() {
                                    assert!(
                                        seen[r * TOWER_COLS + c],
                                        "island at {c},{r} in {where_:?}"
                                    );
                                }
                                if t.tile(c, r).is_structure() {
                                    assert!(
                                        t.fits(
                                            tile_center(c),
                                            tile_center(r),
                                            F(14),
                                            Mobility::Flight
                                        ) == matches!(
                                            t.tile(c, r),
                                            TileKind::Gap | TileKind::Plinth
                                        )
                                    );
                                }
                            }
                        }
                    }
                    assert!(t.fits(t.elevator_x, t.elevator_y, F(14), Mobility::Ground));
                }
            }
        }
    }
}

#[test]
fn fast_projectiles_stop_on_the_near_face_even_with_pierce_or_a_blast() {
    for from_player in [false, true] {
        for tk in [
            TileKind::Pillar,
            TileKind::ArmoredGlass,
            TileKind::Bulkhead,
            TileKind::Gap,
            TileKind::Plinth,
        ] {
            let mut s = arena();
            let (x, y) = (F(385), F(440));
            s.tower.set_tile(5, 5, tk);
            if tk.blocks_shot() {
                s.tower.set_tile(6, 5, TileKind::WallCracked);
                assert!(s.nearest_tower_auto_target(F(280)).is_none());
                s.spawn_prop(PropKind::CoffeeMachine, F(515), F(510), 0);
                push_enemy(&mut s, EnemyId::Chaser, F(510), F(502), F(80));
            }
            s.push_enemy_projectile(x, y, [F(1250), Fixed::ZERO], F(50), ProjStyle::Kunai);
            s.projectiles[0].from_player = from_player;
            s.projectiles[0].pierce_left = 10;
            s.projectiles[0].explosion = F(168);
            s.update_projectiles(Fixed::from_ratio(1, 10), AimInput::Free);
            if tk.blocks_shot() {
                assert!(s.projectiles.is_empty());
                assert_eq!(s.tower.tile(5, 5), tk);
                assert_eq!(s.tower.tile(6, 5), TileKind::WallCracked);
                assert_eq!(s.tower.tile_hp[5 * TOWER_COLS + 6], 120);
                assert_eq!(s.world_props.props[0].hp, F(35));
                assert_eq!(s.enemies[0].hp, F(80));
                let impact = s.drain_events().find_map(|e| match e {
                    SimEvent::Explosion { x, y, .. } => Some((x, y)),
                    _ => None,
                });
                assert_eq!(
                    impact,
                    from_player.then_some((F(400) - Fixed::from_bits(1), y))
                );
            } else {
                assert_eq!(s.projectiles.len(), 1);
                assert!(s.projectiles[0].x > F(480));
            }
        }
    }
}

#[test]
fn pickups_interactions_and_landings_choose_a_reachable_bank() {
    let mut s = arena();
    let (x, y) = (F(440), F(440));
    s.tower.set_tile(5, 5, TileKind::Gap);
    s.tower.set_tile(6, 5, TileKind::Pillar);
    s.spawn_pickup(PickupKind::Material, x, y, 1);
    s.spawn_pedestal(
        OfferKind::Item(ItemId::Slacking, 1),
        x,
        y,
        2,
        0,
        false,
        false,
    );
    s.spawn_surface(SurfaceKind::BurningOil, F(384), y, F(46));
    s.spawn_boss_node(BossNode {
        active: true,
        kind: BossNodeKind::DbShard,
        x,
        y,
        radius: F(24),
        ..Default::default()
    });
    let (p, ped, n) = (
        s.pickups[0],
        s.world_props.pedestals[0],
        s.boss_arena.nodes[0],
    );
    for (px, py, r) in [(p.x, p.y, F(6)), (ped.x, ped.y, F(20)), (n.x, n.y, F(24))] {
        assert!(s.tower.fits(px, py, r, Mobility::Ground));
        assert!(dist(x, y, px, py) < F(80));
    }
    s.grant_item(ItemId::SkyCity, 1);
    move_to_x(&mut s, 440, true);
    s.tick_flight(FLIGHT_DURATION);
    let hero = &s.player;
    assert!(s.tower.fits(hero.x, hero.y, hero.radius, Mobility::Ground));
    assert!(
        s.tower
            .clear_motion((x, y), (hero.x, hero.y), hero.radius, Mobility::Flight)
    );
    assert!(dist(F(384), y, hero.x, hero.y) > F(46));
}

#[test]
fn lift_access_is_sold_on_the_two_shaft_floors_and_the_core_is_always_on_land() {
    let mut kinds = [false; 2];
    for seed in 0..12 {
        let mut config = cfg(WeaponId::Missile);
        config.seed = seed;
        let mut s = Sim::new_with_mode(config, RunMode::Tower);
        for floor in [2, 6] {
            s.enter_tower_floor(floor, 0);
            let mut offers = 0;
            let mut flight = false;
            for p in &s.world_props.pedestals {
                if !p.active || p.room_id != 0 {
                    continue;
                }
                offers += 1;
                assert!(p.price > 0);
                let i = match p.kind {
                    OfferKind::Weapon(WeaponId::LevitationStone, _) => 0,
                    OfferKind::Item(ItemId::SkyCity, _) => 1,
                    _ => continue,
                };
                kinds[i] = true;
                flight = true;
            }
            assert_eq!(offers, 2);
            assert!(flight);
            for r in &s.tower.rooms[..usize::from(s.tower.room_count)] {
                let mut switches = 0;
                for p in s
                    .world_props
                    .props
                    .iter()
                    .filter(|p| p.active && p.room_id == r.id)
                {
                    assert!(
                        s.tower.fits(p.x, p.y, p.radius, Mobility::Ground),
                        "{floor}/{seed} {r:?} {:?}",
                        p.kind
                    );
                    if s.is_switch(p) {
                        switches += 1;
                    }
                }
                if r.kind == RoomKind::ServerRack {
                    assert_eq!(switches, 1);
                }
            }
        }
    }
    assert_eq!(kinds, [true; 2]);
}

#[test]
fn classic_reserves_an_open_tutorial_and_boss_fights_and_never_starts_in_a_gap() {
    let mut s = Sim::new(cfg(WeaponId::Missile));
    for wave in 1..=WAVE_COUNT {
        s.wave = wave;
        let is_boss = s.wave_def().boss.is_some();
        for route in [
            RouteForkKind::StandardSprint,
            RouteForkKind::ServerAnomaly,
            RouteForkKind::PantryIncident,
            RouteForkKind::DoubleTrouble,
        ] {
            s.layout_classic_floor(route);
            assert!(!s.tower.active);
            let expected = !is_boss && route != RouteForkKind::DoubleTrouble;
            assert_eq!(s.tower.has_floor(), expected, "wave={wave} route={route:?}");
            if !expected {
                continue;
            }
            assert!(
                s.tower
                    .fits(s.player.x, s.player.y, s.player.radius, Mobility::Ground)
            );
            assert!(
                s.tower.tiles.iter().any(|&v| {
                    let tk = TileKind::from_u8(v);
                    tk.is_structure() || tk == TileKind::WallGlass
                }),
                "wave={wave} route={route:?} must place architectural glass/gap tiles"
            );
        }
    }
    s.wave = 6;
    s.layout_classic_floor(RouteForkKind::ServerAnomaly);
    (s.player.x, s.player.y) = (F(140), F(280));
    let uid = s.spawn_debt_collector();
    let e = s.enemies.iter().find(|e| e.uid == uid).unwrap();
    assert!(s.tower.fits(e.x, e.y, e.radius, e.mobility()));
    assert!(dist(e.x, e.y, s.player.x, s.player.y) >= F(112));
}

#[test]
fn a_point_blank_shot_preserves_the_muzzle_side_and_reports_the_right_material() {
    for (kind, glass) in [
        (TileKind::ArmoredGlass, true),
        (TileKind::Pillar, false),
        (TileKind::Bulkhead, false),
    ] {
        for (side, edge) in [(1, 400), (-1, 480)] {
            let mut s = arena();
            s.tower.set_tile(5, 5, kind);
            s.player.x = F(edge) - s.player.radius * side;
            s.active.aim_mode = AimMode::Manual;
            s.weapons[0].cooldown = Fixed::ZERO;
            let input = AimInput::Direction(MoveInput {
                x: F(side),
                y: Fixed::ZERO,
            });
            s.update_weapons(STEP, input);
            let p = s.projectiles[0];
            assert!(s.tower.shot_path_clear(s.player.x, s.player.y, p.x, p.y));
            s.update_projectiles(STEP, input);
            assert!(s.projectiles.is_empty());
            let hits = s
                .drain_events()
                .filter(|e| {
                    matches!(e,
                        SimEvent::CoverImpact{x,y,glass:material} if *material==glass
                        && (*x-F(edge)).abs() <=Fixed::ONE && (*y-F(440)).abs()<= Fixed::ONE
                    )
                })
                .count();
            assert_eq!(hits, 1, "{kind:?}, side {side}");
        }
    }
}

#[test]
fn a_hovering_hero_lands_back_at_hover_height_at_any_tick_rate() {
    for hz in [30, 60, 120] {
        let mut s = arena();
        s.tower.set_tile(5, 5, TileKind::Gap);
        s.tower.set_tile(6, 5, TileKind::Plinth);
        s.grant_item(ItemId::Slacking, 1);
        s.grant_item(ItemId::SkyCity, 1);
        move_to_x(&mut s, 440, true);
        assert_eq!(s.mobility(), Mobility::Flight);
        move_to_x(&mut s, 520, true);
        let mut warnings = 0;
        for i in 1..=5 * hz {
            let now = Fixed::from_ratio(i, hz);
            s.tick_flight(now - Fixed::from_ratio(i - 1, hz));
            assert_eq!(s.flight_left(), FLIGHT_DURATION - now);
            for evt in s.drain_events() {
                if evt == SimEvent::LandingSoon {
                    assert_eq!(now, FLIGHT_DURATION - LANDING_WARNING);
                    warnings += 1;
                }
            }
        }
        assert_eq!(s.mobility(), Mobility::Hover);
        assert_eq!(s.player.x, F(520));
        assert_eq!(warnings, 1);
        assert!(!s.flight_ready());
    }
}

#[test]
fn lift_only_evades_floor_effects_while_skyfalls_palms_and_projectiles_still_hit() {
    for motion in [Mobility::Ground, Mobility::Hover, Mobility::Flight] {
        for attack in 0..4 {
            let mut s = arena();
            match motion {
                Mobility::Hover => {
                    s.grant_item(ItemId::Slacking, 1);
                }
                Mobility::Flight => {
                    s.transformations = TransformTag::MemeCat.bit();
                }
                Mobility::Ground => {}
            }
            assert_eq!(s.mobility(), motion);
            let (x, y) = (s.player.x, s.player.y);
            s.player.invuln = Fixed::ZERO;
            s.player.shield = Fixed::ZERO;
            let initial = s.player.hp;
            if attack == 3 {
                s.push_enemy_projectile(x - F(9), y, [F(60), Fixed::ZERO], F(5), ProjStyle::Kunai);
                s.update_projectiles(STEP, AimInput::Free);
            } else {
                s.hazards.push(Hazard {
                    x,
                    y,
                    radius: F(40),
                    delay: STEP,
                    total: STEP,
                    damage: F(5),
                    kind: HazardKind::Slam,
                    sky: (attack == 1).then_some(crate::data::SkyKind::Pager),
                    palm: attack == 2,
                    prop_ambush: false,
                });
                s.update_hazards(STEP);
            }
            assert_eq!(
                s.player.hp < initial,
                attack != 0 || motion == Mobility::Ground,
                "{motion:?} {attack}"
            );
        }
    }
}

#[test]
fn the_404_clock_covers_the_bridge_without_spawning_on_the_crossing() {
    let mut s = Sim::new_with_mode(cfg(WeaponId::Missile), RunMode::Tower);
    s.enter_tower_floor(6, 0);
    let rm = *s
        .tower
        .rooms
        .iter()
        .find(|r| r.active && r.kind == RoomKind::CombatCubicles)
        .unwrap();
    let cx = usize::from(rm.x0 + rm.w / 2);
    let cy = usize::from(rm.y0 + rm.h / 2);
    let z = tile_center(cy);
    let x = tile_center(cx - 2);
    assert_eq!(s.tower.tile(cx - 2, cy), TileKind::Gap);
    assert_eq!(s.tower.tile(cx + 2, cy), TileKind::Gap);
    assert!((cx - 1..=cx + 1).all(|c| s.tower.tile(c, cy).walkable()));
    s.player.x = x;
    s.player.y = z - F(90);
    s.update_tower(STEP);
    let e = s
        .enemies
        .iter()
        .find(|e| e.kind == EnemyId::SkewClock)
        .unwrap();
    let (ex, ey) = TowerState::world_to_tile(e.x, e.y);
    let (dx, dy) = (cx.abs_diff(ex), cy.abs_diff(ey));
    assert_ne!(dy, 0);
    assert!(dx.abs_diff(dy) <= 1);
    assert!(dist(e.x, e.y, s.player.x, s.player.y) >= F(160));
    let crossing = if ex < cx { ex + dy } else { ex - dy };
    assert!(s.tower.shot_path_clear(e.x, e.y, tile_center(crossing), z));
}
