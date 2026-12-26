//! Scene-following music. The director runs once per frame, keeps the
//! looping layers of the current set running and swaps in another set on a
//! bar line when the game moves on.
//!
//! Battle music adapts: bass and drums loop, and the arpeggio, lead and high
//! layer are sequenced tones whose gain is ramped toward what the fight looks
//! like (wave progress, crowd size, the player's health). A looping voice
//! cannot change gain once it plays, which is why these layers are tones.
//!
//! Everything the director keeps is plain numbers and indices into static
//! tables: a frame changes gains and submits a few tones, and allocates
//! nothing.

use std::cell::RefCell;

use mirui::audio::{AudioHandle, AudioTone, DEFAULT_VOICE_PRIORITY, MixBus, Waveform};
use mirui::prelude::*;

use super::music::{
    BATTLE_TONE_LAYERS, HEARTBEAT, Layer, MAX_LAYERS, Set, SetKind, TONE_GAINS, ToneLayer,
    boss_variant_for, set_layers, set_timing,
};
use super::{ACHIEVEMENT, BOSS_PHASE, Beat, PAUSE, RESULTS_LOSE, RESULTS_WIN, RESUME, SHOP_ENTER};
use crate::data::{WAVE_COUNT, WAVES};
use crate::model::{Game, GameHandle, HudView, Screen, fixed};
use crate::sim::Phase;

/// How far ahead of the clock a tone is scheduled, so a late frame does not
/// push the note late too.
const LOOKAHEAD_MS: u64 = 60;
/// A tone this late is dropped instead of bunched up with the others.
const LATE_MS: u64 = 40;
/// The most tones one layer submits in one frame.
pub(super) const MAX_TONES: usize = 8;
/// A set swap lands within a frame of a bar line. Every layer rests for this
/// long after the line, so a swap up to this late still lands in silence.
const BAR_SLACK_MS: u64 = 33;
/// How long a sequenced layer takes to go from silent to its full gain.
const GAIN_RAMP_MS: u64 = 4_000;
/// The longest frame the ramps count as; a stall does not turn into a jump.
const MAX_STEP_MS: u64 = 250;
/// The crowd size at which the fight counts as full.
const CROWD_FULL: u32 = 30;

/// Where a sequenced layer has got to: the next tone, how many loops in, and
/// when the loop it is in started.
#[derive(Clone, Copy)]
pub(super) struct Cursor {
    pub next: u16,
    pub loops: u32,
    pub origin: u64,
}

impl Cursor {
    pub(super) const fn new(origin: u64) -> Self {
        Self {
            next: 0,
            loops: 0,
            origin,
        }
    }
}

struct Director {
    /// The looping set that is playing.
    set: Set,
    /// When the playing set started; its bar lines follow from that.
    set_start: u64,
    last_ms: u64,
    last_screen: Screen,
    paused: bool,
    in_shop: bool,
    /// Whether `start` has ever run. Without a host at install time the
    /// director stays silent.
    started: bool,
    /// The Boss phase the director last saw, 0 when no Boss is up.
    boss_phase: u8,
    /// Per-frame active Boss variant (`None` outside `SetKind::Boss`), preventing
    /// concurrent boss-death handoffs from falsely firing `BOSS_PHASE`.
    last_boss_variant: Option<u8>,
    /// The host, for the camera beats that start between two frames.
    audio: Option<AudioHandle>,
    /// Last `MixBus::MUSIC` gain sent to the host (`0..=255`).
    music_bus: u8,
    /// Last `MixBus::SFX` / `MixBus::VOICE` gain sent to the host (`0..=255`).
    sfx_bus: u8,
    /// A camera beat's duck: when it started, how long it holds and how long
    /// it takes to swell back.
    duck: Option<(u64, u64, u64)>,
    /// When a boss death beat ends and the music may return; 0 when none.
    death_until: u64,
    /// When a camera beat last announced a Boss phase, and which.
    cine_phase: (u64, u8),
    /// Ramped gains of the battle's sequenced layers: arpeggio, lead, high.
    gain: [u16; 3],
    heartbeat: u16,
    cursors: [Cursor; 4],
}

impl Director {
    const fn new() -> Self {
        Self {
            set: Set::NONE,
            set_start: 0,
            last_ms: 0,
            last_screen: Screen::Title,
            paused: false,
            in_shop: false,
            started: false,
            boss_phase: 0,
            last_boss_variant: None,
            audio: None,
            music_bus: u8::MAX,
            sfx_bus: u8::MAX,
            duck: None,
            death_until: 0,
            cine_phase: (0, 0),
            gain: [0; 3],
            heartbeat: 0,
            cursors: [Cursor::new(0); 4],
        }
    }
}

thread_local! {
    static DIRECTOR: RefCell<Director> = const { RefCell::new(Director::new()) };
}

pub(super) fn reset() {
    DIRECTOR.with(|director| *director.borrow_mut() = Director::new());
}

#[cfg(test)]
pub(super) fn attach(_game: &GameHandle) {}

/// Starts `set` at once, whatever was playing.
#[cfg(any(
    all(
        any(feature = "sdl-audio", feature = "mobile-audio"),
        not(target_arch = "wasm32")
    ),
    target_arch = "wasm32",
    test
))]
pub(super) fn start(audio: &AudioHandle, set: Set, now_ms: u64) {
    DIRECTOR.with(|director| {
        let mut director = director.borrow_mut();
        let music_bus = ducked_music_bus(super::volumes().0, None, now_ms);
        let sfx_bus = super::sfx_gain();
        audio.set_bus_gain(MixBus::MUSIC, music_bus);
        audio.set_bus_gain(MixBus::SFX, sfx_bus);
        audio.set_bus_gain(MixBus::VOICE, sfx_bus);
        director.music_bus = music_bus;
        director.sfx_bus = sfx_bus;
        switch(audio, &mut director, set, now_ms);
        director.started = true;
        director.audio = Some(audio.clone());
        director.last_ms = now_ms;
    });
}

/// Share of user music level during a cinematic duck (`35%`).
pub(super) const DUCK_PERCENT: u8 = 35;
/// Expected `MixBus::MUSIC` gain during a full-volume duck (`35%` of `255`).
#[cfg(test)]
pub(super) const DUCK_MUSIC_GAIN: u8 = (255_u32 * DUCK_PERCENT as u32 / 100) as u8;
/// BossIntro: the duck holds through the name card, then swells back.
pub(super) const INTRO_HOLD_MS: u64 = 1_200;
pub(super) const INTRO_SWELL_MS: u64 = 800;
/// BossDeath: the duck holds through the boom and the shatter and the music
/// stays silent a moment longer; then it returns.
const DEATH_HOLD_MS: u64 = 1_800;
const DEATH_SWELL_MS: u64 = 300;
pub(super) const DEATH_BEAT_MS: u64 = 2_300;
/// How long a camera phase beat stands in for the director's own stinger.
const CINE_PHASE_MS: u64 = 1_000;

/// A camera beat starts. Ducks `MixBus::MUSIC` while leaving `MixBus::SFX`
/// and `MixBus::VOICE` at full clarity.
pub(super) fn beat(beat: Beat, now_ms: u64) -> bool {
    DIRECTOR.with(|director| {
        let mut director = director.borrow_mut();
        if !director.started {
            return false;
        }
        match beat {
            Beat::Warn => return false,
            Beat::Phase(phase) => {
                director.cine_phase = (now_ms, phase);
                return false;
            }
            Beat::Intro => duck(&mut director, now_ms, INTRO_HOLD_MS, INTRO_SWELL_MS),
            Beat::Death => {
                duck(&mut director, now_ms, DEATH_HOLD_MS, DEATH_SWELL_MS);
                director.death_until = now_ms + DEATH_BEAT_MS;
            }
        }
        true
    })
}

fn duck(director: &mut Director, now_ms: u64, hold: u64, swell: u64) {
    director.duck = Some((now_ms, hold, swell));
    if let Some(audio) = &director.audio {
        let target = ducked_music_bus(super::volumes().0, director.duck, now_ms);
        audio.set_bus_gain(MixBus::MUSIC, target);
        director.music_bus = target;
    }
}

pub(super) fn end_duck(now_ms: u64) {
    DIRECTOR.with(|director| {
        let mut director = director.borrow_mut();
        if director.duck.is_some() {
            // Shorten remaining hold into a quick 180 ms swell back to unity.
            director.duck = Some((now_ms, 0, 180));
        }
    });
}

/// Live `MixBus::MUSIC` gain combining the user's music setting (`0..=100`)
/// and any active cinematic duck envelope (`35%` -> `100%`).
fn ducked_music_bus(music_vol: u8, duck: Option<(u64, u64, u64)>, now_ms: u64) -> u8 {
    let base = u32::from(music_vol) * 255 / 100;
    let Some((start, hold, swell)) = duck else {
        return base as u8;
    };
    let held = now_ms.saturating_sub(start);
    let pct = if held < hold {
        u32::from(DUCK_PERCENT)
    } else if held < hold + swell {
        let rise = held - hold;
        u32::from(DUCK_PERCENT) + ((100 - u64::from(DUCK_PERCENT)) * rise / swell) as u32
    } else {
        100
    };
    (base * pct / 100) as u8
}

pub(super) fn follow(game: &GameHandle, audio: &AudioHandle) {
    follow_at(game, audio, super::now_ms());
}

/// One frame of the director against an explicit clock.
pub(super) fn follow_at(game: &GameHandle, audio: &AudioHandle, now_ms: u64) {
    let hud = game.hud();
    let screen = game.screen();
    let paused = game.paused();
    DIRECTOR.with(|director| {
        let mut director = director.borrow_mut();
        if !director.started {
            return;
        }
        let step = now_ms.saturating_sub(director.last_ms).min(MAX_STEP_MS);
        director.last_ms = now_ms;
        director.audio = Some(audio.clone());

        // Leaving the arena clears any lingering cinematic duck/death silence
        // immediately so Results/Menu audio never stays muted.
        if screen != Screen::Arena && director.last_screen == Screen::Arena {
            director.duck = None;
            director.death_until = 0;
        }

        // Live per-bus volume + cinematic music ducking: takes effect
        // immediately on playing loops and effects without waiting for a bar line.
        let (music_vol, _) = super::volumes();
        let music_bus = ducked_music_bus(music_vol, director.duck, now_ms);
        if music_bus != director.music_bus {
            audio.set_bus_gain(MixBus::MUSIC, music_bus);
            director.music_bus = music_bus;
        }
        let sfx_bus = super::sfx_gain();
        if sfx_bus != director.sfx_bus {
            audio.set_bus_gain(MixBus::SFX, sfx_bus);
            audio.set_bus_gain(MixBus::VOICE, sfx_bus);
            director.sfx_bus = sfx_bus;
        }

        // A boss death beat: the music falls silent on its next bar line and
        // comes back when the beat is over.
        let shot = game.aftermath();
        let fallen =
            shot.holding() && shot.outcome == crate::model::Outcome::Defeat && !shot.falling();
        let dying = fallen || director.death_until != 0 && now_ms < director.death_until;
        if director.death_until != 0 && !dying {
            director.death_until = 0;
        }
        if dying
            && director.set.kind != SetKind::None
            && (fallen || at_bar_line(now_ms, director.set_start, director.set))
        {
            switch(audio, &mut director, Set::NONE, now_ms);
        }

        // A set swap waits for a bar line, so no layer is cut mid-note and
        // the new set starts with every layer in step. The results screen
        // has nothing to wait for.
        let target = if dying {
            Set::NONE
        } else {
            target_set(screen, &hud, paused)
        };
        let entered_results = screen == Screen::Results && director.last_screen != Screen::Results;
        let on_line = director.set.kind == SetKind::None
            || at_bar_line(now_ms, director.set_start, director.set);
        if target != director.set && (screen == Screen::Results || on_line) {
            switch(audio, &mut director, target, now_ms);
        }
        if entered_results
            && let Some(cue) = results_cue(
                screen,
                game.summary().is_some_and(|summary| summary.victory),
            )
        {
            audio.play_on_bus(cue, MixBus::SFX);
        }
        let entered_title = screen == Screen::Title && director.last_screen != Screen::Title;
        if entered_title && super::take_active_achievement() {
            audio.stop(ACHIEVEMENT);
        }
        director.last_screen = screen;

        // A Boss that enters its second or third phase gets a stinger at
        // once; its layers change on the bar line. A camera beat that
        // announced the phase itself has already played one, and a concurrent
        // boss-death handoff to a different variant must never falsely stinger.
        let (variant_now, phase) = match target_set(screen, &hud, paused) {
            Set {
                kind: SetKind::Boss,
                variant,
                phase,
            } => (Some(variant), phase),
            _ => (None, 0),
        };
        let prev_variant = director.last_boss_variant;
        let prev_phase = director.boss_phase;
        director.last_boss_variant = variant_now;
        director.boss_phase = phase;
        let handed_over = variant_now.is_some_and(|v| prev_variant.is_some_and(|p| p != v));
        if !dying && !handed_over && phase >= 2 && phase != prev_phase {
            let (raised, for_phase) = director.cine_phase;
            let camera = for_phase == phase && now_ms.saturating_sub(raised) < CINE_PHASE_MS;
            if !camera {
                audio.play_on_bus(BOSS_PHASE, MixBus::SFX);
            }
        }

        // Transitions the game does not announce with a cue of its own.
        if paused != director.paused {
            director.paused = paused;
            audio.play_on_bus(if paused { PAUSE } else { RESUME }, MixBus::SFX);
        }
        let in_shop = screen == Screen::Arena && hud.phase == Phase::Shop;
        if in_shop && !director.in_shop {
            audio.play_on_bus(SHOP_ENTER, MixBus::SFX);
        }
        director.in_shop = in_shop;

        if director.set.kind == SetKind::Battle {
            let level_up = hud.phase == Phase::LevelUp;
            let low = low_hp(&hud);
            let intensity = if director.set == Set::TOWER_CALM {
                0
            } else {
                intensity_target(&hud)
            };
            let goals = layer_goals(intensity, low, level_up);
            let mut tones = [AudioTone::new(60, Waveform::Sine, 1, 0); MAX_TONES];
            for slot in 0..BATTLE_TONE_LAYERS.len() {
                let gain = approach(director.gain[slot], goals[slot], step * 255 / GAIN_RAMP_MS);
                director.gain[slot] = gain;
                let count = schedule(
                    &BATTLE_TONE_LAYERS[slot],
                    &mut director.cursors[slot],
                    now_ms,
                    gain,
                    &mut tones,
                );
                for tone in &tones[..count] {
                    audio.tone_on_bus(*tone, MixBus::MUSIC);
                }
            }
            let beat = if low && !level_up {
                heartbeat_goal(&hud)
            } else {
                0
            };
            let pulse = approach(director.heartbeat, beat, step * 255 / GAIN_RAMP_MS);
            director.heartbeat = pulse;
            let count = schedule(
                &HEARTBEAT,
                &mut director.cursors[3],
                now_ms,
                pulse,
                &mut tones,
            );
            for tone in &tones[..count] {
                audio.tone_on_bus(*tone, MixBus::MUSIC);
            }
        }
    });
    if super::achievement_due(now_ms) {
        audio.stop(ACHIEVEMENT);
    }
}

/// Stops the layers of the playing set and starts `next`'s in the same
/// frame, so every layer of the new set starts on the same sample.
fn switch(audio: &AudioHandle, director: &mut Director, next: Set, now_ms: u64) {
    let mut layers = [Layer::NONE; MAX_LAYERS];
    let mut count = set_layers(director.set, &mut layers);
    for layer in &layers[..count] {
        audio.stop(layer.cue);
    }
    count = set_layers(next, &mut layers);
    for layer in &layers[..count] {
        if layer.gain > 0 {
            audio.play_on(layer.cue, MixBus::MUSIC, layer.gain, DEFAULT_VOICE_PRIORITY);
        }
    }
    director.set = next;
    director.set_start = now_ms;
    director.cursors = [Cursor::new(now_ms); 4];
    if next.kind != SetKind::Battle {
        director.gain = [0; 3];
        director.heartbeat = 0;
    }
}

/// The looping set a frame of the game asks for. A paused arena is silent,
/// a level-up keeps the fight's set and only ducks the sequenced layers.
pub(super) fn target_set(screen: Screen, hud: &HudView, paused: bool) -> Set {
    match screen {
        Screen::Splash => Set::NONE,
        Screen::Title | Screen::CharSelect | Screen::WeaponSelect => Set::MENU,
        Screen::Results => Set::NONE,
        Screen::Arena => {
            if paused {
                return Set::NONE;
            }
            match hud.phase {
                Phase::Shop => Set::SHOP,
                Phase::Victory | Phase::Defeat => Set::NONE,
                _ => match hud.boss_name {
                    Some(kind) => {
                        let phase = if hud.boss_phase > 0 {
                            hud.boss_phase
                        } else {
                            boss_phase(hud.boss_hp_pct)
                        };
                        Set::boss(boss_variant_for(hud.boss_role, kind), phase)
                    }
                    None if hud.tower_active
                        && hud.phase == Phase::Arena
                        && hud.enemy_count == 0 =>
                    {
                        Set::TOWER_CALM
                    }
                    None => Set::BATTLE,
                },
            }
        }
    }
}

/// The Boss's phase from its health: 1 above 66%, 2 at or below it, 3 at or
/// below 33%. The simulation's own `BossPhase` event fires at the same
/// thresholds and plays the stinger; this drives which layers play.
pub(super) fn boss_phase(boss_hp_pct: i32) -> u8 {
    if boss_hp_pct <= 33 {
        3
    } else if boss_hp_pct <= 66 {
        2
    } else {
        1
    }
}

/// Whether the clock is within a frame of a bar line of the set that started
/// at `set_start`.
pub(super) fn at_bar_line(now_ms: u64, set_start: u64, set: Set) -> bool {
    let timing = set_timing(set);
    let bar = u64::from(timing.bar_ms);
    let elapsed = now_ms.saturating_sub(set_start);
    let in_loop = elapsed % u64::from(timing.loop_ms);
    let position = in_loop % bar;
    // Before any bar line the bar has finished its notes. After one, the next
    // bar has not started, unless this is the top of the loop, where the
    // first bar starts at once.
    position + BAR_SLACK_MS > bar || (position < BAR_SLACK_MS && in_loop >= bar)
}

/// How heated a fight is, 0 to 255:
/// - Classic mode: wave progress, crowd size, and player hurt.
/// - Tower mode: 0 in calm/cleared rooms, scaling across `0..=255` from live
///   crowd, floor/lap/debt pressure, and combo heat / player hurt so fierce
///   fights reliably bring in both `lead` and `high` layers.
pub(super) fn intensity_target(hud: &HudView) -> u16 {
    let hurt = if hud.max_hp > 0 {
        255 - hud.hp.clamp(0, hud.max_hp) as u32 * 255 / hud.max_hp as u32
    } else {
        0
    };
    if hud.tower_active {
        if hud.enemy_count == 0 {
            return 0;
        }
        let crowd = hud.enemy_count.min(14) * 255 / 14;
        let floor_pressure = (24
            + (u32::from(hud.tower_floor.saturating_sub(1)) + u32::from(hud.tower_lap) * 3) * 44
            + u32::from(hud.debt_pct) * 2)
            .min(255);
        let heat_and_hurt = (u32::from(hud.combo_tier) * 85).min(255).max(hurt);
        return ((crowd * 115 + floor_pressure * 70 + heat_and_hurt * 70) / 255) as u16;
    }
    let wave = hud.wave.clamp(1, WAVE_COUNT) as usize - 1;
    let total = (fixed(WAVES[wave].duration) * fixed(10.0_f32))
        .to_int()
        .max(1);
    let left = hud.time_left_tenths.clamp(0, total);
    let progress = (total - left) as u32 * 255 / total as u32;
    let crowd = hud.enemy_count.min(CROWD_FULL) * 255 / CROWD_FULL;
    ((progress * 115 + crowd * 90 + hurt * 50) / 255) as u16
}

fn low_hp(hud: &HudView) -> bool {
    hud.hp > 0 && hud.max_hp > 0 && hud.hp * 4 <= hud.max_hp
}

/// How loud the heartbeat plays, 0 to 200: louder the closer to death.
fn heartbeat_goal(hud: &HudView) -> u16 {
    if low_hp(hud) {
        let used = (hud.hp.clamp(0, hud.max_hp) as u32 * 800 / hud.max_hp as u32).min(200);
        (200 - used) as u16
    } else {
        0
    }
}

/// A share of 255 for an intensity between `from` and `to`.
fn band(intensity: u16, from: u16, to: u16) -> u16 {
    255 * intensity.saturating_sub(from).min(to - from) / (to - from)
}

/// The gain each sequenced layer is heading for at an intensity: the
/// arpeggio comes in first, then the lead, then the high layer. Low health
/// pulls them down a little, a level-up silences them.
pub(super) fn layer_goals(intensity: u16, low: bool, level_up: bool) -> [u16; 3] {
    let scale = if level_up {
        0
    } else if low {
        180
    } else {
        255
    };
    [
        band(intensity, 26, 115) * TONE_GAINS[0] / 255,
        band(intensity, 102, 191) * TONE_GAINS[1] / 255,
        band(intensity, 179, 255) * TONE_GAINS[2] / 255,
    ]
    .map(|goal| goal * scale / 255)
}

/// Moves `current` toward `goal` by at most `step`.
pub(super) fn approach(current: u16, goal: u16, step: u64) -> u16 {
    let step = step.min(255) as u16;
    if current < goal {
        (current + step).min(goal)
    } else if current > goal {
        current.saturating_sub(step)
    } else {
        current
    }
}

/// Fills `out` with the tones of `layer` that start within the look-ahead
/// window and returns how many there are. A silent layer still advances its
/// cursor, so it rejoins in step when its gain comes back.
///
/// A tone's gain is five times the note's velocity scaled by the layer's
/// gain: that is what makes it as loud as a looping note at the same
/// velocity and voice gain.
pub(super) fn schedule(
    layer: &ToneLayer,
    cursor: &mut Cursor,
    now_ms: u64,
    gain: u16,
    out: &mut [AudioTone; MAX_TONES],
) -> usize {
    let horizon = now_ms + LOOKAHEAD_MS;
    let mut count = 0;
    loop {
        let tone = layer.tones[cursor.next as usize];
        let at = cursor.origin + cursor.loops as u64 * layer.loop_ms as u64 + tone.start_ms as u64;
        if at > horizon || count == MAX_TONES {
            break;
        }
        if gain > 0 && at.saturating_add(LATE_MS) >= now_ms {
            let delay = at.saturating_sub(now_ms).min(u64::from(u16::MAX)) as u16;
            let level = (u32::from(tone.velocity) * u32::from(gain) * 5 / 255).min(255) as u8;
            out[count] = AudioTone::new(tone.pitch, tone.waveform, tone.length_ms, level)
                .with_delay_ms(delay);
            count += 1;
        }
        cursor.next += 1;
        if cursor.next as usize == layer.tones.len() {
            cursor.next = 0;
            cursor.loops += 1;
        }
    }
    count
}

/// The ramped gains of the battle's sequenced layers and the heartbeat, for the tests.
#[cfg(test)]
pub(super) fn gains() -> ([u16; 3], u16) {
    DIRECTOR.with(|director| {
        let director = director.borrow();
        (director.gain, director.heartbeat)
    })
}

/// The one-shot phrase for the results screen.
pub(super) fn results_cue(screen: Screen, victory: bool) -> Option<super::CueId> {
    (screen == Screen::Results).then_some(if victory { RESULTS_WIN } else { RESULTS_LOSE })
}

#[system(order = Animation)]
pub fn direct_music(game: model!(Game), audio: res!(optional AudioHandle)) {
    if let Some(audio) = audio {
        follow(game, &audio);
    }
}
