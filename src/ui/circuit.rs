//! 6-Slot Cyber Execution Ring interactive PCB board for Shop & Pause.
//!
//! Full-width machined circuit deck (`#1 -> #2 -> #3 -> #4 -> #5 -> #6 -> #1`)
//! featuring:
//! - Hardware module cards with top neon LED rails, inline telemetry (`+N Buffs`
//!   / middleware short effect / `Unlinked` warning), and live cross-slot signal
//!   highlighting (clicking ANY weapon lights up its upstream middlewares; clicking
//!   ANY middleware lights up its target weapons!).
//! - Tactile inline `<` / `>` quick-shift tabs directly on the selected module
//!   so sliding a plugin around the ring takes a single click (`Q/E` & `LB/RB` too).
//! - Animated glowing cyber bus conduits between slots & a `#6 -> #1` loop-back bus.
//! - Structured 2-line Circuit Inspector Deck with explicit `[< Left]`, `[Right >]`,
//!   `[Swap]`, `[Unsafe Cast]`, and `[Sell +N]` action bar.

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
use crate::ui::live::{Glint, Pulse};
use crate::ui::surface::{Skin, Surface};
use crate::ui::widgets::{
    CAPTION, CAPTION_START, CARD_NAME, LABEL, SECTION_LABEL, TechIcon, is_compact, line_box,
    tier_pips, weapon_damage, weapon_range,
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

const SLOT_H_WIDE: i32 = 60;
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

/// True when `slot` is an active live signal partner (either upstream middleware
/// buffing the selected weapon, OR downstream target weapon of the selected middleware).
fn slot_linked_to_selected(game: &GameHandle, slot: usize) -> bool {
    let _ = game.revision();
    let Some(sel) = game.selected_ring_slot() else {
        return false;
    };
    let sel = usize::from(sel);
    if sel == slot || sel >= 6 {
        return false;
    }
    game.read(|g| match g.ring_slots[sel].kind {
        RingSlotKind::Weapon(_) => {
            let (mods, n) = g.sim.weapon_slot_modifiers(sel);
            mods[..n].iter().flatten().any(|&(ms, _)| ms == slot)
        }
        RingSlotKind::Middleware(_) => {
            let targets = g.sim.ring_slot_targets(sel);
            targets.into_iter().flatten().any(|t| t == slot)
        }
        RingSlotKind::Empty => false,
    })
}

/// At-a-glance bottom telemetry line inside each wide hardware module card.
fn slot_telemetry_line(game: &GameHandle, slot: usize) -> (String, ColorToken) {
    let _ = game.revision();
    let lang = game.lang();
    let s = game.ring_slots()[slot];
    match s.kind {
        RingSlotKind::Weapon(id) => {
            let buff_n = game.read(|g| g.sim.weapon_slot_modifiers(slot).1);
            if buff_n > 0 {
                let txt = match lang {
                    Lang::Zh => format!("+{buff_n} 增幅"),
                    Lang::En => format!("+{buff_n} Buff"),
                };
                (txt, theme::METER_SHIELD)
            } else {
                let dmg = weapon_damage(id, s.tier);
                let txt = match lang {
                    Lang::Zh => format!("伤 {dmg}"),
                    Lang::En => format!("DMG {dmg}"),
                };
                (txt, ColorToken::OnSurfaceVariant)
            }
        }
        RingSlotKind::Middleware(id) => {
            if slot_is_unlinked_middleware(game, slot) {
                let txt = match lang {
                    Lang::Zh => "移至武器旁".to_string(),
                    Lang::En => "Move by Wpn".to_string(),
                };
                (txt, ColorToken::Error)
            } else {
                (i18n::phrase(id.def().short).get().to_string(), theme::COIN)
            }
        }
        RingSlotKind::Empty => {
            if selected_slot_occupied(game) {
                let txt = match lang {
                    Lang::Zh => "点此移入".to_string(),
                    Lang::En => "Move Here".to_string(),
                };
                (txt, theme::METER_SHIELD)
            } else {
                (String::new(), ColorToken::OnSurfaceVariant)
            }
        }
    }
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

/// Core stat/description readout (Row 1 subtitle of the Circuit Inspector Deck).
fn selected_core_stats(game: &GameHandle) -> String {
    let _ = game.revision();
    let lang = game.lang();
    let Some(sel) = game.selected_ring_slot() else {
        return String::new();
    };
    let s = usize::from(sel);
    let Some(slot) = game.ring_slots().get(s).copied() else {
        return String::new();
    };
    match slot.kind {
        RingSlotKind::Weapon(id) => {
            let dmg = weapon_damage(id, slot.tier);
            let rng = weapon_range(id);
            match lang {
                Lang::Zh => format!("伤害 {dmg} · 射程 {rng}"),
                Lang::En => format!("DMG {dmg} · RNG {rng}"),
            }
        }
        RingSlotKind::Middleware(id) => i18n::phrase(id.def().short).get().to_string(),
        RingSlotKind::Empty => String::new(),
    }
}

/// Live signal-flow bus readout (Row 2 of the Circuit Inspector Deck):
/// - Weapon: EXACT list of upstream Middlewares currently buffing it.
/// - Middleware: EXACT target Weapon slot(s) currently receiving its rewrite + rule description.
fn selected_signal_flow(game: &GameHandle) -> (String, ColorToken) {
    let _ = game.revision();
    let Some(sel) = game.selected_ring_slot() else {
        return (
            i18n::RING_INSPECT_EMPTY.get().to_string(),
            ColorToken::OnSurfaceVariant,
        );
    };
    let s = usize::from(sel);
    let Some(slot) = game.ring_slots().get(s).copied() else {
        return (String::new(), ColorToken::OnSurfaceVariant);
    };
    game.read(|g| match slot.kind {
        RingSlotKind::Weapon(_) => {
            let (mods, n) = g.sim.weapon_slot_modifiers(s);
            if n == 0 {
                (
                    i18n::RING_NO_BUFFS.get().to_string(),
                    ColorToken::OnSurfaceVariant,
                )
            } else {
                let mut list = String::new();
                for (i, entry) in mods[..n].iter().flatten().enumerate() {
                    if i > 0 {
                        list.push_str("  +  ");
                    }
                    let (ms, mid) = *entry;
                    list.push_str(&format!(
                        "#{} {}({})",
                        ms + 1,
                        i18n::phrase(mid.def().name).get(),
                        i18n::phrase(mid.def().short).get()
                    ));
                }
                (
                    format!("{} <- {list}", i18n::RING_MODIFIED_BY.get()),
                    theme::METER_SHIELD,
                )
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
                (
                    format!("! {} | {desc}", i18n::RING_NO_TARGETS.get()),
                    ColorToken::Error,
                )
            } else {
                (
                    format!("{} -> {tstr} | {desc}", i18n::RING_TARGETS_PREFIX.get()),
                    theme::COIN,
                )
            }
        }
        RingSlotKind::Empty => (
            i18n::RING_INSPECT_EMPTY.get().to_string(),
            ColorToken::OnSurfaceVariant,
        ),
    })
}

/// Interactive 6-slot clockwise Cyber Execution Ring PCB deck inside Shop & Pause.
#[compose]
pub fn execution_ring_strip(game: model!(Game)) -> Entity {
    ui! {
        Column (
            width: Dimension::FULL,
            padding: (Dimension::px(10), Dimension::px(8)),
            row_gap: 6,
            column_gap: 6,
            align: AlignItems::Stretch,
            border_width: 1,
            border_color: ${
                if game.hud().ring_closed_loop {
                    theme::COIN
                } else {
                    theme::EDGE
                }
            }
        ) [
            Surface { skin: Skin::Well, accent: ColorToken::Primary },
        ] {
            // Top luminous PCB bus accent rail (gold on Closed-Loop, cyan otherwise).
            View (
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::px(2),
                bg_color: ${
                    if game.hud().ring_closed_loop {
                        theme::COIN
                    } else {
                        theme::METER_SHIELD
                    }
                }
            ) [IgnoreHitTest]

            // Header: title, Closed-Loop status/progress, 5-Set Combo pills, and live gesture hint.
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
                        text_color: ${ if game.hud().ring_closed_loop { theme::COIN } else { theme::METER_SHIELD } },
                        text: ${ i18n::RING_CIRCUIT }
                    )
                    // Closed-Loop active badge OR deterministic X/4 link progress machined chip!
                    View (
                        height: Dimension::px(20),
                        padding: Padding::hv_px(7, 0),
                        border_width: 1,
                        border_color: ${
                            if game.hud().ring_closed_loop {
                                theme::COIN
                            } else {
                                theme::EDGE_SOFT
                            }
                        },
                        align: AlignItems::Center,
                        justify: JustifyContent::Center,
                        shrink: 0
                    ) [
                        Surface { skin: Skin::Quiet, accent: theme::COIN },
                        IgnoreHitTest,
                    ] {
                        View (
                            visible: ${ game.hud().ring_closed_loop },
                            position: Position::Absolute,
                            top: 0,
                            left: 0,
                            width: Dimension::FULL,
                            height: Dimension::px(2),
                            bg_color: theme::COIN
                        ) [IgnoreHitTest]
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
                            capacity: 32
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

            // Wide desktop layout: 6 glowing hardware module nodes + animated cyber conduits + `#6 -> #1` return bus!
            Row (
                visible: @width { !is_compact(width) },
                width: Dimension::FULL,
                gap: 0,
                align: AlignItems::Center
            ) {
                walk ${ 0..6usize } with slot by slot {
                    ring_node_wide (game.clone(), slot)
                }
                // Explicit glowing clockwise return bus (`-> #1`) hardware cap.
                View (
                    shrink: 0,
                    height: Dimension::px(38),
                    padding: Padding::hv_px(7, 0),
                    border_width: 1,
                    border_color: ${
                        if game.hud().ring_closed_loop || ring_wraps_active(&game) {
                            theme::COIN
                        } else {
                            theme::EDGE_SOFT
                        }
                    },
                    align: AlignItems::Center,
                    justify: JustifyContent::Center
                ) [
                    Surface { skin: Skin::Quiet, accent: theme::COIN },
                    IgnoreHitTest,
                ] {
                    View (
                        visible: ${ game.hud().ring_closed_loop || ring_wraps_active(&game) },
                        position: Position::Absolute,
                        top: 0,
                        left: 0,
                        width: Dimension::FULL,
                        height: Dimension::px(2),
                        bg_color: theme::COIN
                    ) [IgnoreHitTest]
                    Text (
                        style: LABEL,
                        font_size: theme::TEXT_CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: ${
                            if game.hud().ring_closed_loop || ring_wraps_active(&game) {
                                theme::COIN
                            } else {
                                ColorToken::OnSurfaceVariant
                            }
                        },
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
                Row (
                    visible: ${ game.hud().oom_disaster_resonance },
                    height: Dimension::px(20),
                    padding: Padding::hv_px(6, 0),
                    gap: 4,
                    align: AlignItems::Center,
                    justify: JustifyContent::Center,
                    shrink: 0
                ) [
                    Surface { skin: Skin::Badge, accent: theme::COIN },
                    IgnoreHitTest,
                ] {
                    View (
                        width: Dimension::px(3),
                        height: Dimension::px(3),
                        bg_color: theme::COIN,
                        shrink: 0
                    ) [IgnoreHitTest]
                    Text (
                        style: CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: theme::COIN,
                        text: ${ i18n::SYN_OOM_160 },
                        shrink: 0
                    )
                }
                walk ${ SYNERGY_PILLS.iter().enumerate() } with entry by entry.0 {
                    synergy_combo_pill (game.clone(), entry.1.0, entry.1.1, entry.1.2)
                }
            }

            // Structured 2-Row Circuit Inspector Deck (shown when an occupied slot is selected).
            Column (
                visible: ${ selected_slot_occupied(&game) },
                width: Dimension::FULL,
                padding: (Dimension::px(10), Dimension::px(6)),
                row_gap: 5,
                column_gap: 5,
                align: AlignItems::Stretch,
                border_width: 1,
                border_color: theme::EDGE
            ) [
                Surface { skin: Skin::CardMuted, accent: ColorToken::Primary },
            ] {
                // Row 1: Identity + Core Stats + Tactile 26px Action Bar.
                Row (
                    width: Dimension::FULL,
                    gap: theme::GAP_SM,
                    align: AlignItems::Center,
                    justify: JustifyContent::SpaceBetween
                ) {
                    Row (gap: theme::GAP_XS, align: AlignItems::Center) {
                        View (
                            visible: ${ selected_is_middleware(&game) },
                            width: Dimension::px(20),
                            height: Dimension::px(20),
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
                        View (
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
                                text: ${ selected_tag_phrase(&game) },
                                shrink: 0
                            )
                        }
                        Text (
                            visible: ${ selected_is_middleware(&game) },
                            style: LABEL,
                            font_size: theme::TEXT_CAPTION,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text_color: theme::TIER[2],
                            text: ${ selected_scope_phrase(&game) }
                        )
                        Text (
                            visible: @width { !is_compact(width) },
                            style: CAPTION,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text_color: ColorToken::OnSurfaceVariant,
                            text: ${ selected_core_stats(&game) },
                            capacity: 48
                        )
                    }
                    Row (gap: theme::GAP_XS, align: AlignItems::Center) {
                        // Move 1 step counter-clockwise (`< Left`, wraps #1 -> #6).
                        View (
                            height: Dimension::px(24),
                            padding: (Dimension::px(8), Dimension::px(0)),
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
                            height: Dimension::px(24),
                            padding: (Dimension::px(8), Dimension::px(0)),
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
                            height: Dimension::px(24),
                            padding: (Dimension::px(8), Dimension::px(0)),
                            border_width: ${ if game.ring_swap_armed() { 1 } else { 0 } },
                            border_color: theme::COIN,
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
                            height: Dimension::px(24),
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
                                capacity: 48
                            )
                        }
                        // Explicit Sell with exact coin refund value (`Sell +N`).
                        View (
                            visible: ${ selected_can_sell(&game) },
                            height: Dimension::px(24),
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
                                capacity: 32
                            )
                        }
                    }
                }
                // Row 2: Dedicated Live Signal Flow Bus Line (upstream inputs / downstream targets).
                Text (
                    width: Dimension::FULL,
                    style: CAPTION_START,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ${ selected_signal_flow(&game).1 },
                    text: ${ selected_signal_flow(&game).0 },
                    capacity: 320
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
            height: Dimension::px(20),
            padding: Padding::hv_px(6, 0),
            gap: 4,
            align: AlignItems::Center,
            justify: JustifyContent::Center,
            shrink: 0
        ) [
            Surface { skin: Skin::Badge, accent },
            IgnoreHitTest,
        ] {
            View (
                width: Dimension::px(3),
                height: Dimension::px(3),
                bg_color: accent,
                shrink: 0
            ) [IgnoreHitTest]
            Text (
                style: CAPTION,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text_color: accent,
                text: ${ label },
                shrink: 0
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
            height: Dimension::px(20),
            padding: Padding::hv_px(6, 0),
            border_width: 1,
            border_color: ${
                if (game.hud().transformations & bit) != 0 {
                    theme::COIN
                } else {
                    theme::EDGE
                }
            },
            align: AlignItems::Center,
            justify: JustifyContent::Center,
            shrink: 0
        ) [
            Surface { skin: Skin::Quiet, accent: theme::COIN },
            IgnoreHitTest,
        ] {
            View (
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::px(2),
                bg_color: ${
                    if (game.hud().transformations & bit) != 0 {
                        theme::COIN
                    } else {
                        theme::TIER[1]
                    }
                }
            ) [IgnoreHitTest]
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
                capacity: 16,
                shrink: 0
            )
        }
    }
}

/// Animated luminous circuit bus connector between slot `slot` and `slot + 1`.
#[compose]
fn circuit_bus_connector(game: model!(Game), slot: usize) -> Entity {
    ui! {
        Row (
            visible: ${ slot < 5 },
            shrink: 0,
            width: Dimension::px(18),
            height: Dimension::px(16),
            align: AlignItems::Center,
            justify: JustifyContent::Center,
            gap: 1
        ) [IgnoreHitTest] {
            // Segment 0 of travelling signal pulse.
            View (
                width: Dimension::px(4),
                height: Dimension::px(3),
                bg_color: ${
                    let linked = game.ring_slots()[slot].linked_next;
                    let phase = ((game.clock_ms() / 160) as usize + slot) % 3;
                    if linked && phase == 0 {
                        theme::COIN
                    } else if linked {
                        theme::METER_SHIELD
                    } else {
                        theme::EDGE_SOFT
                    }
                }
            )
            // Segment 1 (center bus node).
            View (
                width: Dimension::px(4),
                height: Dimension::px(5),
                bg_color: ${
                    let linked = game.ring_slots()[slot].linked_next;
                    let phase = ((game.clock_ms() / 160) as usize + slot) % 3;
                    if linked && phase == 1 {
                        theme::COIN
                    } else if linked {
                        theme::METER_SHIELD
                    } else {
                        theme::EDGE_SOFT
                    }
                }
            )
            // Segment 2 (arrow tip into next slot).
            View (
                width: Dimension::px(4),
                height: Dimension::px(3),
                bg_color: ${
                    let linked = game.ring_slots()[slot].linked_next;
                    let phase = ((game.clock_ms() / 160) as usize + slot) % 3;
                    if linked && phase == 2 {
                        theme::COIN
                    } else if linked {
                        theme::METER_SHIELD
                    } else {
                        theme::EDGE_SOFT
                    }
                }
            )
        }
    }
}

#[compose]
fn ring_node_wide(game: model!(Game), slot: usize) -> Entity {
    let focus_slot = RING_FOCUS_BASE + slot as u8;
    ui! {
        Row (grow: 1, min_width: 0, gap: 0, align: AlignItems::Center) {
            Row (
                grow: 1,
                min_width: 0,
                height: Dimension::px(SLOT_H_WIDE),
                align: AlignItems::Stretch,
                border_width: ${
                    if game.selected_ring_slot() == Some(slot as u8)
                        || slot_linked_to_selected(&game, slot)
                    {
                        2
                    } else {
                        1
                    }
                },
                border_color: ${
                    if game.selected_ring_slot() == Some(slot as u8) {
                        theme::COIN
                    } else if slot_linked_to_selected(&game, slot) {
                        theme::METER_SHIELD
                    } else if slot_is_unlinked_middleware(&game, slot) {
                        ColorToken::Error
                    } else if game.ring_swap_armed() && game.selected_ring_slot() != Some(slot as u8) {
                        theme::METER_SHIELD
                    } else {
                        ring_slot_accent(game.ring_slots()[slot])
                    }
                }
            ) [
                Surface { skin: Skin::Slot, accent: ColorToken::Primary },
                InteractionFeedback,
            ] {
                // Top 3px full-width neon LED rail identifying role, link partner, or warning!
                View (
                    position: Position::Absolute,
                    top: 0,
                    left: 0,
                    width: Dimension::FULL,
                    height: Dimension::px(3),
                    bg_color: ${
                        if game.selected_ring_slot() == Some(slot as u8) {
                            theme::COIN
                        } else if slot_linked_to_selected(&game, slot) {
                            theme::METER_SHIELD
                        } else if slot_is_unlinked_middleware(&game, slot) {
                            ColorToken::Error
                        } else {
                            ring_slot_accent(game.ring_slots()[slot])
                        }
                    }
                ) [IgnoreHitTest]

                // Focus / selected / linked-partner ambient pulse halo.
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
                View (
                    position: Position::Absolute,
                    top: 0,
                    left: 0,
                    width: Dimension::FULL,
                    height: Dimension::FULL,
                    visible: ${ slot_linked_to_selected(&game, slot) }
                ) [
                    Glint { game: game.clone(), period_ms: 1600 },
                    IgnoreHitTest,
                ]

                // Inline Left quick-shift tab (`<`) right on the selected occupied module!
                View (
                    visible: ${
                        game.selected_ring_slot() == Some(slot as u8)
                            && slot_occupied(game.ring_slots()[slot])
                    },
                    width: Dimension::px(16),
                    height: Dimension::FULL,
                    align: AlignItems::Center,
                    justify: JustifyContent::Center,
                    bg_color: theme::CARD_SELECTED
                ) [
                    InteractionFeedback,
                ] on Tap { game.move_ring_slot(-1); } {
                    Text (
                        style: LABEL,
                        font_size: theme::TEXT_CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: theme::COIN,
                        text: "<"
                    )
                }

                // Center clickable telemetry body (clicking selects / swaps cleanly).
                Column (
                    grow: 1,
                    min_width: 0,
                    height: Dimension::FULL,
                    padding: Padding {
                        top: Dimension::px(5),
                        right: Dimension::px(4),
                        bottom: Dimension::px(3),
                        left: Dimension::px(4),
                    },
                    align: AlignItems::Center,
                    justify: JustifyContent::SpaceBetween
                ) on Tap { game.tap_ring_slot(slot); } {
                    // Row 1: Slot badge (#1..#6) + Tier Pips OR Middleware TechIcon & Scope.
                    Row (width: Dimension::FULL, align: AlignItems::Center, justify: JustifyContent::SpaceBetween) [IgnoreHitTest] {
                        Text (
                            style: LABEL,
                            font_size: theme::TEXT_CAPTION,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text_color: ${
                                if game.selected_ring_slot() == Some(slot as u8) {
                                    theme::COIN
                                } else if slot_linked_to_selected(&game, slot) {
                                    theme::METER_SHIELD
                                } else {
                                    ColorToken::OnSurfaceVariant
                                }
                            },
                            text: ${ format_args!("#{}", slot + 1) },
                            capacity: 4
                        )
                        Row (
                            visible: ${ matches!(game.ring_slots()[slot].kind, RingSlotKind::Middleware(_)) },
                            gap: 2,
                            align: AlignItems::Center
                        ) {
                            View (
                                width: Dimension::px(14),
                                height: Dimension::px(14),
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

                    // Row 2: Crisp module name.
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

                    // Row 3: At-a-glance live telemetry (`+3 增幅`, `分裂 x2`, `移至武器旁`, `点此移入`).
                    Text (
                        style: CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: ${ slot_telemetry_line(&game, slot).1 },
                        text: ${ slot_telemetry_line(&game, slot).0 },
                        capacity: 28
                    )
                }

                // Inline Right quick-shift tab (`>`) right on the selected occupied module!
                View (
                    visible: ${
                        game.selected_ring_slot() == Some(slot as u8)
                            && slot_occupied(game.ring_slots()[slot])
                    },
                    width: Dimension::px(16),
                    height: Dimension::FULL,
                    align: AlignItems::Center,
                    justify: JustifyContent::Center,
                    bg_color: theme::CARD_SELECTED
                ) [
                    InteractionFeedback,
                ] on Tap { game.move_ring_slot(1); } {
                    Text (
                        style: LABEL,
                        font_size: theme::TEXT_CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: theme::COIN,
                        text: ">"
                    )
                }
            }
            circuit_bus_connector (game.clone(), slot)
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
                } else if slot_linked_to_selected(&game, slot) {
                    theme::METER_SHIELD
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
