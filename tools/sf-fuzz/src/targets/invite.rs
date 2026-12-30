use super::recording::{GUEST_SEED, PEER, session};
use super::{kind, label, pack, unpack};
use crate::engine::Target;
use sf_net::{MemoryNetwork, MemoryTransport, Transport};
use sf_session::{ClientSession, Identity};

const STEP_MS: u64 = 16;
const FAST_LIMIT: usize = 1163;
const TICKS: u32 = 120;

pub fn target() -> Target {
    Target {
        name: "invite",
        corpus,
        run,
    }
}

fn corpus() -> Vec<Vec<u8>> {
    let messages = &session().to_client;
    let head: Vec<Vec<u8>> = messages.iter().take(12).cloned().collect();
    vec![pack(0, messages), pack(2, messages), pack(0, &head)]
}

fn pump(
    network: &MemoryNetwork,
    client: &mut ClientSession<MemoryTransport>,
    raw: &mut MemoryTransport,
    now: &mut u64,
    steps: u32,
) {
    let mut ignored = Vec::new();
    for _ in 0..steps {
        network.advance(STEP_MS as u32);
        *now += STEP_MS;
        client.update(*now);
        raw.poll(&mut ignored);
        ignored.clear();
    }
}

fn run(input: &[u8]) -> u64 {
    let (flags, messages) = unpack(input);
    let network = MemoryNetwork::new(5);
    let mut raw = network.host();
    let mut client =
        ClientSession::new(network.join(), "Joueur").with_identity(Identity::from_seed(GUEST_SEED));
    let mut now = 0;
    pump(&network, &mut client, &mut raw, &mut now, 3);
    for message in messages {
        if flags & 2 != 0 && message.len() <= FAST_LIMIT {
            raw.send_fast(PEER, message);
        } else {
            raw.send(PEER, message);
        }
        pump(&network, &mut client, &mut raw, &mut now, 3);
    }
    for _ in 0..TICKS {
        pump(&network, &mut client, &mut raw, &mut now, 1);
        client.tick();
    }
    label(&format!(
        "{}:{:?}:{}",
        kind(client.phase()),
        client.index(),
        client.game().is_some()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_signed_recording_reaches_the_match() {
        assert_eq!(run(&corpus()[0]), label("Playing:Some(1):true"));
    }
}
