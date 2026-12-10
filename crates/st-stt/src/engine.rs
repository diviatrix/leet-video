use crate::catalog::{Family, SttModel};
use crate::{wav, SttError};
use st_core::TranscriptSegment;
use std::path::Path;

pub enum Transcriber {
    Whisper(whisper_rs::WhisperContext, i32),
    #[cfg(feature = "sherpa")]
    Sherpa(sherpa_onnx::OfflineRecognizer),
}

impl Transcriber {
    pub fn load(model: &SttModel, models_dir: &Path, threads: i32) -> Result<Self, SttError> {
        match model.family {
            Family::Whisper => Ok(Self::Whisper(
                whisper_ctx(model, models_dir)?,
                threads.max(1),
            )),
            #[cfg(feature = "sherpa")]
            Family::Parakeet | Family::Paraformer | Family::Qwen3 => {
                Ok(Self::Sherpa(sherpa_recognizer(model, models_dir, threads)?))
            }
            #[cfg(not(feature = "sherpa"))]
            Family::Parakeet | Family::Paraformer | Family::Qwen3 => {
                Err(SttError::Model("built without sherpa support".into()))
            }
        }
    }

    pub fn transcribe(
        &self,
        samples: &[f32],
        language: &str,
    ) -> Result<Vec<TranscriptSegment>, SttError> {
        match self {
            Self::Whisper(ctx, threads) => whisper_run(ctx, *threads, samples, language),
            #[cfg(feature = "sherpa")]
            Self::Sherpa(recognizer) => sherpa_run(recognizer, samples),
        }
    }
}

pub fn transcribe(
    model: &SttModel,
    models_dir: &Path,
    wav_path: &Path,
    threads: i32,
    language: &str,
) -> Result<Vec<TranscriptSegment>, SttError> {
    let samples = wav::pcm16_mono_16k(wav_path)?;
    Transcriber::load(model, models_dir, threads)?.transcribe(&samples, language)
}

fn whisper_ctx(
    model: &SttModel,
    models_dir: &Path,
) -> Result<whisper_rs::WhisperContext, SttError> {
    let model_path = crate::catalog::file_path(models_dir, model, &model.files[0]);
    let path = model_path
        .to_str()
        .ok_or_else(|| SttError::Model("non-utf8 model path".into()))?;
    whisper_rs::WhisperContext::new_with_params(
        path,
        whisper_rs::WhisperContextParameters::default(),
    )
    .map_err(|e| SttError::Engine(e.to_string()))
}

fn whisper_run(
    ctx: &whisper_rs::WhisperContext,
    threads: i32,
    samples: &[f32],
    language: &str,
) -> Result<Vec<TranscriptSegment>, SttError> {
    let mut state = ctx
        .create_state()
        .map_err(|e| SttError::Engine(e.to_string()))?;
    let mut params =
        whisper_rs::FullParams::new(whisper_rs::SamplingStrategy::Greedy { best_of: 1 });
    params.set_n_threads(threads.max(1));
    params.set_language(Some(if language.trim().is_empty() {
        "auto"
    } else {
        language.trim()
    }));
    params.set_print_special(false);
    params.set_print_progress(false);
    params.set_print_realtime(false);
    params.set_print_timestamps(false);
    state
        .full(params, samples)
        .map_err(|e| SttError::Engine(e.to_string()))?;

    let mut segments = Vec::new();
    for i in 0..state.full_n_segments() {
        let Some(seg) = state.get_segment(i) else {
            continue;
        };
        let text = seg
            .to_str_lossy()
            .map_err(|e| SttError::Engine(e.to_string()))?
            .trim()
            .to_string();
        if text.is_empty() {
            continue;
        }
        segments.push(TranscriptSegment {
            start: seg.start_timestamp().max(0) as f64 / 100.0,
            end: seg.end_timestamp().max(0) as f64 / 100.0,
            text,
        });
    }
    Ok(segments)
}

#[cfg(feature = "sherpa")]
fn sherpa_recognizer(
    model: &SttModel,
    models_dir: &Path,
    threads: i32,
) -> Result<sherpa_onnx::OfflineRecognizer, SttError> {
    use sherpa_onnx as so;
    let dir = models_dir.join(model.id);
    let s = |name: &str| dir.join(name).to_string_lossy().into_owned();
    let mut config = so::OfflineRecognizerConfig::default();
    match model.family {
        Family::Parakeet => {
            config.model_config.transducer = so::OfflineTransducerModelConfig {
                encoder: Some(s("encoder.int8.onnx")),
                decoder: Some(s("decoder.int8.onnx")),
                joiner: Some(s("joiner.int8.onnx")),
            };
            config.model_config.tokens = Some(s("tokens.txt"));
            config.model_config.model_type = Some("nemo_transducer".into());
        }
        Family::Paraformer => {
            config.model_config.paraformer = so::OfflineParaformerModelConfig {
                model: Some(s("model.int8.onnx")),
            };
            config.model_config.tokens = Some(s("tokens.txt"));
            config.model_config.model_type = Some("paraformer".into());
        }
        Family::Qwen3 => {
            config.model_config.qwen3_asr = so::OfflineQwen3ASRModelConfig {
                conv_frontend: Some(s("conv_frontend.onnx")),
                encoder: Some(s("encoder.int8.onnx")),
                decoder: Some(s("decoder.int8.onnx")),
                tokenizer: Some(s("tokenizer")),
                max_total_len: 4096,
                max_new_tokens: 2048,
                ..Default::default()
            };
            config.model_config.model_type = Some("qwen3_asr".into());
        }
        Family::Whisper => {}
    }
    config.model_config.num_threads = threads.max(1);
    so::OfflineRecognizer::create(&config)
        .ok_or_else(|| SttError::Engine("failed to create sherpa-onnx recognizer".into()))
}

#[cfg(feature = "sherpa")]
fn sherpa_run(
    recognizer: &sherpa_onnx::OfflineRecognizer,
    samples: &[f32],
) -> Result<Vec<TranscriptSegment>, SttError> {
    let stream = recognizer.create_stream();
    stream.accept_waveform(16_000, samples);
    recognizer.decode(&stream);
    let duration = samples.len() as f64 / 16_000.0;
    Ok(match stream.get_result() {
        Some(result) => segments_from_tokens(
            &result.tokens,
            result.timestamps.as_deref(),
            &result.text,
            duration,
        ),
        None => Vec::new(),
    })
}

fn push_segment(out: &mut Vec<TranscriptSegment>, start: f64, end: f64, text: &mut String) {
    let trimmed = text.trim().to_string();
    if !trimmed.is_empty() {
        out.push(TranscriptSegment {
            start,
            end: end.max(start),
            text: trimmed,
        });
    }
    text.clear();
}

pub(crate) fn segments_from_tokens(
    tokens: &[String],
    timestamps: Option<&[f32]>,
    fallback_text: &str,
    duration: f64,
) -> Vec<TranscriptSegment> {
    let Some(ts) = timestamps.filter(|t| t.len() == tokens.len() && !t.is_empty()) else {
        let text = fallback_text.trim();
        return if text.is_empty() {
            Vec::new()
        } else {
            vec![TranscriptSegment {
                start: 0.0,
                end: duration.max(0.0),
                text: text.to_string(),
            }]
        };
    };
    let mut out = Vec::new();
    let mut text = String::new();
    let mut start = ts[0] as f64;
    let mut last = ts[0] as f64;
    for (tok, t) in tokens.iter().zip(ts.iter()) {
        let t = *t as f64;
        if !text.is_empty() && t - last > 1.2 {
            push_segment(&mut out, start, last, &mut text);
        }
        if text.is_empty() {
            start = t;
        }
        text.push_str(tok);
        last = t;
        let sentence_end =
            tok.contains('.') || tok.contains('!') || tok.contains('?') || tok.contains('。');
        if sentence_end || text.len() > 200 {
            push_segment(&mut out, start, last, &mut text);
        }
    }
    push_segment(&mut out, start, last, &mut text);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn toks(items: &[(&str, f32)]) -> (Vec<String>, Vec<f32>) {
        (
            items.iter().map(|(s, _)| s.to_string()).collect(),
            items.iter().map(|(_, t)| *t).collect(),
        )
    }

    #[test]
    fn segments_split_on_punctuation_and_gaps() {
        let (tokens, ts) = toks(&[
            (" hello", 0.0),
            (" world.", 0.3),
            (" next", 2.0),
            (" phrase", 2.2),
        ]);
        let segs = segments_from_tokens(&tokens, Some(&ts), "", 10.0);
        assert_eq!(segs.len(), 2);
        assert_eq!(segs[0].text, "hello world.");
        assert_eq!(segs[0].start, 0.0);
        assert!((segs[0].end - 0.3).abs() < 1e-6);
        assert_eq!(segs[1].text, "next phrase");
        assert_eq!(segs[1].start, 2.0);
    }

    #[test]
    fn segments_split_on_length() {
        let word = "word ".repeat(100);
        let tokens: Vec<String> = (0..100).map(|i| format!("w{i} ")).collect();
        let ts: Vec<f32> = (0..100).map(|i| i as f32 * 0.2).collect();
        let segs = segments_from_tokens(&tokens, Some(&ts), "", 60.0);
        assert!(segs.len() > 1);
        assert!(segs.iter().all(|s| !s.text.is_empty()));
        assert!(word.len() > 200);
    }

    #[test]
    fn segments_fallback_without_timestamps() {
        let segs = segments_from_tokens(&[], None, " plain text ", 12.5);
        assert_eq!(segs.len(), 1);
        assert_eq!(segs[0].text, "plain text");
        assert_eq!(segs[0].end, 12.5);
        assert!(segments_from_tokens(&[], None, "  ", 1.0).is_empty());
    }
}
