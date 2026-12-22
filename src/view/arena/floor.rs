//! Projected arena floor for a camera that yaws or uses perspective: the same
//! slabs, bevels, flecks, cracks and seams as the top-down path, carried
//! through the camera as polygons, plus the sky and far walls the third-person
//! pose reveals.
//!
//! Every polygon is cut at the camera's near plane, projected, cut to the view
//! and only then submitted, and never as a quad with a zero-length edge. The
//! software rasterizer decides a quad's winding with a shoelace in Q24.8 over
//! absolute physical pixels, which overflows for corners far outside the frame
//! and mis-fills a degenerate quad, so [`emit`] keeps the corners inside the
//! view and splits polygons that grow past [`MAX_EDGE_PX`].

use core::cell::RefCell;

use super::stage::ActorPass;
use mirui::prelude::*;
use mirui::render::texture::{ColorFormat, Texture};
use mirui_sprite_stack::{
    Camera,
    raster::{Frame as VoxelFrame, SceneCanvas, Workspace},
};

use crate::materials::mip::{Filter, Tile};
use crate::model::fixed;
use crate::view::arena::camera::{
    horizon_y, near_depth, placement, project_camera_space, to_camera,
};
use crate::view::arena::ground::{TILE, cell_hash, slab_color, theme};
use crate::view::arena::paint::ArenaPainter;

mod inlays;
pub(super) mod murals;
mod section;
pub(super) mod structures;
mod terrain;

thread_local! {
    /// Reusable `RGBA8888` scanline buffer for perspective-correct 3D `.mirx`
    /// pixel-art wall rasterization (exact pixel lock to `StackViewport`).
    static SCENE_FRAME: RefCell<Option<(VoxelFrame, Workspace)>> = const { RefCell::new(None) };
    static WALL_BUF: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    /// Reusable per-pixel depth buffer combining actors + solid 3D Tower walls.
    static WALL_DEPTH: RefCell<Vec<Fixed>> = const { RefCell::new(Vec::new()) };
    /// Reusable 2-row `RGBA8888` strip (`<= 640×2`, 5 KB) for 1-blit sky dither seams.
    static SKY_SEAM_BUF: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

/// Emit one 4px-tall 2px-voxel-grid checkerboard pixel-dither seam across the
/// full viewport width in ONE single `p.blit` (instead of 640 separate fills!).
fn sky_dither_seam(
    p: &mut ArenaPainter<'_, '_>,
    view: Rect,
    seam_y: i32,
    top_c: Color,
    bot_c: Color,
) {
    let (_, sx, _, pixels) = placement(view);
    let fw = usize::from(pixels[0]);
    if fw == 0 {
        return;
    }
    SKY_SEAM_BUF.with(|cell| {
        let mut buf = cell.borrow_mut();
        let needed = fw * 2 * 4;
        if buf.len() != needed {
            buf.resize(needed, 0);
        }
        let tc = [top_c.r, top_c.g, top_c.b, top_c.a];
        let bc = [bot_c.r, bot_c.g, bot_c.b, bot_c.a];
        for px in 0..fw {
            let i0 = px * 4;
            let i1 = (fw + px) * 4;
            if (px & 1) == 0 {
                buf[i0..i0 + 4].copy_from_slice(&bc);
                buf[i1..i1 + 4].copy_from_slice(&tc);
            } else {
                buf[i0..i0 + 4].copy_from_slice(&tc);
                buf[i1..i1 + 4].copy_from_slice(&bc);
            }
        }
        if let Ok(tex) = Texture::from_ref(&buf, fw as u16, 2, ColorFormat::RGBA8888) {
            p.blit(
                Rect::new(
                    view.x,
                    Fixed::from_int(seam_y),
                    Fixed::from_int(fw as i32) * sx,
                    Fixed::from_int(4),
                ),
                &tex,
            );
        }
    });
}

/// Corner budget: a convex polygon gains at most two corners per cut, four
/// cuts follow the near plane, and the parity fix may add one more.
const MAX_CORNERS: usize = 16;
/// Longest polygon edge, in physical pixels, the winding test stays exact for:
/// its running sum is bounded by (|x| + |y|) * edge, so 384 px keeps the Q24.8
/// sum inside i32 for frames far wider than 4K.
const MAX_EDGE_PX: i32 = 384;
/// How often a polygon may be quartered to get under [`MAX_EDGE_PX`].
const MAX_SPLITS: u32 = 4;
/// Physical frame area past which a single shoelace product (x * y in Q24.8)
/// leaves i32, so the floor falls back to a flat fill.
const SAFE_AREA: i64 = 8_388_608;
/// Bevel strip along a slab's far and right edges, in world units.
const RIM_WORLD: i32 = 4;
/// A slab narrower than this on screen drops its bevel, flecks and crack.
const DETAIL_MIN_PX: i32 = 44;
/// A fleck's world radius is the slab width over this, plus a hash offset.
const FLECK_DIVISOR: i32 = 22;
/// Far-wall height at full third-person weight, in world units.
const WALL_H: i32 = 56;

/// What every floor helper needs: the camera, the view and the frame's scale.
#[derive(Clone, Copy)]
pub(super) struct Frame {
    cam: Camera,
    view: Rect,
    /// Physical pixels per logical pixel.
    scale: Fixed,
    /// Shallowest depth the projection accepts.
    near: Fixed,
}

impl Frame {
    /// Build a clipped projection frame, or `None` past the 4K rasterizer safety area.
    pub(super) fn new(p: &ArenaPainter<'_, '_>, cam: Camera, view: Rect) -> Option<Self> {
        let scale = p.output_scale().max(Fixed::ONE);
        let area = i64::from((view.w * scale).to_int()) * i64::from((view.h * scale).to_int());
        if area >= SAFE_AREA {
            return None;
        }
        Some(Self {
            cam,
            view,
            scale,
            near: near_depth(cam),
        })
    }
}

/// Publicly accessible clipped & subdivided 3D world quad emitter for Tower walls
/// and other perspective ground geometry so `SwRenderer`'s Q24.8 winding test
/// never overflows near the camera plane or viewport border.
pub(super) fn emit_world_quad(
    p: &mut ArenaPainter<'_, '_>,
    f: Frame,
    world: [[Fixed; 3]; 4],
    color: Color,
) -> bool {
    emit(p, f, world, color, 0)
}

/// Publicly accessible near-plane and viewport-clipped 3D line segment emitter.
pub(super) fn emit_world_segment(
    p: &mut ArenaPainter<'_, '_>,
    f: Frame,
    a: [Fixed; 3],
    b: [Fixed; 3],
    color: Color,
    width: Fixed,
) {
    if let Some((pa, pb)) = world_segment(f, a, b) {
        p.line(pa, pb, color, width);
    }
}

// ---------------------------------------------------------------------------
// Perspective-correct 3D Pixel-Art Textured Wall Rasterizer (Zero Alloc!)
// Renders `tower_walls.mirx` (32x32 I4 tiles) onto `WALL_BUF` locked to the
// exact `StackViewport` integer pixel-art resolution (`640x360` at 2x).
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
struct CamUvVert {
    cx: f64,
    cy: f64,
    depth: f64,
    u: f64,
    v: f64,
}

#[derive(Clone, Copy)]
struct ScreenUvVert {
    x: f64,
    y: f64,
    inv_w: f64,
    u_w: f64,
    v_w: f64,
    depth: f64,
}

struct WallCam<'a> {
    actor_depth: &'a [Fixed],
    cx: f64,
    cy: f64,
    cz: f64,
    syaw: f64,
    cyaw: f64,
    sp: f64,
    cp: f64,
    sc: f64,
    persp: f64,
    focal: f64,
    near_depth: f64,
    half_w: f64,
    half_h: f64,
    fw: usize,
    fh: usize,
}

impl WallCam<'_> {
    fn from_cam(cam: Camera, fw: usize, fh: usize) -> Option<Self> {
        let sc = f64::from(cam.scale.to_f32());
        if sc <= 1e-4 || fw == 0 || fh == 0 {
            return None;
        }
        let (persp, focal) = match cam.focal_distance {
            Some(distance) if distance.is_positive() => {
                let f = f64::from(distance.to_f32());
                (1.0 / f, f)
            }
            _ => (0.0, 0.0),
        };
        let near_depth = if persp > 0.0 {
            (0.14 - 1.0) / persp
        } else {
            -1.0e9
        };
        Some(Self {
            actor_depth: &[],
            cx: f64::from(cam.center[0].to_f32()),
            cy: f64::from(cam.center[1].to_f32()),
            cz: f64::from(cam.center[2].to_f32()),
            syaw: f64::from(Fixed::sin_deg(cam.yaw_deg).to_f32()),
            cyaw: f64::from(Fixed::cos_deg(cam.yaw_deg).to_f32()),
            sp: f64::from(Fixed::sin_deg(cam.pitch_deg).to_f32()),
            cp: f64::from(Fixed::cos_deg(cam.pitch_deg).to_f32()),
            sc,
            persp,
            focal,
            near_depth,
            half_w: fw as f64 * 0.5,
            half_h: fh as f64 * 0.5,
            fw,
            fh,
        })
    }

    #[inline]
    fn to_cam_vert(&self, world: [f64; 3], u: f64, v: f64) -> CamUvVert {
        let dx = world[0] - self.cx;
        let dy = world[1] - self.cy;
        let dz = world[2] - self.cz;
        let rx = dx * self.cyaw - dz * self.syaw;
        let fwd = dx * self.syaw + dz * self.cyaw;
        let cy = dy * self.cp + fwd * self.sp;
        let depth = fwd * self.cp - dy * self.sp;
        CamUvVert {
            cx: rx,
            cy,
            depth,
            u,
            v,
        }
    }

    #[inline]
    fn project(&self, v: CamUvVert) -> ScreenUvVert {
        let denom = (1.0 + v.depth * self.persp).max(0.12);
        let inv_w = 1.0 / denom;
        let x = self.half_w + v.cx * self.sc * inv_w;
        let y = self.half_h - v.cy * self.sc * inv_w;
        ScreenUvVert {
            x,
            y,
            inv_w,
            u_w: v.u * inv_w,
            v_w: v.v * inv_w,
            depth: v.depth,
        }
    }
}

/// Per-floor atmospheric distance fog color harmonized with each Tower biome.
pub(super) fn tower_biome_fog(floor: u8) -> (i32, i32, i32) {
    match floor {
        1 => (12, 16, 30), // 1F Code Cubicles: deep slate-indigo
        2 => (10, 22, 26), // 2F Ops & Pantry: cool server-room teal
        3 => (18, 12, 32), // 3F AI Lab: neural violet haze
        4 => (24, 18, 14), // 4F Exec Suite: warm mahogany-amber
        5 => (26, 12, 18), // 5F Nasdaq: crimson-gold trading floor
        6 => (22, 8, 30),  // 404 Void: glitch magenta
        _ => (8, 22, 16),  // B2 Core DB: obsidian emerald
    }
}

/// Vertical wall shading LUT (0 = top cornice, 31 = floor baseboard contact):
/// adds crisp sunlit parapet cornice rim (+14%) and deep floor-contact base AO (-35%)
/// at zero extra multiply cost inside `rasterize_uv_tri`.
const WALL_VERT_SHADE: [i32; 32] = [
    292, 280, 268, 260, 256, 256, 256, 256, 256, 256, 256, 256, 256, 256, 256, 256, 256, 256, 256,
    256, 256, 254, 250, 246, 240, 234, 224, 214, 202, 190, 178, 166,
];

#[allow(clippy::too_many_arguments)]
fn rasterize_uv_tri(
    buf: &mut [u8],
    mut depth_out: Option<&mut [Fixed]>,
    cam: &WallCam<'_>,
    v0: ScreenUvVert,
    v1: ScreenUvVert,
    v2: ScreenUvVert,
    tex: &Tile,
    shade_256: i32,
    alpha_scale_256: i32,
    fog_rgb: (i32, i32, i32),
    wall_vert_ao: bool,
    dirty_y0: &mut usize,
    dirty_y1: &mut usize,
) {
    let (fw, fh) = (cam.fw, cam.fh);
    let min_x = v0.x.min(v1.x).min(v2.x).floor().max(0.0) as i32;
    let max_x = v0.x.max(v1.x).max(v2.x).ceil().min((fw as i32 - 1) as f64) as i32;
    let min_y = v0.y.min(v1.y).min(v2.y).floor().max(0.0) as i32;
    let max_y = v0.y.max(v1.y).max(v2.y).ceil().min((fh as i32 - 1) as f64) as i32;
    if min_x > max_x || min_y > max_y {
        return;
    }
    let area = (v1.x - v0.x) * (v2.y - v0.y) - (v2.x - v0.x) * (v1.y - v0.y);
    if area.abs() < 1e-4 {
        return;
    }
    let inv_area = 1.0 / area;

    // Average depth fog per triangle (keeps pixel loop blazing fast!).
    let avg_depth = (v0.depth + v1.depth + v2.depth) * (1.0 / 3.0);
    let fog = if avg_depth > 420.0 {
        (((avg_depth - 420.0) / 960.0).clamp(0.0, 0.56) * 256.0) as i32
    } else {
        0
    };
    let inv_fog = 256 - fog;
    let (fog_r, fog_g, fog_b) = fog_rgb;

    // Edge equation partial derivatives for O(1) incremental barycentric stepping.
    let e0_dx = v1.y - v2.y;
    let e0_dy = v2.x - v1.x;
    let e1_dx = v2.y - v0.y;
    let e1_dy = v0.x - v2.x;
    let e2_dx = v0.y - v1.y;
    let e2_dy = v1.x - v0.x;
    let sign = if area > 0.0 { 1.0 } else { -1.0 };

    let px0 = min_x as f64 + 0.5;
    let py0 = min_y as f64 + 0.5;
    let mut w0_row = ((px0 - v1.x) * e0_dx + (py0 - v1.y) * e0_dy) * sign;
    let mut w1_row = ((px0 - v2.x) * e1_dx + (py0 - v2.y) * e1_dy) * sign;
    let mut w2_row = ((px0 - v0.x) * e2_dx + (py0 - v0.y) * e2_dy) * sign;
    let s_e0_dx = e0_dx * sign;
    let s_e1_dx = e1_dx * sign;
    let s_e2_dx = e2_dx * sign;
    let s_e0_dy = e0_dy * sign;
    let s_e1_dy = e1_dy * sign;
    let s_e2_dy = e2_dy * sign;
    let abs_inv_area = inv_area.abs();
    // Differentiate (u/w, v/w, 1/w) once per triangle. The quotient
    // rule below keeps adjacent triangles on a wall at the same LOD.
    let gradient = |a: f64, b: f64, c: f64| {
        [
            (a * s_e0_dx + b * s_e1_dx + c * s_e2_dx) * abs_inv_area,
            (a * s_e0_dy + b * s_e1_dy + c * s_e2_dy) * abs_inv_area,
        ]
    };
    let gi = gradient(v0.inv_w, v1.inv_w, v2.inv_w);
    let gu = gradient(v0.u_w, v1.u_w, v2.u_w);
    let gv = gradient(v0.v_w, v1.v_w, v2.v_w);

    if (min_y as usize) < *dirty_y0 {
        *dirty_y0 = min_y as usize;
    }
    if (max_y as usize + 1) > *dirty_y1 {
        *dirty_y1 = max_y as usize + 1;
    }

    for py in min_y..=max_y {
        let mut w0 = w0_row;
        let mut w1 = w1_row;
        let mut w2 = w2_row;
        let row_off = py as usize * fw * 4;
        for px in min_x..=max_x {
            if w0 >= 0.0 && w1 >= 0.0 && w2 >= 0.0 {
                let b0 = w0 * abs_inv_area;
                let b1 = w1 * abs_inv_area;
                let b2 = w2 * abs_inv_area;
                let iw = b0 * v0.inv_w + b1 * v1.inv_w + b2 * v2.inv_w;
                // The reciprocal projection denominator interpolates linearly.
                // Reject wall fragments behind a voxel before sampling the texture.
                let covered = cam
                    .actor_depth
                    .get(row_off / 4 + px as usize)
                    .is_some_and(|&z| {
                        z != Fixed::MAX && iw * (1.0 + f64::from(z.to_f32()) * cam.persp) < 1.0
                    });
                if iw > 1e-6 && !covered {
                    let w = 1.0 / iw;
                    let u = (b0 * v0.u_w + b1 * v1.u_w + b2 * v2.u_w) * w;
                    let v = (b0 * v0.v_w + b1 * v1.v_w + b2 * v2.v_w) * w;
                    let span = |i: usize| (gu[i] - u * gi[i]).abs().max((gv[i] - v * gi[i]).abs());
                    let filter = Filter::new(32, span(0).max(span(1)) * w * 32.);
                    let uv = |t: f64| (t * 65536.).floor() as i64 as usize & 65535;
                    let ty = uv(v) >> 11;
                    let rgba = filter.sample(tex, uv(u), uv(v));
                    let ta = (i32::from(rgba[3]) * alpha_scale_256) >> 8;
                    if ta > 0 {
                        let eff_shade = if wall_vert_ao {
                            (shade_256 * WALL_VERT_SHADE[ty]) >> 8
                        } else {
                            shade_256
                        };
                        let sr = ((i32::from(rgba[0]) * eff_shade) >> 8).min(255);
                        let sg = ((i32::from(rgba[1]) * eff_shade) >> 8).min(255);
                        let sb = ((i32::from(rgba[2]) * eff_shade) >> 8).min(255);
                        let fr = ((sr * inv_fog + fog_r * fog) >> 8) as u8;
                        let fg = ((sg * inv_fog + fog_g * fog) >> 8) as u8;
                        let fb = ((sb * inv_fog + fog_b * fog) >> 8) as u8;
                        let di = row_off + px as usize * 4;
                        if ta >= 250 {
                            buf[di] = fr;
                            buf[di + 1] = fg;
                            buf[di + 2] = fb;
                            buf[di + 3] = 255;
                            if let Some(d_out) = depth_out.as_deref_mut()
                                && cam.focal > 0.0
                            {
                                let z_idx = row_off / 4 + px as usize;
                                let wz = Fixed::from_f32(((w - 1.0) * cam.focal) as f32);
                                if wz < d_out[z_idx] {
                                    d_out[z_idx] = wz;
                                }
                            }
                        } else {
                            let inv_a = 255 - ta;
                            let da = i32::from(buf[di + 3]);
                            if da == 0 {
                                buf[di] = fr;
                                buf[di + 1] = fg;
                                buf[di + 2] = fb;
                                buf[di + 3] = ta as u8;
                            } else {
                                buf[di] =
                                    ((i32::from(fr) * ta + i32::from(buf[di]) * inv_a) / 255) as u8;
                                buf[di + 1] = ((i32::from(fg) * ta
                                    + i32::from(buf[di + 1]) * inv_a)
                                    / 255) as u8;
                                buf[di + 2] = ((i32::from(fb) * ta
                                    + i32::from(buf[di + 2]) * inv_a)
                                    / 255) as u8;
                                buf[di + 3] = (ta + (da * inv_a) / 255).min(255) as u8;
                            }
                        }
                    }
                }
            }
            w0 += s_e0_dx;
            w1 += s_e1_dx;
            w2 += s_e2_dx;
        }
        w0_row += s_e0_dy;
        w1_row += s_e1_dy;
        w2_row += s_e2_dy;
    }
}

#[allow(clippy::too_many_arguments)]
fn emit_textured_world_quad(
    buf: &mut [u8],
    mut depth_out: Option<&mut [Fixed]>,
    wcam: &WallCam<'_>,
    world: [[f64; 3]; 4],
    uvs: [[f64; 2]; 4],
    tex: &Tile,
    shade_256: i32,
    alpha_scale_256: i32,
    fog_rgb: (i32, i32, i32),
    wall_vert_ao: bool,
    dirty_y0: &mut usize,
    dirty_y1: &mut usize,
) {
    let raw = [
        wcam.to_cam_vert(world[0], uvs[0][0], uvs[0][1]),
        wcam.to_cam_vert(world[1], uvs[1][0], uvs[1][1]),
        wcam.to_cam_vert(world[2], uvs[2][0], uvs[2][1]),
        wcam.to_cam_vert(world[3], uvs[3][0], uvs[3][1]),
    ];
    // Quick far-distance & behind-camera reject.
    if raw
        .iter()
        .all(|v| v.depth < wcam.near_depth || v.depth > 1600.0)
    {
        return;
    }
    // Near-plane clip against `depth >= wcam.near_depth` (at most 5 output verts).
    let mut clipped = [raw[0]; 6];
    let mut n = 0usize;
    let mut prev = raw[3];
    let mut prev_in = prev.depth >= wcam.near_depth;
    for &cur in &raw {
        let cur_in = cur.depth >= wcam.near_depth;
        if cur_in != prev_in {
            let denom = cur.depth - prev.depth;
            let t = if denom.abs() > 1e-6 {
                ((wcam.near_depth - prev.depth) / denom).clamp(0.0, 1.0)
            } else {
                0.0
            };
            clipped[n] = CamUvVert {
                cx: prev.cx + (cur.cx - prev.cx) * t,
                cy: prev.cy + (cur.cy - prev.cy) * t,
                depth: wcam.near_depth,
                u: prev.u + (cur.u - prev.u) * t,
                v: prev.v + (cur.v - prev.v) * t,
            };
            n += 1;
        }
        if cur_in {
            clipped[n] = cur;
            n += 1;
        }
        prev = cur;
        prev_in = cur_in;
    }
    if n < 3 {
        return;
    }
    let mut screen = [ScreenUvVert {
        x: 0.0,
        y: 0.0,
        inv_w: 1.0,
        u_w: 0.0,
        v_w: 0.0,
        depth: 0.0,
    }; 6];
    for i in 0..n {
        screen[i] = wcam.project(clipped[i]);
    }
    for i in 1..(n - 1) {
        rasterize_uv_tri(
            buf,
            depth_out.as_deref_mut(),
            wcam,
            screen[0],
            screen[i],
            screen[i + 1],
            tex,
            shade_256,
            alpha_scale_256,
            fog_rgb,
            wall_vert_ao,
            dirty_y0,
            dirty_y1,
        );
    }
}

/// The perspective tower already drew its actors in the wall pass. Other
/// views use the same colour/depth storage, with no second viewport.
pub(super) fn paint_actors(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    cast: &mut ActorPass<'_>,
) {
    let (origin, sx, sy, pixels) = placement(view);
    let [w, h] = pixels;
    if w == 0 || h == 0 {
        return;
    }
    with_scene_canvas(w.into(), h.into(), |tile| {
        tile.color.bytes.fill(0);
        tile.depth.fill(Fixed::MAX);
        cast.draw(tile);
        let Ok(tex) = Texture::from_ref(tile.color.bytes, w, h, ColorFormat::RGBA8888) else {
            return false;
        };
        let dst = Rect::new(origin.x, origin.y, Fixed::from(w) * sx, Fixed::from(h) * sy);
        p.blit(dst, &tex);
        if cam.focal_distance.is_some() {
            p.write_scene_depth(dst, tile.depth, usize::from(w), usize::from(h));
        }
        true
    });
}

fn with_scene_canvas(
    fw: usize,
    fh: usize,
    draw: impl FnOnce(&mut SceneCanvas<'_, '_>) -> bool,
) -> bool {
    SCENE_FRAME.with(|cell| {
        let mut frame = cell.borrow_mut();
        if frame
            .as_ref()
            .is_none_or(|(f, _)| (f.width, f.height) != (fw, fh))
        {
            let (Ok(output), Ok(depth)) = (VoxelFrame::new(fw, fh), Workspace::new(fw, fh)) else {
                return false;
            };
            *frame = Some((output, depth));
        }
        let (output, work) = frame.as_mut().unwrap();
        work.with_canvas(output, draw)
    })
}

/// Rasterize all visible 3D Tower walls (`WallSolid`, `WallCracked`, `WallGlass`,
/// `DoorVault` & `DoorLaser`) using perspective-correct `tower_walls.mirx`
/// textures over the sampled actors, then submit the combined frame once.
#[allow(clippy::too_many_arguments)]
pub(super) fn rasterize_tower_walls_3d(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    tower: &crate::sim::TowerState,
    hero: [Fixed; 3],
    cast: &mut ActorPass<'_>,
    r_order: &[usize],
    c_order: &[usize],
    eye_x: Fixed,
    eye_z: Fixed,
    wall_h: Fixed,
    clock_ms: u64,
) -> bool {
    use crate::sim::{TOWER_COLS, TOWER_ROWS, TOWER_TILE, TileKind};
    let (origin, sx, sy, pixels) = placement(view);
    let fw = usize::from(pixels[0]);
    let fh = usize::from(pixels[1]);

    let ex = f64::from(eye_x.to_f32());
    let ez = f64::from(eye_z.to_f32());
    let wh = f64::from(wall_h.to_f32());
    let kit = structures::kit(tower.floor);
    let floor_panel = usize::from(tower.floor.saturating_sub(1)).min(6);
    let fog_rgb = tower_biome_fog(tower.floor);
    let pulse = ((clock_ms / 18) % 60) as i32;
    let gate_alpha = (180 + (30 - (pulse - 30).abs()) * 2).clamp(160, 255);
    const UV_QUAD: [[f64; 2]; 4] = [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]];
    const UV_ROOF: [[f64; 2]; 4] = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];

    with_scene_canvas(fw, fh, |tile| {
        let Some(mut wcam) = WallCam::from_cam(cam, fw, fh) else {
            return false;
        };
        tile.color.bytes.fill(0);
        tile.depth.fill(Fixed::MAX);
        let section = section::Section::new(&wcam, tower, hero);
        if cam.focal_distance.is_some() {
            cast.draw(tile);
            if section.clip(&wcam, tile) {
                cast.draw_hero(tile);
            }
            wcam.actor_depth = tile.depth;
        }
        let buf = &mut *tile.color.bytes;
        let mut y0 = 0;
        let mut y1 = fh;
        let record_depth = cam.focal_distance.is_some();
        WALL_DEPTH.with(|dcell| {
            let mut depth_buf = dcell.borrow_mut();
            if record_depth {
                if depth_buf.len() != fw * fh {
                    depth_buf.resize(fw * fh, Fixed::MAX);
                }
                depth_buf.copy_from_slice(tile.depth);
            }
            let rendered = crate::materials::wall_mips(|walls| {
                let mut wall_z = if record_depth {
                    Some(depth_buf.as_mut_slice())
                } else {
                    None
                };
                for &r in r_order {
                    let wz0 = (r as i32 * TOWER_TILE) as f64;
                    let wz1 = ((r as i32 + 1) * TOWER_TILE) as f64;
                    for &c in c_order {
                        let tk = tower.tile(c, r);
                        if matches!(tk, TileKind::Void | TileKind::Floor | TileKind::DoorOpen) {
                            continue;
                        }
                        let brightness = i32::from(tower.exposure(c, r).light());
                        if brightness == 0 {
                            continue;
                        }
                        let shade = |value: i32| (value * (brightness + 1)) >> 8;
                        let fog_rgb = (shade(fog_rgb.0), shade(fog_rgb.1), shade(fog_rgb.2));
                        let wx0 = (c as i32 * TOWER_TILE) as f64;
                        let wx1 = ((c as i32 + 1) * TOWER_TILE) as f64;
                        match tk {
                            TileKind::WallSolid
                            | TileKind::WallCracked
                            | TileKind::Bulkhead
                            | TileKind::Pillar
                            | TileKind::ArmoredGlass => {
                                let (tex, roof_tex) = match tk {
                                    TileKind::Pillar => (&kit.pier.mip, &kit.cap.mip),
                                    TileKind::Bulkhead => (&kit.brace.mip, &kit.cap.mip),
                                    TileKind::ArmoredGlass => (&kit.glass.mip, &kit.window.mip),
                                    TileKind::WallCracked => (
                                        &walls[crate::materials::WALL_CRACKED],
                                        &walls[crate::materials::WALL_ROOF],
                                    ),
                                    _ => (&walls[floor_panel], &walls[crate::materials::WALL_ROOF]),
                                };
                                let height = |col, row| {
                                    if tower.exposure(col, row) == crate::sim::Exposure::Hidden {
                                        0.0
                                    } else {
                                        section.height(
                                            col,
                                            row,
                                            tower.tile(col, row).opaque_height(),
                                        )
                                    }
                                };
                                let wh = if tk == TileKind::ArmoredGlass {
                                    62.
                                } else {
                                    height(c, r)
                                };
                                let is_solid = |col, row| height(col, row) >= wh;
                                let south_open = r == 0 || !is_solid(c, r - 1);
                                let north_open = r + 1 >= TOWER_ROWS || !is_solid(c, r + 1);
                                let west_open = c == 0 || !is_solid(c - 1, r);
                                let east_open = c + 1 >= TOWER_COLS || !is_solid(c + 1, r);

                                let decal_for = |face: u8| {
                                    if tk == TileKind::WallSolid {
                                        murals::tower_wall_decal(tower, c, r, face)
                                    } else if tk == TileKind::Pillar {
                                        murals::tower_pillar_decal(tower, c, r, face)
                                    } else {
                                        None
                                    }
                                };

                                if south_open && ez < wz0 {
                                    let quad = [
                                        [wx0, 0.0, wz0],
                                        [wx1, 0.0, wz0],
                                        [wx1, wh, wz0],
                                        [wx0, wh, wz0],
                                    ];
                                    emit_textured_world_quad(
                                        buf,
                                        wall_z.as_deref_mut(),
                                        &wcam,
                                        quad,
                                        UV_QUAD,
                                        tex,
                                        shade(256),
                                        256,
                                        fog_rgb,
                                        true,
                                        &mut y0,
                                        &mut y1,
                                    );
                                    if let Some(decal) = decal_for(0) {
                                        emit_textured_world_quad(
                                            buf,
                                            None,
                                            &wcam,
                                            quad,
                                            UV_QUAD,
                                            &decal.mip,
                                            shade(256),
                                            256,
                                            fog_rgb,
                                            true,
                                            &mut y0,
                                            &mut y1,
                                        );
                                    }
                                }
                                if north_open && ez > wz1 {
                                    let quad = [
                                        [wx1, 0.0, wz1],
                                        [wx0, 0.0, wz1],
                                        [wx0, wh, wz1],
                                        [wx1, wh, wz1],
                                    ];
                                    emit_textured_world_quad(
                                        buf,
                                        wall_z.as_deref_mut(),
                                        &wcam,
                                        quad,
                                        UV_QUAD,
                                        tex,
                                        shade(226),
                                        256,
                                        fog_rgb,
                                        true,
                                        &mut y0,
                                        &mut y1,
                                    );
                                    if let Some(decal) = decal_for(1) {
                                        emit_textured_world_quad(
                                            buf,
                                            None,
                                            &wcam,
                                            quad,
                                            UV_QUAD,
                                            &decal.mip,
                                            shade(226),
                                            256,
                                            fog_rgb,
                                            true,
                                            &mut y0,
                                            &mut y1,
                                        );
                                    }
                                }
                                if west_open && ex < wx0 {
                                    let quad = [
                                        [wx0, 0.0, wz1],
                                        [wx0, 0.0, wz0],
                                        [wx0, wh, wz0],
                                        [wx0, wh, wz1],
                                    ];
                                    emit_textured_world_quad(
                                        buf,
                                        wall_z.as_deref_mut(),
                                        &wcam,
                                        quad,
                                        UV_QUAD,
                                        tex,
                                        shade(272),
                                        256,
                                        fog_rgb,
                                        true,
                                        &mut y0,
                                        &mut y1,
                                    );
                                    if let Some(decal) = decal_for(2) {
                                        emit_textured_world_quad(
                                            buf,
                                            None,
                                            &wcam,
                                            quad,
                                            UV_QUAD,
                                            &decal.mip,
                                            shade(272),
                                            256,
                                            fog_rgb,
                                            true,
                                            &mut y0,
                                            &mut y1,
                                        );
                                    }
                                }
                                if east_open && ex > wx1 {
                                    let quad = [
                                        [wx1, 0.0, wz0],
                                        [wx1, 0.0, wz1],
                                        [wx1, wh, wz1],
                                        [wx1, wh, wz0],
                                    ];
                                    emit_textured_world_quad(
                                        buf,
                                        wall_z.as_deref_mut(),
                                        &wcam,
                                        quad,
                                        UV_QUAD,
                                        tex,
                                        shade(206),
                                        256,
                                        fog_rgb,
                                        true,
                                        &mut y0,
                                        &mut y1,
                                    );
                                    if let Some(decal) = decal_for(3) {
                                        emit_textured_world_quad(
                                            buf,
                                            None,
                                            &wcam,
                                            quad,
                                            UV_QUAD,
                                            &decal.mip,
                                            shade(206),
                                            256,
                                            fog_rgb,
                                            true,
                                            &mut y0,
                                            &mut y1,
                                        );
                                    }
                                }
                                // Riveted industrial steel roof deck cap (slightly brighter on exposed parapet corners).
                                let exposed_edges = i32::from(south_open)
                                    + i32::from(north_open)
                                    + i32::from(west_open)
                                    + i32::from(east_open);
                                let roof_shade = 236 + exposed_edges * 7;
                                emit_textured_world_quad(
                                    buf,
                                    wall_z.as_deref_mut(),
                                    &wcam,
                                    [
                                        [wx0, wh, wz0],
                                        [wx1, wh, wz0],
                                        [wx1, wh, wz1],
                                        [wx0, wh, wz1],
                                    ],
                                    UV_ROOF,
                                    roof_tex,
                                    shade(roof_shade),
                                    256,
                                    fog_rgb,
                                    false,
                                    &mut y0,
                                    &mut y1,
                                );
                            }
                            TileKind::WallGlass => {
                                let tex = &walls[crate::materials::WALL_GLASS];
                                let zm = (wz0 + wz1) * 0.5;
                                let xm = (wx0 + wx1) * 0.5;
                                let horiz = (c > 0 && !tower.tile(c - 1, r).walkable())
                                    || (c + 1 < TOWER_COLS && !tower.tile(c + 1, r).walkable());
                                let quad = if horiz {
                                    [[wx0, 0.0, zm], [wx1, 0.0, zm], [wx1, wh, zm], [wx0, wh, zm]]
                                } else {
                                    [[xm, 0.0, wz0], [xm, 0.0, wz1], [xm, wh, wz1], [xm, wh, wz0]]
                                };
                                emit_textured_world_quad(
                                    buf,
                                    None,
                                    &wcam,
                                    quad,
                                    UV_QUAD,
                                    tex,
                                    shade(256),
                                    220,
                                    fog_rgb,
                                    false,
                                    &mut y0,
                                    &mut y1,
                                );
                            }
                            TileKind::DoorVault | TileKind::DoorLaser => {
                                let tex = &walls[crate::materials::WALL_VAULT_GATE];
                                let zm = (wz0 + wz1) * 0.5;
                                let xm = (wx0 + wx1) * 0.5;
                                let horiz = tower.horizontal_gate(c, r);
                                let quad = if horiz {
                                    [[wx0, 0.0, zm], [wx1, 0.0, zm], [wx1, wh, zm], [wx0, wh, zm]]
                                } else {
                                    [[xm, 0.0, wz0], [xm, 0.0, wz1], [xm, wh, wz1], [xm, wh, wz0]]
                                };
                                emit_textured_world_quad(
                                    buf,
                                    None,
                                    &wcam,
                                    quad,
                                    UV_QUAD,
                                    tex,
                                    shade(if tk == TileKind::DoorVault { 256 } else { 220 }),
                                    gate_alpha,
                                    fog_rgb,
                                    false,
                                    &mut y0,
                                    &mut y1,
                                );
                            }
                            _ => {}
                        }
                    }
                }
            });
            if rendered.is_none() {
                return false;
            }
            let Ok(tex) = Texture::from_ref(buf, pixels[0], pixels[1], ColorFormat::RGBA8888)
            else {
                return false;
            };
            let dst = Rect::new(
                origin.x,
                origin.y,
                Fixed::from(pixels[0]) * sx,
                Fixed::from(pixels[1]) * sy,
            );
            p.blit(dst, &tex);
            if record_depth {
                p.write_scene_depth(dst, &depth_buf, fw, fh);
            }
            // A small hollow chevron gives the player their bearings. Never
            // repaint the covered body, weapons or another actor over the wall.
            if let Some(sight) = p.sight
                && cam.focal_distance.is_some()
                && let Some(mid) = cast.hero_midpoint()
                && section.covers_hero(&wcam, sight, mid)
                && let Some(at) = super::camera::project(cam, view, mid)
            {
                let f = Fixed::from_int;
                for (ink, w) in [(Color::rgb(9, 22, 41), 6), (Color::rgb(87, 255, 214), 2)] {
                    for sign in [-1, 1] {
                        p.line(
                            Point::new(at.x + f(8 * sign), at.y - f(10)),
                            Point::new(at.x, at.y - f(3)),
                            ink,
                            f(w),
                        );
                    }
                }
                p.fill(
                    Rect::new(at.x - f(2), at.y + f(2), f(4), f(4)),
                    Color::rgb(87, 255, 214),
                    Fixed::ZERO,
                );
            }
            true
        })
    })
}

/// Rasterize Classic Arena 3D perimeter stone brick masonry walls using
/// `WALL_CLASSIC_BRICK` overlaid with organic multi-size Meme wall murals.
#[allow(clippy::too_many_arguments)]
fn rasterize_classic_walls_3d(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    height: Fixed,
    aw: Fixed,
    ah: Fixed,
    wave: u32,
) -> bool {
    let Some(distance) = cam.focal_distance else {
        return true;
    };
    if height < Fixed::ONE {
        return true;
    }
    let (origin, sx, sy, pixels) = placement(view);
    let fw = usize::from(pixels[0]);
    let fh = usize::from(pixels[1]);
    let Some(wcam) = WallCam::from_cam(cam, fw, fh) else {
        return false;
    };
    let reach = f64::from((distance * Fixed::cos_deg(cam.pitch_deg)).to_f32());
    let eye_x = wcam.cx - wcam.syaw * reach;
    let eye_z = wcam.cz - wcam.cyaw * reach;
    let wh = f64::from(height.to_f32());
    let w = f64::from(aw.to_f32());
    let h = f64::from(ah.to_f32());
    let seg = f64::from(TILE);
    let x_bays = (aw.to_int() / TILE).max(1) as usize;
    let z_bays = (ah.to_int() / TILE).max(1) as usize;

    crate::materials::wall_mips(|walls| {
        let brick = &walls[crate::materials::WALL_CLASSIC_BRICK];
        WALL_BUF.with(|cell| {
            let mut buf = cell.borrow_mut();
            let needed = fw * fh * 4;
            if buf.len() != needed {
                buf.resize(needed, 0);
            } else {
                buf.fill(0);
            }
            let mut y0 = fh;
            let mut y1 = 0usize;
            const UV_BAY: [[f64; 2]; 4] = [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]];

            let th_void = theme().void;
            let fog_rgb = (
                i32::from(th_void.r),
                i32::from(th_void.g),
                i32::from(th_void.b),
            );
            for col in 0..x_bays {
                let x = col as f64 * seg;
                let x2 = (x + seg).min(w);
                if eye_z > 0.0 {
                    // South perimeter wall (viewed looking -Z: left-to-right is x2 -> x)
                    let quad = [[x2, 0.0, 0.0], [x, 0.0, 0.0], [x, wh, 0.0], [x2, wh, 0.0]];
                    emit_textured_world_quad(
                        &mut buf, None, &wcam, quad, UV_BAY, brick, 220, 256, fog_rgb, true,
                        &mut y0, &mut y1,
                    );
                    if let Some(decal) =
                        murals::classic_wall_decal(wave, 1, x_bays, x_bays - 1 - col)
                    {
                        emit_textured_world_quad(
                            &mut buf, None, &wcam, quad, UV_BAY, &decal.mip, 220, 256, fog_rgb,
                            true, &mut y0, &mut y1,
                        );
                    }
                }
                if eye_z < h {
                    // North perimeter wall (viewed looking +Z: left-to-right is x -> x2)
                    let quad = [[x, 0.0, h], [x2, 0.0, h], [x2, wh, h], [x, wh, h]];
                    emit_textured_world_quad(
                        &mut buf, None, &wcam, quad, UV_BAY, brick, 244, 256, fog_rgb, true,
                        &mut y0, &mut y1,
                    );
                    if let Some(decal) = murals::classic_wall_decal(wave, 0, x_bays, col) {
                        emit_textured_world_quad(
                            &mut buf, None, &wcam, quad, UV_BAY, &decal.mip, 244, 256, fog_rgb,
                            true, &mut y0, &mut y1,
                        );
                    }
                }
            }
            for row in 0..z_bays {
                let z = row as f64 * seg;
                let z2 = (z + seg).min(h);
                if eye_x > 0.0 {
                    // West perimeter wall (viewed looking -X: left-to-right is z -> z2)
                    let quad = [[0.0, 0.0, z], [0.0, 0.0, z2], [0.0, wh, z2], [0.0, wh, z]];
                    emit_textured_world_quad(
                        &mut buf, None, &wcam, quad, UV_BAY, brick, 256, 256, fog_rgb, true,
                        &mut y0, &mut y1,
                    );
                    if let Some(decal) = murals::classic_wall_decal(wave, 2, z_bays, row) {
                        emit_textured_world_quad(
                            &mut buf, None, &wcam, quad, UV_BAY, &decal.mip, 256, 256, fog_rgb,
                            true, &mut y0, &mut y1,
                        );
                    }
                }
                if eye_x < w {
                    // East perimeter wall (viewed looking +X: left-to-right is z2 -> z)
                    let quad = [[w, 0.0, z2], [w, 0.0, z], [w, wh, z], [w, wh, z2]];
                    emit_textured_world_quad(
                        &mut buf, None, &wcam, quad, UV_BAY, brick, 206, 256, fog_rgb, true,
                        &mut y0, &mut y1,
                    );
                    if let Some(decal) =
                        murals::classic_wall_decal(wave, 3, z_bays, z_bays - 1 - row)
                    {
                        emit_textured_world_quad(
                            &mut buf, None, &wcam, quad, UV_BAY, &decal.mip, 206, 256, fog_rgb,
                            true, &mut y0, &mut y1,
                        );
                    }
                }
            }
            if y0 < y1 {
                let slice = &buf[y0 * fw * 4..y1 * fw * 4];
                if let Ok(tex) =
                    Texture::from_ref(slice, fw as u16, (y1 - y0) as u16, ColorFormat::RGBA8888)
                {
                    let dst = Rect::new(
                        origin.x,
                        origin.y + Fixed::from_int(y0 as i32) * sy,
                        Fixed::from_int(fw as i32) * sx,
                        Fixed::from_int((y1 - y0) as i32) * sy,
                    );
                    p.blit(dst, &tex);
                }
            }
            true
        })
    })
    .unwrap_or(false)
}

/// A projected polygon in widget pixels.
#[derive(Clone, Copy)]
struct Poly {
    pts: [Point; MAX_CORNERS],
    n: usize,
}

impl Poly {
    fn empty() -> Self {
        Self {
            pts: [Point::new(Fixed::ZERO, Fixed::ZERO); MAX_CORNERS],
            n: 0,
        }
    }

    fn push(&mut self, pt: Point) {
        if self.n < MAX_CORNERS {
            self.pts[self.n] = pt;
            self.n += 1;
        }
    }

    fn bounds(&self) -> Rect {
        let (mut x0, mut y0) = (Fixed::MAX, Fixed::MAX);
        let (mut x1, mut y1) = (Fixed::MIN, Fixed::MIN);
        for pt in &self.pts[..self.n] {
            x0 = x0.min(pt.x);
            y0 = y0.min(pt.y);
            x1 = x1.max(pt.x);
            y1 = y1.max(pt.y);
        }
        Rect::new(x0, y0, x1 - x0, y1 - y0)
    }
}

/// Paint the floor for a camera that is not the plain top-down pose. `blend`
/// is the rig's third-person weight, which raises the walls as it climbs.
///
/// In Tower mode (`tower.is_some()`), void and solid-wall cells are skipped so
/// no purple arena grid bleeds past room walls and no separate void-mask quads
/// ever overlap or pop at the horizon.
#[allow(clippy::too_many_arguments)]
pub fn projected_floor(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    blend: Fixed,
    bounds: [Fixed; 2],
    map: Option<&crate::sim::TowerState>,
    zones: &[crate::sim::FloorZone],
    wave: u32,
    clock: u64,
    optics: Option<&crate::view::arena::optics::OpticsField>,
) {
    let tower = map.filter(|t| t.active);
    backdrop(p, cam, view, tower.map(|t| t.floor), clock);
    let aw = fixed(bounds[0]);
    let ah = fixed(bounds[1]);

    // Primary path: perspective-correct Mode-7 scanline casting of the actual
    // baked `.mirx` pixel-art floor textures (`tower_floors.mirx` 1F..6F or
    // `floor_tiles.mirx`) in ONE single aligned blit per frame (fast on both
    // desktop `SwRenderer` and `WebCanvas`, exact pixel lock to `StackViewport`).
    if rasterize_textured_floor(p, cam, view, aw, ah, map, zones, wave, clock, optics) {
        if tower.is_none() {
            let wall_h = Fixed::from_int(WALL_H) * blend.max(Fixed::ZERO);
            if !rasterize_classic_walls_3d(p, cam, view, wall_h, aw, ah, wave)
                && let Some(f) = Frame::new(p, cam, view)
            {
                walls(p, f, wall_h, aw, ah);
            }
        }
        return;
    }

    let Some(f) = Frame::new(p, cam, view) else {
        // Past 4K no quad is safe: the floor goes flat rather than wrong.
        let flat = if tower.is_some() {
            Color::rgb(10, 12, 22)
        } else {
            theme().flat
        };
        p.fill(view, flat, Fixed::ZERO);
        return;
    };
    let tile = Fixed::from_int(TILE);
    // Clip projected slab loop to the camera's local horizon so large Tower floors stay < 8ms/frame.
    let reach = Fixed::from_int(1120);
    let ix0 = ((cam.center[0] - reach).max(Fixed::ZERO).to_int() / TILE).max(0);
    let ix1 = (((cam.center[0] + reach).min(aw).to_int() + TILE - 1) / TILE)
        .min((aw.to_int() + TILE - 1) / TILE);
    let iz0 = ((cam.center[2] - reach).max(Fixed::ZERO).to_int() / TILE).max(0);
    let iz1 = (((cam.center[2] + reach).min(ah).to_int() + TILE - 1) / TILE)
        .min((ah.to_int() + TILE - 1) / TILE);

    if let Some(t) = tower {
        use crate::sim::TileKind;
        for ix in ix0..ix1 {
            let x = Fixed::from_int(ix * TILE);
            let x1 = (x + tile).min(aw);
            for iz in iz0..iz1 {
                if t.exposure(ix as usize, iz as usize) == crate::sim::Exposure::Hidden {
                    continue;
                }
                let tk = t.tile(ix as usize, iz as usize);
                if matches!(
                    tk,
                    TileKind::Void
                        | TileKind::WallSolid
                        | TileKind::WallCracked
                        | TileKind::Pillar
                        | TileKind::Bulkhead
                ) {
                    continue;
                }
                let z = Fixed::from_int(iz * TILE);
                let z1 = (z + tile).min(ah);
                tower_slab(p, f, t, ix, iz, x, x1, z, z1);
            }
        }
        return;
    }

    apron(p, f, aw, ah);
    for ix in ix0..ix1 {
        let x = Fixed::from_int(ix * TILE);
        let x1 = (x + tile).min(aw);
        for iz in iz0..iz1 {
            let z = Fixed::from_int(iz * TILE);
            let z1 = (z + tile).min(ah);
            slab(p, f, ix, iz, x, x1, z, z1);
        }
    }
    grid(p, f, aw, ah);
    walls(
        p,
        f,
        Fixed::from_int(WALL_H) * blend.max(Fixed::ZERO),
        aw,
        ah,
    );
}

/// Exact perspective-correct (and orthographic top-down) scanline floor caster:
/// maps every ground pixel `(y = 0)` of the `StackViewport` frame directly onto
/// the baked `.mirx` pixel-art tiles (`tower_floors.mirx` 1F..7F or tinted
/// `floor_tiles.mirx`), applies 4-sided wall-base AO, room mood tints, horizon
/// depth fog, and live `OpticsField` lighting/refraction/lensing/glitch passes,
/// then submits a single axis-aligned `p.blit`.
#[allow(clippy::too_many_arguments)]
pub(super) fn rasterize_textured_floor(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    aw: Fixed,
    ah: Fixed,
    map: Option<&crate::sim::TowerState>,
    zones: &[crate::sim::FloorZone],
    wave: u32,
    clock: u64,
    optics: Option<&crate::view::arena::optics::OpticsField>,
) -> bool {
    let (origin, sx, sy, pixels) = placement(view);
    let fw = usize::from(pixels[0]);
    let fh = usize::from(pixels[1]);
    if fw == 0 || fh == 0 {
        return false;
    }

    let cx = f64::from(cam.center[0].to_f32());
    let cy = f64::from(cam.center[1].to_f32());
    let cz = f64::from(cam.center[2].to_f32());
    let syaw = f64::from(Fixed::sin_deg(cam.yaw_deg).to_f32());
    let cyaw = f64::from(Fixed::cos_deg(cam.yaw_deg).to_f32());
    let sp = f64::from(Fixed::sin_deg(cam.pitch_deg).to_f32());
    let cp = f64::from(Fixed::cos_deg(cam.pitch_deg).to_f32());
    let sc = f64::from(cam.scale.to_f32());
    if sc <= 1e-4 {
        return false;
    }
    let persp = match cam.focal_distance {
        Some(distance) if distance.is_positive() => 1.0 / f64::from(distance.to_f32()),
        _ => 0.0,
    };
    let half_w = fw as f64 * 0.5;
    let half_h = fh as f64 * 0.5;
    let aw_i = aw.to_int();
    let ah_i = ah.to_int();
    // Horizontal footprint is denom / sc. Differentiating the horizon
    // intersection gives denom / a_den world units per vertical pixel.
    // Blend the two spans to preserve detail along the less compressed axis.
    let filter_row = |denom: f64, a_den: f64| {
        let side = crate::materials::FLOOR_TILE_SIZE;
        let wide = denom / sc;
        let deep = denom / a_den;
        let span = wide.max(0.75 * deep + 0.25 * wide);
        Filter::new(side, span * f64::from(side) / f64::from(TILE))
    };
    const FP_SCALE: f64 = 65536.0;
    let mut recess = structures::Recess::new(
        [cx, cy, cz],
        [cp * syaw, sp, cp * cyaw],
        persp,
        map.filter(|t| t.active).map_or(0, |t| t.floor),
    );

    if let Some(t) = map.filter(|t| t.active) {
        let fittings = structures::kit(t.floor);
        use crate::sim::{RoomKind, TOWER_CELLS, TOWER_COLS, TOWER_ROWS, TileKind};

        // Variant selection is independent of the seed, floor and camera.
        // Index this once-baked table instead of hashing every floor pixel.
        static VARIANTS: [u8; TOWER_CELLS] = {
            let mut variants = [0; TOWER_CELLS];
            let mut i = 0;
            while i < TOWER_CELLS {
                variants[i] =
                    (cell_hash((i % TOWER_COLS) as i32, (i / TOWER_COLS) as i32) & 3) as u8;
                i += 1;
            }
            variants
        };

        // Room tint, four AO neighbours, and whether the floor exists.
        const NO_FLOOR: u8 = 1 << 7;
        // The second plane is part of the terrain cache key. A stationary
        // camera still needs a fresh raster while light spreads through a room.
        // The last plane holds one small prefiltered room marking per cell.
        let sheets = inlays::sheets();
        let mut cell_meta = [0u8; TOWER_CELLS * 3];
        cell_meta[..TOWER_CELLS].fill(NO_FLOOR);
        for r in 0..TOWER_ROWS {
            for c in 0..TOWER_COLS {
                let idx = r * TOWER_COLS + c;
                let tk = t.tile(c, r);
                if matches!(
                    tk,
                    TileKind::Void
                        | TileKind::WallSolid
                        | TileKind::WallCracked
                        | TileKind::Pillar
                        | TileKind::Bulkhead
                ) {
                    continue;
                }
                let mut m = 0u8;
                if c > 0 && t.tile(c - 1, r).opaque_height() > 0 {
                    m |= 1 << 3;
                }
                if c + 1 < TOWER_COLS && t.tile(c + 1, r).opaque_height() > 0 {
                    m |= 1 << 4;
                }
                if r > 0 && t.tile(c, r - 1).opaque_height() > 0 {
                    m |= 1 << 5;
                }
                if r + 1 < TOWER_ROWS && t.tile(c, r + 1).opaque_height() > 0 {
                    m |= 1 << 6;
                }
                cell_meta[idx] = m;
            }
        }
        for rm in t.rooms.iter().take(usize::from(t.room_count)) {
            if !rm.active {
                continue;
            }
            let plan = inlays::Plan::new(t, *rm);
            let code = match rm.kind {
                RoomKind::Atrium => 1u8,
                RoomKind::Vault => 2u8,
                RoomKind::CombatPantry | RoomKind::BreakLounge => 3u8,
                RoomKind::CombatMeeting | RoomKind::ServerRack => 4u8,
                RoomKind::CombatCubicles => 5u8,
                RoomKind::Secret => 6u8,
                RoomKind::BossHall | RoomKind::EliteTrial => 7u8,
            };
            let r_end = usize::from(rm.y0 + rm.h).min(TOWER_ROWS);
            let c_end = usize::from(rm.x0 + rm.w).min(TOWER_COLS);
            for r in usize::from(rm.y0)..r_end {
                for c in usize::from(rm.x0)..c_end {
                    let idx = r * TOWER_COLS + c;
                    let exposure = t.room_exposure(*rm, c, r);
                    cell_meta[TOWER_CELLS + idx] = exposure.light();
                    if exposure.light() != 0 && exposure != crate::sim::Exposure::Threshold {
                        cell_meta[TOWER_CELLS * 2 + idx] = plan.stamp_with_zones(t, zones, c, r);
                    }
                    // A dark threshold never tells you which room is beyond.
                    cell_meta[idx] = (cell_meta[idx] & !0x07)
                        | if exposure == crate::sim::Exposure::Threshold {
                            0
                        } else {
                            code
                        };
                }
            }
        }

        let glitch_tick = (clock / 180) as usize;
        let is_f6 = t.floor == 6;
        let is_b2 = t.floor == 7;
        let (fog_r, fog_g, fog_b) = tower_biome_fog(t.floor);
        let inv_tile = 1.0 / (TILE as f64);
        let cols_i = TOWER_COLS as i32;
        let rows_i = TOWER_ROWS as i32;
        return crate::materials::tower_mips(t.floor, |tiles| {
            let view = terrain::View {
                cam,
                pixels,
                material: terrain::Material::Tower {
                    floor: t.floor,
                    glitch: if is_f6 || is_b2 { glitch_tick } else { 0 },
                },
            };
            view.paint(
                p,
                (origin, sx, sy),
                Some((&t.tiles, &cell_meta)),
                optics,
                |buf| {
                    let mut y_min = fh;
                    let mut y_max = 0usize;

                    for py in 0..fh {
                        let dy_px = half_h - (py as f64 + 0.5);
                        let a_den = sc * sp - dy_px * cp * persp;
                        if a_den <= 1e-4 {
                            continue;
                        }
                        let b_num = dy_px * (1.0 + cy * sp * persp) + sc * cy * cp;
                        let forward = b_num / a_den;
                        let depth = forward * cp + cy * sp;
                        let denom = 1.0 + depth * persp;
                        if denom < 0.12 || depth > 2600.0 {
                            continue;
                        }
                        if py < y_min {
                            y_min = py;
                        }
                        y_max = py + 1;

                        let filter = filter_row(denom, a_den);
                        let step_r = denom / sc;
                        let right_0 = (0.5 - half_w) * step_r;
                        let wx_0 = cx + forward * syaw + right_0 * cyaw;
                        let wz_0 = cz + forward * cyaw - right_0 * syaw;
                        // Step directly in Q48.16 tile-space (`wx / 80`) to eliminate ALL
                        // 4 integer divisions per floor pixel!
                        let dtx = (step_r * cyaw * inv_tile * FP_SCALE) as i64;
                        let dtz = (-step_r * syaw * inv_tile * FP_SCALE) as i64;
                        let mut tx_fp = (wx_0 * inv_tile * FP_SCALE) as i64;
                        let mut tz_fp = (wz_0 * inv_tile * FP_SCALE) as i64;

                        // Per-floor atmospheric depth fog toward biome void (3D perspective only).
                        let fog = if persp > 0.0 && depth > 420.0 {
                            (((depth - 420.0) / 960.0).clamp(0.0, 0.56) * 256.0) as i32
                        } else {
                            0
                        };
                        let inv_fog = 256 - fog;

                        let row_out = &mut buf[py * fw * 4..(py + 1) * fw * 4];
                        for px in 0..fw {
                            let ix_i = (tx_fp >> 16) as i32;
                            let iz_i = (tz_fp >> 16) as i32;
                            let fx = (tx_fp & 0xFFFF) as usize;
                            let fz = (tz_fp & 0xFFFF) as usize;
                            tx_fp = tx_fp.wrapping_add(dtx);
                            tz_fp = tz_fp.wrapping_add(dtz);
                            let dst = &mut row_out[px * 4..px * 4 + 4];
                            if ix_i < 0 || iz_i < 0 || ix_i >= cols_i || iz_i >= rows_i {
                                dst.copy_from_slice(&[0, 0, 0, 0]);
                                continue;
                            }
                            let ix = ix_i as usize;
                            let iz = iz_i as usize;
                            let cell_idx = iz * TOWER_COLS + ix;
                            let meta = cell_meta[cell_idx];
                            let light = cell_meta[TOWER_CELLS + cell_idx];
                            if light == 0 || meta & NO_FLOOR != 0 {
                                dst.copy_from_slice(&[0, 0, 0, 0]);
                                continue;
                            }
                            let variant = usize::from(VARIANTS[cell_idx]);
                            let tk = TileKind::from_u8(t.tiles[cell_idx]);
                            let src = match tk {
                                TileKind::Gap | TileKind::Plinth => {
                                    recess.sample(t, fittings, (ix, iz), (fx, fz), filter)
                                }
                                _ => {
                                    let texel = filter.sample(&tiles[variant], fx, 65535 - fz);
                                    let id = cell_meta[TOWER_CELLS * 2 + cell_idx];
                                    if id == 0 {
                                        texel
                                    } else {
                                        inlays::over(sheets, id, (fx, fz), filter, texel)
                                    }
                                }
                            };
                            let mut r = i32::from(src[0]);
                            let mut g = i32::from(src[1]);
                            let mut b = i32::from(src[2]);

                            match meta & 0x07 {
                                1 => {
                                    r = (r * 238 + 82 * 18) >> 8;
                                    g = (g * 238 + 128 * 18) >> 8;
                                    b = (b * 238 + 198 * 18) >> 8;
                                }
                                2 => {
                                    r = (r * 222 + 255 * 34) >> 8;
                                    g = (g * 222 + 206 * 34) >> 8;
                                    b = (b * 222 + 86 * 34) >> 8;
                                }
                                6 => {
                                    r = (r * 220 + 166 * 36) >> 8;
                                    g = (g * 220 + 98 * 36) >> 8;
                                    b = (b * 220 + 255 * 36) >> 8;
                                }
                                7 => {
                                    r = (r * 224 + 210 * 32) >> 8;
                                    g = (g * 224 + 56 * 32) >> 8;
                                    b = (b * 224 + 78 * 32) >> 8;
                                }
                                _ => {}
                            }
                            if tk == TileKind::DoorOpen {
                                r = (r * 228 + 86 * 28) >> 8;
                                g = (g * 228 + 224 * 28) >> 8;
                                b = (b * 228 + 198 * 28) >> 8;
                            } else if matches!(tk, TileKind::DoorLaser | TileKind::DoorVault) {
                                r = (r * 196 + 218 * 60) >> 8;
                                g = (g * 196 + 52 * 60) >> 8;
                                b = (b * 196 + 76 * 60) >> 8;
                            } else if matches!(tk, TileKind::WallGlass | TileKind::ArmoredGlass) {
                                r = (r * 218 + 62 * 38) >> 8;
                                g = (g * 218 + 196 * 38) >> 8;
                                b = (b * 218 + 238 * 38) >> 8;
                            }
                            if is_f6 && ((ix ^ iz) + glitch_tick).is_multiple_of(7) {
                                r = (r * 224 + 218 * 32) >> 8;
                                g = (g * 224 + 62 * 32) >> 8;
                                b = (b * 224 + 245 * 32) >> 8;
                            } else if is_b2 && ((ix + iz * 3) + glitch_tick).is_multiple_of(9) {
                                r = (r * 228 + 46 * 28) >> 8;
                                g = (g * 228 + 244 * 28) >> 8;
                                b = (b * 228 + 152 * 28) >> 8;
                            }

                            // Smooth 4-sided + corner distance ambient occlusion (`0..18u` ramp).
                            let wall_flags = meta & 0x78;
                            if wall_flags != 0 {
                                let lx = ((fx * 80) >> 16) as i32;
                                let lz = ((fz * 80) >> 16) as i32;
                                let mut dx_w = 24i32;
                                let mut dz_w = 24i32;
                                if (wall_flags & (1 << 3)) != 0 {
                                    dx_w = dx_w.min(lx);
                                }
                                if (wall_flags & (1 << 4)) != 0 {
                                    dx_w = dx_w.min(TILE - 1 - lx);
                                }
                                if (wall_flags & (1 << 5)) != 0 {
                                    dz_w = dz_w.min(lz);
                                }
                                if (wall_flags & (1 << 6)) != 0 {
                                    dz_w = dz_w.min(TILE - 1 - lz);
                                }
                                let min_d = dx_w.min(dz_w);
                                if min_d < 18 {
                                    let mut shade = 152 + min_d * 6;
                                    // Deepen inside-corner pockets where two walls meet.
                                    if dx_w < 14 && dz_w < 14 {
                                        shade -= (14 - dx_w.max(dz_w)) * 3;
                                    }
                                    shade = shade.clamp(128, 256);
                                    r = (r * shade) >> 8;
                                    g = (g * shade) >> 8;
                                    b = (b * shade) >> 8;
                                }
                            }

                            if fog > 0 {
                                r = (r * inv_fog + fog_r * fog) >> 8;
                                g = (g * inv_fog + fog_g * fog) >> 8;
                                b = (b * inv_fog + fog_b * fog) >> 8;
                            }
                            if light < 255 {
                                // Dither in tile space, never in camera space.
                                const BAYER: [i32; 16] =
                                    [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];
                                let step = BAYER[((fz >> 11) & 3) * 4 + ((fx >> 11) & 3)];
                                let k = ((i32::from(light) + step) & !15).min(256);
                                r = (r * k) >> 8;
                                g = (g * k) >> 8;
                                b = ((b + 5) * k) >> 8;
                            }
                            dst[0] = r.clamp(0, 255) as u8;
                            dst[1] = g.clamp(0, 255) as u8;
                            dst[2] = b.clamp(0, 255) as u8;
                            dst[3] = 255;
                        }
                    }

                    y_min..y_max
                },
            );
            true
        })
        .unwrap_or(false);
    }

    // Classic Arena 3D: sample the tinted `floor_tiles.mirx` 8-tile stone atlas
    // using zero-division Q48.16 tile stepping plus soft apron haze outside the arena.
    let th = theme();
    let mid_r = ((th.slab_a.0 + th.slab_b.0) / 2).clamp(0, 255);
    let mid_g = ((th.slab_a.1 + th.slab_b.1) / 2).clamp(0, 255);
    let mid_b = ((th.slab_a.2 + th.slab_b.2) / 2).clamp(0, 255);
    let vr = i32::from(th.void.r);
    let vg = i32::from(th.void.g);
    let vb = i32::from(th.void.b);
    let edge_r = i32::from(th.edge.r);
    let edge_g = i32::from(th.edge.g);
    let edge_b = i32::from(th.edge.b);
    let inv_tile = 1.0 / (TILE as f64);
    let aw_tile_fp = ((aw_i as f64) * inv_tile * FP_SCALE) as i64;
    let ah_tile_fp = ((ah_i as f64) * inv_tile * FP_SCALE) as i64;
    let border_tile_fp = ((3.0 * inv_tile) * FP_SCALE) as i64;

    let fittings = map.map(|t| (t, structures::kit(0)));
    let classic_sheets = inlays::sheets();
    let aw_tiles = (aw_i / TILE).max(1);
    let ah_tiles = (ah_i / TILE).max(1);
    let classic_act = ((wave.saturating_sub(1)) / 5).min(3) as u8;
    let zhash = inlays::zones_hash(zones);
    // Precompute Classic tile inlay IDs once on the stack (zero heap alloc, O(1) lookup per pixel).
    let mut classic_inlays = [0u8; 32 * 24];
    let grid_w = (aw_tiles as usize).min(32);
    let grid_h = (ah_tiles as usize).min(24);
    let has_zones = zones.iter().any(|z| z.active);
    for gz in 0..grid_h {
        let wy = (gz as i32) * TILE + TILE / 2;
        for gx in 0..grid_w {
            let wx = (gx as i32) * TILE + TILE / 2;
            let z_id = inlays::zone_stamp(zones, None, wx, wy);
            classic_inlays[gz * 32 + gx] = if z_id != 0 {
                z_id
            } else {
                inlays::classic_stamp(wave, gx as i32, gz as i32, aw_tiles, ah_tiles, has_zones)
            };
        }
    }
    crate::materials::classic_mips(th.slab_a, |classic_tiles| {
        let view = terrain::View {
            cam,
            pixels,
            material: terrain::Material::Classic {
                bounds: [aw_i, ah_i],
                slabs: [th.slab_a, th.slab_b],
                void: th.void,
                edge: th.edge,
                act: classic_act,
                zones_hash: zhash,
            },
        };
        view.paint(
            p,
            (origin, sx, sy),
            map.map(|t| (&t.tiles, &[][..])),
            optics,
            |buf| {
                let mut y_min = fh;
                let mut y_max = 0usize;

                for py in 0..fh {
                    let dy_px = half_h - (py as f64 + 0.5);
                    let a_den = sc * sp - dy_px * cp * persp;
                    if a_den <= 1e-4 {
                        continue;
                    }
                    let b_num = dy_px * (1.0 + cy * sp * persp) + sc * cy * cp;
                    let forward = b_num / a_den;
                    let depth = forward * cp + cy * sp;
                    let denom = 1.0 + depth * persp;
                    if denom < 0.12 || depth > 2600.0 {
                        continue;
                    }
                    if py < y_min {
                        y_min = py;
                    }
                    y_max = py + 1;

                    let filter = filter_row(denom, a_den);
                    let step_r = denom / sc;
                    let right_0 = (0.5 - half_w) * step_r;
                    let wx_0 = cx + forward * syaw + right_0 * cyaw;
                    let wz_0 = cz + forward * cyaw - right_0 * syaw;
                    let dtx = (step_r * cyaw * inv_tile * FP_SCALE) as i64;
                    let dtz = (-step_r * syaw * inv_tile * FP_SCALE) as i64;
                    let mut tx_fp = (wx_0 * inv_tile * FP_SCALE) as i64;
                    let mut tz_fp = (wz_0 * inv_tile * FP_SCALE) as i64;

                    let fog = if persp > 0.0 && depth > 460.0 {
                        (((depth - 460.0) / 1100.0).clamp(0.0, 0.45) * 256.0) as i32
                    } else {
                        0
                    };
                    let inv_fog = 256 - fog;

                    let row_out = &mut buf[py * fw * 4..(py + 1) * fw * 4];
                    for px in 0..fw {
                        let cur_tx = tx_fp;
                        let cur_tz = tz_fp;
                        tx_fp = tx_fp.wrapping_add(dtx);
                        tz_fp = tz_fp.wrapping_add(dtz);
                        let dst = &mut row_out[px * 4..px * 4 + 4];
                        if cur_tx < 0 || cur_tz < 0 || cur_tx >= aw_tile_fp || cur_tz >= ah_tile_fp
                        {
                            let wx_i = ((cur_tx * TILE as i64) >> 16) as i32;
                            let wz_i = ((cur_tz * TILE as i64) >> 16) as i32;
                            let out_x = if wx_i < 0 {
                                -wx_i
                            } else if wx_i >= aw_i {
                                wx_i - aw_i
                            } else {
                                0
                            };
                            let out_z = if wz_i < 0 {
                                -wz_i
                            } else if wz_i >= ah_i {
                                wz_i - ah_i
                            } else {
                                0
                            };
                            let dist = out_x.max(out_z);
                            if dist >= 192 {
                                dst.copy_from_slice(&[0, 0, 0, 0]);
                            } else {
                                let t = (dist * 256) / 192;
                                let inv = 256 - t;
                                dst[0] = ((mid_r * inv + vr * t) >> 8).clamp(0, 255) as u8;
                                dst[1] = ((mid_g * inv + vg * t) >> 8).clamp(0, 255) as u8;
                                dst[2] = ((mid_b * inv + vb * t) >> 8).clamp(0, 255) as u8;
                                dst[3] = 255;
                            }
                            continue;
                        }
                        // Crisp glowing arena perimeter line right inside the border.
                        if cur_tx < border_tile_fp
                            || cur_tx >= aw_tile_fp - border_tile_fp
                            || cur_tz < border_tile_fp
                            || cur_tz >= ah_tile_fp - border_tile_fp
                        {
                            dst[0] = ((edge_r * inv_fog + vr * fog) >> 8) as u8;
                            dst[1] = ((edge_g * inv_fog + vg * fog) >> 8) as u8;
                            dst[2] = ((edge_b * inv_fog + vb * fog) >> 8) as u8;
                            dst[3] = 255;
                            continue;
                        }
                        let ix = (cur_tx >> 16) as i32;
                        let iz = (cur_tz >> 16) as i32;
                        let fx = (cur_tx & 0xFFFF) as usize;
                        let fz = (cur_tz & 0xFFFF) as usize;
                        let h = cell_hash(ix, iz);
                        let variant = if (h % 10) < 7 {
                            (h as usize) & 3
                        } else {
                            4 + (((h >> 4) as usize) & 3)
                        };
                        let src = if let Some((t, kit)) = fittings
                            && matches!(
                                t.tile(ix as usize, iz as usize),
                                crate::sim::TileKind::Gap | crate::sim::TileKind::Plinth
                            ) {
                            recess.sample(t, kit, (ix as usize, iz as usize), (fx, fz), filter)
                        } else {
                            let texel = filter.sample(&classic_tiles[variant], fx, 65535 - fz);
                            let inlay_id = if ix >= 0
                                && iz >= 0
                                && (ix as usize) < grid_w
                                && (iz as usize) < grid_h
                            {
                                classic_inlays[(iz as usize) * 32 + (ix as usize)]
                            } else {
                                0
                            };
                            if inlay_id == 0 {
                                texel
                            } else {
                                inlays::over(classic_sheets, inlay_id, (fx, fz), filter, texel)
                            }
                        };
                        let mut r = i32::from(src[0]);
                        let mut g = i32::from(src[1]);
                        let mut b = i32::from(src[2]);
                        if fog > 0 {
                            r = (r * inv_fog + vr * fog) >> 8;
                            g = (g * inv_fog + vg * fog) >> 8;
                            b = (b * inv_fog + vb * fog) >> 8;
                        }
                        dst[0] = r.clamp(0, 255) as u8;
                        dst[1] = g.clamp(0, 255) as u8;
                        dst[2] = b.clamp(0, 255) as u8;
                        dst[3] = 255;
                    }
                }

                y_min..y_max
            },
        );
        true
    })
    .unwrap_or(false)
}

/// Ground apron beyond the arena footprint: three bands per side fading from
/// the slab tone into the void, so the boundary reads as distance haze instead
/// of a hard dark band when yaw or perspective reveals outside the arena.
/// Projected path only; the top-down rect path stays pixel-identical.
fn apron(p: &mut ArenaPainter<'_, '_>, f: Frame, aw: Fixed, ah: Fixed) {
    let t = theme();
    let mid = Color::rgb(
        ((t.slab_a.0 + t.slab_b.0) / 2).clamp(0, 255) as u8,
        ((t.slab_a.1 + t.slab_b.1) / 2).clamp(0, 255) as u8,
        ((t.slab_a.2 + t.slab_b.2) / 2).clamp(0, 255) as u8,
    );
    let band = Fixed::from_int(96);
    let reach = band * 2;
    for side in 0..4i32 {
        for k in 0..2i32 {
            let d0 = band * k;
            let d1 = band * (k + 1);
            let fade = Fixed::from_int(k + 1) * Fixed::from_ratio(44, 100);
            let color = mix(mid, t.void, fade);
            let quad = match side {
                0 => ground_quad(-d1, -d0, -reach, ah + reach),
                1 => ground_quad(aw + d0, aw + d1, -reach, ah + reach),
                2 => ground_quad(-reach, aw + reach, -d1, -d0),
                _ => ground_quad(-reach, aw + reach, ah + d0, ah + d1),
            };
            emit(p, f, quad, color, 0);
        }
    }
}

/// Linear RGB mix; `t` 0 keeps `a`, 1 keeps `b`.
fn mix(a: Color, b: Color, t: Fixed) -> Color {
    let ch = |x: u8, y: u8| {
        (Fixed::from_int(i32::from(x)) * (Fixed::ONE - t) + Fixed::from_int(i32::from(y)) * t)
            .to_int()
            .clamp(0, 255) as u8
    };
    Color::rgb(ch(a.r, b.r), ch(a.g, b.g), ch(a.b, b.b))
}

/// Void everywhere, then biome-harmonized sky bands and parallax skyline down to the horizon.
fn backdrop(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    tower_floor: Option<u8>,
    clock_ms: u64,
) {
    let void_col = if let Some(fl) = tower_floor {
        let (fr, fg, fb) = tower_biome_fog(fl);
        Color::rgb(fr as u8, fg as u8, fb as u8)
    } else {
        theme().void
    };
    p.fill(view, void_col, Fixed::ZERO);
    let Some(horizon) = horizon_y(cam, view) else {
        return;
    };
    let height = horizon.min(view.y + view.h) - view.y;
    if height <= Fixed::ZERO {
        return;
    }
    if let Some(fl) = tower_floor {
        // Biome-tinted corporate night sky above the horizon in Tower 3D mode.
        let (fr, fg, fb) = tower_biome_fog(fl);
        let sky = [
            Color::rgb(
                (fr / 2).clamp(4, 30) as u8,
                (fg / 2).clamp(4, 30) as u8,
                (fb / 2 + 4).clamp(8, 38) as u8,
            ),
            Color::rgb(
                (fr * 3 / 4).clamp(6, 40) as u8,
                (fg * 3 / 4).clamp(6, 40) as u8,
                (fb * 3 / 4 + 6).clamp(10, 48) as u8,
            ),
            Color::rgb(
                fr.clamp(8, 52) as u8,
                fg.clamp(8, 52) as u8,
                (fb + 8).clamp(14, 62) as u8,
            ),
            Color::rgb(
                (fr + 10).clamp(12, 68) as u8,
                (fg + 10).clamp(12, 68) as u8,
                (fb + 16).clamp(20, 80) as u8,
            ),
        ];
        let bands = sky.len() as i32;
        for (i, color) in sky.iter().enumerate() {
            let y0 = view.y + height * Fixed::from_int(i as i32) / Fixed::from_int(bands);
            let y1 = view.y + height * Fixed::from_int(i as i32 + 1) / Fixed::from_int(bands);
            p.fill(
                Rect::new(view.x, y0, view.w, y1 - y0 + Fixed::ONE),
                *color,
                Fixed::ZERO,
            );
            // Crisp 2px Bayer pixel-dither seam between adjacent sky color bands (1 blit!).
            if i + 1 < sky.len() {
                sky_dither_seam(p, view, (y1.to_int() & !1) - 2, *color, sky[i + 1]);
            }
        }
        // Twinkling 2px pixel stars in the upper corporate night sky!
        let star_tick = (clock_ms / 420) as u32;
        let vw_star = view.w.to_int().max(64);
        let hh_star = height.to_int().max(16);
        let yaw_star = ((cam.yaw_deg.to_f32() / 360.0) * (vw_star as f32) * 0.7).round() as i32;
        for s in 0..22i32 {
            let sh = cell_hash(s * 17 + i32::from(fl) * 11, 59);
            let sx =
                (((sh.wrapping_mul(37) as i32).wrapping_sub(yaw_star)).rem_euclid(vw_star)) & !1;
            let sy = (view.y.to_int()
                + (((sh >> 8) & 0xFFFF) as i32 % (hh_star * 65 / 100).max(8)))
                & !1;
            let bright = (sh + star_tick).is_multiple_of(5);
            let sc_col = if bright {
                Color::rgba(246, 250, 255, 225)
            } else {
                Color::rgba(196, 212, 248, 128)
            };
            p.fill(
                Rect::new(
                    Fixed::from_int(view.x.to_int() + sx),
                    Fixed::from_int(sy),
                    Fixed::from_int(2),
                    Fixed::from_int(2),
                ),
                sc_col,
                Fixed::ZERO,
            );
        }
        // Yaw-scrolling pixel-art corporate cyber-skyline silhouettes & twinkling office lights.
        let win_col = match fl {
            1 => Color::rgba(96, 196, 255, 195),
            2 => Color::rgba(82, 240, 198, 195),
            3 => Color::rgba(196, 136, 255, 195),
            4 => Color::rgba(255, 210, 108, 195),
            5 => Color::rgba(255, 124, 92, 205),
            6 => Color::rgba(244, 96, 255, 205),
            _ => Color::rgba(74, 248, 168, 205),
        };
        let bldg_col = Color::rgb(
            (fr / 2 + 4).clamp(6, 28) as u8,
            (fg / 2 + 4).clamp(6, 28) as u8,
            (fb / 2 + 8).clamp(12, 42) as u8,
        );
        let rim_col = Color::rgba(
            (fr + 42).clamp(32, 138) as u8,
            (fg + 42).clamp(32, 138) as u8,
            (fb + 52).clamp(42, 158) as u8,
            150,
        );
        let vw_i = view.w.to_int().max(64);
        let hh_i = height.to_int().max(16);
        let yaw_shift = ((cam.yaw_deg.to_f32() / 360.0) * (vw_i as f32) * 1.4).round() as i32;
        let span = vw_i + 128;
        let blink_phase = (clock_ms / 900) as u32;
        for b in 0..14i32 {
            let hash = cell_hash(b * 7 + i32::from(fl) * 13, 31);
            let bw = 28 + ((hash & 7) as i32) * 6;
            let bh = (hh_i * (34 + (((hash >> 3) & 15) as i32) * 3) / 100)
                .clamp(16, hh_i.saturating_sub(4).max(16));
            let base_x = (b * span) / 14 + (((hash >> 7) & 31) as i32);
            let sx = ((base_x - yaw_shift).rem_euclid(span)) - 64;
            let bx = view.x + Fixed::from_int(sx & !1);
            let by = (horizon - Fixed::from_int(bh)).floor();
            if bx + Fixed::from_int(bw) <= view.x || bx >= view.x + view.w {
                continue;
            }
            p.fill(
                Rect::new(bx, by, Fixed::from_int(bw), Fixed::from_int(bh + 2)),
                bldg_col,
                Fixed::ZERO,
            );
            // Crisp 2px pixel cornice catchlight on skyscraper roof + blinking red beacon!
            p.fill(
                Rect::new(bx, by, Fixed::from_int(bw), Fixed::from_int(2)),
                rim_col,
                Fixed::ZERO,
            );
            if hash.is_multiple_of(3) {
                let ant_x = (bx.to_int() + bw / 2) & !1;
                let ant_y = (by.to_int() - 8) & !1;
                p.fill(
                    Rect::new(
                        Fixed::from_int(ant_x),
                        Fixed::from_int(ant_y + 2),
                        Fixed::from_int(2),
                        Fixed::from_int(6),
                    ),
                    rim_col,
                    Fixed::ZERO,
                );
                if (blink_phase + (hash & 3)).is_multiple_of(2) {
                    p.fill(
                        Rect::new(
                            Fixed::from_int(ant_x),
                            Fixed::from_int(ant_y),
                            Fixed::from_int(2),
                            Fixed::from_int(2),
                        ),
                        Color::rgba(255, 72, 92, 235),
                        Fixed::ZERO,
                    );
                }
            }
            // Sparse lit 2x2 pixel office windows.
            let cols = ((bw - 8) / 8).clamp(1, 5);
            let rows = ((bh - 8) / 8).clamp(1, 5);
            for wy in 0..rows {
                for wx in 0..cols {
                    let wh = hash ^ ((wx as u32) * 37) ^ ((wy as u32) * 91);
                    if wh.is_multiple_of(5) || (wh + blink_phase).is_multiple_of(19) {
                        p.fill(
                            Rect::new(
                                bx + Fixed::from_int(4 + wx * 8),
                                by + Fixed::from_int(6 + wy * 8),
                                Fixed::from_int(4),
                                Fixed::from_int(2),
                            ),
                            win_col,
                            Fixed::ZERO,
                        );
                    }
                }
            }
        }
        return;
    }
    let bands = theme().sky.len() as i32;
    let sky_arr = theme().sky;
    for (i, color) in sky_arr.iter().enumerate() {
        let y0 = view.y + height * Fixed::from_int(i as i32) / Fixed::from_int(bands);
        let y1 = view.y + height * Fixed::from_int(i as i32 + 1) / Fixed::from_int(bands);
        // A pixel of overlap hides the seam between two bands.
        p.fill(
            Rect::new(view.x, y0, view.w, y1 - y0 + Fixed::ONE),
            *color,
            Fixed::ZERO,
        );
        // Crisp 2px pixel-dither seam between adjacent night-sky bands (1 blit!).
        if i + 1 < sky_arr.len() {
            sky_dither_seam(p, view, (y1.to_int() & !1) - 2, *color, sky_arr[i + 1]);
        }
    }
    // Twinkling 2px pixel stars across the classic night sky!
    let star_tick = (clock_ms / 480) as u32;
    let vw_star = view.w.to_int().max(64);
    let hh_star = height.to_int().max(16);
    let yaw_star = ((cam.yaw_deg.to_f32() / 360.0) * (vw_star as f32) * 0.65).round() as i32;
    for s in 0..20i32 {
        let sh = cell_hash(s * 23, 83);
        let sx = (((sh.wrapping_mul(41) as i32).wrapping_sub(yaw_star)).rem_euclid(vw_star)) & !1;
        let sy =
            (view.y.to_int() + (((sh >> 8) & 0xFFFF) as i32 % (hh_star * 68 / 100).max(8))) & !1;
        let bright = (sh + star_tick).is_multiple_of(5);
        p.fill(
            Rect::new(
                Fixed::from_int(view.x.to_int() + sx),
                Fixed::from_int(sy),
                Fixed::from_int(2),
                Fixed::from_int(2),
            ),
            if bright {
                Color::rgba(248, 246, 224, 215)
            } else {
                Color::rgba(196, 208, 238, 120)
            },
            Fixed::ZERO,
        );
    }
    // A cold moon and three far silhouettes, so the horizon is not empty.
    let t = theme();
    let mx = view.x + view.w * Fixed::from_ratio(78, 100);
    let my = view.y + height * Fixed::from_ratio(22, 100);
    let mr = (view.h * Fixed::from_ratio(4, 100)).max(Fixed::from_int(6));
    p.disc(Point::new(mx, my), mr, Color::rgba(230, 230, 240, 60));
    p.disc(
        Point::new(mx - mr / 3, my - mr / 4),
        mr * Fixed::from_ratio(3, 4),
        t.void,
    );
    for i in 0..3i32 {
        let tx = view.x + view.w * Fixed::from_ratio(18 + i * 31, 100);
        let tw = view.w * Fixed::from_ratio(3, 100);
        let th = height * Fixed::from_ratio(30 + i * 12, 100);
        p.fill(
            Rect::new(tx, horizon - th, tw, th),
            Color { a: 150, ..t.void },
            Fixed::ZERO,
        );
        p.fill(
            Rect::new(tx - tw / 4, horizon - th - tw / 3, tw + tw / 2, tw / 3),
            Color { a: 150, ..t.void },
            Fixed::ZERO,
        );
    }
}

fn ground_quad(x0: Fixed, x1: Fixed, z0: Fixed, z1: Fixed) -> [[Fixed; 3]; 4] {
    [
        [x0, Fixed::ZERO, z0],
        [x1, Fixed::ZERO, z0],
        [x1, Fixed::ZERO, z1],
        [x0, Fixed::ZERO, z1],
    ]
}

/// Per-floor architectural slab tone for 3D Tower view, harmonized with each
/// floor's top-down `.mirx` tile sheet and room identity.
fn tower_slab_palette(tower: &crate::sim::TowerState, ix: i32, iz: i32) -> (Color, Color) {
    use crate::sim::{RoomKind, TileKind};
    let (a, b, seam) = match tower.floor {
        1 => ((46, 54, 82), (40, 48, 72), Color::rgb(26, 32, 52)),
        2 => ((36, 56, 62), (30, 48, 54), Color::rgb(20, 34, 40)),
        3 => ((52, 46, 76), (45, 40, 66), Color::rgb(30, 26, 48)),
        4 => ((58, 50, 44), (50, 43, 38), Color::rgb(34, 29, 25)),
        5 => ((60, 38, 48), (52, 32, 42), Color::rgb(36, 22, 28)),
        _ => ((46, 28, 68), (39, 23, 58), Color::rgb(26, 16, 42)),
    };
    let base = if (ix + iz) & 1 == 0 { a } else { b };
    let jitter = (cell_hash(ix, iz) & 7) as i32 - 3;
    let room_shift = tower
        .rooms
        .iter()
        .take(usize::from(tower.room_count))
        .find(|rm| rm.contains_tile(ix as usize, iz as usize))
        .map(|rm| match rm.kind {
            RoomKind::Vault => (22, 16, -6),
            RoomKind::Secret => (14, -4, 22),
            RoomKind::BossHall => (22, -6, -4),
            RoomKind::EliteTrial => (20, 8, -8),
            RoomKind::ServerRack => (-4, 14, 22),
            RoomKind::BreakLounge => (-4, 18, 10),
            RoomKind::Atrium => (4, 8, 12),
            _ => (0, 0, 0),
        })
        .unwrap_or((0, 0, 0));
    let door_shift = match tower.tile(ix as usize, iz as usize) {
        TileKind::DoorOpen => (2, 14, 10),
        TileKind::DoorLaser | TileKind::DoorVault => (20, -4, 2),
        _ => (0, 0, 0),
    };
    let ch = |v: i32| v.clamp(0, 255) as u8;
    let fill = Color::rgb(
        ch(base.0 + jitter + room_shift.0 + door_shift.0),
        ch(base.1 + jitter + room_shift.1 + door_shift.1),
        ch(base.2 + jitter + room_shift.2 + door_shift.2),
    );
    (fill, seam)
}

/// One architectural floor tile in 3D Tower view: cleanly clipped slab plus
/// subtle recessed tile seam, never bleeding into surrounding void tiles.
#[allow(clippy::too_many_arguments)]
fn tower_slab(
    p: &mut ArenaPainter<'_, '_>,
    f: Frame,
    tower: &crate::sim::TowerState,
    ix: i32,
    iz: i32,
    x0: Fixed,
    x1: Fixed,
    z0: Fixed,
    z1: Fixed,
) {
    let (fill, seam) = tower_slab_palette(tower, ix, iz);
    let overlap = Fixed::from_ratio(1, 2);
    if !emit(
        p,
        f,
        ground_quad(x0, x1 + overlap, z0, z1 + overlap),
        fill,
        0,
    ) {
        return;
    }
    let centre = to_camera(f.cam, [(x0 + x1) / 2, Fixed::ZERO, (z0 + z1) / 2]);
    let Some((_, px)) = project_camera_space(f.cam, f.view, centre[0], centre[1], centre[2]) else {
        return;
    };
    if px * Fixed::from_int(TILE) < Fixed::from_int(DETAIL_MIN_PX) {
        return;
    }
    emit_world_segment(
        p,
        f,
        [x0, Fixed::ZERO, z0],
        [x1, Fixed::ZERO, z0],
        seam,
        Fixed::ONE,
    );
    emit_world_segment(
        p,
        f,
        [x0, Fixed::ZERO, z0],
        [x0, Fixed::ZERO, z1],
        seam,
        Fixed::ONE,
    );
}

/// One slab: face, bevel strips, flecks and the occasional crack. Details are
/// dropped where the slab is too small on screen to show them.
#[allow(clippy::too_many_arguments)]
fn slab(
    p: &mut ArenaPainter<'_, '_>,
    f: Frame,
    ix: i32,
    iz: i32,
    x0: Fixed,
    x1: Fixed,
    z0: Fixed,
    z1: Fixed,
) {
    // A hair of overlap hides the antialiasing seam the next slab paints over.
    let overlap = Fixed::from_ratio(1, 2);
    if !emit(
        p,
        f,
        ground_quad(x0, x1 + overlap, z0, z1 + overlap),
        slab_color(ix, iz),
        0,
    ) {
        return;
    }
    let centre = to_camera(f.cam, [(x0 + x1) / 2, Fixed::ZERO, (z0 + z1) / 2]);
    let Some((_, px)) = project_camera_space(f.cam, f.view, centre[0], centre[1], centre[2]) else {
        return;
    };
    if px * Fixed::from_int(TILE) < Fixed::from_int(DETAIL_MIN_PX) {
        return;
    }
    let rim = Fixed::from_int(RIM_WORLD);
    emit(p, f, ground_quad(x0, x1, z1 - rim, z1), theme().rim, 0);
    emit(
        p,
        f,
        ground_quad(x1 - rim, x1, z0, z1 - rim),
        theme().rim,
        0,
    );
    flecks(p, f, ix, iz, x0, x1, z0, z1);
    if cell_hash(ix, iz).is_multiple_of(8) {
        crack(p, f, ix, iz, x0, x1, z0, z1);
    }
}

/// Project a world quad, cut it to the view, quarter it while it is too long
/// for the winding test, and fill it. Returns `true` when at least one quad
/// landed inside the view.
fn emit(
    p: &mut ArenaPainter<'_, '_>,
    f: Frame,
    world: [[Fixed; 3]; 4],
    color: Color,
    level: u32,
) -> bool {
    let Some(mut poly) = project_quad(f, world) else {
        return false;
    };
    cut_to_view(&mut poly, f.view);
    normalize(&mut poly);
    if poly.n < 4 {
        return false;
    }
    let bounds = poly.bounds();
    if bounds.w < Fixed::from_ratio(1, 2) || bounds.h < Fixed::from_ratio(1, 2) {
        return false;
    }
    if bounds.w.max(bounds.h) * f.scale > Fixed::from_int(MAX_EDGE_PX) && level < MAX_SPLITS {
        // Quarter in world space: a planar quad stays exact under bilinear
        // subdivision of its corners, perspective included.
        let mid = |a: [Fixed; 3], b: [Fixed; 3]| {
            [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2, (a[2] + b[2]) / 2]
        };
        let (w0, w1, w2, w3) = (world[0], world[1], world[2], world[3]);
        let (m01, m12, m23, m30) = (mid(w0, w1), mid(w1, w2), mid(w2, w3), mid(w3, w0));
        let c = mid(m01, m23);
        let a = emit(p, f, [w0, m01, c, m30], color, level + 1);
        let b = emit(p, f, [m01, w1, m12, c], color, level + 1);
        let d = emit(p, f, [c, m12, w2, m23], color, level + 1);
        let e = emit(p, f, [m30, c, m23, w3], color, level + 1);
        return a || b || d || e;
    }
    let mut drawn = false;
    let mut i = 1;
    while i + 2 < poly.n {
        p.quad(
            [poly.pts[0], poly.pts[i], poly.pts[i + 1], poly.pts[i + 2]],
            color,
        );
        drawn = true;
        i += 2;
    }
    drawn
}

/// Cut a world quad at the near plane and project what is left. `None` when
/// nothing is in front of the camera.
fn project_quad(f: Frame, world: [[Fixed; 3]; 4]) -> Option<Poly> {
    let mut space = [[Fixed::ZERO; 3]; MAX_CORNERS];
    let mut count = 0;
    let mut prev = to_camera(f.cam, world[3]);
    let mut prev_in = prev[2] >= f.near;
    for corner in &world {
        let cur = to_camera(f.cam, *corner);
        let cur_in = cur[2] >= f.near;
        if cur_in != prev_in {
            // The two ends straddle the plane, so the divisor is not zero.
            let t = (f.near - prev[2]) / (cur[2] - prev[2]);
            space[count] = [
                prev[0] + (cur[0] - prev[0]) * t,
                prev[1] + (cur[1] - prev[1]) * t,
                f.near,
            ];
            count += 1;
        }
        if cur_in {
            space[count] = cur;
            count += 1;
        }
        prev = cur;
        prev_in = cur_in;
    }
    if count < 3 {
        return None;
    }
    let mut poly = Poly::empty();
    for c in &space[..count] {
        let (pt, _) = project_camera_space(f.cam, f.view, c[0], c[1], c[2])?;
        poly.push(pt);
    }
    Some(poly)
}

/// Sutherland–Hodgman against the four view edges, so every corner the
/// rasterizer sees lies inside the frame.
fn cut_to_view(poly: &mut Poly, view: Rect) {
    let left = view.x;
    let right = view.x + view.w;
    let top = view.y;
    let bottom = view.y + view.h;
    let mut out = Poly::empty();
    for edge in 0..4 {
        if poly.n == 0 {
            break;
        }
        out.n = 0;
        let mut prev = poly.pts[poly.n - 1];
        for &cur in &poly.pts[..poly.n] {
            let (prev_in, cur_in) = match edge {
                0 => (prev.x >= left, cur.x >= left),
                1 => (prev.x <= right, cur.x <= right),
                2 => (prev.y >= top, cur.y >= top),
                _ => (prev.y <= bottom, cur.y <= bottom),
            };
            if prev_in != cur_in {
                // Straddling the edge: the divisor is not zero.
                let t = match edge {
                    0 => (left - prev.x) / (cur.x - prev.x),
                    1 => (right - prev.x) / (cur.x - prev.x),
                    2 => (top - prev.y) / (cur.y - prev.y),
                    _ => (bottom - prev.y) / (cur.y - prev.y),
                };
                out.push(Point::new(
                    prev.x + (cur.x - prev.x) * t,
                    prev.y + (cur.y - prev.y) * t,
                ));
            }
            if cur_in {
                out.push(cur);
            }
            prev = cur;
        }
        *poly = out;
    }
}

/// Drop corners that sit on their predecessor and add one on the longest edge
/// when the count is odd, so the polygon fills as quads with no zero-length
/// edge (a degenerate edge leaves the whole quad half transparent).
fn normalize(poly: &mut Poly) {
    let quarter = Fixed::from_ratio(1, 4);
    let gap = |a: Point, b: Point| (b.x - a.x).abs().max((b.y - a.y).abs());
    let mut i = 0;
    while i < poly.n && poly.n > 3 {
        let next = (i + 1) % poly.n;
        if gap(poly.pts[i], poly.pts[next]) >= quarter {
            i += 1;
            continue;
        }
        for k in next..poly.n - 1 {
            poly.pts[k] = poly.pts[k + 1];
        }
        poly.n -= 1;
    }
    if poly.n < 3 {
        poly.n = 0;
        return;
    }
    if poly.n.is_multiple_of(2) {
        return;
    }
    let mut best = 0;
    let mut longest = Fixed::ZERO;
    for k in 0..poly.n {
        let span = gap(poly.pts[k], poly.pts[(k + 1) % poly.n]);
        if span > longest {
            longest = span;
            best = k;
        }
    }
    let a = poly.pts[best];
    let b = poly.pts[(best + 1) % poly.n];
    for k in (best + 1..poly.n).rev() {
        poly.pts[k + 1] = poly.pts[k];
    }
    poly.pts[best + 1] = Point::new((a.x + b.x) / 2, (a.y + b.y) / 2);
    poly.n += 1;
}

/// A world segment cut at the near plane, projected and cut to the view, so the
/// stroker never sees a span outside the frame.
fn world_segment(f: Frame, a: [Fixed; 3], b: [Fixed; 3]) -> Option<(Point, Point)> {
    let (pa, pb) = super::camera::project_segment(f.cam, f.view, a, b)?;
    clip_segment(f.view, pa, pb)
}

/// Liang–Barsky: the part of segment `a`→`b` that lies inside the view.
fn clip_segment(view: Rect, a: Point, b: Point) -> Option<(Point, Point)> {
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let (mut t0, mut t1) = (Fixed::ZERO, Fixed::ONE);
    let edges = [
        (-dx, a.x - view.x),
        (dx, view.x + view.w - a.x),
        (-dy, a.y - view.y),
        (dy, view.y + view.h - a.y),
    ];
    for (p, q) in edges {
        if p.is_zero() {
            if q < Fixed::ZERO {
                return None;
            }
            continue;
        }
        let r = q / p;
        if p < Fixed::ZERO {
            if r > t1 {
                return None;
            }
            t0 = t0.max(r);
        } else {
            if r < t0 {
                return None;
            }
            t1 = t1.min(r);
        }
    }
    Some((
        Point::new(a.x + dx * t0, a.y + dy * t0),
        Point::new(a.x + dx * t1, a.y + dy * t1),
    ))
}

/// Deterministic flecks per slab, sized by the perspective scale where they
/// sit so they shrink with distance.
#[allow(clippy::too_many_arguments)]
fn flecks(
    p: &mut ArenaPainter<'_, '_>,
    f: Frame,
    ix: i32,
    iz: i32,
    x0: Fixed,
    x1: Fixed,
    z0: Fixed,
    z1: Fixed,
) {
    for k in 0..3 {
        let h = cell_hash(ix * 4 + k, iz);
        if h & 3 == 0 {
            continue;
        }
        let world_r =
            Fixed::from_int(TILE) / Fixed::from_int(FLECK_DIVISOR + ((h >> 16) % 28) as i32);
        let u = Fixed::from_ratio((h & 0xFF) as i32, 256);
        let v = Fixed::from_ratio(((h >> 8) & 0xFF) as i32, 256);
        let c = to_camera(f.cam, [x0 + (x1 - x0) * u, Fixed::ZERO, z0 + (z1 - z0) * v]);
        let Some((pt, px)) = project_camera_space(f.cam, f.view, c[0], c[1], c[2]) else {
            continue;
        };
        if pt.x < f.view.x
            || pt.x > f.view.x + f.view.w
            || pt.y < f.view.y
            || pt.y > f.view.y + f.view.h
        {
            continue;
        }
        let r = (world_r * px).max(Fixed::ONE);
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

/// Two-segment crack across one slab, anchored to the cell hash.
#[allow(clippy::too_many_arguments)]
fn crack(
    p: &mut ArenaPainter<'_, '_>,
    f: Frame,
    ix: i32,
    iz: i32,
    x0: Fixed,
    x1: Fixed,
    z0: Fixed,
    z1: Fixed,
) {
    let h = cell_hash(ix + 7919, iz - 104_729);
    let at = |bits: u32| Fixed::from_ratio((bits & 0xFF) as i32, 256);
    let world = [
        [
            x0 + (x1 - x0) * at(h),
            Fixed::ZERO,
            z0 + (z1 - z0) * at(h >> 8),
        ],
        [
            x0 + (x1 - x0) * at(h >> 16),
            Fixed::ZERO,
            z0 + (z1 - z0) * at(h >> 24),
        ],
        [
            x0 + (x1 - x0) * at(h.rotate_left(5)),
            Fixed::ZERO,
            z0 + (z1 - z0) * at(h.rotate_left(13)),
        ],
    ];
    for pair in world.windows(2) {
        let Some((a, b)) = world_segment(f, pair[0], pair[1]) else {
            return;
        };
        p.line(a, b, theme().crack, Fixed::ONE);
    }
}

/// Tile seams over the whole arena: they carry the floor's structure at
/// distances where the bevel strips shrink below a pixel.
fn grid(p: &mut ArenaPainter<'_, '_>, f: Frame, aw: Fixed, ah: Fixed) {
    let tile = Fixed::from_int(TILE);
    let mut x = Fixed::ZERO;
    while x <= aw {
        if let Some((a, b)) = world_segment(f, [x, Fixed::ZERO, Fixed::ZERO], [x, Fixed::ZERO, ah])
        {
            p.line(a, b, theme().grid, Fixed::ONE);
        }
        x += tile;
    }
    let mut z = Fixed::ZERO;
    let mut row = 0;
    while z <= ah {
        if let Some((a, b)) = world_segment(f, [Fixed::ZERO, Fixed::ZERO, z], [aw, Fixed::ZERO, z])
        {
            p.line(a, b, theme().grid, Fixed::ONE);
        }
        // Offset brick courses: half-tile vertical seams on odd rows.
        if theme().seam == 1 && row & 3 == 1 {
            let mut bx = tile / 2;
            while bx < aw {
                if let Some((a, b)) = world_segment(
                    f,
                    [bx, Fixed::ZERO, z],
                    [bx, Fixed::ZERO, (z + tile).min(ah)],
                ) {
                    p.line(a, b, theme().grid, Fixed::ONE);
                }
                bx += tile;
            }
        }
        z += tile;
        row += 1;
    }
}

/// The arena's far walls: the inner faces the eye is in front of, rising with
/// the rig's third-person weight so they grow in as the camera drops. The near
/// wall is left out; it would sit between the eye and the actors, and the
/// vector layer paints under the stage.
fn walls(p: &mut ArenaPainter<'_, '_>, f: Frame, height: Fixed, aw: Fixed, ah: Fixed) {
    let Some(distance) = f.cam.focal_distance else {
        return;
    };
    if height <= Fixed::ONE {
        return;
    }
    let reach = distance * Fixed::cos_deg(f.cam.pitch_deg);
    let eye = [
        f.cam.center[0] - Fixed::sin_deg(f.cam.yaw_deg) * reach,
        f.cam.center[2] - Fixed::cos_deg(f.cam.yaw_deg) * reach,
    ];
    if eye[1] > Fixed::ZERO {
        wall(p, f, [Fixed::ZERO, Fixed::ZERO], [aw, Fixed::ZERO], height);
    }
    if eye[1] < ah {
        wall(p, f, [Fixed::ZERO, ah], [aw, ah], height);
    }
    if eye[0] > Fixed::ZERO {
        wall(p, f, [Fixed::ZERO, Fixed::ZERO], [Fixed::ZERO, ah], height);
    }
    if eye[0] < aw {
        wall(p, f, [aw, Fixed::ZERO], [aw, ah], height);
    }
}

fn wall(p: &mut ArenaPainter<'_, '_>, f: Frame, a: [Fixed; 2], b: [Fixed; 2], height: Fixed) {
    emit(
        p,
        f,
        [
            [a[0], Fixed::ZERO, a[1]],
            [b[0], Fixed::ZERO, b[1]],
            [b[0], height, b[1]],
            [a[0], height, a[1]],
        ],
        theme().wall,
        0,
    );
    // Lit cap along the top edge.
    if let Some((p0, p1)) = world_segment(f, [a[0], height, a[1]], [b[0], height, b[1]]) {
        p.line(p0, p1, theme().wall_cap, Fixed::from_int(2));
    }
}
