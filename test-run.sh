#!/usr/bin/env bash
# Starts the newest test build of Talaria (Arke on macOS) from this checkout and follows its log (macOS, Linux):
#   ./test-run.sh [--build] [folder]
# --build builds first; without a build yet it does so anyway. Settings, state, cache and logs go
# to target/test-run/, so an installed copy's are not touched. The files shown are the real ones.
set -euo pipefail

usage() { sed -n '2,5s/^# \{0,1\}//p' "$0"; }

folder=$HOME
build=0
for arg in "$@"; do
  case $arg in
    --build) build=1 ;;
    -h | --help) usage; exit 0 ;;
    -*) echo "unknown option: $arg" >&2; usage >&2; exit 2 ;;
    *) folder=$arg ;;
  esac
done
[ -d "$folder" ] || { echo "no such folder: $folder" >&2; exit 2; }
folder=$(cd "$folder" && pwd)

cd "$(dirname "${BASH_SOURCE[0]}")"
target=${CARGO_TARGET_DIR:-$PWD/target}

newest_build() {
  local newest='' exe
  for exe in "$target"/{debug,release,release-fast}/arke; do
    if [ -x "$exe" ] && { [ -z "$newest" ] || [ "$exe" -nt "$newest" ]; }; then newest=$exe; fi
  done
  echo "$newest"
}

exe=$(newest_build)
if [ "$build" = 1 ] || [ -z "$exe" ]; then
  # macOS isn't ported yet: crates/app/build.rs stops there without this.
  ARKE_UNPORTED=1 cargo build --locked -p arke-app --bin arke
  exe=$(newest_build)
fi

data=$target/test-run
mkdir -p "$data/logs"
log=$data/logs/arke-$(date +%Y-%m-%d).log
touch "$log"
echo "build: $exe"
echo "log:   $log"

XDG_CONFIG_HOME=$data/config XDG_STATE_HOME=$data/state XDG_CACHE_HOME=$data/cache \
  ARKE_LOG_STDERR=1 RUST_BACKTRACE=1 \
  RUST_LOG=${RUST_LOG:-info,arke_app=debug,arke_core=debug,arke_platform=debug,arke_remote=debug,lopdf=off,zbus=warn} \
  "$exe" "$folder" >>"$log" 2>&1 &
app=$!
tail -n 0 -F "$log" &
follow=$!
trap 'kill "$app" "$follow" 2>/dev/null || true' EXIT
trap 'exit 130' INT TERM

code=0
wait "$app" || code=$?
sleep 1 # The log's last lines.
echo "Arke ended with code $code"
exit "$code"
