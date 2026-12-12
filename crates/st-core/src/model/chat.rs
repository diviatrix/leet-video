use serde::{Deserialize, Serialize};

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
