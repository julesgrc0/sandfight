use sf_net::{RadioCommand, RadioEvent};

const LENGTH_SIZE: usize = 4;

fn put_bytes(out: &mut Vec<u8>, bytes: &[u8]) {
    let length = u16::try_from(bytes.len()).unwrap_or(u16::MAX);
    out.extend_from_slice(&length.to_le_bytes());
    out.extend_from_slice(&bytes[..usize::from(length)]);
}

pub fn encode_command(command: &RadioCommand) -> Vec<u8> {
    let mut body = Vec::new();
    match command {
        RadioCommand::Host { card } => {
            body.push(0);
            put_bytes(&mut body, card);
        }
        RadioCommand::StopHosting => body.push(1),
        RadioCommand::Scan => body.push(2),
        RadioCommand::StopScan => body.push(3),
        RadioCommand::Connect { link, place } => {
            body.push(4);
            body.extend_from_slice(&link.to_le_bytes());
            put_bytes(&mut body, place.as_bytes());
        }
        RadioCommand::Send { link, frame } => {
            body.push(5);
            body.extend_from_slice(&link.to_le_bytes());
            put_bytes(&mut body, frame);
        }
        RadioCommand::Close { link } => {
            body.push(6);
            body.extend_from_slice(&link.to_le_bytes());
        }
    }
    let mut record = (body.len() as u32).to_le_bytes().to_vec();
    record.append(&mut body);
    record
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, length: usize) -> Option<&'a [u8]> {
        let (taken, rest) = self.0.split_at_checked(length)?;
        self.0 = rest;
        Some(taken)
    }

    fn array<const N: usize>(&mut self) -> Option<[u8; N]> {
        self.take(N)?.try_into().ok()
    }

    fn short(&mut self) -> Option<u16> {
        self.array().map(u16::from_le_bytes)
    }

    fn link(&mut self) -> Option<u32> {
        self.array().map(u32::from_le_bytes)
    }

    fn bytes(&mut self) -> Option<Vec<u8>> {
        let length = self.short()?;
        self.take(usize::from(length)).map(<[u8]>::to_vec)
    }

    fn text(&mut self) -> Option<String> {
        String::from_utf8(self.bytes()?).ok()
    }

    fn record(&mut self) -> Option<Reader<'a>> {
        let length = u32::from_le_bytes(self.array::<LENGTH_SIZE>()?);
        self.take(usize::try_from(length).ok()?).map(Reader)
    }

    fn event(&mut self) -> Option<RadioEvent> {
        let [kind] = self.array()?;
        Some(match kind {
            0 => RadioEvent::Seen {
                place: self.text()?,
            },
            1 => RadioEvent::Found {
                place: self.text()?,
                card: self.bytes()?,
            },
            2 => RadioEvent::Opened {
                link: self.link()?,
                room: usize::from(self.short()?),
            },
            3 => RadioEvent::Frame {
                link: self.link()?,
                frame: self.bytes()?,
            },
            4 => RadioEvent::Full { link: self.link()? },
            5 => RadioEvent::Closed { link: self.link()? },
            6 => RadioEvent::Failed(self.text()?),
            _ => return None,
        })
    }
}

pub fn decode_events(bytes: &[u8]) -> Vec<RadioEvent> {
    let mut reader = Reader(bytes);
    std::iter::from_fn(|| reader.record())
        .filter_map(|mut record| record.event())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_command_matches_the_bytes_kotlin_reads() {
        let vectors: [(RadioCommand, &[u8]); 7] = [
            (
                RadioCommand::Host {
                    card: vec![1, b'Z', b'o'],
                },
                &[6, 0, 0, 0, 0, 3, 0, 1, 0x5a, 0x6f],
            ),
            (RadioCommand::StopHosting, &[1, 0, 0, 0, 1]),
            (RadioCommand::Scan, &[1, 0, 0, 0, 2]),
            (RadioCommand::StopScan, &[1, 0, 0, 0, 3]),
            (
                RadioCommand::Connect {
                    link: 0x0102_0304,
                    place: "é".to_string(),
                },
                &[9, 0, 0, 0, 4, 4, 3, 2, 1, 2, 0, 0xc3, 0xa9],
            ),
            (
                RadioCommand::Send {
                    link: 1,
                    frame: vec![0, 255],
                },
                &[9, 0, 0, 0, 5, 1, 0, 0, 0, 2, 0, 0, 255],
            ),
            (
                RadioCommand::Close { link: 7 },
                &[5, 0, 0, 0, 6, 7, 0, 0, 0],
            ),
        ];
        for (command, bytes) in vectors {
            assert_eq!(encode_command(&command), bytes, "{command:?}");
        }
    }

    const EVENTS: [&[u8]; 7] = [
        &[4, 0, 0, 0, 0, 1, 0, 0x61],
        &[8, 0, 0, 0, 1, 1, 0, 0x61, 2, 0, 1, 0x42],
        &[7, 0, 0, 0, 2, 2, 0, 0, 0, 0, 2],
        &[8, 0, 0, 0, 3, 2, 0, 0, 0, 1, 0, 9],
        &[5, 0, 0, 0, 4, 1, 0, 0, 0],
        &[5, 0, 0, 0, 5, 255, 255, 255, 255],
        &[5, 0, 0, 0, 6, 2, 0, 0xc3, 0xa9],
    ];

    fn expected() -> [RadioEvent; 7] {
        let place = || "a".to_string();
        [
            RadioEvent::Seen { place: place() },
            RadioEvent::Found {
                place: place(),
                card: vec![1, 0x42],
            },
            RadioEvent::Opened { link: 2, room: 512 },
            RadioEvent::Frame {
                link: 2,
                frame: vec![9],
            },
            RadioEvent::Full { link: 1 },
            RadioEvent::Closed { link: u32::MAX },
            RadioEvent::Failed("é".to_string()),
        ]
    }

    #[test]
    fn every_event_written_by_kotlin_is_read_back() {
        assert_eq!(decode_events(&EVENTS.concat()), expected());
        assert_eq!(decode_events(&[]), []);
    }

    #[test]
    fn damaged_records_are_skipped_without_panic() {
        let whole = EVENTS.concat();
        for length in 0..whole.len() {
            assert!(decode_events(&whole[..length]).len() < EVENTS.len());
        }
        let mut bytes = vec![1, 0, 0, 0, 99, 0, 0, 0, 0, 2, 0, 0, 0, 4, 1];
        bytes.extend_from_slice(EVENTS[0]);
        assert_eq!(decode_events(&bytes), expected()[..1]);
        assert_eq!(decode_events(&[255, 255, 255, 255, 4]), []);
    }
}
