//! Authored room footprints. Keep the full outer walking lane and the centre
//! (mission triggers, rewards and lift) free, even in the short annexes.
use super::{RoomDef, RoomKind, RouteForkKind, Sim, TOWER_TILE, TileKind, TowerState};
use mirui::types::Fixed;

pub(super) const CLASSIC_COLS: u8 =
    (super::ARENA_W.to_int() as u32).div_ceil(TOWER_TILE as u32) as u8;
pub(super) const CLASSIC_ROWS: u8 =
    (super::ARENA_H.to_int() as u32).div_ceil(TOWER_TILE as u32) as u8;

impl TowerState {
    pub(super) fn furnish_structure(&mut self, room: RoomDef) {
        use TileKind::{ArmoredGlass, Bulkhead, Gap, Pillar, Plinth, WallGlass};
        let plan = self.interior_variant(room);
        let deep = self.floor >= 3 || self.lap > 0;
        let floor = self.floor;
        let (w, h) = (room.w, room.h);
        if w < 9 || h < 6 {
            return;
        }
        let (cx, cy) = (w / 2, h / 2);
        let mut put = |x: u8, y: u8, k| {
            if x < 2 || x + 2 >= w || y < 2 || y + 2 >= h {
                return;
            }
            let (c, r) = (usize::from(room.x0 + x), usize::from(room.y0 + y));
            if self.tile(c, r) == TileKind::Floor {
                self.set_tile(c, r, k);
            }
        };
        match room.kind {
            RoomKind::CombatPantry => {
                // A low serving island offers a shooting lane across the spill.
                // Later kitchens gain an opposing breakable sneeze guard.
                let (bar, screen) = if plan == 0 {
                    (cx + 2, cx - 2)
                } else {
                    (cx - 2, cx + 2)
                };
                put(bar, cy, if plan == 2 && deep { WallGlass } else { Plinth });
                if deep {
                    put(screen, cy, WallGlass);
                    if floor >= 4 && h >= 7 {
                        put(screen, cy - 1, WallGlass);
                    }
                } else if h >= 9 {
                    put(bar, cy - 1, Plinth);
                }
            }
            RoomKind::CombatMeeting => {
                // Offset the two screens for a cross-aisle. The lab's window
                // on 3F is permanent; the speaker can be flanked on the right.
                let (a, b) = (cx - 2, cx + 2);
                put(a, cy, if floor == 3 { ArmoredGlass } else { WallGlass });
                if deep || plan == 1 {
                    put(b, if plan == 0 { cy } else { cy - 1 }, WallGlass);
                }
                if h >= 8 && plan == 2 {
                    put(a, cy + 1, Plinth);
                }
            }
            RoomKind::ServerRack => {
                // Cable drops line up with the server banks, outside the
                // central discharge lane. The second annex has a return duct.
                let x = if room.id == 7 { cx - 2 } else { cx + 2 };
                put(x, cy, Gap);
                if h >= 8 {
                    put(x, cy - 1, Gap);
                } else if h == 6 && w >= 11 {
                    put(x - 1, cy, Gap);
                }
                let side = if x < cx { cx + 2 } else { cx - 2 };
                if floor == 7 {
                    put(side, cy, Bulkhead);
                } else if deep {
                    put(side, cy, if plan == 1 { Plinth } else { WallGlass });
                }
            }
            RoomKind::EliteTrial => {
                // One permanent load-bearing pier replaces the pillar and
                // neighbouring pane. The other piece of cover can still break.
                let east = room.id == 8;
                let side = if east { cx + 2 } else { cx - 2 };
                let column = if east && w.is_multiple_of(2) {
                    cx + 1
                } else {
                    side
                };
                let row = if east { cy } else { cy - 1 };
                put(column, row, Pillar);
            }
            RoomKind::CombatCubicles => {
                let reach = if w >= 19 {
                    5
                } else if w >= 11 {
                    3
                } else {
                    2
                };
                let (a, b) = (cx - reach, cx + reach);
                // A wider office gets longer runs of service islands.
                match floor {
                    1 => {
                        put(a, cy, Bulkhead);
                        if w >= 14 {
                            put(b, cy - 1, Gap);
                        }
                    }
                    2 => {
                        put(a, cy, Gap);
                        put(b, cy - 1, Plinth);
                    }
                    3 => {
                        put(a, cy, ArmoredGlass);
                        put(b, cy - 1, Plinth);
                    }
                    4 => {
                        put(a, cy, Pillar);
                        put(b, cy - 1, Gap);
                    }
                    5 => {
                        put(a, cy - 1, Gap);
                        put(b, cy, Pillar);
                    }
                    6 => {
                        // A missing floor on each side of a central skybridge.
                        // A wide room retains two flanking paths as well.
                        for x in a..=cx - 2 {
                            put(x, cy, Gap);
                        }
                        for x in cx + 2..=b {
                            put(x, cy, Gap);
                        }
                    }
                    _ => {
                        put(a, cy, Bulkhead);
                        put(b, cy - 1, Gap);
                        if h >= 7 {
                            put(a, cy - 1, Bulkhead);
                            put(b, cy, Gap);
                        }
                    }
                }
            }
            RoomKind::BossHall => {
                // Keep the four destructible cover sites, the central boss
                // spawn, the exit, and reward pedestals. The two wings afford
                // different escape routes against each floor's signature move.
                let (left, right) = match floor {
                    1 => (Plinth, TileKind::Floor),
                    2 => (Gap, Plinth),
                    3 => (ArmoredGlass, Plinth),
                    4 => (Pillar, Gap),
                    5 => (Gap, Pillar),
                    6 => (Gap, Gap),
                    _ => (Bulkhead, Gap),
                };
                let (x, z) = (3, w - 4);
                put(x, cy, left);
                put(z, cy, right);
                if floor == 6 {
                    put(x - 1, cy, left);
                    put(z + 1, cy, right);
                }
            }
            _ => {}
        }
    }
}

impl Sim {
    /// Classic floors stay open through the tutorial and during boss fights.
    /// Equipment plinths and service slots are level with the firing plane;
    /// they never change a classic projectile or block a route objective.
    pub(super) fn layout_classic_floor(&mut self, route: RouteForkKind) {
        let is_boss_wave = self.mode == super::RunMode::BossRush || self.wave_def().boss.is_some();
        let t = &mut self.tower;
        debug_assert!(!t.active);
        t.room_count = 0;
        t.rooms[0] = RoomDef::default();
        t.tiles.fill(TileKind::Void as u8);
        // Keep Boss Rush, DoubleTrouble, and Act Boss waves completely open for full dodge sightlines;
        // regular Classic waves (W1..=W19) get Act-themed department WallGlass & datacenter Gap trenches!
        if is_boss_wave || route == RouteForkKind::DoubleTrouble {
            return;
        }
        let (w, h) = (CLASSIC_COLS, CLASSIC_ROWS);
        t.rooms[0] = RoomDef {
            active: true,
            w,
            h,
            cleared: true,
            ..Default::default()
        };
        t.room_count = 1;
        for y in 0..h {
            for x in 0..w {
                t.set_tile(x.into(), y.into(), TileKind::Floor);
            }
        }
        let server = route == RouteForkKind::ServerAnomaly;
        let mut slot = |x: usize, y: usize, k: TileKind| {
            if x >= usize::from(w) || y >= usize::from(h) {
                return;
            }
            let centre = |i| Fixed::from_int(i * TOWER_TILE + TOWER_TILE / 2);
            if (self.player.x - centre(x as i32)).abs() < Fixed::from_int(112)
                && (self.player.y - centre(y as i32)).abs() < Fixed::from_int(112)
            {
                return;
            }
            t.set_tile(x, y, k);
        };
        // Anchor pairs sit between the existing eight spawn points.
        let (left, right) = if server { (4, 15) } else { (7, 12) };
        let (a, b) = if self.wave.is_multiple_of(2) {
            (3, 8)
        } else {
            (8, 3)
        };
        if self.wave < 6 && route == RouteForkKind::StandardSprint {
            // Act I (W1–W4): 4 symmetric smashable department WallGlass dividers
            // inside CLASSIC_COLS (20) x CLASSIC_ROWS (13), framing the corner wings!
            slot(4, 2, TileKind::WallGlass);
            slot(15, 2, TileKind::WallGlass);
            slot(4, 10, TileKind::WallGlass);
            slot(15, 10, TileKind::WallGlass);
        } else if route == RouteForkKind::PantryIncident {
            slot(4, a, TileKind::Plinth);
            slot(15, b, TileKind::Plinth);
            // Breakable glass café screens framing the cross-avenue.
            slot(6, 3, TileKind::WallGlass);
            slot(13, 3, TileKind::WallGlass);
            slot(6, 9, TileKind::WallGlass);
            slot(13, 9, TileKind::WallGlass);
        } else {
            slot(left, a, TileKind::Gap);
            slot(
                right,
                b,
                if server || self.wave >= 11 {
                    TileKind::Gap
                } else {
                    TileKind::Plinth
                },
            );
            if server || self.wave >= 11 {
                slot(left, a + 1, TileKind::Gap);
                slot(right, b + 1, TileKind::Gap);
                if self.wave.is_multiple_of(2) {
                    slot(6, 4, TileKind::WallGlass);
                    slot(13, 8, TileKind::WallGlass);
                }
            } else {
                // Act II department glass dividers framing the office floor.
                slot(6, a, TileKind::WallGlass);
                slot(13, b, TileKind::WallGlass);
            }
        }
    }
}
