use crate::{Material, World};
use sf_core::IRect;

impl World {
    pub fn paint_circle(
        &mut self,
        cx: i32,
        cy: i32,
        radius: i32,
        mat: Material,
        clip: IRect,
    ) -> u32 {
        let radius = radius.max(0);
        let area = IRect::new(
            cx.saturating_sub(radius),
            cy.saturating_sub(radius),
            cx.saturating_add(radius),
            cy.saturating_add(radius),
        )
        .intersect(&clip)
        .intersect(&self.bounds());
        let reach = i64::from(radius) * i64::from(radius) + i64::from(radius);
        let mut changed = 0;
        for y in area.min_y..=area.max_y {
            let dy = i64::from(y) - i64::from(cy);
            for x in area.min_x..=area.max_x {
                let dx = i64::from(x) - i64::from(cx);
                if dx * dx + dy * dy <= reach && self.paint_cell(x, y, mat) {
                    changed += 1;
                }
            }
        }
        changed
    }

    #[allow(clippy::too_many_arguments)]
    pub fn paint_line(
        &mut self,
        x0: i32,
        y0: i32,
        x1: i32,
        y1: i32,
        radius: i32,
        mat: Material,
        clip: IRect,
    ) -> u32 {
        let (end_x, end_y) = (i64::from(x1), i64::from(y1));
        let (mut x, mut y) = (i64::from(x0), i64::from(y0));
        let step_x = if x < end_x { 1 } else { -1 };
        let step_y = if y < end_y { 1 } else { -1 };
        let span_x = (end_x - x).abs();
        let span_y = -(end_y - y).abs();
        let mut error = span_x + span_y;
        let mut changed = 0;
        loop {
            changed += self.paint_circle(x as i32, y as i32, radius, mat, clip);
            if x == end_x && y == end_y {
                return changed;
            }
            let doubled = 2 * error;
            if doubled >= span_y {
                error += span_y;
                x += step_x;
            }
            if doubled <= span_x {
                error += span_x;
                y += step_y;
            }
        }
    }

    fn paint_cell(&mut self, x: i32, y: i32, mat: Material) -> bool {
        let current = self.material(x, y);
        if current == mat || matches!(current, Material::Bedrock | Material::Body) {
            return false;
        }
        self.place(x, y, mat);
        true
    }
}
