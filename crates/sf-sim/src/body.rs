use crate::{Material, MaterialKind, World};
use sf_core::IRect;

impl World {
    pub fn stamp_body(&mut self, rect: IRect) -> u32 {
        let rect = rect.intersect(&self.bounds());
        let mut stamped = 0;
        for y in rect.min_y..=rect.max_y {
            for x in rect.min_x..=rect.max_x {
                let kind = self.material(x, y).kind();
                if matches!(
                    kind,
                    MaterialKind::Empty | MaterialKind::Gas | MaterialKind::Fire
                ) {
                    self.place(x, y, Material::Body);
                    self.bodies.push((x, y));
                    stamped += 1;
                }
            }
        }
        stamped
    }

    pub fn clear_bodies(&mut self) {
        for (x, y) in std::mem::take(&mut self.bodies) {
            if self.material(x, y) == Material::Body {
                self.place(x, y, Material::Empty);
            }
        }
    }
}
