use serde::{Deserialize, Serialize};
use std::ops::{Add, AddAssign, Div, DivAssign, Mul, MulAssign, Neg, Sub, SubAssign};

#[derive(
    Copy, Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
pub struct Fx(i32);

const fn saturate(wide: i64) -> Fx {
    if wide > i32::MAX as i64 {
        Fx(i32::MAX)
    } else if wide < i32::MIN as i64 {
        Fx(i32::MIN)
    } else {
        Fx(wide as i32)
    }
}

const fn to_wide_fraction(raw: i32) -> i64 {
    (raw as i64) << Fx::FRAC_BITS
}

const fn saturating_quotient(numerator: i64, denominator: i64) -> Fx {
    if denominator == 0 {
        if numerator > 0 {
            Fx::MAX
        } else if numerator < 0 {
            Fx::MIN
        } else {
            Fx::ZERO
        }
    } else {
        saturate(numerator / denominator)
    }
}

impl Fx {
    pub const FRAC_BITS: u32 = 16;
    pub const ZERO: Fx = Fx(0);
    pub const ONE: Fx = Fx(1 << Fx::FRAC_BITS);
    pub const HALF: Fx = Fx(1 << (Fx::FRAC_BITS - 1));
    pub const MAX: Fx = Fx(i32::MAX);
    pub const MIN: Fx = Fx(i32::MIN);

    pub const fn from_int(v: i32) -> Fx {
        saturate((v as i64) << Fx::FRAC_BITS)
    }

    pub const fn from_raw(raw: i32) -> Fx {
        Fx(raw)
    }

    pub const fn raw(self) -> i32 {
        self.0
    }

    pub const fn from_ratio(num: i32, den: i32) -> Fx {
        saturating_quotient(to_wide_fraction(num), den as i64)
    }

    pub fn floor(self) -> i32 {
        self.0 >> Fx::FRAC_BITS
    }

    pub fn round(self) -> i32 {
        let magnitude = (self.0 as i64).abs() + Fx::HALF.0 as i64;
        let rounded = (magnitude >> Fx::FRAC_BITS) as i32;
        if self.0 < 0 { -rounded } else { rounded }
    }

    pub fn abs(self) -> Fx {
        saturate((self.0 as i64).abs())
    }

    pub fn sqrt(self) -> Fx {
        if self.0 <= 0 {
            return Fx::ZERO;
        }
        let root = ((self.0 as u64) << Fx::FRAC_BITS).isqrt();
        Fx(root as i32)
    }

    pub fn min(self, other: Fx) -> Fx {
        Ord::min(self, other)
    }

    pub fn max(self, other: Fx) -> Fx {
        Ord::max(self, other)
    }

    pub fn clamp(self, lo: Fx, hi: Fx) -> Fx {
        Ord::clamp(self, lo, hi)
    }

    pub fn signum(self) -> i32 {
        self.0.signum()
    }

    pub fn to_f32(self) -> f32 {
        self.0 as f32 / (1u32 << Fx::FRAC_BITS) as f32
    }
}

impl Add for Fx {
    type Output = Fx;
    fn add(self, rhs: Fx) -> Fx {
        saturate(self.0 as i64 + rhs.0 as i64)
    }
}

impl Sub for Fx {
    type Output = Fx;
    fn sub(self, rhs: Fx) -> Fx {
        saturate(self.0 as i64 - rhs.0 as i64)
    }
}

impl Mul for Fx {
    type Output = Fx;
    fn mul(self, rhs: Fx) -> Fx {
        saturate((self.0 as i64 * rhs.0 as i64) >> Fx::FRAC_BITS)
    }
}

impl Div for Fx {
    type Output = Fx;
    fn div(self, rhs: Fx) -> Fx {
        saturating_quotient(to_wide_fraction(self.0), rhs.0 as i64)
    }
}

impl Mul<i32> for Fx {
    type Output = Fx;
    fn mul(self, rhs: i32) -> Fx {
        saturate(self.0 as i64 * rhs as i64)
    }
}

impl Div<i32> for Fx {
    type Output = Fx;
    fn div(self, rhs: i32) -> Fx {
        saturating_quotient(self.0 as i64, rhs as i64)
    }
}

impl Neg for Fx {
    type Output = Fx;
    fn neg(self) -> Fx {
        saturate(-(self.0 as i64))
    }
}

impl AddAssign for Fx {
    fn add_assign(&mut self, rhs: Fx) {
        *self = *self + rhs;
    }
}

impl SubAssign for Fx {
    fn sub_assign(&mut self, rhs: Fx) {
        *self = *self - rhs;
    }
}

impl MulAssign for Fx {
    fn mul_assign(&mut self, rhs: Fx) {
        *self = *self * rhs;
    }
}

impl DivAssign for Fx {
    fn div_assign(&mut self, rhs: Fx) {
        *self = *self / rhs;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn conversions() {
        assert_eq!(Fx::from_int(-7).floor(), -7);
        assert_eq!(Fx::from_ratio(3, 2).floor(), 1);
        assert_eq!(Fx::from_ratio(-3, 2).floor(), -2);
        assert_eq!(Fx::from_ratio(3, 2).round(), 2);
        assert_eq!(Fx::from_ratio(-3, 2).round(), -2);
        assert_eq!(Fx::from_ratio(12, 5).round(), 2);
        assert_eq!(Fx::ONE.raw(), 65536);
    }

    #[test]
    fn arithmetic() {
        assert_eq!(Fx::from_int(3) * Fx::HALF, Fx::from_ratio(3, 2));
        assert_eq!(Fx::from_int(7) / Fx::from_int(2), Fx::from_ratio(7, 2));
        assert_eq!(Fx::from_int(5) * 3, Fx::from_int(15));
        assert_eq!(-Fx::ONE + Fx::HALF, -Fx::HALF);
    }

    #[test]
    fn saturation() {
        assert_eq!(Fx::MAX + Fx::ONE, Fx::MAX);
        assert_eq!(Fx::MIN - Fx::ONE, Fx::MIN);
        assert_eq!(Fx::from_int(30000) * Fx::from_int(30000), Fx::MAX);
        assert_eq!(Fx::ONE / Fx::ZERO, Fx::MAX);
        assert_eq!(-Fx::ONE / Fx::ZERO, Fx::MIN);
        assert_eq!(Fx::ZERO / Fx::ZERO, Fx::ZERO);
        assert_eq!(Fx::from_int(40000), Fx::MAX);
    }

    #[test]
    fn square_root() {
        assert_eq!(Fx::from_int(16).sqrt(), Fx::from_int(4));
        assert!((Fx::from_int(2).sqrt().raw() - 92682).abs() <= 1);
        assert_eq!(Fx::from_int(-4).sqrt(), Fx::ZERO);
    }

    proptest! {
        #[test]
        fn mul_matches_i64_reference(a in any::<i32>(), b in any::<i32>()) {
            let expected = ((a as i64 * b as i64) >> 16).clamp(i32::MIN as i64, i32::MAX as i64) as i32;
            prop_assert_eq!((Fx::from_raw(a) * Fx::from_raw(b)).raw(), expected);
        }
    }
}
