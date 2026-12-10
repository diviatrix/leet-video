#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
source scripts/build-lib.sh
init_env
: "${RELEASE_TYPE:?RELEASE_TYPE is not set (full | pre-release)}"
TAG="${TAG:-v$ver}"
command -v gh >/dev/null || { echo "'gh' not found" >&2; exit 1; }
if [ "$RELEASE_TYPE" = "pre-release" ]; then
  flags=(--prerelease)
else
  flags=(--latest)
fi
shopt -s nullglob
archives=(build/*.tar.gz)
[ ${#archives[@]} -gt 0 ] || { echo "no archives in build/" >&2; exit 1; }
if gh release view "$TAG" >/dev/null 2>&1; then
  gh release upload "$TAG" "${archives[@]}" --clobber
  gh release edit "$TAG" "${flags[@]}"
else
  gh release create "$TAG" "${archives[@]}" \
    --title "Stream Tracker $TAG" \
    --generate-notes \
    "${flags[@]}"
fi
