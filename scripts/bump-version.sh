#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/build-lib.sh"
level=${1:-}
dry_run=""
[ "${2:-}" = "--dry-run" ] && dry_run=1
case "$level" in
  x | y | z) ;;
  *)
    if ! [[ "$level" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
      echo "usage: $0 x|y|z|x.y.z [--dry-run]" >&2
      exit 1
    fi
    ;;
esac
init_env
current="$ver"
IFS=. read -r major minor patch <<<"$current"
case "$level" in
  x) next="$((major + 1)).0.0" ;;
  y) next="$major.$((minor + 1)).0" ;;
  z) next="$major.$minor.$((patch + 1))" ;;
  *) next="$level" ;;
esac
if [ -n "$dry_run" ]; then
  echo "$current -> $next (dry run)"
  exit 0
fi
sed -i "s/^version = \"$current\"$/version = \"$next\"/" "$repo_root/Cargo.toml"
cargo metadata --format-version 1 >/dev/null
echo "$current -> $next"
