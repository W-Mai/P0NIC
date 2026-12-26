//! Persistent records and settings. One `Save` model is the storage root: with
//! a backend the persistence plugin restores it at registration and autosaves
//! every change, without one the session stays in memory.

pub(crate) mod run;

#[cfg(not(target_arch = "wasm32"))]
use std::path::{Path, PathBuf};

use mirui::core::model::ModelHandle;
use mirui::core::persistence::PersistencePlugin;
#[cfg(not(target_arch = "wasm32"))]
use mirui::core::storage::{FileStorage, FileStorageOptions, StorageError};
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
    /// Opacity percent of friendly combat VFX (`25 | 50 | 75 | 100`).
    #[observe]
    #[persist]
    pub friendly_vfx_alpha: u8,
    /// High-contrast outer halo on enemy projectiles, lasers, and grids.
    #[observe]
    #[persist]
    pub enemy_bullet_contrast: bool,
    /// Micro-haptics / gamepad rumble on high-impact moments.
    #[observe]
    #[persist]
    pub haptics: bool,
    /// Mirror touch joystick, aim stick, action arc, and prompts for left-handed play.
    #[observe]
    #[persist]
    pub touch_left_handed: bool,
    /// Touch control scale percent (`80 | 100 | 120`, viewport-clamped on short landscape).
    #[observe]
    #[persist]
    pub touch_scale: u8,
    /// Touch HUD opacity percent (`40 | 70 | 100`).
    #[observe]
    #[persist]
    pub touch_opacity: u8,
    /// Lock the left touch joystick to its resting pad center instead of floating.
    #[observe]
    #[persist]
    pub touch_fixed_stick: bool,
    /// Stable combat keybind code table (`0` = action default).
    #[observe]
    #[persist]
    pub keybinds: [u8; 16],
    /// Whether the player has completed or dismissed the first-middleware 6-Ring guide.
    #[observe]
    #[persist]
    pub ring_guide_seen: bool,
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
            friendly_vfx_alpha: 100,
            enemy_bullet_contrast: false,
            haptics: true,
            touch_left_handed: false,
            touch_scale: 100,
            touch_opacity: 100,
            touch_fixed_stick: false,
            keybinds: [0; 16],
            ring_guide_seen: false,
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

    pub fn set_friendly_vfx_alpha(&mut self, pct: u8) {
        self.friendly_vfx_alpha = crate::settings::clamp_friendly_vfx_alpha(pct);
    }

    pub fn set_enemy_bullet_contrast(&mut self, on: bool) {
        self.enemy_bullet_contrast = on;
    }

    pub fn set_haptics(&mut self, on: bool) {
        self.haptics = on;
    }

    pub fn set_touch_left_handed(&mut self, on: bool) {
        self.touch_left_handed = on;
    }

    pub fn set_touch_scale(&mut self, pct: u8) {
        self.touch_scale = crate::settings::clamp_touch_scale(pct);
    }

    pub fn set_touch_opacity(&mut self, pct: u8) {
        self.touch_opacity = crate::settings::clamp_touch_opacity(pct);
    }

    pub fn set_touch_fixed_stick(&mut self, on: bool) {
        self.touch_fixed_stick = on;
    }

    pub fn set_keybinds(&mut self, keybinds: [u8; 16]) {
        self.keybinds = keybinds;
    }

    pub fn reset_touch_defaults(&mut self) {
        self.touch_left_handed = false;
        self.touch_scale = 100;
        self.touch_opacity = 100;
        self.touch_fixed_stick = false;
    }

    pub fn reset_keybinds(&mut self) {
        self.keybinds = [0; 16];
    }

    pub fn set_ring_guide_seen(&mut self, seen: bool) {
        self.ring_guide_seen = seen;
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
    FileStorage::app_data_dir(SAVE_DIR).map(|dir| dir.join(SAVE_FILE))
}

/// Opens the platform save file. Desktop uses the user's data directory, wasm
/// uses local storage; `None` keeps the session in memory.
pub fn open_storage() -> Option<StorageHandle> {
    #[cfg(not(target_arch = "wasm32"))]
    let opened = FileStorage::open_app_data_with(
        SAVE_DIR,
        SAVE_FILE,
        FileStorageOptions::new().with_quarantine_corrupt(true),
    )
    .map(|open| {
        if let Some(aside) = open.quarantined {
            mirui::warn!(
                "p0nic save was unreadable; moved it to {} and started a new one",
                aside.path().display()
            );
        }
        open.storage.into_handle()
    });
    #[cfg(target_arch = "wasm32")]
    let opened = mirui::core::storage::LocalStorageStorage::with_prefix(WEB_PREFIX)
        .map(Storage::into_handle);
    match opened {
        Ok(storage) => Some(storage),
        Err(error) => {
            mirui::warn!("p0nic save unavailable, keeping records in memory: {error}");
            None
        }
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
    let open = FileStorage::open_with(
        path,
        FileStorageOptions::new().with_quarantine_corrupt(true),
    )?;
    if let Some(aside) = open.quarantined {
        mirui::warn!(
            "p0nic save {} is unreadable; moved it to {} and started a new one",
            path.display(),
            aside.path().display()
        );
    }
    Ok(open.storage.into_handle())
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
    if restored {
        app.set_locale(lang_of(save.lang()).locale());
    }
    crate::settings::apply_values(
        save.music(),
        save.sfx(),
        save.shake(),
        save.fps_cap(),
        save.render_res(),
    );
    crate::settings::set_transform_cine(save.transform_cine());
    crate::settings::apply_extended(
        save.friendly_vfx_alpha(),
        save.enemy_bullet_contrast(),
        save.haptics(),
        save.touch_left_handed(),
        save.touch_scale(),
        save.touch_opacity(),
        save.touch_fixed_stick(),
        save.keybinds(),
    );
    save
}

/// Error returned when decoding a portable save transfer code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveImportError {
    InvalidFormat,
    BadChecksum,
    UnsupportedVersion,
    DecodeFailed,
}

const EXPORT_PREFIX: &str = "P0N1-";
const EXPORT_MAGIC: &[u8; 4] = b"P0NS";
const EXPORT_VERSION: u8 = 1;
const EXPORT_MAX_CODE_LEN: usize = 64 * 1024;
const EXPORT_MAX_INFLATED_LEN: usize = 256 * 1024;
const EXPORT_MAX_BEST_WAVE_EXT: usize = 256;
const EXPORT_MAX_META_BYTES: usize = 64 * 1024;

const B64URL_TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

fn crc32_ieee(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320u32 & mask);
        }
    }
    !crc
}

fn b64url_encode(input: &[u8]) -> String {
    let mut out = String::with_capacity((input.len() * 4).div_ceil(3));
    let (chunks, remainder) = input.as_chunks::<3>();
    for chunk in chunks {
        let n = (u32::from(chunk[0]) << 16) | (u32::from(chunk[1]) << 8) | u32::from(chunk[2]);
        out.push(B64URL_TABLE[((n >> 18) & 0x3F) as usize] as char);
        out.push(B64URL_TABLE[((n >> 12) & 0x3F) as usize] as char);
        out.push(B64URL_TABLE[((n >> 6) & 0x3F) as usize] as char);
        out.push(B64URL_TABLE[(n & 0x3F) as usize] as char);
    }
    match remainder {
        [a] => {
            let n = u32::from(*a) << 16;
            out.push(B64URL_TABLE[((n >> 18) & 0x3F) as usize] as char);
            out.push(B64URL_TABLE[((n >> 12) & 0x3F) as usize] as char);
        }
        [a, b] => {
            let n = (u32::from(*a) << 16) | (u32::from(*b) << 8);
            out.push(B64URL_TABLE[((n >> 18) & 0x3F) as usize] as char);
            out.push(B64URL_TABLE[((n >> 12) & 0x3F) as usize] as char);
            out.push(B64URL_TABLE[((n >> 6) & 0x3F) as usize] as char);
        }
        _ => {}
    }
    out
}

fn b64url_val(b: u8) -> Option<u8> {
    match b {
        b'A'..=b'Z' => Some(b - b'A'),
        b'a'..=b'z' => Some(b - b'a' + 26),
        b'0'..=b'9' => Some(b - b'0' + 52),
        b'-' => Some(62),
        b'_' => Some(63),
        _ => None,
    }
}

fn b64url_decode(input: &str) -> Option<Vec<u8>> {
    let raw = input.as_bytes();
    let unpadded = raw
        .strip_suffix(b"==")
        .or_else(|| raw.strip_suffix(b"="))
        .unwrap_or(raw);
    if unpadded.len() % 4 == 1 {
        return None;
    }
    let mut out = Vec::with_capacity(unpadded.len() * 3 / 4);
    let (chunks, remainder) = unpadded.as_chunks::<4>();
    for chunk in chunks {
        let a = u32::from(b64url_val(chunk[0])?);
        let b = u32::from(b64url_val(chunk[1])?);
        let c = u32::from(b64url_val(chunk[2])?);
        let d = u32::from(b64url_val(chunk[3])?);
        let n = (a << 18) | (b << 12) | (c << 6) | d;
        out.push(((n >> 16) & 0xFF) as u8);
        out.push(((n >> 8) & 0xFF) as u8);
        out.push((n & 0xFF) as u8);
    }
    match remainder {
        [] => {}
        [a, b] => {
            let a = u32::from(b64url_val(*a)?);
            let b = u32::from(b64url_val(*b)?);
            if (b & 0x0F) != 0 {
                return None;
            }
            out.push(((a << 2) | (b >> 4)) as u8);
        }
        [a, b, c] => {
            let a = u32::from(b64url_val(*a)?);
            let b = u32::from(b64url_val(*b)?);
            let c = u32::from(b64url_val(*c)?);
            if (c & 0x03) != 0 {
                return None;
            }
            let n = (a << 18) | (b << 12) | (c << 6);
            out.push(((n >> 16) & 0xFF) as u8);
            out.push(((n >> 8) & 0xFF) as u8);
        }
        _ => return None,
    }
    Some(out)
}

struct Cursor<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Cursor<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, pos: 0 }
    }

    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let end = self.pos.checked_add(n)?;
        let slice = self.bytes.get(self.pos..end)?;
        self.pos = end;
        Some(slice)
    }

    fn read_u8(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }

    fn read_bool(&mut self) -> Option<bool> {
        match self.read_u8()? {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        }
    }

    fn read_u16(&mut self) -> Option<u16> {
        let b: [u8; 2] = self.take(2)?.try_into().ok()?;
        Some(u16::from_le_bytes(b))
    }

    fn read_u32(&mut self) -> Option<u32> {
        let b: [u8; 4] = self.take(4)?.try_into().ok()?;
        Some(u32::from_le_bytes(b))
    }

    fn is_eof(&self) -> bool {
        self.pos == self.bytes.len()
    }
}

impl Save {
    /// Combined per-character best waves across the legacy ten and extended tail.
    pub fn best_waves(&self) -> [u16; CharacterId::COUNT] {
        combined_best_waves(&self.best_wave, &self.best_wave_ext)
    }

    /// Overwrite all persistent fields from a validated imported [`Save`].
    pub(crate) fn apply_from(&mut self, src: Self) {
        self.best_wave = src.best_wave;
        self.best_wave_ext = src.best_wave_ext;
        self.total_kills = src.total_kills;
        self.runs = src.runs;
        self.victories = src.victories;
        self.lang = src.lang;
        self.volume = src.volume;
        self.shake = src.shake;
        self.dmg_numbers = src.dmg_numbers;
        self.transform_cine = src.transform_cine;
        self.music = src.music;
        self.sfx = src.sfx;
        self.fps_cap = src.fps_cap;
        self.render_res = src.render_res;
        self.meta_bytes = src.meta_bytes;
        self.friendly_vfx_alpha = src.friendly_vfx_alpha;
        self.enemy_bullet_contrast = src.enemy_bullet_contrast;
        self.haptics = src.haptics;
        self.touch_left_handed = src.touch_left_handed;
        self.touch_scale = src.touch_scale;
        self.touch_opacity = src.touch_opacity;
        self.touch_fixed_stick = src.touch_fixed_stick;
        self.keybinds = src.keybinds;
        self.ring_guide_seen = src.ring_guide_seen;
    }

    fn encode_payload(&self) -> Vec<u8> {
        let ext_len = self.best_wave_ext.len().min(EXPORT_MAX_BEST_WAVE_EXT);
        let meta_len = self.meta_bytes.len().min(EXPORT_MAX_META_BYTES);
        let mut out = Vec::with_capacity(96 + ext_len * 2 + meta_len);
        for w in self.best_wave {
            out.extend_from_slice(&w.to_le_bytes());
        }
        out.extend_from_slice(&(ext_len as u16).to_le_bytes());
        for &w in &self.best_wave_ext[..ext_len] {
            out.extend_from_slice(&w.to_le_bytes());
        }
        out.extend_from_slice(&self.total_kills.to_le_bytes());
        out.extend_from_slice(&self.runs.to_le_bytes());
        out.extend_from_slice(&self.victories.to_le_bytes());
        out.push(self.lang);
        out.push(self.volume);
        out.push(u8::from(self.shake));
        out.push(u8::from(self.dmg_numbers));
        out.push(u8::from(self.transform_cine));
        out.push(self.music);
        out.push(self.sfx);
        out.push(self.fps_cap);
        out.push(self.render_res);
        out.extend_from_slice(&(meta_len as u32).to_le_bytes());
        out.extend_from_slice(&self.meta_bytes[..meta_len]);
        out.push(self.friendly_vfx_alpha);
        out.push(u8::from(self.enemy_bullet_contrast));
        out.push(u8::from(self.haptics));
        out.push(u8::from(self.touch_left_handed));
        out.push(self.touch_scale);
        out.push(self.touch_opacity);
        out.push(u8::from(self.touch_fixed_stick));
        out.extend_from_slice(&self.keybinds);
        out.push(u8::from(self.ring_guide_seen));
        out
    }

    fn decode_payload(bytes: &[u8]) -> Result<Self, SaveImportError> {
        let mut cur = Cursor::new(bytes);
        let mut best_wave = [0u16; 10];
        for slot in &mut best_wave {
            *slot = cur.read_u16().ok_or(SaveImportError::DecodeFailed)?;
        }
        let ext_len = usize::from(cur.read_u16().ok_or(SaveImportError::DecodeFailed)?);
        if ext_len > EXPORT_MAX_BEST_WAVE_EXT {
            return Err(SaveImportError::DecodeFailed);
        }
        let mut best_wave_ext = Vec::with_capacity(ext_len);
        for _ in 0..ext_len {
            best_wave_ext.push(cur.read_u16().ok_or(SaveImportError::DecodeFailed)?);
        }
        let total_kills = cur.read_u32().ok_or(SaveImportError::DecodeFailed)?;
        let runs = cur.read_u32().ok_or(SaveImportError::DecodeFailed)?;
        let victories = cur.read_u32().ok_or(SaveImportError::DecodeFailed)?;
        let lang = cur.read_u8().ok_or(SaveImportError::DecodeFailed)?;
        let volume = cur.read_u8().ok_or(SaveImportError::DecodeFailed)?;
        let shake = cur.read_bool().ok_or(SaveImportError::DecodeFailed)?;
        let dmg_numbers = cur.read_bool().ok_or(SaveImportError::DecodeFailed)?;
        let transform_cine = cur.read_bool().ok_or(SaveImportError::DecodeFailed)?;
        let music = cur.read_u8().ok_or(SaveImportError::DecodeFailed)?.min(100);
        let sfx = cur.read_u8().ok_or(SaveImportError::DecodeFailed)?.min(100);
        let fps_cap = cur.read_u8().ok_or(SaveImportError::DecodeFailed)?;
        let render_res = cur
            .read_u8()
            .ok_or(SaveImportError::DecodeFailed)?
            .min(crate::settings::RENDER_CHOICES.len() as u8 - 1);
        let meta_len = cur.read_u32().ok_or(SaveImportError::DecodeFailed)? as usize;
        if meta_len > EXPORT_MAX_META_BYTES {
            return Err(SaveImportError::DecodeFailed);
        }
        let meta_bytes = cur
            .take(meta_len)
            .ok_or(SaveImportError::DecodeFailed)?
            .to_vec();
        if !meta_bytes.is_empty() && MetaState::decode(&meta_bytes).is_none() {
            return Err(SaveImportError::DecodeFailed);
        }
        let friendly_vfx_alpha = crate::settings::clamp_friendly_vfx_alpha(
            cur.read_u8().ok_or(SaveImportError::DecodeFailed)?,
        );
        let enemy_bullet_contrast = cur.read_bool().ok_or(SaveImportError::DecodeFailed)?;
        let haptics = cur.read_bool().ok_or(SaveImportError::DecodeFailed)?;
        let touch_left_handed = cur.read_bool().ok_or(SaveImportError::DecodeFailed)?;
        let touch_scale =
            crate::settings::clamp_touch_scale(cur.read_u8().ok_or(SaveImportError::DecodeFailed)?);
        let touch_opacity = crate::settings::clamp_touch_opacity(
            cur.read_u8().ok_or(SaveImportError::DecodeFailed)?,
        );
        let touch_fixed_stick = cur.read_bool().ok_or(SaveImportError::DecodeFailed)?;
        let keybinds: [u8; 16] = cur
            .take(16)
            .ok_or(SaveImportError::DecodeFailed)?
            .try_into()
            .map_err(|_| SaveImportError::DecodeFailed)?;
        let ring_guide_seen = cur.read_bool().ok_or(SaveImportError::DecodeFailed)?;
        if !cur.is_eof() {
            return Err(SaveImportError::DecodeFailed);
        }
        Ok(Self {
            best_wave,
            best_wave_ext,
            total_kills,
            runs,
            victories,
            lang,
            volume,
            shake,
            dmg_numbers,
            transform_cine,
            music,
            sfx,
            fps_cap,
            render_res,
            meta_bytes,
            friendly_vfx_alpha,
            enemy_bullet_contrast,
            haptics,
            touch_left_handed,
            touch_scale,
            touch_opacity,
            touch_fixed_stick,
            keybinds,
            ring_guide_seen,
        })
    }

    /// Encode persistent save fields into a portable, integrity-checked transfer code:
    /// `"P0N1-" + base64url(b"P0NS" + 1u8 + crc32_le + zlib(payload))`.
    pub fn export_code(&self) -> String {
        let payload = self.encode_payload();
        let compressed = miniz_oxide::deflate::compress_to_vec_zlib(&payload, 9);
        let crc = crc32_ieee(&compressed);
        let mut envelope = Vec::with_capacity(9 + compressed.len());
        envelope.extend_from_slice(EXPORT_MAGIC);
        envelope.push(EXPORT_VERSION);
        envelope.extend_from_slice(&crc.to_le_bytes());
        envelope.extend_from_slice(&compressed);
        let mut code =
            String::with_capacity(EXPORT_PREFIX.len() + (envelope.len() * 4).div_ceil(3));
        code.push_str(EXPORT_PREFIX);
        code.push_str(&b64url_encode(&envelope));
        code
    }

    /// Decode and strictly validate a portable save transfer code.
    ///
    /// Rejects malformed prefixes, inputs over 64 KB, invalid magic/version,
    /// checksum mismatches, truncated/invalid payloads, and corrupt `meta_bytes`.
    pub fn decode_export_code(raw: &str) -> Result<Self, SaveImportError> {
        if raw.len() > EXPORT_MAX_CODE_LEN {
            return Err(SaveImportError::InvalidFormat);
        }
        let trimmed = raw.trim();
        let body = trimmed
            .strip_prefix(EXPORT_PREFIX)
            .ok_or(SaveImportError::InvalidFormat)?;
        if body.is_empty() {
            return Err(SaveImportError::InvalidFormat);
        }
        let envelope = b64url_decode(body).ok_or(SaveImportError::InvalidFormat)?;
        if envelope.len() < 9 || &envelope[0..4] != EXPORT_MAGIC {
            return Err(SaveImportError::InvalidFormat);
        }
        if envelope[4] != EXPORT_VERSION {
            return Err(SaveImportError::UnsupportedVersion);
        }
        let expected_crc = u32::from_le_bytes([envelope[5], envelope[6], envelope[7], envelope[8]]);
        let compressed = &envelope[9..];
        if crc32_ieee(compressed) != expected_crc {
            return Err(SaveImportError::BadChecksum);
        }
        let payload = miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(
            compressed,
            EXPORT_MAX_INFLATED_LEN,
        )
        .map_err(|_| SaveImportError::DecodeFailed)?;
        Self::decode_payload(&payload)
    }
}

#[cfg(test)]
mod codec_tests {
    use super::*;

    #[test]
    fn ieee_crc32_matches_standard_check_vector() {
        assert_eq!(crc32_ieee(b"123456789"), 0xCBF4_3926);
    }

    #[test]
    fn base64url_roundtrips_all_remainders() {
        for len in 0..=16usize {
            let data: Vec<u8> = (0..len).map(|i| (i * 37 + 13) as u8).collect();
            let enc = b64url_encode(&data);
            assert!(!enc.contains('+'));
            assert!(!enc.contains('/'));
            assert!(!enc.contains('='));
            assert_eq!(b64url_decode(&enc), Some(data));
        }
    }
}
