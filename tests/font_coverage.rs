//! Font coverage: every character in a `src/` string literal must exist in the
//! registered font stack — the Ark Pixel 12px play_ui atlas, or the Fusion Pixel
//! patch face that backs the glyphs Ark lacks.

use std::path::{Path, PathBuf};

use mirui::render::font::FontProvider;
use mirui::render::font::mirx::MirxFontProvider;

const FONT_BYTES: &[u8] = include_bytes!("../assets/fonts/play_ui.mirx");
const PATCH_BYTES: &[u8] = include_bytes!("../assets/fonts/play_ui_patch.mirx");

/// Yields the characters inside the string literals of `source`, skipping line
/// comments and character literals. Ported from the miru gallery font test.
fn literal_chars(source: &str) -> impl Iterator<Item = char> + '_ {
    source.lines().flat_map(|line| {
        let mut inside = false;
        let mut escaped = false;
        let mut previous = ' ';
        line.chars().filter(move |&scalar| {
            let keep = if inside {
                if escaped {
                    escaped = false;
                    false
                } else if scalar == '\\' {
                    escaped = true;
                    false
                } else if scalar == '"' {
                    inside = false;
                    false
                } else {
                    true
                }
            } else {
                if scalar == '/' && previous == '/' {
                    inside = false;
                    previous = '\n';
                    return false;
                }
                if scalar == '"' && previous != '\'' && previous != '\n' {
                    inside = true;
                }
                false
            };
            if previous != '\n' {
                previous = scalar;
            }
            keep
        })
    })
}

fn collect_rs(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("read src dir") {
        let path = entry.expect("dir entry").path();
        if path.is_dir() {
            collect_rs(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn play_font_draws_every_string() {
    let limits = &mirx::reader::PayloadLimits::HOST;
    let primary = MirxFontProvider::from_mirx(FONT_BYTES, limits).unwrap();
    let patch = MirxFontProvider::from_mirx(PATCH_BYTES, limits).unwrap();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    collect_rs(&root, &mut files);
    assert!(!files.is_empty(), "no source files found");
    for path in files {
        let source = std::fs::read_to_string(&path).expect("read source");
        for scalar in literal_chars(&source).filter(|scalar| !scalar.is_whitespace()) {
            assert!(
                primary.map_char(scalar).is_some() || patch.map_char(scalar).is_some(),
                "{} uses {scalar:?}, which no face in the stack maps",
                path.display()
            );
        }
    }
}

#[test]
fn font_atlases_stay_compact_without_gb2312_bloat() {
    assert!(
        FONT_BYTES.len() < 700_000,
        "play_ui.mirx should stay compact after dropping gb2312 bulk, got {} bytes",
        FONT_BYTES.len()
    );
    assert!(
        PATCH_BYTES.len() < 40_000,
        "play_ui_patch.mirx should stay compact, got {} bytes",
        PATCH_BYTES.len()
    );
}
