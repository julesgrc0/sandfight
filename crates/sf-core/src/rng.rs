use serde::{Deserialize, Serialize};

const SPLITMIX_INCREMENT: u64 = 0x9E37_79B9_7F4A_7C15;

fn lowbias32(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7FEB_352D);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846C_A68B);
    x ^ (x >> 16)
}

pub fn hash32(a: u32, b: u32, c: u32) -> u32 {
    lowbias32(lowbias32(lowbias32(a ^ 0x9E37_79B9) ^ b) ^ c)
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rng {
    state: u64,
}

impl Rng {
    pub const fn new(seed: u64) -> Rng {
        Rng { state: seed }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(SPLITMIX_INCREMENT);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    pub fn next_u32(&mut self) -> u32 {
        (self.next_u64() >> 32) as u32
    }

    pub fn range_i32(&mut self, lo: i32, hi: i32) -> i32 {
        if lo >= hi {
            return lo;
        }
        let span = (hi as i64 - lo as i64 + 1) as u64;
        (lo as i64 + (self.next_u64() % span) as i64) as i32
    }

    pub fn chance(&mut self, num: u32, den: u32) -> bool {
        den != 0 && self.next_u32() % den < num
    }

    pub fn fork(&mut self) -> Rng {
        Rng::new(self.next_u64())
    }

    pub fn state(&self) -> u64 {
        self.state
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splitmix_reference() {
        let mut rng = Rng::new(0);
        assert_eq!(rng.next_u64(), 0xE220_A839_7B1D_CDAF);
        assert_eq!(rng.next_u64(), 0x6E78_9E6A_A1B9_65F4);
        assert_eq!(rng.next_u64(), 0x06C4_5D18_8009_454F);
    }

    #[test]
    fn hash32_golden() {
        assert_eq!(hash32(1, 2, 3), 0xA6FD_E042);
        assert_eq!(hash32(0, 0, 0), 0x944F_B554);
    }

    #[test]
    fn hash32_is_uniform() {
        let mut buckets = [0u32; 16];
        for i in 0..16_000u32 {
            buckets[(hash32(i, 7, 9) % 16) as usize] += 1;
        }
        for count in buckets {
            assert!((850..=1150).contains(&count), "bucket count {count}");
        }
    }

    #[test]
    fn range_is_inclusive() {
        let mut rng = Rng::new(42);
        let mut seen = [false; 7];
        for _ in 0..10_000 {
            let v = rng.range_i32(-3, 3);
            assert!((-3..=3).contains(&v));
            seen[(v + 3) as usize] = true;
        }
        assert!(seen.iter().all(|&hit| hit));
        assert_eq!(rng.range_i32(5, 5), 5);
        assert_eq!(rng.range_i32(9, 2), 9);
    }
}
