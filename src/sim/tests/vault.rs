use super::super::terrain::tile_center;
use super::*;
use crate::data::ActiveArtifactId;

pub(super) fn approach(s: &mut Sim) -> (Fixed, Fixed) {
    let (host, (c, r), (a, b)) = s.tower.vault_entrance().unwrap();
    s.tower.rooms[usize::from(host)].cleared = true;
    (s.player.x, s.player.y) = (tile_center(a), tile_center(b));
    s.update_tower(Fixed::ZERO);
    assert!(s.near_vault_door());
    (tile_center(c), tile_center(r))
}

#[test]
fn vault_sites_are_optional_and_accessible_on_every_wing_and_seed() {
    let mut hosts = 0u16;
    let mut directions = [false; 4];
    for seed in 0..96 {
        for floor in 1..=7 {
            let t = TowerState::generate(floor, u8::from(seed % 5 == 1), seed);
            let (host, (c, r), (a, b)) = t.vault_entrance().unwrap();
            let room = t.rooms[usize::from(host)];
            assert!(!room.cleared && room.kind != RoomKind::BossHall);
            assert!(room.contains_tile(a, b));
            assert_eq!(t.tile(c, r), TileKind::DoorVault);
            assert_eq!(t.tile(a, b), TileKind::Floor);
            assert!(!t.rooms[1].discovered);
            hosts |= 1 << host;
            directions[if c < a {
                0
            } else if c > a {
                1
            } else if r < b {
                2
            } else {
                3
            }] = true;
            let v = t.rooms[1];
            let mut gate = 0;
            let mut windows = 0;
            for y in v.y0..v.y0 + v.h {
                for x in v.x0..v.x0 + v.w {
                    if x == v.x0 || x == v.x0 + v.w - 1 || y == v.y0 || y == v.y0 + v.h - 1 {
                        match t.tile(x.into(), y.into()) {
                            TileKind::DoorVault => gate += 1,
                            TileKind::ArmoredGlass => windows += 1,
                            TileKind::WallSolid => {}
                            other => panic!("vault leaks through {other:?}"),
                        }
                    }
                }
            }
            assert_eq!(gate, 2);
            assert!(windows >= 2);
        }
    }
    assert!(directions.into_iter().all(|b| b));
    assert!(hosts.count_ones() >= 5);
}

#[test]
fn the_gate_never_discloses_a_prize_and_only_the_first_entry_chimes() {
    let mut s = Sim::new_with_mode(cfg(WeaponId::Missile), RunMode::Tower);
    let (_, (c, r), (a, b)) = s.tower.vault_entrance().unwrap();
    let prizes = |s: &Sim| {
        s.world_props
            .pedestals
            .iter()
            .filter(|p| p.active && p.is_vault)
            .map(|p| p.kind)
            .collect::<Vec<_>>()
    };
    let chimes = |s: &mut Sim| {
        s.drain_events()
            .filter(|e| matches!(e, SimEvent::VaultEntered))
            .count()
    };
    let visible = |s: &Sim| {
        s.world_props
            .pedestals
            .iter()
            .filter(|p| p.is_vault && s.pedestal_visible(p))
            .count()
    };
    let rolled = prizes(&s);
    assert_eq!(rolled.len(), 2);
    approach(&mut s);
    assert_eq!(visible(&s), 0);
    assert!(s.open_vault_debt());
    let from = (tile_center(a), tile_center(b));
    let step = (tile_center(c) - from.0, tile_center(r) - from.1);
    // The payment, both door tiles, and the camera see no reward.
    for d in 0..=2 {
        (s.player.x, s.player.y) = (from.0 + step.0 * d, from.1 + step.1 * d);
        s.update_tower(FIXED_DT);
        assert_eq!(visible(&s), 0);
        assert_eq!(chimes(&mut s), 0);
        assert!(!s.tower.rooms[1].discovered);
        assert!(s.nearest_pedestal().is_none());
    }
    (s.player.x, s.player.y) = (from.0 + step.0 * 3, from.1 + step.1 * 3);
    s.update_tower(FIXED_DT);
    assert_eq!(chimes(&mut s), 1);
    assert!(s.tower.survey.remaining > Fixed::ZERO);
    let mut bytes = Vec::new();
    assert!(s.save_checkpoint(&mut bytes));
    let mut s = Sim::load_checkpoint(&bytes).unwrap();
    s.update_tower(REVEAL_TIME);
    assert_eq!(visible(&s), 2);
    (s.player.x, s.player.y) = from;
    s.update_tower(FIXED_DT);
    assert_eq!(visible(&s), 0);
    (s.player.x, s.player.y) = s.tower.rooms[1].center_world();
    s.update_tower(FIXED_DT);
    assert_eq!(visible(&s), 2);
    assert_eq!(chimes(&mut s), 0);
    assert_eq!(prizes(&s), rolled);
}

#[test]
fn vault_pair_varies_without_consuming_extra_combat_or_shop_draws() {
    use crate::data::{ItemPool, MiddlewareId};
    let mut s = Sim::new_with_mode(cfg(WeaponId::Missile), RunMode::Tower);
    let mut seen = [false; 4];
    for seed in 0..64 {
        s.config.seed = seed;
        let mut reference = s.fork_run();
        let mw = reference.rng.below(MiddlewareId::COUNT as u32);
        let item = reference.meta_pick_item_pool(ItemPool::RuleBreaker);
        let pair = s.vault_pair();
        assert_eq!(s.rng, reference.rng);
        assert_eq!(s.meta_rng, reference.meta_rng);
        let i = pair
            .iter()
            .position(|&p| p == OfferKind::Middleware(MiddlewareId::ALL[mw as usize], 2))
            .unwrap();
        match pair[1 - i] {
            OfferKind::ActiveArtifact(id) => {
                assert_ne!(s.active.artifact, Some(id));
                seen[i + 2] = true;
            }
            other => {
                assert_eq!(other, OfferKind::Item(item, 2));
                seen[i] = true;
            }
        }
    }
    assert!(seen.into_iter().all(|b| b));
}

#[test]
fn no_partial_credit_or_remote_access_and_only_one_choice_even_with_void() {
    for pick in 0..3 {
        let mut s = Sim::new_with_mode(cfg(WeaponId::Missile), RunMode::Tower);
        let indices = s
            .world_props
            .pedestals
            .iter()
            .enumerate()
            .filter_map(|(i, p)| (p.active && p.is_vault).then_some(i))
            .collect::<Vec<_>>();
        assert_eq!(indices.len(), 2);
        assert!(!s.claim_pedestal(indices[0], false));
        approach(&mut s);
        s.debt.pct = 95;
        assert_eq!(s.vault_credit(), (40, false));
        assert!(!s.open_vault_debt());
        assert_eq!(s.debt.pct, 95);
        assert!(!s.open_vault_pay());
        if pick == 0 {
            s.grant_item(ItemId::BuckPass, 1);
            s.debt.buck_pass_used = false;
            assert_eq!(s.vault_credit(), (0, true));
        } else {
            s.debt.pct = 10;
        }
        assert!(s.open_vault_debt());
        assert!(!s.open_vault_debt());
        assert_eq!(s.debt.pct, if pick == 0 { 95 } else { 50 });
        assert_eq!(s.debt.buck_pass_used, pick == 0);
        assert!(!s.claim_pedestal(indices[1], false));
        (s.player.x, s.player.y) = s.tower.rooms[1].center_world();
        s.update_tower(Fixed::ZERO);
        if pick == 2 {
            s.equip_active_artifact(ActiveArtifactId::VoidProjector);
            s.active.charge = 99;
            let shield = s.extra_shield_bonus;
            assert!(s.trigger_active_artifact());
            assert_eq!(s.extra_shield_bonus, shield + Fixed::from_int(6));
        } else {
            assert!(s.claim_pedestal(indices[pick], false));
        }
        assert!(indices.iter().all(|&i| !s.world_props.pedestals[i].active));
    }
}

#[test]
fn a_gate_mark_aims_but_only_real_hits_chip_and_trip_the_lock() {
    use crate::sim::focus::Target;
    let mut s = Sim::new_with_mode(cfg(WeaponId::ShortArrow), RunMode::Tower);
    let (host, (c, r), _) = s.tower.vault_entrance().unwrap();
    let mark = Target::Gate(c, r);
    assert!(!s.focus_on(mark));
    approach(&mut s);
    s.tower.survey.remaining = Fixed::ZERO;
    assert_eq!(s.tower.vault_panels().count(), 2);
    assert!(s.candidates().any(|t| t == mark));
    let idx = r * TOWER_COLS + c;
    let hp = s.tower.tile_hp[idx];
    assert!(s.focus_on(mark));
    assert_eq!(s.tower.tile_hp[idx], hp);
    assert!(s.tower.vault_lockdown_timer.is_zero());
    s.weapons[0].cooldown = Fixed::ZERO;
    s.update_weapons(FIXED_DT, AimInput::Free);
    assert_eq!(s.tower.tile_hp[idx], hp);
    assert!(!s.projectiles.is_empty());
    s.focus = None;
    for _ in 0..60 {
        s.update_projectiles(FIXED_DT, AimInput::Free);
    }
    assert!(s.tower.tile_hp[idx] > 0 && s.tower.tile_hp[idx] < hp);
    assert!(
        s.drain_events()
            .any(|e| matches!(e, SimEvent::VaultHit { .. }))
    );
    for _ in 0..48 {
        assert!(s.focus_on(mark));
        s.weapons[0].cooldown = Fixed::ZERO;
        s.update_weapons(FIXED_DT, AimInput::Touch);
        for _ in 0..30 {
            s.update_projectiles(FIXED_DT, AimInput::Touch);
        }
        if s.tower.active_combat_room.is_some() {
            break;
        }
    }
    assert_eq!(s.tower.active_combat_room, Some(host));
    assert!(s.tower.vault_lockdown_timer > Fixed::ZERO);
    assert!(!s.tower.vault_unlocked);
    assert!(s.focus_spot().is_none());
    assert_eq!(
        s.drain_events()
            .filter(|e| matches!(e, SimEvent::VaultBreached { .. }))
            .count(),
        1
    );
}

#[test]
fn one_mark_sustains_real_fire_but_cannot_reacquire_after_a_dash() {
    use crate::sim::focus::Target;
    let mut s = Sim::new_with_mode(cfg(WeaponId::ShortArrow), RunMode::Tower);
    let (host, (c, r), _) = s.tower.vault_entrance().unwrap();
    let (x, y) = approach(&mut s);
    s.tower.survey.remaining = Fixed::ZERO;
    let target = Target::Gate(c, r);
    let wait = MoveInput {
        x: Fixed::ZERO,
        y: Fixed::ZERO,
    };
    assert!(s.focus_on(target));
    let old = s.tower.tile_hp[r * TOWER_COLS + c];
    for _ in 0..200 {
        s.step(FIXED_DT, wait);
        s.drain_events().for_each(drop);
    }
    assert!(s.tower.tile_hp[r * TOWER_COLS + c] < old);
    assert!(s.focus_spot().is_some());
    let mut interrupted = s.fork_run();
    assert!(interrupted.trigger_dash(MoveInput {
        x: Fixed::ONE,
        y: Fixed::ZERO
    }));
    interrupted.damage_wall_contact(x, y, Fixed::ONE, Fixed::ONE, false, true);
    assert!(interrupted.focus.is_none());
    for _ in 0..1200 {
        s.step(FIXED_DT, wait);
        s.drain_events().for_each(drop);
        if s.tower.vault_lockdown_timer > Fixed::ZERO {
            break;
        }
    }
    assert_eq!(s.tower.active_combat_room, Some(host));
    assert!(s.tower.vault_lockdown_timer > Fixed::ZERO);
    assert!(s.focus.is_none());
    assert!(!s.tower.vault_unlocked);
}

#[test]
fn an_old_volley_cannot_be_armed_in_flight_or_by_its_splash() {
    let mut s = Sim::new_with_mode(cfg(WeaponId::ShortArrow), RunMode::Tower);
    let (tx, ty) = approach(&mut s);
    let (px, py) = (s.player.x, s.player.y);
    let aim = Fixed::atan2(ty - py, tx - px);
    let idx = TowerState::world_to_tile(tx, ty);
    let at = idx.1 * TOWER_COLS + idx.0;
    let hp = s.tower.tile_hp[at];
    let volley = |s: &mut Sim| {
        s.fire_pattern_in_slot(4, WeaponId::ShortArrow, 1, 0, aim, px, py);
        assert!(!s.projectiles.is_empty());
    };
    let advance = |s: &mut Sim| {
        for _ in 0..60 {
            s.update_projectiles(FIXED_DT, AimInput::Free);
        }
    };
    volley(&mut s);
    for p in &mut s.projectiles {
        p.explosion = Fixed::from_int(96);
    }
    s.toggle_aim_mode();
    s.set_manual_aim(tx, ty);
    advance(&mut s);
    s.explode_with_breach(tx, ty, Fixed::from_int(96), Fixed::from_int(150), None);
    assert_eq!(s.tower.tile_hp[at], hp);
    assert!(s.tower.vault_lockdown_timer.is_zero());
    s.projectiles.clear();
    volley(&mut s);
    assert!(
        s.projectiles
            .iter()
            .all(|p| p.ast.contains(AstFlags::DIRECTED))
    );
    s.toggle_aim_mode();
    let mut bytes = Vec::new();
    assert!(s.save_checkpoint(&mut bytes));
    let mut s = Sim::load_checkpoint(&bytes).unwrap();
    advance(&mut s);
    assert!(s.tower.tile_hp[at] < hp);
}

#[test]
fn stray_damage_cannot_open_the_gate_and_lockdown_is_resumable() {
    let mut s = Sim::new_with_mode(cfg(WeaponId::Missile), RunMode::Tower);
    let (host, (c, r), _) = s.tower.vault_entrance().unwrap();
    let blast = |s: &mut Sim| {
        s.damage_tower_wall(
            tile_center(c),
            tile_center(r),
            Fixed::from_int(60),
            Fixed::from_int(100),
            true,
        )
    };
    assert!(!blast(&mut s));
    approach(&mut s);
    assert!(!blast(&mut s));
    s.active.aim_mode = AimMode::Manual;
    s.tower.active_combat_room = Some(host);
    assert!(!blast(&mut s));
    s.tower.active_combat_room = None;
    assert!(blast(&mut s));
    assert!(!s.open_vault_debt());
    assert!(s.enemies.len() >= 4);
    for e in &s.enemies {
        assert_eq!(s.tower.room_at(e.x, e.y), Some(usize::from(host)));
        assert!(dist(s.player.x, s.player.y, e.x, e.y) >= Fixed::from_int(150));
    }
    let mut bytes = Vec::new();
    assert!(s.save_checkpoint(&mut bytes));
    let mut s = Sim::load_checkpoint(&bytes).unwrap();
    s.enemies.clear();
    s.update_tower(FIXED_DT);
    assert!(s.tower.vault_unlocked);
    assert_eq!(s.tower.active_combat_room, None);
    assert_eq!(s.tower.rooms_cleared_count, 0);
}

#[test]
fn path_c_lockdown_spawns_reinforcements_on_timeout_and_stays_locked_until_cleared() {
    let mut s = Sim::new_with_mode(cfg(WeaponId::Missile), RunMode::Tower);
    s.enter_tower_floor(3, 0);
    let (host, (c, r), _) = s.tower.vault_entrance().unwrap();
    approach(&mut s);
    s.active.aim_mode = AimMode::Manual;
    let wallet = (s.player.materials, s.player.shield);
    assert!(s.damage_tower_wall(
        tile_center(c),
        tile_center(r),
        Fixed::from_int(60),
        Fixed::from_int(100),
        true,
    ));
    assert_eq!(s.tower.vault_lockdown_timer, Fixed::from_int(12));
    assert_eq!(s.tower.active_combat_room, Some(host));
    assert!(!s.tower.vault_unlocked);
    let wave1 = s.enemies.len();
    assert!(wave1 >= 6, "3F Path C wave 1 should deploy >= 6 guards");
    assert!(s.enemies.iter().any(|e| e.elite));
    s.drain_events().for_each(drop);

    // Timeout with enemies alive triggers 1 reinforcement wave of 3-4 elite guards
    // and keeps the room + vault locked with zero double room-clear payout.
    s.update_tower(Fixed::from_int(12));
    assert_eq!(s.tower.vault_lockdown_timer, Fixed::ZERO);
    assert!(!s.tower.vault_unlocked);
    assert_eq!(s.tower.active_combat_room, Some(host));
    assert_eq!(s.tower.rooms_cleared_count, 0);
    assert_eq!(wallet, (s.player.materials, s.player.shield));
    assert!(!s.near_vault_door());
    assert!(!s.open_vault_pay());
    assert!(!s.open_vault_debt());
    let after_reinforce = s.enemies.len();
    assert!(
        after_reinforce >= wave1 + 3 && after_reinforce <= wave1 + 4,
        "expected 3-4 elite reinforcements, got {} -> {}",
        wave1,
        after_reinforce
    );
    assert!(
        s.drain_events()
            .any(|e| matches!(e, SimEvent::VaultBreached { .. }))
    );

    // Additional ticks while enemies remain must NOT spawn infinite reinforcements or unlock.
    for _ in 0..120 {
        s.update_tower(FIXED_DT);
    }
    assert_eq!(s.enemies.len(), after_reinforce);
    assert!(!s.tower.vault_unlocked);
    assert_eq!(s.tower.active_combat_room, Some(host));

    // Post-timeout lockdown survives Checkpoint v23 roundtrip cleanly without re-spawning.
    let mut bytes = Vec::new();
    assert!(s.save_checkpoint(&mut bytes));
    let mut s = Sim::load_checkpoint(&bytes).unwrap();
    s.update_tower(Fixed::ONE);
    assert_eq!(s.enemies.len(), after_reinforce);
    assert!(!s.tower.vault_unlocked);

    // Clearing all guards unlocks both room doors and Vault doors immediately with no double payout.
    s.enemies.clear();
    s.update_tower(FIXED_DT);
    assert!(s.tower.vault_unlocked);
    assert_eq!(s.tower.active_combat_room, None);
    assert_eq!(s.tower.rooms_cleared_count, 0);
    assert_eq!(wallet, (s.player.materials, s.player.shield));
}
