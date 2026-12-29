use super::{kind, label};
use crate::engine::Target;
use sf_net::{HandleTable, PeerHandles, parse_record, translate_record};

pub fn target() -> Target {
    Target {
        name: "webrtc",
        corpus,
        run,
    }
}

fn record(kind: u32, handle: u32, value: u32, payload: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::new();
    for field in [kind, handle, value, payload.len() as u32] {
        bytes.extend_from_slice(&field.to_le_bytes());
    }
    bytes.extend_from_slice(payload);
    bytes.push(0);
    bytes
}

fn corpus() -> Vec<Vec<u8>> {
    let text = br#"{"type":"offer","sdp":"v=0"}"#;
    vec![
        record(1, 1, 0, &[]),
        record(2, 1, 1, b"abc"),
        record(2, 1, 0, b"{\"type\":\"OPEN\"}"),
        record(3, 1, 1000, b"bye"),
        record(4, 1, 0, &[]),
        record(5, 1, 1, text),
        record(5, 1, 4, text),
        record(6, 1, 4, b"failed"),
        record(7, 1, 0, b"erreur"),
        record(8, 2, 1, b"fast"),
        record(9, 2, 1, &[]),
        record(10, 2, 1, b"donnees"),
        record(11, 2, 1, &[]),
        record(12, 2, 1, b"erreur"),
    ]
}

fn run(input: &[u8]) -> u64 {
    let Some(record) = parse_record(input) else {
        return label("rejete");
    };
    let mut table = HandleTable::new();
    table.insert(
        1,
        PeerHandles {
            pc: 1,
            dc: 2,
            fast: 3,
        },
    );
    let parsed = kind(&record);
    let translated = translate_record(record, Some(1), &table);
    label(&format!(
        "{parsed}:{}",
        translated.as_ref().map_or("rien".to_string(), kind)
    ))
}
