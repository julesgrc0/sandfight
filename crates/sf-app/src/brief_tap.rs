use crate::layout::Rect;
use crate::touch::{Point, TouchPoint};
use std::cell::Cell;

#[derive(Default)]
pub struct BriefTap(Cell<Option<Point>>);

impl BriefTap {
    pub fn observe(&self, downs: &[TouchPoint], live: &[TouchPoint]) {
        let lifted = downs
            .iter()
            .rev()
            .find(|down| live.iter().all(|point| point.id != down.id));
        self.0.set(lifted.map(|down| down.position));
    }

    pub fn take_in(&self, rect: &Rect) -> bool {
        let inside = self.0.get().is_some_and(|point| rect.contains(point));
        if inside {
            self.0.set(None);
        }
        inside
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BULB: Rect = Rect {
        x: 680,
        y: 21,
        w: 24,
        h: 34,
    };

    fn finger(id: i32, position: (f32, f32)) -> TouchPoint {
        TouchPoint { id, position }
    }

    #[test]
    fn a_tap_without_duration_opens_then_closes_the_hint_once_each() {
        let tap = BriefTap::default();
        let mut open = false;
        let mut presses = 0;
        let mut seen = Vec::new();
        for downs in [
            vec![finger(1, (692.0, 38.0))],
            Vec::new(),
            vec![finger(2, (692.0, 38.0))],
        ] {
            tap.observe(&downs, &[]);
            for _ in 0..2 {
                if tap.take_in(&BULB) {
                    open = !open;
                    presses += 1;
                }
            }
            seen.push(open);
        }
        assert_eq!(seen, [true, true, false]);
        assert_eq!(presses, 2);
    }

    #[test]
    fn a_held_finger_and_a_tap_elsewhere_press_nothing() {
        let tap = BriefTap::default();
        let down = finger(1, (692.0, 38.0));
        tap.observe(&[down], &[down]);
        assert!(!tap.take_in(&BULB));
        tap.observe(&[finger(1, (100.0, 100.0))], &[]);
        assert!(!tap.take_in(&BULB));
    }
}
