use super::*;

const WAIT: MoveInput = MoveInput {
    x: Fixed::ZERO,
    y: Fixed::ZERO,
};
const F: fn(i32) -> Fixed = Fixed::from_int;

fn stage() -> Sim {
    let mut s = Sim::new(cfg(WeaponId::ShortClub));
    s.player.hp = F(20);
    s.player.shield = Fixed::ZERO;
    s.player.invuln = Fixed::ZERO;
    s
}

#[test]
fn shield_undo_and_iframes_do_not_replace_the_last_three_red_hits() {
    let mut s = stage();
    s.player.shield = F(6);
    let (x, y) = (s.player.x, s.player.y);
    assert!(s.hurt_from(Threat::Heat, F(4), x, y));
    assert!(s.injuries[0].is_none());
    assert!(!s.hurt_from(Threat::Grid(0), F(8), x, y));
    assert!(s.injuries[0].is_none());
    // Shield Gate: breaking residual shield absorbs the overflow so red HP stays untouched.
    s.player.invuln = Fixed::ZERO;
    assert!(s.hurt_from(Threat::Heat, F(5), x, y));
    assert_eq!(s.player.shield, Fixed::ZERO);
    assert_eq!(s.player.hp, F(20));
    assert!(s.injuries[0].is_none());
    // Next unshielded hit records real red HP loss cleanly.
    s.player.invuln = Fixed::ZERO;
    assert!(s.hurt_from(Threat::Heat, F(3), x, y));
    let loss = s.injuries[0].unwrap();
    assert_eq!((loss.hp, loss.loss), (F(20), F(3)));
    s.items.push(ItemInst {
        def: ItemId::UndoCtrlZ,
        tier: 1,
    });
    s.player.invuln = Fixed::ZERO;
    assert!(!s.hurt_from(Threat::Grid(0), F(2), x, y));
    assert_eq!(s.injuries[0], Some(loss));
    s.player.shield = Fixed::ZERO;
    for i in 0..3 {
        s.player.invuln = Fixed::ZERO;
        s.time += Fixed::ONE;
        s.hurt_from(Threat::Grid(i % 2), F(2), x, y);
    }
    assert_eq!(s.injuries.map(|h| h.unwrap().time), [F(3), F(2), F(1)]);
    let mut bytes = vec![];
    assert!(s.save_checkpoint(&mut bytes));
    let copy = Sim::load_checkpoint(&bytes).unwrap();
    assert_eq!(copy.injuries, s.injuries);
    assert!(copy.final_hit().is_none());
}

fn run_retry(s: &Sim, dir: MoveInput) -> bool {
    let mut retry = s.rehearse().unwrap();
    assert!(!retry.save_checkpoint(&mut Vec::new()));
    let mut n = 0;
    for _ in 0..150 {
        retry.rehearse_tick(FIXED_DT, dir);
        n += retry
            .drain_events()
            .filter(|e| {
                matches!(
                    e,
                    SimEvent::PlayerHit { .. } | SimEvent::PlayerDodged { .. }
                )
            })
            .count();
    }
    assert_eq!(n, 1);
    assert!(retry.player.alive && retry.phase == Phase::Arena && retry.kills == s.kills);
    retry.drill.unwrap().avoided.unwrap()
}

#[test]
fn incoming_direction_comes_from_flight_not_from_the_closest_enemy() {
    let mut s = stage();
    let (x, y) = (s.player.x, s.player.y);
    s.spawn_enemy(EnemyId::Chaser, x + F(68), y, false);
    s.spawn_enemy_shot(
        x - F(4),
        y,
        Fixed::ZERO,
        F(250),
        F(200),
        ProjStyle::InterestChain,
    );
    s.step(FIXED_DT, WAIT);
    let h = s.final_hit().unwrap();
    assert_eq!(h.loss, F(20));
    assert!(matches!(h.threat,Threat::Shot(p) if p.style==ProjStyle::InterestChain));
    assert!(s.incoming.unwrap().0 < Fixed::ZERO);
    assert!(!run_retry(&s, WAIT));
    assert!(
        s.rehearse()
            .is_some_and(|d| d.active.artifact.is_none() && d.active.macro_slot.is_none())
    );
    // Moving straight through an incoming shot without dashing must
    // count when paths cross, not only at its old impact time.
    assert!(!run_retry(
        &s,
        MoveInput {
            x: -Fixed::ONE,
            y: Fixed::ZERO
        }
    ));
    assert!(run_retry(
        &s,
        MoveInput {
            x: Fixed::ZERO,
            y: Fixed::ONE
        }
    ));
    assert_eq!(s.phase, Phase::Defeat);
    assert!(s.hotfix_revive() && s.final_hit().is_none());
}

#[test]
fn hazards_replay_with_the_original_player_position_and_radius() {
    let mut s = stage();
    let (px, py) = (s.player.x, s.player.y);
    let hazard = Hazard {
        x: px - F(10),
        y: py,
        radius: F(62),
        delay: FIXED_DT,
        total: Fixed::ONE,
        damage: F(100),
        kind: HazardKind::Intercept(43),
        sky: None,
        palm: false,
        prop_ambush: false,
    };
    s.hazards.push(hazard);
    s.step(FIXED_DT, WAIT);
    assert!(s.final_hit().is_some());
    let retry = s.rehearse().unwrap();
    assert_eq!((retry.player.x, retry.player.y), (px, py));
    assert_eq!(retry.hazards[0].radius, hazard.radius);
    assert!(retry.enemies.is_empty() && retry.hazards.len() == 1);
    assert!(!run_retry(&s, WAIT));
    assert!(run_retry(
        &s,
        MoveInput {
            x: Fixed::ONE,
            y: Fixed::ZERO
        }
    ));
    s.daily_run = true;
    assert!(s.final_hit().is_some() && s.rehearse().is_none());
}

#[test]
fn each_boss_geometry_has_a_real_contact_and_escape_condition() {
    let s = stage();
    let (x, y) = (s.player.x, s.player.y);
    let parity = u8::from(!s.in_judgement(0));
    for cause in [
        Threat::Grid(parity),
        Threat::Sweep(BossLaser {
            origin_x: x - F(165),
            origin_y: y,
            length: F(480),
            angle: Fixed::ZERO,
            active: true,
            width: F(10),
            angular_vel: Fixed::from_ratio(3, 4),
            ..Default::default()
        }),
        Threat::Link(x - F(170), y, x + F(110), y),
    ] {
        let mut case = stage();
        assert!(case.hurt_from(cause, F(100), x, y));
        case.check_player_death();
        assert!(!run_retry(&case, WAIT));
        let left = MoveInput {
            x: Fixed::ZERO,
            y: -Fixed::ONE,
        };
        assert!(
            run_retry(&case, left)
                || run_retry(
                    &case,
                    MoveInput {
                        x: -Fixed::ONE,
                        y: Fixed::ZERO
                    }
                ),
            "{cause:?}"
        );
    }
    let mut heat = stage();
    heat.hurt_from(Threat::Heat, F(100), x, y);
    heat.check_player_death();
    assert!(!run_retry(&heat, WAIT));
    let mut retry = heat.rehearse().unwrap();
    while retry.drill.unwrap().remaining > Fixed::from_ratio(1, 10) {
        retry.rehearse_tick(FIXED_DT, WAIT);
    }
    assert!(retry.trigger_dash(MoveInput {
        x: Fixed::ONE,
        y: Fixed::ZERO
    }));
    for _ in 0..10 {
        retry.rehearse_tick(FIXED_DT, WAIT);
    }
    assert_eq!(retry.drill.unwrap().avoided, Some(true));
}

#[test]
fn non_dodgeable_item_recoil_is_not_sold_as_a_dodge_drill() {
    let mut s = stage();
    s.player.hp = Fixed::ONE;
    s.record_injury(Threat::Backfire, Fixed::ONE);
    s.player.hp = Fixed::ZERO;
    s.check_player_death();
    assert_eq!(s.final_hit().unwrap().threat, Threat::Backfire);
    assert!(s.rehearse().is_none());
}
