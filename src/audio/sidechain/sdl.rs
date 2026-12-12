use super::pcm::Mix;
use mirui::audio::{AudioBank, AudioCommand, AudioOutputState, AudioSink};
use sdl2::audio::{AudioCallback, AudioDevice, AudioSpecDesired};

struct Callback(Mix, usize);

impl AudioCallback for Callback {
    type Channel = i16;

    fn callback(&mut self, samples: &mut [i16]) {
        self.0.render(samples, self.1);
    }
}

#[derive(Default)]
pub(crate) struct Output {
    device: Option<AudioDevice<Callback>>,
    state: AudioOutputState,
}

impl AudioSink for Output {
    type Error = String;

    fn start(&mut self, bank: &'static AudioBank) -> Result<(), String> {
        let audio = sdl2::init()?.audio()?;
        let spec = AudioSpecDesired {
            freq: Some(48_000),
            channels: Some(2),
            samples: Some(512),
        };
        self.device = Some(audio.open_playback(None, &spec, |actual| {
            Callback(
                Mix::new(bank, actual.freq.max(1) as u32),
                usize::from(actual.channels.max(1)),
            )
        })?);
        self.resume()
    }

    fn submit(&mut self, command: AudioCommand) -> Result<(), String> {
        let device = self.device.as_mut().ok_or("audio device unavailable")?;
        device
            .lock()
            .0
            .apply(command)
            .map_err(|e| format!("mixer: {e:?}"))
    }

    fn suspend(&mut self) {
        if let Some(device) = &self.device {
            device.pause();
        }
        self.state = AudioOutputState::Suspended;
    }

    fn resume(&mut self) -> Result<(), String> {
        self.device
            .as_ref()
            .ok_or("audio device unavailable")?
            .resume();
        self.state = AudioOutputState::Ready;
        Ok(())
    }

    fn stop(&mut self) {
        self.device = None;
        self.state = AudioOutputState::Stopped;
    }

    fn state(&self) -> AudioOutputState {
        self.state
    }
}
