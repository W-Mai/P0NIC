//! Shop: stratified offers (weapons, rule-breaker/core items, middlewares, active
//! artifacts), normal buy, Tech Debt Force Ship (`buy_with_debt`), Unsafe Cast
//! cross-merge, Refactor Bench (3-to-1 synthesis + debt repayment), reroll,
//! locking, and wave advance.

use mirui::types::{Fixed, Fixed64};

use super::synergy::RingEntry;
use super::{ItemInst, MAX_WEAPONS, Phase, Sim, SimEvent, WAVE_COUNT};
use crate::data::{
    ActiveArtifactId, EffectSpec, EnemyId, ItemId, ItemPool, MiddlewareId, STAT_COUNT,
    TransformTag, WAVES, WeaponId, item_transform_tag, weapon_transform_tag,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OfferKind {
    Weapon(WeaponId, u8),
    Item(ItemId, u8),
    Middleware(MiddlewareId, u8),
    ActiveArtifact(ActiveArtifactId),
}

/// What the player gets in place of an offer. The fragment count is
/// the input to crafting, even if the same pickup completes a blueprint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Recycling {
    pub source: OfferKind,
    pub materials: i32,
    pub fragments: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Offer {
    pub kind: OfferKind,
    pub price: i32,
    pub locked: bool,
    pub sold: bool,
}

/// Tech Debt cost to Force Ship an offer of rarity/tier `1..=4`.
pub const fn debt_cost_for_tier(tier: u8) -> u8 {
    match tier {
        0 | 1 => 12,
        2 => 18,
        3 => 25,
        _ => 35,
    }
}

/// Effective tier `1..=4` of any shop offer (used for Force Ship debt cost & rarity border).
pub fn offer_effective_tier(kind: OfferKind) -> u8 {
    match kind {
        OfferKind::Weapon(_, t) | OfferKind::Item(_, t) | OfferKind::Middleware(_, t) => {
            t.clamp(1, 4)
        }
        OfferKind::ActiveArtifact(_) => 3,
    }
}

/// Three-piece Transformation lineage contributed by any curated shop offer or
/// 3D pedestal (`None` for neutral stat items and plain catalog weapons).
pub fn offer_transform_tag(kind: OfferKind) -> Option<TransformTag> {
    match kind {
        OfferKind::Weapon(id, _) => weapon_transform_tag(id),
        OfferKind::Item(id, _) => item_transform_tag(id),
        OfferKind::Middleware(id, _) => Some(id.def().tag),
        OfferKind::ActiveArtifact(id) => Some(id.def().tag),
    }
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
                // Lock the stock, not a temporary route discount.
                let mut offer = (*lo).unwrap();
                offer.price = self.stock_price(offer.kind);
                self.offers.push(offer);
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

    fn apply_shop_discount(&self, price: i32) -> i32 {
        let disc = i32::from(self.route_fork.shop_discount_pct).clamp(0, 75);
        if disc > 0 {
            (price * (100 - disc) / 100).max(1)
        } else {
            price
        }
    }

    /// Progressive shop & pedestal price multiplier (in percent) so mid/late
    /// Tower floors keep purchasing decisions meaningful instead of infinite cash.
    pub(crate) fn price_inflation_pct(&self) -> i32 {
        if self.tower.active {
            let floor_pct = match self.tower.floor {
                0 | 1 => 100,
                2 => 125,
                3 => 155,
                4 => 185,
                _ => 215,
            };
            floor_pct + i32::from(self.tower.lap) * 30
        } else if self.wave <= 5 {
            100
        } else {
            100 + (self.wave.saturating_sub(5).min(15) as i32) * 3
        }
    }

    pub(crate) fn inflate_price(&self, base: i32) -> i32 {
        ((base * self.price_inflation_pct() + 50) / 100).max(1)
    }

    fn stock_price(&self, kind: OfferKind) -> i32 {
        let i = usize::from(offer_effective_tier(kind) - 1);
        let base = match kind {
            OfferKind::Weapon(id, _) => id.def().price[i],
            OfferKind::Item(id, _) => id.def().price[i],
            OfferKind::Middleware(id, _) => id.def().price[i],
            OfferKind::ActiveArtifact(id) => id.def().price,
        };
        self.apply_shop_discount(self.inflate_price(base))
    }

    fn roll_offer(&mut self) -> (OfferKind, i32) {
        let kind = self.roll_stock();
        self.feats.roll_stock(offer_effective_tier(kind));
        (kind, self.stock_price(kind))
    }

    fn roll_stock(&mut self) -> OfferKind {
        let mw_surge = self.daily_mutator() == Some(super::DailyMutator::MiddlewareSurge);
        if self.tower.active {
            let floor = self.tower.floor;
            let base_mw = if floor <= 1 { 14 } else { 15 };
            let mw_pct = if mw_surge {
                (base_mw * 2).min(50)
            } else {
                base_mw
            };
            let art_pct = if floor <= 1 { 5 } else { 6 };
            if self.rng.chance(Fixed::from_ratio(mw_pct, 100)) {
                let idx = self.rng.below(MiddlewareId::COUNT as u32) as usize;
                let id = MiddlewareId::ALL[idx];
                let tier = self.roll_tier().max(id.def().rarity.min(2));
                return OfferKind::Middleware(id, tier);
            }
            if self.rng.chance(Fixed::from_ratio(art_pct, 100)) {
                let idx = self.rng.below(ActiveArtifactId::COUNT as u32) as usize;
                let id = ActiveArtifactId::ALL[idx];
                return OfferKind::ActiveArtifact(id);
            }
            if self.rng.chance(Fixed::from_ratio(9, 20)) {
                let id = if floor <= 1 {
                    if self.rng.chance(Fixed::from_ratio(25, 100)) {
                        self.meta_pick_weapon()
                    } else {
                        WeaponId::ALL[self.rng.below(24) as usize]
                    }
                } else {
                    self.meta_pick_weapon()
                };
                let tier = self.roll_tier();
                OfferKind::Weapon(id, tier)
            } else {
                let rb_pct = if floor <= 1 { 20 } else { 42 };
                let id = if self.rng.chance(Fixed::from_ratio(rb_pct, 100)) {
                    self.meta_pick_item_pool(ItemPool::RuleBreaker)
                } else {
                    self.meta_pick_item_pool(ItemPool::CoreUtility)
                };
                let tier = self.roll_tier();
                OfferKind::Item(id, tier)
            }
        } else {
            let early = self.wave < 6;
            // Starting wave 2+, 14% chance for a 6-Slot Execution Ring Middleware plugin,
            // plus 5% chance for a chargeable Active Artifact from wave 3+.
            if self.wave >= 2 && self.rng.chance(Fixed::from_ratio(14, 100)) {
                let idx = self.rng.below(MiddlewareId::COUNT as u32) as usize;
                let id = MiddlewareId::ALL[idx];
                let tier = self.roll_tier().max(id.def().rarity.min(2));
                return OfferKind::Middleware(id, tier);
            }
            if self.wave >= 3 && self.rng.chance(Fixed::from_ratio(5, 100)) {
                let idx = self.rng.below(ActiveArtifactId::COUNT as u32) as usize;
                let id = ActiveArtifactId::ALL[idx];
                return OfferKind::ActiveArtifact(id);
            }
            if self.rng.chance(Fixed::from_ratio(9, 20)) {
                let id = if early {
                    WeaponId::ALL[self.rng.below(24) as usize]
                } else {
                    self.meta_pick_weapon()
                };
                let tier = self.roll_tier();
                OfferKind::Weapon(id, tier)
            } else {
                // Stratified pool: primary shop slots NEVER dilute with random Cat* micro-mods
                // or retired items! Early waves draw CoreUtility; wave 6+ draws 55% Core / 45% RuleBreaker.
                let id = if early {
                    self.meta_pick_item_pool(ItemPool::CoreUtility)
                } else if self.rng.chance(Fixed::from_ratio(45, 100)) {
                    self.meta_pick_item_pool(ItemPool::RuleBreaker)
                } else {
                    self.meta_pick_item_pool(ItemPool::CoreUtility)
                };
                let tier = self.roll_tier();
                OfferKind::Item(id, tier)
            }
        }
    }

    fn apply_offer_grant(&mut self, kind: OfferKind) -> bool {
        match kind {
            OfferKind::Weapon(id, tier) => self.grant_weapon(id, tier),
            OfferKind::Item(id, tier) => {
                self.grant_item(id, tier);
                true
            }
            OfferKind::Middleware(id, tier) => self.grant_middleware(id, tier),
            OfferKind::ActiveArtifact(id) => {
                self.equip_active_artifact(id);
                true
            }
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
        let kind = self.offers[offer].kind;
        if !self.apply_offer_grant(kind) {
            return false;
        }
        self.spend_materials(price);
        self.offer_bought(offer);
        true
    }

    fn offer_bought(&mut self, offer: usize) {
        self.offers[offer].sold = true;
        if self.offers.len() == 4 && self.offers.iter().all(|o| o.sold) {
            self.feats.scores.mark(super::RunStat::SoldOut);
        }
        self.emit(SimEvent::ShopBought { offer });
    }

    /// Force Ship (`挂账强行上线`): take an offer for 0 materials by accruing Tech Debt!
    pub fn buy_with_debt(&mut self, offer: usize) -> bool {
        if self.phase != Phase::Shop || offer >= self.offers.len() || self.offers[offer].sold {
            return false;
        }
        if self.debt.pct >= 100 {
            return false;
        }
        let kind = self.offers[offer].kind;
        if !self.apply_offer_grant(kind) {
            return false;
        }
        let tier = offer_effective_tier(kind);
        let debt_cost = debt_cost_for_tier(tier);
        let added = self.add_tech_debt(debt_cost, true);
        self.shop_fresh_debt = self.shop_fresh_debt.saturating_add(added).min(100);
        self.debt.borrowed_count = self.debt.borrowed_count.saturating_add(1);
        self.offer_bought(offer);
        true
    }

    /// Unsafe Cast (`强行类型转换`, +20% Tech Debt): fuse two different weapons
    /// of the SAME tier (`1..=3`) into a random tier+1 weapon (or middleware).
    pub fn unsafe_cast_weapons(&mut self, slot_a: usize, slot_b: usize) -> bool {
        if self.phase != Phase::Shop
            || self.debt.pct >= 100
            || slot_a == slot_b
            || slot_a >= MAX_WEAPONS
            || slot_b >= MAX_WEAPONS
        {
            return false;
        }
        self.normalize_ring_slots();
        let (RingEntry::Weapon(wa), RingEntry::Weapon(wb)) =
            (self.ring_entry(slot_a), self.ring_entry(slot_b))
        else {
            return false;
        };
        let a = self.weapons[wa];
        let b = self.weapons[wb];
        if a.tier != b.tier || a.tier >= 4 {
            return false;
        }
        let next_tier = a.tier + 1;
        // Archive consumed slots' telemetry before removing/granting so total run damage stays conserved.
        self.damage_ledger.archive_slot(slot_a);
        self.damage_ledger.archive_slot(slot_b);
        // Remove the higher index first so the lower index remains valid.
        let (hi, lo) = if wa > wb { (wa, wb) } else { (wb, wa) };
        self.weapons.swap_remove(hi);
        self.weapons.swap_remove(lo);
        let new_id = self.meta_pick_weapon();
        self.grant_weapon(new_id, next_tier);
        let added = self.add_tech_debt(20, true);
        self.shop_fresh_debt = self.shop_fresh_debt.saturating_add(added).min(100);
        self.debt.borrowed_count = self.debt.borrowed_count.saturating_add(1);
        self.compile_ring();
        self.emit(SimEvent::WeaponMerged {
            weapon: new_id,
            tier: next_tier,
        });
        true
    }

    /// Coin cost of a standard Code Refactor (-20% old Tech Debt).
    /// Scales with shop price inflation, rises +25% at 70%+ Red-Hot debt,
    /// and rises +50% for the 2nd refactor within the same shop visit.
    pub fn refactor_debt_cost(&self) -> i32 {
        let mut cost = self.inflate_price(30);
        if self.debt.pct >= 70 {
            cost = (cost * 125 + 50) / 100;
        }
        if self.shop_refactors_used >= 1 {
            cost = (cost * 150 + 50) / 100;
        }
        cost.max(1)
    }

    /// Tech Debt percentage added by the next overdraft reroll (`12 / 18 / 24 / 30`).
    pub fn overdraft_reroll_debt_cost(&self) -> u8 {
        match self.shop_overdraft_rerolls {
            0 => 12,
            1 => 18,
            2 => 24,
            _ => 30,
        }
    }

    /// Portion of Tech Debt accrued prior to this shop visit (eligible for refactoring).
    pub fn refactorable_debt(&self) -> u8 {
        self.debt.pct.saturating_sub(self.shop_fresh_debt)
    }

    /// Whether a standard Code Refactor is currently permitted (old debt > 0, max 2/shop).
    pub fn can_refactor_debt(&self) -> bool {
        !self.kpi_protocol.has(super::KpiProtocol::REFACTOR_FREEZE)
            && self.phase == Phase::Shop
            && self.refactorable_debt() > 0
            && self.shop_refactors_used < 2
    }

    /// Spend materials in the shop to refactor away up to `-20%` pre-existing Tech Debt.
    pub fn refactor_debt(&mut self) -> bool {
        if !self.can_refactor_debt() {
            return false;
        }
        let cost = self.refactor_debt_cost();
        if self.player.materials < cost {
            return false;
        }
        let cut = 20u8.min(self.refactorable_debt());
        if cut == 0 {
            return false;
        }
        self.spend_materials(cost);
        self.reduce_tech_debt(cut);
        self.shop_refactors_used = self.shop_refactors_used.saturating_add(1);
        self.emit(SimEvent::ShopSold);
        true
    }

    /// Destroy one owned item to pay down Tech Debt (`-8%` for T1/T2, `-15%` for T3/T4)
    /// and recover blue Slack Shield (`+10 / +18 / +30`).
    pub fn refactor_item_for_debt(&mut self, index: usize) -> bool {
        if self.phase != Phase::Shop || index >= self.items.len() {
            return false;
        }
        let it = self.remove_item(index);
        let (debt_cut, shield_gain) = match it.tier {
            0..=2 => (8u8, Fixed::from_int(10)),
            3 => (15u8, Fixed::from_int(18)),
            _ => (15u8, Fixed::from_int(30)),
        };
        self.reduce_tech_debt(debt_cut);
        self.recompute_stats();
        self.add_shield(shield_gain);
        self.emit(SimEvent::ShopSold);
        true
    }

    /// 3-to-1 Refactor Merge: sacrifice 3 T1/T2 items, permanently preserve 50%
    /// of their additive stats in `upgrade_bonus`, and synthesize 1 Tier-3
    /// `RuleBreaker` matching their dominant `TransformTag`!
    pub fn refactor_merge_three(&mut self) -> bool {
        if self.phase != Phase::Shop {
            return false;
        }
        // Collect indices of up to 3 T1/T2 items (prefer CatalogMicro first, then CoreUtility).
        let mut chosen = [usize::MAX; 3];
        let mut n = 0usize;
        for prefer_pool in [
            ItemPool::CatalogMicro,
            ItemPool::CoreUtility,
            ItemPool::RuleBreaker,
        ] {
            for (idx, it) in self.items.iter().enumerate() {
                if n >= 3 {
                    break;
                }
                if it.tier <= 2
                    && crate::data::item_pool(it.def) == prefer_pool
                    && !chosen[..n].contains(&idx)
                {
                    chosen[n] = idx;
                    n += 1;
                }
            }
        }
        if n < 3 {
            return false;
        }
        // Sort descending so `swap_remove` never invalidates earlier indices.
        chosen.sort_unstable_by(|a, b| b.cmp(a));
        let mut tag_votes = [0u8; TransformTag::COUNT];
        let mut stat_sums = [0i32; STAT_COUNT];
        for idx in chosen {
            let it = self.remove_item(idx);
            if let Some(tag) = item_transform_tag(it.def) {
                let ti = tag as usize;
                tag_votes[ti] = tag_votes[ti].saturating_add(1);
            }
            let tidx = (it.tier.saturating_sub(1) as usize).min(3);
            for eff in it.def.def().effects {
                if let EffectSpec::StatAdd(s, mods) = eff {
                    stat_sums[*s as usize] += mods[tidx];
                }
            }
        }
        // Preserve 50% of positive additive stat totals permanently.
        for i in 0..STAT_COUNT {
            if stat_sums[i] > 0 {
                self.upgrade_bonus[i] += (stat_sums[i] + 1) / 2;
            }
        }
        let dominant = self.resolve_refactor_tag(tag_votes);
        let reward = self.meta_pick_rule_breaker_for_tag(dominant);
        self.grant_crate(reward, 3);
        true
    }

    fn resolve_refactor_tag(&self, tag_votes: [u8; TransformTag::COUNT]) -> TransformTag {
        if let Some(tag) = TransformTag::ALL
            .into_iter()
            .filter(|t| tag_votes[*t as usize] > 0)
            .max_by_key(|t| tag_votes[*t as usize])
        {
            return tag;
        }
        // When merging 3 neutral filler items, steer toward the player's closest
        // unfinished transformation chase (or fall back to AiCode).
        TransformTag::ALL
            .into_iter()
            .filter(|t| (self.transformations & t.bit()) == 0 && self.tag_counts[*t as usize] > 0)
            .max_by_key(|t| self.tag_counts[*t as usize])
            .unwrap_or(TransformTag::AiCode)
    }

    /// Number of T1/T2 items currently eligible for a 3-to-1 Refactor Merge.
    pub fn refactor_merge_ready(&self) -> bool {
        self.items.iter().filter(|it| it.tier <= 2).count() >= 3
    }

    /// Deterministic preview of the 3-to-1 Refactor Merge: returns
    /// `(eligible_t1_t2_count, dominant_output_tag)` matching the exact pool
    /// priority (`CatalogMicro -> CoreUtility -> RuleBreaker`) used by
    /// [`Self::refactor_merge_three`]. Zero heap allocation.
    pub fn refactor_merge_preview(&self) -> (usize, Option<TransformTag>) {
        let total_eligible = self.items.iter().filter(|it| it.tier <= 2).count();
        let mut chosen = [usize::MAX; 3];
        let mut n = 0usize;
        for prefer_pool in [
            ItemPool::CatalogMicro,
            ItemPool::CoreUtility,
            ItemPool::RuleBreaker,
        ] {
            for (idx, it) in self.items.iter().enumerate() {
                if n >= 3 {
                    break;
                }
                if it.tier <= 2
                    && crate::data::item_pool(it.def) == prefer_pool
                    && !chosen[..n].contains(&idx)
                {
                    chosen[n] = idx;
                    n += 1;
                }
            }
        }
        if n < 3 {
            return (total_eligible, None);
        }
        let mut tag_votes = [0u8; TransformTag::COUNT];
        for idx in chosen {
            if let Some(tag) = item_transform_tag(self.items[idx].def) {
                let ti = tag as usize;
                tag_votes[ti] = tag_votes[ti].saturating_add(1);
            }
        }
        let dominant = self.resolve_refactor_tag(tag_votes);
        (total_eligible, Some(dominant))
    }

    /// Exact coin refund (`price / 2`) for selling clockwise ring slot `ring_slot`.
    pub fn ring_slot_sell_value(&self, ring_slot: usize) -> i32 {
        match self.ring_entry(ring_slot) {
            RingEntry::Weapon(wi) => {
                let w = self.weapons[wi];
                w.def.def().price[(w.tier.saturating_sub(1) as usize).min(3)] / 2
            }
            RingEntry::Middleware(m) => {
                m.id.def().price[(m.tier.saturating_sub(1) as usize).min(3)] / 2
            }
            RingEntry::Empty => 0,
        }
    }

    /// Exact coin refund (`price / 2`) for selling owned item `index`.
    pub fn item_sell_value(&self, index: usize) -> i32 {
        self.items
            .get(index)
            .map(|it| it.def.def().price[(it.tier.saturating_sub(1) as usize).min(3)] / 2)
            .unwrap_or(0)
    }

    /// Exact `(debt_cut_pct, shield_gain)` granted by melting owned item `index`.
    pub fn item_melt_preview(&self, index: usize) -> (u8, i32) {
        match self.items.get(index).map(|it| it.tier).unwrap_or(0) {
            0 => (0, 0),
            1..=2 => (8, 10),
            3 => (15, 18),
            _ => (15, 30),
        }
    }

    /// A same-tier merge makes its own space, even on a full ring.
    pub(crate) fn needs_trade_in(&self, kind: OfferKind) -> bool {
        matches!(kind, OfferKind::Weapon(..) | OfferKind::Middleware(..))
            && self.ring_used() >= MAX_WEAPONS
            && self.offer_auto_merge_tier(kind).is_none()
    }

    /// If acquiring `kind` will deterministically auto-merge with an owned
    /// same-id, same-tier Weapon or Middleware, returns the resulting merged tier (`2..=4`).
    pub fn offer_auto_merge_tier(&self, kind: OfferKind) -> Option<u8> {
        match kind {
            OfferKind::Weapon(id, mut tier) => {
                if tier >= 4 {
                    return None;
                }
                let mut merged = false;
                while tier < 4 && self.weapons.iter().any(|w| w.def == id && w.tier == tier) {
                    tier += 1;
                    merged = true;
                }
                merged.then_some(tier)
            }
            OfferKind::Middleware(id, mut tier) => {
                if tier >= 4 {
                    return None;
                }
                let mut merged = false;
                while tier < 4
                    && self
                        .middlewares
                        .iter()
                        .flatten()
                        .any(|m| m.id == id && m.tier == tier)
                {
                    tier += 1;
                    merged = true;
                }
                merged.then_some(tier)
            }
            OfferKind::Item(_, _) | OfferKind::ActiveArtifact(_) => None,
        }
    }

    /// Deterministic partner `(slot, weapon_id, tier)` that `unsafe_cast_weapons`
    /// will fuse with the weapon sitting at `ring_slot`.
    pub fn unsafe_cast_partner(&self, ring_slot: usize) -> Option<(usize, WeaponId, u8)> {
        if ring_slot >= MAX_WEAPONS {
            return None;
        }
        let RingEntry::Weapon(wi) = self.ring_entry(ring_slot) else {
            return None;
        };
        let tier = self.weapons[wi].tier;
        if tier == 0 || tier >= 4 {
            return None;
        }
        for i in 0..MAX_WEAPONS {
            if i != ring_slot
                && let RingEntry::Weapon(wj) = self.ring_entry(i)
                && self.weapons[wj].tier == tier
            {
                return Some((i, self.weapons[wj].def, tier));
            }
        }
        None
    }

    /// The first box gets the shop discount. Subsequent draws add a fixed
    /// premium so selling or recycling the result cannot finance a loop.
    pub fn clearance_box_cost(&self) -> i32 {
        let (base, step) = if self.tower.active {
            let f = i32::from(self.tower.floor.saturating_sub(1));
            let lap = i32::from(self.tower.lap);
            (15 + f * 10 + lap * 15, 15 + f * 8 + lap * 10)
        } else {
            (15, 15)
        };
        self.apply_shop_discount(base) + step * i32::from(self.clearance_draws)
    }

    /// Buy a Clearance Blind Box: grants a random T1/T2 `CatalogMicro`
    /// item for fishing 3-piece Transformation tags, Codex discovery, or Refactor fuel!
    pub fn buy_clearance_box(&mut self) -> Option<ItemId> {
        self.roll_clearance_box().map(|(rolled, _)| rolled.def)
    }

    /// Preserve the rolled identity for callers, and distinguish a kept
    /// item from a paid box that immediately turned into materials.
    pub(crate) fn roll_clearance_box(&mut self) -> Option<(ItemInst, bool)> {
        if self.phase != Phase::Shop {
            return None;
        }
        let cost = self.clearance_box_cost();
        if self.player.materials < cost {
            return None;
        }
        self.spend_materials(cost);
        self.clearance_draws = self.clearance_draws.saturating_add(1);
        let id = self.meta_pick_item_pool(ItemPool::CatalogMicro);
        let tier = if self.rng.chance(Fixed::from_ratio(1, 3)) {
            2
        } else {
            1
        };
        let kept = self.grant_crate(id, tier);
        self.feats.scores.add(super::RunStat::Purchases, 1);
        Some((ItemInst { def: id, tier }, kept))
    }

    pub fn sell_weapon(&mut self, slot: usize) -> bool {
        if self.phase != Phase::Shop || self.weapons.len() <= 1 || slot >= self.weapons.len() {
            return false;
        }
        let w = self.weapons[slot];
        let value = w.def.def().price[(w.tier.saturating_sub(1) as usize).min(3)] / 2;
        self.damage_ledger.archive_slot(usize::from(w.ring_slot));
        self.gain_materials(value);
        self.feats.changed_weapon = true;
        self.weapons.swap_remove(slot);
        self.compile_ring();
        self.emit(SimEvent::ShopSold);
        true
    }

    /// Sell whatever occupies clockwise ring slot `0..MAX_WEAPONS` (weapon or middleware).
    pub fn sell_ring_slot(&mut self, ring_slot: usize) -> bool {
        if self.phase != Phase::Shop || ring_slot >= MAX_WEAPONS {
            return false;
        }
        self.normalize_ring_slots();
        match self.ring_entry(ring_slot) {
            RingEntry::Weapon(wi) => self.sell_weapon(wi),
            RingEntry::Middleware(_) => self.sell_middleware(ring_slot),
            RingEntry::Empty => false,
        }
    }

    pub fn sell_item(&mut self, index: usize) -> bool {
        if self.phase != Phase::Shop || index >= self.items.len() {
            return false;
        }
        let it = self.items[index];
        let value = it.def.def().price[(it.tier.saturating_sub(1) as usize).min(3)] / 2;
        self.gain_materials(value);
        self.remove_item(index);
        self.recompute_stats();
        self.emit(SimEvent::ShopSold);
        true
    }

    pub fn reroll_cost(&self) -> i32 {
        if self.has_effect(crate::data::ItemEffect::FreeReroll) && !self.free_reroll_used {
            return 0;
        }
        if self.tower.active {
            let base = 6 + i32::from(self.tower.floor) * 5 + i32::from(self.tower.lap) * 10;
            let extra = self.reroll_count.saturating_sub(2) as i32 * (base / 2);
            base + self.reroll_count as i32 * base + extra
        } else {
            let base = 3 + self.wave as i32;
            base + self.reroll_count as i32 * base
        }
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
        self.spend_materials(cost);
        self.do_reroll();
        true
    }

    /// Overdraft Reroll (`12 / 18 / 24 / 30%` escalating Tech Debt): force-reroll shop offers even at 0 materials!
    pub fn overdraft_reroll(&mut self) -> bool {
        if self.phase != Phase::Shop || self.debt.pct >= 100 {
            return false;
        }
        let debt_cost = self.overdraft_reroll_debt_cost();
        let added = self.add_tech_debt(debt_cost, true);
        self.shop_overdraft_rerolls = self.shop_overdraft_rerolls.saturating_add(1);
        self.shop_fresh_debt = self.shop_fresh_debt.saturating_add(added).min(100);
        self.do_reroll();
        true
    }

    fn do_reroll(&mut self) {
        self.reroll_count += 1;
        self.feats
            .scores
            .high(super::RunStat::Rerolls, self.reroll_count);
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
    }

    pub fn toggle_lock(&mut self, offer: usize) -> bool {
        if self.phase != Phase::Shop || offer >= self.offers.len() || self.offers[offer].sold {
            return false;
        }
        self.offers[offer].locked = !self.offers[offer].locked;
        true
    }

    pub fn next_wave(&mut self) -> bool {
        if self.phase != Phase::Shop {
            return false;
        }
        if self.tower.active {
            self.phase = Phase::Arena;
            return true;
        }
        let cap = if self.mode == super::RunMode::BossRush {
            super::tower::BOSS_RUSH_WAVES
        } else {
            WAVE_COUNT
        };
        if self.wave >= cap {
            return false;
        }
        self.begin_encounter();
        self.wave += 1;
        self.clearance_draws = 0;
        self.wave_time = Fixed::ZERO;
        if self.mode == super::RunMode::BossRush {
            self.wave_len = Fixed::from_int(75);
            self.spawn_accum = Fixed::ZERO;
            self.spawn_frac = Fixed64::ZERO;
            self.boss_pending = true;
            self.early_meme_done = false;
            self.undo_used = false;
            self.free_reroll_used = false;
            self.meme_on_wave_start();
            self.dress_classic_office_campus(true);
            self.tainted_wave_or_room_hook();
            self.next_spawn = None;
            self.phase = Phase::Arena;
            self.emit(SimEvent::WaveStarted { wave: self.wave });
            return true;
        }
        self.wave_len = WAVES[(self.wave - 1) as usize].duration;
        self.spawn_accum = Fixed::ZERO;
        self.spawn_frac = Fixed64::ZERO;
        self.boss_pending = WAVES[(self.wave - 1) as usize].boss.is_some();
        self.early_meme_done = false;
        self.undo_used = false;
        self.free_reroll_used = false;
        self.meme_on_wave_start();
        self.apply_active_route_fork_start();
        self.tainted_wave_or_room_hook();
        // Teach each pattern alone before the mixed pool. It still spends
        // the regular budget and survives a save during the opening beat.
        self.next_spawn = match self.wave {
            6 => Some(EnemyId::CrossClock),
            8 => Some(EnemyId::SkewClock),
            _ => None,
        };
        self.phase = Phase::Arena;
        self.emit(SimEvent::WaveStarted { wave: self.wave });
        true
    }
}
