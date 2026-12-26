//! Active controls & combat depth:
//! - Panic Dash (i-frames, afterimages, 0.14s Just Dodge hitstop + cooldown refund)
//! - Auto / Manual Aim toggle
//! - 6 Chargeable Active Artifacts & 8 Hotfix Macros
//! - Tech Debt State (0..=100% four-tier scaling, Force Ship, Refactor, Hotfix Revive)
//! - Blue Slack Shield helpers

use mirui::types::Fixed;

use super::pickups::{Pickup, PickupKind};
use super::projectiles::{ProjStyle, Projectile};
use super::synergy::AstFlags;
use super::{
    ARENA_H, ARENA_W, MAX_PICKUPS, MAX_PROJECTILES, MoveInput, Phase, Sim, SimEvent, dist,
};
use crate::data::{ActiveArtifactId, HotfixMacroId, ItemEffect, Stat, TransformTag, WeaponKind};

pub const DASH_COOLDOWN: Fixed = Fixed::from_int(2);
pub const DASH_MIN_COOLDOWN: Fixed = Fixed::from_ratio(11, 10);
pub const DASH_DURATION: Fixed = Fixed::from_ratio(18, 100);
pub const DASH_INVULN: Fixed = Fixed::from_ratio(24, 100);
pub const JUST_DODGE_WINDOW: Fixed = Fixed::from_ratio(15, 100);
pub const JUST_DODGE_HITSTOP: Fixed = Fixed::from_ratio(14, 100);

/// Auto-aim (Brotato-style default) vs Manual pointer / stick aim.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AimMode {
    #[default]
    Auto,
    Manual,
}

/// Four-tier Tech Debt leverage state (0% -> 100% OVERFLOW).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TechDebtState {
    pub pct: u8,
    pub borrowed_count: u16,
    pub collectors_defeated: u8,
    pub collector_active: bool,
    pub clean_reward_claimed: bool,
    pub buck_pass_used: bool,
}

impl TechDebtState {
    /// Four world-state tiers: 0=Clean (0..29), 1=Warning (30..69), 2=RedHot (70..99), 3=Overflow (100).
    pub const fn tier(self) -> u8 {
        match self.pct {
            0..=29 => 0,
            30..=69 => 1,
            70..=99 => 2,
            _ => 3,
        }
    }
}

/// Panic Dash + Just Dodge micro-state (zero heap allocation).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DashState {
    pub cooldown: Fixed,
    pub cooldown_max: Fixed,
    pub timer: Fixed,
    pub just_window: Fixed,
    pub just_triggered: bool,
    pub dir_x: Fixed,
    pub dir_y: Fixed,
    /// Up to 3 golden afterimage stamps `(x, y, remaining_life)`.
    pub afterimages: [(Fixed, Fixed, Fixed); 3],
}

impl Default for DashState {
    fn default() -> Self {
        Self {
            cooldown: Fixed::ZERO,
            cooldown_max: DASH_COOLDOWN,
            timer: Fixed::ZERO,
            just_window: Fixed::ZERO,
            just_triggered: false,
            dir_x: Fixed::ONE,
            dir_y: Fixed::ZERO,
            afterimages: [(Fixed::ZERO, Fixed::ZERO, Fixed::ZERO); 3],
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DecoyState {
    pub active: bool,
    pub x: Fixed,
    pub y: Fixed,
    pub timer: Fixed,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CherryGhost {
    pub active: bool,
    pub weapon: Option<crate::data::WeaponId>,
    pub tier: u8,
    pub timer: Fixed,
    pub cooldown: Fixed,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WorkerTurret {
    pub active: bool,
    pub x: Fixed,
    pub y: Fixed,
    pub timer: Fixed,
    pub cooldown: Fixed,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RevertSnapshot {
    pub valid: bool,
    pub x: Fixed,
    pub y: Fixed,
    pub hp: Fixed,
    pub shield: Fixed,
    pub debt_pct: u8,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ActiveState {
    pub aim_mode: AimMode,
    pub manual_aim_x: Fixed,
    pub manual_aim_y: Fixed,
    pub artifact: Option<ActiveArtifactId>,
    pub charge: u8,
    pub max_charge: u8,
    pub charge_kills: u8,
    pub macro_slot: Option<HotfixMacroId>,
    pub decoy: DecoyState,
    pub rollback_shield_timer: Fixed,
    pub root_mode_timer: Fixed,
    pub cherry_ghost: CherryGhost,
    pub turrets: [WorkerTurret; 3],
    pub revert_ring: [RevertSnapshot; 5],
    pub revert_idx: usize,
    pub revert_accum: Fixed,
    pub hitstop_timer: Fixed,
    /// Bitmask of `ActiveArtifactId`s permanently absorbed by `VoidProjector`.
    pub void_absorbed_mask: u8,
}

impl Default for ActiveState {
    fn default() -> Self {
        Self {
            aim_mode: AimMode::Auto,
            manual_aim_x: ARENA_W * Fixed::HALF,
            manual_aim_y: ARENA_H * Fixed::HALF,
            artifact: Some(ActiveArtifactId::RollbackShield),
            charge: 4,
            max_charge: 4,
            charge_kills: 0,
            macro_slot: Some(HotfixMacroId::HotfixShield),
            decoy: DecoyState::default(),
            rollback_shield_timer: Fixed::ZERO,
            root_mode_timer: Fixed::ZERO,
            cherry_ghost: CherryGhost::default(),
            turrets: [WorkerTurret::default(); 3],
            revert_ring: [RevertSnapshot::default(); 5],
            revert_idx: 0,
            revert_accum: Fixed::ZERO,
            hitstop_timer: Fixed::ZERO,
            void_absorbed_mask: 0,
        }
    }
}

impl Sim {
    /// Add blue Slack Shield, clamped to `player.max_shield`.
    pub fn add_shield(&mut self, amount: Fixed) {
        if amount <= Fixed::ZERO || !self.player.alive {
            return;
        }
        self.player.shield = (self.player.shield + amount).min(self.player.max_shield);
    }

    /// Toggle Auto / Manual weapon targeting.
    pub fn toggle_aim_mode(&mut self) -> AimMode {
        self.focus = None;
        self.active.aim_mode = match self.active.aim_mode {
            AimMode::Auto => AimMode::Manual,
            AimMode::Manual => AimMode::Auto,
        };
        self.active.aim_mode
    }

    /// Update manual aim world coordinates (used when `aim_mode == Manual`).
    pub fn set_manual_aim(&mut self, wx: Fixed, wy: Fixed) {
        let (bw, bh) = self.world_bounds();
        self.active.manual_aim_x = wx.clamp(Fixed::ZERO, bw);
        self.active.manual_aim_y = wy.clamp(Fixed::ZERO, bh);
    }

    /// Equip a chargeable Active Artifact (starts half-charged).
    pub fn equip_active_artifact(&mut self, id: ActiveArtifactId) {
        let cost = id.def().charge_cost;
        self.active.artifact = Some(id);
        self.active.max_charge = cost;
        self.active.charge = cost;
        self.compile_ring();
    }

    /// Equip a single-use Hotfix Macro.
    pub fn grant_hotfix_macro(&mut self, id: HotfixMacroId) {
        self.active.macro_slot = Some(id);
    }

    /// Award `+delta` charge pips to the equipped Active Artifact.
    pub(crate) fn gain_active_charge(&mut self, delta: u8) {
        if self.active.artifact.is_some() {
            self.active.charge = self
                .active
                .charge
                .saturating_add(delta)
                .min(self.active.max_charge);
        }
    }

    /// Trigger Panic Dash (`Shift` / `Right-Click` / `RT` / Touch Dash button).
    pub fn trigger_dash(&mut self, input: MoveInput) -> bool {
        if self.phase != Phase::Arena || !self.player.alive || self.cinematic {
            return false;
        }
        if self.dash.cooldown > Fixed::ZERO || self.dash.timer > Fixed::ZERO {
            return false;
        }
        let mut dx = input.x.clamp(-Fixed::ONE, Fixed::ONE);
        let mut dy = input.y.clamp(-Fixed::ONE, Fixed::ONE);
        let len = (dx * dx + dy * dy).sqrt();
        if len > Fixed::from_ratio(1, 10) {
            dx = dx / len;
            dy = dy / len;
        } else {
            // With no movement input, a manual aim is a deliberate direction.
            // Fall back to facing when the marker is exactly on the hero.
            let mx = self.active.manual_aim_x - self.player.x;
            let my = self.active.manual_aim_y - self.player.y;
            let heading =
                if self.active.aim_mode == AimMode::Manual && (!mx.is_zero() || !my.is_zero()) {
                    Fixed::atan2(my, mx)
                } else {
                    self.player.facing
                };
            dx = Fixed::cos_rad(heading);
            dy = Fixed::sin_rad(heading);
        }
        let haste = Fixed::from_int(self.stat(Stat::Speed) + self.stat(Stat::AttackSpeed)) / 400;
        let mut cd = (DASH_COOLDOWN
            * (Fixed::ONE - haste.clamp(Fixed::ZERO, Fixed::from_ratio(45, 100))))
        .max(DASH_MIN_COOLDOWN);
        if self.tainted_kind() == Some(super::tainted::TaintedKind::GhostAssassin) {
            cd = (cd * Fixed::from_ratio(65, 100)).max(Fixed::from_ratio(4, 10));
        }
        let has_overdrive = self.has_transformation(TransformTag::CrunchOverdrive);
        if has_overdrive {
            cd = (cd * Fixed::from_ratio(70, 100)).max(Fixed::from_ratio(35, 100));
        }
        let (ox, oy) = (self.player.x, self.player.y);
        self.focus = None;
        self.dash.cooldown = cd;
        self.dash.cooldown_max = cd;
        self.dash.timer = DASH_DURATION;
        self.dash.just_window = JUST_DODGE_WINDOW;
        self.dash.just_triggered = false;
        self.dash.dir_x = dx;
        self.dash.dir_y = dy;
        self.player.invuln = self.player.invuln.max(DASH_INVULN);
        self.player.facing = Fixed::atan2(dy, dx);
        // Stamp immediate afterimage at dash origin.
        self.dash.afterimages[0] = (ox, oy, Fixed::from_ratio(3, 10));
        self.tainted_on_dash(ox, oy);
        if has_overdrive {
            // 996 Overdrive 3-piece: dash fires a crimson shockwave and triggers 2.5s hyper-tempo!
            self.overdrive_timer = Fixed::from_ratio(5, 2);
            let wave_dmg = Fixed::from_int(22)
                + Fixed::from_int(self.stat(Stat::Damage).max(0)) * Fixed::from_ratio(2, 5);
            let wave_r = Fixed::from_int(128);
            for ei in 0..self.enemies.len() {
                if !self.enemies[ei].targetable() {
                    continue;
                }
                let ex = self.enemies[ei].x;
                let ey = self.enemies[ei].y;
                if dist(ox, oy, ex, ey) <= wave_r + self.enemies[ei].radius {
                    self.apply_direct_damage(ei, wave_dmg, false, None);
                }
            }
            self.emit(SimEvent::TransformPulse {
                tag: TransformTag::CrunchOverdrive,
                x: ox,
                y: oy,
            });
        }
        self.emit(SimEvent::PlayerDodged { x: ox, y: oy });
        true
    }

    /// Check and reward a Just Dodge when an enemy threat grazes the player
    /// during the opening `0.15s` of Panic Dash.
    pub(crate) fn try_just_dodge(&mut self, threat_x: Fixed, threat_y: Fixed) -> bool {
        if self.dash.just_window <= Fixed::ZERO || self.dash.just_triggered {
            return false;
        }
        self.dash.just_triggered = true;
        self.active.hitstop_timer = JUST_DODGE_HITSTOP;
        // 1. Refund 50% dash cooldown.
        self.dash.cooldown = (self.dash.cooldown * Fixed::HALF).max(Fixed::ZERO);
        // 2. Cut all 6 ring weapon cooldowns by 50% for an instant counter-volley.
        for w in &mut self.weapons {
            w.cooldown = (w.cooldown * Fixed::HALF).max(Fixed::ZERO);
        }
        // 3. +4 blue Slack Shield, +1 Active Artifact charge, and +12% live Boss posture!
        self.add_shield(Fixed::from_int(4));
        self.gain_active_charge(1);
        self.add_live_boss_posture(Fixed::from_int(12));
        // Stamp bright afterimages.
        self.dash.afterimages[1] = (self.player.x, self.player.y, Fixed::from_ratio(45, 100));
        self.dash.afterimages[2] = (
            (self.player.x + threat_x) * Fixed::HALF,
            (self.player.y + threat_y) * Fixed::HALF,
            Fixed::from_ratio(35, 100),
        );
        self.emit(SimEvent::JustDodge {
            x: self.player.x,
            y: self.player.y,
        });
        true
    }

    /// Activate the equipped chargeable Active Artifact (`Space` / `LB` / satellite #1).
    pub fn trigger_active_artifact(&mut self) -> bool {
        if self.phase != Phase::Arena || !self.player.alive || self.cinematic {
            return false;
        }
        let Some(id) = self.active.artifact else {
            return false;
        };
        if self.active.charge < self.active.max_charge {
            return false;
        }
        self.active.charge = 0;
        if id == ActiveArtifactId::VoidProjector {
            self.trigger_void_projector();
        } else {
            self.execute_single_active(id);
        }
        self.emit(SimEvent::ActiveUsed { artifact: id });
        true
    }

    fn trigger_void_projector(&mut self) {
        let (px, py) = (self.player.x, self.player.y);
        let cur_room = self.tower.current_room;
        let mut consumed_pedestals = 0u8;
        let mut absorbed_any_artifact = false;
        let mut stat_stacks = 0i32;

        // 1. Scan active free/unlocked 3D pedestals in the current room (within 360u).
        for pi in 0..super::props::MAX_PEDESTALS {
            let ped = self.world_props.pedestals[pi];
            if !self.can_take_pedestal(ped) || ped.price > 0 {
                continue;
            }
            if self.tower.active && ped.room_id != cur_room {
                continue;
            }
            if dist(px, py, ped.x, ped.y) > Fixed::from_int(360) {
                continue;
            }
            match ped.kind {
                super::shop::OfferKind::ActiveArtifact(other)
                    if other != ActiveArtifactId::VoidProjector =>
                {
                    self.consume_pedestal(pi);
                    self.active.void_absorbed_mask |= 1u8 << (other as u8);
                    absorbed_any_artifact = true;
                    consumed_pedestals = consumed_pedestals.saturating_add(1);
                    self.emit(SimEvent::VoidArtifactAbsorbed { artifact: other });
                }
                _ if consumed_pedestals < 2 => {
                    self.consume_pedestal(pi);
                    consumed_pedestals = consumed_pedestals.saturating_add(1);
                    stat_stacks += 1;
                }
                _ => {}
            }
        }

        if stat_stacks > 0 {
            self.upgrade_bonus[Stat::AttackSpeed as usize] += 6 * stat_stacks;
            self.upgrade_bonus[Stat::CritChance as usize] += 4 * stat_stacks;
            self.extra_shield_bonus += Fixed::from_int(6 * stat_stacks);
            self.recompute_stats();
            self.add_shield(Fixed::from_int(6 * stat_stacks));
            self.emit(SimEvent::VoidStatsBoosted {
                stacks: stat_stacks as u8,
            });
        } else if !absorbed_any_artifact && self.active.void_absorbed_mask == 0 {
            // Classic / empty room fallback: recycle lowest-tier item or grant baseline boost.
            if let Some((idx, _)) = self.items.iter().enumerate().min_by_key(|(_, it)| it.tier) {
                self.items.swap_remove(idx);
                self.upgrade_bonus[Stat::AttackSpeed as usize] += 6;
                self.upgrade_bonus[Stat::CritChance as usize] += 4;
                self.extra_shield_bonus += Fixed::from_int(6);
                self.recompute_stats();
                self.add_shield(Fixed::from_int(6));
            } else {
                self.upgrade_bonus[Stat::AttackSpeed as usize] += 3;
                self.upgrade_bonus[Stat::CritChance as usize] += 2;
                self.extra_shield_bonus += Fixed::from_int(4);
                self.recompute_stats();
                self.add_shield(Fixed::from_int(4));
            }
            self.emit(SimEvent::VoidStatsBoosted { stacks: 1 });
        }

        // 2. Simultaneously chain-fire every permanently absorbed Active Artifact!
        let mask = self.active.void_absorbed_mask;
        if mask != 0 {
            for other in ActiveArtifactId::ALL {
                if other != ActiveArtifactId::VoidProjector && (mask & (1u8 << (other as u8))) != 0
                {
                    self.execute_single_active(other);
                }
            }
        }
    }

    fn execute_single_active(&mut self, id: ActiveArtifactId) {
        let (px, py) = (self.player.x, self.player.y);
        match id {
            ActiveArtifactId::CtrlZDice => {
                // In-place reroll all live 3D pedestals in the room + free shop reroll + lucky crate!
                let rerolled = self.reroll_room_pedestals(u8::MAX);
                self.free_reroll_used = false;
                if rerolled == 0 && self.pickups.len() < MAX_PICKUPS {
                    let (bw, _) = self.world_bounds();
                    self.pickups.push(Pickup {
                        x: (px + Fixed::from_int(32))
                            .clamp(Fixed::from_int(24), bw - Fixed::from_int(24)),
                        y: py,
                        vx: Fixed::ZERO,
                        vy: Fixed::ZERO,
                        kind: PickupKind::Crate,
                        value: 1,
                        age: Fixed::ZERO,
                        magnet: false,
                    });
                }
            }
            ActiveArtifactId::GitRevertHourglass => {
                // Restore oldest valid snapshot (~5s ago), or current fallback.
                let oldest_idx = self.active.revert_idx;
                let snap = if self.active.revert_ring[oldest_idx].valid {
                    self.active.revert_ring[oldest_idx]
                } else {
                    self.active
                        .revert_ring
                        .iter()
                        .copied()
                        .find(|s| s.valid)
                        .unwrap_or_default()
                };
                if snap.valid {
                    let allow_pos = self.tower.active_combat_room.is_none()
                        && self
                            .tower
                            .fits(snap.x, snap.y, self.player.radius, self.mobility());
                    if allow_pos {
                        self.player.x = snap.x;
                        self.player.y = snap.y;
                    }
                    self.player.hp = snap.hp.clamp(Fixed::ONE, self.player.max_hp);
                    self.player.shield = snap.shield.clamp(Fixed::ZERO, self.player.max_shield);
                    self.set_tech_debt(snap.debt_pct);
                    self.player.invuln = self.player.invuln.max(Fixed::ONE);
                }
            }
            ActiveArtifactId::SudoRmRfTerminal => {
                // Wipe all non-boss enemies and all enemy bullets; chunk boss.
                for i in 0..self.enemies.len() {
                    if !self.enemies[i].alive {
                        continue;
                    }
                    if self.enemies[i].guarded_boss() {
                        let dmg = (self.enemies[i].max_hp * Fixed::from_ratio(12, 100))
                            .max(Fixed::from_int(60));
                        self.counter_damage(i, dmg);
                    } else {
                        self.enemies[i].hp = Fixed::ZERO;
                    }
                }
                let mut pi = 0;
                while pi < self.projectiles.len() {
                    if !self.projectiles[pi].from_player {
                        self.projectiles.swap_remove(pi);
                    } else {
                        pi += 1;
                    }
                }
                self.hit_world_prop_opts(
                    px,
                    py,
                    Fixed::from_int(320),
                    Fixed::from_int(200),
                    true,
                    false,
                );
                self.splash_walls(px, py, Fixed::from_int(320), Fixed::from_int(200));
                self.emit(SimEvent::Explosion {
                    x: px,
                    y: py,
                    radius: Fixed::from_int(420),
                    friendly: true,
                });
            }
            ActiveArtifactId::DecoyDummy => {
                self.active.decoy = DecoyState {
                    active: true,
                    x: px,
                    y: py,
                    timer: Fixed::from_int(5),
                };
                self.feats
                    .scores
                    .high(super::RunStat::CritRate, self.crit_percent());
                self.player.invuln = self.player.invuln.max(Fixed::from_ratio(6, 5));
            }
            ActiveArtifactId::RollbackShield => {
                self.active.rollback_shield_timer = Fixed::from_ratio(7, 2);
                self.add_shield(Fixed::from_int(8));
            }
            ActiveArtifactId::VoidProjector => {}
        }
    }

    /// Consume and fire the held single-use Hotfix Macro (`Q` / `RB` / satellite #2).
    pub fn trigger_hotfix_macro(&mut self) -> bool {
        if self.phase != Phase::Arena || !self.player.alive || self.cinematic {
            return false;
        }
        let Some(id) = self.active.macro_slot.take() else {
            return false;
        };
        let (px, py) = (self.player.x, self.player.y);
        match id {
            HotfixMacroId::Kill9 => {
                // Execute highest-HP non-boss enemy, or hit live boss hard.
                let mut best_non_boss = None;
                let mut best_hp = Fixed::ZERO;
                let mut boss_idx = None;
                for (i, e) in self.enemies.iter().enumerate() {
                    if !e.alive {
                        continue;
                    }
                    if e.guarded_boss() {
                        boss_idx = Some(i);
                    } else if e.hp > best_hp {
                        best_hp = e.hp;
                        best_non_boss = Some(i);
                    }
                }
                if let Some(bi) = best_non_boss {
                    let (ex, ey) = (self.enemies[bi].x, self.enemies[bi].y);
                    self.enemies[bi].hp = Fixed::ZERO;
                    self.emit(SimEvent::Explosion {
                        x: ex,
                        y: ey,
                        radius: Fixed::from_int(85),
                        friendly: true,
                    });
                } else if let Some(bi) = boss_idx {
                    let dmg = (self.enemies[bi].max_hp * Fixed::from_ratio(12, 100))
                        .max(Fixed::from_int(80));
                    self.counter_damage(bi, dmg);
                    self.add_boss_posture(bi, Fixed::from_int(35));
                    self.enemies[bi].chill = Fixed::from_ratio(3, 2);
                }
            }
            HotfixMacroId::GitCherryPick => {
                let best = self.weapons.iter().max_by_key(|w| w.tier).copied();
                if let Some(w) = best {
                    self.active.cherry_ghost = CherryGhost {
                        active: true,
                        weapon: Some(w.def),
                        tier: w.tier,
                        timer: Fixed::from_int(15),
                        cooldown: Fixed::ZERO,
                    };
                }
            }
            HotfixMacroId::Chmod777 => {
                // Flag the hidden seam, preserving the undiscovered interior.
                if self.tower.active {
                    self.unlock_vault_doors();
                    self.tower.survey.secret_hint = true;
                }
                self.gain_materials(20);
                if !self.tower.active && self.pickups.len() < MAX_PICKUPS {
                    self.pickups.push(Pickup {
                        x: (px + Fixed::from_int(28))
                            .clamp(Fixed::from_int(24), ARENA_W - Fixed::from_int(24)),
                        y: py,
                        vx: Fixed::ZERO,
                        vy: Fixed::ZERO,
                        kind: PickupKind::Crate,
                        value: 1,
                        age: Fixed::ZERO,
                        magnet: false,
                    });
                }
            }
            HotfixMacroId::OomKiller => {
                let mut cleared = 0i32;
                let mut pi = 0;
                while pi < self.projectiles.len() {
                    if !self.projectiles[pi].from_player {
                        self.projectiles.swap_remove(pi);
                        cleared += 1;
                    } else {
                        pi += 1;
                    }
                }
                self.gain_materials(cleared * 2);
                self.add_shield(Fixed::from_int(cleared.max(6)));
                self.emit(SimEvent::Explosion {
                    x: px,
                    y: py,
                    radius: Fixed::from_int(260),
                    friendly: true,
                });
            }
            HotfixMacroId::HotfixShield => {
                self.player.shield = self.player.max_shield;
                self.player_stun = Fixed::ZERO;
                self.player.invuln = self.player.invuln.max(Fixed::from_ratio(4, 5));
            }
            HotfixMacroId::RefactorClean => {
                self.reduce_tech_debt(35);
            }
            HotfixMacroId::SudoSu => {
                self.active.root_mode_timer = Fixed::from_int(8);
            }
            HotfixMacroId::DockerComposeUp => {
                let (bw, bh) = self.world_bounds();
                for (k, turret) in self.active.turrets.iter_mut().enumerate() {
                    let a = Fixed::from_int(k as i32) * (Fixed::PI * 2 / 3);
                    *turret = WorkerTurret {
                        active: true,
                        x: (px + Fixed::cos_rad(a) * Fixed::from_int(62))
                            .clamp(Fixed::from_int(24), bw - Fixed::from_int(24)),
                        y: (py + Fixed::sin_rad(a) * Fixed::from_int(62))
                            .clamp(Fixed::from_int(24), bh - Fixed::from_int(24)),
                        timer: Fixed::from_int(20),
                        cooldown: Fixed::from_ratio(1, 5),
                    };
                }
            }
        }
        self.emit(SimEvent::MacroUsed { macro_id: id });
        true
    }

    /// Net increase and whether this charge spends the once-per-wave pass.
    /// A purchase cap only limits *new* debt. Hotfixes and robberies may
    /// already have pushed a Zero-Margin Intern above 89%.
    fn debt_charge(&self, raw_delta: u8, for_purchase: bool) -> (u8, bool) {
        let (due, available, pass) = self.debt_terms(raw_delta, for_purchase);
        (due.min(available), pass)
    }

    /// Separate the discounted price from available credit. A vault requires
    /// credit for the entire amount, even for a Zero-Margin Intern.
    pub(super) fn debt_terms(&self, raw_delta: u8, for_purchase: bool) -> (u8, u8, bool) {
        if raw_delta == 0 {
            return (0, 0, false);
        }
        let mut delta = i32::from(raw_delta);
        if self.has_transformation(TransformTag::CapitalDebt) {
            delta = (delta * 75 + 50) / 100;
        }
        if for_purchase && self.has_effect(ItemEffect::FreeReroll) {
            delta = (delta * 80 + 50) / 100;
        }
        if self.daily_mutator() == Some(super::DailyMutator::HighLeverage) {
            delta = (delta * 115 + 50) / 100;
        }
        if self.kpi_protocol.has(super::KpiProtocol::LOAN_SHARK) {
            delta = delta * 3 / 2;
        }
        if self.endless_lap_mutator() == Some(super::EndlessMutator::MidnightDeploy) {
            delta = (delta * 125 + 50) / 100;
        }
        let applied = delta.clamp(1, 100) as u8;
        let prev = self.debt.pct;
        let cap: u8 = if for_purchase
            && self.tainted_kind() == Some(super::tainted::TaintedKind::ZeroMarginIntern)
        {
            89
        } else {
            100
        };
        let available = cap.saturating_sub(prev);
        if available > 0
            && !self.debt.buck_pass_used
            && (self.has_effect(ItemEffect::BuckPass) || self.has_effect(ItemEffect::BlameShield))
        {
            (0, available, true)
        } else {
            (applied, available, false)
        }
    }

    /// Preview the exact increase without consuming a debt pass.
    pub fn preview_tech_debt(&self, raw_delta: u8, for_purchase: bool) -> u8 {
        self.debt_charge(raw_delta, for_purchase).0
    }

    /// Apply the same mitigations and limits as the shop and pedestal preview.
    pub fn add_tech_debt(&mut self, raw_delta: u8, for_purchase: bool) -> u8 {
        let (actual, spend_pass) = self.debt_charge(raw_delta, for_purchase);
        self.debt.buck_pass_used |= spend_pass;
        self.set_tech_debt(self.debt.pct + actual);
        actual
    }

    /// The audit alarm belongs to one continuous stretch at 100%. Paying
    /// down debt cancels an alarm, but cannot despawn a collector in the room.
    /// Revert restores a balance, so it must not apply purchase discounts.
    fn set_tech_debt(&mut self, pct: u8) {
        let pct = pct.min(100);
        self.feats.peak_debt = self.peak_debt().max(pct);
        let delta = i16::from(pct) - i16::from(self.debt.pct);
        let live = self.live_collector();
        self.debt.collector_active = pct == 100 || live;
        if pct < 100 || live {
            self.boss_arena.collector_countdown = Fixed::ZERO;
        }
        if delta == 0 {
            return;
        }
        self.debt.pct = pct;
        if self.tainted_kind() == Some(super::tainted::TaintedKind::LeverageBroker) {
            self.recompute_stats();
        }
        self.emit(SimEvent::TechDebtChanged { pct, delta });
        if pct == 100 && !live {
            self.emit(SimEvent::TechDebtOverflow);
        }
    }

    /// Reduce Tech Debt safely (Refactor, DropDb, RefactorClean, Collector kill).
    pub fn reduce_tech_debt(&mut self, amount: u8) -> u8 {
        let actual = self.debt.pct.min(amount);
        self.set_tech_debt(self.debt.pct - actual);
        actual
    }

    /// Collector trophies apply before the global debt rate, free pass and cap.
    fn base_revive_debt(&self) -> u8 {
        let copies = self.count_effect(ItemEffect::Disclaimer).min(3) as u8;
        35 - 5 * copies
    }

    /// The debt actually incurred after the cap, mitigation and any free pass.
    pub fn revive_cost(&self) -> u8 {
        self.preview_tech_debt(self.base_revive_debt(), false)
    }

    /// An abandoned run is also shown on the results screen, but is final.
    /// Endless Overtime runs have already settled base victory and cannot revive.
    pub fn can_hotfix_revive(&self) -> bool {
        !self.endless_continued && self.phase == Phase::Defeat && self.debt.pct < 100
    }

    /// Resurrects the player right back into the wave with 40% HP + 100% Shield + 2s invuln!
    pub fn hotfix_revive(&mut self) -> bool {
        if !self.can_hotfix_revive() {
            return false;
        }
        self.add_tech_debt(self.base_revive_debt(), false);
        self.player.alive = true;
        self.player.hp = (self.player.max_hp * Fixed::from_ratio(2, 5)).max(Fixed::ONE);
        self.player.shield = self.player.max_shield;
        self.player.invuln = Fixed::from_int(2);
        if self.intern.active {
            self.intern.hurt_cd = self.intern.hurt_cd.max(Fixed::from_int(2));
        }
        self.revives_used = self.revives_used.saturating_add(1);
        self.phase = Phase::Arena;
        // Clear nearby enemy bullets for a fair recovery window.
        let (px, py) = (self.player.x, self.player.y);
        let mut pi = 0;
        while pi < self.projectiles.len() {
            if !self.projectiles[pi].from_player
                && dist(px, py, self.projectiles[pi].x, self.projectiles[pi].y)
                    <= Fixed::from_int(220)
            {
                self.projectiles.swap_remove(pi);
            } else {
                pi += 1;
            }
        }
        self.emit(SimEvent::HotfixRevive {
            debt_pct: self.debt.pct,
        });
        true
    }

    /// Extra crit damage multiplier contributed by Tech Debt (`+pct%` when `pct >= 30`)
    /// plus `BountyHook` (`+12%` per `10%` debt) when applicable.
    pub(crate) fn debt_crit_bonus(&self, bounty_slot: bool) -> Fixed {
        let mut bonus = if self.debt.pct >= 30 {
            let mut base = Fixed::from_int(i32::from(self.debt.pct)) / 100;
            if self.daily_mutator() == Some(super::DailyMutator::HighLeverage) {
                base = base * Fixed::from_ratio(3, 2);
            }
            if self.endless_lap_mutator() == Some(super::EndlessMutator::MidnightDeploy) {
                base = base * Fixed::from_ratio(5, 4);
            }
            base
        } else {
            Fixed::ZERO
        };
        if bounty_slot {
            let steps = i32::from(self.debt.pct / 10);
            bonus += Fixed::from_int(steps * 12) / 100;
        }
        bonus
    }

    /// Tick active combat helpers: dash timers, rollback reflection shield,
    /// decoy taunt, cherry-pick ghost weapon, docker turrets, revert ring buffer.
    pub(crate) fn update_active(&mut self, dt: Fixed) {
        self.dash.cooldown = (self.dash.cooldown - dt).max(Fixed::ZERO);
        self.dash.just_window = (self.dash.just_window - dt).max(Fixed::ZERO);
        for img in &mut self.dash.afterimages {
            if img.2 > Fixed::ZERO {
                img.2 = (img.2 - dt).max(Fixed::ZERO);
            }
        }
        self.active.hitstop_timer = (self.active.hitstop_timer - dt).max(Fixed::ZERO);
        self.active.rollback_shield_timer =
            (self.active.rollback_shield_timer - dt).max(Fixed::ZERO);
        self.active.root_mode_timer = (self.active.root_mode_timer - dt).max(Fixed::ZERO);

        // 1. Revert snapshot ring (records once per second, 5-second history).
        self.active.revert_accum += dt;
        if self.active.revert_accum >= Fixed::ONE {
            self.active.revert_accum = Fixed::ZERO;
            let idx = self.active.revert_idx;
            self.active.revert_ring[idx] = RevertSnapshot {
                valid: true,
                x: self.player.x,
                y: self.player.y,
                hp: self.player.hp,
                shield: self.player.shield,
                debt_pct: self.debt.pct,
            };
            self.active.revert_idx = (idx + 1) % self.active.revert_ring.len();
        }

        // 2. Rollback Shield omni-reflection field.
        if self.active.rollback_shield_timer > Fixed::ZERO {
            self.reflect_nearby_enemy_bullets(Fixed::from_int(92), Fixed::from_int(3));
        }

        // 3. Punch-In Decoy timer (pulls nearby non-boss enemy movement subtly toward decoy).
        if self.active.decoy.active {
            self.active.decoy.timer -= dt;
            if self.active.decoy.timer <= Fixed::ZERO {
                self.active.decoy.active = false;
            } else {
                let (dx, dy) = (self.active.decoy.x, self.active.decoy.y);
                for i in 0..self.enemies.len() {
                    let e = &self.enemies[i];
                    if !e.targetable() {
                        continue;
                    }
                    let d = dist(dx, dy, e.x, e.y);
                    if d > Fixed::from_int(18) && d < Fixed::from_int(360) {
                        let lure = Fixed::from_int(75) * dt;
                        let nx = e.x + (dx - e.x) / d * lure;
                        let ny = e.y + (dy - e.y) / d * lure;
                        self.move_enemy_to(i, nx, ny);
                    }
                }
            }
        }

        // 4. git cherry-pick ghost weapon.
        if self.active.cherry_ghost.active {
            self.active.cherry_ghost.timer -= dt;
            self.active.cherry_ghost.cooldown -= dt;
            if self.active.cherry_ghost.timer <= Fixed::ZERO {
                self.active.cherry_ghost.active = false;
            } else if self.active.cherry_ghost.cooldown <= Fixed::ZERO
                && let Some(wid) = self.active.cherry_ghost.weapon
            {
                let def = wid.def();
                let tier = self.active.cherry_ghost.tier;
                let gx = self.player.x + Fixed::from_int(34);
                let gy = self.player.y - Fixed::from_int(26);
                if let Some(ti) = self.nearest_enemy(gx, gy, def.range + Fixed::from_int(120)) {
                    let aim = Fixed::atan2(self.enemies[ti].y - gy, self.enemies[ti].x - gx);
                    let base = def.damage[(tier.saturating_sub(1) as usize).min(3)];
                    let (dmg, crit) = self.compute_hit(base, WeaponKind::Ranged, def.crit_mult);
                    self.active.cherry_ghost.cooldown =
                        def.cooldown[(tier.saturating_sub(1) as usize).min(3)];
                    if self.projectiles.len() < MAX_PROJECTILES {
                        self.projectiles.push(Projectile {
                            x: gx,
                            y: gy,
                            vx: Fixed::cos_rad(aim) * Fixed::from_int(520),
                            vy: Fixed::sin_rad(aim) * Fixed::from_int(520),
                            radius: Fixed::from_int(6),
                            damage: dmg,
                            crit,
                            pierce_left: def.pierce,
                            life: Fixed::from_ratio(6, 5),
                            from_player: true,
                            weapon: Some(wid),
                            style: ProjStyle::Copy,
                            explosion: def.explosion_radius,
                            burn: def.burn,
                            chill: def.chill,
                            chain: def.chain,
                            last_hit: 0,
                            hit_count: 0,
                            len: Fixed::ZERO,
                            path: [(Fixed::ZERO, Fixed::ZERO); 8],
                            path_n: 0,
                            accel: Fixed::ZERO,
                            sway: Fixed::ZERO,
                            delay: Fixed::ZERO,
                            ast: AstFlags::EMPTY,
                            slot: super::NO_RING_SLOT,
                            recurse_depth: 0,
                            bounce_left: 0,
                            orbit_timer: Fixed::ZERO,
                            orbit_angle: Fixed::ZERO,
                        });
                    }
                }
            }
        }

        // 5. docker-compose up worker turrets.
        for k in 0..self.active.turrets.len() {
            if !self.active.turrets[k].active {
                continue;
            }
            self.active.turrets[k].timer -= dt;
            self.active.turrets[k].cooldown -= dt;
            if self.active.turrets[k].timer <= Fixed::ZERO {
                self.active.turrets[k].active = false;
                continue;
            }
            if self.active.turrets[k].cooldown <= Fixed::ZERO {
                let (tx, ty) = (self.active.turrets[k].x, self.active.turrets[k].y);
                if let Some(ti) = self.nearest_enemy(tx, ty, Fixed::from_int(380)) {
                    let aim = Fixed::atan2(self.enemies[ti].y - ty, self.enemies[ti].x - tx);
                    let base = Fixed::from_int(10 + self.wave as i32 * 2);
                    let (dmg, crit) =
                        self.compute_hit(base, WeaponKind::Ranged, Fixed::from_ratio(3, 2));
                    self.active.turrets[k].cooldown = Fixed::from_ratio(11, 20);
                    if self.projectiles.len() < MAX_PROJECTILES {
                        self.projectiles.push(Projectile {
                            x: tx,
                            y: ty,
                            vx: Fixed::cos_rad(aim) * Fixed::from_int(480),
                            vy: Fixed::sin_rad(aim) * Fixed::from_int(480),
                            radius: Fixed::from_int(5),
                            damage: dmg,
                            crit,
                            pierce_left: 0,
                            life: Fixed::ONE,
                            from_player: true,
                            weapon: None,
                            style: ProjStyle::Spark,
                            explosion: Fixed::ZERO,
                            burn: Fixed::ZERO,
                            chill: Fixed::ZERO,
                            chain: 0,
                            last_hit: 0,
                            hit_count: 0,
                            len: Fixed::ZERO,
                            path: [(Fixed::ZERO, Fixed::ZERO); 8],
                            path_n: 0,
                            accel: Fixed::ZERO,
                            sway: Fixed::ZERO,
                            delay: Fixed::ZERO,
                            ast: AstFlags::EMPTY,
                            slot: super::NO_RING_SLOT,
                            recurse_depth: 0,
                            bounce_left: 0,
                            orbit_timer: Fixed::ZERO,
                            orbit_angle: Fixed::ZERO,
                        });
                    }
                }
            }
        }
    }
}
