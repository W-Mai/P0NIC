//! Shared stereo effects. Sample generation stays off the device thread.
use super::{AudioCue, CueId, voice, voice_rate};
use crate::audio::*;
use dsp::{Chip, Sound};

mod dsp;
mod impact;
mod launch;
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

// The attack describes the player's action. The returning impact describes
// the target. Keep that distinction even when both arrive in the same tick.
fn chip(id: CueId) -> Chip {
    match id {
        CONTACT_SOFT | CONTACT_METAL | CONTACT_CRYSTAL | HEAVY_HIT | MELEE_HIT | CRIT
        | WEAKPOINT | SHIELD_BREAK | SHIELD_HIT | ENEMY_DEATH | BLAST | BIG_BLAST | STAGGER
        | BOSS_SPAWN | BOSS_INTRO | BOSS_INTRO_LOUD | BOSS_DEATH | BOSS_DEATH_CINE
        | BOSS_DEATH_CINE_LOUD => Chip::Arcade,
        _ if voice_rate(id).is_some() => Chip::Arcade,
        _ => Chip::Handheld,
    }
}

pub(super) fn render(cue: &AudioCue, take: usize) -> Clip {
    let id = cue.id;
    // Short scores used to need room for extra reflections. Leave enough
    // space for the last oscillator gate and the short stereo tap.
    let ms = cue.score.length_ticks
        + match id {
            CONTACT_SOFT | SWING | LEVEL_UP => 60,
            WAVE_START => 120,
            _ => 0,
        };
    let chip = chip(id);
    let mut s = Sound::new(ms, id.get(), take, chip);
    let peak = match chip {
        Chip::Handheld => launch::play(&mut s, id),
        Chip::Arcade => match voice_rate(id) {
            Some(rate) => Some(impact::hurt(&mut s, rate, take)),
            None => impact::play(&mut s, id),
        },
    }
    .unwrap_or_else(|| signals::play(&mut s, cue));
    s.finish(peak)
}

// Web music uses a common noise buffer. This is separate from the effects
// oscillators so changing a weapon patch never changes the percussion.
#[cfg(target_arch = "wasm32")]
pub(super) fn noise() -> Vec<f32> {
    use std::f32::consts::TAU;
    let pole = |hz: f32| 1. - (-TAU * hz / RATE as f32).exp();
    let (lo, hi) = (pole(320.), pole(8200.));
    let (mut bass, mut sample, mut attack) = (0., 0., 1.);
    let mut level = 0.88 / hi.sqrt();
    const MS: f32 = RATE as f32 / 1000.;
    let (fade, fall) = ((-1_f32 / (0.1 * MS)).exp(), (-1_f32 / (15000. * MS)).exp());
    let mut seed = 743293_u32;
    let mut noise = vec![0.; RATE as usize * 480 / 1000];
    for v in &mut noise {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        sample += hi * (seed as i32 as f32 / 2147483648. - sample);
        bass += lo * (sample - bass);
        *v = (sample - bass) * level * (1. - attack);
        level *= fall;
        attack *= fade;
    }
    noise
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::sfx::find_cue;

    #[test]
    fn launch_and_feedback_keep_their_own_instruments() {
        for id in [
            RANGED_SHOT,
            VOLLEY,
            BOW,
            FROST,
            SWING,
            SLASH,
            UI_MOVE,
            SHOP_BUY,
            PICKUP,
            LEVEL_UP,
            BOSS_WARN,
        ] {
            assert_eq!(chip(id), Chip::Handheld, "{id:?}");
        }
        for id in [
            MELEE_HIT,
            CONTACT_SOFT,
            CONTACT_METAL,
            CONTACT_CRYSTAL,
            BLAST,
            CRIT,
            SHIELD_HIT,
            SHIELD_BREAK,
            HURT_TANK,
            PLAYER_HURT,
        ] {
            assert_eq!(chip(id), Chip::Arcade, "{id:?}");
        }
    }

    #[test]
    fn rapid_fire_has_discrete_descending_pitches() {
        let clip = render(&find_cue(RANGED_SHOT), 0);
        // Compare successive pitch steps on the rendered waveform. Skipping
        // a step would compare the fundamental with its own octave.
        let power = |start: usize, hz: f32| {
            let ms = RATE as usize / 1000;
            let mut x = 0.;
            let mut y = 0.;
            for (i, &v) in clip.left[start * ms..(start + 10) * ms].iter().enumerate() {
                let angle = std::f32::consts::TAU * hz * i as f32 / RATE as f32;
                x += angle.cos() * v;
                y += angle.sin() * v;
            }
            x * x + y * y
        };
        for (start, pitch, other) in [
            (1, 1568., 1175.),
            (14, 1175., 1568.),
            (27, 831., 1175.),
            (40, 587., 831.),
            (53, 415., 587.),
            (66, 293., 415.),
        ] {
            assert!(
                power(start, pitch) > 4. * power(start, other),
                "shot at {start} ms"
            );
        }
    }

    #[test]
    fn hard_surfaces_keep_a_brighter_attack_than_soft_targets_in_mono() {
        let brightness = |id| {
            let c = render(&find_cue(id), 0);
            let (mut high, mut total, mut last) = (0., 0., 0.);
            for (a, b) in c.left.iter().zip(&c.right).take(RATE as usize / 25) {
                let v = a + b;
                high += (v - last) * (v - last);
                total += v * v;
                last = v;
            }
            high / total
        };
        let soft = brightness(CONTACT_SOFT);
        for id in [CONTACT_METAL, CONTACT_CRYSTAL] {
            assert!(brightness(id) > 1.5 * soft, "{id:?}");
        }
    }
}
