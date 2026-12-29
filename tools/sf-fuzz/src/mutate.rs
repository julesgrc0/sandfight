pub const MAX_INPUT: usize = 1 << 20;

const SPECIAL_BYTES: [u8; 5] = [0, 1, 0x7f, 0x80, 0xff];
const EXTREME_VARINTS: [&[u8]; 6] = [
    &[0xff, 0xff, 0xff, 0xff, 0x0f],
    &[0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x01],
    &[0x80, 0x80, 0x80, 0x80, 0x08],
    &[0xff, 0xff, 0xff, 0x7f],
    &[0xff, 0xff, 0x03],
    &[0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x01],
];

pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed ^ 0x9e37_79b9_7f4a_7c15)
    }

    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        mixed ^ (mixed >> 31)
    }

    pub fn below(&mut self, bound: usize) -> usize {
        if bound == 0 {
            0
        } else {
            (self.next() % bound as u64) as usize
        }
    }

    pub fn byte(&mut self) -> u8 {
        self.next() as u8
    }
}

pub fn fingerprint(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

fn pick_range(rng: &mut Rng, length: usize) -> std::ops::Range<usize> {
    let start = rng.below(length);
    let reach = if rng.below(8) == 0 { length } else { 16 };
    let size = 1 + rng.below(reach.min(length - start));
    start..start + size
}

fn apply(rng: &mut Rng, data: &mut Vec<u8>, corpus: &[Vec<u8>]) {
    if data.is_empty() {
        let size = 1 + rng.below(16);
        data.extend((0..size).map(|_| rng.byte()));
        return;
    }
    let length = data.len();
    match rng.below(9) {
        0 => {
            let at = rng.below(length);
            data[at] ^= 1 << rng.below(8);
        }
        1 => {
            let at = rng.below(length);
            data[at] = SPECIAL_BYTES[rng.below(SPECIAL_BYTES.len())];
        }
        2 => {
            data.drain(pick_range(rng, length));
        }
        3 => {
            let range = pick_range(rng, length);
            let copy = data[range.clone()].to_vec();
            data.splice(range.end..range.end, copy);
        }
        4 => {
            let at = rng.below(length + 1);
            let size = 1 + rng.below(16);
            let fresh: Vec<u8> = (0..size).map(|_| rng.byte()).collect();
            data.splice(at..at, fresh);
        }
        5 => {
            let keep = rng.below(length);
            data.truncate(keep);
        }
        6 => {
            let donor = &corpus[rng.below(corpus.len().max(1)) % corpus.len().max(1)];
            if donor.is_empty() {
                return;
            }
            let range = pick_range(rng, donor.len());
            let piece = donor[range].to_vec();
            let at = rng.below(length + 1);
            if rng.below(2) == 0 {
                data.splice(at..at, piece);
            } else {
                let end = (at + piece.len()).min(length);
                data.splice(at..end, piece);
            }
        }
        7 => {
            let at = rng.below(length);
            let varint = EXTREME_VARINTS[rng.below(EXTREME_VARINTS.len())];
            if rng.below(2) == 0 {
                data.splice(at..at, varint.iter().copied());
            } else {
                let end = (at + varint.len()).min(length);
                data.splice(at..end, varint.iter().copied());
            }
        }
        _ => {
            let width = [2, 4, 8][rng.below(3)];
            let at = rng.below(length);
            let end = (at + width).min(length);
            let value = [0u64, 1, u64::MAX, u64::MAX / 2, 1 << 31, 1 << 32][rng.below(6)];
            let bytes = value.to_le_bytes();
            data.splice(at..end, bytes[..width].iter().copied());
        }
    }
}

pub fn mutate(rng: &mut Rng, base: &[u8], corpus: &[Vec<u8>]) -> Vec<u8> {
    let mut data = base.to_vec();
    for _ in 0..=rng.below(3) {
        apply(rng, &mut data, corpus);
    }
    data.truncate(MAX_INPUT);
    data
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mutation_is_deterministic_and_bounded() {
        let corpus = vec![vec![1, 2, 3, 4, 5, 6, 7, 8], vec![9; 40]];
        let mut first = Rng::new(7);
        let mut second = Rng::new(7);
        for _ in 0..500 {
            let a = mutate(&mut first, &corpus[0], &corpus);
            let b = mutate(&mut second, &corpus[0], &corpus);
            assert_eq!(a, b);
            assert!(a.len() <= MAX_INPUT);
        }
    }

    #[test]
    fn mutation_of_nothing_still_produces_bytes() {
        let mut rng = Rng::new(3);
        let mut grew = false;
        for _ in 0..50 {
            grew |= !mutate(&mut rng, &[], &[vec![]]).is_empty();
        }
        assert!(grew);
    }

    #[test]
    fn mutations_reach_every_special_byte() {
        let corpus = vec![vec![42; 64]];
        let mut rng = Rng::new(11);
        let mut seen = [false; 5];
        for _ in 0..4000 {
            for byte in mutate(&mut rng, &corpus[0], &corpus) {
                if let Some(slot) = SPECIAL_BYTES.iter().position(|special| *special == byte) {
                    seen[slot] = true;
                }
            }
        }
        assert!(seen.iter().all(|found| *found));
    }
}
