//! Brief, target-local hit poses. Never pause simulation or move the hitbox.
use crate::sim::Contact;
use mirui::types::Fixed;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Weight {
    Light,
    Heavy,
    Critical,
    Stagger,
}

#[derive(Clone, Copy)]
pub(super) struct Pulse {
    uid: u32,
    age: u32,
    hit: Option<Contact>,
    weight: Weight,
}

impl Pulse {
    fn hold_ms(self) -> u32 {
        match self.weight {
            Weight::Light => 18,
            Weight::Heavy => 32,
            Weight::Critical => 42,
            Weight::Stagger => 60,
        }
    }

    pub fn bright(self) -> bool {
        self.age < if self.weight == Weight::Light { 28 } else { 40 }
    }

    // The walk cycle catches up over the release. World position still follows
    // the simulation, even during a dash or a large physical knockback.
    pub fn pose(self, cycle: Fixed) -> (Fixed, [Fixed; 2], Fixed) {
        let t =
            Fixed::from_ratio(self.age.saturating_sub(self.hold_ms()) as i32, 100).min(Fixed::ONE);
        let release = Fixed::ONE - t;
        let squash = match self.weight {
            Weight::Light => Fixed::ZERO,
            Weight::Heavy | Weight::Critical => Fixed::from_ratio(2, 5),
            Weight::Stagger => Fixed::HALF,
        } * release;
        let Some(hit) = self.hit else {
            return (cycle, [Fixed::ZERO; 2], squash);
        };
        let amount = if self.weight == Weight::Light { 2 } else { 4 };
        // Cross the rest position once, then settle.
        let push = release * (Fixed::ONE - t * 2) * amount;
        (
            cycle + (hit.cycle - cycle) * release,
            hit.direction.map(|d| d * push),
            squash,
        )
    }
}

#[derive(Clone)]
pub(super) struct Impacts {
    // Compact active set. Indexing by uid % capacity would let an unrelated
    // spawn overwrite a boss on long waves.
    active: Vec<Pulse>,
    shake_cd: u32,
}

impl Impacts {
    pub fn new() -> Self {
        Self {
            active: Vec::with_capacity(crate::sim::MAX_ENEMIES),
            shake_cd: 0,
        }
    }

    pub fn clear(&mut self) {
        self.active.clear();
        self.shake_cd = 0;
    }

    pub fn tick(&mut self, ms: u32) {
        self.shake_cd = self.shake_cd.saturating_sub(ms);
        self.active.retain_mut(|p| {
            p.age = p.age.saturating_add(ms);
            p.age < p.hold_ms() + 100
        });
    }

    pub fn get(&self, uid: u32) -> Option<Pulse> {
        self.active.iter().find(|p| p.uid == uid).copied()
    }

    pub fn start(&mut self, uid: u32, weight: Weight, hit: Option<Contact>) -> bool {
        let pulse = Pulse {
            uid,
            weight,
            hit,
            age: 0,
        };
        if let Some(p) = self.active.iter_mut().find(|p| p.uid == uid) {
            // Posture may break before its triggering hit reaches the queue.
            if p.weight == Weight::Stagger && p.hit.is_none() && p.age == 0 {
                p.hit = hit;
            }
            if weight <= p.weight && (p.age < 100 || p.weight == Weight::Stagger) {
                return false;
            }
            *p = pulse;
        } else if self.active.len() < crate::sim::MAX_ENEMIES {
            self.active.push(pulse);
        } else {
            let oldest = self.active.iter_mut().max_by_key(|p| p.age).unwrap();
            *oldest = pulse;
        }
        true
    }

    pub fn shake(&mut self, shake: &mut f32, peak: f32) {
        if self.shake_cd == 0 || self.shake_cd == 100 {
            *shake = shake.max(peak);
            self.shake_cd = 100;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::Surface;

    const HIT: Contact = Contact {
        cycle: Fixed::ONE,
        direction: [Fixed::from_int(-1), Fixed::ZERO],
        surface: Surface::Metal,
        heavy: true,
    };

    #[test]
    fn impact_holds_only_the_struck_pose_then_recoils_and_settles() {
        let mut pool = Impacts::new();
        pool.start(1, Weight::Critical, Some(HIT));
        pool.tick(40);
        let p = pool.get(1).unwrap();
        let (cycle, [x, y], squash) = p.pose(Fixed::from_int(2));
        assert_eq!((cycle, x, y), (HIT.cycle, Fixed::from_int(-4), Fixed::ZERO));
        assert!(!p.bright() && squash > Fixed::ZERO);
        assert!(pool.get(193).is_none());
        pool.tick(70);
        assert!(pool.get(1).unwrap().pose(Fixed::from_int(2)).1[0] > Fixed::ZERO);
        pool.tick(32);
        assert!(pool.get(1).is_none());
    }

    #[test]
    fn impact_rapid_fire_has_dark_frames_and_stagger_wins_in_either_order() {
        let mut pool = Impacts::new();
        let mut bright = 0;
        for _ in 0..120 {
            pool.start(1, Weight::Light, Some(HIT));
            bright += usize::from(pool.get(1).unwrap().bright());
            pool.tick(8);
        }
        assert!((30..=40).contains(&bright));
        pool.start(1, Weight::Stagger, None);
        pool.start(1, Weight::Critical, Some(HIT));
        assert!(pool.get(1).unwrap().weight == Weight::Stagger);
        assert!(pool.get(1).unwrap().pose(Fixed::ZERO).1[0] < Fixed::ZERO);
        pool.clear();
        assert!(pool.get(1).is_none());
    }
}
