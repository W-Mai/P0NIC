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
use crate::sim::{ARENA_H, ARENA_W};

/// Camera tilt: a top-down arena with enough pitch to read actor height.
const PITCH_DEG: i32 = 55;
/// Frame pixels per world unit (orthographic zoom).
const ZOOM: Fixed = Fixed::ONE;

/// Integer pixel-art resolution: a 640×360 frame blitted at 2× into 1280×720.
pub fn resolution() -> Resolution {
    Resolution::Integer {
        limit: [NonZeroU16::new(640).unwrap(), NonZeroU16::new(360).unwrap()],
        minimum: [320, 180],
        scale: NonZeroU16::new(2).unwrap(),
    }
}

/// The shared scene camera centred on a stage point (world x/y → stage x/z).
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

fn viewport_pixels(viewport: Rect) -> [u16; 2] {
    [
        viewport.w.to_int().clamp(0, u16::MAX as i32) as u16,
        viewport.h.to_int().clamp(0, u16::MAX as i32) as u16,
    ]
}

/// Frame placement (origin + per-axis frame→widget scale) for a viewport.
fn placement(viewport: Rect) -> (Point, Fixed, Fixed, [u16; 2]) {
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

/// Project a stage point (world x/y mapped to x/z, height y) to widget logical
/// pixels. `None` when the point is behind the camera or the viewport is empty.
pub fn project(camera: Camera, viewport: Rect, world: [Fixed; 3]) -> Option<Point> {
    let (origin, sx, sy, pixels) = placement(viewport);
    if pixels.contains(&0) {
        return None;
    }
    let projection = Projection {
        perspective: Fixed64::ZERO,
        slope: Fixed::ZERO,
        scale: camera.scale,
        center: [Fixed::from(pixels[0]) / 2, Fixed::from(pixels[1]) / 2],
    };
    let x = world[0] - camera.center[0];
    let y = world[1] - camera.center[1];
    let z = world[2] - camera.center[2];
    let (s, c) = (Fixed::sin_deg(camera.yaw), Fixed::cos_deg(camera.yaw));
    let (sp, cp) = (Fixed::sin_deg(camera.pitch), Fixed::cos_deg(camera.pitch));
    let forward = x * s + z * c;
    let right = x * c - z * s;
    let depth = forward * cp - y * sp;
    let up = y * cp + forward * sp;
    let [fx, fy, _, _] = projection.project_camera(right, up, depth)?;
    Some(Point::new(origin.x + fx * sx, origin.y + fy * sy))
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

/// Clamp a follow-camera centre so the view stays inside the arena.
pub fn clamp_center(center: [Fixed; 3], half: [Fixed; 2]) -> [Fixed; 3] {
    let (aw, ah) = (fixed(ARENA_W), fixed(ARENA_H));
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
