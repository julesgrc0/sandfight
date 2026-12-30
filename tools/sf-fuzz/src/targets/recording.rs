use sf_game::{GameSettings, MapSize, TerrainMode, TickInput};
use sf_net::{HOST, MemoryNetwork, MemoryTransport, PeerId, Transport, TransportEvent};
use sf_session::{ClientPhase, ClientSession, HostPhase, HostSession, Identity};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::OnceLock;

const STEP_MS: u64 = 16;
const STEPS: u64 = 700;
const PLAYED_TICKS: u32 = 150;
pub const HOST_SEED: [u8; 32] = [1; 32];
pub const GUEST_SEED: [u8; 32] = [2; 32];
pub const TABLE_SEED: u64 = 5;

pub struct Recording {
    pub to_host: Vec<Vec<u8>>,
    pub to_client: Vec<Vec<u8>>,
}

pub fn small_settings() -> GameSettings {
    GameSettings {
        map_size: MapSize::Small,
        terrain: TerrainMode::Generated,
        max_players: 2,
        units_per_player: 1,
        ..GameSettings::default()
    }
}

type Log = Rc<RefCell<Vec<Vec<u8>>>>;

struct Tap {
    inner: MemoryTransport,
    log: Log,
}

impl Transport for Tap {
    fn poll(&mut self, out: &mut Vec<TransportEvent>) {
        self.inner.poll(out);
    }

    fn send(&mut self, to: PeerId, payload: &[u8]) {
        self.log.borrow_mut().push(payload.to_vec());
        self.inner.send(to, payload);
    }

    fn send_fast(&mut self, to: PeerId, payload: &[u8]) {
        self.log.borrow_mut().push(payload.to_vec());
        self.inner.send_fast(to, payload);
    }

    fn disconnect(&mut self, peer: PeerId) {
        self.inner.disconnect(peer);
    }

    fn peers(&self) -> Vec<PeerId> {
        self.inner.peers()
    }

    fn set_open(&mut self, open: bool) {
        self.inner.set_open(open);
    }
}

fn record() -> Recording {
    let network = MemoryNetwork::new(7);
    let to_host = Log::default();
    let to_client = Log::default();
    let host_transport = Tap {
        inner: network.host(),
        log: to_client.clone(),
    };
    let client_transport = Tap {
        inner: network.join(),
        log: to_host.clone(),
    };
    let mut host = HostSession::new(host_transport, small_settings(), "Hote", TABLE_SEED)
        .with_identity(Identity::from_seed(HOST_SEED));
    let mut client = ClientSession::new(client_transport, "Joueur")
        .with_identity(Identity::from_seed(GUEST_SEED));
    let mut now = 0;
    let mut played = 0;
    for _ in 0..STEPS {
        network.advance(STEP_MS as u32);
        now += STEP_MS;
        host.update(now);
        client.update(now);
        if *host.phase() == HostPhase::Lobby && host.players().len() >= 2 {
            host.start_build(now);
        }
        if *host.phase() == HostPhase::Playing && *client.phase() == ClientPhase::Playing {
            host.tick();
            client.tick();
            host.set_local_input(TickInput::default());
            client.set_local_input(TickInput::default());
            played += 1;
            if played >= PLAYED_TICKS {
                break;
            }
        }
    }
    let to_host = to_host.borrow().clone();
    let to_client = to_client.borrow().clone();
    Recording { to_host, to_client }
}

pub fn session() -> &'static Recording {
    static RECORDING: OnceLock<Recording> = OnceLock::new();
    RECORDING.get_or_init(record)
}

pub const PEER: PeerId = HOST + 1;
