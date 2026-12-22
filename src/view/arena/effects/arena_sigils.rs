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

/// World-locked translucent emerald shield sanctuary pad beneath an `ApprovalZone` dome:
/// hexagonal emerald energy lattice, crisp segmented mint-emerald emitter rim, and soft
/// inner sanctuary glow (zero text; visually opposite to toxic dark-purple hazards).
#[allow(clippy::too_many_arguments)]
pub(super) fn paint_approval_dome_pad(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &Sim,
    cx_f: Fixed,
    cz_f: Fixed,
    radius_f: Fixed,
    clock_ms: u64,
) {
    let cx = f64::from(cx_f.to_f32());
    let cz = f64::from(cz_f.to_f32());
    let r_w = f64::from(radius_f.to_f32()).max(18.0);
    let r_t = (r_w * TEX_PER_WORLD).max(10.0);
    let inv_r_t = 1.0 / r_t;
    let spin = (clock_ms as f64) * 0.0018;
    let flash_t = (sim.boss_arena.approval_block_flash / Fixed::from_ratio(7, 20))
        .clamp(Fixed::ZERO, Fixed::ONE)
        .to_f32() as f64;
    let hero_inside =
        sim.player.alive && crate::sim::dist(sim.player.x, sim.player.y, cx_f, cz_f) <= radius_f;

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
            return if (((1.0 - d) * 10.0) as i32) > bayer {
                [10, 32, 22, 142]
            } else {
                [0, 0, 0, 0]
            };
        }

        // Luminous 6-segment hexagonal-notched emerald-mint outer emitter ring.
        if rn > 0.87 {
            if rn > 0.96 || rn < 0.90 {
                return [10, 34, 24, 242];
            }
            let seg = (((ang + spin * 0.45) * 6.0 / core::f64::consts::TAU).rem_euclid(1.0)) < 0.86;
            if flash_t > 0.25 {
                return [218, 255, 236, 250];
            }
            return if seg {
                if hero_inside {
                    [146, 255, 198, 248]
                } else {
                    [96, 248, 162, 244]
                }
            } else {
                [26, 98, 66, 200]
            };
        }

        // Crisp inner hexagonal perimeter band at `rn ≈ 0.78`.
        let ha = (ang - spin * 0.25).rem_euclid(core::f64::consts::FRAC_PI_3)
            - core::f64::consts::FRAC_PI_6;
        let hex_r = 0.74 / ha.cos().max(0.84);
        if (rn - hex_r).abs() < 0.032 {
            return if flash_t > 0.2 || hero_inside {
                [198, 255, 226, 228]
            } else {
                [112, 246, 174, 196]
            };
        }

        // World-locked emerald hexagonal honeycomb energy lattice inside the dome base.
        let hx = sx * 0.11;
        let hz = sz * 0.127;
        let gx = (hx - hz * 0.5).fract().abs();
        let gy = hz.fract().abs();
        let gz = (hx + hz * 0.5).fract().abs();
        let hex_edge = gx < 0.08 || gx > 0.92 || gy < 0.08 || gy > 0.92 || gz < 0.08 || gz > 0.92;
        if hex_edge && bayer < 11 {
            let a = (92.0 + flash_t * 110.0 + if hero_inside { 32.0 } else { 0.0 }) as u8;
            return [122, 252, 184, a];
        }

        // Soft emerald sanctuary radial underglow.
        let boost = (if hero_inside { 2.4 } else { 0.0 }) + flash_t * 5.0;
        let cut = (3.5 + (1.0 - rn) * 4.5 + boost) as i32;
        if cut > bayer {
            let a = (74.0 + flash_t * 88.0 + if hero_inside { 22.0 } else { 0.0 }).min(210.0) as u8;
            [42, 206, 126, a]
        } else {
            [12, 46, 30, 34]
        }
    });
}

/// 3D translucent emerald energy shield dome rising above an `ApprovalZone`:
/// 4 curved semi-dome meridian ribs (`y = 2..46u`), 2 translucent latitude energy bands,
/// gentle rising emerald motes, a crisp geometric pixel-art shield crest floating at
/// center (ZERO text!), and an expanding emerald block-ripple when absorbing Boss hits!
pub(super) fn paint_approval_dome_airborne(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &Sim,
    node: &crate::sim::BossNode,
    clock_ms: u64,
) {
    let r_w = node.radius.max(Fixed::from_int(28));
    let dome_h = (r_w * Fixed::from_ratio(62, 100)).clamp(Fixed::from_int(38), Fixed::from_int(48));
    let flash_t = (sim.boss_arena.approval_block_flash / Fixed::from_ratio(7, 20))
        .clamp(Fixed::ZERO, Fixed::ONE);
    let hero_inside = sim.player.alive
        && crate::sim::dist(sim.player.x, sim.player.y, node.x, node.y) <= node.radius;
    let spin_deg = ((clock_ms / 42) % 360) as i32;
    let boost_a = (flash_t * Fixed::from_int(82)).to_int() + if hero_inside { 24 } else { 0 };

    // 1. Two translucent horizontal latitude rings curving around the upper dome shell.
    let lat_outer = Color::rgba(62, 236, 148, (88 + boost_a).clamp(60, 210) as u8);
    let lat_core = Color::rgba(168, 255, 212, (148 + boost_a).clamp(110, 245) as u8);
    for &(h_pct, r_pct, dir_sign) in &[(42i32, 90i32, 1i32), (76i32, 62i32, -1i32)] {
        let wy = Fixed::from_int(2) + dome_h * Fixed::from_ratio(h_pct, 100);
        let lr = r_w * Fixed::from_ratio(r_pct, 100);
        let mut prev: Option<([Fixed; 3], Point)> = None;
        let mut first: Option<([Fixed; 3], Point)> = None;
        for seg in 0..=12i32 {
            let deg = (seg * 30 + spin_deg * dir_sign).rem_euclid(360);
            let a = Fixed::from_int(deg);
            let wpt = [
                fixed(node.x) + Fixed::cos_deg(a) * lr,
                wy,
                fixed(node.y) + Fixed::sin_deg(a) * lr,
            ];
            let cur = project(cam, view, wpt).map(|pt| (wpt, pt));
            if seg == 0 {
                first = cur;
            }
            if let (Some((w0, p0)), Some((w1, p1))) = (prev, cur) {
                p.with_segment_depth(cam, view, w0, w1, Fixed::from_int(-2), |p| {
                    p.line(p0, p1, lat_outer, Fixed::from_int(4));
                    p.line(p0, p1, lat_core, Fixed::from_int(2));
                });
            }
            prev = cur;
        }
        if let (Some((w0, p0)), Some((w1, p1))) = (prev, first) {
            p.with_segment_depth(cam, view, w0, w1, Fixed::from_int(-2), |p| {
                p.line(p0, p1, lat_outer, Fixed::from_int(4));
                p.line(p0, p1, lat_core, Fixed::from_int(2));
            });
        }
    }

    // 2. Four 3D arched dome ribs rising vertically from rim (y=2) over zenith (y=dome_h).
    let rib_glow = Color::rgba(52, 228, 142, (82 + boost_a).clamp(58, 205) as u8);
    let rib_core = Color::rgba(156, 255, 206, (164 + boost_a).clamp(120, 248) as u8);
    let rib_hot = Color::rgba(232, 255, 244, (128 + boost_a).clamp(90, 248) as u8);
    for arch in 0..4i32 {
        let az = Fixed::from_int((arch * 45 + spin_deg / 2) % 360);
        let ca = Fixed::cos_deg(az);
        let sa = Fixed::sin_deg(az);
        let mut prev: Option<([Fixed; 3], Point)> = None;
        for step in 0..=8i32 {
            // `elev` sweeps 0° -> 180° across the semi-dome arch.
            let elev = Fixed::from_int(step * 22 + if step == 8 { 4 } else { 0 });
            let horiz = Fixed::cos_deg(elev) * r_w;
            let wy = Fixed::from_int(2) + Fixed::sin_deg(elev) * dome_h;
            let wpt = [fixed(node.x) + ca * horiz, wy, fixed(node.y) + sa * horiz];
            let cur = project(cam, view, wpt).map(|pt| (wpt, pt));
            if let (Some((w0, p0)), Some((w1, p1))) = (prev, cur) {
                p.with_segment_depth(cam, view, w0, w1, Fixed::from_int(-2), |p| {
                    p.line(p0, p1, rib_glow, Fixed::from_int(4));
                    p.line(p0, p1, rib_core, Fixed::from_int(2));
                    if (step == 3 || step == 4) && (hero_inside || flash_t > Fixed::ZERO) {
                        p.line(p0, p1, rib_hot, Fixed::ONE);
                    }
                });
            }
            prev = cur;
        }
    }

    // 3. Soft emerald crown glint at the dome apex.
    let apex_w = [fixed(node.x), dome_h + Fixed::from_int(2), fixed(node.y)];
    if let Some(apex) = project(cam, view, apex_w)
        && on_screen(view, apex)
    {
        let ax = apex.x.to_int() & !1;
        let ay = apex.y.to_int() & !1;
        let a_col = Color::rgba(218, 255, 236, (176 + boost_a / 2).clamp(140, 250) as u8);
        p.with_world_depth(cam, apex_w, Fixed::from_int(-2), |p| {
            p.fill(
                Rect::new(
                    Fixed::from_int(ax - 4),
                    Fixed::from_int(ay),
                    Fixed::from_int(10),
                    Fixed::from_int(2),
                ),
                a_col,
                Fixed::ZERO,
            );
            p.fill(
                Rect::new(
                    Fixed::from_int(ax),
                    Fixed::from_int(ay - 4),
                    Fixed::from_int(2),
                    Fixed::from_int(10),
                ),
                a_col,
                Fixed::ZERO,
            );
        });
    }

    // 4. Six gentle rising emerald energy motes drifting up the dome surface.
    let seed = ((node.x.to_int().wrapping_mul(19)) ^ (node.y.to_int().wrapping_mul(37))) as u64;
    for k in 0..6u64 {
        let phase = ((clock_ms / 22 + seed + k * 17) % 84) as i32;
        let frac = Fixed::from_ratio(phase, 84);
        let elev = Fixed::from_int(8 + phase * 76 / 84);
        let az = Fixed::from_int((spin_deg + (k as i32) * 60 + phase * 2) % 360);
        let horiz = Fixed::cos_deg(elev) * r_w * Fixed::from_ratio(94, 100);
        let wy = Fixed::from_int(4) + Fixed::sin_deg(elev) * dome_h;
        let mw = [
            fixed(node.x) + Fixed::cos_deg(az) * horiz,
            wy,
            fixed(node.y) + Fixed::sin_deg(az) * horiz,
        ];
        if let Some(mp) = project(cam, view, mw) {
            let fade = (Fixed::ONE - (frac - Fixed::HALF).abs() * 2).clamp(Fixed::ZERO, Fixed::ONE);
            let a = (fade * Fixed::from_int(215)).to_int().clamp(40, 235) as u8;
            let mx = mp.x.to_int() & !1;
            let my = mp.y.to_int() & !1;
            p.with_world_depth(cam, mw, Fixed::from_int(-2), |p| {
                p.fill(
                    Rect::new(
                        Fixed::from_int(mx),
                        Fixed::from_int(my),
                        Fixed::from_int(2),
                        Fixed::from_int(if (k & 1) == 0 { 4 } else { 2 }),
                    ),
                    Color::rgba(176, 255, 214, a),
                    Fixed::ZERO,
                );
            });
        }
    }

    // 5. Crisp geometric pixel-art emerald shield crest floating softly in dome center (ZERO text!).
    let bob = Fixed::sin_deg(Fixed::from_int(((clock_ms / 10) % 360) as i32)) * Fixed::from_int(3);
    let crest_w = [fixed(node.x), Fixed::from_int(22) + bob, fixed(node.y)];
    if let Some(sc) = project(cam, view, crest_w)
        && on_screen(view, sc)
    {
        const SHIELD_CREST: &[&[u8]] = &[
            b"..kkkkkk..",
            b".khhhllsk.",
            b"khhllllssk",
            b"khllwwllsk",
            b"khlwwwwlsk",
            b"khllwwllsk",
            b".kllllssk.",
            b".klllsssk.",
            b"..kllssk..",
            b"...kssk...",
            b"....kk....",
        ];
        let step = 2i32;
        let cx = sc.x.to_int() & !1;
        let cy = sc.y.to_int() & !1;
        let x0 = cx - 10;
        let y0 = cy - 10;
        let crest_a = if hero_inside || flash_t > Fixed::ZERO {
            242u8
        } else {
            208u8
        };
        p.with_world_depth(cam, crest_w, Fixed::from_int(-4), |p| {
            for (ry, row) in SHIELD_CREST.iter().enumerate() {
                let mut i = 0usize;
                while i < row.len() {
                    let ch = row[i];
                    if ch == b'.' {
                        i += 1;
                        continue;
                    }
                    let start = i;
                    while i < row.len() && row[i] == ch {
                        i += 1;
                    }
                    let col = match ch {
                        b'k' => Color::rgba(8, 28, 20, crest_a),
                        b'h' => Color::rgba(182, 255, 216, crest_a),
                        b'l' => Color::rgba(76, 242, 154, crest_a),
                        b's' => Color::rgba(32, 174, 108, crest_a),
                        b'w' => Color::rgba(236, 255, 246, 248),
                        _ => continue,
                    };
                    p.fill(
                        Rect::new(
                            Fixed::from_int(x0 + start as i32 * step),
                            Fixed::from_int(y0 + ry as i32 * step),
                            Fixed::from_int((i - start) as i32 * step),
                            Fixed::from_int(step),
                        ),
                        col,
                        Fixed::ZERO,
                    );
                }
            }
        });
    }

    // 6. Expanding emerald block-ripple wave pulsing across the dome rim when absorbing a hit!
    if flash_t > Fixed::ZERO {
        let prog = Fixed::ONE - flash_t;
        let rip_r = r_w * (Fixed::from_ratio(86, 100) + prog * Fixed::from_ratio(34, 100));
        let rip_y = Fixed::from_int(6) + prog * Fixed::from_int(26);
        let alpha = (flash_t * Fixed::from_int(248)).to_int().clamp(24, 248) as u8;
        let col = Color::rgba(162, 255, 210, alpha);
        let mut prev: Option<([Fixed; 3], Point)> = None;
        let mut first: Option<([Fixed; 3], Point)> = None;
        for seg in 0..=16i32 {
            let a = Fixed::from_int((seg * 22 + spin_deg) % 360);
            let wpt = [
                fixed(node.x) + Fixed::cos_deg(a) * rip_r,
                rip_y,
                fixed(node.y) + Fixed::sin_deg(a) * rip_r,
            ];
            let cur = project(cam, view, wpt).map(|pt| (wpt, pt));
            if seg == 0 {
                first = cur;
            }
            if let (Some((w0, p0)), Some((w1, p1))) = (prev, cur) {
                p.with_segment_depth(cam, view, w0, w1, Fixed::from_int(-2), |p| {
                    p.line(p0, p1, col, Fixed::from_int(4));
                    p.line(
                        p0,
                        p1,
                        Color::rgba(240, 255, 248, alpha),
                        Fixed::from_int(2),
                    );
                });
            }
            prev = cur;
        }
        if let (Some((w0, p0)), Some((w1, p1))) = (prev, first) {
            p.with_segment_depth(cam, view, w0, w1, Fixed::from_int(-2), |p| {
                p.line(p0, p1, col, Fixed::from_int(4));
                p.line(
                    p0,
                    p1,
                    Color::rgba(240, 255, 248, alpha),
                    Fixed::from_int(2),
                );
            });
        }
    }
}

/// World-locked sticky translucent amber/honey paper-tar floor patch (`radius = 72u`)
/// under every `ScopeCreep` `StickyNote`: overlapping ruffled sticky-note corner silhouettes,
/// curled dog-eared pale-cream paper folds, and viscous amber tar droplets (NOT a generic circle!).
#[allow(clippy::too_many_arguments)]
pub(super) fn paint_sticky_tar_patch(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &Sim,
    cx_f: Fixed,
    cz_f: Fixed,
    radius_f: Fixed,
    clock_ms: u64,
) {
    let cx = f64::from(cx_f.to_f32());
    let cz = f64::from(cz_f.to_f32());
    let r_w = f64::from(radius_f.to_f32()).max(24.0);
    let r_t = (r_w * TEX_PER_WORLD).max(12.0);
    let inv_r_t = 1.0 / r_t;
    let seed = cx_f.to_int().wrapping_mul(31) ^ cz_f.to_int().wrapping_mul(67);
    let base_rot = (f64::from(seed.rem_euclid(360))) * (core::f64::consts::PI / 180.0);
    // 3 deterministic ruffled sticky-note square plates fanned around the tar patch!
    let sheets: [(f64, f64, f64, f64); 3] = [
        (0.0, 0.0, base_rot, 0.66),
        (
            (base_rot + 0.8).cos() * 0.24,
            (base_rot + 0.8).sin() * 0.24,
            base_rot + 0.52,
            0.54,
        ),
        (
            (base_rot - 1.9).cos() * 0.28,
            (base_rot - 1.9).sin() * 0.28,
            base_rot - 0.64,
            0.50,
        ),
    ];
    let sheen_tick = (clock_ms / 140) as i32;

    shade_floor_disc(p, cam, view, sim, cx, cz, r_w + 10.0, 2.0, |wx, wz| {
        let tx = ((wx - cx) * TEX_PER_WORLD).floor() as i32;
        let tz = ((wz - cz) * TEX_PER_WORLD).floor() as i32;
        let sx = f64::from(tx) + 0.5;
        let sz = f64::from(tz) + 0.5;
        let nx = sx * inv_r_t;
        let nz = sz * inv_r_t;
        let dist = (sx * sx + sz * sz).sqrt();
        let rn = dist * inv_r_t;
        if rn > 1.14 {
            return [0, 0, 0, 0];
        }
        let bayer = bayer_at(tx, tz);
        let ang = sz.atan2(sx);

        // 1. Overlapping ruffled sticky-note paper silhouettes with dog-eared curled corners!
        for (si, &(ox, oz, rot, half)) in sheets.iter().enumerate() {
            let (sr, cr) = rot.sin_cos();
            let dx = nx - ox;
            let dz = nz - oz;
            let lx = dx * cr + dz * sr;
            let lz = -dx * sr + dz * cr;
            if lx.abs() <= half && lz.abs() <= half {
                // Curled bottom-right paper corner fold (`lx + lz > half * 1.44`).
                let fold = lx + lz - half * 1.42;
                if fold > 0.0 {
                    // Cut away the tiny tip past the fold so the note corner literally curls up!
                    if fold > half * 0.28 {
                        continue;
                    }
                    // Bright pale-cream curled underside flap + dark crease shadow!
                    return if fold < 0.045 {
                        [76, 42, 14, 232]
                    } else {
                        [255, 246, 184, 236]
                    };
                }
                let rim = lx.abs() > half - 0.055 || lz.abs() > half - 0.055;
                if rim {
                    return [82, 46, 14, 212];
                }
                // Faint horizontal lined-memo ruled stripes across the sticky note sheet.
                let ruled = (((lz + half) * 14.0).fract()) < 0.14 && si == 0;
                if ruled && bayer < 10 {
                    return [176, 114, 34, 116];
                }
                // Top adhesive glue bar slightly deeper honey-amber.
                if lz < -half * 0.58 {
                    return if bayer < 12 {
                        [232, 152, 34, 152]
                    } else {
                        [188, 112, 24, 112]
                    };
                }
                let cut = if si == 0 { 11 } else { 9 };
                if cut > bayer {
                    return if si == 0 {
                        [252, 206, 68, 128]
                    } else {
                        [242, 178, 52, 108]
                    };
                }
            }
        }

        // 2. Organic viscous amber/honey tar perimeter (`rn ≈ 0.88..1.04`) with sticky droplets!
        let lobe = 0.94
            + 0.065 * (ang * 5.0 + base_rot).sin()
            + 0.045 * (ang * 8.0 - base_rot * 1.4).cos();
        if rn > lobe {
            let out_d = rn - lobe;
            if out_d < 0.12 {
                // Viscous honey tar drip beads clinging just outside the sticky patch!
                let drip = ((ang * 7.0 + base_rot).sin() > 0.72) && out_d < 0.09;
                if drip {
                    return if out_d > 0.065 {
                        [62, 30, 10, 210]
                    } else {
                        [238, 156, 36, 182]
                    };
                }
                let edge_cut = ((1.0 - out_d / 0.12) * 8.0) as i32;
                if edge_cut > bayer {
                    return [52, 26, 10, 126];
                }
            }
            return [0, 0, 0, 0];
        }

        // Crisp ruffled sticky amber tar lip marking the exact `72u` slow boundary.
        let edge_in = lobe - rn;
        if edge_in < 0.055 {
            return [68, 34, 12, 224];
        }
        if edge_in < 0.125 {
            let glint = (hash2(tx + sheen_tick, tz) & 15) == 0;
            return if glint {
                [255, 244, 174, 232]
            } else {
                [238, 162, 38, 198]
            };
        }

        // Translucent honey-amber sticky adhesive pool wash (Bayer-dithered so floor slabs breathe).
        let bubble = (hash2(tx >> 1, tz >> 1) & 31) == 0;
        if bubble && bayer < 10 {
            return [255, 226, 118, 152];
        }
        let cut = (5.0 + (1.0 - rn) * 3.5) as i32;
        if cut > bayer {
            [218, 134, 28, 92]
        } else {
            [112, 58, 14, 38]
        }
    });
}

/// Gleaming golden P0 sticky-note floor halo with fluttering sunlit corner sparks.
#[allow(clippy::too_many_arguments)]
pub(super) fn paint_gold_sticky_pad(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &Sim,
    cx_f: Fixed,
    cz_f: Fixed,
    radius_f: Fixed,
    clock_ms: u64,
) {
    let cx = f64::from(cx_f.to_f32());
    let cz = f64::from(cz_f.to_f32());
    let r_w = f64::from(radius_f.to_f32()).max(18.0);
    let r_t = (r_w * TEX_PER_WORLD).max(10.0);
    let inv_r_t = 1.0 / r_t;
    let spin = (clock_ms as f64) * 0.0022;
    let pulse = ((clock_ms / 130) & 1) == 0;

    shade_floor_disc(p, cam, view, sim, cx, cz, r_w + 8.0, 2.0, |wx, wz| {
        let tx = ((wx - cx) * TEX_PER_WORLD).floor() as i32;
        let tz = ((wz - cz) * TEX_PER_WORLD).floor() as i32;
        let sx = f64::from(tx) + 0.5;
        let sz = f64::from(tz) + 0.5;
        let nx = sx * inv_r_t;
        let nz = sz * inv_r_t;
        let dist = (sx * sx + sz * sz).sqrt();
        let rn = dist * inv_r_t;
        if rn > 1.12 {
            return [0, 0, 0, 0];
        }
        let bayer = bayer_at(tx, tz);
        let ang = sz.atan2(sx);

        // Rotating 4-point golden sunburst flare ring signaling high-value P0 note!
        let star_r = 0.88 + 0.14 * (ang * 4.0 - spin).cos().abs();
        if rn > star_r {
            return [0, 0, 0, 0];
        }
        if rn > star_r - 0.11 {
            if rn > star_r - 0.035 {
                return [54, 30, 10, 232];
            }
            return if pulse {
                [255, 250, 198, 246]
            } else {
                [255, 214, 68, 238]
            };
        }
        // Tilted bright golden P0 note silhouette at center with curled highlight corner!
        let (sr, cr) = (0.35f64).sin_cos();
        let lx = nx * cr + nz * sr;
        let lz = -nx * sr + nz * cr;
        if lx.abs() <= 0.52 && lz.abs() <= 0.52 {
            if lx + lz > 0.72 {
                return [255, 254, 224, 248];
            }
            if lx.abs() > 0.46 || lz.abs() > 0.46 {
                return [62, 34, 10, 232];
            }
            return if bayer < 12 {
                [255, 226, 78, 178]
            } else {
                [242, 176, 42, 136]
            };
        }
        if bayer < 7 {
            [255, 212, 74, 86]
        } else {
            [0, 0, 0, 0]
        }
    });
}

/// World-locked frosted Iced Americano `CoolZone` pad: icy crystal frost spokes,
/// snowflake chevron branches, frosted cyan-white lattice sheen, and quench brighten!
#[allow(clippy::too_many_arguments)]
pub(super) fn paint_cool_zone_pad(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &Sim,
    cx_f: Fixed,
    cz_f: Fixed,
    radius_f: Fixed,
    clock_ms: u64,
) {
    let cx = f64::from(cx_f.to_f32());
    let cz = f64::from(cz_f.to_f32());
    let r_w = f64::from(radius_f.to_f32()).max(20.0);
    let r_t = (r_w * TEX_PER_WORLD).max(10.0);
    let inv_r_t = 1.0 / r_t;
    let spin = (clock_ms as f64) * -0.0014;
    let hero_inside =
        sim.player.alive && crate::sim::dist(sim.player.x, sim.player.y, cx_f, cz_f) <= radius_f;
    let quench_t = (sim.boss_arena.cool_quench_flash / Fixed::from_ratio(7, 20))
        .clamp(Fixed::ZERO, Fixed::ONE)
        .to_f32() as f64;
    let glint_tick = (clock_ms / 110) as i32;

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

        // 6-pointed crystalline frost outer contour (`rn ≈ 0.94..1.04`).
        let rel_a = ang - spin;
        let sector_a =
            rel_a.rem_euclid(core::f64::consts::FRAC_PI_3) - core::f64::consts::FRAC_PI_6;
        let spoke_t = (sector_a * dist).abs();
        let crystal_r = 0.96 + 0.055 * (rel_a * 6.0).cos();

        if rn > crystal_r {
            let d = (rn - crystal_r) / 0.12;
            return if d < 1.0 && (((1.0 - d) * 10.0) as i32) > bayer {
                [12, 32, 52, 138]
            } else {
                [0, 0, 0, 0]
            };
        }

        // Frosted crystalline ice-blue & snow-white rim band.
        if rn > crystal_r - 0.12 {
            if rn > crystal_r - 0.032 || rn < crystal_r - 0.098 {
                return [12, 30, 48, 240];
            }
            if quench_t > 0.2 || hero_inside {
                return [228, 252, 255, 248];
            }
            let seg = (((ang - spin * 0.6) * 6.0 / core::f64::consts::TAU).rem_euclid(1.0)) < 0.78;
            return if seg {
                [138, 244, 255, 244]
            } else {
                [214, 248, 255, 232]
            };
        }

        // 6 symmetric icy crystal frost spokes + crisp snowflake chevron branches!
        let on_spoke = rn > 0.14 && rn < 0.88 && spoke_t < 1.65;
        let branch1 = ((rn - 0.56) * r_t - spoke_t * 0.95).abs() < 1.35 && spoke_t < r_t * 0.24;
        let branch2 = ((rn - 0.74) * r_t - spoke_t * 0.95).abs() < 1.25 && spoke_t < r_t * 0.18;
        if on_spoke || branch1 || branch2 {
            return if spoke_t < 0.75 || quench_t > 0.2 {
                [236, 254, 255, 236]
            } else {
                [132, 242, 255, 206]
            };
        }

        // Inner frosty hexagonal crystal ring (`rn ≈ 0.36`).
        let hex_r = 0.36 / sector_a.cos().max(0.84);
        if (rn - hex_r).abs() < 0.034 {
            return [186, 248, 255, 210];
        }

        // Sparkling ice crystal motes + cool frosted cyan-blue Bayer bed.
        if (hash2(tx + glint_tick, tz ^ glint_tick) & 47) == 0 && rn < 0.86 {
            return [242, 254, 255, 230];
        }
        let boost = (if hero_inside { 2.5 } else { 0.0 }) + quench_t * 5.0;
        let cut = (4.5 + (1.0 - rn) * 4.5 + boost) as i32;
        if cut > bayer + 4 {
            [176, 242, 255, (86.0 + quench_t * 68.0).min(185.0) as u8]
        } else if cut > bayer {
            [72, 198, 246, (82.0 + quench_t * 62.0).min(175.0) as u8]
        } else {
            [18, 52, 82, 36]
        }
    });
}

/// 3D airborne `CoolZone` Iced Americano spectacle: 6 continuously rising white cryo vapor
/// clouds + a crisp geometric pixel-art Iced Coffee Cup with straw & ice cubes (ZERO text!).
pub(super) fn paint_cool_zone_airborne(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &Sim,
    node: &crate::sim::BossNode,
    clock_ms: u64,
) {
    let r_w = node.radius.max(Fixed::from_int(30));
    let hero_inside = sim.player.alive
        && crate::sim::dist(sim.player.x, sim.player.y, node.x, node.y) <= node.radius;
    let seed = ((node.x.to_int().wrapping_mul(23)) ^ (node.y.to_int().wrapping_mul(41))) as u64;

    // 1. Six floating white cryo vapor clouds rising continuously from the frosted zone!
    for k in 0..6u64 {
        let phase = ((clock_ms / 26 + seed + k * 15) % 64) as i32;
        let frac = Fixed::from_ratio(phase, 64);
        let ang = Fixed::from_int(((clock_ms / 45) as i32 + (k as i32) * 60 + phase) % 360);
        let dist_f = r_w * Fixed::from_ratio(28 + ((k as i32) * 17) % 52, 100);
        let wy = Fixed::from_int(5 + phase * 30 / 64);
        let wpt = [
            fixed(node.x) + Fixed::cos_deg(ang) * dist_f,
            wy,
            fixed(node.y) + Fixed::sin_deg(ang) * dist_f,
        ];
        if !p.occluded(wpt)
            && let Some(mp) = project(cam, view, wpt)
            && on_screen(view, mp)
        {
            let fade = (Fixed::ONE - (frac - Fixed::HALF).abs() * 2).clamp(Fixed::ZERO, Fixed::ONE);
            let a = (fade * Fixed::from_int(if hero_inside { 225 } else { 188 }))
                .to_int()
                .clamp(36, 232) as u8;
            let mx = mp.x.to_int() & !1;
            let my = mp.y.to_int() & !1;
            let w_px = if (k & 1) == 0 { 10 } else { 8 };
            p.with_world_depth(cam, wpt, Fixed::from_int(-2), |p| {
                p.fill(
                    Rect::new(
                        Fixed::from_int(mx - w_px / 2),
                        Fixed::from_int(my - 2),
                        Fixed::from_int(w_px),
                        Fixed::from_int(4),
                    ),
                    Color::rgba(226, 250, 255, a),
                    Fixed::ZERO,
                );
                p.fill(
                    Rect::new(
                        Fixed::from_int(mx - w_px / 4),
                        Fixed::from_int(my - 4),
                        Fixed::from_int((w_px / 2).max(4)),
                        Fixed::from_int(2),
                    ),
                    Color::rgba(248, 254, 255, a),
                    Fixed::ZERO,
                );
            });
        }
    }

    // 2. Crisp pixel-art Iced Americano Cup with straw, ice cubes & frost glints (ZERO text!).
    let bob = Fixed::sin_deg(Fixed::from_int(((clock_ms / 11) % 360) as i32)) * Fixed::from_int(3);
    let cup_w = [fixed(node.x), Fixed::from_int(20) + bob, fixed(node.y)];
    if let Some(sc) = project(cam, view, cup_w)
        && on_screen(view, sc)
    {
        const ICED_CUP: &[&[u8]] = &[
            b"......kk....",
            b".....kck....",
            b".kkkkkkkkkk.",
            b"kwwccwwccwwk",
            b".kcccccccck.",
            b".kciibbiick.",
            b".kcbwbbwbck.",
            b".kccbbbbcck.",
            b"..kbbddbbk..",
            b"..kbddddbk..",
            b"..kccddcck..",
            b"...kkkkkk...",
        ];
        let step = 2i32;
        let cx = sc.x.to_int() & !1;
        let cy = sc.y.to_int() & !1;
        let x0 = cx - 12;
        let y0 = cy - 12;
        let crest_a = if hero_inside { 248u8 } else { 226u8 };
        p.with_world_depth(cam, cup_w, Fixed::from_int(-4), |p| {
            for (ry, row) in ICED_CUP.iter().enumerate() {
                let mut i = 0usize;
                while i < row.len() {
                    let ch = row[i];
                    if ch == b'.' {
                        i += 1;
                        continue;
                    }
                    let start = i;
                    while i < row.len() && row[i] == ch {
                        i += 1;
                    }
                    let col = match ch {
                        b'k' => Color::rgba(10, 24, 40, crest_a),
                        b'w' => Color::rgba(240, 254, 255, 250),
                        b'c' => Color::rgba(116, 236, 255, crest_a),
                        b'i' => Color::rgba(198, 248, 255, 246),
                        b'b' => Color::rgba(128, 76, 42, crest_a),
                        b'd' => Color::rgba(74, 42, 26, crest_a),
                        _ => continue,
                    };
                    p.fill(
                        Rect::new(
                            Fixed::from_int(x0 + start as i32 * step),
                            Fixed::from_int(y0 + ry as i32 * step),
                            Fixed::from_int((i - start) as i32 * step),
                            Fixed::from_int(step),
                        ),
                        col,
                        Fixed::ZERO,
                    );
                }
            }
            // Tiny sparkling cyan frost snowflake glint twinkling beside the iced cup!
            if ((clock_ms / 160) & 1) == 0 {
                let gx = x0 + 26;
                let gy = y0 + 6;
                p.fill(
                    Rect::new(
                        Fixed::from_int(gx - 2),
                        Fixed::from_int(gy),
                        Fixed::from_int(6),
                        Fixed::from_int(2),
                    ),
                    Color::rgba(232, 254, 255, 232),
                    Fixed::ZERO,
                );
                p.fill(
                    Rect::new(
                        Fixed::from_int(gx),
                        Fixed::from_int(gy - 2),
                        Fixed::from_int(2),
                        Fixed::from_int(6),
                    ),
                    Color::rgba(128, 242, 255, 232),
                    Fixed::ZERO,
                );
            }
        });
    }
}

/// Expanding icy-cyan crystalline frost nova ring (`0 -> CRYO_EXTINGUISH_RADIUS = 260u`)
/// painted across the floor when `CryoCooler` shatters to freeze the arena & quench oil!
#[allow(clippy::too_many_arguments)]
pub(super) fn paint_cryo_frost_nova_ground(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &Sim,
    cx_f: Fixed,
    cz_f: Fixed,
    radius_f: Fixed,
    fade_f: Fixed,
    clock_ms: u64,
) {
    let cx = f64::from(cx_f.to_f32());
    let cz = f64::from(cz_f.to_f32());
    let r_w = f64::from(radius_f.to_f32()).max(20.0);
    let r_t = (r_w * TEX_PER_WORLD).max(10.0);
    let inv_r_t = 1.0 / r_t;
    let tf = f64::from(fade_f.to_f32()).clamp(0.0, 1.0);
    let spin = (clock_ms as f64) * 0.0022;
    let band_in = (1.0 - (24.0 / r_t).clamp(0.18, 0.42)).max(0.42);
    let tick = (clock_ms / 44) as i32;

    shade_floor_disc(p, cam, view, sim, cx, cz, r_w + 14.0, 2.0, |wx, wz| {
        let tx = ((wx - cx) * TEX_PER_WORLD).floor() as i32;
        let tz = ((wz - cz) * TEX_PER_WORLD).floor() as i32;
        let sx = f64::from(tx) + 0.5;
        let sz = f64::from(tz) + 0.5;
        let rn = (sx * sx + sz * sz).sqrt() * inv_r_t;
        let ang = sz.atan2(sx);
        // 12 crystalline snowflake spikes jutting along the frost nova wave front!
        let spike = 0.075 * (ang * 12.0 + spin).cos().max(0.0);
        let front = 1.0 + spike;
        if rn > front + 0.04 || rn < band_in * 0.72 {
            return [0, 0, 0, 0];
        }
        let bayer = bayer_at(tx, tz);
        if rn > front {
            return [12, 34, 58, (205.0 * tf) as u8];
        }
        if rn > front - 0.085 {
            return [238, 254, 255, (250.0 * tf) as u8];
        }
        if rn > front - 0.16 {
            return [108, 242, 255, (230.0 * tf) as u8];
        }
        // Sparkling diamond ice glints & frosted crystalline wake behind the leading wave.
        if (hash2(tx + tick, tz ^ tick) & 31) == 0 && rn >= band_in {
            return [244, 254, 255, (238.0 * tf) as u8];
        }
        let trail =
            ((rn - band_in * 0.72) / (front - 0.16 - band_in * 0.72).max(0.08)).clamp(0.0, 1.0);
        let cut = (trail * 13.0) as i32;
        if cut > bayer + 3 {
            [132, 236, 255, (168.0 * tf) as u8]
        } else if cut > bayer {
            [56, 178, 238, (116.0 * tf) as u8]
        } else {
            [0, 0, 0, 0]
        }
    });
}

/// World-locked hardwood neon basketball court markings (center circle, mid-court line,
/// left/right three-point arcs) + moving golden-white stage spotlight pool(s) for `KunIdol`!
pub(super) fn paint_kun_court_and_spotlights(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &Sim,
    clock_ms: u64,
) {
    let spot = &sim.boss_arena.spotlight;
    let kun_alive = sim
        .enemies
        .iter()
        .any(|e| e.alive && e.kind == crate::data::EnemyId::KunIdol);
    if !spot.active && !kun_alive {
        return;
    }

    let (rx0, ry0, rw, rh) = sim.boss_arena_rect();
    let x0_f = f64::from(rx0.to_f32());
    let y0_f = f64::from(ry0.to_f32());
    let rw_f = f64::from(rw.to_f32()).max(64.0);
    let rh_f = f64::from(rh.to_f32()).max(64.0);
    let rcx = x0_f + rw_f * 0.5;
    let rcy = y0_f + rh_f * 0.5;
    let center_r = (rh_f * 0.20).clamp(58.0, 94.0);
    let arc_r = (rh_f * 0.42).clamp(112.0, 200.0);

    // 1. Subtle glowing neon hardwood court floor lines (mid-court, center circle, 3pt arcs).
    let y_f = Fixed::from_int(2);
    let quad = [
        [fixed(rx0), y_f, fixed(ry0)],
        [fixed(rx0 + rw), y_f, fixed(ry0)],
        [fixed(rx0 + rw), y_f, fixed(ry0 + rh)],
        [fixed(rx0), y_f, fixed(ry0 + rh)],
    ];
    shade_floor_quad(p, cam, view, sim, quad, 2.0, |wx, wz| {
        let lx = wx - x0_f;
        let lz = wz - y0_f;
        if lx < 10.0 || lz < 10.0 || lx > rw_f - 10.0 || lz > rh_f - 10.0 {
            return [0, 0, 0, 0];
        }
        let dx_c = wx - rcx;
        let dz_c = wz - rcy;
        let d_center = (dx_c * dx_c + dz_c * dz_c).sqrt();
        // Mid-court dividing stripe & center circle.
        let on_mid = dx_c.abs() < 2.2;
        let on_center_ring = (d_center - center_r).abs() < 2.4;
        let on_inner_jump = (d_center - center_r * 0.36).abs() < 1.8;
        // Left & right 3-point arcs anchored near the baselines.
        let d_left = ((wx - (x0_f + 16.0)).powi(2) + dz_c * dz_c).sqrt();
        let d_right = ((wx - (x0_f + rw_f - 16.0)).powi(2) + dz_c * dz_c).sqrt();
        let on_three_pt = (d_left - arc_r).abs() < 2.4 || (d_right - arc_r).abs() < 2.4;
        // Subtle outer court sideline border.
        let on_border = lx < 13.0 || lx > rw_f - 13.0 || lz < 13.0 || lz > rh_f - 13.0;
        if on_center_ring || on_three_pt {
            return [255, 212, 98, 128];
        }
        if on_mid || on_inner_jump {
            return [255, 224, 138, 102];
        }
        if on_border {
            return [92, 228, 255, 92];
        }
        [0, 0, 0, 0]
    });

    // 2. Warm golden-white moving neon stage spotlight pool(s) (single in P1/P2, twin in P3!).
    if !spot.active {
        return;
    }
    let spin = (clock_ms as f64) * 0.0028;
    let pools: [(Fixed, Fixed, bool); 2] = [
        (spot.x, spot.y, true),
        (spot.twin_x, spot.twin_y, spot.twin_active),
    ];
    for (idx, &(sx_f, sy_f, active)) in pools.iter().enumerate() {
        if !active {
            continue;
        }
        let cx = f64::from(sx_f.to_f32());
        let cz = f64::from(sy_f.to_f32());
        let r_w = f64::from(spot.radius.to_f32()).max(48.0);
        let r_t = (r_w * TEX_PER_WORLD).max(16.0);
        let inv_r_t = 1.0 / r_t;
        let dir_sign = if idx == 0 { 1.0 } else { -1.0 };

        shade_floor_disc(p, cam, view, sim, cx, cz, r_w + 8.0, 2.0, |wx, wz| {
            let tx = ((wx - cx) * TEX_PER_WORLD).floor() as i32;
            let tz = ((wz - cz) * TEX_PER_WORLD).floor() as i32;
            let sx = f64::from(tx) + 0.5;
            let sz = f64::from(tz) + 0.5;
            let rn = (sx * sx + sz * sz).sqrt() * inv_r_t;
            if rn > 1.08 {
                return [0, 0, 0, 0];
            }
            let bayer = bayer_at(tx, tz);
            let ang = sz.atan2(sx);

            if rn > 0.96 {
                let d = (rn - 0.96) / 0.12;
                return if (((1.0 - d) * 8.0) as i32) > bayer {
                    [255, 224, 118, 96]
                } else {
                    [0, 0, 0, 0]
                };
            }
            // Crisp neon golden-white & cyan rotating stage rim!
            if rn > 0.89 {
                let seg = (((ang + spin * dir_sign) * 8.0 / core::f64::consts::TAU)
                    .rem_euclid(1.0))
                    < 0.68;
                return if seg {
                    [255, 248, 206, 226]
                } else {
                    [96, 240, 255, 198]
                };
            }
            // Subtle warm shimmering sparkle motes & radial golden-white stage glow!
            let glint = (hash2(tx + (clock_ms / 90) as i32, tz) & 63) == 0;
            if glint && rn < 0.84 {
                return [255, 254, 232, 220];
            }
            let cut = ((1.0 - rn * 0.55) * 11.0) as i32;
            if cut > bayer + 5 {
                [255, 244, 196, 86]
            } else if cut > bayer {
                [255, 212, 86, 56]
            } else {
                [0, 0, 0, 0]
            }
        });
    }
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

        // Luminous dashed ice-cyan safe-zone border ticks framing the shadow cone!
        if (-1.0..=2.4).contains(&edge_t) {
            if edge_t < 0.0 {
                return [8, 14, 30, 224];
            }
            if (tu - scroll / 2).rem_euclid(12) < 7 {
                return [116, 238, 255, 238];
            }
            return [28, 86, 138, 192];
        }
        if v > half_w {
            return [0, 0, 0, 0];
        }
        // Fade cleanly near far tail via Bayer dither; cool deep safe-blue interior
        // (maximal thermal contrast against Golem's incandescent molten magma beam!).
        let tail_fade = 1.0 - ((u - far_dist * 0.72) / (far_dist * 0.28)).clamp(0.0, 1.0);
        let cut = (tail_fade * 14.0) as i32;
        if cut > bayer {
            [8, 20, 50, 184]
        } else if cut + 4 > bayer {
            [16, 36, 78, 118]
        } else {
            [0, 0, 0, 0]
        }
    });
}

/// Golem pre-shatter warning floor shader (`pillar_shatter_warn > 0`):
/// expanding crimson-amber hazard rim (`radius -> 92u`, matching shatter quake radius)
/// + 6 jagged glowing magma fracture spokes splitting out of the stone pillar base!
#[allow(clippy::too_many_arguments)]
pub(super) fn paint_pillar_shatter_pad(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &Sim,
    cx_f: Fixed,
    cz_f: Fixed,
    pillar_r: Fixed,
    prog_f: Fixed,
    clock_ms: u64,
) {
    let cx = f64::from(cx_f.to_f32());
    let cz = f64::from(cz_f.to_f32());
    let prog = f64::from(prog_f.to_f32()).clamp(0.0, 1.0);
    let r_w = 92.0f64.max(f64::from(pillar_r.to_f32()) * 2.2);
    let r_t = (r_w * TEX_PER_WORLD).max(16.0);
    let inv_r_t = 1.0 / r_t;
    let inner_rn = (f64::from(pillar_r.to_f32()) / r_w).clamp(0.24, 0.52);
    let wave_rn = inner_rn + prog * (1.0 - inner_rn);
    let pulse = ((clock_ms / if prog > 0.65 { 55 } else { 110 }) & 1) == 0;
    let seed = cx_f.to_int().wrapping_mul(37) ^ cz_f.to_int().wrapping_mul(73);
    let rot = f64::from(seed.rem_euclid(360)) * (core::f64::consts::PI / 180.0);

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

        if rn > 1.0 {
            let d = (rn - 1.0) / 0.12;
            return if (((1.0 - d) * 10.0) as i32) > bayer {
                [36, 8, 12, 165]
            } else {
                [0, 0, 0, 0]
            };
        }

        // Crisp segmented outer crimson shatter perimeter at `rn ≈ 0.90..1.0`.
        if rn > 0.90 {
            if rn > 0.97 || rn < 0.92 {
                return [32, 8, 14, 240];
            }
            let seg = (ang * 6.0 / core::f64::consts::PI).rem_euclid(1.0) < 0.78;
            return if seg {
                if prog > 0.70 && pulse {
                    [255, 244, 176, 252]
                } else {
                    [255, 68, 56, 244]
                }
            } else {
                [92, 18, 24, 192]
            };
        }

        // Expanding crimson-amber hazard rim racing outward from base (`inner_rn -> 1.0`)!
        let wd = (rn - wave_rn).abs();
        if wd < 0.085 {
            if wd < 0.032 {
                return [255, 244, 182, 250];
            }
            return [255, 112, 42, 232];
        }

        // 6 jagged glowing crimson-amber magma fissures cracking outward from the stone base!
        let sector = (ang + rot + core::f64::consts::PI) * (6.0 / core::f64::consts::TAU);
        let s_idx = sector.floor() as i32;
        let zig = ((rn * 12.0 + f64::from(s_idx) * 2.1).sin()) * 0.14;
        let fa = (sector.fract() - 0.5 + zig).abs();
        let reach = (inner_rn + 0.12 + prog * 0.68).min(0.92);
        let crack_w = 0.068 + prog * 0.045;
        if rn < reach && fa < crack_w {
            if fa < crack_w * 0.42 {
                return if prog > 0.62 && pulse {
                    [255, 250, 198, 250]
                } else {
                    [255, 148, 42, 244]
                };
            }
            return [34, 8, 12, 242];
        }

        // Scorching magma-crimson interior wash inside the expanding wave.
        if rn <= wave_rn {
            let cut = (4.0 + prog * 7.5) as i32;
            if cut > bayer + 4 {
                [255, 116, 44, 122]
            } else if cut > bayer {
                [214, 38, 42, 92]
            } else {
                [46, 10, 16, 46]
            }
        } else if bayer < 3 {
            [182, 32, 38, 48]
        } else {
            [0, 0, 0, 0]
        }
    });
}

/// MergeHell downed-twin circular `0 -> 360°` revival gauge floor ring (`sim.merge_revival_link()`).
#[allow(clippy::too_many_arguments)]
pub(super) fn paint_merge_revival_ring_ground(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &Sim,
    cx_f: Fixed,
    cz_f: Fixed,
    progress_f: Fixed,
    clock_ms: u64,
) {
    let cx = f64::from(cx_f.to_f32());
    let cz = f64::from(cz_f.to_f32());
    let prog = f64::from(progress_f.to_f32()).clamp(0.0, 1.0);
    let r_w = 54.0f64;
    let r_t = (r_w * TEX_PER_WORLD).max(14.0);
    let inv_r_t = 1.0 / r_t;
    let urgent = prog > 0.68;
    let strobe = ((clock_ms / if urgent { 55 } else { 130 }) & 1) == 0;

    shade_floor_disc(p, cam, view, sim, cx, cz, r_w + 8.0, 2.0, |wx, wz| {
        let tx = ((wx - cx) * TEX_PER_WORLD).floor() as i32;
        let tz = ((wz - cz) * TEX_PER_WORLD).floor() as i32;
        let sx = f64::from(tx) + 0.5;
        let sz = f64::from(tz) + 0.5;
        let rn = (sx * sx + sz * sz).sqrt() * inv_r_t;
        if rn > 1.08 || rn < 0.62 {
            return [0, 0, 0, 0];
        }
        let bayer = bayer_at(tx, tz);
        let ang = sz.atan2(sx);
        // Clockwise fraction starting from 12 o'clock (`-PI/2`).
        let frac = ((ang + core::f64::consts::FRAC_PI_2).rem_euclid(core::f64::consts::TAU))
            / core::f64::consts::TAU;

        if (0.76..=0.98).contains(&rn) {
            if rn > 0.95 || rn < 0.79 {
                return [18, 10, 26, 240];
            }
            if frac <= prog {
                let near_tip = (prog - frac).abs() < 0.045;
                if near_tip || (urgent && strobe) {
                    return [255, 250, 214, 252];
                }
                let band_red = ((tx + tz) & 3) < 2;
                return if band_red {
                    [255, 64, 92, 246]
                } else {
                    [72, 228, 255, 246]
                };
            }
            return [28, 20, 42, 168];
        }

        if rn < 0.76 && bayer < (4 + (prog * 6.0) as i32) {
            if urgent && strobe {
                [255, 86, 118, 92]
            } else {
                [76, 214, 255, 64]
            }
        } else {
            [0, 0, 0, 0]
        }
    });
}

/// Tyrant floor-planted Judgment Greatsword cracked concrete impact socket +
/// subtle gold/crimson floor halo (flaring crimson-gold during final `PLANTED_SWORD_WARN`).
#[allow(clippy::too_many_arguments)]
pub(super) fn paint_planted_sword_socket(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &Sim,
    cx_f: Fixed,
    cz_f: Fixed,
    warning: bool,
    warn_prog_f: Fixed,
    clock_ms: u64,
) {
    let cx = f64::from(cx_f.to_f32());
    let cz = f64::from(cz_f.to_f32());
    let wp = f64::from(warn_prog_f.to_f32()).clamp(0.0, 1.0);
    let r_w = if warning { 34.0 + wp * 8.0 } else { 30.0 };
    let r_t = (r_w * TEX_PER_WORLD).max(10.0);
    let inv_r_t = 1.0 / r_t;
    let seed = cx_f.to_int().wrapping_mul(19) ^ cz_f.to_int().wrapping_mul(53);
    let rot = f64::from(seed.rem_euclid(360)) * (core::f64::consts::PI / 180.0);
    let strobe = ((clock_ms / 52) & 1) == 0;

    shade_floor_disc(p, cam, view, sim, cx, cz, r_w + 6.0, 2.0, |wx, wz| {
        let tx = ((wx - cx) * TEX_PER_WORLD).floor() as i32;
        let tz = ((wz - cz) * TEX_PER_WORLD).floor() as i32;
        let sx = f64::from(tx) + 0.5;
        let sz = f64::from(tz) + 0.5;
        let dist = (sx * sx + sz * sz).sqrt();
        let rn = dist * inv_r_t;
        if rn > 1.08 {
            return [0, 0, 0, 0];
        }
        let bayer = bayer_at(tx, tz);
        let ang = sz.atan2(sx);

        // Outer regal gold / warning crimson-gold halo rim.
        if (0.82..=0.98).contains(&rn) {
            if rn > 0.95 || rn < 0.85 {
                return [28, 12, 22, 232];
            }
            return if warning {
                if strobe {
                    [255, 246, 188, 250]
                } else {
                    [255, 62, 78, 246]
                }
            } else {
                [248, 198, 72, 212]
            };
        }

        // Contracting recall-charge ring during final 0.55s warning!
        if warning {
            let charge_rn = 0.80 * (1.0 - wp * 0.72);
            if (rn - charge_rn).abs() < 0.065 {
                return [255, 228, 118, 242];
            }
        }

        // Deep dark-obsidian cracked concrete socket right around the embedded blade entry!
        if rn < 0.28 {
            return if rn < 0.16 {
                [10, 8, 16, 246]
            } else if warning {
                [255, 92, 68, 236]
            } else {
                [52, 46, 58, 228]
            };
        }

        // 5 jagged concrete fracture cracks radiating from the embedded blade slot!
        let sector = (ang + rot + core::f64::consts::PI) * (5.0 / core::f64::consts::TAU);
        let s_idx = sector.floor() as i32;
        let zig = ((rn * 10.0 + f64::from(s_idx) * 1.9).sin()) * 0.13;
        let fa = (sector.fract() - 0.5 + zig).abs();
        if rn < 0.84 && fa < 0.085 {
            if warning && fa < 0.04 {
                return if strobe {
                    [255, 238, 148, 246]
                } else {
                    [255, 74, 72, 242]
                };
            }
            return [20, 14, 24, 234];
        }

        // Subtle gold/crimson inner aura floor wash.
        let cut = if warning { 7 } else { 4 };
        if cut > bayer {
            if warning {
                [238, 56, 72, 108]
            } else {
                [226, 168, 56, 68]
            }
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
    let phase_boost = 1.0 + f64::from(e.phase) * 0.08;
    let role_mode = match e.boss_role {
        BossRole::DebtCollector => Some(RoleSigil {
            mult: 1.38 * phase_boost,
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
        BossRole::NasdaqBehemoth => Some(if sim.boss_arena.nasdaq_bull {
            RoleSigil {
                mult: 1.88 * phase_boost,
                rim: [76, 252, 152],
                accent: [255, 222, 74],
                dark: [10, 32, 20],
                style: 3,
            }
        } else {
            RoleSigil {
                mult: 1.88 * phase_boost,
                rim: [255, 58, 72],
                accent: [255, 162, 54],
                dark: [38, 8, 14],
                style: 3,
            }
        }),
        BossRole::Undefined404 => Some(RoleSigil {
            mult: 1.42 * phase_boost,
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
            mult: 1.54 * phase_boost,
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
        BossRole::Standard => match e.kind {
            crate::data::EnemyId::TheDeadline => Some(RoleSigil {
                mult: 1.85 * phase_boost,
                rim: [255, 198, 76],
                accent: [226, 56, 66],
                dark: [32, 10, 18],
                style: 7, // Mechanical crimson clock dial with 12 ticks & ticking hand!
            }),
            crate::data::EnemyId::TheBurnout => {
                let hot = sim.burnout_overheated();
                Some(RoleSigil {
                    mult: (if hot { 1.66 } else { 1.36 }) * phase_boost,
                    rim: if hot { [255, 248, 178] } else { [255, 148, 58] },
                    accent: if hot { [255, 92, 34] } else { [214, 86, 36] },
                    dark: [36, 12, 10],
                    style: 8, // Thermodynamic heat shimmer furnace ring (white-hot when >= 65%)!
                })
            }
            crate::data::EnemyId::ProdOutage => Some(RoleSigil {
                mult: 1.46 * phase_boost,
                rim: [255, 66, 74],
                accent: [255, 168, 64],
                dark: [32, 8, 14],
                style: 9, // Emergency crimson blackout strobe perimeter!
            }),
            crate::data::EnemyId::KunIdol => Some(RoleSigil {
                mult: 1.58 * phase_boost,
                rim: [255, 182, 58],
                accent: [82, 234, 255],
                dark: [26, 18, 22],
                style: 10, // Golden-cyan concert stage spotlight + basketball court arc!
            }),
            crate::data::EnemyId::MilkFrogKing => Some(RoleSigil {
                mult: 1.56 * phase_boost,
                rim: [255, 228, 78],
                accent: [122, 226, 114],
                dark: [34, 24, 12],
                style: 11, // Butter-gold comedy spotlight + expanding concentric laugh ripples!
            }),
            crate::data::EnemyId::PieChartOverlord => Some(RoleSigil {
                mult: 1.62 * phase_boost,
                rim: [86, 238, 255],
                accent: [242, 82, 146],
                dark: [20, 14, 38],
                style: 12, // Rotating 3-color holographic Pie-Chart sectors synced to pie_angle!
            }),
            crate::data::EnemyId::Butcher => Some(RoleSigil {
                mult: 1.28 * phase_boost,
                rim: [255, 112, 86],
                accent: [212, 48, 54],
                dark: [30, 10, 16],
                style: 13,
            }),
            crate::data::EnemyId::Brood => Some(RoleSigil {
                mult: 1.34 * phase_boost,
                rim: [204, 112, 255],
                accent: [148, 52, 214],
                dark: [22, 8, 34],
                style: 14, // Toxic purple carapace chitin sigil (zero green confusion with ApprovalZone!)
            }),
            crate::data::EnemyId::ScopeCreep => Some(RoleSigil {
                mult: 1.32 * phase_boost,
                rim: [255, 214, 72],
                accent: [232, 148, 38],
                dark: [36, 22, 10],
                style: 13,
            }),
            crate::data::EnemyId::Golem => Some(RoleSigil {
                mult: 1.32 * phase_boost,
                rim: [255, 178, 72],
                accent: [148, 158, 184],
                dark: [24, 18, 26],
                style: 13,
            }),
            crate::data::EnemyId::MergeHell => Some(RoleSigil {
                mult: 1.34 * phase_boost,
                rim: [255, 96, 92],
                accent: [66, 222, 255],
                dark: [24, 12, 28],
                style: 2, // P1 & P3 crimson-cyan Git conflict branch ring!
            }),
            crate::data::EnemyId::Tyrant => Some(RoleSigil {
                mult: 1.42 * phase_boost,
                rim: [255, 214, 76],
                accent: [232, 62, 92],
                dark: [28, 12, 26],
                style: 13,
            }),
            _ => None,
        },
    };

    let pie_rot = f64::from(sim.boss_arena.pie_angle.to_f32());
    let pie_state = sim.boss_arena.pie;
    let pie_dividers = sim.pie_visual_divider_angles();
    let pie_safe_rad = f64::from((pie_dividers[1] - pie_dividers[0]).to_f32()).clamp(0.05, 6.18);
    let pie_gold_rad = f64::from((pie_dividers[2] - pie_dividers[1]).to_f32()).clamp(0.05, 6.18);
    let pie_danger_start = (pie_safe_rad + pie_gold_rad).min(core::f64::consts::TAU - 0.05);
    let pie_charge_prog = if pie_state.active_wedge != 0 && pie_state.charge_total > Fixed::ZERO {
        (Fixed::ONE - (pie_state.charge_timer / pie_state.charge_total))
            .clamp(Fixed::ZERO, Fixed::ONE)
            .to_f32() as f64
    } else {
        0.0
    };
    let pie_det_t = (pie_state.detonate_flash / Fixed::from_ratio(7, 20))
        .clamp(Fixed::ZERO, Fixed::ONE)
        .to_f32() as f64;
    let pie_rebound_t = (pie_state.slice_rebound_flash / Fixed::from_ratio(2, 5))
        .clamp(Fixed::ZERO, Fixed::ONE)
        .to_f32() as f64;
    let pie_jitter = if ((clock_ms / 38) & 1) == 0 {
        1.0
    } else {
        -1.0
    };
    let hot_burnout = sim.burnout_overheated();
    let nasdaq_bull = sim.boss_arena.nasdaq_bull;
    let market_flip_t = (sim.boss_arena.market_flip_flash / crate::sim::MARKET_FLIP_FLASH)
        .clamp(Fixed::ZERO, Fixed::ONE)
        .to_f32() as f64;
    let glitch_morph_t = (sim.boss_arena.glitch_morph_flash / crate::sim::GLITCH_MORPH_FLASH)
        .clamp(Fixed::ZERO, Fixed::ONE)
        .to_f32() as f64;
    let boss_phase = e.phase;
    let clock_step = ((clock_ms / 770) as f64) * (core::f64::consts::TAU / 12.0);
    let clock_pulse_frac = ((clock_ms % 770) as f64) / 770.0;
    let strobe_on = ((clock_ms / 180) & 1) == 0;

    if let Some(RoleSigil {
        mult,
        rim,
        accent,
        dark,
        style,
    }) = role_mode
    {
        let r_w = if style == 12 && pie_state.active {
            f64::from(pie_state.radius.to_f32()).max(er * mult)
        } else {
            er * mult
        };
        let r_t = (r_w * TEX_PER_WORLD).max(10.0);
        let inv_r_t = 1.0 / r_t;
        let hub_rn = if style == 12 && pie_state.active {
            (22.0 / r_w).clamp(0.05, 0.22)
        } else {
            0.0
        };
        shade_floor_disc(p, cam, view, sim, cx, cz, r_w + 8.0, 2.0, |wx, wz| {
            let tx = ((wx - cx) * TEX_PER_WORLD).floor() as i32;
            let tz = ((wz - cz) * TEX_PER_WORLD).floor() as i32;
            let mut sx = f64::from(tx) + 0.5;
            let sz = f64::from(tz) + 0.5;
            if style == 4 {
                // Undefined404: horizontal pixel scanline glitch shear (amplified intensely during RGB morph!).
                let shear_mask = if glitch_morph_t > 0.05 { 1 } else { 3 };
                if ((tz + tick) & shear_mask) == 0 {
                    let amp = 2.0 + glitch_morph_t * 6.5;
                    sx += if ((tz + tick) & 4) == 0 { amp } else { -amp };
                }
            }
            let dist = (sx * sx + sz * sz).sqrt();
            let rn = dist * inv_r_t;
            if rn > 1.14 {
                return [0, 0, 0, 0];
            }
            let bayer = bayer_at(tx, tz);
            let ang = sz.atan2(sx);

            // Style 12: PieChartOverlord giant arena-scale interactive 3-sector Pie Chart!
            // Matches exact polar sectors from `sim.pie_sector_at()` & `sim.pie_divider_angles()`:
            // - Sector 0 [0, safe_rad): Cyan Safe
            // - Sector 1 [safe_rad, safe_rad + gold_rad): Gold Greed-Trap
            // - Sector 2 [safe_rad + gold_rad, TAU): Magenta Danger
            if style == 12 {
                let rel = (ang - pie_rot).rem_euclid(core::f64::consts::TAU);
                let sector: u8 = if rel < pie_safe_rad {
                    0
                } else if rel < pie_danger_start {
                    1
                } else {
                    2
                };
                let gold_charging = sector == 1 && pie_state.active_wedge == 2;
                let danger_charging = sector == 2 && pie_state.active_wedge == 1;
                let rim_r = if gold_charging {
                    0.992 + 0.012 * pie_charge_prog * pie_jitter
                } else {
                    0.992
                };
                if rn > rim_r {
                    let d = (rn - rim_r) / 0.06;
                    return if d < 1.0 && (((1.0 - d) * 9.0) as i32) > bayer {
                        [dark[0], dark[1], dark[2], 138]
                    } else {
                        [0, 0, 0, 0]
                    };
                }

                // Dead-center boss pedestal hub ring (`< 22u`, matches `pie_sector_at` dead zone).
                if rn < hub_rn {
                    if rn > hub_rn - 0.014 {
                        return [244, 248, 255, 224];
                    }
                    return if bayer < 6 {
                        [24, 18, 42, 118]
                    } else {
                        [0, 0, 0, 0]
                    };
                }

                // Exact distance in texels to the 3 live dynamic divider spokes (`0`, `safe`, `safe+gold`).
                let ang_dist = |a: f64, b: f64| -> f64 {
                    let d = (a - b).abs();
                    d.min(core::f64::consts::TAU - d)
                };
                let spoke_t = ang_dist(rel, 0.0)
                    .min(ang_dist(rel, pie_safe_rad))
                    .min(ang_dist(rel, pie_danger_start))
                    * dist;
                if spoke_t < 2.6 {
                    if spoke_t < 1.35 {
                        return if pie_rebound_t > 0.08 {
                            [132, 255, 246, 252]
                        } else {
                            [255, 248, 214, 246]
                        };
                    }
                    return [dark[0], dark[1], dark[2], 236];
                }

                let (base_rim, base_fill) = match sector {
                    0 => ([72, 236, 252], [44, 188, 218]), // Cyan Safe
                    1 => ([255, 210, 68], [238, 178, 44]), // Gold Greed
                    _ => ([242, 72, 138], [186, 36, 102]), // Magenta Danger
                };

                // Full-wedge incandescent detonation flash (`pie.detonate_flash > 0`)!
                let detonating = pie_det_t > 0.02
                    && ((pie_state.detonate_wedge == 1 && sector == 2)
                        || (pie_state.detonate_wedge == 2 && sector == 1));
                if detonating {
                    let a = (150.0 + pie_det_t * 98.0).min(248.0) as u8;
                    if pie_det_t > 0.45 && bayer < 11 {
                        return [255, 248, 252, a];
                    }
                    return if pie_state.detonate_wedge == 2 {
                        [255, 86, 62, a]
                    } else {
                        [255, 76, 162, a]
                    };
                }

                // Outer perimeter ring band (`rn > 0.945`).
                if rn > 0.945 {
                    if rn > rim_r - 0.012 || rn < 0.955 {
                        return [dark[0], dark[1], dark[2], 238];
                    }
                    if danger_charging && pie_charge_prog > 0.65 && ((clock_ms / 55) & 1) == 0 {
                        return [255, 240, 252, 252];
                    }
                    if gold_charging {
                        return if ((clock_ms / 50) & 1) == 0 {
                            [255, 68, 68, 252]
                        } else {
                            [255, 228, 118, 248]
                        };
                    }
                    return [base_rim[0], base_rim[1], base_rim[2], 242];
                }

                match sector {
                    0 => {
                        // Sector 0 (Cyan Safe): smooth calm glass sheen, zero noise/hatching!
                        let calm_cut = if pie_rebound_t > 0.1 { 7 } else { 5 };
                        if calm_cut > bayer {
                            return [
                                base_fill[0],
                                base_fill[1],
                                base_fill[2],
                                if pie_rebound_t > 0.1 { 96 } else { 58 },
                            ];
                        }
                        return [16, 48, 66, 26];
                    }
                    1 => {
                        // Sector 1 (Gold Greed): warm gold + coin flecks; cracks crimson-black when flipping!
                        if gold_charging {
                            let crack_reach = hub_rn + pie_charge_prog * (0.95 - hub_rn);
                            if rn <= crack_reach {
                                // 3 jagged branching crimson-black fracture lines across the Gold wedge!
                                let rel_in_gold =
                                    ((rel - pie_safe_rad) / pie_gold_rad.max(0.05)).clamp(0.0, 1.0);
                                let zig = (((hash2(tx >> 1, tz >> 1) & 15) as f64) - 7.5) * 0.012;
                                let crack_hit = (rel_in_gold - 0.25 + zig).abs() < 0.028
                                    || (rel_in_gold - 0.52 - zig).abs() < 0.032
                                    || (rel_in_gold - 0.78 + zig * 0.8).abs() < 0.026;
                                if crack_hit {
                                    return if ((tx + tz) & 1) == 0 {
                                        [255, 58, 64, 246]
                                    } else {
                                        [28, 6, 16, 242]
                                    };
                                }
                            }
                            let wave_d = (rn - crack_reach).abs();
                            if wave_d < 0.042 {
                                return if wave_d < 0.018 {
                                    [255, 244, 198, 248]
                                } else {
                                    [255, 62, 68, 224]
                                };
                            }
                            if rn <= crack_reach {
                                let hot_cut = (5.0 + pie_charge_prog * 7.0) as i32;
                                if hot_cut > bayer {
                                    return [
                                        255,
                                        (186.0 - pie_charge_prog * 124.0).clamp(52.0, 196.0) as u8,
                                        (58.0 + pie_charge_prog * 14.0) as u8,
                                        (96.0 + pie_charge_prog * 62.0) as u8,
                                    ];
                                }
                            }
                        }
                        // Shimmering gold coin flecks (brighter while hero enjoys Gold Greed buff!).
                        let glint_mask = if pie_state.gold_buff_active { 31 } else { 63 };
                        let shimmer_tick = (clock_ms / 110) as i32;
                        if (hash2(tx + shimmer_tick, tz ^ shimmer_tick) & glint_mask) == 0 {
                            return [
                                255,
                                248,
                                186,
                                if pie_state.gold_buff_active { 232 } else { 188 },
                            ];
                        }
                        let gold_cut = if pie_state.gold_buff_active { 8 } else { 6 };
                        if gold_cut > bayer {
                            return [
                                base_fill[0],
                                base_fill[1],
                                base_fill[2],
                                if pie_state.gold_buff_active { 96 } else { 68 },
                            ];
                        }
                        return [46, 32, 10, 26];
                    }
                    _ => {
                        // Sector 2 (Magenta Danger): diagonal hazard hatch + radial charge sweep wave!
                        let hatch = (tx + tz).rem_euclid(10) < 2;
                        if danger_charging {
                            let wave_rn = hub_rn + pie_charge_prog * (0.95 - hub_rn);
                            let wave_d = (rn - wave_rn).abs();
                            if wave_d < 0.045 {
                                return if wave_d < 0.020 {
                                    [255, 244, 255, 250]
                                } else {
                                    [255, 92, 178, 228]
                                };
                            }
                            if rn <= wave_rn {
                                if hatch {
                                    return [255, 118, 186, 196];
                                }
                                let cut = (5.0 + pie_charge_prog * 7.5) as i32;
                                if cut > bayer {
                                    return [248, 56, 138, (98.0 + pie_charge_prog * 68.0) as u8];
                                }
                            }
                        }
                        if hatch && bayer < 12 {
                            return [base_rim[0], base_rim[1], base_rim[2], 126];
                        }
                        if 5 > bayer {
                            return [base_fill[0], base_fill[1], base_fill[2], 66];
                        }
                        return [34, 8, 26, 28];
                    }
                }
            }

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

            // Style 3: NasdaqBehemoth Bull Green <-> Bear Red financial candlestick floor theater!
            if style == 3 {
                if rn > 0.88 {
                    if rn > 0.96 || rn < 0.90 {
                        return [dark[0], dark[1], dark[2], 244];
                    }
                    let dir_spin = if nasdaq_bull { -spin * 1.4 } else { spin * 1.8 };
                    let tick_on =
                        (((ang + dir_spin) * 16.0 / core::f64::consts::TAU).rem_euclid(1.0)) < 0.68;
                    if market_flip_t > 0.25 && ((tx + tz + tick) & 3) == 0 {
                        return if nasdaq_bull {
                            [226, 255, 238, 252]
                        } else {
                            [255, 236, 232, 252]
                        };
                    }
                    return if tick_on {
                        [rim[0], rim[1], rim[2], 248]
                    } else {
                        [accent[0], accent[1], accent[2], 238]
                    };
                }
                // Quantized candlestick K-line columns embedded across the trading floor disc!
                let col_w = 7i32;
                let col_idx = tx.div_euclid(col_w);
                let col_local = tx.rem_euclid(col_w);
                let candle_seed = hash2(col_idx, if nasdaq_bull { 17 } else { 53 });
                let drift = ((clock_ms / 48) as i32) * if nasdaq_bull { -1 } else { 1 };
                let bar_phase = (tz + drift + (candle_seed & 15) as i32).rem_euclid(22);
                let bar_len = 8 + ((candle_seed >> 4) & 5) as i32;
                let in_body =
                    (1..=4).contains(&col_local) && bar_phase >= 4 && bar_phase < 4 + bar_len;
                let in_wick = col_local == 2 && bar_phase < 4 + bar_len + 4;
                if rn < 0.86 && (in_body || in_wick) {
                    if in_body {
                        let top_glint = if nasdaq_bull {
                            bar_phase <= 5
                        } else {
                            bar_phase >= 2 + bar_len
                        };
                        return if nasdaq_bull {
                            if top_glint {
                                [208, 255, 224, 226]
                            } else {
                                [58, 242, 138, 168]
                            }
                        } else if top_glint {
                            [255, 228, 178, 232]
                        } else {
                            [255, 52, 68, 178]
                        };
                    }
                    return if nasdaq_bull {
                        [134, 255, 186, 152]
                    } else {
                        [255, 118, 92, 164]
                    };
                }
                if nasdaq_bull {
                    // Inward-pulling emerald-gold FOMO vacuum ripples converging straight into the Bull!
                    let vac = ((rn * 3.0 + (clock_ms as f64) * 0.0042).rem_euclid(1.0) - 0.5).abs();
                    if vac < 0.075 {
                        return if vac < 0.032 {
                            [255, 244, 156, 238]
                        } else {
                            [76, 252, 152, 198]
                        };
                    }
                } else {
                    // Bear Red outward-slamming crash warning ripples + blazing crimson danger glow!
                    let crash =
                        ((rn * 2.8 - (clock_ms as f64) * 0.0046).rem_euclid(1.0) - 0.5).abs();
                    if crash < 0.08 {
                        return if crash < 0.035 {
                            [255, 236, 196, 242]
                        } else {
                            [255, 52, 68, 212]
                        };
                    }
                }
                let cut = (3.5 + (1.0 - rn) * 5.0 + market_flip_t * 4.5) as i32;
                if cut > bayer {
                    return if nasdaq_bull {
                        [38, 206, 118, 86]
                    } else {
                        [228, 36, 52, 108]
                    };
                }
                return [dark[0], dark[1], dark[2], 32];
            }

            // Style 7: TheDeadline giant mechanical crimson Clock Dial (12 crisp ticks + ticking hands!).
            if style == 7 {
                if rn > 0.87 {
                    if rn > 0.96 || rn < 0.90 {
                        return [dark[0], dark[1], dark[2], 244];
                    }
                    let hr_notch = ((ang * 6.0 / core::f64::consts::PI).rem_euclid(1.0)) < 0.22;
                    return if hr_notch {
                        [255, 86, 92, 250]
                    } else {
                        [rim[0], rim[1], rim[2], 228]
                    };
                }
                // 12 crisp crimson clock-dial tick marks (bold cardinal 12/3/6/9 ticks!).
                if (0.71..=0.87).contains(&rn) {
                    let step12 = core::f64::consts::TAU / 12.0;
                    let idx12 = (((ang + core::f64::consts::FRAC_PI_2)
                        .rem_euclid(core::f64::consts::TAU))
                        / step12)
                        .round() as i32
                        % 12;
                    let tick_a = ((ang + core::f64::consts::FRAC_PI_2).rem_euclid(step12)
                        - step12 * 0.5)
                        .abs();
                    let dist_to_tick = (step12 * 0.5 - tick_a).abs() * dist;
                    let is_cardinal = (idx12 % 3) == 0;
                    if is_cardinal && dist_to_tick < 2.6 {
                        return if dist_to_tick < 1.3 {
                            [255, 242, 186, 250]
                        } else {
                            [236, 48, 62, 246]
                        };
                    }
                    if !is_cardinal && rn >= 0.76 && dist_to_tick < 1.9 {
                        return [246, 72, 82, 242];
                    }
                }
                // Ticking mechanical pulse ripple expanding swiftly right after each 0.77s beat!
                if clock_pulse_frac < 0.38 {
                    let pulse_r = 0.22 + (clock_pulse_frac / 0.38) * 0.65;
                    if (rn - pulse_r).abs() < 0.032 {
                        let a = ((1.0 - clock_pulse_frac / 0.38) * 210.0) as u8;
                        return [255, 92, 98, a];
                    }
                }
                // Ticking crimson second hand snapping every 0.77s + crisp brass minute hand!
                let sec_diff = ((ang - clock_step + core::f64::consts::PI)
                    .rem_euclid(core::f64::consts::TAU)
                    - core::f64::consts::PI)
                    .abs();
                if rn > 0.14 && rn < 0.85 && sec_diff * dist < 2.2 {
                    return [255, 76, 86, 248];
                }
                let min_diff = ((ang - spin * 0.25 + core::f64::consts::PI)
                    .rem_euclid(core::f64::consts::TAU)
                    - core::f64::consts::PI)
                    .abs();
                if rn > 0.14 && rn < 0.64 && min_diff * dist < 2.4 {
                    return [255, 212, 92, 236];
                }
                let cut = (2.5 + rn * 3.5) as i32;
                return if cut > bayer {
                    [accent[0], accent[1], accent[2], 64]
                } else {
                    [0, 0, 0, 0]
                };
            }

            // Style 10: KunIdol golden-cyan concert spotlight & basketball court free-throw arc!
            if style == 10 {
                if rn > 0.88 {
                    if rn > 0.96 || rn < 0.90 {
                        return [dark[0], dark[1], dark[2], 238];
                    }
                    let beam = ((ang * 4.0 + spin * 1.4).sin()) >= 0.0;
                    return if beam {
                        [rim[0], rim[1], rim[2], 244]
                    } else {
                        [accent[0], accent[1], accent[2], 242]
                    };
                }
                // Crisp white-gold court half-line & inner key circle!
                if (rn - 0.56).abs() < 0.045 || (sz.abs() < 1.6 && rn < 0.88) {
                    return [255, 242, 194, 218];
                }
                // Sweeping dual stage spotlight cones rotating across the floor.
                let spot = ((ang - spin * 0.9) * 2.0).cos();
                if spot > 0.68 && bayer < 10 {
                    return [accent[0], accent[1], accent[2], 92];
                }
                let cut = (3.0 + (1.0 - rn) * 3.5) as i32;
                return if cut > bayer {
                    [rim[0], rim[1], rim[2], 66]
                } else {
                    [0, 0, 0, 0]
                };
            }

            // Style 11: MilkFrogKing butter-gold comedy spotlight & expanding golden laugh ripples!
            if style == 11 {
                if rn > 0.88 {
                    if rn > 0.96 || rn < 0.90 {
                        return [dark[0], dark[1], dark[2], 238];
                    }
                    return [rim[0], rim[1], rim[2], 242];
                }
                let ripple = ((rn * 3.2 - (clock_ms as f64) * 0.0032).rem_euclid(1.0) - 0.5).abs();
                if ripple < 0.095 {
                    return if ripple < 0.045 {
                        [255, 250, 198, 224]
                    } else {
                        [rim[0], rim[1], rim[2], 178]
                    };
                }
                if (rn - 0.64).abs() < 0.035 && bayer < 11 {
                    return [accent[0], accent[1], accent[2], 192];
                }
                let cut = (4.0 + (1.0 - rn) * 4.5) as i32;
                return if cut > bayer {
                    [rim[0], rim[1], rim[2], 74]
                } else {
                    [0, 0, 0, 0]
                };
            }

            // Style 12 handled above before silhouette modulation.

            // Outer rim band with style-distinct pixel detailing.
            if rn > target_r - 0.14 {
                if rn > target_r - 0.035 || rn < target_r - 0.115 {
                    return [dark[0], dark[1], dark[2], 240];
                }
                if style == 4 {
                    // Chromatic cyan/magenta/lime split ring (intensified during glitch morph)!
                    if glitch_morph_t > 0.05 {
                        return match (tz + tick) & 3 {
                            0 => [56, 248, 255, 252],
                            1 => [255, 48, 198, 252],
                            2 => [118, 255, 72, 248],
                            _ => [250, 252, 255, 252],
                        };
                    }
                    let split = ((ang * 4.0 + spin * 3.0).sin()) >= 0.0;
                    return if split {
                        [rim[0], rim[1], rim[2], 244]
                    } else {
                        [accent[0], accent[1], accent[2], 242]
                    };
                }
                if style == 9 {
                    // ProdOutage flashing emergency red strobe beacons!
                    let seg =
                        (((ang + spin * 1.4) * 6.0 / core::f64::consts::TAU).rem_euclid(1.0)) < 0.5;
                    return if seg == strobe_on {
                        [rim[0], rim[1], rim[2], 248]
                    } else {
                        [dark[0], dark[1], dark[2], 200]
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
                if style == 8 && hot_burnout {
                    // White-hot incandescent furnace rim crackling around overheated Burnout!
                    let hot_cell = ((tx + tz + tick) & 3) == 0 || (hash2(tx + tick, tz) & 7) == 0;
                    return if hot_cell {
                        [255, 254, 226, 252]
                    } else {
                        [255, 206, 86, 248]
                    };
                }
                return [rim[0], rim[1], rim[2], 240];
            }

            // Style 8 (overheated TheBurnout >= 65%): white-hot incandescent furnace embers & heat cracks!
            if style == 8 && hot_burnout {
                let spoke =
                    (((ang * 6.0 - spin * 1.4).sin()).abs() < 0.09) && rn > 0.24 && rn < 0.84;
                if spoke {
                    return if rn < 0.56 {
                        [255, 252, 214, 242]
                    } else {
                        [255, 178, 62, 224]
                    };
                }
                let ember = (hash2(tx + tick, tz ^ (tick * 3)) & 15) == 0;
                if ember {
                    return if rn < 0.62 {
                        [255, 254, 228, 248]
                    } else {
                        [255, 212, 88, 236]
                    };
                }
                let furnace_cut = (5.5 + (1.0 - rn) * 7.5) as i32;
                if furnace_cut > bayer + 5 {
                    return [255, 242, 168, 168];
                }
                if furnace_cut > bayer {
                    return [255, 118, 36, 132];
                }
                return [128, 24, 14, 52];
            }

            // Style 14 (Brood): toxic purple chitinous carapace lattice & acid-violet flecks!
            if style == 14 {
                let hx = sx * 0.14;
                let hz = sz * 0.16;
                let gx = (hx - hz * 0.5).fract().abs();
                let gy = hz.fract().abs();
                if (gx < 0.09 || gy < 0.09) && bayer < 10 {
                    return [186, 82, 242, 128];
                }
                if (hash2(tx + tick / 2, tz) & 31) == 0 && rn < 0.84 {
                    return [196, 232, 68, 212];
                }
            }

            // Undefined404 RGB VRAM chromatic tear bands inside the floor sigil during morph flash!
            if style == 4 && glitch_morph_t > 0.05 {
                let row_h = hash2(tz >> 1, tick);
                if (row_h & 3) == 0 {
                    let a = (150.0 + glitch_morph_t * 102.0).min(252.0) as u8;
                    return match (row_h >> 2) % 4 {
                        0 => [56, 248, 255, a],
                        1 => [255, 48, 198, a],
                        2 => [116, 255, 68, a],
                        _ => [246, 252, 255, a],
                    };
                }
            }

            // LegacyMonolith emerald SQL matrix floor grid inside hexagon!
            if style == 6 && ((tx & 7) == 0 || (tz & 7) == 0) && bayer < 10 {
                return [rim[0], rim[1], rim[2], 122];
            }

            // Phase 2+ inner escalation ring for all bosses!
            let inner_ring = style == 1
                || style == 3
                || style == 6
                || (style == 8 && hot_burnout)
                || boss_phase >= 1;
            if inner_ring && (rn - 0.72).abs() < 0.055 {
                let speed_mul = if boss_phase >= 2 { 2.4 } else { 1.6 };
                let dash = (((ang + spin * speed_mul) * 8.0 / core::f64::consts::TAU)
                    .rem_euclid(1.0))
                    < if boss_phase >= 2 { 0.80 } else { 0.65 };
                if dash {
                    return if boss_phase >= 2 && ((tx + tz + tick) & 7) == 0 {
                        [255, 250, 218, 244]
                    } else {
                        [accent[0], accent[1], accent[2], 228]
                    };
                }
            }

            // Subtle Bayer-dithered underglow inside the boss's footprint (brighter in P2/P3!).
            let phase_alpha = 68u8.saturating_add(boss_phase.saturating_mul(22));
            let cut = (2.5 + (rn * 4.5) + f64::from(boss_phase) * 1.4) as i32;
            if cut > bayer {
                [accent[0], accent[1], accent[2], phase_alpha]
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
/// World-locked charred soot & glowing ember cinder apron painted beneath a
/// burning ProdOutage `ServerRack` strictly below the 3D voxel cabinet.
pub(super) fn paint_rack_scorch_pad(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &Sim,
    cx_f: Fixed,
    cz_f: Fixed,
    clock_ms: u64,
) {
    let cx = f64::from(cx_f.to_f32());
    let cz = f64::from(cz_f.to_f32());
    let r_w = 34.0;
    let r_t = r_w * TEX_PER_WORLD;
    let inv_r_t = 1.0 / r_t;
    let flicker = ((clock_ms / 85) as i32) & 7;

    shade_floor_disc(p, cam, view, sim, cx, cz, r_w + 4.0, 2.0, |wx, wz| {
        let tx = ((wx - cx) * TEX_PER_WORLD).floor() as i32;
        let tz = ((wz - cz) * TEX_PER_WORLD).floor() as i32;
        let sx = f64::from(tx) + 0.5;
        let sz = f64::from(tz) + 0.5;
        let dist = (sx * sx + sz * sz).sqrt();
        let rn = dist * inv_r_t;
        if rn > 1.08 {
            return [0, 0, 0, 0];
        }
        let h = hash2(tx, tz);
        let bayer = bayer_at(tx, tz);
        // Jagged scorched ash perimeter dithered via Bayer 4x4.
        let edge = 0.84 + f64::from(h & 7) * 0.03;
        if rn > edge {
            return [0, 0, 0, 0];
        }
        if rn > 0.58 {
            let fade = ((edge - rn) / (edge - 0.58)).clamp(0.0, 1.0);
            if f64::from(bayer) > fade * 15.0 {
                return [0, 0, 0, 0];
            }
            return [16, 12, 18, 178];
        }
        // Inner molten slag cracks pulsing softly around the cabinet plinth.
        let crack = ((tx ^ tz) & 7) == 0 && ((h as i32 + flicker) & 3) == 0;
        if crack && rn > 0.24 {
            [248, 134, 42, 215]
        } else if (h & 3) == 0 {
            [26, 18, 22, 205]
        } else {
            [18, 14, 20, 198]
        }
    });
}

/// World-locked Bayer 4×4 radial `ProdOutage` blackout overlay.
///
/// Smoothly carves circular lit pools around the player AND every active
/// `ServerRack` so the real 3D voxel cabinet, scorched ash base, and tactical
/// floor rollback ring remain crisp and readable inside the blackout.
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

    // Collect up to 6 active ServerRack light pools so the single blackout pass punches
    // generous warm circular firelight (or cool emerald) holes around each 3D rack.
    let mut beacons: [(f32, f32, f32, bool); 6] = [(0.0, 0.0, 0.0, false); 6];
    let mut beacon_n = 0usize;
    for node in &sim.boss_arena.nodes {
        if !node.active || node.kind != BossNodeKind::ServerRack || beacon_n >= 6 {
            continue;
        }
        let base = [fixed(node.x), fixed(10.0), fixed(node.y)];
        if let Some(sc) = project(cam, view, base)
            && on_screen(view, sc)
        {
            let world_r = if node.aux >= Fixed::ONE { 112 } else { 138 };
            let br = radius_px(cam, view, base, Fixed::from_int(world_r))
                .clamp(Fixed::from_int(52), Fixed::from_int(184));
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
    let flicker = ((((clock_ms / 75) & 3) as f32) - 1.5) * 2.2;
    // Project hero facing vector into screen space for a crisp directional flashlight cone!
    let aim_ang = sim.player.facing;
    let aim_world = [
        fixed(sim.player.x + Fixed::cos_rad(aim_ang) * Fixed::from_int(140)),
        fixed(6.0),
        fixed(sim.player.y + Fixed::sin_rad(aim_ang) * Fixed::from_int(140)),
    ];
    let (cone_fx, cone_fy) = if let Some(ac) = project(cam, view, aim_world) {
        let vx = ac.x.to_f32() - pc_x;
        let vy = ac.y.to_f32() - pc_y;
        let len = (vx * vx + vy * vy).sqrt();
        if len > 2.0 {
            (vx / len, vy / len)
        } else {
            (1.0, 0.0)
        }
    } else {
        (1.0, 0.0)
    };

    p.shade_grid(view, |metrics, x0, y0, x1, y1, rgba| {
        let stride = metrics.width as usize;
        let ox = metrics.origin.x.to_f32();
        let oy = metrics.origin.y.to_f32();
        let step = metrics.step as f32;
        let p_gx = (pc_x - ox) / step;
        let p_gy = (pc_y - oy) / step;
        // Tight close-range hero halo (~115u) paired with a 385u directional flashlight cone!
        let halo_gr = (rad_f * 0.44 + flicker * 0.6) / step;
        let halo_inv_r2 = 1.0 / (halo_gr * halo_gr).max(12.0);
        let cone_reach = (rad_f * 1.48 + flicker) / step;
        let cone_inv_len = 1.0 / cone_reach.max(16.0);
        let mut b_grid: [(f32, f32, f32, bool); 6] = [(0.0, 0.0, 0.0, false); 6];
        for (i, &(bx, by, br, rep)) in beacons[..beacon_n].iter().enumerate() {
            let b_flicker = if rep { 0.0 } else { flicker * 0.9 };
            let bgr = (br + b_flicker) / step;
            b_grid[i] = (
                (bx - ox) / step,
                (by - oy) / step,
                1.0 / (bgr * bgr).max(16.0),
                rep,
            );
        }

        for gy in y0..y1 {
            let dy_p = gy as f32 - p_gy;
            let dy_p2 = dy_p * dy_p * halo_inv_r2;
            let row_start = (gy as usize * stride + x0 as usize) * 4;
            let row_end = (gy as usize * stride + x1 as usize) * 4;
            let pixels = rgba[row_start..row_end].as_chunks_mut::<4>().0;
            for (ix, dst) in pixels.iter_mut().enumerate() {
                let gx = x0 + ix as i32;
                let dx_p = gx as f32 - p_gx;
                let mut min_d2 = dx_p * dx_p * halo_inv_r2 + dy_p2;
                let mut warm_rim = false;
                let mut green_rim = false;
                let mut beam_rim = false;
                // Directional flashlight cone (`±33°` half-angle) projecting along player facing!
                let fwd = dx_p * cone_fx + dy_p * cone_fy;
                if fwd > 0.0 {
                    let fwd_n = fwd * cone_inv_len;
                    let side = (dx_p * cone_fy - dy_p * cone_fx).abs();
                    let half_w = halo_gr * 0.36 + fwd * 0.65;
                    let lat_n = side / half_w.max(1.0);
                    let cone_d2 = (fwd_n * fwd_n).max(lat_n * lat_n);
                    if cone_d2 < min_d2 {
                        min_d2 = cone_d2;
                        beam_rim = true;
                    }
                }
                for &(bgx, bgy, binv, rep) in &b_grid[..beacon_n] {
                    let dx = gx as f32 - bgx;
                    let dy = gy as f32 - bgy;
                    let d2 = (dx * dx + dy * dy) * binv;
                    if d2 < min_d2 {
                        min_d2 = d2;
                        warm_rim = !rep;
                        green_rim = rep;
                        beam_rim = false;
                    }
                }
                if min_d2 <= 0.58 {
                    continue;
                }
                // Bayer 4×4 quantized 6-band radial falloff from 0 -> 212 darkness!
                let t = ((min_d2 - 0.58) / 0.70).clamp(0.0, 1.0);
                let bayer = bayer_at(gx, gy) as f32 / 16.0;
                let tier = ((t * 6.0 + (bayer - 0.48) * 0.85).floor() as i32).clamp(0, 6);
                if tier == 0 {
                    continue;
                }
                let alpha = (tier * 35).min(212) as u8;
                let tint = if tier <= 2 && warm_rim {
                    [34, 14, 10, alpha]
                } else if tier <= 2 && green_rim {
                    [8, 24, 18, alpha]
                } else if tier <= 2 && beam_rim {
                    [26, 26, 18, alpha]
                } else {
                    [6, 7, 16, alpha]
                };
                composite(dst, tint);
            }
        }
    });
}

/// Cohesive 3D-projected pixel-art fire, rising soot smoke, short-circuit arcs,
/// hot embers, and diegetic rollback gauge mounted directly onto the real 3D
/// voxel `ServerRack` cabinet (runs both during and outside `ProdOutage` blackout).
pub(super) fn paint_server_rack_vfx(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &Sim,
    clock_ms: u64,
) {
    let f_base = (clock_ms / 34) as usize;
    for (slot, node) in sim.boss_arena.nodes.iter().enumerate() {
        if !node.active
            || node.kind != BossNodeKind::ServerRack
            || !sim.tower.live_at(node.x, node.y)
        {
            continue;
        }
        let anchor = [fixed(node.x), Fixed::from_int(18), fixed(node.y)];
        if p.occluded(anchor) {
            continue;
        }
        let Some(mid_sc) = project(cam, view, anchor) else {
            continue;
        };
        if !on_screen(view, mid_sc) {
            continue;
        }
        let sr = (radius_px(cam, view, anchor, Fixed::from_int(22)).to_int() & !1).clamp(12, 42);
        let seed = ((node.x.to_int().wrapping_mul(17) ^ node.y.to_int().wrapping_mul(31)) as u64)
            .wrapping_add(slot as u64 * 97);
        let repaired = node.aux >= Fixed::ONE;
        let repair_frac = if repaired {
            Fixed::ONE
        } else {
            (node.timer / Fixed::from_ratio(3, 2)).clamp(Fixed::ZERO, Fixed::ONE)
        };
        let hero_repairing = !repaired
            && sim.player.alive
            && crate::sim::dist(sim.player.x, sim.player.y, node.x, node.y) <= Fixed::from_int(84);

        p.with_world_depth(cam, anchor, Fixed::from_int(-18), |p| {
            // 0. Diegetic 3-bar vertical status LED column mounted on every ServerRack front bezel:
            //    visibly steps Red -> Amber -> Green as repair progress (`node.timer / 1.5s`) fills!
            if let Some(led_pt) = project(
                cam,
                view,
                [
                    fixed(node.x + Fixed::from_int(9)),
                    Fixed::from_int(22),
                    fixed(node.y - Fixed::from_int(8)),
                ],
            ) {
                let lx = (led_pt.x.to_int() & !1) - 4;
                let ly = (led_pt.y.to_int() & !1) - 10;
                // Dark steel bezel housing 3 stacked status LED bars (bottom -> mid -> top).
                p.fill(
                    Rect::new(
                        Fixed::from_int(lx - 2),
                        Fixed::from_int(ly - 2),
                        Fixed::from_int(10),
                        Fixed::from_int(22),
                    ),
                    Color::rgba(10, 12, 20, 242),
                    Fixed::ZERO,
                );
                let blink_on = ((clock_ms / 130 + slot as u64) & 1) == 0;
                let led_step = if repaired {
                    3i32
                } else if repair_frac >= Fixed::from_ratio(2, 3) {
                    2
                } else if repair_frac >= Fixed::from_ratio(1, 3) {
                    1
                } else {
                    0
                };
                for idx in 0..3i32 {
                    // `idx = 0` is bottom LED, `idx = 2` is top LED.
                    let cy = ly + (2 - idx) * 6;
                    let col = if repaired {
                        Color::rgba(72, 252, 162, 252)
                    } else if idx < led_step {
                        if led_step >= 2 {
                            Color::rgba(92, 246, 152, 248) // green
                        } else {
                            Color::rgba(255, 198, 56, 248) // amber
                        }
                    } else if idx == led_step && (hero_repairing || node.timer > Fixed::ZERO) {
                        if led_step == 2 {
                            if blink_on {
                                Color::rgba(156, 255, 204, 252)
                            } else {
                                Color::rgba(64, 232, 146, 236)
                            }
                        } else if led_step == 1 {
                            if blink_on {
                                Color::rgba(255, 232, 118, 252)
                            } else {
                                Color::rgba(255, 178, 48, 236)
                            }
                        } else if blink_on {
                            Color::rgba(255, 142, 54, 248)
                        } else {
                            Color::rgba(255, 58, 68, 236)
                        }
                    } else if blink_on {
                        Color::rgba(232, 42, 56, 228) // urgent fault red
                    } else {
                        Color::rgba(74, 18, 28, 210)
                    };
                    p.fill(
                        Rect::new(
                            Fixed::from_int(lx),
                            Fixed::from_int(cy),
                            Fixed::from_int(6),
                            Fixed::from_int(4),
                        ),
                        col,
                        Fixed::ZERO,
                    );
                    // Tiny crisp specular pip on lit green/amber LEDs.
                    if repaired || idx < led_step || (idx == led_step && hero_repairing && blink_on)
                    {
                        p.fill(
                            Rect::new(
                                Fixed::from_int(lx),
                                Fixed::from_int(cy),
                                Fixed::from_int(2),
                                Fixed::from_int(2),
                            ),
                            Color::rgba(248, 255, 248, 238),
                            Fixed::ZERO,
                        );
                    }
                }
            }

            if repaired {
                // Calm emerald coolant vapor / telemetry motes rising from the restored top fan.
                for k in 0..4u64 {
                    let life = ((clock_ms / 18 + seed + k * 23) % 92) as i32;
                    let y_w = 28 + life * 24 / 92;
                    let drift = (((life + k as i32 * 11) % 16) - 8) / 2;
                    let wx = node.x + Fixed::from_int(drift);
                    let wz = node.y + Fixed::from_int(((k as i32) - 2) * 3);
                    if let Some(pt) =
                        project(cam, view, [fixed(wx), Fixed::from_int(y_w), fixed(wz)])
                    {
                        let alpha = (210 - life * 2).clamp(32, 210) as u8;
                        let px = pt.x.to_int() & !1;
                        let py = pt.y.to_int() & !1;
                        p.fill(
                            Rect::new(
                                Fixed::from_int(px),
                                Fixed::from_int(py),
                                Fixed::from_int(2),
                                Fixed::from_int(2),
                            ),
                            Color::rgba(116, 252, 186, alpha),
                            Fixed::ZERO,
                        );
                    }
                }
                // Crisp pulsing emerald top beacon glint on the fan grille.
                if let Some(top_pt) = project(
                    cam,
                    view,
                    [fixed(node.x), Fixed::from_int(30), fixed(node.y)],
                ) {
                    let tx = top_pt.x.to_int() & !1;
                    let ty = top_pt.y.to_int() & !1;
                    let pulse = ((clock_ms / 180 + slot as u64) & 3) == 0;
                    let arm = if pulse { 6 } else { 4 };
                    p.fill(
                        Rect::new(
                            Fixed::from_int(tx - arm),
                            Fixed::from_int(ty),
                            Fixed::from_int(arm * 2 + 2),
                            Fixed::from_int(2),
                        ),
                        Color::rgba(128, 255, 196, 220),
                        Fixed::ZERO,
                    );
                    p.fill(
                        Rect::new(
                            Fixed::from_int(tx),
                            Fixed::from_int(ty - arm),
                            Fixed::from_int(2),
                            Fixed::from_int(arm * 2 + 2),
                        ),
                        Color::rgba(128, 255, 196, 220),
                        Fixed::ZERO,
                    );
                    p.fill(
                        Rect::new(
                            Fixed::from_int(tx),
                            Fixed::from_int(ty),
                            Fixed::from_int(2),
                            Fixed::from_int(2),
                        ),
                        Color::rgba(242, 255, 248, 248),
                        Fixed::ZERO,
                    );
                }
                return;
            }

            // 1. Rising 2-tone stepped pixel soot smoke column erupting above the ruptured roof fan.
            for k in 0..6u64 {
                let phase = ((clock_ms / 22 + seed * 3 + k * 16) % 96) as i32;
                let t = Fixed::from_ratio(phase, 96);
                let y_w = Fixed::from_int(32) + Fixed::from_int(40) * t;
                let sway = Fixed::sin_deg(Fixed::from_int((phase * 4 + k as i32 * 60) % 360))
                    * Fixed::from_int(8);
                let wx = node.x + sway + Fixed::from_int(((k as i32) - 2) * 3);
                let wz = node.y - Fixed::from_int(2) + Fixed::from_int(phase / 12);
                if let Some(sp) = project(cam, view, [fixed(wx), y_w, fixed(wz)]) {
                    let sz = (((sr * (36 + phase / 3) / 100) + 1) & !1).clamp(8, 20);
                    let sx = sp.x.to_int() & !1;
                    let sy = sp.y.to_int() & !1;
                    let fade = (100 - phase).clamp(0, 100);
                    let alpha = (fade * 218 / 100).clamp(0, 218) as u8;
                    if alpha > 18 {
                        // Underside lit warm amber-charcoal near the flames, cooling to dark soot higher up.
                        let warm = (44 - phase).clamp(0, 44);
                        let lit_col = Color::rgba(
                            (56 + warm * 2).min(176) as u8,
                            (46 + warm).min(98) as u8,
                            (58 + warm / 3).min(80) as u8,
                            alpha,
                        );
                        let dark_col = Color::rgba(16, 12, 22, (u16::from(alpha) * 90 / 100) as u8);
                        p.fill(
                            Rect::new(
                                Fixed::from_int(sx - sz / 2 + 2),
                                Fixed::from_int(sy - sz / 2 + 2),
                                Fixed::from_int(sz),
                                Fixed::from_int((sz - 2).max(4)),
                            ),
                            dark_col,
                            Fixed::ZERO,
                        );
                        p.fill(
                            Rect::new(
                                Fixed::from_int(sx - sz / 2),
                                Fixed::from_int(sy - sz / 2),
                                Fixed::from_int((sz - 2).max(4)),
                                Fixed::from_int((sz - 4).max(4)),
                            ),
                            lit_col,
                            Fixed::ZERO,
                        );
                    }
                }
            }

            // 2. Three staggered 3D-projected 12-frame pixel flame plumes licking from
            //    the breached front blade bay, glowing right heat louver, and ruptured top chimney!
            let flames: [([i32; 3], i32, i32, usize); 3] = [
                // Breached front-left blade cavity
                ([-8, 17, -7], 94, 122, 4),
                // Overheated right louver vent
                ([8, 21, 3], 86, 112, 8),
                // Main top chimney exhaust inferno
                ([0, 27, 0], 142, 188, 0),
            ];
            for (fi, &([ox, oy, oz], wp, hp, f_off)) in flames.iter().enumerate() {
                let world_pt = [
                    fixed(node.x + Fixed::from_int(ox)),
                    Fixed::from_int(oy),
                    fixed(node.y + Fixed::from_int(oz)),
                ];
                let Some(fp) = project(cam, view, world_pt) else {
                    continue;
                };
                let fw = (((sr * wp) / 100) & !1).clamp(12, 54);
                let fh = (((sr * hp) / 100) & !1).clamp(16, 72);
                let fx = (fp.x.to_int() & !1) - fw / 2;
                let fy = (fp.y.to_int() & !1) - fh + (fh / 6);
                let f_idx = (f_base + f_off + slot * 3 + fi) % FX_FLAME_FRAMES;
                with_pixel_fx(FX_FLAME_BASE + f_idx, |tex| {
                    p.blit(
                        Rect::new(
                            Fixed::from_int(fx),
                            Fixed::from_int(fy),
                            Fixed::from_int(fw),
                            Fixed::from_int(fh),
                        ),
                        tex,
                    );
                });
            }

            // 3. Intermittent crackling short-circuit pixel lightning arc + breach spark burst!
            let arc_cycle = ((clock_ms / 45).wrapping_add(seed)) % 13;
            if arc_cycle < 3
                && let (Some(a0), Some(a1)) = (
                    project(
                        cam,
                        view,
                        [
                            fixed(node.x - Fixed::from_int(10)),
                            Fixed::from_int(15 + (arc_cycle as i32) * 3),
                            fixed(node.y - Fixed::from_int(9)),
                        ],
                    ),
                    project(
                        cam,
                        view,
                        [
                            fixed(node.x + Fixed::from_int(10)),
                            Fixed::from_int(23 - (arc_cycle as i32) * 2),
                            fixed(node.y - Fixed::from_int(8)),
                        ],
                    ),
                )
            {
                let jitter = if (arc_cycle & 1) == 0 {
                    Fixed::from_int(6)
                } else {
                    Fixed::from_int(-6)
                };
                let mid = Point::new(
                    Fixed::from_int(((a0.x + a1.x) / 2).to_int() & !1),
                    Fixed::from_int((((a0.y + a1.y) / 2) + jitter).to_int() & !1),
                );
                for seg in [(a0, mid), (mid, a1)] {
                    p.line(
                        seg.0,
                        seg.1,
                        Color::rgba(255, 168, 52, 165),
                        Fixed::from_int(4),
                    );
                    p.line(
                        seg.0,
                        seg.1,
                        Color::rgba(148, 244, 255, 240),
                        Fixed::from_int(2),
                    );
                    p.line(seg.0, seg.1, Color::rgba(255, 255, 246, 252), Fixed::ONE);
                }
                if arc_cycle == 0 {
                    let sf = ((clock_ms / 28) as usize + slot) % crate::materials::FX_IMPACT_FRAMES;
                    let ssz = (sr & !1).clamp(14, 26);
                    let sx = (mid.x.to_int() & !1) - ssz / 2;
                    let sy = (mid.y.to_int() & !1) - ssz / 2;
                    crate::materials::with_impact_fx(false, sf, |tex| {
                        p.blit_alpha(
                            Rect::new(
                                Fixed::from_int(sx),
                                Fixed::from_int(sy),
                                Fixed::from_int(ssz),
                                Fixed::from_int(ssz),
                            ),
                            tex,
                            230,
                        );
                    });
                }
            }

            // 4. Six rising incandescent pixel embers spiraling up through the heat draft.
            for k in 0..6u64 {
                let phase = ((clock_ms / 16 + seed * 5 + k * 17) % 72) as i32;
                let ang = Fixed::from_int((phase * 7 + k as i32 * 60) % 360);
                let rad_e = Fixed::from_int(5 + (phase / 10));
                let wx = node.x + Fixed::cos_deg(ang) * rad_e;
                let wz = node.y + Fixed::sin_deg(ang) * rad_e * Fixed::from_ratio(7, 10);
                let wy = Fixed::from_int(14 + phase * 46 / 72);
                if let Some(ep) = project(cam, view, [fixed(wx), wy, fixed(wz)]) {
                    let ex = ep.x.to_int() & !1;
                    let ey = ep.y.to_int() & !1;
                    let col = if phase < 18 {
                        Color::rgba(255, 252, 214, 248)
                    } else if phase < 38 {
                        Color::rgba(255, 198, 62, 232)
                    } else if phase < 56 {
                        Color::rgba(255, 108, 38, 196)
                    } else {
                        Color::rgba(196, 46, 36, 130)
                    };
                    let ew = if phase < 26 && (k & 1) == 0 { 4 } else { 2 };
                    p.fill(
                        Rect::new(
                            Fixed::from_int(ex),
                            Fixed::from_int(ey),
                            Fixed::from_int(ew),
                            Fixed::from_int(2),
                        ),
                        col,
                        Fixed::ZERO,
                    );
                }
            }

            // 4b. Bright sizzling welding sparks & hot arc flash while player stands nearby repairing!
            if hero_repairing {
                let weld_world = [
                    fixed(node.x + Fixed::from_int(4)),
                    Fixed::from_int(18),
                    fixed(node.y - Fixed::from_int(6)),
                ];
                if let Some(wp) = project(cam, view, weld_world) {
                    let wx = wp.x.to_int() & !1;
                    let wy = wp.y.to_int() & !1;
                    let weld_flash = ((clock_ms / 32 + slot as u64) & 1) == 0;
                    // Intense white-gold welding arc hotspot on the cabinet panel.
                    p.disc(
                        wp,
                        Fixed::from_int(if weld_flash { 9 } else { 6 }),
                        Color::rgba(116, 236, 255, 132),
                    );
                    p.fill(
                        Rect::new(
                            Fixed::from_int(wx - 4),
                            Fixed::from_int(wy - 4),
                            Fixed::from_int(8),
                            Fixed::from_int(8),
                        ),
                        Color::rgba(255, 224, 96, 232),
                        Fixed::ZERO,
                    );
                    p.fill(
                        Rect::new(
                            Fixed::from_int(wx - 2),
                            Fixed::from_int(wy - 2),
                            Fixed::from_int(4),
                            Fixed::from_int(4),
                        ),
                        Color::rgba(255, 255, 248, 254),
                        Fixed::ZERO,
                    );
                    // 8 fast parabolic welding sparks spraying out from the soldering point!
                    let wt = (clock_ms / 18) as i32;
                    for k in 0..8i32 {
                        let life = (wt + k * 7 + slot as i32 * 5) % 14;
                        let ang = Fixed::from_int(((k * 43 + slot as i32 * 29 + 210) % 240) - 30);
                        let dist_s = Fixed::from_int(5 + life * 3);
                        let grav = Fixed::from_int((life * life) / 5);
                        let sx = (wp.x + Fixed::cos_deg(ang) * dist_s).to_int() & !1;
                        let sy =
                            (wp.y + Fixed::sin_deg(ang) * dist_s * Fixed::from_ratio(7, 10) + grav)
                                .to_int()
                                & !1;
                        let col = if life < 4 {
                            Color::rgba(255, 255, 244, 252)
                        } else if life < 9 {
                            Color::rgba(255, 222, 88, 238)
                        } else {
                            Color::rgba(255, 134, 42, 165)
                        };
                        let ssz = if life < 5 { 4 } else { 2 };
                        p.fill(
                            Rect::new(
                                Fixed::from_int(sx),
                                Fixed::from_int(sy),
                                Fixed::from_int(ssz),
                                Fixed::from_int(2),
                            ),
                            col,
                            Fixed::ZERO,
                        );
                    }
                    // Crisp repair-welding spark conduit linking hero -> rack!
                    let hero_w = [
                        fixed(sim.player.x),
                        Fixed::from_int(16),
                        fixed(sim.player.y),
                    ];
                    let weld_w = [fixed(node.x), Fixed::from_int(22), fixed(node.y)];
                    if let Some(hp) = project(cam, view, hero_w) {
                        p.with_segment_depth(cam, view, hero_w, weld_w, Fixed::from_int(-4), |p| {
                            p.line(
                                hp,
                                wp,
                                Color::rgba(92, 238, 255, if weld_flash { 165 } else { 96 }),
                                Fixed::from_int(2),
                            );
                            if weld_flash {
                                p.line(hp, wp, Color::rgba(248, 255, 255, 228), Fixed::ONE);
                            }
                        });
                    }
                }
            }
        });

        // 5. Crisp beveled pixel rollback progress bar floating above the chimney when repairing
        //    (steps Red -> Amber -> Emerald-Green matching the cabinet LED progression!).
        if !repaired
            && node.timer > Fixed::ZERO
            && let Some(top) = project(
                cam,
                view,
                [fixed(node.x), Fixed::from_int(54), fixed(node.y)],
            )
        {
            let bw = 38i32;
            let bh = 6i32;
            let frac = repair_frac;
            let bx = (top.x.to_int() & !1) - bw / 2;
            let by = (top.y.to_int() & !1) - 8;
            // 2px dark obsidian bezel
            p.fill(
                Rect::new(
                    Fixed::from_int(bx - 2),
                    Fixed::from_int(by - 2),
                    Fixed::from_int(bw + 4),
                    Fixed::from_int(bh + 4),
                ),
                Color::rgba(10, 12, 20, 240),
                Fixed::ZERO,
            );
            // Recessed dark track
            p.fill(
                Rect::new(
                    Fixed::from_int(bx),
                    Fixed::from_int(by),
                    Fixed::from_int(bw),
                    Fixed::from_int(bh),
                ),
                Color::rgba(28, 22, 32, 235),
                Fixed::ZERO,
            );
            let fill_w = ((Fixed::from_int(bw) * frac).to_int() & !1).clamp(0, bw);
            if fill_w > 0 {
                let (bar_col, hi_col) = if frac >= Fixed::from_ratio(2, 3) {
                    (
                        Color::rgba(62, 242, 152, 248),
                        Color::rgba(206, 255, 228, 248),
                    )
                } else if frac >= Fixed::from_ratio(1, 3) {
                    (
                        Color::rgba(255, 198, 56, 248),
                        Color::rgba(255, 244, 178, 248),
                    )
                } else {
                    (
                        Color::rgba(255, 76, 68, 248),
                        Color::rgba(255, 198, 168, 245),
                    )
                };
                p.fill(
                    Rect::new(
                        Fixed::from_int(bx),
                        Fixed::from_int(by),
                        Fixed::from_int(fill_w),
                        Fixed::from_int(bh),
                    ),
                    bar_col,
                    Fixed::ZERO,
                );
                // Top 2px sunlit specular edge
                p.fill(
                    Rect::new(
                        Fixed::from_int(bx),
                        Fixed::from_int(by),
                        Fixed::from_int(fill_w),
                        Fixed::from_int(2),
                    ),
                    hi_col,
                    Fixed::ZERO,
                );
            }
        }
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
    let pad_squash = Fixed::sin_deg(cam.pitch_deg).max(Fixed::from_ratio(34, 100));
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
    // Translucent emerald sanctuary feet halo while hero stands protected inside an ApprovalZone dome!
    if sim.player.alive && sim.player_in_approval_zone() {
        paint_zone_pad(
            p,
            cam,
            view,
            sim,
            px,
            py,
            Fixed::from_int(28),
            [132, 255, 192],
            [52, 214, 134],
            [10, 34, 24],
            None,
            false,
            clock_ms,
        );
    }
    // Warm golden uplift shimmer beneath the hero while claiming the PieChartOverlord Gold sector buff!
    if sim.player.alive && sim.boss_arena.pie.active && sim.boss_arena.pie.gold_buff_active {
        paint_zone_pad(
            p,
            cam,
            view,
            sim,
            px,
            py,
            Fixed::from_int(26),
            [255, 228, 108],
            [242, 182, 46],
            [38, 24, 10],
            None,
            true,
            clock_ms,
        );
    }
    // Subtle golden tempo halo when hero grooves inside KunIdol's moving neon stage spotlight!
    if sim.player.alive && sim.boss_arena.spotlight.active && sim.in_stage_spotlight(px, py) {
        paint_zone_pad(
            p,
            cam,
            view,
            sim,
            px,
            py,
            Fixed::from_int(25),
            [255, 242, 168],
            [96, 236, 255],
            [26, 20, 28],
            None,
            false,
            clock_ms,
        );
    }
    // Sticky amber tar boot smudges hugging hero's feet while slowed inside a ScopeCreep StickyNote patch!
    if sim.player.alive && sim.player_in_sticky_patch() && sim.dash.timer <= Fixed::ZERO {
        let cx = f64::from(px.to_f32());
        let cz = f64::from(py.to_f32());
        let r_w = 24.0;
        let inv_r_t = 1.0 / (r_w * TEX_PER_WORLD);
        let wobble = (clock_ms as f64) * 0.0024;
        shade_floor_disc(p, cam, view, sim, cx, cz, r_w + 4.0, 2.0, |wx, wz| {
            let tx = ((wx - cx) * TEX_PER_WORLD).floor() as i32;
            let tz = ((wz - cz) * TEX_PER_WORLD).floor() as i32;
            let sx = f64::from(tx) + 0.5;
            let sz = f64::from(tz) + 0.5;
            let rn = (sx * sx + sz * sz).sqrt() * inv_r_t;
            let ang = sz.atan2(sx);
            let lobe = 0.86 + 0.16 * (ang * 4.0 + wobble).sin();
            if rn > lobe || rn < 0.42 {
                return [0, 0, 0, 0];
            }
            let bayer = bayer_at(tx, tz);
            if rn > lobe - 0.12 {
                return [74, 38, 12, 212];
            }
            if bayer < 10 {
                [244, 178, 42, 168]
            } else {
                [0, 0, 0, 0]
            }
        });
    }
    // TheBurnout arena overheat warning halo around player feet (`>= 35%` warm smoke aura,
    // `>= 60%` orange slow halo, pulsing crimson alarm `>= 85%` outside an Iced Americano CoolZone).
    if sim.player_overheating() {
        let hot_slow = sim.boss_arena.heat_pct >= Fixed::from_int(60);
        let crit = sim.boss_arena.heat_pct >= Fixed::from_int(85);
        let flash = if crit {
            ((clock_ms / 90) & 1) == 0
        } else {
            ((clock_ms / 180) & 1) == 0
        };
        let cx = f64::from(px.to_f32());
        let cz = f64::from(py.to_f32());
        let r_w = if crit {
            34.0
        } else if hot_slow {
            29.0
        } else {
            25.0
        };
        let inv_r_t = 1.0 / (r_w * TEX_PER_WORLD);
        let spin = (clock_ms as f64)
            * if crit {
                0.0055
            } else if hot_slow {
                0.0032
            } else {
                0.0020
            };
        let (hi, lo) = if crit && flash {
            ([255, 224, 142, 244], [255, 58, 38, 220])
        } else if crit {
            ([255, 112, 54, 238], [214, 34, 32, 196])
        } else if hot_slow {
            ([255, 186, 74, 214], [238, 92, 36, 168])
        } else {
            ([255, 162, 62, 148], [216, 78, 34, 112])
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

/// Arena-wide NasdaqBehemoth Market-Flip (`market_flip_flash > 0`) color-inversion
/// pulse ring bursting emerald-gold when flipping to Bull Green or violent crash-crimson
/// when slamming into Bear Red!
pub(super) fn paint_nasdaq_market_flip_ground(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &Sim,
    clock_ms: u64,
) {
    if sim.boss_arena.market_flip_flash <= Fixed::ZERO {
        return;
    }
    let t_fix = (sim.boss_arena.market_flip_flash / crate::sim::MARKET_FLIP_FLASH)
        .clamp(Fixed::ZERO, Fixed::ONE);
    let tf = f64::from(t_fix.to_f32());
    let prog = 1.0 - tf;
    let bull = sim.boss_arena.nasdaq_bull;
    let (ox, oy) = sim
        .enemies
        .iter()
        .find(|e| e.alive && e.boss_role == BossRole::NasdaqBehemoth && sim.tower.live_at(e.x, e.y))
        .map_or_else(
            || {
                let (rx0, ry0, rw, rh) = sim.boss_arena_rect();
                (rx0 + rw * Fixed::HALF, ry0 + rh * Fixed::HALF)
            },
            |b| (b.x, b.y),
        );
    let cx = f64::from(ox.to_f32());
    let cz = f64::from(oy.to_f32());
    let r_w = 52.0 + prog * 420.0;
    let r_t = (r_w * TEX_PER_WORLD).max(12.0);
    let inv_r_t = 1.0 / r_t;
    let band_in = (1.0 - (24.0 / r_t).clamp(0.14, 0.42)).max(0.42);
    let tick = (clock_ms / 36) as i32;

    let (crest, hot, invert_col, dark) = if bull {
        ([64, 252, 148], [255, 246, 168], [18, 96, 58], [10, 32, 20])
    } else {
        ([255, 48, 68], [255, 232, 178], [116, 14, 28], [38, 8, 14])
    };

    shade_floor_disc(p, cam, view, sim, cx, cz, r_w + 10.0, 2.0, |wx, wz| {
        let tx = ((wx - cx) * TEX_PER_WORLD).floor() as i32;
        let tz = ((wz - cz) * TEX_PER_WORLD).floor() as i32;
        let sx = f64::from(tx) + 0.5;
        let sz = f64::from(tz) + 0.5;
        let rn = (sx * sx + sz * sz).sqrt() * inv_r_t;
        if rn > 1.04 || rn < band_in {
            return [0, 0, 0, 0];
        }
        let bayer = bayer_at(tx, tz);
        if rn > 0.995 {
            return [dark[0], dark[1], dark[2], (228.0 * tf) as u8];
        }
        if rn > 0.92 {
            // Blazing leading market-flip edge!
            let alt = ((tx + tz + tick) & 3) == 0;
            return if alt {
                [hot[0], hot[1], hot[2], (252.0 * tf) as u8]
            } else {
                [crest[0], crest[1], crest[2], (244.0 * tf) as u8]
            };
        }
        // High-contrast color-inversion checkered ticker wash trailing the shockwave crest!
        let trail = ((rn - band_in) / (0.92 - band_in).max(0.05)).clamp(0.0, 1.0);
        let checker = (((tx >> 2) + (tz >> 2) + tick) & 1) == 0;
        let cut = (trail * 14.0) as i32;
        if cut > bayer {
            if checker {
                [crest[0], crest[1], crest[2], (182.0 * tf) as u8]
            } else {
                [
                    invert_col[0],
                    invert_col[1],
                    invert_col[2],
                    (198.0 * tf) as u8,
                ]
            }
        } else {
            [0, 0, 0, 0]
        }
    });
}

/// Undefined404 corrupted mosaic floor `VoidRift` hole (`warn_timer > 0` flickering
/// checkered cyan/magenta corruption preview -> active deep pitch-black mosaic void hole
/// framed by strobing RGB glitch pixel tiles & drifting corrupted squares!).
pub(super) fn paint_void_rift_ground(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &Sim,
    rift: &crate::sim::VoidRift,
    clock_ms: u64,
) {
    if !rift.active || !sim.tower.live_at(rift.x, rift.y) {
        return;
    }
    let cx = f64::from(rift.x.to_f32());
    let cz = f64::from(rift.y.to_f32());
    let r_w = f64::from(rift.radius.to_f32()).max(20.0);
    let r_t = (r_w * TEX_PER_WORLD).max(10.0);
    let inv_r_t = 1.0 / r_t;
    let warning = rift.warn_timer > Fixed::ZERO;
    let warn_prog = if warning {
        (Fixed::ONE - (rift.warn_timer / crate::sim::VOID_RIFT_WARN))
            .clamp(Fixed::ZERO, Fixed::ONE)
            .to_f32() as f64
    } else {
        1.0
    };
    let fade_out = if !warning && rift.life < Fixed::from_ratio(1, 4) {
        (rift.life / Fixed::from_ratio(1, 4))
            .clamp(Fixed::ZERO, Fixed::ONE)
            .to_f32() as f64
    } else {
        1.0
    };
    let tick = (clock_ms / 44) as i32;
    let slow_tick = (clock_ms / 95) as i32;
    let seed = rift.x.to_int().wrapping_mul(31) ^ rift.y.to_int().wrapping_mul(73);

    shade_floor_disc(p, cam, view, sim, cx, cz, r_w + 18.0, 2.0, |wx, wz| {
        let tx = ((wx - cx) * TEX_PER_WORLD).floor() as i32;
        let tz = ((wz - cz) * TEX_PER_WORLD).floor() as i32;
        // Quantize onto 4x4 texel mosaic corruption blocks so edges read as chunky VRAM tiles!
        let bx = tx >> 2;
        let bz = tz >> 2;
        let bsx = f64::from(bx * 4 + 2);
        let bsz = f64::from(bz * 4 + 2);
        let brn = (bsx * bsx + bsz * bsz).sqrt() * inv_r_t;
        let sx = f64::from(tx) + 0.5;
        let sz = f64::from(tz) + 0.5;
        let rn = (sx * sx + sz * sz).sqrt() * inv_r_t;
        if rn > 1.28 {
            return [0, 0, 0, 0];
        }
        let tile_h = hash2(bx + seed, bz ^ (seed >> 1));
        let anim_h = hash2(bx + tick, bz ^ tick);
        let bayer = bayer_at(tx, tz);

        if warning {
            // Jittering pixelated warning rim & checkered cyan/magenta corruption preview!
            let edge_jit = (f64::from((anim_h & 7) as i32) - 3.5) * 0.022;
            let eff_rn = rn + edge_jit;
            if eff_rn > 1.08 {
                return [0, 0, 0, 0];
            }
            // Flickering checkered cyan/magenta outer preview ring (`0.84..1.05`).
            if eff_rn > 0.84 {
                if eff_rn > 1.02 || eff_rn < 0.88 {
                    return [14, 4, 24, 236];
                }
                let chk = ((bx + bz + tick) & 1) == 0;
                return if chk {
                    [56, 248, 255, 246]
                } else {
                    [255, 48, 198, 244]
                };
            }
            // Converging corruption front (`0.12 + warn_prog * 0.72`).
            let front_rn = 0.12 + warn_prog * 0.72;
            if (eff_rn - front_rn).abs() < 0.055 {
                return if ((bx + bz + tick) & 1) == 0 {
                    [248, 252, 255, 248]
                } else {
                    [255, 58, 206, 236]
                };
            }
            // Spreading checkered cyan/magenta/black corruption blocks inside the preview disc!
            if brn <= front_rn + 0.06 {
                let active_tile = (anim_h & 15) < (4 + (warn_prog * 10.0) as u32);
                if active_tile {
                    let chk = ((bx + bz + slow_tick) & 3) as u32;
                    return match chk {
                        0 => [56, 248, 255, (118.0 + warn_prog * 88.0) as u8],
                        1 => [255, 48, 198, (118.0 + warn_prog * 88.0) as u8],
                        2 => [8, 4, 16, (165.0 + warn_prog * 75.0) as u8],
                        _ => [118, 255, 72, (92.0 + warn_prog * 76.0) as u8],
                    };
                }
            }
            if bayer < (3 + (warn_prog * 5.0) as i32) {
                return [28, 8, 42, 84];
            }
            return [0, 0, 0, 0];
        }

        // ACTIVE VOID RIFT: deep pitch-black corrupted mosaic hole + strobing RGB pixel frame!
        let rim_jit = (f64::from((tile_h & 7) as i32) - 3.5) * 0.032;
        let block_edge = 0.92 + rim_jit;

        // 1. Drifting detached corrupted RGB mosaic squares just outside the void hole (`1.04..1.25`)!
        if brn > block_edge + 0.08 {
            let drift_h = hash2(bx + slow_tick, bz - slow_tick);
            if brn <= 1.24 && (drift_h & 7) == 0 {
                let a = (224.0 * fade_out) as u8;
                return match (drift_h >> 3) & 3 {
                    0 => [56, 248, 255, a],
                    1 => [255, 48, 198, a],
                    2 => [116, 255, 72, a],
                    _ => [6, 3, 12, a],
                };
            }
            return [0, 0, 0, 0];
        }

        // 2. Strobing RGB glitch pixel tile frame along the jagged mosaic hole perimeter!
        if brn >= block_edge - 0.14 {
            let border_in_tile = (tx & 3) == 0 || (tz & 3) == 0;
            if border_in_tile && (anim_h & 3) == 0 {
                return [12, 4, 22, (242.0 * fade_out) as u8];
            }
            let a = (248.0 * fade_out) as u8;
            return match (bx.wrapping_mul(3) + bz.wrapping_mul(5) + tick) & 7 {
                0 | 4 => [56, 248, 255, a], // electric cyan
                1 | 5 => [255, 48, 198, a], // glitch magenta
                2 => [116, 255, 72, a],     // corrupted acid lime
                3 => [250, 252, 255, a],    // hot VRAM white strobe
                _ => [6, 3, 14, a],         // jagged black void bite
            };
        }

        // 3. Deep pitch-black corrupted mosaic abyss interior (polar opposite of emerald ApprovalZone!).
        let dead_px = (hash2(bx + tick, bz ^ (tick * 3)) & 31) == 0 && (tx & 3) < 2 && (tz & 3) < 2;
        if dead_px {
            let a = (212.0 * fade_out) as u8;
            return match (anim_h >> 4) % 3 {
                0 => [56, 248, 255, a],
                1 => [255, 48, 198, a],
                _ => [116, 255, 72, a],
            };
        }
        // Subtle pitch-black stepped mosaic void texture so it feels like missing world tiles.
        let void_a = (252.0 * fade_out) as u8;
        if ((bx + bz) & 1) == 0 {
            [4, 2, 10, void_a]
        } else {
            [9, 4, 18, (246.0 * fade_out) as u8]
        }
    });
}

/// LegacyMonolith full-room orthogonal SQL Table-Lock Row/Column grid (`sim.boss_arena.sql_grid`):
/// - Warning (`warn_timer > 0`): crisp emerald-amber database scanline grid tracks with
///   inward-converging edge laser rails & scrolling data-cursor ticks matching `sql_grid_progress()`.
/// - Firing (`fire_flash > 0`): blinding emerald-white high-energy SQL matrix laser beams
///   spanning every locked row/column across `sim.boss_arena_rect()`.
pub(super) fn paint_sql_grid_lock_ground(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &Sim,
    clock_ms: u64,
) {
    let g = sim.boss_arena.sql_grid;
    if !g.active || g.lane_count == 0 {
        return;
    }
    let (rx0, ry0, rw, rh) = sim.boss_arena_rect();
    let rx0_f = f64::from(rx0.to_f32());
    let ry0_f = f64::from(ry0.to_f32());
    let rw_f = f64::from(rw.to_f32());
    let rh_f = f64::from(rh.to_f32());
    let hw = f64::from(g.half_width.to_f32()).max(8.0);
    let pad = 4.0;
    let count = usize::from(g.lane_count).min(3);
    let warning = g.warn_timer > Fixed::ZERO;
    let prog = f64::from(sim.sql_grid_progress().to_f32()).clamp(0.0, 1.0);
    let fire_t = if !warning {
        (g.fire_flash / crate::sim::SQL_GRID_FIRE_FLASH)
            .clamp(Fixed::ZERO, Fixed::ONE)
            .to_f32() as f64
    } else {
        0.0
    };
    if !warning && fire_t <= 0.01 {
        return;
    }
    let urgent = warning && prog > 0.72;
    let scroll = ((clock_ms / 24) as i32) % 100_000;
    let fast_scroll = ((clock_ms / 11) as i32) % 100_000;
    let tick = (clock_ms / 40) as i32;
    let y_f = Fixed::from_int(2);

    for (k, &lane) in g.lanes.iter().enumerate().take(count) {
        let lane_f = f64::from(lane.to_f32());
        let margin_fix = g.half_width + Fixed::from_int(4);
        let quad = if g.horizontal {
            let z0 = lane - margin_fix;
            let z1 = lane + margin_fix;
            [
                [fixed(rx0), y_f, fixed(z0)],
                [fixed(rx0 + rw), y_f, fixed(z0)],
                [fixed(rx0 + rw), y_f, fixed(z1)],
                [fixed(rx0), y_f, fixed(z1)],
            ]
        } else {
            let x0 = lane - margin_fix;
            let x1 = lane + margin_fix;
            [
                [fixed(x0), y_f, fixed(ry0)],
                [fixed(x1), y_f, fixed(ry0)],
                [fixed(x1), y_f, fixed(ry0 + rh)],
                [fixed(x0), y_f, fixed(ry0 + rh)],
            ]
        };

        shade_floor_quad(p, cam, view, sim, quad, 2.0, |wx, wz| {
            let (along, span, cross) = if g.horizontal {
                (wx - rx0_f, rw_f, wz - lane_f)
            } else {
                (wz - ry0_f, rh_f, wx - lane_f)
            };
            if along < 0.0 || along > span {
                return [0, 0, 0, 0];
            }
            let ac = cross.abs();
            if ac > hw + pad {
                return [0, 0, 0, 0];
            }
            let rn = ac / hw;
            let at = (along * TEX_PER_WORLD).floor() as i32;
            let ct = (cross * TEX_PER_WORLD).floor() as i32;
            let bayer = bayer_at(at, ct);

            if !warning {
                // FIRING: Blinding emerald-white high-energy SQL matrix laser beam!
                if rn > 1.03 {
                    let edge_d = (rn - 1.03) / (pad / hw);
                    return if edge_d < 1.0 && (((1.0 - edge_d) * 9.0) as i32) > bayer {
                        [10, 42, 26, (180.0 * fire_t) as u8]
                    } else {
                        [0, 0, 0, 0]
                    };
                }
                let core_half = 0.28 + 0.16 * fire_t;
                if rn <= core_half {
                    return [242, 255, 248, (252.0 * fire_t).clamp(72.0, 252.0) as u8];
                }
                // Crisp high-speed emerald-white data-bus pulse lines running along the beam!
                let on_bus = (rn - 0.56).abs() < 0.065 || (rn - 0.84).abs() < 0.055;
                if on_bus {
                    let pkt =
                        (at - fast_scroll * if (k & 1) == 0 { 1 } else { -1 }).rem_euclid(18) < 7;
                    return if pkt {
                        [236, 255, 246, (250.0 * fire_t) as u8]
                    } else {
                        [56, 252, 162, (238.0 * fire_t) as u8]
                    };
                }
                if rn > 0.93 {
                    return [12, 48, 30, (238.0 * fire_t) as u8];
                }
                // Matrix plasma interior with streaking bright binary ticks!
                let bit = (hash2(at - fast_scroll, ct) & 15) == 0;
                if bit {
                    return [218, 255, 236, (242.0 * fire_t) as u8];
                }
                return [42, 238, 146, (218.0 * fire_t).clamp(48.0, 224.0) as u8];
            }

            // WARNING: Crisp emerald-amber database scanline grid tracks + inward-converging rails!
            if rn > 1.0 {
                return [10, 28, 20, 228];
            }
            // Crisp dark-outlined outer track borders (`0.86..1.00`).
            if rn > 0.86 {
                if rn > 0.96 || rn < 0.89 {
                    return [12, 28, 20, 238];
                }
                let dash = (at - scroll).rem_euclid(14) < 9;
                if dash {
                    return if urgent && ((tick & 1) == 0) {
                        [255, 236, 138, 250]
                    } else if urgent {
                        [255, 168, 56, 246]
                    } else {
                        [76, 248, 162, 244]
                    };
                }
                return [255, 204, 68, 224];
            }

            // Inward-converging laser rails sweeping symmetrically from `rn = 0.86 -> 0.0`!
            let rail_rn = ((1.0 - prog) * 0.84).max(0.03);
            let rail_d = (rn - rail_rn).abs();
            if rail_d < 0.085 {
                return if rail_d < 0.038 {
                    if urgent {
                        [255, 250, 198, 252]
                    } else {
                        [224, 255, 240, 248]
                    }
                } else if urgent {
                    [255, 178, 58, 236]
                } else {
                    [72, 252, 164, 228]
                };
            }

            // Scrolling center-axis SQL data-cursor ticks marching along the lane!
            let cur_pos = (at - scroll * if (k & 1) == 0 { 1 } else { -1 }).rem_euclid(22);
            if rn < 0.14 && cur_pos < 8 {
                return if cur_pos < 3 {
                    [255, 246, 178, 244]
                } else {
                    [255, 206, 68, 226]
                };
            }

            // Orthogonal SQL database row/column cell scanline dividers!
            let cell_bar = at.rem_euclid(18) == 0;
            let sub_rail = (rn - 0.45).abs() < 0.035;
            if (cell_bar || sub_rail) && bayer < 11 {
                return if urgent {
                    [255, 198, 72, 152]
                } else {
                    [78, 244, 162, 136]
                };
            }

            // Clean Bayer-dithered interior emerald-amber wash intensifying cleanly with `prog`.
            let locked_band = rn >= rail_rn;
            let cut = (2.8 + prog * 5.2 + if locked_band { 2.5 } else { 0.0 }) as i32;
            if cut > bayer {
                if urgent {
                    [242, 168, 48, 108]
                } else if locked_band {
                    [44, 212, 134, 102]
                } else {
                    [28, 162, 102, 72]
                }
            } else {
                [10, 38, 26, 32]
            }
        });
    }
}
