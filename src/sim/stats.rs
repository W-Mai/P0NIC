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
/// Seconds of invulnerability after taking a hit.
pub const HURT_INVULN: Fixed = Fixed::from_ratio(2, 5);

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
