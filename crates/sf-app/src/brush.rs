use sf_sim::Material;

pub const MIN_RADIUS: i32 = 0;
pub const MAX_RADIUS: i32 = 32;
pub const DEFAULT_RADIUS: i32 = 4;
pub const MIN_EXPLOSION_RADIUS: i32 = 4;
pub const MAX_EXPLOSION_RADIUS: i32 = 48;
pub const DEFAULT_EXPLOSION_RADIUS: i32 = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Paint(Material),
    Erase,
    Explode,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stroke {
    Line {
        from: (i32, i32),
        to: (i32, i32),
        radius: i32,
        mat: Material,
    },
    Explode {
        at: (i32, i32),
        radius: i32,
    },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BrushSize {
    Small,
    #[default]
    Medium,
    Large,
}

impl BrushSize {
    pub fn next(self) -> BrushSize {
        match self {
            BrushSize::Small => BrushSize::Medium,
            BrushSize::Medium => BrushSize::Large,
            BrushSize::Large => BrushSize::Small,
        }
    }

    pub fn radius(self) -> i32 {
        match self {
            BrushSize::Small => 2,
            BrushSize::Medium => 4,
            BrushSize::Large => 8,
        }
    }

    pub fn blast(self) -> i32 {
        match self {
            BrushSize::Small => 8,
            BrushSize::Medium => 12,
            BrushSize::Large => 18,
        }
    }

    pub fn dot(self) -> i32 {
        match self {
            BrushSize::Small => 4,
            BrushSize::Medium => 8,
            BrushSize::Large => 12,
        }
    }
}

pub struct Brush {
    pub tool: Tool,
    radius: i32,
    explosion_radius: i32,
    last_cell: Option<(i32, i32)>,
    lifted: bool,
}

impl Default for Brush {
    fn default() -> Self {
        Self::new()
    }
}

impl Brush {
    pub fn new() -> Self {
        Self {
            tool: Tool::Paint(Material::Sand),
            radius: DEFAULT_RADIUS,
            explosion_radius: DEFAULT_EXPLOSION_RADIUS,
            last_cell: None,
            lifted: false,
        }
    }

    pub fn radius(&self) -> i32 {
        self.radius
    }

    pub fn explosion_radius(&self) -> i32 {
        self.explosion_radius
    }

    pub fn set_radius(&mut self, r: i32) {
        self.radius = r.clamp(MIN_RADIUS, MAX_RADIUS);
    }

    pub fn set_explosion_radius(&mut self, r: i32) {
        self.explosion_radius = r.clamp(MIN_EXPLOSION_RADIUS, MAX_EXPLOSION_RADIUS);
    }

    pub fn bigger(&mut self) {
        let step = if self.radius < 8 { 1 } else { 2 };
        self.set_radius(self.radius + step);
    }

    pub fn smaller(&mut self) {
        let step = if self.radius <= 8 { 1 } else { 2 };
        self.set_radius(self.radius - step);
    }

    pub fn lift(&mut self) {
        self.last_cell = None;
        self.lifted = true;
    }

    pub fn interrupt(&mut self) {
        self.last_cell = None;
    }

    pub fn stroke(
        &mut self,
        cell: (i32, i32),
        left_down: bool,
        left_pressed: bool,
    ) -> Option<Stroke> {
        if !left_down {
            self.last_cell = None;
            self.lifted = false;
            return None;
        }
        if self.lifted {
            return None;
        }
        let mat = match self.tool {
            Tool::Explode => {
                return left_pressed.then_some(Stroke::Explode {
                    at: cell,
                    radius: self.explosion_radius,
                });
            }
            Tool::Paint(mat) => mat,
            Tool::Erase => Material::Empty,
        };
        let from = self.last_cell.unwrap_or(cell);
        self.last_cell = Some(cell);
        Some(Stroke::Line {
            from,
            to: cell,
            radius: self.radius,
            mat,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_three_sizes_come_round() {
        let mut size = BrushSize::default();
        let mut seen = Vec::new();
        for _ in 0..3 {
            seen.push((size, size.radius(), size.blast(), size.dot()));
            size = size.next();
        }
        assert_eq!(
            seen,
            [
                (BrushSize::Medium, 4, 12, 8),
                (BrushSize::Large, 8, 18, 12),
                (BrushSize::Small, 2, 8, 4),
            ]
        );
    }

    #[test]
    fn a_lifted_brush_draws_nothing_until_it_is_released() {
        let mut brush = Brush::new();
        assert!(brush.stroke((1, 1), true, true).is_some());
        brush.lift();
        assert_eq!(brush.stroke((2, 2), true, false), None);
        assert_eq!(brush.stroke((3, 3), true, true), None);
        assert_eq!(brush.stroke((3, 3), false, false), None);
        assert!(matches!(
            brush.stroke((4, 4), true, true),
            Some(Stroke::Line { from: (4, 4), .. })
        ));
    }

    #[test]
    fn radii_are_clamped() {
        let mut brush = Brush::new();
        brush.set_radius(100);
        assert_eq!(brush.radius(), 32);
        brush.set_radius(-5);
        assert_eq!(brush.radius(), 0);
        brush.set_explosion_radius(1);
        assert_eq!(brush.explosion_radius(), 4);
        brush.set_explosion_radius(1000);
        assert_eq!(brush.explosion_radius(), 48);
        brush.set_radius(4);
        for _ in 0..40 {
            brush.bigger();
        }
        assert_eq!(brush.radius(), 32);
        for _ in 0..40 {
            brush.smaller();
        }
        assert_eq!(brush.radius(), 0);
    }

    #[test]
    fn release_forgets_last_cell() {
        let mut brush = Brush::new();
        brush.set_radius(4);
        brush.stroke((5, 5), true, true);
        assert_eq!(
            brush.stroke((9, 5), true, false),
            Some(Stroke::Line {
                from: (5, 5),
                to: (9, 5),
                radius: 4,
                mat: Material::Sand
            })
        );
        assert_eq!(brush.stroke((9, 5), false, false), None);
        assert_eq!(
            brush.stroke((20, 20), true, true),
            Some(Stroke::Line {
                from: (20, 20),
                to: (20, 20),
                radius: 4,
                mat: Material::Sand
            })
        );
    }

    #[test]
    fn eraser_paints_empty() {
        let mut brush = Brush::new();
        brush.tool = Tool::Erase;
        match brush.stroke((1, 1), true, true) {
            Some(Stroke::Line { mat, .. }) => assert_eq!(mat, Material::Empty),
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn explosion_needs_a_press() {
        let mut brush = Brush::new();
        brush.tool = Tool::Explode;
        assert_eq!(brush.stroke((3, 4), true, false), None);
        assert_eq!(
            brush.stroke((3, 4), true, true),
            Some(Stroke::Explode {
                at: (3, 4),
                radius: 12
            })
        );
    }
}
