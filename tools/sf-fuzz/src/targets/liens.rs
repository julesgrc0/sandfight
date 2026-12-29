use super::{kind, label};
use crate::engine::Target;
use sf_net::{JoinLink, RoomCode, SignalingServer};

pub fn target() -> Target {
    Target {
        name: "liens",
        corpus,
        run,
    }
}

fn corpus() -> Vec<Vec<u8>> {
    [
        "K7Q2PX",
        "sf://join/K7Q2PX",
        "SF://JOIN/k7q2px/",
        "sf://join/K7Q2PX?s=signal.example.org:9000",
        "sf://join/K7Q2PX?s=wss://signal.example.org",
        "https://sandfight.example/play#join=K7Q2PX",
        "https://sandfight.example/play#join=K7Q2PX&s=localhost:9000",
        "ws://localhost:9000",
        "wss://signal.example.org",
        "signal.example.org:443",
        "127.0.0.1:1",
    ]
    .iter()
    .map(|text| text.as_bytes().to_vec())
    .collect()
}

fn run(input: &[u8]) -> u64 {
    let text = String::from_utf8_lossy(input);
    let code = match RoomCode::parse(&text) {
        Ok(code) => {
            let _ = (code.host_peer_id(), code.joiner_peer_id(7));
            "code".to_string()
        }
        Err(error) => kind(&error),
    };
    let link = match JoinLink::parse(&text) {
        Ok(link) => {
            let _ = (
                link.to_sf_url(),
                link.to_web_url("https://exemple.org/play"),
            );
            "lien".to_string()
        }
        Err(error) => kind(&error),
    };
    let server = match SignalingServer::parse(&text) {
        Ok(server) => {
            let _ = (server.spec(), server.websocket_url("id", "jeton"));
            "serveur".to_string()
        }
        Err(error) => kind(&error),
    };
    label(&format!("{code}/{link}/{server}"))
}
