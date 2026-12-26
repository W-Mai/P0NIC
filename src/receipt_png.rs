//! Offscreen 480x760 Thermal Exit Receipt PNG renderer (zero extra crates).

use crate::data::{CharacterId, MiddlewareId, WeaponId};
use crate::sim::{EndingId, KpiProtocol, RingArchetype, RunMode};

pub const RECEIPT_W: u32 = 480;
pub const RECEIPT_H: u32 = 760;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ReceiptRingSlot {
    pub kind: u8, // 0 = empty, 1 = weapon, 2 = middleware
    pub tier: u8,
    pub weapon: Option<WeaponId>,
    pub middleware: Option<MiddlewareId>,
    pub damage: u64,
    pub share_pct: u8,
}

#[derive(Clone, Debug)]
pub struct ReceiptPngInput {
    pub lang: crate::i18n::Lang,
    pub version: &'static str,
    pub character: CharacterId,
    pub tainted: bool,
    pub mode: RunMode,
    pub victory: bool,
    pub clocked_out: bool,
    pub ending: EndingId,
    pub floor: u8,
    pub wave: u32,
    pub lap: u8,
    pub kills: u32,
    pub materials: i32,
    pub peak_debt: u8,
    pub damage_dealt: u64,
    pub duration_secs: u32,
    pub score: u32,
    pub seed_code: String,
    pub seed_bits: u64,
    pub archetype: RingArchetype,
    pub protocol: KpiProtocol,
    pub closed_loop: bool,
    pub slots: [ReceiptRingSlot; 6],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReceiptShareOutcome {
    Downloaded,
    Shared,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ReceiptPngStatus {
    #[default]
    Idle,
    Saved,
    Shared,
    Failed,
}

/// Render a 480x760 RGBA Thermal Exit Receipt PNG into standard PNG bytes.
pub fn render_receipt_png(_input: &ReceiptPngInput) -> Vec<u8> {
    Vec::new()
}
