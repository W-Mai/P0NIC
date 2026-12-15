//! One sealed, optional branch, with a choice of price and a choice of loot.
use super::{Phase, RoomKind, Sim, TOWER_COLS, TOWER_ROWS, TowerState, rng::Rng};
use crate::data::EnemyId;
use mirui::types::Fixed;

type Tile = (usize, usize);

impl TowerState {
    /// Host id, outside gate tile and walkable approach. Read the actual
    /// tiles so saved layouts and either orientation work the same way.
    pub fn vault_entrance(&self) -> Option<(u8, Tile, Tile)> {
        let v = self.rooms[1];
        if !self.active || !v.active || self.vault_unlocked {
            return None;
        }
        for y in v.y0..v.y0 + v.h {
            for x in v.x0..v.x0 + v.w {
                let (c, r) = (usize::from(x), usize::from(y));
                if self.tile(c, r) != super::TileKind::DoorVault {
                    continue;
                }
                let dc = isize::from(x == v.x0 + v.w - 1) - isize::from(x == v.x0);
                let dr = isize::from(y == v.y0 + v.h - 1) - isize::from(y == v.y0);
                let gate = (c.checked_add_signed(dc)?, r.checked_add_signed(dr)?);
                let approach = (
                    gate.0.checked_add_signed(dc)?,
                    gate.1.checked_add_signed(dr)?,
                );
                let host = self
                    .rooms
                    .iter()
                    .find(|r| r.contains_tile(gate.0, gate.1))?;
                return Some((host.id, gate, approach));
            }
        }
        None
    }

    fn door_neighbor_glass(&self, c: usize, r: usize) -> bool {
        let vault = self.rooms[1];
        let room = self.rooms[usize::from(self.current_room)];
        room.rim(c, r)
            && [
                (c.saturating_sub(1), r),
                (c + 1, r),
                (c, r.saturating_sub(1)),
                (c, r + 1),
            ]
            .into_iter()
            .any(|(x, y)| vault.rim(x, y) && self.tile(x, y) == super::TileKind::ArmoredGlass)
    }

    /// Reservoir sampling over legal exposed faces. Work in signed tile
    /// coordinates until the bounds check and spend no combat or loot RNG.
    pub(super) fn vault_site(&self, seed: u64) -> (usize, u8, u8) {
        let mut rng = Rng::new(
            seed ^ 0x5641_554c_5400 ^ (u64::from(self.floor) << 32) ^ (u64::from(self.lap) << 48),
        );
        let mut site = None;
        let mut candidates = 0;
        let rooms = &self.rooms[..usize::from(self.room_count)];
        for host in rooms {
            if !host.active || host.cleared || host.kind == RoomKind::BossHall {
                continue;
            }
            let (left, top) = (i32::from(host.x0), i32::from(host.y0));
            let (right, bottom) = (left + i32::from(host.w), top + i32::from(host.h));
            let mut consider = |x: i32, y: i32| {
                if x <= 0 || x + 10 >= TOWER_COLS as i32 || y <= 0 || y + 6 >= TOWER_ROWS as i32 {
                    return;
                }
                let (x, y) = (x as u8, y as u8);
                if rooms.iter().any(|r| {
                    r.active && x < r.x0 + r.w && x + 10 > r.x0 && y < r.y0 + r.h && y + 6 > r.y0
                }) {
                    return;
                }
                candidates += 1;
                if rng.below(candidates) == 0 {
                    site = Some((usize::from(host.id), x, y));
                }
            };
            // Leave both corners, two windows and the two-wide entrance.
            // On long walls try a centred door and both off-centre bays.
            for x in [left, (left + right - 10) / 2, right - 10] {
                consider(x, top - 6);
                consider(x, bottom);
            }
            for y in [top, (top + bottom - 6) / 2, bottom - 6] {
                consider(left - 10, y);
                consider(right, y);
            }
        }
        // Exhaustively checked for every blueprint, mirror and wing count.
        site.expect("blueprint needs an exposed combat room for the vault")
    }
}

impl Sim {
    pub fn vault_pay_cost(&self) -> i32 {
        85 + 25 * i32::from(self.tower.floor)
            + 45 * i32::from(self.tower.lap)
            + 5 * i32::from(self.config.danger)
    }

    fn vault_base_debt(&self) -> u8 {
        (36 + 4 * u16::from(self.tower.floor) + 6 * u16::from(self.tower.lap)).min(70) as u8
    }

    pub fn vault_credit(&self) -> (u8, bool) {
        let (cost, limit, _) = self.debt_terms(self.vault_base_debt(), true);
        (cost, cost <= limit)
    }

    fn vault_accessible(&self) -> bool {
        let t = &self.tower;
        self.phase == Phase::Arena
            && t.active
            && !t.vault_unlocked
            && t.vault_lockdown_timer <= Fixed::ZERO
            && t.active_combat_room.is_none()
            && t.rooms[usize::from(t.current_room)].cleared
    }

    /// Only interact from inside the cleared host. Never let splash damage
    /// on the far half of the door start a fight across a wall or a corridor.
    pub(super) fn can_breach_vault(&self, c: usize, r: usize) -> bool {
        if !self.vault_accessible() {
            return false;
        }
        let room = self.tower.rooms[usize::from(self.tower.current_room)];
        if room.kind == RoomKind::Vault || !room.contains_tile(c, r) {
            return false;
        }
        room.inside(
            self.player.x,
            self.player.y,
            self.player.radius.ceil().to_int(),
        )
    }

    pub fn near_vault_door(&self) -> bool {
        self.at_vault_front(true)
    }

    pub fn near_vault_display(&self) -> bool {
        self.at_vault_front(false)
    }

    fn at_vault_front(&self, gate_only: bool) -> bool {
        if !self.vault_accessible() {
            return false;
        }
        let (px, py) = (self.player.x, self.player.y);
        let (pc, pr) = TowerState::world_to_tile(px, py);
        for r in pr.saturating_sub(2)..=(pr + 2).min(TOWER_ROWS - 1) {
            for c in pc.saturating_sub(2)..=(pc + 2).min(TOWER_COLS - 1) {
                let tile = self.tower.tile(c, r);
                let window = !gate_only
                    && tile == super::TileKind::ArmoredGlass
                    && self.tower.door_neighbor_glass(c, r);
                if (tile == super::TileKind::DoorVault || window)
                    && self.can_breach_vault(c, r)
                    && super::dist(
                        px,
                        py,
                        super::terrain::tile_center(c),
                        super::terrain::tile_center(r),
                    ) <= Fixed::from_int(125)
                {
                    return true;
                }
            }
        }
        false
    }

    pub fn open_vault_pay(&mut self) -> bool {
        let cost = self.vault_pay_cost();
        if !self.near_vault_door() || self.player.materials < cost {
            return false;
        }
        self.spend_materials(cost);
        self.unlock_vault_doors();
        true
    }

    pub fn open_vault_debt(&mut self) -> bool {
        if !self.near_vault_door() || !self.vault_credit().1 {
            return false;
        }
        self.add_tech_debt(self.vault_base_debt(), true);
        self.debt.borrowed_count = self.debt.borrowed_count.saturating_add(1);
        self.unlock_vault_doors();
        true
    }

    /// Explicit action for touch, controller and auto-aim. Do not let an
    /// automatic shot aimed at a coffee machine silently choose this price.
    pub fn force_vault(&mut self) -> bool {
        if !self.near_vault_door() {
            return false;
        }
        let Some((_, (c, r), _)) = self.tower.vault_entrance() else {
            return false;
        };
        self.start_vault_lockdown();
        self.emit(super::SimEvent::VaultBreached {
            x: super::terrain::tile_center(c),
            y: super::terrain::tile_center(r),
        });
        true
    }

    pub(super) fn start_vault_lockdown(&mut self) {
        let ri = self.tower.current_room;
        let room = self.tower.rooms[usize::from(ri)];
        self.tower.vault_lockdown_timer = Fixed::from_int(10);
        self.tower.active_combat_room = Some(ri);
        self.tower.set_room_doors_locked(usize::from(ri), true);
        let (cx, cy) = room.center_world();
        let offset = Fixed::from_int(170);
        for (i, kind) in [
            EnemyId::Shooter,
            EnemyId::Charger,
            EnemyId::Runner,
            EnemyId::Shooter,
            EnemyId::HeavyChaser,
            EnemyId::CrossClock,
        ]
        .into_iter()
        .take(
            4 + usize::from(self.tower.floor >= 3)
                + usize::from(self.tower.floor >= 5 || self.tower.lap > 0),
        )
        .enumerate()
        {
            let seed = (
                if i % 2 == 0 { cx - offset } else { cx + offset },
                if i % 4 < 2 { cy - offset } else { cy + offset },
            );
            if let Some((x, y)) = self.deployment_spot(room, kind, seed) {
                self.spawn_enemy(kind, x, y, i == 0 || (i == 2 && self.tower.floor >= 4));
            }
        }
    }

    /// The already-cleared host never pays out a second clear bonus.
    /// Old saves can also contain a timer with no host and an open gate.
    pub(super) fn tick_vault_lockdown(&mut self, dt: Fixed) -> bool {
        if self.tower.vault_lockdown_timer <= Fixed::ZERO {
            return false;
        }
        self.tower.vault_lockdown_timer = (self.tower.vault_lockdown_timer - dt).max(Fixed::ZERO);
        let Some(ri) = self
            .tower
            .active_combat_room
            .map(usize::from)
            .filter(|&i| self.tower.rooms[i].cleared)
        else {
            return false;
        };
        if self.enemies.is_empty() || self.tower.vault_lockdown_timer <= Fixed::ZERO {
            self.tower.vault_lockdown_timer = Fixed::ZERO;
            self.tower.active_combat_room = None;
            self.tower.set_room_doors_locked(ri, false);
            self.unlock_vault_doors();
        }
        true
    }
}
