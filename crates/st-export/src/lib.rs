use st_core::timefmt::parse_hms;
use st_core::{
    Clip, Codec, Container, Crop, ExportConfig, SubtitleConfig, SubtitlePosition, TranscriptSegment,
};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use thiserror::Error;
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, BufReader};
use tokio::process::Command;
fn tool_command(program: impl AsRef<std::ffi::OsStr>) -> Command {
    Command::from(st_core::process::tool_command(program))
}
#[derive(Debug, Error)]
pub enum ExportError {
    #[error("ffmpeg not found: add it to PATH or set ST_FFMPEG")]
    NoFfmpeg,
    #[error("clip '{name}': crop is not available in fast_copy mode (re-encode required)")]
    CropWithFastCopy { name: String },
    #[error("clip '{name}': subtitles are not available in fast_copy mode (re-encode required)")]
    SubtitlesWithFastCopy { name: String },
    #[error("clip '{name}': layers are not available in fast_copy mode (re-encode required)")]
    LayersWithFastCopy { name: String },
    #[error("clip '{name}': watermark is not available in fast_copy mode (re-encode required)")]
    WatermarkWithFastCopy { name: String },
    #[error("clip '{name}': audio edits are not available in fast_copy mode (re-encode required)")]
    AudioEditWithFastCopy { name: String },
    #[error("clip '{name}': overlays are not available in fast_copy mode (re-encode required)")]
    ItemsWithFastCopy { name: String },
    #[error("clip '{name}': out ({out}) must be greater than in ({in_point})")]
    BadRange {
        name: String,
        in_point: f64,
        out: f64,
    },
    #[error("ffmpeg exited with code {code}: {stderr}")]
    FfmpegFailed { code: i32, stderr: String },
    #[error("render cancelled")]
    Cancelled,
    #[error("failed to run ffmpeg: {0}")]
    Io(#[from] std::io::Error),
}
type Result<T> = std::result::Result<T, ExportError>;
#[derive(Debug, Clone)]
pub struct VideoLayer {
    pub path: PathBuf,
    pub crop: Option<Crop>,
}
#[derive(Debug, Clone)]
pub struct WatermarkJob {
    pub image: PathBuf,
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub opacity: f64,
}
#[derive(Debug, Clone)]
pub struct RenderJob {
    pub input: PathBuf,
    pub output: PathBuf,
    pub clip: Clip,
    pub settings: ExportConfig,
    pub subtitles: Vec<TranscriptSegment>,
    pub audio_layers: Vec<PathBuf>,
    pub video_layers: Vec<VideoLayer>,
    pub watermark: Option<WatermarkJob>,
    pub items: Vec<st_core::TrackItem>,
    pub events: Vec<f64>,
}
pub fn duck_windows(
    audio: &st_core::ClipAudio,
    events: &[f64],
    in_point: f64,
    duration: f64,
) -> Vec<(f64, f64)> {
    let Some(duck) = &audio.duck else {
        return Vec::new();
    };
    let w = duck.window.max(0.0);
    let mut out: Vec<(f64, f64)> = events
        .iter()
        .map(|t| (t - in_point - w, t - in_point + w))
        .filter(|(a, b)| *b > 0.0 && *a < duration)
        .map(|(a, b)| (a.max(0.0), b.min(duration)))
        .collect();
    out.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    out
}
pub fn audio_volume_expr(audio: &st_core::ClipAudio, windows: &[(f64, f64)]) -> String {
    if audio.mute {
        return "0".into();
    }
    match &audio.duck {
        Some(duck) if !windows.is_empty() => {
            let win: String = windows
                .iter()
                .map(|(a, b)| format!("between(t,{a:.3},{b:.3})"))
                .collect::<Vec<_>>()
                .join("+");
            format!("{:.4}*if({win},1,{:.4})", audio.volume, duck.level)
        }
        _ => format!("{:.4}", audio.volume),
    }
}
fn clamp_window(start: f64, end: f64, duration: f64) -> Option<(f64, f64)> {
    let s = start.max(0.0);
    let e = end.min(duration);
    (e > s).then_some((s, e))
}
pub fn esc_drawtext(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        if matches!(c, '\\' | '\'' | ':') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}
pub fn push_overlay_items(
    filters: &mut Vec<String>,
    cur: &mut String,
    items: &[st_core::TrackItem],
    img_input: &mut usize,
    in_point: f64,
    duration: f64,
    label: &mut usize,
) {
    for item in items {
        let Some((s, e)) = clamp_window(item.start - in_point, item.end - in_point, duration)
        else {
            continue;
        };
        let enable = format!("between(t,{s:.3},{e:.3})");
        let n = *label;
        *label += 1;
        match item.kind {
            st_core::ItemKind::Image => {
                let idx = *img_input;
                *img_input += 1;
                filters.push(format!(
                    "[{idx}:v]{cur}scale2ref=w=main_w*{:.4}:h=ow/a[oi{n}]",
                    item.w
                ));
                let out = format!("[o{n}]");
                filters.push(format!(
                    "{cur}[oi{n}]overlay=x=main_w*{:.4}:y=main_h*{:.4}:alpha={:.4}:enable='{enable}'{out}",
                    item.x, item.y, item.opacity
                ));
                *cur = out;
            }
            st_core::ItemKind::Text => {
                let out = format!("[t{n}]");
                filters.push(format!(
                    "{cur}drawtext=text='{}':expansion=none:fontcolor={}:fontsize=h*{:.4}:x=w*{:.4}:y=h*{:.4}:alpha={:.4}:enable='{enable}'{out}",
                    esc_drawtext(&item.text),
                    item.color.replace('#', "0x"),
                    item.size,
                    item.x,
                    item.y,
                    item.opacity,
                ));
                *cur = out;
            }
            st_core::ItemKind::Audio => {}
        }
    }
}
pub fn clip_output_name(stem: &str, clip: &Clip, container: Container) -> String {
    let ext = match container {
        Container::Mp4 => "mp4",
        Container::Mkv => "mkv",
    };
    format!("{stem}_{}.{}", sanitize(&clip.name), ext)
}
fn sanitize(name: &str) -> String {
    let mut out = String::new();
    let mut last_us = false;
    for c in name.trim().chars() {
        if c.is_alphanumeric() {
            out.push(c);
            last_us = false;
        } else if !last_us && !out.is_empty() {
            out.push('_');
            last_us = true;
        }
    }
    let trimmed = out.trim_matches('_').to_string();
    if trimmed.is_empty() {
        "clip".into()
    } else {
        trimmed
    }
}
pub fn unique_output_path(dir: &Path, name: &str, taken: &mut HashSet<PathBuf>) -> PathBuf {
    let mut candidate = dir.join(name);
    let mut n = 2;
    while taken.contains(&candidate) || candidate.exists() {
        let (stem, ext) = name.rsplit_once('.').unwrap_or((name, ""));
        let new_name = if ext.is_empty() {
            format!("{stem}_{n}")
        } else {
            format!("{stem}_{n}.{ext}")
        };
        candidate = dir.join(new_name);
        n += 1;
    }
    taken.insert(candidate.clone());
    candidate
}
fn codec_args(codec: Codec, container: Container, bitrate_kbps: u32) -> Vec<String> {
    let mut args = match codec {
        Codec::H264 => vec!["-c:v".into(), "libx264".into()],
        Codec::H265 => vec!["-c:v".into(), "libx265".into()],
    };
    args.extend([
        "-preset".into(),
        "medium".into(),
        "-b:v".into(),
        format!("{bitrate_kbps}k"),
        "-maxrate".into(),
        format!("{bitrate_kbps}k"),
        "-bufsize".into(),
        format!("{}k", bitrate_kbps * 2),
    ]);
    if codec == Codec::H265 && container == Container::Mp4 {
        args.extend(["-tag:v".into(), "hvc1".into()]);
    }
    args
}
pub const MIN_BITRATE_KBPS: u32 = 1000;
pub const FALLBACK_BITRATE_KBPS: u32 = 12_000;
pub const ASS_PLAY_RES_Y: f64 = 720.0;
fn ass_time(t: f64) -> String {
    let total_cs = (t.max(0.0) * 100.0).round() as u64;
    format!(
        "{}:{:02}:{:02}.{:02}",
        total_cs / 360_000,
        (total_cs / 6_000) % 60,
        (total_cs / 100) % 60,
        total_cs % 100
    )
}
fn ass_escape(text: &str) -> String {
    text.replace('\\', "\\\\")
        .replace('{', "\\{")
        .replace('}', "\\}")
        .replace('\r', "")
        .split('\n')
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\\N")
}
pub fn build_ass(
    segments: &[TranscriptSegment],
    in_point: f64,
    out_point: f64,
    style: &SubtitleConfig,
) -> String {
    let fontsize = (ASS_PLAY_RES_Y * f64::from(style.clamped_size()) / 100.0).round();
    let margin_v = (ASS_PLAY_RES_Y * 0.03).round();
    let align = match style.position {
        SubtitlePosition::Bottom => 2,
        SubtitlePosition::Top => 8,
    };
    let mut out = String::new();
    out.push_str("[Script Info]\nScriptType: v4.00+\nPlayResX: 1280\nPlayResY: 720\nWrapStyle: 0\nScaledBorderAndShadow: yes\n\n");
    out.push_str("[V4+ Styles]\nFormat: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\n");
    out.push_str(&format!(
        "Style: Default,Arial,{fontsize:.0},&H00FFFFFF,&H00FFFFFF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,2,0,{align},20,20,{margin_v:.0},1\n\n",
    ));
    out.push_str("[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n");
    let duration = out_point - in_point;
    for seg in segments {
        if seg.end <= in_point || seg.start >= out_point {
            continue;
        }
        let text = seg.text.trim();
        if text.is_empty() {
            continue;
        }
        let start = (seg.start - in_point).max(0.0);
        let end = (seg.end - in_point).min(duration).max(start + 0.05);
        out.push_str(&format!(
            "Dialogue: 0,{},{},Default,,0,0,0,,{}\n",
            ass_time(start),
            ass_time(end),
            ass_escape(text)
        ));
    }
    out
}
pub fn ass_filter(path: &Path) -> String {
    let escaped = path
        .to_string_lossy()
        .replace('\\', "/")
        .replace('\'', "\\'");
    format!("ass='{escaped}'")
}
fn write_ass_file(job: &RenderJob) -> Result<PathBuf> {
    let content = build_ass(
        &job.subtitles,
        job.clip.in_point,
        job.clip.out_point,
        &job.settings.subtitles,
    );
    let path = std::env::temp_dir().join(format!(
        "leet-video-subs-{}-{}.ass",
        std::process::id(),
        job.clip.id
    ));
    std::fs::write(&path, content)?;
    Ok(path)
}
pub fn target_bitrate_kbps(quality: u8, source_kbps: Option<u32>) -> u32 {
    let source = source_kbps
        .unwrap_or(FALLBACK_BITRATE_KBPS)
        .max(MIN_BITRATE_KBPS);
    let q = u32::from(quality.min(100));
    MIN_BITRATE_KBPS + (source - MIN_BITRATE_KBPS) * q / 100
}
pub fn build_ffmpeg_args(
    job: &RenderJob,
    source_kbps: Option<u32>,
    ass: Option<&Path>,
) -> Result<Vec<String>> {
    let clip = &job.clip;
    if clip.out_point <= clip.in_point {
        return Err(ExportError::BadRange {
            name: clip.name.clone(),
            in_point: clip.in_point,
            out: clip.out_point,
        });
    }
    if job.settings.fast_copy && clip.crop.is_some() {
        return Err(ExportError::CropWithFastCopy {
            name: clip.name.clone(),
        });
    }
    if job.settings.fast_copy && ass.is_some() {
        return Err(ExportError::SubtitlesWithFastCopy {
            name: clip.name.clone(),
        });
    }
    if job.settings.fast_copy && (!job.audio_layers.is_empty() || !job.video_layers.is_empty()) {
        return Err(ExportError::LayersWithFastCopy {
            name: clip.name.clone(),
        });
    }
    if job.settings.fast_copy && job.watermark.is_some() {
        return Err(ExportError::WatermarkWithFastCopy {
            name: clip.name.clone(),
        });
    }
    if job.settings.fast_copy && !clip.audio.is_default() {
        return Err(ExportError::AudioEditWithFastCopy {
            name: clip.name.clone(),
        });
    }
    if job.settings.fast_copy && !job.items.is_empty() {
        return Err(ExportError::ItemsWithFastCopy {
            name: clip.name.clone(),
        });
    }
    let duration = clip.duration();
    let mut args: Vec<String> = vec![
        "-hide_banner".into(),
        "-loglevel".into(),
        "error".into(),
        "-y".into(),
        "-ss".into(),
        format!("{:.3}", clip.in_point),
        "-i".into(),
        job.input.to_string_lossy().into_owned(),
        "-t".into(),
        format!("{:.3}", duration),
    ];
    for layer in &job.audio_layers {
        args.extend([
            "-ss".into(),
            format!("{:.3}", clip.in_point),
            "-i".into(),
            layer.to_string_lossy().into_owned(),
        ]);
    }
    for layer in &job.video_layers {
        args.extend([
            "-ss".into(),
            format!("{:.3}", clip.in_point),
            "-i".into(),
            layer.path.to_string_lossy().into_owned(),
        ]);
    }
    if let Some(wm) = &job.watermark {
        args.extend(["-i".into(), wm.image.to_string_lossy().into_owned()]);
    }
    if let Some(path) = &clip.audio.replace {
        args.extend(["-i".into(), path.clone()]);
    }
    let mut img_input = 1
        + job.audio_layers.len()
        + job.video_layers.len()
        + usize::from(job.watermark.is_some())
        + usize::from(clip.audio.replace.is_some());
    let mut n_img = 0usize;
    for item in job
        .items
        .iter()
        .filter(|i| i.kind == st_core::ItemKind::Image)
        .filter(|i| {
            clamp_window(i.start - clip.in_point, i.end - clip.in_point, duration).is_some()
        })
    {
        args.extend(["-i".into(), item.source.clone()]);
        n_img += 1;
    }
    let audio_input_base = img_input + n_img;
    let mut sfx: Vec<(usize, f64, f64, f64, f32)> = Vec::new();
    for item in job
        .items
        .iter()
        .filter(|i| i.kind == st_core::ItemKind::Audio)
    {
        if let Some((s, e)) = clamp_window(
            item.start - clip.in_point,
            item.end - clip.in_point,
            duration,
        ) {
            args.extend(["-i".into(), item.source.clone()]);
            sfx.push((
                audio_input_base + sfx.len(),
                (clip.in_point - item.start).max(0.0),
                s,
                e - s,
                item.volume,
            ));
        }
    }
    if job.settings.fast_copy {
        args.extend(["-c".into(), "copy".into()]);
    } else {
        let video_complex = !job.video_layers.is_empty()
            || job.watermark.is_some()
            || job.items.iter().any(|i| i.kind != st_core::ItemKind::Audio);
        let mut filters: Vec<String> = Vec::new();
        let mut video_out = String::from("0:v:0");
        if video_complex {
            let mut cur: String = match &clip.crop {
                Some(crop) => {
                    filters.push(format!(
                        "[0:v]crop={}:{}:{}:{}[base]",
                        crop.w, crop.h, crop.x, crop.y
                    ));
                    "[base]".into()
                }
                None => "[0:v]".into(),
            };
            let mut label = 0usize;
            push_overlay_items(
                &mut filters,
                &mut cur,
                &job.items,
                &mut img_input,
                clip.in_point,
                duration,
                &mut label,
            );
            for (i, layer) in job.video_layers.iter().enumerate() {
                let input = 1 + job.audio_layers.len() + i;
                let (src, ox, oy) = match &layer.crop {
                    Some(c) => {
                        let label = format!("[l{i}]");
                        filters.push(format!(
                            "[{input}:v]crop={}:{}:{}:{}{label}",
                            c.w, c.h, c.x, c.y
                        ));
                        (label, c.x, c.y)
                    }
                    None => (format!("[{input}:v]"), 0, 0),
                };
                let out = format!("[v{i}]");
                filters.push(format!("{cur}{src}overlay={ox}:{oy}{out}"));
                cur = out;
            }
            if let Some(wm) = &job.watermark {
                let input = 1 + job.audio_layers.len() + job.video_layers.len();
                filters.push(format!(
                    "[{input}:v]scale={}:-1,format=rgba,colorchannelmixer=aa={}[wmin]",
                    wm.w, wm.opacity
                ));
                let out = "[vwm]".to_string();
                filters.push(format!("{cur}[wmin]overlay={}:{}{out}", wm.x, wm.y));
                cur = out;
            }
            if let Some(path) = ass {
                filters.push(format!("{cur}{}[vsub]", ass_filter(path)));
                cur = "[vsub]".into();
            }
            video_out = cur;
        } else {
            let mut vf: Vec<String> = Vec::new();
            if let Some(crop) = &clip.crop {
                vf.push(format!("crop={}:{}:{}:{}", crop.w, crop.h, crop.x, crop.y));
            }
            if let Some(path) = ass {
                vf.push(ass_filter(path));
            }
            if !vf.is_empty() {
                args.extend(["-vf".into(), vf.join(",")]);
            }
        }
        let audio_edit = !clip.audio.is_default();
        let audio_out: String = if job.audio_layers.is_empty() && !audio_edit && sfx.is_empty() {
            "0:a:0?".into()
        } else {
            let primary_src = match &clip.audio.replace {
                Some(_) => {
                    let idx = 1
                        + job.audio_layers.len()
                        + job.video_layers.len()
                        + usize::from(job.watermark.is_some());
                    format!("[{idx}:a]")
                }
                None => "[0:a]".to_string(),
            };
            let mut primary_label = primary_src.clone();
            if audio_edit {
                let windows = duck_windows(&clip.audio, &job.events, clip.in_point, duration);
                let expr = audio_volume_expr(&clip.audio, &windows);
                filters.push(format!(
                    "{primary_src}volume=volume='{expr}':eval=frame[pa]"
                ));
                primary_label = "[pa]".to_string();
            }
            let mut sfx_labels = Vec::new();
            for (n, (idx, src_off, delay, len, vol)) in sfx.iter().enumerate() {
                filters.push(format!(
                    "[{idx}:a]atrim={src_off:.3}:{end:.3},asetpts=PTS-STARTPTS,volume={vol:.3},adelay={ms:.0}:all=1[sfx{n}]",
                    end = src_off + len,
                    ms = delay * 1000.0,
                ));
                sfx_labels.push(format!("[sfx{n}]"));
            }
            if job.audio_layers.is_empty() && sfx.is_empty() {
                primary_label
            } else {
                let mut labels = vec![primary_label];
                for i in 0..job.audio_layers.len() {
                    labels.push(format!("[{}:a]", i + 1));
                }
                labels.extend(sfx_labels);
                let count = labels.len();
                filters.push(format!(
                    "{}amix=inputs={count}:duration=first:normalize=0[a]",
                    labels.concat()
                ));
                "[a]".to_string()
            }
        };
        if !filters.is_empty() {
            args.extend(["-filter_complex".into(), filters.join(";")]);
            if video_complex {
                args.extend(["-map".into(), video_out]);
            } else {
                args.extend(["-map".into(), "0:v:0".into()]);
            }
            args.extend(["-map".into(), audio_out]);
        }
        args.extend(codec_args(
            job.settings.codec,
            job.settings.container,
            target_bitrate_kbps(job.settings.quality, source_kbps),
        ));
        args.extend(["-c:a".into(), "aac".into(), "-b:a".into(), "192k".into()]);
    }
    if job.settings.container == Container::Mp4 {
        args.extend(["-movflags".into(), "+faststart".into()]);
    }
    args.extend([
        "-progress".into(),
        "pipe:1".into(),
        "-nostats".into(),
        job.output.to_string_lossy().into_owned(),
    ]);
    Ok(args)
}
fn find_tool(env: &str, exe: &str) -> Result<PathBuf> {
    if let Ok(p) = std::env::var(env) {
        let p = PathBuf::from(p);
        if p.exists() {
            return Ok(p);
        }
    }
    let exe = if cfg!(windows) {
        format!("{exe}.exe")
    } else {
        exe.to_string()
    };
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(current) = std::env::current_exe() {
        if let Some(dir) = current.parent() {
            candidates.push(dir.join(&exe));
        }
    }
    if let Ok(data) = st_core::app_data_dir() {
        candidates.push(data.join("ffmpeg").join(&exe));
    }
    candidates.push(PathBuf::from("ffmpeg").join(&exe));
    for candidate in &candidates {
        if candidate.exists() {
            return Ok(candidate.clone());
        }
    }
    if let Some(paths) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&paths) {
            let candidate = dir.join(&exe);
            if candidate.exists() {
                return Ok(candidate);
            }
        }
    }
    Err(ExportError::NoFfmpeg)
}
pub fn find_ffmpeg() -> Result<PathBuf> {
    find_tool("ST_FFMPEG", "ffmpeg")
}
pub fn find_ffprobe() -> Result<PathBuf> {
    find_tool("ST_FFPROBE", "ffprobe")
}
pub async fn probe_video_bitrate_kbps(input: &Path) -> Option<u32> {
    let ffprobe = find_ffprobe().ok()?;
    for entries in ["stream=bit_rate", "format=bit_rate"] {
        let output = tool_command(&ffprobe)
            .args([
                "-v",
                "error",
                "-select_streams",
                "v:0",
                "-show_entries",
                entries,
                "-of",
                "default=nw=1:nk=1",
            ])
            .arg(input)
            .stdin(Stdio::null())
            .output()
            .await
            .ok()?;
        if !output.status.success() {
            continue;
        }
        let text = String::from_utf8_lossy(&output.stdout);
        if let Some(bps) = text
            .trim()
            .lines()
            .find_map(|l| l.trim().parse::<u64>().ok())
        {
            if bps >= 1000 {
                return Some((bps / 1000) as u32);
            }
        }
    }
    None
}
pub async fn probe_duration_secs(input: &Path) -> Option<f64> {
    let ffprobe = find_ffprobe().ok()?;
    let output = tool_command(&ffprobe)
        .args([
            "-v",
            "error",
            "-show_entries",
            "format=duration",
            "-of",
            "default=nw=1:nk=1",
        ])
        .arg(input)
        .stdin(Stdio::null())
        .output()
        .await
        .ok()?;
    if !output.status.success() {
        return None;
    }
    String::from_utf8_lossy(&output.stdout)
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|d| *d > 0.0)
}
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
#[cfg(test)]
mod tests {
    use super::*;
    use st_core::{Crop, ExportConfig, SubtitleConfig, SubtitlePosition, TranscriptSegment};
    fn job(clip: Clip, cfg: ExportConfig) -> RenderJob {
        RenderJob {
            input: PathBuf::from("/videos/stream.mkv"),
            output: PathBuf::from("/videos/clips/x.mp4"),
            clip,
            settings: cfg,
            subtitles: Vec::new(),
            audio_layers: Vec::new(),
            video_layers: Vec::new(),
            watermark: None,
            items: Vec::new(),
            events: Vec::new(),
        }
    }
    #[test]
    fn args_precise_reencode_with_crop() {
        let mut clip = Clip::new("kill_moment", 120.0, 127.5);
        clip.crop = Some(Crop {
            x: 100,
            y: 0,
            w: 720,
            h: 1280,
        });
        let args =
            build_ffmpeg_args(&job(clip, ExportConfig::default()), Some(8000), None).unwrap();
        let s = args.join(" ");
        assert!(s.contains("-ss 120.000"));
        assert!(s.contains("-t 7.500"));
        assert!(s.contains("-vf crop=720:1280:100:0"));
        assert!(s.contains("-c:v libx264"));
        assert!(s.contains("-b:v 8000k"));
        assert!(s.contains("-c:a aac"));
        assert!(s.contains("-progress pipe:1"));
        assert!(s.ends_with("/videos/clips/x.mp4"));
    }
    #[test]
    fn args_fast_copy_rejects_crop() {
        let mut clip = Clip::new("c", 0.0, 5.0);
        clip.crop = Some(Crop {
            x: 0,
            y: 0,
            w: 10,
            h: 10,
        });
        let cfg = ExportConfig {
            fast_copy: true,
            ..Default::default()
        };
        assert!(matches!(
            build_ffmpeg_args(&job(clip, cfg), None, None),
            Err(ExportError::CropWithFastCopy { .. })
        ));
    }
    #[test]
    fn args_fast_copy_stream_copy() {
        let clip = Clip::new("c", 1.5, 4.0);
        let cfg = ExportConfig {
            fast_copy: true,
            ..Default::default()
        };
        let s = build_ffmpeg_args(&job(clip, cfg), None, None)
            .unwrap()
            .join(" ");
        assert!(s.contains("-c copy"));
        assert!(!s.contains("-c:v"));
    }
    #[test]
    fn args_reject_bad_range() {
        let clip = Clip::new("c", 5.0, 5.0);
        assert!(matches!(
            build_ffmpeg_args(&job(clip, ExportConfig::default()), None, None),
            Err(ExportError::BadRange { .. })
        ));
    }
    #[test]
    fn h265_mp4_gets_hvc1_tag() {
        let clip = Clip::new("c", 0.0, 1.0);
        let cfg = ExportConfig {
            codec: Codec::H265,
            ..Default::default()
        };
        let s = build_ffmpeg_args(&job(clip, cfg), None, None)
            .unwrap()
            .join(" ");
        assert!(s.contains("-c:v libx265"));
        assert!(s.contains("-tag:v hvc1"));
    }
    #[test]
    fn bitrate_scales_from_1000k_to_source() {
        assert_eq!(target_bitrate_kbps(100, Some(8000)), 8000);
        assert_eq!(target_bitrate_kbps(0, Some(8000)), MIN_BITRATE_KBPS);
        assert_eq!(target_bitrate_kbps(50, Some(5000)), 3000);
        assert_eq!(target_bitrate_kbps(100, Some(600)), MIN_BITRATE_KBPS);
        assert_eq!(target_bitrate_kbps(100, None), FALLBACK_BITRATE_KBPS);
        assert_eq!(target_bitrate_kbps(0, None), MIN_BITRATE_KBPS);
        assert_eq!(target_bitrate_kbps(150, Some(8000)), 8000);
    }
    #[test]
    fn args_use_bitrate_not_crf() {
        let clip = Clip::new("c", 0.0, 1.0);
        let s = build_ffmpeg_args(&job(clip, ExportConfig::default()), Some(6000), None)
            .unwrap()
            .join(" ");
        assert!(s.contains("-b:v 6000k"));
        assert!(s.contains("-maxrate 6000k"));
        assert!(s.contains("-bufsize 12000k"));
        assert!(!s.contains("-crf"));
    }
    #[test]
    fn output_naming_and_collisions() {
        let clip = Clip::new("kill moment! 3", 0.0, 1.0);
        assert_eq!(
            clip_output_name("stream", &clip, Container::Mp4),
            "stream_kill_moment_3.mp4"
        );
        assert_eq!(
            clip_output_name("s", &Clip::new("", 0.0, 1.0), Container::Mkv),
            "s_clip.mkv"
        );
        let dir = tempfile::tempdir().unwrap();
        let mut taken = HashSet::new();
        let p1 = unique_output_path(dir.path(), "a.mp4", &mut taken);
        std::fs::write(&p1, b"").unwrap();
        let p2 = unique_output_path(dir.path(), "a.mp4", &mut taken);
        let p3 = unique_output_path(dir.path(), "a.mp4", &mut taken);
        assert_eq!(p1.file_name().unwrap(), "a.mp4");
        assert_eq!(p2.file_name().unwrap(), "a_2.mp4");
        assert_eq!(p3.file_name().unwrap(), "a_3.mp4");
    }
    #[test]
    fn ass_times_shift_clamp_and_filter() {
        let segs = vec![
            TranscriptSegment {
                start: 0.5,
                end: 1.5,
                text: "before clip".into(),
            },
            TranscriptSegment {
                start: 120.2,
                end: 122.9,
                text: "  inside  ".into(),
            },
            TranscriptSegment {
                start: 126.0,
                end: 140.0,
                text: "crossing out".into(),
            },
            TranscriptSegment {
                start: 130.0,
                end: 131.0,
                text: "   ".into(),
            },
        ];
        let ass = build_ass(&segs, 120.0, 127.5, &SubtitleConfig::default());
        let dialogues: Vec<&str> = ass.lines().filter(|l| l.starts_with("Dialogue:")).collect();
        assert_eq!(dialogues.len(), 2);
        assert!(!ass.contains("before clip"));
        assert!(dialogues[0].contains("0:00:00.20,0:00:02.90"));
        assert!(dialogues[0].ends_with("inside"));
        assert!(dialogues[1].contains("0:00:06.00,0:00:07.50"));
        assert!(dialogues[1].ends_with("crossing out"));
    }
    #[test]
    fn ass_escapes_text_and_uses_position() {
        let segs = vec![TranscriptSegment {
            start: 0.0,
            end: 1.0,
            text: "{tag} a\\b\nnext".into(),
        }];
        let style = SubtitleConfig {
            position: SubtitlePosition::Top,
            size: 10,
            ..Default::default()
        };
        let ass = build_ass(&segs, 0.0, 2.0, &style);
        assert!(ass.contains("Style: Default,Arial,72,&H00FFFFFF"));
        assert!(ass.contains(",8,20,20,22,1"));
        assert!(ass.contains(r"\{tag\} a\\b\Nnext"));
        let bottom = build_ass(&segs, 0.0, 2.0, &SubtitleConfig::default());
        assert!(bottom.contains(",2,20,20,22,1"));
    }
    #[test]
    fn args_burn_subtitles_after_crop() {
        let mut clip = Clip::new("c", 0.0, 5.0);
        clip.crop = Some(Crop {
            x: 1,
            y: 2,
            w: 3,
            h: 4,
        });
        let ass = Path::new("/tmp/st subs/clip.ass");
        let s = build_ffmpeg_args(&job(clip, ExportConfig::default()), None, Some(ass))
            .unwrap()
            .join(" ");
        assert!(s.contains("-vf crop=3:4:1:2,ass='/tmp/st subs/clip.ass'"));
    }
    #[test]
    fn args_fast_copy_rejects_subtitles() {
        let clip = Clip::new("c", 0.0, 5.0);
        let cfg = ExportConfig {
            fast_copy: true,
            ..Default::default()
        };
        assert!(matches!(
            build_ffmpeg_args(&job(clip, cfg), None, Some(Path::new("/tmp/x.ass"))),
            Err(ExportError::SubtitlesWithFastCopy { .. })
        ));
    }
    #[test]
    fn args_mix_audio_layers() {
        let clip = Clip::new("c", 10.0, 20.0);
        let mut job = job(clip, ExportConfig::default());
        job.audio_layers = vec![PathBuf::from("/m/b.mp3"), PathBuf::from("/m/c.wav")];
        let s = build_ffmpeg_args(&job, None, None).unwrap().join(" ");
        assert!(s.contains("-ss 10.000 -i /m/b.mp3"));
        assert!(s.contains("-ss 10.000 -i /m/c.wav"));
        assert!(s.contains(
            "-filter_complex [0:a][1:a][2:a]amix=inputs=3:duration=first:normalize=0[a]"
        ));
        assert!(s.contains("-map 0:v:0 -map [a]"));
    }
    #[test]
    fn args_fast_copy_rejects_audio_layers() {
        let clip = Clip::new("c", 0.0, 5.0);
        let cfg = ExportConfig {
            fast_copy: true,
            ..Default::default()
        };
        let mut job = job(clip, cfg);
        job.audio_layers = vec![PathBuf::from("/m/b.mp3")];
        assert!(matches!(
            build_ffmpeg_args(&job, None, None),
            Err(ExportError::LayersWithFastCopy { .. })
        ));
    }
    #[test]
    fn args_overlay_video_layers_with_crops() {
        let clip = Clip::new("c", 5.0, 15.0);
        let mut job = job(clip, ExportConfig::default());
        job.audio_layers = vec![PathBuf::from("/m/a.mp3")];
        job.video_layers = vec![
            VideoLayer {
                path: PathBuf::from("/m/cam.mp4"),
                crop: Some(Crop {
                    x: 10,
                    y: 20,
                    w: 320,
                    h: 240,
                }),
            },
            VideoLayer {
                path: PathBuf::from("/m/ov.png"),
                crop: None,
            },
        ];
        let s = build_ffmpeg_args(&job, None, None).unwrap().join(" ");
        assert!(s.contains("-ss 5.000 -i /m/a.mp3"));
        assert!(s.contains("-ss 5.000 -i /m/cam.mp4"));
        assert!(s.contains("-ss 5.000 -i /m/ov.png"));
        assert!(s.contains("[2:v]crop=320:240:10:20[l0]"));
        assert!(s.contains("[0:v][l0]overlay=10:20[v0]"));
        assert!(s.contains("[v0][3:v]overlay=0:0[v1]"));
        assert!(s.contains("[0:a][1:a]amix=inputs=2:duration=first:normalize=0[a]"));
        assert!(s.contains("-map [v1] -map [a]"));
        assert!(!s.contains("-vf"));
    }
    #[test]
    fn args_video_layers_map_audio_optional() {
        let clip = Clip::new("c", 0.0, 5.0);
        let mut job = job(clip, ExportConfig::default());
        job.video_layers = vec![VideoLayer {
            path: PathBuf::from("/m/ov.mp4"),
            crop: None,
        }];
        let s = build_ffmpeg_args(&job, None, None).unwrap().join(" ");
        assert!(s.contains("[0:v][1:v]overlay=0:0[v0]"));
        assert!(s.contains("-map [v0] -map 0:a:0?"));
    }
    #[test]
    fn args_video_layers_with_clip_crop_and_subtitles() {
        let mut clip = Clip::new("c", 0.0, 5.0);
        clip.crop = Some(Crop {
            x: 1,
            y: 2,
            w: 3,
            h: 4,
        });
        let mut job = job(clip, ExportConfig::default());
        job.video_layers = vec![VideoLayer {
            path: PathBuf::from("/m/ov.mp4"),
            crop: None,
        }];
        let s = build_ffmpeg_args(&job, None, Some(Path::new("/tmp/x.ass")))
            .unwrap()
            .join(" ");
        assert!(s.contains("[0:v]crop=3:4:1:2[base]"));
        assert!(s.contains("[base][1:v]overlay=0:0[v0]"));
        assert!(s.contains("[v0]ass='/tmp/x.ass'[vsub]"));
        assert!(s.contains("-map [vsub] -map 0:a:0?"));
    }
    #[test]
    fn args_fast_copy_rejects_video_layers() {
        let clip = Clip::new("c", 0.0, 5.0);
        let cfg = ExportConfig {
            fast_copy: true,
            ..Default::default()
        };
        let mut job = job(clip, cfg);
        job.video_layers = vec![VideoLayer {
            path: PathBuf::from("/m/ov.mp4"),
            crop: None,
        }];
        assert!(matches!(
            build_ffmpeg_args(&job, None, None),
            Err(ExportError::LayersWithFastCopy { .. })
        ));
    }
    #[test]
    fn args_watermark_before_subtitles() {
        let clip = Clip::new("c", 0.0, 5.0);
        let mut job = job(clip, ExportConfig::default());
        job.watermark = Some(WatermarkJob {
            image: PathBuf::from("/img/logo.png"),
            x: 100,
            y: 200,
            w: 300,
            opacity: 0.5,
        });
        let args = build_ffmpeg_args(&job, None, Some(Path::new("/tmp/t.ass"))).unwrap();
        let s = args.join(" ");
        assert!(s.contains("-i /img/logo.png"));
        assert!(s.contains("scale=300:-1,format=rgba,colorchannelmixer=aa=0.5"));
        assert!(s.contains("overlay=100:200"));
        assert!(s.contains("-map [vsub]"));
        let wm = s.find("overlay=100:200").unwrap();
        let sub = s.find("ass='/tmp/t.ass'").unwrap();
        assert!(wm < sub);
    }
    #[test]
    fn args_fast_copy_rejects_watermark() {
        let clip = Clip::new("c", 0.0, 5.0);
        let cfg = ExportConfig {
            fast_copy: true,
            ..Default::default()
        };
        let mut job = job(clip, cfg);
        job.watermark = Some(WatermarkJob {
            image: PathBuf::from("/img/logo.png"),
            x: 0,
            y: 0,
            w: 100,
            opacity: 1.0,
        });
        assert!(matches!(
            build_ffmpeg_args(&job, None, None),
            Err(ExportError::WatermarkWithFastCopy { .. })
        ));
    }
    #[test]
    fn duck_windows_and_volume_expr() {
        let audio = st_core::ClipAudio {
            volume: 1.0,
            mute: false,
            replace: None,
            duck: Some(st_core::ClipDuck {
                level: 0.2,
                window: 2.0,
            }),
        };
        let w = duck_windows(&audio, &[10.0, 20.0], 5.0, 30.0);
        assert_eq!(w, vec![(3.0, 7.0), (13.0, 17.0)]);
        let expr = audio_volume_expr(&audio, &w);
        assert_eq!(
            expr,
            "1.0000*if(between(t,3.000,7.000)+between(t,13.000,17.000),1,0.2000)"
        );
        let mut muted = audio.clone();
        muted.mute = true;
        assert_eq!(audio_volume_expr(&muted, &w), "0");
        let plain = st_core::ClipAudio {
            volume: 0.5,
            ..st_core::ClipAudio::default()
        };
        assert_eq!(audio_volume_expr(&plain, &[]), "0.5000");
    }
    #[test]
    fn args_clip_audio_replace_and_duck() {
        let mut clip = Clip::new("c", 10.0, 20.0);
        clip.audio = st_core::ClipAudio {
            volume: 1.0,
            mute: false,
            replace: Some("/m/take2.wav".into()),
            duck: Some(st_core::ClipDuck {
                level: 0.2,
                window: 1.0,
            }),
        };
        let mut job = job(clip, ExportConfig::default());
        job.events = vec![12.0];
        let args = build_ffmpeg_args(&job, None, None).unwrap();
        let s = args.join(" ");
        assert!(s.contains("-i /m/take2.wav"));
        assert!(s.contains(
            "[1:a]volume=volume='1.0000*if(between(t,1.000,3.000),1,0.2000)':eval=frame[pa]"
        ));
        assert!(s.contains("-map [pa]"));
    }
    #[test]
    fn args_fast_copy_rejects_audio_edits() {
        let mut clip = Clip::new("c", 0.0, 5.0);
        clip.audio.mute = true;
        let cfg = ExportConfig {
            fast_copy: true,
            ..Default::default()
        };
        let job = job(clip, cfg);
        assert!(matches!(
            build_ffmpeg_args(&job, None, None),
            Err(ExportError::AudioEditWithFastCopy { .. })
        ));
    }
    fn overlay_item(kind: st_core::ItemKind, start: f64, end: f64) -> st_core::TrackItem {
        st_core::TrackItem {
            id: Default::default(),
            kind,
            source: "assets/logo.png".into(),
            text: "hi: there".into(),
            start,
            end,
            x: 0.1,
            y: 0.2,
            w: 0.3,
            opacity: 0.5,
            size: 0.08,
            color: "#ff0000".into(),
            volume: 0.8,
        }
    }
    #[test]
    fn args_overlay_items_image_and_text() {
        let clip = Clip::new("c", 10.0, 20.0);
        let mut job = job(clip, ExportConfig::default());
        job.items = vec![
            overlay_item(st_core::ItemKind::Image, 11.0, 13.0),
            overlay_item(st_core::ItemKind::Text, 12.0, 14.0),
            overlay_item(st_core::ItemKind::Image, 100.0, 101.0),
        ];
        let args = build_ffmpeg_args(&job, None, None).unwrap();
        let s = args.join(" ");
        assert_eq!(s.matches("assets/logo.png").count(), 1);
        assert!(s.contains("[1:v][0:v]scale2ref=w=main_w*0.3000:h=ow/a[oi0]"));
        assert!(s.contains(
            "[0:v][oi0]overlay=x=main_w*0.1000:y=main_h*0.2000:alpha=0.5000:enable='between(t,1.000,3.000)'[o0]"
        ));
        assert!(s.contains(
            "[o0]drawtext=text='hi\\: there':expansion=none:fontcolor=0xff0000:fontsize=h*0.0800:x=w*0.1000:y=h*0.2000:alpha=0.5000:enable='between(t,2.000,4.000)'[t1]"
        ));
        assert!(!s.contains("90.000"));
        assert!(s.contains("-map [t1]"));
    }
    #[test]
    fn args_fast_copy_rejects_overlays() {
        let clip = Clip::new("c", 0.0, 5.0);
        let cfg = ExportConfig {
            fast_copy: true,
            ..Default::default()
        };
        let mut job = job(clip, cfg);
        job.items = vec![overlay_item(st_core::ItemKind::Text, 0.0, 2.0)];
        assert!(matches!(
            build_ffmpeg_args(&job, None, None),
            Err(ExportError::ItemsWithFastCopy { .. })
        ));
    }
    #[test]
    fn args_audio_items_mix() {
        let clip = Clip::new("c", 10.0, 20.0);
        let mut job = job(clip, ExportConfig::default());
        let mut sfx = overlay_item(st_core::ItemKind::Audio, 11.0, 13.5);
        sfx.source = "assets/boom.mp3".into();
        sfx.volume = 0.5;
        let mut late = overlay_item(st_core::ItemKind::Audio, 30.0, 32.0);
        late.source = "assets/late.mp3".into();
        job.items = vec![sfx, late];
        let args = build_ffmpeg_args(&job, None, None).unwrap();
        let s = args.join(" ");
        assert_eq!(s.matches("assets/boom.mp3").count(), 1);
        assert!(!s.contains("assets/late.mp3"));
        assert!(s.contains(
            "[1:a]atrim=0.000:2.500,asetpts=PTS-STARTPTS,volume=0.500,adelay=1000:all=1[sfx0]"
        ));
        assert!(s.contains("[0:a][sfx0]amix=inputs=2:duration=first:normalize=0[a]"));
    }
    #[test]
    fn args_audio_item_shifted_into_clip() {
        let clip = Clip::new("c", 10.0, 20.0);
        let mut job = job(clip, ExportConfig::default());
        let mut sfx = overlay_item(st_core::ItemKind::Audio, 5.0, 14.0);
        sfx.source = "assets/boom.mp3".into();
        job.items = vec![sfx];
        let args = build_ffmpeg_args(&job, None, None).unwrap();
        let s = args.join(" ");
        assert!(s.contains(
            "[1:a]atrim=5.000:9.000,asetpts=PTS-STARTPTS,volume=0.800,adelay=0:all=1[sfx0]"
        ));
    }
    #[test]
    fn ass_filter_escapes_path() {
        let f = ass_filter(Path::new("C:\\Users\\o'brien\\t.ass"));
        assert_eq!(f, "ass='C:/Users/o\\'brien/t.ass'");
        assert_eq!(ass_filter(Path::new("/tmp/x.ass")), "ass='/tmp/x.ass'");
    }
    #[test]
    fn find_ffmpeg_works_or_fails_cleanly() {
        match find_ffmpeg() {
            Ok(p) => assert!(p.exists()),
            Err(ExportError::NoFfmpeg) => {}
            Err(other) => panic!("unexpected error: {other}"),
        }
    }
}
