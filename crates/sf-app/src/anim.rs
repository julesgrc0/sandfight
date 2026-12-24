pub fn clamp01(t: f32) -> f32 {
    t.clamp(0.0, 1.0)
}

pub fn lerp(from: f32, to: f32, t: f32) -> f32 {
    from + (to - from) * t
}

pub fn ease_out_cubic(t: f32) -> f32 {
    let inverse = 1.0 - clamp01(t);
    1.0 - inverse * inverse * inverse
}

pub fn ease_in_out_cubic(t: f32) -> f32 {
    let t = clamp01(t);
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        let inverse = -2.0 * t + 2.0;
        1.0 - inverse * inverse * inverse / 2.0
    }
}

pub fn ease_out_back(t: f32) -> f32 {
    const OVERSHOOT: f32 = 1.70158;
    let shifted = clamp01(t) - 1.0;
    1.0 + (OVERSHOOT + 1.0) * shifted * shifted * shifted + OVERSHOOT * shifted * shifted
}

pub fn damp(current: f32, target: f32, rate: f32, dt: f32) -> f32 {
    current + (target - current) * (1.0 - (-rate * dt.max(0.0)).exp())
}

pub fn damp2(current: (f32, f32), target: (f32, f32), rate: f32, dt: f32) -> (f32, f32) {
    (
        damp(current.0, target.0, rate, dt),
        damp(current.1, target.1, rate, dt),
    )
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spring {
    pub position: (f32, f32),
    pub velocity: (f32, f32),
}

impl Spring {
    pub fn at(position: (f32, f32)) -> Spring {
        Spring {
            position,
            velocity: (0.0, 0.0),
        }
    }

    pub fn step(&mut self, target: (f32, f32), rate: f32, max_speed: f32, dt: f32) {
        let dt = dt.max(0.0);
        let x = spring_axis(self.position.0, self.velocity.0, target.0, rate, dt);
        let y = spring_axis(self.position.1, self.velocity.1, target.1, rate, dt);
        let shift = (x.0 - self.position.0, y.0 - self.position.1);
        let shift = limited(shift, max_speed * dt);
        self.position = (self.position.0 + shift.0, self.position.1 + shift.1);
        self.velocity = limited((x.1, y.1), max_speed);
    }

    pub fn speed(&self) -> f32 {
        self.velocity.0.hypot(self.velocity.1)
    }
}

pub(crate) fn spring_axis(position: f32, speed: f32, goal: f32, rate: f32, dt: f32) -> (f32, f32) {
    let decay = (-rate * dt).exp();
    let offset = position - goal;
    let drive = speed + rate * offset;
    (
        goal + (offset + drive * dt) * decay,
        (speed - rate * drive * dt) * decay,
    )
}

fn limited(vector: (f32, f32), maximum: f32) -> (f32, f32) {
    let length = vector.0.hypot(vector.1);
    if length > maximum && length > 0.0 {
        let ratio = maximum / length;
        (vector.0 * ratio, vector.1 * ratio)
    } else {
        vector
    }
}

const BOUNCE_SUBSTEP: f32 = 1.0 / 240.0;
const BOUNCE_REST_DISTANCE: f32 = 0.001;
const BOUNCE_REST_SPEED: f32 = 0.01;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BounceSpring {
    pub value: f32,
    pub velocity: f32,
}

impl BounceSpring {
    pub fn step(&mut self, target: f32, stiffness: f32, damping: f32, dt: f32) {
        if dt >= 1.0 {
            self.value = target;
            self.velocity = 0.0;
            return;
        }
        if dt.is_nan() || dt <= 0.0 {
            return;
        }
        let substeps = (dt / BOUNCE_SUBSTEP - 0.001).ceil().max(1.0);
        let step = dt / substeps;
        for _ in 0..substeps as u32 {
            self.velocity += (stiffness * (target - self.value) - damping * self.velocity) * step;
            self.value += self.velocity * step;
        }
        if (self.value - target).abs() < BOUNCE_REST_DISTANCE
            && self.velocity.abs() < BOUNCE_REST_SPEED
        {
            self.value = target;
            self.velocity = 0.0;
        }
    }
}

pub const INSTANT_SECONDS: f32 = 1.0e6;

pub fn motion_dt(dt: f32, animated: bool) -> f32 {
    if animated { dt } else { INSTANT_SECONDS }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Easing {
    Linear,
    OutCubic,
    InOutCubic,
    OutBack,
}

impl Easing {
    pub fn apply(self, t: f32) -> f32 {
        match self {
            Easing::Linear => clamp01(t),
            Easing::OutCubic => ease_out_cubic(t),
            Easing::InOutCubic => ease_in_out_cubic(t),
            Easing::OutBack => ease_out_back(t),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tween {
    from: f32,
    to: f32,
    duration: f32,
    easing: Easing,
    elapsed: f32,
}

impl Tween {
    pub fn new(from: f32, to: f32, duration: f32, easing: Easing) -> Tween {
        Tween {
            from,
            to,
            duration: duration.max(f32::EPSILON),
            easing,
            elapsed: 0.0,
        }
    }

    pub fn advance(&mut self, dt: f32) {
        self.elapsed = (self.elapsed + dt.max(0.0)).min(self.duration);
    }

    pub fn value(&self) -> f32 {
        lerp(
            self.from,
            self.to,
            self.easing.apply(self.elapsed / self.duration),
        )
    }

    pub fn done(&self) -> bool {
        self.elapsed >= self.duration
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EASINGS: [fn(f32) -> f32; 3] = [ease_out_cubic, ease_in_out_cubic, ease_out_back];

    #[test]
    fn instant_motion_reaches_the_target_in_one_step() {
        let dt = motion_dt(0.016, false);
        assert_eq!(damp(0.0, 10.0, 20.0, dt), 10.0);
        assert_eq!(damp2((0.0, 5.0), (3.0, -2.0), 0.5, dt), (3.0, -2.0));
        let mut tween = Tween::new(0.0, 4.0, 0.5, Easing::OutCubic);
        tween.advance(dt);
        assert!(tween.done());
        assert_eq!(tween.value(), 4.0);
    }

    #[test]
    fn animated_motion_keeps_the_real_step() {
        assert_eq!(motion_dt(0.016, true), 0.016);
    }

    #[test]
    fn lerp_hits_both_ends_and_the_middle() {
        assert_eq!(lerp(2.0, 10.0, 0.0), 2.0);
        assert_eq!(lerp(2.0, 10.0, 1.0), 10.0);
        assert_eq!(lerp(2.0, 10.0, 0.5), 6.0);
    }

    #[test]
    fn easings_start_at_zero_and_end_at_one() {
        for ease in EASINGS {
            assert!(ease(0.0).abs() < 1e-6);
            assert!((ease(1.0) - 1.0).abs() < 1e-6);
        }
    }

    #[test]
    fn easings_clamp_their_input() {
        for ease in EASINGS {
            assert_eq!(ease(-3.0), ease(0.0));
            assert_eq!(ease(7.0), ease(1.0));
        }
    }

    #[test]
    fn cubic_easings_are_monotonic() {
        for ease in [ease_out_cubic, ease_in_out_cubic] {
            let mut previous = ease(0.0);
            for step in 1..=100 {
                let value = ease(step as f32 / 100.0);
                assert!(value >= previous);
                assert!((0.0..=1.0).contains(&value));
                previous = value;
            }
        }
    }

    #[test]
    fn out_back_overshoots_then_settles() {
        let peak = (0..=100)
            .map(|step| ease_out_back(step as f32 / 100.0))
            .fold(0.0, f32::max);
        assert!(peak > 1.0 && peak < 1.2);
    }

    #[test]
    fn damp_moves_toward_the_target_without_overshoot() {
        let mut value = 0.0;
        let mut previous = 0.0;
        for _ in 0..600 {
            value = damp(value, 10.0, 8.0, 1.0 / 60.0);
            assert!(value >= previous && value <= 10.0);
            previous = value;
        }
        assert!((value - 10.0).abs() < 1e-3);
    }

    #[test]
    fn damp_without_time_or_with_negative_time_does_nothing() {
        assert_eq!(damp(3.0, 9.0, 5.0, 0.0), 3.0);
        assert_eq!(damp(3.0, 9.0, 5.0, -1.0), 3.0);
    }

    #[test]
    fn damp_is_independent_of_the_frame_rate() {
        let after_one_second = |steps: u32| {
            let mut value = 0.0;
            for _ in 0..steps {
                value = damp(value, 100.0, 6.0, 1.0 / steps as f32);
            }
            value
        };
        let reference = after_one_second(60);
        for steps in [30, 144, 240] {
            assert!((after_one_second(steps) - reference).abs() < 0.05);
        }
    }

    #[test]
    fn spring_reaches_a_still_target_without_overshoot() {
        let mut spring = Spring::at((0.0, 0.0));
        let mut previous = 0.0;
        for _ in 0..600 {
            spring.step((10.0, 0.0), 8.0, 1000.0, 1.0 / 60.0);
            assert!(spring.position.0 >= previous && spring.position.0 <= 10.0);
            previous = spring.position.0;
        }
        assert!((spring.position.0 - 10.0).abs() < 1e-3);
    }

    #[test]
    fn spring_speed_never_exceeds_the_maximum() {
        let mut spring = Spring::at((0.0, 0.0));
        for _ in 0..120 {
            spring.step((500.0, 300.0), 20.0, 100.0, 1.0 / 60.0);
            assert!(spring.speed() <= 100.001);
        }
    }

    #[test]
    fn damp2_moves_both_axes() {
        let moved = damp2((0.0, 10.0), (10.0, 0.0), 5.0, 0.1);
        assert!(moved.0 > 0.0 && moved.0 < 10.0);
        assert!(moved.1 < 10.0 && moved.1 > 0.0);
    }

    #[test]
    fn tween_runs_from_start_to_end_and_stays() {
        let mut tween = Tween::new(4.0, 8.0, 0.5, Easing::Linear);
        assert_eq!(tween.value(), 4.0);
        assert!(!tween.done());
        tween.advance(0.25);
        assert!((tween.value() - 6.0).abs() < 1e-5);
        tween.advance(10.0);
        assert!(tween.done());
        assert_eq!(tween.value(), 8.0);
    }

    #[test]
    fn tween_is_independent_of_the_frame_rate() {
        let at_half_second = |steps: u32| {
            let mut tween = Tween::new(0.0, 1.0, 1.0, Easing::OutCubic);
            for _ in 0..steps {
                tween.advance(0.5 / steps as f32);
            }
            tween.value()
        };
        let reference = at_half_second(30);
        for steps in [15, 72, 120] {
            assert!((at_half_second(steps) - reference).abs() < 1e-4);
        }
    }

    fn pad_spring_after(steps: u32, seconds: f32) -> BounceSpring {
        let mut spring = BounceSpring::default();
        for _ in 0..steps {
            spring.step(1.0, 900.0, 28.0, seconds / steps as f32);
        }
        spring
    }

    #[test]
    fn bounce_spring_overshoots_then_settles_exactly() {
        let mut spring = BounceSpring::default();
        let mut peak = 0.0_f32;
        for _ in 0..240 {
            spring.step(1.0, 900.0, 28.0, 1.0 / 120.0);
            peak = peak.max(spring.value);
        }
        assert!(peak > 1.05 && peak < 1.35, "{peak}");
        assert_eq!((spring.value, spring.velocity), (1.0, 0.0));
    }

    #[test]
    fn bounce_spring_does_not_depend_on_the_frame_rate() {
        let slow = pad_spring_after(3, 0.1).value;
        let fast = pad_spring_after(12, 0.1).value;
        assert!((slow - fast).abs() <= 0.01 * fast.abs(), "{slow} {fast}");
    }

    #[test]
    fn bounce_spring_is_instant_without_animations() {
        let mut spring = BounceSpring {
            value: 0.0,
            velocity: 12.0,
        };
        spring.step(1.0, 900.0, 28.0, motion_dt(0.016, false));
        assert_eq!((spring.value, spring.velocity), (1.0, 0.0));
    }

    #[test]
    fn bounce_spring_ignores_empty_or_negative_time() {
        for dt in [0.0, -1.0, f32::NAN] {
            let mut spring = BounceSpring {
                value: 0.5,
                velocity: 2.0,
            };
            spring.step(1.0, 900.0, 28.0, dt);
            assert_eq!((spring.value, spring.velocity), (0.5, 2.0));
        }
    }

    #[test]
    fn tween_ignores_negative_time() {
        let mut tween = Tween::new(0.0, 1.0, 1.0, Easing::InOutCubic);
        tween.advance(-5.0);
        assert_eq!(tween.value(), 0.0);
    }
}
