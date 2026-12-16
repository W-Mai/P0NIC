//! Hand-crafted world-locked pixel-art arena spectacle VFX:
//! - Tactical floor zones (`PantryIncident`, `ApprovalZone`, `CoolZone`, `ServerRack` ring)
//! - Pillar charge lure chevrons, shattered stone rubble, & near-plane-clipped laser cover shadows
//! - Thematic Boss Role floor sigils (`DebtCollector`, `NasdaqBehemoth`, `Undefined404`,
//!   `LegacyMonolith`, `Phantom`, `MergeIncoming`/`HEAD`, BSOD Stagger)
//! - Bayer 4×4 radial `ProdOutage` Blackout overlay punching smooth circular pools around
//!   the player and active `ServerRack` beacons (zero square-hole corners!)
//! - Arcane hexagram `spells()` mandala, `clock_warnings`, `intercept_ring`, & `following_stamp`

use super::floor_shader::{
    TEX_PER_WORLD, bayer_at, blit_floor_sprite, composite, hash2, shade_floor_disc,
    shade_floor_quad,
};
use super::*;
use crate::materials::{
    FX_DECAL_SCORCH, FX_FLAME_BASE, FX_FLAME_FRAMES, FX_VORTEX_BASE, FX_VORTEX_FRAMES,
    with_pixel_fx,
};
use crate::sim::{BossNodeKind, BossRole, Enemy, Hazard, Sim};

/// World-locked beveled pixel-art capture / tactical floor zone (`PantryIncident`,
/// `ApprovalZone`, `CoolZone`, `ServerRack` repair ring).
#[allow(clippy::too_many_arguments)]
pub(super) fn paint_zone_pad(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &Sim,
    cx_f: Fixed,
    cz_f: Fixed,
    radius_f: Fixed,
    rim_rgb: [u8; 3],
    fill_rgb: [u8; 3],
    dark_rgb: [u8; 3],
    progress: Option<f64>,
    ccw: bool,
    clock_ms: u64,
) {
    let cx = f64::from(cx_f.to_f32());
    let cz = f64::from(cz_f.to_f32());
    let r_w = f64::from(radius_f.to_f32()).max(12.0);
    let r_t = (r_w * TEX_PER_WORLD).max(8.0);
    let inv_r_t = 1.0 / r_t;
    let spin = (clock_ms as f64) * if ccw { -0.0024 } else { 0.0024 };

    shade_floor_disc(p, cam, view, sim, cx, cz, r_w + 7.0, 2.0, |wx, wz| {
        let tx = ((wx - cx) * TEX_PER_WORLD).floor() as i32;
        let tz = ((wz - cz) * TEX_PER_WORLD).floor() as i32;
        let sx = f64::from(tx) + 0.5;
        let sz = f64::from(tz) + 0.5;
        let dist = (sx * sx + sz * sz).sqrt();
        let rn = dist * inv_r_t;
        if rn > 1.14 {
            return [0, 0, 0, 0];
        }
        let bayer = bayer_at(tx, tz);
        let ang = sz.atan2(sx);

        if rn > 1.0 {
            let d = (rn - 1.0) / 0.14;
            return if (((1.0 - d) * 10.0) as i32) > bayer {
                [dark_rgb[0], dark_rgb[1], dark_rgb[2], 140]
            } else {
                [0, 0, 0, 0]
            };
        }

        // Outer dark-outlined beveled ring with 12 crisp technical segments.
        if rn > 0.87 {
            if rn > 0.96 || rn < 0.90 {
                return [dark_rgb[0], dark_rgb[1], dark_rgb[2], 238];
            }
            let seg = (((ang + spin * 0.5) * 6.0 / core::f64::consts::PI).rem_euclid(1.0)) < 0.82;
            return if seg {
                [rim_rgb[0], rim_rgb[1], rim_rgb[2], 242]
            } else {
                [fill_rgb[0] / 2, fill_rgb[1] / 2, fill_rgb[2] / 2, 185]
            };
        }

        // Optional clockwise progress ring (`PantryIncident` / `ServerRack`).
        if let Some(prog) = progress
            && (0.74..=0.83).contains(&rn)
        {
            let frac = ((ang + core::f64::consts::FRAC_PI_2).rem_euclid(core::f64::consts::TAU))
                / core::f64::consts::TAU;
            if frac <= prog {
                return if rn > 0.79 {
                    [236, 255, 246, 248]
                } else {
                    [rim_rgb[0], rim_rgb[1], rim_rgb[2], 238]
                };
            }
            if rn > 0.81 || rn < 0.76 {
                return [dark_rgb[0], dark_rgb[1], dark_rgb[2], 150];
            }
        }

        // 4 rotating dark-outlined pixel anchor studs riding along `rn ≈ 0.78`.
        let q_step = core::f64::consts::FRAC_PI_2;
        let local_a = ((ang - spin).rem_euclid(q_step)) - q_step * 0.5;
        let tang_t = (local_a * dist).abs();
        let rad_t = ((rn - 0.86) * r_t).abs();
        if tang_t < 2.6 && rad_t < 2.6 {
            return if tang_t < 1.3 && rad_t < 1.3 {
                [240, 255, 248, 250]
            } else {
                [dark_rgb[0], dark_rgb[1], dark_rgb[2], 238]
            };
        }

        // Subtle pixel floor cross-grid + Bayer-dithered energy wash.
        let prog_boost = progress.unwrap_or(0.25);
        let grid_line = ((tx & 7) == 0 || (tz & 7) == 0) && rn < 0.72;
        if grid_line && bayer < 9 {
            return [rim_rgb[0], rim_rgb[1], rim_rgb[2], 82];
        }
        let cut = (3.5 + prog_boost * 6.5 + (1.0 - rn) * 2.5) as i32;
        if cut > bayer {
            [fill_rgb[0], fill_rgb[1], fill_rgb[2], 96]
        } else {
            [dark_rgb[0], dark_rgb[1], dark_rgb[2], 38]
        }
    });
}

/// Chunky pixel-art shattered stone rubble + scorched footing beneath broken pillars.
#[allow(clippy::too_many_arguments)]
pub(super) fn paint_pillar_rubble(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &Sim,
    x: Fixed,
    y: Fixed,
    radius: Fixed,
    pad_squash: Fixed,
) {
    blit_floor_sprite(
        p,
        cam,
        view,
        [fixed(x), Fixed::ONE, fixed(y)],
        radius * Fixed::from_ratio(11, 10),
        pad_squash,
        195,
        |p, dst, opa| with_pixel_fx(FX_DECAL_SCORCH, |tex| p.blit_alpha(dst, tex, opa)),
    );
    let cx = f64::from(x.to_f32());
    let cz = f64::from(y.to_f32());
    let r_w = f64::from(radius.to_f32()).max(12.0);
    let blocks: [(f64, f64, f64, f64); 5] = [
        (-0.48, -0.18, 0.28, 0.22),
        (0.36, -0.32, 0.26, 0.20),
        (-0.18, 0.36, 0.30, 0.22),
        (0.42, 0.28, 0.24, 0.18),
        (0.02, -0.04, 0.22, 0.18),
    ];
    shade_floor_disc(p, cam, view, sim, cx, cz, r_w + 4.0, 2.0, |wx, wz| {
        let tx = ((wx - cx) * TEX_PER_WORLD).floor() as i32;
        let tz = ((wz - cz) * TEX_PER_WORLD).floor() as i32;
        let sx = (f64::from(tx) + 0.5) / (r_w * TEX_PER_WORLD).max(4.0);
        let sz = (f64::from(tz) + 0.5) / (r_w * TEX_PER_WORLD).max(4.0);
        for &(bx, bz, bw, bh) in &blocks {
            let dx = sx - bx;
            let dz = sz - bz;
            if dx.abs() <= bw && dz.abs() <= bh {
                let rim = dx.abs() > bw - 0.08 || dz.abs() > bh - 0.08;
                if rim {
                    return [22, 22, 34, 240];
                }
                if dz < -bh * 0.25 {
                    return [176, 184, 206, 236];
                }
                if dz > bh * 0.35 {
                    return [82, 88, 114, 232];
                }
                return [132, 140, 166, 234];
            }
        }
        [0, 0, 0, 0]
    });
}

/// World-locked inward-pointing amber/black industrial hazard collar around `SupportPillar`
/// signaling "bait Butcher's charge into this column".
#[allow(clippy::too_many_arguments)]
pub(super) fn paint_support_pillar_lure(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &Sim,
    x: Fixed,
    y: Fixed,
    radius: Fixed,
    clock_ms: u64,
) {
    let cx = f64::from(x.to_f32());
    let cz = f64::from(y.to_f32());
    let r_w = f64::from(radius.to_f32()).max(14.0);
    let outer_w = r_w * 1.65;
    let r_t = r_w * TEX_PER_WORLD;
    let inv_r_t = 1.0 / r_t.max(4.0);
    let pulse = ((clock_ms / 180) & 1) == 0;

    shade_floor_disc(p, cam, view, sim, cx, cz, outer_w + 4.0, 2.0, |wx, wz| {
        let tx = ((wx - cx) * TEX_PER_WORLD).floor() as i32;
        let tz = ((wz - cz) * TEX_PER_WORLD).floor() as i32;
        let sx = f64::from(tx) + 0.5;
        let sz = f64::from(tz) + 0.5;
        let dist = (sx * sx + sz * sz).sqrt();
        let rn = dist * inv_r_t;
        if !(0.98..=1.62).contains(&rn) {
            return [0, 0, 0, 0];
        }
        let ang = sz.atan2(sx);
        let bayer = bayer_at(tx, tz);
        // Inner dark-outlined hazard collar.
        if rn <= 1.24 {
            if rn <= 1.04 || rn >= 1.20 {
                return [24, 12, 18, 242];
            }
            let sector = ((ang * 8.0 / core::f64::consts::TAU).floor() as i32) & 1;
            return if sector == 0 {
                if pulse {
                    [255, 224, 96, 246]
                } else {
                    [255, 184, 52, 240]
                }
            } else {
                [42, 24, 30, 232]
            };
        }
        // 4 chunky dark-outlined inward-pointing amber chevron markers at cardinal directions.
        let q_step = core::f64::consts::FRAC_PI_2;
        let local_a = (ang.rem_euclid(q_step)) - q_step * 0.5;
        let tang_t = (local_a * dist).abs();
        let in_t = (rn - 1.24) * r_t;
        let d_chev = in_t - tang_t * 0.85;
        if tang_t < 4.5 && (-0.6..=4.8).contains(&d_chev) {
            if d_chev < 0.6 || d_chev > 3.7 || tang_t > 3.6 {
                return [24, 12, 18, 238];
            }
            return if d_chev < 2.0 {
                [255, 246, 184, 248]
            } else {
                [255, 178, 52, 242]
            };
        }
        if rn < 1.38 && bayer < 6 {
            [24, 12, 18, 130]
        } else {
            [0, 0, 0, 0]
        }
    });
}

/// Near-plane-clipped Bayer-dithered cool safe-shadow cone cast behind a cover pillar
/// during rotating Boss laser sweeps (zero 3D near-plane pop-out!).
#[allow(clippy::too_many_arguments)]
pub(super) fn paint_laser_shadow_cone(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &Sim,
    px: Fixed,
    py: Fixed,
    radius: Fixed,
    ux_f: Fixed,
    uy_f: Fixed,
    far_dist_f: Fixed,
    d_f: Fixed,
    clock_ms: u64,
) {
    let x = f64::from(px.to_f32());
    let y = f64::from(py.to_f32());
    let ux = f64::from(ux_f.to_f32());
    let uy = f64::from(uy_f.to_f32());
    let nx = -uy;
    let ny = ux;
    let near_w = f64::from(radius.to_f32());
    let far_dist = f64::from(far_dist_f.to_f32());
    let d = f64::from(d_f.to_f32()).max(1.0);
    let far_w = near_w * (d + far_dist) / d;

    let pt = |u: f64, v: f64| -> [Fixed; 3] {
        [
            Fixed::from_f32((x + ux * u + nx * v) as f32),
            Fixed::from_int(2),
            Fixed::from_f32((y + uy * u + ny * v) as f32),
        ]
    };
    let quad = [
        pt(0.0, near_w + 4.0),
        pt(0.0, -(near_w + 4.0)),
        pt(far_dist + 4.0, -(far_w + 4.0)),
        pt(far_dist + 4.0, far_w + 4.0),
    ];
    let scroll = ((clock_ms / 48) as i32) % 100_000;

    shade_floor_quad(p, cam, view, sim, quad, 2.0, |wx, wz| {
        let dx = wx - x;
        let dz = wz - y;
        let u = dx * ux + dz * uy;
        if u < 0.0 || u > far_dist {
            return [0, 0, 0, 0];
        }
        let v = (dx * nx + dz * ny).abs();
        let half_w = near_w * (d + u) / d;
        if v > half_w + 2.5 {
            return [0, 0, 0, 0];
        }
        let tu = (u * TEX_PER_WORLD).floor() as i32;
        let tv = (v * TEX_PER_WORLD).floor() as i32;
        let bayer = bayer_at(tu, tv);
        let edge_t = (half_w - v) * TEX_PER_WORLD;

        // Luminous dashed cyan safe-zone border ticks framing the shadow cone!
        if (-1.0..=2.2).contains(&edge_t) {
            if edge_t < 0.0 {
                return [10, 14, 28, 210];
            }
            if (tu - scroll / 2).rem_euclid(12) < 7 {
                return [108, 232, 255, 222];
            }
            return [26, 72, 108, 178];
        }
        if v > half_w {
            return [0, 0, 0, 0];
        }
        // Fade cleanly near far tail via Bayer dither; cool deep safe-indigo interior.
        let tail_fade = 1.0 - ((u - far_dist * 0.72) / (far_dist * 0.28)).clamp(0.0, 1.0);
        let cut = (tail_fade * 14.0) as i32;
        if cut > bayer {
            [10, 16, 34, 168]
        } else if cut + 4 > bayer {
            [16, 26, 52, 104]
        } else {
            [0, 0, 0, 0]
        }
    });
}

/// Thematic world-locked pixel-art floor sigils for every Boss Role, Merge freeze,
/// and BSOD stagger halo (replacing flat screen-space ovals).
pub(super) fn paint_boss_role_sigils(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &Sim,
    e: &Enemy,
    clock_ms: u64,
) {
    let cx = f64::from(e.x.to_f32());
    let cz = f64::from(e.y.to_f32());
    let er = f64::from(e.radius.to_f32()).max(16.0);
    let spin = (clock_ms as f64) * 0.0026;
    let tick = (clock_ms / 48) as i32;

    // 1. Role-specific thematic floor sigil.
    struct RoleSigil {
        mult: f64,
        rim: [u8; 3],
        accent: [u8; 3],
        dark: [u8; 3],
        style: u8,
    }
    let role_mode = match e.boss_role {
        BossRole::DebtCollector => Some(RoleSigil {
            mult: 1.38,
            rim: [255, 86, 98],
            accent: [214, 34, 56],
            dark: [28, 8, 18],
            style: 1,
        }),
        BossRole::MergeIncoming => Some(RoleSigil {
            mult: 1.24,
            rim: [88, 214, 255],
            accent: [46, 146, 232],
            dark: [12, 22, 42],
            style: 2,
        }),
        BossRole::NasdaqBehemoth => Some(RoleSigil {
            mult: 1.48,
            rim: [255, 214, 72],
            accent: [238, 72, 68],
            dark: [32, 16, 12],
            style: 3,
        }),
        BossRole::Undefined404 => Some(RoleSigil {
            mult: 1.42,
            rim: [72, 246, 255],
            accent: [244, 68, 198],
            dark: [22, 8, 36],
            style: 4,
        }),
        BossRole::Phantom => Some(RoleSigil {
            mult: 1.26,
            rim: [206, 118, 255],
            accent: [134, 48, 224],
            dark: [20, 8, 38],
            style: 5,
        }),
        BossRole::LegacyMonolith => Some(RoleSigil {
            mult: 1.48,
            rim: [54, 246, 158],
            accent: [198, 138, 62],
            dark: [10, 26, 18],
            style: 6,
        }),
        BossRole::Standard if e.merge_branch() => Some(RoleSigil {
            mult: 1.24,
            rim: [255, 96, 92],
            accent: [204, 38, 52],
            dark: [30, 10, 18],
            style: 2,
        }),
        BossRole::Standard => None,
    };

    if let Some(RoleSigil {
        mult,
        rim,
        accent,
        dark,
        style,
    }) = role_mode
    {
        let r_w = er * mult;
        let r_t = (r_w * TEX_PER_WORLD).max(10.0);
        let inv_r_t = 1.0 / r_t;
        shade_floor_disc(p, cam, view, sim, cx, cz, r_w + 8.0, 2.0, |wx, wz| {
            let tx = ((wx - cx) * TEX_PER_WORLD).floor() as i32;
            let tz = ((wz - cz) * TEX_PER_WORLD).floor() as i32;
            let mut sx = f64::from(tx) + 0.5;
            let sz = f64::from(tz) + 0.5;
            if style == 4 && ((tz + tick) & 3) == 0 {
                // Undefined404: horizontal pixel scanline glitch shear!
                sx += if ((tz + tick) & 4) == 0 { 2.0 } else { -2.0 };
            }
            let dist = (sx * sx + sz * sz).sqrt();
            let rn = dist * inv_r_t;
            if rn > 1.14 {
                return [0, 0, 0, 0];
            }
            let bayer = bayer_at(tx, tz);
            let ang = sz.atan2(sx);

            // Style-specific silhouette modulation.
            let target_r = match style {
                1 => 0.96 + 0.045 * (ang * 10.0 + spin * 2.0).sin().signum(), // serrated ledger teeth
                5 => 0.94 + 0.06 * (ang * 6.0 - spin * 2.2).sin(),            // jagged phantom mist
                6 => {
                    // Hexagonal monolith DB socket!
                    let ha = (ang.rem_euclid(core::f64::consts::FRAC_PI_3))
                        - core::f64::consts::FRAC_PI_6;
                    0.96 / ha.cos().max(0.82)
                }
                _ => 0.98,
            };

            if rn > target_r {
                let d = (rn - target_r) / 0.14;
                return if (((1.0 - d) * 10.0) as i32) > bayer {
                    [dark[0], dark[1], dark[2], 145]
                } else {
                    [0, 0, 0, 0]
                };
            }

            // Outer rim band with style-distinct pixel detailing.
            if rn > target_r - 0.14 {
                if rn > target_r - 0.035 || rn < target_r - 0.115 {
                    return [dark[0], dark[1], dark[2], 240];
                }
                if style == 4 {
                    // Chromatic cyan/magenta split ring!
                    let split = ((ang * 4.0 + spin * 3.0).sin()) >= 0.0;
                    return if split {
                        [rim[0], rim[1], rim[2], 244]
                    } else {
                        [accent[0], accent[1], accent[2], 242]
                    };
                }
                if style == 3 || style == 6 {
                    // Double-band ticker / copper bus accents.
                    let tick_on =
                        (((ang - spin) * 12.0 / core::f64::consts::TAU).rem_euclid(1.0)) < 0.65;
                    return if tick_on {
                        [rim[0], rim[1], rim[2], 246]
                    } else {
                        [accent[0], accent[1], accent[2], 232]
                    };
                }
                return [rim[0], rim[1], rim[2], 240];
            }

            // Inner accent ring for DebtCollector / NasdaqBehemoth / LegacyMonolith.
            if (style == 1 || style == 3 || style == 6) && (rn - 0.72).abs() < 0.055 {
                let dash =
                    (((ang + spin * 1.6) * 8.0 / core::f64::consts::TAU).rem_euclid(1.0)) < 0.68;
                if dash {
                    return [accent[0], accent[1], accent[2], 228];
                }
            }

            // Subtle Bayer-dithered underglow inside the boss's footprint.
            let cut = (2.5 + (rn * 4.5)) as i32;
            if cut > bayer {
                [accent[0], accent[1], accent[2], 74]
            } else {
                [0, 0, 0, 0]
            }
        });
    }

    // 2. Merge-frozen crystalline hex stasis ring.
    if e.merge_frozen() {
        let r_w = er * 1.52;
        let r_t = (r_w * TEX_PER_WORLD).max(10.0);
        let inv_r_t = 1.0 / r_t;
        shade_floor_disc(p, cam, view, sim, cx, cz, r_w + 6.0, 2.0, |wx, wz| {
            let tx = ((wx - cx) * TEX_PER_WORLD).floor() as i32;
            let tz = ((wz - cz) * TEX_PER_WORLD).floor() as i32;
            let sx = f64::from(tx) + 0.5;
            let sz = f64::from(tz) + 0.5;
            let rn = (sx * sx + sz * sz).sqrt() * inv_r_t;
            if (rn - 0.94).abs() > 0.09 {
                return [0, 0, 0, 0];
            }
            if (rn - 0.94).abs() > 0.055 {
                return [14, 34, 48, 240];
            }
            [204, 252, 255, 248]
        });
    }

    // 3. BSOD Stagger pulsing cobalt-cyan cracked circuit ring.
    if e.stagger_timer > Fixed::ZERO {
        let r_w = er * 1.44;
        let r_t = (r_w * TEX_PER_WORLD).max(10.0);
        let inv_r_t = 1.0 / r_t;
        shade_floor_disc(p, cam, view, sim, cx, cz, r_w + 6.0, 2.0, |wx, wz| {
            let tx = ((wx - cx) * TEX_PER_WORLD).floor() as i32;
            let tz = ((wz - cz) * TEX_PER_WORLD).floor() as i32;
            let sx = f64::from(tx) + 0.5;
            let sz = f64::from(tz) + 0.5;
            let rn = (sx * sx + sz * sz).sqrt() * inv_r_t;
            if rn > 1.08 {
                return [0, 0, 0, 0];
            }
            let bayer = bayer_at(tx, tz);
            if rn > 0.86 {
                if rn > 1.01 || rn < 0.90 {
                    return [10, 20, 48, 242];
                }
                let ang = sz.atan2(sx);
                let crack =
                    (((ang + spin * 2.2) * 8.0 / core::f64::consts::TAU).rem_euclid(1.0)) < 0.78;
                return if crack {
                    if ((tx + tz + tick) & 7) == 0 {
                        [236, 252, 255, 250]
                    } else {
                        [76, 186, 255, 246]
                    }
                } else {
                    [28, 72, 168, 205]
                };
            }
            if bayer < 6 {
                [42, 134, 255, 86]
            } else {
                [0, 0, 0, 0]
            }
        });
    }
}

/// Bayer 4×4 ordered-dithered radial ProdOutage Blackout overlay:
/// smoothly carves circular lit pools around the player AND every active `ServerRack`
/// beacon (completely eliminating the harsh 4-rectangle square hole!), then renders
/// dark-outlined pixel rack beacon frames & roaring 12-frame pixel flames.
pub(super) fn paint_blackout_overlay(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &Sim,
    clock_ms: u64,
) {
    if !sim.boss_arena.blackout {
        return;
    }
    let Some(pc) = project(
        cam,
        view,
        [fixed(sim.player.x), fixed(6.0), fixed(sim.player.y)],
    ) else {
        return;
    };
    let rad = radius_px(
        cam,
        view,
        [fixed(sim.player.x), fixed(6.0), fixed(sim.player.y)],
        Fixed::from_int(260),
    )
    .clamp(Fixed::from_int(96), Fixed::from_int(320));

    // Collect up to 6 active ServerRack beacon screens so the single blackout pass punches
    // warm circular light holes around each burning/repaired rack too!
    let mut beacons: [(f32, f32, f32, bool); 6] = [(0.0, 0.0, 0.0, false); 6];
    let mut beacon_n = 0usize;
    for node in &sim.boss_arena.nodes {
        if !node.active || node.kind != BossNodeKind::ServerRack || beacon_n >= 6 {
            continue;
        }
        let base = [fixed(node.x), fixed(6.0), fixed(node.y)];
        if let Some(sc) = project(cam, view, base)
            && on_screen(view, sc)
        {
            let br = radius_px(cam, view, base, Fixed::from_int(115))
                .clamp(Fixed::from_int(44), Fixed::from_int(155));
            beacons[beacon_n] = (
                sc.x.to_f32(),
                sc.y.to_f32(),
                br.to_f32(),
                node.aux >= Fixed::ONE,
            );
            beacon_n += 1;
        }
    }

    let pc_x = pc.x.to_f32();
    let pc_y = pc.y.to_f32();
    let rad_f = rad.to_f32();
    let flicker = ((((clock_ms / 75) & 3) as f32) - 1.5) * 2.0;

    p.shade_grid(view, |metrics, x0, y0, x1, y1, rgba| {
        let stride = metrics.width as usize;
        let ox = metrics.origin.x.to_f32();
        let oy = metrics.origin.y.to_f32();
        let step = metrics.step as f32;
        let inv_pr = 1.0 / (rad_f + flicker).max(32.0);
        // Convert player & beacon centers once into grid coordinates.
        let p_gx = (pc_x - ox) / step;
        let p_gy = (pc_y - oy) / step;
        let p_gr = (rad_f + flicker) / step;
        let p_inv_r2 = 1.0 / (p_gr * p_gr).max(16.0);
        let _ = inv_pr;
        let mut b_grid: [(f32, f32, f32, bool); 6] = [(0.0, 0.0, 0.0, false); 6];
        for (i, &(bx, by, br, rep)) in beacons[..beacon_n].iter().enumerate() {
            let bgr = (br + flicker * 0.6) / step;
            b_grid[i] = (
                (bx - ox) / step,
                (by - oy) / step,
                1.0 / (bgr * bgr).max(16.0),
                rep,
            );
        }

        for gy in y0..y1 {
            let dy_p = gy as f32 - p_gy;
            let dy_p2 = dy_p * dy_p * p_inv_r2;
            let row_start = (gy as usize * stride + x0 as usize) * 4;
            let row_end = (gy as usize * stride + x1 as usize) * 4;
            let pixels = rgba[row_start..row_end].as_chunks_mut::<4>().0;
            for (ix, dst) in pixels.iter_mut().enumerate() {
                let gx = x0 + ix as i32;
                let dx_p = gx as f32 - p_gx;
                let mut min_d2 = dx_p * dx_p * p_inv_r2 + dy_p2;
                let mut warm_rim = false;
                let mut green_rim = false;
                for &(bgx, bgy, binv, rep) in &b_grid[..beacon_n] {
                    let dx = gx as f32 - bgx;
                    let dy = gy as f32 - bgy;
                    let d2 = (dx * dx + dy * dy) * binv;
                    if d2 < min_d2 {
                        min_d2 = d2;
                        warm_rim = !rep;
                        green_rim = rep;
                    }
                }
                if min_d2 <= 0.56 {
                    continue;
                }
                // Bayer 4×4 quantized 6-band radial falloff from 0 -> 212 darkness!
                let t = ((min_d2 - 0.56) / 0.72).clamp(0.0, 1.0);
                let bayer = bayer_at(gx, gy) as f32 / 16.0;
                let tier = ((t * 6.0 + (bayer - 0.48) * 0.85).floor() as i32).clamp(0, 6);
                if tier == 0 {
                    continue;
                }
                let alpha = (tier * 35).min(212) as u8;
                let tint = if tier <= 2 && warm_rim {
                    [28, 12, 10, alpha]
                } else if tier <= 2 && green_rim {
                    [8, 22, 18, alpha]
                } else {
                    [6, 7, 16, alpha]
                };
                composite(dst, tint);
            }
        }
    });

    // Crisp pixel-art ServerRack status beacons + repair gauge + roaring 12-frame flames.
    let pad_squash = Fixed::sin_deg(cam.pitch).max(Fixed::from_ratio(34, 100));
    let f_base = (clock_ms / 36) as usize;
    for node in &sim.boss_arena.nodes {
        if !node.active || node.kind != BossNodeKind::ServerRack {
            continue;
        }
        let repaired = node.aux >= Fixed::ONE;
        let prog = (node.timer / Fixed::from_ratio(3, 2))
            .clamp(Fixed::ZERO, Fixed::ONE)
            .to_f32() as f64;
        if repaired {
            paint_zone_pad(
                p,
                cam,
                view,
                sim,
                node.x,
                node.y,
                Fixed::from_int(62),
                [96, 244, 156],
                [46, 178, 112],
                [10, 28, 20],
                Some(1.0),
                false,
                clock_ms,
            );
        } else {
            paint_zone_pad(
                p,
                cam,
                view,
                sim,
                node.x,
                node.y,
                Fixed::from_int(84),
                [255, 204, 84],
                [238, 108, 46],
                [30, 12, 16],
                Some(prog),
                false,
                clock_ms,
            );
        }
        let base = [fixed(node.x), fixed(14.0), fixed(node.y)];
        let Some(sc) = project(cam, view, base) else {
            continue;
        };
        if !on_screen(view, sc) {
            continue;
        }
        let sr = (radius_px(cam, view, base, fixed(node.radius)).to_int() & !1).clamp(12, 32);
        let cx = sc.x.to_int() & !1;
        let cy = sc.y.to_int() & !1;
        let bw = (sr * 3 / 2) & !1;
        let bh = (sr * 2) & !1;
        // Dark-outlined pixel server rack beacon indicator (LED rails + status strip).
        p.fill(
            Rect::new(
                Fixed::from_int(cx - bw / 2 - 2),
                Fixed::from_int(cy - bh / 2 - 2),
                Fixed::from_int(bw + 4),
                Fixed::from_int(bh + 4),
            ),
            Color::rgba(14, 12, 24, 236),
            Fixed::ZERO,
        );
        p.fill(
            Rect::new(
                Fixed::from_int(cx - bw / 2),
                Fixed::from_int(cy - bh / 2),
                Fixed::from_int(bw),
                Fixed::from_int(bh),
            ),
            if repaired {
                Color::rgba(28, 76, 58, 235)
            } else {
                Color::rgba(74, 28, 24, 235)
            },
            Fixed::ZERO,
        );
        // Horizontal blinking server rack LED blades.
        let led_col = if repaired {
            Color::rgba(104, 250, 162, 250)
        } else if ((clock_ms / 110) & 1) == 0 {
            Color::rgba(255, 212, 92, 252)
        } else {
            Color::rgba(255, 92, 54, 248)
        };
        for row in 0..3i32 {
            let ry = cy - bh / 2 + 4 + row * ((bh - 8) / 3).max(4);
            p.fill(
                Rect::new(
                    Fixed::from_int(cx - bw / 2 + 2),
                    Fixed::from_int(ry),
                    Fixed::from_int((bw - 4).max(4)),
                    Fixed::from_int(2),
                ),
                led_col,
                Fixed::ZERO,
            );
        }
        if !repaired {
            for (fi, dx) in [(-6i32, 0usize), (6, 5)].iter().enumerate() {
                let fx = cx + dx.0;
                let fy = cy - bh / 2;
                let f_idx = (f_base + dx.1 + fi) % FX_FLAME_FRAMES;
                with_pixel_fx(FX_FLAME_BASE + f_idx, |tex| {
                    p.blit(
                        Rect::new(
                            Fixed::from_int(fx - 10),
                            Fixed::from_int(fy - 22),
                            Fixed::from_int(20),
                            Fixed::from_int(26),
                        ),
                        tex,
                    );
                });
            }
        }
        let _ = pad_squash;
    }
}

/// World-locked pixel-art Boss Spell-Card arcane hexagram mandala + swirling core vortex!
pub(super) fn paint_spell_mandala(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &Sim,
    fx: &crate::view::arena::Fx,
    clock_ms: u64,
) {
    let pad_squash = Fixed::sin_deg(cam.pitch).max(Fixed::from_ratio(34, 100));
    let vf = ((clock_ms / 34) as usize) % FX_VORTEX_FRAMES;
    for (kind, phase, t) in fx.spells() {
        let Some(boss) = sim.enemies.iter().find(|e| e.alive && e.kind == kind) else {
            continue;
        };
        let cx = f64::from(boss.x.to_f32());
        let cz = f64::from(boss.y.to_f32());
        let r_w = f64::from(68 + i32::from(phase) * 14);
        let r_t = r_w * TEX_PER_WORLD;
        let inv_r_t = 1.0 / r_t;
        let tf = f64::from(t.to_f32()).clamp(0.0, 1.0);
        let rot = (1.0 - tf) * 4.8 + f64::from(phase) * 1.1;

        shade_floor_disc(p, cam, view, sim, cx, cz, r_w + 10.0, 2.0, |wx, wz| {
            let tx = ((wx - cx) * TEX_PER_WORLD).floor() as i32;
            let tz = ((wz - cz) * TEX_PER_WORLD).floor() as i32;
            let sx = f64::from(tx) + 0.5;
            let sz = f64::from(tz) + 0.5;
            let dist = (sx * sx + sz * sz).sqrt();
            let rn = dist * inv_r_t;
            if rn > 1.12 {
                return [0, 0, 0, 0];
            }
            let bayer = bayer_at(tx, tz);
            let ang = sz.atan2(sx);
            let a_scale = tf.min(1.0);

            // Outer double-beveled arcane rune ring with 12 notches.
            if rn > 0.86 && rn <= 1.02 {
                if rn > 0.99 || rn < 0.89 {
                    return [22, 8, 42, (235.0 * a_scale) as u8];
                }
                let notch =
                    (((ang - rot * 0.5) * 12.0 / core::f64::consts::TAU).rem_euclid(1.0)) < 0.72;
                return if notch {
                    [236, 128, 255, (242.0 * a_scale) as u8]
                } else {
                    [114, 42, 184, (195.0 * a_scale) as u8]
                };
            }

            // Inner ring at `rn ≈ 0.68`.
            if (rn - 0.68).abs() < 0.048 {
                if (rn - 0.68).abs() > 0.028 {
                    return [20, 7, 38, (215.0 * a_scale) as u8];
                }
                return [136, 242, 255, (238.0 * a_scale) as u8];
            }

            // Crisp rotating 6-pointed hexagram star (two overlapping equilateral triangles!).
            if rn <= 0.86 {
                let mut on_star = false;
                let mut on_outline = false;
                for offset in [0.0f64, core::f64::consts::FRAC_PI_3] {
                    let a_rel = ((ang - rot + offset).rem_euclid(core::f64::consts::TAU / 3.0))
                        - core::f64::consts::FRAC_PI_3;
                    let tri_r = 0.42 / a_rel.cos().max(0.35);
                    let d_edge = (rn - tri_r).abs();
                    if d_edge < 0.036 {
                        on_star = true;
                    } else if d_edge < 0.068 {
                        on_outline = true;
                    }
                }
                if on_star {
                    return [255, 224, 255, (246.0 * a_scale) as u8];
                }
                if on_outline {
                    return [24, 8, 44, (220.0 * a_scale) as u8];
                }
            }

            // Bayer-dithered violet floor radiance inside the arcane seal.
            let cut = ((1.0 - rn * 0.75) * 9.5 * a_scale) as i32;
            if cut > bayer {
                [168, 56, 232, (112.0 * a_scale) as u8]
            } else {
                [0, 0, 0, 0]
            }
        });

        blit_floor_sprite(
            p,
            cam,
            view,
            [fixed(boss.x), Fixed::from_int(2), fixed(boss.y)],
            Fixed::from_f32((r_w * 0.46) as f32),
            pad_squash,
            (tf * 210.0) as u8,
            |p, dst, opa| with_pixel_fx(FX_VORTEX_BASE + vf, |tex| p.blit_alpha(dst, tex, opa)),
        );
    }
}

/// World-locked pixel laser-lane dashes with glowing diamond wave fronts for ClockPattern enemies.
pub(super) fn paint_clock_warnings(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &Sim,
    clock_ms: u64,
) {
    use crate::data::ClockPattern;
    let tick = (clock_ms / 48) as i32;
    for e in &sim.enemies {
        if !sim.tower.live_at(e.x, e.y) {
            continue;
        }
        let Some(pattern) = e.clock_warning() else {
            continue;
        };
        let prog = (Fixed::ONE - e.attack_cd / ClockPattern::WARNING)
            .clamp(Fixed::ZERO, Fixed::ONE)
            .to_f32() as f64;
        let (body, hot, dark) = match pattern {
            ClockPattern::Cross => ([255, 168, 58], [255, 246, 194], [32, 12, 20]),
            ClockPattern::Skew => ([255, 92, 168], [255, 224, 248], [32, 10, 30]),
        };
        let x0 = f64::from(e.x.to_f32());
        let y0 = f64::from(e.y.to_f32());
        let start_u = f64::from(e.radius.to_f32()) + 4.0;
        let hw = 6.5;
        for dir in pattern.directions() {
            let reach = f64::from(sim.clock_reach(e, dir, pattern).to_f32());
            if reach <= start_u + 8.0 {
                continue;
            }
            let ux = f64::from(dir[0].to_f32());
            let uy = f64::from(dir[1].to_f32());
            let nx = -uy;
            let ny = ux;
            let pt = |u: f64, v: f64| -> [Fixed; 3] {
                [
                    Fixed::from_f32((x0 + ux * u + nx * v) as f32),
                    Fixed::from_int(2),
                    Fixed::from_f32((y0 + uy * u + ny * v) as f32),
                ]
            };
            let quad = [
                pt(start_u, hw),
                pt(start_u, -hw),
                pt(reach + 4.0, -hw),
                pt(reach + 4.0, hw),
            ];
            let front_u = start_u + (reach - start_u) * prog;
            let dash_len = 8.5 + prog * 9.0;
            shade_floor_quad(p, cam, view, sim, quad, 2.0, |wx, wz| {
                let dx = wx - x0;
                let dz = wz - y0;
                let u = dx * ux + dz * uy;
                let v = (dx * nx + dz * ny).abs();
                if u < start_u || u > reach || v > hw {
                    return [0, 0, 0, 0];
                }
                let tu = (u * TEX_PER_WORLD).floor() as i32;
                let tv = (v * TEX_PER_WORLD).floor() as i32;
                let cell = (u - start_u).rem_euclid(36.0);
                let in_dash = cell <= dash_len;
                let near_front = (u - front_u).abs() < 12.0;
                if !in_dash && !near_front {
                    return [0, 0, 0, 0];
                }
                let av_t = v * TEX_PER_WORLD;
                let max_t = if near_front { 3.2 } else { 2.4 };
                if av_t > max_t {
                    return [0, 0, 0, 0];
                }
                let a = (182.0 + prog * 70.0).clamp(160.0, 252.0) as u8;
                if av_t > max_t - 1.0 || (in_dash && (cell < 1.6 || cell > dash_len - 1.6)) {
                    return [dark[0], dark[1], dark[2], a];
                }
                if near_front || ((tu + tv + tick) & 7) == 0 {
                    return [hot[0], hot[1], hot[2], a];
                }
                [body[0], body[1], body[2], a]
            });
        }
    }
}

/// World-locked segmented crimson-gold countdown seal for `HazardKind::Intercept`.
pub(super) fn paint_intercept_ring(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &Sim,
    h: &Hazard,
    clock_ms: u64,
) {
    let cx = f64::from(h.x.to_f32());
    let cz = f64::from(h.y.to_f32());
    let r_w = f64::from(h.radius.to_f32()).max(14.0);
    let r_t = (r_w * TEX_PER_WORLD).max(8.0);
    let inv_r_t = 1.0 / r_t;
    let left = (h.delay.clamp(Fixed::ZERO, h.total.max(Fixed::ZERO))
        / h.total.max(Fixed::from_bits(1)))
    .to_f32() as f64;
    let prog = 1.0 - left;
    let spin = (clock_ms as f64) * 0.003;

    shade_floor_disc(p, cam, view, sim, cx, cz, r_w + 8.0, 2.0, |wx, wz| {
        let tx = ((wx - cx) * TEX_PER_WORLD).floor() as i32;
        let tz = ((wz - cz) * TEX_PER_WORLD).floor() as i32;
        let sx = f64::from(tx) + 0.5;
        let sz = f64::from(tz) + 0.5;
        let dist = (sx * sx + sz * sz).sqrt();
        let rn = dist * inv_r_t;
        if rn > 1.14 {
            return [0, 0, 0, 0];
        }
        let bayer = bayer_at(tx, tz);
        let ang = sz.atan2(sx);

        if rn > 1.0 {
            let d = (rn - 1.0) / 0.14;
            return if (((1.0 - d) * 11.0) as i32) > bayer {
                [32, 9, 20, 155]
            } else {
                [0, 0, 0, 0]
            };
        }

        // Crisp dark-outlined 16-segment countdown outer ring (gold remaining -> hot red elapsed).
        if rn > 0.85 {
            if rn > 0.96 || rn < 0.89 {
                return [38, 10, 22, 248];
            }
            let frac = ((ang + core::f64::consts::FRAC_PI_2).rem_euclid(core::f64::consts::TAU))
                / core::f64::consts::TAU;
            let seg = (frac * 16.0).fract() < 0.84;
            if !seg {
                return [38, 10, 22, 225];
            }
            return if frac <= left {
                [255, 232, 138, 250]
            } else {
                [255, 74, 58, 246]
            };
        }

        // Converging inward lock ring at `rn == left`.
        let lock_d = (rn - left.max(0.18)).abs();
        if lock_d < 0.075 {
            return if lock_d < 0.035 {
                [255, 248, 204, 244]
            } else {
                [255, 136, 56, 218]
            };
        }

        // 4 rotating pixel target ticks + bullseye crosshair.
        let q_step = core::f64::consts::FRAC_PI_2;
        let local_a = (ang - spin).rem_euclid(q_step) - q_step * 0.5;
        if (rn - 0.56).abs() < 0.12 && (local_a * dist).abs() < 1.5 {
            return [255, 236, 158, 238];
        }
        if (sx.abs() < 0.95 && sz.abs() < 4.5) || (sz.abs() < 0.95 && sx.abs() < 4.5) {
            return [255, 242, 186, 236];
        }

        // Bayer-dithered danger heat interior.
        let cut = (3.5 + prog * 7.5) as i32;
        if cut > bayer {
            [224, 46, 54, 112]
        } else {
            [72, 14, 28, 44]
        }
    });
}

/// World-locked tracking counter seal + jagged crackling pixel tether for `following_stamp`.
#[allow(clippy::too_many_arguments)]
pub(super) fn paint_following_stamp(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &Sim,
    caster: &Enemy,
    note: &crate::sim::BossNode,
    clock_ms: u64,
) {
    let (px, py) = (sim.player.x, sim.player.y);
    let r = crate::sim::counter::RADIUS;
    let coupled = crate::sim::dist(px, py, note.x, note.y) <= r + note.radius;
    let (rim, fill, dark) = if coupled {
        ([116, 255, 188], [38, 198, 136], [12, 34, 26])
    } else {
        ([255, 204, 72], [224, 128, 42], [32, 14, 18])
    };
    let frac_left = (note.timer / crate::sim::counter::FOLLOW)
        .clamp(Fixed::ZERO, Fixed::ONE)
        .to_f32() as f64;

    // 1. Jagged dark-outlined pixel plasma tether from caster -> player.
    let x0 = f64::from(caster.x.to_f32());
    let y0 = f64::from(caster.y.to_f32());
    let x1 = f64::from(px.to_f32());
    let y1 = f64::from(py.to_f32());
    let dx = x1 - x0;
    let dy = y1 - y0;
    let dist = (dx * dx + dy * dy).sqrt();
    if dist > 16.0 {
        let nx = -dy / dist;
        let ny = dx / dist;
        let tick = (clock_ms / 54) as i32;
        let segs = ((dist / 32.0) as i32).clamp(4, 10);
        let mut prev: Option<Point> = None;
        for s in 0..=segs {
            let t = f64::from(s) / f64::from(segs);
            let env = (t * (1.0 - t) * 4.0).clamp(0.0, 1.0);
            let jit = if s == 0 || s == segs {
                0.0
            } else {
                ((f64::from(hash2(s * 19 + tick * 23, caster.uid as i32) & 255) / 255.0) - 0.5)
                    * 24.0
                    * env
            };
            let wpt = [
                Fixed::from_f32((x0 + dx * t + nx * jit) as f32),
                Fixed::from_f32((12.0 * (1.0 - t) + 2.0 * t) as f32),
                Fixed::from_f32((y0 + dy * t + ny * jit) as f32),
            ];
            let cur = project(cam, view, wpt);
            if let (Some(a), Some(b)) = (prev, cur) {
                p.line(
                    a,
                    b,
                    Color::rgba(dark[0], dark[1], dark[2], 210),
                    Fixed::from_int(6),
                );
                p.line(
                    a,
                    b,
                    Color::rgba(rim[0], rim[1], rim[2], 242),
                    Fixed::from_int(2),
                );
            }
            prev = cur;
        }
    }

    // 2. World-locked tracking ring around player closing clockwise until lock!
    paint_zone_pad(
        p,
        cam,
        view,
        sim,
        px,
        py,
        r,
        rim,
        fill,
        dark,
        Some(1.0 - frac_left),
        false,
        clock_ms,
    );

    // 3. Coupled target highlight ring around the GoldStickyNote!
    if coupled {
        paint_zone_pad(
            p,
            cam,
            view,
            sim,
            note.x,
            note.y,
            note.radius + Fixed::from_int(10),
            [116, 255, 188],
            [42, 206, 146],
            [12, 34, 26],
            Some(1.0),
            true,
            clock_ms,
        );
    }
}

/// World-locked 8-petal dark-outlined golden pixel Zen Capybara Lotus Mandala (`SlackHeal`).
pub(super) fn paint_zen_lotus(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &Sim,
    px: Fixed,
    py: Fixed,
    clock_ms: u64,
) {
    let cx = f64::from(px.to_f32());
    let cz = f64::from(py.to_f32());
    let r_w = 70.0;
    let r_t = r_w * TEX_PER_WORLD;
    let inv_r_t = 1.0 / r_t;
    let spin = (clock_ms as f64) * 0.0018;

    shade_floor_disc(p, cam, view, sim, cx, cz, r_w + 8.0, 2.0, |wx, wz| {
        let tx = ((wx - cx) * TEX_PER_WORLD).floor() as i32;
        let tz = ((wz - cz) * TEX_PER_WORLD).floor() as i32;
        let sx = f64::from(tx) + 0.5;
        let sz = f64::from(tz) + 0.5;
        let dist = (sx * sx + sz * sz).sqrt();
        let rn = dist * inv_r_t;
        if rn > 1.12 {
            return [0, 0, 0, 0];
        }
        let bayer = bayer_at(tx, tz);
        let ang = sz.atan2(sx);

        // 8-petal scalloped lotus contour (`0.76..1.00`)!
        let lobe = (4.0 * (ang - spin)).cos().abs();
        let petal_r = 0.72 + 0.28 * lobe;
        if rn > petal_r {
            let d = (rn - petal_r) / 0.14;
            return if d < 1.0 && (((1.0 - d) * 9.0) as i32) > bayer {
                [38, 20, 12, 128]
            } else {
                [0, 0, 0, 0]
            };
        }
        let edge = petal_r - rn;
        if edge < 0.045 {
            return [38, 18, 12, 232];
        }
        if edge < 0.115 {
            return if lobe > 0.72 {
                [255, 250, 198, 244]
            } else {
                [255, 212, 78, 236]
            };
        }
        // Inner counter-rotating 8-petal golden ring (`0.42..0.60`).
        let inner_lobe = (4.0 * (ang + spin * 1.3 + core::f64::consts::FRAC_PI_8))
            .cos()
            .abs();
        let inner_r = 0.42 + 0.16 * inner_lobe;
        let id = (rn - inner_r).abs();
        if id < 0.04 {
            return [255, 242, 168, 224];
        }
        if id < 0.065 {
            return [54, 28, 14, 192];
        }
        let cut = ((1.0 - rn * 0.65) * 9.0) as i32;
        if cut > bayer {
            [255, 194, 58, 78]
        } else {
            [0, 0, 0, 0]
        }
    });
}

/// World-locked player feet auras (`RollbackShield`, `Resign`, `RootMode`, `Tainted`, `Debt >= 100`).
pub(super) fn paint_player_auras(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &Sim,
    clock_ms: u64,
) {
    let px = sim.player.x;
    let py = sim.player.y;
    if sim.active.rollback_shield_timer > Fixed::ZERO {
        paint_zone_pad(
            p,
            cam,
            view,
            sim,
            px,
            py,
            Fixed::from_int(92),
            [102, 234, 255],
            [52, 162, 238],
            [12, 26, 44],
            None,
            false,
            clock_ms,
        );
    }
    if sim.has_transformation(crate::data::TransformTag::SlackHeal)
        && sim.player.vx == Fixed::ZERO
        && sim.player.vy == Fixed::ZERO
    {
        paint_zen_lotus(p, cam, view, sim, px, py, clock_ms);
    }
    if sim.resign_active() {
        paint_zone_pad(
            p,
            cam,
            view,
            sim,
            px,
            py,
            Fixed::from_int(32),
            [142, 236, 255],
            [92, 172, 248],
            [14, 24, 46],
            None,
            true,
            clock_ms,
        );
    }
    if sim.active.root_mode_timer > Fixed::ZERO {
        paint_zone_pad(
            p,
            cam,
            view,
            sim,
            px,
            py,
            Fixed::from_int(44),
            [255, 96, 136],
            [212, 42, 86],
            [32, 10, 22],
            None,
            false,
            clock_ms,
        );
    }
    // TheBurnout arena overheat warning halo around player feet (`>= 60%` slow,
    // pulsing crimson alarm `>= 85%` when outside an Iced Americano CoolZone).
    if sim.boss_arena.heat_pct >= Fixed::from_int(60) && !sim.boss_arena.player_in_cool_zone {
        let crit = sim.boss_arena.heat_pct >= Fixed::from_int(85);
        let flash = if crit {
            ((clock_ms / 90) & 1) == 0
        } else {
            ((clock_ms / 180) & 1) == 0
        };
        let cx = f64::from(px.to_f32());
        let cz = f64::from(py.to_f32());
        let r_w = if crit { 34.0 } else { 29.0 };
        let inv_r_t = 1.0 / (r_w * TEX_PER_WORLD);
        let spin = (clock_ms as f64) * if crit { 0.0055 } else { 0.0032 };
        let (hi, lo) = if crit && flash {
            ([255, 224, 142, 244], [255, 58, 38, 220])
        } else if crit {
            ([255, 112, 54, 238], [214, 34, 32, 196])
        } else {
            ([255, 186, 74, 214], [238, 92, 36, 168])
        };
        shade_floor_disc(p, cam, view, sim, cx, cz, r_w + 5.0, 2.0, |wx, wz| {
            let tx = ((wx - cx) * TEX_PER_WORLD).floor() as i32;
            let tz = ((wz - cz) * TEX_PER_WORLD).floor() as i32;
            let sx = f64::from(tx) + 0.5;
            let sz = f64::from(tz) + 0.5;
            let rn = (sx * sx + sz * sz).sqrt() * inv_r_t;
            if !(0.76..=1.10).contains(&rn) {
                return [0, 0, 0, 0];
            }
            let ang = sz.atan2(sx);
            let seg = (((ang + spin) * 6.0 / core::f64::consts::TAU).rem_euclid(1.0)) < 0.66;
            if !seg {
                return [0, 0, 0, 0];
            }
            if rn > 1.01 || rn < 0.82 {
                [38, 12, 10, 222]
            } else if rn > 0.91 {
                hi
            } else {
                let bayer = bayer_at(tx, tz);
                if bayer < 10 { lo } else { [0, 0, 0, 0] }
            }
        });
    }
    if sim.tainted {
        let cx = f64::from(px.to_f32());
        let cz = f64::from(py.to_f32());
        let r_w = 26.0;
        let inv_r_t = 1.0 / (r_w * TEX_PER_WORLD);
        let spin = (clock_ms as f64) * 0.0028;
        shade_floor_disc(p, cam, view, sim, cx, cz, r_w + 5.0, 2.0, |wx, wz| {
            let tx = ((wx - cx) * TEX_PER_WORLD).floor() as i32;
            let tz = ((wz - cz) * TEX_PER_WORLD).floor() as i32;
            let sx = f64::from(tx) + 0.5;
            let sz = f64::from(tz) + 0.5;
            let rn = (sx * sx + sz * sz).sqrt() * inv_r_t;
            if !(0.76..=1.10).contains(&rn) {
                return [0, 0, 0, 0];
            }
            let ang = sz.atan2(sx);
            let seg = (((ang - spin) * 3.0 / core::f64::consts::TAU).rem_euclid(1.0)) < 0.72;
            if !seg {
                return [0, 0, 0, 0];
            }
            if rn > 1.02 || rn < 0.84 {
                return [24, 8, 38, 224];
            }
            [236, 74, 212, 228]
        });
    }
    if sim.debt.pct >= 100 {
        let cx = f64::from(px.to_f32());
        let cz = f64::from(py.to_f32());
        let r_w = 34.0;
        let inv_r_t = 1.0 / (r_w * TEX_PER_WORLD);
        let tick = (clock_ms / 44) as i32;
        shade_floor_disc(p, cam, view, sim, cx, cz, r_w + 6.0, 2.0, |wx, wz| {
            let tx = ((wx - cx) * TEX_PER_WORLD).floor() as i32;
            let tz = ((wz - cz) * TEX_PER_WORLD).floor() as i32;
            let jitter = if ((tz + tick) & 3) == 0 {
                if ((tz + tick) & 4) == 0 { 2.0 } else { -2.0 }
            } else {
                0.0
            };
            let sx = f64::from(tx) + 0.5 + jitter;
            let sz = f64::from(tz) + 0.5;
            let rn = (sx * sx + sz * sz).sqrt() * inv_r_t;
            if !(0.80..=1.08).contains(&rn) {
                return [0, 0, 0, 0];
            }
            if rn > 1.02 || rn < 0.86 {
                return [28, 8, 22, 218];
            }
            if ((tx + tz + tick) & 2) == 0 {
                [255, 58, 102, 232]
            } else {
                [226, 62, 255, 222]
            }
        });
    }
}

/// World-locked Bayer-dithered pixel shockwave band for `rings_ground` (`kind == 5`
/// cinematics/transformations & large `kind == 0` waves).
#[allow(clippy::too_many_arguments)]
pub(super) fn paint_shock_band(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &Sim,
    cx_f: Fixed,
    cz_f: Fixed,
    world_r: Fixed,
    color: Color,
    t_f: Fixed,
) {
    let cx = f64::from(cx_f.to_f32());
    let cz = f64::from(cz_f.to_f32());
    let r_w = f64::from(world_r.to_f32()).max(14.0);
    let r_t = (r_w * TEX_PER_WORLD).max(8.0);
    let inv_r_t = 1.0 / r_t;
    let tf = f64::from(t_f.to_f32()).clamp(0.0, 1.0);
    let band_in = (1.0 - (10.0 / r_t).clamp(0.14, 0.34)).max(0.45);
    let rgb = [color.r, color.g, color.b];
    let dark = [
        (u16::from(color.r) * 18 / 100) as u8,
        (u16::from(color.g) * 14 / 100) as u8,
        (u16::from(color.b) * 24 / 100).max(16) as u8,
    ];
    let hot = [
        color.r.saturating_add(72),
        color.g.saturating_add(72),
        color.b.saturating_add(72),
    ];

    shade_floor_disc(p, cam, view, sim, cx, cz, r_w + 6.0, 2.0, |wx, wz| {
        let tx = ((wx - cx) * TEX_PER_WORLD).floor() as i32;
        let tz = ((wz - cz) * TEX_PER_WORLD).floor() as i32;
        let sx = f64::from(tx) + 0.5;
        let sz = f64::from(tz) + 0.5;
        let rn = (sx * sx + sz * sz).sqrt() * inv_r_t;
        if rn > 1.05 || rn < band_in {
            return [0, 0, 0, 0];
        }
        let bayer = bayer_at(tx, tz);
        if rn > 0.99 {
            return [dark[0], dark[1], dark[2], (220.0 * tf) as u8];
        }
        if rn > 0.91 {
            return [hot[0], hot[1], hot[2], (248.0 * tf) as u8];
        }
        let trail = ((rn - band_in) / (0.91 - band_in).max(0.05)).clamp(0.0, 1.0);
        let cut = (trail * 15.0) as i32;
        if cut > bayer {
            [rgb[0], rgb[1], rgb[2], (212.0 * tf) as u8]
        } else {
            [0, 0, 0, 0]
        }
    });
}
