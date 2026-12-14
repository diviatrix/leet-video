use crate::filters::{
    clamp_window, codec_args, push_amix, push_audio_clip, push_image_overlay, push_overlay,
    push_text_overlay, push_watermark_overlay, target_bitrate_kbps, OverlayImage, OverlayText,
};
use crate::{ExportError, Result, WatermarkJob};
use st_core::{Container, Crop, ExportConfig};
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct SequenceInput {
    pub path: PathBuf,
    pub seek: f64,
}

#[derive(Debug, Clone)]
pub enum SequenceLayerKind {
    Video {
        input: usize,
        duration: f64,
        crop: Option<Crop>,
        x: f64,
        y: f64,
    },
    Image {
        input: usize,
        crop: Option<Crop>,
        x: f64,
        y: f64,
        w: f64,
        opacity: f64,
    },
    Text {
        text: String,
        x: f64,
        y: f64,
        size: f64,
        opacity: f64,
        color: String,
    },
}

#[derive(Debug, Clone)]
pub struct SequenceLayer {
    pub kind: SequenceLayerKind,
    pub start: f64,
    pub end: f64,
}

#[derive(Debug, Clone)]
pub struct SequenceAudio {
    pub input: usize,
    pub start: f64,
    pub duration: f64,
    pub volume: f64,
}

#[derive(Debug, Clone)]
pub struct SequenceJob {
    pub output: PathBuf,
    pub width: u32,
    pub height: u32,
    pub rate: String,
    pub duration: f64,
    pub inputs: Vec<SequenceInput>,
    pub layers: Vec<SequenceLayer>,
    pub audios: Vec<SequenceAudio>,
    pub watermark: Option<WatermarkJob>,
    pub settings: ExportConfig,
}

impl SequenceJob {
    pub fn source(&self) -> Option<&std::path::Path> {
        self.inputs.first().map(|i| i.path.as_path())
    }
}

pub fn build_sequence_args(job: &SequenceJob, source_kbps: Option<u32>) -> Result<Vec<String>> {
    if !job.duration.is_finite()
        || job.duration <= 0.0
        || (job.layers.is_empty() && job.audios.is_empty())
    {
        return Err(ExportError::EmptySequence);
    }
    let duration = job.duration;
    let mut args: Vec<String> = vec![
        "-hide_banner".into(),
        "-loglevel".into(),
        "error".into(),
        "-y".into(),
    ];
    for input in &job.inputs {
        if input.seek > 0.0 {
            args.extend(["-ss".into(), format!("{:.3}", input.seek)]);
        }
        args.extend(["-i".into(), input.path.to_string_lossy().into_owned()]);
    }
    if let Some(wm) = &job.watermark {
        args.extend(["-i".into(), wm.image.to_string_lossy().into_owned()]);
    }
    let mut filters: Vec<String> = vec![format!(
        "color=c=black:s={}x{}:r={}:d={:.3}[base]",
        job.width, job.height, job.rate, duration
    )];
    let mut cur = String::from("[base]");
    let mut label = 0usize;
    for layer in &job.layers {
        let Some((s, e)) = clamp_window(layer.start, layer.end, duration) else {
            continue;
        };
        let enable = format!("between(t,{s:.3},{e:.3})");
        let n = label;
        label += 1;
        match &layer.kind {
            SequenceLayerKind::Text {
                text,
                x,
                y,
                size,
                opacity,
                color,
            } => {
                push_text_overlay(
                    &mut filters,
                    &mut cur,
                    n,
                    &OverlayText {
                        text,
                        x: *x,
                        y: *y,
                        size: *size,
                        opacity: *opacity,
                        color,
                    },
                    &enable,
                );
            }
            SequenceLayerKind::Image {
                input,
                crop,
                x,
                y,
                w,
                opacity,
            } => {
                let src = match crop {
                    Some(c) => {
                        filters.push(format!(
                            "[{input}:v]crop={}:{}:{}:{}[ic{n}]",
                            c.w, c.h, c.x, c.y
                        ));
                        format!("[ic{n}]")
                    }
                    None => format!("[{input}:v]"),
                };
                push_image_overlay(
                    &mut filters,
                    &mut cur,
                    n,
                    &OverlayImage {
                        source: &src,
                        w: *w,
                        x: *x,
                        y: *y,
                        opacity: *opacity,
                    },
                    &enable,
                );
            }
            SequenceLayerKind::Video {
                input,
                duration: src_dur,
                crop,
                x,
                y,
            } => {
                filters.push(format!(
                    "[{input}:v]trim=0:{src_dur:.3},setpts=PTS-STARTPTS+{s:.3}/TB[vc{n}]"
                ));
                let (src, pos) = match crop {
                    Some(c) => {
                        filters.push(format!(
                            "[vc{n}]crop={}:{}:{}:{}[vv{n}]",
                            c.w, c.h, c.x, c.y
                        ));
                        (
                            format!("[vv{n}]"),
                            format!("x=main_w*{x:.4}:y=main_h*{y:.4}:enable='{enable}'"),
                        )
                    }
                    None => {
                        filters.push(format!("[vc{n}]scale={}:{}[vf{n}]", job.width, job.height));
                        (format!("[vf{n}]"), format!("x=0:y=0:enable='{enable}'"))
                    }
                };
                push_overlay(&mut filters, &cur, &src, &pos, &format!("[o{n}]"));
                cur = format!("[o{n}]");
            }
        }
    }
    if let Some(wm) = &job.watermark {
        push_watermark_overlay(&mut filters, &mut cur, job.inputs.len(), wm, "[vwm]");
    }
    let mut audio_labels = Vec::new();
    for (m, audio) in job.audios.iter().enumerate() {
        let Some((s, _)) = clamp_window(audio.start, audio.start + audio.duration, duration) else {
            continue;
        };
        let out = format!("[a{m}]");
        push_audio_clip(
            &mut filters,
            audio.input,
            0.0,
            audio.duration,
            s,
            audio.volume,
            &out,
        );
        filters.push(format!("{out}apad=whole_dur={duration:.3}[ap{m}]"));
        audio_labels.push(format!("[ap{m}]"));
    }
    let audio_out = match audio_labels.len() {
        0 => None,
        1 => Some(audio_labels[0].clone()),
        _ => {
            push_amix(&mut filters, &audio_labels, "[aout]");
            Some("[aout]".to_string())
        }
    };
    args.extend(["-filter_complex".into(), filters.join(";")]);
    args.extend(["-map".into(), cur]);
    let has_audio = audio_out.is_some();
    if let Some(out) = audio_out {
        args.extend(["-map".into(), out]);
    }
    args.extend(codec_args(
        job.settings.codec,
        job.settings.container,
        target_bitrate_kbps(job.settings.quality, source_kbps),
    ));
    if has_audio {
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

#[cfg(test)]
mod tests {
    use super::*;
    use st_core::ExportConfig;

    fn input(path: &str, seek: f64) -> SequenceInput {
        SequenceInput {
            path: PathBuf::from(path),
            seek,
        }
    }

    fn video_layer(
        input: usize,
        duration: f64,
        start: f64,
        end: f64,
        crop: Option<Crop>,
        x: f64,
        y: f64,
    ) -> SequenceLayer {
        SequenceLayer {
            kind: SequenceLayerKind::Video {
                input,
                duration,
                crop,
                x,
                y,
            },
            start,
            end,
        }
    }

    fn job() -> SequenceJob {
        SequenceJob {
            output: PathBuf::from("/out/project.mp4"),
            width: 1920,
            height: 1080,
            rate: "30".into(),
            duration: 6.0,
            inputs: Vec::new(),
            layers: Vec::new(),
            audios: Vec::new(),
            watermark: None,
            settings: ExportConfig::default(),
        }
    }

    fn args_of(job: &SequenceJob) -> String {
        build_sequence_args(job, Some(8000)).unwrap().join(" ")
    }

    #[test]
    fn empty_sequence_is_rejected() {
        assert!(matches!(
            build_sequence_args(&job(), None),
            Err(ExportError::EmptySequence)
        ));
    }

    #[test]
    fn video_layer_is_trimmed_shifted_cropped_and_enabled() {
        let mut j = job();
        j.inputs.push(input("/m/stream.mkv", 50.0));
        j.layers.push(video_layer(
            0,
            2.0,
            4.0,
            6.0,
            Some(Crop {
                x: 100,
                y: 0,
                w: 720,
                h: 1280,
            }),
            0.1,
            0.2,
        ));
        let s = args_of(&j);
        assert!(s.contains("-ss 50.000 -i /m/stream.mkv"));
        assert!(s.contains("color=c=black:s=1920x1080:r=30:d=6.000[base]"));
        assert!(s.contains("[0:v]trim=0:2.000,setpts=PTS-STARTPTS+4.000/TB[vc0]"));
        assert!(s.contains("[vc0]crop=720:1280:100:0[vv0]"));
        assert!(s.contains(
            "[base][vv0]overlay=x=main_w*0.1000:y=main_h*0.2000:enable='between(t,4.000,6.000)'[o0]"
        ));
        assert!(s.contains("-map [o0]"));
    }

    #[test]
    fn full_frame_video_layer_scales_over_base() {
        let mut j = job();
        j.inputs.push(input("/m/stream.mkv", 0.0));
        j.layers.push(video_layer(0, 2.0, 0.0, 2.0, None, 0.0, 0.0));
        let s = args_of(&j);
        assert!(s.contains("[vc0]scale=1920:1080[vf0]"));
        assert!(s.contains("[base][vf0]overlay=x=0:y=0:enable='between(t,0.000,2.000)'[o0]"));
    }

    #[test]
    fn text_layer_burns_over_window_in_z_order() {
        let mut j = job();
        j.inputs.push(input("/m/stream.mkv", 0.0));
        j.layers.push(video_layer(0, 6.0, 0.0, 6.0, None, 0.0, 0.0));
        j.layers.push(SequenceLayer {
            kind: SequenceLayerKind::Text {
                text: "hello".into(),
                x: 0.05,
                y: 0.05,
                size: 0.08,
                opacity: 1.0,
                color: "#ffffff".into(),
            },
            start: 1.0,
            end: 2.0,
        });
        let s = args_of(&j);
        assert!(s.contains(
            "[o0]drawtext=text='hello':expansion=none:fontcolor=0xffffff:fontsize=h*0.0800:x=w*0.0500:y=h*0.0500:alpha=1.0000:enable='between(t,1.000,2.000)'[t1]"
        ));
        assert!(s.contains("-map [t1]"));
    }

    #[test]
    fn image_layer_with_crop_is_placed_at_xy() {
        let mut j = job();
        j.inputs.push(input("/m/logo.png", 0.0));
        j.layers.push(SequenceLayer {
            kind: SequenceLayerKind::Image {
                input: 0,
                crop: Some(Crop {
                    x: 100,
                    y: 0,
                    w: 720,
                    h: 1280,
                }),
                x: 0.1,
                y: 0.2,
                w: 0.3,
                opacity: 0.5,
            },
            start: 1.0,
            end: 3.0,
        });
        let s = args_of(&j);
        assert!(s.contains("[0:v]crop=720:1280:100:0[ic0]"));
        assert!(s.contains("[ic0][base]scale=w=rw*0.3000:h=ow/a[oi0]"));
        assert!(s.contains(
            "[base][oi0]overlay=x=main_w*0.1000:y=main_h*0.2000:alpha=0.5000:enable='between(t,1.000,3.000)'[o0]"
        ));
    }

    #[test]
    fn audio_mix_pads_delays_and_mixes_sources() {
        let mut j = job();
        j.inputs.push(input("/m/stream.mkv", 0.0));
        j.inputs.push(input("/m/music.mp3", 10.0));
        j.layers.push(video_layer(0, 6.0, 0.0, 6.0, None, 0.0, 0.0));
        j.audios.push(SequenceAudio {
            input: 0,
            start: 0.0,
            duration: 6.0,
            volume: 1.0,
        });
        j.audios.push(SequenceAudio {
            input: 1,
            start: 2.0,
            duration: 4.0,
            volume: 0.5,
        });
        let s = args_of(&j);
        assert!(s.contains("-ss 10.000 -i /m/music.mp3"));
        assert!(s.contains(
            "[0:a]atrim=0.000:6.000,asetpts=PTS-STARTPTS,volume=1.000,adelay=0:all=1[a0]"
        ));
        assert!(s.contains("[a0]apad=whole_dur=6.000[ap0]"));
        assert!(s.contains(
            "[1:a]atrim=0.000:4.000,asetpts=PTS-STARTPTS,volume=0.500,adelay=2000:all=1[a1]"
        ));
        assert!(s.contains("[a1]apad=whole_dur=6.000[ap1]"));
        assert!(s.contains("[ap0][ap1]amix=inputs=2:duration=first:normalize=0[aout]"));
        assert!(s.contains("-map [aout]"));
        assert!(s.contains("-c:a aac -b:a 192k"));
    }

    #[test]
    fn single_audio_source_maps_padded_chain() {
        let mut j = job();
        j.inputs.push(input("/m/stream.mkv", 0.0));
        j.layers.push(video_layer(0, 6.0, 0.0, 6.0, None, 0.0, 0.0));
        j.audios.push(SequenceAudio {
            input: 0,
            start: 0.0,
            duration: 6.0,
            volume: 1.0,
        });
        let s = args_of(&j);
        assert!(s.contains("-map [ap0]"));
        assert!(!s.contains("amix"));
    }

    #[test]
    fn silent_timeline_maps_video_only() {
        let mut j = job();
        j.inputs.push(input("/m/pic.png", 0.0));
        j.layers.push(SequenceLayer {
            kind: SequenceLayerKind::Image {
                input: 0,
                crop: None,
                x: 0.0,
                y: 0.0,
                w: 1.0,
                opacity: 1.0,
            },
            start: 0.0,
            end: 6.0,
        });
        let s = args_of(&j);
        assert!(!s.contains("-c:a"));
        assert!(!s.contains("amix"));
        assert!(s.contains("-map [o0]"));
    }

    #[test]
    fn watermark_is_overlaid_last() {
        let mut j = job();
        j.inputs.push(input("/m/stream.mkv", 0.0));
        j.layers.push(video_layer(0, 6.0, 0.0, 6.0, None, 0.0, 0.0));
        j.watermark = Some(WatermarkJob {
            image: PathBuf::from("/m/wm.png"),
            x: 10,
            y: 20,
            w: 300,
            opacity: 0.5,
        });
        let s = args_of(&j);
        assert!(s.contains("[1:v]scale=300:-1,format=rgba,colorchannelmixer=aa=0.5[wmin]"));
        assert!(s.contains("[o0][wmin]overlay=10:20[vwm]"));
        assert!(s.contains("-map [vwm]"));
    }
}
