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
mod field;
mod rooms;

/// Ground-plane effects painted at the end of [`ArenaGround`] strictly BELOW
/// the 3D `StackViewport` so floor pads, boss zones, pickups (XP gems, heals,
/// crates), death stains, spawn rings, melee sweeps, and explosion blasts never
/// overlap on top of the voxel hero or enemies.
pub fn paint_ground_fx(p: &mut ArenaPainter<'_, '_>, cam: Camera, view: Rect, game: &Game) {
    hazards_ground(p, cam, view, &game.sim);
    world_props_ground_fx(p, cam, view, &game.sim, game.clock_ms);
    rooms::wiring(p, cam, view, game);
    boss_arena_ground_fx(p, cam, view, &game.sim, game.clock_ms);
    spells(p, cam, view, &game.sim, &game.fx);
    if !game.fx.rig.third_person {
        blueprint_graze_ring(p, cam, view, &game.sim);
    }
    synergy_ground_fx(p, cam, view, &game.sim, game.clock_ms);
    statuses_ground(p, cam, view, &game.sim, &game.fx, game.clock_ms);
    if game.held_aim().is_none() {
        ctrl_f_lock(p, cam, view, &game.sim, &game.fx);
    }
    pickups(p, cam, view, &game.sim, game.clock_ms);
    spawns(p, cam, view, &game.fx);
    deaths(p, cam, view, &game.fx);
    if game.fx.cap_live > 0 {
        cap_hits(p, cam, view, &game.fx);
    }
    swings(p, cam, view, &game.fx);
    rings_ground(p, cam, view, &game.fx);
    // Explosions have no voxel depth. In both cameras the actors silhouette
    // against the smoke and fire, with just the smaller sparks in front.
    deaths_airborne(p, cam, view, &game.fx);
    rings_airborne(p, cam, view, &game.fx);
    clock_warnings(p, cam, view, &game.sim);
    field::paint(p, cam, view, &game.sim);
    // Keep the committed strike above loot and blasts, below the actors.
    // It cannot lose its place in the 24 normal spawn / hazard slots.
    if let Some(mark) = intercept(&game.sim) {
        intercept_ring(p, cam, view, mark);
    } else if let Some((caster, note)) = game.sim.following_stamp() {
        let f = Fixed::from_int;
        let (x, y) = (game.sim.player.x, game.sim.player.y);
        let r = crate::sim::counter::RADIUS;
        let coupled = crate::sim::dist(x, y, note.x, note.y) <= r + note.radius;
        let ink = if coupled {
            Color::rgb(116, 255, 188)
        } else {
            Color::rgb(255, 196, 63)
        };
        let from = [caster.x, f(12), caster.y];
        let to = [x, Fixed::ONE, y];
        if let Some((a, b)) = super::camera::project_segment(cam, view, from, to) {
            p.line(a, b, Color::rgba(53, 19, 45, 170), f(6));
            p.line(a, b, ink, f(2));
        }
        // The footprint tracks the player. Broken arcs close clockwise
        // until the audible lock, when the stationary red ring takes over.
        let arc = |k: i32| {
            let a = f(k * 15);
            [
                x + r * Fixed::sin_deg(a),
                Fixed::ONE,
                y + r * Fixed::cos_deg(a),
            ]
        };
        let gaps = (note.timer * 24 / crate::sim::counter::FOLLOW).to_int();
        for k in 0..24 {
            if (k % 2 == 0 || k < 24 - gaps)
                && let Some((a, b)) = super::camera::project_segment(cam, view, arc(k), arc(k + 1))
            {
                p.line(a, b, ink, f(3));
            }
        }
        if coupled
            && let Some(c) = project(cam, view, [note.x, f(2), note.y])
            && on_screen(view, c)
        {
            let r = radius_px(cam, view, [note.x, f(2), note.y], note.radius + f(7));
            pixel_floor_pad(p, c, r, r * Fixed::sin_deg(cam.pitch), ink, 3);
        }
    }
}

pub(super) fn paint_airborne(p: &mut ArenaPainter<'_, '_>, cam: Camera, view: Rect, game: &Game) {
    if game.sim.hazards.iter().any(|h| h.sky.is_some() || h.palm) {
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
    synergy_airborne_fx(
        p,
        cam,
        view,
        &game.sim,
        game.fx.rig.third_person,
        game.clock_ms,
    );
    projectiles(p, cam, view, &game.sim, game.clock_ms);
    if game.fx.enter_live > 0 {
        enters(p, cam, view, &game.fx);
    }
    statuses(p, cam, view, &game.sim, &game.fx, game.clock_ms);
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
    health_bars(&mut p, cam, view, &game.sim, &game.fx);
    route_bearings(&mut p, cam, view, game);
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
            priority_sight(&mut p, cam, view, &game.sim.player, dir);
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
/// available target is elsewhere. This is a preference, not a target lock.
fn priority_sight(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    hero: &crate::sim::Player,
    dir: crate::sim::MoveInput,
) {
    let f = Fixed::from_int;
    let [x, y, depth] = to_camera(cam, [hero.x, f(14), hero.y]);
    let Some((center, scale)) = project_camera_space(cam, view, x, y, depth) else {
        return;
    };
    let reach = (scale * 32 + f(18)).clamp(f(42), f(112));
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
    let tip = Point::new(Fixed::from_f32(x), Fixed::from_f32(y));
    let at = |back, side| Point::new(tip.x - dx * back - dy * side, tip.y - dy * back + dx * side);
    for (back, color) in [
        (10, Color::rgb(238, 154, 54)),
        (0, Color::rgb(255, 241, 138)),
    ] {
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
    let pad_squash = Fixed::sin_deg(cam.pitch).max(Fixed::from_ratio(34, 100));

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
                    let blast_r = radius_px(cam, view, base, Fixed::from_int(128));
                    pixel_floor_pad(
                        p,
                        c,
                        blast_r,
                        blast_r * pad_squash,
                        Color::rgba(255, 76, 62, 210),
                        4,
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
            PropKind::Shopkeeper => {
                let pr = r * Fixed::from_ratio(13, 10);
                pixel_floor_pad(p, c, pr, pr * pad_squash, Color::rgba(92, 236, 224, 180), 2);
            }
            PropKind::GlitchRift => {
                let pr = r * Fixed::from_ratio(13, 10) + bob;
                pixel_floor_pad(p, c, pr, pr * pad_squash, Color::rgba(198, 86, 255, 225), 4);
                let ir = r * Fixed::from_ratio(8, 10);
                pixel_floor_pad(p, c, ir, ir * pad_squash, Color::rgba(82, 242, 255, 195), 2);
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
        if !ped.active || !sim.tower.live_at(ped.x, ped.y) {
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
                    if let Some(fb) = project(cam, view, [fx, Fixed::from_int(2), fz]) {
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
                    }
                }
            }
            SurfaceKind::SteamMist => {
                // Chunky 2px-aligned translucent pixel vapor blocks drifting up along world +Y.
                for k in 0..4i32 {
                    let a = Fixed::from_int((seed + k * 90 + anim_deg / 3) % 360);
                    let d = fixed(patch.radius) * Fixed::from_ratio(26 + (k * 13) % 40, 100);
                    let lift = Fixed::from_int(8 + ((anim_deg / 4 + k * 19) % 22));
                    if let Some(sp) = project(
                        cam,
                        view,
                        [
                            base[0] + Fixed::cos_deg(a) * d,
                            lift,
                            base[2] + Fixed::sin_deg(a) * d,
                        ],
                    ) {
                        let pw =
                            (((rx * Fixed::from_ratio(36, 100)).to_int() + 1) & !1).clamp(6, 26);
                        let ph = ((pw * 2 / 3) & !1).max(4);
                        let sx = (sp.x.to_int() & !1) - pw / 2;
                        let sy = (sp.y.to_int() & !1) - ph / 2;
                        p.fill(
                            Rect::new(
                                Fixed::from_int(sx),
                                Fixed::from_int(sy),
                                Fixed::from_int(pw),
                                Fixed::from_int(ph),
                            ),
                            Color::rgba(218, 244, 255, 62),
                            Fixed::ZERO,
                        );
                        p.fill(
                            Rect::new(
                                Fixed::from_int(sx + 2),
                                Fixed::from_int(sy - 2),
                                Fixed::from_int((pw - 4).max(2)),
                                Fixed::from_int(2),
                            ),
                            Color::rgba(236, 252, 255, 86),
                            Fixed::ZERO,
                        );
                    }
                }
            }
            SurfaceKind::IcedAmericano => {
                // Orbiting tiny translucent ice cubes + golden haste spark motes.
                for k in 0..3i32 {
                    let a = Fixed::from_int((anim_deg + k * 120) % 360);
                    let d = fixed(patch.radius) * Fixed::from_ratio(54, 100);
                    if let Some(ic) = project(
                        cam,
                        view,
                        [
                            base[0] + Fixed::cos_deg(a) * d,
                            Fixed::from_int(4),
                            base[2] + Fixed::sin_deg(a) * d,
                        ],
                    ) {
                        let cube = (rx * Fixed::from_ratio(9, 100))
                            .clamp(Fixed::from_int(3), Fixed::from_int(6));
                        p.fill(
                            Rect::new(ic.x - cube, ic.y - cube, cube * 2, cube * 2),
                            Color::rgba(208, 248, 255, 175),
                            Fixed::ONE,
                        );
                        p.fill(
                            Rect::new(
                                ic.x - Fixed::ONE,
                                ic.y - cube - Fixed::from_int(4),
                                Fixed::from_int(3),
                                Fixed::from_int(3),
                            ),
                            Color::rgba(255, 224, 108, 195),
                            Fixed::ONE,
                        );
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
                if let (Some(p0), Some(p1)) = (
                    project(
                        cam,
                        view,
                        [
                            base[0] + Fixed::cos_deg(a0) * r_e,
                            Fixed::from_int(6),
                            base[2] + Fixed::sin_deg(a0) * r_e,
                        ],
                    ),
                    project(
                        cam,
                        view,
                        [
                            base[0] + Fixed::cos_deg(a1) * r_e,
                            Fixed::from_int(6),
                            base[2] + Fixed::sin_deg(a1) * r_e,
                        ],
                    ),
                ) {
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
                    for seg in [(p0, m1), (m1, m2), (m2, p1)] {
                        p.line(seg.0, seg.1, halo_col, Fixed::from_int(5));
                        p.line(seg.0, seg.1, arc_col, Fixed::from_int(2));
                        p.line(seg.0, seg.1, core_col, Fixed::ONE);
                    }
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
        }
    }

    // 3. 3D On-Site Sightline Graffiti: neon chevron hints on visible WallCracked tiles!
    if third_person && sim.tower.active {
        for r in 0..TOWER_ROWS {
            for c in 0..TOWER_COLS {
                if sim.tower.tile(c, r) != TileKind::WallCracked
                    || sim.tower.exposure(c, r) != crate::sim::Exposure::Lit
                {
                    continue;
                }
                let wx = Fixed::from_int(c as i32 * TOWER_TILE + TOWER_TILE / 2);
                let wz = Fixed::from_int(r as i32 * TOWER_TILE + TOWER_TILE / 2);
                if let Some(pt) = project(cam, view, [wx, Fixed::from_int(36) + bob, wz])
                    && on_screen(view, pt)
                {
                    let s = Fixed::from_int(9);
                    let neon = Color::rgba(198, 132, 255, 235);
                    p.line(
                        Point::new(pt.x - s, pt.y - s),
                        Point::new(pt.x + s, pt.y),
                        neon,
                        Fixed::from_int(3),
                    );
                    p.line(
                        Point::new(pt.x - s, pt.y + s),
                        Point::new(pt.x + s, pt.y),
                        neon,
                        Fixed::from_int(3),
                    );
                }
            }
        }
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
    let pad_squash = Fixed::sin_deg(cam.pitch).max(Fixed::from_ratio(34, 100));

    // 0. Classic Mode PantryIncident 4.0s center coffee-machine capture circle!
    if !sim.tower.active
        && sim.route_fork.progress.enabled
        && sim.route_fork.active == RouteForkKind::PantryIncident
        && !sim.route_fork.pantry_done
    {
        let base = [
            fixed(crate::sim::ARENA_W * Fixed::HALF),
            fixed(2.0),
            fixed(crate::sim::ARENA_H * Fixed::HALF),
        ];
        if let Some(c) = project(cam, view, base)
            && on_screen(view, c)
        {
            let r = radius_px(cam, view, base, crate::sim::route_fork::CAPTURE_RADIUS);
            let prog = (sim.route_fork.pantry_progress / crate::sim::route_fork::CAPTURE_TIME)
                .clamp(Fixed::ZERO, Fixed::ONE);
            p.soft_ring_ellipse(
                c,
                r,
                r * pad_squash,
                Color::rgba(82, 236, 212, 210),
                Fixed::from_int(3),
            );
            if prog > Fixed::ZERO {
                p.ellipse(
                    c,
                    r * prog,
                    r * prog * pad_squash,
                    Color::rgba(82, 236, 212, 68),
                );
            }
        }
    }

    // 1. Tyrant P2 4x3 KPI Judgment Checkerboard warning tiles.
    if sim.boss_arena.board.active {
        let (rx0, ry0, rw, rh) = sim.boss_arena_rect();
        let cell_w = rw / 4;
        let cell_h = rh / 3;
        let alpha = if sim.boss_arena.board.fire_flash > Fixed::ZERO {
            120u8
        } else {
            42u8
        };
        for row in 0..3u8 {
            for col in 0..4u8 {
                if (row + col) % 2 != sim.boss_arena.board.parity {
                    continue;
                }
                let x0 = rx0 + cell_w * i32::from(col);
                let y0 = ry0 + cell_h * i32::from(row);
                let x1 = x0 + cell_w;
                let y1 = y0 + cell_h;
                if crate::view::arena::camera::is_flat(cam) {
                    if let (Some(a), Some(c)) = (
                        project(cam, view, [fixed(x0), Fixed::ONE, fixed(y0)]),
                        project(cam, view, [fixed(x1), Fixed::ONE, fixed(y1)]),
                    ) {
                        let l = a.x.min(c.x).floor();
                        let t = a.y.min(c.y).floor();
                        let r = a.x.max(c.x).ceil();
                        let b = a.y.max(c.y).ceil();
                        p.fill(
                            Rect::new(l, t, (r - l).max(Fixed::ONE), (b - t).max(Fixed::ONE)),
                            Color::rgba(242, 72, 92, alpha),
                            Fixed::ZERO,
                        );
                    }
                } else if let Some(f) = crate::view::arena::floor::Frame::new(p, cam, view) {
                    let edge = Color::rgba(255, 86, 108, alpha.saturating_add(110));
                    let fill_line = Color::rgba(242, 72, 92, alpha.saturating_add(55));
                    crate::view::arena::floor::emit_world_segment(
                        p,
                        f,
                        [fixed(x0), Fixed::ONE, fixed(y0)],
                        [fixed(x1), Fixed::ONE, fixed(y0)],
                        edge,
                        Fixed::from_int(2),
                    );
                    crate::view::arena::floor::emit_world_segment(
                        p,
                        f,
                        [fixed(x1), Fixed::ONE, fixed(y0)],
                        [fixed(x1), Fixed::ONE, fixed(y1)],
                        edge,
                        Fixed::from_int(2),
                    );
                    crate::view::arena::floor::emit_world_segment(
                        p,
                        f,
                        [fixed(x1), Fixed::ONE, fixed(y1)],
                        [fixed(x0), Fixed::ONE, fixed(y1)],
                        edge,
                        Fixed::from_int(2),
                    );
                    crate::view::arena::floor::emit_world_segment(
                        p,
                        f,
                        [fixed(x0), Fixed::ONE, fixed(y1)],
                        [fixed(x0), Fixed::ONE, fixed(y0)],
                        edge,
                        Fixed::from_int(2),
                    );
                    crate::view::arena::floor::emit_world_segment(
                        p,
                        f,
                        [fixed(x0), Fixed::ONE, fixed(y0)],
                        [fixed(x1), Fixed::ONE, fixed(y1)],
                        fill_line,
                        Fixed::from_int(2),
                    );
                    crate::view::arena::floor::emit_world_segment(
                        p,
                        f,
                        [fixed(x1), Fixed::ONE, fixed(y0)],
                        [fixed(x0), Fixed::ONE, fixed(y1)],
                        fill_line,
                        Fixed::from_int(2),
                    );
                }
            }
        }
    }

    // 2. Ground-plane BossNode zones, tactical pads & PayRaisePack pixel drop.
    let bob_px = Fixed::from_int((((clock_ms / 80) % 4) as i32 - 2).abs());
    let zone_spin = ((clock_ms / 24) % 360) as i32;
    let mut footing = |x, y, radius| {
        let pos = [fixed(x), Fixed::ONE, fixed(y)];
        if let Some(c) = project(cam, view, pos)
            && on_screen(view, c)
        {
            let r = radius_px(cam, view, pos, fixed(radius));
            p.ellipse(c, r, r * pad_squash, Color::rgba(16, 18, 34, 182));
            for (i, j) in [(-3, 0), (-1, 2), (2, -2), (3, 1)] {
                let b = Point::new(c.x + r * i / 4, c.y + r * j / 4 * pad_squash);
                p.ellipse(
                    b,
                    r / 4,
                    r / 5 * pad_squash,
                    Color::rgba(135, 144, 171, 175),
                );
            }
        }
    };
    if sim.tower.active {
        for a in &sim.world_props.props {
            if !a.active
                && a.kind == crate::sim::PropKind::StonePillar
                && a.hp <= Fixed::ZERO
                && a.room_id == sim.tower.current_room
            {
                footing(a.x, a.y, a.radius);
            }
        }
    }
    for n in &sim.boss_arena.nodes {
        if !n.active && n.kind == BossNodeKind::SupportPillar {
            footing(n.x, n.y, n.radius);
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
                p.ellipse(c, r, r * pad_squash, Color::rgba(82, 224, 138, 42));
                p.soft_ring_ellipse(
                    c,
                    r,
                    r * pad_squash,
                    Color::rgba(104, 240, 152, 200),
                    Fixed::from_int(3),
                );
                for k in 0..4i32 {
                    let a = Fixed::from_int((zone_spin + k * 90) % 360);
                    let px = ((c.x + Fixed::cos_deg(a) * r).to_int() & !1) - 2;
                    let py = ((c.y + Fixed::sin_deg(a) * r * pad_squash).to_int() & !1) - 2;
                    p.fill(
                        Rect::new(
                            Fixed::from_int(px),
                            Fixed::from_int(py),
                            Fixed::from_int(4),
                            Fixed::from_int(4),
                        ),
                        Color::rgba(196, 255, 218, 225),
                        Fixed::ZERO,
                    );
                }
            }
            BossNodeKind::CoolZone => {
                p.ellipse(c, r, r * pad_squash, Color::rgba(78, 214, 255, 42));
                p.soft_ring_ellipse(
                    c,
                    r,
                    r * pad_squash,
                    Color::rgba(120, 234, 255, 215),
                    Fixed::from_int(3),
                );
                for k in 0..4i32 {
                    let a = Fixed::from_int((360 - zone_spin + k * 90) % 360);
                    let px = ((c.x + Fixed::cos_deg(a) * r).to_int() & !1) - 2;
                    let py = ((c.y + Fixed::sin_deg(a) * r * pad_squash).to_int() & !1) - 2;
                    p.fill(
                        Rect::new(
                            Fixed::from_int(px),
                            Fixed::from_int(py),
                            Fixed::from_int(4),
                            Fixed::from_int(4),
                        ),
                        Color::rgba(218, 250, 255, 230),
                        Fixed::ZERO,
                    );
                }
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
            BossNodeKind::SupportPillar | BossNodeKind::StonePillar => {
                let pr = r * Fixed::from_ratio(11, 10);
                pixel_floor_pad(
                    p,
                    c,
                    pr,
                    pr * pad_squash,
                    if node.kind == BossNodeKind::SupportPillar {
                        Color::rgba(255, 194, 50, 245)
                    } else {
                        Color::rgba(101, 212, 255, 220)
                    },
                    2,
                );
                if node.kind == BossNodeKind::SupportPillar {
                    // Alternating floor chevrons lead the charge into the column.
                    for k in 0..8 {
                        let a = Fixed::from_int(45 * k);
                        let (dx, dy) = (Fixed::cos_deg(a), Fixed::sin_deg(a) * pad_squash);
                        let outer = pr * 3 / 2;
                        let b = Point::new(c.x + dx * outer, c.y + dy * outer);
                        let z = Point::new(c.x + dx * pr, c.y + dy * pr);
                        p.line(
                            b,
                            z,
                            if k % 2 == 0 {
                                Color::rgba(255, 206, 66, 245)
                            } else {
                                Color::rgba(55, 35, 39, 235)
                            },
                            Fixed::from_int(5),
                        );
                    }
                }
            }
            BossNodeKind::CryoCooler => {
                let pr = r * Fixed::from_ratio(12, 10);
                pixel_floor_pad(p, c, pr, pr * pad_squash, Color::rgba(92, 228, 255, 215), 2);
            }
            BossNodeKind::ServerRack if !sim.boss_arena.blackout => {
                let repaired = node.aux >= Fixed::ONE;
                let pr = r * Fixed::from_ratio(115, 100);
                pixel_floor_pad(
                    p,
                    c,
                    pr,
                    pr * pad_squash,
                    if repaired {
                        Color::rgba(92, 232, 146, 215)
                    } else {
                        Color::rgba(255, 136, 62, 220)
                    },
                    2,
                );
                if !repaired {
                    let ring_r = radius_px(cam, view, base, Fixed::from_int(84));
                    let prog =
                        (node.timer / Fixed::from_ratio(3, 2)).clamp(Fixed::ZERO, Fixed::ONE);
                    p.soft_ring_ellipse(
                        c,
                        ring_r,
                        ring_r * pad_squash,
                        Color::rgba(255, 196, 86, 165),
                        Fixed::from_int(2),
                    );
                    if prog > Fixed::ZERO {
                        p.ellipse(
                            c,
                            ring_r * prog,
                            ring_r * prog * pad_squash,
                            Color::rgba(98, 232, 152, 55),
                        );
                    }
                }
            }
            _ => {}
        }
    }

    // 3. Dark safety shadow cones behind StonePillars during Golem meltdown laser.
    if sim.boss_arena.laser.active {
        let l = sim.boss_arena.laser;
        let is_monolith = sim
            .sweep_caster()
            .is_some_and(|e| e.boss_role == BossRole::LegacyMonolith);
        if !is_monolith {
            for (x, y, radius) in sim.laser_cover() {
                let vx = x - l.origin_x;
                let vy = y - l.origin_y;
                let d = crate::sim::dist(x, y, l.origin_x, l.origin_y);
                if d <= Fixed::from_int(16) || d > l.length {
                    continue;
                }
                let ux = vx / d;
                let uy = vy / d;
                let px_n = -uy;
                let py_n = ux;
                let near_w = radius;
                let far_dist = (l.length - d)
                    .min(Fixed::from_int(380))
                    .max(Fixed::from_int(90));
                let far_w = radius * (d + far_dist) / d.max(Fixed::ONE);
                let n0 = [
                    fixed(x + px_n * near_w),
                    fixed(2.0),
                    fixed(y + py_n * near_w),
                ];
                let n1 = [
                    fixed(x - px_n * near_w),
                    fixed(2.0),
                    fixed(y - py_n * near_w),
                ];
                let f1 = [
                    fixed(x + ux * far_dist - px_n * far_w),
                    fixed(2.0),
                    fixed(y + uy * far_dist - py_n * far_w),
                ];
                let f0 = [
                    fixed(x + ux * far_dist + px_n * far_w),
                    fixed(2.0),
                    fixed(y + uy * far_dist + py_n * far_w),
                ];
                if let (Some(q0), Some(q1), Some(q2), Some(q3)) = (
                    project(cam, view, n0),
                    project(cam, view, n1),
                    project(cam, view, f1),
                    project(cam, view, f0),
                ) {
                    p.quad([q0, q1, q2, q3], Color::rgba(8, 10, 20, 148));
                    p.line(q0, q3, Color::rgba(104, 214, 255, 110), Fixed::ONE);
                    p.line(q1, q2, Color::rgba(104, 214, 255, 110), Fixed::ONE);
                }
            }
        }
    }

    // 4. Perspective-squashed Boss role floor auras & BSOD Stagger floor halo
    //    (strictly BELOW the 3D Boss voxel model so rings hug the floor!).
    for e in &sim.enemies {
        if !sim.tower.live_at(e.x, e.y) {
            continue;
        }
        if !e.alive || (!e.kind.def().boss && e.boss_role == BossRole::Standard) {
            continue;
        }
        let base = [fixed(e.x), fixed(2.0), fixed(e.y)];
        let Some(c) = project(cam, view, base) else {
            continue;
        };
        if !on_screen(view, c) {
            continue;
        }
        let r = radius_px(cam, view, base, fixed(e.radius));
        match e.boss_role {
            BossRole::DebtCollector => {
                let rr = r * Fixed::from_ratio(5, 4);
                p.ellipse(c, rr, rr * pad_squash, Color::rgba(248, 38, 78, 36));
                p.soft_ring_ellipse(
                    c,
                    rr,
                    rr * pad_squash,
                    Color::rgba(248, 52, 92, 230),
                    Fixed::from_int(3),
                );
                if e.anim < Fixed::from_ratio(14, 10) {
                    let burst_r = r * (Fixed::ONE + e.anim * Fixed::from_ratio(16, 10));
                    let ba = ((Fixed::from_ratio(14, 10) - e.anim) * 170)
                        .to_int()
                        .clamp(0, 240) as u8;
                    p.pixel_ring_ellipse(
                        c,
                        burst_r,
                        burst_r * pad_squash,
                        Color::rgba(255, 72, 108, ba),
                        Fixed::from_int(4),
                    );
                }
            }
            BossRole::MergeIncoming => {
                let rr = r * Fixed::from_ratio(6, 5);
                p.ellipse(c, rr, rr * pad_squash, Color::rgba(58, 178, 255, 32));
                p.soft_ring_ellipse(
                    c,
                    rr,
                    rr * pad_squash,
                    Color::rgba(78, 196, 255, 225),
                    Fixed::from_int(3),
                );
            }
            BossRole::NasdaqBehemoth => {
                let r1 = r * Fixed::from_ratio(13, 10);
                let r2 = r * Fixed::from_ratio(15, 10);
                p.ellipse(c, r1, r1 * pad_squash, Color::rgba(255, 196, 48, 32));
                p.soft_ring_ellipse(
                    c,
                    r1,
                    r1 * pad_squash,
                    Color::rgba(255, 206, 62, 240),
                    Fixed::from_int(4),
                );
                p.soft_ring_ellipse(
                    c,
                    r2,
                    r2 * pad_squash,
                    Color::rgba(244, 68, 72, 185),
                    Fixed::from_int(2),
                );
            }
            BossRole::Undefined404 => {
                let jx = Fixed::from_int((((e.anim * 18).to_int() % 11) - 5) & !1);
                let rr = r * Fixed::from_ratio(13, 10);
                p.soft_ring_ellipse(
                    Point::new(c.x - jx, c.y),
                    rr,
                    rr * pad_squash,
                    Color::rgba(248, 58, 168, 230),
                    Fixed::from_int(3),
                );
                p.soft_ring_ellipse(
                    Point::new(c.x + jx, c.y),
                    rr,
                    rr * pad_squash,
                    Color::rgba(64, 244, 255, 230),
                    Fixed::from_int(3),
                );
            }
            BossRole::Phantom => {
                let r_in = r * Fixed::from_ratio(9, 10);
                let r_out = r * Fixed::from_ratio(12, 10);
                p.ellipse(c, r_in, r_in * pad_squash, Color::rgba(164, 72, 255, 58));
                p.soft_ring_ellipse(
                    c,
                    r_out,
                    r_out * pad_squash,
                    Color::rgba(196, 108, 255, 225),
                    Fixed::from_int(3),
                );
            }
            BossRole::LegacyMonolith => {
                let r1 = r * Fixed::from_ratio(13, 10);
                let r2 = r * Fixed::from_ratio(15, 10);
                p.ellipse(c, r1, r1 * pad_squash, Color::rgba(24, 182, 114, 42));
                p.soft_ring_ellipse(
                    c,
                    r1,
                    r1 * pad_squash,
                    Color::rgba(46, 244, 152, 230),
                    Fixed::from_int(3),
                );
                p.soft_ring_ellipse(
                    c,
                    r2,
                    r2 * pad_squash,
                    Color::rgba(196, 134, 58, 170),
                    Fixed::from_int(2),
                );
            }
            BossRole::Standard if e.merge_branch() => {
                let rr = r * Fixed::from_ratio(6, 5);
                p.ellipse(c, rr, rr * pad_squash, Color::rgba(255, 83, 84, 38));
                p.soft_ring_ellipse(
                    c,
                    rr,
                    rr * pad_squash,
                    Color::rgba(255, 92, 89, 230),
                    Fixed::from_int(3),
                );
            }
            BossRole::Standard => {}
        }
        if e.merge_frozen() {
            let edge = r * Fixed::from_ratio(3, 2);
            p.pixel_ring_ellipse(
                c,
                edge,
                edge * pad_squash,
                Color::rgba(196, 252, 255, 240),
                Fixed::from_int(4),
            );
        }
        if e.stagger_timer > Fixed::ZERO {
            let sr = r * Fixed::from_ratio(7, 5);
            let inner = r * Fixed::from_ratio(115, 100);
            p.ellipse(c, inner, inner * pad_squash, Color::rgba(42, 132, 255, 58));
            p.soft_ring_ellipse(
                c,
                sr,
                sr * pad_squash,
                Color::rgba(72, 168, 255, 240),
                Fixed::from_int(4),
            );
        }
    }
}

/// Elevated BossNodes, beams, weakpoint antennas, and blackout overlay painted
/// above the 3D stage.
fn boss_arena_airborne_fx(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &crate::sim::Sim,
    third_person: bool,
    clock_ms: u64,
) {
    use crate::materials::{
        FX_NODE_ALARM, FX_NODE_BILL_DRONE, FX_NODE_BUG_EGG, FX_NODE_STICKY, FX_NODE_STICKY_GOLD,
        with_pixel_fx,
    };
    use crate::sim::{BossNodeKind, BossRole};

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
            BossNodeKind::ApprovalZone
            | BossNodeKind::CoolZone
            | BossNodeKind::PayRaisePack
            | BossNodeKind::SupportPillar
            | BossNodeKind::StonePillar => {}
            BossNodeKind::AlarmNode => {
                let sz = draw_node_sprite(p, c, r, FX_NODE_ALARM);
                draw_hp_bar(
                    p,
                    Point::new(c.x, c.y - Fixed::from_int(sz / 2)),
                    node.hp,
                    node.max_hp,
                    Color::rgba(255, 92, 92, 245),
                );
            }
            BossNodeKind::StickyNote => {
                let sz = draw_node_sprite(p, c, r, FX_NODE_STICKY);
                draw_hp_bar(
                    p,
                    Point::new(c.x, c.y - Fixed::from_int(sz / 2)),
                    node.hp,
                    node.max_hp,
                    Color::rgba(255, 224, 96, 245),
                );
            }
            BossNodeKind::GoldStickyNote => {
                let sz =
                    draw_node_sprite(p, c, r * Fixed::from_ratio(115, 100), FX_NODE_STICKY_GOLD);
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
            }
            BossNodeKind::BugEgg => {
                if let Some(i) = sim.boss_node_owner(node.kind)
                    && let Some(bp) = project(
                        cam,
                        view,
                        [
                            fixed(sim.enemies[i].x),
                            fixed(14.0),
                            fixed(sim.enemies[i].y),
                        ],
                    )
                {
                    energy_tether(
                        p,
                        c,
                        bp,
                        Color::rgba(192, 92, 255, 165),
                        Color::rgba(242, 206, 255, 240),
                        clock_ms,
                        (node.x.to_int().unsigned_abs() ^ node.y.to_int().unsigned_abs())
                            .wrapping_add(11),
                    );
                }
                let sz = draw_node_sprite(p, c, r, FX_NODE_BUG_EGG);
                draw_hp_bar(
                    p,
                    Point::new(c.x, c.y - Fixed::from_int(sz / 2)),
                    node.hp,
                    node.max_hp,
                    Color::rgba(142, 236, 104, 245),
                );
            }
            BossNodeKind::CryoCooler => {
                // 3D voxel CryoTank sits on StackStage; draw elevated HP bar above it when damaged.
                if let Some(top) = project(
                    cam,
                    view,
                    [fixed(node.x), Fixed::from_int(38), fixed(node.y)],
                ) {
                    draw_hp_bar(p, top, node.hp, node.max_hp, Color::rgba(88, 228, 255, 245));
                }
            }
            BossNodeKind::ServerRack => {
                // 3D voxel LootServerBlue sits on StackStage; show compact rollback progress above!
                if !sim.boss_arena.blackout
                    && node.aux < Fixed::ONE
                    && node.timer > Fixed::ZERO
                    && let Some(top) = project(
                        cam,
                        view,
                        [fixed(node.x), Fixed::from_int(40), fixed(node.y)],
                    )
                {
                    let bw = Fixed::from_int(34);
                    let bh = Fixed::from_int(5);
                    let frac =
                        (node.timer / Fixed::from_ratio(3, 2)).clamp(Fixed::ZERO, Fixed::ONE);
                    let x = (top.x.to_int() & !1) - 17;
                    let y = (top.y.to_int() & !1) - 6;
                    p.fill(
                        Rect::new(Fixed::from_int(x), Fixed::from_int(y), bw, bh),
                        Color::rgba(12, 16, 26, 225),
                        Fixed::ZERO,
                    );
                    p.fill(
                        Rect::new(Fixed::from_int(x), Fixed::from_int(y), bw * frac, bh),
                        Color::rgba(92, 238, 152, 245),
                        Fixed::ZERO,
                    );
                }
            }
            BossNodeKind::BillDrone => {
                let sz = draw_node_sprite(p, c, r * Fixed::from_ratio(11, 10), FX_NODE_BILL_DRONE);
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
            }
            BossNodeKind::DbShard => {
                // 3D-projected faceted emerald DB Shard pylon + glowing data stream to LegacyMonolith!
                let squash = Fixed::sin_deg(cam.pitch).max(Fixed::from_ratio(28, 100));
                let ry = (r * squash).max(Fixed::from_int(3));
                p.ellipse(
                    c,
                    r * Fixed::from_ratio(11, 10),
                    ry * Fixed::from_ratio(11, 10),
                    Color::rgba(28, 178, 114, 72),
                );
                let top = project(cam, view, [fixed(node.x), fixed(38.0), fixed(node.y)])
                    .unwrap_or(Point::new(c.x, c.y - r * Fixed::from_ratio(16, 10)));
                let cap = project(cam, view, [fixed(node.x), fixed(46.0), fixed(node.y)])
                    .unwrap_or(Point::new(top.x, top.y - Fixed::from_int(7)));
                let w =
                    (r * Fixed::from_ratio(42, 100)).clamp(Fixed::from_int(5), Fixed::from_int(14));
                // Animated emerald data-stream tether pulsing from pylon apex into LegacyMonolith core!
                if let Some(boss) = sim.boss_node_owner(node.kind).map(|i| &sim.enemies[i])
                    && let Some(bc) =
                        project(cam, view, [fixed(boss.x), fixed(26.0), fixed(boss.y)])
                {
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
                }
                // 3-tone dark-outlined obsidian-steel obelisk shaft (lit left bevel, dark right
                // flank, glowing emerald core spine & bright copper collar specular).
                let wo = w + Fixed::from_int(2);
                let tw = w * Fixed::from_ratio(8, 10);
                let two = tw + Fixed::from_int(2);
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
            }
            BossNodeKind::None => {}
        }
    }

    // 2. Golem / Deadline / LegacyMonolith rotating laser beam (shadow cones already on ground).
    if sim.boss_arena.laser.active {
        let l = sim.boss_arena.laser;
        let len = sim.laser_occluded_length(l.origin_x, l.origin_y, l.angle, l.length);
        let ex = l.origin_x + Fixed::cos_rad(l.angle) * len;
        let ey = l.origin_y + Fixed::sin_rad(l.angle) * len;
        let is_monolith = sim
            .sweep_caster()
            .is_some_and(|e| e.boss_role == BossRole::LegacyMonolith);
        if let (Some(a), Some(b)) = (
            project(
                cam,
                view,
                [fixed(l.origin_x), fixed(16.0), fixed(l.origin_y)],
            ),
            project(cam, view, [fixed(ex), fixed(16.0), fixed(ey)]),
        ) {
            if l.charge_timer > Fixed::ZERO {
                let col = if is_monolith {
                    Color::rgba(62, 244, 158, 155)
                } else {
                    Color::rgba(255, 110, 96, 135)
                };
                p.line(a, b, col, Fixed::from_int(3));
                p.line(a, b, Color::rgba(255, 255, 255, 120), Fixed::ONE);
            } else {
                let (outer_col, mid_col, core_col, cyan_spark) = if is_monolith {
                    (
                        Color::rgba(28, 224, 138, 120),
                        Color::rgba(52, 248, 168, 225),
                        Color::rgba(232, 255, 244, 252),
                        true,
                    )
                } else {
                    (
                        Color::rgba(255, 58, 76, 125),
                        Color::rgba(255, 118, 62, 228),
                        Color::rgba(255, 248, 226, 252),
                        false,
                    )
                };
                p.line(a, b, outer_col, Fixed::from_int(18));
                p.line(a, b, mid_col, Fixed::from_int(10));
                p.line(a, b, core_col, Fixed::from_int(4));
                // Animated travelling plasma energy pulses racing down the beam!
                let phase = ((clock_ms / 35) % 10) as i32;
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
                        core_col,
                        Fixed::ZERO,
                    );
                }
                // Blazing animated 8-frame pixel impact flare at both muzzle & occluded target!
                let flare_f = ((clock_ms / 32) as usize) % crate::materials::FX_IMPACT_FRAMES;
                for &(pt, sz) in &[(a, 24i32), (b, 34i32)] {
                    let sx = (pt.x.to_int() & !1) - sz / 2;
                    let sy = (pt.y.to_int() & !1) - sz / 2;
                    crate::materials::with_impact_fx(cyan_spark, flare_f, |tex| {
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
            }
        }
    }

    // 4. Elevated Boss FX (entrance rubble, 404 chromatic scanlines, BSOD stagger
    //    short-circuit lightning + cyan FX_IMPACT sparks, and 3D weakpoint antenna).
    //    (Floor-plane Boss role rings now live strictly BELOW actors in `boss_arena_ground_fx`.)
    let pad_squash = Fixed::sin_deg(cam.pitch).max(Fixed::from_ratio(34, 100));
    for e in &sim.enemies {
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
        if e.boss_role == BossRole::DebtCollector && e.anim < Fixed::from_ratio(14, 10) {
            // Wall-breach flying pixel rubble debris during the Collector's entrance!
            let burst_r = r * (Fixed::ONE + e.anim * Fixed::from_ratio(16, 10));
            let ba = ((Fixed::from_ratio(14, 10) - e.anim) * 170)
                .to_int()
                .clamp(0, 240) as u8;
            let cx = c.x.to_int() & !1;
            let cy = c.y.to_int() & !1;
            let br = burst_r.to_int() & !1;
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
        } else if e.boss_role == BossRole::Undefined404 {
            // Horizontal chromatic red/cyan pixel-tear scanline slices over the glitch silhouette!
            let tick = (e.anim * 24).to_int();
            let cx = c.x.to_int() & !1;
            let cy = c.y.to_int() & !1;
            let r_px = (r.to_int() & !1).max(12);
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
        }
        if e.stagger_timer > Fixed::ZERO {
            // BSOD Stagger: crackling animated cobalt-cyan short-circuit arcs hugging the 3D chassis
            // + horizontal BSOD glitch bars + animated cyan FX_IMPACT spark burst!
            let jt = (clock_ms / 28) as i32;
            let body_c = project(cam, view, [fixed(e.x), fixed(22.0), fixed(e.y)]).unwrap_or(c);
            let cx = body_c.x.to_int() & !1;
            let cy = body_c.y.to_int() & !1;
            let rx = (r.to_int() & !1).clamp(16, 62);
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
            let sp_x =
                ((body_c.x + Fixed::cos_deg(sp_a) * r * Fixed::from_ratio(62, 100)).to_int() & !1)
                    - 12;
            let sp_y =
                ((body_c.y + Fixed::sin_deg(sp_a) * r * Fixed::from_ratio(48, 100)).to_int() & !1)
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
        } else if third_person
            && let Some(ant) = project(cam, view, [fixed(e.x), fixed(70.0), fixed(e.y)])
        {
            // 3D On-Site weakpoint antenna target reticle (3x BSOD stagger buildup!):
            // vertical energy stalk + breathing cyan diamond lock-on + 4 crosshair ticks.
            let pulse =
                Fixed::sin_deg(Fixed::from_int(((clock_ms / 4) % 360) as i32)) * Fixed::from_int(2);
            if let Some(crown) = project(cam, view, [fixed(e.x), fixed(46.0), fixed(e.y)]) {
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
        }
    }

    // 5. ProdOutage Blackout dark frame around the player's flashlight circle (O(1) 4-rect frame!).
    if sim.boss_arena.blackout
        && let Some(pc) = project(
            cam,
            view,
            [fixed(sim.player.x), fixed(6.0), fixed(sim.player.y)],
        )
    {
        let rad = radius_px(
            cam,
            view,
            [fixed(sim.player.x), fixed(6.0), fixed(sim.player.y)],
            Fixed::from_int(260),
        )
        .clamp(Fixed::from_int(90), Fixed::from_int(320));
        let dark = Color::rgba(6, 6, 14, 196);
        let top_h = (pc.y - rad - view.y).max(Fixed::ZERO);
        let bot_y = (pc.y + rad).min(view.y + view.h);
        let bot_h = (view.y + view.h - bot_y).max(Fixed::ZERO);
        let left_w = (pc.x - rad - view.x).max(Fixed::ZERO);
        let right_x = (pc.x + rad).min(view.x + view.w);
        let right_w = (view.x + view.w - right_x).max(Fixed::ZERO);
        let mid_y = view.y + top_h;
        let mid_h = (bot_y - mid_y).max(Fixed::ZERO);
        if top_h > Fixed::ZERO {
            p.fill(Rect::new(view.x, view.y, view.w, top_h), dark, Fixed::ZERO);
        }
        if bot_h > Fixed::ZERO {
            p.fill(Rect::new(view.x, bot_y, view.w, bot_h), dark, Fixed::ZERO);
        }
        if left_w > Fixed::ZERO && mid_h > Fixed::ZERO {
            p.fill(Rect::new(view.x, mid_y, left_w, mid_h), dark, Fixed::ZERO);
        }
        if right_w > Fixed::ZERO && mid_h > Fixed::ZERO {
            p.fill(Rect::new(right_x, mid_y, right_w, mid_h), dark, Fixed::ZERO);
        }
        p.soft_ring(pc, rad, Color::rgba(255, 224, 152, 96), Fixed::from_int(3));

        // Beacon-pass: render burning & repaired ServerRacks ABOVE the blackout overlay
        // with warm firelight glow halos so players always spot them in the dark!
        for node in &sim.boss_arena.nodes {
            if !node.active || node.kind != BossNodeKind::ServerRack {
                continue;
            }
            let base = [fixed(node.x), fixed(6.0), fixed(node.y)];
            let Some(sc) = project(cam, view, base) else {
                continue;
            };
            if !on_screen(view, sc) {
                continue;
            }
            let sr = radius_px(cam, view, base, fixed(node.radius));
            let repaired = node.aux >= Fixed::ONE;
            let ring_r = radius_px(cam, view, base, Fixed::from_int(84));
            if repaired {
                p.ellipse(
                    sc,
                    ring_r * Fixed::from_ratio(4, 5),
                    ring_r * Fixed::from_ratio(4, 5) * pad_squash,
                    Color::rgba(68, 224, 138, 42),
                );
                p.fill(
                    Rect::new(
                        sc.x - sr * Fixed::from_ratio(4, 5),
                        sc.y - sr,
                        sr * Fixed::from_ratio(8, 5),
                        sr * 2,
                    ),
                    Color::rgba(92, 238, 148, 245),
                    Fixed::ZERO,
                );
            } else {
                p.ellipse(
                    sc,
                    ring_r,
                    ring_r * pad_squash,
                    Color::rgba(255, 118, 42, 48),
                );
                p.ellipse(
                    sc,
                    ring_r * Fixed::HALF,
                    ring_r * Fixed::HALF * pad_squash,
                    Color::rgba(255, 186, 78, 58),
                );
                p.fill(
                    Rect::new(
                        sc.x - sr * Fixed::from_ratio(4, 5),
                        sc.y - sr,
                        sr * Fixed::from_ratio(8, 5),
                        sr * 2,
                    ),
                    Color::rgba(255, 112, 48, 248),
                    Fixed::ZERO,
                );
                let prog = (node.timer / Fixed::from_ratio(3, 2)).clamp(Fixed::ZERO, Fixed::ONE);
                p.soft_ring_ellipse(
                    sc,
                    ring_r,
                    ring_r * pad_squash,
                    Color::rgba(255, 206, 88, 220),
                    Fixed::from_int(3),
                );
                if prog > Fixed::ZERO {
                    p.ellipse(
                        sc,
                        ring_r * prog,
                        ring_r * prog * pad_squash,
                        Color::rgba(98, 236, 152, 92),
                    );
                }
                // Roaring silky 12-frame pixel flames licking off the burning server rack!
                let f_base = (clock_ms / 36) as usize;
                for (fi, dx) in [(-6i32, 0usize), (6, 5)].iter().enumerate() {
                    let fx = (sc.x.to_int() & !1) + dx.0;
                    let fy = (sc.y.to_int() & !1) - sr.to_int().max(10);
                    let f_idx = (f_base + dx.1 + fi) % crate::materials::FX_FLAME_FRAMES;
                    crate::materials::with_pixel_fx(
                        crate::materials::FX_FLAME_BASE + f_idx,
                        |tex| {
                            p.blit(
                                Rect::new(
                                    Fixed::from_int(fx - 10),
                                    Fixed::from_int(fy - 22),
                                    Fixed::from_int(20),
                                    Fixed::from_int(26),
                                ),
                                tex,
                            );
                        },
                    );
                }
            }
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
    let squash = Fixed::sin_deg(cam.pitch).max(Fixed::from_ratio(34, 100));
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
    let pad_squash = Fixed::sin_deg(cam.pitch).max(Fixed::from_ratio(34, 100));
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

    // 2. Feet-level player auras (Rollback Shield, Zen Lotus, Root Mode, Tainted Halo, Debt Overflow rings).
    let pbase = [fixed(sim.player.x), fixed(2.0), fixed(sim.player.y)];
    if let Some(pc) = project(cam, view, pbase) {
        if sim.active.rollback_shield_timer > Fixed::ZERO {
            let r = radius_px(cam, view, pbase, Fixed::from_int(92));
            let ry = r * pad_squash;
            p.ellipse(pc, r, ry, Color::rgba(72, 188, 255, 28));
            p.soft_ring_ellipse(
                pc,
                r,
                ry,
                Color::rgba(98, 224, 255, 215),
                Fixed::from_int(3),
            );
            let spin = ((clock_ms / 16) % 360) as i32;
            for k in 0..4i32 {
                let a = Fixed::from_int((spin + k * 90) % 360);
                let nx = ((pc.x + Fixed::cos_deg(a) * r).to_int() & !1) - 3;
                let ny = ((pc.y + Fixed::sin_deg(a) * ry).to_int() & !1) - 3;
                p.fill(
                    Rect::new(
                        Fixed::from_int(nx),
                        Fixed::from_int(ny),
                        Fixed::from_int(6),
                        Fixed::from_int(6),
                    ),
                    Color::rgba(210, 248, 255, 235),
                    Fixed::ZERO,
                );
            }
        }
        if sim.has_transformation(crate::data::TransformTag::SlackHeal)
            && sim.player.vx == Fixed::ZERO
            && sim.player.vy == Fixed::ZERO
        {
            // Rotating 8-petal golden Zen Capybara lotus mandala on the floor!
            let r = radius_px(cam, view, pbase, Fixed::from_int(68));
            let ry = r * pad_squash;
            p.ellipse(pc, r, ry, Color::rgba(255, 206, 68, 28));
            p.soft_ring_ellipse(
                pc,
                r,
                ry,
                Color::rgba(255, 214, 86, 200),
                Fixed::from_int(2),
            );
            p.soft_ring_ellipse(
                pc,
                r * Fixed::from_ratio(62, 100),
                ry * Fixed::from_ratio(62, 100),
                Color::rgba(255, 242, 168, 150),
                Fixed::from_int(2),
            );
            let spin = ((clock_ms / 18) % 360) as i32;
            for k in 0..8i32 {
                let a = Fixed::from_int((spin + k * 45) % 360);
                let px_o = pc.x + Fixed::cos_deg(a) * r * Fixed::from_ratio(86, 100);
                let py_o = pc.y + Fixed::sin_deg(a) * ry * Fixed::from_ratio(86, 100);
                let sx = (px_o.to_int() & !1) - 3;
                let sy = (py_o.to_int() & !1) - 3;
                p.fill(
                    Rect::new(
                        Fixed::from_int(sx),
                        Fixed::from_int(sy),
                        Fixed::from_int(6),
                        Fixed::from_int(6),
                    ),
                    if (k & 1) == 0 {
                        Color::rgba(255, 224, 102, 225)
                    } else {
                        Color::rgba(255, 248, 198, 200)
                    },
                    Fixed::ZERO,
                );
            }
        }
        if sim.active.root_mode_timer > Fixed::ZERO {
            let r = radius_px(cam, view, pbase, Fixed::from_int(42));
            p.soft_ring_ellipse(
                pc,
                r,
                r * pad_squash,
                Color::rgba(244, 88, 128, 205),
                Fixed::from_int(2),
            );
        }
        if sim.tainted {
            let r = radius_px(cam, view, pbase, Fixed::from_int(24));
            let spin = ((clock_ms / 18) % 360) as i32;
            p.soft_ring_ellipse(
                pc,
                r,
                r * pad_squash,
                Color::rgba(196, 62, 232, 155),
                Fixed::from_int(2),
            );
            for k in 0..3i32 {
                let a = Fixed::from_int((spin + k * 120) % 360);
                let pt = [
                    pbase[0] + Fixed::cos_deg(a) * Fixed::from_int(24),
                    Fixed::from_int(4),
                    pbase[2] + Fixed::sin_deg(a) * Fixed::from_int(24),
                ];
                if let Some(sp) = project(cam, view, pt) {
                    p.fill(
                        Rect::new(
                            Fixed::from_int((sp.x.to_int() & !1) - 2),
                            Fixed::from_int((sp.y.to_int() & !1) - 2),
                            Fixed::from_int(4),
                            Fixed::from_int(4),
                        ),
                        Color::rgba(248, 72, 168, 225),
                        Fixed::ZERO,
                    );
                }
            }
        }
        if sim.debt.pct >= 100 {
            let jx = Fixed::from_int(((clock_ms / 45) % 5) as i32 - 2);
            let r = radius_px(cam, view, pbase, Fixed::from_int(32));
            p.soft_ring_ellipse(
                Point::new(pc.x - jx, pc.y),
                r,
                r * pad_squash,
                Color::rgba(255, 48, 92, 195),
                Fixed::from_int(2),
            );
            p.soft_ring_ellipse(
                Point::new(pc.x + jx, pc.y),
                r * Fixed::from_ratio(112, 100),
                r * Fixed::from_ratio(112, 100) * pad_squash,
                Color::rgba(226, 56, 255, 165),
                Fixed::from_int(2),
            );
        }
    }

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

    // 4. GC Singularity black holes on the floor plane (silky 12-frame 30 FPS accretion vortex).
    let v_frame = ((clock_ms / 33) as usize) % crate::materials::FX_VORTEX_FRAMES;
    for bh in &sim.black_holes {
        if !bh.active || !sim.tower.live_at(bh.x, bh.y) {
            continue;
        }
        let base = [fixed(bh.x), fixed(2.0), fixed(bh.y)];
        if let Some(c) = project(cam, view, base)
            && on_screen(view, c)
        {
            let outer = radius_px(cam, view, base, fixed(bh.radius));
            let outer_y = (outer * pad_squash).max(Fixed::from_int(6));
            // Perspective-squashed violet gravity pull horizon + dim void field.
            p.ellipse(c, outer, outer_y, Color::rgba(32, 10, 58, 46));
            p.soft_ring_ellipse(
                c,
                outer,
                outer_y,
                Color::rgba(182, 92, 255, 168),
                Fixed::from_int(2),
            );
            // Animated 48x48 swirling pixel accretion vortex centered on the singularity!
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
            // Inward-spiraling 2x2 pixel debris stars pulled into the event horizon!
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
                    let col = if (k & 1) == 0 {
                        Color::rgba(255, 224, 118, 225)
                    } else {
                        Color::rgba(218, 134, 255, 210)
                    };
                    p.fill(
                        Rect::new(
                            Fixed::from_int(sp.x.to_int() & !1),
                            Fixed::from_int(sp.y.to_int() & !1),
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
    third_person: bool,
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
                let sz = Fixed::from_int(if overflow { 4 } else { 3 });
                p.fill(
                    Rect::new(sp.x - sz / 2, sp.y - sz / 2, sz, sz),
                    col,
                    Fixed::ZERO,
                );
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
        }
    }

    // 4. Pointer Bus high-voltage arcs between live bullets (O(16) bounded).
    for (ai, arc) in sim.pointer_arcs[..sim.pointer_arc_n].iter().enumerate() {
        let p0 = project(cam, view, [fixed(arc.x0), fixed(6.0), fixed(arc.y0)]);
        let p1 = project(cam, view, [fixed(arc.x1), fixed(6.0), fixed(arc.y1)]);
        if let (Some(a), Some(b)) = (p0, p1) {
            energy_tether(
                p,
                a,
                b,
                Color::rgba(72, 214, 255, 195),
                Color::rgba(242, 252, 255, 245),
                clock_ms,
                (ai as u32).wrapping_add(73),
            );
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
            if let Some(ps) = project(
                cam,
                view,
                [
                    fixed(sim.player.x),
                    Fixed::from_int(16),
                    fixed(sim.player.y),
                ],
            ) {
                energy_tether(
                    p,
                    ps,
                    gc,
                    Color::rgba(138, 184, 255, 96),
                    Color::rgba(196, 244, 255, 185),
                    clock_ms,
                    99,
                );
            }
            let r = radius_px(cam, view, gpos, Fixed::from_int(10))
                .clamp(Fixed::from_int(6), Fixed::from_int(14));
            let ro = r + Fixed::from_int(2);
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
        }
    }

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
            Color::rgba(92, 242, 255, 138)
        } else {
            Color::rgba(180, 224, 245, 76)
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

/// Fixed dashes leave the floor readable. They fill from the emitter out
/// as the beat approaches. Include off-camera emitters whose lanes enter
/// the view, but clip at the first wall just like the live shot.
fn clock_warnings(p: &mut ArenaPainter<'_, '_>, cam: Camera, view: Rect, sim: &crate::sim::Sim) {
    use crate::data::ClockPattern;
    let f = Fixed::from_int;
    for e in &sim.enemies {
        if !sim.tower.live_at(e.x, e.y) {
            continue;
        }
        let Some(pattern) = e.clock_warning() else {
            continue;
        };
        let progress = Fixed::ONE - e.attack_cd / ClockPattern::WARNING;
        let alpha = (181 + (progress * 72).to_int()) as u8;
        // Keep the line legible across a bright tile, a lit pool or a
        // dark passage without covering the gaps between dashes.
        let shade = Color::rgba(44, 12, 40, alpha - 44);
        let ink = match pattern {
            ClockPattern::Cross => Color::rgba(255, 165, 59, alpha),
            ClockPattern::Skew => Color::rgba(255, 96, 159, alpha),
        };
        let hot = Color::rgba(255, 238, 186, alpha);
        for dir in pattern.directions() {
            let reach = sim.clock_reach(e, dir, pattern);
            let [dx, dy] = dir;
            let point = |d| [e.x + dx * d, Fixed::ONE, e.y + dy * d];
            let mut d = e.radius + f(3);
            while d < reach {
                let end = (d + f(14) + progress * 13).min(reach);
                let tip = point(end);
                if !p.occluded(point((d + end) / 2))
                    && let Some((a, b)) = super::camera::project_segment(cam, view, point(d), tip)
                {
                    p.line(a, b, shade, f(4));
                    p.line(a, b, ink, f(2));
                    if d < f(40) || (d - progress * reach).abs() < f(24) {
                        p.disc(b, f(3), ink);
                        p.disc(b, f(1), hot);
                    }
                }
                d += f(40);
            }
        }
    }
}

fn intercept(sim: &crate::sim::Sim) -> Option<&Hazard> {
    sim.hazards
        .iter()
        .find(|h| matches!(h.kind, HazardKind::Intercept(_)))
}

/// Project the actual footprint, including the near edge when the target
/// crosses behind the camera. The bright arc counts down to impact.
fn intercept_ring(p: &mut ArenaPainter<'_, '_>, cam: Camera, view: Rect, h: &Hazard) {
    let f = Fixed::from_int;
    let point = |step: i32| {
        let a = f(step * 360) / 32;
        [
            h.x + h.radius * Fixed::sin_deg(a),
            Fixed::ZERO,
            h.y + h.radius * Fixed::cos_deg(a),
        ]
    };
    let left = (h.delay.clamp(Fixed::ZERO, h.total.max(Fixed::ZERO))
        / h.total.max(Fixed::from_bits(1))
        * 32)
        .to_int();
    let mut previous = point(0);
    for i in 1..=32 {
        let next = point(i);
        if let Some((a, b)) = super::camera::project_segment(cam, view, previous, next) {
            let color = if i <= left {
                Color::rgb(255, 228, 138)
            } else {
                Color::rgb(255, 73, 58)
            };
            p.line(a, b, Color::rgb(76, 19, 41), f(6));
            p.line(a, b, color, f(3));
        }
        previous = next;
    }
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

/// Ground-plane hazard telegraphs (painted strictly below 3D actors).
fn hazards_ground(p: &mut ArenaPainter<'_, '_>, cam: Camera, view: Rect, sim: &crate::sim::Sim) {
    let mut drawn = 0;
    for hazard in &sim.hazards {
        if !sim.tower.live_at(hazard.x, hazard.y) {
            continue;
        }
        if drawn >= 24 {
            break;
        }
        if hazard.palm || matches!(hazard.kind, HazardKind::Intercept(_) | HazardKind::Field(_)) {
            continue;
        }
        let base = [fixed(hazard.x), Fixed::ZERO, fixed(hazard.y)];
        let Some(center) = project(cam, view, base) else {
            continue;
        };
        if !on_screen(view, center) {
            continue;
        }
        drawn += 1;
        let r = radius_px(cam, view, base, fixed(hazard.radius));
        let left = if hazard.total > Fixed::ZERO {
            (hazard.delay / hazard.total).clamp(Fixed::ZERO, Fixed::ONE)
        } else {
            Fixed::ZERO
        };
        let progress = Fixed::ONE - left;
        let squash = Fixed::sin_deg(cam.pitch).max(Fixed::from_ratio(34, 100));
        if let Some(kind) = hazard.sky {
            let color = sky_color(kind);
            p.ellipse(
                center,
                r * progress,
                r * progress * squash,
                Color { a: 55, ..color },
            );
            let sh = r * (Fixed::from_ratio(3, 10) + progress * Fixed::from_ratio(6, 10));
            p.stain(
                center,
                sh,
                sh * squash * Fixed::from_ratio(8, 10),
                Color::rgb(12, 10, 14),
                progress,
                77,
            );
            // The damage footprint does not shrink. Keep its rim stationary
            // and warm it up as the payload descends, even on a grey floor.
            let heat = (progress * 90).to_int() as u8;
            p.pixel_ring_ellipse(
                center,
                r + Fixed::from_int(2),
                r * squash + Fixed::from_int(2),
                Color::rgba(73, 25, 44, 164),
                Fixed::from_int(4),
            );
            p.soft_ring_ellipse(
                center,
                r,
                r * squash,
                Color::rgba(255, 177 - heat, 82, 159 + heat),
                Fixed::from_int(2),
            );
        } else {
            let color = match hazard.kind {
                HazardKind::Spawn(_, elite) => {
                    if elite {
                        Color::rgba(220, 120, 240, 155)
                    } else {
                        Color::rgba(230, 90, 80, 145)
                    }
                }
                HazardKind::Explosion => Color::rgba(255, 160, 70, 170),
                HazardKind::Slam | HazardKind::Intercept(_) => Color::rgba(200, 160, 90, 155),
                HazardKind::Spore => Color::rgba(150, 220, 120, 145),
                HazardKind::BossRing => Color::rgba(220, 120, 240, 175),
                HazardKind::Laugh => Color::rgba(255, 214, 110, 170),
                HazardKind::Field(_) => continue,
            };
            let rr = r * (Fixed::from_ratio(3, 4) + left / 4);
            p.soft_ring_ellipse(center, rr, rr * squash, color, Fixed::from_int(3));
            p.ellipse(
                center,
                r * progress,
                r * progress * squash,
                Color { a: 50, ..color },
            );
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
    let squash = Fixed::sin_deg(cam.pitch).max(Fixed::from_ratio(34, 100));
    let mut drawn = 0;
    for hazard in &sim.hazards {
        if !sim.tower.live_at(hazard.x, hazard.y) {
            continue;
        }
        let intercept = matches!(hazard.kind, HazardKind::Intercept(_));
        if drawn >= 24 && !intercept {
            continue;
        }
        if hazard.sky.is_none() && !hazard.palm {
            continue;
        }
        let base = [fixed(hazard.x), Fixed::ZERO, fixed(hazard.y)];
        let Some(center) = project(cam, view, base) else {
            continue;
        };
        if !on_screen(view, center) {
            continue;
        }
        drawn += 1;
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
            if !p.occluded(pos)
                && let Some(obj) = project(cam, view, pos)
            {
                // A nearby payload should never obscure the entire landing zone.
                let size = if intercept {
                    (r / 2).min(Fixed::from_int(44))
                } else {
                    r * Fixed::from_ratio(8, 10)
                };
                let spin = fixed(hazard.x + hazard.y) + hazard.delay * 3;
                sky_shape(p, obj, size, kind, spin, clock_ms);
            }
        } else if hazard.palm && !p.occluded(base) {
            palm(
                p,
                center,
                r,
                squash,
                left,
                progress,
                fixed(hazard.x + hazard.y),
                clock_ms,
            );
        }
    }
}

/// Upright lacquer seal. Its brass collar and glowing pad stay readable as
/// the handle crosses the boss HUD, even in the smallest combat buffer.
fn audit_stamp(p: &mut ArenaPainter<'_, '_>, c: Point, s: Fixed) {
    let step = ((s.to_int() + 23) / 48 * 2).clamp(2, 4);
    let mut block = |x: i32, y: i32, w: i32, h: i32, color: Color| {
        p.fill(
            Rect::new(
                c.x + Fixed::from_int(x * step),
                c.y + Fixed::from_int(y * step),
                Fixed::from_int(w * step),
                Fixed::from_int(h * step),
            ),
            color,
            Fixed::ZERO,
        );
    };
    let ink = Color::rgb(49, 15, 42);
    let shade = Color::rgb(126, 23, 55);
    let red = Color::rgb(224, 38, 58);
    let coral = Color::rgb(255, 92, 85);
    let glint = Color::rgb(255, 235, 193);
    let brass = Color::rgb(247, 165, 66);
    // Stepped handle with a pale mark on the front.
    block(-4, -11, 8, 12, ink);
    block(-6, -9, 12, 6, ink);
    block(-3, -10, 6, 11, shade);
    block(-5, -8, 10, 4, shade);
    block(-4, -9, 7, 5, red);
    block(-3, -10, 5, 1, coral);
    block(-4, -9, 2, 3, coral);
    block(-4, -9, 1, 2, glint);
    block(-2, -4, 2, 4, red);
    block(-1, -9, 2, 3, glint);
    block(-1, -5, 2, 1, glint);
    block(-5, -1, 10, 3, ink);
    block(-4, 0, 8, 1, brass);
    block(-3, 0, 3, 1, glint);
    // Forged base and hot ink pad.
    block(-8, 2, 16, 8, ink);
    block(-10, 4, 20, 4, ink);
    block(-7, 3, 14, 3, shade);
    block(-9, 5, 18, 2, shade);
    block(-7, 3, 11, 2, red);
    block(-7, 3, 6, 1, coral);
    block(-9, 5, 18, 1, brass);
    block(-8, 5, 7, 1, glint);
    block(-7, 8, 14, 1, red);
    block(-6, 8, 10, 1, coral);
}

/// Falling payloads with crisp dark pixel outlines and bevel highlights.
fn sky_shape(
    p: &mut ArenaPainter<'_, '_>,
    c: Point,
    s: Fixed,
    kind: crate::sim::SkyKind,
    spin: Fixed,
    clock_ms: u64,
) {
    use crate::sim::SkyKind as K;
    let ink = Color::rgba(16, 14, 24, 240);
    let (sn, cs) = (Fixed::sin_rad(spin), Fixed::cos_rad(spin));
    match kind {
        K::Cleaver => {
            let o = Fixed::from_int(2);
            p.quad(
                [
                    Point::new(c.x - s - o, c.y - s - o),
                    Point::new(c.x + s + o, c.y - s * Fixed::from_ratio(6, 10) - o),
                    Point::new(
                        c.x + s * Fixed::from_ratio(8, 10) + o,
                        c.y + s * Fixed::from_ratio(6, 10) + o,
                    ),
                    Point::new(c.x - s - o, c.y + s * Fixed::from_ratio(6, 10) + o),
                ],
                ink,
            );
            p.quad(
                [
                    Point::new(c.x - s, c.y - s),
                    Point::new(c.x + s, c.y - s * Fixed::from_ratio(6, 10)),
                    Point::new(
                        c.x + s * Fixed::from_ratio(8, 10),
                        c.y + s * Fixed::from_ratio(6, 10),
                    ),
                    Point::new(c.x - s, c.y + s * Fixed::from_ratio(6, 10)),
                ],
                Color::rgb(206, 214, 228),
            );
            p.line(
                Point::new(c.x - s, c.y + s * Fixed::from_ratio(5, 10)),
                Point::new(
                    c.x + s * Fixed::from_ratio(8, 10),
                    c.y + s * Fixed::from_ratio(5, 10),
                ),
                Color::rgb(252, 254, 255),
                Fixed::from_int(2),
            );
            p.line(
                Point::new(c.x + s, c.y - s * Fixed::from_ratio(2, 10)),
                Point::new(c.x + s * 2, c.y - s * Fixed::from_ratio(4, 10)),
                ink,
                Fixed::from_int(6),
            );
            p.line(
                Point::new(c.x + s, c.y - s * Fixed::from_ratio(2, 10)),
                Point::new(c.x + s * 2, c.y - s * Fixed::from_ratio(4, 10)),
                Color::rgb(138, 86, 52),
                Fixed::from_int(3),
            );
        }
        K::Egg => {
            p.disc(c, s + Fixed::from_int(2), ink);
            p.disc(c, s, Color::rgb(240, 232, 206));
            p.disc(
                Point::new(
                    c.x - s * Fixed::from_ratio(3, 10),
                    c.y - s * Fixed::from_ratio(3, 10),
                ),
                s * Fixed::from_ratio(3, 10),
                Color::rgb(255, 255, 250),
            );
            for i in 0..3i32 {
                p.disc(
                    Point::new(
                        c.x + Fixed::from_int(i - 1) * s * Fixed::from_ratio(4, 10),
                        c.y + s * Fixed::from_ratio(3, 10),
                    ),
                    Fixed::from_int(2),
                    Color::rgb(180, 156, 114),
                );
            }
        }
        K::Boulder => {
            let o = Fixed::from_int(2);
            p.quad(
                [
                    Point::new(c.x - s - o, c.y - s * Fixed::from_ratio(4, 10)),
                    Point::new(c.x - s * Fixed::from_ratio(3, 10), c.y - s - o),
                    Point::new(
                        c.x + s * Fixed::from_ratio(8, 10) + o,
                        c.y - s * Fixed::from_ratio(6, 10) - o,
                    ),
                    Point::new(c.x + s + o, c.y + s * Fixed::from_ratio(5, 10) + o),
                ],
                ink,
            );
            p.quad(
                [
                    Point::new(c.x - s, c.y - s * Fixed::from_ratio(4, 10)),
                    Point::new(c.x - s * Fixed::from_ratio(3, 10), c.y - s),
                    Point::new(
                        c.x + s * Fixed::from_ratio(8, 10),
                        c.y - s * Fixed::from_ratio(6, 10),
                    ),
                    Point::new(c.x + s, c.y + s * Fixed::from_ratio(5, 10)),
                ],
                Color::rgb(148, 138, 128),
            );
            p.quad(
                [
                    Point::new(c.x + s, c.y + s * Fixed::from_ratio(5, 10)),
                    Point::new(c.x - s * Fixed::from_ratio(2, 10), c.y + s),
                    Point::new(c.x - s, c.y - s * Fixed::from_ratio(4, 10)),
                    Point::new(c.x - s * Fixed::from_ratio(3, 10), c.y - s),
                ],
                Color::rgb(104, 94, 86),
            );
            p.line(
                Point::new(
                    c.x - s * Fixed::from_ratio(4, 10),
                    c.y - s * Fixed::from_ratio(6, 10),
                ),
                Point::new(
                    c.x + s * Fixed::from_ratio(3, 10),
                    c.y + s * Fixed::from_ratio(4, 10),
                ),
                Color::rgb(54, 48, 44),
                Fixed::from_int(2),
            );
        }
        K::Sword => {
            p.line(
                Point::new(c.x - cs * s * 2, c.y - sn * s * 2),
                Point::new(c.x + cs * s * 2, c.y + sn * s * 2),
                ink,
                Fixed::from_int(6),
            );
            p.line(
                Point::new(c.x - cs * s * 2, c.y - sn * s * 2),
                Point::new(c.x + cs * s * 2, c.y + sn * s * 2),
                Color::rgb(228, 234, 246),
                Fixed::from_int(3),
            );
            p.line(
                Point::new(c.x - sn * s, c.y + cs * s),
                Point::new(c.x + sn * s, c.y - cs * s),
                ink,
                Fixed::from_int(6),
            );
            p.line(
                Point::new(c.x - sn * s, c.y + cs * s),
                Point::new(c.x + sn * s, c.y - cs * s),
                Color::rgb(226, 184, 88),
                Fixed::from_int(3),
            );
            p.disc(
                Point::new(c.x - cs * s * 2, c.y - sn * s * 2),
                s * Fixed::from_ratio(35, 100),
                Color::rgb(234, 194, 96),
            );
        }
        K::Calendar => {
            let area = Rect::new(c.x - s, c.y - s, s * 2, s * 2);
            p.fill(area, Color::rgb(245, 245, 240), Fixed::ZERO);
            p.fill(
                Rect::new(area.x, area.y, area.w, s * Fixed::from_ratio(5, 10)),
                Color::rgb(208, 56, 48),
                Fixed::ZERO,
            );
            p.border(area, ink, Fixed::from_int(2), Fixed::ZERO);
            for i in 0..3i32 {
                p.line(
                    Point::new(
                        area.x + s * Fixed::from_ratio(3, 10),
                        area.y + s + Fixed::from_int(i) * s * Fixed::from_ratio(4, 10),
                    ),
                    Point::new(
                        area.x + area.w - s * Fixed::from_ratio(3, 10),
                        area.y + s + Fixed::from_int(i) * s * Fixed::from_ratio(4, 10),
                    ),
                    Color::rgb(120, 120, 130),
                    Fixed::ONE,
                );
            }
        }
        K::StickyNote => {
            let area = Rect::new(c.x - s, c.y - s, s * 2, s * 2);
            p.fill(area, Color::rgb(255, 230, 120), Fixed::ZERO);
            p.border(area, ink, Fixed::from_int(2), Fixed::ZERO);
            p.quad(
                [
                    Point::new(
                        area.x + area.w - s * Fixed::from_ratio(6, 10),
                        area.y + area.h,
                    ),
                    Point::new(
                        area.x + area.w,
                        area.y + area.h - s * Fixed::from_ratio(6, 10),
                    ),
                    Point::new(area.x + area.w, area.y + area.h),
                    Point::new(
                        area.x + area.w - s * Fixed::from_ratio(6, 10),
                        area.y + area.h,
                    ),
                ],
                Color::rgb(220, 186, 74),
            );
            p.line(
                Point::new(c.x - s * Fixed::from_ratio(6, 10), c.y),
                Point::new(c.x + s * Fixed::from_ratio(6, 10), c.y),
                Color::rgb(150, 118, 38),
                Fixed::from_int(2),
            );
        }
        K::Ember => {
            // Blazing animated pixel fireball meteor with dancing flame trail & hot core!
            let f_idx = ((clock_ms / 36) as usize) % crate::materials::FX_FLAME_FRAMES;
            let fw = (((s * Fixed::from_ratio(22, 10)).to_int() + 1) & !1).clamp(18, 42);
            let fh = ((fw * 4 / 3) & !1).max(22);
            let cx = c.x.to_int() & !1;
            let cy = c.y.to_int() & !1;
            crate::materials::with_pixel_fx(crate::materials::FX_FLAME_BASE + f_idx, |tex| {
                p.blit(
                    Rect::new(
                        Fixed::from_int(cx - fw / 2),
                        Fixed::from_int(cy - fh + 6),
                        Fixed::from_int(fw),
                        Fixed::from_int(fh),
                    ),
                    tex,
                );
            });
            p.disc(c, s * Fixed::from_ratio(85, 100) + Fixed::from_int(2), ink);
            p.disc(c, s * Fixed::from_ratio(85, 100), Color::rgb(255, 118, 36));
            p.disc(c, s * Fixed::from_ratio(45, 100), Color::rgb(255, 242, 172));
        }
        K::CodeBlock => {
            let area = Rect::new(
                c.x - s,
                c.y - s * Fixed::from_ratio(8, 10),
                s * 2,
                s * Fixed::from_ratio(16, 10),
            );
            p.fill(area, Color::rgb(34, 38, 48), Fixed::ZERO);
            p.border(
                area,
                Color::rgb(112, 206, 255),
                Fixed::from_int(2),
                Fixed::ZERO,
            );
            for i in 0..3i32 {
                let w = s * Fixed::from_int(14 - (i * 5) % 9) / 10;
                p.line(
                    Point::new(
                        area.x + s * Fixed::from_ratio(3, 10),
                        area.y
                            + s * Fixed::from_ratio(4, 10)
                            + Fixed::from_int(i) * s * Fixed::from_ratio(4, 10),
                    ),
                    Point::new(
                        area.x + s * Fixed::from_ratio(3, 10) + w,
                        area.y
                            + s * Fixed::from_ratio(4, 10)
                            + Fixed::from_int(i) * s * Fixed::from_ratio(4, 10),
                    ),
                    Color::rgb(140, 232, 162),
                    Fixed::from_int(2),
                );
            }
        }
        K::AuditStamp => audit_stamp(p, c, s),
        K::Pager => {
            let area = Rect::new(
                c.x - s,
                c.y - s * Fixed::from_ratio(6, 10),
                s * 2,
                s * Fixed::from_ratio(12, 10),
            );
            p.fill(area, Color::rgb(52, 54, 62), Fixed::ZERO);
            p.border(area, ink, Fixed::from_int(2), Fixed::ZERO);
            p.fill(
                Rect::new(
                    area.x + s * Fixed::from_ratio(3, 10),
                    area.y + s * Fixed::from_ratio(3, 10),
                    s * Fixed::from_ratio(14, 10),
                    s * Fixed::from_ratio(5, 10),
                ),
                Color::rgb(142, 232, 134),
                Fixed::ZERO,
            );
            for i in 0..3i32 {
                p.fill(
                    Rect::new(
                        Fixed::from_int(
                            ((area.x
                                + s * Fixed::from_ratio(5, 10)
                                + Fixed::from_int(i) * s * Fixed::from_ratio(5, 10))
                            .to_int()
                                & !1)
                                - 2,
                        ),
                        Fixed::from_int(
                            ((area.y + area.h - s * Fixed::from_ratio(3, 10)).to_int() & !1) - 2,
                        ),
                        Fixed::from_int(4),
                        Fixed::from_int(4),
                    ),
                    Color::rgb(206, 210, 224),
                    Fixed::ZERO,
                );
            }
        }
    }
}

fn sky_color(kind: crate::sim::SkyKind) -> Color {
    use crate::sim::SkyKind as K;
    match kind {
        K::Cleaver | K::Sword => Color::rgb(210, 215, 225),
        K::Egg | K::Calendar => Color::rgb(245, 240, 220),
        K::Boulder => Color::rgb(150, 140, 130),
        K::StickyNote => Color::rgb(255, 230, 120),
        K::Ember => Color::rgb(255, 140, 60),
        K::CodeBlock => Color::rgb(120, 200, 255),
        K::Pager => Color::rgb(150, 220, 140),
        K::AuditStamp => Color::rgb(255, 70, 86),
    }
}

/// Two giant pixel-art palms slide in along a diameter and clap at the centre;
/// the warning is a pair of opposed edge lines plus squashed palm shadows. The
/// clap closes with perspective shockwave, pixel spark burst & merge-conflict bars.
#[allow(clippy::too_many_arguments)]
fn palm(
    p: &mut ArenaPainter<'_, '_>,
    center: Point,
    r: Fixed,
    squash: Fixed,
    left: Fixed,
    progress: Fixed,
    seed: Fixed,
    clock_ms: u64,
) {
    let a = seed * Fixed::from_ratio(7, 10);
    let (sn, cs) = (Fixed::sin_rad(a), Fixed::cos_rad(a));
    let perp = [-sn, cs];
    let warn = Color::rgba(255, 120, 160, 165);
    let ink = Color::rgba(24, 14, 22, 240);
    let skin_base = Color::rgb(236, 184, 148);
    let skin_hi = Color::rgb(252, 216, 186);
    let skin_sh = Color::rgb(196, 142, 108);
    for s in [-1i32, 1] {
        let off = Fixed::from_int(s) * r * Fixed::from_ratio(9, 10);
        let a1 = Point::new(
            center.x + perp[0] * off - cs * r,
            center.y + (perp[1] * off - sn * r) * squash,
        );
        let b1 = Point::new(
            center.x + perp[0] * off + cs * r,
            center.y + (perp[1] * off + sn * r) * squash,
        );
        p.line(a1, b1, warn, Fixed::from_int(3));
    }
    let slide = r * Fixed::from_ratio(12, 10) + left * r * Fixed::from_ratio(15, 10);
    for s in [-1i32, 1] {
        let cx = center.x + cs * slide * Fixed::from_int(s);
        let cy = center.y + sn * slide * Fixed::from_int(s) * squash;
        let hx = cx.to_int() & !1;
        let hy = cy.to_int() & !1;
        // Perspective-squashed palm shadow on the floor under the hand.
        p.stain(
            Point::new(cx, cy + r * Fixed::from_ratio(4, 10)),
            r * Fixed::from_ratio(7, 10),
            r * Fixed::from_ratio(4, 10) * squash,
            Color::rgb(12, 10, 14),
            progress,
            31,
        );
        let pw = (((r * Fixed::from_ratio(13, 10)).to_int() + 1) & !1).clamp(16, 48);
        let ph = (((r * Fixed::from_ratio(11, 10)).to_int() + 1) & !1).clamp(14, 42);
        let fw = ((pw / 5) & !1).max(4);
        let fh = ((ph * 7 / 10) & !1).max(8);
        // Dark-outlined stepped pixel-art fingers (4 fingers + thumb!)
        for f in 0..4i32 {
            let fx = hx - pw / 2 + f * (pw / 4) + 2;
            let fy = hy - ph / 2 - fh + if f == 0 || f == 3 { 4 } else { 0 };
            let f_h = fh - if f == 0 || f == 3 { 4 } else { 0 };
            p.fill(
                Rect::new(
                    Fixed::from_int(fx - 2),
                    Fixed::from_int(fy - 2),
                    Fixed::from_int(fw + 4),
                    Fixed::from_int(f_h + 4),
                ),
                ink,
                Fixed::ZERO,
            );
            p.fill(
                Rect::new(
                    Fixed::from_int(fx),
                    Fixed::from_int(fy),
                    Fixed::from_int(fw),
                    Fixed::from_int(f_h),
                ),
                skin_base,
                Fixed::ZERO,
            );
            p.fill(
                Rect::new(
                    Fixed::from_int(fx),
                    Fixed::from_int(fy),
                    Fixed::from_int((fw - 2).max(2)),
                    Fixed::from_int(4),
                ),
                skin_hi,
                Fixed::ZERO,
            );
        }
        // Dark-outlined pixel palm body + lit upper-left palm pad + lower shadow crease.
        let px0 = hx - pw / 2;
        let py0 = hy - ph / 2;
        p.fill(
            Rect::new(
                Fixed::from_int(px0 - 2),
                Fixed::from_int(py0 - 2),
                Fixed::from_int(pw + 4),
                Fixed::from_int(ph + 4),
            ),
            ink,
            Fixed::ZERO,
        );
        p.fill(
            Rect::new(
                Fixed::from_int(px0),
                Fixed::from_int(py0),
                Fixed::from_int(pw),
                Fixed::from_int(ph),
            ),
            skin_base,
            Fixed::ZERO,
        );
        p.fill(
            Rect::new(
                Fixed::from_int(px0 + 2),
                Fixed::from_int(py0 + 2),
                Fixed::from_int((pw - 6).max(4)),
                Fixed::from_int((ph / 2).max(4)),
            ),
            skin_hi,
            Fixed::ZERO,
        );
        p.fill(
            Rect::new(
                Fixed::from_int(px0),
                Fixed::from_int(py0 + ph - 4),
                Fixed::from_int(pw),
                Fixed::from_int(4),
            ),
            skin_sh,
            Fixed::ZERO,
        );
    }
    if progress > Fixed::from_ratio(85, 100) {
        let t = (progress - Fixed::from_ratio(85, 100)) * Fixed::from_int(7);
        let alpha = (t * 220).to_int().clamp(0, 255) as u8;
        let ring_r = r * (Fixed::ONE + t);
        p.soft_ring_ellipse(
            center,
            ring_r,
            ring_r * squash,
            Color::rgba(255, 140, 180, alpha),
            Fixed::from_int(5),
        );
        let imp_f = ((clock_ms / 28) as usize) % crate::materials::FX_IMPACT_FRAMES;
        let sz = (((r * Fixed::from_ratio(16, 10)).to_int() + 1) & !1).clamp(24, 56);
        crate::materials::with_impact_fx(false, imp_f, |tex| {
            p.blit_alpha(
                Rect::new(
                    Fixed::from_int((center.x.to_int() & !1) - sz / 2),
                    Fixed::from_int((center.y.to_int() & !1) - sz / 2),
                    Fixed::from_int(sz),
                    Fixed::from_int(sz),
                ),
                tex,
                alpha,
            );
        });
        conflict_bars(p, center, r, alpha);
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

    let squash = Fixed::sin_deg(cam.pitch).max(Fixed::from_ratio(34, 100));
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
        return Color::rgb(255, 66, 144);
    }
    if !from_player {
        return Color::rgb(240, 110, 110);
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
    let mut drawn = 0;
    let mut full = 0;
    for proj in &sim.projectiles {
        if !sim.tower.live_at(proj.x, proj.y) {
            continue;
        }
        if drawn >= 320 {
            break;
        }
        let base = [fixed(proj.x), fixed(6.0), fixed(proj.y)];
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
        let color = projectile_color(proj.style, proj.from_player);
        let r = radius_px(cam, view, base, fixed(proj.radius));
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
            ProjStyle::Laser | ProjStyle::CurveLaser | ProjStyle::BigOrb | ProjStyle::OomSupernova
        );
        if !lod_exempt && (r < Fixed::from_int(4) || full >= 96) {
            let sz = ((r.to_int() * 2) & !1).clamp(6, 12);
            let cx = (center.x.to_int() & !1) - sz / 2;
            let cy = (center.y.to_int() & !1) - sz / 2;
            p.fill(
                Rect::new(
                    Fixed::from_int(cx - 2),
                    Fixed::from_int(cy - 2),
                    Fixed::from_int(sz + 4),
                    Fixed::from_int(sz + 4),
                ),
                Color::rgba(10, 8, 18, 220),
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
            continue;
        }
        full += 1;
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
        // Crisp 2px-aligned ground contact shadow under every projectile.
        if let Some(ground) = project(cam, view, [fixed(proj.x), Fixed::ZERO, fixed(proj.y)]) {
            let sw = (((r * Fixed::from_ratio(16, 10)).to_int() + 1) & !1).clamp(6, 22);
            let sh = (((r * Fixed::from_ratio(6, 10)).to_int() + 1) & !1).clamp(2, 8);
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
            continue;
        }
        p.disc(
            center,
            r * Fixed::from_ratio(18, 10),
            Color { a: 30, ..color },
        );
        for seg in 0..3i32 {
            let f0 = Fixed::from_int(seg) * Fixed::from_ratio(8, 10);
            let f1 = f0 + Fixed::from_ratio(8, 10);
            let w =
                r * (Fixed::from_ratio(5, 10) - Fixed::from_int(seg) * Fixed::from_ratio(15, 100));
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
                // Two linked diamonds follow the projected flight direction.
                // A hollow link behind the bright core distinguishes the
                // seal from ordinary red orbs even at low world resolution.
                let size = r.clamp(Fixed::from_int(5), Fixed::from_int(18));
                let point = |u: i32, v: i32| {
                    Point::new(
                        center.x + (dir[0] * u + perp[0] * v) * size / 10,
                        center.y + (dir[1] * u + perp[1] * v) * size / 10,
                    )
                };
                let width = (size / 4).max(Fixed::from_int(2));
                for (x, c) in [(-14, Color::rgb(208, 108, 255)), (0, color)] {
                    let corners = [
                        point(x + 10, 0),
                        point(x, 8),
                        point(x - 10, 0),
                        point(x, -8),
                    ];
                    for edge in 0..4 {
                        p.line(corners[edge], corners[(edge + 1) % 4], c, width);
                    }
                }
                p.disc(
                    center,
                    (size / 3).max(Fixed::from_int(2)),
                    Color::rgb(255, 242, 210),
                );
            }
            ProjStyle::OomSupernova => {
                // Silky 12-frame 30 FPS 48x48 accretion vortex + pulsing golden shock halo!
                let pulse = (Fixed::sin_rad(proj.life * 16) + Fixed::ONE) * Fixed::HALF;
                let outer_r =
                    r * (Fixed::from_ratio(125, 100) + pulse * Fixed::from_ratio(22, 100));
                let sz = (((r * Fixed::from_ratio(29, 10)).to_int() + 1) & !1).clamp(32, 88);
                let sx = (center.x.to_int() & !1) - sz / 2;
                let sy = (center.y.to_int() & !1) - sz / 2;
                let vf = ((clock_ms / 33) as usize) % crate::materials::FX_VORTEX_FRAMES;
                p.soft_ring(
                    center,
                    outer_r,
                    Color::rgba(248, 198, 76, 210),
                    Fixed::from_int(2),
                );
                crate::materials::with_pixel_fx(crate::materials::FX_VORTEX_BASE + vf, |tex| {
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
                            r * (Fixed::ONE - Fixed::from_int(i) * Fixed::from_ratio(2, 10)),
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
                let mut prev = project(cam, view, [tail[0], fixed(6.0), tail[1]]).unwrap_or(center);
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
                let pulse =
                    Fixed::ONE + Fixed::sin_rad(proj.life * 10) * Fixed::from_ratio(15, 100);
                p.disc(center, r * pulse, Color { a: 170, ..color });
                p.disc(
                    center,
                    r * pulse * Fixed::from_ratio(5, 10),
                    Color::rgb(240, 220, 255),
                );
                for i in 0..3 {
                    let a =
                        proj.life * 6 + Fixed::from_int(i) * Fixed::PI * Fixed::from_ratio(2, 3);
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
                    let a =
                        proj.life * 5 + Fixed::from_int(i) * Fixed::PI * Fixed::from_ratio(2, 3);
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
                        Fixed::from_int((center.x - r * Fixed::from_ratio(36, 100)).to_int() & !1),
                        Fixed::from_int((center.y - r * Fixed::from_ratio(36, 100)).to_int() & !1),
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
                        Point::new(front.x + front.w - k * Fixed::from_ratio(6, 10), front.y),
                        Point::new(front.x + front.w, front.y),
                        Point::new(front.x + front.w, front.y + k * Fixed::from_ratio(6, 10)),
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
                        if dx.abs() > sum_r || dy.abs() > sum_r || dx * dx + dy * dy > sum_r * sum_r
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
                // 合并冲突: << | >> conflict badge, red incoming / green incoming
                // halves separated by a marker bar; the hit forks (bits 11).
                let k = r * Fixed::from_ratio(13, 10);
                p.fill(
                    Rect::new(
                        center.x - k,
                        center.y - k * Fixed::from_ratio(7, 10),
                        k,
                        k * Fixed::from_ratio(14, 10),
                    ),
                    Color::rgba(255, 120, 120, 90),
                    Fixed::ZERO,
                );
                p.fill(
                    Rect::new(
                        center.x,
                        center.y - k * Fixed::from_ratio(7, 10),
                        k,
                        k * Fixed::from_ratio(14, 10),
                    ),
                    Color::rgba(140, 240, 160, 90),
                    Fixed::ZERO,
                );
                for e in [-1i32, 1] {
                    let cx = center.x + Fixed::from_int(e) * k * Fixed::from_ratio(5, 10);
                    let d = Fixed::from_int(e) * k * Fixed::from_ratio(4, 10);
                    p.line(
                        Point::new(cx + d, center.y - k * Fixed::from_ratio(5, 10)),
                        Point::new(cx, center.y),
                        Color::rgb(255, 240, 240),
                        Fixed::from_int(2),
                    );
                    p.line(
                        Point::new(cx, center.y),
                        Point::new(cx + d, center.y + k * Fixed::from_ratio(5, 10)),
                        Color::rgb(255, 240, 240),
                        Fixed::from_int(2),
                    );
                }
                p.line(
                    Point::new(center.x, center.y - k * Fixed::from_ratio(8, 10)),
                    Point::new(center.x, center.y + k * Fixed::from_ratio(8, 10)),
                    Color::rgb(255, 255, 255),
                    Fixed::from_int(2),
                );
            }
            ProjStyle::CtrlF => {
                // Ctrl+F: a flying search box with a blinking caret and a
                // magnifier handle; the lock brackets live on the target itself.
                let k = r * Fixed::from_ratio(15, 10);
                let area = Rect::new(
                    center.x - k,
                    center.y - k * Fixed::from_ratio(5, 10),
                    k * 2,
                    k,
                );
                p.border(area, Color { a: 220, ..color }, Fixed::ONE, Fixed::ZERO);
                let blink = Fixed::sin_rad(proj.life * 12) > Fixed::ZERO;
                if blink {
                    p.line(
                        Point::new(center.x + k * Fixed::from_ratio(5, 10), area.y + Fixed::ONE),
                        Point::new(
                            center.x + k * Fixed::from_ratio(5, 10),
                            area.y + area.h - Fixed::ONE,
                        ),
                        color,
                        Fixed::ONE,
                    );
                }
                p.ring(
                    Point::new(center.x - k * Fixed::from_ratio(3, 10), center.y),
                    k * Fixed::from_ratio(3, 10),
                    color,
                    Fixed::ONE,
                );
                p.line(
                    Point::new(
                        center.x - k * Fixed::from_ratio(1, 10),
                        center.y + k * Fixed::from_ratio(2, 10),
                    ),
                    Point::new(
                        center.x + k * Fixed::from_ratio(2, 10),
                        center.y + k * Fixed::from_ratio(5, 10),
                    ),
                    color,
                    Fixed::from_int(2),
                );
            }
            ProjStyle::Rice => {
                // Rice grain: stretched along travel, white core.
                let l = r * Fixed::from_ratio(26, 10);
                let w = r * Fixed::from_ratio(8, 10);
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
                    let t = (Fixed::ONE - (f - Fixed::HALF).abs() * Fixed::from_ratio(16, 10))
                        .max(Fixed::from_ratio(18, 100));
                    let ri = r_out - (r_out - r_in) * t;
                    let rm = (r_out + ri) * Fixed::HALF;
                    let (sn, cs) = (Fixed::sin_rad(a), Fixed::cos_rad(a));
                    out_pts[i as usize] = Point::new(center.x + cs * r_out, center.y + sn * r_out);
                    mid_pts[i as usize] = Point::new(center.x + cs * rm, center.y + sn * rm);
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
                                center.x + wx * r * Fixed::from_ratio(16, 10) + dir[0] * r * flap,
                                center.y + wy * r * Fixed::from_ratio(16, 10) + dir[1] * r * flap,
                            ),
                            Point::new(
                                center.x + wx * r * Fixed::from_ratio(12, 10) - dir[0] * r * flap,
                                center.y + wy * r * Fixed::from_ratio(12, 10) - dir[1] * r * flap,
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
                            center.x - dir[0] * r * 2 - perp[0] * r * Fixed::from_ratio(2, 10),
                            center.y - dir[1] * r * 2 - perp[1] * r * Fixed::from_ratio(2, 10),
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
                // Needle: a thin long shaft with a bright eye.
                let l = r * Fixed::from_ratio(35, 10);
                p.line(
                    Point::new(center.x - dir[0] * l, center.y - dir[1] * l),
                    Point::new(center.x + dir[0] * l, center.y + dir[1] * l),
                    color,
                    Fixed::from_ratio(3, 2),
                );
                p.disc(center, Fixed::from_ratio(3, 2), Color::rgb(255, 255, 255));
            }
            ProjStyle::Ring => {
                // Ring bullet: hollow band with an inner white lip.
                p.ring(center, r, color, r * Fixed::from_ratio(5, 10));
                p.ring(
                    center,
                    r * Fixed::from_ratio(6, 10),
                    Color::rgba(255, 255, 255, 120),
                    Fixed::ONE,
                );
            }
            ProjStyle::BigOrb => {
                // Dark-outlined pulsing orb with luminous inner core & subtle outer aura.
                let pulse = Fixed::ONE + Fixed::sin_rad(proj.life * 8) * Fixed::from_ratio(12, 100);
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
                let w =
                    r * (Fixed::ONE + Fixed::sin_rad(proj.life * 30) * Fixed::from_ratio(3, 10));
                let a = Point::new(center.x - dir[0] * l, center.y - dir[1] * l);
                let b = Point::new(center.x + dir[0] * l, center.y + dir[1] * l);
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
            }
            ProjStyle::CurveLaser => {
                // Curve laser: undulating plasma ribbon with bright white core & animated beads!
                let l = fixed(60.0);
                let mut prev = center;
                for i in 1..=6i32 {
                    let f = Fixed::from_int(i) / 6;
                    let side =
                        Fixed::sin_rad(spin + f * Fixed::PI * 2) * r * Fixed::from_ratio(15, 10);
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
                // Shaft plus head, aligned with travel.
                let len = r * 3;
                let n = norm(dir);
                let tip = Point::new(center.x + n[0] * len, center.y + n[1] * len);
                let back = Point::new(center.x - n[0] * len, center.y - n[1] * len);
                p.line(back, tip, color, Fixed::from_int(2));
                p.disc(tip, r * Fixed::from_ratio(6, 10), color);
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
                    Fixed::from_int((center.x - r * Fixed::from_ratio(42, 100)).to_int() & !1),
                    Fixed::from_int((center.y - r * Fixed::from_ratio(46, 100)).to_int() & !1),
                    Fixed::from_int(2),
                    Fixed::from_int(2),
                ),
                Color::rgba(255, 255, 255, 235),
                Fixed::ZERO,
            );
        }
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
    for (pos, aim, arc, thrust, wide, color, t) in fx.swings() {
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
        let reach = if thrust { fixed(52.0) } else { fixed(36.0) };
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
                // Filled tapered spearhead energy blade + glowing white core lance!
                let body_col = Color {
                    a: (u16::from(alpha) * 78 / 100) as u8,
                    ..color
                };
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
            }
        } else {
            // Tapered filled crescent blade ribbon (`8` segments swelling smoothly from 0px tail
            // to blazing leading blade edge + razor white-hot outer arc + trailing pixel sparks).
            const SEGS: usize = 8;
            let half = arc / 2;
            let max_thick = reach
                * Fixed::from_ratio(if wide { 44 } else { 32 }, 100)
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
                for i in 0..SEGS {
                    // Progressive fade from wispy tail (segment 0) to blazing leading edge (segment 7).
                    let seg_pct = 28 + (i as u16 * 72) / SEGS as u16;
                    let body_a = (u16::from(alpha) * seg_pct / 135).min(235) as u8;
                    let core_a = (u16::from(alpha) * seg_pct / 100).min(255) as u8;
                    // Outer translucent colored blade swath
                    p.quad(
                        [in_pts[i], out_pts[i], out_pts[i + 1], in_pts[i + 1]],
                        Color { a: body_a, ..color },
                    );
                    // Blazing white-hot leading outer blade edge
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
                // Crisp outer leading edge line + 3 detached pixel sparks flying off the blade!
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
            }
        }
    }
}

/// Element bits: multi-tone embers, faceted ice diamonds, stepped volumetric smoke puffs, kill shards.
fn bits(p: &mut ArenaPainter<'_, '_>, cam: Camera, view: Rect, fx: &crate::view::arena::Fx) {
    let mut drawn = 0;
    for (pos, t, color, shape, rot) in fx.bits() {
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
                let sz = (((Fixed::from_int(4) + Fixed::from_int(8) * t).to_int() + 1) & !1)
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
                    center.x - co * r * Fixed::from_ratio(4, 10) - s * r * Fixed::from_ratio(6, 10),
                    center.y - s * r * Fixed::from_ratio(4, 10) + co * r * Fixed::from_ratio(6, 10),
                );
                let b2 = Point::new(
                    center.x - co * r * Fixed::from_ratio(4, 10) + s * r * Fixed::from_ratio(6, 10),
                    center.y - s * r * Fixed::from_ratio(4, 10) - co * r * Fixed::from_ratio(6, 10),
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
                let sz = (((Fixed::from_int(10) + Fixed::from_int(6) * t).to_int() + 1) & !1)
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
    }
}

/// Death collapse: the body flattens and spreads into a ground stain while shards fly.
fn deaths(p: &mut ArenaPainter<'_, '_>, cam: Camera, view: Rect, fx: &crate::view::arena::Fx) {
    let mut drawn = 0;
    for (pos, radius, color, t, seed) in fx.deaths() {
        if drawn >= 24 {
            break;
        }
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
        drawn += 1;
        let r = radius_px(cam, view, base, radius);
        let rx = r * (Fixed::ONE + (Fixed::ONE - t) * Fixed::from_ratio(6, 10));
        let ry = r * t * Fixed::from_ratio(7, 10);
        p.stain(center, rx, ry, color, t, seed);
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
    }
}

/// Spawn landing: a perspective-squashed dust ring for walkers, a rising mound for burrowers.
fn spawns(p: &mut ArenaPainter<'_, '_>, cam: Camera, view: Rect, fx: &crate::view::arena::Fx) {
    let squash = Fixed::sin_deg(cam.pitch).max(Fixed::from_ratio(34, 100));
    let mut drawn = 0;
    for (pos, burrow, color, t) in fx.spawns() {
        if drawn >= 24 {
            break;
        }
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
        drawn += 1;
        let r = radius_px(cam, view, base, fixed(12.0));
        let alpha = (t * 160).to_int().clamp(0, 255) as u8;
        if burrow {
            let rx = r * (Fixed::ONE - t) + Fixed::from_int(2);
            let ry = rx * squash * Fixed::from_ratio(75, 100);
            p.stain(center, rx, ry, color, t, 17);
        } else {
            let rx = r * (Fixed::ONE - t) + Fixed::from_int(2);
            p.soft_ring_ellipse(
                center,
                rx,
                rx * squash,
                Color { a: alpha, ..color },
                Fixed::from_int(3) * t + Fixed::ONE,
            );
        }
    }
}

/// Ground-layer enemy status footprints drawn strictly BELOW 3D actors:
/// chilled foes stand inside a perspective-squashed crystalline frost base rim,
/// burning foes stand over a flickering warm ember ring — zero flat stickers
/// plastered across 3D bellies!
fn statuses_ground(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &crate::sim::Sim,
    fx: &crate::view::arena::Fx,
    clock_ms: u64,
) {
    let mut drawn = 0;
    let squash = Fixed::sin_deg(cam.pitch).max(Fixed::from_ratio(30, 100));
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
            // Translucent frost puddle/rim gripping the chilled enemy's feet underneath its 3D body.
            p.ellipse(ground, r, ry, Color::rgba(92, 206, 255, 58));
            p.pixel_ring_ellipse(
                ground,
                r,
                ry,
                Color::rgba(176, 240, 255, 165),
                Fixed::from_int(2),
            );
            // 3 tiny 2px crystalline frost shards radiating cleanly along the floor perimeter.
            let gx0 = ground.x.to_int() & !1;
            let gy0 = ground.y.to_int() & !1;
            for k in 0..3i32 {
                let ang = Fixed::from_int((uid as i32 * 47 + k * 120) % 360);
                let sx = (gx0 + (Fixed::cos_deg(ang) * r).to_int()) & !1;
                let sy = (gy0 + (Fixed::sin_deg(ang) * ry).to_int()) & !1;
                p.fill(
                    Rect::new(
                        Fixed::from_int(sx - 2),
                        Fixed::from_int(sy),
                        Fixed::from_int(4),
                        Fixed::from_int(2),
                    ),
                    Color::rgba(226, 252, 255, 185),
                    Fixed::ZERO,
                );
            }
        }
        if e.burn > Fixed::ZERO {
            // Flickering warm ember base glow underneath burning feet.
            let flick = Fixed::sin_deg(Fixed::from_int((pulse_deg * 3 + uid as i32 * 37) % 360));
            let br = r * (Fixed::from_ratio(106, 100) + flick * Fixed::from_ratio(8, 100));
            let bry = (br * squash).max(Fixed::from_int(4));
            p.ellipse(ground, br, bry, Color::rgba(255, 96, 30, 56));
            p.pixel_ring_ellipse(
                ground,
                br,
                bry,
                Color::rgba(255, 178, 64, 145),
                Fixed::from_int(2),
            );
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
                let twinkle =
                    (Fixed::sin_deg(Fixed::from_int((phase * 2) % 360)) + Fixed::ONE) * Fixed::HALF;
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
                let sway =
                    (Fixed::sin_deg(Fixed::from_int((deg * 2 + k * 115 + uid as i32 * 29) % 360))
                        * Fixed::from_int(4))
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
    }
}

/// Boss spell-card circle: perspective-squashed concentric bands, radial ticks,
/// a rotating hexagram and radial light bars strictly BELOW the 3D Boss; fades
/// out with the phase announcement.
fn spells(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &crate::sim::Sim,
    fx: &crate::view::arena::Fx,
) {
    let squash = Fixed::sin_deg(cam.pitch).max(Fixed::from_ratio(34, 100));
    for (kind, phase, t) in fx.spells() {
        let Some(boss) = sim.enemies.iter().find(|e| e.alive && e.kind == kind) else {
            continue;
        };
        let base = [fixed(boss.x), Fixed::ZERO, fixed(boss.y)];
        let Some(center) = project(cam, view, base) else {
            continue;
        };
        if !on_screen(view, center) {
            continue;
        }
        let r = radius_px(cam, view, base, fixed(60 + i32::from(phase) * 10));
        let ry = r * squash;
        let alpha = (t * 200).to_int().clamp(0, 255) as u8;
        let color = Color::rgba(220, 120, 240, alpha);
        let rot = (Fixed::ONE - t) * 6 + Fixed::from_int(i32::from(phase));
        let rot_deg = rot * Fixed::from_int(180) / Fixed::PI;
        for f in [100i32, 72, 45] {
            p.soft_ring_ellipse(
                center,
                r * Fixed::from_int(f) / 100,
                ry * Fixed::from_int(f) / 100,
                color,
                Fixed::from_int(3) * t + Fixed::ONE,
            );
        }
        for i in 0..12i32 {
            let a = rot_deg * Fixed::from_ratio(5, 10) + Fixed::from_int(i * 30);
            let (sn, cs) = (Fixed::sin_deg(a), Fixed::cos_deg(a));
            p.line(
                Point::new(
                    center.x + cs * r * Fixed::from_ratio(9, 10),
                    center.y + sn * ry * Fixed::from_ratio(9, 10),
                ),
                Point::new(center.x + cs * r, center.y + sn * ry),
                color,
                Fixed::from_int(2),
            );
        }
        let mut prev = Point::new(
            center.x + Fixed::cos_rad(rot) * r * Fixed::from_ratio(6, 10),
            center.y + Fixed::sin_rad(rot) * ry * Fixed::from_ratio(6, 10),
        );
        for i in 1..=6i32 {
            let a = rot + Fixed::from_int(i) * Fixed::PI / 3;
            let pt = Point::new(
                center.x + Fixed::cos_rad(a) * r * Fixed::from_ratio(6, 10),
                center.y + Fixed::sin_rad(a) * ry * Fixed::from_ratio(6, 10),
            );
            p.line(
                prev,
                pt,
                Color {
                    a: alpha,
                    ..Color::rgb(255, 200, 255)
                },
                Fixed::from_int(2),
            );
            prev = pt;
        }
        for i in 0..8i32 {
            let a = rot_deg * Fixed::from_ratio(3, 10) + Fixed::from_int(i * 45);
            let (sn, cs) = (Fixed::sin_deg(a), Fixed::cos_deg(a));
            p.line(
                Point::new(
                    center.x + cs * r * Fixed::from_ratio(2, 10),
                    center.y + sn * ry * Fixed::from_ratio(2, 10),
                ),
                Point::new(
                    center.x + cs * r * Fixed::from_ratio(13, 10),
                    center.y + sn * ry * Fixed::from_ratio(13, 10),
                ),
                Color {
                    a: alpha / 2,
                    ..Color::rgb(255, 170, 255)
                },
                Fixed::from_int(4) * t + Fixed::ONE,
            );
        }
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
            let ry = r * Fixed::sin_deg(cam.pitch).max(Fixed::from_ratio(35, 100));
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
    let squash = Fixed::sin_deg(cam.pitch).max(Fixed::from_ratio(30, 100));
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
    let (s, c) = (Fixed::sin_deg(cam.yaw), Fixed::cos_deg(cam.yaw));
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
    if (!r.progress.enabled && !speech && signal.is_none())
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

fn health_bars(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &crate::sim::Sim,
    fx: &crate::view::arena::Fx,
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
}

/// Luminous borderless 2px voxel-grid pixel sparks & micro-streaks (replacing
/// giant black-outlined starburst stickers that clashed over actor feet/shadows!).
fn sparks(p: &mut ArenaPainter<'_, '_>, cam: Camera, view: Rect, fx: &crate::view::arena::Fx) {
    for (pos, t, color) in fx.sparks() {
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
    fx: &crate::view::arena::Fx,
) {
    let squash = Fixed::sin_deg(cam.pitch).max(Fixed::from_ratio(34, 100));
    for (pos, radius, t, color, kind) in fx.rings() {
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
            continue;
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
            continue;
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
            continue;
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
            continue;
        }
        if kind == 5 {
            // Pure theme-colored neon pixel shockwave (cinematics & transformation resonance).
            let blast_r = rp * grow;
            p.soft_ring_ellipse(
                center,
                blast_r,
                blast_r * squash,
                Color { a: alpha, ..color },
                Fixed::from_int(4),
            );
            let inner = blast_r * Fixed::from_ratio(70, 100);
            p.soft_ring_ellipse(
                center,
                inner,
                inner * squash,
                Color {
                    a: (u16::from(alpha) * 3 / 4) as u8,
                    ..color
                },
                Fixed::from_int(2),
            );
            continue;
        }
        if kind == 6 {
            // Ground-plane shockwave & momentary elemental heat flash for volumetric explosions!
            // (The sculpted 8-frame 64x64 rising fireball/smoke plume paints in `rings_airborne`.)
            let progress = Fixed::ONE - t;
            let blast_r = rp * (Fixed::from_ratio(42, 100) + progress * Fixed::from_ratio(78, 100));
            let ring_w = if t > Fixed::HALF {
                Fixed::from_int(4)
            } else {
                Fixed::from_int(2)
            };
            p.soft_ring_ellipse(
                center,
                blast_r,
                blast_r * squash,
                Color { a: alpha, ..color },
                ring_w,
            );
            if t > Fixed::from_ratio(62, 100) {
                let flash_f = (t - Fixed::from_ratio(62, 100)) * Fixed::from_ratio(100, 38);
                let flash_a = (flash_f * 95).to_int().clamp(0, 255) as u8;
                let fr = rp * Fixed::from_ratio(78, 100);
                p.ellipse(
                    center,
                    fr,
                    fr * squash,
                    Color {
                        a: flash_a,
                        ..color
                    },
                );
            }
            if t > Fixed::from_ratio(35, 100) {
                let inner_r = blast_r * Fixed::from_ratio(62, 100);
                p.pixel_ring_ellipse(
                    center,
                    inner_r,
                    inner_r * squash,
                    Color {
                        a: (u16::from(alpha) * 58 / 100) as u8,
                        ..Color::rgb(255, 244, 198)
                    },
                    Fixed::from_int(2),
                );
            }
            continue;
        }
        // Kind 0: Clean perspective-squashed circular shockwave ring (LevelUp, kills, weakpoints, pickups).
        let blast_r = rp * grow;
        p.soft_ring_ellipse(
            center,
            blast_r,
            blast_r * squash,
            Color { a: alpha, ..color },
            if radius >= fixed(30.0) {
                Fixed::from_int(3)
            } else {
                Fixed::from_int(2)
            },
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

    for (pos, radius, t, color, kind) in fx.rings() {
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
    }
}

fn chains(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    fx: &crate::view::arena::Fx,
    clock_ms: u64,
) {
    let jitter_tick = (clock_ms / 24) as u32;
    for (ci, (a, b, life)) in fx.chains().enumerate() {
        let (Some(a), Some(b)) = (
            project(cam, view, [a.x, fixed(8.0), a.y]),
            project(cam, view, [b.x, fixed(8.0), b.y]),
        ) else {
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
        // Three-layer crackling electric discharge: cobalt aura -> neon cyan -> blazing white core!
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
        let f_idx = ((Fixed::ONE - t) * Fixed::from_int(crate::materials::FX_IMPACT_FRAMES as i32))
            .to_int()
            .clamp(0, (crate::materials::FX_IMPACT_FRAMES - 1) as i32) as usize;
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
        if p.occluded(base) {
            continue;
        }
        let Some(center) = project(cam, view, base) else {
            continue;
        };
        if !on_screen(view, center) {
            continue;
        }
        let alpha = (t * 255).to_int().clamp(0, 255) as u8;
        let color = if number.heal {
            Color::rgb(150, 235, 160)
        } else if number.crit {
            Color::rgb(255, 210, 90)
        } else {
            Color::rgb(245, 240, 235)
        };
        let mut buf = [0u8; 12];
        let len = fmt_int(number.value, &mut buf);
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
            let px = if right + width + fixed(6.0) <= view.x + view.w {
                right
            } else {
                left
            };
            let px = px.round();
            let py = (center.y + pop_y - fixed(10.0) - (Fixed::ONE - t) * fixed(18.0)).round();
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
    let squash = Fixed::sin_deg(cam.pitch).max(Fixed::from_ratio(34, 100));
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
            continue;
        }
        let Some(obj) = project(cam, view, [pos.x, t * fixed(180.0), pos.y]) else {
            continue;
        };
        let glow = hue_rgb((t * 360).to_int().rem_euclid(360));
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
        p.fill(view, Color::rgba(255, 236, 190, a), Fixed::ZERO);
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
            yaw: Fixed::from_int(yaw),
            pitch: Fixed::from_int(40),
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
}
