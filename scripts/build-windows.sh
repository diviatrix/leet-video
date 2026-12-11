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
ensure_xwin_pathcch() {
  local um="${XWIN_CACHE:-$HOME/.cache}/cargo-xwin/xwin/sdk/lib/um/x86_64"
  [ -d "$um" ] || return 0
  if [ ! -e "$um/PathCch.lib" ]; then
    local base
    base=$(find "$um" -maxdepth 1 -iname "pathcch.lib" | head -1)
    [ -n "$base" ] && ln -s "$(basename "$base")" "$um/PathCch.lib"
  fi
}
run_win_build() {
  env "CMAKE_TOOLCHAIN_FILE_x86_64-pc-windows-msvc=$repo_root/scripts/msvc-static-runtime-toolchain.cmake" \
    CARGO_TARGET_DIR="$repo_root/target/build-win" \
    npm run tauri build -- --runner cargo-xwin --target x86_64-pc-windows-msvc >"$log_dir/windows.log" 2>&1
}
ensure_xwin_pathcch
rm -rf "$repo_root/target/build-win/x86_64-pc-windows-msvc/release/bundle/nsis"
run_win_build || {
  ensure_xwin_pathcch
  run_win_build
}
nsis_dir="$repo_root/target/build-win/x86_64-pc-windows-msvc/release/bundle/nsis"
shopt -s nullglob
nsis=("$nsis_dir"/*.exe)
if [ ${#nsis[@]} -lt 1 ]; then
  echo "missing build artifact (NSIS installer) - see target/build-logs/windows.log" >&2
  exit 1
fi
pack_tarball "leet-video-$ver-windows-x86_64-nsis.tar.gz" \
  "$nsis_dir" "$(basename "${nsis[0]}")"
echo "== windows: ok"
ls -1 "$build_dir" | grep -- "-windows-x86_64-nsis"
