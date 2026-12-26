//! Zero-save-pollution 6-Ring Staging Sandbox (immortal Tank dummies + 30-bucket 5s DPS).

use mirui::types::Fixed;

use crate::data::{CharacterId, EnemyId, MiddlewareId, WeaponId};

use super::boss_ai::BossRole;
use super::enemies::{AiState, Enemy};
use super::synergy::MiddlewareInst;
use super::weapons::WeaponInst;
use super::{ARENA_H, ARENA_W, MAX_WEAPONS, MetaState, NO_RING_SLOT, RunConfig, Sim};

pub const SANDBOX_BUCKETS: usize = 30;
pub const SANDBOX_BUCKET_TICKS: u8 = 10;
pub const SANDBOX_DUMMY_HP: Fixed = Fixed::from_int(1_000_000);
pub const SANDBOX_DUMMY_REFILL_HP: Fixed = Fixed::from_int(500_000);

/// Deterministic anchor position `(x, y)` for dummy index `idx` in a `1..=3` dummy cluster.
/// - `1` dummy: centered at arena midpoint.
/// - `2` dummies: spaced `110u` apart left/right (`cx - 55`, `cx + 55`).
/// - `3` dummies: triangle formation around center for AOE / split / chain testing.
pub(crate) fn sandbox_dummy_anchor(dummy_count: u8, idx: usize) -> (Fixed, Fixed) {
    let cx = ARENA_W * Fixed::HALF;
    let cy = ARENA_H * Fixed::HALF;
    match dummy_count.clamp(1, 3) {
        1 => (cx, cy),
        2 => {
            if idx == 0 {
                (cx - Fixed::from_int(55), cy)
            } else {
                (cx + Fixed::from_int(55), cy)
            }
        }
        _ => match idx % 3 {
            0 => (cx, cy - Fixed::from_int(64)),
            1 => (cx - Fixed::from_int(64), cy + Fixed::from_int(48)),
            _ => (cx + Fixed::from_int(64), cy + Fixed::from_int(48)),
        },
    }
}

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
    /// Launch a zero-save-pollution 6-Ring Staging Sandbox populated with
    /// immortal `EnemyId::Tank` (`boss: false`) target dummies.
    pub fn new_sandbox(character: CharacterId, meta: MetaState) -> Self {
        let mut sim = Self::new(RunConfig {
            character,
            weapon: character.def().start_weapons[0],
            danger: 0,
            seed: 0x5A4D_B0C5,
        });
        sim.meta = meta;
        sim.meta_start = meta;
        sim.sandbox = SandboxState {
            active: true,
            dummy_count: 1,
            ..SandboxState::default()
        };
        sim.boss_pending = false;
        sim.boss_uid = None;
        sim.wave_len = Fixed::from_int(99_999);
        sim.recompute_stats();
        sim.player.hp = sim.player.max_hp;
        sim.player.shield = sim.player.max_shield;
        sim.player.x = ARENA_W * Fixed::HALF - Fixed::from_int(150);
        sim.player.y = ARENA_H * Fixed::HALF;
        sim.player.facing = Fixed::ZERO;
        sim.spawn_sandbox_dummies();
        sim.drain_events().for_each(drop);
        sim
    }

    pub(crate) fn spawn_sandbox_dummies(&mut self) {
        self.enemies.clear();
        self.feats.poisoned.fill(0);
        self.boss_uid = None;
        let count = self.sandbox.dummy_count.clamp(1, 3);
        let def = EnemyId::Tank.def();
        for i in 0..usize::from(count) {
            let (ax, ay) = sandbox_dummy_anchor(count, i);
            let uid = self.next_uid;
            self.next_uid = self.next_uid.saturating_add(1);
            self.enemies.push(Enemy {
                uid,
                kind: EnemyId::Tank,
                x: ax,
                y: ay,
                vx: Fixed::ZERO,
                vy: Fixed::ZERO,
                kb_vx: Fixed::ZERO,
                kb_vy: Fixed::ZERO,
                hp: SANDBOX_DUMMY_HP,
                max_hp: SANDBOX_DUMMY_HP,
                radius: def.radius,
                facing: Fixed::PI,
                elite: false,
                state: AiState::Idle,
                state_time: Fixed::ZERO,
                attack_cd: Fixed::from_int(99),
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
            self.spell_cd[i] = Fixed::ZERO;
        }
    }

    /// Credit landed damage (in Q8 raw bits) into the current 1/6s DPS bucket.
    /// Pure integer, O(1), zero heap allocation.
    #[inline]
    pub(crate) fn sandbox_record_damage(&mut self, origin_slot: Option<u8>, amount: Fixed) {
        let bits = amount.to_bits();
        if bits <= 0 {
            return;
        }
        let q8 = bits as u64;
        let bi = usize::from(self.sandbox.bucket_idx) % SANDBOX_BUCKETS;
        self.sandbox.buckets_total[bi] = self.sandbox.buckets_total[bi].saturating_add(q8);
        if let Some(s) = origin_slot.filter(|&s| usize::from(s) < MAX_WEAPONS) {
            let si = usize::from(s);
            self.sandbox.buckets_slot[bi][si] =
                self.sandbox.buckets_slot[bi][si].saturating_add(q8);
        }
    }

    /// Advance the 30-bucket 5-second rolling DPS ring buffer and enforce dummy
    /// immortality (`hp < 500_000 -> 1_000_000`). Zero heap allocation.
    pub(crate) fn tick_sandbox(&mut self) {
        if !self.sandbox.active {
            return;
        }
        // Keep dummies immortal and refilled before `reap_enemies()`.
        for e in &mut self.enemies {
            e.alive = true;
            e.max_hp = SANDBOX_DUMMY_HP;
            if e.hp < SANDBOX_DUMMY_REFILL_HP {
                e.hp = SANDBOX_DUMMY_HP;
            }
        }
        if self.enemies.len() != usize::from(self.sandbox.dummy_count.clamp(1, 3)) {
            self.spawn_sandbox_dummies();
        }
        self.sandbox.bucket_ticks = self.sandbox.bucket_ticks.saturating_add(1);
        let cur_dps = self.sandbox_window_dps().0;
        self.sandbox.peak_5s_dps = self.sandbox.peak_5s_dps.max(cur_dps);
        if self.sandbox.bucket_ticks >= SANDBOX_BUCKET_TICKS {
            self.sandbox.bucket_ticks = 0;
            self.sandbox.elapsed_buckets = self
                .sandbox
                .elapsed_buckets
                .saturating_add(1)
                .min(SANDBOX_BUCKETS as u8);
            self.sandbox.bucket_idx =
                (self.sandbox.bucket_idx.wrapping_add(1)) % (SANDBOX_BUCKETS as u8);
            let next = usize::from(self.sandbox.bucket_idx);
            self.sandbox.buckets_total[next] = 0;
            self.sandbox.buckets_slot[next] = [0; MAX_WEAPONS];
        }
    }

    /// Pure-integer rolling 5-second `(total_dps, slot_dps)` computation.
    fn sandbox_window_dps(&self) -> (u32, [u32; MAX_WEAPONS]) {
        let raw_ticks = if usize::from(self.sandbox.elapsed_buckets) >= SANDBOX_BUCKETS {
            u64::from((SANDBOX_BUCKETS - 1) as u32 * u32::from(SANDBOX_BUCKET_TICKS))
                + u64::from(self.sandbox.bucket_ticks)
        } else {
            u64::from(self.sandbox.elapsed_buckets) * u64::from(SANDBOX_BUCKET_TICKS)
                + u64::from(self.sandbox.bucket_ticks)
        };
        // Floor denominator at 1.0s (60 ticks) to avoid 60x first-frame burst spikes.
        let window_ticks = u128::from(raw_ticks.max(60));
        let denom = window_ticks * 256;

        let mut total_q8 = 0u64;
        let mut slot_q8 = [0u64; MAX_WEAPONS];
        for b in 0..SANDBOX_BUCKETS {
            total_q8 = total_q8.saturating_add(self.sandbox.buckets_total[b]);
            for s in 0..MAX_WEAPONS {
                slot_q8[s] = slot_q8[s].saturating_add(self.sandbox.buckets_slot[b][s]);
            }
        }
        let to_dps =
            |q8: u64| -> u32 { ((u128::from(q8) * 60) / denom).min(u128::from(u32::MAX)) as u32 };
        let total = to_dps(total_q8);
        let mut slots = [0u32; MAX_WEAPONS];
        for s in 0..MAX_WEAPONS {
            slots[s] = to_dps(slot_q8[s]);
        }
        (total, slots)
    }

    pub fn sandbox_set_dummy_count(&mut self, count: u8) {
        self.sandbox.dummy_count = count.clamp(1, 3);
        if self.sandbox.active {
            self.spawn_sandbox_dummies();
        }
    }

    pub fn sandbox_set_debt(&mut self, pct: u8) {
        let clamped = pct.min(100);
        self.debt.pct = clamped;
        self.feats.peak_debt = clamped;
        self.debt.collector_active = false;
        self.boss_arena.collector_countdown = Fixed::ZERO;
        self.recompute_stats();
    }

    pub fn sandbox_set_slot_weapon(&mut self, slot: usize, id: WeaponId, tier: u8) {
        if slot >= MAX_WEAPONS {
            return;
        }
        let tier = tier.clamp(1, 4);
        self.middlewares[slot] = None;
        if let Some(pos) = self
            .weapons
            .iter()
            .position(|w| usize::from(w.ring_slot) == slot)
        {
            self.weapons.swap_remove(pos);
        }
        self.weapons.push(WeaponInst {
            def: id,
            tier,
            ring_slot: slot as u8,
            cooldown: Fixed::ZERO,
            cooldown_total: id.def().cooldown[(tier - 1) as usize],
            aim: Fixed::ZERO,
            swing: Fixed::ZERO,
            swing_dir: Fixed::ONE,
            idle_angle: Fixed::from_int(slot as i32) * (Fixed::PI * 2 / MAX_WEAPONS as i32),
        });
        self.recompute_stats();
    }

    pub fn sandbox_set_slot_middleware(&mut self, slot: usize, id: MiddlewareId, tier: u8) {
        if slot >= MAX_WEAPONS {
            return;
        }
        let tier = tier.clamp(1, 4);
        if let Some(pos) = self
            .weapons
            .iter()
            .position(|w| usize::from(w.ring_slot) == slot)
        {
            self.weapons.swap_remove(pos);
        }
        self.middlewares[slot] = Some(MiddlewareInst { id, tier });
        self.recompute_stats();
    }

    pub fn sandbox_clear_slot(&mut self, slot: usize) {
        if slot >= MAX_WEAPONS {
            return;
        }
        self.middlewares[slot] = None;
        if let Some(pos) = self
            .weapons
            .iter()
            .position(|w| usize::from(w.ring_slot) == slot)
        {
            self.weapons.swap_remove(pos);
        }
        self.recompute_stats();
    }

    pub fn sandbox_reset_dps(&mut self) {
        self.sandbox.buckets_total = [0; SANDBOX_BUCKETS];
        self.sandbox.buckets_slot = [[0; MAX_WEAPONS]; SANDBOX_BUCKETS];
        self.sandbox.bucket_idx = 0;
        self.sandbox.bucket_ticks = 0;
        self.sandbox.elapsed_buckets = 0;
        self.sandbox.peak_5s_dps = 0;
        self.damage_ledger.clear_encounter();
    }

    pub fn sandbox_dps(&self) -> SandboxDpsSnapshot {
        let (rolling_5s_dps, slot_5s_dps) = self.sandbox_window_dps();
        SandboxDpsSnapshot {
            active: self.sandbox.active,
            dummy_count: self.sandbox.dummy_count,
            rolling_5s_dps,
            peak_5s_dps: self.sandbox.peak_5s_dps.max(rolling_5s_dps),
            slot_5s_dps,
            debt_pct: self.debt.pct,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::{FIXED_DT, MoveInput, Phase, RingArchetype, RingEntry, dist};

    #[test]
    fn sandbox_uses_tank_dummies_never_boss_and_keeps_player_invincible() {
        let meta = MetaState::default();
        let mut sim = Sim::new_sandbox(CharacterId::Allrounder, meta);
        assert!(sim.sandbox.active);
        assert_eq!(sim.boss_uid, None);
        assert_eq!(sim.enemies.len(), 1);
        assert_eq!(sim.enemies[0].kind, EnemyId::Tank);
        assert!(!sim.enemies[0].kind.def().boss);
        assert_eq!(sim.enemies[0].hp, SANDBOX_DUMMY_HP);
        assert_eq!(sim.meta, meta, "new_sandbox must not pollute MetaState");

        // Dummy formations: 1 centered, 2 spaced 110u apart, 3 triangle.
        let cx = ARENA_W * Fixed::HALF;
        let cy = ARENA_H * Fixed::HALF;
        assert_eq!((sim.enemies[0].x, sim.enemies[0].y), (cx, cy));

        sim.sandbox_set_dummy_count(2);
        assert_eq!(sim.enemies.len(), 2);
        assert!(sim.enemies.iter().all(|e| e.kind == EnemyId::Tank));
        assert_eq!(
            dist(
                sim.enemies[0].x,
                sim.enemies[0].y,
                sim.enemies[1].x,
                sim.enemies[1].y
            ),
            Fixed::from_int(110)
        );

        sim.sandbox_set_dummy_count(3);
        assert_eq!(sim.enemies.len(), 3);
        assert!(sim.enemies.iter().all(|e| e.kind == EnemyId::Tank));
        assert_eq!(sim.boss_uid, None);

        // Player invincibility guard in hurt_from().
        let hp_before = sim.player.hp;
        let shield_before = sim.player.shield;
        assert!(!sim.hurt_player(Fixed::from_int(999), cx, cy));
        assert_eq!(sim.player.hp, hp_before);
        assert_eq!(sim.player.shield, shield_before);
        assert!(sim.player.alive);
        assert_eq!(sim.phase, Phase::Arena);
    }

    #[test]
    fn sandbox_dummies_refill_immortally_spring_back_and_track_rolling_dps() {
        let mut sim = Sim::new_sandbox(CharacterId::Ranger, MetaState::default());
        sim.sandbox_set_slot_weapon(0, WeaponId::Missile, 4);
        sim.sandbox_set_slot_middleware(1, MiddlewareId::ForkThread, 3);
        sim.sandbox_set_slot_weapon(2, WeaponId::Fireball, 3);
        assert!(matches!(sim.ring_entry(0), RingEntry::Weapon(_)));
        assert!(matches!(sim.ring_entry(1), RingEntry::Middleware(_)));
        assert!(matches!(sim.ring_entry(2), RingEntry::Weapon(_)));

        // Force dummy HP below 500k and verify immortal refill on step.
        sim.enemies[0].hp = Fixed::from_int(400_000);
        sim.enemies[0].kb_vx = Fixed::from_int(180);
        let idle = MoveInput {
            x: Fixed::ZERO,
            y: Fixed::ZERO,
        };
        sim.step(FIXED_DT, idle);
        assert_eq!(sim.enemies.len(), 1);
        assert!(
            sim.enemies[0].hp >= SANDBOX_DUMMY_REFILL_HP,
            "dummy HP must refill cleanly to 1_000_000 when < 500_000"
        );
        assert_eq!(sim.kills, 0, "sandbox dummies must never die");

        // Run 2.5 seconds (150 ticks) so weapons fire, hit dummies, and fill DPS buckets.
        for _ in 0..150 {
            sim.step(FIXED_DT, idle);
            sim.drain_events().for_each(drop);
        }
        let snap = sim.sandbox_dps();
        assert!(snap.active);
        assert!(
            snap.rolling_5s_dps > 0,
            "expected positive rolling DPS, got {snap:?}"
        );
        assert!(snap.peak_5s_dps >= snap.rolling_5s_dps);
        assert!(
            snap.slot_5s_dps[0] > 0 || snap.slot_5s_dps[2] > 0,
            "expected per-slot DPS breakdown, got {:?}",
            snap.slot_5s_dps
        );

        // Clear all weapons and run 5.2s (312 ticks): rolling 5s DPS drains to 0 while peak stays preserved!
        let peak_before = snap.peak_5s_dps;
        for s in 0..MAX_WEAPONS {
            sim.sandbox_clear_slot(s);
        }
        sim.projectiles.clear();
        for e in &mut sim.enemies {
            e.burn = Fixed::ZERO;
        }
        for _ in 0..315 {
            sim.step(FIXED_DT, idle);
            sim.drain_events().for_each(drop);
        }
        let after_quiet = sim.sandbox_dps();
        assert_eq!(after_quiet.rolling_5s_dps, 0);
        assert!(after_quiet.peak_5s_dps >= peak_before);
        // Dummy smoothly sprang back onto its anchor.
        let (ax, ay) = sandbox_dummy_anchor(1, 0);
        assert!(
            dist(sim.enemies[0].x, sim.enemies[0].y, ax, ay) < Fixed::from_int(2),
            "dummy should spring back to anchor ({ax:?}, {ay:?}), got ({:?}, {:?})",
            sim.enemies[0].x,
            sim.enemies[0].y
        );

        // Reset DPS zeroes rolling + peak cleanly.
        sim.sandbox_reset_dps();
        let reset = sim.sandbox_dps();
        assert_eq!(reset.rolling_5s_dps, 0);
        assert_eq!(reset.peak_5s_dps, 0);
        assert_eq!(reset.slot_5s_dps, [0; MAX_WEAPONS]);

        // Hot-swapping debt updates archetype and never triggers Debt Collector in sandbox.
        sim.sandbox_set_debt(100);
        assert_eq!(sim.sandbox_dps().debt_pct, 100);
        assert_eq!(sim.ring_archetype(), RingArchetype::RedHotLeverage);
        for _ in 0..240 {
            sim.step(FIXED_DT, idle);
            sim.drain_events().for_each(drop);
        }
        assert_eq!(sim.boss_uid, None);
        assert_eq!(sim.enemies.len(), 1);
        assert_eq!(sim.phase, Phase::Arena);

        // Sandbox never saves a checkpoint.
        assert!(!sim.save_checkpoint(&mut Vec::new()));
    }
}
