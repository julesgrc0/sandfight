use crate::Fx;
use serde::{Deserialize, Serialize};
use std::ops::{Add, AddAssign, Neg, Sub, SubAssign};

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FxVec2 {
    pub x: Fx,
    pub y: Fx,
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct IVec2 {
    pub x: i32,
    pub y: i32,
}

impl FxVec2 {
    pub const ZERO: FxVec2 = FxVec2::new(Fx::ZERO, Fx::ZERO);

    pub const fn new(x: Fx, y: Fx) -> FxVec2 {
        FxVec2 { x, y }
    }

    pub const fn from_ints(x: i32, y: i32) -> FxVec2 {
        FxVec2::new(Fx::from_int(x), Fx::from_int(y))
    }

    pub fn length(self) -> Fx {
        let x = self.x.raw() as i64;
        let y = self.y.raw() as i64;
        let squared_length = (x * x) as u64 + (y * y) as u64;
        Fx::from_raw(squared_length.isqrt().min(i32::MAX as u64) as i32)
    }

    pub fn normalized(self) -> FxVec2 {
        let length = self.length();
        if length == Fx::ZERO {
            return FxVec2::ZERO;
        }
        FxVec2::new(self.x / length, self.y / length)
    }

    pub fn scale(self, k: Fx) -> FxVec2 {
        FxVec2::new(self.x * k, self.y * k)
    }

    pub fn dot(self, other: FxVec2) -> Fx {
        self.x * other.x + self.y * other.y
    }

    pub fn floor(self) -> IVec2 {
        IVec2 {
            x: self.x.floor(),
            y: self.y.floor(),
        }
    }
}

impl Add for FxVec2 {
    type Output = FxVec2;
    fn add(self, rhs: FxVec2) -> FxVec2 {
        FxVec2::new(self.x + rhs.x, self.y + rhs.y)
    }
}

impl Sub for FxVec2 {
    type Output = FxVec2;
    fn sub(self, rhs: FxVec2) -> FxVec2 {
        FxVec2::new(self.x - rhs.x, self.y - rhs.y)
    }
}

impl Neg for FxVec2 {
    type Output = FxVec2;
    fn neg(self) -> FxVec2 {
        FxVec2::new(-self.x, -self.y)
    }
}

impl AddAssign for FxVec2 {
    fn add_assign(&mut self, rhs: FxVec2) {
        *self = *self + rhs;
    }
}

impl SubAssign for FxVec2 {
    fn sub_assign(&mut self, rhs: FxVec2) {
        *self = *self - rhs;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Fx;

    #[test]
    fn length_saturates_without_overflow() {
        assert_eq!(FxVec2::new(Fx::MIN, Fx::MIN).length(), Fx::MAX);
        assert_eq!(FxVec2::new(Fx::MAX, Fx::MAX).length(), Fx::MAX);
    }

    #[test]
    fn vector_length() {
        assert_eq!(FxVec2::from_ints(3, 4).length(), Fx::from_int(5));
        assert_eq!(FxVec2::from_ints(600, 800).length(), Fx::from_int(1000));
        assert_eq!(FxVec2::ZERO.normalized(), FxVec2::ZERO);
        assert_eq!(
            FxVec2::new(Fx::from_ratio(-1, 2), Fx::from_ratio(3, 2)).floor(),
            IVec2 { x: -1, y: 1 }
        );
    }
}
