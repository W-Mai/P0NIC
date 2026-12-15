//! Reverse distance maps shared by all pursuers in one room. The thin and
//! airborne maps use tile centres. Large bosses also use tile boundaries,
//! allowing a 126-unit footprint to negotiate a two-tile (160-unit) lane.
use super::{Enemy, Mobility, RoomDef, TOWER_COLS, TOWER_TILE, TowerState};
use mirui::types::Fixed;

const MAX_CELLS: usize = 24 * 13;
const UNSEEN: u16 = u16::MAX;
const SOLID: u16 = UNSEEN - 1;
type Point = (Fixed, Fixed);

#[derive(Clone)]
pub(crate) struct Routes {
    room: RoomDef,
    tiles: [u8; MAX_CELLS],
    ground: Field<MAX_CELLS>,
    sky: Field<MAX_CELLS>,
    heavy: Field<{ 4 * MAX_CELLS }>,
}

impl Default for Routes {
    fn default() -> Self {
        Self {
            room: Default::default(),
            tiles: [0; MAX_CELLS],
            ground: Default::default(),
            sky: Default::default(),
            heavy: Default::default(),
        }
    }
}

#[derive(Clone)]
struct Field<const N: usize> {
    goal: Option<(i32, i32)>,
    cost: [u16; N],
}
impl<const N: usize> Default for Field<N> {
    fn default() -> Self {
        Self {
            goal: None,
            cost: [UNSEEN; N],
        }
    }
}

impl Routes {
    /// Compare only this room's bytes. A pane breaking, door opening or
    /// checkpoint load invalidates the map, without a simulation-side timer.
    pub(super) fn prepare(&mut self, t: &TowerState) {
        if !t.has_floor() {
            self.room.active = false;
            return;
        }
        let index = usize::from(t.active_combat_room.unwrap_or(t.current_room));
        let Some(&rm) = t.rooms.get(index) else {
            self.room.active = false;
            return;
        };
        let w = usize::from(rm.w);
        if !rm.active || w * usize::from(rm.h) > MAX_CELLS || w < 2 || rm.h < 2 {
            self.room.active = false;
            return;
        }
        let mut dirty = rm != self.room;
        for row in 0..usize::from(rm.h) {
            let pos = (usize::from(rm.y0) + row) * TOWER_COLS + usize::from(rm.x0);
            let cells = &t.tiles[pos..pos + w];
            let cache = &mut self.tiles[row * w..row * w + w];
            if cache != cells {
                cache.copy_from_slice(cells);
                dirty = true;
            }
        }
        if dirty {
            self.room = rm;
            self.ground.goal = None;
            self.sky.goal = None;
            self.heavy.goal = None;
        }
    }

    /// A clear chase remains continuous. Only obstructed actors query a map.
    pub(super) fn detour(&mut self, t: &TowerState, e: &Enemy, to: Point) -> Option<Point> {
        if !self.room.active {
            return None;
        }
        let mode = e.mobility();
        if t.clear_motion((e.x, e.y), to, e.radius, mode) {
            return None;
        }
        let grid = Grid::new(self.room, e.radius > Fixed::from_int(TOWER_TILE / 2));
        let target = if grid.pitch < TOWER_TILE {
            self.heavy.waypoint(grid, t, e, to)
        } else if mode == Mobility::Flight {
            self.sky.waypoint(grid, t, e, to)
        } else {
            self.ground.waypoint(grid, t, e, to)
        };
        target.or(Some((e.x, e.y)))
    }
}

#[derive(Clone, Copy)]
struct Grid {
    x: i32,
    y: i32,
    pitch: i32,
    w: usize,
    h: usize,
}

impl Grid {
    fn new(room: RoomDef, heavy: bool) -> Self {
        let k = if heavy { 2 } else { 1 };
        Self {
            x: i32::from(room.x0) * TOWER_TILE + TOWER_TILE / 2,
            y: i32::from(room.y0) * TOWER_TILE + TOWER_TILE / 2,
            pitch: TOWER_TILE / k as i32,
            w: (usize::from(room.w) - 1) * k + 1,
            h: (usize::from(room.h) - 1) * k + 1,
        }
    }
    fn point(self, i: usize) -> Point {
        (
            Fixed::from_int(self.x + (i % self.w) as i32 * self.pitch),
            Fixed::from_int(self.y + (i / self.w) as i32 * self.pitch),
        )
    }
    fn coords(self, p: Point) -> (i32, i32) {
        (
            (p.0.to_int() - self.x + self.pitch / 2).div_euclid(self.pitch),
            (p.1.to_int() - self.y + self.pitch / 2).div_euclid(self.pitch),
        )
    }
    fn index(self, x: i32, y: i32) -> Option<usize> {
        if x < 0 || y < 0 || x as usize >= self.w || y as usize >= self.h {
            return None;
        }
        Some(y as usize * self.w + x as usize)
    }
}

impl<const N: usize> Field<N> {
    fn build(&mut self, g: Grid, t: &TowerState, to: Point, mode: Mobility) {
        let goal = g.coords(to);
        if self.goal == Some(goal) {
            return;
        }
        self.goal = Some(goal);
        let mut queue = [0u16; N];
        let (mut head, mut tail) = (0, 0);
        let mut best = i32::MAX;
        // Actors sharing a grid have the same footprint at grid samples:
        // 1..40 only touches its own tile. 41..79 spans its neighbours.
        let radius = Fixed::from_int(if g.pitch < TOWER_TILE { 64 } else { 24 });
        for (i, cost) in self.cost[..g.w * g.h].iter_mut().enumerate() {
            let (x, y) = g.point(i);
            *cost = UNSEEN;
            if !t.fits(x, y, radius, mode) {
                *cost = SOLID;
                continue;
            }
            // Quantised targets keep rebuilds deterministic after a load.
            // If the player is flying over a hole, seed both nearest banks.
            let dx = (i % g.w) as i32 - goal.0;
            let dy = (i / g.w) as i32 - goal.1;
            let d = dx * dx + dy * dy;
            if d < best {
                tail = 0;
                best = d;
            }
            if d == best {
                queue[tail] = i as u16;
                tail += 1;
            }
        }
        for &id in &queue[..tail] {
            self.cost[usize::from(id)] = 0;
        }
        while head < tail {
            let i = usize::from(queue[head]);
            head += 1;
            let (x, y) = ((i % g.w) as i32, (i / g.w) as i32);
            for (u, v) in [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)] {
                if let Some(n) = g.index(u, v)
                    && self.cost[n] == UNSEEN
                {
                    self.cost[n] = self.cost[i] + 1;
                    queue[tail] = n as u16;
                    tail += 1;
                }
            }
        }
    }

    fn waypoint(&mut self, g: Grid, t: &TowerState, e: &Enemy, to: Point) -> Option<Point> {
        let from = (e.x, e.y);
        let mode = e.mobility();
        self.build(g, t, to, mode);
        let (x, y) = g.coords(from);
        let mut best = None;
        // Stable tie-breaking sends alternate members of a pack around
        // opposite ends of a symmetrical obstacle. No gameplay RNG consumed.
        let sign = if e.uid.is_multiple_of(2) { 1 } else { -1 };
        for dy in [-sign, 0, sign] {
            for dx in [-sign, 0, sign] {
                let Some(i) = g.index(x + dx, y + dy) else {
                    continue;
                };
                let cost = self.cost[i];
                if cost >= SOLID {
                    continue;
                }
                let (px, py) = g.point(i);
                let key = (cost, (px - e.x).abs() + (py - e.y).abs());
                if best.is_some_and(|(k, _)| key >= k) {
                    continue;
                }
                if t.clear_motion(from, (px, py), e.radius, mode) {
                    best = Some((key, (px, py)));
                }
            }
        }
        best.map(|(_, p)| p)
    }
}

impl TowerState {
    /// Segment vs expanded tile. Bounding boxes reject the two axis tests;
    /// a cross product is the remaining separating axis for a swept square.
    pub(super) fn clear_motion(
        &self,
        from: Point,
        to: Point,
        radius: Fixed,
        mode: Mobility,
    ) -> bool {
        let (x, y) = from;
        let (tx, ty) = to;
        let (x0, y0) = Self::world_to_tile(x.min(tx) - radius, y.min(ty) - radius);
        let eps = Fixed::from_bits(1);
        let (x1, y1) = Self::world_to_tile(x.max(tx) + radius - eps, y.max(ty) + radius - eps);
        let (dx, dy) = (i64::from((tx - x).to_bits()), i64::from((ty - y).to_bits()));
        let limit =
            i64::from((Fixed::from_int(TOWER_TILE / 2) + radius).to_bits()) * (dx.abs() + dy.abs());
        for row in y0..=y1 {
            for col in x0..=x1 {
                if !self.tile(col, row).admits(mode) {
                    let cx = i64::from((super::terrain::tile_center(col) - x).to_bits());
                    let cy = i64::from((super::terrain::tile_center(row) - y).to_bits());
                    if limit == 0 || (dx * cy - dy * cx).abs() < limit {
                        return false;
                    }
                }
            }
        }
        true
    }
}
