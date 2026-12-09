#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
build_dir="$repo_root/build"
log_dir="$repo_root/target/build-logs"

require_tools() {
  for tool in "$@"; do
    command -v "$tool" >/dev/null || {
      echo "'$tool' not found - cannot build" >&2
      exit 1
    }
  done
}

init_env() {
  cd "$repo_root"
  mkdir -p "$log_dir"
  ver=$(sed -n '/^\[workspace.package\]/,/^\[/{s/^version = "\(.*\)"$/\1/p}' "$repo_root/Cargo.toml")
}

prepare_web() {
  if [ -z "${ST_SKIP_NPM:-}" ]; then
    npm ci --no-audit --no-fund >"$log_dir/npm.log" 2>&1
  fi
  if [ ! -d "$repo_root/src-tauri/gstreamer-plugins" ] || [ ! -d "$repo_root/src-tauri/ffmpeg-bin" ]; then
    "$repo_root/scripts/fetch-gstreamer-plugins.sh" >"$log_dir/plugins.log" 2>&1
  fi
  if [ -z "${ST_SKIP_FRONTEND:-}" ]; then
    node scripts/build-frontend.mjs >"$log_dir/frontend.log" 2>&1
    export ST_SKIP_FRONTEND=1
  fi
}

pack_tarball() {
  local out=$1 dir=$2
  shift 2
  mkdir -p "$build_dir"
  tar -C "$dir" -czf "$build_dir/$out" "$@"
}
