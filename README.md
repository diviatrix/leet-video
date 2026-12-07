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

Требования: Rust stable, Node 20+, ffmpeg в PATH (для экспорта), OBS 28+ с
включённым obs-websocket. GStreamer-плагины для воспроизведения видео вшиваются
в бандл скриптом выше — конечному пользователю ничего доустанавливать не нужно.
