use super::timeline::PROJECT_SCHEMA_VERSION;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HighlightItem {
    pub start: f64,
    pub end: f64,
    pub score: f32,
    #[serde(default)]
    pub reason: String,
    #[serde(default)]
    pub sources: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HighlightsFile {
    pub version: u32,
    pub generated_at: DateTime<Utc>,
    #[serde(default)]
    pub ai_used: bool,
    pub items: Vec<HighlightItem>,
}

impl HighlightsFile {
    pub fn new(items: Vec<HighlightItem>, ai_used: bool) -> Self {
        Self {
            version: PROJECT_SCHEMA_VERSION,
            generated_at: Utc::now(),
            ai_used,
            items,
        }
    }
}
