#!/bin/sh
# Check the crate for wasm32 with the private rustup toolchain.
#
# Uses a separate target directory so it never contends with native builds on
# the shared ./target lock, and never touches the native toolchain.
#
# usage: tools/check_wasm.sh [extra cargo args...]
set -eu

root="$(cd "$(dirname "$0")/.." && pwd)"
RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup-potato}"
CARGO_HOME="${CARGO_HOME:-$HOME/.cargo-potato}"
export RUSTUP_HOME CARGO_HOME
export PATH="$CARGO_HOME/bin:$PATH"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-/tmp/potato-bro-wasm-target}"

cd "$root"
lock_before="$(mktemp)"
if [ -f Cargo.lock ]; then cp Cargo.lock "$lock_before"; else : > "$lock_before"; fi

status=0
cargo check --target wasm32-unknown-unknown --lib "$@" || status=$?

if [ -f Cargo.lock ] && ! cmp -s Cargo.lock "$lock_before"; then
    echo "note: Cargo.lock changed (wasm-only dependencies were resolved)"
fi
rm -f "$lock_before"
exit "$status"
