#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/build-lib.sh"
require_tools node npm cargo
init_env
prepare_web
echo "== linux (appimage, deb)"
rm -rf "$repo_root/target/build-linux/release/bundle/appimage" \
  "$repo_root/target/build-linux/release/bundle/deb"
CARGO_TARGET_DIR="$repo_root/target/build-linux" \
  npm run tauri build -- --bundles appimage,deb >"$log_dir/linux.log" 2>&1
bundle_dir="$repo_root/target/build-linux/release/bundle"
shopt -s nullglob
appimages=("$bundle_dir"/appimage/*.AppImage)
debs=("$bundle_dir"/deb/*.deb)
if [ ${#appimages[@]} -lt 1 ] || [ ${#debs[@]} -lt 1 ]; then
  echo "missing build artifacts (AppImage/deb) - see target/build-logs/linux.log" >&2
  exit 1
fi
pack_tarball "leet-video-$ver-linux-x86_64-appimage.tar.gz" \
  "$bundle_dir/appimage" "$(basename "${appimages[0]}")"
pack_tarball "leet-video-$ver-linux-x86_64-deb.tar.gz" \
  "$bundle_dir/deb" "$(basename "${debs[0]}")"
echo "== linux: ok"
ls -1 "$build_dir" | grep -- "-linux-x86_64-appimage\|-linux-x86_64-deb"
