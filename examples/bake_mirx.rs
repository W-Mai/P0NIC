//! Bake pixel-art material & logo sheets into native `.mirx` indexed-palette
//! assets under `assets/materials/`.
//!
//! Usage:
//!   cargo run --example bake_mirx -- --logo <logo.jpg|png|bmp> --atlas <atlas.jpg|png|bmp> [--out assets/materials]
//!
//! Zero extra crate dependencies: decodes JPEG/PNG via macOS `sips` (or reads
//! uncompressed 24/32-bit BMP directly), segments/downsamples/quantizes into
//! 16-color `I4` palettes, and writes spec-compliant `.mirx` containers using
//! `mirx::Document`.

use std::collections::{HashMap, VecDeque};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use mirx::document::EncodeOptions;
use mirx::image::{ColorDescription, RawImageAsset, SampleLayout, SurfaceDescriptor};

type Rgb = [u8; 3];
type Rgba = [u8; 4];

fn main() {
    let mut logo_path: Option<PathBuf> = None;
    let mut atlas_path: Option<PathBuf> = None;
    let mut tower_floors_path: Option<PathBuf> = None;
    let mut bake_icons = false;
    let mut preview_icons: Option<PathBuf> = None;
    let mut out_dir = PathBuf::from("assets/materials");

    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--logo" => logo_path = args.next().map(PathBuf::from),
            "--atlas" => atlas_path = args.next().map(PathBuf::from),
            "--tower-floors" => tower_floors_path = args.next().map(PathBuf::from),
            "--bake-icons" => bake_icons = true,
            "--preview-icons" => preview_icons = args.next().map(PathBuf::from),
            "--out" => {
                if let Some(p) = args.next() {
                    out_dir = PathBuf::from(p);
                }
            }
            "-h" | "--help" => {
                eprintln!(
                    "Usage: cargo run --example bake_mirx -- [--logo <path>] [--atlas <path>] [--tower-floors <path>] [--bake-icons] [--preview-icons <bmp>] [--out assets/materials]"
                );
                return;
            }
            other => {
                eprintln!("Unknown argument: {other}");
                std::process::exit(2);
            }
        }
    }

    if logo_path.is_none() && atlas_path.is_none() && tower_floors_path.is_none() && !bake_icons {
        eprintln!("Error: pass at least one of --logo, --atlas, --tower-floors, or --bake-icons.");
        std::process::exit(2);
    }

    fs::create_dir_all(&out_dir).expect("create output directory");

    if let Some(logo_path) = logo_path {
        let logo_bytes = bake_logo_mirx(&logo_path);
        let logo_out = out_dir.join("title_logo.mirx");
        fs::write(&logo_out, &logo_bytes).expect("write title_logo.mirx");
        println!("Wrote {} ({} bytes)", logo_out.display(), logo_bytes.len());
    }

    if let Some(atlas_path) = atlas_path {
        let (floor_bytes, ui_metal_bytes) = bake_atlas_mirx(&atlas_path);
        let floor_out = out_dir.join("floor_tiles.mirx");
        fs::write(&floor_out, &floor_bytes).expect("write floor_tiles.mirx");
        println!(
            "Wrote {} ({} bytes)",
            floor_out.display(),
            floor_bytes.len()
        );

        let metal_out = out_dir.join("ui_metal.mirx");
        fs::write(&metal_out, &ui_metal_bytes).expect("write ui_metal.mirx");
        println!(
            "Wrote {} ({} bytes)",
            metal_out.display(),
            ui_metal_bytes.len()
        );
    }

    if let Some(tower_floors_path) = tower_floors_path {
        let tower_bytes = bake_tower_floors_mirx(&tower_floors_path);
        let tower_out = out_dir.join("tower_floors.mirx");
        fs::write(&tower_out, &tower_bytes).expect("write tower_floors.mirx");
        println!(
            "Wrote {} ({} bytes)",
            tower_out.display(),
            tower_bytes.len()
        );
    }

    if bake_icons {
        let (icons_bytes, preview_rgba) = bake_tech_icons_mirx();
        let icons_out = out_dir.join("tech_icons.mirx");
        fs::write(&icons_out, &icons_bytes).expect("write tech_icons.mirx");
        println!(
            "Wrote {} ({} bytes)",
            icons_out.display(),
            icons_bytes.len()
        );
        if let Some(preview_path) = preview_icons {
            write_bmp_rgba(
                &preview_path,
                preview_rgba.0,
                preview_rgba.1,
                &preview_rgba.2,
            );
            println!("Wrote preview {}", preview_path.display());
        }
    }
}

fn load_rgb(path: &Path) -> (usize, usize, Vec<Rgb>) {
    let bmp_bytes = if path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("bmp"))
    {
        fs::read(path).expect("read BMP")
    } else {
        let tmp = env::temp_dir().join(format!("p0nic_bake_{}.bmp", std::process::id()));
        let status = Command::new("sips")
            .args(["-s", "format", "bmp"])
            .arg(path)
            .arg("--out")
            .arg(&tmp)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .expect("run sips to decode image");
        assert!(status.success(), "sips failed to decode {}", path.display());
        let bytes = fs::read(&tmp).expect("read temporary BMP");
        let _ = fs::remove_file(&tmp);
        bytes
    };

    assert!(
        bmp_bytes.len() >= 54 && &bmp_bytes[0..2] == b"BM",
        "invalid BMP"
    );
    let pixel_offset = u32::from_le_bytes(bmp_bytes[10..14].try_into().unwrap()) as usize;
    let width = i32::from_le_bytes(bmp_bytes[18..22].try_into().unwrap()) as usize;
    let raw_height = i32::from_le_bytes(bmp_bytes[22..26].try_into().unwrap());
    let bpp = u16::from_le_bytes(bmp_bytes[28..30].try_into().unwrap());
    assert!(bpp == 24 || bpp == 32, "unsupported BMP bpp={bpp}");
    let height = raw_height.unsigned_abs() as usize;
    let top_down = raw_height < 0;
    let bytes_per_px = usize::from(bpp / 8);
    let row_stride = (width * bytes_per_px).div_ceil(4) * 4;

    let mut pixels = vec![[0u8; 3]; width * height];
    for y in 0..height {
        let src_y = if top_down { y } else { height - 1 - y };
        let row_off = pixel_offset + src_y * row_stride;
        let dst_off = y * width;
        for x in 0..width {
            let i = row_off + x * bytes_per_px;
            pixels[dst_off + x] = [bmp_bytes[i + 2], bmp_bytes[i + 1], bmp_bytes[i]];
        }
    }
    (width, height, pixels)
}

fn crop_rgb(
    w: usize,
    px: &[Rgb],
    x0: usize,
    y0: usize,
    x1: usize,
    y1: usize,
) -> (usize, usize, Vec<Rgb>) {
    let cw = x1 - x0;
    let ch = y1 - y0;
    let mut out = Vec::with_capacity(cw * ch);
    for y in y0..y1 {
        let row = y * w;
        out.extend_from_slice(&px[row + x0..row + x1]);
    }
    (cw, ch, out)
}

fn downsample_rgba(
    sw: usize,
    sh: usize,
    px: &[Rgba],
    dw: usize,
    dh: usize,
    alpha_cut: Option<u8>,
) -> Vec<Rgba> {
    let mut out = Vec::with_capacity(dw * dh);
    for dy in 0..dh {
        let sy0 = (dy * sh) / dh;
        let sy1 = (((dy + 1) * sh) / dh).max(sy0 + 1);
        for dx in 0..dw {
            let sx0 = (dx * sw) / dw;
            let sx1 = (((dx + 1) * sw) / dw).max(sx0 + 1);
            let (mut rs, mut gs, mut bs, mut as_, mut ws, mut cnt) =
                (0u64, 0u64, 0u64, 0u64, 0u64, 0u64);
            for sy in sy0..sy1 {
                let row = sy * sw;
                for sx in sx0..sx1 {
                    let [r, g, b, a] = px[row + sx];
                    cnt += 1;
                    as_ += u64::from(a);
                    if a > 0 {
                        let wa = u64::from(a);
                        rs += u64::from(r) * wa;
                        gs += u64::from(g) * wa;
                        bs += u64::from(b) * wa;
                        ws += wa;
                    }
                }
            }
            let mut avg_a = (as_ / cnt.max(1)) as u8;
            if let Some(cut) = alpha_cut {
                avg_a = if avg_a >= cut { 255 } else { 0 };
            }
            if ws == 0 || avg_a == 0 {
                out.push([0, 0, 0, 0]);
            } else {
                out.push([(rs / ws) as u8, (gs / ws) as u8, (bs / ws) as u8, avg_a]);
            }
        }
    }
    out
}

fn quantize_palette(samples: &[Rgba], k: usize, reserve_transparent: bool) -> Vec<Rgba> {
    let opaque: Vec<Rgba> = samples
        .iter()
        .copied()
        .filter(|c| !reserve_transparent || c[3] > 0)
        .collect();
    let target_k = if reserve_transparent { k - 1 } else { k };
    if opaque.is_empty() {
        return vec![[0, 0, 0, 0]; k];
    }

    let mut buckets: Vec<Vec<Rgba>> = vec![opaque.clone()];
    while buckets.len() < target_k {
        let mut best_idx = None;
        let mut best_span = 0i32;
        let mut best_ch = 0usize;
        for (idx, b) in buckets.iter().enumerate() {
            if b.len() <= 1 {
                continue;
            }
            for ch in 0..4 {
                let mut lo = 255u8;
                let mut hi = 0u8;
                for c in b {
                    lo = lo.min(c[ch]);
                    hi = hi.max(c[ch]);
                }
                let span = i32::from(hi) - i32::from(lo);
                if span > best_span {
                    best_span = span;
                    best_idx = Some(idx);
                    best_ch = ch;
                }
            }
        }
        let Some(idx) = best_idx else { break };
        if best_span <= 0 {
            break;
        }
        let mut bucket = buckets.remove(idx);
        bucket.sort_unstable_by_key(|c| c[best_ch]);
        let mid = bucket.len() / 2;
        let right = bucket.split_off(mid);
        buckets.push(bucket);
        buckets.push(right);
    }

    let mut centroids: Vec<Rgba> = buckets
        .iter()
        .map(|b| {
            let n = b.len() as u64;
            let (mut r, mut g, mut bl, mut a) = (0u64, 0u64, 0u64, 0u64);
            for c in b {
                r += u64::from(c[0]);
                g += u64::from(c[1]);
                bl += u64::from(c[2]);
                a += u64::from(c[3]);
            }
            [(r / n) as u8, (g / n) as u8, (bl / n) as u8, (a / n) as u8]
        })
        .collect();

    let step = (opaque.len() / 6000).max(1);
    let sub: Vec<Rgba> = opaque.iter().step_by(step).copied().collect();
    for _ in 0..6 {
        let mut sums = vec![[0u64; 5]; centroids.len()];
        for c in &sub {
            let mut best_i = 0usize;
            let mut best_d = u64::MAX;
            for (i, cen) in centroids.iter().enumerate() {
                let dr = i64::from(c[0]) - i64::from(cen[0]);
                let dg = i64::from(c[1]) - i64::from(cen[1]);
                let db = i64::from(c[2]) - i64::from(cen[2]);
                let da = i64::from(c[3]) - i64::from(cen[3]);
                let d = (dr * dr + dg * dg + db * db + da * da * 2) as u64;
                if d < best_d {
                    best_d = d;
                    best_i = i;
                }
            }
            let s = &mut sums[best_i];
            s[0] += u64::from(c[0]);
            s[1] += u64::from(c[1]);
            s[2] += u64::from(c[2]);
            s[3] += u64::from(c[3]);
            s[4] += 1;
        }
        for (i, s) in sums.iter().enumerate() {
            let count = s[4];
            if let (Some(r), Some(g), Some(b), Some(a)) = (
                s[0].checked_div(count),
                s[1].checked_div(count),
                s[2].checked_div(count),
                s[3].checked_div(count),
            ) {
                centroids[i] = [r as u8, g as u8, b as u8, a as u8];
            }
        }
    }

    let mut palette = Vec::with_capacity(k);
    if reserve_transparent {
        palette.push([0, 0, 0, 0]);
    }
    palette.extend(centroids);
    while palette.len() < k {
        palette.push(*palette.last().unwrap_or(&[0, 0, 0, 0]));
    }
    palette.truncate(k);
    palette
}

fn map_to_palette(px: &[Rgba], palette: &[Rgba], reserve_transparent: bool) -> Vec<u8> {
    let start = usize::from(reserve_transparent);
    let mut cache: HashMap<Rgba, u8> = HashMap::new();
    let mut out = Vec::with_capacity(px.len());
    for &c in px {
        if reserve_transparent && c[3] == 0 {
            out.push(0);
            continue;
        }
        if let Some(&hit) = cache.get(&c) {
            out.push(hit);
            continue;
        }
        let mut best_i = start;
        let mut best_d = u64::MAX;
        for (i, cen) in palette.iter().enumerate().skip(start) {
            let dr = i64::from(c[0]) - i64::from(cen[0]);
            let dg = i64::from(c[1]) - i64::from(cen[1]);
            let db = i64::from(c[2]) - i64::from(cen[2]);
            let da = i64::from(c[3]) - i64::from(cen[3]);
            let d = (dr * dr + dg * dg + db * db + da * da * 2) as u64;
            if d < best_d {
                best_d = d;
                best_i = i;
            }
        }
        let idx = best_i as u8;
        cache.insert(c, idx);
        out.push(idx);
    }
    out
}

/// Pack 4-bit palette indices MSB-first per row (`mirx` `SampleLayout::I4` order).
fn pack_i4_msb(indices: &[u8], width: usize, height: usize) -> Vec<u8> {
    let stride = width.div_ceil(2);
    let mut out = vec![0u8; stride * height];
    for y in 0..height {
        let src_row = y * width;
        let dst_row = y * stride;
        for x in 0..width {
            let v = indices[src_row + x] & 0x0F;
            let byte = &mut out[dst_row + x / 2];
            if x % 2 == 0 {
                *byte |= v << 4;
            } else {
                *byte |= v;
            }
        }
    }
    out
}

fn palette_bytes(pal: &[Rgba]) -> Vec<u8> {
    let mut out = Vec::with_capacity(pal.len() * 4);
    for c in pal {
        out.extend_from_slice(c);
    }
    out
}

/// Bake the 5 separated 3D glyphs (`P`, `⊗`, `N`, `I`, `C`) into a single
/// multi-chunk `.mirx` container, each glyph stored as `SampleLayout::I4` with
/// its own 16-color inline RGBA color table (index 0 = transparent).
fn bake_logo_mirx(path: &Path) -> Vec<u8> {
    let (w, h, px) = load_rgb(path);
    let is_bg = |rgb: Rgb| rgb[0] < 16 && rgb[1] < 16 && rgb[2] < 16;

    let mut bg = vec![false; w * h];
    let mut q: VecDeque<(usize, usize)> = VecDeque::new();
    for x in 0..w {
        for y in [0, h - 1] {
            let idx = y * w + x;
            if is_bg(px[idx]) && !bg[idx] {
                bg[idx] = true;
                q.push_back((x, y));
            }
        }
    }
    for y in 0..h {
        for x in [0, w - 1] {
            let idx = y * w + x;
            if is_bg(px[idx]) && !bg[idx] {
                bg[idx] = true;
                q.push_back((x, y));
            }
        }
    }
    while let Some((cx, cy)) = q.pop_front() {
        let neighbors = [
            (cx.wrapping_sub(1), cy),
            (cx + 1, cy),
            (cx, cy.wrapping_sub(1)),
            (cx, cy + 1),
        ];
        for (nx, ny) in neighbors {
            if nx < w && ny < h {
                let idx = ny * w + nx;
                if !bg[idx] && is_bg(px[idx]) {
                    bg[idx] = true;
                    q.push_back((nx, ny));
                }
            }
        }
    }

    let rgba: Vec<Rgba> = (0..w * h)
        .map(|i| {
            if bg[i] || (px[i][0] < 10 && px[i][1] < 10 && px[i][2] < 10) {
                [0, 0, 0, 0]
            } else {
                [px[i][0], px[i][1], px[i][2], 255]
            }
        })
        .collect();

    let y0 = (0..h)
        .find(|&y| (0..w).any(|x| rgba[y * w + x][3] > 0))
        .expect("logo top bound");
    let y1 = (0..h)
        .rev()
        .find(|&y| (0..w).any(|x| rgba[y * w + x][3] > 0))
        .expect("logo bottom bound")
        + 1;

    let mut spans = Vec::new();
    let mut in_span = false;
    let mut sx = 0usize;
    for x in 0..w {
        let has = (y0..y1).any(|y| rgba[y * w + x][3] > 0);
        if has && !in_span {
            sx = x;
            in_span = true;
        } else if !has && in_span {
            if x - sx >= 20 {
                spans.push((sx, x));
            }
            in_span = false;
        }
    }
    if in_span && w - sx >= 20 {
        spans.push((sx, w));
    }
    assert_eq!(
        spans.len(),
        5,
        "expected 5 separated logo glyphs, found {}",
        spans.len()
    );

    let target_h = 56usize;
    let src_h = y1 - y0;
    let mut doc = mirx::Document::new();
    let mut primary = None;

    for (gx0, gx1) in spans {
        let gw = gx1 - gx0;
        let mut sub = Vec::with_capacity(gw * src_h);
        for y in y0..y1 {
            sub.extend_from_slice(&rgba[y * w + gx0..y * w + gx1]);
        }
        // Round to even width so every I4 scanline packs cleanly on byte boundaries.
        let dw = ((((gw * target_h) as f64 / src_h as f64).round() as usize).max(16) + 1) & !1;
        let ds = downsample_rgba(gw, src_h, &sub, dw, target_h, Some(110));
        let pal = quantize_palette(&ds, 16, true);
        let indices = map_to_palette(&ds, &pal, true);
        let packed = pack_i4_msb(&indices, dw, target_h);
        let pal_raw = palette_bytes(&pal);

        let desc = SurfaceDescriptor::new(
            dw as u32,
            target_h as u32,
            SampleLayout::I4,
            ColorDescription::SRGB,
        )
        .expect("logo surface descriptor");
        let chunk = doc
            .push_image(&RawImageAsset::new(desc, &[&packed]).with_color_table(&pal_raw))
            .expect("push logo glyph image");
        if primary.is_none() {
            primary = Some(chunk);
        }
    }

    if let Some(p) = primary {
        doc.set_primary(p).expect("set primary chunk");
    }
    doc.encode(&EncodeOptions::new()).expect("encode logo mirx")
}

/// Bake 8 stone floor tiles (`48×384` vertical strip, `I4`) and 1 brushed
/// gunmetal UI micro-texture (`128×64`, `I4`) as native `.mirx` files.
fn bake_atlas_mirx(path: &Path) -> (Vec<u8>, Vec<u8>) {
    let (w, h, px) = load_rgb(path);
    let hw = w / 2;
    let hh = h / 2;

    // 1. Eight 48x48 stone floor tiles stacked vertically into one 48x384 I4 strip.
    let qw = w / 4;
    let qh = hh / 2;
    let mut strip_rgba: Vec<Rgba> = Vec::with_capacity(48 * 48 * 8);
    for row in 0..2 {
        for col in 0..4 {
            let (cw, ch, sub) =
                crop_rgb(w, &px, col * qw, row * qh, (col + 1) * qw, (row + 1) * qh);
            let rgba: Vec<Rgba> = sub.into_iter().map(|[r, g, b]| [r, g, b, 255]).collect();
            let ds = downsample_rgba(cw, ch, &rgba, 48, 48, None);
            strip_rgba.extend_from_slice(&ds);
        }
    }
    let floor_pal = quantize_palette(&strip_rgba, 16, false);
    let floor_idx = map_to_palette(&strip_rgba, &floor_pal, false);
    let floor_packed = pack_i4_msb(&floor_idx, 48, 48 * 8);
    let floor_pal_raw = palette_bytes(&floor_pal);

    let floor_desc =
        SurfaceDescriptor::new(48, 48 * 8, SampleLayout::I4, ColorDescription::SRGB).unwrap();
    let mut floor_doc = mirx::Document::new();
    let floor_chunk = floor_doc
        .push_image(
            &RawImageAsset::new(floor_desc, &[&floor_packed]).with_color_table(&floor_pal_raw),
        )
        .unwrap();
    floor_doc.set_primary(floor_chunk).unwrap();
    let floor_bytes = floor_doc.encode(&EncodeOptions::new()).unwrap();

    // 2. Brushed gunmetal UI overlay (bottom-right quadrant -> 128x64 I4 delta overlay).
    let (cw0, ch0, sub0) = crop_rgb(w, &px, hw, hh, w, h);
    let (mx, my) = (cw0 / 25, ch0 / 25);
    let (cw, ch, sub) = crop_rgb(cw0, &sub0, mx, my, cw0 - mx, ch0 - my);

    let n = sub.len() as f64;
    let mean_r = sub.iter().map(|c| f64::from(c[0])).sum::<f64>() / n;
    let mean_g = sub.iter().map(|c| f64::from(c[1])).sum::<f64>() / n;
    let mean_b = sub.iter().map(|c| f64::from(c[2])).sum::<f64>() / n;
    let mean_l = 0.299 * mean_r + 0.587 * mean_g + 0.114 * mean_b;

    let ui_rgba: Vec<Rgba> = sub
        .iter()
        .map(|&[r, g, b]| {
            let luma = 0.299 * f64::from(r) + 0.587 * f64::from(g) + 0.114 * f64::from(b);
            let delta = luma - mean_l;
            if delta >= 0.0 {
                [238, 234, 255, (delta * 1.15).min(26.0) as u8]
            } else {
                [6, 5, 16, ((-delta) * 1.3).min(30.0) as u8]
            }
        })
        .collect();
    let ui_ds = downsample_rgba(cw, ch, &ui_rgba, 128, 64, None);
    let mut feathered = Vec::with_capacity(128 * 64);
    for y in 0..64 {
        let ey = y.min(63 - y).min(3);
        for x in 0..128 {
            let ex = x.min(127 - x).min(3);
            let [r, g, b, a] = ui_ds[y * 128 + x];
            let ew = (ex * ey).min(9);
            feathered.push([r, g, b, ((usize::from(a) * ew) / 9) as u8]);
        }
    }
    let ui_pal = quantize_palette(&feathered, 16, true);
    let ui_idx = map_to_palette(&feathered, &ui_pal, true);
    let ui_packed = pack_i4_msb(&ui_idx, 128, 64);
    let ui_pal_raw = palette_bytes(&ui_pal);

    let ui_desc =
        SurfaceDescriptor::new(128, 64, SampleLayout::I4, ColorDescription::SRGB).unwrap();
    let mut ui_doc = mirx::Document::new();
    let ui_chunk = ui_doc
        .push_image(&RawImageAsset::new(ui_desc, &[&ui_packed]).with_color_table(&ui_pal_raw))
        .unwrap();
    ui_doc.set_primary(ui_chunk).unwrap();
    let ui_bytes = ui_doc.encode(&EncodeOptions::new()).unwrap();

    (floor_bytes, ui_bytes)
}

/// Bake 6 Tower of Crunch floor themes (`1F..4F, 5F Nasdaq, 404 Void`) from a
/// 3×2 grid texture sheet into a 6-chunk `.mirx` file (`tower_floors.mirx`).
/// Each floor chunk is a `48 × 192` `I4` vertical strip of 4 seamless `48×48`
/// tile variants with its own dedicated 16-color palette.
fn bake_tower_floors_mirx(path: &Path) -> Vec<u8> {
    let (w, h, px) = load_rgb(path);
    let cell_w = w / 3;
    let cell_h = h / 2;
    let mut doc = mirx::Document::new();
    let mut primary = None;

    for row in 0..2 {
        for col in 0..3 {
            let x0 = col * cell_w;
            let y0 = row * cell_h;
            // Trim 1.5% outer margin per cell to prevent adjacent-biome bleed
            let mx = (cell_w / 64).max(2);
            let my = (cell_h / 64).max(2);
            let inner_w = cell_w - mx * 2;
            let inner_h = cell_h - my * 2;
            let sub_w = inner_w / 2;
            let sub_h = inner_h / 2;

            let mut strip_rgba: Vec<Rgba> = Vec::with_capacity(48 * 48 * 4);
            for sr in 0..2 {
                for sc in 0..2 {
                    let sx0 = x0 + mx + sc * sub_w;
                    let sy0 = y0 + my + sr * sub_h;
                    let (cw, ch, sub) = crop_rgb(w, &px, sx0, sy0, sx0 + sub_w, sy0 + sub_h);
                    let rgba: Vec<Rgba> = sub.into_iter().map(|[r, g, b]| [r, g, b, 255]).collect();
                    let ds = downsample_rgba(cw, ch, &rgba, 48, 48, None);
                    strip_rgba.extend_from_slice(&ds);
                }
            }
            let pal = quantize_palette(&strip_rgba, 16, false);
            let idx = map_to_palette(&strip_rgba, &pal, false);
            let packed = pack_i4_msb(&idx, 48, 48 * 4);
            let pal_raw = palette_bytes(&pal);
            let desc = SurfaceDescriptor::new(48, 48 * 4, SampleLayout::I4, ColorDescription::SRGB)
                .expect("tower floor descriptor");
            let chunk = doc
                .push_image(&RawImageAsset::new(desc, &[&packed]).with_color_table(&pal_raw))
                .expect("push tower floor chunk");
            if primary.is_none() {
                primary = Some(chunk);
            }
        }
    }
    if let Some(p) = primary {
        doc.set_primary(p).expect("set primary tower floor chunk");
    }
    doc.encode(&EncodeOptions::new())
        .expect("encode tower_floors.mirx")
}

// ---------------------------------------------------------------------------
// Crisp 24x24 16-bit Pixel-Art Icon Synthesizer (30 Icons -> tech_icons.mirx)
// Chunks 0..16  : MiddlewareId (16)
// Chunks 16..22 : ActiveArtifactId (6)
// Chunks 22..30 : HotfixMacroId (8)
// ---------------------------------------------------------------------------

const ICON_SIZE: usize = 24;

struct IconCanvas {
    px: [Rgba; ICON_SIZE * ICON_SIZE],
}

impl IconCanvas {
    fn new() -> Self {
        Self {
            px: [[0, 0, 0, 0]; ICON_SIZE * ICON_SIZE],
        }
    }

    fn set(&mut self, x: i32, y: i32, c: Rgba) {
        if (0..ICON_SIZE as i32).contains(&x) && (0..ICON_SIZE as i32).contains(&y) {
            self.px[y as usize * ICON_SIZE + x as usize] = c;
        }
    }

    fn rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, c: Rgba) {
        for y in y0..=y1 {
            for x in x0..=x1 {
                self.set(x, y, c);
            }
        }
    }

    fn frame(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, c: Rgba) {
        for x in x0..=x1 {
            self.set(x, y0, c);
            self.set(x, y1, c);
        }
        for y in y0..=y1 {
            self.set(x0, y, c);
            self.set(x1, y, c);
        }
    }

    fn disc(&mut self, cx: i32, cy: i32, r: i32, c: Rgba) {
        let r2 = r * r;
        for y in (cy - r)..=(cy + r) {
            for x in (cx - r)..=(cx + r) {
                let dx = x - cx;
                let dy = y - cy;
                if dx * dx + dy * dy <= r2 {
                    self.set(x, y, c);
                }
            }
        }
    }

    fn ring(&mut self, cx: i32, cy: i32, r_in: i32, r_out: i32, c: Rgba) {
        let lo = r_in * r_in;
        let hi = r_out * r_out;
        for y in (cy - r_out)..=(cy + r_out) {
            for x in (cx - r_out)..=(cx + r_out) {
                let dx = x - cx;
                let dy = y - cy;
                let d2 = dx * dx + dy * dy;
                if d2 >= lo && d2 <= hi {
                    self.set(x, y, c);
                }
            }
        }
    }

    fn line(&mut self, mut x0: i32, mut y0: i32, x1: i32, y1: i32, c: Rgba) {
        let dx = (x1 - x0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let dy = -(y1 - y0).abs();
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut err = dx + dy;
        loop {
            self.set(x0, y0, c);
            if x0 == x1 && y0 == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x0 += sx;
            }
            if e2 <= dx {
                err += dx;
                y0 += sy;
            }
        }
    }

    /// Add a crisp 1px dark silhouette outline around all opaque pixels so
    /// every icon reads cleanly against dark or bright UI slots.
    fn outline(&mut self, col: Rgba) {
        let orig = self.px;
        for y in 0..ICON_SIZE as i32 {
            for x in 0..ICON_SIZE as i32 {
                if orig[y as usize * ICON_SIZE + x as usize][3] > 0 {
                    continue;
                }
                let touches = [(-1, 0), (1, 0), (0, -1), (0, 1)].iter().any(|&(dx, dy)| {
                    let nx = x + dx;
                    let ny = y + dy;
                    (0..ICON_SIZE as i32).contains(&nx)
                        && (0..ICON_SIZE as i32).contains(&ny)
                        && orig[ny as usize * ICON_SIZE + nx as usize][3] > 0
                });
                if touches {
                    self.set(x, y, col);
                }
            }
        }
    }

    /// Draw a sleek recessed dark-tech rounded badge plate behind the motif.
    fn badge(&mut self, bg: Rgba, rim: Rgba, hi: Rgba) {
        self.rect(2, 2, 21, 21, bg);
        self.frame(2, 2, 21, 21, rim);
        self.set(2, 2, [0, 0, 0, 0]);
        self.set(21, 2, [0, 0, 0, 0]);
        self.set(2, 21, [0, 0, 0, 0]);
        self.set(21, 21, [0, 0, 0, 0]);
        self.set(3, 3, rim);
        self.set(20, 3, rim);
        self.set(3, 20, rim);
        self.set(20, 20, rim);
        self.line(4, 3, 19, 3, hi);
    }
}

fn draw_tech_icon(id: usize) -> IconCanvas {
    const INK: Rgba = [12, 10, 22, 255];
    const WHITE: Rgba = [248, 252, 255, 255];
    const STEEL_DK: Rgba = [58, 66, 94, 255];
    const STEEL_HI: Rgba = [196, 212, 240, 255];
    const CYAN_DK: Rgba = [28, 118, 168, 255];
    const CYAN: Rgba = [74, 218, 255, 255];
    const CYAN_HI: Rgba = [188, 248, 255, 255];
    const VIOLET_DK: Rgba = [74, 36, 136, 255];
    const VIOLET: Rgba = [164, 96, 252, 255];
    const VIOLET_HI: Rgba = [228, 186, 255, 255];
    const GOLD_DK: Rgba = [152, 98, 26, 255];
    const GOLD: Rgba = [248, 198, 64, 255];
    const GOLD_HI: Rgba = [255, 242, 166, 255];
    const RED_DK: Rgba = [142, 32, 46, 255];
    const RED: Rgba = [244, 68, 76, 255];
    const RED_HI: Rgba = [255, 164, 152, 255];
    const ORANGE: Rgba = [252, 134, 48, 255];
    const GREEN_DK: Rgba = [36, 118, 64, 255];
    const GREEN: Rgba = [92, 232, 112, 255];
    const GREEN_HI: Rgba = [194, 255, 184, 255];
    const MAGENTA: Rgba = [244, 72, 178, 255];
    const BROWN_DK: Rgba = [86, 48, 30, 255];
    const BROWN: Rgba = [168, 104, 58, 255];

    let mut c = IconCanvas::new();
    match id {
        // --- 16 Middleware Icons ---
        // 0: RecurseProxy — glowing infinity loop chip
        0 => {
            c.badge([26, 18, 52, 255], VIOLET_DK, VIOLET);
            c.ring(8, 12, 2, 4, VIOLET);
            c.ring(15, 12, 2, 4, CYAN);
            c.ring(8, 12, 3, 3, VIOLET_HI);
            c.ring(15, 12, 3, 3, CYAN_HI);
            c.rect(11, 11, 12, 13, WHITE);
            c.set(6, 7, GOLD);
            c.set(17, 16, GOLD);
        }
        // 1: MemoryLeak — neon RAM stick dripping green memory blobs
        1 => {
            c.badge([18, 34, 24, 255], GREEN_DK, GREEN);
            c.rect(4, 5, 19, 12, GREEN_DK);
            c.frame(4, 5, 19, 12, GREEN);
            for cx in [6, 10, 14] {
                c.rect(cx, 7, cx + 2, 10, STEEL_DK);
                c.set(cx + 1, 8, GREEN_HI);
            }
            for px in (5..=18).step_by(2) {
                c.set(px, 13, GOLD);
            }
            // Glowing green leak drips
            c.rect(7, 14, 8, 17, GREEN);
            c.set(7, 18, GREEN_HI);
            c.rect(15, 14, 16, 19, GREEN);
            c.set(16, 19, WHITE);
            c.set(11, 16, GREEN);
        }
        // 2: PointerBus — cyan address arrow & 4-pin gold bus
        2 => {
            c.badge([16, 30, 52, 255], CYAN_DK, CYAN);
            c.rect(4, 10, 14, 13, CYAN_DK);
            c.line(5, 11, 16, 11, CYAN);
            c.line(5, 12, 17, 12, CYAN_HI);
            // Arrowhead
            c.line(14, 6, 19, 11, WHITE);
            c.line(14, 7, 19, 12, CYAN);
            c.line(14, 17, 19, 12, WHITE);
            c.line(14, 16, 19, 11, CYAN);
            // 4 golden bus pins
            for x in [5, 8, 11] {
                c.rect(x, 6, x + 1, 9, GOLD);
                c.rect(x, 14, x + 1, 17, GOLD);
            }
        }
        // 3: GcBlackHole — swirling dark-violet gravity vortex
        3 => {
            c.badge([20, 12, 42, 255], VIOLET_DK, MAGENTA);
            c.ring(12, 12, 6, 7, VIOLET_DK);
            c.ring(12, 12, 4, 6, VIOLET);
            c.ring(12, 12, 3, 4, MAGENTA);
            c.disc(12, 12, 3, INK);
            c.line(6, 7, 10, 9, CYAN);
            c.line(14, 15, 18, 17, CYAN);
            c.set(9, 6, WHITE);
            c.set(16, 18, VIOLET_HI);
        }
        // 4: HotReloadBeam — blazing prism focusing orange/gold laser beam
        4 => {
            c.badge([44, 20, 16, 255], RED_DK, ORANGE);
            c.rect(4, 9, 9, 14, STEEL_DK);
            c.frame(4, 9, 9, 14, STEEL_HI);
            c.rect(6, 10, 8, 13, ORANGE);
            c.rect(10, 10, 20, 13, RED);
            c.rect(10, 11, 20, 12, GOLD);
            c.line(10, 11, 20, 11, WHITE);
            c.line(15, 7, 19, 9, GOLD_HI);
            c.line(15, 16, 19, 14, GOLD_HI);
        }
        // 5: ForkThread — azure Y-splitting twin execution threads
        5 => {
            c.badge([16, 28, 54, 255], CYAN_DK, CYAN);
            c.rect(11, 12, 12, 19, CYAN);
            c.line(11, 12, 6, 7, CYAN_HI);
            c.line(12, 12, 7, 7, CYAN);
            c.line(12, 12, 17, 7, CYAN_HI);
            c.line(11, 12, 16, 7, CYAN);
            // Arrowheads
            c.rect(5, 5, 8, 6, WHITE);
            c.rect(5, 5, 6, 8, WHITE);
            c.rect(15, 5, 18, 6, WHITE);
            c.rect(17, 5, 18, 8, WHITE);
            c.disc(12, 12, 2, GOLD);
        }
        // 6: EventLoop — golden circular refresh loop with clock hand
        6 => {
            c.badge([40, 30, 14, 255], GOLD_DK, GOLD);
            c.ring(12, 12, 5, 7, GOLD);
            c.ring(12, 12, 6, 6, GOLD_HI);
            c.rect(15, 5, 19, 9, [40, 30, 14, 255]);
            // Refresh arrowhead
            c.rect(15, 6, 18, 7, WHITE);
            c.rect(17, 6, 18, 9, WHITE);
            // Clock hands inside
            c.line(12, 12, 12, 8, CYAN_HI);
            c.line(12, 12, 15, 13, CYAN);
            c.set(12, 12, WHITE);
        }
        // 7: EspressoPump — steaming golden coffee cup / booster pump
        7 => {
            c.badge([40, 22, 14, 255], BROWN_DK, GOLD);
            c.rect(6, 10, 15, 18, BROWN);
            c.frame(6, 10, 15, 18, GOLD);
            c.rect(7, 11, 14, 13, BROWN_DK);
            c.line(8, 12, 13, 12, GOLD_HI);
            // Mug handle
            c.frame(16, 11, 19, 16, GOLD);
            c.rect(16, 12, 17, 15, [40, 22, 14, 255]);
            // Rising steam curls
            c.line(8, 8, 9, 5, WHITE);
            c.line(11, 8, 12, 4, GOLD_HI);
            c.line(14, 8, 15, 5, WHITE);
        }
        // 8: CryoPipe — frosted cyan pipe elbow & crystal snowflake
        8 => {
            c.badge([14, 34, 48, 255], CYAN_DK, CYAN_HI);
            c.rect(5, 12, 14, 16, CYAN_DK);
            c.rect(10, 6, 14, 16, CYAN_DK);
            c.rect(6, 13, 13, 15, CYAN);
            c.rect(11, 7, 13, 15, CYAN);
            // Flanges
            c.rect(4, 11, 6, 17, STEEL_HI);
            c.rect(9, 5, 15, 7, STEEL_HI);
            // Snowflake crystal glint
            c.line(15, 10, 19, 10, WHITE);
            c.line(17, 8, 17, 12, WHITE);
            c.set(16, 9, CYAN_HI);
            c.set(18, 11, CYAN_HI);
        }
        // 9: OrbitMiddleware — violet nucleus + twin orbiting satellites
        9 => {
            c.badge([28, 16, 48, 255], VIOLET_DK, VIOLET_HI);
            c.ring(12, 12, 6, 7, VIOLET);
            c.disc(12, 12, 3, GOLD);
            c.set(11, 11, WHITE);
            c.disc(6, 8, 2, CYAN);
            c.set(6, 7, WHITE);
            c.disc(17, 16, 2, MAGENTA);
            c.set(17, 15, WHITE);
        }
        // 10: BountyHook — gleaming gold coin & hook
        10 => {
            c.badge([42, 30, 12, 255], GOLD_DK, GOLD_HI);
            c.disc(12, 12, 6, GOLD_DK);
            c.disc(12, 12, 5, GOLD);
            c.ring(12, 12, 4, 5, GOLD_HI);
            // Bold '$' sign
            c.line(12, 6, 12, 18, WHITE);
            c.line(10, 9, 14, 9, BROWN_DK);
            c.line(10, 12, 14, 12, BROWN_DK);
            c.line(10, 15, 14, 15, BROWN_DK);
            c.set(10, 10, BROWN_DK);
            c.set(14, 14, BROWN_DK);
        }
        // 11: DemolitionDriver — crimson C4 pack with blazing spark fuse
        11 => {
            c.badge([46, 16, 18, 255], RED_DK, RED);
            c.rect(5, 10, 17, 18, RED_DK);
            c.rect(6, 11, 16, 17, RED);
            c.rect(6, 13, 16, 15, STEEL_DK);
            c.rect(9, 12, 13, 16, GOLD);
            c.rect(10, 13, 12, 15, RED_HI);
            // Fuse wire + bright star spark
            c.line(11, 10, 14, 6, STEEL_HI);
            c.disc(16, 6, 2, ORANGE);
            c.set(16, 6, WHITE);
            c.set(18, 5, GOLD_HI);
            c.set(15, 4, GOLD_HI);
        }
        // 12: HomingRouter — emerald radar lock reticle
        12 => {
            c.badge([14, 38, 30, 255], GREEN_DK, GREEN);
            c.ring(12, 12, 5, 6, GREEN);
            c.ring(12, 12, 2, 3, GREEN_HI);
            c.line(12, 4, 12, 8, WHITE);
            c.line(12, 16, 12, 20, WHITE);
            c.line(4, 12, 8, 12, WHITE);
            c.line(16, 12, 20, 12, WHITE);
            c.set(12, 12, RED);
        }
        // 13: FlameBarrel — fiery drum topped with leaping flames
        13 => {
            c.badge([46, 20, 14, 255], RED_DK, ORANGE);
            c.rect(7, 11, 16, 19, RED_DK);
            c.rect(8, 12, 15, 18, RED);
            c.line(7, 14, 16, 14, GOLD);
            c.line(7, 17, 16, 17, GOLD);
            // Flame tongue
            c.disc(11, 9, 3, ORANGE);
            c.disc(12, 8, 2, GOLD);
            c.line(11, 5, 12, 8, WHITE);
            c.set(14, 7, ORANGE);
        }
        // 14: CritCompiler — crimson razor blade inside < > brackets
        14 => {
            c.badge([44, 14, 32, 255], RED_DK, MAGENTA);
            // Left '<' and right '>' brackets
            c.line(7, 8, 4, 12, CYAN);
            c.line(4, 12, 7, 16, CYAN);
            c.line(16, 8, 19, 12, CYAN);
            c.line(19, 12, 16, 16, CYAN);
            // Diagonal glowing crit slash
            c.line(9, 17, 15, 6, MAGENTA);
            c.line(10, 17, 15, 7, RED_HI);
            c.line(11, 16, 14, 8, WHITE);
        }
        // 15: ShieldProxy — electric cyan hexagonal firewall shield
        15 => {
            c.badge([14, 28, 48, 255], CYAN_DK, CYAN_HI);
            c.rect(7, 6, 16, 13, CYAN_DK);
            c.rect(8, 7, 15, 14, CYAN);
            c.rect(9, 14, 14, 16, CYAN);
            c.rect(10, 16, 13, 17, CYAN);
            c.rect(11, 18, 12, 18, CYAN_HI);
            c.line(11, 8, 11, 15, WHITE);
            c.line(12, 8, 12, 15, CYAN_HI);
            c.line(9, 11, 14, 11, WHITE);
        }

        // --- 6 Active Artifact Icons (16..22) ---
        // 16: CtrlZDice — glowing cyber die with crisp gold pips
        16 => {
            c.badge([16, 32, 52, 255], CYAN_DK, GOLD);
            c.rect(6, 6, 17, 17, CYAN_DK);
            c.rect(7, 7, 16, 16, CYAN);
            c.frame(6, 6, 17, 17, CYAN_HI);
            for (px, py) in [(9, 9), (14, 9), (11, 11), (12, 12), (9, 14), (14, 14)] {
                c.set(px, py, WHITE);
            }
            c.set(11, 12, GOLD);
            c.set(12, 11, GOLD);
        }
        // 17: GitRevertHourglass — violet & cyan reversing hourglass
        17 => {
            c.badge([28, 16, 52, 255], VIOLET_DK, CYAN);
            c.rect(6, 5, 17, 6, GOLD);
            c.rect(6, 17, 17, 18, GOLD);
            c.line(7, 7, 12, 12, VIOLET_HI);
            c.line(16, 7, 11, 12, VIOLET_HI);
            c.line(7, 16, 12, 11, CYAN_HI);
            c.line(16, 16, 11, 11, CYAN_HI);
            c.rect(9, 8, 14, 9, VIOLET);
            c.rect(9, 14, 14, 16, CYAN);
            c.line(11, 10, 12, 14, WHITE);
        }
        // 18: SudoRmRfTerminal — crimson root terminal prompt >_
        18 => {
            c.badge([44, 12, 18, 255], RED_DK, RED);
            c.rect(4, 5, 19, 18, INK);
            c.frame(4, 5, 19, 18, RED);
            c.rect(5, 6, 18, 8, RED_DK);
            c.set(6, 7, GOLD);
            c.set(8, 7, ORANGE);
            c.set(10, 7, GREEN);
            // Crisp >_ prompt
            c.line(7, 11, 10, 13, WHITE);
            c.line(7, 15, 10, 13, WHITE);
            c.rect(12, 15, 16, 16, GOLD_HI);
        }
        // 19: DecoyDummy — golden cyber-duck decoy with aggro waves
        19 => {
            c.badge([40, 30, 16, 255], GOLD_DK, GOLD_HI);
            c.disc(11, 15, 4, GOLD);
            c.disc(11, 9, 3, GOLD_HI);
            c.rect(14, 9, 16, 10, ORANGE);
            c.set(12, 8, INK);
            c.line(17, 6, 19, 8, CYAN);
            c.line(18, 11, 20, 13, CYAN);
        }
        // 20: RollbackShield — emerald/cyan double rewind aegis
        20 => {
            c.badge([14, 38, 36, 255], GREEN_DK, CYAN);
            c.ring(12, 12, 6, 7, CYAN);
            c.ring(12, 12, 3, 5, GREEN);
            c.disc(12, 12, 2, WHITE);
            c.rect(5, 9, 8, 10, GOLD_HI);
            c.rect(5, 9, 6, 12, GOLD_HI);
        }
        // 21: VoidProjector — violet twin-lens reality projector
        21 => {
            c.badge([26, 14, 48, 255], VIOLET_DK, CYAN);
            c.rect(4, 9, 12, 15, STEEL_DK);
            c.frame(4, 9, 12, 15, VIOLET);
            c.disc(8, 12, 2, MAGENTA);
            c.line(13, 11, 20, 6, CYAN);
            c.line(13, 12, 20, 12, CYAN_HI);
            c.line(13, 13, 20, 18, CYAN);
            c.line(14, 12, 19, 10, WHITE);
        }

        // --- 8 Hotfix Macro Icons (22..30) ---
        // 22: Kill9 — crimson crosshair execute skull
        22 => {
            c.badge([48, 12, 18, 255], RED_DK, RED_HI);
            c.disc(12, 11, 5, WHITE);
            c.rect(9, 15, 14, 18, WHITE);
            c.rect(9, 10, 10, 12, RED);
            c.rect(13, 10, 14, 12, RED);
            c.set(11, 16, INK);
            c.set(13, 16, INK);
            c.line(5, 5, 8, 8, RED);
            c.line(18, 5, 15, 8, RED);
        }
        // 23: GitCherryPick — ruby cherries on cyan git branch
        23 => {
            c.badge([20, 26, 46, 255], CYAN_DK, RED);
            c.line(12, 5, 9, 12, GREEN);
            c.line(12, 5, 15, 13, GREEN_HI);
            c.rect(11, 5, 14, 6, GREEN_HI);
            c.disc(8, 15, 3, RED);
            c.disc(15, 16, 3, RED);
            c.set(7, 14, WHITE);
            c.set(14, 15, WHITE);
        }
        // 24: Chmod777 — golden master key
        24 => {
            c.badge([40, 32, 14, 255], GOLD_DK, GOLD_HI);
            c.ring(8, 12, 2, 4, GOLD);
            c.ring(8, 12, 3, 3, GOLD_HI);
            c.rect(12, 11, 19, 13, GOLD);
            c.line(12, 11, 19, 11, WHITE);
            c.rect(15, 14, 16, 16, GOLD);
            c.rect(18, 14, 19, 17, GOLD_HI);
        }
        // 25: OomKiller — violet/gold memory lightning blast
        25 => {
            c.badge([32, 14, 52, 255], VIOLET_DK, GOLD);
            c.line(14, 4, 8, 12, GOLD);
            c.line(15, 4, 9, 12, WHITE);
            c.line(8, 12, 14, 12, GOLD_HI);
            c.line(14, 12, 9, 19, GOLD);
            c.line(15, 12, 10, 19, WHITE);
            c.set(6, 7, MAGENTA);
            c.set(17, 16, CYAN);
        }
        // 26: HotfixShield — cyan medical-cross cyber shield
        26 => {
            c.badge([14, 34, 48, 255], CYAN_DK, GREEN_HI);
            c.rect(6, 6, 17, 15, CYAN);
            c.rect(8, 15, 15, 17, CYAN);
            c.rect(10, 17, 13, 18, CYAN_HI);
            c.rect(10, 8, 13, 15, GREEN_HI);
            c.rect(8, 10, 15, 13, GREEN_HI);
            c.rect(11, 9, 12, 14, WHITE);
        }
        // 27: RefactorClean — emerald sparkle clean sweep
        27 => {
            c.badge([14, 38, 28, 255], GREEN_DK, GREEN_HI);
            // Big crisp 4-point star sparkle
            c.line(12, 5, 12, 19, GREEN_HI);
            c.line(5, 12, 19, 12, GREEN_HI);
            c.disc(12, 12, 3, GREEN);
            c.disc(12, 12, 2, WHITE);
            // Accent mini-sparkles
            c.set(7, 7, GOLD_HI);
            c.set(17, 7, CYAN_HI);
            c.set(17, 17, GOLD_HI);
            c.set(7, 17, CYAN_HI);
        }
        // 28: SudoSu — regal golden root crown
        28 => {
            c.badge([44, 28, 14, 255], GOLD_DK, GOLD_HI);
            c.rect(5, 13, 18, 17, GOLD);
            c.rect(6, 16, 17, 17, GOLD_DK);
            c.line(5, 13, 5, 8, GOLD_HI);
            c.line(6, 13, 9, 10, GOLD);
            c.line(11, 13, 12, 7, GOLD_HI);
            c.line(12, 13, 15, 10, GOLD);
            c.line(18, 13, 18, 8, GOLD_HI);
            c.set(5, 7, RED);
            c.set(12, 6, CYAN_HI);
            c.set(18, 7, RED);
            c.set(9, 14, WHITE);
            c.set(14, 14, WHITE);
        }
        // 29: DockerComposeUp — cerulean cargo whale with stacked containers
        _ => {
            c.badge([14, 28, 52, 255], CYAN_DK, CYAN_HI);
            // Stacked shipping containers
            c.rect(7, 7, 9, 9, ORANGE);
            c.rect(10, 7, 12, 9, GOLD);
            c.rect(7, 10, 9, 11, CYAN_HI);
            c.rect(10, 10, 12, 11, GREEN);
            c.rect(13, 10, 15, 11, MAGENTA);
            // Whale body + tail
            c.rect(5, 12, 16, 16, CYAN);
            c.rect(6, 16, 14, 17, CYAN_DK);
            c.rect(17, 11, 19, 14, CYAN_HI);
            c.set(8, 14, INK);
        }
    }
    c.outline(INK);
    c
}

/// Bake all 30 pixel-art icons (`24×24`, `I4`) into a multi-chunk `.mirx` file
/// (`tech_icons.mirx`) and also return a 4× zoomed 6×5 RGBA preview grid.
fn bake_tech_icons_mirx() -> (Vec<u8>, (usize, usize, Vec<Rgba>)) {
    const TOTAL: usize = 30;
    let mut doc = mirx::Document::new();
    let mut primary = None;

    let cols = 6usize;
    let rows = 5usize;
    let scale = 4usize;
    let cell = ICON_SIZE * scale + 8;
    let pw = cols * cell + 8;
    let ph = rows * cell + 8;
    let mut preview = vec![[18, 16, 30, 255]; pw * ph];

    for id in 0..TOTAL {
        let icon = draw_tech_icon(id);
        let pal = quantize_palette(&icon.px, 16, true);
        let idx = map_to_palette(&icon.px, &pal, true);
        let packed = pack_i4_msb(&idx, ICON_SIZE, ICON_SIZE);
        let pal_raw = palette_bytes(&pal);
        let desc = SurfaceDescriptor::new(
            ICON_SIZE as u32,
            ICON_SIZE as u32,
            SampleLayout::I4,
            ColorDescription::SRGB,
        )
        .expect("icon surface descriptor");
        let chunk = doc
            .push_image(&RawImageAsset::new(desc, &[&packed]).with_color_table(&pal_raw))
            .expect("push tech icon chunk");
        if primary.is_none() {
            primary = Some(chunk);
        }

        // Paint decoded quantized result into preview grid at 4x nearest-neighbor
        let col = id % cols;
        let row = id / cols;
        let ox = 8 + col * cell;
        let oy = 8 + row * cell;
        for y in 0..ICON_SIZE {
            for x in 0..ICON_SIZE {
                let c = pal[usize::from(idx[y * ICON_SIZE + x])];
                if c[3] == 0 {
                    continue;
                }
                for dy in 0..scale {
                    for dx in 0..scale {
                        preview[(oy + y * scale + dy) * pw + (ox + x * scale + dx)] = c;
                    }
                }
            }
        }
    }
    if let Some(p) = primary {
        doc.set_primary(p).expect("set primary icon chunk");
    }
    let bytes = doc
        .encode(&EncodeOptions::new())
        .expect("encode tech_icons.mirx");
    (bytes, (pw, ph, preview))
}

fn write_bmp_rgba(path: &Path, w: usize, h: usize, px: &[Rgba]) {
    let row_stride = (w * 3).div_ceil(4) * 4;
    let img_size = row_stride * h;
    let file_size = 54 + img_size;
    let mut out = Vec::with_capacity(file_size);
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&(file_size as u32).to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&54u32.to_le_bytes());
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&(w as i32).to_le_bytes());
    out.extend_from_slice(&(h as i32).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&24u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&(img_size as u32).to_le_bytes());
    out.extend_from_slice(&2835u32.to_le_bytes());
    out.extend_from_slice(&2835u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    for y in (0..h).rev() {
        for x in 0..w {
            let [r, g, b, _] = px[y * w + x];
            out.push(b);
            out.push(g);
            out.push(r);
        }
        out.resize(out.len() + row_stride - w * 3, 0);
    }
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    fs::write(path, out).expect("write preview BMP");
}
