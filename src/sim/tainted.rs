//! Tainted Roster (`里·黑化角色`): 18/18 bespoke rule-rewriting alternate forms,
//! one unique subversion kit for every playable hero, unlocked by breaching the
//! 3F/4F Secret Room Dark Closet or clearing a run with that hero.

use mirui::types::Fixed;

use super::active::DecoyState;
use super::props::{ElementStimulus, MAX_PEDESTALS, SurfaceKind};
use super::shop::{OfferKind, offer_effective_tier};
use super::synergy::AstFlags;
use super::{Sim, SimEvent, dist};
use crate::data::{ActiveArtifactId, CharacterId, HotfixMacroId, ItemPool, MiddlewareId};

pub const TAINTED_ARCHITECT_ITEM_CAP: usize = 8;

/// Which rule-rewriting Tainted kit applies when `sim.tainted == true`.
/// Every single one of the 18 playable heroes has its own unique Tainted archetype!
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
    /// Tainted Guardian: +18 Max Shield + RollbackShield; shield hits unleash a 150u Cryo shockwave & reflect 24 dmg.
    IronFirewall,
    /// Tainted Healer: 100% overheal converts into Blue Shield; every wave/room pulses a 180u wave + 6 Shield.
    BloodBanker,
    /// Tainted Hunter: starts T2 HomingRouter, +25% Crit & +35% Range; crit kills drop +3 bonus materials & trim Dash CD.
    BountySniper,
    /// Tainted Intern: starts T2 RecurseProxy, 2x XP gain, -25% Max HP; every Level Up blasts 160u shockwave + 8 Shield.
    UnpaidClone,
    /// Tainted OvertimeMonk: +20% Dmg; standing still 0.5s+ enters Zen Asceticism (+3 Shield/s + periodic radial pulse).
    ZenAscetic,
    /// Tainted NightOwl: starts T2 PointerBus + SudoSu macro, +30% Speed / +15% Dodge; Dash zaps 4 foes with chain lightning.
    MidnightCrawler,
    /// Tainted StackFrame: starts T2 EventLoop + Kill9 macro; every cleared room/wave refills an empty Macro slot!
    RecursiveMacro,
    /// Tainted NullPointer: starts VoidProjector + T2 MemoryLeak; Dash grants +1s phase invuln & spawns stealth SteamMist.
    VoidDeref,
}

/// Map every one of the 18 playable characters to its bespoke Tainted archetype.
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
        CharacterId::Guardian => TaintedKind::IronFirewall,
        CharacterId::Healer => TaintedKind::BloodBanker,
        CharacterId::Hunter => TaintedKind::BountySniper,
        CharacterId::Intern => TaintedKind::UnpaidClone,
        CharacterId::OvertimeMonk => TaintedKind::ZenAscetic,
        CharacterId::NightOwl => TaintedKind::MidnightCrawler,
        CharacterId::StackFrame => TaintedKind::RecursiveMacro,
        CharacterId::NullPointer => TaintedKind::VoidDeref,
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
                self.player.materials += 200; // Starting capital is not earned income.
                self.add_tech_debt(50, false);
            }
            TaintedKind::NullGlitchEntity => {
                self.tainted_glitch_epoch = 1;
                self.compile_ring();
            }
            TaintedKind::BlueprintPm => {
                self.gain_blueprint_frags(1);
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
            TaintedKind::IronFirewall => {
                self.equip_active_artifact(ActiveArtifactId::RollbackShield);
                self.extra_shield_bonus += Fixed::from_int(18);
                self.recompute_stats();
                self.player.shield = self.player.max_shield;
            }
            TaintedKind::BloodBanker => {
                self.add_shield(Fixed::from_int(10));
            }
            TaintedKind::BountySniper => {
                self.grant_middleware(MiddlewareId::HomingRouter, 2);
            }
            TaintedKind::UnpaidClone => {
                self.grant_middleware(MiddlewareId::RecurseProxy, 2);
            }
            TaintedKind::ZenAscetic => {
                self.add_shield(Fixed::from_int(8));
            }
            TaintedKind::MidnightCrawler => {
                self.grant_middleware(MiddlewareId::PointerBus, 2);
                self.active.macro_slot = Some(HotfixMacroId::SudoSu);
            }
            TaintedKind::RecursiveMacro => {
                self.grant_middleware(MiddlewareId::EventLoop, 2);
                self.active.macro_slot = Some(HotfixMacroId::Kill9);
            }
            TaintedKind::VoidDeref => {
                self.equip_active_artifact(ActiveArtifactId::VoidProjector);
                self.grant_middleware(MiddlewareId::MemoryLeak, 2);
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
            TaintedKind::BloodBanker => {
                // Radiant room/wave pulse: +6 Shield & blasts nearby enemies in 180u!
                let (px, py) = (self.player.x, self.player.y);
                let r = Fixed::from_int(180);
                self.add_shield(Fixed::from_int(6));
                for ei in 0..self.enemies.len() {
                    if self.enemies[ei].alive
                        && dist(px, py, self.enemies[ei].x, self.enemies[ei].y)
                            <= r + self.enemies[ei].radius
                    {
                        self.apply_direct_damage(ei, Fixed::from_int(35), false, None);
                    }
                }
                self.emit(SimEvent::Explosion {
                    x: px,
                    y: py,
                    radius: r,
                    friendly: true,
                });
            }
            TaintedKind::RecursiveMacro => {
                // Auto-refill empty Hotfix Macro slot on every wave/room clear!
                if self.active.macro_slot.is_none() {
                    let pick = self.rng.below(HotfixMacroId::COUNT as u32) as usize;
                    let mid = HotfixMacroId::ALL[pick];
                    self.active.macro_slot = Some(mid);
                    self.emit(SimEvent::MacroGained { macro_id: mid });
                }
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
                self.grant_crate(it, 4);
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
        let a = pool[(h % pool.len() as u64) as usize];
        let b = pool[(((h >> 3) + 1) % pool.len() as u64) as usize];
        a.union(b)
    }

    /// Roll the second face only once. Keep the paid tier and the
    /// encounter's reward type, and never offer the same entry twice.
    fn other_pedestal_face(&mut self, pi: usize) -> OfferKind {
        let current = self.world_props.pedestals[pi].kind;
        let tier = offer_effective_tier(current).max(2);
        let skip = match current {
            OfferKind::Item(id, _) => Some(id),
            _ => None,
        };
        if !self.is_twin_drop(pi) {
            if self.rng.chance(Fixed::from_ratio(35, 100)) {
                let mut n = self.rng.below(MiddlewareId::COUNT as u32) as usize;
                if matches!(current, OfferKind::Middleware(id, _) if id==MiddlewareId::ALL[n]) {
                    n = (n + 1) % MiddlewareId::COUNT;
                }
                return OfferKind::Middleware(MiddlewareId::ALL[n], tier);
            }
            if self.rng.chance(Fixed::HALF) {
                let id = self.meta_pick_weapon();
                if !matches!(current, OfferKind::Weapon(w, _) if w == id) {
                    return OfferKind::Weapon(id, tier);
                }
            }
        }
        OfferKind::Item(
            self.meta_pick_item_except(ItemPool::RuleBreaker, skip),
            tier,
        )
    }

    /// Per-tick Tainted passive driver:
    /// - `MinimalistArchitect`: every 1.5s cycle active 3D pedestals between high-tier offers.
    /// - `ZenDuck`: standing in any elemental puddle regenerates +4 Blue Shield/sec (+1 per 0.25s).
    pub(crate) fn update_tainted(&mut self, dt: Fixed) {
        match self.tainted_kind() {
            Some(TaintedKind::MinimalistArchitect) => {
                let period = Fixed::from_ratio(3, 2);
                self.tainted_cycle_timer += dt;
                if self.tainted_cycle_timer < period {
                    return;
                }
                self.tainted_cycle_timer -= period;
                for pi in 0..MAX_PEDESTALS {
                    let ped = self.world_props.pedestals[pi];
                    if !ped.active {
                        continue;
                    }
                    let next = ped
                        .alternate
                        .unwrap_or_else(|| self.other_pedestal_face(pi));
                    let slot = &mut self.world_props.pedestals[pi];
                    slot.alternate = Some(ped.kind);
                    slot.kind = next;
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
            Some(TaintedKind::ZenAscetic) => {
                // Standing still 0.5s+ enters Zen Asceticism: +3 Shield/sec (+1 every 0.33s)!
                let still = self.player.vx == Fixed::ZERO && self.player.vy == Fixed::ZERO;
                if still {
                    self.tainted_cycle_timer += dt;
                    if self.tainted_cycle_timer >= Fixed::from_ratio(5, 6) {
                        self.tainted_cycle_timer -= Fixed::from_ratio(1, 3);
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
                self.feats
                    .scores
                    .high(super::RunStat::CritRate, self.crit_percent());
                self.add_shield(Fixed::from_int(4));
            }
            Some(TaintedKind::OvertimePyro) => {
                self.spawn_surface(SurfaceKind::BurningOil, ox, oy, Fixed::from_int(48));
            }
            Some(TaintedKind::MidnightCrawler) => {
                // High-voltage Dash lightning chain zapping up to 4 nearest foes!
                let (px, py) = (self.player.x, self.player.y);
                let mut hits = 0usize;
                let range = Fixed::from_int(260);
                let mut prev_x = px;
                let mut prev_y = py;
                for ei in 0..self.enemies.len() {
                    if hits >= 4 {
                        break;
                    }
                    if self.enemies[ei].alive
                        && dist(px, py, self.enemies[ei].x, self.enemies[ei].y) <= range
                    {
                        let (ex, ey) = (self.enemies[ei].x, self.enemies[ei].y);
                        self.apply_direct_damage(ei, Fixed::from_int(24), true, None);
                        self.emit(SimEvent::Chain {
                            x0: prev_x,
                            y0: prev_y,
                            x1: ex,
                            y1: ey,
                            friendly: true,
                        });
                        prev_x = ex;
                        prev_y = ey;
                        hits += 1;
                    }
                }
            }
            Some(TaintedKind::VoidDeref) => {
                // Extended phase invulnerability + stealth SteamMist cloud at departure point!
                self.player.invuln = self.player.invuln.max(Fixed::from_ratio(11, 10));
                self.spawn_surface(SurfaceKind::SteamMist, ox, oy, Fixed::from_int(72));
            }
            _ => {}
        }
    }

    /// Shield-hit retaliation hooks:
    /// - `OvertimePyro`: 160u thermal Fire shockwave + burn.
    /// - `IronFirewall`: 150u Cryo shockwave + chill + frozen puddle + 24 reflected damage.
    pub(crate) fn tainted_on_shield_hit(&mut self) {
        let Some(kind) = self.tainted_kind() else {
            return;
        };
        let (px, py) = (self.player.x, self.player.y);
        match kind {
            TaintedKind::OvertimePyro => {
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
                    friendly: true,
                });
            }
            TaintedKind::IronFirewall => {
                let blast_r = Fixed::from_int(150);
                self.spawn_surface(SurfaceKind::Cryo, px, py, Fixed::from_int(54));
                self.react_surface_at(px, py, ElementStimulus::Cryo, Fixed::from_int(24));
                for ei in 0..self.enemies.len() {
                    if self.enemies[ei].alive
                        && dist(px, py, self.enemies[ei].x, self.enemies[ei].y)
                            <= blast_r + self.enemies[ei].radius
                    {
                        self.enemies[ei].chill = self.enemies[ei].chill.max(Fixed::from_int(3));
                        self.apply_direct_damage(ei, Fixed::from_int(24), false, None);
                    }
                }
                self.emit(SimEvent::Explosion {
                    x: px,
                    y: py,
                    radius: blast_r,
                    friendly: true,
                });
            }
            _ => {}
        }
    }

    /// `UnpaidClone`: every Level Up unleashes a 160u overwork shockwave + restores +8 Shield!
    pub(crate) fn tainted_on_levelup(&mut self) {
        if self.tainted_kind() != Some(TaintedKind::UnpaidClone) {
            return;
        }
        let (px, py) = (self.player.x, self.player.y);
        let r = Fixed::from_int(160);
        self.add_shield(Fixed::from_int(8));
        for ei in 0..self.enemies.len() {
            if self.enemies[ei].alive
                && dist(px, py, self.enemies[ei].x, self.enemies[ei].y)
                    <= r + self.enemies[ei].radius
            {
                self.apply_direct_damage(ei, Fixed::from_int(42), true, None);
            }
        }
        self.emit(SimEvent::Explosion {
            x: px,
            y: py,
            radius: r,
            friendly: true,
        });
    }

    /// `BountySniper`: critical kills pay +3 bonus materials & trim Panic Dash cooldown by 0.25s!
    pub(crate) fn tainted_on_crit_kill(&mut self) {
        if self.tainted_kind() != Some(TaintedKind::BountySniper) {
            return;
        }
        self.gain_materials(3);
        self.dash.cooldown = (self.dash.cooldown - Fixed::from_ratio(1, 4)).max(Fixed::ZERO);
    }

    /// Berserk Monk: melee strikes bowl enemies at 3x knockback and erupt a 75u
    /// wall- & prop-shattering kinetic shockwave!
    pub(crate) fn tainted_melee_bowling(
        &mut self,
        idx: usize,
        from_x: Fixed,
        from_y: Fixed,
        dmg: Fixed,
        origin_slot: Option<u8>,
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
        let e = &self.enemies[idx];
        let (nx, ny) = self.slide_enemy((ex, ey), (nx, ny), e.radius, e.mobility());
        if self.enemies[idx].kind.def().knockback_resist < Fixed::ONE {
            self.enemies[idx].x = nx;
            self.enemies[idx].y = ny;
        }
        let shock_r = Fixed::from_int(75);
        self.hit_world_prop_opts(nx, ny, shock_r, dmg, true, false);
        self.splash_walls(nx, ny, shock_r, dmg);
        self.react_surface_at(nx, ny, ElementStimulus::PhysicalCrit, dmg);
        self.emit(SimEvent::Explosion {
            x: nx,
            y: ny,
            radius: shock_r,
            friendly: true,
        });
        let splash = dmg * Fixed::HALF;
        for j in 0..self.enemies.len() {
            if j != idx
                && self.enemies[j].alive
                && dist(nx, ny, self.enemies[j].x, self.enemies[j].y)
                    <= shock_r + self.enemies[j].radius
            {
                self.apply_direct_damage_from(j, splash, false, None, origin_slot);
            }
        }
    }
}
