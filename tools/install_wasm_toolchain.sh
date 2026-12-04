#!/bin/sh
# Install a wasm32 toolchain WITHOUT touching the project's native toolchain.
#
# This repo builds with Homebrew rustc/cargo (no rustup). rustup is installed
# into private directories and never modifies PATH or any shell profile, so the
# parallel agents and every `cargo` call in this repo keep using the existing
# toolchain. Safe to re-run.
#
# usage: tools/install_wasm_toolchain.sh
set -eu

RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup-potato}"
CARGO_HOME="${CARGO_HOME:-$HOME/.cargo-potato}"
export RUSTUP_HOME CARGO_HOME
mkdir -p "$RUSTUP_HOME" "$CARGO_HOME"

if [ -x "$CARGO_HOME/bin/rustc" ]; then
    echo "rustup toolchain already present in $CARGO_HOME"
else
    echo "downloading rustup-init ..."
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs -o /tmp/rustup-init.sh
    sh /tmp/rustup-init.sh -y --no-modify-path --profile minimal \
        --default-toolchain stable -t wasm32-unknown-unknown
fi

"$CARGO_HOME/bin/rustup" target add wasm32-unknown-unknown

echo "--- toolchain ---"
"$CARGO_HOME/bin/rustc" --version
"$CARGO_HOME/bin/cargo" --version
echo "--- installed targets ---"
ls "$("$CARGO_HOME/bin/rustc" --print sysroot)/lib/rustlib"
