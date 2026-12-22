//! Hand-crafted world-locked pixel-art Field Event floor warnings (`Row`,
//! `Column`, `Relay`, `Carrier`, `Echo`). Uses exact `0.6` texel/world floor
//! unprojection, Bayer 4×4 dithering, dark-outlined industrial caution rails,
//! beveled outward exit chevrons, and Tower wall/void clipping — zero flat
//! polygons or bare wireframe strokes.

use super::floor_shader::{
    TEX_PER_WORLD, bayer_at, blit_floor_sprite, hash2, shade_floor_disc, shade_floor_quad,
};
use super::*;
use crate::materials::{FX_VORTEX_BASE, FX_VORTEX_FRAMES, with_pixel_fx};
use crate::sim::{FieldEvent, RELAY_HOLD, Sim};

pub(super) const PAD: Color = Color::rgb(71, 246, 201);
pub(super) const MARK: Color = Color::rgb(227, 141, 255);
const PALE: Color = Color::rgb(237, 255, 248);

fn remaining(h: &Hazard) -> Fixed {
    (h.delay / h.total.max(Fixed::from_ratio(1, 256))).clamp(Fixed::ZERO, Fixed::ONE)
}

pub(super) fn paint(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &Sim,
    clock_ms: u64,
) {
    let pad_squash = Fixed::sin_deg(cam.pitch_deg).max(Fixed::from_ratio(34, 100));
    let scroll = ((clock_ms / 26) as i32) % 100_000;
    let tick = (clock_ms / 52) as i32;

    for h in &sim.hazards {
        let HazardKind::Field(event) = h.kind else {
            continue;
        };
        if !sim.tower.live_at(h.x, h.y) {
            continue;
        }
        let left = remaining(h).to_f32() as f64;
        let prog = 1.0 - left;

        match event {
            FieldEvent::Row(lo, hi) | FieldEvent::Column(lo, hi) => {
                let is_row = matches!(event, FieldEvent::Row(..));
                let lo_f = f64::from(lo.to_f32());
                let hi_f = f64::from(hi.to_f32());
                let mid_f = f64::from(if is_row { h.y } else { h.x }.to_f32());
                let r_w = f64::from(h.radius.to_f32());
                let pad_u = 6.0;
                let pad_v = 7.0;

                let corner = |u: f64, v: f64| -> [Fixed; 3] {
                    if is_row {
                        [
                            Fixed::from_f32(u as f32),
                            Fixed::from_int(2),
                            Fixed::from_f32((mid_f + v) as f32),
                        ]
                    } else {
                        [
                            Fixed::from_f32((mid_f + v) as f32),
                            Fixed::from_int(2),
                            Fixed::from_f32(u as f32),
                        ]
                    }
                };
                let quad = [
                    corner(lo_f - pad_u, -(r_w + pad_v)),
                    corner(hi_f + pad_u, -(r_w + pad_v)),
                    corner(hi_f + pad_u, r_w + pad_v),
                    corner(lo_f - pad_u, r_w + pad_v),
                ];

                let len_t = ((hi_f - lo_f) * TEX_PER_WORLD).max(8.0);
                let r_t = (r_w * TEX_PER_WORLD).max(6.0);
                let rail_w = 4.6;
                let inner_front = (r_t - rail_w) * left;
                let urgent = prog > 0.72;
                let flash = ((clock_ms / 60) & 1) == 0;
                let chev_spacing = 62.0; // world texels between outward exit chevrons

                shade_floor_quad(p, cam, view, sim, quad, 2.0, |wx, wz| {
                    let (u_w, v_w) = if is_row {
                        (wx - lo_f, wz - mid_f)
                    } else {
                        (wz - lo_f, wx - mid_f)
                    };
                    let tu_f = u_w * TEX_PER_WORLD;
                    let tv_f = v_w * TEX_PER_WORLD;
                    let av = tv_f.abs();
                    if tu_f < -4.0 || tu_f > len_t + 4.0 || av > r_t + 4.0 {
                        return [0, 0, 0, 0];
                    }
                    let tu = tu_f.floor() as i32;
                    let tv = tv_f.floor() as i32;
                    let bayer = bayer_at(tu, tv);

                    // 1. Grounded Bayer-dithered dark curb shadow outside the hazard lane.
                    if tu_f < 0.0 || tu_f > len_t || av > r_t {
                        let du = if tu_f < 0.0 {
                            -tu_f
                        } else if tu_f > len_t {
                            tu_f - len_t
                        } else {
                            0.0
                        };
                        let dv = (av - r_t).max(0.0);
                        let d = du.max(dv);
                        if d > 3.6 {
                            return [0, 0, 0, 0];
                        }
                        return if (((1.0 - d / 3.6) * 13.0) as i32) > bayer {
                            [18, 8, 16, 150]
                        } else {
                            [0, 0, 0, 0]
                        };
                    }

                    // 2. Industrial diagonal caution side rails + end caps.
                    let in_rail = av >= r_t - rail_w;
                    let in_end = tu_f <= 4.2 || tu_f >= len_t - 4.2;
                    if in_rail || in_end {
                        let outer_rim = av >= r_t - 1.1 || tu_f <= 1.1 || tu_f >= len_t - 1.1;
                        let inner_groove = (in_rail && av <= r_t - rail_w + 1.0)
                            || (in_end && !in_rail && (tu_f >= 3.2 && tu_f <= len_t - 3.2));
                        if outer_rim {
                            return [20, 9, 18, 242];
                        }
                        if inner_groove {
                            return [34, 14, 24, 218];
                        }
                        let stripe_c = if in_end && !in_rail {
                            tv + (scroll / 2)
                        } else {
                            tu - (scroll / 2) + if tv >= 0 { tv } else { -tv }
                        };
                        if stripe_c.rem_euclid(10) < 5 {
                            let bevel = stripe_c.rem_euclid(10) <= 1;
                            if urgent && flash && bevel {
                                return [255, 250, 206, 250];
                            }
                            return if urgent || bevel {
                                [255, 214, 108, 244]
                            } else {
                                [244, 78, 56, 236]
                            };
                        }
                        return [38, 18, 28, 232];
                    }

                    // 3. Converging incandescent gold-white pressure wave rails marching inward
                    //    from ±(r_t - rail_w) toward center `v = 0` as `left -> 0`.
                    let wave_d = (av - inner_front).abs();
                    if wave_d < 2.2 {
                        let jag = ((hash2(tu, tick) & 3) as f64) * 0.35 - 0.5;
                        let wd = (av - inner_front + jag).abs();
                        if wd < 0.95 {
                            return [255, 246, 192, 246];
                        }
                        if wd < 1.85 {
                            return [255, 142, 54, 224];
                        }
                        return [26, 10, 18, 205];
                    }

                    // 4. Beveled dark-outlined outward-pointing pixel exit chevrons along both edges
                    //    (pointing ACROSS the strip away from the center — always legible at any yaw!).
                    let lane_inner = (r_t - rail_w - 1.8).max(4.0);
                    if tu_f >= 12.0 && tu_f <= len_t - 12.0 && av >= (lane_inner - 9.5).max(2.0) {
                        let cell_u = (tu_f.rem_euclid(chev_spacing)) - chev_spacing * 0.5;
                        let tip_v = lane_inner - 0.8;
                        let back_v = tip_v - av; // 0 at outer tip, positive going inward
                        let d_chev = back_v - cell_u.abs() * 0.88;
                        if cell_u.abs() <= 7.2 && (-0.9..=5.4).contains(&d_chev) {
                            let outline = d_chev < 0.35 || d_chev > 4.2 || cell_u.abs() > 6.0;
                            if outline {
                                return [24, 10, 18, 238];
                            }
                            if d_chev < 1.9 {
                                return [255, 246, 182, 248];
                            }
                            if d_chev < 3.4 {
                                return [255, 168, 56, 240];
                            }
                            return [184, 38, 48, 226];
                        }
                    }

                    // 5. Bayer 4×4 dithered danger bed: hotter & denser outside the converging
                    //    front (`av > inner_front`), restrained translucent red inside.
                    let swept = av >= inner_front;
                    if swept {
                        let heat = 0.42 + prog * 0.42;
                        let h_cut = (heat * 16.0) as i32;
                        if (hash2(tu + tick, tv ^ tick) & 63) == 0 {
                            return [255, 222, 128, 228];
                        }
                        if h_cut > bayer + 4 {
                            [242, 68, 56, 152]
                        } else if h_cut > bayer {
                            [196, 28, 48, 126]
                        } else {
                            [96, 18, 32, 74]
                        }
                    } else {
                        let edge = (av / (r_t - rail_w).max(1.0)).clamp(0.0, 1.0);
                        let cut = (3.0 + edge * 5.0 + prog * 4.5) as i32;
                        if cut > bayer {
                            [168, 26, 46, 86]
                        } else {
                            [68, 14, 28, 38]
                        }
                    }
                });
            }
            FieldEvent::Relay(held) => {
                let cx = f64::from(h.x.to_f32());
                let cz = f64::from(h.y.to_f32());
                let r_w = f64::from(h.radius.to_f32());
                let hold_prog = (held / RELAY_HOLD).clamp(Fixed::ZERO, Fixed::ONE).to_f32() as f64;
                let r_t = (r_w * TEX_PER_WORLD).max(8.0);
                let inv_r_t = 1.0 / r_t;
                let spin = (clock_ms as f64) * 0.0024;

                shade_floor_disc(p, cam, view, sim, cx, cz, r_w + 8.0, 2.0, |wx, wz| {
                    let tx = ((wx - cx) * TEX_PER_WORLD).floor() as i32;
                    let tz = ((wz - cz) * TEX_PER_WORLD).floor() as i32;
                    let sx = f64::from(tx) + 0.5;
                    let sz = f64::from(tz) + 0.5;
                    let dist = (sx * sx + sz * sz).sqrt();
                    let rn = dist * inv_r_t;
                    if rn > 1.16 {
                        return [0, 0, 0, 0];
                    }
                    let bayer = bayer_at(tx, tz);
                    let ang = sz.atan2(sx);

                    // Outer dark contact shadow.
                    if rn > 1.0 {
                        let d = (rn - 1.0) / 0.16;
                        return if (((1.0 - d) * 12.0) as i32) > bayer {
                            [10, 24, 24, 145]
                        } else {
                            [0, 0, 0, 0]
                        };
                    }

                    // Beveled segmented pixel outer rim + clockwise expiration notches.
                    if rn > 0.87 {
                        if rn > 0.96 || rn < 0.90 {
                            return [14, 34, 36, 242];
                        }
                        let frac = ((ang + core::f64::consts::FRAC_PI_2)
                            .rem_euclid(core::f64::consts::TAU))
                            / core::f64::consts::TAU;
                        let seg = ((frac * 16.0).fract()) < 0.82;
                        if seg && frac <= left {
                            return [112, 252, 214, 248];
                        }
                        return [28, 72, 68, 205];
                    }

                    // Inner hold-progress ring (`hold_prog` fills clockwise in blazing pale mint).
                    if (0.71..=0.81).contains(&rn) {
                        let frac = ((ang + core::f64::consts::FRAC_PI_2)
                            .rem_euclid(core::f64::consts::TAU))
                            / core::f64::consts::TAU;
                        if frac <= hold_prog {
                            return if rn > 0.77 {
                                [238, 255, 248, 250]
                            } else {
                                [78, 246, 204, 238]
                            };
                        }
                        if rn > 0.79 || rn < 0.73 {
                            return [16, 44, 42, 165];
                        }
                    }

                    // Crisp dark-outlined pixel split-diamond center anchor rune.
                    let manh = sx.abs() + sz.abs();
                    if manh <= 11.5 {
                        if manh >= 9.6 {
                            return [12, 32, 34, 242];
                        }
                        if sz.abs() < 1.1 && sx.abs() < 6.5 {
                            return [238, 255, 248, 250];
                        }
                        if manh >= 6.8 {
                            return [88, 248, 208, 244];
                        }
                        return [26, 98, 92, 218];
                    }

                    // Bayer-dithered mint energy floor bed + 4 rotating corner studs.
                    let rot_a = (ang - spin).rem_euclid(core::f64::consts::FRAC_PI_2)
                        - core::f64::consts::FRAC_PI_4;
                    if (rn - 0.56).abs() < 0.09 && (rot_a * dist).abs() < 2.2 {
                        return [228, 255, 246, 240];
                    }
                    let cut = (4.0 + hold_prog * 7.5 + (1.0 - rn) * 3.0) as i32;
                    if cut > bayer {
                        [34, 188, 156, 108]
                    } else {
                        [18, 92, 82, 54]
                    }
                });
            }
            FieldEvent::Carrier(_) => {
                let cx = f64::from(h.x.to_f32());
                let cz = f64::from(h.y.to_f32());
                let r_w = f64::from(h.radius.to_f32());
                let r_t = (r_w * TEX_PER_WORLD).max(8.0);
                let inv_r_t = 1.0 / r_t;
                let spin = (clock_ms as f64) * 0.003;
                let summon_soon = sim.boss_uid.is_none() && left < 0.4;

                shade_floor_disc(p, cam, view, sim, cx, cz, r_w + 10.0, 2.0, |wx, wz| {
                    let tx = ((wx - cx) * TEX_PER_WORLD).floor() as i32;
                    let tz = ((wz - cz) * TEX_PER_WORLD).floor() as i32;
                    let sx = f64::from(tx) + 0.5;
                    let sz = f64::from(tz) + 0.5;
                    let dist = (sx * sx + sz * sz).sqrt();
                    let rn = dist * inv_r_t;
                    if rn > 1.18 {
                        return [0, 0, 0, 0];
                    }
                    let bayer = bayer_at(tx, tz);
                    let ang = sz.atan2(sx);
                    let rim = 0.96 + 0.04 * (ang * 6.0 + spin * 1.5).sin();

                    if rn > rim {
                        let d = (rn - rim) / 0.18;
                        return if (((1.0 - d) * 11.0) as i32) > bayer {
                            [22, 9, 40, 148]
                        } else {
                            [0, 0, 0, 0]
                        };
                    }

                    // Jagged dark-outlined violet-magenta countdown rim.
                    if rn > rim - 0.12 {
                        if rn > rim - 0.035 || rn < rim - 0.095 {
                            return [20, 7, 38, 245];
                        }
                        let frac = ((ang + core::f64::consts::FRAC_PI_2)
                            .rem_euclid(core::f64::consts::TAU))
                            / core::f64::consts::TAU;
                        if frac <= left {
                            return if summon_soon && ((clock_ms / 55) & 1) == 0 {
                                [246, 224, 255, 250]
                            } else {
                                [224, 118, 255, 246]
                            };
                        }
                        return [68, 24, 112, 192];
                    }

                    // Inward-pulling dimensional spoke cracks when summon is imminent.
                    if summon_soon && rn > 0.34 {
                        let spoke = ((ang + spin * 1.4).rem_euclid(core::f64::consts::FRAC_PI_4))
                            - core::f64::consts::FRAC_PI_8;
                        if (spoke * dist).abs() < 1.35 {
                            return [232, 168, 255, 225];
                        }
                    }

                    // Swirling Bayer-dithered cosmic violet interior.
                    let swirl = (ang * 3.0 + rn * 8.0 - spin * 2.2).sin();
                    let cut = (5.0 + prog * 6.0 + swirl * 3.5) as i32;
                    if cut > bayer + 3 {
                        [182, 66, 242, 132]
                    } else if cut > bayer {
                        [108, 32, 174, 102]
                    } else {
                        [34, 12, 64, 58]
                    }
                });

                // Swirling 12-frame pixel vortex at the carrier summon core!
                let vf = ((clock_ms / 34) as usize) % FX_VORTEX_FRAMES;
                let v_scale = Fixed::from_f32((0.36 + prog * 0.42) as f32);
                blit_floor_sprite(
                    p,
                    cam,
                    view,
                    [fixed(h.x), Fixed::from_int(2), fixed(h.y)],
                    h.radius * v_scale,
                    pad_squash,
                    (140.0 + prog * 95.0).clamp(120.0, 238.0) as u8,
                    |p, dst, opa| {
                        with_pixel_fx(FX_VORTEX_BASE + vf, |tex| p.blit_alpha(dst, tex, opa))
                    },
                );
            }
            FieldEvent::Echo => {
                let cx = f64::from(h.x.to_f32());
                let cz = f64::from(h.y.to_f32());
                let r_w = f64::from(h.radius.to_f32());
                let r_t = (r_w * TEX_PER_WORLD).max(8.0);
                let inv_r_t = 1.0 / r_t;

                shade_floor_disc(p, cam, view, sim, cx, cz, r_w + 8.0, 2.0, |wx, wz| {
                    let tx = ((wx - cx) * TEX_PER_WORLD).floor() as i32;
                    let tz = ((wz - cz) * TEX_PER_WORLD).floor() as i32;
                    let sx = f64::from(tx) + 0.5;
                    let sz = f64::from(tz) + 0.5;
                    let dist = (sx * sx + sz * sz).sqrt();
                    let rn = dist * inv_r_t;
                    if rn > 1.15 {
                        return [0, 0, 0, 0];
                    }
                    let bayer = bayer_at(tx, tz);

                    if rn > 1.0 {
                        let d = (rn - 1.0) / 0.15;
                        return if (((1.0 - d) * 12.0) as i32) > bayer {
                            [22, 9, 18, 150]
                        } else {
                            [0, 0, 0, 0]
                        };
                    }

                    // Outer dark-outlined crimson-amber danger boundary.
                    if rn > 0.87 {
                        if rn > 0.96 || rn < 0.90 {
                            return [24, 9, 18, 244];
                        }
                        let ang = sz.atan2(sx);
                        let notch = ((ang * 4.0 / core::f64::consts::PI).rem_euclid(1.0)) < 0.84;
                        return if notch {
                            [255, 114, 68, 246]
                        } else {
                            [62, 18, 28, 215]
                        };
                    }

                    // Converging incandescent gold-white shock ring at `rn == left`.
                    let ring_d = (rn - left).abs();
                    if ring_d < 0.085 {
                        if ring_d < 0.038 {
                            return [255, 246, 192, 250];
                        }
                        return [255, 152, 54, 228];
                    }

                    // Four cardinal pixel sight ticks pointing inward to center bullseye.
                    if (sx.abs() < 1.3 && sz.abs() > r_t * 0.45 && sz.abs() < r_t * 0.82)
                        || (sz.abs() < 1.3 && sx.abs() > r_t * 0.45 && sx.abs() < r_t * 0.82)
                    {
                        return [255, 226, 132, 232];
                    }
                    if dist < 3.6 {
                        return if dist < 2.1 {
                            [255, 244, 184, 244]
                        } else {
                            [24, 9, 18, 236]
                        };
                    }

                    // Bayer-dithered molten interior (denser outside the shrinking front).
                    let cut = if rn >= left {
                        (6.5 + prog * 7.0) as i32
                    } else {
                        (3.0 + prog * 5.0) as i32
                    };
                    if cut > bayer + 4 {
                        [244, 72, 56, 148]
                    } else if cut > bayer {
                        [196, 30, 48, 116]
                    } else {
                        [82, 16, 28, 56]
                    }
                });
            }
        }
    }
}

pub(super) fn carrier(sim: &Sim) -> Option<(u32, Fixed)> {
    sim.hazards.iter().find_map(|h| match h.kind {
        HazardKind::Field(FieldEvent::Carrier(id)) => Some((id, remaining(h))),
        _ => None,
    })
}

pub(super) fn target(p: &mut ArenaPainter<'_, '_>, at: Point, left: Fixed) {
    let f = Fixed::from_int;
    rooms::symbol(p, at, [8, 28, 34, 93, 34, 28, 8], MARK);
    p.fill(
        Rect::new(at.x - f(9), at.y + f(9), f(18) * left, f(2)),
        PALE,
        Fixed::ZERO,
    );
}
