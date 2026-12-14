use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc;
use std::sync::Mutex;
use std::time::Duration;

use serde::de::DeserializeOwned;
use serde_json::{json, Map, Value};
use tauri::{AppHandle, Emitter, Manager, State};

use crate::commands;
use crate::AppState;

const PROTOCOL_VERSION: &str = "2025-03-26";
const SESSION_HEADER: &str = "Mcp-Session-Id";
const SNAPSHOT_TIMEOUT: Duration = Duration::from_secs(30);

static TIMELINE_SNAP: Mutex<Option<mpsc::Sender<String>>> = Mutex::new(None);

pub struct HttpReq {
    pub method: String,
    pub path: String,
    pub body: Vec<u8>,
}

pub fn spawn(app: AppHandle, port: u16) {
    std::thread::spawn(move || {
        let listener = match TcpListener::bind(("127.0.0.1", port)) {
            Ok(l) => l,
            Err(e) => {
                notify(&app, format!("MCP server port {port}: {e}"));
                return;
            }
        };
        for stream in listener.incoming() {
            match stream {
                Ok(s) => {
                    let app = app.clone();
                    std::thread::spawn(move || handle_conn(app, s));
                }
                Err(e) => notify(&app, format!("MCP connection: {e}")),
            }
        }
    });
}

fn notify(app: &AppHandle, message: String) {
    commands::system::show_notification(app.clone(), "MCP".into(), message);
}

fn handle_conn(app: AppHandle, mut stream: TcpStream) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(60)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(60)));
    let raw = match read_message(&mut stream) {
        Ok(r) => r,
        Err(e) => {
            notify(&app, format!("MCP request: {e}"));
            return;
        }
    };
    let req = match parse_request(&raw) {
        Ok(r) => r,
        Err(e) => {
            notify(&app, format!("MCP request: {e}"));
            let _ = write_response(&mut stream, 400, "text/plain", e.as_bytes());
            return;
        }
    };
    if req.method == "OPTIONS" {
        let _ = write_response(&mut stream, 204, "text/plain", &[]);
        return;
    }
    if !matches!(req.path.as_str(), "/mcp" | "/" | "") {
        let body = json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32601, "message": "unknown path"}});
        let _ = write_response(
            &mut stream,
            404,
            "application/json",
            body.to_string().as_bytes(),
        );
        return;
    }
    if req.method != "POST" {
        let body = json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32000, "message": "POST required"}});
        let _ = write_response(
            &mut stream,
            405,
            "application/json",
            body.to_string().as_bytes(),
        );
        return;
    }
    let payload = match serde_json::from_slice::<Value>(&req.body) {
        Ok(v) => v,
        Err(e) => {
            let body = json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32700, "message": e.to_string()}});
            let _ = write_response(
                &mut stream,
                400,
                "application/json",
                body.to_string().as_bytes(),
            );
            return;
        }
    };
    let reply = rpc_handle(Some(&app), &payload);
    match reply {
        Some(v) => {
            let _ = write_response(
                &mut stream,
                200,
                "application/json",
                v.to_string().as_bytes(),
            );
        }
        None => {
            let _ = write_response(&mut stream, 202, "application/json", &[]);
        }
    }
}

fn read_message(stream: &mut TcpStream) -> Result<Vec<u8>, String> {
    let mut data = Vec::new();
    let mut buf = [0u8; 8192];
    let header_end = loop {
        if data.len() > 16 * 1024 * 1024 {
            return Err("message too large".into());
        }
        let n = stream.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            return Err("connection closed".into());
        }
        data.extend_from_slice(&buf[..n]);
        if let Some(pos) = find_headers_end(&data) {
            break pos;
        }
    };
    let headers = String::from_utf8_lossy(&data[..header_end]).to_ascii_lowercase();
    let len = headers
        .lines()
        .find_map(|l| l.strip_prefix("content-length:"))
        .and_then(|v| v.trim().parse::<usize>().ok())
        .ok_or_else(|| "missing content-length".to_string())?;
    while data.len() < header_end + 4 + len {
        let n = stream.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            return Err("connection closed".into());
        }
        data.extend_from_slice(&buf[..n]);
    }
    Ok(data)
}

fn find_headers_end(data: &[u8]) -> Option<usize> {
    data.windows(4).position(|w| w == b"\r\n\r\n")
}

fn parse_request(raw: &[u8]) -> Result<HttpReq, String> {
    let pos = find_headers_end(raw).ok_or_else(|| "no header end".to_string())?;
    let head = String::from_utf8_lossy(&raw[..pos]);
    let mut lines = head.lines();
    let line = lines.next().ok_or_else(|| "empty request".to_string())?;
    let mut parts = line.split_whitespace();
    let method = parts.next().unwrap_or_default().to_string();
    let path = parts.next().unwrap_or_default().to_string();
    let headers: String = head.to_ascii_lowercase();
    let len = headers
        .lines()
        .find_map(|l| l.strip_prefix("content-length:"))
        .and_then(|v| v.trim().parse::<usize>().ok())
        .unwrap_or(0);
    let body_start = pos + 4;
    let body_end = (body_start + len).min(raw.len());
    Ok(HttpReq {
        method,
        path,
        body: raw[body_start..body_end].to_vec(),
    })
}

fn write_response(
    stream: &mut TcpStream,
    status: u16,
    content_type: &str,
    body: &[u8],
) -> Result<(), String> {
    let head = format!(
        "HTTP/1.1 {status} {}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Methods: POST, GET, OPTIONS\r\nAccess-Control-Allow-Headers: *\r\nAccess-Control-Expose-Headers: {SESSION_HEADER}\r\nConnection: close\r\n\r\n",
        reason(status),
        body.len()
    );
    stream
        .write_all(head.as_bytes())
        .and_then(|_| stream.write_all(body))
        .map_err(|e| e.to_string())
}

fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        202 => "Accepted",
        204 => "No Content",
        400 => "Bad Request",
        405 => "Method Not Allowed",
        _ => "OK",
    }
}

fn rpc_handle(app: Option<&AppHandle>, payload: &Value) -> Option<Value> {
    let id = payload.get("id").cloned();
    let method = payload.get("method").and_then(|m| m.as_str()).unwrap_or("");
    if id.is_none() || id == Some(Value::Null) {
        return None;
    }
    let id = id.unwrap();
    let params = payload.get("params").cloned().unwrap_or(Value::Null);
    let response = match rpc_dispatch(app, method, params) {
        Ok(v) => json!({"jsonrpc": "2.0", "id": id, "result": v}),
        Err((code, message)) => {
            json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
        }
    };
    Some(response)
}

fn rpc_dispatch(
    app: Option<&AppHandle>,
    method: &str,
    params: Value,
) -> Result<Value, (i64, String)> {
    match method {
        "initialize" => Ok(json!({
            "protocolVersion": PROTOCOL_VERSION,
            "capabilities": {"tools": {"listChanged": false}},
            "serverInfo": {"name": "leet-video", "version": env!("CARGO_PKG_VERSION")}
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({"tools": tools()})),
        "tools/call" => {
            let app = app.ok_or((-32000, "app unavailable".to_string()))?;
            let name = params
                .get("name")
                .and_then(|v| v.as_str())
                .ok_or((-32602, "missing tool name".to_string()))?;
            let args = params.get("arguments").cloned().unwrap_or(json!({}));
            match call_tool(app, name, args) {
                Ok(v) => Ok(v),
                Err(e) => Ok(json!({"content": [{"type": "text", "text": e}], "isError": true})),
            }
        }
        _ => Err((-32601, format!("unknown method: {method}"))),
    }
}

fn tool_result(value: Value) -> Value {
    match serde_json::to_string_pretty(&value) {
        Ok(text) => json!({"content": [{"type": "text", "text": text}], "isError": false}),
        Err(e) => json!({"content": [{"type": "text", "text": e.to_string()}], "isError": true}),
    }
}

fn image_result(png_b64: &str) -> Value {
    json!({"content": [{"type": "image", "data": png_b64, "mimeType": "image/png"}], "isError": false})
}

fn schema(params: &[(&str, &str, bool)]) -> Value {
    let mut props = Map::new();
    let mut required = Vec::new();
    for (name, ty, req) in params {
        props.insert((*name).to_string(), json!({"type": ty}));
        if *req {
            required.push((*name).to_string());
        }
    }
    json!({"type": "object", "properties": props, "required": required, "additionalProperties": false})
}

type ToolDef = (
    &'static str,
    &'static str,
    &'static [(&'static str, &'static str, bool)],
);

pub fn tools() -> Vec<Value> {
    let defs: [ToolDef; 64] = [
        (
            "app_status",
            "App version, tracker (recording/streaming/OBS) and dependency status",
            &[],
        ),
        ("audio_devices", "List of system audio input devices", &[]),
        (
            "library_list",
            "Media library assets (global pool, works without a project)",
            &[],
        ),
        (
            "library_import",
            "Import a file into the media library (or into project assets when project_dir is given)",
            &[("src", "string", true), ("project_dir", "string", false)],
        ),
        (
            "library_delete",
            "Delete an asset from the media library by name",
            &[("name", "string", true)],
        ),
        (
            "hotkeys_supported",
            "Whether global hotkeys are supported on this system",
            &[],
        ),
        (
            "show_notification",
            "Show a desktop notification",
            &[("title", "string", true), ("body", "string", true)],
        ),
        (
            "obs_control",
            "OBS action: start_record, stop_record, start_stream, stop_stream",
            &[("action", "string", true)],
        ),
        ("stream_settings", "Configured stream platforms", &[]),
        ("get_config", "Full app configuration", &[]),
        (
            "save_config",
            "Save the full app configuration (backend validates and decides)",
            &[("config", "object", true)],
        ),
        (
            "project_create",
            "Create a project directory and its project.json manifest",
            &[("path", "string", true), ("name", "string", true)],
        ),
        (
            "project_open",
            "Open a project (directory or project.json) and return its manifest",
            &[("path", "string", true)],
        ),
        (
            "project_get",
            "Read the project.json manifest of a project directory",
            &[("project_dir", "string", true)],
        ),
        (
            "import_media",
            "Import a media file into the project (import record and media working file)",
            &[("project_dir", "string", true), ("source", "string", true)],
        ),
        (
            "data_attach",
            "Attach a data file or JSON content to a media import",
            &[
                ("project_dir", "string", true),
                ("media_id", "string", true),
                ("path", "string", false),
                ("json", "string", false),
            ],
        ),
        (
            "data_discover",
            "Find data files beside the media import origin",
            &[("project_dir", "string", true), ("media_id", "string", true)],
        ),
        (
            "data_copy",
            "Copy media bytes into project sources/ and switch the import to the snapshot",
            &[("project_dir", "string", true), ("import_id", "string", true)],
        ),
        (
            "load_import_data",
            "Read the import data file data/<id>.json",
            &[("project_dir", "string", true), ("id", "string", true)],
        ),
        (
            "clip_create",
            "Create a clip from a media import at a timeline time",
            &[
                ("project_dir", "string", true),
                ("import_id", "string", true),
                ("start", "number", true),
            ],
        ),
        (
            "clip_move",
            "Move a clip on the timeline",
            &[
                ("project_dir", "string", true),
                ("clip_id", "string", true),
                ("start", "number", true),
            ],
        ),
        (
            "clip_set_window",
            "Set the clip source window and timeline range",
            &[
                ("project_dir", "string", true),
                ("clip_id", "string", true),
                ("start", "number", true),
                ("in", "number", true),
                ("out", "number", true),
            ],
        ),
        (
            "clip_patch",
            "Patch clip fields (name, text, volume, mute, crop)",
            &[
                ("project_dir", "string", true),
                ("clip_id", "string", true),
                ("patch", "object", true),
            ],
        ),
        (
            "clip_delete",
            "Delete a clip",
            &[("project_dir", "string", true), ("clip_id", "string", true)],
        ),
        (
            "clip_split",
            "Razor split a clip at a timeline time inside its range",
            &[
                ("project_dir", "string", true),
                ("clip_id", "string", true),
                ("at", "number", true),
                ("suffix", "string", false),
            ],
        ),
        (
            "clip_extract_audio",
            "Split video/audio: extract the clip media window into a derived audio import and audio clip",
            &[("project_dir", "string", true), ("clip_id", "string", true)],
        ),
        (
            "clip_remove_range",
            "Ripple cut a timeline range: split, drop and close the gap on the affected tracks",
            &[
                ("project_dir", "string", true),
                ("start", "number", true),
                ("end", "number", true),
            ],
        ),
        (
            "subs_generate",
            "Generate subtitle text clips on a <clip name> + subs track (mode: replace | append)",
            &[
                ("project_dir", "string", true),
                ("clip_ids", "array", true),
                ("mode", "string", false),
            ],
        ),
        (
            "project_save",
            "Create or update a project directory for a video",
            &[
                ("project_dir", "string", true),
                ("video_path", "string", true),
            ],
        ),
        (
            "timeline_get",
            "Read a timeline file (markers, apm, mic)",
            &[("path", "string", true)],
        ),
        (
            "timeline_save",
            "Write a timeline file (markers, apm, mic)",
            &[
                ("path", "string", true),
                ("timeline", "object", true),
                ("known_marker_ids", "array", true),
            ],
        ),
        (
            "clips_save",
            "Write a clips file",
            &[("path", "string", true), ("clips", "object", true)],
        ),
        (
            "tracks_save",
            "Write a tracks file",
            &[("project_dir", "string", true), ("tracks", "object", true)],
        ),
        (
            "track_add",
            "Add an audio or video track",
            &[
                ("project_dir", "string", true),
                ("kind", "string", true),
                ("file", "string", true),
                ("name", "string", true),
            ],
        ),
        (
            "track_delete",
            "Delete a track by id",
            &[
                ("project_dir", "string", true),
                ("track_id", "string", true),
            ],
        ),
        (
            "track_status",
            "Processing status of a track",
            &[
                ("project_dir", "string", true),
                ("track_id", "string", true),
            ],
        ),
        (
            "track_process",
            "Run track analysis (mode: transcribe | dynamic | silence | apm)",
            &[
                ("project_dir", "string", true),
                ("track_id", "string", true),
                ("mode", "string", false),
            ],
        ),
        ("track_cancel", "Cancel running track processing", &[]),
        (
            "item_add",
            "Add an overlay item to a track (requires start and end)",
            &[
                ("project_dir", "string", true),
                ("track_id", "string", true),
                ("kind", "string", true),
                ("source", "string", true),
                ("text", "string", true),
                ("start", "number", true),
                ("end", "number", true),
            ],
        ),
        (
            "item_update",
            "Update an overlay item",
            &[
                ("project_dir", "string", true),
                ("track_id", "string", true),
                ("item", "object", true),
            ],
        ),
        (
            "item_delete",
            "Delete an overlay item",
            &[
                ("project_dir", "string", true),
                ("track_id", "string", true),
                ("item_id", "string", true),
            ],
        ),
        (
            "dynamic_status",
            "Video dynamics analysis status and samples",
            &[("video_path", "string", true)],
        ),
        (
            "dynamic_process",
            "Run video dynamics analysis (always recomputes)",
            &[("video_path", "string", true)],
        ),
        ("dynamic_cancel", "Cancel dynamics analysis", &[]),
        (
            "highlights_generate",
            "Generate highlights for a video (runs dynamics first)",
            &[("video", "string", true), ("timeline", "string", true)],
        ),
        (
            "highlights_get",
            "Load stored highlights for a video",
            &[("video", "string", true)],
        ),
        ("highlights_cancel", "Cancel highlight generation", &[]),
        (
            "transcribe",
            "Transcribe video audio into the transcript",
            &[
                ("video", "string", true),
                ("timeline", "string", true),
                ("language", "string", true),
                ("resume", "boolean", true),
            ],
        ),
        (
            "transcribe_media",
            "Transcribe media audio into the linked transcript data import",
            &[
                ("project_dir", "string", true),
                ("media_id", "string", true),
                ("language", "string", true),
                ("resume", "boolean", true),
            ],
        ),
        (
            "transcript_patch_phrase",
            "Correct a transcript phrase text without touching its timecodes",
            &[
                ("project_dir", "string", true),
                ("data_id", "string", true),
                ("segment_id", "number", true),
                ("text", "string", true),
            ],
        ),
        (
            "transcript_delete_phrase",
            "Delete a transcript phrase; cut_video also ripple-cuts its range from the timeline",
            &[
                ("project_dir", "string", true),
                ("data_id", "string", true),
                ("segment_id", "number", true),
                ("cut_video", "boolean", true),
            ],
        ),
        ("transcribe_cancel", "Cancel transcription", &[]),
        (
            "stt_models",
            "Speech recognition model catalog and states",
            &[],
        ),
        (
            "render_clips",
            "Render enabled clips to files",
            &[
                ("video_path", "string", true),
                ("clips", "array", true),
                ("watermark", "object", false),
            ],
        ),
        (
            "render_full_video",
            "Render the full video",
            &[
                ("video_path", "string", true),
                ("watermark", "object", false),
            ],
        ),
        (
            "project_render",
            "Render the project timeline into one video",
            &[
                ("project_dir", "string", true),
                ("out_path", "string", true),
            ],
        ),
        ("render_cancel", "Cancel rendering", &[]),
        (
            "export_project",
            "Write a project archive (no dialogs): dest path optional, default next to the video",
            &[
                ("project_dir", "string", true),
                ("video_path", "string", true),
                ("dest", "string", false),
            ],
        ),
        ("chat_overlay_open", "Open the chat overlay window", &[]),
        ("chat_overlay_close", "Close the chat overlay window", &[]),
        ("update_check", "Check for app updates", &[]),
        (
            "window_snapshot",
            "Screenshot of the app window (PNG, base64)",
            &[],
        ),
        (
            "timeline_snapshot",
            "Screenshot of the timeline canvas as rendered (PNG, base64)",
            &[],
        ),
        (
            "window_eval",
            "Evaluate JavaScript in the app webview and return the JSON-encoded result",
            &[("js", "string", true)],
        ),
    ];
    defs.iter()
        .map(|(name, description, params)| {
            json!({"name": name, "description": description, "inputSchema": schema(params)})
        })
        .collect()
}

fn arg<T: DeserializeOwned>(args: &Value, key: &str) -> Result<T, String> {
    serde_json::from_value(args.get(key).cloned().unwrap_or(Value::Null))
        .map_err(|e| format!("argument {key}: {e}"))
}

fn run<T: serde::Serialize>(v: Result<T, crate::AppError>) -> Result<Value, String> {
    v.map_err(|e| e.to_string())
        .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
}

fn call_tool(app: &AppHandle, name: &str, args: Value) -> Result<Value, String> {
    let state: State<AppState> = app.state::<AppState>();
    let result = call_tool_inner(app, state, name, args.clone());
    if result.is_ok() {
        let opened = match name {
            "dynamic_process" => args.get("video_path").cloned(),
            "highlights_generate" => args.get("video").cloned(),
            _ => None,
        };
        let changed = match name {
            "timeline_save"
            | "clips_save"
            | "tracks_save"
            | "track_add"
            | "track_delete"
            | "item_add"
            | "item_update"
            | "item_delete"
            | "project_create"
            | "project_open"
            | "import_media"
            | "data_attach"
            | "data_copy"
            | "clip_create"
            | "clip_move"
            | "clip_set_window"
            | "clip_patch"
            | "clip_delete"
            | "clip_split"
            | "clip_extract_audio"
            | "clip_remove_range"
            | "subs_generate"
            | "transcribe_media"
            | "transcript_patch_phrase"
            | "transcript_delete_phrase" => args
                .get("project_dir")
                .cloned()
                .or_else(|| args.get("path").cloned()),
            _ => None,
        };
        let event = if opened.is_some() {
            Some(("mcp://project-open", opened.unwrap_or(Value::Null)))
        } else {
            changed.map(|v| ("mcp://state-changed", v))
        };
        if let Some((name, payload)) = event {
            if let Err(e) = app.emit(name, payload) {
                notify(app, format!("MCP {name}: {e}"));
            }
        }
    }
    result
}

fn call_tool_inner(
    app: &AppHandle,
    state: State<AppState>,
    name: &str,
    args: Value,
) -> Result<Value, String> {
    match name {
        "app_status" => {
            let tracker = commands::system::tracker_status(state);
            let deps = commands::system::deps_status();
            Ok(tool_result(json!({
                "version": commands::system::app_version(),
                "tracker": tracker,
                "deps": deps,
            })))
        }
        "audio_devices" => Ok(tool_result(run(tauri::async_runtime::block_on(
            commands::system::audio_devices(),
        ))?)),
        "library_list" => Ok(tool_result(run(commands::library::library_list(state))?)),
        "library_import" => Ok(tool_result(run(commands::library::library_import(
            state,
            arg(&args, "src")?,
            arg(&args, "project_dir")?,
        ))?)),
        "library_delete" => Ok(tool_result(run(commands::library::library_delete(
            state,
            arg(&args, "name")?,
        ))?)),
        "hotkeys_supported" => Ok(tool_result(json!(commands::system::hotkeys_supported()))),
        "show_notification" => {
            commands::system::show_notification(
                app.clone(),
                arg::<String>(&args, "title")?,
                arg::<String>(&args, "body")?,
            );
            Ok(tool_result(json!({"ok": true})))
        }
        "obs_control" => Ok(tool_result(run(tauri::async_runtime::block_on(
            commands::system::obs_control(state, arg(&args, "action")?),
        ))?)),
        "stream_settings" => Ok(tool_result(run(tauri::async_runtime::block_on(
            commands::system::stream_settings(state),
        ))?)),
        "get_config" => Ok(tool_result(
            serde_json::to_value(commands::config::get_config(state)).map_err(|e| e.to_string())?,
        )),
        "save_config" => Ok(tool_result(run(commands::config::save_config(
            state,
            app.clone(),
            arg(&args, "config")?,
        ))?)),
        "project_create" => Ok(tool_result(run(commands::project::project_create(
            arg(&args, "path")?,
            arg(&args, "name")?,
        ))?)),
        "project_open" => Ok(tool_result(run(commands::project::project_open(arg(
            &args, "path",
        )?))?)),
        "project_get" => Ok(tool_result(run(commands::project::project_open(arg(
            &args,
            "project_dir",
        )?))?)),
        "import_media" => Ok(tool_result(run(tauri::async_runtime::block_on(
            commands::project::import_media(arg(&args, "project_dir")?, arg(&args, "source")?),
        ))?)),
        "data_attach" => Ok(tool_result(run(commands::project::import_data(
            arg(&args, "project_dir")?,
            arg(&args, "media_id")?,
            arg(&args, "path")?,
            arg(&args, "json")?,
        ))?)),
        "data_discover" => Ok(tool_result(run(commands::project::discover_data(
            arg(&args, "project_dir")?,
            arg(&args, "media_id")?,
        ))?)),
        "data_copy" => Ok(tool_result(run(commands::project::copy_to_project(
            arg(&args, "project_dir")?,
            arg(&args, "import_id")?,
        ))?)),
        "load_import_data" => Ok(tool_result(run(commands::project::load_import_data(
            arg(&args, "project_dir")?,
            arg(&args, "id")?,
        ))?)),
        "clip_create" => Ok(tool_result(run(commands::project::clip_create(
            arg(&args, "project_dir")?,
            arg(&args, "import_id")?,
            arg(&args, "start")?,
        ))?)),
        "clip_move" => Ok(tool_result(run(commands::project::clip_move(
            arg(&args, "project_dir")?,
            arg(&args, "clip_id")?,
            arg(&args, "start")?,
        ))?)),
        "clip_set_window" => Ok(tool_result(run(commands::project::clip_set_window(
            arg(&args, "project_dir")?,
            arg(&args, "clip_id")?,
            arg(&args, "start")?,
            arg(&args, "in")?,
            arg(&args, "out")?,
        ))?)),
        "clip_patch" => Ok(tool_result(run(commands::project::clip_patch(
            arg(&args, "project_dir")?,
            arg(&args, "clip_id")?,
            arg(&args, "patch")?,
        ))?)),
        "clip_delete" => Ok(tool_result(run(commands::project::clip_delete(
            arg(&args, "project_dir")?,
            arg(&args, "clip_id")?,
        ))?)),
        "clip_split" => Ok(tool_result(run(commands::project::clip_split(
            arg(&args, "project_dir")?,
            arg(&args, "clip_id")?,
            arg(&args, "at")?,
            arg(&args, "suffix")?,
        ))?)),
        "clip_extract_audio" => Ok(tool_result(run(tauri::async_runtime::block_on(
            commands::project::clip_extract_audio(
                app.clone(),
                arg(&args, "project_dir")?,
                arg(&args, "clip_id")?,
            ),
        ))?)),
        "clip_remove_range" => Ok(tool_result(run(commands::project::clip_remove_range(
            arg(&args, "project_dir")?,
            arg(&args, "start")?,
            arg(&args, "end")?,
        ))?)),
        "subs_generate" => Ok(tool_result(run(commands::project::subs_generate(
            arg(&args, "project_dir")?,
            arg(&args, "clip_ids")?,
            arg(&args, "mode")?,
        ))?)),
        "project_save" => Ok(tool_result(run(commands::project::project_save(
            arg(&args, "project_dir")?,
            arg(&args, "video_path")?,
        ))?)),
        "timeline_get" => Ok(tool_result(run(commands::project::load_timeline_file(
            arg(&args, "path")?,
        ))?)),
        "timeline_save" => Ok(tool_result(run(commands::project::save_timeline_file(
            arg(&args, "path")?,
            arg(&args, "timeline")?,
            arg(&args, "known_marker_ids")?,
        ))?)),
        "clips_save" => Ok(tool_result(run(commands::project::save_clips_file(
            arg(&args, "path")?,
            arg(&args, "clips")?,
        ))?)),
        "tracks_save" => Ok(tool_result(run(commands::tracks::save_tracks_file(
            arg(&args, "project_dir")?,
            arg(&args, "tracks")?,
        ))?)),
        "track_add" => Ok(tool_result(run(commands::tracks::add_track(
            arg(&args, "project_dir")?,
            arg(&args, "kind")?,
            arg(&args, "file")?,
            arg(&args, "name")?,
        ))?)),
        "track_delete" => Ok(tool_result(run(commands::tracks::delete_track(
            arg(&args, "project_dir")?,
            arg(&args, "track_id")?,
        ))?)),
        "track_status" => Ok(tool_result(run(commands::tracks::track_status(
            state,
            arg(&args, "project_dir")?,
            arg(&args, "track_id")?,
        ))?)),
        "track_process" => Ok(tool_result(run(tauri::async_runtime::block_on(
            commands::tracks::track_process(
                app.clone(),
                state,
                arg(&args, "project_dir")?,
                arg(&args, "track_id")?,
                arg(&args, "mode")?,
            ),
        ))?)),
        "track_cancel" => Ok(tool_result(run(tauri::async_runtime::block_on(
            commands::tracks::track_cancel(state),
        ))?)),
        "item_add" => Ok(tool_result(run(commands::tracks::add_overlay_item(
            arg(&args, "project_dir")?,
            arg(&args, "track_id")?,
            arg(&args, "kind")?,
            arg(&args, "source")?,
            arg(&args, "text")?,
            arg(&args, "start")?,
            arg(&args, "end")?,
        ))?)),
        "item_update" => Ok(tool_result(run(commands::tracks::update_overlay_item(
            arg(&args, "project_dir")?,
            arg(&args, "track_id")?,
            arg(&args, "item")?,
        ))?)),
        "item_delete" => Ok(tool_result(run(commands::tracks::delete_overlay_item(
            arg(&args, "project_dir")?,
            arg(&args, "track_id")?,
            arg(&args, "item_id")?,
        ))?)),
        "dynamic_status" => {
            let status = commands::dynamic::dynamic_status(state, arg(&args, "video_path")?);
            Ok(tool_result(
                serde_json::to_value(status).map_err(|e| e.to_string())?,
            ))
        }
        "dynamic_process" => Ok(tool_result(run(tauri::async_runtime::block_on(
            commands::dynamic::dynamic_process(app.clone(), state, arg(&args, "video_path")?),
        ))?)),
        "dynamic_cancel" => {
            commands::dynamic::dynamic_cancel(state);
            Ok(tool_result(json!({"ok": true})))
        }
        "highlights_generate" => Ok(tool_result(run(tauri::async_runtime::block_on(
            commands::highlights::highlights_generate(
                app.clone(),
                state,
                arg(&args, "video")?,
                arg(&args, "timeline")?,
            ),
        ))?)),
        "highlights_get" => Ok(tool_result(run(commands::highlights::load_highlights(
            arg(&args, "video")?,
        ))?)),
        "highlights_cancel" => {
            commands::highlights::highlights_cancel(state);
            Ok(tool_result(json!({"ok": true})))
        }
        "transcribe" => Ok(tool_result(run(tauri::async_runtime::block_on(
            commands::stt::transcribe(
                app.clone(),
                arg(&args, "video")?,
                arg(&args, "timeline")?,
                arg(&args, "language")?,
                arg(&args, "resume")?,
            ),
        ))?)),
        "transcribe_media" => Ok(tool_result(run(tauri::async_runtime::block_on(
            commands::stt::transcribe_media(
                app.clone(),
                arg(&args, "project_dir")?,
                arg(&args, "media_id")?,
                arg(&args, "language")?,
                arg(&args, "resume")?,
            ),
        ))?)),
        "transcript_patch_phrase" => Ok(tool_result(run(commands::stt::transcript_patch_phrase(
            arg(&args, "project_dir")?,
            arg(&args, "data_id")?,
            arg(&args, "segment_id")?,
            arg(&args, "text")?,
        ))?)),
        "transcript_delete_phrase" => {
            Ok(tool_result(run(commands::stt::transcript_delete_phrase(
                arg(&args, "project_dir")?,
                arg(&args, "data_id")?,
                arg(&args, "segment_id")?,
                arg(&args, "cut_video")?,
            ))?))
        }
        "transcribe_cancel" => {
            commands::stt::transcribe_cancel(state);
            Ok(tool_result(json!({"ok": true})))
        }
        "stt_models" => Ok(tool_result(run(commands::stt::stt_models())?)),
        "render_clips" => Ok(tool_result(run(tauri::async_runtime::block_on(
            commands::render::render_clips(
                app.clone(),
                state,
                arg(&args, "video_path")?,
                arg(&args, "clips")?,
                arg(&args, "watermark")?,
            ),
        ))?)),
        "render_full_video" => Ok(tool_result(run(tauri::async_runtime::block_on(
            commands::render::render_full_video(
                app.clone(),
                state,
                arg(&args, "video_path")?,
                arg(&args, "watermark")?,
            ),
        ))?)),
        "project_render" => Ok(tool_result(run(tauri::async_runtime::block_on(
            commands::render::project_render(
                app.clone(),
                state,
                arg(&args, "project_dir")?,
                arg(&args, "out_path")?,
            ),
        ))?)),
        "render_cancel" => {
            commands::render::cancel_render(state);
            Ok(tool_result(json!({"ok": true})))
        }
        "export_project" => Ok(tool_result(run(commands::project::export_project_to(
            arg(&args, "project_dir")?,
            arg(&args, "video_path")?,
            arg(&args, "dest").unwrap_or_default(),
        ))?)),
        "chat_overlay_open" => Ok(tool_result(run(commands::chat::chat_overlay_open(
            app.clone(),
        ))?)),
        "chat_overlay_close" => Ok(tool_result(run(commands::chat::chat_overlay_close(
            app.clone(),
        ))?)),
        "update_check" => Ok(tool_result(run(tauri::async_runtime::block_on(
            commands::update::update_check(state),
        ))?)),
        "window_snapshot" => window_snapshot(app).map(|b64| image_result(&b64)),
        "timeline_snapshot" => timeline_snapshot(app).map(|b64| image_result(&b64)),
        "window_eval" => window_eval(app, arg::<String>(&args, "js")?)
            .and_then(|text| serde_json::from_str(&text).map_err(|e| e.to_string()))
            .map(tool_result),
        _ => Err(format!("unknown tool: {name}")),
    }
}

#[cfg(target_os = "linux")]
fn window_snapshot(app: &AppHandle) -> Result<String, String> {
    use webkit2gtk::WebViewExt;

    let window = app
        .get_webview_window("main")
        .ok_or_else(|| "main window not found".to_string())?;
    let (tx, rx) = mpsc::channel::<Result<String, String>>();
    window
        .with_webview(move |wv| {
            let webview = wv.inner();
            webview.snapshot(
                webkit2gtk::SnapshotRegion::Visible,
                webkit2gtk::SnapshotOptions::NONE,
                webkit2gtk::gio::Cancellable::NONE,
                move |res| {
                    let out = match res {
                        Ok(surface) => {
                            let mut buf: Vec<u8> = Vec::new();
                            match surface.write_to_png(&mut buf) {
                                Ok(()) => Ok(base64::Engine::encode(
                                    &base64::engine::general_purpose::STANDARD,
                                    &buf,
                                )),
                                Err(e) => Err(e.to_string()),
                            }
                        }
                        Err(e) => Err(e.to_string()),
                    };
                    let _ = tx.send(out);
                },
            );
        })
        .map_err(|e| e.to_string())?;
    rx.recv_timeout(SNAPSHOT_TIMEOUT)
        .map_err(|_| "window snapshot timed out".to_string())?
}

#[cfg(not(target_os = "linux"))]
fn window_snapshot(_app: &AppHandle) -> Result<String, String> {
    Err("window_snapshot is available on Linux builds only".to_string())
}

#[cfg(target_os = "linux")]
fn window_eval(app: &AppHandle, js: String) -> Result<String, String> {
    use webkit2gtk::WebViewExt;

    let window = app
        .get_webview_window("main")
        .ok_or_else(|| "main window not found".to_string())?;
    let script = format!(
        "(function(){{ try {{ return JSON.stringify({{ value: (function(){{ {js} }})() ?? null }}); }} catch (e) {{ return JSON.stringify({{ error: String(e) }}); }} }})()"
    );
    let (tx, rx) = mpsc::channel::<Result<String, String>>();
    window
        .with_webview(move |wv| {
            let webview = wv.inner();
            webview.evaluate_javascript(
                &script,
                None,
                None,
                webkit2gtk::gio::Cancellable::NONE,
                move |res| {
                    let out = match res {
                        Ok(value) => Ok(value.to_string()),
                        Err(e) => Err(e.to_string()),
                    };
                    let _ = tx.send(out);
                },
            );
        })
        .map_err(|e| e.to_string())?;
    rx.recv_timeout(SNAPSHOT_TIMEOUT)
        .map_err(|_| "window eval timed out".to_string())?
}

#[cfg(not(target_os = "linux"))]
fn window_eval(_app: &AppHandle, _js: String) -> Result<String, String> {
    Err("window_eval is available on Linux builds only".to_string())
}

fn timeline_snapshot(app: &AppHandle) -> Result<String, String> {
    let (tx, rx) = mpsc::channel::<String>();
    *TIMELINE_SNAP.lock().map_err(|e| e.to_string())? = Some(tx);
    app.emit("mcp://timeline-snapshot", ())
        .map_err(|e| e.to_string())?;
    let data = rx
        .recv_timeout(SNAPSHOT_TIMEOUT)
        .map_err(|_| "timeline snapshot timed out".to_string())?;
    let b64 = data
        .split(',')
        .nth(1)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "timeline canvas is empty".to_string())?;
    Ok(b64.to_string())
}

#[tauri::command]
pub fn mcp_timeline_snapshot(data: String) {
    let tx = TIMELINE_SNAP.lock().ok().and_then(|mut g| g.take());
    if let Some(tx) = tx {
        let _ = tx.send(data);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tools_have_unique_names_and_schemas() {
        let list = tools();
        assert_eq!(list.len(), 64);
        let mut names: Vec<&str> = list.iter().map(|t| t["name"].as_str().unwrap()).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), 64);
        for t in &list {
            assert_eq!(t["inputSchema"]["type"], "object");
        }
    }

    #[test]
    fn rpc_initialize_and_tools_list() {
        let init = rpc_handle(
            None,
            &json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {}}),
        )
        .unwrap();
        assert_eq!(init["result"]["serverInfo"]["name"], "leet-video");
        let list = rpc_handle(
            None,
            &json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}),
        )
        .unwrap();
        assert_eq!(list["result"]["tools"][0]["name"], "app_status");
    }

    #[test]
    fn rpc_unknown_method_and_notification() {
        let err = rpc_handle(None, &json!({"jsonrpc": "2.0", "id": 3, "method": "nope"})).unwrap();
        assert_eq!(err["error"]["code"], -32601);
        assert!(rpc_handle(None, &json!({"jsonrpc": "2.0", "method": "initialized"})).is_none());
    }

    #[test]
    fn parse_request_body() {
        let raw = b"POST /mcp HTTP/1.1\r\nContent-Length: 2\r\n\r\n{}";
        let req = parse_request(raw).unwrap();
        assert_eq!(req.method, "POST");
        assert_eq!(req.path, "/mcp");
        assert_eq!(req.body, b"{}");
    }
}
