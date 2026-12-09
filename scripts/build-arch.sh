#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/build-lib.sh"
require_tools node npm cargo makepkg
init_env
prepare_web

echo "== arch (pacman)"
rm -f "$repo_root"/target/stream-tracker-git-*-x86_64.pkg.tar.zst
(
  cd packaging/arch &&
    CARGO_TARGET_DIR="$repo_root/target/build-arch" \
      PKGDEST="$repo_root/target" \
      makepkg -f -d --noconfirm
) >"$log_dir/arch.log" 2>&1

shopt -s nullglob
pkgs=("$repo_root"/target/stream-tracker-git-*-x86_64.pkg.tar.zst)
if [ ${#pkgs[@]} -lt 1 ]; then
  echo "missing build artifact (pacman package) - see target/build-logs/arch.log" >&2
  exit 1
fi
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
cp "${pkgs[0]}" packaging/arch/install.sh "$tmp/"
chmod +x "$tmp/install.sh"
pack_tarball "stream-tracker-$ver-linux-x86_64-pacman.tar.gz" \
  "$tmp" "$(basename "${pkgs[0]}")" install.sh
echo "== arch: ok"
ls -1 "$build_dir" | grep -- "-linux-x86_64-pacman"
