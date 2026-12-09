//! 6-Slot Execution Ring interactive strip for Shop & Pause inspection.
//!
//! Full-width clockwise ring (`#1 -> #2 -> #3 -> #4 -> #5 -> #6 -> #1`) with
//! live signal link indicators, Closed-Loop progress (`X/4` -> `-15% CD`),
//! unlinked-middleware warnings, safe Select-to-Inspect (never accidental swap),
//! deterministic compiled AST readout, and explicit `[< Left]` / `[Right >]` /
//! `[Swap]` / `[Unsafe Cast]` / `[Sell +N]` action bar.

use mirui::core::i18n::Phrase;
use mirui::core::model::ModelHandle;
use mirui::prelude::*;
use mirui::ui::widgets::Text;
use mirui::ui::{IgnoreHitTest, InteractionFeedback};

use crate::data::{MiddlewareScope, TransformTag, weapon_transform_tag};
use crate::i18n::{self, Lang};
use crate::input::InputMode;
use crate::model::{Game, GameHandle, RingSlotKind, RingSlotView};
use crate::sim::synergy::{AstFlags, RING_SYNERGY_EVENT_LOOP_BIT};
use crate::theme;
use crate::ui::live::Pulse;
use crate::ui::surface::{Skin, Surface};
use crate::ui::widgets::{
    CAPTION, CARD_NAME, LABEL, SECTION_LABEL, TechIcon, is_compact, line_box, tier_pips,
    weapon_damage, weapon_range,
};

/// Base `Game::focus_index` for the 6-Ring slots (`10..=15`) in Shop & Pause.
pub const RING_FOCUS_BASE: u8 = 10;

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

const SLOT_H_WIDE: i32 = 48;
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

fn slot_is_unlinked_middleware(game: &GameHandle, slot: usize) -> bool {
    let _ = game.revision();
    let s = game.ring_slots()[slot];
    if !matches!(s.kind, RingSlotKind::Middleware(_)) {
        return false;
    }
    game.read(|g| {
        let t = g.sim.ring_slot_targets(slot);
        t[0].is_none() && t[1].is_none()
    })
}

fn ring_wraps_active(game: &GameHandle) -> bool {
    let _ = game.revision();
    game.read(|g| g.sim.ring_wraps_to_first())
}

fn selected_slot(game: &GameHandle) -> Option<RingSlotView> {
    let sel = usize::from(game.selected_ring_slot()?);
    game.ring_slots().get(sel).copied()
}

fn selected_slot_occupied(game: &GameHandle) -> bool {
    selected_slot(game).is_some_and(slot_occupied)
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

fn selected_sell_label(game: &GameHandle) -> String {
    let _ = game.revision();
    let Some(sel) = game.selected_ring_slot() else {
        return i18n::SELL.get().to_string();
    };
    let refund = game.read(|g| g.sim.ring_slot_sell_value(usize::from(sel)));
    format!("{} +{refund}", i18n::SELL.get())
}

fn selected_can_unsafe_cast(game: &GameHandle) -> bool {
    let _ = game.revision();
    if game.hud().phase != crate::sim::Phase::Shop || game.hud().debt_pct >= 100 {
        return false;
    }
    let Some(sel) = game.selected_ring_slot() else {
        return false;
    };
    game.read(|g| g.sim.unsafe_cast_partner(usize::from(sel)).is_some())
}

fn selected_unsafe_cast_label(game: &GameHandle) -> String {
    let _ = game.revision();
    let lang = game.lang();
    let Some(sel) = game.selected_ring_slot() else {
        return i18n::UNSAFE_CAST_BTN.get().to_string();
    };
    let s = usize::from(sel);
    game.read(|g| {
        let Some((partner, _, tier)) = g.sim.unsafe_cast_partner(s) else {
            return i18n::UNSAFE_CAST_BTN.get().to_string();
        };
        let debt = g.sim.preview_tech_debt(20, true);
        let next_t = tier + 1;
        match lang {
            Lang::Zh => format!("硬合 #{}+#{}->T{next_t}(+{debt}%债)", s + 1, partner + 1),
            Lang::En => format!("Cast #{}+#{}->T{next_t}(+{debt}%)", s + 1, partner + 1),
        }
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

fn selected_header_title(game: &GameHandle) -> String {
    let _ = game.revision();
    let Some(sel) = game.selected_ring_slot() else {
        return String::new();
    };
    let s = usize::from(sel);
    let Some(slot) = game.ring_slots().get(s).copied() else {
        return String::new();
    };
    match slot.kind {
        RingSlotKind::Weapon(id) => format!(
            "#{} {} T{}",
            s + 1,
            i18n::phrase(id.def().name).get(),
            slot.tier.max(1)
        ),
        RingSlotKind::Middleware(id) => format!(
            "#{} {} T{}",
            s + 1,
            i18n::phrase(id.def().name).get(),
            slot.tier.max(1)
        ),
        RingSlotKind::Empty => format!("#{} {}", s + 1, i18n::EMPTY_SLOT.get()),
    }
}

/// Deterministic compiled readout for the selected 6-Ring slot:
/// - For a Weapon: base dmg/range + EXACT list of Middleware slots currently buffing it.
/// - For a Middleware: EXACT target weapon slot(s) currently receiving its rewrite + rule description.
fn selected_compiled_detail(game: &GameHandle) -> String {
    let _ = game.revision();
    let lang = game.lang();
    let Some(sel) = game.selected_ring_slot() else {
        return i18n::RING_INSPECT_EMPTY.get().to_string();
    };
    let s = usize::from(sel);
    let Some(slot) = game.ring_slots().get(s).copied() else {
        return String::new();
    };
    game.read(|g| match slot.kind {
        RingSlotKind::Weapon(id) => {
            let dmg = weapon_damage(id, slot.tier);
            let rng = weapon_range(id);
            let (mods, n) = g.sim.weapon_slot_modifiers(s);
            let stat_str = match lang {
                Lang::Zh => format!("伤害 {dmg} · 射程 {rng}"),
                Lang::En => format!("DMG {dmg} · RNG {rng}"),
            };
            if n == 0 {
                format!("{stat_str} | {}", i18n::RING_NO_BUFFS.get())
            } else {
                let mut list = String::new();
                for (i, entry) in mods[..n].iter().flatten().enumerate() {
                    if i > 0 {
                        list.push_str(", ");
                    }
                    let (ms, mid) = *entry;
                    list.push_str(&format!(
                        "#{} {}({})",
                        ms + 1,
                        i18n::phrase(mid.def().name).get(),
                        i18n::phrase(mid.def().short).get()
                    ));
                }
                format!("{stat_str} | {}: {list}", i18n::RING_MODIFIED_BY.get())
            }
        }
        RingSlotKind::Middleware(id) => {
            let targets = g.sim.ring_slot_targets(s);
            let desc = i18n::phrase(id.def().desc).get();
            let mut tstr = String::new();
            for t in targets.into_iter().flatten() {
                if !tstr.is_empty() {
                    tstr.push_str(" + ");
                }
                if let Some(RingSlotKind::Weapon(wid)) = g.ring_slots.get(t).map(|r| r.kind) {
                    tstr.push_str(&format!(
                        "#{} {}",
                        t + 1,
                        i18n::phrase(wid.def().name).get()
                    ));
                }
            }
            if tstr.is_empty() {
                format!("{} | {desc}", i18n::RING_NO_TARGETS.get())
            } else {
                format!("{} -> {tstr} | {desc}", i18n::RING_TARGETS_PREFIX.get())
            }
        }
        RingSlotKind::Empty => i18n::RING_INSPECT_EMPTY.get().to_string(),
    })
}

/// Interactive 6-slot clockwise Execution Ring strip inside Shop & Pause panels.
#[compose]
pub fn execution_ring_strip(game: model!(Game)) -> Entity {
    ui! {
        Column (
            width: Dimension::FULL,
            row_gap: theme::GAP_XS,
            column_gap: theme::GAP_XS,
            align: AlignItems::Stretch
        ) {
            // Header: title, Closed-Loop status/progress, and 5-Set Combo pills.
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
                    // Closed-Loop active badge OR deterministic X/4 link progress pill!
                    View (
                        padding: (Dimension::px(6), Dimension::px(1)),
                        border_radius: theme::RADIUS_CHIP,
                        border_width: 1,
                        border_color: ${
                            if game.hud().ring_closed_loop {
                                theme::COIN
                            } else {
                                theme::EDGE_SOFT
                            }
                        },
                        bg_color: ${
                            if game.hud().ring_closed_loop {
                                theme::CARD_SELECTED
                            } else {
                                ColorToken::SurfaceVariant
                            }
                        },
                        align: AlignItems::Center,
                        justify: JustifyContent::Center
                    ) [IgnoreHitTest] {
                        Text (
                            style: LABEL,
                            font_size: theme::TEXT_CAPTION,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text_color: ${
                                if game.hud().ring_closed_loop {
                                    theme::COIN
                                } else {
                                    ColorToken::OnSurfaceVariant
                                }
                            },
                            text: ${
                                if game.hud().ring_closed_loop {
                                    i18n::CLOSED_LOOP.get().to_string()
                                } else {
                                    format!(
                                        "{} {}/4",
                                        i18n::RING_LINKS_PROGRESS.get(),
                                        game.hud().ring_link_count.min(4)
                                    )
                                }
                            },
                            capacity: 20
                        )
                    }
                    // Live 3-Piece Set Combo progress pills right inside the 6-Ring bar.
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
                Text (
                    visible: @width { !is_compact(width) },
                    style: CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ${
                        if game.ring_swap_armed() {
                            theme::COIN
                        } else {
                            ColorToken::OnSurfaceVariant
                        }
                    },
                    text: ${
                        if game.ring_swap_armed() {
                            i18n::RING_SWAP_ARMED
                        } else {
                            i18n::RING_SWAP_HINT
                        }
                    }
                )
            }
            // Wide desktop layout: all 6 clockwise slots stretched full-width + wrap `#6 -> #1` pill!
            Row (
                visible: @width { !is_compact(width) },
                width: Dimension::FULL,
                gap: theme::GAP_XS,
                align: AlignItems::Center
            ) {
                walk ${ 0..6usize } with slot by slot {
                    ring_node_wide (game.clone(), slot)
                }
                // Explicit clockwise loop-back badge showing #6 wraps back to #1!
                View (
                    shrink: 0,
                    height: Dimension::px(24),
                    padding: (Dimension::px(5), Dimension::px(0)),
                    border_radius: theme::RADIUS_CHIP,
                    border_width: 1,
                    border_color: ${ if ring_wraps_active(&game) { theme::COIN } else { theme::EDGE_SOFT } },
                    bg_color: ColorToken::SurfaceVariant,
                    align: AlignItems::Center,
                    justify: JustifyContent::Center
                ) [IgnoreHitTest] {
                    Text (
                        style: CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: ${ if ring_wraps_active(&game) { theme::COIN } else { ColorToken::OnSurfaceVariant } },
                        text: ${ i18n::RING_WRAP_LOOP }
                    )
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
            // Live compiled AST synergy pills.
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
            // Rich 6-Ring Slot Inspector & Safe Action Bar (shown when an occupied ring slot is selected).
            Column (
                visible: ${ selected_slot_occupied(&game) },
                width: Dimension::FULL,
                padding: (Dimension::px(10), Dimension::px(6)),
                row_gap: 4,
                column_gap: 4,
                align: AlignItems::Stretch
            ) [
                Surface { skin: Skin::Well, accent: ColorToken::Primary },
            ] {
                // Row 1: Identity + Set Tag + Explicit Safe Reorder / Cast / Sell buttons.
                Row (
                    width: Dimension::FULL,
                    gap: theme::GAP_SM,
                    align: AlignItems::Center,
                    justify: JustifyContent::SpaceBetween
                ) {
                    Row (gap: theme::GAP_XS, align: AlignItems::Center) {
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
                            text_color: ColorToken::OnSurface,
                            text: ${ selected_header_title(&game) },
                            capacity: 40
                        )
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
                    }
                    Row (gap: theme::GAP_XS, align: AlignItems::Center) {
                        // Move 1 step counter-clockwise (`< Left`, wraps #1 -> #6).
                        View (
                            height: Dimension::px(22),
                            padding: (Dimension::px(7), Dimension::px(0)),
                            align: AlignItems::Center,
                            justify: JustifyContent::Center
                        ) [
                            Surface { skin: Skin::Quiet, accent: ColorToken::Primary },
                            InteractionFeedback,
                        ] on Tap { game.move_ring_slot(-1); } {
                            Text (
                                style: LABEL,
                                font_size: theme::TEXT_CAPTION,
                                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                                text: ${ i18n::RING_MOVE_LEFT }
                            )
                        }
                        // Move 1 step clockwise (`Right >`, wraps #6 -> #1).
                        View (
                            height: Dimension::px(22),
                            padding: (Dimension::px(7), Dimension::px(0)),
                            align: AlignItems::Center,
                            justify: JustifyContent::Center
                        ) [
                            Surface { skin: Skin::Quiet, accent: ColorToken::Primary },
                            InteractionFeedback,
                        ] on Tap { game.move_ring_slot(1); } {
                            Text (
                                style: LABEL,
                                font_size: theme::TEXT_CAPTION,
                                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                                text: ${ i18n::RING_MOVE_RIGHT }
                            )
                        }
                        // Direct jump-swap arm toggle.
                        View (
                            visible: @width { !is_compact(width) },
                            height: Dimension::px(22),
                            padding: (Dimension::px(7), Dimension::px(0)),
                            align: AlignItems::Center,
                            justify: JustifyContent::Center
                        ) [
                            Surface { skin: Skin::Quiet, accent: ColorToken::Secondary },
                            InteractionFeedback,
                        ] on Tap { game.toggle_ring_swap_arm(); } {
                            Text (
                                style: LABEL,
                                font_size: theme::TEXT_CAPTION,
                                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                                text_color: ${
                                    if game.ring_swap_armed() {
                                        theme::COIN
                                    } else {
                                        ColorToken::OnSurface
                                    }
                                },
                                text: ${
                                    if game.ring_swap_armed() {
                                        i18n::RING_SWAP_ARMED
                                    } else {
                                        i18n::RING_SWAP_BTN
                                    }
                                }
                            )
                        }
                        // Deterministic Unsafe Cast with exact partner & mitigated debt preview.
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
                                text: ${ selected_unsafe_cast_label(&game) },
                                capacity: 32
                            )
                        }
                        // Explicit Sell with exact coin refund value (`Sell +N`).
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
                                text: ${ selected_sell_label(&game) },
                                capacity: 20
                            )
                        }
                    }
                }
                // Row 2: Live compiled AST readout (exact buff sources / exact targets).
                Text (
                    width: Dimension::FULL,
                    style: CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ColorToken::OnSurface,
                    text: ${ selected_compiled_detail(&game) },
                    capacity: 128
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
    let focus_slot = RING_FOCUS_BASE + slot as u8;
    ui! {
        Row (grow: 1, min_width: 0, gap: theme::GAP_XS, align: AlignItems::Center) {
            View (
                grow: 1,
                min_width: 0,
                height: Dimension::px(SLOT_H_WIDE),
                padding: Padding::px(theme::GAP_XS),
                align: AlignItems::Center,
                justify: JustifyContent::Center,
                border_width: ${
                    if game.selected_ring_slot() == Some(slot as u8) { 2 } else { 1 }
                },
                border_color: ${
                    if game.selected_ring_slot() == Some(slot as u8) {
                        theme::COIN
                    } else {
                        ring_slot_accent(game.ring_slots()[slot])
                    }
                }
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
                    visible: ${
                        game.selected_ring_slot() == Some(slot as u8)
                            || (game.focus_index() == focus_slot && game.input_mode() != InputMode::Touch)
                    }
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
                                width: Dimension::px(15),
                                height: Dimension::px(15),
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
                                text_color: ${
                                    if slot_is_unlinked_middleware(&game, slot) {
                                        ColorToken::Error
                                    } else {
                                        theme::TIER[2]
                                    }
                                },
                                text: ${
                                    if slot_is_unlinked_middleware(&game, slot) {
                                        i18n::RING_UNLINKED
                                    } else if let RingSlotKind::Middleware(id) = game.ring_slots()[slot].kind {
                                        match id.def().scope {
                                            MiddlewareScope::Downstream => i18n::SCOPE_DOWNSTREAM,
                                            MiddlewareScope::BothNeighbors => i18n::SCOPE_BOTH,
                                        }
                                    } else {
                                        i18n::MIDDLEWARE_TAG
                                    }
                                }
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
                shrink: 0,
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
    let focus_slot = RING_FOCUS_BASE + slot as u8;
    ui! {
        View (
            grow: 1,
            min_width: 0,
            height: Dimension::px(SLOT_H_COMPACT),
            padding: (Dimension::px(4), Dimension::px(0)),
            align: AlignItems::Center,
            justify: JustifyContent::Center,
            border_width: 1,
            border_color: ${
                if game.selected_ring_slot() == Some(slot as u8) {
                    theme::COIN
                } else {
                    ring_slot_accent(game.ring_slots()[slot])
                }
            }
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
                visible: ${
                    game.selected_ring_slot() == Some(slot as u8)
                        || (game.focus_index() == focus_slot && game.input_mode() != InputMode::Touch)
                }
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
