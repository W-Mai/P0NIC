//! The existing score supplies note positions, including rests for the
//! camera cuts. Use short pulse gates for menus and triangle accompaniment
//! for the longer phrases, leaving the music sequencer untouched.
use super::dsp::{Lead, Sound, hz};
use super::{AudioCue, impact};
use crate::audio::*;
use mirui::audio::Waveform;

fn melody(s: &mut Sound, cue: &AudioCue, level: f32) {
    let notes = cue.score.notes;
    let top = f32::from(notes.iter().map(|n| n.velocity).max().unwrap_or(1));
    for note in notes {
        let at = usize::from(note.start_ticks);
        let ms = usize::from(note.duration_ticks);
        let gain = level * f32::from(note.velocity) / top;
        if note.waveform == Waveform::Noise {
            s.noise(
                at,
                ms,
                &[11300., 7820., 4320., 2540., 1070., 620.],
                gain,
                ms as f32 * 0.46,
            );
            continue;
        }
        let root = hz(note.pitch);
        let gate = (ms * 15 / 16).max(1);
        let decay = ms as f32 * 0.58;
        let lead = if note.waveform == Waveform::Square {
            Lead::SQUARE
        } else {
            Lead::QUARTER
        };
        s.lead(at, gate, &[root], gain, decay, lead);
        // A soft lower octave supports high UI notes on small speakers.
        if root >= 190. {
            s.bass(at, gate, &[root * 0.5], gain * 0.48, decay * 1.2);
        }
    }
}

pub(super) fn play(s: &mut Sound, cue: &AudioCue) -> f32 {
    let id = cue.id;
    match id {
        UI_MOVE => {
            s.lead(0, 34, &[1175., 1568.], 0.47, 14., Lead::THIN);
            s.bass(0, 22, &[587., 784.], 0.43, 12.);
            0.105
        }
        UI_CONFIRM | PAUSE | RESUME | SHOP_ENTER => {
            melody(s, cue, 0.54);
            0.14
        }
        PICKUP => {
            s.arp(0, &[88, 95], 23, 0.45, 2.65, Lead::QUARTER);
            s.bass(0, 45, &[988., 660., 554.], 0.47, 25.);
            0.242
        }
        LEVEL_UP => {
            s.arp(
                0,
                &[76, 79, 84, 88, 91, 88, 96],
                60,
                0.45,
                3.5,
                Lead::QUARTER,
            );
            for (i, key) in [48, 55, 60, 64, 67].into_iter().enumerate() {
                s.bass(i * 96, 111, &[hz(key)], 0.37, 89.);
            }
            0.317
        }
        GRAZE_A | GRAZE_B | GRAZE_D | GRAZE_E | GRAZE_G => {
            melody(s, cue, 0.5);
            0.107
        }
        LOW_HP => {
            for (t, level) in [(0, 1.), (104, 0.65)] {
                s.bass(t, 97, &[196., 131., 98., 82., 65., 55.], level, 32.);
                s.lead(
                    t,
                    50,
                    &[392., 262., 196., 165.],
                    level * 0.32,
                    19.,
                    Lead::QUARTER,
                );
            }
            0.221
        }
        STAMP => {
            s.lead(0, 35, &[988., 659., 494.], 0.33, 14., Lead::THIN);
            s.noise(43, 43, &[15700., 7430., 3610., 1370.], 0.73, 13.);
            s.bass(43, 100, &[294., 165., 110., 87., 82.], 1., 39.);
            0.36
        }
        SHOP_BUY | SHOP_SELL | SHOP_REROLL | MEDAL => {
            melody(s, cue, 0.55);
            if id == SHOP_REROLL {
                for at in [0, 45, 90] {
                    s.noise(at, 20, &[8100., 4210., 722.], 0.32, 8.);
                }
            }
            0.163
        }
        VAULT_ENTER | CRATE => {
            s.bass(0, 77, &[131., 110., 82.], 0.8, 41.);
            s.noise(54, 45, &[12400., 6530., 1820.], 0.41, 20.);
            melody(s, cue, 0.62);
            0.254
        }
        BOSS_SPAWN | BOSS_INTRO | BOSS_INTRO_LOUD => {
            impact::blast(s, 0, true);
            melody(s, cue, 0.68);
            match id {
                BOSS_INTRO_LOUD => 0.97,
                BOSS_INTRO => 0.34,
                _ => 0.41,
            }
        }
        BOSS_PHASE | BOSS_WARN | PHASE_BEAT_2 | PHASE_BEAT_3 => {
            let beat = if id == PHASE_BEAT_3 { 70 } else { 110 };
            for (i, level) in [0.49, 0.72, 1.].into_iter().enumerate() {
                s.bass(i * beat, beat, &[262., 175., 131., 98., 65.], level, 51.);
            }
            melody(s, cue, 0.66);
            0.35
        }
        BOSS_DEATH | BOSS_DEATH_CINE | BOSS_DEATH_CINE_LOUD => {
            impact::blast(s, 0, true);
            if id != BOSS_DEATH {
                impact::blast(s, 257, false);
                s.bass(350, 840, &[131., 98., 82., 65., 55.], 0.75, 387.);
                s.noise(1140, 379, &[2710., 1530., 712., 387., 249.], 0.52, 186.);
            }
            melody(s, cue, 0.66);
            match id {
                BOSS_DEATH_CINE_LOUD => 0.98,
                BOSS_DEATH_CINE => 0.343,
                _ => 0.49,
            }
        }
        PLAYER_DEATH | RESULTS_LOSE => {
            s.bass(0, 329, &[196., 123., 98., 73., 55.], 0.82, 121.);
            melody(s, cue, 0.55);
            0.29
        }
        ABILITY => {
            s.arp(0, &[55, 62, 67, 74, 79], 21, 0.47, 3., Lead::THIN);
            s.noise(
                0,
                111,
                &[1810., 4530., 8320., 13800., 6320., 2270.],
                0.5,
                67.,
            );
            melody(s, cue, 0.59);
            0.327
        }
        _ => {
            melody(s, cue, 0.66);
            match id {
                HEAL => 0.182,
                CLEAR | WAVE_START => 0.236,
                _ => 0.256,
            }
        }
    }
}
