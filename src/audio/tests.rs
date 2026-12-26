//! Offline checks for the cue bank, the music and the director. The tests
//! render the real mixer to PCM and measure it.

use std::cell::RefCell;
use std::convert::Infallible;
use std::f64::consts::PI;
use std::rc::Rc;

use mirui::app::plugins::AudioPlugin;
use mirui::audio::{AudioBank, AudioCommand, AudioMixer, AudioSink, Score, Waveform};
use mirui::types::Fixed;

use super::director::{
    self, Cursor, MAX_TONES, at_bar_line, boss_phase, intensity_target, layer_goals, results_cue,
    schedule, target_set,
};
use super::music::{
    BATTLE_CHORDS, BATTLE_SCALE, BATTLE_TONE_LAYERS, BossTheme, HEARTBEAT, Layer, MAIN, MAIN_SCALE,
    MAX_LAYERS, MENU_CHORDS, MENU_SCALE, MID, MID_SCALE, SHOP_CHORDS, SHOP_SCALE, Set, TONE_GAINS,
    ToneLayer, boss_cue_id, boss_theme, boss_variant, set_layers, set_timing, timing_of,
};
use super::score::{BAR_REST_END, BAR_REST_START, Chord, TPS};
use super::*;
use crate::data::{EnemyId, ItemId, WAVE_COUNT, WeaponId};
use crate::model::{CUE_SLOTS, Cine, HudView, Screen, fixed};
use crate::sim::{Phase, PickupKind, SimEvent};
use mirui::audio::AudioTone;
use mirui::core::time::mock;

const RATE: u32 = 22_050;
const FFT: usize = 4096;

fn mixer() -> AudioMixer<8> {
    AudioMixer::<8>::new(synth_bank(), RATE).expect("sample rate")
}

fn play(mixer: &mut AudioMixer<8>, cue: CueId, gain: u8) {
    mixer
        .apply(AudioCommand::Play {
            cue,
            bus: mirui::audio::MixBus::SFX,
            gain,
            priority: mirui::audio::DEFAULT_VOICE_PRIORITY,
        })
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

const ONE_SHOTS: usize = 96;

fn effects() -> impl Iterator<Item = &'static AudioCue> {
    synth_bank().cues().iter().filter(|cue| {
        !cue.score.looping && (cue.id.get() <= 99 || cue.id.get() >= 243) && cue.id.get() < 256
    })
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
    // 141 music layers (101 base/roster + 40 endgame BossRole) + 96 one-shot effects + 1 looping achievement phrase.
    // Gain scaling is applied live via `MixBus` instead of duplicating cues.
    assert_eq!(bank.cues().len(), 141 + ONE_SHOTS + 1);
    let mut ids: Vec<u16> = bank.cues().iter().map(|cue| cue.id.get()).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), bank.cues().len(), "two cues share an id");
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
            assert!(note.pitch <= 127 && note.velocity > 0);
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
    assert_eq!(count, ONE_SHOTS);
}

#[test]
fn every_hero_has_a_distinct_audible_hurt_voice_and_shield_cues() {
    use crate::data::CharacterId;
    let mut ids = Vec::new();
    let mut notes = Vec::new();
    let hit = level(MELEE_HIT);
    for ch in CharacterId::ALL {
        let cue = hero_hurt_base(ch);
        assert!(synth_bank().cue(cue).is_some(), "{ch:?} missing hurt cue");
        assert!(
            !ids.contains(&cue.get()),
            "{ch:?} shares a hurt CueId with another hero"
        );
        ids.push(cue.get());
        let line = notes_of(cue);
        assert!(
            !notes.contains(&line),
            "{ch:?} shares identical hurt notes with another hero"
        );
        notes.push(line);
        let lvl = level(cue);
        assert!(
            lvl > hit - 2.5,
            "{ch:?} hurt voice at {lvl:.1} dBA is too quiet under a hit at {hit:.1}"
        );
        assert_eq!(cue_bus(cue), MixBus::VOICE);
    }
    assert_ne!(notes_of(SHIELD_HIT), notes_of(SHIELD_BREAK));
    assert!(synth_bank().cue(SHIELD_HIT).is_some());
    assert!(synth_bank().cue(SHIELD_BREAK).is_some());
    assert_eq!(cue_bus(SHIELD_HIT), MixBus::VOICE);
    assert_eq!(cue_bus(SHIELD_BREAK), MixBus::VOICE);
    assert_eq!(player_hurt_cue(CharacterId::RubberDuck, true), SHIELD_HIT);
    assert_eq!(
        player_hurt_cue(CharacterId::RubberDuck, false),
        HURT_RUBBER_DUCK
    );
}

#[test]
fn player_hurt_and_shield_cues_prioritize_front_of_queue() {
    use crate::data::CharacterId;
    use mirui::prelude::App;

    let _clock = mock::install();
    mock::set_ms(1_000);
    set_volumes(100, 100);
    let mut app = App::headless(400, 225);
    let game = crate::install(&mut app);
    game.update(|g| {
        g.set_mode(crate::sim::RunMode::Classic);
        g.selected_character = CharacterId::RubberDuck;
        g.start_run();
        g.skip_cine();
        g.sim.weapons.clear();
        g.sim.stats.values[crate::data::Stat::Dodge as usize] = 0;
        g.sim.player.invuln = Fixed::ZERO;
        g.sim.player.hp = Fixed::from_int(100);
        g.sim.player.max_hp = Fixed::from_int(100);
        g.sim.player.shield = Fixed::from_int(30);
        g.sim.player.max_shield = Fixed::from_int(30);
        let (px, py) = (g.sim.player.x, g.sim.player.y);
        g.sim.spawn_enemy(EnemyId::Chaser, px, py, false);
        g.sim.enemies.last_mut().unwrap().state = crate::sim::AiState::Chase;
        let _ = g.take_cues();
        // Flood routine cues to verify hurt feedback never gets dropped by take(3).
        for _ in 0..5 {
            g.cues.push(RANGED_SHOT);
        }
    });
    mock::advance_ms(20);
    // Step model directly so cues remain inspectable before step_game drains them.
    let mut cues = [None; CUE_SLOTS];
    game.update(|g| {
        g.tick(1_020);
        cues = g.take_cues();
    });
    assert_eq!(
        cues[0].map(|c| c.get() % 256),
        Some(SHIELD_HIT.get()),
        "shield-only hit should push SHIELD_HIT to front: {cues:?}"
    );

    // Next test: shield = 1 -> heavy hit shatters shield cleanly via Shield Gate (no HP bleed-through!)
    // so SHIELD_BREAK takes slot 0 without stacking a red-HP hurt squeak on the same hit.
    game.update(|g| {
        g.sim.enemies.clear();
        g.sim.player.invuln = Fixed::ZERO;
        g.sim.player.shield = Fixed::ONE;
        let (px, py) = (g.sim.player.x, g.sim.player.y);
        g.sim.spawn_enemy(EnemyId::Tank, px, py, false);
        g.sim.enemies.last_mut().unwrap().state = crate::sim::AiState::Chase;
        for _ in 0..5 {
            g.cues.push(RANGED_SHOT);
        }
    });
    mock::advance_ms(20);
    game.update(|g| {
        g.tick(1_040);
        cues = g.take_cues();
    });
    assert_eq!(
        cues[0].map(|c| c.get() % 256),
        Some(SHIELD_BREAK.get()),
        "shield break should push SHIELD_BREAK to slot 0: {cues:?}"
    );
    assert_ne!(
        cues[1].map(|c| c.get() % 256),
        Some(HURT_RUBBER_DUCK.get()),
        "Shield Gate absorbs overflow so breaking shield must not also push red-HP hurt squeak: {cues:?}"
    );

    // Finally drop shield to 0 and take a real HP hit -> RubberDuck's distinct hurt squeak!
    game.update(|g| {
        g.sim.enemies.clear();
        g.sim.player.invuln = Fixed::ZERO;
        g.sim.player.shield = Fixed::ZERO;
        let (px, py) = (g.sim.player.x, g.sim.player.y);
        g.sim.spawn_enemy(EnemyId::Chaser, px, py, false);
        g.sim.enemies.last_mut().unwrap().state = crate::sim::AiState::Chase;
        for _ in 0..5 {
            g.cues.push(RANGED_SHOT);
        }
    });
    mock::advance_ms(20);
    game.update(|g| {
        g.tick(1_060);
        cues = g.take_cues();
    });
    assert_eq!(
        cues[0].map(|c| c.get() % 256),
        Some(HURT_RUBBER_DUCK.get()),
        "real HP hit should push hero-specific HURT_RUBBER_DUCK to front: {cues:?}"
    );

    // A hit can arrive before the step, when the bounded event list is full.
    // Neither the event nor a change in the wave counter is then observable.
    mock::advance_ms(20);
    game.update(|g| {
        g.sim.enemies.clear();
        g.sim.player.invuln = Fixed::ZERO;
        g.sim
            .events
            .resize(crate::sim::MAX_EVENTS, SimEvent::LevelUp { level: 2 });
        g.sim.hurt_player(Fixed::ONE, Fixed::ZERO, Fixed::ZERO);
        assert!(g.sim.hp_hit_pending);
        g.tick(1_080);
        assert_eq!(g.take_cues()[0], Some(HURT_RUBBER_DUCK));
        assert!(!g.sim.hp_hit_pending);
    });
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
    for contact in [CONTACT_SOFT, CONTACT_METAL, CONTACT_CRYSTAL] {
        assert!(level(SWING) < level(contact));
        assert!(level(contact) < level(PLAYER_HURT));
        for accent in [JUST_DODGE, WEAKPOINT, STAGGER] {
            assert!(level(contact) < level(accent));
        }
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
    assert_eq!(checked, 142);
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
        (SimEvent::PlayerDodged { x: zero, y: zero }, Some(DASH)),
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
            Some(SWING),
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
                friendly: true,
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
                friendly: true,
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
fn secret_wall_tainted_and_scaled_achievements_never_loop_forever() {
    let trace = Trace::default();
    let mut app = App::headless(400, 225);
    let game = crate::install(&mut app);
    director::attach(&game);
    app.add_plugin(AudioPlugin::new(trace.clone(), synth_bank()));
    let audio = app.audio().expect("the plugin installs a handle");

    // 1. SecretWallBreached and TaintedUnlocked both arm the loop-stop deadline.
    let zero = fixed(0.0_f32);
    for event in [
        SimEvent::SecretWallBreached { x: zero, y: zero },
        SimEvent::TaintedUnlocked {
            character: crate::data::CharacterId::Intern,
        },
    ] {
        trace.0.borrow_mut().clear();
        assert_eq!(cue_at(&event, 12_000), Some(ACHIEVEMENT));
        director::follow_at(&game, &audio, 12_000 + ACHIEVEMENT_STOP_MS);
        app.tick();
        assert!(
            cue_ids(&trace.0.borrow(), false).contains(&ACHIEVEMENT),
            "{event:?} must stop its looping achievement voice"
        );
    }

    // 2. When SFX volume is below 100%, achievement_cue still returns the
    //    canonical ACHIEVEMENT CueId (scaled live via MixBus::SFX) and stops cleanly.
    set_volumes(100, 50);
    let ach = achievement_cue();
    assert_eq!(ach, ACHIEVEMENT);
    trace.0.borrow_mut().clear();
    arm_achievement_stop(ach, 20_000);
    director::follow_at(&game, &audio, 20_000 + ACHIEVEMENT_STOP_MS);
    app.tick();
    let stopped = cue_ids(&trace.0.borrow(), false);
    assert!(
        stopped.contains(&ACHIEVEMENT),
        "director must stop achievement cue, got {stopped:?}"
    );
    set_volumes(100, 100);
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

// ---- sets, Boss themes and sequenced layers ----

fn layers_of(set: Set) -> Vec<Layer> {
    let mut out = [Layer::NONE; MAX_LAYERS];
    let count = set_layers(set, &mut out);
    out[..count].to_vec()
}

/// Renders the looping layers of a set started together, for two loops.
fn render_set(set: Set) -> Vec<i16> {
    let parts = layers_of(set);
    let mut mixer = mixer();
    for part in &parts {
        play(&mut mixer, part.cue, part.gain);
    }
    let mut pcm = vec![0_i16; samples(score_of(parts[0].cue)) * 2];
    mixer.render_mono(&mut pcm);
    pcm
}

fn boss(index: u8, slot: u8) -> CueId {
    CueId::new(boss_cue_id(index, slot))
}

fn boss_sets(index: u8) -> [Set; 3] {
    [
        Set::boss(index, 1),
        Set::boss(index, 2),
        Set::boss(index, 3),
    ]
}

/// The sets the tests that only need the structure look at.
fn all_sets() -> Vec<Set> {
    let mut sets = vec![Set::MENU, Set::BATTLE, Set::SHOP];
    for index in [0, 4, 9, 10, 11, 12] {
        sets.extend(boss_sets(index));
    }
    sets
}

/// Drives the sequencer over `ms` of music in 16 ms frames, feeding a real
/// mixer at `gain`, and returns the PCM.
fn render_tones(layer: &ToneLayer, gain: u16, ms: u64) -> Vec<i16> {
    let mut mixer = mixer();
    let mut cursor = Cursor::new(0);
    let mut out = [AudioTone::new(60, Waveform::Sine, 1, 0); MAX_TONES];
    let mut pcm = vec![0_i16; RATE as usize * ms as usize / 1000];
    let frame = RATE as usize * 16 / 1000;
    let mut start = 0;
    while start < pcm.len() {
        let now = (start as u64 * 1000) / u64::from(RATE);
        let count = schedule(layer, &mut cursor, now, gain, &mut out);
        for tone in &out[..count] {
            mixer.apply(AudioCommand::tone(*tone)).expect("tone");
        }
        let end = (start + frame).min(pcm.len());
        mixer.render_mono(&mut pcm[start..end]);
        start = end;
    }
    pcm
}

/// The battle as the director plays it: bass and drums looping, the three
/// sequenced layers at the gain an intensity asks for.
fn render_battle(intensity: u16, ms: u64) -> Vec<i16> {
    let goals = layer_goals(intensity, false, false);
    let mut mixer = mixer();
    for part in layers_of(Set::BATTLE) {
        play(&mut mixer, part.cue, part.gain);
    }
    let mut cursors = [Cursor::new(0); 3];
    let mut out = [AudioTone::new(60, Waveform::Sine, 1, 0); MAX_TONES];
    let mut pcm = vec![0_i16; RATE as usize * ms as usize / 1000];
    let frame = RATE as usize * 16 / 1000;
    let mut start = 0;
    while start < pcm.len() {
        let now = (start as u64 * 1000) / u64::from(RATE);
        for slot in 0..3 {
            let count = schedule(
                &BATTLE_TONE_LAYERS[slot],
                &mut cursors[slot],
                now,
                goals[slot],
                &mut out,
            );
            for tone in &out[..count] {
                mixer.apply(AudioCommand::tone(*tone)).expect("tone");
            }
        }
        let end = (start + frame).min(pcm.len());
        mixer.render_mono(&mut pcm[start..end]);
        start = end;
    }
    pcm
}

fn rms(pcm: &[i16]) -> f64 {
    let sum: f64 = pcm.iter().map(|s| f64::from(*s) * f64::from(*s)).sum();
    (sum / pcm.len().max(1) as f64).sqrt()
}

#[test]
fn sets_have_the_layers_they_should() {
    assert_eq!(layers_of(Set::NONE).len(), 0);
    assert_eq!(layers_of(Set::MENU).len(), 5);
    assert_eq!(layers_of(Set::BATTLE).len(), 2);
    assert_eq!(layers_of(Set::SHOP).len(), 4);
    for index in 0..13 {
        let [one, two, three] = boss_sets(index);
        let (one, two, three) = (layers_of(one), layers_of(two), layers_of(three));
        assert_eq!((one.len(), two.len(), three.len()), (3, 4, 5));
        // The second phase keeps the bass and lead and adds the arpeggio
        // over denser drums; the third moves bass, lead and arpeggio a whole
        // tone up and adds the high layer.
        assert_eq!(two[0].cue, one[0].cue);
        assert_eq!(two[2].cue, one[2].cue);
        assert_eq!(three[0].cue.get(), one[0].cue.get() + 6);
        assert_eq!(three[2].cue.get(), one[2].cue.get() + 6);
        assert_eq!(three[1].cue, two[1].cue);
        for part in one.iter().chain(&two).chain(&three) {
            assert!(part.gain > 0 && synth_bank().cue(part.cue).is_some());
        }
    }
}

#[test]
fn nine_bosses_map_to_nine_variants() {
    let bosses = [
        EnemyId::Butcher,
        EnemyId::Brood,
        EnemyId::Golem,
        EnemyId::Tyrant,
        EnemyId::TheDeadline,
        EnemyId::ScopeCreep,
        EnemyId::TheBurnout,
        EnemyId::MergeHell,
        EnemyId::ProdOutage,
    ];
    let mut variants: Vec<u8> = bosses.iter().map(|kind| boss_variant(*kind)).collect();
    variants.sort_unstable();
    assert_eq!(variants, (0..9).collect::<Vec<u8>>());
    for kind in &bosses[..4] {
        assert_eq!(boss_theme(boss_variant(*kind)), BossTheme::Mid);
    }
    for kind in &bosses[4..] {
        assert_eq!(boss_theme(boss_variant(*kind)), BossTheme::Main);
    }
    // No two bosses of one theme share a key, and the third phase is exactly
    // a whole tone above the first.
    for (first, count) in [(0_u8, 4_usize), (4, 5)] {
        let mut roots: Vec<u8> = (first..first + count as u8)
            .map(|variant| notes_of(boss(variant, 0))[0].pitch)
            .collect();
        roots.sort_unstable();
        roots.dedup();
        assert_eq!(roots.len(), count);
    }
    for variant in 0..13 {
        let low: Vec<u8> = notes_of(boss(variant, 0)).iter().map(|n| n.pitch).collect();
        let high: Vec<u8> = notes_of(boss(variant, 6)).iter().map(|n| n.pitch).collect();
        assert_eq!(high, low.iter().map(|p| p + 2).collect::<Vec<u8>>());
    }
}

#[test]
fn the_boss_phase_follows_the_health() {
    for (pct, phase) in [(100, 1), (67, 1), (66, 2), (34, 2), (33, 3), (1, 3)] {
        assert_eq!(boss_phase(pct), phase, "at {pct}%");
    }
}

#[test]
fn the_boss_themes_differ_from_each_other_and_from_battle() {
    let mid = set_timing(Set::boss(0, 1));
    let main = set_timing(Set::boss(4, 1));
    let battle = set_timing(Set::BATTLE);
    assert_ne!(mid.bar_ms, main.bar_ms, "tempo");
    assert_ne!(mid.bar_ms, battle.bar_ms, "tempo against battle");
    // Instrumentation: square bass and triangle lead against a triangle bass
    // and a square lead.
    assert_eq!(notes_of(boss(0, 0))[0].waveform, Waveform::Square);
    assert_eq!(notes_of(boss(0, 2))[0].waveform, Waveform::Triangle);
    assert_eq!(notes_of(boss(4, 0))[0].waveform, Waveform::Triangle);
    assert_eq!(notes_of(boss(4, 2))[0].waveform, Waveform::Square);
    // Key: the two themes and the battle theme start on different roots, and
    // no main-boss variant sits in the battle theme's key.
    let first = |cue: CueId| notes_of(cue)[0].pitch % 12;
    let (mid_root, main_root, battle_root) =
        (first(boss(0, 0)), first(boss(4, 0)), first(BATTLE_BASS));
    assert!(mid_root != main_root && mid_root != battle_root && main_root != battle_root);
    for variant in 4..9 {
        assert_ne!(first(boss(variant, 0)), battle_root, "variant {variant}");
    }
    // Measured: the two themes sit in different places.
    let mid_pcm = render_set(Set::boss(0, 1));
    let main_pcm = render_set(Set::boss(4, 1));
    assert!(dba(&mid_pcm) > -45.0 && dba(&main_pcm) > -45.0);
    assert!(rms(&mid_pcm) > 100.0 && rms(&main_pcm) > 100.0);
}

#[test]
fn a_boss_set_grows_with_the_phase() {
    for index in [0, 4, 9, 10, 11, 12] {
        let levels: Vec<f64> = boss_sets(index)
            .iter()
            .map(|set| dba(&render_set(*set)))
            .collect();
        assert!(levels.iter().all(|level| *level > -45.0), "{levels:?}");
        assert!(
            levels[1] > levels[0] && levels[2] > levels[1],
            "each phase should be fuller than the last: {levels:?}"
        );
    }
}

#[test]
fn a_set_is_the_sum_of_its_layers() {
    for set in all_sets() {
        let parts = layers_of(set);
        let length = samples(score_of(parts[0].cue));
        let mixed = render_set(set);
        let mut sum = vec![0_i32; length];
        for part in &parts {
            let alone = first_pass(part.cue);
            // The layer alone at full gain, scaled to its gain in the set.
            for (slot, sample) in sum.iter_mut().zip(&alone) {
                *slot += i32::from(*sample) * i32::from(part.gain) / 255;
            }
        }
        let mixed: Vec<i32> = mixed[..length].iter().map(|s| i32::from(*s)).collect();
        let error = mixed
            .iter()
            .zip(&sum)
            .map(|(a, b)| (a - b).abs())
            .max()
            .unwrap_or(0);
        assert!(
            error <= parts.len() as i32,
            "{set:?} differs from its layers by {error}"
        );
    }
}

#[test]
fn the_music_sits_under_the_effects() {
    let hit = level(MELEE_HIT);
    for set in all_sets() {
        let music = dba(&render_set(set));
        assert!(
            hit > music + 3.0,
            "{set:?} at {music:.1} dBA against a hit at {hit:.1}"
        );
    }
    for intensity in [0, 128, 255] {
        let music = dba(&render_battle(intensity, 26_000));
        assert!(hit > music + 3.0, "battle at {intensity} is {music:.1} dBA");
    }
}

#[test]
fn loops_are_whole_bars_and_rest_on_every_bar_line() {
    let mut checked = 0;
    for cue in loops() {
        if cue.id == ACHIEVEMENT {
            continue;
        }
        let timing = timing_of(cue.id).expect("a music loop");
        let bar = u64::from(timing.bar_ms) * u64::from(TPS) / 1_000;
        let length = u64::from(timing.loop_ms) * u64::from(TPS) / 1_000;
        assert_eq!(u64::from(cue.score.length_ticks), length, "{:?}", cue.id);
        assert_eq!(
            length % bar,
            0,
            "{:?} is not a whole number of bars",
            cue.id
        );
        for rate in [22_050_u64, 44_100, 48_000] {
            assert_eq!(
                length * rate % u64::from(TPS),
                0,
                "{:?} at {rate} Hz",
                cue.id
            );
        }
        for note in cue.score.notes {
            let start = u64::from(note.start_ticks);
            let end = start + u64::from(note.duration_ticks);
            let bar_start = start / bar * bar;
            // The first bar of a loop starts at once; every later bar rests
            // after its line.
            if bar_start > 0 {
                assert!(
                    start - bar_start >= u64::from(BAR_REST_START),
                    "{:?} starts inside the rest after a bar line",
                    cue.id
                );
            }
            assert!(
                bar_start + bar - end >= u64::from(BAR_REST_END),
                "{:?} rings into the rest before a bar line",
                cue.id
            );
        }
        checked += 1;
    }
    assert_eq!(checked, 141);
}

#[test]
fn a_set_is_silent_across_every_bar_line() {
    // A swap lands within a frame of a bar line; the mix must be silent
    // there, so nothing is cut off mid-note.
    let quiet = RATE as usize * 30 / 1_000;
    for set in all_sets() {
        let pcm = render_set(set);
        let length = pcm.len() / 2;
        let bar = (u64::from(RATE) * u64::from(set_timing(set).bar_ms) / 1_000) as usize;
        let mut at = bar;
        while at < length {
            let across = &pcm[at - quiet..at + quiet];
            assert!(
                peak(across) < 64,
                "{set:?} sounds across a bar line at {at}: peak {}",
                peak(across)
            );
            at += bar;
        }
    }
}

#[test]
fn a_swap_is_only_allowed_near_a_bar_line() {
    let bar = u64::from(set_timing(Set::BATTLE).bar_ms);
    // The top of the loop is a bar line like any other, but the first bar
    // starts at once there, so only the moment before it will do.
    assert!(!at_bar_line(20, 0, Set::BATTLE));
    assert!(at_bar_line(bar - 20, 0, Set::BATTLE));
    assert!(at_bar_line(bar + 20, 0, Set::BATTLE));
    assert!(!at_bar_line(bar / 2, 0, Set::BATTLE));
    assert!(!at_bar_line(bar + 40, 0, Set::BATTLE));
    assert!(at_bar_line(bar * 5 + 5, bar * 3, Set::BATTLE));
}

#[test]
fn the_sequenced_layers_follow_the_intensity() {
    // The arpeggio comes in first, the lead next, the high layer last.
    let low = layer_goals(40, false, false);
    let middle = layer_goals(140, false, false);
    let full = layer_goals(255, false, false);
    assert!(low[0] > 0 && low[1] == 0 && low[2] == 0);
    assert!(middle[0] > low[0] && middle[1] > 0 && middle[2] == 0);
    assert!(full[0] >= middle[0] && full[1] > middle[1] && full[2] > 0);
    // A level-up silences them and low health pulls them down.
    assert_eq!(layer_goals(255, false, true), [0, 0, 0]);
    let hurt = layer_goals(255, true, false);
    assert!(hurt.iter().zip(&full).all(|(a, b)| a < b));
    // Measured: every layer sounds at full gain, and louder as its gain
    // rises.
    for (slot, layer) in BATTLE_TONE_LAYERS.iter().enumerate() {
        let pcm = render_tones(layer, TONE_GAINS[slot], 26_000);
        assert!(peak(&pcm) > 300, "layer {slot} is silent at full gain");
        assert!(peak(&pcm) < 12_000, "layer {slot} clips");
    }
    let quiet = dba(&render_tones(&BATTLE_TONE_LAYERS[0], low[0], 26_000));
    let loud = dba(&render_tones(&BATTLE_TONE_LAYERS[0], full[0], 26_000));
    assert!(loud > quiet + 6.0, "{quiet:.1} against {loud:.1}");
}

#[test]
fn a_sequenced_layer_repeats_without_a_seam() {
    for layer in BATTLE_TONE_LAYERS.iter().chain([&HEARTBEAT]) {
        for tone in layer.tones {
            assert!(tone.length_ms > 0 && tone.length_ms <= 200);
            if layer.tones.len() > 10 {
                assert!(
                    tone.length_ms <= 100,
                    "a battle tone is longer than a sixteenth"
                );
            }
            assert!(
                tone.start_ms + u32::from(tone.length_ms) <= layer.loop_ms,
                "a tone rings past the loop point"
            );
        }
        // Two passes of the sequencer strike the same tones one loop apart.
        let mut cursor = Cursor::new(0);
        let mut out = [AudioTone::new(60, Waveform::Sine, 1, 0); MAX_TONES];
        let mut struck: Vec<(u64, u8, u8)> = Vec::new();
        let mut now = 0;
        while now <= u64::from(layer.loop_ms) * 2 + 100 {
            let count = schedule(layer, &mut cursor, now, 60, &mut out);
            for tone in &out[..count] {
                struck.push((now + u64::from(tone.delay_ms), tone.pitch, tone.gain));
            }
            now += 16;
        }
        let loop_ms = u64::from(layer.loop_ms);
        let first: Vec<_> = struck.iter().filter(|(at, _, _)| *at < loop_ms).collect();
        let second: Vec<_> = struck
            .iter()
            .filter(|(at, _, _)| *at >= loop_ms && *at < 2 * loop_ms)
            .map(|(at, pitch, gain)| (at - loop_ms, *pitch, *gain))
            .collect();
        let first: Vec<_> = first
            .iter()
            .map(|(at, pitch, gain)| (*at, *pitch, *gain))
            .collect();
        assert!(!first.is_empty());
        assert_eq!(first, second);
    }
}

#[test]
fn the_mixer_keeps_the_music_when_effects_pile_up() {
    // Battle at full intensity, then twenty effects in one frame.
    let storm = [
        MELEE_HIT,
        ENEMY_DEATH,
        CRIT,
        PICKUP,
        RANGED_SHOT,
        PLAYER_HURT,
        GRAZE_D,
        GRAZE_E,
        GRAZE_G,
        GRAZE_A,
        GRAZE_B,
        UI_MOVE,
        UI_CONFIRM,
        LEVEL_UP,
        SHOP_BUY,
        SHOP_SELL,
        SHOP_REROLL,
        LOW_HP,
        BOSS_PHASE,
        PAUSE,
    ];
    let goals = layer_goals(255, false, false);
    let mut cursors = [Cursor::new(0); 3];
    let mut out = [AudioTone::new(60, Waveform::Sine, 1, 0); MAX_TONES];
    let mut mixer = mixer();
    for part in layers_of(Set::BATTLE) {
        play(&mut mixer, part.cue, part.gain);
    }
    for slot in 0..3 {
        let count = schedule(
            &BATTLE_TONE_LAYERS[slot],
            &mut cursors[slot],
            0,
            goals[slot],
            &mut out,
        );
        for tone in &out[..count] {
            mixer.apply(AudioCommand::tone(*tone)).expect("tone");
        }
    }
    let alone = render_battle(255, 4_000);
    for cue in storm {
        play(&mut mixer, cue, u8::MAX);
    }
    assert_eq!(
        mixer.active_voice_count(),
        8,
        "the mixer holds eight voices"
    );
    let mut pcm = vec![0_i16; alone.len()];
    mixer.render_mono(&mut pcm);
    assert!(peak(&pcm) < 30_000, "peak {}", peak(&pcm));
    // Once the effects have died away the loops are still there: the last
    // second matches the same music without the storm.
    let second = RATE as usize;
    let tail = &pcm[pcm.len() - second..];
    let clean = &alone[alone.len() - second..];
    assert!(rms(tail) > 100.0);
    assert!(
        (rms(tail) - rms(clean)).abs() < rms(clean) * 0.15,
        "the storm cost the music something: {} against {}",
        rms(tail),
        rms(clean)
    );
}

#[test]
fn a_boss_set_holds_its_five_layers_under_a_storm() {
    let mut mixer = mixer();
    for part in layers_of(Set::boss(0, 3)) {
        play(&mut mixer, part.cue, part.gain);
    }
    for _ in 0..3 {
        for cue in [
            MELEE_HIT,
            ENEMY_DEATH,
            CRIT,
            RANGED_SHOT,
            PICKUP,
            BOSS_PHASE,
            GRAZE_D,
        ] {
            play(&mut mixer, cue, u8::MAX);
        }
    }
    assert_eq!(mixer.active_voice_count(), 8);
    let mut pcm = vec![0_i16; RATE as usize * 4];
    mixer.render_mono(&mut pcm);
    assert!(peak(&pcm) < 30_000, "peak {}", peak(&pcm));
    // After the effects: five loops and nothing else.
    let mut quiet = vec![0_i16; RATE as usize * 2];
    mixer.render_mono(&mut quiet);
    assert_eq!(mixer.active_voice_count(), 5);
    assert!(rms(&quiet) > 100.0);
}

#[test]
fn the_transition_cues_stay_out_of_the_way() {
    let hit = level(MELEE_HIT);
    for cue in [PAUSE, RESUME, SHOP_ENTER] {
        assert!(hit > level(cue) + 2.0, "{cue:?} at {:.1}", level(cue));
    }
    assert!(
        level(BOSS_PHASE) > hit - 1.5,
        "the phase stinger must be heard"
    );
}

// ---- the director, driven through the real system on a mock clock ----

#[derive(Clone, Default)]
struct Trace(Rc<RefCell<Vec<AudioCommand>>>);

impl AudioSink for Trace {
    type Error = Infallible;

    fn start(&mut self, _bank: &'static AudioBank) -> Result<(), Infallible> {
        Ok(())
    }

    fn submit(&mut self, command: AudioCommand) -> Result<(), Infallible> {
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

fn loop_ids(commands: &[AudioCommand], playing: bool) -> Vec<CueId> {
    cue_ids(commands, playing)
        .into_iter()
        .filter(|cue| timing_of(*cue).is_some())
        .collect()
}

fn transitions(commands: &[AudioCommand]) -> Vec<CueId> {
    cue_ids(commands, true)
        .into_iter()
        .filter(|cue| [PAUSE, RESUME, SHOP_ENTER].contains(cue))
        .collect()
}

fn tone_gains(commands: &[AudioCommand], waveform: Waveform) -> Vec<u8> {
    commands
        .iter()
        .filter_map(|command| match command {
            AudioCommand::Tone { tone, .. } if tone.waveform == waveform => Some(tone.gain),
            _ => None,
        })
        .collect()
}

/// A headless game with a trace sink in place of a sound card, on a mock
/// clock so the director's system runs at the times the test chooses.
macro_rules! traced {
    () => {{
        let _clock = mock::install();
        let trace = Trace::default();
        let mut app = App::headless(400, 225);
        let game = crate::install(&mut app);
        director::attach(&game);
        app.add_plugin(AudioPlugin::new(trace.clone(), synth_bank()));
        let audio = app.audio().expect("the plugin installs a handle");
        (app, game, audio, trace, _clock)
    }};
}

fn arena() -> HudView {
    HudView {
        wave: 3,
        time_left_tenths: 300,
        enemy_count: 4,
        hp: 80,
        max_hp: 100,
        phase: Phase::Arena,
        ..HudView::default()
    }
}

fn set_fight(game: &GameHandle, hud: HudView, paused: bool) {
    game.update(|state| {
        state.screen = Screen::Arena;
        state.paused = paused;
        // Keep the unstarted sim from stepping and overwriting the synthetic
        // `HudView` before `direct_music` runs after `step_game`.
        state.input.suspended = true;
        state.hud = hud;
    });
}

fn cues_of(set: Set) -> Vec<CueId> {
    layers_of(set).iter().map(|layer| layer.cue).collect()
}

#[test]
fn the_director_swaps_sets_on_bar_lines() {
    let (mut app, game, audio, trace, _clock) = traced!();
    director::start(&audio, Set::MENU, 0);
    let bar = u64::from(set_timing(Set::BATTLE).bar_ms);
    let menu_bar = u64::from(set_timing(Set::MENU).bar_ms);
    // The menu set plays until its first bar line; then battle.
    set_fight(&game, arena(), false);
    mock::set_ms(menu_bar - 200);
    app.tick();
    assert_eq!(loop_ids(&trace.0.borrow(), true), cues_of(Set::MENU));
    assert!(loop_ids(&trace.0.borrow(), false).is_empty());
    trace.0.borrow_mut().clear();
    let base = menu_bar * 2 - 20;
    mock::set_ms(base);
    app.tick();
    assert_eq!(loop_ids(&trace.0.borrow(), false), cues_of(Set::MENU));
    assert_eq!(loop_ids(&trace.0.borrow(), true), cues_of(Set::BATTLE));

    // A boss appears: the swap waits for the next bar line.
    trace.0.borrow_mut().clear();
    let boss = HudView {
        boss_name: Some(EnemyId::Butcher),
        boss_hp_pct: 100,
        ..arena()
    };
    set_fight(&game, boss, false);
    mock::set_ms(base + bar / 2);
    app.tick();
    assert!(
        loop_ids(&trace.0.borrow(), true).is_empty(),
        "the swap must wait for a bar line"
    );
    let first = base + bar + 10;
    set_fight(&game, boss, false);
    mock::set_ms(first);
    app.tick();
    assert_eq!(loop_ids(&trace.0.borrow(), false), cues_of(Set::BATTLE));
    assert_eq!(loop_ids(&trace.0.borrow(), true), cues_of(Set::boss(0, 1)));

    // Health drops into the second phase: again on a bar line of the boss set.
    let boss_bar = u64::from(set_timing(Set::boss(0, 1)).bar_ms);
    trace.0.borrow_mut().clear();
    set_fight(
        &game,
        HudView {
            boss_hp_pct: 60,
            ..boss
        },
        false,
    );
    mock::set_ms(first + boss_bar / 2);
    app.tick();
    assert!(loop_ids(&trace.0.borrow(), true).is_empty());
    assert!(
        cue_ids(&trace.0.borrow(), true).contains(&BOSS_PHASE),
        "the stinger plays at once"
    );
    let second = first + boss_bar + 10;
    set_fight(
        &game,
        HudView {
            boss_hp_pct: 60,
            ..boss
        },
        false,
    );
    mock::set_ms(second);
    app.tick();
    assert_eq!(loop_ids(&trace.0.borrow(), false), cues_of(Set::boss(0, 1)));
    assert_eq!(loop_ids(&trace.0.borrow(), true), cues_of(Set::boss(0, 2)));

    // And into the third.
    trace.0.borrow_mut().clear();
    set_fight(
        &game,
        HudView {
            boss_hp_pct: 20,
            ..boss
        },
        false,
    );
    set_fight(
        &game,
        HudView {
            boss_hp_pct: 20,
            ..boss
        },
        false,
    );
    mock::set_ms(second + boss_bar + 10);
    app.tick();
    assert_eq!(
        cue_ids(&trace.0.borrow(), true)
            .iter()
            .filter(|cue| **cue == BOSS_PHASE)
            .count(),
        1
    );
    assert_eq!(loop_ids(&trace.0.borrow(), false), cues_of(Set::boss(0, 2)));
    assert_eq!(loop_ids(&trace.0.borrow(), true), cues_of(Set::boss(0, 3)));

    // The boss dies: back to battle on the next bar line.
    trace.0.borrow_mut().clear();
    set_fight(&game, arena(), false);
    mock::set_ms(second + boss_bar * 2 + 10);
    app.tick();
    assert_eq!(loop_ids(&trace.0.borrow(), false), cues_of(Set::boss(0, 3)));
    assert_eq!(loop_ids(&trace.0.borrow(), true), cues_of(Set::BATTLE));
}

#[test]
fn each_boss_gets_its_own_theme_variant() {
    let (mut app, game, audio, trace, _clock) = traced!();
    director::start(&audio, Set::BATTLE, 0);
    set_fight(&game, arena(), false);
    mock::set_ms(16);
    app.tick();
    trace.0.borrow_mut().clear();
    // Each swap lands on the next bar line of the set that is playing, and
    // the two Boss themes have different bar lengths.
    let mut at = u64::from(set_timing(Set::BATTLE).bar_ms) + 10;
    for (kind, variant) in [
        (EnemyId::Golem, 2),
        (EnemyId::ProdOutage, 8),
        (EnemyId::ScopeCreep, 5),
    ] {
        set_fight(
            &game,
            HudView {
                boss_name: Some(kind),
                boss_hp_pct: 100,
                ..arena()
            },
            false,
        );
        mock::set_ms(at);
        app.tick();
        assert_eq!(
            loop_ids(&trace.0.borrow(), true),
            cues_of(Set::boss(variant, 1)),
            "{kind:?}"
        );
        at += u64::from(set_timing(Set::boss(variant, 1)).bar_ms) + 10;
        trace.0.borrow_mut().clear();
    }
}

#[test]
fn the_director_plays_the_transition_cues_once() {
    let (mut app, game, audio, trace, _clock) = traced!();
    director::start(&audio, Set::BATTLE, 0);
    let bar = u64::from(set_timing(Set::BATTLE).bar_ms);
    set_fight(&game, arena(), false);

    // Pause: the stinger now, the battle set stops on the bar line.
    trace.0.borrow_mut().clear();
    set_fight(&game, arena(), true);
    mock::set_ms(400);
    app.tick();
    assert_eq!(transitions(&trace.0.borrow()), [PAUSE]);
    assert!(loop_ids(&trace.0.borrow(), false).is_empty());
    mock::set_ms(bar + 10);
    app.tick();
    assert_eq!(loop_ids(&trace.0.borrow(), false), cues_of(Set::BATTLE));
    assert_eq!(transitions(&trace.0.borrow()), [PAUSE]);

    // Resume: the stinger and the set again, at once.
    trace.0.borrow_mut().clear();
    set_fight(&game, arena(), false);
    let resumed = bar + 500;
    mock::set_ms(resumed);
    app.tick();
    assert_eq!(transitions(&trace.0.borrow()), [RESUME]);
    assert_eq!(loop_ids(&trace.0.borrow(), true), cues_of(Set::BATTLE));

    // The shop: a chime, and the shop set on the next bar line.
    trace.0.borrow_mut().clear();
    let shop = HudView {
        phase: Phase::Shop,
        ..arena()
    };
    set_fight(&game, shop, false);
    mock::set_ms(resumed + 400);
    app.tick();
    assert_eq!(transitions(&trace.0.borrow()), [SHOP_ENTER]);
    assert!(loop_ids(&trace.0.borrow(), true).is_empty());
    set_fight(&game, shop, false);
    mock::set_ms(resumed + bar + 10);
    app.tick();
    assert_eq!(loop_ids(&trace.0.borrow(), true), cues_of(Set::SHOP));
    trace.0.borrow_mut().clear();
    set_fight(&game, shop, false);
    mock::set_ms(resumed + bar * 3);
    app.tick();
    assert!(
        transitions(&trace.0.borrow()).is_empty(),
        "the chime plays once"
    );
}

#[test]
fn the_director_ramps_the_battle_layers() {
    let (mut app, game, audio, trace, _clock) = traced!();
    director::start(&audio, Set::BATTLE, 0);
    // A quiet frame first, so the ramps start from the top of the wave.
    set_fight(&game, arena(), false);
    mock::set_ms(1_000);
    app.tick();
    // Then a fight at its hottest: the wave nearly over, a full crowd.
    let hot = HudView {
        time_left_tenths: 20,
        enemy_count: 40,
        hp: 60,
        ..arena()
    };
    let mut square: Vec<u8> = Vec::new();
    let mut triangle: Vec<u8> = Vec::new();
    let mut sine: Vec<u8> = Vec::new();
    let mut gains: Vec<[u16; 3]> = Vec::new();
    for frame in 0..130_u64 {
        set_fight(&game, hot, false);
        trace.0.borrow_mut().clear();
        mock::set_ms(1_016 + frame * 16);
        app.tick();
        gains.push(director::gains().0);
        let commands = trace.0.borrow();
        if frame == 0 {
            // The first frame is only the first step of the ramp.
            for gain in tone_gains(&commands, Waveform::Square) {
                assert!(gain <= 3, "the arpeggio jumped in at {gain}");
            }
        }
        if let Some(gain) = tone_gains(&commands, Waveform::Square).into_iter().max() {
            square.push(gain);
        }
        if let Some(gain) = tone_gains(&commands, Waveform::Triangle).into_iter().max() {
            triangle.push(gain);
        }
        if let Some(gain) = tone_gains(&commands, Waveform::Sine).into_iter().max() {
            sine.push(gain);
        }
    }
    assert!(square.len() >= 10, "one tone per arpeggio note: {square:?}");
    // A ramp, not a jump: every layer gain climbs, by one step a frame, and
    // the arpeggio is in first, the lead next, the high layer last.
    for (frame, pair) in gains.windows(2).enumerate() {
        for slot in 0..3 {
            assert!(
                pair[1][slot] >= pair[0][slot] && pair[1][slot] - pair[0][slot] <= 2,
                "layer {slot} at frame {frame}: {} then {}",
                pair[0][slot],
                pair[1][slot]
            );
        }
    }
    // Each layer settles at the gain this intensity asks for; the high
    // layer, with the lowest goal, gets there first.
    let goals = layer_goals(intensity_target(&hot), false, false);
    let last = gains[gains.len() - 1];
    assert!(
        last[0] >= goals[0] - 2 && last[1] >= goals[1] - 2,
        "{last:?} against {goals:?}"
    );
    assert_eq!(last[2], goals[2], "{last:?} against {goals:?}");
    // A long lead note is struck again each sixteenth, softer each time, so
    // look at the loudest of the recent strikes, not the last one.
    let recent = |levels: &[u8]| levels.iter().rev().take(8).copied().max().unwrap_or(0);
    assert!(recent(&square) >= 40, "{square:?}");
    assert!(recent(&triangle) >= 60, "{triangle:?}");
    assert!(recent(&sine) >= 20, "{sine:?}");

    // A level-up fades the sequenced layers out and keeps the bass and drums.
    let level_up = HudView {
        phase: Phase::LevelUp,
        ..hot
    };
    for frame in 0..90_u64 {
        set_fight(&game, level_up, false);
        trace.0.borrow_mut().clear();
        mock::set_ms(3_200 + frame * 16);
        app.tick();
    }
    let commands = trace.0.borrow();
    assert!(
        commands
            .iter()
            .all(|command| !matches!(command, AudioCommand::Tone { .. }))
    );
    assert!(loop_ids(&commands, true).is_empty());
}

#[test]
fn the_heartbeat_fades_in_at_low_health() {
    let (mut app, game, audio, trace, _clock) = traced!();
    director::start(&audio, Set::BATTLE, 0);
    let beat = |commands: &[AudioCommand]| -> Vec<u8> {
        commands
            .iter()
            .filter_map(|command| match command {
                AudioCommand::Tone { tone, .. } if tone.pitch < 50 => Some(tone.gain),
                _ => None,
            })
            .collect()
    };
    let healthy = HudView {
        time_left_tenths: 200,
        enemy_count: 0,
        hp: 70,
        ..arena()
    };
    let mut beats: Vec<u8> = Vec::new();
    for frame in 0..60_u64 {
        set_fight(&game, healthy, false);
        trace.0.borrow_mut().clear();
        mock::set_ms(1_000 + frame * 16);
        app.tick();
        beats.extend(beat(&trace.0.borrow()));
    }
    assert!(
        beats.is_empty(),
        "no heartbeat above a quarter health: {beats:?}"
    );

    let dying = HudView { hp: 8, ..healthy };
    for frame in 0..90_u64 {
        set_fight(&game, dying, false);
        trace.0.borrow_mut().clear();
        mock::set_ms(2_000 + frame * 16);
        app.tick();
        beats.extend(beat(&trace.0.borrow()));
    }
    assert!(beats.len() >= 3, "two thumps every 800 ms: {beats:?}");
    assert!(
        beats[0] < 60 && beats[beats.len() - 1] >= 100,
        "it should fade in: {beats:?}"
    );
}

#[test]
fn intensity_follows_the_fight() {
    let base = arena();
    let late = HudView {
        time_left_tenths: 30,
        ..base
    };
    let crowded = HudView {
        enemy_count: 30,
        ..base
    };
    let hurt = HudView { hp: 40, ..base };
    assert!(intensity_target(&late) > intensity_target(&base));
    assert!(intensity_target(&crowded) > intensity_target(&base));
    assert!(intensity_target(&hurt) > intensity_target(&base));
    let worst = HudView {
        wave: 1,
        time_left_tenths: 0,
        enemy_count: 200,
        hp: 1,
        max_hp: 100,
        ..base
    };
    assert!(intensity_target(&worst) >= 250);
    let calm = HudView {
        time_left_tenths: 1_000,
        enemy_count: 0,
        hp: 100,
        ..base
    };
    assert_eq!(intensity_target(&calm), 0);
}

#[test]
fn the_harmony_holds() {
    fn chord_parts(parts: &[(CueId, &[Chord])]) {
        for (cue, chords) in parts {
            let score = score_of(*cue);
            let bar = score.length_ticks / chords.len() as u16;
            for note in score.notes {
                let chord = chords[(note.start_ticks / bar) as usize];
                let class = note.pitch % 12;
                let in_chord =
                    class == chord.bass % 12 || chord.tones.iter().any(|tone| tone % 12 == class);
                assert!(in_chord, "{cue:?} plays pitch class {class} over {chord:?}");
            }
        }
    }
    fn scale_parts(parts: &[(CueId, &[u8])]) {
        for (cue, scale) in parts {
            for note in notes_of(*cue) {
                assert!(
                    scale.contains(&(note.pitch % 12)),
                    "{cue:?} plays pitch class {} outside its scale",
                    note.pitch % 12
                );
            }
        }
    }
    chord_parts(&[
        (MUSIC, &MENU_CHORDS),
        (MENU_PAD, &MENU_CHORDS),
        (MENU_BASS, &MENU_CHORDS),
        (BATTLE_BASS, &BATTLE_CHORDS),
        (SHOP_ARP, &SHOP_CHORDS),
    ]);
    scale_parts(&[
        (MENU_LEAD, &MENU_SCALE),
        (SHOP_BASS, &SHOP_SCALE),
        (SHOP_LEAD, &SHOP_SCALE),
    ]);
    // The battle's sequenced layers: arpeggio and high layer in the chords,
    // lead in the scale.
    let bar = u64::from(set_timing(Set::BATTLE).bar_ms) * u64::from(TPS) / 1_000;
    for line in [&music::BATTLE_ARP_NOTES[..], &music::BATTLE_HIGH_NOTES[..]] {
        for note in line {
            let chord = BATTLE_CHORDS[(u64::from(note.start_ticks) / bar) as usize];
            let class = note.pitch % 12;
            assert!(
                class == chord.bass % 12 || chord.tones.iter().any(|tone| tone % 12 == class),
                "a sequenced layer plays {class} over {chord:?}"
            );
        }
    }
    for note in music::BATTLE_LEAD_NOTES.iter() {
        assert!(BATTLE_SCALE.contains(&(note.pitch % 12)));
    }
    // The Boss themes, each in its own key: variants 0, 4, 9, 10, 11, 12 are
    // unshifted. The bass may lean on the flat second, tritone, and fifth.
    for (index, spec, scale) in [
        (0_u8, &MID, &MID_SCALE[..]),
        (4, &MAIN, &MAIN_SCALE[..]),
        (9, &music::AUDIT, &music::AUDIT_SCALE[..]),
        (10, &music::NASDAQ, &music::NASDAQ_SCALE[..]),
        (11, &music::VOID404, &music::VOID404_SCALE[..]),
        (12, &music::MONOLITH, &music::MONOLITH_SCALE[..]),
    ] {
        let bar = u64::from(spec.bar_ticks);
        for slot in [0, 4, 5] {
            for note in notes_of(boss(index, slot)) {
                let chord = spec.chords[(u64::from(note.start_ticks) / bar) as usize];
                let class = note.pitch % 12;
                let root = chord.bass % 12;
                let allowed = class == root
                    || class == (root + 1) % 12
                    || class == (root + 7) % 12
                    || class == (root + 6) % 12
                    || chord.tones.iter().any(|tone| tone % 12 == class);
                assert!(
                    allowed,
                    "boss {index} slot {slot} plays {class} over {chord:?}"
                );
            }
        }
        for note in notes_of(boss(index, 2)) {
            assert!(
                scale.contains(&(note.pitch % 12)),
                "boss {index} lead plays {} outside its scale",
                note.pitch % 12
            );
        }
    }
}

#[test]
fn the_target_sets_follow_the_screen() {
    let calm = arena();
    for screen in [Screen::Title, Screen::CharSelect, Screen::WeaponSelect] {
        assert_eq!(target_set(screen, &calm, false), Set::MENU);
    }
    assert_eq!(target_set(Screen::Results, &calm, false), Set::NONE);
    assert_eq!(target_set(Screen::Arena, &calm, false), Set::BATTLE);
    let level_up = HudView {
        phase: Phase::LevelUp,
        ..calm
    };
    assert_eq!(target_set(Screen::Arena, &level_up, false), Set::BATTLE);
    assert_eq!(target_set(Screen::Arena, &calm, true), Set::NONE);
    let shop = HudView {
        phase: Phase::Shop,
        ..calm
    };
    assert_eq!(target_set(Screen::Arena, &shop, false), Set::SHOP);
    for phase in [Phase::Victory, Phase::Defeat] {
        let over = HudView { phase, ..calm };
        assert_eq!(target_set(Screen::Arena, &over, false), Set::NONE);
    }
    let boss = HudView {
        boss_name: Some(EnemyId::Tyrant),
        boss_hp_pct: 50,
        ..calm
    };
    assert_eq!(target_set(Screen::Arena, &boss, false), Set::boss(3, 2));
    // Endgame BossRole routing overrides underlying hull (`Tyrant`, `Golem`, `Undefined404` morphs).
    for (role, hull, expected) in [
        (crate::sim::BossRole::DebtCollector, EnemyId::Tyrant, 9),
        (crate::sim::BossRole::NasdaqBehemoth, EnemyId::Tyrant, 10),
        (crate::sim::BossRole::Undefined404, EnemyId::Butcher, 11),
        (crate::sim::BossRole::Undefined404, EnemyId::Golem, 11),
        (crate::sim::BossRole::LegacyMonolith, EnemyId::Golem, 12),
    ] {
        let special = HudView {
            boss_name: Some(hull),
            boss_role: role,
            boss_hp_pct: 80,
            ..calm
        };
        assert_eq!(
            target_set(Screen::Arena, &special, false),
            Set::boss(expected, 1)
        );
    }
    assert_eq!(results_cue(Screen::Results, true), Some(RESULTS_WIN));
    assert_eq!(results_cue(Screen::Results, false), Some(RESULTS_LOSE));
    assert_eq!(results_cue(Screen::Arena, true), None);
}

// ---- volumes and camera beats ----

fn bus_gains(commands: &[AudioCommand], target: MixBus) -> Vec<u8> {
    commands
        .iter()
        .filter_map(|command| match command {
            AudioCommand::SetBusGain { bus, gain } if *bus == target => Some(*gain),
            _ => None,
        })
        .collect()
}

#[test]
fn sfx_and_voice_volume_scale_live_through_mix_buses() {
    set_volumes(100, 100);
    assert_eq!(sfx_gain(), 255);
    assert_eq!(cue_for(&SimEvent::PlayerDied), Some(PLAYER_DEATH));
    assert_eq!(low_hp_warning(5, 100, 0), Some(LOW_HP));

    // Half volume (~-6 dB) rendered through AudioMixer's MixBus::SFX.
    let full = dba(&first_pass(PLAYER_DEATH));
    let mut half_mix = mixer();
    half_mix
        .apply(AudioCommand::SetBusGain {
            bus: MixBus::SFX,
            gain: 127,
        })
        .unwrap();
    play(&mut half_mix, PLAYER_DEATH, u8::MAX);
    let mut half_pcm = vec![0_i16; samples(score_of(PLAYER_DEATH))];
    half_mix.render_mono(&mut half_pcm);
    assert!(dba(&half_pcm) < full - 4.0);

    // Zero SFX bus renders complete silence.
    let mut silent_mix = mixer();
    silent_mix
        .apply(AudioCommand::SetBusGain {
            bus: MixBus::SFX,
            gain: 0,
        })
        .unwrap();
    play(&mut silent_mix, PLAYER_DEATH, u8::MAX);
    let mut silent_pcm = vec![0_i16; samples(score_of(PLAYER_DEATH))];
    silent_mix.render_mono(&mut silent_pcm);
    assert_eq!(peak(&silent_pcm), 0);

    // Director forwards SFX volume changes live to both MixBus::SFX and MixBus::VOICE.
    let (mut app, game, audio, trace, _clock) = traced!();
    director::start(&audio, Set::MENU, 0);
    trace.0.borrow_mut().clear();
    set_volumes(100, 50);
    assert_eq!(sfx_gain(), 127);
    mock::set_ms(16);
    app.tick();
    assert_eq!(bus_gains(&trace.0.borrow(), MixBus::SFX), [127]);
    assert_eq!(bus_gains(&trace.0.borrow(), MixBus::VOICE), [127]);

    // Queued menu cues stay canonical base CueIds and route through MixBus::SFX.
    queue_ui(&game, UI_CONFIRM);
    let mut queued = [None; CUE_SLOTS];
    game.update(|state| queued = state.take_cues());
    assert_eq!(queued[0], Some(UI_CONFIRM));
    assert_eq!(cue_bus(UI_CONFIRM), MixBus::SFX);

    // Out-of-range levels clamp cleanly to 100%.
    set_volumes(200, 200);
    assert_eq!(music_gain(), 255);
    assert_eq!(sfx_gain(), 255);
    set_volumes(100, 100);
}

#[test]
fn the_music_volume_updates_music_bus_immediately_without_restarting_loops() {
    let (mut app, game, audio, trace, _clock) = traced!();
    director::start(&audio, Set::BATTLE, 0);
    set_fight(&game, arena(), false);
    mock::set_ms(1_000);
    app.tick();
    let bar = u64::from(set_timing(Set::BATTLE).bar_ms);
    set_volumes(40, 100);
    // Mid-bar: MixBus::MUSIC updates immediately without stopping or restarting the loops!
    trace.0.borrow_mut().clear();
    mock::set_ms(1_000 + bar / 2);
    app.tick();
    assert_eq!(bus_gains(&trace.0.borrow(), MixBus::MUSIC), [102]);
    assert!(loop_ids(&trace.0.borrow(), true).is_empty());
    assert!(loop_ids(&trace.0.borrow(), false).is_empty());

    // Zero silences MixBus::MUSIC immediately too.
    trace.0.borrow_mut().clear();
    set_volumes(0, 100);
    mock::set_ms(1_000 + bar / 2 + 16);
    app.tick();
    assert_eq!(bus_gains(&trace.0.borrow(), MixBus::MUSIC), [0]);
    set_volumes(100, 100);
}

#[test]
fn the_camera_beats_map_to_their_cues() {
    let boss = EnemyId::Butcher;
    assert_eq!(cine_cue(Cine::None), None);
    assert_eq!(
        cine_cue(Cine::BossIntro { boss, major: true }),
        Some(BOSS_INTRO)
    );
    assert_eq!(
        cine_cue(Cine::PhaseBeat { boss, phase: 2 }),
        Some(PHASE_BEAT_2)
    );
    assert_eq!(
        cine_cue(Cine::PhaseBeat { boss, phase: 3 }),
        Some(PHASE_BEAT_3)
    );
    assert_eq!(cine_cue(Cine::PhaseBeat { boss, phase: 1 }), None);
    assert_eq!(cine_cue(Cine::BossDeath { boss }), Some(BOSS_DEATH_CINE));
    // Lengths.
    assert_eq!(score_of(BOSS_WARN).length_ticks, 900);
    assert_eq!(score_of(BOSS_INTRO).length_ticks, 1170);
    assert_eq!(score_of(BOSS_DEATH_CINE).length_ticks, 1760);
    // The two phase stingers are different lines, not one cue twice.
    assert_ne!(notes_of(PHASE_BEAT_2), notes_of(PHASE_BEAT_3));
    // No clipping at full level.
    for cue in [
        BOSS_WARN,
        BOSS_INTRO,
        PHASE_BEAT_2,
        PHASE_BEAT_3,
        BOSS_DEATH_CINE,
    ] {
        assert!(peak(&first_pass(cue)) < 32_767, "{cue:?}");
    }
}

#[test]
fn a_camera_beat_replaces_the_plain_boss_cue() {
    let boss = EnemyId::Butcher;
    let spawned = SimEvent::BossSpawned { kind: boss };
    let killed = SimEvent::EnemyKilled {
        uid: 1,
        kind: boss,
        x: fixed(0.0_f32),
        y: fixed(0.0_f32),
        boss: true,
    };
    assert_eq!(cue_for(&spawned), Some(BOSS_SPAWN));
    assert_eq!(cue_for(&killed), Some(BOSS_DEATH));
    let _ = cine_cue(Cine::BossIntro { boss, major: false });
    let _ = cine_cue(Cine::BossDeath { boss });
    assert_eq!(cue_for(&spawned), None);
    assert_eq!(cue_for(&killed), None);
    // Two seconds later the plain cues are back.
    assert_eq!(cue_at(&spawned, now_ms() + 2_100), Some(BOSS_SPAWN));
    assert_eq!(cue_at(&killed, now_ms() + 2_100), Some(BOSS_DEATH));
}

#[test]
fn a_boss_intro_ducks_only_music_bus_and_swells_back() {
    set_volumes(100, 100);
    let (mut app, game, audio, trace, _clock) = traced!();
    director::start(&audio, Set::BATTLE, 0);
    set_fight(&game, arena(), false);
    mock::set_ms(1_000);
    app.tick();
    trace.0.borrow_mut().clear();
    // The beat returns plain BOSS_INTRO (SFX bus stays untouched!) and ducks MixBus::MUSIC.
    assert_eq!(
        cine_cue(Cine::BossIntro {
            boss: EnemyId::Butcher,
            major: true
        }),
        Some(BOSS_INTRO)
    );
    app.tick();
    assert_eq!(
        bus_gains(&trace.0.borrow(), MixBus::MUSIC),
        [director::DUCK_MUSIC_GAIN]
    );
    assert!(bus_gains(&trace.0.borrow(), MixBus::SFX).is_empty());
    // It holds through the name card, then swells back to full.
    for frame in 1..140_u64 {
        set_fight(&game, arena(), false);
        mock::set_ms(1_000 + frame * 16);
        app.tick();
    }
    let gains = bus_gains(&trace.0.borrow(), MixBus::MUSIC);
    assert_eq!(gains.last(), Some(&255), "{gains:?}");
    let rise = &gains[gains.len() - director::INTRO_SWELL_MS as usize / 16..];
    assert!(rise.windows(2).all(|pair| pair[1] >= pair[0]), "{rise:?}");
}

#[test]
fn a_boss_death_silences_the_music_and_brings_it_back() {
    set_volumes(100, 100);
    let (mut app, game, audio, trace, _clock) = traced!();
    director::start(&audio, Set::BATTLE, 0);
    set_fight(&game, arena(), false);
    mock::set_ms(1_000);
    app.tick();
    trace.0.borrow_mut().clear();
    assert_eq!(
        cine_cue(Cine::BossDeath {
            boss: EnemyId::Butcher
        }),
        Some(BOSS_DEATH_CINE)
    );
    app.tick();
    assert_eq!(
        bus_gains(&trace.0.borrow(), MixBus::MUSIC),
        [director::DUCK_MUSIC_GAIN]
    );
    // On the next bar line the loops stop, and no sequenced note is struck.
    let bar = u64::from(set_timing(Set::BATTLE).bar_ms);
    set_fight(&game, arena(), false);
    mock::set_ms(bar * 2 - 20);
    app.tick();
    assert_eq!(loop_ids(&trace.0.borrow(), false), cues_of(Set::BATTLE));
    for frame in 0..6_u64 {
        set_fight(&game, arena(), false);
        mock::set_ms(bar * 2 - 4 + frame * 16);
        app.tick();
        assert!(
            trace
                .0
                .borrow()
                .iter()
                .all(|command| !matches!(command, AudioCommand::Tone { .. })),
            "the sequenced layers should be silent"
        );
    }
    // When the beat is over the music returns at full level.
    set_fight(&game, arena(), false);
    mock::set_ms(1_000 + director::DEATH_BEAT_MS + 32);
    app.tick();
    assert_eq!(loop_ids(&trace.0.borrow(), true), cues_of(Set::BATTLE));
    assert_eq!(
        bus_gains(&trace.0.borrow(), MixBus::MUSIC).last(),
        Some(&255)
    );
}

#[test]
fn a_camera_phase_beat_stands_in_for_the_directors_stinger() {
    let (mut app, game, audio, trace, _clock) = traced!();
    director::start(&audio, Set::BATTLE, 0);
    let boss = HudView {
        boss_name: Some(EnemyId::Butcher),
        boss_hp_pct: 60,
        ..arena()
    };
    set_fight(&game, boss, false);
    mock::set_ms(1_000);
    app.tick();
    // Without a camera beat the director raises its own stinger.
    assert!(cue_ids(&trace.0.borrow(), true).contains(&BOSS_PHASE));
    // With one, it does not.
    let _ = cine_cue(Cine::PhaseBeat {
        boss: EnemyId::Butcher,
        phase: 2,
    });
    trace.0.borrow_mut().clear();
    set_fight(&game, boss, false);
    mock::set_ms(1_000 + 16);
    app.tick();
    assert!(!cue_ids(&trace.0.borrow(), true).contains(&BOSS_PHASE));
}

#[test]
fn concurrent_boss_handoff_never_falsely_fires_boss_phase_stinger() {
    let (mut app, game, audio, trace, _clock) = traced!();
    director::start(&audio, Set::boss(9, 1), 0);
    // DebtCollector (`variant 9`, Phase 1) is currently tracked by the director.
    let collector = HudView {
        boss_name: Some(EnemyId::Tyrant),
        boss_role: crate::sim::BossRole::DebtCollector,
        boss_phase: 1,
        boss_hp_pct: 80,
        ..arena()
    };
    set_fight(&game, collector, false);
    mock::set_ms(100);
    app.tick();
    trace.0.borrow_mut().clear();

    // DebtCollector dies and HUD immediately hands off to a surviving Butcher
    // already in Phase 2 (`variant 0`, `phase 2`): must NOT fire `BOSS_PHASE`!
    let survivor = HudView {
        boss_name: Some(EnemyId::Butcher),
        boss_role: crate::sim::BossRole::Standard,
        boss_phase: 2,
        boss_hp_pct: 55,
        ..arena()
    };
    set_fight(&game, survivor, false);
    mock::set_ms(116);
    app.tick();
    assert!(
        !cue_ids(&trace.0.borrow(), true).contains(&BOSS_PHASE),
        "handoff from variant 9 -> variant 0 must not trigger a false BOSS_PHASE stinger"
    );

    // Later, when the SAME surviving Butcher enters Phase 3, `BOSS_PHASE` fires cleanly.
    trace.0.borrow_mut().clear();
    set_fight(
        &game,
        HudView {
            boss_phase: 3,
            boss_hp_pct: 25,
            ..survivor
        },
        false,
    );
    mock::set_ms(132);
    app.tick();
    assert!(cue_ids(&trace.0.borrow(), true).contains(&BOSS_PHASE));
}

#[test]
fn impact_audio_merges_contacts_and_protects_counter_windows() {
    use crate::sim::{Contact, Surface};
    let mut mix = CombatAudio::default();
    let mut cues = crate::model::CueQueue::default();
    let z = Fixed::ZERO;
    let hit = |d| SimEvent::EnemyHit {
        uid: 1,
        x: z,
        y: z,
        amount: Fixed::from_int(d),
        crit: false,
        weapon: None,
    };
    let info = |surface| {
        Some(Contact {
            surface,
            direction: [z, z],
            cycle: z,
            heavy: false,
        })
    };
    mix.collect(&hit(2), info(Surface::Soft));
    mix.collect(&hit(5), info(Surface::Metal));
    mix.collect(&hit(1), info(Surface::Crystal));
    mix.flush(0, &mut cues);
    let first = cues.take();
    assert_eq!(first[0], Some(CONTACT_METAL));
    assert!(first[1].is_none());
    mix.collect(&hit(1), info(Surface::Soft));
    mix.flush(49, &mut cues);
    assert!(cues.take()[0].is_none());
    for _ in 0..CUE_SLOTS {
        cues.push(RANGED_SHOT);
    }
    mix.collect(&hit(1), info(Surface::Crystal));
    mix.collect(&SimEvent::WeakpointHit { x: z, y: z }, None);
    mix.collect(&SimEvent::JustDodge { x: z, y: z }, None);
    mix.collect(&SimEvent::BossStaggered { uid: 1, x: z, y: z }, None);
    mix.flush(50, &mut cues);
    let picked = cues.take();
    assert_eq!(
        picked[..3],
        [Some(STAGGER), Some(JUST_DODGE), Some(CONTACT_CRYSTAL)]
    );
    for (event, cue) in [
        (SimEvent::JustDodge { x: z, y: z }, JUST_DODGE),
        (SimEvent::BossStaggered { uid: 1, x: z, y: z }, STAGGER),
        (SimEvent::WeakpointHit { x: z, y: z }, WEAKPOINT),
    ] {
        assert_eq!(cue_at(&event, 0), Some(cue));
        assert_ne!(notes_of(cue), notes_of(CRIT));
    }
}

#[test]
fn equipment_and_pickups_have_distinct_feedback_at_every_volume() {
    let z = Fixed::ZERO;
    for (weapon, expected) in [
        (WeaponId::Missile, RANGED_SHOT),
        (WeaponId::ShortArrow, BOW),
        (WeaponId::BurstShell, VOLLEY),
        (WeaponId::Fireball, FLAME),
        (WeaponId::IceShard, FROST),
        (WeaponId::SparkOrb, SPARK),
        (WeaponId::SpiralDanmaku, ORB),
        (WeaponId::KeyboardWarrior, KEYCAP),
        (WeaponId::LaserBeam, BEAM),
    ] {
        let shot = SimEvent::ShotFired {
            weapon,
            slot: 0,
            x: z,
            y: z,
            aim: z,
        };
        assert_eq!(cue_at(&shot, 0), Some(expected));
    }
    assert_eq!(combat::swing(WeaponId::Sweep, false), SLASH);
    assert_eq!(combat::swing(WeaponId::HeavyClub, false), SWING);
    for (kind, expected) in [
        (crate::sim::PickupKind::Health, HEAL),
        (crate::sim::PickupKind::Crate, CRATE),
        (crate::sim::PickupKind::Material, PICKUP),
    ] {
        assert_eq!(
            cue_at(
                &SimEvent::Pickup {
                    kind,
                    x: z,
                    y: z,
                    value: 1
                },
                0
            ),
            Some(expected)
        );
    }
    for (kind, expected) in [
        (crate::sim::PropSurpriseKind::Coins, PICKUP),
        (crate::sim::PropSurpriseKind::Jackpot, CRATE),
        (crate::sim::PropSurpriseKind::Recovery, HEAL),
        (crate::sim::PropSurpriseKind::GearCrate, CRATE),
        (crate::sim::PropSurpriseKind::GearPedestal, CRATE),
        (crate::sim::PropSurpriseKind::Ambush, GRAZE_D),
        (crate::sim::PropSurpriseKind::AmbushElite, WEAKPOINT),
    ] {
        assert_eq!(
            cue_at(&SimEvent::PropSurprise { kind, x: z, y: z }, 0),
            Some(expected)
        );
    }
    assert_eq!(cue_at(&SimEvent::BossDomeChime, 0), Some(BOSS_DOME_CHIME));
    assert_eq!(
        cue_at(&SimEvent::BossQuenchSizzle, 0),
        Some(BOSS_QUENCH_SIZZLE)
    );
    assert_eq!(
        cue_at(&SimEvent::BossPieCue { ratchet: false }, 0),
        Some(BOSS_PIE_CHARGE)
    );
    assert_eq!(
        cue_at(&SimEvent::BossPieCue { ratchet: true }, 0),
        Some(BOSS_LASER_CLICK)
    );
    assert_eq!(cue_at(&SimEvent::BossBallBounce, 1_000), Some(BOSS_BASKET));
    for cue in [BOSS_DOME_CHIME, BOSS_QUENCH_SIZZLE, BOSS_PIE_CHARGE] {
        assert!(!sfx::find_cue(cue).score.notes.is_empty());
    }
    let (_app, game, _audio, _trace, _clock) = traced!();
    set_volumes(100, 50);
    game.update(|state| {
        state.cues.push(UI_MOVE);
        state.cues.push(BLAST);
        state.cues.push(ABILITY);
        let queued = state.take_cues();
        for (i, id) in [UI_MOVE, BLAST, ABILITY].into_iter().enumerate() {
            assert_eq!(queued[i], Some(id));
        }
    });
    set_volumes(100, 100);
}

#[test]
fn simultaneous_volleys_rotate_and_explosions_share_one_cooldown() {
    let mut mix = CombatAudio::default();
    let mut cues = crate::model::CueQueue::default();
    let z = Fixed::ZERO;
    let mut volley = |now| {
        for _ in 0..2 {
            for (slot, weapon) in [(4, WeaponId::Fireball), (0, WeaponId::Missile)] {
                assert!(mix.collect(
                    &SimEvent::ShotFired {
                        slot,
                        weapon,
                        x: z,
                        y: z,
                        aim: z
                    },
                    None
                ));
            }
            for radius in [42, 123, 64] {
                assert!(mix.collect(
                    &SimEvent::Explosion {
                        x: z,
                        y: z,
                        radius: Fixed::from_int(radius),
                        friendly: true,
                    },
                    None
                ));
            }
        }
        mix.flush(now, &mut cues);
        cues.take().into_iter().flatten().collect::<Vec<_>>()
    };
    assert_eq!(volley(0), [BIG_BLAST, RANGED_SHOT]);
    assert!(volley(44).is_empty());
    assert_eq!(volley(45), [FLAME]);
    assert_eq!(volley(90), [RANGED_SHOT]);
    assert_eq!(volley(105), [BIG_BLAST]);
    assert_eq!(volley(135), [FLAME]);
    mix.flush(1000, &mut cues);
    assert!(cues.take().iter().all(Option::is_none));
}

#[test]
fn opening_a_floor_plays_one_entrance_without_delaying_the_next_input() {
    let (_app, game, _audio, _trace, _clock) = traced!();
    set_volumes(100, 65);
    game.update(|g| {
        g.take_cues();
        g.cues.push(UI_CONFIRM);
        g.cues.push(WAVE_START);
        g.cues.push(WAVE_START);
        g.cues.push(PICKUP);
        assert_eq!(
            &g.take_cues()[..4],
            &[Some(UI_CONFIRM), Some(WAVE_START), Some(PICKUP), None]
        );
        g.cues.push(UI_CONFIRM);
        assert_eq!(g.take_cues()[0], Some(UI_CONFIRM));
    });
    set_volumes(100, 100);
}

#[test]
fn tower_calm_is_drumless_and_selected_for_empty_tower_rooms() {
    let mut layers = [Layer::NONE; MAX_LAYERS];
    let count = set_layers(Set::TOWER_CALM, &mut layers);
    assert_eq!(
        count, 1,
        "TOWER_CALM must use a single drumless bass groove"
    );
    assert_eq!(layers[0].cue, BATTLE_BASS);
    assert_eq!(layers[0].gain, 76);
    assert!(
        layers[..count].iter().all(|l| l.cue != BATTLE_DRUMS),
        "TOWER_CALM must never include BATTLE_DRUMS"
    );
    // Shares BATTLE_TIMING for click-free bar-line transitions with Set::BATTLE.
    assert_eq!(
        set_timing(Set::TOWER_CALM).bar_ms,
        set_timing(Set::BATTLE).bar_ms
    );
    assert_eq!(
        set_timing(Set::TOWER_CALM).loop_ms,
        set_timing(Set::BATTLE).loop_ms
    );

    let empty_tower = HudView {
        tower_active: true,
        tower_floor: 2,
        enemy_count: 0,
        boss_name: None,
        phase: Phase::Arena,
        ..arena()
    };
    assert_eq!(
        target_set(Screen::Arena, &empty_tower, false),
        Set::TOWER_CALM
    );
    assert_eq!(intensity_target(&empty_tower), 0);

    // Engaging enemies immediately requests full Set::BATTLE with drums.
    let active_tower = HudView {
        enemy_count: 4,
        ..empty_tower
    };
    assert_eq!(target_set(Screen::Arena, &active_tower, false), Set::BATTLE);

    // Boss room overrides TOWER_CALM even if enemy_count momentarily reads 0.
    let boss_tower = HudView {
        boss_name: Some(EnemyId::TheDeadline),
        boss_hp_pct: 90,
        ..empty_tower
    };
    assert_eq!(
        target_set(Screen::Arena, &boss_tower, false),
        Set::boss(4, 1)
    );

    // Director swaps between TOWER_CALM and BATTLE cleanly on BATTLE_TIMING bar lines.
    let (mut app, game, audio, trace, _clock) = traced!();
    director::start(&audio, Set::TOWER_CALM, 0);
    set_fight(&game, empty_tower, false);
    mock::set_ms(16);
    app.tick();
    assert_eq!(loop_ids(&trace.0.borrow(), true), cues_of(Set::TOWER_CALM));

    let bar = u64::from(set_timing(Set::TOWER_CALM).bar_ms);
    trace.0.borrow_mut().clear();
    set_fight(&game, active_tower, false);
    mock::set_ms(bar + 8);
    app.tick();
    assert_eq!(loop_ids(&trace.0.borrow(), false), cues_of(Set::TOWER_CALM));
    assert_eq!(loop_ids(&trace.0.borrow(), true), cues_of(Set::BATTLE));

    // Clearing the room swaps back to drumless TOWER_CALM on the next bar line.
    trace.0.borrow_mut().clear();
    set_fight(&game, empty_tower, false);
    mock::set_ms(bar * 2 + 16);
    app.tick();
    assert_eq!(loop_ids(&trace.0.borrow(), false), cues_of(Set::BATTLE));
    assert_eq!(loop_ids(&trace.0.borrow(), true), cues_of(Set::TOWER_CALM));
}

#[test]
fn tower_combat_intensity_reaches_lead_and_high_layers() {
    let hot_tower = HudView {
        tower_active: true,
        tower_floor: 3,
        tower_lap: 0,
        enemy_count: 12,
        combo_tier: 2,
        debt_pct: 50,
        hp: 100,
        max_hp: 100,
        phase: Phase::Arena,
        ..HudView::default()
    };
    let intensity = intensity_target(&hot_tower);
    assert!(
        intensity >= 190,
        "Tower 3F heated combat must reach >= 190 intensity, got {intensity}"
    );
    let goals = layer_goals(intensity, false, false);
    assert!(
        goals[0] > 0 && goals[1] > 0 && goals[2] > 0,
        "Tower combat must activate arp, lead, and high layers: {goals:?}"
    );

    // Scales cleanly across floors & pressure up to full 255 ceiling.
    let early = HudView {
        tower_floor: 1,
        enemy_count: 3,
        combo_tier: 0,
        debt_pct: 0,
        ..hot_tower
    };
    let peak = HudView {
        tower_floor: 4,
        tower_lap: 1,
        enemy_count: 16,
        combo_tier: 4,
        debt_pct: 80,
        ..hot_tower
    };
    assert!(intensity_target(&early) < intensity);
    assert_eq!(intensity_target(&peak), 255);
}

#[test]
fn new_v17_sfx_slots_and_prop_material_cues_map_cleanly() {
    use crate::data::{ActiveArtifactId, HotfixMacroId};
    use crate::sim::{ElementReactionKind, PropKind};

    let z = Fixed::ZERO;
    for (cue, id) in [
        (SURFACE_REACT, 24),
        (RING_FULL, 25),
        (MACRO_GAIN, 26),
        (VOID_ABSORB, 27),
        (DEBT_ALARM, 28),
        (GLASS_BREAK, 29),
    ] {
        assert_eq!(cue.get(), id);
        assert!(synth_bank().cue(cue).is_some(), "missing {cue:?}");
        assert!(!sfx::find_cue(cue).score.notes.is_empty());
    }

    assert_eq!(
        cue_at(
            &SimEvent::SurfaceReaction {
                kind: ElementReactionKind::BurningOil,
                x: z,
                y: z
            },
            0
        ),
        Some(SURFACE_REACT)
    );
    assert_eq!(cue_at(&SimEvent::RingFull, 0), Some(RING_FULL));
    assert_eq!(
        cue_at(
            &SimEvent::MacroGained {
                macro_id: HotfixMacroId::ALL[0]
            },
            0
        ),
        Some(MACRO_GAIN)
    );
    assert_eq!(
        cue_at(
            &SimEvent::VoidArtifactAbsorbed {
                artifact: ActiveArtifactId::ALL[0]
            },
            0
        ),
        Some(VOID_ABSORB)
    );
    assert_eq!(
        cue_at(&SimEvent::VoidStatsBoosted { stacks: 2 }, 0),
        Some(VOID_ABSORB)
    );
    for alarm in [
        SimEvent::TechDebtOverflow,
        SimEvent::OomFusion {
            x: z,
            y: z,
            absorbed: 240,
        },
        SimEvent::ShopRobbed { x: z, y: z },
        SimEvent::VaultBreached { x: z, y: z },
    ] {
        assert_eq!(cue_at(&alarm, 0), Some(DEBT_ALARM), "{alarm:?}");
    }

    // Material-aware prop shatter cues.
    for (kind, expected) in [
        (PropKind::CubiclePartition, GLASS_BREAK),
        (PropKind::Whiteboard, GLASS_BREAK),
        (PropKind::WaterDispenser, GLASS_BREAK),
        (PropKind::CryoTank, GLASS_BREAK),
        (PropKind::CoffeeMachine, GLASS_BREAK),
        (PropKind::TeaCart, GLASS_BREAK),
        (PropKind::LootServerBlue, CONTACT_METAL),
        (PropKind::CubicleDesk, CONTACT_METAL),
        (PropKind::ConferenceTable, CONTACT_METAL),
        (PropKind::TaskChair, CONTACT_METAL),
        (PropKind::Planter, CONTACT_SOFT),
        (PropKind::Archive, CONTACT_SOFT),
        (PropKind::Couch, CONTACT_SOFT),
    ] {
        assert_eq!(
            cue_at(&SimEvent::PropDestroyed { kind, x: z, y: z }, 0),
            Some(expected),
            "PropDestroyed({kind:?})"
        );
    }
}
