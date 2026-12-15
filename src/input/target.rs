//! Project with the very same camera and logical canvas as the last frame.
//! HUD insets and the resolution of the software world buffer do not enter
//! the projection. Selection only runs on a completed click or a pad edge.
use super::{InputMode, combat_input_enabled};
use crate::model::Game;
use crate::sim::{AimMode, focus::Target};
use crate::view::arena::camera::{project_camera_space, to_camera};
use mirui::types::Fixed;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Tap {
    id: i32,
    start: [Fixed; 2],
    since: u64,
}

impl Tap {
    pub(crate) fn begin(id: i32, x: Fixed, y: Fixed, now: u64) -> Self {
        Self {
            id,
            start: [x, y],
            since: now,
        }
    }

    pub(crate) fn cancel_drag(state: &mut Option<Self>, id: i32, x: Fixed, y: Fixed) {
        if let Some(tap) = *state
            && tap.id == id
            && ((tap.start[0] - x).abs().max((tap.start[1] - y).abs()) > Fixed::from_int(9))
        {
            *state = None;
        }
    }

    pub(crate) fn end(
        state: &mut Option<Self>,
        id: i32,
        x: Fixed,
        y: Fixed,
        now: u64,
    ) -> Option<[Fixed; 2]> {
        Self::cancel_drag(state, id, x, y);
        let tap = state.take_if(|t| t.id == id)?;
        (now.saturating_sub(tap.since) <= 270).then_some(tap.start)
    }
}

pub(crate) fn select(game: &mut Game, tap: Option<[Fixed; 2]>) -> bool {
    if !combat_input_enabled(game)
        || game.cine.hides_hud()
        || game.sim.cinematic
        || game.sim.active.aim_mode != AimMode::Auto
        || tap.is_some_and(|[x, y]| crate::touch::over_button(game, x, y))
    {
        return false;
    }
    let cam = game.fx.camera();
    let view = game.fx.view_rect;
    if view.w <= Fixed::ZERO || view.h <= Fixed::ZERO {
        return false;
    }
    let mut pick = None;
    let mut score = f32::MAX;
    let mut first = None;
    let current = game.sim.focus.map(|m| m.target);
    let mut next = current.is_none();
    for t in game.sim.candidates() {
        if let Target::Enemy(uid) = t
            && !game.fx.visible[..game.fx.visible_count].contains(&uid)
        {
            continue;
        }
        let Some(spot) = game.sim.locate(t) else {
            continue;
        };
        let height = match t {
            Target::Node(_, crate::sim::BossNodeKind::CryoCooler, _, _) => spot.radius,
            Target::Node(..) => Fixed::from_int(12),
            Target::Gate(..) => Fixed::from_int(if cam.focal_distance.is_some() { 22 } else { 12 }),
            _ => spot.radius,
        };
        let pos = [spot.x, height, spot.y];
        if crate::view::arena::occluded(cam, &game.sim.tower, pos) {
            continue;
        }
        let [right, up, depth] = to_camera(cam, pos);
        let Some((p, scale)) = project_camera_space(cam, view, right, up, depth) else {
            continue;
        };
        if p.x < view.x || p.y < view.y || p.x >= view.x + view.w || p.y >= view.y + view.h {
            continue;
        }
        if let Some([x, y]) = tap {
            let extra = if game.input_mode == InputMode::Touch {
                16.0
            } else {
                6.0
            };
            let r = (scale * spot.radius).to_f32().clamp(4.0, 128.0);
            let dx = (x - p.x).to_f32();
            let dy = (y - p.y).to_f32();
            let d = dx * dx + dy * dy;
            if d <= (r + extra) * (r + extra) && d < score {
                pick = Some(t);
                score = d;
            }
        } else {
            // L3 cycles mechanisms first, then actors, then destructibles.
            first.get_or_insert(t);
            if next {
                pick = Some(t);
                break;
            }
            if Some(t) == current {
                next = true
            }
        }
    }
    if let Some(t) = pick.or(first)
        && game.sim.focus_on(t)
    {
        game.cues.push(crate::audio::UI_MOVE);
        return true;
    }
    false
}
