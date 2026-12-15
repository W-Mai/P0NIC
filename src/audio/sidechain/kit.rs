//! Shared stereo one-shots. The two hosts play the same dry attacks and
//! reflections, independent of device rate, effects volume and frame timing.
use super::{AudioCue, CueId, voice, voice_rate};
use crate::audio::*;
use dsp::Sound;

mod dsp;
mod foley;
mod signals;

pub(super) const RATE: u32 = 24_000;

pub(super) struct Clip {
    pub left: Vec<f32>,
    pub right: Vec<f32>,
}

pub(super) fn takes(id: CueId) -> usize {
    match id {
        RANGED_SHOT | SWING | SLASH | BOW | VOLLEY | FLAME | FROST | SPARK | ORB | KEYCAP
        | BEAM | CONTACT_SOFT | CONTACT_METAL | CONTACT_CRYSTAL | HEAVY_HIT | MELEE_HIT
        | ENEMY_DEATH | BLAST | PICKUP => 3,
        CRIT | DASH | SHIELD_HIT | BIG_BLAST | WEAKPOINT => 2,
        _ if voice_rate(id).is_some() => 2,
        _ => 1,
    }
}

// Volume variants share both the audio and the cursor. Never consume sim RNG.
pub(super) struct Rotation([u8; 256]);

impl Rotation {
    pub fn new() -> Self {
        Self([0; 256])
    }

    pub fn next(&mut self, cue: CueId) -> (usize, usize) {
        let id = cue.get() % 256;
        let cursor = &mut self.0[id as usize];
        let take = *cursor;
        *cursor = (take + 1) % takes(CueId::new(id)) as u8;
        (id as usize, usize::from(take))
    }
}

pub(super) fn render(cue: &AudioCue, take: usize) -> Clip {
    let id = cue.id;
    let pitch = [1., 0.941, 1.045][take];
    let seed = 0xcafe4451 ^ (u32::from(id.get()) << 16) ^ (take as u32 * 7919);
    // The original scores mark the length of the gesture. Allow the room
    // to die away after it, except for timed cues (duck, graze, fanfare).
    let release = match id {
        CONTACT_METAL | CONTACT_CRYSTAL | HEAVY_HIT | STAGGER | CRIT | WEAKPOINT => 145,
        RANGED_SHOT | SWING | SLASH | BOW | VOLLEY | FLAME | FROST | SPARK | ORB | KEYCAP
        | BEAM | MELEE_HIT | CONTACT_SOFT | DASH | JUST_DODGE | ENEMY_DEATH => 83,
        LEVEL_UP | CLEAR | VAULT_ENTER | SHOP_ENTER | HEAL | ABILITY | VICTORY | WAVE_START => 120,
        _ => 0,
    };
    let mut s = Sound::new(cue.score.length_ticks + release, seed);
    let (peak, room) = if let Some(rate) = voice_rate(id) {
        // A short physical hit underneath the vowel. The actor changes,
        // but the timing of the pain response is consistent for every hero.
        voice::grunt(&mut s.samples, rate, take);
        s.sweep(0, 390., 82., 5., 0.8, 37.);
        s.air(0, 300., 5200., 0.25, 1.2, 14.);
        (0.55, 0.36)
    } else if let Some(levels) = foley::action(&mut s, id, pitch) {
        levels
    } else {
        signals::play(&mut s, cue, pitch)
    };
    s.finish(peak, room)
}

#[cfg(target_arch = "wasm32")]
pub(super) fn noise() -> Vec<f32> {
    let mut s = Sound::new(480, 743293);
    s.air(0, 320., 8200., 0.1, 0.88, 15000.);
    s.samples
}
