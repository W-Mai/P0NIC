//! Change where pressure arrives from, not the spawn budget or the time
//! available to read warnings. Layout choices never spend additional RNG.
use super::{
    ARENA_H, ARENA_W, Mobility, RoomDef, RoomKind, Sim, TOWER_TILE, dist, enemies::ELITE_SCALE,
};
use crate::data::EnemyId;
use mirui::types::Fixed;

const F: fn(i32) -> Fixed = Fixed::from_int;

impl Sim {
    pub(super) fn wave_entry(&mut self) -> (Fixed, Fixed) {
        if self.daily_run {
            return self.edge_point();
        }
        let side = self.rng.below(4);
        let t = self.rng.next_fixed();
        // N, E, S, W. The opening side rotates with the run across all 20 waves.
        let beat = (self.wave_time.to_int() as u32 / 4 + self.config.seed as u32 % 4) % 4;
        let (edge, along) = match self.wave {
            // Act I (W1–5): readable single front -> opposite wings -> L-corner -> office flanks
            1 => (beat, Fixed::from_ratio(1, 5) + t * Fixed::from_ratio(3, 5)),
            2 => ((beat + 2 * (side % 2)) % 4, t),
            3 => ((beat + side % 2) % 4, t),
            4 => (1 + 2 * (side % 2), t),
            5 => (side, Fixed::from_ratio(1, 6) + t * Fixed::from_ratio(2, 3)),
            // Act II (W6–10): boardroom aisles -> cross corridors -> corner pinches
            6 => (2 * (side % 2), t),
            7 => ((beat + side % 2) % 4, Fixed::from_ratio(1, 4) + t / 2),
            8 => (side, Fixed::from_ratio(1, 4) + t / 2),
            9 => (
                side,
                if t < Fixed::HALF {
                    t / 3
                } else {
                    Fixed::ONE - t / 3
                },
            ),
            10 => ((beat + 2 * (side % 2)) % 4, t),
            // Act III (W11–15): datacenter hot/cold horizontal sweeps & rotating fronts
            11 => (
                1 + 2 * (side % 2),
                if (side / 2) == 0 {
                    t / 2
                } else {
                    Fixed::HALF + t / 2
                },
            ),
            12 => ((beat + side % 3) % 4, t),
            13 => (beat, t),                        // the hot front rotates
            14 => ((beat + 2 * (side % 2)) % 4, t), // two opposite firing lanes
            15 => (
                side,
                if t < Fixed::HALF {
                    t / 2
                } else {
                    Fixed::HALF + t / 2
                },
            ),
            // Act IV (W16–20): executive war-room pincers & boss gauntlets
            16 => ((beat + 2 * (side % 2)) % 4, Fixed::from_ratio(1, 4) + t / 2),
            17 => (
                1 + 2 * (side % 2),
                if side < 2 { t } else { Fixed::ONE - t },
            ),
            18 => (side, t),
            19 => ((beat + side % 2) % 4, t), // close a corner, then swing round it
            _ => (
                side,
                if side % 2 == beat % 2 {
                    t / 3
                } else {
                    Fixed::ONE - t / 3
                },
            ),
        };
        let x = (along * ARENA_W).clamp(F(28), ARENA_W - F(28));
        let y = (along * ARENA_H).clamp(F(28), ARENA_H - F(28));
        let at = |edge| match edge {
            0 => (x, F(24)),
            1 => (ARENA_W - F(24), y),
            2 => (x, ARENA_H - F(24)),
            _ => (F(24), y),
        };
        let (sx, sy) = at(edge);
        if dist(sx, sy, self.player.x, self.player.y) < F(185) {
            at((edge + 2) % 4)
        } else {
            (sx, sy)
        }
    }

    /// One specialist in three belongs to the room rather than the floor.
    /// Even a repeated layout gets a different vanguard on reinforcement.
    pub(super) fn room_specialist(&self, room: RoomDef, k: usize, draw: EnemyId) -> EnemyId {
        use EnemyId::*;
        let lap = self.tower.lap;
        if self.tower.floor < 4 && lap == 0 || self.daily_run {
            return draw;
        }
        let turn = usize::from(room.combat_waves_left)
            + usize::from(lap)
            + usize::from(self.tower.interior_variant(room));
        if !(k + turn).is_multiple_of(3) {
            return draw;
        }
        let trio = match room.kind {
            RoomKind::CombatMeeting => [Inbox, Meeting, Fragment],
            RoomKind::CombatCubicles => [Ticket, Semaphore, Runner],
            RoomKind::CombatPantry => [MaoDie, Cache, MilkFrog],
            RoomKind::ServerRack => [Daemon, Leak, Assert],
            RoomKind::EliteTrial => [Mambo, Mutex, RaceCondition],
            _ => return draw,
        };
        trio[(k / 3 + turn) % 3]
    }

    /// Distribute each squad naturally across the room:
    /// - 1–2 vanguard foes (`k < 2`) open in the visible mid-room ahead of the
    ///   player so entering even a large room immediately shows action.
    /// - The rest spread organically around the room center (1F–3F) or along
    ///   authored aisles, corners, and flanks (4F+), keeping full room depth
    ///   without pushing everyone to the far wall or cramping everyone on-screen.
    /// - Every foe preserves anti-ambush player clearance and prop avoidance.
    pub(super) fn room_entry(
        &self,
        room: RoomDef,
        k: usize,
        kind: EnemyId,
        elite: bool,
        jitter: [Fixed; 2],
    ) -> (Fixed, Fixed) {
        let (cx, cy) = room.center_world();
        if self.daily_run {
            let (w, h) = if self.tower.floor <= 1 {
                (180, 120)
            } else {
                (200, 130)
            };
            return (cx + jitter[0] * w, cy + jitter[1] * h);
        }
        let radius = kind.def().radius * if elite { ELITE_SCALE } else { Fixed::ONE };
        let (px, py) = (self.player.x, self.player.y);
        let turn = usize::from(room.combat_waves_left) + usize::from(self.tower.lap);
        let early_floor = self.tower.floor <= 3 && self.tower.lap == 0;
        let [a, b] = jitter;

        let min_x = F((i32::from(room.x0) + 1) * TOWER_TILE + 20) + radius;
        let max_x = F((i32::from(room.x0 + room.w) - 1) * TOWER_TILE - 20) - radius;
        let min_y = F((i32::from(room.y0) + 1) * TOWER_TILE + 20) + radius;
        let max_y = F((i32::from(room.y0 + room.h) - 1) * TOWER_TILE - 20) - radius;
        let in_room = |x: Fixed, y: Fixed| x >= min_x && x <= max_x && y >= min_y && y <= max_y;

        let clear = |x: Fixed, y: Fixed, min_player_dist: Fixed| {
            in_room(x, y)
                && self.tower.fits(x, y, radius, Mobility::Ground)
                && dist(x, y, px, py) >= min_player_dist + radius
                && !self.world_props.props.iter().any(|p| {
                    p.room_id == room.id
                        && p.blocks_actor()
                        && dist(x, y, p.x, p.y) < p.radius + radius
                })
        };
        let spaced = |x: Fixed, y: Fixed| {
            self.enemies
                .iter()
                .all(|e| !e.alive || dist(x, y, e.x, e.y) >= e.radius + radius + F(12))
        };

        // Vanguard (first 2 foes of the wave): place visibly ahead toward room center
        // (~185u..310u) so entering a room immediately gives readable contact.
        if k < 2 {
            let center_d = dist(px, py, cx, cy);
            let base_deg = if center_d >= F(24) {
                (Fixed::atan2(cy - py, cx - px) * F(180) / Fixed::PI).to_int()
            } else {
                ((turn as i32 * 97 + k as i32 * 53) % 360) - 180
            };
            let base_swing = if k == 0 { -22 } else { 28 } + (a * F(18)).to_int();
            let target_r = F(195) + b.abs() * F(105);
            let mut spare = None;
            for i in 0..16i32 {
                let sign = if (i & 1) == 0 { 1 } else { -1 };
                let swing = (base_swing + ((i + 1) / 2) * 16 * sign).clamp(-68, 68);
                let r = (target_r + F((i % 3 - 1) * 26)).clamp(F(145) + radius, F(330));
                let ang = Fixed::from_int(base_deg + swing);
                let x = px + Fixed::cos_deg(ang) * r;
                let y = py + Fixed::sin_deg(ang) * r;
                if !clear(x, y, F(135)) {
                    continue;
                }
                spare.get_or_insert((x, y));
                if spaced(x, y) {
                    return (x, y);
                }
            }
            if let Some(pos) = spare {
                return pos;
            }
        }

        // Main squad: natural room-anchored distribution (center/mid-room scatter on 1F–3F,
        // authored aisles/corners/flanks on 4F+), preserving room depth and cover play.
        let reach = |n: u8| F(((i32::from(n) - 2) * TOWER_TILE / 2 - 32).clamp(64, 510));
        let (full_w, full_h) = (reach(room.w), reach(room.h));
        let (w, h, u, v) = if early_floor {
            let w = full_w.min(F(if self.tower.floor <= 1 { 290 } else { 340 }));
            let h = full_h.min(F(if self.tower.floor <= 1 { 200 } else { 230 }));
            (w, h, a, b)
        } else {
            let formation = match room.kind {
                RoomKind::CombatCubicles => turn % 2,
                RoomKind::CombatPantry => 1 + turn % 2,
                RoomKind::CombatMeeting => {
                    if turn.is_multiple_of(2) {
                        3
                    } else {
                        0
                    }
                }
                RoomKind::EliteTrial => 2 + turn % 2,
                _ => 0,
            };
            let side = if (k + turn).is_multiple_of(2) { 1 } else { -1 };
            let flank = Fixed::from_ratio(7, 10) + a / 4;
            let (u, v) = match formation {
                0 => (flank * side, b),
                1 => (a, flank * side),
                2 => (
                    flank * side,
                    (Fixed::from_ratio(7, 10) + b / 4) * if k % 4 < 2 { 1 } else { -1 },
                ),
                _ => (a, flank * if py < cy { 1 } else { -1 }),
            };
            (full_w, full_h, u, v)
        };

        for min_dist in [F(135), F(108)] {
            let mut spare = None;
            for i in 0..24i32 {
                let (dx, dy) = match i {
                    0 => (u, v),
                    1 => (u, -v),
                    2 => (-u, v),
                    3 => (-u, -v),
                    _ => {
                        let step = |t: i32| Fixed::from_ratio(t.rem_euclid(201) - 100, 100);
                        (
                            step((u * 100).to_int() + i * 77),
                            step((v * 100).to_int() + i * 113),
                        )
                    }
                };
                let (x, y) = (cx + dx * w, cy + dy * h);
                if !clear(x, y, min_dist) {
                    continue;
                }
                spare.get_or_insert((x, y));
                if spaced(x, y) {
                    return (x, y);
                }
            }
            if let Some(pos) = spare {
                return pos;
            }
            // Tile scan fallback: prefer a safe floor tile nearest room center so we neither
            // clump in one corner nor push every unit onto the opposite wall.
            let mut best: Option<(Fixed, (Fixed, Fixed))> = None;
            for row in room.y0 + 1..room.y0 + room.h - 1 {
                for col in room.x0 + 1..room.x0 + room.w - 1 {
                    let x = super::terrain::tile_center(col.into());
                    let y = super::terrain::tile_center(row.into());
                    if !clear(x, y, min_dist) {
                        continue;
                    }
                    let score = dist(x, y, cx, cy);
                    if best.is_none_or(|(best_s, _)| score < best_s) {
                        best = Some((score, (x, y)));
                    }
                }
            }
            if let Some((_, pos)) = best {
                return pos;
            }
        }
        (cx, cy)
    }
}
