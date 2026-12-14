# JSON schemas (source of truth)

All files are UTF-8 JSON without comments. The code must match this document;
a mismatch is a bug fixed either in the code or in the schema (with a version
increment).

## Versioning

- Every file has an integer `version` field starting from 1.
- **A compatible change** (a new optional field) does not change the version;
  old readers ignore unknown fields (serde: default fields, not
  `deny_unknown_fields`).
- **An incompatible change** increments `version` and adds migration code for
  old files on read. Old versions are always readable.
- Files are only written with the current version.
- **Before the first public release no migrations are made** (project
  decision): there has been no release yet, the format changes freely, old dev
  files can be recreated.

## Time

- Timecodes (`t`, `in`, `out`) are **seconds with a fraction (float64) from
  the start of active recording time** (recording pauses excluded). For a
  stream without recording — from the stream start.
- Absolute moments are RFC 3339 with a timezone (`2025-06-11T20:30:00Z`).
- Displayed as `HH:MM:SS.mmm`; input accepts `MM:SS`, `HH:MM:SS`, `SS` too.

---

## Terminology

| Term | Meaning |
|---|---|
| **Media** | a library unit (the class): an imported source (video/audio/image) with its working file and linked data (tracking/transcript/highlights). Analysis (dynamics, transcribe) runs here, on the library data entity |
| **Clip** | an editing unit: an instance of media with an `in`/`out` window (or a text). Lives on the timeline (move/trim/crop) and in the quick-export queue (cut segments) - one meaning, two places |
| **Video** | an export result (a file): the project export renders the timeline into a video, the quick export renders clips into a batch of videos |
| **Tools** | crop / trim / razor split / split video-audio and the rest are timeline operations on clips, not entities |
| **Import record** | the `project.json` entry registering a media or data unit; `parent` links a data unit to its media |

## 1. Configuration — `config.json`

**Location:** the OS config directory (`dirs::config_dir()/leet-video/config.json`):
Linux — `~/.config/leet-video/config.json`,
Windows — `%APPDATA%\leet-video\config.json`.

```json
{
  "version": 1,
  "obs": {
    "host": "localhost",
    "port": 4455,
    "password": ""
  },
  "flags": [
    { "id": "mark",      "name": "Mark",      "emoji": "🚩", "hotkey": "Ctrl+Alt+1" },
    { "id": "highlight", "name": "Highlight", "emoji": "⭐", "hotkey": "Ctrl+Alt+2" },
    { "id": "funny",     "name": "Funny",     "emoji": "😂", "hotkey": "Ctrl+Alt+3" },
    { "id": "fail",      "name": "Fail",      "emoji": "💀", "hotkey": "Ctrl+Alt+4" }
  ],
  "export": {
    "dir": "",
    "codec": "h264",
    "quality": 100,
    "container": "mp4",
    "fast_copy": false,
    "subtitles": { "enabled": false, "size": 5, "position": "bottom" },
    "watermark": {
      "enabled": false,
      "image": "",
      "x": 0.8,
      "y": 0.8,
      "scale": 0.15,
      "opacity": 0.8
    }
  },
  "apm": {
    "keyboard": true,
    "mouse": true,
    "excluded_apps": ["Telegram", "Discord"],
    "key_profile": "fps",
    "keys": ["KeyW", "KeyA", "KeyS", "KeyD", "ControlLeft", "ControlRight",
             "ShiftLeft", "ShiftRight", "Space", "Tab", "KeyE", "KeyF"]
  },
  "mic": {
    "enabled": false,
    "device_id": ""
  },
  "dynamic": {
    "auto": true,
    "mode": "keyframes",
    "stride": 5,
    "matrix_size": 128
  },
  "deps": {
    "ffmpeg_prompt": true
  },
  "ui": {
    "language": "en"
  },
  "window": {
    "close_behavior": "hide_to_tray"
  },
  "timeline": {
    "style": "bars",
    "audio_source": "microphone",
    "opacity": 100,
    "color_flags": "#ef4444",
    "color_apm": "#38bdf8",
    "color_mic": "#fb923c",
    "color_dyn": "#a78bfa"
  },
  "chat": {
    "enabled": false,
    "platform": "twitch",
    "channel": "",
    "x": 0.02,
    "y": 0.05,
    "w": 0.22,
    "h": 0.5,
    "opacity": 1.0
  },
  "ai": {
    "provider": "none",
    "base_url": "",
    "api_key": "",
    "model": "",
    "transcribe_model": ""
  },
  "update": {
    "channel": "release"
  }
}
```

| Field | Type | Description |
|---|---|---|
| `version` | int | current: **1** |
| `obs.host` / `obs.port` | string / int | obs-websocket v5 connection |
| `obs.password` | string | websocket password (may be empty) |
| `flags[]` | array | flag definitions (see below) |
| `export.dir` | string | clip export directory; empty = `<video dir>/clips` |
| `export.codec` | string | `h264` \| `h265` |
| `export.quality` | int | re-encode quality, 0..=100: 0 — 1000 kbps, 100 — source bitrate (see "Render") |
| `export.container` | string | `mp4` \| `mkv` |
| `export.fast_copy` | bool | stream copy (fast, but boundaries snap to keyframes) |
| `export.subtitles.enabled` | bool | burn transcript subtitles into the rendered clips |
| `export.subtitles.size` | int | caption height as % of frame height (2..=20, default 5) |
| `export.subtitles.position` | string | `bottom` or `top` (default `bottom`) |
| `export.watermark` | object | watermark overlay for rendered clips: `enabled`, `image` (path), `x`/`y` (top-left corner as a fraction of the frame, 0..=1), `scale` (width as a fraction of the frame, 0..=1), `opacity` (0..=1). Rendered under burned subtitles; incompatible with `fast_copy` |
| `apm` | object | APM recording settings (see below); added as a compatible field, old files get the default |
| `mic` | object | microphone activity recording settings (see below); added as a compatible field, old files get the default |
| `dynamic` | object | "Video Dynamic" processing settings (see section 5); added as a compatible field, old files get the default |
| `deps` | object | dependency handling; `deps.ffmpeg_prompt` (bool) — ask at startup to download FFmpeg when it is missing (default `true`; set to `false` when the user declines) |
| `ui.language` | string | interface language: `en` (default) \| `ru` |
| `window.close_behavior` | string | what the window close button does: `hide_to_tray` (default; the tracker keeps running in the background) \| `close` (quit the app) |
| `ai.provider` | string | AI inference backend: `none` (default) — AI off \| `openai` — OpenAI \| `claude` — Anthropic Claude \| `openrouter` — OpenRouter \| `ollama` — local Ollama \| `custom` — any OpenAI-compatible server |
| `ai.base_url` | string | API base URL: editable for `ollama` (default `http://localhost:11434`) and `custom` (required); fixed for `openai` (`https://api.openai.com/v1`), `claude` (`https://api.anthropic.com/v1`), `openrouter` (`https://openrouter.ai/api/v1`) |
| `ai.api_key` | string | API key (`openai`, `claude`, `openrouter`, `custom`); stored locally only, never logged |
| `ai.model` | string | chat/vision model name |
| `ai.transcribe_model` | string | audio transcription model name (`openai`, `custom` only; other providers have no transcription endpoint) |
| `stt.engine` | string | speech recognition engine: `none` (default) \| `local` — on-device (whisper.cpp / sherpa-onnx) \| `ai` — the AI backend |
| `stt.model` | string | local model catalog id (see section 4 → "Local speech models") |
| `stt.language` | string | default transcription language code or `auto` (default) |
| `stt.pause_secs` | float | pause in seconds that divides speech phrases (default **1.2**) |
| `data.dir` | string | session data directory; empty (default) = `<Documents>/leet-video` |
| `data.same_as_records` | bool | keep session JSON next to recordings (default `true`); stream sessions always use `data.dir` |
| `timeline.style` | string | heatmap drawing style: `bars` (default) \| `curve` \| `filled` |
| `timeline.audio_source` | string | audio heatmap lane source: `microphone` (default — the recorded mic samples) \| `video` — the video file audio, analyzed into `track-cache/<import id>.loudness.json` (section 7) |
| `timeline.opacity` | int | heatmap opacity, 0..=100 (default `100`); overlapping types mix colors |
| `timeline.color_flags` | string | marker/flag color, `#rrggbb` (default `#ef4444`) |
| `timeline.color_apm` | string | APM heatmap color (default `#38bdf8`) |
| `timeline.color_mic` | string | mic heatmap color (default `#fb923c`) |
| `timeline.color_dyn` | string | Video Dynamic heatmap color (default `#a78bfa`) |
| `hotkeys` | object | global action hotkeys (added as a compatible field): `chat_overlay` (show/hide the chat overlay window; works when the overlay is enabled and configured), `stream` (start/stop stream), `record` (start/stop recording), `both` (start/stop both). Values are combos like `Ctrl+Alt+1` (same syntax as flag hotkeys); empty — unbound. Actions fire from the tracker hotkey loop while OBS is connected |
| `update.channel` | string | update channel: `release` (default) — stable releases only; `beta` — also pre-releases |
| `mcp.enabled` | bool | embedded MCP server on localhost (default `true`) |
| `mcp.port` | number | MCP server port (default `3210`); endpoint: `http://127.0.0.1:<port>/mcp`; changes apply on next app start |

### Flag

| Field | Type | Description |
|---|---|---|
| `id` | string | stable identifier (`[a-z0-9_-]+`), **referenced by markers** |
| `name` | string | display name (can be renamed without breaking old data) |
| `emoji` | string | emoji label for the timeline |
| `hotkey` | string | combination like `Ctrl+Alt+1`; empty = no hotkey |

The combination is stored in the canonical format `Ctrl+Alt+1`; for the system
handler (XDG GlobalShortcuts portal) it is converted to an XDG Shortcuts Spec
trigger (`<Control><Alt>1`) inside `st-hotkeys` — see behavior.md → "Hotkeys".

A hotkey is modifiers `Ctrl`, `Alt`, `Shift`, `Super` plus one key
(letter/digit/function key). Case does not matter. The syntax is parsed by
`st-hotkeys::parse_combo`.

### Flag set file

A flag set is a JSON file holding a collection of flags (Settings → Flags →
Import/Export), so sets can be shared and moved between machines. Every entry
has the shape of the `Flag` table above; the file wraps the array with
`version`:

```json
{
  "version": 1,
  "flags": [
    { "id": "mark", "name": "Mark", "emoji": "🚩", "hotkey": "Ctrl+Alt+1" }
  ]
}
```

| Field | Type | Description |
|---|---|---|
| `version` | int | current: **1** |
| `flags[]` | array | flag definitions (same as `config.json` → `flags[]`) |

A file is rejected unless every `id` is unique and matches `[a-z0-9_-]+` and
non-empty `hotkey` values are unique (case-insensitive).

The default flag set ships bundled with the app
(`crates/st-core/default-flags.json`); it is written into `config.json` only
when the config is created, existing configs are never rewritten:

| `id` | `name` | `emoji` | `hotkey` |
|---|---|---|---|
| `mark` | Mark | 🚩 | `Ctrl+Alt+1` |
| `highlight` | Highlight | ⭐ | `Ctrl+Alt+2` |
| `funny` | Funny | 😂 | `Ctrl+Alt+3` |
| `fail` | Fail | 💀 | `Ctrl+Alt+4` |

### APM

Action recording (actions per minute): user actions are written into the same
tracking data file (`apm[]`, see section 2).

| Field | Type | Description |
|---|---|---|
| `apm.keyboard` | bool | count key presses |
| `apm.mouse` | bool | count mouse clicks |
| `apm.excluded_apps[]` | array | window names/classes (case-insensitive substring) whose actions are not counted; defaults — `Telegram`, `Discord`, entries can be deleted |
| `apm.key_profile` | string | `custom` \| `fps` \| `moba` — key set profile (see below) |
| `apm.keys[]` | array | tracked keys — DOM `KeyboardEvent.code` values (`KeyW`, `ShiftLeft`, `Space`, `Numpad7`, …) |

Profiles are ready-made key sets; `custom` is the set marked by the user on the
on-screen keyboard (Settings → Input → "Keys"). Switching a profile overwrites
`keys`; any manual key edit switches the profile to `custom`.

| Profile | Keys (`keys`) |
|---|---|
| `fps` | `KeyW KeyA KeyS KeyD ControlLeft ControlRight ShiftLeft ShiftRight Space Tab KeyE KeyF Digit1..Digit6` |
| `moba` | `KeyQ KeyW KeyE KeyR KeyT KeyA KeyS KeyF KeyG AltLeft AltRight ControlLeft ControlRight Space Tab Digit1..Digit6` |
| `custom` | any user set |

Semantics:

- `keys` applies **only to the keyboard**; mouse clicks are always counted in
  full (left/right/middle buttons), the wheel is not counted — there is no
  per-button list.
- Defaults: `keyboard: true`, `mouse: true`, `key_profile: "fps"`, `keys` = the
  `fps` set.
- Actions are only counted during an active session (recording/stream); during
  a recording pause nothing is written.
- If both toggles are off, input capture does not start at all; a disabled
  device is not polled.

### Microphone

Microphone activity recording: per-second audio level samples are written into
the same tracking data file (`mic[]`, see section 2).

| Field | Type | Description |
|---|---|---|
| `mic.enabled` | bool | record microphone activity; when **off the microphone is not opened at all** |
| `mic.device_id` | string | id of the microphone from the system device list (PulseAudio/PipeWire source name on Linux, WASAPI device id on Windows); empty = system default input |

The device list is requested from the backend (`audio_devices`): each
entry is `{ "id": "…", "name": "…" }` (`id` — for the config, `name` — for
display). Defaults: `enabled: false`, `device_id: ""`.

### Video Dynamic

Settings of the visual dynamics analysis (see section 5).

| Field | Type | Description |
|---|---|---|
| `dynamic.auto` | bool | start processing automatically right when a video is opened; default `true` |
| `dynamic.mode` | string | which frames take part in the analysis: `keyframes` (fast and coarse) \| `every_nth` (every Nth frame; default) |
| `dynamic.stride` | int | frame step for `mode: every_nth`, 1..=600 (1 = every frame); default `12` |
| `dynamic.matrix_size` | int | long side of the grayscale matrix compared between frames, 8..=128 (the short side follows the video aspect); default `16` |

### Chat

Settings of the live chat overlay window (behavior.md → Chat overlay). All
fields are serde-defaulted — old configs without a `chat` block load unchanged.

| Field | Type | Description |
|---|---|---|
| `chat.enabled` | bool | show the overlay automatically when a stream starts; default `false` |
| `chat.platform` | string | `twitch` (anonymous IRC) \| `youtube` (live chat polling); default `twitch` |
| `chat.channel` | string | Twitch channel name (no `#`) or a YouTube live video URL/id; empty = overlay shows a hint instead of messages |
| `chat.x` / `chat.y` | float | top-left of the overlay window as a fraction of the screen (0..=1); defaults `0.02` / `0.05` |
| `chat.w` / `chat.h` | float | window size as a fraction of the screen (0..=1); defaults `0.22` / `0.5` |
| `chat.opacity` | float | background opacity of the chat panel (0..=1); default `1.0` |

### Dependencies

| Field | Type | Description |
|---|---|---|
| `deps.ffmpeg_prompt` | bool | ask at startup to download FFmpeg when it is not installed; default `true`, set to `false` when the user declines (downloading stays available in Settings) |

---

## Project

The project is the root of everything; a video is not the anchor - it is an
import and part of the project. All data processes follow ONE pipeline and
one reference tree (behavior.md → Data pipeline):

```
Project (root manifest: project.json)
  -> Import        source stage: immutable originals, referenced by origin,
                   never modified (media bytes are huge - referenced, not
                   copied; an explicit copy-to-project action snapshots them
                   into sources/)
    -> Copy        project data stage: the import data file data/<id>.json -
                   the only place source data changes (corrected flags/texts,
                   analysis state)
      -> Timeline  entity stage: timeline.json - tracks, clips, trims,
                   subtitle batches, links (new entities and further edits)
```

Every entity knows its parent and stage: timeline entities reference
imports, imports belong to the project. The pipeline is generic - video,
tracking/analysis JSON, transcribe and AI highlights all enter the same way.

The model is class/instance (OOP). The **library import is the class**: its
working file holds the metadata, the data copy and the analysis results -
dynamics analysis and transcribe are run here, on the data entity in the
library, once per class. A **clip on the timeline is an instance** of that
class: it holds everything needed for the timeline - visualization state,
trims, crop and other timeline work. Class-level analysis is shared by all
instances of the media.

### `project.json`

```json
{
  "version": 1,
  "name": "My stream",
  "imports": [
    {
      "id": "e6f7a8b9-c0d1-4e2f-b034-5c6d7e8f90a1",
      "kind": "video",
      "origin": "/home/user/Videos/stream.mkv",
      "snapshot": null,
      "data": "data/e6f7a8b9-c0d1-4e2f-b034-5c6d7e8f90a1.json",
      "parent": null
    },
    {
      "id": "f7a8b9c0-d1e2-4f3a-c456-7d8e9f0a1b2c",
      "kind": "tracking",
      "origin": "/home/user/Documents/leet-video/20261210-203000.json",
      "snapshot": null,
      "data": "data/f7a8b9c0-d1e2-4f3a-c456-7d8e9f0a1b2c.json",
      "parent": "e6f7a8b9-c0d1-4e2f-b034-5c6d7e8f90a1"
    }
  ]
}
```

| Field | Type | Description |
|---|---|---|
| `version` | int | current: **1** |
| `name` | string | project display name |
| `imports[]` | array | import records (the source stage) |
| `imports[].id` | uuid | stable id (backend-assigned) |
| `imports[].kind` | string | `video`, `audio`, `image`, `tracking`, `transcript` or `highlights` |
| `imports[].origin` | string | required, non-empty: path of the external original, the recorded source location (history); never modified and always kept, including after an explicit copy-to-project |
| `imports[].snapshot` | string \| null | optional: `sources/<id>.<ext>` after an explicit copy-to-project; `null`/absent = the media is used by reference from `origin`. When set, it must be a safe relative path inside `sources/` - no absolute paths, no `..` |
| `imports[].data` | string | the import data file `data/<id>.json` (the copy stage) |
| `imports[].parent` | uuid \| null | the import this one belongs to: tracking/transcript/highlights of a video, or derived media (audio extracted from a video clip) |

Rules: `origin` is required and always kept (the recorded source location -
history); `snapshot` is optional - `null`/absent means the media is used by
reference from `origin`, non-null means it was copied into the project
`sources/` folder. `origin` and `snapshot` are NOT exclusive: both set is the
valid state after an explicit copy-to-project. A set `snapshot` must be a safe
relative path inside `sources/` (no absolute paths, no `..`); an empty
`origin` is invalid.

JSON sources (tracking, transcribe, AI highlights) are copied into their
data file once at import - the original stays untouched and the copy is what
changes. Media imports (`video`, `audio`, `image`) are referenced by `origin`
(there is no byte copy by default); their data file holds the source-level
edits such as the crop.

### Import data files - `data/<id>.json`

The copy stage: the only modifiable source-derived state.

| Import kind | Data file (the working file) contents |
|---|---|
| `video`, `audio`, `image` | the media class working file (next subsection): metadata, the class-level list of actions and changes, analysis results (dynamics/heat, loudness - run here, shared by all instances) |
| `tracking` | a copy of the tracking/analysis JSON (section 2 format) |
| `transcript` | a copy of the transcribe JSON (section 4 format) |
| `highlights` | a copy of the AI highlights JSON (section 6 format) |

Timeline work (trims, crop, placement, per-clip edits) does NOT live here - it
belongs to the clip instances in `timeline.json` (section 7).

### Media working file - `data/<id>.json` (media imports)

The working file of a `video`/`audio`/`image` import (see "Import data files"
above): the media class state. It holds the probed source metadata; further
class-level changes and analysis results are added later as compatible fields.

```json
{
  "version": 1,
  "duration": 812.5,
  "has_audio": true
}
```

| Field | Type | Description |
|---|---|---|
| `version` | int | current: **1** |
| `duration` | float64 | media duration in seconds from the probe; `0` when unknown (an image) |
| `has_audio` | bool | the source has an audio stream |

### Project folder layout

| Path | Contents |
|---|---|
| `project.json` | the manifest (above) |
| `sources/` | immutable snapshots: media on an explicit copy-to-project, derived media (audio extracted from a video clip) |
| `data/<id>.json` | import data files (the copy stage) |
| `timeline.json` | section 7 (the project timeline: tracks, clips, links) |
| `clips.json` | section 3 (the Clips export queue - unchanged flow) |
| `assets/` | section 8 (library media placed into the project) |
| `track-cache/` | derived per-track analysis caches |
| `dynamics.vdyn` | section 5 (derived working file) |

---

## 2. Tracking data — `data/<id>.json` (`tracking` imports)

**Location:** the data file of a `tracking` import (see "Project" above): the
project copy of an external session JSON - a tracker session file
(`YYYYMMDD-HHMMSS.json` in `~/Documents/leet-video/`, Linux: XDG Documents;
Windows: My Documents) or another analysis result. The external original is
never modified; the copy is what the info lane edits write to.

```json
{
  "version": 2,
  "created": "2025-06-11T20:30:00Z",
  "source": {
    "kind": "recording",
    "video_file": "2025-06-11_20-30-00.mkv",
    "stream_started_at": "2025-06-11T19:58:12Z",
    "recording_started_at": "2025-06-11T20:30:00Z"
  },
  "markers": [
    {
      "id": "0b6f8f2e-6c3a-4a2b-9d0e-1f2a3b4c5d6e",
      "t": 123.456,
      "flag": "kill",
      "note": "",
      "updated": "2025-06-11T20:32:05Z"
    }
  ],
  "apm": [
    { "t": 123.0, "n": 4 },
    { "t": 124.0, "n": 11 }
  ],
  "mic": [
    { "t": 123.0, "l": 0.21 },
    { "t": 124.0, "l": 0.64 }
  ]
}
```

| Field | Type | Description |
|---|---|---|
| `version` | int | current: **2** |
| `created` | datetime | file creation moment |
| `source.kind` | string | `recording` \| `stream` |
| `source.video_file` | string \| null | video file name; null for a stream without recording and for provisional files of an ongoing recording (filled on stop, see behavior.md) |
| `source.stream_started_at` | datetime \| null | when the stream started |
| `source.recording_started_at` | datetime \| null | when the recording started (null for a stream) |
| `markers[]` | array | markers, sorted by `t` on write |
| `apm[]` | array | APM samples: action count per second; sorted by `t`, unique `t`. Added as a compatible field, old files get an empty array |
| `mic[]` | array | microphone samples: audio level per second; sorted by `t`, unique `t`. Added as a compatible field, old files get an empty array |

### Marker

| Field | Type | Description |
|---|---|---|
| `id` | uuid | never changes on edits |
| `t` | float64 | timecode, seconds from the start of active time |
| `flag` | string | **flag id** from `config.json` (not the name!) |
| `note` | string | caption, may be empty |
| `updated` | datetime | moment of the last edit |

Markers are created by the tracker (hotkey) and by the app (manually). The app
can move `t`, change `flag`/`note`, delete. A flag id may be missing from the
config (flag deleted) — such markers show as "unknown flag" and are never lost.

### APM sample

| Field | Type | Description |
|---|---|---|
| `t` | float64 | start of the second, seconds from the start of active time (like markers) |
| `n` | int | number of actions (key presses + clicks) within `[t, t+1)` |

The tracker writes closed seconds only: the `n` value is final and never
changes afterwards. Writes are atomic with re-reading the file (markers and
samples of other sessions are never lost).

### Microphone sample

| Field | Type | Description |
|---|---|---|
| `t` | float64 | start of the second, seconds from the start of active time (like markers) |
| `l` | float64 | peak audio level within `[t, t+1)`, 0.0..=1.0 (full scale); silence — `0` |

The level is the peak amplitude of the second (the louder — the higher the
peaks on the timeline heatmap). The tracker writes closed seconds only, the
value is final. Writes are atomic with re-reading (markers and samples of
other sessions are never lost).

---

## 3. Clip queue — `clips.json`

**Location:** the project folder, next to the timeline.

```json
{
  "version": 2,
  "clips": [
    {
      "id": "b2c1d4e5-1111-4222-8333-444455556666",
      "name": "kill_moment",
      "in": 120.0,
      "out": 127.5,
      "crop": { "x": 100, "y": 0, "w": 720, "h": 1280 },
      "flag": "kill",
      "audio": {
        "volume": 1.0,
        "mute": false,
        "replace": null,
        "duck": { "level": 0.2, "window": 3.0 }
      },
      "enabled": true
    }
  ]
}
```

| Field | Type | Description |
|---|---|---|
| `version` | int | current: **2** |
| `clips[].id` | uuid | stable id |
| `clips[].name` | string | clip name → output file name |
| `clips[].in` / `clips[].out` | float64 | boundaries, seconds; `out > in` |
| `clips[].crop` | object \| null | crop rectangle `{x, y, w, h}` in source pixels (u32); null = full frame |
| `clips[].flag` | string \| null | optional flag reference (for filters/naming) |
| `clips[].audio` | object | optional per-clip audio edit (missing = untouched audio): `volume` (gain 0..=2, default 1.0), `mute` (bool), `replace` (path to a media file whose audio replaces the clip audio from the clip start; the timeline markers inside the clip become the ducking events), `duck` (object \| null) with `level` (gain outside event windows 0..=1) and `window` (seconds kept at full volume around each marker) |
| `clips[].enabled` | bool | false = skip on render |

### Render

- Output: `export.dir` or `<video dir>/clips`.
- Name: `<stem>_<name>.<container>`, on collision the suffix `_2`, `_3`, …
- Precise mode (default): re-encode (`-ss`/`-to` before `-i`, `crop=` in
  `-vf`), frame-accurate ≪ 0.1 s.
- **Re-encode quality**: bitrate from **1000 kbps** (`quality: 0`) up to the
  **source bitrate** (`quality: 100`):
  `bitrate_kbps = 1000 + (source − 1000) × quality / 100`.
  The source bitrate is detected with `ffprobe` (video stream, then container);
  if it cannot be detected — the upper bound is 12 Mbps. Passed to ffmpeg as
  `-b:v`/`-maxrate` (buffer — double the bitrate).
- `fast_copy`: `-c copy`, boundaries snap to the nearest keyframe.
- `subtitles.enabled`: speech phrases from the transcribe data file (section 4) are burned
  into the rendered clips as captions (ffmpeg `ass` filter). Per clip the
  phrase times are shifted to the clip start and clamped to the clip; only
  phrases overlapping the clip are rendered. Style: Arial, white with a black
  outline, `subtitles.size`% of the frame height, `subtitles.position`
  top/bottom with a 3% margin. Not compatible with `fast_copy` (re-encode is
  required); clips without a transcript render without captions.
- **Track layers** (section 7): unmuted audio tracks are mixed into the
  rendered audio (`amix`, every layer aligned at the timeline start); unmuted
  video tracks are overlaid in list z-order — a `tracks[].crop` selects a
  source region placed at the same x/y over the base video, without a crop
  the layer covers the full frame. Applies to the clip queue and the
  whole-video export alike. `fast_copy` cannot compose layers (re-encode is
  required).
- **Whole-video export**: the full timeline renders into
  `<stem>_full.<container>` with the same compositing, subtitles and quality
  settings; the duration is detected with `ffprobe`.
- **Portable project** (`<stem>-project.tar.gz`): the video file, the layer
  media files and the project data (`project.json`, `timeline.json`,
  `clips.json`, `transcript.json`, `highlights.json`, `tracks.json` with media
  references rewritten to archive-relative names). Derived caches
  (`dynamics.vdyn`, `track-cache/`) are not archived. Import extracts the
  layout (video + the project folder + media) into a chosen folder and opens the
  video.

---

## Atomic writes

All JSON files are written atomically: write to a temporary file next to the
target (`<name>.tmp-<pid>`) followed by `rename`. A reader never sees a
half-written file. This covers both the tracker appending markers and the
editor saving.

Merge on save from the editor (see behavior.md → "Edit conflicts"): markers —
by `id` (the editor is authoritative for edits/deletions); **APM and
microphone — by `t`, the disk value (written by the tracker) replaces the
editor's stale copy**, samples missing from disk are kept.

---

## 4. Transcript — `data/<id>.json` (`transcript` imports)

Speech recognition result for a session (see behavior.md → "Text Timeline").
Produced by the Transcribe job from the session video — via the local engines
(whisper.cpp / sherpa-onnx) or the AI inference backend; consumed by the
transcript panel in the editor. Segment sources: `segments[]` from the recognition engine,
one recognition request per speech phrase (phrases detected by loudness before
recognition; pauses divide phrases, see `stt.pause_secs`), with phrase offsets applied.

```json
{
  "version": 2,
  "lang": "en",
  "transcribed_secs": 1200.0,
  "finished": false,
  "segments": [
    { "start": 12.34, "end": 15.67, "text": "ready up boys" },
    { "start": 16.02, "end": 18.9, "text": "one hp one hp" }
  ]
}
```

| Field | Type | Description |
|---|---|---|
| `version` | int | current: **2** |
| `lang` | string | language code (may be empty) |
| `transcribed_secs` | float | seconds of source audio processed so far (chunk boundary or full duration; optional, default 0 — resume point) |
| `finished` | bool | `true` after a complete run; optional, default `false` (partial: offers Start/Proceed) |
| `segments[]` | array | speech segments sorted by `start` |
| `segments[].start` / `segments[].end` | float | seconds from session start, `end > start` |
| `segments[].text` | string | transcribed text (trimmed, non-empty) |

---

## 5. Video Dynamic working file — `dynamics.vdyn`

Visual dynamics analysis of the video (see behavior.md → "Video Dynamic").
Derived data cache — safe to delete, the file is rebuilt by reprocessing.

**Location:** the project folder next to the video file
(`dynamics.vdyn`). Not written atomically (a partially written file
fails the size check on read and is rebuilt).

**Contents:** keyframes only — grayscale matrices (wide side 8..=128 px,
aspect kept, the short side clamped to ≥ 8) plus their timestamps. No audio,
no colors, no full frames.

**Binary layout** (little-endian):

| Offset | Size | Field |
|---|---|---|
| 0 | 4 | magic `STVD` |
| 4 | 4 | `version` u32 = **1** |
| 8 | 8 | source video size, bytes (u64) — cache validity |
| 16 | 8 | source video mtime, unix seconds (i64) — cache validity |
| 24 | 2 | matrix width (u16) |
| 26 | 2 | matrix height (u16) |
| 28 | 4 | frame count (u32) |
| 32 | `count × (8 + w·h)` | entries: `t` f64 — keyframe timestamp in seconds from the video start; `pixels` — `w·h` bytes grayscale, row-major |

Entries are sorted by `t`. The cache is valid when magic/version match and
the recorded source size and mtime equal the current video file; otherwise
the file is reprocessed.

### Derived dynamic samples — `dynamic[]`

Not stored — computed from the working file on demand, per **keyframe
interval**:

| Field | Type | Description |
|---|---|---|
| `t` | float64 | interval start — timestamp of keyframe `i`, seconds |
| `d` | float64 | dynamics of the interval `[t_i, t_{i+1})`, 0.0..=1.0 |

`d` = mean absolute difference of the grayscale matrices of keyframes `i` and
`i+1`, divided by 255. Identical pictures → `0` (nothing is highlighted),
small changes → small `d`, scene cuts → large `d`. The last keyframe produces
no sample. Samples are sorted by `t`; the heatmap draws each sample over its
interval.

## 6. Highlights — `data/<id>.json` (`highlights` imports)

Result of highlight detection (behavior.md → Highlights) - an AI source. Stored
as the data file of a `highlights` import (see "Project"), fully rewritten on
every generation; the original result is never modified.

```json
{
  "version": 2,
  "generated_at": "2026-08-18T12:00:00Z",
  "ai_used": true,
  "items": [
    {
      "start": 12.5,
      "end": 36.5,
      "score": 0.82,
      "reason": "fast camera motion, dark scene",
      "sources": ["dynamics", "apm", "ai"]
    }
  ]
}
```

| Field | Type | Description |
| --- | --- | --- |
| `version` | int | Schema version (current: 2). |
| `generated_at` | ISO 8601 | Generation timestamp. |
| `ai_used` | bool | `true` when at least one item was scored by the AI vision pass; `false` — signal ranking only. |
| `items[]` | array | Highlight items sorted by `start` ascending. |
| `items[].start`, `items[].end` | float | Segment bounds in seconds relative to the video start. |
| `items[].score` | float | Final score, 0..=1: AI score when verified, otherwise signal score. |
| `items[].reason` | string | Short human-readable description of what is visible in the segment (AI text or generated signal summary). Only visible content — no invented events; unclear content is described in general terms. |
| `items[].sources` | string[] | Contributing signals: `dynamics`, `apm`, `speech`, `marker`, `ai`. |

## 7. Project timeline — `timeline.json`

Entity stage of the pipeline (behavior.md → Timeline): tracks, clips and
links - the entities the user creates and their edits. Clips reference
imports by id (`clip.import`), never paths. An empty project has no tracks at
all; importing a video creates the first video track with the video clip on
it. A clip whose import has data files gets a linked **info track** that
follows every change of the clip. Version 2 is a new format; files of other
versions are rejected - no migrations.

```json
{
  "version": 2,
  "tracks": [
    {
      "id": "0b0f4a6e-8c4c-4f2a-9d5e-1f6a7b8c9d0e",
      "kind": "info",
      "name": "stream.mkv data",
      "bound": "b3c4d5e6-f7a8-4b9c-8d0e-1f2a3b4c5d6e"
    },
    {
      "id": "a1b2c3d4-e5f6-4a7b-8c9d-0e1f2a3b4c5d",
      "kind": "video",
      "name": "Video 1",
      "muted": false,
      "clips": [
        {
          "id": "b3c4d5e6-f7a8-4b9c-8d0e-1f2a3b4c5d6e",
          "kind": "video",
          "import": "e6f7a8b9-c0d1-4e2f-b034-5c6d7e8f90a1",
          "start": 0.0,
          "end": 812.5,
          "in": 0.0,
          "out": 812.5,
          "volume": 1.0
        },
        {
          "id": "c4d5e6f7-a8b9-4c0d-9e1f-2a3b4c5d6e7f",
          "kind": "text",
          "text": "subscribe!",
          "start": 12.5,
          "end": 17.5,
          "x": 0.05,
          "y": 0.05,
          "w": 0.3,
          "opacity": 1.0,
          "size": 0.08,
          "color": "#ffffff",
          "generated_from": "f7a8b9c0-d1e2-4f3a-c456-7d8e9f0a1b2c"
        }
      ]
    },
    {
      "id": "d5e6f7a8-b9c0-4d1e-af23-4b5c6d7e8f90",
      "kind": "audio",
      "name": "Music",
      "muted": false,
      "clips": [
        {
          "id": "e6f7a8b9-c0d1-4e2f-b034-5c6d7e8f90a2",
          "kind": "audio",
          "import": "0a1b2c3d-4e5f-6a7b-8c9d-0e1f2a3b4c5d",
          "start": 0.0,
          "end": 180.0,
          "in": 30.0,
          "out": 210.0,
          "volume": 0.8
        }
      ]
    }
  ]
}
```

Track kinds:

| Kind | Contents | Notes |
| --- | --- | --- |
| `video` | `video` clips, `text` clips (subtitles over the video, their own lanes), `image` clips | the layer order for the export is the track order, top = front; a video clip may contain audio (`volume`); splitting video and audio (context menu) keeps the video clip (`volume: 0`) and creates an audio track below with an audio clip of the derived audio import |
| `audio` | `audio` clips (including derived imports) | mixed into the preview and the export |
| `info` | nothing (no `clips`) | flags, heat, highlights and transcribe texts from the data files of the clip's import and its child imports, visualized through the clip time mapping; follows every move/trim of the bound clip; auto-managed, not deletable |

Clip editing (behavior.md → Timeline): every clip is movable (body drag),
trimmable (edge drag) and croppable (the crop is a per-instance property of
the clip). Razor split at the playhead yields two clips with matching `in`. Time
mapping: `[start, end]` on the timeline plays `[in, out]` of the source with
`out - in = end - start`.

| Field | Type | Description |
| --- | --- | --- |
| `version` | int | current: **2** (files of other versions are rejected) |
| `tracks[]` | array | ordered tracks; for `video` tracks the order is the layer order (top = front) |
| `tracks[].id` | uuid | stable id (assigned by the backend) |
| `tracks[].kind` | string | `video`, `audio` or `info` |
| `tracks[].name` | string | display name on the timeline lane and in the panel |
| `tracks[].muted` | bool | muted `video`/`audio` tracks are excluded from the export |
| `tracks[].bound` | uuid | `info` only: the id of the clip this track follows |
| `tracks[].clips[]` | array | clips on the track (`video`/`audio` tracks only) |
| `tracks[].clips[].id` | uuid | stable id (assigned by the backend) |
| `tracks[].clips[].kind` | string | `video`, `audio`, `text` or `image` |
| `tracks[].clips[].import` | uuid | the imported source the clip plays (`video`/`audio`/`image`); `text` clips have no import |
| `tracks[].clips[].text` | string | `text` clips: content (a subtitle or a label) |
| `tracks[].clips[].name` | string \| null | display name; media clips default to the media source basename; absent = derive from the media |
| `tracks[].clips[].start` | float | timeline position of the clip start, seconds |
| `tracks[].clips[].end` | float | timeline position of the clip end, seconds |
| `tracks[].clips[].in` | float \| null | source window start, seconds; media clips keep `out - in = end - start`; `null` for `text` |
| `tracks[].clips[].out` | float \| null | source window end, seconds; `null` for `text` |
| `tracks[].clips[].x` | float | `text`/`image`: top-left as a frame fraction 0..=1 |
| `tracks[].clips[].y` | float | `text`/`image`: top-left as a frame fraction 0..=1 |
| `tracks[].clips[].w` | float | `text`/`image`: width as a frame fraction |
| `tracks[].clips[].opacity` | float | `text`/`image`: 0..=1 |
| `tracks[].clips[].size` | float | `text`: text height as a frame fraction |
| `tracks[].clips[].color` | string | `text`: `#rrggbb` |
| `tracks[].clips[].volume` | float | `video`/`audio`: 0..=2; `0` mutes the clip's own audio (after a video/audio split) |
| `tracks[].clips[].mute` | bool | `video`/`audio`: mute the clip's own audio without touching `volume`; default `false` |
| `tracks[].clips[].crop` | object \| null | `video`/`image`: per-instance source region `{x, y, w, h}` (`w`/`h` positive) placed at the clip `x`/`y` over the frame; `null` = full frame |
| `tracks[].clips[].generated_from` | uuid \| null | provenance: the import the clip was generated from (subtitle clips from a `transcript` import); `null` for manual clips |

The project export renders the timeline into one video (`project_render`):
video/image clips composited top-down per track order (top = front) with
per-instance `crop`, text clips burned over their windows, audio mixed from
audio clips and video clip audio (`volume`/`mute`) over the clip source
windows; muted and `info` tracks are excluded, gaps render black.

### Track analysis caches — `track-cache/`

Per-track analysis results (behavior.md → Tracks). Derived data — safe to
delete. The file name is the `tracks[].id` plus an extension:

- video tracks — `<id>.vdyn`, the Video Dynamic working file format (section 5);
- audio tracks — `<id>.loudness.json`:

```json
{
  "version": 1,
  "source_size": 7340032,
  "source_mtime": 1755432000,
  "samples": [{ "t": 0.0, "l": 0.31 }]
}
```

| Field | Type | Description |
| --- | --- | --- |
| `version` | int | current: **1** |
| `source_size` / `source_mtime` | int | media file size and mtime at analysis time — the staleness check |
| `samples[]` | array | `t` — second, `l` — RMS level 0..=1, one sample per second |

### Local speech models

Downloaded models live in `models/` inside the tracker dir
(`<Documents>/leet-video/models`). Layout depends on the engine family of
the catalog entry:

| Family | Engine | Layout |
| --- | --- | --- |
| `whisper` | whisper.cpp | single GGML file `models/<filename>` |
| `parakeet`, `paraformer` | sherpa-onnx | directory `models/<id>/` with ONNX graphs + `tokens.txt` |
| `qwen3` | sherpa-onnx | directory `models/<id>/` with ONNX graphs + `tokenizer/` (vocab/merges/config) |

A model counts as downloaded only when **all** files of its catalog entry are
present. Downloads go through the shared downloader (`.part` + rename,
retries); the catalog stores file names, sizes and HTTPS URLs per entry.

## 8. Assets — library and `<project>/assets/`

Imported media files (images, audio, video). No metadata
file: the folder is the library; a file kind is derived from its extension
(`image`: png/jpg/jpeg/webp/gif/bmp, `audio`: mp3/wav/flac/ogg/m4a/aac/opus,
`video`: mp4/mkv/mov/webm/avi/m4v/flv, everything else — `other`). Import
copies the source into the folder (a name collision gets the suffix `_2`,
`_3`, …).

Two folders share the format:

- the **library** — `<data dir>/assets/` (the app data dir), the global pool
  shown in the Library tab; it exists with or without an open project;
- **project assets** — `<project>/assets/`, the per-project copies referenced
  by clips (`assets/<name>`). A library asset is copied here when it is placed
  on the timeline; a file dropped onto a lane is imported here directly. The
  whole folder is included in the portable project archive as
  `<project>/assets/`.

The Library has an explicit **copy to project** action for referenced media
imports: the bytes snapshot into `sources/` and the import record gains the
in-project snapshot while `origin` stays as the recorded source location.
