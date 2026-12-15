use super::*;
use crate::data::MiddlewareId;

fn market() -> Sim {
    let mut s = Sim::new(cfg(WeaponId::Missile));
    for id in [
        WeaponId::FireStrike,
        WeaponId::HeavyClub,
        WeaponId::IceShard,
        WeaponId::Sweep,
        WeaponId::Swing,
    ] {
        assert!(s.grant_weapon(id, 1));
    }
    s.compile_ring();
    s.phase = Phase::Shop;
    s.player.materials = 342;
    s.offers.push(Offer {
        kind: OfferKind::Weapon(WeaponId::MultiArrow, 2),
        price: 58,
        locked: true,
        sold: false,
    });
    s
}

#[test]
fn closed_loop_and_consumed_charges_are_different() {
    let mut s = market();
    // Four live links regardless of the position of the thermal receiver.
    s.grant_item(ItemId::Overclock, 1);
    s.compile_ring();
    assert!(s.ring_closed_loop && s.transfer(1).heat);
    for _ in 0..3 {
        s.emit_ring_signal(1, SignalKind::Ignite);
    }
    assert!(s.last_transfer(1).is_none());
    assert!(s.spend_charges(2).1);
    assert!(!s.spend_charges(2).1);
    assert_eq!(s.last_transfer(1).unwrap().heat, 1);
    s.weapons[2].cooldown = Fixed::ONE;
    s.emit_ring_signal(1, SignalKind::Crit);
    s.emit_ring_signal(1, SignalKind::Crit);
    assert_eq!(s.last_transfer(1).unwrap().crit, 1);
    s.loadout.stance = Stance::Orbit;
    let mut save = vec![];
    assert!(s.save_checkpoint(&mut save));
    let mut copy = Sim::load_checkpoint(&save).unwrap();
    assert_eq!(copy.loadout, s.loadout);
    assert!(copy.swap_ring_slots(2, 3));
    assert!(copy.ring_closed_loop);
    assert!(!copy.transfer(1).heat);
    assert!(copy.last_transfer(1).is_none());
    assert!(copy.swap_ring_slots(2, 3));
    assert_eq!(copy.last_transfer(1).unwrap().heat, 1);
    assert!(copy.next_wave());
    assert!(copy.last_transfer(1).is_none());
}

#[test]
fn exchange_is_atomic_can_keep_loop_or_heat_and_cannot_spend_twice() {
    let mut s = market();
    let mut before = vec![];
    assert!(s.save_checkpoint(&mut before));
    for slot in 0..6 {
        let next = s.try_purchase(0, Some(slot)).unwrap();
        assert!(next.offers[0].sold);
        assert_eq!(next.ring_used(), 6);
        assert_eq!(
            next.player.materials,
            342 + s.ring_slot_sell_value(slot) - 58
        );
        assert_eq!(next.transfer(1).heat, slot != 1 && slot != 2);
        assert!(next.try_purchase(0, Some(slot)).is_none());
        assert!(
            next.enemies.capacity() >= MAX_ENEMIES
                && next.projectiles.capacity() >= MAX_PROJECTILES
        );
    }
    assert!(s.try_purchase(0, None).is_none());
    let mut after = vec![];
    assert!(s.save_checkpoint(&mut after));
    assert_eq!(before, after);
    s.offers[0].price = 800;
    s.debt.pct = 100;
    assert!(s.try_purchase(0, Some(1)).is_none());
    assert_eq!(s.player.materials, 342);
    s.debt.pct = 0;
    assert_eq!(s.try_purchase(0, Some(0)).unwrap().debt.pct, 18);
    assert_eq!(s.debt.pct, 0);
}

#[test]
fn last_weapon_can_only_be_exchanged_for_a_weapon() {
    let mut s = Sim::new(cfg(WeaponId::FireArrow));
    for &id in &MiddlewareId::ALL[..5] {
        assert!(s.grant_middleware(id, 1));
    }
    s.phase = Phase::Shop;
    s.player.materials = 900;
    s.offers.push(Offer {
        kind: OfferKind::Middleware(MiddlewareId::CritCompiler, 1),
        price: 80,
        locked: false,
        sold: false,
    });
    assert!(s.try_purchase(0, Some(0)).is_none());
    assert!(s.try_purchase(0, Some(1)).is_some());
    s.offers[0].kind = OfferKind::Weapon(WeaponId::ShortClub, 1);
    let next = s.try_purchase(0, Some(0)).unwrap();
    assert_eq!(next.weapons.len(), 1);
    assert_eq!(next.weapons[0].def, WeaponId::ShortClub);
    assert_eq!(s.weapons[0].def, WeaponId::FireArrow);
}

#[test]
fn flashover_collects_burn_only_once_during_dash() {
    let mut s = Sim::new(cfg(WeaponId::FireStrike));
    assert!(s.supports_stance(Stance::Flashover));
    assert!(!s.supports_stance(Stance::Orbit));
    let (x, y) = (s.player.x, s.player.y);
    let hp = Fixed::from_int(100);
    push_enemy(&mut s, EnemyId::Chaser, x, y, hp);
    s.enemies[0].burn = Fixed::from_int(2);
    s.enemies[0].burn_dps = Fixed::from_int(4);
    s.loadout.stance = Stance::Flashover;
    s.flashover();
    assert_eq!(s.enemies[0].hp, hp);
    s.dash.timer = Fixed::HALF;
    s.flashover();
    let remaining = s.enemies[0].hp;
    assert!(remaining < hp && s.enemies[0].burn == Fixed::ZERO);
    s.flashover();
    assert_eq!(s.enemies[0].hp, remaining);
    s.daily_run = true;
    assert!(!s.supports_stance(Stance::Flashover));
}

fn dual_transfer() -> Sim {
    let mut s = Sim::new(cfg(WeaponId::ShortArrow));
    assert!(s.grant_weapon(WeaponId::ShockArrow, 2));
    assert!(s.grant_middleware(MiddlewareId::FlameBarrel, 2));
    assert!(s.grant_weapon(WeaponId::LongArrow, 2));
    assert!(s.grant_weapon(WeaponId::Fireball, 2));
    assert!(s.grant_middleware(MiddlewareId::EspressoPump, 2));
    s.compile_ring();
    s
}

#[test]
fn only_compatible_neighbors_count_and_legacy_links_are_repaired() {
    let mut s = dual_transfer();
    assert!(s.transfer(0).shock && s.transfer(3).heat);
    assert_eq!(s.ring_link_count, 4);
    assert!(s.ring_closed_loop);
    let fast = s.compiled_ring[0].cd_mult;
    assert!(s.swap_ring_slots(1, 4));
    assert!(!s.transfer(0).shock && !s.transfer(3).heat);
    assert_eq!(s.ring_link_count, 2);
    assert!(!s.ring_closed_loop);
    assert!(s.compiled_ring[0].cd_mult > fast);
    let disconnected = s.compiled_ring;
    // A v0.13 run could carry both a bogus indicator and a cooldown bonus.
    s.ring_link_count = 5;
    s.ring_closed_loop = true;
    s.compiled_ring[0].cd_mult = fast;
    s.compiled_ring[0].linked_next = true;
    s.weapons[0].cooldown = Fixed::HALF;
    s.ring_hot_cache[3] = Fixed::ONE;
    let mut bytes = Vec::new();
    assert!(s.save_checkpoint(&mut bytes));
    let mut restored = Sim::load_checkpoint(&bytes).unwrap();
    assert_eq!(restored.compiled_ring, disconnected);
    assert_eq!(restored.ring_link_count, 2);
    assert!(!restored.ring_closed_loop);
    assert_eq!(restored.weapons[0].cooldown, Fixed::HALF);
    assert_eq!(restored.ring_hot_cache[3], Fixed::ONE);
    assert!(restored.swap_ring_slots(1, 4));
    assert_eq!(restored.compiled_ring[0].cd_mult, fast);
}

#[test]
fn the_consumed_signal_belongs_to_the_shot_not_to_the_whole_loadout() {
    let mut s = dual_transfer();
    let (x, y) = (s.player.x + Fixed::from_int(84), s.player.y);
    push_enemy(&mut s, EnemyId::Golem, x, y, Fixed::from_int(2000));
    s.boss_uid = Some(s.enemies[0].uid);
    s.emit_ring_signal(0, SignalKind::Wet);
    s.emit_ring_signal(3, SignalKind::Ignite);
    for w in &mut s.weapons {
        w.cooldown = Fixed::ZERO;
    }
    s.update_weapons(FIXED_DT, AimInput::Free);
    assert_eq!(s.last_transfer(0).unwrap().shock, 1);
    assert_eq!(s.last_transfer(3).unwrap().heat, 1);
    let mut bytes = vec![];
    assert!(s.save_checkpoint(&mut bytes));
    let mut s = Sim::load_checkpoint(&bytes).unwrap();
    assert!(s.swap_ring_slots(1, 4));
    for slot in [0, 1, 3, 4] {
        let p = s.projectiles.iter().find(|p| p.slot == slot).unwrap();
        assert_eq!(p.ast.contains(AstFlags::RELAY), matches!(slot, 1 | 4));
    }
    assert!(
        !s.compiled_ring
            .iter()
            .any(|c| c.flags.contains(AstFlags::RELAY))
    );
    s.projectiles.clear();
    for w in &mut s.weapons {
        w.cooldown = Fixed::ZERO;
    }
    s.update_weapons(FIXED_DT, AimInput::Free);
    assert!(!s.projectiles.is_empty());
    assert!(
        !s.projectiles
            .iter()
            .any(|p| p.ast.contains(AstFlags::RELAY))
    );
}
