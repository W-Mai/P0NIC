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

use mirui::audio::{AudioHandle, AudioTone, Waveform};
use mirui::prelude::*;

use super::music::{
    BATTLE_TONE_LAYERS, HEARTBEAT, Layer, MAX_LAYERS, Set, SetKind, TONE_GAINS, ToneLayer,
    boss_variant, set_layers, set_timing,
};
use super::{ACHIEVEMENT, BOSS_PHASE, PAUSE, RESULTS_LOSE, RESULTS_WIN, RESUME, SHOP_ENTER};
use crate::data::{WAVE_COUNT, WAVES};
use crate::model::{GameHandle, HudView, Screen, fixed};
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
    game: Option<GameHandle>,
    /// The looping set that is playing.
    set: Set,
    /// When the playing set started; its bar lines follow from that.
    set_start: u64,
    last_ms: u64,
    paused: bool,
    in_shop: bool,
    /// Whether `start` has ever run. Without a host at install time the
    /// director stays silent.
    started: bool,
    /// The Boss phase the director last saw, 0 when no Boss is up.
    boss_phase: u8,
    /// Ramped gains of the battle's sequenced layers: arpeggio, lead, high.
    gain: [u16; 3],
    heartbeat: u16,
    cursors: [Cursor; 4],
}

impl Director {
    const fn new() -> Self {
        Self {
            game: None,
            set: Set::NONE,
            set_start: 0,
            last_ms: 0,
            paused: false,
            in_shop: false,
            started: false,
            boss_phase: 0,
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

pub(super) fn attach(game: &GameHandle) {
    DIRECTOR.with(|director| director.borrow_mut().game = Some(game.clone()));
}

/// Starts `set` at once, whatever was playing.
#[cfg(any(
    all(feature = "sdl-audio", not(target_arch = "wasm32")),
    target_arch = "wasm32",
    test
))]
pub(super) fn start(audio: &AudioHandle, set: Set, now_ms: u64) {
    DIRECTOR.with(|director| {
        let mut director = director.borrow_mut();
        switch(audio, &mut director, set, now_ms);
        director.started = true;
        director.last_ms = now_ms;
    });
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

        // A set swap waits for a bar line, so no layer is cut mid-note and
        // the new set starts with every layer in step. The results screen
        // has nothing to wait for.
        let target = target_set(screen, &hud, paused);
        let settled = screen == Screen::Results;
        let on_line = director.set.kind == SetKind::None
            || at_bar_line(now_ms, director.set_start, director.set);
        if target != director.set && (settled || on_line) {
            switch(audio, &mut director, target, now_ms);
            if let Some(cue) = results_cue(
                screen,
                game.summary().is_some_and(|summary| summary.victory),
            ) {
                audio.play(cue);
            }
        }

        // A Boss that enters its second or third phase gets a stinger at
        // once; its layers change on the bar line.
        let phase = if target.kind == SetKind::Boss {
            target.phase
        } else {
            0
        };
        if phase >= 2 && phase != director.boss_phase {
            audio.play(BOSS_PHASE);
        }
        director.boss_phase = phase;

        // Transitions the game does not announce with a cue of its own.
        if paused != director.paused {
            director.paused = paused;
            audio.play(if paused { PAUSE } else { RESUME });
        }
        let in_shop = screen == Screen::Arena && hud.phase == Phase::Shop;
        if in_shop && !director.in_shop {
            audio.play(SHOP_ENTER);
        }
        director.in_shop = in_shop;

        if director.set.kind == SetKind::Battle {
            let level_up = hud.phase == Phase::LevelUp;
            let low = low_hp(&hud);
            let goals = layer_goals(intensity_target(&hud), low, level_up);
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
                    audio.tone(*tone);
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
                audio.tone(*tone);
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
        audio.play_with_gain(layer.cue, layer.gain);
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
                    Some(kind) => Set::boss(boss_variant(kind), boss_phase(hud.boss_hp_pct)),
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

/// How heated a fight is, 0 to 255: how far the wave has run, how many
/// enemies are up, and how hurt the player is.
pub(super) fn intensity_target(hud: &HudView) -> u16 {
    let wave = hud.wave.clamp(1, WAVE_COUNT) as usize - 1;
    let total = (fixed(WAVES[wave].duration) * fixed(10.0_f32))
        .to_int()
        .max(1);
    let left = hud.time_left_tenths.clamp(0, total);
    let progress = (total - left) as u32 * 255 / total as u32;
    let crowd = hud.enemy_count.min(CROWD_FULL) * 255 / CROWD_FULL;
    let hurt = if hud.max_hp > 0 {
        255 - hud.hp.clamp(0, hud.max_hp) as u32 * 255 / hud.max_hp as u32
    } else {
        0
    };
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
pub fn direct_music(audio: res!(optional AudioHandle)) {
    if let Some(audio) = audio {
        let game = DIRECTOR.with(|director| director.borrow().game.clone());
        if let Some(game) = game {
            follow(&game, &audio);
        }
    }
}
