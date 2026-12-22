//! Many cells in one actor map to the same Q8 perspective denominator.
//! Reuse their *exact* footprint. No quantization of position, view angle,
//! depth or animation is needed, even across the edge of a wall.
use super::Actor;
use mirui::types::{Fixed, GridBasis};
use mirui_sprite_stack::raster::{Projection, SceneCanvas, sprites::StackTransform};

mod steep;

const NEAR: Fixed = Fixed::from_ratio(2, 10);
const CACHE: usize = 64;

// A footprint is at most a few dozen pixels wide at the near plane.
// Add signed Q8 offsets to an origin relative to its top left corner.
// Both sums are nonnegative and fit in 16 bits, so a single addition
// yields the exact two coordinates, including any subpixel carry.
fn pair(x: i32, y: i32) -> u32 {
    (x as u32).wrapping_add((y as u32) << 16)
}

#[derive(Clone, Copy)]
struct Footprint {
    denominator: Fixed,
    scale: Fixed,
    bounds: [i32; 4],
    offsets: [u32; 64],
}

impl Footprint {
    const EMPTY: Self = Self {
        denominator: Fixed::ZERO,
        scale: Fixed::ZERO,
        bounds: [0; 4],
        offsets: [0; 64],
    };

    fn set(&mut self, den: Fixed, scale: Fixed, reference: Fixed, offsets: &[[Fixed; 2]]) {
        self.denominator = den;
        self.scale = scale;
        let mut rect = [i32::MAX, i32::MAX, i32::MIN, i32::MIN];
        for (out, &[a, b]) in self.offsets.iter_mut().zip(offsets) {
            let dx = (a * scale / reference).to_bits();
            let dy = (b * scale / reference).to_bits();
            *out = pair(dx, dy);
            rect = [
                rect[0].min(dx),
                rect[1].min(dy),
                rect[2].max(dx),
                rect[3].max(dy),
            ];
        }
        self.bounds = rect;
    }
}

/// The arena uses single-level stacks. Delegate other layouts and tilted
/// actors whose layers straddle the eye plane to the general rasterizer.
pub(super) fn draw(
    actor: &Actor,
    t: StackTransform,
    p: &Projection,
    tile: &mut SceneCanvas<'_, '_>,
) -> bool {
    if !p.perspective.is_positive()
        || !p.slope.is_zero()
        || actor.stack.levels().len() != 1
        || !p.scale.is_positive()
        || p.scale > Fixed::from_int(4)
    {
        return false;
    }
    let [right, forward, up] = t.axes;
    let [px, py, pz] = actor.stack.pivot_q8().map(Fixed::from_bits);
    // A Q8 scale step can move an off-axis sample a whole pixel. The
    // orthographic shell can then expose the wrong colour or depth, even
    // on distant actors. Keep every cell throughout the camera transition.
    let level = actor.stack.levels()[0];
    let [u, d, v] = t.origin;
    let plane = -u * up[0] + (-p.divide_perspective(Fixed::ONE) - d) * up[1] - v * up[2];
    let height = |z: usize| (Fixed::from_int(z as i32) - pz) * t.layer_spacing;
    let reverse = plane < height(0);
    if !reverse && plane <= height(level.layer_count() - 1) {
        return false;
    }
    let Some([_, _, reference, _]) =
        p.project_camera(mirui_sprite_stack::CameraPoint::new(u, v, d))
    else {
        return false;
    };
    if !reference.is_positive() {
        return false;
    }
    let grid = GridBasis::new(right, forward.map(|s| -s));
    let origin =
        core::array::from_fn::<_, 3, _>(|i| t.origin[i] + (-px * right[i] + py * forward[i]));
    let den = Fixed::ONE + p.apply_perspective(d);
    let near = den - p.apply_perspective(t.depth_radius);
    // Low on screen, perspective magnification alone can pull adjacent
    // centres apart by half a pixel per unit of depth. Resolve whole faces
    // there. Keep the regular sampler for head-on views and near clipping.
    let below = p.apply_perspective(-v);
    if near >= NEAR
        && below >= den * Fixed::from_ratio(1, 5)
        && below * reference >= den * Fixed::HALF
        && steep::draw(actor, t, p, tile)
    {
        return true;
    }
    let biggest = p.scale / near.max(NEAR);
    let n = (biggest * 2 - Fixed::from_ratio(24, 100))
        .ceil()
        .to_int()
        .clamp(2, 8);
    let mut offsets = [[Fixed::ZERO; 2]; 64];
    let offsets = &mut offsets[..(n * n) as usize];
    for (i, o) in offsets.iter_mut().enumerate() {
        let a = (Fixed::from_int(i as i32 / n) + Fixed::HALF) / n - Fixed::HALF;
        let b = (Fixed::from_int(i as i32 % n) + Fixed::HALF) / n - Fixed::HALF;
        *o = [
            reference * (a * right[0] + b * forward[0]),
            -reference * (a * right[2] + b * forward[2]),
        ];
    }
    let [l, top, r, b] = tile.color.clip;
    let mut tinted = [[0; 4]; 256];
    let palette = actor.colors(&mut tinted);
    let mut write = super::cast::sample_writer(tile);
    let mut cache = [Footprint::EMPTY; CACHE];
    for k in 0..level.layer_count() {
        let z = if reverse {
            level.layer_count() - 1 - k
        } else {
            k
        };
        let h = height(z);
        let layer = core::array::from_fn(|i| origin[i] + h * up[i]);
        for s in level.layer(z).unwrap_or_default() {
            let [u, depth, v] = grid.at(layer, i32::from(s.x), i32::from(s.y));
            let den = Fixed::ONE + p.apply_perspective(depth);
            if den < NEAR {
                continue;
            }
            let f = &mut cache[den.to_bits() as usize % CACHE];
            if f.denominator != den {
                f.set(den, p.scale / den, reference, offsets);
            }
            // Fold the half pixel for rounding into the shared cell center.
            let x = (p.center[0] + f.scale * u + Fixed::HALF).to_bits();
            let y = (p.center[1] - f.scale * v + Fixed::HALF).to_bits();
            let [dx, dy, ex, ey] = f.bounds;
            let (x0, y0, x1, y1) = ((x + dx) >> 8, (y + dy) >> 8, (x + ex) >> 8, (y + ey) >> 8);
            if x1 < l || y1 < top || x0 >= r || y0 >= b {
                continue;
            }
            let color = palette[usize::from(s.color)];
            let mut emit = |x, y| write(x, y, depth, color);
            let base = pair(x - (x0 << 8), y - (y0 << 8));
            // A single pixel or an adjacent horizontal/vertical pair
            // needs no coverage mask. Both extents are nonnegative.
            let span = (x1 - x0) + (y1 - y0);
            if span <= 1 {
                emit(x0, y0);
                if span != 0 {
                    emit(x1, y1);
                }
            } else if x1 - x0 < 8 && y1 - y0 < 8 {
                // All sub-samples of a voxel have the same depth and colour.
                // Union their exact destinations before testing depth. Never
                // fill the bounding box: oblique cells can have empty corners.
                let mut covered = 0u64;
                for &offset in &f.offsets[..offsets.len()] {
                    let xy = offset.wrapping_add(base);
                    let col = (xy >> 8) & 255;
                    let row = xy >> 24;
                    covered |= 1 << (row * 8 + col);
                }
                while covered != 0 {
                    let bit = covered.trailing_zeros() as i32;
                    emit(x0 + bit % 8, y0 + bit / 8);
                    covered &= covered - 1;
                }
            } else {
                for &offset in &f.offsets[..offsets.len()] {
                    let xy = offset.wrapping_add(base);
                    emit(x0 + ((xy >> 8) & 255) as i32, y0 + (xy >> 24) as i32);
                }
            }
        }
    }
    true
}
