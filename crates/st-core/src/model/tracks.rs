use super::clips::Crop;
use super::timeline::MicSample;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TrackKind {
    Video,
    Audio,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Track {
    pub id: Uuid,
    pub name: String,
    pub kind: TrackKind,
    #[serde(default)]
    pub file: String,
    #[serde(default)]
    pub muted: bool,
    #[serde(default)]
    pub crop: Option<Crop>,
    #[serde(default)]
    pub items: Vec<TrackItem>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ItemKind {
    #[default]
    Image,
    Text,
    #[serde(rename = "audio")]
    Audio,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrackItem {
    #[serde(default = "Uuid::new_v4")]
    pub id: Uuid,
    #[serde(default)]
    pub kind: ItemKind,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub text: String,
    pub start: f64,
    pub end: f64,
    #[serde(default = "default_item_x")]
    pub x: f64,
    #[serde(default = "default_item_y")]
    pub y: f64,
    #[serde(default = "default_item_w")]
    pub w: f64,
    #[serde(default = "default_item_opacity")]
    pub opacity: f64,
    #[serde(default = "default_item_size")]
    pub size: f64,
    #[serde(default = "default_item_color")]
    pub color: String,
    #[serde(default = "default_item_volume")]
    pub volume: f32,
}

fn default_item_x() -> f64 {
    0.05
}

fn default_item_y() -> f64 {
    0.05
}

fn default_item_w() -> f64 {
    0.3
}

fn default_item_opacity() -> f64 {
    1.0
}

fn default_item_size() -> f64 {
    0.08
}

fn default_item_color() -> String {
    "#ffffff".into()
}

fn default_item_volume() -> f32 {
    1.0
}

impl TrackItem {
    pub fn new(
        kind: ItemKind,
        source: impl Into<String>,
        text: impl Into<String>,
        start: f64,
        end: f64,
    ) -> Self {
        Self {
            id: Uuid::new_v4(),
            kind,
            source: source.into(),
            text: text.into(),
            start,
            end,
            x: default_item_x(),
            y: default_item_y(),
            w: default_item_w(),
            opacity: default_item_opacity(),
            size: default_item_size(),
            color: default_item_color(),
            volume: default_item_volume(),
        }
    }
    pub fn validate(&self) -> Result<(), String> {
        if self.end <= self.start {
            return Err("overlay item: end must be greater than start".into());
        }
        if self.start < 0.0 {
            return Err("overlay item: start must be >= 0".into());
        }
        for (name, v, min, max) in [
            ("x", self.x, 0.0, 1.0),
            ("y", self.y, 0.0, 1.0),
            ("w", self.w, 0.0, 1.0),
            ("opacity", self.opacity, 0.0, 1.0),
            ("size", self.size, 0.0, 1.0),
            ("volume", f64::from(self.volume), 0.0, 2.0),
        ] {
            if !(min..=max).contains(&v) {
                return Err(format!("overlay item: {name} must be in {min}..={max}"));
            }
        }
        match self.kind {
            ItemKind::Image | ItemKind::Audio if self.source.trim().is_empty() => {
                return Err("overlay item: source is empty".into());
            }
            ItemKind::Text if self.text.trim().is_empty() => {
                return Err("overlay item: text is empty".into());
            }
            _ => {}
        }
        Ok(())
    }
}

impl Track {
    pub fn new(name: impl Into<String>, kind: TrackKind, file: impl Into<String>) -> Self {
        Self {
            id: Uuid::new_v4(),
            name: name.into(),
            kind,
            file: file.into(),
            muted: false,
            crop: None,
            items: Vec::new(),
        }
    }
}

pub const TRACKS_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TracksFile {
    pub version: u32,
    #[serde(default)]
    pub primary: Option<Uuid>,
    pub tracks: Vec<Track>,
}

impl TracksFile {
    pub fn primary(name: impl Into<String>, video_file: impl Into<String>) -> Self {
        let track = Track::new(name, TrackKind::Video, video_file);
        Self {
            version: TRACKS_VERSION,
            primary: Some(track.id),
            tracks: vec![track],
        }
    }
    pub fn primary_id(&self) -> Option<Uuid> {
        self.primary.or_else(|| {
            self.tracks
                .iter()
                .find(|t| t.kind == TrackKind::Video)
                .or_else(|| self.tracks.first())
                .map(|t| t.id)
        })
    }
    pub fn validate(&self, primary_id: Option<Uuid>) -> Result<(), String> {
        if self.tracks.is_empty() {
            return Err("tracks: the list is empty".into());
        }
        if let Some(primary_id) = primary_id {
            let primary = self
                .tracks
                .iter()
                .find(|t| t.id == primary_id)
                .ok_or_else(|| "tracks: the primary track is missing".to_string())?;
            if primary.muted {
                return Err("tracks: the primary track cannot be muted".into());
            }
        }
        let mut seen = std::collections::HashSet::new();
        for track in &self.tracks {
            if !seen.insert(track.id) {
                return Err("tracks: duplicate track id".into());
            }
            for item in &track.items {
                item.validate()?;
                match item.kind {
                    ItemKind::Image | ItemKind::Text if track.kind != TrackKind::Video => {
                        return Err("tracks: overlay items are only allowed on video tracks".into());
                    }
                    ItemKind::Audio if track.kind != TrackKind::Audio => {
                        return Err("tracks: sound items are only allowed on audio tracks".into());
                    }
                    _ => {}
                }
            }
        }
        Ok(())
    }
}

pub const LOUDNESS_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LoudnessFile {
    pub version: u32,
    pub source_size: u64,
    pub source_mtime: i64,
    pub samples: Vec<MicSample>,
}

impl LoudnessFile {
    pub fn new(samples: Vec<MicSample>, source_size: u64, source_mtime: i64) -> Self {
        Self {
            version: LOUDNESS_VERSION,
            source_size,
            source_mtime,
            samples,
        }
    }
    pub fn is_fresh(&self, media: &std::path::Path) -> bool {
        let Ok(meta) = std::fs::metadata(media) else {
            return false;
        };
        let mtime = meta
            .modified()
            .ok()
            .and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        meta.len() == self.source_size && mtime == self.source_mtime
    }
}
