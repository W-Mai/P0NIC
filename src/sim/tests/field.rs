use super::*;
use crate::data::WAVES;
const F: fn(i32) -> Fixed = Fixed::from_int;
const WAIT: MoveInput = MoveInput {
    x: Fixed::ZERO,
    y: Fixed::ZERO,
};

fn stage(wave: u32) -> Sim {
    let mut s = Sim::new(cfg(WeaponId::ShortArrow));
    s.wave = wave;
    s.wave_time = F(4);
    s.wave_len = WAVES[(wave - 1) as usize].duration;
    s.player.shield = Fixed::ZERO;
    s.player.invuln = Fixed::ZERO;
    s.world_props.clear();
    s.player.x = F(800);
    s.player.y = F(500);
    push_enemy(&mut s, EnemyId::Runner, F(990), F(500), F(100));
    s.drain_events().for_each(drop);
    s
}

fn resume(s: &Sim) -> Sim {
    let mut save = vec![];
    assert!(s.save_checkpoint(&mut save));
    let next = Sim::load_checkpoint(&save).unwrap();
    assert_eq!(s.hazards, next.hazards);
    next
}

#[test]
fn every_late_wave_has_a_distinct_roster_and_keeps_the_spawn_budget_rng() {
    for wave in 13..=20 {
        let mut s = stage(wave);
        let def = s.wave_def();
        assert!(
            WAVES[12..(wave as usize - 1)]
                .iter()
                .all(|w| w.pool != def.pool)
        );
        assert!(
            def.pool
                .iter()
                .all(|(id, weight)| !id.def().boss && *weight > 0)
        );
        let mut reference = stage(wave);
        for n in 0..64 {
            s.wave_time = F(n);
            let (x, y) = s.wave_entry();
            reference.edge_point();
            assert!(x >= F(24) && x <= ARENA_W - F(24) && y >= F(24) && y <= ARENA_H - F(24));
            if wave == 17 {
                assert!(x == F(24) || x == ARENA_W - F(24));
            }
            s.player.x = x;
            s.player.y = y;
        }
        assert_eq!(s.rng.next_fixed(), reference.rng.next_fixed());
    }
}

#[test]
fn each_beat_and_each_echo_is_issued_once_at_30_60_and_120_hz() {
    for hz in [30, 60, 120] {
        let mut s = stage(16);
        s.wave_time = Fixed::ZERO;
        let mut warnings = 0;
        let mut hits = 0;
        for i in 1..=7 * hz {
            let t = Fixed::from_ratio(i, hz);
            let dt = t - s.wave_time;
            s.wave_time = t;
            s.player.x = F(800) + (t - F(4)) * 160;
            s.update_hazards(dt);
            s.schedule_field(dt);
            for e in s.drain_events() {
                match e {
                    SimEvent::FieldWarning => warnings += 1,
                    SimEvent::FieldStrike(_) => hits += 1,
                    _ => {}
                }
            }
        }
        assert_eq!((warnings, hits), (1, 3), "hz={hz}");
        assert!(s.hazards.is_empty());
        assert!(s.injuries[0].is_none());
    }
    let mut still = stage(16);
    still.schedule_field(FIXED_DT);
    for _ in 0..64 {
        still.wave_time += FIXED_DT;
        still.update_hazards(FIXED_DT);
        still.schedule_field(FIXED_DT);
    }
    assert_eq!(
        still.hazards.len(),
        1,
        "Do not stack marks on a stationary player"
    );
}

#[test]
fn a_strip_hits_along_its_length_and_rehearses_the_actual_escape() {
    let mut s = stage(14);
    s.player.hp = Fixed::ONE;
    s.schedule_field(FIXED_DT);
    assert_eq!(s.field_cue(), Some(FieldCue::Row));
    let mut s = resume(&s);
    s.player.x = F(1200);
    s.update_hazards(F(2));
    assert_eq!(s.enemies[0].chill, F(2));
    s.check_player_death();
    let h = s.final_hit().unwrap();
    assert!(matches!(
        h.threat,
        Threat::Area(Hazard {
            kind: HazardKind::Field(FieldEvent::Row(..)),
            ..
        })
    ));
    for (dir, escape) in [
        (WAIT, false),
        (
            MoveInput {
                x: Fixed::ZERO,
                y: Fixed::ONE,
            },
            true,
        ),
    ] {
        let mut retry = s.rehearse().unwrap();
        for _ in 0..120 {
            retry.rehearse_tick(FIXED_DT, dir);
        }
        assert_eq!(retry.drill.unwrap().avoided, Some(escape));
    }
}

#[test]
fn hover_dash_and_cover_avoid_the_strike_even_if_glass_breaks() {
    for avoid in 0..3 {
        let mut s = stage(14);
        s.wave_time = F(12);
        s.schedule_field(FIXED_DT);
        assert_eq!(s.field_cue(), Some(FieldCue::Column));
        let hp = s.player.hp;
        if avoid == 0 {
            assert!(s.grant_item(ItemId::LieFlat, 1));
        }
        if avoid == 1 {
            assert!(s.trigger_dash(MoveInput {
                x: Fixed::ONE,
                y: Fixed::ZERO
            }));
        }
        if avoid == 2 {
            s.player.x += F(80);
        }
        s.update_hazards(F(2));
        assert_eq!(s.player.hp, hp);
    }
    let mut s = stage(14);
    // Glass is a tower partition. Classic route arenas only have low
    // plinths and gaps which never stop a ground warning.
    s.tower.active = true;
    s.tower.active_combat_room = Some(0);
    s.tower.floor = 4;
    s.tower.combat_wave_timer = F(2);
    s.tower.rooms[0] = RoomDef {
        active: true,
        kind: RoomKind::CombatCubicles,
        w: 20,
        h: 12,
        ..Default::default()
    };
    s.tower.room_count = 1;
    for c in 0..20 {
        s.tower.set_tile(c, 6, TileKind::Floor);
    }
    s.tower.set_tile(11, 6, TileKind::WallGlass);
    s.schedule_field(FIXED_DT);
    let line = s.hazards[0];
    s.tower.set_tile(11, 6, TileKind::Floor);
    assert!(!s.field_hit(line, F(910), F(500), F(12)));
    assert!(s.field_hit(line, F(865), F(500), F(12)));
    s.player.x = F(990);
    let hp = s.player.hp;
    s.update_hazards(F(2));
    assert_eq!(s.player.hp, hp);
    assert_eq!(s.enemies[0].chill, Fixed::ZERO);
}

#[test]
fn a_relay_needs_one_continuous_hold_and_only_clears_local_hostile_shots() {
    let mut s = stage(13);
    s.schedule_field(FIXED_DT);
    assert_eq!(s.field_cue(), Some(FieldCue::Relay));
    let h = s.hazards[0];
    for delta in [30, 255, 256, -80] {
        s.spawn_enemy_shot(
            h.x + F(delta),
            h.y,
            Fixed::ZERO,
            F(40),
            F(5),
            ProjStyle::Rice,
        );
    }
    s.projectiles[3].from_player = true;
    let quarter = Fixed::from_ratio(1, 4);
    (s.player.x, s.player.y) = (h.x, h.y);
    s.update_hazards(quarter);
    s.player.x += F(80);
    s.update_hazards(FIXED_DT);
    s.player.x = h.x;
    s.update_hazards(quarter);
    assert_eq!(s.projectiles.len(), 4);
    let mut s = resume(&s);
    s.update_hazards(quarter);
    assert_eq!(s.field_cue(), None);
    assert_eq!(s.projectiles.len(), 2);
    assert!(
        s.projectiles
            .iter()
            .all(|p| p.from_player || p.x == h.x + F(256))
    );
    assert_eq!(
        s.drain_events()
            .filter(|e| matches!(e, SimEvent::FieldDischarged { .. }))
            .count(),
        1
    );
}

#[test]
fn a_carrier_tracks_its_uid_across_enemy_removal_and_interrupts_only_once() {
    let mut s = stage(19);
    push_enemy(&mut s, EnemyId::Runner, F(650), F(500), F(3));
    s.schedule_field(FIXED_DT);
    assert_eq!(s.field_cue(), Some(FieldCue::Carrier));
    s.enemies[0].x += F(20);
    s.update_hazards(FIXED_DT);
    assert_eq!(s.hazards[0].x, s.enemies[0].x);
    let mut missed = resume(&s);
    missed.update_hazards(F(4));
    assert_eq!(missed.projectiles.len(), 8);
    assert!(missed.hazards.is_empty());
    s.enemies.swap_remove(0);
    s.update_hazards(FIXED_DT);
    s.update_hazards(F(4));
    assert!(s.projectiles.is_empty());
    assert_eq!(
        s.drain_events()
            .filter(|e| matches!(e, SimEvent::FieldDischarged { .. }))
            .count(),
        1
    );
}

#[test]
fn scheduling_yields_to_boss_mechanics_and_cancels_when_the_room_is_clear() {
    for w in 1..13 {
        let mut s = stage(w);
        s.schedule_field(FIXED_DT);
        assert!(s.hazards.is_empty());
    }
    let mut s = stage(14);
    s.daily_run = true;
    s.schedule_field(FIXED_DT);
    assert!(s.hazards.is_empty());
    s.daily_run = false;
    s.boss_arena.blackout = true;
    s.schedule_field(FIXED_DT);
    assert!(s.hazards.is_empty());
    s.boss_arena.blackout = false;
    s.schedule_field(FIXED_DT);
    let h = s.hazards[0];
    s.cinematic = true;
    s.update_hazards(F(3));
    assert_eq!(s.hazards[0], h);
    s.cinematic = false;
    s.boss_uid = Some(s.enemies[0].uid);
    s.update_hazards(F(2));
    assert!(s.hazards.is_empty());
    assert!(s.injuries[0].is_none());
    for (floor, lap, cue) in [
        (3, 0, None),
        (4, 0, Some(FieldCue::Row)),
        (5, 0, Some(FieldCue::Carrier)),
        (6, 0, Some(FieldCue::Echo)),
        (7, 0, Some(FieldCue::Relay)),
        (2, 1, Some(FieldCue::Relay)),
    ] {
        let mut s = Sim::new_with_mode(cfg(WeaponId::ShortArrow), RunMode::Tower);
        s.enter_tower_floor(floor, lap);
        let r = *s
            .tower
            .rooms
            .iter()
            .find(|r| r.active && r.kind == RoomKind::CombatCubicles)
            .unwrap();
        (s.player.x, s.player.y) = r.center_world();
        s.update_tower(Fixed::ZERO);
        s.tower.combat_wave_timer = F(2);
        s.world_props.clear();
        s.enemies.clear();
        let (cx, cy) = r.center_world();
        for row in r.y0 + 1..r.y0 + r.h - 1 {
            for col in r.x0 + 1..r.x0 + r.w - 1 {
                s.tower
                    .set_tile(col as usize, row as usize, TileKind::Floor);
            }
        }
        push_enemy(&mut s, EnemyId::Runner, cx + F(166), cy, F(10));
        s.schedule_field(FIXED_DT);
        assert_eq!(s.field_cue(), cue, "{floor}F lap {lap}");
        s.tower.active_combat_room = None;
        s.update_hazards(FIXED_DT);
        assert!(s.field_cue().is_none());
    }
}

#[test]
fn signals_reward_aim_and_relays_interact_with_the_current_boss() {
    let mut s = stage(19);
    push_enemy(&mut s, EnemyId::Shooter, F(1110), F(500), F(120));
    s.schedule_field(FIXED_DT);
    assert_eq!(
        s.hazards[0].kind,
        HazardKind::Field(FieldEvent::Carrier(s.enemies[1].uid))
    );
    for wave in [13, 15, 17, 20] {
        let mut s = stage(wave);
        let kind = s.wave_def().boss.unwrap();
        let uid = s.spawn_enemy(kind, F(1240), F(500), false);
        s.wave_time = F(if wave == 13 { 4 } else { 12 });
        s.boss_arena.heat_pct = F(66);
        s.boss_arena.laser_uid = Some(uid);
        s.boss_arena.laser.active = true;
        s.player.max_shield = F(8);
        s.schedule_field(FIXED_DT);
        assert_eq!(s.field_cue(), Some(FieldCue::Relay));
        let h = s.hazards[0];
        (s.player.x, s.player.y) = (h.x, h.y);
        s.update_hazards(RELAY_HOLD);
        assert!(s.hazards.is_empty());
        assert_eq!(s.boss_arena.heat_pct, F(if wave == 13 { 41 } else { 66 }));
        assert_eq!(s.boss_arena.laser.active, wave != 15);
        assert_eq!(s.player.shield, F(if wave == 20 { 5 } else { 0 }));
        if wave == 17 {
            assert!(s.enemies[1].posture >= F(12));
        }
    }
}

#[test]
fn damaged_checkpoint_cannot_fabricate_backwards_strips_or_impossible_charge() {
    let mut s = stage(14);
    s.schedule_field(FIXED_DT);
    let mut h = s.hazards[0];
    h.kind = HazardKind::Field(FieldEvent::Row(F(1000), F(500)));
    assert!(!h.valid_field());
    h.kind = HazardKind::Field(FieldEvent::Relay(RELAY_HOLD + Fixed::ONE));
    assert!(!h.valid_field());
    h.kind = HazardKind::Field(FieldEvent::Carrier(0));
    assert!(!h.valid_field());
    h.kind = HazardKind::Field(FieldEvent::Echo);
    h.delay = Fixed::ZERO;
    assert!(!h.valid_field());
}
