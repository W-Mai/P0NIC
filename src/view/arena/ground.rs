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
use crate::view::arena::paint::ArenaPainter;
use crate::view::arena::{floor, stage::ActorPass};

pub(super) const TILE: i32 = 80;
/// Slab shades as RGB triples so each slab can add a small hash jitter. Cool
/// slate, so the warm heroes, the gold light and every projectile read against
/// it, and so the floor sits in the same family as the interface.
const SLAB_A: (i32, i32, i32) = (74, 68, 112);
const SLAB_B: (i32, i32, i32) = (62, 57, 98);
/// Dark rim left visible around each slab's inset face.
pub(super) const RIM: Color = Color::rgb(40, 35, 68);
pub(super) const GRID: Color = Color::rgb(46, 41, 76);
pub(super) const FLECK_DARK: Color = Color::rgba(44, 38, 72, 128);
pub(super) const FLECK_LIGHT: Color = Color::rgba(104, 96, 150, 128);
pub(super) const CRACK: Color = Color::rgb(34, 29, 54);
const EDGE: Color = Color::rgb(136, 122, 196);
/// Fixed world-space shadow cast direction `(dx, dz)` on the ground plane:
/// projects to `(+5, +4)` logical pixels in 2D desktop top-down (`yaw = 0`,
/// `pitch = 55°`) and stays anchored in world space when the 3D camera yaws.
const SUN_WORLD: [Fixed; 2] = [Fixed::from_ratio(5, 2), Fixed::from_ratio(-5, 2)];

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
    let cast = ActorPass::new(game, cam, view);
    set_theme(game.sim.wave, game.sim.boss_uid.is_some(), &theme_res);
    let mut p = ArenaPainter::world(paint);
    p.sight = super::visibility::Sight::new(cam, &game.sim.tower);

    let (bw, bh) = game.sim.world_bounds();
    let optics = crate::view::arena::optics::OpticsField::collect(cam, view, game);
    let floor_wave = if game.sim.mode == crate::sim::RunMode::BossRush {
        16 + game.sim.wave.saturating_sub(1)
    } else {
        game.sim.wave
    };
    let floor_done = if !is_flat(cam) {
        // Yaw or perspective shears the cells, so they go through the
        // projected floor: clipped polygons instead of screen rectangles.
        floor::projected_floor(
            &mut p,
            cam,
            view,
            game.fx.rig.blend(),
            [bw, bh],
            game.sim.tower.has_floor().then_some(&game.sim.tower),
            &game.sim.world_props.zones,
            game.input_mode,
            floor_wave,
            game.clock_ms,
            Some(&optics),
        );
        true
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
        let bg = if game.sim.tower.active {
            Color::rgb(10, 12, 22)
        } else {
            theme().void
        };
        p.fill(view, bg, Fixed::ZERO);
        let floor_done = floor::rasterize_textured_floor(
            &mut p,
            cam,
            view,
            aw,
            ah,
            game.sim.tower.has_floor().then_some(&game.sim.tower),
            &game.sim.world_props.zones,
            game.input_mode,
            floor_wave,
            game.clock_ms,
            Some(&optics),
        );
        if x1 > x0 && z1 > z0 {
            use crate::sim::TileKind;
            if !floor_done {
                // World-anchored slabs with shared integer-rounded grid edges so
                // adjacent cells meet cleanly on the exact same pixel boundary with
                // zero 1px overlap shimmer or seam jitter as the camera pans.
                let ix0 = (x0.to_int() / TILE).max(0);
                let ix1 = ((x1.to_int() + TILE - 1) / TILE).min((aw.to_int() + TILE - 1) / TILE);
                let iz0 = (z0.to_int() / TILE).max(0);
                let iz1 = ((z1.to_int() + TILE - 1) / TILE).min((ah.to_int() + TILE - 1) / TILE);
                let snap_x = |ix: i32| -> Option<Fixed> {
                    project(
                        cam,
                        view,
                        [Fixed::from_int(ix * TILE), Fixed::ZERO, cam.center[2]],
                    )
                    .map(|pt| pt.x.round())
                };
                let snap_z = |iz: i32| -> Option<Fixed> {
                    project(
                        cam,
                        view,
                        [cam.center[0], Fixed::ZERO, Fixed::from_int(iz * TILE)],
                    )
                    .map(|pt| pt.y.round())
                };
                let tower_floor = game.sim.tower.active.then_some(game.sim.tower.floor);
                for ix in ix0..ix1 {
                    let wx0 = Fixed::from_int(ix * TILE);
                    let wx1 = Fixed::from_int((ix + 1) * TILE).min(aw);
                    if wx1 <= wx0 {
                        continue;
                    }
                    let full_x = wx1 - wx0 >= Fixed::from_int(TILE);
                    let sx0 = snap_x(ix);
                    let sx1 = snap_x(ix + 1);
                    for iz in iz0..iz1 {
                        if game.sim.tower.active {
                            if game.sim.tower.exposure(ix as usize, iz as usize)
                                == crate::sim::Exposure::Hidden
                            {
                                continue;
                            }
                            let tk = game.sim.tower.tile(ix as usize, iz as usize);
                            if matches!(
                                tk,
                                TileKind::Void | TileKind::WallSolid | TileKind::WallCracked
                            ) {
                                continue;
                            }
                        }
                        let wz0 = Fixed::from_int(iz * TILE);
                        let wz1 = Fixed::from_int((iz + 1) * TILE).min(ah);
                        if wz1 <= wz0 {
                            continue;
                        }
                        let full_cell = full_x && wz1 - wz0 >= Fixed::from_int(TILE);
                        if full_cell {
                            if let (Some(rx0), Some(rx1), Some(ry1), Some(ry0)) =
                                (sx0, sx1, snap_z(iz), snap_z(iz + 1))
                            {
                                let left = rx0.min(rx1);
                                let right = rx0.max(rx1);
                                let top = ry0.min(ry1);
                                let bottom = ry0.max(ry1);
                                if right > view.x
                                    && left < view.x + view.w
                                    && bottom > view.y
                                    && top < view.y + view.h
                                    && right > left
                                    && bottom > top
                                {
                                    slab_tile(
                                        &mut p,
                                        Rect::new(left, top, right - left, bottom - top),
                                        ix,
                                        iz,
                                        tower_floor,
                                    );
                                }
                            }
                        } else if let Some(rect) = screen_rect(
                            cam,
                            view,
                            wx0,
                            (wx1 + Fixed::ONE).min(aw),
                            wz0,
                            (wz1 + Fixed::ONE).min(ah),
                        ) && rect.w > Fixed::ZERO
                            && rect.h > Fixed::ZERO
                        {
                            slab_face(&mut p, rect, ix, iz);
                            slab_shade(&mut p, rect);
                            flecks(&mut p, cam, view, ix, iz, wx0, wx1, wz0, wz1, rect.w);
                            if cell_hash(ix, iz).is_multiple_of(12) {
                                crack(&mut p, cam, view, ix, iz, wx0, wx1, wz0, wz1);
                            }
                        }
                    }
                }
            }

            // Classic arena subtle grid overlay (only for the non-textured fallback path;
            // `FLOOR_BUF` already renders baked stone grout lines + live optical warps!).
            if !floor_done && !game.sim.tower.active {
                let grid_col = Color {
                    a: 46,
                    ..theme().grid
                };
                let mut x = (x0.to_int() / TILE) * TILE;
                while x <= x1.to_int() {
                    if let (Some(a), Some(b)) = (
                        project(cam, view, [fixed(x as f32), Fixed::ZERO, z0]),
                        project(cam, view, [fixed(x as f32), Fixed::ZERO, z1]),
                    ) {
                        p.line(a, b, grid_col, Fixed::ONE);
                    }
                    x += TILE;
                }
                let mut z = (z0.to_int() / TILE) * TILE;
                while z <= z1.to_int() {
                    if let (Some(a), Some(b)) = (
                        project(cam, view, [x0, Fixed::ZERO, fixed(z as f32)]),
                        project(cam, view, [x1, Fixed::ZERO, fixed(z as f32)]),
                    ) {
                        p.line(a, b, grid_col, Fixed::ONE);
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
                if !game.sim.tower.active {
                    // Classic top-down North office wall strip with multi-size Meme murals!
                    let wall_h = Fixed::from_int(46);
                    let bays = (aw.to_int() / TILE).max(1) as usize;
                    let c0 = (x0.to_int() / TILE).max(0) as usize;
                    let c1 = ((x1.to_int() + TILE - 1) / TILE).min(bays as i32) as usize;
                    if let (Some(yb), Some(yt)) = (
                        project(cam, view, [cam.center[0], Fixed::ZERO, ah]).map(|pt| pt.y),
                        project(cam, view, [cam.center[0], wall_h, ah]).map(|pt| pt.y),
                    ) && yb > yt
                    {
                        for col in c0..c1 {
                            let wx0 = Fixed::from_int(col as i32 * TILE);
                            let wx1 = Fixed::from_int((col + 1) as i32 * TILE).min(aw);
                            if let (Some(p0), Some(p1)) = (
                                project(cam, view, [wx0, Fixed::ZERO, ah]),
                                project(cam, view, [wx1, Fixed::ZERO, ah]),
                            ) {
                                let rx0 = p0.x.min(p1.x);
                                let rx1 = p0.x.max(p1.x);
                                let rect = Rect::new(rx0, yt, rx1 - rx0, yb - yt);
                                if rect.w > Fixed::ZERO && rect.h > Fixed::ZERO {
                                    let _ = crate::materials::with_wall_tile(
                                        crate::materials::WALL_CLASSIC_BRICK,
                                        |tex| p.blit(rect, tex),
                                    );
                                    if let Some(decal) = floor::murals::classic_wall_decal(
                                        game.sim.wave,
                                        0,
                                        bays,
                                        col,
                                    ) && let Some(tex) = decal.texture()
                                    {
                                        p.blit(rect, &tex);
                                    }
                                    p.fill(
                                        Rect::new(
                                            rect.x,
                                            rect.y - Fixed::from_int(4),
                                            rect.w,
                                            Fixed::from_int(4),
                                        ),
                                        Color::rgb(52, 58, 86),
                                        Fixed::ZERO,
                                    );
                                }
                            }
                        }
                    }
                }
                p.line(a, b, theme().edge, edge);
            }
        }
        floor_done
    };

    let actors_drawn = if game.sim.tower.active {
        let drawn = tower_floor_overlay(&mut p, cam, view, game, &cast, floor_done);
        shutter_damage(&mut p, cam, view, &game.sim.tower);
        drawn
    } else {
        // Lantern light around the player, then the ground residue & elemental puddles, under the cast.
        lantern(&mut p, cam, view, game.sim.player.x, game.sim.player.y);
        decals(&mut p, cam, view, &game.fx, game.clock_ms);
        elemental_surfaces(&mut p, cam, view, &game.sim, game.clock_ms);
        if game.sim.tower.has_floor() && is_flat(cam) {
            paint_classic_glass_2d(&mut p, cam, view, &game.sim.tower);
        }
        false
    };

    if !game.sim.tower.active {
        spots(&mut p, cam, view, game.clock_ms);
        weather(&mut p, view, game.clock_ms);
        decor(&mut p, cam, view);
    }

    if !game.sim.tower.active || is_flat(cam) {
        ground_details(&mut p, cam, view, game);
    }

    // Smooth 3-step concentric pixel edge vignette (non-overlapping rings,
    // replaces harsh single-step rectangle border while keeping narrow screens open).
    let base_band = (view.w.min(view.h) / Fixed::from_int(16))
        .clamp(Fixed::from_int(16), Fixed::from_int(48))
        .floor();
    let vx = view.x.floor();
    let vy = view.y.floor();
    let vw = view.w.ceil();
    let vh = view.h.ceil();
    let rings: [(Fixed, u8); 3] = [
        (
            (base_band * Fixed::from_ratio(45, 100))
                .max(Fixed::from_int(8))
                .floor(),
            54,
        ),
        (
            (base_band * Fixed::from_ratio(45, 100))
                .max(Fixed::from_int(8))
                .floor(),
            28,
        ),
        (
            (base_band * Fixed::from_ratio(50, 100))
                .max(Fixed::from_int(8))
                .floor(),
            12,
        ),
    ];
    let mut inset = Fixed::ZERO;
    for (thick, a) in rings {
        let rx = vx + inset;
        let ry = vy + inset;
        let rw = (vw - inset * 2).max(Fixed::ZERO);
        let rh = (vh - inset * 2).max(Fixed::ZERO);
        if rw <= thick * 2 || rh <= thick * 2 {
            break;
        }
        let vig = Color::rgba(6, 5, 12, a);
        p.fill(Rect::new(rx, ry, rw, thick), vig, Fixed::ZERO);
        p.fill(Rect::new(rx, ry + rh - thick, rw, thick), vig, Fixed::ZERO);
        let mid_h = rh - thick * 2;
        p.fill(Rect::new(rx, ry + thick, thick, mid_h), vig, Fixed::ZERO);
        p.fill(
            Rect::new(rx + rw - thick, ry + thick, thick, mid_h),
            vig,
            Fixed::ZERO,
        );
        inset += thick;
    }
    if !actors_drawn {
        let classic_glass = (!game.sim.tower.active && game.sim.tower.has_floor() && !is_flat(cam))
            .then_some(&game.sim.tower);
        floor::paint_actors(&mut p, cam, view, &cast, classic_glass);
    }
    super::effects::paint_airborne(&mut p, cam, view, game);
    p.finish();
}

/// Only a hit gives this away. Short branches grow across the struck
/// panel as its existing tile HP falls. Follow the plane of the shutter,
/// including the narrow edge-on view of an east/west gate from above.
fn shutter_damage(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    t: &crate::sim::TowerState,
) {
    use crate::sim::{TOWER_COLS, TOWER_TILE, tower::GATE_HP};
    let f = Fixed::from_int;
    for (c, r) in t.vault_panels() {
        let hp = t.tile_hp[r * TOWER_COLS + c];
        if hp >= GATE_HP || !t.rooms[usize::from(t.current_room)].rim(c, r) {
            continue;
        }
        let centre = |v: usize| f(v as i32 * TOWER_TILE + TOWER_TILE / 2);
        let (x, z) = (centre(c), centre(r));
        let flat = is_flat(cam);
        let h = if flat {
            24
        } else {
            super::visibility::WALL_HEIGHT
        };
        let horizontal = t.horizontal_gate(c, r);
        if !t.live_at(x, z) || super::occluded(cam, t, [x, f(h / 2), z]) {
            continue;
        }
        let point = |(u, v): (i32, i32)| {
            let y = f(h * v / 100);
            project(
                cam,
                view,
                if horizontal {
                    [x + f(u), y, z]
                } else if flat {
                    [x + f((v - 50) / 4), f(h / 2), z + f(u)]
                } else {
                    [x, y, z + f(u)]
                },
            )
        };
        let branches = [
            ((0, 48), (5, 65)),
            ((5, 65), (1, 84)),
            ((0, 48), (-9, 37)),
            ((-9, 37), (-7, 17)),
            ((5, 65), (20, 72)),
            ((20, 72), (27, 93)),
            ((-9, 37), (-19, 48)),
            ((-19, 48), (-32, 34)),
            ((0, 48), (15, 31)),
            ((15, 31), (22, 7)),
        ];
        let n = 2 + usize::from(GATE_HP - hp) * 8 / usize::from(GATE_HP);
        for &(start, end) in &branches[..n] {
            if let (Some(a), Some(b)) = (point(start), point(end)) {
                p.line(a, b, Color::rgba(41, 13, 29, 226), f(4));
                p.line(a, b, Color::rgba(255, 182, 83, 225), f(2));
            }
        }
    }
}

fn ground_details(p: &mut ArenaPainter<'_, '_>, cam: Camera, view: Rect, game: &Game) {
    // Actor & 3D furniture shadows for exactly the visible set the stage renders (no floaters).
    for &uid in &game.fx.visible[..game.fx.visible_count] {
        if (crate::view::arena::stage::PROP_UID_BASE..crate::view::arena::stage::PART_UID_BASE)
            .contains(&uid)
        {
            let slot = (uid - crate::view::arena::stage::PROP_UID_BASE) as usize;
            if let Some(prop) = game.sim.world_props.props.get(slot).filter(|p| p.active) {
                shadow(
                    p,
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
                shadow(p, cam, view, ped.x, ped.y, Fixed::from_int(26));
            }
            continue;
        }
        if (crate::view::arena::stage::PEDESTAL_REWARD_UID_BASE
            ..crate::view::arena::stage::PEDESTAL_PLINTH_UID_BASE)
            .contains(&uid)
        {
            continue;
        }
        if (crate::view::arena::stage::BOSS_NODE_UID_BASE
            ..crate::view::arena::stage::PEDESTAL_REWARD_UID_BASE)
            .contains(&uid)
        {
            let slot = (uid - crate::view::arena::stage::BOSS_NODE_UID_BASE) as usize;
            if let Some(node) = game.sim.boss_arena.nodes.get(slot).filter(|n| n.active) {
                shadow(
                    p,
                    cam,
                    view,
                    node.x,
                    node.y,
                    node.radius * Fixed::from_ratio(11, 10),
                );
            }
            continue;
        }
        if uid == crate::view::arena::stage::ALLY_UID_BASE {
            if game.sim.intern.active {
                shadow(
                    p,
                    cam,
                    view,
                    game.sim.intern.x,
                    game.sim.intern.y,
                    Fixed::from_int(13),
                );
            }
            continue;
        }
        let (x, y, radius, head, shadow_pct) = if matches!(
            uid,
            crate::view::arena::stage::PLAYER_UID | crate::view::arena::stage::MUTATED_UID
        ) {
            let model = crate::view::models::model(crate::view::models::ModelKind::Player(
                game.sim.config.character,
            ));
            (
                game.sim.player.x,
                game.sim.player.y,
                if game.sim.mobility() == crate::sim::Mobility::Ground {
                    game.sim.player.radius
                } else {
                    game.sim.player.radius * Fixed::from_ratio(3, 4)
                },
                Fixed::from_int(i32::from(model.layers))
                    * Fixed::from_ratio(model.stack.spacing_q8(), 256),
                100i32,
            )
        } else {
            match game.sim.enemies.iter().find(|e| e.uid == uid && e.alive) {
                Some(e) => {
                    let (r, pct) = if e.boss_role == crate::sim::BossRole::Standard
                        && e.kind == crate::data::EnemyId::MilkFrogKing
                        && e.state == crate::sim::AiState::Dash
                    {
                        // High-arc parabolic leap: visibly shrink & fade the ground shadow at apex!
                        let p = (e.state_time / crate::sim::enemies::BOSS_CHARGE_DURATION)
                            .clamp(Fixed::ZERO, Fixed::ONE);
                        let arc = Fixed::sin_rad(p * Fixed::PI);
                        let r_shrunk = e.radius * (Fixed::ONE - arc * Fixed::from_ratio(56, 100));
                        let pct = (100 - (arc * Fixed::from_int(62)).to_int()).clamp(34, 100);
                        (r_shrunk, pct)
                    } else {
                        (e.radius, 100)
                    };
                    (e.x, e.y, r, crate::view::models::enemy_height(e), pct)
                }
                None => continue,
            }
        };
        // Skip actors whose body the stage culls off-screen (head above the view).
        if let Some(hp) = project(cam, view, [x, head, y])
            && hp.y < view.y - Fixed::from_int(16)
        {
            continue;
        }
        if !game.sim.tower.has_floor()
            || game.sim.tower.tile_world(x, y) != crate::sim::TileKind::Gap
        {
            shadow_alpha(p, cam, view, x, y, radius, shadow_pct);
        }
    }

    // Ground-plane FX strictly below the 3D voxel stage: spent bouncing shell
    // casings, 2px dash/turn footstep dust, hazard telegraphs, floor pads &
    // boss zones, pickups, death stains, spawn mounds, melee sweeps, and blasts.
    casings(p, cam, view, &game.fx);
    voxel_debris(p, cam, view, &game.fx);
    foot_dust(
        p,
        cam,
        view,
        &game.fx,
        game.sim.tower.active,
        game.sim.tower.floor,
    );
    crate::view::arena::effects::paint_ground_fx(p, cam, view, game);
}

/// Render the active `48x32` Tight-Knit Open Office Floor overlay in two strict
/// passes:
/// 1. Ground-plane room tints, south-facing ambient occlusion shadows, and clean
///    doorway threshold trims (`y = 0`).
/// 2. Extruded 3D walls, glass partitions, cracked secret walls, and laser/vault
///    gates (`y = 0..wall_h`) in exact back-to-front grid painter's order around
///    the camera eye. In third-person view, every quad and segment runs through
///    `floor::emit_world_quad` / `floor::emit_world_segment` (near-plane clipped,
///    viewport clipped, and `MAX_EDGE_PX`-subdivided) so nothing ever overflows
///    the software rasterizer's Q24.8 shoelace or pops out near the camera.
fn tower_floor_overlay(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    game: &Game,
    cast: &ActorPass<'_>,
    floor_done: bool,
) -> bool {
    use crate::sim::{RoomKind, TOWER_COLS, TOWER_ROWS, TOWER_TILE, TileKind};
    let sim = &game.sim;
    let fx = &game.fx;
    let clock_ms = game.clock_ms;
    let player_pos = (sim.player.x, sim.player.y);
    let blueprint_2d = is_flat(cam);
    let tower = &sim.tower;

    let proj_frame = if blueprint_2d {
        None
    } else {
        Some(floor::Frame::new(cam, view))
    };

    let half = visible_half(cam, view);
    let (reach_x, reach_z) = if blueprint_2d {
        (
            half[0] + Fixed::from_int(160),
            half[1] + Fixed::from_int(160),
        )
    } else {
        // Match `floor::projected_floor`'s 1120u reach so walls never pop in later than floor tiles.
        (Fixed::from_int(1120), Fixed::from_int(1120))
    };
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
    // third-person lifts walls smoothly to full 44u corporate partitions as
    // perspective rises from 0 -> 1 so the transition never snaps on the final frame.
    let persp_t = super::camera::perspective_weight(cam);
    let wall_h = Fixed::from_f32(
        (24.0 + (f64::from(super::visibility::WALL_HEIGHT) - 24.0) * persp_t) as f32,
    );
    let stripe_h = wall_h * Fixed::from_ratio(45, 100);
    let floor_wall_accent = floor_wall_accent(tower.floor);
    let is_solid_wall = |col: usize, row: usize| -> bool {
        matches!(
            tower.tile(col, row),
            TileKind::WallSolid | TileKind::WallCracked
        )
    };

    // Shared projected grid helpers for flat top-down mode: pass exact coordinates
    // to `ArenaPainter` so its voxel `Grid::bounds` snaps once without double-rounding
    // an odd pixel onto the next 2px voxel cell (keeps exact parity with 3D walls).
    let snap_x = |col: usize| -> Option<Fixed> {
        project(
            cam,
            view,
            [
                Fixed::from_int(col as i32 * TOWER_TILE),
                Fixed::ZERO,
                cam.center[2],
            ],
        )
        .map(|pt| pt.x)
    };
    let snap_y = |row: usize, h: Fixed| -> Option<Fixed> {
        project(
            cam,
            view,
            [cam.center[0], h, Fixed::from_int(row as i32 * TOWER_TILE)],
        )
        .map(|pt| pt.y)
    };
    let rect_from = |x0: Fixed, y0: Fixed, x1: Fixed, y1: Fixed| -> Rect {
        let l = x0.min(x1);
        let r = x0.max(x1);
        let t = y0.min(y1);
        let b = y0.max(y1);
        Rect::new(l, t, (r - l).max(Fixed::ONE), (b - t).max(Fixed::ONE))
    };

    // ── Pass 1: Ground-plane overlays (`y = 0`) ──────────────────────────────
    for r in r0..=r1 {
        let wz0 = Fixed::from_int(r as i32 * TOWER_TILE);
        let wz1 = Fixed::from_int((r as i32 + 1) * TOWER_TILE);
        let (yb_s, yb_n) = if blueprint_2d {
            match (snap_y(r, Fixed::ZERO), snap_y(r + 1, Fixed::ZERO)) {
                (Some(s), Some(n)) => (s, n),
                _ => continue,
            }
        } else {
            (Fixed::ZERO, Fixed::ZERO)
        };
        for c in c0..=c1 {
            if !matches!(tower.exposure(c, r), crate::sim::Exposure::Lit) {
                continue;
            }
            let tk = tower.tile(c, r);
            if matches!(
                tk,
                TileKind::Void | TileKind::WallSolid | TileKind::WallCracked
            ) {
                continue;
            }
            let wx0 = Fixed::from_int(c as i32 * TOWER_TILE);
            let wx1 = Fixed::from_int((c as i32 + 1) * TOWER_TILE);

            if blueprint_2d {
                let (Some(x0), Some(x1)) = (snap_x(c), snap_x(c + 1)) else {
                    continue;
                };
                if x1 <= view.x
                    || x0 >= view.x + view.w
                    || yb_s <= view.y
                    || yb_n >= view.y + view.h
                {
                    continue;
                }
                let tile_rect = rect_from(x0, yb_n, x1, yb_s);
                match tk {
                    TileKind::Floor | TileKind::DoorOpen => {
                        if !floor_done {
                            if tower.floor == 6
                                && ((c ^ r) + (clock_ms / 180) as usize).is_multiple_of(7)
                            {
                                p.fill(tile_rect, Color::rgba(218, 62, 245, 38), Fixed::ZERO);
                            } else if tower.floor == 7
                                && ((c + r * 3) + (clock_ms / 220) as usize).is_multiple_of(9)
                            {
                                p.fill(tile_rect, Color::rgba(46, 244, 152, 28), Fixed::ZERO);
                            }
                            let room_tint = tower
                                .rooms
                                .iter()
                                .take(usize::from(tower.room_count))
                                .find(|rm| rm.contains_tile(c, r))
                                .map(|rm| match rm.kind {
                                    RoomKind::Atrium => Color::rgba(82, 128, 198, 20),
                                    RoomKind::Vault => Color::rgba(255, 206, 86, 36),
                                    RoomKind::CombatPantry => Color::rgba(62, 188, 168, 18),
                                    RoomKind::CombatMeeting => Color::rgba(82, 134, 218, 18),
                                    RoomKind::CombatCubicles => Color::rgba(116, 104, 172, 18),
                                    RoomKind::Secret => Color::rgba(166, 98, 255, 38),
                                    RoomKind::BossHall => Color::rgba(210, 56, 78, 32),
                                    RoomKind::EliteTrial => Color::rgba(246, 134, 52, 34),
                                    RoomKind::ServerRack => Color::rgba(54, 212, 242, 28),
                                    RoomKind::BreakLounge => Color::rgba(86, 222, 148, 30),
                                });
                            if let Some(tint) = room_tint {
                                p.fill(tile_rect, tint, Fixed::ZERO);
                            }
                            // Grounded 4-sided 2-step architectural ambient occlusion against adjacent walls.
                            if r + 1 < TOWER_ROWS
                                && is_solid_wall(c, r + 1)
                                && let Some(sh_pt) = project(
                                    cam,
                                    view,
                                    [cam.center[0], Fixed::ZERO, wz1 - Fixed::from_int(18)],
                                )
                            {
                                let cast_y = sh_pt.y.round();
                                let crease_h =
                                    ((cast_y - yb_n).abs() / 3).max(Fixed::from_int(3)).floor();
                                p.fill(
                                    rect_from(x0, yb_n, x1, cast_y),
                                    Color::rgba(6, 8, 16, 52),
                                    Fixed::ZERO,
                                );
                                p.fill(
                                    rect_from(x0, yb_n, x1, (yb_n + crease_h).min(cast_y)),
                                    Color::rgba(4, 6, 14, 92),
                                    Fixed::ZERO,
                                );
                            }
                            if c > 0 && is_solid_wall(c - 1, r) {
                                let seam_w = ((x1 - x0) / 8)
                                    .clamp(Fixed::from_int(4), Fixed::from_int(10))
                                    .floor();
                                p.fill(
                                    rect_from(x0, yb_n, x0 + seam_w, yb_s),
                                    Color::rgba(5, 7, 15, 64),
                                    Fixed::ZERO,
                                );
                            }
                            if c + 1 < TOWER_COLS && is_solid_wall(c + 1, r) {
                                let seam_w = ((x1 - x0) / 8)
                                    .clamp(Fixed::from_int(4), Fixed::from_int(10))
                                    .floor();
                                p.fill(
                                    rect_from(x1 - seam_w, yb_n, x1, yb_s),
                                    Color::rgba(5, 7, 15, 72),
                                    Fixed::ZERO,
                                );
                            }
                            if r > 0 && is_solid_wall(c, r - 1) {
                                let seam_h = ((yb_s - yb_n) / 10)
                                    .clamp(Fixed::from_int(3), Fixed::from_int(8))
                                    .floor();
                                p.fill(
                                    rect_from(x0, yb_s - seam_h, x1, yb_s),
                                    Color::rgba(5, 7, 15, 58),
                                    Fixed::ZERO,
                                );
                            }
                        }
                        if tk == TileKind::DoorOpen {
                            let boss_door = tower
                                .rooms
                                .get(6)
                                .is_some_and(|b| b.active && b.contains_tile(c, r));
                            let trim = if boss_door {
                                Color::rgba(255, 96, 118, 195)
                            } else {
                                Color::rgba(118, 238, 198, 155)
                            };
                            if boss_door {
                                p.fill(tile_rect, Color::rgba(238, 66, 86, 44), Fixed::ZERO);
                            } else if !floor_done {
                                p.fill(tile_rect, Color::rgba(86, 224, 198, 28), Fixed::ZERO);
                            }
                            // Draw threshold trims only on borders adjacent to solid walls
                            // so multi-tile doorways read as one clean entryway.
                            if r + 1 < TOWER_ROWS && is_solid_wall(c, r + 1) {
                                p.line(
                                    Point::new(x0, yb_n),
                                    Point::new(x1, yb_n),
                                    trim,
                                    Fixed::from_int(2),
                                );
                            }
                            if r > 0 && is_solid_wall(c, r - 1) {
                                p.line(
                                    Point::new(x0, yb_s),
                                    Point::new(x1, yb_s),
                                    trim,
                                    Fixed::from_int(2),
                                );
                            }
                            if c > 0 && is_solid_wall(c - 1, r) {
                                p.line(
                                    Point::new(x0, yb_n),
                                    Point::new(x0, yb_s),
                                    trim,
                                    Fixed::from_int(2),
                                );
                            }
                            if c + 1 < TOWER_COLS && is_solid_wall(c + 1, r) {
                                p.line(
                                    Point::new(x1, yb_n),
                                    Point::new(x1, yb_s),
                                    trim,
                                    Fixed::from_int(2),
                                );
                            }
                        }
                    }
                    TileKind::WallGlass if !floor_done => {
                        p.fill(tile_rect, Color::rgba(62, 196, 238, 42), Fixed::ZERO);
                    }
                    TileKind::DoorLaser if !floor_done => {
                        p.fill(tile_rect, Color::rgba(238, 48, 76, 96), Fixed::ZERO);
                    }
                    TileKind::DoorVault if !floor_done => {
                        p.fill(tile_rect, Color::rgba(242, 186, 68, 96), Fixed::ZERO);
                    }
                    TileKind::Void
                    | TileKind::WallSolid
                    | TileKind::WallCracked
                    | TileKind::WallGlass
                    | TileKind::DoorLaser
                    | TileKind::DoorVault
                    | TileKind::Pillar
                    | TileKind::Bulkhead
                    | TileKind::ArmoredGlass
                    | TileKind::Gap
                    | TileKind::Plinth => {}
                }
            } else if tk == TileKind::DoorOpen
                && let Some(f) = proj_frame
            {
                let boss_door = tower
                    .rooms
                    .get(6)
                    .is_some_and(|b| b.active && b.contains_tile(c, r));
                let trim = if boss_door {
                    Color::rgba(255, 96, 118, 205)
                } else {
                    Color::rgba(118, 238, 198, 165)
                };
                if boss_door {
                    floor::emit_world_quad(
                        p,
                        f,
                        [
                            [wx0, Fixed::ONE, wz0],
                            [wx1, Fixed::ONE, wz0],
                            [wx1, Fixed::ONE, wz1],
                            [wx0, Fixed::ONE, wz1],
                        ],
                        Color::rgba(238, 66, 86, 44),
                    );
                }
                if r + 1 < TOWER_ROWS && is_solid_wall(c, r + 1) {
                    floor::emit_world_segment(
                        p,
                        f,
                        [wx0, Fixed::ONE, wz1],
                        [wx1, Fixed::ONE, wz1],
                        trim,
                        Fixed::from_int(2),
                    );
                }
                if r > 0 && is_solid_wall(c, r - 1) {
                    floor::emit_world_segment(
                        p,
                        f,
                        [wx0, Fixed::ONE, wz0],
                        [wx1, Fixed::ONE, wz0],
                        trim,
                        Fixed::from_int(2),
                    );
                }
                if c > 0 && is_solid_wall(c - 1, r) {
                    floor::emit_world_segment(
                        p,
                        f,
                        [wx0, Fixed::ONE, wz0],
                        [wx0, Fixed::ONE, wz1],
                        trim,
                        Fixed::from_int(2),
                    );
                }
                if c + 1 < TOWER_COLS && is_solid_wall(c + 1, r) {
                    floor::emit_world_segment(
                        p,
                        f,
                        [wx1, Fixed::ONE, wz0],
                        [wx1, Fixed::ONE, wz1],
                        trim,
                        Fixed::from_int(2),
                    );
                }
            }
        }
    }

    // 2D Blueprint Under-Floor Secret Conduit Traces: subtle pulsing cyan-violet
    // power lines running strictly across the secret-host room's walkable floor
    // straight into the breachable `WallCracked` boundary (supports E/W/N/S).
    if blueprint_2d && !tower.secret_breached && usize::from(tower.room_count) >= 5 {
        let host_idx = usize::from(tower.secret_host_room).min(usize::from(tower.room_count) - 1);
        let host = tower.rooms[host_idx];
        let sec = tower.rooms[4];
        if host.active
            && host.id == tower.current_room
            && tower.survey.remaining.is_zero()
            && sec.active
            && sec.kind == RoomKind::Secret
        {
            let phase_q = ((clock_ms / 24) % 100) as i32;
            let pulse_a =
                (105 + (((clock_ms / 18) % 60) as i32 - 30).abs() * 2).clamp(90, 180) as u8;
            let pulse_a = if tower.survey.secret_hint {
                pulse_a
            } else {
                (u16::from(pulse_a) * 2 / 3) as u8
            };
            let trace_col = Color::rgba(92, 232, 248, pulse_a);
            let branch_col = Color::rgba(196, 132, 255, pulse_a.saturating_sub(28));
            let node_col = Color::rgba(255, 224, 132, pulse_a);
            let cx = (i32::from(host.x0) * 2 + i32::from(host.w)) * TOWER_TILE / 2;
            let cz = (i32::from(host.y0) * 2 + i32::from(host.h)) * TOWER_TILE / 2;
            let horizontal = sec.x0 >= host.x0 + host.w || host.x0 >= sec.x0 + sec.w;
            let (wx_end, wz_end, perp_x, perp_z) = if horizontal {
                let sec_east = sec.x0 >= host.x0 + host.w;
                let tx = if sec_east {
                    i32::from(host.x0 + host.w - 1) * TOWER_TILE - 4
                } else {
                    i32::from(host.x0 + 1) * TOWER_TILE + 4
                };
                let overlap_z = (i32::from(host.y0.max(sec.y0))
                    + i32::from((host.y0 + host.h).min(sec.y0 + sec.h)))
                    * TOWER_TILE
                    / 2;
                (tx, overlap_z, 0, 1)
            } else {
                let sec_south = sec.y0 >= host.y0 + host.h;
                let tz = if sec_south {
                    i32::from(host.y0 + host.h - 1) * TOWER_TILE - 4
                } else {
                    i32::from(host.y0 + 1) * TOWER_TILE + 4
                };
                let overlap_x = (i32::from(host.x0.max(sec.x0))
                    + i32::from((host.x0 + host.w).min(sec.x0 + sec.w)))
                    * TOWER_TILE
                    / 2;
                (overlap_x, tz, 1, 0)
            };

            let segs = 5i32;
            for i in 0..segs {
                let t0 = (i * 20 + phase_q / 5) % 100;
                let t1 = (t0 + 11).min(100);
                if t1 <= t0 {
                    continue;
                }
                let x0 = cx + (wx_end - cx) * t0 / 100;
                let z0 = cz + (wz_end - cz) * t0 / 100;
                let x1 = cx + (wx_end - cx) * t1 / 100;
                let z1 = cz + (wz_end - cz) * t1 / 100;
                if let (Some(a), Some(b)) = (
                    project(
                        cam,
                        view,
                        [Fixed::from_int(x0), Fixed::ZERO, Fixed::from_int(z0)],
                    ),
                    project(
                        cam,
                        view,
                        [Fixed::from_int(x1), Fixed::ZERO, Fixed::from_int(z1)],
                    ),
                ) && (a.x >= view.x || b.x >= view.x)
                    && (a.x <= view.x + view.w || b.x <= view.x + view.w)
                    && (a.y >= view.y || b.y >= view.y)
                    && (a.y <= view.y + view.h || b.y <= view.y + view.h)
                {
                    p.line(a, b, trace_col, Fixed::from_int(2));
                }
            }
            // Two flanking tributary traces inside the host room feeding the cracked wall.
            let mid_x = (cx + wx_end) / 2;
            let mid_z = (cz + wz_end) / 2;
            let pull_x = (cx - wx_end).signum() * 14;
            let pull_z = (cz - wz_end).signum() * 14;
            for d in [-36i32, 36i32] {
                if let (Some(a), Some(b), Some(c)) = (
                    project(
                        cam,
                        view,
                        [
                            Fixed::from_int(mid_x + perp_x * d),
                            Fixed::ZERO,
                            Fixed::from_int(mid_z + perp_z * d),
                        ],
                    ),
                    project(
                        cam,
                        view,
                        [
                            Fixed::from_int(wx_end + pull_x + perp_x * d),
                            Fixed::ZERO,
                            Fixed::from_int(wz_end + pull_z + perp_z * d),
                        ],
                    ),
                    project(
                        cam,
                        view,
                        [
                            Fixed::from_int(wx_end + perp_x * (d / 2)),
                            Fixed::ZERO,
                            Fixed::from_int(wz_end + perp_z * (d / 2)),
                        ],
                    ),
                ) {
                    p.line(a, b, branch_col, Fixed::ONE);
                    p.line(b, c, branch_col, Fixed::ONE);
                    let r2 = Fixed::from_int(2);
                    p.fill(
                        Rect::new(c.x - r2, c.y - r2, Fixed::from_int(4), Fixed::from_int(4)),
                        node_col,
                        r2,
                    );
                }
            }
            if let Some(tip) = project(
                cam,
                view,
                [
                    Fixed::from_int(wx_end),
                    Fixed::ZERO,
                    Fixed::from_int(wz_end),
                ],
            ) {
                let r3 = Fixed::from_int(3);
                p.fill(
                    Rect::new(
                        tip.x - r3,
                        tip.y - r3,
                        Fixed::from_int(6),
                        Fixed::from_int(6),
                    ),
                    node_col,
                    r3,
                );
            }
        }
    }

    // Ground-plane lantern light, scorch/frost/electric craters, and elemental
    // liquid puddles sit flush on the room floor underneath extruded walls,
    // actor shadows, and the 3D voxel stage so puddles NEVER cover the hero or
    // bleed onto wall roofs/glass partitions in 2D or 3D.
    lantern(p, cam, view, player_pos.0, player_pos.1);
    decals(p, cam, view, fx, clock_ms);
    elemental_surfaces(p, cam, view, sim, clock_ms);

    if !blueprint_2d {
        // Draw shadows, drops and floor telegraphs before wall coverage.
        // Otherwise a projected ring can appear on the nearer wall's roof.
        ground_details(p, cam, view, game);
    }

    // ── Pass 2: Exact back-to-front extruded walls & gates (`y = 0..wall_h`) ─
    // Compute exact world camera eye `(eye_x, eye_z)` and traverse rows/cols
    // strictly outside-in toward the eye so nearer walls always paint over
    // farther walls at every 360° camera heading with zero allocation.
    let (eye_x, eye_z) = if blueprint_2d {
        (cam.center[0], Fixed::MIN)
    } else {
        let dist = cam
            .focal_distance
            .map_or(Fixed::from_int(32_000), |d| d.min(Fixed::from_int(32_000)));
        let reach = dist * Fixed::cos_deg(cam.pitch_deg);
        (
            cam.center[0] - Fixed::sin_deg(cam.yaw_deg) * reach,
            cam.center[2] - Fixed::cos_deg(cam.yaw_deg) * reach,
        )
    };
    let r_eye = if blueprint_2d {
        r0 as i32 - 1
    } else {
        eye_z
            .to_int()
            .div_euclid(TOWER_TILE)
            .clamp(r0 as i32 - 1, r1 as i32 + 1)
    };
    let c_eye = eye_x
        .to_int()
        .div_euclid(TOWER_TILE)
        .clamp(c0 as i32 - 1, c1 as i32 + 1);

    let mut r_order = [0usize; TOWER_ROWS];
    let mut r_len = 0usize;
    let hi_r_start = (r_eye + 1).max(r0 as i32) as usize;
    if hi_r_start <= r1 {
        for r in (hi_r_start..=r1).rev() {
            r_order[r_len] = r;
            r_len += 1;
        }
    }
    let lo_r_end = (r_eye - 1).min(r1 as i32);
    if lo_r_end >= r0 as i32 {
        for r in r0..=(lo_r_end as usize) {
            r_order[r_len] = r;
            r_len += 1;
        }
    }
    if r_eye >= r0 as i32 && r_eye <= r1 as i32 {
        r_order[r_len] = r_eye as usize;
        r_len += 1;
    }

    let mut c_order = [0usize; TOWER_COLS];
    let mut c_len = 0usize;
    let hi_c_start = (c_eye + 1).max(c0 as i32) as usize;
    if hi_c_start <= c1 {
        for c in (hi_c_start..=c1).rev() {
            c_order[c_len] = c;
            c_len += 1;
        }
    }
    let lo_c_end = (c_eye - 1).min(c1 as i32);
    if lo_c_end >= c0 as i32 {
        for c in c0..=(lo_c_end as usize) {
            c_order[c_len] = c;
            c_len += 1;
        }
    }
    if c_eye >= c0 as i32 && c_eye <= c1 as i32 {
        c_order[c_len] = c_eye as usize;
        c_len += 1;
    }

    // In 3D third-person view, rasterize every exposed Tower wall, roof, frosted
    // glass pane, cracked secret rebar wall, and vault laser gate using exact
    // perspective-correct pixel-art textures (`tower_walls.mirx`) locked to the
    // `StackViewport` integer grid in ONE single aligned blit!
    if !blueprint_2d
        && floor::rasterize_tower_walls_3d(
            p,
            cam,
            view,
            tower,
            [player_pos.0, Fixed::from_int(12), player_pos.1],
            cast,
            &r_order[..r_len],
            &c_order[..c_len],
            eye_x,
            eye_z,
            wall_h,
            clock_ms,
        )
    {
        return cam.focal_distance.is_some();
    }

    let floor_wall_tex_idx = usize::from(tower.floor.saturating_sub(1)).min(6);
    for &r in &r_order[..r_len] {
        let wz0 = Fixed::from_int(r as i32 * TOWER_TILE);
        let wz1 = Fixed::from_int((r as i32 + 1) * TOWER_TILE);
        let flat_y = if blueprint_2d {
            match (
                snap_y(r, Fixed::ZERO),
                snap_y(r, wall_h),
                snap_y(r + 1, wall_h),
                snap_y(r, stripe_h),
            ) {
                (Some(yb_s), Some(yt_s), Some(yt_n), Some(ys_s)) => Some((yb_s, yt_s, yt_n, ys_s)),
                _ => continue,
            }
        } else {
            None
        };

        for &c in &c_order[..c_len] {
            let exposure = tower.exposure(c, r);
            if exposure == crate::sim::Exposure::Hidden {
                continue;
            }
            let tk = tower.tile(c, r);
            if matches!(tk, TileKind::Void | TileKind::Floor | TileKind::DoorOpen) {
                continue;
            }
            let wx0 = Fixed::from_int(c as i32 * TOWER_TILE);
            let wx1 = Fixed::from_int((c as i32 + 1) * TOWER_TILE);

            if blueprint_2d
                && exposure != crate::sim::Exposure::Lit
                && !matches!(tk, TileKind::Gap | TileKind::Plinth)
            {
                // Opening and threshold tiles stay low and shaded until fully lit.
                let light = i32::from(exposure.light());
                let color = match tk {
                    TileKind::DoorVault => (185, 140, 58),
                    TileKind::DoorLaser => (157, 57, 73),
                    TileKind::WallGlass | TileKind::ArmoredGlass => (61, 119, 154),
                    _ => (66, 72, 112),
                };
                if let (Some(a), Some(b), Some(y0), Some(y1)) = (
                    snap_x(c),
                    snap_x(c + 1),
                    snap_y(r, Fixed::ZERO),
                    snap_y(r + 1, Fixed::ZERO),
                ) {
                    let fade = |x: i32| ((x * light) >> 8) as u8;
                    p.fill(
                        rect_from(a, y0, b, y1),
                        Color::rgb(fade(color.0), fade(color.1), fade(color.2)),
                        Fixed::ZERO,
                    );
                }
                continue;
            }
            match tk {
                TileKind::Pillar | TileKind::Bulkhead | TileKind::ArmoredGlass if blueprint_2d => {
                    let kit = floor::structures::kit(tower.floor);
                    let (height, face, cap) = match tk {
                        TileKind::Pillar => (54, &kit.pier, &kit.cap),
                        TileKind::ArmoredGlass => (27, &kit.glass, &kit.window),
                        _ => (32, &kit.brace, &kit.cap),
                    };
                    let height = Fixed::from_int(height);
                    let (Some(x0), Some(x1), Some(yb), Some(top), Some(north)) = (
                        snap_x(c),
                        snap_x(c + 1),
                        snap_y(r, Fixed::ZERO),
                        snap_y(r, height),
                        snap_y(r + 1, height),
                    ) else {
                        continue;
                    };
                    if x1 <= view.x
                        || x0 >= view.x + view.w
                        || yb <= view.y
                        || north >= view.y + view.h
                    {
                        continue;
                    }
                    let south_joined = tk == TileKind::ArmoredGlass
                        && r > 0
                        && tower.exposure(c, r - 1) != crate::sim::Exposure::Hidden
                        && tower.tile(c, r - 1) == TileKind::ArmoredGlass;
                    if !south_joined && let Some(tex) = face.face() {
                        p.blit(rect_from(x0, top, x1, yb), &tex);
                    }
                    if tk == TileKind::Pillar
                        && let Some(decal) = floor::murals::tower_pillar_decal(tower, c, r, 0)
                        && let Some(tex) = decal.texture()
                    {
                        p.blit(rect_from(x0, top, x1, yb), &tex);
                    }
                    if let Some(tex) = cap.face() {
                        p.blit(rect_from(x0, north, x1, top), &tex);
                    }
                }
                TileKind::WallSolid
                | TileKind::WallCracked
                | TileKind::Pillar
                | TileKind::Bulkhead => {
                    let cracked = tk == TileKind::WallCracked;
                    let south_open = r == 0 || !is_solid_wall(c, r - 1);
                    let north_open = r + 1 >= TOWER_ROWS || !is_solid_wall(c, r + 1);
                    let west_open = c == 0 || !is_solid_wall(c - 1, r);
                    let east_open = c + 1 >= TOWER_COLS || !is_solid_wall(c + 1, r);

                    // Floor-harmonized 2-tier architectural steel wall palette:
                    // darker reinforced lower dado + lighter upper metal panel.
                    let (wall_r, wall_g, wall_b) = match tower.floor {
                        1 => (34i32, 40i32, 68i32),
                        2 => (28, 46, 56),
                        3 => (42, 36, 66),
                        4 => (48, 42, 40),
                        5 => (48, 30, 42),
                        7 => (20, 46, 38),
                        _ => (38, 24, 58),
                    };
                    let shade = |dr: i32, dg: i32, db: i32| -> Color {
                        Color::rgb(
                            (wall_r + dr).clamp(0, 255) as u8,
                            (wall_g + dg).clamp(0, 255) as u8,
                            (wall_b + db).clamp(0, 255) as u8,
                        )
                    };
                    let front_col = if cracked {
                        Color::rgb(58, 34, 96)
                    } else {
                        shade(4, 4, 6)
                    };
                    let front_dado = if cracked {
                        Color::rgb(42, 24, 72)
                    } else {
                        shade(-8, -8, -10)
                    };
                    let back_col = if cracked {
                        Color::rgb(48, 28, 82)
                    } else {
                        shade(-2, -2, -2)
                    };
                    let back_dado = if cracked {
                        Color::rgb(34, 20, 62)
                    } else {
                        shade(-12, -12, -14)
                    };
                    let west_col = if cracked {
                        Color::rgb(64, 38, 106)
                    } else {
                        shade(10, 10, 12)
                    };
                    let west_dado = if cracked {
                        Color::rgb(48, 28, 80)
                    } else {
                        shade(-4, -4, -6)
                    };
                    let east_col = if cracked {
                        Color::rgb(44, 26, 76)
                    } else {
                        shade(-6, -6, -6)
                    };
                    let east_dado = if cracked {
                        Color::rgb(32, 18, 56)
                    } else {
                        shade(-14, -14, -16)
                    };
                    let roof_col = if cracked {
                        Color::rgb(74, 46, 118)
                    } else {
                        shade(16, 18, 24)
                    };
                    let seam_col = Color::rgba(14, 18, 32, 175);
                    let trim_hi = if cracked {
                        Color::rgba(202, 134, 255, glow_a)
                    } else {
                        Color::rgba(128, 152, 208, 220)
                    };
                    let trim_lo = if cracked {
                        Color::rgba(168, 108, 232, glow_a)
                    } else {
                        Color::rgba(88, 106, 158, 185)
                    };

                    if let Some((yb_s, yt_s, yt_n, ys_s)) = flat_y {
                        let (Some(x0), Some(x1)) = (snap_x(c), snap_x(c + 1)) else {
                            continue;
                        };
                        if x1 <= view.x
                            || x0 >= view.x + view.w
                            || yb_s <= view.y
                            || yt_n >= view.y + view.h
                        {
                            continue;
                        }
                        if south_open {
                            let front_rect = rect_from(x0, yt_s, x1, yb_s);
                            let wall_idx = if cracked {
                                crate::materials::WALL_CRACKED
                            } else {
                                floor_wall_tex_idx
                            };
                            let blitted = crate::materials::with_wall_tile(wall_idx, |tex| {
                                p.blit(front_rect, tex);
                            })
                            .is_some();
                            if blitted
                                && !cracked
                                && tk == TileKind::WallSolid
                                && let Some(decal) = floor::murals::tower_wall_decal(tower, c, r, 0)
                                && let Some(tex) = decal.texture()
                            {
                                p.blit(front_rect, &tex);
                            }
                            if !blitted {
                                p.fill(front_rect, front_col, Fixed::ZERO);
                                if !cracked {
                                    p.line(
                                        Point::new(x0, ys_s),
                                        Point::new(x1, ys_s),
                                        floor_wall_accent,
                                        Fixed::from_int(2),
                                    );
                                }
                                p.line(
                                    Point::new(x0, yb_s),
                                    Point::new(x1, yb_s),
                                    Color::rgb(12, 14, 26),
                                    Fixed::from_int(2),
                                );
                            }
                        }
                        let roof_rect = rect_from(x0, yt_n, x1, yt_s);
                        let roof_blitted =
                            crate::materials::with_wall_tile(crate::materials::WALL_ROOF, |tex| {
                                p.blit(roof_rect, tex);
                            })
                            .is_some();
                        if !roof_blitted {
                            p.fill(roof_rect, roof_col, Fixed::ZERO);
                        }
                        if cracked {
                            p.line(
                                Point::new(x0 + Fixed::from_int(8), yt_n + Fixed::from_int(6)),
                                Point::new(x1 - Fixed::from_int(8), yt_s - Fixed::from_int(6)),
                                Color::rgba(202, 134, 255, glow_a),
                                Fixed::from_int(3),
                            );
                            p.line(
                                Point::new(x1 - Fixed::from_int(8), yt_n + Fixed::from_int(6)),
                                Point::new(x0 + Fixed::from_int(8), yt_s - Fixed::from_int(6)),
                                Color::rgba(255, 224, 148, glow_a),
                                Fixed::from_int(2),
                            );
                            // 2.2s cycling violet-gold fissure shimmer motes on top & host-side vertical edges!
                            let shimmer_phase = ((clock_ms
                                .wrapping_add((c as u64 * 313 + r as u64 * 197) % 2200))
                                % 2200) as i32;
                            let shimmer_wave = (1100 - (shimmer_phase - 1100).abs()) * 255 / 1100;
                            let gold_a = (80 + shimmer_wave * 175 / 255).clamp(80, 255) as u8;
                            let gold_seam = Color::rgba(255, 222, 124, gold_a);
                            let violet_seam = Color::rgba(206, 132, 255, glow_a);
                            let mid_y = (yt_n + yt_s) * Fixed::HALF;
                            let dy_mote = Fixed::from_int(((shimmer_phase % 1100) * 16 / 1100) - 8);
                            if west_open {
                                // Exposed vertical west wall facing host room: jagged violet+gold fissure seam.
                                p.line(
                                    Point::new(x0, yt_n),
                                    Point::new(x0, yb_s),
                                    violet_seam,
                                    Fixed::from_int(3),
                                );
                                p.line(
                                    Point::new(x0 + Fixed::from_int(2), yt_n + Fixed::from_int(4)),
                                    Point::new(x0 + Fixed::from_int(2), yb_s - Fixed::from_int(4)),
                                    gold_seam,
                                    Fixed::ONE,
                                );
                                p.fill(
                                    Rect::new(
                                        x0 - Fixed::from_int(2),
                                        mid_y + dy_mote,
                                        Fixed::from_int(3),
                                        Fixed::from_int(3),
                                    ),
                                    gold_seam,
                                    Fixed::ZERO,
                                );
                            }
                            if east_open {
                                // Exposed vertical east wall facing host room: jagged violet+gold fissure seam.
                                p.line(
                                    Point::new(x1, yt_n),
                                    Point::new(x1, yb_s),
                                    violet_seam,
                                    Fixed::from_int(3),
                                );
                                p.line(
                                    Point::new(x1 - Fixed::from_int(2), yt_n + Fixed::from_int(4)),
                                    Point::new(x1 - Fixed::from_int(2), yb_s - Fixed::from_int(4)),
                                    gold_seam,
                                    Fixed::ONE,
                                );
                                p.fill(
                                    Rect::new(
                                        x1 - Fixed::ONE,
                                        mid_y - dy_mote,
                                        Fixed::from_int(3),
                                        Fixed::from_int(3),
                                    ),
                                    gold_seam,
                                    Fixed::ZERO,
                                );
                            }
                            if south_open {
                                p.fill(
                                    Rect::new(
                                        (x0 + x1) * Fixed::HALF + dy_mote,
                                        yt_s - Fixed::from_int(2),
                                        Fixed::from_int(3),
                                        Fixed::from_int(3),
                                    ),
                                    gold_seam,
                                    Fixed::ZERO,
                                );
                            }
                            if north_open {
                                p.fill(
                                    Rect::new(
                                        (x0 + x1) * Fixed::HALF - dy_mote,
                                        yt_n - Fixed::ONE,
                                        Fixed::from_int(3),
                                        Fixed::from_int(3),
                                    ),
                                    gold_seam,
                                    Fixed::ZERO,
                                );
                            }
                        }
                        // Vector perimeter bevels only on untextured fallback or cracked secret walls
                        // (baked `WALL_ROOF` already ships crisp pixel-art cornice borders, matching 3D).
                        if !roof_blitted || cracked {
                            if south_open {
                                p.line(
                                    Point::new(x0, yt_s),
                                    Point::new(x1, yt_s),
                                    trim_hi,
                                    Fixed::from_int(2),
                                );
                            }
                            if north_open {
                                p.line(
                                    Point::new(x0, yt_n),
                                    Point::new(x1, yt_n),
                                    trim_lo,
                                    Fixed::ONE,
                                );
                            }
                            if west_open {
                                p.line(
                                    Point::new(x0, yt_n),
                                    Point::new(x0, yt_s),
                                    trim_lo,
                                    Fixed::ONE,
                                );
                            }
                            if east_open {
                                p.line(
                                    Point::new(x1, yt_n),
                                    Point::new(x1, yt_s),
                                    trim_lo,
                                    Fixed::ONE,
                                );
                            }
                        }
                    } else if let Some(f) = proj_frame {
                        // Draw only camera-facing exposed vertical sides as 2-tier
                        // corporate steel wall panels (dark dado + brushed upper
                        // bay + glowing floor neon channel + vertical bay seams),
                        // then cap the roof on top.
                        if south_open && eye_z < wz0 {
                            floor::emit_world_quad(
                                p,
                                f,
                                [
                                    [wx0, Fixed::ZERO, wz0],
                                    [wx1, Fixed::ZERO, wz0],
                                    [wx1, stripe_h, wz0],
                                    [wx0, stripe_h, wz0],
                                ],
                                front_dado,
                            );
                            floor::emit_world_quad(
                                p,
                                f,
                                [
                                    [wx0, stripe_h, wz0],
                                    [wx1, stripe_h, wz0],
                                    [wx1, wall_h, wz0],
                                    [wx0, wall_h, wz0],
                                ],
                                front_col,
                            );
                            if cracked {
                                floor::emit_world_segment(
                                    p,
                                    f,
                                    [wx0, Fixed::ZERO, wz0],
                                    [wx1, wall_h, wz0],
                                    Color::rgba(218, 144, 255, glow_a),
                                    Fixed::from_int(3),
                                );
                                floor::emit_world_segment(
                                    p,
                                    f,
                                    [wx1, Fixed::ZERO, wz0],
                                    [wx0, wall_h, wz0],
                                    Color::rgba(255, 214, 118, glow_a),
                                    Fixed::from_int(2),
                                );
                                // 3D neon glitch chevron graffiti on south cracked wall face.
                                let xm = (wx0 + wx1) * Fixed::HALF;
                                let y_hi = wall_h * Fixed::from_ratio(82, 100);
                                let y_mid = wall_h * Fixed::from_ratio(66, 100);
                                let y_lo = wall_h * Fixed::from_ratio(50, 100);
                                let neon_c = Color::rgba(92, 246, 255, glow_a);
                                floor::emit_world_segment(
                                    p,
                                    f,
                                    [wx0 + Fixed::from_int(14), y_hi, wz0],
                                    [xm, y_mid, wz0],
                                    neon_c,
                                    Fixed::from_int(2),
                                );
                                floor::emit_world_segment(
                                    p,
                                    f,
                                    [wx0 + Fixed::from_int(14), y_lo, wz0],
                                    [xm, y_mid, wz0],
                                    neon_c,
                                    Fixed::from_int(2),
                                );
                            } else {
                                floor::emit_world_segment(
                                    p,
                                    f,
                                    [wx0, stripe_h, wz0],
                                    [wx1, stripe_h, wz0],
                                    floor_wall_accent,
                                    Fixed::from_int(2),
                                );
                                floor::emit_world_segment(
                                    p,
                                    f,
                                    [wx0, Fixed::ZERO, wz0],
                                    [wx0, wall_h, wz0],
                                    seam_col,
                                    Fixed::ONE,
                                );
                            }
                            floor::emit_world_segment(
                                p,
                                f,
                                [wx0, Fixed::ZERO, wz0],
                                [wx1, Fixed::ZERO, wz0],
                                Color::rgb(12, 14, 26),
                                Fixed::from_int(2),
                            );
                        }
                        if north_open && eye_z > wz1 {
                            floor::emit_world_quad(
                                p,
                                f,
                                [
                                    [wx1, Fixed::ZERO, wz1],
                                    [wx0, Fixed::ZERO, wz1],
                                    [wx0, stripe_h, wz1],
                                    [wx1, stripe_h, wz1],
                                ],
                                back_dado,
                            );
                            floor::emit_world_quad(
                                p,
                                f,
                                [
                                    [wx1, stripe_h, wz1],
                                    [wx0, stripe_h, wz1],
                                    [wx0, wall_h, wz1],
                                    [wx1, wall_h, wz1],
                                ],
                                back_col,
                            );
                            if cracked {
                                floor::emit_world_segment(
                                    p,
                                    f,
                                    [wx0, Fixed::ZERO, wz1],
                                    [wx1, wall_h, wz1],
                                    Color::rgba(218, 144, 255, glow_a),
                                    Fixed::from_int(3),
                                );
                                // 3D neon glitch chevron graffiti on north cracked wall face.
                                let xm = (wx0 + wx1) * Fixed::HALF;
                                let y_hi = wall_h * Fixed::from_ratio(82, 100);
                                let y_mid = wall_h * Fixed::from_ratio(66, 100);
                                let y_lo = wall_h * Fixed::from_ratio(50, 100);
                                let neon_c = Color::rgba(92, 246, 255, glow_a);
                                floor::emit_world_segment(
                                    p,
                                    f,
                                    [wx1 - Fixed::from_int(14), y_hi, wz1],
                                    [xm, y_mid, wz1],
                                    neon_c,
                                    Fixed::from_int(2),
                                );
                                floor::emit_world_segment(
                                    p,
                                    f,
                                    [wx1 - Fixed::from_int(14), y_lo, wz1],
                                    [xm, y_mid, wz1],
                                    neon_c,
                                    Fixed::from_int(2),
                                );
                            } else {
                                floor::emit_world_segment(
                                    p,
                                    f,
                                    [wx0, stripe_h, wz1],
                                    [wx1, stripe_h, wz1],
                                    floor_wall_accent,
                                    Fixed::from_int(2),
                                );
                                floor::emit_world_segment(
                                    p,
                                    f,
                                    [wx0, Fixed::ZERO, wz1],
                                    [wx0, wall_h, wz1],
                                    seam_col,
                                    Fixed::ONE,
                                );
                            }
                            floor::emit_world_segment(
                                p,
                                f,
                                [wx0, Fixed::ZERO, wz1],
                                [wx1, Fixed::ZERO, wz1],
                                Color::rgb(12, 14, 26),
                                Fixed::from_int(2),
                            );
                        }
                        if west_open && eye_x < wx0 {
                            floor::emit_world_quad(
                                p,
                                f,
                                [
                                    [wx0, Fixed::ZERO, wz1],
                                    [wx0, Fixed::ZERO, wz0],
                                    [wx0, stripe_h, wz0],
                                    [wx0, stripe_h, wz1],
                                ],
                                west_dado,
                            );
                            floor::emit_world_quad(
                                p,
                                f,
                                [
                                    [wx0, stripe_h, wz1],
                                    [wx0, stripe_h, wz0],
                                    [wx0, wall_h, wz0],
                                    [wx0, wall_h, wz1],
                                ],
                                west_col,
                            );
                            if cracked {
                                floor::emit_world_segment(
                                    p,
                                    f,
                                    [wx0, Fixed::ZERO, wz0],
                                    [wx0, wall_h, wz1],
                                    Color::rgba(218, 144, 255, glow_a),
                                    Fixed::from_int(3),
                                );
                                // 3D-exclusive neon glitch chevron graffiti on vertical cracked wall face.
                                let zm = (wz0 + wz1) * Fixed::HALF;
                                let y_hi = wall_h * Fixed::from_ratio(82, 100);
                                let y_mid = wall_h * Fixed::from_ratio(66, 100);
                                let y_lo = wall_h * Fixed::from_ratio(50, 100);
                                let neon_c = Color::rgba(92, 246, 255, glow_a);
                                floor::emit_world_segment(
                                    p,
                                    f,
                                    [wx0, y_hi, wz0 + Fixed::from_int(14)],
                                    [wx0, y_mid, zm],
                                    neon_c,
                                    Fixed::from_int(2),
                                );
                                floor::emit_world_segment(
                                    p,
                                    f,
                                    [wx0, y_lo, wz0 + Fixed::from_int(14)],
                                    [wx0, y_mid, zm],
                                    neon_c,
                                    Fixed::from_int(2),
                                );
                            } else {
                                floor::emit_world_segment(
                                    p,
                                    f,
                                    [wx0, stripe_h, wz0],
                                    [wx0, stripe_h, wz1],
                                    floor_wall_accent,
                                    Fixed::from_int(2),
                                );
                                floor::emit_world_segment(
                                    p,
                                    f,
                                    [wx0, Fixed::ZERO, wz0],
                                    [wx0, wall_h, wz0],
                                    seam_col,
                                    Fixed::ONE,
                                );
                            }
                            floor::emit_world_segment(
                                p,
                                f,
                                [wx0, Fixed::ZERO, wz0],
                                [wx0, Fixed::ZERO, wz1],
                                Color::rgb(12, 14, 26),
                                Fixed::from_int(2),
                            );
                        }
                        if east_open && eye_x > wx1 {
                            floor::emit_world_quad(
                                p,
                                f,
                                [
                                    [wx1, Fixed::ZERO, wz0],
                                    [wx1, Fixed::ZERO, wz1],
                                    [wx1, stripe_h, wz1],
                                    [wx1, stripe_h, wz0],
                                ],
                                east_dado,
                            );
                            floor::emit_world_quad(
                                p,
                                f,
                                [
                                    [wx1, stripe_h, wz0],
                                    [wx1, stripe_h, wz1],
                                    [wx1, wall_h, wz1],
                                    [wx1, wall_h, wz0],
                                ],
                                east_col,
                            );
                            if cracked {
                                floor::emit_world_segment(
                                    p,
                                    f,
                                    [wx1, Fixed::ZERO, wz0],
                                    [wx1, wall_h, wz1],
                                    Color::rgba(218, 144, 255, glow_a),
                                    Fixed::from_int(3),
                                );
                                // 3D-exclusive neon glitch chevron graffiti on vertical cracked wall face.
                                let zm = (wz0 + wz1) * Fixed::HALF;
                                let y_hi = wall_h * Fixed::from_ratio(82, 100);
                                let y_mid = wall_h * Fixed::from_ratio(66, 100);
                                let y_lo = wall_h * Fixed::from_ratio(50, 100);
                                let neon_c = Color::rgba(92, 246, 255, glow_a);
                                floor::emit_world_segment(
                                    p,
                                    f,
                                    [wx1, y_hi, wz1 - Fixed::from_int(14)],
                                    [wx1, y_mid, zm],
                                    neon_c,
                                    Fixed::from_int(2),
                                );
                                floor::emit_world_segment(
                                    p,
                                    f,
                                    [wx1, y_lo, wz1 - Fixed::from_int(14)],
                                    [wx1, y_mid, zm],
                                    neon_c,
                                    Fixed::from_int(2),
                                );
                            } else {
                                floor::emit_world_segment(
                                    p,
                                    f,
                                    [wx1, stripe_h, wz0],
                                    [wx1, stripe_h, wz1],
                                    floor_wall_accent,
                                    Fixed::from_int(2),
                                );
                                floor::emit_world_segment(
                                    p,
                                    f,
                                    [wx1, Fixed::ZERO, wz0],
                                    [wx1, wall_h, wz0],
                                    seam_col,
                                    Fixed::ONE,
                                );
                            }
                            floor::emit_world_segment(
                                p,
                                f,
                                [wx1, Fixed::ZERO, wz0],
                                [wx1, Fixed::ZERO, wz1],
                                Color::rgb(12, 14, 26),
                                Fixed::from_int(2),
                            );
                        }
                        floor::emit_world_quad(
                            p,
                            f,
                            [
                                [wx0, wall_h, wz0],
                                [wx1, wall_h, wz0],
                                [wx1, wall_h, wz1],
                                [wx0, wall_h, wz1],
                            ],
                            roof_col,
                        );
                        if cracked {
                            floor::emit_world_segment(
                                p,
                                f,
                                [wx0, wall_h, wz0],
                                [wx1, wall_h, wz1],
                                Color::rgba(202, 134, 255, glow_a),
                                Fixed::from_int(2),
                            );
                            floor::emit_world_segment(
                                p,
                                f,
                                [wx1, wall_h, wz0],
                                [wx0, wall_h, wz1],
                                Color::rgba(255, 224, 148, glow_a),
                                Fixed::from_int(2),
                            );
                        }
                        if south_open {
                            floor::emit_world_segment(
                                p,
                                f,
                                [wx0, wall_h, wz0],
                                [wx1, wall_h, wz0],
                                trim_hi,
                                Fixed::from_int(2),
                            );
                        }
                        if north_open {
                            floor::emit_world_segment(
                                p,
                                f,
                                [wx0, wall_h, wz1],
                                [wx1, wall_h, wz1],
                                trim_lo,
                                Fixed::from_int(2),
                            );
                        }
                        if west_open {
                            floor::emit_world_segment(
                                p,
                                f,
                                [wx0, wall_h, wz0],
                                [wx0, wall_h, wz1],
                                trim_lo,
                                Fixed::from_int(2),
                            );
                        }
                        if east_open {
                            floor::emit_world_segment(
                                p,
                                f,
                                [wx1, wall_h, wz0],
                                [wx1, wall_h, wz1],
                                trim_lo,
                                Fixed::from_int(2),
                            );
                        }
                    }
                }
                TileKind::WallGlass | TileKind::ArmoredGlass => {
                    // Window block. Unexplored interiors stay dark behind the glass.
                    let same_glass = |col: usize, row: usize| -> bool {
                        tower.exposure(col, row) != crate::sim::Exposure::Hidden
                            && tower.tile(col, row) == tk
                    };
                    if let Some((yb_s, yt_s, yt_n, _)) = flat_y {
                        let (Some(x0), Some(x1)) = (snap_x(c), snap_x(c + 1)) else {
                            continue;
                        };
                        if x1 <= view.x
                            || x0 >= view.x + view.w
                            || yb_s <= view.y
                            || yt_n >= view.y + view.h
                        {
                            continue;
                        }
                        let south_glass = r > 0 && same_glass(c, r - 1);
                        let north_glass = r + 1 < TOWER_ROWS && same_glass(c, r + 1);
                        paint_wall_glass_2d_cell(
                            p,
                            floor::structures::kit(tower.floor),
                            x0,
                            x1,
                            yb_s,
                            yt_s,
                            yt_n,
                            south_glass,
                            north_glass,
                        );
                    } else if let Some(f) = proj_frame {
                        let pane_col = Color::rgba(72, 222, 255, 56);
                        let cap_pane = Color::rgba(128, 240, 255, 76);
                        let frame_col = Color::rgba(154, 242, 255, 215);
                        let cap_col = Color::rgba(210, 252, 255, 235);
                        let sheen_col = Color::rgba(220, 252, 255, 130);
                        let is_joined = |col, row| is_solid_wall(col, row) || same_glass(col, row);
                        let south_open = r == 0 || !is_joined(c, r - 1);
                        let north_open = r + 1 >= TOWER_ROWS || !is_joined(c, r + 1);
                        let west_open = c == 0 || !is_joined(c - 1, r);
                        let east_open = c + 1 >= TOWER_COLS || !is_joined(c + 1, r);
                        // Translucent frosted cyan glass panes + aluminum mullions + specular sheen.
                        if south_open && eye_z < wz0 {
                            floor::emit_world_quad(
                                p,
                                f,
                                [
                                    [wx0, Fixed::ZERO, wz0],
                                    [wx1, Fixed::ZERO, wz0],
                                    [wx1, wall_h, wz0],
                                    [wx0, wall_h, wz0],
                                ],
                                pane_col,
                            );
                        }
                        if north_open && eye_z > wz1 {
                            floor::emit_world_quad(
                                p,
                                f,
                                [
                                    [wx1, Fixed::ZERO, wz1],
                                    [wx0, Fixed::ZERO, wz1],
                                    [wx0, wall_h, wz1],
                                    [wx1, wall_h, wz1],
                                ],
                                pane_col,
                            );
                        }
                        if west_open && eye_x < wx0 {
                            floor::emit_world_quad(
                                p,
                                f,
                                [
                                    [wx0, Fixed::ZERO, wz1],
                                    [wx0, Fixed::ZERO, wz0],
                                    [wx0, wall_h, wz0],
                                    [wx0, wall_h, wz1],
                                ],
                                pane_col,
                            );
                        }
                        if east_open && eye_x > wx1 {
                            floor::emit_world_quad(
                                p,
                                f,
                                [
                                    [wx1, Fixed::ZERO, wz0],
                                    [wx1, Fixed::ZERO, wz1],
                                    [wx1, wall_h, wz1],
                                    [wx1, wall_h, wz0],
                                ],
                                pane_col,
                            );
                        }
                        floor::emit_world_quad(
                            p,
                            f,
                            [
                                [wx0, wall_h, wz0],
                                [wx1, wall_h, wz0],
                                [wx1, wall_h, wz1],
                                [wx0, wall_h, wz1],
                            ],
                            cap_pane,
                        );
                        floor::emit_world_segment(
                            p,
                            f,
                            [wx0, Fixed::ZERO, wz0],
                            [wx0, wall_h, wz0],
                            frame_col,
                            Fixed::from_int(2),
                        );
                        floor::emit_world_segment(
                            p,
                            f,
                            [wx1, Fixed::ZERO, wz0],
                            [wx1, wall_h, wz0],
                            frame_col,
                            Fixed::from_int(2),
                        );
                        floor::emit_world_segment(
                            p,
                            f,
                            [wx0, Fixed::ZERO, wz1],
                            [wx0, wall_h, wz1],
                            frame_col,
                            Fixed::from_int(2),
                        );
                        floor::emit_world_segment(
                            p,
                            f,
                            [wx1, Fixed::ZERO, wz1],
                            [wx1, wall_h, wz1],
                            frame_col,
                            Fixed::from_int(2),
                        );
                        if south_open {
                            floor::emit_world_segment(
                                p,
                                f,
                                [wx0, wall_h, wz0],
                                [wx1, wall_h, wz0],
                                cap_col,
                                Fixed::from_int(2),
                            );
                            floor::emit_world_segment(
                                p,
                                f,
                                [wx0, Fixed::ZERO, wz0],
                                [wx1, wall_h, wz0],
                                sheen_col,
                                Fixed::ONE,
                            );
                        }
                        if north_open {
                            floor::emit_world_segment(
                                p,
                                f,
                                [wx0, wall_h, wz1],
                                [wx1, wall_h, wz1],
                                cap_col,
                                Fixed::from_int(2),
                            );
                            floor::emit_world_segment(
                                p,
                                f,
                                [wx0, Fixed::ZERO, wz1],
                                [wx1, wall_h, wz1],
                                sheen_col,
                                Fixed::ONE,
                            );
                        }
                        if west_open {
                            floor::emit_world_segment(
                                p,
                                f,
                                [wx0, wall_h, wz0],
                                [wx0, wall_h, wz1],
                                cap_col,
                                Fixed::from_int(2),
                            );
                        }
                        if east_open {
                            floor::emit_world_segment(
                                p,
                                f,
                                [wx1, wall_h, wz0],
                                [wx1, wall_h, wz1],
                                cap_col,
                                Fixed::from_int(2),
                            );
                        }
                    }
                }
                TileKind::DoorLaser | TileKind::DoorVault => {
                    let is_vault = tk == TileKind::DoorVault;
                    let beam_col = if is_vault {
                        Color::rgba(255, 212, 86, glow_a)
                    } else {
                        Color::rgba(255, 92, 118, glow_a)
                    };
                    let pylon_col = Color::rgba(148, 162, 206, 225);
                    let zm = (wz0 + wz1) / 2;
                    let xm = (wx0 + wx1) / 2;
                    let horiz = tower.horizontal_gate(c, r);
                    if blueprint_2d {
                        if !horiz {
                            // East/west entrances run along the north/south
                            // axis. Align the twin beams with the side jambs.
                            for d in [-10, 10] {
                                let x = xm + Fixed::from_int(d);
                                if let (Some(a), Some(b)) = (
                                    project(cam, view, [x, wall_h / 2, wz0]),
                                    project(cam, view, [x, wall_h / 2, wz1]),
                                ) {
                                    p.line(a, b, beam_col, Fixed::from_int(3));
                                    p.fill(
                                        Rect::new(
                                            a.x - Fixed::from_int(3),
                                            a.y - Fixed::from_int(3),
                                            Fixed::from_int(6),
                                            Fixed::from_int(6),
                                        ),
                                        pylon_col,
                                        Fixed::ZERO,
                                    );
                                }
                            }
                        } else if let (Some(tl), Some(br)) = (
                            project(cam, view, [wx0, wall_h, zm]),
                            project(cam, view, [wx1, Fixed::ZERO, zm]),
                        ) {
                            let gw = (br.x - tl.x).abs().max(Fixed::from_int(8));
                            let gh = (br.y - tl.y).abs().max(Fixed::from_int(8));
                            let dst = Rect::new(tl.x.min(br.x), tl.y.min(br.y), gw, gh);
                            let blitted = if is_vault {
                                crate::materials::with_wall_tile(
                                    crate::materials::WALL_VAULT_GATE,
                                    |tex| p.blit(dst, tex),
                                )
                                .is_some()
                            } else if let Some(tex) =
                                floor::structures::kit(tower.floor).laser_gate.face()
                            {
                                p.blit(dst, &tex);
                                true
                            } else {
                                false
                            };
                            if !blitted {
                                for frac in [25, 55, 85] {
                                    let bh = wall_h * Fixed::from_ratio(frac, 100);
                                    if let (Some(l), Some(r_pt)) = (
                                        project(cam, view, [wx0, bh, zm]),
                                        project(cam, view, [wx1, bh, zm]),
                                    ) {
                                        p.line(l, r_pt, beam_col, Fixed::from_int(3));
                                    }
                                }
                                if let (Some(bl), Some(tl), Some(br), Some(tr)) = (
                                    project(cam, view, [wx0, Fixed::ZERO, zm]),
                                    project(cam, view, [wx0, wall_h, zm]),
                                    project(cam, view, [wx1, Fixed::ZERO, zm]),
                                    project(cam, view, [wx1, wall_h, zm]),
                                ) {
                                    p.line(bl, tl, pylon_col, Fixed::from_int(3));
                                    p.line(br, tr, pylon_col, Fixed::from_int(3));
                                }
                            }
                        }
                    } else if let Some(f) = proj_frame {
                        for frac in [25, 55, 85] {
                            let bh = wall_h * Fixed::from_ratio(frac, 100);
                            if horiz {
                                floor::emit_world_segment(
                                    p,
                                    f,
                                    [wx0, bh, zm],
                                    [wx1, bh, zm],
                                    beam_col,
                                    Fixed::from_int(3),
                                );
                            } else {
                                floor::emit_world_segment(
                                    p,
                                    f,
                                    [xm, bh, wz0],
                                    [xm, bh, wz1],
                                    beam_col,
                                    Fixed::from_int(3),
                                );
                            }
                        }
                        let (p0, p1) = if horiz {
                            ([wx0, Fixed::ZERO, zm], [wx1, Fixed::ZERO, zm])
                        } else {
                            ([xm, Fixed::ZERO, wz0], [xm, Fixed::ZERO, wz1])
                        };
                        floor::emit_world_segment(
                            p,
                            f,
                            p0,
                            [p0[0], wall_h, p0[2]],
                            pylon_col,
                            Fixed::from_int(3),
                        );
                        floor::emit_world_segment(
                            p,
                            f,
                            p1,
                            [p1[0], wall_h, p1[2]],
                            pylon_col,
                            Fixed::from_int(3),
                        );
                        // 3D neon lintel chevron signage above locked Vault Laser Gates.
                        if is_vault && !tower.vault_unlocked {
                            let lintel_y = wall_h + Fixed::from_int(8);
                            let peak_y = wall_h + Fixed::from_int(16);
                            let sign_col = Color::rgba(255, 224, 96, glow_a);
                            let (a, mid, b) = if horiz {
                                (
                                    [wx0 + Fixed::from_int(16), lintel_y, zm],
                                    [xm, peak_y, zm],
                                    [wx1 - Fixed::from_int(16), lintel_y, zm],
                                )
                            } else {
                                (
                                    [xm, lintel_y, wz0 + Fixed::from_int(16)],
                                    [xm, peak_y, zm],
                                    [xm, lintel_y, wz1 - Fixed::from_int(16)],
                                )
                            };
                            floor::emit_world_segment(p, f, a, mid, sign_col, Fixed::from_int(2));
                            floor::emit_world_segment(p, f, b, mid, sign_col, Fixed::from_int(2));
                        }
                    }
                }
                TileKind::Void
                | TileKind::Floor
                | TileKind::DoorOpen
                | TileKind::Gap
                | TileKind::Plinth => {}
            }
        }
    }
    false
}

/// Shared 2D top-down frosted `TileKind::WallGlass` block renderer used by both
/// Tower mode and Classic waves (omitting internal seams on joined N-S runs).
#[allow(clippy::too_many_arguments)]
fn paint_wall_glass_2d_cell(
    p: &mut ArenaPainter<'_, '_>,
    kit: &floor::structures::Kit,
    x0: Fixed,
    x1: Fixed,
    yb_s: Fixed,
    yt_s: Fixed,
    yt_n: Fixed,
    south_glass: bool,
    north_glass: bool,
) {
    let rect_from = |a: Fixed, b: Fixed, c: Fixed, d: Fixed| -> Rect {
        let l = a.min(c);
        let r = a.max(c);
        let t = b.min(d);
        let bot = b.max(d);
        Rect::new(l, t, (r - l).max(Fixed::ONE), (bot - t).max(Fixed::ONE))
    };
    let mut front_blitted = false;
    if !south_glass {
        let front_rect = rect_from(x0, yt_s, x1, yb_s);
        front_blitted = crate::materials::with_wall_tile(crate::materials::WALL_GLASS, |tex| {
            p.blit(front_rect, tex);
        })
        .is_some();
        if !front_blitted {
            p.fill(front_rect, Color::rgba(76, 224, 255, 76), Fixed::ZERO);
        }
    }
    let cap_rect = rect_from(x0, yt_n, x1, yt_s);
    let cap_blitted = if let Some(tex) = kit.pane_cap.face() {
        p.blit(cap_rect, &tex);
        true
    } else {
        p.fill(cap_rect, Color::rgba(128, 238, 255, 96), Fixed::ZERO);
        false
    };
    if !south_glass && !front_blitted {
        p.line(
            Point::new(x0, yb_s),
            Point::new(x1, yt_s),
            Color::rgba(220, 252, 255, 145),
            Fixed::ONE,
        );
        p.line(
            Point::new(x0, yb_s),
            Point::new(x0, yt_s),
            Color::rgba(154, 242, 255, 200),
            Fixed::from_int(2),
        );
        p.line(
            Point::new(x1, yb_s),
            Point::new(x1, yt_s),
            Color::rgba(154, 242, 255, 200),
            Fixed::from_int(2),
        );
    }
    if !cap_blitted {
        if !south_glass {
            p.line(
                Point::new(x0, yt_s),
                Point::new(x1, yt_s),
                Color::rgba(206, 252, 255, 235),
                Fixed::from_int(2),
            );
        }
        if !north_glass {
            p.line(
                Point::new(x0, yt_n),
                Point::new(x1, yt_n),
                Color::rgba(206, 252, 255, 220),
                Fixed::from_int(2),
            );
        }
    }
}

/// Render breakable `TileKind::WallGlass` dividers placed by `layout_classic_floor`
/// in 2D top-down Classic waves (`!tower.active && tower.has_floor()`).
fn paint_classic_glass_2d(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    tower: &crate::sim::TowerState,
) {
    use crate::sim::{TOWER_COLS, TOWER_ROWS, TOWER_TILE, TileKind};
    let rm = tower.rooms[0];
    if !rm.active || rm.w == 0 || rm.h == 0 {
        return;
    }
    let half = visible_half(cam, view);
    let reach_x = half[0] + Fixed::from_int(160);
    let reach_z = half[1] + Fixed::from_int(160);
    let c0 = ((cam.center[0] - reach_x).to_int() / TOWER_TILE).clamp(
        i32::from(rm.x0),
        i32::from(rm.x0 + rm.w - 1).min(TOWER_COLS as i32 - 1),
    ) as usize;
    let c1 = ((cam.center[0] + reach_x).to_int() / TOWER_TILE).clamp(
        i32::from(rm.x0),
        i32::from(rm.x0 + rm.w - 1).min(TOWER_COLS as i32 - 1),
    ) as usize;
    let r0 = ((cam.center[2] - reach_z).to_int() / TOWER_TILE).clamp(
        i32::from(rm.y0),
        i32::from(rm.y0 + rm.h - 1).min(TOWER_ROWS as i32 - 1),
    ) as usize;
    let r1 = ((cam.center[2] + reach_z).to_int() / TOWER_TILE).clamp(
        i32::from(rm.y0),
        i32::from(rm.y0 + rm.h - 1).min(TOWER_ROWS as i32 - 1),
    ) as usize;
    let wall_h = Fixed::from_int(24);
    let snap_x = |col: usize| -> Option<Fixed> {
        project(
            cam,
            view,
            [
                Fixed::from_int(col as i32 * TOWER_TILE),
                Fixed::ZERO,
                cam.center[2],
            ],
        )
        .map(|pt| pt.x)
    };
    let snap_y = |row: usize, h: Fixed| -> Option<Fixed> {
        project(
            cam,
            view,
            [cam.center[0], h, Fixed::from_int(row as i32 * TOWER_TILE)],
        )
        .map(|pt| pt.y)
    };
    // Back-to-front (North -> South) so closer southern faces overlap cleanly.
    for r in (r0..=r1).rev() {
        let (Some(yb_s), Some(yt_s), Some(yt_n)) = (
            snap_y(r, Fixed::ZERO),
            snap_y(r, wall_h),
            snap_y(r + 1, wall_h),
        ) else {
            continue;
        };
        if yb_s <= view.y || yt_n >= view.y + view.h {
            continue;
        }
        for c in c0..=c1 {
            if tower.tile(c, r) != TileKind::WallGlass {
                continue;
            }
            let (Some(x0), Some(x1)) = (snap_x(c), snap_x(c + 1)) else {
                continue;
            };
            if x1 <= view.x || x0 >= view.x + view.w {
                continue;
            }
            let south_glass = r > 0 && tower.tile(c, r - 1) == TileKind::WallGlass;
            let north_glass = r + 1 < TOWER_ROWS && tower.tile(c, r + 1) == TileKind::WallGlass;
            paint_wall_glass_2d_cell(
                p,
                floor::structures::kit(0),
                x0,
                x1,
                yb_s,
                yt_s,
                yt_n,
                south_glass,
                north_glass,
            );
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
    let squash = Fixed::sin_deg(cam.pitch_deg).max(Fixed::from_ratio(3, 10));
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
    shadow_alpha(p, cam, view, x, y, radius, 100);
}

fn shadow_alpha(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    x: Fixed,
    y: Fixed,
    radius: Fixed,
    alpha_pct: i32,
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
    let (s, c) = (Fixed::sin_deg(cam.yaw_deg), Fixed::cos_deg(cam.yaw_deg));
    let rx = project(cam, view, [base[0] + c * r, Fixed::ZERO, base[2] - s * r])
        .map(|q| (q.x - center.x).abs())
        .unwrap_or(r);
    let ry = project(cam, view, [base[0] + s * r, Fixed::ZERO, base[2] + c * r])
        .map(|q| (q.y - center.y).abs())
        .unwrap_or(r);
    // Crisp 2-tier pixel-stepped ground contact shadow: directional world-space
    // sun-cast penumbra plus a tight, deep contact-AO umbra anchored directly
    // beneath the actor's feet (`center`) so pale models never float.
    let pen = shadow_penumbra_center(cam, view, base, center);
    let cx = pen.x.to_int() & !1;
    let cy = pen.y.to_int() & !1;
    let ax = center.x.to_int() & !1;
    let ay = center.y.to_int() & !1;
    let hw = ((rx.to_int() + 1) & !1).max(4);
    let hh = ((ry.to_int() + 1) & !1).max(2);
    let mid_h = (hh & !1).max(2);
    let cap_h = ((hh / 2) & !1).max(2);
    let cap_w = ((hw * 3 / 4) & !1).max(2);
    let pct = alpha_pct.clamp(10, 100);
    let penumbra = Color::rgba(6, 5, 18, (86 * pct / 100) as u8);
    let umbra = Color::rgba(4, 3, 14, (158 * pct / 100) as u8);
    p.fill(
        Rect::new(
            Fixed::from_int(cx - hw),
            Fixed::from_int(cy - mid_h / 2),
            Fixed::from_int(hw * 2),
            Fixed::from_int(mid_h),
        ),
        penumbra,
        Fixed::ZERO,
    );
    if hh >= 4 {
        p.fill(
            Rect::new(
                Fixed::from_int(cx - cap_w),
                Fixed::from_int(cy - mid_h / 2 - cap_h),
                Fixed::from_int(cap_w * 2),
                Fixed::from_int(cap_h),
            ),
            penumbra,
            Fixed::ZERO,
        );
        p.fill(
            Rect::new(
                Fixed::from_int(cx - cap_w),
                Fixed::from_int(cy + mid_h / 2),
                Fixed::from_int(cap_w * 2),
                Fixed::from_int(cap_h),
            ),
            penumbra,
            Fixed::ZERO,
        );
    }
    // Tight dark contact-AO umbra directly beneath the actor's feet.
    let uw = ((hw * 64 / 100) & !1).max(2);
    let uh = ((mid_h * 72 / 100) & !1).max(2);
    p.fill(
        Rect::new(
            Fixed::from_int(ax - uw),
            Fixed::from_int(ay - uh / 2),
            Fixed::from_int(uw * 2),
            Fixed::from_int(uh),
        ),
        umbra,
        Fixed::ZERO,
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
pub(super) const fn cell_hash(ix: i32, iz: i32) -> u32 {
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

/// Translucent ground-plane elemental liquid puddles (Coffee, Oil, Cryo,
/// BurningOil base, SteamMist damp floor sheen, IcedAmericano). Drawn strictly
/// in `ArenaGround` BEFORE extruded Tower walls, actor shadows, and `StackViewport`
/// so tile grout shows subtly through the liquid and the 3D voxel hero/enemies
/// always stand crisp and unobstructed ON TOP of every puddle!
fn elemental_surfaces(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &crate::sim::Sim,
    clock_ms: u64,
) {
    use crate::materials::{
        FX_PUDDLE_BURN_OIL, FX_PUDDLE_COFFEE, FX_PUDDLE_CRYO, FX_PUDDLE_ICED_AMERICANO,
        FX_PUDDLE_OIL, FX_PUDDLE_STEAM, with_pixel_fx,
    };
    use crate::sim::SurfaceKind;

    let squash = Fixed::sin_deg(cam.pitch_deg).max(Fixed::from_ratio(28, 100));
    let smooth_deg = ((clock_ms / 6) % 360) as i32;

    for patch in &sim.world_props.patches {
        if !patch.active || !sim.tower.live_at(patch.x, patch.y) {
            continue;
        }
        let base = [fixed(patch.x), Fixed::ZERO, fixed(patch.y)];
        let Some(c) = project(cam, view, base) else {
            continue;
        };
        let fade = (patch.life / Fixed::from_int(2)).clamp(Fixed::ZERO, Fixed::ONE);
        if fade <= Fixed::ZERO {
            continue;
        }
        let scale = Fixed::from_ratio(66, 100) + fade * Fixed::from_ratio(34, 100);
        let rx = radius_px(cam, view, base, fixed(patch.radius)) * scale;
        let ry = (rx * squash).max(Fixed::from_int(4));
        let pad_x = rx * Fixed::from_ratio(12, 10) + Fixed::from_int(8);
        let pad_y = ry * Fixed::from_ratio(12, 10) + Fixed::from_int(8);
        if c.x + pad_x < view.x
            || c.x - pad_x > view.x + view.w
            || c.y + pad_y < view.y
            || c.y - pad_y > view.y + view.h
        {
            continue;
        }
        let seed = ((patch.x.to_int().unsigned_abs().wrapping_mul(73))
            ^ (patch.y.to_int().unsigned_abs().wrapping_mul(151))) as i32;

        // Crisp 2px-aligned pixel-art organic puddle sprite from `pixel_fx.mirx`.
        let fx_idx = match patch.kind {
            SurfaceKind::Coffee => FX_PUDDLE_COFFEE,
            SurfaceKind::Oil => FX_PUDDLE_OIL,
            SurfaceKind::Cryo => FX_PUDDLE_CRYO,
            SurfaceKind::BurningOil => FX_PUDDLE_BURN_OIL,
            SurfaceKind::SteamMist => FX_PUDDLE_STEAM,
            SurfaceKind::IcedAmericano => FX_PUDDLE_ICED_AMERICANO,
        };
        let dw = (((rx * Fixed::from_ratio(205, 100)).to_int() + 1) & !1).clamp(8, 288);
        let dh = (((ry * Fixed::from_ratio(205, 100)).to_int() + 1) & !1).clamp(6, 224);
        let cx = c.x.to_int() & !1;
        let cy = c.y.to_int() & !1;
        let dst = Rect::new(
            Fixed::from_int(cx - dw / 2),
            Fixed::from_int(cy - dh / 2),
            Fixed::from_int(dw),
            Fixed::from_int(dh),
        );
        let puddle_opa = (fade * Fixed::from_int(255)).to_int().clamp(0, 255) as u8;
        with_pixel_fx(fx_idx, |tex| p.blit_alpha(dst, tex, puddle_opa));

        // Smooth 60Hz element-specific 2px pixel micro-animations (zero coarse stepping).
        let a_scale = |base_a: u8| -> u8 {
            (Fixed::from_int(i32::from(base_a)) * fade)
                .to_int()
                .clamp(0, 255) as u8
        };
        match patch.kind {
            SurfaceKind::Coffee => {
                // Smoothly drifting 6x2 pixel espresso crema bubbles across the puddle.
                let ang = Fixed::from_int((smooth_deg + seed) % 360);
                let off_x = (Fixed::cos_deg(ang) * Fixed::from_int((dw / 4).max(4))).to_int() & !1;
                let off_y =
                    (Fixed::sin_deg(ang * 2) * Fixed::from_int((dh / 5).max(2))).to_int() & !1;
                p.fill(
                    Rect::new(
                        Fixed::from_int(cx + off_x - 2),
                        Fixed::from_int(cy + off_y - 2),
                        Fixed::from_int(6),
                        Fixed::from_int(2),
                    ),
                    Color::rgba(232, 186, 128, a_scale(135)),
                    Fixed::ZERO,
                );
            }
            SurfaceKind::Oil => {
                // Smoothly gliding violet & cyan iridescent pixel slick bars.
                let shift = (Fixed::sin_deg(Fixed::from_int((smooth_deg + seed) % 360))
                    * Fixed::from_int(10))
                .to_int()
                    & !1;
                p.fill(
                    Rect::new(
                        Fixed::from_int(cx - dw / 6 + shift),
                        Fixed::from_int(cy - dh / 8),
                        Fixed::from_int(8),
                        Fixed::from_int(2),
                    ),
                    Color::rgba(176, 102, 255, a_scale(135)),
                    Fixed::ZERO,
                );
                p.fill(
                    Rect::new(
                        Fixed::from_int(cx + dw / 10 - shift),
                        Fixed::from_int(cy + dh / 8),
                        Fixed::from_int(6),
                        Fixed::from_int(2),
                    ),
                    Color::rgba(78, 228, 218, a_scale(125)),
                    Fixed::ZERO,
                );
            }
            SurfaceKind::Cryo => {
                // 3 staggered twinkling crystalline pixel `+` frost glints & ice facets.
                for k in 0..3i32 {
                    let phase = (smooth_deg * 2 + seed + k * 123) % 360;
                    let pulse = (Fixed::sin_deg(Fixed::from_int(phase)) + Fixed::ONE) * Fixed::HALF;
                    let ga = a_scale((pulse * 225).to_int().clamp(22, 235) as u8);
                    let gx = (cx + (((seed.wrapping_add(k * 29)) % 7) - 3) * (dw / 14).max(2)) & !1;
                    let gy = (cy
                        + ((((seed >> 2).wrapping_add(k * 43)) % 7) - 3) * (dh / 14).max(2))
                        & !1;
                    let col = if k == 0 {
                        Color::rgba(242, 254, 255, ga)
                    } else {
                        Color::rgba(156, 238, 255, ga)
                    };
                    if k < 2 && ga >= 90 {
                        p.fill(
                            Rect::new(
                                Fixed::from_int(gx - 2),
                                Fixed::from_int(gy),
                                Fixed::from_int(6),
                                Fixed::from_int(2),
                            ),
                            col,
                            Fixed::ZERO,
                        );
                        p.fill(
                            Rect::new(
                                Fixed::from_int(gx),
                                Fixed::from_int(gy - 2),
                                Fixed::from_int(2),
                                Fixed::from_int(6),
                            ),
                            col,
                            Fixed::ZERO,
                        );
                    } else {
                        p.fill(
                            Rect::new(
                                Fixed::from_int(gx),
                                Fixed::from_int(gy),
                                Fixed::from_int(2),
                                Fixed::from_int(2),
                            ),
                            col,
                            Fixed::ZERO,
                        );
                    }
                }
            }
            SurfaceKind::IcedAmericano => {
                // Drifting 2px ice-crystal glint specks bobbing in the golden espresso swirl.
                for k in 0..2i32 {
                    let ang = Fixed::from_int((smooth_deg + seed + k * 180) % 360);
                    let gx = (cx
                        + (Fixed::cos_deg(ang) * Fixed::from_int((dw / 4).max(4))).to_int())
                        & !1;
                    let gy = (cy
                        + (Fixed::sin_deg(ang) * Fixed::from_int((dh / 4).max(2))).to_int())
                        & !1;
                    p.fill(
                        Rect::new(
                            Fixed::from_int(gx),
                            Fixed::from_int(gy),
                            Fixed::from_int(4),
                            Fixed::from_int(2),
                        ),
                        Color::rgba(222, 250, 255, a_scale(185)),
                        Fixed::ZERO,
                    );
                }
            }
            _ => {}
        }
    }
}

/// Ground residual decals: crisp pixel-art scorch craters, frost patches, and
/// electric scars from `pixel_fx.mirx`, with cooling embers, twinkling frost
/// micro-crystals, crackling static arcs, and 2px pixel debris specks.
fn decals(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    fx: &crate::view::arena::Fx,
    clock_ms: u64,
) {
    use crate::materials::{FX_DECAL_BOLT, FX_DECAL_FROST, FX_DECAL_SCORCH, with_pixel_fx};

    let (sy, cy) = (Fixed::sin_deg(cam.yaw_deg), Fixed::cos_deg(cam.yaw_deg));
    let squash = Fixed::sin_deg(cam.pitch_deg).max(Fixed::from_ratio(28, 100));
    let glint_deg = ((clock_ms / 5) % 360) as i32;
    for (pos, world_r, kind, life, seed) in fx.decals() {
        let fade = life.clamp(Fixed::ZERO, Fixed::ONE);
        if fade <= Fixed::ZERO {
            continue;
        }
        let base = [pos.x, Fixed::ZERO, pos.y];
        let Some(center) = project(cam, view, base) else {
            continue;
        };
        let rx = project(
            cam,
            view,
            [base[0] + cy * world_r, Fixed::ZERO, base[2] - sy * world_r],
        )
        .map(|q| (q.x - center.x).abs())
        .unwrap_or_else(|| radius_px(cam, view, base, world_r));
        let ry = project(
            cam,
            view,
            [base[0] + sy * world_r, Fixed::ZERO, base[2] + cy * world_r],
        )
        .map(|q| (q.y - center.y).abs())
        .unwrap_or(rx * squash)
        .max(Fixed::from_int(2));
        if rx < Fixed::from_int(3) {
            continue;
        }
        let margin_x = rx * Fixed::from_ratio(15, 10) + Fixed::from_int(8);
        let margin_y = ry * Fixed::from_ratio(15, 10) + Fixed::from_int(8);
        if center.x + margin_x < view.x
            || center.x - margin_x > view.x + view.w
            || center.y + margin_y < view.y
            || center.y - margin_y > view.y + view.h
        {
            continue;
        }

        // Crisp 2px-aligned pixel crater/decal sprite (shrinks softly as it fades).
        let scale = Fixed::from_ratio(62, 100) + fade * Fixed::from_ratio(38, 100);
        let dw = (((rx * scale * Fixed::from_ratio(235, 100)).to_int() + 1) & !1).max(8);
        let dh = (((ry * scale * Fixed::from_ratio(235, 100)).to_int() + 1) & !1).max(6);
        let cx = center.x.to_int() & !1;
        let cy_px = center.y.to_int() & !1;
        let dst = Rect::new(
            Fixed::from_int(cx - dw / 2),
            Fixed::from_int(cy_px - dh / 2),
            Fixed::from_int(dw),
            Fixed::from_int(dh),
        );
        let idx = match kind {
            1 => FX_DECAL_FROST,
            2 => FX_DECAL_BOLT,
            _ => FX_DECAL_SCORCH,
        };
        let opa = if fade < Fixed::from_ratio(35, 100) {
            ((fade * Fixed::from_ratio(25500, 35)).to_int() / 100).clamp(0, 255) as u8
        } else {
            255
        };
        with_pixel_fx(idx, |tex| p.blit_alpha(dst, tex, opa));

        // Fresh scorch craters smolder with cooling orange-red glowing ember pixels!
        if kind == 0 && fade > Fixed::from_ratio(45, 100) {
            let heat = (fade - Fixed::from_ratio(45, 100)) * Fixed::from_ratio(100, 55);
            let ea = (heat * 235).to_int().clamp(40, 235) as u8;
            for k in 0..3u32 {
                let ang = Fixed::from_int(((seed.wrapping_mul(3) + k * 113) % 360) as i32);
                let dist = world_r * Fixed::from_ratio(18 + (k as i32 * 17) % 38, 100);
                if let Some(pt) = project(
                    cam,
                    view,
                    [
                        base[0] + Fixed::cos_deg(ang) * dist,
                        Fixed::ONE,
                        base[2] + Fixed::sin_deg(ang) * dist,
                    ],
                ) {
                    let ecol = if k == 0 {
                        Color::rgba(255, 186, 62, ea)
                    } else {
                        Color::rgba(255, 92, 34, ea)
                    };
                    p.fill(
                        Rect::new(
                            Fixed::from_int(pt.x.to_int() & !1),
                            Fixed::from_int(pt.y.to_int() & !1),
                            Fixed::from_int(2),
                            Fixed::from_int(2),
                        ),
                        ecol,
                        Fixed::ZERO,
                    );
                }
            }
        } else if kind == 1 {
            // Frost ground scars shimmer with twinkling 2px crystalline glints!
            for k in 0..3u32 {
                let phase = (glint_deg * 2 + seed as i32 + k as i32 * 119) % 360;
                let tw = (Fixed::sin_deg(Fixed::from_int(phase)) + Fixed::ONE) * Fixed::HALF;
                let ga = (tw * fade * 230).to_int().clamp(0, 235) as u8;
                if ga < 48 {
                    continue;
                }
                let ang = Fixed::from_int(((seed.wrapping_mul(5) + k * 127) % 360) as i32);
                let dist = world_r * Fixed::from_ratio(16 + (k as i32 * 23) % 52, 100);
                if let Some(pt) = project(
                    cam,
                    view,
                    [
                        base[0] + Fixed::cos_deg(ang) * dist,
                        Fixed::ONE,
                        base[2] + Fixed::sin_deg(ang) * dist,
                    ],
                ) {
                    let gx = pt.x.to_int() & !1;
                    let gy = pt.y.to_int() & !1;
                    let gcol = if k == 0 {
                        Color::rgba(244, 254, 255, ga)
                    } else {
                        Color::rgba(154, 236, 255, ga)
                    };
                    if k == 0 && ga >= 135 {
                        p.fill(
                            Rect::new(
                                Fixed::from_int(gx - 2),
                                Fixed::from_int(gy),
                                Fixed::from_int(6),
                                Fixed::from_int(2),
                            ),
                            gcol,
                            Fixed::ZERO,
                        );
                        p.fill(
                            Rect::new(
                                Fixed::from_int(gx),
                                Fixed::from_int(gy - 2),
                                Fixed::from_int(2),
                                Fixed::from_int(6),
                            ),
                            gcol,
                            Fixed::ZERO,
                        );
                    } else {
                        p.fill(
                            Rect::new(
                                Fixed::from_int(gx),
                                Fixed::from_int(gy),
                                Fixed::from_int(2),
                                Fixed::from_int(2),
                            ),
                            gcol,
                            Fixed::ZERO,
                        );
                    }
                }
            }
        } else if kind == 2 && fade > Fixed::from_ratio(55, 100) {
            // Fresh electric scars crackle with intermittent 2px static discharge specks.
            let tick_slot = ((clock_ms / 85) as u32).wrapping_add(seed);
            if tick_slot.is_multiple_of(3) {
                let ang = Fixed::from_int((tick_slot.wrapping_mul(97) % 360) as i32);
                let dist = world_r * Fixed::from_ratio(28 + (tick_slot % 35) as i32, 100);
                if let Some(pt) = project(
                    cam,
                    view,
                    [
                        base[0] + Fixed::cos_deg(ang) * dist,
                        Fixed::from_int(2),
                        base[2] + Fixed::sin_deg(ang) * dist,
                    ],
                ) {
                    let sa = (fade * 220).to_int().clamp(0, 225) as u8;
                    p.fill(
                        Rect::new(
                            Fixed::from_int(pt.x.to_int() & !1),
                            Fixed::from_int(pt.y.to_int() & !1),
                            Fixed::from_int(4),
                            Fixed::from_int(2),
                        ),
                        Color::rgba(148, 242, 255, sa),
                        Fixed::ZERO,
                    );
                }
            }
        }

        // 3 chunky 2x2 pixel rubble / frost / spark bits anchored around the rim.
        let bit_col = match kind {
            1 => Color::rgba(196, 242, 255, (fade * 190).to_int().clamp(0, 255) as u8),
            2 => Color::rgba(255, 224, 108, (fade * 195).to_int().clamp(0, 255) as u8),
            _ => Color::rgba(92, 96, 114, (fade * 185).to_int().clamp(0, 255) as u8),
        };
        for k in 0..3u32 {
            let ang = Fixed::from_int(((seed.wrapping_add(k * 127)) % 360) as i32);
            let dist = world_r * Fixed::from_ratio(72 + (k as i32 * 13) % 34, 100);
            if let Some(pt) = project(
                cam,
                view,
                [
                    base[0] + Fixed::cos_deg(ang) * dist,
                    Fixed::ZERO,
                    base[2] + Fixed::sin_deg(ang) * dist,
                ],
            ) {
                p.fill(
                    Rect::new(
                        Fixed::from_int(pt.x.to_int() & !1),
                        Fixed::from_int(pt.y.to_int() & !1),
                        Fixed::from_int(4),
                        Fixed::from_int(2),
                    ),
                    bit_col,
                    Fixed::ZERO,
                );
            }
        }

        // First ~0.6 s: alpha-faded pixel smoke puffs rising straight up along world +Y.
        if life > Fixed::from_ratio(9, 10) {
            use crate::materials::{FX_POOF_FRAMES, PoofPalette, with_poof_fx};
            let w = (life - Fixed::from_ratio(9, 10)) * 10;
            let rise_w = (Fixed::ONE - w) * world_r * Fixed::from_ratio(85, 100);
            let pa = (w * 128).to_int().clamp(0, 255) as u8;
            let base_f = (((Fixed::ONE - w) * Fixed::from_int(FX_POOF_FRAMES as i32))
                .to_int()
                .clamp(0, (FX_POOF_FRAMES - 1) as i32)) as usize;
            for k in 0..2u32 {
                let ox = Fixed::from_int(((seed >> (k * 4)) % 21) as i32 - 10) / 100 * world_r;
                let oz = Fixed::from_int(((seed >> (k * 5 + 3)) % 21) as i32 - 10) / 100 * world_r;
                let wy = rise_w + Fixed::from_int(k as i32) * world_r * Fixed::from_ratio(22, 100);
                if let Some(pt) = project(cam, view, [base[0] + ox, wy, base[2] + oz]) {
                    let sz = ((14 + k as i32 * 4) & !1).max(12);
                    let fi = (base_f + k as usize * 2) % FX_POOF_FRAMES;
                    with_poof_fx(PoofPalette::Warm, fi, |tex| {
                        p.blit_alpha(
                            Rect::new(
                                Fixed::from_int((pt.x.to_int() & !1) - sz / 2),
                                Fixed::from_int((pt.y.to_int() & !1) - sz / 2),
                                Fixed::from_int(sz),
                                Fixed::from_int(sz),
                            ),
                            tex,
                            pa,
                        );
                    });
                }
            }
        }
    }
}

/// Spent brass shell casings, mechanical keycaps, and spent circuit chips that
/// arc out from fired weapons, bounce twice with grounded 2px drop-shadows, and
/// rest on the floor tiles as tangible combat battle-wear.
fn casings(p: &mut ArenaPainter<'_, '_>, cam: Camera, view: Rect, fx: &crate::view::arena::Fx) {
    for (x, z, h, life, kind, spin) in fx.casings() {
        let fade = (life * Fixed::from_int(5)).clamp(Fixed::ZERO, Fixed::ONE);
        if fade <= Fixed::ZERO {
            continue;
        }
        let Some(pt) = project(cam, view, [x, h, z]) else {
            continue;
        };
        if pt.x < view.x - Fixed::from_int(8)
            || pt.x > view.x + view.w + Fixed::from_int(8)
            || pt.y < view.y - Fixed::from_int(8)
            || pt.y > view.y + view.h + Fixed::from_int(8)
        {
            continue;
        }
        let a = (fade * 240).to_int().clamp(0, 245) as u8;
        // Ground contact shadow directly underneath airborne bouncing casings.
        if h > Fixed::ONE
            && let Some(sh) = project(cam, view, [x, Fixed::ZERO, z])
        {
            p.fill(
                Rect::new(
                    Fixed::from_int(sh.x.to_int() & !1),
                    Fixed::from_int(sh.y.to_int() & !1),
                    Fixed::from_int(4),
                    Fixed::from_int(2),
                ),
                Color::rgba(6, 5, 16, (a / 2).min(110)),
                Fixed::ZERO,
            );
        }
        let (hi, lo) = match kind {
            // 1: Ivory mechanical keycap
            1 => (Color::rgba(236, 234, 246, a), Color::rgba(112, 108, 138, a)),
            // 2: Cyber spent silicon capacitor chip
            2 => (Color::rgba(104, 242, 248, a), Color::rgba(38, 102, 134, a)),
            // 3: Crimson shotgun hull + brass rim
            3 => (Color::rgba(252, 212, 82, a), Color::rgba(218, 66, 58, a)),
            // 0: Classic polished brass shell casing
            _ => (Color::rgba(254, 222, 102, a), Color::rgba(156, 104, 34, a)),
        };
        let px = pt.x.to_int() & !1;
        let py = pt.y.to_int() & !1;
        let vertical = h > Fixed::ZERO && (spin & 2) != 0;
        if vertical {
            // Tumbling vertically mid-air: 2px sunlit cap over 2px shaded body.
            p.fill(
                Rect::new(
                    Fixed::from_int(px),
                    Fixed::from_int(py - 2),
                    Fixed::from_int(2),
                    Fixed::from_int(2),
                ),
                hi,
                Fixed::ZERO,
            );
            p.fill(
                Rect::new(
                    Fixed::from_int(px),
                    Fixed::from_int(py),
                    Fixed::from_int(2),
                    Fixed::from_int(2),
                ),
                lo,
                Fixed::ZERO,
            );
        } else {
            // Resting flat or horizontal spin: 2px highlight beside 2px shade.
            p.fill(
                Rect::new(
                    Fixed::from_int(px),
                    Fixed::from_int(py),
                    Fixed::from_int(2),
                    Fixed::from_int(2),
                ),
                hi,
                Fixed::ZERO,
            );
            p.fill(
                Rect::new(
                    Fixed::from_int(px + 2),
                    Fixed::from_int(py),
                    Fixed::from_int(2),
                    Fixed::from_int(2),
                ),
                lo,
                Fixed::ZERO,
            );
        }
    }
}

/// 3D bouncing isometric voxel debris cubes shattered from office props, elites & bosses.
fn voxel_debris(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    fx: &crate::view::arena::Fx,
) {
    for (x, z, h, life, size_px, color, top_color) in fx.debris() {
        let fade = (life * Fixed::from_int(4)).clamp(Fixed::ZERO, Fixed::ONE);
        if fade <= Fixed::ZERO {
            continue;
        }
        let Some(pt) = project(cam, view, [x, h, z]) else {
            continue;
        };
        if pt.x < view.x - Fixed::from_int(12)
            || pt.x > view.x + view.w + Fixed::from_int(12)
            || pt.y < view.y - Fixed::from_int(12)
            || pt.y > view.y + view.h + Fixed::from_int(12)
        {
            continue;
        }
        let a = (fade * 245).to_int().clamp(0, 250) as u8;
        let sz = i32::from(size_px).max(3);
        if h > Fixed::ONE
            && let Some(sh) = project(cam, view, [x, Fixed::ZERO, z])
        {
            p.fill(
                Rect::new(
                    Fixed::from_int((sh.x.to_int() & !1) - sz / 2),
                    Fixed::from_int(sh.y.to_int() & !1),
                    Fixed::from_int(sz),
                    Fixed::from_int(2),
                ),
                Color::rgba(6, 5, 16, (a / 2).min(115)),
                Fixed::ZERO,
            );
        }
        let px = (pt.x.to_int() & !1) - sz / 2;
        let py = (pt.y.to_int() & !1) - sz / 2;
        let top_h = (sz / 2).max(2);
        p.fill(
            Rect::new(
                Fixed::from_int(px - 1),
                Fixed::from_int(py - 1),
                Fixed::from_int(sz + 2),
                Fixed::from_int(sz + 2),
            ),
            Color::rgba(10, 12, 22, (a / 2).min(150)),
            Fixed::ZERO,
        );
        p.fill(
            Rect::new(
                Fixed::from_int(px),
                Fixed::from_int(py),
                Fixed::from_int(sz),
                Fixed::from_int(top_h),
            ),
            Color::rgba(top_color.r, top_color.g, top_color.b, a),
            Fixed::ZERO,
        );
        p.fill(
            Rect::new(
                Fixed::from_int(px),
                Fixed::from_int(py + top_h),
                Fixed::from_int(sz),
                Fixed::from_int((sz - top_h).max(2)),
            ),
            Color::rgba(color.r, color.g, color.b, a),
            Fixed::ZERO,
        );
    }
}

/// Crisp 2px pixel dust puffs kicked up behind the hero's heels during sprints,
/// Panic Dashes, and sharp braking reversals — automatically tinted to match
/// the active office floor or arena stone palette.
fn foot_dust(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    fx: &crate::view::arena::Fx,
    tower_active: bool,
    tower_floor: u8,
) {
    let (base_rgb, hi_rgb) = if tower_active {
        match tower_floor {
            2 => ([146, 178, 206], [210, 232, 248]), // 2F cool glass-server dust
            3 => ([178, 152, 198], [232, 214, 244]), // 3F neon lab dust
            4 => ([188, 172, 154], [240, 228, 206]), // 4F executive marble dust
            5 => ([218, 192, 134], [252, 236, 182]), // 5F Nasdaq gold dust
            6 => ([168, 128, 214], [224, 194, 255]), // 404 violet glitch dust
            7 => ([104, 196, 162], [176, 244, 216]), // B2 emerald server dust
            _ => ([166, 162, 184], [224, 222, 238]), // 1F concrete office dust
        }
    } else {
        ([178, 168, 152], [236, 228, 208])
    };
    for (x, z, y_lift, life, size_px, bright) in fx.dusts() {
        let Some(pt) = project(cam, view, [x, y_lift, z]) else {
            continue;
        };
        if pt.x < view.x - Fixed::from_int(8)
            || pt.x > view.x + view.w + Fixed::from_int(8)
            || pt.y < view.y - Fixed::from_int(8)
            || pt.y > view.y + view.h + Fixed::from_int(8)
        {
            continue;
        }
        let a = (life * 175).to_int().clamp(16, 185) as u8;
        let sz = if size_px >= 4 && life > Fixed::from_ratio(45, 100) {
            4
        } else {
            2
        };
        let px = (pt.x.to_int() & !1) - (sz / 2);
        let py = (pt.y.to_int() & !1) - (sz / 2);
        let rgb = if bright { hi_rgb } else { base_rgb };
        p.fill(
            Rect::new(
                Fixed::from_int(px),
                Fixed::from_int(py),
                Fixed::from_int(sz),
                Fixed::from_int(sz),
            ),
            Color::rgba(rgb[0], rgb[1], rgb[2], a),
            Fixed::ZERO,
        );
        // Subtle 2px top-left bright core pixel inside chunky 4x4 dust puffs.
        if sz == 4 && a >= 72 {
            p.fill(
                Rect::new(
                    Fixed::from_int(px),
                    Fixed::from_int(py),
                    Fixed::from_int(2),
                    Fixed::from_int(2),
                ),
                Color::rgba(hi_rgb[0], hi_rgb[1], hi_rgb[2], a),
                Fixed::ZERO,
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

/// Theme weather: 60 Hz 2px-voxel-snapped embers, snow crystals, spores, ash, or stepped rain.
pub(super) fn weather(p: &mut ArenaPainter<'_, '_>, view: Rect, clock: u64) {
    let t = theme();
    let span = (view.h.to_int().max(64) + 40) as u64;
    for i in 0..22i32 {
        let seed = (i as u64).wrapping_mul(7919).wrapping_add(104_729);
        let speed = if t.weather == 4 {
            165 + seed % 85
        } else {
            18 + seed % 26
        };
        // Smooth 60 Hz motion (multiply before dividing by 1000 — fixes 1 FPS stair-stepping!).
        let rise = (clock.wrapping_mul(speed) / 1000).wrapping_add(seed % 977) % span;
        let rise_i = (rise as i32) & !1;
        let sway = Fixed::sin_rad(
            Fixed::PI * 2 * Fixed::from_ratio((clock % 5000) as i32, 5000)
                + Fixed::from_int(i * 17),
        ) * Fixed::from_int(if t.weather == 4 { 4 } else { 12 });
        let raw_x = view.x + view.w * Fixed::from_ratio(((seed >> 8) % 1000) as i32, 1000) + sway;
        let sx = raw_x.to_int() & !1;
        let raw_y = match t.weather {
            2 => view.y + view.h - Fixed::from_int(rise_i / 2),
            1 | 3 | 4 => view.y + Fixed::from_int(rise_i),
            _ => view.y + view.h - Fixed::from_int(rise_i),
        };
        let sy = raw_y.to_int() & !1;
        match t.weather {
            1 => {
                // 2px crisp snow mote with dim cold halo pixel.
                p.fill(
                    Rect::new(
                        Fixed::from_int(sx),
                        Fixed::from_int(sy),
                        Fixed::from_int(2),
                        Fixed::from_int(2),
                    ),
                    Color::rgba(232, 244, 255, 118),
                    Fixed::ZERO,
                );
                if (i & 3) == 0 {
                    p.fill(
                        Rect::new(
                            Fixed::from_int(sx + 2),
                            Fixed::from_int(sy + 2),
                            Fixed::from_int(2),
                            Fixed::from_int(2),
                        ),
                        Color::rgba(176, 212, 246, 62),
                        Fixed::ZERO,
                    );
                }
            }
            2 => {
                // Softly glowing pixel spore (2px bright core + 2px dim rim).
                p.fill(
                    Rect::new(
                        Fixed::from_int(sx - 2),
                        Fixed::from_int(sy),
                        Fixed::from_int(6),
                        Fixed::from_int(2),
                    ),
                    Color::rgba(104, 186, 86, 52),
                    Fixed::ZERO,
                );
                p.fill(
                    Rect::new(
                        Fixed::from_int(sx),
                        Fixed::from_int(sy),
                        Fixed::from_int(2),
                        Fixed::from_int(2),
                    ),
                    Color::rgba(196, 250, 148, 112),
                    Fixed::ZERO,
                );
            }
            3 => {
                p.fill(
                    Rect::new(
                        Fixed::from_int(sx),
                        Fixed::from_int(sy),
                        Fixed::from_int(2),
                        Fixed::from_int(2),
                    ),
                    Color::rgba(136, 128, 120, 96),
                    Fixed::ZERO,
                );
            }
            4 => {
                // Stepped 2px-wide pixel boss raindrop streak + occasional 4×2 splash pip!
                p.fill(
                    Rect::new(
                        Fixed::from_int(sx),
                        Fixed::from_int(sy),
                        Fixed::from_int(2),
                        Fixed::from_int(4),
                    ),
                    Color::rgba(176, 162, 224, 58),
                    Fixed::ZERO,
                );
                p.fill(
                    Rect::new(
                        Fixed::from_int(sx - 2),
                        Fixed::from_int(sy + 4),
                        Fixed::from_int(2),
                        Fixed::from_int(6),
                    ),
                    Color::rgba(218, 206, 248, 86),
                    Fixed::ZERO,
                );
                if (rise + seed).is_multiple_of(37) {
                    p.fill(
                        Rect::new(
                            Fixed::from_int(sx - 4),
                            Fixed::from_int(sy + 10),
                            Fixed::from_int(6),
                            Fixed::from_int(2),
                        ),
                        Color::rgba(210, 226, 255, 76),
                        Fixed::ZERO,
                    );
                }
            }
            _ => {
                // Two-tone rising pixel ember (warm bright head + crimson-orange tail).
                p.fill(
                    Rect::new(
                        Fixed::from_int(sx),
                        Fixed::from_int(sy),
                        Fixed::from_int(2),
                        Fixed::from_int(2),
                    ),
                    Color::rgba(255, 218, 118, 132),
                    Fixed::ZERO,
                );
                p.fill(
                    Rect::new(
                        Fixed::from_int(sx),
                        Fixed::from_int(sy + 2),
                        Fixed::from_int(2),
                        Fixed::from_int(2),
                    ),
                    Color::rgba(232, 92, 46, 74),
                    Fixed::ZERO,
                );
            }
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

/// Floor-harmonized accent trim color for 2D/3D Tower wall caps and dado strips.
fn floor_wall_accent(floor: u8) -> Color {
    match floor {
        1 => Color::rgba(86, 152, 232, 175),
        2 => Color::rgba(72, 224, 178, 185),
        3 => Color::rgba(176, 112, 248, 185),
        4 => Color::rgba(238, 188, 86, 195),
        5 => Color::rgba(255, 114, 72, 205),
        7 => Color::rgba(67, 249, 154, 195),
        _ => Color::rgba(232, 76, 255, 210),
    }
}

/// Project the fixed world-space sun cast offset `SUN_WORLD` from `base` into
/// viewport coordinates so shadows stay locked to world geometry across 3D yaw.
fn shadow_penumbra_center(cam: Camera, view: Rect, base: [Fixed; 3], center: Point) -> Point {
    project(
        cam,
        view,
        [base[0] + SUN_WORLD[0], Fixed::ZERO, base[2] + SUN_WORLD[1]],
    )
    .unwrap_or(center)
}

/// Widget-pixel radius of a world radius at a ground point.
fn radius_px(cam: Camera, view: Rect, base: [Fixed; 3], r: Fixed) -> Fixed {
    let (s, c) = (Fixed::sin_deg(cam.yaw_deg), Fixed::cos_deg(cam.yaw_deg));
    let edge = project(cam, view, [base[0] + c * r, Fixed::ZERO, base[2] - s * r]);
    let center = project(cam, view, base);
    match (edge, center) {
        (Some(e), Some(c0)) => (e.x - c0.x).abs().max(Fixed::ONE),
        _ => r.max(Fixed::ONE),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn world_space_shadow_matches_2d_sun_and_rotates_with_3d_camera_yaw() {
        let view = Rect::new(
            Fixed::ZERO,
            Fixed::ZERO,
            Fixed::from_int(1280),
            Fixed::from_int(720),
        );
        let base = [Fixed::from_int(400), Fixed::ZERO, Fixed::from_int(400)];

        // 2D top-down desktop (1280x720, yaw=0, pitch=55) matches legacy (+5, +4) px.
        let cam_2d = crate::view::arena::camera::camera(base);
        let c2 = project(cam_2d, view, base).expect("2d center");
        let p2 = shadow_penumbra_center(cam_2d, view, base, c2);
        let dx2 = (p2.x - c2.x).to_f32();
        let dy2 = (p2.y - c2.y).to_f32();
        assert!(
            (dx2 - 5.0).abs() < 0.35 && (dy2 - 4.0).abs() < 0.35,
            "2D desktop shadow offset must stay equivalent to (+5, +4), got ({dx2}, {dy2})"
        );

        // 3D over-the-shoulder yaw=0 vs yaw=180 flips the screen-space shadow vector,
        // proving the light stays anchored in world space instead of rotating with the screen.
        let cam_3d_0 = Camera {
            center: [base[0], Fixed::from_int(22), base[2]],
            yaw_deg: Fixed::ZERO,
            pitch_deg: Fixed::from_int(22),
            roll_deg: Fixed::ZERO,
            scale: Fixed::from_ratio(3, 2),
            focal_distance: Some(Fixed::from_int(260)),
            range: Fixed::from_int(460),
        };
        let cam_3d_180 = Camera {
            yaw_deg: Fixed::from_int(180),
            ..cam_3d_0
        };
        let c0 = project(cam_3d_0, view, base).expect("3d 0 center");
        let p0 = shadow_penumbra_center(cam_3d_0, view, base, c0);
        let c180 = project(cam_3d_180, view, base).expect("3d 180 center");
        let p180 = shadow_penumbra_center(cam_3d_180, view, base, c180);
        let (dx0, dy0) = ((p0.x - c0.x).to_f32(), (p0.y - c0.y).to_f32());
        let (dx180, dy180) = ((p180.x - c180.x).to_f32(), (p180.y - c180.y).to_f32());
        assert!(
            dx0 > 1.0 && dx180 < -1.0 && dy0 > 0.5 && dy180 < -0.5,
            "180-deg yaw must flip projected world shadow: yaw0=({dx0},{dy0}) yaw180=({dx180},{dy180})"
        );
    }

    #[test]
    fn b2_floor_wall_accent_uses_emerald_not_404_magenta() {
        let b2 = floor_wall_accent(7);
        let f404 = floor_wall_accent(6);
        assert_ne!(b2, f404, "B2 floor 7 must not fall back into 404 magenta");
        assert!(
            b2.g > b2.r && b2.g > b2.b,
            "B2 floor 7 wall accent must be industrial emerald green, got {b2:?}"
        );
    }
}
