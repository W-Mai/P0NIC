use super::*;

fn final_bout(role: BossRole) -> Sim {
    let mut s = Sim::new(cfg(WeaponId::Missile));
    s.wave = WAVE_COUNT;
    s.wave_len = Fixed::from_int(60);
    s.boss_pending = false;
    s.wave_time = Fixed::from_int(12);
    let f = Fixed::from_int;
    let id = s.spawn_enemy(EnemyId::Tyrant, f(300), f(300), false);
    s.enemies[0].boss_role = role;
    s.enemies[0].hp = Fixed::ZERO;
    s.boss_uid = Some(id);
    s.spawn_pickup(PickupKind::Material, f(100), f(100), 19);
    s.spawn_enemy(EnemyId::Chaser, f(900), f(500), false);
    s
}

const WAIT: MoveInput = MoveInput {
    x: Fixed::ZERO,
    y: Fixed::ZERO,
};

#[test]
fn tyrant_punches_out_banks_loose_material_and_hands_off_to_a_separate_shift() {
    let mut s = final_bout(BossRole::Standard);
    let cash = s.player.materials;
    s.step(FIXED_DT, WAIT);
    assert_eq!(s.phase, Phase::Victory);
    assert!(s.clocked_out && s.summary().clocked_out);
    assert!(s.wave_time < Fixed::from_int(13));
    assert_eq!(s.kills, 1);
    assert!(s.player.materials >= cash + 19);
    assert!(s.hazards.is_empty() && s.enemies.is_empty() && s.projectiles.is_empty());
    assert!(!s.pickups.iter().any(|p| p.kind == PickupKind::Material));
    s.settle_meta();
    assert!(s.meta.history[0].mode_flags & meta::HIST_FLAG_CLOCK_OUT != 0);
    let mut shift = s.overtime().unwrap();
    assert_eq!(shift.wave_len, Fixed::from_int(30));
    assert!(shift.phase == Phase::Arena && !shift.boss_pending);
    assert_eq!(s.phase, Phase::Victory);
    shift.player.invuln = Fixed::from_int(35);
    for _ in 0..2000 {
        shift.step(FIXED_DT, WAIT);
    }
    assert!(shift.phase == Phase::Victory && shift.overtime().is_none());
}

#[test]
fn the_timer_still_wins_and_no_collector_phantom_daily_or_tower_can_clock_out() {
    for role in [BossRole::Phantom, BossRole::DebtCollector] {
        let mut s = final_bout(role);
        s.step(FIXED_DT, WAIT);
        assert!(s.phase == Phase::Arena && !s.clocked_out);
    }
    let mut s = final_bout(BossRole::Standard);
    s.daily_run = true;
    s.step(FIXED_DT, WAIT);
    assert!(s.phase == Phase::Arena && !s.clocked_out);
    let mut s = final_bout(BossRole::Standard);
    s.tower.active = true;
    s.reap_enemies();
    assert!(!s.clocked_out);
    let mut s = final_bout(BossRole::Standard);
    s.enemies[0].hp = s.enemies[0].max_hp;
    s.wave_time = s.wave_len;
    s.step(FIXED_DT, WAIT);
    assert!(s.phase == Phase::Victory && !s.clocked_out && s.overtime().is_none());
    s.settle_meta();
    assert_ne!(s.meta.history[0].mode_flags & meta::HIST_FLAG_SURVIVED, 0);
}

#[test]
fn overtime_keeps_its_own_top_five_without_affecting_the_daily_or_unlock_seed() {
    let mut m = MetaState::default();
    m.record_daily_result(20261213, 2400, true);
    let old = m.encode();
    let seed = m.hash();
    assert_eq!(MetaState::decode(&old).unwrap().overtime, [0; 5]);
    for n in [11, 6, 99, 7, 22, 15] {
        assert!(m.bank_overtime(n));
    }
    assert!(!m.bank_overtime(2));
    let mut saved = m.encode();
    let copy = MetaState::decode(&saved).unwrap();
    assert_eq!(copy.overtime, [99, 22, 15, 11, 7]);
    assert_eq!(copy.daily_best_on(20261213), 2400);
    assert_eq!(copy.hash(), seed);
    assert_eq!(copy.history_len, 0);
    saved.pop();
    assert!(MetaState::decode(&saved).is_none());
}
