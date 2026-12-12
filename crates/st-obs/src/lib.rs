use base64::Engine;
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use st_core::ObsConfig;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use thiserror::Error;
use tokio::net::TcpStream;
use tokio::sync::{mpsc, oneshot};
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{connect_async, MaybeTlsStream, WebSocketStream};
const REQUEST_TIMEOUT: Duration = Duration::from_secs(5);
const EVENT_SUBSCRIPTIONS: u32 = 2047;
#[derive(Debug, Error)]
pub enum ObsError {
    #[error("failed to connect to OBS {addr}: {source}")]
    Connect {
        addr: String,
        #[source]
        source: tokio_tungstenite::tungstenite::Error,
    },
    #[error("OBS operation timeout")]
    Timeout,
    #[error("OBS protocol error: {0}")]
    Protocol(String),
    #[error("OBS closed the connection")]
    Disconnected,
    #[error("request {request_type} rejected: {message}")]
    RequestRejected {
        request_type: String,
        message: String,
    },
}
type Result<T> = std::result::Result<T, ObsError>;
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ObsEvent {
    RecordStarted { path: Option<String> },
    RecordStopped { path: Option<String> },
    RecordFileChanged { path: String },
    StreamStarted,
    StreamStopped,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecordStatus {
    pub active: bool,
    pub paused: bool,
    pub duration_ms: u64,
}
#[derive(Debug, Clone)]
pub struct StreamStatus {
    pub active: bool,
}
struct Request {
    request_type: String,
    request_data: Option<Value>,
    reply: oneshot::Sender<Result<Value>>,
}
#[derive(Clone)]
pub struct ObsClient {
    requests: mpsc::UnboundedSender<Request>,
}
impl ObsClient {
    pub async fn get_record_status(&self) -> Result<RecordStatus> {
        let d = self.request("GetRecordStatus", None).await?;
        Ok(RecordStatus {
            active: d["outputActive"].as_bool().unwrap_or(false),
            paused: d["outputPaused"].as_bool().unwrap_or(false),
            duration_ms: d["outputDuration"].as_u64().unwrap_or(0),
        })
    }
    pub async fn get_record_directory(&self) -> Result<String> {
        let d = self.request("GetRecordDirectory", None).await?;
        Ok(d["recordDirectory"].as_str().unwrap_or_default().to_owned())
    }
    pub async fn get_stream_status(&self) -> Result<StreamStatus> {
        let d = self.request("GetStreamStatus", None).await?;
        Ok(StreamStatus {
            active: d["outputActive"].as_bool().unwrap_or(false),
        })
    }
    pub async fn call(&self, request_type: &str, data: Option<Value>) -> Result<Value> {
        self.request(request_type, data).await
    }
    async fn request(&self, request_type: &str, data: Option<Value>) -> Result<Value> {
        let (reply, rx) = oneshot::channel();
        self.requests
            .send(Request {
                request_type: request_type.to_string(),
                request_data: data,
                reply,
            })
            .map_err(|_| ObsError::Disconnected)?;
        match timeout(REQUEST_TIMEOUT, rx).await {
            Ok(Ok(res)) => res,
            Ok(Err(_)) => Err(ObsError::Disconnected),
            Err(_) => Err(ObsError::Timeout),
        }
    }
}
pub struct ObsSession {
    pub events: mpsc::UnboundedReceiver<ObsEvent>,
    pub client: ObsClient,
    task: tokio::task::JoinHandle<()>,
}
impl Drop for ObsSession {
    fn drop(&mut self) {
        self.task.abort();
    }
}
type WsStream = WebSocketStream<MaybeTlsStream<TcpStream>>;
pub async fn connect(cfg: &ObsConfig) -> Result<ObsSession> {
    let addr = format!("ws://{}:{}", cfg.host, cfg.port);
    let (ws, _) = timeout(REQUEST_TIMEOUT, connect_async(&addr))
        .await
        .map_err(|_| ObsError::Timeout)?
        .map_err(|source| ObsError::Connect {
            addr: addr.clone(),
            source,
        })?;
    let mut ws = ws;
    let hello = timeout(REQUEST_TIMEOUT, ws.next())
        .await
        .map_err(|_| ObsError::Timeout)?
        .ok_or_else(|| ObsError::Protocol("no Hello".into()))?
        .map_err(|e| ObsError::Protocol(e.to_string()))?;
    let hello: Value = parse_text(&hello)?;
    if hello["op"].as_i64() != Some(0) {
        return Err(ObsError::Protocol(format!(
            "expected Hello (op 0), got: {hello}"
        )));
    }
    let auth = build_auth(&cfg.password, &hello["d"]["authentication"]);
    let challenge_required = !hello["d"]["authentication"]["challenge"]
        .as_str()
        .unwrap_or("")
        .is_empty();
    if challenge_required && cfg.password.is_empty() {
        return Err(ObsError::Protocol(
            "OBS requires a websocket password, none set in config.json".into(),
        ));
    }
    let identify = json!({
        "op": 1,
        "d": {
            "rpcVersion": 1,
            "eventSubscriptions": EVENT_SUBSCRIPTIONS,
            "authentication": auth,
        }
    });
    ws.send(Message::Text(identify.to_string().into()))
        .await
        .map_err(|e| ObsError::Protocol(e.to_string()))?;
    let identified = timeout(REQUEST_TIMEOUT, ws.next())
        .await
        .map_err(|_| ObsError::Timeout)?
        .ok_or_else(|| ObsError::Protocol("no Identified".into()))?
        .map_err(|e| ObsError::Protocol(e.to_string()))?;
    let identified: Value = parse_text(&identified)?;
    if identified["op"].as_i64() != Some(2) {
        return Err(ObsError::Protocol(format!(
            "expected Identified (op 2), got: {identified}"
        )));
    }
    let (event_tx, event_rx) = mpsc::unbounded_channel();
    let (req_tx, req_rx) = mpsc::unbounded_channel();
    let task = tokio::spawn(run_loop(ws, req_rx, event_tx));
    Ok(ObsSession {
        events: event_rx,
        client: ObsClient { requests: req_tx },
        task,
    })
}
fn build_auth(password: &str, authentication: &Value) -> Value {
    if password.is_empty() {
        return Value::Null;
    }
    let (Some(challenge), Some(salt)) = (
        authentication["challenge"].as_str(),
        authentication["salt"].as_str(),
    ) else {
        return Value::Null;
    };
    let b64 = base64::engine::general_purpose::STANDARD;
    let secret = b64.encode(Sha256::digest(format!("{password}{salt}")));
    let auth = b64.encode(Sha256::digest(format!("{secret}{challenge}")));
    json!(auth)
}
fn parse_text(msg: &Message) -> Result<Value> {
    match msg {
        Message::Text(text) => {
            serde_json::from_str(text).map_err(|e| ObsError::Protocol(format!("not JSON: {e}")))
        }
        other => Err(ObsError::Protocol(format!("not a text frame: {other:?}"))),
    }
}
async fn run_loop(
    mut ws: WsStream,
    mut requests: mpsc::UnboundedReceiver<Request>,
    events: mpsc::UnboundedSender<ObsEvent>,
) {
    let counter = AtomicU64::new(1);
    let mut pending: std::collections::HashMap<String, oneshot::Sender<Result<Value>>> =
        std::collections::HashMap::new();
    loop {
        tokio::select! {
            incoming = ws.next() => {
                let Some(incoming) = incoming else { break; };
                let Ok(msg) = incoming else { break; };
                if matches!(msg, Message::Close(_)) { break; }
                if !matches!(msg, Message::Text(_)) { continue; }
                let Ok(v) = parse_text(&msg) else { continue; };
                match v["op"].as_i64() {
                    Some(5) => {
                        if let Some(ev) = map_event(&v["d"]) {
                            if events.send(ev).is_err() { break; }
                        }
                    }
                    Some(7) => {
                        let request_id = v["d"]["requestId"].as_str().unwrap_or_default().to_owned();
                        if let Some(reply) = pending.remove(&request_id) {
                            let _ = reply.send(map_response(&v["d"]));
                        }
                    }
                    _ => {}
                }
            }
            req = requests.recv() => {
                let Some(req) = req else {
                    break;
                };
                let request_id = format!("st-{}", counter.fetch_add(1, Ordering::Relaxed));
                let body = json!({
                    "op": 6,
                    "d": {
                        "requestType": req.request_type,
                        "requestId": request_id,
                        "requestData": req.request_data.unwrap_or(Value::Null),
                    }
                });
                if ws.send(Message::Text(body.to_string().into())).await.is_err() {
                    let _ = req.reply.send(Err(ObsError::Disconnected));
                    break;
                }
                pending.insert(request_id, req.reply);
            }
        }
    }
    for (_, reply) in pending.drain() {
        let _ = reply.send(Err(ObsError::Disconnected));
    }
}
fn map_event(d: &Value) -> Option<ObsEvent> {
    let event_type = d["eventType"].as_str()?;
    let data = &d["eventData"];
    let state = data["outputState"].as_str().unwrap_or_default();
    let path = data["outputPath"].as_str().map(str::to_owned);
    match event_type {
        "RecordStateChanged" => match state {
            "OBS_WEBSOCKET_OUTPUT_STARTED" => Some(ObsEvent::RecordStarted { path }),
            "OBS_WEBSOCKET_OUTPUT_STOPPED" => Some(ObsEvent::RecordStopped { path }),
            _ => None,
        },
        "RecordFileChanged" => Some(ObsEvent::RecordFileChanged {
            path: path.unwrap_or_default(),
        }),
        "StreamStateChanged" => match state {
            "OBS_WEBSOCKET_OUTPUT_STARTED" => Some(ObsEvent::StreamStarted),
            "OBS_WEBSOCKET_OUTPUT_STOPPED" => Some(ObsEvent::StreamStopped),
            _ => None,
        },
        _ => None,
    }
}
fn map_response(d: &Value) -> Result<Value> {
    let status = &d["requestStatus"];
    if status["result"].as_bool().unwrap_or(false) {
        Ok(d["responseData"].clone())
    } else {
        Err(ObsError::RequestRejected {
            request_type: d["requestType"].as_str().unwrap_or_default().to_owned(),
            message: status["comment"]
                .as_str()
                .unwrap_or("no comment")
                .to_owned(),
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn map_record_events() {
        let started = json!({
            "eventType": "RecordStateChanged",
            "eventData": {
                "outputActive": true,
                "outputState": "OBS_WEBSOCKET_OUTPUT_STARTED",
                "outputPath": "/home/u/Videos/a.mkv"
            }
        });
        assert_eq!(
            map_event(&started),
            Some(ObsEvent::RecordStarted {
                path: Some("/home/u/Videos/a.mkv".into())
            })
        );
        let stopped = json!({
            "eventType": "RecordStateChanged",
            "eventData": {
                "outputActive": false,
                "outputState": "OBS_WEBSOCKET_OUTPUT_STOPPED",
                "outputPath": "/home/u/Videos/a.mkv"
            }
        });
        assert_eq!(
            map_event(&stopped),
            Some(ObsEvent::RecordStopped {
                path: Some("/home/u/Videos/a.mkv".into())
            })
        );
        let paused = json!({
            "eventType": "RecordStateChanged",
            "eventData": {
                "outputState": "OBS_WEBSOCKET_OUTPUT_PAUSED"
            }
        });
        assert_eq!(map_event(&paused), None);
    }
    #[test]
    fn map_file_changed_and_stream() {
        let file = json!({
            "eventType": "RecordFileChanged",
            "eventData": { "outputPath": "/home/u/Videos/b.mkv" }
        });
        assert_eq!(
            map_event(&file),
            Some(ObsEvent::RecordFileChanged {
                path: "/home/u/Videos/b.mkv".into()
            })
        );
        let stream = json!({
            "eventType": "StreamStateChanged",
            "eventData": { "outputState": "OBS_WEBSOCKET_OUTPUT_STARTED" }
        });
        assert_eq!(map_event(&stream), Some(ObsEvent::StreamStarted));
    }
    #[test]
    fn auth_matches_protocol_example() {
        let auth = build_auth(
            "supersecret",
            &json!({
                "challenge": "IYkRbVgKMi6Zl4jRLgjKKA==",
                "salt": "LnH9KzU1Fqc7U3f7dMNvMF=="
            }),
        );
        let auth = auth.as_str().unwrap();
        let b64 = base64::engine::general_purpose::STANDARD;
        let secret = b64.encode(Sha256::digest(format!(
            "supersecret{}",
            "LnH9KzU1Fqc7U3f7dMNvMF=="
        )));
        let expected = b64.encode(Sha256::digest(format!("{secret}IYkRbVgKMi6Zl4jRLgjKKA==")));
        assert_eq!(auth, expected);
    }
    #[test]
    fn no_auth_without_password() {
        assert_eq!(
            build_auth("", &json!({ "challenge": "x", "salt": "y" })),
            Value::Null
        );
    }
}
