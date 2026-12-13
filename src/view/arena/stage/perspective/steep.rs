//! Close to the camera, a projected voxel centre is no longer a good
//! approximation for its footprint. Rasterize just the exposed faces at
//! their own depth. A hole in a surface still shows whatever lies behind it.
use super::{Actor, Fixed, Projection, SceneCanvas, StackTransform};
use std::cell::RefCell;

const SIDE: usize = 64;
const LAYERS: usize = 32;
const EMPTY: u8 = 255;
type Vec3 = [f32; 3];

// One empty cell of padding on all six sides lets us treat the outer
// boundaries like any other interface. Keep the scratch off the WASM stack.
type Volume = [u8; (SIDE + 2) * (SIDE + 2) * (LAYERS + 2)];
thread_local! {
    static VOLUME: RefCell<Volume> = const { RefCell::new([0; size_of::<Volume>()]) };
}

fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: Vec3, b: Vec3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(super) fn draw(
    actor: &Actor,
    t: StackTransform,
    p: &Projection,
    tile: &mut SceneCanvas<'_, '_>,
) -> bool {
    let dims = actor.stack.extent().map(usize::from);
    let [w, h, layers] = dims;
    let level = actor.stack.levels()[0];
    if w > SIDE
        || h > SIDE
        || layers > LAYERS
        || actor.stack.palette().len() > usize::from(EMPTY)
        || level.step() != 1
    {
        return false;
    }
    let scale = p.scale.to_f32();
    let perspective = p.perspective.to_f32();
    let center = p.center.map(Fixed::to_f32);
    let clip = tile.color.clip;
    let mut tinted = [[0; 4]; 256];
    let palette = actor.colors(&mut tinted);
    let mut write = super::super::cast::sample_writer(tile);
    let mut plot = |i, j, den: f32, slot: u8| {
        let depth = (den - 1.0) / perspective;
        write(i, j, Fixed::from_f32(depth), palette[usize::from(slot)]);
    };

    // Homogeneous coordinates relative to the lens centre. The model's
    // rows run opposite to its forward vector.
    let project = |[a, b, c]: Vec3| [scale * a, -scale * c, perspective * b];
    let [right, forward, up] = t.axes.map(|a| a.map(Fixed::to_f32));
    let axes = [
        project(right),
        project(forward.map(|n| -n)),
        project(up.map(|n| n * t.layer_spacing.to_f32())),
    ];
    let mut base = project(t.origin.map(Fixed::to_f32));
    base[2] += 1.0;
    for (axis, q) in axes.into_iter().zip(actor.stack.pivot_q8()) {
        let pivot = Fixed::from_bits(q).to_f32();
        for j in 0..3 {
            base[j] -= pivot * axis[j];
        }
    }
    VOLUME.with_borrow_mut(|volume| {
        let stride = [1, w + 2, (w + 2) * (h + 2)];
        let offset = stride[0] + stride[1] + stride[2];
        volume[..stride[2] * (layers + 2)].fill(EMPTY);
        for z in 0..layers {
            for s in level.layer(z).unwrap_or_default() {
                volume[offset + z * stride[2] + s.y as usize * stride[1] + s.x as usize] = s.color;
            }
        }
        let mut cells = [EMPTY; SIDE * SIDE];
        for [a, b, d] in [[0, 1, 2], [1, 2, 0], [0, 2, 1]] {
            let [x, y, z] = [axes[a], axes[b], axes[d]];
            let [nx, ny, nz] = [dims[a], dims[b], dims[d]];
            let [ix, iy, iz] = [stride[a], stride[b], stride[d]];
            let normal = cross(x, y);
            let sign = dot(normal, z);
            for k in 0..=nz {
                // Interface k lies between cells k-1 and k. Only a filled
                // cell with an empty neighbour towards the eye can show.
                let o = core::array::from_fn(|i| base[i] + (k as f32 - 0.5) * z[i]);
                let det = dot(normal, o);
                let side = usize::from(det * sign > 0.0);
                if side + k == 0 || side + k > nz || det.abs() < 0.00001 {
                    continue;
                }
                let occupied = offset + (side + k - 1) * iz;
                let vacant = offset + k * iz - side * iz;
                cells.fill(EMPTY);
                let (mut minx, mut miny, mut maxx, mut maxy) = (nx, ny, 0, 0);
                for row in 0..ny {
                    for col in 0..nx {
                        let index = row * iy + col * ix;
                        let color = volume[occupied + index];
                        if color != EMPTY && volume[vacant + index] == EMPTY {
                            minx = minx.min(col);
                            miny = miny.min(row);
                            maxx = maxx.max(col);
                            maxy = maxy.max(row);
                            cells[row * SIDE + col] = color;
                        }
                    }
                }
                if minx < nx {
                    raster(
                        [x, y, o],
                        [minx, miny, maxx, maxy],
                        &cells,
                        center,
                        clip,
                        &mut plot,
                    );
                }
            }
        }
    });
    true
}

fn raster(
    [x, y, o]: [Vec3; 3],
    [minx, miny, maxx, maxy]: [usize; 4],
    cells: &[u8; SIDE * SIDE],
    [cx, cy]: [f32; 2],
    [left, top, right, bottom]: [i32; 4],
    mut plot: impl FnMut(i32, i32, f32, u8),
) {
    // The entire stack is ahead of the near plane, so a face lies within
    // the screen bounds of its four projected corners.
    let (mut x0, mut y0, mut x1, mut y1) = (right, bottom, left, top);
    for col in [minx as f32 - 0.5, maxx as f32 + 0.5] {
        for row in [miny as f32 - 0.5, maxy as f32 + 0.5] {
            let at = |n: usize| o[n] + col * x[n] + row * y[n];
            let sx = cx + at(0) / at(2);
            let sy = cy + at(1) / at(2);
            x0 = x0.min(sx.floor() as i32);
            y0 = y0.min(sy.floor() as i32);
            x1 = x1.max(sx.ceil() as i32);
            y1 = y1.max(sy.ceil() as i32);
        }
    }
    // Rows of the inverse of (X, Y, O) up to a common determinant.
    // Each ray hits the plane at most once, including shared cell edges.
    let normal = cross(x, y);
    let det = dot(normal, o);
    let cols = cross(y, o);
    let rows = cross(o, x);
    for j in y0.max(top)..y1.min(bottom) {
        let origin = |a: Vec3| (j as f32 - cy) * a[1] + a[2];
        let (a, b, c) = (origin(cols), origin(rows), origin(normal));
        for i in x0.max(left)..x1.min(right) {
            let dx = i as f32 - cx;
            let inv = (dx * normal[0] + c).recip();
            let col = ((dx * cols[0] + a) * inv + 0.5).floor() as i32;
            let row = ((dx * rows[0] + b) * inv + 0.5).floor() as i32;
            if col as usize >= SIDE || row as usize >= SIDE {
                continue;
            }
            let slot = cells[col as usize + SIDE * row as usize];
            if slot != EMPTY && inv.is_finite() {
                plot(i, j, det * inv, slot);
            }
        }
    }
}
