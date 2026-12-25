//! Floor decisions run on the sim clock. The action on a door, the HUD
//! cue and the marker over a prop all refer to the same live encounter.
use super::{
    AimMode, BossRole, ElementStimulus, OfferKind, Phase, Prop, PropKind, RoomDef, RoomKind, Sim,
    SimEvent, SurfaceKind, TOWER_TILE, TileKind, TowerState, dist,
};
use crate::data::MiddlewareId;
use mirui::types::Fixed;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RoomBeat {
    #[default]
    Idle,
    Speech,
    Interrupted,
    Called,
    Circuit,
    Shorted,
    Spent,
    Powered,
    Overload,
    Salvage,
    Trial,
    Break,
    Left,
    Paid,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RoomTask {
    pub room: u8,
    pub beat: RoomBeat,
    pub clock: Fixed,
    pub speaker: u32,
    pub passes: u8,
    pub first_uid: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoomCue {
    Door(RoomKind),
    Active(RoomBeat),
    Ledger,
}

const F: fn(i32) -> Fixed = Fixed::from_int;
pub const LANE: Fixed = Fixed::from_int(68);
const HANDOFF: Fixed = Fixed::from_int(2);

impl Sim {
    pub(super) fn start_room_task(&mut self, ri: usize, first_uid: u32) {
        use RoomBeat::*;
        let room = self.tower.rooms[ri];
        self.room_task = RoomTask {
            room: room.id,
            first_uid,
            ..Default::default()
        };
        if self.daily_run {
            return;
        }
        let (cx, cy) = room.center_world();
        self.room_task.beat =
            match room.kind {
                RoomKind::CombatMeeting if self.tower.floor != 4 && room.combat_waves_left > 0 => {
                    self.room_task.clock = HANDOFF;
                    self.room_task.speaker = self.pass_mic().unwrap_or_default();
                    if self.room_task.speaker == 0 {
                        Idle
                    } else {
                        Speech
                    }
                }
                RoomKind::CombatPantry => {
                    // Coffee laid out when the floor was generated may have dried
                    // up long before this door was reached.
                    if let Some(p) = self.world_props.patches.iter_mut().find(|p| {
                        p.active && p.kind == SurfaceKind::Coffee && p.x == cx && p.y == cy
                    }) {
                        p.life = F(16);
                        p.max_life = p.life;
                    } else {
                        self.spawn_surface(SurfaceKind::Coffee, cx, cy, F(78));
                    }
                    if self.spawn_prop(PropKind::ExplosiveBattery, cx, cy + F(96), room.id) {
                        Circuit
                    } else {
                        Idle
                    }
                }
                RoomKind::ServerRack
                    if self.world_props.props.iter().any(|p| {
                        p.active
                            && p.room_id == room.id
                            && p.kind == PropKind::LootServerBlue
                            && p.x == cx
                    }) =>
                {
                    Powered
                }
                RoomKind::EliteTrial => Trial,
                _ => Idle,
            };
    }

    fn pass_mic(&self) -> Option<u32> {
        let t = self.room_task;
        self.enemies
            .iter()
            .filter(|e| {
                e.targetable()
                    && e.hp > Fixed::ZERO
                    && e.uid >= t.first_uid
                    && e.boss_role == BossRole::Standard
                    && !e.kind.def().boss
                    && e.uid != t.speaker
            })
            .max_by_key(|e| (dist(self.player.x, self.player.y, e.x, e.y), e.uid))
            .map(|e| e.uid)
    }

    fn room_feedback(&mut self, beat: RoomBeat) {
        self.room_task.beat = beat;
        self.room_task.clock = F(3);
        self.room_task.speaker = 0;
    }

    pub(super) fn room_kill(&mut self, uid: u32) {
        let t = self.room_task;
        if t.beat == RoomBeat::Speech
            && t.speaker == uid
            && self.tower.active_combat_room == Some(t.room)
        {
            let room = &mut self.tower.rooms[usize::from(t.room)];
            room.combat_waves_left = room.combat_waves_left.saturating_sub(1);
            self.room_feedback(RoomBeat::Interrupted);
        }
    }

    /// Returns true when the room has an explicit continuation decision.
    pub(super) fn advance_room_task(&mut self, dt: Fixed) -> bool {
        use RoomBeat::*;
        if self.room_task.beat == Idle {
            return false;
        }
        let task = self.room_task;
        let ri = usize::from(task.room);
        self.room_task.clock = (task.clock - dt).max(Fixed::ZERO);
        if matches!(
            task.beat,
            Interrupted | Called | Overload | Spent | Salvage | Left | Paid
        ) {
            if self.room_task.clock.is_zero() {
                self.room_task = RoomTask::default();
            }
            return false;
        }
        if self.tower.active_combat_room != Some(task.room) {
            self.room_task = RoomTask::default();
            return false;
        }
        let r = self.tower.rooms[ri];
        if matches!(task.beat, Shorted | Break) {
            let (col, row) = TowerState::world_to_tile(self.player.x, self.player.y);
            if !r.contains_tile(col, row) {
                self.leave_room(ri);
                return true;
            }
            return task.beat == Break;
        }
        if task.beat == Trial && r.combat_waves_left > 0 && self.enemies.is_empty() {
            self.room_task.passes = self.room_task.passes.saturating_add(1);
            self.room_task.beat = Break;
            self.tower.set_room_doors_locked(ri, false);
            self.gain_materials(i32::from(self.room_task.passes) * 3);
            self.projectiles.retain(|p| p.from_player);
            self.hazards.clear();
            return true;
        }
        if task.beat == Speech {
            if !self
                .enemies
                .iter()
                .any(|e| e.uid == task.speaker && e.alive && e.hp > Fixed::ZERO)
            {
                self.room_kill(task.speaker);
                return false;
            }
            if self.room_task.clock.is_zero() {
                if task.passes < 2 {
                    if let Some(next) = self.pass_mic() {
                        self.room_task.speaker = next;
                    }
                    self.room_task.passes += 1;
                    self.room_task.clock = HANDOFF;
                } else {
                    self.room_feedback(Called);
                    if r.combat_waves_left > 0 {
                        self.spawn_tower_room_wave(ri);
                    }
                }
            }
        }
        false
    }

    fn leave_room(&mut self, ri: usize) {
        // Walking out never counts as a kill, a clean clear or an active
        // charge. Don't despawn an unrelated collector or a previous ambush.
        if self.room_task.beat == RoomBeat::Shorted {
            for i in (0..self.enemies.len()).rev() {
                let e = &self.enemies[i];
                if e.uid >= self.room_task.first_uid
                    && !e.kind.def().boss
                    && e.boss_role == BossRole::Standard
                {
                    self.remove_enemy_slot(i);
                }
            }
            if self.boss_uid.is_none() {
                self.hazards.clear();
                self.projectiles.retain(|p| p.from_player);
            }
        }
        self.focus = None;
        self.tower.active_combat_room = None;
        self.tower.rooms[ri].combat_waves_left = 0;
        self.tower.rooms[ri].cleared = true;
        self.tower.set_room_doors_locked(ri, false);
        self.room_feedback(RoomBeat::Left);
        if self.pending_levelups > 0 && self.phase == Phase::Arena {
            self.phase = Phase::LevelUp;
            self.gen_choices();
        }
    }

    pub fn can_continue_trial(&self) -> bool {
        let t = self.room_task;
        if t.beat != RoomBeat::Break
            || self.tower.active_combat_room != Some(t.room)
            || self.phase != Phase::Arena
        {
            return false;
        }
        let r = self.tower.rooms[usize::from(t.room)];
        let (cx, cy) = r.center_world();
        r.combat_waves_left > 0
            && (self.player.x - cx).abs() < F((i32::from(r.w) - 2) * TOWER_TILE / 2 - 24)
            && (self.player.y - cy).abs() < F((i32::from(r.h) - 2) * TOWER_TILE / 2 - 24)
    }

    pub fn continue_trial(&mut self) -> bool {
        if !self.can_continue_trial() {
            return false;
        }
        let ri = usize::from(self.room_task.room);
        self.tower.set_room_doors_locked(ri, true);
        self.room_task.beat = RoomBeat::Trial;
        self.spawn_tower_room_wave(ri);
        true
    }

    pub fn coffee_target(&self) -> Option<(Fixed, Fixed, bool)> {
        if self.room_task.beat != RoomBeat::Circuit {
            return None;
        }
        let (cx, cy) = self.tower.rooms[usize::from(self.room_task.room)].center_world();
        self.world_props
            .patches
            .iter()
            .filter(|p| {
                p.active && p.kind == SurfaceKind::Coffee && dist(p.x, p.y, cx, cy) <= F(140)
            })
            .map(|p| {
                let caught = self.enemies.iter().any(|e| {
                    e.targetable()
                        && e.hp > Fixed::ZERO
                        && dist(e.x, e.y, p.x, p.y) <= p.radius + e.radius
                });
                (p.x, p.y, caught)
            })
            .max_by_key(|p| p.2)
    }

    pub fn is_ledger(&self, p: &Prop) -> bool {
        self.tower.active
            && !self.daily_run
            && p.kind == PropKind::VendingShredder
            && self
                .tower
                .rooms
                .get(usize::from(p.room_id))
                .is_some_and(|r| r.kind == RoomKind::Vault)
    }

    pub fn is_switch(&self, p: &Prop) -> bool {
        if !self.tower.active || self.daily_run {
            return false;
        }
        let Some(room) = self.tower.rooms.get(usize::from(p.room_id)) else {
            return false;
        };
        self.is_ledger(p)
            || (room.kind == RoomKind::ServerRack
                && !room.cleared
                && p.kind == PropKind::LootServerBlue
                && p.x == room.center_world().0)
            || (self.room_task.beat == RoomBeat::Circuit
                && p.room_id == self.room_task.room
                && p.kind == PropKind::ExplosiveBattery
                && p.x == room.center_world().0
                && p.y == room.center_world().1 + Fixed::from_int(96))
    }

    /// Ignore incidental auto fire. Manual aim, a deliberate focus mark or
    /// physical breach still work. Other props keep the normal auto targeting.
    pub(super) fn spare_switch(&self, p: &Prop) -> bool {
        if !self.is_switch(p) {
            return false;
        }
        if self.is_ledger(p) {
            if !self.tower.vault_unlocked || self.tower.active_combat_room.is_some() {
                return true;
            }
        } else if self.tower.active_combat_room != Some(p.room_id) {
            return true;
        }
        self.active.aim_mode == AimMode::Auto
            && !self.focus_spot().is_some_and(|s| s.x == p.x && s.y == p.y)
    }

    pub(super) fn lost_switch(&mut self, kind: PropKind, x: Fixed, y: Fixed, room: u8) -> bool {
        use RoomBeat::*;
        if !self.tower.active || self.daily_run {
            return false;
        }
        let Some(r) = self.tower.rooms.get(usize::from(room)).copied() else {
            return false;
        };
        if kind == PropKind::VendingShredder
            && r.kind == RoomKind::Vault
            && self.tower.vault_unlocked
            && self.tower.active_combat_room.is_none()
            && self.debt.pct > 0
        {
            self.reduce_tech_debt(15);
            self.room_task.room = room;
            self.room_feedback(Paid);
            return true;
        }
        if self.tower.active_combat_room != Some(room) {
            return false;
        }
        let (cx, cy) = r.center_world();
        match (kind, self.room_task.beat) {
            (PropKind::ExplosiveBattery, Circuit) if x == cx && y == cy + Fixed::from_int(96) => {
                if let Some((tx, ty, true)) = self.coffee_target() {
                    self.emit(SimEvent::Chain {
                        x0: x,
                        y0: y,
                        x1: tx,
                        y1: ty,
                        friendly: false,
                    });
                    self.react_surface_at(tx, ty, ElementStimulus::Lightning, F(10));
                    self.room_task.beat = Shorted;
                    self.tower.set_room_doors_locked(usize::from(room), false);
                } else {
                    self.room_feedback(Spent);
                }
            }
            (PropKind::LootServerBlue, Powered) if x == cx => {
                self.room_feedback(Overload);
                let dy = F((i32::from(r.h) - 2) * TOWER_TILE / 2);
                self.emit(SimEvent::Chain {
                    x0: x,
                    y0: cy - dy,
                    x1: x,
                    y1: cy + dy,
                    friendly: false,
                });
                for i in 0..self.enemies.len() {
                    let e = self.enemies[i];
                    if e.targetable()
                        && e.hp > Fixed::ZERO
                        && !e.kind.def().boss
                        && e.boss_role == BossRole::Standard
                        && (e.x - x).abs() <= LANE
                        && (e.y - cy).abs() <= dy
                    {
                        self.apply_direct_damage(i, e.hp * 4, false, None);
                    }
                }
                return true;
            }
            _ => {}
        }
        false
    }

    pub(super) fn claim_room_bonus(&mut self, ri: usize) {
        use RoomBeat::*;
        let r = self.tower.rooms[ri];
        let (cx, cy) = r.center_world();
        if self.room_task.beat == Powered
            && let Some(core) = self.world_props.props.iter_mut().find(|p| {
                p.active && p.room_id == r.id && p.kind == PropKind::LootServerBlue && p.x == cx
            })
        {
            core.active = false;
            let tier = self.tower.floor.clamp(1, 3);
            let id = MiddlewareId::ALL[self.rng.below(MiddlewareId::COUNT as u32) as usize];
            if self.spawn_pedestal(
                OfferKind::Middleware(id, tier),
                cx,
                cy,
                0,
                r.id,
                false,
                false,
            ) {
                self.room_feedback(Salvage);
            } else {
                self.gain_materials(10);
                self.room_task = RoomTask::default();
            }
        } else if matches!(self.room_task.beat, Circuit | Shorted | Trial | Powered) {
            self.room_task = RoomTask::default();
        }
    }
}

impl Sim {
    pub(super) fn valid_room_task(&self) -> bool {
        use RoomBeat::*;
        let t = self.room_task;
        if t.beat == Idle {
            return true;
        }
        if !self.tower.active
            || self.daily_run
            || t.room >= self.tower.room_count
            || t.passes > 3
            || t.clock < Fixed::ZERO
            || t.clock > F(3)
        {
            return false;
        }
        let Some(room) = self.tower.rooms.get(usize::from(t.room)) else {
            return false;
        };
        let active = self.tower.active_combat_room == Some(t.room);
        match t.beat {
            Speech => active && room.kind == RoomKind::CombatMeeting && t.speaker != 0,
            Trial | Break => active && room.kind == RoomKind::EliteTrial,
            Circuit | Shorted => active && room.kind == RoomKind::CombatPantry,
            Powered => active && room.kind == RoomKind::ServerRack,
            _ => true,
        }
    }

    // Scan the perimeter only. A wall beside a room never triggers its tip.
    pub fn nearest_door(&self, r: RoomDef) -> Option<(Fixed, Fixed)> {
        let x0 = i32::from(r.x0);
        let y0 = i32::from(r.y0);
        let x1 = x0 + i32::from(r.w) - 1;
        let y1 = y0 + i32::from(r.h) - 1;
        let mut best = None;
        let mut score = Fixed::MAX;
        let mut consider = |col: i32, row: i32| {
            if matches!(
                self.tower.tile(col as usize, row as usize),
                TileKind::DoorLaser | TileKind::DoorOpen
            ) {
                let x = F(col * TOWER_TILE + TOWER_TILE / 2);
                let y = F(row * TOWER_TILE + TOWER_TILE / 2);
                let d = dist(self.player.x, self.player.y, x, y);
                if d < score {
                    best = Some((x, y));
                    score = d;
                }
            }
        };
        for x in x0..=x1 {
            consider(x, y0);
            consider(x, y1);
        }
        for y in y0 + 1..y1 {
            consider(x0, y);
            consider(x1, y);
        }
        best
    }

    pub fn room_signal(&self) -> u8 {
        let t = self.room_task;
        match t.beat {
            RoomBeat::Speech => ((2 - t.passes.min(2)) * 2) + t.clock.ceil().to_int() as u8,
            RoomBeat::Circuit => match self.coffee_target() {
                None => 0,
                Some((_, _, false)) => 1,
                Some((_, _, true)) => 2,
            },
            RoomBeat::Break => t.passes * 6,
            _ => 0,
        }
    }

    pub fn room_cue(&self) -> Option<RoomCue> {
        if !self.tower.active
            || self.daily_run
            || self.phase != Phase::Arena
            || self.boss_uid.is_some()
        {
            return None;
        }
        if self.room_task.beat != RoomBeat::Idle {
            return Some(RoomCue::Active(self.room_task.beat));
        }
        if self.tower.active_combat_room.is_some() {
            return None;
        }
        let (cx, cy) = TowerState::world_to_tile(self.player.x, self.player.y);
        for &r in &self.tower.rooms[..usize::from(self.tower.room_count)] {
            if !r.active {
                continue;
            }
            if r.kind == RoomKind::Vault
                && r.contains_tile(cx, cy)
                && self.tower.vault_unlocked
                && self.debt.pct > 0
                && self
                    .world_props
                    .props
                    .iter()
                    .any(|p| p.active && self.is_ledger(p))
            {
                return Some(RoomCue::Ledger);
            }
            if r.entered
                || r.cleared
                || !(matches!(
                    r.kind,
                    RoomKind::CombatPantry | RoomKind::ServerRack | RoomKind::EliteTrial
                ) || r.kind == RoomKind::CombatMeeting && self.tower.floor != 4)
            {
                continue;
            }
            if cx + 2 < usize::from(r.x0)
                || cy + 2 < usize::from(r.y0)
                || cx > usize::from(r.x0 + r.w) + 1
                || cy > usize::from(r.y0 + r.h) + 1
            {
                continue;
            }
            // A sign is readable from inside the threshold. A thermal
            // scope can read through the door before crossing it.
            if (r.discovered || r.contains_tile(cx, cy) || self.thermal_scope())
                && let Some((x, y)) = self.nearest_door(r)
                && dist(x, y, self.player.x, self.player.y) < F(154)
            {
                return Some(RoomCue::Door(r.kind));
            }
        }
        None
    }
}
