use crate::{Fx, FxVec2};
use serde::{Deserialize, Serialize};

const TURN: i64 = 1 << 16;
const QUARTER_TURN: u16 = 1 << 14;
const TABLE_STEP_BITS: u32 = 4;
const TABLE_LEN: usize = (QUARTER_TURN as usize >> TABLE_STEP_BITS) + 1;
const WORKING_BITS: u32 = 60;
const HALF_PI_WORKING: i128 = 1_811_004_864_519_280_711;
const TAYLOR_TERMS: i128 = 14;

const fn sine_at_table_index(index: usize) -> i32 {
    let x = HALF_PI_WORKING * index as i128 / (TABLE_LEN as i128 - 1);
    let x_squared = (x * x) >> WORKING_BITS;
    let mut term = x;
    let mut sum = x;
    let mut k: i128 = 1;
    while k <= TAYLOR_TERMS {
        term = -((term * x_squared) >> WORKING_BITS) / ((2 * k) * (2 * k + 1));
        sum += term;
        k += 1;
    }
    let rounding = 1i128 << (WORKING_BITS - Fx::FRAC_BITS - 1);
    ((sum + rounding) >> (WORKING_BITS - Fx::FRAC_BITS)) as i32
}

const fn build_quarter_wave() -> [i32; TABLE_LEN] {
    let mut table = [0; TABLE_LEN];
    let mut index = 0;
    while index < TABLE_LEN {
        table[index] = sine_at_table_index(index);
        index += 1;
    }
    table
}

static QUARTER_WAVE: [i32; TABLE_LEN] = build_quarter_wave();

fn quarter_wave_sine(offset: u16) -> i32 {
    let index = (offset >> TABLE_STEP_BITS) as usize;
    let fraction = (offset & ((1 << TABLE_STEP_BITS) - 1)) as i32;
    let low = QUARTER_WAVE[index];
    let high = QUARTER_WAVE[(index + 1).min(TABLE_LEN - 1)];
    low + (((high - low) * fraction) >> TABLE_STEP_BITS)
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Angle(pub u16);

impl Angle {
    pub const RIGHT: Angle = Angle(0);
    pub const UP: Angle = Angle(16384);
    pub const LEFT: Angle = Angle(32768);
    pub const DOWN: Angle = Angle(49152);

    pub fn from_degrees(deg: i32) -> Angle {
        Angle::from_fraction(deg as i64, 360)
    }

    pub fn from_tenths(tenths: i32) -> Angle {
        Angle::from_fraction(tenths as i64, 3600)
    }

    fn from_fraction(parts: i64, whole: i64) -> Angle {
        let scaled = parts * TURN;
        let rounded = if scaled >= 0 {
            (scaled * 2 + whole) / (2 * whole)
        } else {
            -((-scaled * 2 + whole) / (2 * whole))
        };
        Angle(rounded.rem_euclid(TURN) as u16)
    }

    pub fn to_degrees(self) -> i32 {
        let degrees = (self.0 as i64 * 720 + TURN) / (2 * TURN);
        (degrees % 360) as i32
    }

    pub fn sin(self) -> Fx {
        let offset = self.0 & (QUARTER_TURN - 1);
        let raw = match self.0 >> 14 {
            0 => quarter_wave_sine(offset),
            1 => quarter_wave_sine(QUARTER_TURN - offset),
            2 => -quarter_wave_sine(offset),
            _ => -quarter_wave_sine(QUARTER_TURN - offset),
        };
        Fx::from_raw(raw)
    }

    pub fn cos(self) -> Fx {
        Angle(self.0.wrapping_add(QUARTER_TURN)).sin()
    }

    pub fn dir(self) -> FxVec2 {
        FxVec2::new(self.cos(), -self.sin())
    }

    pub fn mirrored(self) -> Angle {
        Angle(Angle::LEFT.0.wrapping_sub(self.0))
    }

    pub fn wrapping_add(self, delta: i32) -> Angle {
        Angle((self.0 as i64 + delta as i64).rem_euclid(TURN) as u16)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Fx, FxVec2};

    #[test]
    fn cardinal_directions_are_exact() {
        assert_eq!(Angle::RIGHT.dir(), FxVec2::new(Fx::ONE, Fx::ZERO));
        assert_eq!(Angle::UP.dir(), FxVec2::new(Fx::ZERO, -Fx::ONE));
        assert_eq!(Angle::LEFT.dir(), FxVec2::new(-Fx::ONE, Fx::ZERO));
        assert_eq!(Angle::DOWN.dir(), FxVec2::new(Fx::ZERO, Fx::ONE));
    }

    #[test]
    fn unit_circle() {
        for a in (0..=u16::MAX).step_by(97) {
            let s = Angle(a).sin().raw() as i64;
            let c = Angle(a).cos().raw() as i64;
            assert!((((s * s + c * c) >> 16) - 65536).abs() <= 131);
        }
    }

    #[test]
    fn tenths_of_a_degree() {
        for degrees in -720..=720 {
            assert_eq!(
                Angle::from_tenths(degrees * 10),
                Angle::from_degrees(degrees)
            );
        }
        assert_eq!(Angle::from_tenths(1), Angle(18));
        assert_eq!(Angle::from_tenths(-1), Angle(65518));
        assert!(Angle::from_tenths(451).sin() > Angle::from_tenths(450).sin());
    }

    #[test]
    fn degrees() {
        assert_eq!(Angle::from_degrees(90), Angle::UP);
        assert_eq!(Angle::from_degrees(-90), Angle::DOWN);
        assert_eq!(Angle::from_degrees(450), Angle::UP);
        assert!((Angle::from_degrees(45).sin().raw() - 46341).abs() <= 40);
        assert_eq!(Angle::from_degrees(30).to_degrees(), 30);
        assert_eq!(Angle::from_degrees(60).mirrored(), Angle::from_degrees(120));
    }
}
