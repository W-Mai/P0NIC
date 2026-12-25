//! Four usable directional links activate resonance. The combat tally
//! counts a charge when spent, never when refreshed.
use super::{AstFlags, MAX_WEAPONS, OfferKind, Phase, RingEntry, Sim, SimEvent, dist};
use crate::data::{MiddlewareScope, WeaponId, WeaponKind};
use mirui::types::Fixed;

/// Directed edge bitflags on the 6-slot Execution Ring (`cw[s]` = edge `s -> (s+1)%6`,
/// `ccw[s]` = edge `s -> (s+5)%6`).
pub const EDGE_MIDDLEWARE: u8 = 1 << 0;
pub const EDGE_HEAT: u8 = 1 << 1;
pub const EDGE_SHOCK: u8 = 1 << 2;
pub const EDGE_CRIT: u8 = 1 << 3;

/// Exact directed dataflow across the 6 clockwise (`cw`) and 6 counter-clockwise
/// (`ccw`) inter-slot conduits on the Execution Ring.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RingEdgeFlow {
    pub cw: [u8; MAX_WEAPONS],
    pub ccw: [u8; MAX_WEAPONS],
    pub closed_loop: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stance {
    #[default]
    Direct,
    Orbit,
    Flashover,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Transfer {
    pub to: u8,
    pub heat: bool,
    pub shock: bool,
    pub crit: bool,
    pub modifiers: u8,
}

impl Transfer {
    pub fn active(self) -> bool {
        self.heat || self.shock || self.crit || self.modifiers != 0
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    pub from: Option<WeaponId>,
    pub to: Option<WeaponId>,
    pub heat: u16,
    pub shock: u16,
    pub crit: u16,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Loadout {
    pub stance: Stance,
    pub tally: [Tally; MAX_WEAPONS],
}

impl Sim {
    pub fn transfer(&self, s: usize) -> Transfer {
        let mut flow = Transfer::default();
        if s >= MAX_WEAPONS {
            return flow;
        }
        if !matches!(self.ring_entry(s), RingEntry::Weapon(_)) {
            for i in self.ring_slot_targets(s).into_iter().flatten() {
                flow.modifiers |= 1 << i;
            }
            return flow;
        }
        let Some(next) = self.next_weapon_slot(s).filter(|&i| i != s) else {
            return flow;
        };
        // These two actions bypass the hit / signal pipeline entirely.
        if matches!(
            self.weapon_at(s),
            Some(WeaponId::PoDing | WeaponId::TuiTuiTui)
        ) {
            return flow;
        }
        let consumes = self.weapon_at(next).is_some_and(|w| {
            w.def().pattern == 0 && !matches!(w, WeaponId::PoDing | WeaponId::TuiTuiTui)
        });
        let src = self.compiled_ring[s];
        let sink = self.compiled_ring[next];
        let wet = src.flags.contains(AstFlags::COFFEE_SPLASH);
        flow.to = next as u8;
        flow.shock = consumes && wet && sink.shock_affinity;
        flow.heat =
            consumes && !wet && src.flags.contains(AstFlags::OIL_IGNITE) && sink.thermal_affinity;
        flow.crit = src.flags.contains(AstFlags::CRIT_OVERCLOCK);
        flow
    }

    /// Compute exact directed CW/CCW conduit bitmasks across all 6 ring edges.
    ///
    /// - `MiddlewareScope::Downstream` lights CW hops from `slot` to `next_weapon_slot(slot)`.
    /// - `MiddlewareScope::BothNeighbors` lights CW to `next_weapon_slot(slot)` and CCW to
    ///   `prev_weapon_slot(slot)`. When only 1 weapon exists (`next == prev`), lights ONLY
    ///   the shorter single direction so a 1-hop back-link never wraps 5 empty slots.
    /// - Weapon signal transfers (`Heat`/`Shock`/`Crit`) light CW hops to `transfer(slot).to`.
    pub fn ring_edge_flow(&self) -> RingEdgeFlow {
        let mut flow = RingEdgeFlow {
            closed_loop: self.ring_closed_loop,
            ..RingEdgeFlow::default()
        };
        let mark_cw = |cw: &mut [u8; MAX_WEAPONS], from: usize, to: usize, bits: u8| {
            if from >= MAX_WEAPONS || to >= MAX_WEAPONS || from == to || bits == 0 {
                return;
            }
            let mut cur = from;
            for _ in 0..MAX_WEAPONS {
                cw[cur] |= bits;
                cur = (cur + 1) % MAX_WEAPONS;
                if cur == to {
                    break;
                }
            }
        };
        let mark_ccw = |ccw: &mut [u8; MAX_WEAPONS], from: usize, to: usize, bits: u8| {
            if from >= MAX_WEAPONS || to >= MAX_WEAPONS || from == to || bits == 0 {
                return;
            }
            let mut cur = from;
            for _ in 0..MAX_WEAPONS {
                ccw[cur] |= bits;
                cur = (cur + MAX_WEAPONS - 1) % MAX_WEAPONS;
                if cur == to {
                    break;
                }
            }
        };
        for slot in 0..MAX_WEAPONS {
            match self.ring_entry(slot) {
                RingEntry::Middleware(m) => {
                    let targets = self.ring_slot_targets(slot);
                    let Some(first) = targets[0] else {
                        continue;
                    };
                    match m.id.def().scope {
                        MiddlewareScope::Downstream => {
                            mark_cw(&mut flow.cw, slot, first, EDGE_MIDDLEWARE);
                        }
                        MiddlewareScope::BothNeighbors => {
                            if let Some(second) = targets[1] {
                                mark_cw(&mut flow.cw, slot, first, EDGE_MIDDLEWARE);
                                mark_ccw(&mut flow.ccw, slot, second, EDGE_MIDDLEWARE);
                            } else {
                                // Only one weapon in the ring (`next == prev`): pick the shorter side.
                                let cw_hops = (first + MAX_WEAPONS - slot) % MAX_WEAPONS;
                                let ccw_hops = (slot + MAX_WEAPONS - first) % MAX_WEAPONS;
                                if ccw_hops < cw_hops {
                                    mark_ccw(&mut flow.ccw, slot, first, EDGE_MIDDLEWARE);
                                } else {
                                    mark_cw(&mut flow.cw, slot, first, EDGE_MIDDLEWARE);
                                }
                            }
                        }
                    }
                }
                RingEntry::Weapon(_) => {
                    let tr = self.transfer(slot);
                    let mut bits = 0u8;
                    if tr.heat {
                        bits |= EDGE_HEAT;
                    }
                    if tr.shock {
                        bits |= EDGE_SHOCK;
                    }
                    if tr.crit {
                        bits |= EDGE_CRIT;
                    }
                    if bits != 0 {
                        mark_cw(&mut flow.cw, slot, usize::from(tr.to), bits);
                    }
                }
                RingEntry::Empty => {}
            }
        }
        flow
    }

    fn weapon_at(&self, slot: usize) -> Option<WeaponId> {
        if let RingEntry::Weapon(w) = self.ring_entry(slot) {
            Some(self.weapons[w].def)
        } else {
            None
        }
    }

    fn tally_key(&self, s: usize, t: usize) -> Tally {
        Tally {
            from: self.weapon_at(s),
            to: self.weapon_at(t),
            ..Tally::default()
        }
    }

    pub fn last_transfer(&self, s: usize) -> Option<Tally> {
        let n = self.next_weapon_slot(s)?;
        let k = self.tally_key(s, n);
        self.loadout
            .tally
            .get(s)
            .copied()
            .filter(|t| t.from.is_some() && t.from == k.from && t.to == k.to)
    }

    pub(super) fn tally_transfer(&mut self, s: usize, t: usize) -> &mut Tally {
        let key = self.tally_key(s, t);
        let tally = &mut self.loadout.tally[s];
        if (tally.from, tally.to) != (key.from, key.to) {
            *tally = key
        }
        tally
    }

    pub(super) fn spend_charges(&mut self, target: usize) -> (Fixed, bool) {
        let spec = self.compiled_ring[target];
        let shock = self.ring_shock_ready[target] > Fixed::ZERO && spec.shock_affinity;
        let heat = self.ring_thermal_ready[target] > Fixed::ZERO && spec.thermal_affinity;
        if shock || heat {
            if shock {
                self.ring_shock_ready[target] = Fixed::ZERO
            }
            if heat {
                self.ring_thermal_ready[target] = Fixed::ZERO
            }
            if let Some(source) = self.prev_weapon_slot(target).filter(|&s| s != target) {
                let tally = self.tally_transfer(source, target);
                tally.shock = tally.shock.saturating_add(u16::from(shock));
                tally.heat = tally.heat.saturating_add(u16::from(heat));
                self.ring_pulse[target] = Fixed::HALF;
            }
        }
        (
            if shock {
                Fixed::from_int(3)
            } else {
                Fixed::ONE
            },
            heat,
        )
    }

    pub(super) fn begin_encounter(&mut self) {
        self.loadout.tally = [Tally::default(); MAX_WEAPONS];
        self.ring_shock_ready.fill(Fixed::ZERO);
        self.ring_thermal_ready.fill(Fixed::ZERO);
        self.ring_pulse.fill(Fixed::ZERO);
        self.damage_ledger.clear_encounter();
    }

    pub fn supports_stance(&self, stance: Stance) -> bool {
        if stance == Stance::Direct {
            return true;
        }
        !self.daily_run
            && self.weapons.iter().any(|w| {
                if matches!(w.def, WeaponId::PoDing | WeaponId::TuiTuiTui) {
                    return false;
                }
                let flags = self.compiled_ring[usize::from(w.ring_slot)].flags;
                match stance {
                    Stance::Orbit => {
                        w.def.def().kind == WeaponKind::Ranged
                            && w.def.def().pattern == 0
                            && !flags.contains(AstFlags::ORBITAL_LOCK)
                    }
                    Stance::Flashover => flags.contains(AstFlags::OIL_IGNITE),
                    Stance::Direct => true,
                }
            })
    }

    // No free extra burn: dashing past a burning target pays out the
    // remaining ticks immediately, consuming the fire on that enemy.
    pub(super) fn flashover(&mut self) {
        if self.loadout.stance != Stance::Flashover || self.dash.timer <= Fixed::ZERO {
            return;
        }
        for i in 0..self.enemies.len() {
            let e = self.enemies[i];
            if !e.targetable()
                || e.burn <= Fixed::ZERO
                || e.phase_invuln > Fixed::ZERO
                || dist(e.x, e.y, self.player.x, self.player.y) > e.radius + Fixed::from_int(72)
                || !self
                    .tower
                    .shot_path_clear(self.player.x, self.player.y, e.x, e.y)
            {
                continue;
            }
            self.enemies[i].burn = Fixed::ZERO;
            self.apply_direct_damage_from(
                i,
                e.burn * e.burn_dps,
                false,
                None,
                super::slot_opt(e.burn_slot),
            );
            self.emit(SimEvent::Explosion {
                x: e.x,
                y: e.y,
                radius: e.radius + Fixed::from_int(28),
                friendly: true,
            });
        }
    }

    /// Shop-only scratch copy. Live play always returns to preallocated
    /// combat pools, even after accepting a purchase on an empty field.
    pub(crate) fn fork_run(&self) -> Self {
        let mut s = self.clone();
        fn keep<T>(v: &mut Vec<T>, capacity: usize) {
            v.reserve_exact(capacity.saturating_sub(v.len()));
        }
        keep(&mut s.weapons, MAX_WEAPONS);
        keep(&mut s.enemies, super::MAX_ENEMIES);
        keep(&mut s.projectiles, super::MAX_PROJECTILES);
        keep(&mut s.pickups, super::MAX_PICKUPS);
        keep(&mut s.hazards, super::MAX_HAZARDS);
        keep(&mut s.events, super::MAX_EVENTS);
        keep(&mut s.contacts, super::MAX_EVENTS);
        keep(&mut s.offers, 4);
        keep(&mut s.choices, 4);
        keep(&mut s.items, self.items.capacity());
        s
    }

    /// Apply the full transaction to a private copy. Only an explicitly
    /// confirmed successful copy replaces the real run, including its RNG.
    pub(crate) fn try_purchase(&self, offer: usize, replace: Option<usize>) -> Option<Self> {
        if self.phase != Phase::Shop {
            return None;
        }
        let o = *self.offers.get(offer)?;
        if o.sold {
            return None;
        }
        let mut s = self.fork_run();
        if let Some(slot) = replace {
            if slot >= MAX_WEAPONS
                || !matches!(o.kind, OfferKind::Weapon(..) | OfferKind::Middleware(..))
            {
                return None;
            }
            if !s.sell_ring_slot(slot) {
                // A direct exchange may replace the last weapon with another
                // weapon, but never leave a run without a means of attack.
                if !matches!(o.kind, OfferKind::Weapon(..))
                    || s.weapons.len() != 1
                    || s.ring_entry(slot) != RingEntry::Weapon(0)
                {
                    return None;
                }
                let value = s.ring_slot_sell_value(slot);
                s.damage_ledger.archive_slot(slot);
                s.weapons.clear();
                s.feats.changed_weapon = true;
                s.gain_materials(value);
                s.emit(SimEvent::ShopSold);
            }
        }
        let bought = if s.player.materials >= o.price {
            s.buy(offer)
        } else {
            s.buy_with_debt(offer)
        };
        if !bought || s.weapons.is_empty() {
            return None;
        }
        Some(s)
    }
}
