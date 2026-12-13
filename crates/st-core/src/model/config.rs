use super::chat::ChatConfig;
use super::clips::default_true;
use serde::{Deserialize, Serialize};

pub const SCHEMA_VERSION: u32 = 1;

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
    pub path: String,
}

pub const DEFAULT_FLAG_SET_JSON: &str = include_str!("../../default-flags.json");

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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct HotkeysConfig {
    #[serde(default)]
    pub chat_overlay: String,
    #[serde(default)]
    pub stream: String,
    #[serde(default)]
    pub record: String,
    #[serde(default)]
    pub both: String,
}

fn default_mcp_enabled() -> bool {
    true
}

fn default_mcp_port() -> u16 {
    3210
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct McpConfig {
    #[serde(default = "default_mcp_enabled")]
    pub enabled: bool,
    #[serde(default = "default_mcp_port")]
    pub port: u16,
}

impl Default for McpConfig {
    fn default() -> Self {
        Self {
            enabled: default_mcp_enabled(),
            port: default_mcp_port(),
        }
    }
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
    #[serde(default)]
    pub hotkeys: HotkeysConfig,
    #[serde(default)]
    pub mcp: McpConfig,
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
            hotkeys: HotkeysConfig::default(),
            mcp: McpConfig::default(),
        }
    }
}

impl Config {
    pub fn flag(&self, id: &str) -> Option<&FlagDef> {
        self.flags.iter().find(|f| f.id == id)
    }
}
