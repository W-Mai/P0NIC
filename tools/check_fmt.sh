#!/bin/sh
# Verify both standard Rust formatting (`cargo fmt`) and mirui `ui! { ... }`
# DSL formatting (`xrune-fmt`) across the repository.
set -eu

root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"

cargo fmt --all -- --check

if ! command -v xrune-fmt >/dev/null 2>&1; then
    echo "check_fmt: xrune-fmt not found in PATH; install via cargo install xrune-fmt" >&2
    exit 1
fi

failed=0
for f in $(git grep -l 'ui! {' src/ examples/ tests/ 2>/dev/null); do
    if ! xrune-fmt --check "$f"; then
        failed=1
    fi
done

exit "$failed"
