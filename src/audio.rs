//! Synthesised effects and music. Static scores keep the bank playable on
//! any mirui sink. SDL and Web Audio share a stereo instrument kit for effects
//! and use the scene director for live music.

mod combat;
pub(crate) use combat::CombatAudio;
mod director;
mod music;
mod score;
mod sfx;
#[cfg(any(
    test,
    feature = "sdl-audio",
    feature = "mobile-audio",
    target_arch = "wasm32"
))]
mod sidechain;
#[cfg(test)]
mod tests;

use std::cell::Cell;

use mirui::audio::{AudioBank, AudioCue, MixBus};
use mirui::core::model::ModelHandle;
use mirui::prelude::*;

use crate::data::{CharacterId, WAVE_COUNT};
use crate::model::{Cine, GameHandle, fixed};
use crate::sim::SimEvent;

use music::BASE_CUES;
use sfx::SFX_CUES;

/// Sound cue identifier handed to the audio host.
pub type CueId = mirui::audio::CueId;

pub const UI_MOVE: CueId = CueId::new(1);
pub const UI_CONFIRM: CueId = CueId::new(2);
pub const WAVE_START: CueId = CueId::new(3);
pub const MELEE_HIT: CueId = CueId::new(4);
pub const RANGED_SHOT: CueId = CueId::new(5);
pub const ENEMY_DEATH: CueId = CueId::new(6);
pub const PICKUP: CueId = CueId::new(7);
pub const LEVEL_UP: CueId = CueId::new(8);
pub const SHOP_BUY: CueId = CueId::new(9);
pub const SHOP_SELL: CueId = CueId::new(10);
pub const SHOP_REROLL: CueId = CueId::new(11);
pub const PLAYER_HURT: CueId = CueId::new(12);
pub const PLAYER_DEATH: CueId = CueId::new(13);
pub const BOSS_SPAWN: CueId = CueId::new(14);
pub const BOSS_DEATH: CueId = CueId::new(15);
pub const VICTORY: CueId = CueId::new(16);
pub const LOW_HP: CueId = CueId::new(17);
/// The menu arpeggio, and the loop the original bank played on its own.
pub const MUSIC: CueId = CueId::new(18);
pub const CRIT: CueId = CueId::new(19);
pub const MENU_PAD: CueId = CueId::new(20);
pub const MENU_BASS: CueId = CueId::new(21);
pub const MENU_LEAD: CueId = CueId::new(22);
pub const MENU_SHAKER: CueId = CueId::new(23);
/// Ground elemental fusion reaction sizzle-chime (`24..=29` reserved SFX slots).
pub const SURFACE_REACT: CueId = CueId::new(24);
/// 6-Ring full / closed-loop feedback chime.
pub const RING_FULL: CueId = CueId::new(25);
/// Hotfix Macro chip acquired cue.
pub const MACRO_GAIN: CueId = CueId::new(26);
/// Void Projector artifact absorption / stat conversion hum.
pub const VOID_ABSORB: CueId = CueId::new(27);
/// Urgent klaxon for Tech Debt Overflow, OOM Fusion, Shop Robbery, and Vault Breach.
pub const DEBT_ALARM: CueId = CueId::new(28);
/// Brittle office glass / screen / tank shatter.
pub const GLASS_BREAK: CueId = CueId::new(29);
pub const BATTLE_BASS: CueId = CueId::new(30);
pub const BATTLE_DRUMS: CueId = CueId::new(33);
// Keep ids 34..=49 together for the gain variants.
pub const BOW: CueId = CueId::new(34);
pub const VOLLEY: CueId = CueId::new(35);
pub const FLAME: CueId = CueId::new(36);
pub const FROST: CueId = CueId::new(37);
pub const SPARK: CueId = CueId::new(38);
pub const ORB: CueId = CueId::new(39);
pub const KEYCAP: CueId = CueId::new(40);
pub const BEAM: CueId = CueId::new(41);
pub const SLASH: CueId = CueId::new(42);
pub const HEAVY_HIT: CueId = CueId::new(43);
pub const BLAST: CueId = CueId::new(44);
pub const BIG_BLAST: CueId = CueId::new(45);
pub const DASH: CueId = CueId::new(46);
pub const ABILITY: CueId = CueId::new(47);
pub const HEAL: CueId = CueId::new(48);
pub const CRATE: CueId = CueId::new(49);
pub const SHOP_BASS: CueId = CueId::new(50);
pub const SHOP_ARP: CueId = CueId::new(51);
pub const SHOP_LEAD: CueId = CueId::new(52);
pub const SHOP_DRUMS: CueId = CueId::new(53);
/// Signature Boss rhythmic SFX accents (`54..=59`).
pub const BOSS_TICK: CueId = CueId::new(54);
pub const BOSS_ALARM: CueId = CueId::new(55);
pub const BOSS_BASKET: CueId = CueId::new(56);
pub const BOSS_BOING: CueId = CueId::new(57);
pub const BOSS_LASER_CLICK: CueId = CueId::new(58);
pub const BOSS_MONOLITH_HUM: CueId = CueId::new(59);
pub const RESULTS_WIN: CueId = CueId::new(60);
pub const RESULTS_LOSE: CueId = CueId::new(61);
/// The achievement phrase. Its score loops so the mixer protects its voice.
pub const ACHIEVEMENT: CueId = CueId::new(62);
pub const GRAZE_D: CueId = CueId::new(70);
pub const GRAZE_E: CueId = CueId::new(71);
pub const GRAZE_G: CueId = CueId::new(72);
pub const GRAZE_A: CueId = CueId::new(73);
pub const GRAZE_B: CueId = CueId::new(74);
/// Pause: two soft notes falling a fifth.
pub const PAUSE: CueId = CueId::new(63);
/// Resume: the same pair rising.
pub const RESUME: CueId = CueId::new(64);
/// Entering the shop: three quiet bell notes.
pub const SHOP_ENTER: CueId = CueId::new(65);
/// A Boss enters its next phase: a noise swell up to a tritone.
pub const BOSS_PHASE: CueId = CueId::new(66);
/// An unlock announced under the results music.
pub const MEDAL: CueId = CueId::new(67);
/// Stepping into or blocking a strike inside an emerald `ApprovalZone` dome.
pub const BOSS_DOME_CHIME: CueId = CueId::new(68);
/// Overheated hero quenching inside `TheBurnout`'s Iced Americano `CoolZone`.
pub const BOSS_QUENCH_SIZZLE: CueId = CueId::new(69);
/// `PieChartOverlord` rising projector charge hum before sector detonation.
pub const BOSS_PIE_CHARGE: CueId = CueId::new(243);
/// A boss is coming: a rising alarm.
pub const BOSS_WARN: CueId = CueId::new(75);
/// A boss lands: a deep impact and the name-card chord.
pub const BOSS_INTRO: CueId = CueId::new(76);
/// A boss enters its second phase.
pub const PHASE_BEAT_2: CueId = CueId::new(77);
/// A boss enters its third phase.
pub const PHASE_BEAT_3: CueId = CueId::new(78);
/// A boss dies: a big boom and a descending shatter.
pub const BOSS_DEATH_CINE: CueId = CueId::new(79);

/// Distinct per-hero player hurt voices (`82..=99`, one per `CharacterId`).
pub const HURT_ALLROUNDER: CueId = CueId::new(82);
pub const HURT_WARRIOR: CueId = CueId::new(83);
pub const HURT_MAGE: CueId = CueId::new(84);
pub const HURT_RANGER: CueId = CueId::new(85);
pub const HURT_TANK: CueId = CueId::new(86);
pub const HURT_ASSASSIN: CueId = CueId::new(87);
pub const HURT_GUARDIAN: CueId = CueId::new(88);
pub const HURT_HEALER: CueId = CueId::new(89);
pub const HURT_ENGINEER: CueId = CueId::new(90);
pub const HURT_HUNTER: CueId = CueId::new(91);
pub const HURT_INTERN: CueId = CueId::new(92);
pub const HURT_OVERTIME_MONK: CueId = CueId::new(93);
pub const HURT_BURNOUT: CueId = CueId::new(94);
pub const HURT_NIGHT_OWL: CueId = CueId::new(95);
pub const HURT_RUBBER_DUCK: CueId = CueId::new(96);
pub const HURT_STACK_FRAME: CueId = CueId::new(97);
pub const HURT_NULL_POINTER: CueId = CueId::new(98);
pub const HURT_GARBAGE_COLLECTOR: CueId = CueId::new(99);
/// Blue Slack Shield absorbed a hit without touching real red HP.
pub const SHIELD_HIT: CueId = CueId::new(244);
/// Blue Slack Shield shattered under incoming damage.
pub const SHIELD_BREAK: CueId = CueId::new(245);

pub const SWING: CueId = CueId::new(246);
pub const CONTACT_SOFT: CueId = CueId::new(247);
pub const CONTACT_METAL: CueId = CueId::new(248);
pub const CONTACT_CRYSTAL: CueId = CueId::new(249);
pub const JUST_DODGE: CueId = CueId::new(250);
pub const WEAKPOINT: CueId = CueId::new(251);
pub const STAGGER: CueId = CueId::new(252);
pub const STAMP: CueId = CueId::new(253);
pub const CLEAR: CueId = CueId::new(254);
pub const VAULT_ENTER: CueId = CueId::new(255);

/// What a camera beat asks the music to do.
// `Warn` is for the warning beat `Cine` does not have yet.
#[allow(dead_code)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Beat {
    Warn,
    Intro,
    Phase(u8),
    Death,
}

/// Ids 1 to 18: the effects and the single loop the original bank held.
const LEGACY_IDS: [u16; 18] = [
    1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18,
];

/// Copies `from` into `all` at `at` and returns the new length.
const fn append<const N: usize>(all: &mut [AudioCue; N], at: usize, from: &[AudioCue]) -> usize {
    let mut i = 0;
    while i < from.len() {
        all[at + i] = from[i];
        i += 1;
    }
    at + from.len()
}

const fn pick<const N: usize>(cues: &[AudioCue], ids: &[u16]) -> [AudioCue; N] {
    assert!(ids.len() == N, "pick: id count mismatch");
    let mut out = [cues[0]; N];
    let mut i = 0;
    while i < N {
        let mut j = 0;
        while cues[j].id.get() != ids[i] {
            j += 1;
        }
        out[i] = cues[j];
        i += 1;
    }
    out
}

/// Every cue the game plays: the effects, the result phrases, the looping
/// layers of the menu, battle and shop, and the layers of the nine Boss
/// theme variants. Volume and ducking are handled live via `MixBus` gains.
const ALL_COUNT: usize = SFX_CUES.len()
    + BASE_CUES.len()
    + music::m0::CUES.len()
    + music::m1::CUES.len()
    + music::m2::CUES.len()
    + music::m3::CUES.len()
    + music::a0::CUES.len()
    + music::a1::CUES.len()
    + music::a2::CUES.len()
    + music::a3::CUES.len()
    + music::a4::CUES.len()
    + music::e0::CUES.len()
    + music::e1::CUES.len()
    + music::e2::CUES.len()
    + music::e3::CUES.len();
static ALL: [AudioCue; ALL_COUNT] = {
    let mut all = [SFX_CUES[0]; ALL_COUNT];
    let mut at = 0;
    at = append(&mut all, at, SFX_CUES);
    at = append(&mut all, at, BASE_CUES);
    at = append(&mut all, at, music::m0::CUES);
    at = append(&mut all, at, music::m1::CUES);
    at = append(&mut all, at, music::m2::CUES);
    at = append(&mut all, at, music::m3::CUES);
    at = append(&mut all, at, music::a0::CUES);
    at = append(&mut all, at, music::a1::CUES);
    at = append(&mut all, at, music::a2::CUES);
    at = append(&mut all, at, music::a3::CUES);
    at = append(&mut all, at, music::a4::CUES);
    at = append(&mut all, at, music::e0::CUES);
    at = append(&mut all, at, music::e1::CUES);
    at = append(&mut all, at, music::e2::CUES);
    at = append(&mut all, at, music::e3::CUES);
    assert!(at == ALL_COUNT, "bank: cue count mismatch");
    all
};
static ALL_CUES: &[AudioCue] = &ALL;
static LEGACY_CUES: [AudioCue; 18] = pick(ALL_CUES, &LEGACY_IDS);
static BANK: AudioBank = AudioBank::new(&LEGACY_CUES);
static SYNTH: AudioBank = AudioBank::new(ALL_CUES);

/// The original eighteen-cue bank, for hosts and tests that only know ids 1
/// to 18. The game itself plays [`synth_bank`].
pub fn audio_bank() -> &'static AudioBank {
    &BANK
}

/// The full bank `install` gives the audio host.
pub fn synth_bank() -> &'static AudioBank {
    &SYNTH
}

/// Maps a simulation event to the cue it should play, if any.
pub fn cue_for(event: &SimEvent) -> Option<CueId> {
    let now = now_ms();
    let cue = cue_at(event, now)?;
    if is_achievement_cue(cue) {
        arm_achievement_stop(cue, now);
    }
    Some(cue)
}

/// The `ACHIEVEMENT` fanfare cue, arming its loop-stop timer.
pub fn achievement_cue() -> CueId {
    arm_achievement_stop(ACHIEVEMENT, now_ms());
    ACHIEVEMENT
}

/// Base (unscaled) distinct hurt voice for `character`.
pub const fn hero_hurt_base(character: CharacterId) -> CueId {
    match character {
        CharacterId::Allrounder => HURT_ALLROUNDER,
        CharacterId::Warrior => HURT_WARRIOR,
        CharacterId::Mage => HURT_MAGE,
        CharacterId::Ranger => HURT_RANGER,
        CharacterId::Tank => HURT_TANK,
        CharacterId::Assassin => HURT_ASSASSIN,
        CharacterId::Guardian => HURT_GUARDIAN,
        CharacterId::Healer => HURT_HEALER,
        CharacterId::Engineer => HURT_ENGINEER,
        CharacterId::Hunter => HURT_HUNTER,
        CharacterId::Intern => HURT_INTERN,
        CharacterId::OvertimeMonk => HURT_OVERTIME_MONK,
        CharacterId::Burnout => HURT_BURNOUT,
        CharacterId::NightOwl => HURT_NIGHT_OWL,
        CharacterId::RubberDuck => HURT_RUBBER_DUCK,
        CharacterId::StackFrame => HURT_STACK_FRAME,
        CharacterId::NullPointer => HURT_NULL_POINTER,
        CharacterId::GarbageCollector => HURT_GARBAGE_COLLECTOR,
    }
}

/// Player hurt cue: crisp blue-shield deflect when `shield_only` is true,
/// otherwise the active hero's distinct voice.
pub fn player_hurt_cue(character: CharacterId, shield_only: bool) -> CueId {
    if shield_only {
        SHIELD_HIT
    } else {
        hero_hurt_base(character)
    }
}

/// Shield shatter cue.
pub fn shield_break_cue() -> CueId {
    SHIELD_BREAK
}

/// Which `MixBus` a cue routes through (`VOICE` for player hurt/shield hits,
/// `MUSIC` for looping music layers, `SFX` for all other effects).
pub fn cue_bus(cue: CueId) -> MixBus {
    let id = cue.get();
    if id == PLAYER_HURT.get()
        || (HURT_ALLROUNDER.get()..=HURT_GARBAGE_COLLECTOR.get()).contains(&id)
        || id == SHIELD_HIT.get()
        || id == SHIELD_BREAK.get()
    {
        MixBus::VOICE
    } else if cue != ACHIEVEMENT
        && synth_bank()
            .cue(cue)
            .is_some_and(|entry| entry.score.looping)
    {
        MixBus::MUSIC
    } else {
        MixBus::SFX
    }
}

/// `cue_for` at an explicit time, for the throttled cues.
fn cue_at(event: &SimEvent, now_ms: u64) -> Option<CueId> {
    Some(match event {
        SimEvent::WaveStarted { .. } => WAVE_START,
        // Clearing the last wave is the only victory the simulation announces.
        SimEvent::WaveCleared { wave } if fixed(*wave) >= fixed(WAVE_COUNT) => VICTORY,
        SimEvent::MeleeSwing { weapon, thrust, .. } => combat::swing(*weapon, *thrust),
        SimEvent::ShotFired { weapon, .. } => combat::shot(*weapon),
        SimEvent::PlayerDodged { .. } => DASH,
        SimEvent::Explosion { radius, .. } => return combat::blast(*radius),
        SimEvent::CoverImpact { glass: true, .. } => CONTACT_CRYSTAL,
        SimEvent::CoverImpact { .. } => CONTACT_METAL,
        // The game batches contact sounds across both simulation substeps.
        SimEvent::EnemyHit { crit: true, .. } => CRIT,
        SimEvent::EnemyKilled { boss: false, .. } => ENEMY_DEATH,
        SimEvent::EnemyKilled { boss: true, .. } if !cine_recent(1, now_ms) => BOSS_DEATH,
        SimEvent::Pickup { kind, .. } => match kind {
            crate::sim::PickupKind::Material => PICKUP,
            crate::sim::PickupKind::Health => HEAL,
            crate::sim::PickupKind::Crate => CRATE,
        },
        SimEvent::LevelUp { .. } => LEVEL_UP,
        SimEvent::ShopBought { .. } => SHOP_BUY,
        SimEvent::ShopSold => SHOP_SELL,
        SimEvent::ShopRerolled => SHOP_REROLL,
        SimEvent::PlayerHit { .. } => PLAYER_HURT,
        SimEvent::PlayerDied => PLAYER_DEATH,
        SimEvent::FlightStarted => GRAZE_B,
        SimEvent::LandingSoon => GRAZE_D,
        SimEvent::BossSpawned { .. } if !cine_recent(0, now_ms) => BOSS_SPAWN,
        SimEvent::AchievementUnlocked { .. } => {
            ACHIEVEMENT_STOP_AT.set(now_ms + ACHIEVEMENT_STOP_MS);
            ACHIEVEMENT
        }
        // A graze arrives several times a frame in a dense pattern, so it
        // goes through the gate.
        SimEvent::Graze { .. } => return graze_cue(now_ms),
        SimEvent::JustDodge { .. } => JUST_DODGE,
        SimEvent::OomFusion { .. } => DEBT_ALARM,
        SimEvent::TransformationUnlocked { .. } => LEVEL_UP,
        SimEvent::TechDebtOverflow => DEBT_ALARM,
        SimEvent::HotfixRevive { .. } => LEVEL_UP,
        SimEvent::ActiveUsed { .. } | SimEvent::MacroUsed { .. } => ABILITY,
        SimEvent::SurfaceReaction { .. } => SURFACE_REACT,
        SimEvent::RingFull => RING_FULL,
        SimEvent::MacroGained { .. } => MACRO_GAIN,
        SimEvent::VoidArtifactAbsorbed { .. } | SimEvent::VoidStatsBoosted { .. } => VOID_ABSORB,
        SimEvent::MiddlewareInstalled { .. } => SHOP_BUY,
        SimEvent::RingSwapped { .. } => UI_MOVE,
        SimEvent::ShieldBroken { .. } => SHIELD_BREAK,
        SimEvent::BlackHoleBurst { .. } => BIG_BLAST,
        SimEvent::BossStaggered { .. } => STAGGER,
        SimEvent::BossCharge { .. } => STAMP,
        SimEvent::BossBlink { .. } => ABILITY,
        SimEvent::BossAccent { kind } => return boss_accent_cue(*kind, now_ms),
        SimEvent::BossDomeChime => BOSS_DOME_CHIME,
        SimEvent::BossQuenchSizzle => BOSS_QUENCH_SIZZLE,
        SimEvent::BossPieCue { ratchet } => {
            if *ratchet {
                BOSS_LASER_CLICK
            } else {
                BOSS_PIE_CHARGE
            }
        }
        SimEvent::BossBallBounce => return boss_ball_bounce_cue(now_ms),
        SimEvent::FieldWarning => GRAZE_D,
        SimEvent::FieldStrike(_) => STAMP,
        SimEvent::FieldDischarged { .. } => GRAZE_B,
        SimEvent::StampLocked | SimEvent::VaultHit { .. } => STAMP,
        SimEvent::Countered => WEAKPOINT,
        SimEvent::CollectorSpawned { .. } => BOSS_SPAWN,
        SimEvent::CollectorDefeated { .. } => VICTORY,
        SimEvent::PropDestroyed { kind, .. } => match kind {
            crate::sim::PropKind::CubiclePartition
            | crate::sim::PropKind::Whiteboard
            | crate::sim::PropKind::WaterDispenser
            | crate::sim::PropKind::CryoTank
            | crate::sim::PropKind::CoffeeMachine
            | crate::sim::PropKind::TeaCart => GLASS_BREAK,
            crate::sim::PropKind::Planter
            | crate::sim::PropKind::Archive
            | crate::sim::PropKind::Couch => CONTACT_SOFT,
            _ => CONTACT_METAL,
        },
        SimEvent::PropSurprise { kind, .. } => match kind {
            crate::sim::PropSurpriseKind::Coins => PICKUP,
            crate::sim::PropSurpriseKind::Jackpot => CRATE,
            crate::sim::PropSurpriseKind::Recovery => HEAL,
            crate::sim::PropSurpriseKind::GearCrate
            | crate::sim::PropSurpriseKind::GearPedestal => CRATE,
            crate::sim::PropSurpriseKind::Ambush => GRAZE_D,
            crate::sim::PropSurpriseKind::AmbushElite => WEAKPOINT,
        },
        SimEvent::PedestalClaimed { .. } => SHOP_BUY,
        SimEvent::FacilityUsed { .. } => SHOP_BUY,
        SimEvent::InternEvent { kind, .. } => match kind {
            crate::sim::InternEventKind::Recruited => SHOP_BUY,
            crate::sim::InternEventKind::Promoted | crate::sim::InternEventKind::Graduated => {
                LEVEL_UP
            }
            crate::sim::InternEventKind::Resigned => SHOP_SELL,
        },
        SimEvent::FloorEntered { .. } => WAVE_START,
        SimEvent::VaultEntered => VAULT_ENTER,
        SimEvent::SecretWallBreached { .. } | SimEvent::TaintedUnlocked { .. } => {
            ACHIEVEMENT_STOP_AT.set(now_ms + ACHIEVEMENT_STOP_MS);
            ACHIEVEMENT
        }
        SimEvent::VaultBreached { .. } | SimEvent::ShopRobbed { .. } => DEBT_ALARM,
        SimEvent::CleanArchitectureReward { .. } => LEVEL_UP,
        SimEvent::WeakpointHit { .. } => WEAKPOINT,
        SimEvent::TransformPulse { tag, .. } => match tag {
            crate::data::TransformTag::AiCode => GRAZE_B,
            crate::data::TransformTag::SlackHeal => GRAZE_G,
            crate::data::TransformTag::HardwareOps => MELEE_HIT,
            crate::data::TransformTag::CapitalDebt => PICKUP,
            crate::data::TransformTag::ElementalAlch => GRAZE_G,
            crate::data::TransformTag::VoidKernel => GRAZE_B,
            crate::data::TransformTag::CrunchOverdrive => MELEE_HIT,
            crate::data::TransformTag::MemeCat => return None,
        },
        _ => return None,
    })
}

fn now_ms() -> u64 {
    mirui::core::time::clock_now_ns() / 1_000_000
}

// The music and effect levels, each 0..=100.
thread_local! {
    static VOLUMES: Cell<(u8, u8)> = const { Cell::new((100, 100)) };
}

/// The current levels: music, effects (each `0..=100`).
pub(super) fn volumes() -> (u8, u8) {
    VOLUMES.get()
}

/// Current SFX / Voice bus gain (`0..=255`).
pub fn sfx_gain() -> u8 {
    (u16::from(volumes().1) * 255 / 100) as u8
}

/// Current un-ducked music bus gain (`0..=255`).
pub fn music_gain() -> u8 {
    (u16::from(volumes().0) * 255 / 100) as u8
}

// When a camera beat last raised its own sound for the boss landing (0) or
// dying (1), as a clock reading; 0 when it never did.
thread_local! {
    static CINE_SEEN: Cell<(u64, u64)> = const { Cell::new((0, 0)) };
}

/// How long a camera beat's sound replaces the plain boss cue.
const CINE_REPLACE_MS: u64 = 2_000;

fn cine_recent(which: usize, now_ms: u64) -> bool {
    CINE_SEEN.with(|seen| {
        let (intro, death) = seen.get();
        let at = if which == 0 { intro } else { death };
        at != 0 && now_ms.saturating_sub(at) < CINE_REPLACE_MS
    })
}

/// The achievement phrase's loop length.
pub const ACHIEVEMENT_MS: u64 = 1_300;
/// The phrase ends 60 ms before the loop point and the director stops it in
/// the middle of that gap, before the loop can restart.
const ACHIEVEMENT_STOP_MS: u64 = ACHIEVEMENT_MS - 30;

thread_local! {
    static ACHIEVEMENT_STOP_AT: Cell<u64> = const { Cell::new(0) };
    static LAST_BOSS_ACCENT_MS: Cell<u64> = const { Cell::new(0) };
    static LAST_BALL_BOUNCE_MS: Cell<u64> = const { Cell::new(0) };
}

fn boss_ball_bounce_cue(now_ms: u64) -> Option<CueId> {
    let last = LAST_BALL_BOUNCE_MS.get();
    if last != 0 && now_ms.saturating_sub(last) < 110 {
        return None;
    }
    LAST_BALL_BOUNCE_MS.set(now_ms);
    Some(BOSS_BASKET)
}

fn boss_accent_cue(kind: crate::data::EnemyId, now_ms: u64) -> Option<CueId> {
    let last = LAST_BOSS_ACCENT_MS.get();
    if last != 0 && now_ms.saturating_sub(last) < 260 {
        return None;
    }
    LAST_BOSS_ACCENT_MS.set(now_ms);
    Some(match kind {
        crate::data::EnemyId::TheDeadline => BOSS_TICK,
        crate::data::EnemyId::ProdOutage => BOSS_ALARM,
        crate::data::EnemyId::KunIdol => BOSS_BASKET,
        crate::data::EnemyId::MilkFrogKing => BOSS_BOING,
        crate::data::EnemyId::PieChartOverlord => BOSS_LASER_CLICK,
        _ => BOSS_MONOLITH_HUM,
    })
}

/// True if `cue` is `ACHIEVEMENT`.
pub fn is_achievement_cue(cue: CueId) -> bool {
    cue == ACHIEVEMENT
}

/// Arm the loop-stop deadline whenever `ACHIEVEMENT` begins playing,
/// guaranteeing the protected looping voice can never loop indefinitely.
pub fn arm_achievement_stop(cue: CueId, now_ms: u64) {
    if is_achievement_cue(cue) {
        ACHIEVEMENT_STOP_AT.set(now_ms + ACHIEVEMENT_STOP_MS);
    }
}

/// True once an achievement phrase has run its course and should be stopped.
pub(super) fn achievement_due(now_ms: u64) -> bool {
    ACHIEVEMENT_STOP_AT.with(|stop_at| {
        let due = stop_at.get() != 0 && now_ms >= stop_at.get();
        if due {
            stop_at.set(0);
        }
        due
    })
}

/// Immediately cancel any active achievement fanfare (e.g., returning to Title).
pub(super) fn take_active_achievement() -> bool {
    ACHIEVEMENT_STOP_AT.replace(0) != 0
}

/// The graze cues, in the order the gate picks from.
pub const GRAZE_CUES: [CueId; 5] = [GRAZE_D, GRAZE_E, GRAZE_G, GRAZE_A, GRAZE_B];
/// Graze: no two cues closer together than this.
pub const GRAZE_MIN_INTERVAL_MS: u64 = 80;
/// Graze: never more than this many sounding at once.
pub const GRAZE_MAX_VOICES: usize = 2;
/// How long one graze cue sounds, which is what the voice cap counts.
pub const GRAZE_LENGTH_MS: u64 = 76;

/// Which grazes may sound: when the last one was raised, when each of the
/// last ones ends, and the xorshift state that picks the pitch.
#[derive(Clone, Copy)]
struct GrazeGate {
    last: Option<u64>,
    ends: [u64; GRAZE_MAX_VOICES],
    slot: usize,
    rng: u32,
}

thread_local! {
    static GRAZE: Cell<GrazeGate> = const {
        Cell::new(GrazeGate {
            last: None,
            ends: [0; GRAZE_MAX_VOICES],
            slot: 0,
            rng: 0x9e37_79b9,
        })
    };
}

/// The graze cue to raise at `now_ms`, or `None` while the last one is too
/// recent or both graze voices are still sounding.
fn graze_cue(now_ms: u64) -> Option<CueId> {
    GRAZE.with(|cell| {
        let mut gate = cell.get();
        if gate
            .last
            .is_some_and(|last| now_ms.saturating_sub(last) < GRAZE_MIN_INTERVAL_MS)
        {
            return None;
        }
        let slot = gate.slot % GRAZE_MAX_VOICES;
        if gate.ends[slot] > now_ms {
            return None;
        }
        gate.rng ^= gate.rng << 13;
        gate.rng ^= gate.rng >> 17;
        gate.rng ^= gate.rng << 5;
        let pitch = (gate.rng >> 16) as usize % GRAZE_CUES.len();
        gate.ends[slot] = now_ms + GRAZE_LENGTH_MS;
        gate.slot = gate.slot.wrapping_add(1);
        gate.last = Some(now_ms);
        cell.set(gate);
        Some(GRAZE_CUES[pitch])
    })
}

/// A menu cue repeated within this many milliseconds is dropped, so a double
/// tap, or a tap together with a key press, does not stack two voices.
pub const UI_REPEAT_MS: u64 = 40;

thread_local! {
    static LAST_UI: Cell<(u16, u64)> = const { Cell::new((0, 0)) };
}

/// Queues a menu cue on the game's cue queue. The step system hands it to the
/// audio host on the next tick, on any screen.
pub fn queue_ui(game: &GameHandle, cue: CueId) {
    let now = game.clock_ms();
    let repeated = LAST_UI.with(|last| {
        let (id, at) = last.get();
        last.set((cue.get(), now));
        id == cue.get() && now.saturating_sub(at) < UI_REPEAT_MS
    });
    if !repeated {
        game.update(|state| state.cues.push(cue));
    }
}

/// The warning starts at or below a quarter of the maximum health.
pub const LOW_HP_QUARTER: i32 = 4;
/// Frames between two warning beeps while the player stays in danger.
pub const LOW_HP_PERIOD: u32 = 45;

/// The warning cue on the frames it should beep for a living player at or
/// under a quarter health, `None` otherwise. `frame` is the game's frame
/// counter; the caller pushes the cue onto the game's queue.
pub fn low_hp_warning(hp: i32, max_hp: i32, frame: u32) -> Option<CueId> {
    let low = hp > 0 && hp.saturating_mul(LOW_HP_QUARTER) <= max_hp;
    (low && frame.is_multiple_of(LOW_HP_PERIOD)).then_some(LOW_HP)
}

/// The cue a camera beat raises when it starts, if any. Cinematic ducking
/// lowers only `MixBus::MUSIC`, leaving `MixBus::SFX` at full clarity.
pub fn cine_cue(cine: Cine) -> Option<CueId> {
    // The last arm keeps the match compiling when `Cine` gains a variant.
    #[allow(unreachable_patterns)]
    let (cue, beat) = match cine {
        Cine::None => return None,
        Cine::BossWarn { .. } => (BOSS_WARN, Beat::Warn),
        Cine::BossIntro { .. } => (BOSS_INTRO, Beat::Intro),
        Cine::Transform { .. } => (PHASE_BEAT_2, Beat::Intro),
        Cine::PhaseBeat { phase: 2, .. } => (PHASE_BEAT_2, Beat::Phase(2)),
        Cine::PhaseBeat { phase: 3, .. } => (PHASE_BEAT_3, Beat::Phase(3)),
        Cine::PhaseBeat { .. } => return None,
        Cine::BossDeath { .. } => (BOSS_DEATH_CINE, Beat::Death),
        _ => return None,
    };
    let now = now_ms().max(1);
    CINE_SEEN.with(|seen| {
        let (intro, death) = seen.get();
        seen.set(match beat {
            Beat::Intro => (now, death),
            Beat::Death => (intro, now),
            _ => (intro, death),
        });
    });
    let _ = director::beat(beat, now);
    Some(cue)
}

/// Smoothly lift any active cinematic audio duck (called when skipping a beat
/// or leaving the arena).
pub fn end_cine_duck() {
    director::end_duck(now_ms());
}

/// Set the music and sound-effect levels, each 0..=100. Applied immediately
/// via `MixBus::MUSIC`, `MixBus::SFX`, and `MixBus::VOICE`.
pub fn set_volumes(music: u8, sfx: u8) {
    VOLUMES.set((music.min(100), sfx.min(100)));
}

/// Installs the audio plugin for the current target and the music director.
/// Desktop uses the SDL sink, mobile uses cpal, wasm uses Web Audio; headless
/// hosts (`HostCapabilities.headless`) and `P0NIC_SILENT=1` stay silent so
/// automated runs never open the user's speakers.
pub fn install<B: Surface, F: RendererFactory<B>>(app: &mut App<B, F>) {
    director::reset();
    let _ = app;
    #[cfg(all(
        any(feature = "sdl-audio", feature = "mobile-audio"),
        not(target_arch = "wasm32")
    ))]
    let host_silent = app
        .world
        .resource::<HostCapabilities>()
        .is_some_and(|caps| caps.headless)
        || std::env::var_os("P0NIC_SILENT").is_some()
        || std::env::var_os("SDL_AUDIODRIVER").is_some_and(|v| v == "dummy");
    #[cfg(all(feature = "sdl-audio", not(target_arch = "wasm32")))]
    if !host_silent {
        app.add_plugin(mirui::app::plugins::AudioPlugin::new(
            sidechain::sdl::Output::default(),
            synth_bank(),
        ));
    }
    #[cfg(all(
        feature = "mobile-audio",
        not(feature = "sdl-audio"),
        not(target_arch = "wasm32")
    ))]
    if !host_silent {
        app.add_plugin(mirui::app::plugins::AudioPlugin::new(
            sidechain::cpal_out::Output::default(),
            synth_bank(),
        ));
    }
    #[cfg(target_arch = "wasm32")]
    app.add_plugin(mirui::app::plugins::AudioPlugin::new(
        sidechain::web::Output::default(),
        synth_bank(),
    ));
    // The menu layers start once. The commands wait in the bus until the host
    // output is ready: the browser unlocks Web Audio on the first gesture.
    #[cfg(any(
        all(
            any(feature = "sdl-audio", feature = "mobile-audio"),
            not(target_arch = "wasm32")
        ),
        target_arch = "wasm32"
    ))]
    if let Some(audio) = app.audio().filter(|audio| {
        audio
            .state()
            .is_some_and(|state| state.output != mirui::audio::AudioOutputState::Failed)
    }) {
        director::start(&audio, music::Set::MENU, 0);
    }
}

/// Registers the scene-following music director system. Call after
/// [`crate::systems::step_game`] so music reacts to state transitions on the
/// same frame rather than one frame late.
pub fn install_director<B: Surface, F: RendererFactory<B>>(app: &mut App<B, F>, game: &GameHandle) {
    app.add_system(director::direct_music::system(game.clone()));
}

/// `install` with the game model, wiring `direct_music` as a standard mirui
/// `#[system]` that receives `model!(Game)` and `res!(optional AudioHandle)`.
pub fn install_with_game<B: Surface, F: RendererFactory<B>>(
    app: &mut App<B, F>,
    game: &GameHandle,
) {
    install(app);
    install_director(app, game);
}
