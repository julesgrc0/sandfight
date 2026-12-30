use crate::chain::{Digest, table_code, table_digest};
use crate::council::{Ledger, Vote};
use crate::delta;
use crate::guard::{Guard, Offence, keep_unread};
use crate::identity::{Identity, NO_IDENTITY, PublicKey, is_a_key};
use crate::journal::{HOST_INDEX, Journal, Merge};
use crate::link::{Link, absence_ms};
use crate::protocol::{
    BUILD_GRACE_MS, LobbyPlayer, Message, PING_INTERVAL_MS, PROTOCOL_VERSION, RejectReason, Report,
    SKIN_BYTES, SkinCode, ZONE_SUBMIT_TAG, decode, outgoing, sanitize_chat, sanitize_name,
    unique_name,
};
use crate::timeline::Timeline;
use sf_core::IRect;
use sf_game::mapgen::{generate_scene, generate_shaped};
use sf_game::{
    BuildCanvas, Game, GameEvent, GameSettings, Skyline, TerrainMode, TickInput, ZoneData,
    assemble_world, zone_rect,
};
use sf_net::{HOST, PeerId, Transport, TransportEvent, compress};
use sf_profile::{Name, Track};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt::Arguments;

const REJECT_LINGER_MS: u64 = 1_000;
const DEFAULT_SKIN: SkinCode = [0; SKIN_BYTES];
const KEPT_CHECKSUMS: usize = 8;
const PATIENCE_TICKS: u64 = 150;
const KEPT_PINGS: usize = 64;
const COUNT_EVERY_MS: u64 = 1_000;
const HELLO_TIMEOUT_MS: u64 = 10_000;
const LOBBY_EVERY_MS: u64 = 100;
const STRANGER_ROOM: usize = 1024;
const PLAYER_ROOM: usize = 4096;
const ZONE_HEADER_ROOM: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HostPhase {
    Lobby,
    Build { deadline_ms: u64 },
    Playing,
    Over,
}

pub struct HostSession<T: Transport> {
    transport: T,
    table: Option<Digest>,
    settings: GameSettings,
    seed: u64,
    now_ms: u64,
    players: Vec<LobbyPlayer>,
    phase: HostPhase,
    canvas: Option<BuildCanvas>,
    build_ends_ms: u64,
    zones: Vec<ZoneData>,
    timeline: Option<Timeline>,
    links: BTreeMap<PeerId, Link>,
    takeovers: u32,
    repairs: u32,
    lingering: Vec<(PeerId, u64)>,
    events: Vec<TransportEvent>,
    checksums: VecDeque<(u64, u64)>,
    identity: Option<Identity>,
    ledger: Ledger,
    desynced: Vec<PeerId>,
    next_ping_ms: u64,
    ping_nonce: u32,
    pings: VecDeque<(u32, u64)>,
    round_trips: BTreeMap<PeerId, u32>,
    traffic: BTreeMap<PeerId, (u32, u32)>,
    next_count_ms: u64,
    departed: Vec<u8>,
    chat: Vec<(u8, String)>,
    failure: Option<String>,
    guards: BTreeMap<PeerId, Guard>,
    awaiting_hello: BTreeMap<PeerId, u64>,
    shunned: BTreeSet<PeerId>,
    lobby_dirty: bool,
    next_lobby_ms: u64,
}

impl<T: Transport> HostSession<T> {
    pub fn new(transport: T, settings: GameSettings, host_name: &str, seed: u64) -> HostSession<T> {
        let identity = Identity::generate().ok();
        let key = identity.as_ref().map(Identity::public).unwrap_or_default();
        HostSession {
            transport,
            table: None,
            settings: settings.sanitized(),
            seed,
            now_ms: 0,
            players: vec![LobbyPlayer {
                peer: HOST,
                index: HOST_INDEX,
                name: sanitize_name(host_name),
                skin: DEFAULT_SKIN,
                key,
            }],
            phase: HostPhase::Lobby,
            canvas: None,
            build_ends_ms: 0,
            zones: Vec::new(),
            timeline: None,
            links: BTreeMap::new(),
            takeovers: 0,
            repairs: 0,
            lingering: Vec::new(),
            events: Vec::new(),
            checksums: VecDeque::new(),
            identity,
            ledger: Ledger::default(),
            desynced: Vec::new(),
            next_ping_ms: 0,
            ping_nonce: 0,
            pings: VecDeque::new(),
            round_trips: BTreeMap::new(),
            traffic: BTreeMap::new(),
            next_count_ms: 0,
            departed: Vec::new(),
            chat: Vec::new(),
            failure: None,
            guards: BTreeMap::new(),
            awaiting_hello: BTreeMap::new(),
            shunned: BTreeSet::new(),
            lobby_dirty: false,
            next_lobby_ms: 0,
        }
    }

    pub fn with_identity(mut self, identity: Identity) -> HostSession<T> {
        if let Some(host) = self.players.iter_mut().find(|player| player.peer == HOST) {
            host.key = identity.public();
        }
        self.identity = Some(identity);
        self
    }

    pub fn table_code(&self) -> Option<String> {
        self.table.as_ref().map(table_code)
    }

    pub fn update(&mut self, now_ms: u64) {
        let _turn = sf_profile::span(Name::NetTurn);
        if self.identity.is_none() {
            self.failure = Some(NO_IDENTITY.to_string());
            return;
        }
        let absence = absence_ms(self.now_ms, now_ms);
        self.links
            .values_mut()
            .for_each(|link| link.excuse(absence));
        if self.now_ms > 0 {
            self.excuse_peers(absence);
        }
        self.now_ms = now_ms;
        let mut events = std::mem::take(&mut self.events);
        events.clear();
        {
            let _receive = sf_profile::span(Name::Receive);
            self.transport.poll(&mut events);
        }
        for event in events.drain(..) {
            self.handle_event(event);
        }
        self.events = events;
        self.drop_mutes();
        self.flush_lobby();
        self.release_rejected();
        self.advance_build();
        self.ping_clients();
        self.pump();
        self.count_traffic();
    }

    pub fn tick(&mut self) {
        if self.phase != HostPhase::Playing {
            return;
        }
        if self.every_client_departed() {
            self.phase = HostPhase::Over;
            return;
        }
        let Some(mut timeline) = self.timeline.take() else {
            return;
        };
        timeline.count_tick();
        if timeline.ready() > 0 {
            timeline.play();
            if timeline.overstays() {
                self.dismiss(timeline.writer());
                self.take_over(&mut timeline);
            }
        } else {
            self.conduct(&mut timeline);
        }
        for (at, checksum) in timeline.take_checks() {
            self.checksums.push_back((at, checksum));
            if let (Some(identity), Some(table)) = (&self.identity, &self.table) {
                let vote = Vote::sign(identity, table, HOST_INDEX, at, checksum, None);
                self.ledger.keep(vote);
            }
        }
        while self.checksums.len() > KEPT_CHECKSUMS {
            self.checksums.pop_front();
        }
        if timeline.is_over() {
            self.links.values_mut().for_each(Link::send_at_once);
            self.phase = HostPhase::Over;
        }
        self.timeline = Some(timeline);
        self.settle_claims();
        self.pump();
    }

    fn conduct(&mut self, timeline: &mut Timeline) {
        let writer = timeline.writer();
        if writer != HOST_INDEX {
            if self.is_reachable(writer) {
                if timeline.idle() < PATIENCE_TICKS && !timeline.overstays() {
                    return;
                }
                self.dismiss(writer);
            }
            self.take_over(timeline);
        }
        let wanted = timeline.wanted_writer();
        if wanted != HOST_INDEX && !timeline.is_worn_out() && self.can_lead(wanted, timeline.end())
        {
            timeline.hand_over(wanted);
            self.links.values_mut().for_each(Link::send_at_once);
        } else {
            timeline.write_step();
        }
    }

    fn take_over(&mut self, timeline: &mut Timeline) {
        self.takeovers += 1;
        timeline.seize();
    }

    fn dismiss(&mut self, index: u8) {
        let now_ms = self.now_ms;
        if let Some(link) = self.link_of(index) {
            link.bench(now_ms);
        }
    }

    fn is_reachable(&mut self, index: u8) -> bool {
        let now_ms = self.now_ms;
        self.link_of(index)
            .is_some_and(|link| link.is_reachable(now_ms))
    }

    fn can_lead(&mut self, index: u8, end: u64) -> bool {
        let now_ms = self.now_ms;
        self.link_of(index)
            .is_some_and(|link| link.can_lead(now_ms, end))
    }

    fn link_of(&mut self, index: u8) -> Option<&mut Link> {
        let player = self.players.iter().find(|player| player.index == index)?;
        self.links.get_mut(&player.peer)
    }

    fn pump(&mut self) {
        let Some(timeline) = &mut self.timeline else {
            return;
        };
        let end = timeline.end();
        let needed = self.links.values().map(|link| link.needs_from(end)).min();
        timeline.forget_before(needed.unwrap_or(end));
        let shown = self.links.values().map(Link::played).min();
        timeline.forget_seals(shown.unwrap_or(end));
        let mut due = Vec::new();
        for (peer, link) in &mut self.links {
            if link.agreed() < timeline.base() || !link.is_due(self.now_ms, end) {
                continue;
            }
            link.mark_sent(self.now_ms, end);
            let (seals, votes) = if link.is_quiet(self.now_ms) {
                (Vec::new(), Vec::new())
            } else {
                let reader = self.players.iter().find(|player| player.peer == *peer);
                let votes =
                    reader.map_or_else(Vec::new, |reader| self.ledger.due(*peer, reader.index));
                (timeline.seals_after(link.played()), votes)
            };
            let mut report = timeline.report(link, votes, seals.len(), self.now_ms);
            report.seals = seals;
            due.push((*peer, report));
        }
        for (peer, report) in due {
            self.send_fast(peer, &Message::Report(report));
        }
    }

    fn handle_report(&mut self, peer: PeerId, report: &Report) {
        let Some(index) = self.player_index(peer) else {
            return;
        };
        let (Some(_), Some(link)) = (&self.timeline, self.links.get_mut(&peer)) else {
            return;
        };
        link.hear(self.now_ms);
        if report.epoch != link.epoch() {
            return;
        }
        let vote = report.votes.first().copied();
        if let Some(vote) = vote
            && (vote.player != index || !self.ledger.holds(&vote))
        {
            let (Some(table), Some(host)) = (&self.table, self.players.first()) else {
                return;
            };
            let signed = self
                .players
                .iter()
                .find(|player| player.peer == peer)
                .is_some_and(|voter| vote.player == index && vote.holds(&voter.key, table));
            if !signed {
                self.warn(peer, format_args!("vote mal signé de {peer}"));
                return self.offend(peer, Offence::Forged);
            }
            if vote.echo.is_none_or(|echo| echo.holds(&host.key, table)) {
                self.ledger.keep(vote);
            }
        }
        let (Some(timeline), Some(link)) = (&mut self.timeline, self.links.get_mut(&peer)) else {
            return;
        };
        let known = timeline.end();
        link.agree(report.first.min(known));
        link.follow(report.played, known);
        if link.agreed() < timeline.base() {
            return self.repair(peer);
        }
        match timeline.merge_from(index, report.first, &report.runs, report.seals.first()) {
            Some(Merge::Agreed(upto)) => link.agree(upto),
            Some(Merge::Conflict(_)) => return self.repair(peer),
            Some(Merge::Gap) => return,
            None => {
                self.warn(
                    peer,
                    format_args!("battements sans sceau valable de {peer}"),
                );
                return self.offend(peer, Offence::Forged);
            }
        }
        if !report.runs.is_empty() {
            link.answer_soon();
        }
        if let Some(vote) = vote
            && link.agreed() >= vote.at
            && self.ledger.holds(&vote)
        {
            link.claim(vote.at, vote.checksum);
        }
        if timeline.end() > known {
            for (other, link) in &mut self.links {
                if *other != peer {
                    link.send_at_once();
                }
            }
        }
    }

    fn settle_claims(&mut self) {
        let Some(played) = self.timeline.as_ref().map(Timeline::played) else {
            return;
        };
        let oldest = self.checksums.front().map(|(at, _)| *at);
        let mut astray = Vec::new();
        for (peer, link) in &mut self.links {
            let Some((claimed, checksum)) = link.due_claim(played) else {
                continue;
            };
            let wrong = match self.checksums.iter().find(|(at, _)| *at == claimed) {
                Some((_, own)) => *own != checksum,
                None => oldest.is_some_and(|oldest| claimed > oldest),
            };
            if wrong && link.may_repair_a_vote(self.now_ms) {
                log::warn!("désynchronisation de {peer} à la position {claimed}");
                astray.push(*peer);
            }
        }
        for peer in astray {
            if !self.desynced.contains(&peer) {
                self.desynced.push(peer);
            }
            self.repair(peer);
        }
    }

    fn repair(&mut self, peer: PeerId) {
        let Some(index) = self.player_index(peer) else {
            return;
        };
        let (Some(timeline), Some(link)) = (&mut self.timeline, self.links.get_mut(&peer)) else {
            return;
        };
        if !link.may_restore(self.now_ms) {
            return;
        }
        if timeline.writer() == index {
            timeline.seize();
        }
        let Some(digest) = timeline.digest() else {
            return;
        };
        link.restore(timeline.played(), self.now_ms);
        self.repairs += 1;
        let game = timeline.game();
        let seed = game.world().seed();
        let origin = if self.desynced.contains(&peer) {
            Cow::default()
        } else {
            game.map_from(seed)
        };
        let message = Message::Resync {
            epoch: link.epoch(),
            seq: timeline.played(),
            writer: timeline.conductor(),
            seed,
            state: compress(&delta::describe(&game.save(), &origin)),
            digest,
        };
        self.send(peer, &message);
    }

    pub fn takeovers(&self) -> u32 {
        self.takeovers
    }

    pub fn repairs(&self) -> u32 {
        self.repairs
    }

    pub fn controls(&self) -> bool {
        self.timeline.as_ref().is_some_and(Timeline::controls)
    }

    pub fn frames_behind(&self) -> u32 {
        self.timeline
            .as_ref()
            .map_or(0, |timeline| timeline.ready() as u32)
    }

    pub fn waiting_for(&self) -> Option<u8> {
        self.timeline.as_ref().and_then(Timeline::waiting_for)
    }

    pub fn set_local_input(&mut self, input: TickInput) {
        if let Some(timeline) = &mut self.timeline {
            timeline.set_input(input);
        }
    }

    pub fn leave(&mut self) {
        for player in self.players.clone() {
            if player.peer != HOST {
                self.transport.disconnect(player.peer);
            }
        }
        self.transport.set_open(false);
        self.phase = HostPhase::Over;
    }

    pub fn journal_end(&self) -> u64 {
        self.timeline.as_ref().map_or(0, Timeline::end)
    }

    pub fn desynced_peers(&self) -> u32 {
        self.desynced.len() as u32
    }

    pub fn round_trip_ms(&self, peer: PeerId) -> Option<u32> {
        self.round_trips.get(&peer).copied()
    }

    pub fn failure(&self) -> Option<&str> {
        self.failure.as_deref()
    }

    pub fn players(&self) -> &[LobbyPlayer] {
        &self.players
    }

    pub fn set_skin(&mut self, skin: SkinCode) {
        self.update_skin(HOST, skin);
    }

    fn update_skin(&mut self, peer: PeerId, skin: SkinCode) {
        if self.phase != HostPhase::Lobby {
            return;
        }
        let Some(player) = self.players.iter_mut().find(|player| player.peer == peer) else {
            return;
        };
        if player.skin == skin {
            return;
        }
        player.skin = skin;
        self.lobby_dirty = true;
    }

    pub fn set_settings(&mut self, settings: GameSettings) {
        if self.phase != HostPhase::Lobby {
            return;
        }
        self.settings = settings.sanitized();
        self.broadcast_lobby();
    }

    pub fn set_seed(&mut self, seed: u64) {
        if self.phase != HostPhase::Lobby {
            return;
        }
        self.seed = seed;
    }

    pub fn start_build(&mut self, now_ms: u64) {
        if self.phase != HostPhase::Lobby || self.players.len() < 2 {
            return;
        }
        self.transport.set_open(false);
        let player_count = self.players.len();
        for (index, player) in self.players.iter_mut().enumerate() {
            player.index = index as u8;
        }
        self.broadcast_lobby();
        if !self.settings.terrain.is_handmade() {
            self.zones.clear();
            self.departed.clear();
            self.now_ms = now_ms;
            self.begin_match();
            return;
        }
        let seconds = self.settings.build_seconds;
        for player in self.players.clone() {
            if player.peer == HOST {
                continue;
            }
            let message = Message::StartBuild {
                settings: self.settings.clone(),
                player_count: player_count as u8,
                index: player.index,
                seconds,
                seed: self.seed,
            };
            self.send(player.peer, &message);
        }
        self.canvas = Some(BuildCanvas::new(
            &self.settings,
            player_count,
            usize::from(HOST_INDEX),
            self.seed,
        ));
        self.zones.clear();
        self.departed.clear();
        self.now_ms = now_ms;
        self.build_ends_ms = now_ms + u64::from(seconds) * 1000;
        self.phase = HostPhase::Build {
            deadline_ms: self.build_ends_ms + BUILD_GRACE_MS,
        };
    }

    pub fn canvas_mut(&mut self) -> Option<&mut BuildCanvas> {
        self.canvas.as_mut()
    }

    pub fn submit_zone(&mut self) {
        if !matches!(self.phase, HostPhase::Build { .. }) || self.has_zone(HOST_INDEX) {
            return;
        }
        if let Some(canvas) = &self.canvas {
            self.zones.push(canvas.submit());
        }
    }

    pub fn phase(&self) -> &HostPhase {
        &self.phase
    }

    pub fn game(&self) -> Option<&Game> {
        self.timeline.as_ref().map(Timeline::game)
    }

    pub fn drain_game_events(&mut self) -> Vec<GameEvent> {
        self.timeline
            .as_mut()
            .map(|timeline| timeline.game_mut().drain_events())
            .unwrap_or_default()
    }

    pub fn take_game_render_dirty(&mut self) -> Vec<IRect> {
        self.timeline
            .as_mut()
            .map(|timeline| timeline.game_mut().take_render_dirty())
            .unwrap_or_default()
    }

    pub fn settings(&self) -> &GameSettings {
        &self.settings
    }

    fn player_index(&self, peer: PeerId) -> Option<u8> {
        self.players
            .iter()
            .find(|player| player.peer == peer)
            .map(|player| player.index)
    }

    fn broadcast(&mut self, message: &Message) {
        for player in self.players.clone() {
            if player.peer != HOST && !self.departed.contains(&player.index) {
                self.send(player.peer, message);
            }
        }
    }

    fn every_client_departed(&self) -> bool {
        self.players
            .iter()
            .filter(|player| player.peer != HOST)
            .all(|player| self.departed.contains(&player.index))
    }

    fn handle_leave(&mut self, peer: PeerId) {
        if self.player_index(peer).is_none() {
            self.warn(peer, format_args!("départ d'un pair inconnu {peer}"));
            return self.offend(peer, Offence::Unexpected);
        }
        self.handle_disconnect(peer);
        self.transport.disconnect(peer);
    }

    pub fn send_chat(&mut self, text: &str) {
        let text = sanitize_chat(text);
        if text.is_empty() {
            return;
        }
        self.broadcast(&Message::Chat {
            from: HOST_INDEX,
            text,
        });
    }

    pub fn drain_chat(&mut self) -> Vec<(u8, String)> {
        std::mem::take(&mut self.chat)
    }

    fn handle_chat(&mut self, peer: PeerId, text: &str) {
        let Some(from) = self.player_index(peer) else {
            self.warn(peer, format_args!("discussion d'un pair inconnu {peer}"));
            return self.offend(peer, Offence::Unexpected);
        };
        let text = sanitize_chat(text);
        let now_ms = self.now_ms;
        if text.is_empty() || !self.guard(peer).may_chat(now_ms) {
            return;
        }
        keep_unread(&mut self.chat, from, text.clone());
        let message = Message::Chat { from, text };
        for player in self.players.clone() {
            if player.peer != HOST && player.peer != peer && !self.departed.contains(&player.index)
            {
                self.send(player.peer, &message);
            }
        }
    }

    fn ping_clients(&mut self) {
        let pinging = match self.phase {
            HostPhase::Build { .. } => true,
            HostPhase::Playing => sf_profile::ENABLED,
            HostPhase::Lobby | HostPhase::Over => false,
        };
        if !pinging || self.now_ms < self.next_ping_ms {
            return;
        }
        self.next_ping_ms = self.now_ms + PING_INTERVAL_MS;
        self.ping_nonce = self.ping_nonce.wrapping_add(1);
        if sf_profile::ENABLED {
            self.remember_ping();
        }
        let ping = Message::Ping {
            nonce: self.ping_nonce,
        };
        if self.phase != HostPhase::Playing {
            return self.broadcast(&ping);
        }
        for peer in self.links.keys().copied().collect::<Vec<_>>() {
            self.send_fast(peer, &ping);
        }
    }

    fn remember_ping(&mut self) {
        if self.pings.len() == KEPT_PINGS {
            self.pings.pop_front();
        }
        self.pings.push_back((self.ping_nonce, self.now_ms));
    }

    fn handle_pong(&mut self, peer: PeerId, nonce: u32) {
        let Some(&(_, sent_ms)) = self.pings.iter().find(|(known, _)| *known == nonce) else {
            return;
        };
        let round_trip = self.now_ms.saturating_sub(sent_ms) as u32;
        self.round_trips.insert(peer, round_trip);
        sf_profile::counter_on(Track::peer(peer as u8), Name::RoundTrip, round_trip);
    }

    fn count_sent(&mut self, peer: PeerId, bytes: usize) {
        if sf_profile::ENABLED {
            let (packets, total) = self.traffic.entry(peer).or_default();
            *packets += 1;
            *total += bytes as u32;
        }
    }

    fn count_traffic(&mut self) {
        if !sf_profile::ENABLED
            || self.phase != HostPhase::Playing
            || self.now_ms < self.next_count_ms
        {
            return;
        }
        self.next_count_ms = self.now_ms + COUNT_EVERY_MS;
        let Some(end) = self.timeline.as_ref().map(Timeline::end) else {
            return;
        };
        for (&peer, link) in &self.links {
            let track = Track::peer(peer as u8);
            let (packets, bytes) = self.traffic.remove(&peer).unwrap_or_default();
            sf_profile::counter_on(track, Name::Packets, packets);
            sf_profile::counter_on(track, Name::Bytes, bytes);
            let behind = end.saturating_sub(link.played());
            sf_profile::counter_on(
                track,
                Name::Behind,
                u32::try_from(behind).unwrap_or(u32::MAX),
            );
        }
        self.traffic.clear();
    }

    fn has_zone(&self, index: u8) -> bool {
        self.zones.iter().any(|zone| zone.index == index)
    }

    fn send(&mut self, peer: PeerId, message: &Message) {
        let _send = sf_profile::span(Name::Send);
        let bytes = outgoing(message);
        self.count_sent(peer, bytes.len());
        self.transport.send(peer, &bytes);
    }

    fn send_fast(&mut self, peer: PeerId, message: &Message) {
        let _send = sf_profile::span(Name::Send);
        let bytes = outgoing(message);
        self.count_sent(peer, bytes.len());
        self.transport.send_fast(peer, &bytes);
    }

    fn flush_lobby(&mut self) {
        if self.lobby_dirty && self.phase == HostPhase::Lobby && self.now_ms >= self.next_lobby_ms {
            self.broadcast_lobby();
        }
    }

    fn broadcast_lobby(&mut self) {
        self.lobby_dirty = false;
        self.next_lobby_ms = self.now_ms + LOBBY_EVERY_MS;
        let message = Message::LobbyState {
            settings: self.settings.clone(),
            players: self.players.clone(),
        };
        for player in self.players.clone() {
            if player.peer != HOST {
                self.send(player.peer, &message);
            }
        }
    }

    fn reject(&mut self, peer: PeerId, reason: RejectReason) {
        self.send(peer, &Message::Reject(reason));
        self.shunned.insert(peer);
        self.awaiting_hello.remove(&peer);
        self.lingering.push((peer, self.now_ms + REJECT_LINGER_MS));
    }

    fn handle_event(&mut self, event: TransportEvent) {
        match event {
            TransportEvent::Connected(peer) if self.player_index(peer).is_none() => {
                self.awaiting_hello
                    .insert(peer, self.now_ms + HELLO_TIMEOUT_MS);
            }
            TransportEvent::Connected(_) => {}
            TransportEvent::Disconnected(peer) => {
                self.guards.remove(&peer);
                self.awaiting_hello.remove(&peer);
                self.shunned.remove(&peer);
                self.handle_disconnect(peer);
            }
            TransportEvent::Message(peer, bytes) => self.receive(peer, &bytes),
            TransportEvent::Failed(reason) => {
                log::warn!("transport en échec: {reason}");
                self.failure = Some(reason);
            }
        }
    }

    fn receive(&mut self, peer: PeerId, bytes: &[u8]) {
        if self.shunned.contains(&peer) {
            return;
        }
        let now_ms = self.now_ms;
        if !self.guard(peer).admits(bytes.len(), now_ms) {
            return self.offend(peer, Offence::Flood);
        }
        if bytes.len() > self.room_for(peer) {
            if !self.is_late_zone(peer, bytes) {
                self.offend(peer, Offence::Malformed);
            }
            return;
        }
        let decoded = {
            let _decode = sf_profile::span(Name::Decode);
            decode(bytes)
        };
        match decoded {
            Ok(message) => self.handle_message(peer, message),
            Err(error) => {
                self.warn(peer, format_args!("message ignoré de {peer}: {error}"));
                if self.player_index(peer).is_none() {
                    self.reject(peer, RejectReason::BadVersion);
                } else {
                    self.offend(peer, Offence::Malformed);
                }
            }
        }
    }

    fn guard(&mut self, peer: PeerId) -> &mut Guard {
        let now_ms = self.now_ms;
        self.guards
            .entry(peer)
            .or_insert_with(|| Guard::new(now_ms))
    }

    fn warn(&mut self, peer: PeerId, warning: Arguments) {
        let now_ms = self.now_ms;
        if self.guard(peer).may_warn(now_ms) {
            log::warn!("{warning}");
        }
    }

    fn offend(&mut self, peer: PeerId, offence: Offence) {
        let now_ms = self.now_ms;
        if !self.guard(peer).blame(offence, now_ms) {
            return;
        }
        log::warn!("pair {peer} exclu pour abus");
        self.guards.remove(&peer);
        self.awaiting_hello.remove(&peer);
        self.shunned.insert(peer);
        if self.player_index(peer).is_some() {
            self.handle_leave(peer);
        } else {
            self.transport.disconnect(peer);
        }
    }

    fn excuse_peers(&mut self, absence_ms: u64) {
        self.guards
            .values_mut()
            .for_each(|guard| guard.excuse(absence_ms));
        self.awaiting_hello
            .values_mut()
            .for_each(|deadline| *deadline += absence_ms);
    }

    fn drop_mutes(&mut self) {
        let now_ms = self.now_ms;
        let mutes: Vec<PeerId> = self
            .awaiting_hello
            .iter()
            .filter(|(_, deadline)| **deadline <= now_ms)
            .map(|(peer, _)| *peer)
            .collect();
        for peer in mutes {
            self.awaiting_hello.remove(&peer);
            self.shunned.insert(peer);
            self.transport.disconnect(peer);
        }
    }

    fn zone_room(&self, index: u8) -> usize {
        let (width, height) = self.settings.map_size.dimensions();
        let zone = zone_rect(width, height, self.players.len(), usize::from(index));
        1 + 2 * zone.area() as usize
    }

    fn room_for(&self, peer: PeerId) -> usize {
        match self.player_index(peer) {
            None => STRANGER_ROOM,
            Some(index) if matches!(self.phase, HostPhase::Build { .. }) => {
                PLAYER_ROOM.max(self.zone_room(index) + ZONE_HEADER_ROOM)
            }
            Some(_) => PLAYER_ROOM,
        }
    }

    fn is_late_zone(&self, peer: PeerId, bytes: &[u8]) -> bool {
        bytes.first() == Some(&ZONE_SUBMIT_TAG)
            && matches!(self.phase, HostPhase::Playing | HostPhase::Over)
            && self.settings.terrain.is_handmade()
            && self
                .player_index(peer)
                .is_some_and(|index| bytes.len() <= self.zone_room(index) + ZONE_HEADER_ROOM)
    }

    fn handle_disconnect(&mut self, peer: PeerId) {
        let Some(index) = self.player_index(peer) else {
            return;
        };
        match self.phase {
            HostPhase::Lobby => {
                self.players.retain(|player| player.peer != peer);
                self.broadcast_lobby();
            }
            HostPhase::Build { .. } if !self.departed.contains(&index) => {
                self.departed.push(index);
                self.zones.retain(|zone| zone.index != index);
            }
            HostPhase::Playing if !self.departed.contains(&index) => {
                self.departed.push(index);
                self.links.remove(&peer);
                self.ledger.forget(index);
                if let Some(timeline) = &mut self.timeline {
                    timeline.mark_departed(index);
                }
                self.broadcast(&Message::Departed { player: index });
            }
            _ => {}
        }
    }

    fn handle_message(&mut self, peer: PeerId, message: Message) {
        match message {
            Message::Hello {
                version,
                name,
                skin,
                key,
            } => self.handle_hello(peer, version, &name, skin, key),
            Message::SetSkin { skin } => self.update_skin(peer, skin),
            Message::ZoneSubmit(data) => self.handle_zone(peer, data),
            Message::Report(report) => self.handle_report(peer, &report),
            Message::Pong { nonce } if sf_profile::ENABLED => self.handle_pong(peer, nonce),
            Message::Pong { .. } => {}
            Message::Chat { text, .. } => self.handle_chat(peer, &text),
            Message::Leave => self.handle_leave(peer),
            other => {
                self.warn(peer, format_args!("message inattendu de {peer}: {other:?}"));
                self.offend(peer, Offence::Unexpected);
            }
        }
    }

    fn handle_hello(
        &mut self,
        peer: PeerId,
        version: u16,
        name: &str,
        skin: SkinCode,
        key: PublicKey,
    ) {
        if self.players.iter().any(|player| player.peer == peer) {
            self.warn(peer, format_args!("hello en double de {peer}"));
            return self.offend(peer, Offence::Unexpected);
        }
        let usurped = !is_a_key(&key) || self.players.iter().any(|player| player.key == key);
        let refusal = if version != PROTOCOL_VERSION {
            Some(RejectReason::BadVersion)
        } else if usurped {
            Some(RejectReason::BadKey)
        } else if self.phase != HostPhase::Lobby {
            Some(RejectReason::AlreadyStarted)
        } else if self.players.len() >= usize::from(self.settings.max_players) {
            Some(RejectReason::Full)
        } else {
            None
        };
        if let Some(reason) = refusal {
            self.reject(peer, reason);
            return;
        }
        let Some(index) = (0..=u8::MAX).find(|&index| self.free_index(index)) else {
            return;
        };
        let position = self
            .players
            .iter()
            .position(|player| player.index > index)
            .unwrap_or(self.players.len());
        let name = {
            let taken: Vec<&str> = self
                .players
                .iter()
                .map(|player| player.name.as_str())
                .collect();
            unique_name(&sanitize_name(name), &taken)
        };
        self.players.insert(
            position,
            LobbyPlayer {
                peer,
                index,
                name,
                skin,
                key,
            },
        );
        self.awaiting_hello.remove(&peer);
        self.send(peer, &Message::Welcome { index });
        self.broadcast_lobby();
    }

    fn free_index(&self, index: u8) -> bool {
        self.players.iter().all(|player| player.index != index)
    }

    fn handle_zone(&mut self, peer: PeerId, mut data: ZoneData) {
        match self.phase {
            HostPhase::Build { .. } => {}
            HostPhase::Lobby => return self.offend(peer, Offence::Unexpected),
            HostPhase::Playing | HostPhase::Over => return,
        }
        let Some(index) = self.player_index(peer) else {
            self.warn(peer, format_args!("zone d'un pair inconnu {peer}"));
            return self.offend(peer, Offence::Unexpected);
        };
        if self.departed.contains(&index) {
            return;
        }
        if self.has_zone(index) || data.encoded.len() > self.zone_room(index) {
            self.warn(peer, format_args!("zone refusée de {peer}"));
            return self.offend(peer, Offence::Unexpected);
        }
        data.index = index;
        self.zones.push(data);
    }

    fn release_rejected(&mut self) {
        let now = self.now_ms;
        let due: Vec<PeerId> = self
            .lingering
            .iter()
            .filter(|(_, at)| *at <= now)
            .map(|(peer, _)| *peer)
            .collect();
        self.lingering.retain(|(_, at)| *at > now);
        for peer in due {
            self.transport.disconnect(peer);
        }
    }

    fn advance_build(&mut self) {
        let HostPhase::Build { deadline_ms } = self.phase else {
            return;
        };
        if self.now_ms >= self.build_ends_ms {
            self.submit_zone();
        }
        let complete = self
            .players
            .iter()
            .all(|player| self.departed.contains(&player.index) || self.has_zone(player.index));
        if complete || self.now_ms >= deadline_ms {
            self.begin_match();
        }
    }

    fn begin_match(&mut self) {
        self.traffic.clear();
        self.next_count_ms = self.now_ms + COUNT_EVERY_MS;
        let player_count = self.players.len();
        let (world, buried, map) = match self.settings.terrain {
            TerrainMode::Generated => {
                let (world, buried) = generate_scene(&self.settings, player_count, self.seed);
                (world, buried, None)
            }
            TerrainMode::Drawn => {
                let world = assemble_world(&self.settings, player_count, &self.zones, self.seed);
                let map = compress(&world.encode_materials(world.bounds()));
                (world, Vec::new(), Some(map))
            }
            TerrainMode::Shaped => {
                let skyline = Skyline::of_zones(&self.settings, player_count, &self.zones);
                let (world, buried) =
                    generate_shaped(&self.settings, player_count, &skyline, self.seed);
                (world, buried, Some(compress(&skyline.encode())))
            }
        };
        let game = Game::new(self.settings.clone(), player_count, &world, self.seed)
            .with_buried_crates(buried);
        let keys: Vec<PublicKey> = self.players.iter().map(|player| player.key).collect();
        let table = table_digest(&self.settings, self.seed, map.as_deref(), &keys);
        self.table = Some(table);
        for player in self.players.clone() {
            if player.peer == HOST || self.departed.contains(&player.index) {
                continue;
            }
            let message = Message::MatchStart {
                index: player.index,
                player_count: player_count as u8,
                seed: self.seed,
                map: map.clone(),
            };
            self.send(player.peer, &message);
            self.links.insert(player.peer, Link::new(0, 0, self.now_ms));
        }
        self.timeline = Some(Timeline::new(
            game,
            HOST_INDEX,
            Journal::new(0, HOST_INDEX, table),
            self.departed.clone(),
            keys,
        ));
        self.canvas = None;
        self.zones.clear();
        self.phase = HostPhase::Playing;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sf_net::MemoryNetwork;

    #[test]
    fn a_host_without_identity_fails_and_answers_nobody() {
        let network = MemoryNetwork::new(1);
        let mut host = HostSession::new(network.host(), GameSettings::default(), "Zoé", 3);
        host.identity = None;
        let mut guest = network.join();
        for step in 1..20 {
            network.advance(16);
            host.update(step * 16);
        }
        assert_eq!(host.failure(), Some(NO_IDENTITY));
        let mut events = Vec::new();
        guest.poll(&mut events);
        assert!(
            !events
                .iter()
                .any(|event| matches!(event, TransportEvent::Message(..)))
        );
    }
}
