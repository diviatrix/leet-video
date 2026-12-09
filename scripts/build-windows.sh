#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/build-lib.sh"
require_tools node npm cargo cargo-xwin makensis
init_env
if [ -d "$HOME/.local/nsis/usr/share/nsis" ]; then
  export NSISDIR="$HOME/.local/nsis/usr/share/nsis"
fi
prepare_web

echo "== windows (nsis)"
CARGO_TARGET_DIR="$repo_root/target/build-win" \
  npm run tauri build -- --runner cargo-xwin --target x86_64-pc-windows-msvc >"$log_dir/windows.log" 2>&1

nsis_dir="$repo_root/target/build-win/x86_64-pc-windows-msvc/release/bundle/nsis"
shopt -s nullglob
nsis=("$nsis_dir"/*.exe)
if [ ${#nsis[@]} -lt 1 ]; then
  echo "missing build artifact (NSIS installer) - see target/build-logs/windows.log" >&2
  exit 1
fi
pack_tarball "stream-tracker-$ver-windows-x86_64-nsis.tar.gz" \
  "$nsis_dir" "$(basename "${nsis[0]}")"
echo "== windows: ok"
ls -1 "$build_dir" | grep -- "-windows-x86_64-nsis"
