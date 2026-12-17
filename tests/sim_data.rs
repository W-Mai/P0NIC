//! Data-table integrity: counts, discriminant/index alignment, bilingual copy.

use mirui::types::Fixed;
use p0nic::data::{
    CharacterId, EffectSpec, EnemyBehavior, EnemyId, ItemId, RETIRED_ITEMS, STAT_COUNT, STAT_META,
    Stat, WAVE_COUNT, WAVES, WeaponId, WeaponKind,
};

#[test]
fn characters_consistent() {
    assert_eq!(CharacterId::COUNT, 18);
    assert_eq!(CharacterId::ALL.len(), 18);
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
    assert_eq!(WeaponId::COUNT, 309);
    assert_eq!(WeaponId::ALL[307], WeaponId::ScrapShot);
    assert_eq!(WeaponId::ALL[308], WeaponId::LevitationStone);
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
    assert_eq!(melee, 24);
    assert_eq!(ranged, 285);
}

#[test]
fn items_consistent() {
    assert_eq!(ItemId::COUNT, 813);
    assert_eq!(ItemId::ALL[807], ItemId::ScrapBin);
    assert_eq!(ItemId::ALL[808], ItemId::Disclaimer);
    assert_eq!(ItemId::ALL[809], ItemId::SkyCity);
    assert_eq!(
        ItemId::ALL[810..],
        [
            ItemId::VaultScanner,
            ItemId::ThermalScope,
            ItemId::FloorPlan
        ]
    );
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

/// The line under an item's name is the only place a card explains an effect
/// no stat list covers, so every item must have a line that names what its
/// effect really does, and a stat item must list its stat so the card can
/// show the value per tier.
#[test]
fn every_item_line_states_a_real_effect() {
    for id in ItemId::ALL {
        let d = id.def();
        assert_ne!(
            d.desc,
            ("A peculiar effect.", "一种说不清的效果。"),
            "{id:?} has no line for its effect"
        );
        if let Some(EffectSpec::StatAdd(stat, values)) = d.effects.first() {
            assert!(
                d.mods.iter().any(|(s, v)| s == stat && v == values),
                "{id:?} hides its stat from the card"
            );
        }
    }
}

#[test]
fn enemies_consistent_with_bosses() {
    assert_eq!(EnemyId::COUNT, 58);
    assert_eq!(EnemyId::ALL.len(), EnemyId::COUNT);
    assert_eq!(EnemyId::ALL[52], EnemyId::ProdOutage);
    assert_eq!(EnemyId::ALL[55], EnemyId::KunIdol);
    assert_eq!(EnemyId::ALL[56], EnemyId::MilkFrogKing);
    assert_eq!(EnemyId::ALL[57], EnemyId::PieChartOverlord);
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
    assert_eq!(bosses, 12);
    // 4 main bosses at waves 5/10/15/20; 5 mid bosses at 9/12/13/17/18.
    let main = [
        EnemyId::Butcher,
        EnemyId::Brood,
        EnemyId::Golem,
        EnemyId::Tyrant,
    ];
    let mid = [
        EnemyId::TheDeadline,
        EnemyId::ScopeCreep,
        EnemyId::TheBurnout,
        EnemyId::MergeHell,
        EnemyId::ProdOutage,
    ];
    for (w, id) in [(5, main[0]), (10, main[1]), (15, main[2]), (20, main[3])] {
        assert_eq!(WAVES[w - 1].boss, Some(id));
        assert!(
            id.def().boss
                && matches!(
                    id.def().behavior,
                    EnemyBehavior::BossButcher
                        | EnemyBehavior::BossBrood
                        | EnemyBehavior::BossGolem
                        | EnemyBehavior::BossTyrant
                )
        );
    }
    for (w, id) in [
        (9, mid[0]),
        (12, mid[1]),
        (13, mid[2]),
        (17, mid[3]),
        (18, mid[4]),
    ] {
        assert_eq!(WAVES[w - 1].boss, Some(id));
        assert!(id.def().boss);
    }
    // mid bosses clearly weaker than same-stage main bosses
    assert!(mid[0].def().hp < main[1].def().hp);
    assert!(mid[4].def().hp < main[3].def().hp);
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

#[test]
fn meme_round_gear() {
    // At least ten new meme items, each with a real (non-stat) effect.
    let meme_items = [
        ItemId::Slacking,
        ItemId::NotFound404,
        ItemId::UndoCtrlZ,
        ItemId::PiePromise,
        ItemId::Involution,
        ItemId::BlameShield,
        ItemId::LegacyBug,
        ItemId::Overtime,
        ItemId::LieFlat,
        ItemId::BuckPass,
        ItemId::HairLoss,
        ItemId::LoopHole,
    ];
    assert!(meme_items.len() >= 10);
    for id in meme_items {
        assert!(!id.def().effects.is_empty());
        assert!(!id.def().desc.0.is_empty() && !id.def().desc.1.is_empty());
    }
    // Six to eight old pure-stat items are retired from the pool.
    assert!((6..=8).contains(&RETIRED_ITEMS.len()));
    for id in RETIRED_ITEMS {
        assert!(id.def().effects.iter().all(|s| matches!(
            s,
            p0nic::data::EffectSpec::StatAdd(..) | p0nic::data::EffectSpec::None
        )));
    }
    // Three new meme attack styles.
    for id in [
        WeaponId::KeyboardWarrior,
        WeaponId::CopyPaste,
        WeaponId::Bsod,
    ] {
        assert_eq!(id.def().kind, WeaponKind::Ranged);
    }
}

#[test]
fn meme_round2_gear() {
    // Batch-2 attack styles: all five present.
    for id in [
        WeaponId::TuiTuiTui,
        WeaponId::PoDing,
        WeaponId::Regex,
        WeaponId::MergeConflict,
        WeaponId::CtrlF,
    ] {
        assert!(!id.def().name.0.is_empty() && !id.def().name.1.is_empty());
    }
    assert_eq!(WeaponId::Regex.def().pierce, 255);
    // Batch-2 items: at least 16, each with a real effect and bilingual copy.
    let batch2 = [
        ItemId::DropDb,
        ItemId::IfItRuns,
        ItemId::ShitMountain,
        ItemId::P0Incident,
        ItemId::Hotfix,
        ItemId::Breakpoint,
        ItemId::AltF4,
        ItemId::StackOverflow,
        ItemId::MemLeak,
        ItemId::Deadlock,
        ItemId::Yolo,
        ItemId::AcceptAll,
        ItemId::WorksOnMyMachine,
        ItemId::WorkSmell,
        ItemId::AlreadyCrying,
        ItemId::Heretic,
        ItemId::ExternalFriction,
        ItemId::CardCheck,
        ItemId::Leisurely,
        ItemId::Hurried,
        ItemId::Graceful,
        ItemId::MentalResign,
        ItemId::Goods,
        ItemId::OldSelf,
        ItemId::CyberRecon,
    ];
    assert!(batch2.len() >= 16);
    for id in batch2 {
        assert!(!id.def().effects.is_empty());
        assert!(!id.def().desc.0.is_empty() && !id.def().desc.1.is_empty());
    }
}

/// The pools that skip the unlock-weighted pick — a hero's starting weapons
/// and the early-wave draw — must hold nothing a fresh save has locked, or a
/// lock would leak straight into the first runs.
#[test]
fn early_pools_and_start_weapons_are_never_gated() {
    use p0nic::data::{UnlockRule, item_unlock, weapon_unlock};

    for character in CharacterId::ALL {
        for weapon in character.def().start_weapons {
            assert!(
                matches!(weapon_unlock(*weapon), UnlockRule::Always),
                "{character:?} starts with gated weapon {weapon:?}"
            );
        }
    }
    for item in &ItemId::ALL[..36] {
        assert!(
            matches!(item_unlock(*item), UnlockRule::Always),
            "early pool holds gated item {item:?}"
        );
    }
    for weapon in &WeaponId::ALL[..24] {
        assert!(
            matches!(weapon_unlock(*weapon), UnlockRule::Always),
            "early pool holds gated weapon {weapon:?}"
        );
    }
}

/// A finished run reports what it opened: the first run opens the one-run
/// hero, and the second adds every gated weapon on top.
#[test]
fn a_finished_run_reports_what_it_opened() {
    use p0nic::data::{UnlockRule, weapon_unlock};
    use p0nic::sim::{MetaState, Unlock, Unlocks};

    let start = MetaState::default();
    assert_eq!(start.unlocks_since(&start), Unlocks::default());

    let mut one = start;
    one.runs = 1;
    let opened = one.unlocks_since(&start);
    assert_eq!(opened.total, 1);
    assert_eq!(opened.shown[0], Some(Unlock::Hero(CharacterId::Intern)));

    let gated = WeaponId::ALL
        .iter()
        .filter(|weapon| !matches!(weapon_unlock(**weapon), UnlockRule::Always))
        .count() as u16;
    assert!(gated > 3, "the sweep needs more than the named slots");
    let mut two = start;
    two.runs = 2;
    let opened = two.unlocks_since(&start);
    assert_eq!(opened.total, 1 + gated);
    assert_eq!(opened.shown[0], Some(Unlock::Hero(CharacterId::Intern)));
    assert!(matches!(opened.shown[1], Some(Unlock::Weapon(_))));
}
