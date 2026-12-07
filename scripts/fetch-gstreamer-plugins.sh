set -eu

OUT="$(dirname "$0")/../src-tauri/gstreamer-plugins"
FFMPEG_OUT="$(dirname "$0")/../src-tauri/ffmpeg-bin"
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

curl -sL --max-time 120 -o "$OUT/libgsttauriasset.so" \
    "https://github.com/tauri-apps/tauri-gstreamer-plugin/releases/download/gst-plugin-tauri-v0.0.2/libgsttauriasset-x86_64.so"

echo ">> ffmpeg + ffprobe"
curl -sL --max-time 300 -o "$TMP/ffmpeg.tar.zst" "https://archlinux.org/packages/extra/x86_64/ffmpeg/download/"
mkdir -p "$TMP/ffmpeg"
tar --zstd -xf "$TMP/ffmpeg.tar.zst" -C "$TMP/ffmpeg" --wildcards 'usr/bin/ffmpeg' 'usr/bin/ffprobe' 2>/dev/null || true
mkdir -p "$FFMPEG_OUT"
find "$TMP/ffmpeg" -type f \( -name ffmpeg -o -name ffprobe \) -exec cp -n {} "$FFMPEG_OUT/" \;

echo ">> plugins: $(ls "$OUT" | wc -l) -> $OUT"
echo ">> ffmpeg: $(ls "$FFMPEG_OUT" | wc -l) -> $FFMPEG_OUT"
