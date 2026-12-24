const FNV_OFFSET_BASIS: u64 = 0xCBF2_9CE4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01B3;
const WORD_BYTES: u32 = 8;

fn absorb(state: u64, word: u64) -> u64 {
    (state ^ word).wrapping_mul(FNV_PRIME)
}

fn finalize(state: u64) -> u64 {
    let mut z = state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

#[derive(Clone, Debug)]
pub struct StateHasher {
    state: u64,
    pending_word: u64,
    pending_bytes: u32,
}

impl StateHasher {
    pub fn new() -> StateHasher {
        StateHasher {
            state: FNV_OFFSET_BASIS,
            pending_word: 0,
            pending_bytes: 0,
        }
    }

    pub fn write_u8(&mut self, v: u8) {
        self.pending_word |= (v as u64) << (8 * self.pending_bytes);
        self.pending_bytes += 1;
        if self.pending_bytes == WORD_BYTES {
            self.state = absorb(self.state, self.pending_word);
            self.pending_word = 0;
            self.pending_bytes = 0;
        }
    }

    pub fn write_u16(&mut self, v: u16) {
        self.write_bytes(&v.to_le_bytes());
    }

    pub fn write_u32(&mut self, v: u32) {
        self.write_bytes(&v.to_le_bytes());
    }

    #[inline]
    pub fn write_u64(&mut self, v: u64) {
        if self.pending_bytes == 0 {
            self.state = absorb(self.state, v);
        } else {
            self.write_bytes(&v.to_le_bytes());
        }
    }

    pub fn write_i32(&mut self, v: i32) {
        self.write_bytes(&v.to_le_bytes());
    }

    pub fn write_bytes(&mut self, bytes: &[u8]) {
        if self.pending_bytes != 0 {
            for &byte in bytes {
                self.write_u8(byte);
            }
            return;
        }
        let (words, rest) = bytes.as_chunks::<8>();
        for &word in words {
            self.state = absorb(self.state, u64::from_le_bytes(word));
        }
        for &byte in rest {
            self.write_u8(byte);
        }
    }

    pub fn finish(&self) -> u64 {
        let state = if self.pending_bytes == 0 {
            self.state
        } else {
            let length_tag = (self.pending_bytes as u64) << 56;
            absorb(self.state, self.pending_word | length_tag)
        };
        finalize(state)
    }
}

impl Default for StateHasher {
    fn default() -> StateHasher {
        StateHasher::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hash_of(chunks: &[&[u8]]) -> u64 {
        let mut hasher = StateHasher::new();
        for chunk in chunks {
            hasher.write_bytes(chunk);
        }
        hasher.finish()
    }

    #[test]
    fn hasher_is_order_sensitive() {
        assert_ne!(hash_of(&[&[1, 2]]), hash_of(&[&[2, 1]]));
        assert_eq!(hash_of(&[&[1, 2]]), hash_of(&[&[1, 2]]));
        assert_eq!(hash_of(&[b"sandfight"]), hash_of(&[b"sand", b"fight"]));
        assert_eq!(hash_of(&[b"sandfight"]), 0xEBA3_6C0E_C079_2BED);
        assert_ne!(hash_of(&[&[1]]), hash_of(&[&[1, 0]]));
    }

    #[test]
    fn typed_writes_are_little_endian_bytes() {
        let mut typed = StateHasher::new();
        typed.write_u8(1);
        typed.write_u16(0x0302);
        typed.write_u32(0x0706_0504);
        typed.write_i32(-1);
        typed.write_u64(0x0807_0605_0403_0201);
        assert_eq!(
            typed.finish(),
            hash_of(&[&[
                1, 2, 3, 4, 5, 6, 7, 255, 255, 255, 255, 1, 2, 3, 4, 5, 6, 7, 8
            ]])
        );
    }

    #[test]
    fn default_equals_new() {
        assert_eq!(StateHasher::default().finish(), StateHasher::new().finish());
    }

    #[test]
    fn bulk_writes_match_byte_by_byte_writes_at_every_offset() {
        let bytes: Vec<u8> = (0..64u32).map(|index| (index * 37 % 251) as u8).collect();
        for offset in 0..9 {
            for length in 0..=40 {
                let (mut bulk, mut single) = (StateHasher::new(), StateHasher::new());
                for &byte in &bytes[..offset] {
                    bulk.write_u8(byte);
                    single.write_u8(byte);
                }
                bulk.write_bytes(&bytes[offset..offset + length]);
                for &byte in &bytes[offset..offset + length] {
                    single.write_u8(byte);
                }
                assert_eq!(bulk.finish(), single.finish(), "{offset} {length}");
            }
        }
    }

    #[test]
    fn word_writes_match_byte_writes_at_every_offset() {
        let word = 0x8877_6655_4433_2211u64;
        for offset in 0..9 {
            let (mut whole, mut single) = (StateHasher::new(), StateHasher::new());
            for byte in 0..offset {
                whole.write_u8(byte);
                single.write_u8(byte);
            }
            whole.write_u64(word);
            for byte in word.to_le_bytes() {
                single.write_u8(byte);
            }
            assert_eq!(whole.finish(), single.finish(), "{offset}");
        }
    }
}
