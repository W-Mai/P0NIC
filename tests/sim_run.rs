//! Integration tests: full bot runs, balance targets, invariants, phase flow.

use mirui::types::Fixed;
use p0nic::data::{CharacterId, WeaponId};
use p0nic::sim::{
    ARENA_H, ARENA_W, FIXED_DT, MAX_ENEMIES, MAX_HAZARDS, MAX_PICKUPS, MAX_PROJECTILES,
    MAX_WEAPONS, MoveInput, Phase, RunConfig, Sim, bot_menu, bot_move,
};

/// Run a full automated game. Returns (max wave reached, final phase, summary).
fn run_bot(
    character: CharacterId,
    weapon: WeaponId,
    danger: u8,
    seed: u64,
    stationary: bool,
) -> (u32, Phase, p0nic::sim::RunSummary) {
    let mut sim = Sim::new(RunConfig {
        character,
        weapon,
        danger,
        seed,
    });
    let mut max_wave = 1;
    for _ in 0..120_000 {
        let input = if stationary {
            MoveInput {
                x: Fixed::ZERO,
                y: Fixed::ZERO,
            }
        } else {
            bot_move(&sim)
        };
        sim.step(FIXED_DT, input);
        sim.drain_events().for_each(|_| {});
        if sim.phase != Phase::Arena {
            if sim.phase == Phase::Victory || sim.phase == Phase::Defeat {
                break;
            }
            bot_menu(&mut sim);
        }
        max_wave = max_wave.max(sim.wave);
    }
    (max_wave, sim.phase, sim.summary())
}

#[test]
fn bot_runs_terminate() {
    for seed in 1u64..=20 {
        let (_, phase, _) = run_bot(CharacterId::Allrounder, WeaponId::Missile, 0, seed, false);
        assert!(
            phase == Phase::Victory || phase == Phase::Defeat,
            "seed {seed} ended in {phase:?}"
        );
    }
}

#[test]
fn default_bot_reaches_wave_eight() {
    // Balance target: default character + moving bot clears wave 8+ on danger 0,
    // and wins the whole game on at least 14 of the 20 seeds. One seed's result
    // is luck; the share is the balance.
    let mut wins = 0;
    for seed in 1u64..=20 {
        let (max_wave, phase, _) =
            run_bot(CharacterId::Allrounder, WeaponId::Missile, 0, seed, false);
        assert!(max_wave >= 8, "seed {seed} only reached wave {max_wave}");
        if phase == Phase::Victory {
            wins += 1;
        }
    }
    assert!(wins >= 14, "the moving bot won only {wins} of 20 seeds");
}

#[test]
fn stationary_bot_dies_early() {
    // Balance target: with the 2.0 Blue Slack Shield buffer, a bot that never
    // moves still dies early (never survives past wave 5's first Boss).
    for seed in 1u64..=20 {
        let (max_wave, phase, _) =
            run_bot(CharacterId::Allrounder, WeaponId::Missile, 0, seed, true);
        assert_eq!(
            phase,
            Phase::Defeat,
            "seed {seed} stationary survived (phase {phase:?})"
        );
        assert!(
            max_wave <= 5,
            "seed {seed} stationary reached wave {max_wave}"
        );
    }
}

#[test]
fn invariants_hold_every_second() {
    let mut sim = Sim::new(RunConfig {
        character: CharacterId::Allrounder,
        weapon: WeaponId::Missile,
        danger: 1,
        seed: 5,
    });
    for step in 0..30_000 {
        sim.step(FIXED_DT, bot_move(&sim));
        sim.drain_events().for_each(|_| {});
        if sim.phase != Phase::Arena {
            if sim.phase == Phase::Victory || sim.phase == Phase::Defeat {
                break;
            }
            bot_menu(&mut sim);
        }
        if step % 60 == 0 {
            assert!(sim.enemies.len() <= MAX_ENEMIES);
            assert!(sim.projectiles.len() <= MAX_PROJECTILES);
            assert!(sim.pickups.len() <= MAX_PICKUPS);
            assert!(sim.hazards.len() <= MAX_HAZARDS);
            assert!(sim.weapons.len() <= MAX_WEAPONS);
            assert!(sim.choices.len() <= 4);
            assert!(sim.offers.len() <= 4);
            // Fixed cannot be NaN or infinite; the bounds are what can still break.
            assert!(sim.player.hp <= sim.player.max_hp);
            assert!(sim.player.x >= Fixed::ZERO && sim.player.x <= ARENA_W);
            assert!(sim.player.y >= Fixed::ZERO && sim.player.y <= ARENA_H);
            for e in &sim.enemies {
                assert!(e.x >= Fixed::ZERO && e.x <= ARENA_W);
                assert!(e.y >= Fixed::ZERO && e.y <= ARENA_H);
            }
            for p in &sim.projectiles {
                assert!(p.life > Fixed::ZERO);
            }
        }
    }
}

#[test]
fn phase_flow_arena_to_shop_to_next_wave() {
    let mut sim = Sim::new(RunConfig {
        character: CharacterId::Allrounder,
        weapon: WeaponId::Missile,
        danger: 0,
        seed: 3,
    });
    // Force the first wave to end quickly.
    sim.wave_len = Fixed::from_ratio(1, 5);
    for _ in 0..30 {
        sim.step(
            FIXED_DT,
            MoveInput {
                x: Fixed::ZERO,
                y: Fixed::ZERO,
            },
        );
        sim.drain_events().for_each(|_| {});
        if sim.phase != Phase::Arena {
            break;
        }
    }
    // After wave 1 with no XP, goes straight to Shop (or LevelUp if leveled).
    assert!(sim.phase == Phase::Shop || sim.phase == Phase::LevelUp);
    while sim.phase == Phase::LevelUp {
        assert!(sim.choose_upgrade(0));
    }
    assert_eq!(sim.phase, Phase::Shop);
    assert_eq!(sim.offers.len(), 4);
    assert!(sim.next_wave());
    assert_eq!(sim.phase, Phase::Arena);
    assert_eq!(sim.wave, 2);
}

#[test]
fn danger_scales_enemy_hp() {
    let low = Sim::new(RunConfig {
        character: CharacterId::Allrounder,
        weapon: WeaponId::Missile,
        danger: 0,
        seed: 8,
    });
    let high = Sim::new(RunConfig {
        character: CharacterId::Allrounder,
        weapon: WeaponId::Missile,
        danger: 5,
        seed: 8,
    });
    // Spawn the same enemy via the spawner by stepping; compare a spawned enemy's max_hp.
    let mut low = low;
    let mut high = high;
    for _ in 0..120 {
        low.step(
            FIXED_DT,
            MoveInput {
                x: Fixed::ZERO,
                y: Fixed::ZERO,
            },
        );
        high.step(
            FIXED_DT,
            MoveInput {
                x: Fixed::ZERO,
                y: Fixed::ZERO,
            },
        );
        low.drain_events().for_each(|_| {});
        high.drain_events().for_each(|_| {});
    }
    if let (Some(a), Some(b)) = (low.enemies.first(), high.enemies.first()) {
        assert!(b.max_hp > a.max_hp, "danger 5 should scale hp");
    }
}
