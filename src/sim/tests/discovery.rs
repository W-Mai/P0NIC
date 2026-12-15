use super::super::terrain::tile_center;
use super::*;
use crate::data::HotfixMacroId;

fn fresh() -> Sim {
    Sim::new_with_mode(cfg(WeaponId::Missile), RunMode::Tower)
}

fn entry(t: &TowerState) -> (RoomDef, usize, usize) {
    for &r in &t.rooms {
        if !r.active || r.cleared {
            continue;
        }
        for y in r.y0..r.y0 + r.h {
            for x in r.x0..r.x0 + r.w {
                if t.door_neighbor(r, x.into(), y.into()) == Some(0) {
                    return (r, x.into(), y.into());
                }
            }
        }
    }
    panic!("missing approach");
}

#[test]
fn standing_in_the_door_does_not_disclose_the_next_room_or_start_combat() {
    let mut s = fresh();
    let (rm, c, r) = entry(&s.tower);
    let (cx, cy) = rm.center_world();
    let (ix, iy) = TowerState::world_to_tile(cx, cy);
    assert_eq!(s.tower.exposure(ix, iy), Exposure::Hidden);
    (s.player.x, s.player.y) = (tile_center(c), tile_center(r));
    for _ in 0..32 {
        s.update_tower(FIXED_DT);
    }
    assert_eq!(s.tower.current_room, 0);
    assert_eq!(s.tower.exposure(c, r), Exposure::Threshold);
    assert!(!s.tower.rooms[usize::from(rm.id)].discovered);
    assert!(!s.tower.live_at(cx, cy));
    assert!(s.enemies.is_empty());

    let step = |v: usize, base: u8, extent: u8| {
        v.clamp(usize::from(base) + 1, usize::from(base + extent) - 2)
    };
    let x = step(c, rm.x0, rm.w);
    let y = step(r, rm.y0, rm.h);
    (s.player.x, s.player.y) = (tile_center(x), tile_center(y));
    s.update_tower(FIXED_DT);
    assert_eq!(s.tower.current_room, rm.id);
    assert_eq!(s.tower.exposure(x, y), Exposure::Opening(128));
    assert!(s.tower.exposure(ix, iy).light() < 128);
    assert_eq!(
        s.tower.exposure(
            usize::from(s.tower.rooms[0].x0) + 1,
            usize::from(s.tower.rooms[0].y0) + 1
        ),
        Exposure::Lit
    );
    let (a0x, a0y) = s.tower.rooms[0].center_world();
    assert!(s.tower.live_at(a0x, a0y));
    let unseen = s.tower.rooms[..usize::from(s.tower.room_count)]
        .iter()
        .find(|other| other.active && other.id != 0 && other.id != rm.id)
        .copied()
        .expect("at least one unvisited room remains");
    let (ux, uy) = unseen.center_world();
    let (uc, ur) = TowerState::world_to_tile(ux, uy);
    assert_eq!(s.tower.exposure(uc, ur), Exposure::Hidden);
    assert!(!s.tower.live_at(ux, uy));
    assert!(s.enemies.is_empty());
    let mut bytes = Vec::new();
    assert!(s.save_checkpoint(&mut bytes));
    let mut back = Sim::load_checkpoint(&bytes).unwrap();
    assert_eq!(back.tower.survey, s.tower.survey);
    assert_eq!(back.tower.rooms, s.tower.rooms);
    for run in [&mut s, &mut back] {
        while run.tower.survey.remaining > FIXED_DT {
            run.update_tower(FIXED_DT);
            assert!(run.enemies.is_empty());
        }
        run.update_tower(FIXED_DT);
        assert_eq!(run.tower.exposure(ix, iy), Exposure::Lit);
        assert_eq!(run.tower.active_combat_room, Some(rm.id));
        assert!(!run.enemies.is_empty());
    }
    assert_eq!(s.enemies[0].uid, back.enemies[0].uid);
    assert_eq!(s.tower.tiles, back.tower.tiles);
}

#[test]
fn survey_stock_uses_the_full_seed_and_skips_owned_tools() {
    let mut config = cfg(WeaponId::Missile);
    config.seed = 1_u64 << 32;
    let mut s = Sim::new_with_mode(config, RunMode::Tower);
    let stock = |s: &Sim| {
        s.world_props.pedestals.iter().find_map(|p| match p.kind {
            OfferKind::Item(id, _) if p.active && p.room_id == 0 && p.price > 0 => Some(id),
            _ => None,
        })
    };
    assert_eq!(stock(&s), Some(ItemId::ThermalScope));
    s.enter_tower_floor(3, 0);
    assert_eq!(stock(&s), Some(ItemId::FloorPlan));
    s.grant_item(ItemId::VaultScanner, 1);
    s.enter_tower_floor(5, 0);
    assert_eq!(stock(&s), Some(ItemId::ThermalScope));
    s.enter_tower_floor(1, 1);
    assert_eq!(stock(&s), Some(ItemId::FloorPlan));
}

#[test]
fn instruments_point_to_real_doors_and_never_map_the_other_side() {
    let mut s = fresh();
    assert_eq!(s.door_signals().vault, None);
    assert_eq!(s.door_signals().lift, None);
    s.grant_item(ItemId::VaultScanner, 1);
    s.grant_item(ItemId::FloorPlan, 1);
    s.grant_item(ItemId::ThermalScope, 1);
    for seed in 1..=36 {
        for floor in 1..=7 {
            s.tower = TowerState::generate(floor, u8::from(seed % 4 == 0), seed);
            let floor_rooms = s.tower.rooms;
            for dest in [1, 6] {
                s.tower.current_room = 0;
                for _ in 0..MAX_ROOMS {
                    let signals = s.door_signals();
                    let here = s.tower.rooms[usize::from(s.tower.current_room)];
                    let next = if dest == 1 {
                        signals.vault
                    } else {
                        signals.lift
                    }
                    .unwrap();
                    assert_ne!(next, 4);
                    assert!((here.y0..here.y0 + here.h).any(|y| {
                        (here.x0..here.x0 + here.w)
                            .any(|x| s.tower.door_neighbor(here, x.into(), y.into()) == Some(next))
                    }));
                    if next == 6 {
                        assert_ne!(signals.danger & (1 << next), 0);
                    }
                    s.tower.current_room = next;
                    if next == dest {
                        break;
                    }
                }
                assert_eq!(s.tower.current_room, dest);
            }
            assert_eq!(s.tower.rooms, floor_rooms);
        }
    }
}

#[test]
fn a_macro_a_blast_and_a_camera_turn_are_not_a_visit() {
    let mut s = fresh();
    s.grant_hotfix_macro(HotfixMacroId::Chmod777);
    assert!(s.trigger_hotfix_macro());
    assert!(s.tower.survey.secret_hint && s.tower.vault_unlocked);
    let i = s
        .tower
        .tiles
        .iter()
        .position(|k| *k == TileKind::WallCracked as u8)
        .unwrap();
    assert!(s.damage_tower_wall(
        tile_center(i % TOWER_COLS),
        tile_center(i / TOWER_COLS),
        Fixed::from_int(60),
        Fixed::from_int(200),
        true
    ));
    s.in_third_person = true;
    s.cam_yaw_rad = Fixed::PI;
    s.grant_item(ItemId::SkyCity, 1);
    for _ in 0..32 {
        s.update_tower(FIXED_DT);
    }
    assert_eq!(s.tower.rooms.iter().filter(|r| r.discovered).count(), 1);
    for ri in [1, 4] {
        let (x, y) = s.tower.rooms[ri].center_world();
        assert!(!s.tower.live_at(x, y));
        (s.player.x, s.player.y) = (x, y);
        s.update_tower(FIXED_DT);
        assert!(s.tower.live_at(x, y));
        assert!(s.tower.rooms[ri].discovered);
    }
    s.enter_tower_floor(2, 0);
    assert_eq!(s.tower.rooms.iter().filter(|r| r.discovered).count(), 1);
    assert_eq!(s.tower.survey, Survey::default());
}
