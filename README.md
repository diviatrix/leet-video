# Stream Tracker

**A companion app for streamers on top of OBS.** It connects to OBS and
automatically records stream events: while OBS is streaming or recording,
Stream Tracker keeps a timeline with flag markers and mouse/keyboard activity.

It solves the main pain after a stream: no more scrubbing through two hours of
footage to find the best moments. Press a hotkey during the game to mark a
moment — after the stream you open the video and see every mark and every
"hot" segment on the timeline, so cutting highlights takes minutes instead of
hours.

## Features

- **Automatic OBS binding**: when OBS starts a stream or recording, event
  tracking starts by itself. Timestamps match the video file exactly, recording
  pauses do not break them.
- **Flag markers with hotkeys** right from the game: 💀 kill, 😂 funny — the
  set of flags and key combinations is configurable.
- **Mouse and keyboard activity (APM)** — optional. The timeline shows where
  the action was: the higher and brighter a heatmap bar, the more activity.
- **Microphone activity** — optional, a separate heatmap on the timeline: the
  louder the moment, the higher the peaks. Pick a specific microphone in
  settings; when the toggle is off the microphone is never listened to.
  Everything is configurable: which keys to count (FPS / MOBA profiles or your
  own set), which applications to exclude (Telegram, Discord).
  **If the toggles are off, the app does not watch mouse or keyboard at all.**
- **Highlight cutting**: mark in → out (or take a range around a marker),
  crop the frame if needed, and queue it for render. Encode quality ranges
  from 1000 kbps up to the source video bitrate.
- **Tray and background mode**: the app lives in the tray and does not
  interfere with the game; the editor opens on demand.
- **Interface in English or Russian**, switchable in settings (default: English).

## Usage

### 1. Prerequisites

One copyable command per OS:

| OS | Command |
|---|---|
| Windows | `winget install Gyan.FFmpeg` |
| Debian / Ubuntu | `sudo apt install ffmpeg` |
| Arch / CachyOS / Manjaro | `sudo pacman -S ffmpeg` |

- **OBS Studio 28+** — obs-websocket is built into OBS: <https://obsproject.com/>
- **FFmpeg** is only needed for clip export. The AppImage build already
  includes FFmpeg — nothing to install there. On Windows the app can install
  FFmpeg by itself (**Help → Install automatically**).
- Open **Help** in the app at any time: it shows exactly what is missing on
  your system and how to install it, with a copyable command.

### 2. Install Stream Tracker

Builds are in the **Releases** section (and in `build/` of the repository):

| Platform | File | Install |
|---|---|---|
| Windows | `stream-tracker-*-windows-x86_64-nsis.tar.gz` | unpack and run `…-setup.exe` |
| Linux (universal) | `stream-tracker-*-linux-x86_64-appimage.tar.gz` | unpack and run the `.AppImage` |
| Linux (Debian/Ubuntu) | `stream-tracker-*-linux-x86_64-deb.tar.gz` | `sudo apt install ./stream-tracker_*.deb` |
| Arch / CachyOS / Manjaro | `stream-tracker-*-linux-x86_64-pacman.tar.gz` | unpack, `./install.sh` (remove with `./install.sh remove`) |

### 3. Record and cut highlights

1. Start Stream Tracker (tray icon) and OBS.
2. Start a stream or recording in OBS — the app connects by itself and writes
   events to a file next to the video.
3. During the game, mark the best moments with flag hotkeys.
4. After the stream, open the video in the editor ("Open video"): the timeline
   shows flag markers, the APM and microphone heatmaps and clip boundaries.
5. Select in → out, queue the clips and press "Render" — the finished clips
   land in the `clips` folder next to the video.

Settings cover: OBS connection, flags (name, emoji, hotkey), export (encode
quality, folder), APM (mouse/keyboard, excluded applications, keys — FPS / MOBA
profiles or your own set), microphone (activity toggle, input device, live
level meter) and interface language.

## Privacy

Mouse and keyboard events are recorded **only if you enabled that**, and only
during a stream or recording. Toggles off — the app does not watch input at
all. Excluded applications (Telegram, Discord by default) never end up in the
statistics. The microphone is listened to **only when its toggle is on**, and
only the per-second loudness level is stored — the audio itself is never
recorded or sent anywhere. Everything is written locally, nothing is sent
anywhere.

## For developers

Building from source — [docs/build.md](docs/build.md). Project documentation —
in [`docs/`](docs/README.md): architecture, JSON schemas, behavior.
License — MIT.
