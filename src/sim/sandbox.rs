//! Zero-save-pollution 6-Ring Staging Sandbox (immortal Tank dummies + 30-bucket 5s DPS).

use crate::data::{CharacterId, MiddlewareId, WeaponId};

use super::{MAX_WEAPONS, MetaState, RunConfig, Sim};

pub const SANDBOX_BUCKETS: usize = 30;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SandboxDpsSnapshot {
    pub active: bool,
    pub dummy_count: u8,
    pub rolling_5s_dps: u32,
    pub peak_5s_dps: u32,
    pub slot_5s_dps: [u32; MAX_WEAPONS],
    pub debt_pct: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SandboxState {
    pub active: bool,
    pub dummy_count: u8,
    pub buckets_total: [u64; SANDBOX_BUCKETS],
    pub buckets_slot: [[u64; MAX_WEAPONS]; SANDBOX_BUCKETS],
    pub bucket_idx: u8,
    pub bucket_ticks: u8,
    pub elapsed_buckets: u8,
    pub peak_5s_dps: u32,
}

impl Default for SandboxState {
    fn default() -> Self {
        Self {
            active: false,
            dummy_count: 1,
            buckets_total: [0; SANDBOX_BUCKETS],
            buckets_slot: [[0; MAX_WEAPONS]; SANDBOX_BUCKETS],
            bucket_idx: 0,
            bucket_ticks: 0,
            elapsed_buckets: 0,
            peak_5s_dps: 0,
        }
    }
}

impl Sim {
    pub fn new_sandbox(character: CharacterId, meta: MetaState) -> Self {
        let mut sim = Self::new(RunConfig {
            character,
            weapon: character.def().start_weapons[0],
            danger: 0,
            seed: 0x5A4D_B0C5,
        });
        sim.meta = meta;
        sim.meta_start = meta;
        sim.sandbox.active = true;
        sim
    }

    pub fn sandbox_set_dummy_count(&mut self, count: u8) {
        self.sandbox.dummy_count = count.clamp(1, 3);
    }

    pub fn sandbox_set_debt(&mut self, _pct: u8) {}

    pub fn sandbox_set_slot_weapon(&mut self, _slot: usize, _id: WeaponId, _tier: u8) {}

    pub fn sandbox_set_slot_middleware(&mut self, _slot: usize, _id: MiddlewareId, _tier: u8) {}

    pub fn sandbox_clear_slot(&mut self, _slot: usize) {}

    pub fn sandbox_reset_dps(&mut self) {
        self.sandbox.buckets_total = [0; SANDBOX_BUCKETS];
        self.sandbox.buckets_slot = [[0; MAX_WEAPONS]; SANDBOX_BUCKETS];
        self.sandbox.bucket_idx = 0;
        self.sandbox.bucket_ticks = 0;
        self.sandbox.elapsed_buckets = 0;
        self.sandbox.peak_5s_dps = 0;
    }

    pub fn sandbox_dps(&self) -> SandboxDpsSnapshot {
        SandboxDpsSnapshot {
            active: self.sandbox.active,
            dummy_count: self.sandbox.dummy_count,
            rolling_5s_dps: 0,
            peak_5s_dps: self.sandbox.peak_5s_dps,
            slot_5s_dps: [0; MAX_WEAPONS],
            debt_pct: self.debt.pct,
        }
    }
}
