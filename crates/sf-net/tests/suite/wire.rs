use proptest::prelude::*;
use sf_net::{
    FRAGMENT_HEADER, Fragmenter, MAX_PACKET, Reassembler, WireError, compress, decompress,
    decompress_within,
};

fn fragment_packet(id: u32, index: u16, count: u16, chunk: &[u8]) -> Vec<u8> {
    let mut packet = vec![1];
    packet.extend_from_slice(&id.to_le_bytes());
    packet.extend_from_slice(&index.to_le_bytes());
    packet.extend_from_slice(&count.to_le_bytes());
    packet.extend_from_slice(chunk);
    packet
}

fn reassemble(packets: &[Vec<u8>]) -> Option<Vec<u8>> {
    let mut reassembler = Reassembler::new(1 << 24);
    let mut result = None;
    for packet in packets {
        result = reassembler.push(packet).unwrap();
    }
    result
}

#[test]
fn small_payload_is_one_whole_packet() {
    let mut fragmenter = Fragmenter::new();
    assert_eq!(fragmenter.split(&[1, 2, 3]), vec![vec![0, 1, 2, 3]]);
}

#[test]
fn boundary_sizes() {
    let mut fragmenter = Fragmenter::new();
    assert_eq!(fragmenter.split(&vec![7; MAX_PACKET - 1]).len(), 1);
    assert_eq!(fragmenter.split(&vec![7; MAX_PACKET]).len(), 2);
}

#[test]
fn large_roundtrip() {
    let payload: Vec<u8> = (0..40_000u32).map(|i| (i % 251) as u8).collect();
    let packets = Fragmenter::new().split(&payload);
    assert_eq!(packets.len(), 3);
    assert!(packets.iter().all(|packet| packet.len() <= MAX_PACKET));
    assert_eq!(packets[0].len(), MAX_PACKET);
    assert_eq!(reassemble(&packets), Some(payload));
}

#[test]
fn consecutive_messages_use_distinct_ids() {
    let mut fragmenter = Fragmenter::new();
    let first = fragmenter.split(&vec![1; 20_000]);
    let second = fragmenter.split(&vec![2; 20_000]);
    assert_ne!(first[0][1..5], second[0][1..5]);
    assert_eq!(FRAGMENT_HEADER, 9);
}

#[test]
fn reassembler_recovers_after_bad_fragment() {
    let mut reassembler = Reassembler::new(1 << 20);
    assert_eq!(
        reassembler.push(&fragment_packet(9, 1, 2, &[1, 2, 3])),
        Err(WireError::BadFragment)
    );
    assert_eq!(reassembler.push(&[0, 4, 5]), Ok(Some(vec![4, 5])));
}

#[test]
fn whole_packet_drops_partial_message() {
    let mut reassembler = Reassembler::new(1 << 20);
    assert_eq!(reassembler.push(&fragment_packet(3, 0, 2, &[1])), Ok(None));
    assert_eq!(reassembler.push(&[0, 8]), Ok(Some(vec![8])));
    assert_eq!(
        reassembler.push(&fragment_packet(3, 1, 2, &[2])),
        Err(WireError::BadFragment)
    );
}

#[test]
fn duplicated_and_mismatched_fragments_are_rejected() {
    let mut reassembler = Reassembler::new(1 << 20);
    assert_eq!(reassembler.push(&fragment_packet(3, 0, 3, &[1])), Ok(None));
    assert_eq!(reassembler.push(&fragment_packet(3, 1, 3, &[2])), Ok(None));
    assert_eq!(
        reassembler.push(&fragment_packet(3, 1, 3, &[2])),
        Err(WireError::BadFragment)
    );
    assert_eq!(reassembler.push(&fragment_packet(4, 0, 2, &[1])), Ok(None));
    assert_eq!(
        reassembler.push(&fragment_packet(5, 1, 2, &[2])),
        Err(WireError::BadFragment)
    );
    assert_eq!(reassembler.push(&fragment_packet(6, 0, 2, &[1])), Ok(None));
    assert_eq!(
        reassembler.push(&fragment_packet(6, 1, 3, &[2])),
        Err(WireError::BadFragment)
    );
}

#[test]
fn new_message_start_replaces_partial_one() {
    let mut reassembler = Reassembler::new(1 << 20);
    assert_eq!(reassembler.push(&fragment_packet(1, 0, 2, &[1])), Ok(None));
    assert_eq!(reassembler.push(&fragment_packet(2, 0, 2, &[7])), Ok(None));
    assert_eq!(
        reassembler.push(&fragment_packet(2, 1, 2, &[8])),
        Ok(Some(vec![7, 8]))
    );
}

#[test]
fn malformed_packets_are_typed_errors() {
    let mut reassembler = Reassembler::new(1 << 20);
    assert_eq!(reassembler.push(&[]), Err(WireError::Empty));
    assert_eq!(reassembler.push(&[9, 1]), Err(WireError::UnknownTag(9)));
    assert_eq!(reassembler.push(&[1, 0, 0]), Err(WireError::Truncated));
}

#[test]
fn too_large_resets() {
    let mut reassembler = Reassembler::new(1000);
    let whole = Fragmenter::new().split(&vec![5; 5000]);
    assert_eq!(reassembler.push(&whole[0]), Err(WireError::TooLarge(5000)));

    let fragments = Fragmenter::new().split(&vec![5; 40_000]);
    assert_eq!(fragments.len(), 3);
    assert_eq!(
        reassembler.push(&fragments[0]),
        Err(WireError::TooLarge(MAX_PACKET - FRAGMENT_HEADER))
    );
    assert_eq!(reassembler.push(&[0, 1]), Ok(Some(vec![1])));
}

#[test]
fn compress_roundtrip() {
    let small = vec![1, 2, 3];
    assert_eq!(decompress(&compress(&small)), Ok(small));
    let repetitive: Vec<u8> = (0..5000u32).map(|i| (i % 7) as u8).collect();
    assert_eq!(decompress(&compress(&repetitive)), Ok(repetitive));
    let noise: Vec<u8> = (0..500u32)
        .map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8)
        .collect();
    assert_eq!(decompress(&compress(&noise)), Ok(noise));
    assert_eq!(decompress(&compress(&[])), Ok(Vec::new()));
}

#[test]
fn compress_shrinks_zeros() {
    assert!(compress(&vec![0; 100_000]).len() < 1_000);
}

#[test]
fn decompress_rejects_bad_input() {
    assert_eq!(decompress(&[]), Err(WireError::Empty));
    assert_eq!(decompress(&[7, 1]), Err(WireError::UnknownTag(7)));
    assert_eq!(decompress(&[1, 1]), Err(WireError::Truncated));
    let oversized = [1, 0xFF, 0xFF, 0xFF, 0xFF, 0];
    assert_eq!(
        decompress(&oversized),
        Err(WireError::TooLarge(u32::MAX as usize))
    );
    assert_eq!(
        decompress(&[1, 10, 0, 0, 0, 0xF0, 1]),
        Err(WireError::Decompress)
    );
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]

    #[test]
    fn roundtrip_any_size(payload in proptest::collection::vec(any::<u8>(), 0..100_000)) {
        let packets = Fragmenter::new().split(&payload);
        prop_assert!(packets.iter().all(|packet| packet.len() <= MAX_PACKET));
        prop_assert_eq!(reassemble(&packets), Some(payload.clone()));
        prop_assert_eq!(decompress(&compress(&payload)), Ok(payload));
    }

    #[test]
    fn parsers_never_panic(data in proptest::collection::vec(any::<u8>(), 0..2_000)) {
        let mut reassembler = Reassembler::new(1 << 20);
        let _ = reassembler.push(&data);
        let _ = decompress(&data);
    }
}

#[test]
fn an_announced_size_beyond_the_limit_is_refused_before_allocating() {
    let announced = 60 * 1024 * 1024u32;
    let mut forged = vec![1];
    forged.extend_from_slice(&announced.to_le_bytes());
    forged.resize(20, 0);
    assert_eq!(
        decompress_within(&forged, 1024 * 1024),
        Err(WireError::TooLarge(announced as usize))
    );
    assert_eq!(
        decompress_within(&[0, 1, 2, 3], 2),
        Err(WireError::TooLarge(3))
    );
    assert_eq!(decompress_within(&[0, 1, 2, 3], 3), Ok(vec![1, 2, 3]));
}
