//! Tainted Roster (`里·黑化角色`): 10 bespoke rule-rewriting alternate forms
//! (plus a Dark-Side Overclock kit for the rest of the 18-hero roster), unlocked
//! by breaching the 3F/4F Secret Room Dark Closet or clearing a run with that hero.

use mirui::types::Fixed;

use super::active::DecoyState;
use super::props::{ElementStimulus, MAX_PEDESTALS, SurfaceKind};
use super::synergy::AstFlags;
use super::{Sim, SimEvent, dist};
use crate::data::{ActiveArtifactId, CharacterId, HotfixMacroId, ItemPool, MiddlewareId, WeaponId};

pub const TAINTED_ARCHITECT_ITEM_CAP: usize = 8;

/// Which rule-rewriting Tainted kit applies when `sim.tainted == true`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TaintedKind {
    /// Tainted Allrounder: 1 real HP, +20 auto-refreshing shield, flight, CtrlZDice, debt purchases capped at 89%.
    ZeroMarginIntern,
    /// Tainted Ranger: 8-item cap with +35% amplified item stats & cycling 3D pedestals.
    MinimalistArchitect,
    /// Tainted Warrior: +60% melee range, +80% melee dmg, 3x bowling knockback & wall/prop shockwaves.
    BerserkMonk,
    /// Tainted Engineer: starts 50% Debt + 200 coins, debt scales dmg/crit, elite/boss kills refund 2x coins & -10% debt.
    LeverageBroker,
    /// Tainted Mage: every 6-ring weapon mutates random glitch AstFlags each wave/floor.
    NullGlitchEntity,
    /// Tainted Tank: dismantles pedestals & clears into Blueprints; every 4 forges guaranteed T4 gear!
    BlueprintPm,
    /// Tainted Assassin: starts Rollback Shield, -35% Dash CD; every Dash drops a live Decoy + 4 Shield.
    GhostAssassin,
    /// Tainted RubberDuck: starts T2 CoffeePump; spawns Iced Americano each room/wave, puddles regen +4 Shield/s.
    ZenDuck,
    /// Tainted Burnout: starts T2 OverheatSlot + 10 Max Shield; Dash drops Burning Oil, shield hit blasts fire.
    OvertimePyro,
    /// Tainted GarbageCollector: starts T2 GcSingularity; every 8 kills collapses a Black Hole + 10 materials.
    GcReaper,
    /// Universal Dark-Side Overclock for the remaining 8 heroes (+25% dmg, -15% max HP, free Hotfix Macro).
    DarkOverclock,
}

/// Map any character to its Tainted archetype.
pub const fn tainted_kind(character: CharacterId) -> TaintedKind {
    match character {
        CharacterId::Allrounder => TaintedKind::ZeroMarginIntern,
        CharacterId::Ranger => TaintedKind::MinimalistArchitect,
        CharacterId::Warrior => TaintedKind::BerserkMonk,
        CharacterId::Engineer => TaintedKind::LeverageBroker,
        CharacterId::Mage => TaintedKind::NullGlitchEntity,
        CharacterId::Tank => TaintedKind::BlueprintPm,
        CharacterId::Assassin => TaintedKind::GhostAssassin,
        CharacterId::RubberDuck => TaintedKind::ZenDuck,
        CharacterId::Burnout => TaintedKind::OvertimePyro,
        CharacterId::GarbageCollector => TaintedKind::GcReaper,
        _ => TaintedKind::DarkOverclock,
    }
}

impl Sim {
    /// Active Tainted archetype if this run was launched in Tainted mode.
    pub const fn tainted_kind(&self) -> Option<TaintedKind> {
        if self.tainted {
            Some(tainted_kind(self.config.character))
        } else {
            None
        }
    }

    /// Apply starting run mutations for Tainted Heroes.
    pub(crate) fn apply_tainted_run_start(&mut self) {
        let Some(kind) = self.tainted_kind() else {
            return;
        };
        match kind {
            TaintedKind::ZeroMarginIntern => {
                self.equip_active_artifact(ActiveArtifactId::CtrlZDice);
                self.player.max_hp = Fixed::ONE;
                self.player.hp = Fixed::ONE;
                self.player.shield = self.player.max_shield;
            }
            TaintedKind::LeverageBroker => {
                self.player.materials += 200;
                self.add_tech_debt(50, false);
            }
            TaintedKind::NullGlitchEntity => {
                self.tainted_glitch_epoch = 1;
                self.compile_ring();
            }
            TaintedKind::DarkOverclock => {
                let pick = (self.config.character as usize) % HotfixMacroId::COUNT;
                self.active.macro_slot = Some(HotfixMacroId::ALL[pick]);
            }
            TaintedKind::BlueprintPm => {
                self.blueprint_frags = 1;
            }
            TaintedKind::GhostAssassin => {
                self.equip_active_artifact(ActiveArtifactId::RollbackShield);
            }
            TaintedKind::ZenDuck => {
                self.grant_middleware(MiddlewareId::EspressoPump, 2);
                let (px, py) = (self.player.x, self.player.y);
                self.spawn_surface(SurfaceKind::IcedAmericano, px, py, Fixed::from_int(56));
            }
            TaintedKind::OvertimePyro => {
                self.grant_middleware(MiddlewareId::FlameBarrel, 2);
                self.extra_shield_bonus += Fixed::from_int(10);
                self.recompute_stats();
                self.player.shield = self.player.max_shield;
            }
            TaintedKind::GcReaper => {
                self.grant_middleware(MiddlewareId::GcBlackHole, 2);
            }
            TaintedKind::MinimalistArchitect | TaintedKind::BerserkMonk => {}
        }
    }

    /// Triggered on every Classic wave start or Tower floor/room clear.
    pub(crate) fn tainted_wave_or_room_hook(&mut self) {
        let Some(kind) = self.tainted_kind() else {
            return;
        };
        match kind {
            TaintedKind::ZeroMarginIntern => {
                let top = self.player.max_shield;
                self.player.shield = top;
            }
            TaintedKind::NullGlitchEntity => {
                self.tainted_glitch_epoch = self.tainted_glitch_epoch.wrapping_add(1);
                self.compile_ring();
            }
            TaintedKind::BlueprintPm => {
                self.gain_blueprint_frags(1);
            }
            TaintedKind::ZenDuck => {
                let (px, py) = (self.player.x, self.player.y);
                self.spawn_surface(SurfaceKind::IcedAmericano, px, py, Fixed::from_int(56));
            }
            _ => {}
        }
    }

    /// Blueprint PM: add `count` Blueprint fragments; every 4 fragments automatically
    /// forges a guaranteed Tier-4 Middleware (or Tier-4 RuleBreaker if ring is full) + 12 Shield!
    pub fn gain_blueprint_frags(&mut self, count: u8) {
        if count == 0 {
            return;
        }
        self.blueprint_frags = self.blueprint_frags.saturating_add(count);
        while self.blueprint_frags >= 4 {
            self.blueprint_frags -= 4;
            let mw = MiddlewareId::ALL[self.rng.below(MiddlewareId::COUNT as u32) as usize];
            if !self.grant_middleware(mw, 4) {
                let it = self.meta_pick_item_pool(ItemPool::RuleBreaker);
                self.grant_item(it, 4);
                self.emit(SimEvent::CrateOpened { item: it, tier: 4 });
            }
            self.add_shield(Fixed::from_int(12));
        }
    }

    /// Deterministic rotating glitch `AstFlags` for `NullGlitchEntity` slot `slot`.
    pub(crate) fn tainted_glitch_flags(&self, slot: usize) -> AstFlags {
        let pool = [
            AstFlags::RECURSE_SPLIT,
            AstFlags::HOMING,
            AstFlags::POINTER_ARC,
            AstFlags::GC_SINGULARITY,
            AstFlags::WALL_BOUNCE,
            AstFlags::COFFEE_SPLASH,
        ];
        let h = self
            .config
            .seed
            .wrapping_add(u64::from(self.tainted_glitch_epoch).wrapping_mul(31))
            .wrapping_add((slot as u64).wrapping_mul(17));
        let a = pool[(h as usize) % pool.len()];
        let b = pool[((h >> 3) as usize + 1) % pool.len()];
        a.union(b)
    }

    /// Per-tick Tainted passive driver:
    /// - `MinimalistArchitect`: every 1.5s cycle active 3D pedestals between high-tier offers.
    /// - `ZenDuck`: standing in any elemental puddle regenerates +4 Blue Shield/sec (+1 per 0.25s).
    pub(crate) fn update_tainted(&mut self, dt: Fixed) {
        match self.tainted_kind() {
            Some(TaintedKind::MinimalistArchitect) => {
                self.tainted_cycle_timer += dt;
                if self.tainted_cycle_timer < Fixed::from_ratio(3, 2) {
                    return;
                }
                self.tainted_cycle_timer = Fixed::ZERO;
                for pi in 0..MAX_PEDESTALS {
                    if !self.world_props.pedestals[pi].active {
                        continue;
                    }
                    let tier = self.roll_tier().max(2);
                    let next = if self.rng.chance(Fixed::from_ratio(35, 100)) {
                        let m =
                            MiddlewareId::ALL[self.rng.below(MiddlewareId::COUNT as u32) as usize];
                        super::shop::OfferKind::Middleware(m, tier)
                    } else if self.rng.chance(Fixed::HALF) {
                        let it = self.meta_pick_item_pool(ItemPool::RuleBreaker);
                        super::shop::OfferKind::Item(it, tier)
                    } else {
                        let w = WeaponId::ALL[self.rng.below(WeaponId::COUNT as u32) as usize];
                        super::shop::OfferKind::Weapon(w, tier)
                    };
                    self.world_props.pedestals[pi].kind = next;
                }
            }
            Some(TaintedKind::ZenDuck) => {
                let (px, py) = (self.player.x, self.player.y);
                let in_puddle =
                    self.world_props.patches.iter().any(|p| {
                        p.active && dist(px, py, p.x, p.y) <= p.radius + self.player.radius
                    });
                if in_puddle {
                    self.tainted_cycle_timer += dt;
                    if self.tainted_cycle_timer >= Fixed::from_ratio(1, 4) {
                        self.tainted_cycle_timer -= Fixed::from_ratio(1, 4);
                        self.add_shield(Fixed::ONE);
                    }
                } else {
                    self.tainted_cycle_timer = Fixed::ZERO;
                }
            }
            _ => {}
        }
    }

    /// Hook invoked when the player triggers Panic Dash at `(ox, oy)`.
    pub(crate) fn tainted_on_dash(&mut self, ox: Fixed, oy: Fixed) {
        match self.tainted_kind() {
            Some(TaintedKind::GhostAssassin) => {
                self.active.decoy = DecoyState {
                    active: true,
                    x: ox,
                    y: oy,
                    timer: Fixed::from_int(4),
                };
                self.add_shield(Fixed::from_int(4));
            }
            Some(TaintedKind::OvertimePyro) => {
                self.spawn_surface(SurfaceKind::BurningOil, ox, oy, Fixed::from_int(48));
            }
            _ => {}
        }
    }

    /// Overtime Pyro: whenever Blue Shield absorbs incoming damage, unleash a
    /// fiery 160u thermal shockwave that ignites nearby enemies and triggers Fire chains!
    pub(crate) fn tainted_on_shield_hit(&mut self) {
        if self.tainted_kind() != Some(TaintedKind::OvertimePyro) {
            return;
        }
        let (px, py) = (self.player.x, self.player.y);
        let blast_r = Fixed::from_int(160);
        self.react_surface_at(px, py, ElementStimulus::Fire, Fixed::from_int(28));
        for ei in 0..self.enemies.len() {
            if self.enemies[ei].alive
                && dist(px, py, self.enemies[ei].x, self.enemies[ei].y)
                    <= blast_r + self.enemies[ei].radius
            {
                self.enemies[ei].burn = self.enemies[ei].burn.max(Fixed::from_int(3));
                self.apply_direct_damage(ei, Fixed::from_int(28), false, None);
            }
        }
        self.emit(SimEvent::Explosion {
            x: px,
            y: py,
            radius: blast_r,
        });
    }

    /// Berserk Monk: melee strikes bowl enemies at 3x knockback and erupt a 75u
    /// wall- & prop-shattering kinetic shockwave!
    pub(crate) fn tainted_melee_bowling(
        &mut self,
        idx: usize,
        from_x: Fixed,
        from_y: Fixed,
        dmg: Fixed,
    ) {
        if self.tainted_kind() != Some(TaintedKind::BerserkMonk) || idx >= self.enemies.len() {
            return;
        }
        let (ex, ey) = (self.enemies[idx].x, self.enemies[idx].y);
        let (bw, bh) = self.world_bounds();
        let d = dist(from_x, from_y, ex, ey).max(Fixed::ONE);
        let push = Fixed::from_int(72);
        let nx =
            (ex + (ex - from_x) / d * push).clamp(Fixed::from_int(16), bw - Fixed::from_int(16));
        let ny =
            (ey + (ey - from_y) / d * push).clamp(Fixed::from_int(16), bh - Fixed::from_int(16));
        let (nx, ny) = self.clamp_pos_to_tower_walkable(ex, ey, nx, ny);
        if self.enemies[idx].kind.def().knockback_resist < Fixed::ONE {
            self.enemies[idx].x = nx;
            self.enemies[idx].y = ny;
        }
        let shock_r = Fixed::from_int(75);
        self.hit_world_prop_opts(nx, ny, shock_r, dmg, true, false);
        self.damage_tower_wall(nx, ny, shock_r, dmg, true);
        self.react_surface_at(nx, ny, ElementStimulus::PhysicalCrit, dmg);
        self.emit(SimEvent::Explosion {
            x: nx,
            y: ny,
            radius: shock_r,
        });
        let splash = dmg * Fixed::HALF;
        for j in 0..self.enemies.len() {
            if j != idx
                && self.enemies[j].alive
                && dist(nx, ny, self.enemies[j].x, self.enemies[j].y)
                    <= shock_r + self.enemies[j].radius
            {
                self.apply_direct_damage(j, splash, false, None);
            }
        }
    }
}
