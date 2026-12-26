pub fn resize_target(css: (f64, f64), current: (i32, i32)) -> Option<(i32, i32)> {
    let target = (css.0.round() as i32, css.1.round() as i32);
    if target.0 <= 0 || target.1 <= 0 || target == current {
        return None;
    }
    Some(target)
}

pub trait SizedWindow {
    fn size(&self) -> (i32, i32);
    fn request(&mut self, size: (i32, i32));
}

pub fn apply_size(window: &mut impl SizedWindow, target: (i32, i32)) {
    window.request(target);
    if window.size() != target {
        window.request((target.0, target.1 + 1));
        window.request(target);
    }
}

#[derive(Default)]
pub struct ResizeGate {
    pending: Option<(i32, i32)>,
}

impl ResizeGate {
    pub fn update(&mut self, css: Option<(f64, f64)>, current: (i32, i32)) -> Option<(i32, i32)> {
        let target = css.and_then(|css| resize_target(css, current));
        let settled = target.filter(|size| self.pending == Some(*size));
        self.pending = target;
        settled
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Silent {
        screen: (i32, i32),
        window: (i32, i32),
        asked: Vec<(i32, i32)>,
    }

    impl Silent {
        fn new(screen: (i32, i32), window: (i32, i32)) -> Self {
            Silent {
                screen,
                window,
                asked: Vec::new(),
            }
        }
    }

    impl SizedWindow for Silent {
        fn size(&self) -> (i32, i32) {
            self.screen
        }

        fn request(&mut self, size: (i32, i32)) {
            self.asked.push(size);
            if size != self.window {
                self.window = size;
                self.screen = size;
            }
        }
    }

    #[test]
    fn a_window_that_reports_its_new_size_is_asked_once() {
        let mut window = Silent::new((1280, 720), (1280, 720));
        apply_size(&mut window, (844, 390));
        assert_eq!(window.asked, [(844, 390)]);
        assert_eq!(window.screen, (844, 390));
    }

    #[test]
    fn a_window_already_at_the_size_is_moved_away_and_back() {
        let mut window = Silent::new((1280, 720), (844, 390));
        apply_size(&mut window, (844, 390));
        assert_eq!(window.asked, [(844, 390), (844, 391), (844, 390)]);
        assert_eq!(window.screen, (844, 390));
        assert_eq!(window.window, (844, 390));
    }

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

    #[test]
    fn a_size_is_applied_once_it_holds_for_two_frames() {
        let mut gate = ResizeGate::default();
        let css = Some((900.0, 600.0));
        assert_eq!(gate.update(css, (1280, 720)), None);
        assert_eq!(gate.update(css, (1280, 720)), Some((900, 600)));
        assert_eq!(gate.update(css, (900, 600)), None);
    }

    #[test]
    fn a_drag_through_many_sizes_applies_only_the_settled_ones() {
        let mut gate = ResizeGate::default();
        let mut current = (1280, 720);
        let mut applied = Vec::new();
        for width in [1200.0, 1100.0, 1000.0, 1000.0, 1000.0, 900.0, 800.0, 800.0] {
            if let Some(size) = gate.update(Some((width, 600.0)), current) {
                current = size;
                applied.push(size);
            }
        }
        assert_eq!(applied, [(1000, 600), (800, 600)]);
    }

    #[test]
    fn an_unreadable_size_changes_nothing() {
        let mut gate = ResizeGate::default();
        let css = Some((900.0, 600.0));
        assert_eq!(gate.update(None, (1280, 720)), None);
        assert_eq!(gate.update(None, (1280, 720)), None);
        assert_eq!(gate.update(css, (1280, 720)), None);
        assert_eq!(gate.update(Some((0.0, 0.0)), (1280, 720)), None);
        assert_eq!(gate.update(css, (1280, 720)), None);
        assert_eq!(gate.update(css, (1280, 720)), Some((900, 600)));
    }
}
