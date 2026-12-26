//! Background music: looped layer sets, the sequenced battle layers and two
//! Boss themes. All of it is original and generated at compile time.
//!
//! A layer set is a handful of looping cues that start together and share one
//! loop length, so the parts stay in step. Every layer rests on both sides of
//! each bar line, so the director can swap one set for another on a bar line
//! without a click. The mixer fixes a voice's gain when it starts, so a
//! looping layer cannot be faded: the battle arpeggio, lead and high layer
//! are sequenced tones instead, each struck with the gain the director has
//! ramped to.

use mirui::audio::{AudioCue, CueId, NoteEvent, Score, Waveform};

use super::score::{
    BASS, Chord, HAT, Hit, KICK, REST, ROOT, SNARE, TOM, TPS, ToneEvent, at, chord, chord_count,
    chord_line, drum_count, drum_line, hit, melody_line, shifted, shifted_melody, tone, tone_count,
    tone_line,
};
use super::{
    BATTLE_BASS, BATTLE_DRUMS, MENU_BASS, MENU_LEAD, MENU_PAD, MENU_SHAKER, MUSIC, SHOP_ARP,
    SHOP_BASS, SHOP_DRUMS, SHOP_LEAD,
};
use crate::data::EnemyId;

/// Ticks in one beat at `bpm`, at 1200 ticks per second.
const fn beat(bpm: u16) -> u16 {
    (72_000_u32 / bpm as u32) as u16
}

/// The same chord index an octave up.
const fn up(index: u16) -> u16 {
    at(index, 1, 0)
}

/// The same chord index an octave down.
const fn down(index: u16) -> u16 {
    at(index, -1, 0)
}

/// The bass root `semitones` above itself: the Phrygian neighbour.
const fn above(index: u16, semitones: i16) -> u16 {
    at(index, 0, semitones)
}

/// The same chord index two octaves up, for the high layer.
const fn high(index: u16) -> u16 {
    at(index, 1, 0)
}

// Menu: D major at 80 BPM, eight bars of two beats per chord.
// Dmaj7 | Dmaj7 | Bm7 | Bm7 | Gmaj7 | Gmaj7 | Asus4 | A7
const MENU_BPM: u16 = 80;
const MENU_BEAT: u16 = beat(MENU_BPM);
const MENU_BAR: u16 = MENU_BEAT * 4;
const MENU_LOOP: u16 = MENU_BAR * 8;
const MENU_EIGHTH: u16 = MENU_BEAT / 2;
const MENU_SIXTEENTH: u16 = MENU_BEAT / 4;

const D_MAJOR_7: Chord = chord(38, [62, 66, 69, 73]);
const B_MINOR_7: Chord = chord(47, [59, 62, 66, 69]);
const G_MAJOR_7: Chord = chord(43, [55, 59, 62, 66]);
const A_SUS_4: Chord = chord(45, [57, 62, 64, 69]);
const A_7: Chord = chord(45, [57, 61, 64, 67]);
pub(super) const MENU_CHORDS: [Chord; 8] = [
    D_MAJOR_7, D_MAJOR_7, B_MINOR_7, B_MINOR_7, G_MAJOR_7, G_MAJOR_7, A_SUS_4, A_7,
];
/// D major.
#[cfg(test)]
pub(super) const MENU_SCALE: [u8; 7] = [1, 2, 4, 6, 7, 9, 11];
const MENU_KINDS: [u8; 8] = [0, 1, 0, 1, 0, 1, 0, 1];
const MENU_ARP_PATTERNS: [&[u16]; 2] = [
    &[
        tone(0),
        tone(2),
        tone(1),
        tone(3),
        tone(2),
        tone(3),
        tone(1),
        tone(2),
    ],
    &[
        tone(0),
        tone(2),
        tone(3),
        tone(2),
        tone(1),
        tone(2),
        tone(3),
        tone(2),
    ],
];
const MENU_PAD_PATTERNS: [&[u16]; 2] = [&[down(1), down(2)], &[down(0), down(3)]];
const MENU_BASS_PATTERNS: [&[u16]; 2] = [&[BASS, up(ROOT)], &[BASS, BASS]];
const MENU_SHAKER_KINDS: [u8; 8] = [0; 8];
const MENU_SHAKER_PATTERNS: [&[u16]; 1] = [&[REST, BASS, REST, BASS, REST, BASS, REST, BASS]];
/// (start, length, pitch) in sixteenths: a slow line that leans on the
/// thirds and sevenths of each chord.
const MENU_MELODY: &[(u16, u16, u8)] = &[
    (0, 6, 78),
    (6, 2, 76),
    (8, 8, 74),
    (16, 4, 69),
    (20, 4, 71),
    (24, 8, 73),
    (32, 6, 74),
    (38, 2, 73),
    (40, 8, 71),
    (48, 4, 66),
    (52, 4, 69),
    (56, 8, 74),
    (64, 6, 71),
    (70, 2, 74),
    (72, 8, 78),
    (80, 4, 76),
    (84, 4, 74),
    (88, 8, 71),
    (96, 8, 69),
    (104, 4, 74),
    (108, 4, 76),
    (112, 8, 73),
    (120, 7, 76),
];

const MENU_ARP_COUNT: usize = chord_count(&MENU_KINDS, &MENU_ARP_PATTERNS);
const MENU_PAD_COUNT: usize = chord_count(&MENU_KINDS, &MENU_PAD_PATTERNS);
const MENU_BASS_COUNT: usize = chord_count(&MENU_KINDS, &MENU_BASS_PATTERNS);
const MENU_SHAKER_COUNT: usize = chord_count(&MENU_SHAKER_KINDS, &MENU_SHAKER_PATTERNS);

static MENU_ARP_NOTES: [NoteEvent; MENU_ARP_COUNT] = chord_line(
    &MENU_CHORDS,
    &MENU_KINDS,
    &MENU_ARP_PATTERNS,
    MENU_BAR,
    MENU_EIGHTH,
    0,
    0,
    34,
    6,
    Waveform::Triangle,
);
static MENU_PAD_NOTES: [NoteEvent; MENU_PAD_COUNT] = chord_line(
    &MENU_CHORDS,
    &MENU_KINDS,
    &MENU_PAD_PATTERNS,
    MENU_BAR,
    MENU_BEAT * 2,
    0,
    0,
    38,
    4,
    Waveform::Sine,
);
static MENU_BASS_NOTES: [NoteEvent; MENU_BASS_COUNT] = chord_line(
    &MENU_CHORDS,
    &MENU_KINDS,
    &MENU_BASS_PATTERNS,
    MENU_BAR,
    MENU_BEAT * 2,
    0,
    0,
    54,
    6,
    Waveform::Sine,
);
static MENU_SHAKER_NOTES: [NoteEvent; MENU_SHAKER_COUNT] = chord_line(
    &MENU_CHORDS,
    &MENU_SHAKER_KINDS,
    &MENU_SHAKER_PATTERNS,
    MENU_BAR,
    MENU_EIGHTH,
    0,
    90,
    16,
    0,
    Waveform::Noise,
);
static MENU_LEAD_NOTES: [NoteEvent; MENU_MELODY.len()] = melody_line(
    MENU_MELODY,
    MENU_SIXTEENTH,
    MENU_BAR,
    46,
    4,
    Waveform::Triangle,
);

// Battle: E minor at 150 BPM, sixteen bars.
// Em | Em | C | D | Em | Em | G | D | Em | Em | C | D | Em | Em | G | D
const BATTLE_BPM: u16 = 150;
const BATTLE_BEAT: u16 = beat(BATTLE_BPM);
const BATTLE_BAR: u16 = BATTLE_BEAT * 4;
const BATTLE_LOOP: u16 = BATTLE_BAR * 16;
const BATTLE_EIGHTH: u16 = BATTLE_BEAT / 2;
const BATTLE_SIXTEENTH: u16 = BATTLE_BEAT / 4;
/// The longest a sequenced tone lasts: one sixteenth.
const TONE_MS: u16 = 100;

const E_MINOR: Chord = chord(40, [52, 55, 59, 64]);
const C_MAJOR: Chord = chord(36, [48, 52, 55, 60]);
const D_MAJOR: Chord = chord(38, [50, 54, 57, 62]);
const G_MAJOR: Chord = chord(43, [55, 59, 62, 67]);
pub(super) const BATTLE_CHORDS: [Chord; 16] = [
    E_MINOR, E_MINOR, C_MAJOR, D_MAJOR, E_MINOR, E_MINOR, G_MAJOR, D_MAJOR, E_MINOR, E_MINOR,
    C_MAJOR, D_MAJOR, E_MINOR, E_MINOR, G_MAJOR, D_MAJOR,
];
/// E natural minor.
#[cfg(test)]
pub(super) const BATTLE_SCALE: [u8; 7] = [0, 2, 4, 6, 7, 9, 11];
const BATTLE_KINDS: [u8; 16] = [0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1];
const BATTLE_BASS_PATTERNS: [&[u16]; 2] = [
    &[BASS, BASS, up(ROOT), BASS, BASS, up(ROOT), BASS, up(ROOT)],
    &[
        BASS,
        BASS,
        up(ROOT),
        BASS,
        up(ROOT),
        BASS,
        up(ROOT),
        up(ROOT),
    ],
];
const BATTLE_ARP_PATTERNS: [&[u16]; 2] = [
    &[
        up(0),
        up(1),
        up(2),
        up(3),
        up(2),
        up(1),
        up(2),
        up(3),
        up(0),
        up(1),
        up(2),
        up(3),
        up(2),
        up(3),
        up(2),
        up(1),
    ],
    &[
        up(3),
        up(2),
        up(1),
        up(0),
        up(1),
        up(2),
        up(3),
        up(2),
        up(3),
        up(2),
        up(1),
        up(0),
        up(1),
        up(2),
        up(1),
        up(2),
    ],
];
/// The high layer: three chord tones an octave above the arpeggio, struck on
/// off-beats so it glitters over the lead.
const BATTLE_HIGH_PATTERNS: [&[u16]; 2] = [
    &[high(2), REST, REST, high(0), REST, REST, high(1), REST],
    &[high(1), REST, high(2), REST, REST, high(0), REST, REST],
];
/// A first eight-bar theme in dotted quarters, then the same harmony with
/// running eighths.
const BATTLE_MELODY: &[(u16, u16, u8)] = &[
    (0, 6, 76),
    (6, 2, 79),
    (8, 8, 83),
    (16, 4, 81),
    (20, 4, 79),
    (24, 8, 76),
    (32, 6, 79),
    (38, 2, 76),
    (40, 8, 72),
    (48, 4, 74),
    (52, 4, 78),
    (56, 8, 81),
    (64, 6, 83),
    (70, 2, 81),
    (72, 8, 79),
    (80, 4, 78),
    (84, 4, 79),
    (88, 8, 83),
    (96, 6, 86),
    (102, 2, 83),
    (104, 8, 79),
    (112, 4, 81),
    (116, 4, 78),
    (120, 4, 74),
    (124, 3, 76),
    (128, 2, 76),
    (130, 2, 79),
    (132, 2, 83),
    (134, 2, 79),
    (136, 2, 76),
    (138, 2, 79),
    (140, 2, 83),
    (142, 2, 88),
    (144, 4, 86),
    (148, 4, 83),
    (152, 8, 79),
    (160, 2, 84),
    (162, 2, 88),
    (164, 4, 91),
    (168, 4, 88),
    (172, 8, 84),
    (176, 4, 86),
    (180, 4, 90),
    (184, 8, 93),
    (192, 2, 83),
    (194, 2, 86),
    (196, 4, 88),
    (200, 4, 86),
    (204, 8, 83),
    (208, 4, 79),
    (212, 4, 83),
    (216, 8, 88),
    (224, 2, 86),
    (226, 2, 83),
    (228, 2, 79),
    (230, 2, 83),
    (232, 8, 86),
    (240, 4, 78),
    (244, 4, 81),
    (248, 4, 83),
    (252, 3, 86),
];
const BATTLE_DRUM_KINDS: [u8; 16] = [0, 1, 0, 1, 0, 1, 0, 2, 0, 1, 0, 1, 0, 1, 0, 2];
const BATTLE_DRUM_PATTERNS: [&[Hit]; 3] = [
    &[
        hit(0, KICK, 70, 50),
        hit(2, HAT, 20, 60),
        hit(4, SNARE, 54, 55),
        hit(6, HAT, 20, 60),
        hit(8, KICK, 70, 50),
        hit(10, HAT, 20, 60),
        hit(12, SNARE, 54, 55),
        hit(14, HAT, 20, 60),
    ],
    &[
        hit(0, KICK, 70, 50),
        hit(2, HAT, 20, 60),
        hit(4, SNARE, 54, 55),
        hit(6, HAT, 20, 60),
        hit(8, KICK, 70, 50),
        hit(10, KICK, 62, 50),
        hit(12, SNARE, 54, 55),
        hit(14, HAT, 22, 60),
    ],
    &[
        hit(0, KICK, 70, 50),
        hit(2, HAT, 20, 60),
        hit(4, SNARE, 54, 55),
        hit(6, HAT, 20, 60),
        hit(8, KICK, 70, 50),
        hit(10, SNARE, 46, 55),
        hit(12, SNARE, 52, 55),
        hit(14, SNARE, 60, 55),
    ],
];

const BATTLE_BASS_COUNT: usize = chord_count(&BATTLE_KINDS, &BATTLE_BASS_PATTERNS);
const BATTLE_ARP_COUNT: usize = chord_count(&BATTLE_KINDS, &BATTLE_ARP_PATTERNS);
const BATTLE_HIGH_COUNT: usize = chord_count(&BATTLE_KINDS, &BATTLE_HIGH_PATTERNS);
const BATTLE_DRUM_COUNT: usize = drum_count(&BATTLE_DRUM_KINDS, &BATTLE_DRUM_PATTERNS);

static BATTLE_BASS_NOTES: [NoteEvent; BATTLE_BASS_COUNT] = chord_line(
    &BATTLE_CHORDS,
    &BATTLE_KINDS,
    &BATTLE_BASS_PATTERNS,
    BATTLE_BAR,
    BATTLE_EIGHTH,
    0,
    0,
    60,
    6,
    Waveform::Triangle,
);
static BATTLE_DRUM_NOTES: [NoteEvent; BATTLE_DRUM_COUNT] = drum_line(
    &BATTLE_DRUM_KINDS,
    &BATTLE_DRUM_PATTERNS,
    BATTLE_BAR,
    BATTLE_SIXTEENTH,
);
/// The arpeggio, lead and high layer as note lines, then as tones.
pub(super) static BATTLE_ARP_NOTES: [NoteEvent; BATTLE_ARP_COUNT] = chord_line(
    &BATTLE_CHORDS,
    &BATTLE_KINDS,
    &BATTLE_ARP_PATTERNS,
    BATTLE_BAR,
    BATTLE_SIXTEENTH,
    0,
    0,
    40,
    4,
    Waveform::Square,
);
pub(super) static BATTLE_LEAD_NOTES: [NoteEvent; BATTLE_MELODY.len()] = melody_line(
    BATTLE_MELODY,
    BATTLE_SIXTEENTH,
    BATTLE_BAR,
    50,
    6,
    Waveform::Triangle,
);
pub(super) static BATTLE_HIGH_NOTES: [NoteEvent; BATTLE_HIGH_COUNT] = chord_line(
    &shifted(&BATTLE_CHORDS, 12),
    &BATTLE_KINDS,
    &BATTLE_HIGH_PATTERNS,
    BATTLE_BAR,
    BATTLE_EIGHTH,
    0,
    0,
    34,
    0,
    Waveform::Sine,
);
static BATTLE_ARP_TONES: [ToneEvent; tone_count(&BATTLE_ARP_NOTES, TONE_MS)] =
    tone_line(&BATTLE_ARP_NOTES, TONE_MS);
static BATTLE_LEAD_TONES: [ToneEvent; tone_count(&BATTLE_LEAD_NOTES, TONE_MS)] =
    tone_line(&BATTLE_LEAD_NOTES, TONE_MS);
static BATTLE_HIGH_TONES: [ToneEvent; tone_count(&BATTLE_HIGH_NOTES, TONE_MS)] =
    tone_line(&BATTLE_HIGH_NOTES, TONE_MS);

// Shop: F major at 100 BPM with swung eighths, eight bars of one chord each.
// Fmaj7 | Dm7 | Gm7 | C7 | Fmaj7 | Am7 | Gm7 | C7
const SHOP_BPM: u16 = 100;
const SHOP_BEAT: u16 = beat(SHOP_BPM);
const SHOP_BAR: u16 = SHOP_BEAT * 4;
const SHOP_LOOP: u16 = SHOP_BAR * 8;
const SHOP_EIGHTH: u16 = SHOP_BEAT / 2;
const SHOP_SIXTEENTH: u16 = SHOP_BEAT / 4;
/// Off-beat eighths start a sixth of a beat late: a two-to-one swing.
const SHOP_SWING: u16 = SHOP_BEAT / 6;

const F_MAJOR_7: Chord = chord(41, [53, 57, 60, 64]);
const D_MINOR_7: Chord = chord(50, [53, 57, 60, 62]);
const G_MINOR_7: Chord = chord(43, [55, 58, 62, 65]);
const C_SEVEN: Chord = chord(48, [52, 55, 58, 60]);
const A_MINOR_7: Chord = chord(45, [57, 60, 64, 67]);
pub(super) const SHOP_CHORDS: [Chord; 8] = [
    F_MAJOR_7, D_MINOR_7, G_MINOR_7, C_SEVEN, F_MAJOR_7, A_MINOR_7, G_MINOR_7, C_SEVEN,
];
/// F major.
#[cfg(test)]
pub(super) const SHOP_SCALE: [u8; 7] = [0, 2, 4, 5, 7, 9, 10];
const SHOP_KINDS: [u8; 8] = [0; 8];
const SHOP_ARP_PATTERNS: [&[u16]; 1] = [&[up(0), up(1), up(2), up(3), up(2), up(1), up(2), up(3)]];
/// A walking bass in quarter notes.
const SHOP_WALK: &[(u16, u16, u8)] = &[
    (0, 4, 41),
    (4, 4, 45),
    (8, 4, 48),
    (12, 4, 45),
    (16, 4, 50),
    (20, 4, 53),
    (24, 4, 57),
    (28, 4, 53),
    (32, 4, 43),
    (36, 4, 46),
    (40, 4, 50),
    (44, 4, 46),
    (48, 4, 48),
    (52, 4, 52),
    (56, 4, 55),
    (60, 4, 58),
    (64, 4, 41),
    (68, 4, 45),
    (72, 4, 48),
    (76, 4, 52),
    (80, 4, 45),
    (84, 4, 48),
    (88, 4, 52),
    (92, 4, 55),
    (96, 4, 43),
    (100, 4, 46),
    (104, 4, 50),
    (108, 4, 53),
    (112, 4, 48),
    (116, 4, 52),
    (120, 4, 55),
    (124, 3, 60),
];
/// A lazy line that sits on the thirds of the chords.
const SHOP_MELODY: &[(u16, u16, u8)] = &[
    (0, 6, 72),
    (6, 2, 74),
    (8, 8, 76),
    (16, 4, 77),
    (20, 4, 76),
    (24, 8, 72),
    (32, 6, 70),
    (38, 2, 72),
    (40, 8, 74),
    (48, 4, 72),
    (52, 4, 70),
    (56, 8, 67),
    (64, 4, 69),
    (68, 4, 72),
    (72, 4, 77),
    (76, 4, 76),
    (80, 8, 76),
    (88, 4, 72),
    (92, 4, 69),
    (96, 4, 70),
    (100, 4, 74),
    (104, 8, 77),
    (112, 4, 76),
    (116, 4, 74),
    (120, 4, 72),
    (124, 3, 70),
];
const SHOP_DRUM_KINDS: [u8; 8] = [0, 1, 0, 1, 0, 1, 0, 1];
const SHOP_DRUM_PATTERNS: [&[Hit]; 2] = [
    &[
        hit(0, KICK, 56, 48),
        hit(3, HAT, 14, 60),
        hit(4, HAT, 22, 60),
        hit(8, KICK, 52, 48),
        hit(11, HAT, 14, 60),
        hit(12, HAT, 22, 60),
    ],
    &[
        hit(0, KICK, 56, 48),
        hit(3, HAT, 14, 60),
        hit(4, HAT, 22, 60),
        hit(8, KICK, 52, 48),
        hit(11, HAT, 14, 60),
        hit(12, HAT, 22, 60),
        hit(15, HAT, 14, 60),
    ],
];

const SHOP_ARP_COUNT: usize = chord_count(&SHOP_KINDS, &SHOP_ARP_PATTERNS);
const SHOP_DRUM_COUNT: usize = drum_count(&SHOP_DRUM_KINDS, &SHOP_DRUM_PATTERNS);

static SHOP_BASS_NOTES: [NoteEvent; SHOP_WALK.len()] = melody_line(
    SHOP_WALK,
    SHOP_SIXTEENTH,
    SHOP_BAR,
    58,
    4,
    Waveform::Triangle,
);
static SHOP_ARP_NOTES: [NoteEvent; SHOP_ARP_COUNT] = chord_line(
    &SHOP_CHORDS,
    &SHOP_KINDS,
    &SHOP_ARP_PATTERNS,
    SHOP_BAR,
    SHOP_EIGHTH,
    SHOP_SWING,
    0,
    36,
    4,
    Waveform::Sine,
);
static SHOP_LEAD_NOTES: [NoteEvent; SHOP_MELODY.len()] = melody_line(
    SHOP_MELODY,
    SHOP_SIXTEENTH,
    SHOP_BAR,
    46,
    4,
    Waveform::Triangle,
);
static SHOP_DRUM_NOTES: [NoteEvent; SHOP_DRUM_COUNT] = drum_line(
    &SHOP_DRUM_KINDS,
    &SHOP_DRUM_PATTERNS,
    SHOP_BAR,
    SHOP_SIXTEENTH,
);

// Boss themes. The mid-boss theme is C Phrygian at 125 BPM: a square bass
// ostinato that leans on the flat second, syncopated square stabs, a
// triangle lead. The main theme is E flat harmonic minor at 150 BPM: a
// triangle bass in octave leaps with a tritone, a running square arpeggio,
// a square lead, four-on-the-floor drums. Each has three phases: the second
// adds the arpeggio and denser drums, the third adds the high layer and
// moves the whole set up a whole tone.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum BossTheme {
    Mid,
    Main,
    Audit,
    Nasdaq,
    Void404,
    Monolith,
}

/// Everything one Boss theme is made of.
#[derive(Clone, Copy)]
pub(super) struct BossSpec {
    pub chords: [Chord; 16],
    pub melody: &'static [(u16, u16, u8)],
    pub kinds: [u8; 16],
    pub bass: [&'static [u16]; 2],
    pub arp: [&'static [u16]; 2],
    pub high: [&'static [u16]; 2],
    pub drum_kinds: [u8; 16],
    pub drums: [&'static [Hit]; 3],
    pub drums_dense: [&'static [Hit]; 3],
    pub bar_ticks: u16,
    pub loop_ticks: u16,
    pub bass_velocity: u8,
    pub arp_velocity: u8,
    pub lead_velocity: u8,
    pub bass_wave: Waveform,
    pub arp_wave: Waveform,
    pub lead_wave: Waveform,
    pub high_wave: Waveform,
}

const MID_BPM: u16 = 125;
const MID_BAR: u16 = beat(MID_BPM) * 4;
const MID_LOOP: u16 = MID_BAR * 16;

const C_MINOR: Chord = chord(36, [48, 51, 55, 60]);
const D_FLAT_MAJOR: Chord = chord(37, [49, 53, 56, 61]);
const A_FLAT_MAJOR: Chord = chord(44, [56, 60, 63, 68]);
const B_FLAT_MAJOR: Chord = chord(46, [58, 62, 65, 70]);
const G_SEVEN_FLAT_NINE: Chord = chord(43, [55, 59, 62, 65]);
const MID_CHORDS: [Chord; 16] = [
    C_MINOR,
    C_MINOR,
    D_FLAT_MAJOR,
    D_FLAT_MAJOR,
    C_MINOR,
    C_MINOR,
    A_FLAT_MAJOR,
    A_FLAT_MAJOR,
    C_MINOR,
    C_MINOR,
    D_FLAT_MAJOR,
    D_FLAT_MAJOR,
    B_FLAT_MAJOR,
    B_FLAT_MAJOR,
    G_SEVEN_FLAT_NINE,
    G_SEVEN_FLAT_NINE,
];
/// C Phrygian, with D natural over the Bb and G chords and B natural as the
/// leading tone of the dominant.
#[cfg(test)]
pub(super) const MID_SCALE: [u8; 9] = [0, 1, 2, 3, 5, 7, 8, 10, 11];
const MID_KINDS: [u8; 16] = [0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1];
const MID_BASS: [&[u16]; 2] = [
    &[
        BASS,
        BASS,
        BASS,
        above(ROOT, 1),
        BASS,
        BASS,
        above(ROOT, 1),
        BASS,
        BASS,
        BASS,
        BASS,
        above(ROOT, 1),
        BASS,
        BASS,
        above(ROOT, 7),
        above(ROOT, 1),
    ],
    &[
        BASS,
        BASS,
        up(ROOT),
        BASS,
        BASS,
        above(ROOT, 1),
        BASS,
        BASS,
        BASS,
        BASS,
        up(ROOT),
        BASS,
        above(ROOT, 7),
        BASS,
        above(ROOT, 1),
        above(ROOT, 7),
    ],
];
const MID_ARP: [&[u16]; 2] = [
    &[
        up(3),
        REST,
        REST,
        up(2),
        REST,
        REST,
        up(3),
        REST,
        REST,
        REST,
        up(1),
        REST,
        up(2),
        REST,
        REST,
        REST,
    ],
    &[
        up(3),
        REST,
        REST,
        up(2),
        REST,
        REST,
        up(3),
        REST,
        REST,
        REST,
        up(2),
        REST,
        up(3),
        REST,
        up(1),
        REST,
    ],
];
const MID_HIGH: [&[u16]; 2] = [
    &[high(3), REST, REST, high(2), REST, REST, high(1), REST],
    &[high(2), REST, high(3), REST, REST, high(1), REST, REST],
];
/// Half notes that lean on the flat second, then the same harmony in running
/// eighths and a climb through the dominant.
const MID_MELODY: &[(u16, u16, u8)] = &[
    (0, 8, 72),
    (8, 8, 73),
    (16, 12, 72),
    (28, 4, 70),
    (32, 8, 77),
    (40, 8, 80),
    (48, 12, 73),
    (60, 4, 72),
    (64, 4, 79),
    (68, 4, 77),
    (72, 8, 75),
    (80, 8, 74),
    (88, 8, 72),
    (96, 8, 75),
    (104, 8, 80),
    (112, 12, 79),
    (124, 3, 75),
    (128, 2, 72),
    (130, 2, 75),
    (132, 2, 79),
    (134, 2, 75),
    (136, 2, 72),
    (138, 2, 75),
    (140, 2, 79),
    (142, 2, 84),
    (144, 8, 84),
    (152, 8, 82),
    (160, 2, 73),
    (162, 2, 77),
    (164, 2, 80),
    (166, 2, 77),
    (168, 2, 73),
    (170, 2, 77),
    (172, 2, 80),
    (174, 2, 85),
    (176, 8, 85),
    (184, 8, 80),
    (192, 2, 82),
    (194, 2, 86),
    (196, 2, 89),
    (198, 2, 86),
    (200, 2, 82),
    (202, 2, 86),
    (204, 2, 89),
    (206, 2, 94),
    (208, 8, 82),
    (216, 8, 77),
    (224, 4, 79),
    (228, 4, 83),
    (232, 4, 86),
    (236, 4, 89),
    (240, 8, 92),
    (248, 7, 91),
];
const MID_DRUM_KINDS: [u8; 16] = [0, 1, 0, 1, 0, 1, 0, 2, 0, 1, 0, 1, 0, 1, 0, 2];
const MID_DRUMS: [&[Hit]; 3] = [
    &[
        hit(0, KICK, 72, 50),
        hit(2, HAT, 18, 60),
        hit(4, SNARE, 56, 55),
        hit(6, HAT, 18, 60),
        hit(8, KICK, 72, 50),
        hit(10, HAT, 18, 60),
        hit(12, SNARE, 56, 55),
        hit(14, HAT, 18, 60),
    ],
    &[
        hit(0, KICK, 72, 50),
        hit(2, HAT, 18, 60),
        hit(4, SNARE, 56, 55),
        hit(6, KICK, 62, 50),
        hit(8, KICK, 72, 50),
        hit(10, HAT, 18, 60),
        hit(12, SNARE, 56, 55),
        hit(14, SNARE, 44, 55),
        hit(15, HAT, 14, 60),
    ],
    &[
        hit(0, KICK, 72, 50),
        hit(4, SNARE, 56, 55),
        hit(8, KICK, 72, 50),
        hit(10, TOM, 60, 48),
        hit(12, TOM, 64, 45),
        hit(14, TOM, 68, 41),
    ],
];
const MID_DRUMS_DENSE: [&[Hit]; 3] = [
    &[
        hit(0, KICK, 72, 50),
        hit(1, HAT, 16, 60),
        hit(2, HAT, 18, 60),
        hit(4, SNARE, 56, 55),
        hit(5, HAT, 16, 60),
        hit(6, KICK, 60, 50),
        hit(8, KICK, 72, 50),
        hit(9, HAT, 16, 60),
        hit(10, HAT, 18, 60),
        hit(12, SNARE, 56, 55),
        hit(13, HAT, 16, 60),
        hit(14, KICK, 60, 50),
    ],
    &[
        hit(0, KICK, 72, 50),
        hit(1, HAT, 16, 60),
        hit(2, HAT, 18, 60),
        hit(4, SNARE, 56, 55),
        hit(5, HAT, 16, 60),
        hit(6, KICK, 60, 50),
        hit(8, KICK, 72, 50),
        hit(10, KICK, 64, 50),
        hit(12, SNARE, 56, 55),
        hit(14, SNARE, 46, 55),
        hit(15, HAT, 16, 60),
    ],
    &[
        hit(0, KICK, 72, 50),
        hit(4, SNARE, 56, 55),
        hit(8, KICK, 72, 50),
        hit(10, TOM, 60, 48),
        hit(12, TOM, 64, 45),
        hit(14, TOM, 68, 41),
    ],
];

const MAIN_BPM: u16 = 150;
const MAIN_BAR: u16 = beat(MAIN_BPM) * 4;
const MAIN_LOOP: u16 = MAIN_BAR * 16;

const E_FLAT_MINOR: Chord = chord(39, [51, 54, 58, 63]);
const C_FLAT_MAJOR: Chord = chord(35, [47, 51, 54, 59]);
const B_FLAT_SEVEN: Chord = chord(34, [46, 50, 53, 56]);
const MAIN_A_FLAT: Chord = chord(32, [56, 60, 63, 68]);
const MAIN_CHORDS: [Chord; 16] = [
    E_FLAT_MINOR,
    E_FLAT_MINOR,
    C_FLAT_MAJOR,
    C_FLAT_MAJOR,
    D_FLAT_MAJOR,
    D_FLAT_MAJOR,
    B_FLAT_SEVEN,
    B_FLAT_SEVEN,
    E_FLAT_MINOR,
    E_FLAT_MINOR,
    MAIN_A_FLAT,
    MAIN_A_FLAT,
    C_FLAT_MAJOR,
    C_FLAT_MAJOR,
    B_FLAT_SEVEN,
    B_FLAT_SEVEN,
];
/// E flat harmonic minor, with D flat over its major chord and C natural
/// over the subdominant.
#[cfg(test)]
pub(super) const MAIN_SCALE: [u8; 9] = [0, 1, 2, 3, 5, 6, 8, 10, 11];
const MAIN_KINDS: [u8; 16] = [0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1];
const MAIN_BASS: [&[u16]; 2] = [
    &[
        BASS,
        up(ROOT),
        BASS,
        up(ROOT),
        BASS,
        up(ROOT),
        BASS,
        above(ROOT, 6),
    ],
    &[
        BASS,
        up(ROOT),
        BASS,
        up(ROOT),
        above(ROOT, 6),
        up(ROOT),
        BASS,
        up(ROOT),
    ],
];
const MAIN_ARP: [&[u16]; 2] = [
    &[
        up(0),
        up(2),
        up(1),
        up(2),
        up(3),
        up(2),
        up(1),
        up(2),
        up(0),
        up(2),
        up(1),
        up(2),
        up(3),
        up(2),
        up(1),
        up(3),
    ],
    &[
        up(3),
        up(2),
        up(1),
        up(2),
        up(0),
        up(2),
        up(1),
        up(2),
        up(3),
        up(2),
        up(1),
        up(2),
        up(0),
        up(1),
        up(2),
        up(1),
    ],
];
const MAIN_HIGH: [&[u16]; 2] = [
    &[high(3), REST, high(1), REST, high(2), REST, high(3), REST],
    &[high(2), REST, high(3), REST, high(1), REST, high(2), REST],
];
/// Dotted quarters up the tonic triad, then the same harmony in running
/// eighths and a climb through the dominant.
const MAIN_MELODY: &[(u16, u16, u8)] = &[
    (0, 6, 75),
    (6, 2, 78),
    (8, 8, 82),
    (16, 4, 80),
    (20, 4, 78),
    (24, 8, 75),
    (32, 6, 78),
    (38, 2, 75),
    (40, 8, 71),
    (48, 4, 75),
    (52, 4, 78),
    (56, 8, 83),
    (64, 6, 80),
    (70, 2, 77),
    (72, 8, 73),
    (80, 4, 77),
    (84, 4, 80),
    (88, 8, 85),
    (96, 6, 82),
    (102, 2, 80),
    (104, 8, 77),
    (112, 4, 74),
    (116, 4, 77),
    (120, 4, 80),
    (124, 3, 82),
    (128, 2, 75),
    (130, 2, 78),
    (132, 2, 82),
    (134, 2, 78),
    (136, 2, 75),
    (138, 2, 78),
    (140, 2, 82),
    (142, 2, 87),
    (144, 4, 86),
    (148, 4, 82),
    (152, 8, 78),
    (160, 2, 80),
    (162, 2, 84),
    (164, 4, 87),
    (168, 4, 84),
    (172, 8, 80),
    (176, 4, 87),
    (180, 4, 84),
    (184, 8, 80),
    (192, 2, 83),
    (194, 2, 87),
    (196, 2, 90),
    (198, 2, 87),
    (200, 2, 83),
    (202, 2, 87),
    (204, 2, 90),
    (206, 2, 95),
    (208, 8, 90),
    (216, 8, 87),
    (224, 4, 82),
    (228, 4, 86),
    (232, 4, 89),
    (236, 4, 92),
    (240, 8, 86),
    (248, 7, 82),
];
const MAIN_DRUM_KINDS: [u8; 16] = [0, 1, 0, 1, 0, 1, 0, 2, 0, 1, 0, 1, 0, 1, 0, 2];
const MAIN_DRUMS: [&[Hit]; 3] = [
    &[
        hit(0, KICK, 74, 50),
        hit(2, HAT, 20, 60),
        hit(4, KICK, 66, 50),
        hit(6, HAT, 20, 60),
        hit(8, KICK, 74, 50),
        hit(10, HAT, 20, 60),
        hit(12, SNARE, 58, 55),
        hit(14, HAT, 20, 60),
    ],
    &[
        hit(0, KICK, 74, 50),
        hit(2, HAT, 20, 60),
        hit(4, KICK, 66, 50),
        hit(6, HAT, 20, 60),
        hit(8, KICK, 74, 50),
        hit(10, SNARE, 50, 55),
        hit(12, KICK, 66, 50),
        hit(14, SNARE, 52, 55),
    ],
    &[
        hit(0, KICK, 74, 50),
        hit(4, KICK, 66, 50),
        hit(8, KICK, 74, 50),
        hit(10, TOM, 60, 48),
        hit(12, TOM, 64, 45),
        hit(14, TOM, 68, 41),
    ],
];
const MAIN_DRUMS_DENSE: [&[Hit]; 3] = [
    &[
        hit(0, KICK, 74, 50),
        hit(1, HAT, 16, 60),
        hit(2, HAT, 20, 60),
        hit(4, KICK, 66, 50),
        hit(5, HAT, 16, 60),
        hit(6, HAT, 20, 60),
        hit(8, KICK, 74, 50),
        hit(9, HAT, 16, 60),
        hit(10, SNARE, 50, 55),
        hit(11, HAT, 16, 60),
        hit(12, KICK, 66, 50),
        hit(14, SNARE, 58, 55),
        hit(15, HAT, 18, 60),
    ],
    &[
        hit(0, KICK, 74, 50),
        hit(1, HAT, 16, 60),
        hit(2, HAT, 20, 60),
        hit(4, KICK, 66, 50),
        hit(5, HAT, 16, 60),
        hit(6, KICK, 62, 50),
        hit(8, KICK, 74, 50),
        hit(9, HAT, 16, 60),
        hit(10, SNARE, 50, 55),
        hit(12, SNARE, 56, 55),
        hit(13, HAT, 16, 60),
        hit(14, SNARE, 52, 55),
        hit(15, HAT, 18, 60),
    ],
    &[
        hit(0, KICK, 74, 50),
        hit(4, KICK, 66, 50),
        hit(8, KICK, 74, 50),
        hit(10, TOM, 60, 48),
        hit(12, TOM, 64, 45),
        hit(14, TOM, 68, 41),
    ],
];

pub(super) const MID: BossSpec = BossSpec {
    chords: MID_CHORDS,
    melody: MID_MELODY,
    kinds: MID_KINDS,
    bass: MID_BASS,
    arp: MID_ARP,
    high: MID_HIGH,
    drum_kinds: MID_DRUM_KINDS,
    drums: MID_DRUMS,
    drums_dense: MID_DRUMS_DENSE,
    bar_ticks: MID_BAR,
    loop_ticks: MID_LOOP,
    bass_velocity: 52,
    arp_velocity: 44,
    lead_velocity: 52,
    bass_wave: Waveform::Square,
    arp_wave: Waveform::Square,
    lead_wave: Waveform::Triangle,
    high_wave: Waveform::Sine,
};
pub(super) const MAIN: BossSpec = BossSpec {
    chords: MAIN_CHORDS,
    melody: MAIN_MELODY,
    kinds: MAIN_KINDS,
    bass: MAIN_BASS,
    arp: MAIN_ARP,
    high: MAIN_HIGH,
    drum_kinds: MAIN_DRUM_KINDS,
    drums: MAIN_DRUMS,
    drums_dense: MAIN_DRUMS_DENSE,
    bar_ticks: MAIN_BAR,
    loop_ticks: MAIN_LOOP,
    bass_velocity: 76,
    arp_velocity: 38,
    lead_velocity: 46,
    bass_wave: Waveform::Triangle,
    arp_wave: Waveform::Square,
    lead_wave: Waveform::Square,
    high_wave: Waveform::Triangle,
};

// ── Endgame Boss Theme 9: Debt Collector (Audit) ────────────────────────────
// D Locrian / Blues Minor at 142.86 BPM (`BAR = 2016 = 48 * 42`, `step = 126`).
const AUDIT_BAR: u16 = 2016;
const AUDIT_LOOP: u16 = AUDIT_BAR * 16;
const _: () = assert!(AUDIT_BAR.is_multiple_of(48));

const D_DIM_A: Chord = chord(38, [50, 53, 56, 62]);
const EF_MAJ_A: Chord = chord(39, [51, 55, 58, 63]);
const G_MIN_A: Chord = chord(43, [55, 58, 62, 67]);
const AF_MAJ_A: Chord = chord(44, [56, 60, 63, 68]);
const C_MIN_A: Chord = chord(36, [48, 51, 55, 60]);
const D_MIN_A: Chord = chord(38, [50, 53, 57, 62]);
const AUDIT_CHORDS: [Chord; 16] = [
    D_DIM_A, D_DIM_A, EF_MAJ_A, EF_MAJ_A, D_DIM_A, D_DIM_A, G_MIN_A, AF_MAJ_A, D_DIM_A, D_DIM_A,
    EF_MAJ_A, EF_MAJ_A, C_MIN_A, G_MIN_A, AF_MAJ_A, D_MIN_A,
];
#[cfg(test)]
pub(super) const AUDIT_SCALE: [u8; 8] = [0, 2, 3, 5, 7, 8, 9, 10];
const AUDIT_KINDS: [u8; 16] = [0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1];
const AUDIT_BASS: [&[u16]; 2] = [
    &[
        BASS,
        above(ROOT, 1),
        BASS,
        above(ROOT, 6),
        BASS,
        up(ROOT),
        BASS,
        above(ROOT, 1),
    ],
    &[
        BASS,
        above(ROOT, 6),
        BASS,
        above(ROOT, 1),
        BASS,
        above(ROOT, 7),
        BASS,
        up(ROOT),
    ],
];
const AUDIT_ARP: [&[u16]; 2] = [
    &[
        up(0),
        REST,
        up(2),
        up(1),
        up(3),
        REST,
        up(2),
        up(0),
        up(1),
        REST,
        up(2),
        up(3),
        up(2),
        REST,
        up(1),
        REST,
    ],
    &[
        up(3),
        REST,
        up(1),
        up(2),
        up(0),
        REST,
        up(2),
        up(3),
        up(2),
        REST,
        up(1),
        up(0),
        up(2),
        REST,
        up(3),
        REST,
    ],
];
const AUDIT_HIGH: [&[u16]; 2] = [
    &[high(2), REST, REST, high(3), REST, high(1), REST, REST],
    &[high(3), REST, high(2), REST, REST, high(0), REST, high(2)],
];
const AUDIT_MELODY: &[(u16, u16, u8)] = &[
    (0, 4, 74),
    (4, 4, 77),
    (8, 4, 80),
    (12, 4, 79),
    (16, 6, 77),
    (22, 2, 75),
    (24, 8, 74),
    (32, 4, 75),
    (36, 4, 79),
    (40, 4, 82),
    (44, 4, 80),
    (48, 8, 79),
    (56, 8, 75),
    (64, 4, 74),
    (68, 4, 80),
    (72, 4, 79),
    (76, 4, 77),
    (80, 6, 75),
    (86, 2, 74),
    (88, 8, 77),
    (96, 4, 79),
    (100, 4, 82),
    (104, 8, 86),
    (112, 4, 84),
    (116, 4, 82),
    (120, 7, 80),
    (128, 2, 74),
    (130, 2, 77),
    (132, 2, 80),
    (134, 2, 86),
    (136, 4, 84),
    (140, 4, 80),
    (144, 4, 79),
    (148, 4, 77),
    (152, 8, 74),
    (160, 2, 75),
    (162, 2, 79),
    (164, 2, 82),
    (166, 2, 87),
    (168, 4, 86),
    (172, 4, 82),
    (176, 8, 80),
    (184, 8, 79),
    (192, 4, 84),
    (196, 4, 82),
    (200, 4, 79),
    (204, 4, 75),
    (208, 4, 79),
    (212, 4, 82),
    (216, 8, 86),
    (224, 4, 87),
    (228, 4, 84),
    (232, 4, 80),
    (236, 4, 79),
    (240, 4, 81),
    (244, 4, 86),
    (248, 7, 74),
];
const AUDIT_DRUM_KINDS: [u8; 16] = [0, 1, 0, 1, 0, 1, 0, 2, 0, 1, 0, 1, 0, 1, 0, 2];
const AUDIT_DRUMS: [&[Hit]; 3] = [
    &[
        hit(0, KICK, 72, 48),
        hit(2, HAT, 20, 60),
        hit(4, SNARE, 54, 54),
        hit(6, HAT, 20, 60),
        hit(8, KICK, 72, 48),
        hit(10, HAT, 20, 60),
        hit(12, SNARE, 58, 54),
        hit(14, HAT, 20, 60),
    ],
    &[
        hit(0, KICK, 72, 48),
        hit(3, KICK, 60, 48),
        hit(4, SNARE, 56, 54),
        hit(6, HAT, 20, 60),
        hit(8, KICK, 72, 48),
        hit(10, KICK, 62, 48),
        hit(12, SNARE, 58, 54),
        hit(14, HAT, 20, 60),
    ],
    &[
        hit(0, KICK, 72, 48),
        hit(4, SNARE, 58, 54),
        hit(8, TOM, 60, 46),
        hit(10, TOM, 64, 43),
        hit(12, TOM, 68, 40),
        hit(14, HAT, 22, 60),
    ],
];
const AUDIT_DRUMS_DENSE: [&[Hit]; 3] = [
    &[
        hit(0, KICK, 72, 48),
        hit(1, HAT, 16, 60),
        hit(2, HAT, 20, 60),
        hit(4, SNARE, 56, 54),
        hit(5, HAT, 16, 60),
        hit(6, KICK, 62, 48),
        hit(8, KICK, 72, 48),
        hit(9, HAT, 16, 60),
        hit(10, HAT, 20, 60),
        hit(12, SNARE, 58, 54),
        hit(13, HAT, 16, 60),
        hit(14, SNARE, 50, 54),
        hit(15, HAT, 18, 60),
    ],
    &[
        hit(0, KICK, 72, 48),
        hit(2, KICK, 64, 48),
        hit(3, HAT, 16, 60),
        hit(4, SNARE, 56, 54),
        hit(6, KICK, 62, 48),
        hit(8, KICK, 72, 48),
        hit(9, HAT, 16, 60),
        hit(10, SNARE, 50, 54),
        hit(12, SNARE, 58, 54),
        hit(14, SNARE, 52, 54),
        hit(15, HAT, 18, 60),
    ],
    &[
        hit(0, KICK, 72, 48),
        hit(2, HAT, 18, 60),
        hit(4, SNARE, 58, 54),
        hit(8, TOM, 60, 46),
        hit(10, TOM, 64, 43),
        hit(12, TOM, 68, 40),
        hit(14, SNARE, 56, 54),
        hit(15, HAT, 18, 60),
    ],
];
pub(super) const AUDIT: BossSpec = BossSpec {
    chords: AUDIT_CHORDS,
    melody: AUDIT_MELODY,
    kinds: AUDIT_KINDS,
    bass: AUDIT_BASS,
    arp: AUDIT_ARP,
    high: AUDIT_HIGH,
    drum_kinds: AUDIT_DRUM_KINDS,
    drums: AUDIT_DRUMS,
    drums_dense: AUDIT_DRUMS_DENSE,
    bar_ticks: AUDIT_BAR,
    loop_ticks: AUDIT_LOOP,
    bass_velocity: 54,
    arp_velocity: 42,
    lead_velocity: 50,
    bass_wave: Waveform::Square,
    arp_wave: Waveform::Square,
    lead_wave: Waveform::Triangle,
    high_wave: Waveform::Sine,
};

// ── Endgame Boss Theme 10: 5F Nasdaq Behemoth (Opening Bell Bull/Bear) ──────
// G Mixolydian -> G Minor at 157.89 BPM (`BAR = 1824 = 48 * 38`, `step = 114`).
const NASDAQ_BAR: u16 = 1824;
const NASDAQ_LOOP: u16 = NASDAQ_BAR * 16;
const _: () = assert!(NASDAQ_BAR.is_multiple_of(48));

const G_DOM_N: Chord = chord(43, [55, 59, 62, 65]);
const F_MAJ_N: Chord = chord(41, [53, 57, 60, 65]);
const C_MAJ_N: Chord = chord(36, [48, 52, 55, 60]);
const G_MIN_N: Chord = chord(43, [55, 58, 62, 67]);
const EF_MAJ_N: Chord = chord(39, [51, 55, 58, 63]);
const D_MIN_N: Chord = chord(38, [50, 53, 57, 62]);
const NASDAQ_CHORDS: [Chord; 16] = [
    G_DOM_N, G_DOM_N, F_MAJ_N, C_MAJ_N, G_DOM_N, G_DOM_N, F_MAJ_N, D_MIN_N, G_MIN_N, G_MIN_N,
    EF_MAJ_N, F_MAJ_N, G_MIN_N, EF_MAJ_N, C_MAJ_N, D_MIN_N,
];
#[cfg(test)]
pub(super) const NASDAQ_SCALE: [u8; 9] = [0, 2, 3, 4, 5, 7, 9, 10, 11];
const NASDAQ_KINDS: [u8; 16] = [0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1];
const NASDAQ_BASS: [&[u16]; 2] = [
    &[
        BASS,
        up(ROOT),
        BASS,
        up(ROOT),
        BASS,
        above(ROOT, 7),
        BASS,
        up(ROOT),
    ],
    &[
        BASS,
        BASS,
        up(ROOT),
        BASS,
        above(ROOT, 7),
        up(ROOT),
        BASS,
        up(ROOT),
    ],
];
const NASDAQ_ARP: [&[u16]; 2] = [
    &[
        up(0),
        up(1),
        up(2),
        up(3),
        up(2),
        up(1),
        up(3),
        up(2),
        up(0),
        up(1),
        up(2),
        up(3),
        up(3),
        up(2),
        up(1),
        up(2),
    ],
    &[
        up(3),
        up(2),
        up(3),
        up(1),
        up(2),
        up(0),
        up(1),
        up(2),
        up(3),
        up(2),
        up(1),
        up(0),
        up(2),
        up(3),
        up(2),
        up(1),
    ],
];
const NASDAQ_HIGH: [&[u16]; 2] = [
    &[
        high(3),
        high(2),
        REST,
        high(3),
        REST,
        high(1),
        high(2),
        REST,
    ],
    &[
        high(2),
        REST,
        high(3),
        high(2),
        high(1),
        REST,
        high(3),
        REST,
    ],
];
const NASDAQ_MELODY: &[(u16, u16, u8)] = &[
    (0, 4, 79),
    (4, 4, 83),
    (8, 4, 86),
    (12, 4, 89),
    (16, 4, 91),
    (20, 4, 89),
    (24, 8, 86),
    (32, 4, 89),
    (36, 4, 86),
    (40, 4, 84),
    (44, 4, 81),
    (48, 8, 84),
    (56, 8, 79),
    (64, 2, 79),
    (66, 2, 83),
    (68, 4, 86),
    (72, 4, 91),
    (76, 4, 89),
    (80, 4, 88),
    (84, 4, 86),
    (88, 8, 83),
    (96, 4, 81),
    (100, 4, 84),
    (104, 8, 89),
    (112, 4, 86),
    (116, 4, 84),
    (120, 7, 81),
    (128, 4, 79),
    (132, 4, 82),
    (136, 4, 86),
    (140, 4, 91),
    (144, 4, 89),
    (148, 4, 86),
    (152, 8, 82),
    (160, 4, 87),
    (164, 4, 86),
    (168, 4, 82),
    (172, 4, 79),
    (176, 4, 81),
    (180, 4, 84),
    (184, 8, 89),
    (192, 2, 79),
    (194, 2, 82),
    (196, 2, 86),
    (198, 2, 91),
    (200, 4, 89),
    (204, 4, 86),
    (208, 4, 87),
    (212, 4, 86),
    (216, 8, 82),
    (224, 4, 84),
    (228, 4, 88),
    (232, 4, 91),
    (236, 4, 88),
    (240, 4, 86),
    (244, 4, 84),
    (248, 7, 81),
];
const NASDAQ_DRUM_KINDS: [u8; 16] = [0, 1, 0, 1, 0, 1, 0, 2, 0, 1, 0, 1, 0, 1, 0, 2];
const NASDAQ_DRUMS: [&[Hit]; 3] = [
    &[
        hit(0, KICK, 74, 52),
        hit(2, HAT, 20, 62),
        hit(4, KICK, 66, 52),
        hit(6, HAT, 20, 62),
        hit(8, KICK, 74, 52),
        hit(10, HAT, 20, 62),
        hit(12, SNARE, 56, 56),
        hit(14, HAT, 20, 62),
    ],
    &[
        hit(0, KICK, 74, 52),
        hit(2, HAT, 20, 62),
        hit(4, SNARE, 54, 56),
        hit(6, KICK, 64, 52),
        hit(8, KICK, 74, 52),
        hit(10, HAT, 20, 62),
        hit(12, SNARE, 58, 56),
        hit(14, HAT, 20, 62),
    ],
    &[
        hit(0, KICK, 74, 52),
        hit(4, KICK, 66, 52),
        hit(8, TOM, 62, 50),
        hit(10, TOM, 66, 47),
        hit(12, TOM, 70, 44),
        hit(14, HAT, 22, 62),
    ],
];
const NASDAQ_DRUMS_DENSE: [&[Hit]; 3] = [
    &[
        hit(0, KICK, 74, 52),
        hit(1, HAT, 16, 62),
        hit(2, HAT, 20, 62),
        hit(4, KICK, 68, 52),
        hit(5, HAT, 16, 62),
        hit(6, HAT, 20, 62),
        hit(8, KICK, 74, 52),
        hit(9, HAT, 16, 62),
        hit(10, SNARE, 50, 56),
        hit(12, SNARE, 58, 56),
        hit(13, HAT, 16, 62),
        hit(14, SNARE, 52, 56),
        hit(15, HAT, 18, 62),
    ],
    &[
        hit(0, KICK, 74, 52),
        hit(1, HAT, 16, 62),
        hit(2, KICK, 62, 52),
        hit(4, SNARE, 56, 56),
        hit(5, HAT, 16, 62),
        hit(6, KICK, 64, 52),
        hit(8, KICK, 74, 52),
        hit(10, SNARE, 50, 56),
        hit(11, HAT, 16, 62),
        hit(12, SNARE, 58, 56),
        hit(14, SNARE, 52, 56),
        hit(15, HAT, 18, 62),
    ],
    &[
        hit(0, KICK, 74, 52),
        hit(2, HAT, 18, 62),
        hit(4, KICK, 66, 52),
        hit(8, TOM, 62, 50),
        hit(10, TOM, 66, 47),
        hit(12, TOM, 70, 44),
        hit(14, SNARE, 56, 56),
        hit(15, HAT, 18, 62),
    ],
];
pub(super) const NASDAQ: BossSpec = BossSpec {
    chords: NASDAQ_CHORDS,
    melody: NASDAQ_MELODY,
    kinds: NASDAQ_KINDS,
    bass: NASDAQ_BASS,
    arp: NASDAQ_ARP,
    high: NASDAQ_HIGH,
    drum_kinds: NASDAQ_DRUM_KINDS,
    drums: NASDAQ_DRUMS,
    drums_dense: NASDAQ_DRUMS_DENSE,
    bar_ticks: NASDAQ_BAR,
    loop_ticks: NASDAQ_LOOP,
    bass_velocity: 70,
    arp_velocity: 40,
    lead_velocity: 46,
    bass_wave: Waveform::Triangle,
    arp_wave: Waveform::Triangle,
    lead_wave: Waveform::Square,
    high_wave: Waveform::Sine,
};

// ── Endgame Boss Theme 11: 404 Undefined Void (Whole-Tone Glitch) ───────────
// F# Whole-Tone + 2 glitch offsets (`G`, `C#`) at 150.00 BPM (`BAR = 1920 = 48 * 40`, `step = 120`).
const VOID404_BAR: u16 = 1920;
const VOID404_LOOP: u16 = VOID404_BAR * 16;
const _: () = assert!(VOID404_BAR.is_multiple_of(48));

const FS_AUG_V: Chord = chord(42, [54, 58, 62, 66]);
const GS_AUG_V: Chord = chord(44, [56, 60, 64, 68]);
const C_WT_V: Chord = chord(36, [48, 52, 54, 60]);
const D_WT_V: Chord = chord(38, [50, 54, 56, 62]);
const AS_WT_V: Chord = chord(46, [58, 62, 64, 70]);
const VOID404_CHORDS: [Chord; 16] = [
    FS_AUG_V, FS_AUG_V, GS_AUG_V, C_WT_V, FS_AUG_V, D_WT_V, GS_AUG_V, AS_WT_V, FS_AUG_V, C_WT_V,
    D_WT_V, GS_AUG_V, FS_AUG_V, AS_WT_V, C_WT_V, FS_AUG_V,
];
#[cfg(test)]
pub(super) const VOID404_SCALE: [u8; 8] = [0, 1, 2, 4, 6, 7, 8, 10];
const VOID404_KINDS: [u8; 16] = [0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1];
const VOID404_BASS: [&[u16]; 2] = [
    &[
        BASS,
        REST,
        above(ROOT, 1),
        BASS,
        above(ROOT, 6),
        REST,
        up(ROOT),
        BASS,
    ],
    &[
        BASS,
        above(ROOT, 6),
        REST,
        BASS,
        above(ROOT, 1),
        up(ROOT),
        REST,
        above(ROOT, 6),
    ],
];
const VOID404_ARP: [&[u16]; 2] = [
    &[
        up(0),
        REST,
        up(3),
        up(1),
        REST,
        up(2),
        up(0),
        REST,
        up(3),
        up(2),
        REST,
        up(1),
        up(3),
        REST,
        up(0),
        REST,
    ],
    &[
        up(2),
        up(0),
        REST,
        up(3),
        up(1),
        REST,
        up(2),
        up(3),
        REST,
        up(0),
        up(2),
        REST,
        up(1),
        up(3),
        REST,
        REST,
    ],
];
const VOID404_HIGH: [&[u16]; 2] = [
    &[high(0), REST, high(3), REST, REST, high(2), REST, high(1)],
    &[REST, high(2), REST, high(0), high(3), REST, high(1), REST],
];
const VOID404_MELODY: &[(u16, u16, u8)] = &[
    (0, 2, 78),
    (2, 2, 79),
    (4, 4, 82),
    (8, 2, 86),
    (10, 2, 85),
    (12, 4, 82),
    (16, 4, 78),
    (20, 4, 80),
    (24, 4, 84),
    (28, 4, 82),
    (32, 2, 80),
    (34, 2, 84),
    (36, 4, 88),
    (40, 4, 85),
    (44, 4, 84),
    (48, 4, 88),
    (52, 4, 86),
    (56, 8, 84),
    (64, 2, 78),
    (66, 2, 82),
    (68, 2, 86),
    (70, 2, 90),
    (72, 4, 85),
    (76, 4, 86),
    (80, 4, 84),
    (84, 4, 80),
    (88, 8, 78),
    (96, 2, 80),
    (98, 2, 79),
    (100, 4, 84),
    (104, 4, 88),
    (108, 4, 86),
    (112, 4, 82),
    (116, 4, 86),
    (120, 7, 88),
    (128, 2, 90),
    (130, 2, 86),
    (132, 2, 85),
    (134, 2, 82),
    (136, 4, 78),
    (140, 4, 79),
    (144, 4, 84),
    (148, 4, 88),
    (152, 8, 86),
    (160, 2, 86),
    (162, 2, 84),
    (164, 4, 80),
    (168, 4, 78),
    (172, 4, 79),
    (176, 4, 80),
    (180, 4, 84),
    (184, 8, 88),
    (192, 2, 78),
    (194, 2, 79),
    (196, 2, 82),
    (198, 2, 85),
    (200, 4, 86),
    (204, 4, 90),
    (208, 4, 88),
    (212, 4, 86),
    (216, 8, 82),
    (224, 4, 84),
    (228, 4, 85),
    (232, 4, 88),
    (236, 4, 86),
    (240, 4, 82),
    (244, 4, 79),
    (248, 7, 78),
];
const VOID404_DRUM_KINDS: [u8; 16] = [0, 1, 0, 1, 0, 1, 0, 2, 0, 1, 0, 1, 0, 1, 0, 2];
const VOID404_DRUMS: [&[Hit]; 3] = [
    &[
        hit(0, KICK, 72, 50),
        hit(3, HAT, 22, 64),
        hit(4, SNARE, 54, 58),
        hit(7, KICK, 62, 50),
        hit(10, SNARE, 56, 58),
        hit(13, HAT, 22, 64),
        hit(14, KICK, 68, 50),
    ],
    &[
        hit(0, KICK, 72, 50),
        hit(2, HAT, 20, 64),
        hit(5, SNARE, 54, 58),
        hit(8, KICK, 70, 50),
        hit(11, HAT, 22, 64),
        hit(12, SNARE, 58, 58),
        hit(14, HAT, 20, 64),
    ],
    &[
        hit(0, KICK, 72, 50),
        hit(4, SNARE, 56, 58),
        hit(8, TOM, 62, 50),
        hit(11, TOM, 66, 46),
        hit(13, TOM, 70, 42),
        hit(15, HAT, 20, 64),
    ],
];
const VOID404_DRUMS_DENSE: [&[Hit]; 3] = [
    &[
        hit(0, KICK, 72, 50),
        hit(1, HAT, 18, 64),
        hit(3, KICK, 64, 50),
        hit(4, SNARE, 56, 58),
        hit(6, HAT, 20, 64),
        hit(7, KICK, 66, 50),
        hit(9, HAT, 18, 64),
        hit(10, SNARE, 56, 58),
        hit(12, KICK, 68, 50),
        hit(13, HAT, 18, 64),
        hit(14, SNARE, 54, 58),
        hit(15, HAT, 18, 64),
    ],
    &[
        hit(0, KICK, 72, 50),
        hit(2, KICK, 64, 50),
        hit(3, HAT, 18, 64),
        hit(5, SNARE, 56, 58),
        hit(6, HAT, 18, 64),
        hit(8, KICK, 72, 50),
        hit(9, HAT, 18, 64),
        hit(11, SNARE, 54, 58),
        hit(12, SNARE, 58, 58),
        hit(14, SNARE, 52, 58),
        hit(15, HAT, 18, 64),
    ],
    &[
        hit(0, KICK, 72, 50),
        hit(2, HAT, 18, 64),
        hit(4, SNARE, 56, 58),
        hit(6, KICK, 64, 50),
        hit(8, TOM, 62, 50),
        hit(10, TOM, 66, 46),
        hit(12, TOM, 70, 42),
        hit(14, SNARE, 56, 58),
        hit(15, HAT, 18, 64),
    ],
];
pub(super) const VOID404: BossSpec = BossSpec {
    chords: VOID404_CHORDS,
    melody: VOID404_MELODY,
    kinds: VOID404_KINDS,
    bass: VOID404_BASS,
    arp: VOID404_ARP,
    high: VOID404_HIGH,
    drum_kinds: VOID404_DRUM_KINDS,
    drums: VOID404_DRUMS,
    drums_dense: VOID404_DRUMS_DENSE,
    bar_ticks: VOID404_BAR,
    loop_ticks: VOID404_LOOP,
    bass_velocity: 54,
    arp_velocity: 44,
    lead_velocity: 48,
    bass_wave: Waveform::Square,
    arp_wave: Waveform::Square,
    lead_wave: Waveform::Square,
    high_wave: Waveform::Sine,
};

// ── Endgame Boss Theme 12: B2 Core Prod Database (Legacy Monolith) ──────────
// C Phrygian Heavy Industrial at 120.00 BPM (`BAR = 2400 = 48 * 50`, `step = 150`).
const MONOLITH_BAR: u16 = 2400;
const MONOLITH_LOOP: u16 = MONOLITH_BAR * 16;
const _: () = assert!(MONOLITH_BAR.is_multiple_of(48));

const C_MONO: Chord = chord(36, [48, 51, 55, 60]);
const DF_MONO: Chord = chord(37, [49, 53, 56, 61]);
const FM_MONO: Chord = chord(41, [53, 56, 60, 65]);
const AF_MONO: Chord = chord(44, [56, 60, 63, 68]);
const BF_MONO: Chord = chord(46, [58, 61, 65, 70]);
const G_PHRYG_MONO: Chord = chord(43, [55, 58, 61, 67]);
const MONOLITH_CHORDS: [Chord; 16] = [
    C_MONO,
    C_MONO,
    DF_MONO,
    DF_MONO,
    FM_MONO,
    FM_MONO,
    DF_MONO,
    C_MONO,
    C_MONO,
    C_MONO,
    AF_MONO,
    AF_MONO,
    BF_MONO,
    G_PHRYG_MONO,
    DF_MONO,
    C_MONO,
];
#[cfg(test)]
pub(super) const MONOLITH_SCALE: [u8; 7] = [0, 1, 3, 5, 7, 8, 10];
const MONOLITH_KINDS: [u8; 16] = [0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1];
const MONOLITH_BASS: [&[u16]; 2] = [
    &[
        BASS,
        BASS,
        BASS,
        above(ROOT, 1),
        BASS,
        BASS,
        above(ROOT, 7),
        BASS,
    ],
    &[
        BASS,
        BASS,
        above(ROOT, 1),
        BASS,
        BASS,
        up(ROOT),
        above(ROOT, 7),
        above(ROOT, 1),
    ],
];
const MONOLITH_ARP: [&[u16]; 2] = [
    &[
        up(0),
        up(2),
        up(0),
        up(3),
        up(1),
        up(2),
        up(0),
        up(3),
        up(0),
        up(2),
        up(1),
        up(3),
        up(2),
        up(1),
        up(0),
        REST,
    ],
    &[
        up(3),
        up(2),
        up(1),
        up(0),
        up(2),
        up(3),
        up(1),
        up(0),
        up(3),
        up(1),
        up(2),
        up(0),
        up(1),
        up(2),
        up(3),
        REST,
    ],
];
const MONOLITH_HIGH: [&[u16]; 2] = [
    &[high(0), REST, REST, high(2), REST, REST, high(3), REST],
    &[high(3), REST, high(2), REST, REST, high(0), REST, REST],
];
const MONOLITH_MELODY: &[(u16, u16, u8)] = &[
    (0, 8, 72),
    (8, 8, 75),
    (16, 8, 79),
    (24, 8, 75),
    (32, 8, 73),
    (40, 8, 77),
    (48, 8, 80),
    (56, 8, 77),
    (64, 8, 77),
    (72, 8, 80),
    (80, 8, 84),
    (88, 8, 80),
    (96, 8, 85),
    (104, 8, 80),
    (112, 8, 79),
    (120, 7, 72),
    (128, 4, 72),
    (132, 4, 73),
    (136, 4, 75),
    (140, 4, 79),
    (144, 8, 84),
    (152, 8, 79),
    (160, 4, 80),
    (164, 4, 84),
    (168, 8, 87),
    (176, 8, 84),
    (184, 8, 80),
    (192, 4, 82),
    (196, 4, 85),
    (200, 8, 82),
    (208, 4, 79),
    (212, 4, 82),
    (216, 8, 79),
    (224, 4, 73),
    (228, 4, 77),
    (232, 8, 80),
    (240, 8, 75),
    (248, 7, 72),
];
const MONOLITH_DRUM_KINDS: [u8; 16] = [0, 1, 0, 1, 0, 1, 0, 2, 0, 1, 0, 1, 0, 1, 0, 2];
const MONOLITH_DRUMS: [&[Hit]; 3] = [
    &[
        hit(0, KICK, 74, 46),
        hit(4, SNARE, 54, 52),
        hit(8, KICK, 74, 46),
        hit(10, KICK, 66, 46),
        hit(12, SNARE, 58, 52),
        hit(14, HAT, 20, 58),
    ],
    &[
        hit(0, KICK, 74, 46),
        hit(2, HAT, 18, 58),
        hit(4, SNARE, 56, 52),
        hit(6, HAT, 18, 58),
        hit(8, KICK, 74, 46),
        hit(12, SNARE, 58, 52),
        hit(14, KICK, 68, 46),
    ],
    &[
        hit(0, KICK, 74, 46),
        hit(4, KICK, 68, 46),
        hit(8, TOM, 62, 44),
        hit(10, TOM, 66, 41),
        hit(12, TOM, 70, 38),
        hit(14, HAT, 22, 58),
    ],
];
const MONOLITH_DRUMS_DENSE: [&[Hit]; 3] = [
    &[
        hit(0, KICK, 74, 46),
        hit(1, HAT, 16, 58),
        hit(2, KICK, 64, 46),
        hit(4, SNARE, 56, 52),
        hit(5, HAT, 16, 58),
        hit(6, HAT, 20, 58),
        hit(8, KICK, 74, 46),
        hit(9, HAT, 16, 58),
        hit(10, KICK, 66, 46),
        hit(12, SNARE, 58, 52),
        hit(13, HAT, 16, 58),
        hit(14, SNARE, 52, 52),
        hit(15, HAT, 18, 58),
    ],
    &[
        hit(0, KICK, 74, 46),
        hit(1, HAT, 16, 58),
        hit(2, HAT, 20, 58),
        hit(4, SNARE, 56, 52),
        hit(6, KICK, 66, 46),
        hit(7, HAT, 16, 58),
        hit(8, KICK, 74, 46),
        hit(10, SNARE, 52, 52),
        hit(11, HAT, 16, 58),
        hit(12, SNARE, 58, 52),
        hit(14, KICK, 68, 46),
        hit(15, HAT, 18, 58),
    ],
    &[
        hit(0, KICK, 74, 46),
        hit(2, HAT, 18, 58),
        hit(4, KICK, 68, 46),
        hit(6, HAT, 18, 58),
        hit(8, TOM, 62, 44),
        hit(10, TOM, 66, 41),
        hit(12, TOM, 70, 38),
        hit(14, SNARE, 58, 52),
        hit(15, HAT, 18, 58),
    ],
];
pub(super) const MONOLITH: BossSpec = BossSpec {
    chords: MONOLITH_CHORDS,
    melody: MONOLITH_MELODY,
    kinds: MONOLITH_KINDS,
    bass: MONOLITH_BASS,
    arp: MONOLITH_ARP,
    high: MONOLITH_HIGH,
    drum_kinds: MONOLITH_DRUM_KINDS,
    drums: MONOLITH_DRUMS,
    drums_dense: MONOLITH_DRUMS_DENSE,
    bar_ticks: MONOLITH_BAR,
    loop_ticks: MONOLITH_LOOP,
    bass_velocity: 54,
    arp_velocity: 42,
    lead_velocity: 52,
    bass_wave: Waveform::Square,
    arp_wave: Waveform::Square,
    lead_wave: Waveform::Triangle,
    high_wave: Waveform::Triangle,
};

const fn boss_bass<const N: usize>(spec: &BossSpec, offset: u8) -> [NoteEvent; N] {
    chord_line(
        &shifted(&spec.chords, offset),
        &spec.kinds,
        &spec.bass,
        spec.bar_ticks,
        spec.bar_ticks / spec.bass[0].len() as u16,
        0,
        0,
        spec.bass_velocity,
        6,
        spec.bass_wave,
    )
}

const fn boss_arp<const N: usize>(spec: &BossSpec, offset: u8) -> [NoteEvent; N] {
    chord_line(
        &shifted(&spec.chords, offset),
        &spec.kinds,
        &spec.arp,
        spec.bar_ticks,
        spec.bar_ticks / spec.arp[0].len() as u16,
        0,
        0,
        spec.arp_velocity,
        4,
        spec.arp_wave,
    )
}

const fn boss_high<const N: usize>(spec: &BossSpec, offset: u8) -> [NoteEvent; N] {
    chord_line(
        &shifted(&spec.chords, offset + 12),
        &spec.kinds,
        &spec.high,
        spec.bar_ticks,
        spec.bar_ticks / spec.high[0].len() as u16,
        0,
        0,
        34,
        0,
        spec.high_wave,
    )
}

const fn boss_lead<const N: usize>(spec: &BossSpec, offset: u8) -> [NoteEvent; N] {
    melody_line(
        &shifted_melody::<N>(spec.melody, offset),
        spec.bar_ticks / 16,
        spec.bar_ticks,
        spec.lead_velocity,
        6,
        spec.lead_wave,
    )
}

const fn boss_drums<const N: usize>(spec: &BossSpec, dense: bool) -> [NoteEvent; N] {
    let patterns = if dense {
        &spec.drums_dense
    } else {
        &spec.drums
    };
    drum_line(
        &spec.drum_kinds,
        patterns,
        spec.bar_ticks,
        spec.bar_ticks / 16,
    )
}

/// The cue id of a Boss layer. `index` is the Boss variant (`0..=12`), `slot` the
/// layer: 0 bass, 1 drums, 2 lead, 3 dense drums, 4 arpeggio, 5 high, and
/// 6, 8, 9, 10 the bass, lead, arpeggio and high a whole tone up.
/// Variants `0..=8` live at `100..=238`; endgame `BossRole` variants `9..=12`
/// live at `256..=314` so they never collide with one-shot SFX ids `243..=255`.
pub(super) const fn boss_cue_id(index: u8, slot: u8) -> u16 {
    if index < 9 {
        100 + index as u16 * 16 + slot as u16
    } else {
        256 + (index as u16 - 9) * 16 + slot as u16
    }
}

/// Declares one Boss variant: the theme's layers in its key, and the same
/// layers a whole tone up for the third phase.
macro_rules! boss_layers {
    ($index:literal, $spec:ident, $offset:literal) => {
        pub(super) static BASS_LINE: [NoteEvent; chord_count(&$spec.kinds, &$spec.bass)] =
            boss_bass(&$spec, $offset);
        pub(super) static DRUM_LINE: [NoteEvent; drum_count(&$spec.drum_kinds, &$spec.drums)] =
            boss_drums(&$spec, false);
        pub(super) static LEAD_LINE: [NoteEvent; $spec.melody.len()] = boss_lead(&$spec, $offset);
        pub(super) static DENSE_LINE: [NoteEvent;
            drum_count(&$spec.drum_kinds, &$spec.drums_dense)] = boss_drums(&$spec, true);
        pub(super) static ARP_LINE: [NoteEvent; chord_count(&$spec.kinds, &$spec.arp)] =
            boss_arp(&$spec, $offset);
        pub(super) static HIGH_LINE: [NoteEvent; chord_count(&$spec.kinds, &$spec.high)] =
            boss_high(&$spec, $offset);
        pub(super) static BASS_UP_LINE: [NoteEvent; chord_count(&$spec.kinds, &$spec.bass)] =
            boss_bass(&$spec, $offset + 2);
        pub(super) static LEAD_UP_LINE: [NoteEvent; $spec.melody.len()] =
            boss_lead(&$spec, $offset + 2);
        pub(super) static ARP_UP_LINE: [NoteEvent; chord_count(&$spec.kinds, &$spec.arp)] =
            boss_arp(&$spec, $offset + 2);
        pub(super) static HIGH_UP_LINE: [NoteEvent; chord_count(&$spec.kinds, &$spec.high)] =
            boss_high(&$spec, $offset + 2);

        pub(crate) const CUES: &[AudioCue] = &[
            AudioCue::new(
                CueId::new(boss_cue_id($index, 0)),
                Score::new(TPS, $spec.loop_ticks, true, &BASS_LINE),
            ),
            AudioCue::new(
                CueId::new(boss_cue_id($index, 1)),
                Score::new(TPS, $spec.loop_ticks, true, &DRUM_LINE),
            ),
            AudioCue::new(
                CueId::new(boss_cue_id($index, 2)),
                Score::new(TPS, $spec.loop_ticks, true, &LEAD_LINE),
            ),
            AudioCue::new(
                CueId::new(boss_cue_id($index, 3)),
                Score::new(TPS, $spec.loop_ticks, true, &DENSE_LINE),
            ),
            AudioCue::new(
                CueId::new(boss_cue_id($index, 4)),
                Score::new(TPS, $spec.loop_ticks, true, &ARP_LINE),
            ),
            AudioCue::new(
                CueId::new(boss_cue_id($index, 5)),
                Score::new(TPS, $spec.loop_ticks, true, &HIGH_LINE),
            ),
            AudioCue::new(
                CueId::new(boss_cue_id($index, 6)),
                Score::new(TPS, $spec.loop_ticks, true, &BASS_UP_LINE),
            ),
            AudioCue::new(
                CueId::new(boss_cue_id($index, 8)),
                Score::new(TPS, $spec.loop_ticks, true, &LEAD_UP_LINE),
            ),
            AudioCue::new(
                CueId::new(boss_cue_id($index, 9)),
                Score::new(TPS, $spec.loop_ticks, true, &ARP_UP_LINE),
            ),
            AudioCue::new(
                CueId::new(boss_cue_id($index, 10)),
                Score::new(TPS, $spec.loop_ticks, true, &HIGH_UP_LINE),
            ),
        ];
    };
}

pub(super) mod m0 {
    use super::*;
    boss_layers!(0, MID, 0);
}
pub(super) mod m1 {
    use super::*;
    boss_layers!(1, MID, 2);
}
pub(super) mod m2 {
    use super::*;
    boss_layers!(2, MID, 3);
}
pub(super) mod m3 {
    use super::*;
    boss_layers!(3, MID, 5);
}
pub(super) mod a0 {
    use super::*;
    boss_layers!(4, MAIN, 0);
}
pub(super) mod a1 {
    use super::*;
    boss_layers!(5, MAIN, 2);
}
pub(super) mod a2 {
    use super::*;
    boss_layers!(6, MAIN, 4);
}
pub(super) mod a3 {
    use super::*;
    boss_layers!(7, MAIN, 7);
}
pub(super) mod a4 {
    use super::*;
    boss_layers!(8, MAIN, 9);
}
pub(super) mod e0 {
    use super::*;
    boss_layers!(9, AUDIT, 0);
}
pub(super) mod e1 {
    use super::*;
    boss_layers!(10, NASDAQ, 0);
}
pub(super) mod e2 {
    use super::*;
    boss_layers!(11, VOID404, 0);
}
pub(super) mod e3 {
    use super::*;
    boss_layers!(12, MONOLITH, 0);
}

/// Which theme variant a Boss plays by encounter `BossRole` and hull `EnemyId`.
/// The 4 hidden/endgame roles (`DebtCollector`, `NasdaqBehemoth`, `Undefined404`,
/// `LegacyMonolith`) always route to their dedicated themes `9..=12` regardless
/// of underlying hull or mid-fight shape shifts.
pub(super) fn boss_variant_for(role: crate::sim::BossRole, kind: EnemyId) -> u8 {
    use crate::sim::BossRole;
    match role {
        BossRole::DebtCollector => 9,
        BossRole::NasdaqBehemoth => 10,
        BossRole::Undefined404 => 11,
        BossRole::LegacyMonolith => 12,
        BossRole::Standard | BossRole::MergeIncoming | BossRole::Phantom => boss_variant(kind),
    }
}

/// Which theme variant a Boss plays. The four classic bosses share the
/// mid-boss theme in four keys; the five roster bosses play the main theme
/// in five.
pub(super) fn boss_variant(kind: EnemyId) -> u8 {
    match kind {
        EnemyId::Butcher => 0,
        EnemyId::Brood => 1,
        EnemyId::Golem => 2,
        EnemyId::Tyrant => 3,
        EnemyId::TheDeadline => 4,
        EnemyId::ScopeCreep => 5,
        EnemyId::TheBurnout => 6,
        EnemyId::MergeHell => 7,
        EnemyId::ProdOutage => 8,
        EnemyId::KunIdol => 5,
        EnemyId::MilkFrogKing => 6,
        EnemyId::PieChartOverlord => 7,
        _ => 0,
    }
}

pub(super) const fn boss_theme(variant: u8) -> BossTheme {
    match variant {
        0..=3 => BossTheme::Mid,
        4..=8 => BossTheme::Main,
        9 => BossTheme::Audit,
        10 => BossTheme::Nasdaq,
        11 => BossTheme::Void404,
        _ => BossTheme::Monolith,
    }
}

/// A sequenced layer: its tones and the length they repeat over.
#[derive(Clone, Copy)]
pub(super) struct ToneLayer {
    pub tones: &'static [ToneEvent],
    #[cfg_attr(not(test), allow(dead_code))]
    pub loop_ms: u32,
}

pub(super) const BATTLE_LOOP_MS: u32 = BATTLE_LOOP as u32 * 1_000 / TPS as u32;
/// The battle's sequenced layers: arpeggio, lead, high.
pub(super) static BATTLE_TONE_LAYERS: [ToneLayer; 3] = [
    ToneLayer {
        tones: &BATTLE_ARP_TONES,
        loop_ms: BATTLE_LOOP_MS,
    },
    ToneLayer {
        tones: &BATTLE_LEAD_TONES,
        loop_ms: BATTLE_LOOP_MS,
    },
    ToneLayer {
        tones: &BATTLE_HIGH_TONES,
        loop_ms: BATTLE_LOOP_MS,
    },
];
/// What each sequenced layer plays at when the battle is at full intensity.
pub(super) const TONE_GAINS: [u16; 3] = [90, 110, 100];

/// A resting heartbeat: two low thumps 180 ms apart, every 800 ms.
static HEARTBEAT_TONES: [ToneEvent; 4] = [
    ToneEvent {
        start_ms: 0,
        length_ms: 110,
        pitch: 48,
        velocity: 70,
        waveform: Waveform::Sine,
    },
    ToneEvent {
        start_ms: 0,
        length_ms: 45,
        pitch: 60,
        velocity: 34,
        waveform: Waveform::Sine,
    },
    ToneEvent {
        start_ms: 180,
        length_ms: 130,
        pitch: 43,
        velocity: 62,
        waveform: Waveform::Sine,
    },
    ToneEvent {
        start_ms: 180,
        length_ms: 45,
        pitch: 55,
        velocity: 30,
        waveform: Waveform::Sine,
    },
];
pub(super) const HEARTBEAT: ToneLayer = ToneLayer {
    tones: &HEARTBEAT_TONES,
    loop_ms: 800,
};

/// One looping layer of a set and the gain it plays at.
#[derive(Clone, Copy, Debug)]
pub(super) struct Layer {
    pub cue: CueId,
    pub gain: u8,
}

impl Layer {
    pub(super) const NONE: Self = Self {
        cue: CueId::new(0),
        gain: 0,
    };
}

const fn layer(cue: CueId, gain: u8) -> Layer {
    Layer { cue, gain }
}

pub(super) static MENU_LAYERS: [Layer; 5] = [
    layer(MUSIC, 70),
    layer(MENU_PAD, 60),
    layer(MENU_BASS, 72),
    layer(MENU_LEAD, 70),
    layer(MENU_SHAKER, 56),
];
pub(super) static BATTLE_LAYERS: [Layer; 2] = [layer(BATTLE_BASS, 76), layer(BATTLE_DRUMS, 84)];
/// Drumless breathing layer for calm/cleared Tower rooms (shares `BATTLE_TIMING`).
pub(super) static TOWER_CALM_LAYERS: [Layer; 1] = [layer(BATTLE_BASS, 76)];
pub(super) static SHOP_LAYERS: [Layer; 4] = [
    layer(SHOP_BASS, 76),
    layer(SHOP_ARP, 60),
    layer(SHOP_LEAD, 64),
    layer(SHOP_DRUMS, 64),
];
/// What a Boss layer plays at, by slot: bass, drums, lead, arpeggio, high.
/// The square bass and the stabs carry the theme, so they sit close to the
/// lead and the drums instead of under them.
pub(super) const BOSS_GAINS: [u8; 5] = [84, 86, 64, 62, 60];
/// The most looping layers any one set holds.
pub(super) const MAX_LAYERS: usize = 5;

/// The looping layers a set plays, written into `out`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum SetKind {
    None,
    Menu,
    Battle,
    Shop,
    Boss,
}

/// A set of looping layers: which scene, and for a Boss which variant and
/// phase.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Set {
    pub kind: SetKind,
    pub variant: u8,
    pub phase: u8,
}

impl Set {
    pub(super) const NONE: Self = Self {
        kind: SetKind::None,
        variant: 0,
        phase: 0,
    };
    pub(super) const MENU: Self = Self {
        kind: SetKind::Menu,
        variant: 0,
        phase: 0,
    };
    pub(super) const BATTLE: Self = Self {
        kind: SetKind::Battle,
        variant: 0,
        phase: 0,
    };
    pub(super) const TOWER_CALM: Self = Self {
        kind: SetKind::Battle,
        variant: 1,
        phase: 0,
    };
    pub(super) const SHOP: Self = Self {
        kind: SetKind::Shop,
        variant: 0,
        phase: 0,
    };
    pub(super) const fn boss(variant: u8, phase: u8) -> Self {
        Self {
            kind: SetKind::Boss,
            variant,
            phase,
        }
    }
}

/// The layers of `set`, written into `out`; returns how many there are.
pub(super) fn set_layers(set: Set, out: &mut [Layer; MAX_LAYERS]) -> usize {
    match set.kind {
        SetKind::None => 0,
        SetKind::Menu => {
            out.copy_from_slice(&MENU_LAYERS);
            MENU_LAYERS.len()
        }
        SetKind::Battle => {
            if set.variant == 1 {
                out[0] = TOWER_CALM_LAYERS[0];
                1
            } else {
                out[..2].copy_from_slice(&BATTLE_LAYERS);
                2
            }
        }
        SetKind::Shop => {
            out[..4].copy_from_slice(&SHOP_LAYERS);
            4
        }
        SetKind::Boss => {
            // (cue slot, gain slot) per layer, by phase: the second phase
            // adds the arpeggio and the dense drums, the third moves the
            // bass, lead and arpeggio a whole tone up and adds the high layer.
            let plan: [(u8, u8); MAX_LAYERS] = match set.phase {
                1 => [(0, 0), (1, 1), (2, 2), (0, 0), (0, 0)],
                2 => [(0, 0), (3, 1), (2, 2), (4, 3), (0, 0)],
                _ => [(6, 0), (3, 1), (8, 2), (9, 3), (10, 4)],
            };
            let count = match set.phase {
                1 => 3,
                2 => 4,
                _ => 5,
            };
            for (slot, (cue, gain)) in plan[..count].iter().enumerate() {
                out[slot] = layer(
                    CueId::new(boss_cue_id(set.variant, *cue)),
                    BOSS_GAINS[*gain as usize],
                );
            }
            count
        }
    }
}

/// How long a set's loop and one of its bars last.
#[derive(Clone, Copy, Debug)]
pub(super) struct Timing {
    pub loop_ms: u32,
    pub bar_ms: u32,
}

const fn timing(loop_ticks: u16, bar_ticks: u16) -> Timing {
    Timing {
        loop_ms: loop_ticks as u32 * 1_000 / TPS as u32,
        bar_ms: bar_ticks as u32 * 1_000 / TPS as u32,
    }
}

pub(super) const MENU_TIMING: Timing = timing(MENU_LOOP, MENU_BAR);
pub(super) const BATTLE_TIMING: Timing = timing(BATTLE_LOOP, BATTLE_BAR);
pub(super) const SHOP_TIMING: Timing = timing(SHOP_LOOP, SHOP_BAR);
pub(super) const MID_TIMING: Timing = timing(MID_LOOP, MID_BAR);
pub(super) const MAIN_TIMING: Timing = timing(MAIN_LOOP, MAIN_BAR);
pub(super) const AUDIT_TIMING: Timing = timing(AUDIT_LOOP, AUDIT_BAR);
pub(super) const NASDAQ_TIMING: Timing = timing(NASDAQ_LOOP, NASDAQ_BAR);
pub(super) const VOID404_TIMING: Timing = timing(VOID404_LOOP, VOID404_BAR);
pub(super) const MONOLITH_TIMING: Timing = timing(MONOLITH_LOOP, MONOLITH_BAR);

pub(super) const fn set_timing(set: Set) -> Timing {
    match set.kind {
        SetKind::None => Timing {
            loop_ms: 0,
            bar_ms: 0,
        },
        SetKind::Menu => MENU_TIMING,
        SetKind::Battle => BATTLE_TIMING,
        SetKind::Shop => SHOP_TIMING,
        SetKind::Boss => match boss_theme(set.variant) {
            BossTheme::Mid => MID_TIMING,
            BossTheme::Main => MAIN_TIMING,
            BossTheme::Audit => AUDIT_TIMING,
            BossTheme::Nasdaq => NASDAQ_TIMING,
            BossTheme::Void404 => VOID404_TIMING,
            BossTheme::Monolith => MONOLITH_TIMING,
        },
    }
}

/// The timing of a looping cue, for the loop checks.
#[cfg(test)]
pub(super) fn timing_of(cue: CueId) -> Option<Timing> {
    match cue.get() {
        18 | 20..=23 => Some(MENU_TIMING),
        30 | 33 => Some(BATTLE_TIMING),
        50..=53 => Some(SHOP_TIMING),
        100..=238 => Some(set_timing(Set::boss(((cue.get() - 100) / 16) as u8, 1))),
        256..=314 => Some(set_timing(Set::boss((9 + (cue.get() - 256) / 16) as u8, 1))),
        _ => None,
    }
}

/// The menu, battle and shop loops, in id order.
pub(super) const BASE_CUES: &[AudioCue] = &[
    AudioCue::new(MUSIC, Score::new(TPS, MENU_LOOP, true, &MENU_ARP_NOTES)),
    AudioCue::new(MENU_PAD, Score::new(TPS, MENU_LOOP, true, &MENU_PAD_NOTES)),
    AudioCue::new(
        MENU_BASS,
        Score::new(TPS, MENU_LOOP, true, &MENU_BASS_NOTES),
    ),
    AudioCue::new(
        MENU_LEAD,
        Score::new(TPS, MENU_LOOP, true, &MENU_LEAD_NOTES),
    ),
    AudioCue::new(
        MENU_SHAKER,
        Score::new(TPS, MENU_LOOP, true, &MENU_SHAKER_NOTES),
    ),
    AudioCue::new(
        BATTLE_BASS,
        Score::new(TPS, BATTLE_LOOP, true, &BATTLE_BASS_NOTES),
    ),
    AudioCue::new(
        BATTLE_DRUMS,
        Score::new(TPS, BATTLE_LOOP, true, &BATTLE_DRUM_NOTES),
    ),
    AudioCue::new(
        SHOP_BASS,
        Score::new(TPS, SHOP_LOOP, true, &SHOP_BASS_NOTES),
    ),
    AudioCue::new(SHOP_ARP, Score::new(TPS, SHOP_LOOP, true, &SHOP_ARP_NOTES)),
    AudioCue::new(
        SHOP_LEAD,
        Score::new(TPS, SHOP_LOOP, true, &SHOP_LEAD_NOTES),
    ),
    AudioCue::new(
        SHOP_DRUMS,
        Score::new(TPS, SHOP_LOOP, true, &SHOP_DRUM_NOTES),
    ),
];
