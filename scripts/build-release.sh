#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

repo_root=$PWD
build_dir="$repo_root/build"
log_dir="$repo_root/target/build-logs"
ver=$(node -p "require('$repo_root/src-tauri/tauri.conf.json').version")

echo "== Environment"
export PATH="$HOME/.cargo/bin:$HOME/.local/bin:$PATH"
if [ -f "$HOME/.cargo/env" ]; then
  . "$HOME/.cargo/env"
fi
for tool in node npm cargo makepkg cargo-xwin makensis; do
  command -v "$tool" >/dev/null || {
    echo "'$tool' not found - cannot build" >&2
    exit 1
  }
done
mkdir -p "$log_dir"
npm ci --no-audit --no-fund >"$log_dir/npm.log" 2>&1
if [ ! -d "$repo_root/src-tauri/gstreamer-plugins" ] || [ ! -d "$repo_root/src-tauri/ffmpeg-bin" ]; then
  "$repo_root/scripts/fetch-gstreamer-plugins.sh" >"$log_dir/plugins.log" 2>&1
fi

if [ -d "$HOME/.local/nsis/usr/share/nsis" ]; then
  export NSISDIR="$HOME/.local/nsis/usr/share/nsis"
fi

rm -f "$repo_root"/target/stream-tracker-git-*-x86_64.pkg.tar.zst

echo "== Frontend (built once for all platforms)"
node scripts/build-frontend.mjs >"$log_dir/frontend.log" 2>&1
export ST_SKIP_FRONTEND=1

echo "== Platforms build in parallel (logs in target/build-logs)"
(
  CARGO_TARGET_DIR="$repo_root/target/build-linux" \
    npm run tauri build -- --bundles appimage,deb
) >"$log_dir/linux.log" 2>&1 &
pid_linux=$!

(
  cd packaging/arch &&
    CARGO_TARGET_DIR="$repo_root/target/build-arch" \
      PKGDEST="$repo_root/target" \
      makepkg -f -d --noconfirm
) >"$log_dir/arch.log" 2>&1 &
pid_arch=$!

(
  CARGO_TARGET_DIR="$repo_root/target/build-win" \
    npm run tauri build -- --runner cargo-xwin --target x86_64-pc-windows-msvc
) >"$log_dir/windows.log" 2>&1 &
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

echo "== Archives -> $build_dir"
bundle_dir="$repo_root/target/build-linux/release/bundle"
nsis_dir="$repo_root/target/build-win/x86_64-pc-windows-msvc/release/bundle/nsis"
shopt -s nullglob
appimages=("$bundle_dir"/appimage/*.AppImage)
debs=("$bundle_dir"/deb/*.deb)
pkgs=("$repo_root"/target/stream-tracker-git-*-x86_64.pkg.tar.zst)
nsis=("$nsis_dir"/*.exe)
if [ ${#appimages[@]} -eq 0 ] || [ ${#debs[@]} -eq 0 ] || [ ${#pkgs[@]} -eq 0 ] || [ ${#nsis[@]} -eq 0 ]; then
  echo "missing build artifacts (AppImage/deb/pkg/NSIS)" >&2
  exit 1
fi

rm -rf "$build_dir"
mkdir -p "$build_dir"

tar -C "$bundle_dir/appimage" -czf \
  "$build_dir/stream-tracker-$ver-linux-x86_64-appimage.tar.gz" \
  "$(basename "${appimages[0]}")"
tar -C "$bundle_dir/deb" -czf \
  "$build_dir/stream-tracker-$ver-linux-x86_64-deb.tar.gz" \
  "$(basename "${debs[0]}")"

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
cp "${pkgs[0]}" packaging/arch/install.sh "$tmp/"
chmod +x "$tmp/install.sh"
tar -C "$tmp" -czf \
  "$build_dir/stream-tracker-$ver-linux-x86_64-pacman.tar.gz" \
  "$(basename "${pkgs[0]}")" install.sh

tar -C "$nsis_dir" -czf \
  "$build_dir/stream-tracker-$ver-windows-x86_64-nsis.tar.gz" \
  "$(basename "${nsis[0]}")"

echo "== Done"
ls -1 "$build_dir"
