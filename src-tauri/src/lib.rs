mod commands;
mod downloader;
mod error;
mod mcp;
mod tracker;
mod updater;
pub use error::{err, AppError};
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

const FFMPEG_WIN_MIRRORS: &[&str] = &[
    "https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-win64-gpl.zip",
    "https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.zip",
];
const FFMPEG_LINUX_MIRRORS: &[&str] = &[
    "https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-linux64-gpl.tar.xz",
    "https://johnvansickle.com/ffmpeg/releases/ffmpeg-release-amd64-static.tar.xz",
];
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
                let mcp_cfg = {
                    let state = app.state::<AppState>();
                    let cfg = state.config.lock().unwrap().mcp.clone();
                    cfg
                };
                if mcp_cfg.enabled {
                    mcp::spawn(app.handle().clone(), mcp_cfg.port);
                }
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
                mcp::mcp_timeline_snapshot,
                commands::config::get_config,
                commands::config::save_config,
                commands::config::export_profile,
                commands::config::import_profile,
                commands::system::app_version,
                commands::update::update_check,
                commands::update::update_set_channel,
                commands::update::update_install,
                commands::ai::ai_check,
                commands::ai::ai_models,
                commands::stt::transcribe,
                commands::stt::transcribe_media,
                commands::stt::load_transcript,
                commands::stt::transcript_patch_phrase,
                commands::stt::transcript_delete_phrase,
                commands::highlights::load_highlights,
                commands::highlights::highlights_generate,
                commands::highlights::highlights_cancel,
                commands::stt::transcribe_cancel,
                commands::stt::transcript_edit,
                commands::stt::transcript_delete_segment,
                commands::stt::transcript_delete,
                commands::highlights::highlights_delete,
                commands::highlights::highlights_move,
                commands::stt::stt_models,
                commands::stt::stt_models_dir,
                commands::stt::stt_download,
                commands::stt::stt_delete,
                commands::system::pick_file,
                commands::system::pick_save_file,
                commands::system::pick_folder,
                commands::flags::import_flags,
                commands::flags::export_flags,
                commands::system::open_folder,
                commands::project::load_project,
                commands::project::save_timeline_file,
                commands::project::load_timeline_file,
                commands::project::save_clips_file,
                commands::system::tracker_status,
                commands::system::hotkeys_supported,
                commands::render::render_clips,
                commands::render::render_full_video,
                commands::render::project_render,
                commands::project::export_project,
                commands::project::export_project_to,
                commands::project::project_save,
                commands::project::import_project,
                commands::project::project_create,
                commands::project::project_open_or_create,
                commands::project::project_rename,
                commands::project::project_open,
                commands::project::import_media,
                commands::project::import_data,
                commands::project::discover_data,
                commands::project::timeline_load,
                commands::project::timeline_save,
                commands::project::clip_create,
                commands::project::clip_move,
                commands::project::clip_set_window,
                commands::project::clip_patch,
                commands::project::clip_delete,
                commands::project::clip_split,
                commands::project::clip_remove_range,
                commands::project::clip_extract_audio,
                commands::project::subs_generate,
                commands::project::copy_to_project,
                commands::project::load_import_data,
                commands::library::library_list,
                commands::library::library_import,
                commands::library::library_delete,
                commands::tracks::add_overlay_item,
                commands::tracks::update_overlay_item,
                commands::tracks::delete_overlay_item,
                commands::render::cancel_render,
                commands::system::get_startup_path,
                commands::system::log_error,
                commands::system::obs_control,
                commands::system::show_notification,
                commands::system::deps_status,
                commands::system::install_ffmpeg,
                commands::system::audio_devices,
                commands::dynamic::dynamic_status,
                commands::dynamic::dynamic_process,
                commands::dynamic::dynamic_cancel,
                commands::tracks::track_status,
                commands::tracks::track_process,
                commands::tracks::track_cancel,
                commands::tracks::save_tracks_file,
                commands::tracks::add_track,
                commands::tracks::delete_track,
                commands::chat::chat_overlay_open,
                commands::chat::chat_overlay_close,
                commands::system::stream_settings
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
    let mut search = dirs
        .iter()
        .map(|d| d.display().to_string())
        .collect::<Vec<_>>()
        .join(":");
    if let Ok(existing) = std::env::var("GST_PLUGIN_PATH") {
        if !existing.is_empty() {
            search.push(':');
            search.push_str(&existing);
        }
    }
    eprintln!("[gst] GST_PLUGIN_PATH={search}");
    std::env::set_var("GST_PLUGIN_PATH", search);
}
