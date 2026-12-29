use super::card::{Card, NEARBY_VERSION};
use super::frame::Frame;
use super::radio::{LinkId, Radio, RadioCommand, RadioEvent};
use super::stream::{FastReceiver, FastSender, ReliableReceiver, ReliableSender};
use crate::transport::{HOST, PeerId, Transport, TransportEvent};

const GUEST_LINK: LinkId = 1;
const KNOCK_EVERY_MS: u64 = 500;
const CONNECT_PATIENCE_MS: u64 = 20_000;
const SILENCE_MS: u64 = 10_000;
const KEEP_ALIVE_MS: u64 = 1_000;
const ACK_DELAY_MS: u64 = 20;
const MIN_ROOM: usize = 20;
const MAX_ROOM: usize = 512;
const SMALLER_ROOMS: [usize; 4] = [244, 182, 100, MIN_ROOM];
const KNOCKS_PER_ROOM: u32 = 2;

const WRONG_VERSION: &str = "Version différente";
const ROOM_FULL: &str = "Salon plein";
const TIMED_OUT: &str = "délai de connexion dépassé";
const LOST: &str = "connexion perdue";

fn bounded(room: usize) -> usize {
    room.clamp(MIN_ROOM, MAX_ROOM)
}

fn smaller(room: usize) -> usize {
    SMALLER_ROOMS
        .into_iter()
        .find(|&next| next < room)
        .unwrap_or(room)
}

struct Channel {
    link: LinkId,
    peer: Option<PeerId>,
    room: usize,
    greeted: bool,
    heard_ms: u64,
    sent_ms: u64,
    ack_due: Option<u64>,
    sender: ReliableSender,
    receiver: ReliableReceiver,
    fast_sender: FastSender,
    fast_receiver: FastReceiver,
}

impl Channel {
    fn new(link: LinkId, room: usize, now: u64) -> Channel {
        Channel {
            link,
            peer: None,
            room: bounded(room),
            greeted: false,
            heard_ms: now,
            sent_ms: now,
            ack_due: None,
            sender: ReliableSender::default(),
            receiver: ReliableReceiver::default(),
            fast_sender: FastSender::default(),
            fast_receiver: FastReceiver::default(),
        }
    }

    fn emit<R: Radio>(&mut self, radio: &mut R, frame: &Frame, now: u64) {
        self.sent_ms = now;
        radio.execute(RadioCommand::Send {
            link: self.link,
            frame: frame.encode(),
        });
    }

    fn acknowledgment(&self) -> Frame {
        Frame::Ack {
            ack: self.receiver.ack(),
            received: self.receiver.received(),
        }
    }

    fn flush<R: Radio>(&mut self, radio: &mut R, now: u64) {
        if self.peer.is_none() {
            return;
        }
        let mut segments = Vec::new();
        self.sender.transmit(now, self.room, &mut segments);
        for (seq, bytes) in segments {
            let ack = self.receiver.ack();
            self.emit(radio, &Frame::Data { seq, ack, bytes }, now);
            if !self.receiver.has_gaps() {
                self.ack_due = None;
            }
        }
        let owed = self.ack_due.is_some_and(|due| due <= now);
        if owed || now.saturating_sub(self.sent_ms) >= KEEP_ALIVE_MS {
            let frame = self.acknowledgment();
            self.emit(radio, &frame, now);
            self.ack_due = None;
        }
    }
}

enum Side {
    Host {
        card: Vec<u8>,
        open: bool,
        last_peer: PeerId,
    },
    Guest {
        joined_ms: u64,
        knock_ms: Option<u64>,
        knocks: u32,
        over: bool,
    },
}

pub struct NearbyTransport<R: Radio> {
    radio: R,
    side: Side,
    channels: Vec<Channel>,
    events: Vec<TransportEvent>,
}

impl<R: Radio> NearbyTransport<R> {
    pub fn host(mut radio: R, card: &Card) -> NearbyTransport<R> {
        let card = card.encode();
        radio.execute(RadioCommand::Host { card: card.clone() });
        NearbyTransport::new(
            radio,
            Side::Host {
                card,
                open: true,
                last_peer: HOST,
            },
        )
    }

    pub fn join(mut radio: R, place: &str) -> NearbyTransport<R> {
        radio.execute(RadioCommand::Connect {
            link: GUEST_LINK,
            place: place.to_string(),
        });
        let joined_ms = radio.now_ms();
        NearbyTransport::new(
            radio,
            Side::Guest {
                joined_ms,
                knock_ms: None,
                knocks: 0,
                over: false,
            },
        )
    }

    fn new(radio: R, side: Side) -> NearbyTransport<R> {
        NearbyTransport {
            radio,
            side,
            channels: Vec::new(),
            events: Vec::new(),
        }
    }

    fn position(&self, link: LinkId) -> Option<usize> {
        self.channels
            .iter()
            .position(|channel| channel.link == link)
    }

    fn channel_of(&mut self, peer: PeerId) -> Option<&mut Channel> {
        self.channels
            .iter_mut()
            .find(|channel| channel.peer == Some(peer))
    }

    fn is_over(&self) -> bool {
        matches!(self.side, Side::Guest { over: true, .. })
    }

    fn finish(&mut self) {
        if let Side::Guest { over, .. } = &mut self.side {
            *over = true;
        }
    }

    fn hang_up(&mut self, index: usize) -> Option<PeerId> {
        let now = self.radio.now_ms();
        let mut channel = self.channels.remove(index);
        channel.flush(&mut self.radio, now);
        channel.emit(&mut self.radio, &Frame::Bye, now);
        self.radio
            .execute(RadioCommand::Close { link: channel.link });
        channel.peer
    }

    fn close(&mut self, index: usize) {
        if let Some(peer) = self.hang_up(index) {
            self.events.push(TransportEvent::Disconnected(peer));
            self.finish();
        }
    }

    fn give_up(&mut self, reason: &str) {
        if self.is_over() {
            return;
        }
        self.finish();
        self.events.push(TransportEvent::Failed(reason.to_string()));
        if self.channels.is_empty() {
            self.radio.execute(RadioCommand::Close { link: GUEST_LINK });
        } else {
            self.hang_up(0);
        }
    }

    fn lose(&mut self, link: LinkId) {
        let peer = self
            .position(link)
            .and_then(|index| self.channels.remove(index).peer);
        match peer {
            Some(peer) => {
                self.events.push(TransportEvent::Disconnected(peer));
                self.finish();
            }
            None if matches!(self.side, Side::Guest { .. }) && link == GUEST_LINK => {
                self.finish();
                self.events.push(TransportEvent::Failed(LOST.to_string()));
            }
            None => {}
        }
    }

    fn handle(&mut self, event: RadioEvent, now: u64) {
        if self.is_over() {
            return;
        }
        let guest = matches!(self.side, Side::Guest { .. });
        match event {
            RadioEvent::Opened { link, room } => {
                if guest && link != GUEST_LINK {
                    return;
                }
                if self.position(link).is_some() {
                    self.lose(link);
                }
                if !self.is_over() {
                    self.channels.push(Channel::new(link, room, now));
                }
            }
            RadioEvent::Frame { link, frame } => {
                if let (Some(index), Some(frame)) = (self.position(link), Frame::decode(&frame)) {
                    self.receive(index, frame, now);
                }
            }
            RadioEvent::Full { link } if guest && link == GUEST_LINK => self.give_up(ROOM_FULL),
            RadioEvent::Closed { link } => self.lose(link),
            RadioEvent::Failed(reason) if guest => self.give_up(&reason),
            RadioEvent::Failed(reason) => self.events.push(TransportEvent::Failed(reason)),
            RadioEvent::Full { .. } | RadioEvent::Seen { .. } | RadioEvent::Found { .. } => {}
        }
    }

    fn confirm(&mut self, index: usize) {
        let channel = &mut self.channels[index];
        let Side::Host { last_peer, .. } = &mut self.side else {
            return;
        };
        if channel.peer.is_some() || !channel.greeted {
            return;
        }
        let Some(peer) = last_peer.checked_add(1) else {
            return;
        };
        *last_peer = peer;
        channel.peer = Some(peer);
        self.events.push(TransportEvent::Connected(peer));
    }

    fn receive(&mut self, index: usize, frame: Frame, now: u64) {
        if matches!(
            frame,
            Frame::Data { .. } | Frame::Ack { .. } | Frame::Fast { .. }
        ) {
            self.confirm(index);
        }
        let channel = &mut self.channels[index];
        channel.heard_ms = now;
        match (frame, &mut self.side) {
            (Frame::Knock { version, .. }, Side::Host { .. }) if version != NEARBY_VERSION => {
                channel.emit(&mut self.radio, &Frame::Refuse, now);
            }
            (Frame::Knock { room, .. }, Side::Host { .. }) => {
                if channel.peer.is_none() {
                    let announced = bounded(usize::from(room));
                    channel.room = if channel.greeted {
                        channel.room.min(announced)
                    } else {
                        announced
                    };
                    channel.greeted = true;
                }
                let open = Frame::Open {
                    version: NEARBY_VERSION,
                    room: channel.room as u16,
                };
                channel.emit(&mut self.radio, &open, now);
            }
            (Frame::Open { version, room }, Side::Guest { .. }) if channel.peer.is_none() => {
                if version != NEARBY_VERSION {
                    return self.give_up(WRONG_VERSION);
                }
                channel.room = channel.room.min(bounded(usize::from(room)));
                channel.peer = Some(HOST);
                self.events.push(TransportEvent::Connected(HOST));
                let confirmation = channel.acknowledgment();
                channel.emit(&mut self.radio, &confirmation, now);
            }
            (Frame::Refuse, Side::Guest { .. }) if channel.peer.is_none() => {
                self.give_up(WRONG_VERSION);
            }
            (Frame::Data { seq, ack, bytes }, _) => {
                let Some(peer) = channel.peer else {
                    return;
                };
                channel.sender.acknowledge(ack, 0);
                channel.ack_due.get_or_insert(now + ACK_DELAY_MS);
                let mut messages = Vec::new();
                let outcome = channel.receiver.receive(seq, bytes, &mut messages);
                self.events.extend(
                    messages
                        .into_iter()
                        .map(|message| TransportEvent::Message(peer, message)),
                );
                if outcome.is_err() {
                    self.close(index);
                }
            }
            (Frame::Ack { ack, received }, _) => channel.sender.acknowledge(ack, received),
            (
                Frame::Fast {
                    id,
                    index,
                    count,
                    bytes,
                },
                _,
            ) => {
                if let Some(peer) = channel.peer
                    && let Some(message) = channel.fast_receiver.receive(id, index, count, bytes)
                {
                    self.events.push(TransportEvent::Message(peer, message));
                }
            }
            (Frame::Bye, Side::Guest { .. }) if channel.peer.is_none() => self.give_up(LOST),
            (Frame::Bye, _) => {
                let link = channel.link;
                self.radio.execute(RadioCommand::Close { link });
                self.lose(link);
            }
            _ => {}
        }
    }

    fn tick(&mut self, now: u64) {
        if self.is_over() {
            return;
        }
        let connected = self.channels.iter().any(|channel| channel.peer.is_some());
        if let Side::Guest { joined_ms, .. } = self.side
            && !connected
            && now.saturating_sub(joined_ms) >= CONNECT_PATIENCE_MS
        {
            return self.give_up(TIMED_OUT);
        }
        let guest = matches!(self.side, Side::Guest { .. });
        let mut index = 0;
        while index < self.channels.len() {
            let channel = &mut self.channels[index];
            let waiting = guest && channel.peer.is_none();
            if !waiting && now.saturating_sub(channel.heard_ms) >= SILENCE_MS {
                self.close(index);
                continue;
            }
            if waiting
                && let Side::Guest {
                    knock_ms, knocks, ..
                } = &mut self.side
                && knock_ms.is_none_or(|at| now.saturating_sub(at) >= KNOCK_EVERY_MS)
            {
                *knock_ms = Some(now);
                if *knocks > 0 && knocks.is_multiple_of(KNOCKS_PER_ROOM) {
                    channel.room = smaller(channel.room);
                }
                *knocks += 1;
                let knock = Frame::Knock {
                    version: NEARBY_VERSION,
                    room: channel.room as u16,
                };
                channel.emit(&mut self.radio, &knock, now);
            }
            channel.flush(&mut self.radio, now);
            index += 1;
        }
    }
}

impl<R: Radio> Transport for NearbyTransport<R> {
    fn poll(&mut self, out: &mut Vec<TransportEvent>) {
        let mut incoming = Vec::new();
        self.radio.poll(&mut incoming);
        let now = self.radio.now_ms();
        for event in incoming {
            self.handle(event, now);
        }
        self.tick(now);
        out.append(&mut self.events);
    }

    fn send(&mut self, to: PeerId, payload: &[u8]) {
        let Some(channel) = self.channel_of(to) else {
            return;
        };
        let link = channel.link;
        if !channel.sender.push(payload)
            && let Some(index) = self.position(link)
        {
            self.close(index);
        }
    }

    fn send_fast(&mut self, to: PeerId, payload: &[u8]) {
        let now = self.radio.now_ms();
        let Some(channel) = self
            .channels
            .iter_mut()
            .find(|channel| channel.peer == Some(to))
        else {
            return;
        };
        for piece in channel.fast_sender.split(payload, channel.room) {
            let frame = Frame::Fast {
                id: piece.id,
                index: piece.index,
                count: piece.count,
                bytes: piece.bytes,
            };
            channel.emit(&mut self.radio, &frame, now);
        }
    }

    fn disconnect(&mut self, peer: PeerId) {
        if let Some(link) = self.channel_of(peer).map(|channel| channel.link)
            && let Some(index) = self.position(link)
        {
            self.close(index);
        }
    }

    fn peers(&self) -> Vec<PeerId> {
        let mut peers: Vec<PeerId> = self
            .channels
            .iter()
            .filter_map(|channel| channel.peer)
            .collect();
        peers.sort_unstable();
        peers
    }

    fn set_open(&mut self, wanted: bool) {
        let Side::Host { card, open, .. } = &mut self.side else {
            return;
        };
        if *open == wanted {
            return;
        }
        *open = wanted;
        let command = if wanted {
            RadioCommand::Host { card: card.clone() }
        } else {
            RadioCommand::StopHosting
        };
        self.radio.execute(command);
    }
}

impl<R: Radio> Drop for NearbyTransport<R> {
    fn drop(&mut self) {
        let waiting = !self.is_over() && self.channels.is_empty();
        while !self.channels.is_empty() {
            self.hang_up(0);
        }
        match self.side {
            Side::Host { .. } => self.radio.execute(RadioCommand::StopHosting),
            Side::Guest { .. } if waiting => {
                self.radio.execute(RadioCommand::Close { link: GUEST_LINK })
            }
            Side::Guest { .. } => {}
        }
    }
}

#[cfg(all(test, not(target_os = "emscripten")))]
mod tests {
    use super::*;
    use crate::nearby::{MAX_NEARBY_GUESTS, MemoryRadio, MemoryRadios};
    use crate::splitmix::SplitMix64;

    type Peer = NearbyTransport<MemoryRadio>;

    fn card() -> Card {
        Card {
            version: NEARBY_VERSION,
            name: "Hôte".to_string(),
        }
    }

    struct Table {
        radios: MemoryRadios,
        host: Peer,
        guests: Vec<Peer>,
        seen: Vec<Vec<TransportEvent>>,
        joined: u32,
    }

    impl Table {
        fn new(radios: MemoryRadios) -> Table {
            let host = NearbyTransport::host(radios.radio("hôte"), &card());
            Table {
                radios,
                host,
                guests: Vec::new(),
                seen: vec![Vec::new()],
                joined: 0,
            }
        }

        fn with_guests(count: usize) -> Table {
            let mut table = Table::new(MemoryRadios::new(3));
            for _ in 0..count {
                table.join();
                table.run(200);
            }
            table
        }

        fn join(&mut self) {
            self.joined += 1;
            let radio = self.radios.radio(&format!("invité{}", self.joined));
            self.guests.push(NearbyTransport::join(radio, "hôte"));
            self.seen.push(Vec::new());
        }

        fn step(&mut self) {
            self.radios.advance(16);
            self.host.poll(&mut self.seen[0]);
            for (guest, seen) in self.guests.iter_mut().zip(&mut self.seen[1..]) {
                guest.poll(seen);
            }
        }

        fn run(&mut self, ms: u64) {
            for _ in 0..ms.div_ceil(16) {
                self.step();
            }
        }

        fn messages(&self, peer: usize) -> Vec<&[u8]> {
            self.seen[peer]
                .iter()
                .filter_map(|event| match event {
                    TransportEvent::Message(_, bytes) => Some(bytes.as_slice()),
                    _ => None,
                })
                .collect()
        }

        fn saw(&self, peer: usize, event: TransportEvent) -> bool {
            self.seen[peer].contains(&event)
        }

        fn failed(&self, peer: usize, reason: &str) -> bool {
            self.saw(peer, TransportEvent::Failed(reason.to_string()))
        }
    }

    #[test]
    fn host_and_guests_connect_with_peer_ids_from_one() {
        let table = Table::with_guests(2);
        assert_eq!(
            table.seen[0],
            [TransportEvent::Connected(1), TransportEvent::Connected(2)]
        );
        assert_eq!(table.seen[1], [TransportEvent::Connected(HOST)]);
        assert_eq!(table.seen[2], [TransportEvent::Connected(HOST)]);
        assert_eq!(table.host.peers(), [1, 2]);
        assert_eq!(table.guests[0].peers(), [HOST]);
    }

    fn payloads(seed: u64) -> Vec<Vec<u8>> {
        let mut random = SplitMix64::new(seed);
        (0..200)
            .map(|number| {
                let length = match number {
                    0 => 0,
                    1 => 5000,
                    _ => (random.next_u64() % 5001) as usize,
                };
                (0..length).map(|_| random.next_u64() as u8).collect()
            })
            .collect()
    }

    fn reliable_both_ways(room: usize) {
        let radios = MemoryRadios::new(3);
        radios.set_room(room);
        let mut table = Table::new(radios);
        table.join();
        table.run(1000);
        table.radios.set_loss(20);
        table.radios.set_latency(20, 60);
        table.seen.iter_mut().for_each(Vec::clear);
        let down = payloads(1);
        let up = payloads(2);
        for payload in &down {
            table.host.send(1, payload);
        }
        for payload in &up {
            table.guests[0].send(HOST, payload);
        }
        for _ in 0..200_000 {
            table.step();
            if table.messages(0).len() == up.len() && table.messages(1).len() == down.len() {
                break;
            }
        }
        assert_eq!(table.messages(1), down);
        assert_eq!(table.messages(0), up);
        assert_eq!(table.host.peers(), [1]);
    }

    #[test]
    fn two_hundred_messages_cross_a_lossy_link_in_order_with_tiny_frames() {
        reliable_both_ways(20);
    }

    #[test]
    fn two_hundred_messages_cross_a_lossy_link_in_order_with_large_frames() {
        reliable_both_ways(182);
    }

    fn rooms(table: &Table) -> (usize, usize) {
        (
            table.host.channels[0].room,
            table.guests[0].channels[0].room,
        )
    }

    fn carries_both_ways(table: &mut Table) {
        table.seen.iter_mut().for_each(Vec::clear);
        let down: Vec<u8> = (0..20 * 1024u32).map(|at| at as u8).collect();
        let up: Vec<u8> = down.iter().rev().copied().collect();
        table.host.send(1, &down);
        table.guests[0].send(HOST, &up);
        for _ in 0..20_000 {
            table.step();
            if !table.messages(0).is_empty() && !table.messages(1).is_empty() {
                break;
            }
        }
        assert_eq!(table.messages(1), [&down[..]]);
        assert_eq!(table.messages(0), [&up[..]]);
    }

    fn joins_through_limits(up: usize, down: usize, expected: usize) {
        for cut in [false, true] {
            let radios = MemoryRadios::new(3);
            radios.set_room(512);
            radios.set_limits(up, down, cut);
            let mut table = Table::new(radios);
            table.join();
            table.run(6000);
            assert_eq!(table.seen[0], [TransportEvent::Connected(1)], "{cut}");
            assert_eq!(table.seen[1], [TransportEvent::Connected(HOST)], "{cut}");
            assert_eq!(rooms(&table), (expected, expected), "{cut}");
            carries_both_ways(&mut table);
            table.seen.iter_mut().for_each(Vec::clear);
            table.host.send_fast(1, &[7; 1000]);
            table.guests[0].send_fast(HOST, &[8; 1000]);
            table.run(200);
            assert_eq!(table.messages(1), [&[7; 1000][..]], "{cut}");
            assert_eq!(table.messages(0), [&[8; 1000][..]], "{cut}");
        }
    }

    #[test]
    fn the_whole_announced_size_is_kept_when_it_passes() {
        joins_through_limits(512, 512, 512);
    }

    #[test]
    fn a_short_way_up_shrinks_the_frames() {
        joins_through_limits(182, 512, 182);
    }

    #[test]
    fn a_short_way_down_shrinks_the_frames() {
        joins_through_limits(512, 182, 182);
    }

    #[test]
    fn the_smallest_frames_still_connect() {
        joins_through_limits(20, 20, 20);
    }

    #[test]
    fn the_size_is_found_through_a_lossy_link() {
        for seed in 0..20 {
            for cut in [false, true] {
                let radios = MemoryRadios::new(seed);
                radios.set_room(512);
                radios.set_limits(182, 182, cut);
                radios.set_loss(20);
                let mut table = Table::new(radios);
                table.join();
                table.run(15_000);
                assert_eq!(table.seen[0], [TransportEvent::Connected(1)], "{seed}");
                assert_eq!(table.seen[1], [TransportEvent::Connected(HOST)], "{seed}");
                let (host, guest) = rooms(&table);
                assert!(host <= 182 && guest <= host, "{seed}: {host} {guest}");
                if seed == 0 {
                    carries_both_ways(&mut table);
                }
            }
        }
    }

    fn raw_guest(table: &mut Table) -> MemoryRadio {
        let mut raw = table.radios.radio("brut");
        raw.execute(RadioCommand::Connect {
            link: 1,
            place: "hôte".to_string(),
        });
        table.run(100);
        raw
    }

    fn says(table: &mut Table, raw: &mut MemoryRadio, frame: Frame) -> Vec<Frame> {
        raw.execute(RadioCommand::Send {
            link: 1,
            frame: frame.encode(),
        });
        table.run(100);
        answer_frames(raw)
            .iter()
            .filter_map(|(_, bytes)| Frame::decode(bytes))
            .collect()
    }

    fn knock(room: u16) -> Frame {
        Frame::Knock {
            version: NEARBY_VERSION,
            room,
        }
    }

    fn open(room: u16) -> Frame {
        Frame::Open {
            version: NEARBY_VERSION,
            room,
        }
    }

    const NOTHING_YET: Frame = Frame::Ack {
        ack: 0,
        received: 0,
    };

    #[test]
    fn a_guest_that_never_confirms_is_never_announced_and_fades_away() {
        let mut table = Table::new(MemoryRadios::new(1));
        let mut raw = raw_guest(&mut table);
        assert_eq!(says(&mut table, &mut raw, knock(182)), [open(182)]);
        table.run(9000);
        assert!(table.seen[0].is_empty());
        assert!(table.host.peers().is_empty());
        assert_eq!(table.host.channels.len(), 1);
        table.run(1000);
        assert!(table.host.channels.is_empty());
        assert!(table.seen[0].is_empty());
    }

    #[test]
    fn an_unconfirmed_guest_keeps_the_smallest_size_it_knocked_with() {
        let mut table = Table::new(MemoryRadios::new(1));
        let mut raw = raw_guest(&mut table);
        assert_eq!(says(&mut table, &mut raw, knock(182)), [open(182)]);
        assert_eq!(says(&mut table, &mut raw, knock(100)), [open(100)]);
        assert_eq!(says(&mut table, &mut raw, knock(182)), [open(100)]);
        assert!(table.seen[0].is_empty());
    }

    #[test]
    fn a_late_knock_changes_nothing_but_is_answered() {
        let mut table = Table::new(MemoryRadios::new(1));
        let mut raw = raw_guest(&mut table);
        says(&mut table, &mut raw, knock(182));
        says(&mut table, &mut raw, NOTHING_YET);
        assert_eq!(table.seen[0], [TransportEvent::Connected(1)]);
        assert!(says(&mut table, &mut raw, knock(100)).contains(&open(182)));
        assert_eq!(table.seen[0], [TransportEvent::Connected(1)]);
        assert_eq!(table.host.peers(), [1]);
        assert_eq!(table.host.channels[0].room, 182);
    }

    #[test]
    fn a_first_data_or_fast_frame_confirms_and_is_delivered() {
        let frames = [
            Frame::Data {
                seq: 0,
                ack: 0,
                bytes: vec![1, 0, 0, 0, 9],
            },
            Frame::Fast {
                id: 0,
                index: 0,
                count: 1,
                bytes: vec![9],
            },
        ];
        for frame in frames {
            let mut table = Table::new(MemoryRadios::new(1));
            let mut raw = raw_guest(&mut table);
            says(&mut table, &mut raw, knock(182));
            says(&mut table, &mut raw, frame);
            assert_eq!(
                table.seen[0],
                [
                    TransportEvent::Connected(1),
                    TransportEvent::Message(1, vec![9])
                ]
            );
        }
    }

    #[test]
    fn frames_without_a_knock_confirm_nothing() {
        let mut table = Table::new(MemoryRadios::new(1));
        let mut raw = raw_guest(&mut table);
        says(&mut table, &mut raw, NOTHING_YET);
        assert!(table.seen[0].is_empty());
        assert!(table.host.peers().is_empty());
    }

    #[test]
    fn a_fast_message_of_a_thousand_bytes_arrives_before_the_reliable_one() {
        let mut table = Table::with_guests(1);
        table.seen[1].clear();
        table.host.send(1, b"fiable");
        table.host.send_fast(1, &[7; 1000]);
        table.run(200);
        assert_eq!(table.messages(1), [&[7; 1000][..], b"fiable"]);
    }

    #[test]
    fn a_truncated_fast_message_is_never_delivered() {
        let mut table = Table::with_guests(1);
        table.seen[1].clear();
        table.radios.set_loss(20);
        for _ in 0..100 {
            table.host.send_fast(1, &[7; 1000]);
            table.run(48);
        }
        assert!(!table.messages(1).is_empty());
        assert!(table.messages(1).iter().all(|bytes| *bytes == [7; 1000]));
        assert!(table.messages(1).len() < 100);
    }

    #[test]
    fn a_silent_link_is_closed_after_ten_seconds_on_both_sides() {
        let mut table = Table::with_guests(1);
        table.run(3000);
        table.radios.cut(1);
        table.run(8900);
        assert!(!table.saw(0, TransportEvent::Disconnected(1)));
        assert!(!table.saw(1, TransportEvent::Disconnected(HOST)));
        table.run(1300);
        assert!(table.saw(0, TransportEvent::Disconnected(1)));
        assert!(table.saw(1, TransportEvent::Disconnected(HOST)));
        assert!(table.host.peers().is_empty());
        assert!(table.guests[0].peers().is_empty());
    }

    #[test]
    fn a_disconnection_is_seen_at_once_and_keeps_the_last_message() {
        let mut table = Table::with_guests(1);
        table.host.send(1, b"refus");
        table.host.disconnect(1);
        table.run(100);
        assert_eq!(table.messages(1), [b"refus"]);
        assert!(table.saw(1, TransportEvent::Disconnected(HOST)));
        assert!(table.saw(0, TransportEvent::Disconnected(1)));
    }

    #[test]
    fn dropping_a_guest_or_the_host_is_seen_at_once() {
        let mut table = Table::with_guests(2);
        table.guests.pop();
        table.run(100);
        assert!(table.saw(0, TransportEvent::Disconnected(2)));
        let Table {
            radios,
            host,
            mut guests,
            ..
        } = table;
        drop(host);
        radios.advance(100);
        let mut events = Vec::new();
        guests[0].poll(&mut events);
        assert_eq!(events, [TransportEvent::Disconnected(HOST)]);
    }

    fn answer_frames(radio: &mut MemoryRadio) -> Vec<(LinkId, Vec<u8>)> {
        let mut events = Vec::new();
        radio.poll(&mut events);
        events
            .into_iter()
            .filter_map(|event| match event {
                RadioEvent::Frame { link, frame } => Some((link, frame)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_goodbye_before_the_knock_frees_the_place() {
        let mut table = Table::new(MemoryRadios::new(1));
        let mut raw = table.radios.radio("pressé");
        raw.execute(RadioCommand::Connect {
            link: 1,
            place: "hôte".to_string(),
        });
        table.run(100);
        raw.execute(RadioCommand::Send {
            link: 1,
            frame: Frame::Bye.encode(),
        });
        table.run(100);
        assert!(table.host.channels.is_empty());
        assert!(table.seen[0].is_empty());
    }

    #[test]
    fn a_guest_of_another_version_is_refused() {
        let mut table = Table::new(MemoryRadios::new(1));
        let mut raw = table.radios.radio("ancien");
        raw.execute(RadioCommand::Connect {
            link: 1,
            place: "hôte".to_string(),
        });
        table.run(100);
        let knock = Frame::Knock {
            version: NEARBY_VERSION + 1,
            room: 182,
        };
        raw.execute(RadioCommand::Send {
            link: 1,
            frame: knock.encode(),
        });
        table.run(100);
        assert_eq!(answer_frames(&mut raw), [(1, Frame::Refuse.encode())]);
        assert!(table.seen[0].is_empty());
    }

    #[test]
    fn a_host_of_another_version_is_reported() {
        for reply in [
            Frame::Refuse,
            Frame::Open {
                version: NEARBY_VERSION + 1,
                room: 182,
            },
        ] {
            let radios = MemoryRadios::new(1);
            let mut raw = radios.radio("hôte");
            raw.execute(RadioCommand::Host { card: Vec::new() });
            let mut guest = NearbyTransport::join(radios.radio("invité"), "hôte");
            let mut events = Vec::new();
            for _ in 0..10 {
                radios.advance(16);
                guest.poll(&mut events);
            }
            let (link, _) = answer_frames(&mut raw).remove(0);
            raw.execute(RadioCommand::Send {
                link,
                frame: reply.encode(),
            });
            radios.advance(16);
            guest.poll(&mut events);
            assert_eq!(
                events,
                [TransportEvent::Failed("Version différente".to_string())]
            );
        }
    }

    #[test]
    fn an_unanswered_knock_gives_up_after_twenty_seconds() {
        let radios = MemoryRadios::new(1);
        let mut raw = radios.radio("hôte");
        raw.execute(RadioCommand::Host { card: Vec::new() });
        let mut guest = NearbyTransport::join(radios.radio("invité"), "hôte");
        let mut events = Vec::new();
        let mut knocks = 0;
        for step in 0..1300 {
            radios.advance(16);
            guest.poll(&mut events);
            knocks += answer_frames(&mut raw)
                .iter()
                .filter(|(_, frame)| matches!(Frame::decode(frame), Some(Frame::Knock { .. })))
                .count();
            assert_eq!(events.is_empty(), (step + 1) * 16 < 20_000, "{step}");
        }
        assert_eq!(knocks, 40);
        assert_eq!(
            events,
            [TransportEvent::Failed(
                "délai de connexion dépassé".to_string()
            )]
        );
    }

    #[test]
    fn a_fourth_guest_is_turned_away_until_someone_leaves() {
        let mut table = Table::with_guests(MAX_NEARBY_GUESTS);
        table.join();
        table.run(200);
        assert!(table.failed(4, "Salon plein"));
        assert_eq!(table.host.peers(), [1, 2, 3]);
        table.host.disconnect(2);
        table.run(200);
        table.join();
        table.run(200);
        assert!(table.saw(5, TransportEvent::Connected(HOST)));
        assert_eq!(table.host.peers(), [1, 3, 4]);
    }

    #[test]
    fn a_closed_room_takes_no_one_and_keeps_its_guests() {
        let mut table = Table::with_guests(1);
        table.host.set_open(false);
        table.join();
        table.run(500);
        assert!(!table.saw(2, TransportEvent::Connected(HOST)));
        table.host.send(1, b"encore");
        table.run(200);
        assert_eq!(table.messages(1), [b"encore"]);
        table.host.set_open(true);
        table.join();
        table.run(500);
        assert!(table.saw(3, TransportEvent::Connected(HOST)));
    }

    #[test]
    fn the_same_radios_host_a_second_time() {
        let table = Table::with_guests(1);
        let Table { radios, host, .. } = table;
        drop(host);
        radios.advance(500);
        let mut table = Table::new(radios);
        table.join();
        table.run(200);
        assert!(table.saw(1, TransportEvent::Connected(HOST)));
        assert_eq!(table.host.peers(), [1]);
    }

    #[test]
    fn arbitrary_frames_never_panic() {
        let mut table = Table::with_guests(1);
        let mut raw = table.radios.radio("brut");
        raw.execute(RadioCommand::Connect {
            link: 1,
            place: "hôte".to_string(),
        });
        table.run(100);
        let mut random = SplitMix64::new(9);
        for _ in 0..3000 {
            let length = 1 + (random.next_u64() % 19) as usize;
            let mut frame: Vec<u8> = (0..length).map(|_| random.next_u64() as u8).collect();
            frame[0] %= 8;
            if frame[0] == 5 {
                frame[0] = 2;
            }
            if frame[0] == 0 && frame.len() > 1 {
                frame[1] = NEARBY_VERSION;
            }
            raw.execute(RadioCommand::Send { link: 1, frame });
            table.step();
        }
        table.host.send(1, b"vivant");
        table.run(500);
        assert_eq!(table.messages(1).last(), Some(&&b"vivant"[..]));
    }
}
