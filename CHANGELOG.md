# Changelog

All notable changes per version. Every entry lists the tasks it includes. The
Release workflow publishes the section of the released version as the GitHub
release message (`scripts/release-notes.sh`).

## 0.5.0 - 2026-12-14

- Clip-based timeline rework (#94): the project is the root of the data model
  (video = import, not the anchor) - one pipeline Import -> working copy ->
  timeline entities, class/instance model (library media is the class, timeline
  clips are instances), strict reference tree, no migrations - files of other
  versions are rejected with a clear error
- Data schema: `project.json` imports (by reference, explicit copy-to-project
  into `sources/`), `data/<id>.json` working files (the only place source data
  changes), `timeline.json` v2 (video/audio/info tracks, clips with per-instance
  crop and the `[start,end] <-> [in,out]` invariant)
- App shell: a persistent Inspector that follows the selection (clip / track /
  whole timeline, inactive-without-target states) plus the Project / Generation
  / Export tabs - the selection defines the target of every tool
- v2 timeline: clips on video/audio/info lanes, info lane visualizes linked
  tracking data mapped through the clip window; move/trim round-trips go
  through intention commands with backend-assigned ids
- Clip tools (#94 slice 2): razor split (toolbar / context menu / hotkey),
  split video/audio (derived audio import in `sources/`, source clip volume 0),
  per-instance crop with a drag overlay, clip context menu (split, split
  video/audio, crop, duplicate, delete)
- Transcribe and auto-subtitles as two separate stages (#94 slice 3): the
  transcript is an editable source - text fixes never change timecodes and a
  phrase can be deleted with or without ripple-cutting its video range; the
  "generate subtitle clips" button creates `<clip name> + subs` tracks with a
  replace/append prompt, and the subtitle clips live independently of the
  source clip afterwards
- Exports (#94 slice 4): the project export renders the timeline arrangement
  into a video (top-down layer composition, per-instance crop, burned text
  clips incl. subtitles, mixed audio with per-clip volume/mute); the quick
  clips queue stays independent and burns auto-subs from the same shared
  generator; the main preview plays v2 clips (crop, text over video)
- Linking mechanism: video + data are linked by parent imports; auto-discovery
  proposes data beside the original (never silently attaches), manual attach
  detects the kind by content, generation jobs come pre-linked
- MCP server grows to 63 tools (project/import/data/clip surface) used for
  runtime automation and verification; docs/mcp.md updated

## 0.4.10 - 2026-12-14

- Design: the data schema for the clip-based timeline rework - the unified
  pipeline (project root -> import -> working copy -> timeline entities),
  class/instance model, media/clip/video terminology, selection-as-target,
  the video+data link mechanism and the transcribe/auto-subtitles stages
  (#94)

## 0.4.9 - 2026-12-12

- UI design system: the whole interface is assembled from universal reusable
  primitives in `src/ui/kit.tsx` (rows, fields, panels, buttons, notices,
  empty states, list rows, inputs); no hand-rolled duplicates left (#85)
- Timeline rework: clear components (track headers, overview, scrollbar, zoom,
  layered canvas drawing) and CapCut-style track lanes with rounded segments
  for items, subtitles, highlights and crop-queue clips on the primary lane,
  time badge playhead, zoom slider with fit (#86)
- Settings rework: responsibility zones - General (window, language, profile,
  data), Integration (OBS, AI provider, chat), Hotkeys (actions + flags),
  APM, Voice (mic + speech-to-text), Video (clip export, subtitles, watermark,
  video model, Video Dynamic), Timeline; profile import/export (#75, #87)
- Editor: track headers with create/delete and drag-and-drop reorder, drops
  add items to lanes and import files into the library, watermark is visible
  and editable (drag/resize) over the preview (#77)
- Sidebar: working tab menu (markers, dynamics, tracks, library, transcript,
  highlights, export, overlays), overlays moved into their own tab (#81, #82,
  #75)
- Project menu: Save / Save as / open video, data, import project (#78)
- Chat overlay: Twitch TLS fix, reliable window handling, crop/clip fixes -
  segments stay on the primary track, clips require In/Out (#80, #83, #84)
- Model downloads: real byte progress, concurrent downloads, stall timeout,
  clamped percentages (#74)
- Tray icon states: idle, OBS connected (static), recording/streaming (spin)
  from the new `assets/icon.png` set (#79)
- MCP: embedded Model Context Protocol server on localhost (`mcp` config block,
  Settings → Integration) exposes the full key surface - project, timeline,
  tracks, items, markers, clips, dynamics, highlights, transcription, render,
  config, status - plus `window_snapshot` and `timeline_snapshot` PNG tools for
  visual verification; see `docs/mcp.md` (#88)
- Layers: track order is the layer order (top track = top layer) with free
  reorder of every track including the primary; video layers render in the
  preview and export in that order, a video file dropped on a video track
  becomes its layer (#93)
- Chat overlay: a real overlay - chat window allowed in capabilities (no more
  ACL errors), transparent page, no focus stealing (#93)
- Watermark: its own sidebar tab with enable/image/opacity/position/scale;
  preview items are draggable and resizable (#93)
- Panels: track management lives on the timeline only (sidebar keeps
  properties), the OBS connection section has a clear title (#93)
- Fix: moving an audio track above the video no longer hides the video - the
  primary track is identified by the required `primary` id, never by list
  position (#93)
- Timeline: heat graphs fill the lane from its bottom edge; highlights, clips
  and subtitles render as thin bars over the heatmap instead of separate
  strips (#93)
- Library: a global asset pool (`<data dir>/assets/`) that works with or
  without an open project - the import buttons, drag-and-drop import and the
  list are always available; placing an asset on the timeline copies it into
  the project (#93)
- Trim tools in the timeline toolbar: clip start/end to the playhead (#93)
- Fix: watermark and preview item drag follow the mouse 1:1 (normalization by
  the actual stage size) (#93)

## 0.4.7 - 2026-12-11

- Timeline: all layers pinned to fixed lanes (ruler, subtitle text bars in the
  upper half, heatmap lane in the lower half, marker band) so subtitles never
  shift the heatmaps and the heatmap bottom is never hidden (#63)

## 0.4.6 - 2026-12-11

- Updater: a failed authentication of the privileges prompt is reported as an
  authentication failure and is distinct from a package manager error; the
  package manager is resolved to an absolute path before the run (#66)

## 0.4.5 - 2026-12-11

- UI locales are one JSON file per language under `src/locales/`: adding a
  language is dropping a new file there (#65); Russian gains the missing
  `app.play`/`app.pause` strings

## 0.4.4 - 2026-12-11

- Rebrand: the application is LeetVideo and the repository is
  https://github.com/diviatrix/leet-video — names, links, Tauri identity
  (`dev.leetvideo.app`), the `leet-video` binary/package and the data folders
  are renamed accordingly (#61)

## 0.4.3 - 2026-12-11

- Install: one-line terminal installers — `curl ... | sh` on Linux (deb,
  pacman or AppImage picked automatically) and `irm ... | iex` in PowerShell on
  Windows (silent NSIS install); the README shows both commands (#49)

## 0.4.2 - 2026-12-11

- Settings: the APM tab is renamed to Input, the toggle dots are centered in
  their tracks, "Excluded applications" and "Keys" are section titles like the
  APM heading, and the keys profile is selectable with a dropdown in the tab
  itself (#43)
- AI: the Transcribe model list is filtered to speech-to-text models — exact
  capability metadata on OpenRouter, name-based detection on the other
  providers (#44)
- Timeline: the show filter gained Highlights, Transcript and Clips toggles,
  and transcript phrases render as text bars in the top half of the timeline
  with zoom-degrading text (#45)
- Settings: the update channel survives the Settings save, and the playhead
  highlights the matching row in the Transcript, Highlights and Clip queue
  panels (#46)
- Updater: the update actually installs now (the package manager is waited
  for, the payload is kept alive, failures are reported) and the app relaunches
  itself on the new version (#47)
- Release: release notes are built from this changelog per version and become
  the GitHub release message (#48)
