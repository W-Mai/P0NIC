//! Player damage keys a separate effects bus. Music loops and the director's
//! sequenced tones bypass it. The cinematic master still controls all buses.
use mirui::audio::{AudioCommand, AudioCue, CueId};

mod kit;
mod voice;

#[cfg(all(
    feature = "mobile-audio",
    not(feature = "sdl-audio"),
    not(target_arch = "wasm32")
))]
pub(super) mod cpal_out;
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

fn voice_rate(cue: CueId) -> Option<f32> {
    // In hero cue order, from Allrounder to Garbage Collector.
    const RATES: [f32; 18] = [
        1.00, 0.89, 1.16, 1.08, 0.80, 1.05, 0.86, 1.13, 0.98, 0.94, 1.21, 0.91, 0.83, 1.03, 1.34,
        0.96, 1.10, 0.88,
    ];
    let id = cue.get();
    if id == super::PLAYER_HURT.get() {
        return Some(1.);
    }
    RATES
        .get(usize::from(id.checked_sub(super::HURT_ALLROUNDER.get())?))
        .copied()
}

fn effect_gain(gain: u8) -> f32 {
    f32::from(gain) / 255.
}

fn bus(cue: &AudioCue) -> Bus {
    if voice_rate(cue.id).is_some()
        || cue.id == super::SHIELD_HIT
        || cue.id == super::SHIELD_BREAK
    {
        Bus::Hurt
    } else if cue.score.looping && !super::is_achievement_cue(cue.id) {
        Bus::Music
    } else {
        Bus::Effects
    }
}

#[cfg(any(
    test,
    all(
        any(feature = "sdl-audio", feature = "mobile-audio"),
        not(target_arch = "wasm32")
    )
))]
mod pcm;

#[cfg(test)]
mod tests {
    use super::{Bus, bus, pcm::Mix};
    use crate::audio::{self, CueId, synth_bank};
    use mirui::audio::AudioCommand;

    fn play(mix: &mut Mix, cue: CueId, gain: u8) {
        mix.apply(AudioCommand::Play {
            cue,
            bus: mirui::audio::MixBus::SFX,
            gain,
            priority: mirui::audio::DEFAULT_VOICE_PRIORITY,
        })
        .unwrap();
    }

    #[test]
    fn all_hurt_cues_key_the_effects_bus() {
        for cue in synth_bank().cues() {
            let id = cue.id.get();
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
    fn voiced_damage_obeys_bus_gain_mute_and_stop_and_skips_shields() {
        use mirui::audio::MixBus;
        let mut mix = Mix::new(synth_bank(), 48_000);
        let mut samples = [0; 4800];
        let mut render = |cue, gain, command| {
            mix.apply(AudioCommand::StopAll).unwrap();
            mix.apply(AudioCommand::SetBusGain {
                bus: MixBus::VOICE,
                gain: u8::MAX,
            })
            .unwrap();
            play(&mut mix, cue, gain);
            mix.apply(command).unwrap();
            mix.render(&mut samples, 1);
            (samples.iter().map(|&x| f64::from(x).powi(2)).sum::<f64>() / samples.len() as f64)
                .sqrt()
        };
        let normal = AudioCommand::SetMasterGain(220);
        for hero in crate::data::CharacterId::ALL {
            let cue = audio::hero_hurt_base(hero);
            let full = render(cue, 255, normal);
            assert!(full > 3500., "{hero:?} voice too quiet: {full}");
            let half = render(
                cue,
                255,
                AudioCommand::SetBusGain {
                    bus: MixBus::VOICE,
                    gain: 128,
                },
            );
            assert!((0.48..0.52).contains(&(half / full)));
            assert_eq!(render(cue, 255, AudioCommand::Stop { cue }), 0.);
        }
        assert_eq!(
            render(audio::PLAYER_HURT, 255, AudioCommand::SetMasterGain(0)),
            0.
        );
        assert!(render(audio::PLAYER_HURT, 255, normal) > 3500.);
        assert_eq!(
            render(audio::PLAYER_HURT, 255, AudioCommand::SetMuted(true)),
            0.
        );
        for cue in [audio::SHIELD_HIT, audio::SHIELD_BREAK] {
            assert!(super::voice_rate(cue).is_none());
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
        use mirui::audio::MixBus;
        let mut mix = Mix::new(synth_bank(), 48_000);
        let mut dry = Mix::new(synth_bank(), 48_000);
        let mut key = Mix::new(synth_bank(), 48_000);
        play(&mut mix, audio::SHIELD_HIT, 0);
        mix.apply(AudioCommand::SetBusGain {
            bus: MixBus::VOICE,
            gain: 0,
        })
        .unwrap();
        play(&mut mix, audio::PLAYER_HURT, 255);
        mix.apply(AudioCommand::SetBusGain {
            bus: MixBus::VOICE,
            gain: u8::MAX,
        })
        .unwrap();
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
            play(m, audio::HURT_TANK, 153);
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
