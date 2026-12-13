//! A short, voiced "ugh". Render once at device creation. Both backends
//! pitch the same mono sample and mix it with a quieter hero-specific cue.
use std::f32::consts::TAU;

pub(super) const RATE: u32 = 24_000;

#[derive(Default, Clone, Copy)]
struct Formant {
    last: f32,
    prev: f32,
}

impl Formant {
    // Two-pole vocal tract resonance driven by the glottal pulses and breath.
    fn filter(&mut self, input: f32, hz: f32, radius: f32) -> f32 {
        let w = TAU * hz / RATE as f32;
        let y =
            (1. - radius) * input + 2. * radius * w.cos() * self.last - radius * radius * self.prev;
        self.prev = self.last;
        self.last = y;
        y
    }
}

pub(super) fn synthesize() -> Vec<f32> {
    let mut tract = [Formant::default(); 3];
    let mut seed = 71_u32;
    let mut phase = 0.;
    let mut samples = Vec::with_capacity((RATE * 195 / 1000) as usize);
    for i in 0..RATE * 195 / 1000 {
        let t = i as f32 / RATE as f32;
        let ramp = |start: f32, span: f32| ((t - start) / span).clamp(0., 1.);
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let air = seed as i32 as f32 / 2147483648.;
        // A caught breath, sharp pitch rise, then a rough falling vowel.
        let pitch = 178. + 100. * ramp(0., 0.029) - 157. * ramp(0.029, 0.114);
        phase += pitch * (1. + 0.09 * air + 0.032 * (t * TAU * 42.).sin()) / RATE as f32;
        let pulse = (phase.fract() / 0.62).min(1.);
        let glottis = (TAU * pulse).sin() * pulse * (1. + 0.22 * (phase * TAU * 0.5).sin());
        let close = ramp(0.049, 0.115);
        let breath = 0.065 + 0.57 * (1. - ramp(0., 0.023)) + 0.32 * close;
        let input = glottis * ramp(0.004, 0.012) * (1. - ramp(0.12, 0.04)) + air * breath;
        let vowel = tract[0].filter(input, 850. - 315. * close, 0.987)
            + 1.6 * tract[1].filter(input, 1450. - 230. * close, 0.981)
            + 2.2 * tract[2].filter(input, 2650. - 140. * close, 0.965);
        let envelope = ramp(0., 0.006) * (1. - ramp(0.085, 0.110));
        samples.push((vowel * 1.7).tanh() * envelope);
    }
    samples
}
