use crate::line::line_points;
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
        self.paint_disc(cx, cy, radius, mat, clip, None)
    }

    fn paint_disc(
        &mut self,
        cx: i32,
        cy: i32,
        radius: i32,
        mat: Material,
        clip: IRect,
        kept: Option<Material>,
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
                if dx * dx + dy * dy <= reach && self.paint_cell(x, y, mat, kept) {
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
        line_points(x0, y0, x1, y1)
            .map(|(x, y)| self.paint_circle(x, y, radius, mat, clip))
            .sum()
    }

    pub fn paint_line_around(
        &mut self,
        line: [(i32, i32); 2],
        radius: i32,
        mat: Material,
        clip: IRect,
        kept: Material,
    ) -> u32 {
        let [(x0, y0), (x1, y1)] = line;
        line_points(x0, y0, x1, y1)
            .map(|(x, y)| self.paint_disc(x, y, radius, mat, clip, Some(kept)))
            .sum()
    }

    fn paint_cell(&mut self, x: i32, y: i32, mat: Material, kept: Option<Material>) -> bool {
        let current = self.material(x, y);
        if current == mat
            || Some(current) == kept
            || matches!(current, Material::Bedrock | Material::Body)
        {
            return false;
        }
        self.place(x, y, mat);
        true
    }
}
