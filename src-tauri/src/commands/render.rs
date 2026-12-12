use crate::commands::tracks::track_media;
use crate::*;

use crate::commands::system::download_ffmpeg;

#[derive(Debug, Clone, serde::Deserialize)]
pub struct WatermarkArg {
    image: String,
    x: u32,
    y: u32,
    w: u32,
    opacity: f64,
}

#[derive(Clone, Serialize)]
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
pub async fn render_clips(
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

pub struct RenderContext {
    input: PathBuf,
    stem: String,
    settings: st_core::ExportConfig,
    subtitles: Vec<st_core::TranscriptSegment>,
    audio_layers: Vec<PathBuf>,
    video_layers: Vec<st_export::VideoLayer>,
    items: Vec<st_core::TrackItem>,
    events: Vec<f64>,
    out_dir: PathBuf,
}

async fn prepare_render(
    app: &AppHandle,
    state: &AppState,
    video_path: &str,
) -> Result<RenderContext, String> {
    let input = PathBuf::from(video_path);
    if !input.exists() {
        return Err(format!("video file not found: {video_path}"));
    }
    let settings = state.config.lock().unwrap().export.clone();
    let stem = video_stem(&input);
    let project_dir = st_core::project_dir(&input);
    let subtitles = if settings.subtitles.enabled {
        st_core::load_transcript(&st_core::transcript_path(&project_dir))
            .map_err(err)?
            .map(|file| file.segments)
            .unwrap_or_default()
    } else {
        Vec::new()
    };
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
    ensure_ffmpeg(app).await?;
    Ok(RenderContext {
        input,
        stem,
        settings,
        subtitles,
        audio_layers,
        video_layers,
        items,
        events,
        out_dir,
    })
}

async fn run_render(
    app: &AppHandle,
    state: &AppState,
    jobs: Vec<st_export::RenderJob>,
) -> Result<RenderReportDto, String> {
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

async fn render_clips_inner(
    app: AppHandle,
    state: &AppState,
    video_path: String,
    clips: Vec<Clip>,
    watermark: Option<WatermarkArg>,
) -> Result<RenderReportDto, String> {
    let ctx = prepare_render(&app, state, &video_path).await?;
    let mut taken = HashSet::new();
    let mut jobs = Vec::new();
    for clip in clips.iter().filter(|c| c.enabled) {
        let name = clip_output_name(&ctx.stem, clip, ctx.settings.container);
        let output = unique_output_path(&ctx.out_dir, &name, &mut taken);
        jobs.push(RenderJob {
            input: ctx.input.clone(),
            output,
            clip: clip.clone(),
            settings: ctx.settings.clone(),
            subtitles: ctx.subtitles.clone(),
            audio_layers: ctx.audio_layers.clone(),
            video_layers: ctx.video_layers.clone(),
            watermark: watermark.clone().map(Into::into),
            items: ctx.items.clone(),
            events: ctx.events.clone(),
        });
    }
    run_render(&app, state, jobs).await
}

#[tauri::command]
pub async fn render_full_video(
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
    let ctx = prepare_render(&app, state, &video_path).await?;
    let duration = st_export::probe_duration_secs(&ctx.input)
        .await
        .ok_or_else(|| "cannot detect the video duration".to_string())?;
    let clip = Clip::new("full", 0.0, duration);
    let mut taken = HashSet::new();
    let name = clip_output_name(&ctx.stem, &clip, ctx.settings.container);
    let output = unique_output_path(&ctx.out_dir, &name, &mut taken);
    let jobs = vec![RenderJob {
        input: ctx.input,
        output,
        clip,
        settings: ctx.settings,
        subtitles: ctx.subtitles,
        audio_layers: ctx.audio_layers,
        video_layers: ctx.video_layers,
        watermark: watermark.map(Into::into),
        items: ctx.items,
        events: ctx.events,
    }];
    run_render(&app, state, jobs).await
}

#[tauri::command]
pub fn cancel_render(state: State<AppState>) {
    state.render_cancel.store(true, Ordering::SeqCst);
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
