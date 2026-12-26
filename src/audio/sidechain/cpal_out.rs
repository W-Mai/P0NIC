//! Cross-platform mobile audio sink powered by `cpal` (CoreAudio on iOS,
//! AAudio on Android). Reuses P0NIC's exact stereo PCM synthesizer and
//! sidechain ducking mixer (`super::pcm::Mix`) so mobile audio matches desktop
//! and Web Audio note for note.
//!
//! Real-time callback guarantees:
//! - Never blocks on mutex contention (`try_lock()` outputs silence on contention).
//! - Never allocates or resizes buffers in the audio callback (fixed pre-allocated
//!   chunked scratch buffer handles arbitrarily large OS callback buffers).
//! - Device disconnects / stream errors flag an atomic reconnect bit that the
//!   main thread drains in [`AudioSink::update`] to rebuild the output stream.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, Stream, StreamConfig};
use mirui::audio::{AudioBank, AudioCommand, AudioOutputState, AudioSink, MIX_BUS_COUNT, MixBus};

use super::pcm::Mix;

/// Pre-allocated PCM scratch chunk capacity (in interleaved samples).
const SCRATCH_CAPACITY: usize = 2048;
/// Frames to wait between reconnect retries when no output device is ready yet.
const RECONNECT_BACKOFF_FRAMES: u8 = 30;

pub(crate) struct Output {
    bank: Option<&'static AudioBank>,
    stream: Option<Stream>,
    mix: Option<Arc<Mutex<Mix>>>,
    rate: u32,
    master: u8,
    bus_gains: [u8; MIX_BUS_COUNT],
    muted: bool,
    reconnect_needed: Arc<AtomicBool>,
    reconnect_cooldown: u8,
    state: AudioOutputState,
}

impl Default for Output {
    fn default() -> Self {
        Self {
            bank: None,
            stream: None,
            mix: None,
            rate: 0,
            master: 220,
            bus_gains: [u8::MAX; MIX_BUS_COUNT],
            muted: false,
            reconnect_needed: Arc::new(AtomicBool::new(false)),
            reconnect_cooldown: 0,
            state: AudioOutputState::default(),
        }
    }
}

impl Output {
    fn open_stream(&mut self, bank: &'static AudioBank) -> Result<(), String> {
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

        let mix = if let Some(existing) = &self.mix
            && self.rate == rate
        {
            Arc::clone(existing)
        } else {
            let mut fresh = Mix::new(bank, rate);
            let _ = fresh.apply(AudioCommand::SetMasterGain(self.master));
            let _ = fresh.apply(AudioCommand::SetMuted(self.muted));
            for bus in [MixBus::MUSIC, MixBus::SFX, MixBus::VOICE] {
                let _ = fresh.apply(AudioCommand::SetBusGain {
                    bus,
                    gain: self.bus_gains[bus.index()],
                });
            }
            Arc::new(Mutex::new(fresh))
        };

        let reconnect = Arc::clone(&self.reconnect_needed);
        let err_fn = move |err| {
            mirui::warn!("p0nic mobile audio stream error (scheduling reconnect): {err}");
            reconnect.store(true, Ordering::Release);
        };

        let chunk_len = (SCRATCH_CAPACITY / channels).max(1) * channels;
        let stream = match sample_format {
            SampleFormat::I16 => {
                let mix = Arc::clone(&mix);
                device.build_output_stream(
                    config,
                    move |out: &mut [i16], _| {
                        if let Ok(mut guard) = mix.try_lock() {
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
                let mut scratch = vec![0i16; chunk_len];
                device.build_output_stream(
                    config,
                    move |out: &mut [f32], _| {
                        const INV: f32 = 1.0 / 32_768.0;
                        if let Ok(mut guard) = mix.try_lock() {
                            for chunk in out.chunks_mut(chunk_len) {
                                let buf = &mut scratch[..chunk.len()];
                                guard.render(buf, channels);
                                for (dst, &src) in chunk.iter_mut().zip(buf.iter()) {
                                    *dst = f32::from(src) * INV;
                                }
                            }
                        } else {
                            out.fill(0.0);
                        }
                    },
                    err_fn,
                    None,
                )
            }
            SampleFormat::U16 => {
                let mix = Arc::clone(&mix);
                let mut scratch = vec![0i16; chunk_len];
                device.build_output_stream(
                    config,
                    move |out: &mut [u16], _| {
                        if let Ok(mut guard) = mix.try_lock() {
                            for chunk in out.chunks_mut(chunk_len) {
                                let buf = &mut scratch[..chunk.len()];
                                guard.render(buf, channels);
                                for (dst, &src) in chunk.iter_mut().zip(buf.iter()) {
                                    *dst = (i32::from(src) + 32_768) as u16;
                                }
                            }
                        } else {
                            out.fill(32_768);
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

        self.rate = rate;
        self.mix = Some(mix);
        self.stream = Some(stream);
        self.reconnect_needed.store(false, Ordering::Release);
        self.reconnect_cooldown = 0;
        Ok(())
    }
}

impl AudioSink for Output {
    type Error = String;

    fn start(&mut self, bank: &'static AudioBank) -> Result<(), String> {
        self.bank = Some(bank);
        self.open_stream(bank)?;
        self.resume()
    }

    fn update(&mut self) -> Result<(), String> {
        if !self.reconnect_needed.load(Ordering::Acquire)
            || matches!(
                self.state,
                AudioOutputState::Suspended | AudioOutputState::Stopped
            )
        {
            return Ok(());
        }
        if self.reconnect_cooldown > 0 {
            self.reconnect_cooldown -= 1;
            return Ok(());
        }
        let Some(bank) = self.bank else {
            return Ok(());
        };
        // Drop the broken stream before querying the new default output device
        // (e.g. after headphone/Bluetooth unplug or replug).
        self.stream = None;
        self.reconnect_needed.store(false, Ordering::Release);
        match self.open_stream(bank).and_then(|()| self.resume()) {
            Ok(()) => {
                mirui::warn!("p0nic mobile audio stream reconnected");
            }
            Err(err) => {
                mirui::warn!("p0nic mobile audio reconnect deferred: {err}");
                self.reconnect_needed.store(true, Ordering::Release);
                self.reconnect_cooldown = RECONNECT_BACKOFF_FRAMES;
            }
        }
        Ok(())
    }

    fn submit(&mut self, command: AudioCommand) -> Result<(), String> {
        match command {
            AudioCommand::SetMasterGain(gain) => self.master = gain,
            AudioCommand::SetMuted(muted) => self.muted = muted,
            AudioCommand::SetBusGain { bus, gain } => self.bus_gains[bus.index()] = gain,
            _ => {}
        }
        let Some(mix) = self.mix.as_ref() else {
            return Ok(());
        };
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
        if self.stream.is_none()
            && let Some(bank) = self.bank
        {
            self.open_stream(bank)?;
        }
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
        self.reconnect_needed.store(false, Ordering::Release);
        self.state = AudioOutputState::Stopped;
    }

    fn state(&self) -> AudioOutputState {
        self.state
    }
}
