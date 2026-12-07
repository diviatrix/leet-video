#!/usr/bin/env bash
# Install stream-tracker (Arch Linux / CachyOS / Manjaro) from the
# stream-tracker-<ver>-linux-x86_64-pacman.tar.gz archive: this script sits
# next to the package inside the archive.
#
#   ./install.sh          — install the package (sudo pacman -U)
#   ./install.sh remove   — uninstall stream-tracker
#
# The package is a regular pacman package, so it can be removed later with
# `sudo pacman -Rns stream-tracker-git` or any GUI package manager
# (pamac, octopi). Double-clicking a .pkg.tar.zst does not install anything out
# of the box: the file opens in an archive manager (Ark) — it is a tarball,
# not an installer (unlike .deb/.AppImage).
set -euo pipefail
cd "$(dirname "$0")"

pkgname=stream-tracker-git

case "${1:-install}" in
  install)
    shopt -s nullglob
    pkgs=("${pkgname}"-*-x86_64.pkg.tar.zst)
    if [ ${#pkgs[@]} -eq 0 ]; then
      echo "package ${pkgname}-*-x86_64.pkg.tar.zst not found next to this script" >&2
      exit 1
    fi
    sudo pacman -U --needed "${pkgs[0]}"
    echo
    echo "Installed. Remove with: ./install.sh remove (or: sudo pacman -Rns ${pkgname})"
    echo "Optional: ffmpeg (clip export), obs-studio (recording integration)."
    ;;
  remove)
    sudo pacman -Rns "${pkgname}"
    ;;
  *)
    echo "usage: $0 [install|remove]" >&2
    exit 2
    ;;
esac
