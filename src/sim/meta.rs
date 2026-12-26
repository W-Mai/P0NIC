//! Out-of-run progression: fixed-size counters, unlock rules, Isaac-style
//! discovery weighting, achievement settlement and the codex read interface.
//! No dynamic allocation: every table is a fixed array sized by the data IDs.

use crate::data::{
    ACH_COUNT, ACHIEVEMENTS, AchCond, AchReward, CharacterId, EnemyId, ItemId, RunStat, UnlockRule,
    WeaponId, char_unlock, item_unlock, weapon_unlock,
};
use crate::sim::{Phase, Rng, Sim, SimEvent};

const ITEM_WORDS: usize = ItemId::COUNT.div_ceil(64);
// Versions 2–7 have three parallel item arrays followed by the weapon
// counters. Keep those offsets stable. Version 8 appends the new record
// after the history, and only once the reward has actually been seen.
const LEGACY_ITEMS: usize = 808;
// Versions 2–10 end the in-line enemy table at ProdOutage. Version 11
// appends later counters after the overtime board, leaving old offsets intact.
const LEGACY_ENEMIES: usize = 53;
const _: () = assert!(EnemyId::CrossClock as usize == LEGACY_ENEMIES);
// Versions 2–11 share the same inline weapon columns. Append later gear
// counters in pairs after the v11 enemy table, including in resumed games.
const LEGACY_WEAPONS: usize = 308;
const _: () = assert!(
    ItemId::Disclaimer as usize == LEGACY_ITEMS
        && ItemId::SkyCity as usize == LEGACY_ITEMS + 1
        && ItemId::VaultScanner as usize == LEGACY_ITEMS + 2
        && ItemId::COUNT == LEGACY_ITEMS + 5
        && WeaponId::LevitationStone as usize == LEGACY_WEAPONS
        && WeaponId::COUNT == LEGACY_WEAPONS + 1
);
const WEAPON_WORDS: usize = WeaponId::COUNT.div_ceil(64);
const CHAR_WORDS: usize = CharacterId::COUNT.div_ceil(64);
const ACH_WORDS: usize = ACH_COUNT.div_ceil(64);

/// Maximum number of recent runs preserved in `MetaState::history`.
pub const HISTORY_CAP: usize = 10;
pub const HIST_FLAG_TOWER: u8 = 1 << 0;
pub const HIST_FLAG_TAINTED: u8 = 1 << 1;
pub const HIST_FLAG_DAILY: u8 = 1 << 2;
pub const HIST_FLAG_VICTORY: u8 = 1 << 3;
pub const HIST_FLAG_CLOCK_OUT: u8 = 1 << 4;
pub const HIST_FLAG_SURVIVED: u8 = 1 << 5;
pub const OT_CAP: usize = 5;

/// Career Stamp Card ("大厂履历印章纸") completion bits per hero.
pub const STAMP_TOWER_4F: u8 = 1 << 0;
pub const STAMP_5F_NASDAQ: u8 = 1 << 1;
pub const STAMP_404_VOID: u8 = 1 << 2;
pub const STAMP_B2_DROP_DB: u8 = 1 << 3;
pub const STAMP_DANGER_4: u8 = 1 << 4;
pub const STAMP_CLEAN_ARCH: u8 = 1 << 5;
pub const STAMP_BOSS_RUSH: u8 = 1 << 6;

/// Codec v15 Office Rumor discovery bits (`MetaState::rumors_mask`).
pub const RUMOR_BIT_ANGEL_PANTRY: u16 = 1 << 0;
pub const RUMOR_BIT_BLACK_MARKET: u16 = 1 << 1;
pub const RUMOR_BIT_CLOSED_LOOP: u16 = 1 << 2;
pub const RUMOR_BIT_TRANSFORMED: u16 = 1 << 3;
pub const RUMOR_BIT_SHOP_ROBBED: u16 = 1 << 4;
pub const RUMOR_BIT_TAINTED_CLOSET: u16 = 1 << 5;

/// Compact zero-heap record of one finished run (newest lives at index 0).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RunHistoryEntry {
    pub character: u8,
    pub mode_flags: u8,
    /// Tower floor reached (`1..=7`) in Tower mode, or wave reached in Classic mode.
    pub reached: u16,
    pub kills: u32,
    pub ending: u8,
    pub score: u32,
}

/// Deterministic daily fixed-seed Tower of Crunch configuration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DailySpec {
    pub day_code: u32,
    pub seed: u64,
    pub character: CharacterId,
    pub weapon: WeaponId,
    pub danger: u8,
    pub tainted: bool,
}

/// Convert whole days since Unix epoch (1970-01-01) into `YYYYMMDD` (`u32`).
pub const fn day_code_from_unix_days(days_since_epoch: i64) -> u32 {
    let z = days_since_epoch + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = (y + if m <= 2 { 1 } else { 0 }) as u32;
    year * 10_000 + (m as u32) * 100 + (d as u32)
}

/// Current UTC calendar day code (`YYYYMMDD`) across both Desktop and WebAssembly.
#[cfg(not(target_arch = "wasm32"))]
pub fn daily_day_code() -> u32 {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    day_code_from_unix_days(secs / 86_400)
}

/// Current UTC calendar day code (`YYYYMMDD`) on WebAssembly via `Date.now()`.
#[cfg(target_arch = "wasm32")]
pub fn daily_day_code() -> u32 {
    use wasm_bindgen::prelude::wasm_bindgen;
    #[wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_namespace = Date)]
        fn now() -> f64;
    }
    let days = (now() as i64).div_euclid(86_400_000);
    day_code_from_unix_days(days.max(0))
}

const fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

/// Deterministic daily Tower challenge loadout + fixed seed for `day_code` (`YYYYMMDD`).
pub fn daily_challenge_spec(day_code: u32) -> DailySpec {
    let seed = splitmix64(u64::from(day_code) ^ 0x5030_4E49_435F_4441).max(1);
    let h1 = splitmix64(seed ^ 0x1337_CAFE_BABE_0001);
    let h2 = splitmix64(seed ^ 0x1337_CAFE_BABE_0002);
    // Reduce in u64 before narrowing the index. usize is only 32 bits on Web.
    let character = CharacterId::ALL[(h1 % CharacterId::COUNT as u64) as usize];
    let starters = character.def().start_weapons;
    let weapon = starters[(h2 % starters.len() as u64) as usize];
    let tainted = day_code.is_multiple_of(5);
    DailySpec {
        day_code,
        seed,
        character,
        weapon,
        danger: 2,
        tainted,
    }
}

/// Persistent meta progression. Copyable, fixed-size, zero heap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MetaState {
    pub runs: u32,
    pub wins: u32,
    pub playtime_ms: u64,
    pub best_wave: u32,
    pub boss_kills: u32,
    pub no_dmg_waves: u32,
    pub graze: u32,
    pub total_damage: u32,
    pub total_taken: u32,
    /// v9 keeps individual records. Never pool partial streaks across runs.
    pub run_best: [u32; RunStat::COUNT],
    pub materials_earned: u32,
    pub item_count: [u16; ItemId::COUNT],
    pub item_max_level: [u8; ItemId::COUNT],
    pub item_last_run: [u32; ItemId::COUNT],
    pub weapon_count: [u16; WeaponId::COUNT],
    pub weapon_max_level: [u8; WeaponId::COUNT],
    pub weapon_last_run: [u32; WeaponId::COUNT],
    pub enemy_seen: [u16; EnemyId::COUNT],
    pub enemy_kills: [u32; EnemyId::COUNT],
    pub char_runs: [u16; CharacterId::COUNT],
    pub char_wins: [u16; CharacterId::COUNT],
    pub char_best: [u16; CharacterId::COUNT],
    pub ach: [u64; ACH_WORDS],
    pub granted_items: [u64; ITEM_WORDS],
    pub granted_weapons: [u64; WEAPON_WORDS],
    pub granted_chars: [u64; CHAR_WORDS],
    /// Bitmask of unlocked `EndingId` values (bit `ending.bit()`).
    pub endings: u64,
    /// Codec v4 progression counters (Tower of Crunch, Debt Collectors & OOM Supernovas).
    pub tower_best_floor: u8,
    pub tower_best_lap: u8,
    pub collectors_slain_total: u32,
    pub max_debt_survived: u8,
    pub oom_fusions_total: u32,
    /// Codec v5 bitmask of unlocked Tainted Heroes (`1u32 << character as u32`).
    pub tainted_unlocked: u32,
    /// Codec v6 last-played run configuration for 1-click Quick Deploy.
    /// `last_mode`: `0` = unset (defaults to Tower of Crunch), `1` = Classic, `2` = Tower.
    pub last_mode: u8,
    pub last_character: u8,
    pub last_weapon: u8,
    pub last_danger: u8,
    pub last_tainted: bool,
    /// Codec v7 Daily Tower challenge records & recent 10-run history ring buffer.
    pub daily_best_day: u32,
    pub daily_best_score: u32,
    pub daily_cleared_day: u32,
    /// Only banked optional shifts, sorted by kills. Outside normal run scores.
    pub overtime: [u32; OT_CAP],
    pub history_len: u8,
    pub history: [RunHistoryEntry; HISTORY_CAP],
    /// Codec v14 per-character Career Stamp Card bitmasks (`STAMP_*`).
    pub char_stamps: [u8; CharacterId::COUNT],
    /// Codec v15 discovered Office Rumor bitmask (`RUMOR_BIT_*`; excluded from `MetaState::hash`).
    pub rumors_mask: u16,
    /// Codec v16 Endless Overtime & KPI Protocol high-water records (excluded from `MetaState::hash`).
    pub best_endless_lap: u8,
    pub best_endless_floor: u8,
    pub best_protocol_heat: u8,
    pub best_peak_dps: u32,
}

impl Default for MetaState {
    fn default() -> Self {
        Self {
            runs: 0,
            wins: 0,
            playtime_ms: 0,
            best_wave: 0,
            boss_kills: 0,
            no_dmg_waves: 0,
            graze: 0,
            total_damage: 0,
            total_taken: 0,
            run_best: [0; RunStat::COUNT],
            materials_earned: 0,
            item_count: [0; ItemId::COUNT],
            item_max_level: [0; ItemId::COUNT],
            item_last_run: [0; ItemId::COUNT],
            weapon_count: [0; WeaponId::COUNT],
            weapon_max_level: [0; WeaponId::COUNT],
            weapon_last_run: [0; WeaponId::COUNT],
            enemy_seen: [0; EnemyId::COUNT],
            enemy_kills: [0; EnemyId::COUNT],
            char_runs: [0; CharacterId::COUNT],
            char_wins: [0; CharacterId::COUNT],
            char_best: [0; CharacterId::COUNT],
            ach: [0; ACH_WORDS],
            granted_items: [0; ITEM_WORDS],
            granted_weapons: [0; WEAPON_WORDS],
            granted_chars: [0; CHAR_WORDS],
            endings: 0,
            tower_best_floor: 0,
            tower_best_lap: 0,
            collectors_slain_total: 0,
            max_debt_survived: 0,
            oom_fusions_total: 0,
            tainted_unlocked: 0,
            last_mode: 0,
            last_character: 0,
            last_weapon: 0,
            last_danger: 0,
            last_tainted: false,
            daily_best_day: 0,
            daily_best_score: 0,
            daily_cleared_day: 0,
            overtime: [0; OT_CAP],
            history_len: 0,
            history: [RunHistoryEntry::default(); HISTORY_CAP],
            char_stamps: [0; CharacterId::COUNT],
            rumors_mask: 0,
            best_endless_lap: 0,
            best_endless_floor: 0,
            best_protocol_heat: 0,
            best_peak_dps: 0,
        }
    }
}

impl MetaState {
    pub const fn has_ending(&self, ending: crate::sim::EndingId) -> bool {
        (self.endings & (1u64 << ending.bit())) != 0
    }

    pub fn record_ending(&mut self, ending: crate::sim::EndingId) {
        self.endings |= 1u64 << ending.bit();
    }

    pub const fn endings_count(&self) -> u8 {
        self.endings.count_ones() as u8
    }

    pub const fn has_tainted(&self, character: CharacterId) -> bool {
        (self.tainted_unlocked & (1u32 << (character as u32))) != 0
    }

    pub const fn char_stamps(&self, character: CharacterId) -> u8 {
        self.char_stamps[character as usize]
    }

    pub fn record_stamps(&mut self, character: CharacterId, mask: u8) {
        self.char_stamps[character as usize] |= mask;
    }

    pub fn unlock_tainted(&mut self, character: CharacterId) -> bool {
        let bit = 1u32 << (character as u32);
        let was_locked = (self.tainted_unlocked & bit) == 0;
        self.tainted_unlocked |= bit;
        was_locked
    }

    pub const fn tainted_count(&self) -> u8 {
        self.tainted_unlocked.count_ones() as u8
    }

    /// Prepend one finished run into the fixed 10-slot career history ring buffer.
    pub fn push_history(&mut self, entry: RunHistoryEntry) {
        for i in (1..HISTORY_CAP).rev() {
            self.history[i] = self.history[i - 1];
        }
        self.history[0] = entry;
        self.history_len = self.history_len.saturating_add(1).min(HISTORY_CAP as u8);
    }

    /// Record a Daily Tower attempt for `day_code` (`YYYYMMDD`), tracking best score & clear.
    pub fn record_daily_result(&mut self, day_code: u32, score: u32, victory: bool) {
        // Finishing an older challenge cannot displace a newer day's record.
        if self.daily_best_day < day_code {
            self.daily_best_day = day_code;
            self.daily_best_score = score;
        } else if self.daily_best_day == day_code {
            self.daily_best_score = self.daily_best_score.max(score);
        }
        if victory {
            self.daily_cleared_day = self.daily_cleared_day.max(day_code);
        }
    }

    pub const fn daily_cleared_on(&self, day_code: u32) -> bool {
        self.daily_cleared_day == day_code
    }

    pub const fn daily_best_on(&self, day_code: u32) -> u32 {
        if self.daily_best_day == day_code {
            self.daily_best_score
        } else {
            0
        }
    }

    /// Number of completed achievements across the save.
    pub fn ach_done_count(&self) -> usize {
        (0..ACH_COUNT).filter(|&a| self.ach_done(a as u16)).count()
    }

    /// Overall codex discovery percentage (`0..=100`) across items, weapons, enemies and heroes.
    pub fn codex_pct(&self) -> u8 {
        let items_seen = self.item_count.iter().filter(|&&c| c > 0).count();
        let weapons_seen = self.weapon_count.iter().filter(|&&c| c > 0).count();
        let enemies_seen = self.enemy_seen.iter().filter(|&&c| c > 0).count();
        let heroes_seen = self.char_runs.iter().filter(|&&c| c > 0).count();
        let total = ItemId::COUNT + WeaponId::COUNT + EnemyId::COUNT + CharacterId::COUNT;
        let seen = items_seen + weapons_seen + enemies_seen + heroes_seen;
        if total == 0 {
            return 0;
        }
        ((seen * 100) / total).min(100) as u8
    }
}

fn bit(words: &[u64], i: usize) -> bool {
    words[i / 64] & (1u64 << (i % 64)) != 0
}

/// One thing a finished run opened up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unlock {
    Hero(CharacterId),
    Weapon(WeaponId),
    Item(ItemId),
}

/// How many unlocks a results screen names one by one.
pub const UNLOCKS_SHOWN: usize = 3;
const _: () = assert!(UNLOCKS_SHOWN == 3);

/// What a finished run opened up: the first few by name, and how many in all.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Unlocks {
    pub shown: [Option<Unlock>; UNLOCKS_SHOWN],
    pub total: u16,
}

impl Unlocks {
    fn push(&mut self, unlock: Unlock) {
        if let Some(slot) = self.shown.iter_mut().find(|slot| slot.is_none()) {
            *slot = Some(unlock);
        }
        self.total = self.total.saturating_add(1);
    }
}
fn set_bit(words: &mut [u64], i: usize) {
    words[i / 64] |= 1u64 << (i % 64);
}

/// Little-endian read cursor for the compact codec.
struct Cur<'a> {
    b: &'a [u8],
    c: usize,
}
impl Cur<'_> {
    fn u8(&mut self) -> Option<u8> {
        let v = *self.b.get(self.c)?;
        self.c += 1;
        Some(v)
    }
    fn u16(&mut self) -> Option<u16> {
        let s = self.b.get(self.c..self.c + 2)?;
        self.c += 2;
        Some(u16::from_le_bytes(s.try_into().ok()?))
    }
    fn u32(&mut self) -> Option<u32> {
        let s = self.b.get(self.c..self.c + 4)?;
        self.c += 4;
        Some(u32::from_le_bytes(s.try_into().ok()?))
    }
    fn u64(&mut self) -> Option<u64> {
        let s = self.b.get(self.c..self.c + 8)?;
        self.c += 8;
        Some(u64::from_le_bytes(s.try_into().ok()?))
    }
}

/// Per-run context handed to achievement settlement.
pub struct RunCtx<'a> {
    pub character: CharacterId,
    pub wave: u32,
    pub kills: u32,
    pub victory: bool,
    pub time_ms: u64,
    pub damage: u32,
    pub taken: u32,
    pub items: &'a [(ItemId, u8)],
    pub max_item_level: u8,
    pub no_dmg: bool,
}

impl MetaState {
    // ---- codex read interface (for UI) ----
    pub fn item_discovered(&self, i: ItemId) -> bool {
        self.item_count[i as usize] > 0
    }
    pub fn item_acquires(&self, i: ItemId) -> u16 {
        self.item_count[i as usize]
    }
    pub fn item_max_level(&self, i: ItemId) -> u8 {
        self.item_max_level[i as usize]
    }
    pub fn weapon_discovered(&self, w: WeaponId) -> bool {
        self.weapon_count[w as usize] > 0
    }
    pub fn weapon_acquires(&self, w: WeaponId) -> u16 {
        self.weapon_count[w as usize]
    }
    pub fn weapon_max_level(&self, w: WeaponId) -> u8 {
        self.weapon_max_level[w as usize]
    }
    pub fn enemy_seen(&self, e: EnemyId) -> u16 {
        self.enemy_seen[e as usize]
    }
    pub fn enemy_kills(&self, e: EnemyId) -> u32 {
        self.enemy_kills[e as usize]
    }
    pub fn char_runs(&self, c: CharacterId) -> u16 {
        self.char_runs[c as usize]
    }
    pub fn char_wins(&self, c: CharacterId) -> u16 {
        self.char_wins[c as usize]
    }
    pub fn char_best(&self, c: CharacterId) -> u16 {
        self.char_best[c as usize]
    }
    pub fn ach_done(&self, a: u16) -> bool {
        bit(&self.ach, a as usize)
    }
    pub fn discovered_items(&self) -> u32 {
        self.item_count.iter().filter(|&&c| c > 0).count() as u32
    }

    /// Current progress / target for an achievement condition.
    pub fn ach_progress(&self, a: u16) -> (u32, u32) {
        let cond = ACHIEVEMENTS[a as usize].cond;
        let cur = match cond {
            AchCond::Kills(_) => self
                .enemy_kills
                .iter()
                .copied()
                .fold(0u32, u32::saturating_add),
            AchCond::Wave(_) => self.best_wave,
            AchCond::Time(_) => (self.playtime_ms / 1000) as u32,
            AchCond::Boss(_) => self.boss_kills,
            AchCond::NoDmgWave(_) => self.no_dmg_waves,
            AchCond::Items(_) => 0,
            AchCond::ItemLevel(_) => self.item_max_level.iter().copied().max().unwrap_or(0) as u32,
            AchCond::Discover(_) => self.discovered_items(),
            AchCond::Runs(_) => self.runs,
            AchCond::Wins(_) => self.wins,
            AchCond::Damage(_) => self.total_damage,
            AchCond::Taken(_) => self.total_taken,
            AchCond::Graze(_) => self.graze,
            AchCond::Combo(..) | AchCond::WinWith(_) => 0,
            AchCond::Materials(_) => self.materials_earned,
            AchCond::Run(stat, _) => self.run_best[stat as usize],
        };
        let target = match cond {
            AchCond::Kills(t)
            | AchCond::Wave(t)
            | AchCond::Time(t)
            | AchCond::Boss(t)
            | AchCond::NoDmgWave(t)
            | AchCond::Items(t)
            | AchCond::Discover(t)
            | AchCond::Runs(t)
            | AchCond::Wins(t)
            | AchCond::Damage(t)
            | AchCond::Taken(t)
            | AchCond::Graze(t) => t,
            AchCond::ItemLevel(t) => t as u32,
            AchCond::Combo(..) | AchCond::WinWith(_) => 1,
            AchCond::Materials(t) | AchCond::Run(_, t) => t,
        };
        // Older profiles can have an unlock without its underlying score.
        (
            if self.ach_done(a) {
                cur.max(target)
            } else {
                cur
            },
            target,
        )
    }

    // ---- unlocks + discovery weighting ----
    pub fn item_unlocked(&self, i: ItemId) -> bool {
        if i == ItemId::Disclaimer {
            return self.item_discovered(i);
        }
        if bit(&self.granted_items, i as usize) {
            return true;
        }
        self.rule_met(item_unlock(i))
    }
    pub fn weapon_unlocked(&self, w: WeaponId) -> bool {
        if bit(&self.granted_weapons, w as usize) {
            return true;
        }
        self.rule_met(weapon_unlock(w))
    }
    pub fn char_unlocked(&self, c: CharacterId) -> bool {
        if bit(&self.granted_chars, c as usize) {
            return true;
        }
        self.rule_met(char_unlock(c))
    }
    fn rule_met(&self, r: UnlockRule) -> bool {
        match r {
            UnlockRule::Always => true,
            UnlockRule::Runs(n) => self.runs >= n,
            UnlockRule::Ach(a) => self.ach_done(a),
            UnlockRule::Boss(n) => self.boss_kills >= n,
            UnlockRule::Discover(n) => self.discovered_items() >= n,
        }
    }

    /// What `before` had locked and `self` has open: heroes first, then
    /// weapons, then items.
    pub fn unlocks_since(&self, before: &Self) -> Unlocks {
        let mut out = Unlocks::default();
        for c in CharacterId::ALL {
            if !before.char_unlocked(c) && self.char_unlocked(c) {
                out.push(Unlock::Hero(c));
            }
        }
        for w in WeaponId::ALL {
            if !before.weapon_unlocked(w) && self.weapon_unlocked(w) {
                out.push(Unlock::Weapon(w));
            }
        }
        for i in ItemId::ALL {
            if !before.item_unlocked(i) && self.item_unlocked(i) {
                out.push(Unlock::Item(i));
            }
        }
        out
    }

    /// Isaac-style weight (x10): unseen unlocked x2.5, recent x2, else x1.
    pub fn item_weight(&self, i: ItemId) -> u32 {
        // The collector's trophy never enters a random pool, even once met.
        if i == ItemId::Disclaimer || !self.item_unlocked(i) {
            return 0;
        }
        let c = self.item_count[i as usize];
        if c == 0 {
            25
        } else if self.runs.saturating_sub(self.item_last_run[i as usize]) <= 3 {
            20
        } else {
            10
        }
    }
    pub fn weapon_weight(&self, w: WeaponId) -> u32 {
        if !self.weapon_unlocked(w) {
            return 0;
        }
        let c = self.weapon_count[w as usize];
        if c == 0 {
            25
        } else if self.runs.saturating_sub(self.weapon_last_run[w as usize]) <= 3 {
            20
        } else {
            10
        }
    }

    // ---- recording ----
    pub fn record_item(&mut self, i: ItemId, tier: u8) {
        let k = i as usize;
        self.item_count[k] = self.item_count[k].saturating_add(1);
        self.item_max_level[k] = self.item_max_level[k].max(tier);
        self.item_last_run[k] = self.runs;
    }
    pub fn record_weapon(&mut self, w: WeaponId, tier: u8) {
        let k = w as usize;
        self.weapon_count[k] = self.weapon_count[k].saturating_add(1);
        self.weapon_max_level[k] = self.weapon_max_level[k].max(tier);
        self.weapon_last_run[k] = self.runs;
    }
    pub fn record_enemy_seen(&mut self, e: EnemyId) {
        let k = e as usize;
        self.enemy_seen[k] = self.enemy_seen[k].saturating_add(1);
    }
    pub fn record_enemy_kill(&mut self, e: EnemyId, boss: bool) {
        let k = e as usize;
        self.enemy_kills[k] = self.enemy_kills[k].saturating_add(1);
        if boss {
            self.boss_kills = self.boss_kills.saturating_add(1);
        }
    }
    pub fn record_graze(&mut self) {
        self.graze = self.graze.saturating_add(1);
    }

    /// Fold a finished run into the counters.
    pub fn record_run_end(&mut self, ctx: &RunCtx<'_>) {
        self.runs = self.runs.saturating_add(1);
        if ctx.victory {
            self.wins = self.wins.saturating_add(1);
        }
        self.playtime_ms = self.playtime_ms.saturating_add(ctx.time_ms);
        self.best_wave = self.best_wave.max(ctx.wave);
        self.total_damage = self.total_damage.saturating_add(ctx.damage);
        self.total_taken = self.total_taken.saturating_add(ctx.taken);
        if ctx.no_dmg {
            self.no_dmg_waves = self.no_dmg_waves.saturating_add(1);
        }
        let c = ctx.character as usize;
        self.char_runs[c] = self.char_runs[c].saturating_add(1);
        if ctx.victory {
            self.char_wins[c] = self.char_wins[c].saturating_add(1);
        }
        self.char_best[c] = self.char_best[c].max(ctx.wave.min(u16::MAX as u32) as u16);
    }

    /// Settle achievements; returns a bitmap of newly achieved ids.
    pub fn settle_achievements(&mut self, ctx: &RunCtx<'_>) -> [u64; ACH_WORDS] {
        self.settle_loadout(ctx, ctx.items.len(), |id| {
            ctx.items.iter().any(|&(i, _)| i == id)
        })
    }

    fn settle_loadout(
        &mut self,
        ctx: &RunCtx<'_>,
        item_count: usize,
        owns: impl Fn(ItemId) -> bool,
    ) -> [u64; ACH_WORDS] {
        let mut newly = [0u64; ACH_WORDS];
        for (a, def) in ACHIEVEMENTS.iter().enumerate() {
            if self.ach_done(a as u16) {
                continue;
            }
            let met = match def.cond {
                AchCond::Kills(t) => {
                    self.enemy_kills
                        .iter()
                        .copied()
                        .fold(0u32, u32::saturating_add)
                        >= t
                }
                AchCond::Wave(t) => ctx.wave >= t,
                AchCond::Time(t) => (self.playtime_ms / 1000) as u32 >= t,
                AchCond::Boss(t) => self.boss_kills >= t,
                AchCond::NoDmgWave(t) => self.no_dmg_waves >= t,
                AchCond::Items(t) => item_count as u32 >= t,
                AchCond::ItemLevel(t) => ctx.max_item_level >= t,
                AchCond::Discover(t) => self.discovered_items() >= t,
                AchCond::Runs(t) => self.runs >= t,
                AchCond::Wins(t) => self.wins >= t,
                AchCond::Damage(t) => self.total_damage >= t,
                AchCond::Taken(t) => self.total_taken >= t,
                AchCond::Graze(t) => self.graze >= t,
                AchCond::Combo(x, y) => owns(x) && owns(y),
                AchCond::WinWith(i) => ctx.victory && owns(i),
                AchCond::Materials(t) => self.materials_earned >= t,
                AchCond::Run(stat, t) => self.run_best[stat as usize] >= t,
            };
            if met {
                set_bit(&mut self.ach, a);
                set_bit(&mut newly, a);
                match def.reward {
                    AchReward::None => {}
                    AchReward::Item(i) => set_bit(&mut self.granted_items, i as usize),
                    AchReward::Weapon(w) => set_bit(&mut self.granted_weapons, w as usize),
                    AchReward::Character(c) => set_bit(&mut self.granted_chars, c as usize),
                }
            }
        }
        newly
    }

    /// A stable hash of the meta state, used to seed the independent run RNG.
    pub fn hash(&self) -> u64 {
        let mut h: u64 = 0x9E37_79B9_7F4A_7C15;
        let mut mix = |v: u64| {
            h ^= v.wrapping_mul(0x1000_0000_01b3);
            h = h.rotate_left(27).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        };
        mix(self.runs as u64);
        mix(self.wins as u64);
        mix(self.best_wave as u64);
        mix(self.discovered_items() as u64);
        for w in self.ach {
            mix(w);
        }
        for w in self.granted_items {
            mix(w);
        }
        h
    }

    pub(crate) fn bank_overtime(&mut self, kills: u32) -> bool {
        let Some(i) = self.overtime.iter().position(|&n| n < kills) else {
            return false;
        };
        self.overtime[i..].rotate_right(1);
        self.overtime[i] = kills;
        true
    }

    // ---- compact versioned codec ----
    pub fn encode(&self) -> Vec<u8> {
        let mut v = Vec::new();
        let extra = self.item_count[LEGACY_ITEMS] != 0
            || self.item_max_level[LEGACY_ITEMS] != 0
            || self.item_last_run[LEGACY_ITEMS] != 0;
        let a = ItemId::SkyCity as usize;
        let b = WeaponId::LevitationStone as usize;
        let has_v18 = self.best_endless_lap != 0
            || self.best_endless_floor != 0
            || self.best_protocol_heat != 0
            || self.best_peak_dps != 0;
        let has_rumors = has_v18 || self.rumors_mask != 0;
        let has_stamps = has_rumors || self.char_stamps.iter().any(|&s| s != 0);
        let survey = has_stamps
            || (ItemId::VaultScanner as usize..ItemId::COUNT).any(|i| {
                self.item_count[i] != 0 || self.item_max_level[i] != 0 || self.item_last_run[i] != 0
            });
        let airborne = survey
            || self.item_count[a] != 0
            || self.item_max_level[a] != 0
            || self.item_last_run[a] != 0
            || self.weapon_count[b] != 0
            || self.weapon_max_level[b] != 0
            || self.weapon_last_run[b] != 0;
        let new_enemies = airborne
            || (LEGACY_ENEMIES..EnemyId::COUNT)
                .any(|i| self.enemy_seen[i] != 0 || self.enemy_kills[i] != 0);
        let shifts = new_enemies || self.overtime[0] > 0;
        let records = shifts || self.materials_earned > 0 || self.run_best.iter().any(|&n| n > 0);
        v.push(if has_v18 {
            16
        } else if has_rumors {
            15
        } else if has_stamps {
            14
        } else if survey {
            13
        } else if airborne {
            12
        } else if new_enemies {
            11
        } else if shifts {
            10
        } else if records {
            9
        } else if extra {
            8
        } else {
            7
        });
        v.extend_from_slice(&self.runs.to_le_bytes());
        v.extend_from_slice(&self.wins.to_le_bytes());
        v.extend_from_slice(&self.playtime_ms.to_le_bytes());
        v.extend_from_slice(&self.best_wave.to_le_bytes());
        v.extend_from_slice(&self.boss_kills.to_le_bytes());
        v.extend_from_slice(&self.no_dmg_waves.to_le_bytes());
        v.extend_from_slice(&self.graze.to_le_bytes());
        v.extend_from_slice(&self.total_damage.to_le_bytes());
        v.extend_from_slice(&self.total_taken.to_le_bytes());
        for x in &self.item_count[..LEGACY_ITEMS] {
            v.extend_from_slice(&x.to_le_bytes());
        }
        v.extend_from_slice(&self.item_max_level[..LEGACY_ITEMS]);
        for x in &self.item_last_run[..LEGACY_ITEMS] {
            v.extend_from_slice(&x.to_le_bytes());
        }
        for x in &self.weapon_count[..LEGACY_WEAPONS] {
            v.extend_from_slice(&x.to_le_bytes());
        }
        v.extend_from_slice(&self.weapon_max_level[..LEGACY_WEAPONS]);
        for x in &self.weapon_last_run[..LEGACY_WEAPONS] {
            v.extend_from_slice(&x.to_le_bytes());
        }
        for x in &self.enemy_seen[..LEGACY_ENEMIES] {
            v.extend_from_slice(&x.to_le_bytes());
        }
        for x in &self.enemy_kills[..LEGACY_ENEMIES] {
            v.extend_from_slice(&x.to_le_bytes());
        }
        for x in self.char_runs {
            v.extend_from_slice(&x.to_le_bytes());
        }
        for x in self.char_wins {
            v.extend_from_slice(&x.to_le_bytes());
        }
        for x in self.char_best {
            v.extend_from_slice(&x.to_le_bytes());
        }
        for x in self.ach {
            v.extend_from_slice(&x.to_le_bytes());
        }
        for x in self.granted_items {
            v.extend_from_slice(&x.to_le_bytes());
        }
        for x in self.granted_weapons {
            v.extend_from_slice(&x.to_le_bytes());
        }
        for x in self.granted_chars {
            v.extend_from_slice(&x.to_le_bytes());
        }
        v.extend_from_slice(&self.endings.to_le_bytes());
        v.push(self.tower_best_floor);
        v.push(self.tower_best_lap);
        v.extend_from_slice(&self.collectors_slain_total.to_le_bytes());
        v.push(self.max_debt_survived);
        v.extend_from_slice(&self.oom_fusions_total.to_le_bytes());
        v.extend_from_slice(&self.tainted_unlocked.to_le_bytes());
        v.push(self.last_mode);
        v.push(self.last_character);
        v.push(self.last_weapon);
        v.push(self.last_danger);
        v.push(u8::from(self.last_tainted));
        v.extend_from_slice(&self.daily_best_day.to_le_bytes());
        v.extend_from_slice(&self.daily_best_score.to_le_bytes());
        v.extend_from_slice(&self.daily_cleared_day.to_le_bytes());
        let hlen = usize::from(self.history_len).min(HISTORY_CAP);
        v.push(hlen as u8);
        for e in self.history.iter().take(hlen) {
            v.push(e.character);
            v.push(e.mode_flags);
            v.extend_from_slice(&e.reached.to_le_bytes());
            v.extend_from_slice(&e.kills.to_le_bytes());
            v.push(e.ending);
            v.extend_from_slice(&e.score.to_le_bytes());
        }
        if extra || records {
            v.extend_from_slice(&self.item_count[LEGACY_ITEMS].to_le_bytes());
            v.push(self.item_max_level[LEGACY_ITEMS]);
            v.extend_from_slice(&self.item_last_run[LEGACY_ITEMS].to_le_bytes());
        }
        if records {
            v.extend_from_slice(&self.materials_earned.to_le_bytes());
            v.push(RunStat::COUNT as u8);
            for score in self.run_best {
                v.extend_from_slice(&score.to_le_bytes());
            }
        }
        if shifts {
            for n in self.overtime {
                v.extend_from_slice(&n.to_le_bytes());
            }
        }
        if new_enemies {
            v.push((EnemyId::COUNT - LEGACY_ENEMIES) as u8);
            for i in LEGACY_ENEMIES..EnemyId::COUNT {
                v.extend_from_slice(&self.enemy_seen[i].to_le_bytes());
                v.extend_from_slice(&self.enemy_kills[i].to_le_bytes());
            }
        }
        if airborne {
            v.extend_from_slice(&self.item_count[a].to_le_bytes());
            v.push(self.item_max_level[a]);
            v.extend_from_slice(&self.item_last_run[a].to_le_bytes());
            v.extend_from_slice(&self.weapon_count[b].to_le_bytes());
            v.push(self.weapon_max_level[b]);
            v.extend_from_slice(&self.weapon_last_run[b].to_le_bytes());
        }
        if survey {
            for i in ItemId::VaultScanner as usize..ItemId::COUNT {
                v.extend_from_slice(&self.item_count[i].to_le_bytes());
                v.push(self.item_max_level[i]);
                v.extend_from_slice(&self.item_last_run[i].to_le_bytes());
            }
        }
        if has_stamps {
            v.push(CharacterId::COUNT as u8);
            v.extend_from_slice(&self.char_stamps);
        }
        if has_rumors {
            v.extend_from_slice(&self.rumors_mask.to_le_bytes());
        }
        if has_v18 {
            v.push(self.best_endless_lap);
            v.push(self.best_endless_floor);
            v.push(self.best_protocol_heat);
            v.extend_from_slice(&self.best_peak_dps.to_le_bytes());
        }
        v
    }

    #[allow(clippy::field_reassign_with_default)]
    pub fn decode(b: &[u8]) -> Option<Self> {
        let ver = *b.first()?;
        if !(1..=16).contains(&ver) {
            return None;
        }
        let cn = if ver == 1 { 10 } else { CharacterId::COUNT };
        let inn = if ver == 1 { 800 } else { LEGACY_ITEMS };
        let wn = if ver == 1 { 300 } else { LEGACY_WEAPONS };
        let enn = if ver == 1 { 24 } else { LEGACY_ENEMIES };
        let mut cur = Cur { b, c: 1 };
        let mut m = Self::default();
        m.runs = cur.u32()?;
        m.wins = cur.u32()?;
        m.playtime_ms = cur.u64()?;
        m.best_wave = cur.u32()?;
        m.boss_kills = cur.u32()?;
        m.no_dmg_waves = cur.u32()?;
        m.graze = cur.u32()?;
        m.total_damage = cur.u32()?;
        m.total_taken = cur.u32()?;
        for x in m.item_count.iter_mut().take(inn) {
            *x = cur.u16()?;
        }
        for x in m.item_max_level.iter_mut().take(inn) {
            *x = cur.u8()?;
        }
        for x in m.item_last_run.iter_mut().take(inn) {
            *x = cur.u32()?;
        }
        for x in m.weapon_count.iter_mut().take(wn) {
            *x = cur.u16()?;
        }
        for x in m.weapon_max_level.iter_mut().take(wn) {
            *x = cur.u8()?;
        }
        for x in m.weapon_last_run.iter_mut().take(wn) {
            *x = cur.u32()?;
        }
        for x in m.enemy_seen.iter_mut().take(enn) {
            *x = cur.u16()?;
        }
        for x in m.enemy_kills.iter_mut().take(enn) {
            *x = cur.u32()?;
        }
        for x in m.char_runs.iter_mut().take(cn) {
            *x = cur.u16()?;
        }
        for x in m.char_wins.iter_mut().take(cn) {
            *x = cur.u16()?;
        }
        for x in m.char_best.iter_mut().take(cn) {
            *x = cur.u16()?;
        }
        for x in m.ach.iter_mut() {
            *x = cur.u64()?;
        }
        for x in m.granted_items.iter_mut() {
            *x = cur.u64()?;
        }
        for x in m.granted_weapons.iter_mut() {
            *x = cur.u64()?;
        }
        for x in m.granted_chars.iter_mut() {
            *x = cur.u64()?;
        }
        if ver >= 3 {
            m.endings = cur.u64()?;
        }
        if ver >= 4 {
            m.tower_best_floor = cur.u8()?;
            m.tower_best_lap = cur.u8()?;
            m.collectors_slain_total = cur.u32()?;
            m.max_debt_survived = cur.u8()?;
            m.oom_fusions_total = cur.u32()?;
        }
        if ver >= 5 {
            m.tainted_unlocked = cur.u32()?;
        }
        if ver >= 6 {
            m.last_mode = cur.u8()?;
            m.last_character = cur.u8()?;
            m.last_weapon = cur.u8()?;
            m.last_danger = cur.u8()?;
            m.last_tainted = cur.u8()? != 0;
        }
        if ver >= 7 {
            m.daily_best_day = cur.u32()?;
            m.daily_best_score = cur.u32()?;
            m.daily_cleared_day = cur.u32()?;
            let hlen = usize::from(cur.u8()?).min(HISTORY_CAP);
            m.history_len = hlen as u8;
            for entry in m.history.iter_mut().take(hlen) {
                *entry = RunHistoryEntry {
                    character: cur.u8()?,
                    mode_flags: cur.u8()?,
                    reached: cur.u16()?,
                    kills: cur.u32()?,
                    ending: cur.u8()?,
                    score: cur.u32()?,
                };
            }
        }
        if ver >= 8 {
            m.item_count[LEGACY_ITEMS] = cur.u16()?;
            m.item_max_level[LEGACY_ITEMS] = cur.u8()?;
            m.item_last_run[LEGACY_ITEMS] = cur.u32()?;
        }
        if ver >= 9 {
            m.materials_earned = cur.u32()?;
            let count = usize::from(cur.u8()?);
            for score in m.run_best.get_mut(..count)? {
                *score = cur.u32()?;
            }
        }
        if ver >= 10 {
            for n in &mut m.overtime {
                *n = cur.u32()?;
            }
            if !m.overtime.windows(2).all(|w| w[0] >= w[1]) {
                return None;
            }
        }
        if ver >= 11 {
            let count = usize::from(cur.u8()?);
            if count > EnemyId::COUNT - LEGACY_ENEMIES {
                return None;
            }
            for i in LEGACY_ENEMIES..LEGACY_ENEMIES + count {
                m.enemy_seen[i] = cur.u16()?;
                m.enemy_kills[i] = cur.u32()?;
            }
        }
        if ver >= 12 {
            let a = ItemId::SkyCity as usize;
            let b = WeaponId::LevitationStone as usize;
            m.item_count[a] = cur.u16()?;
            m.item_max_level[a] = cur.u8()?;
            m.item_last_run[a] = cur.u32()?;
            m.weapon_count[b] = cur.u16()?;
            m.weapon_max_level[b] = cur.u8()?;
            m.weapon_last_run[b] = cur.u32()?;
        }
        if ver >= 13 {
            for i in ItemId::VaultScanner as usize..ItemId::COUNT {
                m.item_count[i] = cur.u16()?;
                m.item_max_level[i] = cur.u8()?;
                m.item_last_run[i] = cur.u32()?;
            }
        }
        if ver >= 14 {
            let count = usize::from(cur.u8()?);
            if count > CharacterId::COUNT {
                return None;
            }
            for s in m.char_stamps.iter_mut().take(count) {
                *s = cur.u8()?;
            }
        }
        if ver >= 15 {
            m.rumors_mask = cur.u16()?;
        }
        if ver >= 16 {
            m.best_endless_lap = cur.u8()?;
            m.best_endless_floor = cur.u8()?;
            m.best_protocol_heat = cur.u8()?;
            m.best_peak_dps = cur.u32()?;
        }
        Some(m)
    }
}

impl Sim {
    /// Install the out-of-run snapshot and reseed the independent selection RNG.
    /// Deterministic custom-seed and Daily Tower runs keep their seed-derived
    /// `meta_rng` isolated from personal profile progression.
    pub fn set_meta(&mut self, meta: MetaState) {
        self.meta = meta;
        self.meta_start = meta;
        if !self.custom_seed && !self.daily_run {
            self.meta_rng = Rng::new(self.config.seed ^ meta.hash());
        }
    }

    fn sim_item_weight(&self, i: ItemId) -> u32 {
        if self.custom_seed || self.daily_run {
            if i == ItemId::Disclaimer { 0 } else { 1 }
        } else {
            self.meta.item_weight(i)
        }
    }

    fn sim_weapon_weight(&self, w: WeaponId) -> u32 {
        if self.custom_seed || self.daily_run {
            1
        } else {
            self.meta.weapon_weight(w)
        }
    }

    fn item_eligible(&self, i: ItemId) -> bool {
        // Bulk content enters only from wave 9, keeping waves 1-8 balance.
        if (i as usize) >= 93 && self.wave < 9 {
            return false;
        }
        if crate::data::RETIRED_ITEMS.contains(&i) {
            return false;
        }
        match i.def().owner {
            Some(o) => o == self.config.character,
            None => true,
        }
    }

    fn item_eligible_in_pool(&self, i: ItemId, pool: crate::data::ItemPool) -> bool {
        if crate::data::RETIRED_ITEMS.contains(&i) {
            return false;
        }
        if crate::data::item_pool(i) != pool {
            return false;
        }
        match i.def().owner {
            Some(o) => o == self.config.character,
            None => true,
        }
    }

    fn weapon_eligible(&self, w: WeaponId) -> bool {
        if (w as usize) >= 60 && self.wave < 9 {
            return false;
        }
        match w.def().owner {
            Some(o) => o == self.config.character,
            None => true,
        }
    }

    /// Discovery-weighted item pick restricted to one stratified [`ItemPool`].
    pub fn meta_pick_item_pool(&mut self, pool: crate::data::ItemPool) -> ItemId {
        self.meta_pick_item_except(pool, None)
    }

    /// Weight the eligible pool once, excluding the visible half of a
    /// rotating pedestal instead of drawing repeatedly until it changes.
    pub(super) fn meta_pick_item_except(
        &mut self,
        pool: crate::data::ItemPool,
        skip: Option<ItemId>,
    ) -> ItemId {
        let mut total = 0u32;
        for i in ItemId::ALL {
            if Some(i) != skip && self.item_eligible_in_pool(i, pool) {
                total += self.sim_item_weight(i);
            }
        }
        if total == 0 {
            return ItemId::LifeStone;
        }
        let mut roll = self.meta_rng.below(total);
        for i in ItemId::ALL {
            if Some(i) == skip || !self.item_eligible_in_pool(i, pool) {
                continue;
            }
            let w = self.sim_item_weight(i);
            if roll < w {
                return i;
            }
            roll -= w;
        }
        ItemId::LifeStone
    }

    /// Discovery-weighted item pick from one pool filtered by a target `TransformTag`
    /// (used by the 3-to-1 Refactor Bench to synthesize a matching lineage rule-breaker).
    pub fn meta_pick_rule_breaker_for_tag(&mut self, tag: crate::data::TransformTag) -> ItemId {
        let mut total = 0u32;
        for i in ItemId::ALL {
            if self.item_eligible_in_pool(i, crate::data::ItemPool::RuleBreaker)
                && crate::data::item_transform_tag(i) == Some(tag)
            {
                total += self.sim_item_weight(i);
            }
        }
        if total == 0 {
            return self.meta_pick_item_pool(crate::data::ItemPool::RuleBreaker);
        }
        let mut roll = self.meta_rng.below(total);
        for i in ItemId::ALL {
            if !self.item_eligible_in_pool(i, crate::data::ItemPool::RuleBreaker)
                || crate::data::item_transform_tag(i) != Some(tag)
            {
                continue;
            }
            let w = self.sim_item_weight(i);
            if roll < w {
                return i;
            }
            roll -= w;
        }
        self.meta_pick_item_pool(crate::data::ItemPool::RuleBreaker)
    }

    /// Discovery-weighted item pick from the independent meta RNG (late waves).
    pub fn meta_pick_item(&mut self) -> ItemId {
        let mut total = 0u32;
        for i in ItemId::ALL {
            if self.item_eligible(i) {
                total += self.sim_item_weight(i);
            }
        }
        if total == 0 {
            return ItemId::LifeStone;
        }
        let mut roll = self.meta_rng.below(total);
        for i in ItemId::ALL {
            if !self.item_eligible(i) {
                continue;
            }
            let w = self.sim_item_weight(i);
            if roll < w {
                return i;
            }
            roll -= w;
        }
        ItemId::LifeStone
    }

    pub fn meta_pick_weapon(&mut self) -> WeaponId {
        let mut total = 0u32;
        for w in WeaponId::ALL {
            if self.weapon_eligible(w) {
                total += self.sim_weapon_weight(w);
            }
        }
        if total == 0 {
            return WeaponId::ShortClub;
        }
        let mut roll = self.meta_rng.below(total);
        for w in WeaponId::ALL {
            if !self.weapon_eligible(w) {
                continue;
            }
            let wt = self.sim_weapon_weight(w);
            if roll < wt {
                return w;
            }
            roll -= wt;
        }
        WeaponId::ShortClub
    }

    /// Fold the run into meta, settle achievements, emit unlock events, and
    /// note what the run opened up.
    pub fn settle_meta(&mut self) {
        if self.sandbox.active {
            return;
        }
        let max_item_level = self.items.iter().map(|i| i.tier).max().unwrap_or(0);
        let ctx = RunCtx {
            character: self.config.character,
            wave: if self.tower.active { 0 } else { self.wave },
            kills: self.kills,
            victory: self.phase == Phase::Victory,
            time_ms: (self.time.to_int().max(0) as u64) * 1000,
            damage: self.damage_dealt.to_int().max(0) as u32,
            taken: self.damage_taken.to_int().max(0) as u32,
            items: &[], // settle_loadout reads directly from the uncapped inventory.
            max_item_level,
            no_dmg: false,
        };
        self.meta.record_run_end(&ctx);
        let scores = self.finish_scores();
        for (best, score) in self.meta.run_best.iter_mut().zip(scores.values) {
            *best = (*best).max(score);
        }
        if self.tower.active {
            self.meta.tower_best_floor = self.meta.tower_best_floor.max(self.tower.floor);
            self.meta.tower_best_lap = self.meta.tower_best_lap.max(self.tower.lap);
            if self.tower.lap > 0 {
                self.meta.best_endless_lap = self.meta.best_endless_lap.max(self.tower.lap);
                self.meta.tower_best_lap = self.meta.tower_best_lap.max(self.meta.best_endless_lap);
                let floor_mark = self.endless_floors_cleared.max(self.tower.floor);
                self.meta.best_endless_floor = self.meta.best_endless_floor.max(floor_mark);
            }
        }
        let peak_dps = self.peak_encounter_dps.max(self.current_encounter_dps());
        if peak_dps > 0 {
            self.meta.best_peak_dps = self.meta.best_peak_dps.max(peak_dps);
        }
        if self.phase == Phase::Victory && self.kpi_protocol.heat_points() > 0 {
            self.meta.best_protocol_heat = self
                .meta
                .best_protocol_heat
                .max(self.kpi_protocol.heat_points());
        }
        self.meta.collectors_slain_total = self
            .meta
            .collectors_slain_total
            .saturating_add(u32::from(self.debt.collectors_defeated));
        if self.phase == Phase::Victory {
            self.meta.max_debt_survived = self.meta.max_debt_survived.max(self.peak_debt());
            self.meta.unlock_tainted(self.config.character);
        }
        self.meta.oom_fusions_total = self
            .meta
            .oom_fusions_total
            .saturating_add(self.oom_fusions_count);
        let ending = self.evaluate_ending();
        self.meta.record_ending(ending);
        let victory = self.phase == Phase::Victory;
        // Stamp Career Stamp Card milestones on the active character.
        let mut stamps = 0u8;
        if self.tower.active && self.tower.floor >= 5 {
            stamps |= STAMP_TOWER_4F;
        }
        if self.debt.clean_reward_claimed || self.meta.no_dmg_waves > self.meta_start.no_dmg_waves {
            stamps |= STAMP_CLEAN_ARCH;
        }
        if victory {
            if self.mode == super::RunMode::BossRush {
                stamps |= STAMP_BOSS_RUSH;
            } else if self.tower.active {
                if self.tower.floor >= 4 {
                    stamps |= STAMP_TOWER_4F;
                }
                if self.tower.nasdaq_5f_defeated || self.tower.floor == 5 {
                    stamps |= STAMP_5F_NASDAQ;
                }
                if self.tower.void_404_defeated || self.tower.floor == 6 {
                    stamps |= STAMP_404_VOID;
                }
                if self.tower.prod_b2_defeated || self.tower.floor == 7 {
                    stamps |= STAMP_B2_DROP_DB;
                }
            }
            if self.config.danger >= 4 {
                stamps |= STAMP_DANGER_4;
            }
        }
        if stamps != 0 {
            self.meta.record_stamps(self.config.character, stamps);
        }
        let mut mode_flags = 0u8;
        if self.tower.active {
            mode_flags |= HIST_FLAG_TOWER;
        }
        if self.tainted {
            mode_flags |= HIST_FLAG_TAINTED;
        }
        if self.daily_run {
            mode_flags |= HIST_FLAG_DAILY;
        }
        if victory {
            mode_flags |= HIST_FLAG_VICTORY;
            if !self.daily_run && !self.tower.active && self.wave == super::WAVE_COUNT {
                mode_flags |= if self.clocked_out {
                    HIST_FLAG_CLOCK_OUT
                } else {
                    HIST_FLAG_SURVIVED
                };
            }
        }
        let reached = if self.tower.active {
            u16::from(self.tower.floor)
        } else {
            self.wave.min(u16::MAX as u32) as u16
        };
        let score = self.run_score();
        self.meta.push_history(RunHistoryEntry {
            character: self.config.character as u8,
            mode_flags,
            reached,
            kills: self.kills,
            ending: ending as u8,
            score,
        });
        if self.daily_run {
            // v1 checkpoints and callers that set only the legacy flag have
            // no original date. New attempts always carry their UTC start day.
            let day = self.daily_started_on.unwrap_or_else(daily_day_code);
            self.meta.record_daily_result(day, score, victory);
        }
        let newly = self.meta.settle_loadout(&ctx, self.items.len(), |id| {
            self.items.iter().any(|item| item.def == id)
        });
        for a in 0..ACH_COUNT {
            if newly[a / 64] & (1u64 << (a % 64)) != 0 {
                self.emit(SimEvent::AchievementUnlocked { id: a as u16 });
            }
        }
        // After the run counts and the achievements' grants: both can open
        // something that was locked when the run began.
        self.unlocks = self.meta.unlocks_since(&self.meta_start);
    }
}
