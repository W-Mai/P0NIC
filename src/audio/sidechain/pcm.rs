//! SDL consumes cached effects. Only interpolation and mixing run on the
//! device thread. Music continues through mirui's sequencer at device rate.
use super::{ATTACK, AudioCommand, Bus, CueId, FLOOR, RELEASE, bus, effect_gain, kit};
use crate::audio::{is_achievement_cue, sfx::SFX_CUES};
use mirui::audio::{AudioBank, AudioMixer, MIX_BUS_COUNT, MixBus, MixerError};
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
    // Check before advancing the take or combo. A second command for the
    // same first sample must not make the next audible kill skip a note.
    fn pending(&self, cue: CueId) -> bool {
        self.0.iter().flatten().any(|p| {
            (p.cue == cue && p.pos == 0.) || (is_achievement_cue(cue) && is_achievement_cue(p.cue))
        })
    }

    fn play(&mut self, v: Playback) {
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
    frames: u64,
    rate: u32,
    step: f64,
    master: u8,
    bus_gains: [u8; MIX_BUS_COUNT],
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
            frames: 0,
            rate,
            step: f64::from(kit::RATE) / f64::from(rate),
            master: 220,
            bus_gains: [u8::MAX; MIX_BUS_COUNT],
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
            AudioCommand::Play { cue, gain, .. } => {
                let sound = self.bank.cue(cue).ok_or(MixerError::UnknownCue(cue))?;
                let bus = bus(sound);
                if bus == Bus::Music {
                    return self.music.apply(command);
                }
                let bus_level = if bus == Bus::Hurt {
                    self.bus_gains[MixBus::VOICE.index()]
                } else {
                    self.bus_gains[MixBus::SFX.index()]
                };
                let gain = effect_gain(gain);
                if gain > 0. && bus_level > 0 {
                    let pending = if bus == Bus::Hurt {
                        self.hurt.pending(cue)
                    } else {
                        self.effects.pending(cue)
                    };
                    if pending {
                        return Ok(());
                    }
                    let now_ms = self.frames * 1000 / u64::from(self.rate);
                    let (id, take, trim) = self.rotation.next(cue, now_ms);
                    let v = Playback {
                        cue,
                        clip: &KIT[id][take],
                        pos: 0.,
                        gain: gain * trim,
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
            AudioCommand::StopBus { bus } => {
                if bus == MixBus::SFX {
                    self.effects.stop(None);
                } else if bus == MixBus::VOICE {
                    self.hurt.stop(None);
                    self.gain = 1.;
                    self.hold = 0;
                }
            }
            AudioCommand::StopAll => {
                self.rotation = kit::Rotation::new();
                self.effects.stop(None);
                self.hurt.stop(None);
            }
            AudioCommand::SetMasterGain(gain) => self.master = gain,
            AudioCommand::SetBusGain { bus, gain } => {
                self.bus_gains[bus.index()] = gain;
            }
            AudioCommand::SetMuted(muted) => self.muted = muted,
            AudioCommand::Tone { .. }
            | AudioCommand::SetCueGain { .. }
            | AudioCommand::SetDucking(_)
            | AudioCommand::ClearDucking { .. } => {}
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
        self.frames += output.len().div_ceil(channels) as u64;
        let mut music = [0; BLOCK];
        let master = if self.muted {
            0.
        } else {
            f32::from(self.master) * (32767. / 255.)
        };
        let sfx_bus = f32::from(self.bus_gains[MixBus::SFX.index()]) / 255.;
        let voice_bus = f32::from(self.bus_gains[MixBus::VOICE.index()]) / 255.;
        for chunk in output.chunks_mut(BLOCK * channels) {
            let n = chunk.len().div_ceil(channels);
            let mut effects = [[0.; 2]; BLOCK];
            let mut hurt = [[0.; 2]; BLOCK];
            self.music.render_mono(&mut music[..n]);
            self.effects.mix(&mut effects[..n], self.step);
            self.hurt.mix(&mut hurt[..n], self.step);
            for (i, frame) in chunk.chunks_mut(channels).enumerate() {
                if master > 0. && voice_bus > 0. && hurt[i] != [0.; 2] {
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
                    f32::from(music[i])
                        + master
                            * (voice_bus * hurt[i][ch] + sfx_bus * self.gain * effects[i][ch])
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
    fn takes_cycle_across_gain_changes_and_silence_does_not_consume_a_take() {
        let mut rotation = kit::Rotation::new();
        let id = audio::RANGED_SHOT;
        for i in 0..6 {
            assert_eq!(rotation.next(id, 0), (usize::from(id.get()), i % 3, 1.));
        }
        let mut mix = Mix::new(synth_bank(), 44_100);
        let mut dry = Mix::new(synth_bank(), 44_100);
        // Zero cue gain and zero SFX bus gain must both skip advancing the take.
        mix.apply(AudioCommand::Play {
            cue: id,
            bus: MixBus::SFX,
            gain: 0,
            priority: mirui::audio::DEFAULT_VOICE_PRIORITY,
        })
        .unwrap();
        mix.apply(AudioCommand::SetBusGain {
            bus: MixBus::SFX,
            gain: 0,
        })
        .unwrap();
        mix.apply(AudioCommand::play(id)).unwrap();
        mix.apply(AudioCommand::SetBusGain {
            bus: MixBus::SFX,
            gain: u8::MAX,
        })
        .unwrap();
        for m in [&mut mix, &mut dry] {
            m.apply(AudioCommand::play(id)).unwrap();
        }
        let mut a = [0; 4096];
        let mut b = [0; 4096];
        mix.render(&mut a, 2);
        for chunk in b.chunks_mut(318) {
            dry.render(chunk, 2);
        }
        assert_eq!(a, b);
    }

    #[test]
    fn kill_timing_uses_device_frames_and_only_counts_played_attacks() {
        let cue = audio::ENEMY_DEATH;
        let bank = &KIT[usize::from(cue.get())];
        for (rate, channels) in [(22_050, 1), (44_100, 2), (48_000, 2)] {
            let mut m = Mix::new(synth_bank(), rate);
            let play = AudioCommand::play(cue);
            let attack = |m: &mut Mix, expected| {
                m.apply(play).unwrap();
                let v = m.effects.0[0].as_ref().unwrap();
                assert!(std::ptr::eq(v.clip, &bank[expected]));
            };
            let gap = |m: &mut Mix, ms: u32| {
                let mut out = vec![0; (ms * rate / 1000) as usize * channels];
                for block in out.chunks_mut(137 * channels) {
                    m.render(block, channels);
                }
            };
            attack(&mut m, 0);
            m.apply(play).unwrap();
            gap(&mut m, 600);
            m.apply(AudioCommand::Play {
                cue,
                bus: MixBus::SFX,
                gain: 0,
                priority: mirui::audio::DEFAULT_VOICE_PRIORITY,
            })
            .unwrap();
            m.apply(AudioCommand::SetBusGain {
                bus: MixBus::SFX,
                gain: 0,
            })
            .unwrap();
            m.apply(play).unwrap();
            m.apply(AudioCommand::SetBusGain {
                bus: MixBus::SFX,
                gain: u8::MAX,
            })
            .unwrap();
            gap(&mut m, 490);
            attack(&mut m, 1);
            gap(&mut m, 1100);
            attack(&mut m, 0);
            gap(&mut m, 500);
            m.apply(AudioCommand::StopAll).unwrap();
            attack(&mut m, 0);
        }
    }
}
