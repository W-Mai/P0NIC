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

# Keep target_features custom section intact for wasm-bindgen, then let wasm-opt
# strip & shrink the final wasm output if installed.
CARGO_PROFILE_RELEASE_STRIP=none "$cargo_bin" build --release --lib --target wasm32-unknown-unknown --no-default-features
"$bindgen" --target web --out-dir web-dist \
    target/wasm32-unknown-unknown/release/p0nic.wasm
if command -v wasm-opt >/dev/null 2>&1; then
    # Cap combined inlined function size so WebKit/JavaScriptCore's OMG JIT
    # (`maximumOMGCandidateCost = 100000`) still optimizes hot render loops.
    # Older distro binaryen builds (<117) lack the flag; fall back to -O2.
    if wasm-opt --help 2>&1 | grep -q -- '--inline-max-combined-binary-size'; then
        wasm-opt -O3 --inline-max-combined-binary-size=40000 --strip-debug --strip-producers \
            web-dist/p0nic_bg.wasm -o web-dist/p0nic_bg.wasm
    else
        wasm-opt -O2 --strip-debug --strip-producers \
            web-dist/p0nic_bg.wasm -o web-dist/p0nic_bg.wasm
    fi
fi

# Compute a deterministic content hash of the JS glue + WASM binary so index.html
# always fetches a matching pair and never hits stale-cache LinkErrors on deploy.
if command -v sha256sum >/dev/null 2>&1; then
    build_ver="$(cat web-dist/p0nic.js web-dist/p0nic_bg.wasm | sha256sum | cut -c1-12)"
else
    build_ver="$(cat web-dist/p0nic.js web-dist/p0nic_bg.wasm | shasum -a 256 | cut -c1-12)"
fi
sed "s/__P0NIC_BUILD__/${build_ver}/g" index.html > web-dist/index.html
sed "s/__P0NIC_BUILD__/${build_ver}/g" docs/assets/sw.js > web-dist/sw.js
echo "Stamped web-dist/index.html and web-dist/sw.js with build ${build_ver}"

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
