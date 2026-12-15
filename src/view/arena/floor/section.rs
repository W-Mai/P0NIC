//! Cut a tall support down to its footing only when it crosses the line
//! between the follow camera and the hero. The uncut volume still hides
//! enemies, props and their labels. No extra viewport or depth allocation.
use super::{Fixed, SceneCanvas, WallCam};
use crate::sim::{TOWER_COLS, TOWER_ROWS, TOWER_TILE, TowerState};
use crate::view::arena::visibility::WALL_HEIGHT;

type Cell = (usize, usize, i32);

#[derive(Default)]
pub(super) struct Section {
    cells: [(Cell, f64); 12],
    count: usize,
}

fn camera_eye(cam: &WallCam<'_>) -> [f64; 3] {
    let focal = 1. / cam.persp;
    [
        cam.cx - focal * cam.cp * cam.syaw,
        cam.cy + focal * cam.sp,
        cam.cz - focal * cam.cp * cam.cyaw,
    ]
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
    pub fn new(cam: &WallCam<'_>, tower: &TowerState, hero: [Fixed; 3]) -> Self {
        let mut section = Self::default();
        if cam.persp <= 0. {
            return section;
        }
        let eye = camera_eye(cam);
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

    /// Use the existing voxel depth for foreground furniture. A few central
    /// samples have to be well in front of the body, so orbiting parts or a
    /// single thin upright crossing the character don't flash the marker.
    pub(super) fn covers_hero(
        &self,
        cam: &WallCam<'_>,
        sight: crate::view::arena::visibility::Sight<'_>,
        hero: [Fixed; 3],
    ) -> bool {
        if sight.blocked_at_height(hero, |c, r, h| self.height(c, r, h) as f32) {
            return true;
        }
        let at = cam.to_cam_vert(hero.map(|v| f64::from(v.to_f32())), 0., 0.);
        if at.depth < cam.near_depth {
            return false;
        }
        let pixel = cam.project(at);
        let step = (pixel.inv_w * cam.sc * 6.).max(1.).round() as i32;
        let mut closer = 0;
        for dy in -1..=1 {
            for dx in -1..=1 {
                let x = pixel.x.floor() as i32 + dx * step;
                let y = pixel.y.floor() as i32 + dy * step;
                if (0..cam.fw as i32).contains(&x)
                    && (0..cam.fh as i32).contains(&y)
                    && cam
                        .actor_depth
                        .get(y as usize * cam.fw + x as usize)
                        .is_some_and(|z| f64::from(z.to_f32()) + 26. < at.depth)
                {
                    closer += 1;
                }
            }
        }
        closer >= 6
    }

    /// Reconstruct the eye ray at each occupied sample. Depth is measured
    /// from the focal plane, so the end of the ray is depth + eye distance.
    /// Clip before the wall pass to leave the actual floor and back walls
    /// visible through the opening without ever revealing a covered enemy.
    pub fn clip(&self, cam: &WallCam<'_>, tile: &mut SceneCanvas<'_, '_>) -> bool {
        if self.count == 0 || cam.persp <= 0. {
            return false;
        }
        let focal = 1. / cam.persp;
        let eye = camera_eye(cam);
        let unit = cam.persp / cam.sc;
        let pixels = tile.color.bytes.as_chunks_mut::<4>().0;
        for (py, row) in tile.depth.chunks_exact_mut(cam.fw).enumerate() {
            let rise = (cam.half_h - py as f64 - 0.5) * unit;
            let fwd = cam.cp + rise * cam.sp;
            let up = -cam.sp + rise * cam.cp;
            for (px, depth) in row.iter_mut().enumerate() {
                if *depth == Fixed::MAX {
                    continue;
                }
                let side = (px as f64 + 0.5 - cam.half_w) * unit;
                let dir = [
                    fwd * cam.syaw + side * cam.cyaw,
                    up,
                    fwd * cam.cyaw - side * cam.syaw,
                ];
                let distance = focal + f64::from(depth.to_f32());
                if self.cells[..self.count]
                    .iter()
                    .any(|&(cell, _)| intersects(cell, eye, dir, distance))
                {
                    *depth = Fixed::MAX;
                    pixels[py * cam.fw + px] = [0; 4];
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
