//! Renders every voxel model to PNG contact sheets under `.local/models/`.
//!
//! Usage: `true
//!
//! The sampled sheets go through the path the arena uses: a `ProjectedStack`
//! per model, then `SpriteView::draw_masked` with the two palette banks, the
//! silhouette outline and the same left/right bank split the stage applies. The
//! solid sheet draws exposed faces with `SolidStack::draw_faces` as a geometry
//! cross-check. Panels are laid out row-major in `CharacterId::ALL` order
//! followed by `EnemyId::ALL`, and the layout is printed.

use std::path::{Path, PathBuf};

use mirui::types::{Fixed, Fixed64};
use mirui_sprite_stack::SolidStack;
use mirui_sprite_stack::raster::sprites::{ProjectedStack, SpritePaint, StackTransform};
use mirui_sprite_stack::raster::{Frame, Projection, SceneCanvas, Workspace};
use potato_bro::data::{CharacterId, EnemyId};
use potato_bro::view::models::{ModelKind, VoxelModel, model};

/// Camera pitch in degrees: the arena's top-down-ish view.
const PITCH: i32 = 55;
const BACKGROUND: [u8; 4] = [132, 140, 128, 255];
const SHADOW: [u8; 4] = [96, 102, 96, 255];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Sampled,
    Solid,
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let out = args
        .iter()
        .find(|arg| !arg.starts_with("--"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(".local/models"));
    std::fs::create_dir_all(&out).expect("create output directory");

    let players: Vec<ModelKind> = CharacterId::ALL
        .into_iter()
        .map(ModelKind::Player)
        .collect();
    let foes: Vec<ModelKind> = EnemyId::ALL.into_iter().map(ModelKind::Enemy).collect();
    let normals: Vec<ModelKind> = players
        .iter()
        .copied()
        .chain(foes.iter().copied().filter(|kind| match kind {
            ModelKind::Enemy(id) => !id.def().boss,
            ModelKind::Player(_) => true,
        }))
        .collect();
    let bosses: Vec<ModelKind> = foes
        .iter()
        .copied()
        .filter(|kind| match kind {
            ModelKind::Enemy(id) => id.def().boss,
            ModelKind::Player(_) => false,
        })
        .collect();
    let all: Vec<ModelKind> = players
        .iter()
        .copied()
        .chain(foes.iter().copied())
        .collect();

    if let Some(name) = args.iter().find(|arg| arg.starts_with("--dump=")) {
        let wanted = &name["--dump=".len()..];
        for kind in &all {
            if format!("{kind:?}")
                .to_lowercase()
                .contains(&wanted.to_lowercase())
            {
                dump(*kind);
            }
        }
        return;
    }
    if let Some(name) = args.iter().find(|arg| arg.starts_with("--only=")) {
        let wanted = &name["--only=".len()..];
        let picked: Vec<ModelKind> = all
            .iter()
            .copied()
            .filter(|kind| {
                format!("{kind:?}")
                    .to_lowercase()
                    .contains(&wanted.to_lowercase())
            })
            .collect();
        write_sheet(
            &out.join("only.png"),
            &picked,
            1,
            [700, 740],
            24,
            Mode::Sampled,
            false,
        );
        return;
    }
    let closeups: Vec<ModelKind> = [
        ModelKind::Player(CharacterId::Allrounder),
        ModelKind::Player(CharacterId::Warrior),
        ModelKind::Player(CharacterId::Mage),
        ModelKind::Player(CharacterId::Tank),
        ModelKind::Enemy(EnemyId::Chaser),
        ModelKind::Enemy(EnemyId::Exploder),
    ]
    .to_vec();
    // The sampled path tops out at eight samples per cell, so cells wider than
    // about eight pixels leave pin-holes: inspect detail through the solid path.
    write_sheet(
        &out.join("closeups.png"),
        &closeups,
        3,
        [400, 420],
        12,
        Mode::Solid,
        false,
    );
    write_sheet(
        &out.join("cast.png"),
        &normals,
        6,
        [200, 210],
        6,
        Mode::Sampled,
        false,
    );
    write_sheet(
        &out.join("bosses.png"),
        &bosses,
        2,
        [340, 340],
        3,
        Mode::Sampled,
        true,
    );
    // A small line-up for a quick look at the baked top light.
    let lineup: Vec<ModelKind> = [
        ModelKind::Player(CharacterId::Allrounder),
        ModelKind::Player(CharacterId::Mage),
        ModelKind::Player(CharacterId::Tank),
        ModelKind::Player(CharacterId::Engineer),
        ModelKind::Enemy(EnemyId::Chaser),
        ModelKind::Enemy(EnemyId::Tank),
        ModelKind::Enemy(EnemyId::Splitter),
        ModelKind::Enemy(EnemyId::Turret),
    ]
    .to_vec();
    write_sheet(
        &out.join("lineup.png"),
        &lineup,
        4,
        [140, 150],
        6,
        Mode::Sampled,
        false,
    );
    write_sheet(
        &out.join("gameplay.png"),
        &all,
        7,
        [140, 130],
        1,
        Mode::Sampled,
        true,
    );
    write_sheet(
        &out.join("gameplay2x.png"),
        &all,
        7,
        [240, 220],
        2,
        Mode::Sampled,
        true,
    );
    write_sheet(
        &out.join("solid.png"),
        &all,
        7,
        [300, 280],
        3,
        Mode::Solid,
        true,
    );
    report(&all);
    println!("sheets written to {}", out.display());
}

/// Prints every layer as ASCII, front row first, for eyeballing a sculpt.
fn dump(kind: ModelKind) {
    const GLYPHS: &[u8] = b"0123456789abcdef";
    let m = model(kind);
    let [w, d, h] = m.stack.extent();
    let level = m.stack.levels()[0];
    println!("{kind:?}: {w}x{d}x{h}");
    for z in (0..h as usize).rev() {
        let mut rows = vec![vec![b'.'; w as usize]; d as usize];
        for cell in level.layer(z).unwrap_or_default() {
            rows[usize::from(cell.y)][usize::from(cell.x)] = GLYPHS[usize::from(cell.color) % 16];
        }
        println!("layer {z}");
        for row in rows {
            println!("  {}", String::from_utf8_lossy(&row));
        }
    }
}

fn report(kinds: &[ModelKind]) {
    for kind in kinds {
        let m = model(*kind);
        let [w, d, h] = m.stack.extent();
        println!(
            "{kind:?}: {w}x{d}x{h} cells, spacing {} ({:.1} world units), radius {:.1}, outline #{:06x}",
            m.stack.spacing_q8(),
            m.stack.spacing_q8() as f32 / 256.0,
            m.radius.to_f32(),
            m.outline & 0x00ff_ffff,
        );
    }
}

/// Orthographic projection for a camera pitched down by [`PITCH`]: ground depth
/// and height foreshorten exactly as a real camera would.
fn projection(zoom: i32, center: [Fixed; 2]) -> Projection {
    let pitch = Fixed::from_int(PITCH);
    let (sin, cos) = (Fixed::sin_deg(pitch), Fixed::cos_deg(pitch));
    Projection {
        perspective: Fixed64::ZERO,
        slope: Fixed::from_ratio(sin.to_bits(), cos.to_bits()),
        scale: Fixed::from_int(zoom) * cos,
        center,
    }
}

/// World placement: one cell and one layer span `spacing_q8` world units. The
/// camera's zoom lives in the projection, not here.
fn transform(m: &VoxelModel) -> StackTransform {
    let scale = Fixed::from_ratio(m.stack.spacing_q8(), 256);
    StackTransform {
        origin: [Fixed::ZERO, Fixed::ZERO, Fixed::ZERO],
        axes: [
            [Fixed::ONE, Fixed::ZERO, Fixed::ZERO],
            [Fixed::ZERO, Fixed::ONE, Fixed::ZERO],
            [Fixed::ZERO, Fixed::ZERO, Fixed::ONE],
        ],
        scale,
        layer_spacing: scale,
        depth_radius: Fixed::ZERO,
    }
}

/// The stage's styled path for a narrow palette: the lighting bank rides in the
/// top bit of the mask tag, split at the pivot.
fn draw_sampled(tile: &mut SceneCanvas<'_, '_>, p: &Projection, m: &VoxelModel) {
    let mut stack =
        ProjectedStack::<32>::new(m.stack, transform(m), p, Fixed::from_int(3), |_, _| {
            Some(Fixed::ZERO)
        })
        .expect("model projects");
    stack.prepare_regions(p);
    let split = Fixed::from_ratio(m.stack.pivot_q8()[0], 256)
        .ceil()
        .to_int();
    stack.view().draw_masked(
        tile,
        p,
        SpritePaint {
            depth_bias: Fixed::ONE,
            opacity: Fixed::ONE,
            outline: Some(m.outline),
        },
        |voxel| (voxel.color + 1) | (u8::from(i32::from(voxel.x) >= split) << 7),
        |tag| {
            let index = usize::from((tag & 0x7f) - 1);
            if tag >> 7 == 0 {
                m.light[index]
            } else {
                m.dark[index]
            }
        },
    );
}

/// Exposed voxel faces with directional light: top brightest, sides graded.
fn draw_solid(tile: &mut SceneCanvas<'_, '_>, p: &Projection, m: &VoxelModel) {
    let stack = SolidStack::new(m.stack, 1 << 16).expect("occupancy table fits");
    stack.draw_faces(tile, p, &transform(m), |rgba, _, axis, side| {
        let lit = match (axis, side) {
            (2, true) => 278,
            (2, false) => 122,
            (0, s) => {
                if s {
                    214
                } else {
                    150
                }
            }
            (_, s) => {
                if s {
                    168
                } else {
                    196
                }
            }
        };
        let cool = (256 - lit).max(0);
        let channel = |v: u8, lift: i32| ((i32::from(v) * (lit + lift)) >> 8).clamp(0, 255) as u8;
        u32::from_le_bytes([
            channel(rgba[0], 0),
            channel(rgba[1], cool >> 4),
            channel(rgba[2], cool >> 2),
            255,
        ])
    });
}

/// Ground shadow: the model's footprint radius as a disc on the ground plane.
fn draw_shadow(tile: &mut SceneCanvas<'_, '_>, p: &Projection, m: &VoxelModel) {
    let rx = p.scale * m.radius;
    let ry = rx * p.slope;
    if !rx.is_positive() || !ry.is_positive() {
        return;
    }
    let cx = p.center[0].to_int();
    let cy = p.center[1].to_int();
    let half_x = rx.to_int() + 1;
    let half_y = ry.to_int() + 1;
    let shadow = u32::from_le_bytes(SHADOW);
    for y in cy - half_y..=cy + half_y {
        for x in cx - half_x..=cx + half_x {
            let dx = Fixed::from_int(x - cx) / rx;
            let dy = Fixed::from_int(y - cy) / ry;
            if dx * dx + dy * dy <= Fixed::ONE && tile.color.contains(x, y) {
                let at = tile.color.index(x, y);
                tile.put(at, shadow);
            }
        }
    }
}

fn render_panel(m: &VoxelModel, size: [usize; 2], zoom: i32, mode: Mode, shadow: bool) -> Vec<u8> {
    let [w, h] = size;
    let mut frame = Frame::new(w, h).expect("panel frame");
    {
        let mut pixels = frame.texture.pixels_mut().expect("panel pixels");
        for pixel in pixels.bytes_mut().as_chunks_mut::<4>().0 {
            pixel.copy_from_slice(&BACKGROUND);
        }
    }
    let center = [
        Fixed::from_int((w / 2) as i32),
        Fixed::from_int((h as i32 * 68) / 100),
    ];
    let p = projection(zoom, center);
    let mut workspace = Workspace::new(w, h).expect("panel workspace");
    workspace.with_canvas(&mut frame, |tile| {
        tile.clear_depth();
        if shadow {
            draw_shadow(tile, &p, m);
        }
        match mode {
            Mode::Sampled => draw_sampled(tile, &p, m),
            Mode::Solid => draw_solid(tile, &p, m),
        }
    });
    frame
        .texture
        .read_pixels()
        .expect("panel readback")
        .bytes()
        .to_vec()
}

fn write_sheet(
    path: &Path,
    kinds: &[ModelKind],
    cols: usize,
    panel: [usize; 2],
    zoom: i32,
    mode: Mode,
    shadow: bool,
) {
    let rows = kinds.len().div_ceil(cols);
    let width = cols * panel[0];
    let height = rows * panel[1];
    let mut sheet = vec![0u8; width * height * 4];
    for (index, kind) in kinds.iter().enumerate() {
        let pixels = render_panel(model(*kind), panel, zoom, mode, shadow);
        let (gx, gy) = ((index % cols) * panel[0], (index / cols) * panel[1]);
        for y in 0..panel[1] {
            let src = y * panel[0] * 4;
            let dst = ((gy + y) * width + gx) * 4;
            sheet[dst..dst + panel[0] * 4].copy_from_slice(&pixels[src..src + panel[0] * 4]);
        }
    }
    write_png(path, width as u32, height as u32, &sheet);
    println!(
        "{}: {cols}x{rows} panels of {}x{} at {zoom} px/unit, {mode:?}",
        path.display(),
        panel[0],
        panel[1],
    );
}

fn crc32(data: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for (i, slot) in table.iter_mut().enumerate() {
        let mut c = i as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 {
                0xEDB8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
        }
        *slot = c;
    }
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in data {
        crc = table[((crc ^ byte as u32) & 0xFF) as usize] ^ (crc >> 8);
    }
    crc ^ 0xFFFF_FFFF
}

fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for &byte in data {
        a = (a + byte as u32) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], body: &[u8]) {
    out.extend_from_slice(&(body.len() as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(body);
    let mut crc_input = Vec::with_capacity(4 + body.len());
    crc_input.extend_from_slice(kind);
    crc_input.extend_from_slice(body);
    out.extend_from_slice(&crc32(&crc_input).to_be_bytes());
}

/// Minimal PNG writer using stored (uncompressed) deflate blocks.
fn write_png(path: &Path, w: u32, h: u32, rgba: &[u8]) {
    let mut raw = Vec::with_capacity((w as usize * 4 + 1) * h as usize);
    for y in 0..h as usize {
        raw.push(0);
        let row = &rgba[y * w as usize * 4..(y + 1) * w as usize * 4];
        raw.extend_from_slice(row);
    }

    let mut zlib = vec![0x78, 0x01];
    let mut offset = 0;
    while offset < raw.len() {
        let len = (raw.len() - offset).min(65_535);
        let last_block = offset + len == raw.len();
        zlib.push(u8::from(last_block));
        zlib.extend_from_slice(&(len as u16).to_le_bytes());
        zlib.extend_from_slice(&(!(len as u16)).to_le_bytes());
        zlib.extend_from_slice(&raw[offset..offset + len]);
        offset += len;
    }
    zlib.extend_from_slice(&adler32(&raw).to_be_bytes());

    let mut png = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&w.to_be_bytes());
    ihdr.extend_from_slice(&h.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
    chunk(&mut png, b"IHDR", &ihdr);
    chunk(&mut png, b"IDAT", &zlib);
    chunk(&mut png, b"IEND", &[]);
    std::fs::write(path, png).expect("write png");
}
