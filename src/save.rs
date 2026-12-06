//! Persistent records and settings. One `Save` model is the storage root: with
//! a backend the persistence plugin restores it at registration and autosaves
//! every change, without one the session stays in memory.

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
const SAVE_DIR: &str = "potato-bro";
#[cfg(not(target_arch = "wasm32"))]
const SAVE_FILE: &str = "save.bin";
/// Prefix of the browser local-storage keys.
#[cfg(target_arch = "wasm32")]
const WEB_PREFIX: &str = "potato-bro";
/// How many `save.bin.corrupt-<n>` files may pile up before giving up.
#[cfg(not(target_arch = "wasm32"))]
const QUARANTINE_LIMIT: u32 = 1_000;

#[model(persistence(key = "potato_bro_save"))]
pub struct Save {
    #[observe]
    #[persist]
    pub best_wave: [u16; CharacterId::COUNT],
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
    /// Compact versioned `MetaState` blob (empty = pre-meta save).
    #[observe]
    #[persist]
    pub meta_bytes: Vec<u8>,
}

impl Default for Save {
    fn default() -> Self {
        Self {
            best_wave: [0; CharacterId::COUNT],
            total_kills: 0,
            runs: 0,
            victories: 0,
            lang: 0,
            volume: 80,
            shake: true,
            meta_bytes: Vec::new(),
        }
    }
}

#[model]
impl Save {
    /// Folds one finished run into the records. `wave` is the wave the run
    /// ended on, so a victory records the last wave.
    pub fn record_run(&mut self, character: CharacterId, wave: u32, kills: u32, victory: bool) {
        let best = &mut self.best_wave[character as usize];
        *best = (*best).max(wave.min(u32::from(u16::MAX)) as u16);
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
}

/// The language a stored `lang` byte selects; an unknown byte reads as the default.
fn lang_of(lang: u8) -> Lang {
    Lang::ALL
        .get(usize::from(lang))
        .copied()
        .unwrap_or_default()
}

/// The desktop save file: `<user data dir>/potato-bro/save.bin`.
#[cfg(not(target_arch = "wasm32"))]
pub fn data_path() -> Option<PathBuf> {
    let base = if cfg!(target_os = "macos") {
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
            mirui::warn!("potato-bro save unavailable, keeping records in memory: {error}");
            None
        }
        None => None,
    }
}

/// Opens the save file at `path`. A file the backend cannot read is moved
/// aside to the first free `<file>.corrupt-<n>` beside it, bytes intact, and a
/// fresh store takes its place: one bad record must not lock the player out of
/// saving for good.
#[cfg(not(target_arch = "wasm32"))]
pub fn open_file(path: &Path) -> Result<StorageHandle, StorageError> {
    match FileStorage::open(path) {
        Ok(storage) => Ok(storage.into_handle()),
        Err(error) => {
            let aside = set_aside(path)?;
            mirui::warn!(
                "potato-bro save {} is unreadable ({error}); moved it to {} and started a new one",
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
            let m = MetaState {
                runs: s.runs,
                wins: s.victories,
                char_best: s.best_wave,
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
    save
}
