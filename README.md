<div align="center">

# Stream Tracker

**A lightweight OBS Studio companion for marking moments and cutting highlights in minutes.**

[![Release](https://img.shields.io/github/v/release/diviatrix/stream-tracker?style=flat-square)](https://github.com/diviatrix/stream-tracker/releases)
[![License: Noncommercial](https://img.shields.io/badge/License-Custom%20Noncommercial-orange.svg?style=flat-square)](LICENSE)
[![Platform](https://img.shields.io/badge/Platform-Windows%20%7C%20Linux-lightgrey?style=flat-square)](#installation)
[![OBS Studio](https://img.shields.io/badge/OBS%20Studio-28%2B-302E31?style=flat-square&logo=obsstudio&logoColor=white)](https://obsproject.com/)

---

**Turn your VOD into a highlight reel without scrubbing through hours of footage.**
</div>

Stream Tracker connects to OBS Studio and builds a timeline of your stream or recording, bringing together hotkey markers, optional activity heatmaps, and AI tools that turn the footage into text and ready-made highlights.
- **Mark the moment** — Set a hotkey for a fight, a funny moment, or anything worth revisiting. Your markers appear as emojis right on the timeline.
- **Find the action** — Optional mouse/keyboard, microphone, and video-dynamics heatmaps make active moments easy to spot.
- **Ask AI for the best moments** — The Highlights tab ranks candidates from your heatmaps, markers and speech, and an AI pass over the actual frames picks the real gameplay moments.
- **Turn speech into text** — Transcribe the session audio into a text timeline and cut clips by phrases: select a phrase — get the clip. Recognition runs fully local on CPU or through an AI backend.
- **Plug in any AI brain** — Local Ollama, or OpenAI, Claude, OpenRouter and any OpenAI-compatible server, with voice and image recognition.
- **Cut your highlights** — Choose the moments you want, add them to the render queue, and export your clips together.

<img width="1346" height="998" alt="image" src="https://github.com/user-attachments/assets/a875dec7-807f-4daf-98fd-a78d0f83b9b1" />

---

## Features

- **Automatic OBS Sync** — Tracking starts and stops automatically with your OBS stream or recording. Timestamps stay aligned with the video file, even across recording pauses.
- **In-Game Flag Hotkeys** — Drop customizable markers (`💀` kill, `😂` funny, etc.) directly from your game without alt-tabbing.
- **Activity Heatmap (Optional)** — Visualize high-intensity moments on the timeline based on mouse and keyboard APM. Supports FPS/MOBA presets, custom key sets, and app exclusions (e.g., Discord).
- **Microphone Heatmap (Optional)** — A separate heatmap lane shows how loud each moment was. Choose any microphone from your system; when disabled, it is not monitored.
- **Video Dynamic Heatmap** — See visual changes across your video at a glance. Keyframes are analyzed to highlight dynamic moments and distinguish them from static stretches.
- **Fast Highlight Clipper** — Set in/out points (or snap around a marker), crop the frame if needed, and batch-render clips from 1000 kbps up to source bitrate.
- **Text Timeline** — Transcribe session audio and cut clips by text. Two recognition paths: fully local on CPU with downloadable models across four families (Whisper, Parakeet, Paraformer, Qwen3-ASR), or through a plugged-in AI inference backend. Click a phrase in the transcript to snap in/out points to it.
- **Unobtrusive Tray Mode** — Runs quietly in the system tray while you play; open the editor only when you're ready to cut.
- **Bilingual UI** — Switch between English (default) and Russian in settings.
- **Flags, Batteries Included** — A ready-made flag set out of the box (`🚩` Mark, `⭐` Highlight, `😂` Funny, `💀` Fail), full editing with hotkeys, and import/export of flag sets.
- **Pluggable AI Inference** — Run a **local neural network** (Ollama) or plug in **third-party inference** — OpenAI, Claude, OpenRouter, or any OpenAI-compatible server — with voice and image recognition support. Model lists load right into the settings (with per-1M-token prices for OpenRouter).

## 🔮 Plans

What's cooking for the next versions:

- **🧠 AI Highlight Detection** — Neural networks will automatically find and highlight the best moments straight from the footage. The analysis runs in layers: first the existing signal sources — APM, microphone, and video dynamics — narrow down the candidates, then the original frames are analyzed on top of them to decide what genuinely is an action/highlight moment.
- **📝 AI Text Timeline** — Speech recognition builds a full text timeline of your stream, so you can **edit and crop clips by text**: select a phrase — get the clip. Local processing by default — modern speech models run comfortably even on CPU, so your audio never has to leave your machine.

## Installation

**Install from the terminal** — paste one command:

Linux (Debian/Ubuntu, Arch-based, or any other distro — the script picks the
right package and installs the latest release):

```sh
curl -fsSL https://raw.githubusercontent.com/diviatrix/stream-tracker/main/packaging/install.sh | sh
```

Windows (PowerShell):

```powershell
irm https://raw.githubusercontent.com/diviatrix/stream-tracker/main/packaging/install.ps1 | iex
```

Or download the latest build for your platform from the [**Releases**](https://github.com/diviatrix/stream-tracker/releases) page (builds are also available in `build/`):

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

   > **Connect to OBS:** In OBS, open **Tools → WebSocket Server Settings** and make sure the WebSocket server is enabled (on by default in OBS 28+). Note the port (4455 by default) and set a password if you like. Enter the same host, port, and password in Stream Tracker (**Settings → OBS Connection**). If no password is set in OBS, leave it empty.

2. **Start streaming or recording** in OBS — Stream Tracker connects automatically and saves an event file alongside your video.
3. **Flag moments** during gameplay using your configured hotkeys.
4. **Open your VOD** in the editor (**Open video**) to inspect flag markers, the activity heatmaps, and clip boundaries.
5. **Export highlights** — Select in/out ranges, add them to the render queue, and click **Render**. Finished clips are saved to a `clips/` folder next to the source video.

### Usage Scenarios

**Scenario 1 — Recording with OBS (recommended).** When OBS records locally, Stream Tracker saves the data file right next to your video under the same name (`MyStream.mkv` → `MyStream.json`). Open the video in the editor (**Open video**) and the data file is picked up automatically — markers and heatmaps are **100% in sync**, because timestamps come straight from the OBS recording clock (recording pauses excluded).

**Scenario 2 — Streaming without a local recording.** When you only stream, there is no video on your disk yet, so the data file is saved to `Documents/stream-tracker/` (Windows: `Documents`; Linux: `~/Documents`) and named after the stream start time (`20261209-141530.json`). After the stream, download the VOD from your platform and pair it manually:

- Rename the downloaded video to match the data file name (`20261209-141530.mp4`) and keep both files in the same folder — or rename the data file to match the video and place it next to the video.
- Open the video in the editor — the data file is loaded automatically. Alternatively, load the data file directly with **Open JSON**; the video is then looked up by name next to the data file, and if it is not found, only the timeline is opened.

> [!WARNING]
> **Scenario 2 is less accurate.** VODs downloaded from streaming platforms may have slightly different timecodes (transcoding, trimming, start offset), so markers can drift out of sync with the picture. For exact sync and automatic data-file pickup, prefer local recording in OBS — the video and the data file then always match.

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
- **License:** Distributed under the [Stream Tracker Noncommercial License 1.0](LICENSE). Anyone may copy, fork, and modify the repository for personal, educational, research, and non-profit use. Commercial use of the code is prohibited, and the code must never become part of a paid or commercial product in original or modified form, unless the creator grants an explicit written commercial license. Third-party modules remain under their respective licenses.
- **Contributions:** The repository is public, but contributions are accepted only from approved contributors — post a request with your reason on the [Issues](https://github.com/diviatrix/stream-tracker/issues) board. Contributors do not become owners of the repository or the product. The creator keeps this repository and the product free: any paid features would ship only as plugins or modules in separate repositories (contributors may monetize their own modules), and features that require paid third-party accounts are always optional integrations. The creator accepts donations and may share them with contributors depending on their impact, but is never obligated to.

