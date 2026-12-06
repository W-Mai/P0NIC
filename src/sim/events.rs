//! One-frame simulation events, drained by the presentation layer.

use mirui::types::Fixed;

use super::pickups::PickupKind;
use crate::data::{EnemyId, ItemId, WeaponId};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SimEvent {
    WaveStarted {
        wave: u32,
    },
    WaveCleared {
        wave: u32,
    },
    EnemySpawned {
        uid: u32,
        kind: EnemyId,
        x: Fixed,
        y: Fixed,
    },
    EnemyHit {
        uid: u32,
        x: Fixed,
        y: Fixed,
        amount: Fixed,
        crit: bool,
        weapon: Option<WeaponId>,
    },
    EnemyKilled {
        uid: u32,
        kind: EnemyId,
        x: Fixed,
        y: Fixed,
        boss: bool,
    },
    PlayerHit {
        amount: Fixed,
        x: Fixed,
        y: Fixed,
    },
    PlayerDodged {
        x: Fixed,
        y: Fixed,
    },
    PlayerHealed {
        amount: Fixed,
    },
    PlayerDied,
    PlayerRevived,
    MeleeSwing {
        slot: u8,
        weapon: WeaponId,
        x: Fixed,
        y: Fixed,
        aim: Fixed,
        arc: Fixed,
        thrust: bool,
    },
    ShotFired {
        slot: u8,
        weapon: WeaponId,
        x: Fixed,
        y: Fixed,
        aim: Fixed,
    },
    EnemyShot {
        x: Fixed,
        y: Fixed,
    },
    Explosion {
        x: Fixed,
        y: Fixed,
        radius: Fixed,
    },
    Pickup {
        kind: PickupKind,
        x: Fixed,
        y: Fixed,
        value: i32,
    },
    LevelUp {
        level: u32,
    },
    BossSpawned {
        kind: EnemyId,
    },
    BossPhase {
        kind: EnemyId,
        phase: u8,
    },
    ShopBought {
        offer: usize,
    },
    ShopSold,
    ShopRerolled,
    WeaponMerged {
        weapon: WeaponId,
        tier: u8,
    },
    CrateOpened {
        item: ItemId,
        tier: u8,
    },
    StatusApplied {
        uid: u32,
        burn: bool,
        chill: bool,
    },
    Chain {
        x0: Fixed,
        y0: Fixed,
        x1: Fixed,
        y1: Fixed,
    },
    /// An achievement was just completed (id indexes `data::ACHIEVEMENTS`).
    AchievementUnlocked {
        id: u16,
    },
    /// An enemy bullet grazed the player without hitting.
    Graze {
        x: Fixed,
        y: Fixed,
    },
}
