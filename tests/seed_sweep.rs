//! Balance sweep: the moving bot plays whole runs across twenty seeds. Ignored
//! by default because it plays twenty games; run it with
//! `cargo test --release --test seed_sweep -- --ignored --nocapture`.

use mirui::types::Fixed;
use potato_bro::data::{CharacterId, WeaponId};
use potato_bro::sim::{FIXED_DT, MoveInput, Phase, RunConfig, Sim, bot_menu, bot_move};

#[test]
#[ignore = "plays twenty whole games"]
fn seed_sweep() {
    let mut wins = 0;
    let mut waves = Vec::new();
    for seed in 1u64..=20 {
        let mut sim = Sim::new(RunConfig {
            character: CharacterId::Allrounder,
            weapon: WeaponId::Missile,
            danger: 0,
            seed,
        });
        let mut max_wave = 1;
        for _ in 0..120_000 {
            let input = if sim.phase == Phase::Arena {
                bot_move(&sim)
            } else {
                MoveInput {
                    x: Fixed::ZERO,
                    y: Fixed::ZERO,
                }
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
        let summary = sim.summary();
        if sim.phase == Phase::Victory {
            wins += 1;
        }
        waves.push(max_wave);
        println!(
            "seed {seed:2}: wave {max_wave:2} {:?} level {} kills {}",
            sim.phase, summary.level, summary.kills
        );
    }
    let mean = waves.iter().sum::<u32>() as f32 / waves.len() as f32;
    println!("wins {wins}/20, mean wave {mean:.1}");
}
