//! 16 Bosses x 3 Phases = 48 corporate banter quips.

use mirui::core::i18n::Phrase;

use crate::data::EnemyId;
use crate::sim::BossRole;

pub const BOSS_BANTER_MS: u32 = 2_400;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BossBanterView {
    pub boss: EnemyId,
    pub role: BossRole,
    pub phase: u8, // 1..=3 (1-based)
    pub remaining_ms: u32,
}

pub fn boss_banter_phrase(_boss: EnemyId, _role: BossRole, _phase: u8) -> Phrase {
    Phrase::new("Sync on KPIs now.", "现在对齐一下KPI.")
}
