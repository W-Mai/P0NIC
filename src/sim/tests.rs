//! White-box unit tests for combat math and core mechanics.

use mirui::types::Fixed;

use super::*;
use crate::data::{CharacterId, EnemyId, ItemId, Stat, WeaponId, WeaponKind};
use stats::armor_multiplier;

mod audit;
mod balance;
mod builds;
mod clockout;
mod clocks;
mod discovery;
mod encounters;
mod feats;
mod field;
mod incidents;
mod interiors;
mod rooms;
mod scavenge;
mod traversal;
mod vault;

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
        kb_vx: Fixed::ZERO,
        kb_vy: Fixed::ZERO,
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
        boss_role: BossRole::Standard,
        posture: Fixed::ZERO,
        stagger_timer: Fixed::ZERO,
        stagger_count: 0,
        dps_window: Fixed::ZERO,
        phase_invuln: Fixed::ZERO,
        charge_combo: 0,
        charge_total: 0,
        prop_ambush: false,
        burn_slot: NO_RING_SLOT,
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
        [Fixed::ZERO, Fixed::ZERO],
        false,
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
        [Fixed::ZERO, Fixed::ZERO],
        false,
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
    sim.update_weapons(FIXED_DT, AimInput::Free);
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
        ast: AstFlags::EMPTY,
        slot: 0,
        recurse_depth: 0,
        bounce_left: 0,
        orbit_timer: Fixed::ZERO,
        orbit_angle: Fixed::ZERO,
    });
    // Advance until the projectile passes both enemies.
    for _ in 0..20 {
        sim.update_projectiles(FIXED_DT, AimInput::Free);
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
    // Full 6-slot T1 ring allows owned mergeable (< T4) weapons, but NEVER unowned weapons!
    let mut saw_owned_merge = false;
    for _ in 0..50 {
        sim.gen_choices();
        for c in &sim.choices {
            match c.kind {
                UpgradeKind::Stat(_) => {}
                UpgradeKind::Weapon(id, tier) => {
                    assert!(
                        ids.contains(&id) && tier == 1,
                        "only owned T1 mergeable weapons allowed at full cap, got ({id:?}, T{tier})"
                    );
                    saw_owned_merge = true;
                }
                UpgradeKind::Middleware(_, _) => panic!("wave 1 classic must not offer middleware"),
            }
        }
    }
    assert!(
        saw_owned_merge,
        "full 6-slot T1 ring should offer merge upgrades for owned < T4 weapons"
    );

    // Once all 6 ring weapons reach T4, NO weapon choice may ever appear.
    sim.weapons.clear();
    for id in ids {
        sim.grant_weapon(id, 4);
    }
    for _ in 0..50 {
        sim.gen_choices();
        for c in &sim.choices {
            assert!(
                matches!(c.kind, UpgradeKind::Stat(_)),
                "weapon offered on all-T4 full ring: {:?}",
                c.kind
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
                !sim.hazards.is_empty() || sim.projectiles.iter().any(|p| !p.from_player),
                "{kind:?} phase {phase} cast neither hazards nor enemy projectiles"
            );
        }
    }
}

#[test]
fn a_ring_volley_emits_one_shot_only_when_it_spawns() {
    let id = WeaponId::RingDanmaku;
    let mut sim = Sim::new(cfg(id));
    let fire = |sim: &mut Sim| {
        sim.fire_pattern_in_slot(
            id.def().pattern,
            id,
            1,
            0,
            Fixed::ZERO,
            sim.player.x,
            sim.player.y,
        );
        sim.drain_events()
            .filter(|ev| matches!(ev, SimEvent::ShotFired { weapon, slot: 0, .. } if *weapon == id))
            .count()
    };
    assert_eq!(fire(&mut sim), 1);
    assert!(sim.projectiles.len() > 1);
    sim.projectiles.resize(MAX_PROJECTILES, sim.projectiles[0]);
    assert_eq!(fire(&mut sim), 0);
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
    assert_eq!(a, crate::data::MoveKind::MirrorSlash);
    assert_eq!(b, crate::data::MoveKind::MergeConflict);
    assert_eq!(c, crate::data::MoveKind::ForcePush);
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

// ---- Batch A tests: 6-Slot Ring, AST, OOM Fusion, Tech Debt, Dash, Shield, Stratified Pools ----

#[test]
fn ring_swap_and_middleware_compile_downstream() {
    use crate::data::MiddlewareId;
    let mut sim = Sim::new(cfg(WeaponId::ShortArrow));
    assert!(sim.grant_middleware(MiddlewareId::RecurseProxy, 3));
    assert!(sim.grant_weapon(WeaponId::Missile, 1));
    // Slot 0 = ShortArrow, Slot 1 = RecurseProxy, Slot 2 = Missile.
    assert!(sim.compiled_ring[2].flags.contains(AstFlags::RECURSE_SPLIT));
    assert_eq!(sim.compiled_ring[2].recurse_depth, 1);
    assert!(!sim.compiled_ring[0].flags.contains(AstFlags::RECURSE_SPLIT));

    // Swap Slot 1 (RecurseProxy) and Slot 2 (Missile) -> now RecurseProxy sits at Slot 2
    // and its next clockwise weapon is Slot 0 (ShortArrow)!
    assert!(sim.swap_ring_slots(1, 2));
    assert!(sim.compiled_ring[0].flags.contains(AstFlags::RECURSE_SPLIT));
    assert!(!sim.compiled_ring[1].flags.contains(AstFlags::RECURSE_SPLIT));
}

#[test]
fn ring_crit_signal_overclocks_downstream_without_infinite_loop() {
    let mut sim = Sim::new(cfg(WeaponId::ShortArrow));
    assert!(sim.grant_weapon(WeaponId::Missile, 1));
    sim.weapons[1].cooldown = Fixed::from_int(2);
    sim.emit_ring_signal(0, SignalKind::Crit);
    let after_first = sim.weapons[1].cooldown;
    assert!(
        after_first < Fixed::from_int(2),
        "downstream cooldown should be cut by crit signal"
    );
    // Second Crit signal to the same slot in the same frame is blocked by anti-loop guard.
    sim.emit_ring_signal(0, SignalKind::Crit);
    assert_eq!(
        sim.weapons[1].cooldown, after_first,
        "ring_triggered_mask must cap overclock to 1 per slot per frame"
    );
}

#[test]
fn oom_supernova_fusion_caps_at_240_and_amplifies_damage_135_pct() {
    let mut sim = Sim::new(cfg(WeaponId::Missile));
    for _ in 0..PLAYER_PROJ_FUSION_CAP {
        sim.projectiles.push(Projectile {
            x: Fixed::from_int(400),
            y: Fixed::from_int(400),
            vx: Fixed::from_int(100),
            vy: Fixed::ZERO,
            radius: Fixed::from_int(4),
            damage: Fixed::from_int(10),
            crit: false,
            pierce_left: 0,
            life: Fixed::from_int(2),
            from_player: true,
            weapon: Some(WeaponId::Missile),
            style: ProjStyle::Bullet,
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
            ast: AstFlags::EMPTY,
            slot: 0,
            recurse_depth: 0,
            bounce_left: 0,
            orbit_timer: Fixed::ZERO,
            orbit_angle: Fixed::ZERO,
        });
    }
    assert!(sim.check_oom_fusion());
    // 240 - 48 + 1 = 193 projectiles left.
    assert_eq!(
        sim.projectiles.len(),
        PLAYER_PROJ_FUSION_CAP - OOM_ABSORB_COUNT + 1
    );
    let core = sim
        .projectiles
        .iter()
        .find(|p| p.style == ProjStyle::OomSupernova)
        .expect("OOM Supernova core spawned");
    // 48 * 10 * 1.35 = 648
    assert_eq!(core.damage, Fixed::from_int(648));
    assert_eq!(sim.oom_fusions_count, 1);
}

#[test]
fn oom_disaster_resonance_lowers_fusion_cap_to_160() {
    use crate::data::MiddlewareId;
    let mut sim = Sim::new(cfg(WeaponId::Missile));
    assert_eq!(sim.oom_fusion_cap(), PLAYER_PROJ_FUSION_CAP);
    sim.grant_item(ItemId::MemLeak, 2);
    sim.grant_middleware(MiddlewareId::MemoryLeak, 4);
    assert!(sim.has_oom_disaster_resonance());
    assert_eq!(sim.oom_fusion_cap(), OOM_DISASTER_FUSION_CAP);
}

#[test]
fn panic_dash_and_just_dodge_refund_cooldowns_and_grant_shield() {
    let mut sim = Sim::new(cfg(WeaponId::Missile));
    sim.weapons[0].cooldown = Fixed::from_int(2);
    sim.active.charge = 0;
    assert!(sim.trigger_dash(MoveInput {
        x: Fixed::ONE,
        y: Fixed::ZERO
    }));
    let full_cd = sim.dash.cooldown;
    assert!(full_cd > Fixed::ZERO);
    assert!(sim.player.invuln > Fixed::ZERO);

    // Incoming hit during the opening 0.15s just_window triggers Just Dodge instead of hurting.
    let hp_before = sim.player.hp;
    sim.hurt_player(
        Fixed::from_int(15),
        sim.player.x + Fixed::from_int(6),
        sim.player.y,
    );
    assert_eq!(sim.player.hp, hp_before);
    assert!(sim.dash.just_triggered);
    assert!(sim.active.hitstop_timer > Fixed::ZERO);
    assert!(sim.dash.cooldown <= full_cd * Fixed::HALF + Fixed::from_ratio(1, 100));
    assert!(sim.weapons[0].cooldown <= Fixed::ONE + Fixed::from_ratio(1, 100));
    assert_eq!(sim.player.shield, Fixed::from_int(4));
    assert_eq!(sim.active.charge, 1);
}

#[test]
fn tech_debt_force_ship_refactor_and_hotfix_revive() {
    let mut sim = Sim::new(cfg(WeaponId::ShortClub));
    sim.enter_shop();
    sim.player.materials = 0;
    // Normal buy fails at 0 materials, Force Ship succeeds on credit!
    assert!(!sim.buy(0));
    assert!(sim.buy_with_debt(0));
    assert!(sim.debt.pct > 0);
    assert_eq!(sim.debt.borrowed_count, 1);

    // Fresh debt borrowed during THIS shop visit is locked from immediate coin refactor.
    sim.player.materials = 100;
    assert_eq!(sim.refactorable_debt(), 0);
    assert!(!sim.can_refactor_debt());
    assert!(!sim.refactor_debt());

    // Pre-existing debt carried into the next shop visit CAN be refactored at inflated price.
    let before = sim.debt.pct;
    sim.enter_shop();
    assert_eq!(sim.refactorable_debt(), before);
    assert!(sim.can_refactor_debt());
    let cost = sim.refactor_debt_cost();
    assert!(sim.refactor_debt());
    assert!(sim.debt.pct < before);
    assert_eq!(sim.player.materials, 100 - cost);

    // Hotfix Revive resurrects from Defeat at +35% Tech Debt.
    sim.phase = Phase::Defeat;
    sim.player.alive = false;
    sim.player.hp = Fixed::ZERO;
    let debt_pre = sim.debt.pct;
    assert!(sim.hotfix_revive());
    assert_eq!(sim.phase, Phase::Arena);
    assert!(sim.player.alive);
    assert!(sim.player.hp > Fixed::ZERO);
    assert_eq!(sim.player.shield, sim.player.max_shield);
    assert!(sim.debt.pct >= debt_pre + 35 || sim.debt.pct == 100);
}

#[test]
fn drop_db_wipes_half_tech_debt_on_trigger() {
    let mut sim = Sim::new(cfg(WeaponId::ShortClub));
    sim.grant_item(ItemId::DropDb, 3);
    sim.add_tech_debt(60, false);
    assert_eq!(sim.debt.pct, 60);
    sim.wave_time = Fixed::from_int(10);
    sim.meme_tick(FIXED_DT);
    assert_eq!(sim.debt.pct, 30);
}

#[test]
fn stratified_item_pools_and_3_to_1_refactor_merge() {
    use crate::data::{ItemPool, TransformTag, item_pool, item_transform_tag};
    let mut sim = Sim::new(cfg(WeaponId::ShortClub));
    sim.wave = 12;
    // RuleBreaker pool must NEVER return a Cat* CatalogMicro item.
    for _ in 0..32 {
        let picked = sim.meta_pick_item_pool(ItemPool::RuleBreaker);
        assert_eq!(item_pool(picked), ItemPool::RuleBreaker);
    }
    // Curated scarcity: CatalogMicro items carry NO transformation tag, while
    // every one of the 8 transformation tags has curated RuleBreaker pieces.
    assert_eq!(item_transform_tag(ItemId::CatOkr), None);
    for tag in TransformTag::ALL {
        let count = ItemId::ALL
            .into_iter()
            .filter(|&id| item_transform_tag(id) == Some(tag))
            .count();
        assert!(
            count >= 6,
            "{tag:?} should have >= 6 curated items, got {count}"
        );
    }
    // 3-to-1 Refactor Merge consumes 3 neutral T1/T2 Cat* items (never triggering
    // an accidental set!), preserves 50% stats, and grants a T3 RuleBreaker.
    sim.enter_shop();
    sim.grant_item(ItemId::CatOkr, 1);
    sim.grant_item(ItemId::CatWeeklyReport, 1);
    sim.grant_item(ItemId::CatStandup, 1);
    assert_eq!(
        sim.transformations, 0,
        "neutral Cat* filler must never unlock sets"
    );
    assert!(sim.refactor_merge_ready());
    let before_len = sim.items.len();
    assert!(sim.refactor_merge_three());
    assert_eq!(sim.items.len(), before_len - 2);
    let newest = sim.items.last().unwrap();
    assert_eq!(newest.tier, 3);
    assert_eq!(item_pool(newest.def), ItemPool::RuleBreaker);
}

#[test]
fn transformation_sets_require_three_distinct_pieces_and_power_all_eight_sets() {
    use crate::data::{ActiveArtifactId, MiddlewareId, TransformTag};
    let mut sim = Sim::new(cfg(WeaponId::ShortClub));
    // 1. Duplicate copies of the same set item must ONLY count once!
    sim.grant_item(ItemId::Magnet, 1);
    sim.grant_item(ItemId::Magnet, 1);
    sim.grant_item(ItemId::Magnet, 1);
    assert_eq!(sim.tag_counts[TransformTag::CapitalDebt as usize], 1);
    assert!(!sim.has_transformation(TransformTag::CapitalDebt));

    // 2. Two more DISTINCT CapitalDebt pieces unlock Capital Reaper.
    sim.grant_item(ItemId::Interest, 1);
    sim.grant_item(ItemId::PiePromise, 1);
    assert_eq!(sim.tag_counts[TransformTag::CapitalDebt as usize], 3);
    assert!(sim.has_transformation(TransformTag::CapitalDebt));

    // 3. Void Kernel unlocks via distinct Item + Middleware + ActiveArtifact and grants Hover!
    sim.grant_item(ItemId::NotFound404, 2);
    sim.grant_middleware(MiddlewareId::GcBlackHole, 2);
    sim.equip_active_artifact(ActiveArtifactId::VoidProjector);
    assert!(sim.has_transformation(TransformTag::VoidKernel));
    assert_eq!(sim.mobility(), crate::sim::Mobility::Hover);

    // 4. 996 Overdrive unlocks and dashing grants +35 ASPD, +20 SPD, and shockwave!
    sim.grant_item(ItemId::Overtime, 2);
    sim.grant_item(ItemId::Involution, 2);
    sim.grant_item(ItemId::DodgeBlast, 2);
    assert!(sim.has_transformation(TransformTag::CrunchOverdrive));
    let base_aspd = sim.stat(Stat::AttackSpeed);
    let base_spd = sim.stat(Stat::Speed);
    assert!(sim.trigger_dash(MoveInput {
        x: Fixed::ONE,
        y: Fixed::ZERO
    }));
    assert_eq!(sim.stat(Stat::AttackSpeed), base_aspd + 35);
    assert_eq!(sim.stat(Stat::Speed), base_spd + 20);

    // 5. Tri-Phase Alchemist unlocks cleanly with 3 distinct elemental pieces.
    sim.grant_item(ItemId::FireSeed, 2);
    sim.grant_item(ItemId::IceSeed, 2);
    sim.grant_item(ItemId::WorkSmell, 2);
    assert!(sim.has_transformation(TransformTag::ElementalAlch));
}

#[test]
fn blue_shield_absorbs_hits_before_real_hp() {
    let mut sim = Sim::new(cfg(WeaponId::ShortClub));
    let hp_start = sim.player.hp;
    sim.add_shield(Fixed::from_int(15));
    sim.hurt_player(Fixed::from_int(8), sim.player.x, sim.player.y);
    assert_eq!(sim.player.hp, hp_start, "shield should absorb full hit");
    assert_eq!(sim.player.real_hp_lost_wave, Fixed::ZERO);
    assert!(sim.player.shield < Fixed::from_int(15));
}

// ---- Boss durability, Phase Gate, Soft DPS Dampener, BSOD Stagger, Gimmicks & Debt Collector ----

#[test]
fn boss_phase_gate_blocks_single_frame_one_shot_and_emits_phase() {
    let mut sim = Sim::new(cfg(WeaponId::ShortClub));
    let uid = sim.spawn_enemy(
        EnemyId::Butcher,
        Fixed::from_int(600),
        Fixed::from_int(500),
        false,
    );
    assert_ne!(uid, 0);
    let idx = sim.enemies.iter().position(|e| e.uid == uid).unwrap();
    let max_hp = sim.enemies[idx].max_hp;
    // A massive 50,000-damage hit MUST clamp at Butcher's asymmetric 78% Phase Gate!
    sim.apply_direct_damage(idx, Fixed::from_int(50_000), true, None);
    let gate = boss_phase_threshold_hp(BossRole::Standard, EnemyId::Butcher, max_hp, 1)
        .expect("Butcher P2 threshold");
    assert_eq!(
        sim.enemies[idx].hp, gate,
        "massive burst must clamp exactly at Butcher's 78% gate"
    );
    assert_eq!(sim.enemies[idx].phase, 1);
    assert_eq!(sim.enemies[idx].phase_invuln, BOSS_PHASE_INVULN);
    assert!(sim.drain_events().any(|e| matches!(
        e,
        SimEvent::BossPhase {
            kind: EnemyId::Butcher,
            phase: 1
        }
    )));
    // Butcher P2 immediately erects 4 support pillars!
    let pillars = sim
        .boss_arena
        .nodes
        .iter()
        .filter(|n| n.active && n.kind == BossNodeKind::SupportPillar)
        .count();
    assert_eq!(pillars, 4);
}

#[test]
fn boss_bsod_stagger_opens_a_larger_budget_and_applies_160_pct_vuln() {
    let mut sim = Sim::new(cfg(WeaponId::ShortClub));
    let uid = sim.spawn_enemy(
        EnemyId::Golem,
        Fixed::from_int(600),
        Fixed::from_int(500),
        false,
    );
    let idx = sim.enemies.iter().position(|e| e.uid == uid).unwrap();
    // Fill posture to 100% -> triggers 3.5s BSOD Stagger.
    sim.add_boss_posture(idx, Fixed::from_int(100));
    assert!(sim.enemies[idx].stagger_timer >= BOSS_STAGGER_DURATION - Fixed::from_ratio(1, 10));
    assert!(
        sim.drain_events()
            .any(|e| matches!(e, SimEvent::BossStaggered { uid: u, .. } if u == uid))
    );
    // A strike within the open budget gets the full 1.6x bonus.
    let before = sim.enemies[idx].hp;
    let raw = Fixed::from_int(100);
    let dealt = sim.apply_boss_damage_rules(idx, raw, super::boss_ai::BossHit::Direct);
    assert_eq!(dealt, Fixed::from_int(160));
    assert_eq!(sim.enemies[idx].hp, before);
}

#[test]
fn golem_core_laser_is_occluded_by_stone_pillar() {
    let mut sim = Sim::new(cfg(WeaponId::ShortClub));
    let uid = sim.spawn_enemy(
        EnemyId::Golem,
        Fixed::from_int(500),
        Fixed::from_int(500),
        false,
    );
    let idx = sim.enemies.iter().position(|e| e.uid == uid).unwrap();
    // Place a StonePillar directly along +X at distance 200.
    sim.boss_arena.nodes[0] = BossNode {
        active: true,
        kind: BossNodeKind::StonePillar,
        x: Fixed::from_int(700),
        y: Fixed::from_int(500),
        radius: Fixed::from_int(34),
        hp: Fixed::from_int(999),
        max_hp: Fixed::from_int(999),
        timer: Fixed::ZERO,
        aux: Fixed::ZERO,
    };
    let occ = sim.laser_occluded_length(
        sim.enemies[idx].x,
        sim.enemies[idx].y,
        Fixed::ZERO,
        Fixed::from_int(900),
    );
    assert!(
        occ <= Fixed::from_int(210),
        "laser must stop at the StonePillar (200u), got {occ}"
    );
}

#[test]
fn prod_outage_server_rack_rollback_ends_blackout_and_staggers() {
    let mut sim = Sim::new(cfg(WeaponId::ShortClub));
    let uid = sim.spawn_enemy(
        EnemyId::ProdOutage,
        Fixed::from_int(400),
        Fixed::from_int(400),
        false,
    );
    let idx = sim.enemies.iter().position(|e| e.uid == uid).unwrap();
    sim.on_boss_phase_enter(idx, 1);
    assert!(sim.boss_arena.blackout);
    // Mark first two racks repaired, stand beside the 3rd for 1.6s.
    let mut racks = [0usize; 3];
    let mut rn = 0;
    for (ni, n) in sim.boss_arena.nodes.iter().enumerate() {
        if n.active && n.kind == BossNodeKind::ServerRack && rn < 3 {
            racks[rn] = ni;
            rn += 1;
        }
    }
    assert_eq!(rn, 3);
    sim.boss_arena.nodes[racks[0]].aux = Fixed::ONE;
    sim.boss_arena.nodes[racks[1]].aux = Fixed::ONE;
    sim.player.x = sim.boss_arena.nodes[racks[2]].x;
    sim.player.y = sim.boss_arena.nodes[racks[2]].y;
    for _ in 0..100 {
        sim.update_boss_arena(FIXED_DT);
    }
    assert!(
        !sim.boss_arena.blackout,
        "repairing 3/3 racks ends blackout"
    );
    assert!(
        sim.enemies[idx].stagger_timer > Fixed::ZERO,
        "repairing 3/3 triggers super BSOD stagger"
    );
}

#[test]
fn debt_collector_spawns_at_100_pct_and_kill_wipes_debt_to_zero() {
    use crate::data::{ItemPool, item_pool};
    let mut sim = Sim::new(cfg(WeaponId::ShortClub));
    sim.add_tech_debt(100, false);
    assert_eq!(sim.debt.pct, 100);
    // Advance > 3.0s in Q24.8 ticks (1/60 rounds to 1/64, so 200 ticks = 3.125s) -> Debt Collector breaks into the arena!
    for _ in 0..200 {
        sim.update_boss_arena(FIXED_DT);
    }
    let ci = sim
        .enemies
        .iter()
        .position(|e| e.alive && e.boss_role == BossRole::DebtCollector)
        .expect("Debt Collector should spawn after 3s at 100% Tech Debt");
    let items_before = sim.items.len();
    // Slay Debt Collector -> debt resets to 0%, borrowed gear kept, T4 RuleBreaker dropped!
    sim.enemies[ci].hp = Fixed::ZERO;
    sim.reap_enemies();
    assert_eq!(sim.debt.pct, 0);
    assert!(!sim.debt.collector_active);
    assert_eq!(sim.debt.collectors_defeated, 1);
    assert_eq!(sim.items.len(), items_before + 1);
    let drop = sim.items.last().unwrap();
    assert_eq!(drop.tier, 4);
    assert_eq!(item_pool(drop.def), ItemPool::RuleBreaker);
}

#[test]
fn all_nine_bosses_have_knockback_immunity_and_survive_phase_entries() {
    let bosses = [
        EnemyId::TheDeadline,
        EnemyId::Butcher,
        EnemyId::ScopeCreep,
        EnemyId::Brood,
        EnemyId::TheBurnout,
        EnemyId::MergeHell,
        EnemyId::Golem,
        EnemyId::ProdOutage,
        EnemyId::Tyrant,
    ];
    for kind in bosses {
        assert_eq!(
            kind.def().knockback_resist,
            Fixed::ONE,
            "{kind:?} knockback resist"
        );
        let mut sim = Sim::new(cfg(WeaponId::Missile));
        let uid = sim.spawn_enemy(kind, Fixed::from_int(700), Fixed::from_int(500), false);
        let idx = sim.enemies.iter().position(|e| e.uid == uid).unwrap();
        sim.on_boss_phase_enter(idx, 1);
        sim.on_boss_phase_enter(idx, 2);
        for _ in 0..30 {
            sim.step(
                FIXED_DT,
                MoveInput {
                    x: Fixed::ZERO,
                    y: Fixed::ZERO,
                },
            );
        }
    }
}

#[test]
fn tower_floor_generator_is_deterministic_and_tight_knit_over_100_seeds() {
    use super::tower::{RoomKind, TOWER_COLS, TOWER_ROWS, TileKind, TowerState};

    for seed in 1u64..=100 {
        let floor = ((seed % 4) + 1) as u8;
        let a = TowerState::generate(floor, 0, seed * 0x9E37_79B9);
        let b = TowerState::generate(floor, 0, seed * 0x9E37_79B9);
        assert_eq!(a.tiles, b.tiles, "seed {seed} must be byte-identical");
        assert_eq!(a.room_count, TowerState::expected_room_count(floor, 0));

        let mut glass_count = 0usize;
        let mut vault_door_count = 0usize;
        let mut cracked_count = 0usize;
        let mut open_door_count = 0usize;
        for r in 0..TOWER_ROWS {
            for c in 0..TOWER_COLS {
                match a.tile(c, r) {
                    TileKind::ArmoredGlass => glass_count += 1,
                    TileKind::DoorVault => vault_door_count += 1,
                    TileKind::WallCracked => cracked_count += 1,
                    TileKind::DoorOpen => open_door_count += 1,
                    _ => {}
                }
            }
        }
        assert!(glass_count >= 4, "missing security windows on seed {seed}");
        assert!(
            vault_door_count >= 4,
            "Vault laser gate missing on seed {seed}"
        );
        assert!(
            cracked_count >= 4,
            "Secret room cracked wall missing on seed {seed}"
        );
        assert!(
            open_door_count >= 16,
            "2-tile wide doorways missing on seed {seed}"
        );

        // Atrium center must be walkable and inside RoomKind::Atrium.
        let (ax, ay) = a.rooms[0].center_world();
        let (ac, ar) = TowerState::world_to_tile(ax, ay);
        assert!(a.tile(ac, ar).walkable());
        assert_eq!(a.rooms[0].kind, RoomKind::Atrium);
    }
}

#[test]
fn tower_floors_scale_progressively_with_zero_overlap_and_full_bfs_reachability() {
    use super::tower::{
        RoomKind, TOWER_CELLS, TOWER_COLS, TOWER_LAYOUT_COUNT, TOWER_ROWS, TileKind, TowerState,
    };

    assert_eq!(TowerState::expected_room_count(1, 0), 7);
    assert_eq!(TowerState::expected_room_count(2, 0), 9);
    assert_eq!(TowerState::expected_room_count(3, 0), 10);
    assert_eq!(TowerState::expected_room_count(4, 0), 11);
    assert_eq!(TowerState::expected_room_count(5, 0), 12);
    assert_eq!(TowerState::expected_room_count(6, 0), 12);
    assert_eq!(TowerState::expected_room_count(7, 0), 12);
    assert_eq!(TowerState::expected_room_count(1, 1), 12);
    assert_eq!(TowerState::expected_room_count(1, 2), 13);

    for layout_id in 0..TOWER_LAYOUT_COUNT as u8 {
        for mirror in [false, true] {
            let mut prev_floor_tiles = 0usize;
            for (floor, lap) in [
                (1, 0),
                (2, 0),
                (3, 0),
                (4, 0),
                (5, 0),
                (6, 0),
                (7, 0),
                (1, 1),
                (1, 2),
            ] {
                let t = TowerState::generate_with_layout(floor, lap, layout_id, mirror);
                let n = usize::from(t.room_count);
                assert_eq!(
                    t.room_count,
                    TowerState::expected_room_count(floor, lap),
                    "layout={layout_id} mirror={mirror} floor={floor} lap={lap}"
                );

                // 1. Bounds & strict zero-overlap check across all rooms.
                let mut owner = [u8::MAX; TOWER_CELLS];
                for ri in 0..n {
                    let rm = t.rooms[ri];
                    assert!(rm.active);
                    assert!(
                        rm.x0 >= 1
                            && rm.y0 >= 1
                            && usize::from(rm.x0 + rm.w) < TOWER_COLS
                            && usize::from(rm.y0 + rm.h) < TOWER_ROWS,
                        "room {ri} out of bounds on layout={layout_id} mirror={mirror} floor={floor} lap={lap}: {rm:?}"
                    );
                    for r in usize::from(rm.y0)..usize::from(rm.y0 + rm.h) {
                        for c in usize::from(rm.x0)..usize::from(rm.x0 + rm.w) {
                            let idx = r * TOWER_COLS + c;
                            assert_eq!(
                                owner[idx],
                                u8::MAX,
                                "room {ri} overlaps room {} at ({c},{r}) on layout={layout_id} mirror={mirror} floor={floor}",
                                owner[idx]
                            );
                            owner[idx] = ri as u8;
                        }
                    }
                    let (cx, cy) = rm.center_world();
                    let (cc, cr) = TowerState::world_to_tile(cx, cy);
                    assert!(
                        t.tile(cc, cr).walkable(),
                        "room {ri} center ({cc},{cr}) must stay walkable on layout={layout_id} floor={floor}"
                    );
                }

                // 2. BFS from Atrium center must reach EVERY non-Vault, non-Secret room center!
                let (ax, ay) = t.rooms[0].center_world();
                let (ac, ar) = TowerState::world_to_tile(ax, ay);
                let mut seen = [false; TOWER_CELLS];
                let mut q = [0usize; TOWER_CELLS];
                let mut head = 0usize;
                let mut tail = 0usize;
                let start = ar * TOWER_COLS + ac;
                seen[start] = true;
                q[tail] = start;
                tail += 1;
                while head < tail {
                    let cur = q[head];
                    head += 1;
                    let c = cur % TOWER_COLS;
                    let r = cur / TOWER_COLS;
                    for (dc, dr) in [(-1isize, 0), (1, 0), (0, -1), (0, 1)] {
                        let nc = c as isize + dc;
                        let nr = r as isize + dr;
                        if nc >= 0
                            && nr >= 0
                            && (nc as usize) < TOWER_COLS
                            && (nr as usize) < TOWER_ROWS
                        {
                            let ni = nr as usize * TOWER_COLS + nc as usize;
                            if !seen[ni] && t.tile(nc as usize, nr as usize).walkable() {
                                seen[ni] = true;
                                q[tail] = ni;
                                tail += 1;
                            }
                        }
                    }
                }
                for (ri, &rm) in t.rooms.iter().enumerate().take(n) {
                    let (cx, cy) = rm.center_world();
                    let (cc, cr) = TowerState::world_to_tile(cx, cy);
                    let reachable = seen[cr * TOWER_COLS + cc];
                    if matches!(rm.kind, RoomKind::Vault | RoomKind::Secret) {
                        assert!(
                            !reachable,
                            "locked {:?} room {ri} leaked open on layout={layout_id} floor={floor}",
                            rm.kind
                        );
                    } else {
                        assert!(
                            reachable,
                            "room {ri} ({:?}) unreachable from Atrium on layout={layout_id} mirror={mirror} floor={floor} lap={lap}",
                            rm.kind
                        );
                    }
                }

                // 3. Monotonically increasing floor footprint across 1F -> 5F -> Lap 2.
                if floor <= 5 && lap == 0 {
                    assert!(
                        tail > prev_floor_tiles,
                        "floor {floor} walkable area ({tail}) must exceed previous floor ({prev_floor_tiles}) on layout={layout_id}"
                    );
                    prev_floor_tiles = tail;
                }

                // 4. Interior tactical glass baffles exist on 3F+.
                if floor >= 3 && lap == 0 {
                    let glass_total = (0..TOWER_CELLS)
                        .filter(|&i| TileKind::from_u8(t.tiles[i]) == TileKind::WallGlass)
                        .count();
                    assert!(
                        glass_total >= 2,
                        "3F+ should include interior tactical glass cover (got {glass_total}) on layout={layout_id} floor={floor}"
                    );
                }

                // 5. Specialty room archetypes appear progressively on 2F+ / 3F+.
                if floor >= 2 && lap == 0 {
                    assert!(
                        t.rooms[..n].iter().any(|r| r.kind == RoomKind::ServerRack),
                        "2F+ must include a ServerRack room"
                    );
                    assert!(
                        t.rooms[..n].iter().any(|r| r.kind == RoomKind::EliteTrial),
                        "2F+ must include an EliteTrial room"
                    );
                }
                if floor >= 3 && lap == 0 {
                    assert!(
                        t.rooms[..n].iter().any(|r| r.kind == RoomKind::BreakLounge),
                        "3F+ must include a peaceful BreakLounge room"
                    );
                }
            }
        }
    }
}

#[test]
fn tower_elite_trial_clear_spawns_free_high_tier_pedestal_and_break_lounge_is_peaceful() {
    use super::tower::{RoomKind, RunMode};
    let mut sim = Sim::new_with_mode(cfg(WeaponId::Missile), RunMode::Tower);
    sim.enter_tower_floor(3, 0);
    let n = usize::from(sim.tower.room_count);
    let lounge = sim.tower.rooms[..n]
        .iter()
        .find(|r| r.kind == RoomKind::BreakLounge)
        .expect("3F BreakLounge");
    assert!(lounge.cleared, "BreakLounge starts peaceful/cleared");
    let trial_idx = sim.tower.rooms[..n]
        .iter()
        .position(|r| r.kind == RoomKind::EliteTrial)
        .expect("3F EliteTrial");
    let (tx, ty) = sim.tower.rooms[trial_idx].center_world();
    let peds_before = sim
        .world_props
        .pedestals
        .iter()
        .filter(|p| p.active && p.price == 0)
        .count();
    sim.player.x = tx;
    sim.player.y = ty;
    sim.update_tower(Fixed::from_ratio(1, 60));
    assert_eq!(sim.tower.active_combat_room, Some(trial_idx as u8));
    // Clear all waves in EliteTrial and confirm a free T3/T4 pedestal spawns!
    sim.tower.rooms[trial_idx].combat_waves_left = 0;
    sim.enemies.clear();
    sim.update_tower(Fixed::from_ratio(1, 60));
    assert!(sim.tower.rooms[trial_idx].cleared);
    let peds_after = sim
        .world_props
        .pedestals
        .iter()
        .filter(|p| p.active && p.price == 0)
        .count();
    assert!(
        peds_after > peds_before,
        "clearing EliteTrial must spawn a guaranteed free T3/T4 3D pedestal"
    );
}

#[test]
fn elemental_ground_reactions_and_cross_fusions_trigger_deterministically() {
    use super::props::{ElementStimulus, SurfaceKind};

    let mut sim = Sim::new(cfg(WeaponId::Missile));
    let cx = Fixed::from_int(600);
    let cy = Fixed::from_int(500);

    // 1. Coffee + Lightning -> 300% shock damage to enemy standing in Coffee!
    sim.spawn_surface(SurfaceKind::Coffee, cx, cy, Fixed::from_int(100));
    let uid = sim.spawn_enemy(EnemyId::Chaser, cx + Fixed::from_int(20), cy, false);
    let idx = sim.enemies.iter().position(|e| e.uid == uid).unwrap();
    sim.enemies[idx].hp = Fixed::from_int(200);
    sim.enemies[idx].max_hp = Fixed::from_int(200);
    let hp_before = sim.enemies[idx].hp;
    assert!(sim.react_surface_at(cx, cy, ElementStimulus::Lightning, Fixed::from_int(20)));
    assert!(
        sim.enemies[idx].hp <= hp_before - Fixed::from_int(60),
        "Coffee+Lightning must deal >= 300% (60) shock damage"
    );

    // 2. Oil + Fire -> BurningOil!
    let ox = Fixed::from_int(900);
    sim.spawn_surface(SurfaceKind::Oil, ox, cy, Fixed::from_int(90));
    assert!(sim.react_surface_at(ox, cy, ElementStimulus::Fire, Fixed::from_int(15)));
    assert!(
        sim.world_props
            .patches
            .iter()
            .any(|p| p.active && p.kind == SurfaceKind::BurningOil)
    );

    // 3. Coffee + Cryo -> IcedAmericano!
    let ix = Fixed::from_int(300);
    sim.spawn_surface(SurfaceKind::Coffee, ix, cy, Fixed::from_int(90));
    sim.spawn_surface(SurfaceKind::Cryo, ix, cy, Fixed::from_int(90));
    assert!(
        sim.world_props
            .patches
            .iter()
            .any(|p| p.active && p.kind == SurfaceKind::IcedAmericano)
    );

    // 4. Cryo + Fire -> SteamMist!
    let sx = Fixed::from_int(1150);
    sim.spawn_surface(SurfaceKind::Cryo, sx, cy, Fixed::from_int(90));
    assert!(sim.react_surface_at(sx, cy, ElementStimulus::Fire, Fixed::from_int(12)));
    assert!(
        sim.world_props
            .patches
            .iter()
            .any(|p| p.active && p.kind == SurfaceKind::SteamMist)
    );
}

#[test]
fn tower_natural_wall_breach_vault_three_paths_and_pedestal_pickup() {
    use super::tower::{RunMode, TOWER_COLS, TOWER_ROWS, TOWER_TILE, TileKind};

    // Both purchases need an actual cleared-room approach.
    let mut sim_a = Sim::new_with_mode(cfg(WeaponId::Missile), RunMode::Tower);
    assert!(sim_a.tower.active);
    sim_a.player.materials = 500;
    assert!(!sim_a.open_vault_pay());
    vault::approach(&mut sim_a);
    assert!(sim_a.open_vault_pay());
    assert_eq!(sim_a.player.materials, 500 - sim_a.vault_pay_cost());
    assert!(sim_a.tower.vault_unlocked);

    let mut sim_b = Sim::new_with_mode(cfg(WeaponId::Missile), RunMode::Tower);
    let debt_before = sim_b.debt.pct;
    assert!(!sim_b.open_vault_debt());
    vault::approach(&mut sim_b);
    assert!(sim_b.open_vault_debt());
    assert!(sim_b.tower.vault_unlocked);
    assert_eq!(sim_b.debt.pct, debt_before + 40);

    // Path C: Blast the gate in person, survive lockdown to unlock.
    let mut sim_c = Sim::new_with_mode(cfg(WeaponId::Missile), RunMode::Tower);
    let (vx, vy) = vault::approach(&mut sim_c);
    sim_c.active.aim_mode = AimMode::Manual;
    let mut cracked_xy = None;
    for r in 0..TOWER_ROWS {
        for c in 0..TOWER_COLS {
            let wx = Fixed::from_int(c as i32 * TOWER_TILE + TOWER_TILE / 2);
            let wy = Fixed::from_int(r as i32 * TOWER_TILE + TOWER_TILE / 2);
            if sim_c.tower.tile(c, r) == TileKind::WallCracked && cracked_xy.is_none() {
                cracked_xy = Some((wx, wy));
            }
        }
    }
    assert!(sim_c.damage_tower_wall(vx, vy, Fixed::from_int(60), Fixed::from_int(60), true));
    assert!(!sim_c.tower.vault_unlocked);
    assert!(sim_c.tower.vault_lockdown_timer >= Fixed::from_int(11));
    let wallet = (sim_c.player.materials, sim_c.player.shield);
    let wave1_enemies = sim_c.enemies.len();
    assert!(wave1_enemies >= 5);
    // Timeout with enemies alive spawns elite reinforcements and keeps doors locked!
    sim_c.update_tower(Fixed::from_int(12));
    assert!(!sim_c.tower.vault_unlocked);
    assert!(sim_c.enemies.len() > wave1_enemies);
    // Clearing all lockdown guards unlocks the vault with zero duplicate room-clear payout.
    sim_c.enemies.clear();
    sim_c.update_tower(FIXED_DT);
    assert!(sim_c.tower.vault_unlocked);
    assert_eq!(wallet, (sim_c.player.materials, sim_c.player.shield));

    // Natural bomb-free breach of WallCracked reveals Secret Room!
    let (cx, cy) = cracked_xy.expect("cracked secret wall tile");
    assert!(sim_c.damage_tower_wall(cx, cy, Fixed::from_int(60), Fixed::from_int(60), true));
    assert!(sim_c.tower.secret_breached);

    // 3D Pedestal pickup on Force Ship Tech Debt!
    let ped = sim_c
        .world_props
        .pedestals
        .iter()
        .copied()
        .find(|p| p.active && p.price > 0)
        .expect("atrium shop pedestal");
    sim_c.player.x = ped.x;
    sim_c.player.y = ped.y;
    sim_c.player.materials = 0;
    let debt_pre = sim_c.debt.pct;
    assert!(sim_c.interact_nearest_pedestal(true));
    assert!(sim_c.debt.pct > debt_pre);
}

#[test]
fn classic_route_forks_roll_apply_and_pay_rewards() {
    use super::route_fork::RouteForkKind;

    let mut sim = Sim::new(cfg(WeaponId::Missile));
    sim.wave = 2;
    sim.enter_shop();
    assert_eq!(sim.route_fork.choices[0], RouteForkKind::StandardSprint);
    assert_ne!(sim.route_fork.choices[1], sim.route_fork.choices[2]);

    // Pick CapitalGamble explicitly and verify +100 materials, -25% debt & 30% discount reward!
    sim.route_fork.choices[1] = RouteForkKind::CapitalGamble;
    assert!(sim.select_route_fork(1));
    assert!(sim.next_wave());
    assert_eq!(sim.wave, 3);
    assert_eq!(sim.route_fork.active, RouteForkKind::CapitalGamble);

    sim.add_tech_debt(40, false);
    let mat_before = sim.player.materials;
    let debt_before = sim.debt.pct;
    sim.apply_active_route_fork_reward();
    assert_eq!(sim.player.materials, mat_before + 100);
    assert_eq!(sim.debt.pct, debt_before - 25);
    assert_eq!(sim.route_fork.shop_discount_pct, 30);

    // ServerAnomaly doubles XP gain!
    sim.route_fork.active = RouteForkKind::ServerAnomaly;
    let xp_before = sim.player.xp;
    sim.gain_xp(2);
    assert_eq!(sim.player.xp, xp_before + 4);
}

#[test]
fn hidden_endgame_floors_5f_nasdaq_and_404_void_boss_shapeshift() {
    use super::boss_ai::BossRole;
    use super::tower::RunMode;

    let mut sim = Sim::new_with_mode(cfg(WeaponId::Missile), RunMode::Tower);
    sim.enter_tower_floor(4, 0);
    // Unlock both hidden routes (materials >= 150 -> 5F Nasdaq; secret_breached -> 404 Void).
    sim.player.materials = 200;
    sim.tower.secret_breached = true;
    // Clear 4F boss hall to spawn Elevator + GlitchRift.
    sim.tower.active_combat_room = Some(6);
    sim.tower.rooms[6].combat_waves_left = 0;
    sim.enemies.clear();
    sim.update_tower(FIXED_DT);
    assert!(sim.tower.elevator_ready);
    assert!(sim.tower.glitch_rift_ready);
    assert!(sim.tower.can_enter_nasdaq_5f);
    assert!(sim.tower.can_enter_void_404);

    // Enter 5F Nasdaq Bell Tower and verify NasdaqBehemoth spawns with KPI board!
    assert!(sim.enter_hidden_floor(false));
    assert_eq!(sim.tower.floor, 5);
    let uid5 = sim.spawn_nasdaq_behemoth(Fixed::from_int(1600), Fixed::from_int(1800));
    assert_ne!(uid5, 0);
    assert!(sim.boss_arena.board.active);

    // Enter 404 Undefined Void (floor 6) and verify Undefined404 shapeshifts after 6s!
    sim.enter_tower_floor(4, 0);
    sim.tower.glitch_rift_ready = true;
    sim.tower.can_enter_void_404 = true;
    assert!(sim.enter_hidden_floor(true));
    assert_eq!(sim.tower.floor, 6);
    let uid404 = sim.spawn_undefined_404(Fixed::from_int(1600), Fixed::from_int(1800));
    let bi = sim.enemies.iter().position(|e| e.uid == uid404).unwrap();
    assert_eq!(sim.enemies[bi].boss_role, BossRole::Undefined404);
    let initial_form = sim.enemies[bi].kind;
    sim.boss_arena.gimmick_timer = Fixed::ZERO;
    sim.update_boss_arena(FIXED_DT);
    assert_ne!(
        sim.enemies[bi].kind, initial_form,
        "Undefined404 must shapeshift on timer"
    );
    // Defeating Undefined404 marks void_404_defeated!
    sim.enemies[bi].hp = Fixed::ZERO;
    sim.reap_enemies();
    assert!(sim.tower.void_404_defeated);
}

#[test]
fn capped_intern_purchases_never_pay_down_other_debt() {
    let mut sim = Sim::new_with_options(cfg(WeaponId::Missile), RunMode::Classic, true);
    assert_eq!(sim.add_tech_debt(75, true), 75);
    assert_eq!(sim.add_tech_debt(20, false), 20);
    let offer = OfferKind::Weapon(WeaponId::Missile, 1);
    assert!(sim.spawn_pedestal(offer, sim.player.x, sim.player.y, 20, 0, false, false));
    assert_eq!(sim.preview_tech_debt(10, true), 0);
    assert!(sim.interact_nearest_pedestal(true));
    assert_eq!(sim.debt.pct, 95);

    sim.grant_item(ItemId::BuckPass, 1);
    assert_eq!(sim.add_tech_debt(20, true), 0);
    assert!(!sim.debt.buck_pass_used);
    assert_eq!(sim.preview_tech_debt(35, false), 0);
    assert!(!sim.debt.buck_pass_used);
    assert_eq!(sim.add_tech_debt(35, false), 0);
    assert!(sim.debt.buck_pass_used);
    assert_eq!(sim.preview_tech_debt(35, false), 5);
    assert_eq!(sim.add_tech_debt(35, false), 5);
    assert_eq!(sim.debt.pct, 100);
    assert!(sim.debt.collector_active);
    assert_eq!(sim.add_tech_debt(25, true), 0);
    assert_eq!(sim.debt.pct, 100);
}

#[test]
fn five_tainted_heroes_rewrite_rules_and_dark_closet_unlocks_meta() {
    use super::props::PropKind;
    use super::tainted::{TAINTED_ARCHITECT_ITEM_CAP, TaintedKind};
    use super::tower::RunMode;
    use crate::data::{ActiveArtifactId, CharacterId, ItemId};

    let make = |c: CharacterId, w: WeaponId, mode: RunMode| {
        Sim::new_with_options(
            RunConfig {
                character: c,
                weapon: w,
                danger: 0,
                seed: 77,
            },
            mode,
            true,
        )
    };

    // 1. Zero-Margin Intern (Allrounder): 1 HP, 20 Shield, CtrlZDice, shop debt capped at 89%!
    let mut intern = make(CharacterId::Allrounder, WeaponId::Missile, RunMode::Classic);
    assert_eq!(intern.tainted_kind(), Some(TaintedKind::ZeroMarginIntern));
    assert_eq!(intern.player.max_hp, Fixed::ONE);
    assert_eq!(intern.player.shield, intern.player.max_shield);
    assert_eq!(intern.active.artifact, Some(ActiveArtifactId::CtrlZDice));
    intern.add_tech_debt(95, true);
    assert_eq!(
        intern.debt.pct, 89,
        "Zero-Margin Intern shop debt caps at 89%"
    );

    // 2. Minimalist Architect (Ranger): capped at 8 items + +35% amplified item stats!
    let mut arch = make(CharacterId::Ranger, WeaponId::Missile, RunMode::Classic);
    for _ in 0..10 {
        arch.grant_item(ItemId::LifeStone, 1);
    }
    assert_eq!(arch.items.len(), TAINTED_ARCHITECT_ITEM_CAP);

    // 3. Berserk Monk (Warrior): BREACH_FORCE compiled onto ring!
    let monk = make(CharacterId::Warrior, WeaponId::ShortClub, RunMode::Classic);
    assert!(
        monk.compiled_ring[0]
            .flags
            .contains(super::synergy::AstFlags::BREACH_FORCE)
    );

    // 4. Leverage Broker (Engineer): starts 50% Debt + 200 coins!
    let broker = make(CharacterId::Engineer, WeaponId::Missile, RunMode::Classic);
    assert_eq!(broker.debt.pct, 50);
    assert!(broker.player.materials >= 200);

    // 5. Null-Glitch Entity (Mage): rotating non-empty glitch AstFlags on ring!
    let glitch = make(CharacterId::Mage, WeaponId::Missile, RunMode::Classic);
    assert!(!glitch.compiled_ring[0].flags.is_empty());

    // 6. Dark Closet in 3F Secret Room unlocks the active hero's Tainted form!
    let mut tower = Sim::new_with_mode(cfg(WeaponId::Missile), RunMode::Tower);
    tower.enter_tower_floor(3, 0);
    let closet = tower
        .world_props
        .props
        .iter()
        .copied()
        .find(|p| p.active && p.kind == PropKind::TaintedCloset)
        .expect("3F Secret Room must contain TaintedCloset");
    assert!(!tower.meta.has_tainted(tower.config.character));
    tower.player.x = closet.x;
    tower.player.y = closet.y;
    tower.update_world_props(FIXED_DT);
    assert!(tower.meta.has_tainted(tower.config.character));
}

#[test]
fn expanded_sixteen_middlewares_and_shield_proxy_work() {
    use crate::data::MiddlewareId;
    assert_eq!(MiddlewareId::COUNT, 19);
    let mut sim = Sim::new(cfg(WeaponId::Missile));
    // Slot 0 = Missile, install 4 new middlewares and verify their compiled AST flags & multipliers.
    assert!(sim.grant_middleware(MiddlewareId::HomingRouter, 3));
    assert!(sim.grant_weapon(WeaponId::ShortArrow, 1));
    assert!(sim.compiled_ring[2].flags.contains(AstFlags::HOMING));
    assert!(sim.compiled_ring[2].life_mult > Fixed::ONE);

    let mut sim2 = Sim::new(cfg(WeaponId::Missile));
    assert!(sim2.grant_middleware(MiddlewareId::FlameBarrel, 2));
    assert!(sim2.grant_weapon(WeaponId::ShortArrow, 1));
    assert!(sim2.compiled_ring[2].flags.contains(AstFlags::OIL_IGNITE));
    assert!(sim2.compiled_ring[2].dmg_mult > Fixed::ONE);

    let mut sim3 = Sim::new(cfg(WeaponId::Missile));
    assert!(sim3.grant_middleware(MiddlewareId::CritCompiler, 3));
    assert!(sim3.grant_weapon(WeaponId::ShortArrow, 1));
    assert!(
        sim3.compiled_ring[0]
            .flags
            .contains(AstFlags::CRIT_OVERCLOCK)
    );
    assert!(
        sim3.compiled_ring[2]
            .flags
            .contains(AstFlags::CRIT_OVERCLOCK)
    );
    assert!(sim3.compiled_ring[0].cd_mult < Fixed::ONE);

    let mut sim4 = Sim::new(cfg(WeaponId::Missile));
    assert!(sim4.grant_middleware(MiddlewareId::ShieldProxy, 3));
    assert!(sim4.grant_weapon(WeaponId::ShortArrow, 1));
    assert!(
        sim4.compiled_ring[0]
            .flags
            .contains(AstFlags::SHIELD_REFLECT)
    );
    assert!(sim4.compiled_ring[0].dmg_mult > Fixed::ONE);
    sim4.player.shield = Fixed::ZERO;
    sim4.on_player_crit(0, sim4.player.x, sim4.player.y, Fixed::from_int(20));
    assert!(
        sim4.player.shield >= Fixed::from_int(2),
        "ShieldProxy crit must restore blue shield"
    );
}

#[test]
fn meme_items_synergize_with_six_ring_and_unsafe_cast_fuses_weapons() {
    use crate::data::ItemId;
    let mut sim = Sim::new(cfg(WeaponId::CopyPaste));
    sim.grant_item(ItemId::StackOverflow, 2);
    sim.grant_item(ItemId::Breakpoint, 2);
    sim.grant_item(ItemId::Overclock, 2);
    sim.grant_item(ItemId::UndoCtrlZ, 2);
    sim.compile_ring();
    let spec = sim.compiled_ring[0];
    assert!(spec.flags.contains(AstFlags::RECURSE_SPLIT));
    assert!(spec.recurse_depth >= 1);
    assert!(spec.flags.contains(AstFlags::HOMING));
    assert!(spec.flags.contains(AstFlags::CRIT_OVERCLOCK));
    assert!(spec.cd_mult < Fixed::ONE);
    assert!(spec.extra_pellets >= 1);

    // Unsafe Cast fuses two different T1 weapons into a T2 weapon and adds +20% Tech Debt.
    let mut shop_sim = Sim::new(cfg(WeaponId::Missile));
    assert!(shop_sim.grant_weapon(WeaponId::ShortArrow, 1));
    shop_sim.phase = Phase::Shop;
    let debt_before = shop_sim.debt.pct;
    assert!(shop_sim.unsafe_cast_weapons(0, 1));
    assert_eq!(shop_sim.weapons.len(), 1);
    assert_eq!(shop_sim.weapons[0].tier, 2);
    assert_eq!(shop_sim.debt.pct, debt_before + 20);
}

#[test]
fn cam_shift_slow_slows_enemy_bullets_and_decays() {
    let mut normal = Sim::new(cfg(WeaponId::Missile));
    let mut shifted = Sim::new(cfg(WeaponId::Missile));
    let start_x = Fixed::from_int(300);
    let start_y = Fixed::from_int(300);
    normal.spawn_enemy_shot(
        start_x,
        start_y,
        Fixed::ZERO,
        Fixed::from_int(200),
        Fixed::from_int(5),
        ProjStyle::Bullet,
    );
    shifted.spawn_enemy_shot(
        start_x,
        start_y,
        Fixed::ZERO,
        Fixed::from_int(200),
        Fixed::from_int(5),
        ProjStyle::Bullet,
    );
    shifted.cam_shift_slow = Fixed::from_ratio(35, 100);

    let idle = MoveInput {
        x: Fixed::ZERO,
        y: Fixed::ZERO,
    };
    let dt = Fixed::from_ratio(1, 60);
    for _ in 0..10 {
        normal.step(dt, idle);
        shifted.step(dt, idle);
    }
    let dx_normal = normal.projectiles[0].x - start_x;
    let dx_shifted = shifted.projectiles[0].x - start_x;
    assert!(
        dx_shifted < dx_normal * Fixed::from_ratio(6, 10),
        "enemy bullet must travel substantially slower during cam_shift_slow (normal={dx_normal:?}, shifted={dx_shifted:?})"
    );
    assert!(shifted.cam_shift_slow > Fixed::ZERO);

    for _ in 0..30 {
        shifted.step(dt, idle);
    }
    assert_eq!(
        shifted.cam_shift_slow,
        Fixed::ZERO,
        "cam_shift_slow must decay cleanly to zero"
    );
}

#[test]
fn clean_architecture_flawless_boss_grants_angel_pantry_reward() {
    use super::tower::{RoomKind, RunMode};

    // 1. Tower mode: Blue-Shield-only hit must NOT break Clean Architecture!
    let mut sim = Sim::new_with_mode(cfg(WeaponId::Missile), RunMode::Tower);
    sim.debt.pct = 24;
    sim.player.shield = Fixed::from_int(15);
    sim.player.invuln = Fixed::ZERO;
    sim.hurt_player(Fixed::from_int(5), sim.player.x, sim.player.y);
    assert_eq!(
        sim.player.real_hp_lost_wave,
        Fixed::ZERO,
        "Blue Shield hit must not spoil Clean Architecture"
    );
    // Enter BossHall, trigger & clear the floor boss.
    let boss_room = sim
        .tower
        .rooms
        .iter()
        .position(|r| r.active && r.kind == RoomKind::BossHall)
        .unwrap();
    let (bx, by) = sim.tower.rooms[boss_room].center_world();
    sim.player.x = bx;
    sim.player.y = by;
    let idle = MoveInput {
        x: Fixed::ZERO,
        y: Fixed::ZERO,
    };
    sim.step(FIXED_DT, idle);
    assert!(sim.enemies.iter().any(|e| e.alive && e.kind.def().boss));
    let _ = sim.drain_events();
    sim.player.shield = Fixed::ZERO;
    // Kill boss cleanly.
    for e in &mut sim.enemies {
        e.hp = Fixed::ZERO;
        e.alive = false;
    }
    sim.enemies.clear();
    sim.step(FIXED_DT, idle);
    let events: Vec<_> = sim.drain_events().collect();
    assert!(
        events.iter().any(|ev| matches!(
            ev,
            SimEvent::CleanArchitectureReward {
                reward_item: None,
                ..
            }
        )),
        "Tower flawless Boss clear must emit CleanArchitectureReward"
    );
    assert!(sim.debt.clean_reward_claimed);
    assert!(
        sim.player.shield >= Fixed::from_int(20),
        "Angel Pantry must refill +20 Blue Shield"
    );
    let angel_count = sim
        .world_props
        .pedestals
        .iter()
        .filter(|p| p.active && p.is_angel && p.price == 0)
        .count();
    assert_eq!(
        angel_count, 3,
        "Angel Pantry must spawn 3 free T4 pedestals"
    );

    // 2. Taking real red HP damage on 1F must reset cleanly on entering 2F.
    sim.player.shield = Fixed::ZERO;
    sim.player.invuln = Fixed::ZERO;
    sim.hurt_player(Fixed::from_int(3), sim.player.x, sim.player.y);
    assert!(sim.player.real_hp_lost_wave > Fixed::ZERO);
    sim.enter_tower_floor(2, 0);
    assert_eq!(sim.player.real_hp_lost_wave, Fixed::ZERO);
    assert!(!sim.debt.clean_reward_claimed);

    // 3. Classic mode: flawless Boss kill directly grants a T4 RuleBreaker + 20 Shield.
    let mut classic = Sim::new(cfg(WeaponId::Missile));
    classic.debt.pct = 15;
    classic.player.shield = Fixed::ZERO;
    let items_before = classic.items.len();
    let uid = classic.spawn_enemy(
        EnemyId::TheDeadline,
        Fixed::from_int(700),
        Fixed::from_int(500),
        false,
    );
    let idx = classic.enemies.iter().position(|e| e.uid == uid).unwrap();
    classic.enemies[idx].hp = Fixed::from_int(1);
    let _ = classic.drain_events();
    classic.apply_direct_damage(idx, Fixed::from_int(50), false, None);
    classic.step(FIXED_DT, idle);
    let classic_events: Vec<_> = classic.drain_events().collect();
    assert!(
        classic_events.iter().any(|ev| matches!(
            ev,
            SimEvent::CleanArchitectureReward {
                reward_item: Some(_),
                ..
            }
        )),
        "Classic flawless Boss kill must emit CleanArchitectureReward with item"
    );
    assert_eq!(classic.items.len(), items_before + 1);
    assert!(classic.player.shield >= Fixed::from_int(20));
}

#[test]
fn debt_collector_locks_ring_slot_and_bill_drone_unlocks_it() {
    use super::boss_ai::{BossNode, BossNodeKind};

    let mut sim = Sim::new(cfg(WeaponId::Missile));
    assert!(sim.grant_weapon(WeaponId::ShortArrow, 1));
    // Spawn Debt Collector nearby so weapons are in range.
    let uid = sim.spawn_debt_collector();
    let bi = sim.enemies.iter().position(|e| e.uid == uid).unwrap();
    sim.enemies[bi].x = sim.player.x + Fixed::from_int(140);
    sim.enemies[bi].y = sim.player.y;
    // Lock slot 0 for 3 seconds; slot 1 remains unlocked.
    sim.boss_arena.locked_ring_slot = Some(0);
    sim.boss_arena.locked_slot_timer = Fixed::from_int(3);
    sim.weapons[0].cooldown = Fixed::ZERO;
    sim.weapons[1].cooldown = Fixed::ZERO;
    let _ = sim.drain_events();
    let idle = MoveInput {
        x: Fixed::ZERO,
        y: Fixed::ZERO,
    };
    sim.step(FIXED_DT, idle);
    let events: Vec<_> = sim.drain_events().collect();
    assert!(
        !events
            .iter()
            .any(|ev| matches!(ev, SimEvent::ShotFired { slot: 0, .. })),
        "locked ring slot 0 must not fire while Debt-Locked"
    );
    assert!(
        events
            .iter()
            .any(|ev| matches!(ev, SimEvent::ShotFired { slot: 1, .. })),
        "unlocked ring slot 1 must continue firing normally"
    );
    // Spawning & destroying a BillDrone unlocks the chained slot and adds +35 posture!
    let dx = sim.player.x + Fixed::from_int(90);
    let dy = sim.player.y;
    sim.boss_arena.nodes[0] = BossNode {
        active: true,
        kind: BossNodeKind::BillDrone,
        x: dx,
        y: dy,
        radius: Fixed::from_int(20),
        hp: Fixed::from_int(10),
        max_hp: Fixed::from_int(10),
        timer: Fixed::from_int(8),
        aux: Fixed::ZERO,
    };
    let posture_before = sim.enemies[bi].posture;
    assert!(sim.hit_boss_node(dx, dy, Fixed::from_int(25), Fixed::from_int(20)));
    assert_eq!(
        sim.boss_arena.locked_ring_slot, None,
        "destroying BillDrone must immediately unlock locked_ring_slot"
    );
    assert!(
        sim.enemies[bi].posture >= posture_before + Fixed::from_int(35),
        "destroying BillDrone must inject +35 posture"
    );
}

#[test]
fn hidden_floor_b2_rift_and_legacy_monolith_shards_fight() {
    use super::boss_ai::{BossNodeKind, BossRole};
    use super::tower::{RoomKind, RunMode};

    let mut sim = Sim::new_with_mode(cfg(WeaponId::Missile), RunMode::Tower);
    sim.enter_tower_floor(4, 0);
    sim.debt.pct = 12; // Clean Architecture qualifies for B2 Core Prod Database!
    let boss_room = sim
        .tower
        .rooms
        .iter()
        .position(|r| r.active && r.kind == RoomKind::BossHall)
        .unwrap();
    let (bx, by) = sim.tower.rooms[boss_room].center_world();
    sim.player.x = bx;
    sim.player.y = by;
    let idle = MoveInput {
        x: Fixed::ZERO,
        y: Fixed::ZERO,
    };
    sim.step(FIXED_DT, idle);
    // Defeat 4F Boss cleanly to open the 4F Glitch Rift.
    sim.enemies.clear();
    sim.step(FIXED_DT, idle);
    assert!(sim.tower.glitch_rift_ready);
    assert!(
        sim.tower.can_enter_prod_b2,
        "4F Boss clear with debt < 30% must unlock B2 Core Prod Database"
    );

    // Enter B2 Core Prod Database (floor 7) via the Glitch Rift.
    assert!(sim.enter_prod_b2_floor());
    assert_eq!(sim.tower.floor, 7);

    // Walk into B2 BossHall -> spawns LegacyMonolith + 3 linked DB Shards!
    let b2_boss_room = sim
        .tower
        .rooms
        .iter()
        .position(|r| r.active && r.kind == RoomKind::BossHall)
        .unwrap();
    let (mx, my) = sim.tower.rooms[b2_boss_room].center_world();
    sim.player.x = mx;
    sim.player.y = my;
    sim.step(FIXED_DT, idle);
    let bi = sim
        .enemies
        .iter()
        .position(|e| e.alive && e.boss_role == BossRole::LegacyMonolith)
        .expect("B2 BossHall must spawn BossRole::LegacyMonolith");
    let shard_count = sim
        .boss_arena
        .nodes
        .iter()
        .filter(|n| n.active && n.kind == BossNodeKind::DbShard)
        .count();
    assert_eq!(shard_count, 3, "LegacyMonolith must deploy 3 DB Shards");

    // While DB Shards are active, Legacy Schema Armor reduces direct damage by 35%.
    let dmg_armored =
        sim.apply_boss_damage_rules(bi, Fixed::from_int(100), super::boss_ai::BossHit::Direct);
    assert_eq!(
        dmg_armored,
        Fixed::from_int(65),
        "active DB Shards must enforce 35% Monolithic Schema Armor"
    );

    // Smash all 3 DB Shards -> chunks HP and triggers 4.0s BSOD Stagger!
    let shard_positions: Vec<(Fixed, Fixed)> = sim
        .boss_arena
        .nodes
        .iter()
        .filter(|n| n.active && n.kind == BossNodeKind::DbShard)
        .map(|n| (n.x, n.y))
        .collect();
    let hp_before_shards = sim.enemies[bi].hp;
    for (sx, sy) in shard_positions {
        assert!(sim.hit_boss_node(sx, sy, Fixed::from_int(30), Fixed::from_int(300)));
    }
    assert!(
        sim.enemies[bi].hp < hp_before_shards,
        "shattering DB Shards must chunk LegacyMonolith HP"
    );
    assert!(
        sim.enemies[bi].stagger_timer >= Fixed::from_ratio(7, 2),
        "shattering all 3 DB Shards must trigger 4s BSOD Stagger"
    );

    // Finish LegacyMonolith -> records prod_b2_defeated & unlocks Elevator!
    let mat_before = sim.player.materials;
    sim.enemies[bi].hp = Fixed::from_int(1);
    sim.apply_direct_damage(bi, Fixed::from_int(100), false, None);
    sim.step(FIXED_DT, idle);
    sim.step(FIXED_DT, idle);
    assert!(sim.tower.prod_b2_defeated);
    assert!(sim.tower.elevator_ready);
    assert!(sim.player.materials >= mat_before + 150);
}

#[test]
fn void_projector_absorbs_pedestal_artifacts_and_chains_activation() {
    use super::shop::OfferKind;
    use super::tower::RunMode;
    use crate::data::ActiveArtifactId;

    let mut sim = Sim::new_with_mode(cfg(WeaponId::Missile), RunMode::Tower);
    sim.equip_active_artifact(ActiveArtifactId::VoidProjector);
    let (px, py) = (sim.player.x, sim.player.y);
    let room = sim.tower.current_room;
    // Clear default paid atrium pedestals and drop 1 free gear pedestal + 1 ActiveArtifact pedestal!
    for p in &mut sim.world_props.pedestals {
        p.active = false;
    }
    assert!(sim.spawn_pedestal(
        OfferKind::Item(ItemId::LifeStone, 1),
        px + Fixed::from_int(60),
        py,
        0,
        room,
        false,
        false,
    ));
    assert!(sim.spawn_pedestal(
        OfferKind::ActiveArtifact(ActiveArtifactId::RollbackShield),
        px - Fixed::from_int(60),
        py,
        0,
        room,
        false,
        false,
    ));
    let atk_before = sim.stat(Stat::AttackSpeed);
    let shield_max_before = sim.player.max_shield;
    assert!(sim.trigger_active_artifact());
    assert!(
        sim.stat(Stat::AttackSpeed) >= atk_before + 6,
        "consuming a free 3D pedestal must grant +6% permanent AttackSpeed"
    );
    assert!(
        sim.player.max_shield >= shield_max_before + Fixed::from_int(6),
        "consuming a free 3D pedestal must grant +6 permanent Max Shield"
    );
    assert!(
        (sim.active.void_absorbed_mask & (1u8 << (ActiveArtifactId::RollbackShield as u8))) != 0,
        "VoidProjector must permanently absorb ActiveArtifact pedestal"
    );
    assert!(
        sim.active.rollback_shield_timer > Fixed::ZERO,
        "VoidProjector must immediately chain-fire absorbed RollbackShield"
    );
    assert!(
        sim.world_props.pedestals.iter().all(|p| !p.active),
        "both consumed pedestals must disappear"
    );
    // Re-charging & firing VoidProjector in an empty room STILL triggers absorbed RollbackShield!
    sim.active.rollback_shield_timer = Fixed::ZERO;
    sim.active.charge = sim.active.max_charge;
    assert!(sim.trigger_active_artifact());
    assert!(
        sim.active.rollback_shield_timer > Fixed::ZERO,
        "subsequent VoidProjector activations must keep firing absorbed Active Artifacts"
    );
}

#[test]
fn shop_robbery_and_hidden_floor_endings_work() {
    use super::EndingId;
    use super::props::PropKind;
    use super::tower::RunMode;

    // 1. Passive AoE / explosions / rapid multi-frame hits NEVER accidentally rob the Shopkeeper!
    let mut sim = Sim::new_with_mode(cfg(WeaponId::Missile), RunMode::Tower);
    let sk = sim
        .world_props
        .props
        .iter()
        .copied()
        .find(|p| p.active && p.kind == PropKind::Shopkeeper)
        .expect("Atrium Shopkeeper must exist");
    let _ = sim.drain_events();
    let debt_before = sim.debt.pct;
    // Indirect AoE (`allow_shopkeeper = false`) & `explode()` must never touch the Shopkeeper.
    sim.explode(sk.x, sk.y, Fixed::from_int(120), Fixed::from_int(50), None);
    // The blast may now hit nearby waiting-room furniture. Check the
    // counter itself and its full hit state after both indirect hits.
    sim.hit_world_prop_opts(
        sk.x,
        sk.y,
        Fixed::from_int(400),
        Fixed::from_int(80),
        true,
        false,
    );
    assert!(sim.world_props.props.contains(&sk));
    assert!(!sim.hit_world_prop_opts(
        sk.x,
        sk.y,
        Fixed::from_int(30),
        Fixed::from_int(80),
        true,
        false
    ));
    assert!(!sim.world_props.shop_robbed);
    // Single-frame rapid hits (e.g. a piercing projectile crossing 3 frames) are throttled by 0.45s i-frames!
    assert!(sim.hit_world_prop(sk.x, sk.y, Fixed::from_int(30), Fixed::from_int(10), false));
    assert!(!sim.hit_world_prop(sk.x, sk.y, Fixed::from_int(30), Fixed::from_int(10), false));
    assert!(!sim.hit_world_prop(sk.x, sk.y, Fixed::from_int(30), Fixed::from_int(10), false));
    assert!(
        !sim.world_props.shop_robbed,
        "rapid consecutive hits inside 0.45s i-frame must not insta-rob the shop"
    );
    // 2 more deliberate spaced hits (>= 0.45s apart) complete the robbery on this floor!
    for _ in 0..2 {
        sim.update_world_props(Fixed::from_ratio(1, 2));
        assert!(sim.hit_world_prop(sk.x, sk.y, Fixed::from_int(30), Fixed::from_int(10), false));
    }
    assert!(sim.world_props.shop_robbed);
    assert_eq!(sim.debt.pct, debt_before + 20);
    assert!(
        sim.enemies.iter().any(|e| e.alive && e.elite),
        "Shop robbery must spawn an elite Legal enforcer"
    );
    assert!(
        sim.world_props
            .pedestals
            .iter()
            .filter(|p| p.active && !p.is_vault)
            .all(|p| p.price == 0),
        "All non-vault pedestals must turn free on robbery"
    );
    // Robbed workbench on current floor closes shop & reports `near_robbed_shop_workbench()`.
    sim.player.x = sk.x;
    sim.player.y = sk.y;
    assert!(!sim.near_shop_workbench());
    assert!(sim.near_robbed_shop_workbench());
    assert!(!sim.open_tower_workbench());
    let events: Vec<_> = sim.drain_events().collect();
    assert!(
        events
            .iter()
            .any(|e| matches!(e, SimEvent::ShopRobbed { .. })),
        "Shop robbery must emit SimEvent::ShopRobbed"
    );
    // Advancing to the next floor resets `shop_robbed` so the next floor's shop opens normally!
    sim.enter_tower_floor(2, 0);
    assert!(
        !sim.world_props.shop_robbed,
        "new Tower floor must reset shop_robbed so the workbench reopens"
    );
    let sk2 = sim
        .world_props
        .props
        .iter()
        .copied()
        .find(|p| p.active && p.kind == PropKind::Shopkeeper)
        .expect("Floor 2 Shopkeeper must exist");
    sim.player.x = sk2.x;
    sim.player.y = sk2.y;
    assert!(sim.near_shop_workbench());
    assert!(sim.open_tower_workbench());
    assert_eq!(sim.phase, Phase::Shop);
    sim.phase = Phase::Arena;

    // 2. Hidden floor victories route to their thematic endings:
    // B2 Prod Database -> DropDbEscape; 5F Nasdaq -> HostileTakeover.
    sim.phase = Phase::Victory;
    sim.tower.nasdaq_5f_defeated = true;
    sim.tower.prod_b2_defeated = false;
    assert_eq!(sim.evaluate_ending(), EndingId::HostileTakeover);
    sim.tower.prod_b2_defeated = true;
    assert_eq!(sim.evaluate_ending(), EndingId::DropDbEscape);
}

#[test]
fn tainted_blueprint_pm_dismantles_pedestals_and_forges_t4_gear() {
    use super::shop::OfferKind;
    use super::tainted::TaintedKind;
    use super::tower::RunMode;

    let mut sim = Sim::new_with_options(
        RunConfig {
            character: CharacterId::Tank,
            weapon: WeaponId::Missile,
            danger: 0,
            seed: 42,
        },
        RunMode::Tower,
        true,
    );
    assert_eq!(sim.tainted_kind(), Some(TaintedKind::BlueprintPm));
    assert_eq!(
        sim.blueprint_frags, 2,
        "BlueprintPm starts with 2 Blueprint fragments"
    );
    let (px, py) = (sim.player.x, sim.player.y);
    for p in &mut sim.world_props.pedestals {
        p.active = false;
    }
    // Dismantling one T2+ pedestal yields +2 fragments -> hits 4 -> auto-forges a T4 Middleware/Relic + 12 Shield!
    sim.player.shield = Fixed::ZERO;
    let mat_before = sim.player.materials;
    assert!(sim.spawn_pedestal(
        OfferKind::Item(ItemId::Overclock, 2),
        px,
        py,
        0,
        sim.tower.current_room,
        false,
        false,
    ));
    assert!(sim.interact_nearest_pedestal(false));
    assert_eq!(sim.blueprint_frags, 0, "4 fragments must consume and forge");
    assert_eq!(sim.player.materials, mat_before + 25);
    assert!(
        sim.player.shield >= Fixed::from_int(12),
        "forging T4 gear must refill +12 Blue Shield"
    );
    let has_t4 = sim
        .middlewares
        .iter()
        .any(|m| m.is_some_and(|mw| mw.tier == 4))
        || sim.items.iter().any(|it| it.tier == 4);
    assert!(
        has_t4,
        "BlueprintPm forge must grant a guaranteed Tier-4 Middleware or RuleBreaker"
    );
}

#[test]
fn tech_debt_tiers_world_mutations_black_market_rift_and_high_debt_flawless() {
    use super::shop::OfferKind;
    use super::tower::{RoomKind, RunMode};

    let idle = MoveInput {
        x: Fixed::ZERO,
        y: Fixed::ZERO,
    };

    // 1. Debt >= 30% accelerates normal enemies by +10%.
    let mut sim_low = Sim::new(cfg(WeaponId::Missile));
    sim_low.weapons.clear();
    let mut sim_warn = Sim::new(cfg(WeaponId::Missile));
    sim_warn.weapons.clear();
    sim_warn.debt.pct = 45;
    let u0 = sim_low.spawn_enemy(
        EnemyId::Chaser,
        Fixed::from_int(200),
        Fixed::from_int(500),
        false,
    );
    let u1 = sim_warn.spawn_enemy(
        EnemyId::Chaser,
        Fixed::from_int(200),
        Fixed::from_int(500),
        false,
    );
    for e in &mut sim_low.enemies {
        if e.uid == u0 {
            e.state = super::AiState::Chase;
        }
    }
    for e in &mut sim_warn.enemies {
        if e.uid == u1 {
            e.state = super::AiState::Chase;
        }
    }
    sim_low.step(FIXED_DT, idle);
    sim_warn.step(FIXED_DT, idle);
    assert!(
        sim_warn.enemies[0].vx.abs() > sim_low.enemies[0].vx.abs(),
        "Tech Debt >= 30% must accelerate normal enemies by +10%"
    );

    // 2. Tower Debt >= 70%: clearing 1st combat room spawns a Black-Market Glitch Rift
    //    (opening drops 2 T3/T4 Middleware pedestals), and clearing 2nd spawns Code Auditor!
    let mut tower = Sim::new_with_mode(cfg(WeaponId::Missile), RunMode::Tower);
    tower.debt.pct = 75;
    let combat_rooms: Vec<usize> = (0..usize::from(tower.tower.room_count))
        .filter(|&i| {
            matches!(
                tower.tower.rooms[i].kind,
                RoomKind::CombatPantry | RoomKind::CombatCubicles | RoomKind::CombatMeeting
            )
        })
        .collect();
    assert!(combat_rooms.len() >= 2);
    // Enter & clear room #1 -> spawns Bug elite + Black-Market Rift.
    let (r1x, r1y) = tower.tower.rooms[combat_rooms[0]].center_world();
    tower.player.x = r1x;
    tower.player.y = r1y;
    tower.step(FIXED_DT, idle);
    assert!(
        tower.enemies.iter().any(|e| e.alive && e.elite),
        "Tech Debt >= 30% must spawn a high-bounty Bug elite in combat rooms"
    );
    // Drain both waves of room #1.
    tower.tower.rooms[combat_rooms[0]].combat_waves_left = 0;
    tower.enemies.clear();
    tower.step(FIXED_DT, idle);
    assert!(
        tower.tower.black_market_rift_ready,
        "Tech Debt >= 70% must tear open a Black-Market Glitch Rift on clearing a combat room"
    );
    tower.player.x = tower.tower.black_market_rift_x;
    tower.player.y = tower.tower.black_market_rift_y;
    assert!(tower.near_black_market_rift());
    assert!(tower.open_black_market_rift());
    let mw_pedestals = tower
        .world_props
        .pedestals
        .iter()
        .filter(|p| p.active && matches!(p.kind, OfferKind::Middleware(_, t) if t >= 3))
        .count();
    assert!(
        mw_pedestals >= 2,
        "Opening Black-Market Rift must drop 2 guaranteed T3/T4 Middleware pedestals"
    );

    // Enter & clear room #2 -> arms Code Auditor WITHOUT ambushing on room-clear / LevelUp!
    assert!(combat_rooms.len() >= 3);
    let (r2x, r2y) = tower.tower.rooms[combat_rooms[1]].center_world();
    tower.player.x = r2x;
    tower.player.y = r2y;
    tower.step(FIXED_DT, idle);
    tower.tower.rooms[combat_rooms[1]].combat_waves_left = 0;
    tower.enemies.clear();
    tower.step(FIXED_DT, idle);
    assert!(
        tower.enemies.is_empty(),
        "Code Auditor must NOT spawn on room-clear / Phase::LevelUp"
    );
    assert!(
        tower.pending_code_auditor,
        "Clearing every 2nd room at Debt >= 70% must arm deferred Code Auditor"
    );

    // Entering the next uncleared combat room (#3) deploys the Code Auditor cleanly with the room wave!
    let (r3x, r3y) = tower.tower.rooms[combat_rooms[2]].center_world();
    tower.player.x = r3x;
    tower.player.y = r3y;
    tower.step(FIXED_DT, idle);
    assert!(!tower.pending_code_auditor);
    assert!(
        tower
            .enemies
            .iter()
            .any(|e| e.alive && e.elite && e.kind == EnemyId::Wraith),
        "Deferred Code Auditor must deploy on entering the next uncleared combat room"
    );
    // Clear room #3 cleanly before BossHall step below.
    tower.tower.rooms[combat_rooms[2]].combat_waves_left = 0;
    tower.enemies.clear();
    tower.step(FIXED_DT, idle);

    // 3. Flawless Boss clear at Debt >= 30%: free -25% Tech Debt refactor + T3 Middleware pedestal!
    tower.enemies.clear();
    tower.player.real_hp_lost_wave = Fixed::ZERO;
    tower.debt.pct = 65;
    tower.debt.clean_reward_claimed = false;
    let boss_room = (0..usize::from(tower.tower.room_count))
        .find(|&i| tower.tower.rooms[i].kind == RoomKind::BossHall)
        .unwrap();
    let (bx, by) = tower.tower.rooms[boss_room].center_world();
    tower.player.x = bx;
    tower.player.y = by;
    tower.step(FIXED_DT, idle);
    tower.enemies.clear();
    let _ = tower.drain_events();
    tower.step(FIXED_DT, idle);
    assert_eq!(
        tower.debt.pct, 40,
        "Flawless floor at Debt >= 30% must cut -25% Debt"
    );
    let evs: Vec<_> = tower.drain_events().collect();
    assert!(
        evs.iter().any(|ev| matches!(
            ev,
            SimEvent::CleanArchitectureReward {
                debt_refactored: 25,
                ..
            }
        )),
        "High-debt flawless Boss clear must emit CleanArchitectureReward with debt_refactored = 25"
    );
}

#[test]
fn debt_collector_drops_audit_stamp_and_scales_repeat_spells() {
    let mut sim = Sim::new(cfg(WeaponId::Missile));
    sim.debt.collectors_defeated = 1;
    let uid = sim.spawn_debt_collector();
    assert_ne!(uid, 0);
    sim.boss_arena.gimmick_timer = Fixed::ZERO;
    sim.hazards.clear();
    let idle = MoveInput {
        x: Fixed::ZERO,
        y: Fixed::ZERO,
    };
    sim.step(FIXED_DT, idle);
    assert_eq!(
        sim.hazards
            .iter()
            .filter(|h| h.kind == super::pickups::HazardKind::BossRing
                && h.sky == Some(SkyKind::AuditStamp))
            .count(),
        2,
        "a repeat collector stamps the player's position and a second location"
    );
}

#[test]
fn tower_dual_mode_hooks_meme_2_0_synergies_and_clearance_box() {
    use super::tower::{RoomKind, RunMode};
    use crate::data::{ItemPool, item_pool};

    let idle = MoveInput {
        x: Fixed::ZERO,
        y: Fixed::ZERO,
    };

    // 1. Tower dual-mode hooks: entering a combat room resets wave_time & dropdb_done;
    //    clearing settles 50% economy; DropDb adds +40 Boss BSOD posture!
    let mut tower = Sim::new_with_mode(cfg(WeaponId::Missile), RunMode::Tower);
    tower.grant_item(ItemId::DropDb, 1);
    tower.grant_item(ItemId::Overtime, 1);
    tower.grant_item(ItemId::CyberRecon, 1);
    tower.player.materials = 100;
    tower.dropdb_done = true;
    tower.undo_used = true;
    tower.wave_time = Fixed::from_int(50);

    let room_idx = (0..usize::from(tower.tower.room_count))
        .find(|&i| tower.tower.rooms[i].kind == RoomKind::CombatPantry)
        .unwrap();
    let (rx, ry) = tower.tower.rooms[room_idx].center_world();
    tower.player.x = rx;
    tower.player.y = ry;
    tower.step(FIXED_DT, idle);
    assert!(
        !tower.dropdb_done,
        "Entering a Tower combat room must reset dropdb_done"
    );
    assert!(
        !tower.undo_used,
        "Entering a Tower combat room must reset undo_used"
    );
    assert!(tower.wave_time < Fixed::ONE);

    // Clear the room -> 50% settlement should bump CyberRecon perm_damage & Overtime income!
    let perm_before = tower.perm_damage;
    tower.tower.rooms[room_idx].combat_waves_left = 0;
    tower.enemies.clear();
    tower.step(FIXED_DT, idle);
    assert!(
        tower.perm_damage > perm_before,
        "Tower room clear must run 50% CyberRecon settlement"
    );

    // 2. DropDb against a live Boss adds +40 BSOD posture.
    let mut sim = Sim::new(cfg(WeaponId::Missile));
    sim.grant_item(ItemId::DropDb, 1);
    let uid = sim.spawn_enemy(
        EnemyId::TheDeadline,
        Fixed::from_int(700),
        Fixed::from_int(500),
        false,
    );
    let bi = sim.enemies.iter().position(|e| e.uid == uid).unwrap();
    sim.enemies[bi].posture = Fixed::ZERO;
    sim.wave_time = Fixed::from_int(11);
    sim.dropdb_done = false;
    sim.step(FIXED_DT, idle);
    let bi = sim.enemies.iter().position(|e| e.uid == uid).unwrap();
    assert!(
        sim.enemies[bi].posture >= Fixed::from_int(40)
            || sim.enemies[bi].stagger_timer > Fixed::ZERO,
        "DropDb must inject +40 BSOD posture on live bosses"
    );

    // 3. BuckPass reduces incoming Debt Collector damage by 30%.
    let mut base = Sim::new(cfg(WeaponId::ShortClub));
    base.debt.collector_active = true;
    base.player.shield = Fixed::ZERO;
    let hp0 = base.player.hp;
    base.hurt_player(Fixed::from_int(20), base.player.x, base.player.y);
    let loss_base = hp0 - base.player.hp;

    let mut buck = Sim::new(cfg(WeaponId::ShortClub));
    buck.grant_item(ItemId::BuckPass, 1);
    buck.debt.collector_active = true;
    buck.player.shield = Fixed::ZERO;
    let hp1 = buck.player.hp;
    buck.hurt_player(Fixed::from_int(20), buck.player.x, buck.player.y);
    let loss_buck = hp1 - buck.player.hp;
    assert!(
        loss_buck < loss_base,
        "BuckPass must mitigate incoming damage by -30% during Debt Collector hunt"
    );

    // 4. 15-coin Clearance Blind Box draws strictly from CatalogMicro!
    let mut shop = Sim::new(cfg(WeaponId::Missile));
    shop.enter_shop();
    shop.player.materials = 50;
    let cost = shop.clearance_box_cost();
    assert_eq!(cost, 15);
    let bought = shop
        .buy_clearance_box()
        .expect("clearance box must succeed");
    assert_eq!(item_pool(bought), ItemPool::CatalogMicro);
    assert_eq!(shop.player.materials, 35);
}

#[test]
fn boss_counterplay_deadline_safe_zone_brood_beams_burnout_tyrant_phantoms_and_404() {
    use super::boss_ai::{BossNode, BossNodeKind, BossRole};
    use super::pickups::{Hazard, HazardKind};

    let idle = MoveInput {
        x: Fixed::ZERO,
        y: Fixed::ZERO,
    };

    // 1. TheDeadline ApprovalZone shields player from Slam/BossRing hazards!
    let mut dl = Sim::new(cfg(WeaponId::Missile));
    dl.player.shield = Fixed::ZERO;
    let hp_before = dl.player.hp;
    dl.boss_arena.nodes[0] = BossNode {
        active: true,
        kind: BossNodeKind::ApprovalZone,
        x: dl.player.x,
        y: dl.player.y,
        radius: Fixed::from_int(74),
        hp: Fixed::ONE,
        max_hp: Fixed::ONE,
        timer: Fixed::from_int(5),
        aux: Fixed::ZERO,
    };
    assert!(dl.player_in_approval_zone());
    dl.add_hazard(Hazard {
        x: dl.player.x,
        y: dl.player.y,
        radius: Fixed::from_int(80),
        delay: Fixed::ZERO,
        total: Fixed::ONE,
        damage: Fixed::from_int(25),
        kind: HazardKind::BossRing,
        sky: None,
        palm: false,
        prop_ambush: false,
    });
    dl.step(FIXED_DT, idle);
    assert_eq!(
        dl.player.hp, hp_before,
        "Standing in green ApprovalZone must grant immunity to BossRing/Slam hazards"
    );

    // 2. Brood purple coupling laser is dormant in P1 ("Egg Matrix") and deals
    //    damage in P2+ ("Coupling Beam") when player stands between Brood and BugEgg!
    let mut br = Sim::new(cfg(WeaponId::ShortClub));
    br.weapons.clear();
    br.player.shield = Fixed::ZERO;
    let buid = br.spawn_enemy(
        EnemyId::Brood,
        Fixed::from_int(600),
        Fixed::from_int(500),
        false,
    );
    assert_ne!(buid, 0);
    br.boss_arena.nodes[0] = BossNode {
        active: true,
        kind: BossNodeKind::BugEgg,
        x: Fixed::from_int(1000),
        y: Fixed::from_int(500),
        radius: Fixed::from_int(20),
        hp: Fixed::from_int(40),
        max_hp: Fixed::from_int(40),
        timer: Fixed::from_int(10),
        aux: Fixed::ZERO,
    };
    br.player.x = Fixed::from_int(800);
    br.player.y = Fixed::from_int(500);
    let br_hp0 = br.player.hp;
    br.step(FIXED_DT, idle);
    assert_eq!(
        br.player.hp, br_hp0,
        "Brood P1 Egg Matrix must NOT fire violet coupling beams yet"
    );
    let bi = br.enemies.iter().position(|e| e.uid == buid).unwrap();
    br.enemies[bi].phase = 1;
    br.step(FIXED_DT, idle);
    assert!(
        br.player.hp < br_hp0,
        "Crossing Brood's P2+ violet coupling laser to a BugEgg must deal damage"
    );

    // 3. TheBurnout high heat slows hero by -15% outside CoolZone!
    let mut cool = Sim::new(cfg(WeaponId::ShortClub));
    let mut hot = Sim::new(cfg(WeaponId::ShortClub));
    hot.boss_arena.heat_pct = Fixed::from_int(80);
    let right = MoveInput {
        x: Fixed::ONE,
        y: Fixed::ZERO,
    };
    cool.step(FIXED_DT, right);
    hot.step(FIXED_DT, right);
    assert!(
        hot.player.vx < cool.player.vx,
        "TheBurnout overheat (>= 60%) must slow player move speed outside CoolZone"
    );

    // 4. Tyrant P3 reads defeated_mask and summons 2 purple BossRole::Phantom illusions!
    let mut ty = Sim::new(cfg(WeaponId::Missile));
    ty.boss_arena.defeated_mask = (1u16 << 1) | (1u16 << 6); // Butcher + Golem
    let tuid = ty.spawn_enemy(
        EnemyId::Tyrant,
        Fixed::from_int(800),
        Fixed::from_int(500),
        false,
    );
    let ti = ty.enemies.iter().position(|e| e.uid == tuid).unwrap();
    ty.on_boss_phase_enter(ti, 2);
    let phantoms: Vec<EnemyId> = ty
        .enemies
        .iter()
        .filter(|e| e.alive && e.boss_role == BossRole::Phantom)
        .map(|e| e.kind)
        .collect();
    assert_eq!(
        phantoms.len(),
        2,
        "Tyrant P3 must summon 2 defeated-boss phantoms"
    );
    assert!(phantoms.contains(&EnemyId::Butcher));
    assert!(phantoms.contains(&EnemyId::Golem));
    // Killing Tyrant disperses its phantoms!
    ty.on_boss_killed(
        EnemyId::Tyrant,
        BossRole::Standard,
        Fixed::from_int(800),
        Fixed::from_int(500),
    );
    ty.step(FIXED_DT, idle);
    assert!(
        !ty.enemies
            .iter()
            .any(|e| e.alive && e.boss_role == BossRole::Phantom),
        "Phantoms must vanish when Tyrant dies"
    );

    // 5. Undefined404 shapeshifts strictly into defeated bosses from defeated_mask!
    let mut u404 = Sim::new(cfg(WeaponId::Missile));
    u404.boss_arena.defeated_mask = 1u16 << 3; // Brood only
    let uid404 = u404.spawn_undefined_404(Fixed::from_int(800), Fixed::from_int(500));
    let i404 = u404.enemies.iter().position(|e| e.uid == uid404).unwrap();
    u404.enemies[i404].hp = u404.enemies[i404].max_hp / 5; // < 25% HP
    u404.boss_arena.gimmick_timer = Fixed::ZERO;
    u404.step(FIXED_DT, idle);
    let i404 = u404.enemies.iter().position(|e| e.uid == uid404).unwrap();
    assert_eq!(
        u404.enemies[i404].kind,
        EnemyId::Brood,
        "Undefined404 must morph into bosses recorded in defeated_mask"
    );
    assert!(
        u404.boss_arena
            .nodes
            .iter()
            .any(|n| n.active && n.kind == BossNodeKind::ApprovalZone),
        "Undefined404 below 25% HP must spawn flashing glitch safe zones"
    );
}

#[test]
fn dimensional_3d_cone_coffee_chain_shredder_and_classic_route_forks() {
    use super::props::{ElementStimulus, PropKind, SurfaceKind};
    use super::route_fork::RouteForkKind;

    let idle = MoveInput {
        x: Fixed::ZERO,
        y: Fixed::ZERO,
    };

    // 1. 3D frontal cone gating: target straight ahead triggers in_3d_focus_cone;
    //    target behind hero does NOT, and frontal Boss hit emits SimEvent::WeakpointHit!
    let mut s3d = Sim::new(cfg(WeaponId::Missile));
    s3d.in_third_person = true;
    s3d.cam_yaw_rad = Fixed::ZERO; // facing +X
    assert!(s3d.in_3d_focus_cone(s3d.player.x + Fixed::from_int(200), s3d.player.y, 18));
    assert!(!s3d.in_3d_focus_cone(s3d.player.x - Fixed::from_int(200), s3d.player.y, 35));
    let buid = s3d.spawn_enemy(
        EnemyId::Golem,
        s3d.player.x + Fixed::from_int(200),
        s3d.player.y,
        false,
    );
    let bi = s3d.enemies.iter().position(|e| e.uid == buid).unwrap();
    let _ = s3d.drain_events();
    s3d.damage_enemy(
        bi,
        Fixed::from_int(40),
        false,
        None,
        Fixed::ZERO,
        Fixed::ZERO,
        Fixed::ZERO,
        0,
        Fixed::ZERO,
        [s3d.player.x, s3d.player.y],
        false,
    );
    let evs: Vec<_> = s3d.drain_events().collect();
    assert!(
        evs.iter()
            .any(|ev| matches!(ev, SimEvent::WeakpointHit { .. })),
        "Frontal 3D shot onto a Boss must emit SimEvent::WeakpointHit"
    );

    // 2. Coffee + Lightning flood-fill chains across adjacent touching Coffee puddles!
    let mut el = Sim::new(cfg(WeaponId::Missile));
    el.spawn_surface(
        SurfaceKind::Coffee,
        Fixed::from_int(400),
        Fixed::from_int(500),
        Fixed::from_int(80),
    );
    el.spawn_surface(
        SurfaceKind::Coffee,
        Fixed::from_int(540),
        Fixed::from_int(500),
        Fixed::from_int(80),
    );
    el.spawn_surface(
        SurfaceKind::Coffee,
        Fixed::from_int(680),
        Fixed::from_int(500),
        Fixed::from_int(80),
    );
    let far_uid = el.spawn_enemy(
        EnemyId::Tank,
        Fixed::from_int(680),
        Fixed::from_int(500),
        false,
    );
    let far_i = el.enemies.iter().position(|e| e.uid == far_uid).unwrap();
    let hp_before = el.enemies[far_i].hp;
    assert!(el.react_surface_at(
        Fixed::from_int(400),
        Fixed::from_int(500),
        ElementStimulus::Lightning,
        Fixed::from_int(20),
    ));
    assert!(
        el.enemies[far_i].hp < hp_before,
        "Lightning on puddle #1 must flood-fill shock across puddles #2 and #3"
    );

    // 3. VendingShredder 20-coin intact interaction rerolls room pedestals!
    let mut sh = Sim::new(cfg(WeaponId::Missile));
    sh.player.materials = 50;
    sh.spawn_prop(
        PropKind::VendingShredder,
        sh.player.x + Fixed::from_int(30),
        sh.player.y,
        0,
    );
    sh.spawn_pedestal(
        super::shop::OfferKind::Item(ItemId::Overclock, 2),
        sh.player.x + Fixed::from_int(90),
        sh.player.y,
        0,
        0,
        false,
        false,
    );
    assert!(sh.near_vending_shredder().is_some());
    assert!(sh.use_vending_shredder());
    assert_eq!(sh.player.materials, 30);

    // 4. Classic Route Fork: PantryIncident 4.0s center capture circle refills Shield + grants item!
    let mut pf = Sim::new(cfg(WeaponId::Missile));
    pf.wave = 4;
    pf.route_fork.choices = [
        RouteForkKind::StandardSprint,
        RouteForkKind::PantryIncident,
        RouteForkKind::DoubleTrouble,
    ];
    pf.route_fork.selected = 1;
    pf.apply_active_route_fork_start();
    pf.player.x = ARENA_W * Fixed::HALF;
    pf.player.y = ARENA_H * Fixed::HALF;
    pf.player.shield = Fixed::ZERO;
    let items_before = pf.items.len();
    for _ in 0..260 {
        pf.player.hp = pf.player.max_hp;
        pf.step(FIXED_DT, idle);
        if pf.route_fork.pantry_done {
            break;
        }
    }
    assert!(
        pf.route_fork.pantry_done,
        "Standing in PantryIncident center for 4s must finish capture"
    );
    assert_eq!(pf.player.shield, pf.player.max_shield);
    assert!(pf.items.len() > items_before);

    // 5. Classic Route Fork: DoubleTrouble spawns 2 bosses without clobbering boss_uid & drops 2 T4 pedestals!
    let mut dt_sim = Sim::new(cfg(WeaponId::Missile));
    dt_sim.wave = 11;
    dt_sim.route_fork.choices = [
        RouteForkKind::StandardSprint,
        RouteForkKind::PantryIncident,
        RouteForkKind::DoubleTrouble,
    ];
    dt_sim.route_fork.selected = 2;
    dt_sim.apply_active_route_fork_start();
    let [u1, u2] = dt_sim.route_fork.double_uids;
    assert_ne!(u1, 0);
    assert_ne!(u2, 0);
    assert_eq!(
        dt_sim.boss_uid,
        Some(u1),
        "Spawning 2nd boss must not clobber 1st boss_uid"
    );
    // Kill 1st boss -> boss_uid must cleanly hand over to surviving 2nd boss!
    for e in &mut dt_sim.enemies {
        if e.uid == u1 {
            e.hp = Fixed::ZERO;
        }
    }
    dt_sim.step(FIXED_DT, idle);
    assert_eq!(
        dt_sim.boss_uid,
        Some(u2),
        "Boss HP bar must hand off to surviving 2nd boss"
    );
    // Kill 2nd boss -> must spawn 2 free T4 RuleBreaker pedestals!
    for e in &mut dt_sim.enemies {
        if e.uid == u2 {
            e.hp = Fixed::ZERO;
        }
    }
    dt_sim.step(FIXED_DT, idle);
    assert!(dt_sim.route_fork.double_done);
    let t4_peds = dt_sim
        .world_props
        .pedestals
        .iter()
        .filter(|p| p.active && p.is_angel && p.price == 0)
        .count();
    assert_eq!(
        t4_peds, 2,
        "DoubleTrouble must spawn 2 free T4 pedestals on clearing both bosses"
    );
}

#[test]
fn tower_all_six_layouts_and_100_seeds_preserve_topology_invariants() {
    use super::tower::{
        RunMode, TOWER_CELLS, TOWER_COLS, TOWER_LAYOUT_COUNT, TOWER_ROWS, TileKind, TowerState,
    };

    fn bfs_reachable(t: &TowerState) -> [bool; TOWER_CELLS] {
        let mut seen = [false; TOWER_CELLS];
        let (sx, sy) = t.rooms[0].center_world();
        let (sc, sr) = TowerState::world_to_tile(sx, sy);
        let start = sr * TOWER_COLS + sc;
        let mut stack = [0usize; TOWER_CELLS];
        let mut top = 0usize;
        if t.tile(sc, sr).walkable() {
            seen[start] = true;
            stack[top] = start;
            top += 1;
        }
        while top > 0 {
            top -= 1;
            let cur = stack[top];
            let c = cur % TOWER_COLS;
            let r = cur / TOWER_COLS;
            for (nc, nr) in [
                (c.wrapping_sub(1), r),
                (c + 1, r),
                (c, r.wrapping_sub(1)),
                (c, r + 1),
            ] {
                if nc >= TOWER_COLS || nr >= TOWER_ROWS {
                    continue;
                }
                let ni = nr * TOWER_COLS + nc;
                if !seen[ni] && t.tile(nc, nr).walkable() {
                    seen[ni] = true;
                    stack[top] = ni;
                    top += 1;
                }
            }
        }
        seen
    }

    // 1. Exhaustively validate every curated layout x horizontal mirror!
    for layout_id in 0..TOWER_LAYOUT_COUNT as u8 {
        for mirror_x in [false, true] {
            let mut t = TowerState::generate_with_layout(1, 0, layout_id, mirror_x);
            assert_eq!(t.room_count, 7);
            // Zero overlapping room rectangles & all within 48x32 bounds.
            for i in 0..7 {
                let a = t.rooms[i];
                assert!(usize::from(a.x0 + a.w) <= TOWER_COLS);
                assert!(usize::from(a.y0 + a.h) <= TOWER_ROWS);
                for (j, &b) in t.rooms.iter().enumerate().take(7).skip(i + 1) {
                    let overlap_x = a.x0 < b.x0 + b.w && b.x0 < a.x0 + a.w;
                    let overlap_y = a.y0 < b.y0 + b.h && b.y0 < a.y0 + a.h;
                    assert!(
                        !(overlap_x && overlap_y),
                        "layout {layout_id} mirror={mirror_x}: rooms {i} and {j} overlap"
                    );
                }
            }
            let seen_base = bfs_reachable(&t);
            // Atrium + Pantry + Meeting + Cubicles + BossHall must all be reachable immediately.
            for ri in [0usize, 2, 3, 5, 6] {
                let (cx, cy) = t.rooms[ri].center_world();
                let (c, r) = TowerState::world_to_tile(cx, cy);
                assert!(
                    seen_base[r * TOWER_COLS + c],
                    "layout {layout_id} mirror={mirror_x}: room {ri} unreachable from Atrium"
                );
            }
            // Vault & Secret start sealed.
            for ri in [1usize, 4] {
                let (cx, cy) = t.rooms[ri].center_world();
                let (c, r) = TowerState::world_to_tile(cx, cy);
                assert!(
                    !seen_base[r * TOWER_COLS + c],
                    "layout {layout_id} mirror={mirror_x}: room {ri} must start sealed"
                );
            }
            // Opening DoorVault makes Vault reachable; breaching WallCracked makes Secret reachable.
            let mut vault_doors = 0;
            let mut cracked_tiles = 0;
            for r in 0..TOWER_ROWS {
                for c in 0..TOWER_COLS {
                    match t.tile(c, r) {
                        TileKind::DoorVault => {
                            vault_doors += 1;
                            t.set_tile(c, r, TileKind::DoorOpen);
                        }
                        TileKind::WallCracked => {
                            cracked_tiles += 1;
                            t.set_tile(c, r, TileKind::DoorOpen);
                        }
                        _ => {}
                    }
                }
            }
            assert!(
                vault_doors >= 4,
                "layout {layout_id}: missing 2x2 DoorVault"
            );
            assert!(
                cracked_tiles >= 4,
                "layout {layout_id}: missing WallCracked"
            );
            let seen_all = bfs_reachable(&t);
            for ri in [1usize, 4] {
                let (cx, cy) = t.rooms[ri].center_world();
                let (c, r) = TowerState::world_to_tile(cx, cy);
                assert!(
                    seen_all[r * TOWER_COLS + c],
                    "layout {layout_id} mirror={mirror_x}: room {ri} unreachable after unlock"
                );
            }
        }
    }

    // 2. Sweep 100 seeds through real Sim::enter_tower_floor (checking props & consecutive variety).
    let mut seen_layouts = 0u8;
    for seed in 1u64..=100 {
        let mut run_cfg = cfg(WeaponId::Missile);
        run_cfg.seed = seed;
        let mut sim = Sim::new_with_mode(run_cfg, RunMode::Tower);
        let l1 = sim.tower.layout_id;
        seen_layouts |= 1u8 << l1;
        // All spawned props and pedestals must land on walkable interior tiles.
        for p in sim.world_props.props.iter().filter(|p| p.active) {
            let (c, r) = TowerState::world_to_tile(p.x, p.y);
            assert!(
                sim.tower.tile(c, r).walkable(),
                "seed={seed} layout={l1}: prop {:?} on non-walkable ({c},{r})",
                p.kind
            );
        }
        for ped in sim.world_props.pedestals.iter().filter(|p| p.active) {
            let (c, r) = TowerState::world_to_tile(ped.x, ped.y);
            assert!(
                sim.tower.tile(c, r).walkable(),
                "seed={seed} layout={l1}: pedestal on non-walkable ({c},{r})"
            );
        }
        sim.enter_tower_floor(2, 0);
        assert_ne!(
            sim.tower.layout_id, l1,
            "consecutive floors must vary architectural layout"
        );
    }
    assert_eq!(
        seen_layouts,
        (1u8 << TOWER_LAYOUT_COUNT) - 1,
        "100 seeds must exercise all 6 Tower floor blueprints"
    );
}

#[test]
fn four_new_tainted_kits_rewrite_core_combat_rules() {
    use super::props::SurfaceKind;
    use super::tainted::TaintedKind;
    use super::tower::RunMode;
    use crate::data::{ActiveArtifactId, CharacterId, MiddlewareId, WeaponId};

    let mk = |ch: CharacterId| -> Sim {
        Sim::new_with_options(
            RunConfig {
                character: ch,
                weapon: WeaponId::Missile,
                danger: 0,
                seed: 909,
            },
            RunMode::Classic,
            true,
        )
    };

    // 1. GhostAssassin (Assassin): starts RollbackShield, -35% Dash CD, Dash leaves Decoy + 4 Shield.
    let mut ghost = mk(CharacterId::Assassin);
    assert_eq!(ghost.tainted_kind(), Some(TaintedKind::GhostAssassin));
    assert_eq!(
        ghost.active.artifact,
        Some(ActiveArtifactId::RollbackShield)
    );
    ghost.player.shield = Fixed::ZERO;
    assert!(ghost.trigger_dash(MoveInput {
        x: Fixed::ONE,
        y: Fixed::ZERO
    }));
    assert!(ghost.active.decoy.active);
    assert!(ghost.player.shield >= Fixed::from_int(4));

    // 2. ZenDuck (RubberDuck): starts T2 EspressoPump + IcedAmericano puddle; standing in puddle heals Shield!
    let mut duck = mk(CharacterId::RubberDuck);
    assert_eq!(duck.tainted_kind(), Some(TaintedKind::ZenDuck));
    assert!(
        duck.middlewares
            .iter()
            .any(|m| matches!(m, Some(inst) if inst.id == MiddlewareId::EspressoPump))
    );
    assert!(
        duck.world_props
            .patches
            .iter()
            .any(|p| p.active && p.kind == SurfaceKind::IcedAmericano)
    );
    duck.player.shield = Fixed::ZERO;
    for _ in 0..32 {
        duck.update_tainted(FIXED_DT);
    }
    assert!(
        duck.player.shield >= Fixed::from_int(2),
        "ZenDuck must regen Blue Shield while standing inside an elemental puddle"
    );

    // 3. OvertimePyro (Burnout): starts T2 FlameBarrel + 10 extra Max Shield; Dash drops BurningOil, shield hit blasts fire!
    let mut pyro = mk(CharacterId::Burnout);
    assert_eq!(pyro.tainted_kind(), Some(TaintedKind::OvertimePyro));
    assert!(
        pyro.middlewares
            .iter()
            .any(|m| matches!(m, Some(inst) if inst.id == MiddlewareId::FlameBarrel))
    );
    assert!(pyro.player.max_shield >= Fixed::from_int(30));
    assert!(pyro.trigger_dash(MoveInput {
        x: Fixed::ONE,
        y: Fixed::ZERO
    }));
    assert!(
        pyro.world_props
            .patches
            .iter()
            .any(|p| p.active && p.kind == SurfaceKind::BurningOil)
    );
    let (px, py) = (pyro.player.x, pyro.player.y);
    pyro.spawn_enemy(EnemyId::Swarm, px + Fixed::from_int(40), py, false);
    pyro.dash.just_window = Fixed::ZERO;
    pyro.dash.timer = Fixed::ZERO;
    pyro.player.invuln = Fixed::ZERO;
    pyro.hurt_player(Fixed::from_int(6), px, py);
    assert!(
        pyro.enemies
            .iter()
            .any(|e| !e.alive || e.burn > Fixed::ZERO),
        "OvertimePyro shield hit must unleash fiery blast & burn nearby foes"
    );

    // 4. GcReaper (GarbageCollector): starts T2 GcBlackHole; 8th kill spawns Black Hole + 10 bonus coins!
    let mut gc = mk(CharacterId::GarbageCollector);
    assert_eq!(gc.tainted_kind(), Some(TaintedKind::GcReaper));
    assert!(
        gc.middlewares
            .iter()
            .any(|m| matches!(m, Some(inst) if inst.id == MiddlewareId::GcBlackHole))
    );
    gc.kills = 7;
    let mats_before = gc.player.materials;
    let (gx, gy) = (gc.player.x + Fixed::from_int(60), gc.player.y);
    gc.spawn_enemy(EnemyId::Swarm, gx, gy, false);
    let idx = gc.enemies.len() - 1;
    gc.apply_direct_damage(idx, Fixed::from_int(9999), false, None);
    gc.step(
        FIXED_DT,
        MoveInput {
            x: Fixed::ZERO,
            y: Fixed::ZERO,
        },
    );
    assert_eq!(gc.kills, 8);
    assert!(
        gc.black_holes.iter().any(|bh| bh.active),
        "GcReaper 8th kill must collapse a GC Singularity Black Hole"
    );
    assert!(
        gc.player.materials >= mats_before + 10,
        "GcReaper 8th kill must compact +10 bonus materials"
    );
}

#[test]
fn late_game_spawn_density_tower_rosters_and_lap_scaling() {
    use super::tower::{RoomKind, RunMode};

    // 1. Classic late waves (W16) spawn meaningfully denser squads than early waves (W3) without overflowing caps.
    let mut late = Sim::new(cfg(WeaponId::Missile));
    late.wave = 16;
    late.wave_len = crate::data::WAVES[15].duration;
    late.wave_time = Fixed::ZERO;
    for _ in 0..600 {
        late.player.hp = late.player.max_hp;
        late.update_spawner(FIXED_DT);
        late.update_hazards(FIXED_DT);
        late.wave_time += FIXED_DT;
    }
    assert!(
        late.enemies.len() >= 35 && late.enemies.len() <= 96,
        "Classic W16 should sustain dense, readable crowds (35..=96), got {}",
        late.enemies.len()
    );

    // 2. Tower 3F combat rooms spawn curated tactical rosters beyond early 5-fodder & scale headcount cleanly.
    let mut t3 = Sim::new_with_mode(cfg(WeaponId::Missile), RunMode::Tower);
    t3.enter_tower_floor(3, 0);
    let ri = t3
        .tower
        .rooms
        .iter()
        .position(|r| r.active && r.kind == RoomKind::CombatPantry)
        .expect("3F pantry room");
    let (cx, cy) = t3.tower.rooms[ri].center_world();
    t3.player.x = cx;
    t3.player.y = cy;
    t3.update_tower(FIXED_DT);
    assert!(
        t3.enemies.len() >= 14,
        "3F room wave should spawn >= 14 enemies, got {}",
        t3.enemies.len()
    );
    assert!(
        t3.enemies.iter().any(|e| matches!(
            e.kind,
            EnemyId::HeavyChaser
                | EnemyId::Charger
                | EnemyId::Splitter
                | EnemyId::Wraith
                | EnemyId::Healer
                | EnemyId::Burrower
                | EnemyId::Turret
        )),
        "3F room must field upgraded tactical enemy roster"
    );

    // 3. Victory Lap scales Tower enemy HP cleanly (+35%/lap).
    let mut lap0 = Sim::new_with_mode(cfg(WeaponId::Missile), RunMode::Tower);
    lap0.enter_tower_floor(1, 0);
    let uid0 = lap0.spawn_enemy(EnemyId::Chaser, lap0.player.x, lap0.player.y, false);
    let hp0 = lap0.enemies.iter().find(|e| e.uid == uid0).unwrap().max_hp;

    let mut lap1 = Sim::new_with_mode(cfg(WeaponId::Missile), RunMode::Tower);
    lap1.enter_tower_floor(1, 1);
    let uid1 = lap1.spawn_enemy(EnemyId::Chaser, lap1.player.x, lap1.player.y, false);
    let hp1 = lap1.enemies.iter().find(|e| e.uid == uid1).unwrap().max_hp;
    assert!(
        hp1 > hp0 * Fixed::from_ratio(13, 10),
        "Lap 1 HP ({hp1:?}) must exceed Lap 0 HP ({hp0:?}) by ~35%"
    );
}

#[test]
fn all_18_tainted_heroes_have_distinct_bespoke_kits() {
    use super::props::SurfaceKind;
    use super::tainted::{TaintedKind, tainted_kind};
    use crate::data::{ActiveArtifactId, CharacterId, HotfixMacroId, MiddlewareId};

    // 1. Every single one of the 18 playable heroes maps to a unique TaintedKind!
    let mut kinds = std::collections::HashSet::new();
    for ch in CharacterId::ALL {
        assert!(
            kinds.insert(tainted_kind(ch)),
            "duplicate TaintedKind for {ch:?}"
        );
    }
    assert_eq!(kinds.len(), CharacterId::COUNT);

    let mk = |ch: CharacterId| {
        let mut c = cfg(WeaponId::ShortClub);
        c.character = ch;
        Sim::new_with_options(c, super::tower::RunMode::Classic, true)
    };

    // 2. IronFirewall (Guardian): +18 Max Shield, RollbackShield, shield hit spawns Cryo + chills!
    let mut fw = mk(CharacterId::Guardian);
    assert_eq!(fw.tainted_kind(), Some(TaintedKind::IronFirewall));
    assert_eq!(fw.active.artifact, Some(ActiveArtifactId::RollbackShield));
    let (fx, fy) = (fw.player.x + Fixed::from_int(50), fw.player.y);
    fw.spawn_enemy(EnemyId::Chaser, fx, fy, false);
    fw.hurt_player(Fixed::from_int(5), fx, fy);
    assert!(
        fw.world_props
            .patches
            .iter()
            .any(|p| p.active && p.kind == SurfaceKind::Cryo)
    );
    assert!(fw.enemies[0].chill > Fixed::ZERO);

    // 3. BloodBanker (Healer): overheal converts 100% into Blue Shield!
    let mut bb = mk(CharacterId::Healer);
    assert_eq!(bb.tainted_kind(), Some(TaintedKind::BloodBanker));
    bb.player.hp = bb.player.max_hp;
    bb.player.shield = Fixed::ZERO;
    bb.heal_player(Fixed::from_int(7));
    assert!(bb.player.shield >= Fixed::from_int(7));

    // 4. BountySniper (Hunter): starts T2 HomingRouter, crit kill pays +3 bonus coins!
    let mut bs = mk(CharacterId::Hunter);
    assert_eq!(bs.tainted_kind(), Some(TaintedKind::BountySniper));
    assert!(
        bs.middlewares
            .iter()
            .any(|m| matches!(m, Some(i) if i.id == MiddlewareId::HomingRouter))
    );
    let m0 = bs.player.materials;
    bs.spawn_enemy(
        EnemyId::Swarm,
        bs.player.x + Fixed::from_int(40),
        bs.player.y,
        false,
    );
    bs.damage_enemy(
        0,
        Fixed::from_int(999),
        true,
        None,
        Fixed::ZERO,
        Fixed::ZERO,
        Fixed::ZERO,
        0,
        Fixed::ZERO,
        [bs.player.x, bs.player.y],
        false,
    );
    assert_eq!(bs.player.materials, m0 + 3);

    // 5. UnpaidClone (Intern): 2x XP & Level Up blasts +8 Shield!
    let mut uc = mk(CharacterId::Intern);
    assert_eq!(uc.tainted_kind(), Some(TaintedKind::UnpaidClone));
    uc.player.shield = Fixed::ZERO;
    let need = uc.player.xp_next;
    uc.gain_xp((need + 1) / 2);
    assert!(uc.player.level >= 2, "2x XP should level up in half raw XP");
    assert!(uc.player.shield >= Fixed::from_int(8));

    // 6. ZenAscetic (OvertimeMonk): standing still regens Blue Shield!
    let mut za = mk(CharacterId::OvertimeMonk);
    assert_eq!(za.tainted_kind(), Some(TaintedKind::ZenAscetic));
    za.player.shield = Fixed::ZERO;
    za.player.vx = Fixed::ZERO;
    za.player.vy = Fixed::ZERO;
    for _ in 0..60 {
        za.update_tainted(FIXED_DT);
    }
    assert!(za.player.shield >= Fixed::ONE);

    // 7. MidnightCrawler (NightOwl): Dash chains lightning onto nearby enemies!
    let mut mc = mk(CharacterId::NightOwl);
    assert_eq!(mc.tainted_kind(), Some(TaintedKind::MidnightCrawler));
    assert_eq!(mc.active.macro_slot, Some(HotfixMacroId::SudoSu));
    mc.spawn_enemy(
        EnemyId::Tank,
        mc.player.x + Fixed::from_int(80),
        mc.player.y,
        false,
    );
    let hp_before = mc.enemies[0].hp;
    mc.tainted_on_dash(mc.player.x, mc.player.y);
    assert!(mc.enemies[0].hp < hp_before);

    // 8. RecursiveMacro (StackFrame): wave/room clear refills empty Macro slot!
    let mut rm = mk(CharacterId::StackFrame);
    assert_eq!(rm.tainted_kind(), Some(TaintedKind::RecursiveMacro));
    assert_eq!(rm.active.macro_slot, Some(HotfixMacroId::Kill9));
    rm.active.macro_slot = None;
    rm.tainted_wave_or_room_hook();
    assert!(rm.active.macro_slot.is_some());

    // 9. VoidDeref (NullPointer): VoidProjector + Dash spawns SteamMist & extends invuln!
    let mut vd = mk(CharacterId::NullPointer);
    assert_eq!(vd.tainted_kind(), Some(TaintedKind::VoidDeref));
    assert_eq!(vd.active.artifact, Some(ActiveArtifactId::VoidProjector));
    vd.tainted_on_dash(vd.player.x, vd.player.y);
    assert!(vd.player.invuln >= Fixed::ONE);
    assert!(
        vd.world_props
            .patches
            .iter()
            .any(|p| p.active && p.kind == SurfaceKind::SteamMist)
    );
}

#[test]
fn daily_loadout_uses_all_seed_bits_and_older_results_do_not_displace_today() {
    // This date used to pick the Intern instead of the Guardian on wasm32.
    let spec = daily_challenge_spec(20_261_213);
    assert_eq!(spec.seed, 14_857_914_969_116_236_040);
    assert_eq!(
        (spec.character, spec.weapon),
        (CharacterId::Guardian, WeaponId::Sweep)
    );
    let mut meta = MetaState::default();
    meta.record_daily_result(20_261_214, 500, true);
    meta.record_daily_result(20_261_213, 800, true);
    assert_eq!(meta.daily_best_on(20_261_214), 500);
    assert!(meta.daily_cleared_on(20_261_214));
}

#[test]
fn meta_v7_daily_challenge_and_10_run_history_round_trip() {
    use super::meta::{
        HIST_FLAG_DAILY, HIST_FLAG_TOWER, HIST_FLAG_VICTORY, HISTORY_CAP, MetaState,
        RunHistoryEntry, daily_challenge_spec, day_code_from_unix_days,
    };

    // Epoch day 0 is 1970-01-01; deterministic daily specs match for the same date.
    assert_eq!(day_code_from_unix_days(0), 19_700_101);
    let d1 = daily_challenge_spec(20_261_210);
    let d2 = daily_challenge_spec(20_261_210);
    let d3 = daily_challenge_spec(20_261_211);
    assert_eq!(d1, d2);
    assert_ne!(d1.seed, d3.seed);
    assert!(
        d1.tainted,
        "day divisible by 5 activates Tainted Daily spice"
    );
    assert!(!d3.tainted);

    // Push 12 runs into the 10-slot ring buffer: newest lives at index 0, oldest evicted.
    let mut meta = MetaState::default();
    for i in 1..=12u32 {
        meta.push_history(RunHistoryEntry {
            character: (i as usize % CharacterId::COUNT) as u8,
            mode_flags: HIST_FLAG_TOWER | HIST_FLAG_DAILY | HIST_FLAG_VICTORY,
            reached: (i % 7 + 1) as u16,
            kills: i * 50,
            ending: 0,
            score: i * 1_000,
        });
    }
    assert_eq!(usize::from(meta.history_len), HISTORY_CAP);
    assert_eq!(meta.history[0].score, 12_000);
    assert_eq!(meta.history[HISTORY_CAP - 1].score, 3_000);

    // Daily best score tracks max on same day and resets cleanly on a new calendar day.
    meta.record_daily_result(20_261_210, 4_200, false);
    assert!(!meta.daily_cleared_on(20_261_210));
    assert_eq!(meta.daily_best_on(20_261_210), 4_200);
    meta.record_daily_result(20_261_210, 3_100, true);
    assert!(meta.daily_cleared_on(20_261_210));
    assert_eq!(meta.daily_best_on(20_261_210), 4_200);
    meta.record_daily_result(20_261_210, 5_800, false);
    assert!(meta.daily_cleared_on(20_261_210));
    assert_eq!(meta.daily_best_on(20_261_210), 5_800);

    // Codec v7 round-trip preserves daily records and all 10 history entries byte-for-byte.
    let bytes = meta.encode();
    assert_eq!(bytes[0], 7);
    let decoded = MetaState::decode(&bytes).expect("v7 decode must succeed");
    assert_eq!(decoded, meta);

    // Sim::settle_meta records Daily Tower runs into both history & daily_cleared_day.
    let mut sim = Sim::new_with_options(
        cfg(WeaponId::ShortClub),
        super::tower::RunMode::Tower,
        false,
    );
    sim.daily_run = true;
    sim.kills = 42;
    sim.phase = Phase::Victory;
    sim.settle_meta();
    assert_eq!(sim.meta.history_len, 1);
    assert_ne!(sim.meta.history[0].mode_flags & HIST_FLAG_DAILY, 0);
    assert_ne!(sim.meta.history[0].mode_flags & HIST_FLAG_VICTORY, 0);
    assert!(sim.meta.daily_cleared_on(super::meta::daily_day_code()));
    assert!(sim.meta.daily_best_on(super::meta::daily_day_code()) > 0);
}

#[test]
fn impact_metadata_survives_kills_and_stays_aligned_across_drains() {
    let mut sim = Sim::new(cfg(WeaponId::ShortClub));
    let f = Fixed::from_int;
    push_enemy(&mut sim, EnemyId::Tank, f(100), f(80), f(5));
    sim.emit(SimEvent::ShopSold);
    sim.damage_enemy(
        0,
        f(30),
        true,
        None,
        f(60),
        f(0),
        f(0),
        0,
        f(0),
        [f(20), f(80)],
        false,
    );
    sim.enemies.clear();
    sim.emit(SimEvent::ShopSold);
    let mut hits = 0;
    for (event, contact) in sim.drain_with_contacts() {
        if matches!(event, SimEvent::EnemyHit { .. }) {
            let hit = contact.unwrap();
            assert!(hit.heavy);
            assert_eq!(hit.surface, Surface::Metal);
            assert_eq!(hit.direction, [f(1), f(0)]);
            hits += 1;
        } else {
            assert!(contact.is_none());
        }
    }
    assert_eq!(hits, 1);
    push_enemy(&mut sim, EnemyId::Runner, f(30), f(80), f(150));
    sim.enemies[0].chill = f(2);
    sim.damage_from(0, f(4), false, None, Some([f(30), f(100)]));
    let (_, hit) = sim
        .drain_with_contacts()
        .find(|(_, h)| h.is_some())
        .unwrap();
    assert_eq!(hit.unwrap().surface, Surface::Crystal);
    sim.damage_from(0, f(4), false, None, Some([f(30), f(100)]));
    drop(sim.drain_events());
    sim.damage_from(0, f(1), false, None, None);
    assert!(sim.drain_with_contacts().all(|(_, h)| h.is_none()));
}
mod classic_routes {
    use super::*;
    use crate::data::{ActiveArtifactId, HotfixMacroId, MiddlewareId};
    use RouteForkKind::*;
    use route_fork::{BountyPrize, CAPTURE_TIME, offers_routes};

    fn start(wave: u32, kind: RouteForkKind) -> Sim {
        let mut sim = Sim::new(cfg(WeaponId::Missile));
        sim.wave = wave - 1;
        sim.enter_shop();
        sim.route_fork.choices[1] = kind;
        assert!(sim.select_route_fork(1));
        assert!(sim.next_wave());
        assert_eq!(sim.route_fork.active, kind);
        sim
    }

    fn kill(sim: &mut Sim, uid: u32) {
        sim.enemies.iter_mut().find(|e| e.uid == uid).unwrap().hp = Fixed::ZERO;
        sim.reap_enemies();
        sim.update_route_fork(FIXED_DT);
    }

    fn restore(sim: &Sim) -> Sim {
        let mut saved = Vec::new();
        assert!(sim.save_checkpoint(&mut saved));
        Sim::load_checkpoint(&saved).unwrap()
    }

    #[test]
    fn cards_follow_the_incoming_wave_and_never_replace_scripted_bosses() {
        let mut sim = Sim::new(cfg(WeaponId::Missile));
        let mut seen = [false; 6];
        for wave in 2..=WAVE_COUNT {
            sim.wave = wave - 1;
            sim.enter_shop();
            let rng = sim.rng;
            let allowed = WAVES[wave as usize - 1].boss.is_none() && wave < WAVE_COUNT;
            assert_eq!(offers_routes(false, sim.wave), allowed);
            assert!(!offers_routes(true, sim.wave));
            for seed in 1..=64 {
                sim.config.seed = seed;
                sim.roll_route_forks();
                assert_eq!(sim.rng, rng);
                assert_eq!(sim.select_route_fork(1), allowed);
                assert!(!sim.select_route_fork(3));
                if allowed {
                    let [base, a, b] = sim.route_fork.choices;
                    assert_eq!(base, StandardSprint);
                    assert!(a != b && a != base && b != base);
                    for k in [base, a, b] {
                        seen[k as usize] = true;
                        assert!(k != DoubleTrouble || wave >= 11);
                    }
                }
            }
            if !allowed {
                sim.route_fork.selected = 2;
                sim.route_fork.choices[2] = DoubleTrouble;
                assert!(sim.next_wave());
                assert!(sim.boss_pending);
                assert!(!sim.route_fork.progress.enabled);
                assert!(sim.enemies.is_empty());
                let coins = sim.player.materials;
                sim.apply_active_route_fork_reward();
                assert_eq!(sim.player.materials, coins);
            }
        }
        assert!(seen.into_iter().all(|s| s));
        assert!(!offers_routes(false, u32::MAX));
    }

    #[test]
    fn wave_end_or_despawn_is_not_a_bounty_or_double_boss_kill() {
        for kind in [EliteBounty, DoubleTrouble] {
            for killed in 0..2 {
                let mut sim = start(11, kind);
                if killed == 1 {
                    let uid = sim.enemies[0].uid;
                    kill(&mut sim, uid);
                }
                sim.enemies.clear();
                sim.update_route_fork(FIXED_DT);
                sim.end_wave();
                assert_eq!(sim.route_fork.progress.kills(), killed);
                assert!(!sim.route_fork.double_done && !sim.route_fork.bounty_done);
                assert_eq!(sim.ring_used(), 1);
                assert!(sim.items.is_empty());
            }
        }
        let mut expired = start(6, EliteBounty);
        let [a, b] = expired.route_fork.bounty_uids;
        kill(&mut expired, a);
        expired.route_fork.bounty_timer = FIXED_DT;
        expired.update_route_fork(FIXED_DT);
        kill(&mut expired, b);
        expired.end_wave();
        assert_eq!(expired.route_fork.progress.kills(), 1);
        assert!(!expired.route_fork.bounty_done);
        assert_eq!(expired.ring_used(), 1);
    }

    #[test]
    fn timed_bounty_survives_resume_and_pays_on_the_last_playable_tick_once() {
        let mut sim = start(2, EliteBounty);
        assert_eq!(sim.route_fork.bounty_timer, sim.wave_len);
        sim.cinematic = true;
        sim.update_route_fork(FIXED_DT);
        assert_eq!(sim.route_fork.bounty_timer, sim.wave_len);
        sim.cinematic = false;
        let [a, b] = sim.route_fork.bounty_uids;
        kill(&mut sim, b);
        sim = restore(&sim);
        assert_eq!(sim.route_fork.progress.kills(), 1);
        sim.route_fork.bounty_timer = FIXED_DT;
        kill(&mut sim, a);
        assert!(sim.route_fork.bounty_done);
        assert_eq!(sim.route_fork.progress.bounty_prize, BountyPrize::Plugin);
        sim = restore(&sim);
        sim.update_route_fork(FIXED_DT);
        sim.end_wave();
        assert_eq!(sim.ring_used(), 2);
        assert_eq!(sim.middlewares.iter().flatten().next().unwrap().tier, 3);
    }

    #[test]
    fn full_ring_bounty_preserves_equipped_macro() {
        let mut sim = start(3, EliteBounty);
        for &id in MiddlewareId::ALL.iter().take(MAX_WEAPONS - 1) {
            assert!(sim.grant_middleware(id, 1));
        }
        sim.active.macro_slot = Some(HotfixMacroId::SudoSu);
        let [a, b] = sim.route_fork.bounty_uids;
        kill(&mut sim, a);
        let coins = sim.player.materials;
        kill(&mut sim, b);
        assert_eq!(sim.active.macro_slot, Some(HotfixMacroId::SudoSu));
        assert_eq!(sim.player.materials, coins + 40);
        assert_eq!(sim.route_fork.progress.bounty_prize, BountyPrize::Credits);
    }

    #[test]
    fn architect_rotation_preserves_both_twin_rewards_through_resume() {
        let mut sim = start(11, DoubleTrouble);
        sim.config.character = CharacterId::Ranger;
        sim.tainted = true;
        sim.player.real_hp_lost_wave = Fixed::ONE;
        for uid in sim.route_fork.double_uids {
            kill(&mut sim, uid);
        }
        let drops = |s: &Sim| {
            s.world_props
                .pedestals
                .iter()
                .filter(|p| p.active && p.is_angel)
                .map(|p| p.kind)
                .collect::<Vec<_>>()
        };
        let first = drops(&sim);
        assert_eq!(first.len(), 2);
        sim.update_tainted(Fixed::from_ratio(3, 2));
        let other = drops(&sim);
        assert!(
            other.iter().all(|k| matches!(k, OfferKind::Item(_, 4))),
            "got {other:?}"
        );
        assert!(first.iter().zip(&other).all(|(a, b)| a != b));
        for turn in 0..5 {
            sim = restore(&sim);
            sim.update_tainted(Fixed::from_ratio(3, 2));
            assert_eq!(
                drops(&sim),
                if turn % 2 == 0 {
                    first.clone()
                } else {
                    other.clone()
                }
            );
        }
        sim.update_tainted(Fixed::from_ratio(3, 2));
        assert_eq!(drops(&sim), other);
        sim.end_wave();
        assert_eq!(sim.items.len(), 2);
        assert!(sim.items.iter().all(|it| it.tier == 4));
    }

    #[test]
    fn twin_pedestals_survive_reroll_claim_resume_and_auto_collection() {
        for manual in 0..=2 {
            let mut sim = start(11, DoubleTrouble);
            let [a, b] = sim.route_fork.double_uids;
            kill(&mut sim, a);
            // Damage between the two kills cancels the separate flawless bonus.
            assert!(!sim.debt.clean_reward_claimed);
            sim.player.real_hp_lost_wave = Fixed::ONE;
            sim = restore(&sim);
            kill(&mut sim, b);
            assert_eq!(sim.reroll_room_pedestals(0), 2);
            for n in 0..manual {
                let p = *sim.world_props.pedestals.iter().find(|p| p.active).unwrap();
                sim.player.x = p.x;
                sim.player.y = p.y;
                assert!(sim.interact_nearest_pedestal(false));
                assert_eq!(sim.items.len(), n + 1);
                sim = restore(&sim);
            }
            sim.end_wave();
            assert!(!sim.world_props.pedestals.iter().any(|p| p.active));
            assert_eq!(sim.items.len(), 2);
            assert!(sim.items.iter().all(|it| it.tier == 4));
        }
    }

    #[test]
    fn void_projector_consumes_both_earned_drops_and_cannot_collect_again() {
        let mut sim = start(11, DoubleTrouble);
        for uid in sim.route_fork.double_uids {
            kill(&mut sim, uid);
        }
        assert!(sim.debt.clean_reward_claimed);
        assert_eq!(sim.items.len(), 1, "one flawless encounter bonus");
        sim.equip_active_artifact(ActiveArtifactId::VoidProjector);
        sim.active.charge = sim.active.max_charge;
        let bonus = sim.extra_shield_bonus;
        assert!(sim.trigger_active_artifact());
        assert_eq!(sim.extra_shield_bonus, bonus + Fixed::from_int(12));
        sim.end_wave();
        assert_eq!(sim.items.len(), 1, "consumed drops cannot be claimed again");
    }

    #[test]
    fn pantry_progress_decays_outside_and_requires_a_live_player() {
        let mut sim = start(2, PantryIncident);
        sim.player.shield = Fixed::ZERO;
        sim.update_route_fork(Fixed::ONE);
        sim.player.x = Fixed::from_int(50);
        sim.update_route_fork(Fixed::ONE);
        assert_eq!(sim.route_fork.pantry_progress, Fixed::HALF);
        sim = restore(&sim);
        sim.player.x = ARENA_W * Fixed::HALF;
        sim.route_fork.pantry_progress = CAPTURE_TIME - FIXED_DT;
        sim.player.hp = Fixed::ZERO;
        sim.update_route_fork(FIXED_DT);
        assert!(!sim.route_fork.pantry_done);
        sim.player.hp = Fixed::ONE;
        sim.wave_damage_taken = Fixed::ONE;
        sim.end_wave();
        assert_eq!(sim.player.shield, Fixed::ZERO);
        assert!(sim.items.is_empty());
    }

    #[test]
    fn salary_only_applies_to_this_wave_and_includes_floor_pickups() {
        let mut sim = start(2, StandardSprint);
        assert!(sim.world_props.props.iter().filter(|p| p.active).count() >= 42);
        sim.player.materials = 2_000;
        sim.collect_material(40);
        sim = restore(&sim);
        sim.spawn_pickup(PickupKind::Material, Fixed::ONE, Fixed::ONE, 60);
        let harvest = sim.stat(Stat::Harvest).max(0);
        sim.end_wave();
        assert_eq!(sim.route_fork.progress.collected, 100 + harvest);
        assert_eq!(
            sim.player.materials,
            2100 + harvest + (100 + harvest) * 15 / 100
        );
    }

    #[test]
    fn capital_discount_includes_locked_stock_and_expires_even_if_still_locked() {
        let mut sim = Sim::new(cfg(WeaponId::Missile));
        sim.enter_shop();
        assert!(sim.toggle_lock(0));
        let original = sim.offers[0];
        sim.route_fork.choices[2] = CapitalGamble;
        assert!(sim.select_route_fork(2));
        assert!(sim.next_wave());
        sim.debt.pct = 12;
        sim.end_wave();
        assert_eq!(sim.route_fork.progress.debt_paid, 12);
        assert_eq!(sim.offers[0].kind, original.kind);
        assert_eq!(sim.offers[0].price, original.price * 70 / 100);
        sim.gen_offers();
        assert_eq!(sim.offers[0].price, original.price * 70 / 100);
        assert!(sim.next_wave());
        sim.end_wave();
        assert_eq!(sim.offers[0], original);
    }

    #[test]
    fn anomaly_doubles_xp_and_environmental_damage_on_wave_two() {
        fn battery_hit(kind: RouteForkKind) -> Fixed {
            let mut sim = start(2, kind);
            sim.collect_material(2);
            assert_eq!(sim.player.xp, if kind == ServerAnomaly { 4 } else { 2 });
            sim.world_props.clear();
            let (x, y) = (sim.player.x, sim.player.y);
            assert!(sim.spawn_prop(PropKind::ExplosiveBattery, x, y, 0));
            push_enemy(&mut sim, EnemyId::Runner, x, y, Fixed::from_int(1000));
            assert!(sim.hit_world_prop(x, y, Fixed::ONE, Fixed::from_int(50), false));
            sim.update_world_props(Fixed::ONE);
            Fixed::from_int(1000) - sim.enemies[0].hp
        }
        let damage = battery_hit(StandardSprint);
        assert!(damage > Fixed::ZERO);
        assert_eq!(battery_hit(ServerAnomaly), damage * 2);
    }
}

#[test]
fn architect_replacement_releases_the_evicted_revive() {
    let mut sim = Sim::new_with_options(
        RunConfig {
            character: CharacterId::Ranger,
            ..cfg(WeaponId::ShortClub)
        },
        RunMode::Classic,
        true,
    );
    let revives = sim.player.revives;
    sim.grant_item(ItemId::Revive, 1);
    assert_eq!(sim.player.revives, revives + 1);
    for _ in 1..TAINTED_ARCHITECT_ITEM_CAP {
        sim.grant_item(ItemId::LifeStone, 4);
    }
    assert!(!sim.grant_item(ItemId::Magnet, 1));
    assert_eq!(sim.player.revives, revives + 1);
    assert!(sim.grant_item(ItemId::Magnet, 2));
    assert!(sim.items.iter().all(|i| i.def != ItemId::Revive));
    assert_eq!(sim.player.revives, revives);
}

#[test]
fn full_inventory_preview_matches_both_payment_methods_and_free_loot() {
    let mut sim = Sim::new_with_options(
        RunConfig {
            character: CharacterId::Ranger,
            ..cfg(WeaponId::ShortClub)
        },
        RunMode::Classic,
        true,
    );
    for _ in 0..TAINTED_ARCHITECT_ITEM_CAP {
        sim.grant_item(ItemId::LifeStone, 3);
    }
    let original = sim.items.clone();
    let kind = OfferKind::Item(ItemId::Revive, 3);
    let preview = sim.recycling_preview(kind, false).unwrap();
    assert_eq!(
        preview,
        Recycling {
            source: kind,
            materials: 15,
            fragments: 0
        }
    );
    assert_eq!(sim.recycling_preview(kind, true), Some(preview));
    assert_eq!(
        sim.recycling_preview(OfferKind::Item(ItemId::Revive, 4), false),
        None
    );
    sim.phase = Phase::Shop;
    sim.player.materials = 100;
    sim.offers = vec![
        Offer {
            kind,
            price: 32,
            sold: false,
            locked: false
        };
        2
    ];
    sim.drain_events().for_each(drop);
    assert!(sim.buy(0));
    assert!(!sim.buy(0));
    assert_eq!(sim.player.materials, 83);
    assert!(sim.buy_with_debt(1));
    assert!(!sim.buy_with_debt(1));
    assert!(sim.debt.pct > 0);
    assert_eq!(sim.player.materials, 98);
    assert!(!sim.grant_crate(ItemId::Revive, 3));
    assert_eq!(sim.player.materials, 113);
    assert_eq!(sim.items, original);
    assert_eq!(sim.player.revives, 0);
    let events = sim.drain_events().collect::<Vec<_>>();
    assert_eq!(
        events
            .iter()
            .filter(|&&e| e == SimEvent::Recycled(preview))
            .count(),
        3
    );
    assert!(
        events
            .iter()
            .all(|e| !matches!(e, SimEvent::CrateOpened { .. }))
    );
}

#[test]
fn blueprint_recycling_quotes_do_not_depend_on_the_remaining_fragments() {
    let mut sim = Sim::new_with_options(
        RunConfig {
            character: CharacterId::Tank,
            ..cfg(WeaponId::ShortClub)
        },
        RunMode::Classic,
        true,
    );
    let (x, y) = (sim.player.x, sim.player.y);
    sim.blueprint_frags = 3;
    sim.player.materials = 0;
    for (kind, fragments) in [
        (OfferKind::Item(ItemId::Revive, 1), 1),
        (OfferKind::Weapon(WeaponId::Missile, 2), 2),
    ] {
        let quote = sim.recycling_preview(kind, true).unwrap();
        assert_eq!(
            quote,
            Recycling {
                source: kind,
                materials: 25,
                fragments
            }
        );
        assert_eq!(sim.recycling_preview(kind, false), None);
        assert!(sim.spawn_pedestal(kind, x, y, 5, 0, false, false));
        if fragments == 1 {
            assert!(!sim.interact_nearest_pedestal(false));
            assert_eq!(sim.blueprint_frags, 3);
            assert_eq!(sim.player.materials, 0);
            assert!(
                !sim.drain_events()
                    .any(|e| matches!(e, SimEvent::Recycled(_)))
            );
            sim.player.materials = 5;
        }
        let before = sim.player.materials;
        assert!(sim.interact_nearest_pedestal(false));
        assert!(!sim.interact_nearest_pedestal(false));
        assert_eq!(sim.player.materials, before + 20);
        let events = sim.drain_events().collect::<Vec<_>>();
        assert!(
            events
                .iter()
                .any(|e| matches!(e, SimEvent::PedestalClaimed { kept: false, .. }))
        );
        assert_eq!(
            events
                .iter()
                .filter(|&&e| e == SimEvent::Recycled(quote))
                .count(),
            1
        );
        if fragments == 1 {
            assert!(
                events
                    .iter()
                    .any(|e| matches!(e, SimEvent::MiddlewareInstalled { tier: 4, .. }))
            );
            assert_eq!(sim.blueprint_frags, 0);
        }
    }
    assert_eq!(sim.blueprint_frags, 2);
    assert_eq!(sim.player.revives, 0);
}

#[test]
fn held_aim_prefers_a_clear_sector_then_resumes_normal_priority() {
    let f = Fixed::from_int;
    let mut s = Sim::new(cfg(WeaponId::Missile));
    s.world_props.clear();
    s.player.x = f(120);
    s.player.y = f(120);
    let east = AimInput::Direction(MoveInput {
        x: Fixed::ONE,
        y: Fixed::ZERO,
    });
    let fire = |s: &mut Sim, input| {
        s.weapons[0].cooldown = Fixed::ZERO;
        s.projectiles.clear();
        s.update_weapons(FIXED_DT, input);
        (s.projectiles[0].vx, s.projectiles[0].vy)
    };
    s.update_weapons(FIXED_DT, east);
    assert!(
        s.projectiles.is_empty(),
        "empty sector must not waste a shot"
    );
    push_enemy(&mut s, EnemyId::Tank, f(120), f(162), f(200));
    push_enemy(&mut s, EnemyId::Runner, f(268), f(130), f(20));
    assert!(s.focus_on(focus::Target::Enemy(s.enemies[0].uid)));
    assert!(fire(&mut s, east).0 > f(100));
    s.projectiles[0].ast.insert(AstFlags::HOMING);
    s.update_projectiles(FIXED_DT, east);
    assert!(s.projectiles[0].vy.abs() < s.projectiles[0].vx / 10);
    assert!(fire(&mut s, AimInput::Free).1 > f(100));
    s.focus = None;
    s.tower.active = true;
    s.tower.set_tile(2, 1, TileKind::WallSolid);
    assert!(fire(&mut s, east).1 > f(100));
    s.tower.set_tile(2, 1, TileKind::DoorOpen);
    assert!(fire(&mut s, east).0 > f(100));
    s.tower.active = false;
    s.in_third_person = true;
    s.enemies[1].x = s.player.x + WeaponId::Missile.def().range + f(52);
    s.cam_yaw_rad = Fixed::PI * Fixed::HALF;
    assert!(fire(&mut s, east).1 > f(100), "no extra reach sideways");
    s.cam_yaw_rad = Fixed::ZERO;
    assert!(fire(&mut s, east).0 > f(100));
    s.enemies[1].alive = false;
    assert!(fire(&mut s, east).1 > f(100));
}

#[test]
fn touch_focus_respects_contact_range_walls_and_explicit_aim() {
    let f = Fixed::from_int;
    let mut sim = Sim::new(cfg(WeaponId::Missile));
    sim.player.x = f(120);
    sim.player.y = f(120);
    sim.cam_yaw_rad = Fixed::ZERO;
    // North is closer, east is in the centre of the over-the-shoulder view.
    push_enemy(&mut sim, EnemyId::Chaser, f(120), f(188), f(100));
    push_enemy(&mut sim, EnemyId::Chaser, f(244), f(120), f(100));
    push_enemy(&mut sim, EnemyId::Golem, f(297), f(161), f(200));
    let fire = |s: &mut Sim, assist| {
        s.weapons[0].cooldown = Fixed::ZERO;
        s.update_weapons(
            FIXED_DT,
            if assist {
                AimInput::Touch
            } else {
                AimInput::Free
            },
        );
        assert!(s.weapons[0].cooldown.is_positive());
        s.weapons[0].aim
    };
    assert!(fire(&mut sim, true) > Fixed::ONE, "flat view keeps nearest");
    sim.in_third_person = true;
    assert!(
        fire(&mut sim, false) > Fixed::ONE,
        "mouse and pad keep nearest"
    );
    let boss = fire(&mut sim, true);
    assert!(
        boss > Fixed::from_ratio(1, 10) && boss < Fixed::HALF,
        "boss in focus {boss:?}"
    );
    sim.enemies[2].alive = false;
    assert!(fire(&mut sim, true).abs() < Fixed::from_ratio(1, 100));
    sim.enemies[0].y = f(147);
    assert!(
        fire(&mut sim, true) > Fixed::ONE,
        "contact danger takes priority"
    );
    sim.enemies[0].y = f(188);
    sim.tower.active = true;
    sim.tower.set_tile(2, 1, TileKind::WallSolid);
    assert!(
        fire(&mut sim, true) > Fixed::ONE,
        "do not aim through a wall"
    );
    sim.tower.set_tile(2, 1, TileKind::DoorOpen);
    assert!(fire(&mut sim, true).abs() < Fixed::from_ratio(1, 100));
    sim.enemies[1].x += sim.weapons[0].def.def().range * 2;
    assert!(
        fire(&mut sim, true) > Fixed::ONE,
        "do not grant extra range"
    );
    sim.active.aim_mode = AimMode::Manual;
    sim.set_manual_aim(f(120), f(30));
    assert!(fire(&mut sim, true) < -Fixed::ONE, "manual direction wins");
}

#[test]
fn mental_resign_triggers_once_enters_cooldown_and_never_softlocks_standing_still() {
    let f = Fixed::from_int;
    let mut sim = Sim::new(cfg(WeaponId::Missile));
    sim.wave_len = f(60);
    sim.grant_item(ItemId::MentalResign, 1);
    sim.player.max_hp = f(500);
    sim.player.hp = f(500);
    sim.player.invuln = Fixed::ZERO;
    let (px, py) = (sim.player.x, sim.player.y);
    push_enemy(&mut sim, EnemyId::Chaser, px + f(90), py, f(9999));

    let dt = Fixed::from_ratio(1, 20);
    // First 1.4s standing still: weapons fire normally before Quiet Quitting triggers.
    let mut early_shots = 0u32;
    for _ in 0..28 {
        sim.step(
            dt,
            MoveInput {
                x: Fixed::ZERO,
                y: Fixed::ZERO,
            },
        );
        for (ev, _) in sim.drain_with_contacts() {
            if matches!(ev, SimEvent::ShotFired { .. }) {
                early_shots += 1;
            }
        }
    }
    assert!(early_shots > 0, "weapons should fire before 1.5s stillness");
    assert!(!sim.resign_active());

    // Cross 1.5s stillness: Quiet Quitting triggers once for 3s.
    for _ in 0..4 {
        sim.step(
            dt,
            MoveInput {
                x: Fixed::ZERO,
                y: Fixed::ZERO,
            },
        );
    }
    assert!(sim.resign_active(), "Quiet Quitting should trigger at 1.5s");
    assert!(sim.player.invuln > Fixed::ZERO);
    assert!(!sim.meme_can_attack());
    sim.drain_events().for_each(drop);

    // Wait out the full 3s phase-out while continuing to stand still.
    for _ in 0..64 {
        sim.step(
            dt,
            MoveInput {
                x: Fixed::ZERO,
                y: Fixed::ZERO,
            },
        );
    }
    assert!(
        !sim.resign_active(),
        "Quiet Quitting must end after 3s instead of looping forever"
    );
    assert!(
        sim.resign_cooldown() > Fixed::ZERO,
        "Quiet Quitting must enter cooldown after expiring"
    );
    assert!(sim.meme_can_attack());

    // Keep standing still for 14 more seconds (well past the 10s cooldown):
    // weapons must keep firing and enemies must keep damaging the player without re-locking!
    sim.drain_events().for_each(drop);
    let hp_before = sim.player.hp;
    let mut post_shots = 0u32;
    let mut post_hits = 0u32;
    for _ in 0..280 {
        sim.step(
            dt,
            MoveInput {
                x: Fixed::ZERO,
                y: Fixed::ZERO,
            },
        );
        assert!(
            !sim.resign_active(),
            "continuous stillness must not re-trigger Quiet Quitting loop"
        );
        for (ev, _) in sim.drain_with_contacts() {
            match ev {
                SimEvent::ShotFired { .. } => post_shots += 1,
                SimEvent::PlayerHit { .. } => post_hits += 1,
                _ => {}
            }
        }
    }
    assert!(
        post_shots > 10,
        "weapons must keep firing after Quiet Quitting: {post_shots}"
    );
    assert!(
        post_hits > 0 && sim.player.hp < hp_before,
        "enemies must keep attacking after Quiet Quitting: hits={post_hits}"
    );
}

#[test]
fn mental_resign_cancels_immediately_on_movement_and_preserves_zen_idle() {
    let f = Fixed::from_int;
    let mut sim = Sim::new(cfg(WeaponId::Missile));
    sim.player.invuln = Fixed::ZERO;
    sim.wave_len = f(60);
    sim.grant_item(ItemId::MentalResign, 1);
    sim.transformations |= crate::data::TransformTag::SlackHeal.bit();
    let (px, py) = (sim.player.x, sim.player.y);
    push_enemy(&mut sim, EnemyId::Tank, px + f(140), py, f(9999));

    let dt = Fixed::from_ratio(1, 20);
    for _ in 0..32 {
        sim.step(
            dt,
            MoveInput {
                x: Fixed::ZERO,
                y: Fixed::ZERO,
            },
        );
    }
    assert!(sim.resign_active());
    assert!(
        sim.idle_time >= Fixed::from_ratio(3, 2),
        "MentalResign must not reset idle_time needed by Zen Capybara"
    );
    sim.weapons[0].cooldown = Fixed::ZERO;
    sim.drain_events().for_each(drop);

    // Moving cancels Quiet Quitting on the very same tick and immediately resumes firing.
    sim.step(
        dt,
        MoveInput {
            x: Fixed::ONE,
            y: Fixed::ZERO,
        },
    );
    assert!(
        !sim.resign_active(),
        "movement must immediately cancel Quiet Quitting"
    );
    assert_eq!(
        sim.player.invuln,
        Fixed::ZERO,
        "cancelled Quiet Quitting must not leave stale invuln"
    );
    assert!(sim.resign_cooldown() > Fixed::from_int(9));
    let fired = sim
        .drain_events()
        .any(|ev| matches!(ev, SimEvent::ShotFired { .. }));
    assert!(
        fired,
        "weapon should fire immediately on the tick movement cancels Quiet Quitting"
    );

    // Cooldown survives checkpoint roundtrip intact.
    let mut buf = Vec::new();
    assert!(sim.save_checkpoint(&mut buf));
    let loaded =
        Sim::load_checkpoint(&buf).expect("checkpoint with negative resign_timer cooldown");
    assert_eq!(loaded.resign_cooldown(), sim.resign_cooldown());
}

#[test]
fn classic_low_danger_silently_refills_hp_between_waves() {
    for danger in 0..=5u8 {
        let mut sim = Sim::new(RunConfig {
            character: CharacterId::Allrounder,
            weapon: WeaponId::Missile,
            danger,
            seed: 7,
        });
        sim.player.hp = Fixed::from_int(3);
        sim.end_wave();
        if danger <= 2 {
            assert_eq!(
                sim.player.hp, sim.player.max_hp,
                "Classic danger {danger} should refill HP between waves"
            );
        } else {
            assert_eq!(
                sim.player.hp,
                Fixed::from_int(3),
                "Classic danger {danger} must not auto-refill HP"
            );
        }
    }

    // Final wave (wave 20) keeps genuine ending HP so ZenSlacker vs OvertimeLegend stays accurate.
    let mut final_wave = Sim::new(RunConfig {
        character: CharacterId::Allrounder,
        weapon: WeaponId::Missile,
        danger: 1,
        seed: 7,
    });
    final_wave.wave = WAVE_COUNT;
    final_wave.player.hp = Fixed::from_int(4);
    final_wave.end_wave();
    assert_eq!(final_wave.phase, Phase::Victory);
    assert_eq!(final_wave.player.hp, Fixed::from_int(4));
}

#[test]
fn directional_auto_aim_targets_furnishings_and_water_dispenser_chills() {
    let f = Fixed::from_int;
    let mut sim = Sim::new(cfg(WeaponId::Missile));
    sim.world_props.clear();
    sim.enemies.clear();
    sim.player.x = f(400);
    sim.player.y = f(400);
    assert!(sim.spawn_prop_faced(PropKind::CubiclePartition, f(520), f(400), 0, 2));
    assert!(sim.spawn_prop_faced(PropKind::WaterDispenser, f(400), f(520), 0, 1));
    assert!(sim.spawn_prop_faced(PropKind::ConferenceTable, f(280), f(400), 0, 4));
    assert!(sim.spawn_prop_faced(PropKind::ReceptionDesk, f(400), f(280), 0, 3));

    // Pure auto-aim leaves furnishings untouched as cover.
    sim.weapons[0].cooldown = Fixed::ZERO;
    sim.projectiles.clear();
    sim.update_weapons(FIXED_DT, AimInput::Free);
    assert!(
        sim.projectiles.is_empty(),
        "pure auto-aim must leave furnishings intact as cover"
    );

    // Holding East arrow in Auto mode deliberately targets the CubiclePartition!
    let east = AimInput::Direction(MoveInput {
        x: Fixed::ONE,
        y: Fixed::ZERO,
    });
    sim.weapons[0].cooldown = Fixed::ZERO;
    sim.update_weapons(FIXED_DT, east);
    assert_eq!(sim.projectiles.len(), 1);
    assert!(
        sim.projectiles[0].vx > f(100) && sim.projectiles[0].vy.abs() < f(20),
        "held East direction must shoot the CubiclePartition"
    );

    // Holding North arrow hits the WaterDispenser and breaks it into a Cryo puddle.
    push_enemy(&mut sim, EnemyId::Chaser, f(450), f(520), f(100));
    let wd_x = sim.world_props.props[1].x;
    let wd_y = sim.world_props.props[1].y;
    assert!(sim.hit_world_prop(wd_x, wd_y, f(16), f(80), false));
    assert!(!sim.world_props.props[1].active);
    assert!(
        sim.world_props
            .patches
            .iter()
            .any(|p| p.active && p.kind == SurfaceKind::Cryo),
        "breaking WaterDispenser must spill a Cryo puddle"
    );
    assert!(
        sim.enemies[0].chill > Fixed::ZERO,
        "WaterDispenser burst must chill nearby foes"
    );

    // Checkpoint v16 round-trips extended props (slot >= 128) and explicit facing!
    let mut big = Sim::new(cfg(WeaponId::Missile));
    big.world_props.clear();
    for i in 0..140usize {
        let x = f(160 + (i as i32 % 20) * 60);
        let y = f(160 + (i as i32 / 20) * 90);
        assert!(big.spawn_prop_faced(PropKind::CubiclePartition, x, y, 0, ((i % 4) + 1) as u8));
    }
    assert!(big.world_props.props[139].active);
    assert_eq!(big.world_props.props[139].facing, 4);
    let mut buf = Vec::new();
    assert!(big.save_checkpoint(&mut buf));
    let loaded = Sim::load_checkpoint(&buf).expect("v16 checkpoint roundtrip");
    assert_eq!(
        loaded.world_props.props[139].kind,
        PropKind::CubiclePartition
    );
    assert_eq!(loaded.world_props.props[139].facing, 4);
    assert!(loaded.world_props.props[139].active);
}

#[test]
fn classic_20_wave_office_campus_is_dense_non_overlapping_and_keeps_center_clear() {
    let f = Fixed::from_int;
    let (cx, cy) = (ARENA_W * Fixed::HALF, ARENA_H * Fixed::HALF);
    let mut prev_sig: Vec<(u8, i32, i32)> = Vec::new();
    for wave in 1..=WAVE_COUNT {
        let mut sim = Sim::new(RunConfig {
            seed: 42,
            ..cfg(WeaponId::Missile)
        });
        sim.wave = wave;
        sim.spawn_classic_wave_props();
        let active: Vec<_> = sim
            .world_props
            .props
            .iter()
            .copied()
            .filter(|p| p.active)
            .collect();
        let is_boss = wave.is_multiple_of(5);
        let min_total = if is_boss { 55 } else { 65 };
        assert!(
            active.len() >= min_total,
            "wave {wave} expected real clustered office campus (>={min_total} props), got {}",
            active.len()
        );
        assert!(
            props::MAX_PROPS - active.len() >= props::MAX_PROPS / 8,
            "wave {wave} exhausted reserved prop slots ({} active)",
            active.len()
        );
        let in_start_view = active
            .iter()
            .filter(|p| (p.x - cx).abs() <= f(316) && (p.y - cy).abs() <= f(176))
            .count();
        let min_view = if is_boss { 8 } else { 12 };
        assert!(
            in_start_view >= min_view,
            "wave {wave} Frame-1 640x360 viewport too sparse (need >={min_view}, got {in_start_view})"
        );
        let active_zones = sim.world_props.zones.iter().filter(|z| z.active).count();
        assert!(
            active_zones >= 4,
            "wave {wave} expected >=4 synced FloorZone inlays, got {active_zones}"
        );
        assert!(
            active.iter().any(|p| p.kind == PropKind::StonePillar),
            "wave {wave} must place postered structural columns"
        );
        for (i, p) in active.iter().enumerate() {
            assert!(
                dist(p.x, p.y, cx, cy) >= p.radius + f(120),
                "wave {wave} prop {:?} encroaches center spawn sanctuary",
                p.kind
            );
            for q in &active[i + 1..] {
                assert!(
                    dist(p.x, p.y, q.x, q.y) >= p.radius + q.radius,
                    "wave {wave} props {:?} and {:?} overlap",
                    p.kind,
                    q.kind
                );
            }
        }
        let sig: Vec<(u8, i32, i32)> = active
            .iter()
            .map(|p| (p.kind as u8, p.x.to_int(), p.y.to_int()))
            .collect();
        if !prev_sig.is_empty() {
            assert_ne!(
                sig,
                prev_sig,
                "wave {wave} must vary organically from wave {}",
                wave - 1
            );
        }
        prev_sig = sig;
    }
}

#[test]
fn explosive_battery_chain_reacts_nearby_batteries_and_cryo_dispensers() {
    let f = Fixed::from_int;
    let mut sim = Sim::new(cfg(WeaponId::Missile));
    sim.world_props.clear();
    assert!(sim.spawn_prop(PropKind::ExplosiveBattery, f(400), f(400), 0));
    assert!(sim.spawn_prop(PropKind::ExplosiveBattery, f(500), f(400), 0));
    assert!(sim.spawn_prop(PropKind::WaterDispenser, f(400), f(490), 0));
    assert!(sim.hit_world_prop(f(400), f(400), f(10), f(100), false));
    // First battery primes for 0.30s, then detonates, rupturing the water dispenser
    // and priming the second battery with a staggered 0.18s fuse!
    sim.update_world_props(Fixed::from_ratio(35, 100));
    assert!(!sim.world_props.props[0].active);
    assert!(
        !sim.world_props.props[2].active,
        "neighboring WaterDispenser must rupture in chain reaction"
    );
    assert!(
        sim.world_props.props[1].active && sim.world_props.props[1].timer > Fixed::ZERO,
        "neighboring battery must enter staggered chain fuse"
    );
    sim.update_world_props(Fixed::from_ratio(25, 100));
    assert!(
        !sim.world_props.props[1].active,
        "chained battery must detonate after staggered fuse"
    );
}

#[test]
fn boss_rush_gauntlet_and_career_stamp_card_roundtrip() {
    let mut sim = Sim::new_with_mode(cfg(WeaponId::Missile), RunMode::BossRush);
    assert_eq!(sim.wave, 1);
    assert!(sim.player.materials >= 220);
    assert!(sim.player.shield > Fixed::ZERO);
    assert!(sim.weapons.len() >= 2);
    assert!(sim.active.artifact.is_some());
    assert!(sim.boss_pending);

    // Step 1.2s so Wave 1 boss spawns cleanly.
    let idle = MoveInput {
        x: Fixed::ZERO,
        y: Fixed::ZERO,
    };
    for _ in 0..80 {
        sim.step(FIXED_DT, idle);
        sim.drain_events().for_each(drop);
    }
    assert!(
        sim.enemies
            .iter()
            .any(|e| e.alive && e.kind == EnemyId::TheDeadline),
        "Boss Rush Wave 1 must spawn TheDeadline"
    );
    // Kill Wave 1 boss and step past 2s -> immediately clears into Shop!
    for e in &mut sim.enemies {
        e.hp = Fixed::ZERO;
    }
    for _ in 0..60 {
        if sim.phase != Phase::Arena {
            break;
        }
        sim.step(FIXED_DT, idle);
        sim.drain_events().for_each(drop);
    }
    assert!(matches!(sim.phase, Phase::Shop | Phase::LevelUp));
    while sim.phase == Phase::LevelUp {
        sim.choose_upgrade(0);
    }
    assert!(sim.next_wave());
    assert_eq!(sim.wave, 2);

    // Wave 6 clear wins Boss Rush and stamps STAMP_BOSS_RUSH in v14 MetaState!
    sim.wave = super::tower::BOSS_RUSH_WAVES;
    sim.end_wave();
    assert_eq!(sim.phase, Phase::Victory);
    sim.settle_meta();
    assert_ne!(
        sim.meta.char_stamps(sim.config.character) & meta::STAMP_BOSS_RUSH,
        0
    );
    let encoded = sim.meta.encode();
    let decoded = MetaState::decode(&encoded).expect("v14 MetaState roundtrip");
    assert_eq!(
        decoded.char_stamps(sim.config.character),
        sim.meta.char_stamps(sim.config.character)
    );
}

#[test]
fn new_t4_middlewares_mirror_proxy_kill_pipeline_and_quantum_sync_work() {
    let f = Fixed::from_int;
    // 1. MirrorProxy: first wall bounce splits projectile into twin prism bolts!
    let mut sim = Sim::new(cfg(WeaponId::Missile));
    sim.world_props.clear();
    sim.enemies.clear();
    assert!(sim.grant_middleware(crate::data::MiddlewareId::MirrorProxy, 4));
    assert!(sim.grant_weapon(WeaponId::Missile, 2));
    // Slot 0 = Missile T1, Slot 1 = MirrorProxy -> downstream Slot 2 = Missile T2!
    let spec = sim.compiled_ring[2];
    assert!(spec.flags.contains(synergy::AstFlags::MIRROR_SPLIT));
    assert!(spec.bounce_left >= 4);
    sim.projectiles.clear();
    sim.projectiles.push(projectiles::Projectile {
        x: f(20),
        y: f(300),
        vx: f(-400),
        vy: Fixed::ZERO,
        radius: f(6),
        damage: f(20),
        crit: false,
        pierce_left: 0,
        life: f(2),
        from_player: true,
        weapon: Some(WeaponId::Missile),
        style: projectiles::ProjStyle::Bolt,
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
        ast: spec.flags,
        slot: 2,
        recurse_depth: 0,
        bounce_left: spec.bounce_left,
        orbit_timer: Fixed::ZERO,
        orbit_angle: Fixed::ZERO,
    });
    sim.update_projectiles(Fixed::from_ratio(1, 20), AimInput::Free);
    assert_eq!(
        sim.projectiles.len(),
        2,
        "MirrorProxy bounce must split into 2 prism bolts"
    );
    assert!(
        sim.projectiles.iter().all(|p| p.vx > Fixed::ZERO),
        "both split prism bolts must reflect back into arena"
    );

    // 2. KillPipeline: kill from slot 0 resets downstream slot 2's cooldown to 0!
    let mut kp = Sim::new(cfg(WeaponId::Missile));
    assert!(kp.grant_middleware(crate::data::MiddlewareId::KillPipeline, 4));
    assert!(kp.grant_weapon(WeaponId::Missile, 2));
    kp.weapons[1].cooldown = f(3);
    kp.emit_ring_signal(0, synergy::SignalKind::Kill);
    assert_eq!(
        kp.weapons[1].cooldown,
        Fixed::ZERO,
        "KillPipeline must zero-reset downstream cooldown on kill"
    );

    // 3. QuantumSync: ranged weapon fires synchronized twin flank volley!
    let mut qs = Sim::new(cfg(WeaponId::Missile));
    qs.world_props.clear();
    qs.enemies.clear();
    assert!(qs.grant_middleware(crate::data::MiddlewareId::QuantumSync, 4));
    qs.weapons[0].cooldown = Fixed::ZERO;
    let (px, py) = (qs.player.x, qs.player.y);
    push_enemy(&mut qs, EnemyId::Tank, px + f(140), py, f(400));
    qs.projectiles.clear();
    qs.update_weapons(FIXED_DT, AimInput::Free);
    assert!(
        qs.projectiles.len() >= 2,
        "QuantumSync must fire a synchronized twin flank shot"
    );
}

#[test]
fn hurt_invuln_relief_push_and_shield_gate_scale_with_danger() {
    let f = Fixed::from_int;
    // 1. Hurt i-frames scale smoothly from 1.00s (D0) down to 0.50s (D5).
    let expected = [
        (0u8, Fixed::from_ratio(10, 10)),
        (1, Fixed::from_ratio(9, 10)),
        (2, Fixed::from_ratio(8, 10)),
        (3, Fixed::from_ratio(7, 10)),
        (4, Fixed::from_ratio(6, 10)),
        (5, Fixed::from_ratio(5, 10)),
    ];
    for (danger, want) in expected {
        let mut c = cfg(WeaponId::ShortClub);
        c.danger = danger;
        let mut s = Sim::new(c);
        s.player.shield = Fixed::ZERO;
        s.player.invuln = Fixed::ZERO;
        assert!(s.hurt_player(f(4), s.player.x, s.player.y));
        assert_eq!(s.player.invuln, want, "D{danger} hurt invuln");
    }

    // 2. Relief knockback nudges sticky regular mobs off the player (more on D0 than D5),
    // spares bosses, and cleanly sweeps stacked enemy shots during update_projectiles.
    let mut s = Sim::new(cfg(WeaponId::ShortClub));
    s.player.shield = Fixed::ZERO;
    s.player.invuln = Fixed::ZERO;
    let (px, py) = (s.player.x, s.player.y);
    push_enemy(&mut s, EnemyId::Chaser, px + f(18), py, f(80));
    push_enemy(&mut s, EnemyId::Butcher, px - f(28), py, f(900));
    s.enemies[0].state = AiState::Chase;
    s.enemies[1].state = AiState::Chase;
    let mob_x0 = s.enemies[0].x;
    let boss_x0 = s.enemies[1].x;
    for k in 0..4 {
        s.push_enemy_projectile(
            px + f(k),
            py,
            [Fixed::ZERO, Fixed::ZERO],
            f(8),
            ProjStyle::Orb,
        );
    }
    let hp_before = s.player.hp;
    s.update_projectiles(FIXED_DT, AimInput::Free);
    assert!(
        s.enemies[0].x > mob_x0 + f(8),
        "close regular mob should be gently nudged away on hit: before={mob_x0}, after={}",
        s.enemies[0].x
    );
    assert_eq!(
        s.enemies[1].x, boss_x0,
        "bosses must not be displaced by relief push"
    );
    assert!(
        s.projectiles.is_empty(),
        "stacked overlapping enemy bullets must clear cleanly without multi-hitting"
    );
    assert!(
        hp_before - s.player.hp <= f(8),
        "4 stacked bullets must only deal a single hit"
    );

    // 3. Shield Gate: 1 point of blue shield absorbs a massive 60-dmg hit with zero red HP bleed.
    let mut sg = Sim::new(cfg(WeaponId::ShortClub));
    let hp0 = sg.player.hp;
    sg.player.shield = Fixed::ONE;
    sg.player.invuln = Fixed::ZERO;
    assert!(sg.hurt_player(f(60), sg.player.x, sg.player.y));
    assert_eq!(sg.player.shield, Fixed::ZERO);
    assert_eq!(
        sg.player.hp, hp0,
        "Shield Gate must absorb breaking hit overflow"
    );
    assert_eq!(sg.player.real_hp_lost_wave, Fixed::ZERO);
    assert_eq!(sg.player.invuln, Fixed::ONE);
    assert!(
        sg.drain_events()
            .any(|e| matches!(e, SimEvent::ShieldBroken { .. }))
    );
}

#[test]
fn tower_rooms_spawn_safely_with_telegraph_staggered_shots_and_clean_wave_pacing() {
    let f = Fixed::from_int;
    for floor in 1..=3u8 {
        let mut s = Sim::new_with_mode(cfg(WeaponId::ShortArrow), RunMode::Tower);
        s.enter_tower_floor(floor, 0);
        let r = *s
            .tower
            .rooms
            .iter()
            .find(|r| r.active && r.kind == RoomKind::CombatCubicles)
            .unwrap();
        let (cx, cy) = r.center_world();
        // Stand clearly past the doorway threshold on the west side of the room.
        s.player.x = Fixed::from_int((i32::from(r.x0) + 2) * TOWER_TILE + 16);
        s.player.y = cy;
        s.update_tower(Fixed::ZERO);
        assert_eq!(s.tower.active_combat_room, Some(r.id));
        assert!(!s.enemies.is_empty(), "{floor}F room should spawn foes");
        let mut visible_vanguard = 0usize;
        for e in &s.enemies {
            assert_eq!(
                e.state,
                AiState::Spawning,
                "{floor}F foes must arrive in Spawning telegraph"
            );
            let d = dist(e.x, e.y, s.player.x, s.player.y);
            assert!(
                d >= f(108) + e.radius,
                "{floor}F foe {:?} spawned too close to player: d={d}",
                e.kind,
            );
            if !e.kind.is_clock() && d <= f(340) {
                visible_vanguard += 1;
            }
            assert!(
                e.attack_cd >= Fixed::from_ratio(6, 10),
                "{floor}F foe {:?} should have staggered opening attack_cd, got {}",
                e.kind,
                e.attack_cd
            );
        }
        assert!(
            visible_vanguard >= 1,
            "{floor}F room should place at least one vanguard foe in visible mid-room while letting the rest spread naturally"
        );
        // Still telegraphing at 0.40s -> zero contact damage & still Spawning!
        let (px, py) = (s.player.x, s.player.y);
        s.enemies[0].x = px;
        s.enemies[0].y = py;
        s.player.shield = Fixed::ZERO;
        s.player.invuln = Fixed::ZERO;
        let hp0 = s.player.hp;
        for _ in 0..24 {
            s.update_enemies(FIXED_DT);
        }
        assert_eq!(
            s.player.hp, hp0,
            "Spawning telegraph must not deal contact damage"
        );
        assert_eq!(s.enemies[0].state, AiState::Spawning);
        // After full 0.85s telegraph, foe wakes into Chase.
        for _ in 0..35 {
            s.update_enemies(FIXED_DT);
        }
        assert_ne!(s.enemies[0].state, AiState::Spawning);
        let _ = cx;
    }

    // 2F rooms must NOT early-reinforce while 2 enemies remain alive.
    let mut t2 = Sim::new_with_mode(cfg(WeaponId::ShortArrow), RunMode::Tower);
    t2.enter_tower_floor(2, 0);
    let r = *t2
        .tower
        .rooms
        .iter()
        .find(|r| r.active && r.kind == RoomKind::CombatCubicles)
        .unwrap();
    (t2.player.x, t2.player.y) = r.center_world();
    t2.update_tower(Fixed::ZERO);
    let waves_before = t2.tower.rooms[usize::from(r.id)].combat_waves_left;
    assert!(waves_before > 0);
    t2.enemies.truncate(2);
    t2.update_tower(f(4));
    assert_eq!(
        t2.tower.rooms[usize::from(r.id)].combat_waves_left,
        waves_before,
        "2F must finish current wave cleanly instead of piling wave 2 on top of 2 live foes"
    );
}

#[test]
fn no_ring_slot_and_last_hit_slot_prevent_stale_kill_leakage() {
    let f = Fixed::from_int;
    let mut sim = Sim::new(cfg(WeaponId::Missile));
    assert_eq!(sim.last_hit_slot, super::NO_RING_SLOT);
    assert_eq!(
        super::synergy::BlackHole::default().origin_slot,
        super::NO_RING_SLOT
    );

    // Mount BountyHook middleware beside slot 0 weapon so slot-0 kills grant bonus coins.
    assert!(sim.grant_middleware(crate::data::MiddlewareId::BountyHook, 1));
    sim.compile_ring();
    let (px, py) = (sim.player.x, sim.player.y);
    push_enemy(&mut sim, EnemyId::Runner, px + f(40), py, f(50));
    // Simulate a previous hit from slot 0.
    sim.last_hit_slot = 0;
    // Now a non-weapon projectile (slot = NO_RING_SLOT, e.g. turret/reflected) lands the kill.
    sim.projectiles.push(super::Projectile {
        x: px + f(40),
        y: py,
        vx: f(100),
        vy: Fixed::ZERO,
        radius: f(12),
        damage: f(200),
        crit: false,
        pierce_left: 0,
        life: f(1),
        from_player: true,
        weapon: None,
        style: super::ProjStyle::Bullet,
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
        ast: super::synergy::AstFlags::EMPTY,
        slot: super::NO_RING_SLOT,
        recurse_depth: 0,
        bounce_left: 0,
        orbit_timer: Fixed::ZERO,
        orbit_angle: Fixed::ZERO,
    });
    let mats_before = sim.player.materials;
    let slot0_before = sim.damage_ledger.slot_total[0];
    let other_before = sim.damage_ledger.other_total;
    sim.update_projectiles(FIXED_DT, AimInput::Free);
    assert_eq!(
        sim.last_hit_slot,
        super::NO_RING_SLOT,
        "non-slot projectile must overwrite stale last_hit_slot"
    );
    sim.reap_enemies();
    assert_eq!(
        sim.damage_ledger.slot_total[0], slot0_before,
        "non-slot projectile damage must not leak into slot 0"
    );
    assert!(
        sim.damage_ledger.other_total > other_before,
        "non-slot projectile damage must be recorded under other_total"
    );
    // KpiBounty bonus on slot 0 must not misfire for a NO_RING_SLOT kill.
    assert_eq!(sim.player.materials, mats_before);
}

#[test]
fn slot_damage_ledger_conserves_totals_across_swap_merge_sell_cast_and_replace() {
    let f = Fixed::from_int;
    let mut sim = Sim::new(cfg(WeaponId::ShortClub));
    assert!(sim.grant_weapon(WeaponId::Missile, 1));
    assert!(sim.grant_weapon(WeaponId::Sweep, 1));
    let s0 = usize::from(sim.weapons[0].ring_slot);
    let s1 = usize::from(sim.weapons[1].ring_slot);
    let s2 = usize::from(sim.weapons[2].ring_slot);
    assert_eq!((s0, s1, s2), (0, 1, 2));

    sim.credit_damage(Some(0), f(100));
    sim.credit_damage(Some(1), f(250));
    sim.credit_damage(Some(2), f(50));
    sim.credit_damage(None, f(30));
    let expected_total = sim.damage_ledger.total_q8();
    assert_eq!(expected_total >> 8, 430);

    // 1. Swap slots 0 <-> 2.
    assert!(sim.swap_ring_slots(0, 2));
    assert_eq!(sim.damage_ledger.slot_total[0] >> 8, 50);
    assert_eq!(sim.damage_ledger.slot_total[2] >> 8, 100);
    assert_eq!(sim.damage_ledger.total_q8(), expected_total);

    // 2. Cascade auto-merge on grant_weapon: granting a matching T1 Missile merges with slot 1.
    assert!(sim.grant_weapon(WeaponId::Missile, 1));
    assert_eq!(
        sim.damage_ledger.total_q8(),
        expected_total,
        "grant_weapon cascade merge must conserve total damage"
    );
    let merged_slot = usize::from(
        sim.weapons
            .iter()
            .find(|w| w.def == WeaponId::Missile && w.tier == 2)
            .unwrap()
            .ring_slot,
    );
    assert_eq!(sim.damage_ledger.slot_total[merged_slot] >> 8, 250);

    // 3. Sell weapon by Vec index (must archive by w.ring_slot, not Vec index).
    sim.phase = Phase::Shop;
    let wand_wi = sim
        .weapons
        .iter()
        .position(|w| w.def == WeaponId::Sweep)
        .unwrap();
    let wand_slot = usize::from(sim.weapons[wand_wi].ring_slot);
    assert!(sim.sell_weapon(wand_wi));
    assert_eq!(sim.damage_ledger.slot_total[wand_slot], 0);
    assert_eq!(sim.damage_ledger.total_q8(), expected_total);

    // 4. Unsafe Cast sacrifices two same-tier weapons and archives both slots into other_total.
    assert!(sim.grant_weapon(WeaponId::ShortArrow, 1));
    let club_slot = usize::from(
        sim.weapons
            .iter()
            .find(|w| w.def == WeaponId::ShortClub)
            .unwrap()
            .ring_slot,
    );
    let arrow_slot = usize::from(
        sim.weapons
            .iter()
            .find(|w| w.def == WeaponId::ShortArrow)
            .unwrap()
            .ring_slot,
    );
    sim.credit_damage(Some(arrow_slot as u8), f(70));
    let total_before_cast = sim.damage_ledger.total_q8();
    assert!(sim.unsafe_cast_weapons(club_slot, arrow_slot));
    assert_eq!(
        sim.damage_ledger.total_q8(),
        total_before_cast,
        "unsafe_cast_weapons must conserve total damage"
    );

    // 5. begin_encounter clears encounter counters while preserving run totals.
    sim.damage_ledger.encounter_time = f(10);
    sim.begin_encounter();
    assert_eq!(sim.damage_ledger.encounter_time, Fixed::ZERO);
    assert_eq!(sim.damage_ledger.slot_encounter, [0; MAX_WEAPONS]);
    assert_eq!(sim.damage_ledger.other_encounter, 0);
    assert_eq!(sim.damage_ledger.total_q8(), total_before_cast);
}

#[test]
fn cross_save_custom_seed_and_daily_produce_identical_floors_and_pedestals() {
    let seed = super::seed::parse_seed_code("K7M2-9P4Q").unwrap();
    let fresh_meta = MetaState::default();
    let mut veteran_meta = MetaState {
        runs: 120,
        wins: 40,
        ..Default::default()
    };
    for i in 0..50 {
        veteran_meta.item_count[i] = 15;
        veteran_meta.item_last_run[i] = 119;
    }
    for w in 0..20 {
        veteran_meta.weapon_count[w] = 12;
        veteran_meta.weapon_last_run[w] = 118;
    }

    let mut a = Sim::new_with_seeded(
        RunConfig {
            character: CharacterId::Allrounder,
            weapon: WeaponId::ShortClub,
            danger: 2,
            seed,
        },
        RunMode::Tower,
        false,
        true,
    );
    let mut b = Sim::new_with_seeded(
        RunConfig {
            character: CharacterId::Allrounder,
            weapon: WeaponId::ShortClub,
            danger: 2,
            seed,
        },
        RunMode::Tower,
        false,
        true,
    );
    a.set_meta(fresh_meta);
    b.set_meta(veteran_meta);

    for floor in 1..=3u8 {
        if floor > 1 {
            a.enter_tower_floor(floor, 0);
            b.enter_tower_floor(floor, 0);
        }
        assert_eq!(
            a.tower.tiles, b.tower.tiles,
            "floor {floor} tiles must match across saves"
        );
        let peds_a: Vec<_> = a
            .world_props
            .pedestals
            .iter()
            .filter(|p| p.active)
            .map(|p| (p.kind, p.price))
            .collect();
        let peds_b: Vec<_> = b
            .world_props
            .pedestals
            .iter()
            .filter(|p| p.active)
            .map(|p| (p.kind, p.price))
            .collect();
        assert_eq!(
            peds_a, peds_b,
            "floor {floor} pedestals must match across saves"
        );
    }

    // Daily Tower challenge also isolates meta_rng and weights across saves.
    let mut da = Sim::new_daily(20_261_225);
    let mut db = Sim::new_daily(20_261_225);
    da.set_meta(fresh_meta);
    db.set_meta(veteran_meta);
    assert_eq!(da.tower.tiles, db.tower.tiles);
    da.enter_shop();
    db.enter_shop();
    let off_a: Vec<_> = da.offers.iter().map(|o| (o.kind, o.price)).collect();
    let off_b: Vec<_> = db.offers.iter().map(|o| (o.kind, o.price)).collect();
    assert_eq!(off_a, off_b, "daily shop offers must match across saves");
}

#[test]
fn meta_v15_cascading_version_and_truncation_guard() {
    let mut meta = MetaState::default();
    let base_hash = meta.hash();
    let empty_bytes = meta.encode();
    assert!(
        empty_bytes[0] < 15,
        "zero rumors_mask must cascade to minimal version, got v{}",
        empty_bytes[0]
    );

    meta.rumors_mask = super::meta::RUMOR_BIT_ANGEL_PANTRY | super::meta::RUMOR_BIT_SHOP_ROBBED;
    assert_eq!(
        meta.hash(),
        base_hash,
        "rumors_mask must not perturb MetaState::hash()"
    );
    let v15 = meta.encode();
    assert_eq!(v15[0], 15);
    assert_eq!(MetaState::decode(&v15), Some(meta));
    assert_eq!(
        MetaState::decode(&v15[..v15.len() - 1]),
        None,
        "1-byte truncated v15 meta must be rejected"
    );
}

#[test]
fn touch_steer_aim_allows_shopkeeper_robbery_and_sets_rumor_bit() {
    let f = Fixed::from_int;
    let mut sim = Sim::new_with_mode(cfg(WeaponId::Missile), RunMode::Tower);
    sim.active.aim_mode = AimMode::Auto;
    let keeper = sim
        .world_props
        .props
        .iter()
        .find(|p| p.active && p.kind == PropKind::Shopkeeper)
        .copied()
        .expect("tower 1F lobby has a Shopkeeper");
    sim.player.x = keeper.x - f(64);
    sim.player.y = keeper.y;
    sim.explicit_aim_shot = true;
    sim.drain_events().for_each(drop);
    for _ in 0..3 {
        sim.projectiles.push(super::Projectile {
            x: keeper.x - f(4),
            y: keeper.y,
            vx: f(200),
            vy: Fixed::ZERO,
            radius: f(10),
            damage: f(25),
            crit: false,
            pierce_left: 0,
            life: f(1),
            from_player: true,
            weapon: Some(WeaponId::Missile),
            style: super::ProjStyle::Bullet,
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
            ast: super::synergy::AstFlags::EMPTY,
            slot: 0,
            recurse_depth: 0,
            bounce_left: 0,
            orbit_timer: Fixed::ZERO,
            orbit_angle: Fixed::ZERO,
        });
        sim.update_projectiles(
            FIXED_DT,
            AimInput::Steer(MoveInput {
                x: Fixed::ONE,
                y: Fixed::ZERO,
            }),
        );
        // Clear the Shopkeeper's 0.45s anti-multishot i-frame before the next shot.
        sim.update_world_props(Fixed::HALF);
    }
    let robbed = sim
        .drain_events()
        .any(|e| matches!(e, SimEvent::ShopRobbed { .. }));
    assert!(robbed, "touch Steer aim must allow robbing the Shopkeeper");
    assert_ne!(
        sim.meta.rumors_mask & super::meta::RUMOR_BIT_SHOP_ROBBED,
        0,
        "Shopkeeper robbery must immediately set RUMOR_BIT_SHOP_ROBBED"
    );
}

#[test]
fn ring_edge_flow_handles_downstream_both_neighbors_single_weapon_and_wraps() {
    use super::{EDGE_MIDDLEWARE, MiddlewareInst};
    use crate::data::MiddlewareId;

    // 1. BothNeighbors middleware at slot #2 (index 1) with ONLY 1 weapon at #1 (index 0):
    //    must take the 1-hop CCW edge (`ccw[1]`), NOT wrap 5 CW slots!
    let mut sim = Sim::new(cfg(WeaponId::ShortClub));
    sim.middlewares[1] = Some(MiddlewareInst {
        id: MiddlewareId::EventLoop, // BothNeighbors
        tier: 1,
    });
    sim.compile_ring();
    let flow = sim.ring_edge_flow();
    assert_eq!(flow.ccw[1] & EDGE_MIDDLEWARE, EDGE_MIDDLEWARE);
    assert_eq!(flow.cw, [0; MAX_WEAPONS]);
    assert!(!sim.ring_wraps_to_first());

    // 2. Downstream middleware at slot #6 (index 5) wraps CW to weapon at #1 (index 0).
    let mut sim_wrap = Sim::new(cfg(WeaponId::ShortClub));
    sim_wrap.middlewares[5] = Some(MiddlewareInst {
        id: MiddlewareId::RecurseProxy, // Downstream
        tier: 1,
    });
    sim_wrap.compile_ring();
    let wrap_flow = sim_wrap.ring_edge_flow();
    assert_eq!(wrap_flow.cw[5] & EDGE_MIDDLEWARE, EDGE_MIDDLEWARE);
    assert!(sim_wrap.ring_wraps_to_first());

    // 3. BothNeighbors middleware at slot #1 (index 0) with weapons at #2 (1) & #6 (5)
    //    lights BOTH `cw[0]` and `ccw[0]` (wrapping #1 -> #6 CCW!).
    let mut sim_both = Sim::new(cfg(WeaponId::ShortClub));
    assert!(sim_both.grant_weapon(WeaponId::Missile, 1));
    assert!(sim_both.swap_ring_slots(0, 5));
    sim_both.middlewares[0] = Some(MiddlewareInst {
        id: MiddlewareId::EventLoop,
        tier: 1,
    });
    sim_both.compile_ring();
    let both_flow = sim_both.ring_edge_flow();
    assert_eq!(both_flow.cw[0] & EDGE_MIDDLEWARE, EDGE_MIDDLEWARE);
    assert_eq!(both_flow.ccw[0] & EDGE_MIDDLEWARE, EDGE_MIDDLEWARE);
    assert!(sim_both.ring_wraps_to_first());
}

#[test]
fn explosive_battery_post_explode_chains_elements_without_crossing_walls() {
    use super::events::ElementReactionKind;

    let f = Fixed::from_int;
    let mut sim = Sim::new_with_mode(cfg(WeaponId::Missile), RunMode::Tower);
    let room = sim.tower.rooms[0];
    let (cx, cy) = room.center_world();
    // Clear existing props in Atrium so our controlled test setup has clean slots.
    for p in &mut sim.world_props.props {
        if p.room_id == room.id {
            p.active = false;
        }
    }
    assert!(sim.spawn_prop(PropKind::ExplosiveBattery, cx, cy, room.id));
    assert!(sim.spawn_prop(PropKind::OilDrum, cx + f(90), cy, room.id));
    assert!(sim.spawn_prop(PropKind::CryoTank, cx - f(90), cy, room.id));
    assert!(sim.spawn_prop(PropKind::CoffeeMachine, cx, cy + f(90), room.id));

    // Place a shielded OilDrum behind a solid wall tile right next to the Atrium wall.
    let wall_c = usize::from(room.x0 + room.w - 1);
    let wall_r = usize::from(room.y0 + room.h / 2);
    sim.tower.set_tile(wall_c, wall_r, TileKind::WallSolid);
    let behind_x = f((wall_c as i32 + 1) * TOWER_TILE + TOWER_TILE / 2);
    let behind_y = f(wall_r as i32 * TOWER_TILE + TOWER_TILE / 2);
    assert!(sim.spawn_prop(PropKind::OilDrum, behind_x, behind_y, room.id));
    let shielded_idx = sim
        .world_props
        .props
        .iter()
        .rposition(|p| p.active && p.kind == PropKind::OilDrum)
        .unwrap();

    // Detonate the central battery directly via fuse expiry.
    let bat_idx = sim
        .world_props
        .props
        .iter()
        .position(|p| p.active && p.kind == PropKind::ExplosiveBattery && p.x == cx && p.y == cy)
        .unwrap();
    sim.world_props.props[bat_idx].timer = Fixed::from_ratio(1, 100);
    sim.drain_events().for_each(drop);
    sim.update_world_props(Fixed::from_ratio(1, 10));

    let events: Vec<_> = sim.drain_events().collect();
    assert!(
        events.iter().any(|e| matches!(
            e,
            SimEvent::SurfaceReaction {
                kind: ElementReactionKind::BurningOil,
                ..
            }
        )),
        "Battery -> OilDrum chain must ignite BurningOil"
    );
    assert!(
        events.iter().any(|e| matches!(
            e,
            SimEvent::SurfaceReaction {
                kind: ElementReactionKind::SteamMist,
                ..
            }
        )),
        "Battery -> CryoTank chain must trigger SteamMist"
    );
    assert!(
        events.iter().any(|e| matches!(
            e,
            SimEvent::SurfaceReaction {
                kind: ElementReactionKind::CoffeeShock,
                ..
            }
        )),
        "Battery -> CoffeeMachine chain must trigger CoffeeShock"
    );
    assert!(
        sim.world_props.props[shielded_idx].active,
        "OilDrum behind WallSolid must never be chain-detonated through solid wall"
    );
}

#[test]
fn first_floor_discovery_clusters_respect_pantry_switch_and_wall_cracked_across_layouts() {
    let f = Fixed::from_int;
    for layout in 0..tower::TOWER_LAYOUT_COUNT {
        for mirror in [false, true] {
            let mut sim = Sim::new_with_mode(cfg(WeaponId::ShortArrow), RunMode::Tower);
            sim.tower = TowerState::generate_with_layout(1, 0, layout as u8, mirror);
            sim.world_props = Default::default();
            sim.populate_tower_floor_props();

            // 1. Secret host room has a WallCracked-reaching ExplosiveBattery within <= 145u.
            let host = sim.tower.rooms[usize::from(sim.tower.secret_host_room)];
            let mut cracked = Vec::new();
            for r_off in 0..host.h {
                for c_off in 0..host.w {
                    let c = usize::from(host.x0 + c_off);
                    let r = usize::from(host.y0 + r_off);
                    if host.rim(c, r) && sim.tower.tile(c, r) == TileKind::WallCracked {
                        cracked.push((
                            f(c as i32 * TOWER_TILE + TOWER_TILE / 2),
                            f(r as i32 * TOWER_TILE + TOWER_TILE / 2),
                        ));
                    }
                }
            }
            assert!(!cracked.is_empty(), "layout {layout} mirror {mirror}");
            let has_guide_bat = sim.world_props.props.iter().any(|p| {
                p.active
                    && p.room_id == host.id
                    && p.kind == PropKind::ExplosiveBattery
                    && cracked.iter().any(|&(wx, wy)| {
                        dist(p.x, p.y, wx, wy) <= f(145)
                            && sim.tower.first_cover(p.x, p.y, wx, wy).is_some_and(|h| {
                                sim.tower.tile(h.col, h.row) == TileKind::WallCracked
                            })
                    })
            });
            assert!(
                has_guide_bat,
                "1F layout {layout} mirror {mirror} missing WallCracked guide battery"
            );

            // 2. CombatPantry switch check is scoped strictly to (cx, cy + 96) and has close coffee.
            if let Some(pantry) = sim
                .tower
                .rooms
                .iter()
                .copied()
                .find(|r| r.active && r.kind == RoomKind::CombatPantry)
            {
                let (cx, cy) = pantry.center_world();
                let (sx, sy) = (cx, cy + f(96));
                let close_coffee = sim.world_props.props.iter().any(|p| {
                    p.active
                        && p.room_id == pantry.id
                        && p.kind == PropKind::CoffeeMachine
                        && dist(p.x, p.y, sx, sy) <= f(120)
                });
                assert!(
                    close_coffee,
                    "1F layout {layout} mirror {mirror} Pantry missing close CoffeeMachine"
                );
                sim.room_task.room = pantry.id;
                sim.room_task.beat = RoomBeat::Circuit;
                for p in &sim.world_props.props {
                    if p.active && p.room_id == pantry.id && p.kind == PropKind::ExplosiveBattery {
                        assert_eq!(
                            sim.is_switch(p),
                            p.x == sx && p.y == sy,
                            "non-switch Pantry battery must never count as Circuit switch"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn tower_facilities_are_indestructible_under_mech_breach_and_guarded_in_combat() {
    let f = Fixed::from_int;
    let mut sim = Sim::new_with_mode(cfg(WeaponId::ShortArrow), RunMode::Tower);
    sim.enter_tower_floor(2, 0);
    let (px, py) = (sim.player.x, sim.player.y);
    assert!(sim.spawn_prop(PropKind::PerformanceRoulette, px + f(40), py, 0));
    let fidx = sim
        .world_props
        .props
        .iter()
        .position(|p| p.active && p.kind == PropKind::PerformanceRoulette)
        .expect("facility spawned");
    let fp = sim.world_props.props[fidx];
    assert!(fp.is_facility());
    assert!(fp.blocks_actor());
    assert!(!fp.destructible());
    assert!(!fp.kind.furnishing());

    // Even with P0 Mech transformation + Root mode + active Dash right on top of the facility,
    // it MUST survive completely intact.
    sim.transformations |= crate::data::TransformTag::HardwareOps.bit();
    sim.active.root_mode_timer = f(5);
    sim.dash.timer = Fixed::HALF;
    sim.player.x = fp.x + f(4);
    sim.player.y = fp.y;
    sim.player.vx = f(100);
    sim.update_world_props(FIXED_DT);
    assert!(sim.world_props.props[fidx].active);

    // Combat guard: spawning an enemy hides near_facility() immediately.
    assert_eq!(sim.near_facility(), Some(fidx));
    sim.spawn_enemy(EnemyId::Swarm, px + f(90), py, false);
    assert_eq!(sim.near_facility(), None);
}

#[test]
fn performance_roulette_guards_1hp_zero_margin_debt_cap_and_upgrades_ring() {
    let f = Fixed::from_int;
    // 1. Standard hero at 1 HP cannot pay vital cost; with full HP can spin twice max.
    let mut sim = Sim::new_with_mode(cfg(WeaponId::ShortArrow), RunMode::Tower);
    sim.enter_tower_floor(2, 0);
    let (px, py) = (sim.player.x, sim.player.y);
    assert!(sim.spawn_prop(PropKind::PerformanceRoulette, px + f(40), py, 0));
    let fidx = sim.near_facility().expect("near roulette");
    sim.player.hp = Fixed::ONE;
    assert!(!sim.performance_roulette_terms(fidx).2);
    assert!(!sim.use_performance_roulette(false));

    // Restore HP, seed SlotDamageLedger on two T1 ShortArrows -> in-place upgrade merges & conserves damage!
    sim.player.hp = sim.player.max_hp;
    assert!(sim.grant_weapon(WeaponId::ShortArrow, 2)); // now has T1 (slot 0) and T2 (slot 1)
    sim.damage_ledger.slot_total[0] = 4096;
    sim.damage_ledger.slot_total[1] = 8192;
    let total_before = sim.damage_ledger.total_q8();
    assert!(sim.upgrade_ring_weapon_in_place());
    assert_eq!(
        sim.damage_ledger.total_q8(),
        total_before,
        "in-place ring weapon upgrade + cascade merge must conserve SlotDamageLedger"
    );

    // 2. ZeroMarginIntern pays 50% max_shield (never free) & respects 89% debt cap.
    let mut zmi = Sim::new_with_seeded(
        RunConfig {
            character: CharacterId::Allrounder,
            weapon: WeaponId::ShortArrow,
            danger: 0,
            seed: 99,
        },
        RunMode::Tower,
        true,
        false,
    );
    zmi.enter_tower_floor(2, 0);
    let (zx, zy) = (zmi.player.x, zmi.player.y);
    assert!(zmi.spawn_prop(PropKind::PerformanceRoulette, zx + f(40), zy, 0));
    let zidx = zmi.near_facility().expect("near zmi roulette");
    zmi.player.shield = Fixed::ZERO;
    assert!(zmi.performance_roulette_terms(zidx).0, "uses_shield");
    assert!(
        !zmi.performance_roulette_terms(zidx).2,
        "blocked at 0 shield"
    );
    zmi.debt.pct = 80;
    assert!(
        !zmi.performance_roulette_terms(zidx).4,
        "ZeroMarginIntern at 80% debt must not exceed 89% cap on +15% spin"
    );
    assert!(!zmi.use_performance_roulette(true));
}

#[test]
fn refactor_terminal_protects_unique_and_incomplete_set_pieces_and_guards_abyss() {
    let f = Fixed::from_int;
    let mut sim = Sim::new_with_mode(cfg(WeaponId::ShortArrow), RunMode::Tower);
    sim.enter_tower_floor(2, 0);
    let (px, py) = (sim.player.x, sim.player.y);
    assert!(sim.spawn_prop(PropKind::RefactorTerminal, px + f(40), py, 0));

    // Only protected relics + 1 incomplete set piece -> NO eligible candidate!
    sim.items.clear();
    sim.grant_item(ItemId::Disclaimer, 4);
    sim.grant_item(ItemId::DropDb, 4);
    sim.grant_item(ItemId::SkyCity, 2);
    sim.grant_item(ItemId::VaultScanner, 1);
    sim.grant_item(ItemId::Yolo, 1); // 1/3 MemeCat -> protected!
    assert_eq!(sim.refactor_candidate(), None);
    assert!(!sim.use_refactor_terminal(false));
    assert!(!sim.use_refactor_terminal(true));

    // Add a generic low-tier passive -> selected cleanly; 0% debt blocks [G], allows [H].
    sim.grant_item(ItemId::LifeStone, 1);
    let cand = sim.refactor_candidate().expect("LifeStone eligible");
    assert_eq!(cand.1, ItemId::LifeStone);
    sim.debt.pct = 0;
    assert!(!sim.use_refactor_terminal(false), "0% debt blocks Cut Debt");
    let dmg_before = sim.upgrade_bonus[Stat::Damage as usize];
    assert!(sim.use_refactor_terminal(true), "Extract succeeds");
    assert_eq!(sim.upgrade_bonus[Stat::Damage as usize], dmg_before + 8);
    assert!(!sim.items.iter().any(|it| it.def == ItemId::LifeStone));
}

#[test]
fn intern_ally_lifecycle_aggro_no_bullet_eat_revive_invuln_rehearse_and_graduation() {
    let f = Fixed::from_int;
    let mut sim = Sim::new_with_mode(cfg(WeaponId::ShortArrow), RunMode::Tower);
    sim.enter_tower_floor(2, 0);
    let (px, py) = (sim.player.x, sim.player.y);
    assert!(sim.spawn_prop(PropKind::InternDesk, px + f(40), py, 0));
    let didx = sim.near_facility().expect("near intern desk");
    assert_eq!(sim.intern_desk_status(didx).1, 0, "first hire is free");
    assert!(sim.use_intern_desk());
    assert!(sim.intern.active && sim.intern.level == 1);

    // Non-boss mob within 140u aggros Intern; Boss NEVER aggros Intern.
    sim.intern.x = px + f(80);
    sim.intern.y = py;
    assert_eq!(
        sim.enemy_target_for(px + f(110), py, false),
        (sim.intern.x, sim.intern.y)
    );
    assert_eq!(
        sim.enemy_target_for(px + f(110), py, true),
        (sim.player.x, sim.player.y)
    );

    // Enemy projectile damages Intern WITHOUT being eaten!
    sim.intern.hurt_cd = Fixed::ZERO;
    let hp_before = sim.intern.hp;
    sim.spawn_enemy_shot(
        sim.intern.x,
        sim.intern.y,
        Fixed::ZERO,
        f(10),
        f(10),
        projectiles::ProjStyle::Orb,
    );
    let projs_before = sim.projectiles.len();
    sim.update_projectiles(FIXED_DT, AimInput::Free);
    assert!(sim.intern.hp < hp_before, "intern took damage");
    assert_eq!(
        sim.projectiles.len(),
        projs_before,
        "intern must NEVER consume enemy bullets"
    );

    // Hotfix Revive grants intern >= 2s hurt_cd protection.
    sim.intern.hurt_cd = Fixed::ZERO;
    sim.phase = Phase::Defeat;
    sim.debt.pct = 20;
    assert!(sim.hotfix_revive());
    assert!(sim.intern.hurt_cd >= f(2));

    // Max-level full-HP Intern refuses to waste 25 materials on another InternDesk.
    sim.intern.level = 3;
    sim.intern.max_hp = intern_max_hp(3);
    sim.intern.hp = sim.intern.max_hp;
    sim.player.materials = 100;
    assert!(sim.spawn_prop(PropKind::InternDesk, px - f(40), py, 0));
    let d2 = sim
        .world_props
        .props
        .iter()
        .rposition(|p| p.active && p.kind == PropKind::InternDesk)
        .unwrap();
    assert!(
        !sim.intern_desk_status(d2).2,
        "maxed full-HP intern blocked"
    );
    assert!(sim.intern_desk_status(d2).3, "already_maxed flag set");

    // BossHall clear graduates intern (+5% AttackSpeed + free pedestal at ey + 110),
    // and entering next floor disbands the graduated intern!
    let aspd_before = sim.upgrade_bonus[Stat::AttackSpeed as usize];
    let boss_ri = 6usize;
    sim.tower.active_combat_room = Some(boss_ri as u8);
    sim.tower.rooms[boss_ri].combat_waves_left = 0;
    sim.enemies.clear();
    sim.update_tower(FIXED_DT);
    assert!(sim.intern.graduated);
    assert_eq!(
        sim.upgrade_bonus[Stat::AttackSpeed as usize],
        aspd_before + 5
    );
    assert!(
        sim.world_props
            .pedestals
            .iter()
            .any(|p| p.active && p.price == 0 && p.room_id == 6)
    );

    // Training floor clears intern; entering next floor disbands graduated intern!
    let mut train = sim.fork_run();
    train.prepare_training_floor();
    assert!(!train.intern.active);

    sim.enter_tower_floor(3, 0);
    assert!(!sim.intern.active, "graduated intern departs on next floor");
}

#[test]
fn knockback_impulse_decays_smoothly_over_multiple_frames_without_wall_clipping() {
    let f = Fixed::from_int;
    let mut sim = Sim::new(cfg(WeaponId::ShortClub));
    sim.enemies.clear();
    sim.player.x = f(400);
    sim.player.y = f(500);
    push_enemy(&mut sim, EnemyId::Chaser, f(500), f(500), f(500));
    sim.enemies[0].state = AiState::Idle;
    let x0 = sim.enemies[0].x;

    // Knockback injects velocity impulse instead of teleporting in 1 frame.
    sim.damage_enemy(
        0,
        f(10),
        false,
        Some(WeaponId::ShortClub),
        f(200),
        Fixed::ZERO,
        Fixed::ZERO,
        0,
        Fixed::ZERO,
        [f(400), f(500)],
        false,
    );
    assert_eq!(sim.enemies[0].x, x0, "knockback must not teleport on hit");
    assert!(sim.enemies[0].kb_vx > f(50));

    // Step across multiple frames: enemy moves smoothly away while kb_vx decays to 0.
    let mut prev_kb = sim.enemies[0].kb_vx;
    let mut frames_moving = 0u32;
    for _ in 0..30 {
        let before_x = sim.enemies[0].x;
        // Neutralize AI chase so we measure pure knockback motion.
        sim.enemies[0].state = AiState::Spawning;
        sim.enemies[0].state_time = Fixed::ZERO;
        sim.update_enemies(FIXED_DT);
        if sim.enemies[0].x > before_x {
            frames_moving += 1;
        }
        assert!(sim.enemies[0].kb_vx <= prev_kb);
        prev_kb = sim.enemies[0].kb_vx;
    }
    assert!(
        frames_moving >= 5,
        "knockback should glide across multiple frames, moved on {frames_moving} frames"
    );
    assert_eq!(sim.enemies[0].kb_vx, Fixed::ZERO);
    assert_eq!(sim.enemies[0].kb_vy, Fixed::ZERO);
    let disp = sim.enemies[0].x - x0;
    assert!(
        disp >= f(8) && disp <= f(16),
        "integrated knockback displacement should match ~12u feel, got {disp:?}"
    );

    // Wall-safety in Tower: high knockback directly into a locked room wall must never clip out.
    let mut t = Sim::new_with_mode(cfg(WeaponId::ShortClub), RunMode::Tower);
    let room = t.tower.rooms[2];
    let (_, ry) = room.center_world();
    let near_wall_x = f((i32::from(room.x0 + room.w) - 1) * TOWER_TILE - 16);
    t.enemies.clear();
    push_enemy(&mut t, EnemyId::Chaser, near_wall_x, ry, f(500));
    t.damage_enemy(
        0,
        f(10),
        false,
        Some(WeaponId::HeavyClub),
        f(300),
        Fixed::ZERO,
        Fixed::ZERO,
        0,
        Fixed::ZERO,
        [near_wall_x - f(40), ry],
        false,
    );
    for _ in 0..25 {
        t.enemies[0].state = AiState::Spawning;
        t.enemies[0].state_time = Fixed::ZERO;
        t.update_enemies(FIXED_DT);
        let e = t.enemies[0];
        assert!(
            t.tower.fits(e.x, e.y, e.radius, e.mobility()),
            "knockback must never push enemy into a wall"
        );
        assert_eq!(t.tower.room_at(e.x, e.y), Some(usize::from(room.id)));
    }
}

#[test]
fn tower_1f_2f_shop_pool_unlocks_and_1f_spawns_early_facility() {
    use crate::data::{ItemPool, item_pool};

    // 1. Classic Wave 1 pool remains untouched (0 middlewares, 0 active artifacts, CoreUtility only).
    let mut classic = Sim::new(cfg(WeaponId::ShortClub));
    classic.enter_shop();
    for _ in 0..80 {
        classic.gen_offers();
        for o in &classic.offers {
            match o.kind {
                OfferKind::Middleware(_, _) | OfferKind::ActiveArtifact(_) => {
                    panic!("Classic Wave 1 must not roll {:?}", o.kind);
                }
                OfferKind::Item(id, _) => assert_eq!(item_pool(id), ItemPool::CoreUtility),
                OfferKind::Weapon(id, _) => {
                    assert!(WeaponId::ALL[..24].contains(&id));
                }
            }
        }
    }

    // 2. Tower 1F unlocks Middlewares, ActiveArtifacts, meme/unlocked weapons & RuleBreakers.
    let mut t1 = Sim::new_with_mode(cfg(WeaponId::ShortClub), RunMode::Tower);
    t1.enter_shop();
    let (mut mw, mut art, mut rb, mut extra_w) = (0usize, 0usize, 0usize, 0usize);
    for _ in 0..160 {
        t1.gen_offers();
        for o in &t1.offers {
            match o.kind {
                OfferKind::Middleware(_, _) => mw += 1,
                OfferKind::ActiveArtifact(_) => art += 1,
                OfferKind::Item(id, _) if item_pool(id) == ItemPool::RuleBreaker => rb += 1,
                OfferKind::Weapon(id, _) if !WeaponId::ALL[..24].contains(&id) => extra_w += 1,
                _ => {}
            }
        }
    }
    assert!(mw > 20, "Tower 1F must roll Middlewares (got {mw})");
    assert!(art > 5, "Tower 1F must roll ActiveArtifacts (got {art})");
    assert!(rb > 15, "Tower 1F must roll RuleBreakers (got {rb})");
    assert!(
        extra_w > 5,
        "Tower 1F must roll unlocked/meme weapons (got {extra_w})"
    );

    // 3. Tower 1F spawns 1 early-friendly facility (InternDesk or PerformanceRoulette, never RefactorTerminal).
    let (mut saw_intern, mut saw_roulette) = (false, false);
    for seed in 0..32u64 {
        let s = Sim::new_with_mode(
            RunConfig {
                seed,
                ..cfg(WeaponId::ShortArrow)
            },
            RunMode::Tower,
        );
        let facilities: Vec<_> = s
            .world_props
            .props
            .iter()
            .filter(|p| p.active && p.is_facility())
            .collect();
        assert_eq!(
            facilities.len(),
            1,
            "1F seed {seed} should place exactly 1 early facility, got {}",
            facilities.len()
        );
        match facilities[0].kind {
            PropKind::InternDesk => saw_intern = true,
            PropKind::PerformanceRoulette => saw_roulette = true,
            other => panic!("1F must not spawn {other:?}"),
        }
    }
    assert!(
        saw_intern && saw_roulette,
        "1F should vary between InternDesk and PerformanceRoulette"
    );
}

#[test]
fn shop_debt_fresh_lock_inflation_cap_and_overdraft_escalation() {
    let mut sim = Sim::new_with_mode(cfg(WeaponId::ShortClub), RunMode::Tower);
    sim.debt.pct = 30;
    assert!(sim.open_tower_workbench());
    assert_eq!(sim.refactorable_debt(), 30);
    assert!(sim.can_refactor_debt());

    // 1F base refactor cost is 30.
    assert_eq!(sim.refactor_debt_cost(), 30);

    // Borrow fresh debt in this shop via overdraft reroll -> escalates 12/18/24/30 and locks fresh debt!
    assert_eq!(sim.overdraft_reroll_debt_cost(), 12);
    assert!(sim.overdraft_reroll());
    assert_eq!(sim.debt.pct, 42);
    assert_eq!(sim.shop_fresh_debt, 12);
    assert_eq!(sim.refactorable_debt(), 30);
    assert_eq!(sim.overdraft_reroll_debt_cost(), 18);

    // 1st refactor pays 30 coins and cuts 20% old debt (leaving 10% old + 12% fresh = 22%).
    sim.player.materials = 500;
    assert!(sim.refactor_debt());
    assert_eq!(sim.debt.pct, 22);
    assert_eq!(sim.refactorable_debt(), 10);
    assert_eq!(sim.shop_refactors_used, 1);

    // 2nd refactor in the same shop costs +50% (45 coins) and is capped to remaining 10% old debt!
    assert_eq!(sim.refactor_debt_cost(), 45);
    let coins_before = sim.player.materials;
    assert!(sim.refactor_debt());
    assert_eq!(sim.player.materials, coins_before - 45);
    assert_eq!(
        sim.debt.pct, 12,
        "fresh debt must NEVER be refactored in the same shop"
    );
    assert_eq!(sim.refactorable_debt(), 0);
    assert!(!sim.can_refactor_debt());
    assert!(!sim.refactor_debt());

    // Closing & reopening the SAME floor's workbench preserves fresh-debt lock & overdraft count!
    assert!(sim.next_wave());
    assert!(sim.open_tower_workbench());
    assert_eq!(sim.shop_fresh_debt, 12);
    assert_eq!(sim.overdraft_reroll_debt_cost(), 18);
    assert!(sim.overdraft_reroll()); // +18 -> 30%
    assert_eq!(sim.overdraft_reroll_debt_cost(), 24);
    assert!(sim.overdraft_reroll()); // +24 -> 54%
    assert_eq!(sim.overdraft_reroll_debt_cost(), 30);
    assert!(sim.overdraft_reroll()); // +30 -> 84%
    assert_eq!(sim.overdraft_reroll_debt_cost(), 30);

    // 4F inflation + Red-Hot (>= 70%) + 2nd-use +50% + max 2 refactors per shop.
    assert!(sim.next_wave());
    sim.enter_tower_floor(4, 0);
    sim.debt.pct = 75;
    assert!(sim.open_tower_workbench());
    assert_eq!(sim.overdraft_reroll_debt_cost(), 12);
    let cost_4f_hot = sim.refactor_debt_cost();
    assert_eq!(cost_4f_hot, 70, "4F inflate(30)=56, +25% red-hot = 70");
    sim.player.materials = 500;
    assert!(sim.refactor_debt());
    assert_eq!(sim.debt.pct, 55);
    let cost_4f_second = sim.refactor_debt_cost();
    assert_eq!(cost_4f_second, 84, "4F inflate(30)=56, 2nd use +50% = 84");
    assert!(sim.refactor_debt());
    assert_eq!(sim.debt.pct, 35);
    assert!(
        !sim.can_refactor_debt() && !sim.refactor_debt(),
        "3rd refactor in same shop must be blocked even with old debt left"
    );
}

#[test]
fn performance_roulette_enforces_hp_above_cost_and_pip_setback_outcome_4() {
    let f = Fixed::from_int;
    let mut sim = Sim::new_with_mode(cfg(WeaponId::ShortArrow), RunMode::Tower);
    sim.enter_tower_floor(2, 0);
    let (px, py) = (sim.player.x, sim.player.y);
    assert!(sim.spawn_prop(PropKind::PerformanceRoulette, px + f(40), py, 0));
    let fidx = sim.near_facility().expect("near roulette");
    let cost = (sim.player.max_hp * Fixed::from_ratio(20, 100)).max(Fixed::ONE);

    // HP <= cost is refused (no 2 HP freeloading!).
    sim.player.hp = cost;
    assert!(!sim.performance_roulette_terms(fidx).2);
    assert!(!sim.use_performance_roulette(false));

    // HP > cost succeeds and deducts real cost.
    sim.player.hp = cost + Fixed::ONE;
    assert!(sim.performance_roulette_terms(fidx).2);
    assert!(sim.use_performance_roulette(false));
    assert_eq!(sim.player.hp, Fixed::ONE);

    // Sweep seeds to verify PIP setback (outcome = 4) pays +10 coins & +12% debt and emits event.
    let mut saw_pip = false;
    for seed in 0..80u64 {
        let mut s = Sim::new_with_mode(
            RunConfig {
                seed,
                ..cfg(WeaponId::ShortArrow)
            },
            RunMode::Tower,
        );
        s.enter_tower_floor(2, 0);
        let (sx, sy) = (s.player.x, s.player.y);
        assert!(s.spawn_prop(PropKind::PerformanceRoulette, sx + f(40), sy, 0));
        s.player.hp = s.player.max_hp;
        s.player.materials = 0;
        s.debt.pct = 0;
        s.drain_events().for_each(drop);
        assert!(s.use_performance_roulette(false));
        let ev = s.drain_events().find(|e| {
            matches!(
                e,
                SimEvent::FacilityUsed {
                    kind: PropKind::PerformanceRoulette,
                    ..
                }
            )
        });
        if let Some(SimEvent::FacilityUsed { outcome: 4, .. }) = ev {
            assert_eq!(s.player.materials, 10);
            assert_eq!(s.debt.pct, 12);
            saw_pip = true;
            break;
        }
    }
    assert!(
        saw_pip,
        "PerformanceRoulette must produce PIP setback outcome = 4"
    );
}

#[test]
fn effective_weapon_stats_integer_melee_ranged_multipellet_and_scaling() {
    let mut sim = Sim::new(cfg(WeaponId::ShortClub));
    let melee = sim.effective_weapon_stats(WeaponId::ShortClub, 1);
    let ranged = sim.effective_weapon_stats(WeaponId::ShortArrow, 1);
    let multi = sim.effective_weapon_stats(WeaponId::MultiArrow, 1);
    let regex = sim.effective_weapon_stats(WeaponId::Regex, 1);

    assert!(melee.is_melee);
    assert_eq!(melee.pellets, 1);
    assert!(melee.dmg_per_hit > 0 && melee.shots_per_sec_tenths > 0 && melee.est_dps > 0);
    assert!(!ranged.is_melee && ranged.range > melee.range);
    assert!(multi.pellets > 1 && multi.est_dps >= multi.dmg_per_hit);
    assert!(regex.est_dps > 0);

    // Boosting Damage%, AttackSpeed%, Range, and ExtraProjectile scales readout accurately.
    sim.upgrade_bonus[Stat::Damage as usize] += 50;
    sim.upgrade_bonus[Stat::AttackSpeed as usize] += 50;
    sim.upgrade_bonus[Stat::Range as usize] += 40;
    sim.grant_item(ItemId::ExtraShot, 1);
    sim.recompute_stats();
    let scaled_ranged = sim.effective_weapon_stats(WeaponId::ShortArrow, 1);
    assert!(scaled_ranged.dmg_per_hit > ranged.dmg_per_hit);
    assert!(scaled_ranged.shots_per_sec_tenths > ranged.shots_per_sec_tenths);
    assert_eq!(scaled_ranged.pellets, ranged.pellets + 1);
    assert!(scaled_ranged.est_dps > ranged.est_dps * 2);
    assert_eq!(scaled_ranged.range, ranged.range + 40);
}

#[test]
fn levelup_dedup_full_ring_merge_and_middleware_checkpoint_roundtrip() {
    let mut sim = Sim::new_with_mode(cfg(WeaponId::ShortClub), RunMode::Tower);
    let mut saw_mw = false;
    for _ in 0..80 {
        sim.gen_choices();
        assert_eq!(sim.choices.len(), 4);
        for i in 0..4 {
            if matches!(sim.choices[i].kind, UpgradeKind::Middleware(_, _)) {
                saw_mw = true;
            }
            for j in (i + 1)..4 {
                let dup = match (sim.choices[i].kind, sim.choices[j].kind) {
                    (UpgradeKind::Stat(a), UpgradeKind::Stat(b)) => a == b,
                    (UpgradeKind::Weapon(a, _), UpgradeKind::Weapon(b, _)) => a == b,
                    (UpgradeKind::Middleware(a, _), UpgradeKind::Middleware(b, _)) => a == b,
                    _ => false,
                };
                assert!(!dup, "duplicate level-up choices found: {:?}", sim.choices);
            }
        }
    }
    assert!(
        saw_mw,
        "Tower 1F level-up should offer UpgradeKind::Middleware"
    );

    // Checkpoint v23 roundtrip with UpgradeKind::Middleware (tag = 2) + choose_upgrade installs it.
    sim.phase = Phase::LevelUp;
    sim.pending_levelups = 1;
    sim.choices.clear();
    sim.choices.push(UpgradeChoice {
        kind: UpgradeKind::Middleware(crate::data::MiddlewareId::ALL[0], 2),
        tier: 2,
        delta: 0,
    });
    let mut bytes = Vec::new();
    assert!(sim.save_checkpoint(&mut bytes));
    let mut loaded = Sim::load_checkpoint(&bytes).expect("v23 checkpoint with Middleware choice");
    assert_eq!(
        loaded.choices[0].kind,
        UpgradeKind::Middleware(crate::data::MiddlewareId::ALL[0], 2)
    );
    assert!(loaded.choose_upgrade(0));
    assert!(
        loaded
            .middlewares
            .iter()
            .flatten()
            .any(|m| m.id == crate::data::MiddlewareId::ALL[0] && m.tier == 2)
    );

    // Full 6-slot ring: picking an offered owned T1 weapon auto-merges it to T2!
    let mut full = Sim::new_with_mode(cfg(WeaponId::ShortClub), RunMode::Tower);
    full.weapons.clear();
    for id in [
        WeaponId::Sweep,
        WeaponId::Thrust,
        WeaponId::Combo,
        WeaponId::Swing,
        WeaponId::ShortArrow,
    ] {
        assert!(full.grant_weapon(id, 1));
    }
    assert!(full.grant_middleware(crate::data::MiddlewareId::ALL[0], 1));
    assert_eq!(full.ring_used(), MAX_WEAPONS);
    full.phase = Phase::LevelUp;
    full.pending_levelups = 1;
    full.choices.clear();
    full.choices.push(UpgradeChoice {
        kind: UpgradeKind::Weapon(WeaponId::Sweep, 1),
        tier: 1,
        delta: 0,
    });
    assert!(full.choose_upgrade(0));
    assert!(
        full.weapons
            .iter()
            .any(|w| w.def == WeaponId::Sweep && w.tier == 2)
    );
}

#[test]
fn vending_shredder_refuses_zero_pedestals_and_secret_room_excludes_equipped_artifact() {
    let f = Fixed::from_int;
    let mut sh = Sim::new_with_mode(cfg(WeaponId::Missile), RunMode::Tower);
    sh.world_props.clear();
    sh.player.materials = 50;
    sh.spawn_prop(
        PropKind::VendingShredder,
        sh.player.x + f(30),
        sh.player.y,
        0,
    );
    // 0 pedestals in room -> hidden prompt & refused with 0 coins charged!
    assert_eq!(sh.near_vending_shredder(), None);
    assert!(!sh.use_vending_shredder());
    assert_eq!(sh.player.materials, 50);

    // Spawn 1 pedestal -> works and charges 20 coins; removing pedestal hides prompt again.
    assert!(sh.spawn_pedestal(
        OfferKind::Item(ItemId::Overclock, 2),
        sh.player.x + f(90),
        sh.player.y,
        0,
        0,
        false,
        false,
    ));
    assert!(sh.near_vending_shredder().is_some());
    assert!(sh.use_vending_shredder());
    assert_eq!(sh.player.materials, 30);
    for p in &mut sh.world_props.pedestals {
        p.active = false;
    }
    assert_eq!(sh.near_vending_shredder(), None);
    assert!(!sh.use_vending_shredder());
    assert_eq!(sh.player.materials, 30);

    // Secret room must NEVER spawn the currently equipped ActiveArtifact.
    for art in crate::data::ActiveArtifactId::ALL {
        for seed in 0..16u64 {
            let mut s = Sim::new_with_mode(
                RunConfig {
                    seed,
                    ..cfg(WeaponId::ShortArrow)
                },
                RunMode::Tower,
            );
            s.equip_active_artifact(art);
            s.enter_tower_floor(2, 0);
            let secret_id = s
                .tower
                .rooms
                .iter()
                .find(|r| r.active && r.kind == RoomKind::Secret)
                .unwrap()
                .id;
            let secret_art = s
                .world_props
                .pedestals
                .iter()
                .find_map(|p| {
                    if p.active && p.room_id == secret_id {
                        if let OfferKind::ActiveArtifact(id) = p.kind {
                            Some(id)
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                })
                .expect("secret room active artifact pedestal");
            assert_ne!(
                secret_art, art,
                "secret room rolled duplicate equipped {art:?}"
            );
        }
    }
}

#[test]
fn daily_tower_room_mechanics_mutators_4f_boss_pool_and_hidden_floor_hints() {
    // 1. Daily Tower restores all room mechanics + room_cue + checkpoint validation.
    let mut daily = Sim::new_daily(20_500);
    assert!(daily.daily_run);
    assert!(daily.daily_mutator().is_some());
    let meeting = *daily
        .tower
        .rooms
        .iter()
        .find(|r| r.active && r.kind == RoomKind::CombatMeeting)
        .unwrap();
    (daily.player.x, daily.player.y) = meeting.center_world();
    daily.update_tower(Fixed::ZERO);
    assert_eq!(daily.room_task.beat, RoomBeat::Speech);
    assert_eq!(daily.room_cue(), Some(RoomCue::Active(RoomBeat::Speech)));
    let mut bytes = Vec::new();
    assert!(daily.save_checkpoint(&mut bytes));
    let loaded = Sim::load_checkpoint(&bytes).expect("daily checkpoint with active room_task");
    assert_eq!(loaded.room_task.beat, RoomBeat::Speech);

    // 2. Deterministic daily_mutator hits all 3 variants across UTC days & is None off-daily.
    let normal = Sim::new_with_mode(cfg(WeaponId::ShortClub), RunMode::Tower);
    assert_eq!(normal.daily_mutator(), None);
    let (mut hl, mut ms, mut sc) = (false, false, false);
    for day in 20_500..20_540u32 {
        let d = Sim::new_daily(day);
        assert_eq!(d.daily_mutator(), Sim::new_daily(day).daily_mutator());
        match d.daily_mutator().unwrap() {
            DailyMutator::HighLeverage => hl = true,
            DailyMutator::MiddlewareSurge => ms = true,
            DailyMutator::SprintCadence => sc = true,
        }
    }
    assert!(
        hl && ms && sc,
        "all 3 DailyMutator variants must occur across days"
    );
    // Verify gameplay effects of each DailyMutator cleanly.
    let day_hl = (20_500..20_540u32)
        .find(|&d| Sim::new_daily(d).daily_mutator() == Some(DailyMutator::HighLeverage))
        .unwrap();
    let mut s_hl = Sim::new_daily(day_hl);
    let mut s_plain = Sim::new_with_mode(s_hl.config, RunMode::Tower);
    s_hl.debt.pct = 40;
    s_plain.debt.pct = 40;
    assert!(s_hl.debt_crit_bonus(false) > s_plain.debt_crit_bonus(false));
    assert!(s_hl.preview_tech_debt(20, true) > s_plain.preview_tech_debt(20, true));

    let day_sc = (20_500..20_540u32)
        .find(|&d| Sim::new_daily(d).daily_mutator() == Some(DailyMutator::SprintCadence))
        .unwrap();
    let mut s_sc = Sim::new_daily(day_sc);
    let mut s_base = Sim::new_with_mode(s_sc.config, RunMode::Tower);
    let mv = MoveInput {
        x: Fixed::ONE,
        y: Fixed::ZERO,
    };
    s_sc.step(FIXED_DT, mv);
    s_base.step(FIXED_DT, mv);
    assert!(s_sc.player.vx > s_base.player.vx);

    // 3. 4F Lap-0 BossHall diversifies by seed while keeping Tyrant highest weight.
    let mut tyrant_count = 0usize;
    let mut distinct = std::collections::HashSet::new();
    for seed in 0..48u64 {
        let mut s = Sim::new_with_mode(
            RunConfig {
                seed,
                ..cfg(WeaponId::Missile)
            },
            RunMode::Tower,
        );
        s.enter_tower_floor(4, 0);
        let boss_ri = s
            .tower
            .rooms
            .iter()
            .position(|r| r.active && r.kind == RoomKind::BossHall)
            .unwrap();
        s.spawn_tower_room_wave(boss_ri);
        let boss_kind = s
            .enemies
            .iter()
            .find(|e| e.kind.def().boss)
            .expect("4F boss spawned")
            .kind;
        if boss_kind == EnemyId::Tyrant {
            tyrant_count += 1;
        }
        distinct.insert(boss_kind);
    }
    assert!(
        distinct.len() >= 3 && (14..48).contains(&tyrant_count),
        "4F Lap-0 boss pool should diversify with Tyrant weighted highest: tyrant={tyrant_count}, distinct={distinct:?}"
    );

    // 4. HiddenFloorHint accurately tracks 5F / 404 / B2 signals.
    let classic = Sim::new(cfg(WeaponId::ShortClub));
    assert_eq!(classic.hidden_floor_hint(), HiddenFloorHint::default());
    let mut h = Sim::new_with_mode(cfg(WeaponId::ShortClub), RunMode::Tower);
    assert_eq!(h.hidden_floor_hint(), HiddenFloorHint::default());
    h.player.materials = 150;
    assert!(h.hidden_floor_hint().floor_5f_ready);
    h.oom_fusions_count = 1;
    assert!(h.hidden_floor_hint().floor_404_primed);
    h.grant_middleware(crate::data::MiddlewareId::ALL[0], 1);
    h.grant_middleware(crate::data::MiddlewareId::ALL[1], 1);
    assert!(h.hidden_floor_hint().floor_b2_primed);
}
