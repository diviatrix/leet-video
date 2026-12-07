#!/usr/bin/env bash
# Пересборка всех билдов stream-tracker. ВСЕ платформы собираются всегда:
# Linux (AppImage + deb), Arch (pacman), Windows (NSIS, кросс-сборка cargo-xwin).
#
# Результат — папка build/ в корне репозитория:
#   build/stream-tracker-<ver>-linux-x86_64-appimage.tar.gz  (AppImage)
#   build/stream-tracker-<ver>-linux-x86_64-deb.tar.gz       (deb-пакет)
#   build/stream-tracker-<ver>-linux-x86_64-pacman.tar.gz    (Arch: внутри —
#       пакет stream-tracker-git-*.pkg.tar.zst + install.sh рядом с ним)
#   build/stream-tracker-<ver>-windows-x86_64-nsis.tar.gz    (NSIS-инсталлятор)
#
# Использование: ./scripts/build-release.sh
set -euo pipefail
cd "$(dirname "$0")/.."

repo_root=$PWD
bundle_dir="$repo_root/target/release/bundle"
nsis_dir="$repo_root/target/x86_64-pc-windows-msvc/release/bundle/nsis"
build_dir="$repo_root/build"
ver=$(node -p "require('$repo_root/src-tauri/tauri.conf.json').version")

# -- Подготовка окружения (важно для чистого чекаута CI) ---------------------
echo "== Подготовка окружения"
# Инструменты ставятся в ~/.cargo/bin (rustup, cargo install) и ~/.local/bin —
# в неинтерактивном шелле CI их нет в PATH, добавляем явно.
export PATH="$HOME/.cargo/bin:$HOME/.local/bin:$PATH"
if [ -f "$HOME/.cargo/env" ]; then
  # shellcheck disable=SC1091
  . "$HOME/.cargo/env"
fi
for tool in node npm cargo makepkg cargo-xwin makensis; do
  command -v "$tool" >/dev/null || {
    echo "не найден '$tool' — сборка невозможна" >&2
    exit 1
  }
done
# tauri-cli живёт в node_modules (npm run tauri) — зависимости ставим всегда,
# как в PKGBUILD (npm ci по package-lock.json).
npm ci
# GStreamer-плагины для бандла в репозиторий не входят (качаются скриптом).
if [ ! -d "$repo_root/src-tauri/gstreamer-plugins" ]; then
  "$repo_root/scripts/fetch-gstreamer-plugins.sh"
fi

# -- Linux: фронт + релизный бинарь + AppImage/deb --------------------------
echo "== Linux-бандлы (AppImage + deb)"
npm run tauri build -- --bundles appimage,deb

# -- Arch: pacman-пакет (makepkg собирает из рабочего дерева) ----------------
echo "== Arch (pacman)"
rm -f "$repo_root"/target/stream-tracker-git-*-x86_64.pkg.tar.zst
# -d (nodeps): зависимости готовит сборочное окружение (packaging/ci/Dockerfile),
# а не база пакетов — makepkg проверяет их через pacman, которого нет у
# rustup-тулчейна и в Debian; PKGBUILD остаётся корректным для ручного
# `makepkg -si` на Arch.
(cd packaging/arch && PKGDEST="$repo_root/target" makepkg -f -d --noconfirm)

# -- Windows: NSIS-инсталлятор (кросс-сборка cargo-xwin) ---------------------
echo "== Windows (NSIS, кросс-сборка)"
# NSISDIR — только если NSIS распакован локально; без него работает системный.
if [ -d "$HOME/.local/nsis/usr/share/nsis" ]; then
  export NSISDIR="$HOME/.local/nsis/usr/share/nsis"
fi
npm run tauri build -- --runner cargo-xwin --target x86_64-pc-windows-msvc

# -- Архивы-билды в build/ --------------------------------------------------
echo "== Архивы → $build_dir"
shopt -s nullglob
appimages=("$bundle_dir"/appimage/*.AppImage)
debs=("$bundle_dir"/deb/*.deb)
pkgs=("$repo_root"/target/stream-tracker-git-*-x86_64.pkg.tar.zst)
nsis=("$nsis_dir"/*.exe)
if [ ${#appimages[@]} -eq 0 ] || [ ${#debs[@]} -eq 0 ] || [ ${#pkgs[@]} -eq 0 ] || [ ${#nsis[@]} -eq 0 ]; then
  echo "не хватает артефактов для архивов (AppImage/deb/pkg/NSIS)" >&2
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

# Arch-архив: пакет + скрипт установки рядом с ним.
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

echo "== Готово"
ls -la "$build_dir"
