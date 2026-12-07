//! Tauri-приложение stream-tracker: трей + фоновый трекер + команды для UI.
//!
//! Поведение — docs/behavior.md; форматы данных — docs/schema.md.

mod tracker;

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use serde::Serialize;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};
use uuid::Uuid;

use st_core::{
    self, config_path, load_or_create_config, resolve_project_files, save_json,
    save_timeline_merged, tracker_dir, video_stem, Clip, ClipsFile, Config, Timeline,
};
use st_export::{clip_output_name, render_queue, unique_output_path, RenderJob, RenderProgress};

// ---------------------------------------------------------------------------
// Состояние приложения
// ---------------------------------------------------------------------------

pub struct AppState {
    pub config: Mutex<Config>,
    pub status: Mutex<tracker::TrackerStatus>,
    /// Сигнал перезапуска трекера (после смены конфига).
    pub restart_tx: tokio::sync::mpsc::UnboundedSender<()>,
    pub render_cancel: Arc<AtomicBool>,
    pub render_busy: Mutex<bool>,
}

// ---------------------------------------------------------------------------
// DTO для фронтенда
// ---------------------------------------------------------------------------

#[derive(Serialize)]
pub struct ProjectDto {
    /// null, если видео не найдено (открыт только JSON).
    pub video_path: Option<String>,
    pub timeline_path: String,
    pub timeline: Option<Timeline>,
    pub clips_path: String,
    pub clips: Option<ClipsFile>,
    /// id маркеров, виденных на момент загрузки (для слияния при сохранении).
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

// ---------------------------------------------------------------------------
// Команды
// ---------------------------------------------------------------------------

#[tauri::command]
fn get_config(state: State<AppState>) -> Config {
    state.config.lock().unwrap().clone()
}

#[tauri::command]
fn save_config(state: State<AppState>, config: Config) -> Result<(), String> {
    let path = config_path().map_err(err)?;
    save_json(&path, &config).map_err(err)?;
    *state.config.lock().unwrap() = config;
    // Перечитать хоткеи/подключение.
    let _ = state.restart_tx.send(());
    Ok(())
}

#[tauri::command]
async fn pick_file(kind: String) -> Result<Option<String>, String> {
    let mut dialog = rfd::AsyncFileDialog::new().set_title("Открыть");
    if kind == "video" {
        dialog = dialog.add_filter("Видео", &["mp4", "mkv", "mov", "webm", "avi", "m4v"]);
    } else if kind == "json" {
        dialog = dialog.add_filter("Таймлайн stream-tracker", &["json"]);
    }
    Ok(dialog
        .pick_file()
        .await
        .map(|f| f.path().to_string_lossy().into_owned()))
}

/// Диалог выбора каталога (папка сохранения клипов).
#[tauri::command]
async fn pick_folder() -> Result<Option<String>, String> {
    Ok(rfd::AsyncFileDialog::new()
        .set_title("Выбрать папку")
        .pick_folder()
        .await
        .map(|f| f.path().to_string_lossy().into_owned()))
}

/// Открывает папку с результатом в файловом менеджере (на Windows — сразу
/// с выделенным файлом).
#[tauri::command]
fn open_folder(path: String) -> Result<(), String> {
    use std::process::Command;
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
        let mut c = Command::new("explorer");
        if is_file {
            c.arg(format!("/select,{}", p.display()));
        } else {
            c.arg(&target);
        }
        c
    };
    #[cfg(not(target_os = "windows"))]
    let mut cmd = {
        let mut c = Command::new("xdg-open");
        c.arg(&target);
        c
    };
    cmd.spawn()
        .map_err(|e| format!("не удалось открыть папку: {e}"))?;
    Ok(())
}

/// Открывает проект по пути к видеофайлу или к таймлайн-JSON.
#[tauri::command]
fn load_project(path: String) -> Result<ProjectDto, String> {
    let p = PathBuf::from(&path);
    let is_json = p
        .extension()
        .map(|e| e.eq_ignore_ascii_case("json"))
        .unwrap_or(false);

    if is_json {
        let timeline = st_core::load_timeline(&p).map_err(err)?;
        let clips_path = p
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .join(format!("{}.clips.json", video_stem(&p)));
        let clips = st_core::load_clips(&clips_path).map_err(err)?;
        // Видео ищем по source.video_file рядом с JSON.
        let video_path = timeline
            .as_ref()
            .and_then(|tl| tl.source.video_file.clone())
            .and_then(|name| {
                let candidate = p.parent()?.join(&name);
                candidate
                    .exists()
                    .then(|| candidate.to_string_lossy().into_owned())
            });
        return Ok(ProjectDto {
            known_marker_ids: timeline
                .as_ref()
                .map(|tl| tl.markers.iter().map(|m| m.id).collect())
                .unwrap_or_default(),
            video_path,
            timeline_path: p.to_string_lossy().into_owned(),
            timeline,
            clips_path: clips_path.to_string_lossy().into_owned(),
            clips,
        });
    }

    // Обычный сценарий: открыто видео.
    let files = resolve_project_files(&p);
    let timeline_path = files.timeline.unwrap_or_else(|| default_timeline_path(&p));
    let clips_path = files.clips.unwrap_or_else(|| {
        timeline_path
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .join(format!("{}.clips.json", video_stem(&p)))
    });
    let timeline = st_core::load_timeline(&timeline_path).map_err(err)?;
    let clips = st_core::load_clips(&clips_path).map_err(err)?;
    Ok(ProjectDto {
        known_marker_ids: timeline
            .as_ref()
            .map(|tl| tl.markers.iter().map(|m| m.id).collect())
            .unwrap_or_default(),
        video_path: Some(p.to_string_lossy().into_owned()),
        timeline_path: timeline_path.to_string_lossy().into_owned(),
        timeline,
        clips_path: clips_path.to_string_lossy().into_owned(),
        clips,
    })
}

/// Целевой путь таймлайна для нового проекта: папка видео (как у трекера),
/// при её отсутствии — каталог трекера.
fn default_timeline_path(video: &Path) -> PathBuf {
    let name = format!("{}.json", video_stem(video));
    if let Some(parent) = video.parent() {
        if !parent.as_os_str().is_empty() {
            return parent.join(name);
        }
    }
    tracker_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join(name)
}

/// Сохраняет таймлайн со слиянием маркеров, добавленных трекером (docs/behavior.md).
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

/// Рендерит очередь клипов. Прогресс — событие `render-progress`.
#[tauri::command]
async fn render_clips(
    app: AppHandle,
    state: State<'_, AppState>,
    video_path: String,
    clips: Vec<Clip>,
) -> Result<RenderReportDto, String> {
    {
        let mut busy = state.render_busy.lock().unwrap();
        if *busy {
            return Err("рендер уже идёт".into());
        }
        *busy = true;
    }
    state.render_cancel.store(false, Ordering::SeqCst);
    let result = render_clips_inner(app, state.inner(), video_path, clips).await;
    *state.render_busy.lock().unwrap() = false;
    result
}

async fn render_clips_inner(
    app: AppHandle,
    state: &AppState,
    video_path: String,
    clips: Vec<Clip>,
) -> Result<RenderReportDto, String> {
    let input = PathBuf::from(&video_path);
    if !input.exists() {
        return Err(format!("видеофайл не найден: {video_path}"));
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
fn cancel_render(state: State<AppState>) {
    state.render_cancel.store(true, Ordering::SeqCst);
}

/// Путь к файлу из аргументов запуска («открыть с помощью» / double-click).
#[tauri::command]
fn get_startup_path() -> Option<String> {
    std::env::args()
        .nth(1)
        .filter(|a| std::path::Path::new(a).exists())
}

/// Ошибки UI из вебвью — в stderr, чтобы крахи интерфейса были видны в логе.
#[tauri::command]
fn log_error(message: String) {
    eprintln!("[ui-error] {message}");
}

fn err<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

// ---------------------------------------------------------------------------
// Запуск
// ---------------------------------------------------------------------------

pub fn run() {
    // До создания окна/вебвью: WebKit поднимает медиа-процесс сразу при загрузке
    // страницы и не наследует env, выставленный позже в setup().
    setup_gstreamer_plugins();
    // Рендер видео: DMA-BUF рендерер WebKitGTK на части систем (Wayland/AMD)
    // декодирует кадры, но молча не выводит их в окно («чёрный экран» при
    // движущемся таймкоде). Откатываемся на GL-рендер — штатный обходной путь.
    if std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none() {
        std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
        eprintln!("[web] WEBKIT_DISABLE_DMABUF_RENDERER=1 (GL-рендер видео)");
    }
    let (restart_tx, restart_rx) = tokio::sync::mpsc::unbounded_channel();

    // Сборка приложения — с одним повтором: если предыдущий экземпляр ещё
    // гаснет, single-instance при форварде аргументов рвёт D-Bus соединение.
    // Это не повод падать — пережидаем и пробуем снова.
    let build_app = || {
        let config = load_or_create_config().unwrap_or_default();
        let state = AppState {
            config: Mutex::new(config),
            status: Mutex::new(tracker::TrackerStatus::default()),
            restart_tx: restart_tx.clone(),
            render_cancel: Arc::new(AtomicBool::new(false)),
            render_busy: Mutex::new(false),
        };
        tauri::Builder::default()
            // Второй запуск не поднимает новый процесс — фокусирует уже работающее окно.
            .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
                show_window(app);
            }))
            .manage(state)
            .setup(|app| {
                // Трей: открыть редактор / выход.
                let show = MenuItem::with_id(app, "show", "Открыть редактор", true, None::<&str>)?;
                let quit = MenuItem::with_id(app, "quit", "Выход", true, None::<&str>)?;
                let menu = Menu::with_items(app, &[&show, &quit])?;
                let icon = app
                    .default_window_icon()
                    .cloned()
                    .expect("иконка приложения задана в tauri.conf.json");
                // TrayIcon удаляется из трея при дропе последней ссылки
                // (tauri::tray::TrayIcon: "the icon is removed when the last
                // instance is dropped"), поэтому держим его в состоянии
                // приложения, а не в локальной переменной.
                let tray = TrayIconBuilder::with_id("tray")
                    .icon(icon)
                    .tooltip("stream-tracker")
                    .menu(&menu)
                    .show_menu_on_left_click(false)
                    .on_menu_event(|app, event| match event.id.as_ref() {
                        "show" => show_window(app),
                        "quit" => app.exit(0),
                        _ => {}
                    })
                    .build(app)?;
                app.manage(tray);
                Ok(())
            })
            .on_window_event(|window, event| {
                // Закрытие окна прячет его в трей, а не завершает приложение.
                if let WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    let _ = window.hide();
                }
            })
            .invoke_handler(tauri::generate_handler![
                get_config,
                save_config,
                pick_file,
                pick_folder,
                open_folder,
                load_project,
                save_timeline_file,
                load_timeline_file,
                save_clips_file,
                tracker_status,
                hotkeys_supported,
                render_clips,
                cancel_render,
                get_startup_path,
                log_error,
            ])
            .build(tauri::generate_context!())
    };
    let app = match build_app() {
        Ok(app) => app,
        Err(e) => {
            eprintln!("[app] сборка не удалась: {e}; повтор через 2 с");
            std::thread::sleep(std::time::Duration::from_secs(2));
            build_app().expect("не удалось собрать Tauri-приложение")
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

/// Настраивает поиск GStreamer-плагинов: вшитый набор (демуксеры, синки,
/// декодеры) и плагин `asset://` из бандла. Путь фиксируется в
/// `GST_PLUGIN_SYSTEM_PATH`, чтобы воспроизведение не зависело от набора
/// системных пакетов (см. docs/architecture.md, упаковка медиастека).
///
/// Вызывается ДО создания окна: WebKit-медиа-процесс стартует при первой
/// загрузке страницы и наследует env этого момента.
fn setup_gstreamer_plugins() {
    let mut dirs: Vec<std::path::PathBuf> = Vec::new();
    let mut push = |dir: std::path::PathBuf| {
        if dir.is_dir() && !dirs.contains(&dir) {
            dirs.push(dir);
        }
    };

    // Каталог вшитых плагинов — варианты расположения (бандл и dev-запуск).
    let mut plugin_dirs = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(exe_dir) = exe.parent() {
            plugin_dirs.push(exe_dir.join("gstreamer-plugins"));
            plugin_dirs.push(exe_dir.join("../lib/stream-tracker/gstreamer-plugins"));
            // Запуск бинаря из каталога сборки (target/release → репозиторий).
            plugin_dirs.push(exe_dir.join("../../src-tauri/gstreamer-plugins"));
        }
    }
    if let Ok(appdir) = std::env::var("APPDIR") {
        let appdir = std::path::PathBuf::from(appdir);
        plugin_dirs.push(appdir.join("usr/lib/stream-tracker/gstreamer-plugins"));
    }
    plugin_dirs.push(std::path::PathBuf::from("src-tauri/gstreamer-plugins"));

    for dir in plugin_dirs {
        // Плагин asset:// лежит в usr/lib/gstreamer-1.0, а наши плагины — в
        // usr/lib/stream-tracker/gstreamer-plugins: проверяем оба уровня выше.
        if let Some(parent) = dir.parent() {
            push(parent.join("gstreamer-1.0"));
            if let Some(grand) = parent.parent() {
                push(grand.join("gstreamer-1.0"));
            }
        }
        push(dir);
    }

    if dirs.is_empty() {
        // Вшитых плагинов нет — работает системный GStreamer.
        eprintln!("[gst] вшитые плагины не найдены, используем системный GStreamer");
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
