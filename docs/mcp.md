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

Every tool is a thin wrapper over the same backend commands the UI uses.
Arguments and results are JSON.

| Tool | Purpose |
| --- | --- |
| `app_status` | App version, tracker state (recording/streaming/OBS), dependency status |
| `get_config` / `save_config` | Read or save the full configuration (backend validates) |
| `project_open` / `project_save` | Load project state for a video / create or update a project directory |
| `timeline_get` / `timeline_save` | Read / write timeline files (markers, APM, mic) |
| `clips_save` / `tracks_save` | Write clips / tracks files |
| `track_add` / `track_delete` / `track_status` / `track_process` / `track_cancel` | Track lifecycle and analysis (`transcribe`, `dynamic`, `silence`, `apm`) |
| `item_add` / `item_update` / `item_delete` | Overlay items on tracks (text, image, audio; `start`/`end` required) |
| `dynamic_status` / `dynamic_process` / `dynamic_cancel` | Video dynamics analysis; `dynamic_process` always recomputes |
| `highlights_generate` / `highlights_get` / `highlights_cancel` | Highlight generation and stored results |
| `transcribe` / `transcribe_cancel` / `stt_models` | Speech recognition |
| `render_clips` / `render_full_video` / `render_cancel` / `export_project` | Rendering and export (`export_project` writes a project archive without dialogs) |
| `chat_overlay_open` / `chat_overlay_close` | Chat overlay window |
| `show_notification`, `obs_control`, `stream_settings`, `audio_devices`, `hotkeys_supported`, `update_check` | System integration |
| `library_list`, `library_import`, `library_delete` | Media library (global pool; `library_import` writes into project assets when `project_dir` is given) |
| `window_snapshot` | Screenshot of the app window (PNG base64; Linux builds) |
| `timeline_snapshot` | Screenshot of the rendered timeline canvas (PNG base64) |

Tool errors are returned with `isError: true` and the error text in the content.
Runtime errors in the app itself are always shown as popups in the UI.

## Visual verification

`window_snapshot` and `timeline_snapshot` return `{"type":"image"}` content with
`image/png` data, so an MCP client sees the real rendered UI: window snapshot
captures the WebKit view, timeline snapshot captures the timeline canvas exactly
as drawn (lanes, strips, markers, heat).
