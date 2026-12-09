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

use crate::data::{MiddlewareScope, TransformTag, weapon_transform_tag};
use crate::i18n;
use crate::model::{Game, GameHandle, RingSlotKind, RingSlotView};
use crate::sim::synergy::{AstFlags, RING_SYNERGY_EVENT_LOOP_BIT};
use crate::theme;
use crate::ui::live::Pulse;
use crate::ui::surface::{Skin, Surface};
use crate::ui::widgets::{
    CAPTION, CARD_NAME, LABEL, SECTION_LABEL, TechIcon, is_compact, line_box, tier_pips,
};

fn ring_slot_tech_icon(game: &Game, slot: usize) -> Option<usize> {
    match game.ring_slots.get(slot)?.kind {
        RingSlotKind::Middleware(id) => Some(crate::materials::middleware_icon_index(id)),
        _ => None,
    }
}

fn selected_ring_tech_icon(game: &Game, _slot: usize) -> Option<usize> {
    let sel = usize::from(game.selected_ring_slot?);
    ring_slot_tech_icon(game, sel)
}

const SYNERGY_PILLS: &[(u32, Phrase, ColorToken)] = &[
    (AstFlags::RECURSE_SPLIT.0, i18n::SYN_RECURSE, theme::TIER[2]),
    (AstFlags::MEMORY_LEAK.0, i18n::SYN_LEAK, theme::TIER[3]),
    (AstFlags::POINTER_ARC.0, i18n::SYN_ARC, theme::METER_SHIELD),
    (AstFlags::GC_SINGULARITY.0, i18n::SYN_GC, theme::TIER[2]),
    (
        AstFlags::HOT_RELOAD_RAY.0,
        i18n::SYN_RAY,
        ColorToken::Primary,
    ),
    (AstFlags::MULTITHREAD.0, i18n::SYN_FORK, theme::TIER[1]),
    (AstFlags::HOMING.0, i18n::SYN_HOMING, ColorToken::Secondary),
    (AstFlags::COFFEE_SPLASH.0, i18n::SYN_COFFEE, theme::COIN),
    (AstFlags::OIL_IGNITE.0, i18n::SYN_IGNITE, ColorToken::Error),
    (AstFlags::CRYO_FREEZE.0, i18n::SYN_CRYO, theme::METER_SHIELD),
    (
        AstFlags::BREACH_FORCE.0,
        i18n::SYN_BREACH,
        ColorToken::Error,
    ),
    (
        RING_SYNERGY_EVENT_LOOP_BIT,
        i18n::SYN_EVENT_LOOP,
        theme::COIN,
    ),
];

fn has_active_ring_synergies(game: &GameHandle) -> bool {
    let hud = game.hud();
    hud.oom_disaster_resonance
        || SYNERGY_PILLS
            .iter()
            .any(|&(bit, _, _)| (hud.ring_active_flags & bit) != 0)
}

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
    if game.hud().phase != crate::sim::Phase::Shop {
        return false;
    }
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

fn selected_slot(game: &GameHandle) -> Option<RingSlotView> {
    let sel = usize::from(game.selected_ring_slot()?);
    game.ring_slots().get(sel).copied()
}

fn selected_slot_occupied(game: &GameHandle) -> bool {
    selected_slot(game).is_some_and(slot_occupied)
}

fn selected_can_unsafe_cast(game: &GameHandle) -> bool {
    if game.hud().phase != crate::sim::Phase::Shop || game.hud().debt_pct >= 100 {
        return false;
    }
    let Some(sel) = game.selected_ring_slot() else {
        return false;
    };
    let s = usize::from(sel);
    if s >= 6 {
        return false;
    }
    let slots = game.ring_slots();
    let RingSlotKind::Weapon(_) = slots[s].kind else {
        return false;
    };
    let tier = slots[s].tier;
    if tier == 0 || tier >= 4 {
        return false;
    }
    (0..6).any(|i| {
        i != s && matches!(slots[i].kind, RingSlotKind::Weapon(_)) && slots[i].tier == tier
    })
}

fn selected_tag_phrase(game: &GameHandle) -> Phrase {
    match selected_slot(game).map(|s| s.kind) {
        Some(RingSlotKind::Middleware(id)) => i18n::phrase(id.def().tag.def().short),
        Some(RingSlotKind::Weapon(id)) => i18n::phrase(weapon_transform_tag(id).def().short),
        _ => i18n::EMPTY_SLOT,
    }
}

fn selected_scope_phrase(game: &GameHandle) -> Phrase {
    match selected_slot(game).map(|s| s.kind) {
        Some(RingSlotKind::Middleware(id)) => match id.def().scope {
            MiddlewareScope::Downstream => i18n::SCOPE_DOWNSTREAM,
            MiddlewareScope::BothNeighbors => i18n::SCOPE_BOTH,
        },
        _ => i18n::MIDDLEWARE_TAG,
    }
}

fn selected_is_middleware(game: &GameHandle) -> bool {
    matches!(
        selected_slot(game).map(|s| s.kind),
        Some(RingSlotKind::Middleware(_))
    )
}

fn selected_desc_phrase(game: &GameHandle) -> Phrase {
    match selected_slot(game).map(|s| s.kind) {
        Some(RingSlotKind::Middleware(id)) => i18n::phrase(id.def().desc),
        Some(RingSlotKind::Weapon(_)) => {
            if selected_can_unsafe_cast(game) {
                i18n::RING_INSPECT_CAST_HINT
            } else {
                i18n::RING_INSPECT_WEAPON_HINT
            }
        }
        _ => i18n::RING_SWAP_HINT,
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
                    // Live 3-Piece Set Combo progress pills right inside the Shop 6-Ring bar!
                    Row (
                        visible: @width { !is_compact(width) },
                        gap: theme::GAP_XS,
                        align: AlignItems::Center
                    ) {
                        walk ${ TransformTag::ALL.iter().enumerate() } with entry by entry.0 {
                            shop_combo_pill (game.clone(), *entry.1)
                        }
                    }
                }
                Row (gap: theme::GAP_XS, align: AlignItems::Center) {
                    View (
                        visible: ${ selected_can_unsafe_cast(&game) },
                        height: Dimension::px(22),
                        padding: (Dimension::px(8), Dimension::px(0)),
                        align: AlignItems::Center,
                        justify: JustifyContent::Center
                    ) [
                        Surface { skin: Skin::Quiet, accent: ColorToken::Primary },
                        InteractionFeedback,
                    ] on Tap { game.unsafe_cast_selected(); } {
                        Text (
                            style: LABEL,
                            font_size: theme::TEXT_CAPTION,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text_color: theme::COIN,
                            text: ${ i18n::UNSAFE_CAST_BTN }
                        )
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
            // Live compiled AST synergy pills: shows which rule-breaking combos are active on the 6-Ring!
            Row (
                visible: ${ has_active_ring_synergies(&game) },
                width: Dimension::FULL,
                wrap: FlexWrap::Wrap,
                gap: theme::GAP_XS,
                align: AlignItems::Center
            ) [IgnoreHitTest] {
                Text (
                    style: CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ColorToken::OnSurfaceVariant,
                    text: ${ i18n::RING_ACTIVE_COMBOS }
                )
                View (
                    visible: ${ game.hud().oom_disaster_resonance },
                    padding: (Dimension::px(5), Dimension::px(1)),
                    border_radius: theme::RADIUS_CHIP,
                    border_width: 1,
                    border_color: theme::COIN,
                    bg_color: theme::CARD_SELECTED,
                    align: AlignItems::Center,
                    justify: JustifyContent::Center
                ) {
                    Text (
                        style: CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: theme::COIN,
                        text: ${ i18n::SYN_OOM_160 }
                    )
                }
                walk ${ SYNERGY_PILLS.iter().enumerate() } with entry by entry.0 {
                    synergy_combo_pill (game.clone(), entry.1.0, entry.1.1, entry.1.2)
                }
            }
            // Live 6-Ring Slot Inspector: shows tag, scope & full effect of the selected slot.
            Row (
                visible: ${ selected_slot_occupied(&game) },
                width: Dimension::FULL,
                padding: (Dimension::px(8), Dimension::px(3)),
                gap: theme::GAP_SM,
                align: AlignItems::Center
            ) [
                Surface { skin: Skin::Quiet, accent: ColorToken::Primary },
                IgnoreHitTest,
            ] {
                View (
                    visible: ${ selected_is_middleware(&game) },
                    width: Dimension::px(18),
                    height: Dimension::px(18),
                    shrink: 0
                ) [
                    TechIcon {
                        game: game.clone(),
                        slot: 0,
                        resolve: selected_ring_tech_icon,
                    },
                    IgnoreHitTest,
                ]
                Text (
                    style: LABEL,
                    font_size: theme::TEXT_CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: theme::COIN,
                    text: ${ selected_tag_phrase(&game) }
                )
                Text (
                    visible: ${ selected_is_middleware(&game) },
                    style: LABEL,
                    font_size: theme::TEXT_CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: theme::TIER[2],
                    text: ${ selected_scope_phrase(&game) }
                )
                Text (
                    grow: 1,
                    min_width: 0,
                    style: CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ColorToken::OnSurface,
                    text: ${ selected_desc_phrase(&game) }
                )
            }
        }
    }
}

#[compose]
fn synergy_combo_pill(game: model!(Game), bit: u32, label: Phrase, accent: ColorToken) -> Entity {
    ui! {
        Row (
            visible: ${ (game.hud().ring_active_flags & bit) != 0 },
            padding: (Dimension::px(5), Dimension::px(1)),
            border_radius: theme::RADIUS_CHIP,
            border_width: 1,
            border_color: accent,
            bg_color: ColorToken::SurfaceVariant,
            align: AlignItems::Center
        ) [IgnoreHitTest] {
            Text (
                style: CAPTION,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text_color: accent,
                text: ${ label }
            )
        }
    }
}

#[compose]
fn shop_combo_pill(game: model!(Game), tag: TransformTag) -> Entity {
    let idx = tag as usize;
    let bit = tag.bit();
    let short = i18n::phrase(tag.def().short);
    ui! {
        Row (
            visible: ${ game.hud().tag_counts[idx] > 0 || (game.hud().transformations & bit) != 0 },
            padding: (Dimension::px(5), Dimension::px(2)),
            border_radius: theme::RADIUS_CHIP,
            border_width: 1,
            border_color: ${
                if (game.hud().transformations & bit) != 0 {
                    theme::COIN
                } else {
                    theme::EDGE
                }
            },
            bg_color: ${
                if (game.hud().transformations & bit) != 0 {
                    theme::CARD_SELECTED
                } else {
                    ColorToken::SurfaceVariant
                }
            },
            align: AlignItems::Center
        ) [IgnoreHitTest] {
            Text (
                style: CAPTION,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text_color: ${
                    if (game.hud().transformations & bit) != 0 {
                        theme::COIN
                    } else {
                        theme::TIER[1]
                    }
                },
                text: ${ format_args!("{} {}/3", short.get(), game.hud().tag_counts[idx].min(3)) },
                capacity: 14
            )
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
                        Row (
                            visible: ${ matches!(game.ring_slots()[slot].kind, RingSlotKind::Middleware(_)) },
                            gap: 3,
                            align: AlignItems::Center
                        ) {
                            View (
                                width: Dimension::px(16),
                                height: Dimension::px(16),
                                shrink: 0
                            ) [
                                TechIcon {
                                    game: game.clone(),
                                    slot,
                                    resolve: ring_slot_tech_icon,
                                },
                                IgnoreHitTest,
                            ]
                            Text (
                                style: CAPTION,
                                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                                text_color: theme::TIER[2],
                                text: ${ i18n::MIDDLEWARE_TAG }
                            )
                        }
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
