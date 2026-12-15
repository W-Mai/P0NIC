//! Short, deterministic layers. All times are milliseconds, frequencies in Hz.
//! Decays are time constants. No synthesis or sample allocation in the SDL callback.
use super::{Clip, RATE};
use std::f32::consts::TAU;

const MS: usize = RATE as usize / 1000;

fn decay(ms: f32) -> f32 {
    (-1. / (ms * MS as f32)).exp()
}

pub(super) struct Sound {
    pub samples: Vec<f32>,
    seed: u32,
}

impl Sound {
    pub fn new(ms: u16, seed: u32) -> Self {
        Self {
            samples: vec![0.; usize::from(ms) * MS],
            seed,
        }
    }

    // Damped resonances of struck materials. Rotate the complex amplitude
    // once per sample, so even a chord of long rings needs very few trig calls.
    pub fn ring(&mut self, at: usize, hz: f32, gain: f32, tail: f32) {
        let (sin, cos) = (TAU * hz / RATE as f32).sin_cos();
        let radius = decay(tail);
        let (s, c) = (sin * radius, cos * radius);
        let (mut x, mut y) = (gain, 0.);
        for value in self.layer(at, tail) {
            *value += y;
            (x, y) = (x * c - y * s, x * s + y * c);
        }
    }

    pub fn modes(&mut self, at: usize, root: f32, gain: f32, tail: f32, modes: &[(f32, f32)]) {
        for &(ratio, level) in modes {
            self.ring(at, root * ratio, gain * level, tail / ratio.sqrt());
        }
    }

    pub fn sweep(&mut self, at: usize, from: f32, to: f32, glide: f32, gain: f32, tail: f32) {
        let glide = decay(glide);
        let decay = decay(tail);
        let mut level = gain;
        let mut offset = from - to;
        let mut phase: f32 = 0.;
        for value in self.layer(at, tail) {
            *value += level * phase.sin();
            phase += (to + offset) * (TAU / RATE as f32);
            offset *= glide;
            level *= decay;
        }
    }

    fn layer(&mut self, at: usize, tail: f32) -> &mut [f32] {
        let start = (at * MS).min(self.samples.len());
        let end = (start + (7. * MS as f32 * tail) as usize).min(self.samples.len());
        &mut self.samples[start..end]
    }

    // Sweep a resonant band through turbulent air. Delayed energy at the
    // low end gives a moving edge a distinct approach and follow-through.
    pub fn rush(&mut self, at: usize, from: f32, to: f32, gain: f32, tail: f32) {
        let (mut band, mut low) = (0., 0.);
        let (mut fall, mut rise) = (1., 1.);
        let (end, attack, glide) = (decay(tail), decay(tail * 0.41), decay(tail * 0.73));
        let mut hz = from;
        let mut seed = self.seed;
        for value in self.layer(at, tail) {
            let k = hz * (TAU / RATE as f32);
            low += k * band;
            band += k * (noise(&mut seed) - low - 0.32 * band);
            *value += gain * band * (1. - rise) * fall;
            rise *= attack;
            fall *= end;
            hz += (to - hz) * (1. - glide);
        }
        self.seed = seed;
    }

    // A low pass and a high pass in series. Compensate for energy lost on
    // narrow bands so a low rumble can be balanced against a bright crack.
    pub fn air(&mut self, at: usize, low: f32, high: f32, rise: f32, gain: f32, tail: f32) {
        let pole = |hz: f32| 1. - (-TAU * hz / RATE as f32).exp();
        let (lo, hi) = (pole(low), pole(high));
        let (mut bass, mut sample, mut attack) = (0., 0., 1.);
        let mut level = gain / hi.sqrt();
        let (fade, fall) = (decay(rise), decay(tail));
        let mut seed = self.seed;
        for value in self.layer(at, tail) {
            sample += hi * (noise(&mut seed) - sample);
            bass += lo * (sample - bass);
            *value += (sample - bass) * level * (1. - attack);
            level *= fall;
            attack *= fade;
        }
        self.seed = seed;
    }

    // Short reflections only. Keep the direct signal centred and in phase
    // so the transient survives folding a stereo mix down to a phone speaker.
    pub fn finish(mut self, peak: f32, room: f32) -> Clip {
        let len = self.samples.len();
        let mut dc = 0.;
        let mut reflection = 0.;
        let mut taps = Vec::with_capacity(len);
        for s in &mut self.samples {
            dc += 0.007 * (*s - dc);
            *s -= dc;
            // Round the tallest noise spikes before matching cue levels.
            *s /= (1. + *s * *s).sqrt();
            reflection += 0.58 * (*s - reflection);
            taps.push(reflection * room);
        }
        let mut left = self.samples;
        let mut right = left.clone();
        for (channel, delays, diffusers) in [
            (&mut left, [173, 449, 953, 1559], [197, 331, 461]),
            (&mut right, [263, 337, 701, 1759], [163, 293, 509]),
        ] {
            let mut field = taps.clone();
            for delay in diffusers {
                diffuse(&mut field, delay);
            }
            for (delay, gain) in delays.into_iter().zip([0.23, 0.35, 0.28, 0.2]) {
                let reflection = if delay == delays[0] { &taps } else { &field };
                for (v, wet) in channel.iter_mut().skip(delay).zip(reflection) {
                    *v += wet * gain;
                }
            }
            let fade = (len / 5).min(24 * MS);
            for (i, v) in channel.iter_mut().rev().take(fade).enumerate() {
                *v *= i as f32 / fade as f32;
            }
        }
        let max = left
            .iter()
            .chain(&right)
            .fold(1e-6_f32, |p, v| p.max(v.abs()));
        let gain = peak / max;
        for v in left.iter_mut().chain(&mut right) {
            *v *= gain;
        }
        Clip { left, right }
    }
}

fn noise(seed: &mut u32) -> f32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 17;
    *seed ^= *seed << 5;
    *seed as i32 as f32 / 2147483648.
}

// All-pass sections scatter late reflections without changing their spectrum.
fn diffuse(field: &mut [f32], delay: usize) {
    let mut line = [0.; 512];
    for part in field.chunks_mut(delay) {
        for (s, prior) in part.iter_mut().zip(&mut line) {
            let output = *prior - 0.61 * *s;
            *prior = *s + 0.61 * output;
            *s = output;
        }
    }
}
