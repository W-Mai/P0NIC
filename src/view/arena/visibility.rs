//! Shared visibility for tower actors, their effects and combat labels.
//! Only solid partitions block sight. Glass, fields and door indicators are
//! translucent in the wall pass. A high camera can look over a partition.
use mirui::types::Fixed;
use mirui_sprite_stack::Camera;

use crate::sim::{TOWER_COLS, TOWER_ROWS, TOWER_TILE, TileKind, TowerState};

pub(super) const WALL_HEIGHT: i32 = TileKind::WallSolid.opaque_height();

#[derive(Clone, Copy)]
pub(super) struct Sight<'a> {
    tower: &'a TowerState,
    eye: [f32; 3],
}

impl<'a> Sight<'a> {
    pub(super) fn new(cam: Camera, tower: &'a TowerState) -> Option<Self> {
        if !tower.active {
            return None;
        }
        let distance = cam.focal_distance?.to_f32();
        let reach = distance * Fixed::cos_deg(cam.pitch_deg).to_f32();
        let [x, y, z] = cam.center.map(Fixed::to_f32);
        Some(Self {
            tower,
            eye: [
                x - reach * Fixed::sin_deg(cam.yaw_deg).to_f32(),
                y + distance * Fixed::sin_deg(cam.pitch_deg).to_f32(),
                z - reach * Fixed::cos_deg(cam.yaw_deg).to_f32(),
            ],
        })
    }

    pub(super) fn blocked(self, point: [Fixed; 3]) -> bool {
        self.blocked_at_height(point, |_, _, height| height as f32)
    }

    /// Only the player's locator uses the visible height of a cut support.
    /// Enemy cues and pickups must always test against the uncut roof.
    pub(super) fn blocked_at_height(
        self,
        point: [Fixed; 3],
        roof_height: impl Fn(usize, usize, i32) -> f32,
    ) -> bool {
        let [x, y, z] = point.map(Fixed::to_f32);
        let [ex, ey, ez] = self.eye;
        let height = TileKind::Pillar.opaque_height() as f32;
        if y >= height && ey >= height {
            return false;
        }
        // Walk from the target toward the eye, stopping at roof height.
        // Boundary crossings (not fixed-distance steps) also catch oblique
        // rays that pass through only a small corner of a wall tile.
        let end = if ey > height {
            (height - y) / (ey - y)
        } else {
            1.0
        };
        let axis = |origin: f32, delta: f32| {
            let size = TOWER_TILE as f32;
            let cell = (origin / size).floor() as i32;
            if delta == 0. {
                return (cell, 0, f32::INFINITY, f32::INFINITY);
            }
            let step = if delta > 0. { 1 } else { -1 };
            let edge = (cell + i32::from(step > 0)) as f32 * size;
            (cell, step, (edge - origin) / delta, size / delta.abs())
        };
        let (mut col, sx, mut tx, dx) = axis(x, ex - x);
        let (mut row, sz, mut tz, dz) = axis(z, ez - z);
        let mut entry = 0.0_f32;
        for _ in 0..=TOWER_COLS + TOWER_ROWS {
            if col < 0 || row < 0 || col >= TOWER_COLS as i32 || row >= TOWER_ROWS as i32 {
                break;
            }
            let next = tx.min(tz);
            let kind = self.tower.tile(col as usize, row as usize);
            let roof = kind.opaque_height();
            if roof > 0
                && self.tower.exposure(col as usize, row as usize) != crate::sim::Exposure::Hidden
                && next > entry
                && y + (ey - y) * if ey >= y { entry } else { next.min(1.) }
                    < roof_height(col as usize, row as usize, roof)
            {
                return true;
            }
            if next >= end {
                break;
            }
            entry = next;
            if tx == next {
                col += sx;
                tx += dx;
            }
            if tz == next {
                row += sz;
                tz += dz;
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opaque_walls_block_low_rays_in_both_directions_but_not_roofs_or_glass() {
        let mut tower = TowerState {
            active: true,
            ..Default::default()
        };
        let low = [120, 8, 280].map(Fixed::from_int);
        let high = [120, 40, 280].map(Fixed::from_int);
        for kind in [
            TileKind::WallSolid,
            TileKind::WallCracked,
            TileKind::WallGlass,
            TileKind::DoorOpen,
        ] {
            tower.set_tile(1, 2, kind);
            let sight = Sight {
                tower: &tower,
                eye: [120., 110., 40.],
            };
            let opaque = matches!(kind, TileKind::WallSolid | TileKind::WallCracked);
            assert_eq!(sight.blocked(low), opaque);
            assert!(!sight.blocked(high));
            assert!(!sight.blocked([120, 2, 120].map(Fixed::from_int)));
            let reverse = Sight {
                tower: &tower,
                eye: [120., 110., 360.],
            };
            assert_eq!(reverse.blocked([120, 8, 120].map(Fixed::from_int)), opaque);
        }
    }

    #[test]
    fn a_high_ray_clears_the_partition_but_still_hits_the_structural_pier() {
        let mut tower = TowerState {
            active: true,
            ..Default::default()
        };
        let point = [120, 72, 280].map(Fixed::from_int);
        for (k, blocks) in [
            (TileKind::WallSolid, false),
            (TileKind::Bulkhead, false),
            (TileKind::Pillar, true),
            (TileKind::ArmoredGlass, false),
            (TileKind::Gap, false),
            (TileKind::Plinth, false),
        ] {
            tower.set_tile(1, 2, k);
            let sight = Sight {
                tower: &tower,
                eye: [120., 184., 40.],
            };
            assert_eq!(sight.blocked(point), blocks, "{k:?}");
            assert_eq!(
                sight.blocked([120, 4, 280].map(Fixed::from_int)),
                k.opaque_height() > 0,
                "{k:?}"
            );
        }
    }

    #[test]
    fn camera_yaw_and_mode_change_which_partition_blocks_the_view() {
        let mut tower = TowerState {
            active: true,
            ..Default::default()
        };
        tower.set_tile(2, 3, TileKind::WallSolid);
        let target = [260, 8, 280].map(Fixed::from_int);
        let mut camera = super::super::camera::camera(target);
        assert!(Sight::new(camera, &tower).is_none());
        camera.focal_distance = Some(Fixed::from_int(260));
        camera.pitch_deg = Fixed::from_int(22);
        assert!(!Sight::new(camera, &tower).unwrap().blocked(target));
        camera.yaw_deg = Fixed::from_int(90);
        assert!(Sight::new(camera, &tower).unwrap().blocked(target));
        tower.active = false;
        assert!(Sight::new(camera, &tower).is_none());
    }
}
