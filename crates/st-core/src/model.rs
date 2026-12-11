use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;
pub const SCHEMA_VERSION: u32 = 1;
pub const PROJECT_SCHEMA_VERSION: u32 = 2;
pub const PROJECT_MANIFEST_VERSION: u32 = 1;
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObsConfig {
    pub host: String,
    pub port: u16,
    pub password: String,
}
impl Default for ObsConfig {
    fn default() -> Self {
        Self {
            host: "localhost".into(),
            port: 4455,
            password: String::new(),
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlagDef {
    pub id: String,
    pub name: String,
    pub emoji: String,
    pub hotkey: String,
}
pub const FLAG_SET_VERSION: u32 = 1;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AssetKind {
    Image,
    Audio,
    Video,
    Other,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssetItem {
    pub name: String,
    pub kind: AssetKind,
    pub size: u64,
}
pub const DEFAULT_FLAG_SET_JSON: &str = include_str!("../default-flags.json");
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FlagSetFile {
    pub version: u32,
    pub flags: Vec<FlagDef>,
}
impl FlagSetFile {
    pub fn from_flags(flags: Vec<FlagDef>) -> Self {
        Self {
            version: FLAG_SET_VERSION,
            flags,
        }
    }
    pub fn default_set() -> Self {
        serde_json::from_str(DEFAULT_FLAG_SET_JSON).expect("bundled default-flags.json must parse")
    }
    pub fn validate(&self) -> Result<(), String> {
        let mut ids = std::collections::HashSet::new();
        let mut hotkeys = std::collections::HashSet::new();
        for f in &self.flags {
            if f.id.is_empty()
                || !f
                    .id
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
            {
                return Err(format!("flag id must match [a-z0-9_-]+: {}", f.id));
            }
            if !ids.insert(f.id.clone()) {
                return Err(format!("duplicate flag id: {}", f.id));
            }
            let hotkey = f.hotkey.trim().to_lowercase();
            if !hotkey.is_empty() && !hotkeys.insert(hotkey) {
                return Err(format!("duplicate flag hotkey: {}", f.hotkey));
            }
        }
        Ok(())
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Codec {
    #[default]
    H264,
    H265,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Container {
    #[default]
    Mp4,
    Mkv,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum SubtitlePosition {
    #[default]
    Bottom,
    Top,
}
fn default_subtitle_size() -> u8 {
    5
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SubtitleConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_subtitle_size")]
    pub size: u8,
    #[serde(default)]
    pub position: SubtitlePosition,
}
impl Default for SubtitleConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            size: default_subtitle_size(),
            position: SubtitlePosition::default(),
        }
    }
}
impl SubtitleConfig {
    pub const MIN_SIZE: u8 = 2;
    pub const MAX_SIZE: u8 = 20;
    pub fn clamped_size(&self) -> u8 {
        self.size.clamp(Self::MIN_SIZE, Self::MAX_SIZE)
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExportConfig {
    pub dir: String,
    pub codec: Codec,
    pub quality: u8,
    pub container: Container,
    pub fast_copy: bool,
    #[serde(default)]
    pub subtitles: SubtitleConfig,
    #[serde(default)]
    pub watermark: WatermarkConfig,
    #[serde(default)]
    pub presets: Vec<ExportPreset>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WatermarkConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub image: String,
    #[serde(default = "default_wm_x")]
    pub x: f64,
    #[serde(default = "default_wm_y")]
    pub y: f64,
    #[serde(default = "default_wm_scale")]
    pub scale: f64,
    #[serde(default = "default_wm_opacity")]
    pub opacity: f64,
}
fn default_wm_x() -> f64 {
    0.8
}
fn default_wm_y() -> f64 {
    0.8
}
fn default_wm_scale() -> f64 {
    0.15
}
fn default_wm_opacity() -> f64 {
    0.8
}
impl Default for WatermarkConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            image: String::new(),
            x: default_wm_x(),
            y: default_wm_y(),
            scale: default_wm_scale(),
            opacity: default_wm_opacity(),
        }
    }
}
fn default_quality() -> u8 {
    100
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExportPreset {
    #[serde(default = "Uuid::new_v4")]
    pub id: Uuid,
    pub name: String,
    #[serde(default)]
    pub codec: Codec,
    #[serde(default = "default_quality")]
    pub quality: u8,
    #[serde(default)]
    pub container: Container,
    #[serde(default)]
    pub fast_copy: bool,
    #[serde(default)]
    pub subtitles: SubtitleConfig,
    #[serde(default)]
    pub default: bool,
}
impl Default for ExportConfig {
    fn default() -> Self {
        Self {
            dir: String::new(),
            codec: Codec::default(),
            quality: default_quality(),
            container: Container::default(),
            fast_copy: false,
            subtitles: SubtitleConfig::default(),
            watermark: WatermarkConfig::default(),
            presets: Vec::new(),
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ApmKeyProfile {
    #[default]
    Custom,
    Fps,
    Moba,
}
pub const APM_PRESET_FPS: &[&str] = &[
    "KeyW",
    "KeyA",
    "KeyS",
    "KeyD",
    "ControlLeft",
    "ControlRight",
    "ShiftLeft",
    "ShiftRight",
    "Space",
    "Tab",
    "KeyE",
    "KeyF",
    "Digit1",
    "Digit2",
    "Digit3",
    "Digit4",
    "Digit5",
    "Digit6",
];
pub const APM_PRESET_MOBA: &[&str] = &[
    "KeyQ",
    "KeyW",
    "KeyE",
    "KeyR",
    "KeyT",
    "KeyA",
    "KeyS",
    "KeyF",
    "KeyG",
    "AltLeft",
    "AltRight",
    "ControlLeft",
    "ControlRight",
    "Space",
    "Tab",
    "Digit1",
    "Digit2",
    "Digit3",
    "Digit4",
    "Digit5",
    "Digit6",
];
impl ApmKeyProfile {
    pub fn keys(self) -> Option<&'static [&'static str]> {
        match self {
            ApmKeyProfile::Custom => None,
            ApmKeyProfile::Fps => Some(APM_PRESET_FPS),
            ApmKeyProfile::Moba => Some(APM_PRESET_MOBA),
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApmConfig {
    pub keyboard: bool,
    pub mouse: bool,
    pub excluded_apps: Vec<String>,
    pub key_profile: ApmKeyProfile,
    pub keys: Vec<String>,
}
impl Default for ApmConfig {
    fn default() -> Self {
        Self {
            keyboard: true,
            mouse: true,
            excluded_apps: vec!["Telegram".into(), "Discord".into()],
            key_profile: ApmKeyProfile::Fps,
            keys: APM_PRESET_FPS.iter().map(|s| s.to_string()).collect(),
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct MicConfig {
    pub enabled: bool,
    pub device_id: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum TimelineStyle {
    #[default]
    Bars,
    Curve,
    Filled,
}
fn default_heat_opacity() -> u8 {
    100
}
fn default_color_flags() -> String {
    "#ef4444".into()
}
fn default_color_apm() -> String {
    "#38bdf8".into()
}
fn default_color_mic() -> String {
    "#fb923c".into()
}
fn default_color_dyn() -> String {
    "#a78bfa".into()
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum AudioSource {
    #[default]
    Microphone,
    Video,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimelineConfig {
    #[serde(default)]
    pub style: TimelineStyle,
    #[serde(default)]
    pub audio_source: AudioSource,
    #[serde(default = "default_heat_opacity")]
    pub opacity: u8,
    #[serde(default = "default_color_flags")]
    pub color_flags: String,
    #[serde(default = "default_color_apm")]
    pub color_apm: String,
    #[serde(default = "default_color_mic")]
    pub color_mic: String,
    #[serde(default = "default_color_dyn")]
    pub color_dyn: String,
}
impl Default for TimelineConfig {
    fn default() -> Self {
        Self {
            style: TimelineStyle::default(),
            audio_source: AudioSource::default(),
            opacity: default_heat_opacity(),
            color_flags: default_color_flags(),
            color_apm: default_color_apm(),
            color_mic: default_color_mic(),
            color_dyn: default_color_dyn(),
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ChatPlatform {
    #[default]
    Twitch,
    Youtube,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChatConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub platform: ChatPlatform,
    #[serde(default)]
    pub channel: String,
    #[serde(default = "default_chat_x")]
    pub x: f64,
    #[serde(default = "default_chat_y")]
    pub y: f64,
    #[serde(default = "default_chat_w")]
    pub w: f64,
    #[serde(default = "default_chat_h")]
    pub h: f64,
    #[serde(default = "default_chat_opacity")]
    pub opacity: f64,
}
impl Default for ChatConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            platform: ChatPlatform::default(),
            channel: String::new(),
            x: default_chat_x(),
            y: default_chat_y(),
            w: default_chat_w(),
            h: default_chat_h(),
            opacity: default_chat_opacity(),
        }
    }
}
fn default_chat_x() -> f64 {
    0.02
}
fn default_chat_y() -> f64 {
    0.05
}
fn default_chat_w() -> f64 {
    0.22
}
fn default_chat_h() -> f64 {
    0.5
}
fn default_chat_opacity() -> f64 {
    1.0
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum DynamicMode {
    Keyframes,
    #[default]
    EveryNth,
}
fn default_stride() -> u32 {
    12
}
fn default_matrix_size() -> u32 {
    16
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DynamicConfig {
    pub auto: bool,
    #[serde(default)]
    pub mode: DynamicMode,
    #[serde(default = "default_stride")]
    pub stride: u32,
    #[serde(default = "default_matrix_size")]
    pub matrix_size: u32,
}
impl Default for DynamicConfig {
    fn default() -> Self {
        Self {
            auto: true,
            mode: DynamicMode::default(),
            stride: default_stride(),
            matrix_size: default_matrix_size(),
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DepsConfig {
    pub ffmpeg_prompt: bool,
}
impl Default for DepsConfig {
    fn default() -> Self {
        Self {
            ffmpeg_prompt: true,
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    En,
    Ru,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UiConfig {
    pub language: Language,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum CloseBehavior {
    #[default]
    HideToTray,
    Close,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct WindowConfig {
    #[serde(default)]
    pub close_behavior: CloseBehavior,
}
impl Default for UiConfig {
    fn default() -> Self {
        Self {
            language: Language::En,
        }
    }
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AiProvider {
    #[default]
    None,
    Openai,
    Claude,
    OpenRouter,
    Ollama,
    Custom,
}
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AiConfig {
    #[serde(default)]
    pub provider: AiProvider,
    #[serde(default)]
    pub base_url: String,
    #[serde(default)]
    pub api_key: String,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub transcribe_model: String,
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SttEngine {
    #[default]
    None,
    Local,
    Ai,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SttConfig {
    #[serde(default)]
    pub engine: SttEngine,
    #[serde(default)]
    pub model: String,
    #[serde(default = "default_stt_language")]
    pub language: String,
    #[serde(default = "default_pause_secs")]
    pub pause_secs: f64,
}

impl Default for SttConfig {
    fn default() -> Self {
        Self {
            engine: SttEngine::None,
            model: "base".into(),
            language: default_stt_language(),
            pause_secs: default_pause_secs(),
        }
    }
}

fn default_stt_language() -> String {
    "auto".into()
}

fn default_pause_secs() -> f64 {
    1.2
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DataConfig {
    #[serde(default)]
    pub dir: String,
    #[serde(default = "default_true")]
    pub same_as_records: bool,
}

impl Default for DataConfig {
    fn default() -> Self {
        Self {
            dir: String::new(),
            same_as_records: true,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UpdateChannel {
    #[default]
    Release,
    Beta,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct UpdateConfig {
    #[serde(default)]
    pub channel: UpdateChannel,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Config {
    pub version: u32,
    pub obs: ObsConfig,
    pub flags: Vec<FlagDef>,
    pub export: ExportConfig,
    #[serde(default)]
    pub apm: ApmConfig,
    #[serde(default)]
    pub mic: MicConfig,
    #[serde(default)]
    pub dynamic: DynamicConfig,
    #[serde(default)]
    pub deps: DepsConfig,
    #[serde(default)]
    pub ui: UiConfig,
    #[serde(default)]
    pub window: WindowConfig,
    #[serde(default)]
    pub timeline: TimelineConfig,
    #[serde(default)]
    pub chat: ChatConfig,
    #[serde(default)]
    pub ai: AiConfig,
    #[serde(default)]
    pub stt: SttConfig,
    #[serde(default)]
    pub data: DataConfig,
    #[serde(default)]
    pub update: UpdateConfig,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            version: SCHEMA_VERSION,
            obs: ObsConfig::default(),
            flags: FlagSetFile::default_set().flags,
            export: ExportConfig::default(),
            apm: ApmConfig::default(),
            mic: MicConfig::default(),
            dynamic: DynamicConfig::default(),
            deps: DepsConfig::default(),
            ui: UiConfig::default(),
            window: WindowConfig::default(),
            timeline: TimelineConfig::default(),
            chat: ChatConfig::default(),
            ai: AiConfig::default(),
            stt: SttConfig::default(),
            data: DataConfig::default(),
            update: UpdateConfig::default(),
        }
    }
}
impl Config {
    pub fn flag(&self, id: &str) -> Option<&FlagDef> {
        self.flags.iter().find(|f| f.id == id)
    }
}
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
    pub tracks: Vec<Track>,
}
impl TracksFile {
    pub fn primary(name: impl Into<String>, video_file: impl Into<String>) -> Self {
        Self {
            version: TRACKS_VERSION,
            tracks: vec![Track::new(name, TrackKind::Video, video_file)],
        }
    }
    pub fn validate(&self, primary_id: Option<Uuid>) -> Result<(), String> {
        if self.tracks.is_empty() {
            return Err("tracks: the list is empty".into());
        }
        if self.tracks[0].kind != TrackKind::Video {
            return Err("tracks: the first track must be the primary video track".into());
        }
        if self.tracks[0].muted {
            return Err("tracks: the primary track cannot be muted".into());
        }
        if let Some(primary_id) = primary_id {
            if self.tracks[0].id != primary_id {
                return Err("tracks: the primary track cannot be replaced".into());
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
    pub fn remove_marker(&mut self, id: Uuid) -> bool {
        let before = self.markers.len();
        self.markers.retain(|m| m.id != id);
        self.markers.len() != before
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
fn default_true() -> bool {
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
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn marker_insert_keeps_sorted_order() {
        let mut tl = Timeline::new(SourceInfo {
            kind: SourceKind::Recording,
            video_file: Some("v.mkv".into()),
            stream_started_at: None,
            recording_started_at: None,
        });
        tl.add_marker(Marker::new(10.0, "a"));
        tl.add_marker(Marker::new(30.0, "b"));
        tl.add_marker(Marker::new(20.0, "c"));
        let ts: Vec<f64> = tl.markers.iter().map(|m| m.t).collect();
        assert_eq!(ts, vec![10.0, 20.0, 30.0]);
    }
    #[test]
    fn upsert_moves_marker_on_t_change() {
        let mut tl = Timeline::new(SourceInfo {
            kind: SourceKind::Recording,
            video_file: None,
            stream_started_at: None,
            recording_started_at: None,
        });
        let mut m = Marker::new(5.0, "a");
        let id = m.id;
        tl.add_marker(m.clone());
        tl.add_marker(Marker::new(15.0, "b"));
        m.t = 25.0;
        tl.upsert_marker(m);
        assert_eq!(tl.markers.len(), 2);
        assert_eq!(tl.markers[1].id, id);
        assert_eq!(tl.markers[1].t, 25.0);
    }
    #[test]
    fn merge_keeps_tracker_additions_and_editor_edits() {
        let source = SourceInfo {
            kind: SourceKind::Recording,
            video_file: None,
            stream_started_at: None,
            recording_started_at: None,
        };
        let m_seen = Marker::new(1.0, "a");
        let m_deleted = Marker::new(2.0, "b");
        let m_new = Marker::new(3.0, "c");
        let known: std::collections::HashSet<Uuid> =
            [m_seen.id, m_deleted.id].into_iter().collect();
        let mut editor = Timeline::new(source.clone());
        let mut edited = m_seen.clone();
        edited.t = 100.0;
        editor.upsert_marker(edited);
        let mut disk = Timeline::new(source);
        disk.add_marker(m_seen.clone());
        disk.add_marker(m_deleted.clone());
        disk.add_marker(m_new.clone());
        let merged = merge_timeline_on_save(&editor, Some(disk), &known);
        let ids: Vec<Uuid> = merged.markers.iter().map(|m| m.id).collect();
        assert_eq!(ids.len(), 2);
        assert!(ids.contains(&m_seen.id));
        assert!(ids.contains(&m_new.id));
        assert!(!ids.contains(&m_deleted.id));
        assert_eq!(merged.markers[0].t, 3.0);
        assert_eq!(merged.markers[1].t, 100.0);
    }
    #[test]
    fn merge_keeps_tracker_apm_samples() {
        let source = SourceInfo {
            kind: SourceKind::Recording,
            video_file: None,
            stream_started_at: None,
            recording_started_at: None,
        };
        let mut editor = Timeline::new(source.clone());
        editor.upsert_apm(ApmSample { t: 10.0, n: 2 });
        editor.upsert_apm(ApmSample { t: 30.0, n: 7 });
        let mut disk = Timeline::new(source);
        disk.upsert_apm(ApmSample { t: 10.0, n: 5 });
        disk.upsert_apm(ApmSample { t: 20.0, n: 1 });
        let merged = merge_timeline_on_save(&editor, Some(disk), &std::collections::HashSet::new());
        assert_eq!(
            merged.apm,
            vec![
                ApmSample { t: 10.0, n: 5 },
                ApmSample { t: 20.0, n: 1 },
                ApmSample { t: 30.0, n: 7 },
            ]
        );
    }
    #[test]
    fn upsert_apm_replaces_by_t_and_keeps_sorted() {
        let mut tl = Timeline::new(SourceInfo {
            kind: SourceKind::Stream,
            video_file: None,
            stream_started_at: None,
            recording_started_at: None,
        });
        tl.upsert_apm(ApmSample { t: 2.0, n: 1 });
        tl.upsert_apm(ApmSample { t: 1.0, n: 3 });
        tl.upsert_apm(ApmSample { t: 2.0, n: 9 });
        assert_eq!(
            tl.apm,
            vec![ApmSample { t: 1.0, n: 3 }, ApmSample { t: 2.0, n: 9 }]
        );
    }
    #[test]
    fn merge_keeps_tracker_mic_samples() {
        let source = SourceInfo {
            kind: SourceKind::Recording,
            video_file: None,
            stream_started_at: None,
            recording_started_at: None,
        };
        let mut editor = Timeline::new(source.clone());
        editor.upsert_mic(MicSample { t: 10.0, l: 0.3 });
        editor.upsert_mic(MicSample { t: 30.0, l: 0.9 });
        let mut disk = Timeline::new(source);
        disk.upsert_mic(MicSample { t: 10.0, l: 0.5 });
        disk.upsert_mic(MicSample { t: 20.0, l: 0.1 });
        let merged = merge_timeline_on_save(&editor, Some(disk), &std::collections::HashSet::new());
        assert_eq!(merged.mic.len(), 3);
        assert_eq!(merged.mic[0].t, 10.0);
        assert_eq!(merged.mic[0].l, 0.5);
        assert_eq!(merged.mic[1].t, 20.0);
        assert_eq!(merged.mic[2].t, 30.0);
        assert_eq!(merged.mic[2].l, 0.9);
    }
    #[test]
    fn upsert_mic_replaces_by_t_and_keeps_sorted() {
        let mut tl = Timeline::new(SourceInfo {
            kind: SourceKind::Stream,
            video_file: None,
            stream_started_at: None,
            recording_started_at: None,
        });
        tl.upsert_mic(MicSample { t: 2.0, l: 0.2 });
        tl.upsert_mic(MicSample { t: 1.0, l: 0.7 });
        tl.upsert_mic(MicSample { t: 2.0, l: 0.8 });
        assert_eq!(tl.mic.len(), 2);
        assert_eq!(tl.mic[0].t, 1.0);
        assert_eq!(tl.mic[1].l, 0.8);
    }
    #[test]
    fn timeline_serde_matches_schema_doc() {
        let json = r#"{
          "version": 1,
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
        let tl: Timeline = serde_json::from_str(json).unwrap();
        assert_eq!(tl.version, 1);
        assert_eq!(tl.source.kind, SourceKind::Recording);
        assert_eq!(tl.markers[0].t, 123.456);
        assert_eq!(tl.markers[0].flag, "kill");
        assert_eq!(
            tl.apm,
            vec![ApmSample { t: 123.0, n: 4 }, ApmSample { t: 124.0, n: 11 }]
        );
        assert_eq!(
            tl.mic,
            vec![
                MicSample { t: 123.0, l: 0.21 },
                MicSample { t: 124.0, l: 0.64 }
            ]
        );
        let back: Timeline = serde_json::from_str(&serde_json::to_string(&tl).unwrap()).unwrap();
        assert_eq!(tl, back);
    }
    #[test]
    fn clips_serde_uses_in_out_keys() {
        let json = r#"{
          "version": 1,
          "clips": [
            {
              "id": "b2c1d4e5-1111-4222-8333-444455556666",
              "name": "kill_moment",
              "in": 120.0,
              "out": 127.5,
              "crop": { "x": 100, "y": 0, "w": 720, "h": 1280 },
              "flag": "kill",
              "enabled": true
            }
          ]
        }"#;
        let cf: ClipsFile = serde_json::from_str(json).unwrap();
        assert_eq!(cf.clips[0].in_point, 120.0);
        assert_eq!(cf.clips[0].out_point, 127.5);
        assert_eq!(cf.clips[0].crop.unwrap().w, 720);
        let s = serde_json::to_string(&cf).unwrap();
        assert!(s.contains("\"in\":120.0") || s.contains("\"in\":120"));
    }
    #[test]
    fn unknown_fields_are_tolerated() {
        let json = r#"{
          "version": 1,
          "created": "2025-06-11T20:30:00Z",
          "source": { "kind": "stream" },
          "markers": [],
          "future_field": true
        }"#;
        let tl: Timeline = serde_json::from_str(json).unwrap();
        assert_eq!(tl.source.kind, SourceKind::Stream);
        assert!(tl.source.video_file.is_none());
    }
    #[test]
    fn default_flag_set_is_valid() {
        let set = FlagSetFile::default_set();
        set.validate().unwrap();
        assert_eq!(set.version, FLAG_SET_VERSION);
        let ids: std::collections::HashSet<_> = set.flags.iter().map(|f| f.id.as_str()).collect();
        for expected in ["mark", "highlight", "funny", "fail"] {
            assert!(ids.contains(expected), "missing default flag: {expected}");
        }
    }
    #[test]
    fn flag_set_file_serde_roundtrip() {
        let json = r#"{
          "version": 1,
          "flags": [
            { "id": "kill", "name": "Kill", "emoji": "💀", "hotkey": "Ctrl+Alt+1" },
            { "id": "funny", "name": "Funny", "emoji": "😂", "hotkey": "" }
          ]
        }"#;
        let set: FlagSetFile = serde_json::from_str(json).unwrap();
        set.validate().unwrap();
        let s = serde_json::to_string_pretty(&set).unwrap();
        let back: FlagSetFile = serde_json::from_str(&s).unwrap();
        assert_eq!(set, back);
    }
    #[test]
    fn flag_set_file_rejects_invalid_entries() {
        let missing_flags: Result<FlagSetFile, _> = serde_json::from_str(r#"{ "version": 1 }"#);
        assert!(missing_flags.is_err());
        let bad_id: FlagSetFile = serde_json::from_str(
            r#"{ "version": 1, "flags": [ { "id": "Bad Id", "name": "X", "emoji": "⭐", "hotkey": "" } ] }"#,
        )
        .unwrap();
        assert!(bad_id.validate().is_err());
        let dup_ids: FlagSetFile = serde_json::from_str(
            r#"{ "version": 1, "flags": [
              { "id": "x", "name": "X", "emoji": "⭐", "hotkey": "Ctrl+Alt+1" },
              { "id": "x", "name": "Y", "emoji": "🔥", "hotkey": "Ctrl+Alt+2" }
            ] }"#,
        )
        .unwrap();
        assert!(dup_ids.validate().is_err());
        let dup_hotkeys: FlagSetFile = serde_json::from_str(
            r#"{ "version": 1, "flags": [
              { "id": "x", "name": "X", "emoji": "⭐", "hotkey": "Ctrl+Alt+1" },
              { "id": "y", "name": "Y", "emoji": "🔥", "hotkey": "ctrl+alt+1" }
            ] }"#,
        )
        .unwrap();
        assert!(dup_hotkeys.validate().is_err());
    }
    #[test]
    fn transcript_file_roundtrip_and_merge() {
        let mut tf = TranscriptFile::new("en".into());
        tf.push_chunk(
            0.0,
            vec![TranscriptSegment {
                start: 1.0,
                end: 2.0,
                text: " hi ".into(),
            }],
        );
        tf.push_chunk(
            600.0,
            vec![
                TranscriptSegment {
                    start: 5.0,
                    end: 6.0,
                    text: "b".into(),
                },
                TranscriptSegment {
                    start: 0.5,
                    end: 1.0,
                    text: "  ".into(),
                },
            ],
        );
        tf.finish();
        assert!(tf.finished);
        assert_eq!(tf.segments.len(), 2);
        assert_eq!(tf.segments[0].text, "hi");
        assert_eq!(tf.segments[0].start, 1.0);
        assert_eq!(tf.segments[1].start, 605.0);
        assert_eq!(tf.segments[1].end, 606.0);
        let json = serde_json::to_string_pretty(&tf).unwrap();
        let back: TranscriptFile = serde_json::from_str(&json).unwrap();
        assert_eq!(back, tf);
    }

    #[test]
    fn export_config_subtitles_serde_defaults() {
        let old =
            r#"{"dir":"/clips","codec":"h264","quality":80,"container":"mp4","fast_copy":true}"#;
        let cfg: ExportConfig = serde_json::from_str(old).unwrap();
        assert_eq!(cfg.quality, 80);
        assert!(!cfg.subtitles.enabled);
        assert_eq!(cfg.subtitles.size, 5);
        assert_eq!(cfg.subtitles.position, SubtitlePosition::Bottom);
        let new = r#"{"dir":"","codec":"h265","quality":50,"container":"mkv","fast_copy":false,"subtitles":{"enabled":true,"size":12,"position":"top"}}"#;
        let cfg: ExportConfig = serde_json::from_str(new).unwrap();
        assert!(cfg.subtitles.enabled);
        assert_eq!(cfg.subtitles.size, 12);
        assert_eq!(cfg.subtitles.position, SubtitlePosition::Top);
        let json = serde_json::to_string(&cfg).unwrap();
        let back: ExportConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(back, cfg);
        let partial = r#"{"dir":"","codec":"h264","quality":10,"container":"mp4","fast_copy":false,"subtitles":{"enabled":true}}"#;
        let cfg: ExportConfig = serde_json::from_str(partial).unwrap();
        assert_eq!(cfg.subtitles.size, 5);
        assert_eq!(cfg.subtitles.position, SubtitlePosition::Bottom);
    }

    #[test]
    fn subtitle_size_clamps() {
        let mut s = SubtitleConfig {
            size: 1,
            ..Default::default()
        };
        assert_eq!(s.clamped_size(), SubtitleConfig::MIN_SIZE);
        s.size = 200;
        assert_eq!(s.clamped_size(), SubtitleConfig::MAX_SIZE);
        s.size = 7;
        assert_eq!(s.clamped_size(), 7);
    }

    #[test]
    fn tracks_validate_locks_primary() {
        let mut tf = TracksFile::primary("v.mkv", "v.mkv");
        let pid = tf.tracks[0].id;
        assert!(tf.validate(Some(pid)).is_ok());
        tf.tracks[0].muted = true;
        assert!(tf.validate(Some(pid)).is_err());
        tf.tracks[0].muted = false;
        tf.tracks
            .push(Track::new("music", TrackKind::Audio, "m.mp3"));
        assert!(tf.validate(Some(pid)).is_ok());
        let dup = tf.tracks[1].clone();
        tf.tracks.push(dup);
        assert!(tf.validate(Some(pid)).is_err());
        tf.tracks.remove(2);
        tf.tracks.remove(0);
        assert!(tf.validate(Some(pid)).is_err());
        let replaced = TracksFile::primary("v.mkv", "v.mkv");
        assert!(replaced.validate(Some(Uuid::new_v4())).is_err());
        let mut not_video = TracksFile::primary("v.mkv", "v.mkv");
        not_video.tracks[0].kind = TrackKind::Audio;
        assert!(not_video.validate(None).is_err());
    }
    #[test]
    fn track_crop_serde_defaults() {
        let old = r#"{"id":"0b0f4a6e-8c4c-4f2a-9d5e-1f6a7b8c9d0e","name":"cam","kind":"video","file":"cam.mp4","muted":false}"#;
        let track: Track = serde_json::from_str(old).unwrap();
        assert_eq!(track.crop, None);
        let new = r#"{"id":"0b0f4a6e-8c4c-4f2a-9d5e-1f6a7b8c9d0e","name":"cam","kind":"video","file":"cam.mp4","muted":true,"crop":{"x":1,"y":2,"w":3,"h":4}}"#;
        let track: Track = serde_json::from_str(new).unwrap();
        assert_eq!(
            track.crop,
            Some(Crop {
                x: 1,
                y: 2,
                w: 3,
                h: 4
            })
        );
    }
    #[test]
    fn loudness_file_freshness() {
        let tmp = tempfile::tempdir().unwrap();
        let media = tmp.path().join("m.mp3");
        std::fs::write(&media, b"abc").unwrap();
        let meta = std::fs::metadata(&media).unwrap();
        let mtime = meta
            .modified()
            .unwrap()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;
        let file = LoudnessFile::new(vec![MicSample { t: 0.0, l: 0.5 }], meta.len(), mtime);
        assert!(file.is_fresh(&media));
        std::fs::write(&media, b"abcd").unwrap();
        assert!(!file.is_fresh(&media));
        assert!(!file.is_fresh(&tmp.path().join("missing.mp3")));
    }

    #[test]
    fn timeline_audio_source_serde_defaults() {
        let old = r##"{"style":"bars","opacity":80,"color_flags":"#f59e0b","color_apm":"#38bdf8","color_mic":"#fb923c","color_dyn":"#a78bfa"}"##;
        let cfg: TimelineConfig = serde_json::from_str(old).unwrap();
        assert_eq!(cfg.audio_source, AudioSource::Microphone);
        let new = r##"{"style":"curve","audio_source":"video","opacity":50,"color_flags":"#a","color_apm":"#b","color_mic":"#c","color_dyn":"#d"}"##;
        let cfg: TimelineConfig = serde_json::from_str(new).unwrap();
        assert_eq!(cfg.audio_source, AudioSource::Video);
        let json = serde_json::to_string(&cfg).unwrap();
        let back: TimelineConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(back, cfg);
    }
    #[test]
    fn track_items_serde_defaults_and_validate() {
        let old = r#"{"id":"4b2b46b8-1c60-4b01-9a15-9c5319b2ac13","name":"v","kind":"video","file":"a.mp4","muted":false,"crop":null}"#;
        let track: Track = serde_json::from_str(old).unwrap();
        assert!(track.items.is_empty());
        let json = r#"{"kind":"image","source":"assets/logo.png","start":1.0,"end":3.0}"#;
        let item: TrackItem = serde_json::from_str(json).unwrap();
        assert_eq!(item.kind, ItemKind::Image);
        assert!((item.w - 0.3).abs() < f64::EPSILON);
        assert!((item.opacity - 1.0).abs() < f64::EPSILON);
        assert_eq!(item.color, "#ffffff");
        assert!((item.volume - 1.0).abs() < f32::EPSILON);
        item.validate().unwrap();
        let bad = TrackItem {
            end: 1.0,
            ..item.clone()
        };
        assert!(bad.validate().is_err());
        let empty_text = TrackItem {
            kind: ItemKind::Text,
            source: String::new(),
            text: " ".into(),
            ..item.clone()
        };
        assert!(empty_text.validate().is_err());
        let loud = TrackItem {
            volume: 3.0,
            ..item.clone()
        };
        assert!(loud.validate().unwrap_err().contains("volume"));
        let sound = TrackItem::new(ItemKind::Audio, "assets/sfx.mp3", "", 1.0, 3.0);
        sound.validate().unwrap();
        let empty_source = TrackItem {
            source: String::new(),
            ..sound.clone()
        };
        assert!(empty_source.validate().is_err());
        let file: TracksFile = serde_json::from_str(
            r#"{"version":1,"tracks":[{"id":"11111111-1111-1111-1111-111111111111","name":"v","kind":"video","file":"v.mp4","muted":false,"crop":null}]}"#,
        )
        .unwrap();
        let mut with_audio = file.clone();
        with_audio
            .tracks
            .push(Track::new("a", TrackKind::Audio, "a.mp3"));
        with_audio.tracks[1].items.push(item.clone());
        assert!(with_audio.validate(None).unwrap_err().contains("video"));
        with_audio.tracks[1].items = vec![sound.clone()];
        with_audio.validate(None).unwrap();
        let mut sound_on_video = file;
        sound_on_video.tracks[0].items.push(sound);
        assert!(sound_on_video.validate(None).unwrap_err().contains("audio"));
    }
    #[test]
    fn clip_audio_serde_defaults() {
        let old = r#"{"id":"4b2b46b8-1c60-4b01-9a15-9c5319b2ac13","name":"kill","in":120.0,"out":127.5,"flag":null,"enabled":true}"#;
        let clip: Clip = serde_json::from_str(old).unwrap();
        assert!(clip.audio.is_default());
        let mut clip = Clip::new("c", 0.0, 5.0);
        clip.audio = ClipAudio {
            volume: 0.5,
            mute: false,
            replace: Some("/m/take2.wav".into()),
            duck: Some(ClipDuck {
                level: 0.1,
                window: 2.0,
            }),
        };
        assert!(!clip.audio.is_default());
        let json = serde_json::to_string(&clip).unwrap();
        let back: Clip = serde_json::from_str(&json).unwrap();
        assert_eq!(back.audio, clip.audio);
        assert_eq!(back.audio.duck.as_ref().unwrap().window, 2.0);
    }
    #[test]
    fn export_watermark_serde_defaults() {
        let old = r#"{"dir":"","codec":"h264","quality":100,"container":"mp4","fast_copy":false}"#;
        let cfg: ExportConfig = serde_json::from_str(old).unwrap();
        assert!(!cfg.watermark.enabled);
        assert!((cfg.watermark.x - 0.8).abs() < f64::EPSILON);
        assert!((cfg.watermark.scale - 0.15).abs() < f64::EPSILON);
        let wm = WatermarkConfig {
            enabled: true,
            image: "/img/logo.png".into(),
            x: 0.1,
            y: 0.2,
            scale: 0.3,
            opacity: 0.4,
        };
        let full = ExportConfig {
            watermark: wm,
            ..ExportConfig::default()
        };
        let json = serde_json::to_string(&full).unwrap();
        let back: ExportConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(back.watermark, full.watermark);
    }
    #[test]
    fn export_presets_serde_defaults() {
        let old = r#"{"dir":"","codec":"h264","quality":100,"container":"mp4","fast_copy":false}"#;
        let cfg: ExportConfig = serde_json::from_str(old).unwrap();
        assert!(cfg.presets.is_empty());
        let preset = ExportPreset {
            id: Uuid::new_v4(),
            name: "web".into(),
            codec: Codec::H265,
            quality: 80,
            container: Container::Mkv,
            fast_copy: true,
            subtitles: SubtitleConfig::default(),
            default: true,
        };
        let full = ExportConfig {
            presets: vec![preset],
            ..ExportConfig::default()
        };
        let json = serde_json::to_string(&full).unwrap();
        let back: ExportConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(back.presets, full.presets);
        assert!(back.presets[0].default);
    }
    #[test]
    fn chat_config_serde_defaults() {
        let back: ChatConfig = serde_json::from_str("{}").unwrap();
        assert!(!back.enabled);
        assert_eq!(back.platform, ChatPlatform::Twitch);
        assert!(back.channel.is_empty());
        assert!((back.w - 0.22).abs() < f64::EPSILON);
        assert!((back.opacity - 1.0).abs() < f64::EPSILON);
        let cfg = ChatConfig {
            enabled: true,
            platform: ChatPlatform::Youtube,
            channel: "video-id".into(),
            x: 0.5,
            y: 0.1,
            w: 0.3,
            h: 0.4,
            opacity: 0.8,
        };
        let json = serde_json::to_string(&cfg).unwrap();
        assert_eq!(serde_json::from_str::<ChatConfig>(&json).unwrap(), cfg);
    }
    #[test]
    fn transcript_file_progress_fields_default() {
        let mut tf = TranscriptFile::new("en".into());
        assert!(!tf.finished);
        assert_eq!(tf.transcribed_secs, 0.0);
        tf.transcribed_secs = 600.0;
        let json = serde_json::to_string_pretty(&tf).unwrap();
        let back: TranscriptFile = serde_json::from_str(&json).unwrap();
        assert_eq!(back.transcribed_secs, 600.0);
        let old: TranscriptFile =
            serde_json::from_str(r#"{ "version": 1, "segments": [] }"#).unwrap();
        assert!(!old.finished);
        assert_eq!(old.transcribed_secs, 0.0);
    }

    #[test]
    fn config_serde_roundtrip() {
        let cfg = Config::default();
        assert!(cfg.dynamic.auto);
        assert!(cfg.deps.ffmpeg_prompt);
        let s = serde_json::to_string_pretty(&cfg).unwrap();
        let back: Config = serde_json::from_str(&s).unwrap();
        assert_eq!(cfg, back);
        assert_eq!(cfg.flag("mark").unwrap().hotkey, "Ctrl+Alt+1");
    }
    #[test]
    fn config_without_data_gets_defaults() {
        let mut json = serde_json::to_value(Config::default()).unwrap();
        let obj = json.as_object_mut().unwrap();
        obj.remove("data");
        let cfg: Config = serde_json::from_value(json).unwrap();
        assert_eq!(cfg.data, DataConfig::default());
        assert!(cfg.data.same_as_records);
        assert!(cfg.data.dir.is_empty());
    }

    #[test]
    fn config_without_stt_gets_defaults() {
        let mut json = serde_json::to_value(Config::default()).unwrap();
        let obj = json.as_object_mut().unwrap();
        obj.remove("stt");
        let cfg: Config = serde_json::from_value(json).unwrap();
        assert_eq!(cfg.stt, SttConfig::default());
        assert_eq!(cfg.stt.engine, SttEngine::None);
        assert_eq!(cfg.stt.model, "base");
    }

    #[test]
    fn stt_config_serde_roundtrip() {
        let cfg = Config {
            stt: SttConfig {
                engine: SttEngine::Local,
                model: "small.en".into(),
                language: "ru".into(),
                pause_secs: 2.5,
            },
            ..Config::default()
        };
        let json = serde_json::to_string(&cfg).unwrap();
        assert!(json.contains("\"engine\":\"local\""));
        let back: Config = serde_json::from_str(&json).unwrap();
        assert_eq!(back, cfg);
    }

    #[test]
    fn config_without_ai_gets_defaults() {
        let json = serde_json::json!({
            "version": 1,
            "obs": {"host": "localhost", "port": 4455, "password": "x"},
            "flags": [],
            "export": {"dir": "", "codec": "h264", "quality": 100, "container": "mp4", "fast_copy": false}
        });
        let cfg: Config = serde_json::from_value(json).unwrap();
        assert_eq!(cfg.ai, AiConfig::default());
        assert_eq!(cfg.ai.provider, AiProvider::None);
        assert_eq!(
            serde_json::to_value(&cfg).unwrap()["ai"]["provider"],
            "none"
        );
    }
    #[test]
    fn config_without_apm_gets_defaults() {
        let json = r#"{
          "version": 1,
          "obs": { "host": "localhost", "port": 4455, "password": "" },
          "flags": [],
          "export": { "dir": "", "codec": "h264", "quality": 100, "container": "mp4", "fast_copy": false }
        }"#;
        let cfg: Config = serde_json::from_str(json).unwrap();
        assert_eq!(cfg.apm, ApmConfig::default());
        assert!(cfg.apm.keyboard && cfg.apm.mouse);
        assert_eq!(cfg.apm.excluded_apps, vec!["Telegram", "Discord"]);
        assert_eq!(cfg.apm.key_profile, ApmKeyProfile::Fps);
        assert!(cfg.apm.keys.contains(&"KeyW".to_string()));
    }
    #[test]
    fn apm_presets_match_profiles() {
        assert_eq!(ApmKeyProfile::Fps.keys().unwrap(), APM_PRESET_FPS);
        assert_eq!(ApmKeyProfile::Moba.keys().unwrap(), APM_PRESET_MOBA);
        assert!(ApmKeyProfile::Custom.keys().is_none());
    }
    #[test]
    fn update_config_defaults_and_roundtrip() {
        let json = r#"{
          "version": 1,
          "obs": { "host": "localhost", "port": 4455, "password": "" },
          "flags": [],
          "export": { "dir": "", "codec": "h264", "quality": 100, "container": "mp4", "fast_copy": false }
        }"#;
        let cfg: Config = serde_json::from_str(json).unwrap();
        assert_eq!(cfg.update, UpdateConfig::default());
        assert_eq!(cfg.update.channel, UpdateChannel::Release);
        let mut cfg = cfg;
        cfg.update.channel = UpdateChannel::Beta;
        let text = serde_json::to_string(&cfg).unwrap();
        let back: Config = serde_json::from_str(&text).unwrap();
        assert_eq!(back.update.channel, UpdateChannel::Beta);
    }
    #[test]
    fn update_channel_parses_lowercase() {
        assert_eq!(
            serde_json::from_str::<UpdateChannel>(r#""beta""#).unwrap(),
            UpdateChannel::Beta
        );
        assert_eq!(
            serde_json::from_str::<UpdateChannel>(r#""release""#).unwrap(),
            UpdateChannel::Release
        );
        assert!(serde_json::from_str::<UpdateChannel>(r#""gamma""#).is_err());
    }
}
