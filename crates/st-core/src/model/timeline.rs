use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub const PROJECT_SCHEMA_VERSION: u32 = 2;

pub const PROJECT_MANIFEST_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SourceKind {
    Recording,
    Stream,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SourceInfo {
    pub kind: SourceKind,
    #[serde(default)]
    pub video_file: Option<String>,
    #[serde(default)]
    pub stream_started_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub recording_started_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Marker {
    pub id: Uuid,
    pub t: f64,
    pub flag: String,
    #[serde(default)]
    pub note: String,
    pub updated: DateTime<Utc>,
}

impl Marker {
    pub fn new(t: f64, flag: impl Into<String>) -> Self {
        Self {
            id: Uuid::new_v4(),
            t,
            flag: flag.into(),
            note: String::new(),
            updated: Utc::now(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ApmSample {
    pub t: f64,
    pub n: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MicSample {
    pub t: f64,
    pub l: f32,
}

pub const TRANSCRIPT_VERSION: u32 = 2;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TranscriptSegment {
    pub start: f64,
    pub end: f64,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TranscriptFile {
    pub version: u32,
    #[serde(default)]
    pub lang: String,
    #[serde(default)]
    pub transcribed_secs: f64,
    #[serde(default)]
    pub finished: bool,
    pub segments: Vec<TranscriptSegment>,
}

impl TranscriptFile {
    pub fn new(lang: String) -> Self {
        Self {
            version: TRANSCRIPT_VERSION,
            lang,
            transcribed_secs: 0.0,
            finished: false,
            segments: Vec::new(),
        }
    }

    pub fn push_chunk(&mut self, offset: f64, segments: Vec<TranscriptSegment>) {
        for s in segments {
            let text = s.text.trim().to_string();
            if text.is_empty() {
                continue;
            }
            let start = (s.start + offset).max(0.0);
            let end = (s.end + offset).max(start);
            self.segments.push(TranscriptSegment { start, end, text });
        }
    }

    pub fn finish(&mut self) {
        self.finished = true;
        self.segments.sort_by(|a, b| {
            a.start
                .partial_cmp(&b.start)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectManifest {
    pub version: u32,
    pub video_file: String,
}

impl ProjectManifest {
    pub fn new(video_file: impl Into<String>) -> Self {
        Self {
            version: PROJECT_MANIFEST_VERSION,
            video_file: video_file.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Timeline {
    pub version: u32,
    pub created: DateTime<Utc>,
    pub source: SourceInfo,
    pub markers: Vec<Marker>,
    #[serde(default)]
    pub apm: Vec<ApmSample>,
    #[serde(default)]
    pub mic: Vec<MicSample>,
}

impl Timeline {
    pub fn new(source: SourceInfo) -> Self {
        Self {
            version: PROJECT_SCHEMA_VERSION,
            created: Utc::now(),
            source,
            markers: Vec::new(),
            apm: Vec::new(),
            mic: Vec::new(),
        }
    }
    pub fn add_marker(&mut self, marker: Marker) {
        let pos = self
            .markers
            .iter()
            .position(|m| m.t > marker.t)
            .unwrap_or(self.markers.len());
        self.markers.insert(pos, marker);
    }
    pub fn upsert_marker(&mut self, marker: Marker) {
        self.markers.retain(|m| m.id != marker.id);
        self.add_marker(marker);
    }
    pub fn sort_markers(&mut self) {
        self.markers.sort_by(|a, b| a.t.total_cmp(&b.t));
    }
    pub fn upsert_apm(&mut self, sample: ApmSample) {
        match self.apm.binary_search_by(|s| s.t.total_cmp(&sample.t)) {
            Ok(i) => self.apm[i] = sample,
            Err(i) => self.apm.insert(i, sample),
        }
    }
    pub fn upsert_mic(&mut self, sample: MicSample) {
        match self.mic.binary_search_by(|s| s.t.total_cmp(&sample.t)) {
            Ok(i) => self.mic[i] = sample,
            Err(i) => self.mic.insert(i, sample),
        }
    }
}

pub fn merge_timeline_on_save(
    editor: &Timeline,
    disk: Option<Timeline>,
    known_ids: &std::collections::HashSet<Uuid>,
) -> Timeline {
    let mut merged = editor.clone();
    if let Some(disk) = disk {
        for m in disk.markers {
            if !known_ids.contains(&m.id) && !merged.markers.iter().any(|e| e.id == m.id) {
                merged.markers.push(m);
            }
        }
        for s in disk.apm {
            merged.upsert_apm(s);
        }
        for s in disk.mic {
            merged.upsert_mic(s);
        }
        merged.sort_markers();
    }
    merged
}
