use sf_net::{HOST, MemoryNetwork, MemoryTransport, Transport, TransportEvent};

fn poll_all(transport: &mut MemoryTransport) -> Vec<TransportEvent> {
    let mut events = Vec::new();
    transport.poll(&mut events);
    events
}

fn messages(events: Vec<TransportEvent>) -> Vec<Vec<u8>> {
    events
        .into_iter()
        .filter_map(|event| match event {
            TransportEvent::Message(_, payload) => Some(payload),
            _ => None,
        })
        .collect()
}

fn connected_pair(network: &MemoryNetwork) -> (MemoryTransport, MemoryTransport) {
    let mut host = network.host();
    let mut client = network.join();
    network.advance(1000);
    poll_all(&mut host);
    poll_all(&mut client);
    (host, client)
}

#[test]
fn host_and_two_clients_connect() {
    let network = MemoryNetwork::new(1);
    network.set_latency(10, 0);
    let mut host = network.host();
    let mut first = network.join();
    let mut second = network.join();
    assert!(poll_all(&mut host).is_empty());
    network.advance(10);
    assert_eq!(
        poll_all(&mut host),
        vec![TransportEvent::Connected(1), TransportEvent::Connected(2)]
    );
    assert_eq!(poll_all(&mut first), vec![TransportEvent::Connected(HOST)]);
    assert_eq!(poll_all(&mut second), vec![TransportEvent::Connected(HOST)]);
    assert_eq!(host.peers(), vec![1, 2]);
    assert_eq!(first.peers(), vec![HOST]);
}

#[test]
fn latency_is_respected() {
    let network = MemoryNetwork::new(1);
    network.set_latency(30, 0);
    let (mut host, mut client) = connected_pair(&network);
    client.send(HOST, b"ping");
    assert_eq!(network.in_flight(), 1);
    network.advance(29);
    assert!(poll_all(&mut host).is_empty());
    network.advance(1);
    assert_eq!(
        poll_all(&mut host),
        vec![TransportEvent::Message(1, b"ping".to_vec())]
    );
    assert_eq!(network.in_flight(), 0);
    assert_eq!(network.now_ms(), 1030);
}

#[test]
fn ordered_under_heavy_jitter() {
    let network = MemoryNetwork::new(7);
    network.set_latency(5, 200);
    let (mut host, mut client) = connected_pair(&network);
    for i in 0..200u16 {
        client.send(HOST, &i.to_le_bytes());
        network.advance(1);
    }
    network.advance(1000);
    let received = messages(poll_all(&mut host));
    let expected: Vec<Vec<u8>> = (0..200u16).map(|i| i.to_le_bytes().to_vec()).collect();
    assert_eq!(received, expected);
}

#[test]
fn large_message_is_reassembled() {
    let network = MemoryNetwork::new(3);
    network.set_latency(5, 50);
    let (mut host, mut client) = connected_pair(&network);
    let payload: Vec<u8> = (0..100_000u32).map(|i| (i % 253) as u8).collect();
    host.send(1, &payload);
    network.advance(1000);
    assert_eq!(messages(poll_all(&mut client)), vec![payload]);
}

#[test]
fn clients_only_reach_host() {
    let network = MemoryNetwork::new(1);
    network.set_latency(5, 0);
    let mut host = network.host();
    let mut first = network.join();
    let mut second = network.join();
    network.advance(5);
    poll_all(&mut host);
    poll_all(&mut first);
    poll_all(&mut second);
    first.send(2, b"hello");
    network.advance(1000);
    assert!(poll_all(&mut second).is_empty());
    assert!(poll_all(&mut host).is_empty());
    assert_eq!(network.in_flight(), 0);
}

#[test]
fn sever_disconnects_both_sides() {
    let network = MemoryNetwork::new(1);
    network.set_latency(10, 0);
    let (mut host, mut client) = connected_pair(&network);
    client.send(HOST, b"lost");
    network.sever(1);
    assert_eq!(network.in_flight(), 0);
    assert!(poll_all(&mut host).is_empty());
    network.advance(10);
    assert_eq!(poll_all(&mut host), vec![TransportEvent::Disconnected(1)]);
    assert_eq!(
        poll_all(&mut client),
        vec![TransportEvent::Disconnected(HOST)]
    );
    assert!(host.peers().is_empty());
    assert!(client.peers().is_empty());
    client.send(HOST, b"ignored");
    host.send(1, b"ignored");
    assert_eq!(network.in_flight(), 0);
}

#[test]
fn disconnect_by_either_side_notifies_both() {
    let network = MemoryNetwork::new(1);
    network.set_latency(10, 0);
    let (mut host, mut client) = connected_pair(&network);
    host.disconnect(1);
    network.advance(10);
    assert_eq!(poll_all(&mut host), vec![TransportEvent::Disconnected(1)]);
    assert_eq!(
        poll_all(&mut client),
        vec![TransportEvent::Disconnected(HOST)]
    );

    let network = MemoryNetwork::new(1);
    network.set_latency(10, 0);
    let (mut host, mut client) = connected_pair(&network);
    client.disconnect(HOST);
    network.advance(10);
    assert_eq!(poll_all(&mut host), vec![TransportEvent::Disconnected(1)]);
    assert_eq!(
        poll_all(&mut client),
        vec![TransportEvent::Disconnected(HOST)]
    );
}

#[test]
fn send_to_unknown_peer_is_ignored() {
    let network = MemoryNetwork::new(1);
    let (mut host, mut client) = connected_pair(&network);
    host.send(42, b"nobody");
    client.send(42, b"nobody");
    assert_eq!(network.in_flight(), 0);
    host.disconnect(42);
    network.advance(1000);
    assert!(poll_all(&mut host).is_empty());
}

#[test]
#[should_panic(expected = "hôte")]
fn joining_before_host_panics() {
    MemoryNetwork::new(1).join();
}

#[test]
#[should_panic(expected = "hôte")]
fn second_host_panics() {
    let network = MemoryNetwork::new(1);
    let _first = network.host();
    network.host();
}

fn drive(seed: u64) -> Vec<TransportEvent> {
    let network = MemoryNetwork::new(seed);
    network.set_latency(20, 80);
    let mut host = network.host();
    let mut first = network.join();
    let mut second = network.join();
    let mut trace = Vec::new();
    for step in 0..60u8 {
        first.send(HOST, &[step]);
        second.send(HOST, &[step, step]);
        host.send(1, &[step, 1]);
        host.send(2, &[step, 2]);
        network.advance(7);
        host.poll(&mut trace);
        first.poll(&mut trace);
        second.poll(&mut trace);
    }
    network.advance(1000);
    host.poll(&mut trace);
    first.poll(&mut trace);
    second.poll(&mut trace);
    trace
}

#[test]
fn same_seed_same_trace() {
    let trace = drive(99);
    assert_eq!(trace, drive(99));
    assert!(trace.len() > 200);
    assert_ne!(trace, drive(100));
}

#[test]
fn loss_delays_packets_but_keeps_them_in_order() {
    let network = MemoryNetwork::new(5);
    network.set_latency(20, 0);
    network.set_loss(50);
    let (mut host, mut client) = connected_pair(&network);
    for i in 0..100u8 {
        client.send(HOST, &[i]);
    }
    network.advance(20);
    let early = messages(poll_all(&mut host));
    assert!(early.len() < 100);
    network.advance(10_000);
    let late = messages(poll_all(&mut host));
    let all: Vec<Vec<u8>> = early.into_iter().chain(late).collect();
    let expected: Vec<Vec<u8>> = (0..100u8).map(|i| vec![i]).collect();
    assert_eq!(all, expected);
}

#[test]
fn traffic_counts_payload_bytes_per_direction() {
    let network = MemoryNetwork::new(1);
    let (mut host, mut client) = connected_pair(&network);
    client.send(HOST, b"abc");
    host.send(1, b"hello");
    host.send(1, b"!");
    let traffic = network.traffic();
    assert_eq!(traffic.sent_by_clients, 3);
    assert_eq!(traffic.sent_by_host, 6);
}
