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
    let level = actor.stack.levels()[0];
    let [left, top, right_edge, bottom] = tile.color.clip;
    let pitch = tile.color.pitch;
    let [ox, oy] = tile.color.origin;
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
            let x = p.center[0] + scale * u;
            let y = p.center[1] - scale * v;
            let mut prev = usize::MAX;
            for [dx, dy] in offsets {
                let xx = (x + dx).round().to_int();
                let yy = (y + dy).round().to_int();
                if xx < left || xx >= right_edge || yy < top || yy >= bottom {
                    continue;
                }
                let at = (yy - oy) as usize * pitch + (xx - ox) as usize;
                if at != prev && depth <= tile.depth[at] {
                    tile.depth[at] = depth;
                    tile.color.put(at, actor.shade(usize::from(s.color)));
                }
                prev = at;
            }
        }
    }
    true
}
