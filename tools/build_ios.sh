#!/bin/sh
# Build the native iOS arm64 unsigned IPA (`dist/P0NIC-ios-arm64-unsigned.ipa`).
#
# Prerequisites (macOS + Xcode):
#   - `rustup target add aarch64-apple-ios`
#   - `brew install xcodegen`
#
# Output IPA can be sideloaded via AltStore / SideStore / TrollStore / Sideloadly,
# or re-signed with an Apple Developer certificate for TestFlight / App Store.
#
# usage: sh tools/build_ios.sh
set -eu

root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"

rustup target add aarch64-apple-ios
cargo_bin="$(rustup which cargo)"
export RUSTC="$(rustup which rustc)"
export PATH="$(dirname "$cargo_bin"):$PATH"

# Keep staticlib symbol tables clean for Apple ld; Xcode performs final strip.
CARGO_PROFILE_RELEASE_STRIP=none "$cargo_bin" build --release --lib \
    --target aarch64-apple-ios --no-default-features --features mobile

# Sync latest approved W1 1024px opaque AppIcon into the Xcode asset catalog.
cp "$root/assets/icons/ios_1024.png" \
    "$root/platforms/ios/Assets.xcassets/AppIcon.appiconset/AppIcon-1024.png"

app_ver="$(awk -F'"' '/^version[[:space:]]*=/ { print $2; exit }' "$root/Cargo.toml")"
app_ver="${app_ver:-0.16.1}"

if ! command -v xcodegen >/dev/null 2>&1; then
    echo "xcodegen not found; install with: brew install xcodegen" >&2
    exit 1
fi

(cd "$root/platforms/ios" && xcodegen generate)

derived="$root/platforms/ios/build"
rm -rf "$derived"
xcodebuild \
    -project "$root/platforms/ios/P0NIC.xcodeproj" \
    -scheme P0NIC \
    -configuration Release \
    -sdk iphoneos \
    -arch arm64 \
    -derivedDataPath "$derived" \
    MARKETING_VERSION="$app_ver" \
    CODE_SIGNING_ALLOWED=NO \
    CODE_SIGNING_REQUIRED=NO \
    CODE_SIGN_IDENTITY="" \
    AD_HOC_CODE_SIGNING_ALLOWED=NO \
    build

app_path="$derived/Build/Products/Release-iphoneos/P0NIC.app"
if [ ! -d "$app_path" ]; then
    echo "error: built P0NIC.app not found at $app_path" >&2
    exit 1
fi

work="$(mktemp -d)"
mkdir -p "$work/Payload" "$root/dist"
cp -R "$app_path" "$work/Payload/P0NIC.app"
ipa_path="$root/dist/P0NIC-ios-arm64-unsigned.ipa"
rm -f "$ipa_path"
(cd "$work" && zip -qry "$ipa_path" Payload)
rm -rf "$work"

echo "packaged $ipa_path"
ls -lh "$ipa_path"
