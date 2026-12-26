//! Native `Draggable` + `DropTarget` execution-ring slot reordering.
//!
//! Each board uses a distinct drag group (`Board as u32`) so `mirui` enforces
//! same-board matching, visibility/occlusion filtering, and release-coordinate
//! hit-testing automatically.
use mirui::core::model::ModelHandle;
use mirui::input::event::{
    PointerCursor,
    drag_drop::{DragEnter, DragLeave, Dropped},
    gesture::{DragCancel, DragEnd, DragStart},
    input::PointerKind,
};
use mirui::prelude::*;
use mirui::ui::IgnoreHitTest;

use crate::model::{Game, GameHandle, RingSlotKind, RingSlotView, Screen};
use crate::sim::Phase;
use crate::theme;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Board {
    Shop = 1,
    ShopStrip = 2,
    Cards = 3,
    Pause = 4,
    PauseStrip = 5,
}

#[component]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RingCell {
    pub board: Board,
    pub slot: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RingDrag {
    source: Entity,
    from: RingCell,
    payload: RingSlotView,
    viewport: [Fixed; 2],
    over: Option<u8>,
}

impl RingDrag {
    fn still_valid(self, game: &Game) -> bool {
        self.from.active(game)
            && self.viewport == game.input.viewport
            && self.payload == game.ring_slots[usize::from(self.from.slot)]
    }
}

impl RingCell {
    fn active(self, game: &Game) -> bool {
        game.screen == Screen::Arena
            && game.pending_run_change.is_none()
            && game.plan.is_none()
            && game.input.focused
            && !game.input.suspended
            && !game.settings_ui().get().open
            && !game.meta_ui().get().open
            && match self.board {
                Board::Pause | Board::PauseStrip => game.paused,
                _ => {
                    !game.paused
                        && game.sim.phase == Phase::Shop
                        && game.route_picker.is_none()
                        && game.shop_tab() == 1
                        && (self.board != Board::Cards || game.selected_item_index.is_none())
                }
            }
    }
}

#[event]
pub fn begin(
    node: entity!(),
    _input: event!(DragStart),
    cursor: res!(PointerCursor),
    cells: query!(RingCell),
    game: model!(Game),
) {
    game.read(|g| g.ui.pending_ring_drop.set(None));
    let Some(&from) = cells.get(node) else {
        return;
    };
    game.update(|g| {
        let payload = g.ring_slots[usize::from(from.slot)];
        g.ring_drag = (cursor.kind == PointerKind::Mouse
            && from.active(g)
            && payload.kind != RingSlotKind::Empty)
            .then_some(RingDrag {
                source: node,
                from,
                payload,
                viewport: g.input.viewport,
                over: None,
            });
    });
}

#[event]
pub fn enter(
    node: entity!(),
    input: event!(DragEnter),
    cells: query!(RingCell),
    game: model!(Game),
) {
    let Some(&target) = cells.get(node) else {
        return;
    };
    game.update(|g| {
        let Some(mut drag) = g.ring_drag else {
            return;
        };
        if drag.source != input.source || !drag.still_valid(g) {
            g.ring_drag = None;
            return;
        }
        if target.board == drag.from.board && target.slot != drag.from.slot {
            drag.over = Some(target.slot);
            g.ring_drag = Some(drag);
        }
    });
}

#[event]
pub fn leave(
    node: entity!(),
    input: event!(DragLeave),
    cells: query!(RingCell),
    game: model!(Game),
) {
    let Some(&target) = cells.get(node) else {
        return;
    };
    game.update(|g| {
        if let Some(mut drag) = g.ring_drag
            && drag.source == input.source
            && drag.over == Some(target.slot)
        {
            drag.over = None;
            g.ring_drag = Some(drag);
        }
    });
}

#[event]
pub fn end(node: entity!(), _input: event!(DragEnd), game: model!(Game)) {
    game.update(|g| {
        let armed = if let Some(drag) = g.ring_drag.take()
            && drag.source == node
            && drag.still_valid(g)
        {
            Some(drag)
        } else {
            None
        };
        g.ui.pending_ring_drop.set(armed);
    });
}

#[event]
pub fn cancel(_input: event!(DragCancel), game: model!(Game)) {
    game.update(|g| {
        g.ui.pending_ring_drop.set(None);
        g.ring_drag = None;
    });
}

#[event]
pub fn dropped(
    node: entity!(),
    input: event!(Dropped),
    cells: query!(RingCell),
    game: model!(Game),
) {
    let Some(drag) = game.read(|g| g.ui.pending_ring_drop.take()) else {
        return;
    };
    let Some(&target) = cells.get(node) else {
        return;
    };
    if drag.source != input.source
        || target.board != drag.from.board
        || target.slot == drag.from.slot
    {
        return;
    }
    game.update(|g| {
        g.ring_drag = None;
        if drag.still_valid(g) {
            let src = drag.from.slot;
            g.move_ring_slot_at(usize::from(src), target.slot as i8 - src as i8);
        }
    });
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DragRole {
    None,
    Source,
    HoverTarget,
    ValidTarget,
}

fn drag_role(game: &GameHandle, slot: usize) -> DragRole {
    let (from, over, mouse_drag) = if let Some(drag) = game.ring_drag() {
        (drag.from.slot, drag.over, true)
    } else if game.ring_swap_armed() {
        let Some(src) = game.selected_ring_slot() else {
            return DragRole::None;
        };
        (
            src,
            game.focus_index().checked_sub(super::RING_FOCUS_BASE),
            false,
        )
    } else {
        return DragRole::None;
    };
    if usize::from(from) == slot {
        DragRole::Source
    } else if over == Some(slot as u8) {
        DragRole::HoverTarget
    } else if mouse_drag {
        DragRole::ValidTarget
    } else {
        DragRole::None
    }
}

/// Visual drag-and-drop overlay for a 6-Ring slot:
/// - Source slot: dimmed dark recessed placeholder (`Color::rgba(8, 10, 22, 148)`) + gold outline;
/// - Hovered legal target: bright cyan-gold highlight (`Color::rgba(78, 226, 255, 42)`) + vivid border;
/// - Other legal drop targets while dragging: subtle cyan readiness wash.
#[compose]
pub fn drag_outline(game: model!(Game), slot: usize, studio: bool) -> Entity {
    ui! {
        Column (
            position: Position::Absolute,
            left: 0,
            top: 0,
            width: Dimension::FULL,
            height: Dimension::FULL,
            padding: Padding::hv_px(4, 2),
            justify: JustifyContent::SpaceBetween,
            align: AlignItems::Stretch,
            visible: ${ studio != game.paused() && drag_role(&game, slot) != DragRole::None },
            bg_color: ${
                match drag_role(&game, slot) {
                    DragRole::Source => Color::rgba(8, 10, 22, 148),
                    DragRole::HoverTarget => Color::rgba(78, 226, 255, 46),
                    DragRole::ValidTarget => Color::rgba(78, 226, 255, 16),
                    DragRole::None => Color::rgba(0, 0, 0, 0),
                }
            }
        ) [
            IgnoreHitTest,
        ] {
            // Crisp cyan-gold top & bottom drop-target beacons (zero raw border_width double-border!).
            View (
                visible: ${ matches!(drag_role(& game, slot), DragRole::HoverTarget | DragRole::ValidTarget) },
                width: Dimension::FULL,
                height: ${ Dimension::px(if drag_role(&game, slot) == DragRole::HoverTarget { 3 } else { 2 }) },
                bg_color: ${
                    if drag_role(&game, slot) == DragRole::HoverTarget {
                        theme::COIN
                    } else {
                        theme::METER_SHIELD
                    }
                }
            ) [
                IgnoreHitTest,
            ]
            View (
                visible: ${ drag_role(&game, slot) == DragRole::HoverTarget },
                width: Dimension::FULL,
                height: Dimension::px(3),
                bg_color: theme::METER_SHIELD
            ) [
                IgnoreHitTest,
            ]
        }
    }
}
