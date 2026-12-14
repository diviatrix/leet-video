use crate::*;

#[tauri::command]
pub async fn pick_file(kind: String) -> Result<Option<String>, AppError> {
    let mut dialog = rfd::AsyncFileDialog::new().set_title("Open");
    if kind == "video" {
        dialog = dialog.add_filter("Video", &["mp4", "mkv", "mov", "webm", "avi", "m4v", "flv"]);
    } else if kind == "audio" {
        dialog = dialog.add_filter(
            "Audio",
            &["mp3", "wav", "flac", "ogg", "m4a", "aac", "opus"],
        );
    } else if kind == "json" {
        dialog = dialog.add_filter("LeetVideo timeline", &["json"]);
    } else if kind == "image" {
        dialog = dialog.add_filter("Image", &["png", "jpg", "jpeg", "webp", "gif"]);
    }
    Ok(dialog
        .pick_file()
        .await
        .map(|f| f.path().to_string_lossy().into_owned()))
}

#[tauri::command]
pub async fn pick_save_file(name: String, ext: String) -> Result<Option<String>, AppError> {
    let ext = ext.trim_start_matches('.').to_string();
    Ok(rfd::AsyncFileDialog::new()
        .set_title("Export")
        .set_file_name(&name)
        .add_filter("Video", &[ext.as_str()])
        .save_file()
        .await
        .map(|f| f.path().to_string_lossy().into_owned()))
}

#[tauri::command]
pub async fn pick_folder() -> Result<Option<String>, AppError> {
    Ok(rfd::AsyncFileDialog::new()
        .set_title("Choose folder")
        .pick_folder()
        .await
        .map(|f| f.path().to_string_lossy().into_owned()))
}

#[tauri::command]
pub fn app_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

#[tauri::command]
pub fn open_folder(path: String) -> Result<(), AppError> {
    let p = PathBuf::from(&path);
    let is_file = p.is_file();
    let target = if is_file {
        p.parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| p.clone())
    } else {
        p.clone()
    };
    #[cfg(target_os = "windows")]
    let mut cmd = {
        let mut c = st_core::process::tool_command("explorer");
        if is_file {
            c.arg(format!("/select,{}", p.display()));
        } else {
            c.arg(&target);
        }
        c
    };
    #[cfg(not(target_os = "windows"))]
    let mut cmd = {
        let mut c = st_core::process::tool_command("xdg-open");
        c.arg(&target);
        c
    };
    cmd.spawn()
        .map_err(|e| format!("failed to open folder: {e}"))?;
    Ok(())
}

#[tauri::command]
pub fn tracker_status(state: State<AppState>) -> tracker::TrackerStatus {
    state.status.lock().unwrap().clone()
}

#[tauri::command]
pub fn hotkeys_supported() -> bool {
    st_hotkeys::support() != st_hotkeys::HotkeySupport::None
}
#[tauri::command]
pub fn get_startup_path() -> Option<String> {
    std::env::args()
        .nth(1)
        .filter(|a| std::path::Path::new(a).exists())
}

#[tauri::command]
pub fn log_error(message: String) {
    eprintln!("[ui-error] {message}");
}

#[tauri::command]
pub async fn obs_control(state: State<'_, AppState>, action: String) -> Result<(), AppError> {
    let client = { state.obs_client.lock().unwrap().clone() };
    let Some(client) = client else {
        return Err("OBS is not connected".into());
    };
    let request = match action.as_str() {
        "start_record" => "StartRecord",
        "stop_record" => "StopRecord",
        "start_stream" => "StartStream",
        "stop_stream" => "StopStream",
        other => return Err(format!("unknown OBS action: {other}").into()),
    };
    client.call(request, None).await.map(|_| ()).map_err(err)
}

#[tauri::command]
pub async fn stream_settings(state: State<'_, AppState>) -> Result<StreamSettingsInfo, AppError> {
    let client = { state.obs_client.lock().unwrap().clone() };
    let mut info = StreamSettingsInfo {
        connected: false,
        service: String::new(),
        server: String::new(),
        key_set: false,
        width: 0,
        height: 0,
        fps: 0.0,
        error: Some("OBS is not connected".into()),
    };
    let Some(client) = client else {
        return Ok(info);
    };
    info.connected = true;
    info.error = None;
    match client.call("GetStreamSettings", None).await {
        Ok(d) => {
            info.service = d["streamSettings"]["service"]
                .as_str()
                .unwrap_or_default()
                .to_string();
            info.server = d["streamSettings"]["server"]
                .as_str()
                .unwrap_or_default()
                .to_string();
            info.key_set = !d["streamSettings"]["key"]
                .as_str()
                .unwrap_or_default()
                .is_empty();
        }
        Err(e) => info.error = Some(e.to_string()),
    }
    if let Ok(d) = client.call("GetVideoSettings", None).await {
        info.width = d["baseWidth"].as_u64().unwrap_or(0) as u32;
        info.height = d["baseHeight"].as_u64().unwrap_or(0) as u32;
        let num = d["fpsNumerator"].as_f64().unwrap_or(0.0);
        let den = d["fpsDenominator"].as_f64().unwrap_or(1.0);
        info.fps = if den > 0.0 { num / den } else { 0.0 };
    }
    Ok(info)
}

#[tauri::command]
pub fn show_notification(app: AppHandle, title: String, body: String) {
    use tauri_plugin_notification::NotificationExt;
    let _ = app.notification().builder().title(title).body(body).show();
}
#[derive(Serialize)]
pub struct StreamSettingsInfo {
    pub connected: bool,
    pub service: String,
    pub server: String,
    pub key_set: bool,
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub error: Option<String>,
}
#[derive(Serialize)]
pub struct DepsStatus {
    pub ffmpeg: bool,
    pub ffmpeg_path: Option<String>,
    pub os: String,
    pub packaging: String,
    pub distro: String,
}

fn linux_distro_id() -> String {
    if cfg!(target_os = "linux") {
        if let Ok(text) = std::fs::read_to_string("/etc/os-release") {
            for line in text.lines() {
                if let Some(id) = line.strip_prefix("ID=") {
                    return id.trim().trim_matches('"').to_lowercase();
                }
            }
        }
    }
    String::new()
}
#[derive(Clone, Serialize)]
pub struct AudioDeviceDto {
    id: String,
    name: String,
}

#[tauri::command]
pub async fn audio_devices() -> Result<Vec<AudioDeviceDto>, AppError> {
    tauri::async_runtime::spawn_blocking(st_audio::list_devices)
        .await
        .map(|v| {
            v.into_iter()
                .map(|d| AudioDeviceDto {
                    id: d.id,
                    name: d.name,
                })
                .collect()
        })
        .map_err(err)
}

#[tauri::command]
pub fn deps_status() -> DepsStatus {
    let ffmpeg = st_export::find_ffmpeg().ok();
    DepsStatus {
        ffmpeg: ffmpeg.is_some(),
        ffmpeg_path: ffmpeg.map(|p| p.to_string_lossy().into_owned()),
        os: if cfg!(windows) {
            "windows"
        } else if cfg!(target_os = "linux") {
            "linux"
        } else {
            "other"
        }
        .into(),
        packaging: if std::env::var_os("APPIMAGE").is_some() {
            "appimage"
        } else {
            "other"
        }
        .into(),
        distro: linux_distro_id(),
    }
}

async fn run_tool(program: &str, args: &[String]) -> Result<(), AppError> {
    let mut cmd = tokio::process::Command::from(st_core::process::tool_command(program));
    let out = cmd
        .args(args)
        .stdin(std::process::Stdio::null())
        .output()
        .await
        .map_err(|e| format!("{program}: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "{program} failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        )
        .into());
    }
    Ok(())
}

fn find_file(dir: &Path, name: &str) -> Option<PathBuf> {
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else {
            continue;
        };
        for entry in rd.flatten() {
            let p = entry.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.file_name().map(|n| n == name).unwrap_or(false) {
                return Some(p);
            }
        }
    }
    None
}

#[tauri::command]
pub async fn install_ffmpeg(app: AppHandle) -> Result<String, AppError> {
    download_ffmpeg(app).await
}

pub(crate) async fn download_ffmpeg(app: AppHandle) -> Result<String, AppError> {
    let dir = st_core::app_data_dir().map_err(err)?.join("ffmpeg");
    std::fs::create_dir_all(&dir).map_err(err)?;
    let (archive, bins, mirrors): (&str, &[&str], &[&str]) = if cfg!(windows) {
        (
            "ffmpeg-release.zip",
            &["ffmpeg.exe", "ffprobe.exe"],
            FFMPEG_WIN_MIRRORS,
        )
    } else {
        (
            "ffmpeg-release.tar.xz",
            &["ffmpeg", "ffprobe"],
            FFMPEG_LINUX_MIRRORS,
        )
    };
    let archive_path = dir.join(archive);
    let archive_s = archive_path.to_string_lossy().into_owned();
    let dir_s = dir.to_string_lossy().into_owned();
    let mut errors: Vec<String> = Vec::new();
    for url in mirrors {
        let emit_app = app.clone();
        let downloaded = downloader::download(url, &archive_path, move |p| {
            let _ = emit_app.emit("ffmpeg-download", p);
        })
        .await;
        let extracted = match downloaded {
            Ok(()) => {
                run_tool(
                    "tar",
                    &["-xf".into(), archive_s.clone(), "-C".into(), dir_s.clone()],
                )
                .await
            }
            Err(e) => Err(e.into()),
        };
        match extracted {
            Ok(()) if find_file(&dir, bins[0]).is_some() => break,
            Ok(()) => errors.push(format!("{url}: {} not found in the archive", bins[0])),
            Err(e) => errors.push(format!("{url}: {e}")),
        }
    }
    for name in bins {
        let found = find_file(&dir, name)
            .ok_or_else(|| format!("{name} not found: {}", errors.join("; ")))?;
        let target = dir.join(name);
        if found != target {
            std::fs::rename(&found, &target).map_err(err)?;
        }
    }
    let _ = std::fs::remove_file(&archive_path);
    for entry in std::fs::read_dir(&dir).map_err(err)?.flatten() {
        if entry.path().is_dir() {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
    Ok(dir.join(bins[0]).to_string_lossy().into_owned())
}
