#!/bin/sh
set -eu
repo=diviatrix/leet-video
tag=${1:-latest}
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
if [ "$tag" = "latest" ]; then
  api="https://api.github.com/repos/$repo/releases/latest"
else
  api="https://api.github.com/repos/$repo/releases/tags/$tag"
fi
release=$(curl -fsSL "$api" 2>/dev/null) || release=""
if [ -z "$release" ] && [ "$tag" != "latest" ]; then
  api="https://api.github.com/repos/$repo/releases/tags/v${tag#v}"
  release=$(curl -fsSL "$api" 2>/dev/null) || release=""
fi
if [ -z "$release" ]; then
  echo "failed to read the release: $tag" >&2
  exit 1
fi
tag_name=$(printf '%s' "$release" | grep -o '"tag_name": *"[^"]*"' | head -n1 | cut -d'"' -f4)
family=""
if [ -r /etc/os-release ]; then
  family=$(. /etc/os-release 2>/dev/null; printf '%s %s' "${ID:-}" "${ID_LIKE:-}")
fi
case "$family" in
  *debian* | *ubuntu* | *mint* | *pop* | *elementary* | *kali*)
    suffix=-linux-x86_64-deb.tar.gz
    ;;
  *arch* | *manjaro* | *cachyos* | *endeavouros*)
    suffix=-linux-x86_64-pacman.tar.gz
    ;;
  *)
    suffix=-linux-x86_64-appimage.tar.gz
    ;;
esac
suffix=${PKG_SUFFIX:-$suffix}
url=""
for u in $(printf '%s' "$release" | grep -o '"browser_download_url": *"[^"]*"' | cut -d'"' -f4); do
  case "$u" in
    *"$suffix")
      url=$u
      break
      ;;
  esac
done
if [ -z "$url" ]; then
  echo "no $suffix asset in release ${tag_name:-$tag}" >&2
  exit 1
fi
echo "Installing LeetVideo ${tag_name:-$tag} ($suffix)"
curl -fsSL -o "$tmp/asset.tar.gz" "$url"
tar -xzf "$tmp/asset.tar.gz" -C "$tmp"
case "$suffix" in
  *-deb.tar.gz)
    deb=""
    for f in "$tmp"/*.deb; do
      if [ -f "$f" ]; then
        deb=$f
        break
      fi
    done
    if [ -z "$deb" ]; then
      echo "no .deb package in the archive" >&2
      exit 1
    fi
    if command -v apt >/dev/null 2>&1; then
      sudo apt install -y "$deb"
    else
      sudo dpkg -i "$deb"
    fi
    echo "Installed. Run: leet-video"
    ;;
  *-pacman.tar.gz)
    cd "$tmp"
    bash ./install.sh
    ;;
  *)
    app=""
    for f in "$tmp"/*.AppImage "$tmp"/*.appimage; do
      if [ -f "$f" ]; then
        app=$f
        break
      fi
    done
    if [ -z "$app" ]; then
      echo "no AppImage in the archive" >&2
      exit 1
    fi
    mkdir -p "$HOME/.local/bin" "$HOME/.local/share/applications"
    cp "$app" "$HOME/.local/bin/leet-video"
    chmod +x "$HOME/.local/bin/leet-video"
    printf '[Desktop Entry]\nType=Application\nName=LeetVideo\nExec="%s"\nTerminal=false\nCategories=AudioVideo;Video;\n' \
      "$HOME/.local/bin/leet-video" >"$HOME/.local/share/applications/leet-video.desktop"
    echo "Installed to $HOME/.local/bin/leet-video"
    echo "Run it with: leet-video (add ~/.local/bin to PATH) or from the applications menu"
    ;;
esac
