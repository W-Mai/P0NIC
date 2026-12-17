//! Build script: lossless zlib compression of baked pixel font atlases so
//! desktop binaries and WebAssembly bundles avoid shipping ~2 MB of raw
//! zero-padded glyph bitmaps while keeping the checked-in `.mirx` assets
//! lossless and untouched.

use std::env;
use std::fs;
use std::path::PathBuf;

const FONTS: &[(&str, &str)] = &[
    ("assets/fonts/play_ui.mirx", "play_ui.mirx.z"),
    ("assets/fonts/play_ui_patch.mirx", "play_ui_patch.mirx.z"),
];

fn main() {
    let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR"));
    for &(src, dst_name) in FONTS {
        println!("cargo:rerun-if-changed={src}");
        let raw = fs::read(src).unwrap_or_else(|e| panic!("read {src}: {e}"));
        let compressed = miniz_oxide::deflate::compress_to_vec_zlib(&raw, 9);
        let dst = out_dir.join(dst_name);
        fs::write(&dst, compressed).unwrap_or_else(|e| panic!("write {}: {e}", dst.display()));
    }
}
