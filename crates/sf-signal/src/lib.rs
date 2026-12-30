mod limits;
mod registry;

use std::collections::BTreeMap;
use std::io;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use serde_json::{Map, Value, json};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc::{Receiver, channel};
use tokio::time::{Instant, sleep, sleep_until, timeout, timeout_at};
use tokio_tungstenite::tungstenite::Error as SocketError;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::handshake::server::{ErrorResponse, Request, Response};
use tokio_tungstenite::tungstenite::http::{StatusCode, header};
use tokio_tungstenite::tungstenite::protocol::CloseFrame;
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;
use tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode;
use tokio_tungstenite::{WebSocketStream, accept_hdr_async_with_config};

use limits::{Bucket, Gate, Place};
use registry::{Outgoing, Registration, Registry};

const CLOSE_DRAIN_TIMEOUT: Duration = Duration::from_millis(500);
const ACCEPT_RETRY_DELAY: Duration = Duration::from_millis(100);
const ID_TAKEN_FRAME: &str = r#"{"type":"ID-TAKEN","payload":{"msg":"ID is taken"}}"#;
const OPEN_FRAME: &str = r#"{"type":"OPEN"}"#;
const INVALID_ID_BODY: &str =
    r#"{"type":"INVALID-ID","payload":{"msg":"ID is required and cannot be 'null'"}}"#;
const FIREWALL_BODY: &str = "error code: 1020";

#[derive(Clone, Debug)]
pub struct ServerConfig {
    pub alive_timeout_ms: u64,
    pub max_frame_bytes: usize,
    pub strict_schema: bool,
    pub max_connections: usize,
    pub max_per_address: usize,
    pub frame_burst: u32,
    pub frames_per_second: u32,
    pub outbox_frames: usize,
    pub max_id_bytes: usize,
    pub handshake_timeout_ms: u64,
}

impl Default for ServerConfig {
    fn default() -> Self {
        ServerConfig {
            alive_timeout_ms: 60_000,
            max_frame_bytes: 20_000,
            strict_schema: true,
            max_connections: 4_096,
            max_per_address: 64,
            frame_burst: 60,
            frames_per_second: 10,
            outbox_frames: 128,
            max_id_bytes: 128,
            handshake_timeout_ms: 10_000,
        }
    }
}

pub async fn serve(listener: TcpListener, config: ServerConfig) -> io::Result<()> {
    let registry = Arc::new(Registry::default());
    let gate = Arc::new(Gate::default());
    loop {
        let (stream, address) = match listener.accept().await {
            Ok(accepted) => accepted,
            Err(error) => {
                log::warn!("connexion non accept\u{e9}e : {error}");
                sleep(ACCEPT_RETRY_DELAY).await;
                continue;
            }
        };
        let Some(place) = gate.admit(address.ip(), config.max_connections, config.max_per_address)
        else {
            log::debug!("connexion refus\u{e9}e, plafond atteint : {address}");
            continue;
        };
        tokio::spawn(handle_connection(
            stream,
            place,
            Arc::clone(&registry),
            config.clone(),
        ));
    }
}

fn percent_decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        let escaped = (bytes[index] == b'%')
            .then(|| bytes.get(index + 1..index + 3))
            .flatten()
            .and_then(|pair| std::str::from_utf8(pair).ok())
            .and_then(|pair| u8::from_str_radix(pair, 16).ok());
        match escaped {
            Some(byte) => {
                decoded.push(byte);
                index += 3;
            }
            None => {
                decoded.push(if bytes[index] == b'+' {
                    b' '
                } else {
                    bytes[index]
                });
                index += 1;
            }
        }
    }
    String::from_utf8_lossy(&decoded).into_owned()
}

fn query_parameters(query: &str) -> BTreeMap<String, String> {
    query
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .map(|(name, value)| (percent_decode(name), percent_decode(value)))
        .collect()
}

fn refusal(status: StatusCode, content_type: &str, body: &str) -> ErrorResponse {
    let mut response = ErrorResponse::new(Some(body.to_string()));
    *response.status_mut() = status;
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        content_type.parse().expect("static content type"),
    );
    response
}

struct Identity {
    id: String,
    token: String,
}

fn identify(request: &Request, max_id_bytes: usize) -> Result<Identity, ErrorResponse> {
    let uri = request.uri();
    if !uri.path().ends_with("/peerjs") {
        return Err(refusal(StatusCode::NOT_FOUND, "text/plain", "Not found"));
    }
    let parameters = query_parameters(uri.query().unwrap_or_default());
    let (Some(id), Some(token)) = (parameters.get("id"), parameters.get("token")) else {
        return Err(refusal(
            StatusCode::FORBIDDEN,
            "text/plain; charset=UTF-8",
            FIREWALL_BODY,
        ));
    };
    if id.is_empty() || id.len() > max_id_bytes || token.len() > max_id_bytes {
        return Err(refusal(
            StatusCode::BAD_REQUEST,
            "application/json; charset=utf-8",
            INVALID_ID_BODY,
        ));
    }
    Ok(Identity {
        id: id.clone(),
        token: token.clone(),
    })
}

type Socket = WebSocketStream<TcpStream>;

async fn close_socket(socket: &mut Socket, code: CloseCode) {
    let frame = CloseFrame {
        code,
        reason: "".into(),
    };
    let _ = timeout(CLOSE_DRAIN_TIMEOUT, async {
        if socket.send(Message::Close(Some(frame))).await.is_ok() {
            while let Some(Ok(_)) = socket.next().await {}
        }
    })
    .await;
}

async fn send_before(socket: &mut Socket, text: String, deadline: Instant) -> bool {
    matches!(
        timeout_at(deadline, socket.send(Message::text(text))).await,
        Ok(Ok(()))
    )
}

async fn handle_connection(
    stream: TcpStream,
    _place: Place,
    registry: Arc<Registry>,
    config: ServerConfig,
) {
    let identity = Arc::new(Mutex::new(None));
    let captured = Arc::clone(&identity);
    let max_id_bytes = config.max_id_bytes;
    let callback = move |request: &Request, response: Response| {
        let found = identify(request, max_id_bytes)?;
        *captured.lock().unwrap() = Some(found);
        Ok(response)
    };
    let limits = WebSocketConfig::default()
        .max_message_size(Some(config.max_frame_bytes))
        .max_frame_size(Some(config.max_frame_bytes));
    let handshake = accept_hdr_async_with_config(stream, callback, Some(limits));
    let patience = Duration::from_millis(config.handshake_timeout_ms);
    let Ok(Ok(mut socket)) = timeout(patience, handshake).await else {
        return;
    };
    let Some(Identity { id, token }) = identity.lock().unwrap().take() else {
        return;
    };
    let (outbox, inbox) = channel(config.outbox_frames.saturating_add(1));
    let connection = match registry.register(&id, &token, outbox) {
        Registration::Registered { connection } => connection,
        Registration::IdTaken => {
            let _ = socket.send(Message::text(ID_TAKEN_FRAME)).await;
            close_socket(&mut socket, CloseCode::Normal).await;
            return;
        }
    };
    if socket.send(Message::text(OPEN_FRAME)).await.is_err() {
        registry.unregister(&id, connection);
        return;
    }
    let closing = run_connection(&mut socket, inbox, &registry, &id, &config).await;
    registry.unregister(&id, connection);
    if let Some(code) = closing {
        close_socket(&mut socket, code).await;
    }
}

async fn run_connection(
    socket: &mut Socket,
    mut inbox: Receiver<Outgoing>,
    registry: &Registry,
    id: &str,
    config: &ServerConfig,
) -> Option<CloseCode> {
    let alive_timeout = Duration::from_millis(config.alive_timeout_ms);
    let mut deadline = Instant::now() + alive_timeout;
    let mut bucket = Bucket::new(config.frame_burst, config.frames_per_second, Instant::now());
    loop {
        tokio::select! {
            incoming = socket.next() => {
                let message = match incoming {
                    Some(Ok(message)) => message,
                    Some(Err(SocketError::Capacity(_))) => return Some(CloseCode::Size),
                    _ => return None,
                };
                if matches!(message, Message::Close(_)) {
                    return None;
                }
                if !bucket.take(Instant::now()) {
                    return Some(CloseCode::Policy);
                }
                let text = match message {
                    Message::Text(text) => text.as_str().to_string(),
                    Message::Binary(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
                    _ => continue,
                };
                deadline = Instant::now() + alive_timeout;
                match handle_frame(&text, registry, id, config) {
                    FrameOutcome::Handled => {}
                    FrameOutcome::Expired(frame) => {
                        if !send_before(socket, frame, deadline).await {
                            return None;
                        }
                    }
                    FrameOutcome::CloseSender => return Some(CloseCode::Normal),
                }
            }
            outgoing = inbox.recv() => {
                match outgoing {
                    Some(Outgoing::Text(text)) => {
                        if !send_before(socket, text, deadline).await {
                            return None;
                        }
                    }
                    Some(Outgoing::Close(code)) => return Some(code),
                    None => return None,
                }
            }
            _ = sleep_until(deadline) => return Some(CloseCode::Normal),
        }
    }
}

enum FrameOutcome {
    Handled,
    Expired(String),
    CloseSender,
}

fn handle_frame(
    text: &str,
    registry: &Registry,
    sender: &str,
    config: &ServerConfig,
) -> FrameOutcome {
    let Ok(Value::Object(mut frame)) = serde_json::from_str::<Value>(text) else {
        return FrameOutcome::Handled;
    };
    let frame_type = frame
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or_default();
    match frame_type {
        "OFFER" | "ANSWER" | "CANDIDATE" => {
            if config.strict_schema && !satisfies_schema(&frame) {
                return FrameOutcome::CloseSender;
            }
            let Some(destination) = frame.get("dst").and_then(Value::as_str).map(str::to_string)
            else {
                return FrameOutcome::Handled;
            };
            frame.insert("src".to_string(), Value::String(sender.to_string()));
            let relayed = Value::Object(frame).to_string();
            if registry.deliver(&destination, relayed) {
                FrameOutcome::Handled
            } else {
                FrameOutcome::Expired(expire_frame(sender, &destination))
            }
        }
        "LEAVE" | "EXPIRE" if config.strict_schema => FrameOutcome::CloseSender,
        _ => FrameOutcome::Handled,
    }
}

fn expire_frame(sender: &str, offline: &str) -> String {
    format!(
        r#"{{"type":"EXPIRE","dst":{},"src":{}}}"#,
        json!(sender),
        json!(offline)
    )
}

fn is_valid_sdp(sdp: &str) -> bool {
    let mut lines = sdp.split('\n').map(|line| line.trim_end_matches('\r'));
    lines.next() == Some("v=0") && {
        let rest: Vec<&str> = lines.collect();
        ["o=", "s=", "t="]
            .iter()
            .all(|prefix| rest.iter().any(|line| line.starts_with(prefix)))
    }
}

fn string_of<'a>(object: &'a Map<String, Value>, key: &str) -> Option<&'a str> {
    object.get(key)?.as_str()
}

fn satisfies_schema(frame: &Map<String, Value>) -> bool {
    if frame.get("dst").and_then(Value::as_str).is_none() {
        return false;
    }
    let Some(payload) = frame.get("payload").and_then(Value::as_object) else {
        return false;
    };
    let carries_connection = string_of(payload, "connectionId").is_some()
        && matches!(string_of(payload, "type"), Some("data" | "media"));
    if !carries_connection {
        return false;
    }
    match string_of(frame, "type") {
        Some("OFFER") => {
            has_session(payload, "offer")
                && string_of(payload, "label").is_some()
                && string_of(payload, "serialization").is_some()
                && payload.get("reliable").is_none_or(Value::is_boolean)
        }
        Some("ANSWER") => has_session(payload, "answer"),
        _ => payload
            .get("candidate")
            .and_then(Value::as_object)
            .is_some_and(|candidate| string_of(candidate, "candidate").is_some()),
    }
}

fn has_session(payload: &Map<String, Value>, sdp_type: &str) -> bool {
    payload
        .get("sdp")
        .and_then(Value::as_object)
        .is_some_and(|sdp| {
            string_of(sdp, "type") == Some(sdp_type)
                && string_of(sdp, "sdp").is_some_and(is_valid_sdp)
        })
}
