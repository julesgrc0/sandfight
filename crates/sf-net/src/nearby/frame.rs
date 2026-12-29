const KNOCK: u8 = 0;
const OPEN: u8 = 1;
const DATA: u8 = 2;
const ACK: u8 = 3;
const FAST: u8 = 4;
const BYE: u8 = 5;
const REFUSE: u8 = 6;

pub(crate) const DATA_HEADER: usize = 5;
pub(crate) const FAST_HEADER: usize = 5;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Frame {
    Knock {
        version: u8,
        room: u16,
    },
    Open {
        version: u8,
        room: u16,
    },
    Data {
        seq: u16,
        ack: u16,
        bytes: Vec<u8>,
    },
    Ack {
        ack: u16,
        received: u32,
    },
    Fast {
        id: u16,
        index: u8,
        count: u8,
        bytes: Vec<u8>,
    },
    Bye,
    Refuse,
}

impl Frame {
    pub(crate) fn encode(&self) -> Vec<u8> {
        match self {
            Frame::Knock { version, room } => greeting(KNOCK, *version, *room),
            Frame::Open { version, room } => greeting(OPEN, *version, *room),
            Frame::Data { seq, ack, bytes } => {
                let mut frame = vec![DATA];
                frame.extend_from_slice(&seq.to_le_bytes());
                frame.extend_from_slice(&ack.to_le_bytes());
                frame.extend_from_slice(bytes);
                frame
            }
            Frame::Ack { ack, received } => {
                let mut frame = vec![ACK];
                frame.extend_from_slice(&ack.to_le_bytes());
                frame.extend_from_slice(&received.to_le_bytes());
                frame
            }
            Frame::Fast {
                id,
                index,
                count,
                bytes,
            } => {
                let mut frame = vec![FAST];
                frame.extend_from_slice(&id.to_le_bytes());
                frame.extend_from_slice(&[*index, *count]);
                frame.extend_from_slice(bytes);
                frame
            }
            Frame::Bye => vec![BYE],
            Frame::Refuse => vec![REFUSE],
        }
    }

    pub(crate) fn decode(frame: &[u8]) -> Option<Frame> {
        let (&tag, body) = frame.split_first()?;
        let fills = |low, high| usize::from(u16::from_le_bytes([low, high])) == frame.len();
        match (tag, body) {
            (KNOCK, &[version, low, high, ..]) if fills(low, high) => Some(Frame::Knock {
                version,
                room: u16::from_le_bytes([low, high]),
            }),
            (OPEN, &[version, low, high, ..]) if fills(low, high) => Some(Frame::Open {
                version,
                room: u16::from_le_bytes([low, high]),
            }),
            (DATA, &[a, b, c, d, ref bytes @ ..]) if !bytes.is_empty() => Some(Frame::Data {
                seq: u16::from_le_bytes([a, b]),
                ack: u16::from_le_bytes([c, d]),
                bytes: bytes.to_vec(),
            }),
            (ACK, &[a, b, c, d, e, f]) => Some(Frame::Ack {
                ack: u16::from_le_bytes([a, b]),
                received: u32::from_le_bytes([c, d, e, f]),
            }),
            (FAST, &[a, b, index, count, ref bytes @ ..]) if index < count => Some(Frame::Fast {
                id: u16::from_le_bytes([a, b]),
                index,
                count,
                bytes: bytes.to_vec(),
            }),
            (BYE, []) => Some(Frame::Bye),
            (REFUSE, []) => Some(Frame::Refuse),
            _ => None,
        }
    }
}

fn greeting(tag: u8, version: u8, room: u16) -> Vec<u8> {
    let [low, high] = room.to_le_bytes();
    let mut frame = vec![tag, version, low, high];
    frame.resize(frame.len().max(usize::from(room)), 0);
    frame
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn samples() -> Vec<Frame> {
        vec![
            Frame::Knock {
                version: 1,
                room: 182,
            },
            Frame::Open {
                version: 1,
                room: 512,
            },
            Frame::Data {
                seq: 65535,
                ack: 3,
                bytes: vec![1, 2, 3],
            },
            Frame::Ack {
                ack: 9,
                received: 0x8000_0001,
            },
            Frame::Fast {
                id: 7,
                index: 1,
                count: 2,
                bytes: vec![4],
            },
            Frame::Bye,
            Frame::Refuse,
        ]
    }

    #[test]
    fn every_frame_survives_a_round_trip() {
        for (tag, frame) in samples().into_iter().enumerate() {
            let bytes = frame.encode();
            assert_eq!(usize::from(bytes[0]), tag);
            assert_eq!(Frame::decode(&bytes), Some(frame));
        }
    }

    #[test]
    fn truncated_unknown_and_impossible_frames_are_ignored() {
        for frame in [&samples()[0], &samples()[3]] {
            let bytes = frame.encode();
            for length in 0..bytes.len() {
                assert_eq!(Frame::decode(&bytes[..length]), None);
            }
        }
        assert_eq!(Frame::decode(&[7]), None);
        assert_eq!(Frame::decode(&[2, 0, 0, 0, 0]), None);
        assert_eq!(Frame::decode(&[4, 0, 0, 0, 0]), None);
        assert_eq!(Frame::decode(&[4, 0, 0, 2, 2]), None);
    }

    #[test]
    fn a_greeting_cut_or_stretched_is_ignored() {
        let mut bytes = samples()[1].encode();
        assert_eq!(bytes.len(), 512);
        assert_eq!(Frame::decode(&bytes[..511]), None);
        bytes.push(0);
        assert_eq!(Frame::decode(&bytes), None);
    }

    proptest! {
        #[test]
        fn a_greeting_is_padded_to_the_size_it_announces(
            version in any::<u8>(),
            room in 4..600u16,
            opening in any::<bool>(),
        ) {
            let frame = if opening {
                Frame::Open { version, room }
            } else {
                Frame::Knock { version, room }
            };
            let bytes = frame.encode();
            prop_assert_eq!(bytes.len(), usize::from(room));
            prop_assert_eq!(Frame::decode(&bytes), Some(frame));
        }

        #[test]
        fn decoding_any_bytes_never_panics(bytes in proptest::collection::vec(any::<u8>(), 0..600)) {
            if let Some(frame) = Frame::decode(&bytes) {
                prop_assert_eq!(Frame::decode(&frame.encode()), Some(frame));
            }
        }
    }
}
