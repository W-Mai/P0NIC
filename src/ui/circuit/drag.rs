//! Native `Draggable` + `DropTarget` execution-ring slot reordering.
//!
//! Each board uses a distinct drag group (`Board as u32`) so `mirui` enforces
//! same-board matching, visibility/occlusion filtering, and release-coordinate
//! hit-testing automatically.
use std::cell::Cell;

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
use crate::ui::shop;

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

thread_local! {
    /// Holds a validated `RingDrag` across the synchronous `DragEnd` -> `Dropped`
    /// flush boundary so releasing outside any target leaves `game.ring_drag` empty.
    static PENDING_DROP: Cell<Option<RingDrag>> = const { Cell::new(None) };
}

impl RingCell {
    fn active(self, game: &Game) -> bool {
        game.screen == Screen::Arena
            && game.pending_run_change.is_none()
            && game.plan.is_none()
            && game.input.focused
            && !game.input.suspended
            && !crate::ui::settings::settings_ui().get().open
            && !crate::ui::codex::meta_ui().get().open
            && match self.board {
                Board::Pause | Board::PauseStrip => game.paused,
                _ => {
                    !game.paused
                        && game.sim.phase == Phase::Shop
                        && game.route_picker.is_none()
                        && shop::shop_tab() == 1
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
    PENDING_DROP.with(|slot| slot.set(None));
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
    let mut armed = None;
    game.update(|g| {
        if let Some(drag) = g.ring_drag.take()
            && drag.source == node
            && drag.still_valid(g)
        {
            armed = Some(drag);
        }
    });
    PENDING_DROP.with(|slot| slot.set(armed));
}

#[event]
pub fn cancel(_input: event!(DragCancel), game: model!(Game)) {
    PENDING_DROP.with(|slot| slot.set(None));
    game.update(|g| g.ring_drag = None);
}

#[event]
pub fn dropped(
    node: entity!(),
    input: event!(Dropped),
    cells: query!(RingCell),
    game: model!(Game),
) {
    let Some(drag) = PENDING_DROP.with(Cell::take) else {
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

fn tint(game: &GameHandle, slot: usize) -> Option<ColorToken> {
    let (from, over) = if let Some(drag) = game.ring_drag() {
        (drag.from.slot, drag.over)
    } else if game.ring_swap_armed() {
        (
            game.selected_ring_slot()?,
            game.focus_index().checked_sub(super::RING_FOCUS_BASE),
        )
    } else {
        return None;
    };
    if usize::from(from) == slot {
        Some(theme::COIN)
    } else if over == Some(slot as u8) {
        Some(theme::METER_SHIELD)
    } else {
        None
    }
}

#[compose]
pub fn drag_outline(game: model!(Game), slot: usize, studio: bool) -> Entity {
    ui! {
        View (
            position: Position::Absolute,
            left: 0,
            top: 0,
            width: Dimension::FULL,
            height: Dimension::FULL,
            visible: ${ studio != game.paused() && tint(&game, slot).is_some() },
            border_width: 3,
            border_color: ${ tint(&game, slot).unwrap_or(theme::EDGE) }
        ) [
            IgnoreHitTest,
        ]
    }
}
