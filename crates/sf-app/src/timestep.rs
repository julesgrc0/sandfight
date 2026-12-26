pub const TICK_SECONDS: f32 = 1.0 / 60.0;
pub const MAX_TICKS_PER_FRAME: u32 = 4;
pub const MAX_FRAME_SECONDS: f32 = 0.25;
pub const PACES: [f32; 4] = [
    2.0 * TICK_SECONDS,
    TICK_SECONDS,
    TICK_SECONDS / 2.0,
    TICK_SECONDS / 4.0,
];
pub const PACE_TOLERANCE: f32 = 0.0004;
pub const PACE_RELEASE: f32 = 0.0012;
const GRAIN_SLACK: f32 = 1e-3;
const PACE_MEMORY: f32 = 32.0;

#[derive(Clone, Debug, Default)]
pub struct Timestep {
    accumulator: f32,
    mean: f32,
    debt: f32,
    lead: f32,
    locked: Option<f32>,
}

impl Timestep {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn alpha(&self) -> f32 {
        ((self.accumulator + self.lead) / TICK_SECONDS).clamp(0.0, 1.0)
    }

    pub fn advance(&mut self, frame_seconds: f32, paused: bool) -> u32 {
        if paused {
            *self = Self::default();
            return 0;
        }
        self.advance_scaled(frame_seconds, 1)
    }

    pub fn advance_scaled(&mut self, frame_seconds: f32, rate: u32) -> u32 {
        let frame = frame_seconds.clamp(0.0, MAX_FRAME_SECONDS);
        if frame_seconds < 0.0 {
            self.forget_pace();
        } else {
            self.follow_pace(frame);
        }
        self.locked = self.pace();
        let step = match self.locked {
            Some(pace) => {
                self.align(pace.min(TICK_SECONDS), rate);
                self.paced_step(frame, pace)
            }
            None => {
                self.lead = 0.0;
                self.free_step(frame)
            }
        };
        self.accumulator += step * rate as f32;
        let cap = MAX_TICKS_PER_FRAME * rate;
        let ticks = ((self.accumulator + 1e-4) / TICK_SECONDS).floor() as u32;
        if ticks > cap {
            self.accumulator = 0.0;
            return cap;
        }
        self.accumulator = (self.accumulator - ticks as f32 * TICK_SECONDS).max(0.0);
        ticks
    }

    fn forget_pace(&mut self) {
        self.mean = 0.0;
        self.debt = 0.0;
        self.lead = 0.0;
        self.locked = None;
    }

    fn follow_pace(&mut self, frame: f32) {
        if self.mean <= 0.0 {
            self.mean = frame;
        } else {
            self.mean += (frame.min(2.0 * self.mean) - self.mean) / PACE_MEMORY;
        }
    }

    fn pace(&self) -> Option<f32> {
        let near = |pace: f32, limit: f32| (self.mean - pace).abs() < limit;
        self.locked
            .filter(|&pace| near(pace, PACE_RELEASE))
            .or_else(|| PACES.into_iter().find(|&pace| near(pace, PACE_TOLERANCE)))
    }

    fn align(&mut self, grain: f32, rate: u32) {
        let kept = (self.accumulator / grain + GRAIN_SLACK).floor() * grain;
        self.debt += (self.accumulator - kept) / rate as f32;
        self.accumulator = kept;
        self.lead = grain;
    }

    fn paced_step(&mut self, frame: f32, pace: f32) -> f32 {
        let mut steps = (frame / pace).round();
        self.debt += frame - steps * pace;
        if self.debt.abs() >= pace {
            let owed = self.debt.signum();
            steps += owed;
            self.debt -= owed * pace;
        }
        steps.max(0.0) * pace
    }

    fn free_step(&mut self, frame: f32) -> f32 {
        let owed = frame + self.debt;
        self.debt = owed.min(0.0);
        owed.max(0.0)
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
        timestep.advance(TICK_SECONDS * 0.35, false);
        assert!((timestep.alpha() - 0.35).abs() < 1e-4);
        timestep.advance(TICK_SECONDS * 1.45, false);
        assert!((timestep.alpha() - 0.8).abs() < 1e-3);
    }

    struct Noise(u64);

    impl Noise {
        fn next(&mut self) -> f64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 % 2_001) as f64 / 1_000.0 - 1.0
        }
    }

    fn steady(timestep: &mut Timestep, hz: f32, frames: u32) -> u32 {
        (0..frames).map(|_| timestep.advance(1.0 / hz, false)).sum()
    }

    #[test]
    fn a_noisy_sixty_hz_screen_runs_one_tick_per_image() {
        let mut noise = Noise(0x9E37_79B9_7F4A_7C15);
        let mut timestep = Timestep::new();
        let mut shown = 0.0;
        for image in 1..=10_000 {
            let now = f64::from(image) / 60.0 + noise.next() * 0.0005;
            let ticks = timestep.advance((now - shown) as f32, false);
            shown = now;
            assert_eq!(ticks, 1, "image {image}");
            assert!((timestep.alpha() - 1.0).abs() < 1e-3, "image {image}");
        }
    }

    #[test]
    fn a_screen_close_to_sixty_hz_keeps_the_pace_of_the_game() {
        for hz in [59.94_f32, 60.05] {
            let mut timestep = Timestep::new();
            let ticks = steady(&mut timestep, hz, 10_000);
            let per_second = f64::from(ticks) / (10_000.0 / f64::from(hz));
            assert!(
                (per_second / 60.0 - 1.0).abs() < 0.001,
                "{hz} : {per_second}"
            );
        }
    }

    #[test]
    fn at_a_hundred_and_twenty_hz_every_image_moves_by_half_a_tick() {
        let mut timestep = Timestep::new();
        for image in 0..1000 {
            timestep.advance(1.0 / 120.0, false);
            let expected = if image % 2 == 0 { 1.0 } else { 0.5 };
            assert!((timestep.alpha() - expected).abs() < 1e-3, "image {image}");
        }
    }

    #[test]
    fn the_shown_instant_moves_forward_evenly_on_a_paced_screen() {
        for hz in [30.0_f32, 60.0, 120.0, 240.0] {
            let mut timestep = Timestep::new();
            let mut ticks = 0;
            let mut shown = 0.0;
            for image in 0..600 {
                ticks += timestep.advance(1.0 / hz, false);
                let now = f64::from(ticks) + f64::from(timestep.alpha());
                if image > 0 {
                    let step = now - shown;
                    assert!(
                        (step - f64::from(60.0 / hz)).abs() < 1e-3,
                        "{hz} image {image} : {step}"
                    );
                }
                shown = now;
            }
        }
    }

    #[test]
    fn a_screen_off_every_pace_behaves_as_a_plain_accumulator() {
        let frame = 1.0_f32 / 144.0;
        let mut timestep = Timestep::new();
        let mut accumulator = 0.0_f32;
        for image in 0..10_000 {
            accumulator += frame;
            let expected = ((accumulator + 1e-4) / TICK_SECONDS).floor();
            accumulator = (accumulator - expected * TICK_SECONDS).max(0.0);
            assert_eq!(
                timestep.advance(frame, false),
                expected as u32,
                "image {image}"
            );
            assert_eq!(
                timestep.alpha(),
                (accumulator / TICK_SECONDS).clamp(0.0, 1.0)
            );
        }
    }

    #[test]
    fn moving_to_a_faster_screen_lets_go_of_the_pace_and_keeps_the_time() {
        let mut timestep = Timestep::new();
        let mut ticks = steady(&mut timestep, 60.0, 600);
        ticks += steady(&mut timestep, 144.0, 40);
        assert_eq!(timestep.lead, 0.0);
        ticks += steady(&mut timestep, 144.0, 560);
        let played = f64::from(ticks) * f64::from(TICK_SECONDS);
        let elapsed = 600.0 / 60.0 + 600.0 / 144.0;
        assert!(
            (played - elapsed).abs() <= f64::from(TICK_SECONDS),
            "{played} {elapsed}"
        );
    }

    #[test]
    fn a_long_gap_runs_at_most_the_cap_then_the_pace_comes_back() {
        let mut timestep = Timestep::new();
        steady(&mut timestep, 60.0, 100);
        assert_eq!(timestep.advance(5.0, false), MAX_TICKS_PER_FRAME);
        for image in 0..60 {
            assert_eq!(timestep.advance(TICK_SECONDS, false), 1, "image {image}");
        }
        assert_eq!(timestep.alpha(), 1.0);
    }

    #[test]
    fn a_pause_or_a_negative_time_forgets_the_pace() {
        for forget in [(0.01, true), (-1.0, false)] {
            let mut timestep = Timestep::new();
            steady(&mut timestep, 60.0, 100);
            assert_eq!(timestep.advance(forget.0, forget.1), 0);
            assert_eq!(
                (timestep.mean, timestep.debt, timestep.lead),
                (0.0, 0.0, 0.0)
            );
        }
    }

    fn shown_steps(
        timestep: &mut Timestep,
        hz: f32,
        rate: u32,
        frames: u32,
    ) -> impl Iterator<Item = f64> {
        let mut ticks = 0;
        let mut shown = move |timestep: &mut Timestep| {
            ticks += timestep.advance_scaled(1.0 / hz, rate);
            f64::from(ticks) + f64::from(timestep.alpha())
        };
        let mut previous = shown(timestep);
        (1..frames).map(move |_| {
            let now = shown(timestep);
            let step = now - previous;
            previous = now;
            step
        })
    }

    #[test]
    fn a_pace_found_at_any_phase_shows_an_even_motion() {
        for hz in [120.0_f32, 240.0] {
            let mut timestep = Timestep::new();
            timestep.advance(0.0531, false);
            let even = f64::from(60.0 / hz);
            for (image, step) in shown_steps(&mut timestep, hz, 1, 900).enumerate().skip(300) {
                assert!((step - even).abs() < 1e-3, "{hz} image {image} : {step}");
            }
        }
    }

    #[test]
    fn a_single_dropped_image_does_not_lose_the_pace() {
        for hz in [60.0_f32, 120.0, 240.0] {
            let mut timestep = Timestep::new();
            let mut ticks = steady(&mut timestep, hz, 100);
            ticks += timestep.advance(2.0 / hz, false);
            assert!(timestep.lead > 0.0, "{hz} image double");
            for image in 0..100 {
                ticks += timestep.advance(1.0 / hz, false);
                assert!(timestep.lead > 0.0, "{hz} image {image}");
            }
            let played = f64::from(ticks) * f64::from(TICK_SECONDS);
            let elapsed = 202.0 / f64::from(hz);
            assert!(
                (played - elapsed).abs() < f64::from(TICK_SECONDS) + 1e-3,
                "{hz} : {played} {elapsed}"
            );
        }
    }

    #[test]
    fn a_faster_game_on_a_paced_screen_moves_evenly() {
        let mut timestep = Timestep::new();
        for (image, step) in shown_steps(&mut timestep, 120.0, 3, 600).enumerate() {
            assert!((step - 1.5).abs() < 1e-3, "image {image} : {step}");
        }
    }

    #[test]
    fn an_empty_first_image_does_not_keep_the_pace_from_being_found() {
        let mut timestep = Timestep::new();
        timestep.advance(0.0, false);
        steady(&mut timestep, 60.0, 10);
        assert_eq!(timestep.alpha(), 1.0);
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
