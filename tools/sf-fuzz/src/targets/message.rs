use super::recording::session;
use super::{kind, label};
use crate::engine::Target;
use sf_session::{Message, RejectReason, decode, encode};

pub fn target() -> Target {
    Target {
        name: "message",
        corpus,
        run,
    }
}

fn corpus() -> Vec<Vec<u8>> {
    let recording = session();
    let mut corpus: Vec<Vec<u8>> = recording
        .to_host
        .iter()
        .chain(&recording.to_client)
        .cloned()
        .collect();
    corpus.extend(
        [
            Message::Hello {
                version: 16,
                name: "Joueur".to_string(),
                skin: [1, 2, 3, 4, 5],
                key: [3; 32],
            },
            Message::Welcome { index: 1 },
            Message::Reject(RejectReason::Full),
            Message::Ping { nonce: 9 },
            Message::Pong { nonce: 9 },
            Message::Chat {
                from: 1,
                text: "salut".to_string(),
            },
            Message::Departed { player: 1 },
            Message::Leave,
            Message::SetSkin { skin: [5; 5] },
        ]
        .iter()
        .map(encode),
    );
    corpus
}

fn run(input: &[u8]) -> u64 {
    match decode(input) {
        Ok(message) => label(&format!("ok:{}", kind(&message))),
        Err(error) => label(&kind(&error)),
    }
}
