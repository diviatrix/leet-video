#!/usr/bin/env bash
# Публикация релиза GitHub: кладёт архивы из build/ в релиз.
#
# Используется CI (внутри сборочного контейнера, см. packaging/ci/Dockerfile):
# нужны gh CLI и переменные окружения:
#   TAG           — тег релиза (например v0.1);
#   RELEASE_TYPE  — full (полный релиз, становится latest) либо pre-release;
#   GH_TOKEN      — токен с правом contents: write.
#
# Повторный запуск с тем же тегом перезаливает архивы и выставляет тип заново.
set -euo pipefail
cd "$(dirname "$0")/.."

: "${TAG:?не задан TAG}"
: "${RELEASE_TYPE:?не задан RELEASE_TYPE (full | pre-release)}"
command -v gh >/dev/null || { echo "не найден gh CLI" >&2; exit 1; }

# Тип релиза передаётся в GitHub явно.
if [ "$RELEASE_TYPE" = "pre-release" ]; then
  flags=(--prerelease)
else
  flags=(--latest)
fi

shopt -s nullglob
archives=(build/*.tar.gz)
[ ${#archives[@]} -gt 0 ] || { echo "нет архивов в build/" >&2; exit 1; }

if gh release view "$TAG" >/dev/null 2>&1; then
  gh release upload "$TAG" "${archives[@]}" --clobber
  gh release edit "$TAG" "${flags[@]}"
else
  gh release create "$TAG" "${archives[@]}" \
    --title "Stream Tracker $TAG" \
    --generate-notes \
    "${flags[@]}"
fi
