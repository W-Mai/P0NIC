//! The market and the rehearsal room are separate transactions. The shop,
//! including RNG, offers, inventory and route state, stays untouched until
//! the explicit confirmation edge. A trial never calls the profile writer.
use super::*;
use crate::sim::{Stance, Transfer};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    pub offer: Option<u8>,
    pub from: Option<u8>,
    pub slot: u8,
    pub replace: bool,
    pub stance: Stance,
    pub ready: bool,
    pub trial: Option<TrialScore>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TrialScore {
    pub kills: u32,
    pub damage: i32,
    pub triggers: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Undo {
    a: u8,
    b: u8,
    stance: Stance,
    layout: [(RingSlotKind, u8); 6],
}

fn layout(sim: &Sim) -> [(RingSlotKind, u8); 6] {
    core::array::from_fn(|i| match sim.ring_entry(i) {
        RingEntry::Weapon(w) => (
            RingSlotKind::Weapon(sim.weapons[w].def),
            sim.weapons[w].tier,
        ),
        RingEntry::Middleware(m) => (RingSlotKind::Middleware(m.id), m.tier),
        RingEntry::Empty => (RingSlotKind::Empty, 0),
    })
}

impl Plan {
    fn render(self, s: &Sim) -> Option<Sim> {
        let mut copy = if let Some(offer) = self.offer {
            s.try_purchase(
                usize::from(offer),
                self.replace.then_some(usize::from(self.slot)),
            )?
        } else {
            let mut next = s.fork_run();
            if let Some(from) = self.from
                && from != self.slot
                && !next.swap_ring_slots(usize::from(from), usize::from(self.slot))
            {
                return None;
            }
            next
        };
        copy.loadout.stance = if copy.supports_stance(self.stance) {
            self.stance
        } else {
            Stance::Direct
        };
        Some(copy)
    }
}

impl Game {
    pub fn plan_open(&mut self, offer: Option<usize>) {
        if self.sim.phase != Phase::Shop
            || self.screen != Screen::Arena
            || self.paused
            || self.practice.is_some()
            || self.route_picker.is_some()
        {
            return;
        }
        let replace = match offer {
            Some(i) => {
                let Some(o) = self.sim.offers.get(i).filter(|o| !o.sold) else {
                    return;
                };
                if !matches!(o.kind, OfferKind::Weapon(..) | OfferKind::Middleware(..)) {
                    return;
                }
                self.sim.ring_used() >= 6 && self.sim.offer_auto_merge_tier(o.kind).is_none()
            }
            None => false,
        };
        let slot = self
            .selected_ring_slot
            .filter(|s| self.sim.ring_entry(usize::from(*s)) != RingEntry::Empty)
            .or_else(|| {
                (0..6)
                    .find(|&i| matches!(self.sim.ring_entry(i), RingEntry::Middleware(_)))
                    .map(|i| i as u8)
            })
            .unwrap_or(0);
        let draft = Plan {
            offer: offer.map(|i| i as u8),
            replace,
            slot,
            stance: self.sim.loadout.stance,
            ..Plan::default()
        };
        self.ring_drag = None;
        self.ring_swap_armed = false;
        crate::ui::shop::clear_shop_hover();
        self.rebuild_plan(draft);
    }

    pub(crate) fn review_swap(&mut self, from: usize, to: usize) -> bool {
        if self.paused || self.sim.phase != Phase::Shop || self.sim.ring_used() < 6 {
            return false;
        }
        self.plan_open(None);
        let Some(mut plan) = self.plan else {
            return false;
        };
        plan.from = Some(from as u8);
        plan.slot = to as u8;
        self.rebuild_plan(plan);
        true
    }

    fn rebuild_plan(&mut self, mut plan: Plan) {
        self.proposal = plan.render(&self.sim).map(Box::new);
        plan.ready = self.proposal.is_some();
        if let Some(s) = self.proposal.as_deref() {
            plan.stance = s.loadout.stance
        }
        plan.trial = None;
        self.plan = Some(plan);
        self.cues.push(crate::audio::UI_MOVE);
    }

    pub fn plan_slot(&mut self, slot: usize) {
        if slot >= 6 {
            return;
        }
        let Some(mut plan) = self.plan else { return };
        if plan.offer.is_none() {
            if plan.from.is_none() && self.sim.ring_entry(slot) != RingEntry::Empty {
                plan.from = Some(slot as u8)
            } else if plan.from == Some(slot as u8) {
                plan.from = None;
            }
        } else if !plan.replace {
            return;
        }
        plan.slot = slot as u8;
        self.rebuild_plan(plan);
    }

    pub fn plan_stance(&mut self) {
        let Some(mut plan) = self.plan else { return };
        let Some(next) = self.proposal.as_ref() else {
            return;
        };
        for _ in 0..3 {
            plan.stance = match plan.stance {
                Stance::Direct => Stance::Orbit,
                Stance::Orbit => Stance::Flashover,
                Stance::Flashover => Stance::Direct,
            };
            if next.supports_stance(plan.stance) {
                break;
            }
        }
        self.rebuild_plan(plan);
    }

    pub fn plan_cancel(&mut self) {
        self.plan = None;
        self.proposal = None;
        self.ring_drag = None;
    }

    pub fn plan_accept(&mut self) {
        if self.practice.is_some() || self.sim.phase != Phase::Shop || self.paused {
            return;
        }
        let Some(plan) = self.plan.filter(|p| p.ready) else {
            return;
        };
        let Some(next) = self.proposal.take() else {
            return;
        };
        if plan.offer.is_none() {
            self.remember_order(plan.from.unwrap_or(plan.slot), plan.slot, &next);
            self.selected_ring_slot = Some(plan.slot);
            self.focus_index = crate::ui::circuit::RING_FOCUS_BASE + plan.slot;
        } else {
            self.undo_order = None;
            self.selected_ring_slot = None;
            self.selected_item_index = None;
        }
        self.sim = *next;
        self.plan_cancel();
        self.cues.push(if plan.offer.is_some() {
            crate::audio::SHOP_BUY
        } else {
            crate::audio::UI_CONFIRM
        });
        self.refresh();
    }

    fn remember_order(&mut self, a: u8, b: u8, next: &Sim) {
        if a != b || self.sim.loadout.stance != next.loadout.stance {
            self.undo_order = Some(Undo {
                a,
                b,
                stance: self.sim.loadout.stance,
                layout: layout(next),
            });
        }
    }

    pub(super) fn quick_swap(&mut self, a: usize, b: usize) -> bool {
        if !self.sim.swap_ring_slots(a, b) {
            return false;
        }
        if self.sim.phase == Phase::Shop {
            self.undo_order = Some(Undo {
                a: a as u8,
                b: b as u8,
                stance: self.sim.loadout.stance,
                layout: layout(&self.sim),
            });
        }
        true
    }

    pub fn undo_swap(&mut self) {
        if self.sim.phase != Phase::Shop || self.practice.is_some() {
            return;
        }
        let Some(undo) = self.undo_order.take() else {
            return;
        };
        if layout(&self.sim) != undo.layout {
            return;
        }
        if undo.a != undo.b {
            self.sim
                .swap_ring_slots(usize::from(undo.a), usize::from(undo.b));
        }
        self.sim.loadout.stance = undo.stance;
        self.selected_ring_slot = Some(undo.a);
        self.focus_index = crate::ui::circuit::RING_FOCUS_BASE + undo.a;
        self.plan_cancel();
        self.cues.push(crate::audio::UI_MOVE);
        self.refresh();
    }

    pub(crate) fn validate_order(&mut self) {
        if self.sim.phase != Phase::Shop
            || self
                .undo_order
                .is_some_and(|u| u.layout != layout(&self.sim))
        {
            self.undo_order = None
        }
    }

    pub(super) fn plan_action(&mut self, action: UiAction) -> bool {
        let Some(p) = self.plan else { return false };
        match action {
            UiAction::Back | UiAction::Pause => self.plan_cancel(),
            UiAction::Confirm | UiAction::PrimaryConfirm => self.plan_accept(),
            UiAction::Secondary => self.test_plan(),
            UiAction::TabNext | UiAction::TabPrev => self.plan_stance(),
            UiAction::Reroll if self.undo_order.is_some() && p.offer.is_none() => self.undo_swap(),
            UiAction::Nav(dir) => {
                let d = match dir {
                    NavDir::Left => 5,
                    NavDir::Right => 1,
                    NavDir::Up | NavDir::Down => 3,
                };
                if p.offer.is_none() && p.from.is_none() {
                    let mut origin = p;
                    origin.from = Some(p.slot);
                    self.plan = Some(origin);
                }
                self.plan_slot(usize::from((p.slot + d) % 6));
            }
            _ => {}
        }
        true
    }

    pub(super) fn planner_key(&mut self, key: PhysicalKey, pressed: bool, repeat: bool) -> bool {
        if self.practice.is_some()
            || self.sim.phase != Phase::Shop
            || self.paused
            || self.screen != Screen::Arena
        {
            return false;
        }
        if self.plan.is_none() {
            if pressed && !repeat && self.route_picker.is_none() {
                match key {
                    PhysicalKey::KeyB => {
                        self.plan_open(None);
                        return true;
                    }
                    PhysicalKey::KeyZ if self.undo_order.is_some() => {
                        self.undo_swap();
                        return true;
                    }
                    _ => {}
                }
            }
            return false;
        }
        if !pressed || repeat {
            return true;
        }
        let a = match key {
            PhysicalKey::ArrowLeft | PhysicalKey::KeyA => UiAction::Nav(NavDir::Left),
            PhysicalKey::ArrowRight | PhysicalKey::KeyD => UiAction::Nav(NavDir::Right),
            PhysicalKey::ArrowUp | PhysicalKey::KeyW => UiAction::Nav(NavDir::Up),
            PhysicalKey::ArrowDown | PhysicalKey::KeyS => UiAction::Nav(NavDir::Down),
            PhysicalKey::Space | PhysicalKey::Enter => UiAction::Confirm,
            PhysicalKey::KeyT => UiAction::Secondary,
            PhysicalKey::Tab => UiAction::TabNext,
            PhysicalKey::KeyZ => UiAction::Reroll,
            PhysicalKey::Escape => UiAction::Back,
            _ => return true,
        };
        self.plan_action(a)
    }

    pub fn test_plan(&mut self) {
        if self.sim.daily_run || self.practice.is_some() || self.plan.is_none() {
            return;
        }
        let Some(next) = self.proposal.as_deref() else {
            return;
        };
        let mut trial = next.fork_run();
        trial.drain_events().for_each(drop);
        if !trial.next_wave() {
            return;
        }
        if trial.tower.active {
            trial.prepare_training_floor();
        }
        self.begin_practice(trial, Exercise::Loadout, 12);
    }

    /// A stable description of the edge: moving two identical modules
    /// without changing their recipients is not an extra combo.
    pub(crate) fn flows(sim: &Sim) -> [Transfer; 6] {
        core::array::from_fn(|s| sim.transfer(s))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::WeaponId::*;
    use mirui::core::time::mock;
    use mirui::prelude::App;

    fn snapshot(s: &Sim) -> Vec<u8> {
        let mut bytes = Vec::new();
        assert!(s.save_checkpoint(&mut bytes));
        bytes
    }

    #[test]
    fn trial_returns_exact_shop_even_on_death_or_focus_loss() {
        let _clock = mock::install();
        mock::set_ms(0);
        for mode in [RunMode::Classic, RunMode::Tower] {
            let mut app = App::headless(710, 363);
            let game = crate::install(&mut app);
            game.set_mode(mode);
            game.start_run();
            game.update(|g| {
                g.clear_cine();
                g.sim.phase = Phase::Shop;
                g.sim.player.materials = 342;
                g.sim.weapons.clear();
                for w in [Missile, FireStrike, HeavyClub, IceShard, Sweep, Swing] {
                    assert!(g.sim.grant_weapon(w, 1));
                }
                g.sim.compile_ring();
                g.sim.offers = vec![
                    crate::sim::Offer {
                        kind: OfferKind::Weapon(MultiArrow, 2),
                        price: 58,
                        locked: true,
                        sold: false
                    };
                    4
                ];
                g.refresh();
                let original = snapshot(&g.sim);
                let meta = g.save.read(|s| s.meta_bytes.clone());
                assert!(g.on_key(PhysicalKey::Digit1, true, false));
                assert!(g.plan.unwrap().replace);
                assert_eq!(snapshot(&g.sim), original);
                assert!(g.on_key(PhysicalKey::Numpad2, true, false));
                assert_eq!(g.plan.unwrap().offer, Some(0));
                g.plan_slot(2);
                let purchase = snapshot(g.proposal.as_ref().unwrap());
                for fail in [false, true] {
                    g.test_plan();
                    assert_eq!(g.practice, Some(Exercise::Loadout));
                    if mode == RunMode::Tower {
                        assert!(g.sim.tower.active_combat_room.is_some());
                    }
                    g.set_focus(false);
                    g.set_visible(false);
                    g.tick(g.clock_ms + 25);
                    assert_eq!(g.practice_seconds, 12);
                    g.set_visible(true);
                    g.set_focus(true);
                    g.sim.player.materials = 7777;
                    if fail {
                        g.sim.player.hp = Fixed::ZERO;
                    }
                    for _ in 0..800 {
                        g.tick(g.clock_ms + 17);
                        if g.practice.is_none() {
                            break;
                        }
                    }
                    assert_eq!(g.screen, Screen::Arena);
                    assert!(g.practice.is_none());
                    assert!(g.plan.unwrap().trial.is_some());
                    assert_eq!(snapshot(&g.sim), original);
                    assert_eq!(g.save.read(|s| s.meta_bytes.clone()), meta);
                    assert_eq!(snapshot(g.proposal.as_ref().unwrap()), purchase);
                }
                g.plan_cancel();
                assert_eq!(snapshot(&g.sim), original);
                g.smart_buy(0);
                g.plan_slot(2);
                g.plan_accept();
                g.plan_accept();
                assert_eq!(snapshot(&g.sim), purchase);
                g.plan_open(None);
                g.plan_slot(1);
                g.plan_slot(2);
                g.plan_stance();
                g.plan_accept();
                assert_eq!(g.sim.loadout.stance, Stance::Orbit);
                g.undo_swap();
                assert!(g.undo_order.is_none());
                assert_eq!(snapshot(&g.sim), purchase);
            });
        }
    }
}
