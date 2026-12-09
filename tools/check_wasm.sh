#!/bin/sh
# Check the crate for wasm32 with the rustup toolchain on PATH.
#
# The repo's native builds use Homebrew's rustc/cargo, which know nothing about
# rustup's targets, so this calls the rustup toolchain's own cargo and rustc by
# path. It uses a separate target directory so it never contends with native
# builds on the shared ./target lock.
#
# usage: tools/check_wasm.sh [extra cargo args...]
set -eu

root="$(cd "$(dirname "$0")/.." && pwd)"

if ! command -v rustup >/dev/null 2>&1; then
    echo "rustup is not on PATH; install it from https://rustup.rs" >&2
    exit 1
fi

# `rustup run` leaves PATH alone on this machine, so resolve the toolchain's
# binaries instead of trusting whatever `cargo` and `rustc` PATH resolves to.
rustup target add wasm32-unknown-unknown
cargo_bin="$(rustup which cargo)"
rustc_bin="$(rustup which rustc)"
export RUSTC="$rustc_bin"
export PATH="$(dirname "$cargo_bin"):$PATH"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-/tmp/p0nic-wasm-target}"

cd "$root"
lock_before="$(mktemp)"
if [ -f Cargo.lock ]; then cp Cargo.lock "$lock_before"; else : > "$lock_before"; fi

status=0
"$cargo_bin" check --target wasm32-unknown-unknown --lib --no-default-features "$@" || status=$?

if [ -f Cargo.lock ] && ! cmp -s Cargo.lock "$lock_before"; then
    echo "note: Cargo.lock changed (wasm-only dependencies were resolved)"
fi
rm -f "$lock_before"
exit "$status"
