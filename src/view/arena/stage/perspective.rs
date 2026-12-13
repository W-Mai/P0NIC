//! Many cells in one actor map to the same Q8 perspective denominator.
//! Reuse their *exact* footprint. No quantization of position, view angle,
//! depth or animation is needed, even across the edge of a wall.
use super::Actor;
use mirui::types::{Fixed, GridBasis};
use mirui_sprite_stack::raster::{Projection, SceneCanvas, sprites::StackTransform};

const NEAR: Fixed = Fixed::from_ratio(2, 10);
const CACHE: usize = 64;

#[derive(Clone, Copy)]
struct Footprint {
    denominator: Fixed,
    scale: Fixed,
    bounds: [i32; 4],
    offsets: [[i16; 2]; 64],
}

impl Footprint {
    const EMPTY: Self = Self {
        denominator: Fixed::ZERO,
        scale: Fixed::ZERO,
        bounds: [0; 4],
        offsets: [[0; 2]; 64],
    };

    fn set(&mut self, den: Fixed, scale: Fixed, reference: Fixed, offsets: &[[Fixed; 2]]) {
        self.denominator = den;
        self.scale = scale;
        let mut rect = [i32::MAX, i32::MAX, i32::MIN, i32::MIN];
        for (out, &[a, b]) in self.offsets.iter_mut().zip(offsets) {
            let dx = (a * scale / reference).to_bits();
            let dy = (b * scale / reference).to_bits();
            *out = [dx as i16, dy as i16];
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
    let level = actor.stack.levels()[0];
    let [u, d, v] = t.origin;
    let plane = -u * up[0] + (-p.divide_perspective(Fixed::ONE) - d) * up[1] - v * up[2];
    let height = |z: usize| (Fixed::from_int(z as i32) - pz) * t.layer_spacing;
    let reverse = plane < height(0);
    if !reverse && plane <= height(level.layer_count() - 1) {
        return false;
    }
    let Some([_, _, reference, _]) = p.project_camera(u, v, d) else {
        return false;
    };
    if !reference.is_positive() {
        return false;
    }
    let grid = GridBasis::new(right, forward.map(|s| -s));
    let origin =
        core::array::from_fn::<_, 3, _>(|i| t.origin[i] + (-px * right[i] + py * forward[i]));
    let near = Fixed::ONE + p.apply_perspective(d) - p.apply_perspective(t.depth_radius);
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
            let mut prev = usize::MAX;
            let mut emit = |xx: i32, yy: i32| {
                if xx < l || yy < top || xx >= r || yy >= b {
                    return;
                }
                let at = tile.color.index(xx, yy);
                if at != prev && depth <= tile.depth[at] {
                    tile.depth[at] = depth;
                    tile.color.put(at, actor.shade(usize::from(s.color)));
                }
                prev = at;
            };
            if x0 == x1 && y1 - y0 <= 1 || y0 == y1 && x1 - x0 <= 1 {
                emit(x0, y0);
                if x0 != x1 || y0 != y1 {
                    emit(x1, y1);
                }
            } else {
                for &[a, b] in &f.offsets[..offsets.len()] {
                    emit((x + i32::from(a)) >> 8, (y + i32::from(b)) >> 8)
                }
            }
        }
    }
    true
}
