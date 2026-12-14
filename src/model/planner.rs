//! Ordinary moves and purchases go straight to the live ring. Only a
//! trade-in or an explicit preview needs a draft. Trials never write saves.
use super::*;
use crate::sim::shop::{debt_cost_for_tier, offer_effective_tier};
use crate::sim::{Stance, Transfer};

/// A price quote, not a second simulation. Choosing a slot is explicit so
/// repeating the buy command never silently sells the first piece of gear.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Trade {
    Choose,
    Cash(i32),
    Borrow(u8),
    LastWeapon,
    Short,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    pub offer: Option<u8>,
    pub from: Option<u8>,
    pub slot: u8,
    pub replace: bool,
    /// Short destination picker for purchases that require a sale.
    pub(crate) trade: Option<Trade>,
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
    pub(super) fn preview_focused(&mut self) {
        let offer = if crate::ui::shop::shop_tab() == 0 {
            let index = usize::from(
                crate::ui::shop::shop_hover()
                    .get()
                    .unwrap_or(self.focus_index),
            );
            self.sim
                .offers
                .get(index)
                .filter(|o| {
                    !o.sold && matches!(o.kind, OfferKind::Weapon(..) | OfferKind::Middleware(..))
                })
                .map(|_| index)
        } else {
            None
        };
        self.plan_open(offer);
    }

    pub fn plan_open(&mut self, offer: Option<usize>) {
        self.open_draft(offer, false);
    }

    pub(super) fn choose_trade_in(&mut self, offer: usize) {
        self.open_draft(Some(offer), true);
    }

    fn open_draft(&mut self, offer: Option<usize>, quick: bool) {
        if self.sim.phase != Phase::Shop
            || self.plan.is_some()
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
                self.sim.needs_trade_in(o.kind)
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
            trade: quick.then_some(Trade::Choose),
            slot,
            stance: self.sim.loadout.stance,
            ..Plan::default()
        };
        self.ring_drag = None;
        self.ring_swap_armed = false;
        crate::ui::shop::clear_shop_hover();
        if quick {
            self.plan = Some(draft);
            self.cues.push(crate::audio::UI_MOVE);
        } else {
            self.rebuild_plan(draft);
        }
    }

    pub fn expand_trade_in(&mut self) {
        if let Some(mut p) = self.plan.filter(|p| p.trade.is_some()) {
            p.trade = None;
            self.rebuild_plan(p);
        }
    }

    pub(crate) fn trade_quote(&self, slot: usize) -> Option<Trade> {
        let i = usize::from(self.plan.filter(|p| p.replace)?.offer?);
        let s = &self.sim;
        let o = s.offers.get(i).filter(|o| !o.sold)?;
        match s.ring_entry(slot) {
            RingEntry::Empty => return None,
            RingEntry::Weapon(_)
                if s.weapons.len() == 1 && matches!(o.kind, OfferKind::Middleware(..)) =>
            {
                return Some(Trade::LastWeapon);
            }
            _ => {}
        }
        let cost = o.price - s.ring_slot_sell_value(slot);
        Some(if cost <= s.player.materials {
            Trade::Cash(cost)
        } else if s.debt.pct < 100 {
            let raw = debt_cost_for_tier(offer_effective_tier(o.kind));
            Trade::Borrow(s.preview_tech_debt(raw, true))
        } else {
            Trade::Short
        })
    }

    /// Cash prices are labelled actions. Borrowing always takes a separate
    /// confirmation, even if the player taps several slots in a row.
    pub fn trade_in_at(&mut self, slot: usize) {
        if slot >= 6 || !self.plan.is_some_and(|p| p.trade.is_some()) {
            return;
        }
        self.plan_slot(slot);
        if matches!(self.plan.and_then(|p| p.trade), Some(Trade::Cash(_))) {
            self.plan_accept();
        }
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
        if plan.trade.is_some() {
            let quote = self.trade_quote(slot).unwrap_or(Trade::Choose);
            plan.trade = Some(quote);
            plan.ready = matches!(quote, Trade::Cash(_) | Trade::Borrow(_));
            self.plan = Some(plan);
            self.cues.push(crate::audio::UI_MOVE);
        } else {
            self.rebuild_plan(plan);
        }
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
        let next = if let Some(quote) = plan.trade {
            // Revalidate before committing. A stale cash quote must never
            // turn into a loan. Only now pay for the atomic transaction.
            if self.trade_quote(usize::from(plan.slot)) != Some(quote) {
                return;
            }
            plan.render(&self.sim).map(Box::new)
        } else {
            self.proposal.take()
        };
        let Some(next) = next else { return };
        if plan.offer.is_none() {
            self.remember_order(plan.from.unwrap_or(plan.slot), plan.slot, &next);
            self.focus_after_order(plan.slot);
        }
        self.sim = *next;
        self.plan_cancel();
        if plan.offer.is_some() {
            self.undo_order = None;
            self.cues.push(crate::audio::SHOP_BUY);
            self.finish_purchase();
        } else {
            self.cues.push(crate::audio::UI_CONFIRM);
            self.refresh();
        }
    }

    fn focus_after_order(&mut self, slot: u8) {
        // Undo and preview also work from the market. Keep the active offer
        // there, otherwise Space would act on an invisible ring control.
        if crate::ui::shop::shop_tab() == 1 {
            crate::ui::shop::clear_shop_hover();
            self.selected_item_index = None;
            self.selected_ring_slot = Some(slot);
            self.ring_swap_armed = false;
            self.focus_index = crate::ui::circuit::RING_FOCUS_BASE + slot;
        }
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
        let stance = self.sim.loadout.stance;
        if self.plan.is_some() || !self.sim.swap_ring_slots(a, b) {
            return false;
        }
        if self.sim.phase == Phase::Shop {
            self.undo_order = Some(Undo {
                a: a as u8,
                b: b as u8,
                stance,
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
        self.focus_after_order(undo.a);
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
            UiAction::CycleTarget | UiAction::Secondary if p.trade.is_some() => {
                self.expand_trade_in()
            }
            UiAction::Secondary => self.test_plan(),
            UiAction::TabNext | UiAction::TabPrev if p.trade.is_none() => self.plan_stance(),
            UiAction::Reroll if self.undo_order.is_some() && p.offer.is_none() => self.undo_swap(),
            UiAction::Nav(_) | UiAction::TabNext | UiAction::TabPrev => {
                let d = match action {
                    UiAction::Nav(NavDir::Left) | UiAction::TabPrev => 5,
                    UiAction::Nav(NavDir::Right) | UiAction::TabNext => 1,
                    _ => 3,
                };
                if p.offer.is_none() && p.from.is_none() {
                    let mut origin = p;
                    origin.from = Some(p.slot);
                    self.plan = Some(origin);
                }
                let slot = if p.trade == Some(Trade::Choose) && d == 1 {
                    p.slot
                } else {
                    (p.slot + d) % 6
                };
                self.plan_slot(usize::from(slot));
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
            || self.pending_run_change.is_some()
            || crate::ui::settings::settings_ui().get().open
            || crate::ui::codex::meta_ui().get().open
        {
            return false;
        }
        if self.plan.is_none() {
            if pressed && !repeat && self.route_picker.is_none() {
                match key {
                    PhysicalKey::KeyB => {
                        self.preview_focused();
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
        if self.plan.is_some_and(|p| p.replace) {
            let slot = match key {
                PhysicalKey::Digit1 | PhysicalKey::Numpad1 => Some(0),
                PhysicalKey::Digit2 | PhysicalKey::Numpad2 => Some(1),
                PhysicalKey::Digit3 | PhysicalKey::Numpad3 => Some(2),
                PhysicalKey::Digit4 | PhysicalKey::Numpad4 => Some(3),
                PhysicalKey::Digit5 | PhysicalKey::Numpad5 => Some(4),
                PhysicalKey::Digit6 | PhysicalKey::Numpad6 => Some(5),
                _ => None,
            };
            if let Some(i) = slot {
                self.plan_slot(i);
                return true;
            }
        }
        let a = match key {
            PhysicalKey::KeyQ => UiAction::Nav(NavDir::Left),
            PhysicalKey::KeyE => UiAction::Nav(NavDir::Right),
            PhysicalKey::KeyB => UiAction::CycleTarget,
            PhysicalKey::ArrowLeft | PhysicalKey::KeyA => UiAction::Nav(NavDir::Left),
            PhysicalKey::ArrowRight | PhysicalKey::KeyD => UiAction::Nav(NavDir::Right),
            PhysicalKey::ArrowUp | PhysicalKey::KeyW => UiAction::Nav(NavDir::Up),
            PhysicalKey::ArrowDown | PhysicalKey::KeyS => UiAction::Nav(NavDir::Down),
            PhysicalKey::Space | PhysicalKey::Enter | PhysicalKey::NumpadEnter => UiAction::Confirm,
            PhysicalKey::KeyT => UiAction::Secondary,
            PhysicalKey::Tab => UiAction::TabNext,
            PhysicalKey::KeyZ => UiAction::Reroll,
            PhysicalKey::Escape | PhysicalKey::Backspace => UiAction::Back,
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

    fn with_market(count: usize, f: impl FnOnce(&mut Game)) {
        let _clock = mock::install();
        mock::set_ms(0);
        let mut app = App::headless(710, 363);
        let game = crate::install(&mut app);
        game.start_run();
        game.update(|g| {
            g.clear_cine();
            g.sim.phase = Phase::Shop;
            g.sim.player.materials = 200;
            g.sim.weapons.clear();
            g.sim.middlewares.fill(None);
            for id in [Missile, FireStrike, HeavyClub, IceShard, Sweep, Swing]
                .into_iter()
                .take(count)
            {
                assert!(g.sim.grant_weapon(id, 1));
            }
            g.sim.offers = [
                OfferKind::Weapon(Sweep, 1),
                OfferKind::Middleware(MiddlewareId::HomingRouter, 1),
                OfferKind::Weapon(Missile, 1),
                OfferKind::Middleware(MiddlewareId::HomingRouter, 1),
            ]
            .into_iter()
            .map(|kind| crate::sim::Offer {
                kind,
                price: 30,
                locked: false,
                sold: false,
            })
            .collect();
            g.refresh();
            f(g);
        });
    }

    #[test]
    fn full_ring_shifts_follow_the_module_and_undo_one_step_without_a_draft() {
        use crate::ui::circuit::RING_FOCUS_BASE;
        use PhysicalKey::*;
        with_market(6, |g| {
            g.on_key(Tab, true, false);
            let first = g.ring_slots[0].kind;
            crate::ui::shop::set_shop_hover(Some(RING_FOCUS_BASE + 3));
            for (key, slot) in [(KeyQ, 5), (KeyQ, 4), (KeyQ, 3), (KeyE, 4), (KeyZ, 3)] {
                assert!(g.on_key(key, true, false));
                g.on_key(key, false, false);
                assert_eq!(g.selected_ring_slot, Some(slot));
                assert_eq!(g.focus_index, RING_FOCUS_BASE + slot);
                assert_eq!(g.ring_slots[slot as usize].kind, first);
                assert_eq!(crate::ui::shop::shop_hover().get(), None);
                assert!(g.plan.is_none() && g.proposal.is_none());
            }
            // Controller shoulder, jump-swap and drag-release all commit in place.
            g.dispatch_action(UiAction::TabNext);
            assert_eq!(g.ring_slots[4].kind, first);
            g.arm_ring_swap_at(4);
            g.tap_ring_slot(0);
            assert_eq!(g.ring_slots[0].kind, first);
            g.move_ring_slot_at(0, 5);
            assert_eq!(g.ring_slots[5].kind, first);
            assert!(g.plan.is_none() && g.proposal.is_none());
            g.on_key(KeyB, true, false);
            assert!(g.plan.is_some_and(|p| p.offer.is_none()));
            g.on_key(Escape, true, false);
            assert!(g.plan.is_none());
        });
    }

    #[test]
    fn rapid_buys_and_both_full_ring_merges_never_open_the_planner() {
        use PhysicalKey::*;
        with_market(4, |g| {
            let before = snapshot(&g.sim);
            g.focus_index = 0;
            g.on_key(KeyB, true, false);
            assert_eq!(g.plan.unwrap().offer, Some(0));
            g.on_key(Escape, true, false);
            assert_eq!(snapshot(&g.sim), before);
            for (i, key) in [Digit1, Numpad2, Digit3, Numpad4].into_iter().enumerate() {
                g.on_key(key, true, false);
                assert!(g.offers[i].sold);
                assert!(g.plan.is_none() && g.proposal.is_none());
                assert_eq!(g.sim.ring_used(), (5 + i).min(6));
                assert_eq!(g.sim.player.materials, 200 - 30 * (i + 1) as i32);
            }
            assert!(
                g.sim
                    .weapons
                    .iter()
                    .any(|w| w.def == Missile && w.tier == 2)
            );
            assert!(
                g.sim
                    .middlewares
                    .iter()
                    .flatten()
                    .any(|m| m.id == MiddlewareId::HomingRouter && m.tier == 2)
            );
            g.on_key(Digit1, true, false);
            assert_eq!(g.sim.player.materials, 80);
            assert!(g.plan.is_none());
        });
        with_market(4, |g| {
            g.focus_index = 0;
            assert!(g.dispatch_action(UiAction::Confirm));
            g.smart_buy(1);
            assert!(g.sim.offers[..2].iter().all(|o| o.sold));
            assert!(g.plan.is_none());
            g.sim.player.materials = 0;
            g.on_key(Digit3, true, false);
            assert!(!g.offers[2].sold);
            assert_eq!(g.focus_index, 2);
            assert_eq!(g.sim.debt.borrowed_count, 0);
            g.on_key(Space, true, false);
            assert!(g.offers[2].sold);
            assert_eq!(g.sim.debt.borrowed_count, 1);
            assert!(g.plan.is_none());
        });
    }

    #[test]
    fn trade_in_needs_a_destination_and_never_borrows_on_slot_tap() {
        use PhysicalKey::*;
        with_market(6, |g| {
            let before = snapshot(&g.sim);
            g.on_key(Digit2, true, false);
            assert!(g.plan.is_some_and(|p| p.trade.is_some() && !p.ready));
            g.on_key(Space, true, false);
            g.on_key(Numpad6, true, false);
            assert_eq!(g.plan.unwrap().slot, 5);
            assert!(g.proposal.is_none());
            g.on_key(Escape, true, false);
            assert_eq!(snapshot(&g.sim), before);
            let purchase = snapshot(&g.sim.try_purchase(1, Some(5)).unwrap());
            g.smart_buy(1);
            g.trade_in_at(5);
            assert!(g.plan.is_none());
            assert_eq!(snapshot(&g.sim), purchase);
        });
        with_market(6, |g| {
            g.sim.player.materials = 0;
            g.sim.offers[1].price = 300;
            g.refresh();
            let before = snapshot(&g.sim);
            g.smart_buy(1);
            g.trade_in_at(0);
            assert!(g.plan.is_some_and(|p| p.ready && p.trade.is_some()));
            assert_eq!(snapshot(&g.sim), before);
            assert!(g.proposal.is_none());
            g.dispatch_action(UiAction::CycleTarget);
            assert!(g.proposal.is_some());
            assert!(
                g.plan
                    .is_some_and(|p| p.trade.is_none() && p.offer == Some(1))
            );
            g.on_key(Escape, true, false);
            assert_eq!(snapshot(&g.sim), before);
            g.smart_buy(1);
            g.trade_in_at(2);
            g.plan_accept();
            assert!(g.offers[1].sold);
            assert_eq!(g.sim.debt.borrowed_count, 1);
        });
    }

    #[test]
    fn market_undo_keeps_space_on_the_offer_and_stale_quotes_never_borrow() {
        use PhysicalKey::*;
        with_market(6, |g| {
            g.focus_index = 0;
            g.on_key(Tab, true, false);
            g.on_key(KeyE, true, false);
            g.on_key(Tab, true, false);
            g.on_key(KeyZ, true, false);
            assert_eq!(g.focus_index, 0);
            assert!(g.selected_ring_slot.is_none());
            g.on_key(Space, true, false);
            assert!(g.offers[0].sold);
            assert_eq!(g.sim.phase, Phase::Shop);
            g.on_key(Digit2, true, false);
            g.on_key(KeyE, true, false);
            assert!(matches!(g.plan.unwrap().trade, Some(Trade::Cash(_))));
            g.sim.player.materials = 0;
            g.sim.offers[1].price = 300;
            let before = snapshot(&g.sim);
            g.on_key(Enter, true, false);
            assert_eq!(snapshot(&g.sim), before);
            g.sim.debt.pct = 100;
            g.on_key(KeyQ, true, false);
            assert_eq!(g.plan.unwrap().trade, Some(Trade::Short));
            assert!(!g.plan.unwrap().ready);
            assert!(g.proposal.is_none());
            g.on_key(Enter, true, false);
            assert!(!g.offers[1].sold);
        });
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
                g.focus_index = 0;
                assert!(g.on_key(PhysicalKey::KeyB, true, false));
                assert!(g.plan.unwrap().replace);
                assert!(g.plan.unwrap().trade.is_none());
                assert_eq!(snapshot(&g.sim), original);
                assert!(g.on_key(PhysicalKey::Numpad2, true, false));
                assert_eq!(g.plan.unwrap().offer, Some(0));
                assert!(g.on_key(PhysicalKey::Digit3, true, false));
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
