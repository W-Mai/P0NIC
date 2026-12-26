//! Build script:
//! 1. Lossless zlib compression of baked pixel font atlases and `.mirx` material
//!    sheets so desktop binaries and WebAssembly bundles avoid shipping raw
//!    uncompressed assets while keeping checked-in `.mirx` assets lossless.
//! 2. On Windows targets, embeds the multi-resolution P0NIC pixel-art icon
//!    (`assets/icons/p0nic.ico`) and executable version metadata into `P0NIC.exe`.

use std::env;
use std::fs;
use std::path::PathBuf;

const ZLIB_ASSETS: &[(&str, &str)] = &[
    ("assets/fonts/play_ui.mirx", "play_ui.mirx.z"),
    ("assets/fonts/play_ui_patch.mirx", "play_ui_patch.mirx.z"),
    ("assets/materials/title_logo.mirx", "title_logo.mirx.z"),
    ("assets/materials/floor_tiles.mirx", "floor_tiles.mirx.z"),
    ("assets/materials/ui_metal.mirx", "ui_metal.mirx.z"),
    ("assets/materials/ui_chrome.mirx", "ui_chrome.mirx.z"),
    ("assets/materials/tower_floors.mirx", "tower_floors.mirx.z"),
    ("assets/materials/tower_walls.mirx", "tower_walls.mirx.z"),
    ("assets/materials/tech_icons.mirx", "tech_icons.mirx.z"),
    ("assets/materials/pixel_fx.mirx", "pixel_fx.mirx.z"),
];

fn main() {
    let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR"));
    for &(src, dst_name) in ZLIB_ASSETS {
        println!("cargo:rerun-if-changed={src}");
        let raw = fs::read(src).unwrap_or_else(|e| panic!("read {src}: {e}"));
        let compressed = miniz_oxide::deflate::compress_to_vec_zlib(&raw, 9);
        let dst = out_dir.join(dst_name);
        fs::write(&dst, compressed).unwrap_or_else(|e| panic!("write {}: {e}", dst.display()));
    }

    embed_windows_icon();
}

#[cfg(windows)]
fn embed_windows_icon() {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let ico = "assets/icons/p0nic.ico";
    println!("cargo:rerun-if-changed={ico}");
    if !std::path::Path::new(ico).exists() {
        return;
    }
    let mut res = winresource::WindowsResource::new();
    res.set_icon(ico);
    res.set("ProductName", "P0NIC");
    res.set(
        "FileDescription",
        "P0NIC — Office Crucible Survivor (公司修罗场生存)",
    );
    res.set("OriginalFilename", "P0NIC.exe");
    res.compile().expect("embed Windows icon resource");
}

#[cfg(not(windows))]
fn embed_windows_icon() {}
