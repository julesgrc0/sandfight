#![allow(dead_code)]

use sf_game::{BuildCanvas, Game, GameSettings, TickInput};
use sf_net::{HOST, MemoryNetwork, MemoryTransport, PeerId, Transport, TransportEvent};
use sf_session::stress::{NetScenario, Room};
use sf_session::{
    Beat, ClientSession, Digest, HostPhase, HostSession, Identity, LobbyPlayer, Message,
    PROTOCOL_VERSION, PublicKey, Report, Run, Seal, Vote, decode, encode, extend, table_digest,
};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::rc::Rc;

const NETWORK_SEED: u64 = 11;
const HOST_SEED: u64 = 4242;
const STEP_MS: u64 = 16;
const LATENCY_MS: u32 = 30;
const JITTER_MS: u32 = 20;
const CONNECT_STEPS: u64 = 1200;

pub fn test_identity(number: u8) -> Identity {
    Identity::from_seed([number; 32])
}

pub fn test_key(number: u8) -> PublicKey {
    test_identity(number).public()
}

pub const RAW_SEED: u8 = 200;

type Relayed = Rc<RefCell<BTreeMap<u64, Beat>>>;

pub struct Tapped {
    inner: MemoryTransport,
    relayed: Option<Relayed>,
}

impl Tapped {
    fn record(&self, payload: &[u8]) {
        let Some(relayed) = &self.relayed else {
            return;
        };
        if let Ok(Message::Report(report)) = decode(payload) {
            let beats = report
                .runs
                .iter()
                .flat_map(|run| std::iter::repeat_n(&run.beat, usize::from(run.count)));
            relayed
                .borrow_mut()
                .extend((report.first..).zip(beats.cloned()));
        }
    }
}

impl Transport for Tapped {
    fn poll(&mut self, out: &mut Vec<TransportEvent>) {
        self.inner.poll(out);
    }

    fn send(&mut self, to: PeerId, payload: &[u8]) {
        self.record(payload);
        self.inner.send(to, payload);
    }

    fn send_fast(&mut self, to: PeerId, payload: &[u8]) {
        self.record(payload);
        self.inner.send_fast(to, payload);
    }

    fn disconnect(&mut self, peer: PeerId) {
        self.inner.disconnect(peer);
    }

    fn peers(&self) -> Vec<PeerId> {
        self.inner.peers()
    }
}

pub struct Table {
    pub network: MemoryNetwork,
    pub room: Room<Tapped>,
    relayed: Relayed,
    steps: u64,
    pub now_ms: u64,
}

impl Table {
    pub fn connected(scenario: NetScenario, seed: u64) -> Table {
        let network = MemoryNetwork::new(seed);
        let relayed = Relayed::default();
        let host = Tapped {
            inner: network.host(),
            relayed: Some(relayed.clone()),
        };
        let clients = (0..3)
            .map(|_| Tapped {
                inner: network.join(),
                relayed: None,
            })
            .collect();
        let mut room = Room::new(host, clients, seed);
        room.follow(scenario);
        let mut table = Table {
            network,
            room,
            relayed,
            steps: 0,
            now_ms: 0,
        };
        loop {
            assert!(table.steps < CONNECT_STEPS, "{}: no match", scenario.name);
            table.advance();
            if table.room.connect(table.now_ms) {
                return table;
            }
        }
    }

    pub fn host_played(&self) -> bool {
        let mut writer = 0;
        self.relayed.borrow().values().any(|beat| match beat {
            Beat::Lead(player) => {
                writer = *player;
                false
            }
            Beat::Step(input) => writer == 0 && *input != TickInput::default(),
            Beat::Forfeit(_) => false,
        })
    }

    pub fn advance(&mut self) {
        self.steps += 1;
        let now_ms = self.steps * 1000 / 60;
        self.network.advance((now_ms - self.now_ms) as u32);
        self.now_ms = now_ms;
        if let Some(links) = self.room.links(now_ms) {
            for (client, link) in (1..).zip(links) {
                self.network.set_link(client, link);
            }
        }
    }
}

pub struct RawPeer {
    pub transport: MemoryTransport,
    pub inbox: Vec<Message>,
    pub epoch: u32,
    pub journal: BTreeMap<u64, Beat>,
    start: u64,
    unconfirmed: BTreeSet<u64>,
    identity: Identity,
    index: u8,
    players: Vec<LobbyPlayer>,
    settings: Option<GameSettings>,
    base: Digest,
    pub table: Digest,
}

impl RawPeer {
    pub fn send(&mut self, message: &Message) {
        self.transport.send(HOST, &encode(message));
    }

    pub fn send_bytes(&mut self, bytes: &[u8]) {
        self.transport.send(HOST, bytes);
    }

    pub fn send_fast(&mut self, message: &Message) {
        self.transport.send_fast(HOST, &encode(message));
    }

    pub fn send_fast_bytes(&mut self, bytes: &[u8]) {
        self.transport.send_fast(HOST, bytes);
    }

    pub fn collect(&mut self) {
        let mut events = Vec::new();
        self.transport.poll(&mut events);
        for event in events {
            if let TransportEvent::Message(_, bytes) = event
                && let Ok(message) = decode(&bytes)
            {
                self.follow_journal(&message);
                self.inbox.push(message);
            }
        }
    }

    fn follow_journal(&mut self, message: &Message) {
        match message {
            Message::Welcome { index } => self.index = *index,
            Message::LobbyState { settings, players } => {
                self.settings = Some(settings.clone());
                self.players = players.clone();
            }
            Message::MatchStart { seed, map, .. } => {
                let keys: Vec<PublicKey> = self.players.iter().map(|player| player.key).collect();
                let settings = self.settings.as_ref().expect("lobby");
                self.base = table_digest(settings, *seed, map.as_deref(), &keys);
                self.table = self.base;
            }
            Message::Report(report) if report.epoch == self.epoch => {
                if report.first > self.end() {
                    return;
                }
                let beats = report
                    .runs
                    .iter()
                    .flat_map(|run| std::iter::repeat_n(&run.beat, usize::from(run.count)));
                for (at, beat) in (report.first..).zip(beats) {
                    self.confirm(at, beat);
                }
            }
            Message::Resync {
                epoch, seq, digest, ..
            } => {
                self.base = *digest;
                self.epoch = *epoch;
                self.start = *seq;
                self.journal.clear();
                self.unconfirmed.clear();
            }
            _ => {}
        }
    }

    fn confirm(&mut self, at: u64, beat: &Beat) {
        if self.unconfirmed.remove(&at) && self.journal.get(&at) != Some(beat) {
            self.journal.split_off(&at);
            self.unconfirmed.clear();
        }
        let known = self.journal.entry(at).or_insert_with(|| beat.clone());
        assert_eq!(known, beat, "beat {at}");
    }

    pub fn end(&self) -> u64 {
        self.journal
            .last_key_value()
            .map_or(self.start, |(at, _)| at + 1)
    }

    pub fn acknowledge(&mut self) {
        self.send_report(self.end(), 0, Vec::new());
    }

    pub fn follow(&mut self) {
        self.send_report(self.end(), self.end(), Vec::new());
    }

    pub fn report(&mut self, beats: &[Beat]) {
        let runs = beats
            .iter()
            .map(|beat| Run {
                count: 1,
                beat: beat.clone(),
            })
            .collect();
        self.send_report(self.end(), 0, runs);
    }

    pub fn leads(&self, index: u8) -> bool {
        self.last_lead().is_some_and(|(_, player)| player == index)
    }

    pub fn write(&mut self, beat: Beat) {
        let at = self.end();
        let first = self.last_lead().map_or(self.start, |(at, _)| at + 1);
        self.journal.insert(at, beat);
        self.unconfirmed.insert(at);
        let mut runs: Vec<Run> = Vec::new();
        for beat in self.journal.range(first..).map(|(_, beat)| beat) {
            match runs.last_mut() {
                Some(last) if last.beat == *beat && last.count < u8::MAX => last.count += 1,
                _ => runs.push(Run {
                    count: 1,
                    beat: beat.clone(),
                }),
            }
        }
        self.send_report(first, self.end(), runs);
    }

    fn last_lead(&self) -> Option<(u64, u8)> {
        self.journal.iter().rev().find_map(|(at, beat)| match beat {
            Beat::Lead(player) => Some((*at, *player)),
            _ => None,
        })
    }

    pub fn seals_for(&self, first: u64, runs: &[Run]) -> Vec<Seal> {
        if runs.is_empty() || first < self.start {
            return Vec::new();
        }
        let held = self.journal.range(self.start..first).map(|(_, beat)| beat);
        if held.clone().count() as u64 != first - self.start {
            return Vec::new();
        }
        let sent = runs
            .iter()
            .flat_map(|run| std::iter::repeat_n(&run.beat, usize::from(run.count)));
        let carried: u64 = runs.iter().map(|run| u64::from(run.count)).sum();
        let digest = held
            .chain(sent)
            .fold(self.base, |digest, beat| extend(&digest, beat));
        vec![Seal::sign(
            &self.identity,
            self.index,
            first + carried,
            &digest,
        )]
    }

    fn send_report(&mut self, first: u64, played: u64, runs: Vec<Run>) {
        let seals = self.seals_for(first, &runs);
        let report = Report {
            epoch: self.epoch,
            first,
            played,
            runs,
            votes: Vec::new(),
            seals,
        };
        self.send_fast(&Message::Report(report));
    }

    pub fn vote(&self, at: u64, checksum: u64) -> Vote {
        Vote::sign(&self.identity, &self.table, self.index, at, checksum, None)
    }

    pub fn cast(&mut self, votes: Vec<Vote>) {
        let report = Report {
            epoch: self.epoch,
            first: self.end(),
            played: self.end(),
            runs: Vec::new(),
            votes,
            seals: Vec::new(),
        };
        self.send_fast(&Message::Report(report));
    }
}

#[derive(Default)]
pub struct Checksums {
    seen: HashMap<u64, u64>,
}

impl Checksums {
    pub fn compare(&mut self, rig: &Rig, every: u64) -> u32 {
        let mut compared = 0;
        let games = std::iter::once(rig.host.game())
            .chain(rig.clients.iter().map(ClientSession::game))
            .flatten();
        for game in games.filter(|game| game.tick().is_multiple_of(every)) {
            match self.seen.get(&game.tick()) {
                Some(expected) => {
                    assert_eq!(game.checksum(), *expected, "tick {}", game.tick());
                    compared += 1;
                }
                None => {
                    self.seen.insert(game.tick(), game.checksum());
                }
            }
        }
        compared
    }
}

pub struct Rig {
    pub network: MemoryNetwork,
    pub host: HostSession<MemoryTransport>,
    pub clients: Vec<ClientSession<MemoryTransport>>,
    pub muted: Vec<usize>,
    pub now: u64,
    raws: u8,
}

impl Rig {
    pub fn new(settings: GameSettings) -> Rig {
        Rig::with(MemoryNetwork::new(NETWORK_SEED), settings, HOST_SEED)
    }

    pub fn seeded(settings: GameSettings, seed: u64) -> Rig {
        Rig::with(MemoryNetwork::new(seed), settings, seed)
    }

    fn with(network: MemoryNetwork, settings: GameSettings, seed: u64) -> Rig {
        network.set_latency(LATENCY_MS, JITTER_MS);
        let host = HostSession::new(network.host(), settings, "Hôte", seed);
        Rig {
            network,
            host,
            clients: Vec::new(),
            muted: Vec::new(),
            now: 0,
            raws: 0,
        }
    }

    pub fn add_client(&mut self, name: &str) {
        let client = ClientSession::new(self.network.join(), name);
        self.clients.push(client);
    }

    pub fn tick(&mut self) {
        self.now += STEP_MS;
        self.network.advance(STEP_MS as u32);
        self.host.update(self.now);
        self.host.tick();
        for (index, client) in self.clients.iter_mut().enumerate() {
            if !self.muted.contains(&index) {
                client.update(self.now);
                client.tick();
            }
        }
    }

    pub fn controller(&self) -> Option<usize> {
        if self.host.controls() {
            return Some(0);
        }
        self.clients
            .iter()
            .position(ClientSession::controls)
            .map(|index| index + 1)
    }

    pub fn game_of(&self, peer: usize) -> &Game {
        let game = match peer {
            0 => self.host.game(),
            _ => self.clients[peer - 1].game(),
        };
        game.expect("game")
    }

    pub fn give(&mut self, peer: usize, input: TickInput) {
        match peer {
            0 => self.host.set_local_input(input),
            _ => self.clients[peer - 1].set_local_input(input),
        }
    }

    pub fn tick_n(&mut self, count: u32) {
        for _ in 0..count {
            self.tick();
        }
    }

    pub fn start_match(&mut self, client_count: usize) {
        for index in 0..client_count {
            self.add_client(&format!("Joueur{index}"));
            self.pump(300);
        }
        self.begin_build();
        self.host.submit_zone();
        for client in &mut self.clients {
            client.submit_zone();
        }
        self.pump(1000);
        assert_eq!(*self.host.phase(), HostPhase::Playing);
    }

    pub fn begin_build(&mut self) {
        self.host.start_build(self.now);
        self.pump(200);
    }

    pub fn join_raw(&mut self) -> RawPeer {
        let seed = RAW_SEED + self.raws;
        self.raws += 1;
        let mut raw = RawPeer {
            transport: self.network.join(),
            inbox: Vec::new(),
            epoch: 0,
            journal: BTreeMap::new(),
            start: 0,
            unconfirmed: BTreeSet::new(),
            identity: test_identity(seed),
            index: 0,
            players: Vec::new(),
            settings: None,
            base: [0; 32],
            table: [0; 32],
        };
        self.pump(200);
        raw.send(&Message::Hello {
            version: PROTOCOL_VERSION,
            name: "Brut".to_string(),
            skin: [0; 5],
            key: test_key(seed),
        });
        self.pump(300);
        raw
    }

    pub fn start_match_with_raw(&mut self, clients: usize, settings: &GameSettings) -> RawPeer {
        for index in 0..clients {
            self.add_client(&format!("Joueur{index}"));
            self.pump(300);
        }
        let mut raw = self.join_raw();
        let player_count = clients + 2;
        self.begin_build();
        self.host.submit_zone();
        for client in &mut self.clients {
            client.submit_zone();
        }
        let canvas = BuildCanvas::new(settings, player_count, clients + 1, 5);
        raw.send(&Message::ZoneSubmit(canvas.submit()));
        self.pump(1000);
        assert_eq!(*self.host.phase(), HostPhase::Playing);
        raw.collect();
        raw
    }

    pub fn play_scripted(&mut self, ticks: u32, mut script: impl FnMut(&Rig, u8) -> TickInput) {
        for _ in 0..ticks {
            if let Some(peer) = self.controller() {
                let input = script(self, peer as u8);
                self.give(peer, input);
            }
            self.tick();
        }
    }

    pub fn pump(&mut self, ms: u64) {
        let mut remaining = ms;
        while remaining > 0 {
            let step = remaining.min(STEP_MS);
            remaining -= step;
            self.now += step;
            self.network.advance(step as u32);
            self.host.update(self.now);
            if self.host.frames_behind() > 0 {
                self.host.tick();
            }
            for (index, client) in self.clients.iter_mut().enumerate() {
                if !self.muted.contains(&index) {
                    client.update(self.now);
                    if client.frames_behind() > 0 {
                        client.tick();
                    }
                }
            }
        }
    }
}
