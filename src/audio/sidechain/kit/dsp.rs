//! One-shot synthesis, shared by the SDL sample bank and Web Audio. Run
//! oscillators at 4x the stored rate, then filter before decimating. The
//! steps belong to the instruments, never to the master or the music.
use super::{Clip, RATE};
use std::f32::consts::{FRAC_1_SQRT_2, TAU};

const CLOCK: usize = RATE as usize * 4;
const MS: usize = CLOCK / 1000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Chip {
    Handheld,
    Arcade,
}

#[derive(Clone, Copy)]
pub(super) enum Lead {
    Pulse(f32),
    Fm { duty: f32, index: f32, ratio: f32 },
}

impl Lead {
    pub const THIN: Self = Self::Pulse(0.125);
    pub const QUARTER: Self = Self::Pulse(0.25);
    pub const SQUARE: Self = Self::Pulse(0.5);

    pub const fn fm(duty: f32, index: f32, ratio: f32) -> Self {
        Self::Fm { duty, index, ratio }
    }
}

#[derive(Clone, Copy)]
enum Wave {
    Pulse(f32),
    Triangle,
    Fm(f32, f32),
    Noise(u32),
}

pub(super) fn hz(note: u8) -> f32 {
    440. * 2_f32.powf((f32::from(note) - 69.) / 12.)
}

// A 15-bit shift register, clocked by the note. An identical cue and
// take must replay identically even if a different sound preceded it.
fn shift(state: u16, tap: u32) -> u16 {
    (state >> 1) | (((state ^ (state >> tap)) & 1) << 14)
}

pub(super) struct Sound {
    tape: Vec<f32>,
    chip: Chip,
    pitch: f32,
    noise_offset: usize,
}

impl Sound {
    pub fn new(ms: u16, id: u16, take: usize, chip: Chip) -> Self {
        let offset = (usize::from(id) * 7721 + 69 + take * 271) % 30632;
        Self {
            tape: vec![0.; usize::from(ms) * MS],
            chip,
            pitch: [1., 0.945, 1.057][take],
            noise_offset: offset,
        }
    }

    // Keep phase continuous across pitch changes. A fresh oscillator at
    // every step would click, particularly in the long descending shots.
    fn layer(&mut self, at: usize, ms: usize, steps: &[f32], gain: f32, decay: f32, wave: Wave) {
        let start = (at * MS).min(self.tape.len());
        let n = ms * MS;
        let end = (start + n).min(self.tape.len());
        let tape = &mut self.tape[start..end];
        let mut state = match wave {
            Wave::Noise(tap) => (0..self.noise_offset).fold(1, |state, _| shift(state, tap)),
            _ => 0,
        };
        let (mut phase, mut modulation) = (0_f32, 0_f32);
        let (mut level, mut depth) = (1_f32, 1_f32);
        let fall = (-1. / (decay * MS as f32)).exp();
        let dim = (-1. / (0.52 * decay * MS as f32)).exp();
        let release = 1. / (n as f32 * 0.34).min(2.8 * MS as f32);
        for (k, &freq) in steps.iter().enumerate() {
            let step = freq * self.pitch / CLOCK as f32;
            let first = (n * k).div_ceil(steps.len());
            let last = (n * (k + 1)).div_ceil(steps.len()).min(tape.len());
            if first >= last {
                continue;
            }
            for (i, sample) in tape[first..last].iter_mut().enumerate() {
                let i = first + i;
                phase += step;
                if phase >= 1. {
                    phase -= 1.;
                    if let Wave::Noise(tap) = wave {
                        state = shift(state, tap);
                    }
                }
                let shape = match wave {
                    Wave::Pulse(duty) => (if phase < duty { 1. - duty } else { -duty }) * 1.6,
                    Wave::Triangle => {
                        let tri = 4. * ((phase + 0.25).fract() - 0.5).abs() - 1.;
                        (tri * 7.5).round() / 7.5
                    }
                    Wave::Fm(index, ratio) => {
                        modulation = (modulation + step * ratio).fract();
                        let y = (phase * TAU + index * depth * (modulation * TAU).sin()).sin();
                        depth *= dim;
                        (y * 48.).round() / 48.
                    }
                    Wave::Noise(_) => 1. - 2. * f32::from(state & 1),
                };
                let mut env = level
                    * (i as f32 / (0.38 * MS as f32)).min(1.)
                    * ((n - i) as f32 * release).min(1.);
                if self.chip == Chip::Handheld {
                    env = (env * 15.).round() / 15.;
                }
                *sample += gain * env * shape;
                level *= fall;
            }
        }
    }

    pub fn lead(&mut self, at: usize, ms: usize, notes: &[f32], gain: f32, decay: f32, lead: Lead) {
        match lead {
            Lead::Pulse(duty) => self.layer(at, ms, notes, gain, decay, Wave::Pulse(duty)),
            Lead::Fm { duty, index, ratio } => {
                self.layer(at, ms, notes, gain, decay, Wave::Fm(index, ratio));
                self.layer(at, ms, notes, gain * 0.48, decay * 0.76, Wave::Pulse(duty));
            }
        }
    }

    pub fn bass(&mut self, at: usize, ms: usize, notes: &[f32], gain: f32, decay: f32) {
        let level = if self.chip == Chip::Handheld {
            gain * 0.84
        } else {
            self.layer(at, ms, notes, gain * 0.43, decay, Wave::Fm(1.17, 1.));
            gain
        };
        self.layer(at, ms, notes, level, decay, Wave::Triangle);
    }

    pub fn noise(&mut self, at: usize, ms: usize, clocks: &[f32], gain: f32, decay: f32) {
        let level = if self.chip == Chip::Handheld {
            gain * 0.78
        } else {
            gain
        };
        self.layer(at, ms, clocks, level, decay, Wave::Noise(1));
    }

    // Moving the feedback tap shortens the noise period for a pitched
    // electronic rattle. Only use this on sparks and bright contacts.
    pub fn buzz(&mut self, at: usize, ms: usize, clocks: &[f32], gain: f32, decay: f32) {
        self.layer(at, ms, clocks, gain, decay, Wave::Noise(6));
    }

    pub fn arp(
        &mut self,
        at: usize,
        notes: &[u8],
        step: usize,
        gain: f32,
        sustain: f32,
        lead: Lead,
    ) {
        let mut level = gain;
        for (i, &note) in notes.iter().enumerate() {
            let at = at + i * step;
            let freq = [hz(note)];
            let last = i + 1 == notes.len();
            let step = step as f32;
            let length = step * if last { sustain } else { 0.965 };
            let decay = step * if last { sustain * 0.48 } else { 0.9 };
            self.lead(at, length.round() as usize, &freq, level, decay, lead);
            level *= 0.94;
        }
    }

    pub fn hurt_voice(&mut self, rate: f32, take: usize) {
        // Quantise the vowel only. Keep the initial impact and the two
        // channels' final gain ramps at full precision.
        let mut voice = vec![0.; self.tape.len() / 4];
        super::voice::grunt(&mut voice, rate, take);
        for (out, vowel) in self.tape.as_chunks_mut::<4>().0.iter_mut().zip(voice) {
            let v = (vowel * 10.).round() * 0.0825;
            for y in out {
                *y += v;
            }
        }
    }

    pub fn finish(self, peak: f32) -> Clip {
        // A narrower pulse channel leaves room for the FM impact. The
        // centre stays coherent when phone speakers mix down to mono.
        let (lo, hi, side) = match self.chip {
            Chip::Handheld => (65., 6750., 0.045),
            Chip::Arcade => (45., 9000., 0.149),
        };
        let mut lp = Biquad::new(hi, false);
        let mut hp = Biquad::new(lo, true);
        let mut last = 0.;
        let mut prev = 0.;
        let mut filtered = |x: f32, y: f32| {
            let sample = (last + 2. * x + y) * 0.25;
            last = y;
            hp.run(lp.run(sample)).tanh()
        };
        let mut left = Vec::with_capacity(self.tape.len() / 4);
        for p in self.tape.as_chunks::<4>().0 {
            let a = filtered(p[0], p[1]);
            let b = filtered(p[2], p[3]);
            left.push((prev + 2. * a + b) * 0.25);
            prev = b;
        }
        let mut right = left.clone();
        let mut max = 1e-6_f32;
        for i in (0..left.len()).rev() {
            // Read from the dry part of the buffer, never feed echoes back.
            if i >= 305 {
                left[i] += left[i - 305] * side;
            }
            if i >= 560 {
                right[i] += right[i - 560] * side;
            }
            let edge = (left.len() - 1 - i).min(144) as f32 / 144. * i.min(4) as f32 * 0.25;
            left[i] *= edge;
            right[i] *= edge;
            max = max.max(left[i].abs()).max(right[i].abs());
        }
        let gain = peak / max;
        for v in left.iter_mut().chain(&mut right) {
            *v *= gain;
        }
        Clip { left, right }
    }
}

// Butterworth sections at twice the output rate. The two half-band
// averaging stages and the low pass keep pulse edges out of the foldback.
pub(super) struct Biquad {
    a: f32,
    b: f32,
    c: f32,
    sign: f32,
    x1: f32,
    x2: f32,
    y1: f32,
    y2: f32,
}

impl Biquad {
    pub(super) fn new(hz: f32, high_pass: bool) -> Self {
        Self::at_rate(hz, high_pass, RATE * 2)
    }

    pub(super) fn at_rate(hz: f32, high_pass: bool, rate: u32) -> Self {
        let (sin, cos) = (TAU * hz / rate as f32).sin_cos();
        let alpha = sin * FRAC_1_SQRT_2;
        let scale = 1. / (1. + alpha);
        let sign = if high_pass { -1. } else { 1. };
        Self {
            a: (1. - sign * cos) * 0.5 * scale,
            b: 2. * cos * scale,
            c: (alpha - 1.) * scale,
            sign,
            x1: 0.,
            x2: 0.,
            y1: 0.,
            y2: 0.,
        }
    }

    pub(super) fn run(&mut self, x: f32) -> f32 {
        let y =
            self.a * (x + 2. * self.sign * self.x1 + self.x2) + self.b * self.y1 + self.c * self.y2;
        self.x2 = self.x1;
        self.x1 = x;
        self.y2 = self.y1;
        self.y1 = y;
        y
    }
}
