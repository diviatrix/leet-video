#!/bin/sh
# Подтягивает GStreamer-плагины для воспроизведения медиа в бандл приложения.
#
# Зачем: WebKit-плееру нужны демуксеры (mp4/webm), синки аудио, парсеры и
# декодеры. Мы вшиваем их в приложение (как это делают браузеры/видеоредакторы),
# чтобы конечному пользователю ничего доустанавливать не требовалось.
#
# Источник — пакеты Arch Linux (x86_64), извлекаются только .so-плагины.
# Запуск: scripts/fetch-gstreamer-plugins.sh (сеть; кладёт в src-tauri/gstreamer-plugins/)
set -eu

OUT="$(dirname "$0")/../src-tauri/gstreamer-plugins"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

BASE_URL="https://archlinux.org/packages/extra/x86_64"
for pkg in gstreamer gst-plugins-base-libs gst-plugins-base gst-plugins-good gst-plugins-bad-libs gst-plugins-bad gst-libav; do
    echo ">> $pkg"
    curl -sL --max-time 300 -o "$TMP/$pkg.tar.zst" "$BASE_URL/$pkg/download/"
    mkdir -p "$TMP/$pkg"
    tar --zstd -xf "$TMP/$pkg.tar.zst" -C "$TMP/$pkg" --wildcards 'usr/lib/gstreamer-1.0/*' 2>/dev/null || true
done

mkdir -p "$OUT"
find "$TMP" -path '*gstreamer-1.0/*.so' -exec cp -n {} "$OUT/" \;

# Плагин протокола asset:// (та же сборка, что качает tauri-cli) — без него
# AppImage не играет медиа по asset:// (в deb его кладёт сам tauri, в AppImage — нет).
curl -sL --max-time 120 -o "$OUT/libgsttauriasset.so" \
    "https://github.com/tauri-apps/tauri-gstreamer-plugin/releases/download/gst-plugin-tauri-v0.0.2/libgsttauriasset-x86_64.so"

echo ">> плагинов: $(ls "$OUT" | wc -l) → $OUT"
