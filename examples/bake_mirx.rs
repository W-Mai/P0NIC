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
    let mut out_dir = PathBuf::from("assets/materials");

    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--logo" => logo_path = args.next().map(PathBuf::from),
            "--atlas" => atlas_path = args.next().map(PathBuf::from),
            "--out" => {
                if let Some(p) = args.next() {
                    out_dir = PathBuf::from(p);
                }
            }
            "-h" | "--help" => {
                eprintln!(
                    "Usage: cargo run --example bake_mirx -- --logo <path> --atlas <path> [--out assets/materials]"
                );
                return;
            }
            other => {
                eprintln!("Unknown argument: {other}");
                std::process::exit(2);
            }
        }
    }

    let (Some(logo_path), Some(atlas_path)) = (logo_path, atlas_path) else {
        eprintln!(
            "Error: both --logo <path> and --atlas <path> are required.\n\
             Usage: cargo run --example bake_mirx -- --logo <path> --atlas <path> [--out assets/materials]"
        );
        std::process::exit(2);
    };

    fs::create_dir_all(&out_dir).expect("create output directory");

    let logo_bytes = bake_logo_mirx(&logo_path);
    let logo_out = out_dir.join("title_logo.mirx");
    fs::write(&logo_out, &logo_bytes).expect("write title_logo.mirx");
    println!("Wrote {} ({} bytes)", logo_out.display(), logo_bytes.len());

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
