//! Sound effects. Each cue is one voice, so an effect is a short line of
//! notes rather than a single beep: noise bursts and clicks for the attack,
//! fast pitch runs for sweeps, and a quiet sine a beat later for the tail.
//!
//! The velocities set the loudness order. Critical hits, the player's own
//! wounds and the boss sit highest, ordinary hits and kills below them, and
//! the frequent pickups, shop cues and menu ticks lowest, so that the music,
//! which plays at about a fifth of full gain, stays underneath all of them.

use mirui::audio::{AudioCue, NoteEvent, Score, Waveform};

use super::score::{MS, note};
use super::{
    ACHIEVEMENT, BOSS_DEATH, BOSS_PHASE, BOSS_SPAWN, CRIT, ENEMY_DEATH, GRAZE_A, GRAZE_B, GRAZE_D,
    GRAZE_E, GRAZE_G, LEVEL_UP, LOW_HP, MELEE_HIT, PAUSE, PICKUP, PLAYER_DEATH, PLAYER_HURT,
    RANGED_SHOT, RESULTS_LOSE, RESULTS_WIN, RESUME, SHOP_BUY, SHOP_ENTER, SHOP_REROLL, SHOP_SELL,
    UI_CONFIRM, UI_MOVE, VICTORY, WAVE_START,
};

/// Menu cursor: a click of noise under a short high tick.
static UI_MOVE_NOTES: [NoteEvent; 2] = [
    note(0, 8, 60, 20, Waveform::Noise),
    note(8, 34, 84, 32, Waveform::Triangle),
];

/// Menu confirm: a fifth up, answered an octave higher in a brighter wave.
static UI_CONFIRM_NOTES: [NoteEvent; 3] = [
    note(0, 50, 72, 30, Waveform::Sine),
    note(50, 110, 79, 32, Waveform::Sine),
    note(160, 70, 91, 14, Waveform::Triangle),
];

/// Wave start: a horn call, three rising steps into a held note.
static WAVE_START_NOTES: [NoteEvent; 5] = [
    note(0, 100, 55, 40, Waveform::Square),
    note(100, 100, 60, 42, Waveform::Square),
    note(200, 110, 64, 46, Waveform::Square),
    note(310, 220, 67, 48, Waveform::Triangle),
    note(530, 110, 79, 16, Waveform::Sine),
];

/// Melee: a noise crunch, a square knock that drops a fifth, and a low sine
/// for weight.
static MELEE_HIT_NOTES: [NoteEvent; 3] = [
    note(0, 30, 60, 84, Waveform::Noise),
    note(30, 40, 55, 70, Waveform::Square),
    note(70, 50, 38, 62, Waveform::Sine),
];

/// Ranged: six square steps falling a ninth, over a soft low tail.
static RANGED_SHOT_NOTES: [NoteEvent; 7] = [
    note(0, 14, 91, 42, Waveform::Square),
    note(14, 14, 88, 40, Waveform::Square),
    note(28, 14, 84, 38, Waveform::Square),
    note(42, 14, 81, 36, Waveform::Square),
    note(56, 14, 76, 34, Waveform::Square),
    note(70, 14, 72, 32, Waveform::Square),
    note(84, 40, 60, 20, Waveform::Sine),
];

/// Enemy death: a burst that sags a fourth, then a faint answer.
static ENEMY_DEATH_NOTES: [NoteEvent; 5] = [
    note(0, 56, 60, 58, Waveform::Noise),
    note(56, 50, 62, 46, Waveform::Triangle),
    note(106, 50, 57, 42, Waveform::Triangle),
    note(156, 70, 52, 38, Waveform::Triangle),
    note(226, 34, 64, 16, Waveform::Sine),
];

/// Pickup: a soft third up with a sparkle above it.
static PICKUP_NOTES: [NoteEvent; 3] = [
    note(0, 34, 84, 22, Waveform::Sine),
    note(34, 70, 88, 24, Waveform::Sine),
    note(104, 64, 96, 12, Waveform::Triangle),
];

/// Level up: a major arpeggio into a held third, with an octave shimmer.
static LEVEL_UP_NOTES: [NoteEvent; 6] = [
    note(0, 70, 60, 46, Waveform::Triangle),
    note(70, 70, 64, 46, Waveform::Triangle),
    note(140, 70, 67, 48, Waveform::Triangle),
    note(210, 70, 72, 50, Waveform::Triangle),
    note(280, 180, 76, 52, Waveform::Triangle),
    note(460, 100, 88, 18, Waveform::Sine),
];

/// Shop buy: a coin rung upward.
static SHOP_BUY_NOTES: [NoteEvent; 3] = [
    note(0, 40, 88, 24, Waveform::Square),
    note(40, 120, 91, 26, Waveform::Square),
    note(160, 70, 96, 12, Waveform::Sine),
];

/// Shop sell: the coin rung downward, closed by a low thud.
static SHOP_SELL_NOTES: [NoteEvent; 3] = [
    note(0, 40, 91, 25, Waveform::Square),
    note(40, 100, 86, 25, Waveform::Square),
    note(140, 60, 50, 30, Waveform::Triangle),
];

/// Shop reroll: three rising ticks and a swish of noise.
static SHOP_REROLL_NOTES: [NoteEvent; 4] = [
    note(0, 30, 69, 42, Waveform::Triangle),
    note(45, 30, 72, 44, Waveform::Triangle),
    note(90, 30, 76, 46, Waveform::Triangle),
    note(125, 60, 60, 24, Waveform::Noise),
];

/// Player hurt: a noise hit and a high sting over a buzz that drops a minor
/// third, so it still reads on speakers with no low end.
static PLAYER_HURT_NOTES: [NoteEvent; 4] = [
    note(0, 30, 60, 70, Waveform::Noise),
    note(30, 30, 69, 70, Waveform::Square),
    note(60, 60, 57, 80, Waveform::Square),
    note(120, 90, 54, 78, Waveform::Square),
];

/// Player death: a burst, then a long fall through a minor triad.
static PLAYER_DEATH_NOTES: [NoteEvent; 7] = [
    note(0, 90, 60, 70, Waveform::Noise),
    note(90, 110, 64, 62, Waveform::Triangle),
    note(200, 110, 60, 60, Waveform::Triangle),
    note(310, 110, 57, 58, Waveform::Triangle),
    note(420, 110, 53, 56, Waveform::Triangle),
    note(530, 110, 50, 54, Waveform::Triangle),
    note(640, 250, 45, 52, Waveform::Triangle),
];

/// Boss spawn: a rumble, then a growl that leans a minor third and back.
static BOSS_SPAWN_NOTES: [NoteEvent; 4] = [
    note(0, 120, 60, 48, Waveform::Noise),
    note(120, 150, 36, 64, Waveform::Square),
    note(270, 150, 39, 64, Waveform::Square),
    note(420, 290, 36, 68, Waveform::Square),
];

/// Boss death: a long blast, a square falling two octaves, a last echo.
static BOSS_DEATH_NOTES: [NoteEvent; 7] = [
    note(0, 140, 60, 76, Waveform::Noise),
    note(140, 100, 60, 58, Waveform::Square),
    note(240, 100, 55, 56, Waveform::Square),
    note(340, 100, 48, 54, Waveform::Square),
    note(440, 100, 43, 52, Waveform::Square),
    note(540, 300, 36, 58, Waveform::Square),
    note(840, 110, 60, 18, Waveform::Sine),
];

/// Last wave cleared: a rising fanfare that turns on the second and resolves.
static VICTORY_NOTES: [NoteEvent; 7] = [
    note(0, 90, 60, 48, Waveform::Triangle),
    note(90, 90, 64, 48, Waveform::Triangle),
    note(180, 90, 67, 50, Waveform::Triangle),
    note(270, 90, 72, 52, Waveform::Triangle),
    note(360, 110, 74, 50, Waveform::Triangle),
    note(470, 250, 76, 54, Waveform::Triangle),
    note(720, 40, 88, 16, Waveform::Sine),
];

/// Low health: two alarm beeps, each closed by a lower octave so the beep
/// keeps a body on speakers with no top end.
static LOW_HP_NOTES: [NoteEvent; 4] = [
    note(0, 60, 81, 32, Waveform::Square),
    note(60, 40, 69, 24, Waveform::Triangle),
    note(140, 60, 81, 32, Waveform::Square),
    note(200, 40, 69, 24, Waveform::Triangle),
];

/// Critical hit: a click, a high sine against the square a fifth below it,
/// and the ring repeated twice more as it dies away.
static CRIT_NOTES: [NoteEvent; 5] = [
    note(0, 14, 60, 40, Waveform::Noise),
    note(14, 46, 96, 52, Waveform::Sine),
    note(60, 40, 91, 46, Waveform::Square),
    note(100, 60, 96, 28, Waveform::Sine),
    note(160, 50, 103, 16, Waveform::Sine),
];

/// Results, won: a D major fanfare climbing to the high tonic, and the tonic
/// once more an octave down as it fades.
static RESULTS_WIN_NOTES: [NoteEvent; 13] = [
    note(0, 110, 62, 46, Waveform::Triangle),
    note(110, 110, 66, 46, Waveform::Triangle),
    note(220, 110, 69, 48, Waveform::Triangle),
    note(330, 220, 74, 52, Waveform::Triangle),
    note(550, 110, 71, 46, Waveform::Triangle),
    note(660, 110, 74, 48, Waveform::Triangle),
    note(770, 110, 78, 50, Waveform::Triangle),
    note(880, 330, 81, 54, Waveform::Triangle),
    note(1210, 70, 86, 46, Waveform::Triangle),
    note(1280, 70, 90, 48, Waveform::Triangle),
    note(1350, 70, 93, 50, Waveform::Triangle),
    note(1420, 1000, 98, 52, Waveform::Triangle),
    note(2420, 400, 86, 16, Waveform::Sine),
];

/// Results, lost: a soft thud, then A minor falling to the tonic and slowing
/// as it goes, over a last low sine.
static RESULTS_LOSE_NOTES: [NoteEvent; 10] = [
    note(0, 140, 60, 26, Waveform::Noise),
    note(140, 300, 69, 54, Waveform::Triangle),
    note(440, 300, 67, 52, Waveform::Triangle),
    note(740, 300, 65, 50, Waveform::Triangle),
    note(1040, 400, 64, 50, Waveform::Triangle),
    note(1440, 600, 62, 48, Waveform::Triangle),
    note(2040, 300, 61, 44, Waveform::Triangle),
    note(2340, 300, 59, 42, Waveform::Triangle),
    note(2640, 800, 57, 44, Waveform::Triangle),
    note(3440, 260, 45, 20, Waveform::Sine),
];

/// Achievement: an A major arpeggio up to the high E, a quick roll of the
/// chord, a held top note, a square sparkle and a low echo. The key and the
/// roll keep it apart from the level-up arpeggio and the two fanfares.
///
/// The score loops, with the phrase ending 60 ms before the loop point. The
/// mixer never takes a looping voice for a hit or a graze, so the phrase is
/// not cut short in a busy fight; the director stops it in the gap.
static ACHIEVEMENT_NOTES: [NoteEvent; 12] = [
    note(0, 75, 69, 44, Waveform::Triangle),
    note(75, 75, 73, 44, Waveform::Triangle),
    note(150, 75, 76, 46, Waveform::Triangle),
    note(225, 75, 81, 48, Waveform::Triangle),
    note(300, 75, 85, 50, Waveform::Triangle),
    note(375, 75, 88, 52, Waveform::Triangle),
    note(450, 50, 81, 40, Waveform::Triangle),
    note(500, 50, 85, 42, Waveform::Triangle),
    note(550, 50, 88, 44, Waveform::Triangle),
    note(600, 400, 93, 52, Waveform::Triangle),
    note(1000, 90, 100, 18, Waveform::Square),
    note(1090, 150, 81, 14, Waveform::Sine),
];

/// One graze: a very short high sine and a softer tail on the same pitch.
/// It sits above the music and under a hit.
const fn graze(pitch: u8) -> [NoteEvent; 2] {
    [
        note(0, 36, pitch, 30, Waveform::Sine),
        note(36, 40, pitch, 16, Waveform::Triangle),
    ]
}

/// The graze pitches: the E minor pentatonic in the seventh octave. The gate
/// steps through them at random, so a stream of grazes sparkles instead of
/// repeating one note.
static GRAZE_D_NOTES: [NoteEvent; 2] = graze(98);
static GRAZE_E_NOTES: [NoteEvent; 2] = graze(100);
static GRAZE_G_NOTES: [NoteEvent; 2] = graze(103);
static GRAZE_A_NOTES: [NoteEvent; 2] = graze(105);
static GRAZE_B_NOTES: [NoteEvent; 2] = graze(107);

/// Pause: two soft notes falling a fifth.
static PAUSE_NOTES: [NoteEvent; 2] = [
    note(0, 70, 79, 34, Waveform::Sine),
    note(70, 100, 72, 32, Waveform::Triangle),
];

/// Resume: the same pair rising.
static RESUME_NOTES: [NoteEvent; 2] = [
    note(0, 70, 72, 32, Waveform::Sine),
    note(70, 100, 79, 34, Waveform::Triangle),
];

/// Entering the shop: three quiet bell notes.
static SHOP_ENTER_NOTES: [NoteEvent; 3] = [
    note(0, 70, 76, 28, Waveform::Triangle),
    note(70, 70, 81, 28, Waveform::Triangle),
    note(140, 180, 88, 26, Waveform::Sine),
];

/// A Boss enters its next phase: a noise swell up to a tritone in square,
/// held by a triangle tail.
static BOSS_PHASE_NOTES: [NoteEvent; 6] = [
    note(0, 110, 60, 26, Waveform::Noise),
    note(110, 110, 60, 40, Waveform::Noise),
    note(220, 130, 60, 58, Waveform::Noise),
    note(350, 90, 43, 58, Waveform::Square),
    note(440, 90, 49, 60, Waveform::Square),
    note(530, 190, 55, 44, Waveform::Triangle),
];

/// Every effect cue, in id order.
pub(super) const SFX_CUES: &[AudioCue] = &[
    AudioCue::new(UI_MOVE, Score::new(MS, 42, false, &UI_MOVE_NOTES)),
    AudioCue::new(UI_CONFIRM, Score::new(MS, 230, false, &UI_CONFIRM_NOTES)),
    AudioCue::new(WAVE_START, Score::new(MS, 640, false, &WAVE_START_NOTES)),
    AudioCue::new(MELEE_HIT, Score::new(MS, 120, false, &MELEE_HIT_NOTES)),
    AudioCue::new(RANGED_SHOT, Score::new(MS, 124, false, &RANGED_SHOT_NOTES)),
    AudioCue::new(ENEMY_DEATH, Score::new(MS, 260, false, &ENEMY_DEATH_NOTES)),
    AudioCue::new(PICKUP, Score::new(MS, 168, false, &PICKUP_NOTES)),
    AudioCue::new(LEVEL_UP, Score::new(MS, 560, false, &LEVEL_UP_NOTES)),
    AudioCue::new(SHOP_BUY, Score::new(MS, 230, false, &SHOP_BUY_NOTES)),
    AudioCue::new(SHOP_SELL, Score::new(MS, 200, false, &SHOP_SELL_NOTES)),
    AudioCue::new(SHOP_REROLL, Score::new(MS, 185, false, &SHOP_REROLL_NOTES)),
    AudioCue::new(PLAYER_HURT, Score::new(MS, 210, false, &PLAYER_HURT_NOTES)),
    AudioCue::new(
        PLAYER_DEATH,
        Score::new(MS, 890, false, &PLAYER_DEATH_NOTES),
    ),
    AudioCue::new(BOSS_SPAWN, Score::new(MS, 710, false, &BOSS_SPAWN_NOTES)),
    AudioCue::new(BOSS_DEATH, Score::new(MS, 950, false, &BOSS_DEATH_NOTES)),
    AudioCue::new(VICTORY, Score::new(MS, 760, false, &VICTORY_NOTES)),
    AudioCue::new(LOW_HP, Score::new(MS, 240, false, &LOW_HP_NOTES)),
    AudioCue::new(CRIT, Score::new(MS, 210, false, &CRIT_NOTES)),
    AudioCue::new(RESULTS_WIN, Score::new(MS, 2820, false, &RESULTS_WIN_NOTES)),
    AudioCue::new(
        RESULTS_LOSE,
        Score::new(MS, 3700, false, &RESULTS_LOSE_NOTES),
    ),
    AudioCue::new(ACHIEVEMENT, Score::new(MS, 1300, true, &ACHIEVEMENT_NOTES)),
    AudioCue::new(GRAZE_D, Score::new(MS, 76, false, &GRAZE_D_NOTES)),
    AudioCue::new(GRAZE_E, Score::new(MS, 76, false, &GRAZE_E_NOTES)),
    AudioCue::new(GRAZE_G, Score::new(MS, 76, false, &GRAZE_G_NOTES)),
    AudioCue::new(GRAZE_A, Score::new(MS, 76, false, &GRAZE_A_NOTES)),
    AudioCue::new(GRAZE_B, Score::new(MS, 76, false, &GRAZE_B_NOTES)),
    AudioCue::new(PAUSE, Score::new(MS, 170, false, &PAUSE_NOTES)),
    AudioCue::new(RESUME, Score::new(MS, 170, false, &RESUME_NOTES)),
    AudioCue::new(SHOP_ENTER, Score::new(MS, 320, false, &SHOP_ENTER_NOTES)),
    AudioCue::new(BOSS_PHASE, Score::new(MS, 720, false, &BOSS_PHASE_NOTES)),
];
