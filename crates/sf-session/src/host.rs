use crate::protocol::{
    BUILD_GRACE_MS, LobbyPlayer, Message, PROTOCOL_VERSION, RejectReason, decode, encode,
    sanitize_name,
};
use sf_game::{BuildCanvas, Game, GameSettings, ZoneData, assemble_world};
use sf_net::{HOST, PeerId, Transport, TransportEvent, compress};

const REJECT_LINGER_MS: u64 = 1_000;
const HOST_INDEX: u8 = 0;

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
            }],
            phase: HostPhase::Lobby,
            canvas: None,
            build_ends_ms: 0,
            zones: Vec::new(),
            game: None,
            lingering: Vec::new(),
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
        self.release_rejected();
        self.advance_build();
    }

    pub fn players(&self) -> &[LobbyPlayer] {
        &self.players
    }

    pub fn set_settings(&mut self, settings: GameSettings) {
        if self.phase != HostPhase::Lobby {
            return;
        }
        self.settings = settings.sanitized();
        self.broadcast_lobby();
    }

    pub fn start_build(&mut self, now_ms: u64) {
        if self.phase != HostPhase::Lobby || self.players.len() < 2 {
            return;
        }
        let player_count = self.players.len();
        for (index, player) in self.players.iter_mut().enumerate() {
            player.index = index as u8;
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

    fn has_zone(&self, index: u8) -> bool {
        self.zones.iter().any(|zone| zone.index == index)
    }

    fn send(&mut self, peer: PeerId, message: &Message) {
        self.transport.send(peer, &encode(message));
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

    fn handle_event(&mut self, event: TransportEvent) {
        match event {
            TransportEvent::Connected(_) => {}
            TransportEvent::Disconnected(peer) => self.handle_disconnect(peer),
            TransportEvent::Message(peer, bytes) => match decode(&bytes) {
                Ok(message) => self.handle_message(peer, message),
                Err(error) => log::warn!("message ignoré de {peer}: {error}"),
            },
            TransportEvent::Failed(reason) => log::warn!("transport en échec: {reason}"),
        }
    }

    fn handle_disconnect(&mut self, peer: PeerId) {
        if self.phase != HostPhase::Lobby {
            return;
        }
        let before = self.players.len();
        self.players.retain(|player| player.peer != peer);
        if self.players.len() != before {
            self.broadcast_lobby();
        }
    }

    fn handle_message(&mut self, peer: PeerId, message: Message) {
        match message {
            Message::Hello { version, name } => self.handle_hello(peer, version, &name),
            Message::ZoneSubmit(data) => self.handle_zone(peer, data),
            other => log::warn!("message inattendu de {peer}: {other:?}"),
        }
    }

    fn handle_hello(&mut self, peer: PeerId, version: u16, name: &str) {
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
            self.send(peer, &Message::Reject(reason));
            self.lingering.push((peer, self.now_ms + REJECT_LINGER_MS));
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
        self.players.insert(
            position,
            LobbyPlayer {
                peer,
                index,
                name: sanitize_name(name),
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
        if self.has_zone(index) {
            log::warn!("zone en double de {peer}");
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
            .all(|player| self.has_zone(player.index));
        if complete || self.now_ms >= deadline_ms {
            self.begin_match();
        }
    }

    fn begin_match(&mut self) {
        let player_count = self.players.len();
        let world = assemble_world(&self.settings, player_count, &self.zones, self.seed);
        let game = Game::new(self.settings.clone(), player_count, &world, self.seed);
        let message = Message::MatchStart {
            map: compress(&world.snapshot()),
            seed: self.seed,
            player_count: player_count as u8,
        };
        for player in self.players.clone() {
            if player.peer != HOST {
                self.send(player.peer, &message);
            }
        }
        self.game = Some(game);
        self.canvas = None;
        self.zones.clear();
        self.phase = HostPhase::Playing;
    }
}
