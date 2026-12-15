use crate::anim::{damp, ease_out_cubic};

const BAR_RATE: f32 = 10.0;
const TRAIL_DELAY: f32 = 0.45;
const TRAIL_RATE: f32 = 5.0;
const WIND_RATE: f32 = 7.0;
const URGENCY_RATE: f32 = 9.0;
const MENU_SECONDS: f32 = 0.12;
const PULSE_HZ: f32 = 1.3;
const SETTLE: f32 = 0.05;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BarAnim {
    shown: f32,
    trail: f32,
    hold: f32,
}

impl BarAnim {
    pub fn at(value: f32) -> BarAnim {
        BarAnim {
            shown: value,
            trail: value,
            hold: 0.0,
        }
    }

    pub fn shown(&self) -> f32 {
        self.shown
    }

    pub fn trail(&self) -> f32 {
        self.trail
    }

    pub fn update(&mut self, target: f32, dt: f32) {
        let dt = dt.max(0.0);
        if target < self.shown - SETTLE {
            self.hold = TRAIL_DELAY;
        }
        self.shown = settle(damp(self.shown, target, BAR_RATE, dt), target);
        if self.trail < self.shown {
            self.trail = self.shown;
        }
        if self.hold > 0.0 {
            self.hold = (self.hold - dt).max(0.0);
        } else {
            self.trail = settle(damp(self.trail, self.shown, TRAIL_RATE, dt), self.shown);
        }
    }
}

fn settle(value: f32, target: f32) -> f32 {
    if (value - target).abs() < SETTLE {
        target
    } else {
        value
    }
}

#[derive(Clone, Debug, Default)]
pub struct HudAnim {
    bars: Vec<BarAnim>,
    wind: f32,
    menu: f32,
    urgency: f32,
    clock: f32,
    ready: bool,
}

impl HudAnim {
    pub fn new() -> HudAnim {
        HudAnim::default()
    }

    pub fn snap(&mut self) {
        self.ready = false;
    }

    pub fn update(&mut self, dt: f32, totals: &[i32], wind: i32, urgent: bool, menu_open: bool) {
        let dt = dt.max(0.0);
        self.clock += dt;
        if !self.ready || self.bars.len() != totals.len() {
            self.bars = totals
                .iter()
                .map(|total| BarAnim::at(*total as f32))
                .collect();
            self.wind = wind as f32;
            self.urgency = if urgent { 1.0 } else { 0.0 };
            self.ready = true;
        } else {
            for (bar, total) in self.bars.iter_mut().zip(totals) {
                bar.update(*total as f32, dt);
            }
            self.wind = settle(damp(self.wind, wind as f32, WIND_RATE, dt), wind as f32);
            let urgency = if urgent { 1.0 } else { 0.0 };
            self.urgency = settle(damp(self.urgency, urgency, URGENCY_RATE, dt), urgency);
        }
        let step = dt / MENU_SECONDS;
        self.menu = if menu_open {
            (self.menu + step).min(1.0)
        } else {
            (self.menu - step).max(0.0)
        };
    }

    pub fn bar(&self, player: usize) -> Option<&BarAnim> {
        self.bars.get(player)
    }

    pub fn wind(&self) -> f32 {
        self.wind
    }

    pub fn menu_progress(&self) -> f32 {
        ease_out_cubic(self.menu)
    }

    pub fn menu_visible(&self) -> bool {
        self.menu > 0.0
    }

    pub fn urgency(&self) -> f32 {
        let pulse = 0.5 + 0.5 * (std::f32::consts::TAU * PULSE_HZ * self.clock).sin();
        self.urgency * (0.6 + 0.4 * pulse)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bar_drops_smoothly_and_the_trail_waits_then_follows() {
        let mut bar = BarAnim::at(100.0);
        bar.update(40.0, 1.0 / 60.0);
        assert!(bar.shown() < 100.0 && bar.shown() > 40.0);
        assert_eq!(bar.trail(), 100.0);
        for _ in 0..20 {
            bar.update(40.0, 1.0 / 60.0);
        }
        assert!(bar.trail() > bar.shown());
        assert!(bar.trail() > 90.0);
        for _ in 0..300 {
            bar.update(40.0, 1.0 / 60.0);
        }
        assert_eq!(bar.shown(), 40.0);
        assert_eq!(bar.trail(), 40.0);
    }

    #[test]
    fn bar_never_drops_below_the_target() {
        let mut bar = BarAnim::at(100.0);
        for _ in 0..300 {
            bar.update(40.0, 1.0 / 60.0);
            assert!(bar.shown() >= 40.0);
            assert!(bar.trail() >= bar.shown());
        }
    }

    #[test]
    fn healing_raises_the_trail_with_the_bar() {
        let mut bar = BarAnim::at(40.0);
        bar.update(80.0, 1.0 / 60.0);
        assert!(bar.shown() > 40.0);
        assert_eq!(bar.trail(), bar.shown());
    }

    #[test]
    fn bar_is_independent_of_the_frame_rate() {
        let after_a_second = |rate: u32| {
            let mut bar = BarAnim::at(100.0);
            for _ in 0..rate {
                bar.update(20.0, 1.0 / rate as f32);
            }
            (bar.shown(), bar.trail())
        };
        let reference = after_a_second(60);
        for rate in [30, 144] {
            let value = after_a_second(rate);
            assert!((value.0 - reference.0).abs() < 0.5, "{rate}");
            assert!((value.1 - reference.1).abs() < 1.0, "{rate}");
        }
    }

    #[test]
    fn first_update_snaps_to_the_real_values() {
        let mut anim = HudAnim::new();
        anim.update(1.0 / 60.0, &[120, 80], 30, false, false);
        assert_eq!(anim.bar(0).unwrap().shown(), 120.0);
        assert_eq!(anim.bar(1).unwrap().trail(), 80.0);
        assert_eq!(anim.wind(), 30.0);
        assert!(anim.bar(2).is_none());
    }

    #[test]
    fn snap_restarts_from_the_new_values() {
        let mut anim = HudAnim::new();
        anim.update(1.0 / 60.0, &[120], 0, false, false);
        anim.snap();
        anim.update(1.0 / 60.0, &[50], 0, false, false);
        assert_eq!(anim.bar(0).unwrap().shown(), 50.0);
    }

    #[test]
    fn wind_glides_to_the_new_value() {
        let mut anim = HudAnim::new();
        anim.update(1.0 / 60.0, &[1], 0, false, false);
        anim.update(1.0 / 60.0, &[1], 100, false, false);
        assert!(anim.wind() > 0.0 && anim.wind() < 100.0);
        for _ in 0..300 {
            anim.update(1.0 / 60.0, &[1], 100, false, false);
        }
        assert_eq!(anim.wind(), 100.0);
    }

    #[test]
    fn weapon_menu_opens_and_closes_in_about_a_tenth_of_a_second() {
        let mut anim = HudAnim::new();
        anim.update(0.0, &[1], 0, false, false);
        assert!(!anim.menu_visible());
        anim.update(0.06, &[1], 0, false, true);
        assert!(anim.menu_visible());
        assert!(anim.menu_progress() > 0.0 && anim.menu_progress() < 1.0);
        anim.update(0.07, &[1], 0, false, true);
        assert_eq!(anim.menu_progress(), 1.0);
        anim.update(0.13, &[1], 0, false, false);
        assert!(!anim.menu_visible());
    }

    #[test]
    fn urgency_pulses_softly_and_only_when_urgent() {
        let mut anim = HudAnim::new();
        anim.update(0.0, &[1], 0, false, false);
        assert_eq!(anim.urgency(), 0.0);
        let mut low: f32 = 1.0;
        let mut high: f32 = 0.0;
        let mut previous: Option<f32> = None;
        for _ in 0..240 {
            anim.update(1.0 / 120.0, &[1], 0, true, false);
            let urgency = anim.urgency();
            low = low.min(urgency);
            high = high.max(urgency);
            if let Some(before) = previous {
                assert!((urgency - before).abs() < 0.1);
            }
            previous = Some(urgency);
        }
        assert!(high > low + 0.2);
        assert!(high <= 1.0);
    }
}
