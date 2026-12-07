//! Full-resolution vector ground: tiled arena floor, boundary, edge vignette and
//! soft actor shadows. Painted before the sprite-stack stage so the voxel actors
//! composite over it. Static paths only; no per-frame allocation.

use core::cell::RefCell;

use mirui::prelude::*;
use mirui::ui::Theme;
use mirui_sprite_stack::Camera;

use crate::model::{Game, fixed};
use crate::sim::{ARENA_H, ARENA_W};
use crate::theme;
use crate::view::arena::camera::{is_flat, project, visible_half};
use crate::view::arena::floor;
use crate::view::arena::paint::ArenaPainter;

pub(super) const TILE: i32 = 80;
/// Slab shades as RGB triples so each slab can add a small hash jitter. Cool
/// slate, so the warm heroes, the gold light and every projectile read against
/// it, and so the floor sits in the same family as the interface.
const SLAB_A: (i32, i32, i32) = (74, 68, 112);
const SLAB_B: (i32, i32, i32) = (62, 57, 98);
/// Flat fill used when quads are unsafe (past the 4K ceiling).
pub(super) const FLOOR_FLAT: Color = Color::rgb(68, 62, 105);
/// Dark rim left visible around each slab's inset face.
pub(super) const RIM: Color = Color::rgb(40, 35, 68);
pub(super) const GRID: Color = Color::rgb(46, 41, 76);
pub(super) const FLECK_DARK: Color = Color::rgba(44, 38, 72, 128);
pub(super) const FLECK_LIGHT: Color = Color::rgba(104, 96, 150, 128);
pub(super) const CRACK: Color = Color::rgb(34, 29, 54);
const EDGE: Color = Color::rgb(136, 122, 196);
const SHADOW: Color = Color::rgba(10, 8, 12, 90);
const SUN: [Fixed; 2] = [Fixed::from_int(5), Fixed::from_int(4)];

#[component]
pub struct ArenaGround {
    pub game: model!(Game),
}

#[view(component = ArenaGround, invalidation = Visual)]
pub fn paint_ground(
    game: model!(component.game, watch(revision)),
    theme_res: res!(Theme),
    paint: paint!(),
) {
    let view = paint.rect();
    let cam = game.fx.camera();
    set_theme(game.sim.wave, game.sim.boss_uid.is_some(), &theme_res);
    let mut p = ArenaPainter::new(paint);

    if !is_flat(cam) {
        // Yaw or perspective shears the cells, so they go through the
        // projected floor: clipped polygons instead of screen rectangles.
        floor::projected_floor(&mut p, cam, view, game.fx.rig.blend(), game.clock_ms);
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
                    if cell_hash(ix, iz).is_multiple_of(12) {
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
                    p.line(a, b, theme().grid, Fixed::ONE);
                }
                x += TILE;
            }
            let mut z = (z0.to_int() / TILE) * TILE;
            while z <= z1.to_int() {
                if let (Some(a), Some(b)) = (
                    project(cam, view, [x0, Fixed::ZERO, fixed(z as f32)]),
                    project(cam, view, [x1, Fixed::ZERO, fixed(z as f32)]),
                ) {
                    p.line(a, b, theme().grid, Fixed::ONE);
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
                p.line(a, b, theme().edge, edge);
            }
            if x1 >= aw
                && let (Some(a), Some(b)) = (
                    project(cam, view, [aw, Fixed::ZERO, z0]),
                    project(cam, view, [aw, Fixed::ZERO, z1]),
                )
            {
                p.line(a, b, theme().edge, edge);
            }
            if z0.is_zero()
                && let (Some(a), Some(b)) = (
                    project(cam, view, [x0, Fixed::ZERO, Fixed::ZERO]),
                    project(cam, view, [x1, Fixed::ZERO, Fixed::ZERO]),
                )
            {
                p.line(a, b, theme().edge, edge);
            }
            if z1 >= ah
                && let (Some(a), Some(b)) = (
                    project(cam, view, [x0, Fixed::ZERO, ah]),
                    project(cam, view, [x1, Fixed::ZERO, ah]),
                )
            {
                p.line(a, b, theme().edge, edge);
            }
        }
    }

    // Lantern light around the player, then the ground residue, drifting light
    // spots and the theme's weather, under the cast.
    lantern(&mut p, cam, view, game.sim.player.x, game.sim.player.y);
    decals(&mut p, cam, view, &game.fx);
    spots(&mut p, cam, view, game.clock_ms);
    weather(&mut p, view, game.clock_ms);
    decor(&mut p, cam, view);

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

/// Lantern light around the player: warm washes stacked widest first, so the
/// eye has a pool to rest in and the floor falls away from it. Squashed by the
/// camera pitch, so it lies on the ground in the third-person view too.
fn lantern(p: &mut ArenaPainter<'_, '_>, cam: Camera, view: Rect, x: Fixed, y: Fixed) {
    let base = [x, Fixed::ZERO, y];
    let Some(center) = project(cam, view, base) else {
        return;
    };
    let squash = Fixed::sin_deg(cam.pitch).max(Fixed::from_ratio(3, 10));
    for (reach, a) in [(340, 4), (270, 5), (200, 6), (130, 8), (70, 10)] {
        let rx = radius_px(cam, view, base, Fixed::from_int(reach));
        if rx < Fixed::from_int(4) {
            continue;
        }
        let ry = rx * squash;
        p.fill(
            Rect::new(center.x - rx, center.y - ry, rx * 2, ry * 2),
            Color::rgba(255, 220, 160, a),
            ry,
        );
    }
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
    let t = theme();
    let base = if (ix + iz) & 1 == 0 {
        t.slab_a
    } else {
        t.slab_b
    };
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

/// Shadow strips along the slab's bottom and right edges, and a light lip
/// along the top and left: a cheap bevel that reads as light from the
/// top-left and gives every slab a face.
fn slab_shade(p: &mut ArenaPainter<'_, '_>, rect: Rect) {
    let t = (rect.w / Fixed::from_int(20)).max(Fixed::ONE);
    p.fill(
        Rect::new(rect.x, rect.y + rect.h - t, rect.w, t),
        theme().rim,
        Fixed::ZERO,
    );
    p.fill(
        Rect::new(rect.x + rect.w - t, rect.y, t, rect.h - t),
        theme().rim,
        Fixed::ZERO,
    );
    let light = Color {
        a: 70,
        ..theme().fleck_light
    };
    p.fill(Rect::new(rect.x, rect.y, rect.w, t), light, Fixed::ZERO);
    p.fill(
        Rect::new(rect.x, rect.y + t, t, (rect.h - t * 2).max(Fixed::ONE)),
        light,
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
    // A groove, not an ink line: the crack sits into the slab at partial
    // opacity, so a field of them reads as worn stone.
    let groove = Color {
        a: 110,
        ..theme().crack
    };
    for pt in &pts[1..] {
        let Some(next) = project(cam, view, *pt) else {
            return;
        };
        p.line(prev, next, groove, Fixed::ONE);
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
            theme().fleck_dark
        } else {
            theme().fleck_light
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

/// One ground theme: palette, seam style, boundary decor and weather. Cycled
/// every five waves; boss waves override with their own scarred ground.
#[derive(Clone, Copy)]
pub(super) struct GroundTheme {
    pub slab_a: (i32, i32, i32),
    pub slab_b: (i32, i32, i32),
    pub rim: Color,
    pub grid: Color,
    pub fleck_dark: Color,
    pub fleck_light: Color,
    pub crack: Color,
    pub edge: Color,
    pub flat: Color,
    pub void: Color,
    pub sky: [Color; 5],
    pub wall: Color,
    pub wall_cap: Color,
    pub skirt: Color,
    pub accent: Color,
    /// 0 straight seams, 1 offset brick courses.
    pub seam: u8,
    /// Boundary decor family.
    pub decor: u8,
    /// Weather family: 0 embers, 1 snow, 2 spores, 3 ash, 4 boss rain.
    pub weather: u8,
}

const EARTH: GroundTheme = GroundTheme {
    slab_a: SLAB_A,
    slab_b: SLAB_B,
    rim: RIM,
    grid: GRID,
    fleck_dark: FLECK_DARK,
    fleck_light: FLECK_LIGHT,
    crack: CRACK,
    edge: EDGE,
    flat: FLOOR_FLAT,
    void: Color::rgb(20, 17, 20),
    sky: [
        Color::rgb(14, 16, 28),
        Color::rgb(20, 22, 36),
        Color::rgb(28, 29, 44),
        Color::rgb(38, 36, 50),
        Color::rgb(52, 44, 54),
    ],
    wall: Color::rgb(46, 40, 36),
    wall_cap: Color::rgb(108, 94, 76),
    skirt: Color::rgb(30, 26, 27),
    accent: Color::rgb(104, 90, 72),
    seam: 0,
    decor: 0,
    weather: 0,
};

thread_local! {
    static GROUND: RefCell<GroundTheme> = const { RefCell::new(EARTH) };
}

pub(super) fn theme() -> GroundTheme {
    GROUND.with(|g| *g.borrow())
}

fn mix3(base: (i32, i32, i32), acc: Color, pct: i32) -> (i32, i32, i32) {
    let m = |b: i32, a: u8| (b * (100 - pct) + i32::from(a) * pct) / 100;
    (m(base.0, acc.r), m(base.1, acc.g), m(base.2, acc.b))
}

fn mixc(base: Color, acc: Color, pct: i32) -> Color {
    base.blend_with(acc, Fixed::from_ratio(pct, 100))
}

/// Pick the theme for the current wave and bake its palette from the shared
/// tokens, so every fifth wave reads as a different place.
pub(super) fn set_theme(wave: u32, boss: bool, t: &Theme) {
    let cycle = (wave.saturating_sub(1) / 5) % 4;
    let accent = match (boss, cycle) {
        (true, _) => t
            .resolve(theme::METER_BOSS)
            .blend_with(t.resolve(ColorToken::Primary), Fixed::from_ratio(1, 2)),
        (_, 1) => t.resolve(theme::TIER[1]),
        (_, 2) => t.resolve(ColorToken::Secondary),
        (_, 3) => t.resolve(theme::TIER[3]),
        _ => t.resolve(ColorToken::Outline),
    };
    let pct = if boss { 42 } else { 30 };
    let g = if boss || cycle > 0 {
        GroundTheme {
            slab_a: mix3(SLAB_A, accent, pct),
            slab_b: mix3(SLAB_B, accent, pct),
            rim: mixc(RIM, accent, pct / 2),
            grid: mixc(GRID, accent, pct),
            fleck_dark: mixc(FLECK_DARK, accent, pct / 2),
            fleck_light: mixc(FLECK_LIGHT, accent, pct),
            crack: mixc(CRACK, accent, pct / 3),
            edge: mixc(EDGE, accent, pct + 20),
            flat: mixc(FLOOR_FLAT, accent, pct),
            void: mixc(EARTH.void, accent, 12),
            sky: [
                mixc(EARTH.sky[0], accent, 10),
                mixc(EARTH.sky[1], accent, 12),
                mixc(EARTH.sky[2], accent, 14),
                mixc(EARTH.sky[3], accent, 16),
                mixc(EARTH.sky[4], accent, 20),
            ],
            wall: mixc(EARTH.wall, accent, pct),
            wall_cap: mixc(EARTH.wall_cap, accent, pct + 15),
            skirt: mixc(EARTH.skirt, accent, pct / 2),
            accent,
            seam: if boss { 1 } else { (cycle % 2) as u8 },
            decor: if boss { 4 } else { cycle as u8 },
            weather: if boss { 4 } else { cycle as u8 },
        }
    } else {
        EARTH
    };
    GROUND.with(|cell| *cell.borrow_mut() = g);
}

/// Ground residual decals: scorch stains, frost patches, electric scars.
fn decals(p: &mut ArenaPainter<'_, '_>, cam: Camera, view: Rect, fx: &crate::view::arena::Fx) {
    let mut drawn = 0;
    for (pos, radius, kind, life, seed) in fx.decals() {
        if drawn >= 20 {
            break;
        }
        let base = [pos.x, Fixed::ZERO, pos.y];
        let Some(center) = project(cam, view, base) else {
            continue;
        };
        if center.x < view.x
            || center.x > view.x + view.w
            || center.y < view.y
            || center.y > view.y + view.h
        {
            continue;
        }
        drawn += 1;
        crater(
            p,
            center,
            radius_px(cam, view, base, radius),
            kind,
            life,
            seed,
        );
    }
}

/// A blast crater that reads as a hole: dark pit with an inner shadow, a lit
/// rim on the light side and a darker lip opposite, jagged radial cracks sized
/// by the blast, settled debris with highlights, pulsing embers and a first-
/// second smoke wisp. Element variants swap the dressing, not the hole.
fn crater(p: &mut ArenaPainter<'_, '_>, c: Point, rx: Fixed, kind: u8, life: Fixed, seed: u32) {
    let ry = rx * Fixed::from_ratio(1, 2);
    let t = theme();
    let fade = life.clamp(Fixed::ZERO, Fixed::ONE);
    let a = |v: i32| (Fixed::from_int(v) * fade).to_int().clamp(0, 255) as u8;
    let pit = match kind {
        1 => Color::rgb(52, 68, 84),
        2 => Color::rgb(24, 26, 34),
        _ => Color::rgb(
            (t.slab_a.0 / 4) as u8,
            (t.slab_a.1 / 4) as u8,
            (t.slab_a.2 / 4) as u8,
        ),
    };
    // Irregular bowl: seeded lobes break the rounded silhouette; a lighter
    // floor patch sits bottom-right and an inner shadow crescent hugs the
    // top-left inside edge, so the pit reads as a bowl rather than a slab.
    let floor = Color::rgb(
        (t.slab_a.0 / 2 + 18).clamp(0, 255) as u8,
        (t.slab_a.1 / 2 + 16).clamp(0, 255) as u8,
        (t.slab_a.2 / 2 + 12).clamp(0, 255) as u8,
    );
    p.fill(
        Rect::new(
            c.x - rx * Fixed::from_ratio(72, 100),
            c.y - ry * Fixed::from_ratio(72, 100),
            rx * Fixed::from_ratio(144, 100),
            ry * Fixed::from_ratio(144, 100),
        ),
        Color { a: a(150), ..pit },
        ry * Fixed::from_ratio(72, 100),
    );
    for k in 0..4u32 {
        let ang = Fixed::from_int(((seed >> (k * 5)) % 360) as i32 + k as i32 * 90);
        let (sn, cs) = (Fixed::sin_deg(ang), Fixed::cos_deg(ang));
        let lx = c.x + cs * rx * Fixed::from_ratio(45, 100);
        let ly = c.y + sn * ry * Fixed::from_ratio(45, 100);
        let lr = rx
            * (Fixed::from_ratio(34, 100) + Fixed::from_int(((seed >> (k * 3)) % 12) as i32) / 100);
        p.fill(
            Rect::new(lx - lr, ly - lr * Fixed::from_ratio(1, 2), lr * 2, lr),
            Color { a: a(150), ..pit },
            lr * Fixed::from_ratio(1, 2),
        );
    }
    p.fill(
        Rect::new(
            c.x - rx * Fixed::from_ratio(10, 100),
            c.y - ry * Fixed::from_ratio(6, 100),
            rx * Fixed::from_ratio(78, 100),
            ry * Fixed::from_ratio(72, 100),
        ),
        Color { a: a(80), ..floor },
        ry * Fixed::from_ratio(36, 100),
    );
    p.arc(
        c,
        rx * Fixed::from_ratio(58, 100),
        Fixed::from_int(60),
        Fixed::from_int(200),
        Color {
            a: a(130),
            ..Color::rgb(6, 4, 8)
        },
        Fixed::from_int(4),
    );
    // Broken rim: light edge on the top-left outer side, dark edge bottom-right.
    let rim = match kind {
        1 => Color::rgb(210, 235, 250),
        2 => Color::rgb(150, 170, 210),
        _ => floor,
    };
    p.arc(
        c,
        rx * Fixed::from_ratio(95, 100),
        Fixed::from_int(70),
        Fixed::from_int(140),
        Color { a: a(180), ..rim },
        Fixed::from_int(3),
    );
    p.arc(
        c,
        rx * Fixed::from_ratio(95, 100),
        Fixed::from_int(150),
        Fixed::from_int(205),
        Color { a: a(150), ..rim },
        Fixed::from_int(3),
    );
    p.arc(
        c,
        rx * Fixed::from_ratio(95, 100),
        Fixed::from_int(250),
        Fixed::from_int(320),
        Color {
            a: a(150),
            ..Color::rgb(10, 8, 12)
        },
        Fixed::from_int(3),
    );
    p.arc(
        c,
        rx * Fixed::from_ratio(95, 100),
        Fixed::from_int(330),
        Fixed::from_int(385),
        Color {
            a: a(120),
            ..Color::rgb(10, 8, 12)
        },
        Fixed::from_int(3),
    );
    // Jagged tapered cracks: 2 px at the rim, thin at <=1.6r, 5-7 per crater.
    let cracks = 5 + (seed % 3) as i32;
    for k in 0..cracks {
        let ang = Fixed::from_int(((seed >> (k * 4)) % 360) as i32 + k * 53);
        let (sn, cs) = (Fixed::sin_deg(ang), Fixed::cos_deg(ang));
        let j1 = Fixed::from_int(((seed >> (k * 5)) % 21) as i32 - 10) / 100;
        let j2 = Fixed::from_int(((seed >> (k * 3)) % 21) as i32 - 10) / 100;
        let l = rx * (Fixed::from_int(13) + Fixed::from_int(((seed >> ((k * 6) % 32)) % 4) as i32))
            / 10;
        let p0 = Point::new(
            c.x + cs * rx * Fixed::from_ratio(9, 10),
            c.y + sn * ry * Fixed::from_ratio(9, 10),
        );
        let p1 = Point::new(
            c.x + (cs + j1) * rx * Fixed::from_ratio(115, 100),
            c.y + (sn - j1) * ry * Fixed::from_ratio(115, 100),
        );
        let p2 = Point::new(
            c.x + (cs + j2) * l,
            c.y + (sn - j2) * l * Fixed::from_ratio(1, 2),
        );
        let cc = Color {
            a: a(120),
            ..Color::rgb(14, 10, 14)
        };
        p.line(p0, p1, cc, Fixed::from_int(2));
        p.line(
            p1,
            p2,
            Color {
                a: a(90),
                ..Color::rgb(14, 10, 14)
            },
            Fixed::ONE,
        );
    }
    // Debris: mid floor tone irregular quads, light top edge, contact shadow.
    for k in 0..4u32 {
        let ang = Fixed::from_int(((seed >> (k * 6)) % 360) as i32 + k as i32 * 90);
        let (sn, cs) = (Fixed::sin_deg(ang), Fixed::cos_deg(ang));
        let d = Point::new(
            c.x + cs * rx * Fixed::from_ratio(108, 100),
            c.y + sn * ry * Fixed::from_ratio(108, 100),
        );
        let q = rx * Fixed::from_ratio(13, 100) + Fixed::ONE;
        let j = Fixed::from_int(((seed >> (k * 4)) % 9) as i32 - 4) / 100;
        p.disc(
            Point::new(d.x, d.y + q * Fixed::from_ratio(5, 10)),
            q * Fixed::from_ratio(8, 10),
            Color {
                a: a(80),
                ..Color::rgb(8, 6, 10)
            },
        );
        p.quad(
            [
                Point::new(d.x - q, d.y + q * j),
                Point::new(
                    d.x - q * Fixed::from_ratio(2, 10),
                    d.y - q * Fixed::from_ratio(6, 10),
                ),
                Point::new(d.x + q, d.y - q * j),
                Point::new(
                    d.x + q * Fixed::from_ratio(3, 10),
                    d.y + q * Fixed::from_ratio(5, 10),
                ),
            ],
            Color { a: a(170), ..floor },
        );
        p.line(
            Point::new(d.x - q, d.y + q * j),
            Point::new(
                d.x - q * Fixed::from_ratio(2, 10),
                d.y - q * Fixed::from_ratio(6, 10),
            ),
            Color { a: a(140), ..rim },
            Fixed::ONE,
        );
    }
    match kind {
        1 => {
            // Frost shard ring around the pale rim.
            for k in 0..6i32 {
                let ang = Fixed::from_int(k * 60 + (seed % 30) as i32);
                let (sn, cs) = (Fixed::sin_deg(ang), Fixed::cos_deg(ang));
                let d = Point::new(
                    c.x + cs * rx * Fixed::from_ratio(9, 10),
                    c.y + sn * ry * Fixed::from_ratio(9, 10),
                );
                let q = rx * Fixed::from_ratio(14, 100);
                p.quad(
                    [
                        Point::new(d.x + cs * q, d.y + sn * q),
                        Point::new(
                            d.x - sn * q * Fixed::from_ratio(5, 10),
                            d.y + cs * q * Fixed::from_ratio(5, 10),
                        ),
                        Point::new(d.x - cs * q, d.y - sn * q),
                        Point::new(
                            d.x + sn * q * Fixed::from_ratio(5, 10),
                            d.y - cs * q * Fixed::from_ratio(5, 10),
                        ),
                    ],
                    Color {
                        a: a(150),
                        ..Color::rgb(225, 245, 255)
                    },
                );
            }
        }
        2 => {
            // Vitrified glass: bright radial streaks that fade with the scar.
            for k in 0..5i32 {
                let ang = Fixed::from_int(k * 72 + (seed % 40) as i32);
                let (sn, cs) = (Fixed::sin_deg(ang), Fixed::cos_deg(ang));
                p.line(
                    Point::new(
                        c.x + cs * rx * Fixed::from_ratio(2, 10),
                        c.y + sn * ry * Fixed::from_ratio(2, 10),
                    ),
                    Point::new(
                        c.x + cs * rx * Fixed::from_ratio(9, 10),
                        c.y + sn * ry * Fixed::from_ratio(9, 10),
                    ),
                    Color {
                        a: a(170),
                        ..Color::rgb(220, 235, 255)
                    },
                    Fixed::ONE,
                );
            }
        }
        _ => {
            if seed.is_multiple_of(3) {
                // Arcane rune-ring crack: dashed circle plus an inner glyph.
                for k in 0..8i32 {
                    let a0 = Fixed::from_int(k * 45 + 8);
                    p.arc(
                        c,
                        rx * Fixed::from_ratio(6, 10),
                        a0,
                        a0 + Fixed::from_int(28),
                        Color {
                            a: a(140),
                            ..Color::rgb(200, 150, 255)
                        },
                        Fixed::ONE,
                    );
                }
                p.line(
                    Point::new(c.x - rx * Fixed::from_ratio(3, 10), c.y),
                    Point::new(c.x + rx * Fixed::from_ratio(3, 10), c.y),
                    Color {
                        a: a(140),
                        ..Color::rgb(200, 150, 255)
                    },
                    Fixed::ONE,
                );
                p.line(
                    Point::new(c.x, c.y - ry * Fixed::from_ratio(3, 10)),
                    Point::new(c.x, c.y + ry * Fixed::from_ratio(3, 10)),
                    Color {
                        a: a(140),
                        ..Color::rgb(200, 150, 255)
                    },
                    Fixed::ONE,
                );
            } else {
                // Embers pulse and die with the scar's life.
                for k in 0..3u32 {
                    let ang = Fixed::from_int(((seed >> (k * 4)) % 360) as i32 + k as i32 * 120);
                    let pulse = Fixed::from_ratio(5, 10)
                        + Fixed::sin_rad(fade * 20 + Fixed::from_int(k as i32 * 2))
                            * Fixed::from_ratio(4, 10);
                    let ea = (Fixed::from_int(160) * fade * pulse).to_int().clamp(0, 255) as u8;
                    let d = Point::new(
                        c.x + Fixed::cos_deg(ang) * rx * Fixed::from_ratio(5, 10),
                        c.y + Fixed::sin_deg(ang) * ry * Fixed::from_ratio(5, 10),
                    );
                    p.disc(
                        d,
                        Fixed::from_int(2),
                        Color {
                            a: ea,
                            ..Color::rgb(255, 150, 70)
                        },
                    );
                }
            }
        }
    }
    // First ~0.6 s: a few small translucent puffs rise and fade.
    if life > Fixed::from_ratio(9, 10) {
        let w = (life - Fixed::from_ratio(9, 10)) * 10;
        let rise = (Fixed::ONE - w) * rx * Fixed::from_ratio(8, 10);
        for k in 0..4u32 {
            let ox = Fixed::from_int(((seed >> (k * 4)) % 21) as i32 - 10) / 100;
            let pa = (w * 60).to_int().clamp(0, 255) as u8;
            let pr = rx * (Fixed::from_ratio(10, 100) + Fixed::from_int(k as i32) / 100);
            p.disc(
                Point::new(
                    c.x + ox * rx,
                    c.y - rise - Fixed::from_int(k as i32) * rx * Fixed::from_ratio(12, 100),
                ),
                pr,
                Color {
                    a: pa,
                    ..Color::rgb(130, 126, 134)
                },
            );
        }
    }
}

/// Three slow light spots drifting over the floor, tinted by the theme.
fn spots(p: &mut ArenaPainter<'_, '_>, cam: Camera, view: Rect, clock: u64) {
    let t = theme();
    for i in 0..2i32 {
        let ph = Fixed::from_ratio((clock % 17000) as i32, 17000) * Fixed::PI * 2
            + Fixed::from_int(i * 120);
        let wx = fixed(ARENA_W / 2) + Fixed::cos_deg(ph) * fixed(180.0);
        let wz = fixed(ARENA_H / 2) + Fixed::sin_deg(ph * Fixed::from_ratio(2, 3)) * fixed(140.0);
        let base = [wx, Fixed::ZERO, wz];
        let Some(center) = project(cam, view, base) else {
            continue;
        };
        if center.x < view.x
            || center.x > view.x + view.w
            || center.y < view.y
            || center.y > view.y + view.h
        {
            continue;
        }
        let rx = radius_px(cam, view, base, fixed(34.0));
        let ry = rx * Fixed::from_ratio(1, 2);
        let breath = Fixed::from_int(50) + Fixed::sin_rad(ph * 3) * Fixed::from_int(12);
        let glow = Color::rgb(
            (t.slab_a.0 + 26).clamp(0, 255) as u8,
            (t.slab_a.1 + 24).clamp(0, 255) as u8,
            (t.slab_a.2 + 20).clamp(0, 255) as u8,
        );
        // Rounded-rect fill: path fills ignore alpha, fills square it, so a
        // mid alpha lands as a faint warm patch instead of a solid stain.
        p.fill(
            Rect::new(center.x - rx, center.y - ry, rx * 2, ry * 2),
            Color {
                a: breath.to_int().clamp(0, 255) as u8,
                ..glow
            },
            ry,
        );
    }
}

/// Theme weather: embers rise, snow falls, spores drift, ash settles, boss rain.
pub(super) fn weather(p: &mut ArenaPainter<'_, '_>, view: Rect, clock: u64) {
    let t = theme();
    let span = (view.h.to_int() + 40) as u64;
    for i in 0..20i32 {
        let seed = (i as u64).wrapping_mul(7919).wrapping_add(104_729);
        let speed = 8 + seed % 19;
        let rise = ((clock / 1000).wrapping_mul(speed).wrapping_add(seed % 977) % span) as i32;
        let sway = Fixed::sin_rad(
            Fixed::PI * 2 * Fixed::from_ratio((clock % 5000) as i32, 5000)
                + Fixed::from_int(i * 17),
        ) * Fixed::from_int(12);
        let x = view.x + view.w * Fixed::from_ratio(((seed >> 8) % 1000) as i32, 1000) + sway;
        let (y, color, size) = match t.weather {
            1 => (
                view.y + Fixed::from_int(rise),
                Color::rgba(230, 240, 250, 90),
                Fixed::from_int(2),
            ),
            2 => (
                view.y + view.h - Fixed::from_int(rise) * Fixed::from_ratio(1, 2),
                Color::rgba(160, 220, 120, 70),
                Fixed::from_int(3),
            ),
            3 => (
                view.y + Fixed::from_int(rise),
                Color::rgba(120, 110, 100, 80),
                Fixed::from_int(2),
            ),
            4 => (
                view.y + Fixed::from_int(rise),
                Color::rgba(200, 180, 220, 60),
                Fixed::from_int(1),
            ),
            _ => (
                view.y + view.h - Fixed::from_int(rise),
                Color::rgba(255, 170, 90, 100),
                Fixed::from_int(2),
            ),
        };
        if t.weather == 4 {
            p.line(
                Point::new(x, y),
                Point::new(x - Fixed::from_int(3), y + Fixed::from_int(9)),
                color,
                Fixed::ONE,
            );
        } else {
            p.fill(Rect::new(x, y, size, size), color, Fixed::ZERO);
        }
    }
}

/// Boundary decor: posts, runes, mushrooms, banners or boss spikes along the
/// arena rim, every fourth tile inside the visible range.
fn decor(p: &mut ArenaPainter<'_, '_>, cam: Camera, view: Rect) {
    let t = theme();
    let half = visible_half(cam, view);
    let aw = fixed(ARENA_W);
    let ah = fixed(ARENA_H);
    let x0 = (cam.center[0] - half[0]).max(Fixed::ZERO);
    let x1 = (cam.center[0] + half[0]).min(aw);
    let z0 = (cam.center[2] - half[1]).max(Fixed::ZERO);
    let z1 = (cam.center[2] + half[1]).min(ah);
    let mut drawn = 0;
    let mut x = (x0.to_int() / (TILE * 4)) * (TILE * 4);
    while x <= x1.to_int() && drawn < 12 {
        for z in [z0, z1] {
            let Some(pt) = project(cam, view, [fixed(x as f32), Fixed::ZERO, z]) else {
                continue;
            };
            if pt.x < view.x || pt.x > view.x + view.w || pt.y < view.y || pt.y > view.y + view.h {
                continue;
            }
            drawn += 1;
            let s = radius_px(cam, view, [fixed(x as f32), Fixed::ZERO, z], fixed(6.0));
            match t.decor {
                1 => p.ring(pt, s, Color { a: 120, ..t.accent }, Fixed::ONE),
                2 => p.ellipse(
                    pt,
                    s,
                    s * Fixed::from_ratio(2, 3),
                    Color { a: 140, ..t.accent },
                ),
                3 => {
                    p.line(pt, Point::new(pt.x, pt.y - s * 3), t.edge, Fixed::ONE);
                    p.fill(
                        Rect::new(pt.x, pt.y - s * 3, s * 2, s),
                        Color { a: 160, ..t.accent },
                        Fixed::ZERO,
                    );
                }
                4 => {
                    p.line(
                        pt,
                        Point::new(pt.x - s, pt.y - s * 3),
                        t.edge,
                        Fixed::from_int(2),
                    );
                    p.line(
                        pt,
                        Point::new(pt.x + s, pt.y - s * 3),
                        t.edge,
                        Fixed::from_int(2),
                    );
                }
                _ => {
                    p.fill(
                        Rect::new(pt.x - s / 2, pt.y - s * 2, s, s * 2),
                        t.wall,
                        Fixed::ZERO,
                    );
                    p.fill(
                        Rect::new(pt.x - s, pt.y - s * 2 - s / 2, s * 2, s / 2),
                        t.wall_cap,
                        Fixed::ZERO,
                    );
                }
            }
        }
        x += TILE * 4;
    }
}

/// Widget-pixel radius of a world radius at a ground point.
fn radius_px(cam: Camera, view: Rect, base: [Fixed; 3], r: Fixed) -> Fixed {
    let (s, c) = (Fixed::sin_deg(cam.yaw), Fixed::cos_deg(cam.yaw));
    let edge = project(cam, view, [base[0] + c * r, Fixed::ZERO, base[2] - s * r]);
    let center = project(cam, view, base);
    match (edge, center) {
        (Some(e), Some(c0)) => (e.x - c0.x).abs().max(Fixed::ONE),
        _ => r.max(Fixed::ONE),
    }
}
