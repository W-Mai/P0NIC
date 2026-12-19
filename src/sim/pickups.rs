//! Ground pickups and telegraphed hazards.

use mirui::types::Fixed;

use super::{MAX_PICKUPS, Sim, SimEvent, dist, exp_neg};
use crate::data::{EnemyId, ItemId};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PickupKind {
    Material,
    Health,
    Crate,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pickup {
    pub x: Fixed,
    pub y: Fixed,
    pub vx: Fixed,
    pub vy: Fixed,
    pub kind: PickupKind,
    pub value: i32,
    pub age: Fixed,
    pub magnet: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HazardKind {
    /// Incoming enemy spawn; the bool marks an elite.
    Spawn(EnemyId, bool),
    Explosion,
    Slam,
    Spore,
    BossRing,
    /// MilkFrog's belly-laugh shockwave: damage plus a knockback shove.
    Laugh,
    /// A stationary strike ahead of a circling player, owned by a boss uid.
    Intercept(u32),
    /// A late-game field event, bound to this encounter and its warning.
    Field(super::FieldEvent),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hazard {
    pub x: Fixed,
    pub y: Fixed,
    pub radius: Fixed,
    pub delay: Fixed,
    pub total: Fixed,
    pub damage: Fixed,
    pub kind: HazardKind,
    /// Themed sky-fall object; None for non-sky hazards.
    pub sky: Option<crate::data::SkyKind>,
    /// True for a palm slam: pulls the player toward the centre on hit.
    pub palm: bool,
    /// True when this `HazardKind::Spawn` was triggered by smashing office furniture.
    pub prop_ambush: bool,
}

impl Hazard {
    /// Slam also carries falling objects, overhead sweeps and a palm strike.
    /// Only a wave which travels along the floor can pass underneath a flier.
    pub(super) fn reaches(&self, mode: super::Mobility) -> bool {
        mode == super::Mobility::Ground
            || !matches!(self.kind, HazardKind::Slam | HazardKind::Field(_))
            || self.sky.is_some()
            || self.palm
    }
}

impl Sim {
    pub(crate) fn update_pickups(&mut self, dt: Fixed) {
        let (px, py) = (self.player.x, self.player.y);
        let mut i = 0;
        while i < self.pickups.len() {
            self.pickups[i].age += dt;
            let decay = exp_neg(dt * 6);
            self.pickups[i].vx = self.pickups[i].vx * decay;
            self.pickups[i].vy = self.pickups[i].vy * decay;
            let (x, y) = (self.pickups[i].x, self.pickups[i].y);
            let d = dist(x, y, px, py).max(Fixed::from_ratio(1, 256));
            let room_vacuum = self.tower.active
                && self.pickups[i].kind == PickupKind::Material
                && self.pickups[i].magnet
                && self.tower.active_combat_room.is_none();
            if d < self.player.pickup_range || room_vacuum {
                let pull = Fixed::from_int(if room_vacuum { 1250 } else { 900 });
                self.pickups[i].vx += (px - x) / d * pull * dt;
                self.pickups[i].vy += (py - y) / d * pull * dt;
                self.pickups[i].magnet = true;
            } else {
                self.pickups[i].magnet = false;
            }
            let (bw, bh) = self.world_bounds();
            self.pickups[i].x =
                (self.pickups[i].x + self.pickups[i].vx * dt).clamp(Fixed::ZERO, bw);
            self.pickups[i].y =
                (self.pickups[i].y + self.pickups[i].vy * dt).clamp(Fixed::ZERO, bh);
            // A magnet can pull loot through the air, and room-clear coin vacuum
            // glides over interior cover so earned drops never snag behind pillars.
            // Loose drops always settle on dry land, including those left by airborne foes.
            if !room_vacuum
                && !self.tower.fits(
                    self.pickups[i].x,
                    self.pickups[i].y,
                    Fixed::from_int(4),
                    super::Mobility::Ground,
                )
                && (!self.pickups[i].magnet || !self.tower.shot_path_clear(x, y, px, py))
            {
                let (sx, sy) = self.floor_drop(x, y, Fixed::from_int(4));
                self.pickups[i].x = sx;
                self.pickups[i].y = sy;
                self.pickups[i].vx = Fixed::ZERO;
                self.pickups[i].vy = Fixed::ZERO;
            }
            let nd = dist(self.pickups[i].x, self.pickups[i].y, px, py);
            if nd < self.player.radius + Fixed::from_int(10) {
                let kind = self.pickups[i].kind;
                let value = self.pickups[i].value;
                let (cx, cy) = (self.pickups[i].x, self.pickups[i].y);
                match kind {
                    PickupKind::Material => {
                        self.feats.wave.picked_up = true;
                        self.collect_material(value);
                        self.emit(SimEvent::Pickup {
                            kind,
                            x: cx,
                            y: cy,
                            value,
                        });
                    }
                    PickupKind::Health => {
                        self.heal_player(Fixed::from_int(value));
                        self.emit(SimEvent::PlayerHealed {
                            amount: Fixed::from_int(value),
                        });
                        self.emit(SimEvent::Pickup {
                            kind,
                            x: cx,
                            y: cy,
                            value,
                        });
                    }
                    PickupKind::Crate => {
                        self.open_crate();
                        self.emit(SimEvent::Pickup {
                            kind,
                            x: cx,
                            y: cy,
                            value,
                        });
                    }
                }
                self.pickups.swap_remove(i);
            } else {
                i += 1;
            }
        }
    }

    pub(crate) fn spawn_pickup(&mut self, kind: PickupKind, x: Fixed, y: Fixed, value: i32) {
        if self.pickups.len() >= MAX_PICKUPS {
            return;
        }
        let ang = self.rng.range(Fixed::ZERO, Fixed::PI * 2);
        let spd = self.rng.range(Fixed::from_int(30), Fixed::from_int(90));
        let (x, y) = self.floor_drop(x, y, Fixed::from_int(6));
        self.pickups.push(Pickup {
            x,
            y,
            vx: Fixed::cos_rad(ang) * spd,
            vy: Fixed::sin_rad(ang) * spd,
            kind,
            value,
            age: Fixed::ZERO,
            magnet: false,
        });
    }

    fn open_crate(&mut self) {
        let tier = self.roll_tier();
        let item = if self.wave < 6 {
            ItemId::ALL[self.rng.below(36) as usize]
        } else {
            self.meta_pick_item()
        };
        self.grant_crate(item, tier);
    }
}
