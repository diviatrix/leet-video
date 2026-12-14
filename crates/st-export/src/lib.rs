use st_core::{Clip, Container, Crop, ExportConfig, TranscriptSegment};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use thiserror::Error;
use tokio::process::Command;
pub(crate) fn tool_command(program: impl AsRef<std::ffi::OsStr>) -> Command {
    Command::from(st_core::process::tool_command(program))
}
mod ass;
mod filters;
mod probe;
mod render;
mod sequence;
pub use ass::{ass_filter, build_ass};
pub use filters::{
    audio_volume_expr, build_ffmpeg_args, duck_windows, esc_drawtext, push_overlay_items,
    target_bitrate_kbps,
};
pub use probe::{
    probe_duration, probe_duration_secs, probe_has_audio, probe_video_bitrate_kbps,
    probe_video_size,
};
pub use render::{render_queue, render_sequence, RenderProgress, RenderReport};
pub use sequence::{
    build_sequence_args, SequenceAudio, SequenceInput, SequenceJob, SequenceLayer,
    SequenceLayerKind,
};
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
    #[error("the timeline is empty: nothing to render")]
    EmptySequence,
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
#[cfg(test)]
mod tests {
    use super::*;
    use crate::filters::{FALLBACK_BITRATE_KBPS, MIN_BITRATE_KBPS};
    use st_core::{
        subtitle_lines, Codec, Crop, ExportConfig, SubtitleConfig, SubtitlePosition,
        TranscriptSegment,
    };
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
        let ass = build_ass(
            &subtitle_lines(&segs, 120.0, 127.5),
            &SubtitleConfig::default(),
        );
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
        let ass = build_ass(&subtitle_lines(&segs, 0.0, 2.0), &style);
        assert!(ass.contains("Style: Default,Arial,72,&H00FFFFFF"));
        assert!(ass.contains(",8,20,20,22,1"));
        assert!(ass.contains(r"\{tag\} a\\b\Nnext"));
        let bottom = build_ass(&subtitle_lines(&segs, 0.0, 2.0), &SubtitleConfig::default());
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
        assert!(s.contains("[1:v][0:v]scale=w=rw*0.3000:h=ow/a[oi0]"));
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
