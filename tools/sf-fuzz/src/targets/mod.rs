mod carte;
mod delta;
mod fil;
mod hote;
mod invite;
mod liens;
mod message;
mod proximite;
mod recording;
mod sauvegarde;
mod signal_client;
mod signal_serveur;
mod webrtc;

use crate::engine::Target;
use crate::mutate::{Rng, fingerprint};
use std::fmt::Debug;

pub fn all() -> Vec<Target> {
    vec![
        fil::target(),
        webrtc::target(),
        proximite::target(),
        signal_client::target(),
        signal_serveur::target(),
        message::target(),
        hote::target(),
        invite::target(),
        sauvegarde::target(),
        carte::target(),
        delta::target(),
        liens::target(),
    ]
}

pub fn label(text: &str) -> u64 {
    fingerprint(text.as_bytes())
}

pub fn kind<T: Debug>(value: &T) -> String {
    format!("{value:?}")
        .chars()
        .take_while(|letter| letter.is_alphanumeric() || *letter == '_')
        .collect()
}

pub fn random_of(input: &[u8]) -> Rng {
    Rng::new(fingerprint(input))
}

pub fn pack(flags: u8, messages: &[Vec<u8>]) -> Vec<u8> {
    let mut packed = vec![flags];
    for message in messages {
        packed.extend_from_slice(&(message.len() as u32).to_le_bytes());
        packed.extend_from_slice(message);
    }
    packed
}

const MAX_UNPACKED: usize = 512;

pub fn unpack(input: &[u8]) -> (u8, Vec<&[u8]>) {
    let Some((&flags, mut rest)) = input.split_first() else {
        return (0, Vec::new());
    };
    let mut messages = Vec::new();
    while rest.len() >= 4 && messages.len() < MAX_UNPACKED {
        let length = u32::from_le_bytes([rest[0], rest[1], rest[2], rest[3]]) as usize;
        let body = &rest[4..];
        let taken = length.min(body.len());
        messages.push(&body[..taken]);
        rest = &body[taken..];
    }
    (flags, messages)
}
