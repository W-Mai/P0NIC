//! A drag previews a destination without touching the execution ring. The
//! release must hit a cell on the same board, even when several layouts
//! remain mounted and the shop inspector has latched an old hover.
use mirui::core::model::ModelHandle;
use mirui::input::event::{
    PointerCursor,
    gesture::{DragEnd, DragMove, DragStart},
    input::PointerKind,
};
use mirui::prelude::*;
use mirui::ui::{ComputedRect, IgnoreHitTest};

use crate::model::{Game, GameHandle, RingSlotKind, RingSlotView, Screen};
use crate::sim::Phase;
use crate::theme;
use crate::ui::shop;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Board {
    Shop,
    ShopStrip,
    Cards,
    Pause,
    PauseStrip,
}

#[component]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RingCell {
    pub board: Board,
    pub slot: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RingDrag {
    from: RingCell,
    payload: RingSlotView,
    viewport: [Fixed; 2],
    over: Option<u8>,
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
    let Some(&from) = cells.get(node) else {
        return;
    };
    game.update(|g| {
        let payload = g.ring_slots[usize::from(from.slot)];
        g.ring_drag = (cursor.kind == PointerKind::Mouse
            && from.active(g)
            && payload.kind != RingSlotKind::Empty)
            .then_some(RingDrag {
                from,
                payload,
                viewport: g.input.viewport,
                over: None,
            });
    });
}

fn point<'a>(
    game: &GameHandle,
    cells: impl IntoIterator<Item = (&'a RingCell, &'a ComputedRect)>,
    x: Fixed,
    y: Fixed,
    release: bool,
) {
    let Some(mut drag) = game.ring_drag() else {
        return;
    };
    drag.over = cells.into_iter().find_map(|(cell, rect)| {
        let r = rect.0;
        (cell.board == drag.from.board
            && cell.slot != drag.from.slot
            && x >= r.x
            && x < r.x + r.w
            && y >= r.y
            && y < r.y + r.h)
            .then_some(cell.slot)
    });
    game.update(|g| {
        let src = drag.from.slot;
        g.ring_drag = None;
        if !drag.from.active(g)
            || drag.viewport != g.input.viewport
            || drag.payload != g.ring_slots[usize::from(src)]
        {
            return;
        }
        if !release {
            g.ring_drag = Some(drag);
        } else if let Some(dst) = drag.over {
            g.move_ring_slot_at(usize::from(src), dst as i8 - src as i8);
        }
    });
}

#[event]
pub fn preview(input: event!(DragMove), cells: query!(RingCell, ComputedRect), game: model!(Game)) {
    point(game, cells, input.x, input.y, false);
}

#[event]
pub fn drop_slot(
    input: event!(DragEnd),
    cells: query!(RingCell, ComputedRect),
    game: model!(Game),
) {
    point(game, cells, input.x, input.y, true);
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
