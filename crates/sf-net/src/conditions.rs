use crate::splitmix::SplitMix64;

const FULL_QUEUE_US: u64 = 500_000;
const REORDER_MIN_HOLD_MS: f64 = 20.0;
const DUPLICATE_GAP_US: u64 = 1000;
const MICROS_PER_SECOND: u64 = 1_000_000;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LinkProfile {
    pub latency_ms: f64,
    pub jitter_ms: f64,
    pub loss: f64,
    pub burst: f64,
    pub duplicate: f64,
    pub reorder: f64,
    pub bytes_per_second: Option<u32>,
}

const fn link(latency_ms: f64, jitter_ms: f64, loss: f64) -> LinkProfile {
    LinkProfile {
        latency_ms,
        jitter_ms,
        loss,
        burst: 0.0,
        duplicate: 0.0,
        reorder: 0.0,
        bytes_per_second: None,
    }
}

pub const NAMED_PROFILES: [(&str, LinkProfile); 4] = [
    ("local", link(0.0, 0.0, 0.0)),
    ("bon", link(50.0, 10.0, 0.0)),
    ("moyen", link(50.0, 10.0, 0.02)),
    ("mauvais", link(150.0, 20.0, 0.05)),
];

fn clamped(value: f64, max: f64) -> f64 {
    if value.is_nan() {
        0.0
    } else {
        value.clamp(0.0, max)
    }
}

fn micros(ms: f64) -> u64 {
    (ms * 1000.0) as u64
}

impl LinkProfile {
    pub fn new(latency_ms: f64, jitter_ms: f64, loss: f64) -> LinkProfile {
        link(latency_ms, jitter_ms, loss)
    }

    pub fn named(name: &str) -> Option<LinkProfile> {
        NAMED_PROFILES
            .iter()
            .find(|(known, _)| *known == name)
            .map(|(_, profile)| *profile)
    }

    pub fn cut(self) -> LinkProfile {
        LinkProfile { loss: 1.0, ..self }
    }

    fn within_bounds(self) -> LinkProfile {
        LinkProfile {
            latency_ms: clamped(self.latency_ms, f64::MAX),
            jitter_ms: clamped(self.jitter_ms, f64::MAX),
            loss: clamped(self.loss, 1.0),
            burst: clamped(self.burst, f64::MAX),
            duplicate: clamped(self.duplicate, 1.0),
            reorder: clamped(self.reorder, 1.0),
            bytes_per_second: self.bytes_per_second.map(|rate| rate.max(1)),
        }
    }
}

pub struct Conditions {
    profile: LinkProfile,
    rng: SplitMix64,
    free_at: u64,
    last_due: u64,
    bad: bool,
}

impl Conditions {
    pub fn new(seed: u64) -> Conditions {
        Conditions {
            profile: LinkProfile::default(),
            rng: SplitMix64::new(seed),
            free_at: 0,
            last_due: 0,
            bad: false,
        }
    }

    pub fn set(&mut self, profile: LinkProfile) {
        self.profile = profile.within_bounds();
        if self.profile.burst <= 1.0 || self.profile.loss == 0.0 {
            self.bad = false;
        }
    }

    pub fn profile(&self) -> LinkProfile {
        self.profile
    }

    pub fn arrivals(&mut self, now_us: u64, bytes: usize) -> [Option<u64>; 2] {
        let Some(departure) = self.departure(now_us, bytes) else {
            return [None, None];
        };
        if self.lost() {
            return [None, None];
        }
        let LinkProfile {
            latency_ms,
            jitter_ms,
            duplicate,
            reorder,
            ..
        } = self.profile;
        let mut due = departure.saturating_add(micros(latency_ms));
        if jitter_ms > 0.0 {
            due = due.saturating_add(micros(jitter_ms * self.unit()));
        }
        if self.chance(reorder) {
            due = due.saturating_add(micros(jitter_ms.max(REORDER_MIN_HOLD_MS)));
        } else {
            due = due.max(self.last_due);
            self.last_due = due;
        }
        let copy = self
            .chance(duplicate)
            .then(|| due.saturating_add(DUPLICATE_GAP_US));
        [Some(due), copy]
    }

    fn departure(&mut self, now_us: u64, bytes: usize) -> Option<u64> {
        let Some(rate) = self.profile.bytes_per_second else {
            return Some(now_us);
        };
        let start = now_us.max(self.free_at);
        if start - now_us > FULL_QUEUE_US {
            return None;
        }
        self.free_at = start + bytes as u64 * MICROS_PER_SECOND / u64::from(rate);
        Some(self.free_at)
    }

    fn lost(&mut self) -> bool {
        let LinkProfile { loss, burst, .. } = self.profile;
        if loss >= 1.0 {
            return true;
        }
        if burst <= 1.0 || loss == 0.0 {
            return self.chance(loss);
        }
        let leaves_state = if self.bad {
            1.0 / burst
        } else {
            (loss / (burst * (1.0 - loss))).min(1.0)
        };
        if self.chance(leaves_state) {
            self.bad = !self.bad;
        }
        self.bad
    }

    fn chance(&mut self, probability: f64) -> bool {
        probability > 0.0 && self.unit() < probability
    }

    fn unit(&mut self) -> f64 {
        (self.rng.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn conditions(profile: LinkProfile) -> Conditions {
        let mut conditions = Conditions::new(17);
        conditions.set(profile);
        conditions
    }

    fn first_arrivals(conditions: &mut Conditions, count: u64, step_us: u64) -> Vec<Option<u64>> {
        (0..count)
            .map(|i| conditions.arrivals(i * step_us, 100)[0])
            .collect()
    }

    #[test]
    fn a_perfect_link_delivers_at_once() {
        let mut link = conditions(LinkProfile::default());
        assert_eq!(link.arrivals(1234, 500), [Some(1234), None]);
        let mut delayed = conditions(LinkProfile::new(30.0, 0.0, 0.0));
        assert_eq!(delayed.arrivals(1000, 500), [Some(31_000), None]);
    }

    #[test]
    fn jitter_never_reorders_unless_asked() {
        let mut link = conditions(LinkProfile::new(50.0, 40.0, 0.0));
        let arrivals: Vec<u64> = first_arrivals(&mut link, 2000, 1000)
            .into_iter()
            .flatten()
            .collect();
        assert_eq!(arrivals.len(), 2000);
        assert!(arrivals.windows(2).all(|pair| pair[0] <= pair[1]));
        assert!(
            arrivals
                .iter()
                .enumerate()
                .all(|(i, at)| *at >= i as u64 * 1000 + 50_000)
        );
    }

    #[test]
    fn isolated_losses_match_the_rate() {
        let mut link = conditions(LinkProfile::new(0.0, 0.0, 0.05));
        let lost = first_arrivals(&mut link, 100_000, 1000)
            .iter()
            .filter(|arrival| arrival.is_none())
            .count();
        assert!((4700..=5300).contains(&lost), "{lost}");
    }

    #[test]
    fn bursts_keep_the_rate_and_the_mean_length() {
        let mut link = conditions(LinkProfile {
            burst: 4.0,
            ..LinkProfile::new(0.0, 0.0, 0.05)
        });
        let arrivals = first_arrivals(&mut link, 100_000, 1000);
        let lost = arrivals.iter().filter(|arrival| arrival.is_none()).count();
        let bursts = arrivals
            .iter()
            .enumerate()
            .filter(|(i, arrival)| arrival.is_none() && (*i == 0 || arrivals[i - 1].is_some()))
            .count();
        let mean = lost as f64 / bursts as f64;
        assert!((4500..=5500).contains(&lost), "{lost}");
        assert!((3.6..=4.4).contains(&mean), "{mean}");
    }

    #[test]
    fn a_reordered_packet_is_overtaken() {
        let mut link = conditions(LinkProfile {
            reorder: 0.1,
            ..LinkProfile::new(50.0, 0.0, 0.0)
        });
        let arrivals: Vec<u64> = first_arrivals(&mut link, 500, 1000)
            .into_iter()
            .flatten()
            .collect();
        assert_eq!(arrivals.len(), 500);
        assert!(arrivals.windows(2).any(|pair| pair[0] > pair[1]));
        for (i, at) in arrivals.iter().enumerate() {
            let delay = at - i as u64 * 1000;
            assert!(delay == 50_000 || delay == 70_000, "{delay}");
        }
    }

    #[test]
    fn a_duplicate_arrives_twice() {
        let mut link = conditions(LinkProfile {
            duplicate: 1.0,
            ..LinkProfile::new(10.0, 0.0, 0.0)
        });
        assert_eq!(link.arrivals(0, 100), [Some(10_000), Some(11_000)]);
    }

    #[test]
    fn a_slow_link_spaces_packets_and_drops_a_full_queue() {
        let mut link = conditions(LinkProfile {
            bytes_per_second: Some(10_000),
            ..LinkProfile::default()
        });
        let arrivals: Vec<u64> = (0..100).filter_map(|_| link.arrivals(0, 100)[0]).collect();
        assert_eq!(arrivals.len(), 51);
        assert_eq!(arrivals[0], 10_000);
        assert!(arrivals.windows(2).all(|pair| pair[1] - pair[0] == 10_000));
    }

    #[test]
    fn out_of_range_settings_are_clamped() {
        let mut link = conditions(LinkProfile {
            latency_ms: -5.0,
            jitter_ms: f64::NAN,
            loss: 3.0,
            burst: -1.0,
            duplicate: f64::INFINITY,
            reorder: -0.5,
            bytes_per_second: Some(0),
        });
        assert_eq!(
            link.profile(),
            LinkProfile {
                latency_ms: 0.0,
                jitter_ms: 0.0,
                loss: 1.0,
                burst: 0.0,
                duplicate: 1.0,
                reorder: 0.0,
                bytes_per_second: Some(1),
            }
        );
        assert_eq!(link.arrivals(0, 1), [None, None]);
        assert_eq!(LinkProfile::new(20.0, 5.0, 0.1).cut().loss, 1.0);
        link.set(LinkProfile::new(f64::MAX, 0.0, 0.0));
        assert_eq!(link.arrivals(1, 1)[0], Some(u64::MAX));
    }

    #[test]
    fn the_same_seed_gives_the_same_arrivals() {
        let profile = LinkProfile {
            burst: 3.0,
            duplicate: 0.1,
            reorder: 0.1,
            ..LinkProfile::new(40.0, 20.0, 0.1)
        };
        let run = |seed| {
            let mut link = Conditions::new(seed);
            link.set(profile);
            (0..500)
                .map(|i| link.arrivals(i * 1000, 100))
                .collect::<Vec<_>>()
        };
        assert_eq!(run(5), run(5));
        assert_ne!(run(5), run(6));
    }
}
