//! 6-Slot Execution Ring topology, Attack Synergy AST, adjacent signal bus,
//! 240-bullet OOM Supernova Fusion, GC Black Holes, Pointer Bus arcs, and
//! 5 Three-Piece Transformations. Pure fixed-point, zero per-frame allocation.

use mirui::types::Fixed;

use super::enemies::AiState;
use super::projectiles::{ProjStyle, Projectile};
use super::{MAX_PROJECTILES, MAX_WEAPONS, Sim, SimEvent, dist};
use crate::data::{
    ItemEffect, MiddlewareId, MiddlewareScope, TransformTag, WeaponId, WeaponTag,
    item_transform_tag, weapon_transform_tag,
};

/// Player projectile count that triggers automatic OOM Supernova Fusion.
pub const PLAYER_PROJ_FUSION_CAP: usize = 240;
/// Lowered fusion threshold when holding BOTH passive `MemLeak` and middleware `MemoryLeak`.
pub const OOM_DISASTER_FUSION_CAP: usize = 160;
/// Number of oldest player bullets merged per OOM Supernova.
pub const OOM_ABSORB_COUNT: usize = 48;

pub const MAX_BLACK_HOLES: usize = 8;
pub const MAX_POINTER_ARCS: usize = 16;

/// Attack modifiers carried from the firing slot to each impact.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct AstFlags(pub u32);

impl AstFlags {
    pub const EMPTY: Self = Self(0);
    pub const HOMING: Self = Self(1 << 0);
    pub const WALL_BOUNCE: Self = Self(1 << 1);
    pub const RECURSE_SPLIT: Self = Self(1 << 2);
    pub const MEMORY_LEAK: Self = Self(1 << 3);
    pub const POINTER_ARC: Self = Self(1 << 4);
    pub const GC_SINGULARITY: Self = Self(1 << 5);
    pub const HOT_RELOAD_RAY: Self = Self(1 << 6);
    pub const COFFEE_SPLASH: Self = Self(1 << 7);
    pub const OIL_IGNITE: Self = Self(1 << 8);
    pub const CRYO_FREEZE: Self = Self(1 << 9);
    pub const ORBITAL_LOCK: Self = Self(1 << 10);
    pub const BOUNTY_KILL: Self = Self(1 << 11);
    pub const BREACH_FORCE: Self = Self(1 << 12);
    pub const CRIT_OVERCLOCK: Self = Self(1 << 13);
    pub const SHIELD_REFLECT: Self = Self(1 << 14);
    pub const MULTITHREAD: Self = Self(1 << 15);
    /// Per shot, set only when a previously stored charge is spent. Bit 16
    /// is reserved for the synthetic event-loop flag on the HUD.
    pub(super) const RELAY: Self = Self(1 << 17);
    // Preserve shot intent in flight even if the player releases the mark.
    pub(super) const DIRECTED: Self = Self(1 << 18);
    /// T4 MirrorProxy: split into mirrored twin prism bolts on first wall bounce.
    pub const MIRROR_SPLIT: Self = Self(1 << 19);
    /// T4 KillPipeline: kills zero-reset the next clockwise weapon's cooldown.
    pub const KILL_PIPELINE: Self = Self(1 << 20);
    /// T4 QuantumSync: fires a synchronized shoulder-offset flanking shot + crit pulse.
    pub const QUANTUM_SYNC: Self = Self(1 << 21);
    /// Shot gilded by standing inside PieChartOverlord's Gold Greed sector (+25% dmg & gold tint).
    pub const GILDED_SHOT: Self = Self(1 << 22);

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub fn insert(&mut self, other: Self) {
        self.0 |= other.0;
    }

    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }
}

/// Synthetic high bit packed into `HudView::ring_active_flags` when any slot
/// carries an active `EventLoop` bidirectional CD-reduction link.
pub const RING_SYNERGY_EVENT_LOOP_BIT: u32 = 1 << 16;

/// Event emitted by a ring slot to trigger downstream adjacent synergies.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SignalKind {
    #[default]
    None,
    Crit,
    Wet,
    Ignite,
    Freeze,
    Kill,
}

/// An installed Middleware plugin living directly in one of the 6 ring slots.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MiddlewareInst {
    pub id: MiddlewareId,
    pub tier: u8,
}

/// What occupies slot `0..6` on the clockwise Execution Ring.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RingEntry {
    Empty,
    /// Index into `Sim::weapons`.
    Weapon(usize),
    Middleware(MiddlewareInst),
}

/// Pre-compiled per-slot execution parameters (rebuilt only on loadout change, O(1) per frame).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CompiledSlot {
    pub flags: AstFlags,
    pub dmg_mult: Fixed,
    pub cd_mult: Fixed,
    pub extra_pellets: u8,
    pub recurse_depth: u8,
    pub bounce_left: u8,
    pub life_mult: Fixed,
    pub signal_out: SignalKind,
    pub linked_next: bool,
    pub event_loop_crit: bool,
    pub event_loop_kill_back: bool,
    pub bounty_debt_crit: bool,
    pub shock_affinity: bool,
    pub thermal_affinity: bool,
}

impl Default for CompiledSlot {
    fn default() -> Self {
        Self {
            flags: AstFlags::EMPTY,
            dmg_mult: Fixed::ONE,
            cd_mult: Fixed::ONE,
            extra_pellets: 0,
            recurse_depth: 0,
            bounce_left: 0,
            life_mult: Fixed::ONE,
            signal_out: SignalKind::None,
            linked_next: false,
            event_loop_crit: false,
            event_loop_kill_back: false,
            bounty_debt_crit: false,
            shock_affinity: false,
            thermal_affinity: false,
        }
    }
}

/// Live GC Singularity black hole pulling enemies and swallowing enemy projectiles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlackHole {
    pub active: bool,
    pub x: Fixed,
    pub y: Fixed,
    pub radius: Fixed,
    pub life: Fixed,
    pub damage: Fixed,
    pub absorbed: u8,
    /// Origin 6-Ring slot (`0..MAX_WEAPONS`) or `NO_RING_SLOT`.
    pub origin_slot: u8,
}

impl Default for BlackHole {
    fn default() -> Self {
        Self {
            active: false,
            x: Fixed::ZERO,
            y: Fixed::ZERO,
            radius: Fixed::ZERO,
            life: Fixed::ZERO,
            damage: Fixed::ZERO,
            absorbed: 0,
            origin_slot: super::NO_RING_SLOT,
        }
    }
}

/// Visual + damage high-voltage arc between two same-source `POINTER_ARC` bullets.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PointerArc {
    pub x0: Fixed,
    pub y0: Fixed,
    pub x1: Fixed,
    pub y1: Fixed,
}

/// Derive base AST flags and affinities for a weapon.
pub fn weapon_base_spec(id: WeaponId) -> CompiledSlot {
    let def = id.def();
    let mut s = CompiledSlot::default();
    if def.burn > Fixed::ZERO || def.tags.contains(&WeaponTag::Fire) {
        s.flags.insert(AstFlags::OIL_IGNITE);
        s.signal_out = SignalKind::Ignite;
    }
    if def.chill > Fixed::ZERO || def.tags.contains(&WeaponTag::Ice) {
        s.flags.insert(AstFlags::CRYO_FREEZE);
        if s.signal_out == SignalKind::None {
            s.signal_out = SignalKind::Freeze;
        }
    }
    if def.chain > 0 || def.tags.contains(&WeaponTag::Lightning) {
        s.shock_affinity = true;
    }
    if def.explosion_radius > Fixed::ZERO
        || def.tags.contains(&WeaponTag::Explosive)
        || def.tags.contains(&WeaponTag::Blunt)
    {
        s.flags.insert(AstFlags::BREACH_FORCE);
        s.thermal_affinity = true;
    }
    if def.crit_mult >= Fixed::from_ratio(9, 5) || def.tags.contains(&WeaponTag::Blade) {
        s.flags.insert(AstFlags::CRIT_OVERCLOCK);
        if s.signal_out == SignalKind::None {
            s.signal_out = SignalKind::Crit;
        }
    }
    match id {
        WeaponId::MergeConflict => {
            s.flags.insert(AstFlags::RECURSE_SPLIT);
            s.recurse_depth = 1;
        }
        WeaponId::Bsod => {
            s.flags.insert(AstFlags::CRYO_FREEZE);
            s.signal_out = SignalKind::Freeze;
        }
        WeaponId::KeyboardWarrior | WeaponId::CtrlF => {
            s.flags.insert(AstFlags::CRIT_OVERCLOCK);
            s.signal_out = SignalKind::Crit;
        }
        _ => {}
    }
    s
}

impl Sim {
    /// Total occupied slots on the 6-slot Execution Ring (weapons + middlewares).
    pub fn ring_used(&self) -> usize {
        self.weapons.len() + self.middlewares.iter().flatten().count()
    }

    /// Inspect what sits in clockwise ring slot `0..MAX_WEAPONS`.
    pub fn ring_entry(&self, slot: usize) -> RingEntry {
        if slot >= MAX_WEAPONS {
            return RingEntry::Empty;
        }
        if let Some(m) = self.middlewares[slot] {
            return RingEntry::Middleware(m);
        }
        if let Some(wi) = self
            .weapons
            .iter()
            .position(|w| usize::from(w.ring_slot) == slot)
        {
            return RingEntry::Weapon(wi);
        }
        RingEntry::Empty
    }

    /// Find the first free ring slot (`0..MAX_WEAPONS`).
    pub(crate) fn first_free_ring_slot(&self) -> Option<usize> {
        (0..MAX_WEAPONS).find(|&s| self.ring_entry(s) == RingEntry::Empty)
    }

    /// Ensure every weapon has a valid, collision-free `ring_slot` even after
    /// tests directly mutate `sim.weapons`.
    pub(crate) fn normalize_ring_slots(&mut self) {
        let mut occupied = [false; MAX_WEAPONS];
        for (s, m) in self.middlewares.iter().enumerate() {
            if m.is_some() {
                occupied[s] = true;
            }
        }
        for wi in 0..self.weapons.len() {
            let s = usize::from(self.weapons[wi].ring_slot);
            if s < MAX_WEAPONS && !occupied[s] {
                occupied[s] = true;
            } else if let Some(free) = occupied.iter().position(|&o| !o) {
                self.weapons[wi].ring_slot = free as u8;
                occupied[free] = true;
            }
            let slot_idx = i32::from(self.weapons[wi].ring_slot);
            self.weapons[wi].idle_angle =
                Fixed::from_int(slot_idx) * (Fixed::PI * 2 / MAX_WEAPONS as i32);
        }
    }

    /// Swap any two slots on the 6-slot Execution Ring (zero cost, works in shop/pause/combat).
    pub fn swap_ring_slots(&mut self, a: usize, b: usize) -> bool {
        if a >= MAX_WEAPONS || b >= MAX_WEAPONS || a == b {
            return false;
        }
        self.normalize_ring_slots();
        let entry_a = self.ring_entry(a);
        let entry_b = self.ring_entry(b);
        if entry_a == RingEntry::Empty && entry_b == RingEntry::Empty {
            return false;
        }
        let ma = self.middlewares[a];
        let mb = self.middlewares[b];
        self.middlewares[a] = mb;
        self.middlewares[b] = ma;
        let wa = match entry_a {
            RingEntry::Weapon(i) => Some(i),
            _ => None,
        };
        let wb = match entry_b {
            RingEntry::Weapon(i) => Some(i),
            _ => None,
        };
        if let Some(i) = wa {
            self.weapons[i].ring_slot = b as u8;
        }
        if let Some(i) = wb {
            self.weapons[i].ring_slot = a as u8;
        }
        self.damage_ledger.swap_slots(a, b);
        self.compile_ring();
        self.emit(SimEvent::RingSwapped {
            a: a as u8,
            b: b as u8,
        });
        true
    }

    /// Install a Middleware plugin into the 6-slot Execution Ring, auto-merging
    /// identical `id + tier` up to Tier IV.
    pub fn grant_middleware(&mut self, id: MiddlewareId, mut tier: u8) -> bool {
        self.normalize_ring_slots();
        loop {
            if let Some(slot) = self
                .middlewares
                .iter()
                .position(|m| matches!(m, Some(inst) if inst.id == id && inst.tier == tier))
            {
                if tier >= 4 {
                    let Some(free) = self.first_free_ring_slot() else {
                        return false;
                    };
                    self.middlewares[free] = Some(MiddlewareInst { id, tier });
                    self.compile_ring();
                    self.emit(SimEvent::MiddlewareInstalled {
                        id,
                        tier,
                        slot: free as u8,
                    });
                    return true;
                }
                self.middlewares[slot] = None;
                tier += 1;
                if tier == 4 {
                    self.feats.scores.mark(super::RunStat::Merged);
                }
                continue;
            }
            let Some(free) = self.first_free_ring_slot() else {
                return false;
            };
            self.middlewares[free] = Some(MiddlewareInst { id, tier });
            self.compile_ring();
            self.emit(SimEvent::MiddlewareInstalled {
                id,
                tier,
                slot: free as u8,
            });
            return true;
        }
    }

    /// Sell a Middleware plugin from ring slot `slot` during Shop phase.
    pub fn sell_middleware(&mut self, slot: usize) -> bool {
        if self.phase != super::Phase::Shop || slot >= MAX_WEAPONS {
            return false;
        }
        let Some(m) = self.middlewares[slot].take() else {
            return false;
        };
        let value = m.id.def().price[(m.tier.saturating_sub(1) as usize).min(3)] / 2;
        self.gain_materials(value);
        self.compile_ring();
        self.emit(SimEvent::ShopSold);
        true
    }

    /// Find next occupied weapon slot clockwise from `from_slot`.
    pub fn next_weapon_slot(&self, from_slot: usize) -> Option<usize> {
        for step in 1..=MAX_WEAPONS {
            let s = (from_slot + step) % MAX_WEAPONS;
            if matches!(self.ring_entry(s), RingEntry::Weapon(_)) {
                return Some(s);
            }
        }
        None
    }

    /// Find previous occupied weapon slot counter-clockwise from `from_slot`.
    pub fn prev_weapon_slot(&self, from_slot: usize) -> Option<usize> {
        for step in 1..=MAX_WEAPONS {
            let s = (from_slot + MAX_WEAPONS - step) % MAX_WEAPONS;
            if matches!(self.ring_entry(s), RingEntry::Weapon(_)) {
                return Some(s);
            }
        }
        None
    }

    /// Exact weapon slot(s) currently modified by the Middleware sitting at `slot`.
    pub fn ring_slot_targets(&self, slot: usize) -> [Option<usize>; 2] {
        if self.boss_arena.locked_ring_slot.map(usize::from) == Some(slot) {
            return [None; 2];
        }
        let Some(m) = self.middlewares.get(slot).and_then(|m| *m) else {
            return [None; 2];
        };
        let mut out = [None; 2];
        out[0] = self.next_weapon_slot(slot);
        if m.id.def().scope == MiddlewareScope::BothNeighbors {
            let prev = self.prev_weapon_slot(slot);
            if prev != out[0] {
                out[1] = prev;
            }
        }
        out
    }

    /// Every `(mw_slot, mw_id)` Middleware currently modifying the Weapon sitting at `weapon_slot`.
    pub fn weapon_slot_modifiers(
        &self,
        weapon_slot: usize,
    ) -> ([Option<(usize, MiddlewareId)>; MAX_WEAPONS], usize) {
        let mut out = [None; MAX_WEAPONS];
        let mut n = 0usize;
        if !matches!(self.ring_entry(weapon_slot), RingEntry::Weapon(_)) {
            return (out, 0);
        }
        for s in 0..MAX_WEAPONS {
            let Some(m) = self.middlewares[s] else {
                continue;
            };
            let targets = self.ring_slot_targets(s);
            if targets[0] == Some(weapon_slot) || targets[1] == Some(weapon_slot) {
                out[n] = Some((s, m.id));
                n += 1;
            }
        }
        (out, n)
    }

    /// True when any active directed conduit crosses the `#6 -> #1` (CW) or
    /// `#1 -> #6` (CCW) wrap boundary.
    pub fn ring_wraps_to_first(&self) -> bool {
        let flow = self.ring_edge_flow();
        flow.cw[MAX_WEAPONS - 1] != 0 || flow.ccw[0] != 0
    }

    /// Bitmask of all compiled AST synergies currently active on occupied weapon
    /// slots across the 6-Ring (bits `0..16` match [`AstFlags`], bit `16` is
    /// [`RING_SYNERGY_EVENT_LOOP_BIT`]). Pure O(1), zero allocation.
    pub fn active_ring_synergy_mask(&self) -> u32 {
        let mut mask = 0u32;
        for s in 0..MAX_WEAPONS {
            if matches!(self.ring_entry(s), RingEntry::Weapon(_)) {
                let c = self.compiled_ring[s];
                mask |= c.flags.0;
                if c.event_loop_crit || c.event_loop_kill_back {
                    mask |= RING_SYNERGY_EVENT_LOOP_BIT;
                }
            }
        }
        mask
    }

    /// Compile the 6-slot Execution Ring into O(1) combat specs + update the
    /// 5 Three-Piece Transformation counters. Zero heap allocation.
    pub fn compile_ring(&mut self) {
        self.normalize_ring_slots();
        let mut compiled = [CompiledSlot::default(); MAX_WEAPONS];
        let mem_leak_passive = self.has_effect(ItemEffect::MemLeak);
        let stack_overflow_passive = self.has_effect(ItemEffect::StackOverflow);
        let breakpoint_passive = self.has_effect(ItemEffect::Breakpoint);
        let overclock_passive = self
            .items
            .iter()
            .any(|it| it.def == crate::data::ItemId::Overclock);
        let copy_undo_combo = self.has_effect(ItemEffect::UndoShield)
            && self.weapons.iter().any(|w| w.def == WeaponId::CopyPaste);
        let breach_passive = self.has_effect(ItemEffect::ShitMountain)
            || self.has_effect(ItemEffect::P0Incident)
            || self.has_effect(ItemEffect::DodgeBlast)
            || self.has_effect(ItemEffect::ExternalFriction);
        let has_mech = self.has_transformation(TransformTag::HardwareOps);

        // 1. Seed each occupied weapon slot from its WeaponDef + passive items.
        for (s, slot_spec) in compiled.iter_mut().enumerate() {
            if let RingEntry::Weapon(wi) = self.ring_entry(s) {
                let mut spec = weapon_base_spec(self.weapons[wi].def);
                if mem_leak_passive {
                    spec.life_mult = spec.life_mult * Fixed::from_ratio(5, 4);
                }
                if stack_overflow_passive {
                    spec.flags.insert(AstFlags::RECURSE_SPLIT);
                    spec.recurse_depth = spec.recurse_depth.max(1);
                }
                if breakpoint_passive {
                    spec.flags.insert(AstFlags::HOMING);
                }
                if overclock_passive {
                    spec.cd_mult = spec.cd_mult * Fixed::from_ratio(88, 100);
                    spec.flags.insert(AstFlags::CRIT_OVERCLOCK);
                }
                if copy_undo_combo {
                    spec.extra_pellets = spec.extra_pellets.saturating_add(1);
                }
                if breach_passive || has_mech {
                    spec.flags.insert(AstFlags::BREACH_FORCE);
                }
                *slot_spec = spec;
            }
        }

        // 2. Apply every installed Middleware plugin to its neighbor weapon(s).
        for s in 0..MAX_WEAPONS {
            let Some(m) = self.middlewares[s] else {
                continue;
            };
            for t in self.ring_slot_targets(s).into_iter().flatten() {
                apply_middleware_to_slot(&mut compiled[t], m);
            }
        }

        // Tainted Hero ring overrides: NullGlitchEntity mutates random glitch AST flags; BerserkMonk gains BREACH_FORCE!
        match self.tainted_kind() {
            Some(super::tainted::TaintedKind::NullGlitchEntity) => {
                for (s, slot) in compiled.iter_mut().enumerate() {
                    let g = self.tainted_glitch_flags(s);
                    slot.flags.insert(g);
                    if g.contains(AstFlags::RECURSE_SPLIT) {
                        slot.recurse_depth = slot.recurse_depth.max(1);
                    }
                    if g.contains(AstFlags::WALL_BOUNCE) {
                        slot.bounce_left = slot.bounce_left.max(2);
                    }
                }
            }
            Some(super::tainted::TaintedKind::BerserkMonk) => {
                for slot in &mut compiled {
                    slot.flags.insert(AstFlags::BREACH_FORCE);
                }
            }
            _ => {}
        }
        // 3. Count a source only once, using the same directional rules as
        // the shop and the actual consuming weapons. Emitting ice or fire into
        // an incompatible neighbor is not a second link.
        self.compiled_ring = compiled;
        self.ring_link_count = 0;
        for s in 0..MAX_WEAPONS {
            let linked = self.transfer(s).active();
            self.compiled_ring[s].linked_next = linked;
            self.ring_link_count += u8::from(linked);
        }
        self.ring_closed_loop = self.ring_link_count >= 4;
        if self.ring_closed_loop {
            if !self.sandbox.active {
                self.meta.rumors_mask |= super::meta::RUMOR_BIT_CLOSED_LOOP;
            }
            for slot in &mut self.compiled_ring {
                slot.cd_mult = slot.cd_mult * Fixed::from_ratio(85, 100);
            }
        }
        if !self.supports_stance(self.loadout.stance) {
            self.loadout.stance = super::Stance::Direct
        }

        // 4. Count DISTINCT transformation pieces across curated weapons,
        //    middlewares, active artifact, and curated signature items (duplicates
        //    of the same weapon/middleware/item never double-count toward 3/3!).
        let mut counts = [0u8; TransformTag::COUNT];
        for (wi, w) in self.weapons.iter().enumerate() {
            if self.weapons[..wi].iter().any(|prev| prev.def == w.def) {
                continue;
            }
            if let Some(tag) = weapon_transform_tag(w.def) {
                let idx = tag as usize;
                counts[idx] = counts[idx].saturating_add(1);
            }
        }
        for (mi, slot) in self.middlewares.iter().enumerate() {
            let Some(m) = slot else { continue };
            if self.middlewares[..mi]
                .iter()
                .flatten()
                .any(|prev| prev.id == m.id)
            {
                continue;
            }
            let idx = m.id.def().tag as usize;
            counts[idx] = counts[idx].saturating_add(1);
        }
        if let Some(art) = self.active.artifact {
            let idx = art.def().tag as usize;
            counts[idx] = counts[idx].saturating_add(1);
        }
        for (ii, it) in self.items.iter().enumerate() {
            if self.items[..ii].iter().any(|prev| prev.def == it.def) {
                continue;
            }
            if let Some(tag) = item_transform_tag(it.def) {
                let idx = tag as usize;
                counts[idx] = counts[idx].saturating_add(1);
            }
        }
        self.tag_counts = counts;
        self.refresh_traversal();
        for tag in TransformTag::ALL {
            if counts[tag as usize] >= 3 && (self.transformations & tag.bit()) == 0 {
                self.transformations |= tag.bit();
                if !self.sandbox.active {
                    self.meta.rumors_mask |= super::meta::RUMOR_BIT_TRANSFORMED;
                }
                self.emit(SimEvent::TransformationUnlocked { tag });
            }
        }
    }

    /// True if acquiring `kind` adds a NEW distinct piece to its transformation set
    /// (returns `None` for neutral offers that belong to no transformation set).
    pub fn offer_set_progress(&self, kind: super::OfferKind) -> Option<(TransformTag, bool)> {
        let tag = super::shop::offer_transform_tag(kind)?;
        let owned_same = match kind {
            super::OfferKind::Weapon(id, _) => self.weapons.iter().any(|w| w.def == id),
            super::OfferKind::Item(id, _) => self.items.iter().any(|it| it.def == id),
            super::OfferKind::Middleware(id, _) => {
                self.middlewares.iter().flatten().any(|m| m.id == id)
            }
            super::OfferKind::ActiveArtifact(id) => self.active.artifact == Some(id),
        };
        Some((tag, !owned_same))
    }

    /// True if the player has unlocked three-piece transformation `tag` in this run.
    pub fn has_transformation(&self, tag: TransformTag) -> bool {
        (self.transformations & tag.bit()) != 0
    }

    /// Whether the hidden "OOM Disaster" resonance (passive `MemLeak` + middleware `MemoryLeak`)
    /// is active, lowering the OOM Supernova threshold from 240 to 160 bullets.
    pub fn has_oom_disaster_resonance(&self) -> bool {
        self.has_effect(ItemEffect::MemLeak)
            && self
                .middlewares
                .iter()
                .flatten()
                .any(|m| m.id == MiddlewareId::MemoryLeak)
    }

    /// Current player projectile OOM Supernova Fusion threshold.
    pub fn oom_fusion_cap(&self) -> usize {
        if self.has_oom_disaster_resonance() {
            OOM_DISASTER_FUSION_CAP
        } else {
            PLAYER_PROJ_FUSION_CAP
        }
    }

    /// Emit a clockwise signal from `from_slot`. Capped to at most 1 overclock
    /// reception per slot per frame (`ring_triggered_mask`) to guarantee termination.
    pub(crate) fn emit_ring_signal(&mut self, from_slot: usize, signal: SignalKind) {
        if from_slot >= MAX_WEAPONS || signal == SignalKind::None {
            return;
        }
        let Some(next_slot) = self.next_weapon_slot(from_slot) else {
            return;
        };
        if next_slot == from_slot {
            return;
        }
        let bit = 1u8 << (next_slot as u8);
        match signal {
            SignalKind::Crit => {
                if (self.ring_triggered_mask & bit) != 0 {
                    return;
                }
                self.ring_triggered_mask |= bit;
                let cut_pct = if self.compiled_ring[next_slot].event_loop_crit {
                    Fixed::from_ratio(60, 100)
                } else {
                    Fixed::from_ratio(65, 100)
                };
                if let RingEntry::Weapon(wi) = self.ring_entry(next_slot) {
                    let old = self.weapons[wi].cooldown;
                    self.weapons[wi].cooldown = (old * cut_pct).max(Fixed::ZERO);
                    if self.weapons[wi].cooldown < old {
                        let tally = self.tally_transfer(from_slot, next_slot);
                        tally.crit = tally.crit.saturating_add(1);
                    }
                }
                self.ring_pulse[from_slot] = Fixed::from_ratio(35, 100);
            }
            SignalKind::Wet => {
                if self.compiled_ring[next_slot].shock_affinity {
                    self.ring_shock_ready[next_slot] = Fixed::from_int(2);
                    self.ring_pulse[from_slot] = Fixed::from_ratio(45, 100);
                }
            }
            SignalKind::Ignite => {
                if self.compiled_ring[next_slot].thermal_affinity {
                    self.ring_thermal_ready[next_slot] = Fixed::from_int(2);
                    self.ring_pulse[from_slot] = Fixed::from_ratio(45, 100);
                }
            }
            SignalKind::Kill => {
                // Hot-cache hit: next 2 clockwise weapon slots get +30% AS for 1.2s.
                let mut cursor = from_slot;
                for _ in 0..2 {
                    let Some(ns) = self.next_weapon_slot(cursor) else {
                        break;
                    };
                    if ns == from_slot {
                        break;
                    }
                    self.ring_hot_cache[ns] = Fixed::from_ratio(6, 5);
                    cursor = ns;
                }
                if self.compiled_ring[from_slot].event_loop_kill_back
                    && let Some(prev_slot) = self.prev_weapon_slot(from_slot)
                    && prev_slot != from_slot
                {
                    let pbit = 1u8 << (prev_slot as u8);
                    if (self.ring_triggered_mask & pbit) == 0 {
                        self.ring_triggered_mask |= pbit;
                        if let RingEntry::Weapon(wi) = self.ring_entry(prev_slot) {
                            self.weapons[wi].cooldown = (self.weapons[wi].cooldown
                                * Fixed::from_ratio(70, 100))
                            .max(Fixed::ZERO);
                        }
                    }
                }
                if self.compiled_ring[from_slot]
                    .flags
                    .contains(AstFlags::KILL_PIPELINE)
                    && let Some(ns) = self.next_weapon_slot(from_slot)
                    && ns != from_slot
                {
                    let nbit = 1u8 << (ns as u8);
                    if (self.ring_triggered_mask & nbit) == 0 {
                        self.ring_triggered_mask |= nbit;
                        if let RingEntry::Weapon(wi) = self.ring_entry(ns) {
                            self.weapons[wi].cooldown = Fixed::ZERO;
                        }
                        self.ring_hot_cache[ns] = Fixed::from_ratio(8, 5);
                        self.ring_pulse[ns] = Fixed::from_ratio(45, 100);
                    }
                }
                self.ring_pulse[from_slot] = Fixed::from_ratio(4, 10);
            }
            SignalKind::Freeze | SignalKind::None => {}
        }
    }

    /// Pulse the firing weapon slot and any upstream middleware slot(s) feeding it
    /// so the live combat 6-ring HUD visibly flashes electric signal flow on every
    /// middleware-boosted shot (zero allocation, deterministic fixed-point).
    pub(crate) fn pulse_ring_feeders(&mut self, rslot: usize) {
        if rslot >= MAX_WEAPONS {
            return;
        }
        let flow = self.ring_edge_flow();
        let prev = (rslot + MAX_WEAPONS - 1) % MAX_WEAPONS;
        let next = (rslot + 1) % MAX_WEAPONS;
        let fed_cw = flow.cw[prev] != 0;
        let fed_ccw = flow.ccw[next] != 0;
        if !fed_cw && !fed_ccw && !flow.closed_loop {
            return;
        }
        let weapon_pulse = Fixed::from_ratio(28, 100);
        let mw_pulse = Fixed::from_ratio(34, 100);
        if self.ring_pulse[rslot] < weapon_pulse {
            self.ring_pulse[rslot] = weapon_pulse;
        }
        if (fed_cw || flow.closed_loop) && self.ring_pulse[prev] < mw_pulse {
            self.ring_pulse[prev] = mw_pulse;
            let prev2 = (prev + MAX_WEAPONS - 1) % MAX_WEAPONS;
            let chain_pulse = Fixed::from_ratio(30, 100);
            if flow.cw[prev2] != 0 && self.ring_pulse[prev2] < chain_pulse {
                self.ring_pulse[prev2] = chain_pulse;
            }
        }
        if fed_ccw && self.ring_pulse[next] < mw_pulse {
            self.ring_pulse[next] = mw_pulse;
        }
    }

    /// Check if player projectiles hit the OOM fusion threshold and collapse
    /// the oldest 48 shots into a single `1.35x` damage OOM Supernova core.
    pub fn check_oom_fusion(&mut self) -> bool {
        let cap = self.oom_fusion_cap();
        let player_count = self
            .projectiles
            .iter()
            .filter(|p| p.from_player && p.style != ProjStyle::OomSupernova)
            .count();
        if player_count < cap {
            return false;
        }
        self.trigger_oom_fusion()
    }

    /// Explicitly collapse up to `OOM_ABSORB_COUNT` (48) oldest player shots
    /// into one giant pulsing homing OOM Supernova core with `1.35x` total damage.
    pub fn trigger_oom_fusion(&mut self) -> bool {
        let mut absorbed: u16 = 0;
        let mut sum_dmg = Fixed::ZERO;
        let mut sum_x = Fixed::ZERO;
        let mut sum_y = Fixed::ZERO;
        let mut dom_burn = Fixed::ZERO;
        let mut dom_chill = Fixed::ZERO;
        let mut dom_chain: u8 = 0;
        let mut i = 0;
        while i < self.projectiles.len() && (absorbed as usize) < OOM_ABSORB_COUNT {
            if self.projectiles[i].from_player
                && self.projectiles[i].style != ProjStyle::OomSupernova
            {
                let p = self.projectiles.swap_remove(i);
                sum_dmg += p.damage.max(Fixed::ONE);
                sum_x += p.x;
                sum_y += p.y;
                dom_burn = dom_burn.max(p.burn);
                dom_chill = dom_chill.max(p.chill);
                dom_chain = dom_chain.max(p.chain);
                absorbed += 1;
            } else {
                i += 1;
            }
        }
        if absorbed == 0 {
            return false;
        }
        let (bw, bh) = self.world_bounds();
        let count_fx = Fixed::from_int(i32::from(absorbed));
        let cx = (sum_x / count_fx).clamp(Fixed::from_int(32), bw - Fixed::from_int(32));
        let cy = (sum_y / count_fx).clamp(Fixed::from_int(32), bh - Fixed::from_int(32));
        let super_dmg = sum_dmg * 27 / 20;

        // Aim slowly toward highest-HP enemy (boss priority).
        let (vx, vy) = if let Some(ti) = self.max_hp_enemy(cx, cy, Fixed::from_int(1400)) {
            let aim = Fixed::atan2(self.enemies[ti].y - cy, self.enemies[ti].x - cx);
            (
                Fixed::cos_rad(aim) * Fixed::from_int(190),
                Fixed::sin_rad(aim) * Fixed::from_int(190),
            )
        } else {
            (Fixed::from_int(120), Fixed::ZERO)
        };

        if self.projectiles.len() < MAX_PROJECTILES {
            self.projectiles.push(Projectile {
                x: cx,
                y: cy,
                vx,
                vy,
                radius: Fixed::from_int(38),
                damage: super_dmg,
                crit: true,
                pierce_left: 0,
                life: Fixed::from_ratio(6, 5),
                from_player: true,
                weapon: None,
                style: ProjStyle::OomSupernova,
                explosion: Fixed::from_int(180),
                burn: dom_burn,
                chill: dom_chill,
                chain: dom_chain.max(2),
                last_hit: 0,
                hit_count: 0,
                len: Fixed::ZERO,
                path: [(Fixed::ZERO, Fixed::ZERO); 8],
                path_n: 0,
                accel: Fixed::ZERO,
                sway: Fixed::ZERO,
                delay: Fixed::ZERO,
                ast: AstFlags::HOMING.union(AstFlags::BREACH_FORCE),
                slot: super::NO_RING_SLOT,
                recurse_depth: 0,
                bounce_left: 0,
                orbit_timer: Fixed::ZERO,
                orbit_angle: Fixed::ZERO,
            });
        }
        self.oom_fusions_count = self.oom_fusions_count.saturating_add(1);
        self.emit(SimEvent::OomFusion {
            x: cx,
            y: cy,
            absorbed,
        });
        true
    }

    /// Spawn a GC Singularity black hole at `(x, y)` (zero heap allocation).
    pub(crate) fn spawn_black_hole(
        &mut self,
        x: Fixed,
        y: Fixed,
        damage: Fixed,
        origin_slot: Option<u8>,
    ) {
        let slot = self.black_holes.iter().position(|b| !b.active).unwrap_or(0);
        self.black_holes[slot] = BlackHole {
            active: true,
            x,
            y,
            radius: Fixed::from_int(115),
            life: Fixed::from_ratio(7, 5),
            damage: damage.max(Fixed::from_int(12)),
            absorbed: 0,
            origin_slot: origin_slot.unwrap_or(super::NO_RING_SLOT),
        };
    }

    /// Tick per-frame ring timers, GC Black Holes, Pointer Bus arcs, and
    /// passive 5-Transformation combat behaviors.
    pub(crate) fn update_synergy(&mut self, dt: Fixed) {
        self.ring_triggered_mask = 0;
        for s in 0..MAX_WEAPONS {
            self.ring_pulse[s] = (self.ring_pulse[s] - dt).max(Fixed::ZERO);
            self.ring_hot_cache[s] = (self.ring_hot_cache[s] - dt).max(Fixed::ZERO);
            self.ring_shock_ready[s] = (self.ring_shock_ready[s] - dt).max(Fixed::ZERO);
            self.ring_thermal_ready[s] = (self.ring_thermal_ready[s] - dt).max(Fixed::ZERO);
        }
        self.cat_missile_cd = (self.cat_missile_cd - dt).max(Fixed::ZERO);

        // 1. Update GC Singularity black holes.
        for bi in 0..MAX_BLACK_HOLES {
            if !self.black_holes[bi].active {
                continue;
            }
            self.black_holes[bi].life -= dt;
            let (bx, by, br) = (
                self.black_holes[bi].x,
                self.black_holes[bi].y,
                self.black_holes[bi].radius,
            );
            // Pull non-boss enemies inward (clamped to walkable tiles in Tower mode).
            for ei in 0..self.enemies.len() {
                if !self.enemies[ei].alive
                    || self.enemies[ei].state == AiState::Burrowed
                    || self.enemies[ei].kind.def().boss
                {
                    continue;
                }
                let (ex, ey) = (self.enemies[ei].x, self.enemies[ei].y);
                let d = dist(bx, by, ex, ey);
                if d > Fixed::from_int(6) && d <= br {
                    let pull = Fixed::from_int(150) * dt;
                    let nx = ex + (bx - ex) / d * pull;
                    let ny = ey + (by - ey) / d * pull;
                    self.move_enemy_to(ei, nx, ny);
                }
            }
            // Swallow enemy bullets within radius.
            let mut pi = 0;
            while pi < self.projectiles.len() {
                if !self.projectiles[pi].from_player
                    && dist(bx, by, self.projectiles[pi].x, self.projectiles[pi].y) <= br
                {
                    self.projectiles.swap_remove(pi);
                    self.black_holes[bi].absorbed = self.black_holes[bi].absorbed.saturating_add(1);
                } else {
                    pi += 1;
                }
            }
            if self.black_holes[bi].life <= Fixed::ZERO {
                let bh = self.black_holes[bi];
                self.black_holes[bi].active = false;
                let burst_n = bh.absorbed.clamp(2, 8);
                let step = Fixed::PI * 2 / i32::from(burst_n);
                for k in 0..burst_n {
                    if self.projectiles.len() >= MAX_PROJECTILES {
                        break;
                    }
                    let a = step * i32::from(k);
                    self.projectiles.push(Projectile {
                        x: bh.x,
                        y: bh.y,
                        vx: Fixed::cos_rad(a) * Fixed::from_int(440),
                        vy: Fixed::sin_rad(a) * Fixed::from_int(440),
                        radius: Fixed::from_int(6),
                        damage: bh.damage * Fixed::from_ratio(6, 5),
                        crit: true,
                        pierce_left: 1,
                        life: Fixed::from_ratio(7, 5),
                        from_player: true,
                        weapon: None,
                        style: ProjStyle::ReflectedBolt,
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
                        ast: AstFlags::HOMING,
                        slot: bh.origin_slot,
                        recurse_depth: 0,
                        bounce_left: 0,
                        orbit_timer: Fixed::ZERO,
                        orbit_angle: Fixed::ZERO,
                    });
                }
                self.emit(SimEvent::BlackHoleBurst {
                    x: bh.x,
                    y: bh.y,
                    count: burst_n,
                });
            }
        }

        // 2. Pointer Bus high-voltage arcs (O(16) bounded, zero allocation).
        self.pointer_arc_n = 0;
        self.pointer_arc_tick += dt;
        let do_arc_dmg = if self.pointer_arc_tick >= Fixed::from_ratio(1, 5) {
            self.pointer_arc_tick = Fixed::ZERO;
            true
        } else {
            false
        };
        let mut arc_indices = [usize::MAX; MAX_POINTER_ARCS * 2];
        let mut arc_n = 0usize;
        for (i, p) in self.projectiles.iter().enumerate() {
            if p.from_player && p.ast.contains(AstFlags::POINTER_ARC) && arc_n < arc_indices.len() {
                arc_indices[arc_n] = i;
                arc_n += 1;
            }
        }
        let max_arc_d = Fixed::from_int(140);
        for a in 0..arc_n {
            if self.pointer_arc_n >= MAX_POINTER_ARCS {
                break;
            }
            let pa = self.projectiles[arc_indices[a]];
            for b in (a + 1)..arc_n {
                if self.pointer_arc_n >= MAX_POINTER_ARCS {
                    break;
                }
                let pb = self.projectiles[arc_indices[b]];
                if dist(pa.x, pa.y, pb.x, pb.y) <= max_arc_d {
                    self.pointer_arcs[self.pointer_arc_n] = PointerArc {
                        x0: pa.x,
                        y0: pa.y,
                        x1: pb.x,
                        y1: pb.y,
                    };
                    self.pointer_arc_n += 1;
                    if do_arc_dmg {
                        let mx = (pa.x + pb.x) * Fixed::HALF;
                        let my = (pa.y + pb.y) * Fixed::HALF;
                        let arc_dmg = ((pa.damage + pb.damage) * Fixed::from_ratio(1, 4))
                            .max(Fixed::from_int(4));
                        let arc_slot = if pa.slot == pb.slot && usize::from(pa.slot) < MAX_WEAPONS {
                            Some(pa.slot)
                        } else {
                            None
                        };
                        for ei in 0..self.enemies.len() {
                            if !self.enemies[ei].alive {
                                continue;
                            }
                            if dist(mx, my, self.enemies[ei].x, self.enemies[ei].y)
                                <= Fixed::from_int(56) + self.enemies[ei].radius
                            {
                                self.apply_direct_damage_from(
                                    ei, arc_dmg, false, pa.weapon, arc_slot,
                                );
                            }
                        }
                    }
                    break;
                }
            }
        }

        // 3. AGI Singularity 5-second global ring broadcast (-20% CD to all 6 slots).
        self.alch_puddle_cd = (self.alch_puddle_cd - dt).max(Fixed::ZERO);
        self.overdrive_timer = (self.overdrive_timer - dt).max(Fixed::ZERO);
        if self.has_transformation(TransformTag::AiCode) {
            self.agi_broadcast_timer += dt;
            if self.agi_broadcast_timer >= Fixed::from_int(5) {
                self.agi_broadcast_timer = Fixed::ZERO;
                for w in &mut self.weapons {
                    w.cooldown = (w.cooldown * Fixed::from_ratio(4, 5)).max(Fixed::ZERO);
                }
                for p in &mut self.ring_pulse {
                    *p = Fixed::from_ratio(4, 10);
                }
                let (px, py) = (self.player.x, self.player.y);
                self.emit(SimEvent::TransformPulse {
                    tag: TransformTag::AiCode,
                    x: px,
                    y: py,
                });
            }
        }

        // 4. Zen Capybara standing-still lotus (+6 shield/s & 4x bullet reflect).
        if self.has_transformation(TransformTag::SlackHeal)
            && self.idle_time >= Fixed::from_ratio(3, 5)
        {
            self.add_shield(Fixed::from_int(6) * dt);
            self.reflect_nearby_enemy_bullets(Fixed::from_int(68), Fixed::from_int(4));
        }
    }

    /// Reflect enemy projectiles within `radius` around the player into homing
    /// player counter-bolts scaled by `mult`.
    pub(crate) fn reflect_nearby_enemy_bullets(&mut self, radius: Fixed, mult: Fixed) {
        let (px, py) = (self.player.x, self.player.y);
        let mut reflected = 0u32;
        for i in 0..self.projectiles.len() {
            if self.projectiles[i].from_player {
                continue;
            }
            if dist(px, py, self.projectiles[i].x, self.projectiles[i].y) <= radius {
                self.projectiles[i].from_player = true;
                self.projectiles[i].vx = -self.projectiles[i].vx * Fixed::from_ratio(3, 2);
                self.projectiles[i].vy = -self.projectiles[i].vy * Fixed::from_ratio(3, 2);
                self.projectiles[i].damage =
                    (self.projectiles[i].damage * mult).max(Fixed::from_int(16));
                self.projectiles[i].crit = true;
                self.projectiles[i].style = ProjStyle::ReflectedBolt;
                self.projectiles[i].ast.insert(AstFlags::HOMING);
                self.projectiles[i].slot = super::NO_RING_SLOT;
                self.projectiles[i].life = Fixed::from_int(2);
                self.projectiles[i].last_hit = 0;
                reflected += 1;
            }
        }
        if reflected > 0 && self.has_transformation(TransformTag::SlackHeal) {
            self.emit(SimEvent::TransformPulse {
                tag: TransformTag::SlackHeal,
                x: px,
                y: py,
            });
        }
    }

    /// Spawn a recursive split pair when a `RECURSE_SPLIT` projectile hits.
    pub(crate) fn spawn_recurse_children(&mut self, parent: Projectile, hit_uid: u32) {
        if parent.recurse_depth == 0 {
            return;
        }
        let base_a = Fixed::atan2(parent.vy, parent.vx);
        let speed = (parent.vx * parent.vx + parent.vy * parent.vy)
            .sqrt()
            .max(Fixed::from_int(320));
        let offsets = [Fixed::from_ratio(45, 100), -Fixed::from_ratio(45, 100)];
        for off in offsets {
            if self.projectiles.len() >= MAX_PROJECTILES {
                break;
            }
            let a = base_a + off;
            self.projectiles.push(Projectile {
                x: parent.x,
                y: parent.y,
                vx: Fixed::cos_rad(a) * speed,
                vy: Fixed::sin_rad(a) * speed,
                radius: (parent.radius * Fixed::from_ratio(7, 10)).max(Fixed::from_int(3)),
                damage: (parent.damage * Fixed::from_ratio(55, 100)).max(Fixed::ONE),
                crit: parent.crit,
                pierce_left: 0,
                life: Fixed::from_ratio(4, 5),
                from_player: true,
                weapon: parent.weapon,
                style: parent.style,
                explosion: parent.explosion * Fixed::HALF,
                burn: parent.burn,
                chill: parent.chill,
                chain: parent.chain,
                last_hit: hit_uid,
                hit_count: 0,
                len: Fixed::ZERO,
                path: [(Fixed::ZERO, Fixed::ZERO); 8],
                path_n: 0,
                accel: Fixed::ZERO,
                sway: Fixed::ZERO,
                delay: Fixed::ZERO,
                // Child directions are chosen by the split, not the player.
                ast: AstFlags(parent.ast.0 & !AstFlags::DIRECTED.0),
                slot: parent.slot,
                recurse_depth: parent.recurse_depth.saturating_sub(1),
                bounce_left: parent.bounce_left.min(1),
                orbit_timer: Fixed::ZERO,
                orbit_angle: Fixed::ZERO,
            });
        }
    }

    /// Triggered when any player attack lands a crit: drives Cyber Cat God
    /// mini-cat missiles and AGI Singularity code-bolt strikes.
    pub(crate) fn on_player_crit(&mut self, slot: usize, tx: Fixed, ty: Fixed, dmg: Fixed) {
        if slot < MAX_WEAPONS {
            let flags = self.compiled_ring[slot].flags;
            if flags.contains(AstFlags::CRIT_OVERCLOCK) {
                self.emit_ring_signal(slot, SignalKind::Crit);
            }
            if flags.contains(AstFlags::SHIELD_REFLECT) {
                self.add_shield(Fixed::from_int(2));
                self.reflect_nearby_enemy_bullets(Fixed::from_int(44), Fixed::from_int(2));
            }
        }
        if self.has_transformation(TransformTag::MemeCat) && self.cat_missile_cd <= Fixed::ZERO {
            self.cat_missile_cd = Fixed::from_ratio(2, 5);
            if self.projectiles.len() < MAX_PROJECTILES {
                let aim = Fixed::atan2(ty - self.player.y, tx - self.player.x);
                self.projectiles.push(Projectile {
                    x: self.player.x,
                    y: self.player.y,
                    vx: Fixed::cos_rad(aim) * Fixed::from_int(420),
                    vy: Fixed::sin_rad(aim) * Fixed::from_int(420),
                    radius: Fixed::from_int(7),
                    damage: (dmg * Fixed::from_ratio(4, 5)).max(Fixed::from_int(14)),
                    crit: false,
                    pierce_left: 0,
                    life: Fixed::from_ratio(9, 5),
                    from_player: true,
                    weapon: None,
                    style: ProjStyle::MiniCat,
                    explosion: Fixed::from_int(48),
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
                    ast: AstFlags::HOMING,
                    slot: super::NO_RING_SLOT,
                    recurse_depth: 0,
                    bounce_left: 0,
                    orbit_timer: Fixed::ZERO,
                    orbit_angle: Fixed::ZERO,
                });
                let (px, py) = (self.player.x, self.player.y);
                self.emit(SimEvent::TransformPulse {
                    tag: TransformTag::MemeCat,
                    x: px,
                    y: py,
                });
            }
        }
        if self.has_transformation(TransformTag::AiCode) {
            // Code-rain bolt splash around the crit target.
            let bolt_dmg = (dmg * Fixed::from_ratio(3, 10)).max(Fixed::from_int(6));
            for ei in 0..self.enemies.len() {
                if self.enemies[ei].alive
                    && dist(tx, ty, self.enemies[ei].x, self.enemies[ei].y)
                        <= Fixed::from_int(64) + self.enemies[ei].radius
                {
                    self.apply_direct_damage(ei, bolt_dmg, false, None);
                }
            }
        }
        if self.has_transformation(TransformTag::CapitalDebt)
            && self.player.materials >= 50
            && self.rng.chance(Fixed::from_ratio(35, 100))
        {
            self.emit(SimEvent::TransformPulse {
                tag: TransformTag::CapitalDebt,
                x: tx,
                y: ty,
            });
        }
    }
}

fn apply_middleware_to_slot(spec: &mut CompiledSlot, m: MiddlewareInst) {
    let tier = m.tier.clamp(1, 4);
    match m.id {
        MiddlewareId::RecurseProxy => {
            spec.flags.insert(AstFlags::RECURSE_SPLIT);
            spec.recurse_depth = spec.recurse_depth.max(if tier >= 4 { 2 } else { 1 });
        }
        MiddlewareId::MemoryLeak => {
            spec.flags.insert(AstFlags::MEMORY_LEAK);
            spec.flags.insert(AstFlags::WALL_BOUNCE);
            spec.life_mult = spec.life_mult * Fixed::from_ratio(5, 2);
            spec.bounce_left = spec.bounce_left.max(4 + tier);
        }
        MiddlewareId::PointerBus => {
            spec.flags.insert(AstFlags::POINTER_ARC);
        }
        MiddlewareId::GcBlackHole => {
            spec.flags.insert(AstFlags::GC_SINGULARITY);
        }
        MiddlewareId::HotReloadBeam => {
            spec.flags.insert(AstFlags::HOT_RELOAD_RAY);
            spec.dmg_mult = spec.dmg_mult * Fixed::from_ratio(115, 100);
        }
        MiddlewareId::ForkThread => {
            spec.flags.insert(AstFlags::MULTITHREAD);
            spec.extra_pellets = spec.extra_pellets.saturating_add(2);
            spec.dmg_mult = spec.dmg_mult * Fixed::from_ratio(70, 100);
            spec.cd_mult = spec.cd_mult * Fixed::from_ratio(110, 100);
        }
        MiddlewareId::EventLoop => {
            spec.flags.insert(AstFlags::CRIT_OVERCLOCK);
            spec.event_loop_crit = true;
            spec.event_loop_kill_back = true;
        }
        MiddlewareId::EspressoPump => {
            spec.flags.insert(AstFlags::COFFEE_SPLASH);
            spec.signal_out = SignalKind::Wet;
        }
        MiddlewareId::CryoPipe => {
            spec.flags.insert(AstFlags::CRYO_FREEZE);
            spec.signal_out = SignalKind::Freeze;
        }
        MiddlewareId::OrbitMiddleware => {
            spec.flags.insert(AstFlags::ORBITAL_LOCK);
        }
        MiddlewareId::BountyHook => {
            spec.flags.insert(AstFlags::BOUNTY_KILL);
            spec.bounty_debt_crit = true;
        }
        MiddlewareId::DemolitionDriver => {
            spec.flags.insert(AstFlags::BREACH_FORCE);
        }
        MiddlewareId::HomingRouter => {
            spec.flags.insert(AstFlags::HOMING);
            spec.life_mult = spec.life_mult * Fixed::from_ratio(6, 5);
        }
        MiddlewareId::FlameBarrel => {
            spec.flags.insert(AstFlags::OIL_IGNITE);
            spec.signal_out = SignalKind::Ignite;
            spec.dmg_mult = spec.dmg_mult * Fixed::from_ratio(5, 4);
        }
        MiddlewareId::CritCompiler => {
            spec.flags.insert(AstFlags::CRIT_OVERCLOCK);
            spec.signal_out = SignalKind::Crit;
            spec.cd_mult = spec.cd_mult * Fixed::from_ratio(88, 100);
        }
        MiddlewareId::ShieldProxy => {
            spec.flags.insert(AstFlags::SHIELD_REFLECT);
            spec.dmg_mult = spec.dmg_mult * Fixed::from_ratio(115, 100);
        }
        MiddlewareId::MirrorProxy => {
            spec.flags.insert(AstFlags::MIRROR_SPLIT);
            spec.flags.insert(AstFlags::WALL_BOUNCE);
            spec.bounce_left = spec.bounce_left.max(2 + tier / 2);
            spec.life_mult = spec.life_mult * Fixed::from_ratio(7, 5);
        }
        MiddlewareId::KillPipeline => {
            spec.flags.insert(AstFlags::KILL_PIPELINE);
            spec.flags.insert(AstFlags::CRIT_OVERCLOCK);
            spec.dmg_mult = spec.dmg_mult * Fixed::from_ratio(110, 100);
        }
        MiddlewareId::QuantumSync => {
            spec.flags.insert(AstFlags::QUANTUM_SYNC);
            spec.signal_out = SignalKind::Crit;
            spec.dmg_mult = spec.dmg_mult * Fixed::from_ratio(115, 100);
        }
    }
}
