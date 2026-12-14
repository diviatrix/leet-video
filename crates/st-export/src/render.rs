use crate::ass::write_ass_file;
use crate::probe::probe_video_bitrate_kbps;
use crate::{
    build_ffmpeg_args, build_sequence_args, find_ffmpeg, tool_command, ExportError, RenderJob,
    Result, SequenceJob,
};
use st_core::timefmt::parse_hms;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, BufReader};

#[derive(Debug, Clone)]
pub struct RenderProgress {
    pub clip_index: usize,
    pub clip_count: usize,
    pub clip_name: String,
    pub seconds_done: f64,
    pub duration: f64,
}
#[derive(Debug, Default, Clone)]
pub struct RenderReport {
    pub outputs: Vec<PathBuf>,
    pub errors: Vec<(String, String)>,
    pub cancelled: bool,
}
pub async fn render_queue(
    jobs: Vec<RenderJob>,
    cancel: Arc<AtomicBool>,
    on_progress: &(dyn Fn(RenderProgress) + Send + Sync),
) -> Result<RenderReport> {
    let ffmpeg = find_ffmpeg()?;
    let source_kbps = match jobs.first() {
        Some(job) => probe_video_bitrate_kbps(&job.input).await,
        None => None,
    };
    let mut report = RenderReport::default();
    let clip_count = jobs.len();
    for (clip_index, job) in jobs.into_iter().enumerate() {
        if cancel.load(Ordering::SeqCst) {
            report.cancelled = true;
            break;
        }
        let ass_path = if job.settings.subtitles.enabled && !job.subtitles.is_empty() {
            match write_ass_file(&job) {
                Ok(path) => Some(path),
                Err(e) => {
                    report.errors.push((job.clip.name.clone(), e.to_string()));
                    continue;
                }
            }
        } else {
            None
        };
        let args = match build_ffmpeg_args(&job, source_kbps, ass_path.as_deref()) {
            Ok(args) => args,
            Err(e) => {
                if let Some(path) = &ass_path {
                    let _ = std::fs::remove_file(path);
                }
                report.errors.push((job.clip.name.clone(), e.to_string()));
                continue;
            }
        };
        let duration = job.clip.duration();
        let name = job.clip.name.clone();
        let rendered = render_one(&ffmpeg, &args, duration, &cancel, &|seconds_done| {
            on_progress(RenderProgress {
                clip_index,
                clip_count,
                clip_name: name.clone(),
                seconds_done,
                duration,
            })
        })
        .await;
        if let Some(path) = &ass_path {
            let _ = std::fs::remove_file(path);
        }
        match rendered {
            Ok(()) => report.outputs.push(job.output.clone()),
            Err(ExportError::Cancelled) => {
                report.cancelled = true;
                break;
            }
            Err(e) => report.errors.push((job.clip.name.clone(), e.to_string())),
        }
    }
    Ok(report)
}
pub async fn render_sequence(
    job: SequenceJob,
    cancel: Arc<AtomicBool>,
    on_progress: &(dyn Fn(RenderProgress) + Send + Sync),
) -> Result<RenderReport> {
    let ffmpeg = find_ffmpeg()?;
    let source_kbps = match job.source() {
        Some(path) => probe_video_bitrate_kbps(path).await,
        None => None,
    };
    let args = build_sequence_args(&job, source_kbps)?;
    let duration = job.duration;
    let name = job
        .output
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut report = RenderReport::default();
    let rendered = render_one(&ffmpeg, &args, duration, &cancel, &|seconds_done| {
        on_progress(RenderProgress {
            clip_index: 0,
            clip_count: 1,
            clip_name: name.clone(),
            seconds_done,
            duration,
        })
    })
    .await;
    match rendered {
        Ok(()) => report.outputs.push(job.output.clone()),
        Err(ExportError::Cancelled) => report.cancelled = true,
        Err(e) => report.errors.push((name, e.to_string())),
    }
    Ok(report)
}
async fn render_one(
    ffmpeg: &Path,
    args: &[String],
    duration: f64,
    cancel: &Arc<AtomicBool>,
    on_seconds: &(dyn Fn(f64) + Send + Sync),
) -> Result<()> {
    let mut child = tool_command(ffmpeg)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()?;
    let stdout = child.stdout.take().expect("stdout piped");
    let stderr = child.stderr.take().expect("stderr piped");
    let stderr_task = tokio::spawn(read_to_end(stderr));
    let mut lines = BufReader::new(stdout).lines();
    let mut cancelled = false;
    while let Some(line) = lines.next_line().await.map_err(ExportError::Io)? {
        if cancel.load(Ordering::SeqCst) {
            cancelled = true;
            break;
        }
        if let Some(value) = line.strip_prefix("out_time=") {
            if let Ok(seconds) = parse_hms(value.trim()) {
                let clamped = if duration > 0.0 {
                    (seconds / duration).clamp(0.0, 1.0) * duration
                } else {
                    0.0
                };
                on_seconds(clamped);
            }
        }
    }
    if cancelled {
        let _ = child.kill().await;
        let _ = stderr_task.await;
        return Err(ExportError::Cancelled);
    }
    let status = child.wait().await.map_err(ExportError::Io)?;
    let stderr = stderr_task
        .await
        .map_err(|_| ExportError::Io(std::io::Error::other("stderr task")))??;
    if !status.success() {
        return Err(ExportError::FfmpegFailed {
            code: status.code().unwrap_or(-1),
            stderr: String::from_utf8_lossy(&stderr).trim().to_string(),
        });
    }
    Ok(())
}
async fn read_to_end(mut reader: impl AsyncRead + Unpin) -> Result<Vec<u8>> {
    let mut buf = Vec::new();
    reader
        .read_to_end(&mut buf)
        .await
        .map_err(ExportError::Io)?;
    Ok(buf)
}
