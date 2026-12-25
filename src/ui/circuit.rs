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

pub mod drag;
pub use drag::RingDrag;
use drag::{Board, RingCell, drag_outline};
use mirui::core::i18n::Phrase;
use mirui::core::model::ModelHandle;
use mirui::prelude::*;
use mirui::ui::layout::FlexDirection;
use mirui::ui::{IgnoreHitTest, InteractionFeedback};

use crate::data::{MiddlewareScope, TransformTag, weapon_transform_tag};
use crate::i18n::{self, Lang};
use crate::input::InputMode;
use crate::model::{Game, GameHandle, RingSlotKind, RingSlotView};
use crate::sim::synergy::{AstFlags, RING_SYNERGY_EVENT_LOOP_BIT};
use crate::sim::{EDGE_CRIT, EDGE_HEAT, EDGE_SHOCK, RingEntry};
use crate::theme;
use crate::ui::live::{Glint, Pulse};
use crate::ui::shop::{ShopHoverTarget, on_shop_target_hover};
use crate::ui::surface::{Skin, Surface, alpha, fill};
use crate::ui::widgets::{
    CAPTION, CARD_NAME, LABEL, SECTION_LABEL, TechIcon, is_compact, line_box, tier_pips,
    weapon_damage, weapon_range,
};

/// Base `Game::focus_index` for the 6-Ring slots (`10..=15`) in Shop & Pause.
pub const RING_FOCUS_BASE: u8 = 10;

pub fn ring_slot_tech_icon(game: &Game, slot: usize) -> Option<usize> {
    match game.ring_slots.get(slot)?.kind {
        RingSlotKind::Middleware(id) => Some(crate::materials::middleware_icon_index(id)),
        _ => None,
    }
}

/// Active 6-Ring slot currently inspected by mouse hover (in Shop), pinned click,
/// or keyboard/gamepad focus — drives live linked-partner highlighting & inspector.
pub fn inspected_ring_slot(game: &GameHandle) -> Option<usize> {
    if game.hud().phase == crate::sim::Phase::Shop
        && let Some(h) = game.shop_hover().get()
    {
        return (RING_FOCUS_BASE..RING_FOCUS_BASE + 6)
            .contains(&h)
            .then(|| usize::from(h - RING_FOCUS_BASE));
    }
    let f = game.focus_index();
    if game.input_mode() != InputMode::Touch && (RING_FOCUS_BASE..RING_FOCUS_BASE + 6).contains(&f)
    {
        return Some(usize::from(f - RING_FOCUS_BASE));
    }
    if let Some(sel) = game.selected_ring_slot() {
        return Some(usize::from(sel));
    }
    None
}

fn selected_ring_tech_icon(game: &Game, _slot: usize) -> Option<usize> {
    let sel = usize::from(game.selected_ring_slot?);
    ring_slot_tech_icon(game, sel)
}

pub(super) const SYNERGY_PILLS: &[(u32, Phrase, ColorToken)] = &[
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

const SLOT_H_WIDE: i32 = 54;
const SLOT_H_STUDIO: i32 = 104;
const SLOT_H_COMPACT: i32 = 30;

pub fn occupied_ring_count(game: &GameHandle) -> usize {
    let _ = game.revision();
    game.ring_slots()
        .iter()
        .filter(|s| slot_occupied(**s))
        .count()
}

pub fn unlinked_middleware_count(game: &GameHandle) -> usize {
    let _ = game.revision();
    (0..6)
        .filter(|&slot| slot_is_unlinked_middleware(game, slot))
        .count()
}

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

pub fn slot_occupied(slot: RingSlotView) -> bool {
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

/// True when `slot` is an active live signal partner (upstream middleware
/// buffing the hovered/selected weapon, downstream target weapon, OR upstream
/// weapon sending a Heat/Shock/Crit signal into the hovered/selected weapon).
pub(super) fn slot_linked_to_selected(game: &GameHandle, slot: usize) -> bool {
    let _ = game.revision();
    let Some(sel) = inspected_ring_slot(game) else {
        return false;
    };
    if sel == slot || sel >= 6 {
        return false;
    }
    game.read(|g| match g.ring_slots[sel].kind {
        RingSlotKind::Weapon(_) => {
            let (mods, n) = g.sim.weapon_slot_modifiers(sel);
            let f = g.sim.transfer(sel);
            // Guard `RingEntry::Weapon(_)` so a Middleware's `Transfer { to: 0 }`
            // never falsely highlights slot #1 when inspecting weapon #1.
            let upstream_weapon = matches!(g.sim.ring_entry(slot), RingEntry::Weapon(_)) && {
                let uf = g.sim.transfer(slot);
                uf.active() && usize::from(uf.to) == sel
            };
            mods[..n].iter().flatten().any(|&(ms, _)| ms == slot)
                || (f.active() && usize::from(f.to) == slot)
                || upstream_weapon
        }
        RingSlotKind::Middleware(_) => {
            let targets = g.sim.ring_slot_targets(sel);
            targets.into_iter().flatten().any(|t| t == slot)
        }
        RingSlotKind::Empty => false,
    })
}

/// Geometry variant for the zero-footprint [`RingBusOverlay`] pixel conduit painter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RingBusLayout {
    /// Desktop 1×6 wide horizontal board (`studio = true` in Shop, `false` in Pause).
    WideRow { studio: bool },
    /// Mobile `mobile_studio` 2-col × 3-row card grid (`[#1,#2]/[#3,#4]/[#5,#6]`).
    MobileStudio,
    /// Compact pause 3-col × 2-row strip (`[#1,#2,#3]/[#4,#5,#6]`).
    CompactPause,
}

/// Zero-footprint `Position::Absolute` + `IgnoreHitTest` leaf view painting animated
/// pixel-art PCB data conduits, CW/CCW directional chevrons, and `#6 -> #1` return
/// bus pulses without triggering parent layout rebuilds.
#[component]
pub struct RingBusOverlay {
    pub game: model!(Game),
    pub layout: RingBusLayout,
}

fn edge_colors(bits: u8, ccw: bool) -> (Color, Color) {
    if bits == 0 {
        return (
            Color::rgba(74, 84, 122, 92),
            Color::rgba(128, 138, 178, 120),
        );
    }
    if ccw {
        return (
            Color::rgba(196, 132, 255, 225),
            Color::rgba(250, 228, 255, 255),
        );
    }
    if (bits & EDGE_SHOCK) != 0 {
        (
            Color::rgba(76, 234, 255, 235),
            Color::rgba(226, 254, 255, 255),
        )
    } else if (bits & EDGE_HEAT) != 0 {
        (
            Color::rgba(255, 138, 52, 235),
            Color::rgba(255, 234, 168, 255),
        )
    } else if (bits & EDGE_CRIT) != 0 {
        (
            Color::rgba(250, 204, 72, 235),
            Color::rgba(255, 246, 198, 255),
        )
    } else {
        (
            Color::rgba(104, 224, 244, 225),
            Color::rgba(255, 224, 118, 255),
        )
    }
}

fn draw_px(
    paint: &mut mirui::ui::view::PaintCtx<'_>,
    transform: mirui::types::Transform,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    color: Color,
) {
    if w <= 0 || h <= 0 || color.a == 0 {
        return;
    }
    fill(
        paint,
        transform,
        Rect::new(
            Fixed::from_int(x),
            Fixed::from_int(y),
            Fixed::from_int(w),
            Fixed::from_int(h),
        ),
        color,
        Fixed::ZERO,
    );
}

fn draw_chevron_h(
    paint: &mut mirui::ui::view::PaintCtx<'_>,
    transform: mirui::types::Transform,
    tip_x: i32,
    mid_y: i32,
    dir: i32,
    color: Color,
) {
    // Crisp 3-step pixel arrowhead pointing right (`dir = 1`) or left (`dir = -1`).
    let px = if dir > 0 { tip_x - 2 } else { tip_x };
    draw_px(paint, transform, px, mid_y - 1, 2, 2, color);
    draw_px(paint, transform, px - dir * 2, mid_y - 2, 2, 4, color);
    draw_px(paint, transform, px - dir * 4, mid_y - 3, 2, 2, color);
    draw_px(paint, transform, px - dir * 4, mid_y + 1, 2, 2, color);
}

fn draw_packet(
    paint: &mut mirui::ui::view::PaintCtx<'_>,
    transform: mirui::types::Transform,
    cx: i32,
    cy: i32,
    trace: Color,
    core: Color,
) {
    draw_px(paint, transform, cx - 3, cy - 2, 6, 4, alpha(trace, 128));
    draw_px(paint, transform, cx - 2, cy - 1, 4, 2, core);
}

#[view(component = RingBusOverlay, name = "RingBusOverlay", priority = 64)]
pub fn paint_ring_bus(
    bus: component!(),
    game: model!(component.game, watch(clock_ms, revision)),
    paint: paint!(),
) {
    if bus.layout == RingBusLayout::MobileStudio && game.selected_item_index.is_some() {
        return;
    }
    let rect = paint.rect();
    let transform = paint.transform();
    let rx = rect.x.round().to_int();
    let ry = rect.y.round().to_int();
    let rw = rect.w.round().to_int();
    let rh = rect.h.round().to_int();
    if rw < 32 || rh < 20 {
        return;
    }
    let flow = game.sim.ring_edge_flow();
    let clock = game.clock_ms;
    let t_q8 = ((clock / 6) % 256) as i32; // smooth ~1.5s cycle
    let gold = Color::rgba(255, 214, 92, 240);
    let gold_core = Color::rgba(255, 248, 208, 255);

    match bus.layout {
        RingBusLayout::WideRow { .. } => {
            // 6 equal-stride columns where slots 0..5 reserve an 18px connector gap on their right.
            let mid_y = ry + rh / 2;
            for s in 0..5usize {
                let gap_right = rx + (rw * (s as i32 + 1)) / 6;
                let gap_left = gap_right - 18;
                let cw_bits = flow.cw[s];
                let ccw_bits = flow.ccw[s + 1];
                let bidir = cw_bits != 0 && ccw_bits != 0;

                // Clockwise channel (`s -> s + 1`).
                let y_cw = if bidir { mid_y - 4 } else { mid_y };
                let (trace, core) = edge_colors(cw_bits, false);
                let rail_col = if flow.closed_loop && cw_bits != 0 {
                    gold
                } else {
                    trace
                };
                draw_px(
                    &mut *paint,
                    transform,
                    gap_left + 1,
                    y_cw - 1,
                    13,
                    2,
                    rail_col,
                );
                draw_chevron_h(&mut *paint, transform, gap_right - 1, y_cw, 1, rail_col);
                if cw_bits != 0 {
                    let phase = ((clock / 14 + s as u64 * 17) % 100) as i32;
                    let px = gap_left + 2 + (12 * phase) / 100;
                    let pkt_core = if flow.closed_loop { gold_core } else { core };
                    draw_packet(&mut *paint, transform, px, y_cw, rail_col, pkt_core);
                }

                // Counter-clockwise back-link channel (`s + 1 -> s`, BothNeighbors middleware).
                if ccw_bits != 0 {
                    let y_ccw = if bidir { mid_y + 4 } else { mid_y };
                    let (ctrace, ccore) = edge_colors(ccw_bits, true);
                    draw_px(
                        &mut *paint,
                        transform,
                        gap_left + 4,
                        y_ccw - 1,
                        13,
                        2,
                        ctrace,
                    );
                    draw_chevron_h(&mut *paint, transform, gap_left + 1, y_ccw, -1, ctrace);
                    let phase = ((clock / 14 + s as u64 * 23) % 100) as i32;
                    let px = gap_right - 3 - (12 * phase) / 100;
                    draw_packet(&mut *paint, transform, px, y_ccw, ctrace, ccore);
                }
            }

            // Bottom `#6 <-> #1` return bus running cleanly in the existing bottom well margin.
            let wrap_cw = flow.cw[5];
            let wrap_ccw = flow.ccw[0];
            let x_first = rx + rw / 12;
            let x_last = rx + (rw * 11) / 12;
            let span = (x_last - x_first).max(16);
            let bus_y = ry + rh + 3;
            if wrap_cw != 0 || wrap_ccw != 0 || flow.closed_loop {
                let is_ccw_only = wrap_cw == 0 && wrap_ccw != 0;
                let (mut wtrace, mut wcore) = if is_ccw_only {
                    edge_colors(wrap_ccw, true)
                } else {
                    edge_colors(wrap_cw, false)
                };
                if flow.closed_loop {
                    wtrace = gold;
                    wcore = gold_core;
                }
                // Vertical solder pins dropping from #6 and rising into #1.
                draw_px(&mut *paint, transform, x_last - 1, ry + rh, 2, 4, wtrace);
                draw_px(&mut *paint, transform, x_first - 1, ry + rh, 2, 4, wtrace);
                draw_px(
                    &mut *paint,
                    transform,
                    x_first,
                    bus_y,
                    span,
                    2,
                    alpha(wtrace, 190),
                );
                // Directional chevron at the receiving slot pin.
                if is_ccw_only {
                    draw_chevron_h(&mut *paint, transform, x_last - 4, bus_y + 1, 1, wtrace);
                } else {
                    draw_chevron_h(&mut *paint, transform, x_first + 4, bus_y + 1, -1, wtrace);
                }
                // Two evenly spaced glowing data packets gliding along the return bus.
                for k in 0..2 {
                    let p = (t_q8 + k * 128) & 255;
                    let px = if is_ccw_only {
                        x_first + (span * p) / 256
                    } else {
                        x_last - (span * p) / 256
                    };
                    draw_packet(&mut *paint, transform, px, bus_y + 1, wtrace, wcore);
                }
            } else {
                // Subtle etched copper PCB baseline showing #6 loops back to #1.
                let dim = Color::rgba(68, 76, 112, 72);
                draw_px(&mut *paint, transform, x_last - 1, ry + rh, 2, 3, dim);
                draw_px(&mut *paint, transform, x_first - 1, ry + rh, 2, 3, dim);
                draw_px(&mut *paint, transform, x_first, bus_y, span, 1, dim);
            }
        }
        RingBusLayout::MobileStudio => {
            let tile_w = (rw - 4) / 2;
            let tile_h = (rh - 8) / 3;
            if tile_w < 116 {
                // Ultra-narrow phone fallback: crisp 2px top accent rail per linked row.
                for row in 0..3usize {
                    let s = row * 2;
                    let bits = flow.cw[s] | flow.ccw[s + 1];
                    if bits != 0 || flow.closed_loop {
                        let (col, _) = if flow.closed_loop {
                            (gold, gold_core)
                        } else if flow.cw[s] == 0 && flow.ccw[s + 1] != 0 {
                            edge_colors(flow.ccw[s + 1], true)
                        } else {
                            edge_colors(flow.cw[s], false)
                        };
                        let y = ry + row as i32 * (tile_h + 4);
                        draw_px(
                            &mut *paint,
                            transform,
                            rx + 2,
                            y,
                            rw - 4,
                            2,
                            alpha(col, 200),
                        );
                    }
                }
                return;
            }
            let gx = rx + tile_w; // 4px horizontal center gutter
            // Horizontal inter-card conduits: #1<->#2 (row 0), #3<->#4 (row 1), #5<->#6 (row 2).
            for row in 0..3usize {
                let s = row * 2;
                let cy = ry + row as i32 * (tile_h + 4) + tile_h / 2;
                let cw_b = flow.cw[s];
                let ccw_b = flow.ccw[s + 1];
                if cw_b != 0 || flow.closed_loop {
                    let (mut col, mut core) = edge_colors(cw_b, false);
                    if flow.closed_loop {
                        col = gold;
                        core = gold_core;
                    }
                    draw_px(&mut *paint, transform, gx - 4, cy - 2, 12, 2, col);
                    draw_chevron_h(&mut *paint, transform, gx + 10, cy - 1, 1, col);
                    let px = gx - 3 + ((t_q8 + row as i32 * 64) & 255) * 11 / 256;
                    draw_packet(&mut *paint, transform, px, cy - 1, col, core);
                }
                if ccw_b != 0 {
                    let (col, core) = edge_colors(ccw_b, true);
                    let y2 = if cw_b != 0 { cy + 4 } else { cy };
                    draw_px(&mut *paint, transform, gx - 4, y2 - 1, 12, 2, col);
                    draw_chevron_h(&mut *paint, transform, gx - 6, y2, -1, col);
                    let px = gx + 7 - ((t_q8 + row as i32 * 48) & 255) * 11 / 256;
                    draw_packet(&mut *paint, transform, px, y2, col, core);
                }
            }
            // Stepped diagonal-free PCB Z-bus across the 4px vertical gutters (#2<->#3, #4<->#5).
            let left_cx = rx + tile_w / 2;
            let right_cx = rx + tile_w + 4 + tile_w / 2;
            let z_span = (right_cx - left_cx).max(16);
            for (g_idx, (cw_s, ccw_s)) in
                [(1usize, 2usize), (3usize, 4usize)].into_iter().enumerate()
            {
                let gy = ry + (g_idx as i32 + 1) * tile_h + g_idx as i32 * 4 + 1;
                let cw_b = flow.cw[cw_s];
                let ccw_b = flow.ccw[ccw_s];
                if cw_b != 0 || ccw_b != 0 || flow.closed_loop {
                    let is_ccw_only = cw_b == 0 && ccw_b != 0;
                    let (mut col, mut core) = if is_ccw_only {
                        edge_colors(ccw_b, true)
                    } else {
                        edge_colors(cw_b, false)
                    };
                    if flow.closed_loop {
                        col = gold;
                        core = gold_core;
                    }
                    draw_px(
                        &mut *paint,
                        transform,
                        left_cx,
                        gy,
                        z_span,
                        2,
                        alpha(col, 225),
                    );
                    draw_px(&mut *paint, transform, right_cx - 1, gy - 2, 2, 3, col);
                    draw_px(&mut *paint, transform, left_cx - 1, gy + 1, 2, 3, col);
                    // Crisp 3px directional pin arrowhead into the boosted card.
                    if is_ccw_only {
                        draw_px(&mut *paint, transform, right_cx - 3, gy - 2, 6, 1, col);
                        draw_px(&mut *paint, transform, right_cx - 2, gy - 3, 4, 1, core);
                    } else {
                        draw_px(&mut *paint, transform, left_cx - 3, gy + 2, 6, 1, col);
                        draw_px(&mut *paint, transform, left_cx - 2, gy + 3, 4, 1, core);
                    }
                    let p = (t_q8 + g_idx as i32 * 96) & 255;
                    let px = if is_ccw_only {
                        left_cx + (z_span * p) / 256
                    } else {
                        right_cx - (z_span * p) / 256
                    };
                    draw_packet(&mut *paint, transform, px, gy + 1, col, core);
                }
            }
            // Outer `#6 <-> #1` wrap rail along the left perimeter border.
            if flow.cw[5] != 0 || flow.ccw[0] != 0 || flow.closed_loop {
                let is_ccw_only = flow.cw[5] == 0 && flow.ccw[0] != 0;
                let (mut col, mut core) = if is_ccw_only {
                    edge_colors(flow.ccw[0], true)
                } else {
                    edge_colors(flow.cw[5], false)
                };
                if flow.closed_loop {
                    col = gold;
                    core = gold_core;
                }
                let rail_x = rx;
                let y_top = ry + tile_h / 2;
                let y_bot = ry + rh - tile_h / 2;
                let vspan = (y_bot - y_top).max(16);
                draw_px(
                    &mut *paint,
                    transform,
                    rail_x,
                    y_top,
                    2,
                    vspan,
                    alpha(col, 195),
                );
                draw_px(&mut *paint, transform, rail_x, y_top, 6, 2, col);
                draw_px(&mut *paint, transform, rail_x, y_bot - 1, 6, 2, col);
                if is_ccw_only {
                    draw_chevron_h(&mut *paint, transform, rail_x + 7, y_bot, 1, col);
                } else {
                    draw_chevron_h(&mut *paint, transform, rail_x + 7, y_top + 1, 1, col);
                }
                let py = if is_ccw_only {
                    y_top + (vspan * t_q8) / 256
                } else {
                    y_bot - (vspan * t_q8) / 256
                };
                draw_packet(&mut *paint, transform, rail_x + 1, py, col, core);
            }
        }
        RingBusLayout::CompactPause => {
            // 3 columns × 2 rows (`[#1,#2,#3] / [#4,#5,#6]`) with 4px gaps.
            let tile_w = (rw - 8) / 3;
            let tile_h = (rh - 4) / 2;
            let gaps_x = [rx + tile_w, rx + tile_w * 2 + 4];
            for (row, base) in [(0i32, 0usize), (1i32, 3usize)] {
                let cy = ry + row * (tile_h + 4) + tile_h / 2;
                for (col_i, &gx) in gaps_x.iter().enumerate() {
                    let s = base + col_i;
                    let cw_b = flow.cw[s];
                    let ccw_b = flow.ccw[s + 1];
                    if cw_b != 0 || flow.closed_loop {
                        let (mut col, mut core) = edge_colors(cw_b, false);
                        if flow.closed_loop {
                            col = gold;
                            core = gold_core;
                        }
                        draw_px(&mut *paint, transform, gx - 2, cy - 1, 8, 2, col);
                        draw_chevron_h(&mut *paint, transform, gx + 7, cy, 1, col);
                        let px = gx - 1 + ((t_q8 + s as i32 * 40) & 255) * 7 / 256;
                        draw_packet(&mut *paint, transform, px, cy, col, core);
                    }
                    if ccw_b != 0 {
                        let (col, core) = edge_colors(ccw_b, true);
                        let y2 = if cw_b != 0 { cy + 4 } else { cy };
                        draw_px(&mut *paint, transform, gx - 2, y2 - 1, 8, 2, col);
                        draw_chevron_h(&mut *paint, transform, gx - 4, y2, -1, col);
                        let px = gx + 5 - ((t_q8 + s as i32 * 40) & 255) * 7 / 256;
                        draw_packet(&mut *paint, transform, px, y2, col, core);
                    }
                }
            }
            // Center gutter stepped Z-bus `#3 <-> #4`.
            let left_cx = rx + tile_w / 2;
            let right_cx = rx + rw - tile_w / 2;
            let span = (right_cx - left_cx).max(16);
            let gy = ry + tile_h + 1;
            if flow.cw[2] != 0 || flow.ccw[3] != 0 || flow.closed_loop {
                let is_ccw_only = flow.cw[2] == 0 && flow.ccw[3] != 0;
                let (mut col, mut core) = if is_ccw_only {
                    edge_colors(flow.ccw[3], true)
                } else {
                    edge_colors(flow.cw[2], false)
                };
                if flow.closed_loop {
                    col = gold;
                    core = gold_core;
                }
                draw_px(
                    &mut *paint,
                    transform,
                    left_cx,
                    gy,
                    span,
                    2,
                    alpha(col, 210),
                );
                let px = if is_ccw_only {
                    left_cx + (span * t_q8) / 256
                } else {
                    right_cx - (span * t_q8) / 256
                };
                draw_packet(&mut *paint, transform, px, gy + 1, col, core);
            }
            // Outer `#6 <-> #1` return rail along the bottom edge.
            if flow.cw[5] != 0 || flow.ccw[0] != 0 || flow.closed_loop {
                let is_ccw_only = flow.cw[5] == 0 && flow.ccw[0] != 0;
                let (mut col, mut core) = if is_ccw_only {
                    edge_colors(flow.ccw[0], true)
                } else {
                    edge_colors(flow.cw[5], false)
                };
                if flow.closed_loop {
                    col = gold;
                    core = gold_core;
                }
                let by = ry + rh - 1;
                draw_px(
                    &mut *paint,
                    transform,
                    left_cx,
                    by,
                    span,
                    2,
                    alpha(col, 200),
                );
                let px = if is_ccw_only {
                    left_cx + (span * t_q8) / 256
                } else {
                    right_cx - (span * t_q8) / 256
                };
                draw_packet(&mut *paint, transform, px, by, col, core);
            }
        }
    }
}

fn signal_readout(g: &Game, slot: usize, lang: Lang) -> Option<String> {
    let flow = g.sim.transfer(slot);
    let t = g.sim.last_transfer(slot).unwrap_or_default();
    let (tag, n) = if flow.heat {
        ("热", t.heat)
    } else if flow.shock {
        ("电", t.shock)
    } else if flow.crit {
        ("暴", t.crit)
    } else {
        return None;
    };
    let label = if lang == Lang::Zh {
        tag
    } else {
        match tag {
            "热" => "Heat",
            "电" => "Arc",
            _ => "Crit",
        }
    };
    Some(format!("{}>{} x{}", label, flow.to + 1, n))
}

/// Compact human-readable damage formatter (`840`, `48.2k`, `1.2M`).
pub fn format_compact_damage(value: u64) -> String {
    if value >= 1_000_000 {
        let tenths = (value / 100_000).min(999_999);
        format!("{}.{}M", tenths / 10, tenths % 10)
    } else if value >= 1_000 {
        let tenths = value / 100;
        format!("{}.{}k", tenths / 10, tenths % 10)
    } else {
        format!("{value}")
    }
}

/// Index of the highest-damage weapon slot (`0..6`), if any slot has dealt damage.
pub fn mvp_ring_slot(telemetry: &[crate::model::SlotTelemetry; 6]) -> Option<usize> {
    telemetry
        .iter()
        .enumerate()
        .filter(|(_, t)| t.total > 0)
        .max_by_key(|(_, t)| t.total)
        .map(|(i, _)| i)
}

/// At-a-glance bottom telemetry line inside each wide hardware module card.
pub(super) fn slot_telemetry_line(game: &GameHandle, slot: usize) -> (String, ColorToken) {
    let _ = game.revision();
    let lang = game.lang();
    let s = game.ring_slots()[slot];
    match s.kind {
        RingSlotKind::Weapon(id) => {
            if let Some(line) = game.read(|g| signal_readout(g, slot, lang)) {
                return (line, theme::METER_SHIELD);
            }
            let all_tel = game.ring_telemetry();
            let tel = all_tel[slot];
            if tel.total > 0 {
                let txt = format!("{} ({}%)", format_compact_damage(tel.total), tel.share_pct);
                let col = if mvp_ring_slot(&all_tel) == Some(slot) {
                    theme::COIN
                } else if game.read(|g| g.sim.weapon_slot_modifiers(slot).1) > 0 {
                    theme::METER_SHIELD
                } else {
                    ColorToken::OnSurfaceVariant
                };
                return (txt, col);
            }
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

pub fn ring_slot_occupied(game: &GameHandle, s: usize) -> bool {
    game.ring_slots().get(s).copied().is_some_and(slot_occupied)
}

pub fn ring_slot_can_sell(game: &GameHandle, s: usize) -> bool {
    if game.hud().phase != crate::sim::Phase::Shop || s >= 6 {
        return false;
    }
    match game.ring_slots()[s].kind {
        RingSlotKind::Empty => false,
        RingSlotKind::Middleware(_) => true,
        RingSlotKind::Weapon(_) => game.weapon_count() > 1,
    }
}

pub fn ring_slot_sell_label(game: &GameHandle, s: usize) -> String {
    let _ = game.revision();
    if s >= 6 {
        return i18n::SELL.get().to_string();
    }
    let refund = game.read(|g| g.sim.ring_slot_sell_value(s));
    format!("{} +{refund}", i18n::SELL.get())
}

pub fn ring_slot_can_unsafe_cast(game: &GameHandle, s: usize) -> bool {
    let _ = game.revision();
    if game.hud().phase != crate::sim::Phase::Shop || game.hud().debt_pct >= 100 || s >= 6 {
        return false;
    }
    game.read(|g| g.sim.unsafe_cast_partner(s).is_some())
}

pub fn ring_slot_unsafe_cast_label(game: &GameHandle, s: usize) -> String {
    let _ = game.revision();
    let lang = game.lang();
    if s >= 6 {
        return i18n::UNSAFE_CAST_BTN.get().to_string();
    }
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

pub fn ring_slot_tag_phrase(game: &GameHandle, s: usize) -> Phrase {
    match game.ring_slots().get(s).map(|v| v.kind) {
        Some(RingSlotKind::Middleware(id)) => i18n::phrase(id.def().tag.def().short),
        Some(RingSlotKind::Weapon(id)) => weapon_transform_tag(id)
            .map(|t| i18n::phrase(t.def().short))
            .unwrap_or(i18n::SET_NEUTRAL),
        _ => i18n::EMPTY_SLOT,
    }
}

pub fn ring_slot_scope_phrase(game: &GameHandle, s: usize) -> Phrase {
    match game.ring_slots().get(s).map(|v| v.kind) {
        Some(RingSlotKind::Middleware(id)) => match id.def().scope {
            MiddlewareScope::Downstream => i18n::SCOPE_DOWNSTREAM,
            MiddlewareScope::BothNeighbors => i18n::SCOPE_BOTH,
        },
        _ => i18n::MIDDLEWARE_TAG,
    }
}

pub fn ring_slot_is_middleware(game: &GameHandle, s: usize) -> bool {
    matches!(
        game.ring_slots().get(s).map(|v| v.kind),
        Some(RingSlotKind::Middleware(_))
    )
}

pub fn ring_slot_header(game: &GameHandle, s: usize) -> String {
    let _ = game.revision();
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

pub fn ring_slot_core_stats(game: &GameHandle, s: usize) -> String {
    let _ = game.revision();
    let lang = game.lang();
    let Some(slot) = game.ring_slots().get(s).copied() else {
        return String::new();
    };
    match slot.kind {
        RingSlotKind::Weapon(id) => {
            let dmg = weapon_damage(id, slot.tier);
            let rng = weapon_range(id);
            let tel = game.ring_telemetry()[s];
            if tel.total > 0 {
                let total_s = format_compact_damage(tel.total);
                let dps_s = format_compact_damage(u64::from(tel.encounter_dps));
                match lang {
                    Lang::Zh => {
                        if tel.encounter_dps > 0 {
                            format!(
                                "伤害 {dmg} · 射程 {rng} · 本局 {total_s} ({}%) · 上场 {dps_s}/s",
                                tel.share_pct
                            )
                        } else {
                            format!(
                                "伤害 {dmg} · 射程 {rng} · 本局 {total_s} ({}%)",
                                tel.share_pct
                            )
                        }
                    }
                    Lang::En => {
                        if tel.encounter_dps > 0 {
                            format!(
                                "DMG {dmg} · RNG {rng} · Run {total_s} ({}%) · {dps_s}/s",
                                tel.share_pct
                            )
                        } else {
                            format!("DMG {dmg} · RNG {rng} · Run {total_s} ({}%)", tel.share_pct)
                        }
                    }
                }
            } else {
                match lang {
                    Lang::Zh => format!("伤害 {dmg} · 射程 {rng}"),
                    Lang::En => format!("DMG {dmg} · RNG {rng}"),
                }
            }
        }
        RingSlotKind::Middleware(id) => i18n::phrase(id.def().short).get().to_string(),
        RingSlotKind::Empty => String::new(),
    }
}

pub fn ring_slot_signal_flow(game: &GameHandle, s: usize) -> (String, ColorToken) {
    let _ = game.revision();
    let Some(slot) = game.ring_slots().get(s).copied() else {
        return (String::new(), ColorToken::OnSurfaceVariant);
    };
    let (mut info, mut accent) = game.read(|g| match slot.kind {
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
            i18n::SHOP_RING_EMPTY_DETAIL.get().to_string(),
            ColorToken::OnSurfaceVariant,
        ),
    });
    if matches!(slot.kind, RingSlotKind::Weapon(_)) {
        let zh = game.lang() == Lang::Zh;
        let (f, counts) = game.read(|g| {
            (
                g.sim.transfer(s),
                g.sim.last_transfer(s).unwrap_or_default(),
            )
        });
        if f.active() {
            let mut nums = Vec::new();
            for (on, label, n) in [
                (
                    f.heat,
                    if zh { "传热破防" } else { "Heat break" },
                    counts.heat,
                ),
                (
                    f.shock,
                    if zh { "导电破防" } else { "Arc break" },
                    counts.shock,
                ),
                (f.crit, if zh { "暴击加速" } else { "Crit CD" }, counts.crit),
            ] {
                if on {
                    nums.push(format!("{label} x{n}"))
                }
            }
            let to = usize::from(f.to);
            let dest = ring_slot_phrase(game.ring_slots()[to]).get();
            let last = if zh { "上场" } else { "Last" };
            let rest = if info == i18n::RING_NO_BUFFS.get() {
                String::new()
            } else {
                format!("  ·  {info}")
            };
            info = format!("→ #{} {dest}   {last} {}{rest}", to + 1, nums.join("  "));
            accent = theme::METER_SHIELD;
        }
    }
    (info, accent)
}

fn selected_can_sell(game: &GameHandle) -> bool {
    game.selected_ring_slot()
        .is_some_and(|sel| ring_slot_can_sell(game, usize::from(sel)))
}

fn selected_sell_label(game: &GameHandle) -> String {
    game.selected_ring_slot().map_or_else(
        || i18n::SELL.get().to_string(),
        |sel| ring_slot_sell_label(game, usize::from(sel)),
    )
}

fn selected_can_unsafe_cast(game: &GameHandle) -> bool {
    game.selected_ring_slot()
        .is_some_and(|sel| ring_slot_can_unsafe_cast(game, usize::from(sel)))
}

fn selected_unsafe_cast_label(game: &GameHandle) -> String {
    game.selected_ring_slot().map_or_else(
        || i18n::UNSAFE_CAST_BTN.get().to_string(),
        |sel| ring_slot_unsafe_cast_label(game, usize::from(sel)),
    )
}

fn selected_tag_phrase(game: &GameHandle) -> Phrase {
    game.selected_ring_slot().map_or(i18n::EMPTY_SLOT, |sel| {
        ring_slot_tag_phrase(game, usize::from(sel))
    })
}

fn selected_scope_phrase(game: &GameHandle) -> Phrase {
    game.selected_ring_slot()
        .map_or(i18n::MIDDLEWARE_TAG, |sel| {
            ring_slot_scope_phrase(game, usize::from(sel))
        })
}

fn selected_is_middleware(game: &GameHandle) -> bool {
    game.selected_ring_slot()
        .is_some_and(|sel| ring_slot_is_middleware(game, usize::from(sel)))
}

fn selected_header_title(game: &GameHandle) -> String {
    game.selected_ring_slot()
        .map_or_else(String::new, |sel| ring_slot_header(game, usize::from(sel)))
}

fn selected_core_stats(game: &GameHandle) -> String {
    game.selected_ring_slot().map_or_else(String::new, |sel| {
        ring_slot_core_stats(game, usize::from(sel))
    })
}

fn selected_signal_flow(game: &GameHandle) -> (String, ColorToken) {
    game.selected_ring_slot().map_or_else(
        || {
            (
                i18n::RING_INSPECT_EMPTY.get().to_string(),
                ColorToken::OnSurfaceVariant,
            )
        },
        |sel| ring_slot_signal_flow(game, usize::from(sel)),
    )
}

/// Interactive 6-slot clockwise Cyber Execution Ring PCB deck with inline fixed-height
/// inspector (used inside Pause screen and compact mobile tab).
#[compose]
pub fn execution_ring_strip(game: model!(Game)) -> Entity {
    ui! {
        execution_ring_board (game.clone(), true, false)
    }
}

/// Spacious studio-sized 6-slot Cyber Execution Ring PCB deck (`196px` tall, `104px`
/// hardware modules) WITHOUT the inline inspector (used inside Shop's dedicated
/// Loadout tab where the Unified Fixed Inspector Dock handles all targets).
#[compose]
pub fn execution_ring_deck(game: model!(Game)) -> Entity {
    ui! {
        execution_ring_board (game.clone(), false, true)
    }
}

#[compose]
fn execution_ring_board(game: model!(Game), show_inline_inspector: bool, studio: bool) -> Entity {
    let pad_v = if studio { 10 } else { 6 };
    let r_gap = if studio { 8 } else { 5 };
    let return_h = if studio { 64 } else { 38 };
    ui! {
        Column (
            width: Dimension::FULL,
            height: if studio { Dimension::px(196) } else { Dimension::Auto },
            padding: (Dimension::px(12), Dimension::px(pad_v)),
            row_gap: r_gap,
            column_gap: r_gap,
            justify: if studio { JustifyContent::SpaceBetween } else { JustifyContent::FlexStart },
            align: AlignItems::Stretch,
            border_width: 1,
            border_color: ${ if game.hud().ring_closed_loop { theme::COIN } else { theme::EDGE } }
        ) [
            Surface {
                skin: Skin::Well,
                accent: ColorToken::Primary,
            },
        ] {
            // Top luminous PCB bus accent rail (gold on Closed-Loop, cyan otherwise).
            View (
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::px(2),
                bg_color: ${ if game.hud().ring_closed_loop { theme::COIN } else { theme::METER_SHIELD } }
            ) [
                IgnoreHitTest,
            ]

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
                        border_color: ${ if game.hud().ring_closed_loop { theme::COIN } else { theme::EDGE_SOFT } },
                        align: AlignItems::Center,
                        justify: JustifyContent::Center,
                        shrink: 0
                    ) [
                        Surface {
                            skin: Skin::Quiet,
                            accent: theme::COIN,
                        },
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
                        ) [
                            IgnoreHitTest,
                        ]
                        Text (
                            style: LABEL,
                            font_size: theme::TEXT_CAPTION,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text_color: ${ if game.hud().ring_closed_loop { theme::COIN } else { ColorToken::OnSurfaceVariant } },
                            text: ${
                                if game.hud().ring_closed_loop {
                                    i18n::CLOSED_LOOP.get().to_string()
                                } else {
                                    format!(
                                        "{} {}/4", i18n::RING_LINKS_PROGRESS.get(), game.hud().ring_link_count.min(4)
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
                Row (
                    visible: ${ studio && game.hud().phase == crate::sim::Phase::Shop },
                    shrink: 0,
                    gap: 5,
                    align: AlignItems::Center
                ) {
                    View (
                        visible: ${ game.undo_order().is_some() },
                        height: Dimension::px(24),
                        padding: Padding::hv_px(6, 0),
                        justify: JustifyContent::Center
                    ) [
                        Surface {
                            skin: Skin::Quiet,
                            accent: theme::COIN,
                        },
                        InteractionFeedback,
                    ] {
                        Text (
                            style: CAPTION,
                            text: ${
                                if game.input_mode() == InputMode::Touch {
                                    Phrase::new("Undo", "撤销")
                                } else {
                                    Phrase::new("Undo Z", "撤销 Z")
                                }
                            }
                        )
                    } on Tap { game.update(Game::undo_swap); }
                    View (
                        height: Dimension::px(24),
                        padding: Padding::hv_px(8, 0),
                        justify: JustifyContent::Center
                    ) [
                        Surface {
                            skin: Skin::Quiet,
                            accent: theme::METER_SHIELD,
                        },
                        InteractionFeedback,
                    ] {
                        Text (
                            style: CAPTION,
                            text_color: theme::METER_SHIELD,
                            text: ${
                                match game.input_mode() {
                                    InputMode::Touch => Phrase::new("Preview", "试排"),
                                    InputMode::Gamepad => Phrase::new("Preview L3", "试排 L3"),
                                    InputMode::Keyboard => Phrase::new("Preview B", "试排 B"),
                                }
                            }
                        )
                    } on Tap { game.update(|g| g.plan_open(None)); }
                }
                Text (
                    visible: ${ !studio && !crate::ui::shop::compact() },
                    style: CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ${
                        if game.ring_guide_active() || game.ring_swap_armed() {
                            theme::COIN
                        } else {
                            ColorToken::OnSurfaceVariant
                        }
                    },
                    text: ${
                        if game.ring_guide_active() {
                            i18n::RING_FIRST_MW_GUIDE
                        } else if game.ring_drag().is_some() && studio != game.paused() {
                            i18n::RING_DRAG_HINT
                        } else if game.ring_swap_armed() {
                            i18n::RING_SWAP_ARMED
                        } else {
                            match game.input_mode() {
                                InputMode::Keyboard => i18n::RING_SWAP_HINT,
                                InputMode::Touch => i18n::RING_SWAP_TOUCH_HINT,
                                InputMode::Gamepad => i18n::RING_SWAP_PAD_HINT,
                            }
                        }
                    }
                )
            }

            // Wide desktop layout: 6 glowing hardware module nodes + zero-footprint pixel bus overlay + `#6 -> #1` return cap!
            Row (
                visible: @width { !is_compact(width) },
                width: Dimension::FULL,
                gap: 0,
                align: AlignItems::Center
            ) {
                Row (
                    grow: 1,
                    min_width: 0,
                    gap: 0,
                    align: AlignItems::Center
                ) {
                    walk ${ 0..6usize } with slot by slot {
                        ring_node_wide (game.clone(), slot, studio)
                    }
                    View (
                        position: Position::Absolute,
                        top: 0,
                        left: 0,
                        width: Dimension::FULL,
                        height: Dimension::FULL
                    ) [
                        RingBusOverlay {
                            game: game.clone(),
                            layout: RingBusLayout::WideRow { studio },
                        },
                        IgnoreHitTest,
                    ]
                }
                // Explicit glowing clockwise return bus (`-> #1`) hardware cap.
                View (
                    shrink: 0,
                    height: Dimension::px(return_h),
                    padding: Padding::hv_px(8, 0),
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
                    Surface {
                        skin: Skin::Quiet,
                        accent: theme::COIN,
                    },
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
                    ) [
                        IgnoreHitTest,
                    ]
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

            // Compact layout: 2 rows of 3 slots + zero-footprint pixel bus overlay so nothing clips on mobile/headless.
            Column (
                visible: @width { is_compact(width) },
                width: Dimension::FULL,
                row_gap: theme::GAP_XS,
                column_gap: theme::GAP_XS
            ) {
                Row (width: Dimension::FULL, gap: theme::GAP_XS, align: AlignItems::Center) {
                    walk ${ 0..3usize } with slot by slot {
                        ring_node_compact (game.clone(), slot, studio)
                    }
                }
                Row (width: Dimension::FULL, gap: theme::GAP_XS, align: AlignItems::Center) {
                    walk ${ 3..6usize } with slot by slot {
                        ring_node_compact (game.clone(), slot, studio)
                    }
                }
                View (
                    position: Position::Absolute,
                    top: 0,
                    left: 0,
                    width: Dimension::FULL,
                    height: Dimension::FULL
                ) [
                    RingBusOverlay {
                        game: game.clone(),
                        layout: RingBusLayout::CompactPause,
                    },
                    IgnoreHitTest,
                ]
            }

            // First-middleware zero-popup 1-line guide (replaces synergy strip cleanly at 0px growth until seen).
            Row (
                visible: ${ game.ring_guide_active() },
                width: Dimension::FULL,
                align: AlignItems::Center
            ) [
                IgnoreHitTest,
            ] {
                Text (
                    style: CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: theme::COIN,
                    text: ${ i18n::RING_FIRST_MW_GUIDE }
                )
            }

            // Live compiled AST synergy strip (wraps cleanly on narrow mobile Pause modal).
            Row (
                visible: ${ !game.ring_guide_active() },
                width: Dimension::FULL,
                wrap: FlexWrap::Wrap,
                row_gap: 3,
                column_gap: theme::GAP_XS,
                align: AlignItems::Center
            ) [
                IgnoreHitTest,
            ] {
                Text (
                    style: CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ColorToken::OnSurfaceVariant,
                    text: ${ i18n::RING_ACTIVE_COMBOS }
                )
                Text (
                    visible: ${ !has_active_ring_synergies(&game) },
                    style: CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ColorToken::OnSurfaceVariant,
                    text: ${ i18n::SHOP_SYNERGY_IDLE }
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
                    Surface {
                        skin: Skin::Badge,
                        accent: theme::COIN,
                    },
                    IgnoreHitTest,
                ] {
                    View (
                        width: Dimension::px(3),
                        height: Dimension::px(3),
                        bg_color: theme::COIN,
                        shrink: 0
                    ) [
                        IgnoreHitTest,
                    ]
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

            // Structured Circuit Inspector Deck (fixed height on desktop; wraps actions cleanly
            // onto their own row on compact mobile Pause modals so nothing overflows).
            Column (
                visible: ${ show_inline_inspector },
                width: Dimension::FULL,
                height: @width { if is_compact(width) { Dimension::Auto } else { Dimension::px(58) } },
                padding: @width { if is_compact(width) { Padding::hv_px(6, 5) } else { Padding::hv_px(10, 6) } },
                row_gap: 4,
                column_gap: 4,
                justify: JustifyContent::Center,
                align: AlignItems::Stretch,
                border_width: 1,
                border_color: theme::EDGE
            ) [
                Surface {
                    skin: Skin::CardMuted,
                    accent: ColorToken::Primary,
                },
            ] {
                Text (
                    visible: ${ !selected_slot_occupied(&game) },
                    width: Dimension::FULL,
                    paragraph: mirui::ui::widgets::ParagraphStyle::new()
                        .with_align(mirui::ui::widgets::TextAlign::Center)
                        .with_max_lines(2)
                        .with_overflow(mirui::ui::widgets::TextOverflow::Ellipsis),
                    font_size: theme::TEXT_CAPTION,
                    text_color: ColorToken::OnSurfaceVariant,
                    text: ${ i18n::RING_INSPECT_EMPTY }
                )
                // Row 1: Identity + Core Stats + Tactile Action Bar (stacks vertically on compact).
                Row (
                    visible: ${ selected_slot_occupied(&game) },
                    width: Dimension::FULL,
                    direction: @width { if is_compact(width) { FlexDirection::Column } else { FlexDirection::Row } },
                    row_gap: 4,
                    column_gap: theme::GAP_SM,
                    align: AlignItems::Center,
                    justify: JustifyContent::SpaceBetween
                ) {
                    Row (gap: theme::GAP_XS, align: AlignItems::Center, wrap: FlexWrap::Wrap) {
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
                            Surface {
                                skin: Skin::Badge,
                                accent: theme::COIN,
                            },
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
                            capacity: 96
                        )
                    }
                    Row (gap: theme::GAP_XS, align: AlignItems::Center, wrap: FlexWrap::Wrap) {
                        // Move 1 step counter-clockwise (`< Left`, wraps #1 -> #6).
                        View (
                            height: @width { Dimension::px(if is_compact(width) { 28 } else { 24 }) },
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
                            height: @width { Dimension::px(if is_compact(width) { 28 } else { 24 }) },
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
                            height: @width { Dimension::px(if is_compact(width) { 28 } else { 24 }) },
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
                            height: @width { Dimension::px(if is_compact(width) { 28 } else { 24 }) },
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
                    visible: ${ selected_slot_occupied(&game) },
                    width: Dimension::FULL,
                    paragraph: mirui::ui::widgets::ParagraphStyle::new()
                        .with_align(mirui::ui::widgets::TextAlign::Start)
                        .with_max_lines(2)
                        .with_overflow(mirui::ui::widgets::TextOverflow::Ellipsis),
                    font_size: theme::TEXT_CAPTION,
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
            Surface {
                skin: Skin::Badge,
                accent,
            },
            IgnoreHitTest,
        ] {
            View (
                width: Dimension::px(3),
                height: Dimension::px(3),
                bg_color: accent,
                shrink: 0
            ) [
                IgnoreHitTest,
            ]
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
pub fn shop_combo_pill(game: model!(Game), tag: TransformTag) -> Entity {
    let idx = tag as usize;
    let bit = tag.bit();
    let short = i18n::phrase(tag.def().short);
    ui! {
        Row (
            visible: ${ game.hud().tag_counts[idx] > 0 || (game.hud().transformations & bit) != 0 },
            height: Dimension::px(20),
            padding: Padding::hv_px(6, 0),
            border_width: 1,
            border_color: ${ if (game.hud().transformations & bit) != 0 { theme::COIN } else { theme::EDGE } },
            align: AlignItems::Center,
            justify: JustifyContent::Center,
            shrink: 0
        ) [
            Surface {
                skin: Skin::Quiet,
                accent: theme::COIN,
            },
            IgnoreHitTest,
        ] {
            View (
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::px(2),
                bg_color: ${ if (game.hud().transformations & bit) != 0 { theme::COIN } else { theme::TIER[1] } }
            ) [
                IgnoreHitTest,
            ]
            Text (
                style: CAPTION,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text_color: ${ if (game.hud().transformations & bit) != 0 { theme::COIN } else { theme::TIER[1] } },
                text: ${ format_args!("{} {}/3", short.get(), game.hud().tag_counts[idx].min(3)) },
                capacity: 16,
                shrink: 0
            )
        }
    }
}

/// Fixed-width inter-slot bus conduit spacer between `slot` and `slot + 1`.
/// Actual animated CW/CCW pixel conduits & data packets are painted in one pass
/// by the zero-footprint leaf [`RingBusOverlay`] without parent UI rebuilds.
#[compose]
fn circuit_bus_connector(_game: model!(Game), slot: usize) -> Entity {
    ui! {
        View (
            visible: ${ slot < 5 },
            shrink: 0,
            width: Dimension::px(18),
            height: Dimension::px(16)
        ) [
            IgnoreHitTest,
        ]
    }
}

#[compose]
fn ring_node_wide(game: model!(Game), slot: usize, studio: bool) -> Entity {
    let focus_slot = RING_FOCUS_BASE + slot as u8;
    let slot_h = if studio { SLOT_H_STUDIO } else { SLOT_H_WIDE };
    let shift_w = if studio { 20 } else { 16 };
    let name_size = if studio {
        theme::TEXT_BODY
    } else {
        theme::TEXT_CAPTION
    };
    let icon_px = if studio { 18 } else { 14 };
    ui! {
        Row (grow: 1, min_width: 0, gap: 0, align: AlignItems::Center) {
            Row (
                grow: 1,
                min_width: 0,
                height: Dimension::px(slot_h),
                align: AlignItems::Stretch,
                border_width: ${
                    if game.selected_ring_slot() == Some(slot as u8)
                        || inspected_ring_slot(&game) == Some(slot)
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
                    } else if inspected_ring_slot(&game) == Some(slot) {
                        ColorToken::Primary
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
                ShopHoverTarget {
                    focus: focus_slot,
                },
                Surface {
                    skin: Skin::Slot,
                    accent: ColorToken::Primary,
                },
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
                        } else if inspected_ring_slot(&game) == Some(slot) {
                            ColorToken::Primary
                        } else if slot_linked_to_selected(&game, slot) {
                            theme::METER_SHIELD
                        } else if slot_is_unlinked_middleware(&game, slot) {
                            ColorToken::Error
                        } else {
                            ring_slot_accent(game.ring_slots()[slot])
                        }
                    }
                ) [IgnoreHitTest]

                // Focus / selected / hovered ambient pulse halo.
                View (
                    position: Position::Absolute,
                    top: 0,
                    left: 0,
                    width: Dimension::FULL,
                    height: Dimension::FULL,
                    visible: ${
                        game.selected_ring_slot() == Some(slot as u8)
                            || inspected_ring_slot(&game) == Some(slot)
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

                // Inline Left quick-shift tab (`<`) directly on hovered or selected occupied module (0-10px travel!).
                View (
                    visible: ${
                        game.ring_drag().is_none()
                            && inspected_ring_slot(&game) == Some(slot)
                            && slot_occupied(game.ring_slots()[slot])
                    },
                    width: Dimension::px(shift_w),
                    height: Dimension::FULL,
                    align: AlignItems::Center,
                    justify: JustifyContent::Center,
                    bg_color: theme::CARD_SELECTED
                ) [
                    InteractionFeedback,
                ] on Tap { game.move_ring_slot_at(slot, -1); } {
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
                        top: Dimension::px(if studio { 8 } else { 5 }),
                        right: Dimension::px(if studio { 6 } else { 4 }),
                        bottom: Dimension::px(if studio { 7 } else { 3 }),
                        left: Dimension::px(if studio { 6 } else { 4 }),
                    },
                    align: AlignItems::Center,
                    justify: JustifyContent::SpaceBetween
                ) [
                    RingCell { board: if studio { Board::Shop } else { Board::Pause }, slot: slot as u8 },
                    Draggable::new(if studio { Board::Shop } else { Board::Pause } as u32).with_payload(slot as u64),
                    DropTarget::new(if studio { Board::Shop } else { Board::Pause } as u32),
                ] {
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
                            gap: 3,
                            align: AlignItems::Center
                        ) {
                            View (
                                width: Dimension::px(icon_px),
                                height: Dimension::px(icon_px),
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

                    // Row 2: Crisp module name (16px TEXT_BODY in spacious Loadout Studio!).
                    Text (
                        style: CARD_NAME,
                        font_size: name_size,
                        height: Dimension::px(line_box(name_size)),
                        text_color: ${
                            if slot_occupied(game.ring_slots()[slot]) {
                                ColorToken::OnSurface
                            } else {
                                ColorToken::OnSurfaceVariant
                            }
                        },
                        text: ${ ring_slot_phrase(game.ring_slots()[slot]) }
                    )

                    // Row 3: Set badge + At-a-glance live telemetry (`+3 增幅`, `分裂 x2`, `移至武器旁`).
                    Row (
                        gap: 4,
                        align: AlignItems::Center,
                        justify: JustifyContent::Center
                    ) [IgnoreHitTest] {
                        View (
                            visible: ${ studio && slot_occupied(game.ring_slots()[slot]) },
                            height: Dimension::px(18),
                            padding: Padding::hv_px(5, 0),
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
                                text: ${ ring_slot_tag_phrase(&game, slot) },
                                shrink: 0
                            )
                        }
                        Text (
                            style: CAPTION,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text_color: ${ slot_telemetry_line(&game, slot).1 },
                            text: ${ slot_telemetry_line(&game, slot).0 },
                            capacity: 28
                        )
                    }
                }
                    on Tap { game.tap_ring_slot(slot); }
                    on DragStart(drag::begin::callback(game.clone()))
                    on DragEnd(drag::end::callback(game.clone()))
                    on DragCancel(drag::cancel::callback(game.clone()))
                    on DragEnter(drag::enter::callback(game.clone()))
                    on DragLeave(drag::leave::callback(game.clone()))
                    on Dropped(drag::dropped::callback(game.clone()))

                // Inline Right quick-shift tab (`>`) directly on hovered or selected occupied module (0-10px travel!).
                View (
                    visible: ${
                        game.ring_drag().is_none()
                            && inspected_ring_slot(&game) == Some(slot)
                            && slot_occupied(game.ring_slots()[slot])
                    },
                    width: Dimension::px(shift_w),
                    height: Dimension::FULL,
                    align: AlignItems::Center,
                    justify: JustifyContent::Center,
                    bg_color: theme::CARD_SELECTED
                ) [
                    InteractionFeedback,
                ] on Tap { game.move_ring_slot_at(slot, 1); } {
                    Text (
                        style: LABEL,
                        font_size: theme::TEXT_CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: theme::COIN,
                        text: ">"
                    )
                }
                drag_outline (game.clone(), slot, studio)
            } on HoverChanged(on_shop_target_hover::callback(game.clone(), focus_slot))
            circuit_bus_connector (game.clone(), slot)
        }
    }
}

#[compose]
fn ring_node_compact(game: model!(Game), slot: usize, studio: bool) -> Entity {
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
            Surface {
                skin: Skin::Quiet,
                accent: ColorToken::Primary,
            },
            InteractionFeedback,
            RingCell {
                board: if studio { Board::ShopStrip } else { Board::PauseStrip },
                slot: slot as u8,
            },
            Draggable::new(if studio { Board::ShopStrip } else { Board::PauseStrip } as u32)
                .with_payload(slot as u64),
            DropTarget::new(if studio { Board::ShopStrip } else { Board::PauseStrip } as u32),
        ] {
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
                Pulse {
                    game: game.clone(),
                    accent: ColorToken::Primary,
                    period_ms: 1200,
                },
                IgnoreHitTest,
            ]
            Text (
                style: CARD_NAME,
                font_size: theme::TEXT_CAPTION,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text: ${ format!("#{} {}", slot + 1, ring_slot_phrase(game.ring_slots() [slot]).get()) },
                capacity: 36
            )
            drag_outline (game.clone(), slot, studio)
        }
            on Tap { game.tap_ring_slot(slot); }
            on DragStart(drag::begin::callback(game.clone()))
            on DragEnd(drag::end::callback(game.clone()))
            on DragCancel(drag::cancel::callback(game.clone()))
            on DragEnter(drag::enter::callback(game.clone()))
            on DragLeave(drag::leave::callback(game.clone()))
            on Dropped(drag::dropped::callback(game.clone()))
    }
}
