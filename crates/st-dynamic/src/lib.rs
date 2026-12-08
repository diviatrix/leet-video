use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use tokio::io::AsyncReadExt;

/// Build a child process that never flashes a console window on Windows.
fn tool_command(program: impl AsRef<std::ffi::OsStr>) -> tokio::process::Command {
    let mut cmd = tokio::process::Command::new(program);
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    cmd
}

const MAGIC: &[u8; 4] = b"STVD";
const FORMAT_VERSION: u32 = 2;
const HEADER_LEN: u64 = 40;

pub const MIN_MATRIX_SIDE: u32 = 8;
pub const MAX_MATRIX_SIDE: u32 = 128;

/// Analysis settings — affect the output and thus take part in cache
/// fingerprinting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AnalyzeOptions {
    /// Long side of the comparison matrix (8..=128).
    pub matrix_size: u32,
    /// 0 = keyframes only; N >= 1 = every Nth frame (1 = every frame).
    pub frame_step: u32,
}

impl Default for AnalyzeOptions {
    fn default() -> Self {
        Self {
            matrix_size: MAX_MATRIX_SIDE,
            frame_step: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Frame {
    pub t: f64,
    pub pixels: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VdynFile {
    pub source_size: u64,
    pub source_mtime: i64,
    pub width: u16,
    pub height: u16,
    /// Settings fingerprint: matrix long side used for the analysis.
    pub matrix_size: u32,
    /// Settings fingerprint: 0 = keyframes, N = every Nth frame.
    pub frame_step: u32,
    pub frames: Vec<Frame>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DynSample {
    pub t: f64,
    pub d: f32,
}

#[derive(Debug, thiserror::Error)]
pub enum AnalyzeError {
    #[error("io: {0}")]
    Io(#[from] std::io::Error),

    #[error("ffprobe: {0}")]
    Probe(String),

    #[error("ffmpeg: {0}")]
    Decode(String),

    #[error("no keyframes found in the video")]
    NoKeyframes,

    #[error("cancelled")]
    Cancelled,
}

#[derive(Debug, Clone, Copy)]
pub struct AnalyzeProgress {
    /// Overall progress, 0..=100.
    pub percent: u32,
    /// "frames" = splitting the video into frames; "analyze" = comparing frames.
    pub stage: &'static str,
}

pub fn target_size(w: u32, h: u32, matrix_size: u32) -> (u16, u16) {
    let wide = w
        .max(h)
        .clamp(MIN_MATRIX_SIDE, MAX_MATRIX_SIDE)
        .min(matrix_size.clamp(MIN_MATRIX_SIDE, MAX_MATRIX_SIDE));
    let narrow = (w.min(h) * wide / w.max(h).max(1))
        .max(MIN_MATRIX_SIDE)
        .min(wide);
    if w >= h {
        (wide as u16, narrow as u16)
    } else {
        (narrow as u16, wide as u16)
    }
}

pub fn mean_abs_diff(a: &[u8], b: &[u8]) -> f32 {
    if a.is_empty() || a.len() != b.len() {
        return 0.0;
    }
    let sum: u64 = a
        .iter()
        .zip(b.iter())
        .map(|(x, y)| (*x as i32 - *y as i32).unsigned_abs() as u64)
        .sum();
    sum as f32 / (a.len() as f32 * 255.0)
}

pub fn dyn_samples(file: &VdynFile) -> Vec<DynSample> {
    let mut out = Vec::with_capacity(file.frames.len().saturating_sub(1));
    for i in 0..file.frames.len().saturating_sub(1) {
        out.push(DynSample {
            t: file.frames[i].t,
            d: mean_abs_diff(&file.frames[i].pixels, &file.frames[i + 1].pixels),
        });
    }
    out
}

pub fn write_vdyn(path: &Path, file: &VdynFile) -> std::io::Result<()> {
    let mut buf: Vec<u8> = Vec::with_capacity(
        HEADER_LEN as usize + file.frames.len() * (8 + file.width as usize * file.height as usize),
    );
    buf.extend_from_slice(MAGIC);
    buf.extend_from_slice(&FORMAT_VERSION.to_le_bytes());
    buf.extend_from_slice(&file.source_size.to_le_bytes());
    buf.extend_from_slice(&file.source_mtime.to_le_bytes());
    buf.extend_from_slice(&file.width.to_le_bytes());
    buf.extend_from_slice(&file.height.to_le_bytes());
    buf.extend_from_slice(&file.matrix_size.to_le_bytes());
    buf.extend_from_slice(&file.frame_step.to_le_bytes());
    buf.extend_from_slice(&(file.frames.len() as u32).to_le_bytes());
    for frame in &file.frames {
        buf.extend_from_slice(&frame.t.to_le_bytes());
        buf.extend_from_slice(&frame.pixels);
    }
    std::fs::write(path, buf)
}

pub fn read_vdyn(path: &Path) -> std::io::Result<VdynFile> {
    let data = std::fs::read(path)?;
    if data.len() < HEADER_LEN as usize || &data[0..4] != MAGIC {
        return Err(bad_format());
    }
    let version = u32::from_le_bytes(data[4..8].try_into().unwrap());
    if version != FORMAT_VERSION {
        return Err(bad_format());
    }
    let source_size = u64::from_le_bytes(data[8..16].try_into().unwrap());
    let source_mtime = i64::from_le_bytes(data[16..24].try_into().unwrap());
    let width = u16::from_le_bytes(data[24..26].try_into().unwrap());
    let height = u16::from_le_bytes(data[26..28].try_into().unwrap());
    let matrix_size = u32::from_le_bytes(data[28..32].try_into().unwrap());
    let frame_step = u32::from_le_bytes(data[32..36].try_into().unwrap());
    let count = u32::from_le_bytes(data[36..40].try_into().unwrap()) as usize;
    let entry = 8 + width as usize * height as usize;
    if data.len() < HEADER_LEN as usize + count * entry || width == 0 || height == 0 {
        return Err(bad_format());
    }
    let mut frames = Vec::with_capacity(count);
    for i in 0..count {
        let off = HEADER_LEN as usize + i * entry;
        let t = f64::from_le_bytes(data[off..off + 8].try_into().unwrap());
        let pixels = data[off + 8..off + entry].to_vec();
        frames.push(Frame { t, pixels });
    }
    Ok(VdynFile {
        source_size,
        source_mtime,
        width,
        height,
        matrix_size,
        frame_step,
        frames,
    })
}

pub fn is_fresh(file: &VdynFile, video: &Path, opts: AnalyzeOptions) -> bool {
    let Ok(meta) = std::fs::metadata(video) else {
        return false;
    };
    // Settings changed → the cached analysis no longer matches what the user
    // configured, treat as stale.
    if file.matrix_size != opts.matrix_size || file.frame_step != opts.frame_step {
        return false;
    }
    let mtime = meta
        .modified()
        .ok()
        .and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    meta.len() == file.source_size && mtime == file.source_mtime
}

fn bad_format() -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidData, "bad .vdyn file")
}

/// Map a point inside one of the two stages onto the overall 0..=100 range:
/// stage "frames" owns 0..50, stage "analyze" owns 50..100.
fn progress_at(stage: &str, t: f64, duration: f64, done: usize, total: usize) -> u32 {
    let frac = if duration > 0.0 {
        (t / duration).clamp(0.0, 1.0)
    } else if total > 0 {
        done as f64 / total as f64
    } else {
        0.0
    };
    let base = if stage == "frames" { 0.0 } else { 50.0 };
    ((base + frac * 50.0) as u32).min(100)
}

pub fn vdyn_path(video: &Path) -> PathBuf {
    video.with_extension("vdyn")
}

pub async fn analyze(
    video: &Path,
    ffmpeg: &Path,
    ffprobe: &Path,
    opts: AnalyzeOptions,
    cancel: &AtomicBool,
    mut on_progress: impl FnMut(AnalyzeProgress),
) -> Result<VdynFile, AnalyzeError> {
    let video_s = video.to_string_lossy().into_owned();
    let meta = std::fs::metadata(video)?;
    let frame_step = opts.frame_step;

    let dims = run_capture(
        ffprobe,
        &[
            "-v".into(),
            "error".into(),
            "-select_streams".into(),
            "v:0".into(),
            "-show_entries".into(),
            "stream=width,height,duration".into(),
            "-of".into(),
            "csv=p=0".into(),
            video_s.clone(),
        ],
        "ffprobe",
    )
    .await?;
    let (w, h, duration) =
        parse_dims(&dims).ok_or_else(|| AnalyzeError::Probe("no video dimensions".into()))?;
    let (ow, oh) = target_size(w, h, opts.matrix_size);
    let frame_bytes = ow as usize * oh as usize;

    // Frame selection: keyframes only (frame_step == 0) or every Nth frame.
    let mut probe_args = vec![
        "-v".into(),
        "error".into(),
        "-select_streams".into(),
        "v:0".into(),
    ];
    if frame_step == 0 {
        probe_args.push("-skip_frame".into());
        probe_args.push("nokey".into());
    }
    probe_args.extend([
        "-show_entries".into(),
        "frame=best_effort_timestamp_time".into(),
        "-of".into(),
        "csv=p=0".into(),
        video_s.clone(),
    ]);
    // Split the video into frame timestamps. This streams ffprobe's output so
    // the "frames" stage shows real progress instead of sitting at 0%.
    on_progress(AnalyzeProgress {
        percent: 0,
        stage: "frames",
    });
    let mut times: Vec<f64> = Vec::new();
    {
        use tokio::io::{AsyncBufReadExt, BufReader};
        let mut child = tool_command(ffprobe)
            .args(&probe_args)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map_err(|e| AnalyzeError::Probe(format!("ffprobe: {e}")))?;
        let stdout = child.stdout.take().unwrap();
        let mut lines = BufReader::new(stdout).lines();
        let mut last_pct = 0u32;
        while let Some(line) = lines.next_line().await.map_err(AnalyzeError::Io)? {
            if let Ok(t) = line.trim().parse::<f64>() {
                times.push(t);
                // Report every ~1% of the timeline so the bar moves steadily.
                let pct = progress_at("frames", t, duration, times.len(), 0);
                if pct != last_pct {
                    last_pct = pct;
                    on_progress(AnalyzeProgress {
                        percent: pct,
                        stage: "frames",
                    });
                }
            }
            if cancel.load(Ordering::Relaxed) {
                let _ = child.kill().await;
                return Err(AnalyzeError::Cancelled);
            }
        }
        let status = child.wait().await.map_err(AnalyzeError::Io)?;
        if !status.success() {
            return Err(AnalyzeError::Probe("ffprobe frame listing failed".into()));
        }
    }
    times.sort_by(|a, b| a.total_cmp(b));
    if frame_step > 1 {
        times = times.into_iter().step_by(frame_step as usize).collect();
    }
    if times.is_empty() {
        return Err(AnalyzeError::NoKeyframes);
    }

    let mtime = meta
        .modified()
        .ok()
        .and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);

    // Decode the selected frames: keyframes only, or every Nth decoded frame.
    let mut decode_args: Vec<String> = vec!["-v".to_string(), "error".to_string()];
    if frame_step == 0 {
        decode_args.push("-skip_frame".to_string());
        decode_args.push("nokey".to_string());
    }
    decode_args.push("-i".to_string());
    decode_args.push(video_s);
    let select = if frame_step > 1 {
        format!("select=not(mod(n\\,{frame_step})),")
    } else {
        String::new()
    };
    decode_args.push("-vf".to_string());
    decode_args.push(format!(
        "{select}scale={ow}:{oh}:flags=area,format=gray"
    ));
    decode_args.push("-fps_mode".to_string());
    decode_args.push("passthrough".to_string());
    decode_args.push("-f".to_string());
    decode_args.push("rawvideo".to_string());
    decode_args.push("pipe:1".to_string());

    let mut child = tool_command(ffmpeg)
        .args(&decode_args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| AnalyzeError::Decode(e.to_string()))?;

    let mut stdout = child.stdout.take().unwrap();
    let total = times.len();
    let mut frames: Vec<Frame> = Vec::with_capacity(total);
    let mut buf = vec![0u8; frame_bytes];
    loop {
        if cancel.load(Ordering::Relaxed) {
            let _ = child.kill().await;
            return Err(AnalyzeError::Cancelled);
        }
        match stdout.read_exact(&mut buf).await {
            Ok(_) => {
                let t = times[frames.len().min(total - 1)];
                frames.push(Frame {
                    t,
                    pixels: buf.clone(),
                });
                on_progress(AnalyzeProgress {
                    percent: progress_at(
                        "analyze",
                        t,
                        duration,
                        frames.len().min(total),
                        total,
                    ),
                    stage: "analyze",
                });
                if frames.len() >= total {
                    break;
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(e) => {
                let _ = child.kill().await;
                return Err(AnalyzeError::Io(e));
            }
        }
    }
    let _ = child.wait().await;

    frames.truncate(total);
    if frames.is_empty() {
        return Err(AnalyzeError::NoKeyframes);
    }
    Ok(VdynFile {
        source_size: meta.len(),
        source_mtime: mtime,
        width: ow,
        height: oh,
        matrix_size: opts.matrix_size,
        frame_step: opts.frame_step,
        frames,
    })
}

async fn run_capture(cmd: &Path, args: &[String], name: &str) -> Result<String, AnalyzeError> {
    let out = tool_command(cmd)
        .args(args)
        .stdin(std::process::Stdio::null())
        .output()
        .await
        .map_err(|e| AnalyzeError::Probe(format!("{name}: {e}")))?;
    if !out.status.success() {
        return Err(AnalyzeError::Probe(format!(
            "{name} failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        )));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn parse_dims(text: &str) -> Option<(u32, u32, f64)> {
    let line = text.lines().next()?.trim();
    let mut parts = line.split(',');
    let w = parts.next()?.trim().parse().ok()?;
    let h = parts.next()?.trim().parse().ok()?;
    // duration may be "N/A" for some containers; fall back to 0 (percentage
    // then goes by frame count instead of timestamps).
    let duration = parts
        .next()
        .and_then(|s| s.trim().parse::<f64>().ok())
        .unwrap_or(0.0);
    Some((w, h, duration))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(frames: Vec<Frame>) -> VdynFile {
        VdynFile {
            source_size: 1,
            source_mtime: 0,
            width: 2,
            height: 2,
            matrix_size: MAX_MATRIX_SIDE,
            frame_step: 0,
            frames,
        }
    }

    #[test]
    fn target_size_keeps_aspect_and_bounds() {
        assert_eq!(target_size(1920, 1080, 128), (128, 72));
        assert_eq!(target_size(1080, 1920, 128), (72, 128));
        assert_eq!(target_size(64, 48, 128), (64, 48));
        assert_eq!(target_size(4000, 100, 128), (128, 8));
        // Smaller user-chosen matrix.
        assert_eq!(target_size(1920, 1080, 64), (64, 36));
        assert_eq!(target_size(1920, 1080, 16), (16, 9));
    }

    #[test]
    fn mean_abs_diff_ranges() {
        assert_eq!(mean_abs_diff(&[0, 0, 0, 0], &[0, 0, 0, 0]), 0.0);
        assert_eq!(mean_abs_diff(&[0, 0], &[255, 255]), 1.0);
        assert!((mean_abs_diff(&[0, 255], &[127, 255]) - 127.0 / 510.0).abs() < 1e-6);
        assert_eq!(mean_abs_diff(&[], &[1]), 0.0);
    }

    #[test]
    fn dyn_samples_compare_consecutive_frames() {
        let f = file(vec![
            Frame {
                t: 1.0,
                pixels: vec![0, 0, 0, 0],
            },
            Frame {
                t: 3.0,
                pixels: vec![255, 255, 0, 0],
            },
            Frame {
                t: 5.0,
                pixels: vec![255, 255, 0, 0],
            },
        ]);
        let s = dyn_samples(&f);
        assert_eq!(s.len(), 2);
        assert_eq!(s[0].t, 1.0);
        assert!((s[0].d - 0.5).abs() < 1e-6);
        assert_eq!(s[1].t, 3.0);
        assert_eq!(s[1].d, 0.0);
    }

    #[test]
    fn vdyn_roundtrip_and_freshness() {
        let dir = tempfile::tempdir().unwrap();
        let video = dir.path().join("clip.mp4");
        std::fs::write(&video, vec![7u8; 42]).unwrap();
        let meta = std::fs::metadata(&video).unwrap();
        let mtime = meta
            .modified()
            .unwrap()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;

        let f = VdynFile {
            source_size: meta.len(),
            source_mtime: mtime,
            width: 2,
            height: 1,
            matrix_size: 128,
            frame_step: 0,
            frames: vec![
                Frame {
                    t: 0.5,
                    pixels: vec![1, 2],
                },
                Frame {
                    t: 1.5,
                    pixels: vec![3, 4],
                },
            ],
        };
        let path = vdyn_path(&video);
        write_vdyn(&path, &f).unwrap();
        let back = read_vdyn(&path).unwrap();
        assert_eq!(back, f);
        assert!(is_fresh(&back, &video, AnalyzeOptions { matrix_size: 128, frame_step: 0 }));

        std::fs::write(&video, vec![9u8; 99]).unwrap();
        assert!(!is_fresh(&back, &video, AnalyzeOptions { matrix_size: 128, frame_step: 0 }));

        // Settings change also invalidates the cache.
        std::fs::write(&video, vec![7u8; 42]).unwrap();
        assert!(!is_fresh(
            &back,
            &video,
            AnalyzeOptions {
                matrix_size: 64,
                frame_step: 0,
            }
        ));
        assert!(!is_fresh(
            &back,
            &video,
            AnalyzeOptions {
                matrix_size: 128,
                frame_step: 5,
            }
        ));
    }

    #[test]
    fn read_rejects_garbage() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("bad.vdyn");
        std::fs::write(&path, b"not a vdyn file").unwrap();
        assert!(read_vdyn(&path).is_err());
    }
}
