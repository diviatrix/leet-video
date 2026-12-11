mod downloader;
mod tracker;
mod updater;
use serde::Serialize;
use st_core::{
    self, config_path, load_or_create_config, resolve_project_files, save_json,
    save_timeline_merged, video_stem, Clip, ClipsFile, Config, FlagDef, FlagSetFile, Timeline,
};
use st_export::{clip_output_name, render_queue, unique_output_path, RenderJob, RenderProgress};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};
use uuid::Uuid;
pub struct AppState {
    pub config: Mutex<Config>,
    pub status: Mutex<tracker::TrackerStatus>,
    pub restart_tx: tokio::sync::mpsc::UnboundedSender<()>,
    pub render_cancel: Arc<AtomicBool>,
    pub render_busy: Mutex<bool>,
    pub dynamic_cancel: Arc<AtomicBool>,
    pub dynamic_busy: Mutex<bool>,
    pub highlight_cancel: Arc<AtomicBool>,
    pub transcribe_cancel: Arc<AtomicBool>,
    pub track_cancel: Arc<AtomicBool>,
    pub track_busy: Mutex<bool>,
    pub obs_client: Mutex<Option<st_obs::ObsClient>>,
    pub chat_task: Mutex<Option<tauri::async_runtime::JoinHandle<()>>>,
    pub chat_auto_opened: Mutex<bool>,
}
#[derive(Serialize)]
pub struct ProjectDto {
    pub video_path: Option<String>,
    pub timeline_path: String,
    pub timeline: Option<Timeline>,
    pub clips_path: String,
    pub clips: Option<ClipsFile>,
    pub project_dir: String,
    pub tracks_path: String,
    pub tracks: st_core::TracksFile,
    pub known_marker_ids: Vec<Uuid>,
}
#[derive(Serialize, Clone)]
pub struct RenderProgressDto {
    pub clip_index: usize,
    pub clip_count: usize,
    pub clip_name: String,
    pub seconds_done: f64,
    pub duration: f64,
}
#[derive(Serialize)]
pub struct RenderReportDto {
    pub outputs: Vec<String>,
    pub errors: Vec<(String, String)>,
    pub cancelled: bool,
}
#[tauri::command]
fn get_config(state: State<AppState>) -> Config {
    state.config.lock().unwrap().clone()
}
#[tauri::command]
fn save_config(state: State<AppState>, app: AppHandle, mut config: Config) -> Result<(), String> {
    let path = config_path().map_err(err)?;
    let mut current = state.config.lock().unwrap();
    config.update = current.update.clone();
    save_json(&path, &config).map_err(err)?;
    let chat = config.chat.clone();
    *current = config;
    drop(current);
    apply_chat_window(&app, &chat);
    let _ = state.restart_tx.send(());
    Ok(())
}
fn chat_monitor_size(app: &AppHandle) -> (f64, f64) {
    match app.primary_monitor() {
        Ok(Some(m)) => {
            let size = m.size();
            let scale = m.scale_factor();
            (
                f64::from(size.width) / scale,
                f64::from(size.height) / scale,
            )
        }
        _ => (1920.0, 1080.0),
    }
}
fn open_chat_window(app: &AppHandle, cfg: &st_core::ChatConfig) -> Result<(), String> {
    let (sw, sh) = chat_monitor_size(app);
    let x = cfg.x * sw;
    let y = cfg.y * sh;
    let w = (cfg.w * sw).max(160.0);
    let h = (cfg.h * sh).max(120.0);
    let apply = |win: &tauri::WebviewWindow| -> Result<(), String> {
        win.set_position(tauri::LogicalPosition::new(x, y))
            .map_err(err)?;
        win.set_size(tauri::LogicalSize::new(w, h)).map_err(err)?;
        Ok(())
    };
    if let Some(win) = app.get_webview_window("chat") {
        apply(&win)?;
        let _ = win.show();
        let _ = win.set_focus();
        return Ok(());
    }
    let win = tauri::webview::WebviewWindowBuilder::new(
        app,
        "chat",
        tauri::WebviewUrl::App("chat.html".into()),
    )
    .title("LeetVideo Chat")
    .inner_size(w, h)
    .position(x, y)
    .decorations(false)
    .transparent(true)
    .always_on_top(true)
    .resizable(true)
    .skip_taskbar(true)
    .build()
    .map_err(err)?;
    apply(&win)
}
fn close_chat_window(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("chat") {
        let _ = win.close();
    }
}
fn stop_chat(app: &AppHandle) {
    if let Some(task) = app.state::<AppState>().chat_task.lock().unwrap().take() {
        task.abort();
    }
}
fn start_chat(app: &AppHandle) -> Result<(), String> {
    let cfg = app.state::<AppState>().config.lock().unwrap().chat.clone();
    let channel = cfg.channel.trim().to_string();
    if channel.is_empty() {
        return Err("chat channel is empty".into());
    }
    stop_chat(app);
    let handle = tauri::async_runtime::spawn({
        let app = app.clone();
        async move {
            let (tx, mut rx) = tokio::sync::mpsc::channel::<st_chat::ChatMessage>(256);
            let runner = st_chat::run_chat(cfg.platform, channel, tx);
            tokio::pin!(runner);
            loop {
                tokio::select! {
                    res = &mut runner => {
                        if let Err(e) = res {
                            let _ = app.emit("chat-error", e.to_string());
                        }
                        break;
                    }
                    maybe = rx.recv() => match maybe {
                        Some(msg) => {
                            let _ = app.emit("chat-message", msg);
                        }
                        None => break,
                    },
                }
            }
        }
    });
    *app.state::<AppState>().chat_task.lock().unwrap() = Some(handle);
    Ok(())
}
fn apply_chat_window(app: &AppHandle, cfg: &st_core::ChatConfig) {
    if app.get_webview_window("chat").is_none() {
        return;
    }
    if let Err(e) = open_chat_window(app, cfg) {
        let _ = app.emit("chat-error", e);
    }
    if cfg.channel.trim().is_empty() {
        stop_chat(app);
    } else if let Err(e) = start_chat(app) {
        let _ = app.emit("chat-error", e);
    }
}
pub(crate) fn chat_stream_started(app: &AppHandle) -> Result<(), String> {
    let cfg = app.state::<AppState>().config.lock().unwrap().chat.clone();
    if !cfg.enabled {
        return Ok(());
    }
    if cfg.channel.trim().is_empty() {
        return Err("chat channel is empty".into());
    }
    open_chat_window(app, &cfg)?;
    start_chat(app)?;
    *app.state::<AppState>().chat_auto_opened.lock().unwrap() = true;
    Ok(())
}
pub(crate) fn chat_stream_stopped(app: &AppHandle) {
    let auto = std::mem::replace(
        &mut *app.state::<AppState>().chat_auto_opened.lock().unwrap(),
        false,
    );
    if auto {
        stop_chat(app);
        close_chat_window(app);
    }
}
#[tauri::command]
fn chat_overlay_open(app: AppHandle) -> Result<(), String> {
    let cfg = app.state::<AppState>().config.lock().unwrap().chat.clone();
    open_chat_window(&app, &cfg)?;
    if !cfg.channel.trim().is_empty() {
        start_chat(&app)?;
    }
    Ok(())
}
#[tauri::command]
fn chat_overlay_close(app: AppHandle) -> Result<(), String> {
    stop_chat(&app);
    close_chat_window(&app);
    *app.state::<AppState>().chat_auto_opened.lock().unwrap() = false;
    Ok(())
}
#[tauri::command]
async fn ai_check(settings: st_core::AiConfig) -> Result<String, String> {
    let client = st_ai::AiClient::new(settings).map_err(err)?;
    client.check().await.map_err(err)
}
#[tauri::command]
async fn ai_models(settings: st_core::AiConfig) -> Result<Vec<st_ai::AiModel>, String> {
    let client = st_ai::AiClient::new(settings).map_err(err)?;
    client.models().await.map_err(err)
}

#[derive(Serialize, Clone)]
struct TranscribeProgress {
    stage: String,
    done: u32,
    total: u32,
    percent: u32,
}

fn emit_progress(app: &AppHandle, stage: &str, done: u32, total: u32, percent: u32) {
    let _ = app.emit(
        "transcribe-progress",
        TranscribeProgress {
            stage: stage.to_string(),
            done,
            total,
            percent,
        },
    );
}

struct TmpDir(PathBuf);

impl Drop for TmpDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn stderr_tail(out: &std::process::Output) -> String {
    let err = String::from_utf8_lossy(&out.stderr);
    let lines: Vec<&str> = err.lines().filter(|l| !l.trim().is_empty()).collect();
    lines[lines.len().saturating_sub(4)..].join("\n")
}

async fn run_cmd(cmd: &Path, args: &[&str]) -> Result<(), String> {
    let cmd = cmd.to_path_buf();
    let args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
    tauri::async_runtime::spawn_blocking(move || {
        let out = std::process::Command::new(cmd)
            .args(&args)
            .output()
            .map_err(|e| e.to_string())?;
        if out.status.success() {
            Ok(())
        } else {
            Err(format!(
                "command failed (exit {}): {}",
                out.status.code().unwrap_or(-1),
                stderr_tail(&out)
            ))
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

async fn probe_has_audio(ffprobe: &Path, media: &Path) -> Result<bool, String> {
    let ffprobe = ffprobe.to_path_buf();
    let media = media.to_path_buf();
    tauri::async_runtime::spawn_blocking(move || {
        let out = std::process::Command::new(&ffprobe)
            .args([
                "-v",
                "error",
                "-select_streams",
                "a",
                "-show_entries",
                "stream=codec_type",
                "-of",
                "csv=p=0",
            ])
            .arg(&media)
            .output()
            .map_err(|e| e.to_string())?;
        if !out.status.success() {
            return Err(format!(
                "ffprobe failed (exit {}): {}",
                out.status.code().unwrap_or(-1),
                stderr_tail(&out)
            ));
        }
        Ok(!String::from_utf8_lossy(&out.stdout).trim().is_empty())
    })
    .await
    .map_err(|e| e.to_string())?
}

async fn probe_duration(ffprobe: &Path, media: &Path) -> Result<f64, String> {
    let ffprobe = ffprobe.to_path_buf();
    let media = media.to_path_buf();
    tauri::async_runtime::spawn_blocking(move || {
        let out = std::process::Command::new(ffprobe)
            .args([
                "-v",
                "error",
                "-show_entries",
                "format=duration",
                "-of",
                "csv=p=0",
            ])
            .arg(&media)
            .output()
            .map_err(|e| e.to_string())?;
        if !out.status.success() {
            return Err(format!(
                "ffprobe failed (exit {}): {}",
                out.status.code().unwrap_or(-1),
                stderr_tail(&out)
            ));
        }
        Ok(String::from_utf8_lossy(&out.stdout)
            .trim()
            .parse::<f64>()
            .unwrap_or(0.0))
    })
    .await
    .map_err(|e| e.to_string())?
}

fn transcript_for(timeline: &str) -> PathBuf {
    st_core::transcript_path_for_timeline(Path::new(timeline))
}

#[tauri::command]
async fn transcribe(
    app: AppHandle,
    video: String,
    timeline: String,
    language: String,
    resume: bool,
) -> Result<String, String> {
    emit_progress(&app, "load", 0, 1, 0);
    app.state::<AppState>()
        .transcribe_cancel
        .store(false, Ordering::SeqCst);
    let settings = app.state::<AppState>().config.lock().unwrap().clone();
    let engine = settings.stt.engine;
    if engine == st_core::SttEngine::None {
        return Err("select a speech recognition engine in Settings → AI".into());
    }
    let ai_client = match engine {
        st_core::SttEngine::Ai => Some(st_ai::AiClient::new(settings.ai.clone()).map_err(err)?),
        _ => None,
    };
    let local_model = match engine {
        st_core::SttEngine::Local => {
            let model = st_stt::catalog::model_by_id(&settings.stt.model)
                .ok_or_else(|| format!("unknown model: {}", settings.stt.model))?;
            let dir = st_core::models_dir().map_err(err)?;
            if !st_stt::catalog::is_installed(&dir, model) {
                return Err(format!(
                    "model not downloaded: {} (Settings → AI)",
                    model.name
                ));
            }
            Some((model, dir))
        }
        _ => None,
    };
    let ffmpeg = st_export::find_ffmpeg().map_err(err)?;
    let ffprobe = st_export::find_ffprobe().map_err(err)?;

    let tmp = TmpDir(std::env::temp_dir().join(format!("st-transcribe-{}", std::process::id())));
    std::fs::create_dir_all(&tmp.0).map_err(err)?;
    let wav = tmp.0.join("audio.wav");
    let video = PathBuf::from(video);
    if !video.is_file() {
        return Err(format!("video not found: {}", video.display()));
    }
    if !probe_has_audio(&ffprobe, &video).await.unwrap_or(true) {
        return Err("video has no audio stream".into());
    }
    emit_progress(&app, "extract", 0, 1, 5);
    run_cmd(
        &ffmpeg,
        &[
            "-y",
            "-i",
            video.to_str().unwrap_or_default(),
            "-ac",
            "1",
            "-ar",
            "16000",
            "-f",
            "wav",
            wav.to_str().unwrap_or_default(),
        ],
    )
    .await?;

    let duration = probe_duration(&ffprobe, &wav).await.unwrap_or(0.0);
    if duration <= 0.0 {
        return Err("could not read audio duration".into());
    }

    let pause = settings.stt.pause_secs;
    let samples = st_stt::wav::pcm16_mono_16k(&wav).map_err(err)?;
    let phrases = st_stt::phrases::detect_phrases(&samples, pause);
    if phrases.is_empty() {
        return Err("no speech detected in the audio".into());
    }
    let out_path = transcript_for(&timeline);
    let mut transcript = if resume {
        st_core::load_transcript(&out_path)
            .ok()
            .flatten()
            .unwrap_or_else(|| st_core::TranscriptFile::new(language.clone()))
    } else {
        st_core::TranscriptFile::new(language.clone())
    };
    let start_idx = if resume {
        phrases
            .iter()
            .position(|(_, e)| *e > transcript.transcribed_secs + 0.01)
            .unwrap_or(phrases.len())
    } else {
        0
    };
    emit_progress(
        &app,
        "transcribe",
        start_idx as u32,
        phrases.len() as u32,
        10,
    );
    let rate = st_stt::wav::RATE as f64;
    if let Some((model, models_dir)) = local_model {
        let app2 = app.clone();
        let cancel = app.state::<AppState>().transcribe_cancel.clone();
        let out2 = out_path.clone();
        let language2 = language.clone();
        tauri::async_runtime::spawn_blocking(move || -> Result<(), String> {
            let transcriber =
                st_stt::Transcriber::load(model, &models_dir, st_stt::default_threads())
                    .map_err(err)?;
            for (i, (start, end)) in phrases.iter().enumerate().skip(start_idx) {
                if cancel.load(Ordering::SeqCst) {
                    emit_progress(
                        &app2,
                        "stopped",
                        i as u32,
                        phrases.len() as u32,
                        10 + (90 * i as u32 / phrases.len() as u32),
                    );
                    st_core::save_transcript(&out2, &transcript).map_err(err)?;
                    return Ok(());
                }
                let s = (*start * rate) as usize;
                let e = (*end * rate) as usize;
                let segs = transcriber
                    .transcribe(&samples[s..e.min(samples.len())], &language2)
                    .map_err(err)?;
                transcript.push_chunk(*start, segs);
                transcript.transcribed_secs = *end;
                st_core::save_transcript(&out2, &transcript).map_err(err)?;
                emit_progress(
                    &app2,
                    "transcribe",
                    (i + 1) as u32,
                    phrases.len() as u32,
                    10 + (90 * (i + 1) as u32 / phrases.len() as u32),
                );
            }
            transcript.transcribed_secs = duration;
            transcript.finish();
            st_core::save_transcript(&out2, &transcript).map_err(err)?;
            Ok(())
        })
        .await
        .map_err(|e| e.to_string())??;
        return Ok(out_path.to_string_lossy().into_owned());
    }
    let client = ai_client.unwrap();
    for (i, (start, end)) in phrases.iter().enumerate().skip(start_idx) {
        if app
            .state::<AppState>()
            .transcribe_cancel
            .load(Ordering::SeqCst)
        {
            emit_progress(
                &app,
                "stopped",
                i as u32,
                phrases.len() as u32,
                10 + (90 * i as u32 / phrases.len() as u32),
            );
            st_core::save_transcript(&out_path, &transcript).map_err(err)?;
            return Ok(out_path.to_string_lossy().into_owned());
        }
        let s = (*start * rate) as usize;
        let e = (*end * rate) as usize;
        let slice_wav = tmp.0.join(format!("phrase-{i}.wav"));
        st_stt::wav::write_pcm16_mono_16k(&slice_wav, &samples[s..e.min(samples.len())])
            .map_err(err)?;
        let segs = client
            .transcribe(&slice_wav, &language)
            .await
            .map_err(err)?
            .segments;
        transcript.push_chunk(*start, segs);
        transcript.transcribed_secs = *end;
        st_core::save_transcript(&out_path, &transcript).map_err(err)?;
        emit_progress(
            &app,
            "transcribe",
            (i + 1) as u32,
            phrases.len() as u32,
            10 + (90 * (i + 1) as u32 / phrases.len() as u32),
        );
    }
    transcript.transcribed_secs = duration;
    transcript.finish();
    st_core::save_transcript(&out_path, &transcript).map_err(err)?;
    Ok(out_path.to_string_lossy().into_owned())
}

#[tauri::command]
fn load_transcript(timeline: String) -> Result<Option<st_core::TranscriptFile>, String> {
    let path = transcript_for(&timeline);
    st_core::load_transcript(&path).map_err(err)
}

#[derive(Serialize, Clone)]
struct SttModelStatus {
    id: String,
    name: String,
    family: String,
    filename: String,
    size_mb: u32,
    downloaded: bool,
}

#[tauri::command]
fn stt_models() -> Result<Vec<SttModelStatus>, String> {
    let dir = st_core::models_dir().map_err(err)?;
    Ok(st_stt::catalog::MODELS
        .iter()
        .map(|m| SttModelStatus {
            id: m.id.to_string(),
            name: m.name.to_string(),
            family: m.family.label().to_string(),
            filename: m.files[0].name.to_string(),
            size_mb: m.total_size_mb(),
            downloaded: st_stt::catalog::is_installed(&dir, m),
        })
        .collect())
}

#[tauri::command]
fn stt_models_dir() -> Result<String, String> {
    let dir = st_core::models_dir().map_err(err)?;
    Ok(dir.to_string_lossy().into_owned())
}

#[derive(Serialize, Clone)]
struct SttDownloadProgress {
    id: String,
    received: u64,
    total: u64,
}

#[tauri::command]
async fn stt_download(app: AppHandle, id: String) -> Result<String, String> {
    let model = st_stt::catalog::model_by_id(&id).ok_or_else(|| format!("unknown model: {id}"))?;
    let dir = st_core::models_dir().map_err(err)?;
    std::fs::create_dir_all(&dir).map_err(err)?;
    let total_all: u64 = model.files.iter().map(|f| f.size_mb as u64).sum::<u64>() * 1_000_000;
    let mut done_all: u64 = 0;
    let mut last_dest = dir.clone();
    for f in model.files {
        let dest = st_stt::catalog::file_path(&dir, model, f);
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent).map_err(err)?;
        }
        if dest.is_file() {
            done_all += f.size_mb as u64 * 1_000_000;
            last_dest = dest;
            continue;
        }
        let emit_app = app.clone();
        let emit_id = id.clone();
        let base = done_all;
        downloader::download(f.url, &dest, move |p| {
            let _ = emit_app.emit(
                "stt-download",
                SttDownloadProgress {
                    id: emit_id.clone(),
                    received: base + p.received,
                    total: total_all,
                },
            );
        })
        .await?;
        done_all += f.size_mb as u64 * 1_000_000;
        last_dest = dest;
    }
    Ok(last_dest.to_string_lossy().into_owned())
}

#[tauri::command]
fn stt_delete(id: String) -> Result<(), String> {
    let model = st_stt::catalog::model_by_id(&id).ok_or_else(|| format!("unknown model: {id}"))?;
    let dir = st_core::models_dir().map_err(err)?;
    st_stt::catalog::remove(&dir, model).map_err(err)
}
#[tauri::command]
async fn pick_file(kind: String) -> Result<Option<String>, String> {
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
async fn pick_folder() -> Result<Option<String>, String> {
    Ok(rfd::AsyncFileDialog::new()
        .set_title("Choose folder")
        .pick_folder()
        .await
        .map(|f| f.path().to_string_lossy().into_owned()))
}
#[tauri::command]
fn app_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}
#[tauri::command]
async fn update_check(state: State<'_, AppState>) -> Result<Option<updater::UpdateInfo>, String> {
    let channel = state.config.lock().unwrap().update.channel;
    updater::check(channel, env!("CARGO_PKG_VERSION")).await
}
#[tauri::command]
fn update_set_channel(state: State<'_, AppState>, channel: String) -> Result<(), String> {
    let ch = match channel.as_str() {
        "release" => st_core::UpdateChannel::Release,
        "beta" => st_core::UpdateChannel::Beta,
        other => return Err(format!("unknown update channel: {other}")),
    };
    let path = config_path().map_err(err)?;
    let mut cfg = state.config.lock().unwrap();
    cfg.update.channel = ch;
    save_json(&path, &*cfg).map_err(err)
}
#[tauri::command]
async fn update_install(
    app: AppHandle,
    state: State<'_, AppState>,
    version: String,
) -> Result<(), String> {
    let channel = state.config.lock().unwrap().update.channel;
    let packaging = updater::packaging()?;
    updater::install(app, channel, env!("CARGO_PKG_VERSION"), &version, packaging).await
}
#[tauri::command]
async fn import_flags() -> Result<Option<FlagSetFile>, String> {
    let Some(file) = rfd::AsyncFileDialog::new()
        .set_title("Import flags")
        .add_filter("LeetVideo flag set", &["json"])
        .pick_file()
        .await
    else {
        return Ok(None);
    };
    let text = std::fs::read_to_string(file.path()).map_err(|e| e.to_string())?;
    let set: FlagSetFile = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    set.validate()?;
    Ok(Some(set))
}
#[tauri::command]
async fn export_flags(flags: Vec<FlagDef>) -> Result<Option<String>, String> {
    let set = FlagSetFile::from_flags(flags);
    set.validate()?;
    let text = serde_json::to_string_pretty(&set).map_err(|e| e.to_string())?;
    let Some(file) = rfd::AsyncFileDialog::new()
        .set_title("Export flags")
        .set_file_name("flags.json")
        .add_filter("LeetVideo flag set", &["json"])
        .save_file()
        .await
    else {
        return Ok(None);
    };
    std::fs::write(file.path(), text).map_err(|e| e.to_string())?;
    Ok(Some(file.path().to_string_lossy().into_owned()))
}
#[tauri::command]
fn open_folder(path: String) -> Result<(), String> {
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
fn load_project(path: String) -> Result<ProjectDto, String> {
    let p = PathBuf::from(&path);
    let is_json = p
        .extension()
        .map(|e| e.eq_ignore_ascii_case("json"))
        .unwrap_or(false);
    if is_json {
        return load_json_project(&p);
    }
    load_video_project(&p)
}
fn load_video_project(video: &Path) -> Result<ProjectDto, String> {
    let files = resolve_project_files(video).map_err(err)?;
    let timeline_path = files
        .timeline
        .clone()
        .unwrap_or_else(|| st_core::timeline_path(&files.dir));
    let clips_path = files
        .clips
        .clone()
        .unwrap_or_else(|| st_core::clips_path(&files.dir));
    let timeline = st_core::load_timeline(&timeline_path).map_err(err)?;
    let clips = st_core::load_clips(&clips_path).map_err(err)?;
    let video_file = video
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let tracks_path = st_core::tracks_path(&files.dir);
    let tracks = st_core::load_tracks_or_create(&files.dir, &video_file).map_err(err)?;
    Ok(ProjectDto {
        known_marker_ids: timeline
            .as_ref()
            .map(|tl| tl.markers.iter().map(|m| m.id).collect())
            .unwrap_or_default(),
        video_path: Some(video.to_string_lossy().into_owned()),
        timeline_path: timeline_path.to_string_lossy().into_owned(),
        timeline,
        clips_path: clips_path.to_string_lossy().into_owned(),
        clips,
        project_dir: files.dir.to_string_lossy().into_owned(),
        tracks_path: tracks_path.to_string_lossy().into_owned(),
        tracks,
    })
}
fn load_json_project(p: &Path) -> Result<ProjectDto, String> {
    let timeline = st_core::load_timeline(p).map_err(err)?;
    let dir = p
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    let is_project = p
        .file_name()
        .map(|name| name == st_core::TIMELINE_FILE)
        .unwrap_or(false)
        || st_core::manifest_path(&dir).exists();
    let video_name = st_core::load_manifest(&dir)
        .map_err(err)?
        .map(|manifest| manifest.video_file)
        .filter(|name| !name.is_empty())
        .or_else(|| {
            timeline
                .as_ref()
                .and_then(|tl| tl.source.video_file.clone())
        });
    let video_path = video_name.clone().and_then(|name| {
        let mut candidates = vec![dir.join(&name)];
        if let Some(parent) = dir.parent() {
            candidates.push(parent.join(&name));
        }
        candidates.into_iter().find(|candidate| candidate.exists())
    });
    if let Some(video) = video_path {
        return load_video_project(&video);
    }
    let clips_path = if is_project {
        st_core::clips_path(&dir)
    } else {
        let stem = p
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        dir.join(format!("{stem}.clips.json"))
    };
    let clips = st_core::load_clips(&clips_path).map_err(err)?;
    let tracks_path = st_core::tracks_path(&dir);
    let tracks =
        st_core::load_tracks_or_create(&dir, &video_name.unwrap_or_default()).map_err(err)?;
    Ok(ProjectDto {
        known_marker_ids: timeline
            .as_ref()
            .map(|tl| tl.markers.iter().map(|m| m.id).collect())
            .unwrap_or_default(),
        video_path: None,
        timeline_path: p.to_string_lossy().into_owned(),
        timeline,
        clips_path: clips_path.to_string_lossy().into_owned(),
        clips,
        project_dir: dir.to_string_lossy().into_owned(),
        tracks_path: tracks_path.to_string_lossy().into_owned(),
        tracks,
    })
}
#[tauri::command]
fn save_timeline_file(
    path: String,
    timeline: Timeline,
    known_marker_ids: Vec<Uuid>,
) -> Result<Timeline, String> {
    let known: HashSet<Uuid> = known_marker_ids.into_iter().collect();
    save_timeline_merged(Path::new(&path), &timeline, &known).map_err(err)
}
#[tauri::command]
fn load_timeline_file(path: String) -> Result<Option<Timeline>, String> {
    st_core::load_timeline(Path::new(&path)).map_err(err)
}
#[tauri::command]
fn save_clips_file(path: String, clips: ClipsFile) -> Result<(), String> {
    st_core::save_clips(Path::new(&path), &clips).map_err(err)
}
#[tauri::command]
fn tracker_status(state: State<AppState>) -> tracker::TrackerStatus {
    state.status.lock().unwrap().clone()
}
#[tauri::command]
fn hotkeys_supported() -> bool {
    st_hotkeys::support() != st_hotkeys::HotkeySupport::None
}
#[derive(Debug, Clone, serde::Deserialize)]
struct WatermarkArg {
    image: String,
    x: u32,
    y: u32,
    w: u32,
    opacity: f64,
}
impl From<WatermarkArg> for st_export::WatermarkJob {
    fn from(a: WatermarkArg) -> Self {
        st_export::WatermarkJob {
            image: PathBuf::from(a.image),
            x: a.x,
            y: a.y,
            w: a.w,
            opacity: a.opacity,
        }
    }
}
#[tauri::command]
async fn render_clips(
    app: AppHandle,
    state: State<'_, AppState>,
    video_path: String,
    clips: Vec<Clip>,
    watermark: Option<WatermarkArg>,
) -> Result<RenderReportDto, String> {
    {
        let mut busy = state.render_busy.lock().unwrap();
        if *busy {
            return Err("render already running".into());
        }
        *busy = true;
    }
    state.render_cancel.store(false, Ordering::SeqCst);
    let result = render_clips_inner(app, state.inner(), video_path, clips, watermark).await;
    *state.render_busy.lock().unwrap() = false;
    result
}
async fn ensure_ffmpeg(app: &AppHandle) -> Result<(), String> {
    if st_export::find_ffmpeg().is_err() {
        #[derive(Clone, Serialize)]
        struct Notice {
            key: String,
            args: Vec<String>,
        }
        let _ = app.emit(
            "tracker-notice",
            Notice {
                key: "ffmpeg_downloading".into(),
                args: Vec::new(),
            },
        );
        let path = download_ffmpeg(app.clone()).await?;
        let _ = app.emit(
            "tracker-notice",
            Notice {
                key: "ffmpeg_installed".into(),
                args: vec![path],
            },
        );
    }
    Ok(())
}
fn track_layers(
    project_dir: &Path,
) -> (
    Vec<PathBuf>,
    Vec<st_export::VideoLayer>,
    Vec<st_core::TrackItem>,
) {
    let Some(tracks) = st_core::load_tracks(project_dir).ok().flatten() else {
        return (Vec::new(), Vec::new(), Vec::new());
    };
    let mut audio = Vec::new();
    let mut video = Vec::new();
    let mut items = Vec::new();
    for (i, track) in tracks.tracks.into_iter().enumerate() {
        if track.muted {
            continue;
        }
        for mut item in track.items {
            item.source = track_media(project_dir, &item.source)
                .to_string_lossy()
                .into_owned();
            items.push(item);
        }
        if i == 0 || track.file.trim().is_empty() {
            continue;
        }
        let media = track_media(project_dir, &track.file);
        if !media.exists() {
            continue;
        }
        match track.kind {
            st_core::TrackKind::Audio => audio.push(media),
            st_core::TrackKind::Video => video.push(st_export::VideoLayer {
                path: media,
                crop: track.crop,
            }),
        }
    }
    (audio, video, items)
}
async fn render_clips_inner(
    app: AppHandle,
    state: &AppState,
    video_path: String,
    clips: Vec<Clip>,
    watermark: Option<WatermarkArg>,
) -> Result<RenderReportDto, String> {
    let input = PathBuf::from(&video_path);
    if !input.exists() {
        return Err(format!("video file not found: {video_path}"));
    }
    let settings = state.config.lock().unwrap().export.clone();
    let stem = video_stem(&input);
    let subtitles = if settings.subtitles.enabled {
        st_core::load_transcript(&st_core::transcript_path(&st_core::project_dir(&input)))
            .map_err(err)?
            .map(|file| file.segments)
            .unwrap_or_default()
    } else {
        Vec::new()
    };
    let project_dir = st_core::project_dir(&input);
    let (audio_layers, video_layers, items) = track_layers(&project_dir);
    let events: Vec<f64> = st_core::load_timeline(&st_core::timeline_path(&project_dir))
        .map_err(err)?
        .map(|t| t.markers.into_iter().map(|m| m.t).collect())
        .unwrap_or_default();
    let out_dir = if settings.dir.trim().is_empty() {
        input
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .join("clips")
    } else {
        PathBuf::from(&settings.dir)
    };
    std::fs::create_dir_all(&out_dir).map_err(err)?;
    ensure_ffmpeg(&app).await?;
    let mut taken = HashSet::new();
    let mut jobs = Vec::new();
    for clip in clips.iter().filter(|c| c.enabled) {
        let name = clip_output_name(&stem, clip, settings.container);
        let output = unique_output_path(&out_dir, &name, &mut taken);
        jobs.push(RenderJob {
            input: input.clone(),
            output,
            clip: clip.clone(),
            settings: settings.clone(),
            subtitles: subtitles.clone(),
            audio_layers: audio_layers.clone(),
            video_layers: video_layers.clone(),
            watermark: watermark.clone().map(Into::into),
            items: items.clone(),
            events: events.clone(),
        });
    }
    if jobs.is_empty() {
        return Ok(RenderReportDto {
            outputs: Vec::new(),
            errors: Vec::new(),
            cancelled: false,
        });
    }
    let cancel = state.render_cancel.clone();
    let progress = {
        let app = app.clone();
        move |p: RenderProgress| {
            let _ = app.emit(
                "render-progress",
                RenderProgressDto {
                    clip_index: p.clip_index,
                    clip_count: p.clip_count,
                    clip_name: p.clip_name.clone(),
                    seconds_done: p.seconds_done,
                    duration: p.duration,
                },
            );
        }
    };
    let report = render_queue(jobs, cancel, &progress)
        .await
        .map_err(|e| e.to_string())?;
    Ok(RenderReportDto {
        outputs: report
            .outputs
            .iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect(),
        errors: report.errors,
        cancelled: report.cancelled,
    })
}
#[tauri::command]
async fn render_full_video(
    app: AppHandle,
    state: State<'_, AppState>,
    video_path: String,
    watermark: Option<WatermarkArg>,
) -> Result<RenderReportDto, String> {
    {
        let mut busy = state.render_busy.lock().unwrap();
        if *busy {
            return Err("render already running".into());
        }
        *busy = true;
    }
    state.render_cancel.store(false, Ordering::SeqCst);
    let result = render_full_video_inner(app, state.inner(), video_path, watermark).await;
    *state.render_busy.lock().unwrap() = false;
    result
}
async fn render_full_video_inner(
    app: AppHandle,
    state: &AppState,
    video_path: String,
    watermark: Option<WatermarkArg>,
) -> Result<RenderReportDto, String> {
    let input = PathBuf::from(&video_path);
    if !input.exists() {
        return Err(format!("video file not found: {video_path}"));
    }
    let settings = state.config.lock().unwrap().export.clone();
    let stem = video_stem(&input);
    let out_dir = if settings.dir.trim().is_empty() {
        input
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .join("clips")
    } else {
        PathBuf::from(&settings.dir)
    };
    std::fs::create_dir_all(&out_dir).map_err(err)?;
    ensure_ffmpeg(&app).await?;
    let duration = st_export::probe_duration_secs(&input)
        .await
        .ok_or_else(|| "cannot detect the video duration".to_string())?;
    let clip = Clip::new("full", 0.0, duration);
    let subtitles = if settings.subtitles.enabled {
        st_core::load_transcript(&st_core::transcript_path(&st_core::project_dir(&input)))
            .map_err(err)?
            .map(|file| file.segments)
            .unwrap_or_default()
    } else {
        Vec::new()
    };
    let (audio_layers, video_layers, items) = track_layers(&st_core::project_dir(&input));
    let events: Vec<f64> =
        st_core::load_timeline(&st_core::timeline_path(&st_core::project_dir(&input)))
            .map_err(err)?
            .map(|t| t.markers.into_iter().map(|m| m.t).collect())
            .unwrap_or_default();
    let mut taken = HashSet::new();
    let name = clip_output_name(&stem, &clip, settings.container);
    let output = unique_output_path(&out_dir, &name, &mut taken);
    let jobs = vec![RenderJob {
        input,
        output,
        clip,
        settings,
        subtitles,
        audio_layers,
        video_layers,
        watermark: watermark.map(Into::into),
        items,
        events,
    }];
    let cancel = state.render_cancel.clone();
    let progress = {
        let app = app.clone();
        move |p: RenderProgress| {
            let _ = app.emit(
                "render-progress",
                RenderProgressDto {
                    clip_index: p.clip_index,
                    clip_count: p.clip_count,
                    clip_name: p.clip_name.clone(),
                    seconds_done: p.seconds_done,
                    duration: p.duration,
                },
            );
        }
    };
    let report = render_queue(jobs, cancel, &progress)
        .await
        .map_err(|e| e.to_string())?;
    Ok(RenderReportDto {
        outputs: report
            .outputs
            .iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect(),
        errors: report.errors,
        cancelled: report.cancelled,
    })
}
fn project_archive_name(video: &Path) -> String {
    format!("{}-project.tar.gz", video_stem(video))
}
#[tauri::command]
async fn export_project(project_dir: String, video_path: String) -> Result<Option<String>, String> {
    let dir = PathBuf::from(&project_dir);
    let video = PathBuf::from(&video_path);
    let Some(file) = rfd::AsyncFileDialog::new()
        .set_title("Export project")
        .set_file_name(project_archive_name(&video))
        .add_filter("Project archive", &["tar.gz", "tgz"])
        .save_file()
        .await
    else {
        return Ok(None);
    };
    let dest = file.path().to_path_buf();
    let video_name = video
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let stem_name = dir
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut builder = tar::Builder::new(flate2::write::GzEncoder::new(
        std::fs::File::create(&dest).map_err(err)?,
        flate2::Compression::fast(),
    ));
    builder
        .append_path_with_name(&video, &video_name)
        .map_err(err)?;
    let mut archived: Vec<String> = vec![video_name.clone()];
    let tracks = st_core::load_tracks(&dir).ok().flatten();
    if let Some(tracks) = &tracks {
        for track in tracks.tracks.iter().skip(1) {
            if track.file.trim().is_empty() {
                continue;
            }
            let media = track_media(&dir, &track.file);
            if !media.exists() {
                continue;
            }
            let base = media
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            if base.is_empty() || archived.contains(&base) {
                continue;
            }
            builder.append_path_with_name(&media, &base).map_err(err)?;
            archived.push(base);
        }
    }
    for name in [
        st_core::PROJECT_MANIFEST_FILE,
        st_core::TIMELINE_FILE,
        st_core::CLIPS_FILE,
        st_core::TRANSCRIPT_FILE,
        st_core::HIGHLIGHTS_FILE,
    ] {
        let path = dir.join(name);
        if path.exists() {
            builder
                .append_path_with_name(&path, format!("{stem_name}/{name}"))
                .map_err(err)?;
        }
    }
    let assets = st_core::assets_dir(&dir);
    if assets.is_dir() {
        for entry in std::fs::read_dir(&assets).map_err(err)? {
            let entry = entry.map_err(err)?;
            if !entry.file_type().map_err(err)?.is_file() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            builder
                .append_path_with_name(entry.path(), format!("{stem_name}/assets/{name}"))
                .map_err(err)?;
        }
    }
    if let Some(mut tracks) = tracks {
        for track in &mut tracks.tracks {
            if !track.file.trim().is_empty() {
                track.file = Path::new(&track.file)
                    .file_name()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| track.file.clone());
            }
        }
        let data = serde_json::to_vec_pretty(&tracks).map_err(err)?;
        let mut header = tar::Header::new_gnu();
        header.set_size(data.len() as u64);
        header.set_mode(0o644);
        builder
            .append_data(
                &mut header,
                format!("{stem_name}/tracks.json"),
                data.as_slice(),
            )
            .map_err(err)?;
    }
    builder.into_inner().map_err(err)?.finish().map_err(err)?;
    Ok(Some(dest.to_string_lossy().into_owned()))
}
fn extract_project(archive: &Path, target: &Path) -> Result<String, String> {
    let file = std::fs::File::open(archive).map_err(err)?;
    let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(file));
    let mut stem_name: Option<String> = None;
    for entry in tar.entries().map_err(err)? {
        let mut entry = entry.map_err(err)?;
        let path = entry.path().map_err(err)?.into_owned();
        let mut parts = path.components();
        let first = parts
            .next()
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .unwrap_or_default();
        let second = parts.next();
        if parts.next().is_none()
            && second
                .map(|c| c.as_os_str() == std::ffi::OsStr::new(st_core::PROJECT_MANIFEST_FILE))
                .unwrap_or(false)
        {
            stem_name = Some(first);
        }
        entry.unpack_in(target).map_err(err)?;
    }
    let stem_name = stem_name.ok_or_else(|| "project.json not found in the archive".to_string())?;
    let manifest = st_core::load_manifest(&target.join(&stem_name))
        .map_err(err)?
        .ok_or_else(|| "the project manifest is empty".to_string())?;
    let video = target.join(&manifest.video_file);
    if !video.exists() {
        return Err(format!(
            "video file not found in the archive: {}",
            manifest.video_file
        ));
    }
    Ok(video.to_string_lossy().into_owned())
}
#[tauri::command]
async fn import_project() -> Result<Option<String>, String> {
    let Some(archive) = rfd::AsyncFileDialog::new()
        .set_title("Import project")
        .add_filter("Project archive", &["tar.gz", "tgz"])
        .pick_file()
        .await
    else {
        return Ok(None);
    };
    let Some(target) = rfd::AsyncFileDialog::new()
        .set_title("Import into folder")
        .pick_folder()
        .await
    else {
        return Ok(None);
    };
    let archive_path = archive.path().to_path_buf();
    let target_dir = target.path().to_path_buf();
    let video = tokio::task::spawn_blocking(move || extract_project(&archive_path, &target_dir))
        .await
        .map_err(|e| e.to_string())??;
    Ok(Some(video))
}
#[tauri::command]
fn cancel_render(state: State<AppState>) {
    state.render_cancel.store(true, Ordering::SeqCst);
}
#[tauri::command]
fn get_startup_path() -> Option<String> {
    std::env::args()
        .nth(1)
        .filter(|a| std::path::Path::new(a).exists())
}
#[tauri::command]
fn log_error(message: String) {
    eprintln!("[ui-error] {message}");
}
#[tauri::command]
async fn obs_control(state: State<'_, AppState>, action: String) -> Result<(), String> {
    let client = { state.obs_client.lock().unwrap().clone() };
    let Some(client) = client else {
        return Err("OBS is not connected".into());
    };
    let request = match action.as_str() {
        "start_record" => "StartRecord",
        "stop_record" => "StopRecord",
        "start_stream" => "StartStream",
        "stop_stream" => "StopStream",
        other => return Err(format!("unknown OBS action: {other}")),
    };
    client
        .call(request, None)
        .await
        .map(|_| ())
        .map_err(|e| e.to_string())
}
#[tauri::command]
async fn stream_settings(state: State<'_, AppState>) -> Result<StreamSettingsInfo, String> {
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
fn show_notification(app: AppHandle, title: String, body: String) {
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
struct AudioDeviceDto {
    id: String,
    name: String,
}
#[tauri::command]
async fn audio_devices() -> Result<Vec<AudioDeviceDto>, String> {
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
        .map_err(|e| e.to_string())
}
#[tauri::command]
fn deps_status() -> DepsStatus {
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
const FFMPEG_WIN_MIRRORS: &[&str] = &[
    "https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-win64-gpl.zip",
    "https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.zip",
];
const FFMPEG_LINUX_MIRRORS: &[&str] = &[
    "https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-linux64-gpl.tar.xz",
    "https://johnvansickle.com/ffmpeg/releases/ffmpeg-release-amd64-static.tar.xz",
];
async fn run_tool(program: &str, args: &[String]) -> Result<(), String> {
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
        ));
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
async fn install_ffmpeg(app: AppHandle) -> Result<String, String> {
    download_ffmpeg(app).await
}
async fn download_ffmpeg(app: AppHandle) -> Result<String, String> {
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
            Err(e) => Err(e),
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
fn err<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}
#[derive(Clone, Serialize)]
struct DynSampleDto {
    t: f64,
    d: f32,
}
#[derive(Clone, Serialize)]
struct DynamicStatusDto {
    processed: bool,
    stale: bool,
    samples: Vec<DynSampleDto>,
}
#[derive(Clone, Serialize)]
struct DynamicProgressDto {
    percent: u32,
    stage: String,
}
fn dynamic_opts(config: &st_core::Config) -> st_dynamic::AnalyzeOptions {
    let dyn_cfg = &config.dynamic;
    st_dynamic::AnalyzeOptions {
        matrix_size: dyn_cfg
            .matrix_size
            .clamp(st_dynamic::MIN_MATRIX_SIDE, st_dynamic::MAX_MATRIX_SIDE),
        frame_step: match dyn_cfg.mode {
            st_core::DynamicMode::Keyframes => 0,
            st_core::DynamicMode::EveryNth => dyn_cfg.stride.clamp(1, 600),
        },
    }
}
fn dynamic_load(video_path: &str, opts: st_dynamic::AnalyzeOptions) -> DynamicStatusDto {
    let video = PathBuf::from(video_path);
    let cached = st_dynamic::read_vdyn(&st_dynamic::vdyn_path(&video))
        .ok()
        .filter(|f| !f.frames.is_empty());
    match cached {
        Some(file) => {
            let fresh = st_dynamic::is_fresh(&file, &video, opts);
            DynamicStatusDto {
                processed: true,
                stale: !fresh,
                samples: st_dynamic::dyn_samples(&file)
                    .into_iter()
                    .map(|s| DynSampleDto { t: s.t, d: s.d })
                    .collect(),
            }
        }
        None => DynamicStatusDto {
            processed: false,
            stale: false,
            samples: Vec::new(),
        },
    }
}
#[tauri::command]
fn dynamic_status(state: State<'_, AppState>, video_path: String) -> DynamicStatusDto {
    let opts = dynamic_opts(&state.config.lock().unwrap());
    dynamic_load(&video_path, opts)
}
#[tauri::command]
fn dynamic_cancel(state: State<'_, AppState>) {
    state.dynamic_cancel.store(true, Ordering::SeqCst);
}
#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct HighlightItemDto {
    start: f64,
    end: f64,
    score: f32,
    reason: String,
    sources: Vec<String>,
}
#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct HighlightsDto {
    ai_used: bool,
    items: Vec<HighlightItemDto>,
}
impl From<st_core::HighlightsFile> for HighlightsDto {
    fn from(file: st_core::HighlightsFile) -> Self {
        Self {
            ai_used: file.ai_used,
            items: file
                .items
                .into_iter()
                .map(|i| HighlightItemDto {
                    start: i.start,
                    end: i.end,
                    score: i.score,
                    reason: i.reason,
                    sources: i.sources,
                })
                .collect(),
        }
    }
}
#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct HighlightProgressDto {
    stage: String,
    done: usize,
    total: usize,
    percent: u32,
}
fn emit_highlight_progress(app: &AppHandle, stage: &str, done: usize, total: usize) {
    let _ = app.emit(
        "highlight-progress",
        HighlightProgressDto {
            stage: stage.into(),
            done,
            total,
            percent: ((done * 100).checked_div(total).unwrap_or(0)) as u32,
        },
    );
}
async fn extract_png(ffmpeg: &Path, video: &Path, t: f64) -> Option<Vec<u8>> {
    let out = tokio::process::Command::from(st_core::process::tool_command(ffmpeg))
        .args([
            "-v",
            "error",
            "-ss",
            &format!("{t:.3}"),
            "-i",
            &video.to_string_lossy(),
            "-frames:v",
            "1",
            "-vf",
            "scale=256:-1",
            "-f",
            "image2pipe",
            "-vcodec",
            "png",
            "pipe:1",
        ])
        .output()
        .await
        .ok()?;
    if out.status.success() && !out.stdout.is_empty() {
        Some(out.stdout)
    } else {
        None
    }
}
#[tauri::command]
fn highlights_cancel(state: State<'_, AppState>) {
    state.highlight_cancel.store(true, Ordering::SeqCst);
    state.dynamic_cancel.store(true, Ordering::SeqCst);
}
#[tauri::command]
fn transcribe_cancel(state: State<'_, AppState>) {
    state.transcribe_cancel.store(true, Ordering::SeqCst);
}
#[tauri::command]
fn transcript_edit(timeline: String, start: f64, text: String) -> Result<(), String> {
    let path = transcript_for(&timeline);
    let mut file = st_core::load_transcript(&path)
        .map_err(err)?
        .ok_or_else(|| "no transcript".to_string())?;
    let text = text.trim().to_string();
    if text.is_empty() {
        return Err("segment text is empty".into());
    }
    let seg = file
        .segments
        .iter_mut()
        .find(|s| (s.start - start).abs() < 0.001)
        .ok_or_else(|| "segment not found".to_string())?;
    seg.text = text;
    st_core::save_transcript(&path, &file).map_err(err)
}
#[tauri::command]
fn transcript_delete_segment(timeline: String, start: f64) -> Result<(), String> {
    let path = transcript_for(&timeline);
    let mut file = st_core::load_transcript(&path)
        .map_err(err)?
        .ok_or_else(|| "no transcript".to_string())?;
    file.segments.retain(|s| (s.start - start).abs() >= 0.001);
    st_core::save_transcript(&path, &file).map_err(err)
}
#[tauri::command]
fn transcript_delete(timeline: String) -> Result<(), String> {
    let path = transcript_for(&timeline);
    if path.exists() {
        std::fs::remove_file(&path).map_err(err)?;
    }
    Ok(())
}
#[tauri::command]
fn highlights_delete(video: String, start: f64) -> Result<(), String> {
    let video_path = PathBuf::from(&video);
    let path = st_core::highlights_path(&st_core::project_dir(&video_path));
    let mut file = st_core::load_highlights(&path)
        .map_err(err)?
        .ok_or_else(|| "no highlights".to_string())?;
    file.items.retain(|i| (i.start - start).abs() >= 0.001);
    st_core::save_highlights(&path, &file).map_err(err)
}
#[tauri::command]
fn highlights_move(video: String, start: f64, delta: f64) -> Result<(), String> {
    let video_path = PathBuf::from(&video);
    let path = st_core::highlights_path(&st_core::project_dir(&video_path));
    let mut file = st_core::load_highlights(&path)
        .map_err(err)?
        .ok_or_else(|| "no highlights".to_string())?;
    for item in &mut file.items {
        if (item.start - start).abs() < 0.001 {
            item.start = (item.start + delta).max(0.0);
            item.end = (item.end + delta).max(item.start);
        }
    }
    st_core::save_highlights(&path, &file).map_err(err)
}
#[tauri::command]
fn load_highlights(video: String) -> Result<HighlightsDto, String> {
    let video_path = PathBuf::from(&video);
    Ok(
        st_core::load_highlights(&st_core::highlights_path(&st_core::project_dir(
            &video_path,
        )))
        .map_err(err)?
        .map(HighlightsDto::from)
        .unwrap_or(HighlightsDto {
            ai_used: false,
            items: Vec::new(),
        }),
    )
}
#[tauri::command]
async fn highlights_generate(
    app: AppHandle,
    state: State<'_, AppState>,
    video: String,
    timeline: String,
) -> Result<HighlightsDto, String> {
    let video_path = PathBuf::from(&video);
    if !video_path.exists() {
        return Err(format!("video file not found: {video}"));
    }
    state.highlight_cancel.store(false, Ordering::SeqCst);
    state.dynamic_cancel.store(false, Ordering::SeqCst);
    let dyn_status = dynamic_process_inner(app.clone(), &state, &video).await?;
    if state.highlight_cancel.load(Ordering::SeqCst) {
        return Err("cancelled".into());
    }
    let samples: Vec<st_highlight::DynSample> = dyn_status
        .samples
        .iter()
        .map(|s| st_highlight::DynSample { t: s.t, d: s.d })
        .collect();
    let cues: Vec<st_highlight::Cue> = st_core::load_transcript(&transcript_for(&timeline))
        .ok()
        .flatten()
        .map(|tf| {
            tf.segments
                .into_iter()
                .map(|s| st_highlight::Cue {
                    start: s.start,
                    end: s.end,
                    text: s.text,
                })
                .collect()
        })
        .unwrap_or_default();
    let markers: Vec<f64> = st_core::load_timeline(Path::new(&timeline))
        .ok()
        .flatten()
        .map(|tl| tl.markers.into_iter().map(|m| m.t).collect())
        .unwrap_or_default();
    let apm: Vec<st_highlight::DynSample> = st_core::load_timeline(Path::new(&timeline))
        .ok()
        .flatten()
        .map(|tl| {
            tl.apm
                .into_iter()
                .map(|s| st_highlight::DynSample {
                    t: s.t,
                    d: s.n as f32,
                })
                .collect()
        })
        .unwrap_or_default();
    let duration = samples
        .iter()
        .chain(apm.iter())
        .map(|s| s.t)
        .fold(0.0, f64::max);
    let candidates = st_highlight::build_candidates(
        &samples,
        &apm,
        &cues,
        &markers,
        &st_highlight::Options::for_duration(duration),
    );
    let total = candidates.len() + 1;
    emit_highlight_progress(&app, "signals", 1, total);
    let cfg = state.config.lock().unwrap().clone();
    let client = if cfg.ai.provider != st_core::AiProvider::None {
        st_ai::AiClient::new(cfg.ai.clone()).ok()
    } else {
        None
    };
    let ffmpeg = st_export::find_ffmpeg().ok();
    let mut items = Vec::new();
    let mut ai_used = false;
    for (i, c) in candidates.iter().enumerate() {
        if state.highlight_cancel.load(Ordering::SeqCst) {
            return Err("cancelled".into());
        }
        let mut score = c.score;
        let mut reason = String::new();
        let mut sources: Vec<String> = c.sources.iter().map(|s| s.to_string()).collect();
        if let (Some(client), Some(ffmpeg)) = (&client, &ffmpeg) {
            let mut msg = st_ai::ChatMessage::user(st_ai::highlight_prompt(c.start, c.end));
            for k in 0..3u32 {
                let t = c.start + (c.end - c.start) * f64::from(0.25 + 0.25 * k as f32);
                if let Some(png) = extract_png(ffmpeg, &video_path, t).await {
                    msg = msg.with_image(png);
                }
            }
            if !msg.images.is_empty() {
                if let Ok(text) = client.chat(&[msg]).await {
                    if let Some((s, r)) = st_ai::highlight_reply(&text) {
                        score = s;
                        reason = r;
                        sources.push("ai".into());
                        ai_used = true;
                    }
                }
            }
        }
        if reason.is_empty() {
            reason = format!("Signal-ranked moment ({})", sources.join(", "));
        }
        items.push(st_core::HighlightItem {
            start: c.start,
            end: c.end,
            score,
            reason,
            sources,
        });
        emit_highlight_progress(&app, "vision", i + 2, total);
    }
    const AI_MIN_SCORE: f32 = 0.5;
    let mut kept: Vec<st_core::HighlightItem> = Vec::new();
    let mut rejected: Vec<st_core::HighlightItem> = Vec::new();
    for item in items {
        let verified = item.sources.iter().any(|s| s.as_str() == "ai");
        if verified && item.score < AI_MIN_SCORE {
            rejected.push(item);
        } else {
            kept.push(item);
        }
    }
    if kept.is_empty() {
        rejected.sort_by(|a, b| b.score.total_cmp(&a.score));
        kept = rejected.into_iter().take(3).collect();
    }
    let file = st_core::HighlightsFile::new(kept, ai_used);
    st_core::save_highlights(
        &st_core::highlights_path(&st_core::project_dir(&video_path)),
        &file,
    )
    .map_err(err)?;
    emit_highlight_progress(&app, "done", total, total);
    Ok(HighlightsDto::from(file))
}
#[tauri::command]
async fn dynamic_process(
    app: AppHandle,
    state: State<'_, AppState>,
    video_path: String,
) -> Result<DynamicStatusDto, String> {
    {
        let mut busy = state.dynamic_busy.lock().unwrap();
        if *busy {
            return Err("dynamic processing already running".into());
        }
        *busy = true;
    }
    state.dynamic_cancel.store(false, Ordering::SeqCst);
    let result = dynamic_process_inner(app, state.inner(), &video_path).await;
    *state.dynamic_busy.lock().unwrap() = false;
    result
}
async fn dynamic_process_inner(
    app: AppHandle,
    state: &AppState,
    video_path: &str,
) -> Result<DynamicStatusDto, String> {
    let video = PathBuf::from(video_path);
    if !video.exists() {
        return Err(format!("video file not found: {video_path}"));
    }
    let opts = dynamic_opts(&state.config.lock().unwrap());
    let cached = dynamic_load(video_path, opts);
    if cached.processed && !cached.stale {
        return Ok(cached);
    }
    if cfg!(windows) && (st_export::find_ffmpeg().is_err() || st_export::find_ffprobe().is_err()) {
        download_ffmpeg(app.clone()).await?;
    }
    let ffmpeg = st_export::find_ffmpeg().map_err(|e| e.to_string())?;
    let ffprobe = st_export::find_ffprobe().map_err(|e| e.to_string())?;
    let cancel = state.dynamic_cancel.clone();
    let progress = {
        let app = app.clone();
        move |p: st_dynamic::AnalyzeProgress| {
            let _ = app.emit(
                "dynamic-progress",
                DynamicProgressDto {
                    percent: p.percent,
                    stage: p.stage.to_string(),
                },
            );
        }
    };
    let file = st_dynamic::analyze(&video, &ffmpeg, &ffprobe, opts, &cancel, progress)
        .await
        .map_err(|e| e.to_string())?;
    st_dynamic::write_vdyn(&st_dynamic::vdyn_path(&video), &file).map_err(err)?;
    Ok(DynamicStatusDto {
        processed: true,
        stale: false,
        samples: st_dynamic::dyn_samples(&file)
            .into_iter()
            .map(|s| DynSampleDto { t: s.t, d: s.d })
            .collect(),
    })
}
#[derive(Clone, Serialize)]
struct TrackSampleDto {
    t: f64,
    v: f32,
}
#[derive(Clone, Serialize)]
struct TrackStatusDto {
    processed: bool,
    stale: bool,
    samples: Vec<TrackSampleDto>,
}
#[derive(Clone, Serialize)]
struct TrackProgressDto {
    id: String,
    percent: u32,
    stage: String,
}
fn track_media(project_dir: &Path, file: &str) -> PathBuf {
    let p = PathBuf::from(file.trim());
    if p.is_absolute() {
        p
    } else {
        project_dir.parent().map(|d| d.join(&p)).unwrap_or(p)
    }
}
fn track_status_from(
    project_dir: &Path,
    track: &st_core::Track,
    opts: st_dynamic::AnalyzeOptions,
) -> Result<TrackStatusDto, String> {
    let media = track_media(project_dir, &track.file);
    match track.kind {
        st_core::TrackKind::Video => {
            let cached =
                st_dynamic::read_vdyn(&st_core::track_cache_path(project_dir, &track.id, "vdyn"))
                    .ok()
                    .filter(|f| !f.frames.is_empty());
            match cached {
                Some(file) => Ok(TrackStatusDto {
                    processed: true,
                    stale: !st_dynamic::is_fresh(&file, &media, opts),
                    samples: st_dynamic::dyn_samples(&file)
                        .into_iter()
                        .map(|s| TrackSampleDto { t: s.t, v: s.d })
                        .collect(),
                }),
                None => Ok(TrackStatusDto {
                    processed: false,
                    stale: false,
                    samples: Vec::new(),
                }),
            }
        }
        st_core::TrackKind::Audio => {
            let cached = st_core::load_json::<st_core::LoudnessFile>(&st_core::track_cache_path(
                project_dir,
                &track.id,
                "loudness.json",
            ))
            .map_err(err)?;
            match cached {
                Some(file) => Ok(TrackStatusDto {
                    processed: true,
                    stale: !file.is_fresh(&media),
                    samples: file
                        .samples
                        .into_iter()
                        .map(|s| TrackSampleDto { t: s.t, v: s.l })
                        .collect(),
                }),
                None => Ok(TrackStatusDto {
                    processed: false,
                    stale: false,
                    samples: Vec::new(),
                }),
            }
        }
    }
}
#[tauri::command]
fn save_tracks_file(project_dir: String, tracks: st_core::TracksFile) -> Result<(), String> {
    let dir = PathBuf::from(&project_dir);
    let primary_id = st_core::load_tracks(&dir)
        .ok()
        .flatten()
        .and_then(|t| t.tracks.first().map(|t| t.id));
    tracks.validate(primary_id)?;
    st_core::save_tracks(&dir, &tracks).map_err(err)
}
#[tauri::command]
fn add_track(
    project_dir: String,
    kind: st_core::TrackKind,
    file: String,
    name: String,
) -> Result<st_core::TracksFile, String> {
    let dir = PathBuf::from(&project_dir);
    let mut tracks = st_core::load_tracks(&dir)
        .map_err(err)?
        .ok_or_else(|| "no tracks".to_string())?;
    tracks.tracks.push(st_core::Track::new(name, kind, file));
    tracks.validate(None)?;
    st_core::save_tracks(&dir, &tracks).map_err(err)?;
    Ok(tracks)
}
#[tauri::command]
fn delete_track(project_dir: String, track_id: String) -> Result<st_core::TracksFile, String> {
    let dir = PathBuf::from(&project_dir);
    let mut tracks = st_core::load_tracks(&dir)
        .map_err(err)?
        .ok_or_else(|| "no tracks".to_string())?;
    let id = Uuid::parse_str(&track_id).map_err(err)?;
    if tracks.tracks.first().map(|t| t.id) == Some(id) {
        return Err("the primary track cannot be deleted".into());
    }
    let before = tracks.tracks.len();
    tracks.tracks.retain(|t| t.id != id);
    if tracks.tracks.len() == before {
        return Err("track not found".into());
    }
    st_core::save_tracks(&dir, &tracks).map_err(err)?;
    let _ = std::fs::remove_file(st_core::track_cache_path(&dir, &id, "vdyn"));
    let _ = std::fs::remove_file(st_core::track_cache_path(&dir, &id, "loudness.json"));
    Ok(tracks)
}
#[tauri::command]
fn track_status(
    state: State<'_, AppState>,
    project_dir: String,
    track_id: String,
) -> Result<TrackStatusDto, String> {
    let dir = PathBuf::from(&project_dir);
    let tracks = st_core::load_tracks(&dir)
        .map_err(err)?
        .ok_or_else(|| "no tracks".to_string())?;
    let track = tracks
        .tracks
        .iter()
        .find(|t| t.id.to_string() == track_id)
        .ok_or_else(|| "track not found".to_string())?;
    let opts = dynamic_opts(&state.config.lock().unwrap());
    track_status_from(&dir, track, opts)
}
#[tauri::command]
async fn track_cancel(state: State<'_, AppState>) -> Result<(), String> {
    state.track_cancel.store(true, Ordering::SeqCst);
    Ok(())
}
#[tauri::command]
fn library_list(project_dir: String) -> Result<Vec<st_core::AssetItem>, String> {
    st_core::list_assets(Path::new(&project_dir)).map_err(err)
}
#[tauri::command]
fn library_import(project_dir: String, src: String) -> Result<Vec<st_core::AssetItem>, String> {
    st_core::import_asset(Path::new(&project_dir), Path::new(&src)).map_err(err)?;
    st_core::list_assets(Path::new(&project_dir)).map_err(err)
}
#[tauri::command]
fn library_delete(project_dir: String, name: String) -> Result<Vec<st_core::AssetItem>, String> {
    st_core::delete_asset(Path::new(&project_dir), &name).map_err(err)?;
    st_core::list_assets(Path::new(&project_dir)).map_err(err)
}
fn find_track_mut<'a>(
    tracks: &'a mut st_core::TracksFile,
    track_id: &str,
) -> Result<&'a mut st_core::Track, String> {
    tracks
        .tracks
        .iter_mut()
        .find(|t| t.id.to_string() == track_id)
        .ok_or_else(|| "track not found".to_string())
}
#[tauri::command]
fn add_overlay_item(
    project_dir: String,
    track_id: String,
    kind: String,
    source: String,
    text: String,
    start: f64,
    end: f64,
) -> Result<st_core::TracksFile, String> {
    let dir = PathBuf::from(&project_dir);
    let mut tracks = st_core::load_tracks(&dir)
        .map_err(err)?
        .ok_or_else(|| "no tracks".to_string())?;
    let kind = match kind.as_str() {
        "image" => st_core::ItemKind::Image,
        "text" => st_core::ItemKind::Text,
        "audio" => st_core::ItemKind::Audio,
        other => return Err(format!("unknown item kind: {other}")),
    };
    let item = st_core::TrackItem::new(kind, source, text, start, end);
    item.validate()?;
    {
        let track = find_track_mut(&mut tracks, &track_id)?;
        match (item.kind, track.kind) {
            (st_core::ItemKind::Audio, st_core::TrackKind::Audio)
            | (st_core::ItemKind::Image | st_core::ItemKind::Text, st_core::TrackKind::Video) => {}
            (st_core::ItemKind::Audio, _) => {
                return Err("sound items are only allowed on audio tracks".into())
            }
            _ => return Err("overlay items are only allowed on video tracks".into()),
        }
        track.items.push(item);
    }
    tracks.validate(None).map_err(err)?;
    st_core::save_tracks(&dir, &tracks).map_err(err)?;
    Ok(tracks)
}
#[tauri::command]
fn update_overlay_item(
    project_dir: String,
    track_id: String,
    item: st_core::TrackItem,
) -> Result<st_core::TracksFile, String> {
    let dir = PathBuf::from(&project_dir);
    let mut tracks = st_core::load_tracks(&dir)
        .map_err(err)?
        .ok_or_else(|| "no tracks".to_string())?;
    item.validate()?;
    {
        let track = find_track_mut(&mut tracks, &track_id)?;
        let slot = track
            .items
            .iter_mut()
            .find(|i| i.id == item.id)
            .ok_or_else(|| "overlay item not found".to_string())?;
        *slot = item;
    }
    tracks.validate(None).map_err(err)?;
    st_core::save_tracks(&dir, &tracks).map_err(err)?;
    Ok(tracks)
}
#[tauri::command]
fn delete_overlay_item(
    project_dir: String,
    track_id: String,
    item_id: String,
) -> Result<st_core::TracksFile, String> {
    let dir = PathBuf::from(&project_dir);
    let mut tracks = st_core::load_tracks(&dir)
        .map_err(err)?
        .ok_or_else(|| "no tracks".to_string())?;
    let item_id = Uuid::parse_str(&item_id).map_err(err)?;
    {
        let track = find_track_mut(&mut tracks, &track_id)?;
        let before = track.items.len();
        track.items.retain(|i| i.id != item_id);
        if track.items.len() == before {
            return Err("overlay item not found".into());
        }
    }
    tracks.validate(None).map_err(err)?;
    st_core::save_tracks(&dir, &tracks).map_err(err)?;
    Ok(tracks)
}
#[tauri::command]
async fn track_process(
    app: AppHandle,
    state: State<'_, AppState>,
    project_dir: String,
    track_id: String,
    mode: Option<String>,
) -> Result<TrackStatusDto, String> {
    {
        let mut busy = state.track_busy.lock().unwrap();
        if *busy {
            return Err("track analysis already running".into());
        }
        *busy = true;
    }
    state.track_cancel.store(false, Ordering::SeqCst);
    let result =
        track_process_inner(app, state.inner(), &project_dir, &track_id, mode.as_deref()).await;
    *state.track_busy.lock().unwrap() = false;
    result
}
async fn track_process_inner(
    app: AppHandle,
    state: &AppState,
    project_dir: &str,
    track_id: &str,
    mode: Option<&str>,
) -> Result<TrackStatusDto, String> {
    let dir = PathBuf::from(project_dir);
    let tracks = st_core::load_tracks(&dir)
        .map_err(err)?
        .ok_or_else(|| "no tracks".to_string())?;
    let track = tracks
        .tracks
        .iter()
        .find(|t| t.id.to_string() == track_id)
        .ok_or_else(|| "track not found".to_string())?
        .clone();
    if track.file.trim().is_empty() {
        return Err("track has no source file".into());
    }
    let media = track_media(&dir, &track.file);
    if !media.exists() {
        return Err(format!("media file not found: {}", media.display()));
    }
    if cfg!(windows) && (st_export::find_ffmpeg().is_err() || st_export::find_ffprobe().is_err()) {
        download_ffmpeg(app.clone()).await?;
    }
    let ffmpeg = st_export::find_ffmpeg().map_err(|e| e.to_string())?;
    let emit_progress = {
        let app = app.clone();
        let id = track.id.to_string();
        move |percent: u32, stage: &str| {
            let _ = app.emit(
                "track-progress",
                TrackProgressDto {
                    id: id.clone(),
                    percent,
                    stage: stage.to_string(),
                },
            );
        }
    };
    let run_loudness = match mode {
        Some("loudness") => true,
        Some("dynamics") => false,
        _ => track.kind == st_core::TrackKind::Audio,
    };
    if run_loudness {
        let cancel = state.track_cancel.clone();
        emit_progress(0, "loudness");
        let samples = st_audio::analyze_media_loudness(&ffmpeg, &media, &cancel)
            .await
            .map_err(|e| e.to_string())?;
        if cancel.load(Ordering::SeqCst) {
            return Err("track analysis cancelled".into());
        }
        let meta = std::fs::metadata(&media).map_err(err)?;
        let mtime = meta
            .modified()
            .ok()
            .and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        let file = st_core::LoudnessFile::new(samples, meta.len(), mtime);
        st_core::save_json(
            &st_core::track_cache_path(&dir, &track.id, "loudness.json"),
            &file,
        )
        .map_err(err)?;
        emit_progress(100, "loudness");
    } else {
        let ffprobe = st_export::find_ffprobe().map_err(|e| e.to_string())?;
        let opts = dynamic_opts(&state.config.lock().unwrap());
        let cancel = state.track_cancel.clone();
        let progress = move |p: st_dynamic::AnalyzeProgress| {
            emit_progress(p.percent, p.stage);
        };
        let file = st_dynamic::analyze(&media, &ffmpeg, &ffprobe, opts, &cancel, progress)
            .await
            .map_err(|e| e.to_string())?;
        st_dynamic::write_vdyn(&st_core::track_cache_path(&dir, &track.id, "vdyn"), &file)
            .map_err(err)?;
    }
    let opts = dynamic_opts(&state.config.lock().unwrap());
    track_status_from(&dir, &track, opts)
}
pub fn run() {
    setup_gstreamer_plugins();
    if std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none() {
        std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
        eprintln!("[web] WEBKIT_DISABLE_DMABUF_RENDERER=1 (GL video rendering)");
    }
    let (restart_tx, restart_rx) = tokio::sync::mpsc::unbounded_channel();
    let build_app = || {
        let config = load_or_create_config().unwrap_or_default();
        let state = AppState {
            config: Mutex::new(config),
            status: Mutex::new(tracker::TrackerStatus::default()),
            restart_tx: restart_tx.clone(),
            render_cancel: Arc::new(AtomicBool::new(false)),
            render_busy: Mutex::new(false),
            dynamic_cancel: Arc::new(AtomicBool::new(false)),
            dynamic_busy: Mutex::new(false),
            highlight_cancel: Arc::new(AtomicBool::new(false)),
            transcribe_cancel: Arc::new(AtomicBool::new(false)),
            track_cancel: Arc::new(AtomicBool::new(false)),
            track_busy: Mutex::new(false),
            obs_client: Mutex::new(None),
            chat_task: Mutex::new(None),
            chat_auto_opened: Mutex::new(false),
        };
        tauri::Builder::default()
            .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
                show_window(app);
            }))
            .plugin(tauri_plugin_notification::init())
            .manage(state)
            .setup(|app| {
                let show = MenuItem::with_id(app, "show", "Open editor", true, None::<&str>)?;
                let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
                let menu = Menu::with_items(app, &[&show, &quit])?;
                let icon = app
                    .default_window_icon()
                    .cloned()
                    .expect("app icon is set in tauri.conf.json");
                let tray = TrayIconBuilder::with_id("tray")
                    .icon(icon)
                    .tooltip("leet-video")
                    .menu(&menu)
                    .show_menu_on_left_click(false)
                    .on_tray_icon_event(|tray, event| {
                        if let TrayIconEvent::Click {
                            button: MouseButton::Left,
                            button_state: MouseButtonState::Up,
                            ..
                        } = event
                        {
                            show_window(tray.app_handle());
                        }
                    })
                    .on_menu_event(|app, event| match event.id.as_ref() {
                        "show" => show_window(app),
                        "quit" => app.exit(0),
                        _ => {}
                    })
                    .build(app)?;
                app.manage(tray);
                Ok(())
            })
            .on_window_event(|window, event| match event {
                WindowEvent::CloseRequested { api, .. } => {
                    let hide_to_tray = {
                        let state = window.app_handle().state::<AppState>();
                        let config = state.config.lock().unwrap();
                        config.window.close_behavior == st_core::CloseBehavior::HideToTray
                    };
                    if hide_to_tray {
                        api.prevent_close();
                        let _ = window.hide();
                        let _ = window.emit("app-hidden", ());
                    }
                }
                WindowEvent::Resized(_) if window.is_minimized().unwrap_or(false) => {
                    let _ = window.emit("app-hidden", ());
                }
                _ => {}
            })
            .invoke_handler(tauri::generate_handler![
                get_config,
                save_config,
                app_version,
                update_check,
                update_set_channel,
                update_install,
                ai_check,
                ai_models,
                transcribe,
                load_transcript,
                load_highlights,
                highlights_generate,
                highlights_cancel,
                transcribe_cancel,
                transcript_edit,
                transcript_delete_segment,
                transcript_delete,
                highlights_delete,
                highlights_move,
                stt_models,
                stt_models_dir,
                stt_download,
                stt_delete,
                pick_file,
                pick_folder,
                import_flags,
                export_flags,
                open_folder,
                load_project,
                save_timeline_file,
                load_timeline_file,
                save_clips_file,
                tracker_status,
                hotkeys_supported,
                render_clips,
                render_full_video,
                export_project,
                import_project,
                library_list,
                library_import,
                library_delete,
                add_overlay_item,
                update_overlay_item,
                delete_overlay_item,
                cancel_render,
                get_startup_path,
                log_error,
                obs_control,
                show_notification,
                deps_status,
                install_ffmpeg,
                audio_devices,
                dynamic_status,
                dynamic_process,
                dynamic_cancel,
                track_status,
                track_process,
                track_cancel,
                save_tracks_file,
                add_track,
                delete_track,
                chat_overlay_open,
                chat_overlay_close,
                stream_settings,
            ])
            .build(tauri::generate_context!())
    };
    let app = match build_app() {
        Ok(app) => app,
        Err(e) => {
            eprintln!("[app] build failed: {e}; retrying in 2 s");
            std::thread::sleep(std::time::Duration::from_secs(2));
            build_app().expect("failed to build the Tauri app")
        }
    };
    let handle = app.handle().clone();
    tauri::async_runtime::spawn(tracker::run(handle, restart_rx));
    app.run(|_app_handle, _event| {});
}
fn show_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}
fn setup_gstreamer_plugins() {
    let mut dirs: Vec<std::path::PathBuf> = Vec::new();
    let mut push = |dir: std::path::PathBuf| {
        if dir.is_dir() && !dirs.contains(&dir) {
            dirs.push(dir);
        }
    };
    let mut plugin_dirs = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(exe_dir) = exe.parent() {
            plugin_dirs.push(exe_dir.join("gstreamer-plugins"));
            plugin_dirs.push(exe_dir.join("../lib/leet-video/gstreamer-plugins"));
            plugin_dirs.push(exe_dir.join("../../src-tauri/gstreamer-plugins"));
        }
    }
    if let Ok(appdir) = std::env::var("APPDIR") {
        let appdir = std::path::PathBuf::from(appdir);
        plugin_dirs.push(appdir.join("usr/lib/leet-video/gstreamer-plugins"));
    }
    plugin_dirs.push(std::path::PathBuf::from("src-tauri/gstreamer-plugins"));
    for dir in plugin_dirs {
        if let Some(parent) = dir.parent() {
            push(parent.join("gstreamer-1.0"));
            if let Some(grand) = parent.parent() {
                push(grand.join("gstreamer-1.0"));
            }
        }
        push(dir);
    }
    if dirs.is_empty() {
        eprintln!("[gst] bundled plugins not found, using system GStreamer");
        return;
    }
    let search = dirs
        .iter()
        .map(|d| d.display().to_string())
        .collect::<Vec<_>>()
        .join(":");
    eprintln!("[gst] GST_PLUGIN_SYSTEM_PATH={search}");
    std::env::set_var("GST_PLUGIN_SYSTEM_PATH", search);
}
