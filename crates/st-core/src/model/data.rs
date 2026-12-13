use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::highlights::HighlightsFile;
use super::project::ImportKind;
use super::timeline::{Timeline, TranscriptFile, PROJECT_SCHEMA_VERSION, TRANSCRIPT_VERSION};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum DataFile {
    Tracking(Timeline),
    Transcript(TranscriptFile),
    Highlights(HighlightsFile),
}

#[derive(Debug, Error)]
pub enum DataError {
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("import kind {0:?} has no defined data file format")]
    MediaData(ImportKind),
    #[error("data kind mismatch: expected {expected:?}, file contains {found:?}")]
    KindMismatch {
        expected: ImportKind,
        found: ImportKind,
    },
    #[error("unsupported data version {found}, expected {expected}")]
    Version { expected: u32, found: u32 },
    #[error("segment [{start}, {end}]: end must be greater than start")]
    InvalidTimeRange { start: f64, end: f64 },
    #[error("segment text must be trimmed and non-empty")]
    EmptyText,
    #[error("highlight score {0} outside 0..=1")]
    Score(f32),
}

impl DataFile {
    pub fn from_json(kind: ImportKind, json: &str) -> Result<Self, DataError> {
        if kind.is_media() {
            return Err(DataError::MediaData(kind));
        }
        let file: Self = serde_json::from_str(json)?;
        if file.kind() != kind {
            return Err(DataError::KindMismatch {
                expected: kind,
                found: file.kind(),
            });
        }
        file.validate()?;
        Ok(file)
    }

    pub fn kind(&self) -> ImportKind {
        match self {
            Self::Tracking(_) => ImportKind::Tracking,
            Self::Transcript(_) => ImportKind::Transcript,
            Self::Highlights(_) => ImportKind::Highlights,
        }
    }

    pub fn validate(&self) -> Result<(), DataError> {
        match self {
            Self::Tracking(file) => {
                if file.version != PROJECT_SCHEMA_VERSION {
                    return Err(DataError::Version {
                        expected: PROJECT_SCHEMA_VERSION,
                        found: file.version,
                    });
                }
            }
            Self::Transcript(file) => {
                if file.version != TRANSCRIPT_VERSION {
                    return Err(DataError::Version {
                        expected: TRANSCRIPT_VERSION,
                        found: file.version,
                    });
                }
                for segment in &file.segments {
                    if segment.end <= segment.start {
                        return Err(DataError::InvalidTimeRange {
                            start: segment.start,
                            end: segment.end,
                        });
                    }
                    if segment.text.trim().is_empty() {
                        return Err(DataError::EmptyText);
                    }
                }
            }
            Self::Highlights(file) => {
                if file.version != PROJECT_SCHEMA_VERSION {
                    return Err(DataError::Version {
                        expected: PROJECT_SCHEMA_VERSION,
                        found: file.version,
                    });
                }
                for item in &file.items {
                    if item.end <= item.start {
                        return Err(DataError::InvalidTimeRange {
                            start: item.start,
                            end: item.end,
                        });
                    }
                    if !(0.0..=1.0).contains(&item.score) {
                        return Err(DataError::Score(item.score));
                    }
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TRACKING_JSON: &str = r#"{
      "version": 2,
      "created": "2025-06-11T20:30:00Z",
      "source": {
        "kind": "recording",
        "video_file": "2025-06-11_20-30-00.mkv",
        "stream_started_at": "2025-06-11T19:58:12Z",
        "recording_started_at": "2025-06-11T20:30:00Z"
      },
      "markers": [
        {
          "id": "0b6f8f2e-6c3a-4a2b-9d0e-1f2a3b4c5d6e",
          "t": 123.456,
          "flag": "kill",
          "note": "",
          "updated": "2025-06-11T20:32:05Z"
        }
      ],
      "apm": [
        { "t": 123.0, "n": 4 },
        { "t": 124.0, "n": 11 }
      ],
      "mic": [
        { "t": 123.0, "l": 0.21 },
        { "t": 124.0, "l": 0.64 }
      ]
    }"#;

    const TRANSCRIPT_JSON: &str = r#"{
      "version": 2,
      "lang": "en",
      "transcribed_secs": 1200.0,
      "finished": false,
      "segments": [
        { "start": 12.34, "end": 15.67, "text": "ready up boys" },
        { "start": 16.02, "end": 18.9, "text": "one hp one hp" }
      ]
    }"#;

    const HIGHLIGHTS_JSON: &str = r#"{
      "version": 2,
      "generated_at": "2026-08-18T12:00:00Z",
      "ai_used": true,
      "items": [
        {
          "start": 12.5,
          "end": 36.5,
          "score": 0.82,
          "reason": "fast camera motion, dark scene",
          "sources": ["dynamics", "apm", "ai"]
        }
      ]
    }"#;

    fn roundtrip(file: &DataFile, kind: ImportKind) {
        let json = serde_json::to_string(file).unwrap();
        let back = DataFile::from_json(kind, &json).unwrap();
        assert_eq!(&back, file);
        assert_eq!(back.kind(), kind);
    }

    #[test]
    fn tracking_payload_roundtrip() {
        let file = DataFile::from_json(ImportKind::Tracking, TRACKING_JSON).unwrap();
        assert_eq!(file.kind(), ImportKind::Tracking);
        roundtrip(&file, ImportKind::Tracking);
    }

    #[test]
    fn transcript_payload_roundtrip() {
        let file = DataFile::from_json(ImportKind::Transcript, TRANSCRIPT_JSON).unwrap();
        assert_eq!(file.kind(), ImportKind::Transcript);
        roundtrip(&file, ImportKind::Transcript);
    }

    #[test]
    fn highlights_payload_roundtrip() {
        let file = DataFile::from_json(ImportKind::Highlights, HIGHLIGHTS_JSON).unwrap();
        assert_eq!(file.kind(), ImportKind::Highlights);
        roundtrip(&file, ImportKind::Highlights);
    }

    #[test]
    fn schema_json_matches_payload_types() {
        let tracking: Timeline = serde_json::from_str(TRACKING_JSON).unwrap();
        assert_eq!(tracking.markers.len(), 1);
        assert_eq!(tracking.apm.len(), 2);
        assert_eq!(tracking.mic.len(), 2);
        let transcript: TranscriptFile = serde_json::from_str(TRANSCRIPT_JSON).unwrap();
        assert_eq!(transcript.segments.len(), 2);
        let highlights: HighlightsFile = serde_json::from_str(HIGHLIGHTS_JSON).unwrap();
        assert_eq!(highlights.items.len(), 1);
    }

    #[test]
    fn kind_mismatch_rejected() {
        let err = DataFile::from_json(ImportKind::Tracking, TRANSCRIPT_JSON).unwrap_err();
        assert!(matches!(
            err,
            DataError::KindMismatch {
                expected: ImportKind::Tracking,
                found: ImportKind::Transcript,
            }
        ));
        let err = DataFile::from_json(ImportKind::Highlights, TRACKING_JSON).unwrap_err();
        assert!(matches!(
            err,
            DataError::KindMismatch {
                expected: ImportKind::Highlights,
                found: ImportKind::Tracking,
            }
        ));
    }

    #[test]
    fn media_kind_rejected() {
        for kind in [ImportKind::Video, ImportKind::Audio, ImportKind::Image] {
            assert!(matches!(
                DataFile::from_json(kind, TRACKING_JSON),
                Err(DataError::MediaData(k)) if k == kind
            ));
        }
    }

    #[test]
    fn wrong_version_rejected() {
        let json = TRACKING_JSON.replace("\"version\": 2", "\"version\": 1");
        assert!(matches!(
            DataFile::from_json(ImportKind::Tracking, &json),
            Err(DataError::Version {
                expected: 2,
                found: 1
            })
        ));
    }

    #[test]
    fn malformed_json_rejected() {
        assert!(matches!(
            DataFile::from_json(ImportKind::Transcript, "not json"),
            Err(DataError::Json(_))
        ));
    }

    #[test]
    fn invalid_segment_time_rejected() {
        let json = TRANSCRIPT_JSON.replace(
            "{ \"start\": 16.02, \"end\": 18.9, \"text\": \"one hp one hp\" }",
            "{ \"start\": 18.9, \"end\": 18.9, \"text\": \"one hp one hp\" }",
        );
        assert!(matches!(
            DataFile::from_json(ImportKind::Transcript, &json),
            Err(DataError::InvalidTimeRange { start, end })
                if start == 18.9 && end == 18.9
        ));
    }

    #[test]
    fn empty_segment_text_rejected() {
        let json = TRANSCRIPT_JSON.replace("ready up boys", "   ");
        assert!(matches!(
            DataFile::from_json(ImportKind::Transcript, &json),
            Err(DataError::EmptyText)
        ));
    }

    #[test]
    fn invalid_highlight_rejected() {
        let json = HIGHLIGHTS_JSON.replace("\"score\": 0.82", "\"score\": 1.5");
        assert!(matches!(
            DataFile::from_json(ImportKind::Highlights, &json),
            Err(DataError::Score(s)) if s == 1.5
        ));
        let json = HIGHLIGHTS_JSON.replace("\"end\": 36.5", "\"end\": 12.5");
        assert!(matches!(
            DataFile::from_json(ImportKind::Highlights, &json),
            Err(DataError::InvalidTimeRange { start, end })
                if start == 12.5 && end == 12.5
        ));
    }
}
