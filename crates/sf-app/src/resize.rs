pub fn resize_target(css: (f64, f64), current: (i32, i32)) -> Option<(i32, i32)> {
    let target = (css.0.round() as i32, css.1.round() as i32);
    if target.0 <= 0 || target.1 <= 0 || target == current {
        return None;
    }
    Some(target)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_size_needs_no_resize() {
        assert_eq!(resize_target((1280.0, 720.0), (1280, 720)), None);
    }

    #[test]
    fn different_size_is_rounded() {
        assert_eq!(resize_target((900.4, 599.6), (1280, 720)), Some((900, 600)));
    }

    #[test]
    fn rounding_to_current_needs_no_resize() {
        assert_eq!(resize_target((1280.3, 719.7), (1280, 720)), None);
    }

    #[test]
    fn null_sizes_are_ignored() {
        assert_eq!(resize_target((0.0, 600.0), (1280, 720)), None);
        assert_eq!(resize_target((900.0, 0.0), (1280, 720)), None);
        assert_eq!(resize_target((0.0, 0.0), (1280, 720)), None);
    }

    #[test]
    fn nan_is_ignored() {
        assert_eq!(resize_target((f64::NAN, f64::NAN), (1280, 720)), None);
    }
}
