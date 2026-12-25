//! Cross-platform micro-haptics and gamepad dual-rumble feedback.
//!
//! Single-frame aggregator: multiple simultaneous combat events collapse to the
//! strongest [`HapticPulse`] per frame, throttled by a `>= 45 ms` global
//! cooldown, gated by `settings::haptics() && !is_disabled()`, and strictly
//! limited to high-impact player moments (never routine shots or grazes).

use std::cell::Cell;

use crate::input::InputMode;

/// Minimum interval (ms) between consecutive physical haptic pulses.
pub const HAPTIC_COOLDOWN_MS: u64 = 45;

/// One bounded haptic/rumble impulse across gamepad motors and phone vibration.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HapticPulse {
    /// Low-frequency (heavy) motor amplitude (`0..=65535`).
    pub low: u16,
    /// High-frequency (crisp) motor amplitude (`0..=65535`).
    pub high: u16,
    /// Gamepad rumble duration in milliseconds.
    pub duration_ms: u32,
    /// Mobile browser `navigator.vibrate` duration in milliseconds.
    pub phone_ms: u32,
}

impl HapticPulse {
    /// Ranking metric for single-frame strongest-pulse aggregation.
    #[inline]
    pub const fn strength(self) -> u32 {
        (self.low as u32) + (self.high as u32) + self.duration_ms * 128
    }
}

/// Just-Dodge bullet graze slow-mo window (crisp high-frequency snap).
pub const JUST_DODGE: HapticPulse = HapticPulse {
    low: 0x4000,
    high: 0xA000,
    duration_ms: 55,
    phone_ms: 14,
};

/// Boss BSOD stagger break or phase shift (deep resonant rumble).
pub const BOSS_IMPACT: HapticPulse = HapticPulse {
    low: 0xC000,
    high: 0x7000,
    duration_ms: 160,
    phone_ms: 35,
};

/// Three-piece 3D mecha transformation assembly.
pub const TRANSFORM: HapticPulse = HapticPulse {
    low: 0x9000,
    high: 0xB000,
    duration_ms: 120,
    phone_ms: 28,
};

/// Real red-HP player damage (never fired on blue shield deflections).
pub const PLAYER_HP_HIT: HapticPulse = HapticPulse {
    low: 0xD000,
    high: 0x5000,
    duration_ms: 110,
    phone_ms: 25,
};

/// Secret cracked wall breach or 240-bullet OOM Supernova fusion.
pub const MAJOR_BREACH: HapticPulse = HapticPulse {
    low: 0xE000,
    high: 0x9000,
    duration_ms: 150,
    phone_ms: 30,
};

thread_local! {
    static DISABLED: Cell<bool> = const { Cell::new(false) };
    static PENDING: Cell<Option<HapticPulse>> = const { Cell::new(None) };
    static LAST_FIRED_MS: Cell<u64> = const { Cell::new(0) };
}

/// Silence all haptic outputs (used in headless tests and `P0NIC_SILENT=1`).
pub fn set_disabled(disabled: bool) {
    DISABLED.with(|d| d.set(disabled));
    if disabled {
        PENDING.with(|p| p.set(None));
    }
}

/// Whether physical haptics are silenced for this host process.
pub fn is_disabled() -> bool {
    DISABLED.with(Cell::get)
}

/// Queue a haptic pulse for the current frame, keeping the strongest impulse.
pub fn queue(pulse: HapticPulse) {
    if is_disabled() || !crate::settings::haptics() {
        return;
    }
    PENDING.with(|slot| {
        let next = match slot.get() {
            Some(prev) if prev.strength() >= pulse.strength() => prev,
            _ => pulse,
        };
        slot.set(Some(next));
    });
}

/// Flush the aggregated frame pulse if cooldown and user settings allow it.
/// Returns `Some(pulse)` when a pulse passed throttling and reached the backend.
pub fn flush(mode: InputMode, now_ms: u64) -> Option<HapticPulse> {
    let pulse = PENDING.with(|slot| slot.take())?;
    if is_disabled() || !crate::settings::haptics() {
        return None;
    }
    let last = LAST_FIRED_MS.with(Cell::get);
    if last > 0 && now_ms.saturating_sub(last) < HAPTIC_COOLDOWN_MS {
        return None;
    }
    LAST_FIRED_MS.with(|c| c.set(now_ms.max(1)));
    dispatch_platform(mode, pulse);
    Some(pulse)
}

#[cfg(all(feature = "desktop", not(target_arch = "wasm32")))]
fn dispatch_platform(mode: InputMode, pulse: HapticPulse) {
    if mode != InputMode::Gamepad {
        return;
    }
    // SAFETY: `SDL_WasInit` checks the gamecontroller subsystem before touching
    // any SDL device handle. `SDL_GameControllerFromInstanceID` returns a
    // borrowed pointer owned by mirui's gamepad plugin and is NEVER closed here.
    unsafe {
        if sdl2::sys::SDL_WasInit(sdl2::sys::SDL_INIT_GAMECONTROLLER) == 0 {
            return;
        }
        let count = sdl2::sys::SDL_NumJoysticks();
        for idx in 0..count {
            let instance_id = sdl2::sys::SDL_JoystickGetDeviceInstanceID(idx);
            if instance_id < 0 {
                continue;
            }
            let ctrl = sdl2::sys::SDL_GameControllerFromInstanceID(instance_id);
            if !ctrl.is_null() {
                let _ = sdl2::sys::SDL_GameControllerRumble(
                    ctrl,
                    pulse.low,
                    pulse.high,
                    pulse.duration_ms,
                );
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn dispatch_platform(mode: InputMode, pulse: HapticPulse) {
    use wasm_bindgen::JsCast;
    use wasm_bindgen::JsValue;
    use wasm_bindgen::closure::Closure;

    let Some(win) = web_sys::window() else {
        return;
    };
    let nav = win.navigator();
    match mode {
        InputMode::Touch => {
            let has_vibrate = js_sys::Reflect::get(&nav, &JsValue::from_str("vibrate"))
                .ok()
                .is_some_and(|v| v.is_function());
            if has_vibrate {
                let _ = nav.vibrate_with_duration(pulse.phone_ms);
            }
        }
        InputMode::Gamepad => {
            thread_local! {
                static NOOP_CATCH: Closure<dyn FnMut(JsValue)> =
                    Closure::wrap(Box::new(|_: JsValue| {}) as Box<dyn FnMut(JsValue)>);
            }
            let Ok(pads) = nav.get_gamepads() else {
                return;
            };
            let len = pads.length();
            for i in 0..len {
                let pad = pads.get(i);
                if pad.is_null() || pad.is_undefined() {
                    continue;
                }
                let Ok(actuator) =
                    js_sys::Reflect::get(&pad, &JsValue::from_str("vibrationActuator"))
                else {
                    continue;
                };
                if actuator.is_null() || actuator.is_undefined() {
                    continue;
                }
                let Ok(play_fn) = js_sys::Reflect::get(&actuator, &JsValue::from_str("playEffect"))
                else {
                    continue;
                };
                let Ok(func) = play_fn.dyn_into::<js_sys::Function>() else {
                    continue;
                };
                let params = js_sys::Object::new();
                let _ = js_sys::Reflect::set(
                    &params,
                    &JsValue::from_str("startDelay"),
                    &JsValue::from_f64(0.0),
                );
                let _ = js_sys::Reflect::set(
                    &params,
                    &JsValue::from_str("duration"),
                    &JsValue::from_f64(f64::from(pulse.duration_ms)),
                );
                let _ = js_sys::Reflect::set(
                    &params,
                    &JsValue::from_str("weakMagnitude"),
                    &JsValue::from_f64(f64::from(pulse.high) / 65535.0),
                );
                let _ = js_sys::Reflect::set(
                    &params,
                    &JsValue::from_str("strongMagnitude"),
                    &JsValue::from_f64(f64::from(pulse.low) / 65535.0),
                );
                if let Ok(ret) = func.call2(&actuator, &JsValue::from_str("dual-rumble"), &params)
                    && let Ok(promise) = ret.dyn_into::<js_sys::Promise>()
                {
                    NOOP_CATCH.with(|cb| {
                        let _ = promise.catch(cb);
                    });
                }
            }
        }
        InputMode::Keyboard => {}
    }
}

#[cfg(all(
    feature = "mobile",
    not(feature = "desktop"),
    not(target_arch = "wasm32")
))]
fn dispatch_platform(_mode: InputMode, _pulse: HapticPulse) {
    // Native mobile vibration bridge placeholder (safe no-op until host hook).
}

#[cfg(not(any(feature = "desktop", feature = "mobile", target_arch = "wasm32")))]
fn dispatch_platform(_mode: InputMode, _pulse: HapticPulse) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aggregator_picks_strongest_pulse_and_respects_cooldown_and_gates() {
        set_disabled(false);
        LAST_FIRED_MS.with(|c| c.set(0));
        PENDING.with(|c| c.set(None));
        crate::settings::apply_extended(100, false, true, false, 100, 100, false, [0; 16]);

        queue(JUST_DODGE);
        queue(BOSS_IMPACT);
        queue(PLAYER_HP_HIT);
        // Keyboard mode still exercises aggregator & cooldown without touching SDL rumble.
        assert_eq!(flush(InputMode::Keyboard, 1_000), Some(BOSS_IMPACT));
        // Second pulse within 45ms cooldown is suppressed.
        queue(TRANSFORM);
        assert_eq!(flush(InputMode::Keyboard, 1_020), None);
        // Pulse after >= 45ms passes.
        queue(TRANSFORM);
        assert_eq!(flush(InputMode::Keyboard, 1_050), Some(TRANSFORM));

        // Disabled gate drops pulses cleanly.
        set_disabled(true);
        queue(MAJOR_BREACH);
        assert_eq!(flush(InputMode::Keyboard, 2_000), None);
        set_disabled(false);
    }
}
