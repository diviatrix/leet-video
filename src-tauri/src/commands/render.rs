use crate::commands::project::{
    load_project_file, media_import, media_source_path, read_media_file, read_timeline,
};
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
) -> Result<RenderReportDto, AppError> {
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

pub(crate) async fn ensure_ffmpeg(app: &AppHandle) -> Result<(), AppError> {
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
    let primary_id = tracks.primary;
    let mut audio = Vec::new();
    let mut video = Vec::new();
    let mut items = Vec::new();
    for track in tracks.tracks.into_iter().rev() {
        if track.muted {
            continue;
        }
        for mut item in track.items.into_iter().rev() {
            item.source = track_media(project_dir, &item.source)
                .to_string_lossy()
                .into_owned();
            items.push(item);
        }
        if track.id == primary_id || track.file.trim().is_empty() {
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
) -> Result<RenderContext, AppError> {
    let input = PathBuf::from(video_path);
    if !input.exists() {
        return Err(format!("video file not found: {video_path}").into());
    }
    let settings = state.config.lock().unwrap().export.clone();
    let stem = video_stem(&input);
    let project_dir = st_core::project_dir(&input);
    let subtitles = if settings.subtitles.enabled {
        media_transcript_segments(&project_dir, &input)?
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
) -> Result<RenderReportDto, AppError> {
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
    let report = render_queue(jobs, cancel, &progress).await.map_err(err)?;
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
) -> Result<RenderReportDto, AppError> {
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
) -> Result<RenderReportDto, AppError> {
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
) -> Result<RenderReportDto, AppError> {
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

fn media_transcript_segments(
    dir: &Path,
    video: &Path,
) -> Result<Vec<st_core::TranscriptSegment>, AppError> {
    if let Ok(json) = std::fs::read_to_string(st_core::manifest_path(dir)) {
        if let Ok(file) = st_core::ProjectFile::from_json(&json) {
            let video_str = video.to_string_lossy().into_owned();
            let media = file.imports.iter().find(|i| {
                i.kind.is_media()
                    && (i.origin == video_str
                        || media_source_path(dir, i) == video
                        || Path::new(&i.origin).file_name() == video.file_name())
            });
            if let Some(media) = media {
                let transcript = file.imports.iter().find(|i| {
                    i.parent == Some(media.id) && i.kind == st_core::ImportKind::Transcript
                });
                if let Some(transcript) = transcript {
                    let data = st_core::load_transcript(&dir.join(&transcript.data))
                        .map_err(err)?
                        .ok_or_else(|| {
                            AppError::from(format!("transcript data missing: {}", transcript.data))
                        })?;
                    return Ok(data.segments);
                }
            }
        }
    }
    Ok(st_core::load_transcript(&st_core::transcript_path(dir))
        .map_err(err)?
        .map(|file| file.segments)
        .unwrap_or_default())
}

struct SequencePlan {
    inputs: Vec<st_export::SequenceInput>,
    layers: Vec<st_export::SequenceLayer>,
    audios: Vec<st_export::SequenceAudio>,
    extent: f64,
    canvas_media: Option<PathBuf>,
}

fn sequence_input(path: PathBuf, seek: f64) -> st_export::SequenceInput {
    st_export::SequenceInput { path, seek }
}

fn sequence_plan(
    dir: &Path,
    project: &st_core::ProjectFile,
    timeline: &st_core::TimelineFile,
) -> Result<SequencePlan, AppError> {
    let mut plan = SequencePlan {
        inputs: Vec::new(),
        layers: Vec::new(),
        audios: Vec::new(),
        extent: 0.0,
        canvas_media: None,
    };
    for track in &timeline.tracks {
        if track.kind == st_core::TimelineTrackKind::Info {
            continue;
        }
        for clip in &track.clips {
            plan.extent = plan.extent.max(clip.end);
        }
    }
    let mut canvas_key: Option<(u8, usize)> = None;
    for (index, track) in timeline.tracks.iter().enumerate() {
        if track.kind != st_core::TimelineTrackKind::Video {
            continue;
        }
        let mut clips: Vec<&st_core::TimelineClip> = track.clips.iter().collect();
        clips.sort_by(|a, b| {
            a.start
                .partial_cmp(&b.start)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        for clip in clips {
            if clip.kind != st_core::ClipKind::Video {
                continue;
            }
            let key = (u8::from(track.muted), index);
            if canvas_key.is_none_or(|current| key < current) {
                let record = media_import(project, clip.import.unwrap_or_default())?;
                plan.canvas_media = Some(media_source_path(dir, record));
                canvas_key = Some(key);
            }
        }
    }
    for track in timeline.tracks.iter().rev() {
        if track.kind != st_core::TimelineTrackKind::Video || track.muted {
            continue;
        }
        let mut clips: Vec<&st_core::TimelineClip> = track.clips.iter().collect();
        clips.sort_by(|a, b| {
            a.start
                .partial_cmp(&b.start)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        for clip in clips {
            match clip.kind {
                st_core::ClipKind::Text => {
                    plan.layers.push(st_export::SequenceLayer {
                        kind: st_export::SequenceLayerKind::Text {
                            text: clip.text.clone().unwrap_or_default(),
                            x: clip.x.unwrap_or(0.05),
                            y: clip.y.unwrap_or(0.05),
                            size: clip.size.unwrap_or(0.08),
                            opacity: clip.opacity.unwrap_or(1.0),
                            color: clip.color.clone().unwrap_or_else(|| "#ffffff".to_string()),
                        },
                        start: clip.start,
                        end: clip.end,
                    });
                }
                st_core::ClipKind::Image | st_core::ClipKind::Video => {
                    let import = clip.import.ok_or_else(|| {
                        AppError::from(format!("clip {}: no media import", clip.id))
                    })?;
                    let record = media_import(project, import)?;
                    let meta = read_media_file(dir, record)?;
                    let path = media_source_path(dir, record);
                    if !path.is_file() {
                        return Err(AppError::from(format!(
                            "media file not found: {}",
                            path.display()
                        )));
                    }
                    let is_video = clip.kind == st_core::ClipKind::Video;
                    let input = plan.inputs.len();
                    plan.inputs.push(sequence_input(
                        path,
                        if is_video {
                            clip.in_point.unwrap_or_default()
                        } else {
                            0.0
                        },
                    ));
                    if is_video {
                        plan.layers.push(st_export::SequenceLayer {
                            kind: st_export::SequenceLayerKind::Video {
                                input,
                                duration: clip.duration(),
                                crop: clip.crop,
                                x: clip.x.unwrap_or_default(),
                                y: clip.y.unwrap_or_default(),
                            },
                            start: clip.start,
                            end: clip.end,
                        });
                    } else {
                        plan.layers.push(st_export::SequenceLayer {
                            kind: st_export::SequenceLayerKind::Image {
                                input,
                                crop: clip.crop,
                                x: clip.x.unwrap_or_default(),
                                y: clip.y.unwrap_or_default(),
                                w: clip.w.unwrap_or(1.0),
                                opacity: clip.opacity.unwrap_or(1.0),
                            },
                            start: clip.start,
                            end: clip.end,
                        });
                    }
                    let volume = clip.volume.unwrap_or(1.0);
                    if is_video && !clip.mute && volume > 0.0 && meta.has_audio {
                        plan.audios.push(st_export::SequenceAudio {
                            input,
                            start: clip.start,
                            duration: clip.duration(),
                            volume,
                        });
                    }
                }
                st_core::ClipKind::Audio => {}
            }
        }
    }
    for track in timeline.tracks.iter().rev() {
        if track.kind != st_core::TimelineTrackKind::Audio || track.muted {
            continue;
        }
        let mut clips: Vec<&st_core::TimelineClip> = track.clips.iter().collect();
        clips.sort_by(|a, b| {
            a.start
                .partial_cmp(&b.start)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        for clip in clips {
            let volume = clip.volume.unwrap_or(1.0);
            if clip.mute || volume <= 0.0 {
                continue;
            }
            let import = clip
                .import
                .ok_or_else(|| AppError::from(format!("clip {}: no media import", clip.id)))?;
            let record = media_import(project, import)?;
            let path = media_source_path(dir, record);
            if !path.is_file() {
                return Err(AppError::from(format!(
                    "media file not found: {}",
                    path.display()
                )));
            }
            let input = plan.inputs.len();
            plan.inputs
                .push(sequence_input(path, clip.in_point.unwrap_or_default()));
            plan.audios.push(st_export::SequenceAudio {
                input,
                start: clip.start,
                duration: clip.duration(),
                volume,
            });
        }
    }
    Ok(plan)
}

fn sequence_watermark(
    settings: &st_core::ExportConfig,
    width: u32,
    height: u32,
) -> Option<st_export::WatermarkJob> {
    let wm = &settings.watermark;
    if !wm.enabled || wm.image.trim().is_empty() {
        return None;
    }
    Some(st_export::WatermarkJob {
        image: PathBuf::from(&wm.image),
        x: (f64::from(width) * wm.x).round() as u32,
        y: (f64::from(height) * wm.y).round() as u32,
        w: (f64::from(width) * wm.scale).max(2.0).round() as u32,
        opacity: wm.opacity,
    })
}

#[tauri::command]
pub async fn project_render(
    app: AppHandle,
    state: State<'_, AppState>,
    project_dir: String,
    out_path: String,
) -> Result<RenderReportDto, AppError> {
    {
        let mut busy = state.render_busy.lock().unwrap();
        if *busy {
            return Err("render already running".into());
        }
        *busy = true;
    }
    state.render_cancel.store(false, Ordering::SeqCst);
    let result = project_render_inner(app, state.inner(), project_dir, out_path).await;
    *state.render_busy.lock().unwrap() = false;
    result
}

async fn project_render_inner(
    app: AppHandle,
    state: &AppState,
    project_dir: String,
    out_path: String,
) -> Result<RenderReportDto, AppError> {
    if out_path.trim().is_empty() {
        return Err("output path must not be empty".into());
    }
    let dir = PathBuf::from(&project_dir);
    let project = load_project_file(&dir)?;
    let timeline = read_timeline(&dir)?
        .ok_or_else(|| AppError::from(format!("timeline.json not found in {}", dir.display())))?;
    let plan = sequence_plan(&dir, &project, &timeline)?;
    if plan.layers.is_empty() && plan.audios.is_empty() {
        return Err("the timeline is empty: nothing to render".into());
    }
    let settings = state.config.lock().unwrap().export.clone();
    let (width, height, rate) = match &plan.canvas_media {
        Some(path) => st_export::probe_video_size(path)
            .await
            .unwrap_or((1920, 1080, "30".into())),
        None => (1920, 1080, "30".to_string()),
    };
    let watermark = sequence_watermark(&settings, width, height);
    let output = PathBuf::from(&out_path);
    if let Some(parent) = output.parent() {
        std::fs::create_dir_all(parent).map_err(err)?;
    }
    let job = st_export::SequenceJob {
        output,
        width,
        height,
        rate,
        duration: plan.extent,
        inputs: plan.inputs,
        layers: plan.layers,
        audios: plan.audios,
        watermark,
        settings,
    };
    ensure_ffmpeg(&app).await?;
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
    let report = st_export::render_sequence(job, cancel, &progress)
        .await
        .map_err(err)?;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn track_layers_top_track_is_front() {
        let root = std::env::temp_dir().join(format!("lv-render-test-{}", std::process::id()));
        let project = root.join("v");
        let media = root.join("assets");
        std::fs::create_dir_all(&project).unwrap();
        std::fs::create_dir_all(&media).unwrap();
        std::fs::write(media.join("a.mp4"), b"x").unwrap();
        std::fs::write(media.join("b.mp4"), b"x").unwrap();
        let mut tf = st_core::TracksFile::primary("v", "v.mp4");
        let mut top = st_core::Track::new("top", st_core::TrackKind::Video, "assets/b.mp4");
        top.items.push(st_core::TrackItem::new(
            st_core::ItemKind::Text,
            "",
            "top-item",
            0.0,
            1.0,
        ));
        tf.tracks.push(top);
        let mut bottom = st_core::Track::new("bottom", st_core::TrackKind::Video, "assets/a.mp4");
        bottom.items.push(st_core::TrackItem::new(
            st_core::ItemKind::Text,
            "",
            "bottom-item",
            0.0,
            1.0,
        ));
        tf.tracks.push(bottom);
        st_core::save_tracks(&project, &tf).unwrap();
        let (_audio, video, items) = track_layers(&project);
        assert_eq!(video.len(), 2);
        assert!(video[0].path.ends_with("a.mp4"));
        assert!(video[1].path.ends_with("b.mp4"));
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].text, "bottom-item");
        assert_eq!(items[1].text, "top-item");
        std::fs::remove_dir_all(&root).ok();
    }
}

#[cfg(test)]
mod sequence_tests {
    use super::*;

    fn media_record(id: Uuid, kind: st_core::ImportKind, origin: &str) -> st_core::ImportRecord {
        st_core::ImportRecord {
            id,
            kind,
            origin: origin.into(),
            snapshot: None,
            data: st_core::data_rel_path(&id),
            parent: None,
        }
    }

    fn clip(
        kind: st_core::ClipKind,
        import: Uuid,
        start: f64,
        end: f64,
        in_point: f64,
    ) -> st_core::TimelineClip {
        let mut clip = st_core::TimelineClip::media(kind, import, start, in_point, end - start);
        clip.id = Uuid::new_v4();
        clip
    }

    fn text_clip(text: &str, start: f64, end: f64) -> st_core::TimelineClip {
        st_core::TimelineClip::text(text, start, end)
    }

    #[test]
    fn sequence_plan_maps_track_z_order_audio_windows_and_canvas() {
        let root = std::env::temp_dir().join(format!("lv-seq-test-{}", std::process::id()));
        std::fs::create_dir_all(root.join(st_core::DATA_DIR)).unwrap();
        std::fs::write(root.join("base.mp4"), b"x").unwrap();
        std::fs::write(root.join("cam.mp4"), b"x").unwrap();
        std::fs::write(root.join("music.mp3"), b"x").unwrap();
        let base = Uuid::new_v4();
        let cam = Uuid::new_v4();
        let music = Uuid::new_v4();
        let project = st_core::ProjectFile {
            version: 1,
            name: "t".into(),
            imports: vec![
                media_record(
                    base,
                    st_core::ImportKind::Video,
                    &root.join("base.mp4").to_string_lossy(),
                ),
                media_record(
                    cam,
                    st_core::ImportKind::Video,
                    &root.join("cam.mp4").to_string_lossy(),
                ),
                media_record(
                    music,
                    st_core::ImportKind::Audio,
                    &root.join("music.mp3").to_string_lossy(),
                ),
            ],
        };
        for id in [base, cam, music] {
            st_core::save_json(
                &root.join(st_core::data_rel_path(&id)),
                &st_core::MediaFile::new(60.0, true),
            )
            .unwrap();
        }
        let muted = st_core::TimelineTrack {
            id: Uuid::new_v4(),
            kind: st_core::TimelineTrackKind::Video,
            name: "muted".into(),
            muted: true,
            bound: None,
            clips: vec![clip(st_core::ClipKind::Video, cam, 0.0, 6.0, 0.0)],
        };
        let top = st_core::TimelineTrack {
            id: Uuid::new_v4(),
            kind: st_core::TimelineTrackKind::Video,
            name: "top".into(),
            muted: false,
            bound: None,
            clips: vec![
                text_clip("hi", 1.0, 2.0),
                clip(st_core::ClipKind::Video, cam, 4.0, 6.0, 10.0),
            ],
        };
        let base_track = st_core::TimelineTrack {
            id: Uuid::new_v4(),
            kind: st_core::TimelineTrackKind::Video,
            name: "base".into(),
            muted: false,
            bound: None,
            clips: vec![clip(st_core::ClipKind::Video, base, 0.0, 6.0, 0.0)],
        };
        let audio_track = st_core::TimelineTrack {
            id: Uuid::new_v4(),
            kind: st_core::TimelineTrackKind::Audio,
            name: "music".into(),
            muted: false,
            bound: None,
            clips: vec![clip(st_core::ClipKind::Audio, music, 2.0, 6.0, 5.0)],
        };
        let timeline = st_core::TimelineFile {
            version: 2,
            tracks: vec![muted, top, base_track, audio_track],
        };
        let plan = sequence_plan(&root, &project, &timeline).unwrap();
        assert_eq!(plan.extent, 6.0);
        assert_eq!(
            plan.canvas_media,
            Some(root.join("cam.mp4")),
            "canvas follows the first video clip of the first visible video track"
        );
        assert_eq!(plan.inputs.len(), 3);
        assert_eq!(plan.inputs[0].seek, 0.0);
        assert_eq!(plan.inputs[1].seek, 10.0);
        assert_eq!(plan.inputs[2].seek, 5.0);
        assert_eq!(plan.layers.len(), 3);
        let names: Vec<&str> = plan
            .layers
            .iter()
            .map(|l| match &l.kind {
                st_export::SequenceLayerKind::Video { .. } => "video",
                st_export::SequenceLayerKind::Image { .. } => "image",
                st_export::SequenceLayerKind::Text { .. } => "text",
            })
            .collect();
        assert_eq!(names, ["video", "text", "video"]);
        assert_eq!(plan.layers[0].start, 0.0);
        assert_eq!(plan.layers[1].start, 1.0);
        assert_eq!(plan.layers[2].start, 4.0);
        assert_eq!(plan.audios.len(), 3);
        assert_eq!(plan.audios[0].start, 0.0);
        assert_eq!(plan.audios[0].volume, 1.0);
        assert_eq!(plan.audios[1].start, 4.0);
        assert_eq!(plan.audios[1].duration, 2.0);
        assert_eq!(plan.audios[2].start, 2.0);
        assert_eq!(plan.audios[2].duration, 4.0);
        std::fs::remove_dir_all(&root).ok();
    }
}
