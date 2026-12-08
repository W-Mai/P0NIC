//! White-box unit tests for combat math and core mechanics.

use mirui::types::Fixed;

use super::*;
use crate::data::{CharacterId, EnemyId, ItemId, Stat, WeaponId, WeaponKind};
use stats::armor_multiplier;

fn cfg(weapon: WeaponId) -> RunConfig {
    RunConfig {
        character: CharacterId::Allrounder,
        weapon,
        danger: 0,
        seed: 42,
    }
}

fn push_enemy(sim: &mut Sim, kind: EnemyId, x: Fixed, y: Fixed, hp: Fixed) {
    let uid = sim.next_uid;
    sim.next_uid += 1;
    sim.enemies.push(Enemy {
        uid,
        kind,
        x,
        y,
        vx: Fixed::ZERO,
        vy: Fixed::ZERO,
        hp,
        max_hp: hp,
        radius: kind.def().radius,
        facing: Fixed::ZERO,
        elite: false,
        state: AiState::Chase,
        state_time: Fixed::ZERO,
        attack_cd: Fixed::ZERO,
        hit_flash: Fixed::ZERO,
        burn: Fixed::ZERO,
        burn_dps: Fixed::ZERO,
        chill: Fixed::ZERO,
        anim: Fixed::ZERO,
        phase: 0,
        dash_x: Fixed::ZERO,
        dash_y: Fixed::ZERO,
        alive: true,
    });
}

#[test]
fn armor_formula_exact() {
    // Every one of these quotients is exact in Q24.8.
    assert_eq!(armor_multiplier(Fixed::ZERO), Fixed::ONE);
    assert_eq!(armor_multiplier(Fixed::from_int(15)), Fixed::HALF);
    assert_eq!(
        armor_multiplier(Fixed::from_int(45)),
        Fixed::from_ratio(1, 4)
    );
    assert_eq!(
        armor_multiplier(-Fixed::from_int(5)),
        Fixed::from_ratio(3, 2)
    );
    // Extreme negative armor is capped, never diverges.
    assert!(armor_multiplier(-Fixed::from_int(1000)) <= Fixed::from_int(3));
    assert!(armor_multiplier(Fixed::from_int(1000)) > Fixed::ZERO);
}

#[test]
fn damage_scaling_formula() {
    let mut sim = Sim::new(cfg(WeaponId::ShortClub));
    sim.stats.values[Stat::Damage as usize] = 100;
    sim.stats.values[Stat::MeleeDamage as usize] = 50;
    sim.stats.values[Stat::CritChance as usize] = 0;
    // crit_mult 1.0 removes crit variance: 10 * (1+1.0) * (1+0.5) = 30.
    let (dmg, _) = sim.compute_hit(Fixed::from_int(10), WeaponKind::Melee, Fixed::ONE);
    assert_eq!(dmg, Fixed::from_int(30), "got {dmg}");
    // Ranged uses RangedDamage, not MeleeDamage.
    sim.stats.values[Stat::RangedDamage as usize] = 100;
    let (dmg, _) = sim.compute_hit(Fixed::from_int(10), WeaponKind::Ranged, Fixed::ONE);
    assert_eq!(dmg, Fixed::from_int(40), "got {dmg}");
}

#[test]
fn crit_multiplier_applies() {
    let mut sim = Sim::new(cfg(WeaponId::ShortClub));
    sim.stats.values[Stat::Damage as usize] = 0;
    sim.stats.values[Stat::MeleeDamage as usize] = 0;
    sim.stats.values[Stat::CritChance as usize] = 100; // 5% + 100% -> always crit
    let (dmg, crit) = sim.compute_hit(Fixed::from_int(10), WeaponKind::Melee, Fixed::from_int(2));
    assert!(crit);
    assert_eq!(dmg, Fixed::from_int(20), "got {dmg}");
}

#[test]
fn damage_enemy_respects_armor() {
    let mut sim = Sim::new(cfg(WeaponId::ShortClub));
    // Tank has armor 4 -> multiplier 15/19.
    push_enemy(
        &mut sim,
        EnemyId::Tank,
        Fixed::from_int(100),
        Fixed::from_int(100),
        Fixed::from_int(100),
    );
    let before = sim.enemies[0].hp;
    sim.damage_enemy(
        0,
        Fixed::from_int(19),
        false,
        None,
        Fixed::ZERO,
        Fixed::ZERO,
        Fixed::ZERO,
        0,
        Fixed::ZERO,
        Fixed::ZERO,
        Fixed::ZERO,
    );
    let lost = before - sim.enemies[0].hp;
    // 15/19 truncates in Q24.8, so allow a couple of steps of rounding.
    assert!(
        (lost - Fixed::from_int(15)).abs() <= Fixed::from_ratio(1, 64),
        "lost {lost}"
    );
}

#[test]
fn dodge_capped_at_60() {
    let mut sim = Sim::new(cfg(WeaponId::ShortClub));
    sim.upgrade_bonus[Stat::Dodge as usize] = 500;
    sim.recompute_stats();
    assert_eq!(sim.stat(Stat::Dodge), 60);
}

#[test]
fn lifesteal_heals_on_hit() {
    let mut sim = Sim::new(cfg(WeaponId::ShortClub));
    sim.stats.values[Stat::LifeSteal as usize] = 100;
    sim.player.hp = sim.player.max_hp - Fixed::from_int(5);
    push_enemy(
        &mut sim,
        EnemyId::Chaser,
        Fixed::from_int(100),
        Fixed::from_int(100),
        Fixed::from_int(100),
    );
    let before = sim.player.hp;
    sim.damage_enemy(
        0,
        Fixed::from_int(5),
        false,
        None,
        Fixed::ZERO,
        Fixed::ZERO,
        Fixed::ZERO,
        0,
        Fixed::ZERO,
        Fixed::ZERO,
        Fixed::ZERO,
    );
    assert_eq!(sim.player.hp, before + Fixed::ONE);
}

#[test]
fn regen_heals_over_time() {
    let mut sim = Sim::new(cfg(WeaponId::ShortClub));
    sim.wave_len = Fixed::from_int(100000);
    sim.stats.values[Stat::HpRegen as usize] = 10; // 2 HP/s
    sim.player.hp = sim.player.max_hp - Fixed::from_int(5);
    let before = sim.player.hp;
    sim.step(
        FIXED_DT,
        MoveInput {
            x: Fixed::ZERO,
            y: Fixed::ZERO,
        },
    );
    let gained = sim.player.hp - before;
    assert_eq!(gained, Fixed::from_int(2) * FIXED_DT, "gained {gained}");
}

#[test]
fn weapon_merge_same_id_tier() {
    let mut sim = Sim::new(cfg(WeaponId::ShortClub));
    sim.weapons.clear();
    assert!(sim.grant_weapon(WeaponId::Sweep, 1));
    assert!(sim.grant_weapon(WeaponId::Sweep, 1));
    assert_eq!(sim.weapons.len(), 1);
    assert_eq!(sim.weapons[0].tier, 2);
    // Cascade: another tier2 merges to tier3.
    assert!(sim.grant_weapon(WeaponId::Sweep, 2));
    assert_eq!(sim.weapons.len(), 1);
    assert_eq!(sim.weapons[0].tier, 3);
}

#[test]
fn weapon_merge_caps_at_four() {
    let mut sim = Sim::new(cfg(WeaponId::ShortClub));
    sim.weapons.clear();
    assert!(sim.grant_weapon(WeaponId::Sweep, 4));
    assert!(sim.grant_weapon(WeaponId::Sweep, 4));
    // Two tier-4 cannot merge; both kept.
    assert_eq!(sim.weapons.len(), 2);
    assert!(sim.weapons.iter().all(|w| w.tier == 4));
}

#[test]
fn weapon_cap_blocks_non_merge() {
    let mut sim = Sim::new(cfg(WeaponId::ShortClub));
    sim.weapons.clear();
    let ids = [
        WeaponId::Sweep,
        WeaponId::Thrust,
        WeaponId::Combo,
        WeaponId::Swing,
        WeaponId::ShortArrow,
        WeaponId::Missile,
    ];
    for id in ids {
        assert!(sim.grant_weapon(id, 1));
    }
    assert_eq!(sim.weapons.len(), MAX_WEAPONS);
    // Full and no matching id+tier -> rejected.
    assert!(!sim.grant_weapon(WeaponId::Fireball, 1));
    // Full but a merge is possible -> accepted.
    assert!(sim.grant_weapon(WeaponId::Sweep, 1));
    assert_eq!(sim.weapons.len(), MAX_WEAPONS);
}

#[test]
fn weapon_cadence_respects_cooldown() {
    let mut sim = Sim::new(cfg(WeaponId::ShortClub));
    sim.wave_len = Fixed::from_int(100000);
    sim.player.x = Fixed::from_int(500);
    sim.player.y = Fixed::from_int(500);
    push_enemy(
        &mut sim,
        EnemyId::Chaser,
        Fixed::from_int(540),
        Fixed::from_int(500),
        Fixed::from_int(10000),
    );
    // First attack happens immediately (cooldown starts 0).
    sim.update_weapons(FIXED_DT);
    let cd = sim.weapons[0].cooldown;
    assert!(cd > Fixed::ZERO, "cooldown should reset after attack");
    let expected = WeaponId::ShortClub.def().cooldown[0];
    assert_eq!(cd, expected, "cd {cd} vs {expected}");
}

#[test]
fn pierce_hits_multiple() {
    let mut sim = Sim::new(cfg(WeaponId::ShortArrow));
    sim.wave_len = Fixed::from_int(100000);
    // Two enemies in a line to the right of the player.
    push_enemy(
        &mut sim,
        EnemyId::Chaser,
        Fixed::from_int(600),
        Fixed::from_int(500),
        Fixed::from_int(10000),
    );
    push_enemy(
        &mut sim,
        EnemyId::Chaser,
        Fixed::from_int(640),
        Fixed::from_int(500),
        Fixed::from_int(10000),
    );
    sim.projectiles.push(Projectile {
        x: Fixed::from_int(560),
        y: Fixed::from_int(500),
        vx: Fixed::from_int(1000),
        vy: Fixed::ZERO,
        radius: Fixed::from_int(6),
        damage: Fixed::from_int(5),
        crit: false,
        pierce_left: 1,
        life: Fixed::ONE,
        from_player: true,
        weapon: Some(WeaponId::ShortArrow),
        style: ProjStyle::Arrow,
        explosion: Fixed::ZERO,
        burn: Fixed::ZERO,
        chill: Fixed::ZERO,
        chain: 0,
        last_hit: 0,
        hit_count: 0,
        len: Fixed::ZERO,
        path: [(Fixed::ZERO, Fixed::ZERO); 8],
        path_n: 0,
        accel: Fixed::ZERO,
        sway: Fixed::ZERO,
        delay: Fixed::ZERO,
    });
    // Advance until the projectile passes both enemies.
    for _ in 0..20 {
        sim.update_projectiles(FIXED_DT);
    }
    assert!(sim.enemies[0].hp < Fixed::from_int(10000));
    assert!(sim.enemies[1].hp < Fixed::from_int(10000));
}

#[test]
fn xp_levels_up() {
    let mut sim = Sim::new(cfg(WeaponId::ShortClub));
    let need = sim.player.xp_next;
    sim.gain_xp(need);
    assert_eq!(sim.player.level, 2);
    assert_eq!(sim.pending_levelups, 1);
    assert_eq!(sim.player.xp, 0);
}

#[test]
fn upgrades_no_weapon_when_full() {
    let mut sim = Sim::new(cfg(WeaponId::ShortClub));
    sim.weapons.clear();
    let ids = [
        WeaponId::Sweep,
        WeaponId::Thrust,
        WeaponId::Combo,
        WeaponId::Swing,
        WeaponId::ShortArrow,
        WeaponId::Missile,
    ];
    for id in ids {
        sim.grant_weapon(id, 1);
    }
    for _ in 0..50 {
        sim.gen_choices();
        for c in &sim.choices {
            assert!(
                matches!(c.kind, UpgradeKind::Stat(_)),
                "weapon offered at full cap"
            );
        }
    }
}

#[test]
fn deterministic_same_seed() {
    let mut a = Sim::new(cfg(WeaponId::Missile));
    let mut b = Sim::new(cfg(WeaponId::Missile));
    for _ in 0..1200 {
        let ma = bot_move(&a);
        let mb = bot_move(&b);
        a.step(FIXED_DT, ma);
        b.step(FIXED_DT, mb);
        a.drain_events().for_each(|_| {});
        b.drain_events().for_each(|_| {});
        if a.phase != Phase::Arena {
            bot_menu(&mut a);
            bot_menu(&mut b);
        }
    }
    assert_eq!(a.player.x, b.player.x);
    assert_eq!(a.player.hp, b.player.hp);
    assert_eq!(a.kills, b.kills);
    assert_eq!(a.wave, b.wave);
    assert_eq!(a.enemies.len(), b.enemies.len());
    assert_eq!(a.time, b.time);
}

#[test]
fn shop_buy_sell_reroll_lock() {
    let mut sim = Sim::new(cfg(WeaponId::ShortClub));
    sim.enter_shop();
    sim.player.materials = 1000;
    assert_eq!(sim.offers.len(), 4);
    let price = sim.offers[0].price;
    assert!(sim.buy(0));
    assert!(sim.offers[0].sold);
    assert_eq!(sim.player.materials, 1000 - price);
    // Cannot buy a sold offer.
    assert!(!sim.buy(0));
    // Lock survives reroll.
    assert!(sim.toggle_lock(1));
    let locked_kind = sim.offers[1].kind;
    let cost = sim.reroll_cost();
    assert!(sim.reroll());
    assert_eq!(sim.offers[1].kind, locked_kind);
    assert!(sim.offers[1].locked);
    assert_eq!(sim.player.materials, 1000 - price - cost);
    // Reroll cost increases.
    assert!(sim.reroll_cost() > cost);
    // Cannot sell your last weapon; selling with 2+ weapons refunds 50%.
    if sim.weapons.len() == 1 {
        assert!(!sim.sell_weapon(0));
        sim.grant_weapon(WeaponId::ShortClub, 1);
    }
    let m = sim.player.materials;
    assert!(sim.sell_weapon(0));
    assert!(sim.player.materials > m);
}

#[test]
fn buy_rejects_unaffordable() {
    let mut sim = Sim::new(cfg(WeaponId::ShortClub));
    sim.enter_shop();
    sim.player.materials = 0;
    assert!(!sim.buy(0));
}

#[test]
fn hostile_input_no_panic() {
    let mut sim = Sim::new(cfg(WeaponId::ShortClub));
    // Fixed has no NaN or infinity; the extremes of its range stand in for them.
    sim.step(
        Fixed::ZERO,
        MoveInput {
            x: Fixed::ZERO,
            y: Fixed::ZERO,
        },
    );
    sim.step(
        Fixed::MIN,
        MoveInput {
            x: Fixed::MIN,
            y: Fixed::MIN,
        },
    );
    sim.step(
        -Fixed::ONE,
        MoveInput {
            x: Fixed::ZERO,
            y: Fixed::ZERO,
        },
    );
    sim.step(
        Fixed::MAX,
        MoveInput {
            x: Fixed::ZERO,
            y: Fixed::ZERO,
        },
    );
    sim.step(
        FIXED_DT,
        MoveInput {
            x: Fixed::MAX,
            y: Fixed::MIN,
        },
    );
    sim.step(
        FIXED_DT,
        MoveInput {
            x: Fixed::MAX,
            y: Fixed::MAX,
        },
    );
    assert!(!sim.choose_upgrade(999));
    assert!(!sim.buy(999));
    assert!(!sim.sell_weapon(999));
    assert!(!sim.sell_item(999));
    assert!(!sim.reroll());
    assert!(!sim.toggle_lock(999));
    assert!(!sim.next_wave());
}

#[test]
fn item_mods_apply_by_tier() {
    let mut sim = Sim::new(cfg(WeaponId::ShortClub));
    let base = sim.stat(Stat::MaxHp);
    sim.grant_item(ItemId::LifeStone, 1);
    let t1 = sim.stat(Stat::MaxHp);
    assert!(t1 > base);
    sim.grant_item(ItemId::LifeStone, 4);
    let t4 = sim.stat(Stat::MaxHp);
    assert!(t4 > t1);
}

#[test]
fn early_waves_field_memes() {
    fn is_meme(k: EnemyId) -> bool {
        matches!(
            k,
            EnemyId::Hakimi
                | EnemyId::MaoDie
                | EnemyId::MilkFrog
                | EnemyId::Capybara
                | EnemyId::Malou
                | EnemyId::Mambo
        )
    }
    // Runtime: each of waves 1-3 actually fields a meme enemy (the spawner
    // re-skins the first Chaser of these waves as a meme guest). Track by the
    // sim's own wave counter so menu transitions cannot desync the check.
    let mut sim = Sim::new(cfg(WeaponId::Missile));
    let mut meme_wave = [false; 4];
    for _ in 0..(60 * 240) {
        sim.step(FIXED_DT, bot_move(&sim));
        sim.drain_events().for_each(|_| {});
        let w = sim.wave;
        if (1..=3).contains(&w) && sim.enemies.iter().any(|e| is_meme(e.kind)) {
            meme_wave[w as usize] = true;
        }
        if sim.phase != Phase::Arena {
            if sim.phase == Phase::Victory || sim.phase == Phase::Defeat {
                break;
            }
            bot_menu(&mut sim);
        }
        if sim.wave > 3 {
            break;
        }
    }
    for (w, &seen) in meme_wave.iter().enumerate().skip(1) {
        assert!(seen, "wave {w} never fielded a meme");
    }
}

#[test]
fn milkfrog_belly_laugh_shockwave() {
    let mut sim = Sim::new(cfg(WeaponId::Missile));
    sim.wave_len = Fixed::from_int(1000);
    let (px, py) = (sim.player.x, sim.player.y);
    // A MilkFrog right next to the player winds up its belly laugh.
    push_enemy(
        &mut sim,
        EnemyId::MilkFrog,
        px + Fixed::from_int(30),
        py,
        Fixed::from_int(200),
    );
    let idx = sim.enemies.len() - 1;
    sim.step(
        FIXED_DT,
        MoveInput {
            x: Fixed::ZERO,
            y: Fixed::ZERO,
        },
    );
    assert_eq!(sim.enemies[idx].state, AiState::Laugh);
    assert!(
        sim.hazards
            .iter()
            .any(|h| matches!(h.kind, HazardKind::Laugh))
    );
    // The windup resolves into a shockwave that damages and shoves the player.
    let x0 = sim.player.x;
    for _ in 0..40 {
        sim.step(
            FIXED_DT,
            MoveInput {
                x: Fixed::ZERO,
                y: Fixed::ZERO,
            },
        );
    }
    assert!(sim.damage_taken > Fixed::ZERO);
    assert!(sim.player.x < x0, "laugh should knock the player away");
}

#[test]
fn every_spell_card_spawns_hazards() {
    let bosses = [
        EnemyId::Butcher,
        EnemyId::Brood,
        EnemyId::Golem,
        EnemyId::Tyrant,
        EnemyId::TheDeadline,
        EnemyId::ScopeCreep,
        EnemyId::TheBurnout,
        EnemyId::MergeHell,
        EnemyId::ProdOutage,
    ];
    for kind in bosses {
        for phase in 0u8..3 {
            let mut sim = Sim::new(cfg(WeaponId::Missile));
            push_enemy(
                &mut sim,
                kind,
                Fixed::from_int(900),
                Fixed::from_int(500),
                Fixed::from_int(1000),
            );
            let i = sim.enemies.len() - 1;
            sim.enemies[i].phase = phase;
            sim.spell_cd[i] = Fixed::ZERO;
            sim.hazards.clear();
            sim.boss_spell(i);
            assert!(
                !sim.hazards.is_empty(),
                "{kind:?} phase {phase} cast no hazards"
            );
        }
    }
}

#[test]
fn phase_switch_clears_barrage_and_emits() {
    let mut sim = Sim::new(cfg(WeaponId::Missile));
    push_enemy(
        &mut sim,
        EnemyId::Butcher,
        Fixed::from_int(900),
        Fixed::from_int(500),
        Fixed::from_int(1000),
    );
    let i = sim.enemies.len() - 1;
    sim.spell_cd[i] = Fixed::ZERO;
    sim.boss_spell(i);
    let buf = sim.pattern_buf(2, Fixed::ZERO, sim.enemies[i].x, sim.enemies[i].y);
    sim.emit_danmaku(
        &buf,
        sim.enemies[i].x,
        sim.enemies[i].y,
        false,
        Fixed::ONE,
        None,
    );
    assert!(sim.projectiles.iter().any(|p| !p.from_player));
    sim.enemies[i].hp = Fixed::from_int(200); // 20% -> phase 2
    sim.update_enemies(FIXED_DT);
    assert_eq!(sim.enemies[i].phase, 2);
    assert!(sim.projectiles.iter().all(|p| p.from_player));
    assert!(
        sim.drain_events()
            .any(|e| matches!(e, SimEvent::BossPhase { phase: 2, .. }))
    );
}

#[test]
fn merge_hell_three_phases_distinct() {
    let a = crate::data::boss_card(EnemyId::MergeHell, 0).unwrap().mv;
    let b = crate::data::boss_card(EnemyId::MergeHell, 1).unwrap().mv;
    let c = crate::data::boss_card(EnemyId::MergeHell, 2).unwrap().mv;
    assert_ne!(a, b);
    assert_ne!(b, c);
    assert_ne!(a, c);
    assert_eq!(a, crate::data::MoveKind::CodeRain);
    assert_eq!(b, crate::data::MoveKind::MergeConflict);
}

#[test]
fn boss_card_covers_every_boss_phase() {
    for kind in EnemyId::ALL {
        if !kind.def().boss {
            continue;
        }
        for phase in 0u8..3 {
            assert!(
                crate::data::boss_card(kind, phase).is_some(),
                "{kind:?} p{phase}"
            );
        }
    }
}
