#![cfg(feature = "relay")]

use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use sf_net::{
    Backend, BackendCommand, BackendEvent, HOST, JoinLink, LinkProfile, NativeBackend, PeerId,
    Relay, Relayed, Role, RoomCode, RtcCore, RtcTransport, SignalingServer, Transport,
    TransportEvent,
};
use sf_signal::{ServerConfig, serve};
use tokio::net::TcpListener;

const GUARD: Duration = Duration::from_secs(20);
const POLL_PAUSE: Duration = Duration::from_millis(1);

type Peer = RtcTransport<Relayed<Watched>>;

struct Watched {
    inner: NativeBackend,
    registered: Arc<AtomicBool>,
}

impl Watched {
    fn spawn() -> Watched {
        Watched {
            inner: NativeBackend::spawn(),
            registered: Arc::default(),
        }
    }
}

impl Backend for Watched {
    fn execute(&mut self, command: BackendCommand) {
        self.inner.execute(command);
    }

    fn poll(&mut self, out: &mut Vec<BackendEvent>) {
        let start = out.len();
        self.inner.poll(out);
        let opened = out[start..]
            .iter()
            .any(|event| matches!(event, BackendEvent::SocketText(text) if text.contains("OPEN")));
        if opened {
            self.registered.store(true, Ordering::Relaxed);
        }
    }

    fn now_ms(&self) -> u64 {
        self.inner.now_ms()
    }
}

struct Table {
    relay: Relay,
    peers: Vec<Peer>,
    seen: Vec<Vec<TransportEvent>>,
    deadline: Instant,
}

fn start_signal() -> u16 {
    let (port_tx, port_rx) = mpsc::channel();
    thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
            .expect("runtime");
        runtime.block_on(async move {
            let address: SocketAddr = "127.0.0.1:0".parse().expect("address");
            let listener = TcpListener::bind(address).await.expect("bind");
            port_tx
                .send(listener.local_addr().expect("local address").port())
                .expect("port");
            let _ = serve(listener, ServerConfig::default()).await;
        });
    });
    port_rx.recv().expect("signal port")
}

impl Table {
    fn connect(profiles: &[LinkProfile]) -> Table {
        let deadline = Instant::now() + GUARD;
        let port = start_signal();
        let code = RoomCode::generate(0x00C0_FFEE);
        let clients = PeerId::try_from(profiles.len()).expect("client count");
        let relay = Relay::spawn(clients, 42).expect("relay");
        let host = RtcCore::new(
            Role::Host { code: code.clone() },
            SignalingServer::local(port),
            Vec::new(),
            11,
        );
        let backend = Watched::spawn();
        let registered = backend.registered.clone();
        let mut table = Table {
            peers: vec![RtcTransport::new(host, relay.host(backend))],
            seen: vec![Vec::new()],
            relay,
            deadline,
        };
        while !registered.load(Ordering::Relaxed) {
            table.pump();
        }
        for (client, profile) in (1..).zip(profiles) {
            table.relay.set_link(client, *profile);
            let link = JoinLink {
                code: code.clone(),
                signaling: None,
            };
            let core = RtcCore::new(
                Role::Join {
                    link,
                    name: "Ana".to_string(),
                },
                SignalingServer::local(port),
                Vec::new(),
                u64::from(client) * 4 + 1,
            );
            let backend = table.relay.client(client, Watched::spawn());
            table.peers.push(RtcTransport::new(core, backend));
            table.seen.push(Vec::new());
        }
        table.pump_until(|seen| {
            seen[1..]
                .iter()
                .all(|events| events.contains(&TransportEvent::Connected(HOST)))
                && connected(&seen[0]) == seen.len() - 1
        });
        table
    }

    fn pump(&mut self) {
        assert!(Instant::now() < self.deadline, "timed out: {:?}", self.seen);
        for (peer, seen) in self.peers.iter_mut().zip(&mut self.seen) {
            peer.poll(seen);
        }
        thread::sleep(POLL_PAUSE);
    }

    fn pump_until(&mut self, done: impl Fn(&[Vec<TransportEvent>]) -> bool) {
        while !done(&self.seen) {
            self.pump();
        }
    }

    fn pump_for(&mut self, duration: Duration) {
        let started = Instant::now();
        while started.elapsed() < duration {
            self.pump();
        }
    }

    fn round_trip(&mut self, client: usize, salt: u8) -> Duration {
        let payload = vec![salt; 32];
        let started = Instant::now();
        self.peers[client].send(HOST, &payload);
        let from = loop {
            let found = self.seen[0].iter().find_map(|event| match event {
                TransportEvent::Message(from, bytes) if *bytes == payload => Some(*from),
                _ => None,
            });
            if let Some(from) = found {
                break from;
            }
            self.pump();
        };
        self.peers[0].send(from, &payload);
        let echo = TransportEvent::Message(HOST, payload);
        self.pump_until(|seen| seen[client].contains(&echo));
        let elapsed = started.elapsed();
        self.seen[0].clear();
        self.seen[client].clear();
        elapsed
    }

    fn median_round_trip(&mut self, client: usize, count: u8) -> Duration {
        let mut times: Vec<Duration> = (0..count)
            .map(|salt| self.round_trip(client, salt))
            .collect();
        times.sort_unstable();
        times[times.len() / 2]
    }
}

fn connected(events: &[TransportEvent]) -> usize {
    events
        .iter()
        .filter(|event| matches!(event, TransportEvent::Connected(_)))
        .count()
}

fn messages(events: &[TransportEvent]) -> Vec<Vec<u8>> {
    events
        .iter()
        .filter_map(|event| match event {
            TransportEvent::Message(_, bytes) => Some(bytes.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn the_real_stack_feels_the_relay_latency() {
    let mut table = Table::connect(&[LinkProfile::new(40.0, 0.0, 0.0)]);
    let median = table.median_round_trip(1, 20);
    eprintln!("aller-retour median a 40 ms : {median:?}");
    assert!(median >= Duration::from_millis(80), "{median:?}");
    assert!(median <= Duration::from_millis(160), "{median:?}");
}

#[test]
fn each_client_has_its_own_link() {
    let mut table = Table::connect(&[LinkProfile::default(), LinkProfile::new(100.0, 0.0, 0.0)]);
    let near = table.median_round_trip(1, 5);
    let far = table.median_round_trip(2, 5);
    eprintln!("aller-retour median : {near:?} et {far:?}");
    assert!(near < Duration::from_millis(60), "{near:?}");
    assert!(far > Duration::from_millis(200), "{far:?}");
}

#[test]
fn messages_sent_during_a_cut_arrive_in_order_afterwards() {
    let mut table = Table::connect(&[LinkProfile::default()]);
    let sent: Vec<Vec<u8>> = (0..10).map(|index| vec![index; 64]).collect();
    table.relay.set_link(1, LinkProfile::default().cut());
    for payload in &sent {
        table.peers[1].send(HOST, payload);
        table.pump_for(Duration::from_millis(50));
    }
    assert!(messages(&table.seen[0]).is_empty(), "{:?}", table.seen[0]);
    table.relay.set_link(1, LinkProfile::default());
    let restored = Instant::now();
    table.pump_until(|seen| messages(&seen[0]).len() >= sent.len());
    assert!(
        restored.elapsed() < Duration::from_secs(10),
        "{:?}",
        restored.elapsed()
    );
    table.pump_for(Duration::from_millis(200));
    assert_eq!(messages(&table.seen[0]), sent);
}

#[test]
fn the_relay_counts_what_it_carries() {
    let mut table = Table::connect(&[LinkProfile::default()]);
    let before = table.relay.traffic();
    assert!(before.packets > 0, "{before:?}");
    assert!(before.bytes > before.packets * 28, "{before:?}");
    assert_eq!(before.lost_packets, 0, "{before:?}");
    let payload = vec![7; 10_000];
    table.peers[1].send(HOST, &payload);
    table.pump_until(|seen| !messages(&seen[0]).is_empty());
    let after = table.relay.traffic();
    assert!(after.packets > before.packets, "{after:?}");
    assert!(
        after.bytes - before.bytes >= 10_000 + 28 * (after.packets - before.packets),
        "{before:?} {after:?}"
    );
    assert_eq!(after.lost_packets, 0, "{after:?}");
    table.relay.set_link(1, LinkProfile::default().cut());
    table.peers[1].send(HOST, &payload);
    while table.relay.traffic().lost_packets == 0 {
        table.pump();
    }
    let cut = table.relay.traffic();
    assert!(
        cut.packets >= after.packets + cut.lost_packets,
        "{after:?} {cut:?}"
    );
}
