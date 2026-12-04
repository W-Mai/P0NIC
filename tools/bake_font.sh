#!/bin/sh
# Re-bake assets/fonts/play_ui.mirx from Fusion Pixel 12px Mono zh-Hans (OFL 1.1).
#
#   tools/bake_font.sh
#
# 1. Build assets/fonts/potato_charset.txt: printable ASCII, UI punctuation,
#    every character in a src/**/*.rs string literal, GB2312 level 1 + level 2
#    hanzi and the game vocabulary, intersected with the font's real cmap.
# 2. Bake one 1-bit coverage strike per size with the icu tool.
# 3. Merge the strikes into one multi-representation FONT chunk.
#
# The pixel face is baked at whole multiples of its 12 px grid, so 12/16/20/24
# render exactly and every other size takes the nearest strike.
#
# Env: MIRU_DIR (default ../miru), MIRU_ICU_BIN, POTATO_FONT, POTATO_STRIKES.
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
miru=${MIRU_DIR:-"$root/../miru"}
icu=${MIRU_ICU_BIN:-"$miru/.local/tools/icu-sprite-stack"}
font=${POTATO_FONT:-"$miru/.local/nearby-font/fusion/nearby-pixel.otf"}
strikes=${POTATO_STRIKES:-"12 16 20 24"}
out="$root/assets/fonts/play_ui.mirx"
charset="$root/assets/fonts/potato_charset.txt"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# 1. charset ------------------------------------------------------------------
python3 - "$root/src" "$font" "$charset" <<'PY'
import pathlib
import struct
import sys

# UI punctuation, plus the symbols the previous atlas carried (deg, NE/SE
# arrows, star) so copy written against it keeps rendering.
UI_PUNCT = ("\u00b7\u00d7\u2192\u2190\u2191\u2193\u2026\u2014\u2013\uff05\uff0b\uff0d"
            "\uff1a\uff1b\uff0c\u3002\uff01\uff1f\uff08\uff09\u3010\u3011\u300a\u300b"
            "\u201c\u201d\u2018\u2019\u3001%+-:/"
            "\u00b0\u2197\u2198\u2605")

VOCAB = ("\u4f24\u5bb3 \u6b66\u5668 \u654c\u4eba \u5546\u5e97 \u8d2d\u4e70 \u51fa\u552e \u5237\u65b0 \u9501\u5b9a "
         "\u653b\u51fb \u62a4\u7532 \u95ea\u907f \u66b4\u51fb \u5c5e\u6027 \u6280\u80fd \u80dc\u5229 \u5931\u8d25 \u8bed\u8a00 "
         "\u9996\u9886 \u7cbe\u82f1 \u571f\u8c46 \u5144\u5f1f \u6ce2 \u7b49\u7ea7 \u7ecf\u9a8c \u6750\u6599 \u751f\u547d \u79fb\u901f "
         "\u5c04\u7a0b \u51b7\u5374 \u7a7f\u900f \u7206\u70b8 \u8fde\u9501 \u51fb\u9000 \u5438\u8840 \u56de\u590d "
         "\u8fd0\u6c14 \u6536\u83b7 \u78c1\u529b \u590d\u6d3b \u5b9d\u7bb1 \u9053\u5177 \u5347\u7ea7 \u9009\u62e9 \u6682\u505c \u7ee7\u7eed "
         "\u8fd4\u56de \u786e\u8ba4 \u5f00\u59cb \u91cd\u5f00 \u7ed3\u7b97 \u51fb\u6740 \u65f6\u95f4 \u5371\u9669 "
         "\u96be\u5ea6 \u89d2\u8272 \u804c\u4e1a \u5929\u8d4b \u7279\u6027 \u5957\u88c5 \u7a00\u6709 \u53f2\u8bd7 \u4f20\u8bf4 "
         "\u751f\u547d\u5077\u53d6 \u653b\u51fb\u901f\u5ea6 \u66b4\u51fb\u7387 \u66b4\u51fb\u4f24\u5bb3 \u62a4\u7532\u503c "
         "\u95ea\u907f\u7387 \u79fb\u52a8\u901f\u5ea6 \u62fe\u53d6\u8303\u56f4 \u6536\u83b7\u91cf \u8fd0\u6c14\u503c \u6700\u5927\u751f\u547d "
         "\u751f\u547d\u518d\u751f \u4f24\u5bb3\u52a0\u6210 \u8fdc\u7a0b \u8fd1\u6218 \u5143\u7d20 \u706b\u7130 \u51b0\u971c "
         "\u95ea\u7535 \u6bd2\u7d20 \u53ec\u5524 \u65e0\u4eba\u673a \u70ae\u5854 \u5730\u96f7 \u56fe\u817e \u51b2\u523a \u65e0\u654c "
         "\u62a4\u76fe \u6cbb\u7597 \u589e\u76ca \u51cf\u76ca \u8bcd\u6761 \u54c1\u8d28 \u5f3a\u5316 \u5408\u6210 \u6ee1\u7ea7 "
         "\u4e0b\u4e00\u6ce2 \u8bbe\u7f6e \u97f3\u91cf \u97f3\u4e50 \u97f3\u6548 \u5b58\u6863 \u8bb0\u5f55 \u6700\u4f73 \u6700\u9ad8 "
         "\u603b\u8ba1 \u672c\u5c40 \u7edf\u8ba1 \u9762\u677f \u5173\u95ed \u5f00\u542f \u5207\u6362 \u4e2d\u82f1 \u53cc\u8bed "
         "\u6807\u9898 \u961f\u4f0d \u7ade\u6280\u573a \u5e78\u5b58\u8005").replace(" ", "")


def gb2312_hanzi():
    out = []
    for row in range(0xB0, 0xF8):
        for col in range(0xA1, 0xFF):
            try:
                out.append(bytes([row, col]).decode("gb2312"))
            except UnicodeDecodeError:
                pass
    return out


def literal_chars(source):
    """Mirror tests/font_coverage.rs: characters inside string literals."""
    chars = set()
    for line in source.splitlines():
        inside = False
        escaped = False
        previous = " "
        for scalar in line:
            keep = False
            if inside:
                if escaped:
                    escaped = False
                elif scalar == "\\":
                    escaped = True
                elif scalar == '"':
                    inside = False
                else:
                    keep = True
            else:
                if scalar == "/" and previous == "/":
                    inside = False
                    previous = "\n"
                    continue
                if scalar == '"' and previous != "'" and previous != "\n":
                    inside = True
            if previous != "\n":
                previous = scalar
            if keep:
                chars.add(scalar)
    return chars


def read_cmap(path):
    data = pathlib.Path(path).read_bytes()
    num_tables = struct.unpack_from(">H", data, 4)[0]
    tables = {}
    for index in range(num_tables):
        offset = 12 + 16 * index
        tables[data[offset:offset + 4]] = struct.unpack_from(">II", data, offset + 8)
    base = tables[b"cmap"][0]
    best = None
    for index in range(struct.unpack_from(">H", data, base + 2)[0]):
        platform, encoding, sub = struct.unpack_from(">HHI", data, base + 4 + 8 * index)
        fmt = struct.unpack_from(">H", data, base + sub)[0]
        rank = {(3, 10): 5, (0, 4): 4, (0, 6): 4, (3, 1): 3}.get((platform, encoding), 0)
        if fmt not in (4, 12):
            rank = 0
        if best is None or rank > best[0]:
            best = (rank, base + sub, fmt)
    _, offset, fmt = best
    mapping = {}
    if fmt == 12:
        for group in range(struct.unpack_from(">I", data, offset + 12)[0]):
            start, end, glyph = struct.unpack_from(">III", data, offset + 16 + 12 * group)
            for code in range(start, end + 1):
                mapping[code] = glyph + (code - start)
    else:
        seg_x2 = struct.unpack_from(">H", data, offset + 6)[0]
        seg = seg_x2 // 2
        ends = struct.unpack_from(">%dH" % seg, data, offset + 14)
        starts = struct.unpack_from(">%dH" % seg, data, offset + 16 + seg_x2)
        deltas = struct.unpack_from(">%dh" % seg, data, offset + 16 + 2 * seg_x2)
        range_base = offset + 16 + 3 * seg_x2
        ranges = struct.unpack_from(">%dH" % seg, data, range_base)
        for index in range(seg):
            for code in range(starts[index], ends[index] + 1):
                if code == 0xFFFF:
                    continue
                if ranges[index] == 0:
                    glyph = (code + deltas[index]) & 0xFFFF
                else:
                    at = range_base + 2 * index + ranges[index] + 2 * (code - starts[index])
                    glyph = struct.unpack_from(">H", data, at)[0]
                    if glyph != 0:
                        glyph = (glyph + deltas[index]) & 0xFFFF
                if glyph:
                    mapping[code] = glyph
    return mapping


def main():
    src_root, font, out = sys.argv[1], sys.argv[2], pathlib.Path(sys.argv[3])
    wanted = set(chr(code) for code in range(0x20, 0x7F))
    wanted |= set(UI_PUNCT)
    wanted |= set(VOCAB)
    wanted |= set(gb2312_hanzi())
    for path in sorted(pathlib.Path(src_root).rglob("*.rs")):
        wanted |= literal_chars(path.read_text(encoding="utf-8"))
    wanted = {char for char in wanted if char == " " or not char.isspace()}
    cmap = read_cmap(font)
    kept = sorted(char for char in wanted if ord(char) in cmap)
    dropped = sorted(char for char in wanted if ord(char) not in cmap)
    body = "".join(kept)
    out.write_text("\n".join(body[index:index + 64] for index in range(0, len(body), 64)) + "\n",
                   encoding="utf-8")
    print("charset: %d wanted, %d baked, %d dropped (font has no glyph)" % (
        len(wanted), len(kept), len(dropped)))
    if dropped:
        print("  dropped: " + "".join(dropped))


main()
PY

# 2. strikes ------------------------------------------------------------------
stem=$(basename "$font")
stem=${stem%.*}
inputs=""
for size in $strikes; do
    "$icu" bake-font "$font" --size "$size" --bit-depth 1 --format gray \
        --charset-file "$charset" -O "$work" -r
    inputs="$inputs $work/${stem}_coverage_${size}.mirx"
done

# 3. merge --------------------------------------------------------------------
mkdir -p "$work/merge/src"
cat > "$work/merge/Cargo.toml" <<EOF
[package]
name = "merge-font-strikes"
version = "0.0.0"
edition = "2024"

[dependencies]
mirx = { path = "$miru/mirx" }
EOF
cat > "$work/merge/src/main.rs" <<'RS'
//! Merge single-strike MIRX fonts into one multi-representation FONT chunk.
//! Mirrors miru's gallery/examples/tools/merge_font_strikes.rs, but opens the
//! inputs and writes the document with host payload limits: a GB2312-wide
//! atlas exceeds mirx's embedded profile (4096 glyphs, 512 KiB shaping).

use mirx::document::EncodeOptions;
use mirx::font::{Font, FontAsset, RepresentationAsset};
use mirx::reader::{PayloadLimits, ReadOptions};
use mirx::{ChunkType, Document, Reader};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 3 {
        return Err("usage: merge-font-strikes in1.mirx in2.mirx [...] out.mirx".into());
    }
    let out = args.last().expect("inputs followed by output");
    let options = ReadOptions::new().with_payload_limits(PayloadLimits::HOST);
    let mut fonts = Vec::new();
    for path in &args[..args.len() - 1] {
        let bytes = std::fs::read(path)?;
        let reader = Reader::open_with(&bytes, &options).map_err(|e| format!("reader {e:?}"))?;
        let mut chunks = reader.chunks().filter(|c| c.chunk_type() == ChunkType::FONT);
        let chunk = chunks.next().ok_or("FONT missing")?;
        if chunks.next().is_some() {
            return Err("exactly one FONT chunk per input is required".into());
        }
        fonts.push(Font::decode(chunk.payload()).map_err(|e| format!("decode {e:?}"))?);
    }
    let first = fonts.first().ok_or("fonts missing")?;
    let mut reps = Vec::new();
    let mut maps = Vec::new();
    let mut surfaces = Vec::new();
    let mut metrics = Vec::new();
    for (index, font) in fonts.iter().enumerate() {
        if font.face() != first.face()
            || font.advance_source() != first.advance_source()
            || font.cmap() != first.cmap()
            || font.glyph_ids() != first.glyph_ids()
        {
            return Err("font faces, advances or glyph identities differ".into());
        }
        if font.representation_count() != 1 || font.surface_count() != 1 {
            return Err("one strike per input".into());
        }
        let surface = font.surface(0).ok_or("surface missing")?;
        maps.push(surface.map().atlas_map().ok_or("atlas required")?);
        reps.push(
            RepresentationAsset::new(
                font.representation(0).ok_or("representation missing")?.metadata(),
                index as u16,
            )
            .with_atlas_map(index as u32),
        );
        surfaces.push(surface);
        metrics.extend_from_slice(font.raster_metrics());
    }
    let mut asset = FontAsset::new(first.face(), first.cmap(), first.advance_source())
        .with_rasters(&reps, &metrics, &surfaces)
        .with_atlas_maps(&maps);
    if let Some(ids) = first.glyph_ids() {
        asset = asset.with_glyph_ids(ids);
    }
    let font = Font::from_asset(asset, &PayloadLimits::HOST).map_err(|e| format!("asset {e:?}"))?;
    let mut document = Document::new_with_limits(PayloadLimits::HOST);
    document.push_font(&font).map_err(|e| format!("document {e:?}"))?;
    let bytes = document
        .encode(&EncodeOptions::new())
        .map_err(|e| format!("encode {e:?}"))?;
    std::fs::write(out, &bytes)?;
    println!("{} strikes, {} bytes -> {out}", fonts.len(), bytes.len());
    Ok(())
}
RS
# shellcheck disable=SC2086
(cd "$work/merge" && cargo run --release --offline --quiet -- $inputs "$out")

"$icu" info "$out"
