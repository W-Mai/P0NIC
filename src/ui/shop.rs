//! Shop overlay: four offers (buy / Force Ship / lock), Workbench (Blind Box,
//! Debt Refactor, deterministic 3->1 Synth), full-width 6-Ring Execution
//! Circuit, paged Owned Items with safe Select-to-Inspect + explicit Sell/Melt,
//! Classic Route Forks, Reroll, and Next Wave.

use mirui::core::i18n::Phrase;
use mirui::core::model::ModelHandle;
use mirui::prelude::*;
use mirui::ui::widgets::Text;
use mirui::ui::{IgnoreHitTest, InteractionFeedback};

use crate::audio;
use crate::data::{MiddlewareScope, item_transform_tag};
use crate::i18n::{self, Lang};
use crate::input::InputMode;
use crate::model::{Game, GameHandle, OfferView, Screen};
use crate::sim::shop::{debt_cost_for_tier, offer_effective_tier, offer_transform_tag};
use crate::sim::{OfferKind, Phase, RouteForkKind};
use crate::theme;
use crate::ui::circuit::execution_ring_strip;
use crate::ui::live::{Glint, Pulse};
use crate::ui::surface::{Skin, Surface};
use crate::ui::widgets::{
    CAPTION, CARD_NAME, CARD_NOTE, DIM, FIGURE, LABEL, PROMPT_CONFIRM, PROMPT_REROLL, PromptKind,
    SECTION_LABEL, STAT_LABEL, STAT_VALUE, TITLE, TechIcon, card_width, digit_cap, gap, is_compact,
    item_mod, line_box, offer_grant, offer_grant_stat, offer_grant_value, offer_note, offer_phrase,
    offer_tier, pad, pick, prompt_cap, prompt_cap_on_primary, tier_pips, title_size,
};
use crate::view::menu::{CardEntry, CardSlot, SlotEntryData, card_model_compact, card_model_wide};
use crate::view::models::EntryKind;

/// Focus index constants shared with `model.rs` for full keyboard/gamepad shop control.
pub const SHOP_FOCUS_ITEM_BASE: u8 = 20;
pub const SHOP_FOCUS_BOX: u8 = 30;
pub const SHOP_FOCUS_DEBT: u8 = 31;
pub const SHOP_FOCUS_MERGE: u8 = 32;
pub const SHOP_FOCUS_FORK_BASE: u8 = 40;

/// Panel width on a desktop viewport, padding included.
const PANEL_W_WIDE: i32 = 1080;
/// Offer cards per row, at both sizes.
const PER_ROW: i32 = 4;
const CARD_H_COMPACT: i32 = 46;
const CARD_H_WIDE: i32 = 204;
const GRANT_ROWS: usize = 3;
const ACTION_H_COMPACT: i32 = 18;
/// Paged owned items per page (desktop shows 8 in one clean full-width row; compact shows 4).
pub const ITEMS_PER_PAGE_WIDE: usize = 8;
pub const ITEMS_PER_PAGE_COMPACT: usize = 4;
const CHIP_H_COMPACT: i32 = 20;
const REROLL_W_COMPACT: i32 = 100;
const NEXT_W_COMPACT: i32 = 160;
const FOOT_W_WIDE: i32 = 220;
const FOOT_H_COMPACT: i32 = 24;
const CAP_SLOT_W: i32 = 46;
const SLOT_WIDE: i32 = 60;
const SLOT_COMPACT: i32 = 24;
const SLOT_LEFT_WIDE: i32 = 6;
const SLOT_LEFT_COMPACT: i32 = 3;
const TEXT_LEFT_WIDE: i32 = SLOT_LEFT_WIDE + SLOT_WIDE + 6;
const TEXT_LEFT_COMPACT: i32 = SLOT_LEFT_COMPACT + SLOT_COMPACT + 3;

const STAGGER_MS: u64 = 40;
const DEAL_MS: u32 = 300;
const DEAL_RISE: i32 = 4;
const PULSE_MS: u32 = 2400;
const GLINT_MS: u32 = 2600;
const SHOP_TAB_OFFERS: Phrase = Phrase::new("Shop", "货架");
const SHOP_TAB_RING: Phrase = Phrase::new("6-Ring", "6环电路");

thread_local! {
    /// Active tab on compact/mobile viewports: `0` = Offers, `1` = 6-Ring & Items.
    static SHOP_COMPACT_TAB: Signal<u8> = Signal::new(0);
}

fn shop_compact_tab() -> Signal<u8> {
    SHOP_COMPACT_TAB.with(|s| s.clone())
}

/// Flip compact shop tab between `0` (Offers) and `1` (6-Ring & Gear) for Gamepad LB/RB.
pub fn toggle_shop_compact_tab() {
    SHOP_COMPACT_TAB.with(|s| s.set(if s.get() == 0 { 1 } else { 0 }));
}

fn card_padding(width: Fixed) -> Padding {
    let inset = pick(width, theme::GAP_XS, theme::GAP_SM);
    Padding {
        top: Dimension::px(inset),
        right: Dimension::px(inset),
        bottom: Dimension::px(inset),
        left: Dimension::px(pick(width, TEXT_LEFT_COMPACT, TEXT_LEFT_WIDE)),
    }
}

fn shop_live(game: &Game) -> bool {
    game.screen == Screen::Arena && game.hud.phase == Phase::Shop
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

fn selected_item_header(game: &GameHandle) -> String {
    let _ = game.revision();
    let Some(idx) = game.selected_item_index() else {
        return String::new();
    };
    let Some(item) = game.items().get(usize::from(idx)) else {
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

fn selected_item_stats_line(game: &GameHandle) -> String {
    let _ = game.revision();
    let Some(idx) = game.selected_item_index() else {
        return String::new();
    };
    let Some(item) = game.items().get(usize::from(idx)) else {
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

fn selected_item_sell_label(game: &GameHandle) -> String {
    let _ = game.revision();
    let Some(idx) = game.selected_item_index() else {
        return i18n::SELL.get().to_string();
    };
    let refund = game.read(|g| g.sim.item_sell_value(usize::from(idx)));
    format!("{} +{refund}", i18n::SELL.get())
}

fn selected_item_melt_label(game: &GameHandle) -> String {
    let _ = game.revision();
    let lang = game.lang();
    let Some(idx) = game.selected_item_index() else {
        return i18n::ITEM_MODE_DEBT.get().to_string();
    };
    let (cut, shield) = game.read(|g| g.sim.item_melt_preview(usize::from(idx)));
    match lang {
        Lang::Zh => format!("拆解 -{cut}%债 +{shield}盾"),
        Lang::En => format!("Melt -{cut}% +{shield}Shd"),
    }
}

fn selected_item_tier(game: &GameHandle) -> u8 {
    let _ = game.revision();
    game.selected_item_index()
        .and_then(|idx| game.items().get(usize::from(idx)).map(|i| i.tier()))
        .unwrap_or(1)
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
                    width: Dimension::px(64),
                    height: Dimension::px(20),
                    align: AlignItems::Center,
                    justify: JustifyContent::Center
                ) [
                    Surface { skin: Skin::Quiet, accent: ColorToken::Primary },
                    InteractionFeedback,
                ] on Tap {
                    audio::queue_ui(&game, audio::UI_MOVE);
                    shop_compact_tab().set(0);
                } {
                    Text (
                        style: LABEL,
                        font_size: theme::TEXT_CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: ${ if shop_compact_tab().get() == 0 { theme::COIN } else { ColorToken::OnSurfaceVariant } },
                        text: ${ SHOP_TAB_OFFERS }
                    )
                }
                View (
                    width: Dimension::px(76),
                    height: Dimension::px(20),
                    align: AlignItems::Center,
                    justify: JustifyContent::Center
                ) [
                    Surface { skin: Skin::Quiet, accent: ColorToken::Primary },
                    InteractionFeedback,
                ] on Tap {
                    audio::queue_ui(&game, audio::UI_MOVE);
                    shop_compact_tab().set(1);
                } {
                    Text (
                        style: LABEL,
                        font_size: theme::TEXT_CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: ${ if shop_compact_tab().get() == 1 { theme::COIN } else { ColorToken::OnSurfaceVariant } },
                        text: ${ SHOP_TAB_RING }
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
            align: AlignItems::Center,
            justify: JustifyContent::Center,
            padding: @width { pad(width, theme::GAP_XS, 0) },
            bg_color: DIM,
            container: true
        ) {
            Column (
                width: @width { pick(width, Dimension::FULL, Dimension::px(PANEL_W_WIDE)) },
                min_width: 0,
                padding: @width { pad(width, theme::GAP_XS, theme::GAP_MD) },
                row_gap: @width { gap(width, theme::GAP_XS, theme::GAP_SM) },
                column_gap: @width { gap(width, theme::GAP_XS, theme::GAP_SM) },
                align: AlignItems::Stretch,
                container: true
            ) [
                Surface { skin: Skin::Panel, accent: ColorToken::Primary },
                Glint { game: game.clone(), period_ms: GLINT_MS },
            ] {
                // Band 1: Clean Desktop Header + Debt Tier Legend + Workbench Actions + Purse.
                Row (
                    width: Dimension::FULL,
                    align: AlignItems::Center,
                    justify: JustifyContent::SpaceBetween,
                    visible: @width { !is_compact(width) }
                ) {
                    Row (gap: theme::GAP_SM, align: AlignItems::Center) {
                        Text (
                            style: TITLE,
                            font_size: @width { title_size(width) },
                            height: @width { Dimension::px(line_box(title_size(width))) },
                            text: ${ i18n::SHOP }
                        )
                        Text (
                            visible: ${ game.hud().shop_discount_pct > 0 },
                            style: LABEL,
                            font_size: theme::TEXT_CAPTION,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text_color: theme::COIN,
                            text: ${ i18n::SHOP_DISCOUNT }
                        )
                        // Tech Debt machined telemetry badge with left LED status bar.
                        Row (
                            height: Dimension::px(24),
                            padding: Padding {
                                top: Dimension::px(0),
                                right: Dimension::px(10),
                                bottom: Dimension::px(0),
                                left: Dimension::px(10),
                            },
                            gap: theme::GAP_XS,
                            border_width: 1,
                            border_color: ${ debt_tier_caption(game.hud().debt_pct).1 },
                            align: AlignItems::Center
                        ) [
                            Surface { skin: Skin::Well, accent: theme::METER_DEBT },
                            IgnoreHitTest,
                        ] {
                            View (
                                position: Position::Absolute,
                                top: 2,
                                left: 2,
                                width: Dimension::px(3),
                                height: Dimension::px(18),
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
                    }
                    Row (gap: theme::GAP_SM, align: AlignItems::Center) {
                        // Workbench pill 1: 15-coin Clearance Blind Box.
                        View (
                            height: Dimension::px(26),
                            padding: (Dimension::px(8), Dimension::px(0)),
                            align: AlignItems::Center,
                            justify: JustifyContent::Center
                        ) [
                            Surface { skin: Skin::Quiet, accent: ColorToken::Primary },
                            InteractionFeedback,
                        ] on Tap { game.buy_clearance_box(); } {
                            View (
                                position: Position::Absolute,
                                top: 0,
                                left: 0,
                                width: Dimension::FULL,
                                height: Dimension::FULL,
                                visible: ${ game.focus_index() == SHOP_FOCUS_BOX && game.input_mode() != InputMode::Touch }
                            ) [
                                Pulse { game: game.clone(), accent: ColorToken::Primary, period_ms: 1400 },
                                IgnoreHitTest,
                            ]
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
                        // Workbench pill 2: Refactor Debt -20%.
                        View (
                            visible: ${ game.hud().debt_pct > 0 },
                            height: Dimension::px(26),
                            padding: (Dimension::px(8), Dimension::px(0)),
                            align: AlignItems::Center,
                            justify: JustifyContent::Center
                        ) [
                            Surface { skin: Skin::Quiet, accent: ColorToken::Secondary },
                            InteractionFeedback,
                        ] on Tap { game.refactor_debt(); } {
                            View (
                                position: Position::Absolute,
                                top: 0,
                                left: 0,
                                width: Dimension::FULL,
                                height: Dimension::FULL,
                                visible: ${ game.focus_index() == SHOP_FOCUS_DEBT && game.input_mode() != InputMode::Touch }
                            ) [
                                Pulse { game: game.clone(), accent: ColorToken::Secondary, period_ms: 1400 },
                                IgnoreHitTest,
                            ]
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
                        // Workbench pill 3: Deterministic 3->1 Synth previewing exact dominant lineage!
                        View (
                            visible: ${ game.hud().refactor_merge_ready },
                            height: Dimension::px(26),
                            padding: (Dimension::px(8), Dimension::px(0)),
                            align: AlignItems::Center,
                            justify: JustifyContent::Center
                        ) [
                            Surface { skin: Skin::Quiet, accent: ColorToken::Primary },
                            InteractionFeedback,
                        ] on Tap { game.refactor_merge_three(); } {
                            View (
                                position: Position::Absolute,
                                top: 0,
                                left: 0,
                                width: Dimension::FULL,
                                height: Dimension::FULL,
                                visible: ${ game.focus_index() == SHOP_FOCUS_MERGE && game.input_mode() != InputMode::Touch }
                            ) [
                                Pulse { game: game.clone(), accent: ColorToken::Primary, period_ms: 1400 },
                                IgnoreHitTest,
                            ]
                            Text (
                                style: LABEL,
                                font_size: theme::TEXT_CAPTION,
                                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                                text_color: theme::COIN,
                                text: ${ merge_bench_label(&game) },
                                capacity: 32
                            )
                        }
                        purse (game.clone())
                    }
                }
                compact_shop_tabs (game.clone())
                compact_refactor_bar (game.clone())

                // Wide desktop: Offers + 6-Ring Circuit + Paged Owned Items + Safe Item Inspector.
                Column (
                    visible: @width { !is_compact(width) },
                    width: Dimension::FULL,
                    row_gap: theme::GAP_SM,
                    column_gap: theme::GAP_SM,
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
                    execution_ring_strip (game.clone())
                    owned_items_strip_wide (game.clone())
                    owned_item_inspector (game.clone())
                    // Helpful idle hint when neither a 6-Ring slot nor an Owned Item is selected.
                    Text (
                        visible: ${ game.selected_ring_slot().is_none() && game.selected_item_index().is_none() },
                        width: Dimension::FULL,
                        style: CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: ColorToken::OnSurfaceVariant,
                        text: ${ i18n::RING_INSPECT_EMPTY }
                    )
                }

                // Compact/Mobile: clean dual-tab split (Tab 0 = Offers, Tab 1 = 6-Ring + Gear).
                Column (
                    visible: @width { is_compact(width) },
                    width: Dimension::FULL,
                    row_gap: theme::GAP_XS,
                    column_gap: theme::GAP_XS,
                    align: AlignItems::Stretch,
                    container: true
                ) {
                    Row (
                        visible: ${ shop_compact_tab().get() == 0 },
                        width: Dimension::FULL,
                        gap: theme::GAP_SM,
                        align: AlignItems::Stretch,
                        height: Dimension::px(CARD_H_COMPACT),
                        container: true
                    ) {
                        walk ${ 0..4usize } with index by index {
                            offer_card (game.clone(), index)
                        }
                    }
                    Column (
                        visible: ${ shop_compact_tab().get() == 1 },
                        width: Dimension::FULL,
                        row_gap: theme::GAP_XS,
                        column_gap: theme::GAP_XS,
                        align: AlignItems::Stretch
                    ) {
                        execution_ring_strip (game.clone())
                        owned_items_strip_compact (game.clone())
                        owned_item_inspector (game.clone())
                    }
                }

                // Classic Arena Next-Wave Route Fork selector.
                route_fork_strip (game.clone())

                // Footer: Reroll + Adaptive Hint + Next Wave.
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
                    reroll_button (game.clone())
                    View (visible: @width { !is_compact(width) }) [IgnoreHitTest] {
                        Text (
                            visible: ${ game.input_mode() != InputMode::Touch },
                            style: CAPTION,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text_color: ColorToken::OnSurfaceVariant,
                            text: ${
                                if game.input_mode() == InputMode::Gamepad {
                                    i18n::SHOP_PAD_HINT
                                } else {
                                    i18n::SHOP_KB_HINT
                                }
                            }
                        )
                    }
                    next_wave_button (game.clone())
                }
            }
        }
    }
}

/// Paged, tier-bordered Owned Items strip (desktop: 8 items per page, ALL 64 accessible).
/// Tapping ANY chip selects it safely for inspection — NEVER destroys on first click!
#[compose]
fn owned_items_strip_wide(game: model!(Game)) -> Entity {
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
                text: ${ format_args!("{} ({})", i18n::OWNED_ITEMS_LABEL.get(), item_count(&game)) },
                capacity: 32
            )
            Row (grow: 1, min_width: 0, gap: theme::GAP_XS, align: AlignItems::Center) {
                walk ${ 0..ITEMS_PER_PAGE_WIDE } with slot by slot {
                    owned_item_chip (game.clone(), slot, ITEMS_PER_PAGE_WIDE)
                }
            }
            // Page controls when more than 8 items are owned.
            Row (
                visible: ${ item_page_count(&game, ITEMS_PER_PAGE_WIDE) > 1 },
                shrink: 0,
                gap: 4,
                align: AlignItems::Center
            ) {
                View (
                    width: Dimension::px(24),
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
                    style: CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text: ${
                        let pages = item_page_count(&game, ITEMS_PER_PAGE_WIDE);
                        let p = usize::from(game.item_page()).min(pages - 1) + 1;
                        format!("{p}/{pages}")
                    },
                    capacity: 8
                )
                View (
                    width: Dimension::px(24),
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
                    owned_item_chip (game.clone(), slot, ITEMS_PER_PAGE_COMPACT)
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

/// One tier-colored, selectable Owned Item chip. Clicking selects it cleanly
/// for inspection instead of immediately selling/destroying it!
#[compose]
fn owned_item_chip(game: model!(Game), slot: usize, per_page: usize) -> Entity {
    let focus_slot = SHOP_FOCUS_ITEM_BASE + slot as u8;
    ui! {
        View (
            visible: ${ visible_item_index(&game, slot, per_page).is_some() },
            grow: 1,
            min_width: 0,
            height: @width { Dimension::px(pick(width, CHIP_H_COMPACT, 28)) },
            padding: (Dimension::px(6), Dimension::px(0)),
            align: AlignItems::Center,
            justify: JustifyContent::Center,
            border_width: ${
                if visible_item_index(&game, slot, per_page).is_some_and(|i| game.selected_item_index() == Some(i as u8)) {
                    2
                } else {
                    1
                }
            },
            border_color: ${
                if let Some(i) = visible_item_index(&game, slot, per_page) {
                    if game.selected_item_index() == Some(i as u8) {
                        theme::COIN
                    } else {
                        let t = game.items().get(i).map(|it| it.tier()).unwrap_or(1);
                        theme::tier(t)
                    }
                } else {
                    theme::EDGE_SOFT
                }
            }
        ) [
            Surface { skin: Skin::Quiet, accent: ColorToken::Primary },
            InteractionFeedback,
        ] on Tap {
            if let Some(i) = visible_item_index(&game, slot, per_page) {
                game.select_owned_item(i);
            }
        } {
            View (
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL,
                visible: ${
                    (game.focus_index() == focus_slot && game.input_mode() != InputMode::Touch)
                        || visible_item_index(&game, slot, per_page).is_some_and(|i| game.selected_item_index() == Some(i as u8))
                }
            ) [
                Pulse { game: game.clone(), accent: ColorToken::Primary, period_ms: 1400 },
                IgnoreHitTest,
            ]
            Text (
                style: CARD_NAME,
                font_size: theme::TEXT_CAPTION,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text_color: ColorToken::OnSurface,
                text: ${
                    if let Some(i) = visible_item_index(&game, slot, per_page) {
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

/// Safe Owned Item Inspector & Explicit Action Bar (mutually exclusive with 6-Ring Inspector).
#[compose]
fn owned_item_inspector(game: model!(Game)) -> Entity {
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
                    tier_pips (${ selected_item_tier(&game) })
                    Text (
                        style: LABEL,
                        font_size: theme::TEXT_CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: ColorToken::OnSurface,
                        text: ${ selected_item_header(&game) },
                        capacity: 44
                    )
                }
                Row (gap: theme::GAP_XS, align: AlignItems::Center) {
                    // Explicit Melt-for-Debt button showing exact debt cut & blue shield gain.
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
                            text: ${ selected_item_melt_label(&game) },
                            capacity: 40
                        )
                    }
                    // Explicit Sell button showing exact coin refund (`Sell +N`).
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
                            text: ${ selected_item_sell_label(&game) },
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
                text: ${ selected_item_stats_line(&game) },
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
    ui! {
        View (
            width: @width { card_width(width, PER_ROW) },
            min_width: 0,
            height: @width { Dimension::px(pick(width, CARD_H_COMPACT, CARD_H_WIDE)) },
            translate_y: ${ Fixed::from_int(DEAL_RISE) * (Fixed::ONE - deal_progress(&game, index)) },
            scale_x: ${ deal_scale(&game, index) },
            scale_y: ${ deal_scale(&game, index) }
        ) [
            CardSlot { slot: index as u8, live: shop_live },
            CardEntry { slot: index as u8, resolve: offer_slot },
        ] {
            View (
                visible: ${ game.offers()[index].sold },
                width: Dimension::FULL,
                height: Dimension::FULL
            ) [
                Surface { skin: Skin::CardMuted, accent: ColorToken::Primary },
            ] {
                offer_body (game.clone(), index)
            }
            View (
                visible: ${ !game.offers()[index].sold && game.offers()[index].locked },
                width: Dimension::FULL,
                height: Dimension::FULL
            ) [
                Surface { skin: Skin::Card, accent: ColorToken::Primary },
            ] {
                offer_body (game.clone(), index)
            }
            View (
                visible: ${ !game.offers()[index].sold && !game.offers()[index].locked && offer_tier(game.offers()[index]) <= 1 },
                width: Dimension::FULL,
                height: Dimension::FULL
            ) [
                Surface { skin: Skin::Rarity, accent: theme::TIER[0] },
            ] {
                offer_body (game.clone(), index)
            }
            View (
                visible: ${ !game.offers()[index].sold && !game.offers()[index].locked && offer_tier(game.offers()[index]) == 2 },
                width: Dimension::FULL,
                height: Dimension::FULL
            ) [
                Surface { skin: Skin::Rarity, accent: theme::TIER[1] },
            ] {
                offer_body (game.clone(), index)
            }
            View (
                visible: ${ !game.offers()[index].sold && !game.offers()[index].locked && offer_tier(game.offers()[index]) == 3 },
                width: Dimension::FULL,
                height: Dimension::FULL
            ) [
                Surface { skin: Skin::Rarity, accent: theme::TIER[2] },
            ] {
                offer_body (game.clone(), index)
            }
            View (
                visible: ${ !game.offers()[index].sold && !game.offers()[index].locked && offer_tier(game.offers()[index]) >= 4 },
                width: Dimension::FULL,
                height: Dimension::FULL
            ) [
                Surface { skin: Skin::Rarity, accent: theme::TIER[3] },
            ] {
                offer_body (game.clone(), index)
            }
            View (
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL,
                visible: ${ game.focus_index() == index as u8 && game.input_mode() != InputMode::Touch }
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
            row_gap: @width { gap(width, theme::GAP_XS, 4) },
            column_gap: @width { gap(width, theme::GAP_XS, 4) },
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
                        style: CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: ${ offer_set_badge(&game, index).1 },
                        text: ${ offer_set_badge(&game, index).0 },
                        capacity: 40
                    )
                }
                View (visible: ${ game.input_mode() == InputMode::Keyboard }) {
                    digit_cap (index as u8 + 1)
                }
            }
            // Compact title + price line.
            Row (
                width: Dimension::FULL,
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
                style: CARD_NOTE,
                visible: @width { !is_compact(width) },
                height: Dimension::px(line_box(theme::TEXT_CAPTION) * 2),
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
            Row (width: Dimension::FULL, gap: theme::GAP_XS, align: AlignItems::Center) {
                View (
                    grow: 1,
                    min_width: 0,
                    height: @width { Dimension::px(pick(width, ACTION_H_COMPACT, theme::CONTROL_H_QUIET)) },
                    align: AlignItems::Center,
                    justify: JustifyContent::Center
                ) [
                    Surface { skin: Skin::Quiet, accent: ColorToken::Primary },
                    InteractionFeedback,
                ] on Tap { game.smart_buy(index); } {
                    Text (
                        style: LABEL,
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
                    height: @width { Dimension::px(pick(width, ACTION_H_COMPACT, theme::CONTROL_H_QUIET)) }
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
                                    style: LABEL,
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
                                style: LABEL,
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
                                style: LABEL,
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
            font_size: @width { pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY) },
            height: @width { Dimension::px(line_box(pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY))) },
            text_color: ${
                if game.offers()[index].sold { theme::EDGE }
                else if game.hud().materials < game.offers()[index].price { ColorToken::Error }
                else { theme::COIN }
            },
            text: ${ format_args!("{}", game.offers()[index].price) },
            capacity: 12
        )
    }
}

#[compose]
fn reroll_button(game: model!(Game)) -> Entity {
    ui! {
        View (
            width: @width { Dimension::px(pick(width, REROLL_W_COMPACT, FOOT_W_WIDE)) },
            height: @width { Dimension::px(pick(width, FOOT_H_COMPACT, theme::CONTROL_H)) }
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
                    if game.hud().materials < game.reroll_cost() { ColorToken::Error } else { theme::COIN }
                },
                text: ${
                    let _ = game.revision();
                    if game.hud().materials < game.reroll_cost() && game.hud().debt_pct < 100 {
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
                View (width: Dimension::px(CAP_SLOT_W), height: Dimension::px(1))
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
                    visible: ${ game.input_mode() != InputMode::Gamepad || game.focus_index() == 5 }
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
fn route_fork_strip(game: model!(Game)) -> Entity {
    ui! {
        Row (
            visible: ${ !game.hud().tower_active && game.hud().wave >= 2 && game.hud().wave < 20 },
            width: Dimension::FULL,
            gap: theme::GAP_XS,
            align: AlignItems::Center
        ) {
            Text (
                visible: @width { !is_compact(width) },
                style: SECTION_LABEL,
                shrink: 0,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text: ${ i18n::ROUTE_FORK_TITLE }
            )
            Row (grow: 1, min_width: 0, gap: theme::GAP_XS, align: AlignItems::Stretch) {
                walk ${ 0..3usize } with idx by idx {
                    route_fork_card (game.clone(), idx)
                }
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
            padding: @width { pad(width, 3, 6) },
            align: AlignItems::Center,
            justify: JustifyContent::Center
        ) [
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
                visible: ${ game.focus_index() == focus_slot && game.input_mode() != InputMode::Touch },
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL
            ) [
                Pulse { game: game.clone(), accent: ColorToken::Primary, period_ms: 1400 },
                IgnoreHitTest,
            ]
            Column (width: Dimension::FULL, align: AlignItems::Center, row_gap: 1, column_gap: 1) {
                Text (
                    style: CARD_NAME,
                    font_size: theme::TEXT_CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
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
