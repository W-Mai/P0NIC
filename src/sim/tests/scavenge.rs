//! Unit tests for the 4-tier Office Prop Scavenge & Telegraphed Ambush system.

use super::*;
use crate::data::{EnemyId, WeaponId};
use crate::sim::{
    HazardKind, MAX_PEDESTALS, MoveInput, PROP_AMBUSH_DELAY, PickupKind, PropKind,
    PropSurpriseKind, RoomKind, RunMode, ScavengeBudget, SimEvent, SurfaceKind, TileKind,
};

fn tower_sim(seed: u64) -> Sim {
    Sim::new_with_mode(
        RunConfig {
            character: CharacterId::Allrounder,
            weapon: WeaponId::Missile,
            danger: 1,
            seed,
        },
        RunMode::Tower,
    )
}

fn classic_sim(seed: u64) -> Sim {
    Sim::new_with_mode(
        RunConfig {
            character: CharacterId::Allrounder,
            weapon: WeaponId::Missile,
            danger: 1,
            seed,
        },
        RunMode::Classic,
    )
}

fn smash_prop(sim: &mut Sim, kind: PropKind, x: Fixed, y: Fixed, room_id: u8) -> Vec<SimEvent> {
    sim.drain_events().for_each(drop);
    assert!(sim.spawn_prop(kind, x, y, room_id));
    let (px, py) = sim
        .world_props
        .props
        .iter()
        .rev()
        .find(|p| p.active && p.kind == kind)
        .map(|p| (p.x, p.y))
        .unwrap();
    let hit = sim.hit_world_prop(px, py, Fixed::from_int(30), Fixed::from_int(500), false);
    assert!(hit, "prop {kind:?} should take damage and shatter");
    sim.drain_events().collect()
}

fn find_room_of_kind(sim: &Sim, kind: RoomKind) -> usize {
    sim.tower
        .rooms
        .iter()
        .position(|r| r.active && r.kind == kind)
        .unwrap_or_else(|| panic!("expected room of kind {kind:?}"))
}

#[test]
fn all_four_tiers_yield_themed_drops_free_pedestals_and_telegraphed_ambushes() {
    let mut sim = tower_sim(2026);
    let combat_ri = find_room_of_kind(&sim, RoomKind::CombatCubicles);
    let (rx, ry) = sim.tower.rooms[combat_ri].center_world();
    sim.player.x = rx;
    sim.player.y = ry;
    sim.tower.current_room = combat_ri as u8;
    sim.world_props.clear();

    // --- Tier 1: Light Clutter ---
    let (mut t1_coins, mut t1_heal, mut t1_ambush) = (0, 0, 0);
    for i in 0..160u32 {
        sim.world_props.scavenge = ScavengeBudget::default();
        sim.pickups.clear();
        sim.hazards.clear();
        let kind = match i % 3 {
            0 => PropKind::TaskChair,
            1 => PropKind::Bollard,
            _ => PropKind::CubiclePartition,
        };
        let evs = smash_prop(&mut sim, kind, rx, ry, combat_ri as u8);
        for ev in evs {
            if let SimEvent::PropSurprise { kind: sk, .. } = ev {
                match sk {
                    PropSurpriseKind::Coins => t1_coins += 1,
                    PropSurpriseKind::Recovery => {
                        t1_heal += 1;
                        assert!(
                            sim.pickups
                                .iter()
                                .any(|p| p.kind == PickupKind::Health && p.value == 4)
                        );
                    }
                    PropSurpriseKind::Ambush => {
                        t1_ambush += 1;
                        let h = sim.hazards.last().expect("ambush hazard");
                        assert!(h.prop_ambush);
                        assert_eq!(h.delay, PROP_AMBUSH_DELAY);
                        assert_eq!(h.total, PROP_AMBUSH_DELAY);
                        assert!(matches!(
                            h.kind,
                            HazardKind::Spawn(EnemyId::Swarm | EnemyId::Todo, false)
                        ));
                        assert!(sim.tower.fits(
                            h.x,
                            h.y,
                            Fixed::from_int(14),
                            crate::sim::Mobility::Ground
                        ));
                    }
                    other => panic!("unexpected Tier 1 surprise {other:?}"),
                }
            }
        }
    }
    assert!(
        t1_coins > 0 && t1_heal > 0 && t1_ambush > 0,
        "Tier 1 must produce coins ({t1_coins}), mini heal ({t1_heal}), and ambush ({t1_ambush})"
    );

    // --- Tier 2: Lounge & Pantry (plus TeaCart Coffee & WaterDispenser Cryo preserved) ---
    let (mut t2_coins, mut t2_heal, mut t2_shield, mut t2_ambush, mut t2_elite) = (0, 0, 0, 0, 0);
    let (mut saw_tea_coffee, mut saw_water_cryo) = (false, false);
    for i in 0..320u32 {
        sim.world_props.scavenge = ScavengeBudget::default();
        sim.world_props.patches = [SurfacePatch::default(); MAX_PATCHES];
        sim.pickups.clear();
        sim.hazards.clear();
        sim.player.shield = Fixed::ZERO;
        let kind = match i % 5 {
            0 => PropKind::Planter,
            1 => PropKind::Couch,
            2 => PropKind::TeaCart,
            3 => PropKind::WaterDispenser,
            _ => PropKind::CoffeeMachine,
        };
        let evs = smash_prop(&mut sim, kind, rx, ry, combat_ri as u8);
        if kind == PropKind::TeaCart
            && sim
                .world_props
                .patches
                .iter()
                .any(|p| p.active && p.kind == SurfaceKind::Coffee)
        {
            saw_tea_coffee = true;
        }
        if kind == PropKind::WaterDispenser
            && sim
                .world_props
                .patches
                .iter()
                .any(|p| p.active && p.kind == SurfaceKind::Cryo)
        {
            saw_water_cryo = true;
        }
        for ev in evs {
            if let SimEvent::PropSurprise { kind: sk, .. } = ev {
                match sk {
                    PropSurpriseKind::Coins => t2_coins += 1,
                    PropSurpriseKind::Recovery => {
                        if sim.player.shield > Fixed::ZERO {
                            t2_shield += 1;
                        } else {
                            t2_heal += 1;
                            assert!(sim.pickups.iter().any(|p| {
                                p.kind == PickupKind::Health && (6..=10).contains(&p.value)
                            }));
                        }
                    }
                    PropSurpriseKind::Ambush | PropSurpriseKind::AmbushElite => {
                        let h = sim.hazards.last().expect("Tier 2 ambush hazard");
                        assert!(h.prop_ambush);
                        assert_eq!(h.delay, PROP_AMBUSH_DELAY);
                        assert!(matches!(
                            h.kind,
                            HazardKind::Spawn(
                                EnemyId::MilkFrog | EnemyId::Capybara | EnemyId::Hakimi,
                                _
                            )
                        ));
                        if sk == PropSurpriseKind::AmbushElite {
                            t2_elite += 1;
                            assert!(matches!(h.kind, HazardKind::Spawn(_, true)));
                        } else {
                            t2_ambush += 1;
                        }
                    }
                    other => panic!("unexpected Tier 2 surprise {other:?}"),
                }
            }
        }
    }
    assert!(saw_tea_coffee && saw_water_cryo);
    assert!(
        t2_coins > 0 && t2_heal > 0 && t2_shield > 0 && t2_ambush > 0 && t2_elite > 0,
        "Tier 2 must hit coins ({t2_coins}), heal ({t2_heal}), shield ({t2_shield}), ambush ({t2_ambush}), elite ({t2_elite})"
    );

    // --- Tier 3: Workstations & Tech (CubicleDesk folded into Tier 3, LootServerBlue core intact) ---
    let (mut t3_coins, mut t3_crate, mut t3_macro, mut t3_rec, mut t3_desk_bug, mut t3_net_bug) =
        (0, 0, 0, 0, 0, 0);
    for i in 0..240u32 {
        sim.world_props.scavenge = ScavengeBudget::default();
        sim.pickups.clear();
        sim.hazards.clear();
        sim.active.macro_slot = None;
        sim.player.shield = if i.is_multiple_of(2) {
            Fixed::ZERO
        } else {
            sim.player.max_shield
        };
        let kind = match i % 4 {
            0 => PropKind::CubicleDesk,
            1 => PropKind::Whiteboard,
            2 => PropKind::CableReel,
            _ => PropKind::LootServerBlue,
        };
        let evs = smash_prop(&mut sim, kind, rx, ry, combat_ri as u8);
        let macro_events = evs
            .iter()
            .filter(|e| matches!(e, SimEvent::MacroGained { .. }))
            .count();
        assert!(
            macro_events <= 1,
            "{kind:?} must never double-grant macro in one break"
        );
        if kind == PropKind::LootServerBlue {
            assert!(
                sim.player.shield >= Fixed::from_int(16),
                "LootServerBlue must preserve its +16 Blue Shield"
            );
        } else if macro_events == 1 {
            t3_macro += 1;
        }
        for ev in evs {
            if let SimEvent::PropSurprise { kind: sk, .. } = ev {
                match sk {
                    PropSurpriseKind::Coins => t3_coins += 1,
                    PropSurpriseKind::GearCrate => {
                        t3_crate += 1;
                        assert!(sim.pickups.iter().any(|p| p.kind == PickupKind::Crate));
                    }
                    PropSurpriseKind::Recovery => t3_rec += 1,
                    PropSurpriseKind::Ambush => {
                        let h = sim.hazards.last().expect("Tier 3 ambush hazard");
                        assert!(h.prop_ambush);
                        assert_eq!(h.delay, PROP_AMBUSH_DELAY);
                        match kind {
                            PropKind::CubicleDesk | PropKind::Whiteboard => {
                                t3_desk_bug += 1;
                                assert!(matches!(
                                    h.kind,
                                    HazardKind::Spawn(
                                        EnemyId::Todo | EnemyId::Ticket | EnemyId::Burrower,
                                        false
                                    )
                                ));
                            }
                            PropKind::CableReel | PropKind::LootServerBlue => {
                                t3_net_bug += 1;
                                assert!(matches!(
                                    h.kind,
                                    HazardKind::Spawn(
                                        EnemyId::Lag | EnemyId::Ping | EnemyId::Leak,
                                        false
                                    )
                                ));
                            }
                            _ => unreachable!(),
                        }
                    }
                    other => panic!("unexpected Tier 3 surprise {other:?}"),
                }
            }
        }
    }
    assert!(
        t3_coins > 0
            && t3_crate > 0
            && t3_macro > 0
            && t3_rec > 0
            && t3_desk_bug > 0
            && t3_net_bug > 0,
        "Tier 3 must hit coins ({t3_coins}), crate ({t3_crate}), macro ({t3_macro}), recovery ({t3_rec}), desk bug ({t3_desk_bug}), net bug ({t3_net_bug})"
    );

    // --- Tier 4: Executive / Heavy Furniture ---
    let (mut t4_jackpot, mut t4_pedestal, mut t4_crate, mut t4_rec, mut t4_ambush, mut t4_elite) =
        (0, 0, 0, 0, 0, 0);
    for i in 0..240u32 {
        sim.world_props.scavenge = ScavengeBudget::default();
        sim.world_props.pedestals = [Pedestal::default(); MAX_PEDESTALS];
        sim.pickups.clear();
        sim.hazards.clear();
        sim.player.shield = Fixed::ZERO;
        let kind = match i % 3 {
            0 => PropKind::Archive,
            1 => PropKind::ConferenceTable,
            _ => PropKind::ReceptionDesk,
        };
        let evs = smash_prop(&mut sim, kind, rx, ry, combat_ri as u8);
        for ev in evs {
            if let SimEvent::PropSurprise { kind: sk, .. } = ev {
                match sk {
                    PropSurpriseKind::Jackpot => {
                        t4_jackpot += 1;
                        let coins: Vec<_> = sim
                            .pickups
                            .iter()
                            .filter(|p| p.kind == PickupKind::Material)
                            .collect();
                        let sum: i32 = coins.iter().map(|p| p.value).sum();
                        assert!((4..=6).contains(&coins.len()));
                        assert!((12..=18).contains(&sum));
                    }
                    PropSurpriseKind::GearPedestal => {
                        t4_pedestal += 1;
                        let ped = sim
                            .world_props
                            .pedestals
                            .iter()
                            .find(|p| p.active)
                            .expect("free 3D pedestal");
                        assert_eq!(ped.price, 0);
                        assert!(!ped.is_vault && !ped.is_angel);
                        assert!(sim.tower.fits(
                            ped.x,
                            ped.y,
                            Fixed::from_int(14),
                            crate::sim::Mobility::Ground
                        ));
                    }
                    PropSurpriseKind::GearCrate => {
                        t4_crate += 1;
                        assert!(sim.pickups.iter().any(|p| p.kind == PickupKind::Crate));
                    }
                    PropSurpriseKind::Recovery => {
                        t4_rec += 1;
                        assert!(
                            sim.pickups
                                .iter()
                                .any(|p| p.kind == PickupKind::Health && p.value == 10)
                        );
                        assert!(sim.player.shield >= Fixed::from_int(6));
                    }
                    PropSurpriseKind::Ambush => {
                        t4_ambush += 1;
                        let h = sim.hazards.last().expect("Tier 4 ambush");
                        assert!(h.prop_ambush);
                        assert_eq!(h.delay, PROP_AMBUSH_DELAY);
                        assert!(matches!(
                            h.kind,
                            HazardKind::Spawn(
                                EnemyId::ZombieProc | EnemyId::OrphanProc | EnemyId::Leak,
                                false
                            )
                        ));
                    }
                    PropSurpriseKind::AmbushElite => {
                        t4_elite += 1;
                        let h = sim.hazards.last().expect("Tier 4 elite ambush");
                        assert!(h.prop_ambush);
                        assert_eq!(h.delay, PROP_AMBUSH_DELAY);
                        assert!(matches!(
                            h.kind,
                            HazardKind::Spawn(
                                EnemyId::MilkFrog | EnemyId::Capybara | EnemyId::ZombieProc,
                                true
                            )
                        ));
                    }
                    other => panic!("unexpected Tier 4 surprise {other:?}"),
                }
            }
        }
    }
    assert!(
        t4_jackpot > 0
            && t4_pedestal > 0
            && t4_crate > 0
            && t4_rec > 0
            && t4_ambush > 0
            && t4_elite > 0,
        "Tier 4 must hit jackpot ({t4_jackpot}), pedestal ({t4_pedestal}), crate ({t4_crate}), rec ({t4_rec}), ambush ({t4_ambush}), elite ({t4_elite})"
    );

    // --- Excluded tactical / elemental props must NEVER emit PropSurprise ---
    for &excluded in &[PropKind::OilDrum, PropKind::CryoTank, PropKind::StonePillar] {
        for _ in 0..30 {
            sim.world_props.scavenge = ScavengeBudget::default();
            let evs = smash_prop(&mut sim, excluded, rx, ry, combat_ri as u8);
            assert!(
                !evs.iter()
                    .any(|e| matches!(e, SimEvent::PropSurprise { .. })),
                "{excluded:?} is excluded from random scavenge"
            );
        }
    }
}

#[test]
fn safe_zones_atrium_vault_secret_never_spawn_ambushes_across_200_props() {
    let mut sim = tower_sim(777);
    let safe_rooms = [
        find_room_of_kind(&sim, RoomKind::Atrium),
        find_room_of_kind(&sim, RoomKind::Vault),
        find_room_of_kind(&sim, RoomKind::Secret),
    ];

    for ri in safe_rooms {
        let (rx, ry) = sim.tower.rooms[ri].center_world();
        sim.player.x = rx;
        sim.player.y = ry;
        sim.tower.current_room = ri as u8;
        sim.world_props.clear();
        sim.hazards.clear();
        sim.enemies.clear();

        let mut benign_drops = 0usize;
        for i in 0..200u32 {
            // Periodically reset non-ambush budgets so benign drops keep firing while
            // verifying ambush stays strictly 0 across all 200 props.
            if i.is_multiple_of(20) {
                sim.world_props.scavenge.materials = 0;
                sim.world_props.scavenge.gear_drops = 0;
                sim.world_props.scavenge.recovery_drops = 0;
                sim.pickups.clear();
                sim.world_props.pedestals = [Pedestal::default(); MAX_PEDESTALS];
            }
            let kind = match i % 4 {
                0 => PropKind::TaskChair,
                1 => PropKind::Couch,
                2 => PropKind::CubicleDesk,
                _ => PropKind::ReceptionDesk,
            };
            let evs = smash_prop(&mut sim, kind, rx, ry, ri as u8);
            for ev in evs {
                if let SimEvent::PropSurprise { kind: sk, .. } = ev {
                    assert!(
                        !matches!(sk, PropSurpriseKind::Ambush | PropSurpriseKind::AmbushElite),
                        "safe room {:?} must NEVER emit ambush",
                        sim.tower.rooms[ri].kind
                    );
                    benign_drops += 1;
                }
            }
        }
        assert_eq!(sim.world_props.scavenge.ambushes, 0);
        assert!(sim.hazards.iter().all(|h| !h.prop_ambush));
        assert!(
            benign_drops > 0,
            "safe room {:?} should still allow benign drops",
            sim.tower.rooms[ri].kind
        );
    }
}

#[test]
fn anti_farm_caps_strictly_respected_over_200_props_in_tower_and_classic() {
    // 1. Tower 1F hard caps: materials <= 42, gear_drops <= 1, recovery_drops <= 3, ambushes <= 3.
    let mut sim = tower_sim(999);
    let combat_ri = find_room_of_kind(&sim, RoomKind::CombatCubicles);
    let (rx, ry) = sim.tower.rooms[combat_ri].center_world();
    sim.player.x = rx;
    sim.player.y = ry;
    sim.tower.current_room = combat_ri as u8;
    sim.world_props.clear();
    sim.player.hp = sim.player.max_hp / 2;

    let mut total_mat_spawned = 0i32;
    let mut total_gear_spawned = 0u32;
    let mut total_ambush_spawned = 0u32;
    for i in 0..200u32 {
        let kind = match i % 4 {
            0 => PropKind::ReceptionDesk,
            1 => PropKind::Archive,
            2 => PropKind::Couch,
            _ => PropKind::CubicleDesk,
        };
        sim.pickups.clear();
        sim.hazards.clear();
        sim.world_props.pedestals = [Pedestal::default(); MAX_PEDESTALS];
        let _ = smash_prop(&mut sim, kind, rx, ry, combat_ri as u8);
        total_mat_spawned += sim
            .pickups
            .iter()
            .filter(|p| p.kind == PickupKind::Material)
            .map(|p| p.value)
            .sum::<i32>();
        total_gear_spawned += sim
            .pickups
            .iter()
            .filter(|p| p.kind == PickupKind::Crate)
            .count() as u32
            + sim
                .world_props
                .pedestals
                .iter()
                .filter(|p| p.active)
                .count() as u32;
        total_ambush_spawned += sim.hazards.iter().filter(|h| h.prop_ambush).count() as u32;
    }
    let b1 = sim.world_props.scavenge;
    assert!(
        b1.materials <= 42,
        "1F materials cap exceeded: {}",
        b1.materials
    );
    assert_eq!(total_mat_spawned, i32::from(b1.materials));
    assert!(
        b1.gear_drops <= 1,
        "1F gear_drops cap exceeded: {}",
        b1.gear_drops
    );
    assert_eq!(total_gear_spawned, u32::from(b1.gear_drops));
    assert!(
        b1.recovery_drops <= 3,
        "1F recovery cap exceeded: {}",
        b1.recovery_drops
    );
    assert!(b1.ambushes <= 3, "1F ambush cap exceeded: {}", b1.ambushes);
    assert_eq!(total_ambush_spawned, u32::from(b1.ambushes));

    // 2. Tower 3F resets scavenge budget on floor entry and raises caps (materials <= 54, gear <= 2).
    sim.enter_tower_floor(3, 0);
    assert_eq!(sim.world_props.scavenge, ScavengeBudget::default());
    let combat_ri3 = find_room_of_kind(&sim, RoomKind::CombatCubicles);
    let (rx3, ry3) = sim.tower.rooms[combat_ri3].center_world();
    sim.player.x = rx3;
    sim.player.y = ry3;
    sim.tower.current_room = combat_ri3 as u8;
    for i in 0..200u32 {
        sim.pickups.clear();
        sim.hazards.clear();
        sim.world_props.pedestals = [Pedestal::default(); MAX_PEDESTALS];
        let kind = if i.is_multiple_of(2) {
            PropKind::ConferenceTable
        } else {
            PropKind::Archive
        };
        let _ = smash_prop(&mut sim, kind, rx3, ry3, combat_ri3 as u8);
    }
    let b3 = sim.world_props.scavenge;
    assert!(b3.materials <= 54);
    assert!(b3.gear_drops <= 2);
    assert!(b3.recovery_drops <= 3);
    assert!(b3.ambushes <= 3);

    // 3. Classic Wave 1 (gear_drops == 0) vs Wave 2 (gear_drops <= 1), materials <= 18, recovery <= 2, ambushes <= 2.
    let mut c = classic_sim(314);
    c.world_props.clear();
    let (cx, cy) = (c.player.x, c.player.y);
    for _ in 0..200 {
        c.pickups.clear();
        c.hazards.clear();
        c.world_props.pedestals = [Pedestal::default(); MAX_PEDESTALS];
        let _ = smash_prop(&mut c, PropKind::ReceptionDesk, cx, cy, 0);
    }
    assert_eq!(c.world_props.scavenge.gear_drops, 0);
    assert!(c.world_props.scavenge.materials <= 18);
    assert!(c.world_props.scavenge.recovery_drops <= 2);
    assert!(c.world_props.scavenge.ambushes <= 2);

    c.wave = 2;
    c.wave_time = Fixed::ZERO;
    c.world_props.clear();
    for _ in 0..200 {
        c.pickups.clear();
        c.hazards.clear();
        c.world_props.pedestals = [Pedestal::default(); MAX_PEDESTALS];
        let _ = smash_prop(&mut c, PropKind::ReceptionDesk, cx, cy, 0);
    }
    assert!(c.world_props.scavenge.gear_drops <= 1);
    assert!(c.world_props.scavenge.materials <= 18);
    assert!(c.world_props.scavenge.recovery_drops <= 2);
    assert!(c.world_props.scavenge.ambushes <= 2);

    // 4. Classic final 4 seconds of a wave: NEVER spawn ambushes!
    c.world_props.clear();
    c.hazards.clear();
    c.wave_time = c.wave_len - Fixed::from_int(3);
    for _ in 0..100 {
        let _ = smash_prop(&mut c, PropKind::ReceptionDesk, cx, cy, 0);
    }
    assert_eq!(c.world_props.scavenge.ambushes, 0);
    assert!(c.hazards.iter().all(|h| !h.prop_ambush));
}

#[test]
fn cleared_room_ambush_never_relocks_doors_and_grants_kill_bounty() {
    let mut sim = tower_sim(1337);
    let ri = find_room_of_kind(&sim, RoomKind::CombatPantry);
    let (rx, ry) = sim.tower.rooms[ri].center_world();
    sim.tower.rooms[ri].entered = true;
    sim.tower.rooms[ri].cleared = true;
    sim.tower.rooms[ri].combat_waves_left = 0;
    sim.tower.active_combat_room = None;
    sim.tower.set_room_doors_locked(ri, false);
    sim.tower.rooms_cleared_count = 3;
    sim.tower.current_room = ri as u8;
    sim.player.x = rx;
    sim.player.y = ry;
    sim.world_props.clear();
    sim.enemies.clear();
    sim.hazards.clear();
    sim.pickups.clear();

    // Queue both a normal prop ambush and a Paid Slacker Elite prop ambush in the cleared room.
    sim.add_hazard(Hazard {
        x: rx - Fixed::from_int(40),
        y: ry,
        radius: Fixed::from_int(18),
        delay: PROP_AMBUSH_DELAY,
        total: PROP_AMBUSH_DELAY,
        damage: Fixed::ZERO,
        kind: HazardKind::Spawn(EnemyId::MilkFrog, false),
        sky: None,
        palm: false,
        prop_ambush: true,
    });
    sim.add_hazard(Hazard {
        x: rx + Fixed::from_int(40),
        y: ry,
        radius: Fixed::from_int(22),
        delay: PROP_AMBUSH_DELAY,
        total: PROP_AMBUSH_DELAY,
        damage: Fixed::ZERO,
        kind: HazardKind::Spawn(EnemyId::Capybara, true),
        sky: None,
        palm: false,
        prop_ambush: true,
    });

    // Step 0.50s (30 ticks) so both 0.45s telegraphs resolve into live prop-ambush enemies.
    let still = MoveInput {
        x: Fixed::ZERO,
        y: Fixed::ZERO,
    };
    sim.weapons.clear();
    for _ in 0..30 {
        sim.step(FIXED_DT, still);
    }

    assert_eq!(sim.tower.active_combat_room, None);
    assert!(
        !sim.tower.tiles.contains(&(TileKind::DoorLaser as u8)),
        "cleared-room ambush must NEVER re-lock doors"
    );
    assert_eq!(sim.enemies.len(), 2);
    assert!(sim.enemies.iter().all(|e| e.prop_ambush));

    // Confirm Elevator usability stays completely unaffected even with ambush critters alive.
    sim.tower.elevator_ready = true;
    sim.tower.elevator_x = rx;
    sim.tower.elevator_y = ry;
    assert!(sim.near_elevator());

    // Kill the normal ambush critter -> drops 2 bonus coins (value = 3 each) without re-clearing room.
    sim.pickups.clear();
    let normal_idx = sim.enemies.iter().position(|e| !e.elite).unwrap();
    sim.enemies[normal_idx].hp = Fixed::ZERO;
    sim.reap_enemies();
    assert_eq!(sim.tower.active_combat_room, None);
    assert_eq!(sim.tower.rooms_cleared_count, 3);
    let bonus_3s = sim
        .pickups
        .iter()
        .filter(|p| p.kind == PickupKind::Material && p.value == 3)
        .count();
    assert!(
        bonus_3s >= 2,
        "normal prop-ambush kill must drop 2 bonus 3-material coins (got {bonus_3s})"
    );

    // Kill the Paid Slacker Elite -> guarantees 1 Crate + 3 bonus 4-material coins + GearCrate burst!
    sim.pickups.clear();
    sim.drain_events().for_each(drop);
    let elite_idx = sim.enemies.iter().position(|e| e.elite).unwrap();
    sim.enemies[elite_idx].hp = Fixed::ZERO;
    sim.reap_enemies();
    let crates = sim
        .pickups
        .iter()
        .filter(|p| p.kind == PickupKind::Crate)
        .count();
    let bonus_4s = sim
        .pickups
        .iter()
        .filter(|p| p.kind == PickupKind::Material && p.value == 4)
        .count();
    assert!(
        crates >= 1,
        "Paid Slacker Elite kill must guarantee at least 1 Crate"
    );
    assert!(
        bonus_4s >= 3,
        "Paid Slacker Elite kill must drop 3 bonus 4-material coins (got {bonus_4s})"
    );
    assert!(sim.drain_events().any(|e| matches!(
        e,
        SimEvent::PropSurprise {
            kind: PropSurpriseKind::GearCrate,
            ..
        }
    )));
    assert_eq!(sim.tower.active_combat_room, None);
    assert_eq!(sim.tower.rooms_cleared_count, 3);
}

#[test]
fn free_pedestal_falls_back_to_crate_when_pedestal_pool_full() {
    let mut sim = tower_sim(4040);
    let ri = find_room_of_kind(&sim, RoomKind::CombatCubicles);
    let (rx, ry) = sim.tower.rooms[ri].center_world();
    sim.player.x = rx;
    sim.player.y = ry;
    sim.tower.current_room = ri as u8;
    sim.world_props.clear();
    for _ in 0..MAX_PEDESTALS {
        assert!(sim.spawn_pedestal(
            OfferKind::Item(ItemId::LifeStone, 1),
            rx,
            ry,
            0,
            ri as u8,
            false,
            false
        ));
    }

    let mut fell_back_to_crate = false;
    for _ in 0..120 {
        sim.pickups.clear();
        let evs = smash_prop(&mut sim, PropKind::ReceptionDesk, rx, ry, ri as u8);
        if evs.iter().any(|e| {
            matches!(
                e,
                SimEvent::PropSurprise {
                    kind: PropSurpriseKind::GearCrate,
                    ..
                }
            )
        }) {
            assert!(sim.pickups.iter().any(|p| p.kind == PickupKind::Crate));
            fell_back_to_crate = true;
            break;
        }
    }
    assert!(
        fell_back_to_crate,
        "when all 16 pedestal slots are occupied, Tier 4 gear drop must fall back to Crate"
    );
}
