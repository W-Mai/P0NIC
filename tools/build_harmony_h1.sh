#!/bin/sh
# Build / stage the HarmonyOS NEXT H1 offline ArkWeb package.
#
# 1. Builds the latest WebAssembly core into `web-dist/` via `tools/build_web.sh`.
# 2. Copies `web-dist/` into `platforms/harmony/entry/src/main/resources/rawfile/www/`
#    and syncs the approved W1 512px icon.
# 3. If HarmonyOS Command Line Tools (`hvigorw`) are installed, runs
#    `hvigorw assembleHap` and copies the `.hap` to `dist/P0NIC-harmony-h1-unsigned.hap`.
#    Always emits a ready-to-build offline bundle `dist/P0NIC-harmony-h1-project.zip`
#    that opens cleanly in DevEco Studio with zero extra build steps.
#
# usage: sh tools/build_harmony_h1.sh
set -eu

root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"

sh tools/build_web.sh

harmony_dir="$root/platforms/harmony"
www_dir="$harmony_dir/entry/src/main/resources/rawfile/www"
rm -rf "$www_dir"
mkdir -p "$www_dir"
cp "$root/web-dist/index.html" "$www_dir/"
cp "$root/web-dist/p0nic.js" "$www_dir/"
cp "$root/web-dist/p0nic_bg.wasm" "$www_dir/"
cp "$root/web-dist/favicon.svg" "$www_dir/"
cp "$root/web-dist/icon-192.png" "$www_dir/"
cp "$root/web-dist/icon-512.png" "$www_dir/"
cp "$root/web-dist/apple-touch-icon.png" "$www_dir/"
cp "$root/web-dist/site.webmanifest" "$www_dir/"

# Sync approved W1 512px icon into HarmonyOS AppScope & entry resources.
mkdir -p "$harmony_dir/AppScope/resources/base/media" \
         "$harmony_dir/entry/src/main/resources/base/media"
cp "$root/assets/icons/harmony_512.png" "$harmony_dir/AppScope/resources/base/media/app_icon.png"
cp "$root/assets/icons/harmony_512.png" "$harmony_dir/entry/src/main/resources/base/media/icon.png"

mkdir -p "$root/dist"
zip_out="$root/dist/P0NIC-harmony-h1-project.zip"
rm -f "$zip_out"
(cd "$root/platforms" && zip -qry "$zip_out" harmony -x "harmony/*/build/*" "harmony/.hvigor/*" "harmony/oh_modules/*")
echo "staged $zip_out"
ls -lh "$zip_out"

if command -v hvigorw >/dev/null 2>&1; then
    (cd "$harmony_dir" && hvigorw assembleHap --mode module -p product=default -p buildMode=release --no-daemon)
    hap_src="$(find "$harmony_dir/entry/build" -name '*.hap' | head -n 1)"
    if [ -n "$hap_src" ] && [ -f "$hap_src" ]; then
        cp "$hap_src" "$root/dist/P0NIC-harmony-h1-unsigned.hap"
        echo "packaged $root/dist/P0NIC-harmony-h1-unsigned.hap"
        ls -lh "$root/dist/P0NIC-harmony-h1-unsigned.hap"
    fi
else
    echo "note: hvigorw not found; open platforms/harmony/ in DevEco Studio to build & sign .hap"
fi
