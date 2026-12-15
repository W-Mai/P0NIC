//! The player reveals rooms by crossing their thresholds. The camera, rays,
//! map, flight and destruction never write exploration flags.
use super::{MAX_ROOMS, Sim};
use super::{RoomDef, RoomKind, TOWER_COLS, TOWER_ROWS, TOWER_TILE, TileKind, TowerState};
use crate::data::ItemId;
use mirui::types::Fixed;

#[derive(Clone, Copy, Default)]
pub struct DoorSignals {
    pub vault: Option<u8>,
    pub lift: Option<u8>,
    pub danger: u16,
}

impl Sim {
    pub fn thermal_scope(&self) -> bool {
        self.items.iter().any(|i| i.def == ItemId::ThermalScope)
    }

    /// Compute one next hop, not a map of the unseen branch. None of these
    /// instruments explores a room or highlights objects behind the wall.
    pub fn door_signals(&self) -> DoorSignals {
        let mut signals = DoorSignals::default();
        let t = &self.tower;
        if !t.active {
            return signals;
        }
        let thermal = self.thermal_scope();
        let vault =
            !t.rooms[1].discovered && self.items.iter().any(|i| i.def == ItemId::VaultScanner);
        let lift = self.items.iter().any(|i| i.def == ItemId::FloorPlan);
        if !thermal && !vault && !lift {
            return signals;
        }
        let mut connections = [0u16; MAX_ROOMS];
        for &room in &t.rooms[..usize::from(t.room_count)] {
            if thermal
                && !room.cleared
                && (matches!(room.kind, RoomKind::BossHall | RoomKind::EliteTrial)
                    || (t.floor == 4 && room.kind == RoomKind::CombatMeeting))
            {
                signals.danger |= 1 << room.id;
            }
            if !vault && !lift {
                continue;
            }
            let mut link = |x, y| {
                if let Some(next) = t.door_neighbor(room, x, y) {
                    connections[usize::from(room.id)] |= 1 << next;
                }
            };
            let x = usize::from(room.x0);
            let y = usize::from(room.y0);
            let right = x + usize::from(room.w) - 1;
            let bottom = y + usize::from(room.h) - 1;
            for c in x + 1..right {
                link(c, y);
                link(c, bottom);
            }
            for r in y + 1..bottom {
                link(x, r);
                link(right, r);
            }
        }
        let first_step = |to: u8| {
            let here = usize::from(t.current_room);
            if t.current_room == to {
                return None;
            }
            let mut frontier = 1u16 << to;
            let mut visited = frontier;
            while frontier != 0 {
                let next = connections[here] & frontier;
                if next != 0 {
                    return Some(next.trailing_zeros() as u8);
                }
                let mut more = 0;
                while frontier != 0 {
                    let i = frontier.trailing_zeros() as usize;
                    frontier &= frontier - 1;
                    more |= connections[i];
                }
                frontier = more & !visited;
                visited |= frontier;
            }
            None
        };
        if vault {
            signals.vault = first_step(1);
        }
        if lift {
            signals.lift = first_step(6);
        }
        signals
    }
}

/// Kept in the run, independent of rendering cadence or which camera is active.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Survey {
    pub from: [u8; 2],
    pub remaining: Fixed,
    pub secret_hint: bool,
}

pub const REVEAL_TIME: Fixed = Fixed::from_ratio(1, 4);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Exposure {
    Hidden,
    Threshold,
    Memory,
    Opening(u8),
    Lit,
}

impl Exposure {
    pub fn light(self) -> u8 {
        match self {
            Self::Hidden => 0,
            Self::Memory => 66,
            Self::Threshold => 120,
            Self::Opening(v) => v,
            Self::Lit => 255,
        }
    }
}

impl RoomDef {
    /// Both rooms own one row of the double doorway. Merely stepping into
    /// either row must not light the room or close a door on the hero.
    pub fn inside(self, x: Fixed, y: Fixed, margin: i32) -> bool {
        let (cx, cy) = self.center_world();
        let inset = TOWER_TILE + margin;
        (x - cx).abs() <= Fixed::from_int(i32::from(self.w) * TOWER_TILE / 2 - inset)
            && (y - cy).abs() <= Fixed::from_int(i32::from(self.h) * TOWER_TILE / 2 - inset)
    }

    pub fn rim(self, c: usize, r: usize) -> bool {
        self.contains_tile(c, r)
            && (c == usize::from(self.x0)
                || r == usize::from(self.y0)
                || c + 1 == usize::from(self.x0 + self.w)
                || r + 1 == usize::from(self.y0 + self.h))
    }
}

impl TowerState {
    /// A two-by-two gate has solid neighbours on both axes. The host
    /// perimeter determines its orientation even when its far side is dark.
    pub fn horizontal_gate(&self, c: usize, r: usize) -> bool {
        self.rooms
            .iter()
            .find(|rm| rm.rim(c, r))
            .is_some_and(|rm| r == usize::from(rm.y0) || r + 1 == usize::from(rm.y0 + rm.h))
    }

    pub fn door_neighbor(&self, room: RoomDef, c: usize, r: usize) -> Option<u8> {
        if !room.rim(c, r)
            || !matches!(
                self.tile(c, r),
                TileKind::DoorOpen | TileKind::DoorLaser | TileKind::DoorVault | TileKind::Floor
            )
        {
            return None;
        }
        let x = c + usize::from(c + 1 == usize::from(room.x0 + room.w));
        let y = r + usize::from(r + 1 == usize::from(room.y0 + room.h));
        let x = x.checked_sub(usize::from(c == usize::from(room.x0)))?;
        let y = y.checked_sub(usize::from(r == usize::from(room.y0)))?;
        self.rooms
            .iter()
            .find(|rm| rm.contains_tile(x, y))
            .map(|rm| rm.id)
    }

    pub(super) fn visit(&mut self, x: Fixed, y: Fixed, dt: Fixed) -> Option<usize> {
        self.survey.remaining = (self.survey.remaining - dt).max(Fixed::ZERO);
        let ri = self.room_at(x, y)?;
        let room = self.rooms[ri];
        if !room.inside(x, y, 16) {
            return None;
        }
        if self.current_room != room.id {
            self.current_room = room.id;
            let (c, r) = Self::world_to_tile(x, y);
            let entrance = c <= usize::from(room.x0) + 1
                || r <= usize::from(room.y0) + 1
                || c + 2 >= usize::from(room.x0 + room.w)
                || r + 2 >= usize::from(room.y0 + room.h);
            self.survey.from = [c as u8, r as u8];
            self.survey.remaining = if entrance && !room.discovered {
                REVEAL_TIME
            } else {
                Fixed::ZERO
            };
        }
        self.rooms[ri].discovered = true;
        if room.cleared {
            self.rooms[ri].entered = true;
        }
        // A fresh fight starts only after the far side has lit up. Recheck
        // the player's position each tick, since backing out is allowed.
        self.survey.remaining.is_zero().then_some(ri)
    }

    /// The survey pulse expands from the actual ingress. Use a cheap octagonal
    /// distance and a two-cell soft front. The renderer dithers the final step.
    pub fn room_exposure(&self, room: RoomDef, c: usize, r: usize) -> Exposure {
        if !self.active {
            return Exposure::Lit;
        }
        if room.id != self.current_room {
            if room.discovered {
                return Exposure::Memory;
            }
            let live = self.rooms[usize::from(self.current_room)];
            if room.rim(c, r)
                && matches!(self.tile(c, r), TileKind::DoorOpen | TileKind::Floor)
                && c + 1 >= usize::from(live.x0)
                && c <= usize::from(live.x0 + live.w)
                && r + 1 >= usize::from(live.y0)
                && r <= usize::from(live.y0 + live.h)
            {
                return Exposure::Threshold;
            }
            return Exposure::Hidden;
        }
        if self.survey.remaining <= Fixed::ZERO {
            return Exposure::Lit;
        }
        let [x, y] = self.survey.from;
        let span = |dx: usize, dy: usize| (dx.max(dy) * 2 + dx.min(dy)) as i32;
        let d = span(c.abs_diff(x.into()), r.abs_diff(y.into()));
        let reach = span(
            x.abs_diff(room.x0)
                .max(x.abs_diff(room.x0 + room.w - 1))
                .into(),
            y.abs_diff(room.y0)
                .max(y.abs_diff(room.y0 + room.h - 1))
                .into(),
        );
        let t = (REVEAL_TIME - self.survey.remaining).to_bits();
        let edge = 2 * 64 + ((reach + 2) * 64 * t) / REVEAL_TIME.to_bits();
        match (edge - d * 64).clamp(0, 255) {
            0 => Exposure::Hidden,
            255 => Exposure::Lit,
            light => Exposure::Opening(light as u8),
        }
    }

    pub fn exposure(&self, c: usize, r: usize) -> Exposure {
        if !self.active || self.room_count == 0 {
            return Exposure::Lit;
        }
        let current = self.rooms[usize::from(self.current_room)];
        if current.contains_tile(c, r) {
            return self.room_exposure(current, c, r);
        }
        let Some(&room) = self.rooms[..usize::from(self.room_count)]
            .iter()
            .find(|room| room.contains_tile(c, r))
        else {
            return Exposure::Hidden;
        };
        self.room_exposure(room, c, r)
    }

    /// Dynamic objects disappear from architectural memory. The far half of
    /// the door stays legible while the hero is crossing the threshold.
    pub fn live_at(&self, x: Fixed, y: Fixed) -> bool {
        if !self.active {
            return true;
        }
        let (c, r) = Self::world_to_tile(x, y);
        matches!(
            self.exposure(c, r),
            Exposure::Lit | Exposure::Opening(128..) | Exposure::Threshold
        )
    }

    pub(super) fn valid_survey(&self) -> bool {
        (Fixed::ZERO..=REVEAL_TIME).contains(&self.survey.remaining)
            && usize::from(self.survey.from[0]) < TOWER_COLS
            && usize::from(self.survey.from[1]) < TOWER_ROWS
    }

    /// Old saves pre-discovered the vault, and marked the secret as explored
    /// even when a macro had merely located it. Preserve the actual floor,
    /// loot, open passages and progress, including an already broken window.
    pub(super) fn migrate_survey(&mut self) {
        if !self.active {
            return;
        }
        let secret = self.rooms[4];
        self.survey.secret_hint = secret.discovered;
        for r in &mut self.rooms {
            if !r.active {
                continue;
            }
            if matches!(r.kind, RoomKind::Vault | RoomKind::Secret) && r.id != self.current_room {
                r.discovered = match r.kind {
                    RoomKind::Vault => self.vault_unlocked && r.discovered,
                    _ => self.secret_breached && r.discovered,
                };
            }
        }
        let v = self.rooms[1];
        if v.active && !self.vault_unlocked {
            // Old atrium windows could be smashed without paying. Preserve
            // any passage that was already made, including its pickup rights.
            if (v.y0..v.y0 + v.h).any(|r| {
                (v.x0..v.x0 + v.w).any(|c| {
                    v.rim(c.into(), r.into()) && self.tile(c.into(), r.into()) == TileKind::Floor
                })
            }) {
                self.vault_unlocked = true;
                for r in 0..TOWER_ROWS {
                    for c in 0..TOWER_COLS {
                        if self.tile(c, r) == TileKind::DoorVault {
                            self.set_tile(c, r, TileKind::DoorOpen);
                        }
                    }
                }
                return;
            }
            for y in
                usize::from(v.y0).saturating_sub(1)..=usize::from(v.y0 + v.h).min(TOWER_ROWS - 1)
            {
                for x in usize::from(v.x0)..usize::from(v.x0 + v.w) {
                    if self.tile(x, y) == TileKind::WallGlass {
                        self.set_tile(x, y, TileKind::ArmoredGlass);
                    }
                }
            }
        }
    }
}
