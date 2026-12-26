use std::cell::{Cell, RefCell};
use std::rc::Rc;

use crate::support::Hub;
use sf_net::{
    Backend, BackendCommand, BackendEvent, HOST, JoinLink, Role, RoomCode, RtcCore, RtcTransport,
    SignalingServer, Transport, TransportEvent,
};

struct FakeBackend {
    hub: Rc<RefCell<Hub>>,
    node: usize,
    clock: Rc<Cell<u64>>,
}

impl Backend for FakeBackend {
    fn execute(&mut self, command: BackendCommand) {
        self.hub.borrow_mut().execute(self.node, command);
    }

    fn poll(&mut self, out: &mut Vec<BackendEvent>) {
        out.extend(self.hub.borrow_mut().take(self.node));
    }

    fn now_ms(&self) -> u64 {
        self.clock.get()
    }
}

fn code() -> RoomCode {
    RoomCode::generate(0x1234_5678)
}

fn backend(hub: &Rc<RefCell<Hub>>, node: usize, clock: &Rc<Cell<u64>>) -> FakeBackend {
    FakeBackend {
        hub: Rc::clone(hub),
        node,
        clock: Rc::clone(clock),
    }
}

fn host_transport(hub: &Rc<RefCell<Hub>>, clock: &Rc<Cell<u64>>) -> RtcTransport<FakeBackend> {
    let core = RtcCore::new(
        Role::Host { code: code() },
        SignalingServer::local(9000),
        Vec::new(),
        1,
    );
    RtcTransport::new(core, backend(hub, 0, clock))
}

fn joiner_transport(
    hub: &Rc<RefCell<Hub>>,
    clock: &Rc<Cell<u64>>,
    node: usize,
) -> RtcTransport<FakeBackend> {
    let link = JoinLink {
        code: code(),
        signaling: None,
    };
    let core = RtcCore::new(
        Role::Join {
            link,
            name: "Ana".to_string(),
        },
        SignalingServer::local(9000),
        Vec::new(),
        node as u64 * 7,
    );
    RtcTransport::new(core, backend(hub, node, clock))
}

fn settle(transports: &mut [&mut RtcTransport<FakeBackend>]) -> Vec<Vec<TransportEvent>> {
    let mut collected = vec![Vec::new(); transports.len()];
    for _ in 0..10 {
        for (index, transport) in transports.iter_mut().enumerate() {
            transport.poll(&mut collected[index]);
        }
    }
    collected
}

#[test]
fn transport_connects_and_exchanges() {
    let hub = Rc::new(RefCell::new(Hub::new(2)));
    let clock = Rc::new(Cell::new(0));
    let mut host = host_transport(&hub, &clock);
    let mut joiner = joiner_transport(&hub, &clock, 1);

    let events = settle(&mut [&mut host, &mut joiner]);
    assert_eq!(events[0], vec![TransportEvent::Connected(1)]);
    assert_eq!(events[1], vec![TransportEvent::Connected(HOST)]);

    host.send(1, b"hello joiner");
    joiner.send(HOST, b"hello host");
    let events = settle(&mut [&mut host, &mut joiner]);
    assert_eq!(
        events[0],
        vec![TransportEvent::Message(1, b"hello host".to_vec())]
    );
    assert_eq!(
        events[1],
        vec![TransportEvent::Message(HOST, b"hello joiner".to_vec())]
    );

    host.disconnect(1);
    let events = settle(&mut [&mut host, &mut joiner]);
    assert_eq!(events[0], vec![TransportEvent::Disconnected(1)]);
    assert_eq!(events[1], vec![TransportEvent::Disconnected(HOST)]);
}

#[test]
fn transport_peers_lists_connected_only() {
    let hub = Rc::new(RefCell::new(Hub::new(3)));
    let clock = Rc::new(Cell::new(0));
    let mut host = host_transport(&hub, &clock);
    assert!(host.peers().is_empty());
    host.set_accepting(false);
    let mut refused = joiner_transport(&hub, &clock, 1);
    settle(&mut [&mut host, &mut refused]);
    assert!(host.peers().is_empty());
    assert!(refused.peers().is_empty());

    host.set_accepting(true);
    let mut joiner = joiner_transport(&hub, &clock, 2);
    settle(&mut [&mut host, &mut joiner]);
    assert_eq!(host.peers(), vec![1]);
    assert_eq!(joiner.peers(), vec![HOST]);
}

#[test]
fn fast_messages_cross_both_ways() {
    let hub = Rc::new(RefCell::new(Hub::new(2)));
    let clock = Rc::new(Cell::new(0));
    let mut host = host_transport(&hub, &clock);
    let mut joiner = joiner_transport(&hub, &clock, 1);
    settle(&mut [&mut host, &mut joiner]);

    host.send_fast(1, b"fast down");
    joiner.send_fast(HOST, b"fast up");
    let events = settle(&mut [&mut host, &mut joiner]);
    assert_eq!(
        events[0],
        vec![TransportEvent::Message(1, b"fast up".to_vec())]
    );
    assert_eq!(
        events[1],
        vec![TransportEvent::Message(HOST, b"fast down".to_vec())]
    );
}
