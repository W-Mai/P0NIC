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
    s.enemies[1].hp = s.enemies[1].merge_floor() + Fixed::ONE;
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
        s.update_weapons(FIXED_DT, AimInput::Free);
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
        s.update_weapons(FIXED_DT, AimInput::Free);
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

fn boss_room(id: EnemyId) -> Sim {
    let mut s = Sim::new(cfg(WeaponId::ShortArrow));
    s.spawn_enemy(id, Fixed::from_int(600), Fixed::from_int(450), false);
    s.enemies[0].phase = 1;
    s.on_boss_phase_enter(0, 1);
    s
}

#[test]
fn gold_follows_locks_once_and_the_player_can_bait_or_miss_it_after_reload() {
    let f = Fixed::from_int;
    let mut s = boss_room(EnemyId::ScopeCreep);
    s.boss_arena.gimmick_timer = f(8);
    s.spawn_boss_node(BossNode {
        kind: BossNodeKind::StickyNote,
        active: true,
        x: f(225),
        y: f(100),
        hp: f(30),
        max_hp: f(30),
        ..BossNode::default()
    });
    assert_eq!(s.counter_hint(), Some(CounterHint::Lead));
    s.cinematic = true;
    s.update_boss_arena(f(3));
    assert_eq!(s.following_stamp().unwrap().1.timer, counter::FOLLOW);
    s.cinematic = false;
    s.update_boss_arena(f(1));
    let mut bytes = Vec::new();
    assert!(s.save_checkpoint(&mut bytes));
    for hit in [false, true] {
        let mut s = Sim::load_checkpoint(&bytes).unwrap();
        let n = *s.following_stamp().unwrap().1;
        s.player.x = n.x + if hit { f(10) } else { f(120) };
        s.player.y = n.y;
        s.player.vy = f(200);
        s.boss_intercept(0);
        assert!(s.hazards.is_empty());
        s.update_boss_arena(counter::FOLLOW - f(1));
        assert_eq!(
            s.drain_events()
                .filter(|e| matches!(e, SimEvent::StampLocked))
                .count(),
            1
        );
        assert_eq!(s.hazards.len(), 1);
        assert_eq!(s.counter_hint(), Some(CounterHint::Dodge));
        let aim = s.hazards[0];
        assert_eq!(aim.x, s.player.x);
        s.player.x = f(1300);
        s.update_hazards(Fixed::HALF);
        assert_eq!(s.hazards[0].x, aim.x);
        let hp = s.enemies[0].hp;
        s.update_hazards(Fixed::HALF);
        assert_eq!(s.damage_taken, f(0));
        assert_eq!(s.enemies[0].hp < hp, hit);
        assert_eq!(
            s.boss_arena
                .nodes
                .iter()
                .any(|n| n.active && n.kind == BossNodeKind::StickyNote),
            !hit
        );
        assert!(s.following_stamp().is_none());
        s.update_boss_arena(f(3));
        assert!(s.hazards.is_empty());
        assert_eq!(
            s.drain_events().any(|e| matches!(e, SimEvent::Countered)),
            hit
        );
    }
}

#[test]
fn strike_hits_eggs_cooler_and_the_approval_zone_without_hitting_the_protected_player() {
    let f = Fixed::from_int;
    for (id, kind) in [
        (EnemyId::Brood, BossNodeKind::BugEgg),
        (EnemyId::TheBurnout, BossNodeKind::CryoCooler),
        (EnemyId::Tyrant, BossNodeKind::ApprovalZone),
    ] {
        let mut s = boss_room(id);
        if id == EnemyId::Brood {
            s.spawn_boss_node(BossNode {
                kind,
                active: true,
                x: f(580),
                y: f(300),
                hp: f(60),
                max_hp: f(60),
                timer: f(4),
                ..BossNode::default()
            });
        }
        let n = *s
            .boss_arena
            .nodes
            .iter()
            .find(|n| n.active && n.kind == kind)
            .unwrap();
        if id == EnemyId::Tyrant {
            s.player.x = n.x;
            s.player.y = n.y;
        }
        let h = Hazard {
            x: n.x,
            y: n.y,
            radius: f(56),
            delay: Fixed::HALF,
            total: Fixed::HALF,
            damage: f(10),
            kind: HazardKind::Intercept(s.enemies[0].uid),
            sky: None,
            palm: false,
        };
        s.hazards.push(h);
        s.update_hazards(Fixed::HALF);
        assert_eq!(s.damage_taken, f(0));
        assert!(
            !s.boss_arena
                .nodes
                .iter()
                .any(|v| v.active && v.kind == kind)
        );
        if id == EnemyId::TheBurnout {
            assert!(s.enemies[0].stagger_timer > f(0));
            assert!(
                s.world_props
                    .patches
                    .iter()
                    .any(|p| p.active && p.kind == SurfaceKind::SteamMist)
            );
        } else {
            assert!(s.enemies[0].posture > f(0));
        }
    }
}

#[test]
fn counter_is_owned_by_the_original_caster_and_cannot_double_fire() {
    let mut s = boss_room(EnemyId::ScopeCreep);
    s.spawn_debt_collector();
    let (x, y) = (s.enemies[0].x, s.enemies[0].y);
    assert_ne!(s.boss_uid, Some(s.enemies[0].uid));
    let n = *s.following_stamp().unwrap().1;
    s.player.x = n.x;
    s.player.y = n.y;
    s.guide_stamp(counter::FOLLOW);
    s.player.x = x - Fixed::from_int(100);
    s.player.y = y;
    let hp = s.enemies[1].hp;
    s.update_hazards(counter::IMPACT);
    assert_eq!(s.enemies[1].hp, hp);
    assert!(s.enemies[0].hp < s.enemies[0].max_hp);
    assert!(s.enemies[0].posture > Fixed::ZERO);
    s.guide_stamp(counter::FOLLOW);
    assert!(
        !s.hazards
            .iter()
            .any(|h| matches!(h.kind, HazardKind::Intercept(_)))
    );
}

#[test]
fn a_kill_explosion_at_the_end_of_a_tick_starts_the_branch_clock_immediately() {
    for freeze_other in [false, true] {
        let mut s = split();
        s.weapons[0].cooldown = Fixed::from_int(30);
        s.items.push(ItemInst {
            def: ItemId::ShitMountain,
            tier: 1,
        });
        s.enemies[1].hp = s.enemies[1].merge_floor() + Fixed::ONE;
        let (x, y) = (s.enemies[1].x, s.enemies[1].y);
        s.spawn_enemy(EnemyId::Chaser, x, y, false);
        s.enemies[2].hp = Fixed::ZERO;
        if freeze_other {
            s.enemies[0].hp = s.enemies[0].merge_floor();
            s.boss_arena.merge_rebase_timer = FIXED_DT;
        }
        s.step(
            FIXED_DT,
            MoveInput {
                x: Fixed::ZERO,
                y: Fixed::ZERO,
            },
        );
        assert_eq!(s.kills, 1);
        if freeze_other {
            assert_eq!(s.enemies.len(), 1);
            assert_eq!(s.enemies[0].phase, 2);
            assert!(s.enemies[0].stagger_timer > Fixed::ZERO);
        } else {
            assert!(s.enemies[1].merge_frozen());
            assert_eq!(s.boss_arena.merge_rebase_timer, Fixed::from_int(5));
        }
    }
}

#[test]
fn bot_uses_visible_cover_and_sidesteps_only_live_incoming_crossings() {
    let mut s = Sim::new(cfg(WeaponId::Missile));
    let f = Fixed::from_int;
    let (x, y) = (s.player.x, s.player.y);
    s.player.invuln = Fixed::ZERO;
    let still = bot_move(&s);
    assert_eq!((still.x, still.y), (Fixed::ZERO, Fixed::ZERO));
    s.spawn_enemy_shot(x - f(50), y, Fixed::ZERO, f(260), f(2), ProjStyle::BossOrb);
    assert_ne!(bot_move(&s).y, Fixed::ZERO);
    s.projectiles[0].delay = Fixed::ONE;
    assert_eq!(bot_move(&s), still);
    s.projectiles[0].delay = Fixed::ZERO;
    s.projectiles[0].vx = -f(260);
    assert_eq!(bot_move(&s), still);
    s.projectiles.clear();
    s.boss_arena.laser = BossLaser {
        active: true,
        origin_x: x - f(320),
        origin_y: y + f(70),
        length: f(900),
        angle: Fixed::ZERO,
        ..Default::default()
    };
    s.spawn_boss_node(BossNode {
        active: true,
        kind: BossNodeKind::StonePillar,
        x: x - f(110),
        y: y + f(70),
        radius: f(34),
        ..Default::default()
    });
    assert!(bot_move(&s).y > Fixed::ZERO);
    s.player.y = y + f(70);
    assert_eq!(bot_move(&s), still);

    s.boss_arena.laser.active = false;
    s.player.y = y;
    s.spawn_enemy(EnemyId::Butcher, x - f(145), y, false);
    s.enemies[0].state = AiState::Windup;
    s.enemies[0].dash_x = Fixed::ONE;
    assert_ne!(bot_move(&s).y, Fixed::ZERO);
}

#[test]
fn co_boss_deaths_retire_only_their_own_mechanics_in_any_order() {
    let f = Fixed::from_int;
    for first in [EnemyId::Butcher, EnemyId::ScopeCreep] {
        let mut s = boss_room(EnemyId::ScopeCreep);
        s.spawn_enemy(EnemyId::Butcher, f(900), f(600), false);
        s.enemies[1].phase = 1;
        s.on_boss_phase_enter(1, 1);
        let collector = s.spawn_debt_collector();
        s.enemies
            .iter_mut()
            .find(|e| e.uid == collector)
            .unwrap()
            .hp = Fixed::ZERO;
        s.reap_enemies();
        assert!(s.following_stamp().is_some());
        let supports = |s: &Sim| {
            s.boss_arena
                .nodes
                .iter()
                .filter(|n| n.active && n.kind == BossNodeKind::SupportPillar)
                .count()
        };
        assert_eq!(supports(&s), 4);
        s.enemies.iter_mut().find(|e| e.kind == first).unwrap().hp = Fixed::ZERO;
        s.reap_enemies();
        assert_eq!(s.following_stamp().is_some(), first == EnemyId::Butcher);
        assert_eq!(
            supports(&s),
            if first == EnemyId::ScopeCreep { 4 } else { 0 }
        );
        s.enemies[0].hp = Fixed::ZERO;
        s.reap_enemies();
        assert!(!s.boss_arena.nodes.iter().any(|n| n.active));
    }
}

#[test]
fn a_sweep_follows_its_caster_through_hud_handoffs_reload_and_other_boss_staggers() {
    let f = Fixed::from_int;
    let mut s = boss_room(EnemyId::TheDeadline);
    s.spawn_enemy(EnemyId::Golem, f(975), f(735), false);
    s.enemies[1].phase = 1;
    s.on_boss_phase_enter(1, 1);
    s.spawn_debt_collector();
    let mut save = Vec::new();
    assert!(s.save_checkpoint(&mut save));
    let mut s = Sim::load_checkpoint(&save).unwrap();
    s.enemies[1].x += f(18);
    s.update_boss_arena(FIXED_DT);
    assert_eq!(s.boss_arena.laser.origin_x, s.enemies[1].x);
    s.trigger_boss_stagger(0, Fixed::ONE);
    assert!(s.boss_arena.laser.active);
    s.enemies[1].hp = Fixed::ZERO;
    s.reap_enemies();
    assert!(!s.boss_arena.laser.active);
    assert!(
        s.boss_arena
            .nodes
            .iter()
            .any(|n| n.active && n.kind == BossNodeKind::AlarmNode)
    );
    assert!(
        !s.boss_arena
            .nodes
            .iter()
            .any(|n| n.active && n.kind == BossNodeKind::StonePillar)
    );
}

#[test]
fn a_collectors_bar_never_redirects_db_shard_damage_or_dismisses_tyrants_phantoms() {
    let f = Fixed::from_int;
    let mut s = Sim::new(cfg(WeaponId::ShortArrow));
    s.spawn_legacy_monolith(f(200), f(700));
    s.spawn_debt_collector();
    let shard = s
        .boss_arena
        .nodes
        .iter_mut()
        .find(|n| n.active && n.kind == BossNodeKind::DbShard)
        .unwrap();
    shard.active = false;
    let (x, y) = (shard.x, shard.y);
    s.on_boss_node_destroyed(BossNodeKind::DbShard, x, y);
    assert!(s.enemies[0].hp < s.enemies[0].max_hp);
    assert_eq!(s.enemies[1].hp, s.enemies[1].max_hp);
    let mut s = boss_room(EnemyId::Tyrant);
    s.boss_arena.defeated_mask = (1 << 1) | (1 << 6);
    s.on_boss_phase_enter(0, 2);
    let uid = s.spawn_debt_collector();
    s.enemies.iter_mut().find(|e| e.uid == uid).unwrap().hp = Fixed::ZERO;
    s.reap_enemies();
    assert_eq!(
        s.enemies
            .iter()
            .filter(|e| e.alive && e.hp > Fixed::ZERO && e.boss_role == BossRole::Phantom)
            .count(),
        2
    );
}

#[test]
fn bot_commits_to_reachable_approval_and_leaves_a_crowded_classic_corner() {
    let f = Fixed::from_int;
    let mut s = Sim::new(cfg(WeaponId::Missile));
    let (x, y) = (s.player.x, s.player.y);
    push_enemy(&mut s, EnemyId::TheDeadline, x - f(205), y, f(950));
    s.boss_arena.laser_uid = Some(s.enemies[0].uid);
    s.boss_arena.laser = BossLaser {
        active: true,
        origin_x: x - f(205),
        origin_y: y,
        length: f(860),
        width: f(20),
        charge_timer: f(1),
        ..Default::default()
    };
    s.spawn_boss_node(BossNode {
        active: true,
        kind: BossNodeKind::ApprovalZone,
        x: x - f(105),
        y,
        radius: f(74),
        timer: f(5),
        ..Default::default()
    });
    assert!(bot_move(&s).x < Fixed::ZERO);
    let mut s = Sim::new(cfg(WeaponId::ShortArrow));
    let edge = s.player.radius;
    s.player.x = ARENA_W - edge;
    s.player.y = edge;
    let (x, y) = (s.player.x, s.player.y);
    for _ in 0..3 {
        push_enemy(&mut s, EnemyId::Brood, x - f(85), y + f(60), f(550));
    }
    let step = bot_move(&s);
    assert!(step.x <= Fixed::ZERO && step.y >= Fixed::ZERO);
    assert!(step.x.abs() + step.y > Fixed::HALF);
}

#[test]
fn boss_charge_covers_real_distance_emits_event_and_stops_at_walls() {
    let f = Fixed::from_int;
    let mut s = Sim::new(cfg(WeaponId::Missile));
    s.weapons.clear();
    s.player.x = f(920);
    s.player.y = f(500);
    s.player.invuln = f(10);
    s.spawn_enemy(EnemyId::Golem, f(600), f(500), false);
    s.enemies[0].state = AiState::Chase;
    s.enemies[0].attack_cd = Fixed::ZERO;
    s.spell_cd[0] = f(10);

    // Tick once: Golem locks onto player at 320u range and starts charge windup.
    s.update_enemies(FIXED_DT);
    assert_eq!(s.enemies[0].state, AiState::Windup);
    assert!(s.enemies[0].dash_x > Fixed::from_ratio(9, 10));
    let start_x = s.enemies[0].x;
    assert!(s.boss_charge_reach(&s.enemies[0]) >= f(220));

    // Step through windup and full dash duration.
    let mut saw_charge = false;
    for _ in 0..76 {
        s.update_enemies(FIXED_DT);
        if s.drain_events()
            .any(|ev| matches!(ev, SimEvent::BossCharge { .. }))
        {
            saw_charge = true;
        }
    }
    assert!(saw_charge, "BossCharge event must fire on windup -> dash");
    let traveled = s.enemies[0].x - start_x;
    assert!(
        traveled >= f(220),
        "boss bull-rush charge should cover real distance, got {traveled:?}"
    );
    assert_eq!(s.enemies[0].state, AiState::Recover);

    // In a Tower boss room, slamming into a solid wall stops cleanly into Recover.
    let mut t = Sim::new_with_mode(cfg(WeaponId::Missile), RunMode::Tower);
    t.tower.current_room = 6;
    t.tower.active_combat_room = Some(6);
    let (rx0, ry0, rw, rh) = t.boss_arena_rect();
    let near_wall_x = rx0 + rw - f(72);
    let mid_y = ry0 + rh * Fixed::HALF;
    t.player.x = rx0 + f(120);
    t.player.y = mid_y;
    t.spawn_enemy(EnemyId::Butcher, near_wall_x, mid_y, false);
    t.enemies[0].state = AiState::Dash;
    t.enemies[0].state_time = Fixed::from_ratio(1, 5);
    t.enemies[0].dash_x = Fixed::ONE;
    t.enemies[0].dash_y = Fixed::ZERO;
    for _ in 0..10 {
        t.update_enemies(FIXED_DT);
    }
    assert_eq!(
        t.enemies[0].state,
        AiState::Recover,
        "slamming into solid wall should end dash cleanly"
    );
    assert!(t.tower.fits(
        t.enemies[0].x,
        t.enemies[0].y,
        t.enemies[0].radius,
        t.enemies[0].mobility()
    ));
}

#[test]
fn boss_blink_telegraphs_safe_rift_warps_and_roundtrips_checkpoint() {
    let f = Fixed::from_int;
    let mut s = Sim::new_with_mode(cfg(WeaponId::Missile), RunMode::Tower);
    s.tower.current_room = 6;
    s.tower.active_combat_room = Some(6);
    let (cx, cy) = s.tower.rooms[6].center_world();
    s.player.x = cx - f(120);
    s.player.y = cy;
    s.player.vx = f(240);
    s.player.vy = Fixed::ZERO;
    s.player.invuln = Fixed::ZERO;
    s.spawn_enemy(EnemyId::MergeHell, cx + f(180), cy, false);
    s.enemies[0].state = AiState::Chase;
    s.enemies[0].attack_cd = Fixed::ZERO;
    s.spell_cd[0] = f(10);

    assert!(
        s.try_start_boss_blink(0),
        "MergeHell should find a valid blink rift"
    );
    assert_eq!(s.enemies[0].state, AiState::Blink);
    let (dst_x, dst_y) = (s.enemies[0].dash_x, s.enemies[0].dash_y);
    let er = s.enemies[0].radius;
    assert!(
        dist(dst_x, dst_y, s.player.x, s.player.y) >= er + s.player.radius + f(55),
        "blink rift must preserve a fair no-telefrag margin around player"
    );
    assert!(
        dist(dst_x, dst_y, s.enemies[0].x, s.enemies[0].y) >= f(125),
        "blink must cover meaningful distance"
    );
    assert!(
        s.tower.fits(dst_x, dst_y, er, s.enemies[0].mobility()),
        "blink destination must stay on walkable room floor"
    );

    // Bot actively steers away when standing near a telegraphed blink landing rift.
    s.player.x = dst_x - f(30);
    s.player.y = dst_y;
    assert!(
        bot_move(&s).x < Fixed::ZERO,
        "bot should steer away from telegraphed blink landing rift"
    );
    s.player.x = cx - f(120);
    s.player.y = cy;

    // Checkpoint roundtrip preserves AiState::Blink and target coordinates cleanly.
    let mut bytes = Vec::new();
    assert!(s.save_checkpoint(&mut bytes));
    let mut loaded = Sim::load_checkpoint(&bytes).expect("blink checkpoint loads");
    assert_eq!(loaded.enemies[0].state, AiState::Blink);
    assert_eq!(
        (loaded.enemies[0].dash_x, loaded.enemies[0].dash_y),
        (dst_x, dst_y)
    );

    // Step past blink windup: boss teleports to rift, emits BossBlink, and fires arrival fan.
    let mut saw_blink = false;
    for _ in 0..40 {
        loaded.update_enemies(FIXED_DT);
        if loaded
            .drain_events()
            .any(|ev| matches!(ev, SimEvent::BossBlink { .. }))
        {
            saw_blink = true;
            break;
        }
    }
    assert!(saw_blink, "BossBlink event must fire on teleport arrival");
    assert_eq!((loaded.enemies[0].x, loaded.enemies[0].y), (dst_x, dst_y));
    assert_eq!(loaded.enemies[0].state, AiState::Recover);
    assert!(
        loaded.projectiles.iter().any(|p| !p.from_player),
        "blink arrival should fire a follow-up volley"
    );
}
