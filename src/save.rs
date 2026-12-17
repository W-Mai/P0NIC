//! Persistent records and settings. One `Save` model is the storage root: with
//! a backend the persistence plugin restores it at registration and autosaves
//! every change, without one the session stays in memory.

pub(crate) mod run;

#[cfg(not(target_arch = "wasm32"))]
use std::path::{Path, PathBuf};

use mirui::core::i18n::I18n;
use mirui::core::model::ModelHandle;
use mirui::core::persistence::PersistencePlugin;
#[cfg(not(target_arch = "wasm32"))]
use mirui::core::storage::{FileStorage, StorageError};
use mirui::core::storage::{Storage, StorageHandle};
use mirui::prelude::*;

use crate::data::CharacterId;
use crate::i18n::Lang;
use crate::sim::MetaState;

/// Milliseconds between two automatic saves of a changed model.
const AUTOSAVE_MS: u32 = 500;
/// Directory and file of the desktop save inside the user's data directory.
#[cfg(not(target_arch = "wasm32"))]
const SAVE_DIR: &str = "p0nic";
#[cfg(not(target_arch = "wasm32"))]
const SAVE_FILE: &str = "save.bin";
/// Prefix of the browser local-storage keys.
#[cfg(target_arch = "wasm32")]
const WEB_PREFIX: &str = "p0nic";
/// How many `save.bin.corrupt-<n>` files may pile up before giving up.
#[cfg(not(target_arch = "wasm32"))]
const QUARANTINE_LIMIT: u32 = 1_000;

#[model(persistence(key = "potato_bro_save"))]
pub struct Save {
    /// Pre-roster per-character best waves (fixed 10 so old archives match).
    #[observe]
    #[persist]
    best_wave: [u16; 10],
    /// Best waves for characters added from index 10 onward (variable length).
    #[observe]
    #[persist]
    best_wave_ext: Vec<u16>,
    #[observe]
    #[persist]
    pub total_kills: u32,
    #[observe]
    #[persist]
    pub runs: u32,
    #[observe]
    #[persist]
    pub victories: u32,
    #[observe]
    #[persist]
    pub lang: u8,
    #[observe]
    #[persist]
    pub volume: u8,
    #[observe]
    #[persist]
    pub shake: bool,
    /// Whether damage numbers are drawn in the arena.
    #[observe]
    #[persist]
    pub dmg_numbers: bool,
    /// Whether 3-piece transformation assembly cinematics play.
    #[observe]
    #[persist]
    pub transform_cine: bool,
    /// Music level, 0..=100.
    #[observe]
    #[persist]
    pub music: u8,
    /// Sound-effect level, 0..=100.
    #[observe]
    #[persist]
    pub sfx: u8,
    /// Frame-rate cap in frames per second; 0 leaves the loop uncapped.
    #[observe]
    #[persist]
    pub fps_cap: u8,
    /// Index into `settings::RENDER_CHOICES`; 0 selects automatic sizing.
    #[observe]
    #[persist]
    pub render_res: u8,
    /// Compact versioned `MetaState` blob (empty = pre-meta save).
    #[observe]
    #[persist]
    pub meta_bytes: Vec<u8>,
}

impl Default for Save {
    fn default() -> Self {
        Self {
            best_wave: [0; 10],
            best_wave_ext: Vec::new(),
            total_kills: 0,
            runs: 0,
            victories: 0,
            lang: 0,
            volume: 80,
            shake: true,
            dmg_numbers: true,
            transform_cine: true,
            music: 100,
            sfx: 100,
            fps_cap: 0,
            render_res: 0,
            meta_bytes: Vec::new(),
        }
    }
}

#[model]
impl Save {
    /// Folds one finished run into the records. `wave` is the wave the run
    /// ended on, so a victory records the last wave.
    pub fn record_run(&mut self, character: CharacterId, wave: u32, kills: u32, victory: bool) {
        let idx = character as usize;
        let w = wave.min(u32::from(u16::MAX)) as u16;
        if idx < 10 {
            self.best_wave[idx] = self.best_wave[idx].max(w);
        } else {
            if self.best_wave_ext.len() <= idx - 10 {
                self.best_wave_ext.resize(idx - 9, 0);
            }
            let e = &mut self.best_wave_ext[idx - 10];
            *e = (*e).max(w);
        }
        self.total_kills = self.total_kills.saturating_add(kills);
        self.runs = self.runs.saturating_add(1);
        if victory {
            self.victories = self.victories.saturating_add(1);
        }
    }

    pub fn set_lang(&mut self, lang: u8) {
        self.lang = lang;
    }

    pub fn set_volume(&mut self, volume: u8) {
        self.volume = volume;
    }

    pub fn set_shake(&mut self, shake: bool) {
        self.shake = shake;
    }

    pub fn set_dmg_numbers(&mut self, on: bool) {
        self.dmg_numbers = on;
    }

    pub fn set_transform_cine(&mut self, on: bool) {
        self.transform_cine = on;
    }

    pub fn set_music(&mut self, music: u8) {
        self.music = music.min(100);
    }

    pub fn set_sfx(&mut self, sfx: u8) {
        self.sfx = sfx.min(100);
    }

    pub fn set_fps_cap(&mut self, fps_cap: u8) {
        self.fps_cap = fps_cap;
    }

    pub fn set_render_res(&mut self, render_res: u8) {
        self.render_res = render_res.min(crate::settings::RENDER_CHOICES.len() as u8 - 1);
    }
}

/// The combined table from the two stored fields: the legacy ten and the
/// variable tail.
fn combined_best_waves(legacy: &[u16; 10], ext: &[u16]) -> [u16; CharacterId::COUNT] {
    let mut out = [0u16; CharacterId::COUNT];
    out[..10].copy_from_slice(legacy);
    for (i, v) in ext.iter().enumerate() {
        if 10 + i < CharacterId::COUNT {
            out[10 + i] = *v;
        }
    }
    out
}

/// Defeat is saved immediately, including on quit. An explicit revive
/// rolls back just this run's settlement without reverting new settings.
pub(crate) struct BeforeDefeat {
    pub meta: MetaState,
    best_wave: [u16; 10],
    best_wave_ext: Vec<u16>,
    total_kills: u32,
    runs: u32,
    meta_bytes: Vec<u8>,
}

impl BeforeDefeat {
    pub fn capture(save: &Save, meta: MetaState) -> Self {
        Self {
            meta,
            best_wave: save.best_wave,
            best_wave_ext: save.best_wave_ext.clone(),
            total_kills: save.total_kills,
            runs: save.runs,
            meta_bytes: save.meta_bytes.clone(),
        }
    }

    pub fn undo(self, save: &mut Save) {
        save.best_wave = self.best_wave;
        save.best_wave_ext = self.best_wave_ext;
        save.total_kills = self.total_kills;
        save.runs = self.runs;
        save.meta_bytes = self.meta_bytes;
    }
}

impl SaveHandle {
    /// Per-character best waves across the legacy ten and the roster tail. It
    /// reads through the observed accessors, so a binding that calls it re-runs
    /// when either field changes.
    pub fn best_waves(&self) -> [u16; CharacterId::COUNT] {
        combined_best_waves(&self.best_wave(), &self.best_wave_ext())
    }
}

/// The language a stored `lang` byte selects; an unknown byte reads as the default.
fn lang_of(lang: u8) -> Lang {
    Lang::ALL
        .get(usize::from(lang))
        .copied()
        .unwrap_or_default()
}

/// The native save file: `<user data dir>/p0nic/save.bin`.
#[cfg(not(target_arch = "wasm32"))]
pub fn data_path() -> Option<PathBuf> {
    let base = if cfg!(any(target_os = "macos", target_os = "ios")) {
        env_path("HOME")?
            .join("Library")
            .join("Application Support")
    } else if cfg!(target_os = "windows") {
        env_path("APPDATA")?
    } else {
        env_path("XDG_DATA_HOME")
            .filter(|path| path.is_absolute())
            .or_else(|| env_path("HOME").map(|home| home.join(".local").join("share")))?
    };
    Some(base.join(SAVE_DIR).join(SAVE_FILE))
}

#[cfg(not(target_arch = "wasm32"))]
fn env_path(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

/// Opens the platform save file. Desktop uses the user's data directory, wasm
/// uses local storage; `None` keeps the session in memory.
pub fn open_storage() -> Option<StorageHandle> {
    #[cfg(not(target_arch = "wasm32"))]
    let opened = data_path().map(|path| open_file(&path));
    #[cfg(target_arch = "wasm32")]
    let opened = Some(
        mirui::core::storage::LocalStorageStorage::with_prefix(WEB_PREFIX)
            .map(Storage::into_handle),
    );
    match opened {
        Some(Ok(storage)) => Some(storage),
        Some(Err(error)) => {
            mirui::warn!("p0nic save unavailable, keeping records in memory: {error}");
            None
        }
        None => None,
    }
}

/// Opens a save store inside a host-supplied directory (e.g. Android
/// `internal_data_path()`). Falls back to in-memory records on failure.
#[cfg(not(target_arch = "wasm32"))]
pub fn open_storage_in(dir: &Path) -> Option<StorageHandle> {
    let path = dir.join(SAVE_FILE);
    match open_file(&path) {
        Ok(storage) => Some(storage),
        Err(error) => {
            mirui::warn!(
                "p0nic save at {} unavailable, keeping records in memory: {error}",
                path.display()
            );
            None
        }
    }
}

/// Opens the save file at `path`. A file the backend cannot read is moved
/// aside to the first free `<file>.corrupt-<n>` beside it, bytes intact, and a
/// fresh store takes its place: one bad record must not lock the player out of
/// saving for good.
#[cfg(not(target_arch = "wasm32"))]
pub fn open_file(path: &Path) -> Result<StorageHandle, StorageError> {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    match FileStorage::open(path) {
        Ok(storage) => Ok(storage.into_handle()),
        Err(error) => {
            let aside = set_aside(path)?;
            mirui::warn!(
                "p0nic save {} is unreadable ({error}); moved it to {} and started a new one",
                path.display(),
                aside.display()
            );
            FileStorage::open(path).map(Storage::into_handle)
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn set_aside(path: &Path) -> Result<PathBuf, StorageError> {
    for index in 0..QUARANTINE_LIMIT {
        let mut name = path.as_os_str().to_owned();
        name.push(format!(".corrupt-{index}"));
        let aside = PathBuf::from(name);
        if aside.exists() {
            continue;
        }
        return std::fs::rename(path, &aside)
            .map(|()| aside)
            .map_err(|_| StorageError::Io);
    }
    Err(StorageError::Capacity)
}

/// Installs persistence (when a storage backend is given) and registers the
/// save model. Must run before the game model is added.
pub fn install<B: Surface, F: RendererFactory<B>>(
    app: &mut App<B, F>,
    storage: Option<StorageHandle>,
) -> SaveHandle {
    let restored = storage.is_some();
    if let Some(storage) = storage {
        app.add_plugin(PersistencePlugin::new(storage).autosave(AUTOSAVE_MS));
    }
    let save = app.add_model(Save::default()).finish();
    // Smooth migration: a pre-meta save (empty blob) seeds MetaState from the
    // legacy counters. A non-empty but undecodable blob is left untouched so a
    // corrupt record is never silently overwritten with defaults.
    save.update(|s| {
        if s.meta_bytes.is_empty() {
            let char_best = combined_best_waves(&s.best_wave, &s.best_wave_ext);
            let best_wave = char_best.iter().copied().max().unwrap_or(0) as u32;
            let m = MetaState {
                runs: s.runs,
                wins: s.victories,
                best_wave,
                char_best,
                ..MetaState::default()
            };
            s.meta_bytes = m.encode();
        }
    });
    // The game model reads its language from the installed `I18n`, so a
    // restored setting has to reach the resource before the model is added.
    if restored && let Some(i18n) = app.world.resource::<I18n>() {
        i18n.set_locale(lang_of(save.lang()).locale());
    }
    crate::settings::apply_values(
        save.music(),
        save.sfx(),
        save.shake(),
        save.fps_cap(),
        save.render_res(),
    );
    crate::settings::set_transform_cine(save.transform_cine());
    save
}
