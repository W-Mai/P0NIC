//! Shop: offers, buying, selling, reroll, locking, and wave advance.

use mirui::types::Fixed;

use super::{Phase, Sim, SimEvent, WAVE_COUNT};
use crate::data::{ItemId, WAVES, WeaponId};
use mirui::types::Fixed64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OfferKind {
    Weapon(WeaponId, u8),
    Item(ItemId, u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Offer {
    pub kind: OfferKind,
    pub price: i32,
    pub locked: bool,
    pub sold: bool,
}

impl Sim {
    pub(crate) fn gen_offers(&mut self) {
        let mut locked: [Option<Offer>; 4] = [None; 4];
        let mut n = 0;
        for o in &self.offers {
            if o.locked && !o.sold && n < 4 {
                locked[n] = Some(*o);
                n += 1;
            }
        }
        self.offers.clear();
        for (i, lo) in locked.iter().enumerate() {
            if i < n {
                self.offers.push((*lo).unwrap());
            } else {
                let (kind, price) = self.roll_offer();
                self.offers.push(Offer {
                    kind,
                    price,
                    locked: false,
                    sold: false,
                });
            }
        }
    }

    fn roll_offer(&mut self) -> (OfferKind, i32) {
        // Waves 1-3 keep the original pool so the opening balance is unchanged;
        // meme gear and retirements enter from wave 6.
        let early = self.wave < 6;
        if self.rng.chance(Fixed::from_ratio(9, 20)) {
            let id = if early {
                WeaponId::ALL[self.rng.below(24) as usize]
            } else {
                self.meta_pick_weapon()
            };
            let tier = self.roll_tier();
            let price = id.def().price[(tier.saturating_sub(1) as usize).min(3)];
            (OfferKind::Weapon(id, tier), price)
        } else {
            let id = if early {
                ItemId::ALL[self.rng.below(36) as usize]
            } else {
                self.meta_pick_item()
            };
            let tier = self.roll_tier();
            let price = id.def().price[(tier.saturating_sub(1) as usize).min(3)];
            (OfferKind::Item(id, tier), price)
        }
    }

    pub fn buy(&mut self, offer: usize) -> bool {
        if self.phase != Phase::Shop || offer >= self.offers.len() || self.offers[offer].sold {
            return false;
        }
        let price = self.offers[offer].price;
        if self.player.materials < price {
            return false;
        }
        match self.offers[offer].kind {
            OfferKind::Weapon(id, tier) => {
                if !self.grant_weapon(id, tier) {
                    return false;
                }
            }
            OfferKind::Item(id, tier) => self.grant_item(id, tier),
        }
        self.player.materials -= price;
        self.offers[offer].sold = true;
        self.emit(SimEvent::ShopBought { offer });
        true
    }

    pub fn sell_weapon(&mut self, slot: usize) -> bool {
        if self.phase != Phase::Shop || self.weapons.len() <= 1 || slot >= self.weapons.len() {
            return false;
        }
        let w = self.weapons[slot];
        let value = w.def.def().price[(w.tier.saturating_sub(1) as usize).min(3)] / 2;
        self.player.materials += value;
        self.weapons.swap_remove(slot);
        self.emit(SimEvent::ShopSold);
        true
    }

    pub fn sell_item(&mut self, index: usize) -> bool {
        if self.phase != Phase::Shop || index >= self.items.len() {
            return false;
        }
        let it = self.items[index];
        let value = it.def.def().price[(it.tier.saturating_sub(1) as usize).min(3)] / 2;
        self.player.materials += value;
        self.items.swap_remove(index);
        if it
            .def
            .def()
            .effects
            .contains(&crate::data::ItemEffect::Revive)
        {
            self.player.revives = self.player.revives.saturating_sub(1);
        }
        self.recompute_stats();
        self.emit(SimEvent::ShopSold);
        true
    }

    pub fn reroll_cost(&self) -> i32 {
        if self.has_effect(crate::data::ItemEffect::FreeReroll) && !self.free_reroll_used {
            return 0;
        }
        let base = 3 + self.wave as i32;
        base + self.reroll_count as i32 * base
    }

    pub fn reroll(&mut self) -> bool {
        if self.phase != Phase::Shop {
            return false;
        }
        let free = self.has_effect(crate::data::ItemEffect::FreeReroll) && !self.free_reroll_used;
        let cost = if free { 0 } else { self.reroll_cost() };
        if self.player.materials < cost {
            return false;
        }
        if free {
            self.free_reroll_used = true;
        }
        self.player.materials -= cost;
        self.reroll_count += 1;
        for i in 0..self.offers.len() {
            if self.offers[i].locked && !self.offers[i].sold {
                continue;
            }
            let (kind, price) = self.roll_offer();
            self.offers[i] = Offer {
                kind,
                price,
                locked: false,
                sold: false,
            };
        }
        self.emit(SimEvent::ShopRerolled);
        self.meme_on_reroll();
        true
    }

    pub fn toggle_lock(&mut self, offer: usize) -> bool {
        if self.phase != Phase::Shop || offer >= self.offers.len() || self.offers[offer].sold {
            return false;
        }
        self.offers[offer].locked = !self.offers[offer].locked;
        true
    }

    pub fn next_wave(&mut self) -> bool {
        if self.phase != Phase::Shop || self.wave >= WAVE_COUNT {
            return false;
        }
        self.wave += 1;
        self.wave_time = Fixed::ZERO;
        self.wave_len = WAVES[(self.wave - 1) as usize].duration;
        self.spawn_accum = Fixed::ZERO;
        self.spawn_frac = Fixed64::ZERO;
        self.boss_pending = WAVES[(self.wave - 1) as usize].boss.is_some();
        self.early_meme_done = false;
        self.undo_used = false;
        self.free_reroll_used = false;
        self.meme_on_wave_start();
        self.phase = Phase::Arena;
        self.emit(SimEvent::WaveStarted { wave: self.wave });
        true
    }
}
