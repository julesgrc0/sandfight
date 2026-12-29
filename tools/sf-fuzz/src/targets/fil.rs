use super::{kind, label, pack, unpack};
use crate::engine::Target;
use sf_net::{Fragmenter, MAX_REASSEMBLED, Reassembler, compress, decompress};

pub fn target() -> Target {
    Target {
        name: "fil",
        corpus,
        run,
    }
}

fn payload(size: usize, salt: u8) -> Vec<u8> {
    (0..size)
        .map(|at| if at % 5 == 0 { salt } else { (at * 31) as u8 })
        .collect()
}

fn corpus() -> Vec<Vec<u8>> {
    let mut corpus = Vec::new();
    for (size, salt) in [(0, 1), (10, 2), (100, 3), (300, 4), (5_000, 5), (40_000, 6)] {
        let body = payload(size, salt);
        let packets = Fragmenter::new().split(&body);
        corpus.push(pack(0, &packets));
        let mut compressed = vec![1];
        compressed.extend(compress(&body));
        corpus.push(compressed);
    }
    corpus
}

fn run(input: &[u8]) -> u64 {
    let Some(&mode) = input.first() else {
        return label("vide");
    };
    if mode & 1 == 1 {
        return match decompress(&input[1..]) {
            Ok(bytes) => label(&format!("decompress:ok:{}", bytes.len().min(1))),
            Err(error) => label(&format!("decompress:{}", kind(&error))),
        };
    }
    let (_, packets) = unpack(input);
    let mut reassembler = Reassembler::new(MAX_REASSEMBLED);
    let mut trace = String::new();
    for packet in packets {
        let step = match reassembler.push(packet) {
            Ok(None) => "attente".to_string(),
            Ok(Some(_)) => "message".to_string(),
            Err(error) => kind(&error),
        };
        if !trace.ends_with(&step) && trace.len() < 120 {
            trace.push_str(&step);
            trace.push(',');
        }
    }
    label(&trace)
}
