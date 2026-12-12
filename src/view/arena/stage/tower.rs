//! Reuse the stage's sampled voxel rasterizer, retaining the depth of each
//! visible sample until the textured wall pass has finished.
use super::{
    Camera, Fixed, Game, Geometry, HeroFrame, MUTATED_UID, PART_UID_BASE, PLAYER_UID, Pose,
    PreparedSpriteStack, StackVisual, actor_visual, body_stack, camera, part_stack,
};
use mirui::types::Color;
use mirui_sprite_stack::raster::{
    SceneCanvas,
    sprites::{ProjectedStack, StackTransform},
};

pub(super) struct Actor {
    stack: &'static PreparedSpriteStack<'static>,
    pose: Pose,
    pub(super) palette: &'static [[u8; 4]],
    flash: Fixed,
}

impl Actor {
    pub(super) fn new(stack: &'static PreparedSpriteStack<'static>, pose: Pose) -> Self {
        Self {
            stack,
            pose,
            palette: stack.palette(),
            flash: Fixed::ZERO,
        }
    }

    pub(super) fn with_flash(mut self, flash: Fixed) -> Self {
        self.flash = flash.clamp(Fixed::ZERO, Fixed::ONE);
        self
    }

    pub(super) fn visual(self) -> StackVisual {
        let visual = StackVisual::new(Geometry::Sampled(self.stack))
            .at(self.pose)
            .with_flash(self.flash);
        if core::ptr::eq(self.palette, self.stack.palette()) {
            visual
        } else {
            visual.with_palette(self.palette)
        }
    }

    fn shade(&self, i: usize) -> u32 {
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

pub(in crate::view::arena) fn draw_actors(
    game: &Game,
    cam: Camera,
    pixels: [u16; 2],
    tile: &mut SceneCanvas<'_, '_>,
) {
    let projection = camera::projection(cam, pixels);
    let hero = HeroFrame::of(game);
    for &uid in &game.fx.visible[..game.fx.visible_count] {
        let actor = match uid {
            PLAYER_UID | MUTATED_UID => body_stack(&hero),
            PART_UID_BASE.. => part_stack(&hero, (uid - PART_UID_BASE) as u8),
            _ => actor_visual(game, uid),
        };
        // Up to 32 source layers, including variants scaled to 1.875x.
        let Some(mut stack) = ProjectedStack::<64>::new(
            actor.stack,
            actor.transform(cam),
            &projection,
            Fixed::ONE,
            |_, _| Some(Fixed::ZERO),
        ) else {
            continue;
        };
        stack.prepare_regions(&projection);
        stack
            .view()
            .draw(tile, &projection, |s| actor.shade(usize::from(s.color)));
    }
}
