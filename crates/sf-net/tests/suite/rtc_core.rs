use crate::support::Hub;
use sf_net::{
    BackendCommand, BackendEvent, CONNECT_TIMEOUT_MS, HEARTBEAT_INTERVAL_MS, HOST, JoinLink,
    MAX_CONNECTIONS, MAX_PACKET, MAX_PENDING_OFFERS, RelayKind, Role, RoomCode, RtcCore,
    SignalMetadata, SignalPayload, SignalingServer, TransportEvent, encode_heartbeat, encode_relay,
};

const NOW: u64 = 0;

fn code() -> RoomCode {
    RoomCode::generate(0x1234_5678)
}

fn host_core() -> RtcCore {
    RtcCore::new(
        Role::Host { code: code() },
        SignalingServer::local(9000),
        Vec::new(),
        1,
    )
}

fn joiner_core(entropy: u64, name: &str) -> RtcCore {
    let link = JoinLink {
        code: code(),
        signaling: None,
    };
    RtcCore::new(
        Role::Join {
            link,
            name: name.to_string(),
        },
        SignalingServer::local(9000),
        Vec::new(),
        entropy,
    )
}

fn start_one(hub: &mut Hub, cores: &mut [RtcCore], index: usize) {
    for command in cores[index].start(NOW) {
        hub.execute(index, command);
    }
}

fn pump(hub: &mut Hub, cores: &mut [RtcCore]) {
    loop {
        let mut busy = false;
        for (index, core) in cores.iter_mut().enumerate() {
            for event in hub.take(index) {
                busy = true;
                for command in core.handle(event, NOW) {
                    hub.execute(index, command);
                }
            }
        }
        if !busy {
            break;
        }
    }
}

fn send_through(hub: &mut Hub, cores: &mut [RtcCore], from: usize, to: u16, payload: &[u8]) {
    for command in cores[from].send(to, payload) {
        hub.execute(from, command);
    }
}

fn open_signaling(core: &mut RtcCore) -> Vec<BackendCommand> {
    core.start(NOW);
    core.handle(BackendEvent::SocketOpen, NOW);
    core.handle(
        BackendEvent::SocketText("{\"type\":\"OPEN\"}".to_string()),
        NOW,
    )
}

#[test]
fn host_and_two_joiners_connect() {
    let mut hub = Hub::new(3);
    let mut cores = vec![host_core(), joiner_core(11, "Ana"), joiner_core(22, "Bob")];
    for index in 0..3 {
        start_one(&mut hub, &mut cores, index);
    }
    pump(&mut hub, &mut cores);

    assert_eq!(
        cores[0].drain_events(),
        vec![TransportEvent::Connected(1), TransportEvent::Connected(2)]
    );
    assert_eq!(cores[0].peers(), vec![1, 2]);
    for joiner in [1, 2] {
        assert_eq!(
            cores[joiner].drain_events(),
            vec![TransportEvent::Connected(HOST)]
        );
        assert_eq!(cores[joiner].peers(), vec![HOST]);
    }
}

#[test]
fn joiners_close_their_socket_once_connected() {
    let mut core = joiner_core(5, "Ana");
    let commands = open_signaling(&mut core);
    assert!(matches!(
        commands[0],
        BackendCommand::CreatePeer { conn: 1, .. }
    ));
    assert!(matches!(
        commands[1],
        BackendCommand::CreateOffer { conn: 1, .. }
    ));
    let commands = core.handle(BackendEvent::ChannelOpen { conn: 1 }, NOW);
    assert_eq!(commands, vec![BackendCommand::CloseSocket]);
}

#[test]
fn messages_round_trip_and_reassemble() {
    let mut hub = Hub::new(2);
    let mut cores = vec![host_core(), joiner_core(11, "Ana")];
    for index in 0..2 {
        start_one(&mut hub, &mut cores, index);
    }
    pump(&mut hub, &mut cores);
    cores[0].drain_events();
    cores[1].drain_events();

    let down: Vec<u8> = (0..100_000u32).map(|value| (value % 251) as u8).collect();
    let up: Vec<u8> = (0..100_000u32).map(|value| (value % 241) as u8).collect();
    let fragments = cores[0].send(1, &down);
    assert!(fragments.len() > 1);
    for command in &fragments {
        match command {
            BackendCommand::SendBytes { bytes, .. } => assert!(bytes.len() <= MAX_PACKET),
            other => panic!("unexpected command {other:?}"),
        }
    }
    for command in fragments {
        hub.execute(0, command);
    }
    send_through(&mut hub, &mut cores, 1, HOST, &up);
    pump(&mut hub, &mut cores);

    assert_eq!(
        cores[1].drain_events(),
        vec![TransportEvent::Message(HOST, down)]
    );
    assert_eq!(
        cores[0].drain_events(),
        vec![TransportEvent::Message(1, up)]
    );
}

#[test]
fn closed_host_ignores_offers() {
    let mut hub = Hub::new(2);
    let mut cores = vec![host_core(), joiner_core(11, "Ana")];
    start_one(&mut hub, &mut cores, 0);
    pump(&mut hub, &mut cores);
    assert!(cores[0].set_accepting(false).is_empty());
    start_one(&mut hub, &mut cores, 1);
    pump(&mut hub, &mut cores);

    assert!(cores[0].drain_events().is_empty());
    assert!(cores[0].peers().is_empty());
    assert!(cores[1].peers().is_empty());
}

#[test]
fn unknown_code_fails_once() {
    let mut hub = Hub::new(1);
    let mut cores = vec![joiner_core(11, "Ana")];
    start_one(&mut hub, &mut cores, 0);
    pump(&mut hub, &mut cores);
    pump(&mut hub, &mut cores);

    let events = cores[0].drain_events();
    assert_eq!(
        events,
        vec![TransportEvent::Failed(
            "salon introuvable : vérifiez le code".to_string()
        )]
    );
    assert!(cores[0].tick(60_000).is_empty());
    assert!(cores[0].drain_events().is_empty());
}

#[test]
fn stalled_connection_times_out() {
    let mut joiner = joiner_core(5, "Ana");
    open_signaling(&mut joiner);
    assert!(joiner.tick(CONNECT_TIMEOUT_MS - 1).is_empty());
    assert!(joiner.drain_events().is_empty());
    let commands = joiner.tick(CONNECT_TIMEOUT_MS);
    assert!(commands.contains(&BackendCommand::ClosePeer { conn: 1 }));
    let events = joiner.drain_events();
    assert_eq!(events.len(), 1);
    assert!(matches!(events[0], TransportEvent::Failed(_)));

    let mut host = host_core();
    open_signaling(&mut host);
    let payload = SignalPayload {
        sdp: "v=0\r\n".to_string(),
        connection_id: "sf-00000001".to_string(),
        metadata: SignalMetadata {
            v: 1,
            name: Some("Ana".to_string()),
        },
    };
    let text = encode_relay(RelayKind::Offer, &code().host_peer_id(), &payload).unwrap();
    let mut frame: serde_json::Value = serde_json::from_str(&text).unwrap();
    frame["src"] = serde_json::Value::String("stranger".to_string());
    let commands = host.handle(BackendEvent::SocketText(frame.to_string()), NOW);
    assert!(matches!(
        commands[0],
        BackendCommand::CreatePeer { conn: 1, .. }
    ));
    assert!(matches!(
        commands[1],
        BackendCommand::AcceptOffer { conn: 1, .. }
    ));
    let commands = host.tick(CONNECT_TIMEOUT_MS);
    assert!(commands.contains(&BackendCommand::ClosePeer { conn: 1 }));
    assert!(host.drain_events().is_empty());
    assert!(host.peers().is_empty());
}

#[test]
fn peer_ids_are_never_reused() {
    let mut hub = Hub::new(3);
    let mut cores = vec![host_core(), joiner_core(11, "Ana"), joiner_core(22, "Bob")];
    start_one(&mut hub, &mut cores, 0);
    start_one(&mut hub, &mut cores, 1);
    pump(&mut hub, &mut cores);
    assert_eq!(cores[0].drain_events(), vec![TransportEvent::Connected(1)]);

    for command in cores[0].disconnect(1) {
        hub.execute(0, command);
    }
    start_one(&mut hub, &mut cores, 2);
    pump(&mut hub, &mut cores);

    assert_eq!(
        cores[0].drain_events(),
        vec![
            TransportEvent::Disconnected(1),
            TransportEvent::Connected(2)
        ]
    );
    assert_eq!(cores[0].peers(), vec![2]);
    assert_eq!(
        cores[1].drain_events(),
        vec![
            TransportEvent::Connected(HOST),
            TransportEvent::Disconnected(HOST)
        ]
    );
}

#[test]
fn heartbeats_are_sent_every_interval() {
    let mut host = host_core();
    open_signaling(&mut host);
    let beat = vec![BackendCommand::SendText {
        text: encode_heartbeat(),
    }];
    assert!(host.tick(0).is_empty());
    assert!(host.tick(HEARTBEAT_INTERVAL_MS - 1).is_empty());
    assert_eq!(host.tick(HEARTBEAT_INTERVAL_MS), beat);
    assert!(host.tick(HEARTBEAT_INTERVAL_MS + 1).is_empty());
    assert_eq!(host.tick(2 * HEARTBEAT_INTERVAL_MS), beat);
}

#[test]
fn custom_server_from_link() {
    let link = JoinLink::parse("sf://join/ABCDEF?s=127.0.0.1:9000").unwrap();
    let mut core = RtcCore::new(
        Role::Join {
            link,
            name: "Ana".to_string(),
        },
        SignalingServer::public_cloud(),
        Vec::new(),
        3,
    );
    let commands = core.start(NOW);
    match &commands[0] {
        BackendCommand::OpenSocket { url } => {
            assert!(url.starts_with("ws://127.0.0.1:9000/peerjs?"), "{url}");
            assert!(url.contains("id=sandfight-v1-ABCDEF-"), "{url}");
        }
        other => panic!("unexpected command {other:?}"),
    }
}

fn open_host() -> RtcCore {
    let mut host = host_core();
    open_signaling(&mut host);
    host
}

fn offer_from(host: &mut RtcCore, src: &str, sdp: &str, now: u64) -> Vec<BackendCommand> {
    let payload = SignalPayload {
        sdp: sdp.to_string(),
        connection_id: "sf-00000001".to_string(),
        metadata: SignalMetadata { v: 1, name: None },
    };
    let text = encode_relay(RelayKind::Offer, &code().host_peer_id(), &payload).unwrap();
    let mut frame: serde_json::Value = serde_json::from_str(&text).unwrap();
    frame["src"] = serde_json::Value::String(src.to_string());
    host.handle(BackendEvent::SocketText(frame.to_string()), now)
}

fn accepted(host: &mut RtcCore, src: &str) -> Option<u32> {
    match offer_from(host, src, "v=0\r\n", NOW).first() {
        Some(BackendCommand::CreatePeer { conn, .. }) => Some(*conn),
        _ => None,
    }
}

fn fill_pending(host: &mut RtcCore) -> Vec<u32> {
    (0..MAX_PENDING_OFFERS)
        .map(|index| accepted(host, &format!("src{}", index / 2)).unwrap())
        .collect()
}

#[test]
fn a_source_holds_two_pending_offers_at_most() {
    let mut host = open_host();
    assert!(accepted(&mut host, "mallory").is_some());
    assert!(accepted(&mut host, "mallory").is_some());
    assert!(offer_from(&mut host, "mallory", "v=0\r\n", NOW).is_empty());
    assert!(accepted(&mut host, "ana").is_some());
    assert!(accepted(&mut host, "ana").is_some());
}

#[test]
fn a_connected_source_no_longer_counts_as_pending() {
    let mut host = open_host();
    for _ in 0..3 {
        let conn = accepted(&mut host, "ana").unwrap();
        host.handle(BackendEvent::ChannelOpen { conn }, NOW);
    }
    assert_eq!(host.peers(), vec![1, 2, 3]);
}

#[test]
fn a_flood_from_one_source_leaves_room_for_an_honest_player() {
    let mut host = open_host();
    let created = (0..100)
        .filter(|_| accepted(&mut host, "mallory").is_some())
        .count();
    assert_eq!(created, 2);
    assert!(accepted(&mut host, "ana").is_some());
}

#[test]
fn abandoned_offers_free_the_room_after_the_connect_timeout() {
    let mut host = open_host();
    let created = (0..100)
        .filter(|index| accepted(&mut host, &format!("mallory{index}")).is_some())
        .count();
    assert_eq!(created, MAX_PENDING_OFFERS);
    assert!(accepted(&mut host, "ana").is_none());
    host.tick(CONNECT_TIMEOUT_MS);
    assert!(accepted(&mut host, "ana").is_some());
}

#[test]
fn a_closed_pending_connection_frees_its_place_at_once() {
    let mut host = open_host();
    let pending = fill_pending(&mut host);
    assert!(accepted(&mut host, "ana").is_none());
    host.handle(BackendEvent::ChannelClosed { conn: pending[0] }, NOW);
    assert!(accepted(&mut host, "ana").is_some());
    host.handle(
        BackendEvent::PeerFailed {
            conn: pending[1],
            reason: "perdu".to_string(),
        },
        NOW,
    );
    assert!(accepted(&mut host, "bob").is_some());
}

#[test]
fn connections_are_capped_in_total() {
    let mut host = open_host();
    for index in 0..MAX_CONNECTIONS {
        let conn = accepted(&mut host, &format!("src{index}")).unwrap();
        host.handle(BackendEvent::ChannelOpen { conn }, NOW);
    }
    assert!(offer_from(&mut host, "late", "v=0\r\n", NOW).is_empty());
    host.disconnect(1);
    assert!(accepted(&mut host, "late").is_some());
}

#[test]
fn an_oversized_sdp_is_ignored() {
    let mut host = open_host();
    let largest = "v".repeat(16_000);
    let oversized = "v".repeat(16_001);
    assert!(offer_from(&mut host, "ana", &oversized, NOW).is_empty());
    assert_eq!(offer_from(&mut host, "ana", &largest, NOW).len(), 2);
}

#[test]
fn an_oversized_fast_message_is_dropped_without_disconnecting() {
    let mut host = open_host();
    let conn = accepted(&mut host, "ana").unwrap();
    host.handle(BackendEvent::ChannelOpen { conn }, NOW);
    host.drain_events();
    for length in [1_201, 1_200] {
        let commands = host.handle(
            BackendEvent::FastBytes {
                conn,
                bytes: vec![7; length],
            },
            NOW,
        );
        assert!(commands.is_empty());
    }
    assert_eq!(
        host.drain_events(),
        vec![TransportEvent::Message(1, vec![7; 1_200])]
    );
    assert_eq!(host.peers(), vec![1]);
}

#[test]
fn a_host_out_of_peer_ids_accepts_no_more_offers() {
    let mut host = open_host();
    for _ in 1..u16::MAX {
        let conn = accepted(&mut host, "ana").unwrap();
        host.handle(BackendEvent::ChannelOpen { conn }, NOW);
        host.disconnect(host.peers()[0]);
    }
    host.drain_events();
    assert!(offer_from(&mut host, "ana", "v=0\r\n", NOW).is_empty());
}

#[test]
fn pending_offers_never_outnumber_the_remaining_peer_ids() {
    let mut host = open_host();
    for _ in 1..u16::MAX - 1 {
        let conn = accepted(&mut host, "ana").unwrap();
        host.handle(BackendEvent::ChannelOpen { conn }, NOW);
        host.disconnect(host.peers()[0]);
    }
    let conn = accepted(&mut host, "ana").unwrap();
    assert!(accepted(&mut host, "bob").is_none());
    host.drain_events();
    host.handle(BackendEvent::ChannelOpen { conn }, NOW);
    assert_eq!(
        host.drain_events(),
        vec![TransportEvent::Connected(u16::MAX - 1)]
    );
}

fn fill_from_eight_sources(host: &mut RtcCore) {
    for index in 0..16u64 {
        let src = format!("mallory{}", index / 2);
        assert_eq!(offer_from(host, &src, "v=0\r\n", index).len(), 2);
    }
}

fn evicts(commands: &[BackendCommand], evicted: u32) -> bool {
    matches!(
        commands,
        [
            BackendCommand::ClosePeer { conn },
            BackendCommand::CreatePeer { .. },
            BackendCommand::AcceptOffer { .. },
        ] if *conn == evicted
    )
}

#[test]
fn a_full_waiting_room_gives_up_its_oldest_stale_offer() {
    let mut host = open_host();
    fill_from_eight_sources(&mut host);
    assert!(offer_from(&mut host, "ana", "v=0\r\n", 3_999).is_empty());
    let commands = offer_from(&mut host, "ana", "v=0\r\n", 4_000);
    assert!(evicts(&commands, 1), "{commands:?}");
    assert!(offer_from(&mut host, "bob", "v=0\r\n", 4_000).is_empty());
    assert!(host.drain_events().is_empty());
}

#[test]
fn a_source_at_its_quota_evicts_nothing() {
    let mut host = open_host();
    fill_from_eight_sources(&mut host);
    assert!(offer_from(&mut host, "mallory7", "v=0\r\n", 10_000).is_empty());
}

#[test]
fn an_open_peer_is_never_evicted() {
    let mut host = open_host();
    for index in 0..MAX_CONNECTIONS {
        let conn = accepted(&mut host, &format!("src{index}")).unwrap();
        host.handle(BackendEvent::ChannelOpen { conn }, NOW);
    }
    host.drain_events();
    assert!(offer_from(&mut host, "late", "v=0\r\n", 60_000).is_empty());
    assert_eq!(host.peers().len(), MAX_CONNECTIONS);
    assert!(host.drain_events().is_empty());
}

#[test]
fn pending_offers_filling_the_total_give_up_their_oldest_one() {
    let mut host = open_host();
    for index in 0..16 {
        let conn = accepted(&mut host, &format!("src{index}")).unwrap();
        host.handle(BackendEvent::ChannelOpen { conn }, NOW);
    }
    for index in 0..8 {
        assert!(accepted(&mut host, &format!("waiting{index}")).is_some());
    }
    host.drain_events();
    assert!(offer_from(&mut host, "ana", "v=0\r\n", 3_999).is_empty());
    let commands = offer_from(&mut host, "ana", "v=0\r\n", 4_000);
    assert!(evicts(&commands, 17), "{commands:?}");
    assert_eq!(host.peers().len(), 16);
    assert!(host.drain_events().is_empty());
}

#[test]
fn a_fast_message_for_an_unknown_peer_is_dropped() {
    assert_eq!(host_core().send_fast(1, b"x"), None);
}
