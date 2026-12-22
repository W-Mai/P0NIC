//! Cut a tall support down to its footing only when it crosses the line
//! between the follow camera and the hero. The uncut volume still hides
//! enemies, props and their labels. No extra viewport or depth allocation.
use mirui::types::Fixed;
use mirui_sprite_stack::{Camera, ViewProjection, raster::SceneCanvas};

use crate::sim::{TOWER_COLS, TOWER_ROWS, TOWER_TILE, TowerState};
use crate::view::arena::visibility::WALL_HEIGHT;

type Cell = (usize, usize, i32);

#[derive(Default)]
pub(super) struct Section {
    cells: [(Cell, f64); 12],
    count: usize,
}

const CLEARANCE: f64 = 26.;

// Distance to the hero's sight line measured along the three separating
// axes of a segment and a rectangle. End the segment at roof height. Start
// retracting just before the silhouette overlaps, so that even a fast turn
// has no single-frame switch between the full column and its footing.
fn shown_height((c, r, height): Cell, [x, y, z]: [f64; 3], eye: [f64; 3]) -> f64 {
    let roof = f64::from(height);
    let (dx, dz) = (eye[0] - x, eye[2] - z);
    let length = dx.hypot(dz);
    if length < 1e-5 || y >= roof {
        return roof;
    }
    let half = f64::from(TOWER_TILE) / 2.;
    let cx = (2 * c + 1) as f64 * half - x;
    let cz = (2 * r + 1) as f64 * half - z;
    let along = (cx * dx + cz * dz) / length;
    // Leave a support intact when it is beside or behind the hero.
    if along <= 0. {
        return roof;
    }
    let t = if eye[1] > roof {
        (roof - y) / (eye[1] - y)
    } else {
        1.
    };
    let axis = |off: f64, step: f64| off.max(-off + step) - half - step.max(0.);
    let cross = ((dx * cz - dz * cx).abs() - half * (dx.abs() + dz.abs())) / length;
    let gap = axis(cx, dx * t).max(axis(cz, dz * t)).max(cross);
    let f = (gap / along.min(CLEARANCE)).clamp(0., 1.);
    9. + (roof - 9.) * f * f * (3. - 2. * f)
}

impl Section {
    pub fn new(vp: &ViewProjection, tower: &TowerState, hero: [Fixed; 3]) -> Self {
        let mut section = Self::default();
        let Some(eye) = vp.eye_position() else {
            return section;
        };
        let eye = eye.map(|v| f64::from(v.to_f32()));
        let target = hero.map(|p| f64::from(p.to_f32()));
        let span = |axis: usize, limit: usize| {
            let tile = f64::from(TOWER_TILE);
            let low = ((target[axis].min(eye[axis]) - CLEARANCE) / tile) as usize;
            let high = ((target[axis].max(eye[axis]) + CLEARANCE) / tile) as usize;
            low..=high.min(limit - 1)
        };
        for r in span(2, TOWER_ROWS) {
            for c in span(0, TOWER_COLS) {
                let height = tower.tile(c, r).opaque_height();
                if height <= WALL_HEIGHT || tower.exposure(c, r) == crate::sim::Exposure::Hidden {
                    continue;
                }
                let cell = (c, r, height);
                let h = shown_height(cell, target, eye);
                if h < f64::from(height) && section.count < section.cells.len() {
                    section.cells[section.count] = (cell, h);
                    section.count += 1;
                }
            }
        }
        section
    }

    pub fn height(&self, c: usize, r: usize, full: i32) -> f64 {
        self.cells[..self.count]
            .iter()
            .find_map(|&((x, y, _), h)| ((x, y) == (c, r)).then_some(h))
            .unwrap_or(f64::from(full))
    }

    /// Screen-space 3×3 probe neighborhood around the hero's projected midpoint,
    /// used to detect foreground furniture occluding the hero across stripe bands.
    pub(super) fn hero_probe(
        vp: &ViewProjection,
        hero: [Fixed; 3],
    ) -> Option<(i32, i32, i32, Fixed)> {
        let proj = vp.project_world(hero)?;
        let step = (proj.scale * Fixed::from_int(6))
            .max(Fixed::ONE)
            .round()
            .to_int();
        Some((
            proj.point.x.floor().to_int(),
            proj.point.y.floor().to_int(),
            step,
            proj.depth,
        ))
    }

    /// Count how many of the 9 foreground occlusion probes inside `tile` are
    /// well in front of the hero's depth.
    pub(super) fn count_closer_in_tile(
        (hx, hy, step, hero_depth): (i32, i32, i32, Fixed),
        tile: &SceneCanvas<'_, '_>,
    ) -> u8 {
        let mut closer = 0u8;
        let threshold = hero_depth - Fixed::from_int(26);
        for dy in -1..=1 {
            for dx in -1..=1 {
                let x = hx + dx * step;
                let y = hy + dy * step;
                if tile.color.contains(x, y) {
                    let z = tile.depth[tile.color.index(x, y)];
                    if z < threshold {
                        closer += 1;
                    }
                }
            }
        }
        closer
    }

    /// Use the existing voxel depth for foreground furniture. A few central
    /// samples have to be well in front of the body, so orbiting parts or a
    /// single thin upright crossing the character don't flash the marker.
    pub(super) fn covers_hero(
        &self,
        sight: crate::view::arena::visibility::Sight<'_>,
        hero: [Fixed; 3],
        closer_samples: u8,
    ) -> bool {
        sight.blocked_at_height(hero, |c, r, h| self.height(c, r, h) as f32) || closer_samples >= 6
    }

    /// Reconstruct the eye ray at each occupied sample inside `tile.color.clip`.
    /// Clip before the wall pass to leave the actual floor and back walls
    /// visible through the opening without ever revealing a covered enemy.
    pub fn clip(&self, cam: Camera, vp: &ViewProjection, tile: &mut SceneCanvas<'_, '_>) -> bool {
        if self.count == 0 {
            return false;
        }
        let Some(eye) = vp.eye_position() else {
            return false;
        };
        let proj = vp.projection();
        let persp = proj.perspective.to_bits() as f64 / 65536.0;
        let sc = f64::from(proj.scale.to_f32());
        if persp <= 0.0 || sc <= 1e-4 {
            return false;
        }
        let focal = 1.0 / persp;
        let eye = eye.map(|v| f64::from(v.to_f32()));
        let unit = persp / sc;
        let half_w = f64::from(proj.center[0].to_f32());
        let half_h = f64::from(proj.center[1].to_f32());
        let syaw = f64::from(Fixed::sin_deg(cam.yaw_deg).to_f32());
        let cyaw = f64::from(Fixed::cos_deg(cam.yaw_deg).to_f32());
        let sp = f64::from(Fixed::sin_deg(cam.pitch_deg).to_f32());
        let cp = f64::from(Fixed::cos_deg(cam.pitch_deg).to_f32());
        let [left, top, right, bottom] = tile.color.clip;
        for py in top..bottom {
            let rise = (half_h - py as f64 - 0.5) * unit;
            let fwd = cp + rise * sp;
            let up = -sp + rise * cp;
            for px in left..right {
                let at = tile.color.index(px, py);
                let depth = tile.depth[at];
                if depth == Fixed::MAX {
                    continue;
                }
                let side = (px as f64 + 0.5 - half_w) * unit;
                let dir = [
                    fwd * syaw + side * cyaw,
                    up,
                    fwd * cyaw - side * syaw,
                ];
                let distance = focal + f64::from(depth.to_f32());
                if self.cells[..self.count]
                    .iter()
                    .any(|&(cell, _)| intersects(cell, eye, dir, distance))
                {
                    tile.depth[at] = Fixed::MAX;
                    tile.put(at, 0);
                }
            }
        }
        true
    }
}

fn intersects(
    (col, row, h): (usize, usize, i32),
    eye: [f64; 3],
    dir: [f64; 3],
    distance: f64,
) -> bool {
    let tile = f64::from(TOWER_TILE);
    let start = [col as f64 * tile, 0., row as f64 * tile];
    let size = [tile, f64::from(h), tile];
    let (mut enter, mut exit) = (0.0_f64, distance);
    for i in 0..3 {
        let a = start[i] - eye[i];
        let b = a + size[i];
        if dir[i].abs() < 1e-8 {
            if a > 0. || b < 0. {
                return false;
            }
        } else {
            let (u, v) = (a / dir[i], b / dir[i]);
            enter = enter.max(u.min(v));
            exit = exit.min(u.max(v));
            if exit <= enter {
                return false;
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn turning_past_a_support_eases_the_cut_but_never_cuts_one_behind_the_hero() {
        let pier = (1, 2, 152);
        let at = |x| shown_height(pier, [x, 12., 280.], [x, 102., 20.]);
        assert_eq!(at(120.), 9.);
        assert!(9. < at(168.) && at(168.) < at(175.) && at(175.) < 152.);
        assert_eq!(at(192.), 152.);
        assert_eq!(
            shown_height(pier, [120., 12., 254.], [120., 110., 510.]),
            152.
        );
        assert_eq!(
            shown_height(pier, [120., 12., 400.], [120., 605., 280.]),
            152.
        );
    }

    #[test]
    fn uncut_volume_still_hides_only_covered_samples() {
        let cell = (1, 2, 152);
        let eye = [120., 110., 40.];
        let ray = [0., -0.4, 1.];
        assert!(intersects(cell, eye, ray, 240.));
        assert!(!intersects(cell, eye, ray, 110.));
        assert!(!intersects(cell, eye, [1., -0.4, 1.], 240.));
        assert!(!intersects((1, 2, 44), eye, [0., -0.15, 1.], 240.));
    }
}
