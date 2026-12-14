# Behavior

Application scenarios. Every behavior change is reflected here.

## Operating modes

One application, two modes, running simultaneously:

1. **Tracker (background, tray)** — starts automatically with the app.
2. **Editor (window)** — opened by the user (tray button / launch with a file
   argument / the "Open video" button).

## Tracker

### Lifecycle

1. Load `config.json` (create with defaults if missing).
2. Start the capture subsystems: hotkeys, APM input capture and microphone
   capture run **independently of the OBS connection** and are restarted only
   on a config change (toggles, keys, device).
3. Connect to obs-websocket (`obs.host:obs.port`, auth by password). On
   connection loss — reconnect with backoff (1s → 2s → … → 30s), the status is
   visible in the UI. The captures are not touched by a reconnect: they keep
   running, their events during a disconnect are dropped (there is no reliable
   video time to map them to), and when OBS is back, writing resumes
   immediately.
4. If OBS is already recording when connected — bind to the current session
   (`GetRecordStatus`).
5. Subscribe to events: `RecordStateChanged`, `RecordFileChanged`,
   `StreamStateChanged`.

### Recording session

- **Recording starts** → determine the output file stem → open/create the
  project timeline `<stem>/timeline.json` next to the video (the project
  folder `<stem>/` with `project.json` is created on the way). If the video
  file name is not known yet — a provisional `rec-<timestamp>.json` in
  `~/Documents/leet-video/`, finalized into the project on stop (see Edge
  cases). The file name comes in the `RecordStateChanged.outputPath` event.
- **Flag hotkey** → request `GetRecordStatus` → `t = outputDuration / 1000`
  (active recording time, pauses already excluded, request precision ≪ 0.1 s)
  → atomically append the marker.
- **Pause/resume** — nothing is written; timestamps are already based on active
  time.
- **Recording stops** → the session closes, the file is finalized and the app
  offers to open the finished video.
- **`RecordFileChanged`** (recording restart or remux) → a new session with a
  new stem.
- Starting again with the same file name → the file is extended (markers are
  never lost).

### Stream without recording

- **Stream starts** (and no recording is active) → create
  `YYYYMMDD-HHMMSS.json` (local start time), `source.kind = "stream"`,
  `video_file = null`.
- **Hotkey** → `t` = time from the stream start (monotonic clock).
- If a recording starts later, stream-session markers are NOT transferred; the
  recording timeline starts from zero (see decision #4 in architecture.md).

### Hotkeys

- Global (work from under a game/fullscreen). Three backends (`st-hotkeys`),
  chosen automatically (`support()`):
  - **Linux — XGrabKey (primary)**: passive X server grabs, the same mechanism
    as Guake (libkeybinder). No DE registration or dialogs: a combination from
    config.json works right after launch. On a Wayland session — through
    XWayland (KWin executes global grabs of XWayland clients), on X11 — native.
    Grabs use physical keycodes — layout (en/ru) does not matter; CapsLock /
    NumLock do not break them.
  - **Wayland without XWayland** — the system handler: XDG Desktop Portal
    `GlobalShortcuts`. Combinations are registered in the compositor,
    activations arrive as `Activated` signals. First registration shows a DE
    consent dialog (KDE/GNOME). The user can rebind the combination in the DE
    (the portal reports `ShortcutsChanged`).
  - **Windows** — keyboard polling every 20 ms (precision ≪ 0.1 s).
- One combination — one flag. Combinations come from `config.json`, the UI is
  in the app (key capture while recording a hotkey); the config stores the
  format `Ctrl+Alt+1`.
- Hotkey conflicts between flags are forbidden, the UI shows an error.
- Changing hotkeys → re-grab keys (XGrabKey) or recreate the registration
  session (the portal allows one binding per session).
- If no method is available (no D-Bus/display) — the tracker works, hotkeys
  are disabled, the status is in the UI; markers are added manually in the
  editor.
- **Dev launch from a terminal**: XGrabKey works unconditionally; the portal
  (fallback) requires the app id (resolved from the systemd unit
  `app-<desktop-id>-…` or from the .desktop file when launched from a menu).
  For debugging: `systemd-run --user --scope --unit=app-<desktop-id>-0 <binary>`
  or launch from the menu. The release bundle includes a .desktop file.

### APM (action recording)

User actions (keyboard, mouse) are written into the same timeline file
(`<stem>/timeline.json` → `apm[]`, format — schema.md → "APM sample").

- **Input capture** (`st-hotkeys::apm`) — keyboard and mouse polling every
  20 ms, only key/button press edges count (holding/repeat does not).
- **Keyboard** — only keys from the set (`config.apm.keys`, profile
  fps/moba/custom — Settings → Input → "Keys"). Key codes are DOM
  `KeyboardEvent.code`; the layout (en/ru) does not matter.
- **Mouse** — always all clicks (left/right/middle), the wheel is not counted;
  key sets and profiles do not affect the mouse.
- **Excluded applications** (`config.apm.excluded_apps`): the active window is
  polled every 500 ms and matched as a case-insensitive substring of the window
  class/title. While an excluded window is active, actions are not counted (a
  press started before switching windows is not counted either). If the active
  window cannot be determined, actions are counted (better extra data than
  missing data).
- **Privacy**: input capture only starts if at least one toggle is on; a
  disabled device is not polled at all — with both toggles off the app does not
  watch input in any way.
- **Action timestamp** = active recording time from OBS (one `GetRecordStatus`
  request per burst of actions, precision ≪ 0.1 s) or time from the stream
  start. Actions outside a recording/stream and during a pause are not written.
- **Appends**: per-second buckets ("second → action count") are written into
  the timeline with closed seconds every 5 s and at session end/change
  (atomically, with re-reading — markers and samples of other sessions are
  never lost).
- **Capture limitations**: the polling backend only sees events that went
  through the X server/Windows — under Wayland that means XWayland windows
  only (input to Wayland-native games is invisible); the keys `PrintScreen`,
  `ScrollLock`, `Pause`, `NumLock`, `Menu` have no representation in the
  polling backend — their toggles exist in the UI but presses are never counted
  on any OS.

### Microphone activity

Microphone activity (audio level) is written into the same timeline file
(`<stem>/timeline.json` → `mic[]`, format — schema.md → "Microphone sample").

- **Toggle** (`config.mic.enabled`): when **off the microphone is not opened
  at all** — the app never listens. On — the app listens to the selected
  microphone only.
- **Device** (`config.mic.device_id`): one microphone from the system device
  list (PulseAudio/PipeWire sources on Linux, WASAPI inputs on Windows; output
  monitors are not listed). Empty — the system default input. The list is in
  Settings → Audio ("Refresh list"); changing the device restarts the
  capture immediately.
- **Level**: the peak amplitude per second, 0.0..=1.0; every closed second one
  final sample is appended (same bucket/flush mechanics as APM). The louder the
  sound — the higher the peaks on the timeline heatmap.
- **Recording timestamps**: like APM — active recording time from OBS or time
  from the stream start; samples outside a session and during a recording
  pause are not written.
- **Meter**: a live level bar in Settings → Audio shows the current input
  level (works whenever the microphone is on) — convenient for choosing the
  right device.

## Editor

### Errors

Every runtime error (exception, rejected promise, failed command) is shown as
a popup with the error text and never swallowed; the application code contains
no try/catch and silent error handling.

### Timeline tracks

Track lanes have headers on the left of the timeline: name, kind, delete,
move up/down and drag-and-drop reorder. Track order is the layer order: the
top track is the top layer, the bottom track is the bottom layer, and any
track (including the primary video track) can be moved freely. The header
column top row has "add audio track" and "add video track"
buttons. New tracks are added empty — no file dialog; media is placed by
dragging files or
library assets onto the lane (an image or sound becomes an item at the drop
time, the drop seeks the playhead to it; a video dropped on a video lane
becomes that track's layer). Files dropped onto the media library
are imported into the library the same way as the import buttons.

### Project menu

The top-left **Menu** button groups project actions: open a video, open project
data, import a project archive, **Save project** (writes
`<stem>-project.tar.gz` next to the video, overwriting the previous save),
**Save project as…** (save dialog, same archive) and clear the editor. Project
data itself autosaves into the `<stem>/` folder on every change.

### Settings

Settings is a modal window with tabs: **General** (obs-websocket, window,
interface language, session data, clips export, profile import/export),
**Hotkeys** (action hotkeys and the flag editor), **Input**, **Audio**
(microphone), **Video** (chat/vision model, clip export encoding, Video
Dynamic analysis), **Timeline**, **Integration** (AI inference, speech
recognition backends, chat platform and channel), **Dependencies** and
**Help**. The **interface language** (English/Russian, default English) is set
in the General tab and applies immediately.

**Profile** (General tab) exports the whole configuration as a JSON file and
imports it back; the integration key and update channel are never written to
an exported profile and are kept from the current configuration on import.

The **Hotkeys** tab binds global combinations to actions (show/hide chat
overlay, start/stop stream, start/stop recording, start/stop both) and edits
the flags below them. Actions fire from the tracker hotkey loop while OBS is
connected; the chat overlay hotkey does nothing until the overlay is enabled
and has a channel.

The **Input** tab (tracking block titled **APM (action recording into the
timeline)**):

- **Mouse** and **Keyboard** toggles — what to count (the mouse is always
  counted in full, there is no per-button selection).
- **Excluded applications** (section title) — table with `Telegram`, `Discord`
  by default (default entries can be deleted), any entry can be removed/added.
- **Keys** (section title) — **key profile** dropdown: `fps` (WASD, Ctrl,
  Shift, Space, Tab, E, F), `moba` (QWERTASFG, Alt, Ctrl, Space, Tab), `custom`
  — the user's set; the same dropdown is inside the Keys window. Choosing a
  profile overwrites the key set; any manual key edit switches the profile to
  `custom`. **"Keys"** button — a separate window with the full 104-key
  keyboard: each key toggles its tracking. Highlighted — tracking on, not
  highlighted — off.

The **Audio** tab:

- **"Audio source"** selector — what feeds the audio heatmap lane on the
  timeline: the **microphone** (the recorded mic samples) or **video audio**
  (loudness analyzed from the media file into `<stem>/track-cache/`,
  schema.md → section 7). For video audio the tab shows the analysis status
  with an analyze button; analysis runs automatically the first time the
  source is used.
- **"Track microphone activity"** toggle — off = the microphone is never
  opened/listened.
- **Microphone** list — devices available in the system ("System default" by
  default), a button to refresh the list.
- **Level** bar — the live input level of the selected microphone.

### Help and Dependencies

Dependency management lives in **Settings → Dependencies**; help info lives in
**Settings → Help** — both are tabs of the Settings window:

- **Dependencies** — everything the app can download on demand:
  - **FFmpeg** (needed for clip export and Video Dynamic):
    - found → the resolved path is shown;
    - AppImage build → FFmpeg is already included, nothing to install;
    - **missing → the app asks at startup**: "Clip export and Video Dynamic
      depend on FFmpeg — download and install it automatically?" Yes — the app
      downloads a static build (two mirrors, retries) into its data directory;
      No — the question is not shown again (`deps.ffmpeg_prompt` in the
      config), but downloading stays available in Settings → Dependencies;
    - Debian/Ubuntu → a copyable command `sudo apt install ffmpeg`;
    - Arch-based → a copyable command `sudo pacman -S ffmpeg`.
  - **Speech models** — the local recognition catalog (see "Text Timeline"): a
    button-like toggle expanded by default, download with progress, delete and
    an "Open models folder" button for adding custom models. Model selection
    stays in Settings → AI.
- **Help** — app version, the update channel (Release/Beta, see "Updates") and
  the reminder that OBS Studio 28+ is required for tracking.

Without FFmpeg the dependency notice also appears when rendering is attempted.

### Updates

On startup the app checks GitHub Releases for a newer build of the configured
channel. When one exists, a toast at the top of the editor offers the update;
clicking it opens Settings → Help. The Help tab shows the current and the
available versions, the update channel (**Release** — stable releases only,
default; **Beta** — also pre-releases; the choice is applied immediately and is
not part of the Settings save) and the **Update** button, which
downloads and installs the matching artifact into the current installation
automatically: AppImage — replaced in place and the app restarts; Windows —
the NSIS installer runs (silent) and launches the updated app when it
finishes; deb/pacman — the package manager runs with a privileges prompt, the
app waits for it and then restarts itself on the updated version. A failed
install is reported in the dialog and the app stays open. Authentication
failures of the privileges prompt (cancelled, no authentication agent) are
reported as such and distinct from package manager errors. Nothing opens in
the browser.

### Video Dynamic

A separate **Video Dynamic** block appears when a video is opened (right
panel). It runs the visual dynamics analysis of the video:

1. **Frame sampling.** A working file `<stem>/dynamics.vdyn` is created in
   the project folder next to the video (format — schema.md → section 5):
   sampled frame timestamps and grayscale matrices (wide side 8..=128 px) —
   every Nth frame by default, or keyframes only. Frames are decoded, scaled
   and converted to grayscale in a single streaming pass with no intermediate
   files. The video itself is never modified.
2. **Matrix comparison.** Neighboring keyframe matrices are compared (mean
   absolute pixel difference, 0..=1). No visual change → 0, small change →
   small value, scene cut → large value.
3. **Dynamic heatmap.** The timeline gets a separate heatmap lane "Dynamic"
   (violet): one bar per sample interval, the more the picture changes —
   the higher the peak. Unchanged stretches stay dark.

Behavior:

- **Cache reuse**: the working file is always reused — the heatmap shows the
  saved data even when the analysis settings (or the video file) changed since
  it was computed. The block then marks the data as outdated and offers
  reprocessing; auto-processing refreshes it automatically.
- **Auto-processing** (Settings → "auto-processing"): processing starts right
  when a video is opened; the block shows a **progress bar** with the number of
  processed keyframes and a Cancel button.
- Without the toggle the block offers "Process"/"Reprocess" manually.
- The working file is a cache: it is reused while the video size and mtime
  match, otherwise it is rebuilt on the next processing run.
- Processing needs FFmpeg; on Windows a missing FFmpeg is downloaded and
  installed automatically (like clip export).
- Cancel stops the decoding immediately, the working file is not written.

### Highlights

The **Highlights** tab (right sidebar) finds the best moments of an opened
video automatically:

1. **Signal candidates** (always): sustained activity windows (±12 s) ranked
   across three channels — video dynamics from `<stem>/dynamics.vdyn`, input intensity
   (APM) from the tracker timeline and speech density/exclamation cues from the
   transcript (when it exists) — plus user markers, which always get a window.
   Candidates are spaced apart and their number scales with the video length
   (about one per 4 minutes). Offline and instant.
2. **AI verification** (when an AI backend is configured): three frames per
   candidate are sent to the configured model, which scores the visible
   motion and activity in the frames — static shots, menus, loading screens
   and quiet scenes are rejected. The reason text describes only what is
   visible on the frames; the model must not invent events that are not
   shown, and unclear content is described in general terms. Rejected
   moments are dropped from the list; when everything is rejected, the best
   three are kept. Failures degrade to signal ranking — the run never fails
   because of AI.

The result is saved to `<stem>/highlights.json` (schema.md → section 6).
Click a highlight row to seek and set In/Out; the flag button adds a marker at
the segment start. Highlight spans are drawn on the timeline over the heatmap.
The entry under the playhead is highlighted in the list.
The label above the list shows whether the ranking is AI-verified or
signal-only. Long runs show staged progress (signals / AI review) and can be
cancelled.

### Chat overlay

The chat overlay (schema.md → Chat) is a frameless, transparent,
always-on-top window that renders the Twitch or YouTube chat feed while
streaming. The platform and channel are configured in Settings →
Integration; enable, Show/Hide, size and position live in the **Overlays**
tab of the right sidebar and apply live. With `chat.enabled` the overlay
opens when OBS reports the stream start and closes when the stream stops;
the Show/Hide buttons preview it outside of streams. Transparency is the
panel background opacity, position and size are fractions of the screen and
are re-applied live on every change. Twitch chat is read
anonymously (read-only `justinfan` IRC login — no account or token); YouTube
reads the live chat of the configured video via its public live chat feed.
Connection errors appear inside the overlay and as a notice. A missing
channel shows a hint instead of messages.

### Starting a stream

Clicking **Start stream** opens the stream settings dialog first (schema.md →
Chat and the OBS connection block — nothing is invented client-side: the
destination is read from OBS via `GetStreamSettings`/`GetVideoSettings`). The
dialog shows the destination to check before going live — service, server,
whether a stream key is set (the key itself is never fetched to the UI),
canvas resolution and fps — plus the editable stream settings subset: the
OBS connection (host/port/password) and the chat overlay (enabled, platform,
channel). **Go live** saves the settings and starts the stream through OBS;
**Cancel** closes without changes. Connection or start errors appear inside
the dialog. Stopping a stream stays one click with no dialog.

### Library

The **Library** tab (right sidebar) manages the media library
(schema.md → section 8), a global asset pool that works with or without an
open project: import copies images, audio or video into the library folder,
the list shows kind, name and size with per-row delete.
Rows are draggable: dropping an asset onto a timeline lane copies it into
the project (`<stem>/assets/`) and places it — an image on a video lane
becomes an image overlay (see Overlays), audio on an audio lane a sound
effect (see Sounds), video on a video lane that track's layer. Importing the
same file again creates a copy
with a numeric suffix; nothing outside the assets folder can be deleted.

### Overlays

Overlay elements (schema.md → section 7, `tracks[].items[]`) live on video
tracks above the original video. Placing: drag an image from the Library
onto a lane (the overlay starts at the drop time, default duration 5 s),
or double-click a lane to add a text overlay at that time. The timeline
draws every item as a span on its track lane; clicking a span selects it
and the Tracks panel opens the in-place editor: text content and style
(text size and color for text overlays) plus start/end, position (x/y/width
as frame fractions) and opacity. The editor preview draws the active items
over the video at their geometry. Export composites items and video layers
bottom-up: the top track is the top layer, the bottom track is the bottom
layer (images via `overlay` with a time window, text via `drawtext`) above the
base video and under burned subtitles; overlays require a re-encode (fast
copy is rejected). Text rendering uses the default system font.

### Sounds

Sound effects (schema.md → section 7, `tracks[].items[]` with `kind: audio`)
live on audio tracks. Placing: drag an audio asset from the Library onto an
audio lane — the sound plays its file from the beginning at the drop time
and its span length equals the file duration. Clicking the span opens the
editor in the Tracks panel: start/end and volume (0..=200 %); muted tracks
exclude their sounds from the export too. The export mixes the sounds with
the track audio and clip audio edits via `atrim`/`adelay`/`volume` + `amix`;
sounds are not ducked by clip ducking (they are intentional foreground
events) and, like overlays, force a re-encode.

### Tracks

The **Tracks** tab (right sidebar) shows track properties (schema.md →
section 7). The primary track — the opened video — is identified by the
persisted `primary` id and cannot be deleted or muted; markers, heatmaps
and the transcript belong to it, and its video is the base of the render.
Track management (add, delete, reorder) lives on the timeline headers.
Extra tracks are added from audio
or video files (full-length layers starting at the timeline start); every
one can be renamed, muted, reordered and deleted. A video file dropped on
a video track becomes that track's layer and renders in the preview and the
export at the track's crop rect (or full frame). Every added track is
analyzed on its own — video tracks get video dynamics, audio tracks get a
loudness curve — and drawn as its own analysis lane under the primary lane
(see Timeline). Analysis runs automatically when a track is added and on
demand from the track row; the result is cached in `<stem>/track-cache/`
(schema.md → section 7) and marked stale when the source file changes.
Muted tracks are excluded from the export; unmuted audio tracks are mixed
into the rendered audio and unmuted video tracks are overlaid in list
z-order (a track crop selects a source region placed at the same x/y over
the base video). Per-item placement (geometry and opacity) lands together
with overlays and texts.

### Opening a project

1. The user opens a video file (dialog, `rfd`). The video starts playing;
   media errors go to the log (`[ui-error]`) and are shown in the UI.
2. The app creates or opens the project folder `<stem>/` next to the video
   (schema.md → "Project"). On first open the folder is created with
   `project.json` and legacy side-by-side files (`<stem>.json`,
   `<stem>.clips.json`, `<stem>.transcript.json`, `<stem>.highlights.json`,
   `<stem>.vdyn` from the video folder or `~/Documents/leet-video/`) are
   migrated into it; an existing project is opened as-is. Not found — an
   empty project.
3. Manual JSON open: if a timeline file is selected, the video is looked up
   by the manifest `video_file` or `source.video_file` next to it (or one
   level up); when found, the same project flow runs and legacy files
   migrate.

### Timeline

- A video track with zoom (Ctrl+wheel — zoom to cursor, wheel — scroll the
  timeline, drag with Shift/middle button — pan). Opening a video zooms the
  timeline to fit the whole duration. At the bottom of the track —
  a scrollbar of the visible window (drag the thumb — pan, click the track —
  jump to position); during playback the view follows the playhead so it never
  leaves the zoom window.
- The timeline height is adjusted by dragging the top edge and is remembered
  between launches.
- **Display toggles** above the timeline: "Flags", "APM", "Mic", "Dyn",
  "Highlights", "Transcript" and "Clips" (remembered between launches). Flags
  are only shown/hidden (data is not changed, hidden markers cannot be
  dragged); hidden Highlights and Clips spans are not draggable either.
  Highlights and Clips render as thin rounded bars at the bottom of the lane,
  over the heatmap of the same lane (subtitles get a third bar above them);
  the bars stay at the bottom of the top lane when more tracks are added. Track
  lanes fill the canvas below the ruler with alternating row backgrounds; a
  zoom slider and "fit" control sit under the scrollbar.
  APM, Mic and Dyn are heatmap sources drawn mixed in one lane pinned to the
  lower half of the timeline height: bars grow from the bottom edge of the
  timeline (the marker band and highlight spans are drawn over them) and the
  highest peak reaches the middle of the timeline; everything else scales
  against the peak — both height and brightness. Mic (orange) is the
  loudness of the selected audio source (microphone or video audio, see
  Settings → Audio), Dyn (violet) — the visual dynamics of the video (see
  "Video Dynamic"): one bar per keyframe interval; identical frames are not
  drawn. Every source scales against its highest sample at the current zoom
  level, so scrolling the timeline never rebuilds and never rescales the
  heatmap. All layers are pinned to fixed lanes and never displace each
  other: the ruler on top, the transcript text bars under it in the upper
  half of the timeline height, the analysis lanes filling the lower half up
  from the bottom edge (one lane per track: the primary lane with the mixed
  APM/mic/dyn heatmap, then one lane per extra track with its own analysis —
  dynamics for video, loudness for audio), and the marker band overlaid at
  the bottom edge; every lane height follows the timeline height.
- **Transcript text bars** (Transcript toggle): one bar per speech phrase,
  placed on top of the timeline from just under the ruler to the middle of the
  timeline height (at most 50%), so the bars never overlap the APM heatmap.
  The bar width always equals the phrase timestamps. The phrase text is drawn
  inside the bar in tightly stacked rows from the top: it wraps to further
  rows while they fit the 50% band and is cropped when they do not. On
  zoom-out the text degrades — when rows become narrower than four characters
  the bar shows just the first letter of the phrase, and when even one letter
  does not fit the bar width it stays empty; zooming in brings the text back.
- Clip boundaries **In/Out** are shown on the timeline (IN/OUT verticals), the
  range between them is highlighted. In can never be set after Out (and Out
  never before In) — a boundary that would cross the other one clamps to it.
  The In/Out buttons and the `I`/`O` keys are toggles: pressing again removes
  the point. Crop is a separate clip setting in the queue, unrelated to In/Out.
- Markers: emoji + timecode; click = seek the player to `t`; dragging a marker =
  editing `t` (saved on release); Del = delete; double click = edit
  note/flag. The lock toggle (🔒, **on by default**) freezes markers on the
  timeline: a marker cannot be dragged accidentally — clicking near it is a
  plain seek (selecting a clip start, for example). Unlock (🔓) to move or
  re-time markers; the state is remembered between launches.
- A button to add a marker manually at the current player position with a flag
  choice.
- Markers with an unknown `flag` show as a gray "?" and are never lost.
- Editor keys: `I` — In, `O` — Out, `Space` — playback.

### Clips and export

- A clip is created with the ✂ button from the In→Out range (keys `I`/`O`), or
  from a marker (±N seconds around it). Without In/Out set the ✂ button does
  nothing and asks for the points first. In/Out are clip boundaries, not a crop.
  Crop is set with the frame over the preview (in source pixels) or numeric
  fields in the queue.
- Every clip has **audio edits** (the audio row of the queue): volume
  (0–200%), mute, replacing the audio with another file (it plays from the
  clip start), and event ducking — the clip audio stays at full volume within
  N seconds around each marker and drops to the duck level between events
  (e.g. turn the music down at key moments and silence it elsewhere; the
  events are the timeline markers). Audio edits require a re-encode (fast
  copy is rejected for such clips).
- The clip queue is a list with enable/disable, rename, delete; the row under
  the playhead is highlighted. The right panel
  width (markers/queue) is adjusted by dragging its left edge and is
  remembered.
- **Watermark**: a logo/picture overlaid on every rendered clip. It is edited
  in the **Inspector** (click the watermark on the preview or the watermark
  entry in the timeline inspector): the image is chosen there and position,
  width and transparency are adjusted with sliders (values are relative
  to the frame) or directly on the preview: the watermark is always visible
  over the video (including while seeking) and can be dragged and resized
  there. Track video layers are drawn above the watermark,
  burned subtitles above everything; watermark requires a re-encode (fast
  copy is disabled while it is on).
- **"Render"** → `st-export` runs the queue through ffmpeg: frame-accurate
  boundaries (re-encode) or fast_copy (on request). Re-encode quality — from
  1000 kbps up to the source video bitrate ("encode quality" slider in
  Settings → Video; default — the source bitrate). If FFmpeg is missing, the
  app downloads and installs it automatically before rendering.
- Output file names and collision behavior — see schema.md → "Render".
- The clips save folder is configured in Settings → General (folder dialog;
  empty = next to the video in `/clips`).
- The render report contains "Open folder" with the result (on Windows the
  folder opens with the file selected).
- **Track layers** (Tracks tab): unmuted audio tracks are mixed into the
  rendered audio (`amix`, every layer aligned at the timeline start), muted
  tracks are excluded. Unmuted video tracks are overlaid in list z-order: a
  track crop (source region) is placed at the same x/y over the base video,
  without a crop the layer covers the full frame. fast_copy cannot compose
  layers (re-encode is required).
- **"Export whole video"** (queue panel) → the whole timeline is rendered
  into `<stem>_full.<container>` with the same layer compositing, subtitles
  and quality settings as the clip queue.
- **"Export project video"** (queue panel) → the project timeline (v2,
  timeline.json) is composed into one video: video/image clips are
  composited top-down per track order (top = front) with the per-clip crop
  respected (a cropped region is placed at the clip x/y at its natural size;
  a full-frame video clip covers the frame; an image clip is scaled to its
  `w` frame fraction at x/y), text clips (subtitles included) are burned over
  their windows, and audio is mixed from audio clips and video clip audio
  (`volume`/`mute`) respecting the clip source windows. Muted tracks and
  info tracks are excluded; gaps render black. The output path is chosen
  with a save dialog; the run reports progress and a report like the queue
  renders. Text clips are always burned - there is no separate transcript
  burn switch for the project export.
- **"Export project" / "Import project"**: the project packs into
  `<stem>-project.tar.gz` (the video, layer media and the project data,
  schema.md → "Portable project"); import extracts it into a chosen folder
  and opens the video.
- **Auto-subtitles** (Settings → Video): with "burn subtitles from transcript"
  on, the spoken phrases of the media's transcript (the linked transcript
  import data file, `<stem>/transcript.json` as the fallback) are generated
  with the same subtitle generator as the timeline subtitle batches and
  burned into the rendered clips as captions — per clip, with the phrase
  times shifted to the clip start. Caption size (2–20% of the frame height) and position
  (bottom/top) are set in the **Overlays** tab of the right sidebar. fast_copy cannot burn subtitles —
  the toggle is disabled while it is on; clips without a transcript render
  without captions.

## UI statuses

The tracker status line (top bar) is a neutral-colored line where **only the
concrete ✓/✗ marks are colored** — green ✓ and red ✗; labels stay neutral.

- Tracker: `no OBS` / `connected` / `recording (N markers)` / `streaming`.
- APM: `APM ✓ (actions)` — input capture is running and actions are written.
- Tracking (writing to JSON): a green frame around the window and the active
  tray icon, which rotates continuously (one revolution in ~3 s) while
  tracking; the normal icon means tracking is off.
- Hotkeys: `active` / `unavailable (Wayland)` / `error`.
- Export: `queued` / `rendering clip i/N` / `done` / `error (log)`.

## Edge cases

| Situation | Behavior |
|---|---|
| OBS restarted during a recording | reconnect; a new recording = a new session; the capture engines (hotkeys, APM, microphone) survive the disconnect, samples from the gap are dropped |
| App restarted in the middle of a recording | bind to the running recording: file name unknown → provisional stem `rec-<timestamp>.json` in the recording folder (`GetRecordDirectory`); on stop the data moves into the project `<stem>/timeline.json`, `source.video_file` is filled, markers are merged with the existing file by id |
| Recording file renamed manually | the timeline is not found — an empty project opens; the project folder is not deleted |
| Video opened without JSON | empty timeline; markers are added manually; saving creates `<stem>/timeline.json` |
| JSON without video | opened by the manifest `video_file` or `source.video_file`; if the file is missing — markers only |
| Hotkey pressed with no active recording | the marker is not saved (nowhere to put it), the UI does not crash |
| APM action outside a recording/stream or during a pause | not written |
| Microphone level outside a recording/stream or during a pause | not written (the microphone itself keeps running and the meter keeps working) |
| Selected microphone disappeared (unplugged) | capture stops silently, no samples are written; choosing another device or re-enabling the toggle restarts it |
| The video file changed after processing | the `dynamics.vdyn` cache is stale (size/mtime mismatch) — the block shows "Not processed", the next run rebuilds it |
| Video Dynamic cancelled | decoding stops, no working file is written, the block shows "Cancelled" |
| Remux (mkv→mp4) | matched by stem — no collisions |
| Edit conflicts (tracker + editor) | atomic writes via rename; the tracker only appends markers and APM samples, the editor rewrites the whole file — on save the editor re-reads the file and merges markers (by `id`) and APM samples (by `t`) added by the tracker |

## Session data location

Every session writes its JSON (timeline, transcript, clip queue) to the
configured data directory (Settings → General → Session data): a chosen folder
or the default `~/Documents/leet-video`. With "Keep session JSON next to
recordings" on, recording sessions write beside the video file; stream sessions
(no video) always use the data directory. Write failures surface as an app
error — session data is never dropped silently. On app start or OBS reconnect
an already running stream resumes its session.

## Text Timeline

Speech recognition builds a text transcript of the session so clips can be cut
by text. Two recognition paths, chosen in Settings → AI ("Speech
recognition"): **Local (on-device)** — speech recognition inside the app, CPU
inference with a downloaded model from the catalog (downloads in Settings → Dependencies,
selection in Settings → AI):
whisper.cpp for the Whisper family, sherpa-onnx for the Parakeet, Paraformer
and Qwen3-ASR families; **AI Provider** — the configured AI inference provider
with a separately selected transcription model (Settings → AI; the
transcription API is OpenAI-compatible). The transcription model list is
filtered to speech-to-text models: exact capability metadata on OpenRouter
(audio input modality), name-based detection on the other providers (ids like
`whisper*` / `*transcribe*`); any id can still be typed manually.
Off by default.

Local models: a catalog across four families — Whisper (tiny…large-v3,
multilingual and English-only), Parakeet TDT 0.6B (English), Paraformer
bilingual (Chinese/English), Qwen3-ASR 0.6B (multilingual) — downloadable into
`models/` in the tracker dir with progress; the selected model runs fully
offline afterwards. Only downloaded models are offered for selection in
Settings → AI; when none are downloaded, the app recommends Qwen3-ASR.
Recognition languages are model-defined: Whisper and
Qwen3-ASR are multilingual, Parakeet is English, Paraformer is
Chinese/English.

The transcription language is chosen per run in the Generation → Transcribe
panel (default
from Settings → AI); `auto` detects it. With the local engine the model is
chosen in the same panel — downloaded models only; when none are downloaded
the panel points to Settings → Dependencies. Progress is reported per stage:
engine load, audio extraction, phrase recognition — "phrase N / M".

Flow: Transcribe (Generation → Transcribe) extracts the media audio with
FFmpeg (16 kHz mono), detects speech phrases by loudness before recognition —
silences divide phrases (phrase pause, `stt.pause_secs`, default 1.2 s;
phrases run about 5 s–1 min, continuous speech is capped at 60 s) — and
sends every phrase as one recognition request to the transcription model,
writing the transcript working copy after every phrase (schema.md → section
4: `data/<id>.json` of the media's `transcript` import in a project,
`<stem>/transcript.json` in the legacy video layout), so the transcript fills
phrase by phrase during the run and the app stays responsive. Stop ends the
run and keeps the processed phrases; after a stop or a failure with saved
progress the panel offers Start (from scratch) and Proceed (resume from the
saved phrase). Recognition runs per media (the class), never on a timeline
clip: one transcript per media, a re-run replaces it after confirmation.

Editing by text: the Generation → Transcribe list shows the transcript of the
selected media (selected clips resolve to their media; an empty selection
shows every media). Phrase texts are editable in place (Enter or blur saves,
Escape cancels) — a text correction never changes the phrase timecodes. Each
phrase is deletable with the "delete with the video segment" toggle: OFF
removes only the phrase from the transcript working copy, ON additionally
ripple-cuts the phrase range out of the timeline clip instances covering it
(split, drop, close the gap). Clicking a phrase jumps the video to its start.
After fixing the texts, regenerate the subtitle batch (replace) to propagate
the corrections.

Auto-subtitles (Generation → Transcribe → Generate subtitle clips): for every
target clip (selected clips; an empty selection = every clip with a linked
transcript) a video track `<clip name> + subs` is created with `text` clips
mapped through the clip window and marked `generated_from` the transcript
import. If the generated track already exists the user chooses replace or
append. Generated subtitle clips are independent of the source clip
afterwards — moving or deleting the source clip never touches them. Text
clips render over the video in the preview.
