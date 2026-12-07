#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

repo_root=$PWD
bundle_dir="$repo_root/target/release/bundle"
nsis_dir="$repo_root/target/x86_64-pc-windows-msvc/release/bundle/nsis"
build_dir="$repo_root/build"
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
npm ci
if [ ! -d "$repo_root/src-tauri/gstreamer-plugins" ] || [ ! -d "$repo_root/src-tauri/ffmpeg-bin" ]; then
  "$repo_root/scripts/fetch-gstreamer-plugins.sh"
fi

echo "== Linux bundles (AppImage + deb)"
npm run tauri build -- --bundles appimage,deb

echo "== Arch (pacman)"
rm -f "$repo_root"/target/stream-tracker-git-*-x86_64.pkg.tar.zst
(cd packaging/arch && PKGDEST="$repo_root/target" makepkg -f -d --noconfirm)

echo "== Windows (NSIS, cross-build)"
if [ -d "$HOME/.local/nsis/usr/share/nsis" ]; then
  export NSISDIR="$HOME/.local/nsis/usr/share/nsis"
fi
npm run tauri build -- --runner cargo-xwin --target x86_64-pc-windows-msvc

echo "== Archives -> $build_dir"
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
ls -la "$build_dir"
