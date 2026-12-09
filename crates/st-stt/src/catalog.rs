use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    Whisper,
    Parakeet,
    Paraformer,
    Qwen3,
}

impl Family {
    pub fn label(self) -> &'static str {
        match self {
            Family::Whisper => "Whisper",
            Family::Parakeet => "Parakeet",
            Family::Paraformer => "Paraformer",
            Family::Qwen3 => "Qwen3",
        }
    }
}

pub struct SttFile {
    pub name: &'static str,
    pub size_mb: u32,
    pub url: &'static str,
}

pub struct SttModel {
    pub id: &'static str,
    pub name: &'static str,
    pub family: Family,
    pub files: &'static [SttFile],
}

impl SttModel {
    pub fn total_size_mb(&self) -> u32 {
        self.files.iter().map(|f| f.size_mb).sum()
    }
}

pub const MODELS: &[SttModel] = &[
    SttModel {
        id: "tiny",
        name: "Whisper tiny (multilingual)",
        family: Family::Whisper,
        files: &[SttFile {
            name: "ggml-tiny.bin",
            size_mb: 75,
            url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-tiny.bin",
        }],
    },
    SttModel {
        id: "tiny.en",
        name: "Whisper tiny (English)",
        family: Family::Whisper,
        files: &[SttFile {
            name: "ggml-tiny.en.bin",
            size_mb: 75,
            url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-tiny.en.bin",
        }],
    },
    SttModel {
        id: "base",
        name: "Whisper base (multilingual)",
        family: Family::Whisper,
        files: &[SttFile {
            name: "ggml-base.bin",
            size_mb: 142,
            url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base.bin",
        }],
    },
    SttModel {
        id: "base.en",
        name: "Whisper base (English)",
        family: Family::Whisper,
        files: &[SttFile {
            name: "ggml-base.en.bin",
            size_mb: 142,
            url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base.en.bin",
        }],
    },
    SttModel {
        id: "small",
        name: "Whisper small (multilingual)",
        family: Family::Whisper,
        files: &[SttFile {
            name: "ggml-small.bin",
            size_mb: 466,
            url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small.bin",
        }],
    },
    SttModel {
        id: "small.en",
        name: "Whisper small (English)",
        family: Family::Whisper,
        files: &[SttFile {
            name: "ggml-small.en.bin",
            size_mb: 466,
            url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small.en.bin",
        }],
    },
    SttModel {
        id: "medium",
        name: "Whisper medium (multilingual)",
        family: Family::Whisper,
        files: &[SttFile {
            name: "ggml-medium.bin",
            size_mb: 1530,
            url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-medium.bin",
        }],
    },
    SttModel {
        id: "medium.en",
        name: "Whisper medium (English)",
        family: Family::Whisper,
        files: &[SttFile {
            name: "ggml-medium.en.bin",
            size_mb: 1530,
            url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-medium.en.bin",
        }],
    },
    SttModel {
        id: "large-v3-turbo",
        name: "Whisper large-v3-turbo (multilingual)",
        family: Family::Whisper,
        files: &[SttFile {
            name: "ggml-large-v3-turbo.bin",
            size_mb: 1549,
            url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-large-v3-turbo.bin",
        }],
    },
    SttModel {
        id: "large-v3",
        name: "Whisper large-v3 (multilingual)",
        family: Family::Whisper,
        files: &[SttFile {
            name: "ggml-large-v3.bin",
            size_mb: 2952,
            url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-large-v3.bin",
        }],
    },
    SttModel {
        id: "parakeet-tdt-0.6b",
        name: "Parakeet TDT 0.6B (English)",
        family: Family::Parakeet,
        files: &[
            SttFile {
                name: "encoder.int8.onnx",
                size_mb: 652,
                url: "https://huggingface.co/csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8/resolve/main/encoder.int8.onnx",
            },
            SttFile {
                name: "decoder.int8.onnx",
                size_mb: 12,
                url: "https://huggingface.co/csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8/resolve/main/decoder.int8.onnx",
            },
            SttFile {
                name: "joiner.int8.onnx",
                size_mb: 6,
                url: "https://huggingface.co/csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8/resolve/main/joiner.int8.onnx",
            },
            SttFile {
                name: "tokens.txt",
                size_mb: 1,
                url: "https://huggingface.co/csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8/resolve/main/tokens.txt",
            },
        ],
    },
    SttModel {
        id: "paraformer-bilingual",
        name: "Paraformer bilingual (Chinese/English)",
        family: Family::Paraformer,
        files: &[
            SttFile {
                name: "model.int8.onnx",
                size_mb: 223,
                url: "https://huggingface.co/csukuangfj/sherpa-onnx-paraformer-bilingual-zh-en/resolve/main/model.int8.onnx",
            },
            SttFile {
                name: "tokens.txt",
                size_mb: 1,
                url: "https://huggingface.co/csukuangfj/sherpa-onnx-paraformer-bilingual-zh-en/resolve/main/tokens.txt",
            },
        ],
    },
    SttModel {
        id: "qwen3-asr-0.6b",
        name: "Qwen3-ASR 0.6B (multilingual)",
        family: Family::Qwen3,
        files: &[
            SttFile {
                name: "conv_frontend.onnx",
                size_mb: 44,
                url: concat!(
                    "https://huggingface.co/csukuangfj2/sherpa-onnx-qwen3-asr-0.6B-int8-2026-03-25/",
                    "resolve/main/conv_frontend.onnx"
                ),
            },
            SttFile {
                name: "encoder.int8.onnx",
                size_mb: 182,
                url: concat!(
                    "https://huggingface.co/csukuangfj2/sherpa-onnx-qwen3-asr-0.6B-int8-2026-03-25/",
                    "resolve/main/encoder.int8.onnx"
                ),
            },
            SttFile {
                name: "decoder.int8.onnx",
                size_mb: 756,
                url: concat!(
                    "https://huggingface.co/csukuangfj2/sherpa-onnx-qwen3-asr-0.6B-int8-2026-03-25/",
                    "resolve/main/decoder.int8.onnx"
                ),
            },
            SttFile {
                name: "tokenizer/merges.txt",
                size_mb: 2,
                url: concat!(
                    "https://huggingface.co/csukuangfj2/sherpa-onnx-qwen3-asr-0.6B-int8-2026-03-25/",
                    "resolve/main/tokenizer/merges.txt"
                ),
            },
            SttFile {
                name: "tokenizer/tokenizer_config.json",
                size_mb: 1,
                url: concat!(
                    "https://huggingface.co/csukuangfj2/sherpa-onnx-qwen3-asr-0.6B-int8-2026-03-25/",
                    "resolve/main/tokenizer/tokenizer_config.json"
                ),
            },
            SttFile {
                name: "tokenizer/vocab.json",
                size_mb: 3,
                url: concat!(
                    "https://huggingface.co/csukuangfj2/sherpa-onnx-qwen3-asr-0.6B-int8-2026-03-25/",
                    "resolve/main/tokenizer/vocab.json"
                ),
            },
        ],
    },
];

pub fn model_by_id(id: &str) -> Option<&'static SttModel> {
    MODELS.iter().find(|m| m.id == id)
}

pub fn file_path(dir: &Path, model: &SttModel, file: &SttFile) -> PathBuf {
    if model.family == Family::Whisper {
        dir.join(file.name)
    } else {
        dir.join(model.id).join(file.name)
    }
}

pub fn is_installed(dir: &Path, model: &SttModel) -> bool {
    model
        .files
        .iter()
        .all(|f| file_path(dir, model, f).is_file())
}

pub fn remove(dir: &Path, model: &SttModel) -> std::io::Result<()> {
    if model.family == Family::Whisper {
        for f in model.files {
            let p = file_path(dir, model, f);
            if p.is_file() {
                std::fs::remove_file(p)?;
            }
        }
    } else {
        let d = dir.join(model.id);
        if d.is_dir() {
            std::fs::remove_dir_all(d)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_integrity() {
        assert!(MODELS.len() >= 10);
        for (i, m) in MODELS.iter().enumerate() {
            assert!(model_by_id(m.id).is_some(), "id lookup: {}", m.id);
            assert!(!m.files.is_empty(), "{}", m.id);
            assert!(m.total_size_mb() > 0);
            assert!(!m.family.label().is_empty());
            for f in m.files {
                assert!(f.url.starts_with("https://"), "{}", f.url);
                assert!(f.url.ends_with(f.name), "{}", f.url);
            }
            assert!(MODELS.iter().skip(i + 1).all(|o| o.id != m.id));
        }
    }

    #[test]
    fn file_path_rules() {
        let whisper = model_by_id("tiny").unwrap();
        assert_eq!(
            file_path(Path::new("/m"), whisper, &whisper.files[0]),
            PathBuf::from("/m/ggml-tiny.bin")
        );
        let qwen = model_by_id("qwen3-asr-0.6b").unwrap();
        assert_eq!(
            file_path(Path::new("/m"), qwen, &qwen.files[0]),
            PathBuf::from("/m/qwen3-asr-0.6b/conv_frontend.onnx")
        );
        assert_eq!(
            file_path(Path::new("/m"), qwen, &qwen.files[3]),
            PathBuf::from("/m/qwen3-asr-0.6b/tokenizer/merges.txt")
        );
    }

    #[test]
    fn install_state_needs_all_files() {
        let model = model_by_id("paraformer-bilingual").unwrap();
        let dir = std::env::temp_dir().join("st-catalog-test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join(model.id)).unwrap();
        assert!(!is_installed(&dir, model));
        for f in model.files {
            std::fs::write(file_path(&dir, model, f), b"x").unwrap();
        }
        assert!(is_installed(&dir, model));
        remove(&dir, model).unwrap();
        assert!(!is_installed(&dir, model));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
