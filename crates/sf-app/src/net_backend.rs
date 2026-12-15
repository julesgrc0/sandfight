#[cfg(not(target_os = "emscripten"))]
use sf_net::NativeBackend;
#[cfg(target_os = "emscripten")]
use sf_net::WebBackend;
use sf_net::{DEFAULT_ICE, JoinLink, Role, RoomCode, RtcCore, RtcTransport, SignalingServer};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

#[cfg(not(target_os = "emscripten"))]
pub type AppTransport = RtcTransport<NativeBackend>;
#[cfg(target_os = "emscripten")]
pub type AppTransport = RtcTransport<WebBackend>;

static CONNECTIONS_OPENED: AtomicU64 = AtomicU64::new(0);

fn entropy() -> u64 {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos() as u64);
    let opened = CONNECTIONS_OPENED.fetch_add(1, Ordering::Relaxed);
    nanos ^ opened.wrapping_mul(0x9E37_79B9_7F4A_7C15)
}

fn ice_servers() -> Vec<String> {
    DEFAULT_ICE
        .iter()
        .map(|server| (*server).to_string())
        .collect()
}

#[cfg(not(target_os = "emscripten"))]
pub fn default_server() -> SignalingServer {
    std::env::var("SF_SIGNAL")
        .ok()
        .and_then(|spec| SignalingServer::parse(&spec).ok())
        .unwrap_or_else(SignalingServer::public_cloud)
}

#[cfg(target_os = "emscripten")]
pub fn default_server() -> SignalingServer {
    SignalingServer::public_cloud()
}

#[cfg(not(target_os = "emscripten"))]
fn open(core: RtcCore) -> AppTransport {
    RtcTransport::new(core, NativeBackend::spawn())
}

#[cfg(target_os = "emscripten")]
fn open(core: RtcCore) -> AppTransport {
    RtcTransport::new(core, WebBackend::new())
}

pub fn host_transport(code: RoomCode, server: SignalingServer) -> AppTransport {
    open(RtcCore::new(
        Role::Host { code },
        server,
        ice_servers(),
        entropy(),
    ))
}

pub fn new_room_code() -> RoomCode {
    RoomCode::generate(entropy())
}

pub fn join_transport(link: &JoinLink, name: &str) -> AppTransport {
    let server = link
        .signaling
        .as_deref()
        .and_then(|spec| SignalingServer::parse(spec).ok())
        .unwrap_or_else(default_server);
    open(RtcCore::new(
        Role::Join {
            link: link.clone(),
            name: name.to_string(),
        },
        server,
        ice_servers(),
        entropy(),
    ))
}
