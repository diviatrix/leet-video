<div align="center">

# Stream Tracker

**A lightweight OBS Studio companion for marking moments and cutting highlights in minutes.**

[![Release](https://img.shields.io/github/v/release/diviatrix/stream-tracker?style=flat-square)](https://github.com/diviatrix/stream-tracker/releases)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg?style=flat-square)](LICENSE)
[![Platform](https://img.shields.io/badge/Platform-Windows%20%7C%20Linux-lightgrey?style=flat-square)](#installation)
[![OBS Studio](https://img.shields.io/badge/OBS%20Studio-28%2B-302E31?style=flat-square&logo=obsstudio&logoColor=white)](https://obsproject.com/)

---
Stop scrubbing through hours of VODs to find your best plays. **Stream Tracker** connects to OBS Studio and automatically records a timeline of your stream or recording — combining hotkey flag markers with optional mouse/keyboard and microphone/video activity heatmaps.

All natural collected params helps you to crop top moments from your stream or recording. 

Want to mark exact moment of fight? Good joke? Setup some hotkeys, press a hotkey mid-game to flag a moment and see them as emojis on timeline.

Find your highlights on timeline, add your clips with simple tools as queue. Render them in one go. 

</div>
<img width="1344" height="916" alt="image" src="https://github.com/user-attachments/assets/90177c00-40cd-46aa-9c28-c0ed851795ba" />

---

## Features

- **Automatic OBS Sync** — Tracking starts and stops automatically with your OBS stream or recording. Timestamps stay aligned with the video file, even across recording pauses.
- **In-Game Flag Hotkeys** — Drop customizable markers (`💀` kill, `😂` funny, etc.) directly from your game without alt-tabbing.
- **Activity Heatmap (Optional)** — Visualize high-intensity moments on the timeline based on mouse and keyboard APM. Supports FPS/MOBA presets, custom key sets, and app exclusions (e.g., Discord, Telegram).
- **Microphone Heatmap (Optional)** — A separate heatmap lane shows how loud each moment was: the louder the second, the higher the peaks. Pick any microphone from your system; when the toggle is off the microphone is never listened to.
- **Video Dynamic Heatmap** — A heatmap of the visual dynamics: keyframes are decoded into tiny grayscale matrices and compared — where the picture changes often, the lane lights up; static stretches stay dark. Processing starts automatically when a video is opened (toggleable) with a progress bar, and the result is cached next to the video.
- **Fast Highlight Clipper** — Set in/out points (or snap around a marker), crop the frame if needed, and batch-render clips from 1000 kbps up to source bitrate.
- **Unobtrusive Tray Mode** — Runs quietly in the system tray while you play; open the editor only when you're ready to cut.
- **Bilingual UI** — Switch between English (default) and Russian in settings.

## Installation

Download the latest build for your platform from the [**Releases**](https://github.com/diviatrix/stream-tracker/releases) page (builds are also available in `build/`):

| Platform | Package | How to Install |
| :--- | :--- | :--- |
| **Windows** | `stream-tracker-*-windows-x86_64-nsis.tar.gz` | Extract and run `…-setup.exe` |
| **Linux (Universal)** | `stream-tracker-*-linux-x86_64-appimage.tar.gz` | Extract and run the `.AppImage` |
| **Debian / Ubuntu** | `stream-tracker-*-linux-x86_64-deb.tar.gz` | `sudo apt install ./stream-tracker_*.deb` |
| **Arch / CachyOS / Manjaro** | `stream-tracker-*-linux-x86_64-pacman.tar.gz` | Extract and run `./install.sh` (`./install.sh remove` to uninstall) |

### Prerequisites

- **[OBS Studio 28+](https://obsproject.com/)** (`obs-websocket` is built in).
- **FFmpeg** *(only required for exporting clips)*:

| OS | Install Command |
| :--- | :--- |
| **Windows** | `winget install Gyan.FFmpeg` |
| **Debian / Ubuntu** | `sudo apt install ffmpeg` |
| **Arch / CachyOS / Manjaro** | `sudo pacman -S ffmpeg` |

> [!TIP]
> **No manual setup needed:** The Linux AppImage bundles FFmpeg out of the box. If FFmpeg is missing, the app offers to download and install it automatically at startup (or from **Settings → Dependencies** and **Help** at any time). The **Help** menu also checks your system and provides copyable commands for any missing dependencies.

## Usage

1. **Launch** Stream Tracker (runs in the system tray) and OBS Studio.
2. **Start streaming or recording** in OBS — Stream Tracker connects automatically and saves an event file alongside your video.
3. **Flag moments** during gameplay using your configured hotkeys.
4. **Open your VOD** in the editor (**Open video**) to inspect flag markers, the activity heatmaps, and clip boundaries.
5. **Export highlights** — Select in/out ranges, add them to the render queue, and click **Render**. Finished clips are saved to a `clips/` folder next to the source video.

### Configuration

All options are available in the in-app **Settings** menu:
- **OBS Connection:** WebSocket host, port, and password.
- **Flags:** Custom labels, emojis, and global hotkeys.
- **Export:** Target bitrate/quality and output directory.
- **APM Tracking:** Mouse/keyboard toggles, FPS/MOBA or custom key profiles, and excluded apps.
- **Microphone:** Activity toggle, input device selection, and live level meter.
- **Video Dynamic:** Auto-processing toggle (starts right when a video is opened).
- **Language:** English / Russian.

## Privacy

> [!NOTE]
> **Local-first & opt-in.** Everything is stored locally on your machine — nothing is ever sent over the network.

- Mouse and keyboard activity is recorded **only if explicitly enabled**, and **only while OBS is actively streaming or recording**.
- When input tracking toggles are off, Stream Tracker does not monitor mouse or keyboard events at all.
- The microphone is listened to **only when its toggle is on**, and only the per-second loudness level is stored — audio itself is never recorded.
- Excluded applications (`Telegram` and `Discord` by default) are ignored and never recorded in statistics.

## Development & License

- **Building from source:** See [docs/build.md](docs/build.md).
- **Documentation:** Architecture, JSON schemas, and behavior specs are in [`docs/`](docs/README.md).
- **License:** Distributed under the [MIT License](LICENSE).
