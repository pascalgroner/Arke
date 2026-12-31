#!/usr/bin/env bash
# Draws packaging/macos/talaria.icns from the logo. Needs a Mac with librsvg (brew install librsvg).
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../.."
set_dir=$(mktemp -d)/icon.iconset
mkdir "$set_dir"
for size in 16 32 128 256 512; do
  rsvg-convert -w $size -h $size crates/app/assets/brand/talaria.svg -o "$set_dir/icon_${size}x$size.png"
  rsvg-convert -w $((size * 2)) -h $((size * 2)) crates/app/assets/brand/talaria.svg \
    -o "$set_dir/icon_${size}x$size@2x.png"
done
iconutil -c icns "$set_dir" -o packaging/macos/talaria.icns
rm -rf "$(dirname "$set_dir")"
