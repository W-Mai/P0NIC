//! The synthesised cue bank: every score is playable by the real mixer, ids
//! are unique, the event mapping only names cues that exist, and a cue queued
//! on a menu screen reaches the audio host through the step system.

use std::cell::RefCell;
use std::convert::Infallible;
use std::rc::Rc;

use mirui::app::plugins::AudioPlugin;
use mirui::audio::{AudioBank, AudioCommand, AudioMixer, AudioSink};
use mirui::core::model::ModelHandle;
use mirui::prelude::*;
use p0nic::audio::{self, CueId};
use p0nic::data::{EnemyId, ItemId, WAVE_COUNT, WeaponId};
use p0nic::install;
use p0nic::model::CUE_SLOTS;
use p0nic::sim::{PickupKind, SimEvent};

const SAMPLE_RATE: u32 = 22_050;

const ALL_CUES: [CueId; 18] = [
    audio::UI_MOVE,
    audio::UI_CONFIRM,
    audio::WAVE_START,
    audio::MELEE_HIT,
    audio::RANGED_SHOT,
    audio::ENEMY_DEATH,
    audio::PICKUP,
    audio::LEVEL_UP,
    audio::SHOP_BUY,
    audio::SHOP_SELL,
    audio::SHOP_REROLL,
    audio::PLAYER_HURT,
    audio::PLAYER_DEATH,
    audio::BOSS_SPAWN,
    audio::BOSS_DEATH,
    audio::VICTORY,
    audio::LOW_HP,
    audio::MUSIC,
];

#[test]
fn every_cue_id_is_unique_and_in_the_bank() {
    let bank = audio::audio_bank();
    let mut ids: Vec<u16> = bank.cues().iter().map(|cue| cue.id.get()).collect();
    let count = ids.len();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), count, "two cues share an id");
    assert_eq!(count, ALL_CUES.len());
    for id in ALL_CUES {
        assert!(bank.cue(id).is_some(), "{id:?} is missing from the bank");
    }
}

#[test]
fn scores_are_monophonic_lines_inside_their_length() {
    for cue in audio::audio_bank().cues() {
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
fn no_two_cues_sound_the_same() {
    let cues = audio::audio_bank().cues();
    for (index, first) in cues.iter().enumerate() {
        for second in &cues[index + 1..] {
            assert!(
                first.score.notes != second.score.notes,
                "{:?} and {:?} are the same line",
                first.id,
                second.id
            );
        }
    }
}

#[test]
fn the_mixer_renders_every_cue_and_releases_finished_voices() {
    let mut mixer = AudioMixer::<8>::new(audio::audio_bank(), SAMPLE_RATE).expect("sample rate");
    for cue in audio::audio_bank().cues() {
        let score = &cue.score;
        mixer
            .apply(AudioCommand::Play {
                cue: cue.id,
                gain: u8::MAX,
                bus: mirui::audio::MixBus::SFX,
                priority: mirui::audio::DEFAULT_VOICE_PRIORITY,
            })
            .expect("cue is in the bank");
        let samples = (u64::from(score.length_ticks) * u64::from(SAMPLE_RATE)
            / u64::from(score.ticks_per_second)) as usize;
        let mut pcm = vec![0_i16; samples];
        mixer.render_mono(&mut pcm);
        let peak = pcm.iter().map(|sample| i32::from(*sample).abs()).max();
        assert!(
            peak.is_some_and(|peak| peak > 500),
            "{:?} renders (near) silence: {peak:?}",
            cue.id
        );
        let mut tail = [0_i16; 64];
        mixer.render_mono(&mut tail);
        if score.looping {
            assert!(
                tail.iter().any(|sample| *sample != 0),
                "{:?} stopped instead of looping",
                cue.id
            );
        } else {
            assert!(
                tail.iter().all(|sample| *sample == 0),
                "{:?} outlives its score",
                cue.id
            );
        }
    }
}

#[test]
fn the_music_loop_keeps_one_voice() {
    let mut mixer = AudioMixer::<8>::new(audio::audio_bank(), SAMPLE_RATE).expect("sample rate");
    let play = AudioCommand::Play {
        cue: audio::MUSIC,
        gain: u8::MAX,
        bus: mirui::audio::MixBus::SFX,
        priority: mirui::audio::DEFAULT_VOICE_PRIORITY,
    };
    mixer.apply(play).expect("music is in the bank");
    mixer
        .apply(play)
        .expect("a second play does not restart it");
    assert_eq!(mixer.active_voice_count(), 1);
    let mut pcm = vec![0_i16; SAMPLE_RATE as usize * 20];
    mixer.render_mono(&mut pcm);
    assert_eq!(
        mixer.active_voice_count(),
        1,
        "the loop must still be playing"
    );
}

/// A payload value converted to its field's numeric type.
fn num<T>(value: impl Into<T>) -> T {
    value.into()
}

/// One event of every `SimEvent` variant with the cue it should raise. The
/// wave and floating-point fields go through `num` from an explicit `f32`,
/// so the fixtures hold
/// whether the simulation counts in `f32`, integers or `Fixed`.
fn event_table() -> Vec<(SimEvent, Option<CueId>)> {
    vec![
        (SimEvent::WaveStarted { wave: 1 }, Some(audio::WAVE_START)),
        (
            SimEvent::WaveCleared {
                wave: num(WAVE_COUNT),
            },
            Some(audio::VICTORY),
        ),
        (
            SimEvent::WaveCleared {
                wave: num(WAVE_COUNT - 1),
            },
            None,
        ),
        (
            SimEvent::EnemySpawned {
                uid: 1,
                kind: EnemyId::Chaser,
                x: num(0.0_f32),
                y: num(0.0_f32),
            },
            None,
        ),
        (
            SimEvent::EnemyHit {
                uid: 1,
                x: num(0.0_f32),
                y: num(0.0_f32),
                amount: num(0.0_f32),
                crit: false,
                weapon: Some(WeaponId::ShortClub),
            },
            None,
        ),
        (
            SimEvent::EnemyKilled {
                uid: 1,
                kind: EnemyId::Chaser,
                x: num(0.0_f32),
                y: num(0.0_f32),
                boss: false,
            },
            Some(audio::ENEMY_DEATH),
        ),
        (
            SimEvent::EnemyKilled {
                uid: 2,
                kind: EnemyId::Butcher,
                x: num(0.0_f32),
                y: num(0.0_f32),
                boss: true,
            },
            Some(audio::BOSS_DEATH),
        ),
        (
            SimEvent::PlayerHit {
                amount: num(0.0_f32),
                x: num(0.0_f32),
                y: num(0.0_f32),
            },
            Some(audio::PLAYER_HURT),
        ),
        (
            SimEvent::PlayerDodged {
                x: num(0.0_f32),
                y: num(0.0_f32),
            },
            Some(audio::DASH),
        ),
        (
            SimEvent::PlayerHealed {
                amount: num(0.0_f32),
            },
            None,
        ),
        (SimEvent::PlayerDied, Some(audio::PLAYER_DEATH)),
        (SimEvent::PlayerRevived, None),
        (
            SimEvent::MeleeSwing {
                slot: 0,
                weapon: WeaponId::ShortClub,
                x: num(0.0_f32),
                y: num(0.0_f32),
                aim: num(0.0_f32),
                arc: num(0.0_f32),
                thrust: false,
            },
            Some(audio::SWING),
        ),
        (
            SimEvent::ShotFired {
                slot: 0,
                weapon: WeaponId::Missile,
                x: num(0.0_f32),
                y: num(0.0_f32),
                aim: num(0.0_f32),
            },
            Some(audio::RANGED_SHOT),
        ),
        (
            SimEvent::EnemyShot {
                x: num(0.0_f32),
                y: num(0.0_f32),
            },
            None,
        ),
        (
            SimEvent::Explosion {
                x: num(0.0_f32),
                y: num(0.0_f32),
                radius: num(0.0_f32),
                friendly: true,
            },
            None,
        ),
        (
            SimEvent::Pickup {
                kind: PickupKind::Material,
                x: num(0.0_f32),
                y: num(0.0_f32),
                value: 1,
            },
            Some(audio::PICKUP),
        ),
        (SimEvent::LevelUp { level: 2 }, Some(audio::LEVEL_UP)),
        (
            SimEvent::BossSpawned {
                kind: EnemyId::Butcher,
            },
            Some(audio::BOSS_SPAWN),
        ),
        (
            SimEvent::BossPhase {
                kind: EnemyId::Butcher,
                phase: 1,
            },
            None,
        ),
        (SimEvent::ShopBought { offer: 0 }, Some(audio::SHOP_BUY)),
        (SimEvent::ShopSold, Some(audio::SHOP_SELL)),
        (SimEvent::ShopRerolled, Some(audio::SHOP_REROLL)),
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
                x0: num(0.0_f32),
                y0: num(0.0_f32),
                x1: num(0.0_f32),
                y1: num(0.0_f32),
                friendly: true,
            },
            None,
        ),
    ]
}

#[test]
fn cue_for_maps_every_event_variant() {
    let table = event_table();
    for (event, expected) in &table {
        assert_eq!(audio::cue_for(event), *expected, "{event:?}");
        if let Some(cue) = expected {
            assert!(audio::synth_bank().cue(*cue).is_some(), "{cue:?}");
        }
    }
}

#[test]
fn low_hp_warning_beeps_once_per_period() {
    let period = audio::LOW_HP_PERIOD;
    assert_eq!(audio::low_hp_warning(25, 100, 0), Some(audio::LOW_HP));
    assert_eq!(audio::low_hp_warning(1, 100, period), Some(audio::LOW_HP));
    assert_eq!(audio::low_hp_warning(25, 100, 1), None);
    assert_eq!(audio::low_hp_warning(26, 100, period), None);
    assert_eq!(audio::low_hp_warning(0, 100, 0), None);
    assert_eq!(audio::low_hp_warning(-5, 100, 0), None);
}

/// Records the commands the audio plugin forwards.
#[derive(Clone, Default)]
struct TraceSink(Rc<RefCell<Vec<AudioCommand>>>);

impl AudioSink for TraceSink {
    type Error = Infallible;

    fn start(&mut self, _bank: &'static AudioBank) -> Result<(), Self::Error> {
        Ok(())
    }

    fn submit(&mut self, command: AudioCommand) -> Result<(), Self::Error> {
        self.0.borrow_mut().push(command);
        Ok(())
    }
}

#[test]
fn a_queued_menu_cue_reaches_the_audio_sink() {
    let trace = TraceSink::default();
    let mut app = App::headless(400, 225);
    let game = install(&mut app);
    assert!(
        app.audio().is_none(),
        "this test needs the default build, which installs no audio host"
    );
    app.add_plugin(AudioPlugin::new(trace.clone(), audio::audio_bank()));
    app.tick();

    // The title screen never steps the simulation, so the step system must
    // still drain and play what the menu queued.
    audio::queue_ui(&game, audio::UI_CONFIRM);
    app.tick();

    let played: Vec<CueId> = trace
        .0
        .borrow()
        .iter()
        .filter_map(|command| match command {
            AudioCommand::Play { cue, .. } => Some(*cue),
            _ => None,
        })
        .collect();
    assert_eq!(played, [audio::UI_CONFIRM]);
    let mut left = [None; CUE_SLOTS];
    game.update(|state| left = state.take_cues());
    assert!(
        left.iter().all(Option::is_none),
        "the queue was not drained"
    );
}
