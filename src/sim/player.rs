//! Player avatar state.

use mirui::types::Fixed;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Player {
    pub x: Fixed,
    pub y: Fixed,
    pub vx: Fixed,
    pub vy: Fixed,
    pub facing: Fixed,
    pub hp: Fixed,
    pub max_hp: Fixed,
    /// Blue Slack Shield: absorbs hits before real HP so clean-floor/angel
    /// bonuses stay achievable alongside Brotato numeric HP scaling.
    pub shield: Fixed,
    pub max_shield: Fixed,
    /// Real red-HP lost during the current wave/floor (0 while shield absorbs all hits).
    pub real_hp_lost_wave: Fixed,
    pub radius: Fixed,
    pub invuln: Fixed,
    pub hurt_flash: Fixed,
    pub alive: bool,
    pub revives: u8,
    pub level: u32,
    pub xp: i32,
    pub xp_next: i32,
    pub materials: i32,
    pub pickup_range: Fixed,
    pub walk_cycle: Fixed,
}
