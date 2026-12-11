use crate::{ChatError, ChatMessage, Result, PLATFORM_YOUTUBE};
use serde_json::{json, Value};
use std::time::Duration;
use tokio::sync::mpsc;

const POLL_INTERVAL: Duration = Duration::from_secs(2);
const FALLBACK_API_KEY: &str = "AIzaSyAO_FJ2SlqU8Q4STEHLGCilw_Y9_11qcW8";
const USER_AGENT: &str =
    "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0 Safari/537.36";

pub fn video_id(input: &str) -> Option<String> {
    let s = input.trim();
    if s.is_empty() {
        return None;
    }
    let candidate = if s.contains("youtu.be") {
        let tail = s.split_once("youtu.be")?.1;
        let path = tail.split(['?', '/']).nth(1)?;
        path.to_string()
    } else if let Some(idx) = s.find("v=") {
        s[idx + 2..]
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .collect()
    } else if let Some(idx) = s.find("/live/") {
        s[idx + 6..]
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .collect()
    } else {
        s.to_string()
    };
    let ok = candidate.len() >= 6
        && candidate
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    ok.then_some(candidate)
}

pub fn extract_balanced_json(text: &str, marker: &str) -> Option<String> {
    let idx = text.find(marker)? + marker.len();
    let rest = &text[idx..];
    let start = rest.find('{')?;
    let bytes = rest.as_bytes();
    let mut depth = 0i32;
    let mut in_str = false;
    let mut esc = false;
    for (i, &b) in bytes[start..].iter().enumerate() {
        if esc {
            esc = false;
            continue;
        }
        match b {
            b'\\' if in_str => esc = true,
            b'"' => in_str = !in_str,
            b'{' if !in_str => depth += 1,
            b'}' if !in_str => {
                depth -= 1;
                if depth == 0 {
                    return Some(rest[start..start + i + 1].to_string());
                }
            }
            _ => {}
        }
    }
    None
}

pub fn extract_api_key(page: &str) -> String {
    const MARKER: &str = "INNERTUBE_API_KEY";
    if let Some(idx) = page.find(MARKER) {
        let rest = &page[idx + MARKER.len()..];
        if let Some(after) = rest.split_once(':').map(|(_, v)| v.trim_start()) {
            if let Some(stripped) = after.strip_prefix('"') {
                if let Some(end) = stripped.find('"') {
                    let key = &stripped[..end];
                    if !key.is_empty() {
                        return key.to_string();
                    }
                }
            }
        }
    }
    FALLBACK_API_KEY.to_string()
}

fn continuation_from(container: &Value) -> Option<String> {
    for key in [
        "liveChatContinuationData",
        "timedContinuationData",
        "reloadContinuationData",
    ] {
        if let Some(t) = container
            .pointer(&format!("/{key}/continuation"))
            .and_then(Value::as_str)
        {
            return Some(t.to_string());
        }
    }
    None
}

pub fn extract_continuation(data: &Value) -> Option<String> {
    let conts = data
        .pointer(
            "/contents/twoColumnWatchNextResults/conversationBar/liveChatRenderer/continuations",
        )?
        .as_array()?;
    conts.iter().find_map(continuation_from)
}

pub fn parse_chat_payload(payload: &Value) -> (Vec<ChatMessage>, Option<String>) {
    let mut msgs = Vec::new();
    let Some(lc) = payload.pointer("/continuationContents/liveChatContinuation") else {
        return (msgs, None);
    };
    for action in lc
        .get("actions")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let Some(r) = action.pointer("/addChatItemAction/item/liveChatTextMessageRenderer") else {
            continue;
        };
        let author = r
            .pointer("/authorName/simpleText")
            .and_then(Value::as_str)
            .map(str::to_string)
            .or_else(|| {
                r.pointer("/authorName/runs/0/text")
                    .and_then(Value::as_str)
                    .map(str::to_string)
            })
            .unwrap_or_default();
        let text = r
            .pointer("/message/runs")
            .and_then(Value::as_array)
            .map(|runs| {
                runs.iter()
                    .filter_map(|r| r.get("text").and_then(Value::as_str))
                    .collect::<String>()
            })
            .unwrap_or_default();
        if text.is_empty() {
            continue;
        }
        msgs.push(ChatMessage {
            platform: PLATFORM_YOUTUBE.into(),
            author,
            color: String::new(),
            text,
        });
    }
    let next = lc
        .get("continuations")
        .and_then(Value::as_array)
        .and_then(|c| c.first())
        .and_then(continuation_from);
    (msgs, next)
}

pub async fn run(video: String, out: mpsc::Sender<ChatMessage>) -> Result<()> {
    let id = video_id(&video)
        .ok_or_else(|| ChatError::Protocol("unrecognized youtube video id".into()))?;
    let client = reqwest::Client::builder().user_agent(USER_AGENT).build()?;
    let page = client
        .get(format!("https://www.youtube.com/watch?v={id}"))
        .send()
        .await?
        .error_for_status()?
        .text()
        .await?;
    let api_key = extract_api_key(&page);
    let data_json = extract_balanced_json(&page, "ytInitialData")
        .ok_or_else(|| ChatError::Protocol("no ytInitialData on the video page".into()))?;
    let data: Value =
        serde_json::from_str(&data_json).map_err(|e| ChatError::Protocol(e.to_string()))?;
    let mut token = extract_continuation(&data)
        .ok_or_else(|| ChatError::Protocol("no live chat on this video".into()))?;
    loop {
        let payload = client
            .post(format!(
                "https://www.youtube.com/youtubei/v1/get_live_chat?key={api_key}"
            ))
            .json(&json!({
                "context": {"client": {"clientName": "WEB", "clientVersion": "2.20250101.00.00"}},
                "continuation": token,
            }))
            .send()
            .await?
            .error_for_status()?
            .json::<Value>()
            .await?;
        let (msgs, next) = parse_chat_payload(&payload);
        for m in msgs {
            if out.send(m).await.is_err() {
                return Ok(());
            }
        }
        token = next.ok_or_else(|| ChatError::Protocol("chat continuation ended".into()))?;
        tokio::time::sleep(POLL_INTERVAL).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn video_id_forms() {
        assert_eq!(video_id("dQw4w9WgXcQ").as_deref(), Some("dQw4w9WgXcQ"));
        assert_eq!(
            video_id("https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=1").as_deref(),
            Some("dQw4w9WgXcQ")
        );
        assert_eq!(
            video_id("https://youtu.be/dQw4w9WgXcQ").as_deref(),
            Some("dQw4w9WgXcQ")
        );
        assert_eq!(
            video_id("https://www.youtube.com/live/abc-123_XYZ").as_deref(),
            Some("abc-123_XYZ")
        );
        assert_eq!(video_id(""), None);
        assert_eq!(video_id("not a video id!"), None);
    }

    #[test]
    fn balanced_json_and_api_key() {
        let page = r#"var x = {"a":{"b":[1,2]},"c":"}"}; var y = 1;"#;
        let chunk = extract_balanced_json(page, "var x = ").unwrap();
        assert_eq!(chunk, r#"{"a":{"b":[1,2]},"c":"}"}"#);
        assert!(extract_balanced_json(page, "missing").is_none());
        let key_page = r#"ytcfg.set({"INNERTUBE_API_KEY":"test-key-1","INNERTUBE_CONTEXT":{});"#;
        assert_eq!(extract_api_key(key_page), "test-key-1");
        assert_eq!(extract_api_key("plain"), FALLBACK_API_KEY);
    }

    #[test]
    fn continuation_and_messages() {
        let page = serde_json::json!({
            "contents": {"twoColumnWatchNextResults": {"conversationBar": {"liveChatRenderer": {
                "continuations": [{"reloadContinuationData": {"continuation": "tok-1"}}]
            }}}}
        });
        assert_eq!(extract_continuation(&page).as_deref(), Some("tok-1"));
        let payload = serde_json::json!({
            "continuationContents": {"liveChatContinuation": {
                "actions": [
                    {"addChatItemAction": {"item": {"liveChatTextMessageRenderer": {
                        "authorName": {"simpleText": "alice"},
                        "message": {"runs": [{"text": "hi "}, {"text": "there"}]}
                    }}}},
                    {"addChatItemAction": {"item": {"liveChatPaidMessageRenderer": {}}}}
                ],
                "continuations": [{"timedContinuationData": {"continuation": "tok-2"}}]
            }}
        });
        let (msgs, next) = parse_chat_payload(&payload);
        assert_eq!(msgs.len(), 1);
        assert_eq!(msgs[0].author, "alice");
        assert_eq!(msgs[0].text, "hi there");
        assert_eq!(msgs[0].platform, "youtube");
        assert_eq!(next.as_deref(), Some("tok-2"));
        let (empty, none) = parse_chat_payload(&serde_json::json!({}));
        assert!(empty.is_empty());
        assert!(none.is_none());
    }
}
