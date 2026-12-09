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
    let mut bake_all_pixel = false;
    let mut preview_icons: Option<PathBuf> = None;
    let mut preview_pixel: Option<PathBuf> = None;
    let mut out_dir = PathBuf::from("assets/materials");

    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--logo" => logo_path = args.next().map(PathBuf::from),
            "--atlas" => atlas_path = args.next().map(PathBuf::from),
            "--tower-floors" => tower_floors_path = args.next().map(PathBuf::from),
            "--bake-icons" => bake_icons = true,
            "--bake-all-pixel" => bake_all_pixel = true,
            "--preview-icons" => preview_icons = args.next().map(PathBuf::from),
            "--preview-pixel" => preview_pixel = args.next().map(PathBuf::from),
            "--out" => {
                if let Some(p) = args.next() {
                    out_dir = PathBuf::from(p);
                }
            }
            "-h" | "--help" => {
                eprintln!(
                    "Usage: cargo run --example bake_mirx -- [--logo <path>] [--atlas <path>] [--tower-floors <path>] [--bake-icons] [--bake-all-pixel] [--preview-icons <bmp>] [--preview-pixel <bmp>] [--out assets/materials]"
                );
                return;
            }
            other => {
                eprintln!("Unknown argument: {other}");
                std::process::exit(2);
            }
        }
    }

    if logo_path.is_none()
        && atlas_path.is_none()
        && tower_floors_path.is_none()
        && !bake_icons
        && !bake_all_pixel
    {
        eprintln!(
            "Error: pass at least one of --logo, --atlas, --tower-floors, --bake-icons, or --bake-all-pixel."
        );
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

    if bake_all_pixel {
        let floor_bytes = bake_pixel_classic_floors_mirx();
        let floor_out = out_dir.join("floor_tiles.mirx");
        fs::write(&floor_out, &floor_bytes).expect("write floor_tiles.mirx");
        println!(
            "Wrote {} ({} bytes)",
            floor_out.display(),
            floor_bytes.len()
        );

        let tower_bytes = bake_pixel_tower_floors_mirx();
        let tower_out = out_dir.join("tower_floors.mirx");
        fs::write(&tower_out, &tower_bytes).expect("write tower_floors.mirx");
        println!(
            "Wrote {} ({} bytes)",
            tower_out.display(),
            tower_bytes.len()
        );

        let chrome_bytes = bake_ui_chrome_mirx();
        let chrome_out = out_dir.join("ui_chrome.mirx");
        fs::write(&chrome_out, &chrome_bytes).expect("write ui_chrome.mirx");
        println!(
            "Wrote {} ({} bytes)",
            chrome_out.display(),
            chrome_bytes.len()
        );

        let walls_bytes = bake_tower_walls_mirx();
        let walls_out = out_dir.join("tower_walls.mirx");
        fs::write(&walls_out, &walls_bytes).expect("write tower_walls.mirx");
        println!(
            "Wrote {} ({} bytes)",
            walls_out.display(),
            walls_bytes.len()
        );

        let (fx_bytes, preview_rgba) = bake_pixel_fx_mirx();
        let fx_out = out_dir.join("pixel_fx.mirx");
        fs::write(&fx_out, &fx_bytes).expect("write pixel_fx.mirx");
        println!("Wrote {} ({} bytes)", fx_out.display(), fx_bytes.len());

        if let Some(preview_path) = preview_pixel {
            write_bmp_rgba(
                &preview_path,
                preview_rgba.0,
                preview_rgba.1,
                &preview_rgba.2,
            );
            println!("Wrote pixel preview {}", preview_path.display());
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

// ===========================================================================
// 16-Bit Pixel-Art Asset Synthesizers (Zero Blurry JPEG Downsampling!)
// Produces crisp I4 `.mirx` textures aligned with P0NIC's 2x voxel grid:
//   - floor_tiles.mirx  (8 x 48x48 classic cyber-slate slabs)
//   - tower_floors.mirx (7 floors x 4 variants x 48x48 themed office floors)
//   - ui_chrome.mirx    (4 seamless 1:1 tiled UI steel/PCB/hazard/gold plates)
//   - tower_walls.mirx  (12 x 32x32 architectural walls, roofs, glass & gates)
//   - pixel_fx.mirx     (26 crisp dark-outlined pickups, bullets, explosions,
//                        organic dithered puddles, craters & hit sparks)
// ===========================================================================

const BAYER4: [[u8; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];

fn hash2d(x: i32, y: i32, seed: u32) -> u32 {
    let mut h = (x as u32)
        .wrapping_mul(374_761_393)
        .wrapping_add((y as u32).wrapping_mul(668_265_263))
        .wrapping_add(seed.wrapping_mul(2_246_822_519));
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^ (h >> 16)
}

fn lerp_rgba(a: Rgba, b: Rgba, t_256: i32) -> Rgba {
    let t = t_256.clamp(0, 256);
    let inv = 256 - t;
    [
        ((i32::from(a[0]) * inv + i32::from(b[0]) * t) / 256) as u8,
        ((i32::from(a[1]) * inv + i32::from(b[1]) * t) / 256) as u8,
        ((i32::from(a[2]) * inv + i32::from(b[2]) * t) / 256) as u8,
        ((i32::from(a[3]) * inv + i32::from(b[3]) * t) / 256) as u8,
    ]
}

struct PxBuf {
    w: usize,
    h: usize,
    px: Vec<Rgba>,
}

impl PxBuf {
    fn new(w: usize, h: usize, fill: Rgba) -> Self {
        Self {
            w,
            h,
            px: vec![fill; w * h],
        }
    }

    fn set(&mut self, x: i32, y: i32, c: Rgba) {
        if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
            self.px[y as usize * self.w + x as usize] = c;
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

    fn bevel_box(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, hi: Rgba, lo: Rgba) {
        for x in x0..=x1 {
            self.set(x, y0, hi);
            self.set(x, y1, lo);
        }
        for y in y0..=y1 {
            self.set(x0, y, hi);
            self.set(x1, y, lo);
        }
        self.set(x1, y0, lerp_rgba(hi, lo, 128));
        self.set(x0, y1, lerp_rgba(hi, lo, 128));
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

    fn rivet(&mut self, x: i32, y: i32, hi: Rgba, lo: Rgba) {
        self.set(x, y, hi);
        self.set(x + 1, y, lerp_rgba(hi, lo, 96));
        self.set(x, y + 1, lerp_rgba(hi, lo, 140));
        self.set(x + 1, y + 1, lo);
    }

    fn outline(&mut self, col: Rgba) {
        let orig = self.px.clone();
        for y in 0..self.h as i32 {
            for x in 0..self.w as i32 {
                if orig[y as usize * self.w + x as usize][3] > 0 {
                    continue;
                }
                let touches = [(-1, 0), (1, 0), (0, -1), (0, 1)].iter().any(|&(dx, dy)| {
                    let nx = x + dx;
                    let ny = y + dy;
                    nx >= 0
                        && ny >= 0
                        && (nx as usize) < self.w
                        && (ny as usize) < self.h
                        && orig[ny as usize * self.w + nx as usize][3] > 0
                });
                if touches {
                    self.set(x, y, col);
                }
            }
        }
    }
}

fn push_i4_chunk(
    doc: &mut mirx::Document,
    w: usize,
    h: usize,
    px: &[Rgba],
    reserve_transparent: bool,
) -> mirx::ChunkId {
    let pal = quantize_palette(px, 16, reserve_transparent);
    let idx = map_to_palette(px, &pal, reserve_transparent);
    let packed = pack_i4_msb(&idx, w, h);
    let pal_raw = palette_bytes(&pal);
    let desc = SurfaceDescriptor::new(w as u32, h as u32, SampleLayout::I4, ColorDescription::SRGB)
        .expect("i4 descriptor");
    doc.push_image(&RawImageAsset::new(desc, &[&packed]).with_color_table(&pal_raw))
        .expect("push i4 image")
}

/// Crisp 48x48 Classic Arena cyber-slate stone slabs (8 variants in one 48x384 strip).
/// Designed around neutral cool-slate tones so runtime theme re-tinting stays crisp!
fn bake_pixel_classic_floors_mirx() -> Vec<u8> {
    let base: Rgba = [86, 84, 118, 255];
    let hi: Rgba = [116, 114, 154, 255];
    let mid_hi: Rgba = [100, 98, 134, 255];
    let mid_lo: Rgba = [72, 70, 102, 255];
    let seam: Rgba = [42, 40, 66, 255];
    let pit: Rgba = [28, 26, 48, 255];
    let bolt_hi: Rgba = [138, 136, 178, 255];
    let accent: Rgba = [96, 132, 168, 255];

    let mut strip: Vec<Rgba> = Vec::with_capacity(48 * 48 * 8);
    for v in 0..8usize {
        let mut b = PxBuf::new(48, 48, base);
        // Subtle 2x2 pixel-art grain + Bayer stone shading across tile
        for y in 0..48i32 {
            for x in 0..48i32 {
                let h = hash2d(x / 2, y / 2, 100 + v as u32);
                let bayer = i32::from(BAYER4[(y as usize) & 3][(x as usize) & 3]);
                let grad = ((x + y) * 14 / 96) - 7;
                let col = if (h & 7) == 0 && bayer < 7 {
                    mid_hi
                } else if ((h & 7) == 1 && bayer > 8) || grad > bayer / 2 {
                    mid_lo
                } else if -grad > bayer / 2 {
                    mid_hi
                } else {
                    base
                };
                b.set(x, y, col);
            }
        }
        // Crisp 1px outer mortar seam & 2px top-left light / bottom-right shadow bevel
        b.frame(0, 0, 47, 47, seam);
        b.bevel_box(1, 1, 46, 46, hi, mid_lo);
        // Subtle recessed inner panel groove on alternating tiles
        if v % 2 == 0 {
            b.bevel_box(6, 6, 41, 41, mid_lo, mid_hi);
        } else {
            // Subdivided 2x2 floor stone sub-slabs
            for x in 2..46 {
                b.set(x, 23, seam);
                b.set(x, 24, hi);
            }
            for y in 2..46 {
                b.set(23, y, seam);
                b.set(24, y, hi);
            }
        }
        // Corner mechanical rivets
        b.rivet(3, 3, bolt_hi, pit);
        b.rivet(43, 3, bolt_hi, pit);
        b.rivet(3, 43, bolt_hi, pit);
        b.rivet(43, 43, bolt_hi, pit);

        // Weathered detail variants (4..8): pixel cracks, floor vents & cable conduits
        match v {
            4 => {
                // Crisp stepped pixel stone crack
                b.line(8, 12, 19, 20, pit);
                b.line(19, 20, 31, 22, pit);
                b.line(19, 20, 23, 34, pit);
                b.line(8, 13, 19, 21, hi);
                b.line(20, 21, 31, 23, hi);
            }
            5 => {
                // Perforated datacenter floor grate
                b.rect(12, 14, 35, 33, seam);
                b.bevel_box(12, 14, 35, 33, pit, hi);
                for gy in (16..=31).step_by(3) {
                    for gx in (14..=33).step_by(4) {
                        b.rect(gx, gy, gx + 2, gy + 1, pit);
                    }
                }
            }
            6 => {
                // Recessed cable conduit channel with faint cyan pulse line
                b.rect(2, 20, 45, 27, seam);
                b.rect(2, 21, 45, 26, pit);
                b.line(2, 23, 45, 23, accent);
                b.line(2, 24, 45, 24, mid_lo);
                for gx in [10, 24, 38] {
                    b.rect(gx, 20, gx + 2, 27, mid_hi);
                    b.set(gx + 1, 21, hi);
                }
            }
            7 => {
                // Corner chip + diagonal battle scratch
                b.rect(38, 38, 45, 45, pit);
                b.line(37, 38, 37, 45, hi);
                b.line(38, 37, 45, 37, hi);
                b.line(11, 33, 27, 15, pit);
                b.line(12, 34, 28, 16, hi);
            }
            _ => {}
        }
        strip.extend_from_slice(&b.px);
    }

    let mut doc = mirx::Document::new();
    let chunk = push_i4_chunk(&mut doc, 48, 48 * 8, &strip, false);
    doc.set_primary(chunk).unwrap();
    doc.encode(&EncodeOptions::new()).unwrap()
}

/// Crisp 48x48 Tower of Crunch themed office floor tiles across ALL 7 floors (4 variants each).
fn bake_pixel_tower_floors_mirx() -> Vec<u8> {
    struct FloorTheme {
        base: Rgba,
        hi: Rgba,
        lo: Rgba,
        seam: Rgba,
        pit: Rgba,
        accent: Rgba,
        accent_hi: Rgba,
        style: u8,
    }
    const THEMES: [FloorTheme; 7] = [
        // 1F: Indigo Corporate Cubicle Deck (brushed dark slate panels + cyan floor conduit)
        FloorTheme {
            base: [52, 58, 90, 255],
            hi: [78, 88, 128, 255],
            lo: [38, 42, 68, 255],
            seam: [24, 28, 48, 255],
            pit: [14, 16, 30, 255],
            accent: [64, 156, 224, 255],
            accent_hi: [148, 226, 255, 255],
            style: 0,
        },
        // 2F: Mint Tech Pantry & R&D Lab (clean staggered ceramic-slate tiles + mint LED strip)
        FloorTheme {
            base: [42, 68, 76, 255],
            hi: [68, 104, 112, 255],
            lo: [30, 50, 58, 255],
            seam: [18, 34, 42, 255],
            pit: [10, 20, 26, 255],
            accent: [56, 204, 168, 255],
            accent_hi: [152, 250, 224, 255],
            style: 1,
        },
        // 3F: Sub-Basement Server Room (perforated steel anti-static grating + glowing violet/cyan bus)
        FloorTheme {
            base: [54, 48, 82, 255],
            hi: [82, 74, 118, 255],
            lo: [38, 34, 62, 255],
            seam: [22, 18, 40, 255],
            pit: [12, 10, 24, 255],
            accent: [158, 98, 244, 255],
            accent_hi: [96, 232, 255, 255],
            style: 2,
        },
        // 4F: Executive Penthouse Boardroom (obsidian marble + inlaid gold brass strips)
        FloorTheme {
            base: [60, 52, 54, 255],
            hi: [92, 80, 78, 255],
            lo: [42, 36, 40, 255],
            seam: [26, 22, 26, 255],
            pit: [14, 12, 16, 255],
            accent: [216, 164, 58, 255],
            accent_hi: [252, 224, 132, 255],
            style: 3,
        },
        // 5F: Nasdaq Bell Tower (deep crimson-obsidian steel deck + ticker gold/red stripes)
        FloorTheme {
            base: [66, 36, 52, 255],
            hi: [100, 56, 76, 255],
            lo: [46, 24, 38, 255],
            seam: [28, 14, 24, 255],
            pit: [16, 8, 14, 255],
            accent: [240, 78, 92, 255],
            accent_hi: [252, 208, 86, 255],
            style: 4,
        },
        // 6F: 404 Undefined Void (corrupted dark-violet memory blocks + magenta/cyan glitch lines)
        FloorTheme {
            base: [46, 28, 72, 255],
            hi: [78, 48, 114, 255],
            lo: [32, 18, 52, 255],
            seam: [18, 10, 34, 255],
            pit: [10, 6, 20, 255],
            accent: [228, 64, 244, 255],
            accent_hi: [76, 242, 255, 255],
            style: 5,
        },
        // 7F: B2 Core Production Database (obsidian-emerald mainframe deck + glowing emerald busbars)
        FloorTheme {
            base: [26, 56, 48, 255],
            hi: [44, 88, 74, 255],
            lo: [18, 40, 34, 255],
            seam: [10, 24, 22, 255],
            pit: [6, 14, 14, 255],
            accent: [46, 224, 144, 255],
            accent_hi: [158, 255, 206, 255],
            style: 6,
        },
    ];

    let mut doc = mirx::Document::new();
    let mut primary = None;
    for (fl, th) in THEMES.iter().enumerate() {
        let mut strip: Vec<Rgba> = Vec::with_capacity(48 * 48 * 4);
        for v in 0..4usize {
            let mut b = PxBuf::new(48, 48, th.base);
            // Crisp pixel-art surface texture with Bayer dithering
            for y in 0..48i32 {
                for x in 0..48i32 {
                    let bayer = i32::from(BAYER4[(y as usize) & 3][(x as usize) & 3]);
                    let h = hash2d(x / 2, y / 2, (fl as u32) * 31 + v as u32);
                    let col = if th.style == 3 {
                        // Diagonal marble pixel veining for 4F Boardroom
                        let diag = (x + y + (v as i32) * 11) % 24;
                        if diag == 0 || (diag == 1 && bayer < 8) {
                            th.hi
                        } else if (h & 7) == 0 && bayer > 9 {
                            th.lo
                        } else {
                            th.base
                        }
                    } else if th.style == 1 {
                        // 2F subtle checkerboard sheen across 24x24 sub-tiles
                        let sub = ((x / 24) + (y / 24)) & 1;
                        if sub == 0 && bayer < 6 {
                            lerp_rgba(th.base, th.hi, 110)
                        } else if sub == 1 && bayer > 10 {
                            th.lo
                        } else {
                            th.base
                        }
                    } else if (h & 7) == 0 && bayer < 6 {
                        lerp_rgba(th.base, th.hi, 130)
                    } else if (h & 7) == 1 && bayer > 9 {
                        th.lo
                    } else {
                        th.base
                    };
                    b.set(x, y, col);
                }
            }

            // Perimeter tile seam + crisp 1px top-left specular bevel
            b.frame(0, 0, 47, 47, th.seam);
            b.bevel_box(1, 1, 46, 46, th.hi, th.lo);

            match th.style {
                // 1F Office steel raised-floor panels
                0 => {
                    b.bevel_box(4, 4, 43, 43, th.lo, lerp_rgba(th.base, th.hi, 120));
                    b.rivet(3, 3, th.hi, th.pit);
                    b.rivet(43, 3, th.hi, th.pit);
                    b.rivet(3, 43, th.hi, th.pit);
                    b.rivet(43, 43, th.hi, th.pit);
                    if v == 1 {
                        // Floor cable access hatch
                        b.rect(14, 16, 33, 31, th.lo);
                        b.frame(14, 16, 33, 31, th.seam);
                        b.line(16, 18, 31, 18, th.hi);
                        b.rect(20, 22, 27, 25, th.pit);
                        b.line(21, 23, 26, 23, th.accent);
                    } else if v == 2 {
                        // Floor vent slots
                        for sy in [14, 20, 26, 32] {
                            b.rect(12, sy, 35, sy + 2, th.pit);
                            b.line(12, sy + 3, 35, sy + 3, th.hi);
                        }
                    } else if v == 3 {
                        // Subtle floor conduit strip
                        b.rect(2, 22, 45, 25, th.pit);
                        b.line(2, 23, 45, 23, th.accent);
                        b.set(14, 23, th.accent_hi);
                        b.set(34, 23, th.accent_hi);
                    }
                }
                // 2F Clean staggered laboratory/pantry tiles
                1 => {
                    for x in 1..47 {
                        b.set(x, 23, th.seam);
                        b.set(x, 24, th.hi);
                    }
                    for y in 1..47 {
                        b.set(23, y, th.seam);
                        b.set(24, y, th.hi);
                    }
                    if v == 2 {
                        // Stainless floor drain grate
                        b.rect(17, 17, 30, 30, th.seam);
                        for gx in (19..=28).step_by(3) {
                            b.rect(gx, 19, gx + 1, 28, th.pit);
                        }
                    } else if v == 3 {
                        // Mint LED guide pip
                        b.rect(21, 21, 26, 26, th.pit);
                        b.rect(22, 22, 25, 25, th.accent);
                        b.set(23, 23, th.accent_hi);
                    }
                }
                // 3F Heavy perforated anti-static datacenter deck
                2 => {
                    b.rivet(3, 3, th.hi, th.pit);
                    b.rivet(43, 3, th.hi, th.pit);
                    b.rivet(3, 43, th.hi, th.pit);
                    b.rivet(43, 43, th.hi, th.pit);
                    for gy in (8..=38).step_by(6) {
                        for gx in (8..=38).step_by(6) {
                            b.rect(gx, gy, gx + 2, gy + 2, th.pit);
                            b.set(gx + 2, gy + 2, th.seam);
                        }
                    }
                    if v == 1 || v == 3 {
                        // Glowing under-floor fiber-optic trace peeking through grates
                        let col = if v == 1 { th.accent } else { th.accent_hi };
                        b.line(2, 22, 45, 22, col);
                        b.line(22, 2, 22, 45, th.accent);
                    }
                }
                // 4F Executive dark marble with crisp inlaid brass framing
                3 => {
                    b.frame(4, 4, 43, 43, th.accent);
                    b.set(5, 5, th.accent_hi);
                    b.set(42, 5, th.accent_hi);
                    b.set(5, 42, th.accent_hi);
                    b.set(42, 42, th.accent_hi);
                    if v == 2 {
                        // Brass executive diamond medallion in center
                        b.line(24, 14, 34, 24, th.accent);
                        b.line(34, 24, 24, 34, th.accent);
                        b.line(24, 34, 14, 24, th.accent);
                        b.line(14, 24, 24, 14, th.accent);
                        b.rect(23, 23, 25, 25, th.accent_hi);
                    }
                }
                // 5F Nasdaq trading steel deck + crimson/gold chevron bars
                4 => {
                    b.bevel_box(5, 5, 42, 42, th.lo, th.hi);
                    b.rivet(3, 3, th.accent_hi, th.pit);
                    b.rivet(43, 3, th.accent_hi, th.pit);
                    b.rivet(3, 43, th.accent_hi, th.pit);
                    b.rivet(43, 43, th.accent_hi, th.pit);
                    if v == 1 || v == 3 {
                        b.line(6, 23, 41, 23, th.accent);
                        b.line(6, 24, 41, 24, th.accent_hi);
                    }
                }
                // 6F 404 Void corrupted sector blocks
                5 => {
                    b.frame(3, 3, 44, 44, th.lo);
                    if v == 1 {
                        b.rect(8, 12, 22, 15, th.accent);
                        b.rect(18, 28, 38, 30, th.accent_hi);
                        b.rect(30, 14, 36, 17, th.pit);
                    } else if v == 2 {
                        for k in 0..4i32 {
                            b.rect(8 + k * 9, 8 + k * 9, 13 + k * 9, 11 + k * 9, th.pit);
                            b.set(9 + k * 9, 9 + k * 9, th.accent_hi);
                        }
                    } else if v == 3 {
                        b.line(4, 16, 43, 16, th.accent);
                        b.line(4, 31, 43, 31, th.accent_hi);
                    }
                }
                // 7F B2 Core Prod Database: obsidian-emerald steel deck + copper/emerald traces
                _ => {
                    b.rivet(3, 3, th.accent, th.pit);
                    b.rivet(43, 3, th.accent, th.pit);
                    b.rivet(3, 43, th.accent, th.pit);
                    b.rivet(43, 43, th.accent, th.pit);
                    for gy in (9..=37).step_by(7) {
                        for gx in (9..=37).step_by(7) {
                            b.rect(gx, gy, gx + 3, gy + 2, th.pit);
                            b.set(gx, gy, th.seam);
                        }
                    }
                    if v == 1 || v == 2 {
                        b.line(2, 23, 20, 23, th.accent);
                        b.line(20, 23, 25, 18, th.accent);
                        b.line(25, 18, 45, 18, th.accent);
                        b.rect(24, 17, 26, 19, th.accent_hi);
                    } else if v == 3 {
                        b.frame(14, 14, 33, 33, th.accent);
                        b.rect(22, 22, 25, 25, th.accent_hi);
                    }
                }
            }
            strip.extend_from_slice(&b.px);
        }
        let chunk = push_i4_chunk(&mut doc, 48, 48 * 4, &strip, false);
        if primary.is_none() {
            primary = Some(chunk);
        }
    }
    if let Some(p) = primary {
        doc.set_primary(p).unwrap();
    }
    doc.encode(&EncodeOptions::new()).unwrap()
}

/// Crisp 1:1 tiled pixel-art UI hardware chrome textures (`ui_chrome.mirx`):
///   Chunk 0 (64x64): Brushed dark cyber-steel scanline + Bayer dither plate (overlay alpha)
///   Chunk 1 (64x64): Subtle dark PCB etched circuit trace & via pad pattern (overlay alpha)
///   Chunk 2 (32x32): Pixel-art diagonal caution hazard stripes (overlay alpha)
///   Chunk 3 (64x32): Arcade gold-amber diagonal brushed pixel sheen (overlay alpha)
fn bake_ui_chrome_mirx() -> Vec<u8> {
    let mut doc = mirx::Document::new();

    // Chunk 0: 64x64 cyber-steel scanline + pixel grain + micro-seam rivets
    let mut steel = PxBuf::new(64, 64, [0, 0, 0, 0]);
    for y in 0..64i32 {
        for x in 0..64i32 {
            let h = hash2d(x / 2, y, 701);
            let col = if y % 4 == 0 {
                // Crisp horizontal CRT/anodized scanline darken
                [6, 5, 18, 34]
            } else if y % 4 == 1 && (x + y) % 4 == 0 {
                // Fine metallic pixel catch-light
                [210, 206, 248, 16]
            } else if (h & 15) == 0 {
                [220, 216, 255, 20]
            } else if (h & 15) == 1 {
                [4, 3, 12, 28]
            } else {
                [0, 0, 0, 0]
            };
            steel.set(x, y, col);
        }
    }
    // Subtle vertical panel weld seam every 32px
    for y in 0..64i32 {
        steel.set(31, y, [4, 3, 14, 36]);
        steel.set(32, y, [200, 196, 244, 14]);
    }
    let c0 = push_i4_chunk(&mut doc, 64, 64, &steel.px, true);
    doc.set_primary(c0).unwrap();

    // Chunk 1: 64x64 crisp PCB etched circuit trace pattern (for cards, slots & 6-Ring)
    let mut pcb = PxBuf::new(64, 64, [0, 0, 0, 0]);
    let trace_lo: Rgba = [10, 8, 24, 36];
    let trace_hi: Rgba = [154, 146, 224, 24];
    let pad: Rgba = [248, 206, 112, 32];
    for y in 0..64i32 {
        if y % 2 == 0 {
            for x in 0..64i32 {
                if (x + y) % 4 == 0 {
                    pcb.set(x, y, [6, 5, 18, 22]);
                }
            }
        }
    }
    // Clean orthogonal + 45° pixel PCB traces
    pcb.line(0, 12, 22, 12, trace_hi);
    pcb.line(22, 12, 30, 20, trace_hi);
    pcb.line(30, 20, 63, 20, trace_hi);
    pcb.line(0, 13, 22, 13, trace_lo);
    pcb.line(0, 46, 14, 46, trace_hi);
    pcb.line(14, 46, 22, 38, trace_hi);
    pcb.line(22, 38, 48, 38, trace_hi);
    pcb.line(48, 38, 56, 46, trace_hi);
    pcb.line(56, 46, 63, 46, trace_hi);
    pcb.line(42, 0, 42, 14, trace_hi);
    pcb.line(42, 14, 36, 20, trace_hi);
    // Tiny solder via pads (3x3 pixel rings)
    for (vx, vy) in [(22, 12), (48, 38), (14, 46), (42, 14)] {
        pcb.frame(vx - 1, vy - 1, vx + 1, vy + 1, pad);
        pcb.set(vx, vy, trace_lo);
    }
    push_i4_chunk(&mut doc, 64, 64, &pcb.px, true);

    // Chunk 2: 32x32 diagonal arcade caution hazard stripes
    let mut haz = PxBuf::new(32, 32, [0, 0, 0, 0]);
    for y in 0..32i32 {
        for x in 0..32i32 {
            let stripe = (x + y) & 15;
            if stripe < 6 {
                haz.set(x, y, [10, 6, 16, 48]);
            } else if stripe == 6 {
                haz.set(x, y, [255, 220, 140, 24]);
            }
        }
    }
    push_i4_chunk(&mut doc, 32, 32, &haz.px, true);

    // Chunk 3: 64x32 brushed arcade gold keycap sheen
    let mut gold = PxBuf::new(64, 32, [0, 0, 0, 0]);
    for y in 0..32i32 {
        for x in 0..64i32 {
            let bayer = i32::from(BAYER4[(y as usize) & 3][(x as usize) & 3]);
            if y < 6 && bayer < 10 {
                gold.set(x, y, [255, 250, 214, 42]);
            } else if y > 24 && bayer > 5 {
                gold.set(x, y, [76, 42, 8, 40]);
            } else if ((x + y * 2) & 15) == 0 {
                gold.set(x, y, [255, 244, 186, 28]);
            }
        }
    }
    push_i4_chunk(&mut doc, 64, 32, &gold.px, true);

    doc.encode(&EncodeOptions::new()).unwrap()
}

/// Crisp 32x32 pixel-art architectural walls, roofs, glass & gates (`tower_walls.mirx`):
///   0..7: Floor-themed office wall panels (1F..4F, 5F Nasdaq, 6F 404, 7F B2)
///   7:    Cracked Secret Wall (rebar + glowing cyan-violet fissures + neon `>>`)
///   8:    Wall Roof Cap (riveted industrial parapet deck)
///   9:    Frosted Glass Partition (cyan pixel glass + dark mullions + sheen)
///  10:    Vault Laser Gate (hazard gold pylons + crackling laser beams)
///  11:    Classic Arena Stone Brick Masonry Wall
fn bake_tower_walls_mirx() -> Vec<u8> {
    struct WallSpec {
        upper: Rgba,
        upper_hi: Rgba,
        dado: Rgba,
        dado_lo: Rgba,
        seam: Rgba,
        accent: Rgba,
        accent_hi: Rgba,
        led_alt: Rgba,
        style: u8,
    }
    const SPECS: [WallSpec; 7] = [
        // 1F Indigo Steel Office Partition + Blue Neon Dado + Louver Vents
        WallSpec {
            upper: [58, 66, 108, 255],
            upper_hi: [86, 98, 150, 255],
            dado: [36, 42, 72, 255],
            dado_lo: [24, 28, 52, 255],
            seam: [14, 18, 34, 255],
            accent: [76, 168, 244, 255],
            accent_hi: [168, 232, 255, 255],
            led_alt: [98, 228, 146, 255],
            style: 0,
        },
        // 2F Mint Tech Lab Wall + Clean Horizontal Ribbon
        WallSpec {
            upper: [46, 76, 90, 255],
            upper_hi: [72, 114, 130, 255],
            dado: [28, 50, 62, 255],
            dado_lo: [18, 34, 44, 255],
            seam: [10, 20, 28, 255],
            accent: [64, 224, 184, 255],
            accent_hi: [172, 255, 232, 255],
            led_alt: [252, 214, 92, 255],
            style: 1,
        },
        // 3F Server Rack Wall (dark chassis + glowing status LEDs + cables)
        WallSpec {
            upper: [62, 54, 96, 255],
            upper_hi: [92, 82, 138, 255],
            dado: [38, 34, 66, 255],
            dado_lo: [24, 20, 44, 255],
            seam: [12, 10, 26, 255],
            accent: [176, 112, 252, 255],
            accent_hi: [92, 238, 255, 255],
            led_alt: [96, 236, 136, 255],
            style: 2,
        },
        // 4F Executive Boardroom Walnut/Obsidian + Brass Molding
        WallSpec {
            upper: [76, 62, 58, 255],
            upper_hi: [108, 90, 82, 255],
            dado: [48, 38, 38, 255],
            dado_lo: [30, 24, 26, 255],
            seam: [16, 12, 16, 255],
            accent: [236, 184, 66, 255],
            accent_hi: [255, 236, 152, 255],
            led_alt: [248, 128, 64, 255],
            style: 3,
        },
        // 5F Nasdaq Crimson-Gold Ticker Wall
        WallSpec {
            upper: [78, 42, 60, 255],
            upper_hi: [114, 64, 88, 255],
            dado: [48, 26, 40, 255],
            dado_lo: [30, 16, 26, 255],
            seam: [16, 8, 16, 255],
            accent: [248, 72, 96, 255],
            accent_hi: [255, 216, 92, 255],
            led_alt: [86, 236, 148, 255],
            style: 4,
        },
        // 6F 404 Void Corrupted Memory Wall
        WallSpec {
            upper: [58, 34, 92, 255],
            upper_hi: [92, 54, 138, 255],
            dado: [36, 20, 62, 255],
            dado_lo: [22, 12, 40, 255],
            seam: [12, 6, 24, 255],
            accent: [232, 68, 248, 255],
            accent_hi: [82, 244, 255, 255],
            led_alt: [255, 224, 112, 255],
            style: 5,
        },
        // 7F B2 Core Production Database Wall (emerald mainframe + copper rails)
        WallSpec {
            upper: [30, 68, 58, 255],
            upper_hi: [48, 102, 86, 255],
            dado: [18, 44, 38, 255],
            dado_lo: [10, 28, 26, 255],
            seam: [6, 16, 16, 255],
            accent: [52, 236, 152, 255],
            accent_hi: [176, 255, 216, 255],
            led_alt: [236, 168, 78, 255],
            style: 6,
        },
    ];

    let mut doc = mirx::Document::new();
    let mut primary = None;

    for (idx, s) in SPECS.iter().enumerate() {
        let mut b = PxBuf::new(32, 32, s.upper);
        // Upper steel bay (y: 0..17) + lower reinforced dado (y: 18..31)
        for y in 0..32i32 {
            for x in 0..32i32 {
                let bayer = i32::from(BAYER4[(y as usize) & 3][(x as usize) & 3]);
                let h = hash2d(x / 2, y / 2, 500 + idx as u32);
                let col = if y < 17 {
                    if y < 3 && bayer < 10 {
                        s.upper_hi
                    } else if (h & 7) == 0 && bayer < 7 {
                        lerp_rgba(s.upper, s.upper_hi, 128)
                    } else if y > 13 && bayer > 8 {
                        lerp_rgba(s.upper, s.dado, 128)
                    } else {
                        s.upper
                    }
                } else if y > 27 || ((h & 7) == 1 && bayer > 9) {
                    s.dado_lo
                } else {
                    s.dado
                };
                b.set(x, y, col);
            }
        }
        // Top cornice highlight, neon channel rail (y=17..18), bottom baseboard (y=30..31)
        b.line(0, 0, 31, 0, s.upper_hi);
        b.line(0, 1, 31, 1, s.seam);
        b.line(0, 16, 31, 16, s.seam);
        b.line(0, 17, 31, 17, s.accent);
        b.line(0, 18, 31, 18, s.seam);
        b.line(0, 30, 31, 30, s.dado_lo);
        b.line(0, 31, 31, 31, s.seam);
        // Vertical steel bay seam + corner rivets
        b.line(0, 0, 0, 31, s.seam);
        b.line(1, 2, 1, 15, s.upper_hi);
        b.line(31, 0, 31, 31, s.dado_lo);
        b.rivet(3, 3, s.upper_hi, s.seam);
        b.rivet(27, 3, s.upper_hi, s.seam);
        b.rivet(3, 21, s.upper_hi, s.seam);
        b.rivet(27, 21, s.upper_hi, s.seam);

        // Biome-specific pixel architectural greebles
        match s.style {
            0 | 1 => {
                // Upper recessed louver vent bay + indicator LED
                b.rect(7, 5, 24, 13, s.dado_lo);
                b.frame(7, 5, 24, 13, s.seam);
                for vy in [7, 9, 11] {
                    b.line(9, vy, 22, vy, s.upper_hi);
                }
                b.set(27, 11, s.accent_hi);
                b.set(27, 13, s.led_alt);
            }
            2 | 6 => {
                // Mainframe / Server rack bays with crisp blinking pixel LED rows
                b.rect(5, 4, 26, 14, s.seam);
                for ry in [6, 9, 12] {
                    b.line(7, ry, 24, ry, s.dado);
                    b.set(8, ry, s.accent_hi);
                    b.set(11, ry, s.led_alt);
                    b.set(14, ry, s.accent);
                    b.line(18, ry, 23, ry, s.dado_lo);
                }
                // Lower conduit pipe
                b.rect(5, 23, 26, 25, s.dado_lo);
                b.line(5, 24, 26, 24, s.led_alt);
            }
            3 => {
                // Brass executive coffered panel
                b.frame(5, 4, 26, 14, s.accent);
                b.set(6, 5, s.accent_hi);
                b.frame(6, 21, 25, 28, s.dado_lo);
            }
            4 => {
                // Trading ticker LED bar across upper wall
                b.rect(4, 6, 27, 12, s.seam);
                b.line(6, 9, 10, 9, s.accent_hi);
                b.line(12, 8, 16, 10, s.led_alt);
                b.line(18, 10, 22, 7, s.accent);
                b.line(24, 9, 25, 9, s.accent_hi);
            }
            _ => {
                // 404 Void corrupted scan blocks
                b.rect(6, 5, 16, 8, s.accent);
                b.rect(14, 11, 26, 13, s.accent_hi);
                b.rect(8, 22, 18, 24, s.seam);
                b.line(8, 23, 18, 23, s.led_alt);
            }
        }
        let chunk = push_i4_chunk(&mut doc, 32, 32, &b.px, false);
        if primary.is_none() {
            primary = Some(chunk);
        }
    }

    // Chunk 7: Cracked Secret Wall (dark violet concrete + exposed rebar + glowing cyan/magenta cracks + `>>`)
    {
        let mut b = PxBuf::new(32, 32, [64, 38, 104, 255]);
        let hi: Rgba = [96, 62, 146, 255];
        let lo: Rgba = [42, 24, 72, 255];
        let pit: Rgba = [16, 10, 32, 255];
        let cyan: Rgba = [86, 244, 255, 255];
        let mag: Rgba = [232, 92, 255, 255];
        let gold: Rgba = [255, 224, 112, 255];
        for y in 0..32i32 {
            for x in 0..32i32 {
                let h = hash2d(x, y, 777);
                b.set(
                    x,
                    y,
                    if (h & 3) == 0 {
                        lo
                    } else if (h & 7) == 1 {
                        hi
                    } else {
                        [64, 38, 104, 255]
                    },
                );
            }
        }
        b.frame(0, 0, 31, 31, pit);
        b.line(1, 1, 30, 1, hi);
        // Jagged glowing fracture pit + exposed steel rebar bars
        b.rect(10, 8, 22, 23, pit);
        b.line(12, 8, 12, 23, [120, 126, 152, 255]);
        b.line(19, 8, 19, 23, [120, 126, 152, 255]);
        b.line(10, 14, 22, 14, [156, 164, 192, 255]);
        // Glowing neon cracks radiating across the concrete
        b.line(3, 4, 12, 12, mag);
        b.line(12, 12, 21, 18, cyan);
        b.line(21, 18, 28, 27, mag);
        b.line(27, 5, 18, 14, gold);
        b.line(18, 14, 7, 26, cyan);
        // Crisp pixel `>>` breach chevron graffiti on upper panel
        for ox in [5, 11] {
            b.line(ox, 4, ox + 3, 7, cyan);
            b.line(ox + 3, 7, ox, 10, cyan);
            b.set(ox + 1, 5, gold);
        }
        push_i4_chunk(&mut doc, 32, 32, &b.px, false);
    }

    // Chunk 8: Wall Roof Cap (riveted industrial steel parapet deck)
    {
        let mut b = PxBuf::new(32, 32, [44, 48, 72, 255]);
        let hi: Rgba = [74, 82, 116, 255];
        let lo: Rgba = [28, 32, 50, 255];
        let seam: Rgba = [16, 18, 32, 255];
        for y in 0..32i32 {
            for x in 0..32i32 {
                let bayer = i32::from(BAYER4[(y as usize) & 3][(x as usize) & 3]);
                let h = hash2d(x / 2, y / 2, 888);
                b.set(
                    x,
                    y,
                    if (h & 7) == 0 && bayer < 7 {
                        lerp_rgba([44, 48, 72, 255], hi, 120)
                    } else if (h & 7) == 1 && bayer > 9 {
                        lo
                    } else {
                        [44, 48, 72, 255]
                    },
                );
            }
        }
        b.frame(0, 0, 31, 31, seam);
        b.bevel_box(1, 1, 30, 30, hi, lo);
        b.bevel_box(6, 6, 25, 25, lo, hi);
        b.rivet(3, 3, hi, seam);
        b.rivet(27, 3, hi, seam);
        b.rivet(3, 27, hi, seam);
        b.rivet(27, 27, hi, seam);
        push_i4_chunk(&mut doc, 32, 32, &b.px, false);
    }

    // Chunk 9: Frosted Glass Partition (translucent pixel cyan pane + dark mullions + specular diagonal streaks)
    {
        let mut b = PxBuf::new(32, 32, [58, 198, 240, 68]);
        let frame_dk: Rgba = [24, 42, 68, 245];
        let frame_hi: Rgba = [156, 242, 255, 240];
        let sheen: Rgba = [226, 252, 255, 175];
        let frost: Rgba = [118, 232, 255, 108];
        for y in 2..30i32 {
            for x in 2..30i32 {
                let d = (x + y) & 15;
                if d == 3 || d == 4 {
                    b.set(x, y, sheen);
                } else if BAYER4[(y as usize) & 3][(x as usize) & 3] < 4 {
                    b.set(x, y, frost);
                }
            }
        }
        b.frame(0, 0, 31, 31, frame_dk);
        b.frame(1, 1, 30, 30, frame_hi);
        b.line(15, 1, 15, 30, frame_dk);
        b.line(16, 1, 16, 30, frame_hi);
        b.line(1, 27, 30, 27, frame_dk);
        push_i4_chunk(&mut doc, 32, 32, &b.px, true);
    }

    // Chunk 10: Vault Laser Gate (industrial hazard side pylons + crackling gold/white horizontal laser bars)
    {
        let mut b = PxBuf::new(32, 32, [196, 54, 78, 42]);
        let steel: Rgba = [74, 82, 114, 255];
        let dark: Rgba = [18, 16, 32, 255];
        let gold: Rgba = [255, 206, 68, 255];
        let hot: Rgba = [255, 250, 212, 255];
        let glow: Rgba = [255, 156, 48, 170];
        // Left & right hazard pylons
        b.rect(0, 0, 4, 31, steel);
        b.rect(27, 0, 31, 31, steel);
        b.frame(0, 0, 4, 31, dark);
        b.frame(27, 0, 31, 31, dark);
        for y in (2..30).step_by(6) {
            b.rect(1, y, 3, y + 2, gold);
            b.rect(28, y, 30, y + 2, gold);
        }
        // 3 crackling horizontal laser beams
        for by in [6, 15, 24] {
            b.rect(5, by - 1, 26, by + 1, glow);
            b.line(5, by, 26, by, gold);
            for bx in (7..=24).step_by(4) {
                b.set(bx, by, hot);
                b.set(bx + 1, by, hot);
            }
        }
        push_i4_chunk(&mut doc, 32, 32, &b.px, true);
    }

    // Chunk 11: Classic Arena Stone Brick Masonry Wall (staggered 16-bit dungeon bricks)
    {
        let mut b = PxBuf::new(32, 32, [60, 56, 86, 255]);
        let hi: Rgba = [92, 88, 126, 255];
        let lo: Rgba = [42, 38, 64, 255];
        let mortar: Rgba = [20, 18, 36, 255];
        for row in 0..4i32 {
            let y0 = row * 8;
            let off = if row % 2 == 0 { 0 } else { 8 };
            for col in 0..3i32 {
                let x0 = (col * 16 + off) - 8;
                let shade = if (row + col) % 2 == 0 {
                    [64, 60, 92, 255]
                } else {
                    [54, 50, 78, 255]
                };
                for y in y0..=(y0 + 7) {
                    for x in x0..=(x0 + 15) {
                        let wx = x.rem_euclid(32);
                        let c = if y == y0 || x == x0 {
                            mortar
                        } else if y == y0 + 1 || x == x0 + 1 {
                            hi
                        } else if y == y0 + 7 || x == x0 + 15 {
                            lo
                        } else {
                            shade
                        };
                        b.set(wx, y, c);
                    }
                }
            }
        }
        // Top coping cap highlight
        b.rect(0, 0, 31, 2, hi);
        b.line(0, 3, 31, 3, mortar);
        push_i4_chunk(&mut doc, 32, 32, &b.px, false);
    }

    if let Some(p) = primary {
        doc.set_primary(p).unwrap();
    }
    doc.encode(&EncodeOptions::new()).unwrap()
}

/// Crisp 16-bit Pixel-Art Arena FX, Bullet, Pickup, Puddle & Decal Atlas (`pixel_fx.mirx`):
///   0..3  (16x16): Pickups (Material Coin Chip, Medkit Heart Pack, Gold Loot Crate)
///   3..11 (16x16): Outlined Projectiles (Enemy Red, Boss Ringed, Player Gold, Fireball,
///                  Ice Shard, Electric Spark, Void Orb, Venom Glob)
///  11..15 (32x32): 4-Frame Chunky Arcade Pixel Explosion
///  15..21 (32x32): 6 Elemental Ground Puddles (Coffee, Oil, Cryo, BurningOil, Steam, IcedAmericano)
///  21..24 (32x32): 3 Pixel Ground Decals (Scorch, Frost, Electric)
///  24..26 (16x16): 2 Pixel Hit Sparks (Gold Impact Star, Cyan Weakpoint Burst)
///  26..34 (24x24): 8 Boss & Tactical Pixel Sprites (Alarm, Sticky, GoldSticky, BugEgg, BillDrone, PayRaise, Decoy, Turret)
///  34..36 (16x16): 2 Transformation Pixel Sprites (Cyber Laser-Cat Missile, Gold Coin)
fn bake_pixel_fx_mirx() -> (Vec<u8>, (usize, usize, Vec<Rgba>)) {
    const INK: Rgba = [14, 10, 24, 255];
    const WHITE: Rgba = [252, 252, 255, 255];
    const GOLD_HI: Rgba = [255, 246, 174, 255];
    const GOLD: Rgba = [252, 202, 62, 255];
    const GOLD_DK: Rgba = [168, 106, 22, 255];
    const CYAN_HI: Rgba = [204, 252, 255, 255];
    const CYAN: Rgba = [76, 224, 255, 255];
    const CYAN_DK: Rgba = [26, 118, 176, 255];
    const RED_HI: Rgba = [255, 176, 162, 255];
    const RED: Rgba = [246, 58, 72, 255];
    const RED_DK: Rgba = [142, 22, 42, 255];
    const ORANGE: Rgba = [255, 138, 42, 255];
    const GREEN_HI: Rgba = [196, 255, 184, 255];
    const GREEN: Rgba = [86, 232, 122, 255];
    const GREEN_DK: Rgba = [32, 122, 64, 255];
    const VIOLET_HI: Rgba = [234, 188, 255, 255];
    const VIOLET: Rgba = [176, 86, 252, 255];
    const VIOLET_DK: Rgba = [86, 32, 148, 255];

    let mut sprites: Vec<PxBuf> = Vec::with_capacity(36);

    // --- 0..3: 16x16 Pickups ---
    // 0: Cyan-Gold Material Energy Chip / Coin
    {
        let mut s = PxBuf::new(16, 16, [0, 0, 0, 0]);
        s.disc(8, 8, 5, CYAN_DK);
        s.disc(8, 8, 4, CYAN);
        s.rect(6, 5, 9, 10, CYAN_HI);
        s.rect(7, 6, 8, 9, WHITE);
        s.set(5, 5, GOLD);
        s.set(10, 10, CYAN_DK);
        s.outline(INK);
        sprites.push(s);
    }
    // 1: Emerald/White Medkit Heart Pack
    {
        let mut s = PxBuf::new(16, 16, [0, 0, 0, 0]);
        s.rect(3, 4, 12, 12, GREEN_DK);
        s.rect(4, 5, 11, 11, WHITE);
        s.rect(7, 6, 8, 10, GREEN);
        s.rect(5, 8, 10, 8, GREEN);
        s.set(6, 5, GREEN_HI);
        s.rect(6, 3, 9, 4, GREEN_DK);
        s.outline(INK);
        sprites.push(s);
    }
    // 2: Gold-Strapped Supply Crate
    {
        let mut s = PxBuf::new(16, 16, [0, 0, 0, 0]);
        s.rect(3, 3, 12, 12, GOLD_DK);
        s.rect(4, 4, 11, 11, GOLD);
        s.bevel_box(4, 4, 11, 11, GOLD_HI, GOLD_DK);
        s.line(4, 7, 11, 7, GOLD_DK);
        s.line(7, 4, 7, 11, GOLD_DK);
        s.rect(6, 6, 9, 9, WHITE);
        s.rect(7, 7, 8, 8, CYAN);
        s.outline(INK);
        sprites.push(s);
    }

    // --- 3..11: 16x16 Outlined Projectiles ---
    // 3: Enemy Crimson Danmaku Orb (Gungeon-style dark outline + vivid red + blazing white core!)
    {
        let mut s = PxBuf::new(16, 16, [0, 0, 0, 0]);
        s.disc(8, 8, 5, RED_DK);
        s.disc(8, 8, 4, RED);
        s.disc(7, 7, 2, RED_HI);
        s.rect(7, 7, 8, 8, WHITE);
        s.outline(INK);
        sprites.push(s);
    }
    // 4: Boss Ringed Magenta-Gold Energy Orb
    {
        let mut s = PxBuf::new(16, 16, [0, 0, 0, 0]);
        s.disc(8, 8, 6, VIOLET_DK);
        s.disc(8, 8, 5, VIOLET);
        s.disc(8, 8, 3, GOLD);
        s.rect(7, 7, 8, 8, WHITE);
        s.outline(INK);
        sprites.push(s);
    }
    // 5: Player Amber-Gold Bolt Core
    {
        let mut s = PxBuf::new(16, 16, [0, 0, 0, 0]);
        s.disc(8, 8, 4, GOLD_DK);
        s.disc(8, 8, 3, GOLD);
        s.rect(7, 6, 8, 8, GOLD_HI);
        s.set(7, 7, WHITE);
        s.outline(INK);
        sprites.push(s);
    }
    // 6: Pixel Fireball
    {
        let mut s = PxBuf::new(16, 16, [0, 0, 0, 0]);
        s.disc(8, 8, 5, RED);
        s.disc(8, 8, 4, ORANGE);
        s.disc(7, 7, 2, GOLD_HI);
        s.set(7, 7, WHITE);
        s.set(12, 5, ORANGE);
        s.set(12, 10, RED);
        s.outline(INK);
        sprites.push(s);
    }
    // 7: Pixel Ice Crystal Shard
    {
        let mut s = PxBuf::new(16, 16, [0, 0, 0, 0]);
        for d in 0..=5i32 {
            s.rect(8 - (5 - d) / 2, 8 - d, 8 + (5 - d) / 2, 8 + d, CYAN);
        }
        s.line(8, 3, 8, 13, WHITE);
        s.line(6, 7, 10, 7, CYAN_HI);
        s.outline(INK);
        sprites.push(s);
    }
    // 8: Pixel Electric Spark Core
    {
        let mut s = PxBuf::new(16, 16, [0, 0, 0, 0]);
        s.line(3, 8, 13, 8, CYAN);
        s.line(8, 3, 8, 13, CYAN);
        s.line(5, 5, 11, 11, GOLD);
        s.line(11, 5, 5, 11, GOLD);
        s.disc(8, 8, 2, WHITE);
        s.outline(INK);
        sprites.push(s);
    }
    // 9: Pixel Void / Arcane Orb
    {
        let mut s = PxBuf::new(16, 16, [0, 0, 0, 0]);
        s.disc(8, 8, 5, VIOLET_DK);
        s.disc(8, 8, 4, VIOLET);
        s.disc(7, 7, 2, VIOLET_HI);
        s.set(7, 7, WHITE);
        s.outline(INK);
        sprites.push(s);
    }
    // 10: Pixel Venom / Spore Drop
    {
        let mut s = PxBuf::new(16, 16, [0, 0, 0, 0]);
        s.disc(8, 8, 4, GREEN_DK);
        s.disc(8, 8, 3, GREEN);
        s.rect(6, 6, 7, 7, GREEN_HI);
        s.set(6, 6, WHITE);
        s.outline(INK);
        sprites.push(s);
    }

    // --- 11..15: 32x32 4-Frame Chunky Pixel Arcade Explosion ---
    // Frame 0: Blazing white-gold starburst core
    {
        let mut s = PxBuf::new(32, 32, [0, 0, 0, 0]);
        s.disc(16, 16, 8, ORANGE);
        s.disc(16, 16, 6, GOLD);
        s.disc(16, 16, 4, WHITE);
        s.line(4, 16, 28, 16, GOLD_HI);
        s.line(16, 4, 16, 28, GOLD_HI);
        s.line(8, 8, 24, 24, ORANGE);
        s.line(24, 8, 8, 24, ORANGE);
        s.outline(INK);
        sprites.push(s);
    }
    // Frame 1: Billowing fiery pixel clouds
    {
        let mut s = PxBuf::new(32, 32, [0, 0, 0, 0]);
        for &(cx, cy, r) in &[
            (16, 16, 9),
            (10, 12, 6),
            (22, 13, 6),
            (12, 22, 6),
            (21, 21, 5),
        ] {
            s.disc(cx, cy, r, RED);
        }
        for &(cx, cy, r) in &[(16, 15, 7), (11, 13, 4), (21, 14, 4), (14, 20, 4)] {
            s.disc(cx, cy, r, ORANGE);
        }
        s.disc(15, 15, 5, GOLD);
        s.disc(15, 14, 3, WHITE);
        s.outline(INK);
        sprites.push(s);
    }
    // Frame 2: Expanding crimson & charcoal smoke billows
    {
        let smoke: Rgba = [58, 48, 72, 230];
        let smoke_hi: Rgba = [96, 82, 112, 235];
        let mut s = PxBuf::new(32, 32, [0, 0, 0, 0]);
        for &(cx, cy, r) in &[
            (9, 10, 6),
            (23, 10, 6),
            (8, 22, 6),
            (23, 22, 6),
            (16, 7, 5),
            (16, 25, 5),
        ] {
            s.disc(cx, cy, r, smoke);
            s.disc(cx - 1, cy - 1, r - 2, smoke_hi);
        }
        for &(cx, cy, r) in &[(12, 14, 4), (20, 15, 4), (15, 20, 4)] {
            s.disc(cx, cy, r, RED);
            s.disc(cx, cy, r - 2, ORANGE);
        }
        s.disc(16, 16, 3, GOLD);
        s.outline(INK);
        sprites.push(s);
    }
    // Frame 3: Dissipating dithered pixel smoke ring + ember sparks
    {
        let smoke: Rgba = [52, 46, 68, 175];
        let mut s = PxBuf::new(32, 32, [0, 0, 0, 0]);
        for &(cx, cy, r) in &[
            (8, 8, 4),
            (24, 9, 4),
            (7, 23, 4),
            (24, 23, 4),
            (16, 5, 3),
            (16, 26, 3),
        ] {
            for y in (cy - r)..=(cy + r) {
                for x in (cx - r)..=(cx + r) {
                    let dx = x - cx;
                    let dy = y - cy;
                    if dx * dx + dy * dy <= r * r && ((x + y) & 1) == 0 {
                        s.set(x, y, smoke);
                    }
                }
            }
        }
        for &(ex, ey) in &[(11, 13), (21, 12), (14, 20), (20, 21), (16, 16)] {
            s.rect(ex, ey, ex + 1, ey + 1, ORANGE);
            s.set(ex, ey, GOLD_HI);
        }
        sprites.push(s);
    }

    // --- 15..21: 64x64 Organic Pixel-Dithered Elemental Ground Puddles ---
    // Higher 64x64 resolution keeps every puddle's texels locked to the exact
    // 2px voxel density even on wide pantry spills!
    let make_puddle =
        |seed: u32, body: Rgba, deep: Rgba, rim: Rgba, glint: Rgba, detail: u8| -> PxBuf {
            let mut s = PxBuf::new(64, 64, [0, 0, 0, 0]);
            // Multi-lobe organic pixel puddle silhouette + 2 detached splash droplets
            let lobes: [(i32, i32, i32); 7] = [
                (32, 32, 22),
                (19, 28, 14),
                (45, 30, 14),
                (28, 44, 14),
                (38, 20, 12),
                (13, 40, 4),
                (51, 21, 3),
            ];
            for y in 2..62i32 {
                for x in 2..62i32 {
                    let mut best = 9999i32;
                    for &(lx, ly, lr) in &lobes {
                        let dx = x - lx;
                        let dy = y - ly;
                        let jitter = ((hash2d(x / 3, y / 3, seed) & 3) as i32) - 1;
                        let d = (dx * dx + dy * dy) - (lr + jitter) * (lr + jitter);
                        if d < best {
                            best = d;
                        }
                    }
                    let bayer = i32::from(BAYER4[(y as usize) & 3][(x as usize) & 3]);
                    if best <= -120 {
                        s.set(x, y, if bayer < 10 { deep } else { body });
                    } else if best <= -28 {
                        s.set(x, y, body);
                    } else if best <= 14 {
                        if bayer < 12 {
                            s.set(x, y, rim);
                        }
                    } else if best <= 42 && bayer < 4 {
                        s.set(x, y, [rim[0], rim[1], rim[2], rim[3] / 2]);
                    }
                }
            }
            match detail {
                // Coffee crema swirls, glossy upper-left highlight & foam specks
                0 => {
                    s.line(21, 22, 28, 19, glint);
                    s.line(20, 23, 25, 21, glint);
                    s.line(37, 25, 42, 27, glint);
                    for &(fx, fy) in &[(22, 26), (39, 22), (29, 38), (42, 36), (18, 33)] {
                        s.rect(fx, fy, fx + 1, fy, glint);
                    }
                }
                // Oil iridescent rainbow sheen bands
                1 => {
                    s.line(18, 26, 32, 22, [142, 88, 228, 185]);
                    s.line(20, 28, 34, 24, [64, 206, 232, 175]);
                    s.line(30, 40, 44, 36, [176, 98, 240, 175]);
                    s.line(32, 42, 46, 38, [72, 224, 216, 165]);
                    s.rect(24, 23, 26, 24, glint);
                }
                // Cryo ice crystals, fracture lines & frost stars
                2 => {
                    s.line(18, 32, 46, 30, [212, 246, 255, 165]);
                    s.line(30, 18, 36, 46, [212, 246, 255, 165]);
                    for &(cx, cy) in &[(22, 26), (40, 28), (30, 42)] {
                        s.line(cx - 3, cy, cx + 3, cy, glint);
                        s.line(cx, cy - 3, cx, cy + 3, glint);
                        s.set(cx, cy, WHITE);
                    }
                }
                // Burning Oil glowing pixel lava fissures & embers
                3 => {
                    s.line(22, 30, 34, 24, ORANGE);
                    s.line(34, 24, 42, 34, ORANGE);
                    s.line(26, 40, 38, 34, ORANGE);
                    for &(ex, ey) in &[(22, 28), (34, 24), (42, 34), (28, 40), (36, 34)] {
                        s.rect(ex, ey, ex + 2, ey + 1, ORANGE);
                        s.set(ex + 1, ey, GOLD_HI);
                    }
                }
                // Steam wispy dither core
                4 => {
                    for &(ex, ey) in &[(24, 25), (36, 29), (29, 37), (20, 34)] {
                        s.rect(ex, ey, ex + 4, ey + 2, glint);
                    }
                }
                // Iced Americano floating pixel ice cubes + turbo gold glint
                _ => {
                    for &(ix, iy) in &[(21, 26), (38, 24), (30, 38)] {
                        s.rect(ix, iy, ix + 4, iy + 4, CYAN);
                        s.rect(ix, iy, ix + 3, iy + 1, CYAN_HI);
                        s.rect(ix, iy, ix + 1, iy + 1, WHITE);
                    }
                }
            }
            s
        };

    // 15: Coffee Puddle (rich translucent espresso + warm crema highlight)
    sprites.push(make_puddle(
        150,
        [108, 60, 30, 162],
        [72, 38, 18, 185],
        [156, 96, 52, 128],
        [224, 176, 122, 195],
        0,
    ));
    // 16: Oil Pool (slick obsidian + iridescent sheen)
    sprites.push(make_puddle(
        160,
        [26, 22, 38, 178],
        [14, 12, 24, 200],
        [68, 52, 98, 135],
        [192, 228, 255, 190],
        1,
    ));
    // 17: Cryo Frost (translucent ice-blue sheet + white crystal stars)
    sprites.push(make_puddle(
        170,
        [92, 196, 244, 142],
        [58, 154, 222, 168],
        [168, 234, 255, 136],
        [232, 250, 255, 220],
        2,
    ));
    // 18: Burning Oil (charred pit + bright orange-gold embers)
    sprites.push(make_puddle(
        180,
        [164, 52, 24, 168],
        [44, 18, 14, 192],
        [236, 118, 42, 145],
        GOLD_HI,
        3,
    ));
    // 19: Steam Cloud (dithered soft cyan-white mist)
    sprites.push(make_puddle(
        190,
        [188, 222, 242, 96],
        [218, 240, 252, 122],
        [162, 204, 232, 74],
        [244, 252, 255, 148],
        4,
    ));
    // 20: Iced Americano (amber-cyan turbo splash + pixel ice cubes)
    sprites.push(make_puddle(
        200,
        [124, 108, 92, 152],
        [82, 68, 58, 174],
        [118, 212, 244, 136],
        CYAN_HI,
        5,
    ));

    // --- 21..24: 48x48 Pixel Ground Decals (Scorch, Frost, Electric) ---
    // 21: Pixel Scorch Blast Crater
    {
        let mut s = PxBuf::new(48, 48, [0, 0, 0, 0]);
        let soot: Rgba = [20, 16, 28, 168];
        let pit: Rgba = [10, 8, 18, 208];
        let rim: Rgba = [74, 62, 86, 148];
        for y in 4..44i32 {
            for x in 4..44i32 {
                let d2 = (x - 24) * (x - 24) + (y - 24) * (y - 24);
                let bayer = i32::from(BAYER4[(y as usize) & 3][(x as usize) & 3]);
                if d2 <= 96 {
                    s.set(x, y, pit);
                } else if d2 <= 220 && bayer < 12 {
                    s.set(x, y, soot);
                } else if d2 <= 310 && bayer < 5 {
                    s.set(x, y, rim);
                }
            }
        }
        s.line(24, 24, 6, 13, pit);
        s.line(24, 24, 41, 16, pit);
        s.line(24, 24, 13, 41, pit);
        s.line(24, 24, 38, 38, pit);
        s.line(24, 24, 22, 6, pit);
        sprites.push(s);
    }
    // 22: Pixel Frost Shatter Crater
    {
        let mut s = PxBuf::new(48, 48, [0, 0, 0, 0]);
        let ice: Rgba = [96, 198, 246, 145];
        let ice_hi: Rgba = [212, 248, 255, 198];
        for y in 5..43i32 {
            for x in 5..43i32 {
                let d2 = (x - 24) * (x - 24) + (y - 24) * (y - 24);
                if d2 <= 210 && BAYER4[(y as usize) & 3][(x as usize) & 3] < 10 {
                    s.set(x, y, ice);
                }
            }
        }
        s.line(7, 24, 41, 24, ice_hi);
        s.line(24, 7, 24, 41, ice_hi);
        s.line(11, 11, 37, 37, ice_hi);
        s.line(37, 11, 11, 37, ice_hi);
        sprites.push(s);
    }
    // 23: Pixel Electric Burn Star
    {
        let mut s = PxBuf::new(48, 48, [0, 0, 0, 0]);
        let soot: Rgba = [18, 16, 36, 168];
        let arc: Rgba = [132, 224, 255, 208];
        for y in 6..42i32 {
            for x in 6..42i32 {
                let d2 = (x - 24) * (x - 24) + (y - 24) * (y - 24);
                if d2 <= 185 && BAYER4[(y as usize) & 3][(x as usize) & 3] < 10 {
                    s.set(x, y, soot);
                }
            }
        }
        s.line(24, 24, 10, 14, arc);
        s.line(24, 24, 38, 13, arc);
        s.line(24, 24, 11, 36, arc);
        s.line(24, 24, 39, 34, arc);
        s.rect(22, 22, 26, 26, WHITE);
        sprites.push(s);
    }

    // --- 24..26: 16x16 Pixel Hit Sparks ---
    // 24: Gold-White Impact Star
    {
        let mut s = PxBuf::new(16, 16, [0, 0, 0, 0]);
        s.line(2, 8, 14, 8, GOLD);
        s.line(8, 2, 8, 14, GOLD);
        s.line(4, 4, 12, 12, ORANGE);
        s.line(12, 4, 4, 12, ORANGE);
        s.rect(6, 6, 10, 10, GOLD_HI);
        s.rect(7, 7, 9, 9, WHITE);
        sprites.push(s);
    }
    // 25: Neon Cyan Crit / Weakpoint Burst
    {
        let mut s = PxBuf::new(16, 16, [0, 0, 0, 0]);
        s.line(1, 8, 15, 8, CYAN);
        s.line(8, 1, 8, 15, CYAN);
        s.line(4, 4, 12, 12, CYAN_HI);
        s.line(12, 4, 4, 12, CYAN_HI);
        s.rect(6, 6, 10, 10, CYAN_HI);
        s.rect(7, 7, 9, 9, WHITE);
        sprites.push(s);
    }

    // --- 26..34: 24x24 Dark-Outlined Boss & Tactical Pixel Sprites ---
    // 26: Twin-Bell Crimson Alarm Clock (`TheDeadline` AlarmNode)
    {
        let cream: Rgba = [248, 242, 224, 255];
        let mut s = PxBuf::new(24, 24, [0, 0, 0, 0]);
        // Brass feet
        s.rect(6, 19, 8, 21, GOLD_DK);
        s.rect(15, 19, 17, 21, GOLD_DK);
        // Twin top bells & hammer
        s.disc(6, 6, 3, GOLD);
        s.set(5, 5, GOLD_HI);
        s.disc(17, 6, 3, GOLD);
        s.set(16, 5, GOLD_HI);
        s.rect(11, 3, 12, 6, GOLD_HI);
        // Crimson clock body + cream dial
        s.disc(12, 13, 7, RED_DK);
        s.disc(12, 13, 6, RED);
        s.disc(12, 13, 5, cream);
        // Clock ticks & hands (11:55 panic!)
        s.set(12, 9, RED);
        s.set(16, 13, RED);
        s.set(12, 17, RED);
        s.set(8, 13, RED);
        s.line(12, 13, 12, 9, INK);
        s.line(12, 13, 15, 11, RED_DK);
        s.set(12, 13, RED);
        s.outline(INK);
        sprites.push(s);
    }
    // 27: Office Yellow Sticky Note (`ScopeCreep` StickyNote)
    {
        let note: Rgba = [250, 226, 98, 255];
        let note_hi: Rgba = [255, 244, 168, 255];
        let note_sh: Rgba = [194, 154, 48, 255];
        let mut s = PxBuf::new(24, 24, [0, 0, 0, 0]);
        s.rect(4, 5, 19, 19, note);
        s.line(4, 5, 19, 5, note_hi);
        s.line(4, 5, 4, 19, note_hi);
        s.line(4, 19, 15, 19, note_sh);
        s.line(19, 5, 19, 15, note_sh);
        // Folded dog-ear bottom-right corner
        for k in 0..4i32 {
            s.rect(16 + k, 16 + k, 19, 19, [0, 0, 0, 0]);
        }
        s.rect(15, 15, 18, 18, note_sh);
        s.line(15, 15, 18, 15, note_hi);
        s.line(15, 15, 15, 18, note_hi);
        // Scribbled requirements lines + crimson pushpin
        s.line(6, 9, 16, 9, INK);
        s.line(6, 12, 14, 12, INK);
        s.line(6, 15, 12, 15, INK);
        s.disc(12, 5, 2, RED);
        s.set(11, 4, RED_HI);
        s.outline(INK);
        sprites.push(s);
    }
    // 28: Blazing Gold P0 Urgent Sticky Note (`ScopeCreep` GoldStickyNote)
    {
        let mut s = PxBuf::new(24, 24, [0, 0, 0, 0]);
        s.rect(4, 4, 19, 19, GOLD);
        s.bevel_box(4, 4, 19, 19, GOLD_HI, GOLD_DK);
        s.rect(5, 5, 18, 7, GOLD_HI);
        // Bold crimson P0 exclamation mark
        s.rect(11, 7, 12, 13, RED);
        s.rect(11, 15, 12, 17, RED);
        s.set(11, 7, RED_HI);
        // Corner sheen
        s.set(6, 6, WHITE);
        s.set(17, 17, WHITE);
        s.outline(INK);
        sprites.push(s);
    }
    // 29: Pulsing Emerald-Violet Bug Egg (`Brood` BugEgg)
    {
        let mut s = PxBuf::new(24, 24, [0, 0, 0, 0]);
        s.disc(12, 13, 7, GREEN_DK);
        s.disc(12, 11, 6, GREEN_DK);
        s.disc(12, 13, 6, GREEN);
        s.disc(12, 11, 5, GREEN);
        // Glowing lime rim highlight + spots
        s.disc(10, 9, 2, GREEN_HI);
        s.set(9, 8, WHITE);
        s.rect(14, 13, 16, 15, GREEN_HI);
        // Violet coupling crack veins
        s.line(9, 12, 12, 14, VIOLET);
        s.line(12, 14, 15, 11, VIOLET);
        s.line(12, 14, 11, 18, VIOLET_HI);
        s.outline(INK);
        sprites.push(s);
    }
    // 30: Audit Bill Drone (`DebtCollector` / `Nasdaq` BillDrone)
    {
        let steel: Rgba = [52, 48, 74, 255];
        let mut s = PxBuf::new(24, 24, [0, 0, 0, 0]);
        // Side thruster wings
        s.rect(2, 10, 6, 14, RED_DK);
        s.rect(3, 11, 5, 13, RED);
        s.rect(17, 10, 21, 14, RED_DK);
        s.rect(18, 11, 20, 13, RED);
        // Top antenna
        s.line(12, 3, 12, 7, GOLD);
        s.set(12, 3, RED_HI);
        // Armored gold-rimmed drone core + red audit lens
        s.disc(12, 12, 6, GOLD_DK);
        s.disc(12, 12, 5, GOLD);
        s.disc(12, 12, 4, steel);
        s.disc(12, 12, 2, RED);
        s.set(11, 11, WHITE);
        s.outline(INK);
        sprites.push(s);
    }
    // 31: Golden Pay Raise Cash Stack (`Tyrant P3` / `Nasdaq` PayRaisePack)
    {
        let mut s = PxBuf::new(24, 24, [0, 0, 0, 0]);
        // Stacked bills
        s.rect(3, 9, 20, 17, GREEN_DK);
        s.rect(4, 8, 19, 15, GREEN);
        s.rect(5, 7, 18, 13, GREEN_HI);
        s.rect(6, 8, 17, 12, GREEN);
        // Golden currency strap
        s.rect(10, 7, 13, 17, GOLD);
        s.line(10, 7, 10, 17, GOLD_HI);
        s.line(13, 7, 13, 17, GOLD_DK);
        // Sparkle star above
        s.line(18, 3, 18, 7, GOLD_HI);
        s.line(16, 5, 20, 5, GOLD_HI);
        s.set(18, 5, WHITE);
        s.outline(INK);
        sprites.push(s);
    }
    // 32: Punch-In Hologram Decoy Standee (`ActiveArtifact::PunchInDecoy`)
    {
        let mut s = PxBuf::new(24, 24, [0, 0, 0, 0]);
        // Base pedestal
        s.rect(6, 19, 17, 21, GREEN_DK);
        s.line(7, 19, 16, 19, GREEN_HI);
        // Holographic standee body + head
        s.rect(7, 11, 16, 19, GREEN_DK);
        s.rect(8, 12, 15, 18, GREEN);
        s.disc(12, 7, 4, GREEN);
        s.disc(12, 7, 3, GREEN_HI);
        // Smiley visor eyes + coffee badge
        s.set(10, 7, INK);
        s.set(13, 7, INK);
        s.line(10, 9, 13, 9, INK);
        s.rect(10, 13, 13, 16, CYAN);
        s.set(11, 14, WHITE);
        s.outline(INK);
        sprites.push(s);
    }
    // 33: Docker-Compose Mini-Turret (`ActiveArtifact::DockerCompose`)
    {
        let steel: Rgba = [66, 78, 108, 255];
        let steel_hi: Rgba = [132, 156, 196, 255];
        let mut s = PxBuf::new(24, 24, [0, 0, 0, 0]);
        // Tripod legs
        s.line(7, 17, 5, 21, steel);
        s.line(16, 17, 18, 21, steel);
        s.line(12, 17, 12, 21, steel);
        // Armored Docker container body
        s.rect(5, 9, 18, 17, CYAN_DK);
        s.rect(6, 10, 17, 16, CYAN);
        s.line(6, 10, 17, 10, CYAN_HI);
        // Container ribs
        s.line(9, 11, 9, 15, CYAN_DK);
        s.line(14, 11, 14, 15, CYAN_DK);
        // Twin turret head & glowing barrel
        s.rect(8, 5, 15, 9, steel);
        s.line(8, 5, 15, 5, steel_hi);
        s.rect(15, 6, 21, 8, steel_hi);
        s.rect(20, 6, 21, 8, WHITE);
        s.outline(INK);
        sprites.push(s);
    }

    // --- 34..36: 16x16 Transformation Pixel Sprites ---
    // 34: Cyber Cat God Homing Laser-Cat Missile (`ProjStyle::MiniCat`)
    {
        let pink: Rgba = [248, 96, 214, 255];
        let pink_hi: Rgba = [255, 188, 246, 255];
        let mut s = PxBuf::new(16, 16, [0, 0, 0, 0]);
        // Pointed cat ears
        s.rect(4, 3, 6, 6, VIOLET);
        s.rect(10, 3, 12, 6, VIOLET);
        s.set(5, 4, pink_hi);
        s.set(11, 4, pink_hi);
        // Cat head
        s.disc(8, 9, 4, VIOLET);
        s.disc(8, 9, 3, pink);
        // Glowing cyan visor eyes
        s.rect(5, 8, 7, 9, CYAN);
        s.rect(9, 8, 11, 9, CYAN);
        s.set(6, 8, WHITE);
        s.set(10, 8, WHITE);
        s.set(8, 11, pink_hi);
        s.outline(INK);
        sprites.push(s);
    }
    // 35: Shiny Pixel Gold Coin (`CapitalDebt` coin fountain)
    {
        let mut s = PxBuf::new(16, 16, [0, 0, 0, 0]);
        s.disc(8, 8, 5, GOLD_DK);
        s.disc(8, 8, 4, GOLD);
        s.line(6, 5, 9, 5, GOLD_HI);
        s.line(5, 6, 5, 9, GOLD_HI);
        s.rect(7, 6, 8, 10, GOLD_HI);
        s.set(7, 6, WHITE);
        s.outline(INK);
        sprites.push(s);
    }

    let mut doc = mirx::Document::new();
    let mut primary = None;
    let cols = 7usize;
    let rows = sprites.len().div_ceil(cols);
    let cell = 128 + 8;
    let pw = cols * cell + 8;
    let ph = rows * cell + 8;
    let mut preview = vec![[20, 18, 34, 255]; pw * ph];

    for (i, sp) in sprites.iter().enumerate() {
        let chunk = push_i4_chunk(&mut doc, sp.w, sp.h, &sp.px, true);
        if primary.is_none() {
            primary = Some(chunk);
        }
        let col = i % cols;
        let row = i / cols;
        let scale = if sp.w <= 16 {
            6
        } else if sp.w <= 32 {
            4
        } else {
            2
        };
        let ox = 8 + col * cell + (128 - sp.w * scale) / 2;
        let oy = 8 + row * cell + (128 - sp.h * scale) / 2;
        for y in 0..sp.h {
            for x in 0..sp.w {
                let c = sp.px[y * sp.w + x];
                if c[3] == 0 {
                    continue;
                }
                for dy in 0..scale {
                    for dx in 0..scale {
                        let dst = &mut preview[(oy + y * scale + dy) * pw + (ox + x * scale + dx)];
                        let a = usize::from(c[3]);
                        let inv = 255 - a;
                        dst[0] = ((usize::from(c[0]) * a + usize::from(dst[0]) * inv) / 255) as u8;
                        dst[1] = ((usize::from(c[1]) * a + usize::from(dst[1]) * inv) / 255) as u8;
                        dst[2] = ((usize::from(c[2]) * a + usize::from(dst[2]) * inv) / 255) as u8;
                    }
                }
            }
        }
    }
    if let Some(p) = primary {
        doc.set_primary(p).unwrap();
    }
    let bytes = doc.encode(&EncodeOptions::new()).unwrap();
    (bytes, (pw, ph, preview))
}
