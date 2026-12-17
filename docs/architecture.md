# Architecture

## Stack

| Layer | Technology | Rationale |
|---|---|---|
| Core | Rust (stable), tokio, serde | single language, cross-platform, reliability |
| OBS connection | obs-websocket v5 (built into OBS 28+), own minimal client (`st-obs`) | recording events (file path), `GetRecordStatus` (timecode), `GetRecordDirectory`; no native plugin |
| Live chat | `st-chat`: Twitch anonymous IRC over WebSocket + YouTube live chat polling | stream chat overlay without accounts or API keys |
| Hotkeys | `st-hotkeys`: XGrabKey (Linux, like Guake: X server grabs, on Wayland — through XWayland) + XDG GlobalShortcuts portal (Wayland without XWayland) + `device_query` polling (Windows) | global hotkeys without DE registration; one code base for all OSes |
| Input capture (APM) | `st-hotkeys::apm`: keyboard/mouse polling (`device_query`, 20 ms) + active window polling (X11 `_NET_ACTIVE_WINDOW` / Win32 `GetForegroundWindow`) for exclusions | counts actions in games; key filtering by DOM `KeyboardEvent.code` |
| Microphone capture | `st-audio`: PulseAudio record stream (Linux; PipeWire via the pulse compat layer) / cpal+WASAPI (Windows) | per-second peak levels without extra rights or dependencies; when the toggle is off the microphone is never opened |
| Video analysis (Video Dynamic) | `st-dynamic`: keyframes decoded by ffmpeg (`-skip_frame nokey` → raw grayscale) + pure-Rust matrix comparison | no OpenCV: the decoder is already in ffmpeg, and comparing ≤ 128 px grayscale matrices is trivial arithmetic |
| UI | Tauri 2 + TypeScript + React + Vite | lightweight binary, native dialogs (via `rfd`) |
| Timeline | own canvas component | no ready-made library fits this kind of timeline |
| Video preview | HTML5 `<video>` | frame-accurate seeking; the project threshold is 0.1 s |
| Export | ffmpeg CLI sidecar (process invocation) | no ffmpeg linking: GPL builds do not infect the code, updates independently |
| Packaging | Windows: NSIS/MSI; Linux: AppImage, .deb, pacman (packaging/arch/PKGBUILD) | macOS postponed |

## Components (cargo workspace)

```
leet-video/
  crates/
    st-core/     # data models, JSON schemas, atomic read/write, paths, time
    st-obs/      # obs-websocket v5 client: hello/auth, recording events, GetRecordStatus
    st-chat/     # live chat feeds: Twitch anonymous IRC, YouTube live chat polling
    st-hotkeys/  # global hotkeys (combo parsing, polling, events) + input capture for APM
    st-export/   # ffmpeg argument building, render queue, progress
    st-audio/    # microphone capture: device list, per-second level peaks
    st-dynamic/  # Video Dynamic: keyframe matrices, visual dynamics, .vdyn cache
  src-tauri/     # Tauri app: tray, background tracker, commands for the UI, embedded MCP server (docs/mcp.md)
  src/           # frontend (React + TS): player, timeline, queues, settings
  src/ui/kit.tsx # the UI design system: every reusable element of the interface
  docs/          # this documentation
```

Dependencies are directed: `src-tauri` → `st-*`; `st-*` do not depend on each
other (only on `st-core`).

## Data flows

```
   OBS ──ws──▶ st-obs ──▶ tracker (src-tauri, background) ──▶ ~/Documents/leet-video/<stem>.json
   keyboard ─▶ st-hotkeys ────────┘                         ▲
   keyboard/mouse ─▶ st-hotkeys::apm ──▶ tracker (APM buckets) ┤
   microphone ─────▶ st-audio ─────────▶ tracker (level buckets) ┘
                                                               │ read/write
   user ─▶ UI (React) ──tauri-commands──▶ application state
                                                               │
   clip queue ─▶ st-export ──▶ ffmpeg (process) ─▶ <clip-name>.mp4
   video file ─▶ st-dynamic ─▶ <stem>.vdyn (keyframe matrices + dynamics)
```

- **Tracker** (background mode, lives in the tray): keeps the OBS ws session,
  opens/creates a timeline file when a recording starts, appends a marker on a
  hotkey. The timecode comes from `GetRecordStatus.outputDuration` (active
  recording time, pauses excluded). Inside the tracker the capture engines
  (hotkeys, APM input, microphone) and the OBS client are independent
  subsystems: the captures start once per config and survive OBS reconnects —
  the OBS client is only the source of sessions and video timestamps.
- **Editor**: opens the video + neighboring JSON (timeline and clip queue),
  creates an editable project in `<project_dir>/`, imports the opened
  video onto its first video track, shows flags on the timeline, lets you edit
  markers and clips, and sends the queue to render.
- **APM**: input capture (`st-hotkeys::apm`) counts actions according to user
  settings (keys by profile, all mouse clicks, exclusions by active window) and
  appends per-second buckets into the same timeline file (see schema.md →
  "APM sample").
- **Microphone**: `st-audio` reads the selected microphone and sends the peak
  level of every second; the tracker appends it into the same timeline file
  (`mic[]`). The toggle off — the microphone is never opened.

## Decisions

1. **A companion through obs-websocket, not a native OBS plugin (C++)** — one
   entity, one language, no C++ builds for 2+ platforms. Hotkeys live in our
   app.
2. **One application (tray + editor), not two binaries** — the tracker starts
   in the tray, the editor window opens on demand.
3. **Export through ffmpeg as an external process**, not ffmpeg-* crates
   (linking): licensing, size, upgradability.
4. **Timestamps from the recording start** (not the stream start), so a marker
   always matches the position in the video file. The stream start time is
   additionally stored in JSON.
5. **Hotkeys through the system handler**: on Wayland — XDG Desktop Portal
   `GlobalShortcuts` (the compositor catches combinations and sends
   `Activated`, works globally including fullscreen games); on Windows and X11
   — keyboard polling (20 ms ≪ 0.1 s). Backends are swappable thanks to one
   API in `st-hotkeys`.
6. **React without a "smart" state manager** — the UI is mostly canvas, the
   state is simple.
7. **One UI design system** — the whole interface is assembled from the
   universal primitives in `src/ui/kit.tsx`: Row, Col, Section, Panel (with
   PanelHead/PanelBody), Field (variants: field, check, radio, inline) and the
   TextField/NumberField/SelectField/SliderField/CheckboxField/Switch /
   HotkeyButton controls, Button, IconButton, Notice, EmptyState, ItemRow,
   Label, TextInput/Select/TextArea, plus Modal and Tabs. A feature never
   introduces its own copy of an element or a new component for markup that
   the kit already provides; unique composition (canvases, chat chrome) is
   built from the same primitives. Styling is token classes only (no px, no
   inline styles, max 5 scale steps).
8. **The tray icon lives in application state, icons are 8-bit RGBA PNG only.**
   Tray states: OBS connected — `32x32-active.png` (static), recording or
   streaming — a spinning frame sequence generated at runtime from
   `128x128-active.png`, idle — `32x32.png`. Base art lives in `assets/icon.png`
   and `assets/icon_active.png`; `npx tauri icon assets/icon.png` regenerates
   the packaged set and the `-active` sizes are resized from `icon_active.png`.
   `tauri::tray::TrayIcon` is reference-counted: the icon is removed from the
   tray when the last reference drops, so it is stored via `app.manage()` (not
   in a local `setup()` variable). PNGs in `src-tauri/icons/` must be 8-bit
   RGBA: a 16-bit PNG decodes to `w*h*8` bytes, the `Image → tray_icon::Icon`
   conversion silently drops the data (it checks `w*h*4`) — the tray icon and
   window icon disappear without a single error.
8. **Tauri production mode is enabled by the `custom-protocol` feature** (see
   `src-tauri/Cargo.toml`). Without it tauri builds as dev (`cfg(dev)`) and the
   WebView loads `devUrl` (`http://localhost:5173`) instead of embedded assets —
   a white screen with "Could not connect to localhost". tauri-cli enables the
   feature itself for `tauri build`; when building with cargo directly
   (`packaging/arch/PKGBUILD`) pass `--features custom-protocol` explicitly.
9. **APM goes into the same timeline file as per-second buckets** (`apm[]`),
   not raw events: the file stays compact, the second counter is final (written
   as a closed second), merges on edit are by `t`. Input capture is polling
   (`device_query`, 20 ms), like the polling hotkey backend: no evdev/root
   rights and no native hooks; precision ≪ 0.1 s. Limitation — only input that
   went through the X server/Windows is visible.
10. **Microphone activity — per-second peak levels** (`mic[]`), not the audio
    itself: no audio is ever stored or leaves the app, the file stays compact,
    the level of a closed second is final. Capture is a plain record stream
    (PulseAudio/cpal) that only runs while the toggle is on; a disabled
    microphone is never opened. Levels are shown as a separate heatmap lane on
    the timeline — the louder the second, the higher the peak.
11. **Capture subsystems are independent of the OBS connection.** Hotkeys,
    APM input capture and microphone capture start once per config and survive
    OBS reconnects; only a config change (toggles, keys, device) restarts
    them. While OBS is disconnected their events are dropped — there is no
    reliable video time to map them to — and when OBS is back, writing resumes
    immediately without restarting the engines.
12. **Video Dynamic without OpenCV.** The dynamics of the visual change is
    computed from keyframes only: ffmpeg skips non-key frames on decode and
    outputs tiny grayscale matrices (wide side 8..=128 px), and `st-dynamic`
    compares neighboring matrices (mean absolute pixel difference). OpenCV
    would add a huge dependency for exactly zero benefit here — the decoder is
    already ffmpeg, the math is a few lines of Rust. The extracted frames live
    in a working file `<stem>.vdyn` next to the video, so re-opening the video
    does not re-decode anything.
13. **Builds are made inside one Docker image** (`packaging/ci/Dockerfile`, see
    build.md): one reusable container (stopped, never removed), download
    caches in named volumes (cargo registry/git, npm, cargo-xwin SDK), all
    three platforms compiled **in parallel** with separate `CARGO_TARGET_DIR`s
    (no fingerprint cross-invalidation: makepkg's `CFLAGS`/`LDFLAGS` from
    makepkg.conf no longer poison the plain builds' cache), thin LTO for fast
    links. The runner only needs Docker.

## Rejected options

| Option | Why not |
|---|---|
| Electron | weight (150+ MB), redundant with a Rust core |
| Native OBS plugin | C++ builds for Win/Linux, a second entity, longer development |
| Linking ffmpeg (ffmpeg-next) | GPL infection, painful builds, painful upgrades |
| libmpv instead of HTML5 video | frame accuracy needed — the threshold is 0.1 s |

## Debugging tools

`crates/*/examples/` contains utilities (run with `cargo run`):

| Tool | Purpose |
|---|---|
| `st-obs/examples/drive.rs` | OBS control: recording status, start/stop, profile parameters, event log, raw request |
| `st-hotkeys/examples/portal_probe.rs` | checking the system hotkey handler (registration + activation events) |
| `st-hotkeys/examples/fake_key.rs` | injecting presses via XTEST (debugging the polling backend; under Xwayland the key state is not reflected — X11 only) |
| `st-hotkeys/examples/keymap_probe.rs` | polling diagnostics: prints visible presses |

## Risks

- **Wayland and hotkeys**: global hotkeys are not forbidden but delegated to
  the system handler (XDG Desktop Portal `GlobalShortcuts`). Nuances:
  (1) the KDE backend ignores `preferred_trigger` — keys are assigned by us via
  KGlobalAccel (see behavior.md → "Hotkeys"); (2) the user can rebind the
  combination in the DE — the portal reports `ShortcutsChanged`, our copy in
  `config.json` may diverge from reality.
- **Wayland and APM**: the polling capture only sees events that went through
  the X server (XWayland windows) — input to Wayland-native games is not
  counted (workaround: run the game through XWayland/Wine). Active window
  exclusions on Wayland are limited to XWayland windows as well.
- **Media in the bundle**: the WebKit player needs GStreamer plugins (mp4/webm
  demuxers, audio sinks, parsers, decoders). We embed them into the app
  (`scripts/fetch-gstreamer-plugins.sh`) into `usr/lib/gstreamer-1.0` of the
  bundle — GStreamer resolves plugins relative to the libgstreamer location
  (relocated), so no env is needed. The AppImage is self-sufficient; the deb
  declares dependencies on `gstreamer1.0-{plugins-base,good,libav}`. In the
  pacman package (packaging/arch) the media stack is the system
  `gst-plugins-{base,good,bad}` + `gst-libav`, only the `asset://` plugin is
  embedded (placed into `/usr/lib/leet-video/gstreamer-plugins`, found by
  `setup_gstreamer_plugins()` in src-tauri/src/lib.rs). The AppImage bundle
  also embeds the ffmpeg CLI (`scripts/fetch-gstreamer-plugins.sh` puts
  ffmpeg/ffprobe into `src-tauri/ffmpeg-bin`), so clip export works out of the
  box there.
- **Remux in OBS**: with "automatically remux to mp4" the recording goes to
  `.mkv` and the file becomes `.mp4`. Matching is by stem (name without
  extension), not by full name.
- **Export precision**: stream copy cuts at keyframes (2–10 s). The exact clip
  boundary is the re-encode mode (default). The fast_copy option is for speed.
