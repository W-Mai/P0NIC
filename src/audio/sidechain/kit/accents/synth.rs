//! Short stereo accents, synthesized once per cached take. Work at 48 kHz
//! so the glides and mallet partials are filtered before decimation.
use super::super::{Clip, RATE, dsp::Biquad};
use std::f32::consts::TAU;

const CLOCK: f32 = (RATE * 2) as f32;
const MS: f32 = CLOCK / 1000.;

#[derive(Clone, Copy)]
enum Wave {
    Sine,
    Triangle,
    Mallet,
    Hollow,
    Saw,
    Chip(f32),
    Fm(f32, f32),
}

#[derive(Clone, Copy)]
pub(super) struct Tone {
    wave: Wave,
    end: f32,
    curve: f32,
    attack: f32,
    fall: f32,
    vibrato: f32,
}

pub(super) const SINE: Tone = Tone {
    wave: Wave::Sine,
    end: 1.,
    curve: 1.,
    attack: 0.7,
    fall: 0.55,
    vibrato: 0.,
};
pub(super) const TRI: Tone = Tone {
    wave: Wave::Triangle,
    ..SINE
};
pub(super) const MALLET: Tone = Tone {
    wave: Wave::Mallet,
    ..SINE
};
pub(super) const HOLLOW: Tone = Tone {
    wave: Wave::Hollow,
    ..SINE
};
pub(super) const SAW: Tone = Tone {
    wave: Wave::Saw,
    ..SINE
};

pub(super) fn pulse(duty: f32) -> Tone {
    Tone {
        wave: Wave::Chip(duty),
        ..SINE
    }
}

pub(super) fn fm(index: f32, ratio: f32) -> Tone {
    Tone {
        wave: Wave::Fm(index, ratio),
        ..SINE
    }
}

impl Tone {
    pub fn glide(self, end: f32, curve: f32) -> Self {
        Self { end, curve, ..self }
    }
    pub fn attack(self, ms: f32) -> Self {
        Self { attack: ms, ..self }
    }
    pub fn decay(self, fall: f32) -> Self {
        Self { fall, ..self }
    }
    pub fn vibrato(self, vibrato: f32) -> Self {
        Self { vibrato, ..self }
    }
}

// Polynomial correction at either edge of a pulse or saw.
fn blep(t: f32, step: f32) -> f32 {
    if t < step {
        -(t / step - 1.).powi(2)
    } else if t > 1. - step {
        ((t - 1.) / step + 1.).powi(2)
    } else {
        0.
    }
}

// Fold cycles onto [-pi/2, pi/2]. The ninth-order sine error is
// below 4e-6. Avoid a libm call per partial per sample in WebAssembly.
fn sine(cycles: f32) -> f32 {
    let p = cycles + 0.25;
    let x = TAU * (0.25 - (p - p.floor() - 0.5).abs());
    let q = x * x;
    x * (1. + q * (-1. / 6. + q * (1. / 120. + q * (-1. / 5040. + q / 362880.))))
}

impl Wave {
    fn sample(self, phase: f64, step: f32, damp: f32) -> f32 {
        let z = (phase - phase.floor()) as f32;
        match self {
            Self::Sine => sine(z),
            Self::Triangle => 1. - 4. * ((z + 0.25).fract() - 0.5).abs(),
            Self::Saw => 2. * z - 1. - blep(z, step),
            Self::Hollow => 0.9 * (sine(z) + 0.25 * sine(3. * z) + 0.112 * sine(5. * z)),
            Self::Mallet => {
                sine(z) + 0.4 * sine(2. * z + 0.62 / TAU) * damp + 0.22 * sine(3. * z) * damp * damp
            }
            Self::Fm(index, ratio) => {
                let carrier = phase * f64::from(ratio);
                sine(z + index * damp * sine((carrier - carrier.floor()) as f32) / TAU)
            }
            Self::Chip(duty) => {
                let square = if z < duty { 1. - duty } else { -duty };
                let edge = blep(z, step) - blep((z + 1. - duty).fract(), step);
                0.77 * 1.55 * (square + 0.5 * edge) + 0.33 * sine(z)
            }
        }
    }
}

pub(super) struct Layers {
    tape: Vec<[f32; 2]>,
    seed: u32,
}

impl Layers {
    pub fn new(seed: u32) -> Self {
        Self {
            tape: Vec::new(),
            seed,
        }
    }

    fn layer(&mut self, at: f32, len: usize, pan: f32, mut sample: impl FnMut(usize) -> f32) {
        let first = (at * MS).round() as usize;
        if self.tape.len() < first + len {
            self.tape.resize(first + len, [0., 0.]);
        }
        let (l, r) = ((1. - pan).sqrt(), (1. + pan).sqrt());
        for (i, pair) in self.tape[first..first + len].iter_mut().enumerate() {
            let y = sample(i);
            pair[0] += y * l;
            pair[1] += y * r;
        }
    }

    pub fn note(&mut self, at: f32, ms: f32, hz: f32, gain: f32, tone: Tone, pan: f32) {
        self.steps(at, ms, &[hz], gain, tone, pan);
    }

    pub fn steps(&mut self, at: f32, ms: f32, hz: &[f32], gain: f32, tone: Tone, pan: f32) {
        let n = (ms * MS).round() as usize;
        let release = (0.3 * ms).min(9.);
        let mut phase = 0_f64;
        let mut level = 1_f32;
        let fall = (-1. / (tone.fall * n as f32)).exp();
        let mut damp = 1.;
        let dim = match tone.wave {
            Wave::Fm(..) => (-4.5 / n as f32).exp(),
            Wave::Mallet => (-4. / n as f32).exp(),
            _ => 1.,
        };
        self.layer(at, n, pan, |i| {
            let u = i as f32 / n as f32;
            let mut step = hz[i * hz.len() / n] / CLOCK;
            if tone.end != 1. {
                // The resonator's four modes all follow an eleventh
                // power falloff, which only needs a few multiplies.
                let bend = if tone.curve == 11. {
                    (1. - u).powi(11)
                } else {
                    (1. - u).powf(tone.curve)
                };
                step *= tone.end + (1. - tone.end) * bend;
            }
            if tone.vibrato != 0. {
                step *= 1. + tone.vibrato * sine(7. * u * ms * 0.001);
            }
            phase += f64::from(step);
            let env = if matches!(tone.wave, Wave::Chip(_)) {
                (15. * level).round() / 15.
            } else {
                level
            };
            level *= fall;
            let fade = (u * ms / tone.attack).min(1.) * ((1. - u) * ms / release).min(1.);
            let sample = tone.wave.sample(phase, step, damp);
            damp *= dim;
            gain * env * fade * sample
        });
    }

    // Clocked noise slows during the hit. Unclocked noise is used for air.
    pub fn noise(
        &mut self,
        time: (u32, u32),
        band: [f32; 2],
        gain: f32,
        envelope: (f32, f32),
        pan: f32,
        clock: f32,
    ) {
        let (at, ms) = time;
        let n = (ms * MS as u32) as usize;
        let mut hp = Biquad::new(band[0], true);
        let mut lp = Biquad::new(band[1], false);
        let mut noise = Vec::with_capacity(n);
        let mut power = 0.;
        let mut phase = 1.;
        let mut sample = 0.;
        for i in 0..n {
            phase += clock / CLOCK * (1. - 0.5 * i as f32 / n as f32);
            if clock == 0. || phase >= 1. {
                phase -= phase.floor();
                self.seed ^= self.seed << 13;
                self.seed ^= self.seed >> 17;
                self.seed ^= self.seed << 5;
                let v = self.seed as i32 as f32 / 2147483648.;
                sample = if clock == 0. { v } else { v.signum() };
            }
            let v = hp.run(lp.run(sample));
            noise.push(v);
            power += v * v;
        }
        let amp = gain * 0.45 * (n as f32 / power.max(1e-8)).sqrt();
        let (attack, decay) = envelope;
        let fall = (-1. / (decay * n as f32)).exp();
        let mut level = amp;
        self.layer(at as f32, n, pan, |i| {
            let u = i as f32 / n as f32;
            let env = (u * ms as f32 / attack).min(1.) * ((1. - u) / 0.17).min(1.);
            let y = noise[i] * env * level;
            level *= fall;
            y
        });
    }

    pub fn finish(mut self) -> Clip {
        self.tape.extend([[0., 0.]; 32]);
        let n = self.tape.len() / 2;
        let channel = |ch: usize| {
            let mut hp = Biquad::new(109., true);
            let mut lp = Biquad::new(9200., false);
            let mut prev = 0.;
            self.tape
                .as_chunks::<2>()
                .0
                .iter()
                .enumerate()
                .map(|(i, pair)| {
                    let a = hp.run(lp.run(pair[0][ch]));
                    let b = hp.run(lp.run(pair[1][ch]));
                    let y = 0.25 * (prev + 2. * a + b);
                    prev = b;
                    y * (i as f32 / 6.).min(1.) * ((n - 1 - i) as f32 / 96.).min(1.)
                })
                .collect()
        };
        Clip {
            left: channel(0),
            right: channel(1),
        }
    }
}
