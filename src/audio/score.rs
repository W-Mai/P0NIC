//! Const score building blocks shared by the effect and music tables.
//!
//! The mixer plays one note per voice at a time, so every helper here emits a
//! monophonic line: notes in start order, none overlapping, each one ending
//! inside the score. A note is otherwise just a pitch, a velocity and one of
//! four waveforms, so expression comes from how the notes are laid out.

use mirui::audio::{NoteEvent, Waveform};

/// Effect scores count one tick per millisecond.
pub(super) const MS: u16 = 1_000;
/// Music scores count 1200 ticks per second, so a sixteenth at 150 BPM is 120
/// ticks and every loop length below is a whole number of samples at 22.05,
/// 44.1 and 48 kHz.
pub(super) const TPS: u16 = 1_200;
/// Ticks every bar keeps free after its line before the first note, and
/// before the next line after the last one. A set of layers can then be
/// stopped and another started on a bar line without a click, however the
/// frame timing falls, and no tail rings into the next bar. The first bar of
/// a loop starts at once, so a loop sounds from its first sample.
pub(super) const BAR_REST_START: u16 = 40;
pub(super) const BAR_REST_END: u16 = 40;

/// Shorthand for one note.
pub(super) const fn note(
    start: u16,
    duration: u16,
    pitch: u8,
    velocity: u8,
    waveform: Waveform,
) -> NoteEvent {
    NoteEvent::new(start, duration, pitch, velocity, waveform)
}

/// One chord: the bass root and four voicing tones from low to high.
#[derive(Clone, Copy, Debug)]
pub(super) struct Chord {
    pub bass: u8,
    pub tones: [u8; 4],
}

pub(super) const fn chord(bass: u8, tones: [u8; 4]) -> Chord {
    Chord { bass, tones }
}

/// The bass root as a raw tone number, for `at`, `up` and `above`.
pub(super) const ROOT: u16 = 4;
/// Step index for the bass root. Every step index carries an octave and a
/// semitone offset, so the plain tone of a chord is `tone(0..=3)`.
pub(super) const BASS: u16 = tone(ROOT);
/// Step index for silence.
pub(super) const REST: u16 = u16::MAX;

/// A chord index with an octave and a semitone offset. The tone sits in the
/// low nibble, the octave in the next two bits and the semitones above that.
pub(super) const fn at(index: u16, octave: i16, semitones: i16) -> u16 {
    index + 16 * (octave + 2) as u16 + 64 * (semitones + 2) as u16
}

/// A voicing tone of the chord as written, with no octave shift.
pub(super) const fn tone(index: u16) -> u16 {
    at(index, 0, 0)
}

const fn pitch(chord: Chord, index: u16) -> u8 {
    let slot = index % 16;
    let octave = (index / 16) % 4;
    let semitones = index / 64;
    let base = if slot == BASS % 16 {
        chord.bass
    } else {
        assert!(slot < 4, "chord index out of range");
        chord.tones[slot as usize]
    };
    (base as i16 + (octave as i16 - 2) * 12 + semitones as i16 - 2) as u8
}

/// A chord table moved up by `offset` semitones.
pub(super) const fn shifted(chords: &[Chord; 16], offset: u8) -> [Chord; 16] {
    let mut out = *chords;
    let mut bar = 0;
    while bar < 16 {
        out[bar].bass += offset;
        let mut slot = 0;
        while slot < 4 {
            out[bar].tones[slot] += offset;
            slot += 1;
        }
        bar += 1;
    }
    out
}

/// A melody moved up by `offset` semitones.
pub(super) const fn shifted_melody<const N: usize>(
    events: &[(u16, u16, u8)],
    offset: u8,
) -> [(u16, u16, u8); N] {
    let mut out = [(0, 0, 0); N];
    let mut i = 0;
    while i < N {
        let (start, length, pitch) = events[i];
        out[i] = (start, length, pitch + offset);
        i += 1;
    }
    out
}

/// Notes a step grid sounds over the whole loop.
pub(super) const fn chord_count(kinds: &[u8], patterns: &[&[u16]]) -> usize {
    let mut count = 0;
    let mut bar = 0;
    while bar < kinds.len() {
        let pattern = patterns[kinds[bar] as usize];
        let mut step = 0;
        while step < pattern.len() {
            if pattern[step] != REST {
                count += 1;
            }
            step += 1;
        }
        bar += 1;
    }
    count
}

/// Renders a per-bar step grid over `chords` into `N` notes.
///
/// `patterns` holds one pattern per bar kind and `kinds` picks the kind for
/// each bar. A pattern lists one chord index per step, `REST` for silence. A
/// note runs until the next sounding step or `gate` ticks, whichever is
/// shorter, so `gate == 0` is legato. Odd steps start `swing` ticks late for a
/// swung line. The first step of a bar is accented and the others lose up to
/// two velocity levels in a fixed pattern, which keeps repeated bars from
/// sounding machine-stamped.
#[allow(clippy::too_many_arguments)]
pub(super) const fn chord_line<const N: usize>(
    chords: &[Chord],
    kinds: &[u8],
    patterns: &[&[u16]],
    bar_ticks: u16,
    step_ticks: u16,
    swing: u16,
    gate: u16,
    velocity: u8,
    accent: u8,
    waveform: Waveform,
) -> [NoteEvent; N] {
    let bars = kinds.len();
    let mut out = [note(0, 1, 60, 1, Waveform::Sine); N];
    let mut count = 0;
    let mut bar = 0;
    while bar < bars {
        let pattern = patterns[kinds[bar] as usize];
        let bar_start = bar as u16 * bar_ticks + if bar == 0 { 0 } else { BAR_REST_START };
        let bar_end = (bar as u16 + 1) * bar_ticks - BAR_REST_END;
        let mut step = 0;
        while step < pattern.len() {
            let index = pattern[step];
            if index != REST {
                let start =
                    bar_start + step as u16 * step_ticks + if step % 2 == 1 { swing } else { 0 };
                let mut next = step + 1;
                while next < pattern.len() && pattern[next] == REST {
                    next += 1;
                }
                let limit = if next < pattern.len() {
                    bar_start + next as u16 * step_ticks + if next % 2 == 1 { swing } else { 0 }
                } else {
                    bar_end
                };
                let mut duration = limit - start;
                if gate > 0 && gate < duration {
                    duration = gate;
                }
                let velocity = if step == 0 {
                    velocity + accent
                } else {
                    velocity - ((bar * 5 + step * 3) % 3) as u8
                };
                out[count] = note(
                    start,
                    duration,
                    pitch(chords[bar], index),
                    velocity,
                    waveform,
                );
                count += 1;
            }
            step += 1;
        }
        bar += 1;
    }
    assert!(count == N, "chord_line: note count mismatch");
    out
}

/// Renders a melody written as `(start step, length in steps, pitch)` events
/// in sixteenth steps from the loop start. Events are in start order and never
/// overlap. A note that starts on a bar line is accented.
pub(super) const fn melody_line<const N: usize>(
    events: &[(u16, u16, u8)],
    step_ticks: u16,
    bar_ticks: u16,
    velocity: u8,
    accent: u8,
    waveform: Waveform,
) -> [NoteEvent; N] {
    assert!(events.len() == N, "melody_line: note count mismatch");
    let steps_per_bar = bar_ticks / step_ticks;
    let mut out = [note(0, 1, 60, 1, Waveform::Sine); N];
    let mut i = 0;
    while i < events.len() {
        let (start_step, length, pitch) = events[i];
        let start = start_step * step_ticks
            + if start_step < steps_per_bar {
                0
            } else {
                BAR_REST_START
            };
        let mut end = start_step * step_ticks + length * step_ticks;
        let bar_end = (start_step / steps_per_bar + 1) * bar_ticks - BAR_REST_END;
        if end > bar_end {
            end = bar_end;
        }
        if i + 1 < events.len() {
            let next_step = events[i + 1].0;
            let next = next_step * step_ticks
                + if next_step < steps_per_bar {
                    0
                } else {
                    BAR_REST_START
                };
            assert!(next >= end, "melody_line: overlapping events");
        }
        let velocity = if start_step % 16 == 0 {
            velocity + accent
        } else {
            velocity - (i % 3) as u8
        };
        out[i] = note(start, end - start, pitch, velocity, waveform);
        i += 1;
    }
    out
}

/// One percussion hit on a sixteenth step of a bar.
#[derive(Clone, Copy)]
pub(super) struct Hit {
    pub step: u16,
    pub kind: u8,
    pub velocity: u8,
    pub pitch: u8,
}

pub(super) const fn hit(step: u16, kind: u8, velocity: u8, pitch: u8) -> Hit {
    Hit {
        step,
        kind,
        velocity,
        pitch,
    }
}

/// A sine dropping a fifth and an octave: the kick's pitch envelope.
pub(super) const KICK: u8 = 0;
/// A noise burst followed by a short triangle body.
pub(super) const SNARE: u8 = 1;
/// One short noise tick.
pub(super) const HAT: u8 = 2;
/// Two sines a fourth apart, for fills.
pub(super) const TOM: u8 = 3;

const fn hit_notes(kind: u8) -> usize {
    match kind {
        KICK => 3,
        HAT => 1,
        _ => 2,
    }
}

/// Notes the percussion patterns sound over the whole loop.
pub(super) const fn drum_count(kinds: &[u8], patterns: &[&[Hit]]) -> usize {
    let mut count = 0;
    let mut bar = 0;
    while bar < kinds.len() {
        let pattern = patterns[kinds[bar] as usize];
        let mut i = 0;
        while i < pattern.len() {
            count += hit_notes(pattern[i].kind);
            i += 1;
        }
        bar += 1;
    }
    count
}

/// Renders the percussion patterns into `N` notes. Every hit is cut to the
/// start of the next one, so the drum line stays monophonic.
pub(super) const fn drum_line<const N: usize>(
    kinds: &[u8],
    patterns: &[&[Hit]],
    bar_ticks: u16,
    step_ticks: u16,
) -> [NoteEvent; N] {
    let bars = kinds.len();
    let mut out = [note(0, 1, 60, 1, Waveform::Sine); N];
    let mut count = 0;
    let mut bar = 0;
    while bar < bars {
        let pattern = patterns[kinds[bar] as usize];
        let bar_start = bar as u16 * bar_ticks + if bar == 0 { 0 } else { BAR_REST_START };
        let bar_end = (bar as u16 + 1) * bar_ticks - BAR_REST_END;
        let mut i = 0;
        while i < pattern.len() {
            let current = pattern[i];
            let start = bar_start + current.step * step_ticks;
            let limit = if i + 1 < pattern.len() {
                bar_start + pattern[i + 1].step * step_ticks
            } else {
                bar_end
            };
            let room = limit - start;
            let velocity = current.velocity - ((bar + current.step as usize) % 3) as u8;
            let half = step_ticks / 2;
            let part = step_ticks / 5;
            // (offset, length, pitch, waveform) for the three voices a hit may use.
            let voices: [(u16, u16, u8, Waveform); 3] = match current.kind {
                KICK => [
                    (0, part, current.pitch, Waveform::Sine),
                    (part, part, current.pitch - 7, Waveform::Sine),
                    (
                        2 * part,
                        step_ticks - 2 * part,
                        current.pitch - 14,
                        Waveform::Sine,
                    ),
                ],
                SNARE => [
                    (0, half, 60, Waveform::Noise),
                    (half, step_ticks - half, current.pitch, Waveform::Triangle),
                    (0, 0, 60, Waveform::Sine),
                ],
                TOM => [
                    (0, half, current.pitch, Waveform::Sine),
                    (half, step_ticks - half, current.pitch - 5, Waveform::Sine),
                    (0, 0, 60, Waveform::Sine),
                ],
                _ => [
                    (0, step_ticks / 4, 60, Waveform::Noise),
                    (0, 0, 60, Waveform::Sine),
                    (0, 0, 60, Waveform::Sine),
                ],
            };
            let mut voice = 0;
            while voice < hit_notes(current.kind) {
                let (offset, length, pitch, waveform) = voices[voice];
                let length = if offset + length > room {
                    room - offset
                } else {
                    length
                };
                out[count] = note(start + offset, length, pitch, velocity, waveform);
                count += 1;
                voice += 1;
            }
            i += 1;
        }
        bar += 1;
    }
    assert!(count == N, "drum_line: note count mismatch");
    out
}

/// One note of a dynamic layer, played as a tone whose gain the director sets
/// when it schedules it.
#[derive(Clone, Copy)]
pub(super) struct ToneEvent {
    pub start_ms: u32,
    pub length_ms: u16,
    pub pitch: u8,
    pub velocity: u8,
    pub waveform: Waveform,
}

/// Tones a note line becomes when no tone may last longer than `max_ms`.
pub(super) const fn tone_count(notes: &[NoteEvent], max_ms: u16) -> usize {
    let mut count = 0;
    let mut i = 0;
    while i < notes.len() {
        let total = notes[i].duration_ticks as u32 * 1_000 / TPS as u32;
        count += total.div_ceil(max_ms as u32) as usize;
        i += 1;
    }
    count
}

/// Splits a note line into tones of at most `max_ms`. A long note is struck
/// again every `max_ms`, each strike a little softer than the last, so the
/// line keeps its shape while every tone stays short enough to be dropped
/// without a click when the mixer needs a voice.
pub(super) const fn tone_line<const N: usize>(notes: &[NoteEvent], max_ms: u16) -> [ToneEvent; N] {
    let quiet = ToneEvent {
        start_ms: 0,
        length_ms: 1,
        pitch: 60,
        velocity: 1,
        waveform: Waveform::Sine,
    };
    let mut out = [quiet; N];
    let mut count = 0;
    let mut i = 0;
    while i < notes.len() {
        let note = notes[i];
        let start = note.start_ticks as u32 * 1_000 / TPS as u32;
        let total = note.duration_ticks as u32 * 1_000 / TPS as u32;
        let pieces = total.div_ceil(max_ms as u32);
        let mut piece = 0;
        while piece < pieces {
            let offset = piece * max_ms as u32;
            let length = if total - offset < max_ms as u32 {
                total - offset
            } else {
                max_ms as u32
            };
            out[count] = ToneEvent {
                start_ms: start + offset,
                length_ms: length as u16,
                pitch: note.pitch,
                velocity: (note.velocity as u16 * (pieces + 3 - piece) as u16 / (pieces + 3) as u16)
                    as u8,
                waveform: note.waveform,
            };
            count += 1;
            piece += 1;
        }
        i += 1;
    }
    assert!(count == N, "tone_line: tone count mismatch");
    out
}
