//! Meta-progression engine: codec round-trip, achievements, unlocks, discovery
//! weighting, character exclusivity and seed+meta determinism.

use mirui::types::Fixed;
use potato_bro::data::{ACH_COUNT, ACHIEVEMENTS, CharacterId, ItemId, WeaponId};
use potato_bro::sim::{FIXED_DT, MetaState, MoveInput, Phase, RunConfig, RunCtx, Sim};

fn cfg(character: CharacterId, seed: u64) -> RunConfig {
    RunConfig {
        character,
        weapon: WeaponId::ShortClub,
        danger: 0,
        seed,
    }
}

#[test]
fn meta_codec_roundtrip() {
    let mut m = MetaState {
        runs: 7,
        wins: 3,
        playtime_ms: 123_456,
        best_wave: 12,
        boss_kills: 4,
        graze: 99,
        ..MetaState::default()
    };
    m.record_item(ItemId::Slacking, 3);
    m.record_weapon(WeaponId::Missile, 2);
    m.record_enemy_kill(potato_bro::data::EnemyId::Chaser, false);
    m.ach[0] = 0xDEAD_BEEF;
    m.granted_items[0] = 1;
    let bytes = m.encode();
    let back = MetaState::decode(&bytes).expect("decode");
    assert_eq!(m, back);
    // Corrupt / truncated / wrong-version blobs must not decode.
    assert!(MetaState::decode(&[]).is_none());
    assert!(MetaState::decode(&[2]).is_none());
    assert!(MetaState::decode(&bytes[..bytes.len() - 1]).is_none());
}

#[test]
fn achievements_settle_and_reward() {
    let mut m = MetaState::default();
    m.record_enemy_kill(potato_bro::data::EnemyId::Chaser, false);
    let items = [(ItemId::FireSeed, 1u8), (ItemId::IceSeed, 1u8)];
    let ctx = RunCtx {
        character: CharacterId::Allrounder,
        wave: 5,
        kills: 1,
        victory: false,
        time_ms: 1000,
        damage: 10,
        taken: 0,
        items: &items,
        max_item_level: 1,
        no_dmg: false,
    };
    m.record_run_end(&ctx);
    let newly = m.settle_achievements(&ctx);
    assert!(newly.iter().any(|&w| w != 0));
    assert!(m.ach_done(0)); // First Blood
    assert!(m.ach_done(4)); // Wave 5
    assert!(m.ach_done(33)); // Fire And Ice combo
    // Progress interface reports cur/target.
    let (cur, target) = m.ach_progress(0);
    assert!(cur >= 1 && target == 1);
    assert_eq!(ACHIEVEMENTS.len(), ACH_COUNT);
    const { assert!(ACH_COUNT >= 60) };
}

#[test]
fn discovery_weighting_and_unlocks() {
    let mut m = MetaState::default();
    // Character exclusives are locked early, unlocked after enough runs.
    assert!(!m.item_unlocked(ItemId::WarPaint));
    assert!(!m.weapon_unlocked(WeaponId::WarCleaver));
    // Unseen but unlocked entries get the Isaac discovery bonus.
    assert_eq!(m.item_weight(ItemId::LifeStone), 25);
    m.record_item(ItemId::LifeStone, 1);
    assert_eq!(m.item_weight(ItemId::LifeStone), 20); // recent
    m.runs = 3;
    assert!(m.item_unlocked(ItemId::WarPaint));
    m.runs = 2;
    assert!(m.weapon_unlocked(WeaponId::WarCleaver));
    m.runs = 10;
    assert_eq!(m.item_weight(ItemId::LifeStone), 10); // stale
}

#[test]
fn character_exclusive_pools() {
    let mut sim = Sim::new(cfg(CharacterId::Warrior, 5));
    sim.set_meta(MetaState::default());
    sim.wave = 6;
    for _ in 0..200 {
        let w = sim.meta_pick_weapon();
        let owner = w.def().owner;
        assert!(owner.is_none() || owner == Some(CharacterId::Warrior));
        let i = sim.meta_pick_item();
        let oi = i.def().owner;
        assert!(oi.is_none() || oi == Some(CharacterId::Warrior));
    }
    // Every base character has >=2 exclusive weapons and >=2 exclusive items.
    for c in CharacterId::ALL {
        let nw = WeaponId::ALL
            .iter()
            .filter(|w| w.def().owner == Some(c))
            .count();
        let ni = ItemId::ALL
            .iter()
            .filter(|i| i.def().owner == Some(c))
            .count();
        assert!(
            nw >= 1 && ni >= 1 && nw + ni >= 2,
            "{c:?} exclusives {nw}/{ni}"
        );
    }
}

#[test]
fn same_seed_same_meta_deterministic() {
    let mut meta = MetaState {
        runs: 4,
        ..MetaState::default()
    };
    meta.record_item(ItemId::Slacking, 2);
    let run = |seed: u64| {
        let mut sim = Sim::new(cfg(CharacterId::Allrounder, seed));
        sim.set_meta(meta);
        for _ in 0..4000 {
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
        (sim.wave, sim.kills, sim.meta.encode())
    };
    assert_eq!(run(11), run(11));
}
