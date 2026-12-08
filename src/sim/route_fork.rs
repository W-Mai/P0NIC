//! Classic Arena Next-Wave Route Forks: 3 selectable high-contrast corporate
//! work-order cards offered inside the shop before waves 3..20, giving Classic
//! 20-wave runs rich risk-reward variety without slowing down pacing.

use mirui::types::Fixed;

use super::props::{PropKind, SurfaceKind};
use super::{ARENA_H, ARENA_W, Phase, Sim, SimEvent};
use crate::data::{EnemyId, HotfixMacroId, ItemPool, MiddlewareId};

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
    pub choices: [RouteForkKind; 3],
    pub selected: u8,
    pub active: RouteForkKind,
    /// Upcoming shop discount percentage (`0` normally, `30` after winning `CapitalGamble`).
    pub shop_discount_pct: u8,
}

impl Default for RouteForkState {
    fn default() -> Self {
        Self {
            choices: [
                RouteForkKind::StandardSprint,
                RouteForkKind::EliteBounty,
                RouteForkKind::PantryIncident,
            ],
            selected: 0,
            active: RouteForkKind::StandardSprint,
            shop_discount_pct: 0,
        }
    }
}

impl Sim {
    /// Roll 3 distinct Route Fork options for the next Classic wave (`StandardSprint`
    /// stays in slot 0 as the safe baseline; slots 1-2 offer two distinct risk-reward forks).
    /// Uses a derived deterministic RNG so UI fork rolls never perturb arena spawn RNG.
    pub(crate) fn roll_route_forks(&mut self) {
        self.route_fork.selected = 0;
        let next_wave = self.wave + 1;
        let pool_len = if next_wave >= 11 { 5usize } else { 4usize };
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
        let mut b = fork_rng.below(pool_len as u32) as usize;
        if b == a {
            b = (a + 1) % pool_len;
        }
        self.route_fork.choices = [RouteForkKind::StandardSprint, specials[a], specials[b]];
    }

    /// Select one of the 3 Route Fork cards (`0..3`) while in the Shop.
    pub fn select_route_fork(&mut self, index: usize) -> bool {
        if self.phase != Phase::Shop || self.tower.active || index >= 3 {
            return false;
        }
        self.route_fork.selected = index as u8;
        true
    }

    /// Apply the selected Route Fork at the start of Classic waves `>= 3`.
    pub(crate) fn apply_active_route_fork_start(&mut self) {
        if self.tower.active {
            return;
        }
        // Shop discount only lasts for the shop right after CapitalGamble.
        self.route_fork.shop_discount_pct = 0;
        if self.wave < 3 {
            self.route_fork.active = RouteForkKind::StandardSprint;
            self.world_props.clear();
            return;
        }
        let chosen = self.route_fork.choices[usize::from(self.route_fork.selected).min(2)];
        self.route_fork.active = chosen;
        let (cx, cy) = (ARENA_W * Fixed::HALF, ARENA_H * Fixed::HALF);
        match chosen {
            RouteForkKind::StandardSprint => {
                self.spawn_classic_wave_props();
            }
            RouteForkKind::EliteBounty => {
                self.spawn_classic_wave_props();
                self.spawn_enemy(EnemyId::Runner, Fixed::from_int(220), cy, true);
                self.spawn_enemy(EnemyId::Shooter, ARENA_W - Fixed::from_int(220), cy, true);
            }
            RouteForkKind::PantryIncident => {
                self.world_props.clear();
                self.spawn_surface(SurfaceKind::Coffee, cx, cy, Fixed::from_int(150));
                self.spawn_prop(PropKind::CoffeeMachine, cx - Fixed::from_int(210), cy, 0);
                self.spawn_prop(PropKind::CoffeeMachine, cx + Fixed::from_int(210), cy, 0);
                self.spawn_prop(PropKind::LootServerBlue, cx, cy - Fixed::from_int(210), 0);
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
            RouteForkKind::CapitalGamble => {
                self.spawn_classic_wave_props();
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
            }
            RouteForkKind::DoubleTrouble => {
                self.spawn_classic_wave_props();
                let u1 = self.spawn_enemy(EnemyId::TheDeadline, Fixed::from_int(280), cy, false);
                let u2 =
                    self.spawn_enemy(EnemyId::Butcher, ARENA_W - Fixed::from_int(280), cy, false);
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

    /// Pay out the active Route Fork completion reward at the end of a Classic wave!
    pub(crate) fn apply_active_route_fork_reward(&mut self) {
        if self.tower.active || self.wave < 3 {
            return;
        }
        match self.route_fork.active {
            RouteForkKind::StandardSprint => {
                let bonus = (self.player.materials * 15 / 100).clamp(12, 60);
                self.player.materials += bonus;
            }
            RouteForkKind::EliteBounty => {
                let mw = MiddlewareId::ALL[self.rng.below(MiddlewareId::COUNT as u32) as usize];
                if !self.grant_middleware(mw, 3) {
                    let pick = self.rng.below(HotfixMacroId::COUNT as u32) as usize;
                    self.active.macro_slot = Some(HotfixMacroId::ALL[pick]);
                    self.player.materials += 40;
                }
            }
            RouteForkKind::PantryIncident => {
                self.player.shield = self.player.max_shield;
                let tier = self.roll_tier().max(2);
                let id = self.meta_pick_item_pool(ItemPool::RuleBreaker);
                self.grant_item(id, tier);
                self.emit(SimEvent::CrateOpened { item: id, tier });
            }
            RouteForkKind::CapitalGamble => {
                self.player.materials += 100;
                self.reduce_tech_debt(25);
                self.route_fork.shop_discount_pct = 30;
            }
            RouteForkKind::ServerAnomaly => {
                let refill = self.player.max_shield * Fixed::HALF;
                self.add_shield(refill);
                self.gain_active_charge(1);
            }
            RouteForkKind::DoubleTrouble => {
                for _ in 0..2 {
                    let id = self.meta_pick_item_pool(ItemPool::RuleBreaker);
                    self.grant_item(id, 4);
                    self.emit(SimEvent::CrateOpened { item: id, tier: 4 });
                }
            }
        }
    }
}
