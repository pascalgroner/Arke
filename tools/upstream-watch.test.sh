#!/usr/bin/env bash
set -euo pipefail
script="$(cd "$(dirname "$0")" && pwd)/upstream-watch.sh"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
export GIT_AUTHOR_NAME=t GIT_AUTHOR_EMAIL=t@t.test GIT_COMMITTER_NAME=t GIT_COMMITTER_EMAIL=t@t.test
commit() { git -C "$tmp/up" commit -q --allow-empty -m "$1"; git -C "$tmp/up" tag "$1"; }
expect() {
  got=$(cd "$tmp/fork" && "$script" "$tmp/up")
  [ "$got" = "$1" ] || { echo "FAIL: $2: expected '$1', got '$got'"; exit 1; }
}

git init -q "$tmp/up"
commit v0.9.0
git clone -q "$tmp/up" "$tmp/fork"
expect "" "up to date"
commit v0.10.0
expect v0.10.0 "a newer release, compared as numbers"
commit v0.11.0-rc.1
expect v0.10.0 "release candidates are skipped"
git -C "$tmp/fork" pull -q --no-rebase origin HEAD
expect "" "merged"
echo ok
