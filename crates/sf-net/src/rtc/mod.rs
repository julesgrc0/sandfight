mod core;
#[cfg(feature = "native-rtc")]
mod native;
mod records;
mod transport;
#[cfg(target_os = "emscripten")]
mod web;

pub use self::core::{
    BackendCommand, BackendEvent, CHANNEL_ID, CONNECT_TIMEOUT_MS, ConnId, DEFAULT_ICE,
    GATHER_TIMEOUT_MS, MAX_REASSEMBLED, Role, RtcCore,
};
#[cfg(feature = "native-rtc")]
pub use self::native::NativeBackend;
pub use self::records::{HandleTable, WebRecord, parse_record, translate_record};
pub use self::transport::{Backend, RtcTransport};
#[cfg(target_os = "emscripten")]
pub use self::web::WebBackend;
