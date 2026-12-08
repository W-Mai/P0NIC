//! Gameplay simulation. Pure Rust apart from mirui's `Fixed` number type, no
//! `unsafe`, no panics on hostile input. Fixed-step friendly; steady-state
//! `step` does not allocate.

#![deny(clippy::float_arithmetic)]

use mirui::types::{Fixed, Fixed64};

pub mod bot;
pub mod enemies;
pub mod events;
pub mod pickups;
pub mod player;
pub mod projectiles;
pub mod rng;
pub mod shop;
pub mod spawner;
pub mod stats;
pub mod upgrades;
pub mod weapons;

pub mod danmaku;
mod meme;
pub mod meta;

#[cfg(test)]
mod tests;

pub use crate::data::SkyKind;
pub use bot::{bot_menu, bot_move};
pub use danmaku::{DANMAKU_CAP, DanmakuBuf, FireCmd};
pub use enemies::{AiState, Enemy};
pub use events::SimEvent;
pub use meta::{MetaState, RunCtx, UNLOCKS_SHOWN, Unlock, Unlocks};
pub use pickups::{Hazard, HazardKind, Pickup, PickupKind};
pub use player::Player;
pub use projectiles::{ProjStyle, Projectile};
pub use rng::Rng;
pub use shop::{Offer, OfferKind};
pub use stats::Stats;
pub use upgrades::{UpgradeChoice, UpgradeKind};
pub use weapons::WeaponInst;

use crate::data::{CharacterId, EffectSpec, ItemEffect, ItemId, STAT_COUNT, Stat, WAVES, WeaponId};
use stats::{
    BASE_CRIT, BASE_PICKUP, BASE_SPEED, DODGE_CAP, HURT_INVULN, PLAYER_RADIUS, armor_multiplier,
    clamp_stat,
};

pub const ARENA_W: Fixed = Fixed::from_int(1600);
pub const ARENA_H: Fixed = Fixed::from_int(1000);
pub const MAX_WEAPONS: usize = 6;
pub const MAX_ENEMIES: usize = 192;
pub const MAX_PROJECTILES: usize = 384;
pub const MAX_PICKUPS: usize = 256;
pub const MAX_HAZARDS: usize = 256;
pub const MAX_EVENTS: usize = 192;
pub use crate::data::WAVE_COUNT;
pub const FIXED_DT: Fixed = Fixed::from_ratio(1, 60);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Arena,
    LevelUp,
    Shop,
    Victory,
    Defeat,
}

/// Desired movement direction; length is clamped to 1 by the sim.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MoveInput {
    pub x: Fixed,
    pub y: Fixed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RunConfig {
    pub character: CharacterId,
    pub weapon: WeaponId,
    pub danger: u8,
    pub seed: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ItemInst {
    pub def: ItemId,
    pub tier: u8,
}

/// Which of the 6 narrative endings a run resolves to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum EndingId {
    /// Secret Victory: cleared Wave 20 while holding DropDb or ShitMountain.
    DropDbEscape = 0,
    /// True Victory: cleared Wave 20 on Danger >= 3.
    HostileTakeover = 1,
    /// Special Victory: cleared Wave 20 with Slacking/LieFlat/MentalResign, or >=90% HP & 0 revives.
    ZenSlacker = 2,
    /// Standard Victory: survived Wave 20.
    OvertimeLegend = 3,
    /// Endgame Defeat: fell on Wave >= 15.
    FinalBossFall = 4,
    /// Standard Defeat / Abandon: fell before Wave 15.
    PromotedToCustomer = 5,
}

impl EndingId {
    pub const COUNT: usize = 6;
    pub const ALL: [Self; Self::COUNT] = [
        Self::DropDbEscape,
        Self::HostileTakeover,
        Self::ZenSlacker,
        Self::OvertimeLegend,
        Self::FinalBossFall,
        Self::PromotedToCustomer,
    ];

    pub const fn bit(self) -> u32 {
        self as u32
    }

    pub const fn is_victory(self) -> bool {
        matches!(
            self,
            Self::DropDbEscape | Self::HostileTakeover | Self::ZenSlacker | Self::OvertimeLegend
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RunSummary {
    pub wave: u32,
    pub kills: u32,
    pub materials: i32,
    pub damage_dealt: Fixed,
    pub damage_taken: Fixed,
    pub level: u32,
    pub time: Fixed,
    pub victory: bool,
    pub character: CharacterId,
    pub danger: u8,
    pub ending: EndingId,
    pub new_ending: bool,
    pub endings_unlocked: u8,
}

// Observed model fields require `Eq`; every member is an integer-backed `Fixed`.
impl Eq for RunSummary {}

pub struct Sim {
    pub config: RunConfig,
    pub rng: Rng,
    pub time: Fixed,
    pub phase: Phase,
    pub wave: u32,
    pub wave_time: Fixed,
    pub wave_len: Fixed,
    pub player: Player,
    pub stats: Stats,
    pub weapons: Vec<WeaponInst>,
    pub items: Vec<ItemInst>,
    pub enemies: Vec<Enemy>,
    pub projectiles: Vec<Projectile>,
    pub pickups: Vec<Pickup>,
    pub hazards: Vec<Hazard>,
    pub choices: Vec<UpgradeChoice>,
    pub offers: Vec<Offer>,
    pub pending_levelups: u32,
    pub reroll_count: u32,
    pub kills: u32,
    pub damage_dealt: Fixed,
    pub damage_taken: Fixed,
    pub boss_uid: Option<u32>,
    pub spawn_accum: Fixed,
    /// Sub-step remainder of the spawn budget. `budget * dt` is below one Q24.8
    /// step at 60 Hz, so carrying the remainder keeps the spawn rate independent
    /// of the step size.
    pub(crate) spawn_frac: Fixed64,
    pub(crate) events: Vec<SimEvent>,
    pub(crate) next_uid: u32,
    pub(crate) upgrade_bonus: [i32; STAT_COUNT],
    pub(crate) boss_pending: bool,
    pub(crate) early_meme_done: bool,
    pub(crate) undo_used: bool,
    pub(crate) free_reroll_used: bool,
    // --- meme round 2 state ---
    pub(crate) streak_time: Fixed,
    pub(crate) kill_stack: i32,
    pub(crate) hotfix_cd: Fixed,
    pub(crate) p0_timer: Fixed,
    pub(crate) deadlock_timer: Fixed,
    pub(crate) player_stun: Fixed,
    pub(crate) grace_timer: Fixed,
    pub(crate) idle_time: Fixed,
    pub(crate) resign_timer: Fixed,
    pub(crate) perm_damage: i32,
    pub(crate) charge_kills: i32,
    pub(crate) dropdb_done: bool,
    pub(crate) breakpoint_mask: u8,
    pub(crate) cardcheck_done: bool,
    pub(crate) accept_done: bool,
    pub(crate) vulnerable_uids: [u32; 8],
    pub(crate) vuln_n: usize,
    /// Out-of-run progression snapshot for this run (fixed-size, copyable).
    pub meta: MetaState,
    /// The snapshot as it stood when the run began: what the run opened up is
    /// the difference to `meta` at the end.
    pub(crate) meta_start: MetaState,
    /// What this run opened up, filled in by `settle_meta`.
    pub unlocks: Unlocks,
    pub(crate) meta_rng: Rng,
    pub(crate) wave_damage_taken: Fixed,
    pub(crate) spell_cd: [Fixed; MAX_ENEMIES],
    /// Number of revives consumed during this run (for ending evaluation).
    pub revives_used: u32,
    /// Set by the model while a camera beat plays: no damage, no spawns, no new boss attacks.
    pub cinematic: bool,
}

impl Sim {
    /// Current phase (0-based) of the live boss, for the HUD.
    pub fn boss_phase(&self) -> u8 {
        self.enemies
            .iter()
            .find(|e| e.kind.def().boss)
            .map(|e| e.phase)
            .unwrap_or(0)
    }

    /// Number of phases the live boss has (0 when no boss).
    pub fn boss_phases(&self) -> u8 {
        if self.enemies.iter().any(|e| e.kind.def().boss) {
            3
        } else {
            0
        }
    }

    pub fn new(config: RunConfig) -> Self {
        let mut sim = Sim {
            config,
            rng: Rng::new(config.seed),
            time: Fixed::ZERO,
            phase: Phase::Arena,
            wave: 1,
            wave_time: Fixed::ZERO,
            wave_len: WAVES[0].duration,
            player: Player {
                x: ARENA_W * Fixed::HALF,
                y: ARENA_H * Fixed::HALF,
                vx: Fixed::ZERO,
                vy: Fixed::ZERO,
                facing: Fixed::ZERO,
                hp: Fixed::ONE,
                max_hp: Fixed::ONE,
                radius: PLAYER_RADIUS,
                invuln: Fixed::ZERO,
                hurt_flash: Fixed::ZERO,
                alive: true,
                revives: 0,
                level: 1,
                xp: 0,
                xp_next: xp_for_level(1),
                materials: 0,
                pickup_range: BASE_PICKUP,
                walk_cycle: Fixed::ZERO,
            },
            stats: Stats::zero(),
            weapons: Vec::with_capacity(MAX_WEAPONS),
            items: Vec::new(),
            enemies: Vec::with_capacity(MAX_ENEMIES),
            projectiles: Vec::with_capacity(MAX_PROJECTILES),
            pickups: Vec::with_capacity(MAX_PICKUPS),
            hazards: Vec::with_capacity(MAX_HAZARDS),
            choices: Vec::with_capacity(4),
            offers: Vec::with_capacity(4),
            pending_levelups: 0,
            reroll_count: 0,
            kills: 0,
            damage_dealt: Fixed::ZERO,
            damage_taken: Fixed::ZERO,
            boss_uid: None,
            spawn_accum: Fixed::ZERO,
            spawn_frac: Fixed64::ZERO,
            events: Vec::with_capacity(MAX_EVENTS),
            next_uid: 1,
            upgrade_bonus: [0; STAT_COUNT],
            boss_pending: WAVES[0].boss.is_some(),
            early_meme_done: false,
            undo_used: false,
            free_reroll_used: false,
            streak_time: Fixed::ZERO,
            kill_stack: 0,
            hotfix_cd: Fixed::ZERO,
            p0_timer: Fixed::ZERO,
            deadlock_timer: Fixed::ZERO,
            player_stun: Fixed::ZERO,
            grace_timer: Fixed::ZERO,
            idle_time: Fixed::ZERO,
            resign_timer: Fixed::ZERO,
            perm_damage: 0,
            charge_kills: 0,
            dropdb_done: false,
            breakpoint_mask: 0,
            cardcheck_done: false,
            accept_done: false,
            vulnerable_uids: [0; 8],
            vuln_n: 0,
            meta: MetaState::default(),
            meta_start: MetaState::default(),
            unlocks: Unlocks::default(),
            meta_rng: Rng::new(config.seed),
            wave_damage_taken: Fixed::ZERO,
            spell_cd: [Fixed::ZERO; MAX_ENEMIES],
            revives_used: 0,
            cinematic: false,
        };
        sim.recompute_stats();
        sim.player.hp = sim.player.max_hp;
        sim.grant_weapon(config.weapon, 1);
        sim.emit(SimEvent::WaveStarted { wave: 1 });
        sim
    }

    pub fn step(&mut self, dt: Fixed, input: MoveInput) {
        if dt <= Fixed::ZERO {
            return;
        }
        let dt = dt.min(Fixed::from_ratio(1, 10));
        if self.phase != Phase::Arena {
            return;
        }
        self.time += dt;
        if !self.cinematic {
            self.wave_time += dt;
        }
        self.update_player(dt, input);
        self.meme_tick(dt);
        self.update_weapons(dt);
        self.update_projectiles(dt);
        self.update_enemies(dt);
        self.update_hazards(dt);
        self.update_pickups(dt);
        self.update_spawner(dt);
        self.reap_enemies();
        self.check_player_death();
        if self.phase == Phase::Arena && !self.cinematic && self.wave_time >= self.wave_len {
            self.end_wave();
        }
    }

    pub fn drain_events(&mut self) -> std::vec::Drain<'_, SimEvent> {
        self.events.drain(..)
    }

    pub fn stat(&self, stat: Stat) -> i32 {
        self.stats.values[stat as usize]
    }

    pub fn wave_time_left(&self) -> Fixed {
        (self.wave_len - self.wave_time).max(Fixed::ZERO)
    }

    /// Determine which of the 6 narrative endings this run earned.
    pub fn evaluate_ending(&self) -> EndingId {
        if self.phase == Phase::Victory {
            let has_item = |id: ItemId| self.items.iter().any(|it| it.def == id);
            if has_item(ItemId::DropDb) || has_item(ItemId::ShitMountain) {
                return EndingId::DropDbEscape;
            }
            if self.config.danger >= 3 {
                return EndingId::HostileTakeover;
            }
            let high_hp = self.player.max_hp > Fixed::ZERO
                && self.player.hp * Fixed::from_int(10) >= self.player.max_hp * Fixed::from_int(9);
            if has_item(ItemId::Slacking)
                || has_item(ItemId::LieFlat)
                || has_item(ItemId::MentalResign)
                || (high_hp && self.revives_used == 0)
            {
                return EndingId::ZenSlacker;
            }
            EndingId::OvertimeLegend
        } else if self.wave >= 15 {
            EndingId::FinalBossFall
        } else {
            EndingId::PromotedToCustomer
        }
    }

    pub fn summary(&self) -> RunSummary {
        let ending = self.evaluate_ending();
        let new_ending = !self.meta_start.has_ending(ending);
        let endings_unlocked = (self.meta.endings | (1u64 << ending.bit())).count_ones() as u8;
        RunSummary {
            wave: self.wave,
            kills: self.kills,
            materials: self.player.materials,
            damage_dealt: self.damage_dealt,
            damage_taken: self.damage_taken,
            level: self.player.level,
            time: self.time,
            victory: self.phase == Phase::Victory,
            character: self.config.character,
            danger: self.config.danger,
            ending,
            new_ending,
            endings_unlocked,
        }
    }

    // ---- shared helpers -------------------------------------------------

    pub(crate) fn emit(&mut self, e: SimEvent) {
        if self.events.len() < MAX_EVENTS {
            self.events.push(e);
        }
    }

    pub(crate) fn danger(&self) -> Fixed {
        Fixed::from_int(self.config.danger.min(5) as i32)
    }

    pub(crate) fn wave_def(&self) -> &'static crate::data::WaveDef {
        let idx = (self.wave.saturating_sub(1) as usize).min(WAVES.len() - 1);
        &WAVES[idx]
    }

    pub(crate) fn count_effect(&self, e: ItemEffect) -> usize {
        self.items
            .iter()
            .filter(|it| it.def.def().effects.contains(&e))
            .count()
    }

    pub(crate) fn has_effect(&self, e: ItemEffect) -> bool {
        self.count_effect(e) > 0
    }

    pub(crate) fn recompute_stats(&mut self) {
        let cdef = self.config.character.def();
        let trait_bonus = cdef.trait_id.bonus();
        let old_max = self.player.max_hp;
        for i in 0..STAT_COUNT {
            let stat = Stat::ALL[i];
            let mut v = stat.meta().base + cdef.stats[i] + trait_bonus[i] + self.upgrade_bonus[i];
            for it in &self.items {
                let tier_idx = (it.tier.saturating_sub(1) as usize).min(3);
                for spec in it.def.def().effects {
                    if let EffectSpec::StatAdd(s, mods) = spec
                        && *s as usize == i
                    {
                        v += mods[tier_idx];
                    }
                }
            }
            self.stats.values[i] = clamp_stat(stat, v);
        }
        // 内卷: attack speed climbs with the wave count.
        if self.has_effect(ItemEffect::Involution) {
            let i = Stat::AttackSpeed as usize;
            let v = self.stats.values[i] + self.wave as i32 * 2;
            self.stats.values[i] = clamp_stat(Stat::AttackSpeed, v);
        }
        let new_max = Fixed::from_int(self.stat(Stat::MaxHp));
        self.player.max_hp = new_max;
        if new_max > old_max {
            self.player.hp += new_max - old_max;
        }
        self.player.hp = self.player.hp.min(new_max);
        let mut pickup = BASE_PICKUP + Fixed::from_int(self.stat(Stat::Range));
        if self.has_effect(ItemEffect::Magnet) {
            pickup = pickup * Fixed::from_ratio(9, 5);
        }
        self.player.pickup_range = pickup;
    }

    /// Grant a weapon, auto-merging identical id+tier up to tier IV.
    /// Returns false only when at the weapon cap and no merge is possible.
    pub(crate) fn grant_weapon(&mut self, id: WeaponId, mut tier: u8) -> bool {
        loop {
            if let Some(pos) = self
                .weapons
                .iter()
                .position(|w| w.def == id && w.tier == tier)
            {
                if tier >= 4 {
                    if self.weapons.len() < MAX_WEAPONS {
                        self.push_weapon(id, tier);
                        return true;
                    }
                    return false;
                }
                self.weapons.swap_remove(pos);
                tier += 1;
                self.emit(SimEvent::WeaponMerged { weapon: id, tier });
                continue;
            }
            if self.weapons.len() < MAX_WEAPONS {
                self.push_weapon(id, tier);
                return true;
            }
            return false;
        }
    }

    fn push_weapon(&mut self, id: WeaponId, tier: u8) {
        let slot = self.weapons.len();
        self.weapons.push(WeaponInst {
            def: id,
            tier,
            cooldown: Fixed::ZERO,
            cooldown_total: id.def().cooldown[(tier.saturating_sub(1) as usize).min(3)],
            aim: Fixed::ZERO,
            swing: Fixed::ZERO,
            swing_dir: Fixed::ONE,
            idle_angle: Fixed::from_int(slot as i32) * (Fixed::PI * 2 / MAX_WEAPONS as i32),
        });
        self.meta.record_weapon(id, tier);
    }

    pub(crate) fn grant_item(&mut self, def: ItemId, tier: u8) {
        self.items.push(ItemInst { def, tier });
        self.meta.record_item(def, tier);
        if def.def().effects.contains(&ItemEffect::Revive) {
            self.player.revives = self.player.revives.saturating_add(1);
        }
        self.recompute_stats();
    }

    /// Roll a weapon/item tier from wave progress and Luck.
    pub(crate) fn roll_tier(&mut self) -> u8 {
        let score = Fixed::ONE
            + Fixed::from_int(self.wave as i32) * 3 / 25
            + Fixed::from_int(self.stat(Stat::Luck)) * 15 / 1000
            + self.rng.next_fixed() * Fixed::from_ratio(3, 2);
        score.trunc_to_int().clamp(1, 4) as u8
    }

    pub(crate) fn heal_player(&mut self, amount: Fixed) {
        if amount <= Fixed::ZERO || !self.player.alive {
            return;
        }
        self.player.hp = (self.player.hp + amount).min(self.player.max_hp);
    }

    pub(crate) fn gain_xp(&mut self, value: i32) {
        if value <= 0 {
            return;
        }
        self.player.xp += value;
        while self.player.xp >= self.player.xp_next {
            self.player.xp -= self.player.xp_next;
            self.player.level += 1;
            self.player.xp_next = xp_for_level(self.player.level);
            self.pending_levelups += 1;
            self.emit(SimEvent::LevelUp {
                level: self.player.level,
            });
            self.meme_on_levelup();
        }
    }

    /// Apply a hit to the player: dodge, armor, invulnerability, thorns.
    pub(crate) fn hurt_player(&mut self, amount: Fixed, x: Fixed, y: Fixed) {
        if self.cinematic {
            return;
        }
        if !self.player.alive || self.player.invuln > Fixed::ZERO || amount <= Fixed::ZERO {
            return;
        }
        let amount = if self.has_effect(ItemEffect::Yolo) {
            amount * Fixed::from_ratio(13, 10)
        } else {
            amount
        };
        let mut dodge = (Fixed::from_int(self.stat(Stat::Dodge)) / 100).min(DODGE_CAP);
        if self.has_effect(ItemEffect::Hurried)
            && (self.player.vx != Fixed::ZERO || self.player.vy != Fixed::ZERO)
        {
            dodge = (dodge + Fixed::from_ratio(15, 100)).min(DODGE_CAP);
        }
        if dodge > Fixed::ZERO && self.rng.chance(dodge) {
            self.emit(SimEvent::PlayerDodged {
                x: self.player.x,
                y: self.player.y,
            });
            self.meme_on_dodge();
            if self.has_effect(ItemEffect::DodgeBlast) {
                let (px, py) = (self.player.x, self.player.y);
                self.explode(px, py, Fixed::from_int(80), Fixed::from_int(12), None);
            }
            return;
        }
        // Ctrl+Z: once per wave, undo the incoming hit.
        if self.has_effect(ItemEffect::UndoShield) && !self.undo_used {
            self.undo_used = true;
            return;
        }
        let armor = Fixed::from_int(self.stat(Stat::Armor));
        let mut dmg = amount * armor_multiplier(armor);
        // 背锅: shoulder the blame, shaving a fifth off the hit.
        if self.has_effect(ItemEffect::BlameShield) {
            dmg = dmg * Fixed::from_ratio(4, 5);
        }
        self.player.hp -= dmg;
        self.damage_taken += dmg;
        self.wave_damage_taken += dmg;
        self.player.invuln = HURT_INVULN;
        self.player.hurt_flash = Fixed::from_ratio(3, 10);
        self.emit(SimEvent::PlayerHit { amount: dmg, x, y });
        if self.has_effect(ItemEffect::Thorns) {
            let (px, py) = (self.player.x, self.player.y);
            self.thorns_burst(px, py);
        }
        self.meme_on_hurt(dmg);
    }

    fn thorns_burst(&mut self, x: Fixed, y: Fixed) {
        for i in 0..self.enemies.len() {
            if !self.enemies[i].alive {
                continue;
            }
            let d = dist(self.enemies[i].x, self.enemies[i].y, x, y);
            if d <= Fixed::from_int(70) + self.enemies[i].radius {
                self.apply_direct_damage(i, Fixed::from_int(4), false, None);
            }
        }
    }

    fn check_player_death(&mut self) {
        if self.player.hp <= Fixed::ZERO && self.player.alive {
            if self.player.revives > 0 {
                self.player.revives -= 1;
                self.revives_used = self.revives_used.saturating_add(1);
                self.player.hp = self.player.max_hp * Fixed::HALF;
                self.player.invuln = Fixed::from_int(2);
                self.emit(SimEvent::PlayerRevived);
            } else {
                self.player.alive = false;
                self.phase = Phase::Defeat;
                self.emit(SimEvent::PlayerDied);
            }
        }
    }

    fn update_player(&mut self, dt: Fixed, input: MoveInput) {
        // `MoveInput` is a direction of length <= 1; clamping the components keeps
        // hostile values out of the squaring and `atan2`, which overflow on `MIN`.
        let mut ix = input.x.clamp(-Fixed::ONE, Fixed::ONE);
        let mut iy = input.y.clamp(-Fixed::ONE, Fixed::ONE);
        let len = (ix * ix + iy * iy).sqrt();
        if len > Fixed::ONE {
            ix = ix / len;
            iy = iy / len;
        }
        let speed = (BASE_SPEED * (Fixed::ONE + Fixed::from_int(self.stat(Stat::Speed)) / 100))
            .max(Fixed::from_int(20));
        self.player.vx = ix * speed;
        self.player.vy = iy * speed;
        self.player.x = (self.player.x + self.player.vx * dt)
            .clamp(self.player.radius, ARENA_W - self.player.radius);
        self.player.y = (self.player.y + self.player.vy * dt)
            .clamp(self.player.radius, ARENA_H - self.player.radius);
        if ix != Fixed::ZERO || iy != Fixed::ZERO {
            self.player.facing = Fixed::atan2(iy, ix);
            self.player.walk_cycle += speed * dt * Fixed::from_ratio(1, 20);
        }
        let mut regen = Fixed::from_int(self.stat(Stat::HpRegen)) / 5;
        // 摸鱼: standing still sips tea and slowly recovers.
        if self.has_effect(ItemEffect::SlackRegen)
            && self.player.vx == Fixed::ZERO
            && self.player.vy == Fixed::ZERO
        {
            regen += Fixed::from_ratio(2, 5);
        }
        if regen > Fixed::ZERO {
            self.heal_player(regen * dt);
        }
        self.player.invuln = (self.player.invuln - dt).max(Fixed::ZERO);
        self.player.hurt_flash = (self.player.hurt_flash - dt).max(Fixed::ZERO);
    }

    /// Player-weapon explosion: damages enemies only, never the player.
    pub(crate) fn explode(
        &mut self,
        x: Fixed,
        y: Fixed,
        radius: Fixed,
        damage: Fixed,
        weapon: Option<WeaponId>,
    ) {
        let r = radius * (Fixed::ONE + Fixed::from_int(self.stat(Stat::Explosion)) / 100);
        self.emit(SimEvent::Explosion { x, y, radius: r });
        for i in 0..self.enemies.len() {
            if !self.enemies[i].alive {
                continue;
            }
            let d = dist(self.enemies[i].x, self.enemies[i].y, x, y);
            let reach = r + self.enemies[i].radius;
            if d <= reach {
                let falloff =
                    Fixed::ONE - (d / reach.max(Fixed::ONE)).min(Fixed::ONE) * Fixed::HALF;
                self.apply_direct_damage(i, damage * falloff, false, weapon);
            }
        }
    }

    /// Simplified damage (no knockback/status/chain/explosion) for AoE effects.
    pub(crate) fn apply_direct_damage(
        &mut self,
        idx: usize,
        amount: Fixed,
        crit: bool,
        weapon: Option<WeaponId>,
    ) {
        if idx >= self.enemies.len() || !self.enemies[idx].alive || amount <= Fixed::ZERO {
            return;
        }
        let armor = self.enemies[idx].kind.def().armor;
        let dmg = amount * armor_multiplier(armor);
        let (x, y, uid) = (
            self.enemies[idx].x,
            self.enemies[idx].y,
            self.enemies[idx].uid,
        );
        let dmg = if self.is_vulnerable(uid) {
            dmg * Fixed::from_ratio(5, 4)
        } else {
            dmg
        };
        self.enemies[idx].hp -= dmg;
        self.enemies[idx].hit_flash = Fixed::from_ratio(3, 20);
        self.damage_dealt += dmg;
        self.emit(SimEvent::EnemyHit {
            uid,
            x,
            y,
            amount: dmg,
            crit,
            weapon,
        });
    }

    // ---- wave flow ------------------------------------------------------

    fn end_wave(&mut self) {
        self.meme_on_wave_end();
        if self.wave_damage_taken == Fixed::ZERO {
            self.meta.no_dmg_waves = self.meta.no_dmg_waves.saturating_add(1);
        }
        self.wave_damage_taken = Fixed::ZERO;
        // Clear the field: enemies and enemy projectiles despawn, hazards drop.
        self.enemies.clear();
        self.boss_uid = None;
        let mut i = 0;
        while i < self.projectiles.len() {
            if self.projectiles[i].from_player {
                i += 1;
            } else {
                self.projectiles.swap_remove(i);
            }
        }
        self.hazards.clear();
        // Suck up all remaining materials.
        let mut j = 0;
        while j < self.pickups.len() {
            if self.pickups[j].kind == PickupKind::Material {
                let v = self.pickups[j].value;
                self.player.materials += v;
                self.gain_xp(v);
                self.pickups.swap_remove(j);
            } else {
                j += 1;
            }
        }
        // Harvest + interest income.
        let mut income = self.stat(Stat::Harvest);
        if self.has_effect(ItemEffect::HarvestBonus) {
            income += 5 + self.wave as i32;
        }
        if self.has_effect(ItemEffect::Interest) {
            income += (self.player.materials / 10).min(20);
        }
        // 加班: overtime pays out extra materials.
        if self.has_effect(ItemEffect::Overtime) {
            income += 3 + self.wave as i32;
        }
        if income > 0 {
            self.player.materials += income;
        }
        self.emit(SimEvent::WaveCleared { wave: self.wave });
        if self.wave >= WAVE_COUNT {
            self.phase = Phase::Victory;
        } else if self.pending_levelups > 0 {
            self.phase = Phase::LevelUp;
            self.gen_choices();
        } else {
            self.enter_shop();
        }
    }

    pub(crate) fn enter_shop(&mut self) {
        self.phase = Phase::Shop;
        self.reroll_count = 0;
        self.gen_offers();
    }
}

/// XP required to advance from the given level.
pub fn xp_for_level(level: u32) -> i32 {
    6 + (level.saturating_sub(1) as i32) * 5
}

/// Euclidean distance.
pub(crate) fn dist(x0: Fixed, y0: Fixed, x1: Fixed, y1: Fixed) -> Fixed {
    let dx = x1 - x0;
    let dy = y1 - y0;
    (dx * dx + dy * dy).sqrt()
}

/// Normalize an angle difference into `[-pi, pi]`.
pub(crate) fn angle_diff(a: Fixed, b: Fixed) -> Fixed {
    let mut d = a - b;
    while d > Fixed::PI {
        d -= Fixed::PI * 2;
    }
    while d < -Fixed::PI {
        d += Fixed::PI * 2;
    }
    d
}

/// `exp(-x)` for `x >= 0`, Taylor series to `x^5`. `step` clamps `dt` to 0.1,
/// so the argument stays inside `[0, 0.6]` where the truncation error is < 1e-4.
pub(crate) fn exp_neg(x: Fixed) -> Fixed {
    let x = x.max(Fixed::ZERO);
    let x2 = x * x;
    let x3 = x2 * x;
    let x4 = x2 * x2;
    let x5 = x4 * x;
    (Fixed::ONE - x + x2 / 2 - x3 / 6 + x4 / 24 - x5 / 120).max(Fixed::ZERO)
}

/// Degrees to radians.
pub(crate) fn deg_to_rad(deg: Fixed) -> Fixed {
    deg * Fixed::PI / Fixed::from_int(180)
}

/// Base crit chance accessor for tests.
pub fn base_crit() -> Fixed {
    BASE_CRIT
}
