use crate::conditions::{Conditions, LinkProfile};
use crate::fast_lane::{ACK_SIZE, FastAcks, FastLane, FastPacket};
use crate::sctp::{Acknowledgment, DELAYED_ACK_US, DataPacket, Outgoing, Receiver, Sack, Sender};
use crate::splitmix::SplitMix64;
use crate::transport::{HOST, PeerId, Transport, TransportEvent};
use crate::wire::{Fragmenter, Reassembler};
use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::{BinaryHeap, VecDeque};
use std::rc::Rc;

const MAX_MESSAGE: usize = 16 * 1024 * 1024;
const WIRE_OVERHEAD: usize = 65;
const MICROS_PER_MS: u64 = 1000;
const MAX_LOSS_PERCENT: u32 = 99;
const DOWN: usize = 0;
const UP: usize = 1;

fn reverse(direction: usize) -> usize {
    1 - direction
}

enum Event {
    Connected,
    Disconnected,
    Data(u64, DataPacket),
    Sack(u64, Sack),
    AckTimeout(u64, u64),
    Timeout(u64, u64),
    Fast(u64, FastPacket),
    FastAck(u64, u64, u64),
    FastAckTimeout(u64, u64),
}

impl Event {
    fn epoch(&self) -> Option<u64> {
        match self {
            Event::Connected | Event::Disconnected => None,
            Event::Data(epoch, _)
            | Event::Sack(epoch, _)
            | Event::AckTimeout(epoch, _)
            | Event::Timeout(epoch, _)
            | Event::Fast(epoch, _)
            | Event::FastAck(epoch, _, _)
            | Event::FastAckTimeout(epoch, _) => Some(*epoch),
        }
    }
}

struct Scheduled {
    at: u64,
    order: u64,
    link: usize,
    direction: usize,
    event: Event,
}

impl PartialEq for Scheduled {
    fn eq(&self, other: &Scheduled) -> bool {
        self.order == other.order
    }
}

impl Eq for Scheduled {}

impl PartialOrd for Scheduled {
    fn partial_cmp(&self, other: &Scheduled) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Scheduled {
    fn cmp(&self, other: &Scheduled) -> Ordering {
        (other.at, other.order).cmp(&(self.at, self.order))
    }
}

struct Flow {
    sender: Sender,
    receiver: Receiver,
    fragmenter: Fragmenter,
    reassembler: Reassembler,
    fast: FastLane,
    inbox: VecDeque<TransportEvent>,
    in_flight: usize,
}

impl Flow {
    fn new() -> Flow {
        Flow {
            sender: Sender::new(),
            receiver: Receiver::new(),
            fragmenter: Fragmenter::new(),
            reassembler: Reassembler::new(MAX_MESSAGE),
            fast: FastLane::default(),
            inbox: VecDeque::new(),
            in_flight: 0,
        }
    }

    fn cut(&mut self) {
        self.inbox
            .retain(|event| matches!(event, TransportEvent::Connected(_)));
        self.reassembler = Reassembler::new(MAX_MESSAGE);
        self.in_flight = 0;
    }

    fn drain(&mut self, connected: &mut bool, out: &mut Vec<TransportEvent>) {
        while let Some(event) = self.inbox.pop_front() {
            match event {
                TransportEvent::Connected(_) => *connected = true,
                TransportEvent::Disconnected(_) => *connected = false,
                TransportEvent::Message(..) => self.in_flight -= 1,
                TransportEvent::Failed(_) => {}
            }
            out.push(event);
        }
    }
}

struct Link {
    alive: bool,
    epoch: u64,
    opened_at: u64,
    paths: [Conditions; 2],
    flows: [Flow; 2],
    host_sees_client: bool,
    client_sees_host: bool,
    traffic: Traffic,
}

struct State {
    now: u64,
    profile: LinkProfile,
    seeds: SplitMix64,
    events: BinaryHeap<Scheduled>,
    scheduled: u64,
    traffic: Traffic,
    host_created: bool,
    links: Vec<Link>,
}

impl State {
    fn link_index(client: PeerId) -> Option<usize> {
        usize::from(client).checked_sub(1)
    }

    fn live_link(&self, client: PeerId) -> Option<usize> {
        Self::link_index(client)
            .filter(|&index| self.links.get(index).is_some_and(|link| link.alive))
    }

    fn schedule(&mut self, at: u64, link: usize, direction: usize, event: Event) {
        self.scheduled += 1;
        self.events.push(Scheduled {
            at,
            order: self.scheduled,
            link,
            direction,
            event,
        });
    }

    fn apply_default_profile(&mut self) {
        let profile = self.profile;
        for path in self.links.iter_mut().flat_map(|link| &mut link.paths) {
            path.set(profile);
        }
    }

    fn connect(&mut self) -> PeerId {
        let mut paths = [
            Conditions::new(self.seeds.next_u64()),
            Conditions::new(self.seeds.next_u64()),
        ];
        for path in &mut paths {
            path.set(self.profile);
        }
        let opened_at = self.now + latency_us(&paths[DOWN]);
        self.links.push(Link {
            alive: true,
            epoch: 0,
            opened_at,
            paths,
            flows: [Flow::new(), Flow::new()],
            host_sees_client: false,
            client_sees_host: false,
            traffic: Traffic::default(),
        });
        let index = self.links.len() - 1;
        for direction in [UP, DOWN] {
            self.schedule(opened_at, index, direction, Event::Connected);
        }
        PeerId::try_from(self.links.len()).expect("trop de clients")
    }

    fn transmit(&mut self, link: usize, path: usize, direction: usize, size: usize, event: Event) {
        let bytes = size + WIRE_OVERHEAD;
        let now = self.now;
        let opened_at = self.links[link].opened_at;
        let arrivals = self.links[link].paths[path].arrivals(now, bytes);
        let [first, second] = arrivals;
        for traffic in [&mut self.traffic, &mut self.links[link].traffic] {
            traffic.count_packet(bytes, first.is_none());
        }
        let Some(first) = first else {
            return;
        };
        if let Some(second) = second {
            let copy = match &event {
                Event::Data(epoch, packet) => Some(Event::Data(*epoch, packet.clone())),
                Event::Sack(epoch, sack) => Some(Event::Sack(*epoch, sack.clone())),
                Event::Fast(epoch, packet) => Some(Event::Fast(*epoch, packet.clone())),
                _ => None,
            };
            if let Some(copy) = copy {
                self.schedule(second.max(opened_at), link, direction, copy);
            }
        }
        self.schedule(first.max(opened_at), link, direction, event);
    }

    fn emit(&mut self, link: usize, direction: usize, outgoing: Outgoing) {
        let epoch = self.links[link].epoch;
        for packet in outgoing.fast {
            let size = packet.size();
            self.transmit(link, direction, direction, size, Event::Fast(epoch, packet));
        }
        for packet in outgoing.data {
            let size = packet.size();
            self.transmit(link, direction, direction, size, Event::Data(epoch, packet));
        }
        if let Some((at, generation)) = self.links[link].flows[direction].sender.take_timer() {
            self.schedule(at, link, direction, Event::Timeout(epoch, generation));
        }
    }

    fn acknowledge(&mut self, link: usize, direction: usize, sack: Sack) {
        let epoch = self.links[link].epoch;
        let size = sack.size();
        self.transmit(
            link,
            reverse(direction),
            direction,
            size,
            Event::Sack(epoch, sack),
        );
    }

    fn run_until(&mut self, limit: u64) {
        while self.events.peek().is_some_and(|next| next.at <= limit) {
            let Some(next) = self.events.pop() else {
                break;
            };
            self.now = self.now.max(next.at);
            self.dispatch(next);
        }
    }

    fn dispatch(&mut self, scheduled: Scheduled) {
        let Scheduled {
            link: index,
            direction,
            event,
            ..
        } = scheduled;
        let now = self.now;
        let link = &mut self.links[index];
        if event
            .epoch()
            .is_some_and(|epoch| !link.alive || epoch != link.epoch)
        {
            return;
        }
        let peer = if direction == DOWN {
            HOST
        } else {
            (index + 1) as PeerId
        };
        let epoch = link.epoch;
        let flow = &mut link.flows[direction];
        match event {
            Event::Connected => flow.inbox.push_back(TransportEvent::Connected(peer)),
            Event::Disconnected => flow.inbox.push_back(TransportEvent::Disconnected(peer)),
            Event::Data(_, packet) => {
                let mut delivered = Vec::new();
                let acknowledgment = flow.receiver.on_data(packet, &mut delivered);
                for message in delivered {
                    match flow.reassembler.push(&message) {
                        Ok(Some(message)) => {
                            flow.inbox.push_back(TransportEvent::Message(peer, message))
                        }
                        Ok(None) => {}
                        Err(error) => flow
                            .inbox
                            .push_back(TransportEvent::Failed(error.to_string())),
                    }
                }
                match acknowledgment {
                    Acknowledgment::Now(sack) => self.acknowledge(index, direction, sack),
                    Acknowledgment::Later(generation) => self.schedule(
                        now + DELAYED_ACK_US,
                        index,
                        direction,
                        Event::AckTimeout(epoch, generation),
                    ),
                }
            }
            Event::Sack(_, sack) => {
                let outgoing = flow.sender.on_sack(now, &sack);
                self.emit(index, direction, outgoing);
            }
            Event::AckTimeout(_, generation) => {
                if let Some(sack) = flow.receiver.on_ack_timeout(generation) {
                    self.acknowledge(index, direction, sack);
                }
            }
            Event::Timeout(_, generation) => {
                let outgoing = flow.sender.on_timeout(now, generation);
                self.emit(index, direction, outgoing);
            }
            Event::Fast(_, packet) => {
                flow.in_flight += 1;
                flow.inbox
                    .push_back(TransportEvent::Message(peer, packet.data().to_vec()));
                match flow.fast.on_packet(&packet) {
                    FastAcks::Now(count) => {
                        for _ in 0..count {
                            self.acknowledge_fast(index, direction);
                        }
                    }
                    FastAcks::Later(generation) => self.schedule(
                        now + DELAYED_ACK_US,
                        index,
                        direction,
                        Event::FastAckTimeout(epoch, generation),
                    ),
                }
            }
            Event::FastAck(_, newest, expected) => {
                let outgoing = flow.sender.on_fast_ack(now, newest, expected);
                self.emit(index, direction, outgoing);
            }
            Event::FastAckTimeout(_, generation) => {
                if flow.fast.on_ack_timeout(generation) {
                    self.acknowledge_fast(index, direction);
                }
            }
        }
    }

    fn acknowledge_fast(&mut self, link: usize, direction: usize) {
        let epoch = self.links[link].epoch;
        let lane = &self.links[link].flows[direction].fast;
        let (newest, expected) = (lane.newest(), lane.expected());
        self.transmit(
            link,
            reverse(direction),
            direction,
            ACK_SIZE,
            Event::FastAck(epoch, newest, expected),
        );
    }

    fn count_payload(&mut self, client: PeerId, direction: usize, bytes: usize) {
        self.traffic.count_payload(direction, bytes);
        if let Some(link) = Self::link_index(client).and_then(|index| self.links.get_mut(index)) {
            link.traffic.count_payload(direction, bytes);
        }
    }

    fn send_fast(&mut self, client: PeerId, direction: usize, payload: &[u8]) {
        self.count_payload(client, direction, payload.len());
        let Some(index) = self.live_link(client) else {
            return;
        };
        let now = self.now;
        let outgoing = self.links[index].flows[direction]
            .sender
            .send_once(now, payload);
        self.emit(index, direction, outgoing);
    }

    fn send(&mut self, client: PeerId, direction: usize, payload: &[u8]) {
        self.count_payload(client, direction, payload.len());
        let Some(index) = self.live_link(client) else {
            return;
        };
        let now = self.now;
        let flow = &mut self.links[index].flows[direction];
        flow.in_flight += 1;
        let mut outgoing = Outgoing::default();
        for message in flow.fragmenter.split(payload) {
            outgoing.data.extend(flow.sender.send(now, &message).data);
        }
        self.emit(index, direction, outgoing);
    }

    fn sever(&mut self, client: PeerId) {
        let Some(index) = self.live_link(client) else {
            return;
        };
        let now = self.now;
        let link = &mut self.links[index];
        link.alive = false;
        link.epoch += 1;
        link.flows.iter_mut().for_each(Flow::cut);
        let dues = [DOWN, UP]
            .map(|direction| (now + latency_us(&link.paths[direction])).max(link.opened_at));
        for direction in [UP, DOWN] {
            self.schedule(dues[direction], index, direction, Event::Disconnected);
        }
    }
}

fn latency_us(path: &Conditions) -> u64 {
    (path.profile().latency_ms * MICROS_PER_MS as f64) as u64
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct Traffic {
    pub sent_by_host: u64,
    pub sent_by_clients: u64,
    pub packets: u64,
    pub wire_bytes: u64,
    pub lost_packets: u64,
}

impl Traffic {
    fn count_payload(&mut self, direction: usize, bytes: usize) {
        if direction == DOWN {
            self.sent_by_host += bytes as u64;
        } else {
            self.sent_by_clients += bytes as u64;
        }
    }

    fn count_packet(&mut self, bytes: usize, lost: bool) {
        self.packets += 1;
        self.wire_bytes += bytes as u64;
        self.lost_packets += u64::from(lost);
    }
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
                profile: LinkProfile::default(),
                seeds: SplitMix64::new(seed),
                events: BinaryHeap::new(),
                scheduled: 0,
                traffic: Traffic::default(),
                host_created: false,
                links: Vec::new(),
            })),
        }
    }

    pub fn set_latency(&self, base_ms: u32, jitter_ms: u32) {
        let mut state = self.state.borrow_mut();
        state.profile.latency_ms = f64::from(base_ms);
        state.profile.jitter_ms = f64::from(jitter_ms);
        state.apply_default_profile();
    }

    pub fn set_loss(&self, percent: u32) {
        let mut state = self.state.borrow_mut();
        state.profile.loss = f64::from(percent.min(MAX_LOSS_PERCENT)) / 100.0;
        state.apply_default_profile();
    }

    pub fn set_link(&self, client: PeerId, profile: LinkProfile) {
        let mut state = self.state.borrow_mut();
        let Some(link) = State::link_index(client).and_then(|index| state.links.get_mut(index))
        else {
            return;
        };
        for path in &mut link.paths {
            path.set(profile);
        }
    }

    pub fn traffic(&self) -> Traffic {
        self.state.borrow().traffic
    }

    pub fn link_traffic(&self, client: PeerId) -> Traffic {
        State::link_index(client)
            .and_then(|index| {
                self.state
                    .borrow()
                    .links
                    .get(index)
                    .map(|link| link.traffic)
            })
            .unwrap_or_default()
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
        let client = state.connect();
        MemoryTransport {
            state: Rc::clone(&self.state),
            role: Role::Client(client),
        }
    }

    pub fn advance(&self, ms: u32) {
        let mut state = self.state.borrow_mut();
        let target = state.now + u64::from(ms) * MICROS_PER_MS;
        state.run_until(target);
        state.now = target;
    }

    pub fn now_ms(&self) -> u64 {
        self.state.borrow().now / MICROS_PER_MS
    }

    pub fn sever(&self, client: PeerId) {
        self.state.borrow_mut().sever(client);
    }

    pub fn in_flight(&self) -> usize {
        self.state
            .borrow()
            .links
            .iter()
            .flat_map(|link| &link.flows)
            .map(|flow| flow.in_flight)
            .sum()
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
        state.run_until(now);
        match self.role {
            Role::Host => {
                for link in &mut state.links {
                    link.flows[UP].drain(&mut link.host_sees_client, out);
                }
            }
            Role::Client(client) => {
                if let Some(link) = State::link_index(client).and_then(|i| state.links.get_mut(i)) {
                    link.flows[DOWN].drain(&mut link.client_sees_host, out);
                }
            }
        }
    }

    fn send(&mut self, to: PeerId, payload: &[u8]) {
        let mut state = self.state.borrow_mut();
        match self.role {
            Role::Host => state.send(to, DOWN, payload),
            Role::Client(client) if to == HOST => state.send(client, UP, payload),
            Role::Client(_) => {}
        }
    }

    fn send_fast(&mut self, to: PeerId, payload: &[u8]) {
        let mut state = self.state.borrow_mut();
        match self.role {
            Role::Host => state.send_fast(to, DOWN, payload),
            Role::Client(client) if to == HOST => state.send_fast(client, UP, payload),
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
