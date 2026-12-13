//! A single Web Audio graph. Native AudioParam automation affects notes
//! already in flight and keeps running between animation frames.
use super::{ATTACK, AudioCommand, Bus, FLOOR, RELEASE, bus, voice, voice_gain, voice_rate};
use mirui::audio::{AudioBank, AudioOutputState, AudioSink, CueId, NoteEvent, Score, Waveform};
use wasm_bindgen::JsValue;
use web_sys::{
    AudioBuffer, AudioContext, AudioContextState, AudioScheduledSourceNode, GainNode,
    OscillatorType,
};

type Result<T = ()> = std::result::Result<T, JsValue>;
const MAX_NOTES: usize = 96;
const HURT_RESERVE: usize = 12; // shield shatter + hero on the same tick

struct Note {
    source: AudioScheduledSourceNode,
    cue: Option<CueId>,
    end: f64,
    bus: Bus,
}

struct Repeat {
    cue: CueId,
    score: &'static Score,
    gain: u8,
    bus: Bus,
    start: f64,
    next: usize,
}

struct Graph {
    ctx: AudioContext,
    master: GainNode,
    grunt: AudioBuffer,
    effects: GainNode,
    notes: Vec<Note>,
    loops: Vec<Repeat>,
}

impl Graph {
    fn new() -> Result<Self> {
        let ctx = AudioContext::new()?;
        let samples = voice::synthesize();
        let grunt = ctx.create_buffer(1, samples.len() as u32, voice::RATE as f32)?;
        grunt.copy_to_channel(&samples, 0)?;
        let master = ctx.create_gain()?;
        let effects = ctx.create_gain()?;
        effects.connect_with_audio_node(&master)?;
        let limiter = ctx.create_dynamics_compressor()?;
        limiter.threshold().set_value(-14.);
        limiter.knee().set_value(16.);
        limiter.ratio().set_value(6.);
        limiter.attack().set_value(0.004);
        limiter.release().set_value(0.18);
        master.connect_with_audio_node(&limiter)?;
        limiter.connect_with_audio_node(&ctx.destination())?;
        Ok(Self {
            ctx,
            grunt,
            master,
            effects,
            notes: Vec::with_capacity(MAX_NOTES),
            loops: Vec::with_capacity(8),
        })
    }

    fn note(
        &mut self,
        cue: Option<CueId>,
        bus: Bus,
        gain: u8,
        note: NoteEvent,
        start: f64,
        end: f64,
    ) -> Result {
        let limit = if bus == Bus::Hurt {
            MAX_NOTES
        } else {
            MAX_NOTES - HURT_RESERVE
        };
        if self.notes.len() >= limit || note.velocity == 0 || gain == 0 || end <= start {
            return Ok(());
        }
        let source = self.ctx.create_oscillator()?;
        source.set_type(match note.waveform {
            Waveform::Sine => OscillatorType::Sine,
            Waveform::Triangle => OscillatorType::Triangle,
            Waveform::Square => OscillatorType::Square,
            Waveform::Noise => OscillatorType::Sawtooth,
        });
        source
            .frequency()
            .set_value(440. * 2_f32.powf((f32::from(note.pitch) - 69.) / 12.));
        let voice = self.ctx.create_gain()?;
        let peak = 0.24 * f32::from(gain) * f32::from(note.velocity) / (255. * 255.);
        let level = voice.gain();
        level.set_value_at_time(0.0001, start)?;
        level.exponential_ramp_to_value_at_time(peak.max(0.0001), (start + 0.008).min(end))?;
        level.exponential_ramp_to_value_at_time(0.0001, end)?;
        source.connect_with_audio_node(&voice)?;
        voice.connect_with_audio_node(if bus == Bus::Effects {
            &self.effects
        } else {
            &self.master
        })?;
        source.start_with_when(start)?;
        source.stop_with_when(end + 0.01)?;
        self.notes.push(Note {
            source: source.into(),
            cue,
            end,
            bus,
        });
        Ok(())
    }

    fn key(&self, at: f64) -> Result {
        let until = self
            .notes
            .iter()
            .filter(|n| n.bus == Bus::Hurt)
            .map(|n| n.end)
            .fold(at, f64::max);
        let gain = self.effects.gain();
        // A second hit extends the hold without stacking attenuation or
        // interrupting an attack already underway.
        gain.cancel_scheduled_values(at)?;
        if until > at {
            gain.set_target_at_time(FLOOR, at, ATTACK)?;
        }
        gain.set_target_at_time(1., until, RELEASE)?;
        Ok(())
    }

    fn play(&mut self, sound: &'static super::AudioCue, gain: u8) -> Result {
        let cue = sound.id;
        let score = &sound.score;
        let bus = bus(sound);
        let start = self.ctx.current_time() + 0.015;
        if score.looping {
            if !self.loops.iter().any(|v| v.cue == cue) {
                self.loops.push(Repeat {
                    cue,
                    score,
                    gain,
                    bus,
                    start,
                    next: 0,
                });
                self.schedule()?;
            }
            return Ok(());
        }
        let tick = 1. / f64::from(score.ticks_per_second);
        let before = self.notes.len();
        let gain = if let Some(pitch) = voice_rate(cue) {
            let level = voice_gain(cue, gain);
            if level == 0. || before >= MAX_NOTES {
                return Ok(());
            }
            let source = self.ctx.create_buffer_source()?;
            source.set_buffer(Some(&self.grunt));
            source.playback_rate().set_value(pitch);
            let volume = self.ctx.create_gain()?;
            volume.gain().set_value(level * 0.40);
            source.connect_with_audio_node(&volume)?;
            volume.connect_with_audio_node(&self.master)?;
            source.start_with_when(start)?;
            self.notes.push(Note {
                source: source.into(),
                cue: Some(cue),
                end: start + self.grunt.duration() / f64::from(pitch),
                bus,
            });
            gain / 4
        } else {
            gain
        };
        for &note in score.notes {
            let at = start + f64::from(note.start_ticks) * tick;
            self.note(
                Some(cue),
                bus,
                gain,
                note,
                at,
                at + f64::from(note.duration_ticks) * tick,
            )?;
        }
        if bus == Bus::Hurt && self.notes.len() > before {
            self.key(start)?;
        }
        Ok(())
    }

    fn schedule(&mut self) -> Result {
        let now = self.ctx.current_time();
        self.notes.retain(|n| n.end + 0.01 > now);
        // Keep only the next fraction of a bar in Web Audio. A long score
        // must not consume the slots reserved for immediate feedback.
        for i in 0..self.loops.len() {
            loop {
                let v = &mut self.loops[i];
                let tick = 1. / f64::from(v.score.ticks_per_second);
                let period = f64::from(v.score.length_ticks) * tick;
                if now >= v.start + period {
                    v.start += ((now - v.start) / period).floor() * period;
                    v.next = 0;
                }
                let note = v.score.notes[v.next];
                let start = v.start + f64::from(note.start_ticks) * tick;
                if start > now + 0.35 {
                    break;
                }
                v.next += 1;
                if v.next == v.score.notes.len() {
                    v.next = 0;
                    v.start += period;
                }
                let (cue, bus, gain) = (v.cue, v.bus, v.gain);
                if start >= now - 0.01 {
                    self.note(
                        Some(cue),
                        bus,
                        gain,
                        note,
                        start,
                        start + f64::from(note.duration_ticks) * tick,
                    )?;
                }
            }
        }
        Ok(())
    }

    fn stop(&mut self, cue: Option<CueId>) -> Result {
        self.loops.retain(|v| cue.is_some() && Some(v.cue) != cue);
        let mut key_stopped = false;
        self.notes.retain(|n| {
            if cue.is_some() && n.cue != cue {
                return true;
            }
            key_stopped |= n.bus == Bus::Hurt;
            let _ = n.source.stop();
            false
        });
        if cue.is_none() {
            let now = self.ctx.current_time();
            self.effects
                .gain()
                .cancel_scheduled_values(now)?
                .set_value_at_time(1., now)?;
        } else if key_stopped {
            self.key(self.ctx.current_time())?;
        }
        Ok(())
    }
}

#[derive(Default)]
pub(crate) struct Output {
    graph: Option<Graph>,
    bank: Option<&'static AudioBank>,
    master: u8,
    muted: bool,
    state: AudioOutputState,
}

impl AudioSink for Output {
    type Error = JsValue;

    fn start(&mut self, bank: &'static AudioBank) -> Result {
        self.bank = Some(bank);
        self.master = 220;
        self.state = AudioOutputState::Locked;
        Ok(())
    }

    fn unlock(&mut self) -> Result {
        if self.graph.is_none() {
            self.graph = Some(Graph::new()?);
            self.submit(AudioCommand::SetMasterGain(self.master))?;
        }
        self.resume()
    }

    fn update(&mut self) -> Result {
        if self.state() == AudioOutputState::Ready
            && let Some(graph) = &mut self.graph
        {
            graph.schedule()?;
        }
        Ok(())
    }

    fn submit(&mut self, command: AudioCommand) -> Result {
        let graph = self.graph.as_mut().ok_or("audio locked")?;
        match command {
            AudioCommand::Play { cue, gain } => graph.play(
                self.bank.and_then(|b| b.cue(cue)).ok_or("unknown cue")?,
                gain,
            ),
            AudioCommand::Tone(tone) => {
                let at = graph.ctx.current_time() + 0.006 + f64::from(tone.delay_ms) / 1000.;
                graph.note(
                    None,
                    Bus::Music,
                    255,
                    NoteEvent::new(0, 1, tone.pitch, tone.gain, tone.waveform),
                    at,
                    at + f64::from(tone.duration_ms) / 1000.,
                )
            }
            AudioCommand::Stop { cue } => graph.stop(Some(cue)),
            AudioCommand::StopAll => graph.stop(None),
            AudioCommand::SetMasterGain(_) | AudioCommand::SetMuted(_) => {
                if let AudioCommand::SetMasterGain(gain) = command {
                    self.master = gain;
                }
                if let AudioCommand::SetMuted(muted) = command {
                    self.muted = muted;
                }
                graph.master.gain().set_value(if self.muted {
                    0.
                } else {
                    f32::from(self.master) / 255.
                });
                Ok(())
            }
        }
    }

    fn suspend(&mut self) {
        if let Some(graph) = &self.graph {
            let _ = graph.ctx.suspend();
        }
        self.state = AudioOutputState::Suspended;
    }

    fn resume(&mut self) -> Result {
        if let Some(graph) = &self.graph {
            drop(graph.ctx.resume()?);
        }
        self.state = AudioOutputState::Locked;
        Ok(())
    }

    fn stop(&mut self) {
        if let Some(graph) = self.graph.take() {
            let _ = graph.ctx.close();
        }
        self.state = AudioOutputState::Stopped;
    }

    fn state(&self) -> AudioOutputState {
        if self.state == AudioOutputState::Locked
            && self
                .graph
                .as_ref()
                .is_some_and(|g| g.ctx.state() == AudioContextState::Running)
        {
            AudioOutputState::Ready
        } else {
            self.state
        }
    }
}
