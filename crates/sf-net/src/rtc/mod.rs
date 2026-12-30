mod core;
#[cfg(feature = "native-rtc")]
mod native;
mod records;
#[cfg(feature = "relay")]
mod relay;
mod transport;
#[cfg(target_os = "emscripten")]
mod web;

pub use self::core::{
    BackendCommand, BackendEvent, CHANNEL_ID, CONNECT_TIMEOUT_MS, ConnId, DEFAULT_ICE,
    FAST_CHANNEL_ID, MAX_CONNECTIONS, MAX_PENDING_OFFERS, MAX_REASSEMBLED, Role, RtcCore,
};
#[cfg(feature = "native-rtc")]
pub use self::native::NativeBackend;
pub use self::records::{HandleTable, PeerHandles, WebRecord, parse_record, translate_record};
#[cfg(feature = "relay")]
pub use self::relay::{Relay, RelayTraffic, Relayed};
pub use self::transport::{Backend, RtcTransport};
#[cfg(target_os = "emscripten")]
pub use self::web::WebBackend;
