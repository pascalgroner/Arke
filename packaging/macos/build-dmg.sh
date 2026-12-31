#!/usr/bin/env bash
# Builds Talaria.app (the macOS version of Arke, under its own name) and a signed disk image for macOS into target/macos/:
#   packaging/macos/build-dmg.sh [--build-only | --package-only]
# --build-only compiles the program; --package-only signs and packs what was compiled before.
# CI runs the two apart, so the build never runs with the signing key at hand.
# Universal (Apple silicon and Intel) when both Rust targets are installed, else this Mac's.
# Signs with MACOS_SIGN_IDENTITY, or the keychain's Developer ID Application certificate.
# With MACOS_NOTARY_PROFILE (xcrun notarytool store-credentials) Apple also notarises both;
# MACOS_NOTARY_KEYCHAIN names the keychain that holds the profile, if not the default one.
# MACOS_BUNDLE_ID replaces the app's ID. The name, logo and ID are the fork's own (TRADEMARK.md).
# Releases (CI): ARKE_BUILD_NUMBER makes the version <version>.<number>, and ARKE_RELEASES_REPO
# (owner/name) is where the built app looks for updates. With ARKE_RELEASE_TAG too, what an update
# needs is written beside the disk image: the app as a zip, its checksum and version.json.
set -euo pipefail

build=1 package=1
case ${1:-} in
  '') ;;
  --build-only) package=0 ;;
  --package-only) build=0 ;;
  *) echo "unknown option: $1" >&2; exit 2 ;;
esac

cd "$(dirname "${BASH_SOURCE[0]}")/../.."
target=${CARGO_TARGET_DIR:-$PWD/target}
out=$target/macos
app=$out/Talaria.app
bundle_id=${MACOS_BUNDLE_ID:-io.github.pascalgroner.Talaria}
short=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
version=$short build_number=$short
if [ -n "${ARKE_BUILD_NUMBER:-}" ]; then
  build_number=$ARKE_BUILD_NUMBER
  version=$short.$build_number
  export ARKE_VERSION=$version ARKE_CHANNEL=stable
fi

installed=$(rustup target list --installed)
binaries=()
for arch in aarch64-apple-darwin x86_64-apple-darwin; do
  grep -qx "$arch" <<<"$installed" || continue
  if [ $build = 1 ]; then
    ARKE_UNPORTED=1 cargo build --release --locked -p arke-app --bin arke --target "$arch"
  fi
  binaries+=("$target/$arch/release/arke")
done
[ ${#binaries[@]} -gt 0 ] || { echo "no macOS Rust target installed" >&2; exit 1; }
[ $package = 1 ] || exit 0
for binary in "${binaries[@]}"; do
  [ -x "$binary" ] || { echo "not built yet: $binary" >&2; exit 1; }
done

identity=${MACOS_SIGN_IDENTITY:-$(security find-identity -v -p codesigning |
  grep -m1 'Developer ID Application' | cut -d'"' -f2 || true)}
[ -n "$identity" ] || { echo "no Developer ID Application certificate in the keychain" >&2; exit 1; }

rm -rf "$out"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" "$out/icon.iconset"
lipo -create "${binaries[@]}" -output "$app/Contents/MacOS/talaria"

for size in 16 32 128 256 512; do
  rsvg-convert -w $size -h $size crates/app/assets/brand/talaria.svg -o "$out/icon.iconset/icon_${size}x$size.png"
  rsvg-convert -w $((size * 2)) -h $((size * 2)) crates/app/assets/brand/talaria.svg \
    -o "$out/icon.iconset/icon_${size}x$size@2x.png"
done
iconutil -c icns "$out/icon.iconset" -o "$app/Contents/Resources/talaria.icns"

cp LICENSE NOTICE THIRD_PARTY_LICENSES.md "$app/Contents/Resources/"

cat >"$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>Talaria</string>
  <key>CFBundleDisplayName</key><string>Talaria</string>
  <key>CFBundleIdentifier</key><string>$bundle_id</string>
  <key>CFBundleExecutable</key><string>talaria</string>
  <key>CFBundleIconFile</key><string>talaria</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$short</string>
  <key>CFBundleVersion</key><string>$build_number</string>
  <key>LSMinimumSystemVersion</key><string>13.0</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.utilities</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>CFBundleDocumentTypes</key>
  <array><dict>
    <key>CFBundleTypeName</key><string>Folder</string>
    <key>CFBundleTypeRole</key><string>Viewer</string>
    <key>LSHandlerRank</key><string>Alternate</string>
    <key>LSItemContentTypes</key><array><string>public.folder</string><string>public.volume</string></array>
  </dict></array>
  <key>NSHumanReadableCopyright</key><string>Copyright © 2026 Koimsurai. AGPL-3.0. Talaria is based on Arke, modified by P. Groner.</string>
  <key>NSDesktopFolderUsageDescription</key><string>Talaria shows and manages the files in this folder.</string>
  <key>NSDocumentsFolderUsageDescription</key><string>Talaria shows and manages the files in this folder.</string>
  <key>NSDownloadsFolderUsageDescription</key><string>Talaria shows and manages the files in this folder.</string>
  <key>NSRemovableVolumesUsageDescription</key><string>Talaria shows and manages the files on this disk.</string>
  <key>NSNetworkVolumesUsageDescription</key><string>Talaria shows and manages the files on this share.</string>
</dict>
</plist>
PLIST
plutil -lint "$app/Contents/Info.plist"

notarise() {
  xcrun notarytool submit "$1" --keychain-profile "$MACOS_NOTARY_PROFILE" \
    ${MACOS_NOTARY_KEYCHAIN:+--keychain "$MACOS_NOTARY_KEYCHAIN"} --wait | tee "$out/notary.log"
  grep -q 'status: Accepted' "$out/notary.log"
}

codesign --force --options runtime --timestamp --sign "$identity" "$app"
codesign --verify --strict "$app"
if [ -n "${MACOS_NOTARY_PROFILE:-}" ]; then
  ditto -c -k --keepParent "$app" "$out/notarise.zip"
  notarise "$out/notarise.zip"
  xcrun stapler staple "$app" # Before it goes into the disk image.
  rm "$out/notarise.zip"
fi

dmg=$out/Talaria-$version-macos.dmg
mkdir -p "$out/stage"
ditto "$app" "$out/stage/Talaria.app"
ln -sfn /Applications "$out/stage/Applications"
hdiutil create -quiet -volname Talaria -srcfolder "$out/stage" -ov -format UDZO "$dmg"
codesign --force --timestamp --sign "$identity" "$dmg"
if [ -n "${MACOS_NOTARY_PROFILE:-}" ]; then
  notarise "$dmg"
  xcrun stapler staple "$dmg"
else
  echo "not notarised: set MACOS_NOTARY_PROFILE before giving the files to anyone"
fi
rm -rf "$out/stage" "$out/icon.iconset" "$out/notary.log"
if [ -n "${ARKE_BUILD_NUMBER:-}" ] && [ -n "${ARKE_RELEASES_REPO:-}" ] && [ -n "${ARKE_RELEASE_TAG:-}" ]; then
  # What a running Talaria downloads to update itself (update.rs), made after stapling.
  zip=talaria-$version-macos.zip
  ditto -c -k --keepParent "$app" "$out/$zip"
  (cd "$out" && shasum -a 256 "$zip" >"$zip.sha256")
  printf '{\n  "version": "%s",\n  "released": "%s",\n  "release_url": "https://github.com/%s/releases/tag/%s",\n  "size": %s\n}\n' \
    "$version" "$(date -u +%F)" "$ARKE_RELEASES_REPO" "$ARKE_RELEASE_TAG" "$(stat -f %z "$out/$zip")" \
    >"$out/version.json"
fi
shasum -a 256 "$dmg"
echo "done: $dmg ($(lipo -archs "$app/Contents/MacOS/talaria"))"
