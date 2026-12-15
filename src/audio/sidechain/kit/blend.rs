//! Bake B into the one-shot bank. Gain is calibrated on the *whole*
//! enhanced take before blending, so a longer ring cannot drown the attack.
use super::{Clip, RATE, accents, dsp::Biquad, hit, shot, voice_rate};
use crate::audio::*;

const MIX: f32 = 0.75;
const MS: usize = RATE as usize / 1000;

fn db(gain: f32) -> f32 {
    10_f32.powf(0.05 * gain)
}

fn power(clip: &Clip) -> f32 {
    clip.left.iter().chain(&clip.right).map(|x| x * x).sum()
}

// Forward and backward filtering keeps the attack aligned with the dry path.
fn low_pass(x: &[f32], hz: f32) -> Vec<f32> {
    let section = || Biquad::at_rate(hz, false, RATE);
    let mut forward = section();
    let mut out: Vec<_> = x.iter().map(|&v| forward.run(v)).collect();
    let mut back = section();
    for v in out.iter_mut().rev() {
        *v = back.run(*v);
    }
    out
}

fn smooth(x: f32) -> f32 {
    let t = x.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

fn shape(x: &[f32], id: CueId) -> Vec<f32> {
    // Tone in dB below 136 Hz, 400 Hz, 1.32 kHz, 4.47 kHz and above.
    let profile = match id {
        HEAVY_HIT | BLAST | BIG_BLAST => [0.05, -1.27, 0.07, -0.73, -1.71],
        ENEMY_DEATH => [-1.8, -1.7, 0.13, 0.57, -0.57],
        LEVEL_UP | PICKUP => [-0.24, -0.45, 0.53, -0.68, -1.33],
        _ if shot(id) => [-0.68, -1.16, 0.36, 1., -0.61],
        _ if hit(id) => [-0.14, -1.26, 0.29, 0.82, -1.21],
        _ if voice_rate(id).is_some() => [-1., -1.52, 1.23, 0.35, -0.43],
        _ => [-0.35, -0.7, 0.47, 0.5, -0.48],
    }
    .map(db);
    let bass = low_pass(x, 136.);
    let low = low_pass(x, 400.);
    let mid = low_pass(x, 1320.);
    let high = low_pass(x, 4470.);
    let punch = shot(id) || hit(id) || matches!(id, ENEMY_DEATH | BLAST | BIG_BLAST);
    let mut out = Vec::with_capacity(x.len());
    for i in 0..x.len() {
        let t = i as f32 / MS as f32;
        let body = bass[i] * profile[0] + (low[i] - bass[i]) * profile[1];
        let top = (mid[i] - low[i]) * profile[2]
            + (high[i] - mid[i]) * profile[3]
            + (x[i] - high[i]) * profile[4];
        // Shorten the low mid decay for fast repetitions, keeping the
        // first 17 ms intact. Live crowd levels are handled by Rotation.
        let y = if punch {
            let tail = smooth((t - 17.) / 34.);
            let attack = 1. + 0.074 * (1. - t / 18.).max(0.) - 0.12 * smooth((t - 42.) / 60.);
            attack * (body * (1. - 0.24 * tail) + top * (1. - 0.12 * tail))
        } else {
            body + top
        };
        out.push(y);
    }
    out
}

// Accent-to-body RMS, level in dB, stereo placement. Keep the bass
// centered. Tiny alternating offsets distinguish successive contacts.
fn balance(id: CueId, take: usize) -> (f32, f32, f32) {
    let side = [-0.1, 0.17, -0.16, 0.1, 0.013, 0.15][take % 6];
    match id {
        RANGED_SHOT => (0.952, -0.9, -0.08),
        BOW => (0.686, -1.3, 0.17),
        VOLLEY => (0.499, -2.2, 0.06),
        KEYCAP => (0.671, -1.31, 0.15),
        FROST => (0.749, 0.46, 0.),
        SPARK => (0.78, -1.01, -0.19),
        FLAME | ORB | BEAM => (0.608, 0.46, 0.),
        CONTACT_SOFT => (1.201, -1.57 + [0.51, -1.88, 0.77, -0.94][take % 4], side),
        CONTACT_METAL => (0.811, 0.1, side),
        CONTACT_CRYSTAL => (0.889, 0.38, side),
        MELEE_HIT => (0.608, -0.14, 0.),
        CRIT => (0.938, 1.54, 0.07),
        WEAKPOINT => (0.98, 1., 0.),
        HEAVY_HIT => (1.061, -0.16, 0.),
        BLAST => (0.938, -0.7, 0.),
        BIG_BLAST => (0.925, -0.48, 0.),
        ENEMY_DEATH => (1.34, 0.55 + 0.12 * take.min(5) as f32, side),
        PICKUP => (0.69, -2.08, side),
        LEVEL_UP => (0.69, 0.51, 0.),
        SLASH => (0.538, -1.3, 0.),
        SWING => (0.538, -1.74, 0.),
        SHIELD_HIT => (0.773, 0.22, 0.),
        SHIELD_BREAK => (0.869, -0.42, 0.),
        _ if voice_rate(id).is_some() => (0.718, 0.67, 0.),
        _ => (0.538, -0.14, 0.),
    }
}

// Mid-band early reflections. Each tap reads the unreflected signal.
// No delay lines or filters are needed in the real-time mixer.
fn room(clip: &mut Clip, amount: f32) {
    let taps = [
        ([8.1, 12.3], 0.11),
        ([21.4, 18.2], 0.095),
        ([32.5, 36.1], -0.067),
        ([47.85, 42.03], 0.048),
        ([66.3, 73.51], 0.052),
        ([84.1, 93.6], 0.036),
        ([113., 104.], 0.025),
    ];
    let band = |x: &[f32]| {
        let mut y = low_pass(x, 5440.);
        for (s, bass) in y.iter_mut().zip(low_pass(x, 640.)) {
            *s -= bass;
        }
        y
    };
    let src = [band(&clip.left), band(&clip.right)];
    for (ch, out) in [&mut clip.left, &mut clip.right].into_iter().enumerate() {
        for (i, (delay, level)) in taps.iter().enumerate() {
            let start = (delay[ch] * MS as f32).round() as usize;
            let gain = level * amount;
            for (v, s) in out.iter_mut().skip(start).zip(&src[(ch + i) % 2]) {
                *v += s * gain;
            }
        }
        let sub_bass = low_pass(out, 48.);
        for (v, sub) in out.iter_mut().zip(sub_bass) {
            *v -= sub;
        }
    }
}

pub(super) fn render(id: CueId, take: usize, dry: Clip) -> Clip {
    let Some(accent) = accents::render(id, take) else {
        return dry;
    };
    let mut wet = Clip {
        left: shape(&dry.left, id),
        right: shape(&dry.right, id),
    };
    let (ratio, level, pan) = balance(id, take);
    let gain = ratio * (power(&wet) / power(&accent).max(1e-8)).sqrt();
    let hurt = voice_rate(id).is_some() || matches!(id, SHIELD_HIT | SHIELD_BREAK);
    let reward = matches!(id, ENEMY_DEATH | PICKUP | LEVEL_UP | CRIT | WEAKPOINT);
    // Let the impact speak before the resolving pitch. The dry transient
    // always starts at sample zero. Never prolong the player's duck key.
    let offset = if id == ENEMY_DEATH { 18 * MS } else { 0 };
    let len = if hurt {
        dry.left.len()
    } else {
        dry.left.len().max(accent.left.len() + offset) + 113 * MS
    };
    for (out, detail) in [(&mut wet.left, accent.left), (&mut wet.right, accent.right)] {
        out.resize(len, 0.);
        for (i, (v, a)) in out.iter_mut().skip(offset).zip(detail).enumerate() {
            // Let the original descending timer steps emerge as the
            // rapid-fire glissando crosses their lower register.
            let decay = if id == RANGED_SHOT {
                1. - 0.84 * smooth((i as f32 / MS as f32 - 28.) / 23.)
            } else {
                1.
            };
            *v += a * gain * decay;
        }
    }
    let scale = db(level) * (power(&dry) / power(&wet).max(1e-8)).sqrt();
    room(
        &mut wet,
        if hurt {
            0.91
        } else if reward {
            1.97
        } else {
            1.81
        },
    );
    let mut peak = 0_f32;
    for (out, original, side) in [
        (&mut wet.left, dry.left, -pan),
        (&mut wet.right, dry.right, pan),
    ] {
        let gain = scale * (1. + side).sqrt();
        for (i, v) in out.iter_mut().enumerate() {
            let envelope = (i as f32 / 6.).min(1.) * ((len - 1 - i) as f32 / 96.).min(1.);
            let a = original.get(i).copied().unwrap_or(0.);
            let b = *v * gain * envelope;
            *v = (1. - MIX) * a + MIX * b;
            peak = peak.max(v.abs());
        }
    }
    // Level-match the crossfade while reserving headroom for coincident hits.
    let makeup = (0.94 / peak).min(1.06);
    for v in wet.left.iter_mut().chain(&mut wet.right) {
        *v *= makeup;
    }
    wet
}
