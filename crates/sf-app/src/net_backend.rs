#[cfg(not(target_os = "emscripten"))]
use crate::nearby::AppRadio;
#[cfg(any(debug_assertions, feature = "profile"))]
use sf_net::MemoryTransport;
#[cfg(target_os = "emscripten")]
use sf_net::WebBackend;
#[cfg(not(target_os = "emscripten"))]
use sf_net::{Card, NEARBY_VERSION, NativeBackend, NearbyTransport};
use sf_net::{
    DEFAULT_ICE, JoinLink, PeerId, Role, RoomCode, RtcCore, RtcTransport, SignalingServer,
    Transport, TransportEvent,
};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

#[cfg(not(target_os = "emscripten"))]
pub type RealTransport = RtcTransport<NativeBackend>;
#[cfg(target_os = "emscripten")]
pub type RealTransport = RtcTransport<WebBackend>;

pub enum AppTransport {
    Real(Box<RealTransport>),
    #[cfg(not(target_os = "emscripten"))]
    Nearby(Box<NearbyTransport<AppRadio>>),
    #[cfg(any(debug_assertions, feature = "profile"))]
    Simulated(MemoryTransport),
}

impl Transport for AppTransport {
    fn poll(&mut self, out: &mut Vec<TransportEvent>) {
        match self {
            AppTransport::Real(transport) => transport.poll(out),
            #[cfg(not(target_os = "emscripten"))]
            AppTransport::Nearby(transport) => transport.poll(out),
            #[cfg(any(debug_assertions, feature = "profile"))]
            AppTransport::Simulated(transport) => transport.poll(out),
        }
    }

    fn send(&mut self, to: PeerId, payload: &[u8]) {
        match self {
            AppTransport::Real(transport) => transport.send(to, payload),
            #[cfg(not(target_os = "emscripten"))]
            AppTransport::Nearby(transport) => transport.send(to, payload),
            #[cfg(any(debug_assertions, feature = "profile"))]
            AppTransport::Simulated(transport) => transport.send(to, payload),
        }
    }

    fn send_fast(&mut self, to: PeerId, payload: &[u8]) {
        match self {
            AppTransport::Real(transport) => transport.send_fast(to, payload),
            #[cfg(not(target_os = "emscripten"))]
            AppTransport::Nearby(transport) => transport.send_fast(to, payload),
            #[cfg(any(debug_assertions, feature = "profile"))]
            AppTransport::Simulated(transport) => transport.send_fast(to, payload),
        }
    }

    fn disconnect(&mut self, peer: PeerId) {
        match self {
            AppTransport::Real(transport) => transport.disconnect(peer),
            #[cfg(not(target_os = "emscripten"))]
            AppTransport::Nearby(transport) => transport.disconnect(peer),
            #[cfg(any(debug_assertions, feature = "profile"))]
            AppTransport::Simulated(transport) => transport.disconnect(peer),
        }
    }

    fn peers(&self) -> Vec<PeerId> {
        match self {
            AppTransport::Real(transport) => transport.peers(),
            #[cfg(not(target_os = "emscripten"))]
            AppTransport::Nearby(transport) => transport.peers(),
            #[cfg(any(debug_assertions, feature = "profile"))]
            AppTransport::Simulated(transport) => transport.peers(),
        }
    }

    fn set_open(&mut self, open: bool) {
        match self {
            AppTransport::Real(transport) => transport.set_open(open),
            #[cfg(not(target_os = "emscripten"))]
            AppTransport::Nearby(transport) => transport.set_open(open),
            #[cfg(any(debug_assertions, feature = "profile"))]
            AppTransport::Simulated(transport) => transport.set_open(open),
        }
    }
}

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
    signal_from_query(&crate::web::page_search()).unwrap_or_else(SignalingServer::public_cloud)
}

pub fn signal_from_query(query: &str) -> Option<SignalingServer> {
    query
        .trim_start_matches('?')
        .split('&')
        .find_map(|pair| pair.strip_prefix("signal="))
        .and_then(|spec| SignalingServer::parse(spec).ok())
}

pub fn shared_link(code: RoomCode, server: &SignalingServer) -> JoinLink {
    let signaling = (*server != SignalingServer::public_cloud()).then(|| server.spec());
    JoinLink { code, signaling }
}

#[cfg(not(target_os = "emscripten"))]
fn open(core: RtcCore) -> AppTransport {
    AppTransport::Real(Box::new(RtcTransport::new(core, NativeBackend::spawn())))
}

#[cfg(target_os = "emscripten")]
fn open(core: RtcCore) -> AppTransport {
    AppTransport::Real(Box::new(RtcTransport::new(core, WebBackend::new())))
}

pub fn host_transport(code: RoomCode, server: SignalingServer) -> AppTransport {
    open(RtcCore::new(
        Role::Host { code },
        server,
        ice_servers(),
        entropy(),
    ))
}

#[cfg(not(target_os = "emscripten"))]
pub fn nearby_host_transport(radio: AppRadio, name: &str) -> AppTransport {
    let card = Card {
        version: NEARBY_VERSION,
        name: name.to_string(),
    };
    AppTransport::Nearby(Box::new(NearbyTransport::host(radio, &card)))
}

#[cfg(not(target_os = "emscripten"))]
pub fn nearby_join_transport(radio: AppRadio, place: &str) -> AppTransport {
    AppTransport::Nearby(Box::new(NearbyTransport::join(radio, place)))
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

#[cfg(test)]
mod tests {
    use super::*;
    use sf_net::{Finder, MemoryRadios};

    #[test]
    fn signal_query_reads_the_signal_parameter() {
        let server = signal_from_query("?signal=127.0.0.1:9001").unwrap();
        assert_eq!(server, SignalingServer::parse("127.0.0.1:9001").unwrap());
        assert_eq!(
            signal_from_query("?a=1&signal=ws://localhost:9002&b=2")
                .unwrap()
                .port,
            9002
        );
        assert_eq!(
            signal_from_query("signal=localhost:9003").unwrap().port,
            9003
        );
        assert!(signal_from_query("").is_none());
        assert!(signal_from_query("?a=1").is_none());
        assert!(signal_from_query("?signal=").is_none());
        assert!(signal_from_query("?signal=bad host").is_none());
    }

    #[test]
    fn a_nearby_transport_stops_being_visible_once_closed() {
        let radios = MemoryRadios::new(1);
        let mut host = nearby_host_transport(radios.radio("hôte"), "Zoé");
        let seen = |host: &mut AppTransport, name: &str| {
            let mut finder = Finder::new(radios.radio(name));
            for _ in 0..30 {
                radios.advance(100);
                host.poll(&mut Vec::new());
                finder.poll();
            }
            finder
                .places()
                .iter()
                .map(|place| place.name.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(seen(&mut host, "avant"), ["Zoé"]);
        host.set_open(false);
        assert!(seen(&mut host, "après").is_empty());
    }

    #[test]
    fn the_typed_name_is_the_one_on_the_card() {
        for (typed, shown) in [("  Camille ", "Camille"), ("   ", "Joueur")] {
            let radios = MemoryRadios::new(2);
            let name = crate::online::join_form_state("", typed).name;
            let _host = nearby_host_transport(radios.radio("hôte"), &name);
            let mut finder = Finder::new(radios.radio("chercheur"));
            for _ in 0..30 {
                radios.advance(100);
                finder.poll();
            }
            assert_eq!(finder.places()[0].name, shown);
        }
    }

    #[test]
    fn shared_link_carries_a_custom_server_only() {
        let code = RoomCode::parse("K7Q2PX").unwrap();
        let public = shared_link(code.clone(), &SignalingServer::public_cloud());
        assert_eq!(public.signaling, None);
        let custom = shared_link(code, &SignalingServer::local(9001));
        assert_eq!(custom.signaling.as_deref(), Some("ws://127.0.0.1:9001"));
        assert_eq!(custom.to_sf_url(), "sf://join/K7Q2PX?s=ws://127.0.0.1:9001");
        assert_eq!(JoinLink::parse(&custom.to_sf_url()).unwrap(), custom);
        let web = custom.to_web_url("http://127.0.0.1:8093/");
        assert_eq!(JoinLink::parse(&web).unwrap(), custom);
    }
}
