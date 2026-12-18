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
            prop_ambush: false,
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

#[test]
fn butcher_p2_executes_real_three_hit_charge_combo_pillar_cancel_and_p3_cross_cleaver() {
    let f = Fixed::from_int;
    let mut s = Sim::new(cfg(WeaponId::Missile));
    s.weapons.clear();
    s.player.x = f(920);
    s.player.y = f(500);
    s.player.invuln = f(30);
    let uid = s.spawn_enemy(EnemyId::Butcher, f(500), f(500), false);
    let bi = s.enemies.iter().position(|e| e.uid == uid).unwrap();
    s.enemies[bi].phase = 1;
    s.on_boss_phase_enter(bi, 1);
    // Clear support pillars for the open-floor 3-hit combo endurance test.
    for n in &mut s.boss_arena.nodes {
        n.active = false;
    }
    s.enemies[bi].state = AiState::Chase;
    s.enemies[bi].attack_cd = Fixed::ZERO;
    s.spell_cd[bi] = f(30);

    let mut charge_events = 0u32;
    let mut saw_step_1 = false;
    let mut saw_step_2 = false;
    let mut saw_step_3 = false;
    let mut checkpoint_verified = false;
    for _ in 0..320 {
        s.update_enemies(FIXED_DT);
        if let Some((step, total)) = s.enemies[0].charge_step() {
            assert_eq!(total, 3);
            match step {
                1 => saw_step_1 = true,
                2 => {
                    saw_step_2 = true;
                    if !checkpoint_verified {
                        let mut save = Vec::new();
                        assert!(s.save_checkpoint(&mut save));
                        let loaded = Sim::load_checkpoint(&save).expect("v14 combo checkpoint");
                        assert_eq!(loaded.enemies[0].charge_step(), Some((2, 3)));
                        checkpoint_verified = true;
                    }
                }
                3 => saw_step_3 = true,
                _ => panic!("unexpected charge step {step}"),
            }
        }
        let mut charged_now = false;
        for ev in s.drain_events() {
            if matches!(ev, SimEvent::BossCharge { .. }) {
                charge_events += 1;
                charged_now = true;
            }
        }
        if charged_now {
            // Keep player within aggro distance for the next re-aim pivot.
            s.player.x = (s.enemies[0].x + f(240)).clamp(f(120), f(1480));
            s.player.y = (s.enemies[0].y + f(120)).clamp(f(120), f(880));
        }
        if charge_events >= 3 && s.enemies[0].state == AiState::Recover {
            break;
        }
    }
    assert_eq!(
        charge_events, 3,
        "Butcher P2 Pillar Rampage must chain 3 consecutive charges"
    );
    assert!(saw_step_1 && saw_step_2 && saw_step_3 && checkpoint_verified);
    assert_eq!(s.enemies[0].charge_combo, 0);
    assert_eq!(s.enemies[0].charge_total, 0);

    // Crashing into a yellow SupportPillar mid-combo cancels remaining dashes and staggers Butcher.
    s.enemies[0].x = f(500);
    s.enemies[0].y = f(500);
    s.enemies[0].state = AiState::Dash;
    s.enemies[0].state_time = Fixed::from_ratio(1, 10);
    s.enemies[0].dash_x = Fixed::ONE;
    s.enemies[0].dash_y = Fixed::ZERO;
    s.enemies[0].charge_total = 3;
    s.enemies[0].charge_combo = 3;
    s.spawn_boss_node(BossNode {
        active: true,
        kind: BossNodeKind::SupportPillar,
        x: f(540),
        y: f(500),
        radius: f(30),
        hp: f(999),
        max_hp: f(999),
        timer: Fixed::ZERO,
        aux: Fixed::ZERO,
    });
    s.update_boss_arena(FIXED_DT);
    assert!(s.enemies[0].stagger_timer > Fixed::ZERO);
    assert_eq!(s.enemies[0].charge_combo, 0);
    assert_eq!(s.enemies[0].charge_total, 0);

    // P3 Cross Cleaver casts CrossSlash(Cleaver): 13 intersecting hazards across 2 arms.
    s.enemies[0].phase = 2;
    s.enemies[0].stagger_timer = Fixed::ZERO;
    s.hazards.clear();
    s.spell_cd[0] = Fixed::ZERO;
    s.boss_spell(0);
    assert_eq!(s.hazards.len(), 13);
    assert!(s.hazards.iter().all(|h| h.sky == Some(SkyKind::Cleaver)));
}

#[test]
fn prod_outage_p2_and_p3_clear_repaired_racks_and_never_softlock_blackout() {
    let f = Fixed::from_int;
    let mut s = Sim::new(cfg(WeaponId::Missile));
    let uid = s.spawn_enemy(EnemyId::ProdOutage, f(700), f(500), false);
    let bi = s.enemies.iter().position(|e| e.uid == uid).unwrap();
    // P1 blackout racks spawn and get repaired.
    s.boss_arena.gimmick_timer = Fixed::ZERO;
    s.update_boss_arena(FIXED_DT);
    assert!(s.boss_arena.blackout);
    assert_eq!(s.counter_hint(), Some(CounterHint::Repair));
    for n in &mut s.boss_arena.nodes {
        if n.active && n.kind == BossNodeKind::ServerRack {
            n.aux = Fixed::ONE;
        }
    }
    s.boss_arena.blackout = false;
    assert_eq!(
        s.counter_hint(),
        None,
        "fully repaired racks must clear the Repair HUD hint"
    );

    // Entering P2 must clear repaired racks, spawn 3 fresh burning racks, and restore counterplay!
    s.enemies[bi].phase = 1;
    s.on_boss_phase_enter(bi, 1);
    assert!(s.boss_arena.blackout);
    let unfixed_p2 = s
        .boss_arena
        .nodes
        .iter()
        .filter(|n| n.active && n.kind == BossNodeKind::ServerRack && n.aux < Fixed::ONE)
        .count();
    assert_eq!(unfixed_p2, 3, "P2 must always provide 3 repairable racks");
    assert_eq!(s.counter_hint(), Some(CounterHint::Repair));

    // Mark P2 racks repaired, then enter P3 Cascade Meltdown -> fresh racks + cascade rings!
    for n in &mut s.boss_arena.nodes {
        if n.active && n.kind == BossNodeKind::ServerRack {
            n.aux = Fixed::ONE;
        }
    }
    s.boss_arena.blackout = false;
    s.hazards.clear();
    s.enemies[bi].phase = 2;
    s.on_boss_phase_enter(bi, 2);
    assert!(s.boss_arena.blackout);
    let unfixed_p3 = s
        .boss_arena
        .nodes
        .iter()
        .filter(|n| n.active && n.kind == BossNodeKind::ServerRack && n.aux < Fixed::ONE)
        .count();
    assert_eq!(unfixed_p3, 3, "P3 Cascade Meltdown must re-ignite 3 racks");
    assert!(
        s.hazards
            .iter()
            .filter(|h| h.kind == HazardKind::BossRing)
            .count()
            >= 3,
        "P3 Cascade Meltdown must emit cascade shockwave rings"
    );
}

#[test]
fn golem_core_laser_sweeps_360_and_deadline_pendulum_oscillates_with_alarm_priority() {
    // 1. Golem P2 Core Meltdown laser sweeps >= 360° (2π) and P3 immediately shatters boulders.
    let mut g = boss_room(EnemyId::Golem);
    assert!(g.boss_arena.laser.active);
    let sweep_rad = g.boss_arena.laser.angular_vel * g.boss_arena.laser.active_timer;
    assert!(
        sweep_rad >= Fixed::PI * 2,
        "Golem Core Meltdown must sweep full 360°, got {sweep_rad:?} rad"
    );
    g.hazards.clear();
    g.enemies[0].phase = 2;
    g.on_boss_phase_enter(0, 2);
    assert!(
        g.hazards.iter().any(|h| h.kind == HazardKind::Slam),
        "Golem P3 Shatter Quake must burst boulder shatter shockwaves on entry"
    );
    let fresh_pillars = g
        .boss_arena
        .nodes
        .iter()
        .filter(|n| n.active && n.kind == BossNodeKind::StonePillar)
        .count();
    assert_eq!(fresh_pillars, 3, "Golem P3 must respawn fresh stone cover");

    // 2. TheDeadline P2 Midnight Clock oscillates mid-sweep & AlarmNode outranks ApprovalZone cue!
    let mut d = boss_room(EnemyId::TheDeadline);
    d.boss_arena.gimmick_timer = Fixed::ZERO;
    d.update_boss_arena(FIXED_DT);
    assert!(d.boss_arena.laser.active && d.boss_arena.laser.oscillate);
    assert_eq!(
        d.counter_hint(),
        Some(CounterHint::Alarm),
        "AlarmNode must outrank ApprovalZone on TheDeadline HUD"
    );
    let v0 = d.boss_arena.laser.angular_vel;
    let total_to_mid =
        d.boss_arena.laser.charge_timer + d.boss_arena.laser.half_time + FIXED_DT * 4;
    let steps = (total_to_mid / FIXED_DT).ceil().to_int();
    for _ in 0..steps {
        d.update_boss_arena(FIXED_DT);
    }
    assert_eq!(
        d.boss_arena.laser.angular_vel, -v0,
        "Midnight Clock pendulum laser must reverse direction at midpoint"
    );
}

#[test]
fn burnout_heat_and_coolzones_and_all_special_boss_cards_match_mechanics() {
    let f = Fixed::from_int;
    // 1. TheBurnout P1 CoolZone expires, P1 spell drops Embers, P3 heats faster than P1.
    let mut b = Sim::new(cfg(WeaponId::Missile));
    let uid = b.spawn_enemy(EnemyId::TheBurnout, f(700), f(500), false);
    let bi = b.enemies.iter().position(|e| e.uid == uid).unwrap();
    b.player.x = f(200);
    b.player.y = f(200);
    b.boss_spell(bi);
    assert!(b.hazards.iter().all(|h| h.sky == Some(SkyKind::Ember)));
    b.spawn_boss_node(BossNode {
        active: true,
        kind: BossNodeKind::CoolZone,
        x: f(900),
        y: f(500),
        radius: f(68),
        hp: Fixed::ONE,
        max_hp: Fixed::ONE,
        timer: Fixed::from_ratio(1, 2),
        aux: Fixed::ZERO,
    });
    for _ in 0..40 {
        b.update_boss_arena(FIXED_DT);
    }
    assert!(
        !b.boss_arena
            .nodes
            .iter()
            .any(|n| n.active && n.kind == BossNodeKind::CoolZone),
        "P1 CoolZone must expire and relocate instead of staying permanent"
    );
    b.boss_arena.heat_pct = Fixed::ZERO;
    b.update_boss_arena(Fixed::ONE);
    let p1_heat = b.boss_arena.heat_pct;
    b.enemies[bi].phase = 2;
    b.boss_arena.heat_pct = Fixed::ZERO;
    b.update_boss_arena(Fixed::ONE);
    assert!(
        b.boss_arena.heat_pct > p1_heat,
        "TheBurnout P3 Thermal Runaway must build heat faster than P1"
    );

    // 2. Every special boss role has 3 dedicated spell cards distinct from standard bosses.
    for phase in 0..3u8 {
        let nasdaq = crate::sim::encounter_card(BossRole::NasdaqBehemoth, EnemyId::Tyrant, phase)
            .expect("Nasdaq card");
        let tyrant = crate::sim::encounter_card(BossRole::Standard, EnemyId::Tyrant, phase)
            .expect("Tyrant card");
        assert_ne!(nasdaq.name.0, tyrant.name.0);

        let mono = crate::sim::encounter_card(BossRole::LegacyMonolith, EnemyId::Golem, phase)
            .expect("Monolith card");
        let golem = crate::sim::encounter_card(BossRole::Standard, EnemyId::Golem, phase)
            .expect("Golem card");
        assert_ne!(mono.name.0, golem.name.0);

        let v404 = crate::sim::encounter_card(BossRole::Undefined404, EnemyId::ProdOutage, phase)
            .expect("404 card");
        let outage = crate::sim::encounter_card(BossRole::Standard, EnemyId::ProdOutage, phase)
            .expect("Outage card");
        assert_ne!(v404.name.0, outage.name.0);
    }

    // 3. NasdaqBehemoth owns its BillDrone, fires InterestChains in P2, and unlocks cleanly.
    let mut nq = Sim::new(cfg(WeaponId::Missile));
    nq.spawn_nasdaq_behemoth(f(800), f(500));
    nq.enemies[0].phase = 1;
    nq.on_boss_phase_enter(0, 1);
    assert!(
        nq.projectiles
            .iter()
            .any(|p| !p.from_player && p.style == ProjStyle::InterestChain),
        "Nasdaq P2 Margin Call must fire InterestChain projectiles"
    );
    nq.interest_chain_hit();
    assert!(nq.boss_arena.locked_ring_slot.is_some());
    assert_eq!(nq.counter_hint(), Some(CounterHint::Drone));
    let drone = nq
        .boss_arena
        .nodes
        .iter()
        .find(|n| n.active && n.kind == BossNodeKind::BillDrone)
        .copied()
        .expect("Nasdaq owns a BillDrone");
    nq.hit_boss_node(drone.x, drone.y, f(30), f(200));
    assert!(nq.boss_arena.locked_ring_slot.is_none());
    assert!(nq.enemies[0].posture > Fixed::ZERO);

    // 4. LegacyMonolith Shard hint outranks Cover even while sweeping laser!
    let mut lm = Sim::new(cfg(WeaponId::Missile));
    lm.spawn_legacy_monolith(f(800), f(500));
    lm.enemies[0].phase = 1;
    lm.on_boss_phase_enter(0, 1);
    assert!(lm.boss_arena.laser.active);
    assert_eq!(lm.counter_hint(), Some(CounterHint::Shard));

    // 5. ScopeCreep P2+ respawns a fresh Golden P0 Urgent note after cooldown!
    let mut sc = boss_room(EnemyId::ScopeCreep);
    for n in &mut sc.boss_arena.nodes {
        if n.kind == BossNodeKind::GoldStickyNote {
            n.active = false;
        }
    }
    sc.boss_arena.gold_note_cd = Fixed::from_ratio(1, 5);
    sc.update_boss_arena(Fixed::HALF);
    assert!(
        sc.boss_arena
            .nodes
            .iter()
            .any(|n| n.active && n.kind == BossNodeKind::GoldStickyNote),
        "ScopeCreep P2+ must periodically respawn Golden P0 Urgent notes"
    );

    // 6. Undefined404 P3 immediately spawns glitch safe zone + 3 CodeBlock void stamps.
    let mut u4 = Sim::new(cfg(WeaponId::Missile));
    u4.spawn_undefined_404(f(800), f(500));
    u4.enemies[0].phase = 2;
    u4.on_boss_phase_enter(0, 2);
    assert!(
        u4.boss_arena
            .nodes
            .iter()
            .any(|n| n.active && n.kind == BossNodeKind::ApprovalZone)
    );
    assert_eq!(
        u4.hazards
            .iter()
            .filter(|h| h.sky == Some(SkyKind::CodeBlock))
            .count(),
        3
    );
}

#[test]
fn meme_bosses_counterplay_nodes_and_rebounding_shots_work() {
    let f = Fixed::from_int;
    let idle = MoveInput {
        x: Fixed::ZERO,
        y: Fixed::ZERO,
    };

    // 1. KunIdol P2 spawns orbiting GoldenBall; shooting it triggers Dunk-Counter (-8% HP, +50 posture)
    //    and its basketball shots carry bounce_left = 1 and rebound off arena boundaries!
    let mut kun = boss_room(EnemyId::KunIdol);
    assert_eq!(kun.counter_hint(), Some(CounterHint::GoldenBall));
    let ball = kun
        .boss_arena
        .nodes
        .iter()
        .find(|n| n.active && n.kind == BossNodeKind::GoldenBall)
        .copied()
        .expect("KunIdol P2 must spawn GoldenBall");
    let hp_before = kun.enemies[0].hp;
    assert!(kun.hit_boss_node(ball.x, ball.y, f(30), f(200)));
    assert!(
        kun.enemies[0].hp < hp_before,
        "popping GoldenBall must Dunk-Counter KunIdol HP"
    );
    assert!(
        kun.enemies[0].posture >= f(45),
        "popping GoldenBall must slam +50 posture"
    );
    // Step KunIdol until it fires rebounding basketballs and confirm bounce_left rebounds at wall!
    kun.enemies[0].attack_cd = Fixed::ZERO;
    kun.enemies[0].state = AiState::Chase;
    kun.enemies[0].x = f(700);
    kun.enemies[0].y = f(500);
    kun.player.x = f(500);
    kun.player.y = f(500);
    kun.step(FIXED_DT, idle);
    let mut bouncy_idx = kun
        .projectiles
        .iter()
        .position(|p| !p.from_player && p.bounce_left > 0);
    if bouncy_idx.is_none() {
        // If RNG rolled Iron Shoulder instead, force the non-spell basketball shot cleanly.
        kun.enemies[0].state = AiState::Chase;
        kun.enemies[0].attack_cd = Fixed::ZERO;
        kun.player.x = f(620);
        kun.step(FIXED_DT, idle);
        bouncy_idx = kun
            .projectiles
            .iter()
            .position(|p| !p.from_player && p.bounce_left > 0);
    }
    let bi = bouncy_idx.expect("KunIdol must fire wall-bouncing basketballs");
    kun.projectiles[bi].x = f(10);
    kun.projectiles[bi].vx = f(-300);
    kun.projectiles[bi].vy = Fixed::ZERO;
    kun.step(FIXED_DT, idle);
    assert!(
        kun.projectiles[bi].vx > Fixed::ZERO && kun.projectiles[bi].bounce_left == 0,
        "KunIdol basketball must rebound off arena boundary and consume 1 bounce"
    );

    // 2. MilkFrogKing P2 spawns 3 Golden FrogTotems; smashing all 3 triggers instant BSOD Stagger!
    let mut frog = boss_room(EnemyId::MilkFrogKing);
    assert_eq!(frog.counter_hint(), Some(CounterHint::FrogTotem));
    let totems: Vec<(Fixed, Fixed)> = frog
        .boss_arena
        .nodes
        .iter()
        .filter(|n| n.active && n.kind == BossNodeKind::FrogTotem)
        .map(|n| (n.x, n.y))
        .collect();
    assert_eq!(totems.len(), 3, "MilkFrogKing P2 must erect 3 FrogTotems");
    let frog_hp = frog.enemies[0].hp;
    for (tx, ty) in totems {
        assert!(frog.hit_boss_node(tx, ty, f(32), f(200)));
    }
    assert!(
        frog.enemies[0].stagger_timer > Fixed::ZERO && frog.enemies[0].hp < frog_hp,
        "breaking all 3 FrogTotems must trigger BSOD Stagger and chunk MilkFrogKing HP"
    );

    // 3. PieChartOverlord rotates pie_angle, spawns shootable PieSlices that backfire (-7% HP + coins),
    //    and untouched PieSlices detonate into a hazard when their timer expires!
    let mut pie = boss_room(EnemyId::PieChartOverlord);
    let ang0 = pie.boss_arena.pie_angle;
    pie.update_boss_arena(Fixed::HALF);
    assert!(
        pie.boss_arena.pie_angle > ang0,
        "PieChartOverlord must rotate pie_angle continuously"
    );
    assert_eq!(pie.counter_hint(), Some(CounterHint::PieSlice));
    let slices: Vec<(Fixed, Fixed)> = pie
        .boss_arena
        .nodes
        .iter()
        .filter(|n| n.active && n.kind == BossNodeKind::PieSlice)
        .map(|n| (n.x, n.y))
        .collect();
    assert_eq!(
        slices.len(),
        2,
        "PieChartOverlord P2 must spawn 2 PieSlices"
    );
    let pie_hp = pie.enemies[0].hp;
    let pickups_before = pie.pickups.len();
    assert!(pie.hit_boss_node(slices[0].0, slices[0].1, f(32), f(200)));
    assert!(
        pie.enemies[0].hp < pie_hp && pie.pickups.len() > pickups_before,
        "shooting a PieSlice must backfire onto PieChartOverlord and shower real coins"
    );
    // Expire the remaining untouched PieSlice and verify explosion hazard spawns!
    for n in &mut pie.boss_arena.nodes {
        if n.active && n.kind == BossNodeKind::PieSlice {
            n.timer = Fixed::from_ratio(1, 10);
        }
    }
    let haz_before = pie.hazards.len();
    pie.update_boss_arena(Fixed::HALF);
    assert!(
        pie.hazards.len() > haz_before,
        "untouched PieSlice must detonate into a blast hazard on expiry"
    );
}

#[test]
fn boss_differentiation_bulldoze_git_tether_and_role_invariants() {
    let f = Fixed::from_int;
    let idle = MoveInput {
        x: Fixed::ZERO,
        y: Fixed::ZERO,
    };

    // 1. Heavy boss rush bulldozes CubicleDesk into splinters while SPARING StonePillar & Shopkeeper!
    let mut b = boss_room(EnemyId::Butcher);
    b.world_props.clear();
    b.spawn_prop(PropKind::CubicleDesk, f(760), f(500), 0);
    b.spawn_prop(PropKind::StonePillar, f(760), f(500), 0);
    b.spawn_prop(PropKind::Shopkeeper, f(760), f(500), 0);
    b.enemies[0].x = f(730);
    b.enemies[0].y = f(500);
    b.enemies[0].state = AiState::Dash;
    b.enemies[0].state_time = Fixed::from_ratio(1, 10);
    b.enemies[0].dash_x = Fixed::ONE;
    b.enemies[0].dash_y = Fixed::ZERO;
    b.step(FIXED_DT, idle);
    assert!(
        !b.world_props.props[0].active,
        "heavy dashing Butcher must bulldoze CubicleDesk"
    );
    assert!(
        b.world_props.props[1].active,
        "bulldozing boss must SPARE StonePillar laser cover"
    );
    assert!(
        b.world_props.props[2].active,
        "bulldozing boss must SPARE Shopkeeper"
    );

    // 2. MergeHell P2 live Red-Cyan Git Conflict Laser Tether damages player crossing between HEAD & incoming!
    let mut mh = boss_room(EnemyId::MergeHell);
    mh.enemies[0].x = f(600);
    mh.enemies[0].y = f(500);
    mh.enemies[0].phase = 1;
    mh.on_boss_phase_enter(0, 1);
    let inc = mh
        .enemies
        .iter()
        .position(|e| e.alive && e.boss_role == BossRole::MergeIncoming)
        .expect("MergeHell P2 must spawn MergeIncoming twin");
    mh.enemies[inc].x = f(900);
    mh.enemies[inc].y = f(500);
    mh.player.x = f(750);
    mh.player.y = f(500);
    mh.player.invuln = Fixed::ZERO;
    mh.player.shield = Fixed::ZERO;
    mh.stats.values[crate::data::Stat::Dodge as usize] = 0;
    let php = mh.player.hp;
    mh.update_boss_arena(FIXED_DT);
    assert!(
        mh.player.hp < php && mh.boss_arena.tether_cd > Fixed::ZERO,
        "crossing MergeHell Git Conflict Laser Tether must damage player and trigger tether_cd"
    );

    // 3. ScopeCreep NEVER spawns Swarm mobs; LegacyMonolith NEVER bull-rushes; NasdaqBehemoth flips Bull -> Bear!
    let mut sc = boss_room(EnemyId::ScopeCreep);
    sc.enemies[0].attack_cd = Fixed::ZERO;
    sc.step(FIXED_DT, idle);
    assert!(
        !sc.enemies.iter().any(|e| e.kind == EnemyId::Swarm),
        "ScopeCreep must never copy Brood's Swarm spawns"
    );

    let mut lm = Sim::new(cfg(WeaponId::Missile));
    lm.world_props.clear();
    lm.spawn_legacy_monolith(f(800), f(500));
    lm.enemies[0].state = AiState::Chase;
    lm.enemies[0].attack_cd = Fixed::ZERO;
    for _ in 0..30 {
        lm.step(FIXED_DT, idle);
        assert_ne!(
            lm.enemies[0].state,
            AiState::Dash,
            "LegacyMonolith must stay an immovable fortress and never bull-rush"
        );
    }

    let mut nq = Sim::new(cfg(WeaponId::Missile));
    nq.world_props.clear();
    nq.spawn_nasdaq_behemoth(f(800), f(500));
    assert!(nq.boss_arena.nasdaq_bull);
    nq.boss_arena.step_tick_cd = Fixed::from_ratio(59, 10);
    nq.update_boss_arena(Fixed::from_ratio(2, 10));
    assert!(
        !nq.boss_arena.nasdaq_bull,
        "NasdaqBehemoth must flip from Bull to Bear after 6s"
    );
}

#[test]
fn boss_audit_closures_cover_basketballs_rack_rollback_highest_tier_lock_and_all_12_boss_rush() {
    let f = Fixed::from_int;
    let idle = MoveInput {
        x: Fixed::ZERO,
        y: Fixed::ZERO,
    };

    // 1. KunIdol fires dedicated ProjStyle::Basketball (radius 10, wall-bouncing)
    //    and GoldenBall orbit stays clamped inside Tower BossHall walls.
    let mut kun = Sim::new_with_mode(cfg(WeaponId::Missile), RunMode::Tower);
    kun.enter_tower_floor(1, 0);
    let ri = kun
        .tower
        .rooms
        .iter()
        .position(|r| r.active && r.kind == RoomKind::BossHall)
        .unwrap();
    kun.tower.current_room = ri as u8;
    kun.tower.active_combat_room = Some(ri as u8);
    let (rx0, ry0, rw, rh) = kun.boss_arena_rect();
    kun.enemies.clear();
    kun.spawn_enemy(EnemyId::KunIdol, rx0 + f(32), ry0 + f(32), false);
    kun.boss_arena.nodes[0] = BossNode {
        active: true,
        kind: BossNodeKind::GoldenBall,
        x: rx0 + f(50),
        y: ry0 + f(50),
        radius: f(22),
        hp: f(40),
        max_hp: f(40),
        timer: f(8),
        aux: Fixed::PI,
    };
    kun.update_boss_arena(Fixed::from_ratio(1, 10));
    let gb = kun.boss_arena.nodes[0];
    assert!(
        gb.x >= rx0 + f(40)
            && gb.x <= rx0 + rw - f(40)
            && gb.y >= ry0 + f(40)
            && gb.y <= ry0 + rh - f(40),
        "GoldenBall must stay inside BossHall walls: ({}, {}) vs rect ({rx0},{ry0},{rw},{rh})",
        gb.x,
        gb.y
    );

    // 2. ProdOutage Rollback Disruptor laser bolt physically deducts ServerRack repair progress!
    let mut out = Sim::new(cfg(WeaponId::Missile));
    out.world_props.clear();
    out.player.x = f(200);
    out.player.y = f(200);
    out.boss_arena.nodes[0] = BossNode {
        active: true,
        kind: BossNodeKind::ServerRack,
        x: f(600),
        y: f(500),
        radius: f(28),
        hp: f(100),
        max_hp: f(100),
        timer: f(2),
        aux: Fixed::ZERO,
    };
    out.spawn_enemy_shot(f(585), f(500), Fixed::ZERO, f(200), f(10), ProjStyle::Laser);
    out.update_projectiles(Fixed::from_ratio(1, 10), AimInput::Free);
    assert!(
        out.boss_arena.nodes[0].timer < f(2),
        "ProdOutage laser bolt must roll back ServerRack repair progress, got {}",
        out.boss_arena.nodes[0].timer
    );

    // 3. DebtCollector locks the HIGHEST-TIER occupied 6-Ring slot (not random).
    let mut dc = Sim::new(cfg(WeaponId::Missile));
    dc.world_props.clear();
    dc.spawn_debt_collector();
    dc.weapons.clear();
    dc.weapons.push(WeaponInst {
        def: WeaponId::ShortClub,
        tier: 1,
        ring_slot: 0,
        cooldown: Fixed::ZERO,
        cooldown_total: Fixed::ONE,
        aim: Fixed::ZERO,
        swing: Fixed::ZERO,
        swing_dir: Fixed::ONE,
        idle_angle: Fixed::ZERO,
    });
    dc.weapons.push(WeaponInst {
        def: WeaponId::Missile,
        tier: 4,
        ring_slot: 3,
        cooldown: Fixed::ZERO,
        cooldown_total: Fixed::ONE,
        aim: Fixed::ZERO,
        swing: Fixed::ZERO,
        swing_dir: Fixed::ONE,
        idle_angle: Fixed::ZERO,
    });
    dc.interest_chain_hit();
    assert_eq!(
        dc.boss_arena.locked_ring_slot,
        Some(3),
        "DebtCollector must lock the highest-tier slot (slot 3, T4)"
    );

    // 4. MergeHell Git Conflict Laser Tether emits dedicated Threat::GitTether (not Brood Link)!
    let mut mh = Sim::new(cfg(WeaponId::Missile));
    mh.world_props.clear();
    mh.spawn_enemy(EnemyId::MergeHell, f(400), f(500), false);
    mh.spawn_enemy(EnemyId::MergeHell, f(700), f(500), false);
    mh.enemies[0].phase = 1;
    mh.enemies[1].phase = 1;
    mh.enemies[1].boss_role = BossRole::MergeIncoming;
    mh.player.x = f(550);
    mh.player.y = f(500);
    mh.player.shield = Fixed::ZERO;
    mh.player.hp = f(8);
    mh.player.invuln = Fixed::ZERO;
    mh.boss_arena.tether_cd = Fixed::ZERO;
    mh.step(FIXED_DT, idle);
    let last_hit = mh.final_hit().expect("fatal tether must record final_hit");
    assert!(
        matches!(last_hit.threat, Threat::GitTether(..)),
        "MergeHell tether must emit Threat::GitTether, got {:?}",
        last_hit.threat
    );

    // 5. BossRush across seeds 0..4 spawns ALL 12 standard Bosses (including MergeHell & Tyrant)!
    let mut seen = std::collections::HashSet::new();
    for seed in 0..4u64 {
        let mut c = cfg(WeaponId::Missile);
        c.seed = seed;
        let mut br = Sim::new_with_mode(c, RunMode::BossRush);
        for wave in 1..=6u32 {
            br.wave = wave;
            br.boss_pending = true;
            br.hazards.clear();
            br.update_spawner(FIXED_DT);
            for h in &br.hazards {
                if let HazardKind::Spawn(kind, _) = h.kind {
                    seen.insert(kind);
                }
            }
        }
    }
    for expected in [
        EnemyId::TheDeadline,
        EnemyId::Butcher,
        EnemyId::ScopeCreep,
        EnemyId::Brood,
        EnemyId::TheBurnout,
        EnemyId::MergeHell,
        EnemyId::Golem,
        EnemyId::ProdOutage,
        EnemyId::Tyrant,
        EnemyId::KunIdol,
        EnemyId::MilkFrogKing,
        EnemyId::PieChartOverlord,
    ] {
        assert!(
            seen.contains(&expected),
            "BossRush seeds 0..4 must cover all 12 standard Bosses; missing {expected:?}"
        );
    }

    // 6. Undefined404 room-center mirror-blink lands opposite the player across arena center!
    let mut u4 = Sim::new(cfg(WeaponId::Missile));
    u4.world_props.clear();
    u4.spawn_undefined_404(f(900), f(500));
    u4.player.x = f(450);
    u4.player.y = f(320);
    let (rx0, ry0, rw, rh) = u4.boss_arena_rect();
    let (rcx, rcy) = (rx0 + rw * Fixed::HALF, ry0 + rh * Fixed::HALF);
    u4.enemies[0].attack_cd = Fixed::ZERO;
    assert!(u4.try_start_boss_blink(0));
    assert!(
        (u4.enemies[0].dash_x - (rcx * 2 - u4.player.x)).abs() < f(4)
            && (u4.enemies[0].dash_y - (rcy * 2 - u4.player.y)).abs() < f(4),
        "Undefined404 must mirror-blink across arena center ({rcx},{rcy}), landed ({}, {})",
        u4.enemies[0].dash_x,
        u4.enemies[0].dash_y
    );

    // 7. PieChartOverlord P2 gimmick activates a real sweeping crimson BossLaser!
    let mut pie = Sim::new(cfg(WeaponId::Missile));
    pie.world_props.clear();
    pie.spawn_enemy(EnemyId::PieChartOverlord, f(700), f(500), false);
    pie.enemies[0].phase = 1;
    pie.boss_arena.gimmick_timer = Fixed::ZERO;
    pie.step(FIXED_DT, idle);
    assert!(
        pie.boss_arena.laser.active,
        "PieChartOverlord P2 must fire its sweeping crimson Laser Pointer beam"
    );
}
