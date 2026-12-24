use crate::protocol::{CHECKSUM_INTERVAL, HOST_SILENCE_MS, MAX_CATCH_UP_TICKS};
use crate::protocol::{
    LobbyPlayer, Message, PROTOCOL_VERSION, RejectReason, decode, encode, sanitize_chat,
    sanitize_name,
};
use sf_core::IRect;
use sf_game::mapgen::generate_scene;
use sf_game::{
    BuildCanvas, Buttons, Command, Game, GameEvent, GameSettings, Phase, TerrainMode, TickInput,
};
use sf_net::{HOST, PeerId, Transport, TransportEvent, decompress};
use sf_profile::{Name, Track};
use sf_sim::World;
use std::collections::BTreeMap;

const MAX_QUEUED_FRAMES: usize = 7_200;
const MAX_QUEUED_FORFEITS: usize = 64;
const STALL_NS: u64 = 50_000_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClientPhase {
    Connecting,
    Lobby,
    Build,
    Playing,
    Rejected(RejectReason),
    Failed(String),
    Over,
}

pub struct ClientSession<T: Transport> {
    transport: T,
    name: String,
    skin: [u8; 4],
    now_ms: u64,
    last_host_ms: u64,
    phase: ClientPhase,
    index: Option<u8>,
    players: Vec<LobbyPlayer>,
    settings: Option<GameSettings>,
    canvas: Option<BuildCanvas>,
    submitted: bool,
    build_ends_ms: u64,
    game: Option<Game>,
    events: Vec<TransportEvent>,
    frames: BTreeMap<u64, TickInput>,
    forfeits: BTreeMap<u64, Vec<u8>>,
    chat: Vec<(u8, String)>,
    resynced: bool,
    stalled_since: Option<u64>,
}

impl<T: Transport> ClientSession<T> {
    pub fn new(transport: T, name: &str) -> ClientSession<T> {
        ClientSession {
            transport,
            name: sanitize_name(name),
            skin: [0; 4],
            now_ms: 0,
            last_host_ms: 0,
            phase: ClientPhase::Connecting,
            index: None,
            players: Vec::new(),
            settings: None,
            canvas: None,
            submitted: false,
            build_ends_ms: 0,
            game: None,
            events: Vec::new(),
            frames: BTreeMap::new(),
            forfeits: BTreeMap::new(),
            chat: Vec::new(),
            resynced: false,
            stalled_since: None,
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
        self.check_host_silence();
        if self.phase == ClientPhase::Build && self.now_ms >= self.build_ends_ms {
            self.submit_zone();
        }
        self.apply_frames();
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
        let Some(game) = &self.game else {
            return;
        };
        if self.phase != ClientPhase::Playing || game.active_player() != self.index {
            return;
        }
        let tick = game.tick().saturating_sub(1);
        self.send(&Message::Input { tick, input });
    }

    pub fn set_skin(&mut self, skin: [u8; 4]) {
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

    pub fn frames_behind(&self) -> u32 {
        self.frames.len() as u32
    }

    #[doc(hidden)]
    pub fn corrupt_for_test(&mut self) {
        if let Some(game) = &mut self.game {
            game.step(&TickInput {
                buttons: Buttons::all(),
                commands: vec![Command::SkipTurn],
            });
        }
    }

    fn apply_frames(&mut self) {
        if self.phase != ClientPhase::Playing {
            return;
        }
        let Some(mut game) = self.game.take() else {
            return;
        };
        self.frames = self.frames.split_off(&game.tick());
        self.forfeits = self.forfeits.split_off(&game.tick());
        let catching_up = (!self.frames.is_empty()).then(|| sf_profile::span(Name::CatchUp));
        let mut applied = 0;
        while applied < MAX_CATCH_UP_TICKS {
            let tick = game.tick();
            let Some(input) = self.frames.remove(&tick) else {
                break;
            };
            for player in self.forfeits.remove(&tick).unwrap_or_default() {
                game.forfeit(player);
            }
            game.step(&input);
            applied += 1;
            if tick.is_multiple_of(CHECKSUM_INTERVAL) {
                self.send(&Message::Checksum {
                    tick,
                    value: game.checksum(),
                });
            }
            if game.phase() == Phase::MatchOver {
                self.phase = ClientPhase::Over;
                break;
            }
        }
        if catching_up.is_some() {
            sf_profile::counter(Name::Buffered, self.frames.len() as u32);
        }
        self.note_progress(applied > 0);
        self.game = Some(game);
    }

    fn note_progress(&mut self, advanced: bool) {
        if !advanced {
            if self.stalled_since.is_none() {
                self.stalled_since = sf_profile::now();
            }
            return;
        }
        if let Some(since) = self.stalled_since.take()
            && let Some(now) = sf_profile::now()
            && now.saturating_sub(since) > STALL_NS
        {
            sf_profile::interval(Track::NETWORK, Name::Stall, since, now);
        }
    }

    fn queue_frame(&mut self, tick: u64, input: TickInput) {
        let current = self.game.as_ref().map_or(0, |game| game.tick());
        if tick < current || self.frames.len() >= MAX_QUEUED_FRAMES {
            log::warn!("trame ignorée au tick {tick}");
            return;
        }
        self.frames.insert(tick, input);
    }

    fn queue_forfeit(&mut self, tick: u64, player: u8) {
        let current = self.game.as_ref().map_or(0, |game| game.tick());
        if tick < current || self.forfeits.len() >= MAX_QUEUED_FORFEITS {
            log::warn!("abandon ignoré au tick {tick}");
            return;
        }
        self.forfeits.entry(tick).or_default().push(player);
    }

    fn load_resync(&mut self, tick: u64, state: &[u8]) {
        let current = self.game.as_ref().map_or(0, |game| game.tick());
        let loaded = decompress(state)
            .ok()
            .and_then(|bytes| Game::load(&bytes).ok());
        let Some(game) = loaded.filter(|game| game.tick() == tick && tick >= current) else {
            log::warn!("resynchronisation ignorée au tick {tick}");
            return;
        };
        self.frames = self.frames.split_off(&tick);
        self.forfeits = self.forfeits.split_off(&tick);
        self.game = Some(game);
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

    fn send(&mut self, message: &Message) {
        let _send = sf_profile::span(Name::Send);
        let bytes = encode(message);
        sf_profile::counter(Name::Packets, 1);
        sf_profile::counter(Name::Bytes, bytes.len() as u32);
        self.transport.send(HOST, &bytes);
    }

    fn handle_event(&mut self, event: TransportEvent) {
        match event {
            TransportEvent::Connected(HOST) => {
                let hello = Message::Hello {
                    version: PROTOCOL_VERSION,
                    name: self.name.clone(),
                    skin: self.skin,
                };
                self.send(&hello);
            }
            TransportEvent::Disconnected(HOST) => {
                if !matches!(
                    self.phase,
                    ClientPhase::Rejected(_) | ClientPhase::Failed(_)
                ) {
                    self.phase = ClientPhase::Over;
                }
            }
            TransportEvent::Connected(_) | TransportEvent::Disconnected(_) => {}
            TransportEvent::Message(peer, bytes) => {
                let decoded = {
                    let _decode = sf_profile::span(Name::Decode);
                    decode(&bytes)
                };
                match decoded {
                    Ok(message) => self.handle_message(peer, message),
                    Err(error) => log::warn!("message ignoré de {peer}: {error}"),
                }
            }
            TransportEvent::Failed(reason) => {
                log::warn!("transport en échec: {reason}");
                if !matches!(self.phase, ClientPhase::Rejected(_) | ClientPhase::Over) {
                    self.phase = ClientPhase::Failed(reason);
                }
            }
        }
    }

    fn handle_message(&mut self, peer: PeerId, message: Message) {
        if peer != HOST {
            log::warn!("message d'un pair qui n'est pas l'hôte: {peer}");
            return;
        }
        self.last_host_ms = self.now_ms;
        match (&self.phase, message) {
            (ClientPhase::Connecting, Message::Welcome { index }) => {
                self.index = Some(index);
                self.phase = ClientPhase::Lobby;
            }
            (ClientPhase::Connecting, Message::Reject(reason)) => {
                self.phase = ClientPhase::Rejected(reason);
            }
            (ClientPhase::Lobby, Message::LobbyState { settings, players }) => {
                self.settings = Some(settings);
                self.players = players;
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
                    map,
                    seed,
                    player_count,
                },
            ) => self.start_match(&map, seed, player_count),
            (ClientPhase::Playing, Message::Frame { tick, input }) => self.queue_frame(tick, input),
            (ClientPhase::Playing, Message::Resync { tick, state }) => {
                self.load_resync(tick, &state)
            }
            (ClientPhase::Build | ClientPhase::Playing, Message::Ping { nonce }) => {
                self.send(&Message::Pong { nonce })
            }
            (ClientPhase::Playing, Message::RoundEnd { .. }) => {}
            (ClientPhase::Playing, Message::Forfeit { tick, player }) => {
                self.queue_forfeit(tick, player)
            }
            (_, Message::Chat { from, text }) => {
                let text = sanitize_chat(&text);
                if !text.is_empty() {
                    self.chat.push((from, text));
                }
            }
            (_, other) => log::warn!("message inattendu de l'hôte: {other:?}"),
        }
    }

    fn start_build(
        &mut self,
        settings: GameSettings,
        player_count: u8,
        index: u8,
        seconds: u32,
        seed: u64,
    ) {
        if index >= player_count {
            log::warn!("indice de joueur invalide: {index} sur {player_count}");
            return;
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

    fn start_match(&mut self, map: &[u8], seed: u64, player_count: u8) {
        let Some(settings) = self.settings.clone() else {
            return self.fail("réglages manquants au début du match");
        };
        let Some(world) = decompress(map)
            .ok()
            .and_then(|bytes| World::from_snapshot(&bytes).ok())
        else {
            return self.fail("carte illisible");
        };
        let (width, height) = settings.grid_size();
        if world.width() != width || world.height() != height {
            return self.fail("carte aux dimensions inattendues");
        }
        let buried = match settings.terrain {
            TerrainMode::Generated => generate_scene(&settings, usize::from(player_count), seed).1,
            TerrainMode::Drawn => Vec::new(),
        };
        self.game = Some(
            Game::new(settings, usize::from(player_count), &world, seed).with_buried_crates(buried),
        );
        self.canvas = None;
        self.last_host_ms = self.now_ms;
        self.phase = ClientPhase::Playing;
    }

    fn fail(&mut self, reason: &str) {
        log::warn!("{reason}");
        self.phase = ClientPhase::Over;
    }
}
