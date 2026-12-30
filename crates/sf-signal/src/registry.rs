use std::collections::HashMap;
use std::sync::Mutex;

use tokio::sync::mpsc::Sender;
use tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode;

#[derive(Debug)]
pub enum Outgoing {
    Text(String),
    Close(CloseCode),
}

struct Peer {
    token: String,
    connection: u64,
    outbox: Sender<Outgoing>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Registration {
    Registered { connection: u64 },
    IdTaken,
}

#[derive(Default)]
struct State {
    peers: HashMap<String, Peer>,
    next_connection: u64,
}

#[derive(Default)]
pub struct Registry {
    state: Mutex<State>,
}

impl Registry {
    pub fn register(&self, id: &str, token: &str, outbox: Sender<Outgoing>) -> Registration {
        let mut state = self.state.lock().unwrap();
        if let Some(existing) = state.peers.get(id) {
            if existing.token != token {
                return Registration::IdTaken;
            }
            let _ = existing.outbox.try_send(Outgoing::Close(CloseCode::Normal));
        }
        state.next_connection += 1;
        let connection = state.next_connection;
        state.peers.insert(
            id.to_string(),
            Peer {
                token: token.to_string(),
                connection,
                outbox,
            },
        );
        Registration::Registered { connection }
    }

    pub fn unregister(&self, id: &str, connection: u64) {
        let mut state = self.state.lock().unwrap();
        if state
            .peers
            .get(id)
            .is_some_and(|peer| peer.connection == connection)
        {
            state.peers.remove(id);
        }
    }

    pub fn deliver(&self, id: &str, text: String) -> bool {
        let state = self.state.lock().unwrap();
        state.peers.get(id).is_some_and(|peer| {
            peer.outbox.capacity() > 1 && peer.outbox.try_send(Outgoing::Text(text)).is_ok()
        })
    }
}

#[cfg(test)]
mod tests {
    use tokio::sync::mpsc::channel;

    use super::*;

    #[test]
    fn a_full_outbox_refuses_texts_and_still_takes_the_close() {
        let registry = Registry::default();
        let (outbox, mut inbox) = channel(3);
        registry.register("peer", "token", outbox);
        assert!(registry.deliver("peer", "first".to_string()));
        assert!(registry.deliver("peer", "second".to_string()));
        assert!(!registry.deliver("peer", "third".to_string()));
        let (replacement, _replacement_inbox) = channel(3);
        registry.register("peer", "token", replacement);
        let queued: Vec<Outgoing> = std::iter::from_fn(|| inbox.try_recv().ok()).collect();
        assert!(matches!(
            queued.as_slice(),
            [
                Outgoing::Text(_),
                Outgoing::Text(_),
                Outgoing::Close(CloseCode::Normal)
            ]
        ));
    }
}
