//! One resumable run per profile. The platform backend is shared with
//! persistence: opening a second FileStorage would give it a stale cache.
use std::{cell::RefCell, rc::Rc};

use mirui::core::model::{ModelHandle, PersistModel};
use mirui::core::persistence::{EncodeOutcome, FieldCodec, ModelCodec};
use mirui::core::storage::{Storage, StorageError, StorageHandle, WriteOutcome};

use crate::data::CharacterId;
use crate::sim::{Phase, RunMode, Sim, checkpoint::MAX_BYTES};

const KEY: &str = "potato_bro_run";
const PERIOD_MS: u64 = 15_000;

#[derive(Clone)]
pub(crate) struct Shared(Rc<RefCell<StorageHandle>>);
impl Storage for Shared {
    fn read(&self, key: &str) -> Result<Option<Vec<u8>>, StorageError> {
        self.0.borrow().read(key)
    }
    fn write(&mut self, key: &str, value: &[u8]) -> Result<WriteOutcome, StorageError> {
        self.0.borrow_mut().write(key, value)
    }
    fn remove(&mut self, key: &str) -> Result<(), StorageError> {
        self.0.borrow_mut().remove(key)
    }
}

pub(crate) fn split(backend: Option<StorageHandle>) -> (Option<StorageHandle>, Option<Shared>) {
    let shared = backend.map(|s| Shared(Rc::new(RefCell::new(s))));
    (shared.clone().map(Storage::into_handle), shared)
}

#[derive(Clone, Copy)]
pub(crate) struct Preview {
    pub character: CharacterId,
    pub daily: bool,
    pub mode: RunMode,
    pub reached: u32,
    pub level: u32,
}
impl Preview {
    fn from_sim(sim: &Sim) -> Self {
        Self {
            character: sim.config.character,
            daily: sim.daily_run,
            mode: sim.mode,
            reached: if sim.tower.active {
                u32::from(sim.tower.floor)
            } else {
                sim.wave
            },
            level: sim.player.level,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Boundary {
    phase: Phase,
    wave: u32,
    lap: u8,
    room: u8,
    cleared: u8,
    elevator: bool,
}
impl Boundary {
    fn of(sim: &Sim) -> Self {
        Self {
            phase: sim.phase,
            wave: sim.wave,
            lap: sim.tower.lap,
            room: sim.tower.current_room,
            cleared: sim.tower.rooms_cleared_count,
            elevator: sim.tower.elevator_ready,
        }
    }
}

#[derive(Default)]
pub(crate) struct Checkpoints {
    store: Option<Shared>,
    pub preview: Option<Preview>,
    latest: Vec<u8>,
    scratch: Vec<u8>,
    envelope: Vec<u8>,
    boundary: Option<Boundary>,
    last_ms: u64,
    failed: bool,
    profile_pending: bool,
}

impl Checkpoints {
    pub fn open(store: Option<Shared>, runs: u32) -> Self {
        let mut saves = Self {
            store,
            ..Self::default()
        };
        if let Some(s) = &saves.store {
            match s.read(KEY) {
                Ok(Some(data)) => {
                    if let Some((bytes, sim)) = unpack(&data, runs) {
                        saves.latest.extend_from_slice(bytes);
                        saves.preview = Some(Preview::from_sim(&sim));
                    } else {
                        mirui::warn!("ignoring an invalid or obsolete run checkpoint");
                    }
                }
                Err(e) => mirui::warn!("cannot read run checkpoint: {e}"),
                Ok(None) => {}
            }
        }
        saves
    }

    pub fn restore(&self) -> Option<Sim> {
        Sim::load_checkpoint(&self.latest)
    }

    pub fn failed(&self) -> bool {
        self.failed
    }

    /// A settled profile invalidates its run, and reviving reverses both.
    /// Don't wait for the next periodic profile save between these writes:
    /// closing the app then could discard the result or the revived run.
    pub fn flush_profile(&mut self, save: &super::SaveHandle) -> bool {
        let Some(store) = &mut self.store else {
            return true;
        };
        let codec = FieldCodec::<super::Save>::default();
        self.profile_pending = true;
        self.scratch.clear();
        let result = save.read(|s| codec.encode(s, &mut self.scratch));
        if !matches!(result, Ok(EncodeOutcome::Encoded)) {
            mirui::warn!("cannot encode profile at run boundary");
            return false;
        }
        let key = super::Save::KEY.expect("persistent profile");
        if let Err(e) = store.write(key, &self.scratch) {
            mirui::warn!("cannot persist profile at run boundary: {e}");
            return false;
        }
        self.profile_pending = false;
        true
    }

    pub fn begin(&mut self) {
        // Never put a different run in the fallback slot.
        self.latest.clear();
        self.preview = None;
        self.boundary = None;
        self.failed = false;
    }

    pub fn finish(&mut self) {
        self.begin();
        if let Some(store) = &mut self.store
            && let Err(e) = store.remove(KEY)
        {
            // The saved run count also prevents a settled run being resumed.
            mirui::warn!("cannot clear run checkpoint: {e}");
        }
    }

    /// Returns true only on the first failure, for a single visible warning.
    pub fn write(&mut self, sim: &Sim, profile: &super::SaveHandle, now: u64, force: bool) -> bool {
        if self.store.is_none() {
            return false;
        }
        let boundary = Boundary::of(sim);
        if !force && self.boundary == Some(boundary) && now.saturating_sub(self.last_ms) < PERIOD_MS
        {
            return false;
        }
        self.boundary = Some(boundary);
        self.last_ms = now;
        if (self.profile_pending && !self.flush_profile(profile))
            || !sim.save_checkpoint(&mut self.scratch)
        {
            return !std::mem::replace(&mut self.failed, true);
        }
        if self.latest == self.scratch && !self.failed {
            return false;
        }
        // Store both generations in a single atomic write. The first is a
        // complete fallback even when a partial write truncates the tail.
        self.envelope.clear();
        self.envelope
            .extend_from_slice(&(self.latest.len() as u32).to_le_bytes());
        self.envelope.extend_from_slice(&self.latest);
        self.envelope.extend_from_slice(&self.scratch);
        let store = self.store.as_mut().expect("backend checked above");
        match store.write(KEY, &self.envelope) {
            Ok(_) => {
                self.preview = Some(Preview::from_sim(sim));
                std::mem::swap(&mut self.latest, &mut self.scratch);
                self.failed = false;
                false
            }
            Err(e) => {
                mirui::warn!("cannot persist run checkpoint: {e}");
                !std::mem::replace(&mut self.failed, true)
            }
        }
    }
}

fn unpack(bytes: &[u8], runs: u32) -> Option<(&[u8], Sim)> {
    let (len, payload) = bytes.split_first_chunk::<4>()?;
    let len = u32::from_le_bytes(*len) as usize;
    if len > MAX_BYTES || payload.len() > 2 * MAX_BYTES {
        return None;
    }
    let (fallback, latest) = payload.split_at_checked(len)?;
    for candidate in [latest, fallback] {
        if let Some(sim) = Sim::load_checkpoint(candidate) {
            return (sim.meta_start.runs == runs).then_some((candidate, sim));
        }
    }
    None
}
