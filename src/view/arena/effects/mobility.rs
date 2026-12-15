//! Hand-crafted pixel-art Boss mobility telegraphs & active kinematics:
//! - Heavy bull-rush charge runway (`AiState::Windup`) & scorched skid wake (`AiState::Dash`)
//! - Cyber-void spatial rift reality tear (`AiState::Blink`), departure dissolve, and
//!   crackling pixel plasma warp conduit
//!
//! Ground-plane graphics are rasterized directly onto the active integer voxel grid
//! (`Grid`) using exact scanline floor unprojection locked to the same `0.6` texel/world
//! density as the 48×48 concrete floor slabs — zero vector wireframes, zero smooth
//! polygons, zero per-frame heap allocation, and full 2D top-down + 3D perspective parity.

use super::*;
use crate::materials::{
    FX_DECAL_BOLT, FX_DECAL_SCORCH, FX_FLAME_BASE, FX_FLAME_FRAMES, FX_IMPACT_FRAMES,
    FX_POOF_FRAMES, FX_VORTEX_BASE, FX_VORTEX_FRAMES, PoofPalette, with_impact_fx, with_pixel_fx,
    with_poof_fx,
};
use crate::sim::{AiState, BossRole, Exposure, Sim, TOWER_COLS, TOWER_ROWS, TOWER_TILE, TileKind};
use crate::view::arena::camera::{near_depth, placement};
use crate::view::arena::paint::{GridMetrics, blend_pixel};

/// Matches `floor_tiles.mirx` (`48 px / 80 world units = 0.6 texels per world unit`)
/// so every stripe, outline, chevron, and rift fracture shares the exact physical
/// pixel density of the underlying concrete slabs.
const TEX_PER_WORLD: f64 = 0.6;

/// World-locked 4×4 Bayer ordered-dither threshold matrix (`0..15`).
const BAYER4: [[i32; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];

#[inline]
fn bayer_at(tx: i32, ty: i32) -> i32 {
    BAYER4[(ty & 3) as usize][(tx & 3) as usize]
}

#[inline]
fn hash2(x: i32, y: i32) -> u32 {
    let mut h = (x as u32)
        .wrapping_mul(374_761_393)
        .wrapping_add((y as u32).wrapping_mul(668_265_263));
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^ (h >> 16)
}

#[inline]
fn composite(dst: &mut [u8; 4], src: [u8; 4]) {
    match src[3] {
        0 => {}
        255 => *dst = src,
        a => blend_pixel(dst, src, a),
    }
}

/// Fast scanline inverse-projector from integer voxel `Grid` coordinates `(gx, gy)`
/// onto a horizontal world plane `y = y_plane`, mirroring `floor.rs` identically.
#[derive(Clone, Copy)]
struct FloorUnprojector {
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
    fn new(cam: Camera, view: Rect, metrics: GridMetrics, y_plane: f64) -> Option<Self> {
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
        // Grid pixel (gx, gy) center in frame-pixel coordinates.
        let fx_off = f64::from((metrics.origin.x - frame_origin.x).to_f32()) / sx_f + 0.5;
        let fy_off = f64::from((metrics.origin.y - frame_origin.y).to_f32()) / sy_f + 0.5;
        // Require unit step matching frame placement scale.
        if (step_f - sx_f).abs() > 0.01 || (step_f - sy_f).abs() > 0.01 {
            return None;
        }
        Some(Self {
            cx: f64::from(cam.center[0].to_f32()),
            cy_rel: f64::from(cam.center[1].to_f32()) - y_plane,
            cz: f64::from(cam.center[2].to_f32()),
            syaw: f64::from(Fixed::sin_deg(cam.yaw).to_f32()),
            cyaw: f64::from(Fixed::cos_deg(cam.yaw).to_f32()),
            sp: f64::from(Fixed::sin_deg(cam.pitch).to_f32()),
            cp: f64::from(Fixed::cos_deg(cam.pitch).to_f32()),
            sc,
            persp,
            half_w: f64::from(pixels[0]) * 0.5,
            half_h: f64::from(pixels[1]) * 0.5,
            fx_off,
            fy_off,
        })
    }

    /// Compute starting world `(wx, wz)` at `(x0, gy)` and per-column linear delta
    /// `(dwx, dwz)` along horizontal scanline `gy`. Returns `None` above the horizon
    /// or behind the near plane.
    #[inline]
    fn row(&self, gy: i32, x0: i32) -> Option<(f64, f64, f64, f64)> {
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
fn clipped_quad_bounds(cam: Camera, view: Rect, corners: [[Fixed; 3]; 4]) -> Option<Rect> {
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
/// (so painted ground telegraphs clip cleanly against solid Tower walls & void).
#[inline]
fn floor_tile_open(sim: &Sim, wx: f64, wz: f64) -> bool {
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
fn shade_floor_quad(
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
                    let src = pixel_fn(wx, wz);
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

/// Blit an integer-aligned, perspective-squashed floor FX sprite centered on `world`.
#[allow(clippy::too_many_arguments)]
fn blit_floor_sprite<R>(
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

/// Ground-plane Boss Charge runway, active Dash scorched skid wake, and Boss Blink
/// spatial rift reality tear + crackling plasma conduit (painted strictly below 3D actors).
pub(super) fn paint_ground(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &Sim,
    clock_ms: u64,
) {
    let pad_squash = Fixed::sin_deg(cam.pitch).max(Fixed::from_ratio(34, 100));
    for e in &sim.enemies {
        if !e.alive
            || e.hp <= Fixed::ZERO
            || e.stagger_timer > Fixed::ZERO
            || e.merge_frozen()
            || (!e.kind.def().boss && e.boss_role == BossRole::Standard)
        {
            continue;
        }
        match e.state {
            AiState::Windup => {
                paint_charge_windup_ground(p, cam, view, sim, e, pad_squash, clock_ms)
            }
            AiState::Dash => paint_charge_dash_ground(p, cam, view, sim, e, pad_squash, clock_ms),
            AiState::Blink => paint_blink_ground(p, cam, view, sim, e, pad_squash, clock_ms),
            _ => {}
        }
    }
}

/// Industrial magma-hazard runway with Bayer-dithered heat wash, diagonal caution
/// rails, beveled dark-outlined marching chevron plaques, and coiling dust/scorch.
fn paint_charge_windup_ground(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &Sim,
    e: &crate::sim::Enemy,
    pad_squash: Fixed,
    clock_ms: u64,
) {
    let reach_fx = sim.boss_charge_reach(e);
    if reach_fx < Fixed::from_int(24) {
        return;
    }
    let prog = (e.state_time / crate::sim::enemies::BOSS_CHARGE_WINDUP)
        .clamp(Fixed::ZERO, Fixed::ONE)
        .to_f32() as f64;
    let ux = f64::from(e.dash_x.to_f32());
    let uy = f64::from(e.dash_y.to_f32());
    let nx = -uy;
    let ny = ux;
    let x0 = f64::from(e.x.to_f32());
    let y0 = f64::from(e.y.to_f32());
    let hw = f64::from((e.radius * Fixed::from_ratio(92, 100)).to_f32());
    let reach = f64::from(reach_fx.to_f32());
    let fill_len = reach * prog;
    let pad_u_back = 10.0;
    let pad_u_front = 8.0;
    let pad_v = 7.0;

    let corner = |u: f64, v: f64| -> [Fixed; 3] {
        [
            Fixed::from_f32((x0 + ux * u + nx * v) as f32),
            Fixed::from_int(2),
            Fixed::from_f32((y0 + uy * u + ny * v) as f32),
        ]
    };
    let quad = [
        corner(-pad_u_back, hw + pad_v),
        corner(-pad_u_back, -(hw + pad_v)),
        corner(reach + pad_u_front, -(hw + pad_v)),
        corner(reach + pad_u_front, hw + pad_v),
    ];

    let hw_t = hw * TEX_PER_WORLD;
    let reach_t = reach * TEX_PER_WORLD;
    let fill_t = fill_len * TEX_PER_WORLD;
    let rail_w_t = 5.2;
    let end_w_t = 5.4;
    let rail_scroll = ((clock_ms / 24) as i32) % 100_000;
    let chev_scroll = (clock_ms as f64 * 0.048) % 34.0;
    let flash_hot = ((clock_ms / 65) & 1) == 0;
    let lock_in = prog > 0.72;
    let ember_tick = (clock_ms / 55) as i32;

    shade_floor_quad(p, cam, view, sim, quad, 2.0, |wx, wz| {
        let dx = wx - x0;
        let dz = wz - y0;
        let u = dx * ux + dz * uy;
        let v = dx * nx + dz * ny;
        let tu_f = u * TEX_PER_WORLD;
        let tv_f = v * TEX_PER_WORLD;
        if tu_f < -5.5 || tu_f > reach_t + 4.5 || tv_f.abs() > hw_t + 4.2 {
            return [0, 0, 0, 0];
        }
        let tu = tu_f.floor() as i32;
        let tv = tv_f.floor() as i32;
        let av = tv_f.abs();
        let bayer = bayer_at(tu, tv);

        // 1. Soft dark scorched curb / contact shadow outside the painted rail perimeter.
        if tu_f < 0.0 || tu_f > reach_t || av > hw_t {
            let du = if tu_f < 0.0 {
                -tu_f
            } else if tu_f > reach_t {
                tu_f - reach_t
            } else {
                0.0
            };
            let dv = (av - hw_t).max(0.0);
            let dist = du.max(dv);
            if dist > 3.8 {
                return [0, 0, 0, 0];
            }
            let level = ((1.0 - dist / 3.8) * 14.0) as i32;
            return if level > bayer {
                [18, 8, 16, 155]
            } else {
                [0, 0, 0, 0]
            };
        }

        // 2. Corner steel hazard anchor plates with flashing LED studs.
        let near_start_u = tu_f < 5.5;
        let near_end_u = tu_f > reach_t - 5.8;
        let near_side = av > hw_t - rail_w_t;
        if (near_start_u || near_end_u) && near_side {
            let cu = if near_start_u {
                tu_f - 2.6
            } else {
                tu_f - (reach_t - 2.8)
            };
            let cv = av - (hw_t - 2.6);
            if cu.abs() < 1.2 && cv.abs() < 1.2 {
                return if flash_hot || lock_in {
                    [255, 246, 182, 255]
                } else {
                    [255, 92, 64, 245]
                };
            }
            if cu.abs() < 2.2 && cv.abs() < 2.2 {
                return [42, 22, 34, 242];
            }
            return [20, 9, 18, 245];
        }

        // 3. Industrial diagonal caution side rails + far stop bumper.
        let in_side_rail = av >= hw_t - rail_w_t;
        let in_end_bumper = tu_f >= reach_t - end_w_t;
        if in_side_rail || in_end_bumper {
            let on_outer_rim = av >= hw_t - 1.1 || tu_f >= reach_t - 1.1;
            let on_inner_groove = (in_side_rail && av <= hw_t - rail_w_t + 1.05)
                || (in_end_bumper && tu_f <= reach_t - end_w_t + 1.05 && !in_side_rail);
            if on_outer_rim {
                return [20, 9, 18, 242];
            }
            if on_inner_groove {
                return [34, 14, 26, 222];
            }
            let charged_rail = tu_f <= fill_t + 2.0 || lock_in;
            let stripe_coord = if in_end_bumper && !in_side_rail {
                tv + (rail_scroll / 2)
            } else {
                let side_sign = if tv >= 0 { tv } else { -tv };
                tu - (rail_scroll / 2) + side_sign
            };
            let phase = stripe_coord.rem_euclid(10);
            if phase < 5 {
                let top_bevel = phase == 0 || phase == 1;
                if charged_rail {
                    if lock_in && flash_hot && top_bevel {
                        return [255, 250, 204, 252];
                    }
                    return if top_bevel {
                        [255, 226, 118, 248]
                    } else {
                        [255, 166, 56, 244]
                    };
                }
                return if top_bevel {
                    [255, 124, 78, 240]
                } else {
                    [236, 58, 66, 234]
                };
            }
            return [38, 18, 28, 232];
        }

        // 4. Chunky world-locked pixel-art beveled directional chevron plaques (`>>>`).
        //    Gate each chevron by its FULL tip-to-tail span so no chevron is ever
        //    sliced mid-wing against the start or end bumper!
        let lane_half_t = (hw_t - rail_w_t - 2.4).max(4.0);
        if av <= lane_half_t {
            let spacing = 34.0;
            let chev_depth = lane_half_t * 0.92 + 7.2;
            let shifted = tu_f - chev_scroll;
            let cell = (shifted / spacing).floor();
            let tip_t = (cell + 1.0) * spacing + chev_scroll;
            let full_fits = tip_t <= reach_t - end_w_t - 2.6 && (tip_t - chev_depth) >= 4.0;
            let local_back = tip_t - tu_f;
            let d_chev = local_back - av * 0.92;
            let wing_margin = lane_half_t - av;
            if full_fits && (-1.0..=7.8).contains(&d_chev) && wing_margin >= 0.0 {
                let charged_chev = tu_f <= fill_t + 3.0 || lock_in;
                let outline = d_chev < 0.35 || d_chev > 6.45 || wing_margin < 1.25;
                if outline {
                    return [24, 10, 20, 238];
                }
                if d_chev < 2.2 {
                    return if charged_chev {
                        [255, 250, 202, 252]
                    } else {
                        [255, 192, 102, 205]
                    };
                }
                if d_chev < 4.8 {
                    return if charged_chev {
                        [255, 152, 48, 246]
                    } else {
                        [224, 66, 62, 185]
                    };
                }
                return if charged_chev {
                    [172, 28, 46, 232]
                } else {
                    [116, 20, 38, 178]
                };
            }
        }

        // 5. Sweeping incandescent magma pressure wave front at `tu_f ≈ fill_t`.
        let wave_d = tu_f - fill_t;
        if fill_t > 3.0 && (-8.5..=2.6).contains(&wave_d) {
            let jag = ((hash2(tv, ember_tick) & 3) as f64) * 0.55 - 0.8;
            let wd = wave_d + jag;
            if wd > 0.8 && wd <= 2.3 {
                return [24, 9, 18, 232];
            }
            if (-2.2..=0.8).contains(&wd) {
                return [255, 250, 208, 252];
            }
            if (-5.2..-2.2).contains(&wd) {
                return [255, 152, 54, 235];
            }
            if wd >= -8.5 && bayer < 11 {
                return [238, 58, 48, 196];
            }
        }

        // 6. Bayer 4×4 ordered-dithered inner runway bed: clear contrast between
        //    blazing charged magma behind `fill_t` vs. translucent crimson preview ahead.
        let edge_bias = (av / (hw_t - rail_w_t).max(1.0)).clamp(0.0, 1.0);
        if tu_f <= fill_t {
            let near_front = (1.0 - ((fill_t - tu_f) / 42.0).clamp(0.0, 1.0)) * 0.52;
            let heat = (0.44 + edge_bias * edge_bias * 0.42 + near_front).clamp(0.0, 1.0);
            let h_val = (heat * 16.0) as i32;
            let spark_h = hash2(tu + ember_tick / 2, tv ^ (ember_tick * 3));
            if (spark_h & 47) == 0 && (tu + tv + ember_tick).rem_euclid(3) == 0 {
                return [255, 224, 126, 235];
            }
            if h_val > bayer + 3 {
                return [246, 76, 48, 168];
            }
            if h_val > bayer {
                return [198, 32, 46, 146];
            }
            return [112, 18, 32, 98];
        }

        // Uncharged ahead zone: restrained dithered dark-crimson warning wash + centerline dashes.
        if tv.abs() <= 1 && (tu - (rail_scroll / 3)).rem_euclid(14) < 6 {
            return if tv == 0 {
                [222, 74, 62, 164]
            } else {
                [24, 9, 18, 136]
            };
        }
        let dither_cut = (3.0 + edge_bias * edge_bias * 6.5) as i32;
        if dither_cut > bayer {
            [156, 22, 44, 78]
        } else {
            [58, 12, 24, 34]
        }
    });

    // Grounded scorched footprint directly beneath the coiling boss.
    let scorch_opa = (120.0 + prog * 95.0).clamp(90.0, 225.0) as u8;
    blit_floor_sprite(
        p,
        cam,
        view,
        [fixed(e.x), Fixed::from_int(2), fixed(e.y)],
        e.radius * Fixed::from_ratio(115, 100),
        pad_squash,
        scorch_opa,
        |p, dst, opa| with_pixel_fx(FX_DECAL_SCORCH, |tex| p.blit_alpha(dst, tex, opa)),
    );

    // Compact grounded dust kickup behind the coiling boss's heels (restrained alpha
    // so it reads as concrete grit pawed up, never bright cartoon explosions).
    let base_f = (clock_ms / 58) as usize;
    for side in [-1i32, 1i32] {
        let phase = (base_f + if side < 0 { 2 } else { 5 }) % FX_POOF_FRAMES;
        let back = e.radius * Fixed::from_ratio(92 + (phase as i32) * 7, 100);
        let lat = e.radius * Fixed::from_ratio(side * 44, 100);
        let wx = e.x - e.dash_x * back + (-e.dash_y) * lat;
        let wy = e.y - e.dash_y * back + e.dash_x * lat;
        let opa = (148 - (phase as i32) * 14).clamp(48, 148) as u8;
        blit_floor_sprite(
            p,
            cam,
            view,
            [fixed(wx), Fixed::from_int(3), fixed(wy)],
            e.radius * Fixed::from_ratio(34 + (phase as i32) * 2, 100),
            pad_squash,
            opa,
            |p, dst, opa| with_poof_fx(PoofPalette::Warm, phase, |tex| p.blit_alpha(dst, tex, opa)),
        );
    }
}

/// Active bull-rush scorched skid wake + roaring pixel flame & dust exhaust behind the boss.
fn paint_charge_dash_ground(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &Sim,
    e: &crate::sim::Enemy,
    pad_squash: Fixed,
    clock_ms: u64,
) {
    let ux = f64::from(e.dash_x.to_f32());
    let uy = f64::from(e.dash_y.to_f32());
    let nx = -uy;
    let ny = ux;
    let x0 = f64::from(e.x.to_f32());
    let y0 = f64::from(e.y.to_f32());
    let hw = f64::from((e.radius * Fixed::from_ratio(96, 100)).to_f32());
    let tail_len = 116.0;
    let nose_len = f64::from((e.radius * Fixed::from_ratio(94, 100)).to_f32());

    let corner = |u: f64, v: f64| -> [Fixed; 3] {
        [
            Fixed::from_f32((x0 + ux * u + nx * v) as f32),
            Fixed::from_int(2),
            Fixed::from_f32((y0 + uy * u + ny * v) as f32),
        ]
    };
    let quad = [
        corner(-tail_len, hw + 6.0),
        corner(-tail_len, -(hw + 6.0)),
        corner(nose_len + 8.0, -(hw + 6.0)),
        corner(nose_len + 8.0, hw + 6.0),
    ];

    let hw_t = hw * TEX_PER_WORLD;
    let tail_t = tail_len * TEX_PER_WORLD;
    let nose_t = nose_len * TEX_PER_WORLD;
    let tick = (clock_ms / 38) as i32;

    shade_floor_quad(p, cam, view, sim, quad, 2.0, |wx, wz| {
        let dx = wx - x0;
        let dz = wz - y0;
        let u = dx * ux + dz * uy;
        let v = dx * nx + dz * ny;
        let tu_f = u * TEX_PER_WORLD;
        let tv_f = v * TEX_PER_WORLD;
        if tu_f > nose_t + 4.0 || tu_f < -tail_t || tv_f.abs() > hw_t {
            return [0, 0, 0, 0];
        }
        let tu = tu_f.floor() as i32;
        let tv = tv_f.floor() as i32;
        let bayer = bayer_at(tu, tv);
        let av = tv_f.abs();
        let vn = av / hw_t.max(1.0);

        // Ground-hugging chunky pixel-art magma shock-bow crescent tight around the boss nose!
        if tu_f > 0.0 && vn < 0.96 {
            let bow_front = nose_t * (1.0 - vn * vn * 0.72);
            let bow_d = bow_front - tu_f;
            if (-1.2..=8.5).contains(&bow_d) {
                let jag = ((hash2(tv, tick) & 3) as f64) * 0.45 - 0.6;
                let bd = bow_d + jag;
                if (-1.2..0.4).contains(&bd) || (bd > 6.8 && bd <= 8.2 && bayer < 10) {
                    return [24, 9, 18, 232];
                }
                if (0.4..2.4).contains(&bd) {
                    return [255, 248, 198, 246];
                }
                if (2.4..5.2).contains(&bd) {
                    return [255, 138, 48, 224];
                }
                if (5.2..=6.8).contains(&bd) && bayer < 12 {
                    return [222, 46, 44, 178];
                }
            }
            return [0, 0, 0, 0];
        }

        // 1.0 right behind boss heels, 0.0 at tail tip.
        let along = (1.0 - (-tu_f.min(0.0) / tail_t)).clamp(0.0, 1.0);

        // Twin charred dark skid/claw tracks at `vn ≈ 0.54`.
        let skid_d = (vn - 0.54).abs();
        if skid_d < 0.22 {
            let s_str = ((1.0 - skid_d / 0.22) * along * 15.0) as i32;
            if s_str > bayer {
                if along > 0.65 && skid_d < 0.08 {
                    return [255, 118, 48, 212];
                }
                return [24, 11, 20, 198];
            }
        }

        // Blazing molten central wake directly behind the boss's stride.
        if vn < 0.44 {
            let heat = (1.0 - vn / 0.44) * along;
            let jag = ((hash2(tu + tick, tv) & 3) as f64) * 0.08;
            let h_tot = heat + jag;
            if h_tot > 0.78 {
                return [255, 242, 174, 232];
            }
            if h_tot > 0.52 && ((h_tot * 18.0) as i32) > bayer {
                return [255, 132, 48, 205];
            }
            if h_tot > 0.22 && ((h_tot * 16.0) as i32) > bayer {
                return [214, 42, 46, 152];
            }
        }

        // Scattered ember sparks drifting off the edges of the wake.
        if along > 0.25 && (hash2(tu ^ tick, tv.wrapping_mul(5)) & 31) == 0 {
            return [255, 206, 98, 215];
        }
        [0, 0, 0, 0]
    });

    // Roaring 12-frame pixel flame plumes & billowing dust clouds kicking behind the boss!
    let f_base = (clock_ms / 34) as usize;
    let p_base = (clock_ms / 44) as usize;
    for (idx, &(back_pct, lat_pct, flame)) in [
        (78i32, -46i32, true),
        (78, 46, true),
        (140, -32, false),
        (158, 34, false),
    ]
    .iter()
    .enumerate()
    {
        let back = e.radius * Fixed::from_ratio(back_pct, 100);
        let lat = e.radius * Fixed::from_ratio(lat_pct, 100);
        let wx = e.x - e.dash_x * back + (-e.dash_y) * lat;
        let wy = e.y - e.dash_y * back + e.dash_x * lat;
        if flame {
            let fi = (f_base + idx * 5) % FX_FLAME_FRAMES;
            blit_floor_sprite(
                p,
                cam,
                view,
                [fixed(wx), Fixed::from_int(6), fixed(wy)],
                e.radius * Fixed::from_ratio(58, 100),
                Fixed::ONE,
                238,
                |p, dst, opa| with_pixel_fx(FX_FLAME_BASE + fi, |tex| p.blit_alpha(dst, tex, opa)),
            );
        } else {
            let pi = (p_base + idx * 3) % FX_POOF_FRAMES;
            blit_floor_sprite(
                p,
                cam,
                view,
                [fixed(wx), Fixed::from_int(5), fixed(wy)],
                e.radius * Fixed::from_ratio(54, 100),
                Fixed::ONE,
                192,
                |p, dst, opa| {
                    with_poof_fx(PoofPalette::Warm, pi, |tex| p.blit_alpha(dst, tex, opa))
                },
            );
        }
    }

    // Scorched contact ring hugging the charging boss's base.
    blit_floor_sprite(
        p,
        cam,
        view,
        [fixed(e.x), Fixed::from_int(2), fixed(e.y)],
        e.radius * Fixed::from_ratio(115, 100),
        pad_squash,
        185,
        |p, dst, opa| with_pixel_fx(FX_DECAL_SCORCH, |tex| p.blit_alpha(dst, tex, opa)),
    );
}

/// Spatial rift departure collapse, crackling pixel plasma conduit with streaming
/// data shards, and jagged multi-layer arrival spacetime tear + 12-frame pixel vortex.
fn paint_blink_ground(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &Sim,
    e: &crate::sim::Enemy,
    pad_squash: Fixed,
    clock_ms: u64,
) {
    let prog = (e.state_time / crate::sim::enemies::BOSS_BLINK_WINDUP)
        .clamp(Fixed::ZERO, Fixed::ONE)
        .to_f32() as f64;
    let er = f64::from(e.radius.to_f32());

    // 1. Departure collapse footprint: electric burn decal + shrinking jagged void well.
    let src_world = [fixed(e.x), Fixed::from_int(2), fixed(e.y)];
    blit_floor_sprite(
        p,
        cam,
        view,
        src_world,
        e.radius * Fixed::from_ratio(112, 100),
        pad_squash,
        ((1.0 - prog * 0.45) * 185.0) as u8,
        |p, dst, opa| with_pixel_fx(FX_DECAL_BOLT, |tex| p.blit_alpha(dst, tex, opa)),
    );
    paint_rift_fissure_shader(
        p,
        cam,
        view,
        sim,
        f64::from(e.x.to_f32()),
        f64::from(e.y.to_f32()),
        er * (1.02 - prog * 0.48),
        1.0 - prog,
        false,
        clock_ms,
    );

    // 2. Crackling jagged pixel plasma conduit + streaming dark-outlined data shards
    //    arcing from departure `(e.x, e.y)` to arrival `(e.dash_x, e.dash_y)`.
    paint_blink_plasma_conduit(p, cam, view, e, prog, clock_ms);

    // 3. Arrival Spatial Rift: jagged floor fracture shader + 12-frame swirling FX_VORTEX!
    let dst_x = f64::from(e.dash_x.to_f32());
    let dst_y = f64::from(e.dash_y.to_f32());
    paint_rift_fissure_shader(
        p,
        cam,
        view,
        sim,
        dst_x,
        dst_y,
        er * 1.18,
        prog,
        true,
        clock_ms,
    );

    // Layer the 12-frame 48×48 pixel accretion vortex right inside the abyssal void well!
    let vf = ((clock_ms / 32) as usize) % FX_VORTEX_FRAMES;
    let vortex_scale = Fixed::from_f32((0.68 + prog * 0.56) as f32);
    blit_floor_sprite(
        p,
        cam,
        view,
        [fixed(e.dash_x), Fixed::from_int(2), fixed(e.dash_y)],
        e.radius * vortex_scale,
        pad_squash,
        (175.0 + prog * 75.0).clamp(160.0, 250.0) as u8,
        |p, dst, opa| with_pixel_fx(FX_VORTEX_BASE + vf, |tex| p.blit_alpha(dst, tex, opa)),
    );
}

/// World-locked pixel-art spacetime reality tear shader:
/// - Organic jagged 7-arm dimensional tear silhouette (never a smooth circle)
/// - Radiating concrete floor cracks bleeding neon cyan & hot magenta
/// - Deep Bayer-dithered abyssal indigo void pit with swirling nebula wisps & void stars
/// - 4 converging dark-outlined pixel-art lock-on shards spiraling inward as `prog -> 1.0`
#[allow(clippy::too_many_arguments)]
fn paint_rift_fissure_shader(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &Sim,
    cx_w: f64,
    cz_w: f64,
    radius_w: f64,
    prog: f64,
    arrival: bool,
    clock_ms: u64,
) {
    let outer_w = radius_w * if arrival { 1.62 } else { 1.28 };
    let quad = [
        [
            Fixed::from_f32((cx_w - outer_w) as f32),
            Fixed::from_int(2),
            Fixed::from_f32((cz_w - outer_w) as f32),
        ],
        [
            Fixed::from_f32((cx_w + outer_w) as f32),
            Fixed::from_int(2),
            Fixed::from_f32((cz_w - outer_w) as f32),
        ],
        [
            Fixed::from_f32((cx_w + outer_w) as f32),
            Fixed::from_int(2),
            Fixed::from_f32((cz_w + outer_w) as f32),
        ],
        [
            Fixed::from_f32((cx_w - outer_w) as f32),
            Fixed::from_int(2),
            Fixed::from_f32((cz_w + outer_w) as f32),
        ],
    ];

    let r_t = (radius_w * TEX_PER_WORLD).max(8.0);
    let inv_r_t = 1.0 / r_t;
    let spin = (clock_ms as f64) * if arrival { 0.0032 } else { -0.0044 };
    let crack_tick = (clock_ms / 70) as i32;
    let lock_r_n = (1.28 - prog * 0.78).clamp(0.42, 1.32);
    let lock_spin = (clock_ms as f64) * 0.0028;

    shade_floor_quad(p, cam, view, sim, quad, 2.0, |wx, wz| {
        let tx_f = (wx - cx_w) * TEX_PER_WORLD;
        let tz_f = (wz - cz_w) * TEX_PER_WORLD;
        let tx = tx_f.floor() as i32;
        let tz = tz_f.floor() as i32;
        // Snap sampling center to the world texel grid so every crack & curve
        // is strictly crisp 1-texel pixel art matching the floor slabs!
        let sx = f64::from(tx) + 0.5;
        let sz = f64::from(tz) + 0.5;
        let dist_t = (sx * sx + sz * sz).sqrt();
        let rn = dist_t * inv_r_t;
        let max_rn = if arrival { 1.58 } else { 1.24 };
        if rn > max_rn {
            return [0, 0, 0, 0];
        }
        let ang = sz.atan2(sx);
        let bayer = bayer_at(tx, tz);

        // 1. Converging pixel-art dimensional lock shards (arrival rift only):
        //    4 dark-outlined angular crystal chevrons spiraling tightly inward as prog -> 1.
        if arrival && (rn - lock_r_n).abs() < 0.24 {
            let rel_a = ang - lock_spin;
            // Fold into 4 quadrants (90° apart).
            let q_step = core::f64::consts::FRAC_PI_2;
            let local_a = (rel_a.rem_euclid(q_step)) - q_step * 0.5;
            let tang_t = local_a * dist_t; // tangential texel offset from shard center
            let rad_t = (rn - lock_r_n) * r_t; // radial texel offset
            // Diamond/chevron crystal shard silhouette pointing inward toward center!
            let shape = (rad_t + tang_t.abs() * 0.55).abs() + tang_t.abs() * 0.28;
            if tang_t.abs() < 4.8 && rad_t > -3.2 && rad_t < 4.2 && shape < 3.4 {
                if shape > 2.25 || tang_t.abs() > 3.7 || rad_t < -2.2 {
                    return [18, 7, 34, 246];
                }
                let idx_q =
                    ((rel_a.rem_euclid(core::f64::consts::TAU) / q_step).floor() as i32) & 1;
                if rad_t < 0.2 {
                    return [242, 254, 255, 252];
                }
                return if idx_q == 0 {
                    [104, 246, 255, 248]
                } else {
                    [255, 224, 118, 248]
                };
            }
        }

        // 2. Jagged multi-harmonic reality-tear rim radius (`rim_r ≈ 0.86..1.06`).
        let rim_r = 0.90
            + 0.085 * (ang * 5.0 + spin * 1.4).sin()
            + 0.055 * (ang * 8.0 - spin * 2.1).cos()
            + 0.032 * (ang * 13.0 + spin * 0.9).sin();

        // 3. Outside the tear: radiating jagged concrete floor fracture cracks + chroma glow!
        if rn > rim_r {
            let out_d = rn - rim_r;
            // 6 main jagged fracture rays radiating out into the steel floor slabs.
            let num_cracks = if arrival { 6.0 } else { 4.0 };
            let sector = (ang + core::f64::consts::PI) * (num_cracks / core::f64::consts::TAU);
            let s_idx = sector.floor() as i32;
            let zig = ((rn * 9.0 + f64::from(s_idx) * 1.7).sin()) * 0.12;
            let frac_a = (sector.fract() - 0.5 + zig).abs();
            let crack_span = (0.48 - out_d * 0.85).max(0.0);
            let ang_width = (1.65 / dist_t.max(8.0)) * num_cracks * 0.22;
            if out_d < crack_span && frac_a < ang_width * 2.6 {
                let is_core = frac_a < ang_width * 0.95;
                let hot = ((s_idx + crack_tick) & 1) == 0;
                if is_core {
                    return if out_d < 0.16 {
                        [236, 254, 255, 242]
                    } else if hot {
                        [92, 244, 255, 232]
                    } else {
                        [236, 86, 248, 226]
                    };
                }
                return [18, 7, 32, 212];
            }

            // Soft Bayer-dithered cosmic violet bleed hugging the fractured tear edge.
            if out_d < 0.24 {
                let bleed = ((1.0 - out_d / 0.24) * 11.0) as i32;
                if bleed > bayer {
                    return if ((tx + tz) & 1) == 0 {
                        [112, 34, 186, 132]
                    } else {
                        [24, 10, 44, 148]
                    };
                }
            }
            return [0, 0, 0, 0];
        }

        // 4. Event-horizon fractured rim lip (`rim_r - 0.16 .. rim_r`).
        let edge_in = rim_r - rn;
        if edge_in < 0.055 {
            return [16, 6, 30, 248];
        }
        if edge_in < 0.155 {
            let band = (ang * 4.0 - spin * 3.0).sin();
            let crackle = (hash2(tx + crack_tick, tz ^ crack_tick) & 7) == 0;
            if crackle && arrival {
                return [240, 254, 255, 252];
            }
            return if band >= 0.15 {
                [98, 246, 255, 244]
            } else if band >= -0.35 {
                [214, 92, 255, 240]
            } else {
                [142, 46, 228, 234]
            };
        }

        // 5. Deep abyssal cosmic void pit with swirling Bayer-dithered nebula arms + stars!
        let swirl = (ang * 3.0 + rn * 9.5 - spin * 2.6).sin();
        let swirl_b = (ang * 2.0 - rn * 7.0 + spin * 1.9).cos();
        let depth_t = (rn / rim_r.max(0.1)).clamp(0.0, 1.0);
        // Twinkling 1-texel void-stars orbiting inside the tear!
        let star_h = hash2(
            tx.wrapping_add(crack_tick / 3),
            tz.wrapping_sub(crack_tick / 4),
        );
        if (star_h & 95) == 0 && rn < 0.72 {
            return if (star_h & 128) == 0 {
                [186, 252, 255, 235]
            } else {
                [255, 234, 168, 220]
            };
        }

        let wisp = (swirl * 0.65 + swirl_b * 0.35 + depth_t * 0.45) * 10.0 + 4.0;
        let wisp_i = wisp as i32;
        let core_alpha = if arrival {
            (172.0 + prog * 68.0).clamp(165.0, 242.0) as u8
        } else {
            (110.0 + prog * 95.0).clamp(90.0, 210.0) as u8
        };
        if wisp_i > bayer + 5 {
            [168, 64, 246, core_alpha]
        } else if wisp_i > bayer {
            [72, 22, 134, core_alpha]
        } else if rn < 0.38 {
            [11, 4, 24, core_alpha.saturating_add(10)]
        } else {
            [24, 9, 52, core_alpha]
        }
    });
}

/// Jagged animated pixel plasma lightning arcs + streaming dark-outlined RGB data shards
/// linking a blinking boss's departure point to its arrival rift (zero bare dashed lines!).
fn paint_blink_plasma_conduit(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    e: &crate::sim::Enemy,
    prog: f64,
    clock_ms: u64,
) {
    let x0 = f64::from(e.x.to_f32());
    let y0 = f64::from(e.y.to_f32());
    let x1 = f64::from(e.dash_x.to_f32());
    let y1 = f64::from(e.dash_y.to_f32());
    let dx = x1 - x0;
    let dy = y1 - y0;
    let dist = (dx * dx + dy * dy).sqrt();
    if dist < 24.0 {
        return;
    }
    let nx = -dy / dist;
    let ny = dx / dist;
    let bolt_tick = (clock_ms / 52) as i32;
    let segs = ((dist / 26.0) as i32).clamp(6, 14);

    // Chunky world-space jagged plasma lightning arc + crackling secondary fork.
    let mut prev_main: Option<Point> = None;
    let mut prev_sub: Option<Point> = None;
    for s in 0..=segs {
        let t = f64::from(s) / f64::from(segs);
        let env = (t * (1.0 - t) * 4.0).clamp(0.0, 1.0);
        let jitter_m = if s == 0 || s == segs {
            0.0
        } else {
            let h = hash2(s * 17 + bolt_tick * 31, e.uid as i32) & 255;
            ((f64::from(h) / 255.0) - 0.5) * 38.0 * env
        };
        let jitter_s = if s == 0 || s == segs {
            0.0
        } else {
            let h = hash2(s * 29 - bolt_tick * 19, (e.uid as i32) ^ 0x55) & 255;
            ((f64::from(h) / 255.0) - 0.5) * 52.0 * env
        };
        let wm = [
            Fixed::from_f32((x0 + dx * t + nx * jitter_m) as f32),
            Fixed::from_int(6),
            Fixed::from_f32((y0 + dy * t + ny * jitter_m) as f32),
        ];
        let ws = [
            Fixed::from_f32((x0 + dx * t + nx * jitter_s) as f32),
            Fixed::from_int(5),
            Fixed::from_f32((y0 + dy * t + ny * jitter_s) as f32),
        ];
        let cur_m = project(cam, view, wm);
        let cur_s = project(cam, view, ws);
        if let (Some(a), Some(b)) = (prev_sub, cur_s) {
            p.line(a, b, Color::rgba(22, 8, 44, 188), Fixed::from_int(6));
            p.line(a, b, Color::rgba(196, 76, 255, 206), Fixed::from_int(2));
        }
        if let (Some(a), Some(b)) = (prev_main, cur_m) {
            p.line(a, b, Color::rgba(18, 6, 36, 232), Fixed::from_int(8));
            p.line(a, b, Color::rgba(218, 86, 255, 242), Fixed::from_int(4));
            p.line(a, b, Color::rgba(176, 252, 255, 252), Fixed::from_int(2));
        }
        prev_main = cur_m;
        prev_sub = cur_s;
    }

    // 8 chunky dark-outlined RGB pixel data-shards zipping from departure -> arrival!
    let stream_t = ((clock_ms as f64) * 0.0022) % 1.0;
    for k in 0..8i32 {
        let frac = (f64::from(k) / 8.0 + stream_t + prog * 0.35).fract();
        let sway = ((frac * 12.0 + f64::from(k) * 1.9).sin()) * 18.0 * (frac * (1.0 - frac) * 4.0);
        let wpt = [
            Fixed::from_f32((x0 + dx * frac + nx * sway) as f32),
            Fixed::from_int(9),
            Fixed::from_f32((y0 + dy * frac + ny * sway) as f32),
        ];
        if let Some(sp) = project(cam, view, wpt)
            && on_screen(view, sp)
        {
            let sx = sp.x.to_int() & !1;
            let sy = sp.y.to_int() & !1;
            let (sw, sh) = if (k & 1) == 0 { (8, 4) } else { (6, 6) };
            // Subtle RGB ghost wake right behind each data packet.
            p.fill(
                Rect::new(
                    Fixed::from_int(sx - sw / 2 - 4),
                    Fixed::from_int(sy - sh / 2),
                    Fixed::from_int(4),
                    Fixed::from_int(sh),
                ),
                Color::rgba(232, 68, 224, 145),
                Fixed::ZERO,
            );
            // Dark obsidian pixel outline.
            p.fill(
                Rect::new(
                    Fixed::from_int(sx - sw / 2 - 2),
                    Fixed::from_int(sy - sh / 2 - 2),
                    Fixed::from_int(sw + 4),
                    Fixed::from_int(sh + 4),
                ),
                Color::rgba(18, 7, 36, 238),
                Fixed::ZERO,
            );
            // Bright cyan/magenta/white beveled shard body.
            let body = match k % 3 {
                0 => Color::rgba(104, 248, 255, 252),
                1 => Color::rgba(238, 102, 255, 248),
                _ => Color::rgba(246, 252, 255, 252),
            };
            p.fill(
                Rect::new(
                    Fixed::from_int(sx - sw / 2),
                    Fixed::from_int(sy - sh / 2),
                    Fixed::from_int(sw),
                    Fixed::from_int(sh),
                ),
                body,
                Fixed::ZERO,
            );
        }
    }
}

/// Airborne Boss Charge & Blink pixel FX painted strictly above the 3D actors:
/// - `Windup`: kicking ember sparks + lock-in heat-crest flashes around the coiling boss
/// - `Dash`: 3-tone pixel sonic shock-plow crescent ahead of the boss's shoulders + trailing sparks
/// - `Blink`: chromatic RGB glitch-slice dissolve over the departing boss + hovering vertical
///   dimensional tear crack & orbiting pixel shards rising from the landing rift
pub(super) fn paint_airborne(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &Sim,
    clock_ms: u64,
) {
    for e in &sim.enemies {
        if !e.alive
            || e.hp <= Fixed::ZERO
            || e.stagger_timer > Fixed::ZERO
            || e.merge_frozen()
            || (!e.kind.def().boss && e.boss_role == BossRole::Standard)
            || !sim.tower.live_at(e.x, e.y)
        {
            continue;
        }
        match e.state {
            AiState::Windup => paint_charge_windup_airborne(p, cam, view, e, clock_ms),
            AiState::Dash => paint_charge_dash_airborne(p, cam, view, e, clock_ms),
            AiState::Blink => paint_blink_airborne(p, cam, view, e, clock_ms),
            _ => {}
        }
    }
}

fn paint_charge_windup_airborne(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    e: &crate::sim::Enemy,
    clock_ms: u64,
) {
    let prog = (e.state_time / crate::sim::enemies::BOSS_CHARGE_WINDUP)
        .clamp(Fixed::ZERO, Fixed::ONE)
        .to_f32();
    let tick = (clock_ms / 42) as i32;
    let ux = e.dash_x.to_f32();
    let uy = e.dash_y.to_f32();
    let nx = -uy;
    let ny = ux;
    let er = e.radius.to_f32();

    // Hot dark-outlined pixel embers kicking backward & upward from the coiling boss!
    for k in 0..6i32 {
        let phase = ((tick + k * 7) % 16) as f32 / 16.0;
        let back = er * (0.45 + phase * 1.15);
        let lat = (((k * 37 + tick * 5) % 19) as f32 - 9.0) * (er * 0.08);
        let h_y = 8.0 + phase * 26.0;
        let wpt = [
            Fixed::from_f32(e.x.to_f32() - ux * back + nx * lat),
            Fixed::from_f32(h_y),
            Fixed::from_f32(e.y.to_f32() - uy * back + ny * lat),
        ];
        if !p.occluded(wpt)
            && let Some(sp) = project(cam, view, wpt)
            && on_screen(view, sp)
        {
            let sx = sp.x.to_int() & !1;
            let sy = sp.y.to_int() & !1;
            let a = ((1.0 - phase) * (175.0 + prog * 80.0)).clamp(40.0, 250.0) as u8;
            p.fill(
                Rect::new(
                    Fixed::from_int(sx - 2),
                    Fixed::from_int(sy - 2),
                    Fixed::from_int(6),
                    Fixed::from_int(6),
                ),
                Color::rgba(24, 9, 18, (u16::from(a) * 80 / 100) as u8),
                Fixed::ZERO,
            );
            let col = if (k & 1) == 0 {
                Color::rgba(255, 228, 118, a)
            } else {
                Color::rgba(255, 98, 52, a)
            };
            p.fill(
                Rect::new(
                    Fixed::from_int(sx),
                    Fixed::from_int(sy),
                    Fixed::from_int(2),
                    Fixed::from_int(2),
                ),
                col,
                Fixed::ZERO,
            );
        }
    }

    // Crisp animated fiery `FX_IMPACT` pressure flare right before launch (`prog > 0.72`).
    if prog > 0.72 {
        let nose = [
            Fixed::from_f32(e.x.to_f32() + ux * er * 0.78),
            Fixed::from_int(18),
            Fixed::from_f32(e.y.to_f32() + uy * er * 0.78),
        ];
        if !p.occluded(nose)
            && let Some(sp) = project(cam, view, nose)
            && on_screen(view, sp)
        {
            let fi = ((clock_ms / 28) as usize) % FX_IMPACT_FRAMES;
            let sz = 28i32;
            let sx = (sp.x.to_int() & !1) - sz / 2;
            let sy = (sp.y.to_int() & !1) - sz / 2;
            with_impact_fx(false, fi, |tex| {
                p.blit_alpha(
                    Rect::new(
                        Fixed::from_int(sx),
                        Fixed::from_int(sy),
                        Fixed::from_int(sz),
                        Fixed::from_int(sz),
                    ),
                    tex,
                    225,
                );
            });
        }
    }
}

fn paint_charge_dash_airborne(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    e: &crate::sim::Enemy,
    clock_ms: u64,
) {
    let ux = e.dash_x.to_f32();
    let uy = e.dash_y.to_f32();
    let nx = -uy;
    let ny = ux;
    let er = e.radius.to_f32();

    // Animated fiery impact burst right at the boss's leading ram shoulder!
    let nose = [
        Fixed::from_f32(e.x.to_f32() + ux * er * 0.72),
        Fixed::from_int(14),
        Fixed::from_f32(e.y.to_f32() + uy * er * 0.72),
    ];
    if !p.occluded(nose)
        && let Some(sp) = project(cam, view, nose)
        && on_screen(view, sp)
    {
        let fi = ((clock_ms / 28) as usize) % FX_IMPACT_FRAMES;
        let sz = 30i32;
        let sx = (sp.x.to_int() & !1) - sz / 2;
        let sy = (sp.y.to_int() & !1) - sz / 2;
        with_impact_fx(false, fi, |tex| {
            p.blit_alpha(
                Rect::new(
                    Fixed::from_int(sx),
                    Fixed::from_int(sy),
                    Fixed::from_int(sz),
                    Fixed::from_int(sz),
                ),
                tex,
                215,
            );
        });
    }

    // Streaming dark-outlined pixel fire sparks & cinder streaks whipping past the boss's flanks.
    let tick = (clock_ms / 26) as i32;
    for k in 0..8i32 {
        let phase = ((tick + k * 5) % 12) as f32 / 12.0;
        let side = if (k & 1) == 0 { 1.0f32 } else { -1.0f32 };
        let back = er * (-0.35 + phase * 2.15);
        let lat = er * side * (0.68 + phase * 0.42);
        let wpt = [
            Fixed::from_f32(e.x.to_f32() - ux * back + nx * lat),
            Fixed::from_f32(10.0 + (k % 3) as f32 * 6.0),
            Fixed::from_f32(e.y.to_f32() - uy * back + ny * lat),
        ];
        if !p.occluded(wpt)
            && let Some(sp) = project(cam, view, wpt)
            && on_screen(view, sp)
        {
            let sx = sp.x.to_int() & !1;
            let sy = sp.y.to_int() & !1;
            let a = ((1.0 - phase * 0.75) * 245.0).clamp(70.0, 248.0) as u8;
            p.fill(
                Rect::new(
                    Fixed::from_int(sx - 2),
                    Fixed::from_int(sy - 2),
                    Fixed::from_int(8),
                    Fixed::from_int(6),
                ),
                Color::rgba(24, 9, 18, (u16::from(a) * 85 / 100) as u8),
                Fixed::ZERO,
            );
            p.fill(
                Rect::new(
                    Fixed::from_int(sx),
                    Fixed::from_int(sy),
                    Fixed::from_int(4),
                    Fixed::from_int(2),
                ),
                if (k & 1) == 0 {
                    Color::rgba(255, 240, 148, a)
                } else {
                    Color::rgba(255, 118, 48, a)
                },
                Fixed::ZERO,
            );
        }
    }
}

fn paint_blink_airborne(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    e: &crate::sim::Enemy,
    clock_ms: u64,
) {
    let prog = (e.state_time / crate::sim::enemies::BOSS_BLINK_WINDUP)
        .clamp(Fixed::ZERO, Fixed::ONE)
        .to_f32();
    let tick = (clock_ms / 36) as i32;

    // 1. Chromatic horizontal RGB glitch-slice tear bars dissolving the departing boss!
    let src_body = [fixed(e.x), Fixed::from_int(20), fixed(e.y)];
    if !p.occluded(src_body)
        && let Some(sc) = project(cam, view, src_body)
        && on_screen(view, sc)
    {
        let r_px = (radius_px(cam, view, src_body, fixed(e.radius)).to_int() & !1).clamp(14, 58);
        let cx = sc.x.to_int() & !1;
        let cy = sc.y.to_int() & !1;
        let bands = 5i32;
        for b in 0..bands {
            let h = hash2(b * 13 + tick * 7, e.uid as i32);
            let max_shift = (6 + (prog * 14.0) as i32) & !1;
            let shift = ((((h & 31) as i32) % (max_shift.max(2) * 2 + 1)) - max_shift) & !1;
            let by = (cy - r_px + b * ((r_px * 2 / bands).max(6))) & !1;
            let bw = ((r_px * (10 + ((h >> 6) as i32 % 7)) / 10) & !1).max(16);
            let a = (115.0 + prog * 120.0).clamp(90.0, 240.0) as u8;
            let col = match b % 3 {
                0 => Color::rgba(92, 246, 255, a),
                1 => Color::rgba(232, 82, 255, a),
                _ => Color::rgba(16, 6, 30, a),
            };
            p.fill(
                Rect::new(
                    Fixed::from_int(cx - bw / 2 + shift),
                    Fixed::from_int(by),
                    Fixed::from_int(bw),
                    Fixed::from_int(4),
                ),
                col,
                Fixed::ZERO,
            );
        }
    }

    // 2. Sculpted pixel-art vertical void-slit tear hovering over the arrival vortex
    //    (wide abyssal eye in the middle tapering to jagged glowing tips — never a thin stick!).
    let dst_base = [fixed(e.dash_x), Fixed::from_int(4), fixed(e.dash_y)];
    if !p.occluded(dst_base)
        && let Some(bot) = project(cam, view, dst_base)
        && on_screen(view, bot)
    {
        let top_h = Fixed::from_f32(22.0 + prog * 30.0);
        let dst_top = [fixed(e.dash_x), top_h, fixed(e.dash_y)];
        if let Some(top) = project(cam, view, dst_top) {
            let bx = bot.x.to_int() & !1;
            let by = bot.y.to_int() & !1;
            let ty = top.y.to_int() & !1;
            let span_y = (by - ty).clamp(10, 68);
            let rows = (span_y / 2).max(5);
            let max_hw = (4 + (prog * 6.0) as i32) & !1;
            for r in 0..rows {
                let frac = (r as f32 + 0.5) / rows as f32;
                let belly = (frac * core::f32::consts::PI).sin();
                let jitter =
                    ((((hash2(r * 7 + tick, e.uid as i32) & 3) as i32) - 1) * 2).clamp(-2, 2);
                let hw = (((belly * max_hw as f32).round() as i32) & !1).max(2);
                let py = by - r * 2 - 2;
                let cx = bx + if r == 0 || r + 1 == rows { 0 } else { jitter };
                // Outer dark obsidian tear lip.
                p.fill(
                    Rect::new(
                        Fixed::from_int(cx - hw - 4),
                        Fixed::from_int(py),
                        Fixed::from_int((hw + 4) * 2),
                        Fixed::from_int(2),
                    ),
                    Color::rgba(14, 5, 28, 228),
                    Fixed::ZERO,
                );
                // Chroma-split cyan / magenta plasma edge.
                p.fill(
                    Rect::new(
                        Fixed::from_int(cx - hw - 2),
                        Fixed::from_int(py),
                        Fixed::from_int(2),
                        Fixed::from_int(2),
                    ),
                    Color::rgba(92, 246, 255, 244),
                    Fixed::ZERO,
                );
                p.fill(
                    Rect::new(
                        Fixed::from_int(cx + hw),
                        Fixed::from_int(py),
                        Fixed::from_int(2),
                        Fixed::from_int(2),
                    ),
                    Color::rgba(232, 84, 255, 244),
                    Fixed::ZERO,
                );
                // Pitch-black void interior slit with glowing core flicker.
                let core = if (r + tick).rem_euclid(5) == 0 && hw >= 4 {
                    Color::rgba(218, 252, 255, 242)
                } else {
                    Color::rgba(10, 4, 22, 242)
                };
                p.fill(
                    Rect::new(
                        Fixed::from_int(cx - hw),
                        Fixed::from_int(py),
                        Fixed::from_int(hw * 2),
                        Fixed::from_int(2),
                    ),
                    core,
                    Fixed::ZERO,
                );
            }
            // Orbiting dark-outlined cyan/gold pixel shards pulled inward toward the fissure!
            let er = e.radius.to_f32();
            let orbit_r = er * (1.05 - prog * 0.62);
            let spin = ((clock_ms / 8) % 360) as i32;
            for k in 0..4i32 {
                let ang = Fixed::from_int((spin + k * 90) % 360);
                let elev = Fixed::from_f32(10.0 + ((k * 9 + (tick % 12)) % 22) as f32);
                let wpt = [
                    fixed(e.dash_x) + Fixed::cos_deg(ang) * Fixed::from_f32(orbit_r),
                    elev,
                    fixed(e.dash_y) + Fixed::sin_deg(ang) * Fixed::from_f32(orbit_r),
                ];
                if let Some(sp) = project(cam, view, wpt)
                    && on_screen(view, sp)
                {
                    let sx = sp.x.to_int() & !1;
                    let sy = sp.y.to_int() & !1;
                    p.fill(
                        Rect::new(
                            Fixed::from_int(sx - 4),
                            Fixed::from_int(sy - 4),
                            Fixed::from_int(8),
                            Fixed::from_int(8),
                        ),
                        Color::rgba(18, 7, 36, 236),
                        Fixed::ZERO,
                    );
                    p.fill(
                        Rect::new(
                            Fixed::from_int(sx - 2),
                            Fixed::from_int(sy - 2),
                            Fixed::from_int(4),
                            Fixed::from_int(4),
                        ),
                        if (k & 1) == 0 {
                            Color::rgba(104, 248, 255, 252)
                        } else {
                            Color::rgba(255, 232, 138, 250)
                        },
                        Fixed::ZERO,
                    );
                }
            }
            // Crackling cyan FX_IMPACT flash right at the tear belly as arrival nears!
            if prog > 0.45 {
                let fi = ((clock_ms / 28) as usize) % FX_IMPACT_FRAMES;
                let sz = (24 + (prog * 14.0) as i32) & !1;
                let sx = bx - sz / 2;
                let sy = (((by + ty) / 2) & !1) - sz / 2;
                with_impact_fx(true, fi, |tex| {
                    p.blit_alpha(
                        Rect::new(
                            Fixed::from_int(sx),
                            Fixed::from_int(sy),
                            Fixed::from_int(sz),
                            Fixed::from_int(sz),
                        ),
                        tex,
                        235,
                    );
                });
            }
        }
    }
}
