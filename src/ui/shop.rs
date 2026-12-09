//! Shop overlay: four offers (buy / lock), reroll, next wave, and selling
//! weapons / items.
//!
//! The overlay keeps its scrim and centred panel. Every box wears a [`Surface`]
//! and every label sits in a line box. Widths never come from content: the
//! panel is fixed, a card's width comes from the panel's content width, and
//! the owned chips are fixed-width pills laid out in explicit rows, so nothing
//! can push the panel wider or taller than planned.

use mirui::core::i18n::Phrase;
use mirui::prelude::*;
use mirui::ui::widgets::Text;
use mirui::ui::{IgnoreHitTest, InteractionFeedback};

use crate::audio;
use crate::i18n;
use crate::input::InputMode;
use crate::model::{Game, GameHandle, Screen};
use crate::sim::shop::{debt_cost_for_tier, offer_effective_tier};
use crate::sim::{Phase, RouteForkKind};
use crate::theme;
use crate::ui::circuit::execution_ring_strip;
use crate::ui::live::{Glint, Pulse};
use crate::ui::surface::{Skin, Surface};
use crate::ui::widgets::{
    CARD_NAME, CARD_NOTE, DIM, FIGURE, LABEL, PROMPT_CONFIRM, PROMPT_REROLL, SECTION_LABEL,
    STAT_LABEL, STAT_VALUE, TITLE, TechIcon, card_width, digit_cap, digit_hint, gap, is_compact,
    line_box, offer_grant, offer_grant_stat, offer_grant_value, offer_note, offer_phrase,
    offer_tier, pad, pick, prompt_cap, prompt_cap_on_primary, tier_pips, title_size,
};
use crate::view::menu::{CardEntry, CardSlot, SlotEntryData, card_model_compact, card_model_wide};
use crate::view::models::EntryKind;

/// Panel width on a desktop viewport, padding included; the compact layout
/// takes the full width.
const PANEL_W_WIDE: i32 = 1040;
/// Offer cards per row, at both sizes.
const PER_ROW: i32 = 4;
/// Card height at each size: head, name, note, three grant lines, price and
/// actions on a desktop viewport; name-with-price and actions at the headless
/// size.
const CARD_H_COMPACT: i32 = 46;
const CARD_H_WIDE: i32 = 224;
/// Longest item modifier list in the data tables.
const GRANT_ROWS: usize = 3;
/// Height of a quiet in-card action at the headless size.
const ACTION_H_COMPACT: i32 = 18;
/// Owned chips: one fixed width, so a row's extent is known before it is laid
/// out and the sell label at the row end can never be reached.
const CHIP_W: i32 = 96;
const CHIP_H_COMPACT: i32 = 18;
/// Width of the `+N` chip that stands in for the items left out.
const MORE_W: i32 = 56;
/// Items shown per row and in total; the simulation holds up to 64.
const ITEMS_PER_ROW_WIDE: usize = 8;
const ITEMS_WIDE: usize = 16;
const ITEMS_PER_ROW_COMPACT: usize = 3;
const ITEMS_COMPACT: usize = 5;
/// Footer buttons. The two are equal on a desktop viewport, so the hint
/// between them sits on the panel's axis.
const REROLL_W_COMPACT: i32 = 100;
const NEXT_W_COMPACT: i32 = 160;
const FOOT_W_WIDE: i32 = 220;
const FOOT_H_COMPACT: i32 = 24;
/// Width of the key-cap column inside the primary button.
const CAP_SLOT_W: i32 = 46;
/// The offer's model slot on a card at each size, and where it sits.
const SLOT_WIDE: i32 = 64;
const SLOT_COMPACT: i32 = 24;
const SLOT_LEFT_WIDE: i32 = 8;
const SLOT_LEFT_COMPACT: i32 = 3;
/// Where the text column starts: clear of the slot and a gap.
const TEXT_LEFT_WIDE: i32 = SLOT_LEFT_WIDE + SLOT_WIDE + 6;
const TEXT_LEFT_COMPACT: i32 = SLOT_LEFT_COMPACT + SLOT_COMPACT + 3;

/// A card's padding: the text column starts to the right of the model slot.
fn card_padding(width: Fixed) -> Padding {
    let inset = pick(width, theme::GAP_XS, theme::GAP_SM);
    Padding {
        top: Dimension::px(inset),
        right: Dimension::px(inset),
        bottom: Dimension::px(inset),
        left: Dimension::px(pick(width, TEXT_LEFT_COMPACT, TEXT_LEFT_WIDE)),
    }
}

/// Whether the offer cards are on screen.
fn shop_live(game: &Game) -> bool {
    game.screen == Screen::Arena && game.hud.phase == crate::sim::Phase::Shop
}

fn offer_tech_icon(game: &Game, slot: usize) -> Option<usize> {
    let offer = *game.offers.get(slot)?;
    if offer.sold {
        return None;
    }
    match offer.kind {
        crate::sim::OfferKind::Middleware(id, _) => {
            Some(crate::materials::middleware_icon_index(id))
        }
        crate::sim::OfferKind::ActiveArtifact(id) => Some(crate::materials::active_icon_index(id)),
        _ => None,
    }
}

fn offer_has_tech_icon(offer: crate::model::OfferView) -> bool {
    !offer.sold
        && matches!(
            offer.kind,
            crate::sim::OfferKind::Middleware(_, _) | crate::sim::OfferKind::ActiveArtifact(_)
        )
}

/// The entry an offer card shows: in its own colours until it is sold, when it
/// drops to the grey silhouette and loses its halo.
fn offer_slot(game: &Game, slot: u8) -> Option<SlotEntryData> {
    let offer = *game.offers.get(usize::from(slot))?;
    let kind = match offer.kind {
        crate::sim::OfferKind::Weapon(weapon, _) => EntryKind::Weapon(weapon),
        crate::sim::OfferKind::Item(item, _) => EntryKind::Item(item),
        crate::sim::OfferKind::Middleware(id, _) => EntryKind::Middleware(id),
        crate::sim::OfferKind::ActiveArtifact(id) => EntryKind::Active(id),
    };
    Some(SlotEntryData {
        kind,
        tier: if offer.sold { 0 } else { offer_tier(offer) },
        met: !offer.sold,
        picked: false,
    })
}
/// Entrance deal, as on character select: milliseconds between two cards, how
/// long one card takes to settle, and how far it rises into place. The rise
/// stays within the tightest gap, so a card on its way in never touches the
/// row below it.
const STAGGER_MS: u64 = 40;
const DEAL_MS: u64 = 300;
const DEAL_RISE: i32 = 4;
/// Breath of the next-wave call to action.
const PULSE_MS: u32 = 2400;
/// Glint period: along the panel's top edge, across the next-wave button and
/// over a locked offer's lock button.
const GLINT_MS: u32 = 2600;
const SHOP_TAB_OFFERS: Phrase = Phrase::new("Shop", "货架");
const SHOP_TAB_RING: Phrase = Phrase::new("6-Ring", "6环电路");

thread_local! {
    /// Active tab on compact/mobile viewports: `0` = Offers, `1` = 6-Ring & Items.
    static SHOP_COMPACT_TAB: Signal<u8> = Signal::new(0);
    /// Item-row tap mode: `false` = Sell for coins, `true` = Destroy item for -8%/-15% Tech Debt + Shield.
    static SHOP_ITEM_REFACTOR_MODE: Signal<bool> = Signal::new(false);
}

fn shop_compact_tab() -> Signal<u8> {
    SHOP_COMPACT_TAB.with(|s| s.clone())
}

fn shop_item_refactor_mode() -> Signal<bool> {
    SHOP_ITEM_REFACTOR_MODE.with(|s| s.clone())
}

/// Compact/mobile Refactor Bench + 15-coin Clearance Blind Box strip so phone
/// viewports (`390x844` / `844x390`) have full access to every Refactor action.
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
                    text: ${ i18n::REFACTOR_MERGE }
                )
            }
        }
    }
}

/// Toggle pill on the right of owned item chips: switches between Sell (coins)
/// and Melt-for-Debt (`refactor_item_for_debt`: -8%/-15% Tech Debt + Blue Shield).
#[compose]
fn item_action_toggle(game: model!(Game)) -> Entity {
    ui! {
        View (
            height: @width { Dimension::px(pick(width, CHIP_H_COMPACT, theme::CONTROL_H_QUIET)) },
            padding: (Dimension::px(6), Dimension::px(0)),
            align: AlignItems::Center,
            justify: JustifyContent::Center
        ) [
            Surface { skin: Skin::Quiet, accent: ColorToken::Secondary },
            InteractionFeedback,
        ] on Tap {
            if game.hud().debt_pct > 0 {
                audio::queue_ui(&game, audio::UI_MOVE);
                let next = !shop_item_refactor_mode().get();
                shop_item_refactor_mode().set(next);
            }
        } {
            Text (
                style: LABEL,
                font_size: theme::TEXT_CAPTION,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text_color: ${
                    if shop_item_refactor_mode().get() && game.hud().debt_pct > 0 {
                        ColorToken::Secondary
                    } else {
                        ColorToken::OnSurfaceVariant
                    }
                },
                text: ${
                    if shop_item_refactor_mode().get() && game.hud().debt_pct > 0 {
                        i18n::ITEM_MODE_DEBT
                    } else {
                        i18n::SELL
                    }
                }
            )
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
                text_color: ${
                    if game.hud().debt_pct >= 70 {
                        ColorToken::Error
                    } else if game.hud().debt_pct >= 30 {
                        theme::METER_DEBT
                    } else {
                        ColorToken::Secondary
                    }
                },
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
                padding: @width { pad(width, theme::GAP_XS, theme::GAP_LG) },
                row_gap: @width { gap(width, theme::GAP_XS, theme::GAP_MD) },
                column_gap: @width { gap(width, theme::GAP_XS, theme::GAP_MD) },
                align: AlignItems::Stretch,
                container: true
            ) [
                Surface { skin: Skin::Panel, accent: ColorToken::Primary },
                Glint { game: game.clone(), period_ms: GLINT_MS },
            ] {
                // Head. At the headless size the bar at the foot carries the
                // purse instead, so the offers get the height.
                Row (
                    width: Dimension::FULL,
                    align: AlignItems::Center,
                    justify: JustifyContent::SpaceBetween,
                    visible: @width { !is_compact(width) }
                ) {
                    Row (gap: theme::GAP_MD, align: AlignItems::Center) {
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
                        // Tech Debt badge + Refactor controls.
                        Text (
                            style: LABEL,
                            font_size: theme::TEXT_BODY,
                            height: Dimension::px(line_box(theme::TEXT_BODY)),
                            text_color: ${
                                if game.hud().debt_pct >= 70 {
                                    ColorToken::Error
                                } else if game.hud().debt_pct >= 30 {
                                    theme::METER_DEBT
                                } else {
                                    ColorToken::Secondary
                                }
                            },
                            text: ${ format_args!("{} {}%", i18n::TECH_DEBT.get(), game.hud().debt_pct) },
                            capacity: 24
                        )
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
                            height: Dimension::px(26),
                            padding: (Dimension::px(8), Dimension::px(0)),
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
                                text: ${ i18n::REFACTOR_MERGE }
                            )
                        }
                        View (
                            height: Dimension::px(26),
                            padding: (Dimension::px(8), Dimension::px(0)),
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
                    }
                    purse (game.clone())
                }
                compact_shop_tabs (game.clone())
                compact_refactor_bar (game.clone())
                // Wide desktop: Offers, 6-Ring Circuit, and Owned Items all visible together.
                Column (
                    visible: @width { !is_compact(width) },
                    width: Dimension::FULL,
                    row_gap: theme::GAP_MD,
                    column_gap: theme::GAP_MD,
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
                    Row (
                        width: Dimension::FULL,
                        gap: theme::GAP_XS,
                        align: AlignItems::Center,
                        visible: ${ item_count(&game) > 0 }
                    ) {
                        Text (
                            style: SECTION_LABEL,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text: ${ i18n::ITEM }
                        )
                        Column (
                            grow: 1,
                            min_width: 0,
                            row_gap: theme::GAP_XS,
                            column_gap: theme::GAP_XS
                        ) {
                            item_chip_row (game.clone(), 0, ITEMS_PER_ROW_WIDE, false)
                            item_chip_row (game.clone(), ITEMS_PER_ROW_WIDE, ITEMS_WIDE, true)
                        }
                        item_action_toggle (game.clone())
                    }
                }
                // Compact/Mobile: clean dual-tab split (Tab 0 = Offers, Tab 1 = 6-Ring + Items).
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
                        Row (
                            width: Dimension::FULL,
                            gap: theme::GAP_XS,
                            align: AlignItems::Center,
                            visible: ${ item_count(&game) > 0 }
                        ) {
                            Text (
                                style: SECTION_LABEL,
                                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                                text: ${ i18n::ITEM }
                            )
                            Column (
                                grow: 1,
                                min_width: 0,
                                row_gap: theme::GAP_XS,
                                column_gap: theme::GAP_XS
                            ) {
                                item_chip_row (game.clone(), 0, ITEMS_PER_ROW_COMPACT, false)
                                item_chip_row (game.clone(), ITEMS_PER_ROW_COMPACT, ITEMS_COMPACT, true)
                            }
                            item_action_toggle (game.clone())
                        }
                    }
                }
                // Classic Arena Next-Wave Route Fork selector (3 corporate work-order cards).
                route_fork_strip (game.clone())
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
                    View (visible: @width { !is_compact(width) }) {
                        Row (
                            align: AlignItems::Center,
                            visible: ${ game.input_mode() == InputMode::Keyboard }
                        ) {
                            digit_hint (${ i18n::BUY })
                        }
                    }
                    next_wave_button (game.clone())
                }
            }
        }
    }
}

/// Items the model holds, however many the simulation carries.
fn item_count(game: &GameHandle) -> usize {
    game.items().entries().count()
}

/// The purse: the materials figure in coin colour.
#[compose]
fn purse(game: model!(Game)) -> Entity {
    ui! {
        Text (
            style: FIGURE,
            text_color: theme::COIN,
            font_size: @width { pick(width, theme::TEXT_CAPTION, theme::TEXT_TITLE) },
            height: @width { Dimension::px(line_box(pick(width, theme::TEXT_CAPTION, theme::TEXT_TITLE))) },
            text: ${ format_args!("{} {}", i18n::MATERIALS.get(), game.hud().materials) },
            capacity: 48
        )
    }
}

/// One shop offer. The skin follows the offer: muted once sold, plain while
/// locked, otherwise rarity edged in its tier. The fixed-size holder carries
/// every variant, and the visible one owns the card's body.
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
            // The skins above paint over earlier children, so the model slots
            // come last and sit on top of whichever variant is showing.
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

/// What an offer card shows: tier pips, key cap, name, flavour line, what it
/// grants, the price and the buy / lock actions. At the headless size the
/// price shares the name's line and the rest is dropped.
#[compose]
fn offer_body(game: model!(Game), index: usize) -> Entity {
    ui! {
        Column (
            width: Dimension::FULL,
            height: Dimension::FULL,
            padding: @width { card_padding(width) },
            row_gap: @width { gap(width, theme::GAP_XS, theme::GAP_SM) },
            column_gap: @width { gap(width, theme::GAP_XS, theme::GAP_SM) },
            align: AlignItems::Stretch
        ) {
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
                        width: Dimension::px(18),
                        height: Dimension::px(18),
                        shrink: 0
                    ) [
                        TechIcon {
                            game: game.clone(),
                            slot: index,
                            resolve: offer_tech_icon,
                        },
                        IgnoreHitTest,
                    ]
                }
                digit_cap (index as u8 + 1)
            }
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
                ] on Tap {
                    let o = game.offers()[index];
                    if !o.sold && game.hud().materials < o.price && game.hud().debt_pct < 100 {
                        game.buy_with_debt(index);
                    } else {
                        game.buy(index);
                    }
                } {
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
                                let dc = debt_cost_for_tier(offer_effective_tier(o.kind));
                                format!("{}+{}%", i18n::FORCE_SHIP.get(), dc)
                            } else {
                                i18n::BUY.get().to_string()
                            }
                        },
                        capacity: 20
                    )
                }
                // Locked and unlocked share one box; the locked state carries
                // the glint that says the offer will still be here after a reroll.
                View (
                    grow: 1,
                    min_width: 0,
                    height: @width { Dimension::px(pick(width, ACTION_H_COMPACT, theme::CONTROL_H_QUIET)) }
                ) {
                    // The glint is a streak wider than the button and is not
                    // clipped to its surface, so at the headless size it would
                    // run on across the next card: there it stays a plain lock.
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
                            Text (
                                style: LABEL,
                                font_size: theme::TEXT_CAPTION,
                                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                                text: ${ i18n::LOCKED }
                            )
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
                        Text (
                            style: LABEL,
                            font_size: theme::TEXT_CAPTION,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text: ${ i18n::LOCK }
                        )
                    }
                }
            }
        }
    }
}

/// One line of what an offer grants: the stat's name and its figure.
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
                text: ${ format_args!("{}", offer_grant_value(game.offers()[index], row)) },
                capacity: 8
            )
        }
    }
}

/// The offer's price: dim once sold, red while it is out of reach, gold
/// otherwise.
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

/// One row of owned items, `start..end` of what the model holds. The last row
/// of a layout closes with the `+N` chip when items are left out; it rides the
/// walk so it lands after the chips rather than before them.
#[compose]
fn item_chip_row(game: model!(Game), start: usize, end: usize, last: bool) -> Entity {
    ui! {
        Row (
            gap: theme::GAP_XS,
            height: @width { Dimension::px(pick(width, CHIP_H_COMPACT, theme::CONTROL_H_QUIET)) },
            align: AlignItems::Center,
            visible: ${ item_count(&game) > start }
        ) {
            walk ${ start..(end + 1).min(item_count(&game)) } with index by index {
                View (
                    visible: ${ index < end },
                    width: Dimension::px(CHIP_W),
                    height: Dimension::FULL,
                    padding: (Dimension::px(theme::GAP_XS), Dimension::px(0)),
                    align: AlignItems::Center,
                    justify: JustifyContent::Center
                ) [
                    Surface { skin: Skin::Quiet, accent: ColorToken::Primary },
                    InteractionFeedback,
                ] on Tap {
                    if shop_item_refactor_mode().get() && game.hud().debt_pct > 0 {
                        game.refactor_item_for_debt(index);
                    } else {
                        game.sell_item(index);
                    }
                } {
                    Text (
                        style: CARD_NAME,
                        font_size: theme::TEXT_CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: ${
                            if shop_item_refactor_mode().get() && game.hud().debt_pct > 0 {
                                ColorToken::Secondary
                            } else {
                                ColorToken::OnSurface
                            }
                        },
                        text: ${ game.items().get(index).map(|item| i18n::phrase(item.def().def().name)).unwrap_or(i18n::SELL) }
                    )
                }
                View (
                    visible: ${ last && index >= end && item_count(&game) > end },
                    width: Dimension::px(MORE_W),
                    height: Dimension::FULL,
                    padding: (Dimension::px(theme::GAP_XS), Dimension::px(0)),
                    align: AlignItems::Center,
                    justify: JustifyContent::Center
                ) [
                    Surface { skin: Skin::Quiet, accent: ColorToken::Primary },
                ] {
                    Text (
                        style: LABEL,
                        font_size: theme::TEXT_CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text: ${ format_args!("+{}", item_count(&game).saturating_sub(end)) },
                        capacity: 8
                    )
                }
            }
        }
    }
}

/// Reroll with its cost. The skin follows the purse: secondary while the cost
/// is in reach, quiet once it is not.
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
            ] on Tap { game.reroll(); } {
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
            ] on Tap {
                if game.hud().debt_pct < 100 {
                    game.overdraft_reroll();
                } else {
                    game.reroll();
                }
            } {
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
                text: ${ i18n::REROLL }
            )
            Text (
                style: LABEL,
                font_size: @width { pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY) },
                height: @width { Dimension::px(line_box(pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY))) },
                text_color: ${
                    if game.hud().materials < game.reroll_cost() { ColorToken::Error } else { theme::COIN }
                },
                text: ${ format_args!("{}", game.reroll_cost()) },
                capacity: 12
            )
            View (visible: @width { !is_compact(width) }) {
                prompt_cap (game.clone(), PROMPT_REROLL)
            }
        }
    }
}

/// Next wave, with its key cap inside the button so the label stays on the
/// button's own axis.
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
            Pulse { game: game.clone(), accent: ColorToken::Primary, period_ms: PULSE_MS },
            Glint { game: game.clone(), period_ms: GLINT_MS },
            InteractionFeedback,
        ] on Tap { game.next_wave(); } {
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

/// 0.0 before a card's turn in the entrance deal, easing to 1.0 once it has
/// settled. The deal counts from the phase opening, or from the last reroll.
fn deal_progress(game: &GameHandle, slot: usize) -> Fixed {
    let since = game
        .clock_ms()
        .saturating_sub(game.phase_ms().max(game.reroll_ms()))
        .saturating_sub(slot as u64 * STAGGER_MS);
    let t = Fixed::from_ratio(since.min(DEAL_MS) as i32, DEAL_MS as i32);
    let inv = Fixed::ONE - t;
    Fixed::ONE - inv * inv
}

/// Scale a card has reached in the deal: it pops from slightly small to size.
/// The surface painters ignore a widget's opacity, so the deal reads through
/// position and scale instead of a fade.
fn deal_scale(game: &GameHandle, slot: usize) -> Fixed {
    Fixed::ONE - (Fixed::ONE - deal_progress(game, slot)) * Fixed::from_ratio(14, 100)
}

fn fork_meta(
    kind: RouteForkKind,
) -> (
    mirui::core::i18n::Phrase,
    mirui::core::i18n::Phrase,
    ColorToken,
) {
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

/// Compact 3-card Next-Wave Route Fork selector strip shown before Classic waves 3..20.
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
