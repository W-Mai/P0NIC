#!/usr/bin/env python3
"""
Deterministic all-platform icon generator for P0NIC (pure Python stdlib — zero Pillow/ffmpeg deps).

Reads the lossless 80x80 approved pixel-art master (`assets/icons/master_80.png`) and generates:
  - macOS:   `assets/icons/macos_1024.png` (Apple HIG 824/1024 Squircle, n=5, soft shadow)
             + optional `.icns` via `--icns <out.icns>` (using native `iconutil` on macOS)
  - Windows: `assets/icons/p0nic.ico` (16/24/32/48/64/128/256px multi-res ICO for `build.rs`)
  - Linux:   `assets/icons/p0nic-512.png` + `assets/icons/p0nic.svg`
  - iOS:     `assets/icons/ios_1024.png` (1024x1024 full-bleed opaque PNG)
  - Android: `assets/icons/android_bg_432.png`, `assets/icons/android_fg_432.png`,
             `assets/icons/android_legacy_512.png` (Adaptive 108dp + 66dp safe zone)
  - Harmony: `assets/icons/harmony_512.png` (512x512 full-bleed opaque PNG)
  - Web/PWA: `docs/assets/favicon.svg`, `docs/assets/icon-192.png`,
             `docs/assets/icon-512.png`, `docs/assets/apple-touch-icon.png` (180x180)

Usage:
  python3 tools/gen_icons.py
  python3 tools/gen_icons.py --icns dist/P0NIC.app/Contents/Resources/AppIcon.icns
"""
import argparse
import base64
import math
import os
import shutil
import struct
import subprocess
import tempfile
import zlib

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
MASTER_PATH = os.path.join(ROOT, "assets", "icons", "master_80.png")
ICONS_DIR = os.path.join(ROOT, "assets", "icons")
DOCS_ASSETS = os.path.join(ROOT, "docs", "assets")


def clamp(v: float, lo: float = 0.0, hi: float = 255.0) -> float:
    return lo if v < lo else (hi if v > hi else v)


def smoothstep(e0: float, e1: float, x: float) -> float:
    if e1 == e0:
        return 1.0 if x >= e1 else 0.0
    t = max(0.0, min(1.0, (x - e0) / (e1 - e0)))
    return t * t * (3.0 - 2.0 * t)


def paeth(a: int, b: int, c: int) -> int:
    p = a + b - c
    pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
    if pa <= pb and pa <= pc:
        return a
    if pb <= pc:
        return b
    return c


def read_png_rgba(path: str):
    """Pure-Python PNG decoder for 8-bit RGB/RGBA non-interlaced images."""
    with open(path, "rb") as f:
        data = f.read()
    assert data[:8] == b"\x89PNG\r\n\x1a\n", f"Not a PNG file: {path}"
    pos = 8
    w = h = color_type = 0
    idat = bytearray()
    while pos < len(data):
        length = struct.unpack(">I", data[pos : pos + 4])[0]
        tag = data[pos + 4 : pos + 8]
        body = data[pos + 8 : pos + 8 + length]
        pos += 12 + length
        if tag == b"IHDR":
            w, h, bit_depth, color_type, comp, filt, interlace = struct.unpack(">IIBBBBB", body)
            assert bit_depth == 8 and color_type in (2, 6) and interlace == 0, (
                f"Unsupported PNG format in {path}: bd={bit_depth} ct={color_type} il={interlace}"
            )
        elif tag == b"IDAT":
            idat.extend(body)
        elif tag == b"IEND":
            break
    raw = zlib.decompress(bytes(idat))
    bpp = 4 if color_type == 6 else 3
    stride = w * bpp
    recon = bytearray(h * stride)
    src_i = 0
    for y in range(h):
        ftype = raw[src_i]
        src_i += 1
        row_off = y * stride
        prev_off = (y - 1) * stride
        for x in range(stride):
            v = raw[src_i]
            src_i += 1
            a = recon[row_off + x - bpp] if x >= bpp else 0
            b = recon[prev_off + x] if y > 0 else 0
            c = recon[prev_off + x - bpp] if (y > 0 and x >= bpp) else 0
            if ftype == 0:
                recon[row_off + x] = v
            elif ftype == 1:
                recon[row_off + x] = (v + a) & 0xFF
            elif ftype == 2:
                recon[row_off + x] = (v + b) & 0xFF
            elif ftype == 3:
                recon[row_off + x] = (v + ((a + b) >> 1)) & 0xFF
            elif ftype == 4:
                recon[row_off + x] = (v + paeth(a, b, c)) & 0xFF
            else:
                raise ValueError(f"Unknown PNG filter {ftype}")
    if bpp == 4:
        return w, h, recon
    rgba = bytearray(w * h * 4)
    for i in range(w * h):
        rgba[i * 4 : i * 4 + 3] = recon[i * 3 : i * 3 + 3]
        rgba[i * 4 + 3] = 255
    return w, h, rgba


def encode_png(w: int, h: int, rgba: bytearray) -> bytes:
    raw = bytearray()
    stride = w * 4
    for y in range(h):
        raw.append(0)
        raw.extend(rgba[y * stride : (y + 1) * stride])

    def chunk(tag: bytes, body: bytes) -> bytes:
        return (
            struct.pack(">I", len(body))
            + tag
            + body
            + struct.pack(">I", zlib.crc32(tag + body) & 0xFFFFFFFF)
        )

    ihdr = struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0)
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", ihdr)
        + chunk(b"IDAT", zlib.compress(bytes(raw), 9))
        + chunk(b"IEND", b"")
    )


def write_png(path: str, w: int, h: int, rgba: bytearray):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "wb") as f:
        f.write(encode_png(w, h, rgba))


def sample_master(mw: int, mh: int, mrgba: bytearray, u0: float, v0: float, u1: float, v1: float, crisp: bool):
    """Sample normalized [0,1]x[0,1] master rect: nearest when upscaling, area-box when downscaling."""
    if crisp:
        px = max(0, min(mw - 1, int(((u0 + u1) * 0.5) * mw)))
        py = max(0, min(mh - 1, int(((v0 + v1) * 0.5) * mh)))
        i = (py * mw + px) * 4
        return float(mrgba[i]), float(mrgba[i + 1]), float(mrgba[i + 2])
    # Exact sub-pixel box average for tiny 16-64px icon legibility (preserves MilkFrog + white X!)
    fx0 = max(0.0, u0 * mw)
    fy0 = max(0.0, v0 * mh)
    fx1 = min(float(mw), u1 * mw)
    fy1 = min(float(mh), v1 * mh)
    ix0, ix1 = max(0, int(math.floor(fx0))), min(mw - 1, int(math.floor(max(fx0, fx1 - 1e-6))))
    iy0, iy1 = max(0, int(math.floor(fy0))), min(mh - 1, int(math.floor(max(fy0, fy1 - 1e-6))))
    sr = sg = sb = sw = 0.0
    for y in range(iy0, iy1 + 1):
        wy = min(fy1, y + 1.0) - max(fy0, float(y))
        if wy <= 0.0:
            continue
        for x in range(ix0, ix1 + 1):
            wx = min(fx1, x + 1.0) - max(fx0, float(x))
            if wx <= 0.0:
                continue
            w = wx * wy
            i = (y * mw + x) * 4
            sr += mrgba[i] * w
            sg += mrgba[i + 1] * w
            sb += mrgba[i + 2] * w
            sw += w
    if sw <= 1e-6:
        return 16.0, 14.0, 32.0
    # Subtle contrast boost at small sizes so the crimson P0 button & MilkFrog silhouette pop!
    r = clamp((sr / sw - 128.0) * 1.08 + 128.0)
    g = clamp((sg / sw - 128.0) * 1.08 + 128.0)
    b = clamp((sb / sw - 128.0) * 1.08 + 128.0)
    return r, g, b


def render_macos_squircle(mw: int, mh: int, mrgba: bytearray, size: int) -> bytearray:
    """Apple HIG 824/1024 superellipse (n=5) with 5x5 edge SSAA, subtle glass bevel & drop shadow."""
    out = bytearray(size * size * 4)
    pad = size * (100.0 / 1024.0)
    inner = size - pad * 2.0
    cx = cy = size * 0.5
    r = inner * 0.5
    n = 5.0
    sub5 = (0.1, 0.3, 0.5, 0.7, 0.9)
    crisp = inner >= mw

    for y in range(size):
        v0 = (y - pad) / inner
        v1 = (y + 1.0 - pad) / inner
        for x in range(size):
            dx0 = abs((x + 0.5 - cx) / r)
            dy0 = abs((y + 0.5 - cy) / r)
            d_edge = (dx0 ** n + dy0 ** n) ** (1.0 / n)

            if d_edge < 0.962:
                cov = 1.0
            elif d_edge > 1.038:
                cov = 0.0
            else:
                hits = 0
                for sy in sub5:
                    dy = abs((y + sy - cy) / r)
                    dyn = dy ** n
                    for sx in sub5:
                        dx = abs((x + sx - cx) / r)
                        if (dx ** n + dyn) <= 1.0:
                            hits += 1
                cov = hits / 25.0

            sdx = abs((x + 0.5 - cx) / (r * 1.025))
            sdy = abs((y + 0.5 - (cy + size * 0.022)) / (r * 1.025))
            sd = (sdx ** n + sdy ** n) ** (1.0 / n)
            sa = (max(0.0, 1.0 - max(0.0, sd - 0.975) / 0.16) ** 2.25) * 0.36 if sd < 1.135 else 0.0

            i = (y * size + x) * 4
            if cov > 0.0:
                u0 = (x - pad) / inner
                u1 = (x + 1.0 - pad) / inner
                rr, gg, bb = sample_master(mw, mh, mrgba, u0, v0, u1, v1, crisp)
                if size >= 64 and 0.960 < d_edge < 0.995:
                    rim = smoothstep(0.960, 0.978, d_edge) * smoothstep(0.995, 0.982, d_edge) * 0.24 * cov
                    rr += (255.0 - rr) * rim
                    gg += (255.0 - gg) * rim
                    bb += (255.0 - bb) * rim
                out_a = cov + sa * (1.0 - cov)
                if out_a > 1e-4:
                    out[i] = int(clamp((rr * cov) / out_a))
                    out[i + 1] = int(clamp((gg * cov) / out_a))
                    out[i + 2] = int(clamp((bb * cov) / out_a))
                    out[i + 3] = int(clamp(out_a * 255.0))
            elif sa > 0.0:
                out[i + 3] = int(clamp(sa * 255.0))
    return out


def render_rounded_badge(mw: int, mh: int, mrgba: bytearray, size: int, pad_ratio: float = 0.03) -> bytearray:
    """Transparent-corner rounded pixel badge for Windows .ico & Linux PNG."""
    out = bytearray(size * size * 4)
    pad = size * pad_ratio if size >= 32 else 0.0
    inner = size - pad * 2.0
    rad = inner * 0.18
    cx = cy = size * 0.5
    hx = hy = inner * 0.5 - rad
    crisp = inner >= mw

    for y in range(size):
        dy = max(0.0, abs((y + 0.5) - cy) - hy)
        v0 = (y - pad) / inner
        v1 = (y + 1.0 - pad) / inner
        for x in range(size):
            dx = max(0.0, abs((x + 0.5) - cx) - hx)
            d = math.hypot(dx, dy) - rad
            cov = smoothstep(0.75, -0.75, d)
            if cov > 0.0:
                u0 = (x - pad) / inner
                u1 = (x + 1.0 - pad) / inner
                rr, gg, bb = sample_master(mw, mh, mrgba, u0, v0, u1, v1, crisp)
                if size >= 64 and -2.2 < d < -0.3:
                    rim = smoothstep(-2.2, -1.0, d) * 0.18 * cov
                    rr += (255.0 - rr) * rim
                    gg += (255.0 - gg) * rim
                    bb += (255.0 - bb) * rim
                i = (y * size + x) * 4
                out[i] = int(clamp(rr))
                out[i + 1] = int(clamp(gg))
                out[i + 2] = int(clamp(bb))
                out[i + 3] = int(clamp(cov * 255.0))
    return out


def render_full_bleed(mw: int, mh: int, mrgba: bytearray, size: int) -> bytearray:
    """Opaque full-bleed square icon for iOS AppIcon, HarmonyOS, Android legacy & PWA."""
    out = bytearray(size * size * 4)
    crisp = size >= mw
    for y in range(size):
        v0, v1 = y / size, (y + 1.0) / size
        for x in range(size):
            u0, u1 = x / size, (x + 1.0) / size
            rr, gg, bb = sample_master(mw, mh, mrgba, u0, v0, u1, v1, crisp)
            i = (y * size + x) * 4
            out[i] = int(clamp(rr))
            out[i + 1] = int(clamp(gg))
            out[i + 2] = int(clamp(bb))
            out[i + 3] = 255
    return out


def render_android_adaptive(mw: int, mh: int, mrgba: bytearray, size: int = 432):
    """
    Android Adaptive Icon (108dp canvas @ xxxhdpi = 432px, safe core = 66dp = 264px).
      - bg: Full-bleed dark-indigo server room with subtle crimson alarm radial glow
      - fg: Approved 80x80 P2 pixel art framed comfortably inside ~70% safe zone (304x304)
            with clean dark rounded border & soft drop shadow so circular/teardrop launcher
            masks NEVER slice off MilkFrog or the glowing P0 button!
    """
    bg = bytearray(size * size * 4)
    fg = bytearray(size * size * 4)

    for y in range(size):
        vy = y / (size - 1)
        for x in range(size):
            vx = x / (size - 1)
            db = math.hypot((vx - 0.72) / 0.58, (vy - 0.42) / 0.56)
            rg = max(0.0, 1.0 - db) ** 2.0
            r = 19.0 + (1.0 - vy) * 10.0 + rg * 86.0
            g = 18.0 + (1.0 - vy) * 8.0 + rg * 12.0
            b = 38.0 + (1.0 - vy) * 14.0 + rg * 20.0
            i = (y * size + x) * 4
            bg[i] = int(clamp(r))
            bg[i + 1] = int(clamp(g))
            bg[i + 2] = int(clamp(b))
            bg[i + 3] = 255

    # Foreground tile sized 296x296 centered in 432x432 (sits comfortably inside 66dp-72dp mask!)
    tile = 296.0
    pad = (size - tile) * 0.5
    rad = 44.0
    cx = cy = size * 0.5
    hx = hy = tile * 0.5 - rad
    for y in range(size):
        dy = max(0.0, abs((y + 0.5) - cy) - hy)
        v0, v1 = (y - pad) / tile, (y + 1.0 - pad) / tile
        for x in range(size):
            dx = max(0.0, abs((x + 0.5) - cx) - hx)
            d = math.hypot(dx, dy) - rad
            cov = smoothstep(1.0, -1.0, d)
            if cov > 0.0:
                u0, u1 = (x - pad) / tile, (x + 1.0 - pad) / tile
                rr, gg, bb = sample_master(mw, mh, mrgba, u0, v0, u1, v1, True)
                # Subtle 3px glowing crimson/indigo edge seam so foreground melts cleanly into bg
                if -4.0 < d < 0.0:
                    rim = smoothstep(-4.0, -1.0, d) * 0.35
                    rr = rr * (1.0 - rim) + 96.0 * rim
                    gg = gg * (1.0 - rim) + 74.0 * rim
                    bb = bb * (1.0 - rim) + 128.0 * rim
                i = (y * size + x) * 4
                fg[i] = int(clamp(rr))
                fg[i + 1] = int(clamp(gg))
                fg[i + 2] = int(clamp(bb))
                fg[i + 3] = int(clamp(cov * 255.0))
    return bg, fg


def build_ico(mw: int, mh: int, mrgba: bytearray, out_path: str):
    """Write a multi-resolution Windows .ico embedding PNG frames (16, 24, 32, 48, 64, 128, 256)."""
    sizes = (16, 24, 32, 48, 64, 128, 256)
    images = []
    for sz in sizes:
        rgba = render_rounded_badge(mw, mh, mrgba, sz)
        images.append((sz, encode_png(sz, sz, rgba)))

    header = struct.pack("<HHH", 0, 1, len(images))
    dir_entries = bytearray()
    offset = 6 + 16 * len(images)
    payload = bytearray()
    for sz, png_bytes in images:
        dim = 0 if sz >= 256 else sz
        dir_entries.extend(
            struct.pack("<BBBBHHII", dim, dim, 0, 0, 1, 32, len(png_bytes), offset)
        )
        payload.extend(png_bytes)
        offset += len(png_bytes)

    os.makedirs(os.path.dirname(out_path), exist_ok=True)
    with open(out_path, "wb") as f:
        f.write(header + dir_entries + payload)


def build_pixel_svg(master_path: str, mw: int, mh: int) -> str:
    """Generate a compact (~2.9 KB), razor-sharp pixelated SVG embedding lossless master_80.png."""
    with open(master_path, "rb") as f:
        b64 = base64.b64encode(f.read()).decode("ascii")
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" '
        f'viewBox="0 0 {mw} {mh}" width="{mw}" height="{mh}">\n'
        "  <defs>\n"
        f'    <clipPath id="r"><rect width="{mw}" height="{mh}" rx="15" ry="15"/></clipPath>\n'
        "  </defs>\n"
        f'  <image width="{mw}" height="{mh}" clip-path="url(#r)" '
        'style="image-rendering:pixelated;image-rendering:crisp-edges" '
        f'href="data:image/png;base64,{b64}" xlink:href="data:image/png;base64,{b64}"/>\n'
        "</svg>\n"
    )


def build_icns(mw: int, mh: int, mrgba: bytearray, out_icns: str):
    """Build native macOS AppIcon.icns with per-size crisp HIG Squircle rendering via `iconutil`."""
    if not shutil.which("iconutil"):
        raise RuntimeError("iconutil not found (macOS only)")
    tmp = tempfile.mkdtemp(prefix="p0nic_icns_")
    try:
        iconset = os.path.join(tmp, "AppIcon.iconset")
        os.makedirs(iconset, exist_ok=True)
        # Render each required Apple iconset resolution directly from master_80.png!
        cache = {}
        for base in (16, 32, 128, 256, 512):
            for scale, suffix in ((1, ""), (2, "@2x")):
                px = base * scale
                if px not in cache:
                    cache[px] = render_macos_squircle(mw, mh, mrgba, px)
                write_png(os.path.join(iconset, f"icon_{base}x{base}{suffix}.png"), px, px, cache[px])
        os.makedirs(os.path.dirname(os.path.abspath(out_icns)), exist_ok=True)
        subprocess.check_call(["iconutil", "-c", "icns", iconset, "-o", out_icns])
    finally:
        shutil.rmtree(tmp, ignore_errors=True)


def main():
    ap = argparse.ArgumentParser(description="Generate all P0NIC platform icons from assets/icons/master_80.png")
    ap.add_argument("--icns", help="Only build a macOS .icns file at the given output path")
    args = ap.parse_args()

    mw, mh, mrgba = read_png_rgba(MASTER_PATH)
    assert mw == 80 and mh == 80, f"Expected 80x80 master, got {mw}x{mh}"

    if args.icns:
        build_icns(mw, mh, mrgba, args.icns)
        print(f"Built macOS ICNS: {args.icns}")
        return

    # 1. macOS 1024px HIG Squircle PNG (+ local AppIcon.icns if iconutil is available)
    write_png(os.path.join(ICONS_DIR, "macos_1024.png"), 1024, 1024, render_macos_squircle(mw, mh, mrgba, 1024))
    if shutil.which("iconutil"):
        build_icns(mw, mh, mrgba, os.path.join(ICONS_DIR, "AppIcon.icns"))

    # 2. Windows multi-res .ico
    build_ico(mw, mh, mrgba, os.path.join(ICONS_DIR, "p0nic.ico"))

    # 3. Linux PNG & SVG
    write_png(os.path.join(ICONS_DIR, "p0nic-512.png"), 512, 512, render_rounded_badge(mw, mh, mrgba, 512))
    svg_text = build_pixel_svg(MASTER_PATH, mw, mh)
    for svg_path in (os.path.join(ICONS_DIR, "p0nic.svg"), os.path.join(DOCS_ASSETS, "favicon.svg")):
        with open(svg_path, "w", encoding="utf-8") as f:
            f.write(svg_text)

    # 4. iOS 1024px full-bleed opaque AppIcon
    write_png(os.path.join(ICONS_DIR, "ios_1024.png"), 1024, 1024, render_full_bleed(mw, mh, mrgba, 1024))

    # 5. Android Adaptive Icon (bg + fg 432px) + Legacy 512px
    a_bg, a_fg = render_android_adaptive(mw, mh, mrgba, 432)
    write_png(os.path.join(ICONS_DIR, "android_bg_432.png"), 432, 432, a_bg)
    write_png(os.path.join(ICONS_DIR, "android_fg_432.png"), 432, 432, a_fg)
    write_png(os.path.join(ICONS_DIR, "android_legacy_512.png"), 512, 512, render_full_bleed(mw, mh, mrgba, 512))

    # 6. HarmonyOS NEXT 512px full-bleed opaque icon
    write_png(os.path.join(ICONS_DIR, "harmony_512.png"), 512, 512, render_full_bleed(mw, mh, mrgba, 512))

    # 7. Web / PWA icons
    write_png(os.path.join(DOCS_ASSETS, "icon-192.png"), 192, 192, render_full_bleed(mw, mh, mrgba, 192))
    write_png(os.path.join(DOCS_ASSETS, "icon-512.png"), 512, 512, render_full_bleed(mw, mh, mrgba, 512))
    write_png(os.path.join(DOCS_ASSETS, "apple-touch-icon.png"), 180, 180, render_full_bleed(mw, mh, mrgba, 180))

    # 8. Sync into native platform project directories when present
    sync_pairs = [
        (
            os.path.join(ICONS_DIR, "android_bg_432.png"),
            os.path.join(ROOT, "platforms", "android", "app", "src", "main", "res", "mipmap-xxxhdpi", "ic_launcher_background.png"),
        ),
        (
            os.path.join(ICONS_DIR, "android_fg_432.png"),
            os.path.join(ROOT, "platforms", "android", "app", "src", "main", "res", "mipmap-xxxhdpi", "ic_launcher_foreground.png"),
        ),
        (
            os.path.join(ICONS_DIR, "android_legacy_512.png"),
            os.path.join(ROOT, "platforms", "android", "app", "src", "main", "res", "mipmap-xxxhdpi", "ic_launcher.png"),
        ),
        (
            os.path.join(ICONS_DIR, "ios_1024.png"),
            os.path.join(ROOT, "platforms", "ios", "Assets.xcassets", "AppIcon.appiconset", "AppIcon-1024.png"),
        ),
        (
            os.path.join(ICONS_DIR, "harmony_512.png"),
            os.path.join(ROOT, "platforms", "harmony", "AppScope", "resources", "base", "media", "app_icon.png"),
        ),
        (
            os.path.join(ICONS_DIR, "harmony_512.png"),
            os.path.join(ROOT, "platforms", "harmony", "entry", "src", "main", "resources", "base", "media", "icon.png"),
        ),
    ]
    for src, dst in sync_pairs:
        if os.path.isdir(os.path.dirname(dst)):
            shutil.copy2(src, dst)

    print("Generated all P0NIC platform icons from assets/icons/master_80.png")


if __name__ == "__main__":
    main()
