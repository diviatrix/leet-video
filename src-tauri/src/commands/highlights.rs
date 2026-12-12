use crate::commands::dynamic::dynamic_process_inner;
use crate::commands::stt::transcript_for;
use crate::*;

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct HighlightItemDto {
    start: f64,
    end: f64,
    score: f32,
    reason: String,
    sources: Vec<String>,
}
#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct HighlightsDto {
    ai_used: bool,
    items: Vec<HighlightItemDto>,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct HighlightProgressDto {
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
pub fn highlights_cancel(state: State<'_, AppState>) {
    state.highlight_cancel.store(true, Ordering::SeqCst);
    state.dynamic_cancel.store(true, Ordering::SeqCst);
}

#[tauri::command]
pub fn highlights_delete(video: String, start: f64) -> Result<(), AppError> {
    let video_path = PathBuf::from(&video);
    let path = st_core::highlights_path(&st_core::project_dir(&video_path));
    let mut file = st_core::load_highlights(&path)
        .map_err(err)?
        .ok_or_else(|| "no highlights".to_string())?;
    file.items.retain(|i| (i.start - start).abs() >= 0.001);
    st_core::save_highlights(&path, &file).map_err(err)
}

#[tauri::command]
pub fn highlights_move(video: String, start: f64, delta: f64) -> Result<(), AppError> {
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
pub fn load_highlights(video: String) -> Result<HighlightsDto, AppError> {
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
pub async fn highlights_generate(
    app: AppHandle,
    state: State<'_, AppState>,
    video: String,
    timeline: String,
) -> Result<HighlightsDto, AppError> {
    let video_path = PathBuf::from(&video);
    if !video_path.exists() {
        return Err(format!("video file not found: {video}").into());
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
