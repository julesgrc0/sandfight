use std::collections::BTreeMap;

use crate::signaling::SIGNAL_PROTOCOL_VERSION;
use crate::splitmix::SplitMix64;
use crate::{
    Fragmenter, HOST, JoinLink, PeerId, Reassembler, RelayKind, RoomCode, SignalEvent,
    SignalMetadata, SignalPayload, SignalingClient, SignalingServer, TransportEvent,
};

pub const GATHER_TIMEOUT_MS: u32 = 2_000;
pub const CONNECT_TIMEOUT_MS: u64 = 15_000;
pub const CHANNEL_ID: u16 = 0;
pub const FAST_CHANNEL_ID: u16 = 1;
pub const MAX_REASSEMBLED: usize = 8 * 1024 * 1024;
pub const MAX_PENDING_OFFERS: usize = 16;
pub const MAX_CONNECTIONS: usize = 24;
const MAX_PENDING_PER_SOURCE: usize = 2;
const MAX_OFFER_SDP: usize = 16_000;
const MAX_FAST_BYTES: usize = 1_200;
const PENDING_GRACE_MS: u64 = 4_000;
pub const DEFAULT_ICE: &[&str] = &[
    "stun:stun.l.google.com:19302",
    "stun:stun.cloudflare.com:3478",
];

const JOINER_CONN: ConnId = 1;

pub type ConnId = u32;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BackendCommand {
    OpenSocket {
        url: String,
    },
    SendText {
        text: String,
    },
    CloseSocket,
    CreatePeer {
        conn: ConnId,
        ice: Vec<String>,
    },
    CreateOffer {
        conn: ConnId,
        gather_timeout_ms: u32,
    },
    AcceptOffer {
        conn: ConnId,
        offer_sdp: String,
        gather_timeout_ms: u32,
    },
    AcceptAnswer {
        conn: ConnId,
        answer_sdp: String,
    },
    SendBytes {
        conn: ConnId,
        bytes: Vec<u8>,
    },
    SendFast {
        conn: ConnId,
        bytes: Vec<u8>,
    },
    ClosePeer {
        conn: ConnId,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BackendEvent {
    SocketOpen,
    SocketText(String),
    SocketClosed(String),
    Description { conn: ConnId, sdp: String },
    ChannelOpen { conn: ConnId },
    ChannelBytes { conn: ConnId, bytes: Vec<u8> },
    FastBytes { conn: ConnId, bytes: Vec<u8> },
    ChannelClosed { conn: ConnId },
    PeerFailed { conn: ConnId, reason: String },
}

pub enum Role {
    Host { code: RoomCode },
    Join { link: JoinLink, name: String },
}

enum Room {
    Free,
    Evict(ConnId),
}

struct Connection {
    created_ms: u64,
    peer: Option<PeerId>,
    source: Option<String>,
    answer_to: Option<(String, String)>,
    fragmenter: Fragmenter,
    reassembler: Reassembler,
}

impl Connection {
    fn new(created_ms: u64, answer_to: Option<(String, String)>) -> Connection {
        Connection {
            created_ms,
            peer: None,
            source: answer_to.as_ref().map(|(source, _)| source.clone()),
            answer_to,
            fragmenter: Fragmenter::new(),
            reassembler: Reassembler::new(MAX_REASSEMBLED),
        }
    }
}

pub struct RtcCore {
    signaling: SignalingClient,
    host_id: String,
    joiner_name: Option<String>,
    connection_id: String,
    ice: Vec<String>,
    connections: BTreeMap<ConnId, Connection>,
    next_conn: ConnId,
    next_peer: PeerId,
    accepting: bool,
    socket_open: bool,
    offer_sent: bool,
    answered: bool,
    joined: bool,
    failed: bool,
    events: Vec<TransportEvent>,
}

impl RtcCore {
    pub fn new(role: Role, server: SignalingServer, ice: Vec<String>, entropy: u64) -> RtcCore {
        let mut rng = SplitMix64::new(entropy);
        let token = format!("{:016x}", rng.next_u64());
        let connection_id = format!("sf-{:08x}", rng.next_u64() as u32);
        let (own_id, server, host_id, joiner_name) = match role {
            Role::Host { code } => (code.host_peer_id(), server, code.host_peer_id(), None),
            Role::Join { link, name } => {
                let server = link
                    .signaling
                    .as_deref()
                    .and_then(|spec| SignalingServer::parse(spec).ok())
                    .unwrap_or(server);
                (
                    link.code.joiner_peer_id(entropy),
                    server,
                    link.code.host_peer_id(),
                    Some(name),
                )
            }
        };
        RtcCore {
            signaling: SignalingClient::new(server, own_id, token),
            host_id,
            joiner_name,
            connection_id,
            ice,
            connections: BTreeMap::new(),
            next_conn: 1,
            next_peer: 1,
            accepting: true,
            socket_open: false,
            offer_sent: false,
            answered: false,
            joined: false,
            failed: false,
            events: Vec::new(),
        }
    }

    fn is_host(&self) -> bool {
        self.joiner_name.is_none()
    }

    pub fn start(&mut self, _now_ms: u64) -> Vec<BackendCommand> {
        vec![BackendCommand::OpenSocket {
            url: self.signaling.url(),
        }]
    }

    pub fn handle(&mut self, event: BackendEvent, now_ms: u64) -> Vec<BackendCommand> {
        let mut out = Vec::new();
        match event {
            BackendEvent::SocketOpen => self.socket_open = true,
            BackendEvent::SocketText(text) => {
                for signal in self.signaling.on_text(&text) {
                    self.on_signal(signal, now_ms, &mut out);
                }
            }
            BackendEvent::SocketClosed(_) => self.on_socket_closed(),
            BackendEvent::Description { conn, sdp } => self.on_description(conn, sdp, &mut out),
            BackendEvent::ChannelOpen { conn } => self.on_channel_open(conn, &mut out),
            BackendEvent::ChannelBytes { conn, bytes } => {
                self.on_channel_bytes(conn, &bytes, &mut out)
            }
            BackendEvent::FastBytes { conn, bytes } if bytes.len() <= MAX_FAST_BYTES => {
                let peer = self.connections.get(&conn).and_then(|found| found.peer);
                if let Some(peer) = peer {
                    self.events.push(TransportEvent::Message(peer, bytes));
                }
            }
            BackendEvent::FastBytes { .. } => {}
            BackendEvent::ChannelClosed { conn } => self.on_conn_lost(conn, None, &mut out),
            BackendEvent::PeerFailed { conn, reason } => {
                self.on_conn_lost(conn, Some(reason), &mut out)
            }
        }
        out
    }

    pub fn tick(&mut self, now_ms: u64) -> Vec<BackendCommand> {
        let mut out = Vec::new();
        if self.socket_open
            && let Some(text) = self.signaling.heartbeat_due(now_ms)
        {
            out.push(BackendCommand::SendText { text });
        }
        let stalled: Vec<ConnId> = self
            .connections
            .iter()
            .filter(|(_, connection)| {
                connection.peer.is_none()
                    && now_ms.saturating_sub(connection.created_ms) >= CONNECT_TIMEOUT_MS
            })
            .map(|(conn, _)| *conn)
            .collect();
        for conn in stalled {
            self.on_conn_lost(
                conn,
                Some("délai de connexion dépassé".to_string()),
                &mut out,
            );
        }
        out
    }

    pub fn send(&mut self, to: PeerId, payload: &[u8]) -> Vec<BackendCommand> {
        let Some((conn, connection)) = self
            .connections
            .iter_mut()
            .find(|(_, connection)| connection.peer == Some(to))
        else {
            return Vec::new();
        };
        let conn = *conn;
        connection
            .fragmenter
            .split(payload)
            .into_iter()
            .map(|bytes| BackendCommand::SendBytes { conn, bytes })
            .collect()
    }

    fn conn_of(&self, peer: PeerId) -> Option<ConnId> {
        self.connections
            .iter()
            .find(|(_, connection)| connection.peer == Some(peer))
            .map(|(conn, _)| *conn)
    }

    pub fn send_fast(&self, to: PeerId, payload: &[u8]) -> Option<BackendCommand> {
        self.conn_of(to).map(|conn| BackendCommand::SendFast {
            conn,
            bytes: payload.to_vec(),
        })
    }

    pub fn disconnect(&mut self, peer: PeerId) -> Vec<BackendCommand> {
        let Some(conn) = self.conn_of(peer) else {
            return Vec::new();
        };
        self.connections.remove(&conn);
        self.events.push(TransportEvent::Disconnected(peer));
        vec![BackendCommand::ClosePeer { conn }]
    }

    pub fn set_accepting(&mut self, accepting: bool) -> Vec<BackendCommand> {
        self.accepting = accepting;
        Vec::new()
    }

    pub fn drain_events(&mut self) -> Vec<TransportEvent> {
        std::mem::take(&mut self.events)
    }

    pub fn peers(&self) -> Vec<PeerId> {
        let mut peers: Vec<PeerId> = self
            .connections
            .values()
            .filter_map(|connection| connection.peer)
            .collect();
        peers.sort_unstable();
        peers
    }

    fn fail(&mut self, reason: String) {
        if !self.failed {
            self.failed = true;
            self.events.push(TransportEvent::Failed(reason));
        }
    }

    fn close_socket(&mut self, out: &mut Vec<BackendCommand>) {
        if self.socket_open {
            self.socket_open = false;
            out.push(BackendCommand::CloseSocket);
        }
    }

    fn on_signal(&mut self, signal: SignalEvent, now_ms: u64, out: &mut Vec<BackendCommand>) {
        match signal {
            SignalEvent::Ready => self.on_ready(now_ms, out),
            SignalEvent::Failed(reason) => self.fail(reason),
            SignalEvent::Relay {
                kind: RelayKind::Offer,
                src,
                payload,
            } => self.on_offer(src, payload, now_ms, out),
            SignalEvent::Relay {
                kind: RelayKind::Answer,
                src,
                payload,
            } => self.on_answer(&src, &payload, out),
            SignalEvent::Expired(src) => {
                if !self.is_host() && !self.joined && src == self.host_id {
                    self.fail("salon introuvable : vérifiez le code".to_string());
                    if self.connections.remove(&JOINER_CONN).is_some() {
                        out.push(BackendCommand::ClosePeer { conn: JOINER_CONN });
                    }
                    self.close_socket(out);
                }
            }
        }
    }

    fn on_ready(&mut self, now_ms: u64, out: &mut Vec<BackendCommand>) {
        if self.is_host() || self.connections.contains_key(&JOINER_CONN) {
            return;
        }
        self.connections
            .insert(JOINER_CONN, Connection::new(now_ms, None));
        out.push(BackendCommand::CreatePeer {
            conn: JOINER_CONN,
            ice: self.ice.clone(),
        });
        out.push(BackendCommand::CreateOffer {
            conn: JOINER_CONN,
            gather_timeout_ms: GATHER_TIMEOUT_MS,
        });
    }

    fn on_offer(
        &mut self,
        src: String,
        payload: SignalPayload,
        now_ms: u64,
        out: &mut Vec<BackendCommand>,
    ) {
        if !self.is_host() || !self.accepting || payload.sdp.len() > MAX_OFFER_SDP {
            return;
        }
        let Some(room) = self.room_for(&src, now_ms) else {
            return;
        };
        let conn = self.next_conn;
        let Some(next_conn) = conn.checked_add(1) else {
            return;
        };
        self.next_conn = next_conn;
        if let Room::Evict(stale) = room {
            self.connections.remove(&stale);
            out.push(BackendCommand::ClosePeer { conn: stale });
        }
        self.connections.insert(
            conn,
            Connection::new(now_ms, Some((src, payload.connection_id))),
        );
        out.push(BackendCommand::CreatePeer {
            conn,
            ice: self.ice.clone(),
        });
        out.push(BackendCommand::AcceptOffer {
            conn,
            offer_sdp: payload.sdp,
            gather_timeout_ms: GATHER_TIMEOUT_MS,
        });
    }

    fn room_for(&self, source: &str, now_ms: u64) -> Option<Room> {
        let pending = self
            .connections
            .iter()
            .filter(|(_, connection)| connection.peer.is_none());
        let from_source = pending
            .clone()
            .filter(|(_, connection)| connection.source.as_deref() == Some(source))
            .count();
        if from_source >= MAX_PENDING_PER_SOURCE {
            return None;
        }
        let mut staying = pending.clone().count();
        let total_full = self.connections.len() >= MAX_CONNECTIONS;
        let room = if staying >= MAX_PENDING_OFFERS || (total_full && staying > 0) {
            let (conn, oldest) = pending.min_by_key(|(_, connection)| connection.created_ms)?;
            if now_ms.saturating_sub(oldest.created_ms) < PENDING_GRACE_MS {
                return None;
            }
            staying -= 1;
            Room::Evict(*conn)
        } else if total_full {
            return None;
        } else {
            Room::Free
        };
        (staying < usize::from(PeerId::MAX - self.next_peer)).then_some(room)
    }

    fn on_answer(&mut self, src: &str, payload: &SignalPayload, out: &mut Vec<BackendCommand>) {
        let expected = !self.is_host()
            && !self.answered
            && src == self.host_id
            && payload.connection_id == self.connection_id
            && self.connections.contains_key(&JOINER_CONN);
        if expected {
            self.answered = true;
            out.push(BackendCommand::AcceptAnswer {
                conn: JOINER_CONN,
                answer_sdp: payload.sdp.clone(),
            });
        }
    }

    fn on_description(&mut self, conn: ConnId, sdp: String, out: &mut Vec<BackendCommand>) {
        let (kind, destination, connection_id, name) = match &self.joiner_name {
            Some(name) => {
                if conn != JOINER_CONN || self.offer_sent || !self.connections.contains_key(&conn) {
                    return;
                }
                self.offer_sent = true;
                (
                    RelayKind::Offer,
                    self.host_id.clone(),
                    self.connection_id.clone(),
                    Some(name.clone()),
                )
            }
            None => {
                let Some((destination, connection_id)) = self
                    .connections
                    .get_mut(&conn)
                    .and_then(|connection| connection.answer_to.take())
                else {
                    return;
                };
                (RelayKind::Answer, destination, connection_id, None)
            }
        };
        let payload = SignalPayload {
            sdp,
            connection_id,
            metadata: SignalMetadata {
                v: SIGNAL_PROTOCOL_VERSION,
                name,
            },
        };
        match self.signaling.relay(kind, &destination, &payload) {
            Ok(text) => out.push(BackendCommand::SendText { text }),
            Err(_) => {
                self.fail("description de connexion trop grosse".to_string());
                out.push(BackendCommand::ClosePeer { conn });
                self.connections.remove(&conn);
                self.close_socket(out);
            }
        }
    }

    fn on_channel_open(&mut self, conn: ConnId, out: &mut Vec<BackendCommand>) {
        let is_host = self.is_host();
        let Some(connection) = self.connections.get_mut(&conn) else {
            return;
        };
        if connection.peer.is_some() {
            return;
        }
        if is_host {
            let peer = self.next_peer;
            self.next_peer += 1;
            connection.peer = Some(peer);
            self.events.push(TransportEvent::Connected(peer));
        } else {
            connection.peer = Some(HOST);
            self.joined = true;
            self.events.push(TransportEvent::Connected(HOST));
            self.close_socket(out);
        }
    }

    fn on_channel_bytes(&mut self, conn: ConnId, bytes: &[u8], out: &mut Vec<BackendCommand>) {
        let Some(connection) = self.connections.get_mut(&conn) else {
            return;
        };
        let Some(peer) = connection.peer else {
            return;
        };
        match connection.reassembler.push(bytes) {
            Ok(Some(message)) => self.events.push(TransportEvent::Message(peer, message)),
            Ok(None) => {}
            Err(_) => {
                out.extend(self.disconnect(peer));
            }
        }
    }

    fn on_conn_lost(
        &mut self,
        conn: ConnId,
        failure: Option<String>,
        out: &mut Vec<BackendCommand>,
    ) {
        let Some(connection) = self.connections.remove(&conn) else {
            return;
        };
        if failure.is_some() {
            out.push(BackendCommand::ClosePeer { conn });
        }
        match connection.peer {
            Some(peer) => self.events.push(TransportEvent::Disconnected(peer)),
            None if !self.is_host() => {
                self.fail(failure.unwrap_or_else(|| "connexion au salon impossible".to_string()));
                self.close_socket(out);
            }
            None => {}
        }
    }

    fn on_socket_closed(&mut self) {
        self.socket_open = false;
        if self.is_host() {
            if self.next_peer == 1 {
                self.fail("connexion au serveur de mise en relation perdue".to_string());
            }
        } else if !self.joined {
            self.fail("connexion au serveur de mise en relation perdue".to_string());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_host_out_of_connection_ids_ignores_offers() {
        let code = RoomCode::generate(1);
        let mut host = RtcCore::new(
            Role::Host { code },
            SignalingServer::local(9000),
            Vec::new(),
            1,
        );
        host.next_conn = ConnId::MAX;
        let payload = SignalPayload {
            sdp: "v=0".to_string(),
            connection_id: "sf-1".to_string(),
            metadata: SignalMetadata::default(),
        };
        let mut out = Vec::new();
        host.on_offer("ana".to_string(), payload, 0, &mut out);
        assert!(out.is_empty());
        assert!(host.connections.is_empty());
    }
}
