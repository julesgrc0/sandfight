use crate::layout::DRAG_THRESHOLD;

const GLIDE_TIMEOUT_SECONDS: f32 = 2.5;
const WALK_CELLS: i32 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tracking {
    Free,
    Glide,
    Walk,
    Projectile,
    Transport,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TurnFacts {
    pub own_turn: bool,
    pub active: Option<(u8, u8)>,
    pub shot_in_flight: bool,
    pub transport: bool,
    pub panned: bool,
    pub recenter: bool,
    pub settled: bool,
    pub walking: bool,
    pub unit_at: Option<(i32, i32)>,
}

#[derive(Clone, Copy, Debug)]
pub struct CameraIntent {
    tracking: Tracking,
    previous_active: Option<(u8, u8)>,
    was_own_turn: bool,
    cancelled: bool,
    glide_seconds: f32,
    glide_started: bool,
    rest: Option<(i32, i32)>,
    seen: Option<(i32, i32)>,
}

impl Default for CameraIntent {
    fn default() -> CameraIntent {
        CameraIntent {
            tracking: Tracking::Free,
            previous_active: None,
            was_own_turn: false,
            cancelled: false,
            glide_seconds: 0.0,
            glide_started: false,
            rest: None,
            seen: None,
        }
    }
}

impl CameraIntent {
    pub fn tracking(&self) -> Tracking {
        self.tracking
    }

    pub fn glide_started(&self) -> bool {
        self.glide_started
    }

    fn start_glide(&mut self) {
        self.tracking = Tracking::Glide;
        self.glide_seconds = 0.0;
        self.glide_started = true;
    }

    pub fn update(&mut self, facts: TurnFacts, dt: f32) -> Tracking {
        self.glide_started = false;
        if !facts.own_turn {
            *self = CameraIntent::default();
            return self.tracking;
        }
        let new_turn = !self.was_own_turn || facts.active != self.previous_active;
        self.was_own_turn = true;
        self.previous_active = facts.active;
        if new_turn {
            self.rest = None;
        }
        if !facts.shot_in_flight {
            self.cancelled = false;
        }
        if facts.transport {
            self.tracking = Tracking::Transport;
            self.rest = None;
            return self.tracking;
        }
        if self.tracking == Tracking::Transport {
            self.tracking = Tracking::Free;
        }
        if facts.panned {
            if self.tracking == Tracking::Projectile {
                self.cancelled = true;
            }
            self.tracking = Tracking::Free;
        } else if new_turn || facts.recenter {
            if facts.recenter && facts.shot_in_flight {
                self.cancelled = true;
            }
            self.start_glide();
        }
        if facts.shot_in_flight && !self.cancelled && !facts.panned {
            self.tracking = Tracking::Projectile;
        } else if self.tracking == Tracking::Projectile {
            self.tracking = Tracking::Free;
        }
        if self.tracking == Tracking::Glide {
            self.glide_seconds += dt;
            if facts.settled || self.glide_seconds >= GLIDE_TIMEOUT_SECONDS {
                self.tracking = Tracking::Free;
            }
        }
        self.watch_steps(facts);
        self.tracking
    }

    fn watch_steps(&mut self, facts: TurnFacts) {
        let seen = std::mem::replace(&mut self.seen, facts.unit_at);
        if !facts.walking
            && let (Some(rest), Some(seen), Some(at)) = (self.rest, seen, facts.unit_at)
        {
            self.rest = Some((rest.0 + at.0 - seen.0, rest.1 + at.1 - seen.1));
        }
        match self.tracking {
            Tracking::Free if facts.panned => self.rest = facts.unit_at,
            Tracking::Free => match (self.rest, facts.unit_at) {
                (Some(rest), Some(at)) => {
                    let (x, y) = (at.0 - rest.0, at.1 - rest.1);
                    if x * x + y * y >= WALK_CELLS * WALK_CELLS {
                        self.tracking = Tracking::Walk;
                    }
                }
                _ => self.rest = facts.unit_at,
            },
            Tracking::Walk => {}
            Tracking::Glide | Tracking::Projectile | Tracking::Transport => self.rest = None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum PointerState {
    Idle,
    Pending,
    Dragging,
    Passthrough,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PointerOutput {
    pub pan: Option<(f32, f32)>,
    pub click: Option<(f32, f32)>,
}

#[derive(Clone, Copy, Debug)]
pub struct PointerGesture {
    state: PointerState,
    origin: (f32, f32),
    last: (f32, f32),
}

impl Default for PointerGesture {
    fn default() -> PointerGesture {
        PointerGesture {
            state: PointerState::Idle,
            origin: (0.0, 0.0),
            last: (0.0, 0.0),
        }
    }
}

impl PointerGesture {
    pub fn update(
        &mut self,
        down: bool,
        mouse: (f32, f32),
        over_hud: bool,
        interrupted: bool,
    ) -> PointerOutput {
        let mut output = PointerOutput::default();
        match self.state {
            PointerState::Idle => {
                if down && !interrupted {
                    self.origin = mouse;
                    self.last = mouse;
                    if over_hud {
                        self.state = PointerState::Passthrough;
                        output.click = Some(mouse);
                    } else {
                        self.state = PointerState::Pending;
                    }
                }
            }
            PointerState::Pending => {
                if interrupted {
                    self.state = if down {
                        PointerState::Passthrough
                    } else {
                        PointerState::Idle
                    };
                } else if !down {
                    self.state = PointerState::Idle;
                    output.click = Some(self.origin);
                } else if (mouse.0 - self.origin.0).hypot(mouse.1 - self.origin.1) >= DRAG_THRESHOLD
                {
                    self.state = PointerState::Dragging;
                    output.pan = self.step(mouse);
                }
            }
            PointerState::Dragging => {
                if down {
                    output.pan = self.step(mouse);
                } else {
                    self.state = PointerState::Idle;
                }
            }
            PointerState::Passthrough => {
                if !down {
                    self.state = PointerState::Idle;
                }
            }
        }
        output
    }

    fn step(&mut self, mouse: (f32, f32)) -> Option<(f32, f32)> {
        let delta = (mouse.0 - self.last.0, mouse.1 - self.last.1);
        self.last = mouse;
        (delta != (0.0, 0.0)).then_some(delta)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: f32 = 1.0 / 60.0;

    fn own(active: (u8, u8)) -> TurnFacts {
        TurnFacts {
            own_turn: true,
            active: Some(active),
            ..TurnFacts::default()
        }
    }

    fn settled_own() -> CameraIntent {
        let mut intent = CameraIntent::default();
        intent.update(own((0, 0)), FRAME);
        intent.update(
            TurnFacts {
                settled: true,
                ..own((0, 0))
            },
            FRAME,
        );
        assert_eq!(intent.tracking(), Tracking::Free);
        intent
    }

    #[test]
    fn a_stage_held_by_hand_starts_no_glide_when_released() {
        let mut intent = CameraIntent::default();
        let held = TurnFacts {
            panned: true,
            ..own((0, 0))
        };
        for _ in 0..5 {
            intent.update(held, FRAME);
        }
        assert_eq!(intent.update(own((0, 0)), FRAME), Tracking::Free);
        assert!(!intent.glide_started());
    }

    #[test]
    fn own_turn_starts_with_a_glide_to_the_active_unit() {
        let mut intent = CameraIntent::default();
        assert_eq!(intent.update(own((0, 0)), FRAME), Tracking::Glide);
        assert!(intent.glide_started());
        assert_eq!(intent.update(own((0, 0)), FRAME), Tracking::Glide);
        assert!(!intent.glide_started());
        let arrived = TurnFacts {
            settled: true,
            ..own((0, 0))
        };
        assert_eq!(intent.update(arrived, FRAME), Tracking::Free);
        assert_eq!(intent.update(own((0, 0)), FRAME), Tracking::Free);
        assert_eq!(intent.update(own((1, 3)), FRAME), Tracking::Glide);
    }

    #[test]
    fn glide_gives_up_after_its_timeout() {
        let mut intent = CameraIntent::default();
        intent.update(own((0, 0)), FRAME);
        assert_eq!(intent.update(own((0, 0)), 3.0), Tracking::Free);
    }

    #[test]
    fn panning_during_own_turn_never_snaps_back() {
        let mut intent = settled_own();
        let panned = TurnFacts {
            panned: true,
            ..own((0, 0))
        };
        assert_eq!(intent.update(panned, FRAME), Tracking::Free);
        for _ in 0..600 {
            assert_eq!(intent.update(own((0, 0)), FRAME), Tracking::Free);
        }
        let mut gliding = CameraIntent::default();
        gliding.update(own((0, 0)), FRAME);
        assert_eq!(gliding.update(panned, FRAME), Tracking::Free);
        assert_eq!(gliding.update(own((0, 0)), FRAME), Tracking::Free);
    }

    #[test]
    fn own_projectile_is_followed_until_impact_then_camera_stays() {
        let mut intent = settled_own();
        let flying = TurnFacts {
            shot_in_flight: true,
            ..own((0, 0))
        };
        for _ in 0..30 {
            assert_eq!(intent.update(flying, FRAME), Tracking::Projectile);
        }
        for _ in 0..30 {
            assert_eq!(intent.update(own((0, 0)), FRAME), Tracking::Free);
        }
    }

    #[test]
    fn panning_cancels_projectile_follow() {
        let mut intent = settled_own();
        let flying = TurnFacts {
            shot_in_flight: true,
            ..own((0, 0))
        };
        assert_eq!(intent.update(flying, FRAME), Tracking::Projectile);
        let panned = TurnFacts {
            panned: true,
            ..flying
        };
        assert_eq!(intent.update(panned, FRAME), Tracking::Free);
        assert_eq!(intent.update(flying, FRAME), Tracking::Free);
        intent.update(own((0, 0)), FRAME);
        assert_eq!(intent.update(flying, FRAME), Tracking::Projectile);
    }

    #[test]
    fn recentering_during_a_shot_stays_on_the_unit_until_the_next_shot() {
        let mut intent = settled_own();
        let flying = TurnFacts {
            shot_in_flight: true,
            ..own((0, 0))
        };
        assert_eq!(intent.update(flying, FRAME), Tracking::Projectile);
        let recenter = TurnFacts {
            recenter: true,
            ..flying
        };
        assert_eq!(intent.update(recenter, FRAME), Tracking::Glide);
        assert!(intent.glide_started());
        assert_eq!(intent.update(flying, FRAME), Tracking::Glide);
        let arrived = TurnFacts {
            settled: true,
            ..flying
        };
        assert_eq!(intent.update(arrived, FRAME), Tracking::Free);
        for _ in 0..600 {
            assert_eq!(intent.update(flying, FRAME), Tracking::Free);
        }
        intent.update(own((0, 0)), FRAME);
        assert_eq!(intent.update(flying, FRAME), Tracking::Projectile);
    }

    #[test]
    fn transport_is_followed_without_cancel() {
        let mut intent = settled_own();
        let drop = TurnFacts {
            transport: true,
            panned: true,
            ..own((0, 0))
        };
        assert_eq!(intent.update(drop, FRAME), Tracking::Transport);
        assert_eq!(intent.update(own((0, 0)), FRAME), Tracking::Free);
    }

    #[test]
    fn spectating_keeps_no_state() {
        let mut intent = settled_own();
        assert_eq!(intent.update(TurnFacts::default(), FRAME), Tracking::Free);
        assert_eq!(intent.update(own((0, 0)), FRAME), Tracking::Glide);
    }

    #[test]
    fn center_on_unit_command_glides_to_the_active_unit() {
        let mut intent = settled_own();
        let recenter = TurnFacts {
            recenter: true,
            ..own((0, 0))
        };
        assert_eq!(intent.update(recenter, FRAME), Tracking::Glide);
        assert!(intent.glide_started());
        let arrived = TurnFacts {
            settled: true,
            ..own((0, 0))
        };
        assert_eq!(intent.update(arrived, FRAME), Tracking::Free);
        assert_eq!(intent.update(own((0, 0)), FRAME), Tracking::Free);
    }

    fn drifting(x: i32, y: i32) -> TurnFacts {
        TurnFacts {
            walking: false,
            ..standing(x, y)
        }
    }

    fn panned_at(x: i32, y: i32) -> CameraIntent {
        let mut intent = settled_at(x, y);
        let panned = TurnFacts {
            panned: true,
            ..drifting(x, y)
        };
        assert_eq!(intent.update(panned, FRAME), Tracking::Free);
        intent
    }

    #[test]
    fn a_rope_swing_without_a_key_leaves_the_camera_alone() {
        let mut intent = panned_at(10, 20);
        for frame in 0..600 {
            let x = 10 + (frame % 80 - 40);
            assert_eq!(intent.update(drifting(x, 20), FRAME), Tracking::Free);
        }
    }

    #[test]
    fn a_fall_leaves_the_camera_alone() {
        let mut intent = panned_at(10, 20);
        for y in 20..200 {
            assert_eq!(intent.update(drifting(10, y), FRAME), Tracking::Free);
        }
    }

    #[test]
    fn a_recoil_leaves_the_camera_alone() {
        let mut intent = panned_at(10, 20);
        for step in 1..20 {
            let at = drifting(10 - 3 * step, 20 - step);
            assert_eq!(intent.update(at, FRAME), Tracking::Free);
        }
    }

    #[test]
    fn passive_motion_does_not_count_toward_the_next_steps() {
        let mut intent = panned_at(10, 20);
        intent.update(drifting(40, 20), FRAME);
        assert_eq!(intent.update(standing(41, 20), FRAME), Tracking::Free);
        assert_eq!(intent.update(standing(42, 20), FRAME), Tracking::Walk);
    }

    #[test]
    fn short_taps_add_up_to_a_walk() {
        let mut intent = panned_at(10, 20);
        assert_eq!(intent.update(standing(11, 20), FRAME), Tracking::Free);
        assert_eq!(intent.update(drifting(11, 20), FRAME), Tracking::Free);
        assert_eq!(intent.update(standing(12, 20), FRAME), Tracking::Walk);
    }

    fn standing(x: i32, y: i32) -> TurnFacts {
        TurnFacts {
            walking: true,
            unit_at: Some((x, y)),
            ..own((0, 0))
        }
    }

    fn settled_at(x: i32, y: i32) -> CameraIntent {
        let mut intent = CameraIntent::default();
        intent.update(standing(x, y), FRAME);
        intent.update(
            TurnFacts {
                settled: true,
                ..standing(x, y)
            },
            FRAME,
        );
        assert_eq!(intent.tracking(), Tracking::Free);
        intent
    }

    #[test]
    fn walking_brings_the_camera_back_to_the_unit() {
        let mut intent = settled_at(10, 20);
        let panned = TurnFacts {
            panned: true,
            ..standing(10, 20)
        };
        assert_eq!(intent.update(panned, FRAME), Tracking::Free);
        assert_eq!(intent.update(standing(11, 20), FRAME), Tracking::Free);
        assert_eq!(intent.update(standing(12, 20), FRAME), Tracking::Walk);
        for _ in 0..600 {
            assert_eq!(intent.update(standing(12, 20), FRAME), Tracking::Walk);
        }
        let mut walking = settled_at(10, 20);
        assert_eq!(walking.update(standing(12, 20), FRAME), Tracking::Walk);
        assert_eq!(walking.update(TurnFacts::default(), FRAME), Tracking::Free);
    }

    #[test]
    fn panning_while_walking_frees_the_camera_until_the_next_steps() {
        let mut intent = settled_at(10, 20);
        assert_eq!(intent.update(standing(14, 20), FRAME), Tracking::Walk);
        let panned = TurnFacts {
            panned: true,
            ..standing(15, 20)
        };
        assert_eq!(intent.update(panned, FRAME), Tracking::Free);
        assert_eq!(intent.update(standing(15, 20), FRAME), Tracking::Free);
        assert_eq!(intent.update(standing(16, 20), FRAME), Tracking::Free);
        assert_eq!(intent.update(standing(17, 20), FRAME), Tracking::Walk);
    }

    #[test]
    fn a_still_unit_never_takes_the_camera() {
        let mut intent = settled_at(10, 20);
        let panned = TurnFacts {
            panned: true,
            ..standing(10, 20)
        };
        intent.update(panned, FRAME);
        for frame in 0..600 {
            let x = 10 + frame % 2;
            assert_eq!(intent.update(standing(x, 20), FRAME), Tracking::Free);
        }
    }

    #[test]
    fn a_shot_takes_over_from_the_walk() {
        let mut intent = settled_at(10, 20);
        assert_eq!(intent.update(standing(13, 20), FRAME), Tracking::Walk);
        let flying = TurnFacts {
            shot_in_flight: true,
            ..standing(13, 20)
        };
        assert_eq!(intent.update(flying, FRAME), Tracking::Projectile);
        assert_eq!(intent.update(standing(13, 20), FRAME), Tracking::Free);
        assert_eq!(intent.update(standing(14, 20), FRAME), Tracking::Free);
        assert_eq!(intent.update(standing(15, 20), FRAME), Tracking::Walk);
    }

    #[test]
    fn left_drag_past_threshold_pans_and_suppresses_the_click() {
        let mut gesture = PointerGesture::default();
        assert_eq!(
            gesture.update(true, (100.0, 100.0), false, false),
            PointerOutput::default()
        );
        assert_eq!(
            gesture.update(true, (103.0, 100.0), false, false),
            PointerOutput::default()
        );
        let crossed = gesture.update(true, (110.0, 100.0), false, false);
        assert_eq!(crossed.pan, Some((10.0, 0.0)));
        let moved = gesture.update(true, (110.0, 90.0), false, false);
        assert_eq!(moved.pan, Some((0.0, -10.0)));
        let released = gesture.update(false, (110.0, 90.0), false, false);
        assert_eq!(released, PointerOutput::default());
    }

    #[test]
    fn short_left_click_keeps_aiming() {
        let mut gesture = PointerGesture::default();
        gesture.update(true, (100.0, 100.0), false, false);
        gesture.update(true, (102.0, 101.0), false, false);
        let released = gesture.update(false, (0.0, 0.0), false, false);
        assert_eq!(released.click, Some((100.0, 100.0)));
        assert_eq!(released.pan, None);
    }

    #[test]
    fn press_over_the_hud_clicks_at_once_and_never_pans() {
        let mut gesture = PointerGesture::default();
        let pressed = gesture.update(true, (5.0, 5.0), true, false);
        assert_eq!(pressed.click, Some((5.0, 5.0)));
        let dragged = gesture.update(true, (80.0, 80.0), false, false);
        assert_eq!(dragged, PointerOutput::default());
        assert_eq!(
            gesture.update(false, (80.0, 80.0), false, false),
            PointerOutput::default()
        );
    }

    #[test]
    fn a_second_finger_cancels_the_pending_click() {
        let mut gesture = PointerGesture::default();
        gesture.update(true, (100.0, 100.0), false, false);
        let pinch = gesture.update(false, (100.0, 100.0), false, true);
        assert_eq!(pinch, PointerOutput::default());
        let next = gesture.update(false, (100.0, 100.0), false, false);
        assert_eq!(next, PointerOutput::default());
    }
}
