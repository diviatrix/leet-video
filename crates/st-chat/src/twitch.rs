use crate::irc;
use crate::{ChatError, ChatMessage, Result, PLATFORM_TWITCH};
use futures_util::{SinkExt, StreamExt};
use std::time::Duration;
use tokio::sync::mpsc;
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{connect_async, MaybeTlsStream, WebSocketStream};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const URL: &str = "wss://irc-ws.chat.twitch.tv:443";

type WsStream = WebSocketStream<MaybeTlsStream<tokio::net::TcpStream>>;

async fn send(
    tx: &mut futures_util::stream::SplitSink<WsStream, Message>,
    line: &str,
) -> Result<()> {
    tx.send(Message::Text(line.into()))
        .await
        .map_err(|e| ChatError::Transport(e.to_string()))
}

pub async fn run(channel: String, out: mpsc::Sender<ChatMessage>) -> Result<()> {
    let channel = channel.trim().trim_start_matches('#').to_lowercase();
    if channel.is_empty() {
        return Err(ChatError::Protocol("empty twitch channel".into()));
    }
    let (ws, _) = timeout(CONNECT_TIMEOUT, connect_async(URL))
        .await
        .map_err(|_| ChatError::Timeout)?
        .map_err(|e| ChatError::Connect(e.to_string()))?;
    let (mut tx, mut rx) = ws.split();
    send(&mut tx, "CAP REQ :twitch.tv/tags\r\n").await?;
    let nick = format!("justinfan{}", 10000 + (std::process::id() % 80000));
    send(&mut tx, &format!("NICK {nick}\r\n")).await?;
    send(&mut tx, &format!("JOIN #{channel}\r\n")).await?;
    while let Some(frame) = rx.next().await {
        let frame = frame.map_err(|e| ChatError::Transport(e.to_string()))?;
        let Message::Text(text) = frame else {
            if matches!(frame, Message::Close(_)) {
                break;
            }
            continue;
        };
        for line in text.split('\n') {
            let line = line.trim_end_matches('\r');
            if line.is_empty() {
                continue;
            }
            if line.starts_with("PING") {
                send(&mut tx, "PONG :tmi.twitch.tv\r\n").await?;
                continue;
            }
            let Some(msg) = irc::parse_line(line) else {
                continue;
            };
            if msg.command != "PRIVMSG" {
                continue;
            }
            let author = {
                let display = msg.tag("display-name");
                if display.is_empty() {
                    msg.nick.clone()
                } else {
                    display
                }
            };
            let chat = ChatMessage {
                platform: PLATFORM_TWITCH.into(),
                author,
                color: msg.tag("color"),
                text: msg.text,
            };
            if out.send(chat).await.is_err() {
                return Ok(());
            }
        }
    }
    Ok(())
}
