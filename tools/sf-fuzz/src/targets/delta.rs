use super::label;
use crate::engine::Target;
use sf_session::delta::{describe, rebuild};

pub fn target() -> Target {
    Target {
        name: "delta",
        corpus,
        run,
    }
}

fn state(size: usize, salt: u8) -> Vec<u8> {
    (0..size)
        .map(|at| if at % 7 == 0 { salt } else { (at / 3) as u8 })
        .collect()
}

fn entry(origin: &[u8], delta: &[u8]) -> Vec<u8> {
    let mut bytes = (origin.len() as u16).to_le_bytes().to_vec();
    bytes.extend_from_slice(origin);
    bytes.extend_from_slice(delta);
    bytes
}

fn corpus() -> Vec<Vec<u8>> {
    let mut corpus = Vec::new();
    for size in [0, 16, 200, 3000] {
        let origin = state(size, 1);
        let mut changed = state(size, 9);
        changed.extend_from_slice(&[4, 4, 4]);
        corpus.push(entry(&origin, &describe(&changed, &origin)));
        corpus.push(entry(&origin, &describe(&origin, &origin)));
    }
    corpus
}

fn run(input: &[u8]) -> u64 {
    if input.len() < 2 {
        return label("court");
    }
    let origin_length = usize::from(u16::from_le_bytes([input[0], input[1]]));
    let body = &input[2..];
    let split = origin_length.min(body.len());
    let (origin, delta) = body.split_at(split);
    match rebuild(delta, origin) {
        Some(_) => label("reconstruit"),
        None => label("refuse"),
    }
}
