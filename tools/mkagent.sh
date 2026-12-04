#!/bin/sh
# Create an isolated working copy for one implementer.
# usage: tools/mkagent.sh <name>
#
# The copy lives in .agents/<name>/, uses absolute path dependencies on the
# local mirui checkout and shares the main target directory so dependencies are
# compiled once. Implementers own specific files and copy them back when done.
set -e

root="$(cd "$(dirname "$0")/.." && pwd)"
name="$1"
if [ -z "$name" ]; then
    echo "usage: tools/mkagent.sh <name>" >&2
    exit 2
fi

dst="$root/.agents/$name"
rm -rf "$dst"
mkdir -p "$dst"
cd "$root"
for item in Cargo.toml Cargo.lock .cargo assets src examples tests docs tools; do
    if [ -e "$item" ]; then
        cp -R "$item" "$dst/"
    fi
done

python3 - "$dst" "$root" <<'EOF'
import pathlib
import sys

dst = pathlib.Path(sys.argv[1])
root = pathlib.Path(sys.argv[2])
miru = root.parent / "miru"

manifest = dst / "Cargo.toml"
text = manifest.read_text()
text = text.replace(
    'path = "../miru/extensions/sprite-stack"',
    f'path = "{miru}/extensions/sprite-stack"',
)
text = text.replace('path = "../miru/mirx"', f'path = "{miru}/mirx"')
text = text.replace('path = "../miru"', f'path = "{miru}"')
manifest.write_text(text)

cargo_cfg = dst / ".cargo/config.toml"
existing = cargo_cfg.read_text() if cargo_cfg.exists() else ""
cargo_cfg.parent.mkdir(parents=True, exist_ok=True)
cargo_cfg.write_text(f'[build]\ntarget-dir = "{dst}/target"\n\n' + existing)
EOF

echo "agent workspace ready: $dst"
