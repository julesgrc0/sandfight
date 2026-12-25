use crate::protocol::{
    BUILD_GRACE_MS, CHECKSUM_INTERVAL, LobbyPlayer, Message, PING_INTERVAL_MS, PROTOCOL_VERSION,
    RejectReason, decode, encode, sanitize_chat, sanitize_name, unique_name,
};
use sf_core::IRect;
use sf_game::mapgen::generate_scene;
use sf_game::{
    BuildCanvas, Buttons, Game, GameEvent, GameSettings, Phase, TerrainMode, TickInput, ZoneData,
    assemble_world,
};
use sf_net::{HOST, PeerId, Transport, TransportEvent, compress};
use sf_profile::{Name, Track};
use std::collections::{BTreeMap, VecDeque};

const REJECT_LINGER_MS: u64 = 1_000;
const HOST_INDEX: u8 = 0;
const DEFAULT_SKIN: [u8; 4] = [0; 4];
const KEPT_CHECKSUMS: usize = 4;
const MAX_PENDING_COMMANDS: usize = 32;
const KEPT_PINGS: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HostPhase {
    Lobby,
    Build { deadline_ms: u64 },
    Playing,
    Over,
}

pub struct HostSession<T: Transport> {
    transport: T,
    settings: GameSettings,
    seed: u64,
    now_ms: u64,
    players: Vec<LobbyPlayer>,
    phase: HostPhase,
    canvas: Option<BuildCanvas>,
    build_ends_ms: u64,
    zones: Vec<ZoneData>,
    game: Option<Game>,
    lingering: Vec<(PeerId, u64)>,
    events: Vec<TransportEvent>,
    local_input: TickInput,
    remote_input: TickInput,
    remote_pressed: Buttons,
    remote_player: Option<u8>,
    checksums: VecDeque<(u64, u64)>,
    desynced: Vec<PeerId>,
    resynced_at: Vec<(PeerId, u64)>,
    announced_round: u32,
    next_ping_ms: u64,
    ping_nonce: u32,
    pings: VecDeque<(u32, u64)>,
    round_trips: BTreeMap<PeerId, u32>,
    departed: Vec<u8>,
    chat: Vec<(u8, String)>,
}

impl<T: Transport> HostSession<T> {
    pub fn new(transport: T, settings: GameSettings, host_name: &str, seed: u64) -> HostSession<T> {
        HostSession {
            transport,
            settings: settings.sanitized(),
            seed,
            now_ms: 0,
            players: vec![LobbyPlayer {
                peer: HOST,
                index: HOST_INDEX,
                name: sanitize_name(host_name),
                skin: DEFAULT_SKIN,
            }],
            phase: HostPhase::Lobby,
            canvas: None,
            build_ends_ms: 0,
            zones: Vec::new(),
            game: None,
            lingering: Vec::new(),
            events: Vec::new(),
            local_input: TickInput::default(),
            remote_input: TickInput::default(),
            remote_pressed: Buttons::empty(),
            remote_player: None,
            checksums: VecDeque::new(),
            desynced: Vec::new(),
            resynced_at: Vec::new(),
            announced_round: 0,
            next_ping_ms: 0,
            ping_nonce: 0,
            pings: VecDeque::new(),
            round_trips: BTreeMap::new(),
            departed: Vec::new(),
            chat: Vec::new(),
        }
    }

    pub fn update(&mut self, now_ms: u64) {
        let _turn = sf_profile::span(Name::NetTurn);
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
        self.release_rejected();
        self.advance_build();
        self.ping_clients();
    }

    pub fn tick(&mut self) {
        if self.phase != HostPhase::Playing {
            return;
        }
        if self.every_client_departed() {
            self.phase = HostPhase::Over;
            return;
        }
        let Some(mut game) = self.game.take() else {
            return;
        };
        let ready_forfeits: Vec<u8> = self
            .departed
            .iter()
            .copied()
            .filter(|&player| {
                game.units()
                    .iter()
                    .any(|unit| unit.alive && unit.player == player)
            })
            .collect();
        for player in ready_forfeits {
            game.forfeit(player);
            self.broadcast(&Message::Forfeit {
                tick: game.tick(),
                player,
            });
        }
        let input = self.take_input(game.active_player());
        game.step(&input);
        let tick = game.tick() - 1;
        self.broadcast(&Message::Frame { tick, input });
        if tick.is_multiple_of(CHECKSUM_INTERVAL) {
            self.checksums.push_back((tick, game.checksum()));
            if self.checksums.len() > KEPT_CHECKSUMS {
                self.checksums.pop_front();
            }
        }
        if game.round() > self.announced_round {
            self.announced_round = game.round();
            self.broadcast(&Message::RoundEnd {
                round: self.announced_round,
            });
        }
        if game.phase() == Phase::MatchOver {
            self.phase = HostPhase::Over;
        }
        self.game = Some(game);
    }

    pub fn set_local_input(&mut self, input: TickInput) {
        self.local_input.buttons = input.buttons;
        self.local_input.commands.extend(input.commands);
        self.local_input.commands.truncate(MAX_PENDING_COMMANDS);
    }

    pub fn leave(&mut self) {
        for player in self.players.clone() {
            if player.peer != HOST {
                self.transport.disconnect(player.peer);
            }
        }
        self.phase = HostPhase::Over;
    }

    pub fn desynced_peers(&self) -> u32 {
        self.desynced.len() as u32
    }

    pub fn round_trip_ms(&self, peer: PeerId) -> Option<u32> {
        self.round_trips.get(&peer).copied()
    }

    pub fn players(&self) -> &[LobbyPlayer] {
        &self.players
    }

    pub fn set_skin(&mut self, skin: [u8; 4]) {
        self.update_skin(HOST, skin);
    }

    fn update_skin(&mut self, peer: PeerId, skin: [u8; 4]) {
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
        self.broadcast_lobby();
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
        let player_count = self.players.len();
        for (index, player) in self.players.iter_mut().enumerate() {
            player.index = index as u8;
        }
        if self.settings.terrain == TerrainMode::Generated {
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
        self.game.as_ref()
    }

    pub fn drain_game_events(&mut self) -> Vec<GameEvent> {
        self.game
            .as_mut()
            .map(Game::drain_events)
            .unwrap_or_default()
    }

    pub fn take_game_render_dirty(&mut self) -> Vec<IRect> {
        self.game
            .as_mut()
            .map(Game::take_render_dirty)
            .unwrap_or_default()
    }

    pub fn settings(&self) -> &GameSettings {
        &self.settings
    }

    fn take_input(&mut self, active: Option<u8>) -> TickInput {
        let remote_pressed = std::mem::take(&mut self.remote_pressed);
        let local_commands = std::mem::take(&mut self.local_input.commands);
        let remote_commands = std::mem::take(&mut self.remote_input.commands);
        match active {
            Some(HOST_INDEX) => {
                self.reset_remote_input();
                TickInput {
                    buttons: self.local_input.buttons,
                    commands: local_commands,
                }
            }
            Some(player) if self.remote_player == Some(player) => TickInput {
                buttons: self.remote_input.buttons | remote_pressed,
                commands: remote_commands,
            },
            _ => {
                self.reset_remote_input();
                TickInput::default()
            }
        }
    }

    fn reset_remote_input(&mut self) {
        self.remote_input = TickInput::default();
        self.remote_pressed = Buttons::empty();
        self.remote_player = None;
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
            log::warn!("départ d'un pair inconnu {peer}");
            return;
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
            log::warn!("message de discussion d'un pair inconnu {peer}");
            return;
        };
        let text = sanitize_chat(text);
        if text.is_empty() {
            return;
        }
        self.chat.push((from, text.clone()));
        let message = Message::Chat { from, text };
        for player in self.players.clone() {
            if player.peer != HOST && player.peer != peer && !self.departed.contains(&player.index)
            {
                self.send(player.peer, &message);
            }
        }
    }

    fn ping_clients(&mut self) {
        let pinging = matches!(self.phase, HostPhase::Build { .. } | HostPhase::Playing);
        if !pinging || self.now_ms < self.next_ping_ms {
            return;
        }
        self.next_ping_ms = self.now_ms + PING_INTERVAL_MS;
        self.ping_nonce = self.ping_nonce.wrapping_add(1);
        if sf_profile::ENABLED {
            self.remember_ping();
        }
        self.broadcast(&Message::Ping {
            nonce: self.ping_nonce,
        });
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

    fn handle_input(&mut self, peer: PeerId, input: TickInput) {
        let Some(player) = self.player_index(peer) else {
            log::warn!("entrée d'un pair inconnu {peer}");
            return;
        };
        let active = self.game.as_ref().and_then(|game| game.active_player());
        if self.phase != HostPhase::Playing || active != Some(player) {
            log::warn!("entrée ignorée de {peer}: ce n'est pas son tour");
            return;
        }
        if self.remote_player != Some(player) {
            self.reset_remote_input();
            self.remote_player = Some(player);
        }
        self.remote_pressed |= input.buttons.difference(self.remote_input.buttons);
        self.remote_input.buttons = input.buttons;
        self.remote_input.commands.extend(input.commands);
        self.remote_input.commands.truncate(MAX_PENDING_COMMANDS);
    }

    fn handle_checksum(&mut self, peer: PeerId, tick: u64, value: u64) {
        if self.phase != HostPhase::Playing || self.player_index(peer).is_none() {
            log::warn!("somme de contrôle inattendue de {peer}");
            return;
        }
        let Some(expected) = self
            .checksums
            .iter()
            .find(|(known, _)| *known == tick)
            .map(|(_, checksum)| *checksum)
        else {
            return;
        };
        let already_repaired = self
            .resynced_at
            .iter()
            .any(|(resynced, at)| *resynced == peer && tick < *at);
        if value == expected || already_repaired {
            return;
        }
        let Some(game) = &self.game else {
            return;
        };
        let at = game.tick();
        let message = Message::Resync {
            tick: at,
            state: compress(&game.save()),
        };
        log::warn!("désynchronisation de {peer} au tick {tick}");
        self.resynced_at.retain(|(resynced, _)| *resynced != peer);
        self.resynced_at.push((peer, at));
        if !self.desynced.contains(&peer) {
            self.desynced.push(peer);
        }
        self.send(peer, &message);
    }

    fn has_zone(&self, index: u8) -> bool {
        self.zones.iter().any(|zone| zone.index == index)
    }

    fn send(&mut self, peer: PeerId, message: &Message) {
        let _send = sf_profile::span(Name::Send);
        let bytes = encode(message);
        sf_profile::counter(Name::Packets, 1);
        sf_profile::counter(Name::Bytes, bytes.len() as u32);
        self.transport.send(peer, &bytes);
    }

    fn broadcast_lobby(&mut self) {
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
        self.lingering.push((peer, self.now_ms + REJECT_LINGER_MS));
    }

    fn handle_event(&mut self, event: TransportEvent) {
        match event {
            TransportEvent::Connected(_) => {}
            TransportEvent::Disconnected(peer) => self.handle_disconnect(peer),
            TransportEvent::Message(peer, bytes) => {
                let decoded = {
                    let _decode = sf_profile::span(Name::Decode);
                    decode(&bytes)
                };
                match decoded {
                    Ok(message) => self.handle_message(peer, message),
                    Err(error) => {
                        log::warn!("message ignoré de {peer}: {error}");
                        if self.player_index(peer).is_none() {
                            self.reject(peer, RejectReason::BadVersion);
                        }
                    }
                }
            }
            TransportEvent::Failed(reason) => log::warn!("transport en échec: {reason}"),
        }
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
            } => self.handle_hello(peer, version, &name, skin),
            Message::SetSkin { skin } => self.update_skin(peer, skin),
            Message::ZoneSubmit(data) => self.handle_zone(peer, data),
            Message::Input { input, .. } => self.handle_input(peer, input),
            Message::Checksum { tick, value } => self.handle_checksum(peer, tick, value),
            Message::Pong { nonce } if sf_profile::ENABLED => self.handle_pong(peer, nonce),
            Message::Pong { .. } => {}
            Message::Chat { text, .. } => self.handle_chat(peer, &text),
            Message::Leave => self.handle_leave(peer),
            other => log::warn!("message inattendu de {peer}: {other:?}"),
        }
    }

    fn handle_hello(&mut self, peer: PeerId, version: u16, name: &str, skin: [u8; 4]) {
        if self.players.iter().any(|player| player.peer == peer) {
            log::warn!("hello en double de {peer}");
            return;
        }
        let refusal = if version != PROTOCOL_VERSION {
            Some(RejectReason::BadVersion)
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
            },
        );
        self.send(peer, &Message::Welcome { index });
        self.broadcast_lobby();
    }

    fn free_index(&self, index: u8) -> bool {
        self.players.iter().all(|player| player.index != index)
    }

    fn handle_zone(&mut self, peer: PeerId, mut data: ZoneData) {
        if !matches!(self.phase, HostPhase::Build { .. }) {
            log::warn!("zone hors construction de {peer}");
            return;
        }
        let Some(index) = self
            .players
            .iter()
            .find(|player| player.peer == peer)
            .map(|player| player.index)
        else {
            log::warn!("zone d'un pair inconnu {peer}");
            return;
        };
        if self.departed.contains(&index) || self.has_zone(index) {
            log::warn!("zone refusée de {peer}");
            return;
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
        let player_count = self.players.len();
        let (world, buried) = match self.settings.terrain {
            TerrainMode::Generated => generate_scene(&self.settings, player_count, self.seed),
            TerrainMode::Drawn => (
                assemble_world(&self.settings, player_count, &self.zones, self.seed),
                Vec::new(),
            ),
        };
        let game = Game::new(self.settings.clone(), player_count, &world, self.seed)
            .with_buried_crates(buried);
        let message = Message::MatchStart {
            map: compress(&world.snapshot()),
            seed: self.seed,
            player_count: player_count as u8,
        };
        self.broadcast(&message);
        self.game = Some(game);
        self.canvas = None;
        self.zones.clear();
        self.phase = HostPhase::Playing;
    }
}
