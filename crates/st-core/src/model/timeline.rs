use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use thiserror::Error;
use uuid::Uuid;

use super::clips::Crop;
use super::project::{ImportKind, ImportRecord};
use super::tracks::{
    default_item_color, default_item_opacity, default_item_size, default_item_w, default_item_x,
    default_item_y,
};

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

    pub fn segment_index(&self, segment_id: f64) -> Option<usize> {
        self.segments
            .iter()
            .position(|s| (s.start - segment_id).abs() < TIME_EPS)
    }

    pub fn patch_segment_text(&mut self, segment_id: f64, text: &str) -> Result<(), TimelineError> {
        let text = text.trim();
        if text.is_empty() {
            return Err(TimelineError::SegmentText);
        }
        let idx = self
            .segment_index(segment_id)
            .ok_or(TimelineError::SegmentNotFound(segment_id))?;
        self.segments[idx].text = text.to_string();
        Ok(())
    }

    pub fn remove_segment(&mut self, segment_id: f64) -> Result<TranscriptSegment, TimelineError> {
        let idx = self
            .segment_index(segment_id)
            .ok_or(TimelineError::SegmentNotFound(segment_id))?;
        Ok(self.segments.remove(idx))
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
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
    #[serde(default)]
    pub mute: bool,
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
            name: None,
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
            mute: false,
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
            name: None,
            start,
            end,
            in_point: None,
            out_point: None,
            x: Some(default_item_x()),
            y: Some(default_item_y()),
            w: Some(default_item_w()),
            opacity: Some(default_item_opacity()),
            size: Some(default_item_size()),
            color: Some(default_item_color()),
            volume: None,
            mute: false,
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
        if self.end <= self.start || self.end.is_nan() || self.start.is_nan() {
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
                    if out_point <= in_point || out_point.is_nan() || in_point.is_nan() {
                        return Err(TimelineError::ClipRange(self.id));
                    }
                    let drift = (out_point - in_point - self.duration()).abs();
                    if drift.is_nan() || drift > TIME_EPS {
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
        if let Some(crop) = &self.crop {
            if crop.w == 0 || crop.h == 0 {
                return Err(TimelineError::ClipCropRange(self.id));
            }
        }
        Ok(())
    }
}

fn double_option<'de, T, D>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    T: Deserialize<'de>,
    D: serde::Deserializer<'de>,
{
    Deserialize::deserialize(deserializer).map(Some)
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ClipPatch {
    #[serde(
        default,
        deserialize_with = "double_option",
        skip_serializing_if = "Option::is_none"
    )]
    pub name: Option<Option<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub volume: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mute: Option<bool>,
    #[serde(
        default,
        deserialize_with = "double_option",
        skip_serializing_if = "Option::is_none"
    )]
    pub crop: Option<Option<Crop>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SubsMode {
    Replace,
    Append,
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
    #[error("clip {0} not found in the timeline")]
    ClipNotFound(Uuid),
    #[error("clip {0}: source window is outside the media bounds")]
    ClipSourceBounds(Uuid),
    #[error("clip {0}: text is only allowed on text clips")]
    ClipTextOnly(Uuid),
    #[error("clip {0}: volume and mute are only allowed on media clips")]
    ClipAudioOnly(Uuid),
    #[error("clip {0}: crop is only allowed on video and image clips")]
    ClipCropOnly(Uuid),
    #[error("clip {0}: crop must have positive width and height")]
    ClipCropRange(Uuid),
    #[error("import {0}: only a media import can become a clip")]
    ImportNotMedia(Uuid),
    #[error("import {0}: media duration must be positive")]
    ImportDuration(Uuid),
    #[error("clip {0}: split point must be strictly inside the clip range")]
    ClipSplit(Uuid),
    #[error("import {0}: extracted clip audio requires an audio import")]
    ImportNotAudio(Uuid),
    #[error("clip {0}: only a video clip has audio to extract")]
    ClipExtractAudio(Uuid),
    #[error("invalid range [{start}, {end})")]
    BadRange { start: f64, end: f64 },
    #[error("transcript segment {0} not found")]
    SegmentNotFound(f64),
    #[error("transcript segment text must be trimmed and non-empty")]
    SegmentText,
    #[error("clip {0}: generated subs track already exists")]
    SubsTrackExists(Uuid),
    #[error("clip {0}: no transcript phrases to generate subtitles from")]
    SubsEmpty(Uuid),
}

fn media_name(origin: &str) -> String {
    std::path::Path::new(origin)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| origin.to_string())
}

impl Default for TimelineFile {
    fn default() -> Self {
        Self::new()
    }
}

impl TimelineFile {
    pub fn new() -> Self {
        Self {
            version: PROJECT_SCHEMA_VERSION,
            tracks: Vec::new(),
        }
    }

    fn find_clip_mut(&mut self, id: Uuid) -> Result<&mut TimelineClip, TimelineError> {
        for track in &mut self.tracks {
            if let Some(clip) = track.clips.iter_mut().find(|c| c.id == id) {
                return Ok(clip);
            }
        }
        Err(TimelineError::ClipNotFound(id))
    }

    pub fn clip(&self, id: Uuid) -> Result<&TimelineClip, TimelineError> {
        self.tracks
            .iter()
            .flat_map(|t| t.clips.iter())
            .find(|c| c.id == id)
            .ok_or(TimelineError::ClipNotFound(id))
    }

    pub fn create_clip(
        &mut self,
        import: &ImportRecord,
        media_duration: f64,
        start: f64,
    ) -> Result<Uuid, TimelineError> {
        let clip_kind = match import.kind {
            ImportKind::Video => ClipKind::Video,
            ImportKind::Audio => ClipKind::Audio,
            ImportKind::Image => ClipKind::Image,
            _ => return Err(TimelineError::ImportNotMedia(import.id)),
        };
        if !media_duration.is_finite() || media_duration <= 0.0 {
            return Err(TimelineError::ImportDuration(import.id));
        }
        let name = media_name(&import.origin);
        let mut clip = TimelineClip::media(clip_kind, import.id, start, 0.0, media_duration);
        clip.name = Some(name.clone());
        clip.validate()?;
        let id = clip.id;
        let track_kind = match clip_kind {
            ClipKind::Audio => TimelineTrackKind::Audio,
            _ => TimelineTrackKind::Video,
        };
        match self.tracks.iter_mut().find(|t| t.kind == track_kind) {
            Some(track) => track.clips.push(clip),
            None => self.tracks.push(TimelineTrack {
                id: Uuid::new_v4(),
                kind: track_kind,
                name,
                muted: false,
                bound: None,
                clips: vec![clip],
            }),
        }
        self.validate()?;
        Ok(id)
    }

    pub fn move_clip(&mut self, id: Uuid, start: f64) -> Result<(), TimelineError> {
        let clip = self.find_clip_mut(id)?;
        let end = start + clip.duration();
        clip.start = start;
        clip.end = end;
        self.validate()?;
        Ok(())
    }

    pub fn set_window(
        &mut self,
        id: Uuid,
        start: f64,
        in_point: f64,
        out_point: f64,
        media_duration: f64,
    ) -> Result<(), TimelineError> {
        if self.clip(id)?.kind == ClipKind::Text {
            return Err(TimelineError::ClipText(id));
        }
        if in_point.is_nan()
            || out_point.is_nan()
            || media_duration.is_nan()
            || in_point < 0.0
            || out_point > media_duration
        {
            return Err(TimelineError::ClipSourceBounds(id));
        }
        if out_point <= in_point {
            return Err(TimelineError::ClipRange(id));
        }
        let clip = self.find_clip_mut(id)?;
        clip.start = start;
        clip.end = start + (out_point - in_point);
        clip.in_point = Some(in_point);
        clip.out_point = Some(out_point);
        self.validate()?;
        Ok(())
    }

    pub fn patch_clip(&mut self, id: Uuid, patch: ClipPatch) -> Result<(), TimelineError> {
        let clip = self.find_clip_mut(id)?;
        if patch.text.is_some() && clip.kind != ClipKind::Text {
            return Err(TimelineError::ClipTextOnly(id));
        }
        if (patch.volume.is_some() || patch.mute.is_some()) && clip.kind == ClipKind::Text {
            return Err(TimelineError::ClipAudioOnly(id));
        }
        if patch.crop.is_some() && !matches!(clip.kind, ClipKind::Video | ClipKind::Image) {
            return Err(TimelineError::ClipCropOnly(id));
        }
        if let Some(name) = patch.name {
            clip.name = name;
        }
        if let Some(text) = patch.text {
            clip.text = Some(text);
        }
        if let Some(volume) = patch.volume {
            clip.volume = Some(volume);
        }
        if let Some(mute) = patch.mute {
            clip.mute = mute;
        }
        if let Some(crop) = patch.crop {
            clip.crop = crop;
        }
        self.validate()?;
        Ok(())
    }

    pub fn split_clip(&mut self, id: Uuid, at: f64, suffix: &str) -> Result<Uuid, TimelineError> {
        let clip = self.clip(id)?.clone();
        if !at.is_finite() || at <= clip.start || at >= clip.end {
            return Err(TimelineError::ClipSplit(id));
        }
        let mut right = clip.clone();
        right.id = Uuid::new_v4();
        right.name = Some(match &clip.name {
            Some(name) if !suffix.is_empty() => format!("{name} {suffix}"),
            Some(name) => name.clone(),
            None => suffix.to_string(),
        });
        right.start = at;
        let split_point = clip.in_point.map(|in_point| in_point + (at - clip.start));
        right.in_point = split_point;
        {
            let left = self.find_clip_mut(id)?;
            left.end = at;
            if let Some(point) = split_point {
                left.out_point = Some(point);
            }
        }
        for track in &mut self.tracks {
            if let Some(pos) = track.clips.iter().position(|c| c.id == id) {
                track.clips.insert(pos + 1, right.clone());
                break;
            }
        }
        self.validate()?;
        Ok(right.id)
    }

    pub fn extract_clip_audio(
        &mut self,
        clip_id: Uuid,
        import: &ImportRecord,
    ) -> Result<Uuid, TimelineError> {
        if import.kind != ImportKind::Audio {
            return Err(TimelineError::ImportNotAudio(import.id));
        }
        let clip = self.clip(clip_id)?.clone();
        if clip.kind != ClipKind::Video {
            return Err(TimelineError::ClipExtractAudio(clip_id));
        }
        let mut audio =
            TimelineClip::media(ClipKind::Audio, import.id, clip.start, 0.0, clip.duration());
        audio.name = clip.name.clone();
        let new_id = audio.id;
        let track_index = self
            .tracks
            .iter()
            .position(|t| t.clips.iter().any(|c| c.id == clip_id))
            .ok_or(TimelineError::ClipNotFound(clip_id))?;
        if matches!(
            self.tracks.get(track_index + 1),
            Some(t) if t.kind == TimelineTrackKind::Audio
        ) {
            self.tracks[track_index + 1].clips.push(audio);
        } else {
            self.tracks.insert(
                track_index + 1,
                TimelineTrack {
                    id: Uuid::new_v4(),
                    kind: TimelineTrackKind::Audio,
                    name: clip.name.clone().unwrap_or_default(),
                    muted: false,
                    bound: None,
                    clips: vec![audio],
                },
            );
        }
        self.find_clip_mut(clip_id)?.volume = Some(0.0);
        self.validate()?;
        Ok(new_id)
    }

    pub fn delete_clip(&mut self, id: Uuid) -> Result<(), TimelineError> {
        let mut deleted = false;
        for track in &mut self.tracks {
            if track.clips.iter().any(|c| c.id == id) {
                track.clips.retain(|c| c.id != id);
                deleted = true;
                break;
            }
        }
        if !deleted {
            return Err(TimelineError::ClipNotFound(id));
        }
        self.tracks.retain(|t| t.bound != Some(id));
        self.validate()?;
        Ok(())
    }

    pub fn remove_range(&mut self, start: f64, end: f64) -> Result<(), TimelineError> {
        if !start.is_finite() || !end.is_finite() || end <= start {
            return Err(TimelineError::BadRange { start, end });
        }
        let shift = end - start;
        let mut dropped: Vec<Uuid> = Vec::new();
        for track in &mut self.tracks {
            if !track.clips.iter().any(|c| c.start < end && c.end > start) {
                continue;
            }
            let mut kept: Vec<TimelineClip> = Vec::with_capacity(track.clips.len());
            for clip in std::mem::take(&mut track.clips) {
                if clip.end <= start {
                    kept.push(clip);
                    continue;
                }
                if clip.start >= end {
                    let mut later = clip;
                    later.start -= shift;
                    later.end -= shift;
                    kept.push(later);
                    continue;
                }
                let mut kept_any = false;
                if clip.start < start {
                    let mut left = clip.clone();
                    left.end = start;
                    if let Some(in_point) = left.in_point {
                        left.out_point = Some(in_point + left.duration());
                    }
                    kept.push(left);
                    kept_any = true;
                }
                if clip.end > end {
                    let mut right = clip.clone();
                    if kept_any {
                        right.id = Uuid::new_v4();
                    }
                    if let Some(in_point) = right.in_point {
                        right.in_point = Some(in_point + (end - clip.start));
                    }
                    right.start = end - shift;
                    right.end = clip.end - shift;
                    kept.push(right);
                    kept_any = true;
                }
                if !kept_any {
                    dropped.push(clip.id);
                }
            }
            track.clips = kept;
        }
        self.tracks
            .retain(|t| !matches!(t.bound, Some(b) if dropped.contains(&b)));
        self.validate()
    }

    pub fn subs_track_name(clip: &TimelineClip) -> String {
        let base = clip.name.clone().unwrap_or_else(|| "clip".to_string());
        format!("{base} + subs")
    }

    pub fn generate_subs(
        &mut self,
        clip_id: Uuid,
        transcript_import: Uuid,
        segments: &[TranscriptSegment],
        mode: Option<SubsMode>,
    ) -> Result<Uuid, TimelineError> {
        let clip = self.clip(clip_id)?.clone();
        let in_point = clip
            .in_point
            .ok_or(TimelineError::ClipSourceWindow(clip_id))?;
        let name = Self::subs_track_name(&clip);
        let mut clips: Vec<TimelineClip> = Vec::new();
        for seg in segments {
            let start = (clip.start + (seg.start - in_point)).clamp(clip.start, clip.end);
            let end = (clip.start + (seg.end - in_point)).clamp(clip.start, clip.end);
            if end - start <= TIME_EPS {
                continue;
            }
            let mut text = TimelineClip::text(seg.text.clone(), start, end);
            text.generated_from = Some(transcript_import);
            clips.push(text);
        }
        if clips.is_empty() {
            return Err(TimelineError::SubsEmpty(clip_id));
        }
        let existing = self
            .tracks
            .iter()
            .position(|t| t.kind == TimelineTrackKind::Video && t.name == name);
        let track_id = match existing {
            Some(idx) => {
                let track = &mut self.tracks[idx];
                match mode {
                    None => return Err(TimelineError::SubsTrackExists(clip_id)),
                    Some(SubsMode::Replace) => {
                        track.clips.retain(|c| c.generated_from.is_none());
                    }
                    Some(SubsMode::Append) => {}
                }
                track.clips.extend(clips);
                track.id
            }
            None => {
                let at = self
                    .tracks
                    .iter()
                    .position(|t| t.clips.iter().any(|c| c.id == clip_id))
                    .ok_or(TimelineError::ClipNotFound(clip_id))?;
                let track_id = Uuid::new_v4();
                self.tracks.insert(
                    at,
                    TimelineTrack {
                        id: track_id,
                        kind: TimelineTrackKind::Video,
                        name,
                        muted: false,
                        bound: None,
                        clips,
                    },
                );
                track_id
            }
        };
        self.validate()?;
        Ok(track_id)
    }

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

    fn media_import(id: Uuid, kind: ImportKind, origin: &str) -> ImportRecord {
        ImportRecord {
            id,
            kind,
            origin: origin.into(),
            snapshot: None,
            data: format!("data/{id}.json"),
            parent: None,
        }
    }

    fn audio_track(clips: Vec<TimelineClip>) -> TimelineTrack {
        TimelineTrack {
            id: Uuid::new_v4(),
            kind: TimelineTrackKind::Audio,
            name: "Audio 1".into(),
            muted: false,
            bound: None,
            clips,
        }
    }

    fn info_track(bound: Uuid) -> TimelineTrack {
        TimelineTrack {
            id: Uuid::new_v4(),
            kind: TimelineTrackKind::Info,
            name: "data".into(),
            muted: false,
            bound: Some(bound),
            clips: Vec::new(),
        }
    }

    #[test]
    fn create_clip_builds_full_media_clip() {
        let mut file = TimelineFile::new();
        let import = media_import(uid(1), ImportKind::Video, "/videos/stream.mkv");
        let id = file.create_clip(&import, 812.5, 10.0).unwrap();
        let clip = file.clip(id).unwrap();
        assert_eq!(clip.kind, ClipKind::Video);
        assert_eq!(clip.import, Some(uid(1)));
        assert_eq!(clip.name.as_deref(), Some("stream.mkv"));
        assert_eq!(clip.start, 10.0);
        assert_close(Some(clip.end), 822.5);
        assert_close(clip.in_point, 0.0);
        assert_close(clip.out_point, 812.5);
        assert!(clip.generated_from.is_none());
        assert!(clip.crop.is_none());
        assert_eq!(file.tracks.len(), 1);
        assert_eq!(file.tracks[0].kind, TimelineTrackKind::Video);
        assert_eq!(file.tracks[0].name, "stream.mkv");
        assert_eq!(file.tracks[0].clips.len(), 1);
        assert!(file.validate().is_ok());
    }

    #[test]
    fn create_clip_reuses_first_track_of_kind() {
        let mut file = timeline(vec![video_track(Vec::new()), video_track(Vec::new())]);
        let video = media_import(uid(1), ImportKind::Video, "/v/a.mp4");
        let id = file.create_clip(&video, 10.0, 0.0).unwrap();
        assert_eq!(file.tracks.len(), 2);
        assert_eq!(file.tracks[0].clips.len(), 1);
        assert_eq!(file.tracks[0].clips[0].id, id);
        assert!(file.tracks[1].clips.is_empty());
        let audio = media_import(uid(2), ImportKind::Audio, "/v/b.mp3");
        file.create_clip(&audio, 5.0, 0.0).unwrap();
        assert_eq!(file.tracks.len(), 3);
        assert_eq!(file.tracks[2].kind, TimelineTrackKind::Audio);
        assert_eq!(file.tracks[2].name, "b.mp3");
        assert_eq!(file.tracks[2].clips.len(), 1);
        assert!(file.validate().is_ok());
    }

    #[test]
    fn create_clip_rejects_non_media_import() {
        let mut file = TimelineFile::new();
        let import = media_import(uid(1), ImportKind::Tracking, "/v/a.json");
        assert!(matches!(
            file.create_clip(&import, 10.0, 0.0),
            Err(TimelineError::ImportNotMedia(id)) if id == uid(1)
        ));
        assert!(file.tracks.is_empty());
    }

    #[test]
    fn create_clip_rejects_non_positive_duration() {
        let mut file = TimelineFile::new();
        let import = media_import(uid(1), ImportKind::Video, "/v/a.mp4");
        for bad in [0.0, -1.0, f64::NAN] {
            assert!(matches!(
                file.create_clip(&import, bad, 0.0),
                Err(TimelineError::ImportDuration(id)) if id == uid(1)
            ));
        }
        assert!(file.tracks.is_empty());
    }

    #[test]
    fn move_clip_keeps_duration_and_window() {
        let clip = TimelineClip::media(ClipKind::Video, uid(1), 10.0, 4.0, 30.0);
        let id = clip.id;
        let mut file = timeline(vec![video_track(vec![clip])]);
        file.move_clip(id, 100.0).unwrap();
        let clip = file.clip(id).unwrap();
        assert_eq!(clip.start, 100.0);
        assert_close(Some(clip.end), 130.0);
        assert_close(clip.in_point, 4.0);
        assert_close(clip.out_point, 34.0);
    }

    #[test]
    fn move_clip_rejects_unknown_id() {
        let mut file = timeline(vec![video_track(Vec::new())]);
        assert!(matches!(
            file.move_clip(uid(9), 0.0),
            Err(TimelineError::ClipNotFound(id)) if id == uid(9)
        ));
    }

    #[test]
    fn move_clip_rejects_non_finite_start() {
        let clip = TimelineClip::media(ClipKind::Video, uid(1), 10.0, 4.0, 30.0);
        let id = clip.id;
        let mut file = timeline(vec![video_track(vec![clip])]);
        assert!(matches!(
            file.move_clip(id, f64::NAN),
            Err(TimelineError::ClipRange(found)) if found == id
        ));
    }

    #[test]
    fn set_window_moves_placement_and_window() {
        let clip = TimelineClip::media(ClipKind::Video, uid(1), 10.0, 4.0, 30.0);
        let id = clip.id;
        let mut file = timeline(vec![video_track(vec![clip])]);
        file.set_window(id, 50.0, 2.0, 22.0, 100.0).unwrap();
        let clip = file.clip(id).unwrap();
        assert_eq!(clip.start, 50.0);
        assert_close(Some(clip.end), 70.0);
        assert_close(clip.in_point, 2.0);
        assert_close(clip.out_point, 22.0);
    }

    #[test]
    fn set_window_enforces_media_bounds() {
        let clip = TimelineClip::media(ClipKind::Video, uid(1), 10.0, 4.0, 30.0);
        let id = clip.id;
        let mut file = timeline(vec![video_track(vec![clip])]);
        for (start, in_point, out_point) in [
            (0.0, -0.5, 5.0),
            (0.0, 0.0, 100.5),
            (0.0, f64::NAN, 5.0),
            (0.0, 0.0, f64::NAN),
        ] {
            assert!(matches!(
                file.set_window(id, start, in_point, out_point, 100.0),
                Err(TimelineError::ClipSourceBounds(found)) if found == id
            ));
        }
    }

    #[test]
    fn set_window_enforces_time_invariant() {
        let clip = TimelineClip::media(ClipKind::Video, uid(1), 10.0, 4.0, 30.0);
        let id = clip.id;
        let mut file = timeline(vec![video_track(vec![clip])]);
        assert!(matches!(
            file.set_window(id, 0.0, 10.0, 10.0, 100.0),
            Err(TimelineError::ClipRange(found)) if found == id
        ));
        assert!(matches!(
            file.set_window(id, 0.0, 20.0, 10.0, 100.0),
            Err(TimelineError::ClipRange(found)) if found == id
        ));
        assert!(matches!(
            file.set_window(id, f64::NAN, 0.0, 10.0, 100.0),
            Err(TimelineError::ClipRange(found)) if found == id
        ));
    }

    #[test]
    fn set_window_rejects_unknown_id() {
        let mut file = timeline(vec![video_track(Vec::new())]);
        assert!(matches!(
            file.set_window(uid(9), 0.0, 0.0, 5.0, 100.0),
            Err(TimelineError::ClipNotFound(id)) if id == uid(9)
        ));
    }

    #[test]
    fn set_window_rejected_on_text_clip() {
        let clip = TimelineClip::text("hi", 0.0, 5.0);
        let id = clip.id;
        let mut file = timeline(vec![video_track(vec![clip])]);
        assert!(matches!(
            file.set_window(id, 0.0, 0.0, 5.0, 100.0),
            Err(TimelineError::ClipText(found)) if found == id
        ));
    }

    #[test]
    fn patch_updates_only_given_fields() {
        let clip = TimelineClip::media(ClipKind::Video, uid(1), 10.0, 4.0, 30.0);
        let id = clip.id;
        let mut file = timeline(vec![video_track(vec![clip])]);
        let crop = Crop {
            x: 10,
            y: 20,
            w: 100,
            h: 50,
        };
        let patch = ClipPatch {
            name: Some(Some("intro".into())),
            text: None,
            volume: Some(0.5),
            mute: Some(true),
            crop: Some(Some(crop)),
        };
        file.patch_clip(id, patch).unwrap();
        let clip = file.clip(id).unwrap();
        assert_eq!(clip.name.as_deref(), Some("intro"));
        assert_eq!(clip.volume, Some(0.5));
        assert!(clip.mute);
        assert_eq!(clip.crop, Some(crop));
        assert_eq!(clip.start, 10.0);
        assert_close(Some(clip.end), 40.0);
        assert_close(clip.in_point, 4.0);
        assert_close(clip.out_point, 34.0);
        file.patch_clip(id, ClipPatch::default()).unwrap();
        let clip = file.clip(id).unwrap();
        assert_eq!(clip.name.as_deref(), Some("intro"));
        assert_eq!(clip.crop, Some(crop));
        let clear = ClipPatch {
            name: Some(None),
            text: None,
            volume: None,
            mute: None,
            crop: Some(None),
        };
        file.patch_clip(id, clear).unwrap();
        let clip = file.clip(id).unwrap();
        assert!(clip.name.is_none());
        assert!(clip.crop.is_none());
    }

    #[test]
    fn patch_replaces_text_clip_content() {
        let clip = TimelineClip::text("hi", 0.0, 5.0);
        let id = clip.id;
        let mut file = timeline(vec![video_track(vec![clip])]);
        let patch = ClipPatch {
            name: Some(Some("label".into())),
            text: Some("hello".into()),
            volume: None,
            mute: None,
            crop: None,
        };
        file.patch_clip(id, patch).unwrap();
        let clip = file.clip(id).unwrap();
        assert_eq!(clip.text.as_deref(), Some("hello"));
        assert_eq!(clip.name.as_deref(), Some("label"));
    }

    #[test]
    fn patch_enforces_clip_kind_rules() {
        let clip = TimelineClip::media(ClipKind::Audio, uid(1), 0.0, 0.0, 30.0);
        let id = clip.id;
        let mut file = timeline(vec![audio_track(vec![clip])]);
        let text_patch = ClipPatch {
            name: None,
            text: Some("hi".into()),
            volume: None,
            mute: None,
            crop: None,
        };
        assert!(matches!(
            file.patch_clip(id, text_patch),
            Err(TimelineError::ClipTextOnly(found)) if found == id
        ));
        let crop_patch = ClipPatch {
            name: None,
            text: None,
            volume: None,
            mute: None,
            crop: Some(Some(Crop {
                x: 0,
                y: 0,
                w: 10,
                h: 10,
            })),
        };
        assert!(matches!(
            file.patch_clip(id, crop_patch),
            Err(TimelineError::ClipCropOnly(found)) if found == id
        ));
        let text = TimelineClip::text("hi", 0.0, 5.0);
        let text_id = text.id;
        let mut file = timeline(vec![video_track(vec![text])]);
        let volume_patch = ClipPatch {
            name: None,
            text: None,
            volume: Some(0.5),
            mute: None,
            crop: None,
        };
        assert!(matches!(
            file.patch_clip(text_id, volume_patch),
            Err(TimelineError::ClipAudioOnly(found)) if found == text_id
        ));
        let mute_patch = ClipPatch {
            name: None,
            text: None,
            volume: None,
            mute: Some(true),
            crop: None,
        };
        assert!(matches!(
            file.patch_clip(text_id, mute_patch),
            Err(TimelineError::ClipAudioOnly(found)) if found == text_id
        ));
    }

    #[test]
    fn patch_enforces_volume_range() {
        let clip = TimelineClip::media(ClipKind::Video, uid(1), 0.0, 0.0, 30.0);
        let id = clip.id;
        let mut file = timeline(vec![video_track(vec![clip])]);
        let patch = ClipPatch {
            name: None,
            text: None,
            volume: Some(3.0),
            mute: None,
            crop: None,
        };
        assert!(matches!(
            file.patch_clip(id, patch),
            Err(TimelineError::ClipVolume(found)) if found == id
        ));
    }

    #[test]
    fn patch_rejects_unknown_id() {
        let mut file = timeline(vec![video_track(Vec::new())]);
        assert!(matches!(
            file.patch_clip(uid(9), ClipPatch::default()),
            Err(TimelineError::ClipNotFound(id)) if id == uid(9)
        ));
    }

    #[test]
    fn delete_clip_removes_clip_and_bound_info_track() {
        let clip = TimelineClip::media(ClipKind::Video, uid(1), 0.0, 0.0, 30.0);
        let keep = TimelineClip::media(ClipKind::Video, uid(1), 30.0, 0.0, 10.0);
        let id = clip.id;
        let keep_id = keep.id;
        let mut file = timeline(vec![
            video_track(vec![clip, keep]),
            info_track(id),
            info_track(keep_id),
        ]);
        file.delete_clip(id).unwrap();
        assert!(matches!(file.clip(id), Err(TimelineError::ClipNotFound(_))));
        assert!(file.clip(keep_id).is_ok());
        assert_eq!(file.tracks.len(), 2);
        assert_eq!(file.tracks[1].bound, Some(keep_id));
        assert!(file.validate().is_ok());
    }

    #[test]
    fn delete_clip_rejects_unknown_id() {
        let mut file = timeline(vec![video_track(Vec::new())]);
        assert!(matches!(
            file.delete_clip(uid(9)),
            Err(TimelineError::ClipNotFound(id)) if id == uid(9)
        ));
    }

    fn audio_import(id: Uuid) -> ImportRecord {
        ImportRecord {
            id,
            kind: ImportKind::Audio,
            origin: "/project/sources/clip.m4a".into(),
            snapshot: None,
            data: crate::data_rel_path(&id),
            parent: Some(uid(1)),
        }
    }

    #[test]
    fn clip_patch_json_tristate_fields() {
        let cleared: ClipPatch = serde_json::from_str(r#"{"crop":null,"name":null}"#).unwrap();
        assert_eq!(cleared.crop, Some(None));
        assert_eq!(cleared.name, Some(None));
        let set: ClipPatch =
            serde_json::from_str(r#"{"crop":{"x":1,"y":2,"w":3,"h":4},"name":"a"}"#).unwrap();
        assert_eq!(
            set.crop,
            Some(Some(Crop {
                x: 1,
                y: 2,
                w: 3,
                h: 4
            }))
        );
        assert_eq!(set.name, Some(Some("a".to_string())));
        let absent: ClipPatch = serde_json::from_str("{}").unwrap();
        assert_eq!(absent.crop, None);
        assert_eq!(absent.name, None);
    }

    #[test]
    fn patch_rejects_empty_crop() {
        let clip = TimelineClip::media(ClipKind::Video, uid(1), 10.0, 4.0, 30.0);
        let id = clip.id;
        let mut file = timeline(vec![video_track(vec![clip])]);
        for crop in [
            Crop {
                x: 0,
                y: 0,
                w: 0,
                h: 10,
            },
            Crop {
                x: 0,
                y: 0,
                w: 10,
                h: 0,
            },
        ] {
            assert!(matches!(
                file.patch_clip(id, ClipPatch { crop: Some(Some(crop)), ..Default::default() }),
                Err(TimelineError::ClipCropRange(found)) if found == id
            ));
        }
    }

    #[test]
    fn split_clip_preserves_source_window_mapping() {
        let mut clip = TimelineClip::media(ClipKind::Video, uid(1), 10.0, 4.0, 30.0);
        clip.name = Some("stream.mkv".into());
        let id = clip.id;
        let mut file = timeline(vec![video_track(vec![clip])]);
        let right_id = file.split_clip(id, 20.0, "(part 2)").unwrap();
        assert_ne!(right_id, id);
        let left = file.clip(id).unwrap();
        assert_close(Some(left.start), 10.0);
        assert_close(Some(left.end), 20.0);
        assert_close(left.in_point, 4.0);
        assert_close(left.out_point, 14.0);
        assert_eq!(left.name.as_deref(), Some("stream.mkv"));
        let right = file.clip(right_id).unwrap();
        assert_close(Some(right.start), 20.0);
        assert_close(Some(right.end), 40.0);
        assert_close(right.in_point, 14.0);
        assert_close(right.out_point, 34.0);
        assert_eq!(right.kind, ClipKind::Video);
        assert_eq!(right.import, Some(uid(1)));
        assert_eq!(right.name.as_deref(), Some("stream.mkv (part 2)"));
        let track = &file.tracks[0];
        assert_eq!(track.clips[0].id, id);
        assert_eq!(track.clips[1].id, right_id);
    }

    #[test]
    fn split_clip_rejects_points_outside_open_range() {
        let clip = TimelineClip::media(ClipKind::Video, uid(1), 10.0, 4.0, 30.0);
        let id = clip.id;
        let mut file = timeline(vec![video_track(vec![clip])]);
        for at in [10.0, 40.0, 41.0, f64::NAN] {
            assert!(matches!(
                file.split_clip(id, at, "(part 2)"),
                Err(TimelineError::ClipSplit(found)) if found == id
            ));
        }
        assert!(matches!(
            file.split_clip(uid(9), 20.0, "(part 2)"),
            Err(TimelineError::ClipNotFound(id)) if id == uid(9)
        ));
    }

    #[test]
    fn split_text_clip_splits_range_only() {
        let clip = TimelineClip::text("hi", 2.0, 6.0);
        let id = clip.id;
        let mut file = timeline(vec![video_track(vec![clip])]);
        let right_id = file.split_clip(id, 4.0, "(part 2)").unwrap();
        let left = file.clip(id).unwrap();
        assert_close(Some(left.end), 4.0);
        assert!(left.in_point.is_none() && left.out_point.is_none());
        let right = file.clip(right_id).unwrap();
        assert_close(Some(right.start), 4.0);
        assert_close(Some(right.end), 6.0);
        assert!(right.in_point.is_none() && right.out_point.is_none());
        assert_eq!(right.text.as_deref(), Some("hi"));
    }

    #[test]
    fn extract_clip_audio_mutes_source_and_places_audio_below() {
        let clip = TimelineClip::media(ClipKind::Video, uid(1), 5.0, 2.0, 12.0);
        let id = clip.id;
        let mut file = timeline(vec![video_track(vec![clip])]);
        let audio_id = file.extract_clip_audio(id, &audio_import(uid(7))).unwrap();
        let source = file.clip(id).unwrap();
        assert_eq!(source.volume, Some(0.0));
        let audio = file.clip(audio_id).unwrap();
        assert_eq!(audio.kind, ClipKind::Audio);
        assert_eq!(audio.import, Some(uid(7)));
        assert_close(Some(audio.start), 5.0);
        assert_close(Some(audio.end), 17.0);
        assert_close(audio.in_point, 0.0);
        assert_close(audio.out_point, 12.0);
        assert_eq!(file.tracks.len(), 2);
        assert_eq!(file.tracks[1].kind, TimelineTrackKind::Audio);
        assert_eq!(file.tracks[1].clips[0].id, audio_id);
    }

    #[test]
    fn extract_clip_audio_reuses_audio_track_below() {
        let clip = TimelineClip::media(ClipKind::Video, uid(1), 5.0, 2.0, 12.0);
        let id = clip.id;
        let music = TimelineClip::media(ClipKind::Audio, uid(2), 0.0, 0.0, 60.0);
        let mut file = timeline(vec![video_track(vec![clip]), audio_track(vec![music])]);
        let audio_id = file.extract_clip_audio(id, &audio_import(uid(7))).unwrap();
        assert_eq!(file.tracks.len(), 2);
        assert_eq!(file.tracks[1].clips.len(), 2);
        assert_eq!(file.tracks[1].clips[1].id, audio_id);
    }

    #[test]
    fn extract_clip_audio_rejects_wrong_kinds() {
        let clip = TimelineClip::media(ClipKind::Video, uid(1), 5.0, 2.0, 12.0);
        let id = clip.id;
        let mut file = timeline(vec![video_track(vec![clip])]);
        let mut media = audio_import(uid(7));
        media.kind = ImportKind::Video;
        assert!(matches!(
            file.extract_clip_audio(id, &media),
            Err(TimelineError::ImportNotAudio(found)) if found == uid(7)
        ));
        let text = TimelineClip::text("hi", 0.0, 5.0);
        let text_id = text.id;
        let mut file = timeline(vec![video_track(vec![text])]);
        assert!(matches!(
            file.extract_clip_audio(text_id, &audio_import(uid(7))),
            Err(TimelineError::ClipExtractAudio(found)) if found == text_id
        ));
    }

    fn transcript(segments: &[(f64, f64, &str)]) -> TranscriptFile {
        TranscriptFile {
            version: TRANSCRIPT_VERSION,
            lang: "en".into(),
            transcribed_secs: 0.0,
            finished: true,
            segments: segments
                .iter()
                .map(|(start, end, text)| TranscriptSegment {
                    start: *start,
                    end: *end,
                    text: (*text).to_string(),
                })
                .collect(),
        }
    }

    #[test]
    fn transcript_patch_changes_text_only() {
        let mut file = transcript(&[(12.34, 15.67, "ready up"), (16.02, 18.9, "one hp")]);
        file.patch_segment_text(12.34, "  ready up boys  ").unwrap();
        assert_eq!(file.segments[0].text, "ready up boys");
        assert_close(Some(file.segments[0].start), 12.34);
        assert_close(Some(file.segments[0].end), 15.67);
        assert_eq!(file.segments[1].text, "one hp");
    }

    #[test]
    fn transcript_patch_rejects_unknown_segment_and_empty_text() {
        let mut file = transcript(&[(12.34, 15.67, "ready up")]);
        assert!(matches!(
            file.patch_segment_text(99.0, "x"),
            Err(TimelineError::SegmentNotFound(id)) if id == 99.0
        ));
        assert!(matches!(
            file.patch_segment_text(12.34, "   "),
            Err(TimelineError::SegmentText)
        ));
        assert_eq!(file.segments[0].text, "ready up");
    }

    #[test]
    fn transcript_remove_segment_returns_removed_and_keeps_timecodes() {
        let mut file = transcript(&[(12.34, 15.67, "ready up"), (16.02, 18.9, "one hp")]);
        let removed = file.remove_segment(12.34).unwrap();
        assert_eq!(removed.text, "ready up");
        assert_close(Some(removed.start), 12.34);
        assert_close(Some(removed.end), 15.67);
        assert_eq!(file.segments.len(), 1);
        assert_close(Some(file.segments[0].start), 16.02);
        assert!(matches!(
            file.remove_segment(12.34),
            Err(TimelineError::SegmentNotFound(_))
        ));
    }

    #[test]
    fn remove_range_splits_drops_and_shifts() {
        let clip = TimelineClip::media(ClipKind::Video, uid(1), 10.0, 4.0, 30.0);
        let id = clip.id;
        let mut file = timeline(vec![video_track(vec![clip])]);
        file.remove_range(20.0, 25.0).unwrap();
        let left = file.clip(id).unwrap();
        assert_close(Some(left.start), 10.0);
        assert_close(Some(left.end), 20.0);
        assert_close(left.in_point, 4.0);
        assert_close(left.out_point, 14.0);
        let track = &file.tracks[0];
        assert_eq!(track.clips.len(), 2);
        let right = &track.clips[1];
        assert_ne!(right.id, id);
        assert_close(Some(right.start), 20.0);
        assert_close(Some(right.end), 35.0);
        assert_close(right.in_point, 19.0);
        assert_close(right.out_point, 34.0);
        assert!(file.validate().is_ok());
    }

    #[test]
    fn remove_range_drops_covered_clip_with_bound_info_track() {
        let before = TimelineClip::media(ClipKind::Video, uid(1), 0.0, 0.0, 5.0);
        let inside = TimelineClip::media(ClipKind::Video, uid(1), 10.0, 0.0, 5.0);
        let after = TimelineClip::media(ClipKind::Video, uid(1), 25.0, 0.0, 10.0);
        let inside_id = inside.id;
        let after_id = after.id;
        let mut file = timeline(vec![
            video_track(vec![before, inside, after]),
            info_track(inside_id),
        ]);
        file.remove_range(8.0, 20.0).unwrap();
        assert!(matches!(
            file.clip(inside_id),
            Err(TimelineError::ClipNotFound(_))
        ));
        let after = file.clip(after_id).unwrap();
        assert_close(Some(after.start), 13.0);
        assert_close(Some(after.end), 23.0);
        let track = &file.tracks[0];
        assert_eq!(track.clips.len(), 2);
        assert_close(Some(track.clips[0].end), 5.0);
        assert_eq!(file.tracks.len(), 1);
        assert!(file.validate().is_ok());
    }

    #[test]
    fn remove_range_keeps_tracks_without_overlap() {
        let clip = TimelineClip::media(ClipKind::Video, uid(1), 10.0, 4.0, 30.0);
        let music = TimelineClip::media(ClipKind::Audio, uid(2), 100.0, 0.0, 20.0);
        let music_id = music.id;
        let mut file = timeline(vec![video_track(vec![clip]), audio_track(vec![music])]);
        file.remove_range(20.0, 25.0).unwrap();
        let music = file.clip(music_id).unwrap();
        assert_close(Some(music.start), 100.0);
        assert_close(Some(music.end), 120.0);
    }

    #[test]
    fn remove_range_trims_text_clips() {
        let clip = TimelineClip::text("sub", 0.0, 20.0);
        let id = clip.id;
        let mut file = timeline(vec![video_track(vec![clip])]);
        file.remove_range(5.0, 10.0).unwrap();
        let left = file.clip(id).unwrap();
        assert_close(Some(left.end), 5.0);
        let track = &file.tracks[0];
        assert_eq!(track.clips.len(), 2);
        let right = &track.clips[1];
        assert_ne!(right.id, id);
        assert_close(Some(right.start), 5.0);
        assert_close(Some(right.end), 15.0);
        assert_eq!(right.text.as_deref(), Some("sub"));
    }

    #[test]
    fn remove_range_rejects_bad_ranges() {
        let clip = TimelineClip::media(ClipKind::Video, uid(1), 10.0, 4.0, 30.0);
        let id = clip.id;
        let mut file = timeline(vec![video_track(vec![clip])]);
        for (start, end) in [
            (25.0, 20.0),
            (20.0, 20.0),
            (f64::NAN, 20.0),
            (0.0, f64::NAN),
        ] {
            assert!(matches!(
                file.remove_range(start, end),
                Err(TimelineError::BadRange { .. })
            ));
        }
        assert_close(Some(file.clip(id).unwrap().end), 40.0);
    }

    #[test]
    fn remove_range_outside_clips_shifts_nothing_on_empty_track() {
        let mut file = timeline(vec![video_track(Vec::new())]);
        file.remove_range(0.0, 5.0).unwrap();
        assert!(file.validate().is_ok());
    }

    fn subs_segments() -> Vec<TranscriptSegment> {
        transcript(&[
            (10.0, 12.0, "outside"),
            (48.0, 51.0, "head"),
            (52.0, 55.0, "mid"),
            (148.0, 155.0, "tail"),
        ])
        .segments
    }

    #[test]
    fn generate_subs_maps_segments_through_clip_window() {
        let mut clip = TimelineClip::media(ClipKind::Video, uid(1), 100.0, 50.0, 100.0);
        clip.name = Some("stream.mkv".into());
        let id = clip.id;
        let music = TimelineClip::media(ClipKind::Audio, uid(2), 0.0, 0.0, 50.0);
        let mut file = timeline(vec![audio_track(vec![music]), video_track(vec![clip])]);
        let track_id = file
            .generate_subs(id, uid(9), &subs_segments(), None)
            .unwrap();
        assert_eq!(file.tracks.len(), 3);
        assert_eq!(file.tracks[1].id, track_id);
        assert_eq!(file.tracks[1].kind, TimelineTrackKind::Video);
        assert_eq!(file.tracks[1].name, "stream.mkv + subs");
        let clips = &file.tracks[1].clips;
        assert_eq!(clips.len(), 3);
        assert_eq!(clips[0].kind, ClipKind::Text);
        assert_eq!(clips[0].text.as_deref(), Some("head"));
        assert_close(Some(clips[0].start), 100.0);
        assert_close(Some(clips[0].end), 101.0);
        assert_eq!(clips[1].text.as_deref(), Some("mid"));
        assert_close(Some(clips[1].start), 102.0);
        assert_close(Some(clips[1].end), 105.0);
        assert_eq!(clips[2].text.as_deref(), Some("tail"));
        assert_close(Some(clips[2].start), 198.0);
        assert_close(Some(clips[2].end), 200.0);
        for text in clips {
            assert_eq!(text.generated_from, Some(uid(9)));
            assert!(text.x.is_some() && text.y.is_some() && text.w.is_some());
            assert!(text.opacity.is_some() && text.size.is_some() && text.color.is_some());
        }
        assert!(file.validate().is_ok());
    }

    #[test]
    fn generate_subs_replace_and_append() {
        let mut clip = TimelineClip::media(ClipKind::Video, uid(1), 100.0, 50.0, 100.0);
        clip.name = Some("stream.mkv".into());
        let id = clip.id;
        let mut file = timeline(vec![video_track(vec![clip])]);
        let one = transcript(&[(52.0, 55.0, "one")]).segments;
        let two = transcript(&[(60.0, 63.0, "two")]).segments;
        let track_id = file.generate_subs(id, uid(9), &one, None).unwrap();
        assert!(matches!(
            file.generate_subs(id, uid(9), &one, None),
            Err(TimelineError::SubsTrackExists(found)) if found == id
        ));
        file.generate_subs(id, uid(9), &two, Some(SubsMode::Append))
            .unwrap();
        let track = &file.tracks[0];
        assert_eq!(track.id, track_id);
        assert_eq!(track.clips.len(), 2);
        file.generate_subs(id, uid(9), &two, Some(SubsMode::Replace))
            .unwrap();
        let track = &file.tracks[0];
        assert_eq!(track.clips.len(), 1);
        assert_eq!(track.clips[0].text.as_deref(), Some("two"));
        assert!(file.validate().is_ok());
    }

    #[test]
    fn generate_subs_replace_keeps_manual_text_clips() {
        let mut clip = TimelineClip::media(ClipKind::Video, uid(1), 100.0, 50.0, 100.0);
        clip.name = Some("stream.mkv".into());
        let id = clip.id;
        let mut file = timeline(vec![video_track(vec![clip])]);
        let one = transcript(&[(52.0, 55.0, "one")]).segments;
        file.generate_subs(id, uid(9), &one, None).unwrap();
        let manual = TimelineClip::text("manual", 10.0, 20.0);
        let manual_id = manual.id;
        file.tracks[0].clips.push(manual);
        let two = transcript(&[(60.0, 63.0, "two")]).segments;
        file.generate_subs(id, uid(9), &two, Some(SubsMode::Replace))
            .unwrap();
        let track = &file.tracks[0];
        assert_eq!(track.clips.len(), 2);
        assert_eq!(track.clips[0].id, manual_id);
        assert_eq!(track.clips[1].text.as_deref(), Some("two"));
        assert!(file.validate().is_ok());
    }

    #[test]
    fn generate_subs_rejects_empty_and_text_targets() {
        let mut clip = TimelineClip::media(ClipKind::Video, uid(1), 100.0, 50.0, 100.0);
        clip.name = Some("stream.mkv".into());
        let id = clip.id;
        let text = TimelineClip::text("hi", 0.0, 5.0);
        let text_id = text.id;
        let mut file = timeline(vec![video_track(vec![clip, text])]);
        assert!(matches!(
            file.generate_subs(id, uid(9), &[], None),
            Err(TimelineError::SubsEmpty(found)) if found == id
        ));
        let outside = transcript(&[(10.0, 12.0, "x")]).segments;
        assert!(matches!(
            file.generate_subs(id, uid(9), &outside, None),
            Err(TimelineError::SubsEmpty(found)) if found == id
        ));
        let one = transcript(&[(52.0, 55.0, "one")]).segments;
        assert!(matches!(
            file.generate_subs(text_id, uid(9), &one, None),
            Err(TimelineError::ClipSourceWindow(found)) if found == text_id
        ));
        assert_eq!(file.tracks.len(), 1);
    }
}
