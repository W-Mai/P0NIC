//! Shared arena camera and world → widget projection backed by
//! `mirui_sprite_stack::ViewProjection`.

use core::num::NonZeroU16;

use mirui::types::{Fixed, Fixed64, Point, Rect};
use mirui_sprite_stack::raster::Projection;
use mirui_sprite_stack::{Camera, CameraPoint, Resolution, ViewProjection};

use crate::model::fixed;

/// Camera tilt: a top-down arena with enough pitch to read actor height.
const PITCH_DEG: i32 = 55;
/// Frame pixels per world unit (orthographic zoom).
const ZOOM: Fixed = Fixed::ONE;
/// Third-person tilt: low enough to see the far wall, high enough to read the
/// floor.
const THIRD_PITCH_DEG: i32 = 22;
/// Third-person zoom at the look-at plane, in frame pixels per world unit.
const THIRD_ZOOM: Fixed = Fixed::from_ratio(3, 2);
/// Eye-to-look-at distance in third person; its reciprocal is the perspective.
const THIRD_DISTANCE: i64 = 260;
/// The look-at point rides this far above the player's feet ...
const THIRD_LOOK_UP: i32 = 22;
/// ... and this far ahead, so the player sits in the lower third of the frame.
const THIRD_LOOK_AHEAD: i32 = 30;
/// Keep the torso clear of the lower thumb controls without changing the lens.
const TOUCH_LOOK_UP: i32 = 16;
const TOUCH_LOOK_AHEAD: i32 = 10;
/// Natural frequency (rad/s) and damping ratio of the camera springs. Under 1
/// the spring overshoots a little, which is what makes the swing read as one.
const SPRING_OMEGA: Fixed64 = Fixed64::from_bits(9 * 65_536);
const SPRING_ZETA: Fixed64 = Fixed64::from_bits(40_632);
/// Integration step in seconds (4 ms): keeps omega * h far below 1.
const SPRING_STEP: Fixed64 = Fixed64::from_bits(262);
/// Rest window: inside it a spring snaps onto its goal, so the top-down pose is
/// an exact zero (the floor's rectangle fast path needs one).
const SPRING_REST: Fixed64 = Fixed64::from_bits(128);
const SPRING_REST_SPEED: Fixed64 = Fixed64::from_bits(1_024);
/// Quiet time after the last manual turn before the camera starts drifting
/// toward the fight on its own.
const AUTO_AIM_DELAY_MS: u32 = 2_000;
/// A rival direction has to stay on top this long before the drift switches.
const AUTO_AIM_HOLD_MS: u32 = 400;
/// Time constant of the drift toward the fight, in seconds.
const AUTO_AIM_TAU: Fixed64 = Fixed64::from_bits(58_982);
/// Fastest the drift may turn the heading, in degrees per second.
const AUTO_AIM_RATE: i64 = 80;
/// Faster quiet window when a live Boss dominates third-person combat.
const BOSS_AUTO_AIM_DELAY_MS: u32 = 650;
/// Shorter rival-sector hold when tracking a fast Boss in third person.
const BOSS_AUTO_AIM_HOLD_MS: u32 = 160;
/// Faster time constant (0.45 s) for third-person Boss drift.
const BOSS_AUTO_AIM_TAU: Fixed64 = Fixed64::from_bits(29_491);
/// Fastest Boss drift turn rate, in degrees per second.
const BOSS_AUTO_AIM_RATE: i64 = 125;

/// Where the fight is, as the model sees it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Threat {
    /// Sector around the player that holds the most enemies.
    pub sector: u8,
    /// Camera heading in degrees, in (-180, 180], that looks at it.
    pub heading: Fixed,
    /// True when a live non-phantom Boss dominates the encounter.
    pub boss: bool,
}

/// Live Boss geometry used to couple third-person camera pitch, elevation,
/// look-ahead, and framing zoom dynamically to the Boss's distance and height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BossFraming3D {
    /// Horizontal world distance from the player to the Boss.
    pub dist: Fixed,
    /// Top of the Boss's rendered silhouette above the floor (world units,
    /// including jump/leap elevation).
    pub top_y: Fixed,
    /// Camera heading in degrees, in (-180, 180], looking from player to Boss.
    pub heading: Fixed,
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Inputs for top-down adaptive tactical framing ("大框套小框" upgraded).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FramingInput {
    /// Player world position `[x, y]`.
    pub player: [Fixed; 2],
    /// Live Boss focus world position `[x, y]` (centroid when split), if any.
    pub boss: Option<[Fixed; 2]>,
    /// Concentration-gated mob-room direction & intensity (`|mob_bias| <= 1`),
    /// already suppressed to zero when surrounded or under minimal pressure.
    pub mob_bias: [Fixed; 2],
    /// Manual-aim world position `[x, y]` when Manual Aim mode is active.
    pub manual_aim: Option<[Fixed; 2]>,
    /// Visible world half-extents `[half_w, half_h]` of the current viewport.
    pub view_half: [Fixed; 2],
    /// True when touch controls are active (tighter safe-box clears thumb pads).
    pub touch: bool,
}

/// Desired tactical camera shift from the player plus the hard Player Safe-Box.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FramingSpec {
    /// Target XZ offset added to the player anchor (in world units).
    pub desired: [Fixed; 2],
    /// Hard maximum `|cam - player|` allowed in XZ (world units) so the player
    /// always keeps dodge margin behind them and stays clear of HUDs.
    pub safe_box: [Fixed; 2],
    /// True when Boss-priority framing is driving the offset (tighter damping).
    pub boss_active: bool,
}

fn clamp_ellipse(x: f32, z: f32, rx: f32, rz: f32) -> (f32, f32) {
    if rx <= 0.0 || rz <= 0.0 {
        return (0.0, 0.0);
    }
    let norm = (x / rx).hypot(z / rz);
    if norm > 1.0 {
        (x / norm, z / norm)
    } else {
        (x, z)
    }
}

/// Compute the desired top-down tactical framing offset and hard Player Safe-Box.
///
/// Priority order:
/// 1. Live Boss opposing-side framing (keeps Boss & hero across the frame while
///    ramping smoothly to zero when crossing within 40..120 world units).
/// 2. Concentration-gated mob-wave bias (pulls gently toward one-sided packs;
///    returns to centered when surrounded).
/// 3. Subtle manual-aim cursor peek (always clamped inside the Player Safe-Box).
pub fn compute_framing(input: FramingInput) -> FramingSpec {
    let hw = input.view_half[0].to_f32().max(1.0);
    let hh = input.view_half[1].to_f32().max(1.0);
    let (safe_x, safe_z) = if input.touch {
        (hw * 0.26, hh * 0.22)
    } else {
        (hw * 0.42, hh * 0.34)
    };
    let (peek_rx, peek_rz) = if input.touch {
        (hw * 0.07, hh * 0.06)
    } else {
        (hw * 0.11, hh * 0.09)
    };
    let (peek_x, peek_z) = match input.manual_aim {
        Some(aim) => {
            let ax = (aim[0] - input.player[0]).to_f32() * 0.12;
            let az = (aim[1] - input.player[1]).to_f32() * 0.12;
            clamp_ellipse(ax, az, peek_rx, peek_rz)
        }
        None => (0.0, 0.0),
    };

    let (raw_x, raw_z, boss_active) = if let Some(boss) = input.boss {
        let vx = (boss[0] - input.player[0]).to_f32();
        let vz = (boss[1] - input.player[1]).to_f32();
        let dist = vx.hypot(vz);
        let ramp = if dist <= 40.0 {
            0.0
        } else if dist >= 120.0 {
            1.0
        } else {
            let t = (dist - 40.0) / 80.0;
            t * t * (3.0 - 2.0 * t)
        };
        (
            vx * 0.44 * ramp + peek_x * 0.5,
            vz * 0.44 * ramp + peek_z * 0.5,
            true,
        )
    } else {
        let (mob_x, mob_z) = if input.touch {
            (hw * 0.15, hh * 0.13)
        } else {
            (hw * 0.24, hh * 0.20)
        };
        (
            input.mob_bias[0].to_f32() * mob_x + peek_x,
            input.mob_bias[1].to_f32() * mob_z + peek_z,
            false,
        )
    };

    let (dx, dz) = clamp_ellipse(raw_x, raw_z, safe_x, safe_z);
    FramingSpec {
        desired: [Fixed::from_f32(dx), Fixed::from_f32(dz)],
        safe_box: [Fixed::from_f32(safe_x), Fixed::from_f32(safe_z)],
        boss_active,
    }
}

/// Critically smooth the tactical framing offset with an exponential ease and a
/// hard speed cap so Boss teleports or pack shifts never whip the camera.
pub fn step_framing_offset(
    current: [Fixed; 2],
    desired: [Fixed; 2],
    boss_active: bool,
    dt_ms: u32,
) -> [Fixed; 2] {
    let dx = (desired[0] - current[0]).to_f32();
    let dz = (desired[1] - current[1]).to_f32();
    let dist = dx.hypot(dz);
    if dist < 0.5 {
        return desired;
    }
    let dt_ms_f = dt_ms.min(100) as f32;
    let (tau_ms, max_speed) = if boss_active {
        (220.0_f32, 320.0_f32)
    } else {
        (420.0_f32, 190.0_f32)
    };
    let alpha = 1.0 - (-dt_ms_f / tau_ms).exp();
    let mut step = dist * alpha;
    let cap = max_speed * (dt_ms_f / 1000.0);
    if step > cap {
        step = cap;
    }
    if step >= dist {
        return desired;
    }
    let ratio = step / dist;
    [
        current[0] + Fixed::from_f32(dx * ratio),
        current[1] + Fixed::from_f32(dz * ratio),
    ]
}

/// Hard Player Safe-Box guard: clamps `cam` in XZ relative to `player` so high
/// speed dashes or rapid Boss blinks never push the player near screen edges.
pub fn clamp_camera_to_player_safe_box(
    cam: [Fixed; 3],
    player: [Fixed; 3],
    safe_box: [Fixed; 2],
) -> [Fixed; 3] {
    [
        cam[0].clamp(player[0] - safe_box[0], player[0] + safe_box[0]),
        cam[1],
        cam[2].clamp(player[2] - safe_box[1], player[2] + safe_box[1]),
    ]
}

/// Maximum logical pixel area that uses `1×` world resolution on compact /
/// mobile viewports (`min(w, h) < 560`), covering phones up to iPhone Pro Max
/// (`440×956` = 420K px) and modern Android flagships while keeping wide desktop
/// windows on the `2×` `640×360` pixel-art grid.
const COMPACT_NATIVE_MAX_SHORT: u16 = 560;
const COMPACT_NATIVE_MAX_LONG: u16 = 1024;
const COMPACT_NATIVE_MAX_AREA: u32 = 450_000;

/// Integer pixel-art resolution for wide / desktop viewports: a `640×360` frame
/// at `2×` on `1280×720` desktop.
pub fn resolution() -> Resolution {
    Resolution::Integer {
        limit: [NonZeroU16::new(640).unwrap(), NonZeroU16::new(640).unwrap()],
        minimum: [160, 112],
        scale: NonZeroU16::new(2).unwrap(),
    }
}

/// Viewport-adaptive integer pixel-art resolution:
/// - Wide / desktop (`min(w, h) >= 560`): `640×360` at `2×` on `1280×720`.
/// - Compact / mobile (`390×844` portrait, `844×390` landscape, etc.): `1×`
///   logical pixels (`390×844` / `844×390` ≈ 329K world pixels, 4× more detail
///   than halving to `195×422`), blitted at exact `2×` integer scale onto
///   2× Retina mobile canvases with zero fractional resampling.
/// - When a struggling mobile host activates reduced budget (`reduced == true`),
///   steps cleanly down to `2×` (`195×422`) directly at the world rasterizer for
///   genuine 4× CPU savings without any fractional offscreen resample.
pub fn resolution_for_budget(viewport: [u16; 2], reduced: bool) -> Resolution {
    let short = viewport[0].min(viewport[1]);
    let long = viewport[0].max(viewport[1]);
    let area = u32::from(short) * u32::from(long);
    if !reduced
        && short > 0
        && short < COMPACT_NATIVE_MAX_SHORT
        && long <= COMPACT_NATIVE_MAX_LONG
        && area <= COMPACT_NATIVE_MAX_AREA
    {
        Resolution::Integer {
            limit: [
                NonZeroU16::new(COMPACT_NATIVE_MAX_LONG).unwrap(),
                NonZeroU16::new(COMPACT_NATIVE_MAX_LONG).unwrap(),
            ],
            minimum: [160, 112],
            scale: NonZeroU16::new(1).unwrap(),
        }
    } else {
        resolution()
    }
}

/// Active viewport-adaptive resolution consulting the mobile adaptive budget.
pub fn resolution_for(viewport: [u16; 2]) -> Resolution {
    resolution_for_budget(
        viewport,
        crate::is_mobile_host() && crate::is_reduced_mobile_budget(),
    )
}

/// Adaptive FOV zoom multiplier for small / mobile viewports: returns `1.0` on
/// desktop (`>= 620×340` fitted frame) and zooms out smoothly down to `0.42×`
/// on compact portrait/landscape phones so players keep a wide dodgeable view.
pub fn viewport_fov_scale(viewport: Rect) -> Fixed {
    if viewport.w <= Fixed::ZERO || viewport.h <= Fixed::ZERO {
        return Fixed::ONE;
    }
    let (_, _, _, pixels) = placement(viewport);
    let short = i32::from(pixels[0].min(pixels[1])).max(1);
    let long = i32::from(pixels[0].max(pixels[1])).max(1);
    let s_ratio = Fixed::from_ratio(short, 340);
    let l_ratio = Fixed::from_ratio(long, 620);
    s_ratio
        .min(l_ratio)
        .clamp(Fixed::from_ratio(42, 100), Fixed::ONE)
}

/// Damped spring on a scalar; `value` chases `goal`.
#[derive(Clone, Copy, Debug)]
struct Spring {
    value: Fixed64,
    velocity: Fixed64,
}

impl Spring {
    const fn at(value: Fixed64) -> Self {
        Self {
            value,
            velocity: Fixed64::ZERO,
        }
    }

    /// Semi-implicit Euler in [`SPRING_STEP`] slices, then a snap at rest.
    fn step(&mut self, goal: Fixed64, dt: Fixed64) {
        let mut left = dt;
        while left > Fixed64::ZERO {
            let h = if left > SPRING_STEP {
                SPRING_STEP
            } else {
                left
            };
            let accel = -(SPRING_OMEGA
                * (SPRING_ZETA * 2 * self.velocity + SPRING_OMEGA * (self.value - goal)));
            self.velocity += accel * h;
            self.value += self.velocity * h;
            left -= h;
        }
        let offset = self.value - goal;
        if magnitude(offset) < SPRING_REST && magnitude(self.velocity) < SPRING_REST_SPEED {
            self.value = goal;
            self.velocity = Fixed64::ZERO;
        }
    }
}

fn magnitude(value: Fixed64) -> Fixed64 {
    if value < Fixed64::ZERO { -value } else { value }
}

/// Fold an angle in degrees into (-180, 180].
fn wrap_degrees(value: Fixed64) -> Fixed64 {
    let degrees = value.to_fixed().to_int();
    Fixed64::from_int(i64::from((degrees + 180).rem_euclid(360) - 180))
}

/// The camera rig: which view the player asked for, and the springs that carry
/// the camera between the top-down and the third-person pose.
#[derive(Clone, Copy, Debug)]
pub struct CameraRig {
    /// The view the springs are heading for.
    pub third_person: bool,
    pub(super) touch: bool,
    blend: Spring,
    yaw: Spring,
    /// Heading the player steers in third person, in degrees.
    heading: Fixed64,
    /// Milliseconds since the player last turned the camera by hand.
    idle_ms: u32,
    /// Cooldown preventing rapid repeated 180-degree quick-turn spins.
    quick_turn_cd_ms: u32,
    /// Sector the drift is heading for, and how long a rival has led it.
    aim_sector: u8,
    aim_hold_ms: u32,
    /// Direction the drift is easing toward: the last accepted threat heading.
    aim_heading: Fixed64,
    /// True while the current third-person drift target is a live Boss.
    aim_boss: bool,
    /// Smoothed cinematic zoom multiplier (1 = normal).
    zoom: Fixed,
    zoom_target: Fixed,
    /// Dynamic third-person pitch offset driven by live Boss distance & height (deg).
    boss_pitch_delta: f32,
    /// Dynamic third-person look-up offset driven by live Boss distance & height.
    boss_look_up_delta: f32,
    /// Dynamic third-person look-ahead offset driven by live Boss distance.
    boss_look_ahead_delta: f32,
    /// Dynamic third-person framing zoom scale for live Boss proportion (1 = neutral).
    boss_zoom_scale: f32,
}

impl Default for CameraRig {
    fn default() -> Self {
        Self::new()
    }
}

impl CameraRig {
    pub fn new() -> Self {
        Self {
            third_person: false,
            touch: false,
            blend: Spring::at(Fixed64::ZERO),
            yaw: Spring::at(Fixed64::ZERO),
            heading: Fixed64::ZERO,
            idle_ms: 0,
            quick_turn_cd_ms: 0,
            aim_sector: u8::MAX,
            aim_hold_ms: 0,
            aim_heading: Fixed64::ZERO,
            aim_boss: false,
            zoom: Fixed::ONE,
            zoom_target: Fixed::ONE,
            boss_pitch_delta: 0.0,
            boss_look_up_delta: 0.0,
            boss_look_ahead_delta: 0.0,
            boss_zoom_scale: 1.0,
        }
    }

    /// Restore the settled pose directly instead of flying across the map.
    pub(crate) fn restore(&mut self, third_person: bool, facing: Fixed) {
        *self = Self::new();
        if third_person {
            self.toggle(facing * 180 / Fixed::PI);
            self.yaw = Spring::at(self.heading);
            self.blend = Spring::at(Fixed64::ONE);
        }
    }

    /// Swap the target view. The third-person camera starts behind the player,
    /// whose sim facing is `facing` in radians (0 = +x, 90° = +y).
    pub fn toggle(&mut self, facing: Fixed) {
        self.third_person = !self.third_person;
        self.yaw.value = wrap_degrees(self.yaw.value);
        self.yaw.velocity = Fixed64::ZERO;
        self.idle_ms = 0;
        self.quick_turn_cd_ms = 0;
        self.aim_hold_ms = 0;
        self.aim_boss = false;
        if self.third_person {
            self.heading = wrap_degrees(Fixed64::from_int(90) - Fixed64::from(facing));
        }
    }

    /// Smooth 180-degree third-person quick-turn with 260ms cooldown so rapid
    /// taps cannot stack into chaotic 540-degree spins. No-op in top-down view.
    pub fn quick_turn_180(&mut self) -> bool {
        if !self.third_person || self.quick_turn_cd_ms > 0 {
            return false;
        }
        self.turn(Fixed::from_int(180));
        self.quick_turn_cd_ms = 260;
        true
    }

    /// Steer the third-person heading; ignored in the top-down view.
    pub fn turn(&mut self, degrees: Fixed) {
        if self.third_person {
            self.heading += Fixed64::from(degrees);
            self.idle_ms = 0;
            self.aim_hold_ms = 0;
        }
    }

    /// Direct 1:1 touch look-drag rotation: moves both heading and yaw immediately
    /// without under-damped spring lag or overshoot, while resetting auto-drift.
    pub fn turn_direct(&mut self, degrees: Fixed) {
        if self.third_person {
            let delta = Fixed64::from(degrees);
            self.heading += delta;
            self.yaw.value = self.heading;
            self.yaw.velocity = Fixed64::ZERO;
            self.idle_ms = 0;
            self.aim_hold_ms = 0;
        }
    }

    /// Keep auto-drift paused while a player is holding a look finger or
    /// actively steering movement so the camera never hijacks their heading.
    pub fn hold_drift(&mut self) {
        if self.third_person {
            self.idle_ms = 0;
            self.aim_hold_ms = 0;
        }
    }

    /// Ease the heading toward `threat` once the player has left the camera
    /// alone for [`AUTO_AIM_DELAY_MS`] (or [`BOSS_AUTO_AIM_DELAY_MS`] when a
    /// live Boss dominates the fight). The drift never pauses: a rival sector
    /// must lead for the hold window before the direction changes, and the
    /// approach is exponential under a speed cap, so the turn is slow in and
    /// slow out while still yielding immediately to manual `turn()`.
    pub fn drift(&mut self, dt_ms: u32, threat: Option<Threat>) {
        self.idle_ms = self.idle_ms.saturating_add(dt_ms);
        let boss_active = threat.is_some_and(|t| t.boss);
        self.aim_boss = boss_active;
        let delay = if boss_active {
            BOSS_AUTO_AIM_DELAY_MS
        } else {
            AUTO_AIM_DELAY_MS
        };
        if !self.third_person || self.idle_ms < delay {
            return;
        }
        let Some(threat) = threat else {
            self.aim_hold_ms = 0;
            return;
        };
        let hold = if boss_active {
            BOSS_AUTO_AIM_HOLD_MS
        } else {
            AUTO_AIM_HOLD_MS
        };
        if threat.sector != self.aim_sector {
            self.aim_hold_ms = self.aim_hold_ms.saturating_add(dt_ms);
            if self.aim_hold_ms >= hold {
                self.aim_sector = threat.sector;
                self.aim_heading = Fixed64::from(threat.heading);
                self.aim_hold_ms = 0;
            }
        } else {
            // Same sector: follow its slowly moving mean direction.
            self.aim_heading = Fixed64::from(threat.heading);
            self.aim_hold_ms = 0;
        }
        let dt = Fixed64::from_int(i64::from(dt_ms.min(1000))) / Fixed64::from_int(1000);
        let delta = wrap_degrees(self.aim_heading - self.heading);
        let (tau, rate) = if boss_active {
            (BOSS_AUTO_AIM_TAU, BOSS_AUTO_AIM_RATE)
        } else {
            (AUTO_AIM_TAU, AUTO_AIM_RATE)
        };
        let cap = Fixed64::from_int(rate) * dt;
        self.heading += (delta * (dt / tau)).clamp(-cap, cap);
    }

    /// The heading the springs are sent to, in degrees.
    pub fn heading(&self) -> Fixed {
        self.heading.to_fixed()
    }

    /// Whether the camera is free to drift toward the fight.
    pub fn auto_aiming(&self) -> bool {
        let delay = if self.aim_boss {
            BOSS_AUTO_AIM_DELAY_MS
        } else {
            AUTO_AIM_DELAY_MS
        };
        self.third_person && self.idle_ms >= delay
    }

    /// Advance both springs by `dt_ms`.
    pub fn step(&mut self, dt_ms: u32) {
        self.quick_turn_cd_ms = self.quick_turn_cd_ms.saturating_sub(dt_ms);
        let zt = (Fixed::from_ratio(dt_ms.min(1000) as i32, 1000) * 6).min(Fixed::ONE);
        self.zoom += (self.zoom_target - self.zoom) * zt;
        let dt = Fixed64::from_int(i64::from(dt_ms.min(1000))) / Fixed64::from_int(1000);
        self.blend.step(
            if self.third_person {
                Fixed64::ONE
            } else {
                Fixed64::ZERO
            },
            dt,
        );
        self.yaw.step(
            if self.third_person {
                self.heading
            } else {
                Fixed64::ZERO
            },
            dt,
        );
    }

    /// 0 at the top-down pose, 1 at the third-person pose, a little past either
    /// while the spring overshoots.
    /// Cinematic zoom target; the rig eases toward it each step.
    pub fn set_zoom_target(&mut self, z: Fixed) {
        self.zoom_target = z;
    }

    pub fn zoom(&self) -> Fixed {
        self.zoom
    }

    /// Target `(pitch_delta, look_up_delta, look_ahead_delta, zoom_scale)` for
    /// dynamic Boss-coupled third-person framing relative to neutral 3D defaults.
    fn boss_framing_goals(
        &self,
        boss: Option<BossFraming3D>,
        ref_yaw: Fixed64,
    ) -> (f32, f32, f32, f32) {
        let Some(bf) = boss else {
            return (0.0, 0.0, 0.0, 1.0);
        };
        let angle_diff = wrap_degrees(Fixed64::from(bf.heading) - ref_yaw)
            .to_fixed()
            .to_f32();
        let cos_a = angle_diff.to_radians().cos();
        // Full framing across the entire front ±90° hemisphere (no strafe wobble);
        // eases gracefully toward neutral if the player deliberately turns away.
        let view_w = smoothstep(-0.75, 0.0, cos_a) * 0.65 + 0.35;
        let dist = bf.dist.to_f32().max(0.0);
        let top_y = bf.top_y.to_f32().max(0.0);
        let close_t = smoothstep(340.0, 80.0, dist);
        let height_excess = ((top_y - 72.0) / 60.0).clamp(0.0, 1.2);
        // Lower pitch looks higher up to frame close/tall/leaping Bosses;
        // higher pitch opens the arena floor when the Boss is far away while
        // keeping the Boss's crown comfortably clear of the top Boss HP bar.
        let target_pitch =
            (25.0 - 7.5 * close_t - 3.5 * (height_excess - 0.35).max(0.0)).clamp(14.5, 27.0);
        let (neutral_up, neutral_ahead, target_up, target_ahead) = if self.touch {
            (
                TOUCH_LOOK_UP as f32,
                TOUCH_LOOK_AHEAD as f32,
                (17.0 + 6.0 * close_t + 7.0 * height_excess).clamp(14.0, 32.0),
                (18.0 - 8.0 * close_t).clamp(8.0, 22.0),
            )
        } else {
            (
                THIRD_LOOK_UP as f32,
                THIRD_LOOK_AHEAD as f32,
                (24.0 + 9.0 * close_t + 10.0 * height_excess).clamp(20.0, 44.0),
                (32.0 - 16.0 * close_t).clamp(14.0, 34.0),
            )
        };
        let target_zoom = (0.90 - 0.05 * close_t - 0.04 * height_excess).clamp(0.80, 1.00);
        (
            (target_pitch - THIRD_PITCH_DEG as f32) * view_w,
            (target_up - neutral_up) * view_w,
            (target_ahead - neutral_ahead) * view_w,
            1.0 + (target_zoom - 1.0) * view_w,
        )
    }

    /// Smoothly adapt third-person pitch, look elevation, look-ahead, and zoom
    /// to keep both the player's dodge floor and the live Boss's full vertical
    /// silhouette framed in balanced proportion.
    pub fn update_boss_framing(&mut self, dt_ms: u32, boss: Option<BossFraming3D>) {
        let active = if self.third_person { boss } else { None };
        let (gp, gu, ga, gz) = self.boss_framing_goals(active, self.heading);
        let tau_ms = if active.is_some() {
            280.0_f32
        } else {
            420.0_f32
        };
        let alpha = 1.0 - (-(dt_ms.min(1000) as f32) / tau_ms).exp();
        let step_f = |cur: f32, goal: f32, snap_neutral: f32| {
            let next = cur + (goal - cur) * alpha;
            if active.is_none() && (next - snap_neutral).abs() < 0.002 {
                snap_neutral
            } else {
                next
            }
        };
        self.boss_pitch_delta = step_f(self.boss_pitch_delta, gp, 0.0);
        self.boss_look_up_delta = step_f(self.boss_look_up_delta, gu, 0.0);
        self.boss_look_ahead_delta = step_f(self.boss_look_ahead_delta, ga, 0.0);
        self.boss_zoom_scale = step_f(self.boss_zoom_scale, gz, 1.0);
    }

    /// Snap the dynamic third-person Boss framing immediately (used on view
    /// toggle so pressing `V` swings straight into the Boss-proportioned pose).
    pub fn snap_boss_framing(&mut self, boss: Option<BossFraming3D>) {
        let active = if self.third_person { boss } else { None };
        let (gp, gu, ga, gz) = self.boss_framing_goals(active, self.heading);
        self.boss_pitch_delta = gp;
        self.boss_look_up_delta = gu;
        self.boss_look_ahead_delta = ga;
        self.boss_zoom_scale = gz;
    }

    /// Effective third-person pitch in degrees (lower = more upward tilt).
    pub fn third_pitch(&self) -> Fixed {
        Fixed::from_int(THIRD_PITCH_DEG) + Fixed::from_f32(self.boss_pitch_delta)
    }

    /// Effective third-person look-up height above the floor (world units).
    pub fn third_look_up(&self) -> Fixed {
        let base = if self.touch {
            TOUCH_LOOK_UP
        } else {
            THIRD_LOOK_UP
        };
        Fixed::from_int(base) + Fixed::from_f32(self.boss_look_up_delta)
    }

    /// Effective third-person look-ahead along camera yaw (world units).
    pub fn third_look_ahead(&self) -> Fixed {
        let base = if self.touch {
            TOUCH_LOOK_AHEAD
        } else {
            THIRD_LOOK_AHEAD
        };
        Fixed::from_int(base) + Fixed::from_f32(self.boss_look_ahead_delta)
    }

    /// Effective third-person Boss framing zoom scale (`1.0` when neutral).
    pub fn third_boss_zoom(&self) -> Fixed {
        Fixed::from_f32(self.boss_zoom_scale)
    }

    /// Ease the heading toward a world direction (degrees) during a beat
    /// without resetting manual-turn idle tracking.
    pub fn cine_look(&mut self, deg: Fixed, dt_ms: u32) {
        let delta = wrap_degrees(Fixed64::from(deg) - self.heading).to_fixed();
        let t = (Fixed::from_ratio(dt_ms.min(1000) as i32, 1000) * 5).min(Fixed::ONE);
        self.heading += Fixed64::from(delta * t);
    }

    pub fn blend(&self) -> Fixed {
        self.blend
            .value
            .to_fixed()
            .clamp(Fixed::from_ratio(-1, 10), Fixed::from_ratio(6, 5))
    }

    /// Current heading in degrees; 0 looks along +z (up-screen in the top-down
    /// view).
    pub fn yaw(&self) -> Fixed {
        self.yaw.value.to_fixed()
    }

    /// A stationary inner disc, an eased follow band and a hard outer limit.
    /// Measure the discs at the focus plane, independent of DPI and world
    /// render quality. A circular window doesn't pan when only yaw changes.
    pub(super) fn follow_center(
        &self,
        current: [Fixed; 3],
        target: [Fixed; 3],
        view: Rect,
        dt_ms: u32,
    ) -> [Fixed; 3] {
        let (_, _, _, pixels) = placement(view);
        let scale = lerp(ZOOM, THIRD_ZOOM * self.third_boss_zoom(), self.blend())
            * self.zoom
            * viewport_fov_scale(view);
        let span = f32::from(pixels[0].min(pixels[1])) / scale.to_f32().max(0.01);
        // Fractions of the short side, and the time constant in milliseconds.
        let (inner, outer, tau) = if self.touch {
            (0.015, 0.070, 45.0)
        } else {
            (0.030, 0.125, 80.0)
        };
        let dx = (target[0] - current[0]).to_f32();
        let dz = (target[2] - current[2]).to_f32();
        let distance = (dx * dx + dz * dz).sqrt();
        if distance <= span * inner {
            return current;
        }
        // Ease only the excess. Clamp the remaining lag, even on a dash
        // or a skipped frame. Never feed shake back into the follow centre.
        let decay = (-(dt_ms as f32) / tau).exp();
        let lag = (span * inner + (distance - span * inner) * decay).min(span * outer);
        let ratio = lag / distance;
        [
            target[0] - Fixed::from_f32(dx * ratio),
            target[1],
            target[2] - Fixed::from_f32(dz * ratio),
        ]
    }
}

/// The top-down scene camera centred on a stage point (world x/y → stage x/z).
pub fn camera(center: [Fixed; 3]) -> Camera {
    Camera {
        center,
        yaw_deg: Fixed::ZERO,
        pitch_deg: Fixed::from_int(PITCH_DEG),
        roll_deg: Fixed::ZERO,
        scale: ZOOM,
        focal_distance: None,
        range: Fixed::from_int(460),
    }
}

/// The scene camera for a follow centre and a rig: the top-down pose at rest,
/// the third-person pose at full blend, and every pose between while the
/// springs swing. `center` is the stage point the view follows.
pub fn rig_camera(center: [Fixed; 3], rig: &CameraRig) -> Camera {
    let blend = rig.blend();
    let yaw = rig.yaw();
    if blend.is_zero() && yaw.is_zero() {
        let mut cam = camera(center);
        cam.scale = ZOOM * rig.zoom();
        return cam;
    }
    let perspective = Fixed64::from(blend) / Fixed64::from_int(THIRD_DISTANCE);
    let focal_distance =
        (perspective > Fixed64::ZERO).then(|| (Fixed64::ONE / perspective).to_fixed());
    let ahead = rig.third_look_ahead() * blend;
    let up = rig.third_look_up() * blend;
    Camera {
        center: [
            center[0] + Fixed::sin_deg(yaw) * ahead,
            center[1] + up,
            center[2] + Fixed::cos_deg(yaw) * ahead,
        ],
        yaw_deg: yaw,
        pitch_deg: lerp(Fixed::from_int(PITCH_DEG), rig.third_pitch(), blend),
        roll_deg: Fixed::ZERO,
        scale: lerp(ZOOM, THIRD_ZOOM * rig.third_boss_zoom(), blend) * rig.zoom(),
        focal_distance,
        range: Fixed::from_int(460),
    }
}

fn lerp(from: Fixed, to: Fixed, t: Fixed) -> Fixed {
    from + (to - from) * t
}

fn viewport_pixels(viewport: Rect) -> [u16; 2] {
    [
        viewport.w.to_int().clamp(0, u16::MAX as i32) as u16,
        viewport.h.to_int().clamp(0, u16::MAX as i32) as u16,
    ]
}

/// Frame placement (origin + per-axis frame→widget scale) for a viewport.
pub(super) fn placement(viewport: Rect) -> (Point, Fixed, Fixed, [u16; 2]) {
    let vp = viewport_pixels(viewport);
    let frame = resolution_for(vp).fit(vp);
    let pixels = frame.pixels();
    match frame.integer_scale() {
        Some(scale) => {
            let s = Fixed::from(scale.get());
            let w = Fixed::from(pixels[0]) * s;
            let h = Fixed::from(pixels[1]) * s;
            let origin = Point::new(
                viewport.x + ((viewport.w - w) / 2).round(),
                viewport.y + ((viewport.h - h) / 2).round(),
            );
            (origin, s, s, pixels)
        }
        None => {
            let sx = viewport.w / Fixed::from(pixels[0].max(1));
            let sy = viewport.h / Fixed::from(pixels[1].max(1));
            (Point::new(viewport.x, viewport.y), sx, sy, pixels)
        }
    }
}

/// The crate's camera-space projection for a frame: the perspective is the
/// reciprocal of the eye-to-target distance, zero for the orthographic pose.
pub(super) fn projection(camera: Camera, pixels: [u16; 2]) -> Projection {
    ViewProjection::from_camera(camera, pixels.map(usize::from))
        .map(|vp| vp.projection())
        .unwrap_or(Projection {
            perspective: Fixed64::ZERO,
            slope: Fixed::ZERO,
            scale: camera.scale,
            center: [Fixed::from(pixels[0]) / 2, Fixed::from(pixels[1]) / 2],
        })
}

/// World-space eye position for perspective cameras, or `None` for orthographic views.
pub(super) fn eye_position(camera: Camera) -> Option<[Fixed; 3]> {
    ViewProjection::from_camera(
        Camera {
            scale: Fixed::ONE,
            ..camera
        },
        [1, 1],
    )
    .ok()?
    .eye_position()
}

/// World point → camera space: right, up and depth, the basis the crate's
/// projection takes. Depth is 0 on the plane through `camera.center`.
pub fn to_camera(camera: Camera, world: [Fixed; 3]) -> [Fixed; 3] {
    let vp = ViewProjection::from_camera(
        Camera {
            scale: Fixed::ONE,
            focal_distance: None,
            ..camera
        },
        [1, 1],
    )
    .expect("unit orthographic camera is always valid");
    let p = vp.world_to_camera(world);
    [p.right, p.up, p.depth]
}

/// Shallowest depth the projection accepts: `project_camera` rejects a
/// denominator (1 + depth * perspective) below 0.12, so this keeps a margin.
pub fn near_depth(camera: Camera) -> Fixed {
    match camera.focal_distance {
        Some(distance) => -distance * Fixed::from_ratio(87, 100),
        None => Fixed::MIN,
    }
}

/// Camera space → widget logical pixels and the widget scale there (pixels per
/// world unit at that depth). `None` behind the near plane.
pub fn project_camera_space(
    camera: Camera,
    viewport: Rect,
    right: Fixed,
    up: Fixed,
    depth: Fixed,
) -> Option<(Point, Fixed)> {
    let (origin, sx, sy, pixels) = placement(viewport);
    if pixels.contains(&0) {
        return None;
    }
    let [fx, fy, scale, _] =
        projection(camera, pixels).project_camera(CameraPoint::new(right, up, depth))?;
    Some((
        Point::new(origin.x + fx * sx, origin.y + fy * sy),
        scale * sx,
    ))
}

/// Project a stage point (world x/y mapped to x/z, height y) to widget logical
/// pixels. `None` when the point is behind the camera or the viewport is empty.
pub fn project(camera: Camera, viewport: Rect, world: [Fixed; 3]) -> Option<Point> {
    let vp = viewport_pixels(viewport);
    let frame = resolution_for(vp).fit(vp);
    let pixels = frame.pixels();
    if pixels.contains(&0) {
        return None;
    }
    ViewProjection::from_camera(camera, pixels.map(usize::from))
        .ok()?
        .project_to_viewport(world, viewport, frame)
        .map(|p| p.point)
}

/// Project a world segment, cutting through the near plane before dividing.
/// Both floor edges and aim lines can end behind the third-person camera.
pub(super) fn project_segment(
    cam: Camera,
    view: Rect,
    a: [Fixed; 3],
    b: [Fixed; 3],
) -> Option<(Point, Point)> {
    let (origin, sx, sy, pixels) = placement(view);
    if pixels.contains(&0) {
        return None;
    }
    let [pa, pb] = ViewProjection::from_camera(cam, pixels.map(usize::from))
        .ok()?
        .project_segment(a, b)?;
    Some((
        Point::new(origin.x + pa.point.x * sx, origin.y + pa.point.y * sy),
        Point::new(origin.x + pb.point.x * sx, origin.y + pb.point.y * sy),
    ))
}

/// Height of the combat reticle above the floor, shared by picking and display.
pub(crate) const AIM_HEIGHT: Fixed = Fixed::from_int(8);

/// Intersect a pointer ray with the reticle plane via `ViewProjection::unproject_viewport_ray`.
/// At or above the horizon the ray keeps its bearing and ends at the world boundary.
pub(crate) fn pointer_aim(
    cam: Camera,
    view: Rect,
    pointer: [Fixed; 2],
    player: [Fixed; 2],
    bounds: [Fixed; 2],
) -> Option<[Fixed; 2]> {
    if !view.w.is_positive() || !view.h.is_positive() || !cam.scale.is_positive() {
        return None;
    }
    let vp_px = viewport_pixels(view);
    let frame = resolution_for(vp_px).fit(vp_px);
    let pixels = frame.pixels();
    if pixels.contains(&0) {
        return None;
    }
    let vp = ViewProjection::from_camera(cam, pixels.map(usize::from)).ok()?;
    let ray = vp.unproject_viewport_ray(Point::new(pointer[0], pointer[1]), view, frame)?;
    let wide64 = |v: Fixed64| v.to_bits() as f64 / 65536.0;
    let [ox, oy, oz] = ray.origin.map(wide64);
    let [dx, dy, dz] = ray.direction.map(wide64);
    let px = f64::from(player[0].to_f32());
    let pz = f64::from(player[1].to_f32());
    let plane_y = f64::from(AIM_HEIGHT.to_f32());
    let persp = wide64(vp.projection().perspective);
    let aim_ray = if dy < -1e-8 {
        let t = (plane_y - oy) / dy;
        if persp == 0.0 || 1.0 + t * persp >= 0.12 {
            [ox + t * dx - px, oz + t * dz - pz]
        } else {
            [dx * 1e6, dz * 1e6]
        }
    } else {
        [dx * 1e6, dz * 1e6]
    };
    Some(clip_aim(player, aim_ray, bounds))
}

/// Clip the entire ray. Independently clamping each coordinate would bend
/// diagonal aim towards the corner when the hero is near a wall.
pub(crate) fn clip_aim(player: [Fixed; 2], ray: [f64; 2], bounds: [Fixed; 2]) -> [Fixed; 2] {
    let start = player.map(|p| f64::from(p.to_f32()));
    let mut reach = 1.0_f64;
    for axis in 0..2 {
        if ray[axis] > 0.0 {
            reach = reach.min((f64::from(bounds[axis].to_f32()) - start[axis]) / ray[axis]);
        } else if ray[axis] < 0.0 {
            reach = reach.min(-start[axis] / ray[axis]);
        }
    }
    core::array::from_fn(|i| Fixed::from_f32((start[i] + ray[i] * reach.max(0.0)) as f32))
}

/// True while the camera is the plain top-down pose, where world axes map to
/// screen axes and a floor cell projects to an axis-aligned rectangle.
pub fn is_flat(camera: Camera) -> bool {
    camera.yaw_deg.is_zero() && camera.focal_distance.is_none()
}

/// Continuous `0.0` (orthographic top-down) .. `1.0` (full third-person) weight
/// derived from `camera.focal_distance`, so wall heights, vertical shading, and
/// fog ease smoothly into the exact 2D pose without snapping on the last frame.
pub(super) fn perspective_weight(camera: Camera) -> f64 {
    match camera.focal_distance {
        Some(d) if d.is_positive() => {
            (THIRD_DISTANCE as f64 / f64::from(d.to_f32())).clamp(0.0, 1.0)
        }
        _ => 0.0,
    }
}

/// Widget y of the horizon: where the ground plane runs off to depth infinity.
/// `None` without perspective, or when the camera looks level or up.
pub fn horizon_y(camera: Camera, viewport: Rect) -> Option<Fixed> {
    if !camera.pitch_deg.is_positive() {
        return None;
    }
    let (origin, _, sy, pixels) = placement(viewport);
    if pixels.contains(&0) {
        return None;
    }
    let frame_y = ViewProjection::from_camera(camera, pixels.map(usize::from))
        .ok()?
        .horizon_y()?;
    Some(origin.y + frame_y * sy)
}

/// Half-extents of the visible world rectangle around the camera centre, used
/// for clamping the follow camera and culling off-screen actors.
pub fn visible_half(camera: Camera, viewport: Rect) -> [Fixed; 2] {
    let (_, _, _, pixels) = placement(viewport);
    let sp = Fixed::sin_deg(camera.pitch_deg).max(Fixed::from_ratio(1, 4));
    let scale = camera.scale.max(Fixed::from_ratio(1, 64));
    [
        Fixed::from(pixels[0]) / (scale * 2),
        Fixed::from(pixels[1]) / (scale * 2 * sp),
    ]
}

/// Where the live boss is on screen, for the HUD's edge marker.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BossIndicator {
    /// Widget logical pixels.
    pub x: Fixed,
    pub y: Fixed,
    /// Whether that point is inside the viewport.
    pub on_screen: bool,
    /// Direction from the viewport centre to the boss, in radians.
    pub angle: Fixed,
}

thread_local! {
    static INDICATOR: std::cell::Cell<Option<BossIndicator>> = const { std::cell::Cell::new(None) };
}

/// Publish the arena frame's boss marker (called by the arena view system).
pub fn publish_boss_indicator(ind: Option<BossIndicator>) {
    INDICATOR.with(|c| c.set(ind));
}

/// The last arena frame's boss marker; `None` when no boss is alive, or the
/// arena is not painting.
pub fn boss_indicator() -> Option<BossIndicator> {
    INDICATOR.with(|c| c.get())
}

/// Clamp a follow-camera centre so the view stays inside the active world bounds.
pub fn clamp_center(center: [Fixed; 3], half: [Fixed; 2], bounds: [Fixed; 2]) -> [Fixed; 3] {
    let (aw, ah) = (fixed(bounds[0]), fixed(bounds[1]));
    let cx = if half[0] * 2 >= aw {
        aw / 2
    } else {
        center[0].clamp(half[0], aw - half[0])
    };
    let cz = if half[1] * 2 >= ah {
        ah / 2
    } else {
        center[2].clamp(half[1], ah - half[1])
    };
    [cx, center[1], cz]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picking_preserves_diagonal_bearing_at_a_wall_and_handles_the_horizon() {
        let f = Fixed::from_int;
        assert_eq!(
            clip_aim([f(95), f(25)], [40.0, 80.0], [f(100); 2]),
            [f(100), f(35)]
        );
        let mut rig = CameraRig::new();
        rig.restore(true, Fixed::ZERO);
        let center = [f(800), f(450)];
        let bounds = [f(1600), f(900)];
        let cam = rig_camera([center[0], Fixed::ZERO, center[1]], &rig);
        assert_eq!(pointer_aim(cam, Rect::ZERO, center, center, bounds), None);
        let view = Rect::new(f(0), f(0), f(1280), f(720));
        let sky = pointer_aim(cam, view, [f(640), f(0)], center, bounds).unwrap();
        assert_eq!(sky, [bounds[0], center[1]]);
        let pos = [center[0], AIM_HEIGHT, center[1]];
        let behind = [f(400), AIM_HEIGHT, center[1]];
        assert!(project(cam, view, behind).is_none());
        let (start, end) =
            project_segment(cam, view, pos, behind).expect("visible portion of the sightline");
        assert_eq!(start.x, end.x);
        assert!(start.y < view.h && end.y > view.h);
    }

    #[test]
    fn touch_has_a_smaller_quiet_zone_and_limits_diagonal_dash_lag() {
        let mut rig = CameraRig::new();
        let origin = [Fixed::ZERO; 3];
        let tiny = [Fixed::ONE, Fixed::ZERO, Fixed::ONE];
        let step = [Fixed::from_int(8), Fixed::ZERO, Fixed::ZERO];
        let dash = [Fixed::from_int(50), Fixed::ZERO, Fixed::from_int(50)];
        for (w, h) in [(640, 294), (360, 784), (570, 227)] {
            let view = Rect::new(
                Fixed::ZERO,
                Fixed::ZERO,
                Fixed::from_int(w),
                Fixed::from_int(h),
            );
            rig.touch = false;
            assert_eq!(rig.follow_center(origin, step, view, 16), origin);
            rig.touch = true;
            assert_eq!(rig.follow_center(origin, tiny, view, 16), origin);
            let moved = rig.follow_center(origin, step, view, 16);
            assert!(moved[0] > Fixed::ZERO && moved[0] < step[0]);
            let after = rig.follow_center(origin, dash, view, 8);
            let mut cam = camera(after);
            cam.scale = viewport_fov_scale(view);
            let p = project(cam, view, dash).unwrap();
            let dx = (p.x - view.w / 2).to_f32();
            let dy = (p.y - view.h / 2).to_f32();
            assert!(dx.hypot(dy) <= w.min(h) as f32 * 0.07 + 1.0);
            let reversed = rig.follow_center(after, origin, view, 8);
            assert!(reversed[0] < after[0] && reversed[0] > Fixed::ZERO);
        }
    }

    #[test]
    fn follow_eases_by_elapsed_time_without_overshooting_at_high_refresh() {
        let mut rig = CameraRig::new();
        rig.touch = true;
        let view = Rect::new(
            Fixed::ZERO,
            Fixed::ZERO,
            Fixed::from_int(640),
            Fixed::from_int(294),
        );
        let goal = [Fixed::from_int(20), Fixed::ZERO, Fixed::ZERO];
        let chase = |frames: u32| {
            let mut center = [Fixed::ZERO; 3];
            for i in 0..frames {
                let dt = (i + 1) * 1000 / frames - i * 1000 / frames;
                let next = rig.follow_center(center, goal, view, dt);
                assert!(next[0] >= center[0] && next[0] < goal[0]);
                center = next;
            }
            center[0]
        };
        assert!((chase(60) - chase(120)).abs() < Fixed::from_ratio(1, 10));
    }

    #[test]
    fn compute_framing_keeps_boss_opposite_without_close_flip_or_safe_box_breach() {
        let f = Fixed::from_int;
        let view_half = [f(320), f(220)];
        let player = [f(600), f(500)];

        // Close crossing (< 40u): zero offset so overlapping the Boss never flips the camera.
        let close = compute_framing(FramingInput {
            player,
            boss: Some([f(625), f(510)]),
            mob_bias: [Fixed::ZERO; 2],
            manual_aim: None,
            view_half,
            touch: false,
        });
        assert_eq!(close.desired, [Fixed::ZERO; 2]);
        assert!(close.boss_active);

        // Mid-range Boss (300u right): shifts toward Boss (~44% = 132u) inside safe box (134.4u).
        let mid = compute_framing(FramingInput {
            player,
            boss: Some([f(900), f(500)]),
            mob_bias: [Fixed::ZERO; 2],
            manual_aim: None,
            view_half,
            touch: false,
        });
        assert!(mid.desired[0] > f(120) && mid.desired[0] <= mid.safe_box[0]);
        assert_eq!(mid.desired[1], Fixed::ZERO);

        // Extreme far Boss (900u diagonal): strictly clamped inside elliptical Safe-Box.
        let far = compute_framing(FramingInput {
            player,
            boss: Some([f(1500), f(1400)]),
            mob_bias: [Fixed::ZERO; 2],
            manual_aim: None,
            view_half,
            touch: false,
        });
        assert!(far.desired[0].abs() <= far.safe_box[0] + Fixed::ONE);
        assert!(far.desired[1].abs() <= far.safe_box[1] + Fixed::ONE);

        // Touch mode uses a tighter Safe-Box so the hero stays clear of thumb pads.
        let touch_far = compute_framing(FramingInput {
            player,
            boss: Some([f(1500), f(500)]),
            mob_bias: [Fixed::ZERO; 2],
            manual_aim: None,
            view_half,
            touch: true,
        });
        assert!(touch_far.safe_box[0] < far.safe_box[0]);
        assert!(touch_far.desired[0] <= touch_far.safe_box[0] + Fixed::ONE);

        // Surrounded mobs (mob_bias = 0) yield zero framing shift.
        let surrounded = compute_framing(FramingInput {
            player,
            boss: None,
            mob_bias: [Fixed::ZERO; 2],
            manual_aim: None,
            view_half,
            touch: false,
        });
        assert_eq!(surrounded.desired, [Fixed::ZERO; 2]);
        assert!(!surrounded.boss_active);

        // Speed-capped framing glide prevents teleport whip and snaps cleanly to zero.
        let step = step_framing_offset([Fixed::ZERO; 2], [f(200), Fixed::ZERO], true, 16);
        assert!(step[0] > Fixed::ZERO && step[0] <= f(6));
        assert_eq!(
            step_framing_offset(
                [Fixed::from_ratio(1, 4), Fixed::ZERO],
                [Fixed::ZERO; 2],
                false,
                16
            ),
            [Fixed::ZERO; 2]
        );

        // Hard Player Safe-Box guard clamps extreme lag cleanly.
        let clamped = clamp_camera_to_player_safe_box(
            [f(900), Fixed::ZERO, f(800)],
            [f(600), Fixed::ZERO, f(500)],
            [f(134), f(75)],
        );
        assert_eq!(clamped, [f(734), Fixed::ZERO, f(575)]);
    }

    #[test]
    fn boss_3d_framing_tilts_up_when_close_or_leaping_and_opens_floor_when_far() {
        let f = Fixed::from_int;
        let view = Rect::new(Fixed::ZERO, Fixed::ZERO, f(1280), f(720));
        let mut rig = CameraRig::new();
        rig.restore(true, Fixed::PI / 2); // yaw = 0 (+z)

        let far = BossFraming3D {
            dist: f(340),
            top_y: f(90),
            heading: Fixed::ZERO,
        };
        rig.snap_boss_framing(Some(far));
        let cam_far = rig_camera([Fixed::ZERO; 3], &rig);
        let far_pitch = cam_far.pitch_deg.to_f32();
        let far_crown = project(cam_far, view, [Fixed::ZERO, f(90), f(340)]).unwrap();
        let far_hero = project(cam_far, view, [Fixed::ZERO, Fixed::ZERO, Fixed::ZERO]).unwrap();
        let far_crown_frac = (far_crown.y / view.h).to_f32();
        let far_hero_frac = (far_hero.y / view.h).to_f32();
        assert!(
            far_pitch > 24.0,
            "far Boss should steepen pitch: {far_pitch}"
        );
        assert!(
            (0.13..=0.45).contains(&far_crown_frac),
            "far Boss crown should sit cleanly below the top Boss HP bar: frac={far_crown_frac}"
        );
        assert!(
            (0.55..=0.90).contains(&far_hero_frac),
            "far hero feet should sit cleanly above bottom HUD: frac={far_hero_frac}"
        );

        let close = BossFraming3D {
            dist: f(90),
            top_y: f(90),
            heading: Fixed::ZERO,
        };
        rig.snap_boss_framing(Some(close));
        let cam_close = rig_camera([Fixed::ZERO; 3], &rig);
        let close_pitch = cam_close.pitch_deg.to_f32();
        let close_crown = project(cam_close, view, [Fixed::ZERO, f(90), f(90)]).unwrap();
        let close_hero = project(cam_close, view, [Fixed::ZERO, Fixed::ZERO, Fixed::ZERO]).unwrap();
        let close_crown_frac = (close_crown.y / view.h).to_f32();
        let close_hero_frac = (close_hero.y / view.h).to_f32();
        assert!(
            close_pitch < 19.0 && close_pitch < far_pitch - 6.0,
            "close Boss should tilt up strongly: close={close_pitch} far={far_pitch}"
        );
        assert!(
            (0.12..=0.50).contains(&close_crown_frac),
            "close Boss crown should stay well below Boss HP bar: frac={close_crown_frac}"
        );
        assert!(
            (0.55..=0.90).contains(&close_hero_frac),
            "close hero feet should stay above bottom HUD: frac={close_hero_frac}"
        );

        let leap = BossFraming3D {
            dist: f(90),
            top_y: f(134),
            heading: Fixed::ZERO,
        };
        rig.snap_boss_framing(Some(leap));
        let cam_leap = rig_camera([Fixed::ZERO; 3], &rig);
        let leap_pitch = cam_leap.pitch_deg.to_f32();
        let leap_crown = project(cam_leap, view, [Fixed::ZERO, f(134), f(90)]).unwrap();
        let leap_crown_frac = (leap_crown.y / view.h).to_f32();
        assert!(
            leap_pitch < close_pitch - 1.5,
            "leaping Boss should tilt further up: leap={leap_pitch} close={close_pitch}"
        );
        assert!(
            leap_crown_frac >= 0.12,
            "leaping Boss crown must clear top HUD: frac={leap_crown_frac}"
        );

        // Removing the Boss eases smoothly back to exact neutral 3D defaults.
        for _ in 0..200 {
            rig.update_boss_framing(33, None);
        }
        assert_eq!(rig.third_pitch(), Fixed::from_int(THIRD_PITCH_DEG));
        assert_eq!(rig.third_look_up(), Fixed::from_int(THIRD_LOOK_UP));
        assert_eq!(rig.third_look_ahead(), Fixed::from_int(THIRD_LOOK_AHEAD));
        assert_eq!(rig.third_boss_zoom(), Fixed::ONE);
    }

    #[test]
    fn resolution_for_budget_uses_crisp_1x_on_mobile_and_steps_to_2x_when_reduced() {
        let port = resolution_for_budget([390, 844], false).fit([390, 844]);
        assert_eq!(port.pixels(), [390, 844]);
        assert_eq!(port.integer_scale().map(NonZeroU16::get), Some(1));

        let land = resolution_for_budget([844, 390], false).fit([844, 390]);
        assert_eq!(land.pixels(), [844, 390]);
        assert_eq!(land.integer_scale().map(NonZeroU16::get), Some(1));

        // Struggling mobile host steps down cleanly at the Grid rasterizer (4x fewer pixels).
        let reduced = resolution_for_budget([390, 844], true).fit([390, 844]);
        assert_eq!(reduced.pixels(), [195, 422]);
        assert_eq!(reduced.integer_scale().map(NonZeroU16::get), Some(2));

        // Wide desktop keeps the exact 2x 640x360 pixel-art grid unchanged.
        let desktop = resolution_for_budget([1280, 720], false).fit([1280, 720]);
        assert_eq!(desktop.pixels(), [640, 360]);
        assert_eq!(desktop.integer_scale().map(NonZeroU16::get), Some(2));
    }

    #[test]
    fn quick_turn_180_works_only_in_3d_respects_cooldown_and_resets_cleanly() {
        let mut rig = CameraRig::new();
        // Disabled in 2D top-down.
        assert!(!rig.quick_turn_180());

        // Enter 3D and let the blend settle.
        rig.toggle(Fixed::ZERO);
        assert!(rig.third_person);
        for _ in 0..40 {
            rig.step(33);
        }

        // First trigger rotates target heading by +180 deg and sets 260ms cooldown.
        assert!(rig.quick_turn_180());
        assert!(
            !rig.quick_turn_180(),
            "cooldown must block rapid re-trigger"
        );

        // After stepping 260ms, cooldown clears and yaw has swung strongly toward 180 deg.
        for _ in 0..16 {
            rig.step(20);
        }
        assert!(
            rig.yaw().to_f32() > 140.0,
            "yaw should turn smoothly toward 180 deg, got {}",
            rig.yaw().to_f32()
        );
        // Idle timer was reset by turn(), so drift() won't yank heading back immediately.
        rig.drift(16, None);
        assert!(rig.quick_turn_180(), "trigger allowed again after cooldown");

        // restore() and toggle() clear any active quick-turn cooldown.
        rig.restore(true, Fixed::ZERO);
        assert!(rig.quick_turn_180(), "restore must clear cooldown");
        rig.toggle(Fixed::ZERO); // back to 2D
        rig.toggle(Fixed::ZERO); // back to 3D
        assert!(rig.quick_turn_180(), "toggle must clear cooldown");
    }
}
