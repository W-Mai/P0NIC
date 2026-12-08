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

    let (bw, bh) = game.sim.world_bounds();
    if !is_flat(cam) {
        // Yaw or perspective shears the cells, so they go through the
        // projected floor: clipped polygons instead of screen rectangles.
        floor::projected_floor(
            &mut p,
            cam,
            view,
            game.fx.rig.blend(),
            [bw, bh],
            game.clock_ms,
        );
    } else {
        // Visible world range (+margin) for the floor cells, grid and boundary.
        let half = visible_half(cam, view);
        let margin = Fixed::from_int(96);
        let aw = fixed(bw);
        let ah = fixed(bh);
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
                    let full_cell =
                        wx1 - wx0 >= Fixed::from_int(TILE) && wz1 - wz0 >= Fixed::from_int(TILE);
                    let tower_floor = game.sim.tower.active.then_some(game.sim.tower.floor);
                    if full_cell {
                        if let Some(tile_rect) = unclipped_aligned_rect(
                            cam,
                            view,
                            wx0,
                            wx1 - Fixed::ONE,
                            wz0,
                            wz1 - Fixed::ONE,
                        ) {
                            slab_tile(&mut p, tile_rect, ix, iz, tower_floor);
                        }
                    } else {
                        slab_face(&mut p, rect, ix, iz);
                        slab_shade(&mut p, rect);
                        flecks(&mut p, cam, view, ix, iz, wx0, wx1, wz0, wz1, rect.w);
                        if cell_hash(ix, iz).is_multiple_of(12) {
                            crack(&mut p, cam, view, ix, iz, wx0, wx1, wz0, wz1);
                        }
                    }
                }
            }

            // Classic arena grid and boundary (Tower floors carry their own baked
            // architectural tile seams and extruded room walls).
            if !game.sim.tower.active {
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

    if game.sim.tower.active {
        tower_floor_overlay(
            &mut p,
            cam,
            view,
            &game.sim.tower,
            is_flat(cam),
            game.clock_ms,
        );
    }

    // Lantern light around the player, then the ground residue, drifting light
    // spots and the theme's weather, under the cast.
    lantern(&mut p, cam, view, game.sim.player.x, game.sim.player.y);
    decals(&mut p, cam, view, &game.fx);
    spots(&mut p, cam, view, game.clock_ms);
    weather(&mut p, view, game.clock_ms);
    if !game.sim.tower.active {
        decor(&mut p, cam, view);
    }

    // Actor & 3D furniture shadows for exactly the visible set the stage renders (no floaters).
    for &uid in &game.fx.visible[..game.fx.visible_count] {
        if (crate::view::arena::stage::PROP_UID_BASE..crate::view::arena::stage::PART_UID_BASE)
            .contains(&uid)
        {
            let slot = (uid - crate::view::arena::stage::PROP_UID_BASE) as usize;
            if let Some(prop) = game.sim.world_props.props.get(slot).filter(|p| p.active) {
                shadow(
                    &mut p,
                    cam,
                    view,
                    prop.x,
                    prop.y,
                    prop.radius * Fixed::from_ratio(11, 10),
                );
            }
            continue;
        }
        if (crate::view::arena::stage::PEDESTAL_PLINTH_UID_BASE
            ..crate::view::arena::stage::PROP_UID_BASE)
            .contains(&uid)
        {
            let slot = (uid - crate::view::arena::stage::PEDESTAL_PLINTH_UID_BASE) as usize;
            if let Some(ped) = game
                .sim
                .world_props
                .pedestals
                .get(slot)
                .filter(|p| p.active)
            {
                shadow(&mut p, cam, view, ped.x, ped.y, Fixed::from_int(26));
            }
            continue;
        }
        if (crate::view::arena::stage::PEDESTAL_REWARD_UID_BASE
            ..crate::view::arena::stage::PEDESTAL_PLINTH_UID_BASE)
            .contains(&uid)
        {
            continue;
        }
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

    // Edge vignette (four non-overlapping aligned bands scaled proportionally
    // so narrow mobile viewports never get oversized side curtains).
    let band = (view.w.min(view.h) / Fixed::from_int(14))
        .clamp(Fixed::from_int(20), Fixed::from_int(56))
        .floor();
    let vig = Color::rgba(8, 6, 10, 68);
    let vx = view.x.floor();
    let vy = view.y.floor();
    let vw = view.w.ceil();
    let vh = view.h.ceil();
    p.fill(Rect::new(vx, vy, vw, band), vig, Fixed::ZERO);
    p.fill(Rect::new(vx, vy + vh - band, vw, band), vig, Fixed::ZERO);
    let mid_h = (vh - band * 2).max(Fixed::ZERO);
    if mid_h > Fixed::ZERO {
        p.fill(Rect::new(vx, vy + band, band, mid_h), vig, Fixed::ZERO);
        p.fill(
            Rect::new(vx + vw - band, vy + band, band, mid_h),
            vig,
            Fixed::ZERO,
        );
    }
}

/// Render the active `48x32` Tight-Knit Open Office Floor tiles (Void masks,
/// room-themed zones, obsidian walls, translucent cyan Glass partitions, violet
/// Cracked secret walls, Laser & Vault gates, and 2D Blueprint circuit traces).
fn tower_floor_overlay(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    tower: &crate::sim::TowerState,
    blueprint_2d: bool,
    clock_ms: u64,
) {
    use crate::sim::{RoomKind, TOWER_COLS, TOWER_ROWS, TOWER_TILE, TileKind};

    let half = visible_half(cam, view);
    let reach_x = half[0].max(Fixed::from_int(720)) + Fixed::from_int(160);
    let reach_z = half[1].max(Fixed::from_int(520)) + Fixed::from_int(160);
    let c0 =
        ((cam.center[0] - reach_x).to_int() / TOWER_TILE).clamp(0, TOWER_COLS as i32 - 1) as usize;
    let c1 =
        ((cam.center[0] + reach_x).to_int() / TOWER_TILE).clamp(0, TOWER_COLS as i32 - 1) as usize;
    let r0 =
        ((cam.center[2] - reach_z).to_int() / TOWER_TILE).clamp(0, TOWER_ROWS as i32 - 1) as usize;
    let r1 =
        ((cam.center[2] + reach_z).to_int() / TOWER_TILE).clamp(0, TOWER_ROWS as i32 - 1) as usize;

    let pulse = ((clock_ms / 18) % 60) as i32;
    let glow_a = (150 + (30 - (pulse - 30).abs()) * 3).clamp(130, 240) as u8;
    // Top-down uses a 55° camera tilt so a 24u wall extrusion aligns
    // mathematically with 3D voxel furniture without obscuring actors behind it;
    // third-person lifts walls to full 44u corporate partitions.
    let wall_h = if blueprint_2d {
        Fixed::from_int(24)
    } else {
        Fixed::from_int(44)
    };
    let stripe_h = wall_h * Fixed::from_ratio(45, 100);
    let floor_wall_accent = match tower.floor {
        1 => Color::rgba(86, 152, 232, 165),
        2 => Color::rgba(72, 224, 178, 175),
        3 => Color::rgba(176, 112, 248, 175),
        4 => Color::rgba(238, 188, 86, 185),
        5 => Color::rgba(255, 114, 72, 200),
        _ => Color::rgba(232, 76, 255, 205),
    };
    let is_solid_wall = |col: usize, row: usize| -> bool {
        matches!(
            tower.tile(col, row),
            TileKind::WallSolid | TileKind::WallCracked
        )
    };

    for r in r0..=r1 {
        let wz0 = Fixed::from_int(r as i32 * TOWER_TILE);
        let wz1 = Fixed::from_int((r as i32 + 1) * TOWER_TILE);
        for c in c0..=c1 {
            let tk = tower.tile(c, r);
            let wx0 = Fixed::from_int(c as i32 * TOWER_TILE);
            let wx1 = Fixed::from_int((c as i32 + 1) * TOWER_TILE);
            let Some(q0) = project(cam, view, [wx0, Fixed::ZERO, wz0]) else {
                continue;
            };
            let Some(q1) = project(cam, view, [wx1, Fixed::ZERO, wz0]) else {
                continue;
            };
            let Some(q2) = project(cam, view, [wx1, Fixed::ZERO, wz1]) else {
                continue;
            };
            let Some(q3) = project(cam, view, [wx0, Fixed::ZERO, wz1]) else {
                continue;
            };
            // In flat top-down mode every tile is an axis-aligned rectangle; using
            // `p.fill` (quad: None) hits `SwRenderer`'s proper SourceOver alpha
            // blender so translucent room tints, shadows, and glass blend smoothly
            // over the baked `tower_floors.mirx` pixel-art floor textures.
            let flat_rect = |a: Point, b: Point| -> Rect {
                let x0 = a.x.min(b.x).floor();
                let y0 = a.y.min(b.y).floor();
                let x1 = a.x.max(b.x).ceil();
                let y1 = a.y.max(b.y).ceil();
                Rect::new(x0, y0, (x1 - x0).max(Fixed::ONE), (y1 - y0).max(Fixed::ONE))
            };
            let tile_rect = flat_rect(q0, q2);
            match tk {
                TileKind::Void => {
                    if blueprint_2d {
                        p.fill(tile_rect, Color::rgb(10, 12, 22), Fixed::ZERO);
                    } else {
                        p.quad([q0, q1, q2, q3], Color::rgb(10, 12, 22));
                    }
                }
                TileKind::Floor | TileKind::DoorOpen => {
                    if blueprint_2d {
                        if tower.floor >= 6
                            && ((c ^ r) + (clock_ms / 180) as usize).is_multiple_of(7)
                        {
                            p.fill(tile_rect, Color::rgba(218, 62, 245, 42), Fixed::ZERO);
                        }
                        let room_tint = tower
                            .rooms
                            .iter()
                            .take(usize::from(tower.room_count))
                            .find(|rm| rm.contains_tile(c, r))
                            .map(|rm| match rm.kind {
                                RoomKind::Atrium => Color::rgba(82, 128, 198, 22),
                                RoomKind::Vault => Color::rgba(255, 206, 86, 38),
                                RoomKind::CombatPantry => Color::rgba(62, 188, 168, 20),
                                RoomKind::CombatMeeting => Color::rgba(82, 134, 218, 20),
                                RoomKind::CombatCubicles => Color::rgba(116, 104, 172, 18),
                                RoomKind::Secret => Color::rgba(166, 98, 255, 42),
                                RoomKind::BossHall => Color::rgba(210, 56, 78, 34),
                            });
                        if let Some(tint) = room_tint {
                            p.fill(tile_rect, tint, Fixed::ZERO);
                        }
                        // Grounded soft shadow cast immediately south of solid walls.
                        if r > 0 && is_solid_wall(c, r - 1) {
                            let sh = Fixed::from_int(16);
                            if let Some(s2) = project(cam, view, [wx1, Fixed::ZERO, wz0 + sh]) {
                                p.fill(flat_rect(q0, s2), Color::rgba(6, 8, 16, 96), Fixed::ZERO);
                            }
                        }
                        if tk == TileKind::DoorOpen {
                            p.fill(tile_rect, Color::rgba(86, 224, 198, 36), Fixed::ZERO);
                            p.line(q0, q1, Color::rgba(118, 238, 198, 150), Fixed::from_int(2));
                            p.line(q3, q2, Color::rgba(118, 238, 198, 150), Fixed::from_int(2));
                        }
                    } else if tk == TileKind::DoorOpen {
                        p.line(q0, q1, Color::rgba(118, 238, 198, 170), Fixed::from_int(2));
                        p.line(q3, q2, Color::rgba(118, 238, 198, 170), Fixed::from_int(2));
                    }
                }
                TileKind::WallSolid => {
                    if blueprint_2d {
                        p.fill(tile_rect, Color::rgb(18, 20, 36), Fixed::ZERO);
                    } else {
                        p.quad([q0, q1, q2, q3], Color::rgb(18, 20, 36));
                    }
                    if let (Some(t0), Some(t1), Some(t2), Some(t3)) = (
                        project(cam, view, [wx0, wall_h, wz0]),
                        project(cam, view, [wx1, wall_h, wz0]),
                        project(cam, view, [wx1, wall_h, wz1]),
                        project(cam, view, [wx0, wall_h, wz1]),
                    ) {
                        let south_open = r + 1 >= TOWER_ROWS || !is_solid_wall(c, r + 1);
                        let east_open = c + 1 >= TOWER_COLS || !is_solid_wall(c + 1, r);
                        let west_open = c == 0 || !is_solid_wall(c - 1, r);
                        if !blueprint_2d {
                            if east_open {
                                p.quad([q1, q2, t2, t1], Color::rgb(28, 32, 54));
                            }
                            if west_open {
                                p.quad([q0, q3, t3, t0], Color::rgb(34, 38, 64));
                            }
                        }
                        if south_open {
                            if blueprint_2d {
                                p.fill(flat_rect(t3, q2), Color::rgb(30, 34, 58), Fixed::ZERO);
                            } else {
                                p.quad([q3, q2, t2, t3], Color::rgb(30, 34, 58));
                            }
                            if let (Some(sl), Some(sr)) = (
                                project(cam, view, [wx0, stripe_h, wz1]),
                                project(cam, view, [wx1, stripe_h, wz1]),
                            ) {
                                p.line(sl, sr, floor_wall_accent, Fixed::from_int(2));
                            }
                            p.line(q3, q2, Color::rgb(14, 16, 28), Fixed::from_int(2));
                        }
                        if blueprint_2d {
                            p.fill(flat_rect(t0, t2), Color::rgb(46, 52, 84), Fixed::ZERO);
                        } else {
                            p.quad([t0, t1, t2, t3], Color::rgb(46, 52, 84));
                        }
                        p.line(t0, t1, Color::rgba(92, 106, 158, 190), Fixed::ONE);
                        p.line(t3, t2, Color::rgba(116, 134, 192, 210), Fixed::from_int(2));
                    }
                }
                TileKind::WallGlass => {
                    // Extruded translucent cyan glass wall partition: Vault pedestals glow right through!
                    if blueprint_2d {
                        p.fill(tile_rect, Color::rgba(62, 196, 238, 52), Fixed::ZERO);
                    }
                    if let (Some(t0), Some(t1), Some(t2), Some(t3)) = (
                        project(cam, view, [wx0, wall_h, wz0]),
                        project(cam, view, [wx1, wall_h, wz0]),
                        project(cam, view, [wx1, wall_h, wz1]),
                        project(cam, view, [wx0, wall_h, wz1]),
                    ) {
                        if blueprint_2d {
                            p.fill(
                                flat_rect(t3, q2),
                                Color::rgba(76, 224, 255, 76),
                                Fixed::ZERO,
                            );
                            p.fill(
                                flat_rect(t0, t2),
                                Color::rgba(128, 238, 255, 104),
                                Fixed::ZERO,
                            );
                        }
                        p.line(q3, t2, Color::rgba(220, 252, 255, 145), Fixed::ONE);
                        p.line(q3, t3, Color::rgba(154, 242, 255, 210), Fixed::from_int(2));
                        p.line(q2, t2, Color::rgba(154, 242, 255, 210), Fixed::from_int(2));
                        p.line(t0, t1, Color::rgba(206, 252, 255, 225), Fixed::from_int(2));
                        p.line(t3, t2, Color::rgba(206, 252, 255, 235), Fixed::from_int(2));
                    }
                }
                TileKind::WallCracked => {
                    // Extruded breachable violet-amber cracked secret wall!
                    if blueprint_2d {
                        p.fill(tile_rect, Color::rgb(46, 28, 76), Fixed::ZERO);
                    } else {
                        p.quad([q0, q1, q2, q3], Color::rgb(46, 28, 76));
                    }
                    if let (Some(t0), Some(t1), Some(t2), Some(t3)) = (
                        project(cam, view, [wx0, wall_h, wz0]),
                        project(cam, view, [wx1, wall_h, wz0]),
                        project(cam, view, [wx1, wall_h, wz1]),
                        project(cam, view, [wx0, wall_h, wz1]),
                    ) {
                        if blueprint_2d {
                            p.fill(flat_rect(t3, q2), Color::rgb(56, 34, 92), Fixed::ZERO);
                            p.fill(flat_rect(t0, t2), Color::rgb(74, 46, 118), Fixed::ZERO);
                        } else {
                            p.quad([q3, q2, t2, t3], Color::rgb(56, 34, 92));
                            p.quad([t0, t1, t2, t3], Color::rgb(74, 46, 118));
                        }
                        p.line(
                            q3,
                            t2,
                            Color::rgba(218, 144, 255, glow_a),
                            Fixed::from_int(3),
                        );
                        p.line(
                            q2,
                            t3,
                            Color::rgba(255, 214, 118, glow_a),
                            Fixed::from_int(2),
                        );
                        p.line(
                            t0,
                            t2,
                            Color::rgba(202, 134, 255, glow_a),
                            Fixed::from_int(3),
                        );
                        p.line(
                            t1,
                            t3,
                            Color::rgba(255, 224, 148, glow_a),
                            Fixed::from_int(2),
                        );
                    }
                }
                TileKind::DoorLaser | TileKind::DoorVault => {
                    let is_vault = tk == TileKind::DoorVault;
                    let beam_col = if is_vault {
                        Color::rgba(255, 212, 86, glow_a)
                    } else {
                        Color::rgba(255, 92, 118, glow_a)
                    };
                    let wash_col = if is_vault {
                        Color::rgba(196, 54, 78, 128)
                    } else {
                        Color::rgba(238, 48, 76, 102)
                    };
                    if blueprint_2d {
                        p.fill(tile_rect, wash_col, Fixed::ZERO);
                    }
                    // Twin metallic emitter pylons + 3 stacked glowing laser beams
                    for frac in [25, 55, 85] {
                        let bh = wall_h * Fixed::from_ratio(frac, 100);
                        if let (Some(l), Some(r_pt)) = (
                            project(cam, view, [wx0, bh, (wz0 + wz1) / 2]),
                            project(cam, view, [wx1, bh, (wz0 + wz1) / 2]),
                        ) {
                            p.line(l, r_pt, beam_col, Fixed::from_int(3));
                        }
                        if let (Some(n_pt), Some(s_pt)) = (
                            project(cam, view, [(wx0 + wx1) / 2, bh, wz0]),
                            project(cam, view, [(wx0 + wx1) / 2, bh, wz1]),
                        ) {
                            p.line(n_pt, s_pt, beam_col, Fixed::from_int(2));
                        }
                    }
                    if let (Some(tl), Some(tr)) = (
                        project(cam, view, [wx0, wall_h, wz1]),
                        project(cam, view, [wx1, wall_h, wz1]),
                    ) {
                        p.line(q3, tl, Color::rgba(148, 162, 206, 225), Fixed::from_int(3));
                        p.line(q2, tr, Color::rgba(148, 162, 206, 225), Fixed::from_int(3));
                    }
                }
            }
        }
    }

    // 2D Blueprint Mode: subtle cyan under-floor secret circuits linking Atrium -> Vault -> Secret!
    if blueprint_2d && tower.room_count >= 5 {
        let (ax, ay) = tower.rooms[0].center_world();
        let (vx, vy) = tower.rooms[1].center_world();
        let (mx, my) = tower.rooms[3].center_world();
        let (sx, sy) = tower.rooms[4].center_world();
        let trace = Color::rgba(72, 224, 255, 72);
        if let (Some(a), Some(v)) = (
            project(cam, view, [ax, Fixed::ONE, ay]),
            project(cam, view, [vx, Fixed::ONE, vy]),
        ) {
            p.line(a, v, trace, Fixed::from_int(2));
        }
        if let (Some(m), Some(s)) = (
            project(cam, view, [mx, Fixed::ONE, my]),
            project(cam, view, [sx, Fixed::ONE, sy]),
        ) {
            p.line(m, s, Color::rgba(182, 118, 255, 86), Fixed::from_int(2));
        }
    }
}

/// Lantern light around the player: a single pre-baked smooth radial RGBA8888
/// glow blitted aligned to pixel boundaries (zero per-pixel SDF coverage and no
/// concentric banding). Squashed by camera pitch so it lies flat in 3D view too.
fn lantern(p: &mut ArenaPainter<'_, '_>, cam: Camera, view: Rect, x: Fixed, y: Fixed) {
    let base = [x, Fixed::ZERO, y];
    let Some(center) = project(cam, view, base) else {
        return;
    };
    let rx = radius_px(cam, view, base, Fixed::from_int(220));
    if rx < Fixed::from_int(4) {
        return;
    }
    let squash = Fixed::sin_deg(cam.pitch).max(Fixed::from_ratio(3, 10));
    let ry = (rx * squash).max(Fixed::from_int(2));
    let x0 = (center.x - rx).floor();
    let y0 = (center.y - ry).floor();
    let x1 = (center.x + rx).ceil();
    let y1 = (center.y + ry).ceil();
    let rect = Rect::new(x0, y0, x1 - x0, y1 - y0);
    let blitted = crate::materials::with_lantern_glow(|tex| {
        p.blit(rect, tex);
    })
    .is_some();
    if !blitted {
        p.fill(rect, Color::rgba(255, 220, 160, 16), ry);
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

/// Pixel-aligned screen rectangle of a full floor cell, left unclipped so tile
/// UVs never squash at viewport borders (`SwRenderer` clips to `view` cleanly
/// while hitting the aligned `blit_rgba::try_dda` scanline-reuse fast path).
fn unclipped_aligned_rect(
    cam: Camera,
    view: Rect,
    wx0: Fixed,
    wx1: Fixed,
    wz0: Fixed,
    wz1: Fixed,
) -> Option<Rect> {
    let a = project(cam, view, [wx0, Fixed::ZERO, wz0])?;
    let b = project(cam, view, [wx1, Fixed::ZERO, wz1])?;
    let x0 = a.x.min(b.x).floor();
    let y0 = a.y.min(b.y).floor();
    let x1 = a.x.max(b.x).ceil();
    let y1 = a.y.max(b.y).ceil();
    if x1 <= view.x || x0 >= view.x + view.w || y1 <= view.y || y0 >= view.y + view.h {
        return None;
    }
    let w = x1 - x0;
    let h = y1 - y0;
    if w <= Fixed::ZERO || h <= Fixed::ZERO {
        return None;
    }
    Some(Rect::new(x0, y0, w, h))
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

/// Blit one of the 8 baked pixel-art indigo-slate floor tiles tinted to the
/// current wave theme. Clean tiles (`0..4`) appear most often; weathered
/// cracked / conduit tiles (`4..8`) punctuate ~30% of slabs for organic variety.
fn slab_tile(p: &mut ArenaPainter<'_, '_>, rect: Rect, ix: i32, iz: i32, tower_floor: Option<u8>) {
    let h = cell_hash(ix, iz);
    if let Some(floor) = tower_floor {
        let variant = (h as usize) % crate::materials::TOWER_FLOOR_VARIANTS;
        if crate::materials::with_tower_floor_tile(floor, variant, |tex| {
            p.blit(rect, tex);
        })
        .is_some()
        {
            return;
        }
    }
    let variant = if (h % 10) < 7 {
        (h as usize) % 4
    } else {
        4 + ((h >> 4) as usize) % 4
    };
    let drawn = crate::materials::with_floor_tile(variant, theme().slab_a, |tex| {
        p.blit(rect, tex);
    })
    .is_some();
    if !drawn {
        slab_face(p, rect, ix, iz);
    }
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

/// Ground residual decals: scorch craters, frost patches, electric scars.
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
        let margin = Fixed::from_int(72);
        if center.x < view.x - margin
            || center.x > view.x + view.w + margin
            || center.y < view.y - margin
            || center.y > view.y + view.h + margin
        {
            continue;
        }
        drawn += 1;
        crater(p, cam, view, base, center, radius, kind, life, seed);
    }
}

/// Stroke a ground-plane arc in 3D world space so crater rims, inner shadows,
/// and rune rings lie flat on the arena floor at every camera pitch and yaw.
#[allow(clippy::too_many_arguments)]
fn ground_arc(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    base: [Fixed; 3],
    radius: Fixed,
    start_deg: i32,
    end_deg: i32,
    steps: i32,
    color: Color,
    width: Fixed,
) {
    if steps <= 0 || radius <= Fixed::ZERO || color.a == 0 {
        return;
    }
    let span = end_deg - start_deg;
    let mut prev: Option<Point> = None;
    for i in 0..=steps {
        let ang = Fixed::from_int(start_deg + span * i / steps);
        let pt = project(
            cam,
            view,
            [
                base[0] + Fixed::cos_deg(ang) * radius,
                Fixed::ZERO,
                base[2] + Fixed::sin_deg(ang) * radius,
            ],
        );
        if let (Some(a), Some(b)) = (prev, pt) {
            p.line(a, b, color, width);
        }
        prev = pt;
    }
}

/// A 3D-projected blast crater that lies flush on the arena floor in both
/// top-down (55° pitch) and third-person (22° perspective + yaw) views:
/// soft scorch wash, irregular recessed bowl, ground-plane rim bevels,
/// world-anchored fissures, 3D-elevated rubble / frost shards, and rising
/// world-Y smoke wisps.
#[allow(clippy::too_many_arguments)]
fn crater(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    base: [Fixed; 3],
    c: Point,
    world_r: Fixed,
    kind: u8,
    life: Fixed,
    seed: u32,
) {
    let fade = life.clamp(Fixed::ZERO, Fixed::ONE);
    if fade <= Fixed::ZERO {
        return;
    }
    // Project horizontal & forward ground axes using the live camera yaw and
    // perspective so ellipses foreshorten cleanly in both 2D top-down and 3D.
    let (sy, cy) = (Fixed::sin_deg(cam.yaw), Fixed::cos_deg(cam.yaw));
    let rx = project(
        cam,
        view,
        [base[0] + cy * world_r, Fixed::ZERO, base[2] - sy * world_r],
    )
    .map(|q| (q.x - c.x).abs())
    .unwrap_or_else(|| radius_px(cam, view, base, world_r));
    let squash = Fixed::sin_deg(cam.pitch).max(Fixed::from_ratio(28, 100));
    let ry = project(
        cam,
        view,
        [base[0] + sy * world_r, Fixed::ZERO, base[2] + cy * world_r],
    )
    .map(|q| (q.y - c.y).abs())
    .unwrap_or(rx * squash)
    .max(Fixed::ONE);
    if rx < Fixed::from_int(2) {
        return;
    }

    let t = theme();
    let a = |v: i32| (Fixed::from_int(v) * fade).to_int().clamp(0, 255) as u8;
    let pit = match kind {
        1 => Color::rgb(34, 56, 78),
        2 => Color::rgb(20, 20, 36),
        _ => Color::rgb(
            (t.slab_a.0 / 3).clamp(10, 48) as u8,
            (t.slab_a.1 / 3).clamp(10, 44) as u8,
            (t.slab_a.2 / 3).clamp(14, 56) as u8,
        ),
    };
    let floor = Color::rgb(
        (t.slab_a.0 * 7 / 10 + 10).clamp(0, 255) as u8,
        (t.slab_a.1 * 7 / 10 + 10).clamp(0, 255) as u8,
        (t.slab_a.2 * 7 / 10 + 12).clamp(0, 255) as u8,
    );
    let rim = match kind {
        1 => Color::rgb(196, 232, 252),
        2 => Color::rgb(156, 174, 236),
        _ => Color::rgb(
            (t.slab_a.0 + 26).clamp(0, 255) as u8,
            (t.slab_a.1 + 22).clamp(0, 255) as u8,
            (t.slab_a.2 + 24).clamp(0, 255) as u8,
        ),
    };

    // 1. Soft scorch/frost halo blending the blast into the slate floor.
    let wash = match kind {
        1 => Color::rgb(96, 168, 214),
        2 => Color::rgb(82, 74, 152),
        _ => Color::rgb(16, 12, 22),
    };
    p.ellipse(
        c,
        rx * Fixed::from_ratio(116, 100),
        ry * Fixed::from_ratio(116, 100),
        Color { a: a(42), ..wash },
    );

    // 2. Irregular recessed bowl (world-anchored lobes + deep inner pit).
    p.ellipse(
        c,
        rx * Fixed::from_ratio(86, 100),
        ry * Fixed::from_ratio(86, 100),
        Color { a: a(148), ..pit },
    );
    for k in 0..4u32 {
        let ang = Fixed::from_int(((seed >> (k * 5)) % 360) as i32 + k as i32 * 90);
        let (sn, cs) = (Fixed::sin_deg(ang), Fixed::cos_deg(ang));
        let lobe_r = world_r * Fixed::from_ratio(42, 100);
        if let Some(lp) = project(
            cam,
            view,
            [base[0] + cs * lobe_r, Fixed::ZERO, base[2] + sn * lobe_r],
        ) {
            let lr_frac = Fixed::from_ratio(34 + ((seed >> (k * 3)) % 12) as i32, 100);
            p.ellipse(lp, rx * lr_frac, ry * lr_frac, Color { a: a(126), ..pit });
        }
    }
    // Inner floor patch offset slightly toward the light-receiving side, plus
    // a deep shadow crescent along the top-left interior rim (all in 3D ground).
    if let Some(inner_c) = project(
        cam,
        view,
        [
            base[0] + world_r * Fixed::from_ratio(14, 100),
            Fixed::ZERO,
            base[2] + world_r * Fixed::from_ratio(12, 100),
        ],
    ) {
        p.ellipse(
            inner_c,
            rx * Fixed::from_ratio(52, 100),
            ry * Fixed::from_ratio(52, 100),
            Color { a: a(74), ..floor },
        );
    }
    p.ellipse(
        c,
        rx * Fixed::from_ratio(44, 100),
        ry * Fixed::from_ratio(44, 100),
        Color {
            a: a(92),
            ..Color::rgb(10, 8, 16)
        },
    );

    // Skip fine detail lines on tiny distant craters in 3D perspective.
    if rx < Fixed::from_int(7) {
        return;
    }

    let stroke_thick = (rx / Fixed::from_int(14)).clamp(Fixed::ONE, Fixed::from_int(3));
    let stroke_thin = (rx / Fixed::from_int(26)).clamp(Fixed::ONE, Fixed::from_int(2));

    // Inner depth shadow crescent along the far/left pit wall (flat on ground).
    ground_arc(
        p,
        cam,
        view,
        base,
        world_r * Fixed::from_ratio(62, 100),
        195,
        325,
        8,
        Color {
            a: a(140),
            ..Color::rgb(8, 6, 14)
        },
        stroke_thick,
    );

    // 3. Broken crater lip: sunlit stone bevel opposite the dark outer shadow.
    ground_arc(
        p,
        cam,
        view,
        base,
        world_r * Fixed::from_ratio(94, 100),
        20,
        105,
        6,
        Color { a: a(168), ..rim },
        stroke_thin,
    );
    ground_arc(
        p,
        cam,
        view,
        base,
        world_r * Fixed::from_ratio(96, 100),
        120,
        178,
        4,
        Color { a: a(132), ..rim },
        stroke_thin,
    );
    ground_arc(
        p,
        cam,
        view,
        base,
        world_r * Fixed::from_ratio(95, 100),
        205,
        290,
        6,
        Color {
            a: a(150),
            ..Color::rgb(12, 10, 18)
        },
        stroke_thin,
    );
    ground_arc(
        p,
        cam,
        view,
        base,
        world_r * Fixed::from_ratio(94, 100),
        305,
        355,
        4,
        Color {
            a: a(118),
            ..Color::rgb(12, 10, 18)
        },
        stroke_thin,
    );

    // 4. World-anchored tapered cracks radiating across the stone slabs.
    let cracks = 5 + (seed % 3) as i32;
    let crack_col = Color {
        a: a(148),
        ..Color::rgb(14, 10, 20)
    };
    let crack_tail = Color {
        a: a(98),
        ..Color::rgb(14, 10, 20)
    };
    for k in 0..cracks {
        let ang = Fixed::from_int(((seed >> (k * 4)) % 360) as i32 + k * 53);
        let (sn, cs) = (Fixed::sin_deg(ang), Fixed::cos_deg(ang));
        let j1 = Fixed::from_int(((seed >> (k * 5)) % 21) as i32 - 10) / 100;
        let j2 = Fixed::from_int(((seed >> (k * 3)) % 21) as i32 - 10) / 100;
        let reach = world_r * Fixed::from_ratio(132 + ((seed >> ((k * 6) % 32)) % 32) as i32, 100);
        let p0 = project(
            cam,
            view,
            [
                base[0] + cs * world_r * Fixed::from_ratio(82, 100),
                Fixed::ZERO,
                base[2] + sn * world_r * Fixed::from_ratio(82, 100),
            ],
        );
        let p1 = project(
            cam,
            view,
            [
                base[0] + (cs + j1) * world_r * Fixed::from_ratio(114, 100),
                Fixed::ZERO,
                base[2] + (sn - j1) * world_r * Fixed::from_ratio(114, 100),
            ],
        );
        let p2 = project(
            cam,
            view,
            [
                base[0] + (cs + j2) * reach,
                Fixed::ZERO,
                base[2] + (sn - j2) * reach,
            ],
        );
        if let (Some(a0), Some(a1)) = (p0, p1) {
            p.line(a0, a1, crack_col, stroke_thin);
            if let Some(a2) = p2 {
                p.line(a1, a2, crack_tail, Fixed::ONE);
            }
        }
    }

    // 5. Scattered 3D rubble chunks around the broken rim (base at y=0, lit
    //    crown raised along world +Y so they read as true 3D stones in third-person).
    for k in 0..4u32 {
        let ang = Fixed::from_int(((seed >> (k * 6)) % 360) as i32 + k as i32 * 90);
        let (sn, cs) = (Fixed::sin_deg(ang), Fixed::cos_deg(ang));
        let dist = world_r * Fixed::from_ratio(106 + ((seed >> (k * 2)) % 14) as i32, 100);
        let rx_w = base[0] + cs * dist;
        let rz_w = base[2] + sn * dist;
        let sz = (world_r * Fixed::from_ratio(13, 100)).max(Fixed::from_int(2));
        let h = (sz * Fixed::from_ratio(9, 10)).max(Fixed::from_int(2));
        let (Some(b0), Some(b1), Some(b2), Some(top)) = (
            project(
                cam,
                view,
                [rx_w - sz, Fixed::ZERO, rz_w + sz * Fixed::from_ratio(4, 10)],
            ),
            project(
                cam,
                view,
                [rx_w + sz, Fixed::ZERO, rz_w + sz * Fixed::from_ratio(3, 10)],
            ),
            project(
                cam,
                view,
                [rx_w + sz * Fixed::from_ratio(2, 10), Fixed::ZERO, rz_w - sz],
            ),
            project(
                cam,
                view,
                [
                    rx_w - sz * Fixed::from_ratio(2, 10),
                    h,
                    rz_w - sz * Fixed::from_ratio(2, 10),
                ],
            ),
        ) else {
            continue;
        };
        if let Some(sh) = project(
            cam,
            view,
            [
                rx_w + sz * Fixed::from_ratio(4, 10),
                Fixed::ZERO,
                rz_w + sz * Fixed::from_ratio(5, 10),
            ],
        ) {
            let sr = (rx * Fixed::from_ratio(10, 100)).max(Fixed::ONE);
            p.ellipse(
                sh,
                sr,
                (sr * squash).max(Fixed::ONE),
                Color {
                    a: a(84),
                    ..Color::rgb(8, 6, 12)
                },
            );
        }
        p.quad([b0, top, b2, b1], Color { a: a(188), ..floor });
        p.line(b0, top, Color { a: a(158), ..rim }, Fixed::ONE);
    }

    // 6. Element-specific dressing (all projected in 3D world space).
    match kind {
        1 => {
            // Frost: raised crystalline ice shards around the rim + cool inner sheen.
            p.ellipse(
                c,
                rx * Fixed::from_ratio(58, 100),
                ry * Fixed::from_ratio(58, 100),
                Color {
                    a: a(48),
                    ..Color::rgb(176, 232, 255)
                },
            );
            for k in 0..6i32 {
                let ang = Fixed::from_int(k * 60 + (seed % 30) as i32);
                let (sn, cs) = (Fixed::sin_deg(ang), Fixed::cos_deg(ang));
                let bx = base[0] + cs * world_r * Fixed::from_ratio(88, 100);
                let bz = base[2] + sn * world_r * Fixed::from_ratio(88, 100);
                let w = (world_r * Fixed::from_ratio(12, 100)).max(Fixed::from_int(2));
                let spike_h = (world_r * Fixed::from_ratio(24, 100)).max(Fixed::from_int(3));
                if let (Some(left), Some(right), Some(outer), Some(tip)) = (
                    project(cam, view, [bx - sn * w, Fixed::ZERO, bz + cs * w]),
                    project(cam, view, [bx + sn * w, Fixed::ZERO, bz - cs * w]),
                    project(cam, view, [bx + cs * w, Fixed::ZERO, bz + sn * w]),
                    project(
                        cam,
                        view,
                        [
                            bx + cs * w * Fixed::from_ratio(3, 10),
                            spike_h,
                            bz + sn * w * Fixed::from_ratio(3, 10),
                        ],
                    ),
                ) {
                    p.quad(
                        [left, tip, right, outer],
                        Color {
                            a: a(175),
                            ..Color::rgb(212, 244, 255)
                        },
                    );
                    p.line(
                        left,
                        tip,
                        Color {
                            a: a(210),
                            ..Color::rgb(244, 252, 255)
                        },
                        Fixed::ONE,
                    );
                }
            }
        }
        2 => {
            // Electric: vitrified arc veins lying flat on the scorched ground.
            for k in 0..5i32 {
                let ang = Fixed::from_int(k * 72 + (seed % 40) as i32);
                let (sn, cs) = (Fixed::sin_deg(ang), Fixed::cos_deg(ang));
                let mid_ang = ang + Fixed::from_int(if k % 2 == 0 { 14 } else { -14 });
                let (msn, mcs) = (Fixed::sin_deg(mid_ang), Fixed::cos_deg(mid_ang));
                let p0 = project(
                    cam,
                    view,
                    [
                        base[0] + cs * world_r * Fixed::from_ratio(18, 100),
                        Fixed::ZERO,
                        base[2] + sn * world_r * Fixed::from_ratio(18, 100),
                    ],
                );
                let pm = project(
                    cam,
                    view,
                    [
                        base[0] + mcs * world_r * Fixed::from_ratio(54, 100),
                        Fixed::ZERO,
                        base[2] + msn * world_r * Fixed::from_ratio(54, 100),
                    ],
                );
                let p1 = project(
                    cam,
                    view,
                    [
                        base[0] + cs * world_r * Fixed::from_ratio(92, 100),
                        Fixed::ZERO,
                        base[2] + sn * world_r * Fixed::from_ratio(92, 100),
                    ],
                );
                let bolt_glow = Color {
                    a: a(115),
                    ..Color::rgb(138, 168, 255)
                };
                let bolt_core = Color {
                    a: a(195),
                    ..Color::rgb(224, 240, 255)
                };
                if let (Some(a0), Some(am), Some(a1)) = (p0, pm, p1) {
                    p.line(a0, am, bolt_glow, Fixed::from_int(2));
                    p.line(am, a1, bolt_glow, Fixed::from_int(2));
                    p.line(a0, am, bolt_core, Fixed::ONE);
                    p.line(am, a1, bolt_core, Fixed::ONE);
                }
            }
        }
        _ => {
            if seed.is_multiple_of(3) {
                // Arcane rune-ring projected flat onto the 3D ground plane.
                let rune = Color {
                    a: a(148),
                    ..Color::rgb(200, 152, 255)
                };
                for k in 0..8i32 {
                    let a0 = k * 45 + 8;
                    ground_arc(
                        p,
                        cam,
                        view,
                        base,
                        world_r * Fixed::from_ratio(62, 100),
                        a0,
                        a0 + 28,
                        3,
                        rune,
                        Fixed::ONE,
                    );
                }
                let cross_r = world_r * Fixed::from_ratio(32, 100);
                if let (Some(x0), Some(x1)) = (
                    project(cam, view, [base[0] - cross_r, Fixed::ZERO, base[2]]),
                    project(cam, view, [base[0] + cross_r, Fixed::ZERO, base[2]]),
                ) {
                    p.line(x0, x1, rune, Fixed::ONE);
                }
                if let (Some(z0), Some(z1)) = (
                    project(cam, view, [base[0], Fixed::ZERO, base[2] - cross_r]),
                    project(cam, view, [base[0], Fixed::ZERO, base[2] + cross_r]),
                ) {
                    p.line(z0, z1, rune, Fixed::ONE);
                }
            } else {
                // Subtle layered ember glow + glowing coals tucked inside the
                // charred pit (low alpha so it reads as heat haze, never a flat disc).
                if fade > Fixed::from_ratio(40, 100) {
                    let heat = ((fade - Fixed::from_ratio(40, 100)) * Fixed::from_int(55))
                        .to_int()
                        .clamp(0, 34) as u8;
                    p.ellipse(
                        c,
                        rx * Fixed::from_ratio(42, 100),
                        ry * Fixed::from_ratio(42, 100),
                        Color::rgba(255, 112, 36, heat / 2),
                    );
                    p.ellipse(
                        c,
                        rx * Fixed::from_ratio(22, 100),
                        ry * Fixed::from_ratio(22, 100),
                        Color::rgba(255, 148, 56, heat),
                    );
                }
                for k in 0..4u32 {
                    let ang = Fixed::from_int(((seed >> (k * 4)) % 360) as i32 + k as i32 * 90);
                    let pulse = Fixed::from_ratio(55, 100)
                        + Fixed::sin_rad(fade * 20 + Fixed::from_int(k as i32 * 2))
                            * Fixed::from_ratio(40, 100);
                    let ea = (Fixed::from_int(185) * fade * pulse).to_int().clamp(0, 255) as u8;
                    let er = world_r * Fixed::from_ratio(44, 100);
                    if let Some(d) = project(
                        cam,
                        view,
                        [
                            base[0] + Fixed::cos_deg(ang) * er,
                            Fixed::ZERO,
                            base[2] + Fixed::sin_deg(ang) * er,
                        ],
                    ) {
                        p.disc(
                            d,
                            Fixed::from_int(2),
                            Color {
                                a: ea,
                                ..Color::rgb(255, 164, 72)
                            },
                        );
                    }
                }
            }
        }
    }

    // 7. First ~0.6 s: translucent smoke puffs rising straight up along world +Y.
    if life > Fixed::from_ratio(9, 10) {
        let w = (life - Fixed::from_ratio(9, 10)) * 10;
        let rise_w = (Fixed::ONE - w) * world_r * Fixed::from_ratio(9, 10);
        for k in 0..4u32 {
            let ox = Fixed::from_int(((seed >> (k * 4)) % 21) as i32 - 10) / 100 * world_r;
            let oz = Fixed::from_int(((seed >> (k * 5 + 3)) % 21) as i32 - 10) / 100 * world_r;
            let wy = rise_w + Fixed::from_int(k as i32) * world_r * Fixed::from_ratio(16, 100);
            if let Some(pt) = project(cam, view, [base[0] + ox, wy, base[2] + oz]) {
                let pa = (w * 64).to_int().clamp(0, 255) as u8;
                let pr = (rx * Fixed::from_ratio(10 + k as i32, 100)).max(Fixed::ONE);
                p.disc(
                    pt,
                    pr,
                    Color {
                        a: pa,
                        ..Color::rgb(138, 134, 148)
                    },
                );
            }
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
        let ry = (rx * Fixed::from_ratio(1, 2)).max(Fixed::from_int(2));
        let x0 = (center.x - rx).floor();
        let y0 = (center.y - ry).floor();
        let x1 = (center.x + rx).ceil();
        let y1 = (center.y + ry).ceil();
        let rect = Rect::new(x0, y0, x1 - x0, y1 - y0);
        let blitted = crate::materials::with_lantern_glow(|tex| {
            p.blit(rect, tex);
        })
        .is_some();
        if !blitted {
            let breath = Fixed::from_int(50) + Fixed::sin_rad(ph * 3) * Fixed::from_int(12);
            let glow = Color::rgb(
                (t.slab_a.0 + 26).clamp(0, 255) as u8,
                (t.slab_a.1 + 24).clamp(0, 255) as u8,
                (t.slab_a.2 + 20).clamp(0, 255) as u8,
            );
            p.fill(
                rect,
                Color {
                    a: breath.to_int().clamp(0, 255) as u8,
                    ..glow
                },
                ry,
            );
        }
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
