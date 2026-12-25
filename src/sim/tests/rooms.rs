use super::*;
use crate::sim::focus::Target;

fn enter(kind: RoomKind, floor: u8) -> Sim {
    let mut s = Sim::new_with_mode(cfg(WeaponId::ShortArrow), RunMode::Tower);
    s.enter_tower_floor(floor, 0);
    let r = *s
        .tower
        .rooms
        .iter()
        .find(|r| r.active && r.kind == kind)
        .unwrap();
    (s.player.x, s.player.y) = r.center_world();
    s.update_tower(Fixed::ZERO);
    assert_eq!(s.tower.active_combat_room, Some(r.id));
    s
}

fn resume(s: &Sim) -> Sim {
    let mut save = Vec::new();
    assert!(s.save_checkpoint(&mut save));
    Sim::load_checkpoint(&save).unwrap()
}
fn room(s: &Sim) -> RoomDef {
    s.tower.rooms[usize::from(s.room_task.room)]
}

#[test]
fn burrowers_emerge_inside_the_locked_room_on_the_same_tick() {
    let mut s = enter(RoomKind::CombatCubicles, 5);
    let room = room(&s);
    s.enemies.clear();
    let (cx, cy) = room.center_world();
    s.spawn_enemy(EnemyId::Burrower, cx, cy, false);
    // Stand near the corner so a 70-unit leap can land on either wall.
    s.player.x = Fixed::from_int((i32::from(room.x0) + 1) * TOWER_TILE + 18);
    s.player.y = Fixed::from_int((i32::from(room.y0) + 1) * TOWER_TILE + 18);
    for _ in 0..32 {
        s.enemies[0].state = AiState::Burrowed;
        s.enemies[0].state_time = Fixed::from_ratio(3, 2);
        s.update_enemies(FIXED_DT);
        let e = s.enemies[0];
        assert_eq!(e.state, AiState::Emerge);
        let (col, row) = TowerState::world_to_tile(e.x, e.y);
        assert!(s.tower.tile(col, row).walkable());
        assert_eq!(s.tower.room_at(e.x, e.y), Some(usize::from(room.id)));
    }
}

#[test]
fn decoy_pull_and_shout_knockback_cannot_cross_a_laser_door() {
    let mut s = enter(RoomKind::CombatCubicles, 1);
    let room = room(&s);
    let (_, y) = room.center_world();
    let x = Fixed::from_int((i32::from(room.x0) + 1) * TOWER_TILE);
    let (col, row) = TowerState::world_to_tile(x, y);
    s.tower.set_tile(col - 1, row, TileKind::DoorLaser);
    s.enemies.clear();
    push_enemy(&mut s, EnemyId::Burrower, x, y, Fixed::from_int(100));
    s.active.decoy.active = true;
    s.active.decoy.timer = Fixed::ONE;
    s.active.decoy.x = x - Fixed::from_int(60);
    s.active.decoy.y = y;
    s.update_active(FIXED_DT);
    assert_eq!(s.enemies[0].x, x);
    assert!(s.meme_fire_special(WeaponId::TuiTuiTui, 1, 0, x + Fixed::from_int(40), y, x, y,));
    assert!(s.enemies[0].hp < Fixed::from_int(100));
    assert_eq!(s.enemies[0].x, x);
}

fn aim_and_break(s: &mut Sim, kind: PropKind) {
    let (i, p) = s
        .world_props
        .props
        .iter()
        .copied()
        .enumerate()
        .find(|(_, p)| {
            p.active
                && p.kind == kind
                && s.is_switch(p)
                && (kind == PropKind::VendingShredder || p.room_id == s.room_task.room)
        })
        .unwrap();
    (s.player.x, s.player.y) = (p.x, p.y + Fixed::from_int(44));
    assert!(!s.hit_world_prop(p.x, p.y, Fixed::ONE, Fixed::from_int(200), false));
    assert!(s.focus_on(Target::Prop(i, p.kind, p.x, p.y)));
    assert!(s.hit_world_prop(p.x, p.y, Fixed::ONE, Fixed::from_int(200), false));
    s.update_world_props(Fixed::HALF);
    assert!(!s.world_props.props[i].active);
}

#[test]
fn a_speech_moves_with_the_mic_and_a_real_kill_cancels_just_one_wave() {
    let mut s = enter(RoomKind::CombatMeeting, 1);
    let first = s.room_task.speaker;
    assert_eq!(s.room_task.beat, RoomBeat::Speech);
    assert_eq!(room(&s).combat_waves_left, 1);
    s.update_tower(Fixed::from_int(2));
    assert_ne!(s.room_task.speaker, first);
    s = resume(&s);
    let mut wait = resume(&s);
    let n = s.enemies.len();
    let speaker = s.room_task.speaker;
    for uid in [first, speaker] {
        s.enemies.iter_mut().find(|e| e.uid == uid).unwrap().hp = Fixed::ZERO;
        s.reap_enemies();
        assert_eq!(room(&s).combat_waves_left, u8::from(uid == first));
    }
    assert_eq!(s.room_task.beat, RoomBeat::Interrupted);
    s.enemies.clear();
    s.update_tower(Fixed::ZERO);
    assert!(s.tower.active_combat_room.is_none());
    for _ in 0..2 {
        wait.update_tower(Fixed::from_int(2));
    }
    assert_eq!(wait.room_task.beat, RoomBeat::Called);
    assert_eq!(wait.enemies.len(), n * 2);
    wait.update_tower(Fixed::ONE);
    assert_eq!(wait.enemies.len(), n * 2);
    let boss = enter(RoomKind::CombatMeeting, 4);
    assert_eq!(boss.room_task.beat, RoomBeat::Idle);
    assert_eq!(boss.enemies[0].kind, EnemyId::ProdOutage);
}

#[test]
fn pantry_needs_a_wet_enemy_and_skipping_cannot_repeat_rewards() {
    let mut s = enter(RoomKind::CombatPantry, 1);
    let r = room(&s);
    let (cx, cy) = r.center_world();
    for e in &mut s.enemies {
        e.x = cx - Fixed::from_int(184);
        e.y = cy;
        e.hp = Fixed::from_int(500);
    }
    let mut missed = resume(&s);
    aim_and_break(&mut missed, PropKind::ExplosiveBattery);
    assert_eq!(missed.room_task.beat, RoomBeat::Spent);
    missed.enemies.clear();
    missed.update_tower(Fixed::ZERO);
    assert!(!missed.enemies.is_empty());
    s.enemies[0].x = cx;
    aim_and_break(&mut s, PropKind::ExplosiveBattery);
    assert_eq!(s.room_task.beat, RoomBeat::Shorted);
    assert!(s.enemies[0].hp < Fixed::from_int(500));
    s = resume(&s);
    let mut stay = resume(&s);
    let (x, y) = s.nearest_door(r).unwrap();
    let (col, row) = TowerState::world_to_tile(x, y);
    assert_eq!(s.tower.tile(col, row), TileKind::DoorOpen);
    let cash = s.player.materials;
    let spawn = s.tower.rooms[0].center_world();
    (s.player.x, s.player.y) = spawn;
    s.update_tower(Fixed::ZERO);
    assert_eq!(s.room_task.beat, RoomBeat::Left);
    assert!(s.tower.active_combat_room.is_none() && s.enemies.is_empty());
    (s.player.x, s.player.y) = (cx, cy);
    s.update_tower(Fixed::ONE);
    assert!(s.enemies.is_empty());
    assert_eq!(
        (s.player.materials, s.tower.rooms_cleared_count, s.kills),
        (cash, 0, 0)
    );
    for _ in 0..2 {
        stay.enemies.clear();
        stay.update_tower(Fixed::ZERO);
    }
    assert!(stay.player.materials > cash);
    assert_eq!(stay.tower.rooms_cleared_count, 1);
}

#[test]
fn server_lane_spares_other_lanes_and_salvage_requires_a_live_core() {
    let mut s = enter(RoomKind::ServerRack, 3);
    let r = room(&s);
    let (cx, cy) = r.center_world();
    let mut save = resume(&s);
    for (i, e) in s.enemies.iter_mut().enumerate() {
        e.x = if i == 0 {
            cx
        } else {
            cx + Fixed::from_int(145)
        };
        e.y = cy;
    }
    aim_and_break(&mut s, PropKind::LootServerBlue);
    assert_eq!(s.room_task.beat, RoomBeat::Overload);
    assert!(s.enemies[0].hp <= Fixed::ZERO && s.enemies[1].hp > Fixed::ZERO);
    for run in [&mut save, &mut s] {
        run.enemies.clear();
        run.tower.rooms[usize::from(r.id)].combat_waves_left = 0;
        run.update_tower(Fixed::ZERO);
    }
    let drops = |s: &Sim| {
        s.world_props
            .pedestals
            .iter()
            .filter(|p| {
                p.active
                    && p.room_id == r.id
                    && matches!(p.kind, OfferKind::Middleware(..))
                    && p.price == 0
            })
            .count()
    };
    assert_eq!((drops(&save), drops(&s)), (1, 0));
    save.update_tower(Fixed::ONE);
    assert_eq!(drops(&save), 1);
}

#[test]
fn trial_waits_for_consent_away_from_the_door_and_ledger_is_single_use() {
    let mut s = enter(RoomKind::EliteTrial, 3);
    let r = room(&s);
    s.enemies.clear();
    s.update_tower(Fixed::ZERO);
    assert_eq!(s.room_task.beat, RoomBeat::Break);
    let cash = s.player.materials;
    for _ in 0..3 {
        s.update_tower(Fixed::ONE);
    }
    assert_eq!(s.player.materials, cash);
    let mut exit = resume(&s);
    let (x, y) = s.nearest_door(r).unwrap();
    (s.player.x, s.player.y) = (x, y);
    assert!(!s.continue_trial());
    (s.player.x, s.player.y) = r.center_world();
    assert!(s.continue_trial());
    assert!(!s.continue_trial());
    assert!(!s.enemies.is_empty());
    (exit.player.x, exit.player.y) = exit.tower.rooms[0].center_world();
    exit.update_tower(Fixed::ZERO);
    assert!(exit.tower.active_combat_room.is_none());
    assert_eq!(exit.player.materials, cash);
    vault::approach(&mut exit);
    let price = exit.vault_credit().0;
    assert!(exit.open_vault_debt());
    assert_eq!(exit.debt.pct, price);
    (exit.player.x, exit.player.y) = exit.tower.rooms[1].center_world();
    exit.update_tower(Fixed::ZERO);
    aim_and_break(&mut exit, PropKind::VendingShredder);
    assert_eq!(exit.debt.pct, price - 15);
    assert_eq!(exit.room_task.beat, RoomBeat::Paid);
}

#[test]
fn open_doors_teach_the_rule_on_each_mirrored_floor() {
    let mut s = Sim::new_with_mode(cfg(WeaponId::ShortClub), RunMode::Tower);
    for k in 0..tower::TOWER_LAYOUT_COUNT {
        for mirror in [false, true] {
            s.tower = TowerState::generate_with_layout(3, 0, k as u8, mirror);
            for r in s.tower.rooms {
                if !r.active
                    || !matches!(
                        r.kind,
                        RoomKind::ServerRack
                            | RoomKind::CombatMeeting
                            | RoomKind::CombatPantry
                            | RoomKind::EliteTrial
                    )
                {
                    continue;
                }
                (s.player.x, s.player.y) = r.center_world();
                (s.player.x, s.player.y) = s.nearest_door(r).expect("connected room");
                assert!(
                    matches!(s.room_cue(), Some(RoomCue::Door(_))),
                    "layout {k} {mirror} {:?}",
                    r.kind
                );
            }
        }
    }
}
