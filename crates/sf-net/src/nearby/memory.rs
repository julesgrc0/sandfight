use super::radio::{LinkId, MAX_NEARBY_GUESTS, Radio, RadioCommand, RadioEvent};
use crate::splitmix::SplitMix64;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

const ADVERTISE_EVERY_MS: u64 = 1_000;
const DEFAULT_ROOM: usize = 182;
const ROOM_UNKNOWN_TO_HOST: usize = 20;
const HOST_SIDE: usize = 0;
const GUEST_SIDE: usize = 1;

enum Action {
    Connect {
        guest: usize,
        link: LinkId,
        place: String,
    },
    Deliver {
        link: usize,
        side: usize,
        event: RadioEvent,
    },
    Advertise {
        scanner: usize,
        scan: u64,
    },
}

#[derive(Default)]
struct Node {
    name: String,
    alive: bool,
    card: Option<Vec<u8>>,
    scan: Option<u64>,
    found: Vec<usize>,
    inbox: Vec<RadioEvent>,
}

struct Link {
    nodes: [usize; 2],
    guest_link: LinkId,
    open: [bool; 2],
    cut: bool,
    last_due: [u64; 2],
}

struct World {
    now: u64,
    scheduled: u64,
    random: SplitMix64,
    loss: u64,
    latency: u64,
    jitter: u64,
    room: usize,
    limits: Option<(usize, usize)>,
    cut: bool,
    nodes: Vec<Node>,
    links: Vec<Link>,
    queue: BTreeMap<(u64, u64), Action>,
}

impl World {
    fn delay(&mut self) -> u64 {
        self.latency + self.random.next_u64() % (self.jitter + 1)
    }

    fn schedule(&mut self, at: u64, action: Action) {
        self.scheduled += 1;
        self.queue.insert((at, self.scheduled), action);
    }

    fn id_on(&self, link: usize, side: usize) -> LinkId {
        if side == HOST_SIDE {
            link as LinkId + 1
        } else {
            self.links[link].guest_link
        }
    }

    fn find(&self, node: usize, id: LinkId) -> Option<(usize, usize)> {
        (0..self.links.len()).find_map(|link| {
            [HOST_SIDE, GUEST_SIDE]
                .into_iter()
                .find(|&side| {
                    self.links[link].nodes[side] == node
                        && self.links[link].open[side]
                        && self.id_on(link, side) == id
                })
                .map(|side| (link, side))
        })
    }

    fn deliver(&mut self, link: usize, side: usize, at: u64, event: RadioEvent) {
        let due = &mut self.links[link].last_due[side];
        *due = (*due).max(at);
        self.schedule(at, Action::Deliver { link, side, event });
    }

    fn notify(&mut self, node: usize, event: RadioEvent) {
        if self.nodes[node].alive {
            self.nodes[node].inbox.push(event);
        }
    }

    fn close(&mut self, link: usize, side: usize) {
        if !std::mem::take(&mut self.links[link].open[side]) {
            return;
        }
        let other = 1 - side;
        if self.links[link].cut || !self.links[link].open[other] {
            return;
        }
        let at = (self.now + self.delay()).max(self.links[link].last_due[other]);
        let closed = RadioEvent::Closed {
            link: self.id_on(link, other),
        };
        self.deliver(link, other, at, closed);
    }

    fn cancel_connects(&mut self, node: usize, id: Option<LinkId>) {
        self.queue.retain(|_, action| {
            !matches!(action, Action::Connect { guest, link, .. }
                if *guest == node && id.is_none_or(|id| id == *link))
        });
    }

    fn connect(&mut self, guest: usize, id: LinkId, place: &str) {
        let Some(host) = self
            .nodes
            .iter()
            .rposition(|node| node.alive && node.card.is_some() && node.name == place)
        else {
            return self.notify(guest, RadioEvent::Closed { link: id });
        };
        for link in 0..self.links.len() {
            if self.links[link].nodes != [host, guest] {
                continue;
            }
            for side in [HOST_SIDE, GUEST_SIDE] {
                if std::mem::take(&mut self.links[link].open[side]) {
                    let closed = RadioEvent::Closed {
                        link: self.id_on(link, side),
                    };
                    self.notify(self.links[link].nodes[side], closed);
                }
            }
        }
        let taken = self
            .links
            .iter()
            .filter(|link| link.nodes[HOST_SIDE] == host && link.open[HOST_SIDE])
            .count();
        if taken >= MAX_NEARBY_GUESTS {
            return self.notify(guest, RadioEvent::Full { link: id });
        }
        self.links.push(Link {
            nodes: [host, guest],
            guest_link: id,
            open: [true, true],
            cut: false,
            last_due: [self.now; 2],
        });
        let link = self.links.len() - 1;
        let opened = RadioEvent::Opened {
            link: self.id_on(link, HOST_SIDE),
            room: ROOM_UNKNOWN_TO_HOST,
        };
        self.notify(host, opened);
        let opened = RadioEvent::Opened {
            link: id,
            room: self.room,
        };
        self.notify(guest, opened);
    }

    fn advertise(&mut self, scanner: usize, scan: u64) {
        if self.nodes[scanner].scan != Some(scan) {
            return;
        }
        for host in 0..self.nodes.len() {
            let node = &self.nodes[host];
            let Some(card) = node.card.clone() else {
                continue;
            };
            let place = node.name.clone();
            let event = if self.nodes[scanner].found.contains(&host) {
                RadioEvent::Seen { place }
            } else {
                self.nodes[scanner].found.push(host);
                RadioEvent::Found { place, card }
            };
            self.notify(scanner, event);
        }
        self.schedule(
            self.now + ADVERTISE_EVERY_MS,
            Action::Advertise { scanner, scan },
        );
    }

    fn run_until(&mut self, limit: u64) {
        while self
            .queue
            .first_key_value()
            .is_some_and(|(&(at, _), _)| at <= limit)
        {
            let Some(((at, _), action)) = self.queue.pop_first() else {
                break;
            };
            self.now = self.now.max(at);
            match action {
                Action::Connect { guest, link, place } => self.connect(guest, link, &place),
                Action::Advertise { scanner, scan } => self.advertise(scanner, scan),
                Action::Deliver { link, side, event } => {
                    if !self.links[link].open[side] {
                        continue;
                    }
                    if matches!(event, RadioEvent::Closed { .. }) {
                        self.links[link].open[side] = false;
                    }
                    self.notify(self.links[link].nodes[side], event);
                }
            }
        }
    }

    fn execute(&mut self, node: usize, command: RadioCommand) {
        match command {
            RadioCommand::Host { card } => self.nodes[node].card = Some(card),
            RadioCommand::StopHosting => self.nodes[node].card = None,
            RadioCommand::Scan => {
                self.scheduled += 1;
                let scan = self.scheduled;
                self.nodes[node].scan = Some(scan);
                self.nodes[node].found.clear();
                let at = self.now + self.delay();
                self.schedule(
                    at,
                    Action::Advertise {
                        scanner: node,
                        scan,
                    },
                );
            }
            RadioCommand::StopScan => self.nodes[node].scan = None,
            RadioCommand::Connect { link, place } => {
                let at = self.now + self.delay();
                self.schedule(
                    at,
                    Action::Connect {
                        guest: node,
                        link,
                        place,
                    },
                );
            }
            RadioCommand::Send { link, frame } => self.send(node, link, frame),
            RadioCommand::Close { link } => {
                self.cancel_connects(node, Some(link));
                if let Some((link, side)) = self.find(node, link) {
                    self.close(link, side);
                }
            }
        }
    }

    fn send(&mut self, node: usize, id: LinkId, mut frame: Vec<u8>) {
        let Some((link, side)) = self.find(node, id) else {
            return;
        };
        let lost = self.random.next_u64() % 100 < self.loss;
        if lost || self.links[link].cut {
            return;
        }
        let (up, down) = self.limits.unwrap_or((self.room, self.room));
        let limit = if side == GUEST_SIDE { up } else { down };
        if frame.len() > limit {
            if !self.cut {
                return;
            }
            frame.truncate(limit);
        }
        let other = 1 - side;
        let event = RadioEvent::Frame {
            link: self.id_on(link, other),
            frame,
        };
        let at = self.now + self.delay();
        self.deliver(link, other, at, event);
    }

    fn remove(&mut self, node: usize) {
        self.nodes[node] = Node {
            name: std::mem::take(&mut self.nodes[node].name),
            ..Node::default()
        };
        self.cancel_connects(node, None);
        for link in 0..self.links.len() {
            for side in [HOST_SIDE, GUEST_SIDE] {
                if self.links[link].nodes[side] == node {
                    self.close(link, side);
                }
            }
        }
    }
}

pub struct MemoryRadios {
    world: Rc<RefCell<World>>,
}

impl MemoryRadios {
    pub fn new(seed: u64) -> MemoryRadios {
        MemoryRadios {
            world: Rc::new(RefCell::new(World {
                now: 0,
                scheduled: 0,
                random: SplitMix64::new(seed),
                loss: 0,
                latency: 0,
                jitter: 0,
                room: DEFAULT_ROOM,
                limits: None,
                cut: false,
                nodes: Vec::new(),
                links: Vec::new(),
                queue: BTreeMap::new(),
            })),
        }
    }

    pub fn radio(&self, name: &str) -> MemoryRadio {
        let mut world = self.world.borrow_mut();
        world.nodes.push(Node {
            name: name.to_string(),
            alive: true,
            ..Node::default()
        });
        MemoryRadio {
            node: world.nodes.len() - 1,
            world: Rc::clone(&self.world),
        }
    }

    pub fn set_loss(&self, percent: u32) {
        self.world.borrow_mut().loss = u64::from(percent);
    }

    pub fn set_latency(&self, ms: u32, jitter: u32) {
        let mut world = self.world.borrow_mut();
        world.latency = u64::from(ms);
        world.jitter = u64::from(jitter);
    }

    pub fn set_room(&self, room: usize) {
        self.world.borrow_mut().room = room;
    }

    pub fn set_limits(&self, up: usize, down: usize, cut: bool) {
        let mut world = self.world.borrow_mut();
        world.limits = Some((up, down));
        world.cut = cut;
    }

    pub fn advance(&self, ms: u32) {
        let mut world = self.world.borrow_mut();
        let target = world.now + u64::from(ms);
        world.run_until(target);
        world.now = target;
    }

    pub fn cut(&self, link: LinkId) {
        let mut world = self.world.borrow_mut();
        let index = (link as usize).checked_sub(1);
        if let Some(link) = index.and_then(|index| world.links.get_mut(index)) {
            link.cut = true;
        }
    }
}

pub struct MemoryRadio {
    node: usize,
    world: Rc<RefCell<World>>,
}

impl Radio for MemoryRadio {
    fn execute(&mut self, command: RadioCommand) {
        self.world.borrow_mut().execute(self.node, command);
    }

    fn poll(&mut self, out: &mut Vec<RadioEvent>) {
        let mut world = self.world.borrow_mut();
        let now = world.now;
        world.run_until(now);
        out.append(&mut world.nodes[self.node].inbox);
    }

    fn now_ms(&self) -> u64 {
        self.world.borrow().now
    }
}

impl Drop for MemoryRadio {
    fn drop(&mut self) {
        self.world.borrow_mut().remove(self.node);
    }
}
