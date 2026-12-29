use crate::{Material, MaterialKind, World};
use sf_core::IRect;

impl World {
    pub fn is_blocking(&self, x: i32, y: i32) -> bool {
        !self.in_bounds(x, y)
            || self.material(x, y) == Material::Body
            || matches!(
                self.material(x, y).kind(),
                MaterialKind::Static | MaterialKind::Powder
            )
    }

    pub fn rect_blocked(&self, rect: IRect) -> bool {
        if rect.is_empty() {
            return false;
        }
        let inside = rect.intersect(&self.bounds());
        if inside != rect {
            return true;
        }
        (rect.min_y..=rect.max_y).any(|y| (rect.min_x..=rect.max_x).any(|x| self.is_blocking(x, y)))
    }

    pub fn count_in_rect(&self, rect: IRect, pred: impl Fn(Material) -> bool) -> u32 {
        let rect = rect.intersect(&self.bounds());
        let mut count = 0;
        for y in rect.min_y..=rect.max_y {
            for x in rect.min_x..=rect.max_x {
                if pred(self.material(x, y)) {
                    count += 1;
                }
            }
        }
        count
    }
}
