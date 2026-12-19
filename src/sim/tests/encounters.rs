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
        s.apply_direct_damage(first, Fixed::from_int(300_000), false, None);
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
        s.apply_direct_damage(second, Fixed::from_int(300_000), false, None);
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
        s.apply_direct_damage(0, Fixed::from_int(300_000), false, None);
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
        s.apply_direct_damage(i, Fixed::from_int(300_000), false, None);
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
        !s.hazards.iter().any(|h| h.kind == HazardKind::BossRing),
        "P3 Cascade Meltdown must not spawn legacy concentric BossRing circles"
    );
}

#[test]
fn golem_core_laser_sweeps_360_and_deadline_pendulum_oscillates_with_alarm_priority() {
    // 1. Golem P2 Core Meltdown laser sweeps >= 360° (2π) and P3 pre-telegraphs pillar shatter (1.10s)
    //    before shattering into shockwaves & respawning fresh cover boulders.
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
    assert_eq!(
        g.boss_arena.pillar_shatter_warn, PILLAR_SHATTER_WARN,
        "Golem P3 entry must start 1.10s pre-telegraphed pillar fracture warning"
    );
    for _ in 0..72 {
        g.update_boss_arena(FIXED_DT);
    }
    assert_eq!(g.boss_arena.pillar_shatter_warn, Fixed::ZERO);
    assert!(
        g.hazards.iter().any(|h| h.kind == HazardKind::Slam),
        "Golem P3 Shatter Quake must burst boulder shatter shockwaves once fracture warning ends"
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

    // 4. LegacyMonolith fires orthogonal SqlGridLock (zero rotating BossLaser) and keeps Shard hint!
    let mut lm = Sim::new(cfg(WeaponId::Missile));
    lm.spawn_legacy_monolith(f(800), f(500));
    lm.enemies[0].phase = 1;
    lm.on_boss_phase_enter(0, 1);
    assert!(!lm.boss_arena.laser.active);
    assert!(lm.boss_arena.sql_grid.active);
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
    assert_eq!(
        kun.projectiles[bi].bounce_left, 2,
        "KunIdol court basketballs must carry 2 wall ricochets"
    );
    kun.projectiles[bi].x = f(10);
    kun.projectiles[bi].vx = f(-300);
    kun.projectiles[bi].vy = Fixed::ZERO;
    kun.step(FIXED_DT, idle);
    assert!(
        kun.projectiles[bi].vx > Fixed::ZERO && kun.projectiles[bi].bounce_left == 1,
        "KunIdol basketball must rebound off first arena boundary (2 -> 1)"
    );
    kun.projectiles[bi].x = ARENA_W - f(10);
    kun.projectiles[bi].vx = f(300);
    kun.projectiles[bi].vy = Fixed::ZERO;
    kun.step(FIXED_DT, idle);
    assert!(
        kun.projectiles[bi].vx < Fixed::ZERO && kun.projectiles[bi].bounce_left == 0,
        "KunIdol basketball must rebound off second arena boundary (1 -> 0)"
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

    // 7. PieChartOverlord runs its dedicated 3-sector Pie Chart (ZERO generic BossLaser!).
    let mut pie = Sim::new(cfg(WeaponId::Missile));
    pie.world_props.clear();
    pie.spawn_enemy(EnemyId::PieChartOverlord, f(700), f(500), false);
    pie.enemies[0].phase = 1;
    pie.on_boss_phase_enter(0, 1);
    pie.boss_arena.gimmick_timer = Fixed::ZERO;
    pie.step(FIXED_DT, idle);
    assert!(
        !pie.boss_arena.laser.active,
        "PieChartOverlord must no longer share the generic BossLaser"
    );
    assert!(
        pie.boss_arena.pie.active && pie.boss_arena.pie.safe_span_deg == f(70),
        "PieChartOverlord P2 must squeeze BossPieState safe_span_deg to 70°"
    );
}

#[test]
fn boss_overhaul_asymmetric_phases_anti_skip_and_special_boss_scaling() {
    use crate::data::TransformTag;
    let f = Fixed::from_int;

    // 1. All 16 bosses have exact asymmetric P2/P3 HP thresholds per Spec Section 5.2.
    let expected_std = [
        (EnemyId::TheDeadline, 72u8, 30u8),
        (EnemyId::Butcher, 78, 28),
        (EnemyId::KunIdol, 70, 25),
        (EnemyId::ScopeCreep, 75, 32),
        (EnemyId::MilkFrogKing, 74, 28),
        (EnemyId::Brood, 68, 24),
        (EnemyId::TheBurnout, 74, 30),
        (EnemyId::PieChartOverlord, 74, 28),
        (EnemyId::MergeHell, 80, 20),
        (EnemyId::Golem, 70, 26),
        (EnemyId::ProdOutage, 78, 35),
        (EnemyId::Tyrant, 72, 34),
    ];
    for (kind, p2, p3) in expected_std {
        assert_eq!(
            encounter_card(BossRole::Standard, kind, 0).unwrap().hp_pct,
            100
        );
        assert_eq!(
            encounter_card(BossRole::Standard, kind, 1).unwrap().hp_pct,
            p2,
            "{kind:?} P2 threshold"
        );
        assert_eq!(
            encounter_card(BossRole::Standard, kind, 2).unwrap().hp_pct,
            p3,
            "{kind:?} P3 threshold"
        );
    }
    for (role, kind, p2, p3) in [
        (BossRole::DebtCollector, EnemyId::Tyrant, 65u8, 25u8),
        (BossRole::NasdaqBehemoth, EnemyId::Tyrant, 68, 30),
        (BossRole::LegacyMonolith, EnemyId::Golem, 70, 32),
        (BossRole::Undefined404, EnemyId::ProdOutage, 72, 36),
    ] {
        assert_eq!(
            encounter_card(role, kind, 1).unwrap().hp_pct,
            p2,
            "{role:?} P2"
        );
        assert_eq!(
            encounter_card(role, kind, 2).unwrap().hp_pct,
            p3,
            "{role:?} P3"
        );
    }

    // 2. Phase Gate single-hit anti-skip clamps P1->P2 at exact asymmetric threshold with 0.35s guard,
    //    then P2->P3 at exact P3 threshold, never skipping P2 even on massive burst!
    let mut s = Sim::new(cfg(WeaponId::Missile));
    s.spawn_enemy(EnemyId::PieChartOverlord, f(700), f(500), false);
    let max_hp = s.enemies[0].max_hp;
    let p2_gate =
        boss_phase_threshold_hp(BossRole::Standard, EnemyId::PieChartOverlord, max_hp, 1).unwrap();
    let p3_gate =
        boss_phase_threshold_hp(BossRole::Standard, EnemyId::PieChartOverlord, max_hp, 2).unwrap();
    s.counter_damage(0, max_hp * 2);
    assert_eq!(s.enemies[0].hp, p2_gate, "burst must clamp at 74% P2 gate");
    assert_eq!(s.enemies[0].phase, 1);
    assert_eq!(s.enemies[0].phase_invuln, Fixed::from_ratio(9, 20));
    // During the brief 0.45s guard, follow-up burst cannot skip P2.
    s.counter_damage(0, max_hp * 2);
    assert_eq!(s.enemies[0].hp, p2_gate);
    assert_eq!(s.enemies[0].phase, 1);
    // After 0.45s elapses, burst advances cleanly to P3 gate (28%), never skipping to death.
    s.update_boss_arena(Fixed::HALF);
    assert_eq!(s.enemies[0].phase_invuln, Fixed::ZERO);
    s.counter_damage(0, max_hp * 2);
    assert_eq!(s.enemies[0].hp, p3_gate, "burst must clamp at 28% P3 gate");
    assert_eq!(s.enemies[0].phase, 2);

    // 3. Special endgame bosses (5F Nasdaq, B2 Monolith, 6F 404) strictly exceed 4F Tyrant HP
    //    in Tower mode AND maintain distinct role armors even when Undefined404 morphs!
    let mut t = Sim::new_with_mode(cfg(WeaponId::Missile), RunMode::Tower);
    t.enter_tower_floor(4, 0);
    t.enemies.clear();
    t.spawn_enemy(EnemyId::Tyrant, f(700), f(500), false);
    let tyrant_4f_hp = t.enemies[0].max_hp;
    assert_eq!(t.enemies[0].base_armor(), f(15));

    t.enter_tower_floor(5, 0);
    t.enemies.clear();
    t.spawn_nasdaq_behemoth(f(700), f(500));
    let nasdaq_hp = t.enemies[0].max_hp;
    assert_eq!(t.enemies[0].base_armor(), f(15));

    t.enter_tower_floor(7, 0);
    t.enemies.clear();
    t.spawn_legacy_monolith(f(700), f(500));
    let mono_hp = t.enemies[0].max_hp;
    assert_eq!(t.enemies[0].base_armor(), f(18));

    t.enter_tower_floor(6, 0);
    t.enemies.clear();
    t.spawn_undefined_404(f(700), f(500));
    let void_hp = t.enemies[0].max_hp;
    assert_eq!(t.enemies[0].base_armor(), f(14));
    t.enemies[0].kind = EnemyId::Butcher; // Simulated shapeshift
    assert_eq!(
        t.enemies[0].base_armor(),
        f(14),
        "Undefined404 must retain armor 14 after shapeshifting"
    );
    assert!(
        nasdaq_hp > tyrant_4f_hp && mono_hp > nasdaq_hp && void_hp > mono_hp,
        "Tower endgame HP hierarchy must climb strictly: 4F Tyrant ({tyrant_4f_hp}) < 5F Nasdaq ({nasdaq_hp}) < B2 Monolith ({mono_hp}) < 6F 404 ({void_hp})"
    );

    // 4. boss_gear_factor() stays ~1.05..1.10 at 4 tiers and climbs to 2.45..2.65 at full T4 endgame.
    let mut g = Sim::new(cfg(WeaponId::Missile));
    g.weapons[0].tier = 4; // 4 tiers total, 0 items, 0 sets
    let early_f = g.boss_gear_factor();
    assert!(
        early_f >= Fixed::from_ratio(105, 100) && early_f <= Fixed::from_ratio(112, 100),
        "4-tier early gear factor should be ~1.05..1.10, got {early_f}"
    );
    for slot in 1..MAX_WEAPONS {
        g.weapons.push(WeaponInst {
            def: WeaponId::Missile,
            tier: 4,
            ring_slot: slot as u8,
            cooldown: Fixed::ZERO,
            cooldown_total: Fixed::ONE,
            aim: Fixed::ZERO,
            swing: Fixed::ZERO,
            swing_dir: Fixed::ONE,
            idle_angle: Fixed::ZERO,
        });
    }
    for _ in 0..24 {
        g.items.push(ItemInst {
            def: ItemId::LifeStone,
            tier: 3,
        });
    }
    g.transformations = TransformTag::VoidKernel.bit() | TransformTag::CapitalDebt.bit();
    let endgame_f = g.boss_gear_factor();
    assert!(
        endgame_f >= Fixed::from_ratio(245, 100) && endgame_f <= Fixed::from_ratio(265, 100),
        "full T4 ring + 24 items + 2 sets should land in 2.45..2.65, got {endgame_f}"
    );
}

#[test]
fn approval_zone_dome_physically_clips_boss_laser_and_pulses_block_flash() {
    let f = Fixed::from_int;
    let mut s = Sim::new(cfg(WeaponId::Missile));
    s.world_props.clear();
    s.player.shield = Fixed::ZERO;
    s.player.invuln = Fixed::ZERO;
    s.stats.values[crate::data::Stat::Dodge as usize] = 0;

    let uid = s.spawn_enemy(EnemyId::TheDeadline, f(400), f(500), false);
    s.boss_arena.laser_uid = Some(uid);
    s.boss_arena.laser = BossLaser {
        active: true,
        origin_x: f(400),
        origin_y: f(500),
        angle: Fixed::ZERO,
        angular_vel: Fixed::ZERO,
        charge_timer: Fixed::ZERO,
        active_timer: f(4),
        length: f(900),
        width: f(20),
        tick_cd: Fixed::ZERO,
        oscillate: false,
        half_time: Fixed::ZERO,
    };
    // Place emerald ApprovalZone dome at (650, 500) radius 74 -> front rim at x = 576 (dist = 176)!
    s.boss_arena.nodes[0] = BossNode {
        active: true,
        kind: BossNodeKind::ApprovalZone,
        x: f(650),
        y: f(500),
        radius: f(74),
        hp: Fixed::ONE,
        max_hp: Fixed::ONE,
        timer: f(5),
        aux: Fixed::ZERO,
    };
    let (clip_len, hit_dome) = s.laser_clip_distance();
    assert!(
        hit_dome,
        "laser hitting ApprovalZone dome must flag hit_dome"
    );
    assert!(
        (clip_len - f(176)).abs() <= f(2),
        "laser must clip right at front rim of dome (176u), got {clip_len}"
    );
    let (_, impact) = s.laser_clip();
    let (ix, iy) = impact.expect("laser_clip must return dome impact coordinates");
    assert!((ix - f(576)).abs() <= f(2) && (iy - f(500)).abs() <= f(2));

    // Player standing BEHIND the dome at x = 820 takes ZERO damage and pulses approval_block_flash!
    s.player.x = f(820);
    s.player.y = f(500);
    let hp0 = s.player.hp;
    s.update_boss_arena(FIXED_DT);
    assert_eq!(
        s.player.hp, hp0,
        "dome must physically shield player standing behind it"
    );
    assert!(
        s.boss_arena.approval_block_flash > Fixed::ZERO,
        "deflecting beam must pulse approval_block_flash"
    );

    // Player standing INSIDE the dome also stays unharmed and pulses approval_block_flash!
    s.boss_arena.approval_block_flash = Fixed::ZERO;
    s.player.x = f(650);
    s.player.y = f(500);
    s.update_boss_arena(FIXED_DT);
    assert_eq!(s.player.hp, hp0, "standing inside dome must remain immune");
    assert!(s.boss_arena.approval_block_flash > Fixed::ZERO);

    // Removing the dome restores full beam length and hits the exposed player.
    s.boss_arena.nodes[0].active = false;
    s.player.x = f(820);
    let (open_len, open_dome) = s.laser_clip_distance();
    assert!(!open_dome && open_len > f(800));
    s.update_boss_arena(FIXED_DT);
    assert!(
        s.player.hp < hp0,
        "unshielded player in beam must take damage"
    );
}

#[test]
fn pie_chart_overlord_three_sectors_gold_buff_greed_trap_and_slice_widening() {
    let f = Fixed::from_int;
    let mut s = Sim::new(cfg(WeaponId::Missile));
    s.world_props.clear();
    s.player.shield = Fixed::ZERO;
    s.player.invuln = Fixed::ZERO;
    s.stats.values[crate::data::Stat::Dodge as usize] = 0;

    s.spawn_enemy(EnemyId::PieChartOverlord, f(800), f(500), false);
    s.boss_arena.pie_angle = Fixed::ZERO;
    assert!(s.boss_arena.pie.active);
    assert_eq!(s.boss_arena.pie.safe_span_deg, f(120));
    assert_eq!(s.boss_arena.pie.gold_span_deg, f(120));
    assert_eq!(s.boss_arena.pie.danger_span_deg(), f(120));

    // Verify polar sector classification: 0=Cyan [0..120), 1=Gold [120..240), 2=Magenta [240..360).
    let at_deg = |deg: i32, dist_u: i32| {
        let a = deg_to_rad(f(deg));
        (
            f(800) + Fixed::cos_rad(a) * f(dist_u),
            f(500) + Fixed::sin_rad(a) * f(dist_u),
        )
    };
    let (cx, cy) = at_deg(45, 180);
    let (gx, gy) = at_deg(180, 180);
    let (mx, my) = at_deg(300, 180);
    assert_eq!(s.pie_sector_at(f(800), f(500), cx, cy), Some(0));
    assert_eq!(s.pie_sector_at(f(800), f(500), gx, gy), Some(1));
    assert_eq!(s.pie_sector_at(f(800), f(500), mx, my), Some(2));
    assert_eq!(s.pie_sector_at(f(800), f(500), f(805), f(500)), None); // dead center < 22u
    assert_eq!(s.pie_sector_at(f(800), f(500), f(1300), f(500)), None); // outside radius

    // 1. Gold sector grants +25% weapon damage, gilds shots (GILDED_SHOT), and drips coins every 0.70s!
    let base_hit = s
        .compute_hit_for_slot(f(100), WeaponKind::Ranged, Fixed::ONE, 0)
        .0;
    s.player.x = gx;
    s.player.y = gy;
    s.boss_arena.pie.cycle_cd = f(10); // pause blast cycle during buff check
    let coins_before = s.pickups.len();
    for _ in 0..48 {
        s.boss_arena.pie_angle = Fixed::ZERO;
        s.update_boss_arena(FIXED_DT);
    }
    assert!(s.boss_arena.pie.gold_buff_active);
    let gold_hit = s
        .compute_hit_for_slot(f(100), WeaponKind::Ranged, Fixed::ONE, 0)
        .0;
    assert_eq!(gold_hit, base_hit * Fixed::from_ratio(5, 4));
    assert!(
        s.pickups.len() > coins_before,
        "standing in Gold sector must drip Material coins every 0.70s"
    );
    s.weapons[0].cooldown = Fixed::ZERO;
    s.update_weapons(FIXED_DT, AimInput::Free);
    assert!(
        s.projectiles
            .iter()
            .any(|p| p.from_player && p.ast.contains(AstFlags::GILDED_SHOT)),
        "projectiles fired inside Gold sector must carry AstFlags::GILDED_SHOT"
    );

    // 2. Magenta sector detonation damages player inside Magenta and spares player in Cyan!
    s.boss_arena.pie_angle = Fixed::ZERO;
    s.boss_arena.pie.active_wedge = 1; // Magenta charging
    s.boss_arena.pie.charge_timer = FIXED_DT;
    s.boss_arena.pie.charge_total = Fixed::from_ratio(6, 5);
    s.player.x = cx;
    s.player.y = cy;
    let hp_cyan = s.player.hp;
    s.update_boss_arena(FIXED_DT * 2);
    assert_eq!(
        s.player.hp, hp_cyan,
        "Cyan Safe sector must take zero damage on Magenta blast"
    );
    assert!(s.boss_arena.pie.detonate_flash > Fixed::ZERO && s.boss_arena.pie.detonate_wedge == 1);

    s.boss_arena.pie_angle = Fixed::ZERO;
    s.boss_arena.pie.active_wedge = 1;
    s.boss_arena.pie.charge_timer = FIXED_DT;
    s.player.x = mx;
    s.player.y = my;
    s.player.invuln = Fixed::ZERO;
    let hp_mag = s.player.hp;
    s.update_boss_arena(FIXED_DT * 2);
    assert!(
        s.player.hp < hp_mag,
        "standing inside Magenta sector during blast must deal damage"
    );

    // 3. Cycle alternates: after 2 Magenta charges, next charge targets Gold Greed-Trap (wedge 2)!
    s.boss_arena.pie.active_wedge = 0;
    s.boss_arena.pie.cycle_count = 2;
    s.trigger_pie_sector_charge(1);
    assert_eq!(
        s.boss_arena.pie.active_wedge, 2,
        "every 3rd cycle must target Gold Greed-Trap"
    );
    s.boss_arena.pie_angle = Fixed::ZERO;
    s.boss_arena.pie.charge_timer = FIXED_DT;
    s.player.x = gx;
    s.player.y = gy;
    s.player.invuln = Fixed::ZERO;
    let hp_gold = s.player.hp;
    s.update_boss_arena(FIXED_DT * 2);
    assert!(
        s.player.hp < hp_gold,
        "Gold Greed-Trap detonation must punish greedy player in Gold"
    );

    // 4. P2 squeeze narrows safe_span_deg to 70°, and shooting a PieSlice widens it +25° (up to 120°)!
    s.enemies[0].phase = 1;
    s.on_boss_phase_enter(0, 1);
    assert_eq!(s.boss_arena.pie.safe_span_deg, f(70));
    let slice = s
        .boss_arena
        .nodes
        .iter()
        .find(|n| n.active && n.kind == BossNodeKind::PieSlice)
        .copied()
        .expect("PieChartOverlord P2 spawns PieSlices");
    assert!(s.hit_boss_node(slice.x, slice.y, f(32), f(200)));
    assert_eq!(
        s.boss_arena.pie.safe_span_deg,
        f(95),
        "shooting a PieSlice must widen safe_span_deg by +25° (70 -> 95)"
    );
    assert!(s.boss_arena.pie.slice_rebound_flash > Fixed::ZERO);
}

#[test]
fn butcher_boomerang_cleaver_deadline_alarm_jam_and_kun_spotlight_rebound() {
    let f = Fixed::from_int;

    // 1. Butcher P1/P2 casts pure BoomerangCleaver (zero magic BossRing hazards!) and cleaver returns!
    let mut b = Sim::new(cfg(WeaponId::Missile));
    b.world_props.clear();
    b.weapons.clear();
    b.spawn_enemy(EnemyId::Butcher, f(500), f(500), false);
    b.enemies[0].state = AiState::Chase;
    b.player.x = f(900);
    b.player.y = f(500);
    b.player.invuln = f(10);
    b.hazards.clear();
    b.spell_cd[0] = Fixed::ZERO;
    b.boss_spell(0);
    assert!(
        b.hazards.is_empty(),
        "Butcher P1 must cast zero magic floor circles"
    );
    let ci = b
        .projectiles
        .iter()
        .position(|p| !p.from_player && p.style == ProjStyle::Cleaver)
        .expect("Butcher must throw a Returning Boomerang Cleaver");
    assert!(b.projectiles[ci].vx > Fixed::ZERO && b.projectiles[ci].orbit_timer > Fixed::ZERO);
    // Advance past outbound apex (0.95s -> ~65 ticks) and verify cleaver reverses back toward Butcher!
    for _ in 0..75 {
        b.update_projectiles(FIXED_DT, AimInput::Free);
    }
    let returning = b
        .projectiles
        .iter()
        .find(|p| !p.from_player && p.style == ProjStyle::Cleaver)
        .expect("cleaver should still be flying back toward Butcher");
    assert!(
        returning.vx < Fixed::ZERO,
        "boomerang cleaver must curve & return back toward Butcher, got vx={}",
        returning.vx
    );

    // 2. TheDeadline AlarmNode destruction jams/cancels active laser + chunks HP!
    let mut d = boss_room(EnemyId::TheDeadline);
    d.boss_arena.gimmick_timer = Fixed::ZERO;
    d.update_boss_arena(FIXED_DT);
    assert!(d.boss_arena.laser.active);
    let alarm = d
        .boss_arena
        .nodes
        .iter()
        .find(|n| n.active && n.kind == BossNodeKind::AlarmNode)
        .copied()
        .expect("TheDeadline P2 spawns AlarmNodes");
    let hp_before = d.enemies[0].hp;
    assert!(d.hit_boss_node(alarm.x, alarm.y, f(30), f(200)));
    assert!(
        !d.boss_arena.laser.active,
        "smashing an AlarmNode must jam & cancel TheDeadline's active laser"
    );
    assert!(d.enemies[0].hp < hp_before, "AlarmNode smash must chunk HP");

    // 3. KunIdol Stage Spotlight moves smoothly, boosts tempo inside beam, unlocks twin in P3,
    //    and shattering GoldenBall sets kun_rebound_flash + kun_rebound_origin!
    let mut k = boss_room(EnemyId::KunIdol);
    let (sx0, sy0) = (k.boss_arena.spotlight.x, k.boss_arena.spotlight.y);
    k.update_boss_arena(Fixed::from_ratio(1, 2));
    assert!(k.boss_arena.spotlight.active);
    assert_ne!(
        (k.boss_arena.spotlight.x, k.boss_arena.spotlight.y),
        (sx0, sy0),
        "KunIdol Stage Spotlight must move along its figure-8 orbit"
    );
    // Tempo boost check inside vs outside spotlight:
    k.player.x = k.boss_arena.spotlight.x;
    k.player.y = k.boss_arena.spotlight.y;
    assert!(k.in_stage_spotlight(k.player.x, k.player.y));
    let mut k_out = k.clone();
    k_out.player.x = f(40);
    k_out.player.y = f(40);
    assert!(!k_out.in_stage_spotlight(k_out.player.x, k_out.player.y));
    let right = MoveInput {
        x: Fixed::ONE,
        y: Fixed::ZERO,
    };
    k.step(FIXED_DT, right);
    k_out.step(FIXED_DT, right);
    assert!(
        k.player.vx > k_out.player.vx,
        "standing inside KunIdol Stage Spotlight must boost player tempo"
    );
    // P3 unlocks twin counter-orbit spotlight:
    k.enemies[0].phase = 2;
    k.update_boss_arena(FIXED_DT);
    assert!(k.boss_arena.spotlight.twin_active);
    // Shattering GoldenBall records rebound flash + exact origin!
    let gball = k
        .boss_arena
        .nodes
        .iter()
        .find(|n| n.active && n.kind == BossNodeKind::GoldenBall)
        .copied()
        .expect("KunIdol P2 GoldenBall");
    assert!(k.hit_boss_node(gball.x, gball.y, f(30), f(200)));
    assert!(k.boss_arena.kun_rebound_flash > Fixed::ZERO);
    assert_eq!(k.boss_arena.kun_rebound_origin, (gball.x, gball.y));
}

#[test]
fn milk_frog_king_inhale_pulls_erupts_gapped_rings_echoes_totems_and_double_hops() {
    let f = Fixed::from_int;
    let idle = MoveInput {
        x: Fixed::ZERO,
        y: Fixed::ZERO,
    };

    // 1. P2 MilkFrogKing with 3 FrogTotems: +4 mechanic resonance armor per live totem!
    let mut s = boss_room(EnemyId::MilkFrogKing);
    s.world_props.clear();
    s.weapons.clear();
    s.enemies[0].x = f(600);
    s.enemies[0].y = f(500);
    s.enemies[0].state = AiState::Chase;
    s.player.x = f(860);
    s.player.y = f(500);
    s.player.invuln = f(10);
    assert_eq!(
        s.boss_mechanic_shell_stacks(0),
        3,
        "3 active FrogTotems must register as 3 mechanic shell stacks"
    );
    assert_eq!(
        s.effective_enemy_armor(0),
        f(10 + 12),
        "3 FrogTotems must grant MilkFrogKing +12 resonance armor (10 -> 22)"
    );

    // 2. MoveKind::FrogInhale starts cheek-inflate vacuum inhale and pulls player inward!
    s.spell_cd[0] = Fixed::ZERO;
    s.boss_spell(0);
    assert!(s.frog_inhale_active());
    assert_eq!(s.boss_arena.frog_inhale_total, FROG_INHALE_DURATION);
    let d0 = dist(s.player.x, s.player.y, s.enemies[0].x, s.enemies[0].y);
    for _ in 0..18 {
        s.update_boss_arena(FIXED_DT);
    }
    let d_pulled = dist(s.player.x, s.player.y, s.enemies[0].x, s.enemies[0].y);
    assert!(
        d_pulled < d0 - f(20),
        "MilkFrogKing vacuum inhale must pull player strongly inward: {d0} -> {d_pulled}"
    );
    // Dashing bypasses vacuum pull cleanly:
    s.dash.timer = Fixed::from_ratio(1, 5);
    let d_pre_dash = dist(s.player.x, s.player.y, s.enemies[0].x, s.enemies[0].y);
    s.update_boss_arena(FIXED_DT);
    assert_eq!(
        dist(s.player.x, s.player.y, s.enemies[0].x, s.enemies[0].y),
        d_pre_dash,
        "vacuum inhale must respect dash i-frames"
    );
    s.dash.timer = Fixed::ZERO;

    // 3. Finish inhale -> erupts into staggered gapped golden sonic rings + Laugh + Totem echoes!
    s.projectiles.clear();
    s.hazards.clear();
    let aim_before = Fixed::atan2(s.player.y - s.enemies[0].y, s.player.x - s.enemies[0].x);
    let rem_ticks = (s.boss_arena.frog_inhale_timer / FIXED_DT).ceil().to_int() + 2;
    for _ in 0..rem_ticks {
        s.update_boss_arena(FIXED_DT);
    }
    assert!(!s.frog_inhale_active());
    assert_eq!(s.enemies[0].state, AiState::Laugh);
    assert!(
        s.hazards.iter().any(|h| h.kind == HazardKind::Laugh),
        "inhale eruption must emit local HazardKind::Laugh shockwave"
    );
    // P2 emits 3 king rings × 16 shots (48) + 3 totems × 6 echo shots (18) = 66 ProjStyle::Ring!
    let ring_shots: Vec<&Projectile> = s
        .projectiles
        .iter()
        .filter(|p| !p.from_player && p.style == ProjStyle::Ring)
        .collect();
    assert_eq!(
        ring_shots.len(),
        66,
        "P2 laugh eruption must emit 3×16 gapped king rings + 3×6 totem echo rings"
    );
    // Verify Ring 0 (delay == 0) has a genuine >= 50° safe corridor centered on `aim_before`!
    let ring0: Vec<&Projectile> = ring_shots
        .iter()
        .copied()
        .filter(|p| p.delay == Fixed::ZERO)
        .collect();
    assert_eq!(ring0.len(), 16);
    let half_gap = deg_to_rad(f(25));
    for p in ring0 {
        let ang = Fixed::atan2(p.vy, p.vx);
        let mut diff = ang - aim_before;
        while diff > Fixed::PI {
            diff -= Fixed::PI * 2;
        }
        while diff < -Fixed::PI {
            diff += Fixed::PI * 2;
        }
        assert!(
            diff.abs() >= half_gap,
            "Ring 0 must leave an unmistakable ~55-60° safe gap around aim; shot at diff={diff}"
        );
    }

    // 4. P3 High-Arc Frog Leap executes a crisp double-hop and crushes desk furniture on landing!
    let mut leap = Sim::new(cfg(WeaponId::Missile));
    leap.world_props.clear();
    leap.weapons.clear();
    leap.player.x = f(920);
    leap.player.y = f(500);
    leap.player.invuln = f(20);
    leap.spawn_enemy(EnemyId::MilkFrogKing, f(600), f(500), false);
    leap.enemies[0].phase = 2; // P3 double-hop!
    leap.enemies[0].state = AiState::Chase;
    leap.enemies[0].attack_cd = Fixed::ZERO;
    leap.spell_cd[0] = f(30);
    // Place a CubicleDesk near the 1st landing crater (~600 + 235 = 835):
    leap.spawn_prop(PropKind::CubicleDesk, f(835), f(500), 0);
    let mut saw_hop1 = false;
    let mut saw_hop2 = false;
    for _ in 0..160 {
        leap.step(FIXED_DT, idle);
        if let Some((step, total)) = leap.enemies[0].charge_step() {
            assert_eq!(total, 2, "MilkFrogKing P3 must perform a 2-hop double leap");
            if step == 1 {
                saw_hop1 = true;
            } else if step == 2 {
                saw_hop2 = true;
            }
        }
    }
    assert!(
        saw_hop1 && saw_hop2,
        "MilkFrogKing P3 must execute both hops of its double-hop frog leap"
    );
    assert!(
        !leap.world_props.props[0].active,
        "MilkFrogKing crater landing must crush destructible office furniture"
    );
}

#[test]
fn scope_creep_sticky_tar_slow_bloat_armor_sticky_wave_and_gold_p0_chain_peel() {
    let f = Fixed::from_int;
    let right = MoveInput {
        x: Fixed::ONE,
        y: Fixed::ZERO,
    };

    let mut s = boss_room(EnemyId::ScopeCreep);
    s.world_props.clear();
    s.weapons.clear();
    s.enemies[0].x = f(700);
    s.enemies[0].y = f(500);
    s.enemies[0].state = AiState::Chase;
    s.player.x = f(400);
    s.player.y = f(500);

    // 1. MoveKind::StickyWave fires parallel Ofuda curtain AND plants a live StickyNote!
    s.spell_cd[0] = Fixed::ZERO;
    s.boss_spell(0);
    assert!(
        s.projectiles
            .iter()
            .filter(|p| !p.from_player && p.style == ProjStyle::Ofuda)
            .count()
            >= 5,
        "StickyWave must fire an orthogonal curtain of >= 5 parallel Ofuda notes"
    );
    assert!(
        s.boss_arena
            .nodes
            .iter()
            .any(|n| n.active && n.kind == BossNodeKind::StickyNote),
        "StickyWave must plant a live floor StickyNote"
    );

    // Plant 2 more StickyNotes (3 total) to verify bloat radius (+15%), mechanic armor (+6), and sticky slow (-28%).
    s.spawn_boss_node(BossNode {
        active: true,
        kind: BossNodeKind::StickyNote,
        x: f(400),
        y: f(500),
        radius: f(22),
        hp: f(38),
        max_hp: f(38),
        timer: Fixed::ZERO,
        aux: Fixed::ZERO,
    });
    s.spawn_boss_node(BossNode {
        active: true,
        kind: BossNodeKind::StickyNote,
        x: f(920),
        y: f(500),
        radius: f(22),
        hp: f(38),
        max_hp: f(38),
        timer: Fixed::ZERO,
        aux: Fixed::ZERO,
    });
    assert_eq!(s.boss_mechanic_shell_stacks(0), 3);
    assert_eq!(
        s.effective_enemy_armor(0),
        f(7 + 6),
        "3 StickyNotes must grant ScopeCreep +6 mechanic armor (7 -> 13)"
    );
    s.update_enemies(FIXED_DT);
    let base_r = EnemyId::ScopeCreep.def().radius;
    assert!(
        s.enemies[0].radius > base_r,
        "live StickyNotes must physically bloat ScopeCreep radius"
    );

    // 2. Stepping inside StickyNote amber aura (<= 72u) slows walking by -28%, bypassed during Dash!
    assert!(s.player_in_sticky_patch());
    let mut clean = s.clone();
    clean.player.x = f(150);
    clean.player.y = f(150);
    assert!(!clean.player_in_sticky_patch());
    let mut sticky_walk = s.clone();
    sticky_walk.step(FIXED_DT, right);
    let mut clean_walk = clean.clone();
    clean_walk.step(FIXED_DT, right);
    assert_eq!(
        sticky_walk.player.vx,
        clean_walk.player.vx * Fixed::from_ratio(72, 100),
        "StickyNote amber patch must slow player walk speed by exact -28%"
    );
    // Dashing bypasses sticky slow completely:
    let mut sticky_dash = s.clone();
    let mut clean_dash = clean.clone();
    assert!(sticky_dash.trigger_dash(right));
    assert!(clean_dash.trigger_dash(right));
    sticky_dash.step(FIXED_DT, right);
    clean_dash.step(FIXED_DT, right);
    assert_eq!(
        sticky_dash.player.vx, clean_dash.player.vx,
        "Dash must bypass ScopeCreep sticky tar slow"
    );

    // 3. Shooting GoldStickyNote chain-peels ALL StickyNotes, shrinks ScopeCreep instantly, chunks 10% HP + posture, sets scope_peel_flash!
    let gold = s
        .boss_arena
        .nodes
        .iter()
        .find(|n| n.active && n.kind == BossNodeKind::GoldStickyNote)
        .copied()
        .expect("ScopeCreep P2 must have GoldStickyNote");
    let hp_before = s.enemies[0].hp;
    assert!(s.hit_boss_node(gold.x, gold.y, f(30), f(200)));
    assert!(
        !s.boss_arena
            .nodes
            .iter()
            .any(|n| n.active && n.kind == BossNodeKind::StickyNote),
        "GoldStickyNote domino chain-peel must clear ALL StickyNotes on the floor"
    );
    assert_eq!(
        s.enemies[0].radius, base_r,
        "chain-peel must shrink ScopeCreep back to base radius immediately"
    );
    assert_eq!(s.effective_enemy_armor(0), f(7));
    assert!(s.enemies[0].hp < hp_before);
    assert!(s.enemies[0].posture >= f(45));
    assert!(s.boss_arena.scope_peel_flash > Fixed::ZERO);
}

#[test]
fn brood_burrow_tunnels_cascade_carapace_armor_and_egg_backlash() {
    let f = Fixed::from_int;
    let mut s = boss_room(EnemyId::Brood);
    s.world_props.clear();
    s.weapons.clear();
    s.enemies[0].x = f(500);
    s.enemies[0].y = f(500);
    s.player.x = f(820);
    s.player.y = f(500);
    s.player.invuln = f(10);

    // 1. P2 MoveKind::BurrowTunnel sends 2 cascading dirt/spore trails (0.45s -> 0.70s -> 0.95s) + Swarms!
    s.hazards.clear();
    s.spell_cd[0] = Fixed::ZERO;
    s.boss_spell(0);
    let spore_delays: Vec<Fixed> = s
        .hazards
        .iter()
        .filter(|h| h.kind == HazardKind::Spore)
        .map(|h| h.delay)
        .collect();
    assert_eq!(
        spore_delays.len(),
        6,
        "P2 BurrowTunnel must create 2 lanes × 3 spore mounds"
    );
    assert!(spore_delays.contains(&Fixed::from_ratio(9, 20)));
    assert!(spore_delays.contains(&Fixed::from_ratio(7, 10)));
    assert!(spore_delays.contains(&Fixed::from_ratio(19, 20)));
    assert_eq!(
        s.hazards
            .iter()
            .filter(|h| matches!(h.kind, HazardKind::Spawn(EnemyId::Swarm, false)))
            .count(),
        2
    );
    // Resolving the 0.95s terminal burrow eruption bursts toxic Venom droplets!
    s.projectiles.clear();
    s.update_hazards(Fixed::ONE);
    assert!(
        s.projectiles
            .iter()
            .any(|p| !p.from_player && p.style == ProjStyle::Venom),
        "terminal burrow mound eruption must burst toxic Venom shots"
    );

    // P3 BurrowTunnel escalates to triple-lane flanking burrow ambush (3 lanes × 3 mounds = 9)!
    s.enemies[0].phase = 2;
    s.hazards.clear();
    s.spell_cd[0] = Fixed::ZERO;
    s.boss_spell(0);
    assert_eq!(
        s.hazards
            .iter()
            .filter(|h| h.kind == HazardKind::Spore)
            .count(),
        9,
        "P3 BurrowTunnel must deploy triple-lane ambush (9 cascading mounds)"
    );

    // 2. Active BugEggs grant +3 carapace armor each; popping an egg backlashes Brood (-6% HP, +35 posture, armor shred, backlash flash)!
    for k in 0..3i32 {
        s.spawn_boss_node(BossNode {
            active: true,
            kind: BossNodeKind::BugEgg,
            x: f(620 + k * 55),
            y: f(360),
            radius: f(20),
            hp: f(40),
            max_hp: f(40),
            timer: f(10),
            aux: Fixed::ZERO,
        });
    }
    assert_eq!(s.boss_mechanic_shell_stacks(0), 3);
    assert_eq!(
        s.effective_enemy_armor(0),
        f(8 + 9),
        "3 BugEggs must grant Brood +9 carapace armor (8 -> 17)"
    );
    let egg = s
        .boss_arena
        .nodes
        .iter()
        .find(|n| n.active && n.kind == BossNodeKind::BugEgg)
        .copied()
        .unwrap();
    let hp_before = s.enemies[0].hp;
    assert!(s.hit_boss_node(egg.x, egg.y, f(30), f(200)));
    assert_eq!(
        s.effective_enemy_armor(0),
        f(8 + 6 - 2),
        "popping 1 BugEgg must drop carapace (+3) AND shred armor (-2): 17 -> 12"
    );
    assert!(
        s.enemies[0].hp < hp_before,
        "umbilical egg-backlash must burn Brood for -6% HP"
    );
    assert!(s.enemies[0].posture >= f(35));
    assert!(s.boss_arena.brood_backlash_flash > Fixed::ZERO);
    assert_eq!(s.boss_arena.brood_backlash_origin, (egg.x, egg.y));
}

#[test]
fn the_burnout_flame_vortex_quench_steam_and_cryo_cooler_frost_burst() {
    let f = Fixed::from_int;
    let mut s = boss_room(EnemyId::TheBurnout);
    s.world_props.clear();
    s.weapons.clear();
    s.enemies[0].x = f(650);
    s.enemies[0].y = f(500);
    s.player.x = f(300);
    s.player.y = f(500);

    // 1. MoveKind::FlameVortex ignites nearby Oil into BurningOil & emits rotating Fireball vortex!
    s.spawn_surface(SurfaceKind::Oil, f(760), f(500), f(72));
    s.projectiles.clear();
    s.hazards.clear();
    s.spell_cd[0] = Fixed::ZERO;
    s.boss_spell(0);
    assert!(
        s.hazards.is_empty(),
        "FlameVortex must avoid generic SkyFall/LaserSweep floor circle clutter"
    );
    assert!(
        s.world_props
            .patches
            .iter()
            .any(|p| p.active && p.kind == SurfaceKind::BurningOil),
        "FlameVortex must ignite Oil puddles into BurningOil"
    );
    assert!(
        s.projectiles
            .iter()
            .filter(|p| !p.from_player && p.style == ProjStyle::Fireball)
            .count()
            >= 8,
        "FlameVortex must launch a staggered rotating spiral of Fireballs"
    );

    // 2. Entering CoolZone while hot (heat_pct >= 35%) triggers cool_quench_flash & drops heat!
    s.boss_arena.heat_pct = f(65);
    assert!(s.burnout_overheated());
    assert!(s.player_overheating());
    s.spawn_boss_node(BossNode {
        active: true,
        kind: BossNodeKind::CoolZone,
        x: f(300),
        y: f(500),
        radius: f(68),
        hp: Fixed::ONE,
        max_hp: Fixed::ONE,
        timer: f(10),
        aux: Fixed::ZERO,
    });
    // Place CoolZone under player in P1 so orbit doesn't move it away before check:
    s.enemies[0].phase = 0;
    s.update_boss_arena(Fixed::from_ratio(1, 10));
    assert!(s.boss_arena.player_in_cool_zone);
    assert!(!s.player_overheating());
    assert!(
        s.boss_arena.cool_quench_flash > Fixed::ZERO,
        "entering CoolZone while hot must pulse cool_quench_flash steam"
    );
    assert!(s.boss_arena.heat_pct < f(65));

    // 3. Shattering CryoCooler resets heat_pct = 0, extinguishes BurningOil within 260u (sparing far ones),
    //    chills Burnout (3.5s), chunks -10% HP, triggers instant BSOD Stagger, and sets cryo_shatter_flash!
    s.enemies[0].phase = 1;
    s.boss_arena.heat_pct = f(80);
    s.world_props.patches.fill(SurfacePatch::default());
    let cooler = s
        .boss_arena
        .nodes
        .iter()
        .find(|n| n.active && n.kind == BossNodeKind::CryoCooler)
        .copied()
        .expect("TheBurnout P2 must have CryoCooler");
    // Place one BurningOil within 260u (at +160u) and one far outside 260u (at +400u):
    s.spawn_surface(SurfaceKind::BurningOil, cooler.x + f(160), cooler.y, f(64));
    s.spawn_surface(SurfaceKind::BurningOil, cooler.x - f(400), cooler.y, f(64));
    let hp_before = s.enemies[0].hp;
    assert!(s.hit_boss_node(cooler.x, cooler.y, f(30), f(200)));
    assert_eq!(s.boss_arena.heat_pct, Fixed::ZERO);
    assert!(s.boss_arena.cryo_shatter_flash > Fixed::ZERO);
    assert_eq!(s.boss_arena.cryo_shatter_origin, (cooler.x, cooler.y));
    assert!(
        !s.world_props.patches.iter().any(|p| p.active
            && p.kind == SurfaceKind::BurningOil
            && dist(cooler.x, cooler.y, p.x, p.y) <= CRYO_EXTINGUISH_RADIUS),
        "CryoCooler shatter must extinguish all BurningOil patches within 260u"
    );
    assert!(
        s.world_props.patches.iter().any(|p| p.active
            && p.kind == SurfaceKind::BurningOil
            && dist(cooler.x, cooler.y, p.x, p.y) > CRYO_EXTINGUISH_RADIUS),
        "BurningOil patches outside 260u frost radius should remain unaffected"
    );
    assert!(
        s.enemies[0].chill >= Fixed::from_ratio(7, 2),
        "CryoCooler shatter must chill Burnout for 3.5s"
    );
    assert!(
        s.enemies[0].hp < hp_before,
        "CryoCooler shatter must chunk -10% HP"
    );
    assert!(
        s.enemies[0].stagger_timer >= BOSS_STAGGER_DURATION,
        "CryoCooler shatter must trigger instant BSOD Stagger"
    );
}

#[test]
fn batch_2_bosses_have_zero_generic_spell_cards() {
    use crate::data::MoveKind;
    let cases = [
        (EnemyId::MilkFrogKing, MoveKind::FrogInhale),
        (EnemyId::ScopeCreep, MoveKind::StickyWave),
        (EnemyId::Brood, MoveKind::BurrowTunnel),
        (EnemyId::TheBurnout, MoveKind::FlameVortex),
    ];
    for (boss, expected) in cases {
        for phase in 0..3u8 {
            let card = encounter_card(BossRole::Standard, boss, phase)
                .unwrap_or_else(|| panic!("{boss:?} phase {phase} missing card"));
            assert!(
                !matches!(
                    card.mv,
                    MoveKind::ExpandRings
                        | MoveKind::MultiRing
                        | MoveKind::SkyFall(_)
                        | MoveKind::LaserSweep(_)
                        | MoveKind::SweepLine(_)
                ),
                "{boss:?} phase {phase} must not use generic move {:?}",
                card.mv
            );
            assert_eq!(
                card.mv, expected,
                "{boss:?} phase {phase} must use signature move {expected:?}"
            );
        }
    }
}

#[test]
fn golem_magma_fissures_crush_furniture_and_pre_telegraphed_pillar_shatter_respawns_new_cover() {
    let f = Fixed::from_int;
    let mut s = Sim::new(cfg(WeaponId::Missile));
    s.world_props.clear();
    s.weapons.clear();
    s.player.x = f(900);
    s.player.y = f(500);
    s.player.invuln = f(10);
    s.spawn_enemy(EnemyId::Golem, f(600), f(500), false);

    // 1. P1 MagmaFissure: 4 radial lines × 3 staggered Slam quakes (95u/185u/275u @ 0.50s/0.72s/0.94s).
    s.hazards.clear();
    s.spell_cd[0] = Fixed::ZERO;
    s.boss_spell(0);
    assert_eq!(
        s.hazards.len(),
        12,
        "P1 MagmaFissure must spawn 4 radial lines × 3 eruptions = 12 Slam hazards"
    );
    assert!(
        s.hazards
            .iter()
            .all(|h| h.kind == HazardKind::Slam && h.sky.is_none()),
        "MagmaFissure eruptions must be pure ground Slam hazards"
    );
    let delays: Vec<Fixed> = s.hazards.iter().map(|h| h.delay).collect();
    assert!(delays.contains(&Fixed::HALF));
    assert!(delays.contains(&Fixed::from_ratio(18, 25)));
    assert!(delays.contains(&Fixed::from_ratio(47, 50)));
    // Place destructible desk directly along +X fissure at (695, 500) and a StonePillar prop nearby:
    s.spawn_prop(PropKind::CubicleDesk, f(695), f(500), 0);
    s.spawn_prop(PropKind::StonePillar, f(695), f(500), 0);
    s.update_hazards(Fixed::ONE);
    assert!(
        !s.world_props.props[0].active,
        "MagmaFissure eruptions must crush destructible office furniture along the cracks"
    );
    assert!(
        s.world_props.props[1].active,
        "MagmaFissure eruptions must spare solid StonePillar cover"
    );

    // 2. P2 MagmaFissure escalates to 5 radial lines (15 Slam quakes).
    s.enemies[0].phase = 1;
    s.on_boss_phase_enter(0, 1);
    s.hazards.clear();
    s.spell_cd[0] = Fixed::ZERO;
    s.boss_spell(0);
    assert_eq!(
        s.hazards.len(),
        15,
        "P2 MagmaFissure must escalate to 5 radial lines × 3 eruptions = 15"
    );

    // 3. P3 ShatterQuake pre-telegraphs pillar_shatter_warn (1.10s), preserves existing pillars
    //    during warning, then shatters them into radial shockwaves & drops fresh pillars in new spots!
    let old_pillars: Vec<(Fixed, Fixed)> = s
        .boss_arena
        .nodes
        .iter()
        .filter(|n| n.active && n.kind == BossNodeKind::StonePillar)
        .map(|n| (n.x, n.y))
        .collect();
    assert_eq!(old_pillars.len(), 3);
    s.enemies[0].phase = 2;
    s.hazards.clear();
    s.spell_cd[0] = Fixed::ZERO;
    s.boss_spell(0);
    assert_eq!(s.boss_arena.pillar_shatter_warn, PILLAR_SHATTER_WARN);
    // Mid-warning (0.5s elapsed): old pillars are still intact and cracking red!
    for _ in 0..30 {
        s.update_boss_arena(FIXED_DT);
    }
    assert!(s.boss_arena.pillar_shatter_warn > Fixed::ZERO);
    let mid_pillars: Vec<(Fixed, Fixed)> = s
        .boss_arena
        .nodes
        .iter()
        .filter(|n| n.active && n.kind == BossNodeKind::StonePillar)
        .map(|n| (n.x, n.y))
        .collect();
    assert_eq!(
        mid_pillars, old_pillars,
        "StonePillars must remain intact during the 1.10s red fracture telegraph"
    );
    // Finish remaining warning -> shatters old pillars into Slam shockwaves + respawns 3 in NEW spots!
    s.hazards.clear();
    for _ in 0..45 {
        s.update_boss_arena(FIXED_DT);
    }
    assert_eq!(s.boss_arena.pillar_shatter_warn, Fixed::ZERO);
    assert_eq!(
        s.hazards
            .iter()
            .filter(|h| h.kind == HazardKind::Slam)
            .count(),
        3,
        "shattering 3 StonePillars must spawn 3 radial quake shockwaves"
    );
    let new_pillars: Vec<(Fixed, Fixed)> = s
        .boss_arena
        .nodes
        .iter()
        .filter(|n| n.active && n.kind == BossNodeKind::StonePillar)
        .map(|n| (n.x, n.y))
        .collect();
    assert_eq!(new_pillars.len(), 3);
    assert_ne!(
        new_pillars, old_pillars,
        "respawned StonePillars must drop in fresh rotated cover positions"
    );
}

#[test]
fn merge_hell_mirror_slash_force_push_and_visible_revival_channel_link() {
    let f = Fixed::from_int;
    let mut s = Sim::new(cfg(WeaponId::Missile));
    s.world_props.clear();
    s.weapons.clear();
    s.player.x = f(700);
    s.player.y = f(500);
    s.player.invuln = f(10);
    s.spawn_enemy(EnemyId::MergeHell, f(500), f(420), false);

    // 1. P1 MirrorSlash: exact reflection `(2*px - ex, 2*py - ey) = (900, 580)` + red/blue cross-cuts!
    s.projectiles.clear();
    s.hazards.clear();
    s.spell_cd[0] = Fixed::ZERO;
    s.boss_spell(0);
    assert!(
        s.hazards.is_empty(),
        "MirrorSlash must emit zero generic floor circles"
    );
    assert!(s.boss_arena.merge_mirror_flash > Fixed::ZERO);
    assert_eq!(
        s.boss_arena.merge_mirror_pos,
        (f(900), f(580)),
        "MirrorSlash must reflect across player to (2*px - ex, 2*py - ey)"
    );
    assert_eq!(
        s.projectiles
            .iter()
            .filter(|p| !p.from_player && p.style == ProjStyle::Kunai)
            .count(),
        3,
        "HEAD must fire 3 crimson Kunai cross-cuts"
    );
    assert_eq!(
        s.projectiles
            .iter()
            .filter(|p| !p.from_player && p.style == ProjStyle::Merge)
            .count(),
        3,
        "Blue phantom mirror must fire 3 symmetrical Merge cross-cuts"
    );

    // 2. P2 visible revival channel helper `merge_revival_link()` during downed-twin rebase!
    let mut mh = split();
    assert_eq!(
        mh.merge_revival_link(),
        None,
        "no revival beam while both twins are active"
    );
    mh.enemies[0].x = f(520);
    mh.enemies[0].y = f(460);
    mh.enemies[1].x = f(920);
    mh.enemies[1].y = f(540);
    // Down incoming twin (index 1) -> HEAD (index 0) channels 5s rebase revival!
    mh.apply_direct_damage(1, f(300_000), false, None);
    mh.sync_branches(FIXED_DT);
    let (surv, down, prog0) = mh
        .merge_revival_link()
        .expect("downed incoming twin must expose revival link from HEAD");
    assert_eq!(surv, (f(520), f(460)));
    assert_eq!(down, (f(920), f(540)));
    assert_eq!(prog0, Fixed::ZERO);
    // Advance 2.5s -> progress reaches 0.50!
    mh.sync_branches(Fixed::from_ratio(5, 2));
    let (_, _, prog_half) = mh.merge_revival_link().expect("mid-channel revival link");
    assert_eq!(prog_half, Fixed::HALF);
    // Complete rebase (another 2.5s) -> twin revives & link disappears!
    mh.sync_branches(Fixed::from_ratio(5, 2));
    assert_eq!(
        mh.merge_revival_link(),
        None,
        "revived twin must clear merge_revival_link"
    );

    // 3. P3 ForcePush knocks player back & launches red/blue twin burst with zero generic rings!
    s.enemies[0].phase = 2;
    s.enemies[0].x = f(600);
    s.enemies[0].y = f(500);
    s.player.x = f(720);
    s.player.y = f(500);
    s.projectiles.clear();
    s.hazards.clear();
    s.spell_cd[0] = Fixed::ZERO;
    s.boss_spell(0);
    assert!(
        s.hazards.is_empty(),
        "ForcePush must not emit generic spiral/ring hazards"
    );
    assert!(
        s.player.x >= f(800),
        "ForcePush shockwave must knock nearby player away, got x={}",
        s.player.x
    );
    assert!(
        s.projectiles
            .iter()
            .any(|p| !p.from_player && p.style == ProjStyle::Kunai)
            && s.projectiles
                .iter()
                .any(|p| !p.from_player && p.style == ProjStyle::Merge),
        "ForcePush must fire converging red/blue twin burst"
    );
}

#[test]
fn prod_outage_blackout_snipe_rack_surge_and_lights_on_flashbang_stagger() {
    let f = Fixed::from_int;
    let mut s = Sim::new(cfg(WeaponId::Missile));
    s.world_props.clear();
    s.weapons.clear();
    s.player.x = f(900);
    s.player.y = f(500);
    s.player.invuln = f(10);
    let uid = s.spawn_enemy(EnemyId::ProdOutage, f(500), f(500), false);
    let bi = s.enemies.iter().position(|e| e.uid == uid).unwrap();
    s.enemies[bi].state = AiState::Chase;

    // 1. BlackoutSnipe with no rack being repaired: 3 staggered crimson alert Laser beams + blink!
    s.projectiles.clear();
    s.hazards.clear();
    s.spell_cd[bi] = Fixed::ZERO;
    s.boss_spell(bi);
    assert!(
        s.hazards.is_empty(),
        "BlackoutSnipe must replace SkyFall/ExpandRings/MultiRing with zero floor circles"
    );
    let beams: Vec<&Projectile> = s
        .projectiles
        .iter()
        .filter(|p| !p.from_player && p.style == ProjStyle::Laser)
        .collect();
    assert_eq!(
        beams.len(),
        3,
        "P1 BlackoutSnipe must sweep 3 narrow crimson alert beams"
    );
    assert_eq!(
        s.enemies[bi].state,
        AiState::Blink,
        "BlackoutSnipe should blink ProdOutage through shadow flanks"
    );

    // 2. Enter P2 blackout, start repairing a rack -> BlackoutSnipe prioritizes sniping the rack!
    s.enemies[bi].phase = 1;
    s.enemies[bi].state = AiState::Chase;
    s.on_boss_phase_enter(bi, 1);
    assert!(s.boss_arena.blackout);
    let mut racks = [0usize; 3];
    let mut rn = 0;
    for (ni, n) in s.boss_arena.nodes.iter().enumerate() {
        if n.active && n.kind == BossNodeKind::ServerRack && rn < 3 {
            racks[rn] = ni;
            rn += 1;
        }
    }
    assert_eq!(rn, 3);
    // Position player far south while rack[0] (north-west) has repair progress:
    s.player.x = f(1400);
    s.player.y = f(900);
    s.boss_arena.nodes[racks[0]].timer = Fixed::from_ratio(4, 5);
    let (rx0, ry0) = (
        s.boss_arena.nodes[racks[0]].x,
        s.boss_arena.nodes[racks[0]].y,
    );
    let expected_aim = Fixed::atan2(ry0 - s.enemies[bi].y, rx0 - s.enemies[bi].x);
    s.projectiles.clear();
    s.spell_cd[bi] = Fixed::ZERO;
    s.boss_spell(bi);
    let center_beam = s.projectiles.iter().find(|p| {
        !p.from_player && p.style == ProjStyle::Laser && {
            let a = Fixed::atan2(p.vy, p.vx);
            (a - expected_aim).abs() < Fixed::from_ratio(1, 20)
        }
    });
    assert!(
        center_beam.is_some(),
        "BlackoutSnipe must lock onto any ServerRack actively being repaired"
    );

    // 3. Finishing rack 1 of 3 triggers rack_repaired_flash + rack_repaired_origin (NOT lights_on_flash yet)!
    s.boss_arena.nodes[racks[0]].timer = Fixed::from_ratio(145, 100);
    s.player.x = rx0;
    s.player.y = ry0;
    let hp0 = s.enemies[bi].hp;
    s.update_boss_arena(Fixed::from_ratio(1, 10));
    assert!(
        s.enemies[bi].hp < hp0,
        "repairing 1 rack must chunk -10% Boss HP"
    );
    assert_eq!(s.boss_arena.rack_repaired_flash, RACK_REPAIRED_FLASH);
    assert_eq!(s.boss_arena.rack_repaired_origin, (rx0, ry0));
    assert!(
        s.boss_arena.blackout,
        "blackout continues until all 3 racks are online"
    );
    assert_eq!(s.boss_arena.lights_on_flash, Fixed::ZERO);

    // 4. Mark rack 2 online and finish rack 3 -> restores lights, lights_on_flash = 0.65s, 4s stagger!
    s.boss_arena.nodes[racks[1]].aux = Fixed::ONE;
    s.boss_arena.nodes[racks[2]].timer = Fixed::from_ratio(145, 100);
    let (rx2, ry2) = (
        s.boss_arena.nodes[racks[2]].x,
        s.boss_arena.nodes[racks[2]].y,
    );
    s.player.x = rx2;
    s.player.y = ry2;
    s.update_boss_arena(Fixed::from_ratio(1, 10));
    assert!(!s.boss_arena.blackout, "3/3 racks online must end blackout");
    assert_eq!(s.boss_arena.lights_on_flash, LIGHTS_ON_FLASH);
    assert_eq!(s.boss_arena.rack_repaired_flash, RACK_REPAIRED_FLASH);
    assert_eq!(s.boss_arena.rack_repaired_origin, (rx2, ry2));
    assert_eq!(
        s.enemies[bi].stagger_timer,
        f(4),
        "fluorescent lights-on flashbang must trigger 4s BSOD Stagger"
    );
}

#[test]
fn tyrant_planted_swords_crimson_recall_kpi_verdict_and_pay_raise_counter_wave() {
    let f = Fixed::from_int;
    let mut s = Sim::new(cfg(WeaponId::Missile));
    s.world_props.clear();
    s.weapons.clear();
    s.player.x = f(700);
    s.player.y = f(500);
    s.player.invuln = f(20);
    s.spawn_enemy(EnemyId::Tyrant, f(1050), f(500), false);

    // 1. P1 SwordRecall drops 4 SkyKind::Sword Slam hazards -> landing plants 4 PlantedSwords for 1.65s!
    s.hazards.clear();
    s.projectiles.clear();
    s.spell_cd[0] = Fixed::ZERO;
    s.boss_spell(0);
    assert_eq!(
        s.hazards.len(),
        4,
        "P1 SwordRecall must drop 4 Judgment Swords"
    );
    assert!(
        s.hazards
            .iter()
            .all(|h| h.kind == HazardKind::Slam && h.sky == Some(SkyKind::Sword))
    );
    // Resolve all 4 falling swords -> they plant into boss_arena.planted_swords!
    s.update_hazards(Fixed::from_int(2));
    assert!(s.hazards.is_empty());
    let planted_count = s
        .boss_arena
        .planted_swords
        .iter()
        .filter(|sw| sw.active)
        .count();
    assert_eq!(
        planted_count, 4,
        "landed Judgment Swords must plant into the floor"
    );
    assert!(
        s.boss_arena
            .planted_swords
            .iter()
            .filter(|sw| sw.active)
            .all(|sw| sw.timer == PLANTED_SWORD_DURATION && sw.total == PLANTED_SWORD_DURATION)
    );

    // Advance 1.15s -> still planted and now inside the final 0.55s crimson-gold glow warning window!
    for _ in 0..72 {
        s.update_boss_arena(FIXED_DT);
    }
    assert!(
        s.boss_arena
            .planted_swords
            .iter()
            .filter(|sw| sw.active)
            .all(|sw| sw.timer > Fixed::ZERO && sw.timer <= PLANTED_SWORD_WARN)
    );
    // Move Tyrant slightly and let the remaining timer expire -> all 4 swords recall toward Tyrant!
    s.enemies[0].x = f(1150);
    s.enemies[0].y = f(500);
    s.projectiles.clear();
    for _ in 0..45 {
        s.update_boss_arena(FIXED_DT);
    }
    assert!(
        s.boss_arena.planted_swords.iter().all(|sw| !sw.active),
        "recalled swords must clear from planted_swords"
    );
    let recalled: Vec<&Projectile> = s
        .projectiles
        .iter()
        .filter(|p| !p.from_player && p.style == ProjStyle::Sword)
        .collect();
    assert_eq!(
        recalled.len(),
        4,
        "all 4 planted swords must launch as crimson-gold ProjStyle::Sword recall projectiles"
    );
    // Every recalled sword must fly straight toward Tyrant at (1150, 500) -> positive vx!
    for sw in recalled {
        let to_tyrant = Fixed::atan2(f(500) - sw.y, f(1150) - sw.x);
        let vel_ang = Fixed::atan2(sw.vy, sw.vx);
        assert!(
            (to_tyrant - vel_ang).abs() < Fixed::from_ratio(1, 20),
            "recalled sword must fly straight back toward Tyrant"
        );
    }

    // 2. P2 KpiVerdict accelerates 4×3 KPI Checkerboard flip + fires 7-bolt Golden Scepter arc (zero MultiRing!).
    s.enemies[0].phase = 1;
    s.on_boss_phase_enter(0, 1);
    assert!(s.boss_arena.board.active);
    s.boss_arena.board.warn_timer = Fixed::from_ratio(11, 10);
    s.hazards.clear();
    s.projectiles.clear();
    s.spell_cd[0] = Fixed::ZERO;
    s.boss_spell(0);
    assert!(
        s.hazards.is_empty(),
        "KpiVerdict must never spawn generic purple MultiRing hazards"
    );
    assert!(
        s.boss_arena.board.warn_timer <= Fixed::from_ratio(7, 20),
        "KpiVerdict must accelerate KPI Checkerboard parity flip"
    );
    assert_eq!(
        s.projectiles
            .iter()
            .filter(|p| !p.from_player && p.style == ProjStyle::Star)
            .count(),
        7,
        "KpiVerdict must fire Tyrant's 7-bolt Golden Scepter arc"
    );

    // 3. P3 PayRaisePack pickup fires golden executive counter-wave (-6% HP, +35 posture, wipes bullets <= 180u)!
    s.enemies[0].phase = 2;
    s.on_boss_phase_enter(0, 2);
    let pack = s
        .boss_arena
        .nodes
        .iter()
        .find(|n| n.active && n.kind == BossNodeKind::PayRaisePack)
        .copied()
        .expect("Tyrant P3 spawns PayRaisePack");
    s.projectiles.clear();
    // Near enemy bullet (100u away -> wiped!) vs far enemy bullet (320u away -> spared!)
    s.spawn_enemy_shot(
        pack.x + f(100),
        pack.y,
        Fixed::ZERO,
        f(100),
        f(5),
        ProjStyle::Star,
    );
    s.spawn_enemy_shot(
        pack.x + f(320),
        pack.y,
        Fixed::ZERO,
        f(100),
        f(5),
        ProjStyle::Star,
    );
    s.player.shield = Fixed::ZERO;
    s.player.x = pack.x;
    s.player.y = pack.y;
    s.enemies[0].phase_invuln = Fixed::ZERO;
    let hp_before = s.enemies[0].hp;
    let posture_before = s.enemies[0].posture;
    s.update_boss_arena(FIXED_DT);
    assert_eq!(s.player.shield, s.player.max_shield);
    assert_eq!(s.active.root_mode_timer, f(5));
    assert_eq!(s.boss_arena.pay_raise_blast_flash, PAY_RAISE_BLAST_FLASH);
    assert_eq!(s.boss_arena.pay_raise_blast_origin, (pack.x, pack.y));
    assert!(
        s.enemies[0].hp < hp_before,
        "PayRaisePack golden counter-wave must chunk -6% HP on live Boss"
    );
    assert!(
        s.enemies[0].posture >= posture_before + f(35),
        "PayRaisePack golden counter-wave must slam +35 posture on live Boss"
    );
    assert_eq!(
        s.projectiles.iter().filter(|p| !p.from_player).count(),
        1,
        "PayRaisePack counter-wave must wipe enemy bullets within 180u while sparing distant ones"
    );
}

#[test]
fn batch_3_bosses_have_zero_generic_spell_cards() {
    use crate::data::MoveKind;
    let expected: [(EnemyId, [MoveKind; 3]); 4] = [
        (
            EnemyId::Golem,
            [
                MoveKind::MagmaFissure,
                MoveKind::MagmaFissure,
                MoveKind::ShatterQuake,
            ],
        ),
        (
            EnemyId::MergeHell,
            [
                MoveKind::MirrorSlash,
                MoveKind::MergeConflict,
                MoveKind::ForcePush,
            ],
        ),
        (
            EnemyId::ProdOutage,
            [
                MoveKind::BlackoutSnipe,
                MoveKind::BlackoutSnipe,
                MoveKind::BlackoutSnipe,
            ],
        ),
        (
            EnemyId::Tyrant,
            [
                MoveKind::SwordRecall,
                MoveKind::KpiVerdict,
                MoveKind::SwordRecall,
            ],
        ),
    ];
    for (boss, moves) in expected {
        for (phase, exp_mv) in moves.into_iter().enumerate() {
            let card = encounter_card(BossRole::Standard, boss, phase as u8)
                .unwrap_or_else(|| panic!("{boss:?} phase {phase} missing card"));
            assert!(
                !matches!(
                    card.mv,
                    MoveKind::SkyFall(_)
                        | MoveKind::ExpandRings
                        | MoveKind::MultiRing
                        | MoveKind::LaserSweep(_)
                        | MoveKind::BoxTrap(_)
                        | MoveKind::CodeRain
                        | MoveKind::SweepLine(_)
                ),
                "{boss:?} phase {phase} must not use generic move {:?}",
                card.mv
            );
            assert_eq!(
                card.mv, exp_mv,
                "{boss:?} phase {phase} must use signature Batch 3 move {exp_mv:?}"
            );
        }
    }
}

#[test]
fn debt_collector_lock_chain_armor_shell_debt_audit_and_chain_break_flash() {
    let f = Fixed::from_int;
    let mut s = Sim::new(cfg(WeaponId::Missile));
    s.world_props.clear();
    s.weapons.clear();
    s.grant_weapon(WeaponId::Missile, 2);
    s.player.x = f(500);
    s.player.y = f(500);
    s.player.invuln = f(10);
    let uid = s.spawn_debt_collector();
    let bi = s.enemies.iter().position(|e| e.uid == uid).unwrap();

    // 1. Unlocked DebtCollector has base armor 10 and 0 golden shell stacks.
    assert_eq!(s.effective_enemy_armor(bi), f(10));
    assert_eq!(s.boss_mechanic_shell_stacks(bi), 0);

    // 2. DebtAudit spawns BillDrone if missing, sweeps golden InterestChains, and drops AuditStamp gavel(s),
    //    scaling cleanly with `collectors_defeated`!
    s.hazards.clear();
    s.projectiles.clear();
    s.spell_cd[bi] = Fixed::ZERO;
    s.boss_spell(bi);
    assert!(
        s.boss_arena
            .nodes
            .iter()
            .any(|n| n.active && n.kind == BossNodeKind::BillDrone),
        "DebtAudit must ensure a live BillDrone counterplay target exists"
    );
    let chains_first = s
        .projectiles
        .iter()
        .filter(|p| !p.from_player && p.style == ProjStyle::InterestChain)
        .count();
    assert_eq!(
        chains_first, 3,
        "P1 DebtAudit (0 prior defeats) sweeps 3 InterestChains"
    );
    assert_eq!(s.hazards.len(), 1);
    assert_eq!(s.hazards[0].sky, Some(SkyKind::AuditStamp));

    // With 1 prior collector defeat: wider sweep + thematic repeat AuditStamp gavel & InterestChain pincer!
    s.debt.collectors_defeated = 1;
    s.hazards.clear();
    s.projectiles.clear();
    s.spell_cd[bi] = Fixed::ZERO;
    s.boss_spell(bi);
    let chains_repeat = s
        .projectiles
        .iter()
        .filter(|p| !p.from_player && p.style == ProjStyle::InterestChain)
        .count();
    assert!(
        chains_repeat > chains_first,
        "repeat DebtCollector must scale InterestChain sweep width ({chains_first} -> {chains_repeat})"
    );
    assert!(
        s.hazards.len() >= 2 && s.hazards.iter().all(|h| h.sky == Some(SkyKind::AuditStamp)),
        "repeat DebtCollector extra move must stay strictly thematic (AuditStamp gavels)"
    );

    // 3. Locking a player ring slot grants +6 golden audit-shell armor (10 -> 16) and 2 shell stacks!
    s.interest_chain_hit();
    assert!(s.boss_arena.locked_ring_slot.is_some());
    assert_eq!(
        s.effective_enemy_armor(bi),
        f(16),
        "locked slot must grant DebtCollector +6 golden shell armor (10 -> 16)"
    );
    assert_eq!(
        s.boss_mechanic_shell_stacks(bi),
        2,
        "locked slot must register 2 golden audit shell stacks"
    );

    // 4. Popping BillDrone snaps lock, shatters shell back to armor 10 / 0 stacks, and sets chain_break_flash!
    let drone = s
        .boss_arena
        .nodes
        .iter()
        .find(|n| n.active && n.kind == BossNodeKind::BillDrone)
        .copied()
        .expect("live BillDrone");
    assert!(s.hit_boss_node(drone.x, drone.y, f(30), f(200)));
    assert_eq!(s.boss_arena.locked_ring_slot, None);
    assert_eq!(s.effective_enemy_armor(bi), f(10));
    assert_eq!(s.boss_mechanic_shell_stacks(bi), 0);
    assert_eq!(s.boss_arena.chain_break_flash, CHAIN_BREAK_FLASH);
    assert_eq!(s.boss_arena.chain_break_origin, (drone.x, drone.y));
}

#[test]
fn nasdaq_behemoth_bull_vacuum_bear_crash_flip_flash_and_staircase_candlesticks() {
    let f = Fixed::from_int;
    let mut s = Sim::new(cfg(WeaponId::Missile));
    s.world_props.clear();
    s.weapons.clear();
    let uid = s.spawn_nasdaq_behemoth(f(800), f(500));
    let bi = s.enemies.iter().position(|e| e.uid == uid).unwrap();
    s.boss_arena.board.active = false;
    s.player.x = f(580);
    s.player.y = f(500);
    s.player.invuln = f(10);
    assert!(s.boss_arena.nasdaq_bull);

    // 1. Bull Green FOMO vacuum pulls player AND loose Material coins visibly toward the Bell Bull!
    s.spawn_pickup(PickupKind::Material, f(600), f(500), 5);
    let d_player_0 = dist(s.player.x, s.player.y, f(800), f(500));
    let d_coin_0 = dist(s.pickups[0].x, s.pickups[0].y, f(800), f(500));
    for _ in 0..30 {
        s.update_boss_arena(FIXED_DT);
    }
    let d_player_1 = dist(s.player.x, s.player.y, f(800), f(500));
    let d_coin_1 = dist(s.pickups[0].x, s.pickups[0].y, f(800), f(500));
    assert!(
        d_player_1 < d_player_0 - f(18),
        "Bull Green FOMO vacuum must pull player noticeably toward Bell Bull: {d_player_0} -> {d_player_1}"
    );
    assert!(
        d_coin_1 < d_coin_0 - f(28),
        "Bull Green FOMO vacuum must pull loose coins toward Bell Bull: {d_coin_0} -> {d_coin_1}"
    );
    // Dash bypasses Bull vacuum pull cleanly:
    s.dash.timer = Fixed::from_ratio(1, 5);
    let px_pre_dash = s.player.x;
    s.update_boss_arena(FIXED_DT);
    assert_eq!(s.player.x, px_pre_dash, "Bull pull must respect Dash");
    s.dash.timer = Fixed::ZERO;

    // 2. Flipping Bull -> Bear on the 6s cycle sets market_flip_flash (0.45s), blasts outward crash
    //    impulse on close players (< 260u), emits Explosion, and drops 3 descending staircase candlesticks!
    s.player.x = f(650);
    s.player.y = f(500);
    s.hazards.clear();
    let _ = s.drain_events();
    s.boss_arena.step_tick_cd = Fixed::from_ratio(59, 10);
    s.update_boss_arena(Fixed::from_ratio(2, 10));
    assert!(!s.boss_arena.nasdaq_bull, "6s cycle must flip Bull -> Bear");
    assert_eq!(s.boss_arena.market_flip_flash, MARKET_FLIP_FLASH);
    assert!(
        s.player.x < f(600),
        "Bear flip outward crash impulse must push close player away, got x={}",
        s.player.x
    );
    assert!(
        s.drain_events()
            .any(|ev| matches!(ev, SimEvent::Explosion { .. })),
        "Bear flip must emit Explosion event"
    );
    let bear_slams: Vec<&Hazard> = s
        .hazards
        .iter()
        .filter(|h| h.kind == HazardKind::Slam && h.sky == Some(SkyKind::AuditStamp))
        .collect();
    assert_eq!(
        bear_slams.len(),
        3,
        "Bull->Bear flip must drop 3 descending Bear Candlestick pillars"
    );
    for w in bear_slams.windows(2) {
        assert!(
            w[0].x < w[1].x && w[0].y < w[1].y,
            "Bear Candlestick pillars must form a descending staircase chart: {:?} -> {:?}",
            (w[0].x, w[0].y),
            (w[1].x, w[1].y)
        );
    }

    // 3. MoveKind::MarketFlip flips Bear -> Bull with market_flip_flash + Bull Star fan!
    s.boss_arena.market_flip_flash = Fixed::ZERO;
    s.projectiles.clear();
    s.spell_cd[bi] = Fixed::ZERO;
    s.boss_spell(bi);
    assert!(
        s.boss_arena.nasdaq_bull,
        "MarketFlip must flip Bear -> Bull"
    );
    assert_eq!(s.boss_arena.market_flip_flash, MARKET_FLIP_FLASH);
    assert!(
        s.projectiles
            .iter()
            .filter(|p| !p.from_player && p.style == ProjStyle::Star)
            .count()
            >= 5
    );

    // 4. P3 MoveKind::BearCrash forces Bear Red, sets market_flip_flash, blasts player away,
    //    and drops 4 descending staircase K-line candlestick pillars!
    s.enemies[bi].phase = 2;
    s.player.x = f(680);
    s.player.y = f(500);
    s.hazards.clear();
    s.boss_arena.market_flip_flash = Fixed::ZERO;
    s.spell_cd[bi] = Fixed::ZERO;
    s.boss_spell(bi);
    assert!(!s.boss_arena.nasdaq_bull, "BearCrash must force Bear Red");
    assert_eq!(s.boss_arena.market_flip_flash, MARKET_FLIP_FLASH);
    assert!(
        s.player.x < f(630),
        "BearCrash must push close player outward"
    );
    let p3_slams: Vec<&Hazard> = s
        .hazards
        .iter()
        .filter(|h| h.kind == HazardKind::Slam && h.sky == Some(SkyKind::AuditStamp))
        .collect();
    assert_eq!(
        p3_slams.len(),
        4,
        "P3 BearCrash must drop 4 descending staircase candlestick pillars"
    );
    for w in p3_slams.windows(2) {
        assert!(w[0].x < w[1].x && w[0].y < w[1].y);
    }
}

#[test]
fn undefined_404_glitch_morph_flash_and_void_rift_warning_active_sanctuary() {
    let f = Fixed::from_int;
    let mut s = Sim::new(cfg(WeaponId::Missile));
    s.world_props.clear();
    s.weapons.clear();
    s.player.shield = Fixed::ZERO;
    s.player.invuln = Fixed::ZERO;
    s.stats.values[crate::data::Stat::Dodge as usize] = 0;

    let uid = s.spawn_undefined_404(f(800), f(500));
    let bi = s.enemies.iter().position(|e| e.uid == uid).unwrap();
    let initial_kind = s.enemies[bi].kind;

    // 1. P1 MoveKind::GlitchMorph shifts silhouette, sets glitch_morph_flash (0.45s),
    //    and fires wall-rebounding BSOD glitch shards with zero generic floor clutter!
    s.hazards.clear();
    s.projectiles.clear();
    s.spell_cd[bi] = Fixed::ZERO;
    s.boss_spell(bi);
    assert_ne!(
        s.enemies[bi].kind, initial_kind,
        "GlitchMorph must morph Undefined404 silhouette"
    );
    assert_eq!(s.boss_arena.glitch_morph_flash, GLITCH_MORPH_FLASH);
    assert!(
        s.hazards.is_empty(),
        "GlitchMorph must emit zero generic CodeRain/CrossSlash clutter"
    );
    assert!(
        s.projectiles
            .iter()
            .filter(|p| !p.from_player && p.style == ProjStyle::Bsod && p.bounce_left == 1)
            .count()
            >= 6
    );

    // 2. P3 MoveKind::VoidCorrupt tears open 4 corrupted mosaic VoidRift floor patches
    //    (radius 68u, warn 0.90s, life 3.20s) + always spawns a live emerald ApprovalZone dome!
    s.enemies[bi].phase = 2;
    s.boss_arena.nodes = [BossNode::default(); MAX_BOSS_NODES];
    s.boss_arena.void_rifts = [VoidRift::default(); MAX_VOID_RIFTS];
    s.spell_cd[bi] = Fixed::ZERO;
    s.boss_spell(bi);
    let active_rifts: Vec<VoidRift> = s
        .boss_arena
        .void_rifts
        .iter()
        .copied()
        .filter(|r| r.active)
        .collect();
    assert_eq!(
        active_rifts.len(),
        4,
        "P3 VoidCorrupt must tear open 4 VoidRifts"
    );
    assert!(active_rifts.iter().all(|r| r.radius == VOID_RIFT_RADIUS
        && r.warn_timer == VOID_RIFT_WARN
        && r.life == VOID_RIFT_LIFE));
    assert!(
        s.boss_arena
            .nodes
            .iter()
            .any(|n| n.active && n.kind == BossNodeKind::ApprovalZone),
        "VoidCorrupt must always accompany VoidRifts with a live emerald ApprovalZone sanctuary dome"
    );

    // 3. Standing directly inside a warning VoidRift deals ZERO damage until 0.90s warning finishes!
    let target = active_rifts[0];
    s.player.x = target.x;
    s.player.y = target.y;
    let hp0 = s.player.hp;
    for _ in 0..40 {
        s.update_boss_arena(FIXED_DT);
    }
    assert!(s.boss_arena.void_rifts[0].warn_timer > Fixed::ZERO);
    assert_eq!(
        s.player.hp, hp0,
        "VoidRift warning telegraph must deal zero damage before opening"
    );

    // 4. Advance past 0.90s warning -> active VoidRift damages unshielded/non-dashing player!
    for _ in 0..20 {
        s.update_boss_arena(FIXED_DT);
    }
    assert_eq!(s.boss_arena.void_rifts[0].warn_timer, Fixed::ZERO);
    assert!(s.player_in_void_rift());
    assert!(
        s.player.hp < hp0,
        "stepping inside an active VoidRift must damage unshielded non-dashing player"
    );

    // 5. ApprovalZone sanctuary dome completely blocks VoidRift damage & pulses approval_block_flash!
    s.player.invuln = Fixed::ZERO;
    s.boss_arena.void_rift_tick_cd = Fixed::ZERO;
    s.boss_arena.approval_block_flash = Fixed::ZERO;
    s.boss_arena.nodes[0] = BossNode {
        active: true,
        kind: BossNodeKind::ApprovalZone,
        x: target.x,
        y: target.y,
        radius: f(72),
        hp: Fixed::ONE,
        max_hp: Fixed::ONE,
        timer: f(5),
        aux: Fixed::ZERO,
    };
    let hp_shielded = s.player.hp;
    s.update_boss_arena(FIXED_DT);
    assert_eq!(
        s.player.hp, hp_shielded,
        "ApprovalZone sanctuary dome must block VoidRift floor damage"
    );
    assert!(s.boss_arena.approval_block_flash > Fixed::ZERO);

    // 6. Dashing also bypasses active VoidRift damage cleanly!
    s.boss_arena.nodes[0].active = false;
    s.boss_arena.void_rift_tick_cd = Fixed::ZERO;
    s.dash.timer = Fixed::from_ratio(1, 5);
    s.update_boss_arena(FIXED_DT);
    assert_eq!(
        s.player.hp, hp_shielded,
        "Dash i-frames must bypass VoidRift floor damage"
    );
    s.dash.timer = Fixed::ZERO;

    // 7. After 3.20s active life elapses, VoidRifts expire cleanly.
    s.update_boss_arena(Fixed::from_int(4));
    assert!(s.boss_arena.void_rifts.iter().all(|r| !r.active));
}

#[test]
fn legacy_monolith_zero_rotating_laser_sql_grid_lock_and_db_shard_armor_wall() {
    let f = Fixed::from_int;
    let mut s = Sim::new(cfg(WeaponId::Missile));
    s.world_props.clear();
    s.weapons.clear();
    s.player.shield = Fixed::ZERO;
    s.player.invuln = Fixed::ZERO;
    s.stats.values[crate::data::Stat::Dodge as usize] = 0;

    let uid = s.spawn_legacy_monolith(f(800), f(500));
    let bi = s.enemies.iter().position(|e| e.uid == uid).unwrap();
    s.boss_arena.gimmick_timer = f(30);

    // 1. Linked DB Shard Shield Wall: base armor 18 + 5 per live DbShard = 33 (3 stacks)!
    assert_eq!(s.boss_mechanic_shell_stacks(bi), 3);
    assert_eq!(
        s.effective_enemy_armor(bi),
        f(18 + 15),
        "3 live DbShards must grant LegacyMonolith +15 mainframe armor (18 -> 33)"
    );

    // 2. P1 SqlGridLock activates 2 orthogonal lanes (zero BossLaser!) with generous safe corridors.
    s.spell_cd[bi] = Fixed::ZERO;
    s.boss_spell(bi);
    assert!(
        !s.boss_arena.laser.active,
        "LegacyMonolith must NEVER spawn a rotating BossLaser"
    );
    let g1 = s.boss_arena.sql_grid;
    assert!(g1.active);
    assert_eq!(g1.lane_count, 2, "P1 SqlGridLock must lock 2 lanes");
    assert_eq!(g1.half_width, SQL_GRID_HALF_WIDTH);
    assert_eq!(g1.warn_timer, SQL_GRID_WARN);
    assert_eq!(g1.warn_total, SQL_GRID_WARN);
    assert!(
        (g1.lanes[1] - g1.lanes[0]).abs() >= f(160),
        "SQL lanes must leave generous safe corridors between them"
    );

    // Position player right inside locked lane 0 -> fires after 1.05s warn, damages player, sets fire_flash 0.40s!
    if g1.horizontal {
        s.player.x = f(500);
        s.player.y = g1.lanes[0];
    } else {
        s.player.x = g1.lanes[0];
        s.player.y = f(500);
    }
    assert!(s.point_in_sql_grid_lane(s.player.x, s.player.y, s.player.radius));
    let hp0 = s.player.hp;
    let _ = s.drain_events();
    for _ in 0..69 {
        s.update_boss_arena(FIXED_DT);
    }
    assert_eq!(s.boss_arena.sql_grid.warn_timer, Fixed::ZERO);
    assert!(
        s.boss_arena.sql_grid.fire_flash > Fixed::ZERO,
        "firing SqlGridLock must activate fire_flash"
    );
    assert!(
        s.player.hp < hp0,
        "locked SQL beam lane must damage unshielded player"
    );
    assert!(
        s.drain_events()
            .any(|ev| matches!(ev, SimEvent::BossAccent { .. })),
        "firing SqlGridLock must emit BossAccent"
    );

    // Wait out fire_flash -> deactivates cleanly.
    for _ in 0..30 {
        s.update_boss_arena(FIXED_DT);
    }
    assert!(!s.boss_arena.sql_grid.active);

    // 3. P2 SqlGridLock escalates to 3 lanes in the perpendicular orientation, sparing safe corridors!
    s.enemies[bi].phase = 1;
    s.on_boss_phase_enter(bi, 1);
    assert!(
        !s.boss_arena.laser.active,
        "P2 phase entry must never start BossLaser"
    );
    let g2 = s.boss_arena.sql_grid;
    assert!(g2.active && g2.lane_count == 3);
    assert_ne!(
        g2.horizontal, g1.horizontal,
        "subsequent SqlGridLock casts must alternate horizontal <-> vertical"
    );
    // Place player squarely in the safe corridor halfway between lane 0 and lane 1:
    let safe_mid = (g2.lanes[0] + g2.lanes[1]) * Fixed::HALF;
    if g2.horizontal {
        s.player.x = f(500);
        s.player.y = safe_mid;
    } else {
        s.player.x = safe_mid;
        s.player.y = f(500);
    }
    assert!(!s.point_in_sql_grid_lane(s.player.x, s.player.y, s.player.radius));
    s.player.invuln = Fixed::ZERO;
    let hp_safe = s.player.hp;
    for _ in 0..70 {
        s.update_boss_arena(FIXED_DT);
    }
    assert_eq!(s.boss_arena.sql_grid.warn_timer, Fixed::ZERO);
    assert!(s.boss_arena.sql_grid.fire_flash > Fixed::ZERO);
    assert_eq!(
        s.player.hp, hp_safe,
        "standing in the safe corridor between SQL lanes must take ZERO damage"
    );

    // Also confirm ApprovalZone blocks a locked SQL lane cleanly:
    for _ in 0..30 {
        s.update_boss_arena(FIXED_DT);
    }
    s.enemies[bi].phase = 2;
    s.spell_cd[bi] = Fixed::ZERO;
    s.boss_spell(bi);
    let g3_beat1 = s.boss_arena.sql_grid;
    assert!(g3_beat1.active && g3_beat1.lane_count == 3);
    if g3_beat1.horizontal {
        s.player.x = f(500);
        s.player.y = g3_beat1.lanes[0];
    } else {
        s.player.x = g3_beat1.lanes[0];
        s.player.y = f(500);
    }
    s.spawn_boss_node(BossNode {
        active: true,
        kind: BossNodeKind::ApprovalZone,
        x: s.player.x,
        y: s.player.y,
        radius: f(72),
        hp: Fixed::ONE,
        max_hp: Fixed::ONE,
        timer: f(5),
        aux: Fixed::ZERO,
    });
    s.boss_arena.approval_block_flash = Fixed::ZERO;
    for _ in 0..70 {
        s.update_boss_arena(FIXED_DT);
    }
    assert_eq!(
        s.player.hp, hp_safe,
        "ApprovalZone must shield against SQL Table-Lock beams"
    );
    assert!(s.boss_arena.approval_block_flash > Fixed::ZERO);

    // 4. P3 alternating H + V cross-lock: once Beat 1's fire_flash ends, Beat 2 fires perpendicular!
    for _ in 0..30 {
        s.update_boss_arena(FIXED_DT);
    }
    let g3_beat2 = s.boss_arena.sql_grid;
    assert!(
        g3_beat2.active && g3_beat2.horizontal != g3_beat1.horizontal && g3_beat2.lane_count == 3,
        "P3 SqlGridLock must chain into an alternating perpendicular H<->V cross-lock!"
    );

    // 5. Shattering DB Shards flashes shard_break_flash + origin, drops +5 armor each, and 3/3 staggers 4s!
    let shards: Vec<(Fixed, Fixed)> = s
        .boss_arena
        .nodes
        .iter()
        .filter(|n| n.active && n.kind == BossNodeKind::DbShard)
        .map(|n| (n.x, n.y))
        .collect();
    assert_eq!(shards.len(), 3);
    assert!(s.hit_boss_node(shards[0].0, shards[0].1, f(30), f(300)));
    assert_eq!(s.boss_arena.shard_break_flash, SHARD_BREAK_FLASH);
    assert_eq!(s.boss_arena.shard_break_origin, shards[0]);
    assert_eq!(s.effective_enemy_armor(bi), f(18 + 10));
    assert_eq!(s.boss_mechanic_shell_stacks(bi), 2);
    assert!(s.hit_boss_node(shards[1].0, shards[1].1, f(30), f(300)));
    assert!(s.hit_boss_node(shards[2].0, shards[2].1, f(30), f(300)));
    assert_eq!(s.effective_enemy_armor(bi), f(18));
    assert_eq!(s.boss_mechanic_shell_stacks(bi), 0);
    assert_eq!(s.enemies[bi].stagger_timer, f(4));
    assert!(
        !s.boss_arena.sql_grid.active && !s.boss_arena.laser.active,
        "4s BSOD Stagger on LegacyMonolith must interrupt SqlGridLock and keep laser inactive"
    );
}

#[test]
fn batch_4_special_bosses_and_all_16_bosses_have_signature_spell_cards() {
    use crate::data::MoveKind;
    // 1. All 4 Batch 4 special/hidden bosses use exclusively their new signature MoveKinds.
    let special_expected: [(BossRole, EnemyId, [MoveKind; 3]); 4] = [
        (
            BossRole::DebtCollector,
            EnemyId::Tyrant,
            [
                MoveKind::DebtAudit,
                MoveKind::DebtAudit,
                MoveKind::DebtAudit,
            ],
        ),
        (
            BossRole::NasdaqBehemoth,
            EnemyId::Tyrant,
            [
                MoveKind::MarketFlip,
                MoveKind::MarketFlip,
                MoveKind::BearCrash,
            ],
        ),
        (
            BossRole::LegacyMonolith,
            EnemyId::Golem,
            [
                MoveKind::SqlGridLock,
                MoveKind::SqlGridLock,
                MoveKind::SqlGridLock,
            ],
        ),
        (
            BossRole::Undefined404,
            EnemyId::ProdOutage,
            [
                MoveKind::GlitchMorph,
                MoveKind::GlitchMorph,
                MoveKind::VoidCorrupt,
            ],
        ),
    ];
    for (role, hull, moves) in special_expected {
        for (phase, exp_mv) in moves.into_iter().enumerate() {
            let card = encounter_card(role, hull, phase as u8)
                .unwrap_or_else(|| panic!("{role:?} phase {phase} missing card"));
            assert!(
                !matches!(
                    card.mv,
                    MoveKind::SkyFall(_)
                        | MoveKind::MultiRing
                        | MoveKind::ExpandRings
                        | MoveKind::LaserSweep(_)
                        | MoveKind::SweepLine(_)
                        | MoveKind::BoxTrap(_)
                        | MoveKind::CodeRain
                        | MoveKind::CrossSlash(_)
                        | MoveKind::MergeConflict
                ),
                "{role:?} phase {phase} must not use generic move {:?}",
                card.mv
            );
            assert_eq!(
                card.mv, exp_mv,
                "{role:?} phase {phase} must use Batch 4 signature move {exp_mv:?}"
            );
        }
    }

    // 2. Across ALL 12 standard bosses too, ZERO generic SkyFall/MultiRing/ExpandRings/LaserSweep/SweepLine/BoxTrap/CodeRain cards remain!
    for boss in [
        EnemyId::TheDeadline,
        EnemyId::Butcher,
        EnemyId::KunIdol,
        EnemyId::ScopeCreep,
        EnemyId::MilkFrogKing,
        EnemyId::Brood,
        EnemyId::TheBurnout,
        EnemyId::PieChartOverlord,
        EnemyId::MergeHell,
        EnemyId::Golem,
        EnemyId::ProdOutage,
        EnemyId::Tyrant,
    ] {
        for phase in 0..3u8 {
            let card = encounter_card(BossRole::Standard, boss, phase)
                .unwrap_or_else(|| panic!("{boss:?} phase {phase} missing card"));
            assert!(
                !matches!(
                    card.mv,
                    MoveKind::SkyFall(_)
                        | MoveKind::MultiRing
                        | MoveKind::ExpandRings
                        | MoveKind::LaserSweep(_)
                        | MoveKind::SweepLine(_)
                        | MoveKind::BoxTrap(_)
                        | MoveKind::CodeRain
                ),
                "{boss:?} phase {phase} must have zero generic filler cards, found {:?}",
                card.mv
            );
        }
    }
}

#[test]
fn v131_boss_v2_mechanics_and_decoy_taunt_polish() {
    use crate::sim::boss_ai::{BOSS_PHASE_INVULN, BossNode, BossNodeKind};
    use crate::sim::pickups::{Hazard, HazardKind};

    let f = Fixed::from_int;
    let zero_move = MoveInput {
        x: Fixed::ZERO,
        y: Fixed::ZERO,
    };

    // 1. PieChartOverlord PieSlice grants real +4 armor per active slice.
    {
        let mut s = boss_room(EnemyId::PieChartOverlord);
        let bi = 0;
        s.boss_arena.nodes = [BossNode::default(); crate::sim::MAX_BOSS_NODES];
        let base_armor = s.effective_enemy_armor(bi);
        assert_eq!(base_armor, f(11));
        for (k, slot) in s.boss_arena.nodes.iter_mut().enumerate().take(2) {
            *slot = BossNode {
                active: true,
                kind: BossNodeKind::PieSlice,
                x: f(520 + k as i32 * 220),
                y: f(360),
                radius: f(23),
                hp: f(46),
                max_hp: f(46),
                timer: f(9),
                aux: Fixed::ZERO,
            };
        }
        assert_eq!(
            s.effective_enemy_armor(bi),
            base_armor + f(8),
            "2 live PieSlices must grant +8 effective armor"
        );
        s.boss_arena.nodes[0].active = false;
        assert_eq!(s.effective_enemy_armor(bi), base_armor + f(4));
    }

    // 2. ApprovalZone blocks HazardKind::Explosion & Laugh and emits BossDomeChime.
    {
        let mut s = Sim::new(cfg(WeaponId::Missile));
        s.world_props.clear();
        s.weapons.clear();
        s.enemies.clear();
        s.player.x = f(640);
        s.player.y = f(360);
        s.player.shield = Fixed::ZERO;
        s.player.invuln = Fixed::ZERO;
        s.stats.values[crate::data::Stat::Dodge as usize] = 0;
        let hp_before = s.player.hp;
        s.boss_arena.nodes[0] = BossNode {
            active: true,
            kind: BossNodeKind::ApprovalZone,
            x: f(640),
            y: f(360),
            radius: f(76),
            hp: f(999),
            max_hp: f(999),
            timer: f(10),
            aux: Fixed::ZERO,
        };
        s.step(FIXED_DT, zero_move);
        assert!(
            s.drain_events()
                .any(|e| matches!(e, SimEvent::BossDomeChime)),
            "entering ApprovalZone should emit BossDomeChime"
        );
        s.boss_arena.approval_block_flash = Fixed::ZERO;
        for kind in [HazardKind::Explosion, HazardKind::Laugh] {
            s.add_hazard(Hazard {
                x: f(640),
                y: f(360),
                radius: f(80),
                delay: FIXED_DT,
                total: FIXED_DT,
                damage: f(25),
                kind,
                sky: None,
                palm: false,
                prop_ambush: false,
            });
        }
        s.step(FIXED_DT, zero_move);
        s.step(FIXED_DT, zero_move);
        assert_eq!(
            s.player.hp, hp_before,
            "ApprovalZone dome must block both Explosion and Laugh hazards"
        );
        assert!(s.boss_arena.approval_block_flash > Fixed::ZERO);
    }

    // 3. Boss Phase Gate grants 0.45s invuln and pushes back a player hugging the Boss.
    {
        assert_eq!(BOSS_PHASE_INVULN, Fixed::from_ratio(9, 20));
        let mut s = Sim::new(cfg(WeaponId::Missile));
        s.world_props.clear();
        s.weapons.clear();
        s.enemies.clear();
        s.spawn_enemy(EnemyId::Butcher, f(640), f(360), false);
        let bi = 0;
        let (bx, by) = (s.enemies[bi].x, s.enemies[bi].y);
        s.player.x = bx + f(18);
        s.player.y = by;
        let d_before = crate::sim::dist(bx, by, s.player.x, s.player.y);
        let big = s.enemies[bi].max_hp * 2;
        s.counter_damage(bi, big);
        assert_eq!(s.enemies[bi].phase, 1);
        assert_eq!(s.enemies[bi].phase_invuln, BOSS_PHASE_INVULN);
        let d_after = crate::sim::dist(s.enemies[bi].x, s.enemies[bi].y, s.player.x, s.player.y);
        assert!(
            d_after > d_before + f(10),
            "phase transition must push back hugging player: before={d_before:?} after={d_after:?}"
        );
    }

    // 4. ProdOutage P3 entry re-ignites blackout with ZERO legacy BossRing hazards.
    {
        let mut s = boss_room(EnemyId::ProdOutage);
        s.hazards.clear();
        let bi = 0;
        s.enemies[bi].state = crate::sim::AiState::Chase;
        s.enemies[bi].phase = 1;
        s.enemies[bi].hp = s.enemies[bi].max_hp * Fixed::from_ratio(20, 100);
        s.step(FIXED_DT, zero_move);
        assert_eq!(s.enemies[bi].phase, 2);
        assert!(s.boss_arena.blackout);
        assert!(
            !s.hazards.iter().any(|h| h.kind == HazardKind::BossRing),
            "ProdOutage P3 must not spawn legacy concentric BossRing circles"
        );
    }

    // 5. DebtCollector HP scales with boss_gear_factor().
    {
        let mut bare = Sim::new(cfg(WeaponId::Missile));
        bare.enemies.clear();
        bare.wave = 8;
        let bare_uid = bare.spawn_debt_collector();
        let bare_hp = bare
            .enemies
            .iter()
            .find(|e| e.uid == bare_uid)
            .expect("bare collector")
            .max_hp;

        let mut geared = Sim::new(cfg(WeaponId::Missile));
        geared.enemies.clear();
        geared.wave = 8;
        for _ in 0..5 {
            geared.grant_weapon(WeaponId::Fireball, 4);
        }
        geared.recompute_stats();
        assert!(geared.boss_gear_factor() > bare.boss_gear_factor());
        let geared_uid = geared.spawn_debt_collector();
        let geared_hp = geared
            .enemies
            .iter()
            .find(|e| e.uid == geared_uid)
            .expect("geared collector")
            .max_hp;
        assert!(
            geared_hp > bare_hp,
            "DebtCollector HP must scale with boss_gear_factor: geared={geared_hp:?} bare={bare_hp:?}"
        );
    }

    // 6. DecoyDummy redirects enemy chase & ranged aim toward decoy without hurting player at decoy.
    {
        let mut s = Sim::new(cfg(WeaponId::Missile));
        s.world_props.clear();
        s.weapons.clear();
        s.enemies.clear();
        s.projectiles.clear();
        s.player.x = f(900);
        s.player.y = f(360);
        s.player.invuln = Fixed::ZERO;
        let hp_before = s.player.hp;
        s.active.decoy = crate::sim::active::DecoyState {
            active: true,
            x: f(360),
            y: f(360),
            timer: f(5),
        };
        push_enemy(&mut s, EnemyId::Chaser, f(500), f(360), f(100));
        push_enemy(&mut s, EnemyId::Shooter, f(520), f(360), f(100));
        s.enemies[0].state = crate::sim::AiState::Chase;
        s.enemies[1].state = crate::sim::AiState::Chase;
        s.enemies[1].attack_cd = Fixed::ZERO;
        let chaser_x0 = s.enemies[0].x;
        for _ in 0..8 {
            s.step(FIXED_DT, zero_move);
        }
        assert!(
            s.enemies[0].x < chaser_x0 - f(4),
            "Chaser must run LEFT toward decoy (x=360), not RIGHT toward player (x=900): x0={chaser_x0:?} x1={:?}",
            s.enemies[0].x
        );
        let shooter_shot = s
            .projectiles
            .iter()
            .find(|p| !p.from_player)
            .expect("shooter fired at decoy");
        assert!(
            shooter_shot.vx < Fixed::ZERO,
            "Shooter bullet must aim LEFT toward decoy, got vx={:?}",
            shooter_shot.vx
        );
        assert_eq!(s.player.hp, hp_before);
    }

    // 7. New Boss v2 audio events & recoil flashes (CoolZone sizzle, AlarmNode & FrogTotem
    //    recoil flashes, Basketball wall bounce).
    {
        let mut s = boss_room(EnemyId::TheBurnout);
        s.enemies[0].phase = 0;
        s.boss_arena.heat_pct = f(60);
        s.boss_arena.player_in_cool_zone = false;
        s.boss_arena.cool_quench_flash = Fixed::ZERO;
        s.player.x = f(420);
        s.player.y = f(360);
        s.boss_arena.nodes[0] = BossNode {
            active: true,
            kind: BossNodeKind::CoolZone,
            x: f(420),
            y: f(360),
            radius: f(80),
            hp: f(999),
            max_hp: f(999),
            timer: f(10),
            aux: Fixed::ZERO,
        };
        s.step(FIXED_DT, zero_move);
        assert!(
            s.drain_events()
                .any(|e| matches!(e, SimEvent::BossQuenchSizzle)),
            "entering CoolZone while hot must emit BossQuenchSizzle"
        );

        // AlarmNode & FrogTotem shatter recoil flashes
        s.on_boss_node_destroyed(BossNodeKind::AlarmNode, f(500), f(300));
        assert!(s.alarm_rebound_flash > Fixed::ZERO);
        s.on_boss_node_destroyed(BossNodeKind::FrogTotem, f(520), f(320));
        assert!(s.frog_rebound_flash > Fixed::ZERO);

        // Basketball wall bounce emits BossBallBounce
        s.projectiles.clear();
        s.spawn_enemy_bouncy_shot(
            f(10),
            f(360),
            Fixed::PI,
            f(400),
            f(8),
            crate::sim::ProjStyle::Basketball,
            2,
        );
        s.step(FIXED_DT, zero_move);
        assert!(
            s.drain_events()
                .any(|e| matches!(e, SimEvent::BossBallBounce)),
            "Basketball wall bounce must emit BossBallBounce"
        );
    }
}
