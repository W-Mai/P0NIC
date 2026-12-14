use super::*;
fn split() -> Sim {
    let mut s = Sim::new(cfg(WeaponId::Missile));
    s.spawn_enemy(
        EnemyId::MergeHell,
        Fixed::from_int(700),
        Fixed::from_int(450),
        false,
    );
    s.apply_direct_damage(0, Fixed::from_int(100_000), false, None);
    assert_eq!(s.merge_pair(), Some([0, 1]));
    for e in &mut s.enemies {
        e.phase_invuln = Fixed::ZERO;
    }
    s
}

#[test]
fn incoming_and_head_share_a_resumable_five_second_gate_in_either_order() {
    for first in [0, 1] {
        let mut s = split();
        let second = 1 - first;
        s.apply_direct_damage(first, Fixed::from_int(100_000), false, None);
        s.sync_branches(FIXED_DT);
        assert_eq!(s.enemies[first].phase, 1);
        assert_eq!(s.enemies[first].branch_percent(), 0);
        assert_eq!(s.boss_arena.merge_rebase_timer, Fixed::from_int(5));
        let down = s.enemies[first];
        assert_eq!(
            s.nearest_enemy(down.x, down.y, Fixed::from_int(500)),
            Some(second)
        );
        assert_eq!(
            s.max_hp_enemy(down.x, down.y, Fixed::from_int(500)),
            Some(second)
        );
        let mut save = Vec::new();
        assert!(s.save_checkpoint(&mut save));
        let mut s = Sim::load_checkpoint(&save).unwrap();
        s.sync_branches(Fixed::from_int(4));
        s.apply_direct_damage(second, Fixed::from_int(100_000), false, None);
        s.sync_branches(Fixed::ONE);
        s.reap_enemies();
        assert_eq!(s.enemies.len(), 1);
        let boss = s.enemies[0];
        assert_eq!(boss.phase, 2);
        assert_eq!(boss.boss_role, BossRole::Standard);
        assert_eq!(boss.hp, boss.merge_floor());
        assert_eq!(s.boss_uid, Some(boss.uid));
        assert_eq!(boss.stagger_timer, BOSS_STAGGER_DURATION);
        assert_eq!(s.kills, 0);
        assert!(
            !s.drain_events()
                .any(|e| matches!(e, SimEvent::EnemyKilled { .. }))
        );
        s.apply_direct_damage(0, Fixed::from_int(100_000), false, None);
        s.reap_enemies();
        assert_eq!(s.kills, 1);
        assert!(s.enemies.is_empty());
    }
}

#[test]
fn rebase_only_restores_the_waiting_side_and_burn_cannot_skip_sync() {
    let mut s = split();
    let initial = s.enemies[0].hp;
    s.enemies[1].burn = Fixed::ONE;
    s.enemies[1].burn_dps = Fixed::from_int(200_000);
    s.update_enemies(FIXED_DT);
    s.sync_branches(FIXED_DT);
    let down = s.enemies[1];
    assert!(down.merge_frozen());
    assert_eq!(down.hp, down.merge_floor());
    s.sync_branches(Fixed::from_int(5));
    assert!(!s.enemies[1].merge_frozen());
    assert_eq!(s.enemies[0].hp, initial);
    assert_eq!(s.boss_arena.merge_rebase_timer, Fixed::ZERO);
    for i in 0..2 {
        s.apply_direct_damage(i, Fixed::from_int(100_000), false, None);
    }
    s.sync_branches(FIXED_DT);
    s.reap_enemies();
    assert_eq!(s.enemies.len(), 1);
    assert_eq!(s.enemies[0].phase, 2);
}

#[test]
fn support_columns_take_over_real_footprints_and_unconverted_columns_stop_lasers() {
    let mut s = Sim::new_with_mode(cfg(WeaponId::Missile), RunMode::Tower);
    s.tower.current_room = 6;
    let (cx, cy) = s.tower.rooms[6].center_world();
    let prop = *s
        .world_props
        .props
        .iter()
        .find(|p| p.active && p.kind == PropKind::StonePillar && p.room_id == 6)
        .unwrap();
    assert_eq!(
        s.laser_occluded_length(
            prop.x - Fixed::from_int(100),
            prop.y,
            Fixed::ZERO,
            Fixed::from_int(220)
        ),
        Fixed::from_int(100)
    );
    s.spawn_enemy(EnemyId::Butcher, cx, cy, false);
    s.on_boss_phase_enter(0, 1);
    assert!(
        !s.world_props
            .props
            .iter()
            .any(|p| p.active && p.kind == PropKind::StonePillar && p.room_id == 6)
    );
    let mut supports = s
        .boss_arena
        .nodes
        .iter()
        .filter(|n| n.active && n.kind == BossNodeKind::SupportPillar);
    assert_eq!(supports.clone().count(), 4);
    assert!(supports.any(|n| n.x == prop.x && n.y == prop.y));
    s.enemies[0].state = AiState::Dash;
    s.enemies[0].x = prop.x;
    s.enemies[0].y = prop.y;
    s.update_boss_arena(FIXED_DT);
    assert!(s.enemies[0].stagger_timer > Fixed::ZERO);
    assert_eq!(
        s.boss_arena
            .nodes
            .iter()
            .filter(|n| n.active && n.kind == BossNodeKind::SupportPillar)
            .count(),
        3
    );
}

#[test]
fn an_old_split_with_only_one_phase_three_branch_is_finishable() {
    for old in [0, 1] {
        let mut s = split();
        s.enemies[old].phase = 2;
        s.enemies[old].hp = s.enemies[old].merge_floor() - Fixed::ONE;
        s.sync_branches(FIXED_DT);
        s.reap_enemies();
        assert_eq!(s.enemies.len(), 1);
        assert!(s.enemies[0].targetable());
        assert_eq!(s.enemies[0].phase, 2);
        assert_eq!(s.boss_uid, Some(s.enemies[0].uid));
        assert_eq!(s.kills, 0);
    }
}

#[test]
fn tap_beats_auto_for_melee_and_ranged_then_expires_or_cancels() {
    use super::super::focus::Target;
    for w in [WeaponId::ShortArrow, WeaponId::ShortClub] {
        let mut s = Sim::new(cfg(w));
        let f = Fixed::from_int;
        let (x, y) = (s.player.x, s.player.y);
        s.spawn_enemy(EnemyId::Runner, x - f(25), y, false);
        let uid = s.spawn_enemy(EnemyId::Runner, x + f(38), y, false);
        assert!(s.focus_on(Target::Enemy(uid)));
        s.weapons[0].cooldown = Fixed::ZERO;
        s.update_weapons(FIXED_DT, false);
        assert!(s.weapons[0].aim.abs() < Fixed::HALF);
        s.enemies.swap_remove(0);
        assert_eq!(s.focus_spot().unwrap().x, s.enemies[0].x);
        s.enemies.clear();
        assert!(s.focus_spot().is_none());
        s.boss_arena.nodes[1] = BossNode {
            active: true,
            kind: BossNodeKind::GoldStickyNote,
            x,
            y: y + f(34),
            radius: f(15),
            hp: f(90),
            max_hp: f(90),
            ..BossNode::default()
        };
        let mark = s.candidates().next().unwrap();
        assert!(s.focus_on(mark));
        assert_eq!(s.focus_in_range(f(10), f(10)), None);
        s.weapons[0].cooldown = Fixed::ZERO;
        s.update_weapons(FIXED_DT, false);
        assert!(s.weapons[0].aim > Fixed::ONE);
        if w == WeaponId::ShortClub {
            assert!(s.boss_arena.nodes[1].hp < f(90));
        }
        s.time += f(3);
        assert!(s.focus_spot().is_none());
        assert!(s.focus_on(mark));
        s.boss_arena.nodes[1].x += f(1);
        assert!(s.focus_spot().is_none());
        s.boss_arena.nodes[1].x = x;
        assert!(s.focus_on(mark));
        assert!(s.trigger_dash(MoveInput {
            x: Fixed::ONE,
            y: Fixed::ZERO
        }));
        assert!(s.focus_spot().is_none());
        assert_eq!(s.active.aim_mode, AimMode::Auto);
    }
}

#[test]
fn cannot_focus_the_shopkeeper_or_a_waiting_branch() {
    use super::super::focus::Target;
    let mut s = split();
    s.enemies[1].hp = s.enemies[1].merge_floor();
    assert!(!s.focus_on(Target::Enemy(s.enemies[1].uid)));
    let (x, y) = (s.player.x, s.player.y);
    assert!(s.spawn_prop(PropKind::Shopkeeper, x, y, 0));
    assert!(!s.focus_on(Target::Prop(0, PropKind::Shopkeeper, x, y)));
    assert!(s.candidates().all(|t| matches!(t, Target::Enemy(_))));
}
