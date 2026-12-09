pub struct SttModel {
    pub id: &'static str,
    pub name: &'static str,
    pub filename: &'static str,
    pub size_mb: u32,
    pub url: &'static str,
}

pub const MODELS: &[SttModel] = &[
    SttModel {
        id: "tiny",
        name: "Whisper tiny (multilingual)",
        filename: "ggml-tiny.bin",
        size_mb: 75,
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-tiny.bin",
    },
    SttModel {
        id: "tiny.en",
        name: "Whisper tiny (English)",
        filename: "ggml-tiny.en.bin",
        size_mb: 75,
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-tiny.en.bin",
    },
    SttModel {
        id: "base",
        name: "Whisper base (multilingual)",
        filename: "ggml-base.bin",
        size_mb: 142,
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base.bin",
    },
    SttModel {
        id: "base.en",
        name: "Whisper base (English)",
        filename: "ggml-base.en.bin",
        size_mb: 142,
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base.en.bin",
    },
    SttModel {
        id: "small",
        name: "Whisper small (multilingual)",
        filename: "ggml-small.bin",
        size_mb: 466,
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small.bin",
    },
    SttModel {
        id: "small.en",
        name: "Whisper small (English)",
        filename: "ggml-small.en.bin",
        size_mb: 466,
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small.en.bin",
    },
    SttModel {
        id: "medium",
        name: "Whisper medium (multilingual)",
        filename: "ggml-medium.bin",
        size_mb: 1530,
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-medium.bin",
    },
    SttModel {
        id: "medium.en",
        name: "Whisper medium (English)",
        filename: "ggml-medium.en.bin",
        size_mb: 1530,
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-medium.en.bin",
    },
    SttModel {
        id: "large-v3-turbo",
        name: "Whisper large-v3-turbo (multilingual)",
        filename: "ggml-large-v3-turbo.bin",
        size_mb: 1549,
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-large-v3-turbo.bin",
    },
    SttModel {
        id: "large-v3",
        name: "Whisper large-v3 (multilingual)",
        filename: "ggml-large-v3.bin",
        size_mb: 2952,
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-large-v3.bin",
    },
];

pub fn model_by_id(id: &str) -> Option<&'static SttModel> {
    MODELS.iter().find(|m| m.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_integrity() {
        assert!(MODELS.len() >= 4);
        for (i, m) in MODELS.iter().enumerate() {
            assert!(model_by_id(m.id).is_some(), "id lookup: {}", m.id);
            assert!(m.url.starts_with("https://"), "{}", m.url);
            assert!(m.url.ends_with(m.filename), "{}", m.url);
            assert!(m.size_mb > 0);
            assert!(MODELS.iter().skip(i + 1).all(|o| o.id != m.id));
            assert!(MODELS.iter().skip(i + 1).all(|o| o.filename != m.filename));
        }
    }
}
