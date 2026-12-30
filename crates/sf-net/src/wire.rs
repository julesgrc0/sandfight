pub const MAX_PACKET: usize = 16_000;
pub const FRAGMENT_HEADER: usize = 9;
const MAX_DECOMPRESSED: usize = 64 * 1024 * 1024;
const MIN_COMPRESSIBLE: usize = 128;
const TAG_WHOLE: u8 = 0;
const TAG_FRAGMENT: u8 = 1;
const TAG_RAW: u8 = 0;
const TAG_LZ4: u8 = 1;
const LZ4_SIZE_PREFIX: usize = 4;

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum WireError {
    #[error("paquet vide")]
    Empty,
    #[error("type de paquet inconnu : {0}")]
    UnknownTag(u8),
    #[error("paquet tronqué")]
    Truncated,
    #[error("message trop grand : {0} octets")]
    TooLarge(usize),
    #[error("fragment inattendu")]
    BadFragment,
    #[error("décompression impossible")]
    Decompress,
}

pub struct Fragmenter {
    next_id: u32,
}

impl Fragmenter {
    pub fn new() -> Fragmenter {
        Fragmenter { next_id: 0 }
    }

    pub fn split(&mut self, payload: &[u8]) -> Vec<Vec<u8>> {
        if payload.len() < MAX_PACKET {
            let mut packet = Vec::with_capacity(payload.len() + 1);
            packet.push(TAG_WHOLE);
            packet.extend_from_slice(payload);
            return vec![packet];
        }
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1);
        let chunks: Vec<&[u8]> = payload.chunks(MAX_PACKET - FRAGMENT_HEADER).collect();
        let count = chunks.len() as u16;
        chunks
            .into_iter()
            .enumerate()
            .map(|(index, chunk)| {
                let mut packet = Vec::with_capacity(FRAGMENT_HEADER + chunk.len());
                packet.push(TAG_FRAGMENT);
                packet.extend_from_slice(&id.to_le_bytes());
                packet.extend_from_slice(&(index as u16).to_le_bytes());
                packet.extend_from_slice(&count.to_le_bytes());
                packet.extend_from_slice(chunk);
                packet
            })
            .collect()
    }
}

impl Default for Fragmenter {
    fn default() -> Self {
        Fragmenter::new()
    }
}

struct PartialMessage {
    id: u32,
    count: u16,
    next_index: u16,
    data: Vec<u8>,
}

pub struct Reassembler {
    max_message: usize,
    partial: Option<PartialMessage>,
}

impl Reassembler {
    pub fn new(max_message: usize) -> Reassembler {
        Reassembler {
            max_message,
            partial: None,
        }
    }

    pub fn push(&mut self, packet: &[u8]) -> Result<Option<Vec<u8>>, WireError> {
        let (&tag, body) = packet.split_first().ok_or(WireError::Empty)?;
        match tag {
            TAG_WHOLE => {
                self.partial = None;
                if body.len() > self.max_message {
                    return Err(WireError::TooLarge(body.len()));
                }
                Ok(Some(body.to_vec()))
            }
            TAG_FRAGMENT => self.push_fragment(packet),
            other => Err(WireError::UnknownTag(other)),
        }
    }

    fn push_fragment(&mut self, packet: &[u8]) -> Result<Option<Vec<u8>>, WireError> {
        if packet.len() < FRAGMENT_HEADER {
            return Err(WireError::Truncated);
        }
        let id = u32::from_le_bytes([packet[1], packet[2], packet[3], packet[4]]);
        let index = u16::from_le_bytes([packet[5], packet[6]]);
        let count = u16::from_le_bytes([packet[7], packet[8]]);
        let chunk = &packet[FRAGMENT_HEADER..];

        let mut message = if index == 0 {
            PartialMessage {
                id,
                count,
                next_index: 0,
                data: Vec::new(),
            }
        } else {
            self.partial.take().ok_or(WireError::BadFragment)?
        };
        let continues = message.id == id && message.count == count && message.next_index == index;
        if !continues || index >= count {
            self.partial = None;
            return Err(WireError::BadFragment);
        }

        message.data.extend_from_slice(chunk);
        if message.data.len() > self.max_message {
            self.partial = None;
            return Err(WireError::TooLarge(message.data.len()));
        }
        message.next_index += 1;
        if message.next_index == message.count {
            self.partial = None;
            return Ok(Some(message.data));
        }
        self.partial = Some(message);
        Ok(None)
    }
}

pub fn compress(payload: &[u8]) -> Vec<u8> {
    if payload.len() >= MIN_COMPRESSIBLE {
        let compressed = lz4_flex::compress_prepend_size(payload);
        if compressed.len() < payload.len() {
            let mut out = Vec::with_capacity(compressed.len() + 1);
            out.push(TAG_LZ4);
            out.extend_from_slice(&compressed);
            return out;
        }
    }
    let mut out = Vec::with_capacity(payload.len() + 1);
    out.push(TAG_RAW);
    out.extend_from_slice(payload);
    out
}

pub fn decompress(data: &[u8]) -> Result<Vec<u8>, WireError> {
    decompress_within(data, MAX_DECOMPRESSED)
}

pub fn decompress_within(data: &[u8], limit: usize) -> Result<Vec<u8>, WireError> {
    let (&tag, body) = data.split_first().ok_or(WireError::Empty)?;
    match tag {
        TAG_RAW if body.len() > limit => Err(WireError::TooLarge(body.len())),
        TAG_RAW => Ok(body.to_vec()),
        TAG_LZ4 => {
            let prefix = body.get(..LZ4_SIZE_PREFIX).ok_or(WireError::Truncated)?;
            let size = u32::from_le_bytes([prefix[0], prefix[1], prefix[2], prefix[3]]) as usize;
            if size > limit {
                return Err(WireError::TooLarge(size));
            }
            lz4_flex::decompress_size_prepended(body).map_err(|_| WireError::Decompress)
        }
        other => Err(WireError::UnknownTag(other)),
    }
}
