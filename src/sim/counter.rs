//! Resolve counterplay against the actual caster, even when another boss
//! owns the HUD. The wind-up lives on the golden note (including on disk).
use super::{
    BossNode, BossNodeKind as Node, BossRole, Enemy, Hazard, HazardKind, MAX_HAZARDS, Sim,
    SimEvent, SkyKind, SurfaceKind, dist,
};
use crate::data::EnemyId;
use mirui::types::Fixed;

pub(crate) const FOLLOW: Fixed = Fixed::from_ratio(9, 4);
pub(crate) const IMPACT: Fixed = Fixed::from_ratio(3, 4);
pub(crate) const RADIUS: Fixed = Fixed::from_int(56);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CounterHint {
    Lead,
    Dodge,
    Drone,
    Pillar,
    Egg,
    Steam,
    Shelter,
    Cover,
    Alarm,
    Repair,
    Shard,
    PayRaise,
    GoldenBall,
    FrogTotem,
    PieSlice,
}

impl Sim {
    pub(super) fn urgent_note(&self) -> Option<usize> {
        self.boss_arena
            .nodes
            .iter()
            .position(|n| n.active && n.kind == Node::GoldStickyNote && n.timer > Fixed::ZERO)
    }

    pub(crate) fn following_stamp(&self) -> Option<(&Enemy, &BossNode)> {
        let note = &self.boss_arena.nodes[self.urgent_note()?];
        let boss = self.enemies.iter().find(|e| {
            e.kind == EnemyId::ScopeCreep
                && e.boss_role == BossRole::Standard
                && e.targetable()
                && e.stagger_timer <= Fixed::ZERO
        })?;
        if self
            .hazards
            .iter()
            .any(|h| matches!(h.kind, HazardKind::Intercept(_)))
        {
            return None;
        }
        Some((boss, note))
    }

    pub(super) fn guide_stamp(&mut self, dt: Fixed) {
        let Some((boss, note)) = self.following_stamp() else {
            return;
        };
        let remain = note.timer - dt;
        let uid = boss.uid;
        let damage = self.enemy_damage(boss) * 3 / 4;
        let Some(i) = self.urgent_note() else { return };
        if remain > Fixed::ZERO || self.hazards.len() >= MAX_HAZARDS {
            self.boss_arena.nodes[i].timer = remain.max(Fixed::from_bits(1));
            return;
        }
        self.boss_arena.nodes[i].timer = Fixed::ZERO;
        let (x, y) = self.boss_target(self.player.x, self.player.y);
        self.add_hazard(Hazard {
            x,
            y,
            radius: RADIUS,
            delay: IMPACT,
            total: IMPACT,
            damage,
            kind: HazardKind::Intercept(uid),
            sky: Some(SkyKind::StickyNote),
            palm: false,
            prop_ambush: false,
        });
        self.emit(SimEvent::StampLocked);
    }

    pub(super) fn open_approval(&mut self) {
        let (x0, y0, w, h) = self.boss_arena_rect();
        let cx = x0 + w / 2;
        let side = if self.player.x < cx { 1 } else { -1 };
        let pad = Fixed::from_int(68);
        let x = (self.player.x + Fixed::from_int(140 * side))
            .clamp(x0 + pad, (x0 + w - pad).max(x0 + pad));
        let y = self.player.y.clamp(y0 + pad, (y0 + h - pad).max(y0 + pad));
        self.spawn_boss_node(BossNode {
            active: true,
            kind: Node::ApprovalZone,
            x,
            y,
            radius: Fixed::from_int(62),
            hp: Fixed::ONE,
            max_hp: Fixed::ONE,
            timer: Fixed::from_int(4),
            aux: Fixed::ONE,
        });
    }

    /// Resolve after checking the player's position, so a consumed green
    /// pad still protects against the very blow it deflects.
    pub(super) fn counter_strike(&mut self, uid: u32, h: Hazard) {
        let Some(i) = self.enemies.iter().position(|e| {
            e.uid == uid && e.alive && e.hp > Fixed::ZERO && e.boss_role == BossRole::Standard
        }) else {
            return;
        };
        let kind = self.enemies[i].kind;
        let mut hit = false;
        for j in 0..self.boss_arena.nodes.len() {
            let n = self.boss_arena.nodes[j];
            if !n.active
                || !matches!(
                    (kind, n.kind),
                    (EnemyId::ScopeCreep, Node::GoldStickyNote | Node::StickyNote)
                        | (EnemyId::Brood, Node::BugEgg)
                        | (EnemyId::TheBurnout, Node::CryoCooler)
                        | (EnemyId::Tyrant, Node::ApprovalZone)
                )
            {
                continue;
            }
            let reach = if n.kind == Node::ApprovalZone {
                n.radius
            } else {
                h.radius + n.radius
            };
            if dist(n.x, n.y, h.x, h.y) > reach {
                continue;
            }
            hit = true;
            self.boss_arena.nodes[j].active = false;
            if n.kind == Node::ApprovalZone {
                self.add_boss_posture(i, Fixed::from_int(45));
                self.emit(SimEvent::Explosion {
                    x: n.x,
                    y: n.y,
                    radius: n.radius,
                });
            } else {
                self.on_boss_node_destroyed(n.kind, n.x, n.y);
                if n.kind == Node::CryoCooler {
                    self.spawn_surface(SurfaceKind::SteamMist, n.x, n.y, Fixed::from_int(104));
                }
            }
        }
        if hit {
            self.emit(SimEvent::Countered);
        }
    }

    pub(crate) fn counter_hint(&self) -> Option<CounterHint> {
        let boss = self
            .boss_uid
            .and_then(|uid| {
                self.enemies
                    .iter()
                    .find(|e| e.alive && e.hp > Fixed::ZERO && e.uid == uid)
            })
            .or_else(|| {
                self.boss_arena
                    .merge_split_done
                    .then(|| {
                        self.enemies
                            .iter()
                            .find(|e| e.alive && e.hp > Fixed::ZERO && e.kind == EnemyId::MergeHell)
                    })
                    .flatten()
            })?;
        let (bkind, brole, buid) = (boss.kind, boss.boss_role, boss.uid);
        let owned = |kind: Node| kind.belongs_to(bkind, brole);
        let live = |kind: Node| {
            owned(kind)
                && self
                    .boss_arena
                    .nodes
                    .iter()
                    .any(|n| n.active && n.kind == kind)
        };
        let live_unfixed_rack = owned(Node::ServerRack)
            && self
                .boss_arena
                .nodes
                .iter()
                .any(|n| n.active && n.kind == Node::ServerRack && n.aux < Fixed::ONE);
        let boss_sweeping = self.boss_arena.laser.active
            && self.boss_arena.laser_uid == Some(buid)
            && self.laser_cover().next().is_some();

        if self.hazards.iter().any(|h| {
            matches!(h.kind, HazardKind::Intercept(uid) if uid == buid)
                && h.sky == Some(SkyKind::StickyNote)
        }) {
            Some(CounterHint::Dodge)
        } else if owned(Node::GoldStickyNote) && self.following_stamp().is_some() {
            Some(CounterHint::Lead)
        } else if live(Node::BillDrone)
            && (self.boss_arena.locked_ring_slot.is_some() || brole == BossRole::DebtCollector)
        {
            Some(CounterHint::Drone)
        } else if live(Node::SupportPillar) {
            Some(CounterHint::Pillar)
        } else if live(Node::DbShard) {
            Some(CounterHint::Shard)
        } else if live(Node::AlarmNode) {
            Some(CounterHint::Alarm)
        } else if live_unfixed_rack {
            Some(CounterHint::Repair)
        } else if live(Node::BugEgg) {
            Some(CounterHint::Egg)
        } else if live(Node::CryoCooler) {
            Some(CounterHint::Steam)
        } else if boss_sweeping {
            Some(CounterHint::Cover)
        } else if live(Node::ApprovalZone) {
            Some(CounterHint::Shelter)
        } else if live(Node::PayRaisePack) {
            Some(CounterHint::PayRaise)
        } else if live(Node::GoldenBall) {
            Some(CounterHint::GoldenBall)
        } else if live(Node::FrogTotem) {
            Some(CounterHint::FrogTotem)
        } else if live(Node::PieSlice) {
            Some(CounterHint::PieSlice)
        } else {
            None
        }
    }
}
