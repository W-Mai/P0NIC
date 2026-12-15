//! SDL consumes cached effects. Only interpolation and mixing run on the
//! device thread. Music continues through mirui's sequencer at device rate.
use super::{ATTACK, AudioCommand, Bus, CueId, FLOOR, RELEASE, bus, effect_gain, kit};
use crate::audio::{is_achievement_cue, sfx::SFX_CUES};
use mirui::audio::{AudioBank, AudioMixer, MixerError};
use std::sync::LazyLock;

static KIT: LazyLock<[Vec<kit::Clip>; 256]> = LazyLock::new(|| {
    let mut clips = std::array::from_fn(|_| Vec::new());
    for cue in SFX_CUES {
        clips[cue.id.get() as usize] = (0..kit::takes(cue.id))
            .map(|i| kit::render(cue, i))
            .collect();
    }
    clips
});

#[derive(Clone, Copy)]
struct Playback {
    cue: CueId,
    clip: &'static kit::Clip,
    pos: f64,
    gain: f32,
}

struct Voices<const N: usize>([Option<Playback>; N]);

impl<const N: usize> Voices<N> {
    fn play(&mut self, v: Playback) {
        // Coalesce commands awaiting the same first sample. Multiple
        // achievements also share a single protected phrase.
        if self.0.iter().flatten().any(|p| {
            (p.cue == v.cue && p.pos == 0.)
                || (is_achievement_cue(v.cue) && is_achievement_cue(p.cue))
        }) {
            return;
        }
        // Preserve the end of an achievement even in a saturated fight.
        if let Some(slot) = self.0.iter_mut().find(|entry| entry.is_none()) {
            *slot = Some(v);
        } else if let Some(slot) = self
            .0
            .iter_mut()
            .filter(|entry| entry.is_some_and(|p| !is_achievement_cue(p.cue)))
            .min_by_key(|entry| {
                let p = entry.unwrap();
                p.clip.left.len().saturating_sub(p.pos as usize)
            })
        {
            *slot = Some(v);
        }
    }

    fn stop(&mut self, cue: Option<CueId>) {
        for slot in &mut self.0 {
            if cue.is_none() || slot.is_some_and(|p| Some(p.cue) == cue) {
                *slot = None;
            }
        }
    }

    fn mix(&mut self, out: &mut [[f32; 2]], step: f64) {
        for slot in &mut self.0 {
            let Some(v) = slot else { continue };
            for frame in &mut *out {
                let j = v.pos as usize;
                if j + 1 >= v.clip.left.len() {
                    *slot = None;
                    break;
                }
                let f = v.pos.fract() as f32;
                let sample = |s: &[f32]| (s[j] + (s[j + 1] - s[j]) * f) * v.gain;
                frame[0] += sample(&v.clip.left);
                frame[1] += sample(&v.clip.right);
                v.pos += step;
            }
        }
    }
}

pub(super) struct Mix {
    bank: &'static AudioBank,
    music: AudioMixer<8>,
    effects: Voices<16>,
    hurt: Voices<3>,
    rotation: kit::Rotation,
    step: f64,
    master: u8,
    muted: bool,
    gain: f32,
    attack: f32,
    release: f32,
    hold: u32,
    hold_samples: u32,
}

impl Mix {
    pub(super) fn new(bank: &'static AudioBank, rate: u32) -> Self {
        LazyLock::force(&KIT);
        let coefficient = |time: f64| (1. - (-1. / (f64::from(rate) * time)).exp()) as f32;
        Self {
            bank,
            music: AudioMixer::new(bank, rate).expect("positive sample rate"),
            effects: Voices([None; 16]),
            hurt: Voices([None; 3]),
            rotation: kit::Rotation::new(),
            step: f64::from(kit::RATE) / f64::from(rate),
            master: 220,
            muted: false,
            gain: 1.,
            attack: coefficient(ATTACK),
            release: coefficient(RELEASE),
            hold: 0,
            hold_samples: (rate / 100).max(1),
        }
    }

    pub(super) fn apply(&mut self, command: AudioCommand) -> Result<(), MixerError> {
        match command {
            AudioCommand::Play { cue, gain } => {
                let sound = self.bank.cue(cue).ok_or(MixerError::UnknownCue(cue))?;
                let bus = bus(sound);
                if bus == Bus::Music {
                    return self.music.apply(command);
                }
                let gain = effect_gain(cue, gain);
                if gain > 0. {
                    let (id, take) = self.rotation.next(cue);
                    let v = Playback {
                        cue,
                        clip: &KIT[id][take],
                        pos: 0.,
                        gain,
                    };
                    if bus == Bus::Hurt {
                        self.hurt.play(v);
                    } else {
                        self.effects.play(v);
                    }
                }
                return Ok(());
            }
            AudioCommand::Stop { cue } => {
                self.effects.stop(Some(cue));
                self.hurt.stop(Some(cue));
            }
            AudioCommand::StopAll => {
                self.rotation = kit::Rotation::new();
                self.effects.stop(None);
                self.hurt.stop(None);
            }
            AudioCommand::SetMasterGain(gain) => self.master = gain,
            AudioCommand::SetMuted(muted) => self.muted = muted,
            AudioCommand::Tone(_) => {}
        }
        if matches!(
            command,
            AudioCommand::StopAll | AudioCommand::SetMuted(true)
        ) {
            self.gain = 1.;
            self.hold = 0;
        }
        self.music.apply(command)
    }

    pub(super) fn render(&mut self, output: &mut [i16], channels: usize) {
        const BLOCK: usize = 256;
        let mut music = [0; BLOCK];
        let master = if self.muted {
            0.
        } else {
            f32::from(self.master) * (32767. / 255.)
        };
        for chunk in output.chunks_mut(BLOCK * channels) {
            let n = chunk.len().div_ceil(channels);
            let mut effects = [[0.; 2]; BLOCK];
            let mut hurt = [[0.; 2]; BLOCK];
            self.music.render_mono(&mut music[..n]);
            self.effects.mix(&mut effects[..n], self.step);
            self.hurt.mix(&mut hurt[..n], self.step);
            for (i, frame) in chunk.chunks_mut(channels).enumerate() {
                if master > 0. && hurt[i] != [0.; 2] {
                    self.hold = self.hold_samples;
                }
                if self.hold > 0 {
                    self.hold -= 1;
                    self.gain += (FLOOR - self.gain) * self.attack;
                } else if self.gain < 1. {
                    self.gain += (1. - self.gain) * self.release;
                    if self.gain > 0.9999 {
                        self.gain = 1.;
                    }
                }
                let sum = |ch: usize| {
                    f32::from(music[i]) + master * (hurt[i][ch] + self.gain * effects[i][ch])
                };
                let (left, right) = (sum(0), sum(1));
                if frame.len() != 2 {
                    frame.fill(limit((left + right) * 0.5));
                }
                if frame.len() >= 2 {
                    frame[0] = limit(left);
                    frame[1] = limit(right);
                }
            }
        }
    }
}

// Keep normal signals linear. Coincident peaks approach full scale smoothly.
fn limit(sum: f32) -> i16 {
    let excess = sum.abs() - 24000.;
    if excess <= 0. {
        sum.round() as i16
    } else {
        (24000. + 8767. * excess / (8767. + excess))
            .copysign(sum)
            .round() as i16
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::{self, synth_bank};

    #[test]
    fn takes_are_bounded_stereo_and_survive_mono_playback() {
        for cue in SFX_CUES {
            let takes = &KIT[cue.id.get() as usize];
            assert_eq!(takes.len(), kit::takes(cue.id));
            for clip in takes {
                let mut dry = 0.;
                let mut sides = 0.;
                let mut peak = 0_f32;
                for (&l, &r) in clip.left.iter().zip(&clip.right) {
                    assert!(l.is_finite() && r.is_finite());
                    peak = peak.max(l.abs()).max(r.abs());
                    dry += (l + r).powi(2);
                    sides += (l - r).powi(2);
                }
                assert!((0.09..0.99).contains(&peak), "{:?} peaks at {peak}", cue.id);
                assert!(sides > 0. && dry > sides, "{:?} cancels in mono", cue.id);
                for channel in [&clip.left, &clip.right] {
                    assert_eq!(channel[0], 0.);
                    assert_eq!(channel.last(), Some(&0.));
                }
            }
            for pair in takes.windows(2) {
                assert_ne!(&pair[0].left[..192], &pair[1].left[..192], "{:?}", cue.id);
            }
        }
    }

    #[test]
    fn variants_cycle_across_gain_changes_and_silence_does_not_consume_a_take() {
        let mut rotation = kit::Rotation::new();
        let id = audio::RANGED_SHOT;
        for (i, step) in [0, 4, 6, 10, 12, 19].into_iter().enumerate() {
            let variant = audio::sfx::volume_variant(id, step);
            assert_eq!(rotation.next(variant), (usize::from(id.get()), i % 3));
        }
        let mut mix = Mix::new(synth_bank(), 44_100);
        let mut dry = Mix::new(synth_bank(), 44_100);
        for gain in [255, 0] {
            let cue = if gain == 0 {
                id
            } else {
                audio::sfx::volume_variant(id, 20)
            };
            mix.apply(AudioCommand::Play { cue, gain }).unwrap();
        }
        for m in [&mut mix, &mut dry] {
            m.apply(AudioCommand::Play { cue: id, gain: 255 }).unwrap();
        }
        let mut a = [0; 4096];
        let mut b = [0; 4096];
        mix.render(&mut a, 2);
        for chunk in b.chunks_mut(318) {
            dry.render(chunk, 2);
        }
        assert_eq!(a, b);
    }
}
