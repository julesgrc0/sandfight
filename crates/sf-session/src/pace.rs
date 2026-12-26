use crate::protocol::MAX_CATCH_UP_TICKS;

const BUCKETS: usize = 8;
const BUCKET_TICKS: usize = 30;
const EASE: u64 = 30;
const RUSH_ABOVE: u64 = 60;
const RUSH_UNTIL: u64 = 10;
const RUSH_DIVIDER: u64 = 8;

pub(crate) struct Pace {
    lows: [u64; BUCKETS],
    ticks: usize,
    credit: u64,
    rushing: bool,
}

impl Default for Pace {
    fn default() -> Pace {
        Pace {
            lows: [u64::MAX; BUCKETS],
            ticks: 0,
            credit: 0,
            rushing: false,
        }
    }
}

impl Pace {
    pub(crate) fn steps(&mut self, ready: u64) -> u64 {
        let bucket = self.ticks / BUCKET_TICKS % BUCKETS;
        if self.ticks.is_multiple_of(BUCKET_TICKS) {
            self.lows[bucket] = u64::MAX;
        }
        self.ticks += 1;
        let Some(margin) = ready.checked_sub(1) else {
            self.lows[bucket] = 0;
            self.credit = 0;
            return 0;
        };
        let threshold = if self.rushing { RUSH_UNTIL } else { RUSH_ABOVE };
        if margin > threshold {
            *self = Pace {
                rushing: true,
                ..Pace::default()
            };
            return (1 + margin / RUSH_DIVIDER).min(u64::from(MAX_CATCH_UP_TICKS));
        }
        self.rushing = false;
        self.lows[bucket] = self.lows[bucket].min(margin);
        self.credit += self.spare();
        let extra = (self.credit / EASE).min(margin);
        self.credit %= EASE;
        for low in self.lows.iter_mut().filter(|low| **low != u64::MAX) {
            *low = low.saturating_sub(extra);
        }
        1 + extra
    }

    fn spare(&self) -> u64 {
        if self.ticks > BUCKET_TICKS {
            self.lows.iter().copied().min().unwrap_or(0)
        } else {
            0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::iter::repeat_n;

    fn run(mut ready: u64, arrivals: impl IntoIterator<Item = u64>) -> (Vec<u64>, u64) {
        let mut pace = Pace::default();
        let played = arrivals
            .into_iter()
            .map(|arrived| {
                ready += arrived;
                let steps = pace.steps(ready);
                ready -= steps;
                steps
            })
            .collect();
        (played, ready)
    }

    #[test]
    fn a_steady_stream_plays_one_step_per_tick() {
        let (played, _) = run(0, repeat_n(1, 600));
        assert_eq!(played, vec![1; 600]);
    }

    #[test]
    fn nothing_ready_plays_nothing() {
        assert_eq!(Pace::default().steps(0), 0);
    }

    #[test]
    fn a_spare_margin_melts_slowly() {
        let (played, left) = run(5, repeat_n(1, 900));
        assert!(played.iter().all(|steps| *steps <= 2));
        assert_eq!(played.iter().filter(|steps| **steps == 2).count(), 5);
        assert_eq!(left, 0);

        let (played, left) = run(40, repeat_n(1, 900));
        assert!(played.iter().all(|steps| *steps <= 3));
        assert_eq!(left, 0);
    }

    #[test]
    fn a_long_backlog_is_rushed() {
        let (played, left) = run(400, repeat_n(1, 65));
        assert_eq!(played[0], 8);
        assert!(played.iter().all(|steps| *steps <= 8));
        assert!(left <= 10, "{left} steps left");

        let (played, left) = run(400, repeat_n(1, 1_500));
        assert!(played.iter().all(|steps| *steps <= 8));
        assert_eq!(left, 0);
    }

    #[test]
    fn jitter_keeps_its_margin() {
        let (played, _) = run(0, [0, 0, 3].into_iter().cycle().take(900));
        assert_eq!(played[..2], [0, 0]);
        assert!(played[2..].iter().all(|steps| *steps == 1));
    }
}
