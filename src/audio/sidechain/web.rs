//! A single Web Audio graph. Native AudioParam automation affects notes
//! already in flight and keeps running between animation frames.
use super::{ATTACK, AudioCommand, Bus, FLOOR, RELEASE, bus, effect_gain, kit};
use mirui::audio::{
    AudioBank, AudioOutputState, AudioSink, CueId, MIX_BUS_COUNT, MixBus, NoteEvent, Score,
    Waveform,
};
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
    start: f64,
    end: f64,
    bus: Bus,
}

struct Repeat {
    cue: CueId,
    score: &'static Score,
    gain: u8,
    start: f64,
    next: usize,
}

struct Graph {
    ctx: AudioContext,
    master: GainNode,
    music_bus: GainNode,
    sfx_bus: GainNode,
    voice_bus: GainNode,
    noise: AudioBuffer,
    clips: [Vec<AudioBuffer>; 256],
    rotation: kit::Rotation,
    effects: GainNode,
    notes: Vec<Note>,
    loops: Vec<Repeat>,
}

impl Graph {
    fn new() -> Result<Self> {
        let ctx = AudioContext::new()?;
        let samples = kit::noise();
        let noise = ctx.create_buffer(1, samples.len() as u32, kit::RATE as f32)?;
        noise.copy_to_channel(&samples, 0)?;
        let master = ctx.create_gain()?;
        let music_bus = ctx.create_gain()?;
        let sfx_bus = ctx.create_gain()?;
        let voice_bus = ctx.create_gain()?;
        let effects = ctx.create_gain()?;
        music_bus.connect_with_audio_node(&master)?;
        effects.connect_with_audio_node(&sfx_bus)?;
        sfx_bus.connect_with_audio_node(&master)?;
        voice_bus.connect_with_audio_node(&master)?;
        let limiter = ctx.create_dynamics_compressor()?;
        limiter.threshold().set_value(-6.);
        limiter.knee().set_value(6.);
        limiter.ratio().set_value(6.);
        limiter.attack().set_value(0.002);
        limiter.release().set_value(0.1);
        master.connect_with_audio_node(&limiter)?;
        limiter.connect_with_audio_node(&ctx.destination())?;
        Ok(Self {
            ctx,
            noise,
            clips: std::array::from_fn(|_| Vec::new()),
            rotation: kit::Rotation::new(),
            master,
            music_bus,
            sfx_bus,
            voice_bus,
            effects,
            notes: Vec::with_capacity(MAX_NOTES),
            loops: Vec::with_capacity(8),
        })
    }

    fn set_bus_gain(&self, bus: MixBus, gain: u8) {
        let level = f32::from(gain) / 255.;
        if bus == MixBus::MUSIC {
            self.music_bus.gain().set_value(level);
        } else if bus == MixBus::SFX {
            self.sfx_bus.gain().set_value(level);
        } else if bus == MixBus::VOICE {
            self.voice_bus.gain().set_value(level);
        }
    }

    fn note(
        &mut self,
        cue: Option<CueId>,
        gain: u8,
        note: NoteEvent,
        start: f64,
        end: f64,
    ) -> Result {
        if self.notes.len() >= MAX_NOTES - HURT_RESERVE
            || note.velocity == 0
            || gain == 0
            || end <= start
        {
            return Ok(());
        }
        // The remaining scheduled notes are music. A sawtooth gives every
        // hi-hat a pitch; let the envelope gate real noise instead.
        let source: AudioScheduledSourceNode = if note.waveform == Waveform::Noise {
            let source = self.ctx.create_buffer_source()?;
            source.set_buffer(Some(&self.noise));
            source.set_loop(true);
            source.into()
        } else {
            let source = self.ctx.create_oscillator()?;
            source.set_type(match note.waveform {
                Waveform::Triangle => OscillatorType::Triangle,
                Waveform::Square => OscillatorType::Square,
                _ => OscillatorType::Sine,
            });
            source
                .frequency()
                .set_value(440. * 2_f32.powf((f32::from(note.pitch) - 69.) / 12.));
            source.into()
        };
        let voice = self.ctx.create_gain()?;
        let peak = f32::from(gain) * f32::from(note.velocity) / (255. * 255.);
        let level = voice.gain();
        let half = (end - start) * 0.5;
        level.set_value_at_time(0., start)?;
        // Match mirui's sustained stems and separately articulated director
        // tones. Exponentially fading every stem drowned them under the hits.
        if cue.is_some() {
            level.linear_ramp_to_value_at_time(peak, start + 0.005_f64.min(half))?;
            level.set_value_at_time(peak, end - 0.025_f64.min(half))?;
        } else {
            level.linear_ramp_to_value_at_time(peak * 0.2, start + 0.008_f64.min(half))?;
            level.linear_ramp_to_value_at_time(peak * 0.05, start + half)?;
        }
        level.linear_ramp_to_value_at_time(0., end)?;
        source.connect_with_audio_node(&voice)?;
        voice.connect_with_audio_node(&self.music_bus)?;
        source.start_with_when(start)?;
        source.stop_with_when(end + 0.01)?;
        self.notes.push(Note {
            source,
            cue,
            start,
            end,
            bus: Bus::Music,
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

    fn play(
        &mut self,
        sound: &'static super::AudioCue,
        gain: u8,
        bus_gains: &[u8; MIX_BUS_COUNT],
    ) -> Result {
        let cue = sound.id;
        let score = &sound.score;
        let bus = bus(sound);
        if bus == Bus::Music {
            if !self.loops.iter().any(|v| v.cue == cue) {
                self.loops.push(Repeat {
                    cue,
                    score,
                    gain,
                    start: self.ctx.current_time() + 0.015,
                    next: 0,
                });
                self.schedule()?;
            }
            return Ok(());
        }
        let bus_level = if bus == Bus::Hurt {
            bus_gains[MixBus::VOICE.index()]
        } else {
            bus_gains[MixBus::SFX.index()]
        };
        let gain = effect_gain(gain);
        let limit = if bus == Bus::Hurt {
            MAX_NOTES
        } else {
            MAX_NOTES - HURT_RESERVE
        };
        if gain <= 0. || bus_level == 0 || self.notes.len() >= limit {
            return Ok(());
        }

        // Unlock can drain several frames in one audio quantum. Suppress
        // an identical pending attack, never a new key after playback starts.
        let now = self.ctx.current_time();
        if self.notes.iter().any(|n| {
            (n.cue == Some(cue) && n.start >= now)
                || (score.looping
                    && n.cue.is_some_and(crate::audio::is_achievement_cue)
                    && n.end > now)
        }) {
            return Ok(());
        }

        // Cache on first use. Don't make mobile audio unlock wait for all
        // characters, boss sequences and victory music to be rendered.
        let (id, take, trim) = self.rotation.next(cue, (now * 1000.) as u64);
        let bank = &mut self.clips[id];
        while bank.len() <= take {
            let base = crate::audio::sfx::find_cue(CueId::new(id as u16));
            let clip = kit::render(&base, bank.len());
            let buffer = self
                .ctx
                .create_buffer(2, clip.left.len() as u32, kit::RATE as f32)?;
            buffer.copy_to_channel(&clip.left, 0)?;
            buffer.copy_to_channel(&clip.right, 1)?;
            bank.push(buffer);
        }
        let buffer = &bank[take];
        let source = self.ctx.create_buffer_source()?;
        source.set_buffer(Some(buffer));
        let volume = self.ctx.create_gain()?;
        volume.gain().set_value(gain * trim);
        source.connect_with_audio_node(&volume)?;
        volume.connect_with_audio_node(if bus == Bus::Hurt {
            &self.voice_bus
        } else {
            &self.effects
        })?;
        let start = self.ctx.current_time() + 0.006;
        source.start_with_when(start)?;
        self.notes.push(Note {
            source: source.into(),
            cue: Some(cue),
            start,
            end: start + buffer.duration(),
            bus,
        });
        if bus == Bus::Hurt {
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
                let (cue, gain) = (v.cue, v.gain);
                if start >= now - 0.01 {
                    self.note(
                        Some(cue),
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
            self.rotation = kit::Rotation::new();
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
    fn stop_bus(&mut self, target: MixBus) -> Result {
        let match_bus = if target == MixBus::MUSIC {
            self.loops.clear();
            Bus::Music
        } else if target == MixBus::VOICE {
            Bus::Hurt
        } else if target == MixBus::SFX {
            Bus::Effects
        } else {
            return Ok(());
        };
        let mut key_stopped = false;
        self.notes.retain(|n| {
            if n.bus != match_bus {
                return true;
            }
            key_stopped |= n.bus == Bus::Hurt;
            let _ = n.source.stop();
            false
        });
        if key_stopped {
            self.key(self.ctx.current_time())?;
        }
        Ok(())
    }
}

pub(crate) struct Output {
    graph: Option<Graph>,
    bank: Option<&'static AudioBank>,
    master: u8,
    bus_gains: [u8; MIX_BUS_COUNT],
    muted: bool,
    state: AudioOutputState,
}

impl Default for Output {
    fn default() -> Self {
        Self {
            graph: None,
            bank: None,
            master: 220,
            bus_gains: [u8::MAX; MIX_BUS_COUNT],
            muted: false,
            state: AudioOutputState::default(),
        }
    }
}

fn swallow_promise_rejection(promise: &js_sys::Promise) {
    thread_local! {
        static NOOP: wasm_bindgen::closure::Closure<dyn FnMut(JsValue)> =
            wasm_bindgen::closure::Closure::wrap(Box::new(|_: JsValue| {}));
    }
    NOOP.with(|cb| {
        let _ = promise.catch(cb);
    });
}

impl Graph {
    fn ctx_running(&self) -> bool {
        self.ctx.state() == AudioContextState::Running
    }
}

impl AudioSink for Output {
    type Error = JsValue;

    fn start(&mut self, bank: &'static AudioBank) -> Result {
        self.bank = Some(bank);
        self.master = 220;
        self.bus_gains = [u8::MAX; MIX_BUS_COUNT];
        self.state = AudioOutputState::Locked;
        Ok(())
    }

    fn unlock(&mut self) -> Result {
        if self.graph.is_none() {
            let Ok(graph) = Graph::new() else {
                // Keep Locked instead of returning Err so mirui::AudioPlugin
                // does not wedge permanently and retries on the next gesture.
                self.state = AudioOutputState::Locked;
                return Ok(());
            };
            for bus in [MixBus::MUSIC, MixBus::SFX, MixBus::VOICE] {
                graph.set_bus_gain(bus, self.bus_gains[bus.index()]);
            }
            graph.master.gain().set_value(if self.muted {
                0.
            } else {
                f32::from(self.master) / 255.
            });
            self.graph = Some(graph);
        }
        self.resume()
    }

    fn update(&mut self) -> Result {
        if self.state() == AudioOutputState::Ready
            && let Some(graph) = &mut self.graph
            && graph.schedule().is_err()
        {
            // Transient Safari interruption or non-running state: step back to
            // Locked so the next user gesture re-unlocks without RuntimeFailed.
            self.state = AudioOutputState::Locked;
        }
        Ok(())
    }

    fn submit(&mut self, command: AudioCommand) -> Result {
        match command {
            AudioCommand::SetBusGain { bus, gain } => {
                self.bus_gains[bus.index()] = gain;
                if let Some(graph) = &self.graph {
                    graph.set_bus_gain(bus, gain);
                }
                return Ok(());
            }
            AudioCommand::SetMasterGain(gain) => {
                self.master = gain;
                if let Some(graph) = &self.graph {
                    graph.master.gain().set_value(if self.muted {
                        0.
                    } else {
                        f32::from(self.master) / 255.
                    });
                }
                return Ok(());
            }
            AudioCommand::SetMuted(muted) => {
                self.muted = muted;
                if let Some(graph) = &self.graph {
                    graph.master.gain().set_value(if self.muted {
                        0.
                    } else {
                        f32::from(self.master) / 255.
                    });
                }
                return Ok(());
            }
            AudioCommand::SetCueGain { .. }
            | AudioCommand::SetDucking(_)
            | AudioCommand::ClearDucking { .. } => return Ok(()),
            _ => {}
        }

        let Some(graph) = self.graph.as_mut() else {
            self.state = AudioOutputState::Locked;
            return Ok(());
        };
        if !graph.ctx_running() {
            // Safari can move AudioContext into "interrupted" or "suspended"
            // asynchronously; return Ok(()) and hold Locked for gesture recovery.
            self.state = AudioOutputState::Locked;
            return Ok(());
        }

        let res = match command {
            AudioCommand::Play { cue, gain, .. } => {
                if let Some(sound) = self.bank.and_then(|b| b.cue(cue)) {
                    graph.play(sound, gain, &self.bus_gains)
                } else {
                    Ok(())
                }
            }
            AudioCommand::Tone { tone, .. } => {
                let at = graph.ctx.current_time() + 0.006 + f64::from(tone.delay_ms) / 1000.;
                graph.note(
                    None,
                    255,
                    NoteEvent::new(0, 1, tone.pitch, tone.gain, tone.waveform),
                    at,
                    at + f64::from(tone.duration_ms) / 1000.,
                )
            }
            AudioCommand::Stop { cue } => graph.stop(Some(cue)),
            AudioCommand::StopBus { bus } => graph.stop_bus(bus),
            AudioCommand::StopAll => graph.stop(None),
            _ => Ok(()),
        };
        if res.is_err() {
            self.state = AudioOutputState::Locked;
        }
        Ok(())
    }

    fn suspend(&mut self) {
        if let Some(graph) = &self.graph
            && let Ok(promise) = graph.ctx.suspend()
        {
            swallow_promise_rejection(&promise);
        }
        self.state = AudioOutputState::Suspended;
    }

    fn resume(&mut self) -> Result {
        if let Some(graph) = &self.graph
            && let Ok(promise) = graph.ctx.resume()
        {
            swallow_promise_rejection(&promise);
        }
        self.state = AudioOutputState::Locked;
        Ok(())
    }

    fn stop(&mut self) {
        if let Some(graph) = self.graph.take()
            && let Ok(promise) = graph.ctx.close()
        {
            swallow_promise_rejection(&promise);
        }
        self.state = AudioOutputState::Stopped;
    }

    fn state(&self) -> AudioOutputState {
        match self.state {
            AudioOutputState::Locked | AudioOutputState::Ready => {
                if self.graph.as_ref().is_some_and(Graph::ctx_running) {
                    AudioOutputState::Ready
                } else {
                    AudioOutputState::Locked
                }
            }
            other => other,
        }
    }
}
