pub mod catalog;
mod engine;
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
    model: &catalog::SttModel,
    models_dir: &Path,
    wav: &Path,
    threads: i32,
    language: &str,
) -> Result<Vec<TranscriptSegment>, SttError> {
    engine::transcribe(model, models_dir, wav, threads, language)
}

pub fn default_threads() -> i32 {
    std::thread::available_parallelism()
        .map(|n| (n.get() as i32 - 2).clamp(2, 16))
        .unwrap_or(4)
}

pub fn chunk_secs(model: &catalog::SttModel) -> f64 {
    match model.family {
        catalog::Family::Whisper => 600.0,
        _ => 30.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chunk_secs_is_family_aware() {
        let whisper = catalog::model_by_id("medium").unwrap();
        assert_eq!(chunk_secs(whisper), 600.0);
        let qwen3 = catalog::model_by_id("qwen3-asr-0.6b").unwrap();
        assert_eq!(chunk_secs(qwen3), 30.0);
    }
}
