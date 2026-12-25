//! Shared zero-allocation world-plane voxel pixel shader infrastructure.
//!
//! Rasterizes arbitrary ground-plane pixel art directly onto `ArenaPainter`'s
//! active integer voxel `Grid` using exact scanline floor unprojection locked to
//! `0.6` texels/world (matching `floor_tiles.mirx` 48×48 concrete slabs), with
//! near-plane clipping in 3D perspective and Tower wall/void masking.

use super::*;
use crate::sim::{Exposure, Sim, TOWER_COLS, TOWER_ROWS, TOWER_TILE, TileKind};
use crate::view::arena::camera::{near_depth, placement};
use crate::view::arena::paint::{GridMetrics, blend_pixel};

/// Matches `floor_tiles.mirx` (`48 px / 80 world units = 0.6 texels per world unit`)
/// so every ground stripe, outline, chevron, and rift fracture shares the exact
/// physical pixel density of the underlying concrete slabs.
pub(super) const TEX_PER_WORLD: f64 = 0.6;

/// World-locked 4×4 Bayer ordered-dither threshold matrix (`0..15`).
pub(super) const BAYER4: [[i32; 4]; 4] =
    [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];

#[inline]
pub(super) fn bayer_at(tx: i32, ty: i32) -> i32 {
    BAYER4[(ty & 3) as usize][(tx & 3) as usize]
}

#[inline]
pub(super) fn hash2(x: i32, y: i32) -> u32 {
    let mut h = (x as u32)
        .wrapping_mul(374_761_393)
        .wrapping_add((y as u32).wrapping_mul(668_265_263));
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^ (h >> 16)
}

#[inline]
pub(super) fn composite(dst: &mut [u8; 4], src: [u8; 4]) {
    match src[3] {
        0 => {}
        255 => *dst = src,
        a => blend_pixel(dst, src, a),
    }
}

/// Fast scanline inverse-projector from integer voxel `Grid` coordinates `(gx, gy)`
/// onto a horizontal world plane `y = y_plane`, mirroring `floor.rs` identically.
#[derive(Clone, Copy)]
pub(super) struct FloorUnprojector {
    cx: f64,
    cy_rel: f64,
    cz: f64,
    syaw: f64,
    cyaw: f64,
    sp: f64,
    cp: f64,
    sc: f64,
    persp: f64,
    half_w: f64,
    half_h: f64,
    fx_off: f64,
    fy_off: f64,
}

impl FloorUnprojector {
    pub(super) fn new(cam: Camera, view: Rect, metrics: GridMetrics, y_plane: f64) -> Option<Self> {
        let (frame_origin, sx, sy, pixels) = placement(view);
        if pixels.contains(&0) || !sx.is_positive() || !sy.is_positive() || !cam.scale.is_positive()
        {
            return None;
        }
        let sc = f64::from(cam.scale.to_f32());
        let persp = match cam.focal_distance {
            Some(d) if d.is_positive() => 1.0 / f64::from(d.to_f32()),
            _ => 0.0,
        };
        let step_f = f64::from(metrics.step);
        let sx_f = f64::from(sx.to_f32());
        let sy_f = f64::from(sy.to_f32());
        let fx_off = f64::from((metrics.origin.x - frame_origin.x).to_f32()) / sx_f + 0.5;
        let fy_off = f64::from((metrics.origin.y - frame_origin.y).to_f32()) / sy_f + 0.5;
        if (step_f - sx_f).abs() > 0.01 || (step_f - sy_f).abs() > 0.01 {
            return None;
        }
        Some(Self {
            cx: f64::from(cam.center[0].to_f32()),
            cy_rel: f64::from(cam.center[1].to_f32()) - y_plane,
            cz: f64::from(cam.center[2].to_f32()),
            syaw: f64::from(Fixed::sin_deg(cam.yaw_deg).to_f32()),
            cyaw: f64::from(Fixed::cos_deg(cam.yaw_deg).to_f32()),
            sp: f64::from(Fixed::sin_deg(cam.pitch_deg).to_f32()),
            cp: f64::from(Fixed::cos_deg(cam.pitch_deg).to_f32()),
            sc,
            persp,
            half_w: f64::from(pixels[0]) * 0.5,
            half_h: f64::from(pixels[1]) * 0.5,
            fx_off,
            fy_off,
        })
    }

    /// Starting world `(wx, wz)` at `(x0, gy)` and per-column linear delta `(dwx, dwz)`
    /// along horizontal scanline `gy`. Returns `None` above the horizon or behind near plane.
    #[inline]
    pub(super) fn row(&self, gy: i32, x0: i32) -> Option<(f64, f64, f64, f64)> {
        let fy = f64::from(gy) + self.fy_off;
        let dy_px = self.half_h - fy;
        let a_den = self.sc * self.sp - dy_px * self.cp * self.persp;
        if a_den <= 1e-4 {
            return None;
        }
        let b_num =
            dy_px * (1.0 + self.cy_rel * self.sp * self.persp) + self.sc * self.cy_rel * self.cp;
        let forward = b_num / a_den;
        let depth = forward * self.cp + self.cy_rel * self.sp;
        let denom = 1.0 + depth * self.persp;
        if denom < 0.12 || depth > 2600.0 {
            return None;
        }
        let step_r = denom / self.sc;
        let fx0 = f64::from(x0) + self.fx_off;
        let right_0 = (fx0 - self.half_w) * step_r;
        let wx0 = self.cx + forward * self.syaw + right_0 * self.cyaw;
        let wz0 = self.cz + forward * self.cyaw - right_0 * self.syaw;
        let dwx = step_r * self.cyaw;
        let dwz = -step_r * self.syaw;
        Some((wx0, wz0, dwx, dwz))
    }
}

/// Near-plane-clipped screen bounding rectangle for a 4-corner world ground quad.
pub(super) fn clipped_quad_bounds(
    cam: Camera,
    view: Rect,
    corners: [[Fixed; 3]; 4],
) -> Option<Rect> {
    let near = near_depth(cam);
    let mut cam_pts = [[Fixed::ZERO; 3]; 8];
    let mut n = 0usize;
    let src = [
        to_camera(cam, corners[0]),
        to_camera(cam, corners[1]),
        to_camera(cam, corners[2]),
        to_camera(cam, corners[3]),
    ];
    for i in 0..4 {
        let a = src[i];
        let b = src[(i + 1) & 3];
        let a_in = a[2] >= near;
        let b_in = b[2] >= near;
        if a_in {
            cam_pts[n] = a;
            n += 1;
        }
        if a_in != b_in {
            let denom = b[2] - a[2];
            if !denom.is_zero() {
                let t = (near - a[2]) / denom;
                cam_pts[n] = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, near];
                n += 1;
            }
        }
    }
    if n < 3 {
        return None;
    }
    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for pt in &cam_pts[..n] {
        if let Some((sp, _)) = project_camera_space(cam, view, pt[0], pt[1], pt[2]) {
            let x = sp.x.to_f32();
            let y = sp.y.to_f32();
            min_x = min_x.min(x);
            min_y = min_y.min(y);
            max_x = max_x.max(x);
            max_y = max_y.max(y);
        }
    }
    if !min_x.is_finite() || max_x <= min_x || max_y <= min_y {
        return None;
    }
    let vx0 = view.x.to_f32();
    let vy0 = view.y.to_f32();
    let vx1 = (view.x + view.w).to_f32();
    let vy1 = (view.y + view.h).to_f32();
    let x0 = (min_x - 4.0).max(vx0);
    let y0 = (min_y - 4.0).max(vy0);
    let x1 = (max_x + 4.0).min(vx1);
    let y1 = (max_y + 4.0).min(vy1);
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    Some(Rect::new(
        Fixed::from_f32(x0),
        Fixed::from_f32(y0),
        Fixed::from_f32(x1 - x0),
        Fixed::from_f32(y1 - y0),
    ))
}

/// Returns `true` when world `(wx, wz)` sits on a visible walkable/floor tile
/// (so painted ground FX clip cleanly against solid Tower walls & void).
#[inline]
pub(super) fn floor_tile_open(sim: &Sim, wx: f64, wz: f64) -> bool {
    if !sim.tower.active {
        return true;
    }
    let ix = (wx / f64::from(TOWER_TILE)).floor() as i32;
    let iz = (wz / f64::from(TOWER_TILE)).floor() as i32;
    if ix < 0 || iz < 0 || ix >= TOWER_COLS as i32 || iz >= TOWER_ROWS as i32 {
        return false;
    }
    let (ux, uz) = (ix as usize, iz as usize);
    if sim.tower.exposure(ux, uz) == Exposure::Hidden {
        return false;
    }
    matches!(
        sim.tower.tile(ux, uz),
        TileKind::Floor
            | TileKind::DoorOpen
            | TileKind::DoorLaser
            | TileKind::DoorVault
            | TileKind::Gap
            | TileKind::Plinth
    )
}

/// Shade a world-space floor quad directly into the active voxel `Grid` buffer
/// using exact scanline floor unprojection.
pub(super) fn shade_floor_quad(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &Sim,
    corners: [[Fixed; 3]; 4],
    y_plane: f64,
    mut pixel_fn: impl FnMut(f64, f64) -> [u8; 4],
) {
    let Some(bounds) = clipped_quad_bounds(cam, view, corners) else {
        return;
    };
    let tower_active = sim.tower.active;
    let alpha_scale = p.alpha_scale();
    p.shade_grid(bounds, |metrics, x0, y0, x1, y1, rgba| {
        let Some(unproj) = FloorUnprojector::new(cam, view, metrics, y_plane) else {
            return;
        };
        let stride = metrics.width as usize;
        for gy in y0..y1 {
            let Some((mut wx, mut wz, dwx, dwz)) = unproj.row(gy, x0) else {
                continue;
            };
            let row_start = (gy as usize * stride + x0 as usize) * 4;
            let row_end = (gy as usize * stride + x1 as usize) * 4;
            let pixels = rgba[row_start..row_end].as_chunks_mut::<4>().0;
            for dst in pixels {
                if !tower_active || floor_tile_open(sim, wx, wz) {
                    let mut src = pixel_fn(wx, wz);
                    if alpha_scale < 255 && src[3] != 0 {
                        src[3] = ((u16::from(src[3]) * u16::from(alpha_scale) + 127) / 255) as u8;
                    }
                    if src[3] != 0 {
                        composite(dst, src);
                    }
                }
                wx += dwx;
                wz += dwz;
            }
        }
    });
}

/// Convenience wrapper for shading a world-space square bounding `(cx, cz) ± half_w`
/// on floor plane `y_plane` (ideal for circular hazards, capture pads, mandalas, and auras).
#[allow(clippy::too_many_arguments)]
pub(super) fn shade_floor_disc(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &Sim,
    cx: f64,
    cz: f64,
    half_w: f64,
    y_plane: f64,
    pixel_fn: impl FnMut(f64, f64) -> [u8; 4],
) {
    let y = Fixed::from_f32(y_plane as f32);
    let x0 = Fixed::from_f32((cx - half_w) as f32);
    let x1 = Fixed::from_f32((cx + half_w) as f32);
    let z0 = Fixed::from_f32((cz - half_w) as f32);
    let z1 = Fixed::from_f32((cz + half_w) as f32);
    shade_floor_quad(
        p,
        cam,
        view,
        sim,
        [[x0, y, z0], [x1, y, z0], [x1, y, z1], [x0, y, z1]],
        y_plane,
        pixel_fn,
    );
}

/// Blit an integer-aligned, perspective-squashed floor FX sprite centered on `world`.
#[allow(clippy::too_many_arguments)]
pub(super) fn blit_floor_sprite<R>(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    world: [Fixed; 3],
    world_r: Fixed,
    pad_squash: Fixed,
    opa: u8,
    draw_tex: impl FnOnce(&mut ArenaPainter<'_, '_>, Rect, u8) -> R,
) {
    if let Some(c) = project(cam, view, world)
        && on_screen(view, c)
    {
        let r = radius_px(cam, view, world, world_r);
        let w = (((r * 2).to_int() + 1) & !1).clamp(16, 168);
        let h = (((Fixed::from_int(w) * pad_squash).to_int() + 1) & !1).clamp(12, 168);
        let cx = c.x.to_int() & !1;
        let cy = c.y.to_int() & !1;
        let _ = draw_tex(
            p,
            Rect::new(
                Fixed::from_int(cx - w / 2),
                Fixed::from_int(cy - h / 2),
                Fixed::from_int(w),
                Fixed::from_int(h),
            ),
            opa,
        );
    }
}
