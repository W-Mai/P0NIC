//! Classic Arena Next-Wave Route Forks: 3 selectable high-contrast corporate
//! work-order cards offered before non-boss waves 2..19, giving Classic
//! 20-wave runs rich risk-reward variety without slowing down pacing.

use mirui::types::Fixed;

use super::props::{PropKind, SurfaceKind};
use super::{ARENA_H, ARENA_W, Phase, Sim, SimEvent};
use crate::data::{EnemyId, HotfixMacroId, ItemPool, MiddlewareId, WAVE_COUNT, WAVES};

pub const CAPTURE_RADIUS: Fixed = Fixed::from_int(115);
pub const CAPTURE_TIME: Fixed = Fixed::from_int(4);
pub const BOUNTY_SECONDS: i32 = 25;
pub const TWIN_MIN_WAVE: u32 = 11;

/// Shared by the shop, controls and simulation. Scripted boss encounters
/// must never stack a second contract (including the default pay bonus).
pub fn is_route_wave(wave: u32) -> bool {
    (2..WAVE_COUNT).contains(&wave) && WAVES[wave as usize - 1].boss.is_none()
}

pub fn offers_routes(tower: bool, cleared_wave: u32) -> bool {
    !tower && is_route_wave(cleared_wave.saturating_add(1))
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BountyPrize {
    #[default]
    None,
    Plugin,
    Macro,
    Credits,
}

/// Also retained through level-up and shopping for the previous wave's receipt.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RouteProgress {
    pub enabled: bool,
    /// Only the kill path sets these bits. A despawn or empty spawn slot is never a kill.
    pub defeated: u8,
    pub collected: i32,
    pub bounty_prize: BountyPrize,
    pub pantry_tier: u8,
    pub debt_paid: u8,
}

impl RouteProgress {
    pub fn kills(self) -> u32 {
        self.defeated.count_ones()
    }

    /// Pay once on this wave's earnings, without compounding the existing wallet.
    pub fn sprint_bonus(self) -> i32 {
        (i64::from(self.collected) * 15 / 100) as i32
    }
}

/// One of the 6 Classic Mode Next-Wave Route Fork modifiers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum RouteForkKind {
    #[default]
    StandardSprint = 0,
    EliteBounty = 1,
    PantryIncident = 2,
    CapitalGamble = 3,
    ServerAnomaly = 4,
    DoubleTrouble = 5,
}

impl RouteForkKind {
    pub const ALL: [Self; 6] = [
        Self::StandardSprint,
        Self::EliteBounty,
        Self::PantryIncident,
        Self::CapitalGamble,
        Self::ServerAnomaly,
        Self::DoubleTrouble,
    ];
}

/// Fixed-size zero-alloc Route Fork selection & active wave state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RouteForkState {
    pub progress: RouteProgress,
    pub choices: [RouteForkKind; 3],
    pub selected: u8,
    pub active: RouteForkKind,
    /// Upcoming shop discount percentage (`0` normally, `30` after winning `CapitalGamble`).
    pub shop_discount_pct: u8,
    /// `PantryIncident` 4.0s center capture circle progress (`0..4s`) & completion flag.
    pub pantry_progress: Fixed,
    pub pantry_spawn_cd: Fixed,
    pub pantry_done: bool,
    /// `EliteBounty` 2 affixed bounty elite UIDs, 25s timer & completion flag.
    pub bounty_uids: [u32; 2],
    pub bounty_timer: Fixed,
    pub bounty_done: bool,
    /// `DoubleTrouble` 2 simultaneous mid-boss UIDs & T4 pedestal drop flag.
    pub double_uids: [u32; 2],
    pub double_done: bool,
}

impl Default for RouteForkState {
    fn default() -> Self {
        Self {
            progress: RouteProgress::default(),
            choices: [
                RouteForkKind::StandardSprint,
                RouteForkKind::EliteBounty,
                RouteForkKind::PantryIncident,
            ],
            selected: 0,
            active: RouteForkKind::StandardSprint,
            shop_discount_pct: 0,
            pantry_progress: Fixed::ZERO,
            pantry_spawn_cd: Fixed::ZERO,
            pantry_done: false,
            bounty_uids: [0; 2],
            bounty_timer: Fixed::ZERO,
            bounty_done: false,
            double_uids: [0; 2],
            double_done: false,
        }
    }
}

impl Sim {
    /// Roll 3 distinct Route Fork options for the next Classic wave (`StandardSprint`
    /// stays in slot 0 as the safe baseline; slots 1-2 offer two distinct risk-reward forks).
    /// Uses a derived deterministic RNG so UI fork rolls never perturb arena spawn RNG.
    pub(crate) fn roll_route_forks(&mut self) {
        self.route_fork.selected = 0;
        if !offers_routes(self.tower.active, self.wave) {
            self.route_fork.choices = [RouteForkKind::StandardSprint; 3];
            return;
        }
        let next_wave = self.wave + 1;
        let pool_len = if next_wave >= TWIN_MIN_WAVE {
            5usize
        } else {
            4usize
        };
        let specials = [
            RouteForkKind::EliteBounty,
            RouteForkKind::PantryIncident,
            RouteForkKind::CapitalGamble,
            RouteForkKind::ServerAnomaly,
            RouteForkKind::DoubleTrouble,
        ];
        let mut fork_rng = super::rng::Rng::new(
            self.config.seed
                ^ (u64::from(next_wave).wrapping_mul(0x9E37_79B9_7F4A_7C15))
                ^ 0x464F_524B_5F56_3400,
        );
        let a = fork_rng.below(pool_len as u32) as usize;
        let b = (a + 1 + fork_rng.below((pool_len - 1) as u32) as usize) % pool_len;
        self.route_fork.choices = [RouteForkKind::StandardSprint, specials[a], specials[b]];
    }

    /// Select one of the 3 Route Fork cards (`0..3`) while in the Shop.
    pub fn select_route_fork(&mut self, index: usize) -> bool {
        if self.phase != Phase::Shop
            || !offers_routes(self.tower.active, self.wave)
            || index >= 3
            || (self.route_fork.choices[index] == RouteForkKind::DoubleTrouble
                && self.wave + 1 < TWIN_MIN_WAVE)
        {
            return false;
        }
        self.route_fork.selected = index as u8;
        true
    }

    /// Apply the selection once and reset every wave-local counter, including
    /// the one-shop discount. A restored shop may predate the boss restrictions.
    pub(crate) fn apply_active_route_fork_start(&mut self) {
        if self.tower.active {
            return;
        }
        let enabled = is_route_wave(self.wave);
        let mut chosen = self.route_fork.choices[usize::from(self.route_fork.selected).min(2)];
        if !enabled || (chosen == RouteForkKind::DoubleTrouble && self.wave < TWIN_MIN_WAVE) {
            chosen = RouteForkKind::StandardSprint;
        }
        self.route_fork = RouteForkState {
            choices: self.route_fork.choices,
            selected: self.route_fork.selected,
            active: chosen,
            progress: RouteProgress {
                enabled,
                ..Default::default()
            },
            pantry_spawn_cd: Fixed::from_ratio(6, 5),
            bounty_timer: self.wave_len.min(Fixed::from_int(BOUNTY_SECONDS)),
            ..Default::default()
        };
        self.layout_classic_floor(chosen);
        let (cx, cy) = (ARENA_W * Fixed::HALF, ARENA_H * Fixed::HALF);
        match chosen {
            RouteForkKind::StandardSprint | RouteForkKind::CapitalGamble => {
                self.spawn_classic_wave_props();
            }
            RouteForkKind::EliteBounty => {
                self.spawn_classic_wave_props();
                let u1 = self.spawn_enemy(EnemyId::Runner, Fixed::from_int(220), cy, true);
                let u2 =
                    self.spawn_enemy(EnemyId::Shooter, ARENA_W - Fixed::from_int(220), cy, true);
                self.route_fork.bounty_uids = [u1, u2];
                // The runner has Swift. The shooter carries a reinforced shell.
                if let Some(e) = self.enemies.iter_mut().find(|e| e.uid == u2) {
                    e.max_hp = e.max_hp * Fixed::from_ratio(13, 10);
                    e.hp = e.max_hp;
                }
            }
            RouteForkKind::PantryIncident => {
                self.world_props.clear();
                self.spawn_surface(SurfaceKind::Coffee, cx, cy, Fixed::from_int(92));
                self.spawn_prop(PropKind::CoffeeMachine, cx - Fixed::from_int(210), cy, 0);
                self.spawn_prop(PropKind::CoffeeMachine, cx + Fixed::from_int(210), cy, 0);
                self.spawn_prop(PropKind::LootServerBlue, cx, cy - Fixed::from_int(210), 0);
                self.dress_classic_office_campus(false);
                for k in 0..4 {
                    let ox = if k % 2 == 0 { -260 } else { 260 };
                    let oy = if k < 2 { -180 } else { 180 };
                    self.spawn_enemy(
                        EnemyId::Hakimi,
                        cx + Fixed::from_int(ox),
                        cy + Fixed::from_int(oy),
                        false,
                    );
                }
            }
            RouteForkKind::ServerAnomaly => {
                self.world_props.clear();
                self.spawn_prop(
                    PropKind::CryoTank,
                    cx - Fixed::from_int(240),
                    cy - Fixed::from_int(140),
                    0,
                );
                self.spawn_prop(
                    PropKind::CryoTank,
                    cx + Fixed::from_int(240),
                    cy + Fixed::from_int(140),
                    0,
                );
                self.spawn_prop(
                    PropKind::ExplosiveBattery,
                    cx + Fixed::from_int(240),
                    cy - Fixed::from_int(140),
                    0,
                );
                self.spawn_prop(
                    PropKind::ExplosiveBattery,
                    cx - Fixed::from_int(240),
                    cy + Fixed::from_int(140),
                    0,
                );
                self.spawn_prop(PropKind::LootServerBlue, cx, cy - Fixed::from_int(230), 0);
                self.spawn_prop(PropKind::LootServerBlue, cx, cy + Fixed::from_int(230), 0);
                self.dress_classic_office_campus(false);
            }
            RouteForkKind::DoubleTrouble => {
                self.spawn_classic_wave_props();
                let pool = [
                    EnemyId::TheDeadline,
                    EnemyId::Butcher,
                    EnemyId::KunIdol,
                    EnemyId::ScopeCreep,
                    EnemyId::Brood,
                    EnemyId::MilkFrogKing,
                    EnemyId::TheBurnout,
                    EnemyId::Golem,
                    EnemyId::PieChartOverlord,
                ];
                let a = (self.rng.below(pool.len() as u32) as usize) % pool.len();
                let b = (a + 1 + (self.rng.below((pool.len() - 1) as u32) as usize)) % pool.len();
                let u1 = self.spawn_enemy(pool[a], Fixed::from_int(280), cy, false);
                let u2 = self.spawn_enemy(pool[b], ARENA_W - Fixed::from_int(280), cy, false);
                self.route_fork.double_uids = [u1, u2];
                // Double Trouble twins spawn at 65% HP each for balanced intensity!
                for e in &mut self.enemies {
                    if e.uid == u1 || e.uid == u2 {
                        e.max_hp = e.max_hp * Fixed::from_ratio(65, 100);
                        e.hp = e.max_hp;
                    }
                }
            }
        }
    }

    pub(crate) fn record_route_kill(&mut self, uid: u32) {
        if !self.route_fork.progress.enabled || uid == 0 {
            return;
        }
        let targets = match self.route_fork.active {
            RouteForkKind::EliteBounty if self.route_fork.bounty_timer > Fixed::ZERO => {
                self.route_fork.bounty_uids
            }
            RouteForkKind::DoubleTrouble => self.route_fork.double_uids,
            _ => return,
        };
        if let Some(i) = targets.iter().position(|&target| target == uid) {
            self.route_fork.progress.defeated |= 1 << i;
        }
    }

    fn grant_bounty_prize(&mut self) -> BountyPrize {
        let id = MiddlewareId::ALL[self.rng.below(MiddlewareId::COUNT as u32) as usize];
        if self.grant_middleware(id, 3) {
            return BountyPrize::Plugin;
        }
        // A full ring may still have a T3 that can merge in place.
        if let Some(existing) = self
            .middlewares
            .iter()
            .flatten()
            .find(|m| m.tier == 3)
            .copied()
            && self.grant_middleware(existing.id, 3)
        {
            return BountyPrize::Plugin;
        }
        if self.active.macro_slot.is_none() {
            let pick = self.rng.below(HotfixMacroId::COUNT as u32) as usize;
            let macro_id = HotfixMacroId::ALL[pick];
            self.active.macro_slot = Some(macro_id);
            self.emit(SimEvent::MacroGained { macro_id });
            return BountyPrize::Macro;
        }
        // Never silently overwrite the player's equipped hotfix.
        self.gain_materials(40);
        BountyPrize::Credits
    }

    /// Resolve kills before expiring the timer, so the final playable tick counts.
    pub(crate) fn update_route_fork(&mut self, dt: Fixed) {
        if !self.route_fork.progress.enabled || self.cinematic || self.player.hp <= Fixed::ZERO {
            return;
        }
        let (cx, cy) = (ARENA_W * Fixed::HALF, ARENA_H * Fixed::HALF);
        match self.route_fork.active {
            RouteForkKind::PantryIncident if !self.route_fork.pantry_done => {
                let d = super::dist(self.player.x, self.player.y, cx, cy);
                if d <= CAPTURE_RADIUS {
                    self.route_fork.pantry_progress =
                        (self.route_fork.pantry_progress + dt).min(CAPTURE_TIME);
                    self.route_fork.pantry_spawn_cd -= dt;
                    if self.route_fork.pantry_spawn_cd <= Fixed::ZERO {
                        self.route_fork.pantry_spawn_cd = Fixed::from_ratio(6, 5);
                        let a = self.rng.range(Fixed::ZERO, Fixed::PI * 2);
                        let sx = (cx + Fixed::cos_rad(a) * Fixed::from_int(290))
                            .clamp(Fixed::from_int(40), ARENA_W - Fixed::from_int(40));
                        let sy = (cy + Fixed::sin_rad(a) * Fixed::from_int(220))
                            .clamp(Fixed::from_int(40), ARENA_H - Fixed::from_int(40));
                        self.spawn_enemy(EnemyId::Hakimi, sx, sy, false);
                    }
                    if self.route_fork.pantry_progress >= CAPTURE_TIME {
                        self.route_fork.pantry_done = true;
                        let tier = self.roll_tier().max(2);
                        let id = self.meta_pick_item_pool(ItemPool::RuleBreaker);
                        if self.grant_crate(id, tier) {
                            self.route_fork.progress.pantry_tier = tier;
                        }
                        self.player.shield = self.player.max_shield;
                        self.emit(SimEvent::Explosion {
                            x: cx,
                            y: cy,
                            radius: Fixed::from_int(140),
                            friendly: true,
                        });
                    }
                } else {
                    self.route_fork.pantry_progress =
                        (self.route_fork.pantry_progress - dt * Fixed::HALF).max(Fixed::ZERO);
                }
            }
            RouteForkKind::EliteBounty if !self.route_fork.bounty_done => {
                if self.route_fork.progress.kills() == 2
                    && self.route_fork.bounty_timer > Fixed::ZERO
                {
                    self.route_fork.bounty_done = true;
                    self.route_fork.progress.bounty_prize = self.grant_bounty_prize();
                } else {
                    self.route_fork.bounty_timer =
                        (self.route_fork.bounty_timer - dt).max(Fixed::ZERO);
                }
            }
            RouteForkKind::DoubleTrouble
                if !self.route_fork.double_done && self.route_fork.progress.kills() == 2 =>
            {
                self.route_fork.double_done = true;
                for side in [-1i32, 1i32] {
                    let id = self.meta_pick_item_pool(ItemPool::RuleBreaker);
                    if !self.spawn_pedestal(
                        super::shop::OfferKind::Item(id, 4),
                        cx + Fixed::from_int(side * 90),
                        cy,
                        0,
                        0,
                        false,
                        true,
                    ) {
                        self.grant_crate(id, 4);
                    }
                }
            }
            _ => {}
        }
    }

    /// Both pickup and wave-end collection use this path, including unclaimed
    /// material on the floor. Selling gear or spending savings has no effect.
    pub(crate) fn collect_material(&mut self, amount: i32) {
        self.earn_wave_income(amount);
        self.gain_xp(amount);
    }

    pub(crate) fn earn_wave_income(&mut self, amount: i32) {
        self.gain_materials(amount);
        if self.route_fork.progress.enabled
            && self.route_fork.active == RouteForkKind::StandardSprint
        {
            self.route_fork.progress.collected += amount;
        }
    }

    pub(super) fn is_twin_pedestal(&self, pi: usize) -> bool {
        let ped = self.world_props.pedestals[pi];
        !self.tower.active
            && self.route_fork.active == RouteForkKind::DoubleTrouble
            && self.route_fork.double_done
            && ped.active
            && ped.is_angel
            && ped.price == 0
            && ped.room_id == 0
    }

    pub(crate) fn is_twin_drop(&self, pi: usize) -> bool {
        self.is_twin_pedestal(pi)
            && matches!(
                self.world_props.pedestals[pi].kind,
                super::shop::OfferKind::Item(_, 4)
            )
    }

    pub(crate) fn apply_active_route_fork_reward(&mut self) {
        if !self.route_fork.progress.enabled {
            return;
        }
        match self.route_fork.active {
            RouteForkKind::StandardSprint => {
                self.gain_materials(self.route_fork.progress.sprint_bonus());
            }
            RouteForkKind::CapitalGamble => {
                self.gain_materials(100);
                self.route_fork.progress.debt_paid = self.reduce_tech_debt(25);
                self.route_fork.shop_discount_pct = 30;
            }
            RouteForkKind::ServerAnomaly => {
                self.add_shield(self.player.max_shield * Fixed::HALF);
                self.gain_active_charge(1);
            }
            RouteForkKind::DoubleTrouble if self.route_fork.double_done => {
                // Only settle the two earned drops that are still on the floor.
                for pi in 0..super::props::MAX_PEDESTALS {
                    if self.is_twin_drop(pi) {
                        self.claim_pedestal(pi, false);
                    }
                }
            }
            // Objective rewards are issued at completion, never on despawn.
            _ => {}
        }
    }
}
