use crate::commands::dynamic::dynamic_opts;
use crate::*;

use crate::commands::system::download_ffmpeg;

#[derive(Clone, Serialize)]
pub struct TrackSampleDto {
    t: f64,
    v: f32,
}
#[derive(Clone, Serialize)]
pub struct TrackStatusDto {
    processed: bool,
    stale: bool,
    samples: Vec<TrackSampleDto>,
}
#[derive(Clone, Serialize)]
pub struct TrackProgressDto {
    id: String,
    percent: u32,
    stage: String,
}

pub(crate) fn track_media(project_dir: &Path, file: &str) -> PathBuf {
    let p = PathBuf::from(file.trim());
    if p.is_absolute() {
        return p;
    }
    let local = project_dir.join(&p);
    if local.exists() {
        return local;
    }
    project_dir.parent().map(|d| d.join(&p)).unwrap_or(p)
}

fn track_status_from(
    project_dir: &Path,
    track: &st_core::Track,
    opts: st_dynamic::AnalyzeOptions,
) -> Result<TrackStatusDto, AppError> {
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
pub fn save_tracks_file(project_dir: String, tracks: st_core::TracksFile) -> Result<(), AppError> {
    let dir = PathBuf::from(&project_dir);
    let primary_id = st_core::load_tracks(&dir)
        .ok()
        .flatten()
        .and_then(|t| t.primary_id());
    tracks.validate(primary_id)?;
    st_core::save_tracks(&dir, &tracks).map_err(err)
}

#[tauri::command]
pub fn add_track(
    project_dir: String,
    kind: st_core::TrackKind,
    file: String,
    name: String,
) -> Result<st_core::TracksFile, AppError> {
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
pub fn delete_track(
    project_dir: String,
    track_id: String,
) -> Result<st_core::TracksFile, AppError> {
    let dir = PathBuf::from(&project_dir);
    let mut tracks = st_core::load_tracks(&dir)
        .map_err(err)?
        .ok_or_else(|| "no tracks".to_string())?;
    let id = Uuid::parse_str(&track_id).map_err(err)?;
    if tracks.primary_id() == Some(id) {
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
pub fn track_status(
    state: State<'_, AppState>,
    project_dir: String,
    track_id: String,
) -> Result<TrackStatusDto, AppError> {
    let dir = PathBuf::from(&project_dir);
    let tracks = st_core::load_tracks(&dir)
        .map_err(err)?
        .ok_or_else(|| "no tracks".to_string())?;
    let track = tracks
        .tracks
        .iter()
        .find(|t| t.id.to_string() == track_id)
        .ok_or_else(|| AppError::from("track not found"))?;
    let opts = dynamic_opts(&state.config.lock().unwrap());
    track_status_from(&dir, track, opts)
}

#[tauri::command]
pub async fn track_cancel(state: State<'_, AppState>) -> Result<(), AppError> {
    state.track_cancel.store(true, Ordering::SeqCst);
    Ok(())
}

fn find_track_mut<'a>(
    tracks: &'a mut st_core::TracksFile,
    track_id: &str,
) -> Result<&'a mut st_core::Track, AppError> {
    tracks
        .tracks
        .iter_mut()
        .find(|t| t.id.to_string() == track_id)
        .ok_or_else(|| AppError::from("track not found"))
}

#[tauri::command]
pub fn add_overlay_item(
    project_dir: String,
    track_id: String,
    kind: String,
    source: String,
    text: String,
    start: f64,
    end: f64,
) -> Result<st_core::TracksFile, AppError> {
    let dir = PathBuf::from(&project_dir);
    let mut tracks = st_core::load_tracks(&dir)
        .map_err(err)?
        .ok_or_else(|| "no tracks".to_string())?;
    let kind = match kind.as_str() {
        "image" => st_core::ItemKind::Image,
        "text" => st_core::ItemKind::Text,
        "audio" => st_core::ItemKind::Audio,
        other => return Err(format!("unknown item kind: {other}").into()),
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
pub fn update_overlay_item(
    project_dir: String,
    track_id: String,
    item: st_core::TrackItem,
) -> Result<st_core::TracksFile, AppError> {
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
pub fn delete_overlay_item(
    project_dir: String,
    track_id: String,
    item_id: String,
) -> Result<st_core::TracksFile, AppError> {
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
pub async fn track_process(
    app: AppHandle,
    state: State<'_, AppState>,
    project_dir: String,
    track_id: String,
    mode: Option<String>,
) -> Result<TrackStatusDto, AppError> {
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
) -> Result<TrackStatusDto, AppError> {
    let dir = PathBuf::from(project_dir);
    let tracks = st_core::load_tracks(&dir)
        .map_err(err)?
        .ok_or_else(|| "no tracks".to_string())?;
    let track = tracks
        .tracks
        .iter()
        .find(|t| t.id.to_string() == track_id)
        .ok_or_else(|| AppError::from("track not found"))?
        .clone();
    if track.file.trim().is_empty() {
        return Err("track has no source file".into());
    }
    let media = track_media(&dir, &track.file);
    if !media.exists() {
        return Err(format!("media file not found: {}", media.display()).into());
    }
    if cfg!(windows) && (st_export::find_ffmpeg().is_err() || st_export::find_ffprobe().is_err()) {
        download_ffmpeg(app.clone()).await?;
    }
    let ffmpeg = st_export::find_ffmpeg().map_err(err)?;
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
            .map_err(err)?;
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
        let ffprobe = st_export::find_ffprobe().map_err(err)?;
        let opts = dynamic_opts(&state.config.lock().unwrap());
        let cancel = state.track_cancel.clone();
        let progress = move |p: st_dynamic::AnalyzeProgress| {
            emit_progress(p.percent, p.stage);
        };
        let file = st_dynamic::analyze(&media, &ffmpeg, &ffprobe, opts, &cancel, progress)
            .await
            .map_err(err)?;
        st_dynamic::write_vdyn(&st_core::track_cache_path(&dir, &track.id, "vdyn"), &file)
            .map_err(err)?;
    }
    let opts = dynamic_opts(&state.config.lock().unwrap());
    track_status_from(&dir, &track, opts)
}
