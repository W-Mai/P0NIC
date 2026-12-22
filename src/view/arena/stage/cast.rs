//! Reuse the stage's sampled voxel rasterizer, retaining the depth of each
//! visible sample until the textured wall pass has finished.
#[cfg(not(target_arch = "wasm32"))]
mod workers;

use super::{
    Camera, Fixed, Game, Geometry, HeroFrame, MUTATED_UID, PART_UID_BASE, PLAYER_UID, Pose,
    PreparedSpriteStack, StackVisual, actor_visual, body_stack, camera, part_stack,
};
use crate::data::EnemyId;
use mirui::types::Color;
use mirui_sprite_stack::raster::{
    SceneCanvas,
    sprites::{ProjectedStack, StackTransform},
};

#[derive(Clone, Copy)]
pub(in crate::view::arena) struct Actor {
    pub(in crate::view::arena) stack: &'static PreparedSpriteStack<'static>,
    pose: Pose,
    pub(super) palette: &'static [[u8; 4]],
    flash: Fixed,
    enemy: Option<EnemyId>,
    hidden: bool,
    hero_body: bool,
    hero_part: bool,
}

impl Actor {
    pub(super) fn new(stack: &'static PreparedSpriteStack<'static>, pose: Pose) -> Self {
        Self {
            stack,
            pose,
            palette: stack.palette(),
            flash: Fixed::ZERO,
            enemy: None,
            hidden: false,
            hero_body: false,
            hero_part: false,
        }
    }

    pub(super) fn with_enemy(mut self, kind: EnemyId) -> Self {
        self.enemy = Some(kind);
        self
    }

    pub(super) fn with_hidden(mut self, hidden: bool) -> Self {
        self.hidden = hidden;
        self
    }

    pub(super) fn with_hero_body(mut self) -> Self {
        self.hero_body = true;
        self.hero_part = true;
        self
    }

    pub(super) fn with_hero_part(mut self, is_hero: bool) -> Self {
        self.hero_part = is_hero;
        self
    }

    pub(super) fn flat_level(&self, scale: Fixed) -> mirui_sprite_stack::SparseLevel<'static> {
        if let Some(kind) = self.enemy
            && let Some(shell) = super::shell::select(kind, self.stack, scale)
        {
            return shell;
        }
        self.stack.levels()[0]
    }

    pub(super) fn with_flash(mut self, flash: Fixed) -> Self {
        self.flash = flash.clamp(Fixed::ZERO, Fixed::ONE);
        self
    }

    pub(super) fn visual(self) -> StackVisual {
        let visual = StackVisual::new(Geometry::Sampled(self.stack))
            .at(self.pose)
            .flash(self.flash);
        if core::ptr::eq(self.palette, self.stack.palette()) {
            visual
        } else {
            visual.palette(self.palette)
        }
    }

    // Most actors use their native palette with no flash. Resolve the rare
    // overrides once per palette entry instead of once per visible voxel.
    pub(super) fn colors<'a>(&self, out: &'a mut [[u8; 4]; 256]) -> &'a [[u8; 4]] {
        if self.flash.is_zero() && core::ptr::eq(self.palette, self.stack.palette()) {
            return self.palette;
        }
        let count = self
            .palette
            .len()
            .min(self.stack.palette().len())
            .min(out.len());
        for (i, c) in out[..count].iter_mut().enumerate() {
            *c = self.shade(i).to_le_bytes();
        }
        &out[..count]
    }

    pub(super) fn shade(&self, i: usize) -> u32 {
        let [r, g, b, _] = self.palette[i];
        let a = self.stack.palette()[i][3];
        if self.flash.is_zero() {
            return u32::from_le_bytes([r, g, b, a]);
        }
        let c = Color::lerp(
            Color::rgba(r, g, b, a),
            Color::rgba(255, 255, 255, a),
            self.flash,
        );
        u32::from_le_bytes([c.r, c.g, c.b, a])
    }

    fn transform(&self, cam: Camera) -> StackTransform {
        let pose = self.pose;
        let (sy, cy) = (Fixed::sin_deg(pose.yaw), Fixed::cos_deg(pose.yaw));
        let (sp, cp) = (Fixed::sin_deg(pose.pitch), Fixed::cos_deg(pose.pitch));
        let (sr, cr) = (Fixed::sin_deg(pose.roll), Fixed::cos_deg(pose.roll));
        // Stack coordinates are right, forward, up. Pose uses Y up.
        let axes = [0, 2, 1].map(|axis| {
            let mut unit = [Fixed::ZERO; 3];
            unit[axis] = Fixed::ONE;
            let [x, y, z] = unit;
            let (y, z) = (y * cp + z * sp, z * cp - y * sp);
            let (x, y) = (x * cr - y * sr, x * sr + y * cr);
            [x * cy + z * sy, y, z * cy - x * sy]
        });
        let offset = core::array::from_fn(|i| pose.position[i] - cam.center[i]);
        let basis = Camera {
            center: [Fixed::ZERO; 3],
            ..cam
        };
        let mut stack = StackTransform::from_basis(offset, axes, |v| {
            let [right, up, depth] = camera::to_camera(basis, v);
            [right, depth, up]
        });
        stack.layer_spacing = Fixed::from_ratio(self.stack.spacing_q8(), 256);
        // The nearest corner controls perspective LOD, including scaled bosses.
        let pivots = self.stack.pivot_q8().map(|p| Fixed::from_ratio(p, 256));
        for (i, n) in self.stack.extent().into_iter().enumerate() {
            let pivot = pivots[i];
            let len = Fixed::from(if i == 2 { n.saturating_sub(1) } else { n });
            let mut radius = pivot.abs().max((len - pivot).abs());
            if i == 2 {
                radius = radius * stack.layer_spacing + Fixed::HALF;
            }
            stack.depth_radius += stack.axes[i][1].abs() * radius;
        }
        stack
    }
}

/// Both projections must clip against the same tile and accept depth ties
/// in draw order. All samples from one cell share a single RGBA value.
pub(super) fn sample_writer(
    tile: &mut SceneCanvas<'_, '_>,
) -> impl FnMut(i32, i32, Fixed, [u8; 4]) {
    let [left, top, right, bottom] = tile.color.clip;
    let [ox, oy] = tile.color.origin;
    let pitch = tile.color.pitch;
    let colors = tile.color.bytes.as_chunks_mut::<4>().0;
    let depths = &mut *tile.depth;
    move |x, y, depth, color| {
        if x < left || x >= right || y < top || y >= bottom {
            return;
        }
        let at = (y - oy) as usize * pitch + (x - ox) as usize;
        if depth <= depths[at] {
            depths[at] = depth;
            colors[at] = color;
        }
    }
}

/// Resolve each pose once. Primary actors (`0..primary_actors`) pair 1:1 with
/// `fx.visible[..visible_count]`; articulated sub-parts (wielded 3D weapons,
/// boss limbs, crowns, basketballs, tape reels) follow immediately in the same
/// contiguous slice so worker threads and the depth buffer treat them uniformly.
pub(super) fn prepare(game: &mut Game) {
    game.fx.actors.clear();
    let hero = HeroFrame::of(game);
    let visible_count = game.fx.visible_count;
    let mut hero_visible = false;
    for i in 0..visible_count {
        let uid = game.fx.visible[i];
        let actor = match uid {
            PLAYER_UID | MUTATED_UID => {
                hero_visible = true;
                body_stack(&hero)
            }
            PART_UID_BASE.. => part_stack(&hero, (uid - PART_UID_BASE) as u8),
            _ => actor_visual(game, uid),
        };
        game.fx.actors.push(actor);
    }
    game.fx.primary_actors = game.fx.actors.len();

    // Emit articulated hero wielded 3D weapons & multi-part boss/mob sub-parts!
    let mut scratch = core::mem::take(&mut game.fx.actors);
    if hero_visible {
        super::rig::emit_hero_attachments(&hero, game, &mut scratch);
    }
    for i in 0..visible_count {
        let uid = game.fx.visible[i];
        if uid < super::BOSS_NODE_UID_BASE
            && let Some(e) = game.sim.enemies.iter().find(|e| e.uid == uid && e.alive)
        {
            super::rig::emit_enemy_attachments(game, e, &mut scratch);
        }
    }
    game.fx.actors = scratch;
}

/// Native jobs can project an expensive cast while the main thread paints
/// the terrain. Join in the *current* frame before the first depth test.
/// Tiny scenes and single-threaded hosts keep the direct path.
pub(in crate::view::arena) struct ActorPass<'a> {
    actors: &'a [Actor],
    cam: Camera,
    pixels: [u16; 2],
    #[cfg(not(target_arch = "wasm32"))]
    pending: Option<workers::Pending>,
}

impl<'a> ActorPass<'a> {
    pub(in crate::view::arena) fn new(
        game: &'a Game,
        cam: Camera,
        view: mirui::types::Rect,
    ) -> Self {
        let actors = &game.fx.actors;
        let pixels = camera::placement(view).3;
        #[cfg(not(target_arch = "wasm32"))]
        let pending = if actors.len() >= 24
            || (cam.focal_distance.is_some() && game.sim.boss_uid.is_some())
        {
            workers::Pending::begin(actors, cam, pixels)
        } else {
            None
        };
        Self {
            actors,
            cam,
            pixels,
            #[cfg(not(target_arch = "wasm32"))]
            pending,
        }
    }

    /// Sample the live or transformed hero's actual vertical midpoint so
    /// hovering over cover drops the locator cleanly.
    pub(in crate::view::arena) fn hero_midpoint(&self) -> Option<[Fixed; 3]> {
        let a = self.actors.iter().find(|a| a.hero_body)?;
        let [x, y, z] = a.pose.position;
        let height =
            Fixed::from(a.stack.extent()[2]) * Fixed::from_ratio(a.stack.spacing_q8(), 256);
        Some([x, y + height / 2, z])
    }

    /// Restore only the hero, their wielded 3D weapons, and orbiters after
    /// clipping the covered cast.
    pub(in crate::view::arena) fn draw_hero(&self, tile: &mut SceneCanvas<'_, '_>) {
        for actor in self.actors {
            if actor.hero_part {
                draw_batch(core::slice::from_ref(actor), self.cam, self.pixels, tile);
            }
        }
    }

    pub(in crate::view::arena) fn draw(&mut self, tile: &mut SceneCanvas<'_, '_>) {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(jobs) = self.pending.take() {
            jobs.join(self.actors, self.cam, self.pixels, tile);
            return;
        }
        draw_batch(self.actors, self.cam, self.pixels, tile);
    }
}

fn draw_batch(actors: &[Actor], cam: Camera, pixels: [u16; 2], tile: &mut SceneCanvas<'_, '_>) {
    let projection = camera::projection(cam, pixels);
    for actor in actors {
        if actor.hidden {
            continue;
        }
        let transform = actor.transform(cam);
        if super::flat::draw(actor, transform, &projection, tile)
            || super::perspective::draw(actor, transform, &projection, tile)
        {
            continue;
        }
        // Up to 64 source layers for towering bosses, including variants scaled to 1.875x.
        let Some(mut stack) =
            ProjectedStack::<128>::new(actor.stack, transform, &projection, Fixed::ONE, |_, _| {
                Some(Fixed::ZERO)
            })
        else {
            continue;
        };
        stack.prepare_regions(&projection);
        stack
            .view()
            .draw(tile, &projection, |s| actor.shade(usize::from(s.color)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::arena::stage::enemy_stack;
    use mirui_sprite_stack::raster::{Frame, Projection, Workspace};

    fn matches_reference(
        actor: &Actor,
        t: StackTransform,
        p: &Projection,
        tile: &mut SceneCanvas<'_, '_>,
        cover: bool,
    ) -> bool {
        let reset = |tile: &mut SceneCanvas<'_, '_>| {
            tile.color.bytes.fill(0);
            tile.depth.fill(Fixed::MAX);
            if cover {
                for z in tile.depth.iter_mut().step_by(5) {
                    *z = Fixed::MIN;
                }
            }
        };
        reset(tile);
        if p.perspective.is_positive() {
            assert!(super::super::perspective::draw(actor, t, p, tile));
        } else {
            assert!(super::super::flat::draw(actor, t, p, tile));
        }
        let colors = tile.color.bytes.to_vec();
        let depths = tile.depth.to_vec();
        if cover {
            assert!(colors.iter().any(|c| *c != 0));
        }
        reset(tile);
        let mut reference =
            ProjectedStack::<128>::new(actor.stack, t, p, Fixed::ONE, |_, _| Some(Fixed::ZERO))
                .unwrap();
        reference.prepare_regions(p);
        reference
            .view()
            .draw(tile, p, |s| actor.shade(s.color as usize));
        colors == tile.color.bytes && depths == tile.depth
    }

    #[test]
    fn clipped_near_voxels_preserve_coverage_and_existing_occluders() {
        let mut frame = Frame::new(103, 71).unwrap();
        let mut work = Workspace::new(103, 71).unwrap();
        let mut cam = camera::camera([Fixed::ZERO; 3]);
        cam.pitch_deg = Fixed::from_int(30);
        cam.focal_distance = Some(Fixed::from_int(220));
        cam.scale = Fixed::from_int(4);
        let p = camera::projection(cam, [103, 71]);
        work.with_canvas(&mut frame, |tile| {
            tile.color.set_bounds([8, 3, 94, 64]);
            // Cross the 8x8 footprint boundary, including negative offsets,
            // oblique rotations, existing cover and the large-cell fallback.
            for depth in [0, -96, -146] {
                for yaw in [0, 26, 47, 135, 270] {
                    let actor = Actor::new(
                        enemy_stack(EnemyId::Hakimi, Fixed::ONE, false),
                        Pose {
                            position: [Fixed::ZERO; 3],
                            yaw: Fixed::from_int(yaw),
                            pitch: Fixed::ZERO,
                            roll: Fixed::from_int(7),
                            scale: [Fixed::ONE; 3],
                        },
                    );
                    let mut t = actor.transform(cam);
                    t.origin = [
                        Fixed::from_ratio(-5, 7),
                        Fixed::from_int(depth),
                        Fixed::from_ratio(-11, 3),
                    ];
                    assert!(
                        matches_reference(&actor, t, &p, tile, true),
                        "depth={depth}, yaw={yaw}"
                    );
                }
            }
        });
    }

    #[test]
    fn subpixel_enemies_keep_the_full_colour_and_depth_behind_cover() {
        let mut frame = Frame::new(80, 64).unwrap();
        let mut work = Workspace::new(80, 64).unwrap();
        let mut cam = camera::camera([Fixed::ZERO; 3]);
        work.with_canvas(&mut frame, |tile| {
            for third in [false, true] {
                cam.pitch_deg = Fixed::from_int(if third { 22 } else { 55 });
                cam.yaw_deg = Fixed::from_int(if third { 31 } else { 0 });
                cam.focal_distance = third.then_some(Fixed::from_int(260));
                cam.scale = Fixed::from_ratio(if third { 165 } else { 110 }, 256);
                let p = camera::projection(cam, [80, 64]);
                for id in EnemyId::ALL.into_iter().filter(|id| !id.def().boss) {
                    let actor = Actor::new(
                        enemy_stack(id, Fixed::ONE, false),
                        Pose {
                            position: [Fixed::ZERO; 3],
                            yaw: Fixed::from_int(id as i32 * 113 % 360),
                            pitch: Fixed::ZERO,
                            roll: Fixed::from_int(3),
                            scale: [Fixed::ONE; 3],
                        },
                    )
                    .with_enemy(id);
                    let mut t = actor.transform(cam);
                    t.origin = [
                        Fixed::from_ratio(-5, 7),
                        Fixed::from_int(17),
                        Fixed::from_ratio(-5, 3),
                    ];
                    assert!(
                        matches_reference(&actor, t, &p, tile, true),
                        "{id:?}, third={third}"
                    );
                }
            }
        });
    }

    #[test]
    fn perspective_keeps_off_axis_details_at_phone_scale() {
        // At this field of view the turret's yellow lamp at (290, 69)
        // and the tank's bright panel at (311, 69) both need interior
        // samples, even though a cell is smaller than one pixel.
        let mut frame = Frame::new(320, 147).unwrap();
        let mut work = Workspace::new(320, 147).unwrap();
        let mut cam = camera::camera([Fixed::ZERO; 3]);
        cam.pitch_deg = Fixed::from_int(22);
        cam.scale = Fixed::from_bits(165);
        cam.focal_distance = Some(Fixed::from_int(260));
        let p = camera::projection(cam, [320, 147]);
        work.with_canvas(&mut frame, |tile| {
            for (id, x, z) in [(EnemyId::Turret, 240, 40), (EnemyId::Tank, 220, 0)] {
                for side in [1, -1] {
                    let actor = Actor::new(
                        enemy_stack(id, Fixed::ONE, false),
                        Pose {
                            position: [side * x, -16, z].map(Fixed::from_int),
                            yaw: Fixed::ZERO,
                            pitch: Fixed::ZERO,
                            roll: Fixed::ZERO,
                            scale: [Fixed::ONE; 3],
                        },
                    )
                    .with_enemy(id);
                    for cover in [false, true] {
                        assert!(
                            matches_reference(&actor, actor.transform(cam), &p, tile, cover),
                            "{id:?} side={side}, cover={cover}"
                        );
                    }
                }
            }
        });
    }

    #[test]
    fn steep_foreground_surfaces_keep_the_top_colour_and_real_openings() {
        check_foreground_sheet(
            [20, -16, -175],
            Fixed::from_bits(202),
            false,
            &[0, 27, 45, 90, 149, 230],
        );
    }

    #[test]
    fn foreground_sides_hide_the_layer_behind_them_without_sealing_windows() {
        // Upright, like a character's flank. Projecting only the horizontal
        // slices shows stripes of the rear colour at this viewing angle.
        check_foreground_sheet(
            [0, -16, -90],
            Fixed::from_ratio(3, 2),
            true,
            &[0, -16, 18, 30],
        );
    }

    fn check_foreground_sheet(position: [i32; 3], scale: Fixed, vertical: bool, angles: &[i32]) {
        use mirui_sprite_stack::{SparseLevel, StackSample};
        // Two solid sheets with a square opening. A crack in the upper
        // sheet exposes red or the floor. Filling the bounds hides the hole.
        const COUNT: usize = 20 * 20 - 6 * 6;
        const fn sheets(vertical: bool) -> ([StackSample; COUNT * 2], [usize; 21]) {
            let mut offsets = [0; 21];
            let mut samples = [StackSample {
                x: 0,
                y: 0,
                color: 0,
            }; COUNT * 2];
            let mut i = 0;
            let mut n = 0;
            while n < 800 {
                let x = (n % 20) as u8;
                let (y, z) = if vertical {
                    (n / 20 % 2, n / 40)
                } else {
                    (n / 20 % 20, n / 400)
                };
                let row = if vertical { z } else { y };
                if x < 7 || x > 12 || row < 7 || row > 12 {
                    samples[i] = StackSample {
                        x,
                        y: y as u8,
                        color: if vertical { y } else { z } as u8,
                    };
                    i += 1;
                }
                offsets[z + 1] = i;
                n += 1;
            }
            (samples, offsets)
        }
        const FLAT: ([StackSample; COUNT * 2], [usize; 21]) = sheets(false);
        const WALL: ([StackSample; COUNT * 2], [usize; 21]) = sheets(true);
        const TOP: [u8; 4] = [81, 216, 255, 255];
        static LEVEL: [SparseLevel<'static>; 1] =
            [SparseLevel::new(1, &[0, COUNT, COUNT * 2], &FLAT.0).unwrap()];
        static STACK: PreparedSpriteStack<'static> = PreparedSpriteStack::new(
            [20, 20, 2],
            [2560, 2560, 0],
            256,
            &[[255, 0, 0, 255], TOP],
            &LEVEL,
        )
        .unwrap();
        static WALL_LEVEL: [SparseLevel<'static>; 1] =
            [SparseLevel::new(1, &WALL.1, &WALL.0).unwrap()];
        static UPRIGHT: PreparedSpriteStack<'static> = PreparedSpriteStack::new(
            [20, 2, 20],
            [2560, 0, 2560],
            256,
            &[[255, 0, 0, 255], TOP],
            &WALL_LEVEL,
        )
        .unwrap();
        let mut frame = Frame::new(180, 389).unwrap();
        let mut work = Workspace::new(180, 389).unwrap();
        let mut cam = camera::camera([Fixed::ZERO; 3]);
        cam.pitch_deg = Fixed::from_int(22);
        cam.scale = scale;
        cam.focal_distance = Some(Fixed::from_int(260));
        let p = camera::projection(cam, [180, 389]);
        work.with_canvas(&mut frame, |tile| {
            tile.color.set_bounds([0, 0, 145, 389]);
            for &yaw in angles {
                let actor = Actor::new(
                    if vertical { &UPRIGHT } else { &STACK },
                    Pose {
                        position: position.map(Fixed::from_int),
                        yaw: Fixed::from_int(yaw),
                        pitch: Fixed::ZERO,
                        roll: Fixed::ZERO,
                        scale: [Fixed::ONE; 3],
                    },
                );
                let t = actor.transform(cam);
                tile.color.bytes.fill(0);
                tile.depth.fill(Fixed::MAX);
                for s in tile.depth.iter_mut().step_by(7) {
                    *s = Fixed::MIN;
                }
                assert!(super::super::perspective::draw(&actor, t, &p, tile));
                // Probe halfway between neighbouring cells as well as
                // their centres on the front of the second sheet.
                for x in -16..=16 {
                    for y in -16..=16 {
                        let (row, height) = if vertical { (3, y) } else { (y, 3) };
                        let [u, d, v] = core::array::from_fn(|k| {
                            t.origin[k]
                                + (t.axes[0][k] * x - t.axes[1][k] * row + t.axes[2][k] * height)
                                    / 2
                        });
                        let [sx, sy, ..] = p
                            .project_camera(mirui_sprite_stack::CameraPoint::new(u, v, d))
                            .unwrap();
                        let i = (sy.round().to_int() * 180 + sx.round().to_int()) as usize;
                        let color = &tile.color.bytes[i * 4..i * 4 + 4];
                        if i.is_multiple_of(7) {
                            assert_eq!(tile.depth[i], Fixed::MIN);
                            assert_eq!(color, &[0; 4]);
                        } else if sx.round().to_int() >= 145 || (x.abs() <= 1 && y.abs() <= 1) {
                            assert_eq!(tile.depth[i], Fixed::MAX, "opening or clip at yaw {yaw}");
                            assert_eq!(color, &[0; 4]);
                        } else if i32::abs(x).max(i32::abs(y)) >= 10 {
                            assert_eq!(color, &TOP, "yaw={yaw}, ({x},{y})");
                            assert!((tile.depth[i] - d).abs() < Fixed::ONE);
                        }
                    }
                }
            }
        });
    }

    #[test]
    fn optimized_samples_match_reference_colour_and_depth() {
        let mut frame = Frame::new(83, 55).unwrap();
        let mut work = Workspace::new(83, 55).unwrap();
        let mut cam = camera::camera([Fixed::ZERO; 3]);
        work.with_canvas(&mut frame, |tile| {
            for perspective in [false, true] {
                cam.pitch_deg = Fixed::from_int(if perspective { 22 } else { 55 });
                cam.focal_distance = perspective.then_some(Fixed::from_int(260));
                for scale in [
                    Fixed::ONE,
                    Fixed::from_ratio(42, 100),
                    Fixed::from_ratio(3, 4),
                ] {
                    cam.scale = if perspective {
                        scale * Fixed::from_ratio(3, 2)
                    } else {
                        scale
                    };
                    let p = camera::projection(cam, [83, 55]);
                    for (k, id) in [EnemyId::Hakimi, EnemyId::Runner, EnemyId::Tank]
                        .into_iter()
                        .enumerate()
                    {
                        for yaw in [0, 35, 90, 147, 216, 300] {
                            let mut actor = Actor::new(
                                enemy_stack(id, Fixed::ONE, false),
                                Pose {
                                    position: [
                                        Fixed::from_ratio(103 * k as i32 - 106, 3),
                                        Fixed::HALF,
                                        Fixed::from_int(4),
                                    ],
                                    yaw: Fixed::from_int(yaw),
                                    pitch: Fixed::ZERO,
                                    roll: Fixed::from_int(k as i32 * 3),
                                    scale: [Fixed::ONE; 3],
                                },
                            )
                            .with_enemy(id)
                            .with_flash(Fixed::HALF);
                            if yaw == 35 {
                                // Alternate reward palettes provide RGB while the
                                // original stack continues to own opacity.
                                actor.palette = &[[180, 130, 70, 31]; 256];
                            }
                            let t = actor.transform(cam);
                            assert!(
                                matches_reference(&actor, t, &p, tile, false),
                                "{id:?} yaw={yaw}, scale={scale:?}"
                            );
                        }
                    }
                }
            }
        });
    }
}
