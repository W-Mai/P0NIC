#!/bin/sh
# Re-bake the two UI atlases from their OFL pixel faces.
#
#   POTATO_BAKE_CONFIRM=1 tools/bake_font.sh
#
# 1. Rebuild assets/fonts/potato_charset.txt and potato_charset_patch.txt from
#    src/**/*.rs + tests/**/*.rs plus printable ASCII, UI punctuation, game
#    vocabulary and a compact curated fallback (~1,600-2,000 chars total, no
#    6,286-char GB2312 bloat), split by each font's real cmap.
# 2. Bake one 1-bit coverage strike per size with the icu tool, for both faces.
# 3. Merge each face's strikes into one multi-representation FONT chunk.
#
# play_ui.mirx is Ark Pixel 12px Mono zh-Hans, the primary face.
# play_ui_patch.mirx is Fusion Pixel 12px Mono zh-Hans and carries only the
# characters Ark lacks, so it never takes over a glyph Ark can draw.
# Provenance, licences, hashes and the merge helper: assets/fonts/PROVENANCE.md.
#
# Both atlases and both charset lists are overwritten in place, so the run is
# refused unless POTATO_BAKE_CONFIRM=1. POTATO_BAKE_DIR=<dir> writes them
# somewhere else instead, which is how to try the bake without touching the
# checked-in assets.
#
# Env: MIRU_DIR (default ../miru), MIRU_ICU_BIN, POTATO_ARK_FONT,
#      POTATO_PATCH_FONT, POTATO_STRIKES (default "12 24"),
#      POTATO_BAKE_CONFIRM, POTATO_BAKE_DIR.
# Note: Ark Pixel & Fusion Pixel are 12px grid faces. Only exact integer
# multiples (12, 24) bake cleanly at 1-bit without dropping fractional strokes;
# 16px/18px UI sizes scale cleanly from the 12px/24px strikes via mirui's
# pixel-art bitmap magnifier.
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
miru=${MIRU_DIR:-"$root/../miru"}
icu=${MIRU_ICU_BIN:-"$miru/.local/tools/icu-sprite-stack"}
ark=${POTATO_ARK_FONT:-"$miru/.local/nearby-font/ark-pixel-12px-monospaced-zh_hans.otf"}
patch_font=${POTATO_PATCH_FONT:-"$miru/.local/nearby-font/fusion/nearby-pixel.otf"}
strikes=${POTATO_STRIKES:-"12 24"}

for required in "$icu" "$ark" "$patch_font"; do
    if [ ! -e "$required" ]; then
        echo "bake_font.sh: missing $required" >&2
        exit 1
    fi
done

if [ -n "${POTATO_BAKE_DIR:-}" ]; then
    case "$POTATO_BAKE_DIR" in
        /*) out_dir=${POTATO_BAKE_DIR%/} ;;
        *)
            echo "bake_font.sh: POTATO_BAKE_DIR must be an absolute path" >&2
            exit 2
            ;;
    esac
else
    out_dir="$root/assets/fonts"
    if [ "${POTATO_BAKE_CONFIRM:-}" != "1" ]; then
        echo "bake_font.sh: refusing to overwrite $out_dir" >&2
        echo "bake_font.sh: re-run with POTATO_BAKE_CONFIRM=1," >&2
        echo "bake_font.sh: or set POTATO_BAKE_DIR=<absolute dir> for a trial bake" >&2
        exit 2
    fi
fi

mkdir -p "$out_dir"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# 1. charsets -----------------------------------------------------------------
python3 - "$root/src" "$root/tests" "$ark" "$patch_font" \
    "$out_dir/potato_charset.txt" "$out_dir/potato_charset_patch.txt" <<'PY'
#!/usr/bin/env python3
"""Split the compact potato charset into an Ark primary set and a Fusion patch set.

usage: gen_charset.py <src_root> <tests_root> <ark.otf> <fusion.otf> <out_primary.txt> <out_patch.txt>
"""
import pathlib
import struct
import sys

UI_PUNCT = ("\u00b7\u00d7\u2192\u2190\u2191\u2193\u2026\u2014\u2013\uff05\uff0b\uff0d"
            "\uff1a\uff1b\uff0c\u3002\uff01\uff1f\uff08\uff09\u3010\u3011\u300a\u300b"
            "\u201c\u201d\u2018\u2019\u3001%+-:/"
            "\u00b0\u2197\u2198\u2605")

# Slang / meme hanzi that common dictionaries miss; Ark covers most of them.
EXTRA = ("\u56e7\u56cd\u55b5\u6c6a\u54d4\u86e4\u5c82\u561f\u549a\u5496\u5657\u5561\u5420\u54d2"
         "\u5570\u565c\u568e\u55d2\u545c\u5652\u5520\u5622\u56b7\u5495\u55e2\u5413\u54c4\u55f7"
         "\u5df2\u5c34\u5fcf\u5c2a\u5c16\u5c3a\u5c4b\u5c3d\u5c3e\u5c3c\u5c3f")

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

# Curated compact fallback covering common UI, save transfer, controls, audio,
# diagnostics, and tower/combat vocabulary without pulling in 6,000+ unused
# GB2312 glyphs.
FALLBACK = (
    "一二三四五六七八九十百千万亿零壹贰叁肆伍陆柒捌玖拾"
    "上下左右前后内外高低大小长短快慢轻重强弱新旧好坏真假"
    "开关启用禁用显示隐藏全屏窗口缩放画质帧率静音音量均衡"
    "导出导入复制粘贴剪贴板校验错误格式版本损坏覆盖保留清除"
    "默认自定义重置恢复保存读取加载重试刷新诊断崩溃异常离线"
    "键盘鼠标触屏手柄摇杆按钮点击长按滑动拖拽光标准星瞄准"
    "视角俯视越肩镜头灵敏度震动反馈顿帧连击热度倍率衰减"
    "爬塔楼层房间奇遇安全金库增援清光轮盘翻车借债透支重构"
    "中间件蓝图碎片隐藏进度解锁成就图鉴历史战报种子挑战每日"
    "词条高杠杆热潮冲刺节奏秒伤有效面板对比排序筛选翻页详情"
    "请您输入粘贴合法有效无效失败成功警告提示说明注意确认取消"
    "待机运行暂停继续放弃撤离结算通关阵亡复活护盾血量体力"
    "甲乙丙丁戊己庚辛壬癸子丑寅卯辰巳午未申酉戌亥春夏秋冬"
    "东南西北红橙黄绿青蓝紫黑白灰金银铜铁钢木水火土风雷电冰"
    "星月云雾雨雪霜露烟尘光影暗明昼夜晨昏岁年月日周时分秒"
)


def literal_chars(source):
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
    num = struct.unpack_from(">H", data, 4)[0]
    tables = {}
    for index in range(num):
        offset = 12 + 16 * index
        tables[data[offset:offset + 4]] = struct.unpack_from(">II", data, offset + 8)
    base = tables[b"cmap"][0]
    mapping = {}
    for index in range(struct.unpack_from(">H", data, base + 2)[0]):
        _pid, _eid, sub = struct.unpack_from(">HHI", data, base + 4 + 8 * index)
        offset = base + sub
        fmt = struct.unpack_from(">H", data, offset)[0]
        if fmt == 12:
            for group in range(struct.unpack_from(">I", data, offset + 12)[0]):
                start, end, glyph = struct.unpack_from(">III", data, offset + 16 + 12 * group)
                for code in range(start, end + 1):
                    mapping.setdefault(code, glyph + (code - start))
        elif fmt == 4:
            seg_x2 = struct.unpack_from(">H", data, offset + 6)[0]
            seg = seg_x2 // 2
            ends = struct.unpack_from(">%dH" % seg, data, offset + 14)
            starts = struct.unpack_from(">%dH" % seg, data, offset + 16 + seg_x2)
            deltas = struct.unpack_from(">%dh" % seg, data, offset + 16 + 2 * seg_x2)
            range_base = offset + 16 + 3 * seg_x2
            ranges = struct.unpack_from(">%dH" % seg, data, range_base)
            for i in range(seg):
                for code in range(starts[i], ends[i] + 1):
                    if code == 0xFFFF:
                        continue
                    if ranges[i] == 0:
                        glyph = (code + deltas[i]) & 0xFFFF
                    else:
                        at = range_base + 2 * i + ranges[i] + 2 * (code - starts[i])
                        glyph = struct.unpack_from(">H", data, at)[0]
                        if glyph:
                            glyph = (glyph + deltas[i]) & 0xFFFF
                    if glyph:
                        mapping.setdefault(code, glyph)
    return mapping


def write(path, chars):
    body = "".join(sorted(chars))
    path.write_text("\n".join(body[i:i + 64] for i in range(0, len(body), 64)) + "\n", encoding="utf-8")
    return len(body)


def main():
    src_root, tests_root, ark_path, fusion_path, out_primary, out_patch = sys.argv[1:7]
    wanted = set(chr(code) for code in range(0x20, 0x7F))
    wanted |= set(UI_PUNCT)
    wanted |= set(EXTRA)
    wanted |= set(VOCAB)
    wanted |= set(FALLBACK)
    for root in (src_root, tests_root):
        for path in sorted(pathlib.Path(root).rglob("*.rs")):
            wanted |= literal_chars(path.read_text(encoding="utf-8"))
    wanted = {char for char in wanted if char == " " or not char.isspace()}

    ark = read_cmap(ark_path)
    fusion = read_cmap(fusion_path)
    primary = {char for char in wanted if ord(char) in ark}
    missing = {char for char in wanted if ord(char) not in ark}
    patch = {char for char in missing if ord(char) in fusion} | {"\u2026"}
    patch = {char for char in patch if ord(char) in fusion}
    lost = sorted(char for char in missing if ord(char) not in fusion)

    hanzi = lambda chars: sum(1 for c in chars if 0x4E00 <= ord(c) <= 0x9FFF)
    print("wanted %d (hanzi %d)" % (len(wanted), hanzi(wanted)))
    print("primary (Ark) %d (hanzi %d)" % (len(primary), hanzi(primary)))
    print("patch (Fusion) %d (hanzi %d)" % (len(patch), hanzi(patch)))
    print("unavailable in both fonts: %d %s" % (len(lost), "".join(lost)))
    print("primary file chars:", write(pathlib.Path(out_primary), primary))
    print("patch file chars:", write(pathlib.Path(out_patch), patch))


main()
PY

# 2. strikes ------------------------------------------------------------------
ark_stem=$(basename "$ark")
ark_stem=${ark_stem%.*}
patch_stem=$(basename "$patch_font")
patch_stem=${patch_stem%.*}
mkdir -p "$work/ark" "$work/patch"
ark_inputs=""
patch_inputs=""
for spec in $strikes; do
    size=${spec%%:*}
    case "$spec" in
        *:*) depth=${spec#*:} ;;
        *) depth=1 ;;
    esac
    "$icu" bake-font "$ark" --size "$size" --bit-depth "$depth" --format gray \
        --charset-file "$out_dir/potato_charset.txt" -O "$work/ark" -r
    "$icu" bake-font "$patch_font" --size "$size" --bit-depth "$depth" --format gray \
        --charset-file "$out_dir/potato_charset_patch.txt" -O "$work/patch" -r
    ark_inputs="$ark_inputs $work/ark/${ark_stem}_coverage_${size}.mirx"
    patch_inputs="$patch_inputs $work/patch/${patch_stem}_coverage_${size}.mirx"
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
//! Merge one or more single-strike MIRX fonts into one FONT chunk, opening the
//! inputs and writing the document with host payload limits.
//!
//! usage: merge-font-strikes in1.mirx [in2.mirx ...] out.mirx

use mirx::document::EncodeOptions;
use mirx::font::{Font, FontAsset, RepresentationAsset};
use mirx::reader::{PayloadLimits, ReadOptions};
use mirx::{ChunkType, Document, Reader};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 2 {
        return Err("usage: merge-font-strikes in1.mirx [in2.mirx ...] out.mirx".into());
    }
    let out = args.last().expect("inputs followed by output");
    let options = ReadOptions::new().with_payload_limits(&PayloadLimits::HOST);
    let mut fonts = Vec::new();
    for path in &args[..args.len() - 1] {
        let bytes = std::fs::read(path)?;
        let reader = Reader::open_with(&bytes, &options).map_err(|e| format!("reader {e:?}"))?;
        let mut chunks = reader.chunks().filter(|c| c.chunk_type() == ChunkType::FONT);
        let chunk = chunks.next().ok_or("FONT missing")?;
        if chunks.next().is_some() {
            return Err("exactly one FONT chunk per input is required".into());
        }
        fonts.push(
            Font::decode_with_limits(chunk.payload(), &PayloadLimits::HOST)
                .map_err(|e| format!("decode {e:?}"))?,
        );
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
    let mut document = Document::new_with_limits(&PayloadLimits::HOST);
    document.push_font(&font).map_err(|e| format!("document {e:?}"))?;
    let bytes = document
        .encode(&EncodeOptions::new())
        .map_err(|e| format!("encode {e:?}"))?;
    std::fs::write(out, &bytes)?;
    println!("{} strike(s), {} bytes -> {out}", fonts.len(), bytes.len());
    Ok(())
}
RS

# shellcheck disable=SC2086
(cd "$work/merge" && cargo run --release --offline --quiet -- $ark_inputs "$out_dir/play_ui.mirx")
# shellcheck disable=SC2086
(cd "$work/merge" && cargo run --release --offline --quiet -- $patch_inputs "$out_dir/play_ui_patch.mirx")

"$icu" info "$out_dir/play_ui.mirx"
"$icu" info "$out_dir/play_ui_patch.mirx"
