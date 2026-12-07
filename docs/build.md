# Сборка и запуск (для разработчиков)

Инструкции для сборки из исходников. Пользователям — готовые билды
(см. README → «Установка»).

## Структура

```
crates/st-core/     # модели данных, JSON-схемы, атомарное чтение/запись
crates/st-obs/      # клиент obs-websocket v5
crates/st-hotkeys/  # глобальные хоткеи + перехват ввода для APM
crates/st-export/   # рендер клипов через ffmpeg (sidecar)
src-tauri/          # Tauri-приложение (трей + мост для UI)
src/                # фронтенд (React + TypeScript + Vite)
packaging/arch/     # PKGBUILD для Arch Linux (pacman-пакет)
docs/               # документация
```

## Разработка

```bash
# зависимости фронтенда
npm install

# GStreamer-плагины для бандла (сеть; кладёт в src-tauri/gstreamer-plugins)
./scripts/fetch-gstreamer-plugins.sh

# режим разработки (Vite + Tauri)
npm run tauri dev

# тесты ядра
cargo test --workspace
```

При сборке через cargo напрямую (без tauri-cli) нужен production-режим:
`cargo build --release --package stream-tracker-app --features custom-protocol`.
Без фичи WebView грузит devUrl вместо вшитых ассетов — белый экран.

## Релизные билды (все платформы)

```bash
./scripts/build-release.sh
```

Собирает всегда все платформы: Linux (AppImage + deb), Arch (makepkg),
Windows (NSIS, кросс-сборка cargo-xwin). Артефакты — в `build/` в корне
репозитория:

| Файл | Содержимое |
|---|---|
| `build/stream-tracker-<ver>-linux-x86_64-appimage.tar.gz` | AppImage |
| `build/stream-tracker-<ver>-linux-x86_64-deb.tar.gz` | deb-пакет |
| `build/stream-tracker-<ver>-linux-x86_64-pacman.tar.gz` | Arch-пакет `stream-tracker-git-*.pkg.tar.zst` + **`install.sh` рядом с ним** |
| `build/stream-tracker-<ver>-windows-x86_64-nsis.tar.gz` | NSIS-инсталлятор Windows (кросс-сборка) |

Установка из arch-архива: распаковать, `./install.sh` (это `sudo pacman -U`);
удаление — `./install.sh remove` или `sudo pacman -Rns stream-tracker-git`.
Двойной клик по `.pkg.tar.zst` установку не запускает: файл открывается
архиватором (это тарболл, а не инсталлятор как `.deb`/`.AppImage`).

## Релизы (GitHub Actions)

Публикация билдов в релиз GitHub — только вручную: Actions → **Release** →
Run workflow (`.github/workflows/release.yml`, self-hosted раннер).

Параметры запуска:

| Параметр | Смысл |
|---|---|
| `tag` | тег релиза (по умолчанию `v0.1`) |
| `release_type` | **`full`** — полный релиз (помечается как latest) или **`pre-release`** — предрелиз (помечается в GitHub как pre-release, latest не становится) |

### Сборочное окружение (Docker)

На раннере нужен только Docker: воркфлоу поднимает **один** сборочный образ
(`packaging/ci/Dockerfile`; база — Arch: makepkg родной, зависимости
GStreamer-плагинов бандла совпадают с плагинами; NSIS берётся из
Debian-пакета) и работает в **одном** контейнере `stream-tracker-builder`
через `docker exec`. Контейнер не удаляется, а только выключается
(`docker stop`) — кэши cargo/npm сохраняются между запусками, повторная
сборка не тратит время.

Внутри контейнера выполняются `./scripts/build-release.sh` (сборка всех
платформ) и `./scripts/publish-release.sh` (публикация `build/*.tar.gz` в
релиз). Локально `./scripts/build-release.sh` можно запускать и без Docker —
на Arch-системе со всеми зависимостями.

## Arch Linux (pacman)

```bash
cd packaging/arch
makepkg -si
```

Собирает и ставит пакет `stream-tracker-git` из рабочего дерева репозитория
(включая незакоммиченные правки; версия — из git). Медиастек — системные
пакеты `gst-plugins-{base,good,bad}` и `gst-libav`; вшивается только плагин
`asset://`. Опционально: `ffmpeg` (экспорт), `obs-studio` (интеграция записи).
Удаление: `sudo pacman -Rns stream-tracker-git`.

## Кросс-сборка Windows из Linux

```bash
# тулчейн (однократно)
rustup target add x86_64-pc-windows-msvc
cargo install cargo-xwin        # или готовый бинарь с GitHub releases
# makensis для NSIS-инсталлятора (в Arch/AUR: nsis; NSISDIR — если распакован локально)

# сборка: бинарь + NSIS-инсталлятор
NSISDIR=~/.local/nsis/usr/share/nsis \
  npm run tauri build -- --runner cargo-xwin --target x86_64-pc-windows-msvc
# результат: target/x86_64-pc-windows-msvc/release/bundle/nsis/stream-tracker_*_x64-setup.exe
```

GStreamer-бандл нужен только для Linux (WebView2 под Windows кодирует видео
сам). Подписи инсталлятора при кросс-сборке нет — это ожидаемо.
