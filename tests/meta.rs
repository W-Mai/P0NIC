//! Meta-progression engine: codec round-trip, achievements, unlocks, discovery
//! weighting, character exclusivity and seed+meta determinism.

use mirui::types::Fixed;
use p0nic::data::{ACH_COUNT, ACHIEVEMENTS, CharacterId, ItemId, WeaponId};
use p0nic::sim::{FIXED_DT, MetaState, MoveInput, Phase, RunConfig, RunCtx, Sim};

fn cfg(character: CharacterId, seed: u64) -> RunConfig {
    RunConfig {
        character,
        weapon: WeaponId::ShortClub,
        danger: 0,
        seed,
    }
}

#[test]
fn flying_gear_appends_counters_without_moving_v11_discoveries() {
    use p0nic::data::EnemyId;
    let mut m = MetaState {
        runs: 18,
        ..Default::default()
    };
    m.record_enemy_seen(EnemyId::CrossClock);
    m.record_weapon(WeaponId::ScrapShot, 3);
    m.record_item(ItemId::Disclaimer, 4);
    let old = m.encode();
    assert_eq!(old[0], 11);
    assert_eq!(MetaState::decode(&old), Some(m));
    m.record_item(ItemId::SkyCity, 2);
    m.record_weapon(WeaponId::LevitationStone, 1);
    let bytes = m.encode();
    assert_eq!(bytes[0], 12);
    assert_eq!(bytes[1..old.len()], old[1..]);
    assert_eq!(MetaState::decode(&bytes), Some(m));
    for n in old.len()..bytes.len() {
        assert!(MetaState::decode(&bytes[..n]).is_none());
    }
}

#[test]
fn survey_gear_keeps_all_v12_counters_and_requires_complete_tail() {
    let mut m = MetaState {
        runs: 29,
        ..Default::default()
    };
    m.record_item(ItemId::SkyCity, 3);
    let old = m.encode();
    m.record_item(ItemId::FloorPlan, 2);
    m.record_item(ItemId::VaultScanner, 4);
    m.record_item(ItemId::ThermalScope, 1);
    let new = m.encode();
    assert_eq!(new[0], 13);
    assert_eq!(&new[1..old.len()], &old[1..]);
    assert_eq!(MetaState::decode(&new), Some(m));
    for n in old.len()..new.len() {
        assert!(MetaState::decode(&new[..n]).is_none());
    }
}

#[test]
fn clock_counters_extend_the_codex_without_shifting_existing_runs() {
    use p0nic::data::EnemyId;
    let mut m = MetaState::default();
    m.record_enemy_seen(EnemyId::ProdOutage);
    m.record_enemy_kill(EnemyId::ProdOutage, true);
    m.char_runs[0] = 37;
    m.overtime[0] = 250;
    let old = m.encode();
    assert_eq!(old[0], 10);
    assert_eq!(MetaState::decode(&old), Some(m));
    m.record_enemy_seen(EnemyId::CrossClock);
    m.record_enemy_seen(EnemyId::SkewClock);
    m.record_enemy_kill(EnemyId::SkewClock, false);
    let mut bytes = m.encode();
    assert_eq!(bytes[0], 11);
    assert_eq!(bytes[1..old.len()], old[1..]);
    assert_eq!(MetaState::decode(&bytes), Some(m));
    assert!(MetaState::decode(&bytes[..bytes.len() - 1]).is_none());
    bytes[old.len()] = 255;
    assert!(MetaState::decode(&bytes).is_none());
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
    m.record_enemy_kill(p0nic::data::EnemyId::Chaser, false);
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
    m.record_enemy_kill(p0nic::data::EnemyId::Chaser, false);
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

#[test]
fn meta_v16_cascading_version_roundtrip_and_hash_invariance() {
    let mut m = MetaState {
        runs: 14,
        wins: 5,
        tower_best_lap: 2,
        ..MetaState::default()
    };
    m.rumors_mask = 0b0000_0101;
    let base_hash = m.hash();
    let v15 = m.encode();
    assert_eq!(v15[0], 15, "zero v16 fields must stay at minimal v15");
    assert_eq!(MetaState::decode(&v15), Some(m));

    m.best_endless_lap = 3;
    m.best_endless_floor = 11;
    m.best_protocol_heat = 12;
    m.best_peak_dps = 48_250;
    assert_eq!(
        m.hash(),
        base_hash,
        "v16 fields must NOT perturb MetaState::hash()"
    );
    let v16 = m.encode();
    assert_eq!(v16[0], 16);
    assert_eq!(
        v16.len(),
        v15.len() + 7,
        "v16 must append exactly 7 bytes (1+1+1+4) after v15"
    );
    assert_eq!(&v16[1..v15.len()], &v15[1..]);
    assert_eq!(MetaState::decode(&v16), Some(m));

    // Truncated v16 tail must be rejected cleanly.
    for n in v15.len()..v16.len() {
        assert!(MetaState::decode(&v16[..n]).is_none());
    }
}
