//! Steady-state `step` must not allocate: all pools are pre-reserved and reused.

use mirui::types::Fixed;
use p0nic::data::{CharacterId, ItemId, WeaponId};
use p0nic::sim::{FIXED_DT, ItemInst, RunConfig, Sim, bot_move};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

thread_local! {
    static ALLOC_COUNT: Cell<usize> = const { Cell::new(0) };
}

struct CountingAlloc;

unsafe impl GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOC_COUNT.with(|c| c.set(c.get() + 1));
        unsafe { System.alloc(l) }
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        ALLOC_COUNT.with(|c| c.set(c.get() + 1));
        unsafe { System.alloc_zeroed(l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, new_size: usize) -> *mut u8 {
        ALLOC_COUNT.with(|c| c.set(c.get() + 1));
        unsafe { System.realloc(p, l, new_size) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
}

#[global_allocator]
static GLOBAL: CountingAlloc = CountingAlloc;

#[test]
fn steady_state_step_zero_alloc() {
    let mut sim = Sim::new(RunConfig {
        character: CharacterId::Allrounder,
        weapon: WeaponId::Missile,
        danger: 0,
        seed: 3,
    });
    // Keep the wave running so no menu/phase transition occurs mid-measurement.
    sim.wave_len = Fixed::from_int(100_000);
    // Reserve item capacity so crate pickups during measurement cannot realloc.
    for _ in 0..100 {
        sim.items.push(ItemInst {
            def: ItemId::LifeStone,
            tier: 1,
        });
    }
    // Warm up to a busy steady state: enemies, projectiles and pickups in flight.
    for _ in 0..900 {
        sim.step(FIXED_DT, bot_move(&sim));
        sim.drain_events().for_each(|_| {});
    }
    assert!(!sim.enemies.is_empty(), "expected enemies in steady state");
    let before = ALLOC_COUNT.with(|c| c.get());
    for _ in 0..300 {
        sim.step(FIXED_DT, bot_move(&sim));
        sim.drain_events().for_each(|_| {});
    }
    let after = ALLOC_COUNT.with(|c| c.get());
    assert_eq!(
        after,
        before,
        "steady-state step allocated {} time(s)",
        after - before
    );
}

#[test]
fn sandbox_steady_state_step_zero_alloc() {
    use p0nic::data::MiddlewareId;
    use p0nic::sim::{MetaState, MoveInput};

    let mut sim = Sim::new_sandbox(CharacterId::Ranger, MetaState::default());
    sim.sandbox_set_dummy_count(3);
    sim.sandbox_set_slot_weapon(0, WeaponId::Missile, 4);
    sim.sandbox_set_slot_middleware(1, MiddlewareId::ForkThread, 3);
    sim.sandbox_set_slot_weapon(2, WeaponId::Fireball, 3);
    sim.sandbox_set_slot_middleware(3, MiddlewareId::CryoPipe, 2);
    sim.sandbox_set_slot_weapon(4, WeaponId::ShockArrow, 3);
    sim.sandbox_set_debt(50);

    let idle = MoveInput {
        x: Fixed::ZERO,
        y: Fixed::ZERO,
    };
    // Warm up through >5s (330 ticks) so all 30 buckets have rolled at least once.
    for _ in 0..330 {
        sim.step(FIXED_DT, idle);
        sim.drain_events().for_each(|_| {});
    }
    let snap_before = sim.sandbox_dps();
    assert!(
        snap_before.rolling_5s_dps > 0,
        "expected live sandbox DPS during warmup, got {snap_before:?}"
    );
    let before = ALLOC_COUNT.with(|c| c.get());
    for _ in 0..300 {
        sim.step(FIXED_DT, idle);
        sim.drain_events().for_each(|_| {});
    }
    let after = ALLOC_COUNT.with(|c| c.get());
    assert_eq!(
        after,
        before,
        "sandbox steady-state step allocated {} time(s)",
        after - before
    );
}
