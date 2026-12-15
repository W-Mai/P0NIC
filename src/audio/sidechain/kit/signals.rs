//! Keep the game's melodies and the timing of the camera beats. Give the
//! notes overlapping bodies and releases, with physical accents on the cuts.
use super::{AudioCue, Sound, foley};
use crate::audio::*;
use mirui::audio::Waveform;

fn melody(s: &mut Sound, cue: &AudioCue, level: f32, horn: bool) {
    let notes = cue.score.notes;
    let top = notes.iter().map(|n| n.velocity).max().unwrap_or(1) as f32;
    for note in notes {
        if note.waveform == Waveform::Noise {
            continue;
        }
        let hz = 440. * 2_f32.powf((f32::from(note.pitch) - 69.) / 12.);
        let at = usize::from(note.start_ticks);
        let tail = f32::from(note.duration_ticks) * 0.45 + 28.;
        let gain = level * f32::from(note.velocity) / top;
        if horn {
            // Two reeds beating together above the low octave.
            s.ring(at, hz * 0.5, gain * 0.69, tail * 1.5);
            s.ring(at + 11, hz * 0.497, gain * 0.49, tail * 1.55);
            s.ring(at, hz, gain * 0.75, tail);
            s.ring(at + 6, hz * 1.012, gain * 0.43, tail);
            s.ring(at, hz * 2., gain * 0.38, tail * 0.84);
            s.ring(at, hz * 3., gain * 0.23, tail * 0.6);
            s.ring(at, hz * 4., gain * 0.14, tail * 0.53);
            s.ring(at + 2, hz * 5.01, gain * 0.13, tail * 0.72);
            s.ring(at + 3, hz * 7., gain * 0.085, tail * 0.6);
        } else {
            // Damped mallet, with the metal overtone dying first.
            s.ring(at, hz, gain, tail);
            s.ring(at + 2, hz * 0.5, gain * 0.35, tail * 0.86);
            s.ring(at, hz * 2.002, gain * 0.25, tail * 0.43);
            s.ring(at, (hz * 3.98).min(8900.), gain * 0.14, 11.);
            s.air(at, 1200., 4900., 0.3, gain * 0.42, 5.);
        }
    }
}

pub(super) fn play(s: &mut Sound, cue: &AudioCue, pitch: f32) -> (f32, f32) {
    let id = cue.id;
    match id {
        STAMP => {
            foley::latch(s, 0, 670., 0.53);
            foley::latch(s, 43, 233., 1.);
            s.air(45, 80., 1600., 0.6, 1.5, 17.);
            s.sweep(43, 240., 79., 6., 1., 32.);
            (0.37, 0.47)
        }
        LOW_HP => {
            for (t, level) in [(0, 1.), (104, 0.65)] {
                s.sweep(t, 176., 64., 9., level, 32.);
                s.sweep(t, 352., 132., 9., level * 0.51, 23.);
                s.air(t, 80., 780., 0.9, level * 0.54, 18.);
            }
            (0.236, 0.42)
        }
        UI_MOVE => {
            foley::latch(s, 0, 874., 0.38);
            s.ring(1, 1318., 0.22, 10.);
            (0.1, 0.2)
        }
        UI_CONFIRM | PAUSE | RESUME | SHOP_ENTER => {
            foley::latch(s, 0, 558., 0.31);
            melody(s, cue, 0.54, false);
            (0.157, 0.55)
        }
        PICKUP | GRAZE_A | GRAZE_B | GRAZE_D | GRAZE_E | GRAZE_G => {
            s.sweep(0, 479. * pitch, 711., 5., 0.33, 13.);
            melody(s, cue, 0.53, false);
            (if id == PICKUP { 0.124 } else { 0.112 }, 0.48)
        }
        MEDAL => {
            s.ring(0, 2643., 0.21, 28.);
            s.ring(12, 3496., 0.14, 42.);
            melody(s, cue, 0.52, false);
            (0.166, 0.89)
        }
        SHOP_BUY | SHOP_SELL => {
            foley::latch(s, 0, 422., 0.44);
            s.ring(4, 3160., 0.14, 35.);
            s.ring(44, 2580., 0.2, 42.);
            melody(s, cue, 0.47, false);
            (0.176, 0.71)
        }
        SHOP_REROLL => {
            for at in [0, 45, 90] {
                foley::latch(s, at, 310. + at as f32 * 2., 0.56);
            }
            s.air(25, 450., 3870., 37., 0.67, 68.);
            melody(s, cue, 0.38, false);
            (0.183, 0.42)
        }
        VAULT_ENTER | CRATE => {
            foley::latch(s, 0, 208., 0.85);
            foley::latch(s, 68, 544., 0.48);
            s.air(48, 165., 1800., 14., 0.85, 47.);
            melody(s, cue, 0.69, false);
            (0.254, 1.05)
        }
        BOSS_SPAWN | BOSS_INTRO | BOSS_INTRO_LOUD => {
            s.sweep(0, 229., 47., 17., 1.68, 172.);
            s.sweep(1, 375., 91., 19., 0.93, 117.);
            s.air(0, 60., 1270., 0.5, 2.1, 70.);
            s.air(57, 55., 460., 97., 1.19, 179.);
            s.ring(16, 65.4, 0.68, 430.);
            s.ring(16, 98.3, 0.51, 342.);
            s.rush(7, 1890., 109., 1.69, 121.);
            s.rush(97, 114., 1387., 0.94, 184.);
            s.sweep(92, 57., 131., 117., 0.36, 245.);
            foley::latch(s, 226, 176., 0.72);
            melody(s, cue, 0.93, true);
            let peak = match id {
                BOSS_INTRO_LOUD => 0.97,
                BOSS_INTRO => 0.34,
                _ => 0.41,
            };
            (peak, 1.33)
        }
        BOSS_PHASE | BOSS_WARN | PHASE_BEAT_2 | PHASE_BEAT_3 => {
            let third = id == PHASE_BEAT_3;
            let beat = if third { 70 } else { 110 };
            for (i, level) in [0.49, 0.72, 1.].into_iter().enumerate() {
                let at = i * beat;
                s.sweep(at, 220., 59., 9., level, 62.);
                s.air(at, 100., 1460., 1., level, 35.);
                if third {
                    foley::latch(s, at, 253., level);
                }
            }
            s.air(0, 290., 2450., 94., 0.44, 210.);
            s.rush(15, 209., 1890., 1.1, 158.);
            s.sweep(0, 48., 97.9, 113., 0.64, 270.);
            s.sweep(0, 96., 196.3, 109., 0.42, 258.);
            melody(s, cue, 0.83, true);
            (0.385, 1.13)
        }
        BOSS_DEATH | BOSS_DEATH_CINE | BOSS_DEATH_CINE_LOUD => {
            foley::blast(s, 0, 0.89, true);
            if id != BOSS_DEATH {
                foley::blast(s, 257, 0.74, false);
                foley::shards(s, 281, 0.81, 1.04);
                s.rush(270, 2110., 63., 1.5, 225.);
                s.ring(350, 65., 0.59, 410.);
                s.ring(350, 99., 0.49, 372.);
                s.ring(355, 155.6, 0.35, 328.);
                s.air(1100, 46., 730., 116., 0.72, 197.);
                s.sweep(1310, 96., 42., 61., 0.66, 137.);
            }
            melody(s, cue, 0.78, true);
            let peak = match id {
                BOSS_DEATH_CINE_LOUD => 0.98,
                BOSS_DEATH_CINE => 0.343,
                _ => 0.49,
            };
            (peak, 1.2)
        }
        PLAYER_DEATH | RESULTS_LOSE => {
            s.sweep(0, 172., 46., 17., 1.05, 246.);
            s.air(0, 75., 1170., 0.5, 1.37, 93.);
            s.ring(0, 110., 0.48, 443.);
            melody(s, cue, 0.64, false);
            (0.355, 1.35)
        }
        ABILITY => {
            s.sweep(0, 143., 620., 57., 0.68, 87.);
            s.air(0, 340., 3800., 6., 1.46, 53.);
            s.sweep(44, 287., 77., 16., 1., 68.);
            melody(s, cue, 0.55, false);
            (0.337, 0.98)
        }
        _ => {
            let horn = matches!(id, WAVE_START | VICTORY);
            if id != HEAL {
                s.sweep(0, 272., 106., 12., 0.53, 69.);
                s.air(0, 360., 3480., 0.5, 0.7, 21.);
            }
            melody(s, cue, 0.7, horn);
            let peak = match id {
                HEAL => 0.195,
                CLEAR | WAVE_START => 0.265,
                _ => 0.295,
            };
            (peak, 1.08)
        }
    }
}
