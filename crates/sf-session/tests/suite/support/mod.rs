#![allow(dead_code)]

use sf_game::{BuildCanvas, GameSettings, TickInput};
use sf_net::{HOST, MemoryNetwork, MemoryTransport, Transport, TransportEvent};
use sf_session::{
    ClientSession, HostPhase, HostSession, Message, PROTOCOL_VERSION, decode, encode,
};

const NETWORK_SEED: u64 = 11;
const HOST_SEED: u64 = 4242;
const STEP_MS: u64 = 16;
const LATENCY_MS: u32 = 30;
const JITTER_MS: u32 = 20;

pub struct RawPeer {
    pub transport: MemoryTransport,
    pub inbox: Vec<Message>,
}

impl RawPeer {
    pub fn send(&mut self, message: &Message) {
        self.transport.send(HOST, &encode(message));
    }

    pub fn send_bytes(&mut self, bytes: &[u8]) {
        self.transport.send(HOST, bytes);
    }

    pub fn collect(&mut self) {
        let mut events = Vec::new();
        self.transport.poll(&mut events);
        for event in events {
            if let TransportEvent::Message(_, bytes) = event
                && let Ok(message) = decode(&bytes)
            {
                self.inbox.push(message);
            }
        }
    }
}

pub struct Rig {
    pub network: MemoryNetwork,
    pub host: HostSession<MemoryTransport>,
    pub clients: Vec<ClientSession<MemoryTransport>>,
    pub muted: Vec<usize>,
    pub now: u64,
}

impl Rig {
    pub fn new(settings: GameSettings) -> Rig {
        let network = MemoryNetwork::new(NETWORK_SEED);
        network.set_latency(LATENCY_MS, JITTER_MS);
        let host = HostSession::new(network.host(), settings, "Hôte", HOST_SEED);
        Rig {
            network,
            host,
            clients: Vec::new(),
            muted: Vec::new(),
            now: 0,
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
            }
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
        let mut raw = RawPeer {
            transport: self.network.join(),
            inbox: Vec::new(),
        };
        self.pump(200);
        raw.send(&Message::Hello {
            version: PROTOCOL_VERSION,
            name: "Brut".to_string(),
            skin: [0; 4],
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
        raw
    }

    pub fn play_scripted(&mut self, ticks: u32, mut script: impl FnMut(&Rig, u8) -> TickInput) {
        for _ in 0..ticks {
            let Some(active) = self.host.game().and_then(|game| game.active_player()) else {
                self.tick();
                continue;
            };
            let input = script(self, active);
            if active == 0 {
                self.host.set_local_input(input);
            } else if let Some(client) = self.clients.get_mut(usize::from(active) - 1) {
                client.set_local_input(input);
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
            for (index, client) in self.clients.iter_mut().enumerate() {
                if !self.muted.contains(&index) {
                    client.update(self.now);
                }
            }
        }
    }
}
