pub mod irc;
pub mod twitch;
pub mod youtube;

use serde::{Deserialize, Serialize};
use st_core::ChatPlatform;
use thiserror::Error;
use tokio::sync::mpsc;

pub const PLATFORM_TWITCH: &str = "twitch";
pub const PLATFORM_YOUTUBE: &str = "youtube";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatMessage {
    pub platform: String,
    pub author: String,
    pub color: String,
    pub text: String,
}

#[derive(Debug, Error)]
pub enum ChatError {
    #[error("chat connect failed: {0}")]
    Connect(String),
    #[error("chat connection timed out")]
    Timeout,
    #[error("chat protocol error: {0}")]
    Protocol(String),
    #[error("chat http error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("chat transport error: {0}")]
    Transport(String),
}

pub type Result<T> = std::result::Result<T, ChatError>;

pub async fn run_chat(
    platform: ChatPlatform,
    channel: String,
    out: mpsc::Sender<ChatMessage>,
) -> Result<()> {
    match platform {
        ChatPlatform::Twitch => twitch::run(channel, out).await,
        ChatPlatform::Youtube => youtube::run(channel, out).await,
    }
}
