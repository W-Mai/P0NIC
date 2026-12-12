//! Player damage keys a separate effects bus. Music loops and the director's
//! sequenced tones bypass it. The cinematic master still controls all buses.
use mirui::audio::{AudioCommand, AudioCue};

#[cfg(all(feature = "sdl-audio", not(target_arch = "wasm32")))]
pub(super) mod sdl;
#[cfg(target_arch = "wasm32")]
pub(super) mod web;

// Time constants in seconds. Reach 95% of the gain change in 4 ms / 135 ms.
const ATTACK: f64 = 0.0013;
const RELEASE: f64 = 0.045;
const FLOOR: f32 = 0.316; // -10 dB

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Bus {
    Music,
    Effects,
    Hurt,
}

fn bus(cue: &AudioCue) -> Bus {
    // Each SFX volume step adds 256 to the original id.
    let id = cue.id.get() % 256;
    if id == super::PLAYER_HURT.get()
        || (super::HURT_ALLROUNDER.get()..=super::HURT_GARBAGE_COLLECTOR.get()).contains(&id)
        || id == super::SHIELD_HIT.get()
        || id == super::SHIELD_BREAK.get()
    {
        Bus::Hurt
    } else if cue.score.looping && !super::is_achievement_cue(cue.id) {
        Bus::Music
    } else {
        Bus::Effects
    }
}

#[cfg(any(test, all(feature = "sdl-audio", not(target_arch = "wasm32"))))]
mod pcm {
    use super::*;
    use mirui::audio::{AudioBank, AudioMixer, MixerError};

    pub(super) struct Mix {
        bank: &'static AudioBank,
        music: AudioMixer<8>,
        effects: AudioMixer<5>,
        hurt: AudioMixer<2>,
        gain: f32,
        attack: f32,
        release: f32,
        hold: u32,
        hold_samples: u32,
    }

    impl Mix {
        pub(super) fn new(bank: &'static AudioBank, rate: u32) -> Self {
            let coefficient = |time: f64| (1.0 - (-1.0 / (f64::from(rate) * time)).exp()) as f32;
            Self {
                bank,
                music: AudioMixer::new(bank, rate).expect("positive sample rate"),
                effects: AudioMixer::new(bank, rate).expect("positive sample rate"),
                hurt: AudioMixer::new(bank, rate).expect("positive sample rate"),
                gain: 1.0,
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
                    if gain == 0 || !sound.score.notes.iter().any(|n| n.velocity != 0) {
                        return Ok(());
                    }
                    match bus(sound) {
                        Bus::Music => self.music.apply(command),
                        Bus::Effects => self.effects.apply(command),
                        Bus::Hurt => self.hurt.apply(command),
                    }
                }
                AudioCommand::Tone(_) => self.music.apply(command),
                _ => {
                    if matches!(
                        command,
                        AudioCommand::StopAll | AudioCommand::SetMuted(true)
                    ) {
                        self.gain = 1.0;
                        self.hold = 0;
                    }
                    self.music.apply(command)?;
                    self.effects.apply(command)?;
                    self.hurt.apply(command)
                }
            }
        }

        // Downstream of the synth, so existing tails and new voices are
        // attenuated together. Fixed scratch space for any device block size.
        pub(super) fn render(&mut self, output: &mut [i16], channels: usize) {
            const BLOCK: usize = 256;
            let mut music = [0; BLOCK];
            let mut effects = [0; BLOCK];
            let mut hurt = [0; BLOCK];
            for chunk in output.chunks_mut(BLOCK * channels) {
                let n = chunk.len().div_ceil(channels);
                self.music.render_mono(&mut music[..n]);
                self.effects.render_mono(&mut effects[..n]);
                self.hurt.render_mono(&mut hurt[..n]);
                for (i, frame) in chunk.chunks_mut(channels).enumerate() {
                    // Bridge zero crossings and the tiny gaps between notes.
                    if hurt[i] != 0 {
                        self.hold = self.hold_samples;
                    }
                    if self.hold > 0 {
                        self.hold -= 1;
                        self.gain += (FLOOR - self.gain) * self.attack;
                    } else if self.gain < 1.0 {
                        self.gain += (1.0 - self.gain) * self.release;
                        if self.gain > 0.9999 {
                            self.gain = 1.0;
                        }
                    }
                    let bed = (f32::from(effects[i]) * self.gain).round() as i32;
                    let sum = i32::from(music[i]) + i32::from(hurt[i]) + bed;
                    // Soft knee for coincident peaks across the three buses.
                    let excess = (sum.abs() - 24_000).max(0);
                    let limited = sum - sum.signum() * (excess * 3 / 4);
                    frame.fill(limited.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Bus, bus, pcm::Mix};
    use crate::audio::{self, CueId, synth_bank};
    use mirui::audio::AudioCommand;

    fn play(mix: &mut Mix, cue: CueId, gain: u8) {
        mix.apply(AudioCommand::Play { cue, gain }).unwrap();
    }

    #[test]
    fn all_hurt_variants_key_the_effects_bus() {
        for cue in synth_bank().cues() {
            let id = cue.id.get() % 256;
            let expected = match id {
                12 | 82..=99 | 244 | 245 => Bus::Hurt,
                62 => Bus::Effects,
                _ if cue.score.looping => Bus::Music,
                _ => Bus::Effects,
            };
            assert_eq!(bus(cue), expected, "{id}");
        }
    }

    #[test]
    fn existing_tails_and_new_effects_duck_but_music_and_hurt_bypass() {
        for rate in [22_050, 48_000] {
            let mut mix = Mix::new(synth_bank(), rate);
            let mut bed = Mix::new(synth_bank(), rate);
            let mut lead = Mix::new(synth_bank(), rate);
            for m in [&mut mix, &mut bed] {
                play(m, audio::VICTORY, 90);
            }
            for m in [&mut mix, &mut lead] {
                play(m, audio::BATTLE_BASS, 80);
            }
            let render = |ms: u32| vec![0i16; (ms * rate / 1000) as usize];
            for m in [&mut mix, &mut lead, &mut bed] {
                m.render(&mut render(50), 1);
            }
            for m in [&mut mix, &mut lead] {
                play(m, audio::HURT_ALLROUNDER, 255);
            }
            for m in [&mut mix, &mut lead, &mut bed] {
                m.render(&mut render(30), 1);
            }
            for m in [&mut mix, &mut bed] {
                play(m, audio::RANGED_SHOT, 130);
            }
            let mut total = render(590);
            let mut other = render(590);
            let mut direct = render(590);
            mix.render(&mut total, 1);
            bed.render(&mut other, 1);
            lead.render(&mut direct, 1);
            // Subtract the actual music and hurt PCM to isolate sidechain gain.
            let ratio = |start: u32, end: u32| {
                let mut original = 0.;
                let mut reduced = 0.;
                for i in (start * rate / 1000) as usize..(end * rate / 1000) as usize {
                    original += f64::from(other[i]).powi(2);
                    reduced += (f64::from(total[i]) - f64::from(direct[i])).powi(2);
                }
                (reduced / original).sqrt()
            };
            assert!((0.31..0.32).contains(&ratio(0, 145)));
            assert!((0.45..0.90).contains(&ratio(195, 225)));
            assert!(ratio(480, 580) > 0.998);
        }
    }

    #[test]
    fn overlapping_keys_hold_once_and_silent_cues_do_not_key() {
        let mut mix = Mix::new(synth_bank(), 48_000);
        let mut dry = Mix::new(synth_bank(), 48_000);
        let mut key = Mix::new(synth_bank(), 48_000);
        play(&mut mix, audio::SHIELD_HIT, 0);
        play(
            &mut mix,
            audio::sfx::volume_variant(audio::PLAYER_HURT, 20),
            255,
        );
        for m in [&mut mix, &mut dry] {
            play(m, audio::PLAYER_DEATH, 100);
        }
        let mut actual = [0; 4800];
        let mut expected = [0; 4800];
        mix.render(&mut actual, 1);
        dry.render(&mut expected, 1);
        assert_eq!(actual, expected);
        for m in [&mut mix, &mut key] {
            play(m, audio::SHIELD_BREAK, 255);
            play(m, audio::sfx::volume_variant(audio::HURT_TANK, 8), 255);
        }
        let mut direct = [0; 4800];
        for _ in 0..3 {
            mix.render(&mut actual, 1);
            dry.render(&mut expected, 1);
            key.render(&mut direct, 1);
        }
        for i in 0..3600 {
            let residual = f32::from(actual[i]) - f32::from(direct[i]);
            assert!((residual - f32::from(expected[i]) * 0.316).abs() < 2.);
        }
        mix.apply(AudioCommand::StopAll).unwrap();
        mix.render(&mut actual, 2);
        assert!(actual.iter().all(|&s| s == 0));
        play(&mut mix, audio::RANGED_SHOT, 255);
        mix.render(&mut actual, 2);
        let mut fresh = Mix::new(synth_bank(), 48_000);
        play(&mut fresh, audio::RANGED_SHOT, 255);
        fresh.render(&mut expected, 2);
        assert_eq!(actual, expected);
    }
}
