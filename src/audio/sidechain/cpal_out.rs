//! Cross-platform mobile audio sink powered by `cpal` (CoreAudio on iOS,
//! AAudio on Android). Reuses P0NIC's exact stereo PCM synthesizer and
//! sidechain ducking mixer (`super::pcm::Mix`) so mobile audio matches desktop
//! and Web Audio note for note.

use std::sync::{Arc, Mutex};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, Stream, StreamConfig};
use mirui::audio::{AudioBank, AudioCommand, AudioOutputState, AudioSink};

use super::pcm::Mix;

#[derive(Default)]
pub(crate) struct Output {
    stream: Option<Stream>,
    mix: Option<Arc<Mutex<Mix>>>,
    state: AudioOutputState,
}

impl AudioSink for Output {
    type Error = String;

    fn start(&mut self, bank: &'static AudioBank) -> Result<(), String> {
        let host = cpal::default_host();
        let device = host
            .default_output_device()
            .ok_or_else(|| "no default audio output device".to_string())?;
        let supported = device
            .default_output_config()
            .map_err(|e| format!("default output config: {e}"))?;
        let sample_format = supported.sample_format();
        let config: StreamConfig = supported.into();
        let channels = usize::from(config.channels.max(1));
        let rate = config.sample_rate.max(1);
        let mix = Arc::new(Mutex::new(Mix::new(bank, rate)));
        let err_fn = |err| {
            mirui::warn!("p0nic mobile audio stream error: {err}");
        };

        let stream = match sample_format {
            SampleFormat::I16 => {
                let mix = Arc::clone(&mix);
                device.build_output_stream(
                    config,
                    move |out: &mut [i16], _| {
                        if let Ok(mut guard) = mix.lock() {
                            guard.render(out, channels);
                        } else {
                            out.fill(0);
                        }
                    },
                    err_fn,
                    None,
                )
            }
            SampleFormat::F32 => {
                let mix = Arc::clone(&mix);
                let mut scratch = Vec::<i16>::with_capacity(2048);
                device.build_output_stream(
                    config,
                    move |out: &mut [f32], _| {
                        scratch.resize(out.len(), 0);
                        if let Ok(mut guard) = mix.lock() {
                            guard.render(&mut scratch, channels);
                        } else {
                            scratch.fill(0);
                        }
                        const INV: f32 = 1.0 / 32_768.0;
                        for (dst, &src) in out.iter_mut().zip(scratch.iter()) {
                            *dst = f32::from(src) * INV;
                        }
                    },
                    err_fn,
                    None,
                )
            }
            SampleFormat::U16 => {
                let mix = Arc::clone(&mix);
                let mut scratch = Vec::<i16>::with_capacity(2048);
                device.build_output_stream(
                    config,
                    move |out: &mut [u16], _| {
                        scratch.resize(out.len(), 0);
                        if let Ok(mut guard) = mix.lock() {
                            guard.render(&mut scratch, channels);
                        } else {
                            scratch.fill(0);
                        }
                        for (dst, &src) in out.iter_mut().zip(scratch.iter()) {
                            *dst = (i32::from(src) + 32_768) as u16;
                        }
                    },
                    err_fn,
                    None,
                )
            }
            other => {
                return Err(format!("unsupported mobile audio sample format: {other:?}"));
            }
        }
        .map_err(|e| format!("build output stream: {e}"))?;

        self.mix = Some(mix);
        self.stream = Some(stream);
        self.resume()
    }

    fn submit(&mut self, command: AudioCommand) -> Result<(), String> {
        let mix = self.mix.as_ref().ok_or("audio mixer unavailable")?;
        let mut guard = mix
            .lock()
            .map_err(|_| "audio mixer lock poisoned".to_string())?;
        guard.apply(command).map_err(|e| format!("mixer: {e:?}"))
    }

    fn suspend(&mut self) {
        if let Some(stream) = &self.stream {
            let _ = stream.pause();
        }
        self.state = AudioOutputState::Suspended;
    }

    fn resume(&mut self) -> Result<(), String> {
        let stream = self.stream.as_ref().ok_or("audio stream unavailable")?;
        stream
            .play()
            .map_err(|e| format!("play audio stream: {e}"))?;
        self.state = AudioOutputState::Ready;
        Ok(())
    }

    fn stop(&mut self) {
        self.stream = None;
        self.mix = None;
        self.state = AudioOutputState::Stopped;
    }

    fn state(&self) -> AudioOutputState {
        self.state
    }
}
