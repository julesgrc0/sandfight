use sf_core::hash32;

pub const ONE: i32 = 1 << 16;
const FRAC_MASK: i32 = ONE - 1;
const DIAGONAL: i32 = 46_341;
const SQRT2: i32 = 92_682;
const GRADIENT_SALT_1D: u32 = 0x1D;
const OCTAVE_SALT: u32 = 0x51;
const GRADIENTS_2D: [(i32, i32); 8] = [
    (ONE, 0),
    (-ONE, 0),
    (0, ONE),
    (0, -ONE),
    (DIAGONAL, DIAGONAL),
    (-DIAGONAL, DIAGONAL),
    (DIAGONAL, -DIAGONAL),
    (-DIAGONAL, -DIAGONAL),
];

pub fn fold_seed(seed: u64) -> u32 {
    (seed ^ (seed >> 32)) as u32
}

fn mul(a: i32, b: i32) -> i32 {
    ((i64::from(a) * i64::from(b)) >> 16) as i32
}

pub fn fade(t: i32) -> i32 {
    let t = i64::from(t);
    let one = i64::from(ONE);
    let squared = (t * t) >> 16;
    let cubed = (squared * t) >> 16;
    let ramp = ((t * (6 * t - 15 * one)) >> 16) + 10 * one;
    ((cubed * ramp) >> 16) as i32
}

fn lerp(a: i32, b: i32, t: i32) -> i32 {
    a + mul(b - a, t)
}

fn gradient_1d(seed: u32, cell: i32) -> i32 {
    let hash = hash32(seed, cell as u32, GRADIENT_SALT_1D);
    ((hash & 0xFFFF) as i32 - 0x8000) * 2
}

fn gradient_index(seed: u32, cell_x: i32, cell_y: i32) -> usize {
    (hash32(seed, cell_x as u32, cell_y as u32) & 7) as usize
}

pub fn noise1(seed: u32, x: i32) -> i32 {
    let cell = x >> 16;
    let fraction = x & FRAC_MASK;
    let left = mul(gradient_1d(seed, cell), fraction);
    let right = mul(gradient_1d(seed, cell + 1), fraction - ONE);
    (lerp(left, right, fade(fraction)) * 2).clamp(-ONE, ONE)
}

pub fn noise2(seed: u32, x: i32, y: i32) -> i32 {
    let (cell_x, cell_y) = (x >> 16, y >> 16);
    let (fx, fy) = (x & FRAC_MASK, y & FRAC_MASK);
    let corner = |dx: i32, dy: i32| {
        let (gx, gy) = GRADIENTS_2D[gradient_index(seed, cell_x + dx, cell_y + dy)];
        mul(gx, fx - dx * ONE) + mul(gy, fy - dy * ONE)
    };
    let (u, v) = (fade(fx), fade(fy));
    let top = lerp(corner(0, 0), corner(1, 0), u);
    let bottom = lerp(corner(0, 1), corner(1, 1), u);
    mul(lerp(top, bottom, v), SQRT2).clamp(-ONE, ONE)
}

fn octave_seed(seed: u32, octave: u32) -> u32 {
    hash32(seed, octave, OCTAVE_SALT)
}

pub fn fbm1(seed: u32, x: i32, octaves: u32) -> i32 {
    let mut total = 0i64;
    let mut weight = 0i64;
    let mut amplitude = i64::from(ONE);
    for octave in 0..octaves.max(1) {
        let sample = noise1(octave_seed(seed, octave), x.wrapping_mul(1 << octave));
        total += i64::from(sample) * amplitude;
        weight += amplitude;
        amplitude >>= 1;
    }
    (total / weight) as i32
}

struct LatticeLayer {
    period: i32,
    columns: usize,
    gradients: Vec<u8>,
    ramp: Vec<i32>,
    eased: Vec<i32>,
}

impl LatticeLayer {
    fn new(seed: u32, period: i32, width: i32, height: i32) -> LatticeLayer {
        let period = period.max(2);
        let columns = (width / period + 2) as usize;
        let rows = (height / period + 2) as usize;
        let mut gradients = Vec::with_capacity(columns * rows);
        for row in 0..rows {
            for column in 0..columns {
                gradients.push(gradient_index(seed, column as i32, row as i32) as u8);
            }
        }
        let ramp: Vec<i32> = (0..period).map(|step| step * ONE / period).collect();
        let eased = ramp.iter().map(|&fraction| fade(fraction)).collect();
        LatticeLayer {
            period,
            columns,
            gradients,
            ramp,
            eased,
        }
    }

    fn sample(&self, x: i32, y: i32) -> i32 {
        let (cell_x, step_x) = ((x / self.period) as usize, (x % self.period) as usize);
        let (cell_y, step_y) = ((y / self.period) as usize, (y % self.period) as usize);
        let (fx, fy) = (self.ramp[step_x], self.ramp[step_y]);
        let corner = |dx: usize, dy: usize| {
            let index = (cell_y + dy) * self.columns + cell_x + dx;
            let (gx, gy) = GRADIENTS_2D[usize::from(self.gradients[index])];
            mul(gx, fx - dx as i32 * ONE) + mul(gy, fy - dy as i32 * ONE)
        };
        let top = lerp(corner(0, 0), corner(1, 0), self.eased[step_x]);
        let bottom = lerp(corner(0, 1), corner(1, 1), self.eased[step_x]);
        mul(lerp(top, bottom, self.eased[step_y]), SQRT2).clamp(-ONE, ONE)
    }
}

pub struct Fbm2 {
    layers: Vec<LatticeLayer>,
}

impl Fbm2 {
    pub fn new(seed: u32, base_period: i32, octaves: u32, width: i32, height: i32) -> Fbm2 {
        let layers = (0..octaves.max(1))
            .map(|octave| {
                LatticeLayer::new(
                    octave_seed(seed, octave),
                    base_period >> octave,
                    width,
                    height,
                )
            })
            .collect();
        Fbm2 { layers }
    }

    pub fn sample(&self, x: i32, y: i32) -> i32 {
        let mut total = 0i64;
        let mut weight = 0i64;
        let mut amplitude = i64::from(ONE);
        for layer in &self.layers {
            total += i64::from(layer.sample(x, y)) * amplitude;
            weight += amplitude;
            amplitude >>= 1;
        }
        (total / weight) as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SEED: u32 = 12_345;
    const STEP: i32 = ONE / 64;

    #[test]
    fn fade_rises_from_zero_to_one() {
        assert_eq!(fade(0), 0);
        assert_eq!(fade(ONE), ONE);
        assert_eq!(fade(ONE / 2), ONE / 2);
        let mut previous = 0;
        for t in (0..=ONE).step_by(256) {
            let value = fade(t);
            assert!(value + 2 >= previous);
            previous = value;
        }
    }

    #[test]
    fn noise1_is_deterministic_and_seeded() {
        let samples: Vec<i32> = (0..200).map(|i| noise1(SEED, i * 777)).collect();
        let again: Vec<i32> = (0..200).map(|i| noise1(SEED, i * 777)).collect();
        let other: Vec<i32> = (0..200).map(|i| noise1(SEED + 1, i * 777)).collect();
        assert_eq!(samples, again);
        assert_ne!(samples, other);
    }

    #[test]
    fn noise_vanishes_on_the_lattice() {
        for cell in -5..5 {
            assert_eq!(noise1(SEED, cell * ONE), 0);
            assert_eq!(noise2(SEED, cell * ONE, 3 * ONE), 0);
        }
    }

    #[test]
    fn outputs_stay_in_bounds() {
        for i in -2000..2000 {
            let x = i * 1237;
            let y = i * 911 - 40_000;
            assert!((-ONE..=ONE).contains(&noise1(SEED, x)));
            assert!((-ONE..=ONE).contains(&noise2(SEED, x, y)));
            assert!((-ONE..=ONE).contains(&fbm1(SEED, x, 5)));
        }
    }

    #[test]
    fn noise_reaches_both_signs_with_real_amplitude() {
        let samples: Vec<i32> = (0..4000)
            .map(|i| noise2(SEED, i * 3001, i * 1777))
            .collect();
        assert!(samples.iter().any(|&value| value > ONE / 4));
        assert!(samples.iter().any(|&value| value < -ONE / 4));
    }

    #[test]
    fn neighbouring_samples_are_close() {
        let bound = ONE / 8;
        for i in -500..500 {
            let x = i * 4099;
            assert!((noise1(SEED, x) - noise1(SEED, x + STEP)).abs() < bound);
            assert!((fbm1(SEED, x, 4) - fbm1(SEED, x + STEP, 4)).abs() < bound);
            let y = i * 2711;
            assert!((noise2(SEED, x, y) - noise2(SEED, x + STEP, y)).abs() < bound);
            assert!((noise2(SEED, x, y) - noise2(SEED, x, y + STEP)).abs() < bound);
        }
    }

    #[test]
    fn lattice_fbm_is_bounded_deterministic_and_continuous() {
        let field = Fbm2::new(SEED, 32, 3, 200, 120);
        let again = Fbm2::new(SEED, 32, 3, 200, 120);
        for y in 0..120 {
            for x in 0..199 {
                let value = field.sample(x, y);
                assert!((-ONE..=ONE).contains(&value));
                assert_eq!(value, again.sample(x, y));
                assert!((value - field.sample(x + 1, y)).abs() < ONE / 3);
            }
        }
    }

    #[test]
    fn noise1_golden() {
        let xs = [0, 1000, 20_000, 65_536, 98_304, 150_000, -30_000, 700_000];
        let expected = [0, -1756, -26_648, 0, -25_918, 11_004, 1866, -11_290];
        let actual: Vec<i32> = xs.iter().map(|&x| noise1(SEED, x)).collect();
        assert_eq!(actual, expected);
    }

    #[test]
    fn noise2_golden() {
        let points = [
            (0, 0),
            (1000, 2000),
            (20_000, 90_000),
            (65_536, 65_536),
            (98_304, 40_000),
            (150_000, 333_333),
            (-30_000, 70_000),
            (700_000, -90_000),
        ];
        let expected = [0, -1427, 25_929, 0, -8582, 14_915, -12_959, -26_605];
        let actual: Vec<i32> = points.iter().map(|&(x, y)| noise2(SEED, x, y)).collect();
        assert_eq!(actual, expected);
    }

    #[test]
    fn fbm_golden() {
        let xs = [0, 1000, 20_000, 98_304, 150_000, 700_000];
        let expected = [0, -2265, 5364, -24_593, -3428, -336];
        let actual: Vec<i32> = xs.iter().map(|&x| fbm1(SEED, x, 4)).collect();
        assert_eq!(actual, expected);
        let field = Fbm2::new(SEED, 32, 2, 100, 100);
        let points = [(0, 0), (5, 7), (31, 32), (50, 50), (99, 99)];
        let grid: Vec<i32> = points.iter().map(|&(x, y)| field.sample(x, y)).collect();
        assert_eq!(grid, [0, -20_579, 8, 5318, -5118]);
    }
}
