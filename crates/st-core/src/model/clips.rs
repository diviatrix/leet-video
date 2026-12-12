use super::timeline::PROJECT_SCHEMA_VERSION;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Crop {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Clip {
    pub id: Uuid,
    pub name: String,
    #[serde(rename = "in")]
    pub in_point: f64,
    #[serde(rename = "out")]
    pub out_point: f64,
    #[serde(default)]
    pub crop: Option<Crop>,
    #[serde(default)]
    pub flag: Option<String>,
    #[serde(default)]
    pub audio: ClipAudio,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClipAudio {
    #[serde(default = "default_volume")]
    pub volume: f64,
    #[serde(default)]
    pub mute: bool,
    #[serde(default)]
    pub replace: Option<String>,
    #[serde(default)]
    pub duck: Option<ClipDuck>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClipDuck {
    #[serde(default = "default_duck_level")]
    pub level: f64,
    #[serde(default = "default_duck_window")]
    pub window: f64,
}

fn default_volume() -> f64 {
    1.0
}

fn default_duck_level() -> f64 {
    0.2
}

fn default_duck_window() -> f64 {
    3.0
}

impl Default for ClipAudio {
    fn default() -> Self {
        Self {
            volume: default_volume(),
            mute: false,
            replace: None,
            duck: None,
        }
    }
}

impl Default for ClipDuck {
    fn default() -> Self {
        Self {
            level: default_duck_level(),
            window: default_duck_window(),
        }
    }
}

impl ClipAudio {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

pub(crate) fn default_true() -> bool {
    true
}

impl Clip {
    pub fn new(name: impl Into<String>, in_point: f64, out_point: f64) -> Self {
        Self {
            id: Uuid::new_v4(),
            name: name.into(),
            in_point,
            out_point,
            crop: None,
            flag: None,
            audio: ClipAudio::default(),
            enabled: true,
        }
    }
    pub fn duration(&self) -> f64 {
        self.out_point - self.in_point
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClipsFile {
    pub version: u32,
    pub clips: Vec<Clip>,
}

impl Default for ClipsFile {
    fn default() -> Self {
        Self {
            version: PROJECT_SCHEMA_VERSION,
            clips: Vec::new(),
        }
    }
}
