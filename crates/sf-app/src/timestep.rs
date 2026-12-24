pub const TICK_SECONDS: f32 = 1.0 / 60.0;
pub const MAX_TICKS_PER_FRAME: u32 = 4;
pub const MAX_FRAME_SECONDS: f32 = 0.25;

#[derive(Clone, Debug, Default)]
pub struct Timestep {
    accumulator: f32,
}

impl Timestep {
    pub fn new() -> Self {
        Self { accumulator: 0.0 }
    }

    pub fn alpha(&self) -> f32 {
        (self.accumulator / TICK_SECONDS).clamp(0.0, 1.0)
    }

    pub fn advance(&mut self, frame_seconds: f32, paused: bool) -> u32 {
        if paused {
            self.accumulator = 0.0;
            return 0;
        }
        self.advance_scaled(frame_seconds, 1)
    }

    pub fn advance_scaled(&mut self, frame_seconds: f32, rate: u32) -> u32 {
        self.accumulator += frame_seconds.clamp(0.0, MAX_FRAME_SECONDS) * rate as f32;
        let cap = MAX_TICKS_PER_FRAME * rate;
        let ticks = ((self.accumulator + 1e-4) / TICK_SECONDS).floor() as u32;
        if ticks > cap {
            self.accumulator = 0.0;
            return cap;
        }
        self.accumulator = (self.accumulator - ticks as f32 * TICK_SECONDS).max(0.0);
        ticks
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sixty_hz_frames_run_one_tick_each() {
        let mut timestep = Timestep::new();
        let total: u32 = (0..60).map(|_| timestep.advance(TICK_SECONDS, false)).sum();
        assert_eq!(total, 60);
    }

    #[test]
    fn thirty_hz_frame_runs_two_ticks() {
        let mut timestep = Timestep::new();
        assert_eq!(timestep.advance(1.0 / 30.0, false), 2);
    }

    #[test]
    fn slow_frame_is_capped_and_backlog_dropped() {
        let mut timestep = Timestep::new();
        assert_eq!(timestep.advance(1.0, false), 4);
        assert_eq!(timestep.advance(0.0, false), 0);
    }

    #[test]
    fn paused_runs_nothing_and_resets() {
        let mut timestep = Timestep::new();
        timestep.advance(0.01, false);
        assert_eq!(timestep.advance(1.0, true), 0);
        assert_eq!(timestep.advance(0.01, false), 0);
    }

    #[test]
    fn alpha_is_the_fraction_of_the_next_tick() {
        let mut timestep = Timestep::new();
        assert_eq!(timestep.alpha(), 0.0);
        timestep.advance(TICK_SECONDS * 0.25, false);
        assert!((timestep.alpha() - 0.25).abs() < 1e-4);
        timestep.advance(TICK_SECONDS * 1.5, false);
        assert!((timestep.alpha() - 0.75).abs() < 1e-3);
    }

    #[test]
    fn alpha_stays_in_range_at_high_frame_rates() {
        let mut timestep = Timestep::new();
        for _ in 0..1000 {
            timestep.advance(1.0 / 144.0, false);
            assert!((0.0..=1.0).contains(&timestep.alpha()));
        }
    }

    #[test]
    fn negative_time_is_ignored() {
        let mut timestep = Timestep::new();
        assert_eq!(timestep.advance(-1.0, false), 0);
    }

    #[test]
    fn four_times_faster_runs_four_ticks_per_frame() {
        let mut timestep = Timestep::new();
        let total: u32 = (0..60)
            .map(|_| timestep.advance_scaled(TICK_SECONDS, 4))
            .sum();
        assert_eq!(total, 240);
    }

    #[test]
    fn slow_frames_keep_the_same_cap_in_proportion() {
        for rate in [1, 2, 3, 4] {
            let mut timestep = Timestep::new();
            assert_eq!(
                timestep.advance_scaled(1.0, rate),
                MAX_TICKS_PER_FRAME * rate
            );
            assert_eq!(timestep.advance_scaled(0.0, rate), 0);
        }
    }
}
