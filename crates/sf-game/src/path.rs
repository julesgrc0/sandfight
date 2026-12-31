use sf_core::{IRect, IVec2};

pub(crate) fn offset(rect: IRect, dx: i32, dy: i32) -> IRect {
    IRect::new(
        rect.min_x + dx,
        rect.min_y + dy,
        rect.max_x + dx,
        rect.max_y + dy,
    )
}

pub struct LineWalk {
    x: i32,
    y: i32,
    end: IVec2,
    step_x: i32,
    step_y: i32,
    span_x: i64,
    span_y: i64,
    error: i64,
}

pub fn line_walk(from: IVec2, to: IVec2) -> LineWalk {
    let span_x = (i64::from(to.x) - i64::from(from.x)).abs();
    let span_y = -(i64::from(to.y) - i64::from(from.y)).abs();
    LineWalk {
        x: from.x,
        y: from.y,
        end: to,
        step_x: if from.x < to.x { 1 } else { -1 },
        step_y: if from.y < to.y { 1 } else { -1 },
        span_x,
        span_y,
        error: span_x + span_y,
    }
}

impl Iterator for LineWalk {
    type Item = IVec2;

    #[inline(always)]
    fn next(&mut self) -> Option<IVec2> {
        if self.x == self.end.x && self.y == self.end.y {
            return None;
        }
        let doubled = 2 * self.error;
        if doubled >= self.span_y {
            self.error += self.span_y;
            self.x += self.step_x;
        }
        if doubled <= self.span_x {
            self.error += self.span_x;
            self.y += self.step_y;
        }
        Some(IVec2 {
            x: self.x,
            y: self.y,
        })
    }
}
