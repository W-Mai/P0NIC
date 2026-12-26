//! Arena effects, painted above the voxel stage: hazards,
//! pickups, projectiles, enemy / boss health bars, hit sparks, shockwave rings,
//! chain lightning, damage numbers and screen flashes. Reads persistent entities
//! from the simulation and transient effects from `Fx`; no per-frame allocation.

use mirui::prelude::*;
use mirui::render::command::DrawCommand;
use mirui::render::font::{Font, FontManager, FontToken};
use mirui::text::{FlowPoint, GlyphId, PositionedGlyph};
use mirui_sprite_stack::Camera;

use crate::model::{Game, fixed};
use crate::sim::{Hazard, HazardKind, PickupKind, ProjStyle};
use crate::view::arena::camera::{project, project_camera_space, to_camera};
use crate::view::arena::paint::ArenaPainter;
use crate::view::models;
mod arena_sigils;
mod field;
mod floor_shader;
mod mobility;
mod rooms;
mod sky;

/// Ground-plane effects painted at the end of [`ArenaGround`] strictly BELOW
/// the 3D `StackViewport` so floor pads, boss zones, pickups (XP gems, heals,
/// crates), death stains, spawn rings, melee sweeps, and explosion blasts never
/// overlap on top of the voxel hero or enemies.
pub fn paint_ground_fx(p: &mut ArenaPainter<'_, '_>, cam: Camera, view: Rect, game: &Game) {
    let atmo_biome = super::atmosphere::Atmosphere::biome_for_sim(&game.sim);
    game.fx
        .atmosphere
        .paint(p, cam, view, atmo_biome, game.clock_ms);
    hazards_ground(p, cam, view, &game.sim, game.clock_ms);
    world_props_ground_fx(p, cam, view, &game.sim, game.clock_ms);
    work_order_ground_beacon(p, cam, view, &game.sim, game.clock_ms);
    intern_ground_fx(p, cam, view, &game.sim, game.clock_ms);
    rooms::wiring(p, cam, view, game);
    boss_arena_ground_fx(p, cam, view, &game.sim, game.clock_ms);
    arena_sigils::paint_spell_mandala(p, cam, view, &game.sim, &game.fx, game.clock_ms);
    if !game.fx.rig.third_person {
        blueprint_graze_ring(p, cam, view, &game.sim);
    }
    let friendly_alpha = crate::settings::friendly_vfx_alpha_u8();
    p.with_alpha_scale(friendly_alpha, |p| {
        synergy_ground_fx(p, cam, view, &game.sim, game.clock_ms);
    });
    hero_invuln_ground_fx(p, cam, view, &game.sim, game.clock_ms);
    tower_spawning_ground_fx(p, cam, view, &game.sim, game.clock_ms);
    statuses_ground(p, cam, view, &game.sim, &game.fx, game.clock_ms);
    if game.held_aim().is_none() {
        ctrl_f_lock(p, cam, view, &game.sim, &game.fx);
    }
    pickups(p, cam, view, &game.sim, game.clock_ms);
    spawns(p, cam, view, &game.fx);
    deaths(p, cam, view, &game.fx);
    if game.fx.cap_live > 0 {
        p.with_alpha_scale(friendly_alpha, |p| {
            cap_hits(p, cam, view, &game.fx);
        });
    }
    if cam.focal_distance.is_none() {
        p.with_alpha_scale(friendly_alpha, |p| {
            swings(p, cam, view, &game.fx);
        });
    }
    rings_ground(p, cam, view, &game.sim, &game.fx);
    // In top-down orthographic mode actors silhouette over blasts/smoke.
    // In 3D perspective these run in `paint_airborne` with per-pixel Z-testing
    // so explosions and melee slashes occlude accurately in front of / behind bosses.
    if cam.focal_distance.is_none() {
        deaths_airborne(p, cam, view, &game.fx);
        rings_airborne(p, cam, view, &game.fx);
    }
    arena_sigils::paint_clock_warnings(p, cam, view, &game.sim, game.clock_ms);
    field::paint(p, cam, view, &game.sim, game.clock_ms);
    // Keep the committed strike above loot and blasts, below the actors.
    // It cannot lose its place in the 24 normal spawn / hazard slots.
    if let Some(mark) = intercept(&game.sim) {
        arena_sigils::paint_intercept_ring(p, cam, view, &game.sim, mark, game.clock_ms);
    } else if let Some((caster, note)) = game.sim.following_stamp() {
        arena_sigils::paint_following_stamp(p, cam, view, &game.sim, caster, note, game.clock_ms);
    }
}

pub(super) fn paint_airborne(p: &mut ArenaPainter<'_, '_>, cam: Camera, view: Rect, game: &Game) {
    if game
        .sim
        .hazards
        .iter()
        .any(|h| h.sky.is_some() || h.palm || matches!(h.kind, HazardKind::Spore))
    {
        let draw =
            |p: &mut ArenaPainter<'_, '_>| hazards_airborne(p, cam, view, &game.sim, game.clock_ms);
        let player = &game.sim.player;
        let [x, y, depth] = to_camera(cam, [player.x, Fixed::from_int(13), player.y]);
        if let Some((center, scale)) = project_camera_space(cam, view, x, y, depth) {
            p.over_subject(center, scale * 32, draw);
        } else {
            draw(p);
        }
    }
    world_props_airborne_fx(
        p,
        cam,
        view,
        &game.sim,
        game.fx.rig.third_person,
        game.clock_ms,
    );
    boss_arena_airborne_fx(
        p,
        cam,
        view,
        &game.sim,
        game.fx.rig.third_person,
        game.clock_ms,
    );
    let friendly_alpha = crate::settings::friendly_vfx_alpha_u8();
    p.with_alpha_scale(friendly_alpha, |p| {
        synergy_airborne_fx(p, cam, view, &game.sim, game.clock_ms);
    });
    third_person_aim_bracket(p, view, &game.sim, game.fx.rig.third_person);
    if cam.focal_distance.is_some() {
        p.with_alpha_scale(friendly_alpha, |p| {
            swings(p, cam, view, &game.fx);
        });
        deaths_airborne(p, cam, view, &game.fx);
        rings_airborne(p, cam, view, &game.fx);
    }
    projectiles(p, cam, view, &game.sim, game.clock_ms);
    if game.fx.enter_live > 0 {
        p.with_alpha_scale(friendly_alpha, |p| {
            enters(p, cam, view, &game.fx);
        });
    }
    statuses(p, cam, view, &game.sim, &game.fx, game.clock_ms);
    paint_reaction_callouts(p, cam, view, &game.fx);
    crate::view::arena::optics::paint_airborne_optics(p, cam, view, game);
    bits(p, cam, view, &game.fx);
    sparks(p, cam, view, &game.fx);
    chains(p, cam, view, &game.fx, game.clock_ms);
    flashes(p, view, &game.fx);
}

/// A sibling of the scaled battlefield, sharing its camera and visibility.
#[component]
pub struct ArenaReadouts {
    pub game: model!(Game),
}

#[view(component = ArenaReadouts, invalidation = Visual)]
pub fn paint_readouts(
    game: model!(component.game, watch(revision)),
    fonts: res!(FontManager),
    paint: paint!(),
) {
    let view = paint.rect();
    let cam = game.fx.camera();
    let mut p = ArenaPainter::new(paint);
    p.sight = super::visibility::Sight::new(cam, &game.sim.tower);
    rooms::label(&mut p, cam, view, game);
    interactable_beacon(&mut p, cam, view, game);
    health_bars(&mut p, cam, view, &game.sim, &game.fx, game.clock_ms);
    player_overhead_hud(&mut p, cam, view, game);
    route_bearings(&mut p, cam, view, game);
    rear_threat_arc(&mut p, cam, view, game);
    if let Some(mark) = intercept(&game.sim) {
        intercept_bearing(&mut p, cam, view, &game.sim.player, mark);
    }
    if game.damage_numbers() {
        let font = fonts.resolve(FontToken::Default.cache_key());
        numbers(&mut p, cam, view, game, &font);
    }
    if game.sim.phase == crate::sim::Phase::Arena && game.sim.player.alive {
        if game.sim.active.aim_mode == crate::sim::AimMode::Manual {
            manual_sight(&mut p, cam, view, &game.sim);
        } else if let Some(dir) = game.held_aim() {
            let touch_steer = game.input_mode == crate::input::InputMode::Touch;
            priority_sight(&mut p, cam, view, &game.sim.player, dir, touch_steer);
        }
    }
}

fn sight_bounds(view: Rect) -> [f32; 4] {
    let area = crate::ui::safe_area::current();
    [
        view.x.to_f32() + area.left as f32 + 18.0,
        view.y.to_f32() + area.top as f32 + 18.0,
        (view.x + view.w).to_f32() - area.right as f32 - 18.0,
        (view.y + view.h).to_f32() - area.bottom as f32 - 18.0,
    ]
}

/// Two short chevrons show the requested sector even when the nearest
/// available target is elsewhere. In touch twin-stick steering mode, adds a
/// crisp cyan trajectory beam projected onto the true 3D ground/reticle plane
/// so both 2D top-down and 3D over-the-shoulder shots match the exact bullet path.
fn priority_sight(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    hero: &crate::sim::Player,
    dir: crate::sim::MoveInput,
    touch_steer: bool,
) {
    let f = Fixed::from_int;
    let (start, tip, dx, dy) = if cam.focal_distance.is_some() || !cam.yaw_deg.is_zero() {
        // Rotate screen-relative aim `(right, forward)` into world `(x, z)` matching
        // `Game::camera_relative` so the 3D ground laser points along the real shot ray.
        let (sy, cy) = (Fixed::sin_deg(cam.yaw_deg), Fixed::cos_deg(cam.yaw_deg));
        let wx = dir.x * cy + dir.y * sy;
        let wz = -dir.x * sy + dir.y * cy;
        let len = (wx * wx + wz * wz).sqrt();
        if len <= Fixed::ZERO {
            return;
        }
        let ux = wx / len;
        let uz = wz / len;
        let world_start = f(18);
        let world_reach = f(if touch_steer { 165 } else { 115 });
        let y_plane = super::camera::AIM_HEIGHT;
        let a = [
            hero.x + ux * world_start,
            y_plane,
            hero.y + uz * world_start,
        ];
        let b = [
            hero.x + ux * world_reach,
            y_plane,
            hero.y + uz * world_reach,
        ];
        let Some((pa, pb)) = super::camera::project_segment(cam, view, a, b) else {
            return;
        };
        let Some((sx, sy_c, ex, ey)) = super::paint::clip_segment(
            pa.x.to_f32(),
            pa.y.to_f32(),
            pb.x.to_f32(),
            pb.y.to_f32(),
            sight_bounds(view),
        ) else {
            return;
        };
        let sdx = ex - sx;
        let sdy = ey - sy_c;
        let slen = sdx.hypot(sdy);
        if slen < 4.0 {
            return;
        }
        (
            Point::new(Fixed::from_f32(sx), Fixed::from_f32(sy_c)),
            Point::new(Fixed::from_f32(ex), Fixed::from_f32(ey)),
            Fixed::from_f32(sdx / slen),
            Fixed::from_f32(sdy / slen),
        )
    } else {
        let [x, y, depth] = to_camera(cam, [hero.x, f(14), hero.y]);
        let Some((center, scale)) = project_camera_space(cam, view, x, y, depth) else {
            return;
        };
        let reach = if touch_steer {
            (scale * 44 + f(26)).clamp(f(58), f(144))
        } else {
            (scale * 32 + f(18)).clamp(f(42), f(112))
        };
        let (dx, dy) = (dir.x, -dir.y);
        let Some((_, _, x, y)) = super::paint::clip_segment(
            center.x.to_f32(),
            center.y.to_f32(),
            (center.x + dx * reach).to_f32(),
            (center.y + dy * reach).to_f32(),
            sight_bounds(view),
        ) else {
            return;
        };
        (
            Point::new(center.x + dx * f(14), center.y + dy * f(14)),
            Point::new(Fixed::from_f32(x), Fixed::from_f32(y)),
            dx,
            dy,
        )
    };
    if touch_steer {
        p.line(start, tip, Color::rgba(20, 48, 72, 145), f(4));
        p.line(start, tip, Color::rgba(92, 238, 255, 185), f(2));
        // Small ground reticle ring at the end of the 3D/2D trajectory beam.
        p.soft_ring(tip, f(6), Color::rgba(148, 246, 255, 210), f(2));
    }
    let at = |back, side| Point::new(tip.x - dx * back - dy * side, tip.y - dy * back + dx * side);
    let palette = if touch_steer {
        [
            (10, Color::rgb(78, 218, 255)),
            (0, Color::rgb(220, 252, 255)),
        ]
    } else {
        [
            (10, Color::rgb(238, 154, 54)),
            (0, Color::rgb(255, 241, 138)),
        ]
    };
    for (back, color) in palette {
        for (width, ink) in [(6, Color::rgba(38, 19, 43, 212)), (3, color)] {
            for side in [-8, 8] {
                p.line(at(back, 0), at(back + 8, side), ink, f(width));
            }
        }
    }
}

/// Keep the crosshair in the high-resolution overlay. Only the indicator
/// stops at the edge of the safe area, never the underlying world-space ray.
fn manual_sight(p: &mut ArenaPainter<'_, '_>, cam: Camera, view: Rect, sim: &crate::sim::Sim) {
    let pos = [sim.player.x, super::camera::AIM_HEIGHT, sim.player.y];
    let target = [
        sim.active.manual_aim_x,
        super::camera::AIM_HEIGHT,
        sim.active.manual_aim_y,
    ];
    let Some((pc, aim)) = super::camera::project_segment(cam, view, pos, target) else {
        return;
    };
    let Some((_, _, x, y)) = super::paint::clip_segment(
        pc.x.to_f32(),
        pc.y.to_f32(),
        aim.x.to_f32(),
        aim.y.to_f32(),
        sight_bounds(view),
    ) else {
        return;
    };
    // Rounding each primitive down separately biases the marker up and
    // left. Share the closest grid point across the ring, ticks and dot.
    let snap = |v: f32| Fixed::from_int((v * 0.5).round() as i32 * 2);
    let ac = Point::new(snap(x), snap(y));
    p.line(pc, ac, Color::rgba(92, 236, 255, 58), Fixed::ONE);
    let r = Fixed::from_int(11);
    let tick = Fixed::from_int(5);
    let col = Color::rgba(88, 244, 255, 235);
    p.soft_ring(ac, r, col, Fixed::from_int(2));
    p.line(
        Point::new(ac.x - r - tick, ac.y),
        Point::new(ac.x - r + Fixed::from_int(2), ac.y),
        col,
        Fixed::from_int(2),
    );
    p.line(
        Point::new(ac.x + r - Fixed::from_int(2), ac.y),
        Point::new(ac.x + r + tick, ac.y),
        col,
        Fixed::from_int(2),
    );
    p.line(
        Point::new(ac.x, ac.y - r - tick),
        Point::new(ac.x, ac.y - r + Fixed::from_int(2)),
        col,
        Fixed::from_int(2),
    );
    p.line(
        Point::new(ac.x, ac.y + r - Fixed::from_int(2)),
        Point::new(ac.x, ac.y + r + tick),
        col,
        Fixed::from_int(2),
    );
    p.disc(ac, Fixed::from_int(2), Color::rgba(255, 232, 118, 250));
}

/// Widget-pixel radius of a world radius at a stage point: the scale at that
/// depth, so the size follows perspective and never the camera's heading.
fn radius_px(cam: Camera, view: Rect, base: [Fixed; 3], r: Fixed) -> Fixed {
    let [right, up, depth] = to_camera(cam, base);
    match project_camera_space(cam, view, right, up, depth) {
        Some((_, scale)) => (r * scale).max(Fixed::ONE),
        None => r.max(Fixed::ONE),
    }
}

fn on_screen(view: Rect, pt: Point) -> bool {
    let m = Fixed::from_int(96);
    pt.x >= view.x - m
        && pt.x <= view.x + view.w + m
        && pt.y >= view.y - m
        && pt.y <= view.y + view.h + m
}

/// Perspective-squashed crisp pixel-stepped floor bracket pad aligned to the
/// 2px voxel grid — replaces smooth vector `soft_ring` circles under props,
/// pedestals, and explosions.
fn pixel_floor_pad(
    p: &mut ArenaPainter<'_, '_>,
    c: Point,
    rx: Fixed,
    ry: Fixed,
    col: Color,
    thick: i32,
) {
    let cx = c.x.to_int() & !1;
    let cy = c.y.to_int() & !1;
    let hx = ((rx.to_int() + 1) & !1).max(6);
    let hy = ((ry.to_int() + 1) & !1).max(4);
    let t = (thick & !1).max(2);
    let arm_x = ((hx * 45 / 100) & !1).max(4).min(hx);
    let arm_y = ((hy * 45 / 100) & !1).max(4).min(hy);

    // Subtle dim connecting perimeter rails so the pad reads as one unified floor decal.
    let rail = Color {
        a: (u16::from(col.a) * 2 / 5) as u8,
        ..col
    };
    let x0 = cx - hx;
    let x1 = cx + hx;
    let y0 = cy - hy;
    let y1 = cy + hy;
    if hx > arm_x + 2 {
        let mid_w = (hx - arm_x) * 2;
        p.fill(
            Rect::new(
                Fixed::from_int(cx - (hx - arm_x)),
                Fixed::from_int(y0),
                Fixed::from_int(mid_w),
                Fixed::from_int(2),
            ),
            rail,
            Fixed::ZERO,
        );
        p.fill(
            Rect::new(
                Fixed::from_int(cx - (hx - arm_x)),
                Fixed::from_int(y1 - 2),
                Fixed::from_int(mid_w),
                Fixed::from_int(2),
            ),
            rail,
            Fixed::ZERO,
        );
    }
    if hy > arm_y + 2 {
        let mid_h = (hy - arm_y) * 2;
        p.fill(
            Rect::new(
                Fixed::from_int(x0),
                Fixed::from_int(cy - (hy - arm_y)),
                Fixed::from_int(2),
                Fixed::from_int(mid_h),
            ),
            rail,
            Fixed::ZERO,
        );
        p.fill(
            Rect::new(
                Fixed::from_int(x1 - 2),
                Fixed::from_int(cy - (hy - arm_y)),
                Fixed::from_int(2),
                Fixed::from_int(mid_h),
            ),
            rail,
            Fixed::ZERO,
        );
    }

    // Four bright crisp L-corner tactical brackets.
    // Top-left
    p.fill(
        Rect::new(
            Fixed::from_int(x0),
            Fixed::from_int(y0),
            Fixed::from_int(arm_x),
            Fixed::from_int(t),
        ),
        col,
        Fixed::ZERO,
    );
    p.fill(
        Rect::new(
            Fixed::from_int(x0),
            Fixed::from_int(y0),
            Fixed::from_int(t),
            Fixed::from_int(arm_y),
        ),
        col,
        Fixed::ZERO,
    );
    // Top-right
    p.fill(
        Rect::new(
            Fixed::from_int(x1 - arm_x),
            Fixed::from_int(y0),
            Fixed::from_int(arm_x),
            Fixed::from_int(t),
        ),
        col,
        Fixed::ZERO,
    );
    p.fill(
        Rect::new(
            Fixed::from_int(x1 - t),
            Fixed::from_int(y0),
            Fixed::from_int(t),
            Fixed::from_int(arm_y),
        ),
        col,
        Fixed::ZERO,
    );
    // Bottom-left
    p.fill(
        Rect::new(
            Fixed::from_int(x0),
            Fixed::from_int(y1 - t),
            Fixed::from_int(arm_x),
            Fixed::from_int(t),
        ),
        col,
        Fixed::ZERO,
    );
    p.fill(
        Rect::new(
            Fixed::from_int(x0),
            Fixed::from_int(y1 - arm_y),
            Fixed::from_int(t),
            Fixed::from_int(arm_y),
        ),
        col,
        Fixed::ZERO,
    );
    // Bottom-right
    p.fill(
        Rect::new(
            Fixed::from_int(x1 - arm_x),
            Fixed::from_int(y1 - t),
            Fixed::from_int(arm_x),
            Fixed::from_int(t),
        ),
        col,
        Fixed::ZERO,
    );
    p.fill(
        Rect::new(
            Fixed::from_int(x1 - t),
            Fixed::from_int(y1 - arm_y),
            Fixed::from_int(t),
            Fixed::from_int(arm_y),
        ),
        col,
        Fixed::ZERO,
    );
}

/// Live animated 3-segment crackling energy tether from `a` to `b` with two
/// 60 Hz travelling 4×4 pixel plasma packets racing along the conduit.
fn energy_tether(
    p: &mut ArenaPainter<'_, '_>,
    a: Point,
    b: Point,
    outer_col: Color,
    core_col: Color,
    clock_ms: u64,
    seed: u32,
) {
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let span = dx.abs().max(dy.abs());
    if span < Fixed::from_int(4) {
        return;
    }
    let jt = ((clock_ms / 28) as u32)
        .wrapping_mul(265_443_576)
        .wrapping_add(seed.wrapping_mul(1_597_334_677));
    let n = norm([dx, dy]);
    let perp = [-n[1], n[0]];
    let amp = (span * Fixed::from_ratio(7, 100)).clamp(Fixed::from_int(2), Fixed::from_int(10));
    let s1 = if (jt & 1) == 0 { amp } else { -amp };
    let s2 = if ((jt >> 3) & 1) == 0 {
        -amp * Fixed::from_ratio(8, 10)
    } else {
        amp * Fixed::from_ratio(8, 10)
    };
    let m1 = Point::new(a.x + dx / 3 + perp[0] * s1, a.y + dy / 3 + perp[1] * s1);
    let m2 = Point::new(
        a.x + dx * 2 / 3 + perp[0] * s2,
        a.y + dy * 2 / 3 + perp[1] * s2,
    );
    let pts = [a, m1, m2, b];
    for seg in 0..3 {
        p.line(pts[seg], pts[seg + 1], outer_col, Fixed::from_int(4));
        p.line(pts[seg], pts[seg + 1], core_col, Fixed::ONE);
    }
    // Two smooth 60Hz pixel plasma packets streaming from `a` toward `b`!
    let base_phase = ((clock_ms / 16) + u64::from(seed) * 29) % 100;
    for k in 0..2u64 {
        let ph = ((base_phase + k * 50) % 100) as i32;
        let (seg_idx, local_t) = if ph < 33 {
            (0usize, Fixed::from_ratio(ph, 33))
        } else if ph < 66 {
            (1usize, Fixed::from_ratio(ph - 33, 33))
        } else {
            (2usize, Fixed::from_ratio(ph - 66, 34))
        };
        let p0 = pts[seg_idx];
        let p1 = pts[seg_idx + 1];
        let px = ((p0.x + (p1.x - p0.x) * local_t).to_int() & !1) - 2;
        let py = ((p0.y + (p1.y - p0.y) * local_t).to_int() & !1) - 2;
        p.fill(
            Rect::new(
                Fixed::from_int(px),
                Fixed::from_int(py),
                Fixed::from_int(4),
                Fixed::from_int(4),
            ),
            core_col,
            Fixed::ZERO,
        );
    }
}

/// Ground-plane prop & pedestal tactical pads (painted below 3D actors).
fn world_props_ground_fx(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &crate::sim::Sim,
    clock_ms: u64,
) {
    use crate::sim::{OfferKind, PropKind};

    let pulse = ((clock_ms / 24) % 40) as i32;
    let bob = Fixed::from_int(20 - (pulse - 20).abs()) * Fixed::from_ratio(1, 4);
    let pad_squash = Fixed::sin_deg(cam.pitch_deg).max(Fixed::from_ratio(34, 100));

    for prop in &sim.world_props.props {
        if !prop.active || !sim.tower.live_at(prop.x, prop.y) {
            continue;
        }
        let base = [fixed(prop.x), Fixed::from_int(2), fixed(prop.y)];
        if p.occluded(base) {
            continue;
        }
        let Some(c) = project(cam, view, base) else {
            continue;
        };
        if !on_screen(view, c) {
            continue;
        }
        let r = radius_px(cam, view, base, fixed(prop.radius));
        match prop.kind {
            PropKind::ExplosiveBattery => {
                if prop.timer > Fixed::ZERO {
                    let prog = (Fixed::ONE - (prop.timer / Fixed::from_ratio(13, 10)))
                        .clamp(Fixed::ZERO, Fixed::ONE)
                        .to_f32() as f64;
                    arena_sigils::paint_zone_pad(
                        p,
                        cam,
                        view,
                        sim,
                        prop.x,
                        prop.y,
                        Fixed::from_int(128),
                        [255, 92, 68],
                        [218, 42, 48],
                        [30, 10, 18],
                        Some(prog),
                        false,
                        clock_ms,
                    );
                    let pr = r * Fixed::from_ratio(13, 10) + bob;
                    pixel_floor_pad(p, c, pr, pr * pad_squash, Color::rgba(255, 224, 88, 245), 2);
                } else {
                    let pr = r * Fixed::from_ratio(11, 10);
                    pixel_floor_pad(p, c, pr, pr * pad_squash, Color::rgba(255, 168, 62, 130), 2);
                }
            }
            PropKind::LootServerBlue => {
                let pr = r * Fixed::from_ratio(11, 10);
                pixel_floor_pad(p, c, pr, pr * pad_squash, Color::rgba(92, 228, 255, 145), 2);
            }
            PropKind::CoffeeMachine => {
                let pr = r * Fixed::from_ratio(115, 100);
                pixel_floor_pad(p, c, pr, pr * pad_squash, Color::rgba(224, 152, 78, 132), 2);
                pixel_floor_pad(
                    p,
                    c,
                    r * Fixed::from_ratio(86, 100),
                    r * Fixed::from_ratio(86, 100) * pad_squash,
                    Color::rgba(255, 212, 128, 86),
                    1,
                );
            }
            PropKind::OilDrum => {
                let pr = r * Fixed::from_ratio(115, 100);
                pixel_floor_pad(p, c, pr, pr * pad_squash, Color::rgba(244, 118, 48, 142), 2);
            }
            PropKind::CryoTank => {
                let pr = r * Fixed::from_ratio(115, 100);
                pixel_floor_pad(p, c, pr, pr * pad_squash, Color::rgba(86, 226, 255, 146), 2);
            }
            PropKind::WaterDispenser => {
                let pr = r * Fixed::from_ratio(112, 100);
                pixel_floor_pad(p, c, pr, pr * pad_squash, Color::rgba(96, 204, 244, 128), 2);
            }
            PropKind::VendingShredder => {
                let pr = r * Fixed::from_ratio(11, 10);
                pixel_floor_pad(
                    p,
                    c,
                    pr,
                    pr * pad_squash,
                    Color::rgba(222, 138, 255, 150),
                    2,
                );
            }
            PropKind::PerformanceRoulette => {
                let pr = r * Fixed::from_ratio(128, 100) + bob * Fixed::HALF;
                let col = if prop.hits >= 2 {
                    Color::rgba(148, 128, 118, 95)
                } else {
                    Color::rgba(255, 198, 56, 185)
                };
                pixel_floor_pad(p, c, pr, pr * pad_squash, col, 2);
                if prop.hits < 2 {
                    pixel_floor_pad(
                        p,
                        c,
                        r * Fixed::from_ratio(96, 100),
                        r * Fixed::from_ratio(96, 100) * pad_squash,
                        Color::rgba(242, 74, 108, 125),
                        1,
                    );
                }
            }
            PropKind::RefactorTerminal => {
                let pr = r * Fixed::from_ratio(126, 100) + bob * Fixed::HALF;
                let col = if prop.hits >= 2 {
                    Color::rgba(116, 138, 152, 95)
                } else {
                    Color::rgba(76, 242, 212, 180)
                };
                pixel_floor_pad(p, c, pr, pr * pad_squash, col, 2);
                if prop.hits < 2 {
                    pixel_floor_pad(
                        p,
                        c,
                        r * Fixed::from_ratio(92, 100),
                        r * Fixed::from_ratio(92, 100) * pad_squash,
                        Color::rgba(128, 214, 255, 118),
                        1,
                    );
                }
            }
            PropKind::InternDesk => {
                let pr = r * Fixed::from_ratio(126, 100) + bob * Fixed::HALF;
                let col = if prop.hits >= 1 {
                    Color::rgba(126, 148, 132, 95)
                } else {
                    Color::rgba(104, 246, 168, 185)
                };
                pixel_floor_pad(p, c, pr, pr * pad_squash, col, 2);
                if prop.hits == 0 {
                    pixel_floor_pad(
                        p,
                        c,
                        r * Fixed::from_ratio(94, 100),
                        r * Fixed::from_ratio(94, 100) * pad_squash,
                        Color::rgba(255, 224, 118, 120),
                        1,
                    );
                }
            }
            PropKind::Shopkeeper => {
                let pr = r * Fixed::from_ratio(13, 10);
                pixel_floor_pad(p, c, pr, pr * pad_squash, Color::rgba(92, 236, 224, 180), 2);
            }
            PropKind::GlitchRift => {
                mobility::paint_rift_fissure_shader(
                    p,
                    cam,
                    view,
                    sim,
                    f64::from(prop.x.to_f32()),
                    f64::from(prop.y.to_f32()),
                    f64::from(prop.radius.to_f32()) * 1.42,
                    0.75,
                    true,
                    clock_ms,
                );
                let vf = ((clock_ms / 34) as usize) % crate::materials::FX_VORTEX_FRAMES;
                floor_shader::blit_floor_sprite(
                    p,
                    cam,
                    view,
                    base,
                    prop.radius * Fixed::from_ratio(115, 100),
                    pad_squash,
                    225,
                    |p, dst, opa| {
                        crate::materials::with_pixel_fx(
                            crate::materials::FX_VORTEX_BASE + vf,
                            |tex| p.blit_alpha(dst, tex, opa),
                        )
                    },
                );
            }
            PropKind::ElevatorPortal => {
                let pr = r * Fixed::from_ratio(14, 10) + bob;
                pixel_floor_pad(p, c, pr, pr * pad_squash, Color::rgba(255, 214, 78, 240), 4);
                let ir = r * Fixed::from_ratio(9, 10);
                pixel_floor_pad(p, c, ir, ir * pad_squash, Color::rgba(76, 238, 186, 195), 2);
            }
            PropKind::TaintedCloset => {
                let pr = r * Fixed::from_ratio(14, 10) + bob;
                pixel_floor_pad(p, c, pr, pr * pad_squash, Color::rgba(248, 66, 156, 235), 4);
            }
            _ => {}
        }
    }

    // Rarity pixel floor pads, vertical backdrop light column, and focus bracket for 3D Pedestals.
    let nearest = sim.nearest_pedestal();
    for (pi, ped) in sim.world_props.pedestals.iter().enumerate() {
        if !sim.pedestal_visible(ped) {
            continue;
        }
        let base = [fixed(ped.x), Fixed::from_int(2), fixed(ped.y)];
        if p.occluded(base) {
            continue;
        }
        let Some(c) = project(cam, view, base) else {
            continue;
        };
        if !on_screen(view, c) {
            continue;
        }
        let r = radius_px(cam, view, base, Fixed::from_int(24));
        let glow = if ped.is_angel {
            Color::rgba(255, 242, 158, 240)
        } else if ped.is_vault {
            Color::rgba(255, 196, 68, 240)
        } else {
            match ped.kind {
                OfferKind::Middleware(_, _) => Color::rgba(186, 126, 255, 235),
                OfferKind::ActiveArtifact(_) => Color::rgba(92, 236, 255, 235),
                OfferKind::Weapon(_, t) | OfferKind::Item(_, t) if t >= 4 => {
                    Color::rgba(255, 192, 62, 235)
                }
                OfferKind::Weapon(_, 3) | OfferKind::Item(_, 3) => Color::rgba(176, 118, 255, 230),
                OfferKind::Weapon(_, 2) | OfferKind::Item(_, 2) => Color::rgba(92, 186, 255, 230),
                _ => Color::rgba(116, 232, 156, 225),
            }
        };
        let pr = r * Fixed::from_ratio(11, 10);
        pixel_floor_pad(p, c, pr, pr * pad_squash, glow, 2);
        if let Some(beam_top) =
            project(cam, view, [fixed(ped.x), Fixed::from_int(42), fixed(ped.y)])
        {
            let bx = (c.x.to_int() & !1) - 4;
            let top_y = beam_top.y.to_int() & !1;
            let bot_y = c.y.to_int() & !1;
            if bot_y > top_y {
                p.fill(
                    Rect::new(
                        Fixed::from_int(bx),
                        Fixed::from_int(top_y),
                        Fixed::from_int(8),
                        Fixed::from_int(bot_y - top_y),
                    ),
                    Color { a: 46, ..glow },
                    Fixed::ZERO,
                );
            }
        }
        if nearest == Some(pi) {
            let fr = r * Fixed::from_ratio(145, 100) + bob;
            pixel_floor_pad(
                p,
                c,
                fr,
                fr * pad_squash,
                Color::rgba(255, 248, 178, 245),
                4,
            );
        }
    }
}

/// Pulsing amber-gold & alert-red double-ring pixel terminal beacon for an active
/// Tower Work Order incident (Spec 03 §3.1). Visible in both 2D top-down & 3D OTS.
fn work_order_ground_beacon(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &crate::sim::Sim,
    clock_ms: u64,
) {
    if sim.mode != crate::sim::RunMode::Tower
        || !sim.tower.active
        || !sim.work_order.active
        || sim.work_order.resolved
    {
        return;
    }
    let wo = sim.work_order;
    if !sim.tower.live_at(wo.x, wo.y) {
        return;
    }
    let base = [fixed(wo.x), Fixed::from_int(2), fixed(wo.y)];
    if p.occluded(base) {
        return;
    }
    let Some(c) = project(cam, view, base) else {
        return;
    };
    if !on_screen(view, c) {
        return;
    }

    let pad_squash = Fixed::sin_deg(cam.pitch_deg).max(Fixed::from_ratio(34, 100));
    let r = radius_px(cam, view, base, Fixed::from_int(26))
        .clamp(Fixed::from_int(14), Fixed::from_int(44));
    let pulse = ((clock_ms / 22) % 40) as i32;
    let wave = 20 - (pulse - 20).abs();
    let bob = Fixed::from_int(wave) * Fixed::from_ratio(1, 3);

    // Soft warm amber + alert-red floor halo.
    let halo_r = r * Fixed::from_ratio(148, 100) + bob * Fixed::HALF;
    p.ellipse(
        c,
        halo_r,
        halo_r * pad_squash,
        Color::rgba(255, 182, 54, 34),
    );
    let core_r = r * Fixed::from_ratio(88, 100);
    p.ellipse(c, core_r, core_r * pad_squash, Color::rgba(248, 76, 84, 46));

    // Outer pulsing amber-gold & inner alert-red double-ring floor pads.
    let outer_r = r * Fixed::from_ratio(140, 100) + bob;
    let outer_a = (182 + wave * 3).min(248) as u8;
    pixel_floor_pad(
        p,
        c,
        outer_r,
        outer_r * pad_squash,
        Color::rgba(255, 204, 68, outer_a),
        4,
    );
    let inner_r = r * Fixed::from_ratio(92, 100);
    let inner_a = (168 + (20 - wave) * 3).min(242) as u8;
    pixel_floor_pad(
        p,
        c,
        inner_r,
        inner_r * pad_squash,
        Color::rgba(248, 72, 82, inner_a),
        2,
    );

    // Subtle vertical holo-column so the beacon reads crisply in 3D OTS.
    if let Some(beam_top) = project(cam, view, [fixed(wo.x), Fixed::from_int(38), fixed(wo.y)]) {
        let cx = c.x.to_int() & !1;
        let top_y = beam_top.y.to_int() & !1;
        let bot_y = c.y.to_int() & !1;
        if bot_y > top_y {
            let h = bot_y - top_y;
            p.fill(
                Rect::new(
                    Fixed::from_int(cx - 5),
                    Fixed::from_int(top_y),
                    Fixed::from_int(10),
                    Fixed::from_int(h),
                ),
                Color::rgba(255, 198, 72, 42),
                Fixed::ZERO,
            );
            p.fill(
                Rect::new(
                    Fixed::from_int(cx - 2),
                    Fixed::from_int(top_y),
                    Fixed::from_int(4),
                    Fixed::from_int(h),
                ),
                Color::rgba(255, 92, 92, 54),
                Fixed::ZERO,
            );
        }
    }

    // Crisp floating 7x7 pixel terminal work-order badge (`!` frame) bobbing above the pad.
    const WORK_ORDER_ICON: [u8; 7] = [
        0b0111110, 0b1001001, 0b1001001, 0b1001001, 0b1000001, 0b1001001, 0b0111110,
    ];
    let hover_y = Fixed::from_int(18) + Fixed::from_int(wave) * Fixed::from_ratio(1, 5);
    if let Some(badge) = project(cam, view, [fixed(wo.x), hover_y, fixed(wo.y)]) {
        let bx = (badge.x.to_int() & !1) - 10;
        let by = (badge.y.to_int() & !1) - 10;
        p.fill(
            Rect::new(
                Fixed::from_int(bx),
                Fixed::from_int(by),
                Fixed::from_int(20),
                Fixed::from_int(20),
            ),
            Color::rgba(255, 204, 68, outer_a),
            Fixed::ZERO,
        );
        let icon_col = if wave > 10 {
            Color::rgb(255, 212, 74)
        } else {
            Color::rgb(255, 114, 96)
        };
        rooms::symbol(
            p,
            Point::new(Fixed::from_int(bx + 10), Fixed::from_int(by + 10)),
            WORK_ORDER_ICON,
            icon_col,
        );
    }
}

/// Elevated prop & elemental FX painted above the 3D stage (rising flames/steam/ice,
/// destructible prop damage bars at y=38, and 3D cracked-wall neon chevrons).
fn world_props_airborne_fx(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &crate::sim::Sim,
    third_person: bool,
    clock_ms: u64,
) {
    use crate::sim::{PropKind, SurfaceKind, TOWER_COLS, TOWER_ROWS, TOWER_TILE, TileKind};

    let pulse = ((clock_ms / 24) % 40) as i32;
    let bob = Fixed::from_int(20 - (pulse - 20).abs()) * Fixed::from_ratio(1, 4);

    // 1. Rising 3D airborne elemental details ONLY (ground-plane liquid puddles
    //    render in `ground.rs::elemental_surfaces` strictly BELOW walls, shadows
    //    and `StackViewport` so puddles never obscure the 3D hero or enemies!).
    let anim_deg = ((clock_ms / 16) % 360) as i32;
    for patch in &sim.world_props.patches {
        if !patch.active || !sim.tower.live_at(patch.x, patch.y) {
            continue;
        }
        let has_airborne = matches!(
            patch.kind,
            SurfaceKind::BurningOil | SurfaceKind::SteamMist | SurfaceKind::IcedAmericano
        ) || patch.shock_flash > Fixed::ZERO;
        if !has_airborne {
            continue;
        }
        let base = [fixed(patch.x), Fixed::ONE, fixed(patch.y)];
        if p.occluded(base) {
            continue;
        }
        let Some(c) = project(cam, view, base) else {
            continue;
        };
        let rx = radius_px(cam, view, base, fixed(patch.radius));
        let pad = rx + Fixed::from_int(32);
        if c.x + pad < view.x
            || c.x - pad > view.x + view.w
            || c.y + pad < view.y
            || c.y - pad > view.y + view.h
        {
            continue;
        }
        let seed = ((patch.x.to_int().unsigned_abs().wrapping_mul(73))
            ^ (patch.y.to_int().unsigned_abs().wrapping_mul(151))) as i32;
        match patch.kind {
            SurfaceKind::BurningOil => {
                // Silky 12-frame (~28 FPS) dancing pixel flames (`FX_FLAME_BASE`) + continuous 60Hz breathing!
                let frame_base = (clock_ms / 36) as usize;
                let flames = if rx >= Fixed::from_int(42) {
                    5i32
                } else {
                    3i32
                };
                for k in 0..flames {
                    let a = Fixed::from_int((seed + k * (360 / flames)) % 360);
                    let d = fixed(patch.radius) * Fixed::from_ratio(22 + (k * 17) % 44, 100);
                    let fx = base[0] + Fixed::cos_deg(a) * d;
                    let fz = base[2] + Fixed::sin_deg(a) * d;
                    let fwpt = [fx, Fixed::from_int(2), fz];
                    if let Some(fb) = project(cam, view, fwpt) {
                        let breath = Fixed::sin_deg(Fixed::from_int(
                            (((clock_ms / 2) as i32) + k * 73 + seed) % 360,
                        ));
                        let fh = (((rx * Fixed::from_ratio(48 + (k & 1) * 14, 100) + breath * 2)
                            .to_int()
                            + 1)
                            & !1)
                            .clamp(22, 40);
                        let fw = ((fh * 3 / 4) & !1).max(16);
                        let bx = fb.x.to_int() & !1;
                        let by = fb.y.to_int() & !1;
                        let f_idx = (frame_base + k as usize * 3 + (seed as usize % 12))
                            % crate::materials::FX_FLAME_FRAMES;
                        p.with_world_depth(
                            cam,
                            [fx, Fixed::from_int(8), fz],
                            Fixed::from_int(-4),
                            |p| {
                                p.fill(
                                    Rect::new(
                                        Fixed::from_int(bx - fw / 3),
                                        Fixed::from_int(by - 2),
                                        Fixed::from_int((fw * 2 / 3).max(6)),
                                        Fixed::from_int(4),
                                    ),
                                    Color::rgba(255, 138, 38, 128),
                                    Fixed::ZERO,
                                );
                                crate::materials::with_pixel_fx(
                                    crate::materials::FX_FLAME_BASE + f_idx,
                                    |tex| {
                                        p.blit(
                                            Rect::new(
                                                Fixed::from_int(bx - fw / 2),
                                                Fixed::from_int(by - fh + 4),
                                                Fixed::from_int(fw),
                                                Fixed::from_int(fh),
                                            ),
                                            tex,
                                        );
                                    },
                                );
                            },
                        );
                    }
                }
            }
            SurfaceKind::SteamMist => {
                // Rising volumetric pixel steam clouds (`FX_POOF_BASE` Cyber palette).
                let p_base = (clock_ms / 64) as usize;
                for k in 0..3i32 {
                    let a = Fixed::from_int((seed + k * 120 + anim_deg / 3) % 360);
                    let d = fixed(patch.radius) * Fixed::from_ratio(22 + (k * 17) % 42, 100);
                    let lift = Fixed::from_int(8 + ((anim_deg / 4 + k * 21) % 24));
                    let swpt = [
                        base[0] + Fixed::cos_deg(a) * d,
                        lift,
                        base[2] + Fixed::sin_deg(a) * d,
                    ];
                    if let Some(sp) = project(cam, view, swpt) {
                        let sz =
                            (((rx * Fixed::from_ratio(62, 100)).to_int() + 1) & !1).clamp(16, 40);
                        let sx = (sp.x.to_int() & !1) - sz / 2;
                        let sy = (sp.y.to_int() & !1) - sz / 2;
                        let fi = (p_base + k as usize * 3) % crate::materials::FX_POOF_FRAMES;
                        p.with_world_depth(cam, swpt, Fixed::from_int(-4), |p| {
                            crate::materials::with_poof_fx(
                                crate::materials::PoofPalette::Cyber,
                                fi,
                                |tex| {
                                    p.blit_alpha(
                                        Rect::new(
                                            Fixed::from_int(sx),
                                            Fixed::from_int(sy),
                                            Fixed::from_int(sz),
                                            Fixed::from_int(sz),
                                        ),
                                        tex,
                                        118,
                                    );
                                },
                            );
                        });
                    }
                }
            }
            SurfaceKind::IcedAmericano => {
                // Orbiting 2px-snapped dark-outlined pixel ice cubes + golden haste spark motes.
                for k in 0..3i32 {
                    let a = Fixed::from_int((anim_deg + k * 120) % 360);
                    let d = fixed(patch.radius) * Fixed::from_ratio(54, 100);
                    let iwpt = [
                        base[0] + Fixed::cos_deg(a) * d,
                        Fixed::from_int(4),
                        base[2] + Fixed::sin_deg(a) * d,
                    ];
                    if let Some(ic) = project(cam, view, iwpt) {
                        let sz =
                            (((rx * Fixed::from_ratio(16, 100)).to_int() + 1) & !1).clamp(6, 10);
                        let sx = (ic.x.to_int() & !1) - sz / 2;
                        let sy = (ic.y.to_int() & !1) - sz / 2;
                        p.with_world_depth(cam, iwpt, Fixed::from_int(-3), |p| {
                            p.fill(
                                Rect::new(
                                    Fixed::from_int(sx - 2),
                                    Fixed::from_int(sy - 2),
                                    Fixed::from_int(sz + 4),
                                    Fixed::from_int(sz + 4),
                                ),
                                Color::rgba(14, 30, 52, 210),
                                Fixed::ZERO,
                            );
                            p.fill(
                                Rect::new(
                                    Fixed::from_int(sx),
                                    Fixed::from_int(sy),
                                    Fixed::from_int(sz),
                                    Fixed::from_int(sz),
                                ),
                                Color::rgba(172, 238, 255, 228),
                                Fixed::ZERO,
                            );
                            p.fill(
                                Rect::new(
                                    Fixed::from_int(sx),
                                    Fixed::from_int(sy),
                                    Fixed::from_int(2),
                                    Fixed::from_int(2),
                                ),
                                Color::rgba(246, 254, 255, 245),
                                Fixed::ZERO,
                            );
                            p.fill(
                                Rect::new(
                                    Fixed::from_int(sx + sz / 2 - 1),
                                    Fixed::from_int(sy - 6),
                                    Fixed::from_int(2),
                                    Fixed::from_int(2),
                                ),
                                Color::rgba(255, 228, 118, 220),
                                Fixed::ZERO,
                            );
                        });
                    }
                }
            }
            _ => {}
        }
        if patch.shock_flash > Fixed::ZERO {
            // Crackling 40 FPS multi-segment cyan 300% Electro-Charge arcs across the electrified puddle!
            let j_tick = (clock_ms / 25) as i32;
            let halo_col = Color::rgba(48, 168, 255, 140);
            let arc_col = Color::rgba(148, 248, 255, 245);
            let core_col = Color::rgba(255, 255, 255, 240);
            for k in 0..4i32 {
                let a0 = Fixed::from_int((j_tick * 37 + seed + k * 90) % 360);
                let a1 = a0 + Fixed::from_int(138 + ((j_tick + k * 19) % 35));
                let r_e = fixed(patch.radius) * Fixed::from_ratio(82, 100);
                let w0 = [
                    base[0] + Fixed::cos_deg(a0) * r_e,
                    Fixed::from_int(6),
                    base[2] + Fixed::sin_deg(a0) * r_e,
                ];
                let w1 = [
                    base[0] + Fixed::cos_deg(a1) * r_e,
                    Fixed::from_int(6),
                    base[2] + Fixed::sin_deg(a1) * r_e,
                ];
                if let (Some(p0), Some(p1)) = (project(cam, view, w0), project(cam, view, w1)) {
                    let dx = p1.x - p0.x;
                    let dy = p1.y - p0.y;
                    let s1 = if ((j_tick + k) & 1) == 0 {
                        Fixed::from_ratio(16, 100)
                    } else {
                        -Fixed::from_ratio(16, 100)
                    };
                    let s2 = -s1;
                    let m1 = Point::new(p0.x + dx / 3 + dy * s1, p0.y + dy / 3 - dx * s1);
                    let m2 = Point::new(p0.x + dx * 2 / 3 + dy * s2, p0.y + dy * 2 / 3 - dx * s2);
                    p.with_segment_depth(cam, view, w0, w1, Fixed::from_int(-4), |p| {
                        for seg in [(p0, m1), (m1, m2), (m2, p1)] {
                            p.line(seg.0, seg.1, halo_col, Fixed::from_int(5));
                            p.line(seg.0, seg.1, arc_col, Fixed::from_int(2));
                            p.line(seg.0, seg.1, core_col, Fixed::ONE);
                        }
                    });
                }
            }
        }
    }

    // 2. Compact HP micro-bar above damaged destructible furniture (y=38).
    for prop in &sim.world_props.props {
        if !prop.active || !sim.tower.live_at(prop.x, prop.y) {
            continue;
        }
        if prop.destructible()
            && prop.max_hp > Fixed::ZERO
            && prop.hp < prop.max_hp
            && prop.kind != PropKind::Shopkeeper
            && !p.occluded([prop.x, Fixed::from_int(12), prop.y])
            && let Some(top) = project(
                cam,
                view,
                [fixed(prop.x), Fixed::from_int(38), fixed(prop.y)],
            )
            && on_screen(view, top)
        {
            let bw = Fixed::from_int(28);
            let bh = Fixed::from_int(4);
            let frac = (prop.hp / prop.max_hp).clamp(Fixed::ZERO, Fixed::ONE);
            let bar_w = [fixed(prop.x), Fixed::from_int(38), fixed(prop.y)];
            p.with_world_depth(cam, bar_w, Fixed::from_int(-14), |p| {
                p.fill(
                    Rect::new(top.x - bw / 2, top.y - bh, bw, bh),
                    Color::rgba(14, 16, 28, 210),
                    Fixed::ZERO,
                );
                p.fill(
                    Rect::new(top.x - bw / 2, top.y - bh, bw * frac, bh),
                    Color::rgba(255, 186, 78, 235),
                    Fixed::ZERO,
                );
            });
        }
    }

    // 3. 3D On-Site Sightline Shimmer: crisp camera-facing violet-gold pixel diamond
    //    starbursts marking visible `WallCracked` secret walls!
    if third_person && sim.tower.active {
        let pulse_t = ((clock_ms / 20) % 110) as i32;
        let breath = 55 - (pulse_t - 55).abs(); // 0..55 (~2.2s smooth cycle)
        let alpha_main = (165 + (breath * 88) / 55).clamp(160, 255) as u8;
        let alpha_outer = (88 + (breath * 92) / 55).clamp(80, 195) as u8;
        for r in 0..TOWER_ROWS {
            for c in 0..TOWER_COLS {
                if sim.tower.tile(c, r) != TileKind::WallCracked
                    || sim.tower.exposure(c, r) != crate::sim::Exposure::Lit
                {
                    continue;
                }
                let wx = Fixed::from_int(c as i32 * TOWER_TILE + TOWER_TILE / 2);
                let wz = Fixed::from_int(r as i32 * TOWER_TILE + TOWER_TILE / 2);
                let gw = [wx, Fixed::from_int(38) + bob, wz];
                if let Some(pt) = project(cam, view, gw)
                    && on_screen(view, pt)
                {
                    let cx = pt.x.round();
                    let cy = pt.y.round();
                    let px = Fixed::from_int(2);
                    let outer_r = Fixed::from_int(if breath > 27 { 10 } else { 8 });
                    let inner_r = Fixed::from_int(6);
                    let violet = Color::rgba(192, 126, 255, alpha_outer);
                    let star = Color::rgba(218, 232, 255, alpha_main);
                    let core = Color::rgba(164, 246, 255, alpha_main);
                    p.with_world_depth(cam, gw, Fixed::from_int(-28), |p| {
                        // Outer violet pixel diamond outline.
                        let top = Point::new(cx, cy - outer_r);
                        let bot = Point::new(cx, cy + outer_r);
                        let left = Point::new(cx - outer_r, cy);
                        let right = Point::new(cx + outer_r, cy);
                        p.line(top, right, violet, px);
                        p.line(right, bot, violet, px);
                        p.line(bot, left, violet, px);
                        p.line(left, top, violet, px);
                        // Inner glacial-cyan/lavender 4-point starburst cross + specular core.
                        p.fill(
                            Rect::new(cx - inner_r, cy - Fixed::ONE, inner_r * 2, px),
                            star,
                            Fixed::ZERO,
                        );
                        p.fill(
                            Rect::new(cx - Fixed::ONE, cy - inner_r, px, inner_r * 2),
                            star,
                            Fixed::ZERO,
                        );
                        // Crisp diagonal corner glints.
                        let d = Fixed::from_int(4);
                        for (sx, sy) in [(-1, -1), (1, -1), (-1, 1), (1, 1)] {
                            p.fill(
                                Rect::new(
                                    cx + d * sx - Fixed::ONE,
                                    cy + d * sy - Fixed::ONE,
                                    px,
                                    px,
                                ),
                                violet,
                                Fixed::ZERO,
                            );
                        }
                        p.fill(
                            Rect::new(cx - px, cy - px, Fixed::from_int(4), Fixed::from_int(4)),
                            core,
                            Fixed::ZERO,
                        );
                    });
                }
            }
        }
    }
}

/// Crisp `0.85s` pixel-art reaction icon badges floating above elemental ground
/// reactions (flame / ice crystal / lightning bolt / steam curls / iced americano).
fn paint_reaction_callouts(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    fx: &crate::view::arena::fx::Fx,
) {
    let px = Fixed::from_int(2);
    for rc in fx.reaction_callouts() {
        let total = rc.total_ms.max(1);
        let prog_q8 = ((total - rc.life_ms) * 256 / total) as i32; // 0..256
        let lift = Fixed::from_int(28 + (prog_q8 * 24) / 256);
        let alpha = if prog_q8 < 40 {
            ((prog_q8 * 255) / 40).clamp(60, 255) as u8
        } else if prog_q8 > 175 {
            (((256 - prog_q8) * 255) / 81).clamp(0, 255) as u8
        } else {
            255u8
        };
        if alpha < 12 {
            continue;
        }
        let world = [rc.x, lift, rc.y];
        let Some(pt) = project(cam, view, world) else {
            continue;
        };
        if !on_screen(view, pt) {
            continue;
        }
        let cx = pt.x.round();
        let cy = pt.y.round();
        let bg = Color::rgba(14, 16, 28, ((u16::from(alpha) * 210) / 255) as u8);
        let (rim, primary, accent) = match rc.kind {
            // BurningOil — flame
            0 => (
                Color::rgba(255, 118, 42, alpha),
                Color::rgba(255, 164, 52, alpha),
                Color::rgba(255, 242, 168, alpha),
            ),
            // CryoShatter — ice crystal
            1 => (
                Color::rgba(82, 218, 255, alpha),
                Color::rgba(164, 244, 255, alpha),
                Color::rgba(244, 252, 255, alpha),
            ),
            // CoffeeShock — lightning bolt
            2 => (
                Color::rgba(74, 212, 255, alpha),
                Color::rgba(255, 230, 88, alpha),
                Color::rgba(248, 254, 255, alpha),
            ),
            // SteamMist — steam curls
            3 => (
                Color::rgba(154, 218, 244, alpha),
                Color::rgba(222, 244, 255, alpha),
                Color::rgba(255, 255, 255, alpha),
            ),
            // IcedAmericano — gold + frost spark
            _ => (
                Color::rgba(255, 208, 76, alpha),
                Color::rgba(142, 238, 255, alpha),
                Color::rgba(255, 248, 210, alpha),
            ),
        };
        p.with_world_depth(cam, world, Fixed::from_int(-26), |p| {
            // Compact 18×18 pixel dark badge frame with 1px elemental accent border.
            let box_r = Rect::new(
                cx - Fixed::from_int(9),
                cy - Fixed::from_int(9),
                Fixed::from_int(18),
                Fixed::from_int(18),
            );
            let inner_r = Rect::new(
                cx - Fixed::from_int(8),
                cy - Fixed::from_int(8),
                Fixed::from_int(16),
                Fixed::from_int(16),
            );
            p.fill(box_r, rim, Fixed::ZERO);
            p.fill(inner_r, bg, Fixed::ZERO);
            let dot = |p: &mut ArenaPainter<'_, '_>, dx: i32, dy: i32, w: i32, h: i32, c: Color| {
                p.fill(
                    Rect::new(
                        cx + Fixed::from_int(dx),
                        cy + Fixed::from_int(dy),
                        Fixed::from_int(w),
                        Fixed::from_int(h),
                    ),
                    c,
                    Fixed::ZERO,
                );
            };
            match rc.kind {
                // Flame icon
                0 => {
                    dot(p, -1, -6, 2, 2, primary);
                    dot(p, -3, -4, 6, 4, primary);
                    dot(p, -5, 0, 10, 4, rim);
                    dot(p, -3, 4, 6, 2, rim);
                    dot(p, -1, -2, 2, 6, accent);
                }
                // Ice crystal snowflake icon
                1 => {
                    dot(p, -1, -6, 2, 12, primary);
                    dot(p, -6, -1, 12, 2, primary);
                    dot(p, -4, -4, 2, 2, accent);
                    dot(p, 2, -4, 2, 2, accent);
                    dot(p, -4, 2, 2, 2, accent);
                    dot(p, 2, 2, 2, 2, accent);
                    dot(p, -2, -2, 4, 4, accent);
                }
                // Lightning bolt icon
                2 => {
                    dot(p, 0, -6, 4, 2, accent);
                    dot(p, -2, -4, 4, 2, primary);
                    dot(p, -4, -2, 8, 2, primary);
                    dot(p, 0, 0, 4, 2, primary);
                    dot(p, -2, 2, 4, 2, primary);
                    dot(p, -4, 4, 4, 2, accent);
                }
                // Twin rising steam curls icon
                3 => {
                    for sx in [-4i32, 2i32] {
                        dot(p, sx, -5, 2, 2, accent);
                        dot(p, sx + 1, -3, 2, 2, primary);
                        dot(p, sx - 1, -1, 2, 2, primary);
                        dot(p, sx, 1, 2, 2, primary);
                        dot(p, sx - 1, 3, 2, 2, rim);
                    }
                }
                // Iced Americano dual diamond spark
                _ => {
                    dot(p, -1, -6, 2, 12, rim);
                    dot(p, -6, -1, 12, 2, primary);
                    dot(p, -2, -2, 4, 4, accent);
                    let _ = px;
                }
            }
        });
    }
}

/// Ground-plane boss zones, capture circles, judgment checkerboards, and laser
/// pillar shadow cones (painted strictly below 3D actors).
fn boss_arena_ground_fx(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &crate::sim::Sim,
    clock_ms: u64,
) {
    use crate::sim::{BossNodeKind, BossRole, RouteForkKind};
    let pad_squash = Fixed::sin_deg(cam.pitch_deg).max(Fixed::from_ratio(34, 100));

    // 0. Classic Mode PantryIncident 4.0s center coffee-machine capture circle!
    if !sim.tower.active
        && sim.route_fork.progress.enabled
        && sim.route_fork.active == RouteForkKind::PantryIncident
        && !sim.route_fork.pantry_done
    {
        let prog = (sim.route_fork.pantry_progress / crate::sim::route_fork::CAPTURE_TIME)
            .clamp(Fixed::ZERO, Fixed::ONE)
            .to_f32() as f64;
        arena_sigils::paint_zone_pad(
            p,
            cam,
            view,
            sim,
            crate::sim::ARENA_W * Fixed::HALF,
            crate::sim::ARENA_H * Fixed::HALF,
            crate::sim::route_fork::CAPTURE_RADIUS,
            [92, 246, 218],
            [36, 184, 162],
            [12, 34, 34],
            Some(prog),
            false,
            clock_ms,
        );
    }

    // 0b. KunIdol glowing hardwood basketball court markings & moving stage spotlight pool(s).
    arena_sigils::paint_kun_court_and_spotlights(p, cam, view, sim, clock_ms);

    // 1. Tyrant P2 / NasdaqBehemoth 4x3 KPI Judgment Checkerboard (single world-locked
    //    0.6 texel/world pixel shader with unmistakable contrast: warning GOLD tiles
    //    heating up across `warn_timer` vs blazing detonating CRIMSON tiles during `fire_flash`!).
    if sim.boss_arena.board.active {
        let (rx0, ry0, rw, rh) = sim.boss_arena_rect();
        let rx0_f = f64::from(rx0.to_f32());
        let ry0_f = f64::from(ry0.to_f32());
        let rw_f = f64::from(rw.to_f32());
        let rh_f = f64::from(rh.to_f32());
        let cell_w = (rw_f / 4.0).max(16.0);
        let cell_h = (rh_f / 3.0).max(16.0);
        let warn_parity = sim.boss_arena.board.parity;
        // In live combat `parity` flips right when `fire_flash` triggers, so the
        // tiles that just detonated are `warn_parity ^ 1`; during rehearsal drills
        // parity stays constant across the detonation flash.
        let blast_parity = if sim.drill.is_some() {
            warn_parity
        } else {
            warn_parity ^ 1
        };
        let warn_prog = (Fixed::ONE - (sim.boss_arena.board.warn_timer / Fixed::from_ratio(11, 10)))
            .clamp(Fixed::ZERO, Fixed::ONE)
            .to_f32() as f64;
        let flash_t = (sim.boss_arena.board.fire_flash / Fixed::from_ratio(3, 10))
            .clamp(Fixed::ZERO, Fixed::ONE)
            .to_f32() as f64;
        let urgent_warn = warn_prog > 0.68;
        let scroll = ((clock_ms / 34) as i32) % 100_000;
        let tick = (clock_ms / 52) as i32;
        let y_f = Fixed::from_int(2);
        let quad = [
            [fixed(rx0), y_f, fixed(ry0)],
            [fixed(rx0 + rw), y_f, fixed(ry0)],
            [fixed(rx0 + rw), y_f, fixed(ry0 + rh)],
            [fixed(rx0), y_f, fixed(ry0 + rh)],
        ];
        floor_shader::shade_floor_quad(p, cam, view, sim, quad, 2.0, |wx, wz| {
            let lx = wx - rx0_f;
            let lz = wz - ry0_f;
            if lx < 0.0 || lz < 0.0 || lx >= rw_f || lz >= rh_f {
                return [0, 0, 0, 0];
            }
            let col = ((lx / cell_w).floor() as i32).clamp(0, 3) as u8;
            let row = ((lz / cell_h).floor() as i32).clamp(0, 2) as u8;
            let cx_l = lx - f64::from(col) * cell_w;
            let cz_l = lz - f64::from(row) * cell_h;
            let tx = (wx * floor_shader::TEX_PER_WORLD).floor() as i32;
            let tz = (wz * floor_shader::TEX_PER_WORLD).floor() as i32;
            let bayer = floor_shader::bayer_at(tx, tz);

            let dx_edge = cx_l.min(cell_w - cx_l) * floor_shader::TEX_PER_WORLD;
            let dz_edge = cz_l.min(cell_h - cz_l) * floor_shader::TEX_PER_WORLD;
            let edge_t = dx_edge.min(dz_edge);
            let cell_parity = (row + col) % 2;

            // A) Detonating CRIMSON molten eruption tile (`fire_flash > 0`).
            if flash_t > 0.05 && cell_parity == blast_parity {
                if edge_t < 1.2 {
                    return [32, 6, 12, 248];
                }
                if edge_t < 4.6 {
                    if edge_t > 3.6 {
                        return [52, 10, 18, 224];
                    }
                    return if flash_t > 0.45 {
                        [255, 246, 198, 252]
                    } else {
                        [255, 68, 62, 248]
                    };
                }
                let ember = (floor_shader::hash2(tx + tick, tz ^ tick) & 23) == 0;
                if ember {
                    return [255, 250, 212, 250];
                }
                let cut = (7.0 + flash_t * 10.0) as i32;
                if cut > bayer + 4 {
                    return [255, 134, 48, 216];
                }
                if cut > bayer {
                    return [244, 46, 56, 194];
                }
                return [168, 20, 38, 148];
            }

            // B) Safe tile: crisp recessed cool-slate seam so safe squares stand out cleanly.
            if cell_parity != warn_parity {
                if edge_t < 1.2 {
                    return [22, 52, 62, 142];
                }
                return [0, 0, 0, 0];
            }

            // C) Active WARNING GOLD tile (intensifying from luminous gold -> fiery amber-crimson
            //    during the final ~0.35s right before detonation!).
            if edge_t < 1.1 {
                return [28, 16, 10, 240];
            }
            if edge_t < 4.4 {
                if edge_t > 3.5 {
                    return [42, 24, 12, 212];
                }
                let phase = (tx + tz - scroll / 2).rem_euclid(10);
                if phase < 5 {
                    if urgent_warn {
                        return if phase <= 1 {
                            [255, 246, 178, 248]
                        } else {
                            [255, 126, 48, 240]
                        };
                    }
                    return if phase <= 1 {
                        [255, 244, 162, 244]
                    } else {
                        [248, 194, 52, 236]
                    };
                }
                return [44, 24, 14, 224];
            }

            // Corner golden executive bolts inside each warning cell.
            if dx_edge < 7.5 && dz_edge < 7.5 {
                let d_b = ((dx_edge - 6.0).abs()).max((dz_edge - 6.0).abs());
                if d_b < 1.3 {
                    return if urgent_warn {
                        [255, 250, 204, 250]
                    } else {
                        [255, 222, 86, 240]
                    };
                }
            }

            // Subtle diagonal golden warning scanlines + Bayer gold fill intensifying with `warn_prog`.
            let diag = (tx + tz - scroll / 3).rem_euclid(16) < 2;
            if diag && bayer < 10 {
                return if urgent_warn {
                    [255, 134, 54, 132]
                } else {
                    [255, 214, 72, 118]
                };
            }
            let near_border = (1.0 - (edge_t / 18.0).clamp(0.0, 1.0)) * 4.5;
            let cut = (2.8 + warn_prog * 4.8 + near_border) as i32;
            if cut > bayer {
                if urgent_warn {
                    [236, 118, 42, 118]
                } else {
                    [224, 174, 42, 98]
                }
            } else {
                [108, 72, 18, 42]
            }
        });
    }

    // 2. Ground-plane BossNode zones, tactical pads & PayRaisePack pixel drop.
    let bob_px = Fixed::from_int((((clock_ms / 80) % 4) as i32 - 2).abs());
    if sim.tower.active {
        for a in &sim.world_props.props {
            if !a.active
                && a.kind == crate::sim::PropKind::StonePillar
                && a.hp <= Fixed::ZERO
                && a.room_id == sim.tower.current_room
            {
                arena_sigils::paint_pillar_rubble(
                    p, cam, view, sim, a.x, a.y, a.radius, pad_squash,
                );
            }
        }
    }
    for n in &sim.boss_arena.nodes {
        if !n.active && n.kind == BossNodeKind::SupportPillar {
            arena_sigils::paint_pillar_rubble(p, cam, view, sim, n.x, n.y, n.radius, pad_squash);
        }
    }
    for node in &sim.boss_arena.nodes {
        if !node.active || !sim.tower.live_at(node.x, node.y) {
            continue;
        }
        let base = [fixed(node.x), fixed(2.0), fixed(node.y)];
        let Some(c) = project(cam, view, base) else {
            continue;
        };
        if !on_screen(view, c) {
            continue;
        }
        let r = radius_px(cam, view, base, fixed(node.radius));
        match node.kind {
            BossNodeKind::ApprovalZone => {
                arena_sigils::paint_approval_dome_pad(
                    p,
                    cam,
                    view,
                    sim,
                    node.x,
                    node.y,
                    node.radius,
                    clock_ms,
                );
            }
            BossNodeKind::CoolZone => {
                arena_sigils::paint_cool_zone_pad(
                    p,
                    cam,
                    view,
                    sim,
                    node.x,
                    node.y,
                    node.radius,
                    clock_ms,
                );
            }
            BossNodeKind::AlarmNode => {
                // Pulsing crimson-gold clock-ripple beat rings expanding from each ringing alarm!
                let beat = ((node.timer * Fixed::from_ratio(5, 3)).to_f32()).fract();
                let ring_r = (r * Fixed::from_f32(1.0 + beat * 1.9))
                    .clamp(Fixed::from_int(14), Fixed::from_int(64));
                let ring_a = ((1.0 - beat) * 210.0).clamp(24.0, 210.0) as u8;
                p.soft_ring(
                    c,
                    ring_r,
                    Color::rgba(255, 76, 88, ring_a),
                    Fixed::from_int(3),
                );
                p.soft_ring(
                    c,
                    (r * Fixed::from_ratio(115, 100))
                        .clamp(Fixed::from_int(12), Fixed::from_int(30)),
                    Color::rgba(255, 214, 96, 175),
                    Fixed::from_int(2),
                );
                // 4 cardinal clock-dial tick accents around the ringing pad.
                let tick_r =
                    (r * Fixed::from_ratio(13, 10)).clamp(Fixed::from_int(14), Fixed::from_int(32));
                for (dx, dy) in [
                    (tick_r, Fixed::ZERO),
                    (-tick_r, Fixed::ZERO),
                    (Fixed::ZERO, tick_r * pad_squash),
                    (Fixed::ZERO, -tick_r * pad_squash),
                ] {
                    let pt = Point::new(c.x + dx, c.y + dy);
                    p.disc(pt, Fixed::from_int(2), Color::rgba(255, 226, 118, 220));
                }
            }
            BossNodeKind::StickyNote => {
                arena_sigils::paint_sticky_tar_patch(
                    p,
                    cam,
                    view,
                    sim,
                    node.x,
                    node.y,
                    crate::sim::STICKY_PATCH_RADIUS,
                    clock_ms,
                );
            }
            BossNodeKind::GoldStickyNote => {
                arena_sigils::paint_gold_sticky_pad(
                    p,
                    cam,
                    view,
                    sim,
                    node.x,
                    node.y,
                    node.radius * Fixed::from_ratio(145, 100),
                    clock_ms,
                );
            }
            BossNodeKind::PayRaisePack => {
                let pr = r * Fixed::from_ratio(115, 100) + bob_px;
                pixel_floor_pad(p, c, pr, pr * pad_squash, Color::rgba(255, 216, 78, 235), 2);
                let sz = (((r * Fixed::from_ratio(21, 10)).to_int() + 1) & !1).clamp(24, 52);
                let sx = (c.x.to_int() & !1) - sz / 2;
                let sy = ((c.y - bob_px - Fixed::from_int(4)).to_int() & !1) - sz / 2;
                crate::materials::with_pixel_fx(crate::materials::FX_NODE_PAY_RAISE, |tex| {
                    p.blit(
                        Rect::new(
                            Fixed::from_int(sx),
                            Fixed::from_int(sy),
                            Fixed::from_int(sz),
                            Fixed::from_int(sz),
                        ),
                        tex,
                    );
                });
            }
            BossNodeKind::SupportPillar => {
                arena_sigils::paint_support_pillar_lure(
                    p,
                    cam,
                    view,
                    sim,
                    node.x,
                    node.y,
                    node.radius,
                    clock_ms,
                );
            }
            BossNodeKind::StonePillar => {
                if sim.boss_arena.pillar_shatter_warn > Fixed::ZERO {
                    let prog = (Fixed::ONE
                        - (sim.boss_arena.pillar_shatter_warn / crate::sim::PILLAR_SHATTER_WARN))
                        .clamp(Fixed::ZERO, Fixed::ONE);
                    arena_sigils::paint_pillar_shatter_pad(
                        p,
                        cam,
                        view,
                        sim,
                        node.x,
                        node.y,
                        node.radius,
                        prog,
                        clock_ms,
                    );
                } else {
                    arena_sigils::paint_zone_pad(
                        p,
                        cam,
                        view,
                        sim,
                        node.x,
                        node.y,
                        node.radius * Fixed::from_ratio(115, 100),
                        [118, 224, 255],
                        [58, 138, 194],
                        [14, 22, 34],
                        None,
                        false,
                        clock_ms,
                    );
                }
            }
            BossNodeKind::CryoCooler => {
                arena_sigils::paint_zone_pad(
                    p,
                    cam,
                    view,
                    sim,
                    node.x,
                    node.y,
                    node.radius * Fixed::from_ratio(125, 100),
                    [128, 244, 255],
                    [56, 178, 232],
                    [12, 24, 38],
                    None,
                    true,
                    clock_ms,
                );
            }
            BossNodeKind::ServerRack => {
                let repaired = node.aux >= Fixed::ONE;
                let prog = (node.timer / Fixed::from_ratio(3, 2))
                    .clamp(Fixed::ZERO, Fixed::ONE)
                    .to_f32() as f64;
                if repaired {
                    arena_sigils::paint_zone_pad(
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
                    arena_sigils::paint_rack_scorch_pad(
                        p, cam, view, sim, node.x, node.y, clock_ms,
                    );
                    arena_sigils::paint_zone_pad(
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
            }
            BossNodeKind::GoldenBall => {
                let pr = r * Fixed::from_ratio(115, 100) + bob_px;
                pixel_floor_pad(p, c, pr, pr * pad_squash, Color::rgba(255, 168, 56, 225), 2);
            }
            BossNodeKind::FrogTotem => {
                arena_sigils::paint_zone_pad(
                    p,
                    cam,
                    view,
                    sim,
                    node.x,
                    node.y,
                    node.radius * Fixed::from_ratio(13, 10),
                    [255, 226, 96],
                    [218, 164, 38],
                    [34, 24, 12],
                    None,
                    false,
                    clock_ms,
                );
            }
            BossNodeKind::PieSlice => {
                let fuse = (Fixed::ONE - (node.timer / Fixed::from_ratio(9, 2)))
                    .clamp(Fixed::ZERO, Fixed::ONE)
                    .to_f32() as f64;
                arena_sigils::paint_zone_pad(
                    p,
                    cam,
                    view,
                    sim,
                    node.x,
                    node.y,
                    node.radius * Fixed::from_ratio(135, 100),
                    [102, 242, 255],
                    [236, 84, 146],
                    [24, 16, 38],
                    Some(fuse),
                    true,
                    clock_ms,
                );
            }
            BossNodeKind::BillDrone => {
                let locked = sim.boss_arena.locked_ring_slot.is_some();
                arena_sigils::paint_zone_pad(
                    p,
                    cam,
                    view,
                    sim,
                    node.x,
                    node.y,
                    node.radius * Fixed::from_ratio(if locked { 155 } else { 125 }, 100),
                    if locked && ((clock_ms / 110) & 1) == 0 {
                        [255, 224, 78]
                    } else {
                        [255, 76, 92]
                    },
                    [224, 48, 72],
                    [34, 8, 18],
                    None,
                    locked,
                    clock_ms,
                );
            }
            BossNodeKind::DbShard => {
                arena_sigils::paint_zone_pad(
                    p,
                    cam,
                    view,
                    sim,
                    node.x,
                    node.y,
                    node.radius * Fixed::from_ratio(145, 100),
                    [72, 252, 166],
                    [32, 192, 122],
                    [10, 30, 20],
                    None,
                    false,
                    clock_ms,
                );
            }
            _ => {}
        }
    }

    // 3. Near-plane-clipped Bayer-dithered safety shadow cones behind StonePillars
    //    (shared by Golem, TheDeadline, and LegacyMonolith whenever cover occludes the ray).
    if sim.boss_arena.laser.active {
        let l = sim.boss_arena.laser;
        for (x, y, radius) in sim.laser_cover() {
            let vx = x - l.origin_x;
            let vy = y - l.origin_y;
            let d = crate::sim::dist(x, y, l.origin_x, l.origin_y);
            if d <= Fixed::from_int(16) || d > l.length {
                continue;
            }
            let ux = vx / d;
            let uy = vy / d;
            let far_dist = (l.length - d)
                .min(Fixed::from_int(380))
                .max(Fixed::from_int(90));
            arena_sigils::paint_laser_shadow_cone(
                p, cam, view, sim, x, y, radius, ux, uy, far_dist, d, clock_ms,
            );
        }
    }

    // 4. World-locked thematic Boss role floor sigils & BSOD Stagger floor halo.
    for e in &sim.enemies {
        if !sim.tower.live_at(e.x, e.y) {
            continue;
        }
        if !e.alive || (!e.kind.def().boss && e.boss_role == BossRole::Standard) {
            continue;
        }
        arena_sigils::paint_boss_role_sigils(p, cam, view, sim, e, clock_ms);
    }

    // 4b. MilkFrogKing vacuum inhale suction boundary ring (`FROG_INHALE_RADIUS = 360u`)
    //     & inward-contracting golden floor wind wave.
    if sim.frog_inhale_active()
        && let Some(frog) = sim.frog_inhale_caster()
        && sim.tower.live_at(frog.x, frog.y)
    {
        let prog = sim.frog_inhale_progress();
        let spin_deg = ((clock_ms / 18) % 360) as i32;
        let rim_a = (46 + (prog * Fixed::from_int(86)).to_int()).clamp(42, 140) as u8;
        let outer_r = crate::sim::FROG_INHALE_RADIUS;
        for seg in 0..24i32 {
            let a0 = Fixed::from_int((seg * 15 - spin_deg).rem_euclid(360));
            let a1 = Fixed::from_int((seg * 15 + 9 - spin_deg).rem_euclid(360));
            if let (Some(p0), Some(p1)) = (
                project(
                    cam,
                    view,
                    [
                        fixed(frog.x) + Fixed::cos_deg(a0) * outer_r,
                        Fixed::from_int(2),
                        fixed(frog.y) + Fixed::sin_deg(a0) * outer_r,
                    ],
                ),
                project(
                    cam,
                    view,
                    [
                        fixed(frog.x) + Fixed::cos_deg(a1) * outer_r,
                        Fixed::from_int(2),
                        fixed(frog.y) + Fixed::sin_deg(a1) * outer_r,
                    ],
                ),
            ) {
                p.line(p0, p1, Color::rgba(255, 224, 96, rim_a), Fixed::from_int(2));
            }
        }
        // Inward-rushing golden suction ripple contracting continuously from 360u -> 44u!
        let wave_phase = Fixed::from_ratio(((clock_ms / 12) % 100) as i32, 100);
        let wave_r =
            Fixed::from_int(44) + (Fixed::ONE - wave_phase) * (outer_r - Fixed::from_int(44));
        let wave_fade = (Fixed::from_ratio(35, 100) + prog * Fixed::from_ratio(55, 100))
            * (Fixed::ONE - (wave_phase - Fixed::HALF).abs() * Fixed::from_ratio(16, 10))
                .clamp(Fixed::from_ratio(2, 10), Fixed::ONE);
        arena_sigils::paint_shock_band(
            p,
            cam,
            view,
            sim,
            frog.x,
            frog.y,
            wave_r,
            Color::rgb(255, 236, 138),
            wave_fade,
        );
    }

    // 4c. ScopeCreep Golden P0 Domino Chain-Peel ground shockwave sweeping the room & snapping back!
    if sim.boss_arena.scope_peel_flash > Fixed::ZERO {
        let t = (sim.boss_arena.scope_peel_flash / Fixed::from_ratio(9, 20))
            .clamp(Fixed::ZERO, Fixed::ONE);
        let prog = Fixed::ONE - t;
        let (cx, cy) = sim
            .enemies
            .iter()
            .find(|e| {
                e.alive
                    && e.boss_role == BossRole::Standard
                    && e.kind == crate::data::EnemyId::ScopeCreep
            })
            .map_or_else(
                || {
                    let (rx0, ry0, rw, rh) = sim.boss_arena_rect();
                    (rx0 + rw * Fixed::HALF, ry0 + rh * Fixed::HALF)
                },
                |b| (b.x, b.y),
            );
        arena_sigils::paint_shock_band(
            p,
            cam,
            view,
            sim,
            cx,
            cy,
            Fixed::from_int(44) + prog * Fixed::from_int(320),
            Color::rgb(255, 224, 78),
            t,
        );
        arena_sigils::paint_shock_band(
            p,
            cam,
            view,
            sim,
            cx,
            cy,
            Fixed::from_int(26) + t * Fixed::from_int(200),
            Color::rgb(255, 248, 178),
            t * Fixed::from_ratio(85, 100),
        );
    }

    // 4d. TheBurnout CryoCooler shatter expanding icy-cyan crystalline frost nova (`0 -> 260u`)!
    if sim.boss_arena.cryo_shatter_flash > Fixed::ZERO {
        let t = (sim.boss_arena.cryo_shatter_flash / Fixed::from_ratio(11, 20))
            .clamp(Fixed::ZERO, Fixed::ONE);
        let prog = Fixed::ONE - t;
        let (ox, oy) = sim.boss_arena.cryo_shatter_origin;
        let nova_r = (crate::sim::CRYO_EXTINGUISH_RADIUS * prog).max(Fixed::from_int(22));
        arena_sigils::paint_cryo_frost_nova_ground(p, cam, view, sim, ox, oy, nova_r, t, clock_ms);
    }

    // 4e. MergeHell P1 holographic mirror-phantom floor footprint (`merge_mirror_flash > 0`).
    if sim.boss_arena.merge_mirror_flash > Fixed::ZERO {
        let (mx, my) = sim.boss_arena.merge_mirror_pos;
        if sim.tower.live_at(mx, my) {
            let t = (sim.boss_arena.merge_mirror_flash / Fixed::from_ratio(11, 20))
                .clamp(Fixed::ZERO, Fixed::ONE);
            let prog = Fixed::ONE - t;
            arena_sigils::paint_shock_band(
                p,
                cam,
                view,
                sim,
                mx,
                my,
                Fixed::from_int(28) + prog * Fixed::from_int(44),
                Color::rgb(68, 226, 255),
                t * Fixed::from_ratio(85, 100),
            );
        }
    }

    // 4f. MergeHell P2/P3 downed-twin circular filling revival gauge floor ring (`merge_revival_link()`).
    if let Some((_, (dx, dy), progress)) = sim.merge_revival_link()
        && sim.tower.live_at(dx, dy)
    {
        arena_sigils::paint_merge_revival_ring_ground(
            p, cam, view, sim, dx, dy, progress, clock_ms,
        );
    }

    // 4g. Tyrant floor-planted Judgment Greatsword cracked concrete impact sockets & halos.
    for sw in &sim.boss_arena.planted_swords {
        if !sw.active || !sim.tower.live_at(sw.x, sw.y) {
            continue;
        }
        let warning = sw.timer <= crate::sim::PLANTED_SWORD_WARN;
        let warn_prog = if warning {
            (Fixed::ONE - (sw.timer / crate::sim::PLANTED_SWORD_WARN))
                .clamp(Fixed::ZERO, Fixed::ONE)
        } else {
            Fixed::ZERO
        };
        arena_sigils::paint_planted_sword_socket(
            p, cam, view, sim, sw.x, sw.y, warning, warn_prog, clock_ms,
        );
    }

    // 4h. Tyrant P3 Golden PayRaisePack expanding executive counter-shockwave (`0 -> 180u`)!
    if sim.boss_arena.pay_raise_blast_flash > Fixed::ZERO {
        let t = (sim.boss_arena.pay_raise_blast_flash / crate::sim::PAY_RAISE_BLAST_FLASH)
            .clamp(Fixed::ZERO, Fixed::ONE);
        let prog = Fixed::ONE - t;
        let (ox, oy) = sim.boss_arena.pay_raise_blast_origin;
        if sim.tower.live_at(ox, oy) {
            let wave_r = (crate::sim::PAY_RAISE_BLAST_RADIUS * prog).max(Fixed::from_int(22));
            arena_sigils::paint_shock_band(
                p,
                cam,
                view,
                sim,
                ox,
                oy,
                wave_r,
                Color::rgb(255, 222, 74),
                t,
            );
            arena_sigils::paint_shock_band(
                p,
                cam,
                view,
                sim,
                ox,
                oy,
                (wave_r * Fixed::from_ratio(72, 100)).max(Fixed::from_int(16)),
                Color::rgb(255, 250, 198),
                t * Fixed::from_ratio(82, 100),
            );
        }
    }

    // 4i. DebtCollector golden-crimson chain-break ground shockwave (`chain_break_flash > 0`).
    if sim.boss_arena.chain_break_flash > Fixed::ZERO {
        let (ox, oy) = sim.boss_arena.chain_break_origin;
        if sim.tower.live_at(ox, oy) {
            let t = (sim.boss_arena.chain_break_flash / crate::sim::CHAIN_BREAK_FLASH)
                .clamp(Fixed::ZERO, Fixed::ONE);
            let prog = Fixed::ONE - t;
            let wave_r = Fixed::from_int(20) + prog * Fixed::from_int(115);
            arena_sigils::paint_shock_band(
                p,
                cam,
                view,
                sim,
                ox,
                oy,
                wave_r,
                Color::rgb(255, 214, 68),
                t,
            );
            arena_sigils::paint_shock_band(
                p,
                cam,
                view,
                sim,
                ox,
                oy,
                (wave_r * Fixed::from_ratio(68, 100)).max(Fixed::from_int(14)),
                Color::rgb(255, 76, 98),
                t * Fixed::from_ratio(85, 100),
            );
        }
    }

    // 4j. NasdaqBehemoth arena-wide Bull Green <-> Bear Red market-flip color-inversion ring!
    arena_sigils::paint_nasdaq_market_flip_ground(p, cam, view, sim, clock_ms);

    // 4k. Undefined404 corrupted mosaic floor VoidRift holes (warning preview + active abyss).
    for rift in &sim.boss_arena.void_rifts {
        if rift.active {
            arena_sigils::paint_void_rift_ground(p, cam, view, sim, rift, clock_ms);
        }
    }

    // 4l. LegacyMonolith full-room orthogonal SQL Table-Lock Row/Column scanline tracks & beams!
    arena_sigils::paint_sql_grid_lock_ground(p, cam, view, sim, clock_ms);

    // 4m. LegacyMonolith DbShard shatter expanding emerald crystal shockwave!
    if sim.boss_arena.shard_break_flash > Fixed::ZERO {
        let (ox, oy) = sim.boss_arena.shard_break_origin;
        if sim.tower.live_at(ox, oy) {
            let t = (sim.boss_arena.shard_break_flash / crate::sim::SHARD_BREAK_FLASH)
                .clamp(Fixed::ZERO, Fixed::ONE);
            let prog = Fixed::ONE - t;
            let wave_r = Fixed::from_int(22) + prog * Fixed::from_int(135);
            arena_sigils::paint_shock_band(
                p,
                cam,
                view,
                sim,
                ox,
                oy,
                wave_r,
                Color::rgb(68, 252, 162),
                t,
            );
            arena_sigils::paint_shock_band(
                p,
                cam,
                view,
                sim,
                ox,
                oy,
                (wave_r * Fixed::from_ratio(72, 100)).max(Fixed::from_int(16)),
                Color::rgb(228, 255, 244),
                t * Fixed::from_ratio(84, 100),
            );
        }
    }

    // 5. Hand-crafted pixel-art Boss Charge crimson hazard runway, active Dash
    //    scorched skid wake, and Boss Blink spatial rift reality tear.
    mobility::paint_ground(p, cam, view, sim, clock_ms);
}

/// Elevated BossNodes, beams, weakpoint antennas, and blackout overlay painted
/// above the 3D stage.
#[inline(never)]
fn boss_arena_airborne_fx(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &crate::sim::Sim,
    third_person: bool,
    clock_ms: u64,
) {
    // 1. Elevated Boss Arena Nodes (pixel-art sprites for Alarm/Sticky/Egg/Drone;
    //    real 3D voxel meshes for Pillars/ServerRack/CryoCooler live on StackStage!).
    boss_arena_nodes_airborne(p, cam, view, sim, clock_ms);

    // 2. Golem / Deadline / LegacyMonolith rotating laser beam (shadow cones already on ground).
    boss_arena_laser_airborne(p, cam, view, sim, clock_ms);

    // 2b. Hero-inside-ApprovalZone emerald shield aura + block-ripple pulse + Gold-buff uplift shimmer!
    boss_arena_hero_auras_airborne(p, cam, view, sim, clock_ms);

    // 2c-2d. PieChart / Alarm / Frog counterplay rebounds + KunIdol spotlight & dunk arc!
    boss_arena_rebounds_and_spotlight_airborne(p, cam, view, sim, clock_ms);

    // 2e. MilkFrogKing cheek-inflate vacuum wind vortex (12 inward-rushing golden-white
    //     wind streaks converging radially from FROG_INHALE_RADIUS into MilkFrogKing's mouth!).
    paint_frog_inhale_vortex_airborne(p, cam, view, sim, clock_ms);

    // 2f. ScopeCreep Golden P0 Domino Chain-Peel fluttering paper cascade & recoil flash!
    paint_scope_peel_cascade_airborne(p, cam, view, sim, clock_ms);

    // 2g. Brood umbilical BugEgg backlash burning magenta-acid surge bolt & armor-shatter flash!
    paint_brood_backlash_airborne(p, cam, view, sim, clock_ms);

    // 2h. TheBurnout CryoCooler shatter diamond ice shards & freezing cryo cloud nova!
    paint_cryo_shatter_airborne(p, cam, view, sim, clock_ms);

    // 2i. MergeHell P1 translucent cyan-blue phantom mirror silhouette + scissor arcs + symmetry line!
    paint_merge_mirror_phantom_airborne(p, cam, view, sim, clock_ms);

    // 2j. MergeHell P2/P3 downed-twin rebase revival channel beam + circular 0..360° gauge ring!
    paint_merge_revival_airborne(p, cam, view, sim, clock_ms);

    // 2k. Tyrant floor-planted Judgment Greatswords (hilt-up pixel blade + crimson-gold recall sightline)!
    paint_planted_swords_airborne(p, cam, view, sim, clock_ms);

    // 2l. Tyrant P3 Golden PayRaisePack executive shockwave halo & fluttering golden sparkles!
    paint_pay_raise_blast_airborne(p, cam, view, sim, clock_ms);

    // 2m. DebtCollector live crimson-gold slot-lock chain tether + padlock icon & chain-break burst!
    paint_debt_slot_lock_chain_airborne(p, cam, view, sim, clock_ms);
    paint_debt_chain_break_airborne(p, cam, view, sim, clock_ms);

    // 2n. NasdaqBehemoth Bull Green candlesticks & FOMO vacuum vs Bear Red crash & flip shockwave!
    paint_nasdaq_market_theater_airborne(p, cam, view, sim, clock_ms);

    // 2o. Undefined404 corrupted mosaic VoidRift rising RGB glitch sparks & drifting squares!
    paint_void_rifts_airborne(p, cam, view, sim, clock_ms);

    // 2p. LegacyMonolith orthogonal SQL matrix laser beams, linked emerald DbShard shield wall & shatter!
    paint_sql_grid_lock_airborne(p, cam, view, sim, clock_ms);
    paint_monolith_shard_shield_wall_airborne(p, cam, view, sim, clock_ms);

    // 4. Elevated Boss FX (entrance rubble, 404 chromatic scanlines, Mechanic-Shell,
    //    MergeHell conflict tether, BSOD stagger glitch, and 3D weakpoint antenna).
    boss_arena_entities_airborne(p, cam, view, sim, third_person, clock_ms);

    // 4b. Airborne Boss Charge embers / sonic plow & Blink glitch dissolve / vertical tear.
    mobility::paint_airborne(p, cam, view, sim, clock_ms);

    // 5. Bayer 4×4 radial ProdOutage Blackout + 3D-anchored ServerRack fire/smoke/arc VFX
    //    + glowing crimson stalker eyes, emerald rack-repair power surge, & fluorescent lights-on flashbang!
    arena_sigils::paint_blackout_overlay(p, cam, view, sim, clock_ms);
    arena_sigils::paint_server_rack_vfx(p, cam, view, sim, clock_ms);
    paint_prod_outage_stalker_eyes(p, cam, view, sim, clock_ms);
    paint_rack_repaired_surge_airborne(p, cam, view, sim, clock_ms);
    paint_lights_on_flashbang(p, cam, view, sim, clock_ms);
}

#[inline(never)]
fn boss_arena_nodes_airborne(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &crate::sim::Sim,
    clock_ms: u64,
) {
    use crate::materials::{
        FX_NODE_ALARM, FX_NODE_BILL_DRONE, FX_NODE_BUG_EGG, FX_NODE_STICKY, FX_NODE_STICKY_GOLD,
        with_pixel_fx,
    };
    use crate::sim::BossNodeKind;

    let bob_world =
        Fixed::sin_deg(Fixed::from_int(((clock_ms / 8) % 360) as i32)) * Fixed::from_ratio(5, 2);
    let draw_node_sprite = |p: &mut ArenaPainter<'_, '_>, c: Point, r: Fixed, idx: usize| {
        let sz = (((r * Fixed::from_ratio(22, 10)).to_int() + 1) & !1).clamp(24, 56);
        let sx = (c.x.to_int() & !1) - sz / 2;
        let sy = (c.y.to_int() & !1) - sz / 2;
        with_pixel_fx(idx, |tex| {
            p.blit(
                Rect::new(
                    Fixed::from_int(sx),
                    Fixed::from_int(sy),
                    Fixed::from_int(sz),
                    Fixed::from_int(sz),
                ),
                tex,
            );
        });
        sz
    };
    let draw_hp_bar =
        |p: &mut ArenaPainter<'_, '_>, top: Point, hp: Fixed, max_hp: Fixed, col: Color| {
            if max_hp <= Fixed::ZERO || hp >= max_hp {
                return;
            }
            let bw = Fixed::from_int(30);
            let bh = Fixed::from_int(4);
            let frac = (hp / max_hp).clamp(Fixed::ZERO, Fixed::ONE);
            let x = (top.x.to_int() & !1) - 15;
            let y = (top.y.to_int() & !1) - 6;
            p.fill(
                Rect::new(Fixed::from_int(x), Fixed::from_int(y), bw, bh),
                Color::rgba(12, 14, 24, 220),
                Fixed::ZERO,
            );
            p.fill(
                Rect::new(Fixed::from_int(x), Fixed::from_int(y), bw * frac, bh),
                col,
                Fixed::ZERO,
            );
        };

    // 1. Elevated Boss Arena Nodes (pixel-art sprites for Alarm/Sticky/Egg/Drone;
    //    real 3D voxel meshes for Pillars/ServerRack/CryoCooler live on StackStage!).
    for node in &sim.boss_arena.nodes {
        if !node.active || !sim.tower.live_at(node.x, node.y) {
            continue;
        }
        let base = [fixed(node.x), fixed(12.0) + bob_world, fixed(node.y)];
        if p.occluded(base) {
            continue;
        }
        let Some(c) = project(cam, view, base) else {
            continue;
        };
        if !on_screen(view, c) {
            continue;
        }
        let r = radius_px(cam, view, base, fixed(node.radius));
        match node.kind {
            BossNodeKind::ApprovalZone => {
                arena_sigils::paint_approval_dome_airborne(p, cam, view, sim, node, clock_ms);
            }
            BossNodeKind::SupportPillar => {
                // Hairline structural fracture cracks & pulsing impact-readiness glint on Butcher's
                // load-bearing steel column (intensifies while Butcher is telegraphing/charging!).
                let butcher_charging = sim.enemies.iter().any(|e| {
                    e.alive
                        && e.kind == crate::data::EnemyId::Butcher
                        && matches!(
                            e.state,
                            crate::sim::AiState::Windup | crate::sim::AiState::Dash
                        )
                });
                let pulse = if butcher_charging {
                    ((clock_ms / 75) & 1) == 0
                } else {
                    ((clock_ms / 240) & 1) == 0
                };
                if let (Some(bot), Some(mid), Some(top)) = (
                    project(
                        cam,
                        view,
                        [fixed(node.x), Fixed::from_int(8), fixed(node.y)],
                    ),
                    project(
                        cam,
                        view,
                        [fixed(node.x), Fixed::from_int(22), fixed(node.y)],
                    ),
                    project(
                        cam,
                        view,
                        [fixed(node.x), Fixed::from_int(36), fixed(node.y)],
                    ),
                ) {
                    let ink = Color::rgba(20, 10, 16, 232);
                    let amber = if butcher_charging && pulse {
                        Color::rgba(255, 246, 176, 246)
                    } else {
                        Color::rgba(255, 186, 58, 224)
                    };
                    let k1 = Point::new(mid.x - Fixed::from_int(5), mid.y + Fixed::from_int(3));
                    let k2 = Point::new(mid.x + Fixed::from_int(4), mid.y - Fixed::from_int(4));
                    let k3 = Point::new(top.x - Fixed::from_int(3), top.y + Fixed::from_int(2));
                    let k4 = Point::new(bot.x + Fixed::from_int(4), bot.y - Fixed::from_int(2));
                    p.with_world_depth(cam, base, -node.radius - Fixed::from_int(6), |p| {
                        for seg in [(k4, k1), (k1, k2), (k2, k3)] {
                            p.line(seg.0, seg.1, ink, Fixed::from_int(4));
                            p.line(seg.0, seg.1, amber, Fixed::from_int(2));
                        }
                        // Pulsing waist impact-readiness diamond glint!
                        let d = Fixed::from_int(if butcher_charging && pulse { 7 } else { 5 });
                        p.quad(
                            [
                                Point::new(mid.x, mid.y - d),
                                Point::new(mid.x + d, mid.y),
                                Point::new(mid.x, mid.y + d),
                                Point::new(mid.x - d, mid.y),
                            ],
                            ink,
                        );
                        let di = d - Fixed::from_int(2);
                        p.quad(
                            [
                                Point::new(mid.x, mid.y - di),
                                Point::new(mid.x + di, mid.y),
                                Point::new(mid.x, mid.y + di),
                                Point::new(mid.x - di, mid.y),
                            ],
                            amber,
                        );
                    });
                }
            }
            BossNodeKind::CoolZone => {
                arena_sigils::paint_cool_zone_airborne(p, cam, view, sim, node, clock_ms);
            }
            BossNodeKind::PayRaisePack => {}
            BossNodeKind::StonePillar => {
                // Golem pre-shatter warning (`pillar_shatter_warn > 0`):
                // intensifying jagged glowing crimson-amber magma fissures, rapid seismic tremor,
                // and popping incandescent lava sparks across every active StonePillar!
                if sim.boss_arena.pillar_shatter_warn > Fixed::ZERO {
                    let prog = (Fixed::ONE
                        - (sim.boss_arena.pillar_shatter_warn / crate::sim::PILLAR_SHATTER_WARN))
                        .clamp(Fixed::ZERO, Fixed::ONE);
                    let tick =
                        ((clock_ms / 24) as i32).wrapping_add(node.x.to_int().wrapping_mul(3));
                    let j_px = (1 + (prog * Fixed::from_int(3)).to_int()).clamp(1, 4);
                    let jx = Fixed::from_int(if (tick & 1) == 0 { j_px } else { -j_px });
                    let jy = Fixed::from_int(if (tick & 2) == 0 {
                        j_px / 2
                    } else {
                        -(j_px / 2)
                    });
                    let strobe = ((clock_ms
                        / if prog > Fixed::from_ratio(65, 100) {
                            45
                        } else {
                            95
                        })
                        & 1)
                        == 0;
                    if let (Some(bot), Some(low), Some(hi), Some(top)) = (
                        project(
                            cam,
                            view,
                            [fixed(node.x), Fixed::from_int(6), fixed(node.y)],
                        ),
                        project(
                            cam,
                            view,
                            [fixed(node.x), Fixed::from_int(17), fixed(node.y)],
                        ),
                        project(
                            cam,
                            view,
                            [fixed(node.x), Fixed::from_int(29), fixed(node.y)],
                        ),
                        project(
                            cam,
                            view,
                            [fixed(node.x), Fixed::from_int(41), fixed(node.y)],
                        ),
                    ) {
                        let ink = Color::rgba(26, 6, 10, 240);
                        let lava = if prog > Fixed::from_ratio(65, 100) && strobe {
                            Color::rgba(255, 224, 96, 250)
                        } else {
                            Color::rgba(255, 92, 38, 244)
                        };
                        let core = Color::rgba(
                            255,
                            248,
                            198,
                            (150 + (prog * Fixed::from_int(102)).to_int()).clamp(140, 252) as u8,
                        );
                        let crack_w = Fixed::from_int(if prog > Fixed::from_ratio(55, 100) {
                            3
                        } else {
                            2
                        });

                        // Primary jagged magma fault climbing the column face!
                        p.with_world_depth(cam, base, -node.radius - Fixed::from_int(6), |p| {
                            let p0 = Point::new(bot.x - Fixed::from_int(5) + jx, bot.y + jy);
                            let p1 = Point::new(low.x + Fixed::from_int(5) + jx, low.y + jy);
                            let p2 = Point::new(hi.x - Fixed::from_int(6) + jx, hi.y + jy);
                            let p3 = Point::new(top.x + Fixed::from_int(4) + jx, top.y + jy);
                            for &(s0, s1) in &[(p0, p1), (p1, p2), (p2, p3)] {
                                p.line(s0, s1, ink, crack_w + Fixed::from_int(3));
                                p.line(s0, s1, lava, crack_w);
                                p.line(s0, s1, core, Fixed::ONE);
                            }
                            // Two secondary branching fissure fractures splitting out the sides!
                            let b1 = Point::new(
                                low.x - Fixed::from_int(10) + jx,
                                low.y - Fixed::from_int(3) + jy,
                            );
                            let b2 = Point::new(
                                hi.x + Fixed::from_int(10) + jx,
                                hi.y + Fixed::from_int(4) + jy,
                            );
                            for &(s0, s1) in &[(p1, b1), (p2, b2)] {
                                p.line(s0, s1, ink, Fixed::from_int(4));
                                p.line(s0, s1, lava, Fixed::from_int(2));
                                if prog > Fixed::from_ratio(45, 100) {
                                    p.line(s0, s1, core, Fixed::ONE);
                                }
                            }
                            // Escalating waist magma eruption pulse ring & flying glowing slag sparks!
                            let waist = Point::new(
                                (low.x + hi.x) * Fixed::HALF + jx,
                                (low.y + hi.y) * Fixed::HALF + jy,
                            );
                            let aura_r = Fixed::from_int(10) + prog * Fixed::from_int(16);
                            p.soft_ring(
                                waist,
                                aura_r,
                                Color::rgba(
                                    255,
                                    78,
                                    42,
                                    (125 + (prog * Fixed::from_int(115)).to_int()).clamp(110, 240)
                                        as u8,
                                ),
                                Fixed::from_int(2),
                            );
                            let sparks = 4 + (prog * Fixed::from_int(4)).to_int();
                            let st = (clock_ms / 26) as i32;
                            for k in 0..sparks {
                                let life = (st + k * 5 + node.x.to_int()) % 12;
                                let ang =
                                    Fixed::from_int((k * (360 / sparks.max(1)) + st * 9) % 360);
                                let dist_s = Fixed::from_int(6 + life * 2);
                                let sx = (waist.x + Fixed::cos_deg(ang) * dist_s).to_int() & !1;
                                let sy = (waist.y + Fixed::sin_deg(ang) * dist_s
                                    - Fixed::from_int(life))
                                .to_int()
                                    & !1;
                                let scol = if life < 4 {
                                    Color::rgba(255, 250, 198, 250)
                                } else if life < 8 {
                                    Color::rgba(255, 142, 42, 232)
                                } else {
                                    Color::rgba(232, 48, 48, 165)
                                };
                                p.fill(
                                    Rect::new(
                                        Fixed::from_int(sx),
                                        Fixed::from_int(sy),
                                        Fixed::from_int(if life < 5 { 4 } else { 2 }),
                                        Fixed::from_int(2),
                                    ),
                                    scol,
                                    Fixed::ZERO,
                                );
                            }
                        });
                    }
                }
            }
            BossNodeKind::AlarmNode => {
                // Violently shaking crimson alarm clock tethered to TheDeadline, ringing on every beat!
                let beat_phase = (node.timer * Fixed::from_int(18)).to_int();
                let shake_x = Fixed::from_int(if (beat_phase & 1) == 0 { 3 } else { -3 });
                let shake_y = Fixed::from_int(if ((beat_phase >> 1) & 1) == 0 { -1 } else { 1 });
                let shaken = Point::new(c.x + shake_x, c.y + shake_y);
                let top_w = [fixed(node.x), fixed(22.0), fixed(node.y)];
                let top = project(cam, view, top_w).unwrap_or(shaken);
                if let Some(boss) = sim.boss_node_owner(node.kind).map(|i| &sim.enemies[i]) {
                    let boss_w = [fixed(boss.x), fixed(20.0), fixed(boss.y)];
                    if let Some(bc) = project(cam, view, boss_w) {
                        p.with_segment_depth(cam, view, top_w, boss_w, Fixed::from_int(-6), |p| {
                            energy_tether(
                                p,
                                top,
                                bc,
                                Color::rgba(255, 76, 92, 165),
                                Color::rgba(255, 224, 112, 235),
                                clock_ms,
                                (node.x.to_int().unsigned_abs() ^ node.y.to_int().unsigned_abs())
                                    .wrapping_add(41),
                            );
                        });
                    }
                }
                p.with_world_depth(cam, base, -node.radius, |p| {
                    let sz = draw_node_sprite(p, shaken, r, FX_NODE_ALARM);
                    // Flashing brass bell sparks above the violently ringing alarm dome.
                    if ((clock_ms / 65) & 1) == 0 {
                        let bell_y = shaken.y - Fixed::from_int(sz / 2 + 2);
                        p.disc(
                            Point::new(shaken.x - Fixed::from_int(6), bell_y),
                            Fixed::from_int(3),
                            Color::rgba(255, 230, 108, 235),
                        );
                        p.disc(
                            Point::new(shaken.x + Fixed::from_int(6), bell_y),
                            Fixed::from_int(3),
                            Color::rgba(255, 230, 108, 235),
                        );
                    }
                    draw_hp_bar(
                        p,
                        Point::new(c.x, c.y - Fixed::from_int(sz / 2 + 4)),
                        node.hp,
                        node.max_hp,
                        Color::rgba(255, 92, 92, 245),
                    );
                });
            }
            BossNodeKind::StickyNote => {
                p.with_world_depth(cam, base, -node.radius, |p| {
                    let sz = draw_node_sprite(p, c, r, FX_NODE_STICKY);
                    draw_hp_bar(
                        p,
                        Point::new(c.x, c.y - Fixed::from_int(sz / 2)),
                        node.hp,
                        node.max_hp,
                        Color::rgba(255, 224, 96, 245),
                    );
                });
            }
            BossNodeKind::GoldStickyNote => {
                p.with_world_depth(cam, base, -node.radius, |p| {
                    let sz = draw_node_sprite(
                        p,
                        c,
                        r * Fixed::from_ratio(115, 100),
                        FX_NODE_STICKY_GOLD,
                    );
                    p.soft_ring(
                        c,
                        Fixed::from_int(sz * 65 / 100),
                        Color::rgba(255, 214, 72, 210),
                        Fixed::from_int(2),
                    );
                    draw_hp_bar(
                        p,
                        Point::new(c.x, c.y - Fixed::from_int(sz / 2)),
                        node.hp,
                        node.max_hp,
                        Color::rgba(255, 206, 62, 250),
                    );
                });
            }
            BossNodeKind::BugEgg => {
                if let Some(i) = sim.boss_node_owner(node.kind)
                    && sim.enemies[i].stagger_timer <= Fixed::ZERO
                {
                    let boss_w = [
                        fixed(sim.enemies[i].x),
                        fixed(14.0),
                        fixed(sim.enemies[i].y),
                    ];
                    if let Some(bp) = project(cam, view, boss_w) {
                        p.with_segment_depth(cam, view, base, boss_w, Fixed::from_int(-6), |p| {
                            if sim.enemies[i].phase >= 1 {
                                // P2+: crackling electrified violet umbilical tripwire!
                                energy_tether(
                                    p,
                                    c,
                                    bp,
                                    Color::rgba(192, 92, 255, 175),
                                    Color::rgba(242, 206, 255, 245),
                                    clock_ms,
                                    (node.x.to_int().unsigned_abs()
                                        ^ node.y.to_int().unsigned_abs())
                                    .wrapping_add(11),
                                );
                            } else {
                                // P1: soft pulsing organic violet umbilical link signaling Egg <-> Brood!
                                p.line(c, bp, Color::rgba(156, 62, 224, 96), Fixed::from_int(3));
                                p.line(c, bp, Color::rgba(222, 168, 255, 138), Fixed::ONE);
                                let ph = Fixed::from_ratio(
                                    (((clock_ms / 20)
                                        + (node.x.to_int().unsigned_abs() as u64) * 7)
                                        % 100) as i32,
                                    100,
                                );
                                let px = (c.x + (bp.x - c.x) * ph).to_int() & !1;
                                let py = (c.y + (bp.y - c.y) * ph).to_int() & !1;
                                p.fill(
                                    Rect::new(
                                        Fixed::from_int(px - 2),
                                        Fixed::from_int(py - 2),
                                        Fixed::from_int(4),
                                        Fixed::from_int(4),
                                    ),
                                    Color::rgba(232, 186, 255, 195),
                                    Fixed::ZERO,
                                );
                            }
                        });
                    }
                }
                p.with_world_depth(cam, base, -node.radius, |p| {
                    let sz = draw_node_sprite(p, c, r, FX_NODE_BUG_EGG);
                    draw_hp_bar(
                        p,
                        Point::new(c.x, c.y - Fixed::from_int(sz / 2)),
                        node.hp,
                        node.max_hp,
                        Color::rgba(196, 108, 255, 245),
                    );
                });
            }
            BossNodeKind::CryoCooler => {
                // 3D voxel CryoTank sits on StackStage; draw elevated HP bar above it when damaged.
                let bar_w = [fixed(node.x), Fixed::from_int(38), fixed(node.y)];
                if let Some(top) = project(cam, view, bar_w) {
                    p.with_world_depth(cam, bar_w, -node.radius, |p| {
                        draw_hp_bar(p, top, node.hp, node.max_hp, Color::rgba(88, 228, 255, 245));
                    });
                }
            }
            BossNodeKind::ServerRack => {
                // Dedicated 3D voxel rack (`SERVER_RACK_BURNING` / `SERVER_RACK_ONLINE`)
                // lives on StackStage; flames, soot smoke, arcs & rollback gauge render
                // together in `arena_sigils::paint_server_rack_vfx` after blackout pass.
            }
            BossNodeKind::BillDrone => {
                p.with_world_depth(cam, base, -node.radius, |p| {
                    let sz =
                        draw_node_sprite(p, c, r * Fixed::from_ratio(11, 10), FX_NODE_BILL_DRONE);
                    if sim.boss_arena.locked_ring_slot.is_some() {
                        route_arrow(
                            p,
                            Point::new(c.x, c.y - Fixed::from_int(sz / 2 + 17)),
                            (Fixed::ZERO, Fixed::ONE),
                            Color::rgb(255, 203, 60),
                        );
                    }
                    draw_hp_bar(
                        p,
                        Point::new(c.x, c.y - Fixed::from_int(sz / 2)),
                        node.hp,
                        node.max_hp,
                        Color::rgba(255, 198, 72, 245),
                    );
                });
            }
            BossNodeKind::DbShard => {
                // 3D-projected faceted emerald DB Shard pylon + glowing data stream to LegacyMonolith!
                let squash = Fixed::sin_deg(cam.pitch_deg).max(Fixed::from_ratio(28, 100));
                let ry = (r * squash).max(Fixed::from_int(3));
                p.ellipse(
                    c,
                    r * Fixed::from_ratio(11, 10),
                    ry * Fixed::from_ratio(11, 10),
                    Color::rgba(28, 178, 114, 72),
                );
                let top_w = [fixed(node.x), fixed(38.0), fixed(node.y)];
                let top = project(cam, view, top_w)
                    .unwrap_or(Point::new(c.x, c.y - r * Fixed::from_ratio(16, 10)));
                let cap = project(cam, view, [fixed(node.x), fixed(46.0), fixed(node.y)])
                    .unwrap_or(Point::new(top.x, top.y - Fixed::from_int(7)));
                let w =
                    (r * Fixed::from_ratio(42, 100)).clamp(Fixed::from_int(5), Fixed::from_int(14));
                // Animated emerald data-stream tether pulsing from pylon apex into LegacyMonolith core!
                if let Some(boss) = sim.boss_node_owner(node.kind).map(|i| &sim.enemies[i]) {
                    let boss_w = [fixed(boss.x), fixed(26.0), fixed(boss.y)];
                    if let Some(bc) = project(cam, view, boss_w) {
                        p.with_segment_depth(cam, view, top_w, boss_w, Fixed::from_int(-6), |p| {
                            energy_tether(
                                p,
                                top,
                                bc,
                                Color::rgba(38, 232, 146, 165),
                                Color::rgba(218, 255, 236, 245),
                                clock_ms,
                                (node.x.to_int().unsigned_abs() ^ node.y.to_int().unsigned_abs())
                                    .wrapping_add(37),
                            );
                        });
                    }
                }
                // 3-tone dark-outlined obsidian-steel obelisk shaft (lit left bevel, dark right
                // flank, glowing emerald core spine & bright copper collar specular).
                let wo = w + Fixed::from_int(2);
                let tw = w * Fixed::from_ratio(8, 10);
                let two = tw + Fixed::from_int(2);
                p.with_world_depth(cam, base, -node.radius, |p| {
                    p.quad(
                        [
                            Point::new(c.x - wo, c.y + Fixed::from_int(2)),
                            Point::new(c.x + wo, c.y + Fixed::from_int(2)),
                            Point::new(top.x + two, top.y - Fixed::from_int(2)),
                            Point::new(top.x - two, top.y - Fixed::from_int(2)),
                        ],
                        Color::rgba(10, 14, 18, 245),
                    );
                    // Lit left obsidian-slate metallic face
                    p.quad(
                        [
                            Point::new(c.x - w, c.y),
                            Point::new(c.x, c.y),
                            Point::new(top.x, top.y),
                            Point::new(top.x - tw, top.y),
                        ],
                        Color::rgba(34, 72, 60, 245),
                    );
                    // Shaded cool-indigo right face
                    p.quad(
                        [
                            Point::new(c.x, c.y),
                            Point::new(c.x + w, c.y),
                            Point::new(top.x + tw, top.y),
                            Point::new(top.x, top.y),
                        ],
                        Color::rgba(14, 30, 28, 245),
                    );
                    // Luminous emerald core conduit + bright white-mint specular spine
                    p.line(
                        Point::new(c.x, c.y - Fixed::from_int(2)),
                        top,
                        Color::rgba(46, 244, 158, 240),
                        (w * Fixed::from_ratio(45, 100)).max(Fixed::from_int(4)),
                    );
                    p.line(
                        Point::new(c.x, c.y - Fixed::from_int(2)),
                        top,
                        Color::rgba(218, 255, 236, 235),
                        Fixed::from_int(2),
                    );
                    // Forged copper collar with warm top catchlight
                    p.line(
                        Point::new(c.x - w, c.y),
                        Point::new(c.x + w, c.y),
                        Color::rgba(196, 134, 58, 240),
                        Fixed::from_int(4),
                    );
                    p.line(
                        Point::new(c.x - w, c.y - Fixed::from_int(2)),
                        Point::new(c.x, c.y - Fixed::from_int(2)),
                        Color::rgba(252, 212, 128, 235),
                        Fixed::from_int(2),
                    );
                    // Dark-outlined 2-tone faceted emerald crystal beacon crown!
                    p.quad(
                        [
                            Point::new(cap.x, cap.y - Fixed::from_int(2)),
                            Point::new(top.x + wo, top.y),
                            Point::new(
                                top.x,
                                top.y + w * Fixed::from_ratio(65, 100) + Fixed::from_int(2),
                            ),
                            Point::new(top.x - wo, top.y),
                        ],
                        Color::rgba(10, 18, 20, 245),
                    );
                    p.quad(
                        [
                            cap,
                            Point::new(top.x, top.y + w * Fixed::from_ratio(6, 10)),
                            Point::new(top.x - w, top.y),
                            cap,
                        ],
                        Color::rgba(136, 255, 206, 248),
                    );
                    p.quad(
                        [
                            cap,
                            Point::new(top.x + w, top.y),
                            Point::new(top.x, top.y + w * Fixed::from_ratio(6, 10)),
                            cap,
                        ],
                        Color::rgba(36, 214, 136, 248),
                    );
                    p.disc(
                        top,
                        (w * Fixed::from_ratio(35, 100)).max(Fixed::from_int(2)),
                        Color::rgba(238, 255, 248, 250),
                    );
                    if node.max_hp > Fixed::ZERO && node.hp < node.max_hp {
                        let bw = Fixed::from_int(30);
                        let frac = (node.hp / node.max_hp).clamp(Fixed::ZERO, Fixed::ONE);
                        p.fill(
                            Rect::new(
                                cap.x - bw / 2,
                                cap.y - Fixed::from_int(9),
                                bw,
                                Fixed::from_int(4),
                            ),
                            Color::rgba(10, 18, 16, 220),
                            Fixed::ZERO,
                        );
                        p.fill(
                            Rect::new(
                                cap.x - bw / 2,
                                cap.y - Fixed::from_int(9),
                                bw * frac,
                                Fixed::from_int(4),
                            ),
                            Color::rgba(56, 248, 162, 245),
                            Fixed::ZERO,
                        );
                    }
                });
            }
            BossNodeKind::GoldenBall => {
                // Orbiting Golden Basketball tethered to KunIdol with warm court glow!
                let top_w = [fixed(node.x), fixed(22.0), fixed(node.y)];
                let top =
                    project(cam, view, top_w).unwrap_or(Point::new(c.x, c.y - Fixed::from_int(14)));
                if let Some(boss) = sim.boss_node_owner(node.kind).map(|i| &sim.enemies[i]) {
                    let boss_w = [fixed(boss.x), fixed(22.0), fixed(boss.y)];
                    if let Some(bc) = project(cam, view, boss_w) {
                        p.with_segment_depth(cam, view, top_w, boss_w, Fixed::from_int(-6), |p| {
                            energy_tether(
                                p,
                                top,
                                bc,
                                Color::rgba(255, 152, 48, 155),
                                Color::rgba(255, 238, 184, 235),
                                clock_ms,
                                51,
                            );
                        });
                    }
                }
                p.with_world_depth(cam, top_w, -node.radius, |p| {
                    sky::sky_shape(
                        p,
                        top,
                        (r * Fixed::from_ratio(14, 10))
                            .clamp(Fixed::from_int(26), Fixed::from_int(56)),
                        crate::sim::SkyKind::Basketball,
                        Fixed::ZERO,
                        Fixed::from_int((clock_ms / 140) as i32),
                        clock_ms,
                    );
                    p.soft_ring(
                        top,
                        (r * Fixed::from_ratio(95, 100))
                            .clamp(Fixed::from_int(12), Fixed::from_int(26)),
                        Color::rgba(255, 214, 72, 200),
                        Fixed::from_int(2),
                    );
                    draw_hp_bar(
                        p,
                        Point::new(top.x, top.y - Fixed::from_int(18)),
                        node.hp,
                        node.max_hp,
                        Color::rgba(255, 174, 58, 250),
                    );
                });
            }
            BossNodeKind::FrogTotem => {
                // Golden MilkFrog resonance totem linked to MilkFrogKing with pulsing sonic arcs!
                let top_w = [fixed(node.x), fixed(34.0), fixed(node.y)];
                let top = project(cam, view, top_w)
                    .unwrap_or(Point::new(c.x, c.y - r * Fixed::from_ratio(14, 10)));
                if let Some(owner_idx) = sim.boss_node_owner(node.kind) {
                    let boss = &sim.enemies[owner_idx];
                    let laughing = boss.state == crate::sim::AiState::Laugh;
                    let resonating = laughing
                        || sim.frog_inhale_active()
                        || sim.boss_mechanic_shell_stacks(owner_idx) > 0;
                    let boss_mid_y = models::enemy_height(boss) * Fixed::from_ratio(55, 100);
                    let boss_w = [fixed(boss.x), boss_mid_y, fixed(boss.y)];
                    if let Some(bc) = project(cam, view, boss_w) {
                        p.with_segment_depth(cam, view, top_w, boss_w, Fixed::from_int(-6), |p| {
                            energy_tether(
                                p,
                                top,
                                bc,
                                Color::rgba(255, 212, 64, if laughing { 225 } else { 170 }),
                                Color::rgba(255, 248, 198, 245),
                                clock_ms,
                                (node.x.to_int().unsigned_abs() ^ node.y.to_int().unsigned_abs())
                                    .wrapping_add(73),
                            );
                        });
                        if resonating {
                            // Golden pulsing resonance ripple arc + travelling sonic rings from Totem -> FrogKing!
                            let speed_div = if laughing { 10u64 } else { 18u64 };
                            let seed_u = (node.x.to_int().unsigned_abs() as u64) * 13;
                            let mut prev_arc: Option<([Fixed; 3], Point)> = None;
                            let bow_h = Fixed::from_int(if laughing { 26 } else { 16 });
                            for step in 0..=8i32 {
                                let u = Fixed::from_ratio(step, 8);
                                let wx = node.x + (boss.x - node.x) * u;
                                let wz = node.y + (boss.y - node.y) * u;
                                let wave = Fixed::sin_deg(Fixed::from_int(
                                    ((clock_ms / 8) as i32 + step * 45) % 360,
                                )) * Fixed::from_int(if laughing { 4 } else { 2 });
                                let wy = Fixed::from_int(30)
                                    + u * (Fixed::ONE - u) * Fixed::from_int(4) * bow_h
                                    + wave;
                                let wpt = [fixed(wx), wy, fixed(wz)];
                                let cur = project(cam, view, wpt).map(|pt| (wpt, pt));
                                if let (Some((w0, p0)), Some((w1, p1))) = (prev_arc, cur) {
                                    p.with_segment_depth(
                                        cam,
                                        view,
                                        w0,
                                        w1,
                                        Fixed::from_int(-4),
                                        |p| {
                                            p.line(
                                                p0,
                                                p1,
                                                Color::rgba(
                                                    255,
                                                    214,
                                                    68,
                                                    if laughing { 186 } else { 108 },
                                                ),
                                                Fixed::from_int(if laughing { 4 } else { 2 }),
                                            );
                                            if laughing {
                                                p.line(
                                                    p0,
                                                    p1,
                                                    Color::rgba(255, 250, 210, 232),
                                                    Fixed::ONE,
                                                );
                                            }
                                        },
                                    );
                                }
                                prev_arc = cur;
                            }
                            let pulses = if laughing { 3u64 } else { 2u64 };
                            for k in 0..pulses {
                                let ph = (((clock_ms / speed_div) + seed_u + k * (100 / pulses))
                                    % 100) as i32;
                                let u = Fixed::from_ratio(ph, 100);
                                let wx = node.x + (boss.x - node.x) * u;
                                let wz = node.y + (boss.y - node.y) * u;
                                let wy = Fixed::from_int(30)
                                    + u * (Fixed::ONE - u) * Fixed::from_int(4) * bow_h;
                                let wpt = [fixed(wx), wy, fixed(wz)];
                                if let Some(rp) = project(cam, view, wpt) {
                                    let rr = Fixed::from_int(if laughing { 7 } else { 5 });
                                    p.with_world_depth(cam, wpt, Fixed::from_int(-4), |p| {
                                        p.soft_ring(
                                            rp,
                                            rr,
                                            Color::rgba(
                                                255,
                                                232,
                                                112,
                                                if laughing { 242 } else { 188 },
                                            ),
                                            Fixed::from_int(2),
                                        );
                                        p.disc(
                                            rp,
                                            Fixed::from_int(2),
                                            Color::rgba(255, 252, 224, 245),
                                        );
                                    });
                                }
                            }
                            // Concentric golden echo ripple pulsing outward from the totem crown during Laugh!
                            if laughing {
                                let echo_p = Fixed::from_ratio(((clock_ms / 14) % 100) as i32, 100);
                                let echo_r = Fixed::from_int(10) + echo_p * Fixed::from_int(26);
                                let echo_a = ((Fixed::ONE - echo_p) * Fixed::from_int(235))
                                    .to_int()
                                    .clamp(28, 235)
                                    as u8;
                                p.with_world_depth(cam, top_w, -node.radius, |p| {
                                    p.soft_ring(
                                        top,
                                        echo_r,
                                        Color::rgba(255, 228, 92, echo_a),
                                        Fixed::from_int(2),
                                    );
                                });
                            }
                        }
                    }
                }
                let w =
                    (r * Fixed::from_ratio(44, 100)).clamp(Fixed::from_int(6), Fixed::from_int(14));
                let wo = w + Fixed::from_int(2);
                p.with_world_depth(cam, base, -node.radius, |p| {
                    p.quad(
                        [
                            Point::new(c.x - wo, c.y + Fixed::from_int(2)),
                            Point::new(c.x + wo, c.y + Fixed::from_int(2)),
                            Point::new(top.x + wo, top.y - Fixed::from_int(2)),
                            Point::new(top.x - wo, top.y - Fixed::from_int(2)),
                        ],
                        Color::rgba(36, 24, 12, 245),
                    );
                    p.quad(
                        [
                            Point::new(c.x - w, c.y),
                            Point::new(c.x, c.y),
                            Point::new(top.x, top.y),
                            Point::new(top.x - w, top.y),
                        ],
                        Color::rgba(248, 210, 68, 245),
                    );
                    p.quad(
                        [
                            Point::new(c.x, c.y),
                            Point::new(c.x + w, c.y),
                            Point::new(top.x + w, top.y),
                            Point::new(top.x, top.y),
                        ],
                        Color::rgba(184, 134, 34, 245),
                    );
                    // Glowing mint-green MilkFrog eyes painted right onto the golden totem!
                    p.fill(
                        Rect::new(
                            top.x - w * Fixed::from_ratio(65, 100),
                            top.y + Fixed::from_int(4),
                            Fixed::from_int(4),
                            Fixed::from_int(4),
                        ),
                        Color::rgba(116, 224, 126, 250),
                        Fixed::ZERO,
                    );
                    p.fill(
                        Rect::new(
                            top.x + w * Fixed::from_ratio(25, 100),
                            top.y + Fixed::from_int(4),
                            Fixed::from_int(4),
                            Fixed::from_int(4),
                        ),
                        Color::rgba(116, 224, 126, 250),
                        Fixed::ZERO,
                    );
                    sky::sky_shape(
                        p,
                        Point::new(top.x, top.y - Fixed::from_int(8)),
                        Fixed::from_int(32),
                        crate::sim::SkyKind::FrogCrown,
                        Fixed::ZERO,
                        Fixed::ZERO,
                        clock_ms,
                    );
                    draw_hp_bar(
                        p,
                        Point::new(top.x, top.y - Fixed::from_int(24)),
                        node.hp,
                        node.max_hp,
                        Color::rgba(255, 222, 82, 250),
                    );
                });
            }
            BossNodeKind::PieSlice => {
                // Floating holographic Empty Promise Pie Slice tethered back to PieChartOverlord's
                // chart rim — shattering it snaps a cyan-gold recoil wave back into the Boss!
                let top_w = [fixed(node.x), fixed(20.0), fixed(node.y)];
                let top =
                    project(cam, view, top_w).unwrap_or(Point::new(c.x, c.y - Fixed::from_int(12)));
                if let Some(boss) = sim.boss_node_owner(node.kind).map(|i| &sim.enemies[i]) {
                    let boss_w = [fixed(boss.x), fixed(16.0), fixed(boss.y)];
                    if let Some(bc) = project(cam, view, boss_w) {
                        p.with_segment_depth(cam, view, top_w, boss_w, Fixed::from_int(-6), |p| {
                            energy_tether(
                                p,
                                top,
                                bc,
                                Color::rgba(72, 232, 252, 132),
                                Color::rgba(255, 228, 128, 225),
                                clock_ms,
                                (node.x.to_int().unsigned_abs() ^ node.y.to_int().unsigned_abs())
                                    .wrapping_add(89),
                            );
                        });
                    }
                }
                let urgent = node.timer < Fixed::from_ratio(3, 2);
                p.with_world_depth(cam, top_w, -node.radius, |p| {
                    sky::sky_shape(
                        p,
                        top,
                        (r * Fixed::from_ratio(145, 100))
                            .clamp(Fixed::from_int(28), Fixed::from_int(58)),
                        crate::sim::SkyKind::PieSlice,
                        Fixed::ZERO,
                        Fixed::from_int(if urgent { (clock_ms / 90) as i32 } else { 0 }),
                        clock_ms,
                    );
                    if urgent && ((clock_ms / 80) & 1) == 0 {
                        p.soft_ring(
                            top,
                            (r * Fixed::from_ratio(11, 10))
                                .clamp(Fixed::from_int(14), Fixed::from_int(30)),
                            Color::rgba(255, 86, 138, 220),
                            Fixed::from_int(2),
                        );
                    }
                    draw_hp_bar(
                        p,
                        Point::new(top.x, top.y - Fixed::from_int(20)),
                        node.hp,
                        node.max_hp,
                        Color::rgba(86, 236, 255, 250),
                    );
                });
            }
            BossNodeKind::None => {}
        }
    }
}

#[inline(never)]
fn boss_arena_laser_airborne(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &crate::sim::Sim,
    clock_ms: u64,
) {
    use crate::sim::BossRole;

    // 2. Golem / Deadline / LegacyMonolith rotating laser beam (shadow cones already on ground).
    //    Uses `sim.laser_clip()` so the beam physically stops right on any ApprovalZone shield dome
    //    rim and erupts in crackling emerald-white deflection sparks, and renders Golem's 360° beam
    //    as a thick incandescent molten magma-amber beam with fiery slag sparks off StonePillars!
    if sim.boss_arena.laser.active {
        let l = sim.boss_arena.laser;
        let (len, impact_xy) = sim.laser_clip();
        let ex = l.origin_x + Fixed::cos_rad(l.angle) * len;
        let ey = l.origin_y + Fixed::sin_rad(l.angle) * len;
        let caster = sim.sweep_caster();
        let is_monolith = caster.is_some_and(|e| e.boss_role == BossRole::LegacyMonolith);
        let is_golem = caster.is_some_and(|e| {
            e.boss_role == BossRole::Standard && e.kind == crate::data::EnemyId::Golem
        });
        let hit_pillar = impact_xy.is_none()
            && sim
                .laser_cover()
                .any(|(px, py, pr)| crate::sim::dist(ex, ey, px, py) <= pr + Fixed::from_int(18));
        let laser_a = [fixed(l.origin_x), fixed(16.0), fixed(l.origin_y)];
        let laser_b = [fixed(ex), fixed(16.0), fixed(ey)];
        if let Some((a, b)) = super::camera::project_segment(cam, view, laser_a, laser_b) {
            p.with_segment_depth(cam, view, laser_a, laser_b, Fixed::from_int(-6), |p| {
                if l.charge_timer > Fixed::ZERO {
                    let (dark_col, col, core_col, cyan_spark, w_out, w_mid) = if is_monolith {
                        (
                            Color::rgba(10, 30, 22, 210),
                            Color::rgba(58, 246, 162, 228),
                            Color::rgba(228, 255, 244, 242),
                            true,
                            8,
                            4,
                        )
                    } else if is_golem {
                        (
                            Color::rgba(36, 12, 8, 224),
                            Color::rgba(255, 146, 36, 236),
                            Color::rgba(255, 248, 186, 248),
                            false,
                            10,
                            6,
                        )
                    } else {
                        (
                            Color::rgba(32, 10, 18, 210),
                            Color::rgba(255, 68, 86, 228),
                            Color::rgba(255, 234, 232, 242),
                            false,
                            8,
                            4,
                        )
                    };
                    if crate::settings::enemy_bullet_contrast() {
                        let step = p.grid_step();
                        p.line(
                            a,
                            b,
                            Color::rgba(255, 255, 255, 232),
                            Fixed::from_int(w_out + step * 2),
                        );
                    }
                    p.line(a, b, dark_col, Fixed::from_int(w_out));
                    p.line(a, b, col, Fixed::from_int(w_mid));
                    p.line(a, b, core_col, Fixed::from_int(2));
                    // Marching targeting ticks + crackling pixel flare at charging muzzle!
                    let phase = ((clock_ms / 40) % 10) as i32;
                    for k in 0..4i32 {
                        let frac = Fixed::from_ratio(((k * 25 + phase * 3) % 92) + 4, 100);
                        let px = (a.x + (b.x - a.x) * frac).to_int() & !1;
                        let py = (a.y + (b.y - a.y) * frac).to_int() & !1;
                        p.fill(
                            Rect::new(
                                Fixed::from_int(px - 4),
                                Fixed::from_int(py - 4),
                                Fixed::from_int(8),
                                Fixed::from_int(8),
                            ),
                            dark_col,
                            Fixed::ZERO,
                        );
                        p.fill(
                            Rect::new(
                                Fixed::from_int(px - 2),
                                Fixed::from_int(py - 2),
                                Fixed::from_int(4),
                                Fixed::from_int(4),
                            ),
                            core_col,
                            Fixed::ZERO,
                        );
                    }
                    let flare_f = ((clock_ms / 34) as usize) % crate::materials::FX_IMPACT_FRAMES;
                    let sz = if is_golem { 28i32 } else { 24i32 };
                    let sx = (a.x.to_int() & !1) - sz / 2;
                    let sy = (a.y.to_int() & !1) - sz / 2;
                    crate::materials::with_impact_fx(cyan_spark, flare_f, |tex| {
                        p.blit_alpha(
                            Rect::new(
                                Fixed::from_int(sx),
                                Fixed::from_int(sy),
                                Fixed::from_int(sz),
                                Fixed::from_int(sz),
                            ),
                            tex,
                            220,
                        );
                    });
                } else {
                    let (outer_col, mid_col, core_col, cyan_spark, w_out, w_mid, w_core) =
                        if is_monolith {
                            (
                                Color::rgba(28, 224, 138, 120),
                                Color::rgba(52, 248, 168, 225),
                                Color::rgba(232, 255, 244, 252),
                                true,
                                18,
                                10,
                                4,
                            )
                        } else if is_golem {
                            // Thick incandescent molten magma-amber Core Meltdown beam!
                            (
                                Color::rgba(255, 76, 18, 138),
                                Color::rgba(255, 168, 38, 238),
                                Color::rgba(255, 250, 198, 254),
                                false,
                                24,
                                14,
                                6,
                            )
                        } else {
                            // Crisp crimson clock-hand laser (TheDeadline).
                            (
                                Color::rgba(255, 42, 68, 120),
                                Color::rgba(255, 78, 92, 228),
                                Color::rgba(255, 238, 236, 252),
                                false,
                                16,
                                9,
                                3,
                            )
                        };
                    if crate::settings::enemy_bullet_contrast() {
                        let step = p.grid_step();
                        p.line(
                            a,
                            b,
                            Color::rgba(255, 255, 255, 236),
                            Fixed::from_int(w_out + step * 2),
                        );
                    }
                    p.line(a, b, outer_col, Fixed::from_int(w_out));
                    p.line(a, b, mid_col, Fixed::from_int(w_mid));
                    p.line(a, b, core_col, Fixed::from_int(w_core));
                    // Animated travelling plasma / molten magma pulses racing down the beam!
                    let phase = ((clock_ms / 35) % 10) as i32;
                    let bead_sz = if is_golem { 10i32 } else { 8i32 };
                    for k in 0..4i32 {
                        let frac = Fixed::from_ratio(((k * 25 + phase * 3) % 92) + 4, 100);
                        let px = (a.x + (b.x - a.x) * frac).to_int() & !1;
                        let py = (a.y + (b.y - a.y) * frac).to_int() & !1;
                        p.fill(
                            Rect::new(
                                Fixed::from_int(px - bead_sz / 2),
                                Fixed::from_int(py - bead_sz / 2),
                                Fixed::from_int(bead_sz),
                                Fixed::from_int(bead_sz),
                            ),
                            core_col,
                            Fixed::ZERO,
                        );
                    }
                    // Blazing animated 8-frame pixel impact flare at muzzle & target!
                    let flare_f = ((clock_ms / 32) as usize) % crate::materials::FX_IMPACT_FRAMES;
                    let end_cyan = cyan_spark || impact_xy.is_some();
                    let end_sz = if is_golem && hit_pillar { 42i32 } else { 34i32 };
                    for &(pt, sz, is_c) in &[
                        (a, if is_golem { 28i32 } else { 24i32 }, cyan_spark),
                        (b, end_sz, end_cyan),
                    ] {
                        let sx = (pt.x.to_int() & !1) - sz / 2;
                        let sy = (pt.y.to_int() & !1) - sz / 2;
                        crate::materials::with_impact_fx(is_c, flare_f, |tex| {
                            p.blit(
                                Rect::new(
                                    Fixed::from_int(sx),
                                    Fixed::from_int(sy),
                                    Fixed::from_int(sz),
                                    Fixed::from_int(sz),
                                ),
                                tex,
                            );
                        });
                    }
                    // Molten slag ember spray bouncing off a StonePillar blocking Golem's magma beam!
                    if is_golem && hit_pillar {
                        let beam_dir = norm([b.x - a.x, b.y - a.y]);
                        let tang = [-beam_dir[1], beam_dir[0]];
                        p.disc(b, Fixed::from_int(14), Color::rgba(255, 132, 34, 148));
                        p.disc(b, Fixed::from_int(7), Color::rgba(255, 250, 198, 248));
                        let tick = (clock_ms / 22) as i32;
                        for k in 0..10i32 {
                            let life = (tick + k * 4) % 10;
                            let side = if (k & 1) == 0 {
                                Fixed::ONE
                            } else {
                                -Fixed::ONE
                            };
                            let spread = Fixed::from_int(6 + life * 4 + (k % 3) * 3);
                            let bounce = Fixed::from_int(4 + life * 3);
                            let lift = Fixed::from_int(life * 2 - (life * life) / 6);
                            let sx = ((b.x - beam_dir[0] * bounce + tang[0] * side * spread)
                                .to_int()
                                & !1)
                                - 1;
                            let sy = ((b.y - beam_dir[1] * bounce + tang[1] * side * spread
                                - lift)
                                .to_int()
                                & !1)
                                - 1;
                            let scol = if life < 3 {
                                Color::rgba(255, 252, 206, 252)
                            } else if life < 6 {
                                Color::rgba(255, 182, 48, 240)
                            } else {
                                Color::rgba(244, 72, 28, 175)
                            };
                            let ssz = if life < 4 { 4 } else { 2 };
                            p.fill(
                                Rect::new(
                                    Fixed::from_int(sx),
                                    Fixed::from_int(sy),
                                    Fixed::from_int(ssz),
                                    Fixed::from_int(ssz),
                                ),
                                scol,
                                Fixed::ZERO,
                            );
                        }
                    }
                }
            });

            // Physical emerald shield deflection arc + crackling sparks when laser hits an ApprovalZone dome!
            if let Some((ix, iy)) = impact_xy {
                let imp_w = [fixed(ix), fixed(16.0), fixed(iy)];
                if let Some(imp) = project(cam, view, imp_w) {
                    p.with_world_depth(cam, imp_w, Fixed::from_int(-10), |p| {
                        let firing = l.charge_timer <= Fixed::ZERO;
                        let beam_dir = norm([b.x - a.x, b.y - a.y]);
                        let tang = [-beam_dir[1], beam_dir[0]];
                        let arc_r = Fixed::from_int(if firing { 20 } else { 12 });
                        let curve_back = Fixed::from_int(if firing { 8 } else { 4 });
                        let mut prev_arc: Option<Point> = None;
                        for s in -2i32..=2 {
                            let f = Fixed::from_int(s) * Fixed::from_ratio(5, 10);
                            let bend = f * f;
                            let pt = Point::new(
                                imp.x + tang[0] * arc_r * f + beam_dir[0] * curve_back * bend,
                                imp.y + tang[1] * arc_r * f + beam_dir[1] * curve_back * bend,
                            );
                            if let Some(p0) = prev_arc {
                                p.line(
                                    p0,
                                    pt,
                                    Color::rgba(52, 242, 146, if firing { 205 } else { 135 }),
                                    Fixed::from_int(if firing { 6 } else { 4 }),
                                );
                                p.line(
                                    p0,
                                    pt,
                                    Color::rgba(232, 255, 244, if firing { 252 } else { 195 }),
                                    Fixed::from_int(2),
                                );
                            }
                            prev_arc = Some(pt);
                        }
                        // Crackling emerald-white shield deflection sparks ricocheting off the dome surface!
                        let spark_n = if firing { 8i32 } else { 4i32 };
                        let tick = (clock_ms / 26) as i32;
                        for k in 0..spark_n {
                            let life = (tick + k * 5) % 9;
                            let side = if (k & 1) == 0 {
                                Fixed::ONE
                            } else {
                                -Fixed::ONE
                            };
                            let spread = Fixed::from_int(6 + life * 4);
                            let bounce = Fixed::from_int(3 + (life * 2) + ((k * 3) % 7));
                            let sp_x = imp.x - beam_dir[0] * bounce + tang[0] * side * spread;
                            let sp_y = imp.y - beam_dir[1] * bounce + tang[1] * side * spread
                                - Fixed::from_int(life);
                            let sx = (sp_x.to_int() & !1) - 1;
                            let sy = (sp_y.to_int() & !1) - 1;
                            let col = if life < 3 {
                                Color::rgba(244, 255, 248, 252)
                            } else if life < 6 {
                                Color::rgba(92, 255, 174, 232)
                            } else {
                                Color::rgba(42, 206, 128, 155)
                            };
                            let sz = if life < 4 { 4 } else { 2 };
                            p.fill(
                                Rect::new(
                                    Fixed::from_int(sx),
                                    Fixed::from_int(sy),
                                    Fixed::from_int(sz),
                                    Fixed::from_int(sz),
                                ),
                                col,
                                Fixed::ZERO,
                            );
                        }
                    });
                }
            }
        }
    }
}

#[inline(never)]
fn boss_arena_hero_auras_airborne(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &crate::sim::Sim,
    clock_ms: u64,
) {
    // 2b. Hero-inside-ApprovalZone emerald shield aura + block-ripple pulse + Gold-buff uplift shimmer!
    if sim.player.alive {
        let hero_mid = [fixed(sim.player.x), fixed(16.0), fixed(sim.player.y)];
        if !p.occluded(hero_mid)
            && let Some(hc) = project(cam, view, hero_mid)
            && on_screen(view, hc)
        {
            let hr = radius_px(
                cam,
                view,
                hero_mid,
                fixed(sim.player.radius) + Fixed::from_int(10),
            )
            .clamp(Fixed::from_int(16), Fixed::from_int(42));
            p.with_world_depth(
                cam,
                hero_mid,
                -sim.player.radius - Fixed::from_int(6),
                |p| {
                    if sim.player_in_approval_zone() {
                        let pulse = Fixed::sin_deg(Fixed::from_int(((clock_ms / 5) % 360) as i32))
                            * Fixed::from_int(2);
                        let sr = hr + pulse;
                        // Translucent emerald bubble halo hugging the protected hero!
                        p.disc(hc, sr, Color::rgba(52, 234, 146, 44));
                        p.soft_ring(hc, sr, Color::rgba(96, 255, 178, 210), Fixed::from_int(2));
                        p.soft_ring(
                            hc,
                            (sr - Fixed::from_int(3)).max(Fixed::from_int(6)),
                            Color::rgba(226, 255, 242, 150),
                            Fixed::ONE,
                        );
                        // Upper-left crisp pixel specular gleam on the hero's personal shield bubble.
                        let gx = (hc.x - sr * Fixed::from_ratio(45, 100)).to_int() & !1;
                        let gy = (hc.y - sr * Fixed::from_ratio(48, 100)).to_int() & !1;
                        p.fill(
                            Rect::new(
                                Fixed::from_int(gx),
                                Fixed::from_int(gy),
                                Fixed::from_int(6),
                                Fixed::from_int(2),
                            ),
                            Color::rgba(238, 255, 248, 232),
                            Fixed::ZERO,
                        );
                        p.fill(
                            Rect::new(
                                Fixed::from_int(gx - 2),
                                Fixed::from_int(gy + 2),
                                Fixed::from_int(2),
                                Fixed::from_int(4),
                            ),
                            Color::rgba(238, 255, 248, 212),
                            Fixed::ZERO,
                        );
                    }
                    if sim.boss_arena.approval_block_flash > Fixed::ZERO {
                        let t = (sim.boss_arena.approval_block_flash / Fixed::from_ratio(7, 20))
                            .clamp(Fixed::ZERO, Fixed::ONE);
                        let prog = Fixed::ONE - t;
                        let rip_r =
                            hr * (Fixed::from_ratio(9, 10) + prog * Fixed::from_ratio(165, 100));
                        let a = (t * Fixed::from_int(250)).to_int().clamp(20, 250) as u8;
                        p.soft_ring(hc, rip_r, Color::rgba(104, 255, 182, a), Fixed::from_int(4));
                        p.soft_ring(
                            hc,
                            (rip_r - Fixed::from_int(2)).max(Fixed::from_int(4)),
                            Color::rgba(242, 255, 248, a),
                            Fixed::from_int(2),
                        );
                    }
                    if sim.boss_arena.pie.active && sim.boss_arena.pie.gold_buff_active {
                        // Rising warm golden uplift sparkles around the hero in PieChartOverlord's Gold sector!
                        let spin = ((clock_ms / 18) % 360) as i32;
                        for k in 0..4i32 {
                            let phase = ((clock_ms as i32 / 20) + k * 14) % 34;
                            let ang = Fixed::from_int((spin + k * 90) % 360);
                            let wpt = [
                                fixed(sim.player.x) + Fixed::cos_deg(ang) * Fixed::from_int(20),
                                Fixed::from_int(6 + phase),
                                fixed(sim.player.y) + Fixed::sin_deg(ang) * Fixed::from_int(20),
                            ];
                            if let Some(gp) = project(cam, view, wpt) {
                                let gx = gp.x.to_int() & !1;
                                let gy = gp.y.to_int() & !1;
                                p.fill(
                                    Rect::new(
                                        Fixed::from_int(gx),
                                        Fixed::from_int(gy),
                                        Fixed::from_int(4),
                                        Fixed::from_int(2),
                                    ),
                                    if (k & 1) == 0 {
                                        Color::rgba(255, 246, 178, 232)
                                    } else {
                                        Color::rgba(255, 206, 62, 212)
                                    },
                                    Fixed::ZERO,
                                );
                            }
                        }
                    }
                    // ScopeCreep sticky amber slow FX: tiny golden sticky paper flecks & amber drag wisps
                    // clinging around the hero's boots so the -28% slow reads immediately by eye!
                    if sim.player_in_sticky_patch() && sim.dash.timer <= Fixed::ZERO {
                        let tick = (clock_ms / 48) as i32;
                        let vx_s = sim.player.vx;
                        let vy_s = sim.player.vy;
                        let moving = vx_s != Fixed::ZERO || vy_s != Fixed::ZERO;
                        let drag_dir = if moving {
                            norm([-vx_s, -vy_s])
                        } else {
                            [Fixed::ZERO, Fixed::ONE]
                        };
                        for k in 0..6i32 {
                            let phase = ((clock_ms as i32 / 32) + k * 9) % 28;
                            let ang = Fixed::from_int(((clock_ms / 34) as i32 + k * 60) % 360);
                            let dist_f = Fixed::from_int(10 + (k % 3) * 5);
                            let trail = if moving {
                                Fixed::from_int(4 + (phase / 4))
                            } else {
                                Fixed::ZERO
                            };
                            let wpt = [
                                fixed(sim.player.x)
                                    + Fixed::cos_deg(ang) * dist_f
                                    + drag_dir[0] * trail,
                                Fixed::from_int(3 + (phase % 12)),
                                fixed(sim.player.y)
                                    + Fixed::sin_deg(ang) * dist_f
                                    + drag_dir[1] * trail,
                            ];
                            if let Some(fp) = project(cam, view, wpt) {
                                let fx = fp.x.to_int() & !1;
                                let fy = fp.y.to_int() & !1;
                                let fw = if ((tick + k) & 1) == 0 { 6 } else { 4 };
                                // Dark amber adhesive border + sticky note yellow fleck!
                                p.fill(
                                    Rect::new(
                                        Fixed::from_int(fx - 2),
                                        Fixed::from_int(fy - 2),
                                        Fixed::from_int(fw + 4),
                                        Fixed::from_int(6),
                                    ),
                                    Color::rgba(74, 38, 12, 198),
                                    Fixed::ZERO,
                                );
                                p.fill(
                                    Rect::new(
                                        Fixed::from_int(fx),
                                        Fixed::from_int(fy),
                                        Fixed::from_int(fw),
                                        Fixed::from_int(2),
                                    ),
                                    if (k & 1) == 0 {
                                        Color::rgba(255, 224, 86, 238)
                                    } else {
                                        Color::rgba(244, 168, 42, 224)
                                    },
                                    Fixed::ZERO,
                                );
                            }
                        }
                        // Stretched amber honey drag wisps pulling behind hero's boots.
                        if let Some(foot) = project(
                            cam,
                            view,
                            [fixed(sim.player.x), Fixed::from_int(4), fixed(sim.player.y)],
                        ) {
                            for side in [-1i32, 0, 1] {
                                let tail_pt = [
                                    fixed(sim.player.x)
                                        + drag_dir[0] * Fixed::from_int(18 + (side.abs() * 4))
                                        - drag_dir[1] * Fixed::from_int(side * 8),
                                    Fixed::from_int(2),
                                    fixed(sim.player.y)
                                        + drag_dir[1] * Fixed::from_int(18 + (side.abs() * 4))
                                        + drag_dir[0] * Fixed::from_int(side * 8),
                                ];
                                if let Some(tp) = project(cam, view, tail_pt) {
                                    p.line(
                                        foot,
                                        tp,
                                        Color::rgba(232, 146, 32, 172),
                                        Fixed::from_int(2),
                                    );
                                }
                            }
                        }
                    }
                    // TheBurnout diegetic hero overheat: rising orange-red heat-wave smoke wisps & ember sparks
                    // directly from the hero's feet/shoulders (scaling cleanly from 35% -> 85%+ — ZERO text!).
                    if sim.player_overheating() {
                        let heat_t = ((sim.boss_arena.heat_pct - Fixed::from_int(35))
                            / Fixed::from_int(55))
                        .clamp(Fixed::ZERO, Fixed::ONE);
                        let motes = (4 + (heat_t * Fixed::from_int(6)).to_int()).clamp(4, 10);
                        for k in 0..motes {
                            let phase = ((clock_ms as i32 / 18) + k * 13) % 44;
                            let frac = Fixed::from_ratio(phase, 44);
                            let ang = Fixed::from_int(
                                (((clock_ms / 24) as i32) + k * (360 / motes)) % 360,
                            );
                            let sway = Fixed::sin_deg(Fixed::from_int(
                                (((clock_ms / 10) as i32) + k * 67 + phase * 5) % 360,
                            )) * Fixed::from_int(5);
                            let rad = Fixed::from_int(8 + (k % 3) * 5);
                            let wpt = [
                                fixed(sim.player.x) + Fixed::cos_deg(ang) * rad + sway,
                                Fixed::from_int(6 + phase),
                                fixed(sim.player.y) + Fixed::sin_deg(ang) * rad,
                            ];
                            if let Some(sp) = project(cam, view, wpt) {
                                let sx = sp.x.to_int() & !1;
                                let sy = sp.y.to_int() & !1;
                                let fade = (Fixed::ONE - frac).clamp(Fixed::ZERO, Fixed::ONE);
                                let base_a = (fade
                                    * (Fixed::from_int(138) + heat_t * Fixed::from_int(110)))
                                .to_int()
                                .clamp(28, 248) as u8;
                                if (k & 1) == 0 {
                                    // Rising billowing orange-crimson heat-smoke wisp!
                                    let sw = if phase > 22 { 8 } else { 6 };
                                    let sh = if phase > 22 { 6 } else { 4 };
                                    p.fill(
                                        Rect::new(
                                            Fixed::from_int(sx - sw / 2),
                                            Fixed::from_int(sy - sh / 2),
                                            Fixed::from_int(sw),
                                            Fixed::from_int(sh),
                                        ),
                                        Color::rgba(
                                            224,
                                            68,
                                            34,
                                            (u16::from(base_a) * 62 / 100) as u8,
                                        ),
                                        Fixed::ZERO,
                                    );
                                    p.fill(
                                        Rect::new(
                                            Fixed::from_int(sx - sw / 4),
                                            Fixed::from_int(sy - sh / 4),
                                            Fixed::from_int((sw / 2).max(2)),
                                            Fixed::from_int((sh / 2).max(2)),
                                        ),
                                        Color::rgba(
                                            255,
                                            146,
                                            52,
                                            (u16::from(base_a) * 85 / 100) as u8,
                                        ),
                                        Fixed::ZERO,
                                    );
                                } else {
                                    // Rising incandescent orange-gold ember spark!
                                    p.fill(
                                        Rect::new(
                                            Fixed::from_int(sx - 2),
                                            Fixed::from_int(sy - 2),
                                            Fixed::from_int(6),
                                            Fixed::from_int(6),
                                        ),
                                        Color::rgba(
                                            42,
                                            12,
                                            10,
                                            (u16::from(base_a) * 75 / 100) as u8,
                                        ),
                                        Fixed::ZERO,
                                    );
                                    p.fill(
                                        Rect::new(
                                            Fixed::from_int(sx),
                                            Fixed::from_int(sy),
                                            Fixed::from_int(2),
                                            Fixed::from_int(2),
                                        ),
                                        if heat_t > Fixed::from_ratio(6, 10) {
                                            Color::rgba(255, 242, 152, base_a)
                                        } else {
                                            Color::rgba(255, 178, 58, base_a)
                                        },
                                        Fixed::ZERO,
                                    );
                                }
                            }
                        }
                    }
                    // TheBurnout CoolZone quench burst: vivid billowing white cooling steam cloud puff
                    // popping directly around the hero as heat smoke visibly extinguishes!
                    if sim.boss_arena.cool_quench_flash > Fixed::ZERO {
                        let t = (sim.boss_arena.cool_quench_flash / Fixed::from_ratio(7, 20))
                            .clamp(Fixed::ZERO, Fixed::ONE);
                        let prog = Fixed::ONE - t;
                        let a = (t * Fixed::from_int(242)).to_int().clamp(24, 242) as u8;
                        p.soft_ring(
                            hc,
                            hr * (Fixed::from_ratio(7, 10) + prog * Fixed::from_ratio(155, 100)),
                            Color::rgba(218, 250, 255, a),
                            Fixed::from_int(3),
                        );
                        for k in 0..8i32 {
                            let ang =
                                Fixed::from_int((k * 45 + ((clock_ms / 24) % 45) as i32) % 360);
                            let spread = Fixed::from_int(8) + prog * Fixed::from_int(34);
                            let lift =
                                Fixed::from_int(8) + prog * Fixed::from_int(30 + (k % 3) * 6);
                            let wpt = [
                                fixed(sim.player.x) + Fixed::cos_deg(ang) * spread,
                                lift,
                                fixed(sim.player.y) + Fixed::sin_deg(ang) * spread,
                            ];
                            if let Some(sp) = project(cam, view, wpt) {
                                let sx = sp.x.to_int() & !1;
                                let sy = sp.y.to_int() & !1;
                                let sw =
                                    (10 + ((prog * Fixed::from_int(8)).to_int() & !1)).clamp(8, 18);
                                let sh = (sw * 3 / 4).max(6) & !1;
                                p.fill(
                                    Rect::new(
                                        Fixed::from_int(sx - sw / 2),
                                        Fixed::from_int(sy - sh / 2),
                                        Fixed::from_int(sw),
                                        Fixed::from_int(sh),
                                    ),
                                    Color::rgba(196, 244, 255, (u16::from(a) * 72 / 100) as u8),
                                    Fixed::ZERO,
                                );
                                p.fill(
                                    Rect::new(
                                        Fixed::from_int(sx - sw / 3),
                                        Fixed::from_int(sy - sh / 2 - 2),
                                        Fixed::from_int((sw * 2 / 3).max(4)),
                                        Fixed::from_int((sh * 2 / 3).max(4)),
                                    ),
                                    Color::rgba(246, 254, 255, a),
                                    Fixed::ZERO,
                                );
                            }
                        }
                    }
                },
            );
        }
        // Subtle warm crimson edge shimmer when hero overheats >= 75% (ZERO text!).
        if sim.player_overheating() && sim.boss_arena.heat_pct >= Fixed::from_int(75) {
            let edge_t = ((sim.boss_arena.heat_pct - Fixed::from_int(75)) / Fixed::from_int(25))
                .clamp(Fixed::ZERO, Fixed::ONE);
            let pulse = (Fixed::sin_deg(Fixed::from_int(((clock_ms / 4) % 360) as i32))
                + Fixed::ONE)
                * Fixed::HALF;
            let a_outer = ((Fixed::from_int(24) + edge_t * Fixed::from_int(42))
                * (Fixed::from_ratio(72, 100) + pulse * Fixed::from_ratio(28, 100)))
            .to_int()
            .clamp(16, 72) as u8;
            let band = Fixed::from_int(10 + (edge_t * Fixed::from_int(8)).to_int());
            let col = Color::rgba(255, 62, 36, a_outer);
            p.fill(Rect::new(view.x, view.y, view.w, band), col, Fixed::ZERO);
            p.fill(
                Rect::new(view.x, view.y + view.h - band, view.w, band),
                col,
                Fixed::ZERO,
            );
            p.fill(
                Rect::new(
                    view.x,
                    view.y + band,
                    band,
                    (view.h - band * 2).max(Fixed::ZERO),
                ),
                col,
                Fixed::ZERO,
            );
            p.fill(
                Rect::new(
                    view.x + view.w - band,
                    view.y + band,
                    band,
                    (view.h - band * 2).max(Fixed::ZERO),
                ),
                col,
                Fixed::ZERO,
            );
        }
    }
}

#[inline(never)]
fn boss_arena_rebounds_and_spotlight_airborne(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &crate::sim::Sim,
    clock_ms: u64,
) {
    // 2c. PieChartOverlord `PieSlice` counterplay recoil beam snapping back into the Boss / dividers!
    if sim.boss_arena.pie.slice_rebound_flash > Fixed::ZERO
        && let Some(pie_boss) = sim
            .enemies
            .iter()
            .find(|e| e.alive && e.kind == crate::data::EnemyId::PieChartOverlord)
    {
        let (ox, oy) = sim.boss_arena.pie.slice_rebound_origin;
        let t = (sim.boss_arena.pie.slice_rebound_flash / Fixed::from_ratio(2, 5))
            .clamp(Fixed::ZERO, Fixed::ONE);
        let prog = Fixed::ONE - t;
        let w0 = [fixed(ox), fixed(20.0), fixed(oy)];
        let w1 = [fixed(pie_boss.x), fixed(22.0), fixed(pie_boss.y)];
        if let (Some(p0), Some(p1)) = (project(cam, view, w0), project(cam, view, w1)) {
            let a = (t * Fixed::from_int(248)).to_int().clamp(28, 248) as u8;
            p.with_segment_depth(cam, view, w0, w1, Fixed::from_int(-10), |p| {
                p.line(
                    p0,
                    p1,
                    Color::rgba(72, 242, 255, a / 2),
                    Fixed::from_int(12),
                );
                p.line(p0, p1, Color::rgba(255, 216, 78, a), Fixed::from_int(6));
                p.line(p0, p1, Color::rgba(244, 254, 255, a), Fixed::from_int(2));
                let bolt = Point::new(p0.x + (p1.x - p0.x) * prog, p0.y + (p1.y - p0.y) * prog);
                p.disc(bolt, Fixed::from_int(8), Color::rgba(92, 248, 255, a));
                p.disc(bolt, Fixed::from_int(4), Color::rgba(255, 252, 224, a));
                let flare_f = ((clock_ms / 28) as usize) % crate::materials::FX_IMPACT_FRAMES;
                let sz = 36i32;
                crate::materials::with_impact_fx(true, flare_f, |tex| {
                    p.blit_alpha(
                        Rect::new(
                            Fixed::from_int((p1.x.to_int() & !1) - sz / 2),
                            Fixed::from_int((p1.y.to_int() & !1) - sz / 2),
                            Fixed::from_int(sz),
                            Fixed::from_int(sz),
                        ),
                        tex,
                        a,
                    );
                });
            });
        }
    }

    // 2c-ii. TheDeadline AlarmNode laser-jam reverse energy bolt into the Boss!
    if sim.alarm_rebound_flash > Fixed::ZERO
        && let Some(deadline_boss) = sim
            .enemies
            .iter()
            .find(|e| e.alive && e.kind == crate::data::EnemyId::TheDeadline)
    {
        let (ox, oy) = sim.alarm_rebound_origin;
        let t = (sim.alarm_rebound_flash / Fixed::from_ratio(9, 20)).clamp(Fixed::ZERO, Fixed::ONE);
        let prog = Fixed::ONE - t;
        let w0 = [fixed(ox), fixed(22.0), fixed(oy)];
        let w1 = [fixed(deadline_boss.x), fixed(22.0), fixed(deadline_boss.y)];
        if let (Some(p0), Some(p1)) = (project(cam, view, w0), project(cam, view, w1)) {
            let a = (t * Fixed::from_int(248)).to_int().clamp(28, 248) as u8;
            p.with_segment_depth(cam, view, w0, w1, Fixed::from_int(-10), |p| {
                p.line(p0, p1, Color::rgba(255, 68, 86, a / 2), Fixed::from_int(11));
                p.line(p0, p1, Color::rgba(255, 214, 88, a), Fixed::from_int(5));
                p.line(p0, p1, Color::rgba(255, 250, 224, a), Fixed::from_int(2));
                let bolt = Point::new(p0.x + (p1.x - p0.x) * prog, p0.y + (p1.y - p0.y) * prog);
                p.disc(bolt, Fixed::from_int(8), Color::rgba(255, 92, 96, a));
                p.disc(bolt, Fixed::from_int(4), Color::rgba(255, 248, 212, a));
                let flare_f = ((clock_ms / 28) as usize) % crate::materials::FX_IMPACT_FRAMES;
                let sz = 34i32;
                crate::materials::with_impact_fx(false, flare_f, |tex| {
                    p.blit_alpha(
                        Rect::new(
                            Fixed::from_int((p1.x.to_int() & !1) - sz / 2),
                            Fixed::from_int((p1.y.to_int() & !1) - sz / 2),
                            Fixed::from_int(sz),
                            Fixed::from_int(sz),
                        ),
                        tex,
                        a,
                    );
                });
            });
        }
    }

    // 2c-iii. MilkFrogKing FrogTotem shattered resonance recoil bolt straight into the King!
    if sim.frog_rebound_flash > Fixed::ZERO
        && let Some(frog_boss) = sim
            .enemies
            .iter()
            .find(|e| e.alive && e.kind == crate::data::EnemyId::MilkFrogKing)
    {
        let (ox, oy) = sim.frog_rebound_origin;
        let t = (sim.frog_rebound_flash / Fixed::from_ratio(9, 20)).clamp(Fixed::ZERO, Fixed::ONE);
        let prog = Fixed::ONE - t;
        let w0 = [fixed(ox), fixed(28.0), fixed(oy)];
        let w1 = [fixed(frog_boss.x), fixed(26.0), fixed(frog_boss.y)];
        if let (Some(p0), Some(p1)) = (project(cam, view, w0), project(cam, view, w1)) {
            let a = (t * Fixed::from_int(248)).to_int().clamp(28, 248) as u8;
            p.with_segment_depth(cam, view, w0, w1, Fixed::from_int(-10), |p| {
                p.line(
                    p0,
                    p1,
                    Color::rgba(92, 244, 152, a / 2),
                    Fixed::from_int(12),
                );
                p.line(p0, p1, Color::rgba(255, 220, 76, a), Fixed::from_int(6));
                p.line(p0, p1, Color::rgba(255, 254, 224, a), Fixed::from_int(2));
                let bolt = Point::new(p0.x + (p1.x - p0.x) * prog, p0.y + (p1.y - p0.y) * prog);
                p.disc(bolt, Fixed::from_int(9), Color::rgba(255, 224, 82, a));
                p.disc(bolt, Fixed::from_int(4), Color::rgba(255, 255, 232, a));
                let flare_f = ((clock_ms / 28) as usize) % crate::materials::FX_IMPACT_FRAMES;
                let sz = 36i32;
                crate::materials::with_impact_fx(true, flare_f, |tex| {
                    p.blit_alpha(
                        Rect::new(
                            Fixed::from_int((p1.x.to_int() & !1) - sz / 2),
                            Fixed::from_int((p1.y.to_int() & !1) - sz / 2),
                            Fixed::from_int(sz),
                            Fixed::from_int(sz),
                        ),
                        tex,
                        a,
                    );
                });
            });
        }
    }

    // 2d. KunIdol airborne stage spotlight cones + Golden Basketball dunk-rebound arc into head!
    if sim.boss_arena.spotlight.active {
        let spot = &sim.boss_arena.spotlight;
        for &(sx, sy, active) in &[
            (spot.x, spot.y, true),
            (spot.twin_x, spot.twin_y, spot.twin_active),
        ] {
            if !active {
                continue;
            }
            if let (Some(base_c), Some(sky_c)) = (
                project(cam, view, [fixed(sx), Fixed::from_int(2), fixed(sy)]),
                project(
                    cam,
                    view,
                    [
                        fixed(sx) - Fixed::from_int(24),
                        Fixed::from_int(140),
                        fixed(sy),
                    ],
                ),
            ) && on_screen(view, base_c)
            {
                let sr = radius_px(
                    cam,
                    view,
                    [fixed(sx), Fixed::from_int(2), fixed(sy)],
                    spot.radius,
                )
                .clamp(Fixed::from_int(28), Fixed::from_int(96));
                let top_w = (sr * Fixed::from_ratio(28, 100)).max(Fixed::from_int(8));
                p.with_world_depth(
                    cam,
                    [fixed(sx), Fixed::from_int(36), fixed(sy)],
                    Fixed::ZERO,
                    |p| {
                        p.quad(
                            [
                                Point::new(sky_c.x - top_w, sky_c.y),
                                Point::new(sky_c.x + top_w, sky_c.y),
                                Point::new(base_c.x + sr * Fixed::from_ratio(82, 100), base_c.y),
                                Point::new(base_c.x - sr * Fixed::from_ratio(82, 100), base_c.y),
                            ],
                            Color::rgba(255, 238, 168, 22),
                        );
                    },
                );
            }
        }
    }
    if sim.boss_arena.kun_rebound_flash > Fixed::ZERO
        && let Some(kun) = sim
            .enemies
            .iter()
            .find(|e| e.alive && e.kind == crate::data::EnemyId::KunIdol)
    {
        let (ox, oy) = sim.boss_arena.kun_rebound_origin;
        let t = (sim.boss_arena.kun_rebound_flash / Fixed::from_ratio(2, 5))
            .clamp(Fixed::ZERO, Fixed::ONE);
        let prog = Fixed::ONE - t;
        let arc_pt = |u: Fixed| -> [Fixed; 3] {
            let wx = ox + (kun.x - ox) * u;
            let wz = oy + (kun.y - oy) * u;
            let lift = u * (Fixed::ONE - u) * Fixed::from_int(4) * Fixed::from_int(76);
            let wy = Fixed::from_int(22) + Fixed::from_int(12) * u + lift;
            [fixed(wx), wy, fixed(wz)]
        };
        let a = (t * Fixed::from_int(250)).to_int().clamp(32, 250) as u8;
        let mut prev: Option<([Fixed; 3], Point)> = None;
        for step in 0..=8i32 {
            let u = prog * Fixed::from_ratio(step, 8);
            let wpt = arc_pt(u);
            let cur = project(cam, view, wpt).map(|pt| (wpt, pt));
            if let (Some((w0, p0)), Some((w1, p1))) = (prev, cur) {
                p.with_segment_depth(cam, view, w0, w1, Fixed::from_int(-6), |p| {
                    p.line(
                        p0,
                        p1,
                        Color::rgba(255, 162, 42, (u16::from(a) * 2 / 3) as u8),
                        Fixed::from_int(8),
                    );
                    p.line(p0, p1, Color::rgba(255, 224, 96, a), Fixed::from_int(4));
                    p.line(p0, p1, Color::rgba(255, 254, 228, a), Fixed::from_int(2));
                });
            }
            prev = cur;
        }
        let ball_w = arc_pt(prog);
        if let Some(ball_pt) = project(cam, view, ball_w) {
            p.with_world_depth(cam, ball_w, Fixed::from_int(-10), |p| {
                p.disc(
                    ball_pt,
                    Fixed::from_int(14),
                    Color::rgba(255, 214, 72, a / 2),
                );
                sky::sky_shape(
                    p,
                    ball_pt,
                    Fixed::from_int(32),
                    crate::sim::SkyKind::Basketball,
                    Fixed::ZERO,
                    Fixed::from_int((clock_ms / 45) as i32),
                    clock_ms,
                );
            });
        }
        // Explosive golden dunk impact starburst right on KunIdol's head as the ball slams in!
        let kun_head_y = models::enemy_height(kun) * Fixed::from_ratio(86, 100);
        let head_w = [fixed(kun.x), kun_head_y, fixed(kun.y)];
        if prog > Fixed::from_ratio(62, 100)
            && let Some(head) = project(cam, view, head_w)
        {
            p.with_world_depth(cam, head_w, -kun.radius - Fixed::from_int(6), |p| {
                let burst_r = Fixed::from_int(14) + prog * Fixed::from_int(26);
                p.soft_ring(
                    head,
                    burst_r,
                    Color::rgba(255, 224, 88, a),
                    Fixed::from_int(3),
                );
                for ray in 0..8i32 {
                    let ang = Fixed::from_int(ray * 45 + ((clock_ms / 18) % 45) as i32);
                    let tip = Point::new(
                        head.x + Fixed::cos_deg(ang) * burst_r,
                        head.y + Fixed::sin_deg(ang) * burst_r,
                    );
                    p.line(head, tip, Color::rgba(255, 246, 178, a), Fixed::from_int(2));
                }
                let flare_f = ((clock_ms / 28) as usize) % crate::materials::FX_IMPACT_FRAMES;
                let sz = 40i32;
                crate::materials::with_impact_fx(false, flare_f, |tex| {
                    p.blit_alpha(
                        Rect::new(
                            Fixed::from_int((head.x.to_int() & !1) - sz / 2),
                            Fixed::from_int((head.y.to_int() & !1) - sz / 2),
                            Fixed::from_int(sz),
                            Fixed::from_int(sz),
                        ),
                        tex,
                        a,
                    );
                });
            });
        }
    }
}

#[inline(never)]
fn boss_arena_entities_airborne(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &crate::sim::Sim,
    third_person: bool,
    clock_ms: u64,
) {
    use crate::sim::BossRole;

    // 4. Elevated Boss FX (entrance rubble, 404 chromatic scanlines, Mechanic-Shell
    //    orbiting armor pips, BSOD stagger lightning, and 3D weakpoint antenna).
    //    (Floor-plane Boss role rings now live strictly BELOW actors in `boss_arena_ground_fx`.)
    let pad_squash = Fixed::sin_deg(cam.pitch_deg).max(Fixed::from_ratio(34, 100));
    for (idx, e) in sim.enemies.iter().enumerate() {
        if !sim.tower.live_at(e.x, e.y) {
            continue;
        }
        if !e.alive || (!e.kind.def().boss && e.boss_role == BossRole::Standard) {
            continue;
        }
        let base = [fixed(e.x), fixed(14.0), fixed(e.y)];
        if p.occluded(base) {
            continue;
        }
        let Some(c) = project(cam, view, base) else {
            continue;
        };
        if !on_screen(view, c) {
            continue;
        }
        let r = radius_px(cam, view, base, fixed(e.radius));
        // Mechanic-Shell Physical Armor Halo (`boss_mechanic_shell_stacks > 0`):
        // orbiting crystalline/hexagonal armor shield pips in each Boss's accent color!
        let shell_stacks = sim.boss_mechanic_shell_stacks(idx);
        if shell_stacks > 0 && e.stagger_timer <= Fixed::ZERO {
            paint_boss_mechanic_shell_halo(p, cam, view, e, shell_stacks, clock_ms);
        }
        // Overheated TheBurnout (`>= 65%`): rising incandescent white-gold furnace embers!
        if e.boss_role == BossRole::Standard
            && e.kind == crate::data::EnemyId::TheBurnout
            && sim.burnout_overheated()
        {
            for k in 0..6i32 {
                let phase = ((clock_ms as i32 / 18) + k * 11) % 40;
                let ang = Fixed::from_int((((clock_ms / 22) as i32) + k * 60) % 360);
                let er = e.radius * Fixed::from_ratio(75 + (k % 3) * 18, 100);
                let wpt = [
                    fixed(e.x) + Fixed::cos_deg(ang) * er,
                    Fixed::from_int(8 + phase),
                    fixed(e.y) + Fixed::sin_deg(ang) * er,
                ];
                if let Some(ep) = project(cam, view, wpt) {
                    let ex = ep.x.to_int() & !1;
                    let ey = ep.y.to_int() & !1;
                    let col = if (k & 1) == 0 {
                        Color::rgba(255, 252, 214, 240)
                    } else {
                        Color::rgba(255, 198, 68, 224)
                    };
                    p.with_world_depth(cam, wpt, Fixed::from_int(-3), |p| {
                        p.fill(
                            Rect::new(
                                Fixed::from_int(ex - 2),
                                Fixed::from_int(ey - 2),
                                Fixed::from_int(6),
                                Fixed::from_int(6),
                            ),
                            Color::rgba(46, 12, 10, 185),
                            Fixed::ZERO,
                        );
                        p.fill(
                            Rect::new(
                                Fixed::from_int(ex),
                                Fixed::from_int(ey),
                                Fixed::from_int(2),
                                Fixed::from_int(2),
                            ),
                            col,
                            Fixed::ZERO,
                        );
                    });
                }
            }
        }
        if e.boss_role == BossRole::DebtCollector && e.anim < Fixed::from_ratio(14, 10) {
            // Wall-breach flying pixel rubble debris during the Collector's entrance!
            let burst_r = r * (Fixed::ONE + e.anim * Fixed::from_ratio(16, 10));
            let ba = ((Fixed::from_ratio(14, 10) - e.anim) * 170)
                .to_int()
                .clamp(0, 240) as u8;
            let cx = c.x.to_int() & !1;
            let cy = c.y.to_int() & !1;
            let br = burst_r.to_int() & !1;
            p.with_world_depth(cam, base, -e.radius - Fixed::from_int(4), |p| {
                for k in 0..6i32 {
                    let ang = Fixed::from_int(k * 60 + 25);
                    let dx = (Fixed::cos_deg(ang) * Fixed::from_int(br)).to_int() & !1;
                    let dy = (Fixed::sin_deg(ang) * Fixed::from_int(br) * pad_squash).to_int() & !1;
                    let col = if (k & 1) == 0 {
                        Color::rgba(255, 198, 72, ba)
                    } else {
                        Color::rgba(255, 76, 112, ba)
                    };
                    p.fill(
                        Rect::new(
                            Fixed::from_int(cx + dx - 4),
                            Fixed::from_int(cy + dy - 2),
                            Fixed::from_int(8),
                            Fixed::from_int(4),
                        ),
                        col,
                        Fixed::ZERO,
                    );
                }
            });
        } else if e.boss_role == BossRole::Undefined404 {
            p.with_world_depth(cam, base, -e.radius - Fixed::from_int(6), |p| {
                paint_undefined404_glitch_morph_airborne(p, view, sim, e, c, r, clock_ms);
            });
        }
        if e.stagger_timer > Fixed::ZERO {
            // BSOD Stagger: crackling animated cobalt-cyan short-circuit arcs hugging the 3D chassis
            // + horizontal BSOD glitch bars + animated cyan FX_IMPACT spark burst!
            let jt = (clock_ms / 28) as i32;
            let body_w = [fixed(e.x), fixed(22.0), fixed(e.y)];
            let body_c = project(cam, view, body_w).unwrap_or(c);
            let cx = body_c.x.to_int() & !1;
            let cy = body_c.y.to_int() & !1;
            let rx = (r.to_int() & !1).clamp(16, 62);
            p.with_world_depth(cam, body_w, -e.radius - Fixed::from_int(8), |p| {
                for k in 0..3i32 {
                    let a0 = Fixed::from_int((jt * 47 + k * 120) % 360);
                    let a1 = a0 + Fixed::from_int(115 + ((jt + k * 23) % 40));
                    let p0 = Point::new(
                        body_c.x + Fixed::cos_deg(a0) * r * Fixed::from_ratio(72, 100),
                        body_c.y + Fixed::sin_deg(a0) * r * Fixed::from_ratio(58, 100),
                    );
                    let p1 = Point::new(
                        body_c.x + Fixed::cos_deg(a1) * r * Fixed::from_ratio(72, 100),
                        body_c.y + Fixed::sin_deg(a1) * r * Fixed::from_ratio(58, 100),
                    );
                    let dx = p1.x - p0.x;
                    let dy = p1.y - p0.y;
                    let s = if ((jt + k) & 1) == 0 {
                        Fixed::from_ratio(18, 100)
                    } else {
                        -Fixed::from_ratio(18, 100)
                    };
                    let mid = Point::new((p0.x + p1.x) / 2 + dy * s, (p0.y + p1.y) / 2 - dx * s);
                    for seg in [(p0, mid), (mid, p1)] {
                        p.line(
                            seg.0,
                            seg.1,
                            Color::rgba(42, 134, 255, 165),
                            Fixed::from_int(5),
                        );
                        p.line(
                            seg.0,
                            seg.1,
                            Color::rgba(116, 236, 255, 240),
                            Fixed::from_int(2),
                        );
                        p.line(seg.0, seg.1, Color::rgba(248, 254, 255, 250), Fixed::ONE);
                    }
                }
                // Stepped BSOD horizontal glitch bars tearing across the stunned boss chassis.
                for b in 0..3i32 {
                    let shift = ((((jt * 5 + b * 11) % 13) - 6) * 2) & !1;
                    let by = (cy - rx / 2 + b * (rx / 3).max(6)) & !1;
                    let bw = ((rx * (9 + (b % 2) * 3) / 10) & !1).max(16);
                    let col = if b == 1 {
                        Color::rgba(232, 248, 255, 185)
                    } else {
                        Color::rgba(52, 152, 255, 195)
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
                // Animated cyan pixel spark burst popping around the stunned chassis.
                let sf = ((clock_ms / 34) as usize) % crate::materials::FX_IMPACT_FRAMES;
                let sp_a = Fixed::from_int(((clock_ms / 18) % 360) as i32);
                let sp_x = ((body_c.x + Fixed::cos_deg(sp_a) * r * Fixed::from_ratio(62, 100))
                    .to_int()
                    & !1)
                    - 12;
                let sp_y = ((body_c.y + Fixed::sin_deg(sp_a) * r * Fixed::from_ratio(48, 100))
                    .to_int()
                    & !1)
                    - 12;
                crate::materials::with_impact_fx(true, sf, |tex| {
                    p.blit(
                        Rect::new(
                            Fixed::from_int(sp_x),
                            Fixed::from_int(sp_y),
                            Fixed::from_int(24),
                            Fixed::from_int(24),
                        ),
                        tex,
                    );
                });
                // Unmistakable golden dizzy-star halo orbiting above the staggered Boss's crown!
                let boss_top = models::enemy_height(e);
                if let Some(crown) = project(
                    cam,
                    view,
                    [fixed(e.x), boss_top + Fixed::from_int(6), fixed(e.y)],
                ) {
                    let orbit_r = (r * Fixed::from_ratio(62, 100))
                        .clamp(Fixed::from_int(14), Fixed::from_int(32));
                    let orbit_ry = (orbit_r * Fixed::from_ratio(42, 100)).max(Fixed::from_int(6));
                    p.pixel_ring_ellipse(
                        crown,
                        orbit_r,
                        orbit_ry,
                        Color::rgba(255, 214, 72, 165),
                        Fixed::from_int(2),
                    );
                    let spin_deg = ((clock_ms / 5) % 360) as i32;
                    for k in 0..3i32 {
                        let ang = Fixed::from_int((spin_deg + k * 120) % 360);
                        let sx = (crown.x + Fixed::cos_deg(ang) * orbit_r).to_int() & !1;
                        let sy = (crown.y + Fixed::sin_deg(ang) * orbit_ry).to_int() & !1;
                        p.fill(
                            Rect::new(
                                Fixed::from_int(sx - 4),
                                Fixed::from_int(sy - 2),
                                Fixed::from_int(10),
                                Fixed::from_int(6),
                            ),
                            Color::rgba(24, 14, 28, 225),
                            Fixed::ZERO,
                        );
                        p.fill(
                            Rect::new(
                                Fixed::from_int(sx - 2),
                                Fixed::from_int(sy),
                                Fixed::from_int(6),
                                Fixed::from_int(2),
                            ),
                            Color::rgb(255, 224, 78),
                            Fixed::ZERO,
                        );
                        p.fill(
                            Rect::new(
                                Fixed::from_int(sx),
                                Fixed::from_int(sy - 2),
                                Fixed::from_int(2),
                                Fixed::from_int(6),
                            ),
                            Color::rgb(255, 250, 206),
                            Fixed::ZERO,
                        );
                    }
                }
            });
        } else if third_person
            && let Some(ant) = project(
                cam,
                view,
                [
                    fixed(e.x),
                    models::enemy_height(e) + Fixed::from_int(14),
                    fixed(e.y),
                ],
            )
        {
            // 3D On-Site weakpoint antenna target reticle (3x BSOD stagger buildup!):
            // vertical energy stalk + breathing cyan diamond lock-on + 4 crosshair ticks.
            let ant_w = [
                fixed(e.x),
                models::enemy_height(e) + Fixed::from_int(14),
                fixed(e.y),
            ];
            let pulse =
                Fixed::sin_deg(Fixed::from_int(((clock_ms / 4) % 360) as i32)) * Fixed::from_int(2);
            p.with_world_depth(cam, ant_w, Fixed::from_int(-6), |p| {
                if let Some(crown) = project(
                    cam,
                    view,
                    [
                        fixed(e.x),
                        (models::enemy_height(e) - Fixed::from_int(2)).max(Fixed::ZERO),
                        fixed(e.y),
                    ],
                ) {
                    p.line(
                        crown,
                        ant,
                        Color::rgba(78, 238, 255, 165),
                        Fixed::from_int(2),
                    );
                }
                let d = Fixed::from_int(14) + pulse;
                let tick = Fixed::from_int(5);
                let col = Color::rgba(82, 244, 255, 240);
                let top = Point::new(ant.x, ant.y - d);
                let right = Point::new(ant.x + d, ant.y);
                let bot = Point::new(ant.x, ant.y + d);
                let left = Point::new(ant.x - d, ant.y);
                p.line(top, right, col, Fixed::from_int(2));
                p.line(right, bot, col, Fixed::from_int(2));
                p.line(bot, left, col, Fixed::from_int(2));
                p.line(left, top, col, Fixed::from_int(2));
                p.line(
                    Point::new(ant.x, ant.y - d - tick),
                    top,
                    col,
                    Fixed::from_int(2),
                );
                p.line(
                    Point::new(ant.x, ant.y + d + tick),
                    bot,
                    col,
                    Fixed::from_int(2),
                );
                p.line(
                    Point::new(ant.x - d - tick, ant.y),
                    left,
                    col,
                    Fixed::from_int(2),
                );
                p.line(
                    Point::new(ant.x + d + tick, ant.y),
                    right,
                    col,
                    Fixed::from_int(2),
                );
                p.disc(ant, Fixed::from_int(4), Color::rgba(255, 248, 178, 250));
            });
        }
    }

    // 4a. MergeHell live crackling Red-Cyan Git Conflict Laser Tether between HEAD & incoming!
    {
        let head = sim.enemies.iter().find(|e| {
            e.alive
                && e.hp > Fixed::ZERO
                && e.boss_role == BossRole::Standard
                && e.kind == crate::data::EnemyId::MergeHell
                && !e.merge_frozen()
                && e.stagger_timer <= Fixed::ZERO
        });
        let incoming = sim.enemies.iter().find(|e| {
            e.alive
                && e.hp > Fixed::ZERO
                && e.boss_role == BossRole::MergeIncoming
                && !e.merge_frozen()
                && e.stagger_timer <= Fixed::ZERO
        });
        if let (Some(h), Some(inc)) = (head, incoming)
            && sim.tower.live_at(h.x, h.y)
            && sim.tower.live_at(inc.x, inc.y)
        {
            let wh = [fixed(h.x), fixed(22.0), fixed(h.y)];
            let winc = [fixed(inc.x), fixed(22.0), fixed(inc.y)];
            if let Some((a, b)) = super::camera::project_segment(cam, view, wh, winc) {
                p.with_segment_depth(cam, view, wh, winc, Fixed::from_int(-6), |p| {
                    // Dual opposing red (HEAD) + cyan (incoming) crackling conflict arcs!
                    energy_tether(
                        p,
                        a,
                        b,
                        Color::rgba(255, 64, 82, 195),
                        Color::rgba(255, 224, 210, 245),
                        clock_ms,
                        19,
                    );
                    energy_tether(
                        p,
                        Point::new(a.x, a.y + Fixed::from_int(2)),
                        Point::new(b.x, b.y - Fixed::from_int(2)),
                        Color::rgba(62, 218, 255, 195),
                        Color::rgba(224, 252, 255, 245),
                        clock_ms.wrapping_add(47),
                        43,
                    );
                    // Central crackling Git merge conflict spark flash!
                    let mx = ((a.x + b.x) / 2).to_int() & !1;
                    let my = ((a.y + b.y) / 2).to_int() & !1;
                    if ((clock_ms / 65) & 1) == 0 {
                        p.fill(
                            Rect::new(
                                Fixed::from_int(mx - 4),
                                Fixed::from_int(my - 4),
                                Fixed::from_int(8),
                                Fixed::from_int(8),
                            ),
                            Color::rgba(255, 252, 240, 240),
                            Fixed::ZERO,
                        );
                    }
                });
            }
        }
    }

    // 4a-2. BSOD Stagger electric cobalt-cyan pixel glitch scanlines across staggered bosses!
    for e in &sim.enemies {
        if !e.alive
            || e.stagger_timer <= Fixed::ZERO
            || (!e.kind.def().boss && e.boss_role == BossRole::Standard)
            || !sim.tower.live_at(e.x, e.y)
        {
            continue;
        }
        let body_w = [fixed(e.x), fixed(24.0), fixed(e.y)];
        if let Some(bc) = project(cam, view, body_w)
            && on_screen(view, bc)
        {
            let tick = (clock_ms / 55) as i32;
            p.with_world_depth(cam, body_w, -e.radius - Fixed::from_int(8), |p| {
                for k in 0..3i32 {
                    let h = (tick.wrapping_mul(17) + k.wrapping_mul(31)) & 15;
                    let ox = ((h - 8) * 2) & !1;
                    let oy = ((k - 1) * 10 + ((tick + k) & 3) * 2) & !1;
                    let w = (18 + (h & 7) * 2) & !1;
                    let col = if (k + tick) & 1 == 0 {
                        Color::rgba(64, 184, 255, 215)
                    } else {
                        Color::rgba(222, 248, 255, 235)
                    };
                    p.fill(
                        Rect::new(
                            Fixed::from_int((bc.x.to_int() & !1) + ox - w / 2),
                            Fixed::from_int((bc.y.to_int() & !1) + oy),
                            Fixed::from_int(w),
                            Fixed::from_int(2),
                        ),
                        col,
                        Fixed::ZERO,
                    );
                }
            });
        }
    }
}

/// MilkFrogKing cheek-inflate vacuum wind vortex: 12 inward-rushing golden-white wind streaks
/// converging radially from `FROG_INHALE_RADIUS (360u)` straight into MilkFrogKing's mouth/body,
/// accelerating in speed & thickness as `frog_inhale_progress()` climbs from `0 -> 1`!
fn paint_frog_inhale_vortex_airborne(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &crate::sim::Sim,
    clock_ms: u64,
) {
    if !sim.frog_inhale_active() {
        return;
    }
    let Some(frog) = sim.frog_inhale_caster() else {
        return;
    };
    if !sim.tower.live_at(frog.x, frog.y) {
        return;
    }
    let prog = sim.frog_inhale_progress();
    let prog_f = prog.to_f32();
    let outer_r = crate::sim::FROG_INHALE_RADIUS.to_f32();
    let inner_r = (frog.radius.to_f32() * 0.52).max(20.0);
    let speed = 0.0014 + prog_f * 0.0022;
    let tail_len = 58.0 + prog_f * 58.0;
    let outer_w = Fixed::from_int(4 + (prog * Fixed::from_int(3)).to_int());
    let core_w = Fixed::from_int(2 + (prog * Fixed::from_int(2)).to_int());
    let base_a = (135.0 + prog_f * 110.0).clamp(110.0, 248.0);

    // 12 inward-rushing golden-white spiral wind streaks from 360u -> mouth!
    for k in 0..12i32 {
        let raw = (clock_ms as f32) * speed + (k as f32) * 0.273;
        let phase = raw - raw.floor(); // 0..1 moving radially inward
        let eased = phase * phase * (0.45 + 0.55 * phase) * 0.65 + phase * 0.35;
        let r_head = outer_r - eased * (outer_r - inner_r);
        let r_tail = (r_head + tail_len).min(outer_r + 6.0);
        let r_mid = (r_head + r_tail) * 0.5;
        let base_ang = (k as f32) * 30.0 + ((clock_ms / 40) % 360) as f32 * 0.35;
        let pt_at = |r_u: f32| -> [Fixed; 3] {
            let t_in = (1.0 - (r_u - inner_r) / (outer_r - inner_r).max(1.0)).clamp(0.0, 1.0);
            let swirl = (1.0 - t_in) * 20.0;
            let deg = Fixed::from_f32(base_ang + swirl);
            let wy = Fixed::from_f32(4.0 + t_in * t_in * 20.0);
            [
                fixed(frog.x) + Fixed::cos_deg(deg) * Fixed::from_f32(r_u),
                wy,
                fixed(frog.y) + Fixed::sin_deg(deg) * Fixed::from_f32(r_u),
            ]
        };
        let p_tail = pt_at(r_tail);
        let p_mid = pt_at(r_mid);
        let p_head = pt_at(r_head);
        if let (Some(a), Some(m), Some(b)) = (
            project(cam, view, p_tail),
            project(cam, view, p_mid),
            project(cam, view, p_head),
        ) {
            let env = (1.0 - (phase - 0.55).abs() * 1.4).clamp(0.32, 1.0);
            let a_col = (base_a * env).clamp(48.0, 248.0) as u8;
            let gold = Color::rgba(255, 214, 78, (u16::from(a_col) * 78 / 100) as u8);
            let white = Color::rgba(255, 252, 224, a_col);
            p.with_segment_depth(cam, view, p_tail, p_mid, Fixed::from_int(-4), |p| {
                p.line(a, m, gold, outer_w);
                p.line(a, m, white, core_w);
            });
            p.with_segment_depth(cam, view, p_mid, p_head, Fixed::from_int(-4), |p| {
                p.line(m, b, gold, outer_w);
                p.line(m, b, white, core_w);
                // Leading golden-white wind dart tip rushing into the cheeks!
                let bx = b.x.to_int() & !1;
                let by = b.y.to_int() & !1;
                p.fill(
                    Rect::new(
                        Fixed::from_int(bx - 2),
                        Fixed::from_int(by - 2),
                        Fixed::from_int(4),
                        Fixed::from_int(4),
                    ),
                    white,
                    Fixed::ZERO,
                );
            });
        }
    }

    // Pulsing golden cheek-pressure glow right around MilkFrogKing's inflating mouth!
    let mouth_y = models::enemy_height(frog) * Fixed::from_ratio(62, 100);
    let mouth_w = [fixed(frog.x), mouth_y, fixed(frog.y)];
    if let Some(mouth) = project(cam, view, mouth_w)
        && on_screen(view, mouth)
    {
        let halo_r = Fixed::from_int(14) + prog * Fixed::from_int(18);
        let a = (95 + (prog * Fixed::from_int(145)).to_int()).clamp(80, 244) as u8;
        p.with_world_depth(cam, mouth_w, -frog.radius - Fixed::from_int(4), |p| {
            p.soft_ring(
                mouth,
                halo_r,
                Color::rgba(255, 232, 108, a),
                Fixed::from_int(3),
            );
            p.soft_ring(
                mouth,
                (halo_r * Fixed::from_ratio(62, 100)).max(Fixed::from_int(6)),
                Color::rgba(255, 252, 226, a),
                Fixed::from_int(2),
            );
        });
    }
}

/// ScopeCreep Golden P0 Domino Chain-Peel cascade: 20 fluttering golden-yellow pixel paper
/// scraps scattering across the arena + a bright peel shockwave back into ScopeCreep!
fn paint_scope_peel_cascade_airborne(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &crate::sim::Sim,
    clock_ms: u64,
) {
    if sim.boss_arena.scope_peel_flash <= Fixed::ZERO {
        return;
    }
    let t =
        (sim.boss_arena.scope_peel_flash / Fixed::from_ratio(9, 20)).clamp(Fixed::ZERO, Fixed::ONE);
    let prog = Fixed::ONE - t;
    let a = (t * Fixed::from_int(250)).to_int().clamp(28, 250) as u8;
    let boss = sim.enemies.iter().find(|e| {
        e.alive
            && e.boss_role == crate::sim::BossRole::Standard
            && e.kind == crate::data::EnemyId::ScopeCreep
    });
    let (cx, cy) = boss.map_or_else(
        || {
            let (rx0, ry0, rw, rh) = sim.boss_arena_rect();
            (rx0 + rw * Fixed::HALF, ry0 + rh * Fixed::HALF)
        },
        |b| (b.x, b.y),
    );

    // 20 fluttering golden-yellow & pale-amber pixel sticky-note scraps scattering outward!
    let flip_tick = (clock_ms / 36) as i32;
    for k in 0..20i32 {
        let ang =
            Fixed::from_int((k * 18 + (k % 3) * 7 + (prog * Fixed::from_int(38)).to_int()) % 360);
        let speed_mul = Fixed::from_ratio(55 + (k * 23) % 75, 100);
        let dist_w = Fixed::from_int(22) + prog * Fixed::from_int(270) * speed_mul;
        let arc_h = Fixed::from_int(10 + (k % 5) * 6) + prog * Fixed::from_int(44 + (k % 4) * 8)
            - prog * prog * Fixed::from_int(18);
        let wpt = [
            fixed(cx) + Fixed::cos_deg(ang) * dist_w,
            arc_h.max(Fixed::from_int(4)),
            fixed(cy) + Fixed::sin_deg(ang) * dist_w,
        ];
        if !p.occluded(wpt)
            && let Some(sp) = project(cam, view, wpt)
            && on_screen(view, sp)
        {
            let sx = sp.x.to_int() & !1;
            let sy = sp.y.to_int() & !1;
            let tumble = (flip_tick + k * 3) & 3;
            let (sw, sh) = match tumble {
                0 => (8, 6),
                1 => (6, 4),
                2 => (4, 6),
                _ => (8, 4),
            };
            // Dark brown-amber paper border + bright golden-yellow scrap + curled cream corner!
            p.with_world_depth(cam, wpt, Fixed::from_int(-3), |p| {
                p.fill(
                    Rect::new(
                        Fixed::from_int(sx - sw / 2 - 2),
                        Fixed::from_int(sy - sh / 2 - 2),
                        Fixed::from_int(sw + 4),
                        Fixed::from_int(sh + 4),
                    ),
                    Color::rgba(68, 36, 12, (u16::from(a) * 82 / 100) as u8),
                    Fixed::ZERO,
                );
                p.fill(
                    Rect::new(
                        Fixed::from_int(sx - sw / 2),
                        Fixed::from_int(sy - sh / 2),
                        Fixed::from_int(sw),
                        Fixed::from_int(sh),
                    ),
                    if (k % 3) == 0 {
                        Color::rgba(255, 246, 174, a)
                    } else {
                        Color::rgba(255, 212, 62, a)
                    },
                    Fixed::ZERO,
                );
                p.fill(
                    Rect::new(
                        Fixed::from_int(sx + sw / 2 - 2),
                        Fixed::from_int(sy + sh / 2 - 2),
                        Fixed::from_int(2),
                        Fixed::from_int(2),
                    ),
                    Color::rgba(255, 254, 224, a),
                    Fixed::ZERO,
                );
            });
        }
    }

    // Bright golden snap-shockwave burst right onto ScopeCreep as it shrinks & staggers!
    let bc_w = [fixed(cx), Fixed::from_int(24), fixed(cy)];
    if let Some(bc) = project(cam, view, bc_w)
        && on_screen(view, bc)
    {
        p.with_world_depth(cam, bc_w, Fixed::from_int(-32), |p| {
            let burst_r = Fixed::from_int(16) + prog * Fixed::from_int(44);
            p.soft_ring(
                bc,
                burst_r,
                Color::rgba(255, 224, 78, a),
                Fixed::from_int(4),
            );
            p.soft_ring(
                bc,
                (burst_r * Fixed::from_ratio(68, 100)).max(Fixed::from_int(6)),
                Color::rgba(255, 252, 212, a),
                Fixed::from_int(2),
            );
            let flare_f = ((clock_ms / 28) as usize) % crate::materials::FX_IMPACT_FRAMES;
            let sz = 42i32;
            crate::materials::with_impact_fx(false, flare_f, |tex| {
                p.blit_alpha(
                    Rect::new(
                        Fixed::from_int((bc.x.to_int() & !1) - sz / 2),
                        Fixed::from_int((bc.y.to_int() & !1) - sz / 2),
                        Fixed::from_int(sz),
                        Fixed::from_int(sz),
                    ),
                    tex,
                    a,
                );
            });
        });
    }
}

/// Brood umbilical BugEgg backlash: vivid burning magenta-acid surge bolt + crackling tether flare
/// racing from `brood_backlash_origin` straight into Brood's body with an armor-shatter flash!
fn paint_brood_backlash_airborne(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &crate::sim::Sim,
    clock_ms: u64,
) {
    if sim.boss_arena.brood_backlash_flash <= Fixed::ZERO {
        return;
    }
    let Some(brood) = sim.enemies.iter().find(|e| {
        e.alive
            && e.boss_role == crate::sim::BossRole::Standard
            && e.kind == crate::data::EnemyId::Brood
    }) else {
        return;
    };
    let (ox, oy) = sim.boss_arena.brood_backlash_origin;
    let t = (sim.boss_arena.brood_backlash_flash / Fixed::from_ratio(9, 20))
        .clamp(Fixed::ZERO, Fixed::ONE);
    let prog = Fixed::ONE - t;
    let a = (t * Fixed::from_int(252)).to_int().clamp(28, 252) as u8;
    let w0 = [fixed(ox), Fixed::from_int(14), fixed(oy)];
    let w1 = [fixed(brood.x), Fixed::from_int(22), fixed(brood.y)];
    let (Some(p0), Some(p1)) = (project(cam, view, w0), project(cam, view, w1)) else {
        return;
    };

    // Burning magenta-acid surge beam + crackling tether flare along the umbilical cord!
    p.with_segment_depth(cam, view, w0, w1, Fixed::from_int(-8), |p| {
        p.line(
            p0,
            p1,
            Color::rgba(168, 42, 238, (u16::from(a) * 65 / 100) as u8),
            Fixed::from_int(12),
        );
        p.line(p0, p1, Color::rgba(255, 76, 218, a), Fixed::from_int(6));
        p.line(p0, p1, Color::rgba(232, 255, 168, a), Fixed::from_int(2));
        energy_tether(
            p,
            p0,
            p1,
            Color::rgba(255, 68, 206, a),
            Color::rgba(218, 255, 118, a),
            clock_ms,
            61,
        );

        // High-speed acid-magenta surge orb racing from popped egg -> Brood carapace!
        let u = (prog * Fixed::from_ratio(14, 10)).clamp(Fixed::ZERO, Fixed::ONE);
        let bolt = Point::new(p0.x + (p1.x - p0.x) * u, p0.y + (p1.y - p0.y) * u);
        p.disc(bolt, Fixed::from_int(10), Color::rgba(248, 66, 212, a));
        p.disc(bolt, Fixed::from_int(5), Color::rgba(238, 255, 178, a));
    });

    // Carapace armor-shatter flash + 6 flying shattered violet chitin shards bursting off Brood!
    if prog > Fixed::from_ratio(28, 100) {
        p.with_world_depth(cam, w1, -brood.radius - Fixed::from_int(6), |p| {
            let shatter_r = Fixed::from_int(14) + prog * Fixed::from_int(38);
            p.soft_ring(
                p1,
                shatter_r,
                Color::rgba(236, 98, 255, a),
                Fixed::from_int(3),
            );
            p.soft_ring(
                p1,
                (shatter_r * Fixed::from_ratio(66, 100)).max(Fixed::from_int(6)),
                Color::rgba(212, 252, 92, a),
                Fixed::from_int(2),
            );
            for k in 0..6i32 {
                let ang = Fixed::from_int((k * 60 + 20) % 360);
                let dist_px = Fixed::from_int(10) + prog * Fixed::from_int(34);
                let cx = p1.x + Fixed::cos_deg(ang) * dist_px;
                let cy = p1.y + Fixed::sin_deg(ang) * dist_px - prog * Fixed::from_int(8);
                let d = Fixed::from_int(5);
                p.quad(
                    [
                        Point::new(cx, cy - d),
                        Point::new(cx + d, cy),
                        Point::new(cx, cy + d),
                        Point::new(cx - d, cy),
                    ],
                    Color::rgba(28, 8, 44, a),
                );
                let di = Fixed::from_int(3);
                p.quad(
                    [
                        Point::new(cx, cy - di),
                        Point::new(cx + di, cy),
                        Point::new(cx, cy + di),
                        Point::new(cx - di, cy),
                    ],
                    if (k & 1) == 0 {
                        Color::rgba(218, 112, 255, a)
                    } else {
                        Color::rgba(198, 244, 78, a)
                    },
                );
            }
            let flare_f = ((clock_ms / 28) as usize) % crate::materials::FX_IMPACT_FRAMES;
            let sz = 38i32;
            crate::materials::with_impact_fx(false, flare_f, |tex| {
                p.blit_alpha(
                    Rect::new(
                        Fixed::from_int((p1.x.to_int() & !1) - sz / 2),
                        Fixed::from_int((p1.y.to_int() & !1) - sz / 2),
                        Fixed::from_int(sz),
                        Fixed::from_int(sz),
                    ),
                    tex,
                    a,
                );
            });
        });
    }
}

/// TheBurnout CryoCooler shatter airborne frost nova: 12 diamond ice shards radiating across
/// `CRYO_EXTINGUISH_RADIUS (260u)` + billowing frosty cryo vapor & icy impact burst!
fn paint_cryo_shatter_airborne(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &crate::sim::Sim,
    clock_ms: u64,
) {
    if sim.boss_arena.cryo_shatter_flash <= Fixed::ZERO {
        return;
    }
    let t = (sim.boss_arena.cryo_shatter_flash / Fixed::from_ratio(11, 20))
        .clamp(Fixed::ZERO, Fixed::ONE);
    let prog = Fixed::ONE - t;
    let a = (t * Fixed::from_int(250)).to_int().clamp(24, 250) as u8;
    let (ox, oy) = sim.boss_arena.cryo_shatter_origin;
    let nova_r = (crate::sim::CRYO_EXTINGUISH_RADIUS * prog).max(Fixed::from_int(18));

    // 12 crystalline diamond ice shards bursting outward right along the frost nova wave!
    for k in 0..12i32 {
        let ang = Fixed::from_int((k * 30 + ((clock_ms / 20) % 30) as i32) % 360);
        let dist_w = nova_r * Fixed::from_ratio(88 + (k % 3) * 8, 100);
        let wy = Fixed::from_int(14 + (k % 3) * 6) + prog * Fixed::from_int(16);
        let wpt = [
            fixed(ox) + Fixed::cos_deg(ang) * dist_w,
            wy,
            fixed(oy) + Fixed::sin_deg(ang) * dist_w,
        ];
        if !p.occluded(wpt)
            && let Some(sp) = project(cam, view, wpt)
            && on_screen(view, sp)
        {
            let d = Fixed::from_int(if (k & 1) == 0 { 7 } else { 5 });
            let di = d - Fixed::from_int(2);
            // Dark navy crystal outline + faceted cyan-white ice diamond!
            p.with_world_depth(cam, wpt, Fixed::from_int(-4), |p| {
                p.quad(
                    [
                        Point::new(sp.x, sp.y - d),
                        Point::new(sp.x + d, sp.y),
                        Point::new(sp.x, sp.y + d),
                        Point::new(sp.x - d, sp.y),
                    ],
                    Color::rgba(12, 32, 54, a),
                );
                p.quad(
                    [
                        Point::new(sp.x, sp.y - di),
                        Point::new(sp.x + di, sp.y),
                        Point::new(sp.x, sp.y + di),
                        Point::new(sp.x - di, sp.y),
                    ],
                    if (k & 1) == 0 {
                        Color::rgba(122, 244, 255, a)
                    } else {
                        Color::rgba(238, 254, 255, a)
                    },
                );
                p.fill(
                    Rect::new(
                        Fixed::from_int((sp.x.to_int() & !1) - 2),
                        Fixed::from_int((sp.y.to_int() & !1) - 2),
                        Fixed::from_int(2),
                        Fixed::from_int(2),
                    ),
                    Color::rgba(255, 255, 255, a),
                    Fixed::ZERO,
                );
            });
        }
    }

    // Icy blast flare + rising frost vapor cloud at the shattered CryoCooler tank!
    let org_w = [fixed(ox), Fixed::from_int(20), fixed(oy)];
    if let Some(org) = project(cam, view, org_w)
        && on_screen(view, org)
    {
        let flare_f = ((clock_ms / 28) as usize) % crate::materials::FX_IMPACT_FRAMES;
        let sz = 46i32;
        p.with_world_depth(cam, org_w, Fixed::from_int(-14), |p| {
            crate::materials::with_impact_fx(true, flare_f, |tex| {
                p.blit_alpha(
                    Rect::new(
                        Fixed::from_int((org.x.to_int() & !1) - sz / 2),
                        Fixed::from_int((org.y.to_int() & !1) - sz / 2),
                        Fixed::from_int(sz),
                        Fixed::from_int(sz),
                    ),
                    tex,
                    a,
                );
            });
        });
    }
}

/// MergeHell P1/P3 mirror-slash phantom (`merge_mirror_flash > 0`, `merge_mirror_pos`):
/// translucent cyan-blue holographic phantom silhouette at `merge_mirror_pos`, twin diagonal
/// scissor-slash arcs, and a thin flickering red-cyan symmetry line across the player!
fn paint_merge_mirror_phantom_airborne(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &crate::sim::Sim,
    clock_ms: u64,
) {
    if sim.boss_arena.merge_mirror_flash <= Fixed::ZERO {
        return;
    }
    let (mx, my) = sim.boss_arena.merge_mirror_pos;
    if !sim.tower.live_at(mx, my) {
        return;
    }
    let t = (sim.boss_arena.merge_mirror_flash / Fixed::from_ratio(11, 20))
        .clamp(Fixed::ZERO, Fixed::ONE);
    let prog = Fixed::ONE - t;
    let flicker = ((clock_ms / 28) & 1) == 0;
    let base_a = (t * Fixed::from_int(232)).to_int().clamp(24, 232) as u8;

    // 1. Thin flickering red-cyan symmetry line connecting MergeHell -> Player -> Mirror Phantom!
    let pw = [
        fixed(sim.player.x),
        Fixed::from_int(15),
        fixed(sim.player.y),
    ];
    let mw = [fixed(mx), Fixed::from_int(15), fixed(my)];
    if sim.player.alive
        && let (Some(pp), Some(mp)) = (project(cam, view, pw), project(cam, view, mw))
    {
        let sym_a = if flicker {
            (u16::from(base_a) * 82 / 100) as u8
        } else {
            (u16::from(base_a) * 46 / 100) as u8
        };
        // Cyan reflection half: Player -> Mirror Phantom
        p.with_segment_depth(cam, view, pw, mw, Fixed::from_int(-4), |p| {
            p.line(
                pp,
                mp,
                Color::rgba(64, 224, 255, sym_a / 2),
                Fixed::from_int(4),
            );
            p.line(pp, mp, Color::rgba(148, 248, 255, sym_a), Fixed::ONE);
        });

        // Crimson original half: MergeHell -> Player
        if let Some(boss) = sim.enemies.iter().find(|e| {
            e.alive
                && e.boss_role == crate::sim::BossRole::Standard
                && e.kind == crate::data::EnemyId::MergeHell
        }) {
            let bw = [fixed(boss.x), Fixed::from_int(15), fixed(boss.y)];
            if let Some(bp) = project(cam, view, bw) {
                p.with_segment_depth(cam, view, bw, pw, Fixed::from_int(-4), |p| {
                    p.line(
                        bp,
                        pp,
                        Color::rgba(255, 62, 86, sym_a / 2),
                        Fixed::from_int(4),
                    );
                    p.line(bp, pp, Color::rgba(255, 168, 178, sym_a), Fixed::ONE);
                });
            }
        }

        // Crisp perpendicular holographic mirror-plane axis tick centered right on the player!
        let axis_dir = norm([mp.x - pp.x, mp.y - pp.y]);
        let perp = [-axis_dir[1], axis_dir[0]];
        let half_axis = Fixed::from_int(22);
        let a0 = Point::new(pp.x - perp[0] * half_axis, pp.y - perp[1] * half_axis);
        let a1 = Point::new(pp.x + perp[0] * half_axis, pp.y + perp[1] * half_axis);
        p.with_world_depth(cam, pw, -sim.player.radius - Fixed::from_int(4), |p| {
            p.line(
                a0,
                a1,
                Color::rgba(255, 76, 108, sym_a / 2),
                Fixed::from_int(3),
            );
            p.line(a0, a1, Color::rgba(132, 246, 255, sym_a), Fixed::ONE);
        });
    }

    // 2. Translucent cyan-blue holographic phantom silhouette at `merge_mirror_pos`!
    let base_w = [fixed(mx), Fixed::from_int(4), fixed(my)];
    if p.occluded(base_w) {
        return;
    }
    let mid_w = [fixed(mx), Fixed::from_int(18), fixed(my)];
    let Some(mid) = project(cam, view, mid_w) else {
        return;
    };
    if !on_screen(view, mid) {
        return;
    }
    let r = radius_px(cam, view, base_w, Fixed::from_int(26))
        .clamp(Fixed::from_int(16), Fixed::from_int(44));
    let cx = (mid.x.to_int() & !1) + if flicker { 2 } else { -2 };
    let cy = mid.y.to_int() & !1;
    let body_w = ((r.to_int() * 115 / 100) & !1).clamp(18, 44);
    let body_h = ((r.to_int() * 140 / 100) & !1).clamp(24, 54);
    let holo_outer = Color::rgba(46, 176, 255, (u16::from(base_a) * 38 / 100) as u8);
    let holo_body = Color::rgba(72, 224, 255, (u16::from(base_a) * 62 / 100) as u8);
    let holo_hi = Color::rgba(218, 252, 255, (u16::from(base_a) * 90 / 100) as u8);

    p.with_world_depth(cam, mid_w, Fixed::from_int(-16), |p| {
        // Outer translucent holographic aura & cloaked torso silhouette.
        p.fill(
            Rect::new(
                Fixed::from_int(cx - body_w / 2 - 4),
                Fixed::from_int(cy - body_h / 2 - 2),
                Fixed::from_int(body_w + 8),
                Fixed::from_int(body_h + 4),
            ),
            holo_outer,
            Fixed::ZERO,
        );
        // Broad holographic shoulders + tapered lower phantom cloak.
        p.fill(
            Rect::new(
                Fixed::from_int(cx - body_w / 2),
                Fixed::from_int(cy - body_h / 3),
                Fixed::from_int(body_w),
                Fixed::from_int((body_h * 55 / 100) & !1),
            ),
            holo_body,
            Fixed::ZERO,
        );
        let head_w = ((body_w * 58 / 100) & !1).max(12);
        let head_h = ((body_h * 34 / 100) & !1).max(10);
        p.fill(
            Rect::new(
                Fixed::from_int(cx - head_w / 2),
                Fixed::from_int(cy - body_h / 2 - head_h / 3),
                Fixed::from_int(head_w),
                Fixed::from_int(head_h),
            ),
            holo_body,
            Fixed::ZERO,
        );
        //Twin holographic horns / git-branch antennae atop silhouette.
        for side in [-1i32, 1] {
            p.fill(
                Rect::new(
                    Fixed::from_int(cx + side * (head_w / 2) - 2),
                    Fixed::from_int(cy - body_h / 2 - head_h / 3 - 6),
                    Fixed::from_int(4),
                    Fixed::from_int(8),
                ),
                holo_hi,
                Fixed::ZERO,
            );
        }
        // Glowing electric-cyan holographic eyes.
        let eye_y = cy - body_h / 2 + 2;
        for side in [-4i32, 2i32] {
            p.fill(
                Rect::new(
                    Fixed::from_int(cx + side),
                    Fixed::from_int(eye_y),
                    Fixed::from_int(4),
                    Fixed::from_int(2),
                ),
                holo_hi,
                Fixed::ZERO,
            );
        }
        // Horizontal holographic glitch scanlines slicing across the phantom body.
        let tick = (clock_ms / 40) as i32;
        for band in 0..4i32 {
            let shift = ((((tick + band * 5) % 9) - 4) * 2) & !1;
            let by = cy - body_h / 2 + band * ((body_h / 4).max(6));
            let bw = ((body_w + 6) & !1).max(16);
            p.fill(
                Rect::new(
                    Fixed::from_int(cx - bw / 2 + shift),
                    Fixed::from_int(by),
                    Fixed::from_int(bw),
                    Fixed::from_int(2),
                ),
                if (band & 1) == 0 {
                    holo_hi
                } else {
                    Color::rgba(255, 86, 128, (u16::from(base_a) * 58 / 100) as u8)
                },
                Fixed::ZERO,
            );
        }

        // 3. Twin diagonal scissor-slash crescent arcs slicing through the mirror phantom!
        let slash_r = r * (Fixed::from_ratio(95, 100) + prog * Fixed::from_ratio(115, 100));
        let arc_a = (t * Fixed::from_int(248)).to_int().clamp(28, 248) as u8;
        for &(dir_x, dir_y, bow_sign, accent_col) in &[
            (
                Fixed::from_ratio(72, 100),
                Fixed::from_ratio(70, 100),
                Fixed::ONE,
                Color::rgba(72, 232, 255, arc_a),
            ),
            (
                Fixed::from_ratio(72, 100),
                -Fixed::from_ratio(70, 100),
                -Fixed::ONE,
                Color::rgba(255, 76, 112, (u16::from(arc_a) * 85 / 100) as u8),
            ),
        ] {
            let perp_x = -dir_y;
            let perp_y = dir_x;
            let mut prev: Option<Point> = None;
            for step in -4i32..=4 {
                let u = Fixed::from_ratio(step, 4); // -1..1
                let bend = (Fixed::ONE - u * u) * slash_r * Fixed::from_ratio(34, 100) * bow_sign;
                let pt = Point::new(
                    mid.x + dir_x * slash_r * u + perp_x * bend,
                    mid.y + dir_y * slash_r * u + perp_y * bend,
                );
                if let Some(p0) = prev {
                    p.line(
                        p0,
                        pt,
                        Color::rgba(accent_col.r, accent_col.g, accent_col.b, arc_a / 2),
                        Fixed::from_int(8),
                    );
                    p.line(p0, pt, accent_col, Fixed::from_int(4));
                    p.line(
                        p0,
                        pt,
                        Color::rgba(244, 254, 255, arc_a),
                        Fixed::from_int(2),
                    );
                }
                prev = Some(pt);
            }
        }
    });
}

/// MergeHell P2/P3 downed-twin rebase revival beam (`sim.merge_revival_link()`):
/// vivid pulsing red-cyan revival channel beam racing from surviving twin -> downed twin
/// with travelling directional energy chevrons + crisp circular `0 -> 360°` revival gauge ring!
fn paint_merge_revival_airborne(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &crate::sim::Sim,
    clock_ms: u64,
) {
    let Some(((sx, sy), (dx, dy), progress)) = sim.merge_revival_link() else {
        return;
    };
    if !sim.tower.live_at(sx, sy) || !sim.tower.live_at(dx, dy) {
        return;
    }
    let urgent = progress > Fixed::from_ratio(68, 100);
    let strobe = ((clock_ms / if urgent { 48 } else { 110 }) & 1) == 0;

    // 1. Vivid pulsing red-cyan revival channel beam racing from survivor `(sx, sy)` -> downed `(dx, dy)`!
    let w_a = [fixed(sx), Fixed::from_int(22), fixed(sy)];
    let w_b = [fixed(dx), Fixed::from_int(20), fixed(dy)];
    if let Some((a, b)) = super::camera::project_segment(cam, view, w_a, w_b) {
        p.with_segment_depth(cam, view, w_a, w_b, Fixed::from_int(-8), |p| {
            let pulse_w = if urgent && strobe { 14 } else { 10 };
            p.line(
                a,
                b,
                Color::rgba(255, 58, 92, 118),
                Fixed::from_int(pulse_w),
            );
            p.line(
                Point::new(a.x, a.y + Fixed::from_int(2)),
                Point::new(b.x, b.y + Fixed::from_int(2)),
                Color::rgba(62, 224, 255, 132),
                Fixed::from_int(pulse_w - 2),
            );
            energy_tether(
                p,
                a,
                b,
                Color::rgba(255, 68, 98, 210),
                Color::rgba(255, 240, 236, 248),
                clock_ms,
                71,
            );
            energy_tether(
                p,
                Point::new(a.x, a.y - Fixed::from_int(2)),
                Point::new(b.x, b.y - Fixed::from_int(2)),
                Color::rgba(66, 228, 255, 210),
                Color::rgba(228, 254, 255, 248),
                clock_ms.wrapping_add(37),
                97,
            );
            p.line(a, b, Color::rgba(255, 252, 244, 232), Fixed::from_int(2));

            // 5 travelling directional energy chevrons (`>>>`) racing from survivor -> downed twin!
            let dir = norm([b.x - a.x, b.y - a.y]);
            let perp = [-dir[1], dir[0]];
            let speed_div = if urgent { 7u64 } else { 12u64 };
            let base_ph = (clock_ms / speed_div) % 100;
            let chev_back = Fixed::from_int(9);
            let chev_wing = Fixed::from_int(7);
            for k in 0..5u64 {
                let ph = ((base_ph + k * 20) % 100) as i32;
                let frac = Fixed::from_ratio(ph, 100);
                let tip = Point::new(a.x + (b.x - a.x) * frac, a.y + (b.y - a.y) * frac);
                let w0 = Point::new(
                    tip.x - dir[0] * chev_back + perp[0] * chev_wing,
                    tip.y - dir[1] * chev_back + perp[1] * chev_wing,
                );
                let w1 = Point::new(
                    tip.x - dir[0] * chev_back - perp[0] * chev_wing,
                    tip.y - dir[1] * chev_back - perp[1] * chev_wing,
                );
                let chev_col = if (k & 1) == 0 {
                    Color::rgba(255, 92, 118, 246)
                } else {
                    Color::rgba(82, 236, 255, 246)
                };
                p.line(w0, tip, Color::rgba(20, 10, 28, 236), Fixed::from_int(5));
                p.line(w1, tip, Color::rgba(20, 10, 28, 236), Fixed::from_int(5));
                p.line(w0, tip, chev_col, Fixed::from_int(3));
                p.line(w1, tip, chev_col, Fixed::from_int(3));
                p.line(w0, tip, Color::rgba(255, 252, 240, 248), Fixed::ONE);
                p.line(w1, tip, Color::rgba(255, 252, 240, 248), Fixed::ONE);
            }
            // Source channel orb on surviving twin & receiving surge flare on downed twin.
            p.disc(a, Fixed::from_int(7), Color::rgba(255, 248, 224, 220));
            p.disc(
                b,
                Fixed::from_int(if urgent && strobe { 11 } else { 8 }),
                Color::rgba(92, 238, 255, 185),
            );
        });
    }

    // 2. Crisp circular filling revival gauge ring (`0 -> 360°` matching `progress`) around downed twin!
    let d_base = [fixed(dx), Fixed::from_int(20), fixed(dy)];
    if !p.occluded(d_base)
        && let Some(dc) = project(cam, view, d_base)
        && on_screen(view, dc)
    {
        p.with_world_depth(cam, d_base, Fixed::from_int(-28), |p| {
            let ring_r = radius_px(cam, view, d_base, Fixed::from_int(36))
                .clamp(Fixed::from_int(22), Fixed::from_int(42));
            let steps = 36i32;
            let filled_steps = ((progress * Fixed::from_int(steps)).to_int()).clamp(0, steps);
            let mut prev_pt: Option<Point> = None;
            let mut tip_pt: Option<Point> = None;
            for seg in 0..=steps {
                // Start at 12 o'clock (`-90°`) and fill clockwise (`+deg`).
                let deg = Fixed::from_int(-90 + seg * (360 / steps));
                let pt = Point::new(
                    dc.x + Fixed::cos_deg(deg) * ring_r,
                    dc.y + Fixed::sin_deg(deg) * ring_r,
                );
                if let Some(p0) = prev_pt {
                    // Dark obsidian recessed circular track backing the full 360° ring.
                    p.line(p0, pt, Color::rgba(14, 10, 24, 224), Fixed::from_int(7));
                    if seg <= filled_steps {
                        let fill_col = if urgent && strobe {
                            Color::rgba(255, 242, 168, 252)
                        } else if (seg & 1) == 0 {
                            Color::rgba(255, 68, 96, 250)
                        } else {
                            Color::rgba(72, 232, 255, 250)
                        };
                        p.line(p0, pt, fill_col, Fixed::from_int(4));
                        p.line(p0, pt, Color::rgba(255, 252, 244, 236), Fixed::ONE);
                    } else {
                        p.line(p0, pt, Color::rgba(46, 36, 68, 168), Fixed::from_int(2));
                    }
                }
                if seg == filled_steps {
                    tip_pt = Some(pt);
                }
                prev_pt = Some(pt);
            }
            // Bright leading progress spark riding at the exact tip of the filling revival ring!
            if let Some(tp) = tip_pt
                && filled_steps > 0
            {
                p.disc(
                    tp,
                    Fixed::from_int(if urgent && strobe { 6 } else { 4 }),
                    Color::rgba(255, 250, 214, 252),
                );
            }
            // Intensifying urgency pulse ring expanding around the downed twin as `progress -> 1.0`!
            if progress > Fixed::from_ratio(55, 100) {
                let phase = Fixed::from_ratio(((clock_ms / 12) % 100) as i32, 100);
                let pulse_r = ring_r + phase * Fixed::from_int(18);
                let pulse_a = ((Fixed::ONE - phase) * Fixed::from_int(220))
                    .to_int()
                    .clamp(24, 220) as u8;
                p.soft_ring(
                    dc,
                    pulse_r,
                    if urgent {
                        Color::rgba(255, 76, 98, pulse_a)
                    } else {
                        Color::rgba(82, 234, 255, pulse_a)
                    },
                    Fixed::from_int(2),
                );
            }
        });
    }
}

/// Vertical pixel-art Judgment Greatsword embedded hilt-up into the arena floor (19×20):
/// crimson pommel, leather-wrapped grip, winged golden crossguard, and upper metallic blade
/// plunged cleanly into the cracked concrete socket!
const PLANTED_SWORD_GRID: &[&[u8]] = &[
    b"........kkk........",
    b".......kbrbk.......",
    b".......kbybk.......",
    b"........kkk........",
    b"........kuk........",
    b"........kwk........",
    b"........kuk........",
    b"........kwk........",
    b"..kk...kbbbk...kk..",
    b".kbykkkbyrybkkkybk.",
    b".kbyybbbrgrbbbyybk.",
    b"..kkbbbyrrrybbbkk..",
    b"....kkkkbbbkkkk....",
    b"......kleemsk......",
    b"......klgemsk......",
    b"......klegmsk......",
    b"......kleemsk......",
    b"......klegmsk......",
    b"......klgemsk......",
    b"....kkkkkkkkkkk....",
];

/// Tyrant floor-planted Judgment Greatswords (`sim.boss_arena.planted_swords`):
/// unmistakable vertical hilt-up greatsword embedded in the floor; during the final
/// `PLANTED_SWORD_WARN` (`0.55s`), vibrates rapidly, flares crimson-gold, and draws a crisp
/// glowing recall laser sightline with marching chevrons pointing straight back toward Tyrant!
fn paint_planted_swords_airborne(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &crate::sim::Sim,
    clock_ms: u64,
) {
    let tyrant_pos = sim
        .enemies
        .iter()
        .find(|e| {
            e.alive
                && e.boss_role == crate::sim::BossRole::Standard
                && e.kind == crate::data::EnemyId::Tyrant
        })
        .map(|e| (e.x, e.y));

    for (idx, sw) in sim.boss_arena.planted_swords.iter().enumerate() {
        if !sw.active || !sim.tower.live_at(sw.x, sw.y) {
            continue;
        }
        let warning = sw.timer <= crate::sim::PLANTED_SWORD_WARN;
        let warn_prog = if warning {
            (Fixed::ONE - (sw.timer / crate::sim::PLANTED_SWORD_WARN))
                .clamp(Fixed::ZERO, Fixed::ONE)
        } else {
            Fixed::ZERO
        };

        // 1. Crisp glowing crimson-gold recall laser sightline pointing straight back toward Tyrant!
        if warning && let Some((tx, ty)) = tyrant_pos {
            let sw_w = [fixed(sw.x), Fixed::from_int(14), fixed(sw.y)];
            let ty_w = [fixed(tx), Fixed::from_int(18), fixed(ty)];
            if let Some((a, b)) = super::camera::project_segment(cam, view, sw_w, ty_w) {
                p.with_segment_depth(cam, view, sw_w, ty_w, Fixed::from_int(-6), |p| {
                    let strobe = ((clock_ms / 42 + idx as u64) & 1) == 0;
                    let glow_w = if strobe { 8 } else { 6 };
                    p.line(a, b, Color::rgba(255, 42, 68, 128), Fixed::from_int(glow_w));
                    p.line(
                        a,
                        b,
                        if strobe {
                            Color::rgba(255, 214, 82, 240)
                        } else {
                            Color::rgba(255, 76, 78, 232)
                        },
                        Fixed::from_int(3),
                    );
                    p.line(a, b, Color::rgba(255, 250, 214, 248), Fixed::ONE);

                    // 3 marching directional chevrons racing from planted sword -> Tyrant along recall path!
                    let dir = norm([b.x - a.x, b.y - a.y]);
                    let perp = [-dir[1], dir[0]];
                    let base_ph = (clock_ms / 9 + idx as u64 * 17) % 100;
                    for k in 0..3u64 {
                        let frac = Fixed::from_ratio(((base_ph + k * 33) % 92 + 4) as i32, 100);
                        let tip = Point::new(a.x + (b.x - a.x) * frac, a.y + (b.y - a.y) * frac);
                        let w0 = Point::new(
                            tip.x - dir[0] * Fixed::from_int(8) + perp[0] * Fixed::from_int(6),
                            tip.y - dir[1] * Fixed::from_int(8) + perp[1] * Fixed::from_int(6),
                        );
                        let w1 = Point::new(
                            tip.x - dir[0] * Fixed::from_int(8) - perp[0] * Fixed::from_int(6),
                            tip.y - dir[1] * Fixed::from_int(8) - perp[1] * Fixed::from_int(6),
                        );
                        p.line(w0, tip, Color::rgba(255, 224, 96, 245), Fixed::from_int(2));
                        p.line(w1, tip, Color::rgba(255, 224, 96, 245), Fixed::from_int(2));
                    }
                });
            }
        }

        // 2. Vertical pixel-art Judgment Greatsword embedded hilt-up into the concrete floor!
        let base_w = [fixed(sw.x), Fixed::from_int(2), fixed(sw.y)];
        if p.occluded(base_w) {
            continue;
        }
        let Some(foot) = project(cam, view, base_w) else {
            continue;
        };
        if !on_screen(view, foot) {
            continue;
        }
        let r_px = radius_px(cam, view, base_w, Fixed::from_int(20));
        let step = if r_px >= Fixed::from_int(26) { 3 } else { 2 };
        let jitter_x = if warning {
            let amp = 2 + (warn_prog * Fixed::from_int(2)).to_int();
            if (((clock_ms / 20) as usize + idx) & 1) == 0 {
                amp
            } else {
                -amp
            }
        } else {
            0
        };
        let strain_lift = if warning {
            ((warn_prog * Fixed::from_int(5)).to_int()) & !1
        } else {
            0
        };
        let cols = PLANTED_SWORD_GRID[0].len() as i32;
        let rows = PLANTED_SWORD_GRID.len() as i32;
        let x0 = (foot.x.to_int() & !1) - (cols * step) / 2 + jitter_x;
        let y0 = (foot.y.to_int() & !1) - rows * step + step - strain_lift;
        let glint_on = ((clock_ms / if warning { 45 } else { 150 } + idx as u64) & 1) == 0;

        p.with_world_depth(
            cam,
            [fixed(sw.x), Fixed::from_int(14), fixed(sw.y)],
            Fixed::from_int(-8),
            |p| {
                // Crimson-gold recall aura glow framing the vibrating greatsword during warning!
                if warning {
                    let glow_c = Point::new(
                        Fixed::from_int(x0 + (cols * step) / 2),
                        Fixed::from_int(y0 + (rows * step) / 2),
                    );
                    p.disc(
                        glow_c,
                        Fixed::from_int(16 + (warn_prog * Fixed::from_int(10)).to_int()),
                        Color::rgba(255, 62, 74, if glint_on { 128 } else { 88 }),
                    );
                    p.soft_ring(
                        glow_c,
                        Fixed::from_int(14 + (warn_prog * Fixed::from_int(12)).to_int()),
                        Color::rgba(255, 224, 96, 232),
                        Fixed::from_int(2),
                    );
                }

                for (ry, row) in PLANTED_SWORD_GRID.iter().enumerate() {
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
                        let col = if warning {
                            match ch {
                                b'k' => Color::rgb(36, 10, 18),
                                b's' => Color::rgb(206, 46, 62),
                                b'm' => Color::rgb(255, 86, 64),
                                b'l' => Color::rgb(255, 184, 72),
                                b'e' => Color::rgb(255, 242, 168),
                                b'g' => {
                                    if glint_on {
                                        Color::rgb(255, 255, 242)
                                    } else {
                                        Color::rgb(255, 224, 96)
                                    }
                                }
                                b'b' => Color::rgb(255, 198, 58),
                                b'y' => Color::rgb(255, 248, 186),
                                b'u' => Color::rgb(176, 36, 52),
                                b'w' => Color::rgb(108, 20, 34),
                                b'r' => Color::rgb(255, 58, 76),
                                _ => continue,
                            }
                        } else {
                            match ch {
                                b'k' => Color::rgb(24, 18, 38),
                                b's' => Color::rgb(104, 120, 154),
                                b'm' => Color::rgb(154, 174, 208),
                                b'l' => Color::rgb(214, 228, 246),
                                b'e' => Color::rgb(244, 250, 255),
                                b'g' => {
                                    if glint_on {
                                        Color::rgb(255, 255, 255)
                                    } else {
                                        Color::rgb(218, 236, 255)
                                    }
                                }
                                b'b' => Color::rgb(228, 174, 58),
                                b'y' => Color::rgb(255, 234, 142),
                                b'u' => Color::rgb(132, 46, 54),
                                b'w' => Color::rgb(82, 26, 38),
                                b'r' => Color::rgb(232, 42, 68),
                                _ => continue,
                            }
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

                // Upward crimson-gold sparks ripping out of the cracked concrete socket during warning!
                if warning {
                    let st = (clock_ms / 24) as i32;
                    for k in 0..4i32 {
                        let life = (st + k * 5 + idx as i32 * 3) % 10;
                        let sx = (foot.x.to_int() & !1)
                            + (k - 2) * 5
                            + if (life & 1) == 0 { 2 } else { -2 };
                        let sy = (foot.y.to_int() & !1) - 4 - life * 3;
                        p.fill(
                            Rect::new(
                                Fixed::from_int(sx),
                                Fixed::from_int(sy),
                                Fixed::from_int(2),
                                Fixed::from_int(4),
                            ),
                            if life < 4 {
                                Color::rgba(255, 250, 198, 248)
                            } else {
                                Color::rgba(255, 76, 72, 212)
                            },
                            Fixed::ZERO,
                        );
                    }
                }
            },
        );
    }
}

/// Tyrant P3 Golden `PayRaisePack` counter-wave (`pay_raise_blast_flash > 0`, `pay_raise_blast_origin`):
/// triumphant expanding golden executive shockwave ring (`0 -> 180u`) + 14 fluttering golden
/// sparkles + counter-surge arc slamming into Tyrant!
fn paint_pay_raise_blast_airborne(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &crate::sim::Sim,
    clock_ms: u64,
) {
    if sim.boss_arena.pay_raise_blast_flash <= Fixed::ZERO {
        return;
    }
    let (ox, oy) = sim.boss_arena.pay_raise_blast_origin;
    if !sim.tower.live_at(ox, oy) {
        return;
    }
    let t = (sim.boss_arena.pay_raise_blast_flash / crate::sim::PAY_RAISE_BLAST_FLASH)
        .clamp(Fixed::ZERO, Fixed::ONE);
    let prog = Fixed::ONE - t;
    let a = (t * Fixed::from_int(248)).to_int().clamp(24, 248) as u8;
    let wave_r =
        Fixed::from_int(20) + prog * (crate::sim::PAY_RAISE_BLAST_RADIUS - Fixed::from_int(20));

    // 1. Elevated 3D-projected golden executive shockwave halo expanding out to `PAY_RAISE_BLAST_RADIUS`!
    let mut prev: Option<([Fixed; 3], Point)> = None;
    let mut first: Option<([Fixed; 3], Point)> = None;
    let spin_deg = ((clock_ms / 18) % 360) as i32;
    for seg in 0..16i32 {
        let ang = Fixed::from_int((seg * 22 + spin_deg) % 360);
        let wpt = [
            fixed(ox) + Fixed::cos_deg(ang) * wave_r,
            Fixed::from_int(14) + prog * Fixed::from_int(10),
            fixed(oy) + Fixed::sin_deg(ang) * wave_r,
        ];
        let cur = project(cam, view, wpt).map(|pt| (wpt, pt));
        if seg == 0 {
            first = cur;
        }
        if let (Some((w0, p0)), Some((w1, p1))) = (prev, cur) {
            p.with_segment_depth(cam, view, w0, w1, Fixed::from_int(-4), |p| {
                p.line(p0, p1, Color::rgba(255, 198, 48, a / 2), Fixed::from_int(8));
                p.line(p0, p1, Color::rgba(255, 228, 86, a), Fixed::from_int(4));
                p.line(p0, p1, Color::rgba(255, 252, 214, a), Fixed::from_int(2));
            });
        }
        prev = cur;
    }
    if let (Some((w0, p0)), Some((w1, p1))) = (prev, first) {
        p.with_segment_depth(cam, view, w0, w1, Fixed::from_int(-4), |p| {
            p.line(p0, p1, Color::rgba(255, 198, 48, a / 2), Fixed::from_int(8));
            p.line(p0, p1, Color::rgba(255, 228, 86, a), Fixed::from_int(4));
            p.line(p0, p1, Color::rgba(255, 252, 214, a), Fixed::from_int(2));
        });
    }

    // 2. 14 fluttering golden executive sparkles & gilded diamond glints radiating outward!
    for k in 0..14i32 {
        let ang = Fixed::from_int((k * 26 + ((clock_ms / 24) as i32)) % 360);
        let dist_k = Fixed::from_int(14)
            + prog * crate::sim::PAY_RAISE_BLAST_RADIUS * Fixed::from_ratio(58 + (k % 5) * 10, 100);
        let flutter = Fixed::sin_deg(Fixed::from_int(((clock_ms / 7) as i32 + k * 73) % 360))
            * Fixed::from_int(6);
        let lift = Fixed::from_int(10 + (k % 4) * 6) + prog * Fixed::from_int(26) + flutter;
        let wpt = [
            fixed(ox) + Fixed::cos_deg(ang) * dist_k,
            lift.max(Fixed::from_int(4)),
            fixed(oy) + Fixed::sin_deg(ang) * dist_k,
        ];
        if let Some(sp) = project(cam, view, wpt)
            && on_screen(view, sp)
        {
            let sx = sp.x.to_int() & !1;
            let sy = sp.y.to_int() & !1;
            let sparkle_col = if (k & 1) == 0 {
                Color::rgba(255, 248, 178, a)
            } else {
                Color::rgba(255, 212, 58, a)
            };
            // Crisp 4-point pixel star glint!
            p.with_world_depth(cam, wpt, Fixed::from_int(-3), |p| {
                p.fill(
                    Rect::new(
                        Fixed::from_int(sx - 4),
                        Fixed::from_int(sy),
                        Fixed::from_int(10),
                        Fixed::from_int(2),
                    ),
                    sparkle_col,
                    Fixed::ZERO,
                );
                p.fill(
                    Rect::new(
                        Fixed::from_int(sx),
                        Fixed::from_int(sy - 4),
                        Fixed::from_int(2),
                        Fixed::from_int(10),
                    ),
                    sparkle_col,
                    Fixed::ZERO,
                );
                p.fill(
                    Rect::new(
                        Fixed::from_int(sx),
                        Fixed::from_int(sy),
                        Fixed::from_int(2),
                        Fixed::from_int(2),
                    ),
                    Color::rgba(255, 255, 248, a),
                    Fixed::ZERO,
                );
            });
        }
    }

    // 3. Triumphant golden counter-beam snapping from the PayRaisePack blast into Tyrant!
    if t > Fixed::from_ratio(25, 100)
        && let Some(tyrant) = sim.enemies.iter().find(|e| {
            e.alive
                && e.boss_role == crate::sim::BossRole::Standard
                && e.kind == crate::data::EnemyId::Tyrant
        })
    {
        let w0 = [fixed(ox), Fixed::from_int(18), fixed(oy)];
        let w1 = [fixed(tyrant.x), Fixed::from_int(26), fixed(tyrant.y)];
        if let (Some(p0), Some(p1)) = (project(cam, view, w0), project(cam, view, w1)) {
            p.with_segment_depth(cam, view, w0, w1, Fixed::from_int(-8), |p| {
                p.line(
                    p0,
                    p1,
                    Color::rgba(255, 206, 52, a / 2),
                    Fixed::from_int(10),
                );
                p.line(p0, p1, Color::rgba(255, 232, 96, a), Fixed::from_int(4));
                p.line(p0, p1, Color::rgba(255, 254, 226, a), Fixed::from_int(2));
            });
        }
    }
}

/// ProdOutage glowing crimson stalker eyes hovering/blinking above the blackout darkness veil!
fn paint_prod_outage_stalker_eyes(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &crate::sim::Sim,
    clock_ms: u64,
) {
    if !sim.boss_arena.blackout {
        return;
    }
    for e in &sim.enemies {
        if !e.alive
            || e.boss_role != crate::sim::BossRole::Standard
            || e.kind != crate::data::EnemyId::ProdOutage
            || !sim.tower.live_at(e.x, e.y)
        {
            continue;
        }
        let head_w = [fixed(e.x), Fixed::from_int(30), fixed(e.y)];
        if p.occluded(head_w) {
            continue;
        }
        let Some(hc) = project(cam, view, head_w) else {
            continue;
        };
        if !on_screen(view, hc) {
            continue;
        }
        let r_px = radius_px(cam, view, head_w, Fixed::from_int(14))
            .to_int()
            .clamp(8, 22);
        let sep = ((r_px * 65 / 100) & !1).clamp(6, 14);
        let blink_phase = clock_ms % 2800;
        let blinking = blink_phase < 95;
        let aggressive = matches!(
            e.state,
            crate::sim::AiState::Blink | crate::sim::AiState::Windup
        );
        let breath = (Fixed::sin_deg(Fixed::from_int(((clock_ms / 8) % 360) as i32)) + Fixed::ONE)
            * Fixed::HALF;
        let glow_a = (128 + (breath * Fixed::from_int(76)).to_int()).clamp(110, 215) as u8;
        let cx = hc.x.to_int() & !1;
        let cy = hc.y.to_int() & !1;

        for side in [-1i32, 1] {
            let ex = cx + side * sep;
            let ey = cy;
            // Menacing soft crimson stalker aura cutting cleanly through the blackout darkness.
            p.disc(
                Point::new(Fixed::from_int(ex), Fixed::from_int(ey)),
                Fixed::from_int(if aggressive { 12 } else { 9 }),
                Color::rgba(255, 22, 46, glow_a / 2),
            );
            if blinking {
                // Predatory narrow slit blink!
                p.fill(
                    Rect::new(
                        Fixed::from_int(ex - 4),
                        Fixed::from_int(ey),
                        Fixed::from_int(8),
                        Fixed::from_int(2),
                    ),
                    Color::rgba(255, 48, 68, 245),
                    Fixed::ZERO,
                );
            } else {
                // Sharp inward-angled glowing crimson pixel eye!
                let outer_x = if side < 0 { ex - 4 } else { ex };
                let inner_x = if side < 0 { ex } else { ex - 4 };
                p.fill(
                    Rect::new(
                        Fixed::from_int(outer_x),
                        Fixed::from_int(ey - 2),
                        Fixed::from_int(4),
                        Fixed::from_int(4),
                    ),
                    Color::rgba(255, 36, 58, 252),
                    Fixed::ZERO,
                );
                p.fill(
                    Rect::new(
                        Fixed::from_int(inner_x),
                        Fixed::from_int(ey),
                        Fixed::from_int(4),
                        Fixed::from_int(4),
                    ),
                    Color::rgba(255, 58, 76, 252),
                    Fixed::ZERO,
                );
                // Blazing white-pink predatory pinpoint specular glint inside each eye!
                p.fill(
                    Rect::new(
                        Fixed::from_int(ex),
                        Fixed::from_int(ey),
                        Fixed::from_int(2),
                        Fixed::from_int(2),
                    ),
                    Color::rgba(255, 232, 236, 254),
                    Fixed::ZERO,
                );
                if aggressive {
                    // Horizontal crimson lens-flare streak when ProdOutage prepares a blackout snipe!
                    p.fill(
                        Rect::new(
                            Fixed::from_int(ex - 10),
                            Fixed::from_int(ey),
                            Fixed::from_int(20),
                            Fixed::from_int(2),
                        ),
                        Color::rgba(255, 86, 108, 192),
                        Fixed::ZERO,
                    );
                }
            }
        }
    }
}

/// ProdOutage individual `ServerRack` repair power-surge (`rack_repaired_flash > 0`, `rack_repaired_origin`):
/// crisp emerald-white high-voltage surge arc snapping from the repaired rack straight into
/// `ProdOutage` + upward green power-online burst!
fn paint_rack_repaired_surge_airborne(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &crate::sim::Sim,
    clock_ms: u64,
) {
    if sim.boss_arena.rack_repaired_flash <= Fixed::ZERO {
        return;
    }
    let (ox, oy) = sim.boss_arena.rack_repaired_origin;
    if !sim.tower.live_at(ox, oy) {
        return;
    }
    let t = (sim.boss_arena.rack_repaired_flash / crate::sim::RACK_REPAIRED_FLASH)
        .clamp(Fixed::ZERO, Fixed::ONE);
    let prog = Fixed::ONE - t;
    let a = (t * Fixed::from_int(250)).to_int().clamp(28, 250) as u8;

    // 1. Upward green status online burst erupting directly above the repaired ServerRack!
    let rack_w = [fixed(ox), Fixed::from_int(14), fixed(oy)];
    if let (Some(bot), Some(top)) = (
        project(cam, view, rack_w),
        project(
            cam,
            view,
            [
                fixed(ox),
                Fixed::from_int(56) + prog * Fixed::from_int(76),
                fixed(oy),
            ],
        ),
    ) && on_screen(view, bot)
    {
        p.with_world_depth(cam, rack_w, Fixed::from_int(-14), |p| {
            let col_w = (Fixed::from_int(14) * t).clamp(Fixed::from_int(4), Fixed::from_int(14));
            p.line(bot, top, Color::rgba(46, 238, 148, a / 2), col_w * 2);
            p.line(bot, top, Color::rgba(92, 255, 178, a), col_w);
            p.line(bot, top, Color::rgba(242, 255, 248, a), Fixed::from_int(2));
            p.soft_ring(
                bot,
                Fixed::from_int(14) + prog * Fixed::from_int(34),
                Color::rgba(82, 255, 172, a),
                Fixed::from_int(3),
            );
            // 8 upward-shooting emerald-white status sparks bursting out of the rack chimney!
            for k in 0..8i32 {
                let ang = Fixed::from_int(k * 45 + 15);
                let spread = Fixed::from_int(8) + prog * Fixed::from_int(28);
                let lift = Fixed::from_int(22 + (k % 3) * 10) + prog * Fixed::from_int(62);
                if let Some(sp) = project(
                    cam,
                    view,
                    [
                        fixed(ox) + Fixed::cos_deg(ang) * spread,
                        lift,
                        fixed(oy) + Fixed::sin_deg(ang) * spread,
                    ],
                ) {
                    let sx = sp.x.to_int() & !1;
                    let sy = sp.y.to_int() & !1;
                    p.fill(
                        Rect::new(
                            Fixed::from_int(sx),
                            Fixed::from_int(sy),
                            Fixed::from_int(2),
                            Fixed::from_int(6),
                        ),
                        if (k & 1) == 0 {
                            Color::rgba(238, 255, 246, a)
                        } else {
                            Color::rgba(72, 252, 162, a)
                        },
                        Fixed::ZERO,
                    );
                }
            }
        });
    }

    // 2. High-voltage emerald-white power surge arc snapping straight into ProdOutage!
    if let Some(outage) = sim.enemies.iter().find(|e| {
        e.alive
            && e.boss_role == crate::sim::BossRole::Standard
            && e.kind == crate::data::EnemyId::ProdOutage
    }) {
        let w0 = [fixed(ox), Fixed::from_int(28), fixed(oy)];
        let w1 = [fixed(outage.x), Fixed::from_int(24), fixed(outage.y)];
        if let (Some(p0), Some(p1)) = (project(cam, view, w0), project(cam, view, w1)) {
            p.with_segment_depth(cam, view, w0, w1, Fixed::from_int(-8), |p| {
                p.line(
                    p0,
                    p1,
                    Color::rgba(46, 238, 148, a / 2),
                    Fixed::from_int(12),
                );
                energy_tether(
                    p,
                    p0,
                    p1,
                    Color::rgba(72, 252, 162, a),
                    Color::rgba(242, 255, 248, a),
                    clock_ms,
                    131,
                );
                let bolt = Point::new(p0.x + (p1.x - p0.x) * prog, p0.y + (p1.y - p0.y) * prog);
                p.disc(bolt, Fixed::from_int(10), Color::rgba(86, 255, 178, a));
                p.disc(bolt, Fixed::from_int(5), Color::rgba(248, 255, 252, a));
                if prog > Fixed::from_ratio(30, 100) {
                    let flare_f = ((clock_ms / 24) as usize) % crate::materials::FX_IMPACT_FRAMES;
                    let sz = 40i32;
                    crate::materials::with_impact_fx(true, flare_f, |tex| {
                        p.blit_alpha(
                            Rect::new(
                                Fixed::from_int((p1.x.to_int() & !1) - sz / 2),
                                Fixed::from_int((p1.y.to_int() & !1) - sz / 2),
                                Fixed::from_int(sz),
                                Fixed::from_int(sz),
                            ),
                            tex,
                            a,
                        );
                    });
                }
            });
        }
    }
}

/// ProdOutage overhead fluorescent lights-on flashbang (`lights_on_flash > 0`, `0.65s -> 0`):
/// bright crisp white-cyan ceiling-tube illumination flash with subtle horizontal fluorescent
/// flicker bands fading smoothly (never obscuring gameplay past the initial ~0.15s snap!).
fn paint_lights_on_flashbang(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &crate::sim::Sim,
    clock_ms: u64,
) {
    if sim.boss_arena.lights_on_flash <= Fixed::ZERO {
        return;
    }
    let total = crate::sim::LIGHTS_ON_FLASH;
    let rem = sim.boss_arena.lights_on_flash.clamp(Fixed::ZERO, total);
    let elapsed = (total - rem).max(Fixed::ZERO);
    let t = (rem / total).clamp(Fixed::ZERO, Fixed::ONE);

    // Crisp initial snap (`elapsed <= 0.15s`: alpha 168 -> 66), then swift smooth decay (`<= 66 -> 0`)
    // so the player keeps full tactical visibility immediately after the ballast snap!
    let snap_win = Fixed::from_ratio(3, 20); // 0.15s
    let wash_a = if elapsed < snap_win {
        let k = (Fixed::ONE - elapsed / snap_win).clamp(Fixed::ZERO, Fixed::ONE);
        (Fixed::from_int(66) + k * Fixed::from_int(102))
            .to_int()
            .clamp(0, 174) as u8
    } else {
        let decay = (t * t * Fixed::from_int(96)).to_int().clamp(0, 66);
        decay as u8
    };
    if wash_a > 2 {
        p.fill(view, Color::rgba(224, 248, 255, wash_a), Fixed::ZERO);
    }

    // Subtle horizontal overhead fluorescent ceiling-tube flicker bands!
    let flicker_tick = ((clock_ms / 24) % 5) as i32;
    let band_base_a = if elapsed < Fixed::from_ratio(7, 20) {
        (Fixed::from_int(56) * t).to_int().clamp(8, 64)
    } else {
        (Fixed::from_int(28) * t).to_int().clamp(0, 32)
    };
    if band_base_a > 2 {
        let vh = view.h.to_int().max(64);
        let band_h = ((vh / 18) & !1).clamp(10, 26);
        for k in 0..4i32 {
            let y = view.y.to_int() + ((vh * (k * 2 + 1)) / 8) - band_h / 2;
            // Realistic subtle fluorescent tube ballast shimmer per tube.
            let tube_mul = if (flicker_tick + k) % 4 == 0 { 125 } else { 78 };
            let ba = ((band_base_a * tube_mul) / 100).clamp(4, 78) as u8;
            p.fill(
                Rect::new(
                    view.x,
                    Fixed::from_int(y & !1),
                    view.w,
                    Fixed::from_int(band_h),
                ),
                Color::rgba(242, 254, 255, ba),
                Fixed::ZERO,
            );
            // Crisp bright 2px tube core line down the middle of each ceiling fixture band.
            p.fill(
                Rect::new(
                    view.x,
                    Fixed::from_int((y + band_h / 2) & !1),
                    view.w,
                    Fixed::from_int(2),
                ),
                Color::rgba(255, 255, 255, (u16::from(ba) * 125 / 100).min(110) as u8),
                Fixed::ZERO,
            );
        }
    }

    // Blinding white-cyan flashbang starburst right on ProdOutage's face as it gets staggered!
    if let Some(outage) = sim.enemies.iter().find(|e| {
        e.alive
            && e.boss_role == crate::sim::BossRole::Standard
            && e.kind == crate::data::EnemyId::ProdOutage
    }) && let Some(head) = project(
        cam,
        view,
        [fixed(outage.x), Fixed::from_int(28), fixed(outage.y)],
    ) && on_screen(view, head)
    {
        let burst_a = (t * Fixed::from_int(248)).to_int().clamp(24, 248) as u8;
        let ray_r = Fixed::from_int(22) + (Fixed::ONE - t) * Fixed::from_int(38);
        p.soft_ring(
            head,
            ray_r * Fixed::from_ratio(65, 100),
            Color::rgba(218, 252, 255, burst_a),
            Fixed::from_int(3),
        );
        for k in 0..8i32 {
            let ang = Fixed::from_int(k * 45 + ((clock_ms / 16) % 45) as i32);
            let len = if (k & 1) == 0 {
                ray_r
            } else {
                ray_r * Fixed::from_ratio(62, 100)
            };
            let tip = Point::new(
                head.x + Fixed::cos_deg(ang) * len,
                head.y + Fixed::sin_deg(ang) * len,
            );
            p.line(
                head,
                tip,
                Color::rgba(244, 254, 255, burst_a),
                Fixed::from_int(2),
            );
        }
    }
}

/// Pure geometric pixel-art padlock emblem (ZERO text!) hovering near the hero
/// whenever `DebtCollector` locks a weapon ring slot via an active `BillDrone`.
const DEBT_PADLOCK_GRID: &[&[u8]] = &[
    b"..kkkkkk..",
    b".kghhhggk.",
    b".kgk..kgk.",
    b".kgk..kgk.",
    b"kkkkkkkkkk",
    b"krrgggggrk",
    b"krgkkkkgrk",
    b"krgk..kgrk",
    b"krggkkgggk",
    b"krrrgggrrk",
    b".kkkkkkkk.",
];

/// DebtCollector live slot-lock chain (`sim.boss_arena.locked_ring_slot.is_some()`):
/// flashing crimson-gold interlocking pixel chain-link tether stretching directly from
/// the hero's body to every active `BillDrone`, plus a crisp geometric padlock icon!
fn paint_debt_slot_lock_chain_airborne(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &crate::sim::Sim,
    clock_ms: u64,
) {
    if sim.boss_arena.locked_ring_slot.is_none() || !sim.player.alive {
        return;
    }
    let flash = ((clock_ms / 110) & 1) == 0;
    let hx = sim.player.x;
    let hy = sim.player.y;
    let hero_w = [fixed(hx), Fixed::from_int(16), fixed(hy)];

    // 1. Flashing crimson-gold interlocking chain-link tether from Hero -> every active BillDrone!
    for (ni, node) in sim.boss_arena.nodes.iter().enumerate() {
        if !node.active
            || node.kind != crate::sim::BossNodeKind::BillDrone
            || !sim.tower.live_at(node.x, node.y)
        {
            continue;
        }
        let drone_w = [fixed(node.x), Fixed::from_int(16), fixed(node.y)];
        // Faint crimson tension under-glow connecting hero & drone (near-plane safe in 3D!).
        if let Some((a, b)) = super::camera::project_segment(cam, view, hero_w, drone_w) {
            p.with_segment_depth(cam, view, hero_w, drone_w, Fixed::from_int(-4), |p| {
                p.line(
                    a,
                    b,
                    if flash {
                        Color::rgba(255, 206, 62, 108)
                    } else {
                        Color::rgba(255, 48, 76, 118)
                    },
                    Fixed::from_int(6),
                );
            });
        }

        let d_world = crate::sim::dist(hx, hy, node.x, node.y);
        let links = (d_world.to_int() / 22).clamp(4, 18);
        let ink = Color::rgba(28, 6, 16, 244);
        let gold_main = if flash {
            Color::rgba(255, 232, 92, 250)
        } else {
            Color::rgba(248, 194, 52, 244)
        };
        let crim_main = if flash {
            Color::rgba(255, 62, 86, 248)
        } else {
            Color::rgba(255, 96, 108, 250)
        };
        let hi_spec = Color::rgba(255, 252, 214, 248);

        for k in 0..=links {
            let u = Fixed::from_ratio(k, links);
            let next_u = Fixed::from_ratio((k + 1).min(links), links);
            let prev_u = Fixed::from_ratio((k - 1).max(0), links);
            let sag = u * (Fixed::ONE - u) * Fixed::from_int(14);
            let vib = Fixed::sin_deg(Fixed::from_int(
                ((clock_ms / 5) as i32 + k * 47 + ni as i32 * 23) % 360,
            )) * Fixed::from_ratio(3, 2);
            let wpt = [
                fixed(hx + (node.x - hx) * u),
                Fixed::from_int(16) - sag + vib,
                fixed(hy + (node.y - hy) * u),
            ];
            let Some(pt) = project(cam, view, wpt) else {
                continue;
            };
            if !on_screen(view, pt) {
                continue;
            }
            let dir = match (
                project(
                    cam,
                    view,
                    [
                        fixed(hx + (node.x - hx) * prev_u),
                        Fixed::from_int(16),
                        fixed(hy + (node.y - hy) * prev_u),
                    ],
                ),
                project(
                    cam,
                    view,
                    [
                        fixed(hx + (node.x - hx) * next_u),
                        Fixed::from_int(16),
                        fixed(hy + (node.y - hy) * next_u),
                    ],
                ),
            ) {
                (Some(p0), Some(p1)) => norm([p1.x - p0.x, p1.y - p0.y]),
                _ => [Fixed::ONE, Fixed::ZERO],
            };
            let perp = [-dir[1], dir[0]];
            let is_gold = ((k as usize + usize::from(flash)) & 1) == 0;
            let link_col = if is_gold { gold_main } else { crim_main };

            p.with_world_depth(cam, wpt, Fixed::from_int(-4), |p| {
                if (k & 1) == 0 {
                    // Wide flat interlocking forged metal oval-diamond link!
                    let lu = Fixed::from_int(7);
                    let lv = Fixed::from_int(4);
                    let corners = [
                        Point::new(pt.x + dir[0] * lu, pt.y + dir[1] * lu),
                        Point::new(pt.x + perp[0] * lv, pt.y + perp[1] * lv),
                        Point::new(pt.x - dir[0] * lu, pt.y - dir[1] * lu),
                        Point::new(pt.x - perp[0] * lv, pt.y - perp[1] * lv),
                    ];
                    for edge in 0..4 {
                        p.line(
                            corners[edge],
                            corners[(edge + 1) % 4],
                            ink,
                            Fixed::from_int(5),
                        );
                    }
                    for edge in 0..4 {
                        p.line(
                            corners[edge],
                            corners[(edge + 1) % 4],
                            link_col,
                            Fixed::from_int(2),
                        );
                    }
                    p.fill(
                        Rect::new(
                            Fixed::from_int((pt.x.to_int() & !1) - 1),
                            Fixed::from_int((pt.y.to_int() & !1) - 3),
                            Fixed::from_int(2),
                            Fixed::from_int(2),
                        ),
                        hi_spec,
                        Fixed::ZERO,
                    );
                } else {
                    // Interlocking perpendicular forged clasp bar bridging consecutive links!
                    let lu = Fixed::from_int(6);
                    let a = Point::new(pt.x - dir[0] * lu, pt.y - dir[1] * lu);
                    let b = Point::new(pt.x + dir[0] * lu, pt.y + dir[1] * lu);
                    p.line(a, b, ink, Fixed::from_int(6));
                    p.line(a, b, link_col, Fixed::from_int(3));
                    p.line(a, b, hi_spec, Fixed::ONE);
                }
            });
        }

        // Two golden-white lock-tension energy pulses racing from Hero -> BillDrone!
        let base_ph = (clock_ms / 10 + ni as u64 * 27) % 100;
        for pulse_i in 0..2u64 {
            let u = Fixed::from_ratio(((base_ph + pulse_i * 50) % 100) as i32, 100);
            let sag = u * (Fixed::ONE - u) * Fixed::from_int(14);
            let wpt = [
                fixed(hx + (node.x - hx) * u),
                Fixed::from_int(16) - sag,
                fixed(hy + (node.y - hy) * u),
            ];
            if let Some(pp) = project(cam, view, wpt)
                && on_screen(view, pp)
            {
                p.with_world_depth(cam, wpt, Fixed::from_int(-4), |p| {
                    p.disc(pp, Fixed::from_int(5), Color::rgba(255, 214, 72, 224));
                    p.disc(pp, Fixed::from_int(2), Color::rgba(255, 254, 232, 252));
                });
            }
        }
    }

    // 2. Crisp geometric pixel-art padlock emblem beside the hero (pure icon, ZERO text!).
    if !p.occluded(hero_w)
        && let Some(hc) = project(cam, view, hero_w)
        && on_screen(view, hc)
    {
        p.with_world_depth(cam, hero_w, -sim.player.radius - Fixed::from_int(8), |p| {
            let step = 2i32;
            let tremor_x = if ((clock_ms / 48) & 1) == 0 { 1 } else { -1 };
            let px = ((hc.x.to_int() & !1) + 14 + tremor_x) & !1;
            let py = ((hc.y.to_int() & !1) - 24) & !1;
            let center_lock = Point::new(Fixed::from_int(px + 10), Fixed::from_int(py + 11));
            p.disc(
                center_lock,
                Fixed::from_int(if flash { 15 } else { 13 }),
                if flash {
                    Color::rgba(255, 212, 68, 92)
                } else {
                    Color::rgba(255, 52, 82, 92)
                },
            );
            p.soft_ring(
                center_lock,
                Fixed::from_int(13),
                if flash {
                    Color::rgba(255, 236, 138, 228)
                } else {
                    Color::rgba(255, 76, 98, 218)
                },
                Fixed::from_int(2),
            );
            for (ry, row) in DEBT_PADLOCK_GRID.iter().enumerate() {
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
                        b'k' => Color::rgba(24, 6, 14, 248),
                        b'g' => {
                            if flash {
                                Color::rgb(255, 224, 78)
                            } else {
                                Color::rgb(236, 178, 46)
                            }
                        }
                        b'h' => Color::rgb(255, 250, 204),
                        b'r' => {
                            if flash {
                                Color::rgb(255, 76, 96)
                            } else {
                                Color::rgb(226, 42, 66)
                            }
                        }
                        _ => continue,
                    };
                    p.fill(
                        Rect::new(
                            Fixed::from_int(px + start as i32 * step),
                            Fixed::from_int(py + ry as i32 * step),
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
}

/// DebtCollector chain-break shatter (`chain_break_flash > 0`, `chain_break_origin`):
/// scattering broken golden-crimson chain links + bright gold-white snap flare radiating
/// from `chain_break_origin` + crisp counter-surge flash cracking `DebtCollector`'s armor shell!
fn paint_debt_chain_break_airborne(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &crate::sim::Sim,
    clock_ms: u64,
) {
    if sim.boss_arena.chain_break_flash <= Fixed::ZERO {
        return;
    }
    let (ox, oy) = sim.boss_arena.chain_break_origin;
    if !sim.tower.live_at(ox, oy) {
        return;
    }
    let t = (sim.boss_arena.chain_break_flash / crate::sim::CHAIN_BREAK_FLASH)
        .clamp(Fixed::ZERO, Fixed::ONE);
    let prog = Fixed::ONE - t;
    let a = (t * Fixed::from_int(250)).to_int().clamp(24, 250) as u8;
    let ink = Color::rgba(28, 6, 16, a);

    // 1. Bright gold-white snap flare & starburst radiating from the popped BillDrone!
    let org_w = [fixed(ox), Fixed::from_int(18), fixed(oy)];
    if let Some(org) = project(cam, view, org_w)
        && on_screen(view, org)
    {
        p.with_world_depth(cam, org_w, Fixed::from_int(-14), |p| {
            let burst_r = Fixed::from_int(14) + prog * Fixed::from_int(38);
            p.soft_ring(
                org,
                burst_r,
                Color::rgba(255, 224, 78, a),
                Fixed::from_int(3),
            );
            p.soft_ring(
                org,
                (burst_r * Fixed::from_ratio(62, 100)).max(Fixed::from_int(6)),
                Color::rgba(255, 252, 218, a),
                Fixed::from_int(2),
            );
            for ray in 0..8i32 {
                let ang = Fixed::from_int(ray * 45 + ((clock_ms / 18) % 45) as i32);
                let len = if (ray & 1) == 0 {
                    burst_r
                } else {
                    burst_r * Fixed::from_ratio(62, 100)
                };
                let tip = Point::new(
                    org.x + Fixed::cos_deg(ang) * len,
                    org.y + Fixed::sin_deg(ang) * len,
                );
                p.line(org, tip, Color::rgba(255, 248, 198, a), Fixed::from_int(2));
            }
            let flare_f = ((clock_ms / 26) as usize) % crate::materials::FX_IMPACT_FRAMES;
            let sz = 42i32;
            crate::materials::with_impact_fx(false, flare_f, |tex| {
                p.blit_alpha(
                    Rect::new(
                        Fixed::from_int((org.x.to_int() & !1) - sz / 2),
                        Fixed::from_int((org.y.to_int() & !1) - sz / 2),
                        Fixed::from_int(sz),
                        Fixed::from_int(sz),
                    ),
                    tex,
                    a,
                );
            });
        });
    }

    // 2. 10 scattering broken golden & crimson half-chain links tumbling outward on 3D arcs!
    for k in 0..10i32 {
        let ang = Fixed::from_int((k * 36 + 17) % 360);
        let dist_w = Fixed::from_int(12) + prog * Fixed::from_int(68 + (k % 3) * 22);
        let lift = Fixed::from_int(16 + (k % 4) * 4) + prog * Fixed::from_int(42)
            - prog * prog * Fixed::from_int(32);
        let wpt = [
            fixed(ox) + Fixed::cos_deg(ang) * dist_w,
            lift.max(Fixed::from_int(4)),
            fixed(oy) + Fixed::sin_deg(ang) * dist_w,
        ];
        if let Some(lp) = project(cam, view, wpt)
            && on_screen(view, lp)
        {
            let rot = Fixed::from_int((k * 53 + (prog * Fixed::from_int(280)).to_int()) % 360);
            let ux = Fixed::cos_deg(rot);
            let uy = Fixed::sin_deg(rot);
            let px = -uy;
            let py = ux;
            // Broken C-shaped chain half-link (3 vertices forming an open shattered link!).
            let p0 = Point::new(
                lp.x - ux * Fixed::from_int(5) - px * Fixed::from_int(3),
                lp.y - uy * Fixed::from_int(5) - py * Fixed::from_int(3),
            );
            let p1 = Point::new(
                lp.x + ux * Fixed::from_int(5),
                lp.y + uy * Fixed::from_int(5),
            );
            let p2 = Point::new(
                lp.x - ux * Fixed::from_int(4) + px * Fixed::from_int(4),
                lp.y - uy * Fixed::from_int(4) + py * Fixed::from_int(4),
            );
            let col = if (k & 1) == 0 {
                Color::rgba(255, 218, 68, a)
            } else {
                Color::rgba(255, 68, 92, a)
            };
            p.with_world_depth(cam, wpt, Fixed::from_int(-4), |p| {
                p.line(p0, p1, ink, Fixed::from_int(5));
                p.line(p1, p2, ink, Fixed::from_int(5));
                p.line(p0, p1, col, Fixed::from_int(2));
                p.line(p1, p2, col, Fixed::from_int(2));
                p.disc(p1, Fixed::from_int(2), Color::rgba(255, 252, 224, a));
            });
        }
    }

    // 3. Crisp counter-surge arc slamming into DebtCollector + cracking golden audit-shell shards!
    if let Some(collector) = sim
        .enemies
        .iter()
        .find(|e| e.alive && e.boss_role == crate::sim::BossRole::DebtCollector)
    {
        let w0 = [fixed(ox), Fixed::from_int(18), fixed(oy)];
        let w1 = [fixed(collector.x), Fixed::from_int(24), fixed(collector.y)];
        if let (Some(p0), Some(p1)) = (project(cam, view, w0), project(cam, view, w1)) {
            p.with_segment_depth(cam, view, w0, w1, Fixed::from_int(-8), |p| {
                p.line(
                    p0,
                    p1,
                    Color::rgba(255, 198, 52, a / 2),
                    Fixed::from_int(12),
                );
                energy_tether(
                    p,
                    p0,
                    p1,
                    Color::rgba(255, 218, 72, a),
                    Color::rgba(255, 252, 218, a),
                    clock_ms,
                    157,
                );
                let u = (prog * Fixed::from_ratio(14, 10)).clamp(Fixed::ZERO, Fixed::ONE);
                let bolt = Point::new(p0.x + (p1.x - p0.x) * u, p0.y + (p1.y - p0.y) * u);
                p.disc(bolt, Fixed::from_int(9), Color::rgba(255, 212, 62, a));
                p.disc(bolt, Fixed::from_int(4), Color::rgba(255, 254, 236, a));
            });
            // Golden audit armor shell cracking off DebtCollector's torso!
            if prog > Fixed::from_ratio(22, 100) {
                p.with_world_depth(cam, w1, -collector.radius - Fixed::from_int(6), |p| {
                    let crack_r = Fixed::from_int(14) + prog * Fixed::from_int(34);
                    p.soft_ring(
                        p1,
                        crack_r,
                        Color::rgba(255, 224, 78, a),
                        Fixed::from_int(3),
                    );
                    for s in 0..6i32 {
                        let ang = Fixed::from_int((s * 60 + 18) % 360);
                        let d_px = Fixed::from_int(12) + prog * Fixed::from_int(30);
                        let sx = p1.x + Fixed::cos_deg(ang) * d_px;
                        let sy = p1.y + Fixed::sin_deg(ang) * d_px - prog * Fixed::from_int(10);
                        let d = Fixed::from_int(5);
                        let di = Fixed::from_int(3);
                        p.quad(
                            [
                                Point::new(sx, sy - d),
                                Point::new(sx + d, sy),
                                Point::new(sx, sy + d),
                                Point::new(sx - d, sy),
                            ],
                            ink,
                        );
                        p.quad(
                            [
                                Point::new(sx, sy - di),
                                Point::new(sx + di, sy),
                                Point::new(sx, sy + di),
                                Point::new(sx - di, sy),
                            ],
                            if (s & 1) == 0 {
                                Color::rgba(255, 224, 78, a)
                            } else {
                                Color::rgba(255, 76, 98, a)
                            },
                        );
                    }
                });
            }
        }
    }
}

/// NasdaqBehemoth full-arena Bull Green <-> Bear Red financial theater:
/// - Bull Green: luminous rising emerald candlestick K-line bars around the Bull +
///   inward-pulling emerald-gold FOMO vacuum streams & coin flecks converging toward it!
/// - Bear Red: plunging blazing crash-crimson candlestick K-line bars + red danger glow!
/// - Market-Flip Shockwave (`market_flip_flash > 0`): dramatic arena-wide pulse ring &
///   brief high-contrast palette-flip perimeter flash!
fn paint_nasdaq_market_theater_airborne(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &crate::sim::Sim,
    clock_ms: u64,
) {
    let bull = sim.boss_arena.nasdaq_bull;
    let flip_t = if sim.boss_arena.market_flip_flash > Fixed::ZERO {
        (sim.boss_arena.market_flip_flash / crate::sim::MARKET_FLIP_FLASH)
            .clamp(Fixed::ZERO, Fixed::ONE)
    } else {
        Fixed::ZERO
    };

    if let Some(boss) = sim.enemies.iter().find(|e| {
        e.alive
            && e.boss_role == crate::sim::BossRole::NasdaqBehemoth
            && sim.tower.live_at(e.x, e.y)
    }) {
        let spin = ((clock_ms / 24) % 360) as i32;
        let bx = boss.x;
        let by = boss.y;
        let base_r = boss.radius;

        // 1. 8 holographic 3D-projected candlestick K-line bars pulsing around NasdaqBehemoth!
        let ink = if bull {
            Color::rgba(8, 30, 18, 232)
        } else {
            Color::rgba(36, 8, 12, 236)
        };
        let body_col = if bull {
            Color::rgba(62, 248, 148, 224)
        } else {
            Color::rgba(255, 52, 72, 228)
        };
        let cap_col = if bull {
            Color::rgba(218, 255, 232, 248)
        } else {
            Color::rgba(255, 222, 168, 248)
        };
        let wick_col = if bull {
            Color::rgba(142, 255, 192, 228)
        } else {
            Color::rgba(255, 118, 98, 232)
        };

        for k in 0..8i32 {
            let ang =
                Fixed::from_int((k * 45 + if bull { spin / 2 } else { -spin / 2 }).rem_euclid(360));
            let orbit_r = base_r + Fixed::from_int(38 + (k % 3) * 26);
            let phase = ((clock_ms as i32 / 14) + k * 19) % 40;
            let bar_h = Fixed::from_int(14 + (k % 3) * 7);
            let y_bot = if bull {
                Fixed::from_int(6 + phase)
            } else {
                Fixed::from_int(46 - phase)
            };
            let y_top = y_bot + bar_h;
            let wx = fixed(bx) + Fixed::cos_deg(ang) * orbit_r;
            let wz = fixed(by) + Fixed::sin_deg(ang) * orbit_r;
            let wick_lo = (y_bot - Fixed::from_int(7)).max(Fixed::from_int(2));
            let wick_hi = y_top + Fixed::from_int(8);
            if let (Some(pb), Some(pt), Some(wl), Some(wh)) = (
                project(cam, view, [wx, y_bot, wz]),
                project(cam, view, [wx, y_top, wz]),
                project(cam, view, [wx, wick_lo, wz]),
                project(cam, view, [wx, wick_hi, wz]),
            ) && on_screen(view, pb)
            {
                let cx = pb.x.to_int() & !1;
                let top_y = pt.y.to_int().min(pb.y.to_int()) & !1;
                let bot_y = pt.y.to_int().max(pb.y.to_int()) & !1;
                let h_px = (bot_y - top_y).max(6) & !1;
                let w_px = 8i32;
                // Candlestick wick line!
                p.with_world_depth(
                    cam,
                    [wx, (y_bot + y_top) * Fixed::HALF, wz],
                    Fixed::from_int(-4),
                    |p| {
                        p.line(wl, wh, ink, Fixed::from_int(4));
                        p.line(wl, wh, wick_col, Fixed::from_int(2));
                        // Dark-outlined candle body!
                        p.fill(
                            Rect::new(
                                Fixed::from_int(cx - w_px / 2 - 2),
                                Fixed::from_int(top_y - 2),
                                Fixed::from_int(w_px + 4),
                                Fixed::from_int(h_px + 4),
                            ),
                            ink,
                            Fixed::ZERO,
                        );
                        p.fill(
                            Rect::new(
                                Fixed::from_int(cx - w_px / 2),
                                Fixed::from_int(top_y),
                                Fixed::from_int(w_px),
                                Fixed::from_int(h_px),
                            ),
                            body_col,
                            Fixed::ZERO,
                        );
                        // Luminous leading direction glint (top edge on rising Bull, bottom edge on plunging Bear!).
                        let cap_y = if bull { top_y } else { top_y + h_px - 2 };
                        p.fill(
                            Rect::new(
                                Fixed::from_int(cx - w_px / 2),
                                Fixed::from_int(cap_y),
                                Fixed::from_int(w_px),
                                Fixed::from_int(2),
                            ),
                            cap_col,
                            Fixed::ZERO,
                        );
                    },
                );
            }
        }

        // 2. Bull Green inward-pulling emerald-gold FOMO vacuum streams & coin flecks!
        if bull {
            for k in 0..10i32 {
                let ph = ((clock_ms / 11 + k as u64 * 17) % 100) as i32;
                let frac = Fixed::from_ratio(ph, 100);
                let r_head = Fixed::from_int(290) - frac * Fixed::from_int(248);
                let r_tail = (r_head + Fixed::from_int(52)).min(Fixed::from_int(300));
                let ang_head = Fixed::from_int((k * 36 + spin + ph / 2) % 360);
                let ang_tail = ang_head - Fixed::from_int(10);
                let y_head = Fixed::from_int(18) - frac * Fixed::from_int(6);
                let y_tail = Fixed::from_int(22);
                let w_head = [
                    fixed(bx) + Fixed::cos_deg(ang_head) * r_head,
                    y_head,
                    fixed(by) + Fixed::sin_deg(ang_head) * r_head,
                ];
                let w_tail = [
                    fixed(bx) + Fixed::cos_deg(ang_tail) * r_tail,
                    y_tail,
                    fixed(by) + Fixed::sin_deg(ang_tail) * r_tail,
                ];
                if let Some((a, b)) = super::camera::project_segment(cam, view, w_tail, w_head) {
                    let fade = (Fixed::ONE - (frac - Fixed::HALF).abs() * 2)
                        .clamp(Fixed::from_ratio(2, 10), Fixed::ONE);
                    let al = (fade * Fixed::from_int(228)).to_int().clamp(36, 232) as u8;
                    let col = if (k & 1) == 0 {
                        Color::rgba(72, 252, 152, al)
                    } else {
                        Color::rgba(255, 224, 78, al)
                    };
                    p.with_segment_depth(cam, view, w_tail, w_head, Fixed::from_int(-4), |p| {
                        p.line(a, b, Color::rgba(10, 32, 20, al / 2), Fixed::from_int(5));
                        p.line(a, b, col, Fixed::from_int(2));
                        // Gleaming golden FOMO coin fleck riding the head of each inward vacuum streak!
                        let hx = (b.x.to_int() & !1) - 2;
                        let hy = (b.y.to_int() & !1) - 2;
                        p.fill(
                            Rect::new(
                                Fixed::from_int(hx),
                                Fixed::from_int(hy),
                                Fixed::from_int(4),
                                Fixed::from_int(4),
                            ),
                            Color::rgba(255, 238, 128, al),
                            Fixed::ZERO,
                        );
                    });
                }
            }
        } else if let Some(bc) = project(cam, view, [fixed(bx), Fixed::from_int(20), fixed(by)])
            && on_screen(view, bc)
        {
            // Bear Red danger aura pulse around NasdaqBehemoth!
            let pulse = (Fixed::sin_deg(Fixed::from_int(((clock_ms / 4) % 360) as i32))
                + Fixed::ONE)
                * Fixed::HALF;
            let boss_w = [fixed(bx), Fixed::from_int(20), fixed(by)];
            let br = radius_px(cam, view, boss_w, base_r)
                .clamp(Fixed::from_int(18), Fixed::from_int(56));
            p.with_world_depth(cam, boss_w, -base_r - Fixed::from_int(6), |p| {
                p.soft_ring(
                    bc,
                    br + Fixed::from_int(6) + pulse * Fixed::from_int(10),
                    Color::rgba(255, 52, 72, 198),
                    Fixed::from_int(3),
                );
            });
        }

        // 3. Elevated 3D expanding Market-Flip shockwave ring during `market_flip_flash > 0`!
        if flip_t > Fixed::ZERO {
            let prog = Fixed::ONE - flip_t;
            let wave_r = Fixed::from_int(48) + prog * Fixed::from_int(390);
            let a = (flip_t * Fixed::from_int(248)).to_int().clamp(24, 248) as u8;
            let (outer_c, mid_c, core_c) = if bull {
                (
                    Color::rgba(52, 248, 146, a / 2),
                    Color::rgba(255, 224, 78, a),
                    Color::rgba(232, 255, 242, a),
                )
            } else {
                (
                    Color::rgba(255, 38, 62, a / 2),
                    Color::rgba(255, 86, 76, a),
                    Color::rgba(255, 238, 212, a),
                )
            };
            let mut prev: Option<([Fixed; 3], Point)> = None;
            let mut first: Option<([Fixed; 3], Point)> = None;
            for seg in 0..20i32 {
                let ang = Fixed::from_int((seg * 18 + spin) % 360);
                let wpt = [
                    fixed(bx) + Fixed::cos_deg(ang) * wave_r,
                    Fixed::from_int(14) + prog * Fixed::from_int(10),
                    fixed(by) + Fixed::sin_deg(ang) * wave_r,
                ];
                let cur = project(cam, view, wpt).map(|pt| (wpt, pt));
                if seg == 0 {
                    first = cur;
                }
                if let (Some((w0, p0)), Some((w1, p1))) = (prev, cur) {
                    p.with_segment_depth(cam, view, w0, w1, Fixed::from_int(-4), |p| {
                        p.line(p0, p1, outer_c, Fixed::from_int(10));
                        p.line(p0, p1, mid_c, Fixed::from_int(4));
                        p.line(p0, p1, core_c, Fixed::from_int(2));
                    });
                }
                prev = cur;
            }
            if let (Some((w0, p0)), Some((w1, p1))) = (prev, first) {
                p.with_segment_depth(cam, view, w0, w1, Fixed::from_int(-4), |p| {
                    p.line(p0, p1, outer_c, Fixed::from_int(10));
                    p.line(p0, p1, mid_c, Fixed::from_int(4));
                    p.line(p0, p1, core_c, Fixed::from_int(2));
                });
            }
        }
    }

    // 4. Dramatic brief viewport-edge market-polarity inversion border pulse on flip!
    if flip_t > Fixed::ZERO {
        let edge_a = (flip_t * Fixed::from_int(118)).to_int().clamp(10, 118) as u8;
        let band = Fixed::from_int(10 + (flip_t * Fixed::from_int(10)).to_int());
        let border_col = if bull {
            Color::rgba(64, 252, 148, edge_a)
        } else {
            Color::rgba(255, 44, 68, edge_a)
        };
        p.fill(
            Rect::new(view.x, view.y, view.w, band),
            border_col,
            Fixed::ZERO,
        );
        p.fill(
            Rect::new(view.x, view.y + view.h - band, view.w, band),
            border_col,
            Fixed::ZERO,
        );
        p.fill(
            Rect::new(
                view.x,
                view.y + band,
                band,
                (view.h - band * 2).max(Fixed::ZERO),
            ),
            border_col,
            Fixed::ZERO,
        );
        p.fill(
            Rect::new(
                view.x + view.w - band,
                view.y + band,
                band,
                (view.h - band * 2).max(Fixed::ZERO),
            ),
            border_col,
            Fixed::ZERO,
        );
    }
}

/// Undefined404 intense RGB chromatic glitch morph (`glitch_morph_flash > 0`, `0.45s -> 0`):
/// vivid horizontal cyan/magenta/lime RGB-split glitch scanline bands, split VRAM silhouette
/// echoes, and popping corrupted pixel blocks bursting across Undefined404!
#[allow(clippy::too_many_arguments)]
fn paint_undefined404_glitch_morph_airborne(
    p: &mut ArenaPainter<'_, '_>,
    view: Rect,
    sim: &crate::sim::Sim,
    e: &crate::sim::Enemy,
    c: Point,
    r: Fixed,
    clock_ms: u64,
) {
    let tick = (e.anim * 24).to_int().wrapping_add((clock_ms / 32) as i32);
    let cx = c.x.to_int() & !1;
    let cy = c.y.to_int() & !1;
    let r_px = (r.to_int() & !1).clamp(14, 58);

    // 1. Baseline ambient chromatic cyan/magenta pixel-tear scanline slices.
    for band in 0..6i32 {
        let shift = ((((tick + band * 7) % 15) - 7) * 2) & !1;
        let by = (cy - r_px - 10 + band * ((r_px * 2 / 5).max(6))) & !1;
        let bw = (((r_px * (12 + (band % 3) * 3)) / 10) & !1).max(16);
        let col = match band % 3 {
            0 => Color::rgba(64, 244, 255, 168),
            1 => Color::rgba(248, 58, 168, 168),
            _ => Color::rgba(255, 255, 255, 128),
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

    // 2. Intense RGB-split VRAM shapeshift burst while `glitch_morph_flash > 0`!
    if sim.boss_arena.glitch_morph_flash <= Fixed::ZERO {
        return;
    }
    let t = (sim.boss_arena.glitch_morph_flash / crate::sim::GLITCH_MORPH_FLASH)
        .clamp(Fixed::ZERO, Fixed::ONE);
    let morph_a = (t * Fixed::from_int(238)).to_int().clamp(28, 238) as u8;
    let spread = (8 + (t * Fixed::from_int(28)).to_int()) & !1;
    let echo_w = ((r_px * 125 / 100) & !1).clamp(18, 54);
    let echo_h = ((r_px * 155 / 100) & !1).clamp(24, 68);

    // Split RGB silhouette echoes (left Cyan, right Magenta, vertical-jittered Acid Lime)!
    let lime_off_x = if (tick & 1) == 0 { 4 } else { -4 };
    let lime_off_y = -((spread / 3) & !1).max(4);
    for &(dx, dy, rgb) in &[
        (-spread, 0i32, [54u8, 248u8, 255u8]),
        (spread, 0i32, [255u8, 48u8, 198u8]),
        (lime_off_x, lime_off_y, [116u8, 255u8, 68u8]),
    ] {
        let ex = cx + dx;
        let ey = cy + dy;
        let echo_fill = Color::rgba(
            rgb[0],
            rgb[1],
            rgb[2],
            (u16::from(morph_a) * 44 / 100) as u8,
        );
        let echo_rim = Color::rgba(
            rgb[0],
            rgb[1],
            rgb[2],
            (u16::from(morph_a) * 86 / 100) as u8,
        );
        // Split corrupted torso + head block silhouette sliced into 4 horizontal VRAM strips!
        for slice in 0..4i32 {
            let sl_jit = if ((tick + slice * 3) & 1) == 0 { 4 } else { -4 };
            let sl_h = (echo_h / 4).max(4) & !1;
            let sl_w = if slice == 0 {
                (echo_w * 65 / 100) & !1
            } else {
                echo_w
            };
            let sy = ey - echo_h / 2 + slice * sl_h;
            p.fill(
                Rect::new(
                    Fixed::from_int(ex - sl_w / 2 + sl_jit),
                    Fixed::from_int(sy),
                    Fixed::from_int(sl_w.max(8)),
                    Fixed::from_int(sl_h),
                ),
                echo_fill,
                Fixed::ZERO,
            );
            p.fill(
                Rect::new(
                    Fixed::from_int(ex - sl_w / 2 + sl_jit),
                    Fixed::from_int(sy),
                    Fixed::from_int(sl_w.max(8)),
                    Fixed::from_int(2),
                ),
                echo_rim,
                Fixed::ZERO,
            );
        }
    }

    // 12 vivid horizontal cyan/magenta/lime RGB-split glitch scanline bands tearing across VRAM!
    let fast_t = (clock_ms / 24) as u32;
    let span_y = (r_px * 2 + 28).max(40);
    for band in 0..12i32 {
        let mut h = fast_t
            .wrapping_mul(265_443_576)
            .wrapping_add((band as u32).wrapping_mul(1_597_334_677));
        h = (h ^ (h >> 15)).wrapping_mul(2_246_822_519);
        let shift = ((((h & 31) as i32) - 16) * (2 + (t * Fixed::from_int(2)).to_int())) & !1;
        let by = (cy - span_y / 2 + (band * span_y) / 12) & !1;
        let bw = (r_px * 2 + (((h >> 6) & 31) as i32) * 2) & !1;
        let bh = if ((h >> 12) & 3) == 0 { 6 } else { 4 };
        let col = match (band as u32 + (h >> 14)) % 4 {
            0 => Color::rgba(56, 248, 255, morph_a),
            1 => Color::rgba(255, 48, 198, morph_a),
            2 => Color::rgba(116, 255, 68, (u16::from(morph_a) * 90 / 100) as u8),
            _ => Color::rgba(248, 252, 255, (u16::from(morph_a) * 85 / 100) as u8),
        };
        let x0 = (cx - bw / 2 + shift).clamp(view.x.to_int(), (view.x + view.w).to_int());
        p.fill(
            Rect::new(
                Fixed::from_int(x0 & !1),
                Fixed::from_int(by),
                Fixed::from_int(bw.max(16)),
                Fixed::from_int(bh),
            ),
            col,
            Fixed::ZERO,
        );
    }

    // 8 popping corrupted VRAM mosaic pixel blocks scattering outward!
    let prog = Fixed::ONE - t;
    for k in 0..8i32 {
        let ang = Fixed::from_int((k * 45 + (tick * 7)) % 360);
        let dist_px = Fixed::from_int(r_px / 2) + prog * Fixed::from_int(r_px + 28);
        let bx = ((c.x + Fixed::cos_deg(ang) * dist_px).to_int() & !1) - 4;
        let by = ((c.y + Fixed::sin_deg(ang) * dist_px).to_int() & !1) - 4;
        let bcol = match k % 3 {
            0 => Color::rgba(56, 248, 255, morph_a),
            1 => Color::rgba(255, 48, 198, morph_a),
            _ => Color::rgba(116, 255, 68, morph_a),
        };
        p.fill(
            Rect::new(
                Fixed::from_int(bx - 2),
                Fixed::from_int(by - 2),
                Fixed::from_int(10),
                Fixed::from_int(10),
            ),
            Color::rgba(8, 4, 16, morph_a),
            Fixed::ZERO,
        );
        p.fill(
            Rect::new(
                Fixed::from_int(bx),
                Fixed::from_int(by),
                Fixed::from_int(6),
                Fixed::from_int(6),
            ),
            bcol,
            Fixed::ZERO,
        );
    }
}

/// Undefined404 corrupted mosaic `VoidRift` airborne rising glitch sparks & drifting squares!
fn paint_void_rifts_airborne(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &crate::sim::Sim,
    clock_ms: u64,
) {
    for (ri, rift) in sim.boss_arena.void_rifts.iter().enumerate() {
        if !rift.active || !sim.tower.live_at(rift.x, rift.y) {
            continue;
        }
        let warning = rift.warn_timer > Fixed::ZERO;
        if warning {
            let warn_prog = (Fixed::ONE - (rift.warn_timer / crate::sim::VOID_RIFT_WARN))
                .clamp(Fixed::ZERO, Fixed::ONE);
            if warn_prog < Fixed::from_ratio(35, 100) {
                continue;
            }
            let rw = [fixed(rift.x), Fixed::from_int(6), fixed(rift.y)];
            if let Some(rc) = project(cam, view, rw)
                && on_screen(view, rc)
            {
                let tick = (clock_ms / 34) as i32 + ri as i32 * 11;
                let a = (warn_prog * Fixed::from_int(215)).to_int().clamp(48, 215) as u8;
                p.with_world_depth(cam, rw, Fixed::from_int(-6), |p| {
                    for s in 0..3i32 {
                        let sx = ((rc.x.to_int() & !1) + (((tick + s * 9) % 21) - 10) * 2) & !1;
                        let sy = ((rc.y.to_int() & !1) - 6 + s * 6) & !1;
                        p.fill(
                            Rect::new(
                                Fixed::from_int(sx - 12),
                                Fixed::from_int(sy),
                                Fixed::from_int(24),
                                Fixed::from_int(2),
                            ),
                            if (s & 1) == 0 {
                                Color::rgba(56, 248, 255, a)
                            } else {
                                Color::rgba(255, 48, 198, a)
                            },
                            Fixed::ZERO,
                        );
                    }
                });
            }
            continue;
        }

        // Active void hole: 6 rising corrupted RGB pixel mosaic squares drifting out of the abyss!
        if rift.life <= Fixed::ZERO {
            continue;
        }
        let fade_out = if rift.life < Fixed::from_ratio(1, 4) {
            (rift.life / Fixed::from_ratio(1, 4)).clamp(Fixed::ZERO, Fixed::ONE)
        } else {
            Fixed::ONE
        };
        let r_w = rift.radius.max(Fixed::from_int(20));
        for k in 0..6i32 {
            let phase = ((clock_ms as i32 / 22) + ri as i32 * 13 + k * 17) % 44;
            let frac = Fixed::from_ratio(phase, 44);
            let ang = Fixed::from_int((k * 60 + ri as i32 * 29 + phase * 3) % 360);
            let dist_w = r_w * Fixed::from_ratio(42 + (k % 3) * 24, 100);
            let wy = Fixed::from_int(4 + (phase * 34) / 44);
            let wpt = [
                fixed(rift.x) + Fixed::cos_deg(ang) * dist_w,
                wy,
                fixed(rift.y) + Fixed::sin_deg(ang) * dist_w,
            ];
            if !p.occluded(wpt)
                && let Some(sp) = project(cam, view, wpt)
                && on_screen(view, sp)
            {
                let life_fade = (Fixed::ONE - (frac - Fixed::HALF).abs() * 2)
                    .clamp(Fixed::ZERO, Fixed::ONE)
                    * fade_out;
                let a = (life_fade * Fixed::from_int(238)).to_int().clamp(24, 238) as u8;
                let sx = (sp.x.to_int() & !1) - 2;
                let sy = (sp.y.to_int() & !1) - 2;
                let sz = if (k & 1) == 0 { 4 } else { 2 };
                let col = match (k + ri as i32) % 3 {
                    0 => Color::rgba(56, 248, 255, a),
                    1 => Color::rgba(255, 48, 198, a),
                    _ => Color::rgba(116, 255, 68, a),
                };
                p.with_world_depth(cam, wpt, Fixed::from_int(-3), |p| {
                    p.fill(
                        Rect::new(
                            Fixed::from_int(sx - 2),
                            Fixed::from_int(sy - 2),
                            Fixed::from_int(sz + 4),
                            Fixed::from_int(sz + 4),
                        ),
                        Color::rgba(6, 3, 14, a),
                        Fixed::ZERO,
                    );
                    p.fill(
                        Rect::new(
                            Fixed::from_int(sx),
                            Fixed::from_int(sy),
                            Fixed::from_int(sz),
                            Fixed::from_int(sz),
                        ),
                        col,
                        Fixed::ZERO,
                    );
                });
            }
        }
    }
}

/// LegacyMonolith full-room orthogonal SQL Table-Lock Row/Column airborne beams:
/// - Warning (`warn_timer > 0`): elevated inward-converging edge laser rails + wall emitter brackets!
/// - Firing (`fire_flash > 0`): blinding emerald-white SQL matrix laser beams + twin data-bus
///   pulse lines spanning the entire locked rows/columns across `sim.boss_arena_rect()`!
fn paint_sql_grid_lock_airborne(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &crate::sim::Sim,
    clock_ms: u64,
) {
    let g = sim.boss_arena.sql_grid;
    if !g.active || g.lane_count == 0 {
        return;
    }
    let warning = g.warn_timer > Fixed::ZERO;
    let fire_t = if !warning {
        (g.fire_flash / crate::sim::SQL_GRID_FIRE_FLASH).clamp(Fixed::ZERO, Fixed::ONE)
    } else {
        Fixed::ZERO
    };
    if !warning && fire_t <= Fixed::ZERO {
        return;
    }
    let (rx0, ry0, rw, rh) = sim.boss_arena_rect();
    let count = usize::from(g.lane_count).min(3);
    let prog = sim.sql_grid_progress();
    let hw = g.half_width.max(Fixed::from_int(8));

    let lane_pt = |lane: Fixed, frac: Fixed, cross_off: Fixed, y_h: Fixed| -> [Fixed; 3] {
        if g.horizontal {
            [fixed(rx0 + rw * frac), y_h, fixed(lane + cross_off)]
        } else {
            [fixed(lane + cross_off), y_h, fixed(ry0 + rh * frac)]
        }
    };

    for (k, &lane) in g.lanes.iter().enumerate().take(count) {
        if warning {
            let urgent = prog > Fixed::from_ratio(72, 100);
            let rail_off = hw * (Fixed::ONE - prog).max(Fixed::from_ratio(4, 100));
            let rail_outer = if urgent {
                Color::rgba(255, 168, 48, 168)
            } else {
                Color::rgba(56, 246, 158, 156)
            };
            let rail_core = if urgent {
                Color::rgba(255, 248, 188, 242)
            } else {
                Color::rgba(224, 255, 242, 236)
            };
            // Twin elevated inward-converging edge laser rails!
            for side in [-Fixed::ONE, Fixed::ONE] {
                for seg in 0..8i32 {
                    let f0 = Fixed::from_ratio(seg, 8);
                    let f1 = Fixed::from_ratio(seg + 1, 8);
                    let w0 = lane_pt(lane, f0, rail_off * side, Fixed::from_int(10));
                    let w1 = lane_pt(lane, f1, rail_off * side, Fixed::from_int(10));
                    if let Some((a, b)) = super::camera::project_segment(cam, view, w0, w1) {
                        p.with_segment_depth(cam, view, w0, w1, Fixed::from_int(-4), |p| {
                            if crate::settings::enemy_bullet_contrast() {
                                let step = p.grid_step();
                                p.line(
                                    a,
                                    b,
                                    Color::rgba(255, 255, 255, 232),
                                    Fixed::from_int(4 + step * 2),
                                );
                            }
                            p.line(a, b, rail_outer, Fixed::from_int(4));
                            p.line(a, b, rail_core, Fixed::ONE);
                        });
                    }
                }
            }
            // Wall-mounted pulsing SQL emitter brackets at both ends of each locked lane!
            for &end_f in &[Fixed::from_ratio(2, 100), Fixed::from_ratio(98, 100)] {
                let ew = lane_pt(lane, end_f, Fixed::ZERO, Fixed::from_int(14));
                if let Some(ep) = project(cam, view, ew)
                    && on_screen(view, ep)
                {
                    let ex = ep.x.to_int() & !1;
                    let ey = ep.y.to_int() & !1;
                    p.with_world_depth(cam, ew, Fixed::from_int(-8), |p| {
                        p.fill(
                            Rect::new(
                                Fixed::from_int(ex - 8),
                                Fixed::from_int(ey - 8),
                                Fixed::from_int(16),
                                Fixed::from_int(16),
                            ),
                            Color::rgba(10, 28, 20, 236),
                            Fixed::ZERO,
                        );
                        p.fill(
                            Rect::new(
                                Fixed::from_int(ex - 6),
                                Fixed::from_int(ey - 6),
                                Fixed::from_int(12),
                                Fixed::from_int(12),
                            ),
                            if urgent {
                                Color::rgba(255, 204, 68, 244)
                            } else {
                                Color::rgba(68, 248, 162, 238)
                            },
                            Fixed::ZERO,
                        );
                        p.fill(
                            Rect::new(
                                Fixed::from_int(ex - 2),
                                Fixed::from_int(ey - 2),
                                Fixed::from_int(4),
                                Fixed::from_int(4),
                            ),
                            Color::rgba(244, 255, 248, 252),
                            Fixed::ZERO,
                        );
                    });
                }
            }
        } else {
            // FIRING: Blinding emerald-white high-energy SQL matrix laser beam across the room!
            let a = (fire_t * Fixed::from_int(252)).to_int().clamp(28, 252) as u8;
            let w_outer =
                (Fixed::from_int(24) * fire_t).clamp(Fixed::from_int(8), Fixed::from_int(24));
            let w_mid =
                (Fixed::from_int(14) * fire_t).clamp(Fixed::from_int(4), Fixed::from_int(14));
            let w_core =
                (Fixed::from_int(6) * fire_t).clamp(Fixed::from_int(2), Fixed::from_int(6));
            for seg in 0..8i32 {
                let f0 = Fixed::from_ratio(seg, 8);
                let f1 = Fixed::from_ratio(seg + 1, 8);
                let w0 = lane_pt(lane, f0, Fixed::ZERO, Fixed::from_int(14));
                let w1 = lane_pt(lane, f1, Fixed::ZERO, Fixed::from_int(14));
                if let Some((pa, pb)) = super::camera::project_segment(cam, view, w0, w1) {
                    p.with_segment_depth(cam, view, w0, w1, Fixed::from_int(-6), |p| {
                        if crate::settings::enemy_bullet_contrast() {
                            let step = p.grid_step();
                            p.line(
                                pa,
                                pb,
                                Color::rgba(255, 255, 255, a),
                                w_outer + Fixed::from_int(step * 2),
                            );
                        }
                        p.line(pa, pb, Color::rgba(32, 234, 142, a / 2), w_outer);
                        p.line(pa, pb, Color::rgba(68, 254, 168, a), w_mid);
                        p.line(pa, pb, Color::rgba(242, 255, 248, a), w_core);
                    });
                }
                // Flanking twin SQL data-bus pulse lines!
                for side in [-Fixed::ONE, Fixed::ONE] {
                    let b0 = lane_pt(lane, f0, Fixed::from_int(14) * side, Fixed::from_int(12));
                    let b1 = lane_pt(lane, f1, Fixed::from_int(14) * side, Fixed::from_int(12));
                    if let Some((ba, bb)) = super::camera::project_segment(cam, view, b0, b1) {
                        p.with_segment_depth(cam, view, b0, b1, Fixed::from_int(-4), |p| {
                            p.line(ba, bb, Color::rgba(118, 255, 192, a), Fixed::from_int(2));
                        });
                    }
                }
            }
            // High-speed streaming data-bus packets racing along each blasting SQL row/column!
            let base_ph = (clock_ms / 8 + k as u64 * 23) % 100;
            for pkt in 0..5u64 {
                let f = Fixed::from_ratio(((base_ph + pkt * 20) % 96 + 2) as i32, 100);
                let frac = if (k & 1) == 0 { f } else { Fixed::ONE - f };
                let pw = lane_pt(lane, frac, Fixed::ZERO, Fixed::from_int(16));
                if let Some(pp) = project(cam, view, pw)
                    && on_screen(view, pp)
                {
                    let px = (pp.x.to_int() & !1) - 4;
                    let py = (pp.y.to_int() & !1) - 4;
                    p.with_world_depth(cam, pw, Fixed::from_int(-6), |p| {
                        p.fill(
                            Rect::new(
                                Fixed::from_int(px),
                                Fixed::from_int(py),
                                Fixed::from_int(8),
                                Fixed::from_int(8),
                            ),
                            Color::rgba(244, 255, 248, a),
                            Fixed::ZERO,
                        );
                    });
                }
            }
            // Emerald emitter blast flares at both wall terminals!
            let flare_f = ((clock_ms / 26) as usize) % crate::materials::FX_IMPACT_FRAMES;
            let sz = 36i32;
            for &end_f in &[Fixed::from_ratio(2, 100), Fixed::from_ratio(98, 100)] {
                let ew = lane_pt(lane, end_f, Fixed::ZERO, Fixed::from_int(14));
                if let Some(ep) = project(cam, view, ew)
                    && on_screen(view, ep)
                {
                    p.with_world_depth(cam, ew, Fixed::from_int(-10), |p| {
                        crate::materials::with_impact_fx(true, flare_f, |tex| {
                            p.blit_alpha(
                                Rect::new(
                                    Fixed::from_int((ep.x.to_int() & !1) - sz / 2),
                                    Fixed::from_int((ep.y.to_int() & !1) - sz / 2),
                                    Fixed::from_int(sz),
                                    Fixed::from_int(sz),
                                ),
                                tex,
                                a,
                            );
                        });
                    });
                }
            }
        }
    }
}

/// LegacyMonolith linked emerald hexagonal `DbShard` energy shield wall polygon +
/// `shard_break_flash` shattering emerald glass/crystal fragments & backlash arc!
fn paint_monolith_shard_shield_wall_airborne(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &crate::sim::Sim,
    clock_ms: u64,
) {
    let monolith = sim.enemies.iter().find(|e| {
        e.alive
            && e.boss_role == crate::sim::BossRole::LegacyMonolith
            && sim.tower.live_at(e.x, e.y)
    });

    // 1. Collect active DbShard pylons into a fixed stack array (zero heap) and sort around LegacyMonolith!
    let mut shards = [(Fixed::ZERO, Fixed::ZERO, Fixed::ZERO); 6];
    let mut shard_n = 0usize;
    let (ref_x, ref_y) = monolith.map_or_else(
        || {
            let (rx0, ry0, rw, rh) = sim.boss_arena_rect();
            (rx0 + rw * Fixed::HALF, ry0 + rh * Fixed::HALF)
        },
        |m| (m.x, m.y),
    );
    for node in &sim.boss_arena.nodes {
        if node.active
            && node.kind == crate::sim::BossNodeKind::DbShard
            && sim.tower.live_at(node.x, node.y)
            && shard_n < shards.len()
        {
            let ang = Fixed::atan2(node.y - ref_y, node.x - ref_x);
            shards[shard_n] = (node.x, node.y, ang);
            shard_n += 1;
        }
    }
    // Insertion sort by polar angle so the emerald shield polygon never crosses itself.
    for i in 1..shard_n {
        let key = shards[i];
        let mut j = i;
        while j > 0 && shards[j - 1].2 > key.2 {
            shards[j] = shards[j - 1];
            j -= 1;
        }
        shards[j] = key;
    }

    // 2. Emerald hexagonal energy shield wall links connecting active DbShard pylons into a polygon!
    if shard_n >= 2 {
        let edge_count = if shard_n == 2 { 1 } else { shard_n };
        let pulse = (Fixed::sin_deg(Fixed::from_int(((clock_ms / 8) % 360) as i32)) + Fixed::ONE)
            * Fixed::HALF;
        let wall_a = (36 + (pulse * Fixed::from_int(26)).to_int()).clamp(30, 68) as u8;
        let hex_a = (138 + (pulse * Fixed::from_int(76)).to_int()).clamp(120, 224) as u8;

        for e_idx in 0..edge_count {
            let (ax, ay, _) = shards[e_idx];
            let (bx, by, _) = shards[(e_idx + 1) % shard_n];

            // Translucent vertical emerald energy wall curtain (`y = 8..38u`) between pylons!
            let wall_a_mid = [fixed(ax), Fixed::from_int(23), fixed(ay)];
            let wall_b_mid = [fixed(bx), Fixed::from_int(23), fixed(by)];
            if let (Some(a_lo), Some(b_lo), Some(b_hi), Some(a_hi)) = (
                project(cam, view, [fixed(ax), Fixed::from_int(8), fixed(ay)]),
                project(cam, view, [fixed(bx), Fixed::from_int(8), fixed(by)]),
                project(cam, view, [fixed(bx), Fixed::from_int(38), fixed(by)]),
                project(cam, view, [fixed(ax), Fixed::from_int(38), fixed(ay)]),
            ) {
                p.with_segment_depth(
                    cam,
                    view,
                    wall_a_mid,
                    wall_b_mid,
                    Fixed::from_int(-2),
                    |p| {
                        p.quad([a_lo, b_lo, b_hi, a_hi], Color::rgba(42, 232, 148, wall_a));
                    },
                );
            }

            // Glowing emerald top (`y=38`) & bottom (`y=8`) firewall beams + mid hex spine (`y=23`)!
            for &(wy, outer_w, core_w, alpha_mul) in &[
                (38i32, 8i32, 2i32, 100u16),
                (23i32, 4i32, 1i32, 72u16),
                (8i32, 6i32, 2i32, 85u16),
            ] {
                let wa = [fixed(ax), Fixed::from_int(wy), fixed(ay)];
                let wb = [fixed(bx), Fixed::from_int(wy), fixed(by)];
                if let Some((pa, pb)) = super::camera::project_segment(cam, view, wa, wb) {
                    p.with_segment_depth(cam, view, wa, wb, Fixed::from_int(-4), |p| {
                        p.line(
                            pa,
                            pb,
                            Color::rgba(42, 238, 152, ((u16::from(hex_a) * alpha_mul) / 140) as u8),
                            Fixed::from_int(outer_w),
                        );
                        p.line(
                            pa,
                            pb,
                            Color::rgba(
                                222,
                                255,
                                240,
                                ((u16::from(hex_a) * alpha_mul) / 100) as u8,
                            ),
                            Fixed::from_int(core_w),
                        );
                    });
                }
            }

            // Crisp hexagonal shield-panel cell struts along the wall span (`4` cells per edge)!
            p.with_segment_depth(
                cam,
                view,
                wall_a_mid,
                wall_b_mid,
                Fixed::from_int(-4),
                |p| {
                    for cell in 1..=3i32 {
                        let u = Fixed::from_ratio(cell, 4);
                        let u_l = Fixed::from_ratio(cell * 2 - 1, 8);
                        let u_r = Fixed::from_ratio(cell * 2 + 1, 8);
                        let mx = ax + (bx - ax) * u;
                        let mz = ay + (by - ay) * u;
                        let lx = ax + (bx - ax) * u_l;
                        let lz = ay + (by - ay) * u_l;
                        let rx = ax + (bx - ax) * u_r;
                        let rz = ay + (by - ay) * u_r;
                        if let (Some(top_m), Some(mid_l), Some(mid_r), Some(bot_m)) = (
                            project(cam, view, [fixed(mx), Fixed::from_int(36), fixed(mz)]),
                            project(cam, view, [fixed(lx), Fixed::from_int(23), fixed(lz)]),
                            project(cam, view, [fixed(rx), Fixed::from_int(23), fixed(rz)]),
                            project(cam, view, [fixed(mx), Fixed::from_int(10), fixed(mz)]),
                        ) {
                            let hc = Color::rgba(92, 252, 178, hex_a);
                            p.line(top_m, mid_l, hc, Fixed::from_int(2));
                            p.line(top_m, mid_r, hc, Fixed::from_int(2));
                            p.line(bot_m, mid_l, hc, Fixed::from_int(2));
                            p.line(bot_m, mid_r, hc, Fixed::from_int(2));
                        }
                    }
                },
            );

            // Racing emerald firewall packet travelling around the polygon perimeter!
            let ph = ((clock_ms / 13 + e_idx as u64 * 33) % 100) as i32;
            let u = Fixed::from_ratio(ph, 100);
            let pkt_w = [
                fixed(ax + (bx - ax) * u),
                Fixed::from_int(23),
                fixed(ay + (by - ay) * u),
            ];
            if let Some(pp) = project(cam, view, pkt_w)
                && on_screen(view, pp)
            {
                p.with_world_depth(cam, pkt_w, Fixed::from_int(-4), |p| {
                    p.disc(pp, Fixed::from_int(5), Color::rgba(72, 254, 168, 224));
                    p.disc(pp, Fixed::from_int(2), Color::rgba(244, 255, 248, 252));
                });
            }
        }
    }

    // 3. Protective emerald hexagonal mainframe shield ring hugging LegacyMonolith while shards stand!
    if shard_n > 0
        && let Some(m) = monolith
        && m.stagger_timer <= Fixed::ZERO
    {
        let spin_deg = ((clock_ms / 22) % 360) as i32;
        let hex_r = m.radius + Fixed::from_int(18);
        let ring_a = (96 + (shard_n as i32) * 38).clamp(110, 226) as u8;
        let mut prev: Option<([Fixed; 3], Point)> = None;
        let mut first: Option<([Fixed; 3], Point)> = None;
        for v in 0..6i32 {
            let a = Fixed::from_int((v * 60 + spin_deg) % 360);
            let wpt = [
                fixed(m.x) + Fixed::cos_deg(a) * hex_r,
                Fixed::from_int(24),
                fixed(m.y) + Fixed::sin_deg(a) * hex_r,
            ];
            let cur = project(cam, view, wpt).map(|pt| (wpt, pt));
            if v == 0 {
                first = cur;
            }
            if let (Some((w0, p0)), Some((w1, p1))) = (prev, cur) {
                p.with_segment_depth(cam, view, w0, w1, Fixed::ZERO, |p| {
                    p.line(
                        p0,
                        p1,
                        Color::rgba(42, 236, 148, ring_a / 2),
                        Fixed::from_int(6),
                    );
                    p.line(
                        p0,
                        p1,
                        Color::rgba(148, 255, 206, ring_a),
                        Fixed::from_int(2),
                    );
                });
            }
            prev = cur;
        }
        if let (Some((w0, p0)), Some((w1, p1))) = (prev, first) {
            p.with_segment_depth(cam, view, w0, w1, Fixed::ZERO, |p| {
                p.line(
                    p0,
                    p1,
                    Color::rgba(42, 236, 148, ring_a / 2),
                    Fixed::from_int(6),
                );
                p.line(
                    p0,
                    p1,
                    Color::rgba(148, 255, 206, ring_a),
                    Fixed::from_int(2),
                );
            });
        }
    }

    // 4. Shard-Break Shatter (`shard_break_flash > 0`, `shard_break_origin`):
    //    shattering emerald glass/crystal fragments + shockwave arc snapping into LegacyMonolith!
    if sim.boss_arena.shard_break_flash <= Fixed::ZERO {
        return;
    }
    let (ox, oy) = sim.boss_arena.shard_break_origin;
    if !sim.tower.live_at(ox, oy) {
        return;
    }
    let t = (sim.boss_arena.shard_break_flash / crate::sim::SHARD_BREAK_FLASH)
        .clamp(Fixed::ZERO, Fixed::ONE);
    let prog = Fixed::ONE - t;
    let a = (t * Fixed::from_int(250)).to_int().clamp(24, 250) as u8;
    let ink = Color::rgba(8, 28, 18, a);

    // 12 shattering emerald glass/crystal fragments bursting from the destroyed DbShard!
    for k in 0..12i32 {
        let ang = Fixed::from_int((k * 30 + 13) % 360);
        let dist_w = Fixed::from_int(12) + prog * Fixed::from_int(76 + (k % 3) * 24);
        let lift = Fixed::from_int(22 + (k % 4) * 5) + prog * Fixed::from_int(44)
            - prog * prog * Fixed::from_int(36);
        let wpt = [
            fixed(ox) + Fixed::cos_deg(ang) * dist_w,
            lift.max(Fixed::from_int(4)),
            fixed(oy) + Fixed::sin_deg(ang) * dist_w,
        ];
        if !p.occluded(wpt)
            && let Some(sp) = project(cam, view, wpt)
            && on_screen(view, sp)
        {
            let d = Fixed::from_int(if (k & 1) == 0 { 7 } else { 5 });
            let di = d - Fixed::from_int(2);
            p.with_world_depth(cam, wpt, Fixed::from_int(-4), |p| {
                p.quad(
                    [
                        Point::new(sp.x, sp.y - d),
                        Point::new(sp.x + d * Fixed::from_ratio(7, 10), sp.y),
                        Point::new(sp.x, sp.y + d),
                        Point::new(sp.x - d * Fixed::from_ratio(7, 10), sp.y),
                    ],
                    ink,
                );
                p.quad(
                    [
                        Point::new(sp.x, sp.y - di),
                        Point::new(sp.x + di * Fixed::from_ratio(7, 10), sp.y),
                        Point::new(sp.x, sp.y + di),
                        Point::new(sp.x - di * Fixed::from_ratio(7, 10), sp.y),
                    ],
                    match k % 3 {
                        0 => Color::rgba(228, 255, 244, a),
                        1 => Color::rgba(64, 252, 162, a),
                        _ => Color::rgba(32, 198, 122, a),
                    },
                );
            });
        }
    }

    let org_w = [fixed(ox), Fixed::from_int(24), fixed(oy)];
    if let Some(org) = project(cam, view, org_w)
        && on_screen(view, org)
    {
        let flare_f = ((clock_ms / 24) as usize) % crate::materials::FX_IMPACT_FRAMES;
        let sz = 44i32;
        p.with_world_depth(cam, org_w, Fixed::from_int(-14), |p| {
            crate::materials::with_impact_fx(true, flare_f, |tex| {
                p.blit_alpha(
                    Rect::new(
                        Fixed::from_int((org.x.to_int() & !1) - sz / 2),
                        Fixed::from_int((org.y.to_int() & !1) - sz / 2),
                        Fixed::from_int(sz),
                        Fixed::from_int(sz),
                    ),
                    tex,
                    a,
                );
            });
        });
    }

    // Emerald shockwave arc snapping from `shard_break_origin` straight into LegacyMonolith!
    if let Some(m) = monolith {
        let w1 = [fixed(m.x), Fixed::from_int(28), fixed(m.y)];
        if let (Some(p0), Some(p1)) = (project(cam, view, org_w), project(cam, view, w1)) {
            p.with_segment_depth(cam, view, org_w, w1, Fixed::from_int(-8), |p| {
                p.line(
                    p0,
                    p1,
                    Color::rgba(36, 232, 146, a / 2),
                    Fixed::from_int(14),
                );
                energy_tether(
                    p,
                    p0,
                    p1,
                    Color::rgba(72, 254, 168, a),
                    Color::rgba(236, 255, 246, a),
                    clock_ms,
                    193,
                );
                let u = (prog * Fixed::from_ratio(14, 10)).clamp(Fixed::ZERO, Fixed::ONE);
                let orb = Point::new(p0.x + (p1.x - p0.x) * u, p0.y + (p1.y - p0.y) * u);
                p.disc(orb, Fixed::from_int(10), Color::rgba(76, 255, 174, a));
                p.disc(orb, Fixed::from_int(5), Color::rgba(244, 255, 250, a));
            });
            if prog > Fixed::from_ratio(24, 100) {
                p.with_world_depth(cam, w1, -m.radius - Fixed::from_int(6), |p| {
                    let crack_r = Fixed::from_int(16) + prog * Fixed::from_int(42);
                    p.soft_ring(
                        p1,
                        crack_r,
                        Color::rgba(72, 254, 168, a),
                        Fixed::from_int(3),
                    );
                    p.soft_ring(
                        p1,
                        (crack_r * Fixed::from_ratio(65, 100)).max(Fixed::from_int(8)),
                        Color::rgba(236, 255, 246, a),
                        Fixed::from_int(2),
                    );
                });
            }
        }
    }
}

/// Physical zero-text Mechanic-Shell Armor Halo: orbiting crystalline/hexagonal armor shield
/// pips (`1..=stacks.min(5)`) around any Boss fortified by live counterplay nodes
/// (MilkFrogKing totems -> Gold, ScopeCreep notes -> Amber, Brood eggs -> Violet, etc.).
fn paint_boss_mechanic_shell_halo(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    e: &crate::sim::Enemy,
    stacks: u8,
    clock_ms: u64,
) {
    use crate::data::EnemyId;
    use crate::sim::BossRole;

    let pips = i32::from(stacks.min(5));
    if pips <= 0 {
        return;
    }
    let (fill_col, hi_col, rim_col, ring_col) = match (e.boss_role, e.kind) {
        (BossRole::Standard, EnemyId::MilkFrogKing) => (
            Color::rgba(255, 224, 78, 242),
            Color::rgba(255, 252, 214, 250),
            Color::rgba(42, 28, 10, 236),
            Color::rgba(255, 214, 72, 108),
        ),
        (BossRole::Standard, EnemyId::ScopeCreep) => (
            Color::rgba(255, 184, 58, 242),
            Color::rgba(255, 244, 178, 250),
            Color::rgba(46, 24, 10, 236),
            Color::rgba(255, 182, 62, 108),
        ),
        (BossRole::Standard, EnemyId::Brood) => (
            Color::rgba(198, 98, 255, 242),
            Color::rgba(244, 212, 255, 250),
            Color::rgba(26, 8, 42, 236),
            Color::rgba(192, 92, 255, 108),
        ),
        (BossRole::Standard, EnemyId::PieChartOverlord) => (
            Color::rgba(88, 240, 255, 240),
            Color::rgba(255, 248, 204, 248),
            Color::rgba(14, 26, 44, 234),
            Color::rgba(92, 238, 255, 104),
        ),
        (BossRole::LegacyMonolith, _) => (
            Color::rgba(64, 246, 162, 242),
            Color::rgba(228, 255, 242, 250),
            Color::rgba(10, 30, 20, 236),
            Color::rgba(58, 238, 154, 108),
        ),
        _ => (
            Color::rgba(255, 198, 72, 240),
            Color::rgba(255, 246, 202, 248),
            Color::rgba(36, 10, 18, 234),
            Color::rgba(255, 92, 98, 104),
        ),
    };

    let orbit_r = e.radius + Fixed::from_int(14);
    let spin_deg = ((clock_ms / 14) % 360) as i32;
    let waist_y = Fixed::from_int(22);

    // 1. Subtle orbiting armor-shell energy ring hugging the Boss's silhouette.
    let mut prev: Option<([Fixed; 3], Point)> = None;
    let mut first: Option<([Fixed; 3], Point)> = None;
    for seg in 0..16i32 {
        let a = Fixed::from_int((seg * 22 + spin_deg) % 360);
        let wpt = [
            fixed(e.x) + Fixed::cos_deg(a) * orbit_r,
            waist_y,
            fixed(e.y) + Fixed::sin_deg(a) * orbit_r,
        ];
        let cur = project(cam, view, wpt).map(|pt| (wpt, pt));
        if seg == 0 {
            first = cur;
        }
        if let (Some((w0, p0)), Some((w1, p1))) = (prev, cur) {
            p.with_segment_depth(cam, view, w0, w1, Fixed::ZERO, |p| {
                p.line(p0, p1, ring_col, Fixed::from_int(2));
            });
        }
        prev = cur;
    }
    if let (Some((w0, p0)), Some((w1, p1))) = (prev, first) {
        p.with_segment_depth(cam, view, w0, w1, Fixed::ZERO, |p| {
            p.line(p0, p1, ring_col, Fixed::from_int(2));
        });
    }

    // 2. `1..=5` orbiting dark-outlined hexagonal/crystalline armor shield pips!
    let step_deg = 360 / pips;
    for k in 0..pips {
        let ang = Fixed::from_int((spin_deg + k * step_deg) % 360);
        let bob = Fixed::sin_deg(Fixed::from_int(((clock_ms / 9) as i32 + k * 72) % 360))
            * Fixed::from_int(3);
        let wpt = [
            fixed(e.x) + Fixed::cos_deg(ang) * orbit_r,
            waist_y + bob,
            fixed(e.y) + Fixed::sin_deg(ang) * orbit_r,
        ];
        if !p.occluded(wpt)
            && let Some(pt) = project(cam, view, wpt)
            && on_screen(view, pt)
        {
            let x = pt.x;
            let y = pt.y;
            let ho = Fixed::from_int(7);
            let wo = Fixed::from_int(6);
            let hi = Fixed::from_int(5);
            let wi = Fixed::from_int(4);
            p.with_world_depth(cam, wpt, Fixed::from_int(-2), |p| {
                // Dark pixel outline hexagonal shield plate!
                p.quad(
                    [
                        Point::new(x, y - ho),
                        Point::new(x + wo, y - Fixed::from_int(2)),
                        Point::new(x + wo, y + Fixed::from_int(2)),
                        Point::new(x - wo, y + Fixed::from_int(2)),
                    ],
                    rim_col,
                );
                p.quad(
                    [
                        Point::new(x - wo, y - Fixed::from_int(2)),
                        Point::new(x + wo, y - Fixed::from_int(2)),
                        Point::new(x + wo, y + Fixed::from_int(2)),
                        Point::new(x, y + ho),
                    ],
                    rim_col,
                );
                // Crystalline shield body (accent color)!
                p.quad(
                    [
                        Point::new(x, y - hi),
                        Point::new(x + wi, y),
                        Point::new(x, y + hi),
                        Point::new(x - wi, y),
                    ],
                    fill_col,
                );
                // Crisp upper-left crystalline specular glint!
                let gx = (x.to_int() & !1) - 2;
                let gy = (y.to_int() & !1) - 2;
                p.fill(
                    Rect::new(
                        Fixed::from_int(gx),
                        Fixed::from_int(gy),
                        Fixed::from_int(4),
                        Fixed::from_int(2),
                    ),
                    hi_col,
                    Fixed::ZERO,
                );
            });
        }
    }
}

/// 2D Blueprint Mode passive: subtle graze-perception ring around the player's
/// feet during active combat that lights up warm gold whenever an enemy shot
/// enters the Just Dodge window.
fn blueprint_graze_ring(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &crate::sim::Sim,
) {
    if !sim.player.alive {
        return;
    }
    let has_enemy_shot = sim.projectiles.iter().any(|pr| !pr.from_player);
    if !has_enemy_shot {
        return;
    }
    let px = sim.player.x;
    let py = sim.player.y;
    let base = [fixed(px), Fixed::from_int(2), fixed(py)];
    let Some(center) = project(cam, view, base) else {
        return;
    };
    let world_r = sim.player.radius + Fixed::from_int(26);
    let alert_r = world_r + Fixed::from_int(16);
    let hot = sim.projectiles.iter().any(|pr| {
        if pr.from_player {
            return false;
        }
        let dx = pr.x - px;
        let dy = pr.y - py;
        dx.abs() <= alert_r && dy.abs() <= alert_r && dx * dx + dy * dy <= alert_r * alert_r
    });
    let r = radius_px(cam, view, base, fixed(world_r));
    let squash = Fixed::sin_deg(cam.pitch_deg).max(Fixed::from_ratio(34, 100));
    let color = if hot {
        Color::rgba(255, 224, 96, 195)
    } else {
        Color::rgba(92, 224, 248, 54)
    };
    p.soft_ring_ellipse(
        center,
        r,
        r * squash,
        color,
        Fixed::from_int(if hot { 2 } else { 1 }),
    );
}

/// Ground-plane synergy FX painted strictly below the 3D hero & enemies
/// (dash afterimages, feet auras, tainted glyph halo, debt overflow floor rings, black holes).
fn synergy_ground_fx(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &crate::sim::Sim,
    clock_ms: u64,
) {
    let pad_squash = Fixed::sin_deg(cam.pitch_deg).max(Fixed::from_ratio(34, 100));
    // 1. Panic Dash golden pixel speed-ring + directional velocity chevron afterimages!
    let p_screen = project(
        cam,
        view,
        [fixed(sim.player.x), fixed(4.0), fixed(sim.player.y)],
    );
    for (idx, &(ax, ay, life)) in sim.dash.afterimages.iter().enumerate() {
        if life <= Fixed::ZERO {
            continue;
        }
        let base = [fixed(ax), fixed(4.0), fixed(ay)];
        if let Some(c) = project(cam, view, base)
            && on_screen(view, c)
        {
            let r = radius_px(cam, view, base, Fixed::from_int(15));
            let alpha = ((life * Fixed::from_int(420)).to_int()).clamp(36, 210) as u8;
            let ry = r * pad_squash;
            p.ellipse(
                c,
                r * Fixed::from_ratio(8, 10),
                ry * Fixed::from_ratio(8, 10),
                Color::rgba(255, 194, 58, alpha / 3),
            );
            p.pixel_ring_ellipse(
                c,
                r,
                ry,
                Color::rgba(255, 218, 92, alpha),
                Fixed::from_int(2),
            );
            // Directional golden pixel velocity chevron pointing toward the dashing hero!
            if let Some(ps) = p_screen {
                let d = norm([ps.x - c.x, ps.y - c.y]);
                let prp = [-d[1], d[0]];
                let tip = Point::new(
                    c.x + d[0] * r * Fixed::from_ratio(85, 100),
                    c.y + d[1] * r * Fixed::from_ratio(85, 100),
                );
                let wing1 = Point::new(
                    c.x - d[0] * r * Fixed::from_ratio(35, 100)
                        + prp[0] * r * Fixed::from_ratio(65, 100),
                    c.y - d[1] * r * Fixed::from_ratio(35, 100)
                        + prp[1] * r * Fixed::from_ratio(65, 100),
                );
                let wing2 = Point::new(
                    c.x - d[0] * r * Fixed::from_ratio(35, 100)
                        - prp[0] * r * Fixed::from_ratio(65, 100),
                    c.y - d[1] * r * Fixed::from_ratio(35, 100)
                        - prp[1] * r * Fixed::from_ratio(65, 100),
                );
                let chev_col = Color::rgba(255, 244, 178, alpha);
                p.line(wing1, tip, chev_col, Fixed::from_int(3));
                p.line(tip, wing2, chev_col, Fixed::from_int(3));
                // Crisp 2x2 golden dash spark pip trailing behind the chevron.
                let sx = (c.x - d[0] * r
                    + prp[0] * Fixed::from_int(if idx & 1 == 0 { 4 } else { -4 }))
                .to_int()
                    & !1;
                let sy = (c.y - d[1] * r
                    + prp[1] * Fixed::from_int(if idx & 1 == 0 { 4 } else { -4 }))
                .to_int()
                    & !1;
                p.fill(
                    Rect::new(
                        Fixed::from_int(sx),
                        Fixed::from_int(sy),
                        Fixed::from_int(4),
                        Fixed::from_int(4),
                    ),
                    Color::rgba(255, 250, 214, alpha),
                    Fixed::ZERO,
                );
            }
        }
    }

    // 2. World-locked feet-level player auras (Rollback Shield, 8-petal Zen Lotus, Resign,
    //    Root Mode, Tainted Halo, Debt Overflow scanline ring).
    arena_sigils::paint_player_auras(p, cam, view, sim, clock_ms);

    // 3. Tactical floor pads for Punch-In Decoy & Docker-compose Turrets (strictly under sprites).
    if sim.active.decoy.active {
        let base = [
            fixed(sim.active.decoy.x),
            fixed(2.0),
            fixed(sim.active.decoy.y),
        ];
        if let Some(c) = project(cam, view, base)
            && on_screen(view, c)
        {
            let r = radius_px(cam, view, base, Fixed::from_int(22));
            pixel_floor_pad(p, c, r, r * pad_squash, Color::rgba(116, 232, 156, 195), 2);
        }
    }
    for t in &sim.active.turrets {
        if !t.active || !sim.tower.live_at(t.x, t.y) {
            continue;
        }
        let base = [fixed(t.x), fixed(2.0), fixed(t.y)];
        if let Some(c) = project(cam, view, base)
            && on_screen(view, c)
        {
            let r = radius_px(cam, view, base, Fixed::from_int(16));
            pixel_floor_pad(p, c, r, r * pad_squash, Color::rgba(92, 214, 255, 205), 2);
        }
    }

    // 4. GC Singularity black holes: world-locked jagged rift fissure + 12-frame pixel vortex!
    let v_frame = ((clock_ms / 33) as usize) % crate::materials::FX_VORTEX_FRAMES;
    for bh in &sim.black_holes {
        if !bh.active || !sim.tower.live_at(bh.x, bh.y) {
            continue;
        }
        mobility::paint_rift_fissure_shader(
            p,
            cam,
            view,
            sim,
            f64::from(bh.x.to_f32()),
            f64::from(bh.y.to_f32()),
            f64::from(bh.radius.to_f32()) * 0.92,
            0.85,
            true,
            clock_ms,
        );
        let base = [fixed(bh.x), fixed(2.0), fixed(bh.y)];
        if let Some(c) = project(cam, view, base)
            && on_screen(view, c)
        {
            let outer = radius_px(cam, view, base, fixed(bh.radius));
            let vw = (((outer * Fixed::from_ratio(165, 100)).to_int() + 1) & !1).clamp(42, 148);
            let vh = (((Fixed::from_int(vw) * pad_squash).to_int() + 1) & !1).clamp(24, 148);
            let cx = c.x.to_int() & !1;
            let cy = c.y.to_int() & !1;
            crate::materials::with_pixel_fx(crate::materials::FX_VORTEX_BASE + v_frame, |tex| {
                p.blit(
                    Rect::new(
                        Fixed::from_int(cx - vw / 2),
                        Fixed::from_int(cy - vh / 2),
                        Fixed::from_int(vw),
                        Fixed::from_int(vh),
                    ),
                    tex,
                );
            });
            let spin = ((clock_ms / 14) % 360) as i32;
            for k in 0..6i32 {
                let phase = ((clock_ms as i32 / 24) + k * 17) % 60;
                let pull = Fixed::from_ratio(95 - phase, 100);
                let ang = Fixed::from_int((spin + k * 60 + phase * 3) % 360);
                let d = fixed(bh.radius) * pull;
                if let Some(sp) = project(
                    cam,
                    view,
                    [
                        base[0] + Fixed::cos_deg(ang) * d,
                        Fixed::from_int(3),
                        base[2] + Fixed::sin_deg(ang) * d,
                    ],
                ) {
                    let sx = sp.x.to_int() & !1;
                    let sy = sp.y.to_int() & !1;
                    let col = if (k & 1) == 0 {
                        Color::rgba(255, 224, 118, 232)
                    } else {
                        Color::rgba(218, 134, 255, 222)
                    };
                    p.fill(
                        Rect::new(
                            Fixed::from_int(sx - 2),
                            Fixed::from_int(sy - 2),
                            Fixed::from_int(6),
                            Fixed::from_int(6),
                        ),
                        Color::rgba(16, 6, 30, 190),
                        Fixed::ZERO,
                    );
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
        }
    }
}

/// Elevated synergy FX painted above the 3D stage (rising 70%+ debt sparks,
/// Punch-In Decoy, Docker turrets, Pointer Bus arcs, CherryGhost drone, aim reticle).
fn synergy_airborne_fx(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &crate::sim::Sim,
    clock_ms: u64,
) {
    // 1. 70%–100% Tech Debt overheating rising crimson-magenta glitch sparks around player.
    let pbase = [fixed(sim.player.x), fixed(4.0), fixed(sim.player.y)];
    if sim.debt.pct >= 70 && project(cam, view, pbase).is_some() {
        let overflow = sim.debt.pct >= 100;
        let spin = ((clock_ms / 14) % 360) as i32;
        let motes = if overflow { 6 } else { 4 };
        for k in 0..motes {
            let ang = Fixed::from_int((spin + k * (360 / motes)) % 360);
            let lift_t = (clock_ms as i32 / 22 + k * 19) % 44;
            let orbit = Fixed::from_int(if overflow { 28 } else { 24 });
            let world_pt = [
                pbase[0] + Fixed::cos_deg(ang) * orbit,
                Fixed::from_int(4 + lift_t),
                pbase[2] + Fixed::sin_deg(ang) * orbit,
            ];
            if let Some(sp) = project(cam, view, world_pt)
                && !p.occluded(world_pt)
            {
                let col = if (k & 1) == 0 {
                    Color::rgba(255, 62, 108, if overflow { 235 } else { 185 })
                } else {
                    Color::rgba(218, 68, 255, if overflow { 220 } else { 165 })
                };
                let sz = if overflow { 4i32 } else { 2i32 };
                let sx = (sp.x.to_int() & !1) - sz / 2;
                let sy = (sp.y.to_int() & !1) - sz / 2;
                p.with_world_depth(cam, world_pt, Fixed::from_int(-2), |p| {
                    p.fill(
                        Rect::new(
                            Fixed::from_int(sx - 2),
                            Fixed::from_int(sy - 2),
                            Fixed::from_int(sz + 4),
                            Fixed::from_int(sz + 4),
                        ),
                        Color::rgba(22, 8, 24, 195),
                        Fixed::ZERO,
                    );
                    p.fill(
                        Rect::new(
                            Fixed::from_int(sx),
                            Fixed::from_int(sy),
                            Fixed::from_int(sz),
                            Fixed::from_int(sz),
                        ),
                        col,
                        Fixed::ZERO,
                    );
                });
            }
        }
    }

    // 2. Punch-In Hologram Decoy standee (`pixel_fx.mirx`).
    if sim.active.decoy.active {
        let bob =
            Fixed::sin_deg(Fixed::from_int(((clock_ms / 10) % 360) as i32)) * Fixed::from_int(2);
        let base = [
            fixed(sim.active.decoy.x),
            fixed(12.0) + bob,
            fixed(sim.active.decoy.y),
        ];
        if let Some(c) = project(cam, view, base)
            && on_screen(view, c)
        {
            let r = radius_px(cam, view, base, Fixed::from_int(18));
            let sz = (((r * Fixed::from_ratio(22, 10)).to_int() + 1) & !1).clamp(24, 52);
            let sx = (c.x.to_int() & !1) - sz / 2;
            let sy = (c.y.to_int() & !1) - sz / 2;
            p.with_world_depth(cam, base, Fixed::from_int(-10), |p| {
                crate::materials::with_pixel_fx(crate::materials::FX_TACTICAL_DECOY, |tex| {
                    p.blit(
                        Rect::new(
                            Fixed::from_int(sx),
                            Fixed::from_int(sy),
                            Fixed::from_int(sz),
                            Fixed::from_int(sz),
                        ),
                        tex,
                    );
                });
            });
        }
    }

    // 3. Docker-compose worker mini-turrets (`pixel_fx.mirx`).
    for t in &sim.active.turrets {
        if !t.active || !sim.tower.live_at(t.x, t.y) {
            continue;
        }
        let base = [fixed(t.x), fixed(10.0), fixed(t.y)];
        if p.occluded(base) {
            continue;
        }
        if let Some(c) = project(cam, view, base)
            && on_screen(view, c)
        {
            let r = radius_px(cam, view, base, Fixed::from_int(14));
            let sz = (((r * Fixed::from_ratio(22, 10)).to_int() + 1) & !1).clamp(22, 46);
            let sx = (c.x.to_int() & !1) - sz / 2;
            let sy = (c.y.to_int() & !1) - sz / 2;
            p.with_world_depth(cam, base, Fixed::from_int(-8), |p| {
                crate::materials::with_pixel_fx(crate::materials::FX_TACTICAL_TURRET, |tex| {
                    p.blit(
                        Rect::new(
                            Fixed::from_int(sx),
                            Fixed::from_int(sy),
                            Fixed::from_int(sz),
                            Fixed::from_int(sz),
                        ),
                        tex,
                    );
                });
            });
        }
    }

    // 4. Pointer Bus high-voltage arcs between live bullets (O(16) bounded).
    for (ai, arc) in sim.pointer_arcs[..sim.pointer_arc_n].iter().enumerate() {
        let w0 = [fixed(arc.x0), fixed(6.0), fixed(arc.y0)];
        let w1 = [fixed(arc.x1), fixed(6.0), fixed(arc.y1)];
        let p0 = project(cam, view, w0);
        let p1 = project(cam, view, w1);
        if let (Some(a), Some(b)) = (p0, p1) {
            p.with_segment_depth(cam, view, w0, w1, Fixed::from_int(-4), |p| {
                energy_tether(
                    p,
                    a,
                    b,
                    Color::rgba(72, 214, 255, 195),
                    Color::rgba(242, 252, 255, 245),
                    clock_ms,
                    (ai as u32).wrapping_add(73),
                );
            });
        }
    }

    // 7. `git cherry-pick` floating holographic phantom weapon drone orbiting the player.
    if sim.active.cherry_ghost.active && sim.player.alive {
        let spin = Fixed::from_int(((clock_ms / 12) % 360) as i32);
        let bob = Fixed::sin_deg(spin * 2) * Fixed::from_int(3);
        let gx = fixed(sim.player.x) + Fixed::cos_deg(spin) * Fixed::from_int(34);
        let gz = fixed(sim.player.y) + Fixed::sin_deg(spin) * Fixed::from_int(34);
        let gpos = [gx, Fixed::from_int(22) + bob, gz];
        if let Some(gc) = project(cam, view, gpos)
            && !p.occluded(gpos)
            && on_screen(view, gc)
        {
            let pw = [
                fixed(sim.player.x),
                Fixed::from_int(16),
                fixed(sim.player.y),
            ];
            if let Some(ps) = project(cam, view, pw) {
                p.with_segment_depth(cam, view, pw, gpos, Fixed::from_int(-4), |p| {
                    energy_tether(
                        p,
                        ps,
                        gc,
                        Color::rgba(138, 184, 255, 96),
                        Color::rgba(196, 244, 255, 185),
                        clock_ms,
                        99,
                    );
                });
            }
            let r = radius_px(cam, view, gpos, Fixed::from_int(10))
                .clamp(Fixed::from_int(6), Fixed::from_int(14));
            let ro = r + Fixed::from_int(2);
            p.with_world_depth(cam, gpos, Fixed::from_int(-6), |p| {
                p.soft_ring(
                    gc,
                    r * Fixed::from_ratio(145, 100),
                    Color::rgba(182, 118, 255, 185),
                    Fixed::from_int(2),
                );
                // Dark pixel ink backing behind the faceted cyan holographic prism!
                p.quad(
                    [
                        Point::new(gc.x, gc.y - ro),
                        Point::new(gc.x + ro, gc.y),
                        Point::new(gc.x, gc.y + ro),
                        Point::new(gc.x - ro, gc.y),
                    ],
                    Color::rgba(14, 14, 26, 235),
                );
                p.quad(
                    [
                        Point::new(gc.x, gc.y - r),
                        Point::new(gc.x + r, gc.y),
                        Point::new(gc.x, gc.y + r),
                        Point::new(gc.x - r, gc.y),
                    ],
                    Color::rgba(88, 238, 255, 238),
                );
                // Upper-left bright facet specular highlight
                p.quad(
                    [
                        Point::new(gc.x, gc.y - r),
                        Point::new(gc.x, gc.y),
                        Point::new(gc.x - r, gc.y),
                        Point::new(gc.x, gc.y - r),
                    ],
                    Color::rgba(218, 252, 255, 175),
                );
                p.fill(
                    Rect::new(
                        Fixed::from_int((gc.x.to_int() & !1) - 2),
                        Fixed::from_int((gc.y.to_int() & !1) - 2),
                        Fixed::from_int(4),
                        Fixed::from_int(4),
                    ),
                    Color::rgba(255, 255, 255, 248),
                    Fixed::ZERO,
                );
                // Crisp 0-radius pixel remaining ghost duration micro-bar (`0..15s`)
                let frac = (sim.active.cherry_ghost.timer / Fixed::from_int(15))
                    .clamp(Fixed::ZERO, Fixed::ONE);
                let bw = Fixed::from_int(24);
                let bx = (gc.x.to_int() & !1) - 12;
                let by = (gc.y - r - Fixed::from_int(9)).to_int() & !1;
                p.fill(
                    Rect::new(
                        Fixed::from_int(bx - 1),
                        Fixed::from_int(by - 1),
                        bw + Fixed::from_int(2),
                        Fixed::from_int(5),
                    ),
                    Color::rgba(10, 12, 22, 225),
                    Fixed::ZERO,
                );
                p.fill(
                    Rect::new(
                        Fixed::from_int(bx),
                        Fixed::from_int(by),
                        bw * frac,
                        Fixed::from_int(3),
                    ),
                    Color::rgba(116, 244, 255, 245),
                    Fixed::ZERO,
                );
            });
        }
    }
}

/// 3D over-the-shoulder center aim bracket — painted outside
/// `p.with_alpha_scale(friendly_alpha)` so lowering Friendly VFX Opacity never
/// dims the aiming reticle.
fn third_person_aim_bracket(
    p: &mut ArenaPainter<'_, '_>,
    view: Rect,
    sim: &crate::sim::Sim,
    third_person: bool,
) {
    if third_person
        && sim.active.aim_mode == crate::sim::AimMode::Auto
        && sim.phase == crate::sim::Phase::Arena
        && sim.player.alive
    {
        // Subtle 3D over-the-shoulder center aim bracket (brightens when a Boss is live).
        let cx = view.x + view.w * Fixed::HALF;
        let cy = view.y + view.h * Fixed::from_ratio(44, 100);
        let d = Fixed::from_int(12);
        let arm = Fixed::from_int(5);
        let col = if sim.boss_uid.is_some() {
            Color::rgba(92, 242, 255, 168)
        } else {
            Color::rgba(196, 232, 250, 112)
        };
        // Top-left & bottom-right L-brackets for zero visual clutter
        p.line(
            Point::new(cx - d, cy - d),
            Point::new(cx - d + arm, cy - d),
            col,
            Fixed::ONE,
        );
        p.line(
            Point::new(cx - d, cy - d),
            Point::new(cx - d, cy - d + arm),
            col,
            Fixed::ONE,
        );
        p.line(
            Point::new(cx + d, cy - d),
            Point::new(cx + d - arm, cy - d),
            col,
            Fixed::ONE,
        );
        p.line(
            Point::new(cx + d, cy - d),
            Point::new(cx + d, cy - d + arm),
            col,
            Fixed::ONE,
        );
        p.line(
            Point::new(cx - d, cy + d),
            Point::new(cx - d + arm, cy + d),
            col,
            Fixed::ONE,
        );
        p.line(
            Point::new(cx - d, cy + d),
            Point::new(cx - d, cy + d - arm),
            col,
            Fixed::ONE,
        );
        p.line(
            Point::new(cx + d, cy + d),
            Point::new(cx + d - arm, cy + d),
            col,
            Fixed::ONE,
        );
        p.line(
            Point::new(cx + d, cy + d),
            Point::new(cx + d, cy + d - arm),
            col,
            Fixed::ONE,
        );
        p.disc(Point::new(cx, cy), Fixed::ONE, col);
    }
}

fn intercept(sim: &crate::sim::Sim) -> Option<&Hazard> {
    sim.hazards
        .iter()
        .find(|h| matches!(h.kind, HazardKind::Intercept(_)))
}

/// A forward-facing camera can put the entire warning behind the player.
/// Anchor a danger symbol on that side of the hero, away from the controls.
fn intercept_bearing(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    player: &crate::sim::Player,
    h: &Hazard,
) {
    let f = Fixed::from_int;
    let target = [h.x, Fixed::ZERO, h.y];
    let area = crate::ui::safe_area::current();
    if let Some(at) = project(cam, view, target)
        && at.x >= view.x + f(area.left + 24)
        && at.x < view.x + view.w - f(area.right + 24)
        && at.y >= view.y + f(area.top + 24)
        && at.y < view.y + view.h - f(area.bottom + 24)
        && !p.occluded(target)
    {
        return;
    }
    let Some(hero) = project(cam, view, [player.x, f(12), player.y]) else {
        return;
    };
    let Some((dx, dy)) = route_bearing(cam, h.x - player.x, h.y - player.y) else {
        return;
    };
    let reach = (view.h / 6).clamp(f(36), f(78));
    let x0 = view.x + f(area.left + 16);
    let y0 = view.y + f(area.top + 16);
    let x1 = view.x + view.w - f(area.right + 16);
    let y1 = view.y + view.h - f(area.bottom + 16);
    if x0 > x1 || y0 > y1 {
        return;
    }
    let at = Point::new(
        (hero.x + dx * reach).clamp(x0, x1),
        (hero.y + dy * reach).clamp(y0, y1),
    );
    let point = |x, y| Point::new(at.x + f(x), at.y + f(y));
    for (r, ink) in [(14, Color::rgb(65, 16, 34)), (11, Color::rgb(232, 48, 54))] {
        p.quad([point(0, -r), point(r, 0), point(0, r), point(-r, 0)], ink);
    }
    let hot = Color::rgb(255, 247, 191);
    p.line(point(0, -6), point(0, 1), hot, f(3));
    p.disc(point(0, 5), f(2), hot);
}

const MAX_HAZARD_SLOTS: usize = 24;

/// True when world coordinate `(x, y)` lies in the hero's current room (or
/// unconditionally outside Tower mode). Used to bypass raw-wall `p.occluded()`
/// hard culling for same-room hostile projectiles and lethal hazards without
/// spoiling adjacent rooms.
#[inline]
fn in_hero_room(sim: &crate::sim::Sim, x: Fixed, y: Fixed) -> bool {
    !sim.tower.active || sim.tower.room_at(x, y) == Some(usize::from(sim.tower.current_room))
}

/// Lethality priority tier for the 24-slot hazard telegraph budget:
/// - Tier 0: `Intercept` (guaranteed top priority)
/// - Tier 1: `Explosion`, `Slam`, `BossRing`, `Field`, `sky.is_some()`, `palm`
/// - Tier 2: `Spore`, `Laugh`
/// - Tier 3: `Spawn` (remaining slots only)
#[inline]
fn hazard_priority_tier(h: &Hazard) -> u8 {
    if matches!(h.kind, HazardKind::Intercept(_)) {
        0
    } else if h.sky.is_some()
        || h.palm
        || matches!(
            h.kind,
            HazardKind::Explosion | HazardKind::Slam | HazardKind::BossRing | HazardKind::Field(_)
        )
    {
        1
    } else if matches!(h.kind, HazardKind::Spore | HazardKind::Laugh) {
        2
    } else {
        3
    }
}

/// Zero-allocation stack-bucketed selection of up to `MAX_HAZARD_SLOTS`
/// hazard indices ordered by `hazard_priority_tier`.
fn collect_prioritized_hazards(
    hazards: &[Hazard],
    mut eligible: impl FnMut(&Hazard) -> bool,
) -> ([usize; MAX_HAZARD_SLOTS], usize) {
    let mut buckets = [[0usize; MAX_HAZARD_SLOTS]; 4];
    let mut lens = [0usize; 4];
    for (idx, h) in hazards.iter().enumerate() {
        if !eligible(h) {
            continue;
        }
        let tier = usize::from(hazard_priority_tier(h));
        let n = lens[tier];
        if n < MAX_HAZARD_SLOTS {
            buckets[tier][n] = idx;
            lens[tier] = n + 1;
        }
    }
    let mut out = [0usize; MAX_HAZARD_SLOTS];
    let mut count = 0usize;
    for tier in 0..4 {
        let take = lens[tier].min(MAX_HAZARD_SLOTS - count);
        out[count..count + take].copy_from_slice(&buckets[tier][..take]);
        count += take;
        if count == MAX_HAZARD_SLOTS {
            break;
        }
    }
    (out, count)
}

/// Ground-plane hazard telegraphs (painted strictly below 3D actors using exact
/// `0.6` texel/world floor unprojection with dark-outlined segmented danger rims,
/// Bayer-dithered inner fill waves, and per-kind pixel sigils).
fn hazards_ground(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &crate::sim::Sim,
    clock_ms: u64,
) {
    let spin = (clock_ms as f64) * 0.0028;
    let pad_squash = Fixed::sin_deg(cam.pitch_deg).max(Fixed::from_ratio(34, 100));
    let golem_active = sim.enemies.iter().any(|e| {
        e.alive
            && e.boss_role == crate::sim::BossRole::Standard
            && e.kind == crate::data::EnemyId::Golem
    });
    let (slots, count) = collect_prioritized_hazards(&sim.hazards, |hazard| {
        if !sim.tower.live_at(hazard.x, hazard.y)
            || hazard.palm
            || matches!(hazard.kind, HazardKind::Intercept(_) | HazardKind::Field(_))
        {
            return false;
        }
        let base = [fixed(hazard.x), Fixed::ZERO, fixed(hazard.y)];
        project(cam, view, base).is_some_and(|center| on_screen(view, center))
    });
    for &idx in &slots[..count] {
        let hazard = &sim.hazards[idx];
        let base = [fixed(hazard.x), Fixed::ZERO, fixed(hazard.y)];
        let Some(center) = project(cam, view, base) else {
            continue;
        };
        let left = if hazard.total > Fixed::ZERO {
            (hazard.delay / hazard.total).clamp(Fixed::ZERO, Fixed::ONE)
        } else {
            Fixed::ZERO
        };
        let prog = (Fixed::ONE - left).to_f32() as f64;
        let cx = f64::from(hazard.x.to_f32());
        let cz = f64::from(hazard.y.to_f32());
        let r_w = f64::from(hazard.radius.to_f32()).max(8.0);
        let r_t = (r_w * floor_shader::TEX_PER_WORLD).max(5.0);
        let inv_r_t = 1.0 / r_t;

        if let Some(kind) = hazard.sky {
            let sc = sky::sky_color(kind);
            let heat = (prog * 88.0) as i32;
            let rim_rgb = [
                255u8,
                (198 - heat).clamp(84, 240) as u8,
                (108 - heat / 2).clamp(48, 160) as u8,
            ];
            let tint_rgb = [sc.r, sc.g, sc.b];
            let shadow_rn = 0.24 + prog * 0.56;
            floor_shader::shade_floor_disc(p, cam, view, sim, cx, cz, r_w + 6.0, 2.0, |wx, wz| {
                let tx = ((wx - cx) * floor_shader::TEX_PER_WORLD).floor() as i32;
                let tz = ((wz - cz) * floor_shader::TEX_PER_WORLD).floor() as i32;
                let sx = f64::from(tx) + 0.5;
                let sz = f64::from(tz) + 0.5;
                let dist = (sx * sx + sz * sz).sqrt();
                let rn = dist * inv_r_t;
                if rn > 1.14 {
                    return [0, 0, 0, 0];
                }
                let bayer = floor_shader::bayer_at(tx, tz);

                // Dark ground curb outside exact impact radius.
                if rn > 1.0 {
                    let d = (rn - 1.0) / 0.14;
                    return if (((1.0 - d) * 11.0) as i32) > bayer {
                        [22, 9, 18, 148]
                    } else {
                        [0, 0, 0, 0]
                    };
                }

                // Stationary dark-outlined segmented impact rim that heats from gold -> crimson.
                if rn > 0.85 {
                    if rn > 0.95 || rn < 0.88 {
                        return [26, 9, 20, 240];
                    }
                    let ang = sz.atan2(sx);
                    let seg = ((ang * 6.0 / core::f64::consts::PI).rem_euclid(1.0)) < 0.82;
                    return if seg {
                        [rim_rgb[0], rim_rgb[1], rim_rgb[2], 242]
                    } else {
                        [76, 22, 36, 198]
                    };
                }

                // Expanding hot warning wave crest right at `rn ≈ prog`.
                let wave_d = (rn - prog).abs();
                if prog > 0.08 && wave_d < 0.095 {
                    return if wave_d < 0.045 {
                        [255, 244, 194, 236]
                    } else {
                        [rim_rgb[0], rim_rgb[1], rim_rgb[2], 195]
                    };
                }

                // Crisp 1-texel pixel target crosshairs at the impact bullseye.
                if (sx.abs() < 0.9 && sz.abs() < 4.5) || (sz.abs() < 0.9 && sx.abs() < 4.5) {
                    return [255, 236, 172, 224];
                }

                // Growing Bayer-dithered falling payload cast shadow + color-tinted danger fill.
                let sh_y = sz * 1.18;
                let sh_rn = (sx * sx + sh_y * sh_y).sqrt() * inv_r_t;
                if sh_rn < shadow_rn {
                    let sh_cut = ((1.0 - sh_rn / shadow_rn.max(0.05)) * (8.0 + prog * 9.0)) as i32;
                    if sh_cut > bayer {
                        return [14, 10, 18, 178];
                    }
                }
                if rn <= prog {
                    let cut = (4.5 + prog * 6.5) as i32;
                    if cut > bayer {
                        [tint_rgb[0], tint_rgb[1], tint_rgb[2], 112]
                    } else {
                        [tint_rgb[0] / 2, tint_rgb[1] / 2, tint_rgb[2] / 2, 54]
                    }
                } else if bayer < 4 {
                    [tint_rgb[0], tint_rgb[1], tint_rgb[2], 52]
                } else {
                    [0, 0, 0, 0]
                }
            });
        } else {
            let (rim_rgb, fill_rgb, dark_rgb, motif): ([u8; 3], [u8; 3], [u8; 3], u8) =
                match hazard.kind {
                    HazardKind::Spawn(_, true) if hazard.prop_ambush => {
                        ([255, 206, 62], [232, 126, 28], [40, 18, 10], 5)
                    }
                    HazardKind::Spawn(_, false) if hazard.prop_ambush => {
                        ([255, 118, 52], [224, 52, 42], [38, 10, 14], 5)
                    }
                    HazardKind::Spawn(_, true) => ([238, 128, 255], [176, 56, 228], [26, 9, 42], 1),
                    HazardKind::Spawn(_, false) => ([255, 108, 86], [212, 46, 56], [28, 10, 18], 1),
                    HazardKind::Explosion => ([255, 176, 72], [238, 76, 48], [28, 10, 16], 2),
                    HazardKind::Slam if golem_active => {
                        ([255, 168, 52], [232, 74, 24], [34, 10, 12], 6)
                    }
                    HazardKind::Slam | HazardKind::Intercept(_) => {
                        ([255, 206, 104], [214, 124, 52], [28, 14, 18], 3)
                    }
                    HazardKind::Spore => ([196, 112, 248], [96, 36, 138], [22, 8, 34], 4),
                    HazardKind::BossRing => ([232, 126, 255], [168, 52, 226], [24, 8, 40], 1),
                    HazardKind::Laugh => ([255, 226, 116], [228, 152, 54], [28, 16, 14], 2),
                    HazardKind::Field(_) => continue,
                };
            let urgent = prog > 0.72;
            floor_shader::shade_floor_disc(p, cam, view, sim, cx, cz, r_w + 6.0, 2.0, |wx, wz| {
                let tx = ((wx - cx) * floor_shader::TEX_PER_WORLD).floor() as i32;
                let tz = ((wz - cz) * floor_shader::TEX_PER_WORLD).floor() as i32;
                let sx = f64::from(tx) + 0.5;
                let sz = f64::from(tz) + 0.5;
                let dist = (sx * sx + sz * sz).sqrt();
                let rn = dist * inv_r_t;
                if rn > 1.14 {
                    return [0, 0, 0, 0];
                }
                let bayer = floor_shader::bayer_at(tx, tz);

                if rn > 1.0 {
                    let d = (rn - 1.0) / 0.14;
                    return if (((1.0 - d) * 10.0) as i32) > bayer {
                        [dark_rgb[0], dark_rgb[1], dark_rgb[2], 140]
                    } else {
                        [0, 0, 0, 0]
                    };
                }

                // Crisp dark-outlined segmented outer boundary.
                if rn > 0.85 {
                    if rn > 0.95 || rn < 0.88 {
                        return [dark_rgb[0], dark_rgb[1], dark_rgb[2], 238];
                    }
                    let ang = sz.atan2(sx)
                        + if motif == 5 {
                            spin * 1.8
                        } else if motif == 1 {
                            spin
                        } else {
                            0.0
                        };
                    let segs = if motif == 4 || motif == 5 { 8.0 } else { 12.0 };
                    let seg = ((ang * segs / core::f64::consts::TAU).rem_euclid(1.0)) < 0.82;
                    return if seg {
                        if urgent {
                            [255, 242, 186, 248]
                        } else {
                            [rim_rgb[0], rim_rgb[1], rim_rgb[2], 242]
                        }
                    } else {
                        [fill_rgb[0] / 2, fill_rgb[1] / 2, fill_rgb[2] / 2, 188]
                    };
                }

                // Expanding glowing trigger wave at `rn == prog`.
                let wave_d = (rn - prog).abs();
                if prog > 0.06 && wave_d < 0.095 {
                    return if wave_d < 0.045 {
                        [255, 248, 206, 240]
                    } else {
                        [rim_rgb[0], rim_rgb[1], rim_rgb[2], 210]
                    };
                }

                // Per-kind crisp 1-texel pixel center sigil.
                match motif {
                    1 => {
                        // Spawn / BossRing: dark-outlined pixel diamond summon rune.
                        let m = sx.abs() + sz.abs();
                        if (m - 5.2).abs() < 1.2 {
                            return [rim_rgb[0], rim_rgb[1], rim_rgb[2], 232];
                        }
                        if m < 2.2 {
                            return [255, 240, 255, 238];
                        }
                    }
                    2 => {
                        // Explosion / Laugh: crisp pixel crosshair reticle.
                        if (sx.abs() < 0.9 && sz.abs() < 5.2) || (sz.abs() < 0.9 && sx.abs() < 5.2)
                        {
                            return [255, 242, 184, 232];
                        }
                    }
                    3 => {
                        // Slam: fractured X-impact lines radiating from center.
                        if ((sx - sz).abs() < 1.1 || (sx + sz).abs() < 1.1) && dist < r_t * 0.52 {
                            return [255, 232, 152, 224];
                        }
                    }
                    5 => {
                        // Prop Ambush: sharp caution crosshair inside the landing circle.
                        if (sx.abs() < 1.1 && sz.abs() < 4.5) || (sz.abs() < 1.1 && sx.abs() < 4.5)
                        {
                            return [255, 240, 168, 236];
                        }
                    }
                    6 => {
                        // Golem MagmaFissure Slam: 6 jagged molten-orange lava crack spokes
                        // splitting open across the concrete telegraph pad!
                        let ang = sz.atan2(sx);
                        let seed_rot = f64::from(
                            ((cx.floor() as i32 * 13) ^ (cz.floor() as i32 * 29)).rem_euclid(360),
                        ) * (core::f64::consts::PI / 180.0);
                        let sector = (ang + seed_rot + core::f64::consts::PI)
                            * (6.0 / core::f64::consts::TAU);
                        let s_idx = sector.floor() as i32;
                        let zig = ((rn * 12.0 + f64::from(s_idx) * 2.3).sin()) * 0.16;
                        let frac_a = (sector.fract() - 0.5 + zig).abs();
                        let reach = (0.24 + prog * 0.70).min(0.90);
                        let crack_w = 0.072 + prog * 0.042;
                        if rn < reach && frac_a < crack_w {
                            return if frac_a < crack_w * 0.36 {
                                if rn < 0.34 || prog > 0.58 {
                                    [255, 246, 174, 250] // incandescent white-gold lava core
                                } else {
                                    [255, 152, 38, 244] // molten magma-orange fissure
                                }
                            } else if frac_a < crack_w * 0.68 {
                                [248, 92, 26, 236] // searing lava-crimson rim
                            } else {
                                [28, 8, 10, 244] // charred split concrete edge
                            };
                        }
                        let ember_tick = (clock_ms / 80) as i32;
                        let eh = floor_shader::hash2(tx + ember_tick, tz ^ ember_tick);
                        if (eh & 31) == 0 && rn < prog.max(0.35) {
                            return [255, 224, 96, 236];
                        }
                    }
                    _ => {
                        // Spore / Brood BurrowTunnel: subterranean crumbling dark earth & chitin tremor
                        // cracks splitting open with toxic violet-acid glow before erupting into toxic mire!
                        let bubble_tick = (clock_ms / 110) as i32;
                        let h =
                            floor_shader::hash2(tx + (bubble_tick & 3), tz ^ (bubble_tick >> 1));
                        let ang = sz.atan2(sx);
                        // 6 jagged radiating floor tremor fissures widening as burrow mound erupts (`prog -> 1`).
                        let crack_sector =
                            (ang + core::f64::consts::PI) * (6.0 / core::f64::consts::TAU);
                        let s_idx = crack_sector.floor() as i32;
                        let zig = ((rn * 11.0 + f64::from(s_idx) * 2.1).sin()) * 0.14;
                        let frac_a = (crack_sector.fract() - 0.5 + zig).abs();
                        let crack_reach = (0.28 + prog * 0.62).min(0.88);
                        if rn < crack_reach && frac_a < 0.095 {
                            return if frac_a < 0.038 {
                                if prog > 0.62 {
                                    [218, 126, 255, 242] // bright toxic violet subterranean rupture glow
                                } else {
                                    [186, 228, 66, 224] // acid-chartreuse fissure seep
                                }
                            } else {
                                [20, 9, 28, 242] // deep crumbling fissure crevice
                            };
                        }
                        // Crumbling dark earth & chitin mound clods heaving around the burrowing ring!
                        let clod_h = floor_shader::hash2(tx >> 1, tz >> 1);
                        if rn > 0.32 && rn < 0.86 && (clod_h & 7) == 0 && bayer < 13 {
                            return if (clod_h & 8) == 0 {
                                [62, 38, 28, 222] // dark crumbled floorboards/soil clod
                            } else {
                                [92, 58, 42, 214] // upturned earth & chitin ridge
                            };
                        }
                        if (h & 31) == 0 && rn < 0.84 {
                            return [196, 232, 68, 228]; // sickly acid-chartreuse spore fleck
                        }
                        if (h & 15) == 1 && rn < prog {
                            return [212, 126, 255, 212]; // toxic violet bubble rim
                        }
                    }
                }

                // Bayer-dithered inner fill behind the expanding trigger wave.
                if rn <= prog {
                    let cut = (4.5 + prog * 7.0) as i32;
                    if cut > bayer + 4 {
                        [rim_rgb[0], rim_rgb[1], rim_rgb[2], 128]
                    } else if cut > bayer {
                        [fill_rgb[0], fill_rgb[1], fill_rgb[2], 102]
                    } else {
                        [dark_rgb[0], dark_rgb[1], dark_rgb[2], 52]
                    }
                } else if bayer < 3 {
                    [fill_rgb[0], fill_rgb[1], fill_rgb[2], 46]
                } else {
                    [0, 0, 0, 0]
                }
            });
            if hazard.prop_ambush
                && let HazardKind::Spawn(_, elite) = hazard.kind
            {
                // Distinct pixel-stepped amber-gold (elite) or crimson-orange (normal)
                // warning bracket + pulsing pixel `!` sign over the 0.45s landing zone.
                let r_px = radius_px(cam, view, base, fixed(hazard.radius));
                let pulse_step = ((clock_ms / 75) % 4) as i32;
                let pulse_px = if pulse_step == 1 || pulse_step == 2 {
                    2
                } else {
                    0
                };
                let br = r_px * Fixed::from_ratio(118, 100) + Fixed::from_int(pulse_px);
                let bracket_col = if elite {
                    Color::rgba(255, 212, 68, 248)
                } else {
                    Color::rgba(255, 104, 48, 245)
                };
                pixel_floor_pad(
                    p,
                    center,
                    br,
                    br * pad_squash,
                    bracket_col,
                    if elite { 4 } else { 2 },
                );
                let cx_px = center.x.to_int() & !1;
                let cy_px = (center.y.to_int() & !1) - 10 - pulse_px;
                let ink = Color::rgba(26, 8, 14, 240);
                let fill = if elite {
                    Color::rgb(255, 224, 78)
                } else {
                    Color::rgb(255, 118, 52)
                };
                let hi = Color::rgb(255, 250, 216);
                // Dark pixel outline for `!` stem and dot.
                p.fill(
                    Rect::new(
                        Fixed::from_int(cx_px - 4),
                        Fixed::from_int(cy_px - 14),
                        Fixed::from_int(8),
                        Fixed::from_int(14),
                    ),
                    ink,
                    Fixed::ZERO,
                );
                p.fill(
                    Rect::new(
                        Fixed::from_int(cx_px - 4),
                        Fixed::from_int(cy_px + 2),
                        Fixed::from_int(8),
                        Fixed::from_int(8),
                    ),
                    ink,
                    Fixed::ZERO,
                );
                // Bright `!` fill + specular cap.
                p.fill(
                    Rect::new(
                        Fixed::from_int(cx_px - 2),
                        Fixed::from_int(cy_px - 12),
                        Fixed::from_int(4),
                        Fixed::from_int(10),
                    ),
                    fill,
                    Fixed::ZERO,
                );
                p.fill(
                    Rect::new(
                        Fixed::from_int(cx_px - 2),
                        Fixed::from_int(cy_px - 12),
                        Fixed::from_int(4),
                        Fixed::from_int(4),
                    ),
                    hi,
                    Fixed::ZERO,
                );
                p.fill(
                    Rect::new(
                        Fixed::from_int(cx_px - 2),
                        Fixed::from_int(cy_px + 4),
                        Fixed::from_int(4),
                        Fixed::from_int(4),
                    ),
                    fill,
                    Fixed::ZERO,
                );
                if elite {
                    for side in [-8i32, 6i32] {
                        p.fill(
                            Rect::new(
                                Fixed::from_int(cx_px + side),
                                Fixed::from_int(cy_px - 10),
                                Fixed::from_int(2),
                                Fixed::from_int(4),
                            ),
                            hi,
                            Fixed::ZERO,
                        );
                    }
                }
            }
        }
    }
}

/// Airborne overhead hazards (falling `sky_fall` payloads and overhead `palm` strikes).
fn hazards_airborne(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &crate::sim::Sim,
    clock_ms: u64,
) {
    let squash = Fixed::sin_deg(cam.pitch_deg).max(Fixed::from_ratio(34, 100));
    let (slots, count) = collect_prioritized_hazards(&sim.hazards, |hazard| {
        if !sim.tower.live_at(hazard.x, hazard.y) {
            return false;
        }
        if hazard.sky.is_none() && !hazard.palm && !matches!(hazard.kind, HazardKind::Spore) {
            return false;
        }
        let base = [fixed(hazard.x), Fixed::ZERO, fixed(hazard.y)];
        project(cam, view, base).is_some_and(|center| on_screen(view, center))
    });
    for &idx in &slots[..count] {
        let hazard = &sim.hazards[idx];
        let intercept = matches!(hazard.kind, HazardKind::Intercept(_));
        let same_room = in_hero_room(sim, hazard.x, hazard.y);
        let base = [fixed(hazard.x), Fixed::ZERO, fixed(hazard.y)];
        let Some(center) = project(cam, view, base) else {
            continue;
        };
        if matches!(hazard.kind, HazardKind::Spore) && hazard.sky.is_none() && !hazard.palm {
            // Subterranean burrowing larva mound: heaving dark earth/chitin clods kicking upward
            // during telegraph + rising toxic purple/acid-chartreuse bubbles!
            let left_s = if hazard.total > Fixed::ZERO {
                (hazard.delay / hazard.total).clamp(Fixed::ZERO, Fixed::ONE)
            } else {
                Fixed::ZERO
            };
            let prog_s = Fixed::ONE - left_s;
            let seed = ((hazard.x.to_int().wrapping_mul(29)) ^ (hazard.y.to_int().wrapping_mul(53)))
                as u64;
            let rad_w = hazard.radius.max(Fixed::from_int(14));
            // 4 heaving crumbling dark-earth & chitin mound clods bursting off the floorboards!
            for c_i in 0..4u64 {
                let c_ang = Fixed::from_int(((seed as i32) * 19 + (c_i as i32) * 90 + 22) % 360);
                let c_dist = rad_w * Fixed::from_ratio(26 + ((c_i as i32) * 15) % 44, 100);
                let hop = ((clock_ms / 34 + seed + c_i * 7) % 16) as i32;
                let hop_arc = 8 - (hop - 8).abs();
                let wy = Fixed::from_int(2 + hop_arc) + prog_s * Fixed::from_int(7);
                let cpt = [
                    fixed(hazard.x) + Fixed::cos_deg(c_ang) * c_dist,
                    wy,
                    fixed(hazard.y) + Fixed::sin_deg(c_ang) * c_dist,
                ];
                if let Some(cp) = project(cam, view, cpt)
                    && (same_room || !p.occluded(cpt))
                {
                    let cx_p = cp.x.to_int() & !1;
                    let cy_p = cp.y.to_int() & !1;
                    p.with_world_depth(cam, cpt, Fixed::from_int(-3), |p| {
                        p.fill(
                            Rect::new(
                                Fixed::from_int(cx_p - 4),
                                Fixed::from_int(cy_p - 4),
                                Fixed::from_int(8),
                                Fixed::from_int(6),
                            ),
                            Color::rgba(24, 10, 32, 224),
                            Fixed::ZERO,
                        );
                        p.fill(
                            Rect::new(
                                Fixed::from_int(cx_p - 2),
                                Fixed::from_int(cy_p - 2),
                                Fixed::from_int(4),
                                Fixed::from_int(4),
                            ),
                            if (c_i & 1) == 0 {
                                Color::rgba(88, 56, 40, 238)
                            } else {
                                Color::rgba(62, 36, 48, 238)
                            },
                            Fixed::ZERO,
                        );
                    });
                }
            }
            for k in 0..4u64 {
                let life = ((clock_ms / 24 + seed + k * 19) % 48) as i32;
                let ang = Fixed::from_int(((seed as i32) * 37 + (k as i32) * 90) % 360);
                let dist_f = rad_w * Fixed::from_ratio(22 + ((k as i32) * 19) % 52, 100);
                let wy = Fixed::from_int(3 + life * 17 / 48);
                let wpt = [
                    fixed(hazard.x) + Fixed::cos_deg(ang) * dist_f,
                    wy,
                    fixed(hazard.y) + Fixed::sin_deg(ang) * dist_f,
                ];
                if let Some(bp) = project(cam, view, wpt)
                    && (same_room || !p.occluded(wpt))
                {
                    let bx = bp.x.to_int() & !1;
                    let by = bp.y.to_int() & !1;
                    p.with_world_depth(cam, wpt, Fixed::from_int(-3), |p| {
                        if life >= 38 {
                            // Popping toxic bubble ring!
                            let pr = Fixed::from_int(4 + (life - 38) / 3);
                            p.soft_ring(
                                bp,
                                pr,
                                Color::rgba(208, 124, 255, 220),
                                Fixed::from_int(2),
                            );
                            p.fill(
                                Rect::new(
                                    Fixed::from_int(bx - 2),
                                    Fixed::from_int(by - 4),
                                    Fixed::from_int(2),
                                    Fixed::from_int(2),
                                ),
                                Color::rgba(196, 232, 68, 224),
                                Fixed::ZERO,
                            );
                        } else {
                            let bsz = if life > 22 { 6i32 } else { 4i32 };
                            p.fill(
                                Rect::new(
                                    Fixed::from_int(bx - bsz / 2 - 2),
                                    Fixed::from_int(by - bsz / 2 - 2),
                                    Fixed::from_int(bsz + 4),
                                    Fixed::from_int(bsz + 4),
                                ),
                                Color::rgba(24, 8, 38, 225),
                                Fixed::ZERO,
                            );
                            p.fill(
                                Rect::new(
                                    Fixed::from_int(bx - bsz / 2),
                                    Fixed::from_int(by - bsz / 2),
                                    Fixed::from_int(bsz),
                                    Fixed::from_int(bsz),
                                ),
                                if (k & 1) == 0 {
                                    Color::rgba(168, 68, 228, 232)
                                } else {
                                    Color::rgba(186, 226, 62, 228)
                                },
                                Fixed::ZERO,
                            );
                            p.fill(
                                Rect::new(
                                    Fixed::from_int(bx - bsz / 2),
                                    Fixed::from_int(by - bsz / 2),
                                    Fixed::from_int(2),
                                    Fixed::from_int(2),
                                ),
                                Color::rgba(242, 214, 255, 240),
                                Fixed::ZERO,
                            );
                        }
                    });
                }
            }
            continue;
        }
        let r = radius_px(cam, view, base, fixed(hazard.radius));
        let left = if hazard.total > Fixed::ZERO {
            (hazard.delay / hazard.total).clamp(Fixed::ZERO, Fixed::ONE)
        } else {
            Fixed::ZERO
        };
        let progress = Fixed::ONE - left;
        if let Some(kind) = hazard.sky {
            // The seal is much taller than the other payloads. A shorter
            // drop keeps its handle below the HUD for more of the windup.
            let height = left
                * if kind == crate::sim::SkyKind::AuditStamp {
                    fixed(150.0)
                } else {
                    fixed(220.0)
                };
            let pos = [hazard.x, height, hazard.y];
            if (same_room || !p.occluded(pos))
                && let Some(obj) = project(cam, view, pos)
            {
                // A nearby payload should never obscure the entire landing zone.
                let size = if intercept {
                    (r / 2).min(Fixed::from_int(44))
                } else {
                    r * Fixed::from_ratio(8, 10)
                };
                let spin = fixed(hazard.x + hazard.y) + hazard.delay * 3;
                p.with_world_depth(cam, pos, -hazard.radius * Fixed::HALF, |p| {
                    sky::sky_shape(p, obj, size, kind, left, spin, clock_ms);
                });
            }
        } else if hazard.palm && (same_room || !p.occluded(base)) {
            let palm_w = [fixed(hazard.x), left * fixed(120.0), fixed(hazard.y)];
            p.with_world_depth(cam, palm_w, -hazard.radius * Fixed::HALF, |p| {
                sky::palm(
                    p,
                    center,
                    r,
                    squash,
                    left,
                    progress,
                    fixed(hazard.x + hazard.y),
                    clock_ms,
                );
            });
        }
    }
}

/// <<<<<<< / ======= / >>>>>>> as pure vector bars, no font involved.
fn conflict_bars(p: &mut ArenaPainter<'_, '_>, c: Point, r: Fixed, alpha: u8) {
    let col = Color {
        a: alpha,
        ..Color::rgb(255, 120, 120)
    };
    let grn = Color {
        a: alpha,
        ..Color::rgb(140, 240, 160)
    };
    let wht = Color {
        a: alpha,
        ..Color::rgb(240, 240, 240)
    };
    let w = r * Fixed::from_ratio(8, 10);
    for i in 0..3i32 {
        let y =
            c.y - r * Fixed::from_ratio(4, 10) + Fixed::from_int(i) * r * Fixed::from_ratio(4, 10);
        // left chevrons
        p.line(
            Point::new(c.x - w, y - r * Fixed::from_ratio(2, 10)),
            Point::new(c.x - w * Fixed::from_ratio(6, 10), y),
            col,
            Fixed::from_int(2),
        );
        p.line(
            Point::new(c.x - w * Fixed::from_ratio(6, 10), y),
            Point::new(c.x - w, y + r * Fixed::from_ratio(2, 10)),
            col,
            Fixed::from_int(2),
        );
        // middle equals
        p.line(
            Point::new(
                c.x - w * Fixed::from_ratio(3, 10),
                y - r * Fixed::from_ratio(1, 10),
            ),
            Point::new(
                c.x + w * Fixed::from_ratio(3, 10),
                y - r * Fixed::from_ratio(1, 10),
            ),
            wht,
            Fixed::from_int(2),
        );
        p.line(
            Point::new(
                c.x - w * Fixed::from_ratio(3, 10),
                y + r * Fixed::from_ratio(1, 10),
            ),
            Point::new(
                c.x + w * Fixed::from_ratio(3, 10),
                y + r * Fixed::from_ratio(1, 10),
            ),
            wht,
            Fixed::from_int(2),
        );
        // right chevrons
        p.line(
            Point::new(c.x + w, y - r * Fixed::from_ratio(2, 10)),
            Point::new(c.x + w * Fixed::from_ratio(6, 10), y),
            grn,
            Fixed::from_int(2),
        );
        p.line(
            Point::new(c.x + w * Fixed::from_ratio(6, 10), y),
            Point::new(c.x + w, y + r * Fixed::from_ratio(2, 10)),
            grn,
            Fixed::from_int(2),
        );
    }
}

fn pickups(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &crate::sim::Sim,
    clock_ms: u64,
) {
    use crate::materials::{FX_PICKUP_CRATE, FX_PICKUP_HEAL, FX_PICKUP_MAT, with_pixel_fx};

    let squash = Fixed::sin_deg(cam.pitch_deg).max(Fixed::from_ratio(34, 100));
    let sparkle_tick = (clock_ms / 16) as i32;
    for pickup in &sim.pickups {
        if !sim.tower.live_at(pickup.x, pickup.y) {
            continue;
        }
        let bob = Fixed::sin_rad(pickup.age * Fixed::from_int(4)) * Fixed::from_int(2);
        let base = [fixed(pickup.x), bob + Fixed::from_int(4), fixed(pickup.y)];
        if p.occluded(base) {
            continue;
        }
        let Some(center) = project(cam, view, base) else {
            continue;
        };
        if !on_screen(view, center) {
            continue;
        }
        let (fx_idx, r) = match pickup.kind {
            PickupKind::Material => (FX_PICKUP_MAT, fixed(6.0)),
            PickupKind::Health => (FX_PICKUP_HEAL, fixed(7.0)),
            PickupKind::Crate => (FX_PICKUP_CRATE, fixed(9.0)),
        };
        let rp = radius_px(cam, view, base, r);
        let Some(ground) = project(cam, view, [fixed(pickup.x), Fixed::ZERO, fixed(pickup.y)])
        else {
            continue;
        };
        // Perspective-squashed pulsing rarity floor aura for high-value Crate & Health drops!
        if !matches!(pickup.kind, PickupKind::Material) {
            let pulse = Fixed::sin_deg(Fixed::from_int(
                (sparkle_tick * 4 + pickup.x.to_int()) % 360,
            ));
            let gr = rp * (Fixed::from_ratio(165, 100) + pulse * Fixed::from_ratio(18, 100));
            let (fill_col, ring_col) = match pickup.kind {
                PickupKind::Crate => (
                    Color::rgba(255, 206, 62, 46),
                    Color::rgba(255, 224, 96, 175),
                ),
                _ => (
                    Color::rgba(82, 238, 142, 42),
                    Color::rgba(116, 250, 168, 165),
                ),
            };
            p.ellipse(ground, gr, gr * squash, fill_col);
            p.pixel_ring_ellipse(ground, gr, gr * squash, ring_col, Fixed::from_int(2));
        }
        // Crisp pixel contact shadow on the ground, then dark-outlined 16x16 pixel sprite.
        let sw = (((rp * Fixed::from_ratio(18, 10)).to_int() + 1) & !1).clamp(8, 28);
        let sh = (((rp * Fixed::from_ratio(6, 10)).to_int() + 1) & !1).clamp(4, 12);
        let gx = (ground.x.to_int() & !1) - sw / 2;
        let gy = (ground.y.to_int() & !1) - sh / 2;
        p.fill(
            Rect::new(
                Fixed::from_int(gx),
                Fixed::from_int(gy),
                Fixed::from_int(sw),
                Fixed::from_int(sh),
            ),
            Color::rgba(8, 6, 12, 92),
            Fixed::ZERO,
        );
        let sz = (((rp * Fixed::from_ratio(25, 10)).to_int() + 1) & !1).clamp(12, 34);
        let sx = (center.x.to_int() & !1) - sz / 2;
        let sy = (center.y.to_int() & !1) - sz / 2;
        let dst = Rect::new(
            Fixed::from_int(sx),
            Fixed::from_int(sy),
            Fixed::from_int(sz),
            Fixed::from_int(sz),
        );
        with_pixel_fx(fx_idx, |tex| p.blit(dst, tex));
        // Twinkling 60Hz 2px pixel cross sparkles (`+`) orbiting Crates & Health kits!
        if !matches!(pickup.kind, PickupKind::Material) {
            let star_col = match pickup.kind {
                PickupKind::Crate => Color::rgba(255, 246, 178, 235),
                _ => Color::rgba(196, 255, 218, 225),
            };
            let cx = center.x.to_int() & !1;
            let cy = center.y.to_int() & !1;
            let orbit = (sz / 2 + 2) & !1;
            for k in 0..2i32 {
                let ang = Fixed::from_int((sparkle_tick * 3 + k * 180 + pickup.y.to_int()) % 360);
                let px = (cx + (Fixed::cos_deg(ang) * Fixed::from_int(orbit)).to_int()) & !1;
                let py =
                    (cy + (Fixed::sin_deg(ang) * Fixed::from_int(orbit * 3 / 4)).to_int()) & !1;
                let twinkle = ((sparkle_tick / 8 + k) & 1) == 0;
                if twinkle {
                    p.fill(
                        Rect::new(
                            Fixed::from_int(px - 2),
                            Fixed::from_int(py),
                            Fixed::from_int(6),
                            Fixed::from_int(2),
                        ),
                        star_col,
                        Fixed::ZERO,
                    );
                    p.fill(
                        Rect::new(
                            Fixed::from_int(px),
                            Fixed::from_int(py - 2),
                            Fixed::from_int(2),
                            Fixed::from_int(6),
                        ),
                        star_col,
                        Fixed::ZERO,
                    );
                } else {
                    p.fill(
                        Rect::new(
                            Fixed::from_int(px),
                            Fixed::from_int(py),
                            Fixed::from_int(2),
                            Fixed::from_int(2),
                        ),
                        star_col,
                        Fixed::ZERO,
                    );
                }
            }
        }
    }
}

/// Map standard bullet/elemental projectile families to their crisp 16x16 dark-outlined
/// sprites in `pixel_fx.mirx`. Returns `None` for bespoke meme/danmaku/laser silhouettes
/// (`Keycap`, `Bsod`, `Regex`, `Merge`, `CtrlF`, `Laser`, `OomSupernova`, Touhou shells).
fn pixel_proj_sprite(style: ProjStyle, from_player: bool) -> Option<usize> {
    use crate::materials::{
        FX_PROJ_BOLT, FX_PROJ_BOSS, FX_PROJ_ENEMY, FX_PROJ_FIRE, FX_PROJ_ICE, FX_PROJ_MINICAT,
        FX_PROJ_PLAYER, FX_PROJ_VENOM, FX_PROJ_VOID,
    };
    let bespoke = matches!(
        style,
        ProjStyle::Keycap
            | ProjStyle::InterestChain
            | ProjStyle::Basketball
            | ProjStyle::Cleaver
            | ProjStyle::Sword
            | ProjStyle::Copy
            | ProjStyle::Bsod
            | ProjStyle::Regex
            | ProjStyle::Merge
            | ProjStyle::CtrlF
            | ProjStyle::Grenade
            | ProjStyle::OomSupernova
            | ProjStyle::Laser
            | ProjStyle::CurveLaser
            | ProjStyle::BigOrb
            | ProjStyle::Ring
            | ProjStyle::Rice
            | ProjStyle::Kunai
            | ProjStyle::Scale
            | ProjStyle::Star
            | ProjStyle::Heart
            | ProjStyle::Butterfly
            | ProjStyle::Ofuda
            | ProjStyle::Magatama
            | ProjStyle::Needle
            | ProjStyle::Arrow
    );
    if bespoke {
        return None;
    }
    if !from_player {
        return Some(match style {
            ProjStyle::BossOrb | ProjStyle::Orb => FX_PROJ_BOSS,
            _ => FX_PROJ_ENEMY,
        });
    }
    Some(match style {
        ProjStyle::Fireball => FX_PROJ_FIRE,
        ProjStyle::IceShard => FX_PROJ_ICE,
        ProjStyle::Spark | ProjStyle::Bolt | ProjStyle::ReflectedBolt => FX_PROJ_BOLT,
        ProjStyle::Orb | ProjStyle::BossOrb => FX_PROJ_VOID,
        ProjStyle::Spore | ProjStyle::Venom => FX_PROJ_VENOM,
        ProjStyle::MiniCat => FX_PROJ_MINICAT,
        _ => FX_PROJ_PLAYER,
    })
}

fn projectile_color(style: ProjStyle, from_player: bool) -> Color {
    if style == ProjStyle::InterestChain {
        return Color::rgb(255, 208, 62);
    }
    if style == ProjStyle::Basketball {
        return Color::rgb(246, 126, 32);
    }
    if style == ProjStyle::Cleaver {
        return Color::rgb(224, 234, 246);
    }
    if style == ProjStyle::Sword {
        return Color::rgb(255, 88, 72);
    }
    if !from_player {
        return match style {
            ProjStyle::Bsod => Color::rgb(58, 174, 255),
            ProjStyle::Fireball => Color::rgb(255, 118, 36),
            ProjStyle::Venom | ProjStyle::Spore => Color::rgb(186, 88, 242),
            ProjStyle::Ofuda => Color::rgb(255, 214, 72),
            ProjStyle::Ring => Color::rgb(255, 212, 68),
            ProjStyle::Star => Color::rgb(88, 238, 142),
            ProjStyle::Laser | ProjStyle::CurveLaser => Color::rgb(255, 64, 74),
            ProjStyle::BigOrb => Color::rgb(232, 168, 92),
            ProjStyle::Kunai => Color::rgb(255, 96, 88),
            _ => Color::rgb(240, 110, 110),
        };
    }
    match style {
        ProjStyle::Fireball => Color::rgb(255, 160, 70),
        ProjStyle::IceShard => Color::rgb(150, 220, 250),
        ProjStyle::Spark | ProjStyle::Bolt => Color::rgb(250, 240, 150),
        ProjStyle::Orb | ProjStyle::BossOrb => Color::rgb(200, 150, 250),
        ProjStyle::Spore | ProjStyle::Venom => Color::rgb(160, 220, 120),
        ProjStyle::Grenade => Color::rgb(220, 200, 140),
        ProjStyle::Keycap => Color::rgb(235, 235, 240),
        ProjStyle::Copy => Color::rgb(120, 240, 200),
        ProjStyle::Bsod => Color::rgb(70, 140, 255),
        ProjStyle::Regex => Color::rgb(180, 240, 180),
        ProjStyle::Merge => Color::rgb(255, 140, 140),
        ProjStyle::CtrlF => Color::rgb(255, 220, 120),
        ProjStyle::Rice => Color::rgb(240, 240, 250),
        ProjStyle::Kunai => Color::rgb(180, 200, 220),
        ProjStyle::Scale => Color::rgb(120, 220, 160),
        ProjStyle::Star => Color::rgb(255, 220, 90),
        ProjStyle::Heart => Color::rgb(255, 110, 150),
        ProjStyle::Butterfly => Color::rgb(190, 140, 255),
        ProjStyle::Ofuda => Color::rgb(240, 230, 200),
        ProjStyle::Magatama => Color::rgb(110, 230, 210),
        ProjStyle::Needle => Color::rgb(220, 230, 255),
        ProjStyle::Ring => Color::rgb(255, 160, 90),
        ProjStyle::BigOrb => Color::rgb(255, 90, 90),
        ProjStyle::Laser => Color::rgb(120, 200, 255),
        ProjStyle::CurveLaser => Color::rgb(255, 120, 220),
        ProjStyle::OomSupernova => Color::rgb(218, 96, 255),
        ProjStyle::MiniCat => Color::rgb(255, 198, 72),
        ProjStyle::ReflectedBolt => Color::rgb(98, 240, 255),
        _ => Color::rgb(255, 235, 170),
    }
}

/// Per-style projectile silhouettes: every family reads differently at a
/// glance — flame trail, spinning ice diamond, zigzag arc, pulsing orb with
/// satellites, jittering spore blob, dripping venom, fused grenade, dart.
/// Capped so a screen full of shots cannot flood the command list.
fn projectiles(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &crate::sim::Sim,
    clock_ms: u64,
) {
    let friendly_alpha = crate::settings::friendly_vfx_alpha_u8();
    let high_contrast = crate::settings::enemy_bullet_contrast();
    let step = p.grid_step();
    // Pass 1: friendly player projectiles (bounded so 6-ring fireworks can never
    // starve enemy shots of their full-detail quota, and dimmed by `friendly_vfx_alpha`).
    // Pass 2: hostile enemy projectiles painted cleanly ON TOP at 100% opacity,
    // with optional step-aligned dual-layer white+ink high-contrast outlines.
    for pass in 0..2u8 {
        let pass_friendly = pass == 0;
        let max_drawn = if pass_friendly { 220 } else { 140 };
        let max_full = 64;
        let scale = if pass_friendly { friendly_alpha } else { 255 };
        let prev_alpha = p.set_alpha_scale(scale);
        let mut drawn = 0;
        let mut full = 0;
        for proj in &sim.projectiles {
            if proj.from_player != pass_friendly {
                continue;
            }
            if !sim.tower.live_at(proj.x, proj.y) {
                continue;
            }
            if drawn >= max_drawn {
                break;
            }
            let base = [fixed(proj.x), fixed(6.0), fixed(proj.y)];
            if (proj.from_player || !in_hero_room(sim, proj.x, proj.y)) && p.occluded(base) {
                continue;
            }
            let Some(center) = project(cam, view, base) else {
                continue;
            };
            if !on_screen(view, center) {
                continue;
            }
            drawn += 1;
            let gilded = proj.from_player && proj.ast.contains(crate::sim::AstFlags::GILDED_SHOT);
            let color = if gilded {
                Color::rgb(255, 222, 86)
            } else {
                projectile_color(proj.style, proj.from_player)
            };
            let mut r = radius_px(cam, view, base, fixed(proj.radius));
            if gilded {
                r = r * Fixed::from_ratio(118, 100);
            }
            // Screen-space travel direction: project a point ahead on the world
            // path, so the camera's yaw and pitch turn the silhouette with it.
            let world_dir = norm([proj.vx, proj.vy]);
            let ahead = project(
                cam,
                view,
                [
                    base[0] + world_dir[0] * Fixed::from_int(8),
                    base[1],
                    base[2] + world_dir[1] * Fixed::from_int(8),
                ],
            );
            let dir = match ahead {
                Some(point) => {
                    let d = [point.x - center.x, point.y - center.y];
                    let len = (d[0] * d[0] + d[1] * d[1]).sqrt();
                    if len > Fixed::ZERO {
                        [d[0] / len, d[1] / len]
                    } else {
                        world_dir
                    }
                }
                None => world_dir,
            };
            let spin = fixed(proj.x + proj.y) + proj.life * 8;
            // LOD: tiny or far shots (and anything past the full-detail budget)
            // collapse to a crisp dark-outlined pixel bullet block.
            let lod_exempt = matches!(
                proj.style,
                ProjStyle::Laser
                    | ProjStyle::CurveLaser
                    | ProjStyle::BigOrb
                    | ProjStyle::OomSupernova
                    | ProjStyle::Cleaver
                    | ProjStyle::Sword
                    | ProjStyle::InterestChain
            );
            let proj_bias = -fixed(proj.radius).clamp(Fixed::from_int(4), Fixed::from_int(14));
            if !lod_exempt && (r < Fixed::from_int(4) || full >= max_full) {
                let sz = ((r.to_int() * 2) & !1).clamp(6, 12);
                let cx = (center.x.to_int() & !1) - sz / 2;
                let cy = (center.y.to_int() & !1) - sz / 2;
                p.with_world_depth(cam, base, proj_bias, |p| {
                    if gilded {
                        p.disc(
                            center,
                            Fixed::from_int(sz / 2 + 4),
                            Color::rgba(255, 214, 68, 118),
                        );
                    }
                    if !proj.from_player && high_contrast {
                        p.fill(
                            Rect::new(
                                Fixed::from_int(cx - 2 * step),
                                Fixed::from_int(cy - 2 * step),
                                Fixed::from_int(sz + 4 * step),
                                Fixed::from_int(sz + 4 * step),
                            ),
                            Color::rgba(255, 255, 255, 246),
                            Fixed::ZERO,
                        );
                    }
                    p.fill(
                        Rect::new(
                            Fixed::from_int(cx - step),
                            Fixed::from_int(cy - step),
                            Fixed::from_int(sz + 2 * step),
                            Fixed::from_int(sz + 2 * step),
                        ),
                        Color::rgba(10, 8, 18, 232),
                        Fixed::ZERO,
                    );
                    p.fill(
                        Rect::new(
                            Fixed::from_int(cx),
                            Fixed::from_int(cy),
                            Fixed::from_int(sz),
                            Fixed::from_int(sz),
                        ),
                        color,
                        Fixed::ZERO,
                    );
                    p.fill(
                        Rect::new(
                            Fixed::from_int(cx + 2),
                            Fixed::from_int(cy + 2),
                            Fixed::from_int(2),
                            Fixed::from_int(2),
                        ),
                        Color::rgb(255, 255, 255),
                        Fixed::ZERO,
                    );
                });
                continue;
            }
            full += 1;
            // Crisp 2px-aligned ground contact shadow under every projectile.
            let shadow_w = [fixed(proj.x), Fixed::ZERO, fixed(proj.y)];
            if let Some(ground) = project(cam, view, shadow_w) {
                let sw = (((r * Fixed::from_ratio(16, 10)).to_int() + 1) & !1).clamp(6, 22);
                let sh = (((r * Fixed::from_ratio(6, 10)).to_int() + 1) & !1).clamp(2, 8);
                p.with_world_depth(cam, shadow_w, Fixed::from_int(-2), |p| {
                    p.fill(
                        Rect::new(
                            Fixed::from_int((ground.x.to_int() & !1) - sw / 2),
                            Fixed::from_int((ground.y.to_int() & !1) - sh / 2),
                            Fixed::from_int(sw),
                            Fixed::from_int(sh),
                        ),
                        Color::rgba(8, 6, 12, 92),
                        Fixed::ZERO,
                    );
                });
            }
            p.with_world_depth(cam, base, proj_bias, |p| {
                // 100% Tech Debt OVERFLOW: crimson-magenta glitch sparks trailing player projectiles!
                if proj.from_player && sim.debt.pct >= 100 {
                    let tail_x = (center.x - dir[0] * (r * 2 + Fixed::from_int(4))).to_int() & !1;
                    let tail_y = (center.y - dir[1] * (r * 2 + Fixed::from_int(4))).to_int() & !1;
                    p.fill(
                        Rect::new(
                            Fixed::from_int(tail_x - 2),
                            Fixed::from_int(tail_y - 2),
                            Fixed::from_int(6),
                            Fixed::from_int(4),
                        ),
                        Color::rgba(255, 52, 118, 195),
                        Fixed::ZERO,
                    );
                    p.fill(
                        Rect::new(
                            Fixed::from_int(tail_x - 4),
                            Fixed::from_int(tail_y + 2),
                            Fixed::from_int(4),
                            Fixed::from_int(4),
                        ),
                        Color::rgba(232, 68, 255, 210),
                        Fixed::ZERO,
                    );
                }
                // PieChartOverlord Gold sector buff: gleaming gold-white aura halo on gilded player shots!
                if gilded {
                    p.disc(
                        center,
                        r * Fixed::from_ratio(185, 100),
                        Color::rgba(255, 214, 68, 96),
                    );
                    p.soft_ring(
                        center,
                        r * Fixed::from_ratio(142, 100),
                        Color::rgba(255, 244, 178, 212),
                        Fixed::from_int(2),
                    );
                }
                // Fast, razor-sharp 16x16 dark-outlined pixel-art sprite path for standard bullets
                // and elemental shots (skips blurry vector halos & rings completely!).
                if let Some(fx_idx) = pixel_proj_sprite(proj.style, proj.from_player) {
                    // Two crisp 2px pixel trail motes behind the shot.
                    for seg in 1..=2i32 {
                        let d_off = r * Fixed::from_int(seg) * Fixed::from_ratio(11, 10);
                        let tx = (center.x - dir[0] * d_off).to_int() & !1;
                        let ty = (center.y - dir[1] * d_off).to_int() & !1;
                        let tsz = if seg == 1 { 4 } else { 2 };
                        p.fill(
                            Rect::new(
                                Fixed::from_int(tx - tsz / 2),
                                Fixed::from_int(ty - tsz / 2),
                                Fixed::from_int(tsz),
                                Fixed::from_int(tsz),
                            ),
                            Color {
                                a: if seg == 1 { 155 } else { 95 },
                                ..color
                            },
                            Fixed::ZERO,
                        );
                    }
                    let sz = (((r * Fixed::from_ratio(26, 10)).to_int() + 1) & !1).clamp(10, 34);
                    if !proj.from_player && high_contrast {
                        let half = sz / 2;
                        p.disc(
                            center,
                            Fixed::from_int(half + 2 * step),
                            Color::rgba(255, 255, 255, 245),
                        );
                        p.disc(
                            center,
                            Fixed::from_int(half + step),
                            Color::rgba(10, 6, 18, 244),
                        );
                    }
                    let sx = (center.x.to_int() & !1) - sz / 2;
                    let sy = (center.y.to_int() & !1) - sz / 2;
                    let dst = Rect::new(
                        Fixed::from_int(sx),
                        Fixed::from_int(sy),
                        Fixed::from_int(sz),
                        Fixed::from_int(sz),
                    );
                    crate::materials::with_pixel_fx(fx_idx, |tex| p.blit(dst, tex));
                    if proj.crit {
                        // Crisp 4-corner white pixel crit glint around the projectile.
                        let gl = Color::rgb(255, 255, 255);
                        p.fill(
                            Rect::new(
                                Fixed::from_int(sx - 2),
                                Fixed::from_int(sy - 2),
                                Fixed::from_int(4),
                                Fixed::from_int(2),
                            ),
                            gl,
                            Fixed::ZERO,
                        );
                        p.fill(
                            Rect::new(
                                Fixed::from_int(sx + sz - 2),
                                Fixed::from_int(sy - 2),
                                Fixed::from_int(4),
                                Fixed::from_int(2),
                            ),
                            gl,
                            Fixed::ZERO,
                        );
                        p.fill(
                            Rect::new(
                                Fixed::from_int(sx - 2),
                                Fixed::from_int(sy + sz),
                                Fixed::from_int(4),
                                Fixed::from_int(2),
                            ),
                            gl,
                            Fixed::ZERO,
                        );
                        p.fill(
                            Rect::new(
                                Fixed::from_int(sx + sz - 2),
                                Fixed::from_int(sy + sz),
                                Fixed::from_int(4),
                                Fixed::from_int(2),
                            ),
                            gl,
                            Fixed::ZERO,
                        );
                    }
                    return;
                }
                if !proj.from_player {
                    if high_contrast {
                        p.disc(
                            center,
                            r + Fixed::from_int(2 * step),
                            Color::rgba(255, 255, 255, 236),
                        );
                        p.disc(
                            center,
                            r + Fixed::from_int(step),
                            Color::rgba(10, 6, 18, 240),
                        );
                    } else if !matches!(
                        proj.style,
                        ProjStyle::Laser | ProjStyle::CurveLaser | ProjStyle::Ring
                    ) {
                        // Default 1px dark ink outline keeps warm enemy bullets crisp
                        // against 4F/5F warm floors even with high-contrast mode off.
                        p.disc(center, r + Fixed::ONE, Color::rgba(12, 8, 20, 224));
                    }
                }
                p.disc(
                    center,
                    r * Fixed::from_ratio(18, 10),
                    Color { a: 30, ..color },
                );
                for seg in 0..3i32 {
                    let f0 = Fixed::from_int(seg) * Fixed::from_ratio(8, 10);
                    let f1 = f0 + Fixed::from_ratio(8, 10);
                    let w = r
                        * (Fixed::from_ratio(5, 10)
                            - Fixed::from_int(seg) * Fixed::from_ratio(15, 100));
                    let al = (70 - seg * 22).clamp(0, 255) as u8;
                    p.line(
                        Point::new(center.x - dir[0] * r * f1, center.y - dir[1] * r * f1),
                        Point::new(center.x - dir[0] * r * f0, center.y - dir[1] * r * f0),
                        Color { a: al, ..color },
                        w.max(Fixed::ONE),
                    );
                }
                let perp = [-dir[1], dir[0]];
                match proj.style {
                    ProjStyle::InterestChain => {
                        // Bold unmistakable interlocking golden-crimson chain links + gleaming audit core!
                        let size = (r * Fixed::from_ratio(125, 100))
                            .clamp(Fixed::from_int(8), Fixed::from_int(22));
                        let point = |u: i32, v: i32| {
                            Point::new(
                                center.x + (dir[0] * u + perp[0] * v) * size / 10,
                                center.y + (dir[1] * u + perp[1] * v) * size / 10,
                            )
                        };
                        let width = (size / 3).max(Fixed::from_int(3));
                        let ink = Color::rgba(26, 6, 16, 246);
                        let gold = Color::rgb(255, 214, 62);
                        let crimson = Color::rgb(255, 58, 84);
                        let glint = Color::rgb(255, 252, 206);

                        // Warm crimson-gold halo so debt chains pop sharply against dark floors!
                        p.disc(
                            center,
                            size * Fixed::from_ratio(135, 100),
                            Color::rgba(255, 86, 72, 62),
                        );

                        // 3 interlocking heavy forged links: trailing crimson -> central gold -> leading crimson-gold!
                        for &(x, main_c, hi_c) in &[
                            (-15i32, crimson, Color::rgb(255, 186, 192)),
                            (0i32, gold, glint),
                            (12i32, crimson, gold),
                        ] {
                            let corners = [
                                point(x + 9, 0),
                                point(x + 3, 7),
                                point(x - 3, 7),
                                point(x - 9, 0),
                                point(x - 3, -7),
                                point(x + 3, -7),
                            ];
                            for edge in 0..6 {
                                p.line(
                                    corners[edge],
                                    corners[(edge + 1) % 6],
                                    ink,
                                    width + Fixed::from_int(4),
                                );
                            }
                            for edge in 0..6 {
                                p.line(corners[edge], corners[(edge + 1) % 6], main_c, width);
                            }
                            // Crisp upper metallic bevel specular highlight!
                            p.line(corners[0], corners[1], hi_c, Fixed::ONE);
                            p.line(corners[1], corners[2], hi_c, Fixed::ONE);
                        }

                        // Heavy interlocking clasp bar locking the links together along the travel axis!
                        let clasp_a = point(-8, 0);
                        let clasp_b = point(8, 0);
                        p.line(clasp_a, clasp_b, ink, Fixed::from_int(6));
                        p.line(clasp_a, clasp_b, gold, Fixed::from_int(3));
                        p.line(clasp_a, clasp_b, glint, Fixed::ONE);

                        // Gleaming central white-gold audit lock diamond!
                        let d_out = Fixed::from_int(5);
                        let d_in = Fixed::from_int(3);
                        p.quad(
                            [
                                Point::new(center.x, center.y - d_out),
                                Point::new(center.x + d_out, center.y),
                                Point::new(center.x, center.y + d_out),
                                Point::new(center.x - d_out, center.y),
                            ],
                            ink,
                        );
                        p.quad(
                            [
                                Point::new(center.x, center.y - d_in),
                                Point::new(center.x + d_in, center.y),
                                Point::new(center.x, center.y + d_in),
                                Point::new(center.x - d_in, center.y),
                            ],
                            glint,
                        );
                    }
                    ProjStyle::OomSupernova => {
                        // Silky 12-frame 30 FPS 48x48 accretion vortex + pulsing golden shock halo!
                        let pulse = (Fixed::sin_rad(proj.life * 16) + Fixed::ONE) * Fixed::HALF;
                        let outer_r =
                            r * (Fixed::from_ratio(125, 100) + pulse * Fixed::from_ratio(22, 100));
                        let sz =
                            (((r * Fixed::from_ratio(29, 10)).to_int() + 1) & !1).clamp(32, 88);
                        let sx = (center.x.to_int() & !1) - sz / 2;
                        let sy = (center.y.to_int() & !1) - sz / 2;
                        let vf = ((clock_ms / 33) as usize) % crate::materials::FX_VORTEX_FRAMES;
                        p.soft_ring(
                            center,
                            outer_r,
                            Color::rgba(248, 198, 76, 210),
                            Fixed::from_int(2),
                        );
                        crate::materials::with_pixel_fx(
                            crate::materials::FX_VORTEX_BASE + vf,
                            |tex| {
                                p.blit(
                                    Rect::new(
                                        Fixed::from_int(sx),
                                        Fixed::from_int(sy),
                                        Fixed::from_int(sz),
                                        Fixed::from_int(sz),
                                    ),
                                    tex,
                                );
                            },
                        );
                    }
                    ProjStyle::Fireball => {
                        // Tapering flame trail plus two embers.
                        for i in 1..=3 {
                            let t = Fixed::from_int(i) * Fixed::from_ratio(3, 100);
                            if let Some(pt) = project(
                                cam,
                                view,
                                [proj.x - dir[0] * t, fixed(6.0), proj.y - dir[1] * t],
                            ) {
                                p.disc(
                                    pt,
                                    r * (Fixed::ONE
                                        - Fixed::from_int(i) * Fixed::from_ratio(2, 10)),
                                    Color {
                                        a: 150 - i as u8 * 35,
                                        ..color
                                    },
                                );
                            }
                        }
                        p.disc(center, r, color);
                        p.disc(
                            center,
                            r * Fixed::from_ratio(4, 10),
                            Color::rgb(255, 240, 190),
                        );
                    }
                    ProjStyle::IceShard => {
                        // Spinning diamond with a frost streak.
                        let (s, c) = (Fixed::sin_rad(spin), Fixed::cos_rad(spin));
                        let q = [
                            Point::new(center.x + c * r * 2, center.y + s * r * 2),
                            Point::new(center.x - s * r, center.y + c * r),
                            Point::new(center.x - c * r * 2, center.y - s * r * 2),
                            Point::new(center.x + s * r, center.y - c * r),
                        ];
                        p.quad(q, color);
                        if let Some(t) = project(
                            cam,
                            view,
                            [
                                proj.x - dir[0] * Fixed::from_ratio(4, 100),
                                fixed(6.0),
                                proj.y - dir[1] * Fixed::from_ratio(4, 100),
                            ],
                        ) {
                            p.line(t, center, Color::rgba(230, 245, 255, 120), Fixed::ONE);
                        }
                    }
                    ProjStyle::Spark | ProjStyle::Bolt => {
                        // Zigzag arc from tail to head.
                        let tail = [
                            proj.x - dir[0] * Fixed::from_ratio(6, 100),
                            proj.y - dir[1] * Fixed::from_ratio(6, 100),
                        ];
                        let mut prev =
                            project(cam, view, [tail[0], fixed(6.0), tail[1]]).unwrap_or(center);
                        for i in 1..=4 {
                            let f = Fixed::from_int(i) / 4;
                            let side = if i % 2 == 0 { Fixed::ONE } else { -Fixed::ONE };
                            let px = tail[0] + dir[0] * Fixed::from_ratio(6, 100) * f
                                - dir[1] * side * Fixed::from_ratio(2, 100);
                            let py = tail[1]
                                + dir[1] * Fixed::from_ratio(6, 100) * f
                                + dir[0] * side * Fixed::from_ratio(2, 100);
                            let next = project(cam, view, [px, fixed(6.0), py]).unwrap_or(center);
                            p.line(prev, next, color, Fixed::from_int(2));
                            prev = next;
                        }
                        p.disc(
                            center,
                            r * Fixed::from_ratio(6, 10),
                            Color::rgb(255, 255, 220),
                        );
                    }
                    ProjStyle::Orb | ProjStyle::BossOrb => {
                        // Pulsing sphere with three orbiting satellites.
                        let pulse = Fixed::ONE
                            + Fixed::sin_rad(proj.life * 10) * Fixed::from_ratio(15, 100);
                        p.disc(center, r * pulse, Color { a: 170, ..color });
                        p.disc(
                            center,
                            r * pulse * Fixed::from_ratio(5, 10),
                            Color::rgb(240, 220, 255),
                        );
                        for i in 0..3 {
                            let a = proj.life * 6
                                + Fixed::from_int(i) * Fixed::PI * Fixed::from_ratio(2, 3);
                            let o = Point::new(
                                center.x + Fixed::cos_rad(a) * r * 2,
                                center.y + Fixed::sin_rad(a) * r * 2,
                            );
                            p.disc(o, Fixed::from_int(2), color);
                        }
                    }
                    ProjStyle::Spore => {
                        // Jittering blob shedding spores.
                        let j = Fixed::sin_rad(proj.life * 20) * Fixed::from_int(2);
                        p.disc(Point::new(center.x + j, center.y - j), r, color);
                        for i in 0..3 {
                            let a = proj.life * 5
                                + Fixed::from_int(i) * Fixed::PI * Fixed::from_ratio(2, 3);
                            let o = Point::new(
                                center.x + Fixed::cos_rad(a) * r * 2,
                                center.y + Fixed::sin_rad(a) * r * 2,
                            );
                            p.disc(o, Fixed::ONE, Color { a: 140, ..color });
                        }
                    }
                    ProjStyle::Venom => {
                        // Dripping trail under a glossy drop.
                        p.disc(center, r, color);
                        for i in 1..=2 {
                            let d = Point::new(center.x, center.y + Fixed::from_int(i) * r);
                            p.disc(
                                d,
                                r / Fixed::from_int(i + 1),
                                Color {
                                    a: 150 - i as u8 * 50,
                                    ..color
                                },
                            );
                        }
                    }
                    ProjStyle::Grenade => {
                        // Dark-outlined tactical iron pixel bomb + metallic cap + blazing 30 FPS cross spark!
                        let ink = Color::rgba(14, 12, 22, 240);
                        p.disc(center, r + Fixed::from_int(2), ink);
                        p.disc(center, r, Color::rgb(64, 72, 86));
                        p.disc(
                            Point::new(
                                center.x - r * Fixed::from_ratio(22, 100),
                                center.y - r * Fixed::from_ratio(22, 100),
                            ),
                            r * Fixed::from_ratio(46, 100),
                            Color::rgb(118, 130, 148),
                        );
                        p.fill(
                            Rect::new(
                                Fixed::from_int(
                                    (center.x - r * Fixed::from_ratio(36, 100)).to_int() & !1,
                                ),
                                Fixed::from_int(
                                    (center.y - r * Fixed::from_ratio(36, 100)).to_int() & !1,
                                ),
                                Fixed::from_int(2),
                                Fixed::from_int(2),
                            ),
                            Color::rgb(232, 240, 250),
                            Fixed::ZERO,
                        );
                        // Metallic collar & lit fuse cord
                        let collar = Point::new(
                            center.x + r * Fixed::from_ratio(55, 100),
                            center.y - r * Fixed::from_ratio(55, 100),
                        );
                        let fuse = Point::new(
                            center.x + r * Fixed::from_ratio(115, 100),
                            center.y - r * Fixed::from_ratio(115, 100),
                        );
                        p.fill(
                            Rect::new(
                                Fixed::from_int((collar.x.to_int() & !1) - 2),
                                Fixed::from_int((collar.y.to_int() & !1) - 2),
                                Fixed::from_int(4),
                                Fixed::from_int(4),
                            ),
                            Color::rgb(168, 174, 188),
                            Fixed::ZERO,
                        );
                        p.line(collar, fuse, Color::rgb(192, 146, 86), Fixed::from_int(2));
                        let fx = fuse.x.to_int() & !1;
                        let fy = fuse.y.to_int() & !1;
                        let flick = ((clock_ms / 34) & 1) == 0;
                        // Blazing animated pixel spark at fuse tip!
                        p.fill(
                            Rect::new(
                                Fixed::from_int(fx - 4),
                                Fixed::from_int(fy - 1),
                                Fixed::from_int(8),
                                Fixed::from_int(2),
                            ),
                            Color::rgb(255, 138, 36),
                            Fixed::ZERO,
                        );
                        p.fill(
                            Rect::new(
                                Fixed::from_int(fx - 1),
                                Fixed::from_int(fy - 4),
                                Fixed::from_int(2),
                                Fixed::from_int(8),
                            ),
                            Color::rgb(255, 138, 36),
                            Fixed::ZERO,
                        );
                        if flick {
                            p.fill(
                                Rect::new(
                                    Fixed::from_int(fx - 3),
                                    Fixed::from_int(fy - 1),
                                    Fixed::from_int(6),
                                    Fixed::from_int(2),
                                ),
                                Color::rgb(255, 242, 148),
                                Fixed::ZERO,
                            );
                            p.fill(
                                Rect::new(
                                    Fixed::from_int(fx - 1),
                                    Fixed::from_int(fy - 3),
                                    Fixed::from_int(2),
                                    Fixed::from_int(6),
                                ),
                                Color::rgb(255, 252, 224),
                                Fixed::ZERO,
                            );
                        } else {
                            p.fill(
                                Rect::new(
                                    Fixed::from_int(fx - 2),
                                    Fixed::from_int(fy - 2),
                                    Fixed::from_int(4),
                                    Fixed::from_int(4),
                                ),
                                Color::rgb(255, 228, 98),
                                Fixed::ZERO,
                            );
                        }
                    }
                    ProjStyle::Keycap => {
                        // Spectacle keycap: cycling RGB underglow, bevel skirt, lit top
                        // face with a highlight, letter strokes, trail and flight spark.
                        let hue = (spin * 40).to_int().rem_euclid(360);
                        let glow = hue_rgb(hue);
                        let k = r * Fixed::from_ratio(13, 10);
                        p.disc(
                            center,
                            k * Fixed::from_ratio(16, 10),
                            Color { a: 45, ..glow },
                        );
                        let (sn, cs) = (Fixed::sin_rad(spin), Fixed::cos_rad(spin));
                        let q = [
                            Point::new(center.x + (cs - sn) * k, center.y + (sn + cs) * k),
                            Point::new(center.x - (cs + sn) * k, center.y + (cs - sn) * k),
                            Point::new(center.x - (cs - sn) * k, center.y - (sn + cs) * k),
                            Point::new(center.x + (cs + sn) * k, center.y - (cs - sn) * k),
                        ];
                        p.quad(q, Color::rgb(50, 52, 60));
                        let mut top = q;
                        for pt in top.iter_mut() {
                            pt.x = center.x + (pt.x - center.x) * Fixed::from_ratio(66, 100)
                                - k * Fixed::from_ratio(12, 100);
                            pt.y = center.y + (pt.y - center.y) * Fixed::from_ratio(66, 100)
                                - k * Fixed::from_ratio(20, 100);
                        }
                        p.quad(top, Color::rgb(238, 238, 244));
                        p.line(top[0], top[1], Color::rgb(255, 255, 255), Fixed::ONE);
                        let mid = Point::new((top[0].x + top[2].x) / 2, (top[0].y + top[2].y) / 2);
                        let lx = (top[1].x - top[0].x) * Fixed::from_ratio(3, 10);
                        let ly = (top[3].y - top[0].y) * Fixed::from_ratio(3, 10);
                        let ink = Color::rgb(60, 62, 70);
                        match (fixed(proj.x + proj.y).to_int().rem_euclid(4)) as u8 {
                            0 => {
                                p.line(
                                    Point::new(mid.x - lx, mid.y),
                                    Point::new(mid.x + lx, mid.y),
                                    ink,
                                    Fixed::ONE,
                                );
                                p.line(
                                    Point::new(mid.x, mid.y - ly),
                                    Point::new(mid.x, mid.y + ly),
                                    ink,
                                    Fixed::ONE,
                                );
                            }
                            1 => {
                                p.line(
                                    Point::new(mid.x - lx, mid.y - ly),
                                    Point::new(mid.x - lx, mid.y + ly),
                                    ink,
                                    Fixed::ONE,
                                );
                                p.line(
                                    Point::new(mid.x - lx, mid.y + ly),
                                    Point::new(mid.x + lx, mid.y + ly),
                                    ink,
                                    Fixed::ONE,
                                );
                            }
                            2 => {
                                p.line(
                                    Point::new(mid.x - lx, mid.y - ly),
                                    Point::new(mid.x + lx, mid.y - ly),
                                    ink,
                                    Fixed::ONE,
                                );
                                p.line(
                                    Point::new(mid.x, mid.y - ly),
                                    Point::new(mid.x, mid.y + ly),
                                    ink,
                                    Fixed::ONE,
                                );
                            }
                            _ => {
                                p.line(
                                    Point::new(mid.x - lx, mid.y + ly),
                                    Point::new(mid.x + lx, mid.y - ly),
                                    ink,
                                    Fixed::ONE,
                                );
                            }
                        }
                        p.line(
                            Point::new(
                                center.x - dir[0] * k * Fixed::from_ratio(24, 10),
                                center.y - dir[1] * k * Fixed::from_ratio(24, 10),
                            ),
                            Point::new(
                                center.x - dir[0] * k * Fixed::from_ratio(12, 10),
                                center.y - dir[1] * k * Fixed::from_ratio(12, 10),
                            ),
                            Color { a: 90, ..glow },
                            k * Fixed::from_ratio(5, 10),
                        );
                        p.disc(
                            Point::new(
                                center.x - dir[0] * k * Fixed::from_ratio(28, 10),
                                center.y - dir[1] * k * Fixed::from_ratio(28, 10),
                            ),
                            Fixed::from_int(2),
                            Color { a: 140, ..glow },
                        );
                    }
                    ProjStyle::Copy => {
                        // Ctrl+C/V: a pasted page over its source, folded corner, and a
                        // mirrored ghost behind so the pair reads as one duplicated shot.
                        let k = r * Fixed::from_ratio(11, 10);
                        let off = k * Fixed::from_ratio(6, 10);
                        let back = Rect::new(center.x - k - off, center.y - k - off, k * 2, k * 2);
                        p.fill(
                            back,
                            Color { a: 110, ..color },
                            k * Fixed::from_ratio(3, 10),
                        );
                        p.border(
                            back,
                            Color { a: 150, ..color },
                            Fixed::ONE,
                            k * Fixed::from_ratio(3, 10),
                        );
                        let front = Rect::new(center.x - k, center.y - k, k * 2, k * 2);
                        p.fill(
                            front,
                            Color { a: 230, ..color },
                            k * Fixed::from_ratio(3, 10),
                        );
                        p.quad(
                            [
                                Point::new(
                                    front.x + front.w - k * Fixed::from_ratio(6, 10),
                                    front.y,
                                ),
                                Point::new(front.x + front.w, front.y),
                                Point::new(
                                    front.x + front.w,
                                    front.y + k * Fixed::from_ratio(6, 10),
                                ),
                                Point::new(
                                    front.x + front.w - k * Fixed::from_ratio(6, 10),
                                    front.y + k * Fixed::from_ratio(6, 10),
                                ),
                            ],
                            Color::rgb(255, 255, 255),
                        );
                        let gc = Point::new(center.x - dir[0] * k * 2, center.y - dir[1] * k * 2);
                        p.border(
                            Rect::new(gc.x - k, gc.y - k, k * 2, k * 2),
                            Color { a: 70, ..color },
                            Fixed::ONE,
                            Fixed::ZERO,
                        );
                    }
                    ProjStyle::Bsod => {
                        // A flying blue screen: panel, scanlines, RGB-split edges and a
                        // breathing fault frame; the crash itself is an Explosion event.
                        let k = r * Fixed::from_ratio(13, 10);
                        let area = Rect::new(
                            center.x - k,
                            center.y - k * Fixed::from_ratio(8, 10),
                            k * 2,
                            k * Fixed::from_ratio(16, 10),
                        );
                        p.fill(
                            area,
                            Color { a: 230, ..color },
                            k * Fixed::from_ratio(2, 10),
                        );
                        for i in 1..=3i32 {
                            let y = area.y + area.h * Fixed::from_int(i) / 4;
                            p.line(
                                Point::new(area.x, y),
                                Point::new(area.x + area.w, y),
                                Color::rgba(255, 255, 255, 110),
                                Fixed::ONE,
                            );
                        }
                        p.fill(
                            Rect::new(
                                area.x - Fixed::from_int(2),
                                area.y,
                                Fixed::from_int(2),
                                area.h,
                            ),
                            Color::rgba(255, 80, 80, 140),
                            Fixed::ZERO,
                        );
                        p.fill(
                            Rect::new(area.x + area.w, area.y, Fixed::from_int(2), area.h),
                            Color::rgba(80, 255, 255, 140),
                            Fixed::ZERO,
                        );
                        let grow = Fixed::ONE + Fixed::sin_rad(spin) * Fixed::from_ratio(15, 100);
                        p.border(
                            Rect::new(
                                center.x - k * grow,
                                center.y - k * grow,
                                k * grow * 2,
                                k * grow * 2,
                            ),
                            Color { a: 120, ..color },
                            Fixed::ONE,
                            Fixed::ZERO,
                        );
                    }
                    ProjStyle::Regex => {
                        // 正则: a running match box with `.*` glyphs and a dashed pierce
                        // trail. A whiffed match (damage 0, sim emits no hit event) reads
                        // as a struck-through grey box, and flashes the fail cross on the
                        // foe it passes through.
                        let k = r * Fixed::from_ratio(13, 10);
                        let area = Rect::new(
                            center.x - k,
                            center.y - k * Fixed::from_ratio(7, 10),
                            k * 2,
                            k * Fixed::from_ratio(14, 10),
                        );
                        let failed = proj.damage <= Fixed::ZERO;
                        let bc = if failed {
                            Color::rgb(170, 170, 180)
                        } else {
                            color
                        };
                        if failed {
                            for e in 0..4i32 {
                                let (a, b) = match e {
                                    0 => (
                                        Point::new(area.x, area.y),
                                        Point::new(area.x + area.w, area.y),
                                    ),
                                    1 => (
                                        Point::new(area.x, area.y + area.h),
                                        Point::new(area.x + area.w, area.y + area.h),
                                    ),
                                    2 => (
                                        Point::new(area.x, area.y),
                                        Point::new(area.x, area.y + area.h),
                                    ),
                                    _ => (
                                        Point::new(area.x + area.w, area.y),
                                        Point::new(area.x + area.w, area.y + area.h),
                                    ),
                                };
                                let m = Point::new((a.x + b.x) / 2, (a.y + b.y) / 2);
                                let q1 = Point::new((a.x + m.x) / 2, (a.y + m.y) / 2);
                                let q2 = Point::new((m.x + b.x) / 2, (m.y + b.y) / 2);
                                p.line(a, q1, Color { a: 200, ..bc }, Fixed::ONE);
                                p.line(q2, b, Color { a: 200, ..bc }, Fixed::ONE);
                            }
                            p.line(
                                Point::new(area.x, area.y + area.h),
                                Point::new(area.x + area.w, area.y),
                                Color { a: 200, ..bc },
                                Fixed::ONE,
                            );
                        } else {
                            p.border(area, Color { a: 200, ..bc }, Fixed::ONE, Fixed::ZERO);
                            p.disc(
                                Point::new(center.x - k * Fixed::from_ratio(4, 10), center.y),
                                Fixed::from_int(2),
                                bc,
                            );
                            let sx = center.x + k * Fixed::from_ratio(3, 10);
                            for a in 0..3i32 {
                                let ang = Fixed::from_int(a * 60);
                                let (sn, cs) = (Fixed::sin_deg(ang), Fixed::cos_deg(ang));
                                let l = k * Fixed::from_ratio(4, 10);
                                p.line(
                                    Point::new(sx - cs * l, center.y - sn * l),
                                    Point::new(sx + cs * l, center.y + sn * l),
                                    bc,
                                    Fixed::ONE,
                                );
                            }
                        }
                        for g in 1..=2i32 {
                            let off = Fixed::from_int(g) * k * Fixed::from_ratio(14, 10);
                            let a = Point::new(center.x - dir[0] * off, center.y - dir[1] * off);
                            let b = Point::new(
                                center.x - dir[0] * (off + k * Fixed::from_ratio(6, 10)),
                                center.y - dir[1] * (off + k * Fixed::from_ratio(6, 10)),
                            );
                            p.line(
                                a,
                                b,
                                Color {
                                    a: (120 / g as u8).max(30),
                                    ..bc
                                },
                                Fixed::ONE,
                            );
                        }
                        if failed {
                            // The whiff itself: cross out the foe the pattern missed.
                            for e in &sim.enemies {
                                if !sim.tower.live_at(e.x, e.y) {
                                    continue;
                                }
                                if !e.alive {
                                    continue;
                                }
                                let dx = e.x - proj.x;
                                let dy = e.y - proj.y;
                                let sum_r = proj.radius + e.radius;
                                if dx.abs() > sum_r
                                    || dy.abs() > sum_r
                                    || dx * dx + dy * dy > sum_r * sum_r
                                {
                                    continue;
                                }
                                let eb = [fixed(e.x), fixed(6.0), fixed(e.y)];
                                let Some(ec) = project(cam, view, eb) else {
                                    continue;
                                };
                                let er = radius_px(cam, view, eb, fixed(e.kind.def().radius));
                                let xw = er * Fixed::from_ratio(6, 10);
                                p.line(
                                    Point::new(ec.x - xw, ec.y - xw),
                                    Point::new(ec.x + xw, ec.y + xw),
                                    Color::rgba(255, 90, 90, 220),
                                    Fixed::from_int(2),
                                );
                                p.line(
                                    Point::new(ec.x - xw, ec.y + xw),
                                    Point::new(ec.x + xw, ec.y - xw),
                                    Color::rgba(255, 90, 90, 220),
                                    Fixed::from_int(2),
                                );
                                p.border(
                                    Rect::new(ec.x - er, ec.y - er, er * 2, er * 2),
                                    Color::rgba(200, 200, 210, 160),
                                    Fixed::ONE,
                                    Fixed::ZERO,
                                );
                                break;
                            }
                        }
                    }
                    ProjStyle::Merge => {
                        // 合并冲突: dark-outlined pixel diff-conflict badge (`<< | >>`).
                        let kw = (((r * Fixed::from_ratio(13, 10)).to_int() + 1) & !1).clamp(6, 18);
                        let kh = ((kw * 7 / 10) & !1).max(4);
                        let cx = center.x.to_int() & !1;
                        let cy = center.y.to_int() & !1;
                        p.fill(
                            Rect::new(
                                Fixed::from_int(cx - kw - 2),
                                Fixed::from_int(cy - kh - 2),
                                Fixed::from_int(kw * 2 + 4),
                                Fixed::from_int(kh * 2 + 4),
                            ),
                            Color::rgba(18, 10, 26, 238),
                            Fixed::ZERO,
                        );
                        p.fill(
                            Rect::new(
                                Fixed::from_int(cx - kw),
                                Fixed::from_int(cy - kh),
                                Fixed::from_int(kw),
                                Fixed::from_int(kh * 2),
                            ),
                            Color::rgba(232, 74, 86, 224),
                            Fixed::ZERO,
                        );
                        p.fill(
                            Rect::new(
                                Fixed::from_int(cx),
                                Fixed::from_int(cy - kh),
                                Fixed::from_int(kw),
                                Fixed::from_int(kh * 2),
                            ),
                            Color::rgba(74, 216, 134, 224),
                            Fixed::ZERO,
                        );
                        p.fill(
                            Rect::new(
                                Fixed::from_int(cx - 1),
                                Fixed::from_int(cy - kh - 2),
                                Fixed::from_int(2),
                                Fixed::from_int(kh * 2 + 4),
                            ),
                            Color::rgb(255, 252, 236),
                            Fixed::ZERO,
                        );
                        for side in [-1i32, 1] {
                            let sx = cx + side * (kw / 2).max(2);
                            p.fill(
                                Rect::new(
                                    Fixed::from_int(sx - 2),
                                    Fixed::from_int(cy - 2),
                                    Fixed::from_int(4),
                                    Fixed::from_int(4),
                                ),
                                Color::rgb(255, 246, 240),
                                Fixed::ZERO,
                            );
                        }
                    }
                    ProjStyle::CtrlF => {
                        // Ctrl+F: dark-backed pixel search capsule with bold cyan lens & blinking caret.
                        let kw = (((r * Fixed::from_ratio(15, 10)).to_int() + 1) & !1).clamp(8, 20);
                        let kh = ((kw / 2) & !1).max(4);
                        let cx = center.x.to_int() & !1;
                        let cy = center.y.to_int() & !1;
                        p.fill(
                            Rect::new(
                                Fixed::from_int(cx - kw - 2),
                                Fixed::from_int(cy - kh - 2),
                                Fixed::from_int(kw * 2 + 4),
                                Fixed::from_int(kh * 2 + 4),
                            ),
                            Color::rgba(14, 20, 36, 238),
                            Fixed::ZERO,
                        );
                        p.fill(
                            Rect::new(
                                Fixed::from_int(cx - kw),
                                Fixed::from_int(cy - kh),
                                Fixed::from_int(kw * 2),
                                Fixed::from_int(kh * 2),
                            ),
                            Color::rgba(28, 52, 78, 228),
                            Fixed::ZERO,
                        );
                        p.border(
                            Rect::new(
                                Fixed::from_int(cx - kw),
                                Fixed::from_int(cy - kh),
                                Fixed::from_int(kw * 2),
                                Fixed::from_int(kh * 2),
                            ),
                            Color { a: 245, ..color },
                            Fixed::from_int(2),
                            Fixed::ZERO,
                        );
                        if Fixed::sin_rad(proj.life * 12) > Fixed::ZERO {
                            p.fill(
                                Rect::new(
                                    Fixed::from_int(cx + kw / 2),
                                    Fixed::from_int(cy - kh + 2),
                                    Fixed::from_int(2),
                                    Fixed::from_int((kh * 2 - 4).max(2)),
                                ),
                                Color::rgb(236, 255, 250),
                                Fixed::ZERO,
                            );
                        }
                        p.fill(
                            Rect::new(
                                Fixed::from_int(cx - kw / 2 - 2),
                                Fixed::from_int(cy - 2),
                                Fixed::from_int(4),
                                Fixed::from_int(4),
                            ),
                            Color::rgb(138, 250, 255),
                            Fixed::ZERO,
                        );
                    }
                    ProjStyle::Rice => {
                        // Rice grain: stretched along travel, dark ink outline on enemy shots, white core.
                        let l = r * Fixed::from_ratio(26, 10);
                        let w = r * Fixed::from_ratio(8, 10);
                        if !proj.from_player {
                            let lo = l + Fixed::ONE;
                            let wo = w + Fixed::ONE;
                            p.quad(
                                [
                                    Point::new(
                                        center.x + dir[0] * lo + perp[0] * wo,
                                        center.y + dir[1] * lo + perp[1] * wo,
                                    ),
                                    Point::new(
                                        center.x + dir[0] * lo - perp[0] * wo,
                                        center.y + dir[1] * lo - perp[1] * wo,
                                    ),
                                    Point::new(
                                        center.x - dir[0] * lo - perp[0] * wo,
                                        center.y - dir[1] * lo - perp[1] * wo,
                                    ),
                                    Point::new(
                                        center.x - dir[0] * lo + perp[0] * wo,
                                        center.y - dir[1] * lo + perp[1] * wo,
                                    ),
                                ],
                                Color::rgba(12, 8, 20, 224),
                            );
                        }
                        p.quad(
                            [
                                Point::new(
                                    center.x + dir[0] * l + perp[0] * w,
                                    center.y + dir[1] * l + perp[1] * w,
                                ),
                                Point::new(
                                    center.x + dir[0] * l - perp[0] * w,
                                    center.y + dir[1] * l - perp[1] * w,
                                ),
                                Point::new(
                                    center.x - dir[0] * l - perp[0] * w,
                                    center.y - dir[1] * l - perp[1] * w,
                                ),
                                Point::new(
                                    center.x - dir[0] * l + perp[0] * w,
                                    center.y - dir[1] * l + perp[1] * w,
                                ),
                            ],
                            color,
                        );
                        p.disc(
                            center,
                            r * Fixed::from_ratio(4, 10),
                            Color::rgb(255, 255, 255),
                        );
                    }
                    ProjStyle::Kunai => {
                        // 3-tone hue-shifted dark-outlined pixel Kunai: shaded lower facet, bright upper
                        // facet, blazing white specular spine, grip & ring tail.
                        let l = r * Fixed::from_ratio(18, 10);
                        let lo = l + Fixed::from_int(2);
                        let w = r * Fixed::from_ratio(7, 10);
                        let wo = w + Fixed::from_int(2);
                        let tip = Point::new(center.x + dir[0] * l, center.y + dir[1] * l);
                        let tail = Point::new(
                            center.x - dir[0] * l * Fixed::from_ratio(4, 10),
                            center.y - dir[1] * l * Fixed::from_ratio(4, 10),
                        );
                        let side_a = Point::new(center.x + perp[0] * w, center.y + perp[1] * w);
                        let side_b = Point::new(center.x - perp[0] * w, center.y - perp[1] * w);
                        let shade = Color::rgb(
                            (u16::from(color.r) * 62 / 100) as u8,
                            (u16::from(color.g) * 52 / 100) as u8,
                            (u16::from(color.b) * 72 / 100) as u8,
                        );
                        let hi = Color::rgb(
                            color.r.saturating_add(48),
                            color.g.saturating_add(64),
                            color.b.saturating_add(42),
                        );
                        p.quad(
                            [
                                Point::new(center.x + dir[0] * lo, center.y + dir[1] * lo),
                                Point::new(center.x + perp[0] * wo, center.y + perp[1] * wo),
                                Point::new(
                                    center.x - dir[0] * lo * Fixed::from_ratio(4, 10),
                                    center.y - dir[1] * lo * Fixed::from_ratio(4, 10),
                                ),
                                Point::new(center.x - perp[0] * wo, center.y - perp[1] * wo),
                            ],
                            Color::rgba(14, 12, 24, 235),
                        );
                        // Shaded facet + lit bevel facet
                        p.quad([tip, side_a, tail, tip], shade);
                        p.quad([tip, tail, side_b, tip], hi);
                        p.line(
                            center,
                            Point::new(
                                center.x + dir[0] * l * Fixed::from_ratio(85, 100),
                                center.y + dir[1] * l * Fixed::from_ratio(85, 100),
                            ),
                            Color::rgb(255, 252, 244),
                            Fixed::from_int(2),
                        );
                        let back = Point::new(center.x - dir[0] * r * 2, center.y - dir[1] * r * 2);
                        p.line(center, back, shade, Fixed::from_int(2));
                        p.ring(
                            back,
                            r * Fixed::from_ratio(5, 10),
                            color,
                            Fixed::from_int(2),
                        );
                    }
                    ProjStyle::Scale => {
                        // 3-tone dark-outlined tapered pixel crescent blade (deep shaded inner curve,
                        // vibrant midtone body, gleaming white leading crest; zero AA arc!).
                        let base_ang = Fixed::atan2(dir[1], dir[0]);
                        let half_span = Fixed::from_ratio(108, 100);
                        let r_out = r * Fixed::from_ratio(128, 100);
                        let r_in = r * Fixed::from_ratio(56, 100);
                        let ink = Color::rgba(14, 12, 24, 235);
                        let shade = Color::rgb(
                            (u16::from(color.r) * 64 / 100) as u8,
                            (u16::from(color.g) * 52 / 100) as u8,
                            (u16::from(color.b) * 76 / 100) as u8,
                        );
                        let mut out_pts = [Point::ZERO; 6];
                        let mut mid_pts = [Point::ZERO; 6];
                        let mut in_pts = [Point::ZERO; 6];
                        let mut ink_out = [Point::ZERO; 6];
                        let mut ink_in = [Point::ZERO; 6];
                        for i in 0..6i32 {
                            let f = Fixed::from_int(i) / 5;
                            let a = base_ang - half_span + half_span * 2 * f;
                            let t = (Fixed::ONE
                                - (f - Fixed::HALF).abs() * Fixed::from_ratio(16, 10))
                            .max(Fixed::from_ratio(18, 100));
                            let ri = r_out - (r_out - r_in) * t;
                            let rm = (r_out + ri) * Fixed::HALF;
                            let (sn, cs) = (Fixed::sin_rad(a), Fixed::cos_rad(a));
                            out_pts[i as usize] =
                                Point::new(center.x + cs * r_out, center.y + sn * r_out);
                            mid_pts[i as usize] =
                                Point::new(center.x + cs * rm, center.y + sn * rm);
                            in_pts[i as usize] = Point::new(center.x + cs * ri, center.y + sn * ri);
                            ink_out[i as usize] = Point::new(
                                center.x + cs * (r_out + Fixed::from_int(2)),
                                center.y + sn * (r_out + Fixed::from_int(2)),
                            );
                            ink_in[i as usize] = Point::new(
                                center.x + cs * (ri - Fixed::from_int(2)).max(Fixed::ONE),
                                center.y + sn * (ri - Fixed::from_int(2)).max(Fixed::ONE),
                            );
                        }
                        for seg in 0..5usize {
                            p.quad(
                                [ink_out[seg], ink_out[seg + 1], ink_in[seg + 1], ink_in[seg]],
                                ink,
                            );
                        }
                        for seg in 0..5usize {
                            p.quad(
                                [mid_pts[seg], mid_pts[seg + 1], in_pts[seg + 1], in_pts[seg]],
                                shade,
                            );
                            p.quad(
                                [
                                    out_pts[seg],
                                    out_pts[seg + 1],
                                    mid_pts[seg + 1],
                                    mid_pts[seg],
                                ],
                                color,
                            );
                        }
                        for seg in 1..4usize {
                            p.line(
                                out_pts[seg],
                                out_pts[seg + 1],
                                Color::rgba(255, 250, 246, 240),
                                Fixed::from_int(2),
                            );
                        }
                    }
                    ProjStyle::Star => {
                        // 3-tone dark-outlined symmetrical 4-pointed spinning arcade pixel star!
                        let ink = Color::rgba(14, 12, 24, 235);
                        let hi = Color::rgb(
                            color.r.saturating_add(58),
                            color.g.saturating_add(74),
                            color.b.saturating_add(52),
                        );
                        let l_out = r * Fixed::from_ratio(185, 100);
                        let w_mid = r * Fixed::from_ratio(58, 100);
                        let lo = l_out + Fixed::from_int(2);
                        let wo = w_mid + Fixed::from_int(2);
                        // Three layered passes: dark outline -> vibrant rays -> warm luminous inner star!
                        for pass in 0..3 {
                            let (rl, rw, col) = match pass {
                                0 => (lo, wo, ink),
                                1 => (l_out, w_mid, color),
                                _ => (
                                    l_out * Fixed::from_ratio(62, 100),
                                    w_mid * Fixed::from_ratio(68, 100),
                                    hi,
                                ),
                            };
                            for i in 0..2i32 {
                                let a = spin + Fixed::from_int(i) * (Fixed::PI * Fixed::HALF);
                                let (sn, cs) = (Fixed::sin_rad(a), Fixed::cos_rad(a));
                                p.quad(
                                    [
                                        Point::new(center.x + cs * rl, center.y + sn * rl),
                                        Point::new(center.x - sn * rw, center.y + cs * rw),
                                        Point::new(center.x - cs * rl, center.y - sn * rl),
                                        Point::new(center.x + sn * rw, center.y - cs * rw),
                                    ],
                                    col,
                                );
                            }
                        }
                        p.disc(
                            center,
                            r * Fixed::from_ratio(48, 100),
                            Color::rgb(255, 254, 246),
                        );
                    }
                    ProjStyle::Heart => {
                        // Heart: two lobes over a point.
                        let o = r * Fixed::from_ratio(5, 10);
                        p.disc(
                            Point::new(
                                center.x + perp[0] * o - dir[0] * o,
                                center.y + perp[1] * o - dir[1] * o,
                            ),
                            r * Fixed::from_ratio(7, 10),
                            color,
                        );
                        p.disc(
                            Point::new(
                                center.x - perp[0] * o - dir[0] * o,
                                center.y - perp[1] * o - dir[1] * o,
                            ),
                            r * Fixed::from_ratio(7, 10),
                            color,
                        );
                        p.quad(
                            [
                                Point::new(center.x + perp[0] * r, center.y + perp[1] * r),
                                Point::new(center.x - perp[0] * r, center.y - perp[1] * r),
                                Point::new(
                                    center.x + dir[0] * r * Fixed::from_ratio(13, 10),
                                    center.y + dir[1] * r * Fixed::from_ratio(13, 10),
                                ),
                                Point::new(
                                    center.x + dir[0] * r * Fixed::from_ratio(13, 10),
                                    center.y + dir[1] * r * Fixed::from_ratio(13, 10),
                                ),
                            ],
                            color,
                        );
                    }
                    ProjStyle::Butterfly => {
                        // Butterfly: two wings flapping on the life clock.
                        let flap = Fixed::from_ratio(4, 10)
                            + Fixed::sin_rad(proj.life * 20).abs() * Fixed::from_ratio(8, 10);
                        for s in [-1i32, 1] {
                            let wx = perp[0] * Fixed::from_int(s);
                            let wy = perp[1] * Fixed::from_int(s);
                            p.quad(
                                [
                                    Point::new(center.x, center.y),
                                    Point::new(
                                        center.x
                                            + wx * r * Fixed::from_ratio(16, 10)
                                            + dir[0] * r * flap,
                                        center.y
                                            + wy * r * Fixed::from_ratio(16, 10)
                                            + dir[1] * r * flap,
                                    ),
                                    Point::new(
                                        center.x + wx * r * Fixed::from_ratio(12, 10)
                                            - dir[0] * r * flap,
                                        center.y + wy * r * Fixed::from_ratio(12, 10)
                                            - dir[1] * r * flap,
                                    ),
                                    Point::new(
                                        center.x + wx * r * Fixed::from_ratio(4, 10),
                                        center.y + wy * r * Fixed::from_ratio(4, 10),
                                    ),
                                ],
                                color,
                            );
                        }
                        p.line(
                            Point::new(center.x - dir[0] * r, center.y - dir[1] * r),
                            Point::new(center.x + dir[0] * r, center.y + dir[1] * r),
                            Color::rgb(255, 255, 255),
                            Fixed::ONE,
                        );
                    }
                    ProjStyle::Ofuda => {
                        // Ofuda: a paper card with two character strokes.
                        let w = r * Fixed::from_ratio(9, 10);
                        let h = r * Fixed::from_ratio(16, 10);
                        let area = Rect::new(center.x - w, center.y - h, w * 2, h * 2);
                        if !proj.from_player {
                            p.fill(
                                Rect::new(
                                    area.x - Fixed::ONE,
                                    area.y - Fixed::ONE,
                                    area.w + Fixed::from_int(2),
                                    area.h + Fixed::from_int(2),
                                ),
                                Color::rgba(12, 8, 20, 224),
                                Fixed::ZERO,
                            );
                        }
                        p.fill(area, Color { a: 230, ..color }, Fixed::ONE);
                        p.border(area, Color::rgb(200, 60, 50), Fixed::ONE, Fixed::ONE);
                        p.line(
                            Point::new(center.x, area.y + h * Fixed::from_ratio(4, 10)),
                            Point::new(center.x, area.y + h * Fixed::from_ratio(16, 10)),
                            Color::rgb(60, 40, 40),
                            Fixed::ONE,
                        );
                        p.line(
                            Point::new(center.x - w * Fixed::from_ratio(5, 10), center.y),
                            Point::new(center.x + w * Fixed::from_ratio(5, 10), center.y),
                            Color::rgb(60, 40, 40),
                            Fixed::ONE,
                        );
                    }
                    ProjStyle::Magatama => {
                        // Magatama: comma head with a curved tapering tail.
                        p.disc(center, r, color);
                        p.quad(
                            [
                                Point::new(center.x + perp[0] * r, center.y + perp[1] * r),
                                Point::new(
                                    center.x - dir[0] * r * Fixed::from_ratio(18, 10)
                                        + perp[0] * r * Fixed::from_ratio(6, 10),
                                    center.y - dir[1] * r * Fixed::from_ratio(18, 10)
                                        + perp[1] * r * Fixed::from_ratio(6, 10),
                                ),
                                Point::new(
                                    center.x
                                        - dir[0] * r * 2
                                        - perp[0] * r * Fixed::from_ratio(2, 10),
                                    center.y
                                        - dir[1] * r * 2
                                        - perp[1] * r * Fixed::from_ratio(2, 10),
                                ),
                                Point::new(
                                    center.x - perp[0] * r * Fixed::from_ratio(4, 10),
                                    center.y - perp[1] * r * Fixed::from_ratio(4, 10),
                                ),
                            ],
                            color,
                        );
                        p.disc(
                            Point::new(
                                center.x + dir[0] * r * Fixed::from_ratio(3, 10),
                                center.y + dir[1] * r * Fixed::from_ratio(3, 10),
                            ),
                            r * Fixed::from_ratio(3, 10),
                            Color::rgb(255, 255, 255),
                        );
                    }
                    ProjStyle::Needle => {
                        // Dark-outlined 3-tone crystal lance with bright specular eye.
                        let l = r * Fixed::from_ratio(34, 10);
                        let tail = Point::new(center.x - dir[0] * l, center.y - dir[1] * l);
                        let tip = Point::new(center.x + dir[0] * l, center.y + dir[1] * l);
                        p.line(tail, tip, Color::rgba(16, 12, 28, 232), Fixed::from_int(6));
                        p.line(tail, tip, color, Fixed::from_int(2));
                        let cx = (center.x.to_int() & !1) - 1;
                        let cy = (center.y.to_int() & !1) - 1;
                        p.fill(
                            Rect::new(
                                Fixed::from_int(cx),
                                Fixed::from_int(cy),
                                Fixed::from_int(2),
                                Fixed::from_int(2),
                            ),
                            Color::rgb(255, 254, 240),
                            Fixed::ZERO,
                        );
                    }
                    ProjStyle::Ring => {
                        // Dark-outlined hollow plasma ring with glowing white-hot core lip.
                        let bw = (r * Fixed::from_ratio(45, 100)).max(Fixed::from_int(2));
                        p.ring(
                            center,
                            r + Fixed::from_int(2),
                            Color::rgba(18, 10, 30, 232),
                            bw + Fixed::from_int(4),
                        );
                        p.ring(center, r, color, bw);
                        p.ring(
                            center,
                            r * Fixed::from_ratio(72, 100),
                            Color::rgba(255, 250, 236, 210),
                            Fixed::from_int(2),
                        );
                    }
                    ProjStyle::Basketball => {
                        // Crisp spinning pixel-art orange basketball with dark outline,
                        // burnt-orange shadow crescent, specular gleam & rotating black seams!
                        let br = r.max(Fixed::from_int(8));
                        let spin = proj.life * 7;
                        let ca = Fixed::cos_rad(spin);
                        let sa = Fixed::sin_rad(spin);
                        let seam_col = Color::rgba(28, 16, 12, 235);
                        p.disc(
                            center,
                            br + Fixed::from_int(4),
                            Color::rgba(255, 142, 36, 48),
                        );
                        p.disc(
                            center,
                            br + Fixed::from_int(2),
                            Color::rgba(22, 12, 10, 240),
                        );
                        p.disc(center, br, Color::rgb(198, 76, 18));
                        p.disc(
                            Point::new(center.x - Fixed::ONE, center.y - Fixed::ONE),
                            br - Fixed::ONE,
                            color,
                        );
                        // Equatorial & meridian rotating basketball seam curves.
                        let ex = ca * (br - Fixed::ONE);
                        let ey = sa * (br - Fixed::ONE);
                        let px = -sa * (br - Fixed::ONE);
                        let py = ca * (br - Fixed::ONE);
                        p.line(
                            Point::new(center.x - ex, center.y - ey),
                            Point::new(center.x + ex, center.y + ey),
                            seam_col,
                            Fixed::from_int(2),
                        );
                        p.line(
                            Point::new(center.x - px, center.y - py),
                            Point::new(center.x + px, center.y + py),
                            seam_col,
                            Fixed::from_int(2),
                        );
                        // Warm top-left specular pixel highlight.
                        p.disc(
                            Point::new(
                                center.x - br * Fixed::from_ratio(35, 100),
                                center.y - br * Fixed::from_ratio(35, 100),
                            ),
                            Fixed::from_int(2),
                            Color::rgb(255, 224, 152),
                        );
                    }
                    ProjStyle::Cleaver => {
                        // Butcher's rapidly spinning boomerang heavy cleaver: metallic silver blade,
                        // crimson cutting edge, dark handle with brass rivet, & curved spin wake!
                        let cr = r.clamp(Fixed::from_int(10), Fixed::from_int(26));
                        let spin_deg = ((clock_ms * 11 / 10) % 360) as i32;
                        let a = Fixed::from_int(spin_deg);
                        let ca = Fixed::cos_deg(a);
                        let sa = Fixed::sin_deg(a);
                        let pt = |u: i32, v: i32| -> Point {
                            let uf = cr * Fixed::from_ratio(u, 100);
                            let vf = cr * Fixed::from_ratio(v, 100);
                            Point::new(center.x + ca * uf - sa * vf, center.y + sa * uf + ca * vf)
                        };
                        // Curved spinning boomerang motion wake trailing behind the cleaver edge!
                        let wake_r = cr * Fixed::from_ratio(118, 100);
                        let mut prev_w: Option<Point> = None;
                        for k in 0..=4i32 {
                            let wa = Fixed::from_int((spin_deg - 115 + k * 28).rem_euclid(360));
                            let wp = Point::new(
                                center.x + Fixed::cos_deg(wa) * wake_r,
                                center.y + Fixed::sin_deg(wa) * wake_r,
                            );
                            if let Some(p0) = prev_w {
                                let alpha = (48 + k * 34).clamp(40, 195) as u8;
                                p.line(p0, wp, Color::rgba(226, 48, 66, alpha), Fixed::from_int(4));
                                p.line(
                                    p0,
                                    wp,
                                    Color::rgba(232, 244, 255, (u16::from(alpha) * 4 / 5) as u8),
                                    Fixed::from_int(2),
                                );
                            }
                            prev_w = Some(wp);
                        }
                        let ink = Color::rgba(18, 12, 26, 244);
                        // Dark obsidian ink silhouette behind handle + heavy rectangular blade.
                        p.quad(
                            [pt(-126, -34), pt(-14, -34), pt(-14, 34), pt(-126, 34)],
                            ink,
                        );
                        p.quad([pt(-34, -80), pt(126, -80), pt(126, 80), pt(-34, 80)], ink);
                        // Stout dark-wood handle + bright brass rivet.
                        p.quad(
                            [pt(-114, -22), pt(-22, -22), pt(-22, 22), pt(-114, 22)],
                            Color::rgb(96, 52, 34),
                        );
                        p.quad(
                            [pt(-108, -20), pt(-26, -20), pt(-26, -4), pt(-108, -4)],
                            Color::rgb(148, 86, 52),
                        );
                        p.disc(pt(-74, 0), Fixed::from_int(2), Color::rgb(248, 206, 86));
                        // Heavy steel blade body + sunlit upper bevel + crimson stained edge!
                        p.quad(
                            [pt(-24, -68), pt(114, -68), pt(114, 68), pt(-24, 68)],
                            Color::rgb(164, 182, 208),
                        );
                        p.quad(
                            [pt(-24, -68), pt(114, -68), pt(114, -18), pt(-24, -18)],
                            Color::rgb(228, 240, 252),
                        );
                        p.quad(
                            [pt(-24, 34), pt(114, 34), pt(114, 68), pt(-24, 68)],
                            Color::rgb(226, 46, 62),
                        );
                        p.line(
                            pt(-18, 56),
                            pt(108, 56),
                            Color::rgb(255, 198, 204),
                            Fixed::from_int(2),
                        );
                        // Signature butcher cleaver hanging hole near outer blade corner.
                        p.disc(pt(82, -36), Fixed::from_int(2), ink);
                    }
                    ProjStyle::Sword => {
                        // Tyrant recalling Judgment Greatsword: large gleaming crimson-gold flying blade
                        // aligned cleanly to its screen-space velocity vector `(dir, perp)` + golden-crimson wake!
                        let size = (r * Fixed::from_ratio(185, 100))
                            .clamp(Fixed::from_int(14), Fixed::from_int(36));
                        let pt = |u: i32, v: i32| {
                            Point::new(
                                center.x + (dir[0] * u + perp[0] * v) * size / 100,
                                center.y + (dir[1] * u + perp[1] * v) * size / 100,
                            )
                        };
                        // Long blazing golden-crimson blade wake trailing behind the recalling sword!
                        let wake_tail = pt(-270, 0);
                        let wake_mid = pt(-120, 0);
                        let blade_tip = pt(155, 0);
                        p.line(
                            wake_tail,
                            blade_tip,
                            Color::rgba(255, 52, 74, 96),
                            (size * Fixed::from_ratio(72, 100)).max(Fixed::from_int(8)),
                        );
                        p.line(
                            wake_mid,
                            blade_tip,
                            Color::rgba(255, 206, 62, 178),
                            (size * Fixed::from_ratio(38, 100)).max(Fixed::from_int(4)),
                        );
                        p.line(
                            wake_mid,
                            blade_tip,
                            Color::rgba(255, 250, 214, 224),
                            Fixed::from_int(2),
                        );
                        // Trailing crimson-gold wake sparkles!
                        let spark_tick = ((clock_ms / 24) % 4) as i32;
                        for &(su, sv) in
                            &[(-155 - spark_tick * 12, 24), (-205 + spark_tick * 8, -22)]
                        {
                            let sp = pt(su, sv);
                            p.fill(
                                Rect::new(
                                    Fixed::from_int((sp.x.to_int() & !1) - 2),
                                    Fixed::from_int((sp.y.to_int() & !1) - 2),
                                    Fixed::from_int(4),
                                    Fixed::from_int(4),
                                ),
                                Color::rgba(255, 232, 118, 228),
                                Fixed::ZERO,
                            );
                        }

                        let ink = Color::rgba(24, 10, 22, 246);
                        // Dark obsidian silhouette framing blade, winged crossguard, grip, and pommel.
                        p.quad(
                            [pt(-126, -24), pt(-38, -24), pt(-38, 24), pt(-126, 24)],
                            ink,
                        );
                        p.quad([pt(-58, -86), pt(-22, -86), pt(-22, 86), pt(-58, 86)], ink);
                        p.quad([pt(-36, -34), pt(118, -26), pt(168, 0), pt(-36, 0)], ink);
                        p.quad([pt(-36, 0), pt(168, 0), pt(118, 26), pt(-36, 34)], ink);

                        // Crimson-wrapped hilt grip & golden executive pommel!
                        p.quad(
                            [pt(-112, -14), pt(-46, -14), pt(-46, 14), pt(-112, 14)],
                            Color::rgb(138, 34, 52),
                        );
                        p.disc(
                            pt(-114, 0),
                            (size * Fixed::from_ratio(18, 100)).max(Fixed::from_int(3)),
                            Color::rgb(255, 214, 72),
                        );

                        // Winged golden crossguard + blazing ruby center jewel!
                        p.quad(
                            [pt(-50, -76), pt(-30, -76), pt(-30, 76), pt(-50, 76)],
                            Color::rgb(246, 194, 54),
                        );
                        p.quad(
                            [pt(-48, -72), pt(-36, -72), pt(-36, 0), pt(-48, 0)],
                            Color::rgb(255, 244, 168),
                        );
                        p.disc(
                            pt(-40, 0),
                            (size * Fixed::from_ratio(16, 100)).max(Fixed::from_int(3)),
                            Color::rgb(255, 48, 72),
                        );

                        // Faceted double-edged crimson-gold Judgment Greatsword blade!
                        p.quad(
                            [pt(-28, -24), pt(112, -18), pt(154, 0), pt(-28, 0)],
                            Color::rgb(255, 236, 174),
                        );
                        p.quad(
                            [pt(-28, 0), pt(154, 0), pt(112, 18), pt(-28, 24)],
                            Color::rgb(246, 72, 74),
                        );
                        // Incandescent central fuller line glowing along the blade spine!
                        p.line(
                            pt(-24, 0),
                            pt(136, 0),
                            Color::rgb(255, 254, 236),
                            Fixed::from_int(2),
                        );
                    }
                    ProjStyle::BigOrb => {
                        // Dark-outlined pulsing orb with luminous inner core & subtle outer aura.
                        let pulse =
                            Fixed::ONE + Fixed::sin_rad(proj.life * 8) * Fixed::from_ratio(12, 100);
                        let br = r * pulse;
                        p.disc(
                            center,
                            r * Fixed::from_ratio(21, 10),
                            Color { a: 36, ..color },
                        );
                        p.disc(
                            center,
                            br + Fixed::from_int(2),
                            Color::rgba(14, 12, 24, 225),
                        );
                        p.disc(center, br, color);
                        p.disc(
                            center,
                            br * Fixed::from_ratio(48, 100),
                            Color::rgb(255, 255, 255),
                        );
                    }
                    ProjStyle::Laser => {
                        // Straight laser: glowing strip with blazing white core, 60Hz travelling
                        // plasma beads, and animated tip flare!
                        let speed = (proj.vx * proj.vx + proj.vy * proj.vy).sqrt();
                        let l = speed * Fixed::from_ratio(12, 100);
                        let w = r
                            * (Fixed::ONE
                                + Fixed::sin_rad(proj.life * 30) * Fixed::from_ratio(3, 10));
                        let a = Point::new(center.x - dir[0] * l, center.y - dir[1] * l);
                        let b = Point::new(center.x + dir[0] * l, center.y + dir[1] * l);
                        let world_l = (l * Fixed::from_ratio(6, 10))
                            .clamp(Fixed::from_int(16), Fixed::from_int(72));
                        let la_w = [
                            base[0] - world_dir[0] * world_l,
                            base[1],
                            base[2] - world_dir[1] * world_l,
                        ];
                        let lb_w = [
                            base[0] + world_dir[0] * world_l,
                            base[1],
                            base[2] + world_dir[1] * world_l,
                        ];
                        p.with_segment_depth(cam, view, la_w, lb_w, Fixed::from_int(-6), |p| {
                            if !proj.from_player {
                                p.line(a, b, Color::rgba(12, 8, 20, 210), w + Fixed::from_int(2));
                            }
                            p.line(a, b, Color { a: 68, ..color }, w * 2);
                            p.line(a, b, Color { a: 185, ..color }, w);
                            p.line(
                                a,
                                b,
                                Color::rgba(255, 255, 255, 235),
                                (w * Fixed::from_ratio(4, 10)).max(Fixed::ONE),
                            );
                            let phase = ((clock_ms / 18) % 100) as i32;
                            for k in 0..3i32 {
                                let frac = Fixed::from_ratio((phase + k * 33) % 100, 100);
                                let px = ((a.x + (b.x - a.x) * frac).to_int() & !1) - 2;
                                let py = ((a.y + (b.y - a.y) * frac).to_int() & !1) - 2;
                                p.fill(
                                    Rect::new(
                                        Fixed::from_int(px),
                                        Fixed::from_int(py),
                                        Fixed::from_int(4),
                                        Fixed::from_int(4),
                                    ),
                                    Color::rgba(255, 255, 240, 240),
                                    Fixed::ZERO,
                                );
                            }
                            p.disc(b, w, Color { a: 180, ..color });
                            p.fill(
                                Rect::new(
                                    Fixed::from_int((b.x.to_int() & !1) - 2),
                                    Fixed::from_int((b.y.to_int() & !1) - 2),
                                    Fixed::from_int(4),
                                    Fixed::from_int(4),
                                ),
                                Color::rgba(255, 255, 255, 248),
                                Fixed::ZERO,
                            );
                        });
                    }
                    ProjStyle::CurveLaser => {
                        // Curve laser: undulating plasma ribbon with bright white core & animated beads!
                        let l = fixed(60.0);
                        let mut prev = center;
                        for i in 1..=6i32 {
                            let f = Fixed::from_int(i) / 6;
                            let side = Fixed::sin_rad(spin + f * Fixed::PI * 2)
                                * r
                                * Fixed::from_ratio(15, 10);
                            let pt = Point::new(
                                center.x + dir[0] * l * (f * 2 - Fixed::ONE) + perp[0] * side,
                                center.y + dir[1] * l * (f * 2 - Fixed::ONE) + perp[1] * side,
                            );
                            p.line(
                                prev,
                                pt,
                                Color { a: 68, ..color },
                                r * Fixed::from_ratio(14, 10),
                            );
                            p.line(
                                prev,
                                pt,
                                Color { a: 195, ..color },
                                r * Fixed::from_ratio(6, 10),
                            );
                            p.line(prev, pt, Color::rgba(255, 255, 255, 215), Fixed::ONE);
                            if i == 2 || i == 4 || i == 6 {
                                p.fill(
                                    Rect::new(
                                        Fixed::from_int((pt.x.to_int() & !1) - 2),
                                        Fixed::from_int((pt.y.to_int() & !1) - 2),
                                        Fixed::from_int(4),
                                        Fixed::from_int(4),
                                    ),
                                    Color::rgba(255, 255, 240, 235),
                                    Fixed::ZERO,
                                );
                            }
                            prev = pt;
                        }
                    }
                    ProjStyle::Arrow => {
                        // Dedicated directional pixel arrow: dark ink outline, wooden shaft,
                        // faceted broadhead tip, and crisp tail fletching along travel.
                        let n = norm(dir);
                        let p_vec = [-n[1], n[0]];
                        let half_len = (r * Fixed::from_ratio(28, 10))
                            .clamp(Fixed::from_int(8), Fixed::from_int(22));
                        let head_l = (r * Fixed::from_ratio(11, 10))
                            .clamp(Fixed::from_int(4), Fixed::from_int(9));
                        let head_w = (r * Fixed::from_ratio(85, 100))
                            .clamp(Fixed::from_int(3), Fixed::from_int(7));
                        let fletch_l = (r * Fixed::from_ratio(9, 10))
                            .clamp(Fixed::from_int(3), Fixed::from_int(7));
                        let fletch_w = (r * Fixed::from_ratio(75, 100))
                            .clamp(Fixed::from_int(3), Fixed::from_int(6));
                        let tip =
                            Point::new(center.x + n[0] * half_len, center.y + n[1] * half_len);
                        let tail =
                            Point::new(center.x - n[0] * half_len, center.y - n[1] * half_len);
                        let ink = Color::rgba(14, 10, 22, 232);
                        let shaft_col = Color::rgb(186, 134, 82);
                        let fletch_col = Color::rgb(248, 246, 236);

                        // Fletching feathers at tail (`V` swept backward).
                        let f_root = Point::new(
                            tail.x + n[0] * (fletch_l * Fixed::HALF),
                            tail.y + n[1] * (fletch_l * Fixed::HALF),
                        );
                        let f_back_x = tail.x - n[0] * (fletch_l * Fixed::HALF);
                        let f_back_y = tail.y - n[1] * (fletch_l * Fixed::HALF);
                        let fl = Point::new(
                            f_back_x + p_vec[0] * fletch_w,
                            f_back_y + p_vec[1] * fletch_w,
                        );
                        let fr = Point::new(
                            f_back_x - p_vec[0] * fletch_w,
                            f_back_y - p_vec[1] * fletch_w,
                        );
                        p.line(f_root, fl, ink, Fixed::from_int(3));
                        p.line(f_root, fr, ink, Fixed::from_int(3));
                        // Shaft dark backing + warm wood core.
                        p.line(tail, tip, ink, Fixed::from_int(4));
                        p.line(f_root, fl, fletch_col, Fixed::from_int(2));
                        p.line(f_root, fr, fletch_col, Fixed::from_int(2));
                        p.line(tail, tip, shaft_col, Fixed::from_int(2));

                        // Broadhead arrowhead with dark outline + bright specular spine.
                        let head_tip = Point::new(
                            tip.x + n[0] * (head_l * Fixed::HALF),
                            tip.y + n[1] * (head_l * Fixed::HALF),
                        );
                        let head_base_x = tip.x - n[0] * (head_l * Fixed::HALF);
                        let head_base_y = tip.y - n[1] * (head_l * Fixed::HALF);
                        let head_back = Point::new(
                            tip.x - n[0] * (head_l * Fixed::from_ratio(2, 10)),
                            tip.y - n[1] * (head_l * Fixed::from_ratio(2, 10)),
                        );
                        let hl = Point::new(
                            head_base_x + p_vec[0] * head_w,
                            head_base_y + p_vec[1] * head_w,
                        );
                        let hr = Point::new(
                            head_base_x - p_vec[0] * head_w,
                            head_base_y - p_vec[1] * head_w,
                        );
                        let pad = Fixed::from_ratio(15, 10);
                        p.quad(
                            [
                                Point::new(head_tip.x + n[0] * pad, head_tip.y + n[1] * pad),
                                Point::new(
                                    hl.x + p_vec[0] * pad - n[0] * Fixed::ONE,
                                    hl.y + p_vec[1] * pad - n[1] * Fixed::ONE,
                                ),
                                Point::new(
                                    head_back.x - n[0] * Fixed::ONE,
                                    head_back.y - n[1] * Fixed::ONE,
                                ),
                                Point::new(
                                    hr.x - p_vec[0] * pad - n[0] * Fixed::ONE,
                                    hr.y - p_vec[1] * pad - n[1] * Fixed::ONE,
                                ),
                            ],
                            ink,
                        );
                        p.quad([head_tip, hl, head_back, hr], color);
                        p.line(head_back, head_tip, Color::rgb(255, 254, 240), Fixed::ONE);
                    }
                    ProjStyle::Pellet => {
                        p.disc(center, r * Fixed::from_ratio(7, 10), color);
                        p.disc(
                            Point::new(center.x - r, center.y - r),
                            r * Fixed::from_ratio(4, 10),
                            Color { a: 160, ..color },
                        );
                    }
                    _ => {
                        // Dart: a slim triangle along travel.
                        let n = norm(dir);
                        let q = [
                            Point::new(center.x + n[0] * r * 2, center.y + n[1] * r * 2),
                            Point::new(
                                center.x - n[1] * r - n[0] * r,
                                center.y + n[0] * r - n[1] * r,
                            ),
                            Point::new(center.x - n[0] * r, center.y - n[1] * r),
                            Point::new(
                                center.x + n[1] * r - n[0] * r,
                                center.y - n[0] * r - n[1] * r,
                            ),
                        ];
                        p.quad(q, color);
                    }
                }
                if proj.crit {
                    p.ring(
                        center,
                        r + Fixed::from_int(2),
                        Color::rgb(255, 255, 255),
                        Fixed::ONE,
                    );
                }
                // Spherical specular shading ONLY for actual round/blob shots — keeps bespoke
                // non-round silhouettes (Keycap, Bsod, Regex, Merge, CtrlF, Kunai, Scale, Star,
                // Butterfly, Ofuda, Needle, Ring) razor-sharp without a blurry ball stamped on top!
                if matches!(
                    proj.style,
                    ProjStyle::Orb
                        | ProjStyle::BossOrb
                        | ProjStyle::Spore
                        | ProjStyle::Venom
                        | ProjStyle::Pellet
                        | ProjStyle::BigOrb
                ) {
                    let rim = if matches!(proj.style, ProjStyle::BigOrb) {
                        Color::rgba(255, 255, 255, 155)
                    } else {
                        Color::rgba(color.r / 3, color.g / 3, color.b / 3, 175)
                    };
                    p.ring(
                        center,
                        r * Fixed::from_ratio(9, 10),
                        rim,
                        (r * Fixed::from_ratio(2, 10)).max(Fixed::ONE),
                    );
                    let lit = Color::rgb(color.r / 2 + 128, color.g / 2 + 128, color.b / 2 + 128);
                    p.disc(
                        Point::new(
                            center.x - r * Fixed::from_ratio(22, 100),
                            center.y - r * Fixed::from_ratio(26, 100),
                        ),
                        r * Fixed::from_ratio(45, 100),
                        Color { a: 210, ..lit },
                    );
                    p.fill(
                        Rect::new(
                            Fixed::from_int(
                                (center.x - r * Fixed::from_ratio(42, 100)).to_int() & !1,
                            ),
                            Fixed::from_int(
                                (center.y - r * Fixed::from_ratio(46, 100)).to_int() & !1,
                            ),
                            Fixed::from_int(2),
                            Fixed::from_int(2),
                        ),
                        Color::rgba(255, 255, 255, 235),
                        Fixed::ZERO,
                    );
                }
            });
        }
        p.restore_alpha_scale(prev_alpha);
    }
}

/// Unit direction of a world velocity, zero-safe.
fn norm(v: [Fixed; 2]) -> [Fixed; 2] {
    let len = (v[0] * v[0] + v[1] * v[1]).sqrt();
    if len <= Fixed::ZERO {
        [Fixed::ONE, Fixed::ZERO]
    } else {
        [v[0] / len, v[1] / len]
    }
}

/// Melee feedback: crisp pixel-arcade layered slash crescents & glowing spear
/// Tapered crescent ribbon melee slashes & lance thrusts sampled in world space,
/// with blazing white-hot leading blade edges and trailing pixel sparks.
fn swings(p: &mut ArenaPainter<'_, '_>, cam: Camera, view: Rect, fx: &crate::view::arena::Fx) {
    let mut drawn = 0;
    for (pos, aim, arc, reach, thrust, wide, color, t) in fx.swings() {
        if drawn >= 16 {
            break;
        }
        let base = [pos.x, fixed(5.0), pos.y];
        let Some(center) = project(cam, view, base) else {
            continue;
        };
        if !on_screen(view, center) {
            continue;
        }
        drawn += 1;
        let alpha = (t * 242).to_int().clamp(0, 255) as u8;
        let core_col = Color::rgba(255, 252, 232, alpha);
        if thrust {
            let (cs, sn) = (Fixed::cos_rad(aim), Fixed::sin_rad(aim));
            let tip_w = [pos.x + cs * reach, fixed(6.0), pos.y + sn * reach];
            let mid_w = [
                pos.x + cs * reach * Fixed::from_ratio(42, 100),
                fixed(6.0),
                pos.y + sn * reach * Fixed::from_ratio(42, 100),
            ];
            let hw_w = fixed(if wide { 9.0 } else { 6.5 }) * t.max(Fixed::from_ratio(35, 100));
            let left_w = [mid_w[0] - sn * hw_w, fixed(6.0), mid_w[2] + cs * hw_w];
            let right_w = [mid_w[0] + sn * hw_w, fixed(6.0), mid_w[2] - cs * hw_w];
            if let (Some(tp), Some(lp), Some(rp)) = (
                project(cam, view, tip_w),
                project(cam, view, left_w),
                project(cam, view, right_w),
            ) {
                p.with_segment_depth(cam, view, base, tip_w, Fixed::from_int(-8), |p| {
                    // Dark hue-shifted outline backing + tapered spearhead energy blade + white core!
                    let body_col = Color {
                        a: (u16::from(alpha) * 84 / 100) as u8,
                        ..color
                    };
                    let ink = Color::rgba(20, 11, 28, (u16::from(alpha) * 86 / 100) as u8);
                    p.line(center, lp, ink, Fixed::from_int(4));
                    p.line(lp, tp, ink, Fixed::from_int(4));
                    p.line(tp, rp, ink, Fixed::from_int(4));
                    p.line(rp, center, ink, Fixed::from_int(4));
                    p.quad([center, lp, tp, rp], body_col);
                    let il = Point::new((center.x + lp.x + tp.x) / 3, (center.y + lp.y + tp.y) / 3);
                    let ir = Point::new((center.x + rp.x + tp.x) / 3, (center.y + rp.y + tp.y) / 3);
                    p.quad([center, il, tp, ir], core_col);
                    // Animated 8-frame impact flash burst right on the spear tip!
                    let f = ((Fixed::ONE - t)
                        * Fixed::from_int(crate::materials::FX_IMPACT_FRAMES as i32))
                    .to_int()
                    .clamp(0, (crate::materials::FX_IMPACT_FRAMES - 1) as i32)
                        as usize;
                    let cyan = color.b > color.r;
                    let sz = if wide { 24 } else { 18 };
                    let sx = (tp.x.to_int() & !1) - sz / 2;
                    let sy = (tp.y.to_int() & !1) - sz / 2;
                    crate::materials::with_impact_fx(cyan, f, |tex| {
                        p.blit(
                            Rect::new(
                                Fixed::from_int(sx),
                                Fixed::from_int(sy),
                                Fixed::from_int(sz),
                                Fixed::from_int(sz),
                            ),
                            tex,
                        );
                    });
                });
            }
        } else {
            // Tapered filled crescent blade ribbon (`8` segments swelling smoothly from 0px tail
            // to blazing leading blade edge + razor white-hot outer arc + trailing pixel sparks).
            const SEGS: usize = 8;
            let half = arc / 2;
            let max_thick = (reach * Fixed::from_ratio(if wide { 44 } else { 32 }, 100))
                .min(fixed(if wide { 34.0 } else { 26.0 }))
                * (Fixed::from_ratio(55, 100) + t * Fixed::from_ratio(45, 100));
            let mut out_pts = [Point::ZERO; SEGS + 1];
            let mut mid_pts = [Point::ZERO; SEGS + 1];
            let mut in_pts = [Point::ZERO; SEGS + 1];
            let mut ok = true;
            for i in 0..=SEGS {
                let frac = Fixed::from_int(i as i32) / Fixed::from_int(SEGS as i32);
                let a = aim - half + arc * frac;
                let (cs, sn) = (Fixed::cos_rad(a), Fixed::sin_rad(a));
                // Asymmetric crescent taper: razor-thin tail (`frac=0`), swells thick near
                // `frac=0.78`, and pinches cleanly to a sharp blade point at `frac=1.0`!
                let env = if i == 0 {
                    Fixed::ZERO
                } else if i == SEGS {
                    Fixed::from_ratio(18, 100)
                } else {
                    // `frac * (1.15 - 0.55 * frac)` peaks smoothly around the leading shoulder
                    (frac * (Fixed::from_ratio(135, 100) - frac * Fixed::from_ratio(62, 100)))
                        .clamp(Fixed::from_ratio(8, 100), Fixed::ONE)
                };
                let r_out = reach * (Fixed::from_ratio(96, 100) + frac * Fixed::from_ratio(8, 100));
                let r_in = (r_out - max_thick * env).max(Fixed::from_int(6));
                let r_mid = r_out - (r_out - r_in) * Fixed::from_ratio(36, 100);
                let (Some(po), Some(pm), Some(pi)) = (
                    project(
                        cam,
                        view,
                        [pos.x + cs * r_out, fixed(5.0), pos.y + sn * r_out],
                    ),
                    project(
                        cam,
                        view,
                        [pos.x + cs * r_mid, fixed(5.0), pos.y + sn * r_mid],
                    ),
                    project(
                        cam,
                        view,
                        [pos.x + cs * r_in, fixed(5.0), pos.y + sn * r_in],
                    ),
                ) else {
                    ok = false;
                    break;
                };
                out_pts[i] = po;
                mid_pts[i] = pm;
                in_pts[i] = pi;
            }
            if ok {
                let (cs_m, sn_m) = (Fixed::cos_rad(aim), Fixed::sin_rad(aim));
                let arc_mid_w = [
                    pos.x + cs_m * reach * Fixed::from_ratio(6, 10),
                    fixed(8.0),
                    pos.y + sn_m * reach * Fixed::from_ratio(6, 10),
                ];
                p.with_world_depth(cam, arc_mid_w, -reach * Fixed::from_ratio(4, 10), |p| {
                    // Dark hue-shifted pixel outline hugging the slash contour so bright arcs pop
                    // cleanly over light marble/concrete tiles!
                    let ink = Color::rgba(20, 11, 28, (u16::from(alpha) * 78 / 100) as u8);
                    for i in 1..SEGS {
                        p.line(out_pts[i], out_pts[i + 1], ink, Fixed::from_int(6));
                        p.line(in_pts[i], in_pts[i + 1], ink, Fixed::from_int(4));
                    }
                    for i in 0..SEGS {
                        // Progressive fade from wispy tail (segment 0) to blazing leading edge (segment 7).
                        let seg_pct = 28 + (i as u16 * 72) / SEGS as u16;
                        let body_a = (u16::from(alpha) * seg_pct / 128).min(242) as u8;
                        let core_a = (u16::from(alpha) * seg_pct / 100).min(255) as u8;
                        p.quad(
                            [in_pts[i], out_pts[i], out_pts[i + 1], in_pts[i + 1]],
                            Color { a: body_a, ..color },
                        );
                        if i >= 2 {
                            p.quad(
                                [mid_pts[i], out_pts[i], out_pts[i + 1], mid_pts[i + 1]],
                                Color {
                                    a: core_a,
                                    ..core_col
                                },
                            );
                        }
                    }
                    for i in (SEGS / 2)..SEGS {
                        p.line(out_pts[i], out_pts[i + 1], core_col, Fixed::from_int(2));
                    }
                    for &(idx, ox, oy, sz) in &[
                        (SEGS, 0, 0, 4i32),
                        (SEGS - 1, -2, -2, 2),
                        (SEGS - 2, 2, 2, 2),
                    ] {
                        let sp = out_pts[idx];
                        let sx = (sp.x.to_int() & !1) + ox;
                        let sy = (sp.y.to_int() & !1) + oy;
                        p.fill(
                            Rect::new(
                                Fixed::from_int(sx - sz / 2),
                                Fixed::from_int(sy - sz / 2),
                                Fixed::from_int(sz),
                                Fixed::from_int(sz),
                            ),
                            if sz == 4 {
                                core_col
                            } else {
                                Color { a: alpha, ..color }
                            },
                            Fixed::ZERO,
                        );
                    }
                });
            }
        }
    }
}

/// Element bits: multi-tone embers, faceted ice diamonds, stepped volumetric smoke puffs, kill shards.
fn bits(p: &mut ArenaPainter<'_, '_>, cam: Camera, view: Rect, fx: &crate::view::arena::Fx) {
    let friendly_alpha = crate::settings::friendly_vfx_alpha_u8();
    let mut drawn = 0;
    for (pos, t, color, shape, rot, friendly) in fx.bits() {
        if drawn >= 96 {
            break;
        }
        let lift = if shape == 2 {
            fixed(5.0) + (Fixed::ONE - t) * fixed(14.0)
        } else {
            fixed(4.0) + t * fixed(6.0)
        };
        let base = [pos.x, lift, pos.y];
        if p.occluded(base) {
            continue;
        }
        let Some(center) = project(cam, view, base) else {
            continue;
        };
        if !on_screen(view, center) {
            continue;
        }
        drawn += 1;
        let alpha = (t * 235).to_int().clamp(0, 255) as u8;
        let c = Color { a: alpha, ..color };
        let scale = if friendly { friendly_alpha } else { 255 };
        p.with_alpha_scale(scale, |p| {
            p.with_world_depth(cam, base, Fixed::from_int(-3), |p| {
                // Debris and embers get a crisp contact shadow.
                if (shape == 0 || shape == 3)
                    && let Some(g) = project(cam, view, [pos.x, Fixed::ZERO, pos.y])
                {
                    p.fill(
                        Rect::new(
                            Fixed::from_int((g.x.to_int() & !1) - 2),
                            Fixed::from_int((g.y.to_int() & !1) - 1),
                            Fixed::from_int(4),
                            Fixed::from_int(2),
                        ),
                        Color::rgba(8, 6, 14, alpha / 3),
                        Fixed::ZERO,
                    );
                }
                match shape {
                    0 => {
                        // Crisp 2-tone glowing pixel ember: colored 4x4 rim + white-gold 2x2 core + trail mote!
                        let (sn, cs) = (Fixed::sin_rad(rot), Fixed::cos_rad(rot));
                        let cx = center.x.to_int() & !1;
                        let cy = center.y.to_int() & !1;
                        let tx = (center.x - cs * Fixed::from_int(6)).to_int() & !1;
                        let ty = (center.y - sn * Fixed::from_int(6)).to_int() & !1;
                        p.fill(
                            Rect::new(
                                Fixed::from_int(tx - 1),
                                Fixed::from_int(ty - 1),
                                Fixed::from_int(2),
                                Fixed::from_int(2),
                            ),
                            Color {
                                a: (u16::from(alpha) * 55 / 100) as u8,
                                ..color
                            },
                            Fixed::ZERO,
                        );
                        let sz = if t > Fixed::HALF { 4 } else { 2 };
                        p.fill(
                            Rect::new(
                                Fixed::from_int(cx - sz / 2),
                                Fixed::from_int(cy - sz / 2),
                                Fixed::from_int(sz),
                                Fixed::from_int(sz),
                            ),
                            c,
                            Fixed::ZERO,
                        );
                        if sz == 4 {
                            p.fill(
                                Rect::new(
                                    Fixed::from_int(cx - 1),
                                    Fixed::from_int(cy - 1),
                                    Fixed::from_int(2),
                                    Fixed::from_int(2),
                                ),
                                Color::rgba(255, 252, 224, alpha),
                                Fixed::ZERO,
                            );
                        }
                    }
                    1 => {
                        let r = Fixed::from_int(3) * t + Fixed::from_ratio(3, 2);
                        let (s, co) = (Fixed::sin_rad(rot), Fixed::cos_rad(rot));
                        p.quad(
                            [
                                Point::new(center.x + co * r, center.y + s * r),
                                Point::new(
                                    center.x - s * r * Fixed::from_ratio(6, 10),
                                    center.y + co * r * Fixed::from_ratio(6, 10),
                                ),
                                Point::new(center.x - co * r, center.y - s * r),
                                Point::new(
                                    center.x + s * r * Fixed::from_ratio(6, 10),
                                    center.y - co * r * Fixed::from_ratio(6, 10),
                                ),
                            ],
                            c,
                        );
                        // Specular white pixel glint on the crystal facet.
                        p.fill(
                            Rect::new(
                                Fixed::from_int((center.x.to_int() & !1) - 1),
                                Fixed::from_int((center.y.to_int() & !1) - 1),
                                Fixed::from_int(2),
                                Fixed::from_int(2),
                            ),
                            Color::rgba(250, 255, 255, alpha),
                            Fixed::ZERO,
                        );
                    }
                    2 => {
                        // Chunky stepped 2-tone volumetric pixel smoke / mist puff (no smooth ellipse!).
                        let sz = (((Fixed::from_int(4) + Fixed::from_int(8) * t).to_int() + 1)
                            & !1)
                            .clamp(4, 12);
                        let cx = center.x.to_int() & !1;
                        let cy = center.y.to_int() & !1;
                        let dark = Color::rgba(
                            (u16::from(color.r) * 65 / 100) as u8,
                            (u16::from(color.g) * 65 / 100) as u8,
                            (u16::from(color.b) * 72 / 100) as u8,
                            (u16::from(alpha) * 62 / 100) as u8,
                        );
                        let lit = Color::rgba(
                            color.r.saturating_add(34),
                            color.g.saturating_add(32),
                            color.b.saturating_add(36),
                            (u16::from(alpha) * 72 / 100) as u8,
                        );
                        // Lower-right cool smoke shadow body
                        p.fill(
                            Rect::new(
                                Fixed::from_int(cx - sz / 2 + 2),
                                Fixed::from_int(cy - sz / 2 + 2),
                                Fixed::from_int(sz),
                                Fixed::from_int((sz - 2).max(2)),
                            ),
                            dark,
                            Fixed::ZERO,
                        );
                        // Top-left sunlit smoke puff crown
                        p.fill(
                            Rect::new(
                                Fixed::from_int(cx - sz / 2),
                                Fixed::from_int(cy - sz / 2),
                                Fixed::from_int(sz),
                                Fixed::from_int((sz - 2).max(2)),
                            ),
                            lit,
                            Fixed::ZERO,
                        );
                    }
                    3 => {
                        let r = Fixed::from_int(3) * t + Fixed::from_ratio(3, 2);
                        let (s, co) = (Fixed::sin_rad(rot), Fixed::cos_rad(rot));
                        p.quad(
                            [
                                Point::new(center.x + co * r, center.y + s * r),
                                Point::new(center.x - s * r, center.y + co * r),
                                Point::new(
                                    center.x - co * r * Fixed::from_ratio(5, 10),
                                    center.y - s * r * Fixed::from_ratio(5, 10),
                                ),
                                Point::new(center.x + s * r, center.y - co * r),
                            ],
                            c,
                        );
                        p.fill(
                            Rect::new(
                                Fixed::from_int(center.x.to_int() & !1),
                                Fixed::from_int(center.y.to_int() & !1),
                                Fixed::from_int(2),
                                Fixed::from_int(2),
                            ),
                            Color::rgba(255, 250, 232, (u16::from(alpha) * 75 / 100) as u8),
                            Fixed::ZERO,
                        );
                    }
                    6 => {
                        // Keycap shard: a tumbling square chip with a light top edge.
                        let r = Fixed::from_int(3) * t + Fixed::ONE;
                        let (s, co) = (Fixed::sin_rad(rot), Fixed::cos_rad(rot));
                        p.quad(
                            [
                                Point::new(center.x + (co - s) * r, center.y + (s + co) * r),
                                Point::new(center.x - (co + s) * r, center.y + (co - s) * r),
                                Point::new(center.x - (co - s) * r, center.y - (s + co) * r),
                                Point::new(center.x + (co + s) * r, center.y - (co - s) * r),
                            ],
                            c,
                        );
                        p.line(
                            Point::new(center.x - co * r, center.y - s * r),
                            Point::new(center.x + co * r, center.y + s * r),
                            Color {
                                a: alpha,
                                ..Color::rgb(255, 255, 255)
                            },
                            Fixed::ONE,
                        );
                    }
                    7 => {
                        // Copy fragment: two mirrored pages flying apart.
                        let r = Fixed::from_int(3) * t + Fixed::ONE;
                        let o = r * Fixed::from_ratio(7, 10);
                        p.fill(
                            Rect::new(center.x - r - o, center.y - r - o, r * 2, r * 2),
                            Color {
                                a: alpha / 2,
                                ..color
                            },
                            Fixed::ONE,
                        );
                        p.fill(
                            Rect::new(center.x - r + o, center.y - r + o, r * 2, r * 2),
                            c,
                            Fixed::ONE,
                        );
                    }
                    9 => {
                        // Cauldron shard: a bronze trapezoid tumbling out of the crash.
                        let r = Fixed::from_int(4) * t + Fixed::ONE;
                        let (s, co) = (Fixed::sin_rad(rot), Fixed::cos_rad(rot));
                        p.quad(
                            [
                                Point::new(center.x + (co - s) * r, center.y + (s + co) * r),
                                Point::new(center.x - (co + s) * r, center.y + (co - s) * r),
                                Point::new(
                                    center.x - (co - s) * r * Fixed::from_ratio(6, 10),
                                    center.y - (s + co) * r * Fixed::from_ratio(6, 10),
                                ),
                                Point::new(
                                    center.x + (co + s) * r * Fixed::from_ratio(6, 10),
                                    center.y - (co - s) * r * Fixed::from_ratio(6, 10),
                                ),
                            ],
                            c,
                        );
                    }
                    10 => {
                        // Shout chevron: a > pushing outward from the ring centre.
                        let r = Fixed::from_int(5) * t + Fixed::from_int(2);
                        let (s, co) = (Fixed::sin_rad(rot), Fixed::cos_rad(rot));
                        let tip = Point::new(center.x + co * r, center.y + s * r);
                        let b1 = Point::new(
                            center.x
                                - co * r * Fixed::from_ratio(4, 10)
                                - s * r * Fixed::from_ratio(6, 10),
                            center.y - s * r * Fixed::from_ratio(4, 10)
                                + co * r * Fixed::from_ratio(6, 10),
                        );
                        let b2 = Point::new(
                            center.x - co * r * Fixed::from_ratio(4, 10)
                                + s * r * Fixed::from_ratio(6, 10),
                            center.y
                                - s * r * Fixed::from_ratio(4, 10)
                                - co * r * Fixed::from_ratio(6, 10),
                        );
                        p.line(b1, tip, c, Fixed::from_int(2));
                        p.line(tip, b2, c, Fixed::from_int(2));
                    }
                    11 => {
                        // Conflict fork: two diverging strokes from one seam point.
                        let r = Fixed::from_int(4) * t + Fixed::ONE;
                        let (s, co) = (Fixed::sin_rad(rot), Fixed::cos_rad(rot));
                        let o = Point::new(center.x - co * r, center.y - s * r);
                        p.line(
                            o,
                            Point::new(
                                center.x + co * r - s * r * Fixed::from_ratio(6, 10),
                                center.y + s * r + co * r * Fixed::from_ratio(6, 10),
                            ),
                            c,
                            Fixed::from_int(2),
                        );
                        p.line(
                            o,
                            Point::new(
                                center.x + co * r + s * r * Fixed::from_ratio(6, 10),
                                center.y + s * r - co * r * Fixed::from_ratio(6, 10),
                            ),
                            c,
                            Fixed::from_int(2),
                        );
                    }
                    12 => {
                        // Capital Reaper gleaming pixel-art Gold Coin fountain!
                        let sz = (((Fixed::from_int(10) + Fixed::from_int(6) * t).to_int() + 1)
                            & !1)
                            .clamp(10, 18);
                        let sx = (center.x.to_int() & !1) - sz / 2;
                        let sy = (center.y.to_int() & !1) - sz / 2;
                        crate::materials::with_pixel_fx(crate::materials::FX_COIN_GOLD, |tex| {
                            p.blit(
                                Rect::new(
                                    Fixed::from_int(sx),
                                    Fixed::from_int(sy),
                                    Fixed::from_int(sz),
                                    Fixed::from_int(sz),
                                ),
                                tex,
                            );
                        });
                    }
                    8 => {
                        // Glitch pixel: a block with RGB-split slivers on both sides.
                        let r = Fixed::from_int(3) * t + Fixed::ONE;
                        p.fill(
                            Rect::new(center.x - r, center.y - r, r * 2, r * 2),
                            c,
                            Fixed::ZERO,
                        );
                        p.fill(
                            Rect::new(
                                center.x - r - Fixed::from_int(2),
                                center.y - r,
                                Fixed::from_int(2),
                                r * 2,
                            ),
                            Color {
                                a: alpha / 2,
                                ..Color::rgb(255, 80, 80)
                            },
                            Fixed::ZERO,
                        );
                        p.fill(
                            Rect::new(center.x + r, center.y - r, Fixed::from_int(2), r * 2),
                            Color {
                                a: alpha / 2,
                                ..Color::rgb(80, 255, 255)
                            },
                            Fixed::ZERO,
                        );
                    }
                    _ => p.disc(center, Fixed::from_int(2) * t + Fixed::ONE, c),
                }
            });
        });
    }
}

/// Death collapse: alpha-faded pixel scorch footprint beneath the rising 8-frame poof.
fn deaths(p: &mut ArenaPainter<'_, '_>, cam: Camera, view: Rect, fx: &crate::view::arena::Fx) {
    let squash = Fixed::sin_deg(cam.pitch_deg).max(Fixed::from_ratio(34, 100));
    let mut drawn = 0;
    for (pos, radius, _color, t, _seed) in fx.deaths() {
        if drawn >= 24 {
            break;
        }
        let base = [pos.x, Fixed::ZERO, pos.y];
        if p.occluded(base) {
            continue;
        }
        let opa = (t * Fixed::from_int(175)).to_int().clamp(0, 185) as u8;
        if opa == 0 {
            continue;
        }
        drawn += 1;
        floor_shader::blit_floor_sprite(
            p,
            cam,
            view,
            base,
            radius * (Fixed::from_ratio(9, 10) + (Fixed::ONE - t) * Fixed::from_ratio(4, 10)),
            squash,
            opa,
            |p, dst, opa| {
                crate::materials::with_pixel_fx(crate::materials::FX_DECAL_SCORCH, |tex| {
                    p.blit_alpha(dst, tex, opa)
                })
            },
        );
    }
}

/// Airborne 8-frame `32×32` enemy death poof rising smoothly along world `+Y`
/// with continuous growth & alpha dissolve so every kill pops cleanly at 60-120 FPS!
fn deaths_airborne(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    fx: &crate::view::arena::Fx,
) {
    use crate::materials::{FX_POOF_FRAMES, PoofPalette, with_poof_fx};

    let mut drawn = 0;
    for (pos, radius, color, t, _seed) in fx.deaths() {
        if drawn >= 24 {
            break;
        }
        let progress = Fixed::ONE - t;
        let y_lift = fixed(5.0) + progress * fixed(14.0);
        let base = [pos.x, y_lift, pos.y];
        if p.occluded(base) {
            continue;
        }
        let Some(center) = project(cam, view, base) else {
            continue;
        };
        if !on_screen(view, center) {
            continue;
        }
        drawn += 1;
        let r = radius_px(cam, view, base, radius);
        let frame = (progress * Fixed::from_int(FX_POOF_FRAMES as i32))
            .to_int()
            .clamp(0, (FX_POOF_FRAMES - 1) as i32) as usize;
        let palette = if color.b > color.r.saturating_add(24) {
            PoofPalette::Cyber
        } else if color.r > color.g.saturating_add(40) {
            PoofPalette::Crimson
        } else {
            PoofPalette::Warm
        };
        let grow = Fixed::from_ratio(86, 100) + progress * Fixed::from_ratio(28, 100);
        let sz = (((r * Fixed::from_ratio(25, 10) * grow).to_int() + 1) & !1).clamp(26, 72);
        let sx = (center.x.to_int() & !1) - sz / 2;
        let sy = (center.y.to_int() & !1) - sz / 2;
        let opa = if t < Fixed::from_ratio(32, 100) {
            (t * Fixed::from_int(255) / Fixed::from_ratio(32, 100))
                .to_int()
                .clamp(0, 255) as u8
        } else {
            255
        };
        p.with_world_depth(cam, base, -radius * Fixed::from_ratio(45, 100), |p| {
            with_poof_fx(palette, frame, |tex| {
                p.blit_alpha(
                    Rect::new(
                        Fixed::from_int(sx),
                        Fixed::from_int(sy),
                        Fixed::from_int(sz),
                        Fixed::from_int(sz),
                    ),
                    tex,
                    opa,
                );
            });
        });
    }
}

/// Spawn landing: alpha-faded floor-squashed pixel dust poof (plus scorched earth mound for burrowers).
fn spawns(p: &mut ArenaPainter<'_, '_>, cam: Camera, view: Rect, fx: &crate::view::arena::Fx) {
    use crate::materials::{
        FX_DECAL_SCORCH, FX_POOF_FRAMES, PoofPalette, with_pixel_fx, with_poof_fx,
    };
    let squash = Fixed::sin_deg(cam.pitch_deg).max(Fixed::from_ratio(34, 100));
    let mut drawn = 0;
    for (pos, burrow, color, t) in fx.spawns() {
        if drawn >= 24 {
            break;
        }
        let base = [pos.x, Fixed::ZERO, pos.y];
        if p.occluded(base) {
            continue;
        }
        drawn += 1;
        let prog = (Fixed::ONE - t).clamp(Fixed::ZERO, Fixed::ONE);
        let frame = (prog * Fixed::from_int(FX_POOF_FRAMES as i32))
            .to_int()
            .clamp(0, (FX_POOF_FRAMES - 1) as i32) as usize;
        let opa = (t * Fixed::from_int(205)).to_int().clamp(0, 210) as u8;
        let pal = if color.b > color.r.saturating_add(24) {
            PoofPalette::Cyber
        } else {
            PoofPalette::Warm
        };
        if burrow {
            floor_shader::blit_floor_sprite(
                p,
                cam,
                view,
                base,
                fixed(16.0) * (Fixed::from_ratio(7, 10) + prog * Fixed::from_ratio(5, 10)),
                squash,
                opa,
                |p, dst, opa| with_pixel_fx(FX_DECAL_SCORCH, |tex| p.blit_alpha(dst, tex, opa)),
            );
        }
        floor_shader::blit_floor_sprite(
            p,
            cam,
            view,
            base,
            fixed(18.0) * (Fixed::from_ratio(8, 10) + prog * Fixed::from_ratio(4, 10)),
            squash,
            opa,
            |p, dst, opa| with_poof_fx(pal, frame, |tex| p.blit_alpha(dst, tex, opa)),
        );
    }
}

/// Ground-layer enemy status footprints drawn strictly BELOW 3D actors:
/// chilled foes stand inside a perspective-squashed crystalline frost base rim,
/// burning foes stand over a flickering warm ember ring — zero flat stickers
/// plastered across 3D bellies!
/// Pulsing pixel-art ground halo under the hero while invulnerability frames are active.
/// Keeps the hero's exact hitbox center unmistakable during arcade blink-off ticks and
/// accelerates its warning pulse during the final 0.25s.
fn hero_invuln_ground_fx(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &crate::sim::Sim,
    clock_ms: u64,
) {
    let invuln = sim.player.invuln;
    if invuln <= Fixed::ZERO || !sim.player.alive {
        return;
    }
    let base = [fixed(sim.player.x), Fixed::ZERO, fixed(sim.player.y)];
    let Some(center) = project(cam, view, base) else {
        return;
    };
    if !on_screen(view, center) {
        return;
    }
    let squash = Fixed::sin_deg(cam.pitch_deg).max(Fixed::from_ratio(30, 100));
    let ending = invuln <= Fixed::from_ratio(25, 100);
    let fast_on = if ending {
        ((clock_ms / 48) & 1) == 0
    } else {
        ((clock_ms / 70) & 1) == 0
    };
    let expand = if fast_on {
        Fixed::from_ratio(148, 100)
    } else {
        Fixed::from_ratio(132, 100)
    };
    let rx = radius_px(cam, view, base, fixed(sim.player.radius) * expand)
        .clamp(Fixed::from_int(14), Fixed::from_int(46));
    let ry = (rx * squash).max(Fixed::from_int(6));
    let col = if ending {
        if fast_on {
            Color::rgba(255, 240, 168, 240)
        } else {
            Color::rgba(116, 232, 255, 155)
        }
    } else if fast_on {
        Color::rgba(156, 248, 255, 235)
    } else {
        Color::rgba(82, 206, 255, 168)
    };
    pixel_floor_pad(p, center, rx, ry, col, 2);
}

/// Crisp shrinking ground telegraph rings under Tower room enemies while they
/// materialize during `AiState::Spawning` (`TOWER_SPAWN_TELEGRAPH`), matching
/// Classic spawn telegraphs so incoming waves are readable before they can move.
fn tower_spawning_ground_fx(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &crate::sim::Sim,
    clock_ms: u64,
) {
    if !sim.tower.active {
        return;
    }
    let squash = Fixed::sin_deg(cam.pitch_deg).max(Fixed::from_ratio(30, 100));
    let pulse = ((clock_ms / 80) & 1) == 0;
    let mut drawn = 0usize;
    for e in &sim.enemies {
        if drawn >= 32 {
            break;
        }
        if !e.alive
            || e.state != crate::sim::AiState::Spawning
            || e.prop_ambush
            || e.kind.def().boss
            || e.boss_role != crate::sim::BossRole::Standard
        {
            continue;
        }
        let base = [fixed(e.x), Fixed::ZERO, fixed(e.y)];
        let Some(center) = project(cam, view, base) else {
            continue;
        };
        if !on_screen(view, center) {
            continue;
        }
        drawn += 1;
        let prog = (e.state_time / crate::sim::enemies::TOWER_SPAWN_TELEGRAPH)
            .clamp(Fixed::ZERO, Fixed::ONE);
        let base_r = radius_px(
            cam,
            view,
            base,
            fixed(e.radius) * Fixed::from_ratio(115, 100),
        )
        .clamp(Fixed::from_int(10), Fixed::from_int(40));
        // Outer warning ring shrinks cleanly onto the footprint as materialization completes.
        let outer = base_r * (Fixed::from_ratio(165, 100) - prog * Fixed::from_ratio(65, 100));
        let outer_col = if e.elite {
            if pulse {
                Color::rgba(238, 128, 255, 240)
            } else {
                Color::rgba(176, 56, 228, 195)
            }
        } else if pulse {
            Color::rgba(255, 118, 86, 238)
        } else {
            Color::rgba(218, 48, 58, 192)
        };
        pixel_floor_pad(
            p,
            center,
            outer,
            (outer * squash).max(Fixed::from_int(4)),
            outer_col,
            if e.elite { 3 } else { 2 },
        );
        // Inner lock-in footprint ring.
        let inner = (base_r * Fixed::from_ratio(78, 100)).max(Fixed::from_int(6));
        let inner_col = if e.elite {
            Color::rgba(255, 224, 148, 220)
        } else {
            Color::rgba(255, 210, 170, 210)
        };
        pixel_floor_pad(
            p,
            center,
            inner,
            (inner * squash).max(Fixed::from_int(3)),
            inner_col,
            2,
        );
    }
}

fn statuses_ground(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &crate::sim::Sim,
    fx: &crate::view::arena::Fx,
    clock_ms: u64,
) {
    let mut drawn = 0;
    let squash = Fixed::sin_deg(cam.pitch_deg).max(Fixed::from_ratio(30, 100));
    let pulse_deg = ((clock_ms / 5) % 360) as i32;
    for &uid in &fx.visible[..fx.visible_count] {
        if drawn >= 24 {
            break;
        }
        if uid == crate::view::arena::stage::PLAYER_UID {
            continue;
        }
        let Some(e) = sim.enemies.iter().find(|e| e.uid == uid && e.alive) else {
            continue;
        };
        if e.chill <= Fixed::ZERO && e.burn <= Fixed::ZERO {
            continue;
        }
        let base = [fixed(e.x), Fixed::ZERO, fixed(e.y)];
        let Some(ground) = project(cam, view, base) else {
            continue;
        };
        if !on_screen(view, ground) {
            continue;
        }
        drawn += 1;
        let r = radius_px(
            cam,
            view,
            base,
            fixed(e.radius) * Fixed::from_ratio(118, 100),
        )
        .clamp(Fixed::from_int(10), Fixed::from_int(42));
        let ry = (r * squash).max(Fixed::from_int(4));
        if e.chill > Fixed::ZERO {
            // Crisp pixel-art frost decal + crystalline 2px shards hugging chilled feet!
            floor_shader::blit_floor_sprite(
                p,
                cam,
                view,
                base,
                fixed(e.radius) * Fixed::from_ratio(128, 100),
                squash,
                165,
                |p, dst, opa| {
                    crate::materials::with_pixel_fx(crate::materials::FX_DECAL_FROST, |tex| {
                        p.blit_alpha(dst, tex, opa)
                    })
                },
            );
            let gx0 = ground.x.to_int() & !1;
            let gy0 = ground.y.to_int() & !1;
            for k in 0..3i32 {
                let ang = Fixed::from_int((uid as i32 * 47 + k * 120) % 360);
                let sx = (gx0 + (Fixed::cos_deg(ang) * r).to_int()) & !1;
                let sy = (gy0 + (Fixed::sin_deg(ang) * ry).to_int()) & !1;
                p.fill(
                    Rect::new(
                        Fixed::from_int(sx - 2),
                        Fixed::from_int(sy - 2),
                        Fixed::from_int(6),
                        Fixed::from_int(4),
                    ),
                    Color::rgba(14, 28, 48, 185),
                    Fixed::ZERO,
                );
                p.fill(
                    Rect::new(
                        Fixed::from_int(sx - 2),
                        Fixed::from_int(sy),
                        Fixed::from_int(4),
                        Fixed::from_int(2),
                    ),
                    Color::rgba(226, 252, 255, 220),
                    Fixed::ZERO,
                );
            }
        }
        if e.burn > Fixed::ZERO {
            // Scorched ground ring + flickering dark-rimmed ember pixels under burning feet.
            let flick = Fixed::sin_deg(Fixed::from_int((pulse_deg * 3 + uid as i32 * 37) % 360));
            floor_shader::blit_floor_sprite(
                p,
                cam,
                view,
                base,
                fixed(e.radius) * (Fixed::from_ratio(115, 100) + flick * Fixed::from_ratio(8, 100)),
                squash,
                155,
                |p, dst, opa| {
                    crate::materials::with_pixel_fx(crate::materials::FX_DECAL_SCORCH, |tex| {
                        p.blit_alpha(dst, tex, opa)
                    })
                },
            );
            let gx0 = ground.x.to_int() & !1;
            let gy0 = ground.y.to_int() & !1;
            for k in 0..3i32 {
                let ang = Fixed::from_int((pulse_deg * 2 + uid as i32 * 31 + k * 120) % 360);
                let sx =
                    (gx0 + (Fixed::cos_deg(ang) * r * Fixed::from_ratio(85, 100)).to_int()) & !1;
                let sy =
                    (gy0 + (Fixed::sin_deg(ang) * ry * Fixed::from_ratio(85, 100)).to_int()) & !1;
                p.fill(
                    Rect::new(
                        Fixed::from_int(sx - 2),
                        Fixed::from_int(sy - 2),
                        Fixed::from_int(6),
                        Fixed::from_int(6),
                    ),
                    Color::rgba(28, 10, 16, 175),
                    Fixed::ZERO,
                );
                p.fill(
                    Rect::new(
                        Fixed::from_int(sx),
                        Fixed::from_int(sy),
                        Fixed::from_int(2),
                        Fixed::from_int(2),
                    ),
                    if k == 0 {
                        Color::rgba(255, 224, 106, 232)
                    } else {
                        Color::rgba(255, 104, 42, 220)
                    },
                    Fixed::ZERO,
                );
            }
        }
    }
}

/// Elevated 3D-integrated status wisps framing chilled/burning silhouettes with
/// borderless 2px voxel-grid frost facets, cold mist, and rising flame tongues
/// (replacing flat black-outlined cartoon stickers across actor bellies!).
fn statuses(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &crate::sim::Sim,
    fx: &crate::view::arena::Fx,
    clock_ms: u64,
) {
    let mut drawn = 0;
    let deg = ((clock_ms / 4) % 360) as i32;
    for &uid in &fx.visible[..fx.visible_count] {
        if drawn >= 24 {
            break;
        }
        if uid == crate::view::arena::stage::PLAYER_UID {
            continue;
        }
        let Some(e) = sim.enemies.iter().find(|e| e.uid == uid && e.alive) else {
            continue;
        };
        if e.chill <= Fixed::ZERO && e.burn <= Fixed::ZERO {
            continue;
        }
        let head_h = models::enemy_height(e);
        let mid_base = [fixed(e.x), head_h * Fixed::from_ratio(55, 100), fixed(e.y)];
        let Some(center) = project(cam, view, mid_base) else {
            continue;
        };
        if !on_screen(view, center) || p.occluded(mid_base) {
            continue;
        }
        drawn += 1;
        let rx = radius_px(cam, view, mid_base, fixed(e.radius))
            .to_int()
            .clamp(10, 36)
            & !1;
        let cx = center.x.to_int() & !1;
        let cy = center.y.to_int() & !1;

        p.with_world_depth(cam, mid_base, -e.radius - Fixed::from_int(5), |p| {
            if e.chill > Fixed::ZERO {
                // 3 subtle borderless translucent crystalline ice facets & cold-mist specks
                // drifting around the outer shoulders & crown (never obscuring the face/belly!).
                for k in 0..3i32 {
                    let phase = (deg + uid as i32 * 73 + k * 120) % 360;
                    let ang = Fixed::from_int(phase);
                    let ox = (Fixed::cos_deg(ang) * Fixed::from_int(rx + 2)).to_int() & !1;
                    let oy = ((Fixed::sin_deg(ang) * Fixed::from_int((rx / 2).max(4))).to_int()
                        - (k * 4))
                        & !1;
                    let px = cx + ox;
                    let py = cy + oy;
                    let twinkle = (Fixed::sin_deg(Fixed::from_int((phase * 2) % 360)) + Fixed::ONE)
                        * Fixed::HALF;
                    let a = (Fixed::from_int(110) + twinkle * Fixed::from_int(120))
                        .to_int()
                        .clamp(90, 235) as u8;
                    if k == 0 {
                        // Crisp 2px pixel frost `+` star glinting at the upper shoulder rim.
                        let ice = Color::rgba(232, 252, 255, a);
                        p.fill(
                            Rect::new(
                                Fixed::from_int(px - 2),
                                Fixed::from_int(py),
                                Fixed::from_int(6),
                                Fixed::from_int(2),
                            ),
                            ice,
                            Fixed::ZERO,
                        );
                        p.fill(
                            Rect::new(
                                Fixed::from_int(px),
                                Fixed::from_int(py - 2),
                                Fixed::from_int(2),
                                Fixed::from_int(6),
                            ),
                            ice,
                            Fixed::ZERO,
                        );
                    } else {
                        // Tiny 2-tone cyan/white translucent crystal sliver + icy vapor mote.
                        p.fill(
                            Rect::new(
                                Fixed::from_int(px),
                                Fixed::from_int(py),
                                Fixed::from_int(4),
                                Fixed::from_int(2),
                            ),
                            Color::rgba(116, 224, 255, (u16::from(a) * 3 / 4).max(70) as u8),
                            Fixed::ZERO,
                        );
                        p.fill(
                            Rect::new(
                                Fixed::from_int(px),
                                Fixed::from_int(py - 2),
                                Fixed::from_int(2),
                                Fixed::from_int(2),
                            ),
                            Color::rgba(236, 254, 255, a),
                            Fixed::ZERO,
                        );
                    }
                }
            }
            if e.burn > Fixed::ZERO {
                // 3 borderless 2px voxel-grid rising flame wisps & drifting orange-gold embers
                // licking cleanly upward from the upper shoulders & crown!
                let crown_base = [fixed(e.x), head_h * Fixed::from_ratio(82, 100), fixed(e.y)];
                let crown = project(cam, view, crown_base).unwrap_or(center);
                let bx = crown.x.to_int() & !1;
                let by = crown.y.to_int() & !1;
                for k in 0..3i32 {
                    let cycle = (((clock_ms / 18) as i32) + uid as i32 * 13 + k * 9) % 24;
                    let sway = (Fixed::sin_deg(Fixed::from_int(
                        (deg * 2 + k * 115 + uid as i32 * 29) % 360,
                    )) * Fixed::from_int(4))
                    .to_int()
                        & !1;
                    let spread = (k - 1) * ((rx * 45 / 100).max(4) & !1);
                    let fx = bx + spread + sway;
                    let fy = by - ((cycle * 2 / 3) & !1);
                    let fade = ((24 - cycle) * 10).clamp(36, 235) as u8;
                    if cycle < 14 {
                        // Multi-tone 2px layered flame tongue: crimson outer tip, orange body, white-gold core.
                        p.fill(
                            Rect::new(
                                Fixed::from_int(fx - 2),
                                Fixed::from_int(fy - 4),
                                Fixed::from_int(4),
                                Fixed::from_int(6),
                            ),
                            Color::rgba(232, 68, 28, (u16::from(fade) * 3 / 4).max(48) as u8),
                            Fixed::ZERO,
                        );
                        p.fill(
                            Rect::new(
                                Fixed::from_int(fx - 2),
                                Fixed::from_int(fy - 2),
                                Fixed::from_int(4),
                                Fixed::from_int(4),
                            ),
                            Color::rgba(255, 148, 42, fade),
                            Fixed::ZERO,
                        );
                        p.fill(
                            Rect::new(
                                Fixed::from_int(fx),
                                Fixed::from_int(fy),
                                Fixed::from_int(2),
                                Fixed::from_int(2),
                            ),
                            Color::rgba(255, 246, 178, fade),
                            Fixed::ZERO,
                        );
                    } else {
                        // Rising glowing gold/orange ember mote dissolving into the air.
                        p.fill(
                            Rect::new(
                                Fixed::from_int(fx),
                                Fixed::from_int(fy - 4),
                                Fixed::from_int(2),
                                Fixed::from_int(2),
                            ),
                            Color::rgba(255, 214, 88, fade),
                            Fixed::ZERO,
                        );
                    }
                }
            }
        });
    }
}

/// Ctrl+F target lock: corner brackets + a search-highlight underline on the
/// highest-HP foe that actually has a live stage member this frame. One target.
fn ctrl_f_lock(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &crate::sim::Sim,
    fx: &crate::view::arena::Fx,
) {
    if let Some(spot) = sim.focus_spot() {
        let base = [spot.x, Fixed::ONE, spot.y];
        if let Some(c) = project(cam, view, base)
            && on_screen(view, c)
        {
            let r = radius_px(cam, view, base, spot.radius + Fixed::from_int(10))
                .clamp(Fixed::from_int(16), Fixed::from_int(80));
            let ry = r * Fixed::sin_deg(cam.pitch_deg).max(Fixed::from_ratio(35, 100));
            pixel_floor_pad(p, c, r, ry, Color::rgb(75, 251, 225), 3);
            for side in [-1, 1] {
                let tip = Point::new(c.x + r * side, c.y);
                for dy in [-6, 6] {
                    p.line(
                        tip,
                        Point::new(tip.x + Fixed::from_int(side * 8), c.y + Fixed::from_int(dy)),
                        Color::rgb(223, 255, 242),
                        Fixed::from_int(3),
                    );
                }
            }
        }
        return;
    }
    if !sim
        .weapons
        .iter()
        .any(|w| w.def == crate::data::WeaponId::CtrlF)
    {
        return;
    }
    let mut best: Option<(Fixed, Fixed, Fixed)> = None;
    for &uid in &fx.visible[..fx.visible_count] {
        if uid == crate::view::arena::stage::PLAYER_UID {
            continue;
        }
        let Some(e) = sim.enemies.iter().find(|e| e.uid == uid && e.targetable()) else {
            continue;
        };
        if best.map(|(hp, _, _)| e.hp > hp).unwrap_or(true) {
            best = Some((e.hp, e.x, e.y));
        }
    }
    let Some((_, wx, wy)) = best else { return };
    // Perspective-squashed floor target bracket anchored cleanly BELOW the 3D target!
    let base = [fixed(wx), Fixed::ZERO, fixed(wy)];
    let Some(center) = project(cam, view, base) else {
        return;
    };
    if !on_screen(view, center) {
        return;
    }
    let squash = Fixed::sin_deg(cam.pitch_deg).max(Fixed::from_ratio(30, 100));
    let r = radius_px(cam, view, base, fixed(26.0)).clamp(Fixed::from_int(14), Fixed::from_int(44));
    let ry = (r * squash).max(Fixed::from_int(8));
    pixel_floor_pad(p, center, r, ry, Color::rgba(255, 220, 112, 205), 2);
}

/// Health bars for exactly the actors that have a live stage member this frame
/// (the same `fx.visible` list the ground shadows and the reconcile use), so a
/// bar never floats over an actor with no voxel.
/// Rotate the vector on the ground plane, including behind the near plane.
/// Normalizing in world space avoids a flipped cue or a divide by zero when
/// the camera passes directly over the target.
fn route_bearing(cam: Camera, dx: Fixed, dz: Fixed) -> Option<(Fixed, Fixed)> {
    let length = crate::sim::dist(dx, dz, Fixed::ZERO, Fixed::ZERO);
    if length < Fixed::ONE {
        return None;
    }
    let (s, c) = (Fixed::sin_deg(cam.yaw_deg), Fixed::cos_deg(cam.yaw_deg));
    Some(((dx * c - dz * s) / length, -(dx * s + dz * c) / length))
}

fn route_arrow(p: &mut ArenaPainter<'_, '_>, at: Point, dir: (Fixed, Fixed), color: Color) {
    let (dx, dy) = dir;
    let point =
        |f: i32, side: i32| Point::new(at.x + dx * f - dy * side, at.y + dy * f + dx * side);
    for (n, ink) in [(2, Color::rgba(39, 24, 48, 230)), (0, color)] {
        p.quad(
            [
                point(7 + n, 0),
                point(-5 - n, 7 + 2 * n),
                point(-2 - n, 0),
                point(-5 - n, -7 - 2 * n),
            ],
            ink,
        );
    }
    p.line(
        point(3, 0),
        point(0, -3),
        Color::rgb(255, 248, 211),
        Fixed::from_int(2),
    );
}

fn boss_route_arrow(
    p: &mut ArenaPainter<'_, '_>,
    at: Point,
    dir: (Fixed, Fixed),
    color: Color,
    pulse: bool,
) {
    let (dx, dy) = dir;
    let point =
        |f: i32, side: i32| Point::new(at.x + dx * f - dy * side, at.y + dy * f + dx * side);
    // Bold pixel-snapped obsidian silhouette + vibrant Boss chevron + pulsing core.
    p.quad(
        [point(12, 0), point(-8, 11), point(-4, 0), point(-8, -11)],
        Color::rgba(22, 12, 28, 242),
    );
    p.quad(
        [point(9, 0), point(-6, 8), point(-2, 0), point(-6, -8)],
        color,
    );
    let core = if pulse {
        Color::rgb(255, 244, 178)
    } else {
        Color::rgb(255, 172, 152)
    };
    p.quad(
        [point(5, 0), point(-2, 4), point(0, 0), point(-2, -4)],
        core,
    );
}

/// If a target is outside the camera, point from the player instead of
/// drawing under a thumb or behind a cutout at the edge of the screen.
fn route_bearings(p: &mut ArenaPainter<'_, '_>, cam: Camera, view: Rect, game: &Game) {
    use crate::sim::RouteForkKind::*;
    let sim = &game.sim;
    let r = &sim.route_fork;
    let speech = sim.room_task.beat == crate::sim::RoomBeat::Speech;
    let signal = sim.hazards.iter().find_map(|h| {
        let ink = match h.kind {
            HazardKind::Field(crate::sim::FieldEvent::Relay(_)) => field::PAD,
            HazardKind::Field(crate::sim::FieldEvent::Carrier(_)) => field::MARK,
            _ => return None,
        };
        sim.tower.live_at(h.x, h.y).then_some((h.x, h.y, ink))
    });
    let has_live_boss = sim.enemies.iter().any(|e| {
        e.alive
            && e.boss_role != crate::sim::BossRole::Phantom
            && (e.kind.def().boss || e.boss_role != crate::sim::BossRole::Standard)
            && sim.tower.live_at(e.x, e.y)
    });
    if (!r.progress.enabled && !speech && signal.is_none() && !has_live_boss)
        || sim.phase != crate::sim::Phase::Arena
        || sim.cinematic
    {
        return;
    }
    let (px, py) = (sim.player.x, sim.player.y);
    let Some(hero) = project(cam, view, [px, Fixed::from_int(12), py]) else {
        return;
    };
    let edge = Fixed::from_int(22);
    let reach = (view.h / 6).clamp(Fixed::from_int(36), Fixed::from_int(78));
    if has_live_boss {
        let pulse = ((game.clock_ms / 180) & 1) == 0;
        let boss_edge = Fixed::from_int(26);
        for e in &sim.enemies {
            if !e.alive
                || e.boss_role == crate::sim::BossRole::Phantom
                || (!e.kind.def().boss && e.boss_role == crate::sim::BossRole::Standard)
                || !sim.tower.live_at(e.x, e.y)
            {
                continue;
            }
            if let Some(at) = project(cam, view, [e.x, Fixed::ZERO, e.y])
                && at.x >= view.x + boss_edge
                && at.x < view.x + view.w - boss_edge
                && at.y >= view.y + boss_edge
                && at.y < view.y + view.h - boss_edge
            {
                continue;
            }
            let ink = if e.boss_role == crate::sim::BossRole::MergeIncoming {
                BRANCH_BEARING_INK
            } else {
                BOSS_BEARING_INK
            };
            if let Some((dx, dy)) = route_bearing(cam, e.x - px, e.y - py) {
                let pos = Point::new(hero.x + reach * dx, hero.y + reach * dy);
                boss_route_arrow(p, pos, (dx, dy), ink, pulse);
            }
        }
    }
    let mut indicate = |x: Fixed, y: Fixed, color| {
        if let Some(at) = project(cam, view, [x, Fixed::ZERO, y])
            && at.x >= view.x + edge
            && at.x < view.x + view.w - edge
            && at.y >= view.y + edge
            && at.y < view.y + view.h - edge
        {
            return;
        }
        if let Some((dx, dy)) = route_bearing(cam, x - px, y - py) {
            let pos = Point::new(hero.x + reach * dx, hero.y + reach * dy);
            route_arrow(p, pos, (dx, dy), color);
        }
    };
    if speech {
        if let Some(e) = sim
            .enemies
            .iter()
            .find(|e| e.alive && e.uid == sim.room_task.speaker)
        {
            indicate(e.x, e.y, rooms::GOLD);
        }
        return;
    }
    if let Some((x, y, ink)) = signal {
        indicate(x, y, ink);
    }
    if !r.progress.enabled {
        return;
    }
    match r.active {
        EliteBounty if r.bounty_timer > Fixed::ZERO && !r.bounty_done => {
            for e in &sim.enemies {
                if !sim.tower.live_at(e.x, e.y) {
                    continue;
                }
                if e.alive && r.bounty_uids.contains(&e.uid) {
                    indicate(e.x, e.y, BOUNTY_INK);
                }
            }
        }
        PantryIncident if !r.pantry_done => {
            indicate(
                crate::sim::ARENA_W / 2,
                crate::sim::ARENA_H / 2,
                Color::rgb(104, 250, 224),
            );
        }
        DoubleTrouble if !r.double_done => {
            for e in &sim.enemies {
                if !sim.tower.live_at(e.x, e.y) {
                    continue;
                }
                if e.alive && Some(e.uid) != sim.boss_uid && r.double_uids.contains(&e.uid) {
                    indicate(e.x, e.y, TWIN_INK);
                }
            }
        }
        DoubleTrouble => {
            for (i, drop) in sim.world_props.pedestals.iter().enumerate() {
                if sim.is_twin_drop(i) {
                    indicate(drop.x, drop.y, BOUNTY_INK);
                }
            }
        }
        _ => {}
    }
}

const BOUNTY_INK: Color = Color::rgb(255, 181, 55);
const TWIN_INK: Color = Color::rgb(252, 116, 142);
const BOSS_BEARING_INK: Color = Color::rgb(255, 62, 78);
const BRANCH_BEARING_INK: Color = Color::rgb(82, 224, 255);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
enum ThreatLevel {
    #[default]
    None = 0,
    Flank = 1,
    Close = 2,
    Imminent = 3,
}

#[derive(Clone, Copy, Debug)]
struct RearSector {
    level: ThreatLevel,
    dist_sq: f32,
}

impl Default for RearSector {
    fn default() -> Self {
        Self {
            level: ThreatLevel::None,
            dist_sq: f32::MAX,
        }
    }
}

/// Zero-allocation 12-sector (30° per sector) rear/flank threat aggregator for 3D camera mode.
/// All direction math uses `f32` to avoid `Q24.8` `Fixed` multiplication overflow, and every
/// candidate threat is gated by `sim.tower.live_at(x, y)` for strict room isolation.
fn collect_rear_sectors(cam: Camera, view: Rect, sim: &crate::sim::Sim) -> [RearSector; 12] {
    let mut sectors = [RearSector::default(); 12];
    let (px, py) = (sim.player.x, sim.player.y);
    let yaw_rad = cam.yaw_deg.to_f32().to_radians();
    let (sin_y, cos_y) = (yaw_rad.sin(), yaw_rad.cos());
    let fwd = (sin_y, cos_y);

    let mut consider = |tx: Fixed, tz: Fixed, level: ThreatLevel, force_dist_sq: Option<f32>| {
        if level == ThreatLevel::None || !sim.tower.live_at(tx, tz) {
            return;
        }
        let dx = (tx - px).to_f32();
        let dz = (tz - py).to_f32();
        let dist_sq = force_dist_sq.unwrap_or(dx * dx + dz * dz);
        let raw_sq = dx * dx + dz * dz;
        if raw_sq < 1.0 {
            return;
        }
        let inv = raw_sq.sqrt().recip();
        let (nx, nz) = (dx * inv, dz * inv);
        let in_rear_cone = nx * fwd.0 + nz * fwd.1 < 0.25;
        let off_screen =
            project(cam, view, [tx, Fixed::from_int(12), tz]).is_none_or(|pt| !on_screen(view, pt));
        if !in_rear_cone && !off_screen {
            return;
        }
        // Screen-space bearing matching `route_bearing`: right = dx*cos - dz*sin, down = -(dx*sin + dz*cos).
        let bx = nx * cos_y - nz * sin_y;
        let by = -(nx * sin_y + nz * cos_y);
        let theta = by.atan2(bx);
        let idx = (((theta + core::f32::consts::PI) / (core::f32::consts::TAU / 12.0)).floor()
            as i32)
            .rem_euclid(12) as usize;
        let slot = &mut sectors[idx];
        if level > slot.level || (level == slot.level && dist_sq < slot.dist_sq) {
            slot.level = level;
            slot.dist_sq = dist_sq;
        }
    };

    // 1. Incoming enemy projectiles.
    for proj in &sim.projectiles {
        if proj.from_player || proj.delay > Fixed::ZERO {
            continue;
        }
        let dx = (proj.x - px).to_f32();
        let dz = (proj.y - py).to_f32();
        let vx = proj.vx.to_f32();
        let vz = proj.vy.to_f32();
        // Approaching check: (player - proj) dot v > 0
        if (-dx) * vx + (-dz) * vz <= 0.0 {
            continue;
        }
        let max_dist = if matches!(
            proj.style,
            ProjStyle::Laser
                | ProjStyle::CurveLaser
                | ProjStyle::Cleaver
                | ProjStyle::Sword
                | ProjStyle::InterestChain
        ) {
            320.0_f32
        } else {
            220.0_f32
        };
        let d2 = dx * dx + dz * dz;
        if d2 <= max_dist * max_dist {
            consider(proj.x, proj.y, ThreatLevel::Imminent, Some(d2));
        }
    }

    // 2. Active enemies (windup/dash/blink imminent, close, and flank).
    for e in &sim.enemies {
        if !e.alive
            || matches!(
                e.state,
                crate::sim::AiState::Spawning | crate::sim::AiState::Burrowed
            )
        {
            continue;
        }
        let dx = (e.x - px).to_f32();
        let dz = (e.y - py).to_f32();
        let d2 = dx * dx + dz * dz;
        let level = if matches!(
            e.state,
            crate::sim::AiState::Windup | crate::sim::AiState::Dash | crate::sim::AiState::Blink
        ) && d2 <= 320.0 * 320.0
        {
            ThreatLevel::Imminent
        } else if d2 <= 165.0 * 165.0 {
            ThreatLevel::Close
        } else if d2 <= 260.0 * 260.0 {
            ThreatLevel::Flank
        } else {
            ThreatLevel::None
        };
        if level != ThreatLevel::None {
            consider(e.x, e.y, level, Some(d2));
        }
    }

    // 3. Non-spawn ground hazards nearby behind/beside player.
    for h in &sim.hazards {
        if matches!(h.kind, HazardKind::Spawn(_, _)) {
            continue;
        }
        let dx = (h.x - px).to_f32();
        let dz = (h.y - py).to_f32();
        let d2 = dx * dx + dz * dz;
        if d2 <= 140.0 * 140.0 {
            consider(h.x, h.y, ThreatLevel::Close, Some(d2));
        }
    }

    // 4. Sweeping boss laser close to player on flank/rear.
    let laser = &sim.boss_arena.laser;
    if laser.active {
        let ox = laser.origin_x.to_f32();
        let oz = laser.origin_y.to_f32();
        let ang = laser.angle.to_f32();
        let lx = ang.cos();
        let lz = ang.sin();
        let len = laser.length.to_f32().max(1.0);
        let rel_x = px.to_f32() - ox;
        let rel_z = py.to_f32() - oz;
        let t = (rel_x * lx + rel_z * lz).clamp(0.0, len);
        let cx = ox + lx * t;
        let cz = oz + lz * t;
        let dx = cx - px.to_f32();
        let dz = cz - py.to_f32();
        let d2 = dx * dx + dz * dz;
        if d2 <= 260.0 * 260.0 {
            consider(
                Fixed::from_f32(cx),
                Fixed::from_f32(cz),
                ThreatLevel::Imminent,
                Some(d2),
            );
        }
    }

    // 5. Planted Tyrant swords entering crimson recall warning.
    for sw in &sim.boss_arena.planted_swords {
        if !sw.active || sw.timer > Fixed::from_ratio(65, 100) {
            continue;
        }
        let dx = (sw.x - px).to_f32();
        let dz = (sw.y - py).to_f32();
        let d2 = dx * dx + dz * dz;
        if d2 <= 320.0 * 320.0 {
            consider(sw.x, sw.y, ThreatLevel::Imminent, Some(d2));
        }
    }

    sectors
}

/// Diegetic 3D rear-threat tactical radar ring orbiting cleanly outside `route_bearings`
/// (`r = reach + 14px`) so rear attacks and flanking projectiles read instantaneously in
/// over-the-shoulder 3D combat without cluttering 2D top-down play.
fn rear_threat_arc(p: &mut ArenaPainter<'_, '_>, cam: Camera, view: Rect, game: &Game) {
    let sim = &game.sim;
    if game.fx.rig.blend() <= Fixed::from_ratio(3, 10)
        || sim.phase != crate::sim::Phase::Arena
        || sim.cinematic
    {
        return;
    }
    let Some(hero) = project(cam, view, [sim.player.x, Fixed::from_int(12), sim.player.y]) else {
        return;
    };
    let sectors = collect_rear_sectors(cam, view, sim);

    // Select top 5 sectors by (level DESC, dist_sq ASC) on stack without allocation.
    let mut ranked = [(0usize, RearSector::default()); 12];
    let mut count = 0usize;
    for (idx, sec) in sectors.into_iter().enumerate() {
        if sec.level != ThreatLevel::None {
            ranked[count] = (idx, sec);
            count += 1;
        }
    }
    if count == 0 {
        return;
    }
    ranked[..count].sort_unstable_by(|a, b| {
        b.1.level
            .cmp(&a.1.level)
            .then_with(|| a.1.dist_sq.total_cmp(&b.1.dist_sq))
    });
    let show = count.min(5);

    let reach = (view.h / 6).clamp(Fixed::from_int(36), Fixed::from_int(78));
    let r = (reach + Fixed::from_int(14)).to_f32();
    let sa = crate::ui::safe_area::current();
    let min_x = view.x + Fixed::from_int(sa.left + 10);
    let max_x = (view.x + view.w - Fixed::from_int(sa.right + 10)).max(min_x);
    let min_y = view.y + Fixed::from_int(sa.top + 10);
    let max_y = (view.y + view.h - Fixed::from_int(sa.bottom + 10)).max(min_y);
    let clamp_pt = |x: f32, y: f32| {
        Point::new(
            Fixed::from_f32(x).clamp(min_x, max_x),
            Fixed::from_f32(y).clamp(min_y, max_y),
        )
    };

    let pulse = ((game.clock_ms / 180) & 1) == 0;
    let sector_step = core::f32::consts::TAU / 12.0;
    let half_arc = 11.0_f32.to_radians();

    for &(idx, sec) in &ranked[..show] {
        let mid = -core::f32::consts::PI + (idx as f32 + 0.5) * sector_step;
        const SEGS: usize = 4;
        let mut pts = [Point::ZERO; SEGS + 1];
        for (i, pt) in pts.iter_mut().enumerate() {
            let frac = (i as f32) / (SEGS as f32);
            let a = mid - half_arc + (2.0 * half_arc) * frac;
            *pt = clamp_pt(hero.x.to_f32() + a.cos() * r, hero.y.to_f32() + a.sin() * r);
        }

        let (ink_a, ink_w, body_col, body_w) = match sec.level {
            ThreatLevel::Imminent => (
                if pulse { 244u8 } else { 215u8 },
                Fixed::from_int(6),
                if pulse {
                    Color::rgba(255, 42, 76, 252)
                } else {
                    Color::rgba(255, 86, 62, 230)
                },
                Fixed::from_int(3),
            ),
            ThreatLevel::Close => (
                210u8,
                Fixed::from_int(5),
                Color::rgba(255, 128, 48, 224),
                Fixed::from_int(3),
            ),
            ThreatLevel::Flank => (
                135u8,
                Fixed::from_int(4),
                Color::rgba(212, 62, 78, 152),
                Fixed::from_int(2),
            ),
            ThreatLevel::None => continue,
        };
        let ink = Color::rgba(14, 8, 22, ink_a);
        for i in 0..SEGS {
            p.line(pts[i], pts[i + 1], ink, ink_w);
        }
        for i in 0..SEGS {
            p.line(pts[i], pts[i + 1], body_col, body_w);
        }

        let (cs, sn) = (mid.cos(), mid.sin());
        let (tx, ty) = (-sn, cs);
        let cx = hero.x.to_f32() + cs * r;
        let cy = hero.y.to_f32() + sn * r;
        match sec.level {
            ThreatLevel::Imminent => {
                // Luminous inner highlight along the arc + crisp outward danger chevron spike!
                let core_col = if pulse {
                    Color::rgba(255, 248, 206, 245)
                } else {
                    Color::rgba(255, 198, 182, 215)
                };
                for i in 0..SEGS {
                    p.line(pts[i], pts[i + 1], core_col, Fixed::ONE);
                }
                let spike = if pulse { 11.5_f32 } else { 9.5_f32 };
                let wing = 6.5_f32;
                let tip_o = clamp_pt(cx + cs * (spike + 2.0), cy + sn * (spike + 2.0));
                let l_o = clamp_pt(
                    cx - cs * 2.0 + tx * (wing + 2.0),
                    cy - sn * 2.0 + ty * (wing + 2.0),
                );
                let r_o = clamp_pt(
                    cx - cs * 2.0 - tx * (wing + 2.0),
                    cy - sn * 2.0 - ty * (wing + 2.0),
                );
                let back_o = clamp_pt(cx + cs * 1.0, cy + sn * 1.0);
                p.quad([tip_o, l_o, back_o, r_o], ink);

                let tip = clamp_pt(cx + cs * spike, cy + sn * spike);
                let l = clamp_pt(cx + tx * wing, cy + ty * wing);
                let r_pt = clamp_pt(cx - tx * wing, cy - ty * wing);
                let back = clamp_pt(cx + cs * 2.0, cy + sn * 2.0);
                p.quad([tip, l, back, r_pt], body_col);

                let tip_c = clamp_pt(cx + cs * (spike * 0.62), cy + sn * (spike * 0.62));
                let l_c = clamp_pt(cx + cs * 1.5 + tx * 2.8, cy + sn * 1.5 + ty * 2.8);
                let r_c = clamp_pt(cx + cs * 1.5 - tx * 2.8, cy + sn * 1.5 - ty * 2.8);
                let back_c = clamp_pt(cx + cs * 2.2, cy + sn * 2.2);
                p.quad([tip_c, l_c, back_c, r_c], core_col);
            }
            ThreatLevel::Close => {
                // Compact outward warning pip on amber-orange close arc.
                let tip_o = clamp_pt(cx + cs * 8.5, cy + sn * 8.5);
                let l_o = clamp_pt(cx + tx * 5.0, cy + ty * 5.0);
                let r_o = clamp_pt(cx - tx * 5.0, cy - ty * 5.0);
                let back_o = clamp_pt(cx + cs * 1.0, cy + sn * 1.0);
                p.quad([tip_o, l_o, back_o, r_o], ink);

                let tip = clamp_pt(cx + cs * 6.5, cy + sn * 6.5);
                let l = clamp_pt(cx + tx * 3.5, cy + ty * 3.5);
                let r_pt = clamp_pt(cx - tx * 3.5, cy - ty * 3.5);
                let back = clamp_pt(cx + cs * 1.5, cy + sn * 1.5);
                p.quad([tip, l, back, r_pt], Color::rgba(255, 224, 152, 236));
            }
            ThreatLevel::Flank | ThreatLevel::None => {}
        }
    }
}

fn health_bars(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &crate::sim::Sim,
    fx: &crate::view::arena::Fx,
    clock_ms: u64,
) {
    let carrier = field::carrier(sim);
    for &uid in &fx.visible[..fx.visible_count] {
        if uid == crate::view::arena::stage::PLAYER_UID {
            continue;
        }
        let Some(enemy) = sim.enemies.iter().find(|e| e.uid == uid && e.alive) else {
            continue;
        };
        let r = &sim.route_fork;
        let marked = r.progress.enabled
            && sim.phase == crate::sim::Phase::Arena
            && match r.active {
                crate::sim::RouteForkKind::EliteBounty => {
                    r.bounty_timer > Fixed::ZERO && r.bounty_uids.contains(&uid)
                }
                crate::sim::RouteForkKind::DoubleTrouble => r.double_uids.contains(&uid),
                _ => false,
            };
        let mic =
            sim.room_task.beat == crate::sim::RoomBeat::Speech && uid == sim.room_task.speaker;
        let boss = enemy.kind.def().boss || enemy.boss_role != crate::sim::BossRole::Standard;
        let elite = enemy.elite && !boss;
        let target = carrier.filter(|&(id, _)| uid == id);
        if enemy.hp >= enemy.max_hp && !marked && !mic && !elite && target.is_none() {
            continue;
        }
        // Primary boss already has the top-center segmented HUD bar; avoid
        // drawing a giant redundant floating bar across its sprite.
        if boss && sim.boss_uid == Some(enemy.uid) {
            continue;
        }
        // True crown clearance in world units (accounting for boss scale & 3D
        // pitch foreshortening so the bar always floats cleanly ABOVE the head,
        // never cutting across foreheads or eyes!).
        let head = models::enemy_height(enemy) * Fixed::from_ratio(118, 100) + Fixed::from_int(6);
        if p.occluded([enemy.x, (head - Fixed::from_int(6)) / 2, enemy.y]) {
            continue;
        }
        let base = [fixed(enemy.x), head, fixed(enemy.y)];
        let Some(top) = project(cam, view, base) else {
            continue;
        };
        // Skip actors whose body the stage culls above the frame (no voxel).
        if top.y < view.y - Fixed::from_int(16) {
            continue;
        }
        let w = radius_px(cam, view, base, fixed(enemy.radius)) * 2;
        let w_i = ((if boss {
            w.clamp(Fixed::from_int(44), Fixed::from_int(96))
        } else {
            w.clamp(Fixed::from_int(22), Fixed::from_int(60))
        })
        .to_int()
            + 1)
            & !1;
        let h_i = if boss { 6 } else { 4 };
        let frac = (enemy.hp / enemy.max_hp).clamp(Fixed::ZERO, Fixed::ONE);
        let y_i = ((top.y.to_int() - 8 - h_i).max(view.y.to_int() + 2)) & !1;
        let x_i = ((top.x.to_int() - w_i / 2)
            .max(view.x.to_int() + 2)
            .min(view.x.to_int() + view.w.to_int() - w_i - 2))
            & !1;
        if mic {
            rooms::mic(
                p,
                Point::new(top.x, Fixed::from_int(y_i - 14)),
                sim.room_task.clock,
            );
        } else if let Some((_, left)) = target {
            field::target(p, Point::new(top.x, Fixed::from_int(y_i - 14)), left);
        } else if marked {
            route_arrow(
                p,
                Point::new(top.x, Fixed::from_int(y_i - 12)),
                (Fixed::ZERO, Fixed::ONE),
                if boss { TWIN_INK } else { BOUNTY_INK },
            );
        }
        // Crisp 2px pixel-bordered mini-meter with sunlit top highlight!
        p.fill(
            Rect::new(
                Fixed::from_int(x_i - 2),
                Fixed::from_int(y_i - 2),
                Fixed::from_int(w_i + 4),
                Fixed::from_int(h_i + 4),
            ),
            Color::rgba(8, 7, 18, 224),
            Fixed::ZERO,
        );
        let fill_w = ((Fixed::from_int(w_i) * frac).to_int().clamp(2, w_i) + 1) & !1;
        let fill_col = if boss {
            Color::rgb(220, 114, 244)
        } else if elite {
            Color::rgb(255, 177, 38)
        } else {
            Color::rgb(238, 86, 76)
        };
        p.fill(
            Rect::new(
                Fixed::from_int(x_i),
                Fixed::from_int(y_i),
                Fixed::from_int(fill_w.min(w_i)),
                Fixed::from_int(h_i),
            ),
            fill_col,
            Fixed::ZERO,
        );
        p.fill(
            Rect::new(
                Fixed::from_int(x_i),
                Fixed::from_int(y_i),
                Fixed::from_int(fill_w.min(w_i)),
                Fixed::from_int(2),
            ),
            Color::rgba(255, 246, 232, 92),
            Fixed::ZERO,
        );
        if elite {
            // Gold end caps also distinguish the meter by shape.
            for x in [x_i - 2, x_i + w_i] {
                p.fill(
                    Rect::new(
                        Fixed::from_int(x),
                        Fixed::from_int(y_i - 2),
                        Fixed::from_int(2),
                        Fixed::from_int(h_i + 4),
                    ),
                    Color::rgb(255, 228, 148),
                    Fixed::ZERO,
                );
            }
        }
    }

    // Companion `InternAlly` overhead Lv.1/2/3 micro HP bar + star pips.
    if sim.tower.active && sim.intern.active && sim.tower.live_at(sim.intern.x, sim.intern.y) {
        let ally = sim.intern;
        if !p.occluded([ally.x, Fixed::from_int(20), ally.y])
            && let Some(pt) = project(
                cam,
                view,
                [fixed(ally.x), Fixed::from_int(34), fixed(ally.y)],
            )
            && on_screen(view, pt)
        {
            let bw = 28i32;
            let bh = 4i32;
            let x_i = pt.x.round().to_int() - bw / 2;
            let y_i = pt.y.round().to_int() - bh - 4;
            let frac = (ally.hp / ally.max_hp.max(Fixed::ONE)).clamp(Fixed::ZERO, Fixed::ONE);
            let fill_w = (Fixed::from_int(bw) * frac).round().to_int().clamp(0, bw);
            // Dark crisp outer border + track
            p.fill(
                Rect::new(
                    Fixed::from_int(x_i - 1),
                    Fixed::from_int(y_i - 1),
                    Fixed::from_int(bw + 2),
                    Fixed::from_int(bh + 2),
                ),
                Color::rgba(10, 14, 22, 225),
                Fixed::ZERO,
            );
            // Emerald-mint ally fill (golden once graduated!)
            let fill_col = if ally.graduated {
                Color::rgb(255, 218, 92)
            } else {
                Color::rgb(98, 246, 174)
            };
            if fill_w > 0 {
                p.fill(
                    Rect::new(
                        Fixed::from_int(x_i),
                        Fixed::from_int(y_i),
                        Fixed::from_int(fill_w),
                        Fixed::from_int(bh),
                    ),
                    fill_col,
                    Fixed::ZERO,
                );
            }
            // Hand-crafted pixel-art rank badge perched cleanly above InternAlly's HP bar:
            // Lv.1 lime sprout (菜芽) -> Lv.2 cyan badge star (工牌星) -> Lv.3 graduated gold crown (转正金冠).
            let lv = ally.level.clamp(1, 3);
            let bob = if ((clock_ms / 420) & 1) == 0 {
                0i32
            } else {
                -1i32
            };
            let (rows, primary, hi, accent): (&[&[u8]], Color, Color, Color) =
                if ally.graduated || lv >= 3 {
                    (
                        &[b"+..+..+", b"##.#.##", b"#######", b"###:###", b"#######"],
                        Color::rgb(255, 214, 72),
                        Color::rgb(255, 250, 206),
                        Color::rgb(255, 76, 118),
                    )
                } else if lv == 2 {
                    (
                        &[b"...#...", b"..#+#..", b"##+++##", b"..#+#..", b"...#..."],
                        Color::rgb(82, 232, 255),
                        Color::rgb(240, 254, 255),
                        Color::rgb(46, 152, 206),
                    )
                } else {
                    (
                        &[b".+#.#+.", b"+##.##+", b"..###..", b"...#...", b"...:..."],
                        Color::rgb(104, 248, 158),
                        Color::rgb(228, 255, 236),
                        Color::rgb(42, 174, 102),
                    )
                };
            let cell = 2i32;
            let badge_w = 7 * cell;
            let badge_h = 5 * cell;
            let bx = x_i + (bw - badge_w) / 2;
            let by = y_i - badge_h - 3 + bob;
            let outline = Color::rgba(8, 12, 20, 225);
            // Crisp 1px dark silhouette backing behind every lit pixel.
            for (ry, row) in rows.iter().enumerate() {
                for (rx, &ch) in row.iter().enumerate() {
                    if ch == b'.' {
                        continue;
                    }
                    let px = bx + rx as i32 * cell;
                    let py = by + ry as i32 * cell;
                    p.fill(
                        Rect::new(
                            Fixed::from_int(px - 1),
                            Fixed::from_int(py - 1),
                            Fixed::from_int(cell + 2),
                            Fixed::from_int(cell + 2),
                        ),
                        outline,
                        Fixed::ZERO,
                    );
                }
            }
            for (ry, row) in rows.iter().enumerate() {
                for (rx, &ch) in row.iter().enumerate() {
                    let col = match ch {
                        b'#' => primary,
                        b'+' => hi,
                        b':' => accent,
                        _ => continue,
                    };
                    let px = bx + rx as i32 * cell;
                    let py = by + ry as i32 * cell;
                    p.fill(
                        Rect::new(
                            Fixed::from_int(px),
                            Fixed::from_int(py),
                            Fixed::from_int(cell),
                            Fixed::from_int(cell),
                        ),
                        col,
                        Fixed::ZERO,
                    );
                }
            }
        }
    }
}

/// Subtle tactical companion floor bracket under `InternAlly` so the buddy stays
/// instantaneously distinct from the hero even when playing as `CharacterId::Intern`.
fn intern_ground_fx(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &crate::sim::Sim,
    clock_ms: u64,
) {
    if !sim.tower.active || !sim.intern.active || !sim.tower.live_at(sim.intern.x, sim.intern.y) {
        return;
    }
    let ally = sim.intern;
    let base = [fixed(ally.x), Fixed::ZERO, fixed(ally.y)];
    let Some(c) = project(cam, view, base) else {
        return;
    };
    if !on_screen(view, c) {
        return;
    }
    let rx = radius_px(cam, view, base, Fixed::from_int(14));
    let squash = Fixed::sin_deg(cam.pitch_deg)
        .abs()
        .max(Fixed::from_ratio(35, 100));
    let ry = (rx * squash).max(Fixed::from_int(5));
    let phase = ((clock_ms / 24) % 80) as i32;
    let breath = 40 - (phase - 40).abs();
    let alpha = (118 + (breath * 68) / 40).clamp(110, 200) as u8;
    let col = if ally.graduated || ally.level >= 3 {
        Color::rgba(255, 218, 92, alpha)
    } else if ally.level == 2 {
        Color::rgba(82, 232, 255, alpha)
    } else {
        Color::rgba(104, 248, 162, alpha)
    };
    pixel_floor_pad(p, c, rx, ry, col, 2);
}

/// World-space bobbing pixel-art beacon (`▼` chevron + accent ping) hovered
/// directly over the currently active interactable (Shop desk, Pedestal,
/// Vault Gate, Elevator, Glitch Rift, Vending Shredder) so mobile and desktop
/// players immediately connect the nearby 3D object to the action prompt.
fn interactable_beacon(p: &mut ArenaPainter<'_, '_>, cam: Camera, view: Rect, game: &Game) {
    use crate::model::ContextPrompt;
    use crate::sim::{OfferKind, Phase, PropKind, TOWER_COLS, TOWER_ROWS, TOWER_TILE, TileKind};

    let prompt = game.hud.context_prompt;
    if prompt == ContextPrompt::None
        || game.sim.phase != Phase::Arena
        || game.fx.floor_panning()
        || game.cine.hides_hud()
    {
        return;
    }
    let sim = &game.sim;
    let target: Option<([Fixed; 3], Color)> = match prompt {
        ContextPrompt::Pedestal { kind, .. } => sim.nearest_pedestal().map(|pi| {
            let ped = sim.world_props.pedestals[pi];
            let col = if ped.is_angel {
                Color::rgb(255, 242, 152)
            } else if ped.is_vault {
                Color::rgb(255, 206, 72)
            } else {
                match kind {
                    OfferKind::Middleware(_, _) => Color::rgb(198, 138, 255),
                    OfferKind::ActiveArtifact(_) => Color::rgb(92, 236, 255),
                    OfferKind::Weapon(_, t) | OfferKind::Item(_, t) if t >= 4 => {
                        Color::rgb(255, 196, 68)
                    }
                    OfferKind::Weapon(_, 3) | OfferKind::Item(_, 3) => Color::rgb(186, 128, 255),
                    OfferKind::Weapon(_, 2) | OfferKind::Item(_, 2) => Color::rgb(96, 196, 255),
                    _ => Color::rgb(112, 236, 152),
                }
            };
            ([fixed(ped.x), Fixed::from_int(38), fixed(ped.y)], col)
        }),
        ContextPrompt::ShopBench => {
            let (px, py) = (sim.player.x, sim.player.y);
            sim.world_props
                .props
                .iter()
                .filter(|pr| pr.active && pr.kind == PropKind::Shopkeeper)
                .min_by_key(|pr| {
                    let dx = pr.x - px;
                    let dy = pr.y - py;
                    dx * dx + dy * dy
                })
                .map(|pr| {
                    (
                        [fixed(pr.x), Fixed::from_int(42), fixed(pr.y)],
                        Color::rgb(255, 214, 78),
                    )
                })
        }
        ContextPrompt::ShopBenchRobbed => {
            let (cx, cy) = sim.tower.rooms[0].center_world();
            Some((
                [
                    fixed(cx),
                    Fixed::from_int(40),
                    fixed(cy + Fixed::from_int(75)),
                ],
                Color::rgb(248, 86, 102),
            ))
        }
        ContextPrompt::VaultGate { .. } => {
            let (px, py) = (sim.player.x, sim.player.y);
            let (pc, pr) = crate::sim::TowerState::world_to_tile(px, py);
            let mut best: Option<(Fixed, Fixed, Fixed)> = None;
            for r in pr.saturating_sub(2)..=(pr + 2).min(TOWER_ROWS - 1) {
                for c in pc.saturating_sub(2)..=(pc + 2).min(TOWER_COLS - 1) {
                    if sim.tower.tile(c, r) == TileKind::DoorVault {
                        let tx = Fixed::from_int(c as i32 * TOWER_TILE + TOWER_TILE / 2);
                        let ty = Fixed::from_int(r as i32 * TOWER_TILE + TOWER_TILE / 2);
                        let d = (tx - px) * (tx - px) + (ty - py) * (ty - py);
                        if best.is_none_or(|b| d < b.0) {
                            best = Some((d, tx, ty));
                        }
                    }
                }
            }
            best.map(|(_, tx, ty)| {
                (
                    [fixed(tx), Fixed::from_int(44), fixed(ty)],
                    Color::rgb(255, 206, 72),
                )
            })
        }
        ContextPrompt::Elevator { .. } => Some((
            [
                fixed(sim.tower.elevator_x),
                Fixed::from_int(44),
                fixed(sim.tower.elevator_y),
            ],
            Color::rgb(96, 246, 186),
        )),
        ContextPrompt::GlitchRift { .. } => Some((
            [
                fixed(sim.tower.glitch_rift_x),
                Fixed::from_int(42),
                fixed(sim.tower.glitch_rift_y),
            ],
            Color::rgb(202, 132, 255),
        )),
        ContextPrompt::BlackMarketRift => Some((
            [
                fixed(sim.tower.black_market_rift_x),
                Fixed::from_int(42),
                fixed(sim.tower.black_market_rift_y),
            ],
            Color::rgb(255, 86, 148),
        )),
        ContextPrompt::VendingShredder { .. } => sim.near_vending_shredder().map(|idx| {
            let pr = sim.world_props.props[idx];
            (
                [fixed(pr.x), Fixed::from_int(40), fixed(pr.y)],
                Color::rgb(224, 152, 255),
            )
        }),
        ContextPrompt::PerformanceRoulette { .. } => sim.near_facility().map(|idx| {
            let pr = sim.world_props.props[idx];
            (
                [fixed(pr.x), Fixed::from_int(44), fixed(pr.y)],
                Color::rgb(255, 206, 72),
            )
        }),
        ContextPrompt::RefactorTerminal { .. } => sim.near_facility().map(|idx| {
            let pr = sim.world_props.props[idx];
            (
                [fixed(pr.x), Fixed::from_int(44), fixed(pr.y)],
                Color::rgb(86, 242, 218),
            )
        }),
        ContextPrompt::InternDesk { .. } => sim.near_facility().map(|idx| {
            let pr = sim.world_props.props[idx];
            (
                [fixed(pr.x), Fixed::from_int(42), fixed(pr.y)],
                Color::rgb(112, 248, 174),
            )
        }),
        ContextPrompt::WorkOrder { .. } => {
            if sim.work_order.active && !sim.work_order.resolved {
                Some((
                    [
                        fixed(sim.work_order.x),
                        Fixed::from_int(42),
                        fixed(sim.work_order.y),
                    ],
                    Color::rgb(255, 206, 72),
                ))
            } else {
                None
            }
        }
        ContextPrompt::TrialWave | ContextPrompt::None => None,
    };

    let Some((mut anchor, col)) = target else {
        return;
    };
    if cam.focal_distance.is_some() {
        anchor[1] = (anchor[1] - Fixed::from_int(8)).max(Fixed::from_int(24));
    }
    if p.occluded([anchor[0], Fixed::from_int(18), anchor[2]]) {
        return;
    }
    let Some(pt) = project(cam, view, anchor) else {
        return;
    };
    if !on_screen(view, pt) {
        return;
    }

    let phase = Fixed::from_ratio((game.clock_ms % 900) as i32, 900);
    let wave = Fixed::sin_rad(phase * Fixed::PI * 2);
    let bob = (wave * Fixed::from_int(3)).round().to_int();
    let cx = pt.x.round().to_int();
    let tip_y = pt.y.round().to_int() - 8 + bob;
    let f = Fixed::from_int;
    let ink = Color::rgba(10, 8, 22, 236);
    let hi = Color::rgb(255, 250, 214);

    // Subtle translucent downward guide beam connecting the chevron to the prop crown.
    p.fill(
        Rect::new(f(cx - 1), f(tip_y + 2), f(2), f(7)),
        Color { a: 88, ..col },
        Fixed::ZERO,
    );

    // Stepped pixel downward chevron (`▼`) with crisp 1px obsidian outline.
    // Rows from top to tip: widths 10, 8, 6, 4, 2.
    for (row, half_w) in [(0, 5), (1, 4), (2, 3), (3, 2), (4, 1)] {
        let y = tip_y - 5 + row;
        p.fill(
            Rect::new(f(cx - half_w - 1), f(y - 1), f(half_w * 2 + 2), f(3)),
            ink,
            Fixed::ZERO,
        );
    }
    for (row, half_w) in [(0, 5), (1, 4), (2, 3), (3, 2), (4, 1)] {
        let y = tip_y - 5 + row;
        p.fill(
            Rect::new(f(cx - half_w), f(y), f(half_w * 2), f(1)),
            col,
            Fixed::ZERO,
        );
    }
    // Crisp sunlit top highlight & shimmering crown pip above the chevron.
    p.fill(
        Rect::new(f(cx - 4), f(tip_y - 5), f(8), f(1)),
        hi,
        Fixed::ZERO,
    );
    p.fill(
        Rect::new(f(cx - 2), f(tip_y - 4), f(4), f(1)),
        Color::rgba(255, 252, 230, 175),
        Fixed::ZERO,
    );
    let pulse_a = if wave > Fixed::ZERO { 235 } else { 140 };
    p.fill(
        Rect::new(f(cx - 2), f(tip_y - 10), f(4), f(4)),
        Color::rgba(10, 8, 22, (u16::from(pulse_a) * 4 / 5) as u8),
        Fixed::ZERO,
    );
    p.fill(
        Rect::new(f(cx - 1), f(tip_y - 9), f(2), f(2)),
        Color { a: pulse_a, ..hi },
        Fixed::ZERO,
    );
}

/// Compact, jewel-like overhead hero vitals (HP + damage trail, Blue Slack
/// Shield when active, Dash hairline, and dynamic 5×5 micro status pips)
/// projected cleanly above the hero's 3D head in both top-down and chase cams.
fn player_overhead_hud(p: &mut ArenaPainter<'_, '_>, cam: Camera, view: Rect, game: &Game) {
    use crate::model::{
        SURFACE_BUFF_AMERICANO, SURFACE_BUFF_COFFEE, SURFACE_BUFF_CRYO, SURFACE_BUFF_STEAM,
    };
    use crate::sim::{Mobility, Phase};

    let sim = &game.sim;
    if sim.phase != Phase::Arena
        || !sim.player.alive
        || game.cine.hides_hud()
        || game.aftermath.falling()
    {
        return;
    }

    let player = &sim.player;
    let chase = cam.focal_distance.is_some();
    let head = if chase {
        super::stage::hero_crown_height(game) + Fixed::from_int(1)
    } else {
        super::stage::hero_crown_height(game) * Fixed::from_ratio(106, 100) + Fixed::from_int(4)
    };
    if p.occluded([player.x, (head - Fixed::from_int(4)) / 2, player.y]) {
        return;
    }
    let base = [fixed(player.x), head, fixed(player.y)];
    let Some(top) = project(cam, view, base) else {
        return;
    };
    if top.y < view.y - Fixed::from_int(16) {
        return;
    }

    let compact = view.w < Fixed::from_int(560) || view.h < Fixed::from_int(420);
    let diam = radius_px(cam, view, base, fixed(player.radius)) * 2;
    let w_i = if compact {
        (diam * Fixed::from_ratio(115, 100)).to_int().clamp(30, 38)
    } else {
        (diam * Fixed::from_ratio(110, 100)).to_int().clamp(36, 46)
    };
    let hp_h = if view.h < Fixed::from_int(300) { 3 } else { 4 };
    let has_shield = player.shield > Fixed::ZERO && player.max_shield > Fixed::ZERO;
    let shield_h = if has_shield { 2 } else { 0 };
    let shield_sep = if has_shield { 1 } else { 0 };
    let dash_h = if compact { 1 } else { 2 };
    let dash_sep = 1;
    let inner_h = shield_h + shield_sep + hp_h + dash_sep + dash_h;

    let area = crate::ui::safe_area::current();
    let min_x = view.x.to_int() + area.left + 4;
    let max_x = (view.x.to_int() + view.w.to_int() - area.right - w_i - 4).max(min_x);
    let min_y = view.y.to_int() + area.top + 10;
    let max_y = (view.y.to_int() + view.h.to_int() - area.bottom - inner_h - 4).max(min_y);
    let gap_above = if chase { 2 } else { 6 };
    let x_i = (top.x.round().to_int() - w_i / 2).clamp(min_x, max_x);
    let y_i = (top.y.round().to_int() - gap_above - inner_h).clamp(min_y, max_y);

    let f = Fixed::from_int;
    let blink_fast = ((game.clock_ms / 130) & 1) == 0;
    let blink_med = ((game.clock_ms / 240) & 1) == 0;

    // 1. Subtle 1px drop shadow & crisp 1px obsidian outer jewel frame.
    p.fill(
        Rect::new(f(x_i - 1), f(y_i + inner_h + 1), f(w_i + 2), f(1)),
        Color::rgba(4, 3, 12, 150),
        Fixed::ZERO,
    );
    let frame_col = if player.hurt_flash > Fixed::ZERO {
        Color::rgba(255, 210, 198, 245)
    } else if sim.active.rollback_shield_timer > Fixed::ZERO
        || sim.active.root_mode_timer > Fixed::ZERO
    {
        Color::rgba(116, 242, 255, 242)
    } else {
        Color::rgba(10, 8, 22, 238)
    };
    p.fill(
        Rect::new(f(x_i - 1), f(y_i - 1), f(w_i + 2), f(inner_h + 2)),
        frame_col,
        Fixed::ZERO,
    );
    // Tiny metallic corner glint pixels matching the game's riveted Steel/Cyan plates.
    let rim_col = if has_shield {
        Color::rgba(136, 238, 255, 145)
    } else {
        Color::rgba(186, 178, 224, 78)
    };
    p.fill(
        Rect::new(f(x_i), f(y_i - 1), f(w_i), f(1)),
        rim_col,
        Fixed::ZERO,
    );

    // 2. Blue Slack Shield micro-bar stacked seamlessly above HP when shield > 0.
    if has_shield {
        let sy = y_i;
        p.fill(
            Rect::new(f(x_i), f(sy), f(w_i), f(shield_h)),
            Color::rgba(14, 24, 42, 230),
            Fixed::ZERO,
        );
        let s_frac = (player.shield / player.max_shield).clamp(Fixed::ZERO, Fixed::ONE);
        let s_fill = (f(w_i) * s_frac).round().to_int().clamp(2, w_i);
        p.fill(
            Rect::new(f(x_i), f(sy), f(s_fill), f(shield_h)),
            Color::rgb(78, 222, 255),
            Fixed::ZERO,
        );
        p.fill(
            Rect::new(f(x_i), f(sy), f(s_fill), f(1)),
            Color::rgba(224, 252, 255, 150),
            Fixed::ZERO,
        );
        p.fill(
            Rect::new(f(x_i + s_fill - 1), f(sy), f(1), f(shield_h)),
            Color::rgba(244, 254, 255, 230),
            Fixed::ZERO,
        );
        p.fill(
            Rect::new(f(x_i), f(sy + shield_h), f(w_i), f(1)),
            Color::rgba(8, 7, 18, 240),
            Fixed::ZERO,
        );
    }

    // 3. Primary HP bar with damage-drain ghost trail & subtle quarter ticks.
    let hy = y_i + shield_h + shield_sep;
    p.fill(
        Rect::new(f(x_i), f(hy), f(w_i), f(hp_h)),
        Color::rgba(20, 14, 28, 232),
        Fixed::ZERO,
    );
    let hp_frac = if player.max_hp > Fixed::ZERO {
        (player.hp / player.max_hp).clamp(Fixed::ZERO, Fixed::ONE)
    } else {
        Fixed::ZERO
    };
    let hp_fill = if player.hp > Fixed::ZERO {
        (f(w_i) * hp_frac).round().to_int().clamp(2, w_i)
    } else {
        0
    };
    let trail_frac = game.fx.hero_hp_trail.clamp(hp_frac, Fixed::ONE);
    if trail_frac > hp_frac {
        let trail_fill = (f(w_i) * trail_frac).round().to_int().clamp(hp_fill, w_i);
        if trail_fill > hp_fill {
            p.fill(
                Rect::new(f(x_i + hp_fill), f(hy), f(trail_fill - hp_fill), f(hp_h)),
                Color::rgba(255, 224, 174, 220),
                Fixed::ZERO,
            );
        }
    }
    if hp_fill > 0 {
        let hp_col = if hp_frac > Fixed::HALF {
            Color::rgb(74, 224, 124)
        } else if hp_frac > Fixed::from_ratio(1, 4) {
            Color::rgb(248, 186, 56)
        } else if blink_med {
            Color::rgb(255, 82, 98)
        } else {
            Color::rgb(218, 42, 62)
        };
        p.fill(
            Rect::new(f(x_i), f(hy), f(hp_fill), f(hp_h)),
            hp_col,
            Fixed::ZERO,
        );
        p.fill(
            Rect::new(f(x_i), f(hy), f(hp_fill), f(1)),
            Color::rgba(255, 255, 240, 96),
            Fixed::ZERO,
        );
    }
    for q in [1, 2, 3] {
        let tx = x_i + (w_i * q) / 4;
        if tx > x_i && tx < x_i + w_i {
            p.fill(
                Rect::new(f(tx), f(hy), f(1), f(hp_h)),
                Color::rgba(10, 8, 22, 64),
                Fixed::ZERO,
            );
        }
    }

    // 4. Thin Dash readiness micro-hairline tucked along the bottom edge.
    let dy = hy + hp_h + 1;
    p.fill(
        Rect::new(f(x_i), f(hy + hp_h), f(w_i), f(1)),
        Color::rgba(8, 7, 18, 240),
        Fixed::ZERO,
    );
    p.fill(
        Rect::new(f(x_i), f(dy), f(w_i), f(dash_h)),
        Color::rgba(16, 14, 26, 224),
        Fixed::ZERO,
    );
    let dash_pct = game.hud.dash_ready_pct.clamp(0, 100);
    let d_fill = (w_i * dash_pct / 100).clamp(0, w_i);
    if d_fill > 0 {
        let d_col = if sim.dash.timer > Fixed::ZERO || sim.dash.just_window > Fixed::ZERO {
            Color::rgba(255, 248, 190, 248)
        } else if dash_pct >= 100 {
            Color::rgba(252, 206, 82, 228)
        } else {
            Color::rgba(212, 148, 52, 198)
        };
        p.fill(
            Rect::new(f(x_i), f(dy), f(d_fill), f(dash_h)),
            d_col,
            Fixed::ZERO,
        );
    }

    // 5. Dynamic 5×5 jewel micro status pips centered 3px above the bar (zero clutter when idle).
    // `(body_color, highlight_color, motif)`: 0=plus, 1=chevron, 2=bolt, 3=alert, 4=diamond.
    let mut pips = [(Color::rgba(0, 0, 0, 0), Color::rgba(0, 0, 0, 0), 0u8); 5];
    let mut n = 0usize;
    let mut push_pip = |col: Color, hi: Color, motif: u8| {
        if n < pips.len() {
            pips[n] = (col, hi, motif);
            n += 1;
        }
    };

    if sim.active.root_mode_timer > Fixed::ZERO {
        push_pip(Color::rgb(255, 212, 82), Color::rgb(255, 250, 212), 0);
    } else if sim.active.rollback_shield_timer > Fixed::ZERO
        || player.invuln > Fixed::from_ratio(25, 100)
    {
        push_pip(Color::rgb(92, 238, 255), Color::rgb(232, 254, 255), 0);
    }

    if game.hud.mobility != Mobility::Ground || game.hud.resign_tenths > 0 {
        if (1..=15).contains(&game.hud.flight_tenths) {
            let col = if blink_fast {
                Color::rgb(255, 78, 92)
            } else {
                Color::rgb(255, 186, 72)
            };
            push_pip(col, Color::rgb(255, 242, 214), 1);
        } else {
            push_pip(Color::rgb(172, 148, 255), Color::rgb(238, 230, 255), 1);
        }
    }

    let sb = game.hud.surface_buffs;
    if (sb & (SURFACE_BUFF_COFFEE | SURFACE_BUFF_AMERICANO)) != 0 {
        push_pip(Color::rgb(255, 198, 66), Color::rgb(255, 248, 204), 2);
    }
    if (sb & SURFACE_BUFF_CRYO) != 0 {
        push_pip(Color::rgb(112, 228, 255), Color::rgb(236, 254, 255), 4);
    }
    if (sb & SURFACE_BUFF_STEAM) != 0 {
        push_pip(Color::rgb(110, 244, 192), Color::rgb(228, 255, 244), 4);
    }

    if game.hud.lock_pct > 0 {
        let col = if blink_fast {
            Color::rgb(255, 92, 62)
        } else {
            Color::rgb(224, 58, 48)
        };
        push_pip(col, Color::rgb(255, 230, 178), 3);
    }

    if game.hud.boss_in_cool_zone {
        push_pip(Color::rgb(92, 234, 255), Color::rgb(232, 252, 255), 4);
    } else if game.hud.boss_heat_pct >= 55 {
        let col = if game.hud.boss_heat_pct >= 85 && blink_fast {
            Color::rgb(255, 68, 76)
        } else {
            Color::rgb(255, 138, 52)
        };
        push_pip(col, Color::rgb(255, 236, 152), 2);
    }

    if game.hud.debt_pct >= 70 || game.hud.collector_eta.is_some() {
        let urgent = game.hud.debt_pct >= 100 || game.hud.collector_eta.is_some();
        let col = if urgent && blink_fast {
            Color::rgb(255, 64, 108)
        } else {
            Color::rgb(232, 86, 196)
        };
        push_pip(col, Color::rgb(255, 218, 244), 3);
    }

    if n > 0 {
        let pip_sz = if compact { 6 } else { 7 };
        let pip_gap = 2;
        let total_w = n as i32 * pip_sz + (n as i32 - 1) * pip_gap;
        let mut px = x_i + (w_i - total_w) / 2;
        let py = (y_i - 1 - 2 - pip_sz).max(view.y.to_int() + area.top + 2);
        let outline = Color::rgba(10, 8, 22, 240);
        let core = pip_sz - 2;
        let mid = pip_sz / 2;
        for &(col, hi, motif) in &pips[..n] {
            p.fill(
                Rect::new(f(px), f(py), f(pip_sz), f(pip_sz)),
                outline,
                Fixed::ZERO,
            );
            // Crisp dark-tinted recessed jewel bed so each micro-glyph pops over bright floors.
            p.fill(
                Rect::new(f(px + 1), f(py + 1), f(core), f(core)),
                Color { a: 72, ..col },
                Fixed::ZERO,
            );
            match motif {
                0 => {
                    // `+` shield/invuln cross
                    p.fill(
                        Rect::new(f(px + mid - 1), f(py + 1), f(2), f(core)),
                        col,
                        Fixed::ZERO,
                    );
                    p.fill(
                        Rect::new(f(px + 1), f(py + mid - 1), f(core), f(2)),
                        col,
                        Fixed::ZERO,
                    );
                    p.fill(
                        Rect::new(f(px + mid - 1), f(py + mid - 1), f(2), f(1)),
                        hi,
                        Fixed::ZERO,
                    );
                }
                1 => {
                    // `^` flight/hover wing chevron
                    p.fill(
                        Rect::new(f(px + mid - 1), f(py + 1), f(2), f(1)),
                        hi,
                        Fixed::ZERO,
                    );
                    p.fill(
                        Rect::new(f(px + 1), f(py + 2), f(core), f(2)),
                        col,
                        Fixed::ZERO,
                    );
                    p.fill(
                        Rect::new(f(px + 1), f(py + core), f(1), f(1)),
                        col,
                        Fixed::ZERO,
                    );
                    p.fill(
                        Rect::new(f(px + core), f(py + core), f(1), f(1)),
                        col,
                        Fixed::ZERO,
                    );
                }
                2 => {
                    // Speed / heat spark bolt
                    p.fill(
                        Rect::new(f(px + 2), f(py + 1), f(core - 1), f(1)),
                        hi,
                        Fixed::ZERO,
                    );
                    p.fill(
                        Rect::new(f(px + 1), f(py + 2), f(core), f(2)),
                        col,
                        Fixed::ZERO,
                    );
                    p.fill(
                        Rect::new(f(px + 1), f(py + core), f(core - 1), f(1)),
                        col,
                        Fixed::ZERO,
                    );
                }
                3 => {
                    // Warning / lock / debt alert badge (`!`)
                    p.fill(
                        Rect::new(f(px + 1), f(py + 1), f(core), f(core)),
                        col,
                        Fixed::ZERO,
                    );
                    p.fill(
                        Rect::new(f(px + mid - 1), f(py + 1), f(2), f(2)),
                        hi,
                        Fixed::ZERO,
                    );
                    p.fill(
                        Rect::new(f(px + mid - 1), f(py + core), f(2), f(1)),
                        hi,
                        Fixed::ZERO,
                    );
                }
                _ => {
                    // Crystal / mist diamond
                    p.fill(
                        Rect::new(f(px + mid - 1), f(py + 1), f(2), f(core)),
                        col,
                        Fixed::ZERO,
                    );
                    p.fill(
                        Rect::new(f(px + 1), f(py + mid - 1), f(core), f(2)),
                        col,
                        Fixed::ZERO,
                    );
                    p.fill(
                        Rect::new(f(px + mid - 1), f(py + 1), f(2), f(1)),
                        hi,
                        Fixed::ZERO,
                    );
                }
            }
            px += pip_sz + pip_gap;
        }
    }
}

/// Luminous borderless 2px voxel-grid pixel sparks & micro-streaks (replacing
/// giant black-outlined starburst stickers that clashed over actor feet/shadows!).
fn sparks(p: &mut ArenaPainter<'_, '_>, cam: Camera, view: Rect, fx: &crate::view::arena::Fx) {
    let friendly_alpha = crate::settings::friendly_vfx_alpha_u8();
    for (pos, t, color, friendly) in fx.sparks() {
        let lift = fixed(10.0) + (Fixed::ONE - t) * fixed(12.0);
        let base = [pos.x, lift, pos.y];
        if p.occluded(base) {
            continue;
        }
        let Some(center) = project(cam, view, base) else {
            continue;
        };
        if !on_screen(view, center) {
            continue;
        }
        let opa = (t * Fixed::from_int(245)).to_int().clamp(24, 245) as u8;
        let px = center.x.to_int() & !1;
        let py = center.y.to_int() & !1;
        let scale = if friendly { friendly_alpha } else { 255 };
        p.with_alpha_scale(scale, |p| {
            p.with_world_depth(cam, base, Fixed::from_int(-3), |p| {
                // Soft translucent colored bloom halo while spark is fresh.
                if t > Fixed::from_ratio(45, 100) {
                    let ha = (u16::from(opa) * 34 / 100) as u8;
                    p.fill(
                        Rect::new(
                            Fixed::from_int(px - 2),
                            Fixed::from_int(py - 2),
                            Fixed::from_int(6),
                            Fixed::from_int(6),
                        ),
                        Color { a: ha, ..color },
                        Fixed::ZERO,
                    );
                }
                // Crisp saturated 4x2 or 2x2 spark body + blazing white-tinted 2x2 core.
                let core = Color::rgba(
                    ((u16::from(color.r) + 255) / 2) as u8,
                    ((u16::from(color.g) + 252) / 2) as u8,
                    ((u16::from(color.b) + 236) / 2) as u8,
                    opa,
                );
                p.fill(
                    Rect::new(
                        Fixed::from_int(px - 2),
                        Fixed::from_int(py),
                        Fixed::from_int(4),
                        Fixed::from_int(2),
                    ),
                    Color {
                        a: (u16::from(opa) * 72 / 100) as u8,
                        ..color
                    },
                    Fixed::ZERO,
                );
                p.fill(
                    Rect::new(
                        Fixed::from_int(px),
                        Fixed::from_int(py),
                        Fixed::from_int(2),
                        Fixed::from_int(2),
                    ),
                    core,
                    Fixed::ZERO,
                );
            });
        });
    }
}

/// Select the load-time elemental explosion palette bank from the blast color.
fn explosion_palette_for(color: Color) -> crate::materials::FxPalette {
    use crate::materials::FxPalette;
    if color.r > 165 && color.b > 165 {
        FxPalette::Void
    } else if color.b > color.r && color.g > 205 {
        FxPalette::Cryo
    } else if color.b > color.r {
        FxPalette::Electric
    } else {
        FxPalette::Fire
    }
}

/// Ground-plane shockwave rings & blast ground flashes painted strictly BELOW
/// the 3D `StackViewport` actors.
fn rings_ground(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &crate::sim::Sim,
    fx: &crate::view::arena::Fx,
) {
    let friendly_alpha = crate::settings::friendly_vfx_alpha_u8();
    let squash = Fixed::sin_deg(cam.pitch_deg).max(Fixed::from_ratio(34, 100));
    for (pos, radius, t, color, kind, friendly) in fx.rings() {
        let base = [pos.x, Fixed::ZERO, pos.y];
        if p.occluded(base) {
            continue;
        }
        let Some(center) = project(cam, view, base) else {
            continue;
        };
        if !on_screen(view, center) {
            continue;
        }
        let rp = radius_px(cam, view, base, radius);
        let grow = Fixed::ONE + (Fixed::ONE - t) * Fixed::from_ratio(3, 10);
        let alpha = (t * 220).to_int().clamp(0, 255) as u8;
        let scale = if friendly { friendly_alpha } else { 255 };
        p.with_alpha_scale(scale, |p| {
            if kind == 2 {
                // 退退退: three perspective-squashed shouted waves plus outward push chevrons.
                let w = rp * grow;
                let wy = w * squash;
                for i in 0..3i32 {
                    let f = Fixed::ONE - Fixed::from_int(i) * Fixed::from_ratio(26, 100);
                    p.soft_ring_ellipse(
                        center,
                        w * f,
                        wy * f,
                        Color { a: alpha, ..color },
                        Fixed::from_int(6 - 2 * i) * t + Fixed::ONE,
                    );
                }
                for i in 0..8i32 {
                    let ang = Fixed::from_int(i * 45);
                    let (sn, cs) = (Fixed::sin_deg(ang), Fixed::cos_deg(ang));
                    let tip = Point::new(center.x + cs * w, center.y + sn * wy);
                    let b1 = Point::new(
                        center.x + cs * w * Fixed::from_ratio(8, 10)
                            - sn * w * Fixed::from_ratio(1, 10),
                        center.y
                            + sn * wy * Fixed::from_ratio(8, 10)
                            + cs * wy * Fixed::from_ratio(1, 10),
                    );
                    let b2 = Point::new(
                        center.x
                            + cs * w * Fixed::from_ratio(8, 10)
                            + sn * w * Fixed::from_ratio(1, 10),
                        center.y + sn * wy * Fixed::from_ratio(8, 10)
                            - cs * wy * Fixed::from_ratio(1, 10),
                    );
                    p.line(
                        b1,
                        tip,
                        Color {
                            a: alpha,
                            ..Color::rgb(255, 240, 230)
                        },
                        Fixed::from_int(2),
                    );
                    p.line(
                        tip,
                        b2,
                        Color {
                            a: alpha,
                            ..Color::rgb(255, 240, 230)
                        },
                        Fixed::from_int(2),
                    );
                }
                return;
            }
            if kind == 3 {
                // 破鼎: perspective-squashed crack star + double shockwave under the flying shards.
                let w = rp * grow;
                let wy = w * squash;
                p.soft_ring_ellipse(
                    center,
                    w,
                    wy,
                    Color { a: alpha, ..color },
                    Fixed::from_int(5) * t + Fixed::ONE,
                );
                p.soft_ring_ellipse(
                    center,
                    w * Fixed::from_ratio(6, 10),
                    wy * Fixed::from_ratio(6, 10),
                    Color {
                        a: alpha / 2,
                        ..color
                    },
                    Fixed::from_int(3) * t + Fixed::ONE,
                );
                for i in 0..6i32 {
                    let ang = Fixed::from_int(i * 60 + 15);
                    let (sn, cs) = (Fixed::sin_deg(ang), Fixed::cos_deg(ang));
                    p.line(
                        Point::new(
                            center.x + cs * w * Fixed::from_ratio(2, 10),
                            center.y + sn * wy * Fixed::from_ratio(2, 10),
                        ),
                        Point::new(
                            center.x + cs * w * Fixed::from_ratio(9, 10),
                            center.y + sn * wy * Fixed::from_ratio(9, 10),
                        ),
                        Color {
                            a: alpha,
                            ..Color::rgb(255, 240, 200)
                        },
                        Fixed::ONE,
                    );
                }
                // The cauldron itself, cracking apart at the centre of the blast.
                let k = w * Fixed::from_ratio(22, 100) * t;
                let bronze = Color {
                    a: alpha,
                    ..Color::rgb(220, 180, 120)
                };
                p.quad(
                    [
                        Point::new(center.x - k, center.y - k * Fixed::from_ratio(6, 10)),
                        Point::new(center.x + k, center.y - k * Fixed::from_ratio(6, 10)),
                        Point::new(
                            center.x + k * Fixed::from_ratio(7, 10),
                            center.y + k * Fixed::from_ratio(6, 10),
                        ),
                        Point::new(
                            center.x - k * Fixed::from_ratio(7, 10),
                            center.y + k * Fixed::from_ratio(6, 10),
                        ),
                    ],
                    bronze,
                );
                p.line(
                    Point::new(center.x - k, center.y - k * Fixed::from_ratio(6, 10)),
                    Point::new(center.x + k, center.y - k * Fixed::from_ratio(6, 10)),
                    Color {
                        a: alpha,
                        ..Color::rgb(255, 240, 200)
                    },
                    Fixed::from_int(2),
                );
                for e in [-1i32, 1] {
                    p.ring(
                        Point::new(
                            center.x + Fixed::from_int(e) * k * Fixed::from_ratio(8, 10),
                            center.y - k * Fixed::from_ratio(9, 10),
                        ),
                        k * Fixed::from_ratio(3, 10),
                        bronze,
                        Fixed::ONE,
                    );
                }
                for l in [-1i32, 0, 1] {
                    let lx = center.x + Fixed::from_int(l) * k * Fixed::from_ratio(5, 10);
                    p.line(
                        Point::new(lx, center.y + k * Fixed::from_ratio(6, 10)),
                        Point::new(lx, center.y + k),
                        bronze,
                        Fixed::from_int(2),
                    );
                }
                p.line(
                    Point::new(
                        center.x - k * Fixed::from_ratio(3, 10),
                        center.y - k * Fixed::from_ratio(4, 10),
                    ),
                    Point::new(
                        center.x + k * Fixed::from_ratio(2, 10),
                        center.y + k * Fixed::from_ratio(3, 10),
                    ),
                    Color {
                        a: alpha,
                        ..Color::rgb(90, 70, 50)
                    },
                    Fixed::ONE,
                );
                return;
            }
            if kind == 4 {
                // 匹配失败: dashed box, strike-through and a red cross.
                let w = rp * grow;
                let h = w * Fixed::from_ratio(7, 10);
                let area = Rect::new(center.x - w, center.y - h, w * 2, h * 2);
                for e in 0..4i32 {
                    let (a, b) = match e {
                        0 => (
                            Point::new(area.x, area.y),
                            Point::new(area.x + area.w, area.y),
                        ),
                        1 => (
                            Point::new(area.x, area.y + area.h),
                            Point::new(area.x + area.w, area.y + area.h),
                        ),
                        2 => (
                            Point::new(area.x, area.y),
                            Point::new(area.x, area.y + area.h),
                        ),
                        _ => (
                            Point::new(area.x + area.w, area.y),
                            Point::new(area.x + area.w, area.y + area.h),
                        ),
                    };
                    let m = Point::new((a.x + b.x) / 2, (a.y + b.y) / 2);
                    let q1 = Point::new((a.x + m.x) / 2, (a.y + m.y) / 2);
                    let q2 = Point::new((m.x + b.x) / 2, (m.y + b.y) / 2);
                    p.line(
                        a,
                        q1,
                        Color { a: alpha, ..color },
                        Fixed::from_int(2) * t + Fixed::ONE,
                    );
                    p.line(
                        q2,
                        b,
                        Color { a: alpha, ..color },
                        Fixed::from_int(2) * t + Fixed::ONE,
                    );
                }
                p.line(
                    Point::new(area.x, area.y + area.h),
                    Point::new(area.x + area.w, area.y),
                    Color { a: alpha, ..color },
                    Fixed::ONE,
                );
                let xw = w * Fixed::from_ratio(4, 10);
                p.line(
                    Point::new(center.x - xw, center.y - xw),
                    Point::new(center.x + xw, center.y + xw),
                    Color {
                        a: alpha,
                        ..Color::rgb(255, 90, 90)
                    },
                    Fixed::from_int(2),
                );
                p.line(
                    Point::new(center.x - xw, center.y + xw),
                    Point::new(center.x + xw, center.y - xw),
                    Color {
                        a: alpha,
                        ..Color::rgb(255, 90, 90)
                    },
                    Fixed::from_int(2),
                );
                return;
            }
            if kind == 1 {
                // Screen fault: an expanding frame, scanlines and RGB-split edges.
                let w = rp * grow;
                let h = w * Fixed::from_ratio(7, 10);
                let area = Rect::new(center.x - w, center.y - h, w * 2, h * 2);
                p.border(
                    area,
                    Color { a: alpha, ..color },
                    Fixed::from_int(3) * t + Fixed::ONE,
                    Fixed::ZERO,
                );
                for i in 1..=3i32 {
                    let y = area.y + area.h * Fixed::from_int(i) / 4;
                    p.line(
                        Point::new(area.x, y),
                        Point::new(area.x + area.w, y),
                        Color {
                            a: alpha / 2,
                            ..Color::rgb(220, 240, 255)
                        },
                        Fixed::ONE,
                    );
                }
                p.fill(
                    Rect::new(
                        area.x - Fixed::from_int(3),
                        area.y,
                        Fixed::from_int(3),
                        area.h,
                    ),
                    Color {
                        a: alpha / 2,
                        ..Color::rgb(255, 80, 80)
                    },
                    Fixed::ZERO,
                );
                p.fill(
                    Rect::new(area.x + area.w, area.y, Fixed::from_int(3), area.h),
                    Color {
                        a: alpha / 2,
                        ..Color::rgb(80, 255, 255)
                    },
                    Fixed::ZERO,
                );
                return;
            }
            if kind == 5 {
                // World-locked Bayer-dithered theme-colored shockwave (transformations, boss intro, Just Dodge).
                arena_sigils::paint_shock_band(
                    p,
                    cam,
                    view,
                    sim,
                    pos.x,
                    pos.y,
                    radius * grow,
                    color,
                    t,
                );
                return;
            }
            if kind == 6 {
                // Ground-plane world-locked shockwave band under the 16-frame 64x64 rising explosion
                // (real floor flash lighting lives in `optics.rs` instead of a flat translucent ellipse!).
                let progress = Fixed::ONE - t;
                let blast_r =
                    radius * (Fixed::from_ratio(45, 100) + progress * Fixed::from_ratio(82, 100));
                arena_sigils::paint_shock_band(p, cam, view, sim, pos.x, pos.y, blast_r, color, t);
                return;
            }
            if kind == 7 {
                // ShieldBroken: expanding cyan diamond shock ring with dark ink backing & corner glint pips.
                let w = rp * grow;
                let wy = w * squash;
                let pts = [
                    Point::new(center.x, center.y - wy),
                    Point::new(center.x + w, center.y),
                    Point::new(center.x, center.y + wy),
                    Point::new(center.x - w, center.y),
                ];
                let ink = Color::rgba(12, 18, 34, (u16::from(alpha) * 86 / 100) as u8);
                let rim = Color { a: alpha, ..color };
                let hi = Color::rgba(220, 252, 255, alpha);
                for i in 0..4 {
                    let a = pts[i];
                    let b = pts[(i + 1) % 4];
                    p.line(a, b, ink, Fixed::from_int(5));
                    p.line(a, b, rim, Fixed::from_int(2));
                }
                let iw = w * Fixed::from_ratio(66, 100);
                let iwy = wy * Fixed::from_ratio(66, 100);
                let inner = [
                    Point::new(center.x, center.y - iwy),
                    Point::new(center.x + iw, center.y),
                    Point::new(center.x, center.y + iwy),
                    Point::new(center.x - iw, center.y),
                ];
                for i in 0..4 {
                    p.line(inner[i], inner[(i + 1) % 4], hi, Fixed::ONE);
                }
                for pt in pts {
                    let px = (pt.x.to_int() & !1) - 2;
                    let py = (pt.y.to_int() & !1) - 2;
                    p.fill(
                        Rect::new(
                            Fixed::from_int(px),
                            Fixed::from_int(py),
                            Fixed::from_int(4),
                            Fixed::from_int(4),
                        ),
                        hi,
                        Fixed::ZERO,
                    );
                }
                return;
            }
            if kind == 8 {
                // BlackHoleBurst: violet-black implosion vortex ring collapsing inward with bright core flash.
                let implode = Fixed::from_ratio(35, 100) + t * Fixed::from_ratio(90, 100);
                let w = rp * implode;
                let wy = w * squash;
                let dark = Color::rgba(20, 8, 36, (u16::from(alpha) * 92 / 100) as u8);
                let rim = Color { a: alpha, ..color };
                let core_hi = Color::rgba(232, 186, 255, alpha);
                p.ellipse(
                    center,
                    w * Fixed::from_ratio(55, 100),
                    wy * Fixed::from_ratio(55, 100),
                    dark,
                );
                p.pixel_ring_ellipse(
                    center,
                    w + Fixed::from_int(2),
                    wy + Fixed::from_int(2),
                    dark,
                    Fixed::from_int(4),
                );
                p.pixel_ring_ellipse(center, w, wy, rim, Fixed::from_int(2));
                for i in 0..4i32 {
                    let ang = Fixed::from_int(i * 90 + ((Fixed::ONE - t) * 180).to_int());
                    let (sn, cs) = (Fixed::sin_deg(ang), Fixed::cos_deg(ang));
                    let outer_pt = Point::new(center.x + cs * w, center.y + sn * wy);
                    let mid_pt = Point::new(
                        center.x + cs * w * Fixed::from_ratio(42, 100),
                        center.y + sn * wy * Fixed::from_ratio(42, 100),
                    );
                    p.line(outer_pt, mid_pt, core_hi, Fixed::from_int(2));
                }
                return;
            }
            // Kind 0: World-locked pixel shockwave band for large waves (`>= 40u`), crisp impact burst for small hits.
            if radius >= fixed(40.0) {
                arena_sigils::paint_shock_band(
                    p,
                    cam,
                    view,
                    sim,
                    pos.x,
                    pos.y,
                    radius * grow,
                    color,
                    t,
                );
                return;
            }
            let blast_r = rp * grow;
            p.pixel_ring_ellipse(
                center,
                blast_r + Fixed::from_int(2),
                blast_r * squash + Fixed::from_int(2),
                Color::rgba(20, 10, 26, (u16::from(alpha) * 72 / 100) as u8),
                Fixed::from_int(4),
            );
            p.pixel_ring_ellipse(
                center,
                blast_r,
                blast_r * squash,
                Color { a: alpha, ..color },
                Fixed::from_int(2),
            );
            if radius < fixed(30.0) && t > Fixed::from_ratio(48, 100) {
                let f = ((Fixed::ONE - t) * Fixed::from_int(6))
                    .to_int()
                    .clamp(0, (crate::materials::FX_IMPACT_FRAMES - 1) as i32)
                    as usize;
                let sz = (((rp * Fixed::from_ratio(160, 100)).to_int() + 1) & !1).clamp(14, 38);
                let sx = (center.x.to_int() & !1) - sz / 2;
                let sy = (center.y.to_int() & !1) - sz / 2;
                let cyan = color.b > color.r;
                crate::materials::with_impact_fx(cyan, f, |tex| {
                    p.blit(
                        Rect::new(
                            Fixed::from_int(sx),
                            Fixed::from_int(sy),
                            Fixed::from_int(sz),
                            Fixed::from_int(sz),
                        ),
                        tex,
                    );
                });
            }
        });
    }
}

/// Airborne volumetric 16-frame `64×64` temporal-coherent pixel explosions (`kind == 6`),
/// lifting smoothly along world `+Y` with continuous ease-out expansion, elemental palettes
/// (Fire / Cryo / Electric / Void), smooth tail alpha dissolve, and secondary eruption lobes!
fn rings_airborne(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    fx: &crate::view::arena::Fx,
) {
    use crate::materials::{FX_EXPLOSION_FRAMES, with_explosion_fx};
    let friendly_alpha = crate::settings::friendly_vfx_alpha_u8();

    for (pos, radius, t, color, kind, friendly) in fx.rings() {
        if kind != 6 {
            continue;
        }
        let progress = (Fixed::ONE - t).clamp(Fixed::ZERO, Fixed::ONE);
        let inv = Fixed::ONE - progress;
        let ease_out = Fixed::ONE - inv * inv;
        let y_lift = fixed(4.0) + ease_out * fixed(16.0);
        let base = [pos.x, y_lift, pos.y];
        if p.occluded(base) {
            continue;
        }
        let Some(center) = project(cam, view, base) else {
            continue;
        };
        if !on_screen(view, center) {
            continue;
        }
        let rp = radius_px(cam, view, base, radius);
        let frame = (progress * Fixed::from_int(FX_EXPLOSION_FRAMES as i32))
            .to_int()
            .clamp(0, (FX_EXPLOSION_FRAMES - 1) as i32) as usize;
        let palette = explosion_palette_for(color);

        // Smooth continuous 60/120Hz scale expansion across the 16 frames (zero stepping!)
        let grow = Fixed::from_ratio(86, 100) + ease_out * Fixed::from_ratio(28, 100);
        let sz = (((rp * Fixed::from_ratio(215, 100) * grow).to_int() + 1) & !1).clamp(44, 180);
        let sx = (center.x.to_int() & !1) - sz / 2;
        let sy = (center.y.to_int() & !1) - sz / 2;

        // Smooth continuous alpha dissolve across the final 28% of lifetime so smoke never pops out!
        let opa = if t < Fixed::from_ratio(28, 100) {
            (t * Fixed::from_int(255) / Fixed::from_ratio(28, 100))
                .to_int()
                .clamp(0, 255) as u8
        } else {
            255
        };

        // Large blasts (`radius >= 55`) layer a tight secondary rising lobe during the fiery
        // eruption (`F2..=F6`), smoothly fading out across F5..F6 so it never snaps off!
        let scale = if friendly { friendly_alpha } else { 255 };
        p.with_alpha_scale(scale, |p| {
            p.with_world_depth(cam, base, -radius * Fixed::from_ratio(45, 100), |p| {
                if radius >= fixed(55.0) && (2..=6).contains(&frame) {
                    let h = (pos.x.to_int().unsigned_abs().wrapping_mul(2654435761))
                        ^ (pos.y.to_int().unsigned_abs().wrapping_mul(1597334677));
                    let dir_x = if (h & 1) == 0 { 1 } else { -1 };
                    let off_w = radius * Fixed::from_ratio(18, 100);
                    if let Some(sub_c) = project(
                        cam,
                        view,
                        [
                            pos.x + off_w * Fixed::from_int(dir_x),
                            y_lift + fixed(6.0),
                            pos.y - off_w * Fixed::from_ratio(38, 100),
                        ],
                    ) {
                        let sub_sz = ((sz * 56 / 100) & !1).clamp(28, 104);
                        let sub_x = (sub_c.x.to_int() & !1) - sub_sz / 2;
                        let sub_y = (sub_c.y.to_int() & !1) - sub_sz / 2;
                        let sub_opa = match frame {
                            5 => 185,
                            6 => 110,
                            _ => 245,
                        };
                        with_explosion_fx(palette, frame - 2, |tex| {
                            p.blit_alpha(
                                Rect::new(
                                    Fixed::from_int(sub_x),
                                    Fixed::from_int(sub_y),
                                    Fixed::from_int(sub_sz),
                                    Fixed::from_int(sub_sz),
                                ),
                                tex,
                                sub_opa,
                            );
                        });
                    }
                }

                with_explosion_fx(palette, frame, |tex| {
                    p.blit_alpha(
                        Rect::new(
                            Fixed::from_int(sx),
                            Fixed::from_int(sy),
                            Fixed::from_int(sz),
                            Fixed::from_int(sz),
                        ),
                        tex,
                        opa,
                    );
                });
            });
        });
    }
}

fn chains(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    fx: &crate::view::arena::Fx,
    clock_ms: u64,
) {
    let friendly_alpha = crate::settings::friendly_vfx_alpha_u8();
    let jitter_tick = (clock_ms / 24) as u32;
    for (ci, (a_pt, b_pt, life, friendly)) in fx.chains().enumerate() {
        let wa = [a_pt.x, fixed(8.0), a_pt.y];
        let wb = [b_pt.x, fixed(8.0), b_pt.y];
        let Some((a, b)) = super::camera::project_segment(cam, view, wa, wb) else {
            continue;
        };
        let t = (life * 5).clamp(Fixed::ZERO, Fixed::ONE);
        let alpha = (t * 255).to_int().clamp(0, 255) as u8;
        let outer = Color::rgba(42, 134, 255, (u16::from(alpha) * 44 / 100) as u8);
        let mid = Color::rgba(116, 232, 255, (u16::from(alpha) * 86 / 100) as u8);
        let core = Color::rgba(248, 254, 255, alpha);

        // Time-jittered 6-point jagged plasma bolt with asymmetric bends.
        let dx = b.x - a.x;
        let dy = b.y - a.y;
        let seed = jitter_tick
            .wrapping_mul(374_761_393)
            .wrapping_add((ci as u32).wrapping_mul(668_265_263))
            ^ (a.x.to_int().unsigned_abs().wrapping_mul(73));
        let mut pts = [a; 6];
        pts[5] = b;
        for k in 1..5i32 {
            let f = Fixed::from_int(k) / 5;
            let h = seed.wrapping_add((k as u32).wrapping_mul(2_246_822_519));
            let h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
            let mag = 6 + ((h >> 16) % 10) as i32;
            let sign = if ((k as u32) ^ (h >> 24)) & 1 == 0 {
                1
            } else {
                -1
            };
            let off = Fixed::from_ratio(mag * sign, 100);
            pts[k as usize] = Point::new(a.x + dx * f + dy * off, a.y + dy * f - dx * off);
        }
        let scale = if friendly { friendly_alpha } else { 255 };
        p.with_alpha_scale(scale, |p| {
            p.with_segment_depth(cam, view, wa, wb, Fixed::from_int(-6), |p| {
                // Four-layer crackling electric discharge: dark contrast backing -> cobalt aura -> cyan -> white core!
                let dark_bolt = Color::rgba(12, 18, 42, (u16::from(alpha) * 78 / 100) as u8);
                for i in 0..5 {
                    p.line(pts[i], pts[i + 1], dark_bolt, Fixed::from_int(8));
                }
                for i in 0..5 {
                    p.line(pts[i], pts[i + 1], outer, Fixed::from_int(6));
                }
                for i in 0..5 {
                    p.line(pts[i], pts[i + 1], mid, Fixed::from_int(3));
                }
                for i in 0..5 {
                    p.line(pts[i], pts[i + 1], core, Fixed::ONE);
                }
                // Two crackling forked side tendrils shooting off mid-bolt nodes!
                for &(node_idx, fork_sign) in &[(2usize, 1i32), (3usize, -1i32)] {
                    let root = pts[node_idx];
                    let tip = Point::new(
                        root.x
                            + dx * Fixed::from_ratio(16, 100)
                            + dy * Fixed::from_ratio(18 * fork_sign, 100),
                        root.y + dy * Fixed::from_ratio(16, 100)
                            - dx * Fixed::from_ratio(18 * fork_sign, 100),
                    );
                    let elbow = Point::new(
                        (root.x + tip.x) / 2 + dy * Fixed::from_ratio(7 * fork_sign, 100),
                        (root.y + tip.y) / 2 - dx * Fixed::from_ratio(7 * fork_sign, 100),
                    );
                    p.line(root, elbow, mid, Fixed::from_int(2));
                    p.line(elbow, tip, outer, Fixed::from_int(2));
                    p.line(root, elbow, core, Fixed::ONE);
                }
                // Animated cyan impact burst at both endpoints!
                let f_idx = ((Fixed::ONE - t)
                    * Fixed::from_int(crate::materials::FX_IMPACT_FRAMES as i32))
                .to_int()
                .clamp(0, (crate::materials::FX_IMPACT_FRAMES - 1) as i32)
                    as usize;
                for end in [a, b] {
                    let sz = 20i32;
                    let ex = (end.x.to_int() & !1) - sz / 2;
                    let ey = (end.y.to_int() & !1) - sz / 2;
                    crate::materials::with_impact_fx(true, f_idx, |tex| {
                        p.blit(
                            Rect::new(
                                Fixed::from_int(ex),
                                Fixed::from_int(ey),
                                Fixed::from_int(sz),
                                Fixed::from_int(sz),
                            ),
                            tex,
                        );
                    });
                }
            });
        });
    }
}

fn numbers(p: &mut ArenaPainter<'_, '_>, cam: Camera, view: Rect, game: &Game, font: &Font) {
    for number in game.fx.numbers() {
        let t = number.life / number.total;
        let enemy = number
            .target
            .and_then(|uid| game.sim.enemies.iter().find(|e| e.uid == uid && e.alive));
        let (x, z, radius) =
            enemy.map_or((number.x, number.y, fixed(14.0)), |e| (e.x, e.y, e.radius));
        let base = [x, fixed(26.0), z];
        if !number.player_hit && p.occluded(base) {
            continue;
        }
        let Some(center) = project(cam, view, base) else {
            continue;
        };
        if !on_screen(view, center) {
            continue;
        }
        let alpha = (t * 255).to_int().clamp(0, 255) as u8;
        let color = if number.player_hit {
            if number.shield_only {
                Color::rgb(88, 236, 255)
            } else {
                Color::rgb(255, 68, 82)
            }
        } else if number.heal {
            Color::rgb(150, 235, 160)
        } else if number.crit {
            Color::rgb(255, 210, 90)
        } else {
            Color::rgb(245, 240, 235)
        };
        let mut buf = [0u8; 12];
        let shown_val = if number.player_hit && number.value > 0 {
            -number.value
        } else {
            number.value
        };
        let len = fmt_int(shown_val, &mut buf);
        let text = core::str::from_utf8(&buf[..len]).unwrap_or("0");
        let mut glyphs = [PositionedGlyph::new(GlyphId::new(0), FlowPoint { x: 0, y: 0 }); 8];
        let mut count = 0;
        let mut width = Fixed::ZERO;
        for ch in text.chars() {
            let Some(id) = font.map_char(ch) else {
                continue;
            };
            let advance = font.glyph_advance(id, font.size).unwrap_or(Fixed::ZERO);
            if count == glyphs.len() {
                break;
            }
            glyphs[count] = PositionedGlyph::new(
                id,
                FlowPoint {
                    x: width.to_bits(),
                    y: 0,
                },
            );
            count += 1;
            width += advance;
        }
        if count > 0 {
            let age = Fixed::ONE - t;
            let (px, py) = if number.player_hit {
                // Crisp upward pop centered above the hero so incoming damage
                // never blends with outgoing enemy hit numbers.
                let pop = if age < Fixed::from_ratio(22, 100) {
                    let frac = age / Fixed::from_ratio(22, 100);
                    -fixed(6.0) * (Fixed::ONE - (Fixed::ONE - frac) * (Fixed::ONE - frac))
                } else {
                    -fixed(6.0)
                };
                let cx = (center.x - width * Fixed::HALF)
                    .clamp(
                        view.x + fixed(4.0),
                        (view.x + view.w - width - fixed(4.0)).max(view.x),
                    )
                    .round();
                let cy = (center.y - fixed(14.0) + pop - age * fixed(18.0)).round();
                (cx, cy)
            } else {
                let pop_y = if number.crit && t > Fixed::from_ratio(72, 100) {
                    Fixed::from_int(-3)
                } else {
                    Fixed::ZERO
                };
                // Rise in screen pixels: world height alone collapses at steep
                // pitches. Leave the face and the overhead health bar unobstructed.
                let gap = radius_px(cam, view, base, radius).max(fixed(12.0)) + fixed(8.0);
                let left = center.x - gap - width;
                let right = center.x + gap;
                let x_raw = if right + width + fixed(6.0) <= view.x + view.w {
                    right
                } else {
                    left
                };
                (
                    x_raw.round(),
                    (center.y + pop_y - fixed(10.0) - age * fixed(18.0)).round(),
                )
            };
            if number.player_hit {
                let outline_col = Color::rgba(10, 6, 16, (u16::from(alpha) * 94 / 100) as u8);
                for (ox, oy) in [(-1, 0), (1, 0), (0, -1), (0, 1), (1, 1)] {
                    p.draw(&DrawCommand::GlyphRun {
                        pos: Point::new(px + Fixed::from_int(ox), py + Fixed::from_int(oy)),
                        transform: p.transform(),
                        glyphs: &glyphs[..count],
                        font,
                        color: outline_col,
                        opa: 255,
                    });
                }
            } else {
                let shadow_col = Color::rgba(10, 8, 18, (u16::from(alpha) * 88 / 100) as u8);
                // Crisp 2px pixel drop shadow for instant contrast over bright explosions & lasers!
                p.draw(&DrawCommand::GlyphRun {
                    pos: Point::new(px + Fixed::from_int(2), py + Fixed::from_int(2)),
                    transform: p.transform(),
                    glyphs: &glyphs[..count],
                    font,
                    color: shadow_col,
                    opa: 255,
                });
                p.draw(&DrawCommand::GlyphRun {
                    pos: Point::new(px + Fixed::ONE, py + Fixed::ONE),
                    transform: p.transform(),
                    glyphs: &glyphs[..count],
                    font,
                    color: shadow_col,
                    opa: 255,
                });
            }
            p.draw(&DrawCommand::GlyphRun {
                pos: Point::new(px, py),
                transform: p.transform(),
                glyphs: &glyphs[..count],
                font,
                color: Color { a: alpha, ..color },
                opa: 255,
            });
            // Crisp golden-white pixel star glint on early crit pop frames!
            if number.crit && t > Fixed::from_ratio(72, 100) {
                let gx = (px + width + Fixed::from_int(2)).to_int() & !1;
                let gy = (py - Fixed::from_int(2)).to_int() & !1;
                let glint = Color::rgba(255, 252, 206, alpha);
                p.fill(
                    Rect::new(
                        Fixed::from_int(gx - 2),
                        Fixed::from_int(gy),
                        Fixed::from_int(6),
                        Fixed::from_int(2),
                    ),
                    glint,
                    Fixed::ZERO,
                );
                p.fill(
                    Rect::new(
                        Fixed::from_int(gx),
                        Fixed::from_int(gy - 2),
                        Fixed::from_int(2),
                        Fixed::from_int(6),
                    ),
                    glint,
                    Fixed::ZERO,
                );
            }
        }
    }
}

/// Keycap press-down rebound: the cap squashes, springs back and sheds chips.
fn cap_hits(p: &mut ArenaPainter<'_, '_>, cam: Camera, view: Rect, fx: &crate::view::arena::Fx) {
    for (pos, t) in fx.cap_hits() {
        let base = [pos.x, Fixed::ZERO, pos.y];
        if p.occluded(base) {
            continue;
        }
        let Some(center) = project(cam, view, base) else {
            continue;
        };
        if !on_screen(view, center) {
            continue;
        }
        let k = radius_px(cam, view, base, fixed(6.0));
        let squash = Fixed::from_ratio(4, 10) + t * Fixed::from_ratio(6, 10);
        let alpha = (t * 220).to_int().clamp(0, 255) as u8;
        p.fill(
            Rect::new(center.x - k, center.y - k * squash, k * 2, k * squash * 2),
            Color {
                a: alpha,
                ..Color::rgb(238, 238, 244)
            },
            k * Fixed::from_ratio(3, 10),
        );
        p.line(
            Point::new(center.x - k, center.y - k * squash),
            Point::new(center.x + k, center.y - k * squash),
            Color {
                a: alpha,
                ..Color::rgb(255, 255, 255)
            },
            Fixed::ONE,
        );
    }
}

/// The occasional big Enter key: falls, slams, rings. Pure presentation.
fn enters(p: &mut ArenaPainter<'_, '_>, cam: Camera, view: Rect, fx: &crate::view::arena::Fx) {
    let squash = Fixed::sin_deg(cam.pitch_deg).max(Fixed::from_ratio(34, 100));
    for (pos, t) in fx.enters() {
        let base = [pos.x, Fixed::ZERO, pos.y];
        if p.occluded(base) {
            continue;
        }
        let Some(center) = project(cam, view, base) else {
            continue;
        };
        if !on_screen(view, center) {
            continue;
        }
        let k = radius_px(cam, view, base, fixed(16.0));
        let progress = Fixed::ONE - t;
        let sh = k * (Fixed::from_ratio(3, 10) + progress * Fixed::from_ratio(7, 10));
        p.with_world_depth(cam, base, Fixed::from_int(-2), |p| {
            p.stain(
                center,
                sh,
                sh * squash * Fixed::from_ratio(75, 100),
                Color::rgb(12, 10, 14),
                progress,
                55,
            );
            if t < Fixed::from_ratio(2, 10) {
                let a = (t * 5 * 255).to_int().clamp(0, 255) as u8;
                let ring_r = k * (Fixed::from_int(2) - t * 5);
                p.soft_ring_ellipse(
                    center,
                    ring_r,
                    ring_r * squash,
                    Color::rgba(255, 220, 120, a),
                    Fixed::from_int(4),
                );
            }
        });
        if t < Fixed::from_ratio(2, 10) {
            continue;
        }
        let key_w = [pos.x, t * fixed(180.0), pos.y];
        let Some(obj) = project(cam, view, key_w) else {
            continue;
        };
        let glow = hue_rgb((t * 360).to_int().rem_euclid(360));
        p.with_world_depth(cam, key_w, Fixed::from_int(-12), |p| {
            p.disc(obj, k * Fixed::from_ratio(14, 10), Color { a: 50, ..glow });
            let area = Rect::new(
                obj.x - k * Fixed::from_ratio(12, 10),
                obj.y - k * Fixed::from_ratio(7, 10),
                k * Fixed::from_ratio(24, 10),
                k * Fixed::from_ratio(14, 10),
            );
            p.fill(area, Color::rgb(50, 52, 60), k * Fixed::from_ratio(2, 10));
            let top = Rect::new(
                area.x + k * Fixed::from_ratio(2, 10),
                area.y + k * Fixed::from_ratio(2, 10),
                area.w - k * Fixed::from_ratio(4, 10),
                area.h - k * Fixed::from_ratio(5, 10),
            );
            p.fill(top, Color::rgb(238, 238, 244), k * Fixed::from_ratio(2, 10));
            // enter arrow: down then left
            let cx = top.x + top.w * Fixed::from_ratio(6, 10);
            let cy = top.y + top.h * Fixed::from_ratio(4, 10);
            p.line(
                Point::new(cx, cy - top.h * Fixed::from_ratio(3, 10)),
                Point::new(cx, cy),
                Color::rgb(60, 62, 70),
                Fixed::from_int(2),
            );
            p.line(
                Point::new(cx, cy),
                Point::new(cx - top.w * Fixed::from_ratio(4, 10), cy),
                Color::rgb(60, 62, 70),
                Fixed::from_int(2),
            );
            p.line(
                Point::new(cx - top.w * Fixed::from_ratio(4, 10), cy),
                Point::new(
                    cx - top.w * Fixed::from_ratio(2, 10),
                    cy - top.h * Fixed::from_ratio(2, 10),
                ),
                Color::rgb(60, 62, 70),
                Fixed::from_int(2),
            );
        });
    }
}

/// Pastel RGB from a hue in degrees, Fixed-only.
fn hue_rgb(deg: i32) -> Color {
    let a = Fixed::from_int(deg);
    let ch = |off: i32| {
        let v = Fixed::cos_deg(a + Fixed::from_int(off));
        ((v + Fixed::ONE) * Fixed::from_int(110))
            .to_int()
            .clamp(40, 255) as u8
    };
    Color::rgb(ch(0), ch(120), ch(240))
}

fn flashes(p: &mut ArenaPainter<'_, '_>, view: Rect, fx: &crate::view::arena::Fx) {
    if fx.phase_flash > Fixed::ZERO {
        let a = (fx.phase_flash * 140).to_int().clamp(0, 255) as u8;
        p.fill(view, Color::rgba(255, 240, 255, a), Fixed::ZERO);
    }
    if fx.boom > Fixed::ZERO {
        let a = (fx.boom * 70).to_int().clamp(0, 255) as u8;
        let scale = crate::settings::friendly_vfx_alpha_u8();
        p.with_alpha_scale(scale, |p| {
            p.fill(view, Color::rgba(255, 236, 190, a), Fixed::ZERO);
        });
    }
    if fx.boom_hostile > Fixed::ZERO {
        let a = (fx.boom_hostile * 70).to_int().clamp(0, 255) as u8;
        p.fill(view, Color::rgba(255, 224, 198, a), Fixed::ZERO);
    }
    if fx.hurt > Fixed::ZERO {
        // Punchy arcade crimson edge vignette frame + subtle inner hit tint
        // (keeps the center combat field crystal clear while delivering crisp damage feedback).
        let edge_a = (fx.hurt * 145).to_int().clamp(0, 210) as u8;
        let inner_a = (fx.hurt * 42).to_int().clamp(0, 90) as u8;
        let band = (view.w.min(view.h) * Fixed::from_ratio(5, 100))
            .clamp(Fixed::from_int(14), Fixed::from_int(38));
        let edge_col = Color::rgba(224, 34, 52, edge_a);
        p.fill(view, Color::rgba(200, 32, 42, inner_a), Fixed::ZERO);
        p.fill(
            Rect::new(view.x, view.y, view.w, band),
            edge_col,
            Fixed::ZERO,
        );
        p.fill(
            Rect::new(view.x, view.y + view.h - band, view.w, band),
            edge_col,
            Fixed::ZERO,
        );
        let mid_h = (view.h - band * 2).max(Fixed::ZERO);
        if mid_h > Fixed::ZERO {
            p.fill(
                Rect::new(view.x, view.y + band, band, mid_h),
                edge_col,
                Fixed::ZERO,
            );
            p.fill(
                Rect::new(view.x + view.w - band, view.y + band, band, mid_h),
                edge_col,
                Fixed::ZERO,
            );
        }
    }
    if fx.level > Fixed::ZERO {
        let a = (fx.level * 70).to_int().clamp(0, 255) as u8;
        p.fill(view, Color::rgba(250, 220, 120, a), Fixed::ZERO);
    }
}

fn fmt_int(mut value: i32, buf: &mut [u8; 12]) -> usize {
    let neg = value < 0;
    if neg {
        value = value.saturating_neg();
    }
    let mut tmp = [0u8; 12];
    let mut n = 0;
    if value == 0 {
        tmp[0] = b'0';
        n = 1;
    }
    while value > 0 && n < 12 {
        tmp[n] = b'0' + (value % 10) as u8;
        value /= 10;
        n += 1;
    }
    let mut len = 0;
    if neg {
        buf[0] = b'-';
        len = 1;
    }
    for i in (0..n).rev() {
        buf[len] = tmp[i];
        len += 1;
    }
    len
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::arena::camera::camera;

    fn view() -> Rect {
        Rect::new(
            Fixed::ZERO,
            Fixed::ZERO,
            Fixed::from_int(1280),
            Fixed::from_int(720),
        )
    }

    fn third_person(yaw: i32) -> Camera {
        Camera {
            center: [Fixed::ZERO, Fixed::from_int(60), Fixed::ZERO],
            yaw_deg: Fixed::from_int(yaw),
            pitch_deg: Fixed::from_int(40),
            roll_deg: Fixed::ZERO,
            scale: Fixed::from_int(2),
            focal_distance: Some(Fixed::from_int(400)),
            range: Fixed::from_int(460),
        }
    }

    /// A pickup a fixed distance ahead of the camera, wherever it is turned.
    fn ahead(yaw: i32, reach: i32) -> [Fixed; 3] {
        let (s, c) = (
            Fixed::sin_deg(Fixed::from_int(yaw)),
            Fixed::cos_deg(Fixed::from_int(yaw)),
        );
        [
            s * Fixed::from_int(reach),
            Fixed::ZERO,
            c * Fixed::from_int(reach),
        ]
    }

    #[test]
    fn contract_bearings_follow_yaw_and_keep_their_sign_behind_the_camera() {
        for yaw in [0, 33, 90, 180, 270, 324] {
            let cam = third_person(yaw);
            let [x, _, z] = ahead(yaw, 900);
            assert!(project(cam, view(), [-x, Fixed::ZERO, -z]).is_none());
            let (right, up) = route_bearing(cam, x, z).unwrap();
            let (left, down) = route_bearing(cam, -x, -z).unwrap();
            assert!(right.abs() < fixed(0.02) && left.abs() < fixed(0.02));
            assert!(up < fixed(-0.98) && down > fixed(0.98));
            assert!(route_bearing(cam, Fixed::ZERO, Fixed::ZERO).is_none());
        }
    }

    #[test]
    fn radius_follows_depth_not_heading() {
        let r = fixed(5.0);
        let mut sizes = [Fixed::ZERO; 4];
        for (slot, yaw) in [0, 45, 90, 135].into_iter().enumerate() {
            sizes[slot] = radius_px(third_person(yaw), view(), ahead(yaw, 100), r);
        }
        for size in sizes {
            assert!(
                (size - sizes[0]).abs() <= Fixed::from_ratio(1, 16),
                "a pickup at one depth changed size with the heading: {sizes:?}"
            );
        }
        assert!(sizes[0] > Fixed::from_int(2), "collapsed to a dot");
    }

    #[test]
    fn nearer_pickups_are_larger() {
        let r = fixed(5.0);
        let cam = third_person(30);
        let near = radius_px(cam, view(), ahead(30, 60), r);
        let far = radius_px(cam, view(), ahead(30, 220), r);
        assert!(near > far, "near {near} should exceed far {far}");
    }

    #[test]
    fn top_down_radius_is_the_projected_width() {
        let cam = camera([Fixed::ZERO, Fixed::ZERO, Fixed::ZERO]);
        let base = [Fixed::from_int(120), Fixed::ZERO, Fixed::from_int(-80)];
        let r = fixed(6.0);
        let a = project(cam, view(), base).expect("base on screen");
        let b = project(cam, view(), [base[0] + r, base[1], base[2]]).expect("edge on screen");
        let width = (b.x - a.x).abs();
        assert!((radius_px(cam, view(), base, r) - width).abs() <= Fixed::from_ratio(1, 16));
    }

    #[test]
    fn rear_threat_sectors_filter_front_cone_and_rank_incoming_shots() {
        let mut sim = crate::sim::Sim::new(crate::sim::RunConfig {
            character: crate::data::CharacterId::Intern,
            weapon: crate::data::WeaponId::ALL[0],
            danger: 0,
            seed: 7,
        });
        sim.phase = crate::sim::Phase::Arena;
        let (px, py) = (sim.player.x, sim.player.y);
        let cam = Camera {
            center: [px, Fixed::from_int(60), py],
            yaw_deg: Fixed::ZERO,
            pitch_deg: Fixed::from_int(40),
            roll_deg: Fixed::ZERO,
            scale: Fixed::from_int(2),
            focal_distance: Some(Fixed::from_int(400)),
            range: Fixed::from_int(460),
        };
        sim.enemies.clear();
        sim.projectiles.clear();
        sim.hazards.clear();

        // Enemy directly AHEAD (+Z) within forward cone and visible on screen -> ignored.
        sim.spawn_enemy(
            crate::data::EnemyId::Swarm,
            px,
            py + Fixed::from_int(90),
            false,
        );
        sim.enemies[0].state = crate::sim::AiState::Chase;
        let sectors = collect_rear_sectors(cam, view(), &sim);
        assert!(
            sectors.iter().all(|s| s.level == ThreatLevel::None),
            "on-screen enemy in forward cone must not trigger rear warning: {sectors:?}"
        );

        // Close enemy directly BEHIND (-Z) -> ThreatLevel::Close in bottom sector.
        sim.spawn_enemy(
            crate::data::EnemyId::Swarm,
            px,
            py - Fixed::from_int(100),
            false,
        );
        sim.enemies[1].state = crate::sim::AiState::Chase;
        let sectors = collect_rear_sectors(cam, view(), &sim);
        let max_level = sectors.iter().map(|s| s.level).max().unwrap();
        assert_eq!(max_level, ThreatLevel::Close);

        // Incoming enemy projectile from behind moving toward player (+Z, angle = +PI/2)
        // upgrades the sector to Imminent.
        sim.spawn_enemy_shot(
            px,
            py - Fixed::from_int(120),
            Fixed::from_f32(core::f32::consts::FRAC_PI_2),
            Fixed::from_int(180),
            Fixed::from_int(10),
            ProjStyle::Orb,
        );
        let sectors = collect_rear_sectors(cam, view(), &sim);
        let max_level = sectors.iter().map(|s| s.level).max().unwrap();
        assert_eq!(max_level, ThreatLevel::Imminent);
    }

    #[test]
    fn in_hero_room_matches_current_tower_room_and_always_true_in_classic() {
        let mut sim = crate::sim::Sim::new(crate::sim::RunConfig {
            character: crate::data::CharacterId::Intern,
            weapon: crate::data::WeaponId::ALL[0],
            danger: 0,
            seed: 42,
        });
        assert!(!sim.tower.active);
        assert!(in_hero_room(
            &sim,
            Fixed::from_int(100),
            Fixed::from_int(100)
        ));

        sim.tower.active = true;
        sim.tower.room_count = 2;
        sim.tower.current_room = 0;
        sim.tower.rooms[0] = crate::sim::RoomDef {
            id: 0,
            kind: crate::sim::RoomKind::Atrium,
            x0: 1,
            y0: 1,
            w: 4,
            h: 4,
            discovered: true,
            cleared: true,
            active: true,
            ..Default::default()
        };
        sim.tower.rooms[1] = crate::sim::RoomDef {
            id: 1,
            kind: crate::sim::RoomKind::CombatMeeting,
            x0: 6,
            y0: 1,
            w: 4,
            h: 4,
            discovered: false,
            cleared: false,
            active: true,
            ..Default::default()
        };
        let tile = crate::sim::TOWER_TILE;
        // Room 0 interior -> true.
        assert!(in_hero_room(
            &sim,
            Fixed::from_int(2 * tile + 10),
            Fixed::from_int(2 * tile + 10)
        ));
        // Room 1 interior -> false (stays occluded!).
        assert!(!in_hero_room(
            &sim,
            Fixed::from_int(7 * tile + 10),
            Fixed::from_int(2 * tile + 10)
        ));
    }

    #[test]
    fn hazard_budget_prioritizes_lethal_tiers_over_spores_and_spawns() {
        let mk = |kind: HazardKind, sky: Option<crate::data::SkyKind>, palm: bool| Hazard {
            x: Fixed::from_int(200),
            y: Fixed::from_int(200),
            radius: Fixed::from_int(30),
            delay: Fixed::HALF,
            total: Fixed::ONE,
            damage: Fixed::from_int(10),
            kind,
            sky,
            palm,
            prop_ambush: false,
        };
        // Fill 30 low-priority Spawns first, then 6 Spores/Laughs, then 5 Tier-1 lethal hazards.
        let mut hazards = Vec::new();
        for _ in 0..30 {
            hazards.push(mk(
                HazardKind::Spawn(crate::data::EnemyId::Chaser, false),
                None,
                false,
            ));
        }
        for _ in 0..4 {
            hazards.push(mk(HazardKind::Spore, None, false));
        }
        for _ in 0..2 {
            hazards.push(mk(HazardKind::Laugh, None, false));
        }
        let lethal_start = hazards.len();
        hazards.push(mk(HazardKind::Explosion, None, false));
        hazards.push(mk(HazardKind::Slam, None, false));
        hazards.push(mk(HazardKind::BossRing, None, false));
        hazards.push(mk(
            HazardKind::Spawn(crate::data::EnemyId::Chaser, false),
            Some(crate::data::SkyKind::AuditStamp),
            false,
        ));
        hazards.push(mk(HazardKind::Intercept(7), None, false));

        let (slots, count) = collect_prioritized_hazards(&hazards, |_| true);
        assert_eq!(count, MAX_HAZARD_SLOTS);
        // Intercept is first, followed by all 4 Tier-1 lethal hazards, then 6 Tier-2, then 13 Spawns.
        assert_eq!(slots[0], lethal_start + 4);
        for i in 0..5 {
            assert!(
                slots[..5].contains(&(lethal_start + i)),
                "Tier 1 hazard {} must never be crowded out: {:?}",
                lethal_start + i,
                &slots[..count]
            );
        }
        assert!(
            slots[5..11]
                .iter()
                .all(|&idx| matches!(hazards[idx].kind, HazardKind::Spore | HazardKind::Laugh))
        );
        assert!(
            slots[11..24]
                .iter()
                .all(|&idx| matches!(hazards[idx].kind, HazardKind::Spawn(..))
                    && hazards[idx].sky.is_none())
        );
    }

    #[test]
    fn arrow_routes_to_bespoke_renderer_not_round_bullet_sprite() {
        assert_eq!(pixel_proj_sprite(ProjStyle::Arrow, true), None);
        assert_eq!(pixel_proj_sprite(ProjStyle::Arrow, false), None);
        // Verify fmt_int renders negative player damage cleanly with '-' prefix.
        let mut buf = [0u8; 12];
        let n = fmt_int(-12, &mut buf);
        assert_eq!(core::str::from_utf8(&buf[..n]).unwrap(), "-12");
    }
}
