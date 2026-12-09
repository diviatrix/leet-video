use std::path::Path;

use serde_json::{json, Value};
use st_core::{AiConfig, AiProvider};

#[derive(Debug, thiserror::Error)]
pub enum AiError {
    #[error("AI backend is disabled (ai.provider = none)")]
    Disabled,
    #[error("incomplete AI configuration: {0} is empty")]
    NotConfigured(&'static str),
    #[error("audio transcription is not supported by the {0} provider")]
    TranscribeUnsupported(&'static str),
    #[error("request to the AI backend failed: {0}")]
    Http(String),
    #[error("unexpected AI backend response: {0}")]
    Response(String),
}

#[derive(Debug, Clone)]
pub struct ChatMessage {
    pub role: &'static str,
    pub text: String,
    pub images: Vec<Vec<u8>>,
}

impl ChatMessage {
    pub fn user(text: impl Into<String>) -> Self {
        Self {
            role: "user",
            text: text.into(),
            images: Vec::new(),
        }
    }

    pub fn system(text: impl Into<String>) -> Self {
        Self {
            role: "system",
            text: text.into(),
            images: Vec::new(),
        }
    }

    pub fn with_image(mut self, png: Vec<u8>) -> Self {
        self.images.push(png);
        self
    }
}

pub struct AiClient {
    cfg: AiConfig,
    http: reqwest::Client,
}

impl AiClient {
    pub fn new(cfg: AiConfig) -> Result<Self, AiError> {
        if cfg.provider == AiProvider::None {
            return Err(AiError::Disabled);
        }
        if cfg.base_url.trim().is_empty() {
            return Err(AiError::NotConfigured("ai.base_url"));
        }
        if cfg.model.trim().is_empty() {
            return Err(AiError::NotConfigured("ai.model"));
        }
        Ok(Self {
            cfg,
            http: reqwest::Client::new(),
        })
    }

    pub async fn chat(&self, messages: &[ChatMessage]) -> Result<String, AiError> {
        match self.cfg.provider {
            AiProvider::Openai => self.openai_chat(messages).await,
            AiProvider::Ollama => self.ollama_chat(messages).await,
            AiProvider::None => Err(AiError::Disabled),
        }
    }

    pub async fn transcribe(&self, audio: &Path) -> Result<String, AiError> {
        match self.cfg.provider {
            AiProvider::Openai => self.openai_transcribe(audio).await,
            AiProvider::Ollama => Err(AiError::TranscribeUnsupported("ollama")),
            AiProvider::None => Err(AiError::Disabled),
        }
    }

    pub async fn check(&self) -> Result<String, AiError> {
        self.chat(&[ChatMessage::user("ping")]).await?;
        Ok(self.cfg.model.clone())
    }

    async fn openai_chat(&self, messages: &[ChatMessage]) -> Result<String, AiError> {
        let body = openai::chat_body(&self.cfg, messages);
        let url = openai::chat_url(&self.cfg.base_url);
        let mut req = self.http.post(&url).json(&body);
        if !self.cfg.api_key.is_empty() {
            req = req.bearer_auth(&self.cfg.api_key);
        }
        let text = send(req).await?;
        openai::chat_reply(&text)
    }

    async fn openai_transcribe(&self, audio: &Path) -> Result<String, AiError> {
        if self.cfg.transcribe_model.trim().is_empty() {
            return Err(AiError::NotConfigured("ai.transcribe_model"));
        }
        let bytes =
            std::fs::read(audio).map_err(|e| AiError::Http(format!("{}: {e}", audio.display())))?;
        let name = audio
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("audio.wav")
            .to_string();
        let file = reqwest::multipart::Part::bytes(bytes).file_name(name);
        let form = reqwest::multipart::Form::new()
            .part("file", file)
            .text("model", self.cfg.transcribe_model.clone());
        let mut req = self
            .http
            .post(openai::transcribe_url(&self.cfg.base_url))
            .multipart(form);
        if !self.cfg.api_key.is_empty() {
            req = req.bearer_auth(&self.cfg.api_key);
        }
        let text = send(req).await?;
        openai::transcribe_reply(&text)
    }

    async fn ollama_chat(&self, messages: &[ChatMessage]) -> Result<String, AiError> {
        let body = ollama::chat_body(&self.cfg, messages);
        let req = self
            .http
            .post(ollama::chat_url(&self.cfg.base_url))
            .json(&body);
        let text = send(req).await?;
        ollama::chat_reply(&text)
    }
}

async fn send(req: reqwest::RequestBuilder) -> Result<String, AiError> {
    let resp = req.send().await.map_err(|e| AiError::Http(e.to_string()))?;
    let status = resp.status();
    let text = resp
        .text()
        .await
        .map_err(|e| AiError::Http(e.to_string()))?;
    if !status.is_success() {
        return Err(AiError::Http(format!("{status}: {text}")));
    }
    Ok(text)
}

pub(crate) fn base64_encode(data: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = u32::from(b[0]) << 16 | u32::from(b[1]) << 8 | u32::from(b[2]);
        out.push(TABLE[(n >> 18 & 63) as usize] as char);
        out.push(TABLE[(n >> 12 & 63) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[(n >> 6 & 63) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(n & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}

pub(crate) fn image_data_url(png: &[u8]) -> String {
    format!("data:image/png;base64,{}", base64_encode(png))
}

pub(crate) mod openai {
    use super::*;

    pub fn chat_url(base: &str) -> String {
        format!("{}/chat/completions", base.trim_end_matches('/'))
    }

    pub fn transcribe_url(base: &str) -> String {
        format!("{}/audio/transcriptions", base.trim_end_matches('/'))
    }

    pub fn chat_body(cfg: &AiConfig, messages: &[ChatMessage]) -> Value {
        let msgs: Vec<Value> = messages
            .iter()
            .map(|m| {
                if m.images.is_empty() {
                    json!({"role": m.role, "content": m.text})
                } else {
                    let mut parts = vec![json!({"type": "text", "text": m.text})];
                    for img in &m.images {
                        parts.push(
                            json!({"type": "image_url", "image_url": {"url": image_data_url(img)}}),
                        );
                    }
                    json!({"role": m.role, "content": parts})
                }
            })
            .collect();
        json!({"model": cfg.model, "messages": msgs})
    }

    pub fn chat_reply(body: &str) -> Result<String, AiError> {
        let v: Value = serde_json::from_str(body).map_err(|e| AiError::Response(e.to_string()))?;
        v["choices"][0]["message"]["content"]
            .as_str()
            .map(str::to_string)
            .ok_or_else(|| AiError::Response(short(body)))
    }

    pub fn transcribe_reply(body: &str) -> Result<String, AiError> {
        let v: Value = serde_json::from_str(body).map_err(|e| AiError::Response(e.to_string()))?;
        v["text"]
            .as_str()
            .map(str::to_string)
            .ok_or_else(|| AiError::Response(short(body)))
    }
}

pub(crate) mod ollama {
    use super::*;

    pub fn chat_url(base: &str) -> String {
        format!("{}/api/chat", base.trim_end_matches('/'))
    }

    pub fn chat_body(cfg: &AiConfig, messages: &[ChatMessage]) -> Value {
        let msgs: Vec<Value> = messages
            .iter()
            .map(|m| {
                if m.images.is_empty() {
                    json!({"role": m.role, "content": m.text})
                } else {
                    let imgs: Vec<String> = m.images.iter().map(|i| base64_encode(i)).collect();
                    json!({"role": m.role, "content": m.text, "images": imgs})
                }
            })
            .collect();
        json!({"model": cfg.model, "messages": msgs, "stream": false})
    }

    pub fn chat_reply(body: &str) -> Result<String, AiError> {
        let v: Value = serde_json::from_str(body).map_err(|e| AiError::Response(e.to_string()))?;
        v["message"]["content"]
            .as_str()
            .map(str::to_string)
            .ok_or_else(|| AiError::Response(short(body)))
    }
}

fn short(body: &str) -> String {
    body.chars().take(200).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg(provider: AiProvider) -> AiConfig {
        AiConfig {
            provider,
            base_url: "http://localhost:11434".into(),
            api_key: String::new(),
            model: "test-model".into(),
            transcribe_model: String::new(),
        }
    }

    #[test]
    fn base64_known_vectors() {
        assert_eq!(base64_encode(b"Man"), "TWFu");
        assert_eq!(base64_encode(b"Ma"), "TWE=");
        assert_eq!(base64_encode(b"M"), "TQ==");
        assert_eq!(base64_encode(b"hello"), "aGVsbG8=");
    }

    #[test]
    fn openai_body_with_image_has_data_url() {
        let body = openai::chat_body(
            &cfg(AiProvider::Openai),
            &[ChatMessage::user("look").with_image(b"\x89PNG".to_vec())],
        );
        let content = &body["messages"][0]["content"];
        assert!(content.is_array());
        assert_eq!(content[0]["type"], "text");
        assert_eq!(content[1]["type"], "image_url");
        assert_eq!(
            content[1]["image_url"]["url"],
            "data:image/png;base64,iVBORw=="
        );
        assert_eq!(body["model"], "test-model");
    }

    #[test]
    fn openai_body_text_message_is_string() {
        let body = openai::chat_body(&cfg(AiProvider::Openai), &[ChatMessage::user("hi")]);
        assert_eq!(body["messages"][0]["content"], "hi");
    }

    #[test]
    fn openai_reply_parsing() {
        let ok = r#"{"choices":[{"message":{"role":"assistant","content":"pong"}}]}"#;
        assert_eq!(openai::chat_reply(ok).unwrap(), "pong");
        let bad = r#"{"error":{"message":"quota"}}"#;
        assert!(matches!(openai::chat_reply(bad), Err(AiError::Response(_))));
        assert!(matches!(
            openai::chat_reply("not json"),
            Err(AiError::Response(_))
        ));
    }

    #[test]
    fn openai_transcribe_reply_parsing() {
        let ok = r#"{"text":"hello world"}"#;
        assert_eq!(openai::transcribe_reply(ok).unwrap(), "hello world");
        assert!(matches!(
            openai::transcribe_reply("{}"),
            Err(AiError::Response(_))
        ));
    }

    #[test]
    fn ollama_body_with_image_has_base64_array() {
        let body = ollama::chat_body(
            &cfg(AiProvider::Ollama),
            &[ChatMessage::user("look").with_image(b"\x89PNG".to_vec())],
        );
        assert_eq!(body["messages"][0]["images"][0], "iVBORw==");
        assert_eq!(body["stream"], false);
    }

    #[test]
    fn ollama_reply_parsing() {
        let ok = r#"{"message":{"role":"assistant","content":"pong"}}"#;
        assert_eq!(ollama::chat_reply(ok).unwrap(), "pong");
        assert!(matches!(
            ollama::chat_reply("{}"),
            Err(AiError::Response(_))
        ));
    }

    #[test]
    fn client_new_validates_config() {
        assert!(matches!(
            AiClient::new(cfg(AiProvider::None)),
            Err(AiError::Disabled)
        ));
        let mut c = cfg(AiProvider::Openai);
        c.base_url = String::new();
        assert!(matches!(
            AiClient::new(c),
            Err(AiError::NotConfigured("ai.base_url"))
        ));
        let mut c = cfg(AiProvider::Ollama);
        c.model = String::new();
        assert!(matches!(
            AiClient::new(c),
            Err(AiError::NotConfigured("ai.model"))
        ));
    }

    #[tokio::test]
    async fn openai_chat_roundtrip_against_mock_server() {
        use std::io::{Read, Write};

        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let handle = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buf = [0u8; 16384];
            let _ = stream.read(&mut buf).unwrap();
            let body = r#"{"choices":[{"message":{"role":"assistant","content":"pong"}}]}"#;
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            stream.write_all(resp.as_bytes()).unwrap();
        });

        let mut c = cfg(AiProvider::Openai);
        c.base_url = format!("http://{addr}/v1");
        let client = AiClient::new(c).unwrap();
        let out = client.chat(&[ChatMessage::user("ping")]).await.unwrap();
        assert_eq!(out, "pong");
        handle.join().unwrap();
    }
}
