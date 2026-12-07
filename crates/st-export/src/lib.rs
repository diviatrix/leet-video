//! Рендер клипов stream-tracker через ffmpeg (отдельный процесс, sidecar).
//!
//! Логика и именование — docs/schema.md → «Рендер», точность границ —
//! docs/behavior.md → «Клипы и экспорт».

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use st_core::timefmt::parse_hms;
use st_core::{Clip, Codec, Container, ExportConfig};
use thiserror::Error;
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, BufReader};
use tokio::process::Command;

#[derive(Debug, Error)]
pub enum ExportError {
    #[error("ffmpeg не найден: добавьте в PATH или укажите ST_FFMPEG")]
    NoFfmpeg,
    #[error("клип '{name}': в режиме fast_copy кроп недоступен (нужен ре-энкод)")]
    CropWithFastCopy { name: String },
    #[error("клип '{name}': out ({out}) должен быть больше in ({in_point})")]
    BadRange {
        name: String,
        in_point: f64,
        out: f64,
    },
    #[error("ffmpeg завершился с кодом {code}: {stderr}")]
    FfmpegFailed { code: i32, stderr: String },
    #[error("рендер отменён")]
    Cancelled,
    #[error("ошибка запуска ffmpeg: {0}")]
    Io(#[from] std::io::Error),
}

type Result<T> = std::result::Result<T, ExportError>;

// ---------------------------------------------------------------------------
// Задание на рендер
// ---------------------------------------------------------------------------

/// Одна единица работы очереди.
#[derive(Debug, Clone)]
pub struct RenderJob {
    pub input: PathBuf,
    pub output: PathBuf,
    pub clip: Clip,
    pub settings: ExportConfig,
}

/// Имя выходного файла без каталога: `<stem>_<имя-клипа>.<container>`.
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
            // серия небуквенных символов схлопывается в один '_'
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

/// Устраняет коллизии имён: `name.mp4`, `name_2.mp4`, `name_3.mp4`, …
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

// ---------------------------------------------------------------------------
// Аргументы ffmpeg
// ---------------------------------------------------------------------------

fn codec_args(codec: Codec, container: Container, bitrate_kbps: u32) -> Vec<String> {
    let mut args = match codec {
        Codec::H264 => vec!["-c:v".into(), "libx264".into()],
        Codec::H265 => vec!["-c:v".into(), "libx265".into()],
    };
    // Битрейт ре-энкода — от 1000 кбит/с до битрейта источника
    // (docs/schema.md → «Рендер»).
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
        args.extend(["-tag:v".into(), "hvc1".into()]); // совместимость mp4/Apple-софта
    }
    args
}

/// Минимальный битрейт ре-энкода, кбит/с.
pub const MIN_BITRATE_KBPS: u32 = 1000;

/// Верхняя граница, если битрейт источника неизвестен, кбит/с.
pub const FALLBACK_BITRATE_KBPS: u32 = 12_000;

/// Целевой битрейт ре-энкода клипа: от 1000 кбит/с до битрейта источника.
///
/// `quality` (0..=100) — положение в этом диапазоне: 0 — минимум (1000 кбит/с),
/// 100 — битрейт источника. Если битрейт источника неизвестен или ниже
/// минимума, диапазон сжимается к 1000 кбит/с / берётся фолбэк.
pub fn target_bitrate_kbps(quality: u8, source_kbps: Option<u32>) -> u32 {
    let source = source_kbps
        .unwrap_or(FALLBACK_BITRATE_KBPS)
        .max(MIN_BITRATE_KBPS);
    let q = u32::from(quality.min(100));
    MIN_BITRATE_KBPS + (source - MIN_BITRATE_KBPS) * q / 100
}

/// Собирает аргументы ffmpeg для одного клипа.
///
/// `source_kbps` — битрейт видеопотока источника в кбит/с (верхняя граница
/// качества ре-энкода); `None` — неизвестен (см. [`target_bitrate_kbps`]).
///
/// Точный режим (по умолчанию): `-ss` до `-i` (быстрый seek с докодированием до
/// точного кадра при ре-энкоде) + `-t` — длительность. `fast_copy`: `-c copy`,
/// граница сдвигается до ключевого кадра.
pub fn build_ffmpeg_args(job: &RenderJob, source_kbps: Option<u32>) -> Result<Vec<String>> {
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

    if job.settings.fast_copy {
        args.extend(["-c".into(), "copy".into()]);
    } else {
        if let Some(crop) = &clip.crop {
            args.extend([
                "-vf".into(),
                format!("crop={}:{}:{}:{}", crop.w, crop.h, crop.x, crop.y),
            ]);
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

// ---------------------------------------------------------------------------
// Поиск ffmpeg / ffprobe
// ---------------------------------------------------------------------------

/// Путь к утилите: `ST_<NAME>` → `./ffmpeg/<exe>` → PATH.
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
    let local = PathBuf::from("ffmpeg").join(&exe);
    if local.exists() {
        return Ok(local);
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

/// Путь к ffmpeg: `ST_FFMPEG` → `./ffmpeg/ffmpeg` → PATH.
pub fn find_ffmpeg() -> Result<PathBuf> {
    find_tool("ST_FFMPEG", "ffmpeg")
}

/// Путь к ffprobe: `ST_FFPROBE` → `./ffmpeg/ffprobe` → PATH.
pub fn find_ffprobe() -> Result<PathBuf> {
    find_tool("ST_FFPROBE", "ffprobe")
}

/// Битрейт видеопотока источника в кбит/с (`ffprobe`); `None` — определить
/// не удалось (тогда берётся фолбэк, см. [`target_bitrate_kbps`]).
pub async fn probe_video_bitrate_kbps(input: &Path) -> Option<u32> {
    let ffprobe = find_ffprobe().ok()?;
    for entries in ["stream=bit_rate", "format=bit_rate"] {
        let output = Command::new(&ffprobe)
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
        // bit_rate бывает «N/A» — берём первую строку с числом (бит/с).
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

// ---------------------------------------------------------------------------
// Очередь
// ---------------------------------------------------------------------------

/// Прогресс текущего клипа.
#[derive(Debug, Clone)]
pub struct RenderProgress {
    /// Индекс клипа в очереди (0-based), всего — `clip_count`.
    pub clip_index: usize,
    pub clip_count: usize,
    pub clip_name: String,
    pub seconds_done: f64,
    pub duration: f64,
}

/// Итог рендера очереди.
#[derive(Debug, Default, Clone)]
pub struct RenderReport {
    pub outputs: Vec<PathBuf>,
    /// Ошибки по клипам: (имя, текст). Остальные клипы при этом отрендерены.
    pub errors: Vec<(String, String)>,
    pub cancelled: bool,
}

/// Прогоняет очередь через ffmpeg.
///
/// Ошибка одного клипа не останавливает очередь (копится в `report.errors`);
/// отмена — через `cancel` (останавливает текущий ffmpeg и выходит).
pub async fn render_queue(
    jobs: Vec<RenderJob>,
    cancel: Arc<AtomicBool>,
    on_progress: &(dyn Fn(RenderProgress) + Send + Sync),
) -> Result<RenderReport> {
    let ffmpeg = find_ffmpeg()?;
    // Битрейт источника — верхняя граница качества ре-энкода; все клипы очереди
    // режутся из одного видео, опрашиваем один раз.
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
        let args = match build_ffmpeg_args(&job, source_kbps) {
            Ok(args) => args,
            Err(e) => {
                report.errors.push((job.clip.name.clone(), e.to_string()));
                continue;
            }
        };
        let duration = job.clip.duration();
        let name = job.clip.name.clone();
        match render_one(&ffmpeg, &args, duration, &cancel, &|seconds_done| {
            on_progress(RenderProgress {
                clip_index,
                clip_count,
                clip_name: name.clone(),
                seconds_done,
                duration,
            })
        })
        .await
        {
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
    let mut child = Command::new(ffmpeg)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()?;

    let stdout = child.stdout.take().expect("stdout piped");
    let stderr = child.stderr.take().expect("stderr piped");
    let stderr_task = tokio::spawn(read_to_end(stderr));

    // ffmpeg пишет `-progress pipe:1` в stdout: out_time=HH:MM:SS.uuuuuu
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
    use st_core::{Crop, ExportConfig};

    fn job(clip: Clip, cfg: ExportConfig) -> RenderJob {
        RenderJob {
            input: PathBuf::from("/videos/stream.mkv"),
            output: PathBuf::from("/videos/clips/x.mp4"),
            clip,
            settings: cfg,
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
        let args = build_ffmpeg_args(&job(clip, ExportConfig::default()), Some(8000)).unwrap();
        let s = args.join(" ");
        assert!(s.contains("-ss 120.000"));
        assert!(s.contains("-t 7.500"));
        assert!(s.contains("-vf crop=720:1280:100:0"));
        assert!(s.contains("-c:v libx264"));
        assert!(s.contains("-b:v 8000k")); // quality 100 = битрейт источника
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
            build_ffmpeg_args(&job(clip, cfg), None),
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
        let s = build_ffmpeg_args(&job(clip, cfg), None).unwrap().join(" ");
        assert!(s.contains("-c copy"));
        assert!(!s.contains("-c:v"));
    }

    #[test]
    fn args_reject_bad_range() {
        let clip = Clip::new("c", 5.0, 5.0);
        assert!(matches!(
            build_ffmpeg_args(&job(clip, ExportConfig::default()), None),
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
        let s = build_ffmpeg_args(&job(clip, cfg), None).unwrap().join(" ");
        assert!(s.contains("-c:v libx265"));
        assert!(s.contains("-tag:v hvc1"));
    }

    #[test]
    fn bitrate_scales_from_1000k_to_source() {
        // quality 100 = битрейт источника, 0 = 1000 кбит/с, середина — между ними
        assert_eq!(target_bitrate_kbps(100, Some(8000)), 8000);
        assert_eq!(target_bitrate_kbps(0, Some(8000)), MIN_BITRATE_KBPS);
        assert_eq!(target_bitrate_kbps(50, Some(5000)), 3000);
        // источник ниже минимума / неизвестен
        assert_eq!(target_bitrate_kbps(100, Some(600)), MIN_BITRATE_KBPS);
        assert_eq!(target_bitrate_kbps(100, None), FALLBACK_BITRATE_KBPS);
        assert_eq!(target_bitrate_kbps(0, None), MIN_BITRATE_KBPS);
        // quality ограничен 100
        assert_eq!(target_bitrate_kbps(150, Some(8000)), 8000);
    }

    #[test]
    fn args_use_bitrate_not_crf() {
        let clip = Clip::new("c", 0.0, 1.0);
        let s = build_ffmpeg_args(&job(clip, ExportConfig::default()), Some(6000))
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
        std::fs::write(&p1, b"").unwrap(); // файл существует → коллизия
        let p2 = unique_output_path(dir.path(), "a.mp4", &mut taken);
        let p3 = unique_output_path(dir.path(), "a.mp4", &mut taken);
        assert_eq!(p1.file_name().unwrap(), "a.mp4");
        assert_eq!(p2.file_name().unwrap(), "a_2.mp4");
        assert_eq!(p3.file_name().unwrap(), "a_3.mp4");
    }

    #[test]
    fn find_ffmpeg_works_or_fails_cleanly() {
        // На машине разработки ffmpeg установлен; суть теста — что функция
        // не паникует и возвращает валидный путь либо понятную ошибку.
        match find_ffmpeg() {
            Ok(p) => assert!(p.exists()),
            Err(ExportError::NoFfmpeg) => {}
            Err(other) => panic!("неожиданная ошибка: {other}"),
        }
    }
}
