use crate::commands::system::download_ffmpeg;
use crate::*;

#[derive(Serialize, Clone)]
pub struct DynSampleDto {
    pub(crate) t: f64,
    pub(crate) d: f32,
}
#[derive(Clone, Serialize)]
pub struct DynamicStatusDto {
    pub(crate) processed: bool,
    pub(crate) stale: bool,
    pub(crate) samples: Vec<DynSampleDto>,
}
#[derive(Clone, Serialize)]
pub struct DynamicProgressDto {
    percent: u32,
    stage: String,
}

pub(crate) fn dynamic_opts(config: &st_core::Config) -> st_dynamic::AnalyzeOptions {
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
pub fn dynamic_status(state: State<'_, AppState>, video_path: String) -> DynamicStatusDto {
    let opts = dynamic_opts(&state.config.lock().unwrap());
    dynamic_load(&video_path, opts)
}

#[tauri::command]
pub fn dynamic_cancel(state: State<'_, AppState>) {
    state.dynamic_cancel.store(true, Ordering::SeqCst);
}
#[tauri::command]
pub async fn dynamic_process(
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

pub(crate) async fn dynamic_process_inner(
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
