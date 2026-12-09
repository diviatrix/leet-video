#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
source scripts/build-lib.sh
require_tools node npm cargo makepkg cargo-xwin makensis
init_env
prepare_web
export ST_SKIP_NPM=1 ST_SKIP_FRONTEND=1

rm -rf "$build_dir"

echo "== Platforms build in parallel (logs in target/build-logs)"
./scripts/build-linux.sh >"$log_dir/linux.log" 2>&1 &
pid_linux=$!
./scripts/build-arch.sh >"$log_dir/arch.log" 2>&1 &
pid_arch=$!
./scripts/build-windows.sh >"$log_dir/windows.log" 2>&1 &
pid_windows=$!

fail=0
wait_for() {
  local name=$1
  local pid=$2
  if wait "$pid"; then
    echo "== $name: ok"
  else
    echo "== $name: FAILED (target/build-logs/$name.log)" >&2
    tail -n 25 "$log_dir/$name.log" >&2
    fail=1
  fi
}
wait_for linux "$pid_linux"
wait_for arch "$pid_arch"
wait_for windows "$pid_windows"
[ "$fail" -eq 0 ] || exit 1

echo "== Done"
ls -1 "$build_dir"
