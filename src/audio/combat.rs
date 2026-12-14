//! Merge repeated contacts and preserve counter cues across both substeps.
//! Timers use wall time so 2x combat and high refresh rates do not double the mix.
use super::{
    CONTACT_CRYSTAL, CONTACT_METAL, CONTACT_SOFT, CRIT, JUST_DODGE, STAGGER, WEAKPOINT, scaled,
};
use crate::model::CueQueue;
use crate::sim::{Contact, SimEvent, Surface};
use mirui::types::Fixed;

#[derive(Default)]
pub(crate) struct CombatAudio {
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
    /// Returns true when this replaces the immediate per-event cue.
    pub fn collect(&mut self, event: &SimEvent, contact: Option<Contact>) -> bool {
        match *event {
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
        if let Some((_, _, _, surface)) = self.contact.take()
            && now >= self.next_contact
        {
            self.next_contact = now.saturating_add(50);
            cues.push_front(scaled(match surface {
                Surface::Soft => CONTACT_SOFT,
                Surface::Metal => CONTACT_METAL,
                Surface::Crystal => CONTACT_CRYSTAL,
            }));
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
