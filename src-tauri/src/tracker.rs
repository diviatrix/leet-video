//! Фоновый трекер: obs-websocket + глобальные хоткеи → таймлайн-файлы.
//!
//! Логика сессий, таймкодов и крайних случаев — docs/behavior.md → «Трекер».

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use chrono::{Local, Utc};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::mpsc;
use tokio::time::sleep;

use st_core::{video_stem, Marker, SourceInfo, SourceKind, Timeline};
use st_hotkeys::{self as hotkeys, Combo, HotkeyEngine};
use st_obs::{self as obs, ObsClient, ObsEvent};

use crate::AppState;

const RECONNECT_BACKOFF: Duration = Duration::from_secs(3);

/// Статус трекера для UI (событие `tracker-status`).
#[derive(Debug, Clone, Default, Serialize)]
pub struct TrackerStatus {
    pub obs_connected: bool,
    pub recording: bool,
    pub streaming: bool,
    /// Stem текущей сессии (имя JSON без расширения).
    pub session_stem: Option<String>,
    pub markers_written: u32,
    pub hotkeys_active: bool,
    pub hotkeys_supported: bool,
    /// Какой бэкенд перехвата: "опрос" | "системный портал" | "—".
    pub hotkeys_backend: String,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
struct TimelineUpdated {
    stem: String,
}

/// Активная сессия записи данных.
enum Session {
    None,
    Recording {
        path: PathBuf,
        /// true — имя файла ещё неизвестно (привязка к идущей записи);
        /// файл переименуется по реальному stem при остановке.
        provisional: bool,
    },
    Stream {
        path: PathBuf,
        started: Instant,
    },
}

enum SessionEnd {
    Restart,
    Disconnected(String),
}

/// Главный цикл трекера: (пере)подключение к OBS, сессии, хоткеи.
pub async fn run(app: AppHandle, mut restart_rx: mpsc::UnboundedReceiver<()>) {
    loop {
        let config = { app.state::<AppState>().config.lock().unwrap().clone() };
        let end = run_session(&app, &config, &mut restart_rx).await;
        match end {
            SessionEnd::Restart => continue,
            SessionEnd::Disconnected(reason) => {
                update_status(&app, |s| {
                    s.error = Some(reason);
                    s.obs_connected = false;
                    s.recording = false;
                    s.streaming = false;
                    s.session_stem = None;
                });
                tokio::select! {
                    _ = sleep(RECONNECT_BACKOFF) => {}
                    _ = restart_rx.recv() => {}
                }
            }
        }
    }
}

async fn run_session(
    app: &AppHandle,
    config: &st_core::Config,
    restart_rx: &mut mpsc::UnboundedReceiver<()>,
) -> SessionEnd {
    // -- хоткеи -------------------------------------------------------------
    let support = hotkeys::support();
    let supported = support != hotkeys::HotkeySupport::None;
    let backend = match support {
        hotkeys::HotkeySupport::Global => "опрос",
        hotkeys::HotkeySupport::XGrab => "XGrabKey",
        hotkeys::HotkeySupport::Portal => "системный портал",
        hotkeys::HotkeySupport::None => "—",
    };
    let mut bindings: Vec<(String, Combo)> = Vec::new();
    for flag in &config.flags {
        if flag.hotkey.trim().is_empty() {
            continue;
        }
        match hotkeys::parse_combo(&flag.hotkey) {
            Ok(combo) => bindings.push((flag.id.clone(), combo)),
            Err(e) => update_status(app, |s| s.error = Some(e.to_string())),
        }
    }
    // `Some(engine)` держит поток опроса хоткеев живым до конца сессии.
    let _engine: Option<HotkeyEngine>;
    let mut key_rx: Option<mpsc::UnboundedReceiver<hotkeys::KeyEvent>> = None;
    if supported && !bindings.is_empty() {
        match hotkeys::start(bindings, Some(app.config().identifier.clone())) {
            Ok((e, rx)) => {
                _engine = Some(e);
                key_rx = Some(rx);
            }
            Err(e) => {
                _engine = None;
                update_status(app, |s| s.error = Some(e.to_string()));
            }
        }
    } else {
        _engine = None;
    }
    update_status(app, |s| {
        s.hotkeys_supported = supported;
        s.hotkeys_backend = backend.to_string();
        s.hotkeys_active = key_rx.is_some();
        if !supported {
            s.error = Some(
                "Хоткеи недоступны: нет системного хэндлера — маркеры ставятся вручную в редакторе"
                    .into(),
            );
        }
    });

    // -- подключение к OBS с ретраями --------------------------------------
    let mut obs_session = loop {
        tokio::select! {
            res = obs::connect(&config.obs) => match res {
                Ok(session) => break session,
                Err(e) => {
                    update_status(app, |s| s.error = Some(e.to_string()));
                    tokio::select! {
                        _ = sleep(RECONNECT_BACKOFF) => continue,
                        _ = restart_rx.recv() => return SessionEnd::Restart,
                    }
                }
            },
            _ = restart_rx.recv() => return SessionEnd::Restart,
        }
    };
    let client = obs_session.client.clone();
    update_status(app, |s| {
        s.obs_connected = true;
        s.error = None;
    });

    // -- привязка к уже идущей записи/стриму ------------------------------
    // Имя файла из события приходит только на старте; при перезапуске
    // приложения во время записи используем временный stem (docs/behavior.md).
    let mut session = Session::None;
    if client
        .get_record_status()
        .await
        .map(|s| s.active)
        .unwrap_or(false)
    {
        session = begin_provisional_recording(app, &client).await;
    }

    // -- цикл событий ------------------------------------------------------
    loop {
        let key_event = async {
            match key_rx.as_mut() {
                Some(rx) => rx.recv().await,
                None => std::future::pending().await,
            }
        };
        tokio::select! {
            incoming = obs_session.events.recv() => {
                let Some(event) = incoming else {
                    return SessionEnd::Disconnected("OBS закрыл соединение".into());
                };
                session = handle_obs_event(app, &client, event, session).await;
            }
            key = key_event => {
                let Some(key) = key else {
                    // канал хоткеев закрыт — движок остановлен, продолжаем без них
                    key_rx = None;
                    continue;
                };
                if let Some(updated) = add_marker(app, &client, &key.flag_id, &session).await {
                    let _ = app.emit("timeline-updated", TimelineUpdated { stem: updated });
                }
            }
            _ = restart_rx.recv() => {
                return SessionEnd::Restart;
            }
        }
    }
}

/// Событие OBS → переход сессии.
async fn handle_obs_event(
    app: &AppHandle,
    client: &ObsClient,
    event: ObsEvent,
    current: Session,
) -> Session {
    match event {
        ObsEvent::RecordStarted { path } => match path {
            Some(p) if !p.trim().is_empty() => begin_recording(app, &p),
            // Имя файла не пришло (старые OBS) — временный stem до стопа.
            _ => begin_provisional_recording(app, client).await,
        },
        ObsEvent::RecordFileChanged { path } => {
            if path.trim().is_empty() {
                return current;
            }
            begin_recording(app, &path)
        }
        ObsEvent::RecordStopped { path } => {
            if let Session::Recording {
                path: timeline_path,
                provisional: true,
            } = &current
            {
                finalize_provisional(app, timeline_path, path.as_deref());
            }
            update_status(app, |s| {
                s.recording = false;
                s.session_stem = None;
            });
            Session::None
        }
        ObsEvent::StreamStarted => match current {
            Session::None => begin_stream(app),
            other => other, // запись приоритетнее стрим-сессии
        },
        ObsEvent::StreamStopped => {
            if matches!(current, Session::Stream { .. }) {
                update_status(app, |s| {
                    s.streaming = false;
                    s.session_stem = None;
                });
                Session::None
            } else {
                current
            }
        }
    }
}

/// Открывает/создаёт таймлайн записи: JSON рядом с видеофайлом (docs/schema.md).
fn begin_recording(app: &AppHandle, video_path: &str) -> Session {
    let video = PathBuf::from(video_path);
    let stem = video_stem(&video);
    let dir = video
        .parent()
        .map(Path::to_path_buf)
        .or_else(|| st_core::tracker_dir().ok())
        .unwrap_or_else(|| PathBuf::from("."));
    let path = dir.join(format!("{stem}.json"));
    ensure_timeline(
        &path,
        Some(
            video
                .file_name()
                .map(|f| f.to_string_lossy().into_owned())
                .unwrap_or_default(),
        ),
        SourceKind::Recording,
    );
    update_status(app, |s| {
        s.recording = true;
        s.streaming = false;
        s.session_stem = Some(stem.clone());
    });
    let _ = app.emit("timeline-updated", TimelineUpdated { stem: stem.clone() });
    Session::Recording {
        path,
        provisional: false,
    }
}

/// Привязка к записи, идущей без нас: имя файла пока неизвестно — временный
/// stem `rec-<timestamp>` (переименуется по реальному stem при остановке).
async fn begin_provisional_recording(app: &AppHandle, client: &ObsClient) -> Session {
    let dir = client
        .get_record_directory()
        .await
        .ok()
        .filter(|d| !d.trim().is_empty())
        .map(PathBuf::from)
        .or_else(|| st_core::tracker_dir().ok())
        .unwrap_or_else(|| PathBuf::from("."));
    let stem = Local::now().format("rec-%Y%m%d-%H%M%S").to_string();
    let path = dir.join(format!("{stem}.json"));
    ensure_timeline(&path, None, SourceKind::Recording);
    update_status(app, |s| {
        s.recording = true;
        s.streaming = false;
        s.session_stem = Some(stem.clone());
    });
    let _ = app.emit("timeline-updated", TimelineUpdated { stem });
    Session::Recording {
        path,
        provisional: true,
    }
}

/// Финализация временной сессии: переименовывает JSON по реальному stem видео
/// и проставляет `source.video_file` (docs/behavior.md → «Крайние случаи»).
fn finalize_provisional(app: &AppHandle, timeline_path: &Path, video_path: Option<&str>) {
    let Some(video_path) = video_path.filter(|p| !p.trim().is_empty()) else {
        return; // имя так и не узнали — оставляем временный файл
    };
    let video = PathBuf::from(video_path);
    let real_stem = video_stem(&video);
    let target = video
        .parent()
        .map(|d| d.join(format!("{real_stem}.json")))
        .unwrap_or_else(|| timeline_path.to_path_buf());
    let Ok(Some(mut tl)) = st_core::load_timeline(timeline_path) else {
        return;
    };
    tl.source.video_file = video.file_name().map(|f| f.to_string_lossy().into_owned());
    if target != timeline_path {
        // Файл с реальным stem мог существовать — объединяем маркеры по id,
        // ничего не теряя.
        if let Ok(Some(mut existing)) = st_core::load_timeline(&target) {
            let known: HashSet<uuid::Uuid> = existing.markers.iter().map(|m| m.id).collect();
            for m in tl.markers {
                if !known.contains(&m.id) {
                    existing.markers.push(m);
                }
            }
            existing.sort_markers();
            tl = existing;
            tl.source.video_file = video.file_name().map(|f| f.to_string_lossy().into_owned());
        }
        if st_core::save_timeline(&target, &tl).is_ok() {
            let _ = std::fs::remove_file(timeline_path);
        }
    } else {
        let _ = st_core::save_timeline(&target, &tl);
    }
    let _ = app.emit("timeline-updated", TimelineUpdated { stem: real_stem });
}

/// Стрим без записи: JSON-таймстемп в каталоге трекера (docs/schema.md).
fn begin_stream(app: &AppHandle) -> Session {
    let stem = Local::now().format("%Y%m%d-%H%M%S").to_string();
    let dir = st_core::tracker_dir().unwrap_or_else(|_| PathBuf::from("."));
    let path = dir.join(format!("{stem}.json"));
    ensure_timeline(&path, None, SourceKind::Stream);
    update_status(app, |s| {
        s.streaming = true;
        s.recording = false;
        s.session_stem = Some(stem.clone());
    });
    let _ = app.emit("timeline-updated", TimelineUpdated { stem: stem.clone() });
    Session::Stream {
        path,
        started: Instant::now(),
    }
}

/// Грузит существующий таймлайн (не теряя маркеры) или создаёт новый.
fn ensure_timeline(path: &Path, video_file: Option<String>, kind: SourceKind) -> Timeline {
    if let Ok(Some(tl)) = st_core::load_timeline(path) {
        return tl;
    }
    let now = Utc::now();
    let source = SourceInfo {
        kind,
        video_file,
        stream_started_at: (kind == SourceKind::Stream).then_some(now),
        recording_started_at: (kind == SourceKind::Recording).then_some(now),
    };
    let tl = Timeline::new(source);
    let _ = st_core::save_timeline(path, &tl);
    tl
}

/// Срабатывание хоткея → новый маркер. Возвращает stem обновлённого файла.
///
/// Каждое нажатие даёт обратную связь (лог + уведомление в UI): вне записи
/// маркер некуда — и это должно быть видно, а не молчать.
async fn add_marker(
    app: &AppHandle,
    client: &ObsClient,
    flag_id: &str,
    session: &Session,
) -> Option<String> {
    let (path, t, kind) = match session {
        Session::Recording { path, .. } => {
            // Таймкод — активное время записи из OBS (паузы исключены).
            let status = client.get_record_status().await.ok()?;
            if !status.active {
                notice(app, "Хоткей вне записи — маркер не сохранён");
                return None;
            }
            (
                path.clone(),
                status.duration_ms as f64 / 1000.0,
                SourceKind::Recording,
            )
        }
        Session::Stream { path, started } => (
            path.clone(),
            started.elapsed().as_secs_f64(),
            SourceKind::Stream,
        ),
        Session::None => {
            notice(
                app,
                "Хоткей вне записи — маркер не сохранён (нет активной записи или стрима)",
            );
            return None;
        }
    };
    let stem = video_stem(&path);
    let mut tl = st_core::load_timeline(&path)
        .ok()
        .flatten()
        .unwrap_or_else(|| ensure_timeline(&path, None, kind));
    tl.add_marker(Marker::new(t, flag_id));
    st_core::save_timeline(&path, &tl).ok()?;
    update_status(app, |s| s.markers_written += 1);
    notice(
        app,
        &format!(
            "🚩 Маркер '{}' записан: {} → {stem}.json",
            flag_id,
            st_core::timefmt::format_hms(t)
        ),
    );
    Some(stem)
}

/// Уведомление в UI + строка в лог.
fn notice(app: &AppHandle, text: &str) {
    eprintln!("[tracker] {text}");
    #[derive(Clone, Serialize)]
    struct Notice {
        text: String,
    }
    let _ = app.emit(
        "tracker-notice",
        Notice {
            text: text.to_string(),
        },
    );
}

/// Обновляет статус и шлёт событие `tracker-status` в UI.
/// При начале/окончании трекинга меняет иконку трея (зелёная = идёт запись в JSON).
fn update_status(app: &AppHandle, f: impl FnOnce(&mut TrackerStatus)) {
    let state = app.state::<AppState>();
    let (snapshot, was_tracking) = {
        let mut status = state.status.lock().unwrap();
        let was = status.recording || status.streaming;
        f(&mut status);
        (status.clone(), was)
    };
    let tracking = snapshot.recording || snapshot.streaming;
    if tracking != was_tracking {
        set_tray_icon(app, tracking);
    }
    let _ = app.emit("tracker-status", snapshot);
}

/// Иконка трея: зелёная — трекинг идёт, обычная (красная) — нет.
fn set_tray_icon(app: &AppHandle, tracking: bool) {
    let bytes: &[u8] = if tracking {
        include_bytes!("../icons/32x32-green.png")
    } else {
        include_bytes!("../icons/32x32.png")
    };
    let Ok(image) = tauri::image::Image::from_bytes(bytes) else {
        return;
    };
    if let Some(tray) = app.tray_by_id("tray") {
        let _ = tray.set_icon(Some(image));
    }
}
