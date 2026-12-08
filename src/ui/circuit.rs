//! 6-Slot Execution Ring interactive strip for Shop & inspection.
//!
//! Shows all 6 clockwise slots (`0..6`) with Weapons and purple-accented
//! Middleware plugins, live signal link indicators (`->`), a Closed-Loop
//! `-15% CD` badge, and zero-cost 2-tap slot swapping plus one-tap selling of
//! the selected slot.

use mirui::core::i18n::Phrase;
use mirui::prelude::*;
use mirui::ui::widgets::Text;
use mirui::ui::{IgnoreHitTest, InteractionFeedback};

use crate::i18n;
use crate::model::{Game, GameHandle, RingSlotKind, RingSlotView};
use crate::theme;
use crate::ui::live::Pulse;
use crate::ui::surface::{Skin, Surface};
use crate::ui::widgets::{
    CAPTION, CARD_NAME, LABEL, SECTION_LABEL, is_compact, line_box, tier_pips,
};

const SLOT_W_WIDE: i32 = 114;
const SLOT_W_COMPACT: i32 = 66;
const SLOT_H_WIDE: i32 = 44;
const SLOT_H_COMPACT: i32 = 24;

pub fn ring_slot_phrase(slot: RingSlotView) -> Phrase {
    match slot.kind {
        RingSlotKind::Empty => i18n::EMPTY_SLOT,
        RingSlotKind::Weapon(id) => i18n::phrase(id.def().name),
        RingSlotKind::Middleware(id) => i18n::phrase(id.def().name),
    }
}

pub fn ring_slot_accent(slot: RingSlotView) -> ColorToken {
    match slot.kind {
        RingSlotKind::Empty => theme::EDGE_SOFT,
        RingSlotKind::Weapon(_) => theme::tier(slot.tier),
        RingSlotKind::Middleware(_) => theme::TIER[2],
    }
}

fn slot_occupied(slot: RingSlotView) -> bool {
    slot.kind != RingSlotKind::Empty
}

fn selected_can_sell(game: &GameHandle) -> bool {
    let Some(sel) = game.selected_ring_slot() else {
        return false;
    };
    let s = usize::from(sel);
    if s >= 6 {
        return false;
    }
    match game.ring_slots()[s].kind {
        RingSlotKind::Empty => false,
        RingSlotKind::Middleware(_) => true,
        RingSlotKind::Weapon(_) => game.weapon_count() > 1,
    }
}

/// Interactive 6-slot clockwise Execution Ring strip inside the Shop panel.
#[compose]
pub fn execution_ring_strip(game: model!(Game)) -> Entity {
    ui! {
        Column (
            width: Dimension::FULL,
            row_gap: theme::GAP_XS,
            column_gap: theme::GAP_XS,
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
                        style: SECTION_LABEL,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text: ${ i18n::RING_CIRCUIT }
                    )
                    Text (
                        visible: @width { !is_compact(width) },
                        style: CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: ColorToken::OnSurfaceVariant,
                        text: ${ i18n::RING_SWAP_HINT }
                    )
                    View (
                        visible: ${ game.hud().ring_closed_loop },
                        padding: (Dimension::px(6), Dimension::px(2)),
                        align: AlignItems::Center,
                        justify: JustifyContent::Center
                    ) [
                        Surface { skin: Skin::Quiet, accent: ColorToken::Primary },
                    ] {
                        Text (
                            style: LABEL,
                            font_size: theme::TEXT_CAPTION,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text_color: theme::COIN,
                            text: ${ i18n::CLOSED_LOOP }
                        )
                    }
                }
                View (
                    visible: ${ selected_can_sell(&game) },
                    height: Dimension::px(22),
                    padding: (Dimension::px(8), Dimension::px(0)),
                    align: AlignItems::Center,
                    justify: JustifyContent::Center
                ) [
                    Surface { skin: Skin::Quiet, accent: ColorToken::Error },
                    InteractionFeedback,
                ] on Tap {
                    if let Some(sel) = game.selected_ring_slot() {
                        game.sell_ring_slot(usize::from(sel));
                    }
                } {
                    Text (
                        style: LABEL,
                        font_size: theme::TEXT_CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: ColorToken::Error,
                        text: ${ i18n::SELL }
                    )
                }
            }
            // Wide desktop layout: all 6 clockwise slots in one connected row.
            Row (
                visible: @width { !is_compact(width) },
                width: Dimension::FULL,
                gap: theme::GAP_XS,
                align: AlignItems::Center
            ) {
                walk ${ 0..6usize } with slot by slot {
                    ring_node_wide (game.clone(), slot)
                }
            }
            // Compact layout: 2 rows of 3 slots so nothing clips on mobile/headless.
            Column (
                visible: @width { is_compact(width) },
                width: Dimension::FULL,
                row_gap: theme::GAP_XS,
                column_gap: theme::GAP_XS
            ) {
                Row (width: Dimension::FULL, gap: theme::GAP_XS, align: AlignItems::Center) {
                    walk ${ 0..3usize } with slot by slot {
                        ring_node_compact (game.clone(), slot)
                    }
                }
                Row (width: Dimension::FULL, gap: theme::GAP_XS, align: AlignItems::Center) {
                    walk ${ 3..6usize } with slot by slot {
                        ring_node_compact (game.clone(), slot)
                    }
                }
            }
        }
    }
}

#[compose]
fn ring_node_wide(game: model!(Game), slot: usize) -> Entity {
    ui! {
        Row (gap: theme::GAP_XS, align: AlignItems::Center) {
            View (
                width: Dimension::px(SLOT_W_WIDE),
                height: Dimension::px(SLOT_H_WIDE),
                padding: Padding::px(theme::GAP_XS),
                align: AlignItems::Center,
                justify: JustifyContent::Center,
                border_width: 1,
                border_color: ${ ring_slot_accent(game.ring_slots()[slot]) }
            ) [
                Surface { skin: Skin::Slot, accent: ColorToken::Primary },
                InteractionFeedback,
            ] on Tap { game.tap_ring_slot(slot); } {
                View (
                    position: Position::Absolute,
                    top: 0,
                    left: 0,
                    width: Dimension::FULL,
                    height: Dimension::FULL,
                    visible: ${ game.selected_ring_slot() == Some(slot as u8) }
                ) [
                    Pulse { game: game.clone(), accent: ColorToken::Primary, period_ms: 1200 },
                    IgnoreHitTest,
                ]
                Column (
                    width: Dimension::FULL,
                    align: AlignItems::Center,
                    justify: JustifyContent::Center,
                    row_gap: 2,
                    column_gap: 2
                ) [IgnoreHitTest] {
                    Row (width: Dimension::FULL, align: AlignItems::Center, justify: JustifyContent::SpaceBetween) {
                        Text (
                            style: CAPTION,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text_color: ColorToken::OnSurfaceVariant,
                            text: ${ format_args!("#{}", slot + 1) },
                            capacity: 4
                        )
                        Text (
                            visible: ${ matches!(game.ring_slots()[slot].kind, RingSlotKind::Middleware(_)) },
                            style: CAPTION,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text_color: theme::TIER[2],
                            text: ${ i18n::MIDDLEWARE_TAG }
                        )
                        View (visible: ${ matches!(game.ring_slots()[slot].kind, RingSlotKind::Weapon(_)) }) {
                            tier_pips (${ game.ring_slots()[slot].tier })
                        }
                    }
                    Text (
                        style: CARD_NAME,
                        font_size: theme::TEXT_CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: ${
                            if slot_occupied(game.ring_slots()[slot]) {
                                ColorToken::OnSurface
                            } else {
                                ColorToken::OnSurfaceVariant
                            }
                        },
                        text: ${ ring_slot_phrase(game.ring_slots()[slot]) }
                    )
                }
            }
            Text (
                visible: ${ slot < 5 },
                style: LABEL,
                font_size: theme::TEXT_CAPTION,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text_color: ${
                    if game.ring_slots()[slot].linked_next {
                        theme::COIN
                    } else {
                        theme::EDGE_SOFT
                    }
                },
                text: "->",
                capacity: 4
            )
        }
    }
}

#[compose]
fn ring_node_compact(game: model!(Game), slot: usize) -> Entity {
    ui! {
        View (
            grow: 1,
            min_width: Dimension::px(SLOT_W_COMPACT),
            height: Dimension::px(SLOT_H_COMPACT),
            padding: (Dimension::px(4), Dimension::px(0)),
            align: AlignItems::Center,
            justify: JustifyContent::Center,
            border_width: 1,
            border_color: ${ ring_slot_accent(game.ring_slots()[slot]) }
        ) [
            Surface { skin: Skin::Quiet, accent: ColorToken::Primary },
            InteractionFeedback,
        ] on Tap { game.tap_ring_slot(slot); } {
            View (
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL,
                visible: ${ game.selected_ring_slot() == Some(slot as u8) }
            ) [
                Pulse { game: game.clone(), accent: ColorToken::Primary, period_ms: 1200 },
                IgnoreHitTest,
            ]
            Text (
                style: CARD_NAME,
                font_size: theme::TEXT_CAPTION,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text: ${ ring_slot_phrase(game.ring_slots()[slot]) }
            )
        }
    }
}
