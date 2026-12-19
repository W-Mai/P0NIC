//! Portable effect scores. The stereo kit also uses these for timing and
//! melodic phrases. A plain mirui mixer plays each line in one voice.
//!
//! The velocities set the loudness order. Critical hits, the player's own
//! wounds and the boss sit highest, ordinary hits and kills below them, and
//! the frequent pickups, shop cues and menu ticks lowest, so that the music,
//! which plays at about a fifth of full gain, stays underneath all of them.

use mirui::audio::{AudioCue, CueId, NoteEvent, Score, Waveform};

use super::score::{MS, note};
use super::{
    ABILITY, ACHIEVEMENT, BEAM, BIG_BLAST, BLAST, BOSS_ALARM, BOSS_BASKET, BOSS_BOING, BOSS_DEATH,
    BOSS_DEATH_CINE, BOSS_DEATH_CINE_LOUD, BOSS_DOME_CHIME, BOSS_INTRO, BOSS_INTRO_LOUD,
    BOSS_LASER_CLICK, BOSS_MONOLITH_HUM, BOSS_PHASE, BOSS_PIE_CHARGE, BOSS_QUENCH_SIZZLE,
    BOSS_SPAWN, BOSS_TICK, BOSS_WARN, BOW, CLEAR, CONTACT_CRYSTAL, CONTACT_METAL, CONTACT_SOFT,
    CRATE, CRIT, DASH, ENEMY_DEATH, FLAME, FROST, GRAZE_A, GRAZE_B, GRAZE_D, GRAZE_E, GRAZE_G,
    HEAL, HEAVY_HIT, HURT_ALLROUNDER, HURT_ASSASSIN, HURT_BURNOUT, HURT_ENGINEER,
    HURT_GARBAGE_COLLECTOR, HURT_GUARDIAN, HURT_HEALER, HURT_HUNTER, HURT_INTERN, HURT_MAGE,
    HURT_NIGHT_OWL, HURT_NULL_POINTER, HURT_OVERTIME_MONK, HURT_RANGER, HURT_RUBBER_DUCK,
    HURT_STACK_FRAME, HURT_TANK, HURT_WARRIOR, JUST_DODGE, KEYCAP, LEVEL_UP, LOW_HP, MEDAL,
    MELEE_HIT, ORB, PAUSE, PHASE_BEAT_2, PHASE_BEAT_3, PICKUP, PLAYER_DEATH, PLAYER_HURT,
    RANGED_SHOT, RESULTS_LOSE, RESULTS_WIN, RESUME, SHIELD_BREAK, SHIELD_HIT, SHOP_BUY, SHOP_ENTER,
    SHOP_REROLL, SHOP_SELL, SLASH, SPARK, STAGGER, STAMP, SWING, UI_CONFIRM, UI_MOVE, VAULT_ENTER,
    VICTORY, VOLLEY, WAVE_START, WEAKPOINT,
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

/// Answer the opening G with a soft resolution to C. Let the echo die
/// before the first card arrives, even on the faster combat setting.
static CLEAR_NOTES: [NoteEvent; 5] = [
    note(0, 62, 67, 39, Waveform::Triangle),
    note(62, 86, 76, 37, Waveform::Sine),
    note(148, 164, 72, 36, Waveform::Triangle),
    note(312, 68, 84, 14, Waveform::Sine),
    note(380, 62, 72, 8, Waveform::Sine),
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

static SWING_NOTES: [NoteEvent; 4] = [
    note(0, 11, 78, 24, Waveform::Noise),
    note(11, 18, 67, 53, Waveform::Noise),
    note(29, 20, 59, 30, Waveform::Triangle),
    note(49, 21, 49, 15, Waveform::Noise),
];

static CONTACT_SOFT_NOTES: [NoteEvent; 4] = [
    note(0, 13, 56, 83, Waveform::Noise),
    note(13, 14, 62, 71, Waveform::Square),
    note(27, 20, 47, 66, Waveform::Triangle),
    note(47, 33, 39, 44, Waveform::Sine),
];

static CONTACT_METAL_NOTES: [NoteEvent; 5] = [
    note(0, 5, 73, 54, Waveform::Noise),
    note(5, 12, 92, 46, Waveform::Square),
    note(17, 17, 76, 44, Waveform::Triangle),
    note(34, 42, 89, 31, Waveform::Sine),
    note(76, 34, 96, 12, Waveform::Sine),
];

static CONTACT_CRYSTAL_NOTES: [NoteEvent; 5] = [
    note(0, 5, 84, 39, Waveform::Noise),
    note(5, 12, 101, 46, Waveform::Triangle),
    note(17, 21, 94, 45, Waveform::Sine),
    note(38, 32, 106, 23, Waveform::Sine),
    note(70, 46, 94, 12, Waveform::Sine),
];

static JUST_DODGE_NOTES: [NoteEvent; 5] = [
    note(0, 18, 64, 24, Waveform::Noise),
    note(18, 25, 72, 43, Waveform::Noise),
    note(43, 48, 76, 43, Waveform::Triangle),
    note(91, 66, 88, 43, Waveform::Sine),
    note(157, 74, 88, 17, Waveform::Sine),
];

static WEAKPOINT_NOTES: [NoteEvent; 4] = [
    note(0, 6, 89, 47, Waveform::Noise),
    note(6, 15, 99, 41, Waveform::Square),
    note(21, 46, 99, 53, Waveform::Sine),
    note(67, 55, 99, 20, Waveform::Sine),
];

// Spring detent, short gap, then the rubber stamp's hollow desk strike.
static STAMP_NOTES: [NoteEvent; 6] = [
    note(0, 7, 96, 57, Waveform::Noise),
    note(7, 16, 91, 60, Waveform::Square),
    note(43, 13, 68, 93, Waveform::Noise),
    note(56, 20, 57, 91, Waveform::Triangle),
    note(76, 34, 46, 84, Waveform::Triangle),
    note(110, 40, 42, 49, Waveform::Sine),
];

// A two-part latch, a breath, then the glass note at the end of
// the quarter-second reveal. The tail shares no loop with achievements.
static VAULT_ENTER_NOTES: [NoteEvent; 8] = [
    note(0, 10, 69, 48, Waveform::Noise),
    note(10, 25, 52, 56, Waveform::Triangle),
    note(68, 9, 94, 34, Waveform::Noise),
    note(77, 43, 71, 43, Waveform::Triangle),
    note(145, 49, 78, 34, Waveform::Sine),
    note(194, 56, 81, 32, Waveform::Triangle),
    note(250, 150, 88, 38, Waveform::Sine),
    note(400, 96, 83, 12, Waveform::Sine),
];

static STAGGER_NOTES: [NoteEvent; 7] = [
    note(0, 18, 64, 85, Waveform::Noise),
    note(18, 30, 73, 74, Waveform::Square),
    note(48, 26, 62, 71, Waveform::Square),
    note(74, 14, 57, 57, Waveform::Noise),
    note(88, 38, 50, 76, Waveform::Triangle),
    note(126, 57, 43, 73, Waveform::Triangle),
    note(183, 95, 36, 57, Waveform::Sine),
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

/// BossWarn: a rising alarm in square, six steps up, with a noise tail.
static BOSS_WARN_NOTES: [NoteEvent; 7] = [
    note(0, 90, 55, 30, Waveform::Square),
    note(90, 90, 58, 36, Waveform::Square),
    note(180, 90, 61, 44, Waveform::Square),
    note(270, 90, 64, 52, Waveform::Square),
    note(360, 110, 67, 60, Waveform::Square),
    note(470, 130, 70, 66, Waveform::Square),
    note(600, 300, 60, 44, Waveform::Noise),
];

/// BossIntro: a deep impact as the boss lands, then a rolled chord for the
/// name card.
static BOSS_INTRO_NOTES: [NoteEvent; 6] = [
    note(0, 230, 36, 76, Waveform::Sine),
    note(230, 150, 60, 66, Waveform::Noise),
    note(380, 110, 48, 50, Waveform::Square),
    note(490, 110, 55, 48, Waveform::Square),
    note(600, 110, 60, 46, Waveform::Square),
    note(710, 460, 64, 44, Waveform::Triangle),
];

/// PhaseBeat, second phase: a noise swell up to a tritone in square.
static PHASE_BEAT_2_NOTES: [NoteEvent; 6] = [
    note(0, 110, 60, 26, Waveform::Noise),
    note(110, 110, 60, 40, Waveform::Noise),
    note(220, 130, 60, 58, Waveform::Noise),
    note(350, 90, 43, 58, Waveform::Square),
    note(440, 90, 49, 60, Waveform::Square),
    note(530, 190, 55, 44, Waveform::Triangle),
];

/// PhaseBeat, third phase: three hard noise bursts, a diminished climb in
/// square and a high sine, so it cannot be mistaken for the second phase.
static PHASE_BEAT_3_NOTES: [NoteEvent; 8] = [
    note(0, 70, 60, 50, Waveform::Noise),
    note(70, 70, 60, 58, Waveform::Noise),
    note(140, 70, 60, 66, Waveform::Noise),
    note(210, 80, 48, 58, Waveform::Square),
    note(290, 80, 51, 58, Waveform::Square),
    note(370, 80, 54, 60, Waveform::Square),
    note(450, 110, 57, 62, Waveform::Square),
    note(560, 300, 81, 40, Waveform::Sine),
];

/// BossDeath: a big boom, then a shatter that falls step by step.
static BOSS_DEATH_CINE_NOTES: [NoteEvent; 11] = [
    note(0, 260, 30, 80, Waveform::Sine),
    note(260, 200, 60, 74, Waveform::Noise),
    note(460, 110, 72, 52, Waveform::Triangle),
    note(570, 110, 67, 48, Waveform::Triangle),
    note(680, 110, 63, 44, Waveform::Triangle),
    note(790, 110, 58, 40, Waveform::Triangle),
    note(900, 110, 53, 36, Waveform::Triangle),
    note(1010, 110, 48, 32, Waveform::Triangle),
    note(1120, 110, 43, 28, Waveform::Triangle),
    note(1230, 110, 38, 24, Waveform::Triangle),
    note(1340, 420, 60, 38, Waveform::Noise),
];

// A and its octave sit inside both the D major win and A minor loss themes.
// Leave the rest of the bar for the results melody.
static MEDAL_NOTES: [NoteEvent; 4] = [
    note(0, 13, 69, 39, Waveform::Noise),
    note(13, 57, 81, 46, Waveform::Triangle),
    note(70, 103, 93, 38, Waveform::Sine),
    note(173, 107, 81, 18, Waveform::Triangle),
];

/// The same line with every velocity raised by the inverse of the duck, so
/// it sounds at its normal level while the host is ducked to 35%.
const fn louder<const N: usize>(notes: &[NoteEvent; N]) -> [NoteEvent; N] {
    let mut out = [note(0, 1, 60, 1, Waveform::Sine); N];
    let mut i = 0;
    while i < N {
        let n = notes[i];
        let velocity = n.velocity as u16 * 20 / 7;
        let velocity = if velocity > 255 { 255 } else { velocity as u8 };
        out[i] = note(
            n.start_ticks,
            n.duration_ticks,
            n.pitch,
            velocity,
            n.waveform,
        );
        i += 1;
    }
    out
}

static BOSS_INTRO_LOUD_NOTES: [NoteEvent; 6] = louder(&BOSS_INTRO_NOTES);
static BOSS_DEATH_CINE_LOUD_NOTES: [NoteEvent; 11] = louder(&BOSS_DEATH_CINE_NOTES);

// ------------------------------------------------ Distinct per-hero hurt voices

/// Allrounder: crisp balanced mid-range grunt.
static HURT_ALLROUNDER_NOTES: [NoteEvent; 4] = [
    note(0, 26, 60, 72, Waveform::Noise),
    note(26, 36, 67, 74, Waveform::Square),
    note(62, 58, 60, 76, Waveform::Triangle),
    note(120, 75, 53, 68, Waveform::Sine),
];

/// Warrior: heavy berserker bark and armor crunch dropping a fifth.
static HURT_WARRIOR_NOTES: [NoteEvent; 4] = [
    note(0, 34, 56, 78, Waveform::Noise),
    note(34, 46, 53, 82, Waveform::Square),
    note(80, 62, 48, 80, Waveform::Square),
    note(142, 78, 38, 72, Waveform::Sine),
];

/// Mage: shimmering arcane chime recoil falling through a minor sixth.
static HURT_MAGE_NOTES: [NoteEvent; 5] = [
    note(0, 18, 64, 56, Waveform::Noise),
    note(18, 42, 86, 68, Waveform::Triangle),
    note(60, 46, 79, 66, Waveform::Sine),
    note(106, 50, 74, 62, Waveform::Triangle),
    note(156, 59, 67, 54, Waveform::Sine),
];

/// Ranger: nimble taut bowstring twang-yelp.
static HURT_RANGER_NOTES: [NoteEvent; 4] = [
    note(0, 20, 62, 66, Waveform::Noise),
    note(20, 35, 78, 72, Waveform::Triangle),
    note(55, 52, 71, 70, Waveform::Square),
    note(107, 78, 62, 60, Waveform::Triangle),
];

/// Tank: heavy steel plate clang with dissonant metallic ring and sub thump.
static HURT_TANK_NOTES: [NoteEvent; 4] = [
    note(0, 32, 54, 78, Waveform::Noise),
    note(32, 52, 61, 80, Waveform::Square),
    note(84, 64, 63, 74, Waveform::Square),
    note(148, 92, 37, 78, Waveform::Sine),
];

/// Assassin: razor-sharp hiss and swift high-to-mid wince.
static HURT_ASSASSIN_NOTES: [NoteEvent; 4] = [
    note(0, 22, 72, 72, Waveform::Noise),
    note(22, 30, 88, 68, Waveform::Square),
    note(52, 48, 76, 68, Waveform::Triangle),
    note(100, 65, 65, 58, Waveform::Sine),
];

/// Guardian: resonant bronze shield-bell gong.
static HURT_GUARDIAN_NOTES: [NoteEvent; 4] = [
    note(0, 24, 58, 64, Waveform::Noise),
    note(24, 58, 69, 76, Waveform::Triangle),
    note(82, 68, 62, 72, Waveform::Sine),
    note(150, 85, 50, 66, Waveform::Triangle),
];

/// Healer: gentle crystalline sigh falling a fourth.
static HURT_HEALER_NOTES: [NoteEvent; 4] = [
    note(0, 18, 66, 54, Waveform::Noise),
    note(18, 56, 81, 66, Waveform::Sine),
    note(74, 66, 77, 64, Waveform::Triangle),
    note(140, 85, 72, 56, Waveform::Sine),
];

/// Engineer: metallic wrench clank followed by a servo pitch sag.
static HURT_ENGINEER_NOTES: [NoteEvent; 5] = [
    note(0, 24, 60, 70, Waveform::Noise),
    note(24, 38, 74, 72, Waveform::Square),
    note(62, 38, 67, 70, Waveform::Square),
    note(100, 52, 62, 68, Waveform::Triangle),
    note(152, 68, 54, 60, Waveform::Sine),
];

/// Hunter: rugged trap-snap bark in the gritty low-mid register.
static HURT_HUNTER_NOTES: [NoteEvent; 4] = [
    note(0, 28, 58, 74, Waveform::Noise),
    note(28, 42, 64, 76, Waveform::Square),
    note(70, 55, 58, 74, Waveform::Triangle),
    note(125, 70, 49, 68, Waveform::Square),
];

/// Intern: panicked squeaky upward-then-tumble "eek!".
static HURT_INTERN_NOTES: [NoteEvent; 5] = [
    note(0, 18, 66, 62, Waveform::Noise),
    note(18, 34, 79, 68, Waveform::Square),
    note(52, 38, 87, 70, Waveform::Triangle),
    note(90, 44, 74, 66, Waveform::Square),
    note(134, 56, 68, 58, Waveform::Triangle),
];

/// Overtime Monk: hollow wooden-fish / temple "bonk!" over a low drone.
static HURT_OVERTIME_MONK_NOTES: [NoteEvent; 4] = [
    note(0, 22, 62, 68, Waveform::Noise),
    note(22, 48, 71, 78, Waveform::Sine),
    note(70, 75, 47, 76, Waveform::Triangle),
    note(145, 90, 45, 68, Waveform::Sine),
];

/// Burnout: weary brownout voltage-sag groan.
static HURT_BURNOUT_NOTES: [NoteEvent; 5] = [
    note(0, 30, 56, 64, Waveform::Noise),
    note(30, 50, 58, 74, Waveform::Square),
    note(80, 55, 55, 72, Waveform::Triangle),
    note(135, 55, 51, 70, Waveform::Square),
    note(190, 60, 46, 64, Waveform::Sine),
];

/// Night Owl: nocturnal hollow two-note hoot-wince.
static HURT_NIGHT_OWL_NOTES: [NoteEvent; 5] = [
    note(0, 18, 60, 56, Waveform::Noise),
    note(18, 42, 76, 70, Waveform::Sine),
    note(60, 40, 80, 68, Waveform::Triangle),
    note(100, 56, 72, 66, Waveform::Sine),
    note(156, 69, 66, 58, Waveform::Triangle),
];

/// Rubber Duck: unmistakable high-pitched toy rubber-duck squeak!
static HURT_RUBBER_DUCK_NOTES: [NoteEvent; 5] = [
    note(0, 28, 89, 66, Waveform::Sine),
    note(28, 36, 95, 70, Waveform::Triangle),
    note(64, 34, 99, 68, Waveform::Sine),
    note(98, 48, 94, 66, Waveform::Square),
    note(146, 59, 85, 58, Waveform::Triangle),
];

/// Stack Frame: retro 8-bit chiptune stack-pop descending cascade.
static HURT_STACK_FRAME_NOTES: [NoteEvent; 5] = [
    note(0, 20, 64, 66, Waveform::Noise),
    note(20, 34, 84, 68, Waveform::Square),
    note(54, 34, 78, 68, Waveform::Square),
    note(88, 38, 72, 68, Waveform::Square),
    note(126, 84, 60, 64, Waveform::Triangle),
];

/// Null Pointer: jagged segfault tritone glitch stutter.
static HURT_NULL_POINTER_NOTES: [NoteEvent; 5] = [
    note(0, 28, 66, 76, Waveform::Noise),
    note(28, 32, 75, 74, Waveform::Square),
    note(60, 32, 69, 74, Waveform::Square),
    note(92, 48, 57, 76, Waveform::Square),
    note(140, 75, 44, 68, Waveform::Sine),
];

/// Garbage Collector: hollow metal bin clatter with pneumatic thud.
static HURT_GARBAGE_COLLECTOR_NOTES: [NoteEvent; 5] = [
    note(0, 30, 58, 74, Waveform::Noise),
    note(30, 38, 70, 72, Waveform::Square),
    note(68, 36, 63, 72, Waveform::Square),
    note(104, 42, 72, 66, Waveform::Triangle),
    note(146, 84, 42, 72, Waveform::Sine),
];

/// Blue Shield absorbed hit: crisp glassy energy deflect ping (clean streak safe!).
static SHIELD_HIT_NOTES: [NoteEvent; 4] = [
    note(0, 14, 74, 52, Waveform::Noise),
    note(14, 36, 88, 64, Waveform::Sine),
    note(50, 48, 95, 62, Waveform::Triangle),
    note(98, 62, 91, 48, Waveform::Sine),
];

/// Blue Shield shattered: glass-burst noise + falling crystal power-down.
static SHIELD_BREAK_NOTES: [NoteEvent; 6] = [
    note(0, 42, 66, 80, Waveform::Noise),
    note(42, 38, 93, 72, Waveform::Square),
    note(80, 40, 85, 70, Waveform::Triangle),
    note(120, 44, 76, 70, Waveform::Square),
    note(164, 50, 64, 70, Waveform::Triangle),
    note(214, 76, 45, 72, Waveform::Sine),
];

/// TheDeadline mechanical clockwork escapement click-tock.
static BOSS_TICK_NOTES: [NoteEvent; 4] = [
    note(0, 12, 92, 54, Waveform::Noise),
    note(12, 24, 86, 52, Waveform::Square),
    note(68, 12, 82, 46, Waveform::Noise),
    note(80, 28, 74, 48, Waveform::Triangle),
];

/// ProdOutage urgent twin data-center alert siren chirps.
static BOSS_ALARM_NOTES: [NoteEvent; 4] = [
    note(0, 52, 88, 56, Waveform::Square),
    note(52, 42, 79, 44, Waveform::Square),
    note(110, 52, 88, 58, Waveform::Square),
    note(162, 46, 79, 36, Waveform::Triangle),
];

/// KunIdol bouncy hardwood basketball dribble thump.
static BOSS_BASKET_NOTES: [NoteEvent; 4] = [
    note(0, 16, 70, 66, Waveform::Noise),
    note(16, 36, 62, 70, Waveform::Square),
    note(52, 46, 69, 64, Waveform::Triangle),
    note(98, 44, 60, 44, Waveform::Triangle),
];

/// MilkFrogKing springy comic frog ribbit-boing.
static BOSS_BOING_NOTES: [NoteEvent; 5] = [
    note(0, 28, 55, 58, Waveform::Triangle),
    note(28, 30, 62, 62, Waveform::Triangle),
    note(58, 34, 69, 64, Waveform::Triangle),
    note(92, 42, 74, 54, Waveform::Sine),
    note(134, 48, 67, 34, Waveform::Sine),
];

/// PieChartOverlord executive slide-clicker + crisp laser pointer ping.
static BOSS_LASER_CLICK_NOTES: [NoteEvent; 4] = [
    note(0, 10, 96, 48, Waveform::Noise),
    note(10, 24, 94, 52, Waveform::Square),
    note(38, 48, 99, 54, Waveform::Sine),
    note(86, 54, 87, 28, Waveform::Sine),
];

/// LegacyMonolith / NasdaqBehemoth resonant mainframe hum pulse (mid-harmonic
/// square bite over sub-bass drop so it reads cleanly on laptop/phone speakers).
static BOSS_MONOLITH_HUM_NOTES: [NoteEvent; 4] = [
    note(0, 48, 57, 68, Waveform::Square),
    note(48, 60, 64, 66, Waveform::Square),
    note(108, 72, 52, 62, Waveform::Triangle),
    note(180, 66, 45, 48, Waveform::Triangle),
];

/// Crisp crystalline emerald energy-dome chime (`ApprovalZone` enter / block).
static BOSS_DOME_CHIME_NOTES: [NoteEvent; 4] = [
    note(0, 28, 83, 46, Waveform::Sine),
    note(28, 36, 88, 50, Waveform::Triangle),
    note(64, 52, 95, 48, Waveform::Sine),
    note(116, 64, 91, 24, Waveform::Sine),
];

/// Steaming Iced Americano quench hiss (`CoolZone` cooling sizzle).
static BOSS_QUENCH_SIZZLE_NOTES: [NoteEvent; 4] = [
    note(0, 40, 94, 52, Waveform::Noise),
    note(40, 44, 88, 44, Waveform::Noise),
    note(84, 44, 82, 30, Waveform::Noise),
    note(128, 47, 79, 26, Waveform::Sine),
];

/// `PieChartOverlord` rising projector charge sweep before sector detonation.
static BOSS_PIE_CHARGE_NOTES: [NoteEvent; 4] = [
    note(0, 48, 67, 46, Waveform::Triangle),
    note(48, 54, 72, 50, Waveform::Triangle),
    note(102, 60, 77, 54, Waveform::Square),
    note(162, 73, 84, 52, Waveform::Sine),
];

// Monophonic scores for hosts which consume the public AudioBank directly.
static BOW_NOTES: [NoteEvent; 3] = [
    note(0, 14, 66, 48, Waveform::Noise),
    note(14, 42, 72, 47, Waveform::Triangle),
    note(56, 104, 54, 26, Waveform::Sine),
];

static VOLLEY_NOTES: [NoteEvent; 3] = [
    note(0, 21, 44, 72, Waveform::Noise),
    note(21, 65, 40, 77, Waveform::Triangle),
    note(86, 106, 31, 38, Waveform::Sine),
];

static FLAME_NOTES: [NoteEvent; 3] = [
    note(0, 23, 53, 65, Waveform::Triangle),
    note(23, 55, 48, 53, Waveform::Noise),
    note(78, 132, 42, 42, Waveform::Sine),
];

static FROST_NOTES: [NoteEvent; 3] = [
    note(0, 14, 83, 48, Waveform::Noise),
    note(14, 40, 90, 52, Waveform::Sine),
    note(54, 125, 78, 35, Waveform::Triangle),
];

static SPARK_NOTES: [NoteEvent; 3] = [
    note(0, 12, 76, 43, Waveform::Square),
    note(12, 36, 86, 52, Waveform::Triangle),
    note(48, 88, 71, 32, Waveform::Sine),
];

static ORB_NOTES: [NoteEvent; 3] = [
    note(0, 21, 60, 48, Waveform::Triangle),
    note(21, 62, 67, 42, Waveform::Sine),
    note(83, 118, 60, 27, Waveform::Sine),
];

static KEYCAP_NOTES: [NoteEvent; 3] = [
    note(0, 9, 73, 84, Waveform::Noise),
    note(9, 23, 78, 78, Waveform::Triangle),
    note(46, 55, 72, 34, Waveform::Sine),
];

static BEAM_NOTES: [NoteEvent; 3] = [
    note(0, 24, 72, 52, Waveform::Square),
    note(24, 90, 64, 56, Waveform::Triangle),
    note(114, 145, 52, 45, Waveform::Sine),
];

static SLASH_NOTES: [NoteEvent; 3] = [
    note(0, 18, 72, 35, Waveform::Noise),
    note(18, 21, 86, 37, Waveform::Triangle),
    note(39, 93, 78, 29, Waveform::Sine),
];

static HEAVY_HIT_NOTES: [NoteEvent; 3] = [
    note(0, 18, 56, 74, Waveform::Noise),
    note(18, 44, 48, 95, Waveform::Triangle),
    note(62, 146, 37, 73, Waveform::Sine),
];

static BLAST_NOTES: [NoteEvent; 4] = [
    note(0, 25, 60, 84, Waveform::Noise),
    note(25, 52, 42, 104, Waveform::Triangle),
    note(77, 146, 32, 80, Waveform::Sine),
    note(223, 110, 48, 26, Waveform::Noise),
];

static BIG_BLAST_NOTES: [NoteEvent; 4] = [
    note(0, 32, 59, 93, Waveform::Noise),
    note(32, 82, 38, 104, Waveform::Triangle),
    note(114, 227, 31, 97, Waveform::Sine),
    note(341, 246, 44, 31, Waveform::Noise),
];

static DASH_NOTES: [NoteEvent; 3] = [
    note(0, 39, 53, 38, Waveform::Noise),
    note(39, 59, 59, 48, Waveform::Triangle),
    note(98, 80, 66, 26, Waveform::Sine),
];

static ABILITY_NOTES: [NoteEvent; 3] = [
    note(0, 42, 52, 65, Waveform::Triangle),
    note(42, 96, 64, 53, Waveform::Sine),
    note(138, 183, 71, 47, Waveform::Triangle),
];

static HEAL_NOTES: [NoteEvent; 3] = [
    note(0, 79, 74, 43, Waveform::Triangle),
    note(79, 128, 81, 37, Waveform::Sine),
    note(207, 102, 86, 21, Waveform::Sine),
];

static CRATE_NOTES: [NoteEvent; 4] = [
    note(0, 18, 59, 51, Waveform::Noise),
    note(18, 58, 60, 47, Waveform::Triangle),
    note(76, 78, 67, 39, Waveform::Sine),
    note(154, 201, 76, 32, Waveform::Sine),
];

/// All effect scores, including the original 17 effects.
pub(super) const SFX_CUES: &[AudioCue] = &[
    AudioCue::new(BOW, Score::new(MS, 170, false, &BOW_NOTES)),
    AudioCue::new(VOLLEY, Score::new(MS, 216, false, &VOLLEY_NOTES)),
    AudioCue::new(FLAME, Score::new(MS, 230, false, &FLAME_NOTES)),
    AudioCue::new(FROST, Score::new(MS, 196, false, &FROST_NOTES)),
    AudioCue::new(SPARK, Score::new(MS, 155, false, &SPARK_NOTES)),
    AudioCue::new(ORB, Score::new(MS, 208, false, &ORB_NOTES)),
    AudioCue::new(KEYCAP, Score::new(MS, 110, false, &KEYCAP_NOTES)),
    AudioCue::new(BEAM, Score::new(MS, 264, false, &BEAM_NOTES)),
    AudioCue::new(SLASH, Score::new(MS, 149, false, &SLASH_NOTES)),
    AudioCue::new(HEAVY_HIT, Score::new(MS, 212, false, &HEAVY_HIT_NOTES)),
    AudioCue::new(BLAST, Score::new(MS, 344, false, &BLAST_NOTES)),
    AudioCue::new(BIG_BLAST, Score::new(MS, 615, false, &BIG_BLAST_NOTES)),
    AudioCue::new(DASH, Score::new(MS, 187, false, &DASH_NOTES)),
    AudioCue::new(ABILITY, Score::new(MS, 351, false, &ABILITY_NOTES)),
    AudioCue::new(HEAL, Score::new(MS, 319, false, &HEAL_NOTES)),
    AudioCue::new(CRATE, Score::new(MS, 388, false, &CRATE_NOTES)),
    AudioCue::new(UI_MOVE, Score::new(MS, 42, false, &UI_MOVE_NOTES)),
    AudioCue::new(UI_CONFIRM, Score::new(MS, 230, false, &UI_CONFIRM_NOTES)),
    AudioCue::new(WAVE_START, Score::new(MS, 640, false, &WAVE_START_NOTES)),
    AudioCue::new(SWING, Score::new(MS, 70, false, &SWING_NOTES)),
    AudioCue::new(CONTACT_SOFT, Score::new(MS, 80, false, &CONTACT_SOFT_NOTES)),
    AudioCue::new(
        CONTACT_METAL,
        Score::new(MS, 110, false, &CONTACT_METAL_NOTES),
    ),
    AudioCue::new(
        CONTACT_CRYSTAL,
        Score::new(MS, 116, false, &CONTACT_CRYSTAL_NOTES),
    ),
    AudioCue::new(JUST_DODGE, Score::new(MS, 231, false, &JUST_DODGE_NOTES)),
    AudioCue::new(WEAKPOINT, Score::new(MS, 122, false, &WEAKPOINT_NOTES)),
    AudioCue::new(STAGGER, Score::new(MS, 278, false, &STAGGER_NOTES)),
    AudioCue::new(STAMP, Score::new(MS, 150, false, &STAMP_NOTES)),
    AudioCue::new(CLEAR, Score::new(MS, 442, false, &CLEAR_NOTES)),
    AudioCue::new(VAULT_ENTER, Score::new(MS, 496, false, &VAULT_ENTER_NOTES)),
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
    AudioCue::new(MEDAL, Score::new(MS, 280, false, &MEDAL_NOTES)),
    AudioCue::new(BOSS_WARN, Score::new(MS, 900, false, &BOSS_WARN_NOTES)),
    AudioCue::new(BOSS_INTRO, Score::new(MS, 1170, false, &BOSS_INTRO_NOTES)),
    AudioCue::new(
        BOSS_INTRO_LOUD,
        Score::new(MS, 1170, false, &BOSS_INTRO_LOUD_NOTES),
    ),
    AudioCue::new(
        PHASE_BEAT_2,
        Score::new(MS, 720, false, &PHASE_BEAT_2_NOTES),
    ),
    AudioCue::new(
        PHASE_BEAT_3,
        Score::new(MS, 860, false, &PHASE_BEAT_3_NOTES),
    ),
    AudioCue::new(
        BOSS_DEATH_CINE,
        Score::new(MS, 1760, false, &BOSS_DEATH_CINE_NOTES),
    ),
    AudioCue::new(
        BOSS_DEATH_CINE_LOUD,
        Score::new(MS, 1760, false, &BOSS_DEATH_CINE_LOUD_NOTES),
    ),
    AudioCue::new(
        HURT_ALLROUNDER,
        Score::new(MS, 195, false, &HURT_ALLROUNDER_NOTES),
    ),
    AudioCue::new(
        HURT_WARRIOR,
        Score::new(MS, 220, false, &HURT_WARRIOR_NOTES),
    ),
    AudioCue::new(HURT_MAGE, Score::new(MS, 215, false, &HURT_MAGE_NOTES)),
    AudioCue::new(HURT_RANGER, Score::new(MS, 185, false, &HURT_RANGER_NOTES)),
    AudioCue::new(HURT_TANK, Score::new(MS, 240, false, &HURT_TANK_NOTES)),
    AudioCue::new(
        HURT_ASSASSIN,
        Score::new(MS, 165, false, &HURT_ASSASSIN_NOTES),
    ),
    AudioCue::new(
        HURT_GUARDIAN,
        Score::new(MS, 235, false, &HURT_GUARDIAN_NOTES),
    ),
    AudioCue::new(HURT_HEALER, Score::new(MS, 225, false, &HURT_HEALER_NOTES)),
    AudioCue::new(
        HURT_ENGINEER,
        Score::new(MS, 220, false, &HURT_ENGINEER_NOTES),
    ),
    AudioCue::new(HURT_HUNTER, Score::new(MS, 195, false, &HURT_HUNTER_NOTES)),
    AudioCue::new(HURT_INTERN, Score::new(MS, 190, false, &HURT_INTERN_NOTES)),
    AudioCue::new(
        HURT_OVERTIME_MONK,
        Score::new(MS, 235, false, &HURT_OVERTIME_MONK_NOTES),
    ),
    AudioCue::new(
        HURT_BURNOUT,
        Score::new(MS, 250, false, &HURT_BURNOUT_NOTES),
    ),
    AudioCue::new(
        HURT_NIGHT_OWL,
        Score::new(MS, 225, false, &HURT_NIGHT_OWL_NOTES),
    ),
    AudioCue::new(
        HURT_RUBBER_DUCK,
        Score::new(MS, 205, false, &HURT_RUBBER_DUCK_NOTES),
    ),
    AudioCue::new(
        HURT_STACK_FRAME,
        Score::new(MS, 210, false, &HURT_STACK_FRAME_NOTES),
    ),
    AudioCue::new(
        HURT_NULL_POINTER,
        Score::new(MS, 215, false, &HURT_NULL_POINTER_NOTES),
    ),
    AudioCue::new(
        HURT_GARBAGE_COLLECTOR,
        Score::new(MS, 230, false, &HURT_GARBAGE_COLLECTOR_NOTES),
    ),
    AudioCue::new(SHIELD_HIT, Score::new(MS, 160, false, &SHIELD_HIT_NOTES)),
    AudioCue::new(
        SHIELD_BREAK,
        Score::new(MS, 290, false, &SHIELD_BREAK_NOTES),
    ),
    AudioCue::new(BOSS_TICK, Score::new(MS, 120, false, &BOSS_TICK_NOTES)),
    AudioCue::new(BOSS_ALARM, Score::new(MS, 220, false, &BOSS_ALARM_NOTES)),
    AudioCue::new(BOSS_BASKET, Score::new(MS, 150, false, &BOSS_BASKET_NOTES)),
    AudioCue::new(BOSS_BOING, Score::new(MS, 195, false, &BOSS_BOING_NOTES)),
    AudioCue::new(
        BOSS_LASER_CLICK,
        Score::new(MS, 155, false, &BOSS_LASER_CLICK_NOTES),
    ),
    AudioCue::new(
        BOSS_MONOLITH_HUM,
        Score::new(MS, 260, false, &BOSS_MONOLITH_HUM_NOTES),
    ),
    AudioCue::new(
        BOSS_DOME_CHIME,
        Score::new(MS, 180, false, &BOSS_DOME_CHIME_NOTES),
    ),
    AudioCue::new(
        BOSS_QUENCH_SIZZLE,
        Score::new(MS, 175, false, &BOSS_QUENCH_SIZZLE_NOTES),
    ),
    AudioCue::new(
        BOSS_PIE_CHARGE,
        Score::new(MS, 235, false, &BOSS_PIE_CHARGE_NOTES),
    ),
];
/// The effect volume is cut into this many steps below full.
pub(super) const VOLUME_STEPS: u16 = 20;

/// The cue id of `cue` at effect volume step `step`; step 0 is `cue` itself.
pub(super) const fn volume_variant(cue: CueId, step: u16) -> CueId {
    CueId::new(cue.get() + 256 * step)
}

pub(super) const fn find_cue(id: CueId) -> AudioCue {
    let mut i = 0;
    while i < SFX_CUES.len() {
        if SFX_CUES[i].id.get() == id.get() {
            return SFX_CUES[i];
        }
        i += 1;
    }
    panic!("find_cue: no such effect");
}

/// `notes` with every velocity cut to the level of volume step `step`.
const fn quieter_line<const N: usize>(notes: &[NoteEvent; N], step: u16) -> [NoteEvent; N] {
    let mut out = [note(0, 1, 60, 1, Waveform::Sine); N];
    let mut i = 0;
    while i < N {
        let n = notes[i];
        let velocity = (n.velocity as u16 * (VOLUME_STEPS - step) / VOLUME_STEPS) as u8;
        out[i] = note(
            n.start_ticks,
            n.duration_ticks,
            n.pitch,
            velocity,
            n.waveform,
        );
        i += 1;
    }
    out
}

/// One effect's line at each of the twenty quieter steps, and the cues that
/// play them. The cue keeps the base line's length and looping.
macro_rules! variant_steps {
    ($cue:ident, $notes:ident) => {
        const BASE: AudioCue = find_cue($cue);
        const fn score(notes: &'static [NoteEvent]) -> Score {
            Score::new(
                BASE.score.ticks_per_second,
                BASE.score.length_ticks,
                BASE.score.looping,
                notes,
            )
        }
        pub(super) static V1: [NoteEvent; BASE.score.notes.len()] = quieter_line(&$notes, 1);
        pub(super) static V2: [NoteEvent; BASE.score.notes.len()] = quieter_line(&$notes, 2);
        pub(super) static V3: [NoteEvent; BASE.score.notes.len()] = quieter_line(&$notes, 3);
        pub(super) static V4: [NoteEvent; BASE.score.notes.len()] = quieter_line(&$notes, 4);
        pub(super) static V5: [NoteEvent; BASE.score.notes.len()] = quieter_line(&$notes, 5);
        pub(super) static V6: [NoteEvent; BASE.score.notes.len()] = quieter_line(&$notes, 6);
        pub(super) static V7: [NoteEvent; BASE.score.notes.len()] = quieter_line(&$notes, 7);
        pub(super) static V8: [NoteEvent; BASE.score.notes.len()] = quieter_line(&$notes, 8);
        pub(super) static V9: [NoteEvent; BASE.score.notes.len()] = quieter_line(&$notes, 9);
        pub(super) static V10: [NoteEvent; BASE.score.notes.len()] = quieter_line(&$notes, 10);
        pub(super) static V11: [NoteEvent; BASE.score.notes.len()] = quieter_line(&$notes, 11);
        pub(super) static V12: [NoteEvent; BASE.score.notes.len()] = quieter_line(&$notes, 12);
        pub(super) static V13: [NoteEvent; BASE.score.notes.len()] = quieter_line(&$notes, 13);
        pub(super) static V14: [NoteEvent; BASE.score.notes.len()] = quieter_line(&$notes, 14);
        pub(super) static V15: [NoteEvent; BASE.score.notes.len()] = quieter_line(&$notes, 15);
        pub(super) static V16: [NoteEvent; BASE.score.notes.len()] = quieter_line(&$notes, 16);
        pub(super) static V17: [NoteEvent; BASE.score.notes.len()] = quieter_line(&$notes, 17);
        pub(super) static V18: [NoteEvent; BASE.score.notes.len()] = quieter_line(&$notes, 18);
        pub(super) static V19: [NoteEvent; BASE.score.notes.len()] = quieter_line(&$notes, 19);
        pub(super) static V20: [NoteEvent; BASE.score.notes.len()] = quieter_line(&$notes, 20);
        pub(super) static CUES: [AudioCue; VOLUME_STEPS as usize] = [
            AudioCue::new(volume_variant($cue, 1), score(&V1)),
            AudioCue::new(volume_variant($cue, 2), score(&V2)),
            AudioCue::new(volume_variant($cue, 3), score(&V3)),
            AudioCue::new(volume_variant($cue, 4), score(&V4)),
            AudioCue::new(volume_variant($cue, 5), score(&V5)),
            AudioCue::new(volume_variant($cue, 6), score(&V6)),
            AudioCue::new(volume_variant($cue, 7), score(&V7)),
            AudioCue::new(volume_variant($cue, 8), score(&V8)),
            AudioCue::new(volume_variant($cue, 9), score(&V9)),
            AudioCue::new(volume_variant($cue, 10), score(&V10)),
            AudioCue::new(volume_variant($cue, 11), score(&V11)),
            AudioCue::new(volume_variant($cue, 12), score(&V12)),
            AudioCue::new(volume_variant($cue, 13), score(&V13)),
            AudioCue::new(volume_variant($cue, 14), score(&V14)),
            AudioCue::new(volume_variant($cue, 15), score(&V15)),
            AudioCue::new(volume_variant($cue, 16), score(&V16)),
            AudioCue::new(volume_variant($cue, 17), score(&V17)),
            AudioCue::new(volume_variant($cue, 18), score(&V18)),
            AudioCue::new(volume_variant($cue, 19), score(&V19)),
            AudioCue::new(volume_variant($cue, 20), score(&V20)),
        ];
    };
}

/// A module per effect and the whole table of quieter copies. The host has a
/// single gain for everything, so an effect's level is baked into the notes
/// it is made of and the volume picks the copy.
macro_rules! variant_bank {
    ($($module:ident: $cue:ident, $notes:ident;)*) => {
        $(
            mod $module {
                use super::*;
                variant_steps!($cue, $notes);
            }
        )*
        pub(super) static SFX_VARIANT_CUES: [AudioCue; SFX_CUES.len() * VOLUME_STEPS as usize] = {
            let mut all = [SFX_CUES[0]; SFX_CUES.len() * VOLUME_STEPS as usize];
            let mut at = 0;
            $( at = super::append(&mut all, at, &$module::CUES); )*
            all
        };
    };
}

variant_bank! {
    bow: BOW, BOW_NOTES;
    volley: VOLLEY, VOLLEY_NOTES;
    flame: FLAME, FLAME_NOTES;
    frost: FROST, FROST_NOTES;
    spark: SPARK, SPARK_NOTES;
    orb: ORB, ORB_NOTES;
    keycap: KEYCAP, KEYCAP_NOTES;
    beam: BEAM, BEAM_NOTES;
    slash: SLASH, SLASH_NOTES;
    heavy_hit: HEAVY_HIT, HEAVY_HIT_NOTES;
    blast: BLAST, BLAST_NOTES;
    big_blast: BIG_BLAST, BIG_BLAST_NOTES;
    dash: DASH, DASH_NOTES;
    ability: ABILITY, ABILITY_NOTES;
    heal: HEAL, HEAL_NOTES;
    crate_pickup: CRATE, CRATE_NOTES;
    ui_move: UI_MOVE, UI_MOVE_NOTES;
    ui_confirm: UI_CONFIRM, UI_CONFIRM_NOTES;
    wave_start: WAVE_START, WAVE_START_NOTES;
    swing: SWING, SWING_NOTES;
    contact_soft: CONTACT_SOFT, CONTACT_SOFT_NOTES;
    contact_metal: CONTACT_METAL, CONTACT_METAL_NOTES;
    contact_crystal: CONTACT_CRYSTAL, CONTACT_CRYSTAL_NOTES;
    just_dodge: JUST_DODGE, JUST_DODGE_NOTES;
    weakpoint: WEAKPOINT, WEAKPOINT_NOTES;
    stagger: STAGGER, STAGGER_NOTES;
    stamp: STAMP, STAMP_NOTES;
    clear: CLEAR, CLEAR_NOTES;
    vault_enter: VAULT_ENTER, VAULT_ENTER_NOTES;
    melee_hit: MELEE_HIT, MELEE_HIT_NOTES;
    ranged_shot: RANGED_SHOT, RANGED_SHOT_NOTES;
    enemy_death: ENEMY_DEATH, ENEMY_DEATH_NOTES;
    pickup: PICKUP, PICKUP_NOTES;
    level_up: LEVEL_UP, LEVEL_UP_NOTES;
    shop_buy: SHOP_BUY, SHOP_BUY_NOTES;
    shop_sell: SHOP_SELL, SHOP_SELL_NOTES;
    shop_reroll: SHOP_REROLL, SHOP_REROLL_NOTES;
    player_hurt: PLAYER_HURT, PLAYER_HURT_NOTES;
    player_death: PLAYER_DEATH, PLAYER_DEATH_NOTES;
    boss_spawn: BOSS_SPAWN, BOSS_SPAWN_NOTES;
    boss_death: BOSS_DEATH, BOSS_DEATH_NOTES;
    victory: VICTORY, VICTORY_NOTES;
    low_hp: LOW_HP, LOW_HP_NOTES;
    crit: CRIT, CRIT_NOTES;
    results_win: RESULTS_WIN, RESULTS_WIN_NOTES;
    results_lose: RESULTS_LOSE, RESULTS_LOSE_NOTES;
    achievement: ACHIEVEMENT, ACHIEVEMENT_NOTES;
    graze_d: GRAZE_D, GRAZE_D_NOTES;
    graze_e: GRAZE_E, GRAZE_E_NOTES;
    graze_g: GRAZE_G, GRAZE_G_NOTES;
    graze_a: GRAZE_A, GRAZE_A_NOTES;
    graze_b: GRAZE_B, GRAZE_B_NOTES;
    pause: PAUSE, PAUSE_NOTES;
    resume: RESUME, RESUME_NOTES;
    shop_enter: SHOP_ENTER, SHOP_ENTER_NOTES;
    boss_phase: BOSS_PHASE, BOSS_PHASE_NOTES;
    medal: MEDAL, MEDAL_NOTES;
    boss_warn: BOSS_WARN, BOSS_WARN_NOTES;
    boss_intro: BOSS_INTRO, BOSS_INTRO_NOTES;
    boss_intro_loud: BOSS_INTRO_LOUD, BOSS_INTRO_LOUD_NOTES;
    phase_beat_2: PHASE_BEAT_2, PHASE_BEAT_2_NOTES;
    phase_beat_3: PHASE_BEAT_3, PHASE_BEAT_3_NOTES;
    boss_death_cine: BOSS_DEATH_CINE, BOSS_DEATH_CINE_NOTES;
    boss_death_cine_loud: BOSS_DEATH_CINE_LOUD, BOSS_DEATH_CINE_LOUD_NOTES;
    hurt_allrounder: HURT_ALLROUNDER, HURT_ALLROUNDER_NOTES;
    hurt_warrior: HURT_WARRIOR, HURT_WARRIOR_NOTES;
    hurt_mage: HURT_MAGE, HURT_MAGE_NOTES;
    hurt_ranger: HURT_RANGER, HURT_RANGER_NOTES;
    hurt_tank: HURT_TANK, HURT_TANK_NOTES;
    hurt_assassin: HURT_ASSASSIN, HURT_ASSASSIN_NOTES;
    hurt_guardian: HURT_GUARDIAN, HURT_GUARDIAN_NOTES;
    hurt_healer: HURT_HEALER, HURT_HEALER_NOTES;
    hurt_engineer: HURT_ENGINEER, HURT_ENGINEER_NOTES;
    hurt_hunter: HURT_HUNTER, HURT_HUNTER_NOTES;
    hurt_intern: HURT_INTERN, HURT_INTERN_NOTES;
    hurt_overtime_monk: HURT_OVERTIME_MONK, HURT_OVERTIME_MONK_NOTES;
    hurt_burnout: HURT_BURNOUT, HURT_BURNOUT_NOTES;
    hurt_night_owl: HURT_NIGHT_OWL, HURT_NIGHT_OWL_NOTES;
    hurt_rubber_duck: HURT_RUBBER_DUCK, HURT_RUBBER_DUCK_NOTES;
    hurt_stack_frame: HURT_STACK_FRAME, HURT_STACK_FRAME_NOTES;
    hurt_null_pointer: HURT_NULL_POINTER, HURT_NULL_POINTER_NOTES;
    hurt_garbage_collector: HURT_GARBAGE_COLLECTOR, HURT_GARBAGE_COLLECTOR_NOTES;
    shield_hit: SHIELD_HIT, SHIELD_HIT_NOTES;
    shield_break: SHIELD_BREAK, SHIELD_BREAK_NOTES;
    boss_tick: BOSS_TICK, BOSS_TICK_NOTES;
    boss_alarm: BOSS_ALARM, BOSS_ALARM_NOTES;
    boss_basket: BOSS_BASKET, BOSS_BASKET_NOTES;
    boss_boing: BOSS_BOING, BOSS_BOING_NOTES;
    boss_laser_click: BOSS_LASER_CLICK, BOSS_LASER_CLICK_NOTES;
    boss_monolith_hum: BOSS_MONOLITH_HUM, BOSS_MONOLITH_HUM_NOTES;
    boss_dome_chime: BOSS_DOME_CHIME, BOSS_DOME_CHIME_NOTES;
    boss_quench_sizzle: BOSS_QUENCH_SIZZLE, BOSS_QUENCH_SIZZLE_NOTES;
    boss_pie_charge: BOSS_PIE_CHARGE, BOSS_PIE_CHARGE_NOTES;
}
