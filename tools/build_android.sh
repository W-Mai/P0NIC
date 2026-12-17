#!/bin/sh
# Build the native Android arm64-v8a APK (`dist/P0NIC-android-arm64.apk`).
#
# Prerequisites:
#   - Rust target: `rustup target add aarch64-linux-android`
#   - `cargo install cargo-ndk`
#   - Android SDK + NDK (`ANDROID_NDK_HOME` or `ANDROID_HOME/ndk/<ver>`)
#   - JDK 17 + `gradle` (8.x)
#
# Optional release signing env vars (falls back to debug keystore if unset):
#   P0NIC_ANDROID_KEYSTORE, P0NIC_ANDROID_KEYSTORE_PASSWORD,
#   P0NIC_ANDROID_KEY_ALIAS, P0NIC_ANDROID_KEY_PASSWORD
#
# usage: sh tools/build_android.sh
set -eu

root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"

rustup target add aarch64-linux-android
cargo_bin="$(rustup which cargo)"
export RUSTC="$(rustup which rustc)"
export PATH="$(dirname "$cargo_bin"):$PATH"

if ! command -v cargo-ndk >/dev/null 2>&1; then
    echo "cargo-ndk not found; install with: cargo install cargo-ndk" >&2
    exit 1
fi

jni_dir="$root/platforms/android/app/src/main/jniLibs"
mkdir -p "$jni_dir"

cargo ndk -t arm64-v8a --platform 26 -o "$jni_dir" \
    build --release --lib --no-default-features --features android

# Sync latest approved W1 Adaptive Icons into Android mipmap resources.
res_dir="$root/platforms/android/app/src/main/res/mipmap-xxxhdpi"
mkdir -p "$res_dir"
cp "$root/assets/icons/android_bg_432.png" "$res_dir/ic_launcher_background.png"
cp "$root/assets/icons/android_fg_432.png" "$res_dir/ic_launcher_foreground.png"
cp "$root/assets/icons/android_legacy_512.png" "$res_dir/ic_launcher.png"

gradle_bin="${GRADLE_BIN:-gradle}"
if [ -x "$root/platforms/android/gradlew" ]; then
    gradle_bin="$root/platforms/android/gradlew"
fi

(cd "$root/platforms/android" && "$gradle_bin" --no-daemon assembleRelease)

apk_src="$(find "$root/platforms/android/app/build/outputs/apk/release" -name '*.apk' | head -n 1)"
if [ -z "$apk_src" ] || [ ! -f "$apk_src" ]; then
    echo "error: release APK not found under platforms/android/app/build/outputs/apk/release" >&2
    exit 1
fi

mkdir -p "$root/dist"
cp "$apk_src" "$root/dist/P0NIC-android-arm64.apk"
echo "packaged $root/dist/P0NIC-android-arm64.apk"
ls -lh "$root/dist/P0NIC-android-arm64.apk"
