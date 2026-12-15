#[derive(Default)]
pub struct EscapeLatch {
    held: bool,
}

impl EscapeLatch {
    pub fn update(&mut self, down: bool) -> bool {
        let pressed = down && !self.held;
        self.held = down;
        pressed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn held_press_counts_once() {
        let mut latch = EscapeLatch::default();
        let counted: Vec<bool> = [true, true, true]
            .into_iter()
            .map(|d| latch.update(d))
            .collect();
        assert_eq!(counted, [true, false, false]);
    }

    #[test]
    fn release_then_press_counts_again() {
        let mut latch = EscapeLatch::default();
        let counted: Vec<bool> = [true, false, true]
            .into_iter()
            .map(|d| latch.update(d))
            .collect();
        assert_eq!(counted, [true, false, true]);
    }

    #[test]
    fn no_press_never_counts() {
        let mut latch = EscapeLatch::default();
        assert!(![false, false, false].into_iter().any(|d| latch.update(d)));
    }
}
