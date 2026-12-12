//! Two-tab zero-jump Shop overlay (`Market` | `Loadout`):
//! - Shared Top Bar: segmented tab switcher (`商店货架` / `构型编排`) with live
//!   6-Ring count & unlinked-middleware alert, hoverable Tech Debt pill, Purse.
//! - Fixed-height (`430px`) Tab Body (pixel-identical on both tabs -> zero jump!):
//!   - Tab 0 (`商店货架`): 4 large Offer cards (`246px`), 5-Set & 6-Ring quick status
//!     ribbon, 3 large self-explanatory Workbench cards (`66px`), Route Forks (`54px`).
//!   - Tab 1 (`构型编排`): Studio-sized 6-Ring Execution Circuit (`196px`, `104px`
//!     hardware cards) + spacious 2x6 Owned Items Grid (`224px`, 12 large tiles/page).
//! - Shared Fixed-height (`76px`) Unified Tactical Inspector & Action Dock with
//!   instant mouse hover + inspector-zone latch + keyboard/gamepad focus sync.
//! - Shared Footer: Reroll (Tab 0) / `< Market` (Tab 1) + contextual hotkey hint +
//!   Next Wave / Resume Floor.

use std::cell::RefCell;

use mirui::core::i18n::Phrase;
use mirui::core::model::ModelHandle;
use mirui::input::event::PointerCursor;
use mirui::prelude::*;
use mirui::ui::widgets::{ParagraphStyle, Text, TextAlign, TextOverflow, TextVerticalAlign};
use mirui::ui::{ComputedRect, IgnoreHitTest, InteractionFeedback};

use crate::data::{MiddlewareScope, TransformTag, item_transform_tag};
use crate::i18n::{self, Lang};
use crate::input::InputMode;
use crate::model::{Game, GameHandle, OfferView, RingSlotKind, Screen};
use crate::sim::shop::{debt_cost_for_tier, offer_effective_tier, offer_transform_tag};
use crate::sim::{OfferKind, Phase, RouteForkKind};
use crate::theme;
use crate::ui::circuit::{
    RING_FOCUS_BASE, execution_ring_deck, execution_ring_strip, occupied_ring_count,
    ring_slot_can_sell, ring_slot_can_unsafe_cast, ring_slot_core_stats, ring_slot_header,
    ring_slot_is_middleware, ring_slot_occupied, ring_slot_scope_phrase, ring_slot_sell_label,
    ring_slot_signal_flow, ring_slot_tag_phrase, ring_slot_tech_icon, ring_slot_unsafe_cast_label,
    shop_combo_pill, unlinked_middleware_count,
};
use crate::ui::live::{Glint, Pulse};
use crate::ui::surface::{Skin, Surface};
use crate::ui::widgets::{
    CAPTION, CAPTION_START, CARD_NAME, CARD_NOTE, DIM, FIGURE, LABEL, PROMPT_CONFIRM,
    PROMPT_REROLL, PromptKind, SECTION_LABEL, STAT_LABEL, STAT_VALUE, TechIcon, card_width,
    digit_cap, gap, grid_height, is_compact, item_mod, line_box, offer_grant, offer_grant_stat,
    offer_grant_value, offer_note, offer_phrase, offer_tier, pad, pick, prompt_cap,
    prompt_cap_on_primary, tier_pips, weapon_damage, weapon_range,
};
use crate::view::menu::{CardEntry, CardSlot, SlotEntryData, card_model_compact, card_model_wide};
use crate::view::models::EntryKind;

/// Owned items per page on desktop (`2 rows × 6 columns = 12` large tiles) and compact (`4`).
pub const ITEMS_GRID_COLS: usize = 6;
pub const ITEMS_PER_PAGE_WIDE: usize = 12;
pub const ITEMS_PER_PAGE_COMPACT: usize = 4;

/// Focus index constants shared with `model.rs` for full keyboard/gamepad shop control.
/// - `0..=3`: Offer cards (Tab 0)
/// - `4`: Reroll (Tab 0) / `< Back to Market` (Tab 1)
/// - `5`: Next Wave / Resume Floor (both tabs)
/// - `10..=15`: 6-Ring Execution Circuit slots (Tab 1)
/// - `20..=31`: Owned Items 2×6 grid tiles (Tab 1)
/// - `34..=36`: Workbench services (Tab 0)
/// - `37`: Tech Debt status badge (hover-only helper, both tabs)
/// - `40..=42`: Classic Route Fork cards (Tab 0)
pub const SHOP_FOCUS_ITEM_BASE: u8 = 20;
pub const SHOP_FOCUS_BOX: u8 = 34;
pub const SHOP_FOCUS_DEBT: u8 = 35;
pub const SHOP_FOCUS_MERGE: u8 = 36;
pub const SHOP_FOCUS_DEBT_INFO: u8 = 37;
pub const SHOP_FOCUS_FORK_BASE: u8 = 40;

/// Panel width on a desktop viewport, padding included.
const PANEL_W_WIDE: i32 = 1080;
/// Leave room for both the full debt percentage and the lock state beside it.
const COMPACT_COLS: i32 = 2;
const WIDE_COLS: i32 = 4;
const CARD_H_COMPACT: i32 = 52;
const CARD_H_WIDE: i32 = 246;
const GRANT_ROWS: usize = 3;
const ACTION_H_COMPACT: i32 = 24;
const ACTION_H_WIDE: i32 = 28;
const CHIP_H_COMPACT: i32 = 20;
const TAB_STAGE_H_WIDE: i32 = 514;
const SET_RIBBON_H_WIDE: i32 = 28;
const WORKBENCH_H_WIDE: i32 = 66;
const FORK_H_WIDE: i32 = 54;
const ITEMS_DECK_H_WIDE: i32 = 226;
const ITEM_TILE_H_WIDE: i32 = 76;
const INSPECTOR_H_WIDE: i32 = 76;
const SECTION_RAIL_W_WIDE: i32 = 96;
const REROLL_W_COMPACT: i32 = 108;
const NEXT_W_COMPACT: i32 = 142;
const FOOT_W_WIDE: i32 = 220;
const FOOT_H_COMPACT: i32 = 24;
const CAP_SLOT_W: i32 = 46;
const SLOT_WIDE: i32 = 64;
const SLOT_COMPACT: i32 = 24;
const SLOT_LEFT_WIDE: i32 = 6;
const SLOT_LEFT_COMPACT: i32 = 3;
const TEXT_LEFT_WIDE: i32 = SLOT_LEFT_WIDE + SLOT_WIDE + 6;
const TEXT_LEFT_COMPACT: i32 = SLOT_LEFT_COMPACT + SLOT_COMPACT + 3;

const OFFER_ACTION: StylePreset<Text> = style! {
    font_size: FontSize::pixels(theme::TEXT_CAPTION),
    text_color: ColorToken::OnSurface,
    paragraph: ParagraphStyle::label().with_overflow(TextOverflow::Ellipsis),
};

/// Spacious 3-line centered offer description inside desktop `246px` offer cards.
const OFFER_NOTE_3LINE: StylePreset<Text> = style! {
    font_size: FontSize::pixels(theme::TEXT_CAPTION),
    text_color: ColorToken::OnSurfaceVariant,
    paragraph: ParagraphStyle::new()
        .with_align(TextAlign::Center)
        .with_vertical_align(TextVerticalAlign::Center)
        .with_max_lines(3)
        .with_overflow(TextOverflow::Ellipsis),
};

const STAGGER_MS: u64 = 40;
const DEAL_MS: u32 = 300;
const DEAL_RISE: i32 = 4;
const PULSE_MS: u32 = 2400;
const GLINT_MS: u32 = 2600;

/// Tag component marking an interactive Shop element that previews immediately
/// in the Unified Fixed Inspector Dock on mouse hover.
#[component]
pub struct ShopHoverTarget {
    pub focus: u8,
}

/// Tag component marking the Unified Fixed Inspector Dock on tab `tab` so
/// gliding the cursor into the active tab's Dock keeps the hovered target latched.
#[component]
pub struct ShopInspectorZone {
    pub tab: u8,
}

thread_local! {
    /// Active Shop panel tab shared by desktop and compact viewports:
    /// `0` = Market (`商店货架`), `1` = Loadout (`构型编排`).
    static SHOP_TAB: Signal<u8> = Signal::new(0);
    /// Current live mouse-hovered Shop target focus ID (or `None` when idle/keyboard-driven).
    static SHOP_HOVER: Signal<Option<u8>> = Signal::new(None);
    /// Last pointer position observed while Shop is active, so a stationary cursor
    /// never fights keyboard arrows or gamepad D-pad navigation.
    static LAST_SHOP_CURSOR: RefCell<[Fixed; 2]> = const { RefCell::new([Fixed::ZERO; 2]) };
}

fn shop_tab_signal() -> Signal<u8> {
    SHOP_TAB.with(|s| s.clone())
}

/// Current active Shop tab (`0` = Market, `1` = Loadout).
pub fn shop_tab() -> u8 {
    SHOP_TAB.with(|s| s.get())
}

/// Set active Shop tab (`0` = Market, `1` = Loadout).
pub fn set_shop_tab(tab: u8) {
    let clamped = tab.min(1);
    SHOP_TAB.with(|s| {
        if s.get() != clamped {
            s.set(clamped);
        }
    });
}

/// Toggle between Shop tab `0` (Market) and `1` (Loadout).
pub fn toggle_shop_tab() {
    SHOP_TAB.with(|s| s.set(if s.get() == 0 { 1 } else { 0 }));
}

/// Alias preserved for callers toggling compact/desktop Shop tab.
pub fn toggle_shop_compact_tab() {
    toggle_shop_tab();
}

/// Signal exposing the currently hovered Shop target focus ID.
pub fn shop_hover() -> Signal<Option<u8>> {
    SHOP_HOVER.with(|s| s.clone())
}

/// Set the hovered Shop target directly (returns `true` if the value changed).
pub fn set_shop_hover(target: Option<u8>) -> bool {
    SHOP_HOVER.with(|s| {
        if s.get() != target {
            s.set(target);
            true
        } else {
            false
        }
    })
}

/// Clear any active Shop hover latch (called on keyboard/gamepad navigation or leaving Shop).
pub fn clear_shop_hover() {
    let _ = set_shop_hover(None);
}

fn is_hover_target_valid(game: &GameHandle, focus: u8) -> bool {
    let tab = shop_tab();
    match focus {
        0..=3 => tab == 0,
        SHOP_FOCUS_BOX | SHOP_FOCUS_DEBT | SHOP_FOCUS_MERGE => tab == 0,
        40..=42 => {
            let hud = game.hud();
            tab == 0 && !hud.tower_active && hud.wave >= 2 && hud.wave < crate::data::WAVE_COUNT
        }
        10..=15 => tab == 1,
        20..=31 => {
            tab == 1
                && visible_item_index(
                    game,
                    usize::from(focus - SHOP_FOCUS_ITEM_BASE),
                    ITEMS_PER_PAGE_WIDE,
                )
                .is_some()
        }
        SHOP_FOCUS_DEBT_INFO => true,
        _ => false,
    }
}

/// Syncs mouse hover over active-tab Shop elements into `SHOP_HOVER` only when
/// the pointer moves. Gliding into `ShopInspectorZone` keeps the hovered target
/// latched so 1-click actions work directly from hover.
#[system(order = Normal)]
pub fn sync_shop_hover(
    game: model!(Game),
    cursor: res!(PointerCursor),
    targets: query!(ShopHoverTarget, ComputedRect),
    zones: query!(ShopInspectorZone, ComputedRect),
) {
    let live = game.screen() == Screen::Arena
        && game.hud().phase == Phase::Shop
        && !game.paused()
        && !crate::ui::settings::settings_ui().get().open
        && !crate::ui::codex::meta_ui().get().open;
    if !live {
        if set_shop_hover(None) {
            game.bump_ui_revision();
        }
        return;
    }
    if !cursor.present {
        return;
    }
    let pos = [cursor.x, cursor.y];
    let moved = LAST_SHOP_CURSOR.with(|last| {
        let mut prev = last.borrow_mut();
        let diff = (pos[0] - prev[0]).abs() + (pos[1] - prev[1]).abs();
        if diff > Fixed::from_ratio(1, 2) {
            *prev = pos;
            true
        } else {
            false
        }
    });
    if !moved {
        return;
    }
    let inside = |rect: &ComputedRect| -> bool {
        let r = rect.0;
        r.w > Fixed::ZERO
            && r.h > Fixed::ZERO
            && pos[0] >= r.x
            && pos[0] <= r.x + r.w
            && pos[1] >= r.y
            && pos[1] <= r.y + r.h
    };
    for (target, rect) in targets {
        if is_hover_target_valid(game, target.focus) && inside(rect) {
            if set_shop_hover(Some(target.focus)) {
                game.bump_ui_revision();
            }
            return;
        }
    }
    for (zone, rect) in zones {
        if zone.tab == shop_tab() && inside(rect) {
            return;
        }
    }
    if set_shop_hover(None) {
        game.bump_ui_revision();
    }
}

/// Active Shop target currently shown in the Unified Fixed Tactical Inspector Dock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum InspectTarget {
    Offer(usize),
    Ring(usize),
    Item(usize),
    Workbench(u8),
    Fork(usize),
    DebtGuide,
    Idle,
}

fn target_from_focus(game: &GameHandle, focus: u8) -> Option<InspectTarget> {
    let tab = shop_tab();
    match focus {
        0..=3 if tab == 0 => Some(InspectTarget::Offer(usize::from(focus))),
        10..=15 if tab == 1 => Some(InspectTarget::Ring(usize::from(focus - RING_FOCUS_BASE))),
        20..=31 if tab == 1 => visible_item_index(
            game,
            usize::from(focus - SHOP_FOCUS_ITEM_BASE),
            ITEMS_PER_PAGE_WIDE,
        )
        .map(InspectTarget::Item),
        SHOP_FOCUS_BOX | SHOP_FOCUS_DEBT | SHOP_FOCUS_MERGE if tab == 0 => {
            Some(InspectTarget::Workbench(focus))
        }
        SHOP_FOCUS_DEBT_INFO => Some(InspectTarget::DebtGuide),
        40..=42 if tab == 0 => {
            let hud = game.hud();
            (!hud.tower_active && hud.wave >= 2 && hud.wave < crate::data::WAVE_COUNT)
                .then(|| InspectTarget::Fork(usize::from(focus - SHOP_FOCUS_FORK_BASE)))
        }
        _ => None,
    }
}

fn active_inspect_target(game: &GameHandle) -> InspectTarget {
    if let Some(h) = shop_hover().get()
        && let Some(t) = target_from_focus(game, h)
    {
        return t;
    }
    if game.input_mode() != InputMode::Touch
        && let Some(t) = target_from_focus(game, game.focus_index())
    {
        return t;
    }
    if shop_tab() == 1 {
        if let Some(sel) = game.selected_ring_slot() {
            return InspectTarget::Ring(usize::from(sel));
        }
        if let Some(idx) = game.selected_item_index()
            && usize::from(idx) < item_count(game)
        {
            return InspectTarget::Item(usize::from(idx));
        }
    }
    InspectTarget::Idle
}

fn inspected_ring_index(game: &GameHandle) -> Option<usize> {
    match active_inspect_target(game) {
        InspectTarget::Ring(s) => Some(s),
        _ => None,
    }
}

fn inspected_item_index(game: &GameHandle) -> Option<usize> {
    match active_inspect_target(game) {
        InspectTarget::Item(i) => Some(i),
        _ => None,
    }
}

fn inspected_offer_index(game: &GameHandle) -> Option<usize> {
    match active_inspect_target(game) {
        InspectTarget::Offer(i) => Some(i),
        _ => None,
    }
}

fn inspected_workbench(game: &GameHandle) -> Option<u8> {
    match active_inspect_target(game) {
        InspectTarget::Workbench(w) => Some(w),
        _ => None,
    }
}

fn inspected_fork_index(game: &GameHandle) -> Option<usize> {
    match active_inspect_target(game) {
        InspectTarget::Fork(i) => Some(i),
        _ => None,
    }
}

fn inspected_ring_tech_icon(game: &Game, _slot: usize) -> Option<usize> {
    let slot = if let Some(h) = shop_hover().get()
        && (RING_FOCUS_BASE..RING_FOCUS_BASE + 6).contains(&h)
    {
        usize::from(h - RING_FOCUS_BASE)
    } else if game.input_mode != InputMode::Touch
        && (RING_FOCUS_BASE..RING_FOCUS_BASE + 6).contains(&game.focus_index)
    {
        usize::from(game.focus_index - RING_FOCUS_BASE)
    } else {
        usize::from(game.selected_ring_slot?)
    };
    ring_slot_tech_icon(game, slot)
}

fn inspector_accent(game: &GameHandle) -> ColorToken {
    match active_inspect_target(game) {
        InspectTarget::Ring(s) => match game.ring_slots().get(s).map(|v| v.kind) {
            Some(RingSlotKind::Weapon(_)) => theme::tier(game.ring_slots()[s].tier),
            Some(RingSlotKind::Middleware(_)) => theme::TIER[2],
            _ => theme::EDGE,
        },
        InspectTarget::Item(i) => theme::tier(item_tier_at(game, i)),
        InspectTarget::Workbench(SHOP_FOCUS_DEBT) => ColorToken::Secondary,
        InspectTarget::Workbench(_) => theme::COIN,
        InspectTarget::Offer(i) => {
            let o = game.offers()[i];
            if o.sold {
                theme::EDGE
            } else {
                theme::tier(offer_tier(o))
            }
        }
        InspectTarget::Fork(i) => fork_meta(game.route_forks()[i]).2,
        InspectTarget::DebtGuide => debt_tier_caption(game.hud().debt_pct).1,
        InspectTarget::Idle => theme::EDGE,
    }
}

fn shop_footer_hint(game: &GameHandle) -> Phrase {
    let pad = game.input_mode() == InputMode::Gamepad;
    match active_inspect_target(game) {
        InspectTarget::Ring(_) => {
            if pad {
                i18n::SHOP_HINT_RING_PAD
            } else {
                i18n::SHOP_HINT_RING_KB
            }
        }
        InspectTarget::Item(_) => {
            if pad {
                i18n::SHOP_HINT_ITEM_PAD
            } else {
                i18n::SHOP_HINT_ITEM_KB
            }
        }
        InspectTarget::Workbench(_) => {
            if pad {
                i18n::SHOP_HINT_WB_PAD
            } else {
                i18n::SHOP_HINT_WB_KB
            }
        }
        _ => {
            if shop_tab() == 1 {
                if pad {
                    i18n::SHOP_HINT_RING_PAD
                } else {
                    i18n::SHOP_HINT_RING_KB
                }
            } else if pad {
                i18n::SHOP_HINT_OFFER_PAD
            } else {
                i18n::SHOP_HINT_OFFER_KB
            }
        }
    }
}

fn has_any_set_progress(game: &GameHandle) -> bool {
    let hud = game.hud();
    hud.transformations != 0 || hud.tag_counts.iter().any(|&c| c > 0)
}

fn card_padding(width: Fixed) -> Padding {
    let inset = pick(width, theme::GAP_XS, 10);
    Padding {
        top: Dimension::px(inset),
        right: Dimension::px(inset),
        bottom: Dimension::px(inset),
        left: Dimension::px(pick(width, TEXT_LEFT_COMPACT, TEXT_LEFT_WIDE)),
    }
}

fn shop_live(game: &Game) -> bool {
    game.screen == Screen::Arena && game.hud.phase == Phase::Shop && shop_tab() == 0
}

fn offer_tech_icon(game: &Game, slot: usize) -> Option<usize> {
    let offer = *game.offers.get(slot)?;
    if offer.sold {
        return None;
    }
    match offer.kind {
        OfferKind::Middleware(id, _) => Some(crate::materials::middleware_icon_index(id)),
        OfferKind::ActiveArtifact(id) => Some(crate::materials::active_icon_index(id)),
        _ => None,
    }
}

fn offer_has_tech_icon(offer: OfferView) -> bool {
    !offer.sold
        && matches!(
            offer.kind,
            OfferKind::Middleware(_, _) | OfferKind::ActiveArtifact(_)
        )
}

fn offer_slot(game: &Game, slot: u8) -> Option<SlotEntryData> {
    let offer = *game.offers.get(usize::from(slot))?;
    let kind = match offer.kind {
        OfferKind::Weapon(weapon, _) => EntryKind::Weapon(weapon),
        OfferKind::Item(item, _) => EntryKind::Item(item),
        OfferKind::Middleware(id, _) => EntryKind::Middleware(id),
        OfferKind::ActiveArtifact(id) => EntryKind::Active(id),
    };
    Some(SlotEntryData {
        kind,
        tier: if offer.sold { 0 } else { offer_tier(offer) },
        met: !offer.sold,
        picked: false,
    })
}

fn debt_tier_caption(debt_pct: u8) -> (Phrase, ColorToken) {
    if debt_pct >= 100 {
        (i18n::DEBT_TIER_MAX, ColorToken::Error)
    } else if debt_pct >= 70 {
        (i18n::DEBT_TIER_HOT, ColorToken::Error)
    } else if debt_pct >= 30 {
        (i18n::DEBT_TIER_WARN, theme::METER_DEBT)
    } else {
        (i18n::DEBT_TIER_CLEAN, ColorToken::Success)
    }
}

fn offer_set_badge(game: &GameHandle, index: usize) -> (String, ColorToken) {
    let _ = game.revision();
    let offer = game.offers()[index];
    if offer.sold {
        return (String::new(), ColorToken::OnSurfaceVariant);
    }
    let tag = offer_transform_tag(offer.kind);
    let idx = tag as usize;
    let count = game.hud().tag_counts[idx];
    let done = (game.hud().transformations & tag.bit()) != 0;
    let short = i18n::phrase(tag.def().short).get();
    if done {
        (format!("{short} 3/3"), theme::COIN)
    } else if count == 2 {
        (
            format!("{short} 2/3 {}", i18n::OFFER_SET_COMPLETE.get()),
            theme::COIN,
        )
    } else {
        (format!("{short} {count}/3"), theme::TIER[1])
    }
}

/// Concise deterministic badge under an offer's title (Auto-Merge / Middleware Scope / Active Charge).
fn offer_meta_badge(game: &GameHandle, index: usize) -> (String, ColorToken) {
    let _ = game.revision();
    let offer = game.offers()[index];
    if offer.sold {
        return (String::new(), ColorToken::OnSurfaceVariant);
    }
    if let Some(next_tier) = game.read(|g| g.sim.offer_auto_merge_tier(offer.kind)) {
        return (
            format!("{} -> T{next_tier}", i18n::OFFER_AUTO_MERGE.get()),
            theme::COIN,
        );
    }
    match offer.kind {
        OfferKind::Middleware(id, _) => {
            let scope = match id.def().scope {
                MiddlewareScope::Downstream => i18n::SCOPE_DOWNSTREAM.get(),
                MiddlewareScope::BothNeighbors => i18n::SCOPE_BOTH.get(),
            };
            (scope.to_string(), theme::TIER[2])
        }
        OfferKind::ActiveArtifact(id) => (
            format!("{} {}", i18n::OFFER_CHARGE_UNIT.get(), id.def().charge_cost),
            theme::COIN,
        ),
        _ => (String::new(), ColorToken::OnSurfaceVariant),
    }
}

fn offer_mitigated_debt_cost(game: &GameHandle, offer: OfferView) -> u8 {
    let _ = game.revision();
    let raw = debt_cost_for_tier(offer_effective_tier(offer.kind));
    game.read(|g| g.sim.preview_tech_debt(raw, true))
}

fn offer_inspect_title(game: &GameHandle, index: usize) -> String {
    let _ = game.revision();
    let offer = game.offers()[index];
    if offer.sold {
        return format!("{} · {}", offer_phrase(offer).get(), i18n::SOLD.get());
    }
    format!(
        "{} T{}",
        offer_phrase(offer).get(),
        offer_tier(offer).max(1)
    )
}

fn offer_inspect_status(game: &GameHandle, index: usize) -> (String, ColorToken) {
    let _ = game.revision();
    let offer = game.offers()[index];
    if offer.sold {
        return (i18n::SOLD.get().to_string(), ColorToken::OnSurfaceVariant);
    }
    let mats = game.hud().materials;
    if offer.price == 0 {
        (i18n::FREE_PRICE.get().to_string(), ColorToken::Success)
    } else if mats >= offer.price {
        (
            format!("{} {}", i18n::MATERIALS.get(), offer.price),
            theme::COIN,
        )
    } else if game.hud().debt_pct < 100 {
        let dc = offer_mitigated_debt_cost(game, offer);
        (
            format!("{} +{}%", i18n::FORCE_SHIP.get(), dc),
            ColorToken::Error,
        )
    } else {
        (
            format!("{} {}", i18n::MATERIALS.get(), offer.price),
            ColorToken::Error,
        )
    }
}

fn offer_inspect_detail(game: &GameHandle, index: usize) -> String {
    let _ = game.revision();
    let lang = game.lang();
    let offer = game.offers()[index];
    if offer.sold {
        return i18n::SHOP_INSPECT_IDLE_DESC.get().to_string();
    }
    match offer.kind {
        OfferKind::Weapon(id, tier) => {
            let dmg = weapon_damage(id, tier);
            let rng = weapon_range(id);
            let stats = match lang {
                Lang::Zh => format!("伤害 {dmg} · 射程 {rng}"),
                Lang::En => format!("DMG {dmg} · RNG {rng}"),
            };
            let note = offer_note(offer).get();
            if note.is_empty() {
                stats
            } else {
                format!("{stats} | {note}")
            }
        }
        OfferKind::Item(id, tier) => {
            let def = id.def();
            let mut parts = String::new();
            for n in 0..4 {
                let Some((stat, val)) = item_mod(def, tier, n) else {
                    break;
                };
                if !parts.is_empty() {
                    parts.push_str(" · ");
                }
                let pct = if stat.meta().percent { "%" } else { "" };
                parts.push_str(&format!(
                    "{}{val:+}{pct}",
                    i18n::phrase(stat.meta().name).get()
                ));
            }
            let desc = i18n::phrase(def.desc).get();
            if parts.is_empty() {
                desc.to_string()
            } else {
                format!("{parts} | {desc}")
            }
        }
        OfferKind::Middleware(id, _) => {
            let scope = match id.def().scope {
                MiddlewareScope::Downstream => i18n::SCOPE_DOWNSTREAM.get(),
                MiddlewareScope::BothNeighbors => i18n::SCOPE_BOTH.get(),
            };
            format!("{scope} | {}", i18n::phrase(id.def().desc).get())
        }
        OfferKind::ActiveArtifact(id) => format!(
            "{} {} | {}",
            i18n::OFFER_CHARGE_UNIT.get(),
            id.def().charge_cost,
            i18n::phrase(id.def().desc).get()
        ),
    }
}

fn merge_bench_label(game: &GameHandle) -> String {
    let _ = game.revision();
    let lang = game.lang();
    let (count, dom) = game.read(|g| g.sim.refactor_merge_preview());
    if let Some(tag) = dom {
        let short = i18n::phrase(tag.def().short).get();
        match lang {
            Lang::Zh => format!("3合1->{short}T3({count}/3)"),
            Lang::En => format!("3->1 {short} T3 ({count}/3)"),
        }
    } else {
        format!("{} ({count}/3)", i18n::REFACTOR_MERGE.get())
    }
}

fn workbench_title(wb: u8) -> Phrase {
    match wb {
        SHOP_FOCUS_BOX => i18n::WB_BOX_TITLE,
        SHOP_FOCUS_DEBT => i18n::WB_DEBT_TITLE,
        _ => i18n::WB_MERGE_TITLE,
    }
}

fn workbench_can_exec(game: &GameHandle, wb: u8) -> bool {
    let hud = game.hud();
    match wb {
        SHOP_FOCUS_BOX => hud.materials >= hud.clearance_cost,
        SHOP_FOCUS_DEBT => hud.debt_pct > 0 && hud.materials >= hud.refactor_cost,
        SHOP_FOCUS_MERGE => hud.refactor_merge_ready,
        _ => false,
    }
}

fn workbench_badge(game: &GameHandle, wb: u8) -> (String, ColorToken) {
    let _ = game.revision();
    let hud = game.hud();
    match wb {
        SHOP_FOCUS_BOX => {
            let cost = hud.clearance_cost;
            let color = if hud.materials >= cost {
                theme::COIN
            } else {
                ColorToken::OnSurfaceVariant
            };
            (format!("{} {cost}", i18n::MATERIALS.get()), color)
        }
        SHOP_FOCUS_DEBT => {
            if hud.debt_pct == 0 {
                (
                    i18n::WB_DEBT_NONE.get().to_string(),
                    ColorToken::OnSurfaceVariant,
                )
            } else {
                let cost = hud.refactor_cost;
                let color = if hud.materials >= cost {
                    ColorToken::Secondary
                } else {
                    ColorToken::Error
                };
                (format!("{} {cost}", i18n::MATERIALS.get()), color)
            }
        }
        _ => {
            let (count, _) = game.read(|g| g.sim.refactor_merge_preview());
            if hud.refactor_merge_ready {
                (i18n::WB_READY_TAG.get().to_string(), theme::COIN)
            } else {
                (format!("{}/3", count.min(3)), ColorToken::OnSurfaceVariant)
            }
        }
    }
}

fn workbench_subline(game: &GameHandle, wb: u8) -> (String, ColorToken) {
    let _ = game.revision();
    let lang = game.lang();
    match wb {
        SHOP_FOCUS_BOX => (
            i18n::WB_BOX_SUB.get().to_string(),
            ColorToken::OnSurfaceVariant,
        ),
        SHOP_FOCUS_DEBT => (
            i18n::WB_DEBT_SUB.get().to_string(),
            if game.hud().debt_pct > 0 {
                ColorToken::Secondary
            } else {
                ColorToken::OnSurfaceVariant
            },
        ),
        _ => {
            let (count, dom) = game.read(|g| g.sim.refactor_merge_preview());
            if let Some(tag) = dom {
                let short = i18n::phrase(tag.def().short).get();
                if game.hud().refactor_merge_ready {
                    let txt = match lang {
                        Lang::Zh => format!("3件低阶 -> [{short}] T3"),
                        Lang::En => format!("3 items -> [{short}] T3"),
                    };
                    (txt, theme::COIN)
                } else {
                    let txt = match lang {
                        Lang::Zh => format!("凑齐3件 -> [{short}] T3"),
                        Lang::En => format!("Need 3 -> [{short}] T3"),
                    };
                    (txt, ColorToken::OnSurfaceVariant)
                }
            } else {
                let _ = count;
                (
                    i18n::WB_MERGE_NEED.get().to_string(),
                    ColorToken::OnSurfaceVariant,
                )
            }
        }
    }
}

fn workbench_detail(game: &GameHandle, wb: u8) -> String {
    let _ = game.revision();
    let lang = game.lang();
    match wb {
        SHOP_FOCUS_BOX => i18n::WB_BOX_DETAIL.get().to_string(),
        SHOP_FOCUS_DEBT => i18n::WB_DEBT_DETAIL.get().to_string(),
        _ => {
            let (count, dom) = game.read(|g| g.sim.refactor_merge_preview());
            if let Some(tag) = dom {
                let short = i18n::phrase(tag.def().short).get();
                let preview = match lang {
                    Lang::Zh => {
                        format!("当前进度 {count}/3 · 预计产出 [{short}] T3/T4 破局道具 | ")
                    }
                    Lang::En => format!("Progress {count}/3 · Forges [{short}] T3/T4 | "),
                };
                format!("{preview}{}", i18n::WB_MERGE_DETAIL.get())
            } else {
                i18n::WB_MERGE_DETAIL.get().to_string()
            }
        }
    }
}

fn execute_workbench(game: &GameHandle, wb: u8) {
    match wb {
        SHOP_FOCUS_BOX => game.buy_clearance_box(),
        SHOP_FOCUS_DEBT => game.refactor_debt(),
        SHOP_FOCUS_MERGE => game.refactor_merge_three(),
        _ => {}
    }
}

fn item_count(game: &GameHandle) -> usize {
    game.items().entries().count()
}

fn item_page_count(game: &GameHandle, per_page: usize) -> usize {
    item_count(game).div_ceil(per_page.max(1)).max(1)
}

fn visible_item_index(game: &GameHandle, slot: usize, per_page: usize) -> Option<usize> {
    let count = item_count(game);
    let pages = count.div_ceil(per_page.max(1)).max(1);
    let page = usize::from(game.item_page()).min(pages - 1);
    let idx = page * per_page + slot;
    (idx < count).then_some(idx)
}

fn item_header_at(game: &GameHandle, idx: usize) -> String {
    let _ = game.revision();
    let Some(item) = game.items().get(idx) else {
        return String::new();
    };
    let def = item.def().def();
    let tag = i18n::phrase(item_transform_tag(item.def()).def().short).get();
    format!(
        "{} T{} [{tag}]",
        i18n::phrase(def.name).get(),
        item.tier().max(1)
    )
}

fn item_short_tag_at(game: &GameHandle, idx: usize) -> Phrase {
    let _ = game.revision();
    let Some(item) = game.items().get(idx) else {
        return i18n::EMPTY_SLOT;
    };
    i18n::phrase(item_transform_tag(item.def()).def().short)
}

fn item_primary_stat_at(game: &GameHandle, idx: usize) -> (String, ColorToken) {
    let _ = game.revision();
    let Some(item) = game.items().get(idx) else {
        return (String::new(), ColorToken::OnSurfaceVariant);
    };
    let def = item.def().def();
    if let Some((stat, val)) = item_mod(def, item.tier(), 0) {
        let pct = if stat.meta().percent { "%" } else { "" };
        let color = if val > 0 {
            ColorToken::Success
        } else if val < 0 {
            ColorToken::Error
        } else {
            ColorToken::OnSurfaceVariant
        };
        (
            format!("{}{val:+}{pct}", i18n::phrase(stat.meta().name).get()),
            color,
        )
    } else {
        (
            i18n::phrase(def.desc).get().to_string(),
            ColorToken::OnSurfaceVariant,
        )
    }
}

fn item_stats_line_at(game: &GameHandle, idx: usize) -> String {
    let _ = game.revision();
    let Some(item) = game.items().get(idx) else {
        return String::new();
    };
    let def = item.def().def();
    let tier = item.tier();
    let mut parts = String::new();
    for n in 0..4 {
        let Some((stat, val)) = item_mod(def, tier, n) else {
            break;
        };
        if !parts.is_empty() {
            parts.push_str(" · ");
        }
        let pct = if stat.meta().percent { "%" } else { "" };
        parts.push_str(&format!(
            "{}{val:+}{pct}",
            i18n::phrase(stat.meta().name).get()
        ));
    }
    if parts.is_empty() {
        i18n::phrase(def.desc).get().to_string()
    } else {
        format!("{parts} | {}", i18n::phrase(def.desc).get())
    }
}

fn item_inline_melt_label(game: &GameHandle, idx: usize) -> String {
    let _ = game.revision();
    let lang = game.lang();
    let (cut, _) = game.read(|g| g.sim.item_melt_preview(idx));
    match lang {
        Lang::Zh => format!("拆 -{cut}%"),
        Lang::En => format!("Melt -{cut}%"),
    }
}

fn item_inline_sell_label(game: &GameHandle, idx: usize) -> String {
    let _ = game.revision();
    let lang = game.lang();
    let refund = game.read(|g| g.sim.item_sell_value(idx));
    if game.hud().debt_pct > 0 {
        match lang {
            Lang::Zh => format!("售 +{refund}"),
            Lang::En => format!("Sell +{refund}"),
        }
    } else {
        format!("{} +{refund}", i18n::SELL.get())
    }
}

fn item_sell_label_at(game: &GameHandle, idx: usize) -> String {
    let _ = game.revision();
    let refund = game.read(|g| g.sim.item_sell_value(idx));
    format!("{} +{refund}", i18n::SELL.get())
}

fn item_melt_label_at(game: &GameHandle, idx: usize) -> String {
    let _ = game.revision();
    let lang = game.lang();
    let (cut, shield) = game.read(|g| g.sim.item_melt_preview(idx));
    match lang {
        Lang::Zh => format!("拆解 -{cut}%债 +{shield}盾"),
        Lang::En => format!("Melt -{cut}% +{shield}Shd"),
    }
}

fn item_tier_at(game: &GameHandle, idx: usize) -> u8 {
    let _ = game.revision();
    game.items().get(idx).map(|i| i.tier()).unwrap_or(1)
}

#[compose]
fn compact_refactor_bar(game: model!(Game)) -> Entity {
    ui! {
        Row (
            visible: @width { is_compact(width) },
            width: Dimension::FULL,
            gap: theme::GAP_XS,
            align: AlignItems::Center,
            justify: JustifyContent::FlexStart
        ) {
            View (
                height: Dimension::px(20),
                padding: (Dimension::px(6), Dimension::px(0)),
                align: AlignItems::Center,
                justify: JustifyContent::Center
            ) [
                Surface { skin: Skin::Quiet, accent: ColorToken::Primary },
                InteractionFeedback,
            ] on Tap { game.buy_clearance_box(); } {
                Text (
                    style: LABEL,
                    font_size: theme::TEXT_CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ${
                        if game.hud().materials >= game.hud().clearance_cost {
                            theme::COIN
                        } else {
                            ColorToken::OnSurfaceVariant
                        }
                    },
                    text: ${ format_args!("{} ({})", i18n::CLEARANCE_BOX.get(), game.hud().clearance_cost) },
                    capacity: 24
                )
            }
            View (
                visible: ${ game.hud().debt_pct > 0 },
                height: Dimension::px(20),
                padding: (Dimension::px(6), Dimension::px(0)),
                align: AlignItems::Center,
                justify: JustifyContent::Center
            ) [
                Surface { skin: Skin::Quiet, accent: ColorToken::Secondary },
                InteractionFeedback,
            ] on Tap { game.refactor_debt(); } {
                Text (
                    style: LABEL,
                    font_size: theme::TEXT_CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ${
                        if game.hud().materials >= game.hud().refactor_cost {
                            ColorToken::Secondary
                        } else {
                            ColorToken::OnSurfaceVariant
                        }
                    },
                    text: ${ format_args!("{} ({})", i18n::REFACTOR_DEBT.get(), game.hud().refactor_cost) },
                    capacity: 28
                )
            }
            View (
                visible: ${ game.hud().refactor_merge_ready },
                height: Dimension::px(20),
                padding: (Dimension::px(6), Dimension::px(0)),
                align: AlignItems::Center,
                justify: JustifyContent::Center
            ) [
                Surface { skin: Skin::Quiet, accent: ColorToken::Primary },
                InteractionFeedback,
            ] on Tap { game.refactor_merge_three(); } {
                Text (
                    style: LABEL,
                    font_size: theme::TEXT_CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: theme::COIN,
                    text: ${ merge_bench_label(&game) },
                    capacity: 28
                )
            }
        }
    }
}

#[compose]
fn compact_shop_tabs(game: model!(Game)) -> Entity {
    ui! {
        Row (
            visible: @width { is_compact(width) },
            width: Dimension::FULL,
            gap: theme::GAP_XS,
            align: AlignItems::Center,
            justify: JustifyContent::SpaceBetween
        ) {
            Row (gap: theme::GAP_XS, align: AlignItems::Center) {
                View (
                    height: Dimension::px(20),
                    padding: Padding::hv_px(8, 0),
                    align: AlignItems::Center,
                    justify: JustifyContent::Center
                ) [
                    Surface { skin: Skin::Quiet, accent: ColorToken::Primary },
                    InteractionFeedback,
                ] on Tap { game.switch_shop_tab(0); } {
                    Text (
                        style: LABEL,
                        font_size: theme::TEXT_CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: ${ if shop_tab_signal().get() == 0 { theme::COIN } else { ColorToken::OnSurfaceVariant } },
                        text: ${ i18n::SHOP_TAB_MARKET }
                    )
                }
                View (
                    height: Dimension::px(20),
                    padding: Padding::hv_px(8, 0),
                    align: AlignItems::Center,
                    justify: JustifyContent::Center
                ) [
                    Surface { skin: Skin::Quiet, accent: ColorToken::Primary },
                    InteractionFeedback,
                ] on Tap { game.switch_shop_tab(1); } {
                    Text (
                        style: LABEL,
                        font_size: theme::TEXT_CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: ${ if shop_tab_signal().get() == 1 { theme::COIN } else { ColorToken::OnSurfaceVariant } },
                        text: ${ i18n::SHOP_TAB_LOADOUT }
                    )
                }
            }
            Text (
                style: LABEL,
                font_size: theme::TEXT_CAPTION,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text_color: ${ debt_tier_caption(game.hud().debt_pct).1 },
                text: ${ format_args!("{} {}%", i18n::TECH_DEBT.get(), game.hud().debt_pct) },
                capacity: 24
            )
        }
    }
}

#[compose]
pub fn shop(game: model!(Game)) -> Entity {
    ui! {
        View (
            visible: ${ game.screen() == Screen::Arena && game.hud().phase == Phase::Shop },
            position: Position::Absolute,
            top: 0,
            left: 0,
            width: Dimension::FULL,
            height: Dimension::FULL,
            bg_color: DIM,
            container: true
        ) {
            shop_content (game.clone())
        }
    }
}

#[compose]
fn shop_content(game: model!(Game)) -> Entity {
    ui! {
        Column (
            position: Position::Absolute,
            top: ${ crate::ui::safe_area::current().top },
            left: ${ crate::ui::safe_area::current().left },
            width: ${ crate::ui::safe_area::current().width() },
            height: ${ crate::ui::safe_area::current().height() },
            align: AlignItems::Center,
            justify: JustifyContent::Center,
            padding: @width { pad(width, theme::GAP_XS, 0) },
            container: true
        ) {
            Column (
                width: @width { pick(width, Dimension::FULL, Dimension::px(PANEL_W_WIDE)) },
                min_width: 0,
                padding: @width { pad(width, theme::GAP_XS, 10) },
                row_gap: @width { gap(width, theme::GAP_XS, 8) },
                column_gap: @width { gap(width, theme::GAP_XS, 8) },
                align: AlignItems::Stretch,
                container: true
            ) [
                Surface { skin: Skin::Panel, accent: ColorToken::Primary },
                Glint { game: game.clone(), period_ms: GLINT_MS },
            ] {
                // Band 1: Shared Desktop Top Bar — Segmented Tab Switcher | Hoverable Debt Pill + Purse.
                desktop_shop_header (game.clone())
                compact_shop_tabs (game.clone())
                compact_refactor_bar (game.clone())

                // Band 2 (Desktop): Exact Fixed-Height (`514px`) Tab Stage — Zero Jump across tabs!
                // - Tab 0 (`商店货架`): Offers -> Set Ribbon -> Workbench -> Route Forks -> Inspector Dock.
                // - Tab 1 (`构型编排`): 6-Ring -> Sandwiched Inspector Dock (8px travel, zero crossing!) -> 2×6 Gear Grid.
                View (
                    visible: @width { !is_compact(width) },
                    width: Dimension::FULL,
                    height: Dimension::px(TAB_STAGE_H_WIDE),
                    container: true
                ) {
                    // Tab 0: Spacious Market (`商店货架`).
                    Column (
                        visible: ${ shop_tab_signal().get() == 0 },
                        width: Dimension::FULL,
                        height: Dimension::FULL,
                        row_gap: 8,
                        column_gap: 8,
                        justify: JustifyContent::SpaceBetween,
                        align: AlignItems::Stretch,
                        container: true
                    ) {
                        Row (
                            width: Dimension::FULL,
                            gap: theme::GAP_SM,
                            align: AlignItems::Stretch,
                            height: Dimension::px(CARD_H_WIDE),
                            container: true
                        ) {
                            walk ${ 0..4usize } with index by index {
                                offer_card (game.clone(), index)
                            }
                        }
                        market_build_ribbon (game.clone())
                        workbench_strip_wide (game.clone())
                        market_route_band (game.clone())
                        unified_inspector_dock (game.clone(), 0)
                    }

                    // Tab 1: Spacious Loadout Studio (`构型编排`) — Inspector sandwiched directly below 6-Ring!
                    Column (
                        visible: ${ shop_tab_signal().get() == 1 },
                        width: Dimension::FULL,
                        height: Dimension::FULL,
                        row_gap: 8,
                        column_gap: 8,
                        justify: JustifyContent::SpaceBetween,
                        align: AlignItems::Stretch,
                        container: true
                    ) {
                        execution_ring_deck (game.clone())
                        unified_inspector_dock (game.clone(), 1)
                        owned_items_grid_studio (game.clone())
                    }
                }

                // Compact/Mobile: clean dual-tab split (Tab 0 = Market, Tab 1 = Loadout).
                Column (
                    visible: @width { is_compact(width) },
                    width: Dimension::FULL,
                    row_gap: theme::GAP_XS,
                    column_gap: theme::GAP_XS,
                    align: AlignItems::Stretch,
                    container: true
                ) {
                    Row (
                        visible: ${ shop_tab_signal().get() == 0 },
                        width: Dimension::FULL,
                        wrap: FlexWrap::Wrap,
                        row_gap: theme::GAP_SM,
                        column_gap: theme::GAP_SM,
                        align: AlignItems::Stretch,
                        height: grid_height(2, CARD_H_COMPACT),
                        container: true
                    ) {
                        walk ${ 0..4usize } with index by index {
                            offer_card (game.clone(), index)
                        }
                    }
                    View (visible: ${ shop_tab_signal().get() == 0 }, width: Dimension::FULL) {
                        route_fork_strip_compact (game.clone())
                    }
                    Column (
                        visible: ${ shop_tab_signal().get() == 1 },
                        width: Dimension::FULL,
                        row_gap: theme::GAP_XS,
                        column_gap: theme::GAP_XS,
                        align: AlignItems::Stretch
                    ) {
                        execution_ring_strip (game.clone())
                        owned_items_strip_compact (game.clone())
                        owned_item_inspector_compact (game.clone())
                    }
                }

                // Band 4: Shared Footer — Reroll (Tab 0) / `< Market` (Tab 1) + Dynamic Hotkey Hint + Next Wave.
                Row (
                    width: Dimension::FULL,
                    height: @width { Dimension::px(pick(width, FOOT_H_COMPACT, theme::CONTROL_H)) },
                    gap: theme::GAP_SM,
                    align: AlignItems::Center,
                    justify: JustifyContent::SpaceBetween
                ) {
                    Row (align: AlignItems::Center, visible: @width { is_compact(width) }) {
                        purse (game.clone())
                    }
                    View (
                        width: @width { Dimension::px(pick(width, REROLL_W_COMPACT, FOOT_W_WIDE)) },
                        height: Dimension::FULL
                    ) {
                        View (
                            visible: ${ shop_tab_signal().get() == 0 },
                            width: Dimension::FULL,
                            height: Dimension::FULL
                        ) {
                            reroll_button (game.clone())
                        }
                        View (
                            visible: ${ shop_tab_signal().get() == 1 },
                            width: Dimension::FULL,
                            height: Dimension::FULL
                        ) {
                            back_to_market_button (game.clone())
                        }
                    }
                    View (visible: @width { !is_compact(width) }) [IgnoreHitTest] {
                        Text (
                            visible: ${ game.input_mode() != InputMode::Touch },
                            style: CAPTION,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text_color: ColorToken::OnSurfaceVariant,
                            text: ${ shop_footer_hint(&game) }
                        )
                    }
                    next_wave_button (game.clone())
                }
            }
        }
    }
}

/// Shared Desktop Top Bar: clear segmented tabs (`商店货架` | `构型编排`) + keycap + Debt Telemetry + Purse.
#[compose]
fn desktop_shop_header(game: model!(Game)) -> Entity {
    ui! {
        Row (
            visible: @width { !is_compact(width) },
            width: Dimension::FULL,
            height: Dimension::px(38),
            align: AlignItems::Center,
            justify: JustifyContent::SpaceBetween
        ) {
            Row (gap: theme::GAP_SM, align: AlignItems::Center) {
                // Tab 0: Market (`商店货架`) — raised Secondary when active, recessed Well when inactive.
                View (
                    height: Dimension::px(34),
                    border_width: ${ if shop_tab_signal().get() == 0 { 2 } else { 1 } },
                    border_color: ${ if shop_tab_signal().get() == 0 { theme::COIN } else { theme::EDGE } }
                ) [
                    InteractionFeedback,
                ] on Tap { game.switch_shop_tab(0); } {
                    View (
                        visible: ${ shop_tab_signal().get() == 0 },
                        position: Position::Absolute,
                        top: 0,
                        left: 0,
                        width: Dimension::FULL,
                        height: Dimension::FULL
                    ) [
                        Surface { skin: Skin::Secondary, accent: ColorToken::Primary },
                        IgnoreHitTest,
                    ]
                    View (
                        visible: ${ shop_tab_signal().get() != 0 },
                        position: Position::Absolute,
                        top: 0,
                        left: 0,
                        width: Dimension::FULL,
                        height: Dimension::FULL
                    ) [
                        Surface { skin: Skin::Well, accent: ColorToken::Primary },
                        IgnoreHitTest,
                    ]
                    View (
                        visible: ${ shop_tab_signal().get() == 0 },
                        position: Position::Absolute,
                        top: 0,
                        left: 0,
                        width: Dimension::FULL,
                        height: Dimension::px(3),
                        bg_color: theme::COIN
                    ) [IgnoreHitTest]
                    Row (
                        height: Dimension::FULL,
                        padding: Padding::hv_px(16, 0),
                        align: AlignItems::Center,
                        justify: JustifyContent::Center
                    ) [IgnoreHitTest] {
                        Text (
                            style: LABEL,
                            font_size: theme::TEXT_BODY,
                            height: Dimension::px(line_box(theme::TEXT_BODY)),
                            text_color: ${ if shop_tab_signal().get() == 0 { theme::COIN } else { ColorToken::OnSurfaceVariant } },
                            text: ${ i18n::SHOP_TAB_MARKET }
                        )
                    }
                }

                // Tab 1: Loadout Studio (`构型编排`) — raised Secondary when active, recessed Well when inactive.
                View (
                    height: Dimension::px(34),
                    border_width: ${ if shop_tab_signal().get() == 1 { 2 } else { 1 } },
                    border_color: ${
                        if shop_tab_signal().get() == 1 {
                            theme::METER_SHIELD
                        } else if unlinked_middleware_count(&game) > 0 {
                            ColorToken::Error
                        } else {
                            theme::EDGE
                        }
                    }
                ) [
                    InteractionFeedback,
                ] on Tap { game.switch_shop_tab(1); } {
                    View (
                        visible: ${ shop_tab_signal().get() == 1 },
                        position: Position::Absolute,
                        top: 0,
                        left: 0,
                        width: Dimension::FULL,
                        height: Dimension::FULL
                    ) [
                        Surface { skin: Skin::Secondary, accent: ColorToken::Secondary },
                        IgnoreHitTest,
                    ]
                    View (
                        visible: ${ shop_tab_signal().get() != 1 },
                        position: Position::Absolute,
                        top: 0,
                        left: 0,
                        width: Dimension::FULL,
                        height: Dimension::FULL
                    ) [
                        Surface { skin: Skin::Well, accent: ColorToken::Secondary },
                        IgnoreHitTest,
                    ]
                    View (
                        visible: ${ shop_tab_signal().get() == 1 || unlinked_middleware_count(&game) > 0 },
                        position: Position::Absolute,
                        top: 0,
                        left: 0,
                        width: Dimension::FULL,
                        height: Dimension::px(3),
                        bg_color: ${
                            if shop_tab_signal().get() == 1 {
                                theme::METER_SHIELD
                            } else {
                                ColorToken::Error
                            }
                        }
                    ) [IgnoreHitTest]
                    Row (
                        height: Dimension::FULL,
                        padding: Padding::hv_px(16, 0),
                        gap: theme::GAP_SM,
                        align: AlignItems::Center,
                        justify: JustifyContent::Center
                    ) [IgnoreHitTest] {
                        Text (
                            style: LABEL,
                            font_size: theme::TEXT_BODY,
                            height: Dimension::px(line_box(theme::TEXT_BODY)),
                            text_color: ${
                                if shop_tab_signal().get() == 1 {
                                    theme::METER_SHIELD
                                } else {
                                    ColorToken::OnSurface
                                }
                            },
                            text: ${ i18n::SHOP_TAB_LOADOUT }
                        )
                        Text (
                            style: CAPTION,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text_color: ColorToken::OnSurfaceVariant,
                            text: ${ format_args!("{}/6 · {}", occupied_ring_count(&game), item_count(&game)) },
                            capacity: 16
                        )
                        Text (
                            visible: ${ unlinked_middleware_count(&game) > 0 },
                            style: LABEL,
                            font_size: theme::TEXT_CAPTION,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text_color: ColorToken::Error,
                            text: ${ i18n::SHOP_UNLINKED_ALERT }
                        )
                    }
                }

                // Beveled hardware keycap matching `[R]` and `[1..4]` across the entire UI.
                View (
                    visible: ${ game.input_mode() != InputMode::Touch },
                    height: Dimension::px(22),
                    padding: Padding::hv_px(7, 0),
                    align: AlignItems::Center,
                    justify: JustifyContent::Center
                ) [
                    Surface { skin: Skin::Quiet, accent: ColorToken::Primary },
                    IgnoreHitTest,
                ] {
                    Text (
                        style: LABEL,
                        font_size: theme::TEXT_CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: ColorToken::OnSurface,
                        text: ${ if game.input_mode() == InputMode::Gamepad { "RB" } else { "Tab" } }
                    )
                }

                Text (
                    visible: ${ game.hud().shop_discount_pct > 0 },
                    style: LABEL,
                    font_size: theme::TEXT_CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: theme::COIN,
                    text: ${ i18n::SHOP_DISCOUNT }
                )
            }

            Row (gap: theme::GAP_MD, align: AlignItems::Center) {
                // Hoverable Tech Debt machined telemetry badge with left LED bar.
                Row (
                    height: Dimension::px(26),
                    padding: Padding::hv_px(10, 0),
                    gap: theme::GAP_XS,
                    border_width: ${ if shop_hover().get() == Some(SHOP_FOCUS_DEBT_INFO) { 2 } else { 1 } },
                    border_color: ${ debt_tier_caption(game.hud().debt_pct).1 },
                    align: AlignItems::Center
                ) [
                    ShopHoverTarget { focus: SHOP_FOCUS_DEBT_INFO },
                    Surface { skin: Skin::Well, accent: theme::METER_DEBT },
                ] {
                    View (
                        position: Position::Absolute,
                        top: 2,
                        left: 2,
                        width: Dimension::px(3),
                        height: Dimension::px(20),
                        bg_color: ${ debt_tier_caption(game.hud().debt_pct).1 }
                    ) [IgnoreHitTest]
                    Text (
                        style: LABEL,
                        font_size: theme::TEXT_CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: ${ debt_tier_caption(game.hud().debt_pct).1 },
                        text: ${ format_args!("{} {}%", i18n::TECH_DEBT.get(), game.hud().debt_pct) },
                        capacity: 32
                    )
                    Text (
                        style: CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: ColorToken::OnSurfaceVariant,
                        text: ${ debt_tier_caption(game.hud().debt_pct).0 }
                    )
                }
                purse (game.clone())
            }
        }
    }
}

/// Tab 0 glanceable 5-Set Combo Progress + clickable 6-Ring status quick-jump ribbon.
/// Lets players see exact 3-piece transformation progress while buying offers without changing tabs!
#[compose]
fn market_build_ribbon(game: model!(Game)) -> Entity {
    ui! {
        Row (
            width: Dimension::FULL,
            height: Dimension::px(SET_RIBBON_H_WIDE),
            padding: Padding::hv_px(10, 0),
            gap: theme::GAP_SM,
            align: AlignItems::Center,
            justify: JustifyContent::SpaceBetween,
            border_width: 1,
            border_color: theme::EDGE_SOFT
        ) [
            Surface { skin: Skin::Well, accent: ColorToken::Primary },
        ] {
            Row (gap: theme::GAP_XS, align: AlignItems::Center) [IgnoreHitTest] {
                Text (
                    visible: ${ !has_any_set_progress(&game) },
                    style: CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ColorToken::OnSurfaceVariant,
                    text: ${ i18n::SHOP_SET_IDLE_HINT }
                )
                walk ${ TransformTag::ALL.iter().enumerate() } with entry by entry.0 {
                    shop_combo_pill (game.clone(), *entry.1)
                }
            }
            // Clickable right-side 6-Ring status link jumping directly to Tab 1 (`构型编排`).
            Row (
                height: Dimension::px(22),
                padding: Padding::hv_px(8, 0),
                gap: theme::GAP_XS,
                align: AlignItems::Center,
                justify: JustifyContent::Center,
                border_width: 1,
                border_color: ${
                    if unlinked_middleware_count(&game) > 0 {
                        ColorToken::Error
                    } else if game.hud().ring_closed_loop {
                        theme::COIN
                    } else {
                        theme::EDGE
                    }
                }
            ) [
                Surface { skin: Skin::Quiet, accent: ColorToken::Secondary },
                InteractionFeedback,
            ] on Tap { game.switch_shop_tab(1); } {
                Text (
                    style: LABEL,
                    font_size: theme::TEXT_CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ${
                        if unlinked_middleware_count(&game) > 0 {
                            ColorToken::Error
                        } else if game.hud().ring_closed_loop {
                            theme::COIN
                        } else {
                            theme::METER_SHIELD
                        }
                    },
                    text: ${
                        let unlinked = unlinked_middleware_count(&game);
                        if unlinked > 0 {
                            format!("{} · {}", i18n::SHOP_UNLINKED_ALERT.get(), i18n::SHOP_BUILD_OK_LINK.get())
                        } else if game.hud().ring_closed_loop {
                            format!("{} · {}", i18n::CLOSED_LOOP.get(), i18n::SHOP_BUILD_OK_LINK.get())
                        } else {
                            format!("{} {}/6 · {}", i18n::RING_CIRCUIT.get(), occupied_ring_count(&game), i18n::SHOP_BUILD_OK_LINK.get())
                        }
                    },
                    capacity: 44
                )
            }
        }
    }
}

/// Tab 0 bottom band (`54px` fixed): shows Classic Next-Wave Route Forks (waves 2..19),
/// or a calm fixed-height status banner on Wave 1 / Tower so the panel height never shifts!
#[compose]
fn market_route_band(game: model!(Game)) -> Entity {
    ui! {
        View (
            width: Dimension::FULL,
            height: Dimension::px(FORK_H_WIDE)
        ) {
            Row (
                visible: ${ !game.hud().tower_active && game.hud().wave >= 2 && game.hud().wave < 20 },
                width: Dimension::FULL,
                height: Dimension::FULL,
                gap: theme::GAP_XS,
                align: AlignItems::Center
            ) {
                Text (
                    style: SECTION_LABEL,
                    width: Dimension::px(SECTION_RAIL_W_WIDE),
                    shrink: 0,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text: ${ i18n::ROUTE_FORK_TITLE }
                )
                Row (
                    grow: 1,
                    min_width: 0,
                    height: Dimension::FULL,
                    gap: theme::GAP_SM,
                    align: AlignItems::Stretch
                ) {
                    walk ${ 0..3usize } with idx by idx {
                        route_fork_card (game.clone(), idx)
                    }
                }
            }
            Row (
                visible: ${ game.hud().tower_active || game.hud().wave < 2 || game.hud().wave >= 20 },
                width: Dimension::FULL,
                height: Dimension::FULL,
                padding: Padding::hv_px(14, 0),
                align: AlignItems::Center,
                justify: JustifyContent::Center,
                border_width: 1,
                border_color: theme::EDGE_SOFT
            ) [
                Surface { skin: Skin::Well, accent: ColorToken::Primary },
                IgnoreHitTest,
            ] {
                Text (
                    style: CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ColorToken::OnSurfaceVariant,
                    text: ${
                        if game.hud().tower_active {
                            i18n::SHOP_TOWER_REST_BANNER
                        } else {
                            i18n::SHOP_WAVE1_ROUTE_HINT
                        }
                    }
                )
            }
        }
    }
}

/// Tab 1 Spacious 2×6 Owned Items Grid Deck (`224px` fixed, 12 large tiles/page).
/// Empty sockets stay visible as subtle dark wells so buying/selling NEVER stretches tiles!
#[compose]
fn owned_items_grid_studio(game: model!(Game)) -> Entity {
    ui! {
        Column (
            width: Dimension::FULL,
            height: Dimension::px(ITEMS_DECK_H_WIDE),
            padding: Padding::hv_px(12, 10),
            row_gap: 8,
            column_gap: 8,
            align: AlignItems::Stretch,
            border_width: 1,
            border_color: theme::EDGE
        ) [
            Surface { skin: Skin::Well, accent: ColorToken::Primary },
        ] {
            // Header: Owned count + spacious `< 1 / N >` pagination controls.
            Row (
                width: Dimension::FULL,
                height: Dimension::px(24),
                align: AlignItems::Center,
                justify: JustifyContent::SpaceBetween
            ) {
                Row (gap: theme::GAP_SM, align: AlignItems::Center) {
                    Text (
                        style: SECTION_LABEL,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: ColorToken::OnSurface,
                        text: ${ format_args!("{} ({})", i18n::OWNED_ITEMS_LABEL.get(), item_count(&game)) },
                        capacity: 32
                    )
                }
                Row (
                    visible: ${ item_page_count(&game, ITEMS_PER_PAGE_WIDE) > 1 },
                    gap: 6,
                    align: AlignItems::Center
                ) {
                    View (
                        width: Dimension::px(28),
                        height: Dimension::px(24),
                        align: AlignItems::Center,
                        justify: JustifyContent::Center
                    ) [
                        Surface { skin: Skin::Quiet, accent: ColorToken::Primary },
                        InteractionFeedback,
                    ] on Tap { game.step_item_page(-1, ITEMS_PER_PAGE_WIDE); } {
                        Text (
                            style: LABEL,
                            font_size: theme::TEXT_CAPTION,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text: "<"
                        )
                    }
                    Text (
                        style: LABEL,
                        font_size: theme::TEXT_CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text: ${
                            let pages = item_page_count(&game, ITEMS_PER_PAGE_WIDE);
                            let p = usize::from(game.item_page()).min(pages - 1) + 1;
                            format!("{p} / {pages}")
                        },
                        capacity: 12
                    )
                    View (
                        width: Dimension::px(28),
                        height: Dimension::px(24),
                        align: AlignItems::Center,
                        justify: JustifyContent::Center
                    ) [
                        Surface { skin: Skin::Quiet, accent: ColorToken::Primary },
                        InteractionFeedback,
                    ] on Tap { game.step_item_page(1, ITEMS_PER_PAGE_WIDE); } {
                        Text (
                            style: LABEL,
                            font_size: theme::TEXT_CAPTION,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text: ">"
                        )
                    }
                }
            }

            // Calm empty-bag state when 0 items owned (keeps exact fixed deck height!).
            View (
                visible: ${ item_count(&game) == 0 },
                grow: 1,
                width: Dimension::FULL,
                align: AlignItems::Center,
                justify: JustifyContent::Center,
                border_width: 1,
                border_color: theme::EDGE_SOFT
            ) [
                Surface { skin: Skin::CardMuted, accent: ColorToken::Primary },
                IgnoreHitTest,
            ] {
                Text (
                    style: CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ColorToken::OnSurfaceVariant,
                    text: ${ i18n::SHOP_ITEMS_EMPTY_HINT }
                )
            }

            // Spacious 2×6 Item Grid (12 large fixed-width tiles per page).
            Column (
                visible: ${ item_count(&game) > 0 },
                grow: 1,
                width: Dimension::FULL,
                row_gap: 8,
                column_gap: 8,
                justify: JustifyContent::SpaceBetween,
                align: AlignItems::Stretch
            ) {
                Row (
                    width: Dimension::FULL,
                    height: Dimension::px(ITEM_TILE_H_WIDE),
                    gap: theme::GAP_SM,
                    align: AlignItems::Stretch
                ) {
                    walk ${ 0..ITEMS_GRID_COLS } with slot by slot {
                        owned_item_tile_studio (game.clone(), slot)
                    }
                }
                Row (
                    width: Dimension::FULL,
                    height: Dimension::px(ITEM_TILE_H_WIDE),
                    gap: theme::GAP_SM,
                    align: AlignItems::Stretch
                ) {
                    walk ${ ITEMS_GRID_COLS..ITEMS_PER_PAGE_WIDE } with slot by slot {
                        owned_item_tile_studio (game.clone(), slot)
                    }
                }
            }
        }
    }
}

/// One large (`~164×76px`) Owned Item tile inside Tab 1's spacious 2×6 grid.
#[compose]
fn owned_item_tile_studio(game: model!(Game), slot: usize) -> Entity {
    let focus_slot = SHOP_FOCUS_ITEM_BASE + slot as u8;
    ui! {
        View (
            grow: 1,
            min_width: 0,
            height: Dimension::FULL
        ) {
            // Subtle empty socket placeholder so the 6-column grid never shifts or stretches!
            View (
                visible: ${ visible_item_index(&game, slot, ITEMS_PER_PAGE_WIDE).is_none() },
                width: Dimension::FULL,
                height: Dimension::FULL,
                border_width: 1,
                border_color: theme::EDGE_SOFT
            ) [
                Surface { skin: Skin::CardMuted, accent: ColorToken::Primary },
                IgnoreHitTest,
            ]

            // Occupied interactive item tile:
            // - Hover previews safely in Inspector Dock (zero misclick risk).
            // - 1st Click safely pins tile (gold border) & morphs bottom row in-place into
            //   direct `[拆 -X%]` + `[售 +N]` buttons (12px travel, zero row-crossing!).
            View (
                visible: ${ visible_item_index(&game, slot, ITEMS_PER_PAGE_WIDE).is_some() },
                width: Dimension::FULL,
                height: Dimension::FULL,
                padding: Padding {
                    top: Dimension::px(6),
                    right: Dimension::px(7),
                    bottom: Dimension::px(5),
                    left: Dimension::px(7),
                },
                border_width: ${
                    if shop_hover().get() == Some(focus_slot)
                        || (game.focus_index() == focus_slot && game.input_mode() != InputMode::Touch)
                        || visible_item_index(&game, slot, ITEMS_PER_PAGE_WIDE).is_some_and(|i| game.selected_item_index() == Some(i as u8))
                    {
                        2
                    } else {
                        1
                    }
                },
                border_color: ${
                    if let Some(i) = visible_item_index(&game, slot, ITEMS_PER_PAGE_WIDE) {
                        if game.selected_item_index() == Some(i as u8) {
                            theme::COIN
                        } else if shop_hover().get() == Some(focus_slot)
                            || (game.focus_index() == focus_slot && game.input_mode() != InputMode::Touch)
                        {
                            ColorToken::Primary
                        } else {
                            theme::tier(item_tier_at(&game, i))
                        }
                    } else {
                        theme::EDGE_SOFT
                    }
                }
            ) [
                ShopHoverTarget { focus: focus_slot },
                Surface { skin: Skin::Slot, accent: ColorToken::Primary },
            ] {
                // Top 3px tier rarity LED rail.
                View (
                    position: Position::Absolute,
                    top: 0,
                    left: 0,
                    width: Dimension::FULL,
                    height: Dimension::px(3),
                    bg_color: ${
                        if let Some(i) = visible_item_index(&game, slot, ITEMS_PER_PAGE_WIDE) {
                            if game.selected_item_index() == Some(i as u8) {
                                theme::COIN
                            } else {
                                theme::tier(item_tier_at(&game, i))
                            }
                        } else {
                            theme::EDGE_SOFT
                        }
                    }
                ) [IgnoreHitTest]

                // Focus / hover / selected pulse halo.
                View (
                    position: Position::Absolute,
                    top: 0,
                    left: 0,
                    width: Dimension::FULL,
                    height: Dimension::FULL,
                    visible: ${
                        shop_hover().get() == Some(focus_slot)
                            || (game.focus_index() == focus_slot && game.input_mode() != InputMode::Touch)
                            || visible_item_index(&game, slot, ITEMS_PER_PAGE_WIDE).is_some_and(|i| game.selected_item_index() == Some(i as u8))
                    }
                ) [
                    Pulse { game: game.clone(), accent: ColorToken::Primary, period_ms: 1400 },
                    IgnoreHitTest,
                ]

                Column (
                    width: Dimension::FULL,
                    height: Dimension::FULL,
                    justify: JustifyContent::SpaceBetween,
                    align: AlignItems::Stretch
                ) {
                    // Upper clickable body: Tier pips + Set Tag + 16px Name (tapping pins safely!).
                    Column (
                        grow: 1,
                        width: Dimension::FULL,
                        justify: JustifyContent::SpaceBetween,
                        align: AlignItems::Stretch
                    ) [InteractionFeedback] on Tap {
                        if let Some(i) = visible_item_index(&game, slot, ITEMS_PER_PAGE_WIDE) {
                            game.select_owned_item(i);
                        }
                    } {
                        Row (
                            width: Dimension::FULL,
                            align: AlignItems::Center,
                            justify: JustifyContent::SpaceBetween
                        ) [IgnoreHitTest] {
                            tier_pips (${
                                visible_item_index(&game, slot, ITEMS_PER_PAGE_WIDE)
                                    .map_or(1, |i| item_tier_at(&game, i))
                            })
                            Text (
                                style: CAPTION,
                                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                                text_color: theme::COIN,
                                text: ${
                                    visible_item_index(&game, slot, ITEMS_PER_PAGE_WIDE)
                                        .map_or(i18n::EMPTY_SLOT, |i| item_short_tag_at(&game, i))
                                }
                            )
                        }
                        Text (
                            width: Dimension::FULL,
                            style: CARD_NAME,
                            font_size: theme::TEXT_BODY,
                            height: Dimension::px(line_box(theme::TEXT_BODY)),
                            text_color: ColorToken::OnSurface,
                            text: ${
                                if let Some(i) = visible_item_index(&game, slot, ITEMS_PER_PAGE_WIDE) {
                                    game.items()
                                        .get(i)
                                        .map(|it| i18n::phrase(it.def().def().name))
                                        .unwrap_or(i18n::EMPTY_SLOT)
                                } else {
                                    i18n::EMPTY_SLOT
                                }
                            }
                        )
                    }

                    // Bottom row (`20px`):
                    // - Unpinned: crisp 1-line primary stat summary (clicking safely pins tile!).
                    // - Pinned (selected): direct inline `[拆 -X%]` + `[售 +N]` buttons (12px travel!).
                    View (
                        width: Dimension::FULL,
                        height: Dimension::px(20)
                    ) {
                        View (
                            visible: ${
                                !visible_item_index(&game, slot, ITEMS_PER_PAGE_WIDE)
                                    .is_some_and(|i| game.selected_item_index() == Some(i as u8))
                            },
                            width: Dimension::FULL,
                            height: Dimension::FULL,
                            align: AlignItems::Center,
                            justify: JustifyContent::Center
                        ) on Tap {
                            if let Some(i) = visible_item_index(&game, slot, ITEMS_PER_PAGE_WIDE) {
                                game.select_owned_item(i);
                            }
                        } {
                            Text (
                                width: Dimension::FULL,
                                style: CARD_NAME,
                                font_size: theme::TEXT_CAPTION,
                                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                                text_color: ${
                                    visible_item_index(&game, slot, ITEMS_PER_PAGE_WIDE)
                                        .map_or(ColorToken::OnSurfaceVariant, |i| item_primary_stat_at(&game, i).1)
                                },
                                text: ${
                                    visible_item_index(&game, slot, ITEMS_PER_PAGE_WIDE)
                                        .map_or_else(String::new, |i| item_primary_stat_at(&game, i).0)
                                },
                                capacity: 128
                            )
                        }
                        Row (
                            visible: ${
                                visible_item_index(&game, slot, ITEMS_PER_PAGE_WIDE)
                                    .is_some_and(|i| game.selected_item_index() == Some(i as u8))
                            },
                            width: Dimension::FULL,
                            height: Dimension::FULL,
                            gap: 4,
                            align: AlignItems::Stretch
                        ) {
                            View (
                                visible: ${ game.hud().debt_pct > 0 },
                                grow: 1,
                                min_width: 0,
                                height: Dimension::FULL,
                                align: AlignItems::Center,
                                justify: JustifyContent::Center
                            ) [
                                Surface { skin: Skin::Quiet, accent: ColorToken::Secondary },
                                InteractionFeedback,
                            ] on Tap {
                                if let Some(i) = visible_item_index(&game, slot, ITEMS_PER_PAGE_WIDE) {
                                    game.melt_item_at(i);
                                }
                            } {
                                Text (
                                    style: LABEL,
                                    font_size: theme::TEXT_CAPTION,
                                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                                    text_color: ColorToken::Secondary,
                                    text: ${
                                        visible_item_index(&game, slot, ITEMS_PER_PAGE_WIDE)
                                            .map_or_else(String::new, |i| item_inline_melt_label(&game, i))
                                    },
                                    capacity: 20
                                )
                            }
                            View (
                                grow: 1,
                                min_width: 0,
                                height: Dimension::FULL,
                                align: AlignItems::Center,
                                justify: JustifyContent::Center
                            ) [
                                Surface { skin: Skin::Quiet, accent: ColorToken::Error },
                                InteractionFeedback,
                            ] on Tap {
                                if let Some(i) = visible_item_index(&game, slot, ITEMS_PER_PAGE_WIDE) {
                                    game.sell_item_at(i);
                                }
                            } {
                                Text (
                                    style: LABEL,
                                    font_size: theme::TEXT_CAPTION,
                                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                                    text_color: ColorToken::Error,
                                    text: ${
                                        visible_item_index(&game, slot, ITEMS_PER_PAGE_WIDE)
                                            .map_or_else(String::new, |i| item_inline_sell_label(&game, i))
                                    },
                                    capacity: 20
                                )
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Unified Fixed-Height (`76px`) Tactical Inspector & Action Dock (shared on BOTH tabs).
#[compose]
fn unified_inspector_dock(game: model!(Game), tab: u8) -> Entity {
    ui! {
        Column (
            width: Dimension::FULL,
            height: Dimension::px(INSPECTOR_H_WIDE),
            padding: Padding::hv_px(12, 8),
            row_gap: 6,
            column_gap: 6,
            justify: JustifyContent::Center,
            align: AlignItems::Stretch,
            border_width: 1,
            border_color: ${ inspector_accent(&game) }
        ) [
            ShopInspectorZone { tab },
            Surface { skin: Skin::CardMuted, accent: ColorToken::Primary },
        ] {
            // Left vertical LED accent bar tracking current inspected category.
            View (
                position: Position::Absolute,
                top: 3,
                left: 3,
                width: Dimension::px(3),
                height: Dimension::px(INSPECTOR_H_WIDE - 8),
                bg_color: ${ inspector_accent(&game) }
            ) [IgnoreHitTest]

            // Mode 1: Idle calm prompt (left-aligned to match every active mode).
            Column (
                visible: ${ active_inspect_target(&game) == InspectTarget::Idle },
                width: Dimension::FULL,
                padding: Padding {
                    top: Dimension::px(0),
                    right: Dimension::px(0),
                    bottom: Dimension::px(0),
                    left: Dimension::px(8),
                },
                row_gap: 4,
                column_gap: 4,
                align: AlignItems::FlexStart
            ) [IgnoreHitTest] {
                Text (
                    style: LABEL,
                    font_size: theme::TEXT_CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ColorToken::OnSurface,
                    text: ${ i18n::SHOP_INSPECT_IDLE_TITLE }
                )
                Text (
                    width: Dimension::FULL,
                    style: CAPTION_START,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ColorToken::OnSurfaceVariant,
                    text: ${ i18n::SHOP_INSPECT_IDLE_DESC }
                )
            }

            // Mode 2: 6-Ring Slot Inspector & 1-Click Action Bar (works straight from hover!).
            Column (
                visible: ${ inspected_ring_index(&game).is_some() },
                width: Dimension::FULL,
                padding: Padding {
                    top: Dimension::px(0),
                    right: Dimension::px(0),
                    bottom: Dimension::px(0),
                    left: Dimension::px(8),
                },
                row_gap: 5,
                column_gap: 5,
                align: AlignItems::Stretch
            ) {
                Row (
                    width: Dimension::FULL,
                    gap: theme::GAP_SM,
                    align: AlignItems::Center,
                    justify: JustifyContent::SpaceBetween
                ) {
                    Row (gap: theme::GAP_XS, align: AlignItems::Center) {
                        View (
                            visible: ${ inspected_ring_index(&game).is_some_and(|s| ring_slot_is_middleware(&game, s)) },
                            width: Dimension::px(20),
                            height: Dimension::px(20),
                            shrink: 0
                        ) [
                            TechIcon {
                                game: game.clone(),
                                slot: 0,
                                resolve: inspected_ring_tech_icon,
                            },
                            IgnoreHitTest,
                        ]
                        Text (
                            style: LABEL,
                            font_size: theme::TEXT_BODY,
                            height: Dimension::px(line_box(theme::TEXT_BODY)),
                            text_color: ColorToken::OnSurface,
                            text: ${ inspected_ring_index(&game).map_or_else(String::new, |s| ring_slot_header(&game, s)) },
                            capacity: 44
                        )
                        View (
                            visible: ${ inspected_ring_index(&game).is_some_and(|s| ring_slot_occupied(&game, s)) },
                            height: Dimension::px(20),
                            padding: Padding::hv_px(6, 0),
                            align: AlignItems::Center,
                            justify: JustifyContent::Center,
                            shrink: 0
                        ) [
                            Surface { skin: Skin::Badge, accent: theme::COIN },
                            IgnoreHitTest,
                        ] {
                            Text (
                                style: CAPTION,
                                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                                text_color: theme::COIN,
                                text: ${
                                    inspected_ring_index(&game)
                                        .map_or(i18n::EMPTY_SLOT, |s| ring_slot_tag_phrase(&game, s))
                                },
                                shrink: 0
                            )
                        }
                        Text (
                            visible: ${ inspected_ring_index(&game).is_some_and(|s| ring_slot_is_middleware(&game, s)) },
                            style: LABEL,
                            font_size: theme::TEXT_CAPTION,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text_color: theme::TIER[2],
                            text: ${
                                inspected_ring_index(&game)
                                    .map_or(i18n::MIDDLEWARE_TAG, |s| ring_slot_scope_phrase(&game, s))
                            }
                        )
                        Text (
                            style: CAPTION,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text_color: ColorToken::OnSurfaceVariant,
                            text: ${ inspected_ring_index(&game).map_or_else(String::new, |s| ring_slot_core_stats(&game, s)) },
                            capacity: 48
                        )
                    }
                    Row (
                        visible: ${ inspected_ring_index(&game).is_some_and(|s| ring_slot_occupied(&game, s)) },
                        gap: theme::GAP_XS,
                        align: AlignItems::Center
                    ) {
                        View (
                            height: Dimension::px(26),
                            padding: Padding::hv_px(10, 0),
                            align: AlignItems::Center,
                            justify: JustifyContent::Center
                        ) [
                            Surface { skin: Skin::Quiet, accent: ColorToken::Primary },
                            InteractionFeedback,
                        ] on Tap {
                            if let Some(s) = inspected_ring_index(&game) {
                                game.move_ring_slot_at(s, -1);
                            }
                        } {
                            Text (
                                style: LABEL,
                                font_size: theme::TEXT_CAPTION,
                                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                                text: ${ i18n::RING_MOVE_LEFT }
                            )
                        }
                        View (
                            height: Dimension::px(26),
                            padding: Padding::hv_px(10, 0),
                            align: AlignItems::Center,
                            justify: JustifyContent::Center
                        ) [
                            Surface { skin: Skin::Quiet, accent: ColorToken::Primary },
                            InteractionFeedback,
                        ] on Tap {
                            if let Some(s) = inspected_ring_index(&game) {
                                game.move_ring_slot_at(s, 1);
                            }
                        } {
                            Text (
                                style: LABEL,
                                font_size: theme::TEXT_CAPTION,
                                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                                text: ${ i18n::RING_MOVE_RIGHT }
                            )
                        }
                        View (
                            height: Dimension::px(26),
                            padding: Padding::hv_px(10, 0),
                            border_width: ${
                                if game.ring_swap_armed()
                                    && inspected_ring_index(&game).is_some_and(|s| game.selected_ring_slot() == Some(s as u8))
                                {
                                    1
                                } else {
                                    0
                                }
                            },
                            border_color: theme::COIN,
                            align: AlignItems::Center,
                            justify: JustifyContent::Center
                        ) [
                            Surface { skin: Skin::Quiet, accent: ColorToken::Secondary },
                            InteractionFeedback,
                        ] on Tap {
                            if let Some(s) = inspected_ring_index(&game) {
                                game.arm_ring_swap_at(s);
                            }
                        } {
                            Text (
                                style: LABEL,
                                font_size: theme::TEXT_CAPTION,
                                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                                text_color: ${
                                    if game.ring_swap_armed()
                                        && inspected_ring_index(&game).is_some_and(|s| game.selected_ring_slot() == Some(s as u8))
                                    {
                                        theme::COIN
                                    } else {
                                        ColorToken::OnSurface
                                    }
                                },
                                text: ${
                                    if game.ring_swap_armed()
                                        && inspected_ring_index(&game).is_some_and(|s| game.selected_ring_slot() == Some(s as u8))
                                    {
                                        i18n::RING_SWAP_ARMED
                                    } else {
                                        i18n::RING_SWAP_BTN
                                    }
                                }
                            )
                        }
                        View (
                            visible: ${ inspected_ring_index(&game).is_some_and(|s| ring_slot_can_unsafe_cast(&game, s)) },
                            height: Dimension::px(26),
                            padding: Padding::hv_px(10, 0),
                            align: AlignItems::Center,
                            justify: JustifyContent::Center
                        ) [
                            Surface { skin: Skin::Quiet, accent: ColorToken::Primary },
                            InteractionFeedback,
                        ] on Tap {
                            if let Some(s) = inspected_ring_index(&game) {
                                game.unsafe_cast_ring_slot(s);
                            }
                        } {
                            Text (
                                style: LABEL,
                                font_size: theme::TEXT_CAPTION,
                                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                                text_color: theme::COIN,
                                text: ${ inspected_ring_index(&game).map_or_else(String::new, |s| ring_slot_unsafe_cast_label(&game, s)) },
                                capacity: 48
                            )
                        }
                        View (
                            visible: ${ inspected_ring_index(&game).is_some_and(|s| ring_slot_can_sell(&game, s)) },
                            height: Dimension::px(26),
                            padding: Padding::hv_px(10, 0),
                            align: AlignItems::Center,
                            justify: JustifyContent::Center
                        ) [
                            Surface { skin: Skin::Quiet, accent: ColorToken::Error },
                            InteractionFeedback,
                        ] on Tap {
                            if let Some(s) = inspected_ring_index(&game) {
                                game.sell_ring_slot(s);
                                clear_shop_hover();
                            }
                        } {
                            Text (
                                style: LABEL,
                                font_size: theme::TEXT_CAPTION,
                                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                                text_color: ColorToken::Error,
                                text: ${ inspected_ring_index(&game).map_or_else(String::new, |s| ring_slot_sell_label(&game, s)) },
                                capacity: 32
                            )
                        }
                    }
                }
                Text (
                    width: Dimension::FULL,
                    style: CAPTION_START,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ${
                        inspected_ring_index(&game)
                            .map_or(ColorToken::OnSurfaceVariant, |s| ring_slot_signal_flow(&game, s).1)
                    },
                    text: ${
                        inspected_ring_index(&game)
                            .map_or_else(String::new, |s| ring_slot_signal_flow(&game, s).0)
                    },
                    capacity: 320
                )
            }

            // Mode 3: Owned Item Inspector & Explicit Melt / Sell Action Bar.
            Column (
                visible: ${ inspected_item_index(&game).is_some() },
                width: Dimension::FULL,
                padding: Padding {
                    top: Dimension::px(0),
                    right: Dimension::px(0),
                    bottom: Dimension::px(0),
                    left: Dimension::px(8),
                },
                row_gap: 5,
                column_gap: 5,
                align: AlignItems::Stretch
            ) {
                Row (
                    width: Dimension::FULL,
                    gap: theme::GAP_SM,
                    align: AlignItems::Center,
                    justify: JustifyContent::SpaceBetween
                ) {
                    Row (gap: theme::GAP_XS, align: AlignItems::Center) {
                        tier_pips (${ inspected_item_index(&game).map_or(1, |i| item_tier_at(&game, i)) })
                        Text (
                            style: LABEL,
                            font_size: theme::TEXT_BODY,
                            height: Dimension::px(line_box(theme::TEXT_BODY)),
                            text_color: ColorToken::OnSurface,
                            text: ${ inspected_item_index(&game).map_or_else(String::new, |i| item_header_at(&game, i)) },
                            capacity: 48
                        )
                    }
                    Row (gap: theme::GAP_XS, align: AlignItems::Center) {
                        View (
                            visible: ${ game.hud().debt_pct > 0 },
                            height: Dimension::px(26),
                            padding: Padding::hv_px(10, 0),
                            align: AlignItems::Center,
                            justify: JustifyContent::Center
                        ) [
                            Surface { skin: Skin::Quiet, accent: ColorToken::Secondary },
                            InteractionFeedback,
                        ] on Tap {
                            if let Some(i) = inspected_item_index(&game) {
                                game.melt_item_at(i);
                            }
                        } {
                            Text (
                                style: LABEL,
                                font_size: theme::TEXT_CAPTION,
                                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                                text_color: ColorToken::Secondary,
                                text: ${ inspected_item_index(&game).map_or_else(String::new, |i| item_melt_label_at(&game, i)) },
                                capacity: 40
                            )
                        }
                        View (
                            height: Dimension::px(26),
                            padding: Padding::hv_px(10, 0),
                            align: AlignItems::Center,
                            justify: JustifyContent::Center
                        ) [
                            Surface { skin: Skin::Quiet, accent: ColorToken::Error },
                            InteractionFeedback,
                        ] on Tap {
                            if let Some(i) = inspected_item_index(&game) {
                                game.sell_item_at(i);
                            }
                        } {
                            Text (
                                style: LABEL,
                                font_size: theme::TEXT_CAPTION,
                                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                                text_color: ColorToken::Error,
                                text: ${ inspected_item_index(&game).map_or_else(String::new, |i| item_sell_label_at(&game, i)) },
                                capacity: 32
                            )
                        }
                    }
                }
                Text (
                    width: Dimension::FULL,
                    style: CAPTION_START,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ColorToken::OnSurface,
                    text: ${ inspected_item_index(&game).map_or_else(String::new, |i| item_stats_line_at(&game, i)) },
                    capacity: 320
                )
            }

            // Mode 4: Workbench Service Inspector + 1-Click Execute button.
            Column (
                visible: ${ inspected_workbench(&game).is_some() },
                width: Dimension::FULL,
                padding: Padding {
                    top: Dimension::px(0),
                    right: Dimension::px(0),
                    bottom: Dimension::px(0),
                    left: Dimension::px(8),
                },
                row_gap: 5,
                column_gap: 5,
                align: AlignItems::Stretch
            ) {
                Row (
                    width: Dimension::FULL,
                    gap: theme::GAP_SM,
                    align: AlignItems::Center,
                    justify: JustifyContent::SpaceBetween
                ) {
                    Row (gap: theme::GAP_SM, align: AlignItems::Center) {
                        Text (
                            style: LABEL,
                            font_size: theme::TEXT_BODY,
                            height: Dimension::px(line_box(theme::TEXT_BODY)),
                            text_color: ColorToken::OnSurface,
                            text: ${ workbench_title(inspected_workbench(&game).unwrap_or(SHOP_FOCUS_BOX)) }
                        )
                        Text (
                            style: LABEL,
                            font_size: theme::TEXT_CAPTION,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text_color: ${ workbench_badge(&game, inspected_workbench(&game).unwrap_or(SHOP_FOCUS_BOX)).1 },
                            text: ${ workbench_badge(&game, inspected_workbench(&game).unwrap_or(SHOP_FOCUS_BOX)).0 },
                            capacity: 28
                        )
                    }
                    View (
                        visible: ${ inspected_workbench(&game).is_some_and(|wb| workbench_can_exec(&game, wb)) },
                        height: Dimension::px(26),
                        padding: Padding::hv_px(12, 0),
                        align: AlignItems::Center,
                        justify: JustifyContent::Center
                    ) [
                        Surface { skin: Skin::Secondary, accent: ColorToken::Primary },
                        InteractionFeedback,
                    ] on Tap {
                        if let Some(wb) = inspected_workbench(&game) {
                            execute_workbench(&game, wb);
                        }
                    } {
                        Text (
                            style: LABEL,
                            font_size: theme::TEXT_CAPTION,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text_color: theme::COIN,
                            text: ${ i18n::WB_EXEC_BTN }
                        )
                    }
                }
                Text (
                    width: Dimension::FULL,
                    style: CAPTION_START,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ColorToken::OnSurface,
                    text: ${ workbench_detail(&game, inspected_workbench(&game).unwrap_or(SHOP_FOCUS_BOX)) },
                    capacity: 320
                )
            }

            // Mode 5: Offer Card Full Unbroken Preview.
            Column (
                visible: ${ inspected_offer_index(&game).is_some() },
                width: Dimension::FULL,
                padding: Padding {
                    top: Dimension::px(0),
                    right: Dimension::px(0),
                    bottom: Dimension::px(0),
                    left: Dimension::px(8),
                },
                row_gap: 5,
                column_gap: 5,
                align: AlignItems::Stretch
            ) [IgnoreHitTest] {
                Row (
                    width: Dimension::FULL,
                    gap: theme::GAP_SM,
                    align: AlignItems::Center,
                    justify: JustifyContent::SpaceBetween
                ) {
                    Row (gap: theme::GAP_XS, align: AlignItems::Center) {
                        tier_pips (${
                            inspected_offer_index(&game)
                                .map_or(1, |i| offer_tier(game.offers()[i]))
                        })
                        Text (
                            style: LABEL,
                            font_size: theme::TEXT_BODY,
                            height: Dimension::px(line_box(theme::TEXT_BODY)),
                            text_color: ColorToken::OnSurface,
                            text: ${ inspected_offer_index(&game).map_or_else(String::new, |i| offer_inspect_title(&game, i)) },
                            capacity: 48
                        )
                        Text (
                            visible: ${ inspected_offer_index(&game).is_some_and(|i| !offer_set_badge(&game, i).0.is_empty()) },
                            style: CAPTION,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text_color: ${
                                inspected_offer_index(&game)
                                    .map_or(ColorToken::OnSurfaceVariant, |i| offer_set_badge(&game, i).1)
                            },
                            text: ${ inspected_offer_index(&game).map_or_else(String::new, |i| offer_set_badge(&game, i).0) },
                            capacity: 40
                        )
                        Text (
                            visible: ${ inspected_offer_index(&game).is_some_and(|i| !offer_meta_badge(&game, i).0.is_empty()) },
                            style: LABEL,
                            font_size: theme::TEXT_CAPTION,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text_color: ${
                                inspected_offer_index(&game)
                                    .map_or(ColorToken::OnSurfaceVariant, |i| offer_meta_badge(&game, i).1)
                            },
                            text: ${ inspected_offer_index(&game).map_or_else(String::new, |i| offer_meta_badge(&game, i).0) },
                            capacity: 40
                        )
                    }
                    Text (
                        style: LABEL,
                        font_size: theme::TEXT_CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: ${
                            inspected_offer_index(&game)
                                .map_or(ColorToken::OnSurfaceVariant, |i| offer_inspect_status(&game, i).1)
                        },
                        text: ${ inspected_offer_index(&game).map_or_else(String::new, |i| offer_inspect_status(&game, i).0) },
                        capacity: 32
                    )
                }
                Text (
                    width: Dimension::FULL,
                    style: CAPTION_START,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ColorToken::OnSurface,
                    text: ${ inspected_offer_index(&game).map_or_else(String::new, |i| offer_inspect_detail(&game, i)) },
                    capacity: 320
                )
            }

            // Mode 6: Classic Route Fork Preview.
            Column (
                visible: ${ inspected_fork_index(&game).is_some() },
                width: Dimension::FULL,
                padding: Padding {
                    top: Dimension::px(0),
                    right: Dimension::px(0),
                    bottom: Dimension::px(0),
                    left: Dimension::px(8),
                },
                row_gap: 5,
                column_gap: 5,
                align: AlignItems::Stretch
            ) [IgnoreHitTest] {
                Row (gap: theme::GAP_SM, align: AlignItems::Center) {
                    Text (
                        style: SECTION_LABEL,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text: ${ i18n::ROUTE_FORK_TITLE }
                    )
                    Text (
                        style: LABEL,
                        font_size: theme::TEXT_BODY,
                        height: Dimension::px(line_box(theme::TEXT_BODY)),
                        text_color: ${
                            inspected_fork_index(&game)
                                .map_or(ColorToken::Primary, |i| fork_meta(game.route_forks()[i]).2)
                        },
                        text: ${
                            inspected_fork_index(&game)
                                .map_or(i18n::FORK_SPRINT_NAME, |i| fork_meta(game.route_forks()[i]).0)
                        }
                    )
                }
                Text (
                    width: Dimension::FULL,
                    style: CAPTION_START,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ColorToken::OnSurface,
                    text: ${
                        inspected_fork_index(&game)
                            .map_or(i18n::FORK_SPRINT_DESC, |i| fork_meta(game.route_forks()[i]).1)
                    }
                )
            }

            // Mode 7: Tech Debt Threshold Breakdown.
            Column (
                visible: ${ active_inspect_target(&game) == InspectTarget::DebtGuide },
                width: Dimension::FULL,
                padding: Padding {
                    top: Dimension::px(0),
                    right: Dimension::px(0),
                    bottom: Dimension::px(0),
                    left: Dimension::px(8),
                },
                row_gap: 5,
                column_gap: 5,
                align: AlignItems::Stretch
            ) [IgnoreHitTest] {
                Row (gap: theme::GAP_SM, align: AlignItems::Center) {
                    Text (
                        style: LABEL,
                        font_size: theme::TEXT_BODY,
                        height: Dimension::px(line_box(theme::TEXT_BODY)),
                        text_color: ${ debt_tier_caption(game.hud().debt_pct).1 },
                        text: ${ i18n::SHOP_DEBT_GUIDE_TITLE }
                    )
                    Text (
                        style: CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: ColorToken::OnSurfaceVariant,
                        text: ${ format_args!("{}%", game.hud().debt_pct) },
                        capacity: 8
                    )
                }
                Text (
                    width: Dimension::FULL,
                    style: CAPTION_START,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ColorToken::OnSurface,
                    text: ${ i18n::SHOP_DEBT_GUIDE_DESC }
                )
            }
        }
    }
}

/// Dedicated, spacious 3-card self-explanatory Workbench strip (`工坊服务`, `66px` tall).
#[compose]
fn workbench_strip_wide(game: model!(Game)) -> Entity {
    ui! {
        Row (
            width: Dimension::FULL,
            height: Dimension::px(WORKBENCH_H_WIDE),
            gap: theme::GAP_XS,
            align: AlignItems::Center
        ) {
            Text (
                style: SECTION_LABEL,
                width: Dimension::px(SECTION_RAIL_W_WIDE),
                shrink: 0,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text: ${ i18n::SHOP_WORKBENCH_LABEL }
            )
            Row (
                grow: 1,
                min_width: 0,
                height: Dimension::FULL,
                gap: theme::GAP_SM,
                align: AlignItems::Stretch
            ) {
                workbench_card_wide (game.clone(), SHOP_FOCUS_BOX)
                workbench_card_wide (game.clone(), SHOP_FOCUS_DEBT)
                workbench_card_wide (game.clone(), SHOP_FOCUS_MERGE)
            }
        }
    }
}

#[compose]
fn workbench_card_wide(game: model!(Game), wb: u8) -> Entity {
    let accent = if wb == SHOP_FOCUS_DEBT {
        ColorToken::Secondary
    } else {
        theme::COIN
    };
    ui! {
        View (
            grow: 1,
            min_width: 0,
            height: Dimension::FULL,
            padding: Padding::hv_px(12, 9),
            border_width: ${
                if shop_hover().get() == Some(wb)
                    || (game.focus_index() == wb && game.input_mode() != InputMode::Touch)
                {
                    2
                } else {
                    1
                }
            },
            border_color: ${
                if shop_hover().get() == Some(wb)
                    || (game.focus_index() == wb && game.input_mode() != InputMode::Touch)
                {
                    accent
                } else if workbench_can_exec(&game, wb) {
                    theme::EDGE
                } else {
                    theme::EDGE_SOFT
                }
            }
        ) [
            ShopHoverTarget { focus: wb },
            Surface { skin: Skin::Quiet, accent },
            InteractionFeedback,
        ] on Tap { execute_workbench(&game, wb); } {
            View (
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::px(3),
                bg_color: ${
                    if workbench_can_exec(&game, wb) || shop_hover().get() == Some(wb) {
                        accent
                    } else {
                        theme::EDGE_SOFT
                    }
                }
            ) [IgnoreHitTest]
            View (
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL,
                visible: ${
                    (game.focus_index() == wb && game.input_mode() != InputMode::Touch)
                        || shop_hover().get() == Some(wb)
                }
            ) [
                Pulse { game: game.clone(), accent, period_ms: 1400 },
                IgnoreHitTest,
            ]
            Column (
                width: Dimension::FULL,
                height: Dimension::FULL,
                justify: JustifyContent::SpaceBetween,
                align: AlignItems::Stretch
            ) [IgnoreHitTest] {
                Row (
                    width: Dimension::FULL,
                    gap: theme::GAP_XS,
                    align: AlignItems::Center,
                    justify: JustifyContent::SpaceBetween
                ) {
                    Text (
                        style: LABEL,
                        font_size: theme::TEXT_BODY,
                        height: Dimension::px(line_box(theme::TEXT_BODY)),
                        text_color: ${
                            if workbench_can_exec(&game, wb) {
                                ColorToken::OnSurface
                            } else {
                                ColorToken::OnSurfaceVariant
                            }
                        },
                        text: ${ workbench_title(wb) }
                    )
                    Text (
                        style: LABEL,
                        font_size: theme::TEXT_CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: ${ workbench_badge(&game, wb).1 },
                        text: ${ workbench_badge(&game, wb).0 },
                        capacity: 24
                    )
                }
                Text (
                    width: Dimension::FULL,
                    style: CAPTION_START,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ${ workbench_subline(&game, wb).1 },
                    text: ${ workbench_subline(&game, wb).0 },
                    capacity: 64
                )
            }
        }
    }
}

/// Compact/mobile paged Owned Items strip (4 items per page + page arrows).
#[compose]
fn owned_items_strip_compact(game: model!(Game)) -> Entity {
    ui! {
        Row (
            visible: ${ item_count(&game) > 0 },
            width: Dimension::FULL,
            gap: theme::GAP_XS,
            align: AlignItems::Center
        ) {
            Text (
                style: SECTION_LABEL,
                shrink: 0,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text: ${ i18n::ITEM }
            )
            Row (grow: 1, min_width: 0, gap: theme::GAP_XS, align: AlignItems::Center) {
                walk ${ 0..ITEMS_PER_PAGE_COMPACT } with slot by slot {
                    owned_item_chip_compact (game.clone(), slot)
                }
            }
            Row (
                visible: ${ item_page_count(&game, ITEMS_PER_PAGE_COMPACT) > 1 },
                shrink: 0,
                gap: 2,
                align: AlignItems::Center
            ) {
                View (
                    width: Dimension::px(20),
                    height: Dimension::px(CHIP_H_COMPACT),
                    align: AlignItems::Center,
                    justify: JustifyContent::Center
                ) [
                    Surface { skin: Skin::Quiet, accent: ColorToken::Primary },
                    InteractionFeedback,
                ] on Tap { game.step_item_page(-1, ITEMS_PER_PAGE_COMPACT); } {
                    Text (style: LABEL, font_size: theme::TEXT_CAPTION, height: Dimension::px(line_box(theme::TEXT_CAPTION)), text: "<")
                }
                View (
                    width: Dimension::px(20),
                    height: Dimension::px(CHIP_H_COMPACT),
                    align: AlignItems::Center,
                    justify: JustifyContent::Center
                ) [
                    Surface { skin: Skin::Quiet, accent: ColorToken::Primary },
                    InteractionFeedback,
                ] on Tap { game.step_item_page(1, ITEMS_PER_PAGE_COMPACT); } {
                    Text (style: LABEL, font_size: theme::TEXT_CAPTION, height: Dimension::px(line_box(theme::TEXT_CAPTION)), text: ">")
                }
            }
        }
    }
}

#[compose]
fn owned_item_chip_compact(game: model!(Game), slot: usize) -> Entity {
    ui! {
        View (
            visible: ${ visible_item_index(&game, slot, ITEMS_PER_PAGE_COMPACT).is_some() },
            grow: 1,
            min_width: 0,
            height: Dimension::px(CHIP_H_COMPACT),
            padding: (Dimension::px(6), Dimension::px(0)),
            align: AlignItems::Center,
            justify: JustifyContent::Center,
            border_width: 1,
            border_color: ${
                if let Some(i) = visible_item_index(&game, slot, ITEMS_PER_PAGE_COMPACT) {
                    if game.selected_item_index() == Some(i as u8) {
                        theme::COIN
                    } else {
                        theme::tier(item_tier_at(&game, i))
                    }
                } else {
                    theme::EDGE_SOFT
                }
            }
        ) [
            Surface { skin: Skin::Quiet, accent: ColorToken::Primary },
            InteractionFeedback,
        ] on Tap {
            if let Some(i) = visible_item_index(&game, slot, ITEMS_PER_PAGE_COMPACT) {
                game.select_owned_item(i);
            }
        } {
            Text (
                style: CARD_NAME,
                font_size: theme::TEXT_CAPTION,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text_color: ColorToken::OnSurface,
                text: ${
                    if let Some(i) = visible_item_index(&game, slot, ITEMS_PER_PAGE_COMPACT) {
                        game.items()
                            .get(i)
                            .map(|it| i18n::phrase(it.def().def().name))
                            .unwrap_or(i18n::EMPTY_SLOT)
                    } else {
                        i18n::EMPTY_SLOT
                    }
                }
            )
        }
    }
}

/// Compact/mobile Owned Item Inspector (used inside compact Tab 1).
#[compose]
fn owned_item_inspector_compact(game: model!(Game)) -> Entity {
    ui! {
        Column (
            visible: ${ game.selected_item_index().is_some_and(|i| usize::from(i) < item_count(&game)) },
            width: Dimension::FULL,
            padding: (Dimension::px(10), Dimension::px(6)),
            row_gap: 4,
            column_gap: 4,
            align: AlignItems::Stretch
        ) [
            Surface { skin: Skin::Well, accent: ColorToken::Primary },
        ] {
            Row (
                width: Dimension::FULL,
                gap: theme::GAP_SM,
                align: AlignItems::Center,
                justify: JustifyContent::SpaceBetween
            ) {
                Row (gap: theme::GAP_XS, align: AlignItems::Center) {
                    tier_pips (${
                        game.selected_item_index()
                            .map_or(1, |i| item_tier_at(&game, usize::from(i)))
                    })
                    Text (
                        style: LABEL,
                        font_size: theme::TEXT_CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: ColorToken::OnSurface,
                        text: ${
                            game.selected_item_index()
                                .map_or_else(String::new, |i| item_header_at(&game, usize::from(i)))
                        },
                        capacity: 44
                    )
                }
                Row (gap: theme::GAP_XS, align: AlignItems::Center) {
                    View (
                        visible: ${ game.hud().debt_pct > 0 },
                        height: Dimension::px(22),
                        padding: (Dimension::px(8), Dimension::px(0)),
                        align: AlignItems::Center,
                        justify: JustifyContent::Center
                    ) [
                        Surface { skin: Skin::Quiet, accent: ColorToken::Secondary },
                        InteractionFeedback,
                    ] on Tap { game.melt_selected_item(); } {
                        Text (
                            style: LABEL,
                            font_size: theme::TEXT_CAPTION,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text_color: ColorToken::Secondary,
                            text: ${
                                game.selected_item_index()
                                    .map_or_else(String::new, |i| item_melt_label_at(&game, usize::from(i)))
                            },
                            capacity: 40
                        )
                    }
                    View (
                        height: Dimension::px(22),
                        padding: (Dimension::px(8), Dimension::px(0)),
                        align: AlignItems::Center,
                        justify: JustifyContent::Center
                    ) [
                        Surface { skin: Skin::Quiet, accent: ColorToken::Error },
                        InteractionFeedback,
                    ] on Tap { game.sell_selected_item(); } {
                        Text (
                            style: LABEL,
                            font_size: theme::TEXT_CAPTION,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text_color: ColorToken::Error,
                            text: ${
                                game.selected_item_index()
                                    .map_or_else(String::new, |i| item_sell_label_at(&game, usize::from(i)))
                            },
                            capacity: 32
                        )
                    }
                }
            }
            Text (
                width: Dimension::FULL,
                style: CAPTION,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text_color: ColorToken::OnSurface,
                text: ${
                    game.selected_item_index()
                        .map_or_else(String::new, |i| item_stats_line_at(&game, usize::from(i)))
                },
                capacity: 320
            )
        }
    }
}

/// The purse: the materials figure in coin colour.
#[compose]
fn purse(game: model!(Game)) -> Entity {
    ui! {
        Text (
            style: FIGURE,
            text_color: theme::COIN,
            font_size: @width { pick(width, theme::TEXT_CAPTION, theme::TEXT_HEADLINE) },
            height: @width { Dimension::px(line_box(pick(width, theme::TEXT_CAPTION, theme::TEXT_HEADLINE))) },
            text: ${ format_args!("{} {}", i18n::MATERIALS.get(), game.hud().materials) },
            capacity: 48
        )
    }
}

#[compose]
fn offer_card(game: model!(Game), index: usize) -> Entity {
    let focus_slot = index as u8;
    ui! {
        View (
            width: @width { card_width(width, pick(width, COMPACT_COLS, WIDE_COLS)) },
            min_width: 0,
            height: @width { Dimension::px(pick(width, CARD_H_COMPACT, CARD_H_WIDE)) },
            translate_y: ${ Fixed::from_int(DEAL_RISE) * (Fixed::ONE - deal_progress(&game, index)) },
            scale_x: ${ deal_scale(&game, index) },
            scale_y: ${ deal_scale(&game, index) }
        ) [
            ShopHoverTarget { focus: focus_slot },
            CardSlot { slot: index as u8, live: shop_live },
            CardEntry { slot: index as u8, resolve: offer_slot },
        ] {
            // Only the background varies by tier, lock and sold state.
            // Keep one title, price and pair of hit targets per offer.
            View (
                visible: ${ game.offers()[index].sold },
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL
            ) [
                Surface { skin: Skin::CardMuted, accent: ColorToken::Primary },
                IgnoreHitTest,
            ]
            View (
                visible: ${ !game.offers()[index].sold && game.offers()[index].locked },
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL
            ) [
                Surface { skin: Skin::Card, accent: ColorToken::Primary },
                IgnoreHitTest,
            ]
            View (
                visible: ${ !game.offers()[index].sold && !game.offers()[index].locked && offer_tier(game.offers()[index]) <= 1 },
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL
            ) [
                Surface { skin: Skin::Rarity, accent: theme::TIER[0] },
                IgnoreHitTest,
            ]
            View (
                visible: ${ !game.offers()[index].sold && !game.offers()[index].locked && offer_tier(game.offers()[index]) == 2 },
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL
            ) [
                Surface { skin: Skin::Rarity, accent: theme::TIER[1] },
                IgnoreHitTest,
            ]
            View (
                visible: ${ !game.offers()[index].sold && !game.offers()[index].locked && offer_tier(game.offers()[index]) == 3 },
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL
            ) [
                Surface { skin: Skin::Rarity, accent: theme::TIER[2] },
                IgnoreHitTest,
            ]
            View (
                visible: ${ !game.offers()[index].sold && !game.offers()[index].locked && offer_tier(game.offers()[index]) >= 4 },
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL
            ) [
                Surface { skin: Skin::Rarity, accent: theme::TIER[3] },
                IgnoreHitTest,
            ]
            offer_body (game.clone(), index)
            View (
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL,
                visible: ${
                    (game.focus_index() == focus_slot && game.input_mode() != InputMode::Touch)
                        || shop_hover().get() == Some(focus_slot)
                }
            ) [
                Pulse { game: game.clone(), accent: ColorToken::Primary, period_ms: 1800 },
                IgnoreHitTest,
            ]
            card_model_wide (
                game.clone(), index as u8, Some(offer_slot), SLOT_WIDE, SLOT_LEFT_WIDE,
                (CARD_H_WIDE - SLOT_WIDE) / 2
            )
            card_model_compact (
                game.clone(), index as u8, Some(offer_slot), SLOT_COMPACT, SLOT_LEFT_COMPACT,
                (CARD_H_COMPACT - SLOT_COMPACT) / 2
            )
        }
    }
}

#[compose]
fn offer_body(game: model!(Game), index: usize) -> Entity {
    let lock_prompt = PromptKind::Lock;
    ui! {
        Column (
            width: Dimension::FULL,
            height: Dimension::FULL,
            padding: @width { card_padding(width) },
            row_gap: @width { gap(width, theme::GAP_XS, 5) },
            column_gap: @width { gap(width, theme::GAP_XS, 5) },
            align: AlignItems::Stretch
        ) {
            // Top bar: Tier pips + TechIcon + 3-Piece Set Tag progress + keyboard digit cap.
            Row (
                width: Dimension::FULL,
                align: AlignItems::Center,
                justify: JustifyContent::SpaceBetween,
                visible: @width { !is_compact(width) }
            ) {
                Row (gap: theme::GAP_XS, align: AlignItems::Center) {
                    tier_pips (${ offer_tier(game.offers()[index]) })
                    View (
                        visible: ${ offer_has_tech_icon(game.offers()[index]) },
                        width: Dimension::px(16),
                        height: Dimension::px(16),
                        shrink: 0
                    ) [
                        TechIcon {
                            game: game.clone(),
                            slot: index,
                            resolve: offer_tech_icon,
                        },
                        IgnoreHitTest,
                    ]
                    Text (
                        visible: ${ !game.offers()[index].sold },
                        style: CARD_NAME,
                        font_size: theme::TEXT_CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: ${ offer_set_badge(&game, index).1 },
                        text: ${ offer_set_badge(&game, index).0 },
                        capacity: 48
                    )
                }
                View (visible: ${ game.input_mode() == InputMode::Keyboard }) {
                    digit_cap (index as u8 + 1)
                }
            }
            // The title may ellipsize, but never push the price out of its row.
            Row (
                width: Dimension::FULL,
                shrink: 0,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                gap: theme::GAP_XS,
                align: AlignItems::Center,
                visible: @width { is_compact(width) }
            ) {
                Text (
                    grow: 1,
                    min_width: 0,
                    style: CARD_NAME,
                    font_size: theme::TEXT_CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text: ${ offer_phrase(game.offers()[index]) }
                )
                price (game.clone(), index)
            }
            Text (
                style: CARD_NAME,
                font_size: theme::TEXT_BODY,
                height: Dimension::px(line_box(theme::TEXT_BODY)),
                visible: @width { !is_compact(width) },
                text: ${ offer_phrase(game.offers()[index]) }
            )
            // Deterministic Auto-Merge / Middleware Scope / Active Charge badge!
            View (visible: @width { !is_compact(width) }) {
                Text (
                    visible: ${ !offer_meta_badge(&game, index).0.is_empty() },
                    style: LABEL,
                    font_size: theme::TEXT_CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ${ offer_meta_badge(&game, index).1 },
                    text: ${ offer_meta_badge(&game, index).0 },
                    capacity: 40
                )
            }
            Text (
                style: OFFER_NOTE_3LINE,
                visible: @width { !is_compact(width) },
                height: Dimension::px(line_box(theme::TEXT_CAPTION) * 3),
                text: ${ offer_note(game.offers()[index]) }
            )
            Column (width: Dimension::FULL, visible: @width { !is_compact(width) }) {
                walk ${ 0..GRANT_ROWS } with row by row {
                    grant_row (game.clone(), index, row)
                }
            }
            Row (
                width: Dimension::FULL,
                justify: JustifyContent::Center,
                visible: @width { !is_compact(width) }
            ) {
                price (game.clone(), index)
            }
            View (grow: 1, visible: @width { !is_compact(width) })
            Row (width: Dimension::FULL, gap: theme::GAP_XS, align: AlignItems::Center, shrink: 0) {
                View (
                    grow: 1,
                    min_width: 0,
                    height: @width { Dimension::px(pick(width, ACTION_H_COMPACT, ACTION_H_WIDE)) },
                    align: AlignItems::Center,
                    justify: JustifyContent::Center
                ) [
                    Surface { skin: Skin::Quiet, accent: ColorToken::Primary },
                    InteractionFeedback,
                ] on Tap { game.smart_buy(index); } {
                    Text (
                        style: OFFER_ACTION,
                        font_size: theme::TEXT_CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: ${
                            let o = game.offers()[index];
                            if !o.sold && game.hud().materials < o.price && game.hud().debt_pct < 100 {
                                ColorToken::Error
                            } else {
                                ColorToken::OnSurface
                            }
                        },
                        text: ${
                            let o = game.offers()[index];
                            if o.sold {
                                i18n::SOLD.get().to_string()
                            } else if game.hud().materials < o.price && game.hud().debt_pct < 100 {
                                let dc = offer_mitigated_debt_cost(&game, o);
                                format!("{}+{}%", i18n::FORCE_SHIP.get(), dc)
                            } else {
                                i18n::BUY.get().to_string()
                            }
                        },
                        capacity: 32
                    )
                }
                View (
                    grow: 1,
                    min_width: 0,
                    height: @width { Dimension::px(pick(width, ACTION_H_COMPACT, ACTION_H_WIDE)) }
                ) {
                    View (
                        visible: ${ game.offers()[index].locked },
                        width: Dimension::FULL,
                        height: Dimension::FULL
                    ) {
                        View (
                            visible: @width { !is_compact(width) },
                            width: Dimension::FULL,
                            height: Dimension::FULL,
                            align: AlignItems::Center,
                            justify: JustifyContent::Center
                        ) [
                            Surface { skin: Skin::Quiet, accent: ColorToken::Primary },
                            Glint { game: game.clone(), period_ms: GLINT_MS },
                            InteractionFeedback,
                        ] on Tap { game.toggle_lock(index); } {
                            Row (gap: 4, align: AlignItems::Center) {
                                Text (
                                    style: OFFER_ACTION,
                                    font_size: theme::TEXT_CAPTION,
                                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                                    text: ${ i18n::LOCKED }
                                )
                                View (visible: ${ game.focus_index() == index as u8 && game.input_mode() != InputMode::Touch }) {
                                    prompt_cap (game.clone(), lock_prompt)
                                }
                            }
                        }
                        View (
                            visible: @width { is_compact(width) },
                            width: Dimension::FULL,
                            height: Dimension::FULL,
                            align: AlignItems::Center,
                            justify: JustifyContent::Center
                        ) [
                            Surface { skin: Skin::Quiet, accent: ColorToken::Primary },
                            InteractionFeedback,
                        ] on Tap { game.toggle_lock(index); } {
                            Text (
                                style: OFFER_ACTION,
                                font_size: theme::TEXT_CAPTION,
                                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                                text: ${ i18n::LOCKED }
                            )
                        }
                    }
                    View (
                        visible: ${ !game.offers()[index].locked },
                        width: Dimension::FULL,
                        height: Dimension::FULL,
                        align: AlignItems::Center,
                        justify: JustifyContent::Center
                    ) [
                        Surface { skin: Skin::Quiet, accent: ColorToken::Primary },
                        InteractionFeedback,
                    ] on Tap { game.toggle_lock(index); } {
                        Row (gap: 4, align: AlignItems::Center) {
                            Text (
                                style: OFFER_ACTION,
                                font_size: theme::TEXT_CAPTION,
                                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                                text: ${ i18n::LOCK }
                            )
                            View (visible: @width { !is_compact(width) }) {
                                View (visible: ${ game.focus_index() == index as u8 && game.input_mode() != InputMode::Touch }) {
                                    prompt_cap (game.clone(), lock_prompt)
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Properly signed, percentage-suffixed, green/red colored offer grant row.
#[compose]
fn grant_row(game: model!(Game), index: usize, row: usize) -> Entity {
    ui! {
        Row (
            width: Dimension::FULL,
            align: AlignItems::Center,
            visible: ${ offer_grant(game.offers()[index], row).is_some() }
        ) {
            Text (
                style: STAT_LABEL,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text: ${ i18n::phrase(offer_grant_stat(game.offers()[index], row).meta().name) }
            )
            Text (
                style: STAT_VALUE,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text_color: ${
                    let offer = game.offers()[index];
                    if matches!(offer.kind, OfferKind::Item(_, _)) {
                        let v = offer_grant_value(offer, row);
                        if v > 0 { ColorToken::Success } else if v < 0 { ColorToken::Error } else { ColorToken::OnSurface }
                    } else {
                        ColorToken::OnSurface
                    }
                },
                text: ${
                    let offer = game.offers()[index];
                    let stat = offer_grant_stat(offer, row);
                    let val = offer_grant_value(offer, row);
                    if matches!(offer.kind, OfferKind::Item(_, _)) {
                        let pct = if stat.meta().percent { "%" } else { "" };
                        format!("{val:+}{pct}")
                    } else {
                        format!("{val}")
                    }
                },
                capacity: 10
            )
        }
    }
}

#[compose]
fn price(game: model!(Game), index: usize) -> Entity {
    ui! {
        Text (
            style: LABEL,
            shrink: 0,
            font_size: @width { pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY) },
            height: @width { Dimension::px(line_box(pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY))) },
            text_color: ${
                if game.offers()[index].sold { theme::EDGE }
                else if game.offers()[index].price == 0 { ColorToken::Success }
                else if game.hud().materials < game.offers()[index].price { ColorToken::Error }
                else { theme::COIN }
            },
            text: ${
                let o = game.offers()[index];
                if !o.sold && o.price == 0 {
                    i18n::FREE_PRICE.get().to_string()
                } else {
                    format!("{}", o.price)
                }
            },
            capacity: 12
        )
    }
}

#[compose]
fn reroll_button(game: model!(Game)) -> Entity {
    ui! {
        View (
            width: Dimension::FULL,
            height: Dimension::FULL
        ) {
            View (
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL,
                visible: ${ game.focus_index() == 4 && game.input_mode() != InputMode::Touch }
            ) [
                Pulse { game: game.clone(), accent: ColorToken::Primary, period_ms: 1800 },
                IgnoreHitTest,
            ]
            View (
                visible: ${ game.hud().materials >= game.reroll_cost() },
                width: Dimension::FULL,
                height: Dimension::FULL,
                align: AlignItems::Center,
                justify: JustifyContent::Center
            ) [
                Surface { skin: Skin::Secondary, accent: ColorToken::Primary },
                InteractionFeedback,
            ] on Tap { game.smart_reroll(); } {
                reroll_label (game.clone())
            }
            View (
                visible: ${ game.hud().materials < game.reroll_cost() },
                width: Dimension::FULL,
                height: Dimension::FULL,
                align: AlignItems::Center,
                justify: JustifyContent::Center
            ) [
                Surface { skin: Skin::Quiet, accent: ColorToken::Error },
                InteractionFeedback,
            ] on Tap { game.smart_reroll(); } {
                reroll_label (game.clone())
            }
        }
    }
}

/// Tab 1 bottom-left button (`< 返回货架`) replacing Reroll so `R` stays dedicated to Cast/Melt.
#[compose]
fn back_to_market_button(game: model!(Game)) -> Entity {
    ui! {
        View (
            width: Dimension::FULL,
            height: Dimension::FULL,
            align: AlignItems::Center,
            justify: JustifyContent::Center
        ) [
            Surface { skin: Skin::Secondary, accent: ColorToken::Primary },
            InteractionFeedback,
        ] on Tap { game.switch_shop_tab(0); } {
            View (
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL,
                visible: ${ game.focus_index() == 4 && game.input_mode() != InputMode::Touch }
            ) [
                Pulse { game: game.clone(), accent: ColorToken::Primary, period_ms: 1800 },
                IgnoreHitTest,
            ]
            Row (gap: theme::GAP_SM, align: AlignItems::Center) {
                Text (
                    style: LABEL,
                    font_size: @width { pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY) },
                    height: @width { Dimension::px(line_box(pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY))) },
                    text: ${ i18n::SHOP_BACK_MARKET }
                )
                View (
                    visible: @width { !is_compact(width) }
                ) [IgnoreHitTest] {
                    View (
                        visible: ${ game.input_mode() != InputMode::Touch },
                        height: Dimension::px(18),
                        padding: Padding::hv_px(6, 0),
                        align: AlignItems::Center,
                        justify: JustifyContent::Center
                    ) [
                        Surface { skin: Skin::Quiet, accent: ColorToken::Primary },
                    ] {
                        Text (
                            style: LABEL,
                            font_size: theme::TEXT_CAPTION,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text_color: ColorToken::OnSurface,
                            text: ${ if game.input_mode() == InputMode::Gamepad { "B" } else { "Tab" } }
                        )
                    }
                }
            }
        }
    }
}

#[compose]
fn reroll_label(game: model!(Game)) -> Entity {
    ui! {
        Row (gap: theme::GAP_SM, align: AlignItems::Center) {
            Text (
                style: LABEL,
                font_size: @width { pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY) },
                height: @width { Dimension::px(line_box(pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY))) },
                text: ${
                    if game.hud().materials < game.reroll_cost() && game.hud().debt_pct < 100 {
                        i18n::OVERDRAFT_REROLL
                    } else {
                        i18n::REROLL
                    }
                }
            )
            Text (
                style: LABEL,
                font_size: @width { pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY) },
                height: @width { Dimension::px(line_box(pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY))) },
                text_color: ${
                    if game.reroll_cost() == 0 {
                        ColorToken::Success
                    } else if game.hud().materials < game.reroll_cost() {
                        ColorToken::Error
                    } else {
                        theme::COIN
                    }
                },
                text: ${
                    let _ = game.revision();
                    if game.reroll_cost() == 0 {
                        i18n::FREE_PRICE.get().to_string()
                    } else if game.hud().materials < game.reroll_cost() && game.hud().debt_pct < 100 {
                        let dc = game.read(|g| g.sim.preview_tech_debt(10, true));
                        format!("+{dc}%")
                    } else {
                        format!("{}", game.reroll_cost())
                    }
                },
                capacity: 12
            )
            View (visible: @width { !is_compact(width) }) {
                prompt_cap (game.clone(), PROMPT_REROLL)
            }
        }
    }
}

#[compose]
fn next_wave_button(game: model!(Game)) -> Entity {
    ui! {
        View (
            width: @width { Dimension::px(pick(width, NEXT_W_COMPACT, FOOT_W_WIDE)) },
            height: @width { Dimension::px(pick(width, FOOT_H_COMPACT, theme::CONTROL_H)) },
            align: AlignItems::Center,
            justify: JustifyContent::Center
        ) [
            Surface { skin: Skin::Primary, accent: ColorToken::Primary },
            Glint { game: game.clone(), period_ms: GLINT_MS },
            InteractionFeedback,
        ] on Tap { game.next_wave(); } {
            View (
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL,
                visible: ${ game.focus_index() == 5 || game.input_mode() == InputMode::Touch }
            ) [
                Pulse { game: game.clone(), accent: ColorToken::Primary, period_ms: PULSE_MS },
                IgnoreHitTest,
            ]
            Row (width: Dimension::FULL, height: Dimension::FULL, align: AlignItems::Center) {
                // A matching left spacer centres the caption on desktop. Compact
                // cards need that space for the full "Back to Floor" label.
                View (
                    visible: @width { !is_compact(width) },
                    width: Dimension::px(CAP_SLOT_W),
                    height: Dimension::px(1)
                )
                Text (
                    grow: 1,
                    min_width: 0,
                    style: LABEL,
                    font_size: @width { pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY) },
                    height: @width { Dimension::px(line_box(pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY))) },
                    text_color: ColorToken::OnPrimary,
                    text: ${ if game.hud().tower_active { i18n::RESUME_FLOOR } else { i18n::NEXT_WAVE } }
                )
                View (
                    width: Dimension::px(CAP_SLOT_W),
                    height: Dimension::px(20),
                    align: AlignItems::Center,
                    justify: JustifyContent::Center,
                    visible: ${ game.input_mode() == InputMode::Keyboard || (game.input_mode() == InputMode::Gamepad && game.focus_index() == 5) }
                ) {
                    prompt_cap_on_primary (game.clone(), PROMPT_CONFIRM)
                }
            }
        }
    }
}

fn deal_progress(game: &GameHandle, slot: usize) -> Fixed {
    let since = game
        .clock_ms()
        .saturating_sub(game.phase_ms().max(game.reroll_ms()))
        .saturating_sub(slot as u64 * STAGGER_MS);
    let t = Fixed::from_ratio(since.min(u64::from(DEAL_MS)) as i32, DEAL_MS as i32);
    let inv = Fixed::ONE - t;
    Fixed::ONE - inv * inv
}

fn deal_scale(game: &GameHandle, slot: usize) -> Fixed {
    Fixed::ONE - (Fixed::ONE - deal_progress(game, slot)) * Fixed::from_ratio(14, 100)
}

fn fork_meta(kind: RouteForkKind) -> (Phrase, Phrase, ColorToken) {
    match kind {
        RouteForkKind::StandardSprint => (
            i18n::FORK_SPRINT_NAME,
            i18n::FORK_SPRINT_DESC,
            ColorToken::Primary,
        ),
        RouteForkKind::EliteBounty => (
            i18n::FORK_BOUNTY_NAME,
            i18n::FORK_BOUNTY_DESC,
            ColorToken::Error,
        ),
        RouteForkKind::PantryIncident => (
            i18n::FORK_PANTRY_NAME,
            i18n::FORK_PANTRY_DESC,
            ColorToken::Secondary,
        ),
        RouteForkKind::CapitalGamble => (
            i18n::FORK_GAMBLE_NAME,
            i18n::FORK_GAMBLE_DESC,
            ColorToken::Tertiary,
        ),
        RouteForkKind::ServerAnomaly => (
            i18n::FORK_SERVER_NAME,
            i18n::FORK_SERVER_DESC,
            theme::METER_SHIELD,
        ),
        RouteForkKind::DoubleTrouble => {
            (i18n::FORK_DOUBLE_NAME, i18n::FORK_DOUBLE_DESC, theme::COIN)
        }
    }
}

#[compose]
fn route_fork_strip_compact(game: model!(Game)) -> Entity {
    ui! {
        Row (
            visible: ${ !game.hud().tower_active && game.hud().wave >= 2 && game.hud().wave < 20 },
            width: Dimension::FULL,
            height: Dimension::px(22),
            gap: theme::GAP_XS,
            align: AlignItems::Stretch
        ) {
            walk ${ 0..3usize } with idx by idx {
                route_fork_card (game.clone(), idx)
            }
        }
    }
}

#[compose]
fn route_fork_card(game: model!(Game), idx: usize) -> Entity {
    let focus_slot = SHOP_FOCUS_FORK_BASE + idx as u8;
    ui! {
        View (
            grow: 1,
            min_width: 0,
            height: Dimension::FULL,
            padding: @width { pad(width, 3, 8) },
            align: AlignItems::Center,
            justify: JustifyContent::Center
        ) [
            ShopHoverTarget { focus: focus_slot },
            Surface { skin: Skin::Quiet, accent: ColorToken::Primary },
            InteractionFeedback,
        ] on Tap { game.select_route_fork(idx); } {
            View (
                visible: ${ usize::from(game.selected_fork()) == idx },
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL
            ) [
                Surface { skin: Skin::Secondary, accent: ColorToken::Secondary },
                IgnoreHitTest,
            ]
            View (
                visible: ${
                    (game.focus_index() == focus_slot && game.input_mode() != InputMode::Touch)
                        || shop_hover().get() == Some(focus_slot)
                },
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL
            ) [
                Pulse { game: game.clone(), accent: ColorToken::Primary, period_ms: 1400 },
                IgnoreHitTest,
            ]
            Column (
                width: Dimension::FULL,
                align: AlignItems::Center,
                justify: JustifyContent::Center,
                row_gap: 2,
                column_gap: 2
            ) [IgnoreHitTest] {
                Text (
                    style: CARD_NAME,
                    font_size: @width { pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY) },
                    height: @width { Dimension::px(line_box(pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY))) },
                    text_color: ${
                        if usize::from(game.selected_fork()) == idx {
                            fork_meta(game.route_forks()[idx]).2
                        } else {
                            ColorToken::OnSurfaceVariant
                        }
                    },
                    text: ${ fork_meta(game.route_forks()[idx]).0 }
                )
                Text (
                    visible: @width { !is_compact(width) },
                    style: CARD_NOTE,
                    font_size: theme::TEXT_CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text: ${ fork_meta(game.route_forks()[idx]).1 }
                )
            }
        }
    }
}
