//! Live warnings share the simulation's frozen world geometry. The rails
//! stay at the hit boundary as their inner lights converge. Ground graphics
//! are drawn before cover and actors, the target badge shares HP occlusion.
use super::*;
use crate::sim::{FieldEvent, RELAY_HOLD, Sim};
use crate::view::arena::floor::{Frame, emit_world_quad, emit_world_segment};

const F: fn(i32) -> Fixed = Fixed::from_int;
const WARNING: Color = Color::rgb(255, 115, 75);
const GOLD: Color = Color::rgb(255, 225, 138);
pub(super) const PAD: Color = Color::rgb(71, 246, 201);
pub(super) const MARK: Color = Color::rgb(227, 141, 255);
const PALE: Color = Color::rgb(237, 255, 248);

fn remaining(h: &Hazard) -> Fixed {
    (h.delay / h.total.max(Fixed::from_ratio(1, 256))).clamp(Fixed::ZERO, Fixed::ONE)
}

pub(super) fn paint(p: &mut ArenaPainter<'_, '_>, cam: Camera, view: Rect, sim: &Sim) {
    let Some(frame) = Frame::new(p, cam, view) else {
        return;
    };
    for h in &sim.hazards {
        let HazardKind::Field(event) = h.kind else {
            continue;
        };
        if !sim.tower.live_at(h.x, h.y) {
            continue;
        }
        let left = remaining(h);
        match event {
            FieldEvent::Row(lo, hi) | FieldEvent::Column(lo, hi) => {
                let pos = |u: Fixed, v: Fixed| {
                    if matches!(event, FieldEvent::Row(..)) {
                        [u, Fixed::ZERO, h.y + v]
                    } else {
                        [h.x + v, Fixed::ZERO, u]
                    }
                };
                let r = h.radius;
                emit_world_quad(
                    p,
                    frame,
                    [pos(lo, -r), pos(hi, -r), pos(hi, r), pos(lo, r)],
                    Color::rgba(233, 43, 54, 42 + ((Fixed::ONE - left) * 62).to_int() as u8),
                );
                for v in [r, -r] {
                    emit_world_segment(p, frame, pos(lo, v), pos(hi, v), WARNING, F(3));
                    emit_world_segment(
                        p,
                        frame,
                        pos(lo, v * left),
                        pos(hi, v * left),
                        Color { a: 175, ..GOLD },
                        F(2),
                    );
                }
                for end in [lo, hi] {
                    emit_world_segment(p, frame, pos(end, -r), pos(end, r), GOLD, F(2));
                }
                // Static exits remain legible from any camera yaw. Arrows
                // point ACROSS the strip, away from the dangerous centre.
                let count = ((hi - lo).to_int() / 108).clamp(1, 36);
                for i in 0..count {
                    let u = lo + (hi - lo) * (2 * i + 1) / (2 * count);
                    for side in [-1, 1] {
                        let tip = pos(u, (r - F(7)) * side);
                        for step in [-1, 1] {
                            emit_world_segment(
                                p,
                                frame,
                                pos(u + F(10) * step, (r - F(17)) * side),
                                tip,
                                GOLD,
                                F(3),
                            );
                        }
                    }
                }
            }
            _ => {
                let point = |a: i32, r: Fixed| {
                    let angle = F(a) * 15;
                    [
                        h.x + Fixed::cos_deg(angle) * r,
                        Fixed::ZERO,
                        h.y + Fixed::sin_deg(angle) * r,
                    ]
                };
                let r = h.radius;
                let (rim, light, fill, timer) = match event {
                    FieldEvent::Relay(held) => {
                        (PAD, PALE, Color::rgba(17, 202, 162, 62), held / RELAY_HOLD)
                    }
                    FieldEvent::Carrier(_) => (MARK, PALE, Color::rgba(174, 49, 233, 64), left),
                    _ => (WARNING, GOLD, Color::rgba(251, 55, 58, 86), left),
                };
                for i in 0..12 {
                    let a = 2 * i;
                    emit_world_quad(
                        p,
                        frame,
                        [
                            point(a, r),
                            point(a + 1, r),
                            point(a + 2, r),
                            [h.x, Fixed::ZERO, h.y],
                        ],
                        fill,
                    );
                }
                for i in 0..24 {
                    let (a, b) = (i - 6, i - 5);
                    emit_world_segment(p, frame, point(a, r), point(b, r), rim, F(3));
                    if event == FieldEvent::Echo {
                        emit_world_segment(
                            p,
                            frame,
                            point(a, r * left),
                            point(b, r * left),
                            light,
                            F(2),
                        );
                    } else if timer * 24 > F(i) {
                        emit_world_segment(
                            p,
                            frame,
                            point(a, r - F(6)),
                            point(b, r - F(6)),
                            light,
                            F(3),
                        );
                    }
                }
                match event {
                    FieldEvent::Relay(_) => {
                        // A bright split diamond with a clock round it. The
                        // outer ticks disappear, the inner ring fills on hold.
                        for i in 0..4 {
                            emit_world_segment(
                                p,
                                frame,
                                point(i * 6, F(18)),
                                point((i + 1) * 6, F(18)),
                                PALE,
                                F(4),
                            );
                            if left * 4 > F(i) {
                                emit_world_segment(
                                    p,
                                    frame,
                                    point(i * 6 - 1, r - F(12)),
                                    point(i * 6 + 1, r - F(12)),
                                    PAD,
                                    F(3),
                                );
                            }
                        }
                        emit_world_segment(p, frame, point(6, F(7)), point(18, F(7)), PAD, F(4));
                    }
                    FieldEvent::Carrier(_)
                        if sim.boss_uid.is_none() && left < Fixed::from_ratio(2, 5) =>
                    {
                        for i in 0..8 {
                            emit_world_segment(
                                p,
                                frame,
                                point(i * 3, r + F(4)),
                                point(i * 3, F(66)),
                                MARK,
                                F(2),
                            );
                        }
                    }
                    FieldEvent::Echo => {
                        for i in 0..4 {
                            emit_world_segment(
                                p,
                                frame,
                                point(i * 6, r - F(9)),
                                point(i * 6, r + F(5)),
                                GOLD,
                                F(4),
                            );
                        }
                    }
                    _ => {}
                }
            }
        }
    }
}

pub(super) fn carrier(sim: &Sim) -> Option<(u32, Fixed)> {
    sim.hazards.iter().find_map(|h| match h.kind {
        HazardKind::Field(FieldEvent::Carrier(id)) => Some((id, remaining(h))),
        _ => None,
    })
}

pub(super) fn target(p: &mut ArenaPainter<'_, '_>, at: Point, left: Fixed) {
    rooms::symbol(p, at, [8, 28, 34, 93, 34, 28, 8], MARK);
    p.fill(
        Rect::new(at.x - F(9), at.y + F(9), F(18) * left, F(2)),
        PALE,
        Fixed::ZERO,
    );
}
