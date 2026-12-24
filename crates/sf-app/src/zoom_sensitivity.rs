use crate::input::MAX_WHEEL;
use crate::layout::Rect;
use serde::{Deserialize, Serialize};

const DEFAULT_PERCENT: u16 = 100;
const IDLE_SECONDS: f32 = 0.4;
const STEP_TOLERANCE: f32 = 1e-4;
pub const SLIDER_TEXT_WIDTH: i32 = 32;
const SLIDER_GAP: i32 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "u16", into = "u16")]
pub struct ZoomSensitivity(u16);

impl Default for ZoomSensitivity {
    fn default() -> Self {
        ZoomSensitivity(DEFAULT_PERCENT)
    }
}

impl From<u16> for ZoomSensitivity {
    fn from(percent: u16) -> Self {
        ZoomSensitivity::from_percent(percent)
    }
}

impl From<ZoomSensitivity> for u16 {
    fn from(sensitivity: ZoomSensitivity) -> Self {
        sensitivity.0
    }
}

impl ZoomSensitivity {
    pub const MIN: u16 = 25;
    pub const MAX: u16 = 300;
    pub const STEP: u16 = 25;

    pub fn percent(self) -> u16 {
        self.0
    }

    pub fn from_percent(percent: u16) -> Self {
        let bounded = percent.clamp(Self::MIN, Self::MAX);
        ZoomSensitivity((bounded + Self::STEP / 2) / Self::STEP * Self::STEP)
    }

    pub fn stepped(self, direction: i32) -> Self {
        let moved = i32::from(self.0) + direction.signum() * i32::from(Self::STEP);
        Self::from_percent(moved.clamp(i32::from(Self::MIN), i32::from(Self::MAX)) as u16)
    }

    pub fn label(self) -> String {
        format!("{} %", self.0)
    }

    pub fn fraction(self) -> f32 {
        f32::from(self.0 - Self::MIN) / f32::from(Self::MAX - Self::MIN)
    }

    pub fn from_fraction(fraction: f32) -> Self {
        let span = f32::from(Self::MAX - Self::MIN);
        let percent = f32::from(Self::MIN) + fraction.clamp(0.0, 1.0) * span;
        Self::from_percent(percent.round() as u16)
    }
}

pub fn zoom_amount(wheel: f32, device: f32, pinched: bool) -> f32 {
    if wheel == 0.0 || pinched {
        wheel
    } else {
        device.clamp(-MAX_WHEEL, MAX_WHEEL)
    }
}

#[derive(Default)]
pub struct ZoomAccumulator {
    rest: f32,
    idle: f32,
    menu_open: bool,
}

impl ZoomAccumulator {
    pub fn push(&mut self, wheel: f32, sensitivity: ZoomSensitivity, dt: f32) -> i32 {
        if wheel == 0.0 {
            self.idle += dt;
            if self.idle >= IDLE_SECONDS {
                self.rest = 0.0;
            }
            return 0;
        }
        self.idle = 0.0;
        if self.rest * wheel < 0.0 {
            self.rest = 0.0;
        }
        self.rest += wheel * f32::from(sensitivity.percent()) / 100.0;
        let steps = (self.rest + STEP_TOLERANCE.copysign(self.rest)).trunc();
        self.rest -= steps;
        steps as i32
    }

    pub fn reset(&mut self) {
        self.rest = 0.0;
        self.idle = 0.0;
    }

    pub fn follow_menu(&mut self, open: bool) {
        if open && !self.menu_open {
            self.reset();
        }
        self.menu_open = open;
    }
}

pub fn slider_parts(value: &Rect, scale: i32) -> (Rect, Rect) {
    let gap = SLIDER_GAP * scale;
    let width = SLIDER_TEXT_WIDTH * scale;
    let text = Rect {
        x: value.x + value.w - width,
        w: width,
        ..*value
    };
    let track = Rect {
        x: value.x + gap,
        w: (text.x - value.x - 2 * gap).max(1),
        ..*value
    };
    (track, text)
}

pub fn knob_side(track: &Rect) -> i32 {
    (track.h / 2).max(1)
}

fn value_at(track: &Rect, x: f32) -> ZoomSensitivity {
    let side = knob_side(track);
    let travel = (track.w - side).max(1) as f32;
    ZoomSensitivity::from_fraction((x - track.x as f32 - side as f32 / 2.0) / travel)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SliderStep {
    pub value: Option<ZoomSensitivity>,
    pub released: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SliderDrag {
    held: bool,
}

impl SliderDrag {
    pub fn held(&self) -> bool {
        self.held
    }

    pub fn release(&mut self) -> bool {
        std::mem::take(&mut self.held)
    }

    pub fn step(
        &mut self,
        track: Option<&Rect>,
        pointer: (f32, f32),
        pressed: bool,
        down: bool,
    ) -> SliderStep {
        if pressed && track.is_some_and(|track| track.contains(pointer)) {
            self.held = true;
        }
        if !self.held {
            return SliderStep::default();
        }
        let value = track
            .filter(|_| down || pressed)
            .map(|track| value_at(track, pointer.0));
        let released = !down && self.release();
        SliderStep { value, released }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings_screen::{SettingsTab, settings_layout};

    const FRAME: f32 = 1.0 / 60.0;

    fn at(percent: u16) -> ZoomSensitivity {
        ZoomSensitivity::from_percent(percent)
    }

    fn pushes(accumulator: &mut ZoomAccumulator, wheel: f32, percent: u16, count: usize) -> i32 {
        (0..count)
            .map(|_| accumulator.push(wheel, at(percent), FRAME))
            .sum()
    }

    #[test]
    fn the_zoom_reads_the_raw_device_delta() {
        assert_eq!(zoom_amount(1.0, 0.04, false), 0.04);
        assert_eq!(zoom_amount(-1.0, -0.5, false), -0.5);
        assert_eq!(zoom_amount(3.0, 7.0, false), 3.0);
        assert_eq!(zoom_amount(-3.0, -7.0, false), -3.0);
    }

    #[test]
    fn a_wheel_that_is_ignored_stays_ignored() {
        assert_eq!(zoom_amount(0.0, 1.0, false), 0.0);
    }

    #[test]
    fn a_pinch_keeps_its_own_steps() {
        assert_eq!(zoom_amount(1.0, 0.0, true), 1.0);
    }

    #[test]
    fn the_default_moves_one_level_per_notch() {
        let mut accumulator = ZoomAccumulator::default();
        assert_eq!(ZoomSensitivity::default().percent(), 100);
        assert_eq!(accumulator.push(1.0, ZoomSensitivity::default(), FRAME), 1);
        assert_eq!(accumulator.push(1.0, ZoomSensitivity::default(), FRAME), 1);
        assert_eq!(
            accumulator.push(-1.0, ZoomSensitivity::default(), FRAME),
            -1
        );
    }

    #[test]
    fn small_touchpad_deltas_add_up() {
        let mut accumulator = ZoomAccumulator::default();
        assert_eq!(pushes(&mut accumulator, 0.1, 100, 9), 0);
        assert_eq!(pushes(&mut accumulator, 0.1, 100, 1), 1);
        assert_eq!(pushes(&mut accumulator, -0.1, 100, 10), -1);
    }

    #[test]
    fn a_low_setting_needs_several_notches() {
        let mut accumulator = ZoomAccumulator::default();
        assert_eq!(pushes(&mut accumulator, 1.0, 25, 3), 0);
        assert_eq!(pushes(&mut accumulator, 1.0, 25, 1), 1);
    }

    #[test]
    fn a_high_setting_moves_faster() {
        let mut accumulator = ZoomAccumulator::default();
        assert_eq!(accumulator.push(1.0, at(300), FRAME), 3);
        assert_eq!(pushes(&mut accumulator, -1.0, 150, 2), -3);
    }

    #[test]
    fn turning_back_forgets_the_remainder() {
        let mut accumulator = ZoomAccumulator::default();
        assert_eq!(accumulator.push(0.9, at(100), FRAME), 0);
        assert_eq!(accumulator.push(-0.9, at(100), FRAME), 0);
        assert_eq!(accumulator.push(-0.1, at(100), FRAME), -1);
    }

    #[test]
    fn a_pause_in_the_wheel_forgets_the_remainder() {
        let mut accumulator = ZoomAccumulator::default();
        accumulator.push(0.9, at(100), FRAME);
        accumulator.push(0.0, at(100), 0.3);
        assert_eq!(accumulator.push(0.1, at(100), FRAME), 1);
        accumulator.push(0.9, at(100), FRAME);
        accumulator.push(0.0, at(100), 0.2);
        accumulator.push(0.0, at(100), 0.2);
        assert_eq!(accumulator.push(0.1, at(100), FRAME), 0);
    }

    #[test]
    fn opening_a_menu_forgets_the_remainder_once() {
        let mut accumulator = ZoomAccumulator::default();
        accumulator.push(0.9, at(100), FRAME);
        accumulator.follow_menu(true);
        assert_eq!(accumulator.push(0.5, at(100), FRAME), 0);
        accumulator.follow_menu(true);
        assert_eq!(accumulator.push(0.5, at(100), FRAME), 1);
    }

    #[test]
    fn the_slider_maps_both_ends_and_rounds_to_a_step() {
        assert_eq!(ZoomSensitivity::from_fraction(0.0).percent(), 25);
        assert_eq!(ZoomSensitivity::from_fraction(1.0).percent(), 300);
        assert_eq!(ZoomSensitivity::from_fraction(-1.0).percent(), 25);
        assert_eq!(ZoomSensitivity::from_fraction(2.0).percent(), 300);
        assert_eq!(ZoomSensitivity::from_fraction(0.28).percent(), 100);
        assert_eq!(at(25).fraction(), 0.0);
        assert_eq!(at(300).fraction(), 1.0);
        assert_eq!(at(137).percent(), 125);
        assert_eq!(at(138).percent(), 150);
        assert_eq!(at(150).label(), "150 %");
    }

    #[test]
    fn steps_stop_at_the_ends() {
        assert_eq!(at(100).stepped(1).percent(), 125);
        assert_eq!(at(100).stepped(-1).percent(), 75);
        assert_eq!(at(300).stepped(1).percent(), 300);
        assert_eq!(at(25).stepped(-1).percent(), 25);
    }

    fn track() -> Rect {
        Rect {
            x: 100,
            y: 50,
            w: 120,
            h: 20,
        }
    }

    #[test]
    fn dragging_the_slider_follows_the_pointer_until_release() {
        let mut drag = SliderDrag::default();
        let track = track();
        let press = drag.step(Some(&track), (105.0, 60.0), true, true);
        assert_eq!(press.value, Some(at(25)));
        assert!(drag.held() && !press.released);
        let moved = drag.step(Some(&track), (500.0, 300.0), false, true);
        assert_eq!(moved.value, Some(at(300)));
        let release = drag.step(Some(&track), (500.0, 300.0), false, false);
        assert_eq!(
            release,
            SliderStep {
                value: None,
                released: true
            }
        );
        assert!(!drag.held());
    }

    #[test]
    fn a_press_outside_the_track_does_not_take_the_slider() {
        let mut drag = SliderDrag::default();
        let step = drag.step(Some(&track()), (50.0, 60.0), true, true);
        assert_eq!(step, SliderStep::default());
        let entered = drag.step(Some(&track()), (150.0, 60.0), false, true);
        assert_eq!(entered, SliderStep::default());
        assert!(!drag.held());
    }

    #[test]
    fn the_slider_fits_the_value_column() {
        let font = sf_assets::Font::load();
        let (text_width, _) = font.measure(&at(300).label());
        assert!(text_width as i32 <= SLIDER_TEXT_WIDTH);
        for (screen, scale, coarse) in [
            ((1280, 720), 2, false),
            ((844, 390), 1, true),
            ((844, 390), 2, true),
        ] {
            let layout = settings_layout(SettingsTab::General, screen, scale, coarse, false);
            let (track, _) = slider_parts(&layout.option_rects(0).value, layout.scale);
            assert!(
                track.w >= 3 * knob_side(&track),
                "{screen:?} {scale} {track:?}"
            );
        }
    }
}
