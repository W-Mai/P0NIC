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
# Strip any leftover symbol table with macOS native strip (guards against
# rustup's rust-objcopy failing to load libLLVM.dylib during cargo release).
/usr/bin/strip -x "$macos_dir/p0nic" 2>/dev/null || true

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

# Build macOS AppIcon.icns from the approved 80x80 pixel-art master (Apple HIG 824/1024 Squircle).
if command -v iconutil >/dev/null 2>&1 && [ -f "$root/tools/gen_icons.py" ]; then
    python3 "$root/tools/gen_icons.py" --icns "$res_dir/AppIcon.icns"
elif [ -f "$root/assets/icons/AppIcon.icns" ]; then
    cp "$root/assets/icons/AppIcon.icns" "$res_dir/AppIcon.icns"
fi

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
