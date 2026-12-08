#!/usr/bin/env bash
# Downloads Arch gstreamer plugins + ffmpeg/ffprobe into src-tauri/ for bundling.
#
# Resilience:
#   - errors are shown (no silent `curl -s`), stalled transfers abort quickly
#   - package downloads fall back across several mirrors, then to the local cache
#   - successful downloads are cached in $ST_FETCH_CACHE (default
#     ~/.cache/stream-tracker/deps), which in CI lives on a docker volume, so a
#     flaky network only matters the first time
set -euo pipefail

OUT="$(dirname "$0")/../src-tauri/gstreamer-plugins"
FFMPEG_OUT="$(dirname "$0")/../src-tauri/ffmpeg-bin"
CACHE="${ST_FETCH_CACHE:-$HOME/.cache/stream-tracker/deps}"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

BASE_URL="https://archlinux.org/packages/extra/x86_64"
MIRRORS=(
    "https://geo.mirror.pkgbuild.com"
    "https://mirror.rackspace.com/archlinux"
    "https://mirrors.kernel.org/archlinux"
)

mkdir -p "$CACHE"

# Silent progress meter (CI logs), visible errors, retry transient failures,
# and bail out of a stalled transfer after 30s below 10 KiB/s.
curl_get() {
    curl -sSL --retry 2 --retry-delay 2 --connect-timeout 15 \
        --speed-limit 10240 --speed-time 30 --max-time 300 "$@"
}

valid_archive() { # <file> - is it a real tarball (HTTP error pages are not)?
    if command -v zstd >/dev/null 2>&1; then
        zstd -t "$1" >/dev/null 2>&1
    else
        [ -s "$1" ]
    fi
}

# Try the versioned mirror URLs (fast to fail), then the redirector, then the
# cache. On success the archive is validated and stored in the cache.
download_pkg() { # <pkgname> <dest>
    local pkg=$1 dest=$2 url base filename
    local urls=()

    # The redirector's Location reveals the current versioned filename, which
    # lets us pull the same file from any mirror.
    filename=$(curl -fsS --connect-timeout 15 --max-time 60 \
        -o /dev/null -w '%{redirect_url}' \
        "$BASE_URL/$pkg/download/" 2>/dev/null || true)
    filename=${filename##*/}

    if [ -n "$filename" ]; then
        for base in "${MIRRORS[@]}"; do
            urls+=("$base/extra/os/x86_64/$filename")
        done
    fi
    urls+=("$BASE_URL/$pkg/download/")

    for url in "${urls[@]}"; do
        echo "   trying $url"
        if curl_get -o "$dest" "$url" && valid_archive "$dest"; then
            cp -f "$dest" "$CACHE/$pkg.pkg.tar.zst"
            return 0
        fi
        rm -f "$dest"
    done

    if [ -s "$CACHE/$pkg.pkg.tar.zst" ]; then
        echo "   WARNING: download failed, using cached $pkg.pkg.tar.zst" >&2
        cp -f "$CACHE/$pkg.pkg.tar.zst" "$dest"
        return 0
    fi

    echo "ERROR: could not download package '$pkg' from any source" >&2
    return 1
}

for pkg in gstreamer gst-plugins-base-libs gst-plugins-base gst-plugins-good gst-plugins-bad-libs gst-plugins-bad gst-libav; do
    echo ">> $pkg"
    download_pkg "$pkg" "$TMP/$pkg.tar.zst"
    mkdir -p "$TMP/$pkg"
    if ! tar --zstd -xf "$TMP/$pkg.tar.zst" -C "$TMP/$pkg" --wildcards 'usr/lib/gstreamer-1.0/*'; then
        echo "ERROR: failed to extract $pkg (no usr/lib/gstreamer-1.0 content?)" >&2
        exit 1
    fi
done

mkdir -p "$OUT"
find "$TMP" -path '*gstreamer-1.0/*.so' -exec cp -n {} "$OUT/" \;
if [ -z "$(ls -A "$OUT")" ]; then
    echo "ERROR: no gstreamer plugins extracted into $OUT" >&2
    exit 1
fi

echo ">> libgsttauriasset"
if [ -s "$CACHE/libgsttauriasset.so" ]; then
    cp -f "$CACHE/libgsttauriasset.so" "$OUT/libgsttauriasset.so"
else
    curl_get -o "$OUT/libgsttauriasset.so" \
        "https://github.com/tauri-apps/tauri-gstreamer-plugin/releases/download/gst-plugin-tauri-v0.0.2/libgsttauriasset-x86_64.so"
    cp -f "$OUT/libgsttauriasset.so" "$CACHE/libgsttauriasset.so"
fi

echo ">> ffmpeg + ffprobe"
download_pkg ffmpeg "$TMP/ffmpeg.tar.zst"
mkdir -p "$TMP/ffmpeg"
tar --zstd -xf "$TMP/ffmpeg.tar.zst" -C "$TMP/ffmpeg" --wildcards 'usr/bin/ffmpeg' 'usr/bin/ffprobe'
mkdir -p "$FFMPEG_OUT"
find "$TMP/ffmpeg" -type f \( -name ffmpeg -o -name ffprobe \) -exec cp -n {} "$FFMPEG_OUT/" \;
if [ ! -s "$FFMPEG_OUT/ffmpeg" ] || [ ! -s "$FFMPEG_OUT/ffprobe" ]; then
    echo "ERROR: ffmpeg/ffprobe missing in $FFMPEG_OUT" >&2
    exit 1
fi

echo ">> plugins: $(ls "$OUT" | wc -l) -> $OUT"
echo ">> ffmpeg: $(ls "$FFMPEG_OUT" | wc -l) -> $FFMPEG_OUT"
