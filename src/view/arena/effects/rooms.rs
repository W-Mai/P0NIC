//! Projected floor wiring runs behind the actors. Switch labels and the
//! travelling microphone use the same high-resolution path as enemy HP.
use super::*;
use crate::sim::{PropKind, RoomBeat, RoomCue, Sim, TOWER_TILE, rooms::LANE};

pub(super) const GOLD: Color = Color::rgb(255, 203, 73);
const POWER: Color = Color::rgb(74, 228, 255);
const OPEN: Color = Color::rgb(94, 249, 158);
const MIC: [u8; 7] = [28, 28, 93, 93, 34, 28, 8];
const BOLT: [u8; 7] = [6, 12, 24, 62, 12, 24, 16];
const CHIP: [u8; 7] = [42, 127, 65, 93, 65, 127, 42];
const PAGE: [u8; 7] = [126, 66, 122, 66, 122, 66, 126];

pub(super) fn symbol(p: &mut ArenaPainter<'_, '_>, at: Point, rows: [u8; 7], ink: Color) {
    let f = Fixed::from_int;
    p.fill(
        Rect::new(at.x - f(9), at.y - f(9), f(18), f(18)),
        Color::rgba(11, 12, 37, 225),
        Fixed::ZERO,
    );
    for (row, bits) in rows.into_iter().enumerate() {
        for x in 0..7 {
            if bits & (64 >> x) != 0 {
                p.fill(
                    Rect::new(
                        at.x + f(x * 2 - 7),
                        at.y + f(row as i32 * 2 - 7),
                        f(2),
                        f(2),
                    ),
                    ink,
                    Fixed::ZERO,
                );
            }
        }
    }
}

pub(super) fn mic(p: &mut ArenaPainter<'_, '_>, at: Point, t: Fixed) {
    let f = Fixed::from_int;
    symbol(p, at, MIC, GOLD);
    p.fill(
        Rect::new(at.x - f(9), at.y + f(9), f(9) * t, f(2)),
        GOLD,
        Fixed::ZERO,
    );
}

fn marked(sim: &Sim) -> Option<&crate::sim::Prop> {
    let want = match sim.room_task.beat {
        RoomBeat::Powered => PropKind::LootServerBlue,
        RoomBeat::Circuit => PropKind::ExplosiveBattery,
        _ if sim.tower.active
            && sim.tower.vault_unlocked
            && sim.debt.pct > 0
            && sim.tower.rooms[usize::from(sim.tower.current_room)].kind
                == crate::sim::RoomKind::Vault =>
        {
            PropKind::VendingShredder
        }
        _ => return None,
    };
    sim.world_props.props.iter().find(|p| {
        p.active
            && p.kind == want
            && sim.tower.live_at(p.x, p.y)
            && sim.is_switch(p)
            && (want == PropKind::VendingShredder || p.room_id == sim.room_task.room)
    })
}

pub(super) fn label(p: &mut ArenaPainter<'_, '_>, cam: Camera, view: Rect, game: &Game) {
    let sim = &game.sim;
    let Some(prop) = marked(sim) else {
        return;
    };
    let f = Fixed::from_int;
    if p.occluded([prop.x, f(20), prop.y]) {
        return;
    }
    if let Some(mut point) = project(cam, view, [prop.x, f(48), prop.y])
        && on_screen(view, point)
    {
        point.y -= f(14);
        match prop.kind {
            PropKind::ExplosiveBattery => symbol(
                p,
                point,
                BOLT,
                if game.hud.room_signal == 2 {
                    OPEN
                } else {
                    POWER
                },
            ),
            PropKind::VendingShredder => symbol(p, point, PAGE, GOLD),
            _ => symbol(p, point, CHIP, GOLD),
        }
    }
}

pub(super) fn wiring(p: &mut ArenaPainter<'_, '_>, cam: Camera, view: Rect, game: &Game) {
    use RoomBeat::*;
    let s = &game.sim;
    let task = s.room_task;
    if !matches!(task.beat, Powered | Circuit | Shorted | Break) {
        return;
    }
    let f = Fixed::from_int;
    let r = s.tower.rooms[usize::from(task.room)];
    let (cx, cy) = r.center_world();
    let mut line = |a: (Fixed, Fixed), b: (Fixed, Fixed), ink: Color| {
        if let Some((from, to)) = super::super::camera::project_segment(
            cam,
            view,
            [a.0, Fixed::ONE, a.1],
            [b.0, Fixed::ONE, b.1],
        ) {
            p.line(from, to, Color::rgba(14, 20, 48, 176), f(6));
            p.line(from, to, ink, f(2));
        }
    };
    if task.beat == Powered {
        let h = f((i32::from(r.h) - 2) * TOWER_TILE / 2);
        for off in [-LANE, LANE] {
            line(
                (cx + off, cy - h),
                (cx + off, cy + h),
                Color::rgba(91, 210, 248, 148),
            );
            line((cx + off, cy - f(65)), (cx, cy - f(65)), GOLD);
        }
        return;
    }
    let wire = if matches!(game.hud.room_cue, Some(RoomCue::Active(Circuit)))
        && game.hud.room_signal != 2
    {
        POWER
    } else {
        OPEN
    };
    let mut start = (cx, cy);
    if task.beat == Circuit
        && let Some(prop) = marked(s)
    {
        if let Some((x, y, _)) = s.coffee_target() {
            start = (x, y);
        }
        line((prop.x, prop.y), start, wire);
    }
    if let Some(end) = s.nearest_door(r) {
        let turn = (end.0, start.1);
        line(start, turn, wire);
        line(turn, end, wire);
        let phase = Fixed::from_ratio(((game.clock_ms / 12) % 80) as i32, 80);
        let (a, b, t) = if phase < Fixed::HALF {
            (start, turn, phase * 2)
        } else {
            (turn, end, phase * 2 - Fixed::ONE)
        };
        let at = [a.0 + (b.0 - a.0) * t, Fixed::ONE, a.1 + (b.1 - a.1) * t];
        if let Some(q) = project(cam, view, at)
            && on_screen(view, q)
        {
            p.disc(q, f(3), Color::rgb(231, 255, 254));
        }
    }
}
