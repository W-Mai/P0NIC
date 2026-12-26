//! One sealed, optional branch, with a choice of price and a choice of loot.
use super::OfferKind;
use super::{
    Phase, RoomKind, Sim, SimEvent, TOWER_COLS, TOWER_ROWS, TOWER_TILE, TowerState, rng::Rng,
};
use crate::data::{ActiveArtifactId, EnemyId, ItemPool, MiddlewareId};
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

    /// The front shutter has two separately destructible panels. The
    /// matching row on the far side is never an aim or drawing target.
    pub(crate) fn vault_panels(&self) -> impl Iterator<Item = Tile> + '_ {
        self.vault_entrance()
            .into_iter()
            .flat_map(|(_, (c, r), _)| {
                let across = usize::from(self.horizontal_gate(c, r));
                [(c, r), (c + across, r + 1 - across)]
            })
            .filter(|&(c, r)| self.tile(c, r) == super::TileKind::DoorVault)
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
    /// Keep the two ordinary draws (and their streams) stable. A private
    /// roll varies the pairing and which side it lands on, independently of
    /// the room layout, combat draws and the method used to get in.
    pub(super) fn vault_pair(&mut self) -> [OfferKind; 2] {
        let t = &self.tower;
        let tier = (t.floor + 1).clamp(2, 4);
        let mut rng = Rng::new(
            self.config.seed
                ^ 0x4341_4348_4500_0000
                ^ (u64::from(t.lap) << 32)
                ^ u64::from(t.floor),
        );
        let mw = MiddlewareId::ALL[self.rng.below(MiddlewareId::COUNT as u32) as usize];
        let item = self.meta_pick_item_pool(ItemPool::RuleBreaker);
        let mut pair = [OfferKind::Middleware(mw, tier), OfferKind::Item(item, tier)];
        // An occasional alternate offer, never a second reward. One of
        // the two stays usable even when the execution ring is full.
        if rng.next_fixed() < Fixed::from_ratio(1, 4) {
            let equipped = self.active.artifact;
            let mut choices = ActiveArtifactId::ALL
                .into_iter()
                .filter(|&id| Some(id) != equipped);
            let pick = rng.below(choices.clone().count() as u32);
            if let Some(id) = choices.nth(pick as usize) {
                pair[1] = OfferKind::ActiveArtifact(id);
            }
        }
        if rng.below(2) != 0 {
            pair.swap(0, 1);
        }
        pair
    }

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
        if !self.vault_accessible() {
            return false;
        }
        let (px, py) = (self.player.x, self.player.y);
        let (pc, pr) = TowerState::world_to_tile(px, py);
        for r in pr.saturating_sub(2)..=(pr + 2).min(TOWER_ROWS - 1) {
            for c in pc.saturating_sub(2)..=(pc + 2).min(TOWER_COLS - 1) {
                if self.tower.tile(c, r) == super::TileKind::DoorVault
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

    pub(super) fn start_vault_lockdown(&mut self) {
        let ri = self.tower.current_room;
        let room = self.tower.rooms[usize::from(ri)];
        self.tower.vault_lockdown_timer = Fixed::from_int(12);
        self.tower.active_combat_room = Some(ri);
        self.tower.set_room_doors_locked(usize::from(ri), true);
        let (cx, cy) = room.center_world();
        let count = 5
            + usize::from(self.tower.floor >= 2)
            + usize::from(self.tower.floor >= 4 || self.tower.lap > 0);
        const SQUAD: [EnemyId; 7] = [
            EnemyId::Shooter,
            EnemyId::Charger,
            EnemyId::Runner,
            EnemyId::HeavyChaser,
            EnemyId::Shooter,
            EnemyId::CrossClock,
            EnemyId::Wraith,
        ];
        const OFFSETS: [(i32, i32); 7] = [
            (-170, -170),
            (170, -170),
            (-170, 170),
            (170, 170),
            (0, -170),
            (0, 170),
            (170, 0),
        ];
        for (i, kind) in SQUAD.into_iter().take(count).enumerate() {
            let (ox, oy) = OFFSETS[i];
            let seed = (cx + Fixed::from_int(ox), cy + Fixed::from_int(oy));
            let elite = i == 0
                || (i == 2 && (self.tower.floor >= 2 || self.tower.lap > 0))
                || (i == 4 && (self.tower.floor >= 4 || self.tower.lap > 0));
            if let Some((x, y)) = self.deployment_spot(room, kind, seed) {
                self.spawn_enemy(kind, x, y, elite);
            }
        }
    }

    fn spawn_vault_reinforcements(&mut self, ri: usize) {
        let room = self.tower.rooms[ri];
        let (cx, cy) = room.center_world();
        let count = 3 + usize::from(self.tower.floor >= 3 || self.tower.lap > 0);
        const REINFORCE: [EnemyId; 4] = [
            EnemyId::HeavyChaser,
            EnemyId::Wraith,
            EnemyId::Charger,
            EnemyId::Shooter,
        ];
        const OFFSETS: [(i32, i32); 4] = [(-170, -170), (170, -170), (-170, 170), (170, 170)];
        for (i, kind) in REINFORCE.into_iter().take(count).enumerate() {
            let (ox, oy) = OFFSETS[i];
            let seed = (cx + Fixed::from_int(ox), cy + Fixed::from_int(oy));
            let (x, y) = self
                .deployment_spot(room, kind, seed)
                .unwrap_or_else(|| self.spawn_position(seed.0, seed.1, kind.def().radius));
            self.spawn_enemy(kind, x, y, true);
        }
        self.emit(SimEvent::VaultBreached { x: cx, y: cy });
    }

    /// True combat lockdown for Vault Path C: stays engaged whenever the active
    /// combat room is an already-cleared host while `!vault_unlocked` (even after
    /// the 12s timer hits 0 and drops elite reinforcements), preventing both
    /// softlocks and duplicate room-clear payouts. Preserves legacy timer-without-room fallback.
    pub(super) fn tick_vault_lockdown(&mut self, dt: Fixed) -> bool {
        let host = self
            .tower
            .active_combat_room
            .map(usize::from)
            .filter(|&i| self.tower.rooms[i].cleared && !self.tower.vault_unlocked);
        let Some(ri) = host else {
            if self.tower.vault_lockdown_timer > Fixed::ZERO {
                self.tower.vault_lockdown_timer =
                    (self.tower.vault_lockdown_timer - dt).max(Fixed::ZERO);
            }
            return false;
        };

        // Anti-softlock invariant: keep every lockdown guard inside the host room's interior.
        let room = self.tower.rooms[ri];
        let min_x = Fixed::from_int((i32::from(room.x0) + 1) * TOWER_TILE + 16);
        let max_x = Fixed::from_int((i32::from(room.x0 + room.w) - 1) * TOWER_TILE - 16);
        let min_y = Fixed::from_int((i32::from(room.y0) + 1) * TOWER_TILE + 16);
        let max_y = Fixed::from_int((i32::from(room.y0 + room.h) - 1) * TOWER_TILE - 16);
        for i in 0..self.enemies.len() {
            let e = &self.enemies[i];
            if !e.alive {
                continue;
            }
            let out_of_room = e.x < min_x || e.x > max_x || e.y < min_y || e.y > max_y;
            if out_of_room || !self.tower.fits(e.x, e.y, e.radius, e.mobility()) {
                let (sx, sy) = self.spawn_position(e.x, e.y, e.radius);
                self.enemies[i].x = sx;
                self.enemies[i].y = sy;
            }
        }

        if self.enemies.is_empty() {
            self.tower.vault_lockdown_timer = Fixed::ZERO;
            self.tower.active_combat_room = None;
            self.tower.set_room_doors_locked(ri, false);
            self.unlock_vault_doors();
            return true;
        }

        if self.tower.vault_lockdown_timer > Fixed::ZERO {
            self.tower.vault_lockdown_timer =
                (self.tower.vault_lockdown_timer - dt).max(Fixed::ZERO);
            if self.tower.vault_lockdown_timer <= Fixed::ZERO {
                self.spawn_vault_reinforcements(ri);
            }
        }
        true
    }
}
