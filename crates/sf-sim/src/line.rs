pub(crate) struct Line {
    x: i64,
    y: i64,
    end_x: i64,
    end_y: i64,
    step_x: i64,
    step_y: i64,
    span_x: i64,
    span_y: i64,
    error: i64,
    finished: bool,
}

pub(crate) fn line_points(x0: i32, y0: i32, x1: i32, y1: i32) -> Line {
    let (x, y) = (i64::from(x0), i64::from(y0));
    let (end_x, end_y) = (i64::from(x1), i64::from(y1));
    let span_x = (end_x - x).abs();
    let span_y = -(end_y - y).abs();
    Line {
        x,
        y,
        end_x,
        end_y,
        step_x: if x < end_x { 1 } else { -1 },
        step_y: if y < end_y { 1 } else { -1 },
        span_x,
        span_y,
        error: span_x + span_y,
        finished: false,
    }
}

impl Iterator for Line {
    type Item = (i32, i32);

    fn next(&mut self) -> Option<(i32, i32)> {
        if self.finished {
            return None;
        }
        let point = (self.x as i32, self.y as i32);
        if self.x == self.end_x && self.y == self.end_y {
            self.finished = true;
            return Some(point);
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
        Some(point)
    }
}
