mod code;
mod conditions;
mod fast_lane;
mod link;
mod memory;
#[cfg(not(target_os = "emscripten"))]
mod nearby;
mod rtc;
mod sctp;
mod signaling;
mod splitmix;
mod transport;
mod wire;

pub use code::{CODE_ALPHABET, CODE_LEN, CodeError, PEER_PREFIX, RoomCode};
pub use conditions::{Conditions, LinkProfile, NAMED_PROFILES};
pub use link::{JoinLink, LinkError};
pub use memory::{MemoryNetwork, MemoryTransport, Traffic};
#[cfg(not(target_os = "emscripten"))]
pub use nearby::{
    Card, Finder, LinkId, MAX_NEARBY_GUESTS, MemoryRadio, MemoryRadios, NEARBY_VERSION,
    NearbyTransport, Place, Radio, RadioCommand, RadioEvent,
};
#[cfg(feature = "native-rtc")]
pub use rtc::NativeBackend;
#[cfg(target_os = "emscripten")]
pub use rtc::WebBackend;
pub use rtc::{
    Backend, BackendCommand, BackendEvent, CHANNEL_ID, CONNECT_TIMEOUT_MS, ConnId, DEFAULT_ICE,
    FAST_CHANNEL_ID, GATHER_TIMEOUT_MS, HandleTable, MAX_REASSEMBLED, PeerHandles, Role, RtcCore,
    RtcTransport, WebRecord, parse_record, translate_record,
};
#[cfg(feature = "relay")]
pub use rtc::{Relay, RelayTraffic, Relayed};
pub use signaling::{
    CHANNEL_LABEL, FAST_CHANNEL_LABEL, HEARTBEAT_INTERVAL_MS, MAX_SIGNAL_FRAME,
    PEERJS_CLIENT_VERSION, PEERJS_KEY, RelayKind, SIGNAL_PROTOCOL_VERSION, ServerMessage,
    SignalError, SignalEvent, SignalMetadata, SignalPayload, SignalState, SignalingClient,
    SignalingServer, encode_heartbeat, encode_relay, parse_server_message, reconnect_delay_ms,
};
pub use transport::{HOST, PeerId, Transport, TransportEvent};
pub use wire::{
    FRAGMENT_HEADER, Fragmenter, MAX_PACKET, Reassembler, WireError, compress, decompress,
};
