#!/usr/bin/env bash
# Prints the newest stable Arke release tag that HEAD does not contain; nothing when up to date.
set -euo pipefail
remote=${1:-https://github.com/Koimsurai/Arke.git}
# Their own namespace: upstream's tags must not be mixed with the fork's or pushed to it.
git fetch --quiet --no-tags "$remote" '+refs/tags/v*:refs/upstream-tags/v*'
newest=$(git for-each-ref --format='%(refname:lstrip=2)' refs/upstream-tags |
  { grep -E '^v[0-9]+\.[0-9]+\.[0-9]+$' || true; } |
  sort -t. -k1.2,1n -k2,2n -k3,3n | tail -1)
[ -n "$newest" ] || { echo "no release tags at $remote" >&2; exit 1; }
git merge-base --is-ancestor "refs/upstream-tags/$newest" HEAD || echo "$newest"
