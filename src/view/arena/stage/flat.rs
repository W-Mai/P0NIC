//! Orthographic, unit-cell specialization of the sampled voxel pass. At
//! normal zoom the four subpixel offsets and scale are constant for an
//! entire actor. Resolve them once, retaining the exact depth of each cell.
use mirui::types::{Fixed, GridBasis};
use mirui_sprite_stack::raster::{Projection, SceneCanvas, sprites::StackTransform};

use super::Actor;

/// Return false for projections that need the general sprite rasterizer.
pub(super) fn draw(
    actor: &Actor,
    transform: StackTransform,
    p: &Projection,
    tile: &mut SceneCanvas<'_, '_>,
) -> bool {
    let scale = p.scale;
    if !p.perspective.is_zero()
        || !p.slope.is_zero()
        || !scale.is_positive()
        || scale * 2 - Fixed::from_ratio(24, 100) > Fixed::from_int(2)
        || actor.stack.levels().len() != 1
    {
        return false;
    }
    let [right, forward, up] = transform.axes;
    let grid = GridBasis::new(right, forward.map(|s| -s));
    let [px, py, pz] = actor.stack.pivot_q8().map(Fixed::from_bits);
    let origin = core::array::from_fn::<_, 3, _>(|i| {
        transform.origin[i] + (-px * right[i] + py * forward[i])
    });
    // Keep both fixed-point rounding steps from the footprint normalization.
    let offsets: [[Fixed; 2]; 4] = core::array::from_fn(|i| {
        let a = Fixed::from_ratio(if i < 2 { -1 } else { 1 }, 4);
        let b = Fixed::from_ratio(if i & 1 == 0 { -1 } else { 1 }, 4);
        let dx = scale * (a * right[0] + b * forward[0]);
        let dy = -scale * (a * right[2] + b * forward[2]);
        [dx * scale / scale, dy * scale / scale]
    });
    // Each axis spans less than one pixel. Pack four nonnegative Q8
    // distances from the minimum in separate 16-bit lanes. The carry out
    // of each fractional byte tells us which column or row it falls in.
    const LANES: u64 = 0x0001_0001_0001_0001;
    const CARRY: u64 = LANES << 8;
    let mut lo = offsets[0];
    for [x, y] in offsets {
        lo = [lo[0].min(x), lo[1].min(y)];
    }
    let mut deltas = [0u64; 2];
    for (i, sample) in offsets.iter().enumerate() {
        for axis in 0..2 {
            let d = (sample[axis] - lo[axis]).to_bits();
            if d > 255 {
                return false;
            }
            deltas[axis] |= (d as u64) << (16 * i);
        }
    }
    let mut tinted = [[0; 4]; 256];
    let palette = actor.colors(&mut tinted);
    let level = actor.flat_level(scale);
    let [left, top, right_edge, bottom] = tile.color.clip;
    let mut write = super::cast::sample_writer(tile);
    for k in 0..level.layer_count() {
        let z = if up[1].is_positive() {
            level.layer_count() - 1 - k
        } else {
            k
        };
        let h = (Fixed::from_int(z as i32) - pz) * transform.layer_spacing;
        let layer = core::array::from_fn(|i| origin[i] + h * up[i]);
        for s in level.layer(z).unwrap_or_default() {
            let [u, depth, v] = grid.at(layer, i32::from(s.x), i32::from(s.y));
            let x = (p.center[0] + scale * u + lo[0] + Fixed::HALF).to_bits();
            let y = (p.center[1] - scale * v + lo[1] + Fixed::HALF).to_bits();
            let x0 = x >> 8;
            let y0 = y >> 8;
            if x0 + 1 < left || y0 + 1 < top || x0 >= right_edge || y0 >= bottom {
                continue;
            }
            let right = deltas[0] + (x & 255) as u64 * LANES;
            let down = deltas[1] + (y & 255) as u64 * LANES;
            let color = palette[usize::from(s.color)];
            let mut emit = |x, y| write(x, y, depth, color);
            if (!right & !down) & CARRY != 0 {
                emit(x0, y0);
            }
            if (right & !down) & CARRY != 0 {
                emit(x0 + 1, y0);
            }
            if (!right & down) & CARRY != 0 {
                emit(x0, y0 + 1);
            }
            if (right & down) & CARRY != 0 {
                emit(x0 + 1, y0 + 1);
            }
        }
    }
    true
}
