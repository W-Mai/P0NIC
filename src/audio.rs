//! Synthesised sound effects and music. Every cue is a static score, so audio
//! needs no asset files: the model maps simulation events to cue ids, the step
//! system hands them to the audio host, and `install` wires the host sink.

use mirui::audio::{AudioBank, AudioCue, NoteEvent, Score, Waveform};
use mirui::core::model::ModelHandle;
use mirui::prelude::*;

use crate::data::WAVE_COUNT;
use crate::model::{GameHandle, fixed};
use crate::sim::SimEvent;

/// Sound cue identifier handed to the audio host.
pub type CueId = mirui::audio::CueId;

pub const UI_MOVE: CueId = CueId::new(1);
pub const UI_CONFIRM: CueId = CueId::new(2);
pub const WAVE_START: CueId = CueId::new(3);
pub const MELEE_HIT: CueId = CueId::new(4);
pub const RANGED_SHOT: CueId = CueId::new(5);
pub const ENEMY_DEATH: CueId = CueId::new(6);
pub const PICKUP: CueId = CueId::new(7);
pub const LEVEL_UP: CueId = CueId::new(8);
pub const SHOP_BUY: CueId = CueId::new(9);
pub const SHOP_SELL: CueId = CueId::new(10);
pub const SHOP_REROLL: CueId = CueId::new(11);
pub const PLAYER_HURT: CueId = CueId::new(12);
pub const PLAYER_DEATH: CueId = CueId::new(13);
pub const BOSS_SPAWN: CueId = CueId::new(14);
pub const BOSS_DEATH: CueId = CueId::new(15);
pub const VICTORY: CueId = CueId::new(16);
pub const LOW_HP: CueId = CueId::new(17);
pub const MUSIC: CueId = CueId::new(18);

/// The mixer plays one note per voice at a time, so every score is a
/// monophonic line: notes in start order, none overlapping, all inside the
/// score length. One tick is one millisecond.
static CUES: &[AudioCue] = &[
    // Menu cursor tick.
    AudioCue::new(
        UI_MOVE,
        Score::new(
            1000,
            40,
            false,
            &[NoteEvent::new(0, 30, 76, 40, Waveform::Triangle)],
        ),
    ),
    // Menu confirm: two rising notes.
    AudioCue::new(
        UI_CONFIRM,
        Score::new(
            1000,
            150,
            false,
            &[
                NoteEvent::new(0, 55, 72, 46, Waveform::Triangle),
                NoteEvent::new(55, 90, 79, 50, Waveform::Triangle),
            ],
        ),
    ),
    // Wave start: a rising horn call.
    AudioCue::new(
        WAVE_START,
        Score::new(
            1000,
            330,
            false,
            &[
                NoteEvent::new(0, 90, 55, 50, Waveform::Square),
                NoteEvent::new(90, 90, 60, 52, Waveform::Square),
                NoteEvent::new(180, 140, 64, 56, Waveform::Square),
            ],
        ),
    ),
    // Melee hit: noise crunch over a low thump.
    AudioCue::new(
        MELEE_HIT,
        Score::new(
            1000,
            105,
            false,
            &[
                NoteEvent::new(0, 40, 48, 72, Waveform::Noise),
                NoteEvent::new(40, 60, 40, 60, Waveform::Square),
            ],
        ),
    ),
    // Ranged shot: a short falling zap.
    AudioCue::new(
        RANGED_SHOT,
        Score::new(
            1000,
            85,
            false,
            &[
                NoteEvent::new(0, 35, 84, 42, Waveform::Square),
                NoteEvent::new(35, 45, 72, 40, Waveform::Square),
            ],
        ),
    ),
    // Enemy death: a burst that sags away.
    AudioCue::new(
        ENEMY_DEATH,
        Score::new(
            1000,
            205,
            false,
            &[
                NoteEvent::new(0, 60, 50, 58, Waveform::Noise),
                NoteEvent::new(60, 60, 55, 48, Waveform::Triangle),
                NoteEvent::new(120, 80, 45, 44, Waveform::Triangle),
            ],
        ),
    ),
    // Pickup: a soft high blip.
    AudioCue::new(
        PICKUP,
        Score::new(
            1000,
            115,
            false,
            &[
                NoteEvent::new(0, 40, 84, 44, Waveform::Sine),
                NoteEvent::new(40, 70, 88, 46, Waveform::Sine),
            ],
        ),
    ),
    // Level up: a major arpeggio.
    AudioCue::new(
        LEVEL_UP,
        Score::new(
            1000,
            380,
            false,
            &[
                NoteEvent::new(0, 70, 60, 52, Waveform::Triangle),
                NoteEvent::new(70, 70, 64, 52, Waveform::Triangle),
                NoteEvent::new(140, 70, 67, 54, Waveform::Triangle),
                NoteEvent::new(210, 160, 72, 58, Waveform::Triangle),
            ],
        ),
    ),
    // Shop buy: a coin that rings upward.
    AudioCue::new(
        SHOP_BUY,
        Score::new(
            1000,
            170,
            false,
            &[
                NoteEvent::new(0, 45, 88, 42, Waveform::Square),
                NoteEvent::new(45, 120, 91, 44, Waveform::Square),
            ],
        ),
    ),
    // Shop sell: the same coin, rung downward.
    AudioCue::new(
        SHOP_SELL,
        Score::new(
            1000,
            160,
            false,
            &[
                NoteEvent::new(0, 45, 91, 40, Waveform::Square),
                NoteEvent::new(45, 110, 86, 40, Waveform::Square),
            ],
        ),
    ),
    // Shop reroll: three even ticks.
    AudioCue::new(
        SHOP_REROLL,
        Score::new(
            1000,
            125,
            false,
            &[
                NoteEvent::new(0, 30, 69, 42, Waveform::Triangle),
                NoteEvent::new(45, 30, 69, 42, Waveform::Triangle),
                NoteEvent::new(90, 30, 69, 42, Waveform::Triangle),
            ],
        ),
    ),
    // Player hurt: a low harsh buzz.
    AudioCue::new(
        PLAYER_HURT,
        Score::new(
            1000,
            175,
            false,
            &[
                NoteEvent::new(0, 70, 45, 62, Waveform::Square),
                NoteEvent::new(70, 100, 42, 60, Waveform::Square),
            ],
        ),
    ),
    // Player death: a long descending line.
    AudioCue::new(
        PLAYER_DEATH,
        Score::new(
            1000,
            760,
            false,
            &[
                NoteEvent::new(0, 90, 52, 60, Waveform::Noise),
                NoteEvent::new(90, 110, 64, 56, Waveform::Triangle),
                NoteEvent::new(200, 110, 60, 54, Waveform::Triangle),
                NoteEvent::new(310, 110, 57, 52, Waveform::Triangle),
                NoteEvent::new(420, 110, 52, 50, Waveform::Triangle),
                NoteEvent::new(530, 220, 48, 48, Waveform::Triangle),
            ],
        ),
    ),
    // Boss spawn: a slow low growl.
    AudioCue::new(
        BOSS_SPAWN,
        Score::new(
            1000,
            570,
            false,
            &[
                NoteEvent::new(0, 150, 36, 60, Waveform::Square),
                NoteEvent::new(150, 150, 39, 60, Waveform::Square),
                NoteEvent::new(300, 260, 36, 64, Waveform::Square),
            ],
        ),
    ),
    // Boss death: a blast and a falling square wave.
    AudioCue::new(
        BOSS_DEATH,
        Score::new(
            1000,
            670,
            false,
            &[
                NoteEvent::new(0, 120, 43, 70, Waveform::Noise),
                NoteEvent::new(120, 100, 60, 56, Waveform::Square),
                NoteEvent::new(220, 100, 55, 54, Waveform::Square),
                NoteEvent::new(320, 100, 48, 52, Waveform::Square),
                NoteEvent::new(420, 240, 36, 56, Waveform::Square),
            ],
        ),
    ),
    // Victory: a rising fanfare.
    AudioCue::new(
        VICTORY,
        Score::new(
            1000,
            730,
            false,
            &[
                NoteEvent::new(0, 100, 60, 54, Waveform::Triangle),
                NoteEvent::new(100, 100, 64, 54, Waveform::Triangle),
                NoteEvent::new(200, 100, 67, 56, Waveform::Triangle),
                NoteEvent::new(300, 100, 72, 58, Waveform::Triangle),
                NoteEvent::new(400, 320, 76, 60, Waveform::Triangle),
            ],
        ),
    ),
    // Low health: a double alarm beep.
    AudioCue::new(
        LOW_HP,
        Score::new(
            1000,
            170,
            false,
            &[
                NoteEvent::new(0, 60, 81, 38, Waveform::Square),
                NoteEvent::new(100, 60, 81, 38, Waveform::Square),
            ],
        ),
    ),
    AudioCue::new(MUSIC, Score::new(4, MUSIC_TICKS, true, &MUSIC_NOTES)),
];

/// Ticks in one bar: eight eighth notes.
const MUSIC_BAR_TICKS: u16 = 8;
/// Loop length in ticks: four bars, eight seconds at four ticks per second.
const MUSIC_TICKS: u16 = MUSIC_BAR_TICKS * 4;
/// (bass, root, third, fifth) for the four bars: Am, F, C and G.
const MUSIC_CHORDS: [(u8, u8, u8, u8); 4] = [
    (45, 57, 60, 64),
    (41, 53, 57, 60),
    (48, 55, 60, 64),
    (43, 55, 59, 62),
];
/// One bar as (chord index, ticks); index 4 is the bass.
const MUSIC_STEPS: [(u8, u16); 6] = [(4, 2), (0, 1), (1, 1), (4, 2), (2, 1), (1, 1)];

/// A bass note on each half bar with the chord arpeggiating between. One tick
/// is an eighth note at 120 BPM. Kept quiet so the effects read over it.
const fn music_notes() -> [NoteEvent; MUSIC_CHORDS.len() * MUSIC_STEPS.len()] {
    let mut notes =
        [NoteEvent::new(0, 1, 0, 0, Waveform::Triangle); MUSIC_CHORDS.len() * MUSIC_STEPS.len()];
    let mut bar = 0;
    while bar < MUSIC_CHORDS.len() {
        let (bass, root, third, fifth) = MUSIC_CHORDS[bar];
        let mut step = 0;
        let mut tick = 0;
        while step < MUSIC_STEPS.len() {
            let (index, duration) = MUSIC_STEPS[step];
            let (pitch, velocity) = match index {
                4 => (bass, 34),
                0 => (root, 26),
                1 => (third, 26),
                _ => (fifth, 26),
            };
            let start = bar as u16 * MUSIC_BAR_TICKS + tick;
            notes[bar * MUSIC_STEPS.len() + step] =
                NoteEvent::new(start, duration, pitch, velocity, Waveform::Triangle);
            tick += duration;
            step += 1;
        }
        bar += 1;
    }
    notes
}

static MUSIC_NOTES: [NoteEvent; MUSIC_CHORDS.len() * MUSIC_STEPS.len()] = music_notes();

static BANK: AudioBank = AudioBank::new(CUES);

pub fn audio_bank() -> &'static AudioBank {
    &BANK
}

/// Maps a simulation event to the cue it should play, if any.
pub fn cue_for(event: &SimEvent) -> Option<CueId> {
    Some(match event {
        SimEvent::WaveStarted { .. } => WAVE_START,
        // Clearing the last wave is the only victory the simulation announces.
        SimEvent::WaveCleared { wave } if fixed(*wave) >= fixed(WAVE_COUNT) => VICTORY,
        SimEvent::MeleeSwing { .. } => MELEE_HIT,
        SimEvent::ShotFired { .. } => RANGED_SHOT,
        SimEvent::EnemyKilled { boss: false, .. } => ENEMY_DEATH,
        SimEvent::EnemyKilled { boss: true, .. } => BOSS_DEATH,
        SimEvent::Pickup { .. } => PICKUP,
        SimEvent::LevelUp { .. } => LEVEL_UP,
        SimEvent::ShopBought { .. } => SHOP_BUY,
        SimEvent::ShopSold => SHOP_SELL,
        SimEvent::ShopRerolled => SHOP_REROLL,
        SimEvent::PlayerHit { .. } => PLAYER_HURT,
        SimEvent::PlayerDied => PLAYER_DEATH,
        SimEvent::BossSpawned { .. } => BOSS_SPAWN,
        _ => return None,
    })
}

/// Queues a menu cue on the game's cue queue. The step system hands it to the
/// audio host on the next tick, on any screen.
pub fn queue_ui(game: &GameHandle, cue: CueId) {
    game.update(|state| state.cues.push(cue));
}

/// The warning starts at or below a quarter of the maximum health.
pub const LOW_HP_QUARTER: i32 = 4;
/// Frames between two warning beeps while the player stays in danger.
pub const LOW_HP_PERIOD: u32 = 45;

/// The warning cue on the frames it should beep for a living player at or
/// under a quarter health, `None` otherwise. `frame` is the game's frame
/// counter; the caller pushes the cue onto the game's queue.
pub fn low_hp_warning(hp: i32, max_hp: i32, frame: u32) -> Option<CueId> {
    let low = hp > 0 && hp.saturating_mul(LOW_HP_QUARTER) <= max_hp;
    (low && frame.is_multiple_of(LOW_HP_PERIOD)).then_some(LOW_HP)
}

/// Installs the audio plugin for the current target. Desktop uses the SDL sink,
/// wasm the Web Audio sink; without a host the game stays silent.
pub fn install<B: Surface, F: RendererFactory<B>>(app: &mut App<B, F>) {
    let _ = app;
    #[cfg(all(feature = "sdl-audio", not(target_arch = "wasm32")))]
    app.add_plugin(mirui::app::plugins::AudioPlugin::new(
        mirui::audio::SdlAudioSink::new(),
        audio_bank(),
    ));
    #[cfg(target_arch = "wasm32")]
    app.add_plugin(mirui::app::plugins::AudioPlugin::new(
        mirui::audio::WebAudioSink::new(),
        audio_bank(),
    ));
    // One looping voice, started once. The command waits in the bus until the
    // host output is ready: the browser unlocks Web Audio on the first gesture.
    #[cfg(any(
        all(feature = "sdl-audio", not(target_arch = "wasm32")),
        target_arch = "wasm32"
    ))]
    if let Some(audio) = app.audio().filter(|audio| {
        audio
            .state()
            .is_some_and(|state| state.output != mirui::audio::AudioOutputState::Failed)
    }) {
        audio.play(MUSIC);
    }
}
