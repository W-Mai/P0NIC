//! Encounter beats for the last act. Reuse the hazard pool so a warning
//! has the same lifetime, pause rules, checkpoint and world coordinates
//! as the impact it predicts. No rotating camera or frame count input.
use super::{
    BossRole, Hazard, HazardKind, Mobility, Phase, ProjStyle, RoomBeat, RoomKind, Sim, SimEvent,
    Threat, dist,
};
use crate::data::EnemyId;
use mirui::types::Fixed;
const F: fn(i32) -> Fixed = Fixed::from_int;
pub const RELAY_HOLD: Fixed = Fixed::from_ratio(1, 2);

/// A line stores its frozen endpoints, not a live ray. Breaking a pane
/// after a warning must not extend its damage into a previously safe lane.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldEvent {
    Row(Fixed, Fixed),
    Column(Fixed, Fixed),
    Echo,
    Relay(Fixed),
    Carrier(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldCue {
    Row,
    Column,
    Echo,
    Relay,
    Carrier,
}

impl FieldEvent {
    fn cue(self) -> FieldCue {
        match self {
            Self::Row(..) => FieldCue::Row,
            Self::Column(..) => FieldCue::Column,
            Self::Echo => FieldCue::Echo,
            Self::Relay(_) => FieldCue::Relay,
            Self::Carrier(_) => FieldCue::Carrier,
        }
    }
}

impl Hazard {
    pub(super) fn valid_field(&self) -> bool {
        let HazardKind::Field(e) = self.kind else {
            return true;
        };
        let inside = |a: Fixed| (Fixed::ZERO..=F(8192)).contains(&a);
        if !inside(self.x)
            || !inside(self.y)
            || self.total <= Fixed::ZERO
            || self.total > F(6)
            || self.delay <= Fixed::ZERO
            || self.delay > self.total
            || self.damage < Fixed::ZERO
            || self.damage > F(100)
            || self.radius <= Fixed::ZERO
            || self.radius > F(128)
            || self.sky.is_some()
            || self.palm
        {
            return false;
        }
        let bounds = |lo, mid, hi| inside(lo) && inside(hi) && lo <= mid && mid <= hi;
        match e {
            FieldEvent::Row(l, r) => bounds(l, self.x, r),
            FieldEvent::Column(t, b) => bounds(t, self.y, b),
            FieldEvent::Echo => true,
            FieldEvent::Carrier(uid) => uid != 0,
            FieldEvent::Relay(held) => (Fixed::ZERO..=RELAY_HOLD).contains(&held),
        }
    }

    /// Closest point on the actual shape for contact, dodging and replay.
    pub(crate) fn closest(&self, x: Fixed, y: Fixed) -> (Fixed, Fixed) {
        match self.kind {
            HazardKind::Field(FieldEvent::Row(lo, hi)) => (x.clamp(lo, hi), self.y),
            HazardKind::Field(FieldEvent::Column(lo, hi)) => (self.x, y.clamp(lo, hi)),
            _ => (self.x, self.y),
        }
    }
}

impl Sim {
    pub fn field_cue(&self) -> Option<FieldCue> {
        self.hazards.iter().find_map(|h| {
            if let HazardKind::Field(e) = h.kind {
                Some(e.cue())
            } else {
                None
            }
        })
    }

    /// The very first room and the four core tower bosses keep their own
    /// teaching beats. Decisions, blackout and sync-kill windows own the HUD.
    fn field_clock(&self) -> Option<(Fixed, u32)> {
        if (!self.tower.active && !(13..=20).contains(&self.wave))
            || (self.tower.active && self.tower.floor < 4 && self.tower.lap == 0)
            || self.phase != Phase::Arena
            || self.daily_run
            || self.boss_arena.blackout
            || self.boss_arena.merge_rebase_timer > Fixed::ZERO
            || self.live_collector()
        {
            return None;
        }
        if self.tower.active {
            let t = &self.tower;
            let room = t.rooms[usize::from(t.active_combat_room?)];
            if room.cleared
                || room.kind == RoomKind::BossHall
                || t.vault_lockdown_timer > Fixed::ZERO
                || self.boss_uid.is_some()
                || matches!(
                    self.room_task.beat,
                    RoomBeat::Speech | RoomBeat::Break | RoomBeat::Shorted
                )
            {
                return None;
            }
            let index = (u32::from(t.floor) + u32::from(t.lap)) % 4;
            Some((t.combat_wave_timer, 21 + index))
        } else if !self.clocked_out {
            Some((self.wave_time, self.wave))
        } else {
            None
        }
    }

    fn sequence(act: u32, n: usize) -> FieldCue {
        use FieldCue::*;
        let score: &[FieldCue] = match act {
            13 => &[Relay, Row, Relay, Column],
            14 => &[Row, Column, Carrier, Column, Row],
            15 => &[Carrier, Relay],
            16 => &[Echo, Echo, Relay],
            17 => &[Carrier, Column, Relay],
            18 => &[Relay, Echo],
            19 => &[Carrier, Row, Echo, Column, Relay],
            20 => &[Carrier, Relay, Column, Row],
            21 => &[Row, Column, Relay],
            22 => &[Carrier, Relay, Carrier],
            23 => &[Echo, Column, Echo],
            _ => &[Relay, Row, Carrier, Column],
        };
        score[n % score.len()]
    }

    pub(super) fn schedule_field(&mut self, dt: Fixed) {
        if self.cinematic || self.enemies.is_empty() {
            return;
        }
        let Some((time, act)) = self.field_clock() else {
            return;
        };
        let (lead, gap) = if self.tower.active {
            (F(2), F(6))
        } else {
            (F(4), F(8))
        };
        if time < lead || self.wave_time_left() < F(4) {
            return;
        }
        let n = ((time - lead) / gap).to_int() as usize;
        let elapsed = time - lead - gap * (n as i32);
        let mut cue = Self::sequence(act, n);
        // No new damaging floor warnings on top of a boss's own tells.
        // A short optional counter can still buy breathing room.
        if self.boss_uid.is_some() {
            cue = match cue {
                FieldCue::Column => FieldCue::Relay,
                FieldCue::Row | FieldCue::Echo => FieldCue::Carrier,
                _ => cue,
            };
        }
        let echo = cue == FieldCue::Echo;
        let spacing = Fixed::from_ratio(9, 20);
        let beat = if !echo {
            0
        } else {
            (elapsed / spacing).to_int()
        };
        if beat > 2 || elapsed - spacing * beat >= dt {
            return;
        }
        let mut same = false;
        for h in &self.hazards {
            if let HazardKind::Field(e) = h.kind {
                if !echo
                    || e != FieldEvent::Echo
                    || dist(h.x, h.y, self.player.x, self.player.y) < F(55)
                {
                    return;
                }
                same = true;
            }
        }
        if beat > 0 && !same {
            return;
        }
        let (x, y) = (self.player.x, self.player.y);
        let safe = Fixed::ZERO;
        let power = F(6) + self.danger() + F((self.wave as i32 - 13).clamp(0, 7)) / 2;
        let (event, x, y, radius, delay, damage) = match cue {
            FieldCue::Row | FieldCue::Column => {
                let event = self.field_line(x, y, cue == FieldCue::Row);
                (event, x, y, F(36), Fixed::from_ratio(8, 5), power)
            }
            FieldCue::Echo => (
                FieldEvent::Echo,
                x,
                y,
                F(54),
                Fixed::from_ratio(27, 20),
                power,
            ),
            FieldCue::Relay => {
                let Some((x, y)) = self.relay_position(n) else {
                    return;
                };
                (FieldEvent::Relay(safe), x, y, F(54), F(4), safe)
            }
            FieldCue::Carrier => {
                let Some(e) = self
                    .enemies
                    .iter()
                    .filter(|e| {
                        let d = dist(e.x, e.y, x, y);
                        e.targetable()
                            && !e.kind.def().boss
                            && e.boss_role == BossRole::Standard
                            && d > F(95)
                            && d < F(410)
                            && self.tower.shot_path_clear(x, y, e.x, e.y)
                    })
                    // Nearest-target auto fire should rarely remove the
                    // marker before it registers. Prefer an intact back-line
                    // specialist or elite, still reachable without a dash.
                    .min_by_key(|e| {
                        let d = dist(e.x, e.y, x, y);
                        (
                            d < F(215),
                            e.hp < e.max_hp / 2,
                            !(e.elite
                                || e.kind.is_clock()
                                || matches!(
                                    e.kind.def().behavior,
                                    crate::data::EnemyBehavior::Healer
                                        | crate::data::EnemyBehavior::Shooter
                                        | crate::data::EnemyBehavior::Turret
                                )),
                            (d - F(315)).abs(),
                            core::cmp::Reverse(e.hp),
                            e.uid,
                        )
                    })
                else {
                    return;
                };
                (
                    FieldEvent::Carrier(e.uid),
                    e.x,
                    e.y,
                    e.radius + F(12),
                    Fixed::from_ratio(7, 2),
                    safe,
                )
            }
        };
        if self.hazards.len() >= super::MAX_HAZARDS {
            return;
        }
        self.add_hazard(Hazard {
            x,
            y,
            radius,
            delay,
            total: delay,
            damage,
            kind: HazardKind::Field(event),
            sky: None,
            palm: false,
            prop_ambush: false,
        });
        if !same {
            self.emit(SimEvent::FieldWarning);
        }
    }

    fn field_line(&self, x: Fixed, y: Fixed, horizontal: bool) -> FieldEvent {
        let (left, top, w, h) = self.boss_arena_rect();
        let (start, at, end, dx, dy) = if horizontal {
            (left, x, left + w, Fixed::ONE, Fixed::ZERO)
        } else {
            (top, y, top + h, Fixed::ZERO, Fixed::ONE)
        };
        let lo = at
            - self
                .tower
                .ray_limit(x, y, -dx, -dy, (at - start).max(Fixed::ZERO));
        let hi = at
            + self
                .tower
                .ray_limit(x, y, dx, dy, (end - at).max(Fixed::ZERO));
        if horizontal {
            FieldEvent::Row(lo, hi)
        } else {
            FieldEvent::Column(lo, hi)
        }
    }

    fn relay_position(&self, n: usize) -> Option<(Fixed, Fixed)> {
        let (px, py) = (self.player.x, self.player.y);
        let (left, top, w, h) = self.boss_arena_rect();
        // Look for a pad within one dash on this side of any wall. Check
        // the direct approach with the player's footprint, including gaps.
        const DELTAS: [(i32, i32); 8] = [
            (124, 0),
            (86, 86),
            (0, 124),
            (-86, 86),
            (-124, 0),
            (-86, -86),
            (0, -124),
            (86, -86),
        ];
        for i in 0..8 {
            let (dx, dy) = DELTAS[(n * 3 + i + usize::from(self.tower.floor)) % 8];
            let (x, y) = (px + F(dx), py + F(dy));
            if x < left + F(55)
                || x > left + w - F(55)
                || y < top + F(55)
                || y > top + h - F(55)
                || !self.tower.fits(x, y, F(48), Mobility::Ground)
            {
                continue;
            }
            let accessible = (1..=6).all(|step| {
                let (a, b) = (px + F(dx) * step / 6, py + F(dy) * step / 6);
                self.tower.fits(a, b, self.player.radius, Mobility::Ground)
                    && !self.world_props.props.iter().any(|p| {
                        p.blocks_actor() && dist(a, b, p.x, p.y) < p.radius + self.player.radius
                    })
            });
            if accessible {
                return Some((x, y));
            }
        }
        None
    }

    pub(super) fn field_hit(&self, h: Hazard, x: Fixed, y: Fixed, r: Fixed) -> bool {
        // A beam stops squarely at both end caps. A post-warning breach
        // must not turn a round tip into another hit behind the old wall.
        match h.kind {
            HazardKind::Field(FieldEvent::Row(lo, hi)) if x + r < lo || x - r > hi => return false,
            HazardKind::Field(FieldEvent::Column(lo, hi)) if y + r < lo || y - r > hi => {
                return false;
            }
            _ => {}
        }
        let (a, b) = h.closest(x, y);
        dist(x, y, a, b) <= h.radius + r && self.tower.shot_path_clear(a, b, x, y)
    }

    /// Only the deliberate half-second stop works the relay. A carrier
    /// dying in crossfire can never delete a boss tell or restore shields.
    fn reroute(&mut self) {
        let Some(uid) = self.boss_uid else { return };
        let Some(boss) = self.enemies.iter().find(|e| e.uid == uid && e.targetable()) else {
            return;
        };
        match boss.kind {
            EnemyId::TheBurnout => {
                self.boss_arena.heat_pct = (self.boss_arena.heat_pct - F(25)).max(Fixed::ZERO);
            }
            EnemyId::Golem if self.boss_arena.laser_uid == Some(uid) => {
                self.boss_arena.laser.active = false;
                self.boss_arena.laser_uid = None;
            }
            EnemyId::MergeHell => {
                for i in 0..self.enemies.len() {
                    let e = &self.enemies[i];
                    if e.kind == EnemyId::MergeHell
                        && e.targetable()
                        && (e.uid == uid || e.merge_branch())
                    {
                        self.add_boss_posture(i, F(12));
                    }
                }
            }
            EnemyId::Tyrant => self.add_shield(F(5)),
            _ => {}
        }
    }

    /// The success effect is temporary. No currency, XP or permanent stat
    /// stacks are awarded for keeping a room open and farming the pulse.
    fn discharge(&mut self, x: Fixed, y: Fixed) {
        let tower = &self.tower;
        self.projectiles.retain(|p| {
            p.from_player || dist(x, y, p.x, p.y) > F(255) || !tower.shot_path_clear(x, y, p.x, p.y)
        });
        for e in &mut self.enemies {
            if e.targetable()
                && !e.kind.def().boss
                && e.boss_role == BossRole::Standard
                && dist(x, y, e.x, e.y) <= F(255)
                && tower.shot_path_clear(x, y, e.x, e.y)
            {
                e.chill = e.chill.max(F(2));
            }
        }
        if let Some(i) = self.boss_uid.and_then(|id| {
            self.enemies.iter().position(|e| {
                e.uid == id
                    && e.targetable()
                    && dist(x, y, e.x, e.y) < F(360)
                    && tower.shot_path_clear(x, y, e.x, e.y)
            })
        }) {
            self.add_boss_posture(i, F(10));
        }
        self.emit(SimEvent::FieldDischarged { x, y });
    }

    /// Return true if the telegraph is finished. Its owner (the hazard
    /// loop) then retires exactly that slot even after side effects.
    pub(super) fn tick_field(&mut self, i: usize, event: FieldEvent, dt: Fixed) -> bool {
        if self.cinematic {
            return false;
        }
        if self.field_clock().is_none()
            || (self.tower.active
                && self.enemies.is_empty()
                && !matches!(event, FieldEvent::Carrier(_)))
        {
            return true;
        }
        let h = self.hazards[i];
        let (x, y) = (self.player.x, self.player.y);
        let left = (h.delay - dt).max(Fixed::ZERO);
        self.hazards[i].delay = left;
        match event {
            FieldEvent::Relay(held) => {
                let charge = if dist(h.x, h.y, x, y) <= h.radius
                    && self.tower.shot_path_clear(h.x, h.y, x, y)
                {
                    held + dt.min(h.delay)
                } else {
                    Fixed::ZERO
                };
                if charge >= RELAY_HOLD {
                    self.reroute();
                    self.discharge(h.x, h.y);
                    return true;
                }
                self.hazards[i].kind = HazardKind::Field(FieldEvent::Relay(charge));
            }
            FieldEvent::Carrier(uid) => {
                let Some(e) = self
                    .enemies
                    .iter()
                    .find(|e| e.uid == uid && e.alive && e.hp > Fixed::ZERO)
                else {
                    self.discharge(h.x, h.y);
                    return true;
                };
                let (ex, ey) = (e.x, e.y);
                self.hazards[i].x = ex;
                self.hazards[i].y = ey;
                if left.is_zero() && e.targetable() && self.boss_uid.is_none() {
                    // A missed interrupt sends one readable volley, not an
                    // unavoidable contact hit or an extra boss pattern.
                    for k in 0..8 {
                        let angle = Fixed::PI * k / 4;
                        let sx = ex + Fixed::cos_rad(angle) * 54;
                        let sy = ey + Fixed::sin_rad(angle) * 54;
                        if dist(sx, sy, x, y) > F(58) && self.tower.shot_path_clear(ex, ey, sx, sy)
                        {
                            self.spawn_enemy_shot(
                                sx,
                                sy,
                                angle,
                                F(142),
                                F(6) + self.danger(),
                                ProjStyle::Rice,
                            );
                        }
                    }
                }
            }
            _ if self.boss_uid.is_some() => return true,
            _ if left.is_zero() => {
                if h.reaches(self.mobility()) && self.field_hit(h, x, y, self.player.radius) {
                    let (sx, sy) = h.closest(x, y);
                    self.hurt_from(Threat::Area(h), h.damage, sx, sy);
                }
                // Lead a pursuer into the mark. Enemies are slowed without
                // crediting a kill to a weapon or bypassing a boss mechanic.
                for j in 0..self.enemies.len() {
                    let e = &self.enemies[j];
                    if e.targetable()
                        && !e.kind.def().boss
                        && e.boss_role == BossRole::Standard
                        && !e.kind.flies()
                        && self.field_hit(h, e.x, e.y, e.radius)
                    {
                        self.enemies[j].chill = e.chill.max(F(2));
                    }
                }
                self.emit(SimEvent::FieldStrike(h));
            }
            _ => {}
        }
        left.is_zero()
    }
}
