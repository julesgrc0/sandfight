use crate::splitmix::SplitMix64;
use crate::transport::{HOST, PeerId, Transport, TransportEvent};
use crate::wire::{Fragmenter, Reassembler};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

const MAX_MESSAGE: usize = 16 * 1024 * 1024;
const MAX_RETRANSMISSIONS: u32 = 8;
const RETRANSMISSION_ROUND_TRIPS: u64 = 3;

enum Item {
    Packet(Vec<u8>),
    Connected,
    Disconnected,
}

struct Lane {
    items: VecDeque<(u64, Item)>,
    last_due: u64,
    fragmenter: Fragmenter,
    reassembler: Reassembler,
}

impl Lane {
    fn new() -> Lane {
        Lane {
            items: VecDeque::new(),
            last_due: 0,
            fragmenter: Fragmenter::new(),
            reassembler: Reassembler::new(MAX_MESSAGE),
        }
    }

    fn enqueue(&mut self, due: u64, item: Item) {
        let due = due.max(self.last_due);
        self.last_due = due;
        self.items.push_back((due, item));
    }

    fn drop_packets(&mut self) {
        self.items
            .retain(|(_, item)| !matches!(item, Item::Packet(_)));
        self.reassembler = Reassembler::new(MAX_MESSAGE);
    }

    fn deliver_due(
        &mut self,
        now: u64,
        sender: PeerId,
        connected: &mut bool,
        out: &mut Vec<TransportEvent>,
    ) {
        while self.items.front().is_some_and(|(due, _)| *due <= now) {
            let Some((_, item)) = self.items.pop_front() else {
                break;
            };
            match item {
                Item::Connected => {
                    *connected = true;
                    out.push(TransportEvent::Connected(sender));
                }
                Item::Disconnected => {
                    *connected = false;
                    out.push(TransportEvent::Disconnected(sender));
                }
                Item::Packet(packet) => match self.reassembler.push(&packet) {
                    Ok(Some(message)) => out.push(TransportEvent::Message(sender, message)),
                    Ok(None) => {}
                    Err(error) => out.push(TransportEvent::Failed(error.to_string())),
                },
            }
        }
    }
}

struct Link {
    alive: bool,
    to_host: Lane,
    to_client: Lane,
    host_sees_client: bool,
    client_sees_host: bool,
}

struct State {
    now: u64,
    base_ms: u32,
    jitter_ms: u32,
    loss_percent: u32,
    sent_by_host: u64,
    sent_by_clients: u64,
    rng: SplitMix64,
    host_created: bool,
    links: Vec<Link>,
}

impl State {
    fn link_index(client: PeerId) -> Option<usize> {
        usize::from(client).checked_sub(1)
    }

    fn live_link(&mut self, client: PeerId) -> Option<&mut Link> {
        let index = Self::link_index(client)?;
        self.links.get_mut(index).filter(|link| link.alive)
    }

    fn send(&mut self, client: PeerId, from_host: bool, payload: &[u8]) {
        let (now, base, jitter) = (self.now, u64::from(self.base_ms), self.jitter_ms);
        let loss = self.loss_percent;
        if from_host {
            self.sent_by_host += payload.len() as u64;
        } else {
            self.sent_by_clients += payload.len() as u64;
        }
        let Some(index) = Self::link_index(client) else {
            return;
        };
        let Some(link) = self.links.get_mut(index).filter(|link| link.alive) else {
            return;
        };
        let lane = if from_host {
            &mut link.to_client
        } else {
            &mut link.to_host
        };
        for packet in lane.fragmenter.split(payload) {
            let mut delay = u64::from(self.rng.up_to_inclusive(jitter));
            if loss > 0 {
                let mut retransmissions = 0;
                while retransmissions < MAX_RETRANSMISSIONS && self.rng.up_to_inclusive(99) < loss {
                    delay += RETRANSMISSION_ROUND_TRIPS * base.max(1);
                    retransmissions += 1;
                }
            }
            lane.enqueue(now + base + delay, Item::Packet(packet));
        }
    }

    fn sever(&mut self, client: PeerId) {
        let due = self.now + u64::from(self.base_ms);
        let Some(link) = self.live_link(client) else {
            return;
        };
        link.alive = false;
        for lane in [&mut link.to_host, &mut link.to_client] {
            lane.drop_packets();
            lane.enqueue(due, Item::Disconnected);
        }
    }
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct Traffic {
    pub sent_by_host: u64,
    pub sent_by_clients: u64,
}

#[derive(Clone)]
pub struct MemoryNetwork {
    state: Rc<RefCell<State>>,
}

impl MemoryNetwork {
    pub fn new(seed: u64) -> MemoryNetwork {
        MemoryNetwork {
            state: Rc::new(RefCell::new(State {
                now: 0,
                base_ms: 0,
                jitter_ms: 0,
                loss_percent: 0,
                sent_by_host: 0,
                sent_by_clients: 0,
                rng: SplitMix64::new(seed),
                host_created: false,
                links: Vec::new(),
            })),
        }
    }

    pub fn set_latency(&self, base_ms: u32, jitter_ms: u32) {
        let mut state = self.state.borrow_mut();
        state.base_ms = base_ms;
        state.jitter_ms = jitter_ms;
    }

    pub fn set_loss(&self, percent: u32) {
        self.state.borrow_mut().loss_percent = percent.min(99);
    }

    pub fn traffic(&self) -> Traffic {
        let state = self.state.borrow();
        Traffic {
            sent_by_host: state.sent_by_host,
            sent_by_clients: state.sent_by_clients,
        }
    }

    pub fn host(&self) -> MemoryTransport {
        let mut state = self.state.borrow_mut();
        assert!(!state.host_created, "l'hôte existe déjà");
        state.host_created = true;
        MemoryTransport {
            state: Rc::clone(&self.state),
            role: Role::Host,
        }
    }

    pub fn join(&self) -> MemoryTransport {
        let mut state = self.state.borrow_mut();
        assert!(
            state.host_created,
            "l'hôte doit être créé avant les clients"
        );
        let due = state.now + u64::from(state.base_ms);
        let mut link = Link {
            alive: true,
            to_host: Lane::new(),
            to_client: Lane::new(),
            host_sees_client: false,
            client_sees_host: false,
        };
        link.to_host.enqueue(due, Item::Connected);
        link.to_client.enqueue(due, Item::Connected);
        state.links.push(link);
        let client = PeerId::try_from(state.links.len()).expect("trop de clients");
        MemoryTransport {
            state: Rc::clone(&self.state),
            role: Role::Client(client),
        }
    }

    pub fn advance(&self, ms: u32) {
        self.state.borrow_mut().now += u64::from(ms);
    }

    pub fn now_ms(&self) -> u64 {
        self.state.borrow().now
    }

    pub fn sever(&self, client: PeerId) {
        self.state.borrow_mut().sever(client);
    }

    pub fn in_flight(&self) -> usize {
        self.state
            .borrow()
            .links
            .iter()
            .flat_map(|link| [&link.to_host, &link.to_client])
            .flat_map(|lane| lane.items.iter())
            .filter(|(_, item)| matches!(item, Item::Packet(_)))
            .count()
    }
}

enum Role {
    Host,
    Client(PeerId),
}

pub struct MemoryTransport {
    state: Rc<RefCell<State>>,
    role: Role,
}

impl Transport for MemoryTransport {
    fn poll(&mut self, out: &mut Vec<TransportEvent>) {
        let mut state = self.state.borrow_mut();
        let now = state.now;
        match self.role {
            Role::Host => {
                for (index, link) in state.links.iter_mut().enumerate() {
                    let client = (index + 1) as PeerId;
                    link.to_host
                        .deliver_due(now, client, &mut link.host_sees_client, out);
                }
            }
            Role::Client(client) => {
                if let Some(link) = State::link_index(client).and_then(|i| state.links.get_mut(i)) {
                    link.to_client
                        .deliver_due(now, HOST, &mut link.client_sees_host, out);
                }
            }
        }
    }

    fn send(&mut self, to: PeerId, payload: &[u8]) {
        let mut state = self.state.borrow_mut();
        match self.role {
            Role::Host => state.send(to, true, payload),
            Role::Client(client) if to == HOST => state.send(client, false, payload),
            Role::Client(_) => {}
        }
    }

    fn disconnect(&mut self, peer: PeerId) {
        let mut state = self.state.borrow_mut();
        match self.role {
            Role::Host => state.sever(peer),
            Role::Client(client) if peer == HOST => state.sever(client),
            Role::Client(_) => {}
        }
    }

    fn peers(&self) -> Vec<PeerId> {
        let state = self.state.borrow();
        match self.role {
            Role::Host => state
                .links
                .iter()
                .enumerate()
                .filter(|(_, link)| link.host_sees_client)
                .map(|(index, _)| (index + 1) as PeerId)
                .collect(),
            Role::Client(client) => State::link_index(client)
                .and_then(|index| state.links.get(index))
                .filter(|link| link.client_sees_host)
                .map(|_| vec![HOST])
                .unwrap_or_default(),
        }
    }
}
