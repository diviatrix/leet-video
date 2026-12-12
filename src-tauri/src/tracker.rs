use crate::AppState;
use chrono::{Local, Utc};
use serde::Serialize;
use st_core::{video_stem, ApmSample, Marker, MicSample, SourceInfo, SourceKind, Timeline};
use st_hotkeys::{self as hotkeys, Combo, HotkeyEngine};
use st_obs::{self as obs, ObsClient, ObsEvent};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::mpsc;
use tokio::time::sleep;
const RECONNECT_BACKOFF_MAX: u64 = 30;
fn reconnect_backoff(attempt: u32) -> Duration {
    Duration::from_secs((1u64 << attempt.min(5)).min(RECONNECT_BACKOFF_MAX))
}
const APM_FLUSH_INTERVAL: Duration = Duration::from_secs(5);
#[derive(Debug, Clone, Default, Serialize)]
pub struct TrackerStatus {
    pub obs_connected: bool,
    pub recording: bool,
    pub streaming: bool,
    pub session_stem: Option<String>,
    pub markers_written: u32,
    pub hotkeys_active: bool,
    pub hotkeys_supported: bool,
    pub hotkeys_backend: String,
    pub apm_active: bool,
    pub apm_actions: u32,
    pub mic_active: bool,
    pub mic_level: f32,
    pub error: Option<String>,
}
#[derive(Debug, Clone, Serialize)]
struct TimelineUpdated {
    stem: String,
}
#[derive(Debug, Clone, Serialize)]
struct RecordFinished {
    video: String,
}
enum Session {
    None,
    Recording {
        path: PathBuf,
        video: Option<PathBuf>,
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
fn session_path(session: &Session) -> Option<&Path> {
    match session {
        Session::Recording { path, .. } | Session::Stream { path, .. } => Some(path),
        Session::None => None,
    }
}
async fn session_time(client: &ObsClient, session: &Session) -> Option<f64> {
    match session {
        Session::Recording { .. } => {
            let status = client.get_record_status().await.ok()?;
            if !status.active || status.paused {
                return None;
            }
            Some(status.duration_ms as f64 / 1000.0)
        }
        Session::Stream { started, .. } => Some(started.elapsed().as_secs_f64()),
        Session::None => None,
    }
}
struct ApmSink {
    engine: Option<hotkeys::apm::ApmEngine>,
    buckets: BTreeMap<u64, u32>,
    path: Option<PathBuf>,
    last_t: f64,
    actions: u32,
}
impl ApmSink {
    fn start(
        config: &st_core::Config,
    ) -> (
        Self,
        Option<mpsc::UnboundedReceiver<hotkeys::apm::ApmEvent>>,
    ) {
        let apm = &config.apm;
        let mut engine = None;
        let mut rx = None;
        if apm.keyboard || apm.mouse {
            let settings = hotkeys::apm::ApmSettings {
                keyboard: apm.keyboard,
                mouse: apm.mouse,
                keys: apm.keys.iter().cloned().collect(),
                excluded_apps: apm.excluded_apps.clone(),
            };
            let (e, r) = hotkeys::apm::start_apm(settings);
            engine = Some(e);
            rx = Some(r);
        }
        (
            Self {
                engine,
                buckets: BTreeMap::new(),
                path: None,
                last_t: 0.0,
                actions: 0,
            },
            rx,
        )
    }
    fn record(&mut self, path: &Path, t: f64, n: u32) {
        self.path = Some(path.to_path_buf());
        self.last_t = self.last_t.max(t);
        *self.buckets.entry(t.floor() as u64).or_insert(0) += n;
        self.actions += n;
    }
    fn flush(&mut self, app: &AppHandle, all: bool) {
        if self.buckets.is_empty() {
            return;
        }
        let Some(path) = self.path.clone() else {
            self.buckets.clear();
            return;
        };
        let floor_t = self.last_t.floor() as u64;
        let closed: Vec<u64> = self
            .buckets
            .keys()
            .copied()
            .filter(|k| all || *k < floor_t)
            .collect();
        if closed.is_empty() {
            return;
        }
        let mut samples: Vec<ApmSample> = Vec::with_capacity(closed.len());
        for k in closed {
            if let Some(n) = self.buckets.remove(&k) {
                samples.push(ApmSample { t: k as f64, n });
            }
        }
        let Ok(Some(mut tl)) = st_core::load_timeline(&path) else {
            return;
        };
        for s in &samples {
            tl.upsert_apm(*s);
        }
        if st_core::save_timeline(&path, &tl).is_ok() {
            let stem = video_stem(&path);
            let _ = app.emit("timeline-updated", TimelineUpdated { stem });
            update_status(app, |s| s.apm_actions = self.actions);
        }
    }
}
struct MicSink {
    capture: Option<st_audio::MicCapture>,
    buckets: BTreeMap<u64, f32>,
    path: Option<PathBuf>,
    last_key: u64,
    level: f32,
    error: Option<String>,
}
impl MicSink {
    fn start(config: &st_core::Config) -> (Self, Option<mpsc::UnboundedReceiver<f32>>) {
        let mut capture = None;
        let mut rx = None;
        let mut error = None;
        if config.mic.enabled {
            match st_audio::start_capture(&config.mic.device_id) {
                Ok((c, r)) => {
                    capture = Some(c);
                    rx = Some(r);
                }
                Err(e) => error = Some(e.to_string()),
            }
        }
        (
            Self {
                capture,
                buckets: BTreeMap::new(),
                path: None,
                last_key: 0,
                level: 0.0,
                error,
            },
            rx,
        )
    }
    fn record(&mut self, path: &Path, key: u64, level: f32) {
        self.path = Some(path.to_path_buf());
        self.last_key = self.last_key.max(key);
        let slot = self.buckets.entry(key).or_insert(0.0);
        *slot = slot.max(level);
    }
    fn flush(&mut self, app: &AppHandle, all: bool) {
        if self.buckets.is_empty() {
            return;
        }
        let Some(path) = self.path.clone() else {
            self.buckets.clear();
            return;
        };
        let closed: Vec<u64> = self
            .buckets
            .keys()
            .copied()
            .filter(|k| all || *k < self.last_key)
            .collect();
        if closed.is_empty() {
            return;
        }
        let mut samples: Vec<MicSample> = Vec::with_capacity(closed.len());
        for k in closed {
            if let Some(l) = self.buckets.remove(&k) {
                samples.push(MicSample { t: k as f64, l });
            }
        }
        let Ok(Some(mut tl)) = st_core::load_timeline(&path) else {
            return;
        };
        for s in &samples {
            tl.upsert_mic(*s);
        }
        if st_core::save_timeline(&path, &tl).is_ok() {
            let stem = video_stem(&path);
            let _ = app.emit("timeline-updated", TimelineUpdated { stem });
        }
    }
}
struct Captures {
    _hotkeys: Option<HotkeyEngine>,
    key_rx: Option<mpsc::UnboundedReceiver<hotkeys::KeyEvent>>,
    apm: ApmSink,
    apm_rx: Option<mpsc::UnboundedReceiver<hotkeys::apm::ApmEvent>>,
    mic: MicSink,
    mic_rx: Option<mpsc::UnboundedReceiver<f32>>,
}
impl Captures {
    fn start(app: &AppHandle, config: &st_core::Config) -> Self {
        let support = hotkeys::support();
        let supported = support != hotkeys::HotkeySupport::None;
        let backend = match support {
            hotkeys::HotkeySupport::Global => "polling",
            hotkeys::HotkeySupport::XGrab => "XGrabKey",
            hotkeys::HotkeySupport::Portal => "system portal",
            hotkeys::HotkeySupport::None => "—",
        };
        let mut bindings: Vec<(String, Combo)> = Vec::new();
        for (action, spec) in [
            (
                "__action_chat_overlay",
                config.hotkeys.chat_overlay.as_str(),
            ),
            ("__action_stream", config.hotkeys.stream.as_str()),
            ("__action_record", config.hotkeys.record.as_str()),
            ("__action_both", config.hotkeys.both.as_str()),
        ] {
            if spec.trim().is_empty() {
                continue;
            }
            match hotkeys::parse_combo(spec) {
                Ok(combo) => bindings.push((action.to_string(), combo)),
                Err(e) => update_status(app, |s| s.error = Some(e.to_string())),
            }
        }
        for flag in &config.flags {
            if flag.hotkey.trim().is_empty() {
                continue;
            }
            match hotkeys::parse_combo(&flag.hotkey) {
                Ok(combo) => bindings.push((flag.id.clone(), combo)),
                Err(e) => update_status(app, |s| s.error = Some(e.to_string())),
            }
        }
        let mut engine = None;
        let mut key_rx = None;
        if supported && !bindings.is_empty() {
            match hotkeys::start(bindings, Some(app.config().identifier.clone())) {
                Ok((e, rx)) => {
                    engine = Some(e);
                    key_rx = Some(rx);
                }
                Err(e) => update_status(app, |s| s.error = Some(e.to_string())),
            }
        }
        update_status(app, |s| {
            s.hotkeys_supported = supported;
            s.hotkeys_backend = backend.to_string();
            s.hotkeys_active = key_rx.is_some();
            if !supported {
                s.error = Some(
                    "Hotkeys unavailable: no system handler — markers can only be added in the editor"
                        .into(),
                );
            }
        });
        let (apm, apm_rx) = ApmSink::start(config);
        update_status(app, |s| s.apm_active = apm.engine.is_some());
        let (mut mic, mic_rx) = MicSink::start(config);
        update_status(app, |s| {
            s.mic_active = mic.capture.is_some();
            s.mic_level = 0.0;
            if let Some(e) = mic.error.take() {
                s.error = Some(e);
            }
        });
        Self {
            _hotkeys: engine,
            key_rx,
            apm,
            apm_rx,
            mic,
            mic_rx,
        }
    }
    fn flush_all(&mut self, app: &AppHandle) {
        self.apm.flush(app, true);
        self.mic.flush(app, true);
    }
    fn discard_pending(&mut self) {
        while self.key_rx.as_mut().is_some_and(|rx| rx.try_recv().is_ok()) {}
        while self.apm_rx.as_mut().is_some_and(|rx| rx.try_recv().is_ok()) {}
        while self.mic_rx.as_mut().is_some_and(|rx| rx.try_recv().is_ok()) {}
    }
}
pub async fn run(app: AppHandle, mut restart_rx: mpsc::UnboundedReceiver<()>) {
    loop {
        let config = { app.state::<AppState>().config.lock().unwrap().clone() };
        let mut captures = Captures::start(&app, &config);
        run_obs(&app, &config, &mut captures, &mut restart_rx).await;
    }
}
async fn run_obs(
    app: &AppHandle,
    config: &st_core::Config,
    captures: &mut Captures,
    restart_rx: &mut mpsc::UnboundedReceiver<()>,
) {
    let mut attempt = 0u32;
    loop {
        let mut obs_session = loop {
            tokio::select! {
                res = obs::connect(&config.obs) => match res {
                    Ok(session) => break session,
                    Err(e) => {
                        update_status(app, |s| s.error = Some(e.to_string()));
                        tokio::select! {
                            _ = sleep(reconnect_backoff(attempt)) => {
                                attempt += 1;
                                captures.discard_pending();
                                continue;
                            }
                            _ = restart_rx.recv() => return,
                        }
                    }
                },
                _ = restart_rx.recv() => return,
            }
        };
        attempt = 0;
        let client = obs_session.client.clone();
        *app.state::<AppState>().obs_client.lock().unwrap() = Some(client.clone());
        captures.discard_pending();
        update_status(app, |s| {
            s.obs_connected = true;
            s.error = None;
        });
        let end = connected_loop(app, &client, &mut obs_session, captures, restart_rx).await;
        *app.state::<AppState>().obs_client.lock().unwrap() = None;
        captures.flush_all(app);
        match end {
            SessionEnd::Restart => return,
            SessionEnd::Disconnected(reason) => {
                update_status(app, |s| {
                    s.error = Some(reason);
                    s.obs_connected = false;
                    s.recording = false;
                    s.streaming = false;
                    s.session_stem = None;
                });
                tokio::select! {
                    _ = sleep(reconnect_backoff(attempt)) => {}
                    _ = restart_rx.recv() => return,
                }
                attempt += 1;
                captures.discard_pending();
            }
        }
    }
}
async fn connected_loop(
    app: &AppHandle,
    client: &ObsClient,
    obs_session: &mut obs::ObsSession,
    captures: &mut Captures,
    restart_rx: &mut mpsc::UnboundedReceiver<()>,
) -> SessionEnd {
    let mut session = Session::None;
    if client
        .get_record_status()
        .await
        .map(|s| s.active)
        .unwrap_or(false)
    {
        session = begin_provisional_recording(app, client).await;
    }
    if matches!(session, Session::None)
        && client
            .get_stream_status()
            .await
            .map(|s| s.active)
            .unwrap_or(false)
    {
        session = begin_stream(app);
    }
    let mut apm_flush = tokio::time::interval(APM_FLUSH_INTERVAL);
    loop {
        let key_event = async {
            match captures.key_rx.as_mut() {
                Some(rx) => rx.recv().await,
                None => std::future::pending().await,
            }
        };
        let apm_event = async {
            match captures.apm_rx.as_mut() {
                Some(rx) => rx.recv().await,
                None => std::future::pending().await,
            }
        };
        let mic_event = async {
            match captures.mic_rx.as_mut() {
                Some(rx) => rx.recv().await,
                None => std::future::pending().await,
            }
        };
        tokio::select! {
            incoming = obs_session.events.recv() => {
                let Some(event) = incoming else {
                    return SessionEnd::Disconnected("OBS closed the connection".into());
                };
                let before = session_path(&session).map(Path::to_path_buf);
                session = handle_obs_event(app, client, event, session).await;
                if session_path(&session).map(Path::to_path_buf) != before {
                    captures.flush_all(app);
                }
            }
            key = key_event => {
                let Some(key) = key else {
                    captures.key_rx = None;
                    continue;
                };
                match key.flag_id.as_str() {
                    "__action_chat_overlay" => toggle_chat_overlay(app),
                    "__action_stream" => toggle_obs(app, client, ObsToggle::Stream).await,
                    "__action_record" => toggle_obs(app, client, ObsToggle::Record).await,
                    "__action_both" => toggle_obs(app, client, ObsToggle::Both).await,
                    flag_id => {
                        if let Some(updated) = add_marker(app, client, flag_id, &session).await {
                            let _ = app.emit("timeline-updated", TimelineUpdated { stem: updated });
                        }
                    }
                }
            }
            ev = apm_event => {
                if ev.is_none() {
                    captures.apm_rx = None;
                    continue;
                }
                let mut n = 1u32;
                while captures.apm_rx.as_mut().is_some_and(|rx| rx.try_recv().is_ok()) {
                    n += 1;
                }
                if let (Some(t), Some(path)) =
                    (session_time(client, &session).await, session_path(&session))
                {
                    captures.apm.record(path, t, n);
                }
            }
            level = mic_event => {
                let Some(level) = level else {
                    captures.mic_rx = None;
                    continue;
                };
                let mut levels = vec![level];
                while let Some(rx) = captures.mic_rx.as_mut() {
                    match rx.try_recv() {
                        Ok(v) => levels.push(v),
                        Err(_) => break,
                    }
                }
                if let (Some(t), Some(path)) =
                    (session_time(client, &session).await, session_path(&session))
                {
                    let base = (t - 0.5).floor() as i64;
                    let count = levels.len() as i64;
                    for (i, lv) in levels.iter().enumerate() {
                        let key = (base - (count - 1 - i as i64)).max(0) as u64;
                        captures.mic.record(path, key, *lv);
                    }
                }
                captures.mic.level = levels[levels.len() - 1];
                update_status(app, |s| s.mic_level = captures.mic.level);
            }
            _ = apm_flush.tick() => {
                captures.apm.flush(app, false);
                captures.mic.flush(app, false);
            }
            _ = restart_rx.recv() => {
                return SessionEnd::Restart;
            }
        }
    }
}
async fn handle_obs_event(
    app: &AppHandle,
    client: &ObsClient,
    event: ObsEvent,
    current: Session,
) -> Session {
    match event {
        ObsEvent::RecordStarted { path } => {
            notice(app, "recording_started", &[]);
            match path {
                Some(p) if !p.trim().is_empty() => begin_recording(app, &p),
                _ => begin_provisional_recording(app, client).await,
            }
        }
        ObsEvent::RecordFileChanged { path } => {
            if path.trim().is_empty() {
                return current;
            }
            begin_recording(app, &path)
        }
        ObsEvent::RecordStopped { path } => {
            let session_video = match &current {
                Session::Recording { video, .. } => video.clone(),
                _ => None,
            };
            if let Session::Recording {
                path: timeline_path,
                provisional: true,
                ..
            } = &current
            {
                finalize_provisional(app, timeline_path, path.as_deref());
            }
            let video = path
                .filter(|p| !p.trim().is_empty())
                .map(PathBuf::from)
                .or(session_video);
            if let Some(video) = video {
                let _ = app.emit(
                    "record-finished",
                    RecordFinished {
                        video: video.to_string_lossy().into_owned(),
                    },
                );
            }
            update_status(app, |s| {
                s.recording = false;
                s.session_stem = None;
            });
            Session::None
        }
        ObsEvent::StreamStarted => {
            if let Err(e) = crate::commands::chat::chat_stream_started(app) {
                notice(app, "chat_start_failed", &[&e.0]);
            }
            match current {
                Session::None => {
                    notice(app, "stream_started", &[]);
                    begin_stream(app)
                }
                other => other,
            }
        }
        ObsEvent::StreamStopped => {
            crate::commands::chat::chat_stream_stopped(app);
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
fn begin_recording(app: &AppHandle, video_path: &str) -> Session {
    let video = PathBuf::from(video_path);
    let stem = video_stem(&video);
    let dir = match st_core::ensure_project_dir(&video) {
        Ok(d) => d,
        Err(e) => {
            update_status(app, |s| s.error = Some(e.to_string()));
            return Session::None;
        }
    };
    let path = st_core::timeline_path(&dir);
    if let Err(e) = ensure_timeline(
        &path,
        Some(
            video
                .file_name()
                .map(|f| f.to_string_lossy().into_owned())
                .unwrap_or_default(),
        ),
        SourceKind::Recording,
    ) {
        update_status(app, |s| s.error = Some(e));
        return Session::None;
    }
    update_status(app, |s| {
        s.recording = true;
        s.session_stem = Some(stem.clone());
    });
    let _ = app.emit("timeline-updated", TimelineUpdated { stem: stem.clone() });
    Session::Recording {
        path,
        video: Some(video),
        provisional: false,
    }
}
async fn begin_provisional_recording(app: &AppHandle, client: &ObsClient) -> Session {
    let cfg = app.state::<AppState>().config.lock().unwrap().clone();
    let record_dir = client
        .get_record_directory()
        .await
        .ok()
        .filter(|d| !d.trim().is_empty())
        .map(PathBuf::from);
    let dir = match st_core::session_json_dir(&cfg.data, record_dir.as_deref()) {
        Ok(d) => d,
        Err(e) => {
            update_status(app, |s| s.error = Some(e.to_string()));
            return Session::None;
        }
    };
    let stem = Local::now().format("rec-%Y%m%d-%H%M%S").to_string();
    let path = dir.join(format!("{stem}.json"));
    if let Err(e) = ensure_timeline(&path, None, SourceKind::Recording) {
        update_status(app, |s| s.error = Some(e));
        return Session::None;
    }
    update_status(app, |s| {
        s.recording = true;
        s.session_stem = Some(stem.clone());
    });
    let _ = app.emit("timeline-updated", TimelineUpdated { stem });
    Session::Recording {
        path,
        video: None,
        provisional: true,
    }
}
fn finalize_provisional(app: &AppHandle, timeline_path: &Path, video_path: Option<&str>) {
    let Some(video_path) = video_path.filter(|p| !p.trim().is_empty()) else {
        return;
    };
    let video = PathBuf::from(video_path);
    let real_stem = video_stem(&video);
    let target = st_core::ensure_project_dir(&video)
        .map(|dir| st_core::timeline_path(&dir))
        .unwrap_or_else(|_| timeline_path.to_path_buf());
    let Ok(Some(mut tl)) = st_core::load_timeline(timeline_path) else {
        return;
    };
    tl.source.video_file = video.file_name().map(|f| f.to_string_lossy().into_owned());
    if target != timeline_path {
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
fn begin_stream(app: &AppHandle) -> Session {
    let cfg = app.state::<AppState>().config.lock().unwrap().clone();
    let stem = Local::now().format("%Y%m%d-%H%M%S").to_string();
    let dir = match st_core::data_dir(&cfg.data) {
        Ok(d) => d,
        Err(e) => {
            update_status(app, |s| s.error = Some(e.to_string()));
            return Session::None;
        }
    };
    let path = dir.join(format!("{stem}.json"));
    if let Err(e) = ensure_timeline(&path, None, SourceKind::Stream) {
        update_status(app, |s| s.error = Some(e));
        return Session::None;
    }
    update_status(app, |s| {
        s.streaming = true;
        s.session_stem = Some(stem.clone());
    });
    let _ = app.emit("timeline-updated", TimelineUpdated { stem: stem.clone() });
    Session::Stream {
        path,
        started: Instant::now(),
    }
}
fn ensure_timeline(
    path: &Path,
    video_file: Option<String>,
    kind: SourceKind,
) -> Result<Timeline, String> {
    if let Ok(Some(tl)) = st_core::load_timeline(path) {
        return Ok(tl);
    }
    let now = Utc::now();
    let source = SourceInfo {
        kind,
        video_file,
        stream_started_at: (kind == SourceKind::Stream).then_some(now),
        recording_started_at: (kind == SourceKind::Recording).then_some(now),
    };
    let tl = Timeline::new(source);
    st_core::save_timeline(path, &tl).map_err(|e| e.to_string())?;
    Ok(tl)
}
#[derive(Clone, Copy)]
enum ObsToggle {
    Record,
    Stream,
    Both,
}

fn toggle_chat_overlay(app: &AppHandle) {
    let cfg = app.state::<AppState>().config.lock().unwrap().chat.clone();
    if !cfg.enabled || cfg.channel.trim().is_empty() {
        notice(app, "chat_not_configured", &[]);
        return;
    }
    if app.get_webview_window("chat").is_some() {
        let _ = crate::commands::chat::chat_overlay_close(app.clone());
    } else if let Err(e) = crate::commands::chat::chat_overlay_open(app.clone()) {
        notice(app, "chat_start_failed", &[&e.0]);
    }
}

async fn toggle_obs(app: &AppHandle, client: &ObsClient, which: ObsToggle) {
    let (recording, streaming) = {
        let state = app.state::<AppState>();
        let s = state.status.lock().unwrap();
        (s.recording, s.streaming)
    };
    let steps: &[(&str, bool)] = match which {
        ObsToggle::Record => &[("Record", recording)],
        ObsToggle::Stream => &[("Stream", streaming)],
        ObsToggle::Both => &[
            ("Stream", streaming || recording),
            ("Record", streaming || recording),
        ],
    };
    for (target, active) in steps {
        let req = if *active {
            format!("Stop{target}")
        } else {
            format!("Start{target}")
        };
        if let Err(e) = client.call(&req, None).await {
            notice(app, "obs_action_failed", &[&req, &e.to_string()]);
        }
    }
}

async fn add_marker(
    app: &AppHandle,
    client: &ObsClient,
    flag_id: &str,
    session: &Session,
) -> Option<String> {
    let (path, t, kind) = match session {
        Session::Recording { path, .. } => {
            let status = client.get_record_status().await.ok()?;
            if !status.active {
                notice(app, "hotkey_outside_recording", &[]);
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
            notice(app, "hotkey_outside_recording", &[]);
            return None;
        }
    };
    let stem = video_stem(&path);
    let mut tl = match st_core::load_timeline(&path).ok().flatten() {
        Some(tl) => tl,
        None => match ensure_timeline(&path, None, kind) {
            Ok(tl) => tl,
            Err(e) => {
                update_status(app, |s| s.error = Some(e));
                return None;
            }
        },
    };
    tl.add_marker(Marker::new(t, flag_id));
    st_core::save_timeline(&path, &tl).ok()?;
    update_status(app, |s| s.markers_written += 1);
    notice(
        app,
        "marker_saved",
        &[flag_id, &st_core::timefmt::format_hms(t), &stem],
    );
    Some(stem)
}
pub(crate) fn notice(app: &AppHandle, key: &str, args: &[&str]) {
    eprintln!("[tracker] {key} {args:?}");
    #[derive(Clone, Serialize)]
    struct Notice {
        key: String,
        args: Vec<String>,
    }
    let _ = app.emit(
        "tracker-notice",
        Notice {
            key: key.to_string(),
            args: args.iter().map(|s| s.to_string()).collect(),
        },
    );
}
fn update_status(app: &AppHandle, f: impl FnOnce(&mut TrackerStatus)) {
    let state = app.state::<AppState>();
    let (snapshot, was_tray) = {
        let mut status = state.status.lock().unwrap();
        let was = tray_state_of(&status);
        f(&mut status);
        (status.clone(), was)
    };
    let tray_now = tray_state_of(&snapshot);
    if tray_now != was_tray {
        set_tray_icon(app, tray_now);
    }
    let _ = app.emit("tracker-status", snapshot);
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TrayState {
    Idle,
    Active,
    Spinning,
}
fn tray_state_of(s: &TrackerStatus) -> TrayState {
    if s.recording || s.streaming {
        TrayState::Spinning
    } else if s.obs_connected {
        TrayState::Active
    } else {
        TrayState::Idle
    }
}
const SPIN_FRAMES: usize = 24;
const SPIN_STEP: Duration = Duration::from_millis(125);
static SPIN_ICONS: OnceLock<Vec<tauri::image::Image<'static>>> = OnceLock::new();
static ICON_ANIM: Mutex<Option<tauri::async_runtime::JoinHandle<()>>> = Mutex::new(None);
fn spin_icons() -> &'static [tauri::image::Image<'static>] {
    SPIN_ICONS.get_or_init(|| {
        let master = image::load_from_memory(include_bytes!("../icons/128x128-active.png"))
            .expect("active icon decodes")
            .into_rgba8();
        let (w, h) = master.dimensions();
        let cx = w as f32 / 2.0 - 0.5;
        let cy = h as f32 / 2.0 - 0.5;
        (0..SPIN_FRAMES)
            .map(|i| {
                let (sin, cos) = (std::f32::consts::TAU * i as f32 / SPIN_FRAMES as f32).sin_cos();
                let mut frame = image::RgbaImage::new(w, h);
                for (x, y, px) in frame.enumerate_pixels_mut() {
                    let dx = x as f32 - cx;
                    let dy = y as f32 - cy;
                    *px = bilinear_sample(
                        &master,
                        cos * dx + sin * dy + cx,
                        -sin * dx + cos * dy + cy,
                    );
                }
                let small =
                    image::imageops::resize(&frame, 32, 32, image::imageops::FilterType::Lanczos3);
                tauri::image::Image::new_owned(small.into_raw(), 32, 32)
            })
            .collect()
    })
}
fn bilinear_sample(img: &image::RgbaImage, x: f32, y: f32) -> image::Rgba<u8> {
    let (w, h) = img.dimensions();
    if x < 0.0 || y < 0.0 || x > w as f32 - 1.0 || y > h as f32 - 1.0 {
        return image::Rgba([0, 0, 0, 0]);
    }
    let x0 = x.floor() as u32;
    let y0 = y.floor() as u32;
    let x1 = (x0 + 1).min(w - 1);
    let y1 = (y0 + 1).min(h - 1);
    let fx = x - x0 as f32;
    let fy = y - y0 as f32;
    let p00 = img.get_pixel(x0, y0).0;
    let p10 = img.get_pixel(x1, y0).0;
    let p01 = img.get_pixel(x0, y1).0;
    let p11 = img.get_pixel(x1, y1).0;
    let mut out = [0u8; 4];
    for (c, slot) in out.iter_mut().enumerate() {
        let top = p00[c] as f32 * (1.0 - fx) + p10[c] as f32 * fx;
        let bot = p01[c] as f32 * (1.0 - fx) + p11[c] as f32 * fx;
        *slot = (top * (1.0 - fy) + bot * fy).round() as u8;
    }
    image::Rgba(out)
}
fn set_tray_icon(app: &AppHandle, state: TrayState) {
    let mut anim = ICON_ANIM.lock().unwrap();
    if let Some(handle) = anim.take() {
        handle.abort();
    }
    let Some(tray) = app.tray_by_id("tray") else {
        return;
    };
    if state == TrayState::Spinning {
        let icons = spin_icons();
        let _ = tray.set_icon(Some(icons[0].clone()));
        let app = app.clone();
        *anim = Some(tauri::async_runtime::spawn(async move {
            let mut ticker = tokio::time::interval(SPIN_STEP);
            ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            ticker.tick().await;
            let mut i = 1usize;
            loop {
                ticker.tick().await;
                let guard = match ICON_ANIM.try_lock() {
                    Ok(guard) => guard,
                    Err(_) => continue,
                };
                if guard.is_none() {
                    break;
                }
                if let Some(tray) = app.tray_by_id("tray") {
                    let _ = tray.set_icon(Some(icons[i].clone()));
                }
                i = (i + 1) % SPIN_FRAMES;
            }
        }));
    } else {
        let bytes: &[u8] = if state == TrayState::Active {
            include_bytes!("../icons/32x32-active.png")
        } else {
            include_bytes!("../icons/32x32.png")
        };
        if let Ok(image) = tauri::image::Image::from_bytes(bytes) {
            let _ = tray.set_icon(Some(image));
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn spin_frames_are_valid() {
        let frames = spin_icons();
        assert_eq!(frames.len(), SPIN_FRAMES);
        for frame in frames {
            assert_eq!(frame.width(), 32);
            assert_eq!(frame.height(), 32);
            assert_eq!(frame.rgba().len(), 32 * 32 * 4);
        }
    }
    #[test]
    fn spin_frames_differ() {
        let frames = spin_icons();
        assert!(frames[0].rgba() != frames[1].rgba());
        assert!(frames[0].rgba() != frames[SPIN_FRAMES - 1].rgba());
    }
}
