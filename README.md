# stream-tracker

Кроссплатформенное приложение (Linux, Windows) для трекинга хайлайтов стрима:

- **Трекер** (фон, трей): подключается к OBS через obs-websocket, по глобальному хоткею
  ставит флаги-маркеры в JSON-таймлайн (таймкоды относительно начала записи).
- **Редактор**: открывает видео + таймлайн, показывает флаги на таймлайне с зумом,
  позволяет править маркеры, собирать клипы (in/out + кроп) и рендерить их через ffmpeg.

## Статус

Ранняя разработка. Документация — в [`docs/`](docs/README.md):
[архитектура](docs/architecture.md), [JSON-схемы](docs/schema.md),
[поведение](docs/behavior.md).

## Структура

```
crates/st-core/     # модели данных, JSON-схемы, атомарное чтение/запись
crates/st-obs/      # клиент obs-websocket v5
crates/st-hotkeys/  # глобальные хоткеи
crates/st-export/   # рендер клипов через ffmpeg (sidecar)
src-tauri/          # Tauri-приложение (трей + мост для UI)
src/                # фронтенд (React + TypeScript + Vite)
packaging/arch/     # PKGBUILD для Arch Linux (pacman-пакет)
docs/               # документация
```

## Сборка и запуск

```bash
# зависимости фронтенда
npm install

# GStreamer-плагины для бандла (сеть; кладёт в src-tauri/gstreamer-plugins)
./scripts/fetch-gstreamer-plugins.sh

# режим разработки (Vite + Tauri)
npm run tauri dev

# сборка релиза (AppImage + deb)
npm run tauri build

# тесты ядра
cargo test --workspace
```

При сборке через cargo напрямую (без tauri-cli) нужен production-режим:
`cargo build --release --package stream-tracker-app --features custom-protocol`.
Без фичи WebView грузит devUrl вместо вшитых ассетов — белый экран.

### Arch Linux (pacman)

```bash
cd packaging/arch
makepkg -si
```

Собирает и ставит пакет `stream-tracker-git` из рабочего дерева репозитория
(включая незакоммиченные правки; версия — из git). Медиастек — системные
пакеты `gst-plugins-{base,good,bad}` и `gst-libav`; вшивается только плагин
`asset://`. Опционально: `ffmpeg` (экспорт), `obs-studio` (интеграция записи).

### Кросс-сборка Windows из Linux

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

Требования: Rust stable, Node 20+, ffmpeg в PATH (для экспорта), OBS 28+ с
включённым obs-websocket. GStreamer-плагины для воспроизведения видео вшиваются
в бандл скриптом выше — конечному пользователю ничего доустанавливать не нужно.
Под Windows: ffmpeg в PATH, WebView2 Runtime (уже есть в Windows 10/11).
