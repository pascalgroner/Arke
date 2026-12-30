#!/usr/bin/env bash
# Removes what building left in this checkout and says how much that freed:
#   packaging/macos/clean.sh [--all] [--dry-run]
# Without --all: the packaging's working files and cargo's incremental data. With --all also the
# compiled programs and the disk image, so the next build starts from nothing.
# Only build output is touched: never sources, settings or logs (target/test-run stays).
set -euo pipefail

all=0 dry=0
for arg in "$@"; do
  case $arg in
    --all) all=1 ;;
    --dry-run | -n) dry=1 ;;
    -h | --help) sed -n '2,6s/^# \{0,1\}//p' "$0"; exit 0 ;;
    *) echo "unknown option: $arg" >&2; exit 2 ;;
  esac
done

cd "$(dirname "${BASH_SOURCE[0]}")/../.."
target=${CARGO_TARGET_DIR:-$PWD/target}
[ -d "$target" ] || { echo "nothing to clean: no $target"; exit 0; }
# Removing files under a running build would break it.
if pgrep -x cargo >/dev/null || pgrep -x rustc >/dev/null; then
  echo "a build is running: try again when it has ended" >&2
  exit 1
fi

shopt -s nullglob
paths=("$target"/macos/stage "$target"/macos/icon.iconset "$target"/macos/notarise.zip
  "$target"/macos/notary.log "$target"/build-dmg.log
  "$target"/{debug,release,release-fast}/incremental "$target"/*-apple-darwin/*/incremental)
if [ $all = 1 ]; then
  paths=("$target"/macos "$target"/build-dmg.log "$target"/{debug,release,release-fast}
    "$target"/*-apple-darwin "$target"/tmp)
fi

files=0 kib=0
for path in "${paths[@]}"; do
  [ -e "$path" ] || continue
  count=$(find "$path" -type f | wc -l)
  size=$(du -sk "$path" | cut -f1)
  files=$((files + count))
  kib=$((kib + size))
  echo "$path ($((size / 1024)) MB)"
  [ $dry = 1 ] || rm -rf -- "$path"
done
verb=removed
[ $dry = 0 ] || verb="would remove"
echo "$verb $files files, $((kib / 1024)) MB"
