//! Shared arena camera and the world → widget projection.
//!
//! There is no public world→widget projector, so the mapping is reproduced here
//! once and used by the ground view, the fx view and the `StackViewport` alike.
//! It mirrors `mirui_sprite_stack`'s `ViewProjection` exactly: world→camera via
//! the yaw/pitch basis, camera→frame pixels via the public `Projection`, then
//! frame pixels→widget logical pixels via the integer-resolution placement.

use core::num::NonZeroU16;

use mirui::types::{Fixed, Fixed64, Point, Rect};
use mirui_sprite_stack::raster::Projection;
use mirui_sprite_stack::{Camera, Resolution};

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

/// Where the fight is, as the model sees it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Threat {
    /// Sector around the player that holds the most enemies.
    pub sector: u8,
    /// Camera heading in degrees, in (-180, 180], that looks at it.
    pub heading: Fixed,
}

/// Integer pixel-art resolution: a 640×360 frame at 2× on 1280×720 desktop,
/// while square `640×640` limits and low `160×112` minimums prevent portrait
/// (`390×844`) and landscape (`844×390`) phones from overscaling or cropping.
pub fn resolution() -> Resolution {
    Resolution::Integer {
        limit: [NonZeroU16::new(640).unwrap(), NonZeroU16::new(640).unwrap()],
        minimum: [160, 112],
        scale: NonZeroU16::new(2).unwrap(),
    }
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
    /// Sector the drift is heading for, and how long a rival has led it.
    aim_sector: u8,
    aim_hold_ms: u32,
    /// Direction the drift is easing toward: the last accepted threat heading.
    aim_heading: Fixed64,
    /// Smoothed cinematic zoom multiplier (1 = normal).
    zoom: Fixed,
    zoom_target: Fixed,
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
            aim_sector: u8::MAX,
            aim_hold_ms: 0,
            aim_heading: Fixed64::ZERO,
            zoom: Fixed::ONE,
            zoom_target: Fixed::ONE,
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
        self.aim_hold_ms = 0;
        if self.third_person {
            self.heading = wrap_degrees(Fixed64::from_int(90) - Fixed64::from(facing));
        }
    }

    /// Steer the third-person heading; ignored in the top-down view.
    pub fn turn(&mut self, degrees: Fixed) {
        if self.third_person {
            self.heading += Fixed64::from(degrees);
            self.idle_ms = 0;
            self.aim_hold_ms = 0;
        }
    }

    /// Ease the heading toward `threat` once the player has left the camera
    /// alone for [`AUTO_AIM_DELAY_MS`]. The drift never pauses: a rival sector
    /// must lead for [`AUTO_AIM_HOLD_MS`] before the direction it is heading
    /// for changes, and the approach is exponential under a speed cap, so the
    /// turn is slow in and slow out.
    pub fn drift(&mut self, dt_ms: u32, threat: Option<Threat>) {
        self.idle_ms = self.idle_ms.saturating_add(dt_ms);
        if !self.third_person || self.idle_ms < AUTO_AIM_DELAY_MS {
            return;
        }
        let Some(threat) = threat else {
            self.aim_hold_ms = 0;
            return;
        };
        if threat.sector != self.aim_sector {
            self.aim_hold_ms = self.aim_hold_ms.saturating_add(dt_ms);
            if self.aim_hold_ms >= AUTO_AIM_HOLD_MS {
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
        let cap = Fixed64::from_int(AUTO_AIM_RATE) * dt;
        self.heading += (delta * (dt / AUTO_AIM_TAU)).clamp(-cap, cap);
    }

    /// The heading the springs are sent to, in degrees.
    pub fn heading(&self) -> Fixed {
        self.heading.to_fixed()
    }

    /// Whether the camera is free to drift toward the fight.
    pub fn auto_aiming(&self) -> bool {
        self.third_person && self.idle_ms >= AUTO_AIM_DELAY_MS
    }

    /// Advance both springs by `dt_ms`.
    pub fn step(&mut self, dt_ms: u32) {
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
        let scale = lerp(ZOOM, THIRD_ZOOM, self.blend()) * self.zoom * viewport_fov_scale(view);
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
        yaw: Fixed::ZERO,
        pitch: Fixed::from_int(PITCH_DEG),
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
    let (ahead, up) = if rig.touch {
        (TOUCH_LOOK_AHEAD, TOUCH_LOOK_UP)
    } else {
        (THIRD_LOOK_AHEAD, THIRD_LOOK_UP)
    };
    let ahead = Fixed::from_int(ahead) * blend;
    Camera {
        center: [
            center[0] + Fixed::sin_deg(yaw) * ahead,
            center[1] + Fixed::from_int(up) * blend,
            center[2] + Fixed::cos_deg(yaw) * ahead,
        ],
        yaw,
        pitch: lerp(
            Fixed::from_int(PITCH_DEG),
            Fixed::from_int(THIRD_PITCH_DEG),
            blend,
        ),
        scale: lerp(ZOOM, THIRD_ZOOM, blend) * rig.zoom(),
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
    let frame = resolution().fit(viewport_pixels(viewport));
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
    let perspective = match camera.focal_distance {
        Some(distance) if distance.is_positive() => Fixed64::ONE / Fixed64::from(distance),
        _ => Fixed64::ZERO,
    };
    Projection {
        perspective,
        slope: Fixed::ZERO,
        scale: camera.scale,
        center: [Fixed::from(pixels[0]) / 2, Fixed::from(pixels[1]) / 2],
    }
}

/// World point → camera space: right, up and depth, the basis the crate's
/// projection takes. Depth is 0 on the plane through `camera.center`.
pub fn to_camera(camera: Camera, world: [Fixed; 3]) -> [Fixed; 3] {
    let x = world[0] - camera.center[0];
    let y = world[1] - camera.center[1];
    let z = world[2] - camera.center[2];
    let (s, c) = (Fixed::sin_deg(camera.yaw), Fixed::cos_deg(camera.yaw));
    let (sp, cp) = (Fixed::sin_deg(camera.pitch), Fixed::cos_deg(camera.pitch));
    let forward = x * s + z * c;
    [x * c - z * s, y * cp + forward * sp, forward * cp - y * sp]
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
    let [fx, fy, scale, _] = projection(camera, pixels).project_camera(right, up, depth)?;
    Some((
        Point::new(origin.x + fx * sx, origin.y + fy * sy),
        scale * sx,
    ))
}

/// Project a stage point (world x/y mapped to x/z, height y) to widget logical
/// pixels. `None` when the point is behind the camera or the viewport is empty.
pub fn project(camera: Camera, viewport: Rect, world: [Fixed; 3]) -> Option<Point> {
    let [right, up, depth] = to_camera(camera, world);
    project_camera_space(camera, viewport, right, up, depth).map(|(point, _)| point)
}

/// Project a world segment, cutting through the near plane before dividing.
/// Both floor edges and aim lines can end behind the third-person camera.
pub(super) fn project_segment(
    cam: Camera,
    view: Rect,
    a: [Fixed; 3],
    b: [Fixed; 3],
) -> Option<(Point, Point)> {
    let near = near_depth(cam);
    let (mut ca, mut cb) = (to_camera(cam, a), to_camera(cam, b));
    if ca[2] < near || cb[2] < near {
        if ca[2] < near && cb[2] < near {
            return None;
        }
        let t = (near - ca[2]) / (cb[2] - ca[2]);
        let cut = [
            ca[0] + (cb[0] - ca[0]) * t,
            ca[1] + (cb[1] - ca[1]) * t,
            near,
        ];
        if ca[2] < near {
            ca = cut;
        } else {
            cb = cut;
        }
    }
    let (pa, _) = project_camera_space(cam, view, ca[0], ca[1], ca[2])?;
    let (pb, _) = project_camera_space(cam, view, cb[0], cb[1], cb[2])?;
    Some((pa, pb))
}

/// Height of the combat reticle above the floor, shared by picking and display.
pub(crate) const AIM_HEIGHT: Fixed = Fixed::from_int(8);

/// Intersect a pointer ray with the reticle plane. Use the full rendered
/// viewport, not the inset HUD or the centre of the player. As in the floor
/// renderer, keep the division wide near the horizon.
pub(crate) fn pointer_aim(
    cam: Camera,
    view: Rect,
    pointer: [Fixed; 2],
    player: [Fixed; 2],
    bounds: [Fixed; 2],
) -> Option<[Fixed; 2]> {
    if !view.w.is_positive() || !view.h.is_positive() {
        return None;
    }
    let (origin, sx, sy, pixels) = placement(view);
    if pixels.contains(&0) || !sx.is_positive() || !sy.is_positive() || !cam.scale.is_positive() {
        return None;
    }
    let wide = |v: Fixed| f64::from(v.to_f32());
    let p = projection(cam, pixels);
    let u = (wide(pointer[0]) - wide(origin.x)) / wide(sx) - wide(p.center[0]);
    let v = wide(p.center[1]) - (wide(pointer[1]) - wide(origin.y)) / wide(sy);
    let (s, c) = (wide(Fixed::sin_deg(cam.yaw)), wide(Fixed::cos_deg(cam.yaw)));
    let (sp, cp) = (
        wide(Fixed::sin_deg(cam.pitch)),
        wide(Fixed::cos_deg(cam.pitch)),
    );
    let scale = wide(cam.scale);
    let perspective = f64::from(p.perspective.to_f32());
    let height = wide(cam.center[1] - AIM_HEIGHT);
    // Invert to_camera and the perspective divide. At or above the
    // horizon the ray keeps its bearing and ends at the world boundary.
    let divisor = (scale * sp - v * cp * perspective).max(1e-8);
    let forward = (v * (1.0 + height * sp * perspective) + scale * height * cp) / divisor;
    let right = u * (1.0 + (forward * cp + height * sp) * perspective) / scale;
    // Fixed-point sine and cosine are not quite an orthonormal basis.
    let norm = c * c + s * s;
    let target = [
        wide(cam.center[0]) + (right * c + forward * s) / norm,
        wide(cam.center[2]) + (forward * c - right * s) / norm,
    ];
    let ray = [target[0] - wide(player[0]), target[1] - wide(player[1])];
    Some(clip_aim(player, ray, bounds))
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
    camera.yaw.is_zero() && camera.focal_distance.is_none()
}

/// Widget y of the horizon: where the ground plane runs off to depth infinity.
/// `None` without perspective, or when the camera looks level or up.
pub fn horizon_y(camera: Camera, viewport: Rect) -> Option<Fixed> {
    let distance = camera.focal_distance?;
    let (origin, _, sy, pixels) = placement(viewport);
    if pixels.contains(&0) {
        return None;
    }
    let tan = Fixed::sin_deg(camera.pitch) / Fixed::cos_deg(camera.pitch);
    if !tan.is_positive() {
        return None;
    }
    let frame_y = Fixed::from(pixels[1]) / 2 - camera.scale * distance * tan;
    Some(origin.y + frame_y * sy)
}

/// Half-extents of the visible world rectangle around the camera centre, used
/// for clamping the follow camera and culling off-screen actors.
pub fn visible_half(camera: Camera, viewport: Rect) -> [Fixed; 2] {
    let (_, _, _, pixels) = placement(viewport);
    let sp = Fixed::sin_deg(camera.pitch).max(Fixed::from_ratio(1, 4));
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
}
