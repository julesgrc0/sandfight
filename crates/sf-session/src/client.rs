use crate::chain::{Digest, table_code, table_digest};
use crate::council::{Council, Echo, Verdict, Vote};
use crate::delta;
use crate::guard::{Guard, Offence, keep_unread};
use crate::identity::{Identity, NO_IDENTITY, PublicKey};
use crate::journal::{HOST_INDEX, Journal, Merge};
use crate::link::{Link, absence_ms};
use crate::protocol::{
    HOST_SILENCE_MS, LobbyPlayer, Message, PROTOCOL_VERSION, RejectReason, Report, SKIN_BYTES,
    SkinCode, decode, outgoing, sanitize_chat, sanitize_name,
};
use crate::timeline::Timeline;
use sf_core::IRect;
use sf_game::mapgen::{generate_scene, generate_shaped};
use sf_game::{
    BuildCanvas, Buttons, Command, Game, GameEvent, GameSettings, Skyline, TerrainMode, TickInput,
};
use sf_net::{HOST, PeerId, Transport, TransportEvent, decompress, decompress_within};
use sf_profile::Name;
use sf_sim::World;
use std::collections::VecDeque;
use std::fmt::Arguments;

const LEAD_LIMIT: u64 = 120;
const MAX_PLAYERS: u8 = 8;
const MIN_MATCH_PLAYERS: u8 = 2;
const HIGHEST_POSITION: u64 = u64::MAX / 2;
const DOUBT_TICKS: u32 = 300;
const HOST_TALKS_WITHIN_MS: u64 = 1_500;
const VOTES_TAKEN: usize = 2;

fn map_limit(width: i32, height: i32) -> usize {
    1 + 2 * width as usize * height as usize
}

fn drawn_world(settings: &GameSettings, map: &[u8], seed: u64) -> Option<World> {
    let (width, height) = settings.grid_size();
    let mut world = World::new(width, height, seed);
    let materials = decompress_within(map, map_limit(width, height)).ok()?;
    world.decode_materials(world.bounds(), &materials).ok()?;
    world.wake_all();
    Some(world)
}

fn drawn_skyline(settings: &GameSettings, map: &[u8]) -> Option<Skyline> {
    let columns = settings.map_size.dimensions().0 as usize;
    let bytes = decompress_within(map, 2 * columns).ok()?;
    Skyline::decode(settings, &bytes)
}

fn makes_a_lobby(players: &[LobbyPlayer]) -> bool {
    let mut taken = 0u8;
    (1..=usize::from(MAX_PLAYERS)).contains(&players.len())
        && players.iter().all(|player| {
            let fresh = player.index < MAX_PLAYERS && taken & (1 << player.index) == 0;
            if fresh {
                taken |= 1 << player.index;
            }
            fresh && sanitize_name(&player.name) == player.name
        })
}

fn same_table(loaded: &Game, current: &Game) -> bool {
    loaded.settings() == current.settings()
        && loaded.player_count() == current.player_count()
        && loaded.world().bounds() == current.world().bounds()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Distrust {
    Forged,
    Unproven,
    TwoFaced,
    Outvoted,
    Disputed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClientPhase {
    Connecting,
    Lobby,
    Build,
    Playing,
    Rejected(RejectReason),
    Failed(String),
    Distrusted(Distrust),
    Over,
}

pub struct ClientSession<T: Transport> {
    transport: T,
    name: String,
    skin: SkinCode,
    now_ms: u64,
    last_host_ms: u64,
    phase: ClientPhase,
    index: Option<u8>,
    players: Vec<LobbyPlayer>,
    settings: Option<GameSettings>,
    canvas: Option<BuildCanvas>,
    submitted: bool,
    build_ends_ms: u64,
    timeline: Option<Timeline>,
    link: Link,
    astray: bool,
    unconfirmed: VecDeque<(u64, u64)>,
    ballot: Option<Vote>,
    host_vote: Option<Echo>,
    council: Council,
    host_played: u64,
    departed: Vec<u8>,
    events: Vec<TransportEvent>,
    chat: Vec<(u8, String)>,
    resynced: bool,
    guard: Guard,
    identity: Option<Identity>,
    table: Option<Digest>,
    reported_ms: u64,
    proven_seen: u64,
    doubt: u32,
}

impl<T: Transport> ClientSession<T> {
    pub fn new(transport: T, name: &str) -> ClientSession<T> {
        ClientSession {
            transport,
            name: sanitize_name(name),
            skin: [0; SKIN_BYTES],
            now_ms: 0,
            last_host_ms: 0,
            phase: ClientPhase::Connecting,
            index: None,
            players: Vec::new(),
            settings: None,
            canvas: None,
            submitted: false,
            build_ends_ms: 0,
            timeline: None,
            link: Link::new(0, 0, 0),
            astray: false,
            unconfirmed: VecDeque::new(),
            ballot: None,
            host_vote: None,
            council: Council::new(0, 0),
            host_played: 0,
            departed: Vec::new(),
            events: Vec::new(),
            chat: Vec::new(),
            resynced: false,
            guard: Guard::over_the_host(0),
            identity: Identity::generate().ok(),
            table: None,
            reported_ms: 0,
            proven_seen: 0,
            doubt: 0,
        }
    }

    pub fn with_identity(mut self, identity: Identity) -> ClientSession<T> {
        self.identity = Some(identity);
        self
    }

    pub fn table_code(&self) -> Option<String> {
        self.table.as_ref().map(table_code)
    }

    pub fn update(&mut self, now_ms: u64) {
        let _turn = sf_profile::span(Name::NetTurn);
        if self.identity.is_none() {
            self.phase = ClientPhase::Failed(NO_IDENTITY.to_string());
            return;
        }
        let absence = absence_ms(self.now_ms, now_ms);
        self.last_host_ms += absence;
        if self.now_ms > 0 {
            self.guard.excuse(absence);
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
        self.check_host_silence();
        if self.phase == ClientPhase::Build && self.now_ms >= self.build_ends_ms {
            self.submit_zone();
        }
        self.pump();
    }

    fn check_host_silence(&mut self) {
        let watching = matches!(self.phase, ClientPhase::Build | ClientPhase::Playing);
        if watching && self.now_ms.saturating_sub(self.last_host_ms) >= HOST_SILENCE_MS {
            log::warn!("hôte silencieux");
            self.transport.disconnect(HOST);
            self.phase = ClientPhase::Over;
        }
    }

    pub fn set_local_input(&mut self, input: TickInput) {
        if let Some(timeline) = &mut self.timeline {
            timeline.set_input(input);
        }
    }

    pub fn tick(&mut self) {
        if self.phase != ClientPhase::Playing {
            return;
        }
        let Some(timeline) = &mut self.timeline else {
            return;
        };
        timeline.count_tick();
        if self.astray {
            return;
        }
        let proven = timeline.proven();
        if !timeline.is_unproven() || timeline.ready() > 0 || proven > self.proven_seen {
            self.doubt = 0;
        } else if self.now_ms.saturating_sub(self.reported_ms) < HOST_TALKS_WITHIN_MS {
            self.doubt += 1;
        }
        self.proven_seen = proven;
        if self.doubt >= DOUBT_TICKS {
            return self.distrust(Distrust::Unproven);
        }
        if timeline.ready() > 0 {
            timeline.play();
        } else if timeline.leads() && timeline.end() < self.link.agreed() + LEAD_LIMIT {
            let wanted = timeline.wanted_writer();
            if Some(wanted) == self.index {
                timeline.write_step();
            } else {
                timeline.hand_over(wanted);
                self.link.send_at_once();
            }
        }
        self.unconfirmed.extend(timeline.take_checks());
        if timeline.is_over() && self.link.agreed() == timeline.end() {
            self.phase = ClientPhase::Over;
        }
        self.confirm_checks();
        self.judge();
        self.pump();
    }

    fn confirm_checks(&mut self) {
        let (Some(index), Some(table), Some(identity)) = (self.index, &self.table, &self.identity)
        else {
            return;
        };
        while let Some(&(at, checksum)) = self.unconfirmed.front()
            && at <= self.link.agreed()
        {
            self.unconfirmed.pop_front();
            self.council.own(at, checksum);
            let echo = self.host_vote;
            self.ballot = Some(Vote::sign(identity, table, index, at, checksum, echo));
        }
    }

    fn judge(&mut self) {
        if matches!(self.phase, ClientPhase::Distrusted(_)) {
            return;
        }
        if let Verdict::Condemned(why) = self.council.verdict() {
            self.distrust(why);
        }
    }

    fn hear_votes(&mut self, votes: &[Vote]) {
        let (Some(timeline), Some(table)) = (&self.timeline, &self.table) else {
            return;
        };
        let keys = timeline.keys();
        let Some(host) = keys.first() else {
            return;
        };
        let mut forged = false;
        for vote in votes.iter().take(VOTES_TAKEN) {
            let Some(key) = keys.get(usize::from(vote.player)) else {
                continue;
            };
            if Some(vote.player) == self.index {
                continue;
            }
            if !vote.holds(key, table) {
                forged = true;
                break;
            }
            let of_the_host = vote.player == HOST_INDEX;
            let echoed = vote
                .echo
                .is_none_or(|echo| !of_the_host && echo.holds(host, table));
            if !echoed {
                continue;
            }
            self.council.record(vote);
            if of_the_host && self.host_vote.is_none_or(|held| held.at < vote.at) {
                self.host_vote = Some(vote.as_echo());
            }
        }
        if forged {
            self.distrust(Distrust::Forged);
        }
    }

    fn pump(&mut self) {
        if matches!(self.phase, ClientPhase::Distrusted(_)) {
            return;
        }
        let Some(timeline) = &mut self.timeline else {
            return;
        };
        let end = timeline.end();
        if !self.link.is_due(self.now_ms, end) {
            return;
        }
        self.link.mark_sent(self.now_ms, end);
        timeline.forget_before(self.link.agreed().min(self.host_played));
        let votes = if self.link.is_quiet(self.now_ms) {
            Vec::new()
        } else {
            self.ballot.take().into_iter().collect()
        };
        let mut report = timeline.report(&self.link, votes, 1, self.now_ms);
        if let Some(identity) = &self.identity {
            report.seals.extend(timeline.own_seal(identity, &report));
        }
        self.send_fast(&Message::Report(report));
    }

    fn handle_report(&mut self, report: &Report) {
        self.hear_votes(&report.votes);
        self.judge();
        if matches!(self.phase, ClientPhase::Distrusted(_)) {
            return;
        }
        if report.epoch != self.link.epoch() || self.astray {
            return;
        }
        let Some(timeline) = &mut self.timeline else {
            return;
        };
        self.host_played = self.host_played.max(report.played);
        if !report.runs.is_empty() || !report.seals.is_empty() {
            self.reported_ms = self.now_ms;
        }
        match timeline.merge(report.first, &report.runs) {
            Merge::Agreed(upto) => {
                self.link.agree(upto);
                if !report.runs.is_empty() {
                    self.link.answer_soon();
                }
            }
            Merge::Conflict(at) => {
                self.link.agree(at);
                self.astray = true;
                return;
            }
            Merge::Gap => {}
        }
        if !timeline.admit(&report.seals, self.link.agreed()) {
            return self.distrust(Distrust::Forged);
        }
        self.confirm_checks();
        self.judge();
    }

    fn distrust(&mut self, why: Distrust) {
        log::warn!("hôte non fiable: {why:?}");
        self.transport.disconnect(HOST);
        self.phase = ClientPhase::Distrusted(why);
    }

    pub fn controls(&self) -> bool {
        self.phase == ClientPhase::Playing && self.timeline.as_ref().is_some_and(Timeline::controls)
    }

    pub fn frames_behind(&self) -> u32 {
        self.timeline
            .as_ref()
            .map_or(0, |timeline| timeline.ready() as u32)
    }

    pub fn journal_end(&self) -> u64 {
        self.timeline.as_ref().map_or(0, Timeline::end)
    }

    pub fn waiting_for(&self) -> Option<u8> {
        self.timeline.as_ref().and_then(Timeline::waiting_for)
    }

    pub fn set_skin(&mut self, skin: SkinCode) {
        if self.skin == skin {
            return;
        }
        self.skin = skin;
        if self.index.is_some() && self.phase == ClientPhase::Lobby {
            self.send(&Message::SetSkin { skin });
        }
    }

    pub fn send_chat(&mut self, text: &str) {
        let text = sanitize_chat(text);
        if text.is_empty() {
            return;
        }
        let from = self.index.unwrap_or_default();
        self.send(&Message::Chat { from, text });
    }

    pub fn take_resynced(&mut self) -> bool {
        std::mem::take(&mut self.resynced)
    }

    pub fn drain_chat(&mut self) -> Vec<(u8, String)> {
        std::mem::take(&mut self.chat)
    }

    pub fn leave(&mut self) {
        self.send(&Message::Leave);
        self.transport.disconnect(HOST);
        self.phase = ClientPhase::Over;
    }

    #[doc(hidden)]
    pub fn corrupt_for_test(&mut self) {
        if let Some(timeline) = &mut self.timeline {
            timeline.game_mut().step(&TickInput {
                buttons: Buttons::all(),
                commands: vec![Command::SkipTurn],
            });
        }
    }

    fn load_resync(
        &mut self,
        epoch: u32,
        seq: u64,
        writer: u8,
        seed: u64,
        state: &[u8],
        digest: Digest,
    ) {
        let (Some(current), Some(index)) = (&self.timeline, self.index) else {
            return self.fail("resynchronisation hors partie");
        };
        if usize::from(writer) >= current.game().player_count()
            || !(current.base()..=HIGHEST_POSITION).contains(&seq)
        {
            return self.fail("resynchronisation hors limites");
        }
        let loaded = decompress(state)
            .ok()
            .and_then(|delta| delta::rebuild(&delta, &current.game().map_from(seed)))
            .and_then(|state| Game::load(&state).ok());
        let Some(game) = loaded else {
            return self.fail("resynchronisation illisible");
        };
        if !same_table(&game, current.game()) {
            return self.fail("resynchronisation incompatible");
        }
        let departed = self.departed.clone();
        let keys = current.keys().to_vec();
        let journal = Journal::new(seq, writer, digest);
        self.timeline = Some(Timeline::new(game, index, journal, departed, keys));
        self.doubt = 0;
        self.proven_seen = seq;
        self.link = Link::new(epoch, seq, self.now_ms);
        self.unconfirmed.clear();
        self.ballot = None;
        self.council.forget_own(seq);
        self.host_played = seq;
        self.astray = false;
        self.resynced = true;
    }

    pub fn phase(&self) -> &ClientPhase {
        &self.phase
    }

    pub fn index(&self) -> Option<u8> {
        self.index
    }

    pub fn players(&self) -> &[LobbyPlayer] {
        &self.players
    }

    pub fn settings(&self) -> Option<&GameSettings> {
        self.settings.as_ref()
    }

    pub fn canvas_mut(&mut self) -> Option<&mut BuildCanvas> {
        self.canvas.as_mut()
    }

    pub fn submit_zone(&mut self) {
        if self.submitted || self.phase != ClientPhase::Build {
            return;
        }
        let Some(canvas) = &self.canvas else {
            return;
        };
        let message = Message::ZoneSubmit(canvas.submit());
        self.submitted = true;
        self.send(&message);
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

    fn send(&mut self, message: &Message) {
        let _send = sf_profile::span(Name::Send);
        self.transport.send(HOST, &outgoing(message));
    }

    fn send_fast(&mut self, message: &Message) {
        let _send = sf_profile::span(Name::Send);
        self.transport.send_fast(HOST, &outgoing(message));
    }

    fn handle_event(&mut self, event: TransportEvent) {
        match event {
            TransportEvent::Connected(HOST) => {
                let Some(key) = self.identity.as_ref().map(Identity::public) else {
                    return;
                };
                let hello = Message::Hello {
                    version: PROTOCOL_VERSION,
                    name: self.name.clone(),
                    skin: self.skin,
                    key,
                };
                self.send(&hello);
            }
            TransportEvent::Disconnected(HOST) => {
                if !matches!(
                    self.phase,
                    ClientPhase::Rejected(_) | ClientPhase::Failed(_) | ClientPhase::Distrusted(_)
                ) {
                    self.phase = ClientPhase::Over;
                }
            }
            TransportEvent::Connected(_) | TransportEvent::Disconnected(_) => {}
            TransportEvent::Message(peer, bytes) => self.receive(peer, &bytes),
            TransportEvent::Failed(reason) => {
                log::warn!("transport en échec: {reason}");
                if !matches!(
                    self.phase,
                    ClientPhase::Rejected(_) | ClientPhase::Distrusted(_) | ClientPhase::Over
                ) {
                    self.phase = ClientPhase::Failed(reason);
                }
            }
        }
    }

    fn receive(&mut self, peer: PeerId, bytes: &[u8]) {
        if peer != HOST {
            return self.warn(format_args!(
                "message d'un pair qui n'est pas l'hôte: {peer}"
            ));
        }
        if !self.guard.admits(bytes.len(), self.now_ms) {
            return self.offend(Offence::Flood);
        }
        let decoded = {
            let _decode = sf_profile::span(Name::Decode);
            decode(bytes)
        };
        match decoded {
            Ok(message) => self.handle_message(message),
            Err(error) => {
                self.warn(format_args!("message ignoré de {peer}: {error}"));
                self.offend(Offence::Malformed);
            }
        }
    }

    fn warn(&mut self, warning: Arguments) {
        if self.guard.may_warn(self.now_ms) {
            log::warn!("{warning}");
        }
    }

    fn offend(&mut self, offence: Offence) {
        if self.guard.blame(offence, self.now_ms) {
            self.transport.disconnect(HOST);
            self.fail("hôte exclu pour abus");
        }
    }

    fn handle_message(&mut self, message: Message) {
        self.last_host_ms = self.now_ms;
        self.link.hear(self.now_ms);
        match (&self.phase, message) {
            (ClientPhase::Connecting, Message::Welcome { index }) => {
                self.index = Some(index);
                self.phase = ClientPhase::Lobby;
            }
            (ClientPhase::Connecting, Message::Reject(reason)) => {
                self.phase = ClientPhase::Rejected(reason);
            }
            (ClientPhase::Lobby, Message::LobbyState { settings, players }) => {
                if settings != settings.sanitized() {
                    self.fail("réglages hors limites");
                } else if makes_a_lobby(&players) {
                    self.settings = Some(settings);
                    self.players = players;
                } else {
                    self.warn(format_args!("salon incohérent ignoré"));
                    self.offend(Offence::Unexpected);
                }
            }
            (
                ClientPhase::Lobby,
                Message::StartBuild {
                    settings,
                    player_count,
                    index,
                    seconds,
                    seed,
                },
            ) => self.start_build(settings, player_count, index, seconds, seed),
            (
                ClientPhase::Build | ClientPhase::Lobby,
                Message::MatchStart {
                    index,
                    player_count,
                    seed,
                    map,
                },
            ) => self.start_match(index, player_count, seed, map.as_deref()),
            (ClientPhase::Playing | ClientPhase::Over, Message::Report(report)) => {
                self.handle_report(&report);
            }
            (ClientPhase::Lobby | ClientPhase::Build, Message::Report(_)) => {}
            (
                ClientPhase::Playing,
                Message::Resync {
                    epoch,
                    seq,
                    writer,
                    seed,
                    state,
                    digest,
                },
            ) => self.load_resync(epoch, seq, writer, seed, &state, digest),
            (ClientPhase::Build, Message::Ping { nonce }) => self.send(&Message::Pong { nonce }),
            (ClientPhase::Playing, Message::Ping { nonce }) => {
                self.send_fast(&Message::Pong { nonce });
            }
            (ClientPhase::Playing, Message::Departed { player }) => self.mark_departed(player),
            (_, Message::Chat { from, text }) => self.hear_chat(from, &text),
            (
                _,
                other @ (Message::Hello { .. }
                | Message::Welcome { .. }
                | Message::Reject(_)
                | Message::ZoneSubmit(_)
                | Message::Pong { .. }
                | Message::Leave
                | Message::SetSkin { .. }),
            ) => {
                self.warn(format_args!("message inattendu de l'hôte: {other:?}"));
                self.offend(Offence::Unexpected);
            }
            (_, other) => self.warn(format_args!("message tardif de l'hôte: {other:?}")),
        }
    }

    fn is_another_player(&self, index: u8) -> bool {
        self.index != Some(index) && self.players.iter().any(|player| player.index == index)
    }

    fn mark_departed(&mut self, player: u8) {
        if !self.is_another_player(player) || self.departed.contains(&player) {
            return self.offend(Offence::Unexpected);
        }
        self.departed.push(player);
        self.council.leave(player);
        if let Some(timeline) = &mut self.timeline {
            timeline.mark_departed(player);
        }
    }

    fn hear_chat(&mut self, from: u8, text: &str) {
        let text = sanitize_chat(text);
        if self.is_another_player(from) && !text.is_empty() && self.guard.may_chat(self.now_ms) {
            keep_unread(&mut self.chat, from, text);
        }
    }

    fn seated_keys(&self, index: u8, player_count: u8) -> Option<Vec<PublicKey>> {
        let keys = (0..player_count)
            .map(|seat| {
                self.players
                    .iter()
                    .find(|player| player.index == seat)
                    .map(|player| player.key)
            })
            .collect::<Option<Vec<PublicKey>>>()?;
        let distinct = keys
            .iter()
            .enumerate()
            .all(|(seat, key)| !keys[..seat].contains(key));
        let public = self.identity.as_ref().map(Identity::public);
        let mine = keys.get(usize::from(index)) == public.as_ref();
        (self.players.len() == keys.len() && distinct && mine).then_some(keys)
    }

    fn start_build(
        &mut self,
        settings: GameSettings,
        player_count: u8,
        index: u8,
        seconds: u32,
        seed: u64,
    ) {
        if settings != settings.sanitized()
            || seconds != settings.build_seconds
            || !(MIN_MATCH_PLAYERS..=settings.max_players).contains(&player_count)
            || index >= player_count
        {
            return self.fail("construction hors limites");
        }
        if self.seated_keys(index, player_count).is_none() {
            return self.fail("clés de la table incohérentes");
        }
        self.canvas = Some(BuildCanvas::new(
            &settings,
            usize::from(player_count),
            usize::from(index),
            seed,
        ));
        self.settings = Some(settings);
        self.index = Some(index);
        self.submitted = false;
        self.build_ends_ms = self.now_ms + u64::from(seconds) * 1000;
        self.last_host_ms = self.now_ms;
        self.phase = ClientPhase::Build;
    }

    fn start_match(&mut self, index: u8, player_count: u8, seed: u64, map: Option<&[u8]>) {
        let Some(settings) = self.settings.clone() else {
            return self.fail("réglages manquants au début du match");
        };
        if index >= player_count
            || !(MIN_MATCH_PLAYERS..=settings.max_players).contains(&player_count)
        {
            return self.fail("numéro de joueur invalide");
        }
        let Some(keys) = self.seated_keys(index, player_count) else {
            return self.fail("clés de la table incohérentes");
        };
        let map = map.filter(|_| settings.terrain.is_handmade());
        let table = table_digest(&settings, seed, map, &keys);
        let players = usize::from(player_count);
        let scene = match settings.terrain {
            TerrainMode::Generated => Some(generate_scene(&settings, players, seed)),
            TerrainMode::Drawn => map
                .and_then(|map| drawn_world(&settings, map, seed))
                .map(|world| (world, Vec::new())),
            TerrainMode::Shaped => map
                .and_then(|map| drawn_skyline(&settings, map))
                .map(|skyline| generate_shaped(&settings, players, &skyline, seed)),
        };
        let Some((world, buried)) = scene else {
            return self.fail("carte illisible");
        };
        let game = Game::new(settings, players, &world, seed).with_buried_crates(buried);
        self.index = Some(index);
        let journal = Journal::new(0, HOST_INDEX, table);
        self.table = Some(table);
        self.council = Council::new(index, player_count);
        self.timeline = Some(Timeline::new(game, index, journal, Vec::new(), keys));
        self.link = Link::new(0, 0, self.now_ms);
        self.canvas = None;
        self.last_host_ms = self.now_ms;
        self.phase = ClientPhase::Playing;
    }

    fn fail(&mut self, reason: &str) {
        log::warn!("{reason}");
        self.phase = ClientPhase::Over;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sf_net::{MemoryNetwork, MemoryTransport};

    fn second_player() -> ClientSession<MemoryTransport> {
        let network = MemoryNetwork::new(1);
        let _host = network.host();
        let mut client = ClientSession::new(network.join(), "Zoé");
        client.index = Some(1);
        client.players = (0..3)
            .map(|index| LobbyPlayer {
                peer: u16::from(index),
                index,
                name: "Zoé".to_string(),
                skin: [0; SKIN_BYTES],
                key: [index; 32],
            })
            .collect();
        client.phase = ClientPhase::Playing;
        client
    }

    #[test]
    fn a_client_without_identity_fails_plainly() {
        let network = MemoryNetwork::new(1);
        let mut host = network.host();
        let mut client = ClientSession::new(network.join(), "Zoé");
        client.identity = None;
        for step in 1..20 {
            network.advance(16);
            client.update(step * 16);
        }
        assert_eq!(
            *client.phase(),
            ClientPhase::Failed(NO_IDENTITY.to_string())
        );
        let mut events = Vec::new();
        host.poll(&mut events);
        assert!(
            !events
                .iter()
                .any(|event| matches!(event, TransportEvent::Message(..)))
        );
    }

    #[test]
    fn only_another_known_player_departs_and_only_once() {
        let mut client = second_player();
        for player in [1, 9, 2, 2, 0, 2] {
            client.handle_message(Message::Departed { player });
        }
        assert_eq!(client.departed, [2, 0]);
    }
}
