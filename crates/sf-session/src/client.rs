use crate::protocol::{
    LobbyPlayer, Message, PROTOCOL_VERSION, RejectReason, decode, encode, sanitize_name,
};
use sf_game::{BuildCanvas, Game, GameSettings};
use sf_net::{HOST, PeerId, Transport, TransportEvent, decompress};
use sf_sim::World;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClientPhase {
    Connecting,
    Lobby,
    Build,
    Playing,
    Rejected(RejectReason),
    Over,
}

pub struct ClientSession<T: Transport> {
    transport: T,
    name: String,
    now_ms: u64,
    phase: ClientPhase,
    index: Option<u8>,
    players: Vec<LobbyPlayer>,
    settings: Option<GameSettings>,
    canvas: Option<BuildCanvas>,
    submitted: bool,
    build_ends_ms: u64,
    game: Option<Game>,
    events: Vec<TransportEvent>,
}

impl<T: Transport> ClientSession<T> {
    pub fn new(transport: T, name: &str) -> ClientSession<T> {
        ClientSession {
            transport,
            name: sanitize_name(name),
            now_ms: 0,
            phase: ClientPhase::Connecting,
            index: None,
            players: Vec::new(),
            settings: None,
            canvas: None,
            submitted: false,
            build_ends_ms: 0,
            game: None,
            events: Vec::new(),
        }
    }

    pub fn update(&mut self, now_ms: u64) {
        self.now_ms = now_ms;
        let mut events = std::mem::take(&mut self.events);
        events.clear();
        self.transport.poll(&mut events);
        for event in events.drain(..) {
            self.handle_event(event);
        }
        self.events = events;
        if self.phase == ClientPhase::Build && self.now_ms >= self.build_ends_ms {
            self.submit_zone();
        }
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

    fn send(&mut self, message: &Message) {
        self.transport.send(HOST, &encode(message));
    }

    fn handle_event(&mut self, event: TransportEvent) {
        match event {
            TransportEvent::Connected(HOST) => {
                let hello = Message::Hello {
                    version: PROTOCOL_VERSION,
                    name: self.name.clone(),
                };
                self.send(&hello);
            }
            TransportEvent::Connected(_) | TransportEvent::Disconnected(_) => {}
            TransportEvent::Message(peer, bytes) => match decode(&bytes) {
                Ok(message) => self.handle_message(peer, message),
                Err(error) => log::warn!("message ignoré de {peer}: {error}"),
            },
            TransportEvent::Failed(reason) => log::warn!("transport en échec: {reason}"),
        }
    }

    fn handle_message(&mut self, peer: PeerId, message: Message) {
        if peer != HOST {
            log::warn!("message d'un pair qui n'est pas l'hôte: {peer}");
            return;
        }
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
                ClientPhase::Build,
                Message::MatchStart {
                    map,
                    seed,
                    player_count,
                },
            ) => self.start_match(&map, seed, player_count),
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
        let (width, height) = settings.map_size.dimensions();
        if world.width() != width || world.height() != height {
            return self.fail("carte aux dimensions inattendues");
        }
        self.game = Some(Game::new(settings, usize::from(player_count), &world, seed));
        self.canvas = None;
        self.phase = ClientPhase::Playing;
    }

    fn fail(&mut self, reason: &str) {
        log::warn!("{reason}");
        self.phase = ClientPhase::Over;
    }
}
