use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};
use std::future;
use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use tokio::net::UdpSocket as AsyncUdpSocket;
use tokio::runtime::Runtime;
use tokio::sync::oneshot;
use tokio::time::{Instant, sleep_until};

use super::core::{BackendCommand, BackendEvent, ConnId};
use super::transport::Backend;
use crate::splitmix::SplitMix64;
use crate::{Conditions, LinkProfile, PeerId};

const IP_UDP_HEADER: u64 = 28;
const MAX_DATAGRAM: usize = 65_536;
const TOWARD_HOST: usize = 0;
const TOWARD_CLIENT: usize = 1;
const NO_ADDRESS: &str = "aucune adresse de boucle locale pour le relais";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RelayTraffic {
    pub packets: u64,
    pub bytes: u64,
    pub lost_packets: u64,
}

struct Link {
    conditions: [Conditions; 2],
    addresses: [Option<SocketAddr>; 2],
}

struct State {
    links: Vec<Link>,
    traffic: RelayTraffic,
}

#[derive(Clone)]
pub struct Relay {
    state: Arc<Mutex<State>>,
    ports: Arc<[[u16; 2]]>,
    _running: Arc<oneshot::Sender<()>>,
}

fn locked(state: &Mutex<State>) -> MutexGuard<'_, State> {
    state.lock().unwrap_or_else(PoisonError::into_inner)
}

fn link_index(client: PeerId) -> Option<usize> {
    usize::from(client).checked_sub(1)
}

fn conditions_seed(seed: u64, client: PeerId, side: usize) -> u64 {
    let stream = u64::from(client) * 2 + side as u64;
    SplitMix64::new(seed.wrapping_add(SplitMix64::new(stream).next_u64())).next_u64()
}

fn bound_socket() -> io::Result<(UdpSocket, u16)> {
    let socket = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0))?;
    socket.set_nonblocking(true)?;
    let port = socket.local_addr()?.port();
    Ok((socket, port))
}

impl Relay {
    pub fn spawn(clients: PeerId, seed: u64) -> io::Result<Relay> {
        let mut links = Vec::new();
        let mut ports = Vec::new();
        let mut sockets = Vec::new();
        for client in 1..=clients {
            let (toward_host, host_port) = bound_socket()?;
            let (toward_client, client_port) = bound_socket()?;
            ports.push([host_port, client_port]);
            sockets.push([toward_host, toward_client]);
            links.push(Link {
                conditions: [TOWARD_HOST, TOWARD_CLIENT]
                    .map(|side| Conditions::new(conditions_seed(seed, client, side))),
                addresses: [None, None],
            });
        }
        let state = Arc::new(Mutex::new(State {
            links,
            traffic: RelayTraffic::default(),
        }));
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        let (running, stopped) = oneshot::channel();
        let shared = state.clone();
        thread::Builder::new()
            .name("sf-relay".to_owned())
            .spawn(move || run(runtime, sockets, shared, stopped))?;
        Ok(Relay {
            state,
            ports: ports.into(),
            _running: Arc::new(running),
        })
    }

    pub fn set_link(&self, client: PeerId, profile: LinkProfile) {
        let mut state = locked(&self.state);
        if let Some(link) = link_index(client).and_then(|index| state.links.get_mut(index)) {
            for conditions in &mut link.conditions {
                conditions.set(profile);
            }
        }
    }

    pub fn traffic(&self) -> RelayTraffic {
        locked(&self.state).traffic
    }

    pub fn host<B: Backend>(&self, backend: B) -> Relayed<B> {
        self.relayed(Seat::Host(HashMap::new()), backend)
    }

    pub fn client<B: Backend>(&self, client: PeerId, backend: B) -> Relayed<B> {
        self.relayed(Seat::Client(client), backend)
    }

    fn relayed<B: Backend>(&self, seat: Seat, inner: B) -> Relayed<B> {
        Relayed {
            relay: self.clone(),
            seat,
            inner,
        }
    }

    fn port(&self, client: PeerId, side: usize) -> Option<u16> {
        let ports = self.ports.get(link_index(client)?)?;
        Some(ports[side])
    }

    fn client_behind(&self, port: u16) -> Option<PeerId> {
        let index = self
            .ports
            .iter()
            .position(|ports| ports[TOWARD_HOST] == port)?;
        PeerId::try_from(index + 1).ok()
    }

    fn remember(&self, client: PeerId, side: usize, address: SocketAddr) {
        let mut state = locked(&self.state);
        if let Some(link) = link_index(client).and_then(|index| state.links.get_mut(index)) {
            link.addresses[side] = Some(address);
        }
    }
}

enum Seat {
    Host(HashMap<ConnId, PeerId>),
    Client(PeerId),
}

pub struct Relayed<B: Backend> {
    relay: Relay,
    seat: Seat,
    inner: B,
}

impl<B: Backend> Relayed<B> {
    fn redirected(&self, conn: ConnId, sdp: &str) -> Option<String> {
        let (client, own_side, announced_side) = match &self.seat {
            Seat::Host(conns) => (*conns.get(&conn)?, TOWARD_HOST, TOWARD_CLIENT),
            Seat::Client(client) => (*client, TOWARD_CLIENT, TOWARD_HOST),
        };
        let port = self.relay.port(client, announced_side)?;
        let (sdp, real) = through_relay(sdp, port)?;
        self.relay.remember(client, own_side, real);
        Some(sdp)
    }
}

impl<B: Backend> Backend for Relayed<B> {
    fn execute(&mut self, command: BackendCommand) {
        if let Seat::Host(conns) = &mut self.seat {
            match &command {
                BackendCommand::AcceptOffer {
                    conn, offer_sdp, ..
                } => {
                    if let Some(client) = through_relay(offer_sdp, 0)
                        .and_then(|(_, relay)| self.relay.client_behind(relay.port()))
                    {
                        conns.insert(*conn, client);
                    }
                }
                BackendCommand::ClosePeer { conn } => {
                    conns.remove(conn);
                }
                _ => {}
            }
        }
        self.inner.execute(command);
    }

    fn poll(&mut self, out: &mut Vec<BackendEvent>) {
        let mut incoming = Vec::new();
        self.inner.poll(&mut incoming);
        for event in incoming {
            out.push(match event {
                BackendEvent::Description { conn, sdp } => match self.redirected(conn, &sdp) {
                    Some(sdp) => BackendEvent::Description { conn, sdp },
                    None => BackendEvent::PeerFailed {
                        conn,
                        reason: NO_ADDRESS.to_owned(),
                    },
                },
                event => event,
            });
        }
    }

    fn now_ms(&self) -> u64 {
        self.inner.now_ms()
    }
}

fn host_candidate(line: &str) -> Option<SocketAddr> {
    let mut fields = line.strip_prefix("a=candidate:")?.split_ascii_whitespace();
    let transport = fields.nth(2)?;
    let address: Ipv4Addr = fields.nth(1)?.parse().ok()?;
    let port: u16 = fields.next()?.parse().ok()?;
    let usable = address.is_loopback()
        && transport.eq_ignore_ascii_case("udp")
        && fields.next() == Some("typ")
        && fields.next() == Some("host");
    usable.then(|| SocketAddr::new(IpAddr::V4(address), port))
}

fn with_port(line: &str, port: u16) -> String {
    let port = port.to_string();
    let mut fields: Vec<&str> = line.split(' ').collect();
    fields[5] = &port;
    fields.join(" ")
}

fn through_relay(sdp: &str, port: u16) -> Option<(String, SocketAddr)> {
    let mut rewritten = String::with_capacity(sdp.len());
    let mut real = None;
    for line in sdp.split_inclusive('\n') {
        if !line.starts_with("a=candidate:") {
            rewritten.push_str(line);
        } else if real.is_none()
            && let Some(address) = host_candidate(line)
        {
            real = Some(address);
            rewritten.push_str(&with_port(line, port));
        }
    }
    real.map(|real| (rewritten, real))
}

fn run(
    runtime: Runtime,
    sockets: Vec<[UdpSocket; 2]>,
    state: Arc<Mutex<State>>,
    stopped: oneshot::Receiver<()>,
) {
    runtime.block_on(async move {
        let started = Instant::now();
        for (link, pair) in sockets.into_iter().enumerate() {
            let [Ok(toward_host), Ok(toward_client)] = pair.map(AsyncUdpSocket::from_std) else {
                continue;
            };
            let toward_host = Arc::new(toward_host);
            let toward_client = Arc::new(toward_client);
            tokio::spawn(forward(
                toward_host.clone(),
                toward_client.clone(),
                state.clone(),
                link,
                TOWARD_HOST,
                started,
            ));
            tokio::spawn(forward(
                toward_client,
                toward_host,
                state.clone(),
                link,
                TOWARD_CLIENT,
                started,
            ));
        }
        let _ = stopped.await;
    });
}

struct Delayed {
    due: Instant,
    order: u64,
    destination: SocketAddr,
    datagram: Vec<u8>,
}

impl Delayed {
    fn key(&self) -> (Instant, u64) {
        (self.due, self.order)
    }
}

impl PartialEq for Delayed {
    fn eq(&self, other: &Delayed) -> bool {
        self.key() == other.key()
    }
}

impl Eq for Delayed {}

impl PartialOrd for Delayed {
    fn partial_cmp(&self, other: &Delayed) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Delayed {
    fn cmp(&self, other: &Delayed) -> std::cmp::Ordering {
        self.key().cmp(&other.key())
    }
}

async fn forward(
    from: Arc<AsyncUdpSocket>,
    to: Arc<AsyncUdpSocket>,
    state: Arc<Mutex<State>>,
    link: usize,
    side: usize,
    started: Instant,
) {
    let mut queue: BinaryHeap<Reverse<Delayed>> = BinaryHeap::new();
    let mut order = 0;
    let mut buffer = vec![0; MAX_DATAGRAM];
    loop {
        while queue
            .peek()
            .is_some_and(|Reverse(next)| next.due <= Instant::now())
        {
            if let Some(Reverse(next)) = queue.pop() {
                let _ = to.send_to(&next.datagram, next.destination).await;
            }
        }
        let next_due = queue.peek().map(|Reverse(next)| next.due);
        let wake = async {
            match next_due {
                Some(due) => sleep_until(due).await,
                None => future::pending().await,
            }
        };
        tokio::select! {
            received = from.recv_from(&mut buffer) => {
                let Ok((length, source)) = received else {
                    continue;
                };
                let now = started.elapsed().as_micros() as u64;
                let (arrivals, destination) = receive(&state, link, side, source, length, now);
                let Some(destination) = destination else {
                    continue;
                };
                for due in arrivals
                    .into_iter()
                    .flatten()
                    .filter_map(|at| started.checked_add(Duration::from_micros(at)))
                {
                    queue.push(Reverse(Delayed {
                        due,
                        order,
                        destination,
                        datagram: buffer[..length].to_vec(),
                    }));
                    order += 1;
                }
            }
            () = wake => {}
        }
    }
}

fn receive(
    state: &Mutex<State>,
    link: usize,
    side: usize,
    source: SocketAddr,
    length: usize,
    now_us: u64,
) -> ([Option<u64>; 2], Option<SocketAddr>) {
    let mut state = locked(state);
    let State { links, traffic } = &mut *state;
    let link = &mut links[link];
    link.addresses[side] = Some(source);
    let arrivals = link.conditions[side].arrivals(now_us, length);
    traffic.packets += 1;
    traffic.bytes += length as u64 + IP_UDP_HEADER;
    if arrivals == [None, None] {
        traffic.lost_packets += 1;
    }
    (arrivals, link.addresses[1 - side])
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEAD: &str = concat!(
        "v=0\r\n",
        "o=- 6336372099382372442 25073678 IN IP4 0.0.0.0\r\n",
        "s=-\r\n",
        "t=0 0\r\n",
        "a=fingerprint:sha-256 82:D6:A9:B0:09:D0:4D:C9:AB:F7:AC:FF:2E:48:7B:08:61:71:79:59:35:5A:28:9A:A6:0C:C1:64:FA:3E:FB:47\r\n",
        "a=extmap-allow-mixed\r\n",
        "a=group:BUNDLE 0\r\n",
        "m=application 9 UDP/DTLS/SCTP webrtc-datachannel\r\n",
        "c=IN IP4 0.0.0.0\r\n",
        "a=setup:actpass\r\n",
        "a=mid:0\r\n",
        "a=sendrecv\r\n",
        "a=sctp-port:5000\r\n",
        "a=max-message-size:65536\r\n",
        "a=ice-ufrag:TlmqXMHBVnyfWAXr\r\n",
        "a=ice-pwd:zMDdsXYjzyjtGsPqtuJGfxRCzUiFmFWr\r\n",
    );
    const FIRST: &str = "a=candidate:607854466 1 udp 2130706431 127.0.0.1 46643 typ host\r\n";
    const SECOND: &str = "a=candidate:607854466 2 udp 2130706431 127.0.0.1 46643 typ host\r\n";
    const REWRITTEN: &str = "a=candidate:607854466 1 udp 2130706431 127.0.0.1 9000 typ host\r\n";
    const TAIL: &str = "a=end-of-candidates\r\n";

    fn description(candidates: &[&str]) -> String {
        format!("{HEAD}{}{TAIL}", candidates.concat())
    }

    fn real_address() -> SocketAddr {
        "127.0.0.1:46643".parse().expect("address")
    }

    #[test]
    fn only_one_candidate_remains_and_points_to_the_relay() {
        let (sdp, real) = through_relay(&description(&[FIRST, SECOND]), 9000).expect("rewritten");
        let candidates: Vec<&str> = sdp
            .split_inclusive('\n')
            .filter(|line| line.starts_with("a=candidate"))
            .collect();
        assert_eq!(candidates, vec![REWRITTEN]);
        assert_eq!(real, real_address());
    }

    #[test]
    fn the_rest_of_the_description_is_untouched() {
        let (sdp, _) = through_relay(&description(&[FIRST, SECOND]), 9000).expect("rewritten");
        assert_eq!(sdp, description(&[REWRITTEN]));
    }

    #[test]
    fn a_description_without_a_usable_address_is_refused() {
        assert_eq!(through_relay(&description(&[]), 9000), None);
        let hidden = "a=candidate:1 1 udp 2130706431 1b2c3d4e.local 46643 typ host\r\n";
        let stream = "a=candidate:2 1 tcp 1671430143 127.0.0.1 9 typ host tcptype active\r\n";
        assert_eq!(through_relay(&description(&[hidden, stream]), 9000), None);
    }

    #[test]
    fn a_candidate_outside_the_loopback_is_refused() {
        let outside = "a=candidate:5 1 udp 2130706431 192.0.2.2 46643 typ host\r\n";
        assert_eq!(through_relay(&description(&[outside]), 9000), None);
        let (sdp, real) =
            through_relay(&description(&[outside, FIRST, SECOND]), 9000).expect("rewritten");
        assert_eq!(sdp, description(&[REWRITTEN]));
        assert_eq!(real, real_address());
    }

    #[test]
    fn ipv6_and_reflexive_candidates_are_dropped() {
        let six = "a=candidate:3 1 udp 2130706431 2001:db8::1 46000 typ host\r\n";
        let reflexive = "a=candidate:4 1 udp 1694498815 203.0.113.7 46001 typ srflx raddr 0.0.0.0 rport 46001\r\n";
        let (sdp, real) =
            through_relay(&description(&[six, reflexive, FIRST, SECOND]), 9000).expect("rewritten");
        assert_eq!(sdp, description(&[REWRITTEN]));
        assert_eq!(real, real_address());
    }

    struct Scripted(Vec<BackendEvent>);

    impl Backend for Scripted {
        fn execute(&mut self, _command: BackendCommand) {}

        fn poll(&mut self, out: &mut Vec<BackendEvent>) {
            out.append(&mut self.0);
        }

        fn now_ms(&self) -> u64 {
            77
        }
    }

    #[test]
    fn a_relayed_description_without_address_fails_the_peer() {
        let relay = Relay::spawn(1, 1).expect("relay");
        let mut backend = relay.client(
            1,
            Scripted(vec![
                BackendEvent::SocketOpen,
                BackendEvent::Description {
                    conn: 1,
                    sdp: description(&[]),
                },
            ]),
        );
        let mut events = Vec::new();
        backend.poll(&mut events);
        assert_eq!(
            events,
            vec![
                BackendEvent::SocketOpen,
                BackendEvent::PeerFailed {
                    conn: 1,
                    reason: "aucune adresse de boucle locale pour le relais".to_string(),
                },
            ]
        );
        assert_eq!(backend.now_ms(), 77);
    }
}
