use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

pub const PEERJS_CLIENT_VERSION: &str = "1.5.4";
pub const PEERJS_KEY: &str = "peerjs";
pub const HEARTBEAT_INTERVAL_MS: u64 = 5_000;
pub const MAX_SIGNAL_FRAME: usize = 20_000;
pub const SIGNAL_PROTOCOL_VERSION: u32 = 1;
pub const CHANNEL_LABEL: &str = "sandfight";
pub const FAST_CHANNEL_LABEL: &str = "sandfight-rapide";

const SECURE_PORT: u16 = 443;
const INSECURE_PORT: u16 = 80;
const MAX_RECONNECT_DELAY_MS: u64 = 60_000;
const RECONNECT_BASE_MS: u64 = 1_000;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignalingServer {
    pub host: String,
    pub port: u16,
    pub secure: bool,
    pub path: String,
    pub key: String,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum SignalError {
    #[error("message de signalisation illisible")]
    Malformed,
    #[error("serveur de signalisation invalide : {0}")]
    BadServer(String),
    #[error("message de signalisation trop gros : {0} octets")]
    TooLarge(usize),
}

fn percent_encode(value: &str) -> String {
    let mut encoded = String::with_capacity(value.len());
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                encoded.push(char::from(byte))
            }
            _ => encoded.push_str(&format!("%{byte:02X}")),
        }
    }
    encoded
}

fn default_port(secure: bool) -> u16 {
    if secure { SECURE_PORT } else { INSECURE_PORT }
}

impl SignalingServer {
    pub fn public_cloud() -> SignalingServer {
        SignalingServer {
            host: "0.peerjs.com".to_string(),
            port: SECURE_PORT,
            secure: true,
            path: "/".to_string(),
            key: PEERJS_KEY.to_string(),
        }
    }

    pub fn local(port: u16) -> SignalingServer {
        SignalingServer {
            host: "127.0.0.1".to_string(),
            port,
            secure: false,
            path: "/".to_string(),
            key: PEERJS_KEY.to_string(),
        }
    }

    pub fn parse(spec: &str) -> Result<SignalingServer, SignalError> {
        let bad = || SignalError::BadServer(spec.to_string());
        let (explicit_secure, rest) = if let Some(rest) = spec.strip_prefix("wss://") {
            (Some(true), rest)
        } else if let Some(rest) = spec.strip_prefix("ws://") {
            (Some(false), rest)
        } else {
            (None, spec)
        };
        let (host, explicit_port) = match rest.split_once(':') {
            Some((host, port)) => {
                let port: u16 = port.parse().map_err(|_| bad())?;
                if port == 0 {
                    return Err(bad());
                }
                (host, Some(port))
            }
            None => (rest, None),
        };
        let valid_host = !host.is_empty()
            && host
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-');
        if !valid_host {
            return Err(bad());
        }
        let secure = explicit_secure.unwrap_or(match explicit_port {
            Some(port) => port == SECURE_PORT,
            None => true,
        });
        Ok(SignalingServer {
            host: host.to_string(),
            port: explicit_port.unwrap_or(default_port(secure)),
            secure,
            path: "/".to_string(),
            key: PEERJS_KEY.to_string(),
        })
    }

    pub fn spec(&self) -> String {
        let scheme = if self.secure { "wss" } else { "ws" };
        if self.port == default_port(self.secure) {
            format!("{scheme}://{}", self.host)
        } else {
            format!("{scheme}://{}:{}", self.host, self.port)
        }
    }

    pub fn websocket_url(&self, peer_id: &str, token: &str) -> String {
        let scheme = if self.secure { "wss" } else { "ws" };
        let port = if self.port == default_port(self.secure) {
            String::new()
        } else {
            format!(":{}", self.port)
        };
        format!(
            "{scheme}://{}{port}{}peerjs?key={}&id={}&token={}&version={PEERJS_CLIENT_VERSION}",
            self.host,
            self.path,
            percent_encode(&self.key),
            percent_encode(peer_id),
            percent_encode(token),
        )
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum RelayKind {
    Offer,
    Answer,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignalMetadata {
    pub v: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignalPayload {
    pub sdp: String,
    pub connection_id: String,
    pub metadata: SignalMetadata,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ServerMessage {
    Open,
    IdTaken,
    Error(String),
    Relay {
        kind: RelayKind,
        src: String,
        payload: SignalPayload,
    },
    Expire {
        src: String,
    },
    Ignored,
}

fn string_field(object: &Map<String, Value>, key: &str) -> Option<String> {
    object.get(key)?.as_str().map(str::to_string)
}

fn parse_relay(kind: RelayKind, object: &Map<String, Value>) -> Option<ServerMessage> {
    let src = string_field(object, "src")?;
    let payload = object.get("payload")?.as_object()?;
    let sdp = payload.get("sdp")?.as_object()?;
    let expected_sdp_type = match kind {
        RelayKind::Offer => "offer",
        RelayKind::Answer => "answer",
    };
    if sdp.get("type")?.as_str()? != expected_sdp_type {
        return None;
    }
    let metadata = payload
        .get("metadata")
        .and_then(|value| serde_json::from_value(value.clone()).ok())
        .unwrap_or_default();
    Some(ServerMessage::Relay {
        kind,
        src,
        payload: SignalPayload {
            sdp: string_field(sdp, "sdp")?,
            connection_id: string_field(payload, "connectionId")?,
            metadata,
        },
    })
}

fn payload_message(object: &Map<String, Value>) -> String {
    object
        .get("payload")
        .and_then(Value::as_object)
        .and_then(|payload| string_field(payload, "msg"))
        .unwrap_or_default()
}

pub fn parse_server_message(text: &str) -> Result<ServerMessage, SignalError> {
    let value: Value = serde_json::from_str(text).map_err(|_| SignalError::Malformed)?;
    let object = value.as_object().ok_or(SignalError::Malformed)?;
    let message = match object.get("type").and_then(Value::as_str) {
        Some("OPEN") => ServerMessage::Open,
        Some("ID-TAKEN") => ServerMessage::IdTaken,
        Some("ERROR" | "INVALID-ID") => ServerMessage::Error(payload_message(object)),
        Some("OFFER") => parse_relay(RelayKind::Offer, object).unwrap_or(ServerMessage::Ignored),
        Some("ANSWER") => parse_relay(RelayKind::Answer, object).unwrap_or(ServerMessage::Ignored),
        Some("EXPIRE") => match string_field(object, "src") {
            Some(src) => ServerMessage::Expire { src },
            None => ServerMessage::Ignored,
        },
        _ => ServerMessage::Ignored,
    };
    Ok(message)
}

pub fn encode_relay(
    kind: RelayKind,
    dst: &str,
    payload: &SignalPayload,
) -> Result<String, SignalError> {
    let metadata = serde_json::to_value(&payload.metadata).map_err(|_| SignalError::Malformed)?;
    let frame = match kind {
        RelayKind::Offer => json!({
            "type": "OFFER",
            "dst": dst,
            "payload": {
                "sdp": {"type": "offer", "sdp": payload.sdp},
                "type": "data",
                "connectionId": payload.connection_id,
                "label": CHANNEL_LABEL,
                "serialization": "binary",
                "reliable": true,
                "metadata": metadata,
            },
        }),
        RelayKind::Answer => json!({
            "type": "ANSWER",
            "dst": dst,
            "payload": {
                "sdp": {"type": "answer", "sdp": payload.sdp},
                "type": "data",
                "connectionId": payload.connection_id,
                "metadata": metadata,
            },
        }),
    };
    let text = frame.to_string();
    if text.len() > MAX_SIGNAL_FRAME {
        return Err(SignalError::TooLarge(text.len()));
    }
    Ok(text)
}

pub fn encode_heartbeat() -> String {
    json!({"type": "HEARTBEAT"}).to_string()
}

pub fn reconnect_delay_ms(attempt: u32) -> u64 {
    let multiplier = 1u64.checked_shl(attempt).unwrap_or(u64::MAX);
    RECONNECT_BASE_MS
        .saturating_mul(multiplier)
        .min(MAX_RECONNECT_DELAY_MS)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SignalState {
    Connecting,
    Open,
    Failed(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SignalEvent {
    Ready,
    Failed(String),
    Relay {
        kind: RelayKind,
        src: String,
        payload: SignalPayload,
    },
    Expired(String),
}

pub struct SignalingClient {
    server: SignalingServer,
    peer_id: String,
    token: String,
    state: SignalState,
    heartbeat_baseline_ms: Option<u64>,
}

impl SignalingClient {
    pub fn new(server: SignalingServer, peer_id: String, token: String) -> SignalingClient {
        SignalingClient {
            server,
            peer_id,
            token,
            state: SignalState::Connecting,
            heartbeat_baseline_ms: None,
        }
    }

    pub fn url(&self) -> String {
        self.server.websocket_url(&self.peer_id, &self.token)
    }

    pub fn peer_id(&self) -> &str {
        &self.peer_id
    }

    pub fn state(&self) -> &SignalState {
        &self.state
    }

    pub fn on_text(&mut self, text: &str) -> Vec<SignalEvent> {
        let Ok(message) = parse_server_message(text) else {
            return Vec::new();
        };
        match message {
            ServerMessage::Open => {
                self.state = SignalState::Open;
                vec![SignalEvent::Ready]
            }
            ServerMessage::IdTaken => {
                self.fail("identifiant d\u{e9}j\u{e0} utilis\u{e9}".to_string())
            }
            ServerMessage::Error(reason) => self.fail(reason),
            ServerMessage::Relay { kind, src, payload } => {
                vec![SignalEvent::Relay { kind, src, payload }]
            }
            ServerMessage::Expire { src } => vec![SignalEvent::Expired(src)],
            ServerMessage::Ignored => Vec::new(),
        }
    }

    fn fail(&mut self, reason: String) -> Vec<SignalEvent> {
        self.state = SignalState::Failed(reason.clone());
        vec![SignalEvent::Failed(reason)]
    }

    pub fn heartbeat_due(&mut self, now_ms: u64) -> Option<String> {
        if self.state != SignalState::Open {
            return None;
        }
        let Some(baseline) = self.heartbeat_baseline_ms else {
            self.heartbeat_baseline_ms = Some(now_ms);
            return None;
        };
        if now_ms >= baseline.saturating_add(HEARTBEAT_INTERVAL_MS) {
            self.heartbeat_baseline_ms = Some(now_ms);
            Some(encode_heartbeat())
        } else {
            None
        }
    }

    pub fn relay(
        &self,
        kind: RelayKind,
        dst: &str,
        payload: &SignalPayload,
    ) -> Result<String, SignalError> {
        encode_relay(kind, dst, payload)
    }
}
