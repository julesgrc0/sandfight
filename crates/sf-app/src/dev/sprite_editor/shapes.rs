pub fn line_pixels(from: (i32, i32), to: (i32, i32)) -> Vec<(i32, i32)> {
    let steps = (to.0 - from.0).abs().max((to.1 - from.1).abs());
    (0..=steps)
        .map(|step| {
            if steps == 0 {
                return from;
            }
            let along =
                |a: i32, b: i32| a + ((b - a) as f32 * step as f32 / steps as f32).round() as i32;
            (along(from.0, to.0), along(from.1, to.1))
        })
        .collect()
}

fn ordered(from: (i32, i32), to: (i32, i32)) -> ((i32, i32), (i32, i32)) {
    (
        (from.0.min(to.0), from.1.min(to.1)),
        (from.0.max(to.0), from.1.max(to.1)),
    )
}

fn outlined(
    from: (i32, i32),
    to: (i32, i32),
    filled: bool,
    inside: impl Fn(i32, i32) -> bool,
) -> Vec<(i32, i32)> {
    let (low, high) = ordered(from, to);
    let mut cells = Vec::new();
    for y in low.1..=high.1 {
        for x in low.0..=high.0 {
            let border = || {
                [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)]
                    .iter()
                    .any(|&(x, y)| !inside(x, y))
            };
            if inside(x, y) && (filled || border()) {
                cells.push((x, y));
            }
        }
    }
    cells
}

pub fn rectangle_pixels(from: (i32, i32), to: (i32, i32), filled: bool) -> Vec<(i32, i32)> {
    let (low, high) = ordered(from, to);
    outlined(from, to, filled, |x, y| {
        x >= low.0 && x <= high.0 && y >= low.1 && y <= high.1
    })
}

pub fn ellipse_pixels(from: (i32, i32), to: (i32, i32), filled: bool) -> Vec<(i32, i32)> {
    let (low, high) = ordered(from, to);
    let width = i64::from(high.0 - low.0 + 1);
    let height = i64::from(high.1 - low.1 + 1);
    outlined(from, to, filled, |x, y| {
        let dx = i64::from(2 * x - low.0 - high.0);
        let dy = i64::from(2 * y - low.1 - high.1);
        dx * dx * height * height + dy * dy * width * width <= width * width * height * height
    })
}

fn signed(side: i32, direction: i32) -> i32 {
    if direction < 0 { -side } else { side }
}

pub fn square_end(from: (i32, i32), to: (i32, i32)) -> (i32, i32) {
    let delta = (to.0 - from.0, to.1 - from.1);
    let side = delta.0.abs().max(delta.1.abs());
    (
        from.0 + signed(side, delta.0),
        from.1 + signed(side, delta.1),
    )
}

pub fn eighth_end(from: (i32, i32), to: (i32, i32)) -> (i32, i32) {
    let (wide, tall) = ((to.0 - from.0).abs(), (to.1 - from.1).abs());
    if wide > 2 * tall {
        (to.0, from.1)
    } else if tall > 2 * wide {
        (from.0, to.1)
    } else {
        square_end(from, to)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_pixels_join_both_ends_without_gaps() {
        let line = line_pixels((0, 0), (5, 2));
        assert_eq!(line.first(), Some(&(0, 0)));
        assert_eq!(line.last(), Some(&(5, 2)));
        assert_eq!(line.len(), 6);
        for pair in line.windows(2) {
            assert!((pair[1].0 - pair[0].0).abs() <= 1 && (pair[1].1 - pair[0].1).abs() <= 1);
        }
        assert_eq!(line_pixels((3, 3), (3, 3)), vec![(3, 3)]);
        assert_eq!(line_pixels((4, 1), (1, 1)).len(), 4);
    }

    #[test]
    fn rectangles_and_ellipses_have_an_outline_and_a_filling() {
        assert_eq!(rectangle_pixels((3, 2), (0, 0), true).len(), 12);
        assert_eq!(rectangle_pixels((0, 0), (3, 2), false).len(), 10);
        let disc = ellipse_pixels((0, 0), (6, 6), true);
        let ring = ellipse_pixels((0, 0), (6, 6), false);
        assert!(disc.contains(&(3, 3)) && !ring.contains(&(3, 3)));
        assert!(!disc.contains(&(0, 0)));
        for cell in [(3, 0), (0, 3), (6, 3), (3, 6)] {
            assert!(ring.contains(&cell), "{cell:?}");
        }
        assert_eq!(ellipse_pixels((2, 2), (2, 2), false), vec![(2, 2)]);
    }

    #[test]
    fn constraints_snap_to_eighths_and_squares() {
        assert_eq!(eighth_end((0, 0), (9, 2)), (9, 0));
        assert_eq!(eighth_end((0, 0), (-1, 8)), (0, 8));
        assert_eq!(eighth_end((0, 0), (5, -4)), (5, -5));
        assert_eq!(square_end((2, 2), (6, 3)), (6, 6));
        assert_eq!(square_end((2, 2), (1, -2)), (-2, -2));
    }
}
