# MCP server

leet-video embeds a Model Context Protocol (MCP) server so external agents and
tools can drive and verify the running app over a local endpoint.

- Endpoint: `http://127.0.0.1:3210/mcp` (default; see `mcp.port` in `docs/schema.md`)
- Transport: MCP Streamable HTTP, stateless, JSON-RPC 2.0, CORS enabled
- Scope: localhost only; the server binds `127.0.0.1`
- Enabled via `mcp.enabled`; port changes apply on next app start
- The current endpoint is shown in Settings → Integration → MCP

## Protocol

Supported methods: `initialize`, `ping`, `tools/list`, `tools/call`,
`notifications/initialized`. Responses are `application/json`; there is no
server-initiated SSE stream.

Quick check with curl:

```sh
curl -s -X POST http://127.0.0.1:3210/mcp \
  -H 'Content-Type: application/json' \
  -d '{"jsonrpc":"2.0","id":1,"method":"tools/list"}'
```

Client example (Claude Desktop, `claude_desktop_config.json`):

```json
{
  "mcpServers": {
    "leet-video": {
      "type": "streamable-http",
      "url": "http://127.0.0.1:3210/mcp"
    }
  }
}
```

## Tools

The server exposes 64 tools. Every tool is a thin wrapper over the same
backend commands the UI uses. Arguments and results are JSON.

| Tool | Purpose |
| --- | --- |
| `app_status` | App version, tracker state (recording/streaming/OBS), dependency status |
| `get_config` / `save_config` | Read or save the full configuration (backend validates) |
| `project_create` / `project_open` / `project_get` | Create a project directory / open it (directory or `project.json`) and return the manifest |
| `project_save` | Create or update the legacy project directory for a video |
| `import_media` | Import media into the project (import record + media working file) |
| `data_attach` / `data_discover` / `data_copy` | Attach a data file or JSON to a media import / discover sibling data files / copy media bytes into `sources/` |
| `load_import_data` | Read the import data file `data/<id>.json` |
| `clip_create` / `clip_move` / `clip_set_window` / `clip_patch` / `clip_delete` | Timeline clip intentions; every call returns the updated timeline |
| `clip_split` | Razor split a clip at a timeline time (`at` inside the clip range) |
| `clip_extract_audio` | Split video/audio: extract the clip media window into a derived audio import and an audio clip (returns timeline + import) |
| `clip_remove_range` | Ripple cut a timeline range: split overlapping clips, drop the range, close the gap on the affected tracks |
| `subs_generate` | Generate subtitle text clips on a `<clip name> + subs` track per target clip (`mode`: `replace` \| `append`; empty `clip_ids` = every clip with a linked transcript) |
| `timeline_get` / `timeline_save` | Read / write timeline files (markers, APM, mic) |
| `clips_save` / `tracks_save` | Write clips / tracks files |
| `track_add` / `track_delete` / `track_status` / `track_process` / `track_cancel` | Track lifecycle and analysis (`transcribe`, `dynamic`, `silence`, `apm`) |
| `item_add` / `item_update` / `item_delete` | Overlay items on tracks (text, image, audio; `start`/`end` required) |
| `dynamic_status` / `dynamic_process` / `dynamic_cancel` | Video dynamics analysis; `dynamic_process` always recomputes |
| `highlights_generate` / `highlights_get` / `highlights_cancel` | Highlight generation and stored results |
| `transcribe` / `transcribe_cancel` / `stt_models` | Speech recognition |
| `transcribe_media` | Transcribe media audio into its linked `transcript` data import (one per media; a re-run replaces the working copy) |
| `transcript_patch_phrase` | Correct a phrase text in a transcript working copy; timecodes never change |
| `transcript_delete_phrase` | Delete a phrase; `cut_video` also ripple-cuts its range out of the covering timeline clips |
| `render_clips` / `render_full_video` / `project_render` / `render_cancel` / `export_project` | Rendering and export (`project_render` composes the project timeline into one video; `export_project` writes a project archive without dialogs) |
| `chat_overlay_open` / `chat_overlay_close` | Chat overlay window |
| `show_notification`, `obs_control`, `stream_settings`, `audio_devices`, `hotkeys_supported`, `update_check` | System integration |
| `library_list`, `library_import`, `library_delete` | Media library (global pool; `library_import` writes into project assets when `project_dir` is given) |
| `window_snapshot` | Screenshot of the app window (PNG base64; Linux builds) |
| `timeline_snapshot` | Screenshot of the rendered timeline canvas (PNG base64) |
| `window_eval` | Evaluate JavaScript in the app webview, return the JSON-encoded result (Linux builds) |

Tool errors are returned with `isError: true` and the error text in the content.
Runtime errors in the app itself are always shown as popups in the UI.

## Visual verification

`window_snapshot` and `timeline_snapshot` return `{"type":"image"}` content with
`image/png` data, so an MCP client sees the real rendered UI: window snapshot
captures the WebKit view, timeline snapshot captures the timeline canvas exactly
as drawn (lanes, strips, markers, heat).
