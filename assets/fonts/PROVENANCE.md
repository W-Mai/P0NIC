# UI font provenance

Two baked MIRX atlases back every string the game draws.

| file | face | bytes | mapped scalars | raster glyphs | strikes |
|---|---|---|---|---|---|
| `play_ui.mirx` | Ark Pixel 12px Mono zh-Hans (primary) | 1,915,104 | 6,414 | 6,416 | 1-bit coverage @ 12 / 24 |
| `play_ui_patch.mirx` | Fusion Pixel 12px Mono zh-Hans (fallback) | 114,556 | 342 | 343 | 1-bit coverage @ 12 / 24 |

SHA256:

- `play_ui.mirx` `cda79820f058db8c1c8334670c85baffaddf789c746777637e40525935ca5ad1`
- `play_ui_patch.mirx` `4fdeb34fc081a27c96cba514f73a9f6b8902076945253a30ecaa71ec53a337dc`

## Source fonts

| | primary | fallback |
|---|---|---|
| family | Ark Pixel 12px Mono zh-Hans Regular | Fusion Pixel 12px Mono zh-Hans Regular |
| version | 2026.09.25 | 2026.09.25 |
| file | `miru/.local/nearby-font/ark-pixel-12px-monospaced-zh_hans.otf` | `miru/.local/nearby-font/fusion/nearby-pixel.otf` |
| SHA256 | `8e33b78fe58206e3ba7bcfddf18f830debb615ce2f04c2f750313b20bd278a96` | `1bcded8656f4b4a1f46e079c05df0c3a59f98681a55ff43d2af1f63deb8f8a1e` |
| licence | SIL Open Font License 1.1 — `ArkPixel-OFL.txt` | SIL Open Font License 1.1 — `FusionPixel-OFL.txt` |
| upstream | https://github.com/TakWolf/ark-pixel-font | https://github.com/TakWolf/fusion-pixel-font |
| metrics | unitsPerEm 1200, ascender 1000, descender −200, lineGap 0 | unitsPerEm 1200 |

`NotoSans-OFL.txt` and `typography_ellipsis.mirx` were leftovers from earlier atlases and have
been deleted.

## Why two faces

Ark Pixel 12px has no glyph for 172 GB2312 level-1 hanzi (`避 窗 杀 奖 即 势 塑 垫 俊 …`) and the
current copy already uses eight of them (`即 拖 杀 滚 热 班 蛮 避`). `play_ui_patch.mirx` carries exactly
the characters the primary lacks — 341 hanzi plus U+2026 — so Ark draws everything it can and the
fallback only fills the holes. `tests/font_coverage.rs` asserts every `src/` literal character is
mapped by one of the two.

Neither font has these 143 GB2312 hanzi, so they cannot be drawn at all:

```
劐唣嗍垡墚墼娈媵嫠嬷尜峁嵴庋庥彀彘恝悫揿搠枞栾桊棼橼毂沲泐湓溆滹漭炱牦狴狻璁瘙瘛癍睃磙秭穸窀笫笾筇筘篼簋簏絷繇纨罾耱脎脔
芪苁茈茚茳莜莰莸莼菝菪萏萑萜葜蒗蓥蔸蕹蘧蘼蚝蠛衮褰襻觳谘谡谮贽赀赕赝趑躞轫辔辘郄銎銮鏊鐾铩锲镞镟镢镬镳雠颍飨饔骜骞骢骣骶髹鲞鲧鲰鲺
鳌鳏鳜鸨鸷鸺鸾鹆鹌鹞鹩鹭鹱麇黧鼗鼢鼷
```

`✓` (U+2713) is also absent from both; `✗ ∞ ≈ ≠ ≤ ≥` likewise.

## Charsets

- `potato_charset.txt` — 6,414 characters baked into `play_ui.mirx`: printable ASCII (0x20–0x7E),
  UI punctuation (`· × → ← ↑ ↓ … — – ％ ＋ － ： ； ， 。 ！ ？ （ ） 【 】 《 》 “ ” ‘ ’ 、 % + - : /`
  and `° ↗ ↘ ★`), GB2312 level 1 + level 2 hanzi, a slang/meme hanzi set, the game vocabulary and
  every character in a `src/**/*.rs` string literal — intersected with Ark's cmap
  (6,286 hanzi, of which 3,583 are GB2312 level 1).
- `potato_charset_patch.txt` — 342 characters baked into `play_ui_patch.mirx`: the same union minus
  everything Ark covers, plus U+2026.

## Bake

Strikes are 1-bit coverage at exact integer multiples of the 12px pixel grid (`12` and `24`). Non-integer 1-bit strikes (`16`, `18`) from a 12px pixel face hard-threshold fractional strokes and drop hanzi stems; keeping only `12` and `24` lets `mirui`'s binary pixel-art magnifier scale `16px` / `18px` / `32px` / `48px` cleanly with every stroke intact while saving ~890 KiB raw (~320 KiB compressed).

```sh
ICU=/Users/benignx/Projects/miru/.local/tools/icu-sprite-stack
ARK=/Users/benignx/Projects/miru/.local/nearby-font/ark-pixel-12px-monospaced-zh_hans.otf
FUS=/Users/benignx/Projects/miru/.local/nearby-font/fusion/nearby-pixel.otf

for size in 12 24; do
  "$ICU" bake-font "$ARK" --size "$size" --bit-depth 1 --format gray \
      --charset-file assets/fonts/potato_charset.txt -O out/ark -r
  "$ICU" bake-font "$FUS" --size "$size" --bit-depth 1 --format gray \
      --charset-file assets/fonts/potato_charset_patch.txt -O out/patch -r
done
```

The four strikes of each face are then merged into one FONT chunk. `icu merge-fonts` and miru's
`gallery/examples/tools/merge_font_strikes.rs` both open their inputs with `mirx::Reader::open`,
whose default profile is `PayloadLimits::EMBEDDED` (4096 glyphs, 512 KiB shaping) — a GB2312-wide
atlas is rejected. The helper below is that tool with host limits, and it writes through
`Document::push_font`, whose chunk flags are non-critical, so the result still opens through
`Font::from_mirx` unchanged.

```rust
// usage: merge-font-strikes in1.mirx [in2.mirx ...] out.mirx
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
    Ok(())
}
```

Build it in a scratch crate with `mirx = { path = "<miru>/mirx" }` and no other dependency.
