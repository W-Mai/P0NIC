//! Hand-crafted pixel-art Boss mobility telegraphs & active kinematics:
//! - Heavy bull-rush charge runway (`AiState::Windup`) & scorched skid wake (`AiState::Dash`)
//! - Cyber-void spatial rift reality tear (`AiState::Blink`), departure dissolve, and
//!   crackling pixel plasma warp conduit
//!
//! Ground-plane graphics are rasterized directly onto the active integer voxel grid
//! (`Grid`) using exact scanline floor unprojection locked to the same `0.6` texel/world
//! density as the 48×48 concrete floor slabs — zero vector wireframes, zero smooth
//! polygons, zero per-frame heap allocation, and full 2D top-down + 3D perspective parity.

use super::floor_shader::{TEX_PER_WORLD, bayer_at, blit_floor_sprite, hash2, shade_floor_quad};
use super::*;
use crate::materials::{
    FX_DECAL_BOLT, FX_DECAL_SCORCH, FX_FLAME_BASE, FX_FLAME_FRAMES, FX_IMPACT_FRAMES,
    FX_POOF_FRAMES, FX_VORTEX_BASE, FX_VORTEX_FRAMES, PoofPalette, with_impact_fx, with_pixel_fx,
    with_poof_fx,
};
use crate::sim::{AiState, BossRole, Sim};

/// Ground-plane Boss Charge runway, active Dash scorched skid wake, and Boss Blink
/// spatial rift reality tear + crackling plasma conduit (painted strictly below 3D actors).
pub(super) fn paint_ground(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &Sim,
    clock_ms: u64,
) {
    let pad_squash = Fixed::sin_deg(cam.pitch_deg).max(Fixed::from_ratio(34, 100));
    for e in &sim.enemies {
        if !e.alive
            || e.hp <= Fixed::ZERO
            || e.stagger_timer > Fixed::ZERO
            || e.merge_frozen()
            || (!e.kind.def().boss && e.boss_role == BossRole::Standard)
        {
            continue;
        }
        let is_frog =
            e.boss_role == BossRole::Standard && e.kind == crate::data::EnemyId::MilkFrogKing;
        if is_frog {
            match e.state {
                AiState::Windup => {
                    // Right after P3 hop-1 touchdown, keep the landing crater ring rippling!
                    if e.charge_combo < e.charge_total && e.state_time < Fixed::from_ratio(7, 20) {
                        paint_frog_crater_shockwave_ground(p, cam, view, sim, e, clock_ms);
                    }
                    paint_frog_leap_windup_ground(p, cam, view, sim, e, pad_squash, clock_ms);
                }
                AiState::Dash => paint_frog_leap_dash_ground(p, cam, view, sim, e, clock_ms),
                AiState::Recover if e.state_time < Fixed::from_ratio(21, 50) => {
                    paint_frog_crater_shockwave_ground(p, cam, view, sim, e, clock_ms);
                }
                _ => {}
            }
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
    let prog = (e.state_time / e.charge_windup())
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
pub(super) fn paint_rift_fissure_shader(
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
        let is_frog =
            e.boss_role == BossRole::Standard && e.kind == crate::data::EnemyId::MilkFrogKing;
        if is_frog {
            match e.state {
                AiState::Windup => paint_frog_leap_windup_airborne(p, cam, view, e, clock_ms),
                AiState::Dash => paint_frog_leap_dash_airborne(p, cam, view, e, clock_ms),
                _ => {}
            }
            continue;
        }
        let is_kun = e.boss_role == BossRole::Standard && e.kind == crate::data::EnemyId::KunIdol;
        if is_kun {
            match e.state {
                AiState::Windup => paint_kun_shoulder_windup_airborne(p, cam, view, e, clock_ms),
                AiState::Dash => paint_kun_shoulder_dash_airborne(p, cam, view, e, clock_ms),
                AiState::Blink => paint_blink_airborne(p, cam, view, e, clock_ms),
                _ => {}
            }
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

/// KunIdol golden Iron Shoulder Check (`铁山靠`) windup: radiant golden-white aura
/// coiling on the leading shoulder + orbiting spotlight star glints!
fn paint_kun_shoulder_windup_airborne(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    e: &crate::sim::Enemy,
    clock_ms: u64,
) {
    let prog = (e.state_time / crate::sim::enemies::BOSS_CHARGE_WINDUP)
        .clamp(Fixed::ZERO, Fixed::ONE)
        .to_f32();
    let ux = e.dash_x.to_f32();
    let uy = e.dash_y.to_f32();
    let nx = -uy;
    let ny = ux;
    let er = e.radius.to_f32();
    let shoulder = [
        Fixed::from_f32(e.x.to_f32() + ux * er * 0.65 + nx * er * 0.28),
        Fixed::from_int(20),
        Fixed::from_f32(e.y.to_f32() + uy * er * 0.65 + ny * er * 0.28),
    ];
    if !p.occluded(shoulder)
        && let Some(sp) = project(cam, view, shoulder)
        && on_screen(view, sp)
    {
        let r = Fixed::from_f32(10.0 + prog * 14.0);
        let a = (110.0 + prog * 135.0).clamp(90.0, 245.0) as u8;
        p.with_world_depth(cam, shoulder, -e.radius * Fixed::from_ratio(4, 10), |p| {
            p.disc(sp, r, Color::rgba(255, 214, 72, a / 2));
            p.soft_ring(
                sp,
                r + Fixed::from_int(3),
                Color::rgba(255, 244, 168, a),
                Fixed::from_int(2),
            );
            p.disc(sp, Fixed::from_int(4), Color::rgba(255, 254, 232, a));
            // Golden 4-point stage-star cross flare on the shoulder!
            let arm = Fixed::from_f32(7.0 + prog * 11.0);
            p.line(
                Point::new(sp.x - arm, sp.y),
                Point::new(sp.x + arm, sp.y),
                Color::rgba(255, 238, 138, a),
                Fixed::from_int(2),
            );
            p.line(
                Point::new(sp.x, sp.y - arm),
                Point::new(sp.x, sp.y + arm),
                Color::rgba(255, 250, 214, a),
                Fixed::from_int(2),
            );
        });
    }
    let tick = (clock_ms / 40) as i32;
    for k in 0..5i32 {
        let ph = ((tick + k * 6) % 14) as f32 / 14.0;
        let back = er * (0.4 + ph * 1.1);
        let lat = (((k * 29 + tick * 7) % 17) as f32 - 8.0) * (er * 0.09);
        let wpt = [
            Fixed::from_f32(e.x.to_f32() - ux * back + nx * lat),
            Fixed::from_f32(10.0 + ph * 22.0),
            Fixed::from_f32(e.y.to_f32() - uy * back + ny * lat),
        ];
        if !p.occluded(wpt)
            && let Some(sp) = project(cam, view, wpt)
            && on_screen(view, sp)
        {
            let a = ((1.0 - ph) * 235.0).clamp(40.0, 235.0) as u8;
            let col = if (k & 1) == 0 {
                Color::rgba(255, 234, 112, a)
            } else {
                Color::rgba(118, 244, 255, a)
            };
            p.with_world_depth(cam, wpt, Fixed::from_int(-3), |p| {
                p.disc(sp, Fixed::from_int(2), col);
            });
        }
    }
}

/// KunIdol golden Iron Shoulder Check (`铁山靠`) active dash: golden-white shoulder
/// impact crescent + streaming neon-gold spotlight trails!
fn paint_kun_shoulder_dash_airborne(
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
    let lead = [
        Fixed::from_f32(e.x.to_f32() + ux * er * 0.78),
        Fixed::from_int(18),
        Fixed::from_f32(e.y.to_f32() + uy * er * 0.78),
    ];
    let left_wing = [
        Fixed::from_f32(e.x.to_f32() + ux * er * 0.28 + nx * er * 0.92),
        Fixed::from_int(16),
        Fixed::from_f32(e.y.to_f32() + uy * er * 0.28 + ny * er * 0.92),
    ];
    let right_wing = [
        Fixed::from_f32(e.x.to_f32() + ux * er * 0.28 - nx * er * 0.92),
        Fixed::from_int(16),
        Fixed::from_f32(e.y.to_f32() + uy * er * 0.28 - ny * er * 0.92),
    ];
    if let (Some(p0), Some(pl), Some(pr)) = (
        project(cam, view, lead),
        project(cam, view, left_wing),
        project(cam, view, right_wing),
    ) {
        p.with_segment_depth(cam, view, left_wing, lead, Fixed::from_int(-6), |p| {
            p.line(pl, p0, Color::rgba(255, 206, 62, 232), Fixed::from_int(7));
            p.line(pl, p0, Color::rgba(255, 252, 212, 245), Fixed::from_int(3));
        });
        p.with_segment_depth(cam, view, lead, right_wing, Fixed::from_int(-6), |p| {
            p.line(p0, pr, Color::rgba(255, 206, 62, 232), Fixed::from_int(7));
            p.line(p0, pr, Color::rgba(255, 252, 212, 245), Fixed::from_int(3));
        });
        p.with_world_depth(cam, lead, Fixed::from_int(-6), |p| {
            p.disc(p0, Fixed::from_int(7), Color::rgba(255, 246, 178, 240));
        });
    }
    let tick = (clock_ms / 24) as i32;
    for k in 0..8i32 {
        let phase = ((tick + k * 5) % 12) as f32 / 12.0;
        let side = if (k & 1) == 0 { 1.0f32 } else { -1.0f32 };
        let back = er * (-0.25 + phase * 2.1);
        let lat = er * side * (0.65 + phase * 0.45);
        let wpt = [
            Fixed::from_f32(e.x.to_f32() - ux * back + nx * lat),
            Fixed::from_f32(12.0 + (k % 3) as f32 * 6.0),
            Fixed::from_f32(e.y.to_f32() - uy * back + ny * lat),
        ];
        if !p.occluded(wpt)
            && let Some(sp) = project(cam, view, wpt)
            && on_screen(view, sp)
        {
            let a = ((1.0 - phase * 0.72) * 245.0).clamp(64.0, 245.0) as u8;
            let col = if (k & 1) == 0 {
                Color::rgba(255, 224, 78, a)
            } else {
                Color::rgba(92, 242, 255, a)
            };
            p.with_world_depth(cam, wpt, Fixed::from_int(-3), |p| {
                p.fill(
                    Rect::new(
                        Fixed::from_int((sp.x.to_int() & !1) - 2),
                        Fixed::from_int(sp.y.to_int() & !1),
                        Fixed::from_int(5),
                        Fixed::from_int(3),
                    ),
                    col,
                    Fixed::ZERO,
                );
            });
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
            p.with_world_depth(cam, wpt, Fixed::from_int(-3), |p| {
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
            });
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
            p.with_world_depth(cam, nose, Fixed::from_int(-8), |p| {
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
        p.with_world_depth(cam, nose, Fixed::from_int(-8), |p| {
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
            p.with_world_depth(cam, wpt, Fixed::from_int(-3), |p| {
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
            });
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
        p.with_world_depth(cam, src_body, -e.radius - Fixed::from_int(4), |p| {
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
        });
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
            p.with_world_depth(cam, dst_base, Fixed::from_int(-8), |p| {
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
            });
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
                    p.with_world_depth(cam, wpt, Fixed::from_int(-3), |p| {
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
                    });
                }
            }
            // Crackling cyan FX_IMPACT flash right at the tear belly as arrival nears!
            if prog > 0.45 {
                let fi = ((clock_ms / 28) as usize) % FX_IMPACT_FRAMES;
                let sz = (24 + (prog * 14.0) as i32) & !1;
                let sx = bx - sz / 2;
                let sy = (((by + ty) / 2) & !1) - sz / 2;
                p.with_world_depth(cam, dst_base, Fixed::from_int(-10), |p| {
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
                });
            }
        }
    }
}

/// MilkFrogKing coiled leap windup: golden-mint spring coil pad + arched dotted trajectory
/// preview to the landing spot (distinct from Butcher's red magma bull-rush carpet!).
fn paint_frog_leap_windup_ground(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &Sim,
    e: &crate::sim::Enemy,
    pad_squash: Fixed,
    clock_ms: u64,
) {
    let reach = sim.boss_charge_reach(e);
    if reach < Fixed::from_int(24) {
        return;
    }
    let prog = (e.state_time / e.charge_windup())
        .clamp(Fixed::ZERO, Fixed::ONE)
        .to_f32() as f64;
    let lx = e.x + e.dash_x * reach;
    let ly = e.y + e.dash_y * reach;

    // 1. Coiled frog-spring floor ring tightening beneath MilkFrogKing as launch nears.
    arena_sigils::paint_zone_pad(
        p,
        cam,
        view,
        sim,
        e.x,
        e.y,
        e.radius * Fixed::from_f32((1.28 - prog * 0.24) as f32),
        [255, 228, 92],
        [124, 226, 118],
        [34, 24, 12],
        Some(prog),
        false,
        clock_ms,
    );

    // 2. Crisp golden landing-zone preview pad at the exact leap touchdown spot.
    arena_sigils::paint_zone_pad(
        p,
        cam,
        view,
        sim,
        lx,
        ly,
        Fixed::from_int(112),
        [255, 218, 86],
        [226, 152, 46],
        [32, 20, 12],
        Some(prog),
        true,
        clock_ms,
    );

    // 3. Parabolic dotted flight arc from frog takeoff to landing target.
    for step in 1..=6i32 {
        let u = Fixed::from_ratio(step, 7);
        let wx = e.x + e.dash_x * reach * u;
        let wz = e.y + e.dash_y * reach * u;
        let wy = Fixed::from_int(4) + Fixed::sin_rad(u * Fixed::PI) * Fixed::from_int(38);
        if let Some(pt) = project(cam, view, [fixed(wx), wy, fixed(wz)])
            && on_screen(view, pt)
        {
            let sx = pt.x.to_int() & !1;
            let sy = pt.y.to_int() & !1;
            let a = (110.0 + prog * 125.0).clamp(90.0, 242.0) as u8;
            p.fill(
                Rect::new(
                    Fixed::from_int(sx - 4),
                    Fixed::from_int(sy - 4),
                    Fixed::from_int(8),
                    Fixed::from_int(8),
                ),
                Color::rgba(34, 22, 12, (u16::from(a) * 80 / 100) as u8),
                Fixed::ZERO,
            );
            p.fill(
                Rect::new(
                    Fixed::from_int(sx - 2),
                    Fixed::from_int(sy - 2),
                    Fixed::from_int(4),
                    Fixed::from_int(4),
                ),
                if (step & 1) == 0 {
                    Color::rgba(255, 246, 186, a)
                } else {
                    Color::rgba(255, 214, 72, a)
                },
                Fixed::ZERO,
            );
        }
    }

    // Subtle dust kickup behind crouched frog legs.
    let phase = ((clock_ms / 62) as usize) % FX_POOF_FRAMES;
    for side in [-1i32, 1i32] {
        let lat = e.radius * Fixed::from_ratio(side * 58, 100);
        let wx = e.x + (-e.dash_y) * lat;
        let wy = e.y + e.dash_x * lat;
        blit_floor_sprite(
            p,
            cam,
            view,
            [fixed(wx), Fixed::from_int(3), fixed(wy)],
            e.radius * Fixed::from_ratio(30, 100),
            pad_squash,
            120,
            |p, dst, opa| with_poof_fx(PoofPalette::Warm, phase, |tex| p.blit_alpha(dst, tex, opa)),
        );
    }
}

/// MilkFrogKing mid-air parabolic leap ground projection: subtle golden-cream trajectory
/// dust wisps beneath the soaring frog so height above ground reads unmistakably.
fn paint_frog_leap_dash_ground(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    _sim: &Sim,
    e: &crate::sim::Enemy,
    clock_ms: u64,
) {
    let leap_p =
        (e.state_time / crate::sim::enemies::BOSS_CHARGE_DURATION).clamp(Fixed::ZERO, Fixed::ONE);
    let arc = Fixed::sin_rad(leap_p * Fixed::PI);
    let squash = Fixed::sin_deg(cam.pitch_deg).max(Fixed::from_ratio(34, 100));
    if let Some(c) = project(cam, view, [fixed(e.x), Fixed::from_int(2), fixed(e.y)])
        && on_screen(view, c)
    {
        // Thin golden height-reference ring directly under the shrunken airborne shadow!
        let ring_r = radius_px(
            cam,
            view,
            [fixed(e.x), Fixed::from_int(2), fixed(e.y)],
            e.radius * (Fixed::from_ratio(105, 100) - arc * Fixed::from_ratio(48, 100)),
        );
        let a = (175 - (arc * Fixed::from_int(95)).to_int()).clamp(55, 185) as u8;
        p.pixel_ring_ellipse(
            c,
            ring_r,
            ring_r * squash,
            Color::rgba(255, 224, 96, a),
            Fixed::from_int(2),
        );
    }
    // Two faint trailing takeoff dust wisps receding behind the frog on the ground.
    let tick = (clock_ms / 45) as i32;
    for k in 1..=3i32 {
        let back = e.radius * Fixed::from_ratio(k * 55, 100);
        let wx = e.x - e.dash_x * back;
        let wz = e.y - e.dash_y * back;
        if let Some(dp) = project(cam, view, [fixed(wx), Fixed::from_int(2), fixed(wz)]) {
            let sx = dp.x.to_int() & !1;
            let sy = dp.y.to_int() & !1;
            let a = (150 - k * 34 + ((tick + k) & 1) * 18).clamp(32, 165) as u8;
            p.fill(
                Rect::new(
                    Fixed::from_int(sx - 4),
                    Fixed::from_int(sy - 2),
                    Fixed::from_int(8),
                    Fixed::from_int(4),
                ),
                Color::rgba(255, 228, 134, a),
                Fixed::ZERO,
            );
        }
    }
}

/// Crisp expanding golden landing-crater shockwave ring & radial floor fractures right after
/// MilkFrogKing slams down from its parabolic leap!
fn paint_frog_crater_shockwave_ground(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &Sim,
    e: &crate::sim::Enemy,
    _clock_ms: u64,
) {
    let dur = Fixed::from_ratio(21, 50); // 0.42s
    let prog = (e.state_time / dur).clamp(Fixed::ZERO, Fixed::ONE);
    let fade = Fixed::ONE - prog;
    let wave_r = e.radius * Fixed::from_ratio(9, 10) + prog * Fixed::from_int(128);
    arena_sigils::paint_shock_band(
        p,
        cam,
        view,
        sim,
        e.x,
        e.y,
        wave_r,
        Color::rgb(255, 222, 88),
        fade,
    );
    // Secondary trailing cream-emerald seismic echo ring right inside the crater rim.
    if prog > Fixed::from_ratio(15, 100) {
        let inner_r = (wave_r * Fixed::from_ratio(68, 100)).max(Fixed::from_int(20));
        arena_sigils::paint_shock_band(
            p,
            cam,
            view,
            sim,
            e.x,
            e.y,
            inner_r,
            Color::rgb(138, 232, 122),
            fade * Fixed::from_ratio(75, 100),
        );
    }
    // 6 crisp radial crater fracture spokes around the touchdown epicenter.
    let crack_a = (fade * Fixed::from_int(215)).to_int().clamp(20, 215) as u8;
    let inner_c = e.radius * Fixed::from_ratio(45, 100);
    let outer_c = (e.radius * Fixed::from_ratio(95, 100) + prog * Fixed::from_int(62))
        .min(Fixed::from_int(138));
    for k in 0..6i32 {
        let ang = Fixed::from_int(k * 60 + 18);
        let ca = Fixed::cos_deg(ang);
        let sa = Fixed::sin_deg(ang);
        if let (Some(a), Some(b)) = (
            project(
                cam,
                view,
                [
                    fixed(e.x) + ca * inner_c,
                    Fixed::from_int(2),
                    fixed(e.y) + sa * inner_c,
                ],
            ),
            project(
                cam,
                view,
                [
                    fixed(e.x) + ca * outer_c,
                    Fixed::from_int(2),
                    fixed(e.y) + sa * outer_c,
                ],
            ),
        ) {
            p.line(a, b, Color::rgba(36, 22, 12, crack_a), Fixed::from_int(4));
            p.line(
                a,
                b,
                Color::rgba(255, 238, 146, crack_a),
                Fixed::from_int(2),
            );
        }
    }
}

fn paint_frog_leap_windup_airborne(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    e: &crate::sim::Enemy,
    clock_ms: u64,
) {
    // Coiling golden-green spring glints pulsing around MilkFrogKing's tucked thighs before jump!
    let tick = (clock_ms / 48) as i32;
    for k in 0..4i32 {
        let ang = Fixed::from_int((k * 90 + (tick * 9) % 90) % 360);
        let r = e.radius * Fixed::from_ratio(86, 100);
        let wpt = [
            fixed(e.x) + Fixed::cos_deg(ang) * r,
            Fixed::from_int(10 + ((tick + k) & 3) * 2),
            fixed(e.y) + Fixed::sin_deg(ang) * r,
        ];
        if !p.occluded(wpt)
            && let Some(sp) = project(cam, view, wpt)
            && on_screen(view, sp)
        {
            let sx = sp.x.to_int() & !1;
            let sy = sp.y.to_int() & !1;
            p.with_world_depth(cam, wpt, Fixed::from_int(-4), |p| {
                p.fill(
                    Rect::new(
                        Fixed::from_int(sx - 2),
                        Fixed::from_int(sy - 2),
                        Fixed::from_int(4),
                        Fixed::from_int(4),
                    ),
                    if (k & 1) == 0 {
                        Color::rgba(255, 242, 146, 220)
                    } else {
                        Color::rgba(128, 234, 122, 210)
                    },
                    Fixed::ZERO,
                );
            });
        }
    }
}

fn paint_frog_leap_dash_airborne(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    e: &crate::sim::Enemy,
    clock_ms: u64,
) {
    // Crisp golden-white wind slipstream ribbons trailing behind the soaring airborne frog!
    let leap_p =
        (e.state_time / crate::sim::enemies::BOSS_CHARGE_DURATION).clamp(Fixed::ZERO, Fixed::ONE);
    let height = Fixed::sin_rad(leap_p * Fixed::PI) * Fixed::from_int(44);
    let ux = e.dash_x;
    let uy = e.dash_y;
    let nx = -uy;
    let ny = ux;
    let flutter = ((clock_ms / 34) & 3) as i32;
    for side in [-1i32, 1i32] {
        let lat = e.radius * Fixed::from_ratio(side * 66, 100);
        let head_pt = [
            fixed(e.x) + nx * lat - ux * (e.radius * Fixed::from_ratio(20, 100)),
            height + Fixed::from_int(18 + flutter),
            fixed(e.y) + ny * lat - uy * (e.radius * Fixed::from_ratio(20, 100)),
        ];
        let tail_h = (height - Fixed::from_int(14)).max(Fixed::from_int(4));
        let tail_pt = [
            fixed(e.x) + nx * lat - ux * (e.radius * Fixed::from_ratio(155, 100)),
            tail_h,
            fixed(e.y) + ny * lat - uy * (e.radius * Fixed::from_ratio(155, 100)),
        ];
        if let (Some(a), Some(b)) = (project(cam, view, head_pt), project(cam, view, tail_pt)) {
            p.with_segment_depth(cam, view, head_pt, tail_pt, Fixed::from_int(-4), |p| {
                p.line(a, b, Color::rgba(255, 214, 72, 140), Fixed::from_int(4));
                p.line(a, b, Color::rgba(255, 250, 214, 215), Fixed::from_int(2));
            });
        }
    }
}
