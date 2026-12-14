use serde::{Deserialize, Serialize};

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct IRect {
    pub min_x: i32,
    pub min_y: i32,
    pub max_x: i32,
    pub max_y: i32,
}

impl IRect {
    pub const EMPTY: IRect = IRect::new(i32::MAX, i32::MAX, i32::MIN, i32::MIN);

    pub const fn new(min_x: i32, min_y: i32, max_x: i32, max_y: i32) -> IRect {
        IRect {
            min_x,
            min_y,
            max_x,
            max_y,
        }
    }

    pub const fn from_pos_size(x: i32, y: i32, w: i32, h: i32) -> IRect {
        if w <= 0 || h <= 0 {
            return IRect::EMPTY;
        }
        IRect::new(x, y, x.saturating_add(w - 1), y.saturating_add(h - 1))
    }

    pub fn is_empty(&self) -> bool {
        self.min_x > self.max_x || self.min_y > self.max_y
    }

    pub fn width(&self) -> i32 {
        self.extent(self.min_x, self.max_x)
    }

    pub fn height(&self) -> i32 {
        self.extent(self.min_y, self.max_y)
    }

    pub fn area(&self) -> i64 {
        self.width() as i64 * self.height() as i64
    }

    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.min_x && x <= self.max_x && y >= self.min_y && y <= self.max_y
    }

    pub fn include(&mut self, x: i32, y: i32) {
        self.min_x = self.min_x.min(x);
        self.min_y = self.min_y.min(y);
        self.max_x = self.max_x.max(x);
        self.max_y = self.max_y.max(y);
    }

    pub fn union(&self, other: &IRect) -> IRect {
        if self.is_empty() {
            return *other;
        }
        if other.is_empty() {
            return *self;
        }
        IRect::new(
            self.min_x.min(other.min_x),
            self.min_y.min(other.min_y),
            self.max_x.max(other.max_x),
            self.max_y.max(other.max_y),
        )
    }

    pub fn intersect(&self, other: &IRect) -> IRect {
        let overlap = IRect::new(
            self.min_x.max(other.min_x),
            self.min_y.max(other.min_y),
            self.max_x.min(other.max_x),
            self.max_y.min(other.max_y),
        );
        if overlap.is_empty() {
            IRect::EMPTY
        } else {
            overlap
        }
    }

    pub fn expand(&self, n: i32) -> IRect {
        if self.is_empty() {
            return IRect::EMPTY;
        }
        IRect::new(
            self.min_x.saturating_sub(n),
            self.min_y.saturating_sub(n),
            self.max_x.saturating_add(n),
            self.max_y.saturating_add(n),
        )
    }

    fn extent(&self, min: i32, max: i32) -> i32 {
        if self.is_empty() {
            return 0;
        }
        (max as i64 - min as i64 + 1).min(i32::MAX as i64) as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rect_operations() {
        let r = IRect::new(1, 2, 6, 8);
        assert!(IRect::EMPTY.is_empty());
        assert_eq!(IRect::EMPTY.union(&r), r);
        assert_eq!(r.union(&IRect::EMPTY), r);
        assert!(
            IRect::new(0, 0, 3, 3)
                .intersect(&IRect::new(5, 5, 9, 9))
                .is_empty()
        );
        assert_eq!(IRect::from_pos_size(2, 3, 4, 5), IRect::new(2, 3, 5, 7));
        let mut grown = IRect::EMPTY;
        grown.include(4, 6);
        assert_eq!(grown, IRect::new(4, 6, 4, 6));
        assert_eq!((grown.width(), grown.height(), grown.area()), (1, 1, 1));
        assert_eq!(IRect::new(0, 0, 3, 3).expand(1), IRect::new(-1, -1, 4, 4));
        assert_eq!(IRect::EMPTY.expand(1), IRect::EMPTY);
        assert_eq!(IRect::new(2, 0, 2, 0).width(), 1);
        assert_eq!(IRect::EMPTY.area(), 0);
        assert!(r.contains(1, 8));
        assert!(!r.contains(7, 8));
    }
}
