pub const CALM_SECONDS: f32 = 10.0;
pub const ALERT_SECONDS: f32 = 2.0;
pub const RAID_SECONDS: f32 = 16.0;
pub const LULL_SECONDS: f32 = 3.0;
pub const REBUILD_SECONDS: f32 = 16.0;
pub const PARTY_SECONDS: f32 = 3.0;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum HomePhase {
    Calm,
    Alert,
    Raid,
    Lull,
    Rebuild,
    Party,
}

impl HomePhase {
    pub fn next(self) -> HomePhase {
        match self {
            HomePhase::Calm => HomePhase::Alert,
            HomePhase::Alert => HomePhase::Raid,
            HomePhase::Raid => HomePhase::Lull,
            HomePhase::Lull => HomePhase::Rebuild,
            HomePhase::Rebuild => HomePhase::Party,
            HomePhase::Party => HomePhase::Calm,
        }
    }

    pub fn seconds(self) -> f32 {
        match self {
            HomePhase::Calm => CALM_SECONDS,
            HomePhase::Alert => ALERT_SECONDS,
            HomePhase::Raid => RAID_SECONDS,
            HomePhase::Lull => LULL_SECONDS,
            HomePhase::Rebuild => REBUILD_SECONDS,
            HomePhase::Party => PARTY_SECONDS,
        }
    }
}

#[derive(Clone, Debug)]
pub struct HomeCycle {
    phase: HomePhase,
    elapsed: f32,
}

impl Default for HomeCycle {
    fn default() -> HomeCycle {
        HomeCycle::new()
    }
}

impl HomeCycle {
    pub fn new() -> HomeCycle {
        HomeCycle {
            phase: HomePhase::Calm,
            elapsed: 0.0,
        }
    }

    pub fn phase(&self) -> HomePhase {
        self.phase
    }

    pub fn elapsed(&self) -> f32 {
        self.elapsed
    }

    pub fn advance(&mut self, seconds: f32, rebuilt: bool) -> Option<HomePhase> {
        self.elapsed += seconds;
        let finished =
            self.elapsed >= self.phase.seconds() || (self.phase == HomePhase::Rebuild && rebuilt);
        if !finished {
            return None;
        }
        self.phase = self.phase.next();
        self.elapsed = 0.0;
        Some(self.phase)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run_until_change(cycle: &mut HomeCycle, rebuilt: bool) -> (HomePhase, f32) {
        let mut seconds = 0.0;
        loop {
            seconds += 0.1;
            if let Some(phase) = cycle.advance(0.1, rebuilt) {
                return (phase, seconds);
            }
        }
    }

    #[test]
    fn cycle_runs_in_order_and_loops() {
        let mut cycle = HomeCycle::new();
        assert_eq!(cycle.phase(), HomePhase::Calm);
        let expected = [
            (HomePhase::Alert, CALM_SECONDS),
            (HomePhase::Raid, ALERT_SECONDS),
            (HomePhase::Lull, RAID_SECONDS),
            (HomePhase::Rebuild, LULL_SECONDS),
            (HomePhase::Party, REBUILD_SECONDS),
            (HomePhase::Calm, PARTY_SECONDS),
            (HomePhase::Alert, CALM_SECONDS),
        ];
        for (phase, seconds) in expected {
            let (started, elapsed) = run_until_change(&mut cycle, false);
            assert_eq!(started, phase);
            assert!((elapsed - seconds).abs() < 0.15, "{phase:?} {elapsed}");
            assert_eq!(cycle.phase(), phase);
            assert_eq!(cycle.elapsed(), 0.0);
        }
    }

    #[test]
    fn rebuild_ends_early_when_done() {
        let mut cycle = HomeCycle::new();
        while cycle.phase() != HomePhase::Rebuild {
            cycle.advance(0.5, false);
        }
        assert_eq!(cycle.advance(0.5, false), None);
        assert_eq!(cycle.advance(0.5, true), Some(HomePhase::Party));
    }

    #[test]
    fn rebuilt_flag_is_ignored_outside_rebuild() {
        let mut cycle = HomeCycle::new();
        assert_eq!(cycle.advance(1.0, true), None);
        assert_eq!(cycle.phase(), HomePhase::Calm);
    }

    #[test]
    fn rebuild_is_capped() {
        let mut cycle = HomeCycle::new();
        while cycle.phase() != HomePhase::Rebuild {
            cycle.advance(0.5, false);
        }
        let mut seconds = 0.0;
        while cycle.advance(0.5, false).is_none() {
            seconds += 0.5;
        }
        assert!((seconds + 0.5 - REBUILD_SECONDS).abs() < 0.01);
        assert_eq!(cycle.phase(), HomePhase::Party);
    }
}
