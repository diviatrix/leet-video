use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use thiserror::Error;
use uuid::Uuid;

use super::clips::Crop;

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

pub const TIME_EPS: f64 = 1e-9;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TimelineTrackKind {
    Video,
    Audio,
    Info,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ClipKind {
    Video,
    Audio,
    Text,
    Image,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TimelineClip {
    pub id: Uuid,
    pub kind: ClipKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub import: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    pub start: f64,
    pub end: f64,
    #[serde(rename = "in", default, skip_serializing_if = "Option::is_none")]
    pub in_point: Option<f64>,
    #[serde(rename = "out", default, skip_serializing_if = "Option::is_none")]
    pub out_point: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub y: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub w: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opacity: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub volume: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crop: Option<Crop>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub generated_from: Option<Uuid>,
}

impl TimelineClip {
    pub fn media(kind: ClipKind, import: Uuid, start: f64, in_point: f64, duration: f64) -> Self {
        Self {
            id: Uuid::new_v4(),
            kind,
            import: Some(import),
            text: None,
            start,
            end: start + duration,
            in_point: Some(in_point),
            out_point: Some(in_point + duration),
            x: None,
            y: None,
            w: None,
            opacity: None,
            size: None,
            color: None,
            volume: Some(1.0),
            crop: None,
            generated_from: None,
        }
    }

    pub fn text(text: impl Into<String>, start: f64, end: f64) -> Self {
        Self {
            id: Uuid::new_v4(),
            kind: ClipKind::Text,
            import: None,
            text: Some(text.into()),
            start,
            end,
            in_point: None,
            out_point: None,
            x: None,
            y: None,
            w: None,
            opacity: None,
            size: None,
            color: None,
            volume: None,
            crop: None,
            generated_from: None,
        }
    }

    pub fn duration(&self) -> f64 {
        self.end - self.start
    }

    pub fn timeline_to_source(&self, t: f64) -> Option<f64> {
        let in_point = self.in_point?;
        let t = t.clamp(self.start, self.end);
        Some(in_point + (t - self.start))
    }

    pub fn source_to_timeline(&self, s: f64) -> Option<f64> {
        let in_point = self.in_point?;
        let out_point = self.out_point?;
        let s = s.clamp(in_point, out_point);
        Some(self.start + (s - in_point))
    }

    pub fn validate(&self) -> Result<(), TimelineError> {
        if self.end <= self.start {
            return Err(TimelineError::ClipRange(self.id));
        }
        if self.kind == ClipKind::Text {
            if self.text.is_none()
                || self.import.is_some()
                || self.in_point.is_some()
                || self.out_point.is_some()
            {
                return Err(TimelineError::ClipText(self.id));
            }
        } else {
            if self.import.is_none() {
                return Err(TimelineError::ClipImport(self.id));
            }
            match (self.in_point, self.out_point) {
                (Some(in_point), Some(out_point)) => {
                    if out_point <= in_point {
                        return Err(TimelineError::ClipRange(self.id));
                    }
                    if (out_point - in_point - self.duration()).abs() > TIME_EPS {
                        return Err(TimelineError::ClipInvariant(self.id));
                    }
                }
                _ => return Err(TimelineError::ClipSourceWindow(self.id)),
            }
        }
        if let Some(volume) = self.volume {
            if !(0.0..=2.0).contains(&volume) {
                return Err(TimelineError::ClipVolume(self.id));
            }
        }
        for v in [self.x, self.y, self.w, self.opacity, self.size]
            .into_iter()
            .flatten()
        {
            if !(0.0..=1.0).contains(&v) {
                return Err(TimelineError::ClipGeometry(self.id));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TimelineTrack {
    pub id: Uuid,
    pub kind: TimelineTrackKind,
    pub name: String,
    #[serde(default)]
    pub muted: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bound: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub clips: Vec<TimelineClip>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TimelineFile {
    pub version: u32,
    #[serde(default)]
    pub tracks: Vec<TimelineTrack>,
}

#[derive(Debug, Error)]
pub enum TimelineError {
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("unsupported timeline version {found}, expected {expected}")]
    Version { expected: u32, found: u32 },
    #[error("duplicate track id {0}")]
    DuplicateTrackId(Uuid),
    #[error("duplicate clip id {0}")]
    DuplicateClipId(Uuid),
    #[error("clip {0}: invalid time range")]
    ClipRange(Uuid),
    #[error("clip {0}: source window must match the timeline range")]
    ClipInvariant(Uuid),
    #[error("clip {0}: media clip requires a source window")]
    ClipSourceWindow(Uuid),
    #[error("clip {0}: import link mismatch with clip kind")]
    ClipImport(Uuid),
    #[error("clip {0}: text clip requires text and no source window")]
    ClipText(Uuid),
    #[error("clip {0}: volume outside 0..=2")]
    ClipVolume(Uuid),
    #[error("clip {0}: geometry outside 0..=1")]
    ClipGeometry(Uuid),
    #[error("track {0}: clip kind is not allowed on this track kind")]
    TrackClipKind(Uuid),
    #[error("track {0}: bound clip mismatch")]
    TrackBound(Uuid),
}

impl TimelineFile {
    pub fn from_json(json: &str) -> Result<Self, TimelineError> {
        let file: Self = serde_json::from_str(json)?;
        file.validate()?;
        Ok(file)
    }

    pub fn validate(&self) -> Result<(), TimelineError> {
        if self.version != PROJECT_SCHEMA_VERSION {
            return Err(TimelineError::Version {
                expected: PROJECT_SCHEMA_VERSION,
                found: self.version,
            });
        }
        let mut track_ids = HashSet::with_capacity(self.tracks.len());
        let mut clip_ids = HashSet::new();
        for track in &self.tracks {
            if !track_ids.insert(track.id) {
                return Err(TimelineError::DuplicateTrackId(track.id));
            }
            for clip in &track.clips {
                if !clip_ids.insert(clip.id) {
                    return Err(TimelineError::DuplicateClipId(clip.id));
                }
                clip.validate()?;
            }
        }
        for track in &self.tracks {
            match track.kind {
                TimelineTrackKind::Info => {
                    if !track.clips.is_empty() {
                        return Err(TimelineError::TrackClipKind(track.id));
                    }
                    match track.bound {
                        Some(bound) if clip_ids.contains(&bound) => {}
                        _ => return Err(TimelineError::TrackBound(track.id)),
                    }
                }
                _ => {
                    if track.bound.is_some() {
                        return Err(TimelineError::TrackBound(track.id));
                    }
                    for clip in &track.clips {
                        let allowed = matches!(
                            (track.kind, clip.kind),
                            (
                                TimelineTrackKind::Video,
                                ClipKind::Video | ClipKind::Text | ClipKind::Image
                            ) | (TimelineTrackKind::Audio, ClipKind::Audio)
                        );
                        if !allowed {
                            return Err(TimelineError::TrackClipKind(track.id));
                        }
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

    const SCHEMA_TIMELINE_JSON: &str = r##"{
      "version": 2,
      "tracks": [
        {
          "id": "0b0f4a6e-8c4c-4f2a-9d5e-1f6a7b8c9d0e",
          "kind": "info",
          "name": "stream.mkv data",
          "bound": "b3c4d5e6-f7a8-4b9c-8d0e-1f2a3b4c5d6e"
        },
        {
          "id": "a1b2c3d4-e5f6-4a7b-8c9d-0e1f2a3b4c5d",
          "kind": "video",
          "name": "Video 1",
          "muted": false,
          "clips": [
            {
              "id": "b3c4d5e6-f7a8-4b9c-8d0e-1f2a3b4c5d6e",
              "kind": "video",
              "import": "e6f7a8b9-c0d1-4e2f-b034-5c6d7e8f90a1",
              "start": 0.0,
              "end": 812.5,
              "in": 0.0,
              "out": 812.5,
              "volume": 1.0
            },
            {
              "id": "c4d5e6f7-a8b9-4c0d-9e1f-2a3b4c5d6e7f",
              "kind": "text",
              "text": "subscribe!",
              "start": 12.5,
              "end": 17.5,
              "x": 0.05,
              "y": 0.05,
              "w": 0.3,
              "opacity": 1.0,
              "size": 0.08,
              "color": "#ffffff",
              "generated_from": "f7a8b9c0-d1e2-4f3a-c456-7d8e9f0a1b2c"
            }
          ]
        },
        {
          "id": "d5e6f7a8-b9c0-4d1e-af23-4b5c6d7e8f90",
          "kind": "audio",
          "name": "Music",
          "muted": false,
          "clips": [
            {
              "id": "e6f7a8b9-c0d1-4e2f-b034-5c6d7e8f90a2",
              "kind": "audio",
              "import": "0a1b2c3d-4e5f-6a7b-8c9d-0e1f2a3b4c5d",
              "start": 0.0,
              "end": 180.0,
              "in": 30.0,
              "out": 210.0,
              "volume": 0.8
            }
          ]
        }
      ]
    }"##;

    fn uid(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    fn assert_close(actual: Option<f64>, expected: f64) {
        let actual = actual.unwrap();
        assert!(
            (actual - expected).abs() <= TIME_EPS,
            "{actual} != {expected}"
        );
    }

    fn video_track(clips: Vec<TimelineClip>) -> TimelineTrack {
        TimelineTrack {
            id: Uuid::new_v4(),
            kind: TimelineTrackKind::Video,
            name: "Video 1".into(),
            muted: false,
            bound: None,
            clips,
        }
    }

    fn timeline(tracks: Vec<TimelineTrack>) -> TimelineFile {
        TimelineFile {
            version: PROJECT_SCHEMA_VERSION,
            tracks,
        }
    }

    #[test]
    fn schema_timeline_json_roundtrip() {
        let file = TimelineFile::from_json(SCHEMA_TIMELINE_JSON).unwrap();
        assert_eq!(file.tracks.len(), 3);
        let json = serde_json::to_string(&file).unwrap();
        let back: TimelineFile = serde_json::from_str(&json).unwrap();
        assert_eq!(back, file);
        let json2 = serde_json::to_string(&back).unwrap();
        assert_eq!(json2, json);
    }

    #[test]
    fn wrong_version_rejected() {
        let json = SCHEMA_TIMELINE_JSON.replace("\"version\": 2", "\"version\": 1");
        assert!(matches!(
            TimelineFile::from_json(&json),
            Err(TimelineError::Version {
                expected: 2,
                found: 1
            })
        ));
    }

    #[test]
    fn clip_end_must_exceed_start() {
        let mut clip = TimelineClip::media(ClipKind::Video, uid(1), 10.0, 4.0, 30.0);
        clip.end = clip.start;
        clip.out_point = clip.in_point;
        assert!(matches!(
            clip.validate(),
            Err(TimelineError::ClipRange(id)) if id == clip.id
        ));
    }

    #[test]
    fn media_clip_invariant_enforced() {
        let mut clip = TimelineClip::media(ClipKind::Video, uid(1), 10.0, 4.0, 30.0);
        clip.out_point = Some(99.0);
        assert!(matches!(
            clip.validate(),
            Err(TimelineError::ClipInvariant(id)) if id == clip.id
        ));
    }

    #[test]
    fn media_clip_requires_source_window() {
        let mut clip = TimelineClip::media(ClipKind::Audio, uid(1), 10.0, 4.0, 30.0);
        clip.in_point = None;
        clip.out_point = None;
        assert!(matches!(
            clip.validate(),
            Err(TimelineError::ClipSourceWindow(id)) if id == clip.id
        ));
        clip.in_point = None;
        clip.out_point = Some(40.0);
        assert!(matches!(
            clip.validate(),
            Err(TimelineError::ClipSourceWindow(id)) if id == clip.id
        ));
    }

    #[test]
    fn media_clip_requires_import() {
        let mut clip = TimelineClip::media(ClipKind::Image, uid(1), 0.0, 0.0, 5.0);
        clip.import = None;
        assert!(matches!(
            clip.validate(),
            Err(TimelineError::ClipImport(id)) if id == clip.id
        ));
    }

    #[test]
    fn text_clip_fields_validated() {
        let clip = TimelineClip::text("hi", 0.0, 5.0);
        assert!(clip.validate().is_ok());
        let mut clip = TimelineClip::text("hi", 0.0, 5.0);
        clip.in_point = Some(0.0);
        clip.out_point = Some(5.0);
        assert!(matches!(
            clip.validate(),
            Err(TimelineError::ClipText(id)) if id == clip.id
        ));
        let mut clip = TimelineClip::text("hi", 0.0, 5.0);
        clip.text = None;
        assert!(matches!(
            clip.validate(),
            Err(TimelineError::ClipText(id)) if id == clip.id
        ));
    }

    #[test]
    fn mapping_matches_source_window() {
        let clip = TimelineClip::media(ClipKind::Video, uid(1), 10.0, 4.0, 30.0);
        assert_close(clip.timeline_to_source(clip.start), 4.0);
        assert_close(clip.timeline_to_source(clip.end), 34.0);
        assert_close(clip.timeline_to_source(25.0), 19.0);
        assert_close(clip.source_to_timeline(4.0), 10.0);
        assert_close(clip.source_to_timeline(34.0), 40.0);
        assert_close(clip.source_to_timeline(19.0), 25.0);
    }

    #[test]
    fn mapping_roundtrip_is_consistent() {
        let clip = TimelineClip::media(ClipKind::Audio, uid(1), 3.25, 0.5, 7.5);
        for t in [3.25, 5.0, 7.0, 10.75] {
            let s = clip.timeline_to_source(t).unwrap();
            assert_close(clip.source_to_timeline(s), t);
        }
        for s in [0.5, 2.0, 8.0] {
            let t = clip.source_to_timeline(s).unwrap();
            assert_close(clip.timeline_to_source(t), s);
        }
    }

    #[test]
    fn mapping_is_clamped() {
        let clip = TimelineClip::media(ClipKind::Video, uid(1), 10.0, 4.0, 30.0);
        assert_close(clip.timeline_to_source(0.0), 4.0);
        assert_close(clip.timeline_to_source(1000.0), 34.0);
        assert_close(clip.source_to_timeline(-5.0), 10.0);
        assert_close(clip.source_to_timeline(500.0), 40.0);
    }

    #[test]
    fn text_clip_has_no_time_mapping() {
        let clip = TimelineClip::text("hi", 0.0, 5.0);
        assert!(clip.timeline_to_source(1.0).is_none());
        assert!(clip.source_to_timeline(1.0).is_none());
        assert_eq!(clip.duration(), 5.0);
    }

    #[test]
    fn info_track_bound_must_resolve() {
        let clip = TimelineClip::media(ClipKind::Video, uid(1), 0.0, 0.0, 5.0);
        let info = TimelineTrack {
            id: uid(2),
            kind: TimelineTrackKind::Info,
            name: "stream.mkv data".into(),
            muted: false,
            bound: Some(uid(9)),
            clips: Vec::new(),
        };
        let file = timeline(vec![video_track(vec![clip]), info.clone()]);
        assert!(matches!(
            file.validate(),
            Err(TimelineError::TrackBound(id)) if id == uid(2)
        ));
        let mut ok = info;
        ok.bound = Some(uid(3));
        let clip = TimelineClip {
            id: uid(3),
            ..TimelineClip::media(ClipKind::Video, uid(1), 0.0, 0.0, 5.0)
        };
        let file = timeline(vec![video_track(vec![clip]), ok]);
        assert!(file.validate().is_ok());
    }

    #[test]
    fn non_info_track_must_not_be_bound() {
        let mut track = video_track(vec![TimelineClip::media(
            ClipKind::Video,
            uid(1),
            0.0,
            0.0,
            5.0,
        )]);
        let id = track.id;
        track.bound = Some(uid(2));
        let file = timeline(vec![track]);
        assert!(matches!(
            file.validate(),
            Err(TimelineError::TrackBound(found)) if found == id
        ));
    }

    #[test]
    fn clip_kind_must_match_track_kind() {
        let file = timeline(vec![video_track(vec![TimelineClip::media(
            ClipKind::Audio,
            uid(1),
            0.0,
            0.0,
            5.0,
        )])]);
        assert!(matches!(
            file.validate(),
            Err(TimelineError::TrackClipKind(_))
        ));
        let file = timeline(vec![TimelineTrack {
            kind: TimelineTrackKind::Audio,
            ..video_track(vec![TimelineClip::text("hi", 0.0, 5.0)])
        }]);
        assert!(matches!(
            file.validate(),
            Err(TimelineError::TrackClipKind(_))
        ));
    }

    #[test]
    fn duplicate_ids_rejected() {
        let clip = TimelineClip::media(ClipKind::Video, uid(1), 0.0, 0.0, 5.0);
        let mut track = video_track(vec![clip.clone()]);
        track.clips.push(clip);
        let file = timeline(vec![track]);
        assert!(matches!(
            file.validate(),
            Err(TimelineError::DuplicateClipId(_))
        ));
        let track = video_track(Vec::new());
        let id = track.id;
        let file = timeline(vec![track.clone(), track]);
        assert!(matches!(
            file.validate(),
            Err(TimelineError::DuplicateTrackId(found)) if found == id
        ));
    }

    #[test]
    fn volume_and_geometry_ranges_enforced() {
        let mut clip = TimelineClip::media(ClipKind::Video, uid(1), 0.0, 0.0, 5.0);
        clip.volume = Some(3.0);
        assert!(matches!(
            clip.validate(),
            Err(TimelineError::ClipVolume(id)) if id == clip.id
        ));
        let mut clip = TimelineClip::text("hi", 0.0, 5.0);
        clip.opacity = Some(1.5);
        assert!(matches!(
            clip.validate(),
            Err(TimelineError::ClipGeometry(id)) if id == clip.id
        ));
    }
}
