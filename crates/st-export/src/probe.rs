use std::path::Path;
use std::process::Stdio;

use crate::find_ffprobe;
use crate::tool_command;

pub async fn probe_has_audio(ffprobe: &Path, media: &Path) -> Result<bool, String> {
    let output = tool_command(ffprobe)
        .args([
            "-v",
            "error",
            "-select_streams",
            "a",
            "-show_entries",
            "stream=codec_type",
            "-of",
            "csv=p=0",
        ])
        .arg(media)
        .stdin(Stdio::null())
        .output()
        .await
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err(format!(
            "ffprobe failed (exit {}): {}",
            output.status.code().unwrap_or(-1),
            st_core::process::stderr_tail(&output)
        ));
    }
    Ok(!String::from_utf8_lossy(&output.stdout).trim().is_empty())
}

pub async fn probe_duration(ffprobe: &Path, media: &Path) -> Result<f64, String> {
    let output = tool_command(ffprobe)
        .args([
            "-v",
            "error",
            "-show_entries",
            "format=duration",
            "-of",
            "csv=p=0",
        ])
        .arg(media)
        .stdin(Stdio::null())
        .output()
        .await
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err(format!(
            "ffprobe failed (exit {}): {}",
            output.status.code().unwrap_or(-1),
            st_core::process::stderr_tail(&output)
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .trim()
        .parse::<f64>()
        .unwrap_or(0.0))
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

pub async fn probe_video_size(media: &Path) -> Option<(u32, u32, String)> {
    let ffprobe = find_ffprobe().ok()?;
    let output = tool_command(&ffprobe)
        .args([
            "-v",
            "error",
            "-select_streams",
            "v:0",
            "-show_entries",
            "stream=width,height,avg_frame_rate",
            "-of",
            "default=nw=1:nk=1",
        ])
        .arg(media)
        .stdin(Stdio::null())
        .output()
        .await
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let mut lines = text.trim().lines().map(str::trim);
    let width = lines.next()?.parse::<u32>().ok()?;
    let height = lines.next()?.parse::<u32>().ok()?;
    let rate = lines
        .next()
        .map(str::to_string)
        .filter(|r| !r.is_empty() && r != "0/0");
    if width == 0 || height == 0 {
        return None;
    }
    Some((width, height, rate.unwrap_or_else(|| "30".to_string())))
}
