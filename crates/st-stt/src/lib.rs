pub mod catalog;
mod engine;
pub mod phrases;
pub mod wav;

pub use engine::Transcriber;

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_threads_leave_headroom() {
        assert!(default_threads() >= 2);
        assert!(default_threads() <= 16);
    }
}
