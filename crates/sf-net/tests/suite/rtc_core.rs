use crate::support::Hub;
use sf_net::{
    BackendCommand, BackendEvent, CONNECT_TIMEOUT_MS, HEARTBEAT_INTERVAL_MS, HOST, JoinLink,
    MAX_PACKET, RelayKind, Role, RoomCode, RtcCore, SignalMetadata, SignalPayload, SignalingServer,
    TransportEvent, encode_heartbeat, encode_relay,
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

#[test]
fn a_fast_message_for_an_unknown_peer_is_dropped() {
    assert_eq!(host_core().send_fast(1, b"x"), None);
}
