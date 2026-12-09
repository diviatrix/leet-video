pub mod catalog;
mod wav;

use st_core::TranscriptSegment;
use std::path::Path;

#[derive(Debug, thiserror::Error)]
pub enum SttError {
    #[error("stt io: {0}")]
    Io(#[from] std::io::Error),
    #[error("stt wav: {0}")]
    Wav(String),
    #[error("stt model: {0}")]
    Model(String),
    #[error("stt engine: {0}")]
    Engine(String),
}

pub fn transcribe(
    model_path: &Path,
    wav: &Path,
    threads: i32,
    language: &str,
) -> Result<Vec<TranscriptSegment>, SttError> {
    let samples = wav::pcm16_mono_16k(wav)?;
    let path = model_path
        .to_str()
        .ok_or_else(|| SttError::Model("non-utf8 model path".into()))?;
    let ctx = whisper_rs::WhisperContext::new_with_params(
        path,
        whisper_rs::WhisperContextParameters::default(),
    )
    .map_err(|e| SttError::Engine(e.to_string()))?;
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
        .full(params, &samples)
        .map_err(|e| SttError::Engine(e.to_string()))?;

    let mut segments = Vec::new();
    for i in 0..state.full_n_segments() {
        let Some(seg) = state.get_segment(i) else {
            continue;
        };
        let text = seg
            .to_str()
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

pub fn default_threads() -> i32 {
    std::thread::available_parallelism()
        .map(|n| n.get() as i32)
        .unwrap_or(4)
}
