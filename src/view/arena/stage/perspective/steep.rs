//! Inverse mapping for close layers seen from above. A screen pixel samples
//! the actual cell and the depth of its own ray on the layer. This keeps
//! neighbouring faces continuous without painting over transparent cells.
use super::{Actor, Fixed, Projection, SceneCanvas, StackTransform};

const SIDE: usize = 64;
const EMPTY: u8 = 255;
type Vec3 = [f32; 3];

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
    let [w, h, layers] = actor.stack.extent().map(usize::from);
    if w > SIDE || h > SIDE || actor.stack.palette().len() > usize::from(EMPTY) {
        return false;
    }
    let [right, forward, up] = t.axes.map(|a| a.map(Fixed::to_f32));
    let spacing = t.layer_spacing.to_f32();
    let perspective = p.perspective.to_f32();
    let [u, d, v] = t.origin.map(Fixed::to_f32);
    let eye = [-u, -d - perspective.recip(), -v];
    // Only use horizontal slices when a ray advances at most one cell
    // along either in-plane axis between layers. Keep the regular sampler
    // for grazing angles and widely spaced slices.
    if dot(eye, up) <= spacing * dot(eye, right).abs().max(dot(eye, forward).abs()) {
        return false;
    }
    let [px, py, pz] = actor.stack.pivot_q8().map(|q| Fixed::from_bits(q).to_f32());
    let scale = p.scale.to_f32();
    let [cx, cy] = p.center.map(Fixed::to_f32);
    let [left, top, right_edge, bottom] = tile.color.clip;
    let mut tinted = [[0; 4]; 256];
    let palette = actor.colors(&mut tinted);
    let mut write = super::super::cast::sample_writer(tile);
    let level = actor.stack.levels()[0];
    let mut cells = [EMPTY; SIDE * SIDE];

    // The columns X, Y, O map (column, row, 1) to homogeneous screen
    // coordinates relative to the lens centre. X and Y are shared by all
    // slices. Their cross products give the rows of the inverse up to scale.
    let project = |[a, b, c]: Vec3| [scale * a, -scale * c, perspective * b];
    let x = project(right);
    let y = project(forward.map(|s| -s));
    let normal = cross(x, y);
    for z in 0..layers {
        let samples = level.layer(z).unwrap_or_default();
        if samples.is_empty() {
            continue;
        }
        let height = (z as f32 - pz) * spacing;
        let mut o = project(core::array::from_fn(|i| {
            t.origin[i].to_f32() - px * right[i] + py * forward[i] + height * up[i]
        }));
        o[2] += 1.0;
        let cols = cross(y, o);
        let rows = cross(o, x);
        let det = dot(normal, o);
        cells.fill(EMPTY);
        let mut lo = [u8::MAX; 2];
        let mut hi = [0u8; 2];
        for s in samples {
            lo = [lo[0].min(s.x), lo[1].min(s.y)];
            hi = [hi[0].max(s.x), hi[1].max(s.y)];
            cells[usize::from(s.x) + SIDE * usize::from(s.y)] = s.color;
        }

        // The whole stack is ahead of the near plane. The four projected
        // corners therefore bound the slice, even when it crosses a screen edge.
        let (mut x0, mut y0, mut x1, mut y1) = (right_edge, bottom, left, top);
        for col in [f32::from(lo[0]) - 0.5, f32::from(hi[0]) + 0.5] {
            for row in [f32::from(lo[1]) - 0.5, f32::from(hi[1]) + 0.5] {
                let at = |k: usize| o[k] + col * x[k] + row * y[k];
                let sx = cx + at(0) / at(2);
                let sy = cy + at(1) / at(2);
                x0 = x0.min(sx.floor() as i32);
                y0 = y0.min(sy.floor() as i32);
                x1 = x1.max(sx.ceil() as i32);
                y1 = y1.max(sy.ceil() as i32);
            }
        }
        for j in y0.max(top)..y1.min(bottom) {
            let base = |a: Vec3| (j as f32 - cy) * a[1] + a[2];
            let (a, b, c) = (base(cols), base(rows), base(normal));
            for i in x0.max(left)..x1.min(right_edge) {
                let dx = i as f32 - cx;
                let inv = (dx * normal[0] + c).recip();
                let col = ((dx * cols[0] + a) * inv + 0.5).floor() as i32;
                let row = ((dx * rows[0] + b) * inv + 0.5).floor() as i32;
                if col as usize >= SIDE || row as usize >= SIDE {
                    continue;
                }
                let slot = cells[col as usize + SIDE * row as usize];
                if slot != EMPTY {
                    let depth = (det * inv - 1.0) / perspective;
                    write(i, j, Fixed::from_f32(depth), palette[usize::from(slot)]);
                }
            }
        }
    }
    true
}
