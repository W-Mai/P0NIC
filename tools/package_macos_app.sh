#!/bin/sh
# Package the release desktop binary into a self-contained macOS `P0NIC.app`
# bundle (and a zipped portable archive `P0NIC-macos-<arch>.zip`).
#
# - Generates `AppIcon.icns` from the 8x8 pixel-art warning emblem via macOS
#   `sips` + `iconutil` (no external image tools required).
# - Bundles `libSDL2-2.0.0.dylib` inside `P0NIC.app/Contents/Frameworks/` and
#   rewrites its load path to `@executable_path/../Frameworks/...` so the app
#   runs out-of-the-box on any Mac without Homebrew or an installer.
# - Ad-hoc signs the bundle so Gatekeeper / Apple Silicon launch it cleanly.
#
# usage: sh tools/package_macos_app.sh [target-triple]
set -eu

root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"

target="${1:-}"
if [ -n "$target" ]; then
    cargo build --release --features desktop --bin p0nic --target "$target"
    bin_path="target/$target/release/p0nic"
    arch_label="$(echo "$target" | cut -d- -f1)"
else
    cargo build --release --features desktop --bin p0nic
    bin_path="target/release/p0nic"
    arch_label="$(uname -m)"
fi

dist_dir="$root/dist"
app_dir="$dist_dir/P0NIC.app"
contents="$app_dir/Contents"
macos_dir="$contents/MacOS"
res_dir="$contents/Resources"
fw_dir="$contents/Frameworks"

rm -rf "$app_dir"
mkdir -p "$macos_dir" "$res_dir" "$fw_dir"

cp "$bin_path" "$macos_dir/p0nic"
chmod +x "$macos_dir/p0nic"

# Bundle libSDL2 if the binary links against an external Homebrew/system dylib,
# plus libSDL3 when libSDL2 is Homebrew's sdl2-compat shim (which dlopen()s
# @loader_path/libSDL3.dylib at runtime).
sdl_dylib="$(otool -L "$macos_dir/p0nic" | awk '/libSDL2/ { print $1; exit }')"
if [ -n "$sdl_dylib" ] && [ -f "$sdl_dylib" ]; then
    sdl_name="$(basename "$sdl_dylib")"
    cp -L "$sdl_dylib" "$fw_dir/$sdl_name"
    chmod 755 "$fw_dir/$sdl_name"
    install_name_tool -id "@executable_path/../Frameworks/$sdl_name" "$fw_dir/$sdl_name"
    install_name_tool -change "$sdl_dylib" "@executable_path/../Frameworks/$sdl_name" "$macos_dir/p0nic"

    # Detect sdl2-compat (or sibling libSDL3) and bundle libSDL3.0.dylib + libSDL3.dylib symlink.
    sdl_dir="$(dirname "$sdl_dylib")"
    sdl3_dylib=""
    for cand in \
        "$sdl_dir/libSDL3.0.dylib" \
        "$sdl_dir/libSDL3.dylib" \
        "$(dirname "$(dirname "$sdl_dylib")")/sdl3/lib/libSDL3.0.dylib" \
        "/opt/homebrew/lib/libSDL3.0.dylib" \
        "/usr/local/lib/libSDL3.0.dylib"; do
        if [ -f "$cand" ]; then
            sdl3_dylib="$cand"
            break
        fi
    done
    if [ -z "$sdl3_dylib" ] && command -v brew >/dev/null 2>&1; then
        brew_sdl3="$(brew --prefix sdl3 2>/dev/null || true)/lib/libSDL3.0.dylib"
        if [ -f "$brew_sdl3" ]; then
            sdl3_dylib="$brew_sdl3"
        fi
    fi
    if [ -n "$sdl3_dylib" ]; then
        cp -L "$sdl3_dylib" "$fw_dir/libSDL3.0.dylib"
        chmod 755 "$fw_dir/libSDL3.0.dylib"
        install_name_tool -id "@loader_path/libSDL3.0.dylib" "$fw_dir/libSDL3.0.dylib"
        ln -sf "libSDL3.0.dylib" "$fw_dir/libSDL3.dylib"
    elif strings "$fw_dir/$sdl_name" | grep -q "libSDL3\.dylib"; then
        echo "error: $sdl_name is sdl2-compat (requires libSDL3.dylib) but libSDL3 was not found" >&2
        exit 1
    fi
fi

# Generate a 1024x1024 PNG icon from the 8x8 pixel warning badge and pack .icns.
work_icon="$(mktemp -d)"
iconset="$work_icon/AppIcon.iconset"
mkdir -p "$iconset"

python3 - "$work_icon/icon_1024.png" <<'EOF'
import struct, sys, zlib

out_path = sys.argv[1]
W = H = 1024

MARK = [
    "01111110",
    "11333311",
    "13233231",
    "13322331",
    "13322331",
    "13233231",
    "11333311",
    "01111110",
]

bg = (24, 19, 38, 255)
border = (61, 49, 91, 255)
ring_hi = (255, 132, 140, 255)
ring = (255, 58, 72, 255)
cross_outer = (255, 188, 180, 255)
cross_core = (255, 236, 228, 255)
well = (44, 8, 16, 255)
shadow = (8, 6, 12, 190)

# Render at 256x256 and 4x nearest-neighbour scale to 1024x1024 for speed.
S = 256
grid = [[bg for _ in range(S)] for _ in range(S)]

# Rounded square card with border
for y in range(12, S - 12):
    for x in range(12, S - 12):
        # chamfer corners
        dx = min(x - 12, (S - 13) - x)
        dy = min(y - 12, (S - 13) - y)
        if dx + dy < 18:
            continue
        if dx < 4 or dy < 4 or dx + dy < 22:
            grid[y][x] = border
        else:
            grid[y][x] = bg

cell = 22
x0 = (S - 8 * cell) // 2
y0 = (S - 8 * cell) // 2

# Shadow pass
for r, row in enumerate(MARK):
    for c, ch in enumerate(row):
        if ch == '0':
            continue
        for py in range(y0 + r * cell + 8, y0 + (r + 1) * cell + 8):
            for px in range(x0 + c * cell, x0 + (c + 1) * cell):
                if 0 <= px < S and 0 <= py < S:
                    grid[py][px] = shadow

# Main pass
for r, row in enumerate(MARK):
    for c, ch in enumerate(row):
        if ch == '0':
            continue
        if ch == '1':
            col = ring_hi if (r == 0 or (r == 1 and c in (1, 6))) else ring
        elif ch == '2':
            col = cross_outer
        else:
            col = well
        for py in range(y0 + r * cell, y0 + (r + 1) * cell):
            for px in range(x0 + c * cell, x0 + (c + 1) * cell):
                grid[py][px] = col
        if ch == '2':
            inset = 5
            for py in range(y0 + r * cell + inset, y0 + (r + 1) * cell - inset):
                for px in range(x0 + c * cell + inset, x0 + (c + 1) * cell - inset):
                    grid[py][px] = cross_core

raw = bytearray()
for y in range(S):
    row_bytes = bytearray([0])
    for x in range(S):
        row_bytes.extend(grid[y][x] * 4)
    raw.extend(row_bytes * 4)

def chunk(kind, body):
    crc = zlib.crc32(kind + body) & 0xffffffff
    return struct.pack('>I', len(body)) + kind + body + struct.pack('>I', crc)

ihdr = struct.pack('>IIBBBBB', W, H, 8, 6, 0, 0, 0)
png = b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', ihdr) + chunk(b'IDAT', zlib.compress(bytes(raw), 6)) + chunk(b'IEND', b'')
open(out_path, 'wb').write(png)
EOF

if command -v sips >/dev/null 2>&1 && command -v iconutil >/dev/null 2>&1; then
    for sz in 16 32 128 256 512; do
        sips -z "$sz" "$sz" "$work_icon/icon_1024.png" --out "$iconset/icon_${sz}x${sz}.png" >/dev/null
        sz2=$((sz * 2))
        sips -z "$sz2" "$sz2" "$work_icon/icon_1024.png" --out "$iconset/icon_${sz}x${sz}@2x.png" >/dev/null
    done
    iconutil -c icns "$iconset" -o "$res_dir/AppIcon.icns"
fi
rm -rf "$work_icon"

app_ver="$(awk -F'"' '/^version[[:space:]]*=/ { print $2; exit }' "$root/Cargo.toml")"
app_ver="${app_ver:-0.4.0}"

cat > "$contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key>
    <string>P0NIC</string>
    <key>CFBundleDisplayName</key>
    <string>P0NIC</string>
    <key>CFBundleIdentifier</key>
    <string>host.benign.p0nic</string>
    <key>CFBundleVersion</key>
    <string>${app_ver}</string>
    <key>CFBundleShortVersionString</key>
    <string>${app_ver}</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleExecutable</key>
    <string>p0nic</string>
    <key>CFBundleIconFile</key>
    <string>AppIcon</string>
    <key>LSMinimumSystemVersion</key>
    <string>11.0</string>
    <key>NSHighResolutionCapable</key>
    <true/>
</dict>
</plist>
EOF

for lib in "$fw_dir"/*.dylib; do
    [ -f "$lib" ] && [ ! -L "$lib" ] && codesign --force --sign - "$lib"
done
codesign --force --deep --sign - "$app_dir"
zip_path="$dist_dir/P0NIC-macos-${arch_label}.app.zip"
rm -f "$zip_path"
ditto -c -k --sequesterRsrc --keepParent "$app_dir" "$zip_path"
echo "packaged $app_dir and $zip_path"
ls -lh "$zip_path"
