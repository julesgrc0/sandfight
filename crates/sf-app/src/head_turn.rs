pub const HEAD_DEGREES_PER_SECOND: f32 = 270.0;

#[derive(Default)]
pub struct HeadTurns {
    shown: Vec<(u8, f32)>,
}

impl HeadTurns {
    pub fn settle(&mut self, targets: impl IntoIterator<Item = (u8, f32)>, dt: f32, smooth: bool) {
        let reach = HEAD_DEGREES_PER_SECOND * dt.max(0.0);
        self.shown = targets
            .into_iter()
            .map(|(id, target)| {
                let angle = self
                    .of(id)
                    .filter(|_| smooth)
                    .map_or(target, |from| from + (target - from).clamp(-reach, reach));
                (id, angle)
            })
            .collect();
    }

    pub fn of(&self, id: u8) -> Option<f32> {
        self.shown
            .iter()
            .find(|(other, _)| *other == id)
            .map(|&(_, angle)| angle)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_head_turns_an_eighth_of_a_circle_in_ten_frames() {
        let mut heads = HeadTurns::default();
        heads.settle([(1, 0.0)], 0.0, true);
        for frame in 1..=10 {
            heads.settle([(1, 45.0)], 1.0 / 60.0, true);
            let shown = heads.of(1).expect("head");
            assert!((shown - 4.5 * frame as f32).abs() < 0.01, "{shown}");
        }
        heads.settle([(1, -90.0)], 1.0 / 60.0, false);
        assert_eq!(heads.of(1), Some(-90.0));
        assert_eq!(heads.of(2), None);
    }
}
