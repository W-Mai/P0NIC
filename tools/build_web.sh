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

"$cargo_bin" build --release --lib --target wasm32-unknown-unknown
"$bindgen" --target web --out-dir web-dist \
    target/wasm32-unknown-unknown/release/p0nic.wasm
cp index.html web-dist/index.html
cp docs/assets/favicon.svg web-dist/favicon.svg
cp docs/assets/hero_zh.png web-dist/og-cover.png
cp docs/assets/robots.txt web-dist/robots.txt
cp docs/assets/sitemap.xml web-dist/sitemap.xml
cp docs/assets/site.webmanifest web-dist/site.webmanifest
: > web-dist/.nojekyll
ls -l web-dist
