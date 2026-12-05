//! Ground pickups and telegraphed hazards.

use mirui::types::Fixed;

use super::{ARENA_H, ARENA_W, MAX_PICKUPS, Sim, SimEvent, dist, exp_neg};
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
            if d < self.player.pickup_range {
                let pull = Fixed::from_int(900);
                self.pickups[i].vx += (px - x) / d * pull * dt;
                self.pickups[i].vy += (py - y) / d * pull * dt;
                self.pickups[i].magnet = true;
            } else {
                self.pickups[i].magnet = false;
            }
            self.pickups[i].x =
                (self.pickups[i].x + self.pickups[i].vx * dt).clamp(Fixed::ZERO, ARENA_W);
            self.pickups[i].y =
                (self.pickups[i].y + self.pickups[i].vy * dt).clamp(Fixed::ZERO, ARENA_H);
            let nd = dist(self.pickups[i].x, self.pickups[i].y, px, py);
            if nd < self.player.radius + Fixed::from_int(10) {
                let kind = self.pickups[i].kind;
                let value = self.pickups[i].value;
                let (cx, cy) = (self.pickups[i].x, self.pickups[i].y);
                match kind {
                    PickupKind::Material => {
                        self.player.materials += value;
                        self.gain_xp(value);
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
        let early = self.wave < 6;
        let count = if early { 36 } else { ItemId::COUNT };
        let mut item = ItemId::ALL[self.rng.below(count as u32) as usize];
        if !early {
            while crate::data::RETIRED_ITEMS.contains(&item) {
                item = ItemId::ALL[self.rng.below(count as u32) as usize];
            }
        }
        self.grant_item(item, tier);
        self.emit(SimEvent::CrateOpened { item, tier });
    }
}
