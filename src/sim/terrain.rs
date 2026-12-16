//! Shared traversal rules for feet, hovering equipment and true flight.
//! A decorative gait never grants collision privileges.
use super::{Enemy, Sim, TOWER_TILE, TileKind, TowerState, dist};
use crate::data::{EffectSpec, EnemyBehavior, EnemyId, TransformTag, WeaponId};
use mirui::types::Fixed;

const F: fn(i32) -> Fixed = Fixed::from_int;
pub const FLIGHT_DURATION: Fixed = Fixed::from_int(5);
pub const LANDING_WARNING: Fixed = Fixed::from_ratio(3, 2);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mobility {
    #[default]
    Ground,
    Hover,
    Flight,
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Traversal {
    pub(super) remaining: Fixed,
    pub(super) spent: bool,
    // Derived from equipment when the ring changes and on checkpoint load.
    hover: bool,
    lift: bool,
}

/// Contact with the first solid cell, as an exact fraction of the ray.
/// Keeping the fraction avoids losing an entire tile to rounding long beams.
#[derive(Clone, Copy)]
pub(super) struct CoverHit {
    pub col: usize,
    pub row: usize,
    run: i64,
    span: i64,
}
impl CoverHit {
    pub fn before(self, delta: Fixed) -> Fixed {
        let bits = i64::from(delta.to_bits());
        let travel = (bits.abs() * self.run / self.span - 1).max(0);
        Fixed::from_bits((bits.signum() * travel) as i32)
    }
}

impl TowerState {
    pub(super) fn shot_path_clear(&self, x: Fixed, y: Fixed, tx: Fixed, ty: Fixed) -> bool {
        self.first_cover(x, y, tx, ty).is_none()
    }

    /// Walk the tile boundaries with integer cross products. Both adjoining
    /// cells count on a corner tie, including in the reverse direction.
    pub(super) fn first_cover(&self, x: Fixed, y: Fixed, tx: Fixed, ty: Fixed) -> Option<CoverHit> {
        if !self.active {
            return None;
        }
        let (mut col, mut row) = Self::world_to_tile(x, y);
        if self.tile(col, row).blocks_shot() {
            return Some(CoverHit {
                col,
                row,
                run: 0,
                span: 1,
            });
        }
        let end = Self::world_to_tile(tx, ty);
        if (col, row) == end {
            return None;
        }
        let tile = i64::from(F(TOWER_TILE).to_bits());
        let axis = |cell: usize, from: Fixed, to: Fixed| {
            let origin = i64::from(from.to_bits());
            let delta = i64::from(to.to_bits()) - origin;
            let edge = (cell as i64 + i64::from(delta > 0)) * tile;
            (delta.signum() as isize, (edge - origin).abs(), delta.abs())
        };
        let (sx, mut left_x, dx) = axis(col, x, tx);
        let (sy, mut left_y, dy) = axis(row, y, ty);
        while (col, row) != end {
            let cross_x = col != end.0 && (row == end.1 || left_x * dy <= left_y * dx);
            let cross_y = row != end.1 && (col == end.0 || left_y * dx <= left_x * dy);
            let (run, span) = if cross_x { (left_x, dx) } else { (left_y, dy) };
            if cross_x && cross_y {
                for (col, row) in [
                    (col.saturating_add_signed(sx), row),
                    (col, row.saturating_add_signed(sy)),
                ] {
                    if self.tile(col, row).blocks_shot() {
                        return Some(CoverHit {
                            col,
                            row,
                            run,
                            span,
                        });
                    }
                }
            }
            if cross_x {
                col = col.saturating_add_signed(sx);
                left_x += tile;
            }
            if cross_y {
                row = row.saturating_add_signed(sy);
                left_y += tile;
            }
            if self.tile(col, row).blocks_shot() {
                return Some(CoverHit {
                    col,
                    row,
                    run,
                    span,
                });
            }
        }
        None
    }

    pub(super) fn ray_limit(
        &self,
        x: Fixed,
        y: Fixed,
        dx: Fixed,
        dy: Fixed,
        reach: Fixed,
    ) -> Fixed {
        self.first_cover(x, y, x + dx * reach, y + dy * reach)
            .map_or(reach, |hit| hit.before(reach))
    }
}

impl Enemy {
    pub fn mobility(&self) -> Mobility {
        if self.kind.flies() {
            Mobility::Flight
        } else {
            Mobility::Ground
        }
    }
}

impl EnemyId {
    pub fn flies(self) -> bool {
        matches!(self.def().behavior, EnemyBehavior::Wraith)
            || matches!(self, Self::Swarm | Self::BigSwarm)
    }
}

/// Grid coordinates occupied by a square footprint. Touching an edge is safe.
fn span(pos: Fixed, radius: Fixed) -> (usize, usize) {
    let size = i64::from(F(TOWER_TILE).to_bits());
    let (p, r) = (i64::from(pos.to_bits()), i64::from(radius.to_bits()));
    let lo = (p - r).max(0) / size;
    let hi = (p + r - 1).max(0) / size;
    (lo as usize, hi.max(lo) as usize)
}

impl TowerState {
    /// Classic waves with interactive flooring also use the tile grid, but
    /// never acquire tower doors, exploration or a room combat state.
    pub fn has_floor(&self) -> bool {
        self.active || self.room_count != 0
    }

    pub fn tile_world(&self, x: Fixed, y: Fixed) -> TileKind {
        let (c, r) = Self::world_to_tile(x, y);
        self.tile(c, r)
    }

    pub(crate) fn fits(&self, x: Fixed, y: Fixed, radius: Fixed, mode: Mobility) -> bool {
        if !self.has_floor() {
            return true;
        }
        let (x0, x1) = span(x, radius);
        let (y0, y1) = span(y, radius);
        (y0..=y1).all(|r| (x0..=x1).all(|c| self.tile(c, r).admits(mode)))
    }

    /// Sample only the leading face along the active axis. The caller bounds
    /// each substep so neither a dash nor a shove can skip an entire tile.
    fn blocker(
        &self,
        old: Fixed,
        next: Fixed,
        side: Fixed,
        radius: Fixed,
        vertical: bool,
        mode: Mobility,
    ) -> Option<(usize, usize, TileKind)> {
        let (a, b) = span(next, radius);
        let front = if next > old { b } else { a };
        let (lo, hi) = span(side, radius);
        let mut gap = None;
        for i in lo..=hi {
            let (c, r) = if vertical { (i, front) } else { (front, i) };
            let k = self.tile(c, r);
            if !k.admits(mode) {
                if k != TileKind::Gap {
                    return Some((c, r, k));
                }
                gap = Some((c, r, k));
            }
        }
        gap
    }
}

fn edge(old: Fixed, next: Fixed, cell: usize, radius: Fixed) -> Fixed {
    let wall = F(cell as i32 * TOWER_TILE);
    if next > old {
        (wall - radius).max(old)
    } else {
        (wall + F(TOWER_TILE) + radius).min(old)
    }
}

pub(super) fn tile_center(i: usize) -> Fixed {
    F(i as i32 * TOWER_TILE + TOWER_TILE / 2)
}

impl Sim {
    pub(super) fn refresh_traversal(&mut self) {
        self.traversal.hover = self.items.iter().any(|it| {
            it.def.def().effects.iter().any(|eff| {
                matches!(
                    eff,
                    EffectSpec::SlackRegen | EffectSpec::LieFlat | EffectSpec::MentalResign
                )
            })
        });
        self.traversal.lift = self.has_effect(EffectSpec::Flight)
            || self
                .weapons
                .iter()
                .any(|w| w.def == WeaponId::LevitationStone);
    }

    pub(crate) fn base_mobility(&self) -> Mobility {
        if self.has_transformation(TransformTag::MemeCat)
            || self.tainted_kind() == Some(super::TaintedKind::ZeroMarginIntern)
        {
            Mobility::Flight
        } else if self.traversal.hover
            || self.has_transformation(TransformTag::AiCode)
            || self.has_transformation(TransformTag::SlackHeal)
            || self.has_transformation(TransformTag::VoidKernel)
        {
            Mobility::Hover
        } else {
            Mobility::Ground
        }
    }

    pub fn mobility(&self) -> Mobility {
        if self.traversal.remaining > Fixed::ZERO {
            Mobility::Flight
        } else {
            self.base_mobility()
        }
    }

    pub fn flight_left(&self) -> Fixed {
        self.traversal.remaining
    }

    pub fn flight_equipped(&self) -> bool {
        self.traversal.lift
    }

    pub fn flight_ready(&self) -> bool {
        self.traversal.lift && !self.traversal.spent && self.mobility() != Mobility::Flight
    }

    pub(super) fn tick_flight(&mut self, dt: Fixed) {
        if self.cinematic || self.traversal.remaining <= Fixed::ZERO {
            return;
        }
        let remaining = self.traversal.remaining;
        self.traversal.remaining = (remaining - dt).max(Fixed::ZERO);
        if remaining > LANDING_WARNING && self.traversal.remaining <= LANDING_WARNING {
            self.emit(super::SimEvent::LandingSoon);
        }
        if self.traversal.remaining > Fixed::from_ratio(2, 5) {
            return;
        }
        let (x, y, r) = (self.player.x, self.player.y, self.player.radius);
        let mode = self.base_mobility();
        if self.tower.fits(x, y, r, mode) {
            return;
        }
        // Coast to a visible bank during the final fraction of a second. Only
        // grant landing grace when the timer has to finish the crossing.
        let (tx, ty) = self.safe_floor_near(x, y, r, mode, true);
        if self.traversal.remaining <= Fixed::ZERO {
            self.player.x = tx;
            self.player.y = ty;
            self.player.invuln = self.player.invuln.max(Fixed::from_ratio(7, 20));
        } else {
            let a = dt / remaining;
            self.player.x = x + (tx - x) * a;
            self.player.y = y + (ty - y) * a;
            self.clamp_player_to_tower(x, y);
        }
    }

    pub(super) fn floor_drop(&self, x: Fixed, y: Fixed, r: Fixed) -> (Fixed, Fixed) {
        if self.tower.fits(x, y, r, Mobility::Ground) {
            (x, y)
        } else {
            self.safe_floor_near(x, y, r, Mobility::Ground, false)
        }
    }

    /// Prefer a nearby point on the correct side of the wall over a blind
    /// teleport to a potentially occupied room centre. Used only for repairs,
    /// new spawns and landings, never for normal movement.
    pub(super) fn safe_floor_near(
        &self,
        x: Fixed,
        y: Fixed,
        radius: Fixed,
        mode: Mobility,
        landing: bool,
    ) -> (Fixed, Fixed) {
        if !self.tower.has_floor() {
            return (x, y);
        }
        let t = &self.tower;
        let ri = t
            .active_combat_room
            .map(usize::from)
            .or_else(|| t.room_at(x, y))
            .unwrap_or(usize::from(t.current_room));
        let Some(room) = t.rooms.get(ri).filter(|r| r.active) else {
            return (x, y);
        };
        let pad = radius.min(F(TOWER_TILE / 2));
        let (bw, bh) = self.world_bounds();
        let mut best = None;
        for row in usize::from(room.y0)..usize::from(room.y0 + room.h) {
            for col in usize::from(room.x0)..usize::from(room.x0 + room.w) {
                if t.tile(col, row) != TileKind::Floor {
                    continue;
                }
                let left = F(col as i32 * TOWER_TILE);
                let bottom = F(row as i32 * TOWER_TILE);
                let cx = x
                    .clamp(left + pad, left + F(TOWER_TILE) - pad)
                    .min(bw - radius);
                let cy = y
                    .clamp(bottom + pad, bottom + F(TOWER_TILE) - pad)
                    .min(bh - radius);
                for (px, py) in [(cx, cy), (tile_center(col), tile_center(row))] {
                    if px > bw - radius || py > bh - radius || !t.fits(px, py, radius, mode) {
                        continue;
                    }
                    let d = dist(x, y, px, py);
                    if best.is_some_and(|(score, _, _)| d >= score) {
                        continue;
                    }
                    let occupied =
                        self.world_props.props.iter().any(|p| {
                            p.blocks_actor() && dist(p.x, p.y, px, py) < radius + p.radius
                        }) || (landing
                            && self.boss_arena.nodes.iter().any(|n| {
                                n.active
                                    && matches!(
                                        n.kind,
                                        super::BossNodeKind::StonePillar
                                            | super::BossNodeKind::SupportPillar
                                    )
                                    && dist(n.x, n.y, px, py) < radius + n.radius
                            }));
                    let hostile = landing
                        && self
                            .enemies
                            .iter()
                            .any(|e| e.alive && dist(e.x, e.y, px, py) < radius + e.radius + F(8));
                    let burning = landing
                        && mode == Mobility::Ground
                        && self.world_props.patches.iter().any(|p| {
                            p.active
                                && p.kind == super::SurfaceKind::BurningOil
                                && dist(p.x, p.y, px, py) <= p.radius
                        });
                    let across =
                        landing && !t.clear_motion((x, y), (px, py), radius, Mobility::Flight);
                    let score = d + F(10_000 * i32::from(across)
                        + 5_000 * i32::from(occupied)
                        + TOWER_TILE * i32::from(hostile || burning));
                    if best.is_none_or(|(s, _, _)| score < s) {
                        best = Some((score, px, py));
                    }
                }
            }
        }
        best.map(|(_, a, b)| (a, b))
            .unwrap_or_else(|| room.center_world())
    }

    pub(crate) fn clamp_player_to_tower(&mut self, old_x: Fixed, old_y: Fixed) {
        self.move_player_on_floor(old_x, old_y, false);
    }

    pub(super) fn move_player_on_floor(&mut self, old_x: Fixed, old_y: Fixed, voluntary: bool) {
        if !self.tower.has_floor() {
            return;
        }
        let r = self.player.radius;
        let (mut x, mut y) = (old_x, old_y);
        let (dx, dy) = (self.player.x - x, self.player.y - y);
        let mut mode = self.mobility();
        if !self.tower.fits(x, y, r, mode) {
            (self.player.x, self.player.y) = self.safe_floor_near(x, y, r, mode, true);
            return;
        }
        let mech = self.has_transformation(TransformTag::HardwareOps);
        let breach =
            self.dash.timer > Fixed::ZERO && (mech || self.active.root_mode_timer > Fixed::ZERO);
        let steps = steps_for(dx, dy);
        for i in 1..=steps {
            for vertical in [false, true] {
                let (old, side, delta) = if vertical { (y, x, dy) } else { (x, y, dx) };
                if delta == Fixed::ZERO {
                    continue;
                }
                let mut next = old + portion(delta, i, steps);
                if let Some((c, row, kind)) = self.tower.blocker(old, next, side, r, vertical, mode)
                {
                    if voluntary && kind == TileKind::Gap && self.flight_ready() {
                        self.traversal.remaining = FLIGHT_DURATION;
                        self.traversal.spent = true;
                        self.emit(super::SimEvent::FlightStarted);
                        mode = Mobility::Flight;
                    } else if ((breach || mech)
                        && matches!(kind, TileKind::WallCracked | TileKind::WallGlass))
                        || (breach && kind == TileKind::DoorVault)
                    {
                        let (tx, ty) = (tile_center(c), tile_center(row));
                        if self.damage_tower_wall(tx, ty, F(1), F(120), true) && mech {
                            self.emit(super::SimEvent::TransformPulse {
                                tag: TransformTag::HardwareOps,
                                x: tx,
                                y: ty,
                            });
                        }
                    }
                    if let Some((c, row, _)) =
                        self.tower.blocker(old, next, side, r, vertical, mode)
                    {
                        next = edge(old, next, if vertical { row } else { c }, r);
                    }
                }
                if vertical {
                    y = next;
                } else {
                    x = next;
                }
            }
        }
        (self.player.x, self.player.y) = (x, y);
    }

    pub(super) fn slide_enemy(
        &self,
        from: (Fixed, Fixed),
        to: (Fixed, Fixed),
        r: Fixed,
        mode: Mobility,
    ) -> (Fixed, Fixed) {
        if !self.tower.has_floor() {
            return to;
        }
        let (mut x, mut y) = from;
        let (dx, dy) = (to.0 - x, to.1 - y);
        let steps = steps_for(dx, dy);
        for i in 1..=steps {
            if dx != Fixed::ZERO {
                let nx = x + portion(dx, i, steps);
                x = if let Some((c, _, _)) = self.tower.blocker(x, nx, y, r, false, mode) {
                    edge(x, nx, c, r)
                } else {
                    nx
                };
            }
            if dy != Fixed::ZERO {
                let ny = y + portion(dy, i, steps);
                y = if let Some((_, row, _)) = self.tower.blocker(y, ny, x, r, true, mode) {
                    edge(y, ny, row, r)
                } else {
                    ny
                };
            }
        }
        (x, y)
    }
}

fn steps_for(dx: Fixed, dy: Fixed) -> i32 {
    1 + dx.abs().max(dy.abs()).to_int() / (TOWER_TILE / 5)
}
fn portion(delta: Fixed, i: i32, steps: i32) -> Fixed {
    if steps == 1 {
        return delta;
    }
    let d = i64::from(delta.to_bits());
    let n = i64::from(steps);
    Fixed::from_bits(((d * i64::from(i)) / n - (d * i64::from(i - 1)) / n) as i32)
}
