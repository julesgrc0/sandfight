use sf_net::{
    HOST, LinkProfile, MemoryNetwork, MemoryTransport, PeerId, Traffic, Transport, TransportEvent,
};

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
    client.send_fast(HOST, b"ignored");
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
    host.send_fast(42, b"nobody");
    client.send_fast(42, b"nobody");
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
    network.advance(200_000);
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
    client.send_fast(HOST, b"de");
    let traffic = network.traffic();
    assert_eq!(traffic.sent_by_clients, 5);
    assert_eq!(traffic.sent_by_host, 6);
}

#[test]
fn each_link_counts_its_own_traffic() {
    let network = MemoryNetwork::new(1);
    let mut host = network.host();
    let mut first = network.join();
    let _second = network.join();
    network.advance(10);
    first.send(HOST, b"abc");
    host.send(1, b"hello");
    network.advance(500);
    let one = network.link_traffic(1);
    let two = network.link_traffic(2);
    assert_eq!(one.sent_by_clients, 3);
    assert_eq!(one.sent_by_host, 5);
    assert!(one.packets >= 2 && one.wire_bytes > 8);
    assert_eq!(two, Traffic::default());
    assert_eq!(network.link_traffic(9), Traffic::default());
    assert_eq!(network.link_traffic(HOST), Traffic::default());
    let total = network.traffic();
    assert_eq!(total.sent_by_host, one.sent_by_host + two.sent_by_host);
    assert_eq!(
        total.sent_by_clients,
        one.sent_by_clients + two.sent_by_clients
    );
    assert_eq!(total.packets, one.packets + two.packets);
    assert_eq!(total.wire_bytes, one.wire_bytes + two.wire_bytes);
    assert_eq!(total.lost_packets, one.lost_packets + two.lost_packets);
}

fn numbered(range: std::ops::Range<u16>) -> Vec<Vec<u8>> {
    range.map(|i| i.to_le_bytes().to_vec()).collect()
}

#[test]
fn a_single_lost_packet_is_repaired_by_the_next_ones() {
    let network = MemoryNetwork::new(1);
    network.set_latency(50, 0);
    let (mut host, mut client) = connected_pair(&network);
    let profile = LinkProfile::new(50.0, 0.0, 0.0);
    network.set_link(1, profile.cut());
    host.send(1, &0u16.to_le_bytes());
    network.set_link(1, profile);
    for i in 1..=10u16 {
        network.advance(10);
        host.send(1, &i.to_le_bytes());
    }
    network.advance(300);
    assert_eq!(messages(poll_all(&mut client)), numbered(0..11));
    assert_eq!(network.traffic().lost_packets, 1);
}

#[test]
fn the_last_packet_of_a_burst_waits_a_full_second_when_lost() {
    let network = MemoryNetwork::new(1);
    network.set_latency(50, 0);
    let (mut host, mut client) = connected_pair(&network);
    let profile = LinkProfile::new(50.0, 0.0, 0.0);
    for i in 0..4u16 {
        host.send(1, &i.to_le_bytes());
    }
    network.set_link(1, profile.cut());
    host.send(1, &4u16.to_le_bytes());
    network.set_link(1, profile);
    network.advance(1000);
    assert_eq!(messages(poll_all(&mut client)), numbered(0..4));
    assert_eq!(network.in_flight(), 1);
    network.advance(200);
    assert_eq!(messages(poll_all(&mut client)), numbered(4..5));
    assert_eq!(network.in_flight(), 0);
}

#[test]
fn a_cut_link_resumes_in_order_without_loss_or_duplicate() {
    let network = MemoryNetwork::new(2);
    network.set_latency(50, 10);
    let (mut host, mut client) = connected_pair(&network);
    let profile = LinkProfile::new(50.0, 10.0, 0.0);
    network.set_link(1, profile.cut());
    for i in 0..180u16 {
        host.send(1, &i.to_le_bytes());
        network.advance(16);
    }
    network.advance(120);
    assert!(poll_all(&mut client).is_empty());
    assert_eq!(network.in_flight(), 180);
    network.set_link(1, profile);
    network.advance(20_000);
    assert_eq!(messages(poll_all(&mut client)), numbered(0..180));
    assert_eq!(network.in_flight(), 0);
}

#[test]
fn each_client_has_its_own_link() {
    let network = MemoryNetwork::new(1);
    network.set_latency(10, 0);
    let mut host = network.host();
    let mut near = network.join();
    let mut far = network.join();
    network.advance(10);
    poll_all(&mut host);
    poll_all(&mut near);
    poll_all(&mut far);
    network.set_link(2, LinkProfile::new(200.0, 0.0, 0.0));
    for client in [1 as PeerId, 2] {
        host.send(client, b"down");
    }
    near.send(HOST, b"near");
    far.send(HOST, b"far");
    network.advance(10);
    assert_eq!(messages(poll_all(&mut near)), vec![b"down".to_vec()]);
    assert!(poll_all(&mut far).is_empty());
    assert_eq!(messages(poll_all(&mut host)), vec![b"near".to_vec()]);
    network.advance(190);
    assert_eq!(messages(poll_all(&mut far)), vec![b"down".to_vec()]);
    assert_eq!(messages(poll_all(&mut host)), vec![b"far".to_vec()]);
}

#[test]
fn duplicated_and_reordered_packets_are_delivered_once_in_order() {
    let network = MemoryNetwork::new(4);
    network.set_latency(30, 0);
    let (mut host, mut client) = connected_pair(&network);
    network.set_link(
        1,
        LinkProfile {
            duplicate: 0.3,
            reorder: 0.3,
            ..LinkProfile::new(30.0, 10.0, 0.0)
        },
    );
    let mut down = Vec::new();
    let mut up = Vec::new();
    for i in 0..300u16 {
        host.send(1, &i.to_le_bytes());
        client.send(HOST, &i.to_le_bytes());
        network.advance(5);
        down.extend(messages(poll_all(&mut client)));
        up.extend(messages(poll_all(&mut host)));
    }
    network.advance(10_000);
    down.extend(messages(poll_all(&mut client)));
    up.extend(messages(poll_all(&mut host)));
    assert_eq!(down, numbered(0..300));
    assert_eq!(up, numbered(0..300));
    assert_eq!(network.in_flight(), 0);
}

#[test]
fn a_large_message_grows_the_window() {
    let network = MemoryNetwork::new(3);
    network.set_latency(50, 0);
    let (mut host, mut client) = connected_pair(&network);
    let payload: Vec<u8> = (0..200_000u32).map(|i| (i % 253) as u8).collect();
    host.send(1, &payload);
    network.advance(300);
    assert!(poll_all(&mut client).is_empty());
    network.advance(900);
    assert_eq!(messages(poll_all(&mut client)), vec![payload]);
}

const BENCH_CLIENTS: usize = 3;
const BENCH_SEEDS: u64 = 12;
const BENCH_STEPS: u64 = 3000;

fn blocked_share(seed: u64, profile: LinkProfile) -> f64 {
    let network = MemoryNetwork::new(seed);
    let mut host = network.host();
    let mut clients: Vec<MemoryTransport> = (0..BENCH_CLIENTS).map(|_| network.join()).collect();
    network.advance(1000);
    poll_all(&mut host);
    for (index, client) in clients.iter_mut().enumerate() {
        poll_all(client);
        network.set_link((index + 1) as PeerId, profile);
    }
    let mut elapsed = 0;
    let mut delivered = [0u64; BENCH_CLIENTS];
    let mut blocked = 0u64;
    let mut events = Vec::new();
    for step in 1..=BENCH_STEPS {
        let due = step * 50 / 3;
        network.advance((due - elapsed) as u32);
        elapsed = due;
        for peer in 1..=BENCH_CLIENTS {
            host.send(peer as PeerId, &[0; 12]);
        }
        for (client, delivered) in clients.iter_mut().zip(&mut delivered) {
            events.clear();
            client.poll(&mut events);
            *delivered += events.len() as u64;
            if events.is_empty() && *delivered < step {
                blocked += 1;
            }
        }
    }
    blocked as f64 * 100.0 / (BENCH_STEPS * BENCH_CLIENTS as u64) as f64
}

fn mean_blocked_share(profile: LinkProfile) -> f64 {
    (0..BENCH_SEEDS)
        .map(|seed| blocked_share(seed, profile))
        .sum::<f64>()
        / BENCH_SEEDS as f64
}

#[test]
fn a_lossy_link_blocks_as_much_as_the_measured_stack() {
    let clean = mean_blocked_share(LinkProfile::new(50.0, 10.0, 0.0));
    let mild = mean_blocked_share(LinkProfile::new(50.0, 10.0, 0.02));
    let harsh = mean_blocked_share(LinkProfile::new(150.0, 20.0, 0.05));
    println!("clean {clean:.2} mild {mild:.2} harsh {harsh:.2}");
    assert!(clean < 0.5, "{clean}");
    assert!((18.4..=24.8).contains(&mild), "{mild}");
    assert!((62.7..=84.9).contains(&harsh), "{harsh}");
}

#[test]
fn the_fast_lane_drops_a_lost_message_and_delivers_the_others() {
    let network = MemoryNetwork::new(1);
    network.set_latency(50, 0);
    let (mut host, mut client) = connected_pair(&network);
    let profile = LinkProfile::new(50.0, 0.0, 0.0);
    for i in 0..10u16 {
        network.set_link(1, if i == 3 { profile.cut() } else { profile });
        host.send_fast(1, &i.to_le_bytes());
        client.send_fast(HOST, &i.to_le_bytes());
    }
    network.set_link(1, profile);
    network.advance(50);
    let expected: Vec<Vec<u8>> = numbered(0..3).into_iter().chain(numbered(4..10)).collect();
    assert_eq!(messages(poll_all(&mut client)), expected);
    assert_eq!(messages(poll_all(&mut host)), expected);
    network.advance(10_000);
    assert!(poll_all(&mut client).is_empty());
    assert!(poll_all(&mut host).is_empty());
    assert_eq!(network.in_flight(), 0);
}

#[test]
fn a_lost_reliable_message_does_not_hold_the_fast_lane() {
    let network = MemoryNetwork::new(1);
    network.set_latency(50, 0);
    let (mut host, mut client) = connected_pair(&network);
    let profile = LinkProfile::new(50.0, 0.0, 0.0);
    network.set_link(1, profile.cut());
    host.send(1, b"fiable");
    network.set_link(1, profile);
    host.send_fast(1, b"rapide");
    network.advance(50);
    assert_eq!(messages(poll_all(&mut client)), vec![b"rapide".to_vec()]);
    network.advance(1200);
    assert_eq!(messages(poll_all(&mut client)), vec![b"fiable".to_vec()]);
}

#[test]
fn the_fast_lane_may_repeat_a_message() {
    let network = MemoryNetwork::new(1);
    let (mut host, mut client) = connected_pair(&network);
    network.set_link(
        1,
        LinkProfile {
            duplicate: 1.0,
            ..LinkProfile::new(20.0, 0.0, 0.0)
        },
    );
    host.send_fast(1, b"deux");
    network.advance(100);
    assert_eq!(
        messages(poll_all(&mut client)),
        vec![b"deux".to_vec(), b"deux".to_vec()]
    );
}

const STEADY: LinkProfile = LinkProfile {
    latency_ms: 50.0,
    jitter_ms: 0.0,
    loss: 0.0,
    burst: 0.0,
    duplicate: 0.0,
    reorder: 0.0,
    bytes_per_second: None,
};
const CUT_AT_MS: u64 = 2_000;
const CUT_MS: u64 = 3_200;

fn first_arrival_after_a_cut(size: usize, every_ms: u64) -> u64 {
    let network = MemoryNetwork::new(1);
    let (mut host, mut client) = connected_pair(&network);
    network.set_link(1, STEADY);
    for now in 0..20_000u64 {
        if now == CUT_AT_MS {
            network.set_link(1, STEADY.cut());
        }
        if now == CUT_AT_MS + CUT_MS {
            network.set_link(1, STEADY);
        }
        if now.is_multiple_of(every_ms) {
            let mut payload = vec![0; size];
            payload[..8].copy_from_slice(&now.to_le_bytes());
            host.send_fast(1, &payload);
        }
        network.advance(1);
        let sent_since_the_cut = messages(poll_all(&mut client)).iter().any(|payload| {
            u64::from_le_bytes(payload[..8].try_into().expect("send time")) >= CUT_AT_MS
        });
        if sent_since_the_cut {
            return now + 1 - CUT_AT_MS;
        }
    }
    panic!("nothing arrived after the cut");
}

#[test]
fn a_cut_fills_the_window_and_waits_for_the_timer() {
    let resumed = first_arrival_after_a_cut(100, 45);
    assert!((6_900..=7_300).contains(&resumed), "{resumed} ms");
}

#[test]
fn small_rare_messages_keep_the_window_open() {
    let resumed = first_arrival_after_a_cut(16, 150);
    assert!(resumed < CUT_MS + 250, "{resumed} ms");
}

#[test]
fn a_lost_reliable_message_is_repeated_while_the_fast_lane_flows() {
    let network = MemoryNetwork::new(1);
    let (mut host, mut client) = connected_pair(&network);
    network.set_link(1, STEADY.cut());
    host.send(1, b"fiable");
    network.set_link(1, STEADY);
    for now in 0..1_500u64 {
        if now.is_multiple_of(45) {
            host.send_fast(1, b"rapide");
        }
        network.advance(1);
        if messages(poll_all(&mut client)).contains(&b"fiable".to_vec()) {
            return;
        }
    }
    panic!("the reliable message was never repeated");
}

#[test]
fn a_waiting_reliable_message_leaves_once_the_fast_lane_is_abandoned() {
    let network = MemoryNetwork::new(1);
    let (mut host, mut client) = connected_pair(&network);
    network.set_link(1, STEADY.cut());
    for _ in 0..4 {
        host.send_fast(1, &[0; 1_090]);
    }
    host.send(1, &[7; 500]);
    network.set_link(1, STEADY);
    network.advance(1_500);
    assert_eq!(messages(poll_all(&mut client)).len(), 1);
}
