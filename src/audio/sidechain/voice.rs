//! A caught breath into a short, voiced "ugh". Keep the formant shift smaller
//! than the pitch change so that even the light heroes retain a chest sound.
use super::kit::RATE;
use std::f32::consts::TAU;

#[derive(Default, Clone, Copy)]
struct Formant {
    last: f32,
    prev: f32,
}

impl Formant {
    fn filter(&mut self, input: f32, hz: f32, radius: f32) -> f32 {
        let w = TAU * hz / RATE as f32;
        let y =
            (1. - radius) * input + 2. * radius * w.cos() * self.last - radius * radius * self.prev;
        self.prev = self.last;
        self.last = y;
        y
    }
}

pub(super) fn grunt(samples: &mut [f32], rate: f32, take: usize) {
    let mut tract = [Formant::default(); 3];
    let mut seed = 71_u32 + take as u32;
    let mut phase = 0.;
    let open = take == 0;
    let scale = rate.sqrt() * if open { 1. } else { 0.93 };
    let len = samples.len() as f32;
    for (i, value) in samples.iter_mut().enumerate() {
        let t = i as f32 / len;
        let ramp = |start: f32, span: f32| ((t - start) / span).clamp(0., 1.);
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let air = seed as i32 as f32 / 2147483648.;
        let pitch = if open {
            157. + 84. * ramp(0.03, 0.16) - 132. * ramp(0.19, 0.55)
        } else {
            191. + 28. * ramp(0.05, 0.10) - 120. * ramp(0.15, 0.62)
        };
        phase += rate * pitch * (1. + 0.08 * air + 0.04 * (t * TAU * 7.).sin()) / RATE as f32;
        let pulse = (phase.fract() / 0.64).min(1.);
        let glottis = (TAU * pulse).sin() * pulse * (1. + 0.24 * (phase * TAU * 0.5).sin());
        let close = ramp(0.22, 0.56);
        let breath = 0.045 + 0.43 * (1. - ramp(0., 0.1)) + 0.21 * close;
        let input = glottis * ramp(0.04, 0.07) * (1. - ramp(0.61, 0.16)) + air * breath;
        let vowel = tract[0].filter(input, scale * (770. - 295. * close), 0.985)
            + 1.45 * tract[1].filter(input, scale * (1340. - 200. * close), 0.976)
            + 1.55 * tract[2].filter(input, scale * (2590. - 180. * close), 0.966);
        let envelope = ramp(0., 0.045) * (1. - ramp(0.43, 0.57));
        *value += (vowel * 2.1 + glottis * 0.74).tanh() * envelope;
    }
}
