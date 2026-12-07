#!/usr/bin/env bash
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
