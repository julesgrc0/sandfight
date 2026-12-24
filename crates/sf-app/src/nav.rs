use crate::layout::Rect;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Up,
    Down,
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Zone {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Zone {
    pub fn center(&self) -> (f32, f32) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }
}

impl From<&Rect> for Zone {
    fn from(rect: &Rect) -> Zone {
        Zone {
            x: rect.x as f32,
            y: rect.y as f32,
            w: rect.w as f32,
            h: rect.h as f32,
        }
    }
}

const CROSS_AXIS_WEIGHT: f32 = 2.0;
pub const FIRST_REPEAT_SECONDS: f32 = 0.4;
pub const NEXT_REPEAT_SECONDS: f32 = 0.12;

pub fn move_focus(zones: &[Zone], current: usize, direction: Dir) -> usize {
    if zones.is_empty() {
        return 0;
    }
    let current = current.min(zones.len() - 1);
    let origin = zones[current].center();
    let mut best: Option<(usize, f32)> = None;
    for (index, zone) in zones.iter().enumerate() {
        if index == current {
            continue;
        }
        let center = zone.center();
        let (dx, dy) = (center.0 - origin.0, center.1 - origin.1);
        let (along, across) = match direction {
            Dir::Up => (-dy, dx.abs()),
            Dir::Down => (dy, dx.abs()),
            Dir::Left => (-dx, dy.abs()),
            Dir::Right => (dx, dy.abs()),
        };
        if along <= 0.0 {
            continue;
        }
        let cost = along + CROSS_AXIS_WEIGHT * across;
        if best.is_none_or(|(_, lowest)| cost < lowest) {
            best = Some((index, cost));
        }
    }
    best.map_or(current, |(index, _)| index)
}

pub fn stick_direction(stick: (f32, f32), threshold: f32) -> Option<Dir> {
    let (x, y) = stick;
    if x.abs().max(y.abs()) <= threshold {
        return None;
    }
    if x.abs() >= y.abs() {
        Some(if x < 0.0 { Dir::Left } else { Dir::Right })
    } else {
        Some(if y < 0.0 { Dir::Up } else { Dir::Down })
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Repeater {
    held: Option<Dir>,
    timer: f32,
}

impl Repeater {
    pub fn update(&mut self, direction: Option<Dir>, dt: f32) -> Option<Dir> {
        let Some(direction) = direction else {
            self.held = None;
            return None;
        };
        if self.held != Some(direction) {
            self.held = Some(direction);
            self.timer = FIRST_REPEAT_SECONDS;
            return Some(direction);
        }
        self.timer -= dt;
        if self.timer <= 0.0 {
            self.timer = NEXT_REPEAT_SECONDS;
            return Some(direction);
        }
        None
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct NavInput {
    pub direction: Option<Dir>,
    pub activate: bool,
    pub mouse_active: bool,
}

impl NavInput {
    pub fn with_keyboard(self, direction: Option<Dir>, activate: bool) -> Self {
        Self {
            direction: self.direction.or(direction),
            activate: self.activate || activate,
            ..self
        }
    }
}

#[derive(Debug, Default)]
pub struct NavState {
    previous: Vec<Zone>,
    current: Vec<Zone>,
    focus: usize,
    visible: bool,
    activate: bool,
}

impl NavState {
    pub fn begin_frame(&mut self, input: NavInput) {
        let older = std::mem::replace(&mut self.previous, std::mem::take(&mut self.current));
        self.follow_focus(&older);
        self.activate = false;
        if input.mouse_active {
            self.visible = false;
            return;
        }
        if input.direction.is_none() && !input.activate {
            return;
        }
        if !self.visible {
            self.visible = true;
            self.focus = self.focus.min(self.previous.len().saturating_sub(1));
            return;
        }
        if let Some(direction) = input.direction {
            self.focus = move_focus(&self.previous, self.focus, direction);
        }
        self.activate = input.activate;
    }

    fn follow_focus(&mut self, older: &[Zone]) {
        if older.len() == self.previous.len() {
            return;
        }
        let Some(focused) = older.get(self.focus) else {
            return;
        };
        let origin = focused.center();
        let distance = |zone: &Zone| {
            let center = zone.center();
            (center.0 - origin.0).hypot(center.1 - origin.1)
        };
        let nearest = (0..self.previous.len())
            .min_by(|&a, &b| distance(&self.previous[a]).total_cmp(&distance(&self.previous[b])));
        self.focus = nearest.unwrap_or(self.focus);
    }

    pub fn claim(&mut self, zone: Zone) -> (bool, bool) {
        let index = self.current.len();
        self.current.push(zone);
        let focused = self.visible && index == self.focus;
        (focused, focused && self.activate)
    }

    pub fn visible(&self) -> bool {
        self.visible
    }

    pub fn reset(&mut self) {
        self.previous.clear();
        self.current.clear();
        self.focus = 0;
        self.activate = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zone(x: f32, y: f32) -> Zone {
        Zone {
            x,
            y,
            w: 10.0,
            h: 10.0,
        }
    }

    fn column() -> Vec<Zone> {
        vec![zone(0.0, 0.0), zone(0.0, 20.0), zone(0.0, 40.0)]
    }

    #[test]
    fn focus_moves_down_and_up_a_column() {
        let zones = column();
        assert_eq!(move_focus(&zones, 0, Dir::Down), 1);
        assert_eq!(move_focus(&zones, 1, Dir::Down), 2);
        assert_eq!(move_focus(&zones, 2, Dir::Up), 1);
    }

    #[test]
    fn focus_stays_at_the_edges() {
        let zones = column();
        assert_eq!(move_focus(&zones, 0, Dir::Up), 0);
        assert_eq!(move_focus(&zones, 2, Dir::Down), 2);
        assert_eq!(move_focus(&zones, 1, Dir::Left), 1);
    }

    #[test]
    fn focus_prefers_the_aligned_neighbour() {
        let zones = vec![
            zone(0.0, 0.0),
            zone(100.0, 20.0),
            zone(0.0, 40.0),
            zone(30.0, 0.0),
        ];
        assert_eq!(move_focus(&zones, 0, Dir::Down), 2);
        assert_eq!(move_focus(&zones, 0, Dir::Right), 3);
    }

    #[test]
    fn focus_handles_empty_and_stale_indices() {
        assert_eq!(move_focus(&[], 3, Dir::Down), 0);
        assert_eq!(move_focus(&column(), 9, Dir::Up), 1);
    }

    #[test]
    fn stick_direction_uses_the_dominant_axis() {
        assert_eq!(stick_direction((0.0, 0.0), 0.5), None);
        assert_eq!(stick_direction((0.4, 0.4), 0.5), None);
        assert_eq!(stick_direction((0.9, 0.2), 0.5), Some(Dir::Right));
        assert_eq!(stick_direction((-0.9, 0.2), 0.5), Some(Dir::Left));
        assert_eq!(stick_direction((0.1, -0.8), 0.5), Some(Dir::Up));
        assert_eq!(stick_direction((0.1, 0.8), 0.5), Some(Dir::Down));
    }

    #[test]
    fn repeater_fires_once_then_repeats_after_the_delay() {
        let mut repeater = Repeater::default();
        assert_eq!(repeater.update(Some(Dir::Down), 0.016), Some(Dir::Down));
        assert_eq!(repeater.update(Some(Dir::Down), 0.2), None);
        assert_eq!(repeater.update(Some(Dir::Down), 0.2), Some(Dir::Down));
        assert_eq!(repeater.update(Some(Dir::Down), 0.05), None);
        assert_eq!(repeater.update(Some(Dir::Down), 0.1), Some(Dir::Down));
    }

    #[test]
    fn repeater_restarts_on_release_and_on_new_direction() {
        let mut repeater = Repeater::default();
        repeater.update(Some(Dir::Down), 0.0);
        assert_eq!(repeater.update(None, 0.0), None);
        assert_eq!(repeater.update(Some(Dir::Down), 0.0), Some(Dir::Down));
        assert_eq!(repeater.update(Some(Dir::Up), 0.0), Some(Dir::Up));
    }

    fn frame_with_zones(nav: &mut NavState, input: NavInput) {
        nav.begin_frame(input);
        for zone in column() {
            nav.claim(zone);
        }
    }

    fn press(direction: Option<Dir>, activate: bool) -> NavInput {
        NavInput {
            direction,
            activate,
            mouse_active: false,
        }
    }

    #[test]
    fn first_press_only_shows_the_focus() {
        let mut nav = NavState::default();
        frame_with_zones(&mut nav, NavInput::default());
        assert!(!nav.visible());
        frame_with_zones(&mut nav, press(Some(Dir::Down), false));
        assert!(nav.visible());
        nav.begin_frame(NavInput::default());
        let (focused, _) = nav.claim(column()[0]);
        assert!(focused);
    }

    #[test]
    fn keyboard_completes_pad_input_without_overriding_it() {
        let pad = press(Some(Dir::Left), false);
        let merged = pad.with_keyboard(Some(Dir::Down), true);
        assert_eq!(merged.direction, Some(Dir::Left));
        assert!(merged.activate);
        let idle = press(None, false).with_keyboard(Some(Dir::Up), false);
        assert_eq!(idle.direction, Some(Dir::Up));
        assert!(!idle.activate);
    }

    #[test]
    fn directions_move_the_focus_and_cross_activates_it() {
        let mut nav = NavState::default();
        frame_with_zones(&mut nav, NavInput::default());
        frame_with_zones(&mut nav, press(Some(Dir::Down), false));
        nav.begin_frame(press(Some(Dir::Down), false));
        let claims: Vec<(bool, bool)> = column().into_iter().map(|zone| nav.claim(zone)).collect();
        assert_eq!(claims, [(false, false), (true, false), (false, false)]);
        frame_with_zones(&mut nav, NavInput::default());
        nav.begin_frame(press(None, true));
        let claims: Vec<(bool, bool)> = column().into_iter().map(|zone| nav.claim(zone)).collect();
        assert_eq!(claims, [(false, false), (true, true), (false, false)]);
    }

    #[test]
    fn mouse_movement_hides_the_focus() {
        let mut nav = NavState::default();
        frame_with_zones(&mut nav, NavInput::default());
        frame_with_zones(&mut nav, press(Some(Dir::Down), false));
        assert!(nav.visible());
        nav.begin_frame(NavInput {
            mouse_active: true,
            ..NavInput::default()
        });
        assert!(!nav.visible());
        assert_eq!(nav.claim(column()[0]), (false, false));
    }

    #[test]
    fn focus_follows_its_element_when_others_appear_or_vanish() {
        let frame = |nav: &mut NavState, input: NavInput, rows: &[f32]| {
            nav.begin_frame(input);
            rows.iter()
                .map(|&y| nav.claim(zone(0.0, y)).0)
                .collect::<Vec<bool>>()
        };
        let idle = NavInput::default();
        let down = press(Some(Dir::Down), false);
        let mut nav = NavState::default();
        frame(&mut nav, idle, &[0.0, 20.0, 40.0]);
        frame(&mut nav, down, &[0.0, 20.0, 40.0]);
        frame(&mut nav, down, &[0.0, 20.0, 40.0]);
        frame(&mut nav, down, &[0.0, 20.0, 40.0]);
        frame(&mut nav, idle, &[20.0, 40.0]);
        assert_eq!(frame(&mut nav, idle, &[20.0, 40.0]), [false, true]);
        frame(&mut nav, idle, &[0.0, 20.0, 40.0]);
        assert_eq!(
            frame(&mut nav, idle, &[0.0, 20.0, 40.0]),
            [false, false, true]
        );
        frame(&mut nav, idle, &[0.0, 20.0]);
        assert_eq!(frame(&mut nav, idle, &[0.0, 20.0]), [false, true]);
    }

    #[test]
    fn reset_returns_the_focus_to_the_first_zone() {
        let mut nav = NavState::default();
        frame_with_zones(&mut nav, NavInput::default());
        frame_with_zones(&mut nav, press(Some(Dir::Down), false));
        frame_with_zones(&mut nav, press(Some(Dir::Down), false));
        nav.reset();
        nav.begin_frame(NavInput::default());
        assert_eq!(nav.claim(column()[0]), (true, false));
    }
}
