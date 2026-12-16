pub const CALM_SECONDS: f32 = 10.0;
pub const ALERT_SECONDS: f32 = 2.0;
pub const RAID_SECONDS: f32 = 12.0;
pub const LULL_SECONDS: f32 = 3.0;
pub const REBUILD_SECONDS: f32 = 16.0;
pub const PARTY_SECONDS: f32 = 3.0;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum TownPhase {
    Calm,
    Alert,
    Raid,
    Lull,
    Rebuild,
    Party,
}

impl TownPhase {
    pub fn next(self) -> TownPhase {
        match self {
            TownPhase::Calm => TownPhase::Alert,
            TownPhase::Alert => TownPhase::Raid,
            TownPhase::Raid => TownPhase::Lull,
            TownPhase::Lull => TownPhase::Rebuild,
            TownPhase::Rebuild => TownPhase::Party,
            TownPhase::Party => TownPhase::Calm,
        }
    }

    pub fn seconds(self) -> f32 {
        match self {
            TownPhase::Calm => CALM_SECONDS,
            TownPhase::Alert => ALERT_SECONDS,
            TownPhase::Raid => RAID_SECONDS,
            TownPhase::Lull => LULL_SECONDS,
            TownPhase::Rebuild => REBUILD_SECONDS,
            TownPhase::Party => PARTY_SECONDS,
        }
    }
}

#[derive(Clone, Debug)]
pub struct TownCycle {
    phase: TownPhase,
    elapsed: f32,
}

impl Default for TownCycle {
    fn default() -> TownCycle {
        TownCycle::new()
    }
}

impl TownCycle {
    pub fn new() -> TownCycle {
        TownCycle {
            phase: TownPhase::Calm,
            elapsed: 0.0,
        }
    }

    pub fn phase(&self) -> TownPhase {
        self.phase
    }

    pub fn elapsed(&self) -> f32 {
        self.elapsed
    }

    pub fn advance(&mut self, seconds: f32, rebuilt: bool) -> Option<TownPhase> {
        self.elapsed += seconds;
        let finished =
            self.elapsed >= self.phase.seconds() || (self.phase == TownPhase::Rebuild && rebuilt);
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

    fn run_until_change(cycle: &mut TownCycle, rebuilt: bool) -> (TownPhase, f32) {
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
        let mut cycle = TownCycle::new();
        assert_eq!(cycle.phase(), TownPhase::Calm);
        let expected = [
            (TownPhase::Alert, CALM_SECONDS),
            (TownPhase::Raid, ALERT_SECONDS),
            (TownPhase::Lull, RAID_SECONDS),
            (TownPhase::Rebuild, LULL_SECONDS),
            (TownPhase::Party, REBUILD_SECONDS),
            (TownPhase::Calm, PARTY_SECONDS),
            (TownPhase::Alert, CALM_SECONDS),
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
        let mut cycle = TownCycle::new();
        while cycle.phase() != TownPhase::Rebuild {
            cycle.advance(0.5, false);
        }
        assert_eq!(cycle.advance(0.5, false), None);
        assert_eq!(cycle.advance(0.5, true), Some(TownPhase::Party));
    }

    #[test]
    fn rebuilt_flag_is_ignored_outside_rebuild() {
        let mut cycle = TownCycle::new();
        assert_eq!(cycle.advance(1.0, true), None);
        assert_eq!(cycle.phase(), TownPhase::Calm);
    }

    #[test]
    fn rebuild_is_capped() {
        let mut cycle = TownCycle::new();
        while cycle.phase() != TownPhase::Rebuild {
            cycle.advance(0.5, false);
        }
        let mut seconds = 0.0;
        while cycle.advance(0.5, false).is_none() {
            seconds += 0.5;
        }
        assert!((seconds + 0.5 - REBUILD_SECONDS).abs() < 0.01);
        assert_eq!(cycle.phase(), TownPhase::Party);
    }
}
