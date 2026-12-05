//! Background music: one looping cue per part, layered by the director.
//!
//! Every scene is four or five voices that start together and share one loop
//! length, so the parts stay in step for as long as they play. The mixer has
//! eight voices, which leaves three or four for effects while the music holds
//! its layers. All of it is written here: the chord tables, the melodies and
//! the drum patterns are original and generated at compile time.

use mirui::audio::{AudioCue, NoteEvent, Score, Waveform};

use super::score::{
    BASS, Chord, HAT, Hit, KICK, REST, ROOT, SNARE, TOM, TPS, at, chord, chord_count, chord_line,
    drum_count, drum_line, hit, melody_line, tone,
};
use super::{
    BATTLE_ARP, BATTLE_BASS, BATTLE_DRUMS, BATTLE_LEAD, BOSS_ARP, BOSS_BASS, BOSS_DRUMS, BOSS_LEAD,
    MENU_BASS, MENU_LEAD, MENU_PAD, MENU_SHAKER, MUSIC, SHOP_ARP, SHOP_BASS, SHOP_DRUMS, SHOP_LEAD,
};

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
    MENU_LOOP,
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
    (172, 4, 84),
    (176, 4, 86),
    (180, 4, 90),
    (184, 8, 93),
    (192, 2, 83),
    (194, 2, 86),
    (196, 4, 88),
    (200, 4, 86),
    (204, 4, 83),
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
static BATTLE_ARP_NOTES: [NoteEvent; BATTLE_ARP_COUNT] = chord_line(
    &BATTLE_CHORDS,
    &BATTLE_KINDS,
    &BATTLE_ARP_PATTERNS,
    BATTLE_BAR,
    BATTLE_SIXTEENTH,
    0,
    0,
    28,
    4,
    Waveform::Square,
);
static BATTLE_LEAD_NOTES: [NoteEvent; BATTLE_MELODY.len()] = melody_line(
    BATTLE_MELODY,
    BATTLE_SIXTEENTH,
    BATTLE_LOOP,
    50,
    6,
    Waveform::Triangle,
);
static BATTLE_DRUM_NOTES: [NoteEvent; BATTLE_DRUM_COUNT] = drum_line(
    &BATTLE_DRUM_KINDS,
    &BATTLE_DRUM_PATTERNS,
    BATTLE_BAR,
    BATTLE_SIXTEENTH,
);

// Boss: C Phrygian at 125 BPM, sixteen bars, two bars per chord.
// Cm | Cm | Db | Db | Cm | Cm | Ab | Ab | Cm | Cm | Db | Db | Bb | Bb | G7b9 | G7b9
const BOSS_BPM: u16 = 125;
const BOSS_BEAT: u16 = beat(BOSS_BPM);
const BOSS_BAR: u16 = BOSS_BEAT * 4;
const BOSS_LOOP: u16 = BOSS_BAR * 16;
const BOSS_SIXTEENTH: u16 = BOSS_BEAT / 4;

const C_MINOR: Chord = chord(36, [48, 51, 55, 60]);
const D_FLAT_MAJOR: Chord = chord(37, [49, 53, 56, 61]);
const A_FLAT_MAJOR: Chord = chord(44, [56, 60, 63, 68]);
const B_FLAT_MAJOR: Chord = chord(46, [58, 62, 65, 70]);
const G_SEVEN_FLAT_NINE: Chord = chord(43, [55, 59, 62, 65]);
pub(super) const BOSS_CHORDS: [Chord; 16] = [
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
pub(super) const BOSS_SCALE: [u8; 9] = [0, 1, 2, 3, 5, 7, 8, 10, 11];
const BOSS_KINDS: [u8; 16] = [0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1];
const BOSS_BASS_PATTERNS: [&[u16]; 2] = [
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
const BOSS_ARP_PATTERNS: [&[u16]; 2] = [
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
/// Half notes that lean on the flat second, then the same harmony in running
/// eighths and a climb through the dominant.
const BOSS_MELODY: &[(u16, u16, u8)] = &[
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
const BOSS_DRUM_KINDS: [u8; 16] = [0, 1, 0, 1, 0, 1, 0, 2, 0, 1, 0, 1, 0, 1, 0, 2];
const BOSS_DRUM_PATTERNS: [&[Hit]; 3] = [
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

const BOSS_BASS_COUNT: usize = chord_count(&BOSS_KINDS, &BOSS_BASS_PATTERNS);
const BOSS_ARP_COUNT: usize = chord_count(&BOSS_KINDS, &BOSS_ARP_PATTERNS);
const BOSS_DRUM_COUNT: usize = drum_count(&BOSS_DRUM_KINDS, &BOSS_DRUM_PATTERNS);

static BOSS_BASS_NOTES: [NoteEvent; BOSS_BASS_COUNT] = chord_line(
    &BOSS_CHORDS,
    &BOSS_KINDS,
    &BOSS_BASS_PATTERNS,
    BOSS_BAR,
    BOSS_SIXTEENTH,
    0,
    0,
    34,
    6,
    Waveform::Square,
);
static BOSS_ARP_NOTES: [NoteEvent; BOSS_ARP_COUNT] = chord_line(
    &BOSS_CHORDS,
    &BOSS_KINDS,
    &BOSS_ARP_PATTERNS,
    BOSS_BAR,
    BOSS_SIXTEENTH,
    0,
    0,
    30,
    4,
    Waveform::Square,
);
static BOSS_LEAD_NOTES: [NoteEvent; BOSS_MELODY.len()] = melody_line(
    BOSS_MELODY,
    BOSS_SIXTEENTH,
    BOSS_LOOP,
    50,
    6,
    Waveform::Triangle,
);
static BOSS_DRUM_NOTES: [NoteEvent; BOSS_DRUM_COUNT] = drum_line(
    &BOSS_DRUM_KINDS,
    &BOSS_DRUM_PATTERNS,
    BOSS_BAR,
    BOSS_SIXTEENTH,
);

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
    SHOP_LOOP,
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
    SHOP_LOOP,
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

/// Every looping part, in id order.
pub(super) const MUSIC_CUES: &[AudioCue] = &[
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
        BATTLE_ARP,
        Score::new(TPS, BATTLE_LOOP, true, &BATTLE_ARP_NOTES),
    ),
    AudioCue::new(
        BATTLE_LEAD,
        Score::new(TPS, BATTLE_LOOP, true, &BATTLE_LEAD_NOTES),
    ),
    AudioCue::new(
        BATTLE_DRUMS,
        Score::new(TPS, BATTLE_LOOP, true, &BATTLE_DRUM_NOTES),
    ),
    AudioCue::new(
        BOSS_BASS,
        Score::new(TPS, BOSS_LOOP, true, &BOSS_BASS_NOTES),
    ),
    AudioCue::new(BOSS_ARP, Score::new(TPS, BOSS_LOOP, true, &BOSS_ARP_NOTES)),
    AudioCue::new(
        BOSS_LEAD,
        Score::new(TPS, BOSS_LOOP, true, &BOSS_LEAD_NOTES),
    ),
    AudioCue::new(
        BOSS_DRUMS,
        Score::new(TPS, BOSS_LOOP, true, &BOSS_DRUM_NOTES),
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

/// Ticks in each scene's loop and in one of its beats, for the loop checks.
#[cfg(test)]
pub(super) const LOOPS: [(u16, u16); 4] = [
    (MENU_LOOP, MENU_BEAT),
    (BATTLE_LOOP, BATTLE_BEAT),
    (BOSS_LOOP, BOSS_BEAT),
    (SHOP_LOOP, SHOP_BEAT),
];

/// The loop and beat of a looping cue.
#[cfg(test)]
pub(super) fn loop_of(cue: u16) -> Option<(u16, u16)> {
    match cue {
        18..=23 => Some(LOOPS[0]),
        30..=33 => Some(LOOPS[1]),
        40..=43 => Some(LOOPS[2]),
        50..=53 => Some(LOOPS[3]),
        _ => None,
    }
}
