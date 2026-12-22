//! Sampled voxel actor pass built directly on `mirui-sprite-stack` 0.63's
//! `ProjectedStack`, `VoxelScratch`, `should_use_steep`, and `draw_steep_faces`,
//! sharing the color/depth canvas with the 3D textured wall pass.

use std::sync::{Mutex, OnceLock};

use super::{
    Camera, Fixed, Game, Geometry, HeroFrame, MUTATED_UID, PART_UID_BASE, PLAYER_UID, Pose,
    PreparedSpriteStack, StackVisual, actor_visual, body_stack, camera, part_stack,
};
use mirui::types::Color;
use mirui_sprite_stack::raster::{
    Projection, SceneCanvas,
    sprites::{ProjectedStack, StackTransform, VoxelScratch, draw_steep_faces, should_use_steep},
};

/// Palette indices `>= 32` carry baked outlines and contact AO on enemy sculpts;
/// hit-flashing preserves them so silhouettes stay crisp.
pub(super) const OUTLINE_PRESERVE_FROM: u16 = 32;

const MAX_SCRATCH_SLOTS: usize = if cfg!(target_arch = "wasm32") { 1 } else { 4 };
const SCRATCH_EXTENT: [u16; 3] = [64, 64, 64];

fn with_scratch<R>(f: impl FnOnce(&mut VoxelScratch) -> R) -> R {
    static POOL: OnceLock<Box<[Mutex<Option<VoxelScratch>>]>> = OnceLock::new();
    let pool = POOL.get_or_init(|| {
        (0..MAX_SCRATCH_SLOTS)
            .map(|_| Mutex::new(None))
            .collect::<Vec<_>>()
            .into_boxed_slice()
    });
    let mut guard = pool
        .iter()
        .find_map(|slot| slot.try_lock().ok())
        .unwrap_or_else(|| pool[0].lock().unwrap_or_else(|e| e.into_inner()));
    let scratch = guard.get_or_insert_with(|| {
        let budget =
            VoxelScratch::required_bytes(SCRATCH_EXTENT).expect("64x64x64 VoxelScratch budget");
        VoxelScratch::new(SCRATCH_EXTENT, budget).expect("allocate VoxelScratch")
    });
    f(scratch)
}

#[derive(Clone, Copy)]
pub(in crate::view::arena) struct Actor {
    pub(in crate::view::arena) stack: &'static PreparedSpriteStack<'static>,
    pub(super) pose: Pose,
    pub(super) palette: &'static [[u8; 4]],
    pub(super) tint: Option<([u8; 3], Fixed)>,
    pub(super) flash: Fixed,
    pub(super) flash_preserve_from: u16,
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
            tint: None,
            flash: Fixed::ZERO,
            flash_preserve_from: u16::MAX,
            hidden: false,
            hero_body: false,
            hero_part: false,
        }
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

    pub(super) fn with_tint(mut self, tint: Option<[u8; 3]>, strength: Fixed) -> Self {
        self.tint = tint.map(|rgb| (rgb, strength.clamp(Fixed::ZERO, Fixed::ONE)));
        self
    }

    pub(super) fn with_flash(mut self, flash: Fixed) -> Self {
        self.flash = flash.clamp(Fixed::ZERO, Fixed::ONE);
        self.flash_preserve_from = u16::MAX;
        self
    }

    pub(super) fn with_flash_preserving(mut self, flash: Fixed, preserve_from: u16) -> Self {
        self.flash = flash.clamp(Fixed::ZERO, Fixed::ONE);
        self.flash_preserve_from = preserve_from;
        self
    }

    pub(super) fn visual(self) -> StackVisual {
        let mut visual = StackVisual::new(Geometry::Sampled(self.stack))
            .at(self.pose)
            .visible(!self.hidden);
        if !core::ptr::eq(self.palette, self.stack.palette()) {
            visual = visual.palette(self.palette);
        }
        if let Some(([r, g, b], strength)) = self.tint {
            visual = visual.tint(Color::rgb(r, g, b), strength);
        }
        if !self.flash.is_zero() {
            visual = if self.flash_preserve_from < u16::MAX {
                visual.flash_preserving(self.flash, self.flash_preserve_from)
            } else {
                visual.flash(self.flash)
            };
        }
        visual
    }

    /// Pre-bake palette -> tint -> flash once per actor onto a stack LUT so hot
    /// voxel loops do O(1) lookups with zero per-voxel blending.
    pub(super) fn shade_lut<'a>(&self, out: &'a mut [u32; 256]) -> &'a [u32] {
        let count = self
            .palette
            .len()
            .min(self.stack.palette().len())
            .min(out.len());
        for (i, dst) in out[..count].iter_mut().enumerate() {
            *dst = self.shade(i);
        }
        &out[..count]
    }

    pub(super) fn shade(&self, i: usize) -> u32 {
        let [r, g, b, _] = self.palette[i];
        let a = self.stack.palette()[i][3];
        let mut c = Color::rgba(r, g, b, a);
        if let Some(([tr, tg, tb], strength)) = self.tint
            && !strength.is_zero()
        {
            c = Color::lerp(c, Color::rgba(tr, tg, tb, a), strength);
        }
        if !self.flash.is_zero() && i < usize::from(self.flash_preserve_from) {
            c = Color::lerp(c, Color::rgba(255, 255, 255, a), self.flash);
        }
        u32::from_le_bytes([c.r, c.g, c.b, a])
    }

    fn transform(&self, cam: Camera) -> StackTransform {
        let pose = self.pose;
        let (sy, cy) = (Fixed::sin_deg(pose.yaw), Fixed::cos_deg(pose.yaw));
        let (sp, cp) = (Fixed::sin_deg(pose.pitch), Fixed::cos_deg(pose.pitch));
        let (sr, cr) = (Fixed::sin_deg(pose.roll), Fixed::cos_deg(pose.roll));
        let [sx, sy_scale, sz] = pose.scale;
        // Stack coordinates are [right, forward, up]; Pose is Y-up with scale [sx, sy, sz].
        let local_axes = [
            [sx, Fixed::ZERO, Fixed::ZERO],
            [Fixed::ZERO, Fixed::ZERO, sz],
            [Fixed::ZERO, sy_scale, Fixed::ZERO],
        ];
        let axes = local_axes.map(|[x, y, z]| {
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
        // Nearest corner controls perspective LOD, automatically respecting Pose.scale.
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

/// Resolve each pose once. Primary actors (`0..primary_actors`) pair 1:1 with
/// `fx.visible[..visible_count]`; articulated sub-parts (wielded 3D weapons,
/// boss limbs, crowns, basketballs, tape reels) follow immediately in the same
/// contiguous slice so parallel band passes and the depth buffer treat them uniformly.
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

/// Read-only `Sync` actor batch for serial or `ParallelWorkspaces` band rendering.
pub(in crate::view::arena) struct ActorPass<'a> {
    actors: &'a [Actor],
    cam: Camera,
    pixels: [u16; 2],
    parallel: bool,
}

impl<'a> ActorPass<'a> {
    pub(in crate::view::arena) fn new(
        game: &'a Game,
        cam: Camera,
        view: mirui::types::Rect,
    ) -> Self {
        let actors = &game.fx.actors;
        let pixels = camera::placement(view).3;
        let parallel = actors.len() >= 24
            || (cam.focal_distance.is_some() && game.sim.boss_uid.is_some());
        Self {
            actors,
            cam,
            pixels,
            parallel,
        }
    }

    pub(in crate::view::arena) const fn wants_parallel(&self) -> bool {
        self.parallel
    }

    /// Sample the live or transformed hero's actual vertical midpoint so
    /// hovering over cover drops the locator cleanly.
    pub(in crate::view::arena) fn hero_midpoint(&self) -> Option<[Fixed; 3]> {
        let a = self.actors.iter().find(|a| a.hero_body)?;
        let [x, y, z] = a.pose.position;
        let height = Fixed::from(a.stack.extent()[2])
            * Fixed::from_ratio(a.stack.spacing_q8(), 256)
            * a.pose.scale[1];
        Some([x, y + height / 2, z])
    }

    /// Restore only the hero, their wielded 3D weapons, and orbiters after
    /// clipping the covered cast.
    pub(in crate::view::arena) fn draw_hero(&self, tile: &mut SceneCanvas<'_, '_>) {
        let projection = camera::projection(self.cam, self.pixels);
        with_scratch(|scratch| {
            for actor in self.actors {
                if actor.hero_part && !actor.hidden {
                    draw_actor(actor, self.cam, &projection, tile, scratch);
                }
            }
        });
    }

    pub(in crate::view::arena) fn draw(&self, tile: &mut SceneCanvas<'_, '_>) {
        draw_batch(self.actors, self.cam, self.pixels, tile);
    }
}

fn draw_batch(actors: &[Actor], cam: Camera, pixels: [u16; 2], tile: &mut SceneCanvas<'_, '_>) {
    let projection = camera::projection(cam, pixels);
    with_scratch(|scratch| {
        for actor in actors {
            if !actor.hidden {
                draw_actor(actor, cam, &projection, tile, scratch);
            }
        }
    });
}

fn draw_actor(
    actor: &Actor,
    cam: Camera,
    projection: &Projection,
    tile: &mut SceneCanvas<'_, '_>,
    scratch: &mut VoxelScratch,
) {
    let transform = actor.transform(cam);
    let mut lut = [0u32; 256];
    let colors = actor.shade_lut(&mut lut);
    let use_steep = should_use_steep(&transform, projection)
        || (projection.perspective.is_positive()
            && actor.pose.scale[1] > Fixed::ONE
            && {
                let den = Fixed::ONE + projection.apply_perspective(transform.origin[1]);
                den >= Fixed::from_ratio(2, 10)
                    && transform.axes[2][2].abs()
                        * transform.layer_spacing
                        * (projection.scale / den)
                        > Fixed::from_ratio(9, 10)
            });
    if use_steep
        && draw_steep_faces(actor.stack, transform, projection, tile, scratch, |i| {
            colors[usize::from(i)]
        })
    {
        return;
    }
    let Some(mut stack) =
        ProjectedStack::<128>::new(actor.stack, transform, projection, Fixed::ONE, |_, _| {
            Some(Fixed::ZERO)
        })
    else {
        return;
    };
    stack.prepare_regions(projection);
    stack
        .view()
        .draw_with_scratch(tile, projection, scratch, |s| colors[usize::from(s.color)]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::EnemyId;
    use crate::view::models::{ModelKind, model};
    use mirui_sprite_stack::raster::{Frame, ParallelWorkspaces, Projection, Workspace};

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
        let mut lut = [0u32; 256];
        let colors = actor.shade_lut(&mut lut);
        reset(tile);
        with_scratch(|scratch| {
            let mut fast =
                ProjectedStack::<128>::new(actor.stack, t, p, Fixed::ONE, |_, _| Some(Fixed::ZERO))
                    .unwrap();
            fast.prepare_regions(p);
            fast.view()
                .draw_with_scratch(tile, p, scratch, |s| colors[usize::from(s.color)]);
        });
        let color_out = tile.color.bytes.to_vec();
        let depth_out = tile.depth.to_vec();
        if cover {
            assert!(color_out.iter().any(|c| *c != 0));
        }
        reset(tile);
        let mut reference =
            ProjectedStack::<128>::new(actor.stack, t, p, Fixed::ONE, |_, _| Some(Fixed::ZERO))
                .unwrap();
        reference.prepare_regions(p);
        reference
            .view()
            .draw(tile, p, |s| actor.shade(usize::from(s.color)));
        color_out == tile.color.bytes && depth_out == tile.depth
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
            for depth in [0, -96, -146] {
                for yaw in [0, 26, 47, 135, 270] {
                    let actor = Actor::new(
                        model(ModelKind::Enemy(EnemyId::Hakimi)).stack,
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
                        model(ModelKind::Enemy(id)).stack,
                        Pose {
                            position: [Fixed::ZERO; 3],
                            yaw: Fixed::from_int(id as i32 * 113 % 360),
                            pitch: Fixed::ZERO,
                            roll: Fixed::from_int(3),
                            scale: [Fixed::ONE; 3],
                        },
                    );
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
                        model(ModelKind::Enemy(id)).stack,
                        Pose {
                            position: [side * x, -16, z].map(Fixed::from_int),
                            yaw: Fixed::ZERO,
                            pitch: Fixed::ZERO,
                            roll: Fixed::ZERO,
                            scale: [Fixed::ONE; 3],
                        },
                    );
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
        check_foreground_sheet(
            [0, -16, -90],
            Fixed::from_ratio(3, 2),
            true,
            &[0, -16, 18, 30],
        );
    }

    fn check_foreground_sheet(position: [i32; 3], scale: Fixed, vertical: bool, angles: &[i32]) {
        use mirui_sprite_stack::{SparseLevel, StackSample};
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
                assert!(should_use_steep(&t, &p));
                let mut lut = [0u32; 256];
                let colors = actor.shade_lut(&mut lut);
                let handled = with_scratch(|scratch| {
                    draw_steep_faces(actor.stack, t, &p, tile, scratch, |i| {
                        colors[usize::from(i)]
                    })
                });
                assert!(handled);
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
                                model(ModelKind::Enemy(id)).stack,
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
                            .with_flash(Fixed::HALF);
                            if yaw == 35 {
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

    #[test]
    fn parallel_bands_match_serial_color_even_on_ties_and_resize() {
        let actors: Vec<_> = (0..72)
            .map(|i| {
                let n = i % 18;
                Actor::new(
                    model(ModelKind::Enemy(EnemyId::Hakimi)).stack,
                    Pose {
                        position: [
                            Fixed::from_int(n % 6 * 25 - 65),
                            Fixed::ZERO,
                            Fixed::from_int(n / 6 * 35 - 44),
                        ],
                        yaw: Fixed::from_int(n * 13),
                        pitch: Fixed::ZERO,
                        roll: Fixed::from_int(n % 5),
                        scale: [Fixed::ONE; 3],
                    },
                )
                .with_flash(Fixed::from_ratio(i / 18, 3))
            })
            .collect();
        for (width, height, perspective) in [(163, 95, false), (180, 101, true), (163, 95, true)] {
            let pixels = [width as u16, height as u16];
            let mut cam = camera::camera([Fixed::ZERO; 3]);
            if perspective {
                cam.pitch_deg = Fixed::from_int(22);
                cam.focal_distance = Some(Fixed::from_int(260));
                cam.scale = Fixed::from_ratio(3, 2);
            }
            let mut serial_frame = Frame::new(width, height).unwrap();
            let mut serial_work = Workspace::new(width, height).unwrap();
            serial_work.with_canvas(&mut serial_frame, |tile| {
                tile.depth.fill(Fixed::MAX);
                tile.color.bytes.fill(0);
                draw_batch(&actors, cam, pixels, tile);
            });

            let mut par_frame = Frame::new(width, height).unwrap();
            let mut par_work = ParallelWorkspaces::new(width, height.div_ceil(4).max(1), 4).unwrap();
            par_work
                .render_rows(&mut par_frame, &|tile| {
                    tile.depth.fill(Fixed::MAX);
                    tile.color.bytes.fill(0);
                    draw_batch(&actors, cam, pixels, tile);
                    Ok(())
                })
                .unwrap();
            assert_eq!(
                serial_frame.texture.read_pixels().unwrap().bytes(),
                par_frame.texture.read_pixels().unwrap().bytes()
            );
        }
    }
}
