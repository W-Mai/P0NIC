//! Data-table integrity: counts, discriminant/index alignment, bilingual copy.

use mirui::types::Fixed;
use potato_bro::data::{
    CharacterId, EnemyId, ItemId, STAT_COUNT, STAT_META, Stat, WAVE_COUNT, WAVES, WeaponId,
    WeaponKind,
};

#[test]
fn characters_consistent() {
    assert_eq!(CharacterId::COUNT, 10);
    assert_eq!(CharacterId::ALL.len(), 10);
    for (i, id) in CharacterId::ALL.iter().enumerate() {
        assert_eq!(*id as usize, i);
        let d = id.def();
        assert_eq!(d.id, *id);
        assert!(!d.name.0.is_empty() && !d.name.1.is_empty());
        assert!(!d.desc.0.is_empty() && !d.desc.1.is_empty());
        assert!(!d.start_weapons.is_empty());
    }
}

#[test]
fn weapons_consistent_and_split() {
    assert_eq!(WeaponId::COUNT, 24);
    assert_eq!(WeaponId::ALL.len(), 24);
    let mut melee = 0;
    let mut ranged = 0;
    for (i, id) in WeaponId::ALL.iter().enumerate() {
        assert_eq!(*id as usize, i);
        let d = id.def();
        assert_eq!(d.id, *id);
        assert!(!d.name.0.is_empty() && !d.name.1.is_empty());
        assert!(!d.tags.is_empty());
        match d.kind {
            WeaponKind::Melee => melee += 1,
            WeaponKind::Ranged => ranged += 1,
        }
        for t in 0..4 {
            assert!(d.damage[t] > Fixed::ZERO);
            assert!(d.cooldown[t] > Fixed::ZERO);
            assert!(d.price[t] > 0);
        }
    }
    assert_eq!(melee, 12);
    assert_eq!(ranged, 12);
}

#[test]
fn items_consistent() {
    assert_eq!(ItemId::COUNT, 36);
    assert_eq!(ItemId::ALL.len(), 36);
    for (i, id) in ItemId::ALL.iter().enumerate() {
        assert_eq!(*id as usize, i);
        let d = id.def();
        assert_eq!(d.id, *id);
        assert!(!d.name.0.is_empty() && !d.name.1.is_empty());
        for p in d.price {
            assert!(p > 0);
        }
    }
}

#[test]
fn enemies_consistent_with_bosses() {
    assert_eq!(EnemyId::COUNT, 24);
    assert_eq!(EnemyId::ALL.len(), 24);
    let mut bosses = 0;
    for (i, id) in EnemyId::ALL.iter().enumerate() {
        assert_eq!(*id as usize, i);
        let d = id.def();
        assert_eq!(d.id, *id);
        assert!(!d.name.0.is_empty() && !d.name.1.is_empty());
        assert!(d.hp > Fixed::ZERO && d.radius > Fixed::ZERO);
        if d.boss {
            bosses += 1;
        }
    }
    assert_eq!(bosses, 4);
}

#[test]
fn stats_meta_aligned() {
    assert_eq!(STAT_COUNT, 15);
    assert_eq!(Stat::ALL.len(), 15);
    assert_eq!(STAT_META.len(), 15);
    for (i, s) in Stat::ALL.iter().enumerate() {
        assert_eq!(*s as usize, i);
        assert_eq!(STAT_META[i].id, *s);
        assert_eq!(s.meta().id, *s);
        assert!(!s.meta().name.0.is_empty() && !s.meta().name.1.is_empty());
    }
}

#[test]
fn waves_schedule_bosses() {
    assert_eq!(WAVES.len(), WAVE_COUNT as usize);
    assert_eq!(WAVE_COUNT, 20);
    for w in &WAVES {
        assert!(w.duration > Fixed::ZERO && w.budget > Fixed::ZERO);
        assert!(!w.pool.is_empty());
        assert!(w.hp_mult >= Fixed::ONE && w.dmg_mult >= Fixed::ONE);
    }
    assert_eq!(WAVES[4].boss, Some(EnemyId::Butcher));
    assert_eq!(WAVES[9].boss, Some(EnemyId::Brood));
    assert_eq!(WAVES[14].boss, Some(EnemyId::Golem));
    assert_eq!(WAVES[19].boss, Some(EnemyId::Tyrant));
    // Durations escalate from 20s toward 60s.
    assert_eq!(WAVES[0].duration, Fixed::from_int(20));
    assert_eq!(WAVES[19].duration, Fixed::from_int(60));
}
