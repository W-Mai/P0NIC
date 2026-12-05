//! Full-resolution vector ground: tiled arena floor, boundary, edge vignette and
//! soft actor shadows. Painted before the sprite-stack stage so the voxel actors
//! composite over it. Static paths only; no per-frame allocation.

use mirui::prelude::*;
use mirui_sprite_stack::Camera;

use crate::model::{Game, fixed};
use crate::sim::{ARENA_H, ARENA_W};
use crate::view::arena::camera::{is_flat, project, visible_half};
use crate::view::arena::floor;
use crate::view::arena::paint::ArenaPainter;

pub(super) const TILE: i32 = 80;
/// Slab shades as RGB triples so each slab can add a small hash jitter.
const SLAB_A: (i32, i32, i32) = (76, 68, 59);
const SLAB_B: (i32, i32, i32) = (66, 59, 51);
/// Flat fill used when quads are unsafe (past the 4K ceiling).
pub(super) const FLOOR_FLAT: Color = Color::rgb(71, 63, 55);
/// Dark rim left visible around each slab's inset face.
pub(super) const RIM: Color = Color::rgb(48, 41, 35);
pub(super) const GRID: Color = Color::rgb(56, 49, 42);
pub(super) const FLECK_DARK: Color = Color::rgba(50, 44, 37, 128);
pub(super) const FLECK_LIGHT: Color = Color::rgba(96, 87, 76, 128);
pub(super) const CRACK: Color = Color::rgb(36, 31, 27);
const EDGE: Color = Color::rgb(104, 90, 72);
const SHADOW: Color = Color::rgba(10, 8, 12, 90);
const SUN: [Fixed; 2] = [Fixed::from_int(5), Fixed::from_int(4)];

#[component]
pub struct ArenaGround {
    pub game: model!(Game),
}

#[view(component = ArenaGround, invalidation = Visual)]
pub fn paint_ground(game: model!(component.game, watch(revision)), paint: paint!()) {
    let view = paint.rect();
    let cam = game.fx.camera();
    let mut p = ArenaPainter::new(paint);

    if !is_flat(cam) {
        // Yaw or perspective shears the cells, so they go through the
        // projected floor: clipped polygons instead of screen rectangles.
        floor::projected_floor(&mut p, cam, view, game.fx.rig.blend());
    } else {
        // Visible world range (+margin) for the floor cells, grid and boundary.
        let half = visible_half(cam, view);
        let margin = Fixed::from_int(96);
        let aw = fixed(ARENA_W);
        let ah = fixed(ARENA_H);
        let x0 = (cam.center[0] - half[0] - margin).max(Fixed::ZERO);
        let x1 = (cam.center[0] + half[0] + margin).min(aw);
        let z0 = (cam.center[2] - half[1] - margin).max(Fixed::ZERO);
        let z1 = (cam.center[2] + half[1] + margin).min(ah);
        if x1 > x0 && z1 > z0 {
            // World-anchored slabs. With no yaw, world x maps to screen x and
            // world z to screen y without shear, so every slab is an
            // axis-aligned rectangle: plain rect fills, no quads and no
            // shoelace, which stays cheap and safe at any window size.
            let ix0 = x0.to_int() / TILE;
            let ix1 = (x1.to_int() + TILE - 1) / TILE;
            let iz0 = z0.to_int() / TILE;
            let iz1 = (z1.to_int() + TILE - 1) / TILE;
            for ix in ix0..ix1 {
                let wx0 = Fixed::from_int(ix * TILE).max(x0);
                // One unit of overlap hides the rasterizer's antialiasing seam;
                // the next slab paints over it.
                let wx1 = (Fixed::from_int((ix + 1) * TILE) + Fixed::ONE).min(x1);
                if wx1 <= wx0 {
                    continue;
                }
                for iz in iz0..iz1 {
                    let wz0 = Fixed::from_int(iz * TILE).max(z0);
                    let wz1 = (Fixed::from_int((iz + 1) * TILE) + Fixed::ONE).min(z1);
                    if wz1 <= wz0 {
                        continue;
                    }
                    let Some(rect) = screen_rect(cam, view, wx0, wx1, wz0, wz1) else {
                        continue;
                    };
                    if rect.w <= Fixed::ZERO || rect.h <= Fixed::ZERO {
                        continue;
                    }
                    slab_face(&mut p, rect, ix, iz);
                    slab_shade(&mut p, rect);
                    flecks(&mut p, cam, view, ix, iz, wx0, wx1, wz0, wz1, rect.w);
                    if cell_hash(ix, iz).is_multiple_of(8) {
                        crack(&mut p, cam, view, ix, iz, wx0, wx1, wz0, wz1);
                    }
                }
            }

            // Tile grid and boundary, clipped to the visible world range so segment
            // coordinates stay small enough for the fixed-point line rasterizer.
            let mut x = (x0.to_int() / TILE) * TILE;
            while x <= x1.to_int() {
                if let (Some(a), Some(b)) = (
                    project(cam, view, [fixed(x as f32), Fixed::ZERO, z0]),
                    project(cam, view, [fixed(x as f32), Fixed::ZERO, z1]),
                ) {
                    p.line(a, b, GRID, Fixed::ONE);
                }
                x += TILE;
            }
            let mut z = (z0.to_int() / TILE) * TILE;
            while z <= z1.to_int() {
                if let (Some(a), Some(b)) = (
                    project(cam, view, [x0, Fixed::ZERO, fixed(z as f32)]),
                    project(cam, view, [x1, Fixed::ZERO, fixed(z as f32)]),
                ) {
                    p.line(a, b, GRID, Fixed::ONE);
                }
                z += TILE;
            }
            // Boundary edges, only where the view reaches them.
            let edge = Fixed::from_int(3);
            if x0.is_zero()
                && let (Some(a), Some(b)) = (
                    project(cam, view, [Fixed::ZERO, Fixed::ZERO, z0]),
                    project(cam, view, [Fixed::ZERO, Fixed::ZERO, z1]),
                )
            {
                p.line(a, b, EDGE, edge);
            }
            if x1 >= aw
                && let (Some(a), Some(b)) = (
                    project(cam, view, [aw, Fixed::ZERO, z0]),
                    project(cam, view, [aw, Fixed::ZERO, z1]),
                )
            {
                p.line(a, b, EDGE, edge);
            }
            if z0.is_zero()
                && let (Some(a), Some(b)) = (
                    project(cam, view, [x0, Fixed::ZERO, Fixed::ZERO]),
                    project(cam, view, [x1, Fixed::ZERO, Fixed::ZERO]),
                )
            {
                p.line(a, b, EDGE, edge);
            }
            if z1 >= ah
                && let (Some(a), Some(b)) = (
                    project(cam, view, [x0, Fixed::ZERO, ah]),
                    project(cam, view, [x1, Fixed::ZERO, ah]),
                )
            {
                p.line(a, b, EDGE, edge);
            }
        }
    }

    // Actor shadows for exactly the visible set the stage renders (no floaters).
    for &uid in &game.fx.visible[..game.fx.visible_count] {
        let (x, y, radius, kind) = if uid == crate::view::arena::stage::PLAYER_UID {
            (
                game.sim.player.x,
                game.sim.player.y,
                game.sim.player.radius,
                crate::view::models::ModelKind::Player(game.sim.config.character),
            )
        } else {
            match game.sim.enemies.iter().find(|e| e.uid == uid && e.alive) {
                Some(e) => (
                    e.x,
                    e.y,
                    e.radius,
                    crate::view::models::ModelKind::Enemy(e.kind),
                ),
                None => continue,
            }
        };
        // Skip actors whose body the stage culls off-screen (head above the view).
        let model = crate::view::models::model(kind);
        let head = Fixed::from_int(i32::from(model.layers))
            * Fixed::from_ratio(model.stack.spacing_q8(), 256);
        if let Some(hp) = project(cam, view, [x, head, y])
            && hp.y < view.y - Fixed::from_int(16)
        {
            continue;
        }
        shadow(&mut p, cam, view, x, y, radius);
    }

    // Edge vignette (four soft bands).
    let band = Fixed::from_int(70);
    let vig = Color::rgba(8, 6, 10, 70);
    p.fill(Rect::new(view.x, view.y, view.w, band), vig, Fixed::ZERO);
    p.fill(
        Rect::new(view.x, view.y + view.h - band, view.w, band),
        vig,
        Fixed::ZERO,
    );
    p.fill(Rect::new(view.x, view.y, band, view.h), vig, Fixed::ZERO);
    p.fill(
        Rect::new(view.x + view.w - band, view.y, band, view.h),
        vig,
        Fixed::ZERO,
    );
}

fn shadow(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    x: Fixed,
    y: Fixed,
    radius: Fixed,
) {
    let r = radius;
    let base = [x, Fixed::ZERO, y];
    let Some(center) = project(cam, view, base) else {
        return;
    };
    let m = Fixed::from_int(64);
    if center.x < view.x - m
        || center.x > view.x + view.w + m
        || center.y < view.y - m
        || center.y > view.y + view.h + m
    {
        return;
    }
    // Radii along the camera's right and forward axes, so the disc foreshortens
    // the right way at any heading.
    let (s, c) = (Fixed::sin_deg(cam.yaw), Fixed::cos_deg(cam.yaw));
    let rx = project(cam, view, [base[0] + c * r, Fixed::ZERO, base[2] - s * r])
        .map(|q| (q.x - center.x).abs())
        .unwrap_or(r);
    let ry = project(cam, view, [base[0] + s * r, Fixed::ZERO, base[2] + c * r])
        .map(|q| (q.y - center.y).abs())
        .unwrap_or(r);
    p.ellipse(
        Point::new(center.x + SUN[0], center.y + SUN[1]),
        rx.max(Fixed::ONE),
        ry.max(Fixed::ONE),
        SHADOW,
    );
}

/// Screen rectangle of a world-space floor cell, clipped to the view. Exact
/// because the camera never yaws: x maps to screen x and z to screen y with no
/// shear, so the cell stays a rectangle.
fn screen_rect(
    cam: Camera,
    view: Rect,
    wx0: Fixed,
    wx1: Fixed,
    wz0: Fixed,
    wz1: Fixed,
) -> Option<Rect> {
    let a = project(cam, view, [wx0, Fixed::ZERO, wz0])?;
    let b = project(cam, view, [wx1, Fixed::ZERO, wz1])?;
    let x = a.x.min(b.x).max(view.x);
    let y = a.y.min(b.y).max(view.y);
    let right = a.x.max(b.x).min(view.x + view.w);
    let bottom = a.y.max(b.y).min(view.y + view.h);
    Some(Rect::new(x, y, right - x, bottom - y))
}

/// A slab's jittered shade, so no two neighbours read as the same flat swatch.
pub(super) fn slab_color(ix: i32, iz: i32) -> Color {
    let base = if (ix + iz) & 1 == 0 { SLAB_A } else { SLAB_B };
    // Per-slab jitter plus two coarser octaves: brightness drifts across the
    // floor without paying for large translucent fills every frame.
    let jitter =
        (cell_hash(ix, iz) & 7) as i32 - 3 + (cell_hash(ix / 3 + 91, iz / 3 - 57) % 7) as i32 - 3
            + (cell_hash(ix / 7 - 13, iz / 7 + 29) % 5) as i32
            - 2;
    let rgb = |c: i32| (c + jitter).clamp(0, 255) as u8;
    Color::rgb(rgb(base.0), rgb(base.1), rgb(base.2))
}

/// Slab face: the whole cell in its jittered shade.
fn slab_face(p: &mut ArenaPainter<'_, '_>, rect: Rect, ix: i32, iz: i32) {
    p.fill(rect, slab_color(ix, iz), Fixed::ZERO);
}

/// Shadow strips along the slab's bottom and right edges: a cheap bevel that
/// reads as light from the top-left.
fn slab_shade(p: &mut ArenaPainter<'_, '_>, rect: Rect) {
    let t = (rect.w / Fixed::from_int(20)).max(Fixed::ONE);
    p.fill(
        Rect::new(rect.x, rect.y + rect.h - t, rect.w, t),
        RIM,
        Fixed::ZERO,
    );
    p.fill(
        Rect::new(rect.x + rect.w - t, rect.y, t, rect.h - t),
        RIM,
        Fixed::ZERO,
    );
}

/// Two-segment crack across one slab, anchored to the cell hash.
#[allow(clippy::too_many_arguments)]
fn crack(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    ix: i32,
    iz: i32,
    wx0: Fixed,
    wx1: Fixed,
    wz0: Fixed,
    wz1: Fixed,
) {
    let h = cell_hash(ix + 7919, iz - 104_729);
    let at = |bits: u32| Fixed::from_ratio((bits & 0xFF) as i32, 256);
    let pts = [
        [
            wx0 + (wx1 - wx0) * at(h),
            Fixed::ZERO,
            wz0 + (wz1 - wz0) * at(h >> 8),
        ],
        [
            wx0 + (wx1 - wx0) * at(h >> 16),
            Fixed::ZERO,
            wz0 + (wz1 - wz0) * at(h >> 24),
        ],
        [
            wx0 + (wx1 - wx0) * at(h.rotate_left(5)),
            Fixed::ZERO,
            wz0 + (wz1 - wz0) * at(h.rotate_left(13)),
        ],
    ];
    let Some(mut prev) = project(cam, view, pts[0]) else {
        return;
    };
    for pt in &pts[1..] {
        let Some(next) = project(cam, view, *pt) else {
            return;
        };
        p.line(prev, next, CRACK, Fixed::ONE);
        prev = next;
    }
}

/// Deterministic flecks per slab: allocation-free grain whose size and tone
/// vary, so the floor has texture finer than the slabs. `cell_px` is the
/// slab's projected width, so sizes follow the window scale.
#[allow(clippy::too_many_arguments)]
fn flecks(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    ix: i32,
    iz: i32,
    wx0: Fixed,
    wx1: Fixed,
    wz0: Fixed,
    wz1: Fixed,
    cell_px: Fixed,
) {
    for k in 0..3 {
        let h = cell_hash(ix * 4 + k, iz);
        if h & 3 == 0 {
            continue;
        }
        let r = cell_px / Fixed::from_int(22 + ((h >> 16) % 28) as i32);
        if r < Fixed::ONE {
            continue;
        }
        let u = Fixed::from_ratio((h & 0xFF) as i32, 256);
        let v = Fixed::from_ratio(((h >> 8) & 0xFF) as i32, 256);
        let Some(pt) = project(
            cam,
            view,
            [wx0 + (wx1 - wx0) * u, Fixed::ZERO, wz0 + (wz1 - wz0) * v],
        ) else {
            continue;
        };
        if pt.x < view.x || pt.x > view.x + view.w || pt.y < view.y || pt.y > view.y + view.h {
            continue;
        }
        let tone = if (h >> 24) & 1 == 0 {
            FLECK_DARK
        } else {
            FLECK_LIGHT
        };
        p.fill(
            Rect::new(pt.x - r, pt.y - r, r * 2, r * 2),
            tone,
            Fixed::ZERO,
        );
    }
}

/// Deterministic per-cell hash for the floor flecks (no RNG, no allocation).
pub(super) fn cell_hash(ix: i32, iz: i32) -> u32 {
    let mut h = (ix as u32).wrapping_mul(0x9E37_79B9) ^ (iz as u32).wrapping_mul(0x85EB_CA6B);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h
}
