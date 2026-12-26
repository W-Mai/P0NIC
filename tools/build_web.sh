#!/bin/sh
# Build the wasm bundle into web-dist/, next to a copy of index.html.
#
# Needs the rustup toolchain — the repo's Homebrew rustc knows nothing about
# rustup's targets — and a wasm-bindgen CLI whose version matches the
# wasm-bindgen crate in Cargo.lock (0.2.130 at the time of writing):
#
#   cargo install wasm-bindgen-cli --version 0.2.130 --locked
#
# Serve the result over HTTP; a file:// page cannot fetch its wasm:
#
#   python3 -m http.server 8765 --bind 127.0.0.1 --directory web-dist
#
# usage: tools/build_web.sh
set -eu

root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"

rustup target add wasm32-unknown-unknown
cargo_bin="$(rustup which cargo)"
export RUSTC="$(rustup which rustc)"
export PATH="$(dirname "$cargo_bin"):$PATH"

bindgen="$(command -v wasm-bindgen || true)"
if [ -z "$bindgen" ] && [ -x "$HOME/.cargo/bin/wasm-bindgen" ]; then
    bindgen="$HOME/.cargo/bin/wasm-bindgen"
fi
if [ -z "$bindgen" ]; then
    echo "wasm-bindgen CLI not found; see the comment at the top of this script" >&2
    exit 1
fi

# Build with the hybrid `wasm-release` profile (p0nic at opt-level="s", hot
# mirui/mirui-sprite-stack/mirx crates at opt-level=3) and strip="none" so
# wasm-bindgen sees target_features cleanly before wasm-opt shrinks the output.
target_dir="${CARGO_TARGET_DIR:-target}"
"$cargo_bin" build --profile wasm-release --lib --target wasm32-unknown-unknown --no-default-features
"$bindgen" --target web --out-dir web-dist \
    "${target_dir}/wasm32-unknown-unknown/wasm-release/p0nic.wasm"
if command -v wasm-opt >/dev/null 2>&1; then
    # Cap combined inlined function size so WebKit/JavaScriptCore's OMG JIT
    # (`maximumOMGCandidateCost = 100000`) optimizes every function in the binary.
    # Older distro binaryen builds (<117) lack the inline cap flag; fall back to -Os.
    if wasm-opt --help 2>&1 | grep -q -- '--inline-max-combined-binary-size'; then
        wasm-opt -Os --inline-max-combined-binary-size=32000 --strip-debug --strip-producers \
            web-dist/p0nic_bg.wasm -o web-dist/p0nic_bg.wasm
    else
        wasm-opt -Os --strip-debug --strip-producers \
            web-dist/p0nic_bg.wasm -o web-dist/p0nic_bg.wasm
    fi
fi

# Compute a deterministic content hash of the JS glue + WASM binary so index.html
# always fetches a matching pair and never hits stale-cache LinkErrors on deploy,
# plus exact uncompressed WASM byte size for accurate streaming download progress.
if command -v sha256sum >/dev/null 2>&1; then
    build_ver="$(cat web-dist/p0nic.js web-dist/p0nic_bg.wasm | sha256sum | cut -c1-12)"
else
    build_ver="$(cat web-dist/p0nic.js web-dist/p0nic_bg.wasm | shasum -a 256 | cut -c1-12)"
fi
wasm_bytes="$(wc -c < web-dist/p0nic_bg.wasm | tr -d '[:space:]')"
sed -e "s/__P0NIC_BUILD__/${build_ver}/g" \
    -e "s/__P0NIC_WASM_BYTES__/${wasm_bytes}/g" \
    index.html > web-dist/index.html
sed "s/__P0NIC_BUILD__/${build_ver}/g" docs/assets/sw.js > web-dist/sw.js
echo "Stamped web-dist/index.html and web-dist/sw.js with build ${build_ver} (${wasm_bytes} wasm bytes)"

cp docs/assets/favicon.svg web-dist/favicon.svg
cp docs/assets/icon-192.png web-dist/icon-192.png
cp docs/assets/icon-512.png web-dist/icon-512.png
cp docs/assets/apple-touch-icon.png web-dist/apple-touch-icon.png
cp docs/assets/hero_zh.png web-dist/og-cover.png
cp docs/assets/robots.txt web-dist/robots.txt
cp docs/assets/sitemap.xml web-dist/sitemap.xml
cp docs/assets/site.webmanifest web-dist/site.webmanifest
: > web-dist/.nojekyll
ls -l web-dist
