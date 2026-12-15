//! Merge repeated contacts and preserve counter cues across both substeps.
//! Timers use wall time so 2x combat and high refresh rates do not double the mix.
use super::CueId;
use super::{
    CONTACT_CRYSTAL, CONTACT_METAL, CONTACT_SOFT, CRIT, JUST_DODGE, STAGGER, WEAKPOINT, scaled,
};
use crate::data::{WeaponId, WeaponLook, WeaponTag};
use crate::model::CueQueue;
use crate::sim::{Contact, SimEvent, Surface};
use mirui::types::Fixed;

pub(super) fn shot(id: WeaponId) -> CueId {
    let def = id.def();
    match id {
        WeaponId::KeyboardWarrior | WeaponId::CopyPaste | WeaponId::CtrlF => super::KEYCAP,
        WeaponId::LaserBeam => super::BEAM,
        _ if def.tags.contains(&WeaponTag::Bow) => super::BOW,
        _ if def.tags.contains(&WeaponTag::Lightning) => super::SPARK,
        _ if def.tags.contains(&WeaponTag::Ice) => super::FROST,
        _ if def.tags.contains(&WeaponTag::Fire) => super::FLAME,
        _ => match def.look {
            WeaponLook::ShortBow
            | WeaponLook::LongBow
            | WeaponLook::MultiBow
            | WeaponLook::IceBow
            | WeaponLook::FireBow
            | WeaponLook::ShockBow => super::BOW,
            WeaponLook::FireOrb => super::FLAME,
            WeaponLook::IceOrb => super::FROST,
            WeaponLook::ShockOrb => super::SPARK,
            WeaponLook::LightOrb => super::ORB,
            WeaponLook::BurstShell => super::VOLLEY,
            _ if def.pellets > 1
                || def.pattern != 0
                || def.tags.contains(&WeaponTag::Explosive) =>
            {
                super::VOLLEY
            }
            _ => super::RANGED_SHOT,
        },
    }
}

pub(super) fn swing(id: WeaponId, thrust: bool) -> CueId {
    if thrust || id.def().tags.contains(&WeaponTag::Blade) {
        super::SLASH
    } else {
        super::SWING
    }
}

const LARGE_RADIUS: Fixed = Fixed::from_int(100);

pub(super) fn blast(radius: Fixed) -> Option<CueId> {
    (radius > Fixed::ZERO).then_some(if radius >= LARGE_RADIUS {
        super::BIG_BLAST
    } else {
        super::BLAST
    })
}

#[derive(Default)]
pub(crate) struct CombatAudio {
    // One attack per volley. Rotate the leading slot when several share a cooldown.
    attack: Option<(u8, CueId)>,
    first_slot: u8,
    explosion: Fixed,
    cover: Option<CueId>,
    kill: bool,
    material: bool,
    dash: bool,
    next_attack: u64,
    next_explosion: u64,
    next_kill: u64,
    next_material: u64,
    contact: Option<(bool, bool, Fixed, Surface)>,
    crit: bool,
    dodge: bool,
    weak: bool,
    stagger: bool,
    stamp: bool,
    next_contact: u64,
    next_crit: u64,
    next_weak: u64,
}

impl CombatAudio {
    fn attack(&mut self, slot: u8, cue: CueId) {
        let distance = |i: u8| i.wrapping_sub(self.first_slot);
        if self
            .attack
            .is_none_or(|(s, _)| distance(slot) < distance(s))
        {
            self.attack = Some((slot, cue));
        }
    }

    /// Returns true when this replaces the immediate per-event cue.
    pub fn collect(&mut self, event: &SimEvent, contact: Option<Contact>) -> bool {
        match *event {
            SimEvent::MeleeSwing {
                slot,
                weapon,
                thrust,
                ..
            } => self.attack(slot, swing(weapon, thrust)),
            SimEvent::ShotFired { slot, weapon, .. } => self.attack(slot, shot(weapon)),
            SimEvent::Explosion { radius, .. } => self.explosion = self.explosion.max(radius),
            SimEvent::BlackHoleBurst { .. } => self.explosion = self.explosion.max(LARGE_RADIUS),
            SimEvent::CoverImpact { glass, .. } => {
                self.cover = Some(if glass {
                    CONTACT_CRYSTAL
                } else {
                    CONTACT_METAL
                })
            }
            SimEvent::EnemyKilled { boss: false, .. } => self.kill = true,
            SimEvent::Pickup {
                kind: crate::sim::PickupKind::Material,
                ..
            } => self.material = true,
            SimEvent::PlayerDodged { .. } => self.dash = true,
            SimEvent::EnemyHit { crit, amount, .. } => {
                self.crit |= crit;
                if let Some(hit) = contact
                    && self
                        .contact
                        .is_none_or(|(c, h, d, _)| (crit, hit.heavy, amount) > (c, h, d))
                {
                    self.contact = Some((crit, hit.heavy, amount, hit.surface));
                }
            }
            SimEvent::BossStaggered { .. } => self.stagger = true,
            SimEvent::StampLocked => self.stamp = true,
            SimEvent::WeakpointHit { .. } | SimEvent::Countered => self.weak = true,
            SimEvent::JustDodge { .. } => self.dodge = true,
            SimEvent::FloorEntered { .. } => {
                *self = Self::default();
                return false;
            }
            _ => return false,
        }
        true
    }

    pub fn flush(&mut self, now: u64, cues: &mut CueQueue) {
        // Spend any spare slots on the player's action before incidental sounds.
        if core::mem::take(&mut self.dash) && !self.dodge {
            cues.push(scaled(super::DASH));
        }
        if let Some((slot, cue)) = self.attack.take()
            && now >= self.next_attack
        {
            self.first_slot = slot.wrapping_add(1);
            self.next_attack = now.saturating_add(45);
            cues.push(scaled(cue));
        }
        if core::mem::take(&mut self.kill) && now >= self.next_kill {
            self.next_kill = now.saturating_add(105);
            cues.push(scaled(super::ENEMY_DEATH));
        }
        if core::mem::take(&mut self.material) && now >= self.next_material {
            self.next_material = now.saturating_add(85);
            cues.push(scaled(super::PICKUP));
        }
        if let Some(cue) = blast(core::mem::take(&mut self.explosion))
            && now >= self.next_explosion
        {
            self.next_explosion = now.saturating_add(105);
            cues.push_front(scaled(cue));
        }
        let impact = self
            .contact
            .take()
            .map(|(_, heavy, _, surface)| match surface {
                Surface::Soft if heavy => super::HEAVY_HIT,
                Surface::Soft => CONTACT_SOFT,
                Surface::Metal => CONTACT_METAL,
                Surface::Crystal => CONTACT_CRYSTAL,
            })
            .or(self.cover.take());
        if let Some(cue) = impact
            && now >= self.next_contact
        {
            self.next_contact = now.saturating_add(50);
            cues.push_front(scaled(cue));
        }
        if self.stagger || self.dodge {
            if self.dodge {
                cues.push_front(scaled(JUST_DODGE));
            }
            if self.stagger {
                cues.push_front(scaled(STAGGER));
            }
        } else if self.weak && now >= self.next_weak {
            self.next_weak = now.saturating_add(120);
            cues.push_front(scaled(WEAKPOINT));
        } else if self.crit && now >= self.next_crit {
            self.next_crit = now.saturating_add(100);
            cues.push_front(scaled(CRIT));
        }
        if core::mem::take(&mut self.stamp) {
            cues.push_front(scaled(super::STAMP));
        }
        self.dodge = false;
        self.stagger = false;
        self.crit = false;
        self.weak = false;
    }
}
