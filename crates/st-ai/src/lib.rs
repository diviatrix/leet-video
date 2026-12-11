use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use st_core::{AiConfig, AiProvider, TranscriptSegment};
use std::path::Path;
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
pub struct TranscribeOut {
    pub duration: Option<f64>,
    pub segments: Vec<TranscriptSegment>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiModel {
    pub id: String,
    pub name: Option<String>,
    pub price_in: Option<String>,
    pub price_out: Option<String>,
    #[serde(default)]
    pub stt: bool,
}
pub(crate) fn stt_name_hint(id: &str) -> bool {
    let id = id.to_ascii_lowercase();
    id.contains("whisper") || id.contains("transcribe") || id.contains("stt") || id.contains("asr")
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
pub fn default_base_url(provider: AiProvider) -> Option<&'static str> {
    match provider {
        AiProvider::Openai => Some("https://api.openai.com/v1"),
        AiProvider::Claude => Some("https://api.anthropic.com/v1"),
        AiProvider::OpenRouter => Some("https://openrouter.ai/api/v1"),
        AiProvider::Ollama => Some("http://localhost:11434"),
        AiProvider::None | AiProvider::Custom => None,
    }
}
pub fn provider_label(provider: AiProvider) -> &'static str {
    match provider {
        AiProvider::Openai => "openai",
        AiProvider::Claude => "claude",
        AiProvider::OpenRouter => "openrouter",
        AiProvider::Ollama => "ollama",
        AiProvider::Custom => "custom",
        AiProvider::None => "none",
    }
}
fn base_url(cfg: &AiConfig) -> String {
    let custom = matches!(cfg.provider, AiProvider::Ollama | AiProvider::Custom);
    let raw = if custom { cfg.base_url.trim() } else { "" };
    if raw.is_empty() {
        default_base_url(cfg.provider).unwrap_or_default()
    } else {
        raw
    }
    .trim_end_matches('/')
    .to_string()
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
        if cfg.provider == AiProvider::Custom && cfg.base_url.trim().is_empty() {
            return Err(AiError::NotConfigured("ai.base_url"));
        }
        Ok(Self {
            cfg,
            http: reqwest::Client::new(),
        })
    }
    fn require_model(&self) -> Result<(), AiError> {
        if self.cfg.model.trim().is_empty() {
            return Err(AiError::NotConfigured("ai.model"));
        }
        Ok(())
    }
    pub async fn chat(&self, messages: &[ChatMessage]) -> Result<String, AiError> {
        self.require_model()?;
        match self.cfg.provider {
            AiProvider::Openai | AiProvider::OpenRouter | AiProvider::Custom => {
                self.openai_chat(messages).await
            }
            AiProvider::Claude => self.claude_chat(messages).await,
            AiProvider::Ollama => self.ollama_chat(messages).await,
            AiProvider::None => Err(AiError::Disabled),
        }
    }
    pub async fn transcribe(&self, audio: &Path, language: &str) -> Result<TranscribeOut, AiError> {
        self.require_model()?;
        match self.cfg.provider {
            AiProvider::Openai | AiProvider::Custom => {
                self.openai_transcribe(audio, language).await
            }
            other => Err(AiError::TranscribeUnsupported(provider_label(other))),
        }
    }
    pub async fn check(&self) -> Result<String, AiError> {
        self.chat(&[ChatMessage::user("ping")]).await?;
        Ok(self.cfg.model.clone())
    }
    pub async fn models(&self) -> Result<Vec<AiModel>, AiError> {
        let url = match self.cfg.provider {
            AiProvider::Openai | AiProvider::OpenRouter | AiProvider::Custom => {
                openai::models_url(&base_url(&self.cfg))
            }
            AiProvider::Claude => claude::models_url(&base_url(&self.cfg)),
            AiProvider::Ollama => ollama::tags_url(&base_url(&self.cfg)),
            AiProvider::None => return Err(AiError::Disabled),
        };
        let mut req = self.http.get(&url);
        match self.cfg.provider {
            AiProvider::Claude => {
                req = req
                    .header("x-api-key", &self.cfg.api_key)
                    .header("anthropic-version", "2023-06-01");
            }
            _ => {
                if !self.cfg.api_key.is_empty() {
                    req = req.bearer_auth(&self.cfg.api_key);
                }
            }
        }
        let text = send(req).await?;
        match self.cfg.provider {
            AiProvider::OpenRouter => openrouter::models_reply(&text),
            AiProvider::Claude => claude::models_reply(&text),
            AiProvider::Ollama => ollama::models_reply(&text),
            _ => openai::models_reply(&text),
        }
    }
    async fn openai_chat(&self, messages: &[ChatMessage]) -> Result<String, AiError> {
        let body = openai::chat_body(&self.cfg, messages);
        let url = openai::chat_url(&base_url(&self.cfg));
        let mut req = self.http.post(&url).json(&body);
        if !self.cfg.api_key.is_empty() {
            req = req.bearer_auth(&self.cfg.api_key);
        }
        let text = send(req).await?;
        openai::chat_reply(&text)
    }
    async fn openai_transcribe(
        &self,
        audio: &Path,
        language: &str,
    ) -> Result<TranscribeOut, AiError> {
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
            .text("model", self.cfg.transcribe_model.clone())
            .text("response_format", "verbose_json");
        let form = if language.trim().is_empty() {
            form
        } else {
            form.text("language", language.trim().to_string())
        };
        let mut req = self
            .http
            .post(openai::transcribe_url(&base_url(&self.cfg)))
            .multipart(form);
        if !self.cfg.api_key.is_empty() {
            req = req.bearer_auth(&self.cfg.api_key);
        }
        let text = send(req).await?;
        openai::transcribe_reply(&text)
    }
    async fn claude_chat(&self, messages: &[ChatMessage]) -> Result<String, AiError> {
        let body = claude::chat_body(&self.cfg, messages);
        let req = self
            .http
            .post(claude::chat_url(&base_url(&self.cfg)))
            .header("x-api-key", &self.cfg.api_key)
            .header("anthropic-version", "2023-06-01")
            .json(&body);
        let text = send(req).await?;
        claude::chat_reply(&text)
    }
    async fn ollama_chat(&self, messages: &[ChatMessage]) -> Result<String, AiError> {
        let body = ollama::chat_body(&self.cfg, messages);
        let req = self
            .http
            .post(ollama::chat_url(&base_url(&self.cfg)))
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
fn short(body: &str) -> String {
    body.chars().take(200).collect()
}
fn parse_json(body: &str) -> Result<Value, AiError> {
    serde_json::from_str(body).map_err(|e| AiError::Response(e.to_string()))
}
fn text_at(v: &Value, path: &[Value]) -> Option<String> {
    let mut cur = v;
    for key in path {
        cur = match key.as_u64() {
            Some(i) => &cur[i as usize],
            None => &cur[key.as_str().unwrap_or_default()],
        };
    }
    cur.as_str().map(str::to_string)
}
pub(crate) fn price_per_million(raw: &str) -> Option<String> {
    let per_token: f64 = raw.parse().ok()?;
    Some(format!("${:.2}/M", per_token * 1_000_000.0))
}
pub(crate) mod openai {
    use super::*;
    pub fn chat_url(base: &str) -> String {
        format!("{base}/chat/completions")
    }
    pub fn transcribe_url(base: &str) -> String {
        format!("{base}/audio/transcriptions")
    }
    pub fn models_url(base: &str) -> String {
        format!("{base}/models")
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
        let v = parse_json(body)?;
        text_at(
            &v,
            &[
                json!("choices"),
                json!(0),
                json!("message"),
                json!("content"),
            ],
        )
        .ok_or_else(|| AiError::Response(short(body)))
    }
    pub fn transcribe_reply(body: &str) -> Result<TranscribeOut, AiError> {
        let v = parse_json(body)?;
        let text = v["text"].as_str().unwrap_or_default().trim().to_string();
        let duration = v["duration"].as_f64();
        let mut segments: Vec<TranscriptSegment> = v["segments"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .iter()
            .filter_map(|s| {
                Some(TranscriptSegment {
                    start: s["start"].as_f64()?,
                    end: s["end"].as_f64()?,
                    text: s["text"].as_str()?.trim().to_string(),
                })
            })
            .collect();
        if segments.is_empty() {
            if text.is_empty() {
                return Err(AiError::Response(short(body)));
            }
            segments.push(TranscriptSegment {
                start: 0.0,
                end: duration.unwrap_or(0.0),
                text,
            });
        }
        Ok(TranscribeOut { duration, segments })
    }
    pub fn models_reply(body: &str) -> Result<Vec<AiModel>, AiError> {
        let v = parse_json(body)?;
        let items = v["data"].as_array().cloned().unwrap_or_default();
        Ok(items
            .iter()
            .filter_map(|m| {
                let id = m["id"].as_str()?.to_string();
                let stt = stt_name_hint(&id);
                Some(AiModel {
                    id,
                    name: None,
                    price_in: None,
                    price_out: None,
                    stt,
                })
            })
            .collect())
    }
}
pub(crate) mod openrouter {
    use super::*;
    pub fn models_reply(body: &str) -> Result<Vec<AiModel>, AiError> {
        let v = parse_json(body)?;
        let items = v["data"].as_array().cloned().unwrap_or_default();
        Ok(items
            .iter()
            .filter_map(|m| {
                let id = m["id"].as_str()?.to_string();
                let modality_stt = m["architecture"]["input_modalities"]
                    .as_array()
                    .is_some_and(|a| a.iter().any(|v| v.as_str() == Some("audio")));
                Some(AiModel {
                    id: id.clone(),
                    name: m["name"].as_str().map(str::to_string),
                    price_in: m["pricing"]["prompt"].as_str().and_then(price_per_million),
                    price_out: m["pricing"]["completion"]
                        .as_str()
                        .and_then(price_per_million),
                    stt: modality_stt || stt_name_hint(&id),
                })
            })
            .collect())
    }
}
pub(crate) mod claude {
    use super::*;
    pub fn chat_url(base: &str) -> String {
        format!("{base}/messages")
    }
    pub fn models_url(base: &str) -> String {
        format!("{base}/models")
    }
    pub fn chat_body(cfg: &AiConfig, messages: &[ChatMessage]) -> Value {
        let mut system = Vec::new();
        let mut msgs = Vec::new();
        for m in messages {
            if m.role == "system" {
                system.push(m.text.clone());
                continue;
            }
            let mut blocks = vec![json!({"type": "text", "text": m.text})];
            for img in &m.images {
                blocks.push(json!({"type": "image", "source": {
                    "type": "base64",
                    "media_type": "image/png",
                    "data": base64_encode(img)
                }}));
            }
            let role = if m.role == "assistant" {
                "assistant"
            } else {
                "user"
            };
            msgs.push(json!({"role": role, "content": blocks}));
        }
        let mut body = json!({"model": cfg.model, "max_tokens": 1024, "messages": msgs});
        if !system.is_empty() {
            body["system"] = json!(system.join("\n"));
        }
        body
    }
    pub fn chat_reply(body: &str) -> Result<String, AiError> {
        let v = parse_json(body)?;
        let blocks = v["content"].as_array().cloned().unwrap_or_default();
        blocks
            .iter()
            .find(|b| b["type"] == json!("text"))
            .and_then(|b| b["text"].as_str().map(str::to_string))
            .ok_or_else(|| AiError::Response(short(body)))
    }
    pub fn models_reply(body: &str) -> Result<Vec<AiModel>, AiError> {
        let v = parse_json(body)?;
        let items = v["data"].as_array().cloned().unwrap_or_default();
        Ok(items
            .iter()
            .filter_map(|m| {
                let id = m["id"].as_str()?.to_string();
                Some(AiModel {
                    id,
                    name: m["display_name"].as_str().map(str::to_string),
                    price_in: None,
                    price_out: None,
                    stt: false,
                })
            })
            .collect())
    }
}
pub(crate) mod ollama {
    use super::*;
    pub fn chat_url(base: &str) -> String {
        format!("{base}/api/chat")
    }
    pub fn tags_url(base: &str) -> String {
        format!("{base}/api/tags")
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
        let v = parse_json(body)?;
        text_at(&v, &[json!("message"), json!("content")])
            .ok_or_else(|| AiError::Response(short(body)))
    }
    pub fn models_reply(body: &str) -> Result<Vec<AiModel>, AiError> {
        let v = parse_json(body)?;
        let items = v["models"].as_array().cloned().unwrap_or_default();
        Ok(items
            .iter()
            .filter_map(|m| {
                let id = m["name"].as_str()?.to_string();
                let stt = stt_name_hint(&id);
                Some(AiModel {
                    id,
                    name: None,
                    price_in: None,
                    price_out: None,
                    stt,
                })
            })
            .collect())
    }
}
pub fn highlight_prompt(start: f64, end: f64) -> String {
    format!(
        "Rate the segment {:.1}s to {:.1}s of a recorded video as a highlight clip candidate. Use only what is visible in the attached frames. Score by visible motion and activity: 0.9-1.0 — intense dynamic action filling the frame; 0.7-0.8 — clear fast motion or busy scenes; 0.4-0.6 — moderate activity or visible change; 0.0-0.2 — static shots, menus, loading screens, idle or empty scenes (these are not highlights). The reason must describe only what is directly visible (scene type, motion, UI) in max 5 words; if the content is unclear, describe the scene in general terms. Never guess or assume events, games or actions that are not visible in the frames. Reply only with JSON: {{\"score\": <float 0..1>, \"reason\": \"<max 5 words>\"}}",
        start, end
    )
}
pub fn highlight_reply(text: &str) -> Option<(f32, String)> {
    let start = text.find('{')?;
    let end = text.rfind('}')?;
    let parsed: serde_json::Value = serde_json::from_str(&text[start..=end]).ok()?;
    let raw = parsed.get("score")?;
    let mut score = raw
        .as_f64()
        .or_else(|| raw.as_str().and_then(|s| s.parse().ok()))? as f32;
    if score > 1.0 {
        score /= 10.0;
    }
    let score = score.clamp(0.0, 1.0);
    let reason = parsed
        .get("reason")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    Some((score, reason))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn highlight_reply_parses_json() {
        assert_eq!(
            highlight_reply(r#"{"score": 0.8, "reason": "fast camera motion"}"#),
            Some((0.8, "fast camera motion".into()))
        );
        assert_eq!(
            highlight_reply("text {\"score\": 7, \"reason\": \"x\"} tail"),
            Some((0.7, "x".into()))
        );
        assert_eq!(highlight_reply("no json"), None);
        assert_eq!(highlight_reply("{\"reason\": \"x\"}"), None);
    }
    #[test]
    fn highlight_prompt_states_segment_and_visible_only() {
        let p = highlight_prompt(12.5, 36.5);
        assert!(p.contains("12.5s to 36.5s"));
        assert!(p.contains("\"score\": <float 0..1>"));
        assert!(p.contains("Never guess or assume"));
    }
    #[test]
    fn highlight_reply_clamps_scores() {
        assert_eq!(
            highlight_reply("{\"score\": 12, \"reason\": \"\"}"),
            Some((1.0, String::new()))
        );
        assert_eq!(
            highlight_reply("{\"score\": -3, \"reason\": \"\"}"),
            Some((0.0, String::new()))
        );
    }
    fn cfg(provider: AiProvider) -> AiConfig {
        AiConfig {
            provider,
            base_url: String::new(),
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
    fn default_base_urls() {
        assert_eq!(
            default_base_url(AiProvider::Openai),
            Some("https://api.openai.com/v1")
        );
        assert_eq!(
            default_base_url(AiProvider::Claude),
            Some("https://api.anthropic.com/v1")
        );
        assert_eq!(
            default_base_url(AiProvider::OpenRouter),
            Some("https://openrouter.ai/api/v1")
        );
        assert_eq!(
            default_base_url(AiProvider::Ollama),
            Some("http://localhost:11434")
        );
        assert_eq!(default_base_url(AiProvider::Custom), None);
    }
    #[test]
    fn static_providers_ignore_base_url() {
        let mut c = cfg(AiProvider::Openai);
        c.base_url = "http://evil.example".into();
        assert_eq!(base_url(&c), "https://api.openai.com/v1");
        let mut c = cfg(AiProvider::Custom);
        c.base_url = "https://llm.example/v1/".into();
        assert_eq!(base_url(&c), "https://llm.example/v1");
    }
    #[test]
    fn price_per_million_formats() {
        assert_eq!(price_per_million("0.0000005").unwrap(), "$0.50/M");
        assert_eq!(price_per_million("0.000003").unwrap(), "$3.00/M");
        assert_eq!(price_per_million("0").unwrap(), "$0.00/M");
        assert!(price_per_million("free").is_none());
    }
    #[test]
    fn openrouter_stt_flag_from_modalities() {
        let body = r#"{"data":[
            {"id":"google/gemini-2.5-flash","name":"Gemini","architecture":{"input_modalities":["text","audio","image"]},"pricing":{"prompt":"0.3","completion":"2.5"}},
            {"id":"openai/gpt-4o","name":"GPT-4o","architecture":{"input_modalities":["text","image"]},"pricing":{"prompt":"2.5","completion":"10"}}
        ]}"#;
        let models = openrouter::models_reply(body).unwrap();
        assert!(models[0].stt);
        assert!(!models[1].stt);
    }
    #[test]
    fn openai_stt_flag_from_name() {
        let body = r#"{"data":[{"id":"whisper-1"},{"id":"gpt-4o-transcribe"},{"id":"gpt-4o"}]}"#;
        let models = openai::models_reply(body).unwrap();
        assert!(models[0].stt);
        assert!(models[1].stt);
        assert!(!models[2].stt);
    }
    #[test]
    fn claude_models_have_no_stt() {
        let body = r#"{"data":[{"id":"claude-sonnet-4","display_name":"Sonnet 4"}]}"#;
        let models = claude::models_reply(body).unwrap();
        assert!(!models[0].stt);
    }
    #[test]
    fn ollama_stt_flag_from_name() {
        let body = r#"{"models":[{"name":"llama3:latest"},{"name":"whisper-large-v3"}]}"#;
        let models = ollama::models_reply(body).unwrap();
        assert!(!models[0].stt);
        assert!(models[1].stt);
    }
    #[test]
    fn openai_body_with_image_has_data_url() {
        let body = openai::chat_body(
            &cfg(AiProvider::Openai),
            &[ChatMessage::user("look").with_image(b"\x89PNG".to_vec())],
        );
        let content = &body["messages"][0]["content"];
        assert_eq!(content[0]["type"], "text");
        assert_eq!(
            content[1]["image_url"]["url"],
            "data:image/png;base64,iVBORw=="
        );
    }
    #[test]
    fn openai_reply_parsing() {
        let ok = r#"{"choices":[{"message":{"role":"assistant","content":"pong"}}]}"#;
        assert_eq!(openai::chat_reply(ok).unwrap(), "pong");
        assert!(matches!(
            openai::chat_reply("{}"),
            Err(AiError::Response(_))
        ));
    }
    #[test]
    fn openai_models_reply_parsing() {
        let body = r#"{"data":[{"id":"gpt-4o"},{"id":"whisper-1"}]}"#;
        let models = openai::models_reply(body).unwrap();
        assert_eq!(models.len(), 2);
        assert_eq!(models[0].id, "gpt-4o");
        assert!(models[0].price_in.is_none());
    }
    #[test]
    fn openrouter_models_reply_has_prices() {
        let body = r#"{"data":[{"id":"x/y","name":"Y","pricing":{"prompt":"0.000001","completion":"0.000002"}}]}"#;
        let models = openrouter::models_reply(body).unwrap();
        assert_eq!(models[0].name.as_deref(), Some("Y"));
        assert_eq!(models[0].price_in.as_deref(), Some("$1.00/M"));
        assert_eq!(models[0].price_out.as_deref(), Some("$2.00/M"));
    }
    #[test]
    fn claude_body_maps_roles_and_images() {
        let body = claude::chat_body(
            &cfg(AiProvider::Claude),
            &[
                ChatMessage::system("be brief"),
                ChatMessage::user("look").with_image(b"\x89PNG".to_vec()),
            ],
        );
        assert_eq!(body["system"], "be brief");
        assert_eq!(body["max_tokens"], 1024);
        assert_eq!(body["messages"][0]["role"], "user");
        assert_eq!(body["messages"][0]["content"][1]["type"], "image");
        assert_eq!(
            body["messages"][0]["content"][1]["source"]["data"],
            "iVBORw=="
        );
    }
    #[test]
    fn claude_reply_parsing() {
        let ok = r#"{"content":[{"type":"text","text":"pong"}]}"#;
        assert_eq!(claude::chat_reply(ok).unwrap(), "pong");
        let tool_first =
            r#"{"content":[{"type":"tool_use","id":"1"},{"type":"text","text":"hi"}]}"#;
        assert_eq!(claude::chat_reply(tool_first).unwrap(), "hi");
        assert!(matches!(
            claude::chat_reply("{}"),
            Err(AiError::Response(_))
        ));
    }
    #[test]
    fn claude_models_reply_parsing() {
        let body = r#"{"data":[{"id":"claude-sonnet-4-5","display_name":"Claude Sonnet 4.5"}]}"#;
        let models = claude::models_reply(body).unwrap();
        assert_eq!(models[0].id, "claude-sonnet-4-5");
        assert_eq!(models[0].name.as_deref(), Some("Claude Sonnet 4.5"));
    }
    #[test]
    fn ollama_models_reply_parsing() {
        let body = r#"{"models":[{"name":"qwen3:8b"},{"name":"llava:latest"}]}"#;
        let models = ollama::models_reply(body).unwrap();
        assert_eq!(models.len(), 2);
        assert_eq!(models[0].id, "qwen3:8b");
    }
    #[test]
    fn ollama_reply_parsing() {
        let ok = r#"{"message":{"role":"assistant","content":"pong"}}"#;
        assert_eq!(ollama::chat_reply(ok).unwrap(), "pong");
    }
    #[test]
    fn transcribe_reply_parsing() {
        let ok = r#"{"text":"hello world","duration":3.5,"segments":[{"start":0.2,"end":1.5,"text":" hello "},{"start":1.8,"end":3.4,"text":"world"}]}"#;
        let out = openai::transcribe_reply(ok).unwrap();
        assert_eq!(out.duration, Some(3.5));
        assert_eq!(out.segments.len(), 2);
        assert_eq!(out.segments[0].text, "hello");
        assert_eq!(out.segments[1].start, 1.8);
        let plain = r#"{"text":"hi there","duration":2.0}"#;
        let out = openai::transcribe_reply(plain).unwrap();
        assert_eq!(out.segments.len(), 1);
        assert_eq!(out.segments[0].end, 2.0);
        assert!(matches!(
            openai::transcribe_reply("{}"),
            Err(AiError::Response(_))
        ));
    }
    #[test]
    fn client_new_validates_config() {
        assert!(matches!(
            AiClient::new(cfg(AiProvider::None)),
            Err(AiError::Disabled)
        ));
        assert!(matches!(
            AiClient::new(cfg(AiProvider::Custom)),
            Err(AiError::NotConfigured("ai.base_url"))
        ));
        assert!(AiClient::new(cfg(AiProvider::Ollama)).is_ok());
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
        let mut c = cfg(AiProvider::Custom);
        c.base_url = format!("http://{addr}/v1");
        let client = AiClient::new(c).unwrap();
        let out = client.chat(&[ChatMessage::user("ping")]).await.unwrap();
        assert_eq!(out, "pong");
        handle.join().unwrap();
    }
    #[tokio::test]
    async fn custom_models_roundtrip_against_mock_server() {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let handle = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buf = [0u8; 16384];
            let _ = stream.read(&mut buf).unwrap();
            let body = r#"{"data":[{"id":"local-model"}]}"#;
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            stream.write_all(resp.as_bytes()).unwrap();
        });
        let mut c = cfg(AiProvider::Custom);
        c.base_url = format!("http://{addr}/v1");
        let client = AiClient::new(c).unwrap();
        let models = client.models().await.unwrap();
        assert_eq!(models[0].id, "local-model");
        handle.join().unwrap();
    }
}
