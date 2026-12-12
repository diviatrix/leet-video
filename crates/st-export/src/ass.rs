#![allow(clippy::too_many_arguments)]
use crate::{RenderJob, Result};
use st_core::{SubtitleConfig, SubtitlePosition, TranscriptSegment};
use std::path::{Path, PathBuf};

const ASS_PLAY_RES_Y: f64 = 720.0;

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
pub(crate) fn write_ass_file(job: &RenderJob) -> Result<PathBuf> {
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
