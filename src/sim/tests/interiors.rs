use super::*;
use std::collections::VecDeque;

#[test]
fn interior_sets_keep_door_approaches_switches_and_loot_reachable_before_breaking_anything() {
    let mut variants = [0u8; 10];
    let mut furniture = 0u32;
    for seed in 0..12 {
        let mut s = Sim::new_with_mode(
            RunConfig {
                seed,
                ..cfg(WeaponId::ShortArrow)
            },
            RunMode::Tower,
        );
        for floor in 1..=7 {
            s.enter_tower_floor(floor, (seed % 2) as u8);
            assert!(s.world_props.props.iter().filter(|p| !p.active).count() >= MAX_PROPS / 8);
            for room in &s.tower.rooms[..usize::from(s.tower.room_count)] {
                let props: Vec<_> = s
                    .world_props
                    .props
                    .iter()
                    .filter(|p| p.active && p.room_id == room.id)
                    .collect();
                variants[room.kind as usize] |= 1 << s.tower.interior_variant(*room);
                assert!(props.iter().any(|p| p.kind.furnishing()), "empty {room:?}");
                for (i, p) in props.iter().enumerate() {
                    if p.kind.furnishing() {
                        furniture |= 1 << (p.kind as u8);
                        assert!(p.destructible() && p.blocks_actor());
                    }
                    assert!(s.tower.fits(p.x, p.y, p.radius, Mobility::Ground));
                    assert!(
                        props[i + 1..]
                            .iter()
                            .all(|q| dist(p.x, p.y, q.x, q.y) >= p.radius + q.radius)
                    );
                }
                // Test walking a player-sized footprint, not a point-sized
                // flood of floor tiles: furniture is smaller than one tile.
                let (w, h) = (usize::from(room.w) * 5, usize::from(room.h) * 5);
                let left = i32::from(room.x0) * TOWER_TILE;
                let top = i32::from(room.y0) * TOWER_TILE;
                let f = Fixed::from_int;
                let world =
                    |x: usize, y: usize| (f(left + 16 * x as i32 + 8), f(top + 16 * y as i32 + 8));
                let radius = s.player.radius;
                let start = (5..h - 5)
                    .flat_map(|y| (5..w - 5).map(move |x| (x, y)))
                    .filter(|&(i, j)| {
                        let (x, y) = world(i, j);
                        s.tower.fits(x, y, radius, Mobility::Ground)
                            && props.iter().all(|p| {
                                !p.blocks_actor() || dist(p.x, p.y, x, y) >= radius + p.radius
                            })
                    })
                    .min_by_key(|&(x, y)| x.abs_diff(w / 2).pow(2) + y.abs_diff(h / 2).pow(2))
                    .unwrap();
                let mut seen = vec![false; w * h];
                let mut q = VecDeque::from([start]);
                while let Some((i, j)) = q.pop_front() {
                    if i < 5 || j < 5 || i + 5 >= w || j + 5 >= h || seen[j * w + i] {
                        continue;
                    }
                    let (x, y) = world(i, j);
                    if !s.tower.fits(x, y, radius, Mobility::Ground)
                        || props
                            .iter()
                            .any(|p| p.blocks_actor() && dist(p.x, p.y, x, y) < radius + p.radius)
                    {
                        continue;
                    }
                    seen[j * w + i] = true;
                    q.extend([(i - 1, j), (i + 1, j), (i, j - 1), (i, j + 1)]);
                }
                let reachable = |x: Fixed, y: Fixed| {
                    seen.iter().enumerate().any(|(k, &yes)| {
                        let (a, b) = world(k % w, k / w);
                        yes && dist(a, b, x, y) <= f(50)
                    })
                };
                for r in 0..room.h {
                    for c in 0..room.w {
                        let k = s
                            .tower
                            .tile(usize::from(room.x0 + c), usize::from(room.y0 + r));
                        if matches!(
                            k,
                            TileKind::DoorOpen | TileKind::DoorVault | TileKind::WallCracked
                        ) {
                            let (x, y) = world(
                                (5 * usize::from(c) + 2).clamp(7, w - 8),
                                (5 * usize::from(r) + 2).clamp(7, h - 8),
                            );
                            assert!(
                                reachable(x, y),
                                "seed {seed} floor {floor} door {c},{r} in {room:?}"
                            );
                        }
                    }
                }
                for p in s
                    .world_props
                    .pedestals
                    .iter()
                    .filter(|p| p.active && p.room_id == room.id)
                {
                    assert!(reachable(p.x, p.y));
                }
                for p in props.iter().filter(|p| {
                    s.is_switch(p)
                        || matches!(
                            p.kind,
                            PropKind::TaintedCloset
                                | PropKind::VendingShredder
                                | PropKind::PerformanceRoulette
                                | PropKind::RefactorTerminal
                                | PropKind::InternDesk
                        )
                }) {
                    assert!(
                        reachable(p.x, p.y),
                        "seed {seed} floor {floor} {:?} in {room:?}",
                        p.kind
                    );
                }
                if room.kind == RoomKind::CombatPantry {
                    let (x, y) = room.center_world();
                    assert!(reachable(x, y + f(96)));
                }
            }
        }
    }
    assert_eq!(furniture, 0x7ff << 12);
    assert_eq!(variants, [7; 10]);
}

#[test]
fn tower_rooms_deliver_real_clustered_office_density_across_all_seeds_and_floors() {
    for seed in 0..12 {
        let mut s = Sim::new_with_mode(
            RunConfig {
                seed,
                ..cfg(WeaponId::ShortArrow)
            },
            RunMode::Tower,
        );
        for floor in 1..=7 {
            s.enter_tower_floor(floor, (seed % 2) as u8);
            for room in &s.tower.rooms[..usize::from(s.tower.room_count)] {
                let count = |k: PropKind| {
                    s.world_props
                        .props
                        .iter()
                        .filter(|p| p.active && p.room_id == room.id && p.kind == k)
                        .count()
                };
                match room.kind {
                    RoomKind::CombatCubicles => {
                        let desks = count(PropKind::CubicleDesk);
                        let chairs = count(PropKind::TaskChair);
                        let parts = count(PropKind::CubiclePartition);
                        assert!(
                            desks >= 4 && chairs >= 4 && parts >= 2,
                            "seed {seed} floor {floor} {room:?}: desks={desks} chairs={chairs} parts={parts}"
                        );
                    }
                    RoomKind::CombatMeeting => {
                        let tables = count(PropKind::ConferenceTable);
                        let chairs = count(PropKind::TaskChair);
                        assert!(
                            tables >= 2 && chairs >= 4,
                            "seed {seed} floor {floor} {room:?}: tables={tables} chairs={chairs}"
                        );
                    }
                    RoomKind::CombatPantry => {
                        let coffee = count(PropKind::CoffeeMachine);
                        let water = count(PropKind::WaterDispenser);
                        let lounge = count(PropKind::Couch) + count(PropKind::TeaCart);
                        assert!(
                            coffee >= 2 && water >= 1 && lounge >= 2,
                            "seed {seed} floor {floor} {room:?}: coffee={coffee} water={water} lounge={lounge}"
                        );
                    }
                    RoomKind::ServerRack => {
                        let servers = count(PropKind::LootServerBlue);
                        let cryo = count(PropKind::CryoTank);
                        let battery = count(PropKind::ExplosiveBattery);
                        let plan = s.tower.interior_variant(*room);
                        let total_active = s.world_props.props.iter().filter(|p| p.active).count();
                        let room_props: Vec<_> = s
                            .world_props
                            .props
                            .iter()
                            .filter(|p| p.active && p.room_id == room.id)
                            .map(|p| (p.kind, p.x.to_int(), p.y.to_int()))
                            .collect();
                        assert!(
                            servers >= 6 && cryo >= 1 && battery >= 1,
                            "seed {seed} floor {floor} plan={plan} total_active={total_active} {room:?}: servers={servers} cryo={cryo} battery={battery} props={room_props:?}"
                        );
                    }
                    RoomKind::Atrium => {
                        let rec = count(PropKind::ReceptionDesk);
                        let keeper = count(PropKind::Shopkeeper);
                        let couches = count(PropKind::Couch);
                        assert!(
                            rec >= 1 && keeper >= 1 && couches >= 1,
                            "seed {seed} floor {floor} {room:?}: rec={rec} keeper={keeper} couches={couches}"
                        );
                    }
                    _ => {}
                }
            }
        }
    }
}
