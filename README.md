<div align="center">

# Stream Tracker

**A lightweight OBS Studio companion for marking moments and cutting highlights in minutes.**

[![Release](https://img.shields.io/github/v/release/diviatrix/stream-tracker?style=flat-square)](https://github.com/diviatrix/stream-tracker/releases)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg?style=flat-square)](LICENSE)
[![Platform](https://img.shields.io/badge/Platform-Windows%20%7C%20Linux-lightgrey?style=flat-square)](#installation)
[![OBS Studio](https://img.shields.io/badge/OBS%20Studio-28%2B-302E31?style=flat-square&logo=obsstudio&logoColor=white)](https://obsproject.com/)

---

**Turn your VOD into a highlight reel without scrubbing through hours of footage.** Stream Tracker connects to OBS Studio and builds a timeline of your stream or recording, bringing together hotkey markers and optional activity heatmaps.

Mark a fight, a funny moment, or anything worth revisiting with a hotkey. Your markers appear right on the timeline, alongside optional mouse/keyboard, microphone, and video-dynamics activity.

Pick the moments you want, add them to the render queue, and export your clips together.

<table>
  <tr>
    <th align="left">Timeline</th>
    <th align="left">Highlights</th>
  </tr>
  <tr>
    <td><strong>00:00</strong></td>
    <td>🟪🟪🟪🟪🟪 ━━━ 💀 ━━━━━ 😂 ━━ 🟪🟪🟪🟪 <strong>01:00</strong></td>
  </tr>
  <tr>
    <td>Activity</td>
    <td>▂ ▄ ▆ ▃ ▇ ▅ ▂ ▄ ▆ ▇ ▃ ▅ ▂</td>
  </tr>
  <tr>
    <td>Clip ranges</td>
    <td>🟩🟩🟩🟩 &nbsp;&nbsp;&nbsp;&nbsp;&nbsp;&nbsp; 🟩🟩🟩🟩🟩 &nbsp;&nbsp;&nbsp; 🟩🟩🟩</td>
  </tr>
</table>

<sub>Example timeline: flag memorable moments, spot activity spikes, and select clip ranges.</sub>

</div>
<img width="1344" height="916" alt="Stream Tracker editor showing a video timeline and highlights" src="https://github.com/user-attachments/assets/90177c00-40cd-46aa-9c28-c0ed851795ba" />

---

## Features

- **Automatic OBS Sync** — Tracking starts and stops automatically with your OBS stream or recording. Timestamps stay aligned with the video file, even across recording pauses.
- **In-Game Flag Hotkeys** — Drop customizable markers (`💀` kill, `😂` funny, etc.) directly from your game without alt-tabbing.
- **Activity Heatmap (Optional)** — Visualize high-intensity moments on the timeline based on mouse and keyboard APM. Supports FPS/MOBA presets, custom key sets, and app exclusions (e.g., Discord).
- **Microphone Heatmap (Optional)** — A separate heatmap lane shows how loud each moment was. Choose any microphone from your system; when disabled, it is not monitored.
- **Video Dynamic Heatmap** — See visual changes across your video at a glance. Keyframes are analyzed to highlight dynamic moments and distinguish them from static stretches.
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
> **No manual setup needed:** The Linux AppImage bundles FFmpeg out of the box. If FFmpeg is missing, the app offers to download and install it automatically at startup (or from **Settings → Dependencies**).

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
