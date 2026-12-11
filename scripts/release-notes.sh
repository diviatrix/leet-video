#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
ver=${1:?usage: release-notes.sh x.y.z}
ver=${ver#v}
notes=$(awk -v ver="$ver" '
  /^## / { if (found) exit; if ($2 == ver) found=1; next }
  found { print }
' CHANGELOG.md)
if [ -z "${notes// }" ]; then
  echo "no CHANGELOG.md section for $ver" >&2
  exit 1
fi
printf '%s\n' "$notes"
