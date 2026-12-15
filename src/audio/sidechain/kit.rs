//! Shared stereo effects. Sample generation stays off the device thread.
use super::{AudioCue, CueId, voice, voice_rate};
use crate::audio::*;
use dsp::{Chip, Sound};

mod accents;
mod blend;
mod dsp;
mod impact;
mod launch;
mod signals;

pub(super) const RATE: u32 = 24_000;

pub(super) struct Clip {
    pub left: Vec<f32>,
    pub right: Vec<f32>,
}

// E minor pentatonic. Keep rotating the three impact takes once the
// melody reaches its last pitch, instead of wrapping back to the root.
const KILL_NOTES: [u8; 7] = [76, 79, 81, 83, 86, 88, 91];
const CHAIN_MS: u64 = 1_100;

fn shot(id: CueId) -> bool {
    matches!(
        id,
        RANGED_SHOT | BOW | VOLLEY | FLAME | FROST | SPARK | ORB | KEYCAP | BEAM
    )
}

fn hit(id: CueId) -> bool {
    matches!(
        id,
        CONTACT_SOFT | CONTACT_METAL | CONTACT_CRYSTAL | MELEE_HIT | HEAVY_HIT
    )
}

fn is_launch(id: CueId) -> bool {
    shot(id) || matches!(id, SWING | SLASH)
}

pub(super) fn takes(id: CueId) -> usize {
    match id {
        ENEMY_DEATH => KILL_NOTES.len() + 2,
        CONTACT_SOFT | PICKUP => 6,
        _ if is_launch(id) || hit(id) || id == BLAST => 3,
        CRIT | DASH | SHIELD_HIT | BIG_BLAST | WEAKPOINT => 2,
        _ if voice_rate(id).is_some() => 2,
        _ => 1,
    }
}

// Volume variants share the same performance. Both outputs use the audio
// clock, so neither frame rate nor simulation speed changes the phrasing.
pub(super) struct Rotation {
    cursors: [u8; 256],
    last_kill: Option<u64>,
    last_impact: Option<u64>,
    focus_until: u64,
}

impl Rotation {
    pub fn new() -> Self {
        Self {
            cursors: [0; 256],
            last_kill: None,
            last_impact: None,
            focus_until: 0,
        }
    }

    pub fn next(&mut self, cue: CueId, now_ms: u64) -> (usize, usize, f32) {
        let index = usize::from(cue.get() % 256);
        let id = CueId::new(index as u16);
        let cursor = &mut self.cursors[index];
        let mut take = usize::from(*cursor);
        let since =
            |time: Option<u64>| time.and_then(|t| now_ms.checked_sub(t)).unwrap_or(u64::MAX);
        let mut gain = 1.;
        match id {
            WAVE_START | CLEAR | SHOP_ENTER | PLAYER_DEATH | VICTORY | VAULT_ENTER => {
                self.last_kill = None;
                self.last_impact = None;
                self.focus_until = 0;
            }
            ENEMY_DEATH => {
                if since(self.last_kill) >= CHAIN_MS {
                    take = 0;
                }
                self.last_kill = Some(now_ms);
            }
            LEVEL_UP | CRIT | WEAKPOINT => {
                let hold = if id == LEVEL_UP { 180 } else { 60 };
                self.focus_until = self.focus_until.max(now_ms.saturating_add(hold));
            }
            _ if hit(id) => {
                if since(self.last_impact) < 145 {
                    gain *= 0.83;
                }
                self.last_impact = Some(now_ms);
            }
            BLAST | BIG_BLAST => {
                if since(self.last_impact) < 16 {
                    gain *= 0.76;
                }
                self.last_impact = Some(now_ms);
            }
            _ if is_launch(id) && since(self.last_impact) < 75 => gain *= 0.82,
            _ => {}
        }
        // A critical hit or level-up can arrive on the same tick. Preserve
        // its attack without delaying any other voice to look ahead.
        if now_ms < self.focus_until
            && (is_launch(id) || hit(id) || matches!(id, BLAST | BIG_BLAST))
        {
            gain *= 0.78;
        }
        *cursor = if take + 1 < takes(id) {
            (take + 1) as u8
        } else if id == ENEMY_DEATH {
            (KILL_NOTES.len() - 1) as u8
        } else {
            0
        };
        (index, take, gain)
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
    let original = original(cue, take % 3);
    blend::render(cue.id, take, original)
}

fn original(cue: &AudioCue, take: usize) -> Clip {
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
    use crate::audio::sfx::{find_cue, volume_variant};

    #[test]
    fn only_successive_kills_advance_the_phrase_and_the_last_note_holds() {
        let mut r = Rotation::new();
        for (i, expected) in [0, 1, 2, 3, 4, 5, 6, 7, 8, 6, 7].into_iter().enumerate() {
            let time = i as u64 * 1099;
            r.next(CONTACT_SOFT, time);
            let kill = volume_variant(ENEMY_DEATH, i as u16);
            assert_eq!(r.next(kill, time).1, expected);
        }
        // Even a fresh critical hit cannot bridge a gap between kills.
        r.next(CRIT, 12_089);
        assert_eq!(r.next(ENEMY_DEATH, 12_090).1, 0);
        for boundary in [
            CLEAR,
            WAVE_START,
            SHOP_ENTER,
            VAULT_ENTER,
            PLAYER_DEATH,
            VICTORY,
        ] {
            r.next(boundary, 12_100);
            assert_eq!(r.next(ENEMY_DEATH, 12_100).1, 0);
        }
    }

    #[test]
    fn kill_notes_rise_in_the_rendered_mono_signal() {
        // Include the three alternating takes at the top. The sub-octave
        // mallet should not mask the melody when L and R are summed.
        let ms = RATE as usize / 1000;
        let notes = [76, 79, 81, 83, 86, 88, 91];
        for take in 0..takes(ENEMY_DEATH) {
            let c = render(&find_cue(ENEMY_DEATH), take);
            let mono: Vec<_> = c.left[80 * ms..180 * ms]
                .iter()
                .zip(&c.right[80 * ms..180 * ms])
                .map(|(l, r)| l + r)
                .collect();
            let energy: f32 = mono.iter().map(|v| v * v).sum();
            let power = |note| {
                let step = std::f32::consts::TAU * dsp::hz(note) / RATE as f32;
                let (mut x, mut y) = (0., 0.);
                for (i, v) in mono.iter().enumerate() {
                    let (sin, cos) = (i as f32 * step).sin_cos();
                    x += v * cos;
                    y += v * sin;
                }
                x * x + y * y
            };
            let expected = notes[take.min(6)];
            let fundamental = power(expected);
            assert!(
                fundamental > 0.08 * energy * mono.len() as f32,
                "take {take}"
            );
            for other in notes {
                if other != expected {
                    assert!(fundamental > power(other), "take {take}, note {other}");
                }
            }
        }
    }

    #[test]
    fn combat_accents_leave_menu_cues_and_the_duck_duration_intact() {
        for id in [UI_MOVE, UI_CONFIRM, SHOP_BUY, BOSS_WARN, WAVE_START] {
            let cue = find_cue(id);
            let old = original(&cue, 0);
            let new = render(&cue, 0);
            assert_eq!(old.left, new.left);
            assert_eq!(old.right, new.right);
        }
        for id in [PLAYER_HURT, HURT_TANK, SHIELD_HIT, SHIELD_BREAK] {
            let cue = find_cue(id);
            let old = original(&cue, 0);
            let new = render(&cue, 0);
            assert_eq!(old.left.len(), new.left.len());
            assert_ne!(old.left, new.left);
        }
    }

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
