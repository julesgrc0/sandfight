use super::recording::{session, small_settings};
use super::{kind, label, pack, unpack};
use crate::engine::Target;
use sf_net::{HOST, MemoryNetwork, MemoryTransport, Transport};
use sf_session::HostSession;

const STEP_MS: u64 = 16;
const FAST_LIMIT: usize = 1163;
const TICKS: u32 = 120;

pub fn target() -> Target {
    Target {
        name: "hote",
        corpus,
        run,
    }
}

fn corpus() -> Vec<Vec<u8>> {
    let messages = &session().to_host;
    let head: Vec<Vec<u8>> = messages.iter().take(12).cloned().collect();
    vec![pack(0, messages), pack(2, messages), pack(0, &head)]
}

fn pump(
    network: &MemoryNetwork,
    host: &mut HostSession<MemoryTransport>,
    raw: &mut MemoryTransport,
    now: &mut u64,
    steps: u32,
) {
    let mut ignored = Vec::new();
    for _ in 0..steps {
        network.advance(STEP_MS as u32);
        *now += STEP_MS;
        host.update(*now);
        raw.poll(&mut ignored);
        ignored.clear();
    }
}

fn run(input: &[u8]) -> u64 {
    let (flags, messages) = unpack(input);
    let network = MemoryNetwork::new(5);
    let mut host = HostSession::new(network.host(), small_settings(), "Hote", 9);
    let mut raw = network.join();
    let mut now = 0;
    pump(&network, &mut host, &mut raw, &mut now, 3);
    for (index, message) in messages.iter().enumerate() {
        if flags & 2 != 0 && message.len() <= FAST_LIMIT {
            raw.send_fast(HOST, message);
        } else {
            raw.send(HOST, message);
        }
        pump(&network, &mut host, &mut raw, &mut now, 3);
        if index == 0 && flags & 1 == 0 {
            host.start_build(now);
        }
    }
    for _ in 0..TICKS {
        pump(&network, &mut host, &mut raw, &mut now, 1);
        host.tick();
    }
    label(&format!(
        "{}:{}:{}",
        kind(host.phase()),
        host.players().len(),
        host.game().is_some()
    ))
}
