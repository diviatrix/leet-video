use crate::ass::ass_filter;
use crate::{ExportError, RenderJob, Result, WatermarkJob};
use st_core::{Codec, Container};
use std::path::Path;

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
pub(crate) fn clamp_window(start: f64, end: f64, duration: f64) -> Option<(f64, f64)> {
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
#[derive(Debug, Clone, Copy)]
pub(crate) struct OverlayText<'a> {
    pub text: &'a str,
    pub x: f64,
    pub y: f64,
    pub size: f64,
    pub opacity: f64,
    pub color: &'a str,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct OverlayImage<'a> {
    pub source: &'a str,
    pub w: f64,
    pub x: f64,
    pub y: f64,
    pub opacity: f64,
}

pub(crate) fn push_text_overlay(
    filters: &mut Vec<String>,
    cur: &mut String,
    label: usize,
    op: &OverlayText<'_>,
    enable: &str,
) {
    let out = format!("[t{label}]");
    filters.push(format!(
        "{cur}drawtext=text='{}':expansion=none:fontcolor={}:fontsize=h*{:.4}:x=w*{:.4}:y=h*{:.4}:alpha={:.4}:enable='{enable}'{out}",
        esc_drawtext(op.text),
        op.color.replace('#', "0x"),
        op.size,
        op.x,
        op.y,
        op.opacity,
    ));
    *cur = out;
}

pub(crate) fn push_image_overlay(
    filters: &mut Vec<String>,
    cur: &mut String,
    label: usize,
    op: &OverlayImage<'_>,
    enable: &str,
) {
    filters.push(format!(
        "{source}{cur}scale=w=rw*{w:.4}:h=ow/a[oi{label}]",
        source = op.source,
        w = op.w,
    ));
    let out = format!("[o{label}]");
    push_overlay(
        filters,
        cur,
        &format!("[oi{label}]"),
        &format!(
            "x=main_w*{x:.4}:y=main_h*{y:.4}:alpha={opacity:.4}:enable='{enable}'",
            x = op.x,
            y = op.y,
            opacity = op.opacity,
        ),
        &out,
    );
    *cur = out;
}

pub(crate) fn push_watermark_overlay(
    filters: &mut Vec<String>,
    cur: &mut String,
    input: usize,
    wm: &WatermarkJob,
    out: &str,
) {
    filters.push(format!(
        "[{input}:v]scale={}:-1,format=rgba,colorchannelmixer=aa={}[wmin]",
        wm.w, wm.opacity
    ));
    push_overlay(filters, cur, "[wmin]", &format!("{}:{}", wm.x, wm.y), out);
    *cur = out.to_string();
}
pub(crate) fn push_audio_clip(
    filters: &mut Vec<String>,
    input: usize,
    start: f64,
    end: f64,
    delay: f64,
    volume: f64,
    out: &str,
) {
    filters.push(format!(
        "[{input}:a]atrim={start:.3}:{end:.3},asetpts=PTS-STARTPTS,volume={volume:.3},adelay={ms:.0}:all=1{out}",
        ms = delay * 1000.0,
    ));
}
pub(crate) fn push_amix(filters: &mut Vec<String>, labels: &[String], out: &str) {
    let count = labels.len();
    filters.push(format!(
        "{}amix=inputs={count}:duration=first:normalize=0{out}",
        labels.concat()
    ));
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
                let source = format!("[{idx}:v]");
                push_image_overlay(
                    filters,
                    cur,
                    n,
                    &OverlayImage {
                        source: &source,
                        w: item.w,
                        x: item.x,
                        y: item.y,
                        opacity: item.opacity,
                    },
                    &enable,
                );
            }
            st_core::ItemKind::Text => {
                push_text_overlay(
                    filters,
                    cur,
                    n,
                    &OverlayText {
                        text: &item.text,
                        x: item.x,
                        y: item.y,
                        size: item.size,
                        opacity: item.opacity,
                        color: &item.color,
                    },
                    &enable,
                );
            }
            st_core::ItemKind::Audio => {}
        }
    }
}
pub(crate) fn push_overlay(filters: &mut Vec<String>, cur: &str, src: &str, pos: &str, out: &str) {
    filters.push(format!("{cur}{src}overlay={pos}{out}"));
}
pub(crate) fn codec_args(codec: Codec, container: Container, bitrate_kbps: u32) -> Vec<String> {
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
                push_overlay(&mut filters, &cur, &src, &format!("{ox}:{oy}"), &out);
                cur = out;
            }
            if let Some(wm) = &job.watermark {
                let input = 1 + job.audio_layers.len() + job.video_layers.len();
                push_watermark_overlay(&mut filters, &mut cur, input, wm, "[vwm]");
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
                push_audio_clip(
                    &mut filters,
                    *idx,
                    *src_off,
                    src_off + len,
                    *delay,
                    f64::from(*vol),
                    &format!("[sfx{n}]"),
                );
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
                push_amix(&mut filters, &labels, "[a]");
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
