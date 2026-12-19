//! Exercise the audit through actual shots, the arena clock and resumable state.
use super::*;
use crate::data::{ActiveArtifactId, MiddlewareId};

fn resume(sim: &Sim) -> Sim {
    let mut bytes = Vec::new();
    assert!(sim.save_checkpoint(&mut bytes));
    Sim::load_checkpoint(&bytes).unwrap()
}

#[test]
fn tower_audits_leave_reaction_space_and_never_open_another_room() {
    let mut sim = Sim::new_with_mode(cfg(WeaponId::Missile), RunMode::Tower);
    sim.world_props.clear();
    for layout in 0..tower::TOWER_LAYOUT_COUNT as u8 {
        for mirror in [false, true] {
            let floor = TowerState::generate_with_layout(4, 1, layout, mirror);
            for room in &floor.rooms[..usize::from(floor.room_count)] {
                let tile_center =
                    |i: u8| Fixed::from_int(i32::from(i) * TOWER_TILE + TOWER_TILE / 2);
                // Include the exact centre of small rooms and the wall
                // nearest the old horizontal spawn, on both sides.
                let (cx, cy) = room.center_world();
                let left = tile_center(room.x0 + 1);
                let right = tile_center(room.x0 + room.w - 2);
                let top = tile_center(room.y0 + 1);
                for (px, py) in [(cx, cy), (left, cy), (right, cy), (cx, top)] {
                    sim.tower = floor;
                    sim.tower.current_room = room.id;
                    sim.enemies.clear();
                    sim.drain_events().for_each(drop);
                    (sim.player.x, sim.player.y) = (px, py);
                    let uid = sim.spawn_debt_collector();
                    let boss = sim.enemies.iter().find(|e| e.uid == uid).unwrap();
                    let gap = dist(px, py, boss.x, boss.y);
                    assert!(
                        gap >= Fixed::from_int(112),
                        "{layout}/{mirror} {room:?} {gap:?}"
                    );
                    for x in [boss.x - boss.radius, boss.x + boss.radius] {
                        for y in [boss.y - boss.radius, boss.y + boss.radius] {
                            let (c, r) = TowerState::world_to_tile(x, y);
                            assert!(room.contains_tile(c, r) && sim.tower.tile(c, r).walkable());
                        }
                    }
                    assert!(!sim.tower.vault_unlocked && !sim.tower.secret_breached);
                    assert_eq!(sim.tower.vault_lockdown_timer, Fixed::ZERO);
                    assert_eq!(sim.enemies.len(), 1);
                }
            }
        }
    }
}

#[test]
fn collector_waits_for_space_and_breaches_interior_glass_inside_the_locked_room() {
    let mut sim = Sim::new_with_mode(cfg(WeaponId::Missile), RunMode::Tower);
    sim.world_props.clear();
    sim.tower = TowerState::generate_with_layout(4, 0, 0, false);
    // Deliberately keep current_room in the atrium during the door transition.
    sim.tower.active_combat_room = Some(2);
    sim.tower.set_room_doors_locked(2, true);
    let room = sim.tower.rooms[2];
    (sim.player.x, sim.player.y) = room.center_world();
    let original = sim.tower;
    sim.tower.tiles.fill(TileKind::WallSolid as u8);
    sim.add_tech_debt(100, false);
    sim.update_boss_arena(Fixed::from_int(3));
    assert_eq!(sim.collector_eta(), Some(0));
    assert!(!sim.live_collector());
    sim.tower = original;
    sim.update_boss_arena(FIXED_DT);
    assert!(sim.live_collector());
    let mut broke = 0;
    for (idx, (&before, &after)) in original.tiles.iter().zip(&sim.tower.tiles).enumerate() {
        if before != after {
            assert_eq!(TileKind::from_u8(before), TileKind::WallGlass);
            assert_eq!(TileKind::from_u8(after), TileKind::Floor);
            assert!(room.contains_tile(idx % TOWER_COLS, idx / TOWER_COLS));
            broke += 1;
        }
    }
    assert!(broke > 0);
}

#[test]
fn alarm_keeps_combat_time_through_cinematics_resume_and_a_full_room() {
    let mut sim = Sim::new(cfg(WeaponId::Missile));
    assert_eq!(sim.collector_eta(), None);
    sim.add_tech_debt(100, false);
    assert_eq!(sim.collector_eta(), Some(3));
    sim.update_boss_arena(Fixed::ONE);
    sim.cinematic = true;
    for _ in 0..6 {
        sim.update_boss_arena(Fixed::ONE);
    }
    assert_eq!(sim.collector_eta(), Some(2));
    sim = resume(&sim);
    sim.update_boss_arena(Fixed::ONE);
    assert_eq!(sim.collector_eta(), Some(1));
    while sim.enemies.len() < MAX_ENEMIES {
        push_enemy(
            &mut sim,
            EnemyId::Chaser,
            Fixed::ONE,
            Fixed::ONE,
            Fixed::ONE,
        );
    }
    sim.update_boss_arena(Fixed::ONE);
    assert_eq!(sim.collector_eta(), Some(0));
    assert!(!sim.live_collector());
    sim.enemies.pop();
    sim.update_boss_arena(FIXED_DT);
    assert!(sim.live_collector());
    assert_eq!(sim.collector_eta(), None);
    assert_eq!(sim.boss_arena.collector_countdown, Fixed::ZERO);
    sim.enemies.swap_remove(0);
    for _ in 0..4 {
        sim.update_boss_arena(Fixed::ONE);
    }
    assert_eq!(
        sim.enemies
            .iter()
            .filter(|e| e.boss_role == BossRole::DebtCollector)
            .count(),
        1
    );
}

#[test]
fn debt_repayment_cancels_an_alarm_but_not_a_live_encounter() {
    let mut sim = Sim::new(cfg(WeaponId::Missile));
    sim.add_tech_debt(100, false);
    sim.update_boss_arena(Fixed::from_int(2));
    sim.reduce_tech_debt(1);
    assert_eq!(sim.collector_eta(), None);
    assert!(!sim.debt.collector_active);
    sim.add_tech_debt(1, false);
    assert_eq!(sim.collector_eta(), Some(3));
    sim.spawn_debt_collector();
    sim.reduce_tech_debt(20);
    assert!(sim.debt.collector_active);
    assert_eq!(sim.evaluate_ending(), EndingId::AssetForfeiture);
    sim.drain_events().for_each(drop);
    sim.enemies[0].hp = Fixed::ZERO;
    sim.reap_enemies();
    assert_eq!(sim.debt.pct, 0);
    assert!(!sim.debt.collector_active);
    assert!(
        sim.drain_events()
            .any(|event| matches!(event, SimEvent::TechDebtChanged { pct: 0, delta: -80 }))
    );
}

#[test]
fn reverting_a_balance_rearms_and_cancels_the_alarm_without_consuming_a_pass() {
    let mut sim = Sim::new(cfg(WeaponId::Missile));
    sim.grant_item(ItemId::BuckPass, 1);
    for pct in [100, 20] {
        sim.equip_active_artifact(ActiveArtifactId::GitRevertHourglass);
        sim.active.revert_ring[0] = active::RevertSnapshot {
            valid: true,
            x: sim.player.x,
            y: sim.player.y,
            hp: sim.player.hp,
            shield: sim.player.shield,
            debt_pct: pct,
        };
        assert!(sim.trigger_active_artifact());
        assert_eq!(sim.debt.pct, pct);
        assert_eq!(sim.debt.collector_active, pct == 100);
        assert_eq!(sim.collector_eta(), (pct == 100).then_some(3));
        assert!(!sim.debt.buck_pass_used);
        sim.update_boss_arena(Fixed::ONE);
    }
}

fn volley() -> Sim {
    let mut sim = Sim::new(cfg(WeaponId::Missile));
    sim.player.invuln = Fixed::ZERO;
    sim.add_tech_debt(100, false);
    sim.spawn_debt_collector();
    sim.boss_arena.gimmick_timer = Fixed::ZERO;
    sim.update_boss_arena(FIXED_DT);
    assert_eq!(sim.boss_arena.locked_ring_slot, None, "nothing has landed");
    assert_eq!(sim.hazards[0].sky, Some(SkyKind::AuditStamp));
    assert_eq!(sim.projectiles.len(), 3);
    assert!(
        sim.projectiles
            .iter()
            .all(|p| p.style == ProjStyle::InterestChain)
    );
    sim
}

fn break_drone(sim: &mut Sim) {
    let n = *sim
        .boss_arena
        .nodes
        .iter()
        .find(|n| n.active && n.kind == BossNodeKind::BillDrone)
        .unwrap();
    assert!(sim.hit_boss_node(n.x, n.y, Fixed::ONE, n.hp));
}

fn connect(sim: &mut Sim) {
    let p = &mut sim.projectiles[0];
    p.x = sim.player.x;
    p.y = sim.player.y;
    sim.update_projectiles(FIXED_DT, AimInput::Free);
}

#[test]
fn chains_only_seal_on_a_real_hit_and_the_drone_can_counter_either_side_of_impact() {
    for scenario in 0..5 {
        let mut sim = volley();
        match scenario {
            0 => sim.player.invuln = Fixed::ONE,
            1 => sim.dash.just_window = Fixed::ONE,
            2 => {
                sim.grant_item(ItemId::UndoCtrlZ, 1);
            }
            3 => break_drone(&mut sim),
            _ => sim.projectiles[0].style = ProjStyle::BossOrb,
        }
        connect(&mut sim);
        assert_eq!(sim.boss_arena.locked_ring_slot, None, "case {scenario}");
    }
    let mut sim = resume(&volley());
    sim.player.shield = Fixed::from_int(200);
    let hp = sim.player.hp;
    connect(&mut sim);
    assert_eq!(sim.player.hp, hp);
    assert!(sim.player.shield < Fixed::from_int(200));
    assert_eq!(sim.boss_arena.locked_ring_slot, Some(0));
    sim.update_boss_arena(Fixed::ONE);
    let mut timed = resume(&sim);
    timed.update_boss_arena(Fixed::ONE);
    assert_eq!(timed.boss_arena.locked_ring_slot, Some(0));
    timed.update_boss_arena(Fixed::ONE);
    assert_eq!(timed.boss_arena.locked_ring_slot, None);
    break_drone(&mut sim);
    assert_eq!(sim.boss_arena.locked_ring_slot, None);
    assert_eq!(sim.boss_arena.locked_slot_timer, Fixed::ZERO);
    assert!(
        sim.projectiles
            .iter()
            .all(|p| p.style == ProjStyle::BossOrb)
    );
    assert_eq!(sim.enemies[0].posture, Fixed::from_int(35));
}

#[test]
fn a_locked_middleware_really_stops_modifying_shots_and_recovers_on_release() {
    let mut sim = volley();
    assert!(sim.grant_middleware(MiddlewareId::RecurseProxy, 2));
    let base = sim.compiled_ring;
    let slot = sim.middlewares.iter().position(Option::is_some).unwrap();
    let targets = sim.ring_slot_targets(slot);
    assert_eq!(targets[0], Some(0));
    for _ in 0..32 {
        sim.interest_chain_hit();
        if sim.boss_arena.locked_ring_slot == Some(slot as u8) {
            break;
        }
        sim.boss_arena.locked_ring_slot = None;
    }
    assert_eq!(sim.boss_arena.locked_ring_slot, Some(slot as u8));
    assert_eq!(sim.ring_slot_targets(slot), [None; 2]);
    assert_ne!(sim.compiled_ring[0], base[0]);
    let mut recovered = resume(&sim);
    break_drone(&mut sim);
    assert_eq!(sim.compiled_ring, base);
    assert_eq!(sim.ring_slot_targets(slot), targets);
    recovered.enemies[0].hp = Fixed::ZERO;
    recovered.reap_enemies();
    assert_eq!(recovered.boss_arena.locked_ring_slot, None);
    assert_eq!(recovered.ring_slot_targets(slot), targets);
}

#[test]
fn a_full_architect_rack_reports_materials_instead_of_a_nonexistent_drop() {
    let mut sim = Sim::new_with_options(
        RunConfig {
            character: CharacterId::Ranger,
            ..cfg(WeaponId::Missile)
        },
        RunMode::Classic,
        true,
    );
    for _ in 0..TAINTED_ARCHITECT_ITEM_CAP {
        sim.grant_item(ItemId::LifeStone, 4);
    }
    let before = sim.items.clone();
    sim.add_tech_debt(100, false);
    sim.spawn_debt_collector();
    sim.enemies[0].hp = Fixed::ZERO;
    sim.reap_enemies();
    assert_eq!(sim.items, before);
    assert!(sim.drain_events().any(|ev| matches!(
        ev,
        SimEvent::CollectorDefeated {
            converted_materials: 15,
            ..
        }
    )));
}

#[test]
fn only_audit_wins_grant_the_disclaimer_and_the_preview_tracks_stacks_and_rates() {
    let mut sim = Sim::new(cfg(WeaponId::Missile));
    let reward = ItemId::Disclaimer;
    assert!(!sim.meta.item_unlocked(reward));
    assert_eq!(sim.revive_cost(), 35);
    for (n, raw) in [30, 25, 20, 20].into_iter().enumerate() {
        sim.add_tech_debt(100, false);
        // Later clears may have earned Capital Debt. Reach the cap naturally.
        sim.add_tech_debt(100, false);
        let uid = sim.spawn_debt_collector();
        sim.enemies.iter_mut().find(|e| e.uid == uid).unwrap().hp = Fixed::ZERO;
        sim.reap_enemies();
        assert_eq!(sim.items[n].def, reward);
        assert_eq!(sim.items[n].tier, 4);
        assert!(sim.meta.item_unlocked(reward));
        assert_eq!(sim.meta.item_weight(reward), 0);
        assert_eq!(sim.meta.item_acquires(reward), (n + 1) as u16);
        assert_eq!(sim.meta.item_max_level(reward), 4);
        let mut replay = resume(&sim);
        replay.phase = Phase::Defeat;
        let expected = replay.preview_tech_debt(raw, false);
        assert_eq!(replay.revive_cost(), expected);
        assert!(replay.hotfix_revive());
        assert_eq!(replay.debt.pct, expected);
    }
}

#[test]
fn a_partner_dying_during_an_audit_does_not_clear_the_surviving_collectors_drone() {
    let mut sim = volley();
    connect(&mut sim);
    assert!(sim.boss_arena.locked_ring_slot.is_some());
    let uid = sim.boss_uid.unwrap();
    push_enemy(
        &mut sim,
        EnemyId::Golem,
        Fixed::from_int(160),
        Fixed::from_int(124),
        Fixed::ZERO,
    );
    sim.reap_enemies();
    assert_eq!(sim.boss_uid, Some(uid));
    assert!(sim.boss_arena.locked_ring_slot.is_some());
    break_drone(&mut sim);
    assert!(sim.boss_arena.locked_ring_slot.is_none());
}

#[test]
fn closing_an_audit_cancels_only_the_collectors_pending_stamps() {
    let mut sim = volley();
    sim.spawn_boss_stamp_hazard(sim.player.x, sim.player.y, Fixed::ONE);
    let mut sim = resume(&sim);
    let uid = sim.boss_uid.unwrap();
    sim.enemies.iter_mut().find(|e| e.uid == uid).unwrap().hp = Fixed::ZERO;
    sim.reap_enemies();
    assert_eq!(sim.hazards.len(), 1);
    assert_eq!(sim.hazards[0].sky, Some(SkyKind::Calendar));
}

#[test]
fn collector_cards_replace_the_tyrants_blades_without_changing_his_own_attacks() {
    let mut sim = volley();
    for phase in [0, 2] {
        for (role, sky) in [
            (BossRole::DebtCollector, SkyKind::AuditStamp),
            (BossRole::Standard, SkyKind::Sword),
        ] {
            sim.enemies[0].phase = phase;
            sim.enemies[0].boss_role = role;
            sim.hazards.clear();
            sim.spell_cd[0] = Fixed::ZERO;
            sim.boss_spell(0);
            let expected = if role == BossRole::DebtCollector {
                if phase == 0 { 1 } else { 3 }
            } else if phase == 0 {
                4
            } else {
                5
            };
            assert_eq!(sim.hazards.len(), expected);
            assert!(sim.hazards.iter().all(|h| h.sky == Some(sky)));
            if role == BossRole::DebtCollector {
                assert!(
                    sim.projectiles
                        .iter()
                        .any(|p| !p.from_player && p.style == ProjStyle::InterestChain),
                    "DebtCollector DebtAudit must sweep golden InterestChain projectiles"
                );
            }
        }
    }
}

fn locked_with_drone_ahead(offset: i32) -> Sim {
    let mut sim = volley();
    connect(&mut sim);
    assert_eq!(sim.boss_arena.locked_ring_slot, Some(0));
    sim.projectiles.clear();
    let drone = sim
        .boss_arena
        .nodes
        .iter_mut()
        .find(|n| n.active && n.kind == BossNodeKind::BillDrone)
        .unwrap();
    drone.x = sim.player.x + Fixed::from_int(offset);
    drone.y = sim.player.y;
    sim
}

#[test]
fn a_dash_but_not_a_walk_breaks_a_drone_with_the_only_slot_locked() {
    let mut sim = locked_with_drone_ahead(54);
    let right = MoveInput {
        x: Fixed::ONE,
        y: Fixed::ZERO,
    };
    let mut walking = resume(&sim);
    for _ in 0..12 {
        walking.update_player(FIXED_DT, right);
    }
    assert_eq!(walking.boss_arena.locked_ring_slot, Some(0));
    assert!(sim.trigger_dash(right));
    for _ in 0..12 {
        sim.update_player(FIXED_DT, right);
    }
    assert_eq!(sim.boss_arena.locked_ring_slot, None);
    assert_eq!(sim.enemies[0].posture, Fixed::from_int(35));
    assert!(
        !sim.boss_arena
            .nodes
            .iter()
            .any(|n| n.active && n.kind == BossNodeKind::BillDrone)
    );
}

#[test]
fn auto_targets_the_drone_during_a_lock_but_manual_aim_still_wins() {
    let mut sim = locked_with_drone_ahead(120);
    sim.enemies[0].x = sim.player.x;
    sim.enemies[0].y = sim.player.y + Fixed::from_int(90);
    assert!(sim.grant_weapon(WeaponId::ShortArrow, 1));
    let mut manual = resume(&sim);
    manual.active.aim_mode = AimMode::Manual;
    manual.set_manual_aim(manual.player.x, manual.player.y + Fixed::from_int(200));
    manual.update_weapons(FIXED_DT, AimInput::Free);
    assert!(manual.weapons[1].aim > Fixed::ONE);
    let mut normal = resume(&sim);
    break_drone(&mut normal);
    normal.update_weapons(FIXED_DT, AimInput::Free);
    assert!(normal.weapons[1].aim > Fixed::ONE);
    let drone = sim
        .boss_arena
        .nodes
        .iter_mut()
        .find(|n| n.active && n.kind == BossNodeKind::BillDrone)
        .unwrap();
    drone.hp = Fixed::ONE;
    sim.update_weapons(FIXED_DT, AimInput::Free);
    assert!(sim.weapons[1].aim.abs() < Fixed::from_ratio(1, 100));
    for _ in 0..30 {
        sim.update_projectiles(FIXED_DT, AimInput::Free);
    }
    assert!(sim.boss_arena.locked_ring_slot.is_none());
}

#[test]
fn drone_assist_obeys_range_focus_and_blocking_tiles_in_both_directions() {
    let mut sim = locked_with_drone_ahead(140);
    let base = Fixed::from_int(100);
    let far = Fixed::from_int(130);
    assert!(sim.chain_target(base, far).is_none());
    sim.in_third_person = true;
    sim.cam_yaw_rad = Fixed::ZERO;
    assert!(sim.chain_target(base, far).is_some());
    sim.cam_yaw_rad = Fixed::PI;
    assert!(sim.chain_target(base, far).is_none());
    sim.tower.active = true;
    let f = Fixed::from_int;
    sim.player.x = f(120);
    sim.player.y = f(120);
    let drone = sim
        .boss_arena
        .nodes
        .iter_mut()
        .find(|n| n.active && n.kind == BossNodeKind::BillDrone)
        .unwrap();
    drone.x = f(280);
    drone.y = f(120);
    let reach = f(230);
    for kind in [
        TileKind::WallGlass,
        TileKind::WallSolid,
        TileKind::DoorVault,
    ] {
        sim.tower.set_tile(2, 1, kind);
        assert!(sim.chain_target(reach, reach).is_none());
        assert!(!sim.tower.shot_path_clear(f(280), f(120), f(120), f(120)));
        // Clips the top-right corner of (2, 1) for under two units.
        assert!(!sim.tower.shot_path_clear(f(120), f(119), f(200), f(199)));
        assert!(!sim.tower.shot_path_clear(f(200), f(199), f(120), f(119)));
        assert!(sim.tower.shot_path_clear(f(120), f(120), f(120), f(280)));
    }
    sim.tower.set_tile(2, 1, TileKind::DoorOpen);
    assert!(sim.chain_target(reach, reach).is_some());
}
