//! Offline checks for the cue bank, the music and the director. The tests
//! render the real mixer to PCM and measure it.

use std::cell::RefCell;
use std::convert::Infallible;
use std::f64::consts::PI;
use std::rc::Rc;

use mirui::app::plugins::AudioPlugin;
use mirui::audio::{AudioBank, AudioCommand, AudioMixer, AudioSink, Score, Waveform};
use mirui::types::Fixed;

use super::director::{self, Scene, layers, results_cue, scene_of};
use super::music::{
    BATTLE_CHORDS, BATTLE_SCALE, BOSS_CHORDS, BOSS_SCALE, MENU_CHORDS, MENU_SCALE, SHOP_CHORDS,
    SHOP_SCALE, loop_of,
};
use super::score::{Chord, END_GUARD};
use super::*;
use crate::data::{EnemyId, ItemId, WAVE_COUNT, WeaponId};
use crate::model::{CUE_SLOTS, Screen, fixed};
use crate::sim::{Phase, PickupKind, SimEvent};

const RATE: u32 = 22_050;
const FFT: usize = 4096;

fn mixer() -> AudioMixer<8> {
    AudioMixer::<8>::new(synth_bank(), RATE).expect("sample rate")
}

fn play(mixer: &mut AudioMixer<8>, cue: CueId, gain: u8) {
    mixer
        .apply(AudioCommand::Play { cue, gain })
        .expect("cue is in the bank");
}

fn score_of(cue: CueId) -> &'static Score {
    &synth_bank().cue(cue).expect("cue is in the bank").score
}

fn samples(score: &Score) -> usize {
    (u64::from(score.length_ticks) * u64::from(RATE) / u64::from(score.ticks_per_second)) as usize
}

/// Renders one cue alone for two of its lengths. The second half is the tail
/// of an effect, or the second pass of a loop.
fn render(cue: CueId, gain: u8) -> Vec<i16> {
    let mut mixer = mixer();
    play(&mut mixer, cue, gain);
    let mut pcm = vec![0_i16; samples(score_of(cue)) * 2];
    mixer.render_mono(&mut pcm);
    pcm
}

/// One length of a cue: the whole of an effect, one pass of a loop.
fn first_pass(cue: CueId) -> Vec<i16> {
    let pcm = render(cue, u8::MAX);
    pcm[..samples(score_of(cue))].to_vec()
}

/// Renders the looping parts of a scene started together, for two loops.
fn render_scene(scene: Scene) -> Vec<i16> {
    let parts = layers(scene);
    let mut mixer = mixer();
    for part in parts {
        play(&mut mixer, part.cue, part.gain);
    }
    let mut pcm = vec![0_i16; samples(score_of(parts[0].cue)) * 2];
    mixer.render_mono(&mut pcm);
    pcm
}

fn peak(pcm: &[i16]) -> i32 {
    pcm.iter()
        .map(|sample| i32::from(*sample).abs())
        .max()
        .unwrap_or(0)
}

/// The start of the window of `len` samples with the most energy.
fn loudest_start(pcm: &[i16], len: usize) -> usize {
    if pcm.len() <= len {
        return 0;
    }
    let mut sum = 0.0_f64;
    let mut best = (0.0_f64, 0);
    for index in 0..pcm.len() {
        let value = f64::from(pcm[index]);
        sum += value * value;
        if index >= len {
            let old = f64::from(pcm[index - len]);
            sum -= old * old;
        }
        if index + 1 >= len && sum > best.0 {
            best = (sum, index + 1 - len);
        }
    }
    best.1
}

fn fft(re: &mut [f64], im: &mut [f64]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let angle = -2.0 * PI / len as f64;
        let (wr, wi) = (angle.cos(), angle.sin());
        for start in (0..n).step_by(len) {
            let (mut cr, mut ci) = (1.0, 0.0);
            for k in 0..len / 2 {
                let (ur, ui) = (re[start + k], im[start + k]);
                let (xr, xi) = (re[start + k + len / 2], im[start + k + len / 2]);
                let (vr, vi) = (xr * cr - xi * ci, xr * ci + xi * cr);
                re[start + k] = ur + vr;
                im[start + k] = ui + vi;
                re[start + k + len / 2] = ur - vr;
                im[start + k + len / 2] = ui - vi;
                let next = cr * wr - ci * wi;
                ci = cr * wi + ci * wr;
                cr = next;
            }
        }
        len <<= 1;
    }
}

/// Power spectrum of the loudest `FFT` samples, Hann windowed. The sound is
/// padded first, so a short sound sits in the middle of the window instead of
/// on its taper.
fn spectrum(pcm: &[i16]) -> Vec<f64> {
    let mut padded = vec![0_i16; FFT / 2];
    padded.extend_from_slice(pcm);
    padded.resize(pcm.len() + FFT, 0);
    let start = loudest_start(&padded, FFT);
    let mut re = vec![0.0_f64; FFT];
    let mut im = vec![0.0_f64; FFT];
    for (index, slot) in re.iter_mut().enumerate() {
        let sample = padded[start + index];
        let window = 0.5 - 0.5 * (2.0 * PI * index as f64 / FFT as f64).cos();
        *slot = f64::from(sample) * window;
    }
    fft(&mut re, &mut im);
    (0..FFT / 2)
        .map(|k| re[k] * re[k] + im[k] * im[k])
        .collect()
}

/// The mean frequency of a sound's spectrum, weighted by magnitude.
fn centroid(pcm: &[i16]) -> f64 {
    let power = spectrum(pcm);
    let hz = f64::from(RATE) / FFT as f64;
    let (mut weighted, mut total) = (0.0, 0.0);
    for (k, p) in power.iter().enumerate() {
        weighted += k as f64 * hz * p.sqrt();
        total += p.sqrt();
    }
    weighted / total
}

/// Share of a sound's energy that lies below `hz`.
fn energy_below(pcm: &[i16], hz: f64) -> f64 {
    let power = spectrum(pcm);
    let split = (hz / (f64::from(RATE) / FFT as f64)) as usize;
    let total: f64 = power.iter().sum();
    power[..split.min(power.len())].iter().sum::<f64>() / total
}

/// The A-weighted level of the loudest 93 ms of a sound, in decibels relative
/// to a full scale sine. Each frame is Hann windowed and the sound is padded,
/// so a short sound sits in the middle of a frame instead of on its taper.
fn dba(pcm: &[i16]) -> f64 {
    const FRAME: usize = 2048;
    let hz = f64::from(RATE) / FRAME as f64;
    let weight: Vec<f64> = (0..FRAME / 2)
        .map(|k| {
            let f2 = (k as f64 * hz).powi(2);
            let ra = 12_194.0_f64.powi(2) * f2 * f2
                / ((f2 + 20.6_f64.powi(2))
                    * (f2 + 107.7_f64.powi(2)).sqrt()
                    * (f2 + 737.9_f64.powi(2)).sqrt()
                    * (f2 + 12_194.0_f64.powi(2)));
            ra * ra * 1.585
        })
        .collect();
    let mut padded = vec![0.0_f64; FRAME / 2];
    padded.extend(pcm.iter().map(|sample| f64::from(*sample)));
    padded.resize(pcm.len() + FRAME, 0.0);
    let hop = if pcm.len() > 8 * FRAME {
        FRAME
    } else {
        FRAME / 4
    };
    let mut best = 0.0_f64;
    let mut start = 0;
    while start + FRAME <= padded.len() {
        let mut re = vec![0.0_f64; FRAME];
        let mut im = vec![0.0_f64; FRAME];
        for (index, slot) in re.iter_mut().enumerate() {
            *slot = padded[start + index]
                * (0.5 - 0.5 * (2.0 * PI * index as f64 / FRAME as f64).cos());
        }
        fft(&mut re, &mut im);
        let weighted: f64 = (1..FRAME / 2)
            .map(|k| (re[k] * re[k] + im[k] * im[k]) * weight[k])
            .sum();
        best = best.max(2.0 * weighted / (FRAME as f64 * FRAME as f64));
        start += hop;
    }
    10.0 * (best / 32_767.0_f64.powi(2)).log10()
}

fn level(cue: CueId) -> f64 {
    dba(&first_pass(cue))
}

fn effects() -> impl Iterator<Item = &'static AudioCue> {
    synth_bank().cues().iter().filter(|cue| !cue.score.looping)
}

fn loops() -> impl Iterator<Item = &'static AudioCue> {
    synth_bank().cues().iter().filter(|cue| cue.score.looping)
}

fn notes_of(cue: CueId) -> &'static [mirui::audio::NoteEvent] {
    score_of(cue).notes
}

#[test]
fn the_legacy_bank_is_the_original_eighteen() {
    let legacy = audio_bank();
    assert_eq!(legacy.cues().len(), 18);
    for (index, cue) in legacy.cues().iter().enumerate() {
        assert_eq!(cue.id.get(), index as u16 + 1);
        let full = synth_bank().cue(cue.id).expect("the full bank holds it");
        assert_eq!(cue.score.length_ticks, full.score.length_ticks);
        assert_eq!(cue.score.looping, full.score.looping);
        assert!(
            std::ptr::eq(cue.score.notes, full.score.notes),
            "{:?} is a different line in the two banks",
            cue.id
        );
    }
}

#[test]
fn the_full_bank_holds_playable_monophonic_scores() {
    let bank = synth_bank();
    assert_eq!(bank.cues().len(), 43);
    let mut ids: Vec<u16> = bank.cues().iter().map(|cue| cue.id.get()).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), 43, "two cues share an id");
    for cue in bank.cues() {
        let score = &cue.score;
        assert!(score.ticks_per_second > 0 && score.length_ticks > 0);
        assert!(!score.notes.is_empty(), "{:?} has no notes", cue.id);
        let mut end = 0;
        for note in score.notes {
            assert!(note.duration_ticks > 0, "{:?} has an empty note", cue.id);
            assert!(
                note.start_ticks >= end,
                "{:?} overlaps its previous note",
                cue.id
            );
            assert!(
                note.start_ticks + note.duration_ticks <= score.length_ticks,
                "{:?} plays past its end",
                cue.id
            );
            assert!(note.pitch <= 127 && note.velocity > 0 && note.velocity <= 127);
            end = note.start_ticks + note.duration_ticks;
        }
    }
}

#[test]
fn every_cue_renders_and_then_stops_or_loops() {
    for cue in synth_bank().cues() {
        let score = &cue.score;
        let mut mixer = mixer();
        play(&mut mixer, cue.id, u8::MAX);
        let mut pcm = vec![0_i16; samples(score)];
        mixer.render_mono(&mut pcm);
        assert!(
            peak(&pcm) > 500,
            "{:?} renders (near) silence: {}",
            cue.id,
            peak(&pcm)
        );
        // A loop holds its voice; some parts start with a rest, so the tail
        // has to be long enough to reach the first note of the next pass.
        let mut tail = vec![0_i16; RATE as usize];
        mixer.render_mono(&mut tail);
        if score.looping {
            assert_eq!(
                mixer.active_voice_count(),
                1,
                "{:?} stopped instead of looping",
                cue.id
            );
        } else {
            assert!(
                tail.iter().all(|sample| *sample == 0),
                "{:?} outlives its score",
                cue.id
            );
            assert_eq!(mixer.active_voice_count(), 0);
        }
    }
}

#[test]
fn effects_keep_headroom_and_layer_their_timbres() {
    let mut count = 0;
    for cue in effects() {
        count += 1;
        let level = peak(&first_pass(cue.id));
        assert!(
            (1_500..12_000).contains(&level),
            "{:?} peaks at {level}",
            cue.id
        );
        let waveforms: Vec<Waveform> = cue.score.notes.iter().map(|note| note.waveform).collect();
        let mut distinct = waveforms.clone();
        distinct.sort_by_key(|waveform| format!("{waveform:?}"));
        distinct.dedup();
        assert!(
            distinct.len() >= 2,
            "{:?} is a single timbre: {waveforms:?}",
            cue.id
        );
    }
    assert_eq!(count, 25);
}

#[test]
fn the_loudness_order_follows_the_mix() {
    let hit = level(MELEE_HIT);
    let kill = level(ENEMY_DEATH);
    // The big moments sit on top.
    assert!(level(BOSS_DEATH) > hit + 1.5, "the boss death should lead");
    assert!(level(CRIT) > hit, "a critical hit should ring over a hit");
    assert!(
        level(PLAYER_HURT) > hit - 1.5,
        "the player's wound must not hide under a hit"
    );
    // Ordinary combat stays above the frequent cues and the menus.
    for quiet in [
        PICKUP,
        SHOP_BUY,
        SHOP_SELL,
        SHOP_REROLL,
        UI_MOVE,
        UI_CONFIRM,
    ] {
        assert!(
            hit > level(quiet) + 2.0,
            "{quiet:?} at {:.1} dBA is too close to a hit at {hit:.1}",
            level(quiet)
        );
        assert!(
            kill > level(quiet) + 1.5,
            "{quiet:?} at {:.1} dBA is too close to a kill at {kill:.1}",
            level(quiet)
        );
    }
    // A graze is a light sparkle under a hit.
    for cue in GRAZE_CUES {
        assert!(
            hit > level(cue) + 2.0,
            "{cue:?} at {:.1} dBA is too close to a hit at {hit:.1}",
            level(cue)
        );
    }
    // The achievement phrase stands with the rewards, above the frequent cues.
    let achievement = level(ACHIEVEMENT);
    assert!(
        achievement > level(PICKUP) + 2.0 && achievement > level(SHOP_BUY) + 1.5,
        "the achievement at {achievement:.1} dBA does not stand out"
    );
    // The cursor tick is the quietest thing in the game.
    for cue in effects() {
        if cue.id != UI_MOVE {
            assert!(
                level(cue.id) > level(UI_MOVE),
                "{:?} is quieter than the cursor tick",
                cue.id
            );
        }
    }
}

#[test]
fn the_music_sits_under_the_effects() {
    let hit = level(MELEE_HIT);
    for scene in [Scene::Menu, Scene::Battle, Scene::Boss, Scene::Shop] {
        let pcm = render_scene(scene);
        let music = dba(&pcm[..pcm.len() / 2]);
        assert!(
            music < hit - 5.0,
            "{scene:?} at {music:.1} dBA crowds a hit at {hit:.1}"
        );
        assert!(
            music > hit - 14.0,
            "{scene:?} at {music:.1} dBA is buried under a hit at {hit:.1}"
        );
        // Well under the mixer's 12,000 knee, so the music is never compressed.
        assert!(peak(&pcm) < 8_000, "{scene:?} peaks at {}", peak(&pcm));
    }
}

#[test]
fn a_scene_is_the_sum_of_its_parts() {
    for scene in [Scene::Menu, Scene::Battle, Scene::Boss, Scene::Shop] {
        let parts = layers(scene);
        let length = samples(score_of(parts[0].cue));
        let mixed = render_scene(scene);
        let mut sum = vec![0_i32; length];
        for part in parts {
            let alone = render(part.cue, part.gain);
            for (slot, sample) in sum.iter_mut().zip(&alone[..length]) {
                *slot += i32::from(*sample);
            }
        }
        // Below the knee the mixer is linear, so a scene that plays in step is
        // the sum of its parts, down to the rounding of each voice.
        for (index, (mixed, sum)) in mixed[..length].iter().zip(&sum).enumerate() {
            assert!(
                (i32::from(*mixed) - *sum).abs() <= parts.len() as i32,
                "{scene:?} drifts from its parts at sample {index}: {mixed} against {sum}"
            );
        }
    }
}

#[test]
fn loops_are_whole_beats_and_end_before_they_wrap() {
    let mut checked = 0;
    for cue in loops() {
        let score = &cue.score;
        // The achievement phrase loops too, but it is no scene's music and
        // has its own test.
        let Some((length, beat)) = loop_of(cue.id.get()) else {
            continue;
        };
        assert_eq!(score.length_ticks, length);
        assert_eq!(length % beat, 0, "{:?} is not whole beats", cue.id);
        for rate in [22_050_u32, 44_100, 48_000] {
            assert_eq!(
                u64::from(length) * u64::from(rate) % u64::from(score.ticks_per_second),
                0,
                "{:?} is not a whole number of samples at {rate} Hz",
                cue.id
            );
        }
        for note in score.notes {
            assert!(
                note.start_ticks + note.duration_ticks <= length - END_GUARD,
                "{:?} rings into the loop point",
                cue.id
            );
        }
        checked += 1;
    }
    assert_eq!(checked, 17);
}

#[test]
fn loops_repeat_without_a_seam() {
    let mut checked = 0;
    for cue in loops() {
        let length = samples(&cue.score);
        let pcm = render(cue.id, u8::MAX);
        let (first, second) = pcm.split_at(length);
        // The mixer's noise generator runs on from one pass to the next, so
        // only the parts without noise repeat sample for sample.
        let no_noise = cue
            .score
            .notes
            .iter()
            .all(|note| note.waveform != Waveform::Noise);
        if no_noise {
            assert_eq!(first, second, "{:?} changes on its second pass", cue.id);
        }
        // Silence on both sides of the loop point: the last release has
        // finished and the first attack starts from zero.
        let quiet = RATE as usize / 500;
        assert!(
            peak(&first[length - quiet..]) < 200,
            "{:?} is still sounding at the loop point",
            cue.id
        );
        assert!(
            peak(&second[..4]) < 200,
            "{:?} starts its second pass with a jump",
            cue.id
        );
        checked += 1;
    }
    assert_eq!(checked, 18);
}

#[test]
fn the_mixer_keeps_the_music_when_effects_pile_up() {
    let parts = layers(Scene::Battle);
    let length = samples(score_of(parts[0].cue));
    let mut mixer = mixer();
    for part in parts {
        play(&mut mixer, part.cue, part.gain);
    }
    // Twelve effects in one frame, four times what the step system allows.
    let burst = [
        MELEE_HIT,
        RANGED_SHOT,
        ENEMY_DEATH,
        CRIT,
        PICKUP,
        PLAYER_HURT,
        MELEE_HIT,
        RANGED_SHOT,
        ENEMY_DEATH,
        CRIT,
        PICKUP,
        PLAYER_HURT,
    ];
    for cue in burst {
        play(&mut mixer, cue, u8::MAX);
    }
    assert_eq!(mixer.active_voice_count(), 8, "the mixer caps its voices");
    let mut pcm = vec![0_i16; length];
    mixer.render_mono(&mut pcm);
    assert!(peak(&pcm) < 32_767, "the pile-up clips at {}", peak(&pcm));
    // Once the effects are over, the four loops are still there and still in
    // step with a scene that never had to share its voices.
    let alone = render_scene(Scene::Battle);
    let settled = RATE as usize;
    for index in settled..length {
        assert!(
            (i32::from(pcm[index]) - i32::from(alone[index])).abs() <= parts.len() as i32,
            "the music lost a voice at sample {index}"
        );
    }
}

#[test]
fn the_harmony_holds() {
    // The parts built from the chord tables only play chord tones.
    let chord_parts: [(CueId, &[Chord]); 7] = [
        (MUSIC, &MENU_CHORDS),
        (MENU_PAD, &MENU_CHORDS),
        (MENU_BASS, &MENU_CHORDS),
        (BATTLE_BASS, &BATTLE_CHORDS),
        (BATTLE_ARP, &BATTLE_CHORDS),
        (BOSS_ARP, &BOSS_CHORDS),
        (SHOP_ARP, &SHOP_CHORDS),
    ];
    for (cue, chords) in chord_parts {
        let score = score_of(cue);
        let bar = score.length_ticks / chords.len() as u16;
        for note in score.notes {
            let chord = chords[(note.start_ticks / bar) as usize];
            let classes = [
                chord.bass % 12,
                chord.tones[0] % 12,
                chord.tones[1] % 12,
                chord.tones[2] % 12,
                chord.tones[3] % 12,
            ];
            assert!(
                classes.contains(&(note.pitch % 12)),
                "{cue:?} plays {} over a chord of {classes:?}",
                note.pitch
            );
        }
    }
    // The melodies and the walking bass stay in the scene's scale. The boss
    // bass may lean a semitone above its root: that is the tension.
    let scale_parts: [(CueId, &[u8]); 6] = [
        (MENU_LEAD, &MENU_SCALE),
        (BATTLE_LEAD, &BATTLE_SCALE),
        (BOSS_LEAD, &BOSS_SCALE),
        (SHOP_LEAD, &SHOP_SCALE),
        (SHOP_BASS, &SHOP_SCALE),
        (BOSS_BASS, &BOSS_SCALE),
    ];
    for (cue, scale) in scale_parts {
        for note in notes_of(cue) {
            let class = note.pitch % 12;
            assert!(
                scale.contains(&class)
                    || (cue == BOSS_BASS && scale.contains(&((class + 11) % 12))),
                "{cue:?} plays {} outside its scale",
                note.pitch
            );
        }
    }
}

#[test]
fn the_timbres_sit_where_they_should() {
    // A melee hit is a low thump under a bright crunch.
    let hit = first_pass(MELEE_HIT);
    assert!(energy_below(&hit, 250.0) > 0.3);
    assert!(centroid(&hit) > 2_000.0);
    // Shots, coins and chimes live above the low end.
    for cue in [RANGED_SHOT, SHOP_BUY, SHOP_SELL, CRIT, PICKUP, UI_CONFIRM] {
        assert!(
            energy_below(&first_pass(cue), 250.0) < 0.1,
            "{cue:?} is too low"
        );
    }
    // The boss and the player's wounds are low and heavy.
    for cue in [BOSS_SPAWN, BOSS_DEATH, PLAYER_HURT] {
        assert!(
            energy_below(&first_pass(cue), 250.0) > 0.6,
            "{cue:?} is too thin"
        );
    }
    // In the music the bass parts own the low end and the leads stay out of it.
    for cue in [MENU_BASS, BATTLE_BASS, SHOP_BASS] {
        assert!(
            energy_below(&first_pass(cue), 250.0) > 0.9,
            "{cue:?} is not a bass"
        );
    }
    for cue in [
        MENU_LEAD,
        BATTLE_LEAD,
        BOSS_LEAD,
        SHOP_LEAD,
        BATTLE_ARP,
        BOSS_ARP,
        SHOP_ARP,
    ] {
        assert!(
            energy_below(&first_pass(cue), 250.0) < 0.1,
            "{cue:?} crowds the bass"
        );
    }
}

#[test]
fn events_map_to_the_cues_they_should() {
    let zero: Fixed = fixed(0.0_f32);
    let cases: Vec<(SimEvent, Option<CueId>)> = vec![
        (SimEvent::WaveStarted { wave: 1 }, Some(WAVE_START)),
        (SimEvent::WaveCleared { wave: WAVE_COUNT }, Some(VICTORY)),
        (
            SimEvent::WaveCleared {
                wave: WAVE_COUNT - 1,
            },
            None,
        ),
        (
            SimEvent::EnemySpawned {
                uid: 1,
                kind: EnemyId::Chaser,
                x: zero,
                y: zero,
            },
            None,
        ),
        (
            SimEvent::EnemyHit {
                uid: 1,
                x: zero,
                y: zero,
                amount: zero,
                crit: false,
                weapon: Some(WeaponId::ShortClub),
            },
            None,
        ),
        (
            SimEvent::EnemyHit {
                uid: 1,
                x: zero,
                y: zero,
                amount: zero,
                crit: true,
                weapon: Some(WeaponId::ShortClub),
            },
            Some(CRIT),
        ),
        (
            SimEvent::EnemyKilled {
                uid: 1,
                kind: EnemyId::Chaser,
                x: zero,
                y: zero,
                boss: false,
            },
            Some(ENEMY_DEATH),
        ),
        (
            SimEvent::EnemyKilled {
                uid: 2,
                kind: EnemyId::Butcher,
                x: zero,
                y: zero,
                boss: true,
            },
            Some(BOSS_DEATH),
        ),
        (
            SimEvent::PlayerHit {
                amount: zero,
                x: zero,
                y: zero,
            },
            Some(PLAYER_HURT),
        ),
        (SimEvent::PlayerDodged { x: zero, y: zero }, None),
        (SimEvent::PlayerHealed { amount: zero }, None),
        (SimEvent::PlayerDied, Some(PLAYER_DEATH)),
        (SimEvent::PlayerRevived, None),
        (
            SimEvent::MeleeSwing {
                slot: 0,
                weapon: WeaponId::ShortClub,
                x: zero,
                y: zero,
                aim: zero,
                arc: zero,
                thrust: false,
            },
            Some(MELEE_HIT),
        ),
        (
            SimEvent::ShotFired {
                slot: 0,
                weapon: WeaponId::Missile,
                x: zero,
                y: zero,
                aim: zero,
            },
            Some(RANGED_SHOT),
        ),
        (SimEvent::EnemyShot { x: zero, y: zero }, None),
        (
            SimEvent::Explosion {
                x: zero,
                y: zero,
                radius: zero,
            },
            None,
        ),
        (
            SimEvent::Pickup {
                kind: PickupKind::Material,
                x: zero,
                y: zero,
                value: 1,
            },
            Some(PICKUP),
        ),
        (SimEvent::LevelUp { level: 2 }, Some(LEVEL_UP)),
        (
            SimEvent::BossSpawned {
                kind: EnemyId::Butcher,
            },
            Some(BOSS_SPAWN),
        ),
        (
            SimEvent::BossPhase {
                kind: EnemyId::Butcher,
                phase: 1,
            },
            None,
        ),
        (SimEvent::ShopBought { offer: 0 }, Some(SHOP_BUY)),
        (SimEvent::ShopSold, Some(SHOP_SELL)),
        (SimEvent::ShopRerolled, Some(SHOP_REROLL)),
        (
            SimEvent::WeaponMerged {
                weapon: WeaponId::ShortClub,
                tier: 1,
            },
            None,
        ),
        (
            SimEvent::CrateOpened {
                item: ItemId::LifeStone,
                tier: 1,
            },
            None,
        ),
        (
            SimEvent::StatusApplied {
                uid: 1,
                burn: true,
                chill: false,
            },
            None,
        ),
        (
            SimEvent::Chain {
                x0: zero,
                y0: zero,
                x1: zero,
                y1: zero,
            },
            None,
        ),
        (SimEvent::AchievementUnlocked { id: 3 }, Some(ACHIEVEMENT)),
    ];
    for (event, expected) in &cases {
        assert_eq!(cue_for(event), *expected, "{event:?}");
        if let Some(cue) = expected {
            assert!(synth_bank().cue(*cue).is_some(), "{cue:?}");
        }
    }
    // A graze goes through the gate: the first one of a fresh gate passes.
    let graze = SimEvent::Graze { x: zero, y: zero };
    assert!(cue_at(&graze, 1_000).is_some_and(|cue| GRAZE_CUES.contains(&cue)));
}

#[test]
fn scenes_and_layers_add_up() {
    use Scene::{Battle, Boss, Menu, Results, Shop};
    assert_eq!(scene_of(Screen::Title, Phase::Arena, false), Menu);
    assert_eq!(scene_of(Screen::CharSelect, Phase::Arena, false), Menu);
    assert_eq!(scene_of(Screen::WeaponSelect, Phase::Arena, false), Menu);
    assert_eq!(scene_of(Screen::Arena, Phase::Arena, false), Battle);
    assert_eq!(scene_of(Screen::Arena, Phase::LevelUp, false), Battle);
    assert_eq!(scene_of(Screen::Arena, Phase::Arena, true), Boss);
    assert_eq!(scene_of(Screen::Arena, Phase::LevelUp, true), Boss);
    assert_eq!(scene_of(Screen::Arena, Phase::Shop, true), Shop);
    assert_eq!(scene_of(Screen::Arena, Phase::Victory, false), Results);
    assert_eq!(scene_of(Screen::Arena, Phase::Defeat, false), Results);
    assert_eq!(scene_of(Screen::Results, Phase::Arena, false), Results);
    assert_eq!(results_cue(Some(true)), Some(RESULTS_WIN));
    assert_eq!(results_cue(Some(false)), Some(RESULTS_LOSE));
    assert_eq!(results_cue(None), None);
    assert!(layers(Results).is_empty());
    let mut parts = 0;
    for scene in [Menu, Battle, Boss, Shop] {
        let layers = layers(scene);
        assert!(
            (1..=5).contains(&layers.len()),
            "{scene:?} leaves the mixer fewer than three voices for effects"
        );
        for part in layers {
            assert!(score_of(part.cue).looping, "{:?} does not loop", part.cue);
            assert!(
                (40..=100).contains(&part.gain),
                "{:?} plays at {}",
                part.cue,
                part.gain
            );
            assert!(loop_of(part.cue.get()).is_some());
            parts += 1;
        }
    }
    assert_eq!(parts, 17);
}

/// Records the commands the audio plugin forwards.
#[derive(Clone, Default)]
struct Trace(Rc<RefCell<Vec<AudioCommand>>>);

impl AudioSink for Trace {
    type Error = Infallible;

    fn start(&mut self, _bank: &'static AudioBank) -> Result<(), Self::Error> {
        Ok(())
    }

    fn submit(&mut self, command: AudioCommand) -> Result<(), Self::Error> {
        self.0.borrow_mut().push(command);
        Ok(())
    }
}

fn cue_ids(commands: &[AudioCommand], playing: bool) -> Vec<CueId> {
    commands
        .iter()
        .filter_map(|command| match command {
            AudioCommand::Play { cue, .. } if playing => Some(*cue),
            AudioCommand::Stop { cue } if !playing => Some(*cue),
            _ => None,
        })
        .collect()
}

#[test]
fn the_director_swaps_the_layers_when_the_scene_changes() {
    let trace = Trace::default();
    let mut app = App::headless(400, 225);
    let game = crate::install(&mut app);
    director::attach(&game);
    app.add_plugin(AudioPlugin::new(trace.clone(), synth_bank()));
    let audio = app.audio().expect("the plugin installs a handle");

    // The title keeps the menu layers that install started.
    director::follow(&game, &audio);
    app.tick();
    assert!(trace.0.borrow().is_empty());

    // Into the arena: the menu stops and the battle starts.
    trace.0.borrow_mut().clear();
    game.update(|state| state.start_run());
    director::follow(&game, &audio);
    app.tick();
    {
        let commands = trace.0.borrow();
        assert_eq!(
            cue_ids(&commands, false),
            layers(Scene::Menu)
                .iter()
                .map(|part| part.cue)
                .collect::<Vec<_>>()
        );
        let started = cue_ids(&commands, true);
        for part in layers(Scene::Battle) {
            assert!(started.contains(&part.cue), "{:?} did not start", part.cue);
        }
        assert!(
            !started.contains(&MUSIC),
            "the menu arpeggio is still playing"
        );
    }

    // The shop.
    trace.0.borrow_mut().clear();
    game.update(|state| state.hud.phase = Phase::Shop);
    director::follow(&game, &audio);
    app.tick();
    {
        let commands = trace.0.borrow();
        assert_eq!(
            cue_ids(&commands, false),
            layers(Scene::Battle)
                .iter()
                .map(|part| part.cue)
                .collect::<Vec<_>>()
        );
        assert_eq!(
            cue_ids(&commands, true),
            layers(Scene::Shop)
                .iter()
                .map(|part| part.cue)
                .collect::<Vec<_>>()
        );
    }

    // A boss walks in.
    trace.0.borrow_mut().clear();
    game.update(|state| {
        state.hud.phase = Phase::Arena;
        state.hud.boss_name = Some(EnemyId::Butcher);
        state.hud.boss_hp_pct = 100;
    });
    director::follow(&game, &audio);
    app.tick();
    {
        let commands = trace.0.borrow();
        assert_eq!(
            cue_ids(&commands, false),
            layers(Scene::Shop)
                .iter()
                .map(|part| part.cue)
                .collect::<Vec<_>>()
        );
        assert_eq!(
            cue_ids(&commands, true),
            layers(Scene::Boss)
                .iter()
                .map(|part| part.cue)
                .collect::<Vec<_>>()
        );
    }

    // The run ends: the music stops and the defeat phrase plays.
    trace.0.borrow_mut().clear();
    game.update(|state| state.abandon());
    director::follow(&game, &audio);
    app.tick();
    {
        let commands = trace.0.borrow();
        assert_eq!(
            cue_ids(&commands, false),
            layers(Scene::Boss)
                .iter()
                .map(|part| part.cue)
                .collect::<Vec<_>>()
        );
        assert_eq!(cue_ids(&commands, true), [RESULTS_LOSE]);
    }

    // Back to the title.
    trace.0.borrow_mut().clear();
    game.update(|state| state.back_to_title());
    director::follow(&game, &audio);
    app.tick();
    {
        let commands = trace.0.borrow();
        assert!(cue_ids(&commands, false).is_empty());
        assert_eq!(
            cue_ids(&commands, true),
            layers(Scene::Menu)
                .iter()
                .map(|part| part.cue)
                .collect::<Vec<_>>()
        );
    }
}

#[test]
fn the_achievement_phrase_rises_rolls_and_holds() {
    let score = score_of(ACHIEVEMENT);
    assert!(score.looping, "the mixer protects a looping voice");
    let length_ms = u64::from(score.length_ticks) * 1_000 / u64::from(score.ticks_per_second);
    assert!((1_000..=1_500).contains(&length_ms), "{length_ms} ms");
    let pitches: Vec<u8> = score.notes.iter().map(|note| note.pitch).collect();
    assert!(
        pitches[..6].windows(2).all(|pair| pair[1] > pair[0]),
        "the arpeggio does not rise: {pitches:?}"
    );
    assert!(
        pitches[6..10].windows(2).all(|pair| pair[1] > pair[0]),
        "the chord does not roll up: {pitches:?}"
    );
    assert!(
        score.notes[9].duration_ticks >= 300,
        "the top note does not hold"
    );
    // Three timbres: the triangle line, a square sparkle and a sine echo.
    let mut waveforms: Vec<Waveform> = score.notes.iter().map(|note| note.waveform).collect();
    waveforms.sort_by_key(|waveform| format!("{waveform:?}"));
    waveforms.dedup();
    assert_eq!(waveforms.len(), 3);
    // The phrase ends inside the loop, with room for the director to stop it.
    let last = score.notes.last().expect("notes");
    assert!(
        u32::from(last.start_ticks + last.duration_ticks) + 40 <= u32::from(score.length_ticks)
    );
    // It is not the level-up arpeggio or a fanfare: longer, and another key.
    for other in [LEVEL_UP, VICTORY] {
        assert!(score.length_ticks > score_of(other).length_ticks + 400);
        assert_ne!(score.notes, score_of(other).notes);
    }
    // It renders inside the effect budget, and brighter than the level up.
    let pcm = first_pass(ACHIEVEMENT);
    let top = peak(&pcm);
    assert!((1_500..12_000).contains(&top), "peaks at {top}");
    assert!(centroid(&pcm) > centroid(&first_pass(LEVEL_UP)));
}

#[test]
fn the_graze_ding_is_short_high_and_light() {
    let mut pitches = Vec::new();
    for cue in GRAZE_CUES {
        let score = score_of(cue);
        let length_ms = u64::from(score.length_ticks) * 1_000 / u64::from(score.ticks_per_second);
        assert!(length_ms <= 100, "{cue:?} is {length_ms} ms");
        assert!(
            score.notes.iter().all(|note| note.pitch >= 96),
            "{cue:?} is not high"
        );
        let pcm = first_pass(cue);
        let top = peak(&pcm);
        assert!((1_500..4_000).contains(&top), "{cue:?} peaks at {top}");
        assert!(centroid(&pcm) > 2_000.0, "{cue:?} is not a ding");
        assert!(energy_below(&pcm, 250.0) < 0.01, "{cue:?} has a low end");
        pitches.push(score.notes[0].pitch);
    }
    pitches.sort_unstable();
    pitches.dedup();
    assert_eq!(pitches.len(), GRAZE_CUES.len(), "two grazes share a pitch");
}

#[test]
fn the_graze_gate_throttles_a_bullet_storm() {
    // Six hundred grazes in 2.4 seconds.
    let mut raised: Vec<(u64, CueId)> = Vec::new();
    for step in 0..600_u64 {
        let now = step * 4;
        if let Some(cue) = graze_cue(now) {
            assert!(GRAZE_CUES.contains(&cue));
            raised.push((now, cue));
        }
        let sounding = raised
            .iter()
            .filter(|(start, _)| now.saturating_sub(*start) < GRAZE_LENGTH_MS)
            .count();
        assert!(
            sounding <= GRAZE_MAX_VOICES,
            "{sounding} grazes sounding at {now} ms"
        );
    }
    assert!(
        raised
            .windows(2)
            .all(|pair| pair[1].0 - pair[0].0 >= GRAZE_MIN_INTERVAL_MS),
        "two grazes closer than {} ms",
        GRAZE_MIN_INTERVAL_MS
    );
    let most = 2_400 / GRAZE_MIN_INTERVAL_MS + 1;
    assert!(
        !raised.is_empty() && raised.len() as u64 <= most,
        "{} grazes raised",
        raised.len()
    );
    // The gate steps through the pitches rather than repeating one.
    let mut cues: Vec<CueId> = raised.iter().map(|(_, cue)| *cue).collect();
    cues.sort_by_key(|cue| cue.get());
    cues.dedup();
    assert!(cues.len() >= 3, "only {} pitches used", cues.len());
}

#[test]
fn graze_events_go_through_the_gate_and_achievements_do_not() {
    let zero: Fixed = fixed(0.0_f32);
    let graze = SimEvent::Graze { x: zero, y: zero };
    let first = cue_at(&graze, 10_000).expect("the first graze passes");
    assert!(GRAZE_CUES.contains(&first));
    assert_eq!(cue_at(&graze, 10_000), None);
    assert_eq!(cue_at(&graze, 10_000 + GRAZE_MIN_INTERVAL_MS - 1), None);
    assert!(cue_at(&graze, 10_000 + GRAZE_MIN_INTERVAL_MS).is_some());
    // Achievements are rare and never gated, and each one sets its stop time.
    let achievement = SimEvent::AchievementUnlocked { id: 7 };
    assert_eq!(cue_at(&achievement, 10_000), Some(ACHIEVEMENT));
    assert_eq!(cue_at(&achievement, 10_000), Some(ACHIEVEMENT));
    assert!(!achievement_due(10_000 + ACHIEVEMENT_STOP_MS - 1));
    assert!(achievement_due(10_000 + ACHIEVEMENT_STOP_MS));
    assert!(
        !achievement_due(10_000 + ACHIEVEMENT_MS),
        "the stop fires once"
    );
}

#[test]
fn the_achievement_survives_a_storm_of_hits() {
    let parts = layers(Scene::Battle);
    let length = samples(score_of(parts[0].cue)) * 2;
    let mut mixer = mixer();
    for part in parts {
        play(&mut mixer, part.cue, part.gain);
    }
    play(&mut mixer, ACHIEVEMENT, u8::MAX);
    // Twenty hits, kills and grazes land in the same frame.
    for _ in 0..4 {
        for cue in [MELEE_HIT, RANGED_SHOT, ENEMY_DEATH, CRIT, GRAZE_E] {
            play(&mut mixer, cue, u8::MAX);
        }
    }
    assert_eq!(mixer.active_voice_count(), 8, "the mixer caps its voices");
    let mut pcm = vec![0_i16; length];
    mixer.render_mono(&mut pcm);
    assert!(peak(&pcm) < 32_767, "the pile-up clips at {}", peak(&pcm));
    // Once the short effects are over, the mix is the music plus the whole
    // phrase: the looping voice was never taken.
    let music = render_scene(Scene::Battle);
    let phrase = render(ACHIEVEMENT, u8::MAX);
    let settled = RATE as usize * 3 / 10;
    for index in settled..samples(score_of(ACHIEVEMENT)) {
        let expected = i32::from(music[index]) + i32::from(phrase[index]);
        assert!(
            (i32::from(pcm[index]) - expected).abs() < 500,
            "the achievement was cut at sample {index}"
        );
    }
}

#[test]
fn the_director_stops_the_achievement_when_it_is_over() {
    let trace = Trace::default();
    let mut app = App::headless(400, 225);
    let game = crate::install(&mut app);
    director::attach(&game);
    app.add_plugin(AudioPlugin::new(trace.clone(), synth_bank()));
    let audio = app.audio().expect("the plugin installs a handle");
    let achievement = SimEvent::AchievementUnlocked { id: 1 };
    assert_eq!(cue_at(&achievement, 5_000), Some(ACHIEVEMENT));
    // Half way through the phrase there is nothing to stop.
    director::follow_at(&game, &audio, 5_000 + ACHIEVEMENT_MS / 2);
    // At the end of the phrase, in the gap before the loop point, there is.
    director::follow_at(&game, &audio, 5_000 + ACHIEVEMENT_STOP_MS);
    app.tick();
    assert_eq!(cue_ids(&trace.0.borrow(), false), [ACHIEVEMENT]);
    // And only once.
    trace.0.borrow_mut().clear();
    director::follow_at(&game, &audio, 9_000);
    app.tick();
    assert!(trace.0.borrow().is_empty());
}

#[test]
fn a_repeated_menu_cue_is_queued_once() {
    let mut app = App::headless(400, 225);
    let game = crate::install(&mut app);
    queue_ui(&game, UI_CONFIRM);
    queue_ui(&game, UI_CONFIRM);
    queue_ui(&game, UI_MOVE);
    let mut queued = [None; CUE_SLOTS];
    game.update(|state| queued = state.take_cues());
    assert_eq!(
        queued.iter().flatten().copied().collect::<Vec<_>>(),
        [UI_CONFIRM, UI_MOVE]
    );
}
