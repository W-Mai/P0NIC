//! Effective stat block and shared combat math.

use mirui::types::Fixed;

use crate::data::STAT_COUNT;

/// Effective character stats, indexed by `Stat as usize`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stats {
    pub values: [i32; STAT_COUNT],
}

impl Stats {
    pub const fn zero() -> Self {
        Stats {
            values: [0; STAT_COUNT],
        }
    }
}

/// Base critical chance before the CritChance stat.
pub const BASE_CRIT_PERCENT: i32 = 5;
pub const BASE_CRIT: Fixed = Fixed::from_ratio(BASE_CRIT_PERCENT, 100);
/// Hard cap on dodge chance.
pub const DODGE_CAP: Fixed = Fixed::from_ratio(3, 5);
/// Player base movement speed (world units / second).
pub const BASE_SPEED: Fixed = Fixed::from_int(290);
/// Player base pickup radius before the Range stat.
pub const BASE_PICKUP: Fixed = Fixed::from_int(70);
/// Player collision radius.
pub const PLAYER_RADIUS: Fixed = Fixed::from_int(14);
/// Base seconds of invulnerability after taking a hit (Danger 0).
pub const HURT_INVULN: Fixed = Fixed::from_int(1);

/// Danger-scaled hurt invulnerability duration (seconds):
/// D0 = 1.00s, D1 = 0.90s, D2 = 0.80s, D3 = 0.70s, D4 = 0.60s, D5 = 0.50s.
pub fn hurt_invuln_for_danger(danger: u8) -> Fixed {
    let tenths = (10 - i32::from(danger.min(5))).max(5);
    Fixed::from_ratio(tenths, 10)
}

/// Danger-scaled close-range relief knockback `(reach, push)` on taking a hit.
/// Gently nudges sticky non-boss mobs off the player without affecting bosses:
/// D0 = (76u, 30u) scaling linearly down to D5 = (46u, 15u).
pub fn hurt_relief_push_for_danger(danger: u8) -> (Fixed, Fixed) {
    let d = i32::from(danger.min(5));
    (Fixed::from_int(76 - d * 6), Fixed::from_int(30 - d * 3))
}

/// Danger-scaled non-boss mob HP multiplier.
/// D0 (`0.76×`) and D1 (`0.90×`) provide a welcoming onboarding ramp,
/// D2 (`1.05×`) sits at the classic standard baseline, and D3–D5 climb steeply
/// up to the original `2.25×` ceiling.
pub fn mob_hp_for_danger(danger: u8) -> Fixed {
    match danger.min(5) {
        0 => Fixed::from_ratio(19, 25), // 0.76x
        1 => Fixed::from_ratio(9, 10),  // 0.90x
        2 => Fixed::from_ratio(21, 20), // 1.05x
        3 => Fixed::from_ratio(27, 20), // 1.35x
        4 => Fixed::from_ratio(7, 4),   // 1.75x
        _ => Fixed::from_ratio(9, 4),   // 2.25x
    }
}

/// Danger-scaled boss HP multiplier (smooth ramp from `0.80×` on D0 to `2.10×` on D5).
pub fn boss_hp_for_danger(danger: u8) -> Fixed {
    match danger.min(5) {
        0 => Fixed::from_ratio(4, 5),   // 0.80x
        1 => Fixed::from_ratio(23, 25), // 0.92x
        2 => Fixed::from_ratio(21, 20), // 1.05x
        3 => Fixed::from_ratio(13, 10), // 1.30x
        4 => Fixed::from_ratio(33, 20), // 1.65x
        _ => Fixed::from_ratio(21, 10), // 2.10x
    }
}

/// Danger-scaled enemy contact & projectile damage multiplier.
/// Keeps D0 (`0.72×`) forgiving for starter HP pools while preserving `2.00×` on D5.
pub fn enemy_dmg_for_danger(danger: u8) -> Fixed {
    match danger.min(5) {
        0 => Fixed::from_ratio(18, 25), // 0.72x
        1 => Fixed::from_ratio(43, 50), // 0.86x
        2 => Fixed::ONE,                // 1.00x
        3 => Fixed::from_ratio(5, 4),   // 1.25x
        4 => Fixed::from_ratio(8, 5),   // 1.60x
        _ => Fixed::from_int(2),        // 2.00x
    }
}

/// Danger-scaled enemy projectile speed multiplier (`0.85×` on D0 up to `1.15×` on D5).
pub fn enemy_bullet_speed_for_danger(danger: u8) -> Fixed {
    match danger.min(5) {
        0 => Fixed::from_ratio(17, 20), // 0.85x
        1 => Fixed::from_ratio(23, 25), // 0.92x
        2 => Fixed::ONE,                // 1.00x
        3 => Fixed::from_ratio(21, 20), // 1.05x
        4 => Fixed::from_ratio(11, 10), // 1.10x
        _ => Fixed::from_ratio(23, 20), // 1.15x
    }
}

/// Danger-scaled Classic wave spawner budget multiplier (`0.88×` on D0 up to `1.50×` on D5).
pub fn spawn_rate_for_danger(danger: u8) -> Fixed {
    match danger.min(5) {
        0 => Fixed::from_ratio(22, 25), // 0.88x
        1 => Fixed::from_ratio(19, 20), // 0.95x
        2 => Fixed::from_ratio(21, 20), // 1.05x
        3 => Fixed::from_ratio(6, 5),   // 1.20x
        4 => Fixed::from_ratio(27, 20), // 1.35x
        _ => Fixed::from_ratio(3, 2),   // 1.50x
    }
}

/// Low-danger Tower non-boss room-clear sustain `(shield_ratio, red_hp_heal)`.
/// Mirrors Classic's forgiving between-wave recovery on D0–D1 without affecting D2+.
pub fn tower_room_clear_recovery(danger: u8) -> (Fixed, Fixed) {
    match danger.min(5) {
        0 => (Fixed::from_ratio(3, 10), Fixed::from_int(4)),
        1 => (Fixed::from_ratio(1, 5), Fixed::from_int(2)),
        _ => (Fixed::ZERO, Fixed::ZERO),
    }
}

/// Damage multiplier from armor: `15 / (armor + 15)`.
///
/// Positive armor reduces damage; negative armor amplifies it. The denominator
/// is floored and the result capped so extreme negative armor cannot diverge.
pub fn armor_multiplier(armor: Fixed) -> Fixed {
    let denom = (armor + Fixed::from_int(15)).max(Fixed::ONE);
    (Fixed::from_int(15) / denom).min(Fixed::from_int(3))
}

/// Clamp a stat value into its metadata bounds.
pub fn clamp_stat(stat: crate::data::Stat, value: i32) -> i32 {
    let m = stat.meta();
    value.clamp(m.min, m.max)
}
