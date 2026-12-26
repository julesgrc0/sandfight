#![cfg(feature = "native-rtc")]

use std::sync::atomic::Ordering;
use std::thread;
use std::time::{Duration, Instant};

use crate::native_support::{Watched, start_signal};
use sf_net::{
    HOST, JoinLink, NativeBackend, Role, RoomCode, RtcCore, RtcTransport, SignalingServer,
    Transport, TransportEvent,
};

const DEADLINE: Duration = Duration::from_secs(20);
const POLL_PAUSE: Duration = Duration::from_millis(10);

type Native = RtcTransport<Watched>;

fn host(port: u16, code: &RoomCode) -> Native {
    let core = RtcCore::new(
        Role::Host { code: code.clone() },
        SignalingServer::local(port),
        Vec::new(),
        11,
    );
    let backend = Watched::new(NativeBackend::spawn());
    let registered = backend.registered();
    let mut host = RtcTransport::new(core, backend);
    pump_until(&mut [&mut host], &mut [Vec::new()], |_| {
        registered.load(Ordering::Relaxed)
    });
    host
}

fn joiner(port: u16, code: &RoomCode, entropy: u64) -> Native {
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
        entropy,
    );
    RtcTransport::new(core, Watched::new(NativeBackend::spawn()))
}

fn pump_until(
    transports: &mut [&mut Native],
    seen: &mut [Vec<TransportEvent>],
    done: impl Fn(&[Vec<TransportEvent>]) -> bool,
) {
    let started = Instant::now();
    while !done(seen) {
        assert!(started.elapsed() < DEADLINE, "timed out: {seen:?}");
        for (index, transport) in transports.iter_mut().enumerate() {
            transport.poll(&mut seen[index]);
        }
        thread::sleep(POLL_PAUSE);
    }
}

fn has(events: &[TransportEvent], wanted: &TransportEvent) -> bool {
    events.iter().any(|event| event == wanted)
}

fn pattern(length: usize, salt: u8) -> Vec<u8> {
    (0..length)
        .map(|index| (index as u8).wrapping_mul(31).wrapping_add(salt))
        .collect()
}

fn connect_pair(port: u16) -> (Native, Native, Vec<Vec<TransportEvent>>) {
    let code = RoomCode::generate(0x00C0_FFEE);
    let mut host = host(port, &code);
    let mut joiner = joiner(port, &code, 3);
    let mut seen = vec![Vec::new(), Vec::new()];
    pump_until(&mut [&mut host, &mut joiner], &mut seen, |seen| {
        has(&seen[0], &TransportEvent::Connected(1))
            && has(&seen[1], &TransportEvent::Connected(HOST))
    });
    (host, joiner, seen)
}

#[test]
fn native_peers_connect_through_local_signal() {
    let port = start_signal();
    let code = RoomCode::generate(0x1234_5678);
    let started = Instant::now();
    let mut host = host(port, &code);
    let mut first = joiner(port, &code, 5);
    let mut second = joiner(port, &code, 9);
    let mut seen = vec![Vec::new(), Vec::new(), Vec::new()];
    pump_until(
        &mut [&mut host, &mut first, &mut second],
        &mut seen,
        |seen| {
            has(&seen[0], &TransportEvent::Connected(1))
                && has(&seen[0], &TransportEvent::Connected(2))
                && has(&seen[1], &TransportEvent::Connected(HOST))
                && has(&seen[2], &TransportEvent::Connected(HOST))
        },
    );
    eprintln!("connexion de deux joueurs en {:?}", started.elapsed());
    assert_eq!(host.peers(), vec![1, 2]);
    assert_eq!(first.peers(), vec![HOST]);
    assert_eq!(second.peers(), vec![HOST]);
}

#[test]
fn large_messages_cross_native_channels() {
    let port = start_signal();
    let (mut host, mut joiner, mut seen) = connect_pair(port);
    let down = pattern(1_000_000, 7);
    let up = pattern(1_000_000, 99);
    host.send(1, &down);
    joiner.send(HOST, &up);
    pump_until(&mut [&mut host, &mut joiner], &mut seen, |seen| {
        has(&seen[0], &TransportEvent::Message(1, up.clone()))
            && has(&seen[1], &TransportEvent::Message(HOST, down.clone()))
    });
}

#[test]
fn native_disconnect_is_seen_by_both() {
    let port = start_signal();
    let (mut host, mut joiner, mut seen) = connect_pair(port);
    host.disconnect(1);
    pump_until(&mut [&mut host, &mut joiner], &mut seen, |seen| {
        has(&seen[0], &TransportEvent::Disconnected(1))
            && has(&seen[1], &TransportEvent::Disconnected(HOST))
    });
    assert!(host.peers().is_empty());
    assert!(joiner.peers().is_empty());
}

#[test]
fn fast_messages_cross_native_channels() {
    let port = start_signal();
    let (mut host, mut joiner, mut seen) = connect_pair(port);
    let up = TransportEvent::Message(1, b"fait".to_vec());
    let down = TransportEvent::Message(HOST, b"vite".to_vec());
    let started = Instant::now();
    while !(has(&seen[0], &up) && has(&seen[1], &down)) {
        assert!(started.elapsed() < DEADLINE, "timed out: {seen:?}");
        host.send_fast(1, b"vite");
        joiner.send_fast(HOST, b"fait");
        host.poll(&mut seen[0]);
        joiner.poll(&mut seen[1]);
        thread::sleep(POLL_PAUSE);
    }
}
