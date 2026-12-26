//! Lightweight 36-mote zero-alloc per-floor ambient particle system.

use mirui::prelude::*;

pub const AMBIENT_MOTES: usize = 36;

#[derive(Clone, Copy, Default)]
pub struct Atmosphere {
    biome: u8,
    rng: u32,
}

impl Atmosphere {
    pub fn new() -> Self {
        Self {
            biome: 0,
            rng: 0x18A7_5F13,
        }
    }

    pub fn tick(&mut self, _dt_ms: u32, biome: u8, _center_x: Fixed, _center_y: Fixed) {
        self.biome = biome;
        self.rng = self.rng.wrapping_add(1);
    }

    pub fn reset(&mut self) {
        self.biome = 0;
    }
}
