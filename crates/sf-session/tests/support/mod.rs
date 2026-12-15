use sf_game::GameSettings;
use sf_net::{MemoryNetwork, MemoryTransport};
use sf_session::{ClientSession, HostSession};

const NETWORK_SEED: u64 = 11;
const HOST_SEED: u64 = 4242;
const STEP_MS: u64 = 16;
const LATENCY_MS: u32 = 30;
const JITTER_MS: u32 = 20;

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
