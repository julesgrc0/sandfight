use crate::arm_hold::{ArmHold, ArmSample};
use crate::bindings::Action;
use crate::hardware::Hardware;
use crate::input::FrameInput;
use crate::layout::Rect;
use crate::touch_settings::TouchControls;
use crate::zoom_sensitivity::ZoomSensitivity;
use std::collections::HashMap;

pub type Point = (f32, f32);

const DPAD_SLACK: f32 = 0.6;
const DPAD_DIGGING_SLACK: f32 = 0.75;
const FACE_SLACK: f32 = 1.2;
const BUTTON_SLACK: f32 = 0.35;
const REAL_INPUT_GRACE_SECONDS: f64 = 1.0;
const PINCH_START: f32 = 1.05;
const FUSE_COUNT: u8 = 5;
const ABSORB_SECONDS: f64 = 0.5;
const PART_COUNT: usize = PadControl::Fuse as usize + 2;
pub const MOUSE_FINGER: i32 = -1;
pub const MAX_TOUCH_DOWNS: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TouchPoint {
    pub id: i32,
    pub position: Point,
}

pub fn with_missed_taps(mut points: Vec<TouchPoint>, downs: Vec<TouchPoint>) -> Vec<TouchPoint> {
    let present = points.len();
    for down in downs {
        match points.iter().position(|point| point.id == down.id) {
            Some(index) if index < present => {}
            Some(index) => points[index] = down,
            None => points.push(down),
        }
    }
    points
}

pub fn remember_tap(downs: &mut Vec<TouchPoint>, down: TouchPoint) {
    if downs.len() == MAX_TOUCH_DOWNS {
        downs.remove(0);
    }
    downs.push(down);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PadControl {
    Cross,
    Circle,
    Square,
    Triangle,
    L1,
    R1,
    Options,
    Chat,
    Fuse,
}

impl PadControl {
    pub fn action(self) -> Option<Action> {
        match self {
            PadControl::Cross => Some(Action::Fire),
            PadControl::Circle => Some(Action::Jump),
            PadControl::Square => Some(Action::Backflip),
            PadControl::Triangle => Some(Action::WeaponMenu),
            PadControl::L1 => Some(Action::ZoomOut),
            PadControl::R1 => Some(Action::ZoomIn),
            PadControl::Chat => Some(Action::QuickChat),
            PadControl::Options | PadControl::Fuse => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DpadState {
    pub left: bool,
    pub right: bool,
    pub up: bool,
    pub down: bool,
}

impl DpadState {
    pub fn any(self) -> bool {
        self.left || self.right || self.up || self.down
    }

    fn merge(&mut self, other: DpadState) {
        self.left |= other.left;
        self.right |= other.right;
        self.up |= other.up;
        self.down |= other.down;
    }

    fn actions(self) -> Vec<Action> {
        let mut actions = Vec::new();
        for (held, action) in [
            (self.left, Action::Left),
            (self.right, Action::Right),
            (self.up, Action::AimUp),
            (self.down, Action::AimDown),
        ] {
            if held {
                actions.push(action);
            }
        }
        actions
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PadPart {
    Dpad,
    Button(PadControl),
}

impl PadPart {
    fn slot(self) -> usize {
        match self {
            PadPart::Dpad => 0,
            PadPart::Button(control) => control as usize + 1,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PadParts(u16);

impl PadParts {
    pub const ALL: PadParts = PadParts((1 << PART_COUNT) - 1);

    pub fn contains(self, part: PadPart) -> bool {
        self.0 & (1 << part.slot()) != 0
    }

    pub fn insert(&mut self, part: PadPart) {
        self.0 |= 1 << part.slot();
    }

    pub fn without(self, part: PadPart) -> PadParts {
        PadParts(self.0 & !(1 << part.slot()))
    }

    pub fn intersection(self, other: PadParts) -> PadParts {
        PadParts(self.0 & other.0)
    }
}

pub fn pad_parts(mode: TouchControls) -> PadParts {
    if mode != TouchControls::Never {
        return PadParts::ALL;
    }
    let mut parts = PadParts::default();
    parts.insert(PadPart::Button(PadControl::Options));
    parts
}

#[derive(Default)]
pub struct PadMemory {
    last_shown: [Option<f64>; PART_COUNT],
}

impl PadMemory {
    pub fn absorbing(&mut self, now: f64, shown: PadParts) -> PadParts {
        let mut gone = PadParts::default();
        for (slot, last) in self.last_shown.iter_mut().enumerate() {
            let bit = 1 << slot;
            if shown.0 & bit != 0 {
                *last = Some(now);
            } else if last.is_some_and(|seen| now - seen < ABSORB_SECONDS) {
                gone.0 |= bit;
            }
        }
        gone
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dpad {
    pub center: Point,
    pub size: f32,
}

impl Dpad {
    pub fn dead_zone(&self, digging: bool) -> f32 {
        let parts = if digging { 8.0 } else { 6.0 };
        self.size / parts
    }

    pub fn bounds(&self) -> Rect {
        square_bounds(self.center, self.size)
    }

    fn state_at(&self, point: Point, slack: f32, digging: bool) -> Option<DpadState> {
        let dx = point.0 - self.center.0;
        let dy = point.1 - self.center.1;
        if dx.abs().max(dy.abs()) > self.size * slack {
            return None;
        }
        let dead = self.dead_zone(digging);
        Some(DpadState {
            left: dx < -dead,
            right: dx > dead,
            up: dy < -dead,
            down: dy > dead,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Face {
    pub center: Point,
    pub offset: f32,
    pub radius: f32,
}

impl Face {
    pub fn button_center(&self, control: PadControl) -> Option<Point> {
        let (dx, dy) = match control {
            PadControl::Triangle => (0.0, -self.offset),
            PadControl::Cross => (0.0, self.offset),
            PadControl::Circle => (self.offset, 0.0),
            PadControl::Square => (-self.offset, 0.0),
            _ => return None,
        };
        Some((self.center.0 + dx, self.center.1 + dy))
    }

    pub fn button_bounds(&self, control: PadControl) -> Option<Rect> {
        self.button_center(control)
            .map(|center| square_bounds(center, self.radius * 2.0))
    }

    fn control_at(&self, point: Point, allowed: impl Fn(PadControl) -> bool) -> Option<PadControl> {
        FACE_CONTROLS
            .iter()
            .filter(|control| allowed(**control))
            .filter_map(|control| {
                let center = self.button_center(*control)?;
                let distance = (point.0 - center.0).hypot(point.1 - center.1);
                (distance <= self.radius * FACE_SLACK).then_some((*control, distance))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(control, _)| control)
    }
}

pub const FACE_CONTROLS: [PadControl; 4] = [
    PadControl::Triangle,
    PadControl::Circle,
    PadControl::Cross,
    PadControl::Square,
];

fn distance_to_rect(point: Point, rect: &Rect) -> f32 {
    let beyond = |value: f32, start: i32, length: i32| {
        (start as f32 - value)
            .max(value - (start + length) as f32)
            .max(0.0)
    };
    beyond(point.0, rect.x, rect.w).hypot(beyond(point.1, rect.y, rect.h))
}

fn square_bounds(center: Point, size: f32) -> Rect {
    Rect {
        x: (center.0 - size / 2.0).floor() as i32,
        y: (center.1 - size / 2.0).floor() as i32,
        w: size.ceil() as i32,
        h: size.ceil() as i32,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PadLayout {
    pub dpad: Dpad,
    pub face: Face,
    pub buttons: Vec<(PadControl, Rect)>,
    pub shown: PadParts,
    pub idle: PadParts,
    pub absorbing: PadParts,
    pub ring_floor: f32,
    pub fine: bool,
    pub sights_only: bool,
}

pub fn options_rect(screen: (i32, i32), top: i32) -> Rect {
    let unit = screen.0.min(screen.1) as f32;
    let gap = unit * 0.02;
    let width = (unit * 0.18).round() as i32;
    Rect {
        x: (screen.0 as f32 / 2.0).round() as i32 - width / 2,
        y: top + gap.round() as i32,
        w: width,
        h: (unit * 0.07).round() as i32,
    }
}

pub fn chat_rect(screen: (i32, i32), top: i32) -> Rect {
    let options = options_rect(screen, top);
    let unit = screen.0.min(screen.1) as f32;
    Rect {
        x: options.x + options.w + (unit * 0.02).round() as i32,
        ..options
    }
}

pub fn pad_layout(screen: (i32, i32), top: i32, bottom_left: i32) -> PadLayout {
    let width = screen.0 as f32;
    let height = screen.1 as f32;
    let unit = width.min(height);
    let inset_x = unit * 0.07;
    let inset_y = unit * 0.05;
    let gap = unit * 0.02;
    let dpad_size = unit * 0.34;
    let dpad = Dpad {
        center: (
            inset_x + dpad_size / 2.0,
            height - inset_y - bottom_left as f32 - dpad_size / 2.0,
        ),
        size: dpad_size,
    };
    let extent = unit * 0.38;
    let face = Face {
        center: (
            width - inset_x - extent / 2.0,
            height - inset_y - extent / 2.0,
        ),
        offset: extent * 0.3,
        radius: extent * 0.2,
    };
    let shoulder_w = (unit * 0.2).round() as i32;
    let shoulder_h = (unit * 0.09).round() as i32;
    let step = shoulder_h + gap.round() as i32;
    let left = inset_x.round() as i32;
    let right = (width - inset_x).round() as i32 - shoulder_w;
    let first_row = top + gap.round() as i32;
    let shoulder = |x: i32, row: i32| Rect {
        x,
        y: first_row + step * row,
        w: shoulder_w,
        h: shoulder_h,
    };
    let options = options_rect(screen, top);
    PadLayout {
        dpad,
        face,
        buttons: vec![
            (PadControl::L1, shoulder(left, 0)),
            (PadControl::R1, shoulder(right, 0)),
            (PadControl::Fuse, shoulder(right, 1)),
            (PadControl::Options, options),
            (PadControl::Chat, chat_rect(screen, top)),
        ],
        shown: PadParts::ALL,
        idle: PadParts::default(),
        absorbing: PadParts::default(),
        ring_floor: height - bottom_left as f32,
        fine: false,
        sights_only: false,
    }
}

impl PadLayout {
    pub fn shifted(mut self, dx: i32, dy: i32) -> PadLayout {
        let moved = |point: Point| (point.0 + dx as f32, point.1 + dy as f32);
        self.dpad.center = moved(self.dpad.center);
        self.face.center = moved(self.face.center);
        for (_, rect) in &mut self.buttons {
            *rect = rect.shifted(dx, dy);
        }
        self.ring_floor += dy as f32;
        self
    }

    fn every_part(&self) -> impl Iterator<Item = (PadPart, Rect)> + '_ {
        let face = FACE_CONTROLS.into_iter().filter_map(|control| {
            let rect = self.face.button_bounds(control)?;
            Some((PadPart::Button(control), rect))
        });
        std::iter::once((PadPart::Dpad, self.dpad.bounds()))
            .chain(face)
            .chain(
                self.buttons
                    .iter()
                    .map(|(control, rect)| (PadPart::Button(*control), *rect)),
            )
    }

    pub fn parts(&self) -> Vec<(PadPart, Rect)> {
        self.every_part()
            .filter(|(part, _)| self.shown.contains(*part))
            .collect()
    }

    pub fn enabled_parts(&self, blocked: Option<&Rect>) -> Vec<(PadPart, Rect)> {
        self.parts()
            .into_iter()
            .filter(|(_, rect)| blocked.is_none_or(|area| !rect.intersects(area)))
            .collect()
    }

    pub fn hit(&self, point: Point, blocked: Option<&Rect>, digging: bool) -> Option<PadHit> {
        self.hit_among(self.shown, point, blocked, digging)
            .or_else(|| {
                self.hit_among(self.absorbing, point, blocked, digging)
                    .map(|_| PadHit::Absorbed)
            })
    }

    fn hit_among(
        &self,
        parts: PadParts,
        point: Point,
        blocked: Option<&Rect>,
        digging: bool,
    ) -> Option<PadHit> {
        let enabled: Vec<PadPart> = self
            .every_part()
            .filter(|(part, _)| parts.contains(*part))
            .filter(|(_, rect)| blocked.is_none_or(|area| !rect.intersects(area)))
            .map(|(part, _)| part)
            .collect();
        let has = |part: PadPart| enabled.contains(&part);
        if has(PadPart::Dpad)
            && let Some(state) = self.dpad.state_at(point, DPAD_SLACK, digging)
        {
            return Some(PadHit::Dpad(state));
        }
        if let Some(control) = self
            .face
            .control_at(point, |control| has(PadPart::Button(control)))
        {
            return Some(PadHit::Control(control));
        }
        let unblocked = blocked.is_none_or(|area| !area.contains(point));
        let button = self
            .buttons
            .iter()
            .filter(|(control, _)| unblocked && has(PadPart::Button(*control)))
            .filter_map(|(control, rect)| {
                let distance = if rect.contains(point) {
                    -1.0
                } else {
                    distance_to_rect(point, rect)
                };
                (distance <= rect.h as f32 * BUTTON_SLACK).then_some((*control, distance))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(control, _)| PadHit::Control(control));
        let ring_free = point.1 < self.ring_floor && unblocked;
        button.or_else(|| {
            (digging && ring_free && has(PadPart::Dpad))
                .then(|| self.dpad.state_at(point, DPAD_DIGGING_SLACK, digging))
                .flatten()
                .map(PadHit::Dpad)
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PadHit {
    Dpad(DpadState),
    Control(PadControl),
    Absorbed,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FieldInput {
    pub fingers: usize,
    pub mouse: Point,
    pub mouse_delta: Point,
    pub left_down: bool,
    pub left_pressed: bool,
    pub panning: bool,
    pub pinch: Option<f32>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TouchFrame {
    pub touching: bool,
    pub actions_down: Vec<Action>,
    pub actions_pressed: Vec<Action>,
    pub options_pressed: bool,
    pub held_controls: Vec<PadControl>,
    pub dpad: DpadState,
    pub field: FieldInput,
    pub arm_ring: Option<f32>,
    pub arm_dark: bool,
    pub sights_hint: bool,
    pub tapped: bool,
    pub toggled: bool,
}

fn merge_actions(target: &mut Vec<Action>, extra: &[Action]) {
    for action in extra {
        if !target.contains(action) {
            target.push(*action);
        }
    }
}

impl TouchFrame {
    pub fn pause_requested(&self) -> bool {
        self.options_pressed
    }

    pub fn apply(&self, frame: &mut FrameInput) {
        merge_actions(&mut frame.actions_down, &self.actions_down);
        merge_actions(&mut frame.actions_pressed, &self.actions_pressed);
        if !self.touching {
            return;
        }
        if self.field.fingers > 0 {
            frame.mouse = self.field.mouse;
        }
        frame.mouse_delta = self.field.mouse_delta;
        frame.left_down = self.field.left_down;
        frame.left_pressed = self.field.left_pressed;
        frame.right_down = self.field.panning;
        frame.right_pressed = false;
        frame.right_released = false;
        frame.wheel = 0.0;
        frame.pinch = self.field.pinch;
    }
}

#[derive(Clone, Copy)]
struct PinchReference {
    pair: [i32; 2],
    spread: f32,
    engaged: bool,
}

#[derive(Default)]
pub struct TouchTracker {
    arm: ArmHold,
    pad_fingers: Vec<i32>,
    field_fingers: Vec<i32>,
    positions: HashMap<i32, Point>,
    previous_controls: Vec<PadControl>,
    previous_actions: Vec<Action>,
    previous_centroid: Option<Point>,
    pinch_reference: Option<PinchReference>,
    zoom_sensitivity: ZoomSensitivity,
    gesture_spent: bool,
    field_was_down: bool,
}

pub struct PadContext<'a> {
    pub layout: &'a PadLayout,
    pub blocked: Option<Rect>,
    pub fuse_seconds: u8,
    pub digging: bool,
    pub seconds: f32,
}

fn next_fuse(current: u8) -> u8 {
    current % FUSE_COUNT + 1
}

fn fuse_action(seconds: u8) -> Action {
    match seconds {
        1 => Action::Fuse1,
        2 => Action::Fuse2,
        3 => Action::Fuse3,
        4 => Action::Fuse4,
        _ => Action::Fuse5,
    }
}

fn distance(a: Point, b: Point) -> f32 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

fn midpoint(a: Point, b: Point) -> Point {
    ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0)
}

impl TouchTracker {
    pub fn set_zoom_sensitivity(&mut self, sensitivity: ZoomSensitivity) {
        self.zoom_sensitivity = sensitivity;
    }

    pub fn update(&mut self, points: &[TouchPoint], pad: Option<&PadContext>) -> TouchFrame {
        self.forget_lifted(points);
        for point in points {
            if self.pad_fingers.contains(&point.id) || self.field_fingers.contains(&point.id) {
                continue;
            }
            let on_pad = pad.is_some_and(|context| {
                context
                    .layout
                    .hit(point.position, context.blocked.as_ref(), context.digging)
                    .is_some()
            });
            if on_pad {
                self.pad_fingers.push(point.id);
            } else {
                self.field_fingers.push(point.id);
            }
        }
        self.positions = points.iter().map(|p| (p.id, p.position)).collect();
        let mut frame = TouchFrame {
            touching: !points.is_empty(),
            ..TouchFrame::default()
        };
        if let Some(context) = pad {
            self.read_pad(context, &mut frame);
        } else {
            self.previous_controls.clear();
            self.previous_actions.clear();
            self.arm = ArmHold::default();
        }
        frame.field = self.read_field();
        frame
    }

    fn forget_lifted(&mut self, points: &[TouchPoint]) {
        let present = |id: &i32| points.iter().any(|point| point.id == *id);
        self.pad_fingers.retain(present);
        self.field_fingers.retain(present);
    }

    fn read_pad(&mut self, context: &PadContext, frame: &mut TouchFrame) {
        let mut dpad = DpadState::default();
        let mut controls = Vec::new();
        let mut arm_finger = None;
        for id in &self.pad_fingers {
            let Some(position) = self.positions.get(id) else {
                continue;
            };
            match context
                .layout
                .hit(*position, context.blocked.as_ref(), context.digging)
            {
                Some(PadHit::Dpad(state)) => dpad.merge(state),
                Some(PadHit::Control(control)) => {
                    if control == PadControl::Triangle {
                        arm_finger.get_or_insert(*id);
                    }
                    if !controls.contains(&control) {
                        controls.push(control);
                    }
                }
                _ => {}
            }
        }
        let newly = |control: PadControl, previous: &[PadControl]| {
            controls.contains(&control) && !previous.contains(&control)
        };
        let arm = self.arm.step(
            ArmSample {
                shown: context
                    .layout
                    .shown
                    .contains(PadPart::Button(PadControl::Triangle)),
                fine: context.layout.fine,
                sights_only: context.layout.sights_only,
                finger: arm_finger,
                seconds: context.seconds,
            },
            |finger| self.positions.contains_key(&finger),
        );
        let mut held = controls.clone();
        if arm.fine && !held.contains(&PadControl::Triangle) {
            held.push(PadControl::Triangle);
        }
        let mut down = dpad.actions();
        down.extend(
            controls
                .iter()
                .filter(|control| **control != PadControl::Triangle)
                .filter_map(|control| control.action()),
        );
        if arm.weapon {
            down.push(Action::WeaponMenu);
        }
        if arm.fine {
            down.push(Action::Precise);
        }
        frame.arm_ring = arm.ring;
        frame.arm_dark = arm.dark;
        frame.sights_hint = arm.hint;
        let mut pressed: Vec<Action> = down
            .iter()
            .copied()
            .filter(|action| !self.previous_actions.contains(action))
            .collect();
        if newly(PadControl::Fuse, &self.previous_controls) {
            pressed.push(fuse_action(next_fuse(context.fuse_seconds)));
        }
        frame.options_pressed = newly(PadControl::Options, &self.previous_controls);
        let idle = context.layout.idle;
        let pushed_button = controls.iter().any(|control| {
            !idle.contains(PadPart::Button(*control)) && !self.previous_controls.contains(control)
        });
        let pushed_arm = !idle.contains(PadPart::Dpad)
            && dpad.actions().iter().any(|action| pressed.contains(action));
        frame.tapped = pushed_button || pushed_arm;
        frame.toggled = arm.toggled;
        self.previous_actions.clone_from(&down);
        self.previous_controls.clone_from(&controls);
        frame.actions_down = down;
        frame.actions_pressed = pressed;
        frame.held_controls = held;
        frame.dpad = dpad;
    }

    fn read_field(&mut self) -> FieldInput {
        let positions: Vec<Point> = self
            .field_fingers
            .iter()
            .filter_map(|id| self.positions.get(id).copied())
            .collect();
        let mut field = FieldInput {
            fingers: positions.len(),
            ..FieldInput::default()
        };
        match positions.as_slice() {
            [] => {
                self.gesture_spent = false;
                self.field_was_down = false;
                self.previous_centroid = None;
                self.pinch_reference = None;
            }
            [single] => {
                field.mouse = *single;
                if !self.gesture_spent {
                    field.left_down = true;
                    field.left_pressed = !self.field_was_down;
                }
                self.field_was_down = field.left_down;
                self.previous_centroid = None;
                self.pinch_reference = None;
            }
            [first, second, ..] => {
                let pair = [self.field_fingers[0], self.field_fingers[1]];
                self.gesture_spent = true;
                self.field_was_down = false;
                let center = midpoint(*first, *second);
                field.mouse = center;
                field.panning = true;
                if let Some(previous) = self.previous_centroid {
                    field.mouse_delta = (center.0 - previous.0, center.1 - previous.1);
                }
                self.previous_centroid = Some(center);
                field.pinch = self.pinch(pair, distance(*first, *second));
            }
        }
        field
    }

    fn pinch(&mut self, pair: [i32; 2], spread: f32) -> Option<f32> {
        if !(spread.is_finite() && spread > 0.0) {
            self.pinch_reference = None;
            return None;
        }
        let Some(reference) = self.pinch_reference.filter(|held| held.pair == pair) else {
            self.pinch_reference = Some(PinchReference {
                pair,
                spread,
                engaged: false,
            });
            return None;
        };
        let change = (spread / reference.spread).max(reference.spread / spread);
        if !reference.engaged && change < PINCH_START {
            return None;
        }
        self.pinch_reference = Some(PinchReference {
            pair,
            spread,
            engaged: true,
        });
        if !reference.engaged {
            return Some(1.0);
        }
        let ratio =
            (spread / reference.spread).powf(f32::from(self.zoom_sensitivity.percent()) / 100.0);
        ratio.is_finite().then_some(ratio)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MouseButtonState {
    pub position: Point,
    pub down: bool,
    pub pressed: bool,
}

#[derive(Default)]
pub struct MouseFinger {
    active: bool,
}

impl MouseFinger {
    pub fn update(
        &mut self,
        mode: TouchControls,
        button: MouseButtonState,
        on_pad: bool,
    ) -> Option<TouchPoint> {
        let started = button.pressed && on_pad;
        let kept = self.active && button.down && !button.pressed;
        self.active = mode == TouchControls::Always && (started || kept);
        self.active.then_some(TouchPoint {
            id: MOUSE_FINGER,
            position: button.position,
        })
    }

    pub fn release(&mut self) {
        self.active = false;
    }
}

#[derive(Default)]
pub struct PadVisibility {
    coarse: bool,
    shown: bool,
    last_touch: Option<f64>,
}

impl PadVisibility {
    pub fn set_coarse(&mut self, coarse: bool) {
        self.coarse = coarse;
    }

    pub fn update(
        &mut self,
        mode: TouchControls,
        touching: bool,
        real_input: bool,
        hardware: Hardware,
        now: f64,
    ) -> bool {
        match mode {
            TouchControls::Always => true,
            TouchControls::Never => self.coarse && !hardware.replaces_the_pad(),
            TouchControls::Auto => {
                if hardware.replaces_the_pad() {
                    self.shown = false;
                } else if self.coarse {
                    self.shown = true;
                } else if touching {
                    self.shown = true;
                    self.last_touch = Some(now);
                } else if real_input
                    && self
                        .last_touch
                        .is_none_or(|last| now - last > REAL_INPUT_GRACE_SECONDS)
                {
                    self.shown = false;
                }
                self.shown
            }
        }
    }
}

pub fn real_input_used(frame: &FrameInput) -> bool {
    !frame.down.is_empty()
        || frame.mouse_delta != (0.0, 0.0)
        || frame.wheel != 0.0
        || frame.left_down
        || frame.right_down
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arm_hold::{ARM_HOLD_SECONDS, ARM_RING_SHOWN_SECONDS};
    use crate::controls::BattleControls;
    use crate::pad_needs::{PadMoment, PadNeeds, pad_show};
    use crate::test_game::{game_in_action, game_in_turn_intro};
    use sf_game::{Game, Motion, PRECISE_AIM_TICKS, Phase, Unit};

    const SCREEN: (i32, i32) = (844, 390);
    const TOP: i32 = 22;
    const BOTTOM_LEFT: i32 = 36;

    fn layout() -> PadLayout {
        pad_layout(SCREEN, TOP, BOTTOM_LEFT)
    }

    fn touch(id: i32, x: f32, y: f32) -> TouchPoint {
        TouchPoint {
            id,
            position: (x, y),
        }
    }

    fn context(layout: &PadLayout) -> PadContext<'_> {
        PadContext {
            layout,
            blocked: None,
            fuse_seconds: 3,
            digging: false,
            seconds: 1.0 / 60.0,
        }
    }

    fn at(layout: &PadLayout, control: PadControl) -> Point {
        if let Some(center) = layout.face.button_center(control) {
            return center;
        }
        let rect = layout
            .buttons
            .iter()
            .find(|(candidate, _)| *candidate == control)
            .unwrap()
            .1;
        (
            rect.x as f32 + rect.w as f32 / 2.0,
            rect.y as f32 + rect.h as f32 / 2.0,
        )
    }

    fn run(tracker: &mut TouchTracker, layout: &PadLayout, points: &[TouchPoint]) -> TouchFrame {
        tracker.update(points, Some(&context(layout)))
    }

    fn digging(layout: &PadLayout) -> PadContext<'_> {
        PadContext {
            digging: true,
            ..context(layout)
        }
    }

    fn off_center(layout: &PadLayout, dx: f32, dy: f32) -> Point {
        let dpad = layout.dpad;
        (
            dpad.center.0 + dx * dpad.size,
            dpad.center.1 + dy * dpad.size,
        )
    }

    fn pad_state(context: &PadContext, point: Point) -> DpadState {
        TouchTracker::default()
            .update(&[touch(1, point.0, point.1)], Some(context))
            .dpad
    }

    #[test]
    fn a_part_can_be_taken_away() {
        let arm = PadPart::Button(PadControl::Triangle);
        let parts = PadParts::ALL.without(arm);
        assert!(!parts.contains(arm));
        assert!(parts.contains(PadPart::Dpad));
        assert_eq!(parts.without(arm), parts);
    }

    #[test]
    fn drilling_widens_the_pad() {
        let layout = layout();
        for (dx, dy) in [(-0.7, 0.0), (0.7, 0.0), (0.0, -0.7)] {
            let point = off_center(&layout, dx, dy);
            assert!(!pad_state(&context(&layout), point).any(), "{dx} {dy}");
            assert!(pad_state(&digging(&layout), point).any(), "{dx} {dy}");
        }
        let beyond = off_center(&layout, 0.8, 0.0);
        assert!(!pad_state(&digging(&layout), beyond).any());

        let mut tracker = TouchTracker::default();
        let near = off_center(&layout, 0.55, 0.0);
        tracker.update(&[touch(1, near.0, near.1)], Some(&context(&layout)));
        let ring = off_center(&layout, 0.7, 0.0);
        let held = tracker.update(&[touch(1, ring.0, ring.1)], Some(&context(&layout)));
        assert!(!held.dpad.any());
        let held = tracker.update(&[touch(1, ring.0, ring.1)], Some(&digging(&layout)));
        assert!(held.dpad.right);
        assert_eq!(held.field.fingers, 0);
    }

    #[test]
    fn buttons_win_over_the_wider_pad() {
        let mut layout = layout();
        let ring = off_center(&layout, 0.7, 0.0);
        let inner = off_center(&layout, 0.55, 0.0);
        let button = Rect {
            x: inner.0 as i32 - 2,
            y: inner.1 as i32 - 10,
            w: (ring.0 - inner.0) as i32 + 12,
            h: 20,
        };
        for (control, rect) in &mut layout.buttons {
            if *control == PadControl::Chat {
                *rect = button;
            }
        }
        assert_eq!(
            layout.hit(ring, None, true),
            Some(PadHit::Control(PadControl::Chat))
        );
        assert!(matches!(
            layout.hit(inner, None, true),
            Some(PadHit::Dpad(_))
        ));
    }

    #[test]
    fn the_wider_pad_leaves_the_weapon_card_and_menus_alone() {
        let layout = layout();
        let card_top = (SCREEN.1 - BOTTOM_LEFT) as f32;
        let on_card = (layout.dpad.center.0, card_top + 1.0);
        assert!(on_card.1 - layout.dpad.center.1 <= layout.dpad.size * 0.75);
        assert_eq!(layout.hit(on_card, None, true), None);
        let ring = off_center(&layout, 0.7, 0.0);
        let menu = Rect {
            x: ring.0 as i32 - 1,
            y: ring.1 as i32 - 1,
            w: 40,
            h: 40,
        };
        assert!(!menu.intersects(&layout.dpad.bounds()));
        assert_eq!(layout.hit(ring, Some(&menu), true), None);
    }

    #[test]
    fn the_pad_keeps_its_size_on_screen() {
        let layout = layout();
        let resting = layout.clone();
        let point = off_center(&layout, -0.7, 0.0);
        pad_state(&digging(&layout), point);
        assert_eq!(layout, resting);
        assert_eq!(layout, pad_layout(SCREEN, TOP, BOTTOM_LEFT));
        assert_eq!(layout.dpad.bounds().w, layout.dpad.size.ceil() as i32);
    }

    #[test]
    fn diagonals_are_easier_while_drilling() {
        let layout = layout();
        let slanted = off_center(&layout, 0.3, 0.145);
        let resting = pad_state(&context(&layout), slanted);
        assert!(resting.right && !resting.down);
        let dug = pad_state(&digging(&layout), slanted);
        assert!(dug.right && dug.down);
        let diagonals = |context: &PadContext| {
            (0..360)
                .filter(|degrees| {
                    let angle = (*degrees as f32).to_radians();
                    let point = off_center(&layout, 0.4 * angle.cos(), 0.4 * angle.sin());
                    let state = pad_state(context, point);
                    (state.left || state.right) && (state.up || state.down)
                })
                .count()
        };
        let resting = diagonals(&context(&layout));
        let dug = diagonals(&digging(&layout));
        assert!(dug > resting, "{resting} {dug}");
    }

    #[test]
    fn pad_parts_never_touch_the_hud() {
        use crate::hud::{hud_layout_for, weapon_card_band};
        use crate::layout::ui_scale;
        for ((screen, coarse), players) in [
            ((640, 360), false),
            ((844, 390), false),
            ((844, 390), true),
            ((740, 360), true),
            ((667, 375), true),
            ((932, 430), true),
            ((1280, 720), false),
            ((1024, 768), false),
            ((2048, 1536), false),
        ]
        .into_iter()
        .flat_map(|screen| [(screen, 4), (screen, 8)])
        {
            let scale = ui_scale(screen, coarse);
            let hud = hud_layout_for(screen, scale, players);
            let layout = pad_layout(screen, hud.top_bar.h, weapon_card_band(scale));
            let mut hud_rects = vec![
                hud.top_bar,
                hud.teams,
                hud.timer,
                hud.wind,
                hud.weapon_card,
                hud.weapon_menu,
            ];
            hud_rects.extend(hud.weapon_cells.iter().copied());
            for (part, rect) in layout.parts() {
                for area in &hud_rects {
                    assert!(
                        !rect.intersects(area),
                        "{screen:?} {part:?} {rect:?} {area:?}"
                    );
                }
            }
        }
    }

    fn face_part(part: PadPart) -> bool {
        matches!(part, PadPart::Button(control) if FACE_CONTROLS.contains(&control))
    }

    #[test]
    fn layouts_never_overlap_each_other_or_the_hud() {
        for (screen, top, card) in [
            ((844, 390), 22, 36),
            ((844, 390), 36, 72),
            ((740, 360), 36, 72),
            ((667, 375), 36, 72),
            ((667, 375), 22, 36),
            ((568, 320), 22, 36),
            ((926, 428), 22, 36),
            ((1280, 720), 44, 72),
            ((1920, 1080), 44, 72),
            ((2400, 1080), 44, 72),
        ] {
            let layout = pad_layout(screen, top, card);
            let weapon_card = Rect {
                x: 0,
                y: screen.1 - card,
                w: card * 5,
                h: card,
            };
            let parts = layout.parts();
            for (index, (_, rect)) in parts.iter().enumerate() {
                assert!(!rect.intersects(&weapon_card), "{screen:?} {rect:?}");
                assert!(rect.y >= top, "{screen:?} {rect:?}");
                assert!(rect.x >= 0 && rect.x + rect.w <= screen.0, "{screen:?}");
                assert!(rect.y + rect.h <= screen.1, "{screen:?}");
                for (other_part, other) in parts.iter().skip(index + 1) {
                    if face_part(parts[index].0) && face_part(*other_part) {
                        continue;
                    }
                    assert!(!rect.intersects(other), "{screen:?} {rect:?} {other:?}");
                }
            }
        }
    }

    #[test]
    fn chat_button_does_not_overlap_the_pad() {
        use crate::hud::{hud_layout, weapon_card_band};
        use crate::layout::ui_scale;
        for screen in [(844, 390), (740, 360), (667, 375), (640, 360)] {
            let scale = ui_scale(screen, true);
            let hud = hud_layout(screen, scale);
            let layout = pad_layout(screen, hud.top_bar.h, weapon_card_band(scale));
            let chat = layout
                .buttons
                .iter()
                .find(|(control, _)| *control == PadControl::Chat)
                .unwrap()
                .1;
            let options = options_rect(screen, hud.top_bar.h);
            assert!(chat.x >= options.x + options.w, "{screen:?}");
            assert_eq!((chat.y, chat.h), (options.y, options.h));
            assert!(chat.x + chat.w <= screen.0, "{screen:?}");
            for (part, rect) in layout.parts() {
                if rect != chat {
                    assert!(!chat.intersects(&rect), "{screen:?} {part:?} {rect:?}");
                }
            }
            for area in [hud.top_bar, hud.timer, hud.wind, hud.season, hud.teams] {
                assert!(!chat.intersects(&area), "{screen:?} {area:?}");
            }
        }
    }

    #[test]
    fn a_button_or_an_arm_taps_once_when_pushed_and_never_at_rest() {
        let mut layout = layout();
        let fire = at(&layout, PadControl::Cross);
        let mut tracker = TouchTracker::default();
        let down = [touch(1, fire.0, fire.1)];
        assert!(run(&mut tracker, &layout, &down).tapped);
        assert!(!run(&mut tracker, &layout, &down).tapped);
        assert!(!run(&mut tracker, &layout, &[]).tapped);
        let left = off_center(&layout, -0.4, 0.0);
        let up = off_center(&layout, 0.0, -0.4);
        assert!(run(&mut tracker, &layout, &[touch(2, left.0, left.1)]).tapped);
        assert!(run(&mut tracker, &layout, &[touch(2, up.0, up.1)]).tapped);
        assert!(!run(&mut tracker, &layout, &[touch(2, up.0, up.1)]).tapped);
        layout.idle.insert(PadPart::Button(PadControl::Cross));
        layout.idle.insert(PadPart::Dpad);
        let mut tracker = TouchTracker::default();
        assert!(!run(&mut tracker, &layout, &down).tapped);
        assert!(!run(&mut tracker, &layout, &[touch(2, left.0, left.1)]).tapped);
    }

    #[test]
    fn the_long_press_toggles_exactly_once_each_way() {
        let mut layout = layout();
        layout.fine = true;
        let arm = at(&layout, PadControl::Triangle);
        let mut tracker = TouchTracker::default();
        for finger in [1, 2] {
            let toggles = (0..60)
                .filter(|_| run(&mut tracker, &layout, &[touch(finger, arm.0, arm.1)]).toggled)
                .count();
            assert_eq!(toggles, 1, "{finger}");
            assert!(!run(&mut tracker, &layout, &[]).toggled);
        }
    }

    #[test]
    fn chat_button_presses_the_quick_chat_action_once() {
        let layout = layout();
        let point = at(&layout, PadControl::Chat);
        let mut tracker = TouchTracker::default();
        let first = run(&mut tracker, &layout, &[touch(1, point.0, point.1)]);
        assert_eq!(first.actions_pressed, [Action::QuickChat]);
        let held = run(&mut tracker, &layout, &[touch(1, point.0, point.1)]);
        assert!(held.actions_pressed.is_empty());
        assert_eq!(held.actions_down, [Action::QuickChat]);
        assert!(!first.pause_requested());
    }

    fn parts_of(parts: &[PadPart]) -> PadParts {
        let mut set = PadParts::default();
        for part in parts {
            set.insert(*part);
        }
        set
    }

    #[test]
    fn hidden_parts_leave_the_field_and_pause_still_works() {
        let mut layout = layout();
        layout.shown = parts_of(&[
            PadPart::Button(PadControl::Options),
            PadPart::Button(PadControl::Chat),
        ]);
        let center = layout.dpad.center;
        let reach = layout.dpad.size * 0.4;
        let mut tracker = TouchTracker::default();
        let frame = run(
            &mut tracker,
            &layout,
            &[touch(1, center.0 - reach, center.1)],
        );
        assert!(frame.actions_down.is_empty());
        assert_eq!(frame.field.fingers, 1);
        let fire = at(&layout, PadControl::Cross);
        let mut tracker = TouchTracker::default();
        let frame = run(&mut tracker, &layout, &[touch(1, fire.0, fire.1)]);
        assert!(frame.actions_pressed.is_empty());
        assert_eq!(frame.field.fingers, 1);
        assert_eq!(layout.enabled_parts(None).len(), 2);
        let options = at(&layout, PadControl::Options);
        let mut tracker = TouchTracker::default();
        let frame = run(&mut tracker, &layout, &[touch(1, options.0, options.1)]);
        assert!(frame.pause_requested());
    }

    #[test]
    fn face_buttons_hide_one_by_one() {
        let mut layout = layout();
        layout.shown = parts_of(&[PadPart::Button(PadControl::Cross)]);
        for control in FACE_CONTROLS {
            let point = at(&layout, control);
            let expected = (control == PadControl::Cross).then_some(PadHit::Control(control));
            assert_eq!(layout.hit(point, None, false), expected, "{control:?}");
        }
    }

    #[test]
    fn a_vanished_button_absorbs_touches_for_half_a_second() {
        let mut memory = PadMemory::default();
        let fire = PadPart::Button(PadControl::Cross);
        let shown = parts_of(&[fire]);
        let none = PadParts::default();
        assert_eq!(memory.absorbing(10.0, shown), none);
        assert_eq!(memory.absorbing(10.4, none), shown);
        assert_eq!(memory.absorbing(10.51, none), none);
        assert_eq!(memory.absorbing(20.0, none), none);
        let mut layout = layout();
        layout.shown = none;
        layout.absorbing = shown;
        let point = at(&layout, PadControl::Cross);
        assert_eq!(layout.hit(point, None, false), Some(PadHit::Absorbed));
        assert!(layout.enabled_parts(None).is_empty());
        let mut tracker = TouchTracker::default();
        let frame = run(&mut tracker, &layout, &[touch(1, point.0, point.1)]);
        assert!(frame.actions_down.is_empty() && frame.actions_pressed.is_empty());
        assert_eq!(frame.field.fingers, 0);
        layout.absorbing = none;
        let held = run(&mut tracker, &layout, &[touch(1, point.0, point.1)]);
        assert_eq!(held.field.fingers, 0);
        let again = run(&mut tracker, &layout, &[touch(2, point.0, point.1)]);
        assert_eq!(again.field.fingers, 1);
    }

    #[test]
    fn a_finger_on_a_button_that_vanishes_stays_off_the_field() {
        let mut layout = layout();
        let point = at(&layout, PadControl::Cross);
        let mut tracker = TouchTracker::default();
        let first = run(&mut tracker, &layout, &[touch(1, point.0, point.1)]);
        assert_eq!(first.actions_down, [Action::Fire]);
        layout.shown = PadParts::default();
        let held = run(&mut tracker, &layout, &[touch(1, point.0, point.1)]);
        assert!(held.actions_down.is_empty());
        assert_eq!(held.field.fingers, 0);
    }

    #[test]
    fn layout_scales_with_the_smaller_dimension() {
        let small = pad_layout((844, 390), 22, 0);
        let large = pad_layout((1688, 780), 22, 0);
        assert!((large.dpad.size / small.dpad.size - 2.0).abs() < 0.01);
        assert!((large.face.radius / small.face.radius - 2.0).abs() < 0.01);
    }

    #[test]
    fn dpad_centre_is_neutral_and_arms_map_to_actions() {
        let layout = layout();
        let center = layout.dpad.center;
        let reach = layout.dpad.size * 0.4;
        let mut tracker = TouchTracker::default();
        let frame = run(&mut tracker, &layout, &[touch(1, center.0, center.1)]);
        assert!(frame.actions_down.is_empty());
        let mut tracker = TouchTracker::default();
        let frame = run(
            &mut tracker,
            &layout,
            &[touch(1, center.0 - reach, center.1)],
        );
        assert_eq!(frame.actions_down, [Action::Left]);
        let mut tracker = TouchTracker::default();
        let frame = run(
            &mut tracker,
            &layout,
            &[touch(1, center.0 + reach, center.1)],
        );
        assert_eq!(frame.actions_down, [Action::Right]);
        let mut tracker = TouchTracker::default();
        let frame = run(
            &mut tracker,
            &layout,
            &[touch(1, center.0, center.1 - reach)],
        );
        assert_eq!(frame.actions_down, [Action::AimUp]);
        let mut tracker = TouchTracker::default();
        let frame = run(
            &mut tracker,
            &layout,
            &[touch(1, center.0, center.1 + reach)],
        );
        assert_eq!(frame.actions_down, [Action::AimDown]);
    }

    #[test]
    fn dpad_diagonals_press_two_directions() {
        let layout = layout();
        let center = layout.dpad.center;
        let reach = layout.dpad.size * 0.4;
        let mut tracker = TouchTracker::default();
        let frame = run(
            &mut tracker,
            &layout,
            &[touch(1, center.0 + reach, center.1 - reach)],
        );
        assert_eq!(frame.actions_down, [Action::Right, Action::AimUp]);
    }

    #[test]
    fn sliding_across_the_dpad_changes_direction() {
        let layout = layout();
        let center = layout.dpad.center;
        let reach = layout.dpad.size * 0.4;
        let mut tracker = TouchTracker::default();
        let first = run(
            &mut tracker,
            &layout,
            &[touch(1, center.0 - reach, center.1)],
        );
        assert_eq!(first.actions_down, [Action::Left]);
        assert_eq!(first.actions_pressed, [Action::Left]);
        let second = run(
            &mut tracker,
            &layout,
            &[touch(1, center.0, center.1 - reach)],
        );
        assert_eq!(second.actions_down, [Action::AimUp]);
        assert_eq!(second.actions_pressed, [Action::AimUp]);
        let held = run(
            &mut tracker,
            &layout,
            &[touch(1, center.0, center.1 - reach)],
        );
        assert_eq!(held.actions_down, [Action::AimUp]);
        assert!(held.actions_pressed.is_empty());
        let released = run(&mut tracker, &layout, &[]);
        assert!(released.actions_down.is_empty());
    }

    const PHONE_SCREENS: [(i32, i32); 5] =
        [(844, 390), (667, 375), (740, 360), (932, 430), (1180, 820)];

    #[test]
    fn the_face_diamond_matches_a_real_pad() {
        for screen in PHONE_SCREENS {
            let face = pad_layout(screen, TOP, BOTTOM_LEFT).face;
            let at = |control| face.button_center(control).unwrap();
            assert!(at(PadControl::Square).0 < face.center.0, "{screen:?}");
            assert!(face.center.0 < at(PadControl::Circle).0, "{screen:?}");
            assert!(at(PadControl::Triangle).1 < face.center.1, "{screen:?}");
            assert!(face.center.1 < at(PadControl::Cross).1, "{screen:?}");
        }
    }

    #[test]
    fn every_face_button_stays_inside_the_safe_area() {
        for screen in PHONE_SCREENS {
            let face = pad_layout(screen, TOP, BOTTOM_LEFT).face;
            let margin = 0.02 * screen.0.min(screen.1) as f32;
            for control in FACE_CONTROLS {
                let button = face.button_bounds(control).unwrap();
                assert!(button.x >= 0 && button.y >= 0, "{screen:?} {control:?}");
                assert!(
                    (screen.0 - button.x - button.w) as f32 >= margin,
                    "{screen:?} {control:?}"
                );
                assert!(button.y + button.h <= screen.1, "{screen:?} {control:?}");
            }
        }
    }

    #[test]
    fn face_buttons_map_to_actions() {
        let layout = layout();
        for (control, action) in [
            (PadControl::Cross, Action::Fire),
            (PadControl::Circle, Action::Jump),
            (PadControl::Square, Action::Backflip),
            (PadControl::Triangle, Action::WeaponMenu),
        ] {
            let mut tracker = TouchTracker::default();
            let point = at(&layout, control);
            let frame = run(&mut tracker, &layout, &[touch(1, point.0, point.1)]);
            assert_eq!(frame.actions_down, [action]);
            assert_eq!(frame.held_controls, [control]);
        }
    }

    #[test]
    fn shoulders_map_to_actions() {
        let layout = layout();
        for (control, action) in [
            (PadControl::L1, Action::ZoomOut),
            (PadControl::R1, Action::ZoomIn),
        ] {
            let mut tracker = TouchTracker::default();
            let point = at(&layout, control);
            let frame = run(&mut tracker, &layout, &[touch(1, point.0, point.1)]);
            assert_eq!(frame.actions_down, [action]);
        }
    }

    #[test]
    fn two_fingers_hold_dpad_and_fire_together() {
        let layout = layout();
        let center = layout.dpad.center;
        let reach = layout.dpad.size * 0.4;
        let fire = at(&layout, PadControl::Cross);
        let mut tracker = TouchTracker::default();
        let frame = run(
            &mut tracker,
            &layout,
            &[
                touch(1, center.0 + reach, center.1),
                touch(2, fire.0, fire.1),
            ],
        );
        assert_eq!(frame.actions_down, [Action::Right, Action::Fire]);
        assert_eq!(frame.field.fingers, 0);
    }

    #[test]
    fn releasing_one_finger_keeps_the_other_action() {
        let layout = layout();
        let center = layout.dpad.center;
        let reach = layout.dpad.size * 0.4;
        let fire = at(&layout, PadControl::Cross);
        let mut tracker = TouchTracker::default();
        let both = [
            touch(1, center.0 + reach, center.1),
            touch(2, fire.0, fire.1),
        ];
        run(&mut tracker, &layout, &both);
        let frame = run(&mut tracker, &layout, &both[..1]);
        assert_eq!(frame.actions_down, [Action::Right]);
        assert!(frame.actions_pressed.is_empty());
    }

    #[test]
    fn fuse_button_cycles_from_the_current_fuse() {
        let layout = layout();
        let point = at(&layout, PadControl::Fuse);
        let mut tracker = TouchTracker::default();
        let frame = run(&mut tracker, &layout, &[touch(1, point.0, point.1)]);
        assert_eq!(frame.actions_pressed, [Action::Fuse4]);
        let held = run(&mut tracker, &layout, &[touch(1, point.0, point.1)]);
        assert!(held.actions_pressed.is_empty());
        let wrapped = PadContext {
            fuse_seconds: 5,
            ..context(&layout)
        };
        let mut tracker = TouchTracker::default();
        let frame = tracker.update(&[touch(1, point.0, point.1)], Some(&wrapped));
        assert_eq!(frame.actions_pressed, [Action::Fuse1]);
    }

    #[test]
    fn options_button_requests_pause_once() {
        let layout = layout();
        let point = at(&layout, PadControl::Options);
        let mut tracker = TouchTracker::default();
        let first = run(&mut tracker, &layout, &[touch(1, point.0, point.1)]);
        assert!(first.pause_requested());
        let held = run(&mut tracker, &layout, &[touch(1, point.0, point.1)]);
        assert!(!held.pause_requested());
    }

    #[test]
    fn open_weapon_menu_disables_overlapping_controls() {
        let layout = layout();
        let blocked = layout.dpad.bounds();
        let center = layout.dpad.center;
        let mut tracker = TouchTracker::default();
        let context = PadContext {
            blocked: Some(blocked),
            ..context(&layout)
        };
        let frame = tracker.update(
            &[touch(1, center.0 - layout.dpad.size * 0.4, center.1)],
            Some(&context),
        );
        assert!(frame.actions_down.is_empty());
        assert_eq!(frame.field.fingers, 1);
        let fire = at(&layout, PadControl::Cross);
        let frame = tracker.update(&[touch(2, fire.0, fire.1)], Some(&context));
        assert_eq!(frame.actions_down, [Action::Fire]);
    }

    #[test]
    fn field_touch_acts_as_a_left_click() {
        let layout = layout();
        let mut tracker = TouchTracker::default();
        let first = run(&mut tracker, &layout, &[touch(1, 420.0, 150.0)]);
        assert_eq!(first.field.mouse, (420.0, 150.0));
        assert!(first.field.left_down && first.field.left_pressed);
        let held = run(&mut tracker, &layout, &[touch(1, 424.0, 150.0)]);
        assert!(held.field.left_down && !held.field.left_pressed);
        let up = run(&mut tracker, &layout, &[]);
        assert!(!up.field.left_down);
    }

    #[test]
    fn a_finger_that_started_on_the_pad_never_clicks_the_field() {
        let layout = layout();
        let fire = at(&layout, PadControl::Cross);
        let mut tracker = TouchTracker::default();
        run(&mut tracker, &layout, &[touch(1, fire.0, fire.1)]);
        let frame = run(&mut tracker, &layout, &[touch(1, 420.0, 150.0)]);
        assert_eq!(frame.field.fingers, 0);
        assert!(!frame.field.left_down);
        assert!(frame.actions_down.is_empty());
    }

    #[test]
    fn a_field_finger_sliding_onto_the_pad_stays_a_field_finger() {
        let layout = layout();
        let fire = at(&layout, PadControl::Cross);
        let mut tracker = TouchTracker::default();
        run(&mut tracker, &layout, &[touch(1, 420.0, 150.0)]);
        let frame = run(&mut tracker, &layout, &[touch(1, fire.0, fire.1)]);
        assert!(frame.actions_down.is_empty());
        assert_eq!(frame.field.fingers, 1);
    }

    #[test]
    fn two_field_fingers_pan_and_stop_clicking() {
        let layout = layout();
        let mut tracker = TouchTracker::default();
        let one = run(&mut tracker, &layout, &[touch(1, 400.0, 150.0)]);
        assert!(one.field.left_pressed);
        let start = run(
            &mut tracker,
            &layout,
            &[touch(1, 400.0, 150.0), touch(2, 500.0, 150.0)],
        );
        assert!(start.field.panning && !start.field.left_down);
        assert_eq!(start.field.mouse_delta, (0.0, 0.0));
        assert_eq!(start.field.mouse, (450.0, 150.0));
        let moved = run(
            &mut tracker,
            &layout,
            &[touch(1, 410.0, 160.0), touch(2, 510.0, 160.0)],
        );
        assert_eq!(moved.field.mouse_delta, (10.0, 10.0));
        assert_eq!(moved.field.pinch, None);
        let remaining = run(&mut tracker, &layout, &[touch(2, 510.0, 160.0)]);
        assert!(!remaining.field.left_down && !remaining.field.panning);
        let lifted = run(&mut tracker, &layout, &[]);
        assert!(!lifted.field.left_down);
        let again = run(&mut tracker, &layout, &[touch(3, 300.0, 100.0)]);
        assert!(again.field.left_pressed);
    }

    fn spread_pinch(tracker: &mut TouchTracker, spread: f32) -> Option<f32> {
        let pair = [touch(1, 100.0, 150.0), touch(2, 100.0 + spread, 150.0)];
        run(tracker, &layout(), &pair).field.pinch
    }

    fn pinched(percent: u16, spread: f32) -> Option<f32> {
        let mut tracker = TouchTracker::default();
        tracker.set_zoom_sensitivity(ZoomSensitivity::from_percent(percent));
        spread_pinch(&mut tracker, 100.0);
        spread_pinch(&mut tracker, 200.0);
        spread_pinch(&mut tracker, 2.0 * spread)
    }

    fn assert_pinch(pinch: Option<f32>, ratio: f32) {
        assert!(
            pinch.is_some_and(|pinch| (pinch - ratio).abs() < 1e-4),
            "{pinch:?} {ratio}"
        );
    }

    #[test]
    fn the_pinch_follows_the_sensitivity() {
        assert_pinch(pinched(100, 110.0), 1.1);
        assert_pinch(pinched(200, 110.0), 1.21);
        assert_pinch(pinched(50, 121.0), 1.1);
        assert_pinch(pinched(100, 90.0), 0.9);
        assert_pinch(pinched(100, 100.0), 1.0);
        assert_eq!(pinched(100, 0.0), None);
        assert_eq!(pinched(100, f32::NAN), None);
    }

    #[test]
    fn pinching_reports_the_change_since_the_last_frame() {
        let layout = layout();
        let mut tracker = TouchTracker::default();
        let one = run(&mut tracker, &layout, &[touch(1, 400.0, 150.0)]);
        assert_eq!(one.field.pinch, None);
        let pair = [touch(1, 400.0, 150.0), touch(2, 500.0, 150.0)];
        assert_eq!(run(&mut tracker, &layout, &pair).field.pinch, None);
        let wider = [touch(1, 400.0, 150.0), touch(2, 520.0, 150.0)];
        assert_pinch(run(&mut tracker, &layout, &wider).field.pinch, 1.0);
        let widest = [touch(1, 400.0, 150.0), touch(2, 544.0, 150.0)];
        assert_pinch(run(&mut tracker, &layout, &widest).field.pinch, 1.2);
        assert_pinch(run(&mut tracker, &layout, &widest).field.pinch, 1.0);
    }

    #[test]
    fn a_two_finger_pan_never_zooms() {
        let layout = layout();
        let mut tracker = TouchTracker::default();
        for step in 0..60_u8 {
            let x = 300.0 + 3.0 * f32::from(step);
            let pair = [touch(1, x, 150.0), touch(2, x + 100.0, 150.0)];
            assert_eq!(run(&mut tracker, &layout, &pair).field.pinch, None);
        }
    }

    #[test]
    fn a_trembling_pair_never_zooms() {
        let mut tracker = TouchTracker::default();
        for step in 0..60 {
            let spread = [100.0, 103.0, 100.0, 97.0][step % 4];
            assert_eq!(spread_pinch(&mut tracker, spread), None);
        }
    }

    #[test]
    fn an_engaged_pinch_starts_without_a_jump_and_tracks_the_spread() {
        for first in [106.0, 94.0] {
            let mut tracker = TouchTracker::default();
            assert_eq!(spread_pinch(&mut tracker, 100.0), None);
            assert_eq!(spread_pinch(&mut tracker, first), Some(1.0));
            let total: f32 = [101.0, 120.0, 90.0, 100.0, 150.0]
                .into_iter()
                .map(|spread| spread_pinch(&mut tracker, spread).expect("engaged"))
                .product();
            assert_pinch(Some(total), 150.0 / first);
        }
    }

    #[test]
    fn a_change_of_pair_does_not_jump() {
        let layout = layout();
        let mut tracker = TouchTracker::default();
        let three = [
            touch(1, 400.0, 150.0),
            touch(2, 500.0, 150.0),
            touch(3, 700.0, 150.0),
        ];
        let wider = [touch(1, 400.0, 150.0), touch(2, 540.0, 150.0), three[2]];
        run(&mut tracker, &layout, &three[..2]);
        assert_pinch(run(&mut tracker, &layout, &wider).field.pinch, 1.0);
        let changed = run(&mut tracker, &layout, &wider[1..]);
        assert_eq!(changed.field.pinch, None);
        assert_eq!(run(&mut tracker, &layout, &wider[1..]).field.pinch, None);
        let barely = [wider[1], touch(3, 705.0, 150.0)];
        assert_eq!(run(&mut tracker, &layout, &barely).field.pinch, None);
        run(&mut tracker, &layout, &three[1..2]);
        assert_eq!(run(&mut tracker, &layout, &three[..2]).field.pinch, None);
    }

    #[test]
    fn a_pinch_reaches_the_frame_without_a_wheel() {
        let layout = layout();
        let mut tracker = TouchTracker::default();
        run(
            &mut tracker,
            &layout,
            &[touch(1, 400.0, 150.0), touch(2, 500.0, 150.0)],
        );
        let frame = run(
            &mut tracker,
            &layout,
            &[touch(1, 400.0, 150.0), touch(2, 550.0, 150.0)],
        );
        assert_pinch(frame.field.pinch, 1.0);
        let frame = run(
            &mut tracker,
            &layout,
            &[touch(1, 400.0, 150.0), touch(2, 625.0, 150.0)],
        );
        let mut input = FrameInput {
            wheel: 3.0,
            ..FrameInput::default()
        };
        frame.apply(&mut input);
        assert_eq!(input.wheel, 0.0);
        assert_pinch(input.pinch, 1.5);
    }

    #[test]
    fn without_pad_every_finger_is_a_field_finger() {
        let layout = layout();
        let fire = at(&layout, PadControl::Cross);
        let mut tracker = TouchTracker::default();
        let frame = tracker.update(&[touch(1, fire.0, fire.1)], None);
        assert!(frame.actions_down.is_empty());
        assert!(frame.field.left_pressed);
    }

    #[test]
    fn apply_replaces_emulated_mouse_while_touching() {
        let layout = layout();
        let fire = at(&layout, PadControl::Cross);
        let mut tracker = TouchTracker::default();
        let frame = run(&mut tracker, &layout, &[touch(1, fire.0, fire.1)]);
        let mut input = FrameInput {
            mouse: fire,
            left_down: true,
            left_pressed: true,
            right_down: true,
            right_pressed: true,
            right_released: true,
            wheel: 3.0,
            ..FrameInput::default()
        };
        frame.apply(&mut input);
        assert!(!input.left_down && !input.left_pressed);
        assert!(!input.right_down && !input.right_pressed && !input.right_released);
        assert_eq!(input.wheel, 0.0);
        assert_eq!(input.mouse, fire);
        assert_eq!(input.actions_down, [Action::Fire]);
        assert_eq!(input.actions_pressed, [Action::Fire]);
    }

    #[test]
    fn apply_merges_actions_without_duplicates() {
        let frame = TouchFrame {
            actions_down: vec![Action::Fire, Action::Left],
            actions_pressed: vec![Action::Fire],
            ..TouchFrame::default()
        };
        let mut input = FrameInput {
            actions_down: vec![Action::Left, Action::Jump],
            actions_pressed: vec![Action::Fire],
            ..FrameInput::default()
        };
        frame.apply(&mut input);
        assert_eq!(
            input.actions_down,
            [Action::Left, Action::Jump, Action::Fire]
        );
        assert_eq!(input.actions_pressed, [Action::Fire]);
    }

    #[test]
    fn apply_leaves_the_real_mouse_alone_without_touches() {
        let layout = layout();
        let mut tracker = TouchTracker::default();
        let frame = run(&mut tracker, &layout, &[]);
        let mut input = FrameInput {
            mouse: (10.0, 20.0),
            left_down: true,
            wheel: 1.0,
            ..FrameInput::default()
        };
        frame.apply(&mut input);
        assert!(input.left_down);
        assert_eq!(input.wheel, 1.0);
        assert_eq!(input.mouse, (10.0, 20.0));
    }

    #[test]
    fn apply_moves_the_mouse_to_the_two_finger_centre() {
        let layout = layout();
        let mut tracker = TouchTracker::default();
        let frame = run(
            &mut tracker,
            &layout,
            &[touch(1, 400.0, 150.0), touch(2, 500.0, 250.0)],
        );
        let mut input = FrameInput::default();
        frame.apply(&mut input);
        assert_eq!(input.mouse, (450.0, 200.0));
        assert!(input.right_down && !input.right_pressed);
    }

    const NOTHING: Hardware = Hardware {
        gamepad: false,
        keyboard: false,
    };
    const GAMEPAD: Hardware = Hardware {
        gamepad: true,
        keyboard: false,
    };
    const KEYBOARD: Hardware = Hardware {
        gamepad: false,
        keyboard: true,
    };

    #[test]
    fn a_connected_gamepad_hides_the_pad_even_when_touching() {
        let mut visibility = PadVisibility::default();
        assert!(visibility.update(TouchControls::Auto, true, false, NOTHING, 0.0));
        assert!(!visibility.update(TouchControls::Auto, true, false, GAMEPAD, 1.0));
        assert!(!visibility.update(TouchControls::Auto, false, false, GAMEPAD, 2.0));
    }

    #[test]
    fn a_keyboard_hides_the_pad() {
        let mut visibility = PadVisibility::default();
        assert!(visibility.update(TouchControls::Auto, true, false, NOTHING, 0.0));
        assert!(!visibility.update(TouchControls::Auto, false, false, KEYBOARD, 0.1));
        assert!(!visibility.update(TouchControls::Auto, true, false, KEYBOARD, 5.0));
    }

    #[test]
    fn the_pad_comes_back_after_unplugging() {
        let mut visibility = PadVisibility::default();
        assert!(!visibility.update(TouchControls::Auto, true, false, GAMEPAD, 0.0));
        assert!(!visibility.update(TouchControls::Auto, false, false, NOTHING, 1.0));
        assert!(visibility.update(TouchControls::Auto, true, false, NOTHING, 2.0));
    }

    #[test]
    fn always_ignores_the_hardware() {
        let mut visibility = PadVisibility::default();
        assert!(visibility.update(TouchControls::Always, true, false, GAMEPAD, 0.0));
        assert!(visibility.update(TouchControls::Always, false, false, KEYBOARD, 1.0));
        assert!(!visibility.update(TouchControls::Never, true, false, NOTHING, 2.0));
    }

    #[test]
    fn auto_shows_on_touch_and_hides_on_real_input() {
        let mut visibility = PadVisibility::default();
        assert!(!visibility.update(TouchControls::Auto, false, false, NOTHING, 0.0));
        assert!(visibility.update(TouchControls::Auto, true, false, NOTHING, 1.0));
        assert!(visibility.update(TouchControls::Auto, false, false, NOTHING, 2.0));
        assert!(visibility.update(TouchControls::Auto, false, true, NOTHING, 1.5));
        assert!(!visibility.update(TouchControls::Auto, false, true, NOTHING, 5.0));
        assert!(visibility.update(TouchControls::Auto, true, true, NOTHING, 6.0));
    }

    #[test]
    fn a_phone_keeps_a_pause_button_without_a_keyboard_or_gamepad() {
        let mut phone = PadVisibility::default();
        phone.set_coarse(true);
        let auto = TouchControls::Auto;
        let never = TouchControls::Never;
        for (frame, real_input) in [false, true, true, false].into_iter().enumerate() {
            let now = frame as f64 * 10.0;
            for mode in [auto, never] {
                assert!(
                    phone.update(mode, false, real_input, NOTHING, now),
                    "{frame}"
                );
            }
        }
        for hardware in [KEYBOARD, GAMEPAD] {
            assert!(!phone.update(auto, true, false, hardware, 50.0));
            assert!(!phone.update(never, true, false, hardware, 51.0));
        }
        assert!(phone.update(auto, false, false, NOTHING, 52.0));
        for mode in [auto, never] {
            assert!(!PadVisibility::default().update(mode, false, false, NOTHING, 0.0));
        }
    }

    #[test]
    fn never_leaves_only_the_pause_button() {
        for mode in [TouchControls::Auto, TouchControls::Always] {
            assert_eq!(pad_parts(mode), PadParts::ALL);
        }
        let mut layout = layout();
        layout.shown = layout.shown.intersection(pad_parts(TouchControls::Never));
        let drawn: Vec<PadPart> = layout.parts().into_iter().map(|(part, _)| part).collect();
        assert_eq!(drawn, [PadPart::Button(PadControl::Options)]);
        let options = at(&layout, PadControl::Options);
        let frame = run(
            &mut TouchTracker::default(),
            &layout,
            &[touch(1, options.0, options.1)],
        );
        assert!(frame.pause_requested());
        let fire = at(&layout, PadControl::Cross);
        let frame = run(
            &mut TouchTracker::default(),
            &layout,
            &[touch(1, fire.0, fire.1)],
        );
        assert!(frame.actions_down.is_empty());
        assert_eq!(frame.field.fingers, 1);
    }

    #[test]
    fn always_and_never_ignore_input() {
        let mut visibility = PadVisibility::default();
        assert!(visibility.update(TouchControls::Always, false, true, NOTHING, 0.0));
        assert!(!visibility.update(TouchControls::Never, true, false, NOTHING, 1.0));
    }

    #[test]
    fn real_input_detects_keys_mouse_and_wheel() {
        assert!(!real_input_used(&FrameInput::default()));
        let keyed = FrameInput {
            down: vec![crate::input::Key::A],
            ..FrameInput::default()
        };
        assert!(real_input_used(&keyed));
        let moved = FrameInput {
            mouse_delta: (1.0, 0.0),
            ..FrameInput::default()
        };
        assert!(real_input_used(&moved));
        let wheeled = FrameInput {
            wheel: -1.0,
            ..FrameInput::default()
        };
        assert!(real_input_used(&wheeled));
    }

    #[test]
    fn a_click_on_the_pad_becomes_a_finger_until_released() {
        let mut mouse = MouseFinger::default();
        let always = TouchControls::Always;
        let start = mouse.update(always, click((10.0, 20.0), true, true), true);
        assert_eq!(start, Some(touch(MOUSE_FINGER, 10.0, 20.0)));
        let slid = mouse.update(always, click((400.0, 20.0), true, false), false);
        assert_eq!(slid, Some(touch(MOUSE_FINGER, 400.0, 20.0)));
        assert_eq!(
            mouse.update(always, click((400.0, 20.0), false, false), false),
            None
        );
        assert_eq!(
            mouse.update(always, click((10.0, 20.0), true, false), true),
            None
        );
    }

    #[test]
    fn a_click_started_elsewhere_or_outside_always_is_ignored() {
        let mut mouse = MouseFinger::default();
        let always = TouchControls::Always;
        assert_eq!(
            mouse.update(always, click((400.0, 20.0), true, true), false),
            None
        );
        assert_eq!(
            mouse.update(always, click((10.0, 20.0), true, false), true),
            None
        );
        for mode in [TouchControls::Auto, TouchControls::Never] {
            assert_eq!(
                mouse.update(mode, click((10.0, 20.0), true, true), true),
                None
            );
        }
    }

    fn click(position: Point, down: bool, pressed: bool) -> MouseButtonState {
        MouseButtonState {
            position,
            down,
            pressed,
        }
    }

    fn rect_of(layout: &PadLayout, control: PadControl) -> Rect {
        layout
            .buttons
            .iter()
            .find(|(candidate, _)| *candidate == control)
            .unwrap()
            .1
    }

    fn hit_control(layout: &PadLayout, x: i32, y: i32) -> Option<PadHit> {
        layout.hit((x as f32, y as f32), None, false)
    }

    #[test]
    fn shoulder_buttons_forgive_a_near_miss() {
        let layout = layout();
        for control in [PadControl::L1, PadControl::R1] {
            let rect = rect_of(&layout, control);
            let expected = Some(PadHit::Control(control));
            let (cx, cy) = (rect.x + rect.w / 2, rect.y + rect.h / 2);
            assert_eq!(hit_control(&layout, cx, rect.y - 8), expected);
            assert_eq!(hit_control(&layout, rect.x - 8, cy), expected);
            assert_eq!(hit_control(&layout, rect.x + rect.w + 8, cy), expected);
        }
        let low = rect_of(&layout, PadControl::Fuse);
        let expected = Some(PadHit::Control(PadControl::Fuse));
        let (cx, cy) = (low.x + low.w / 2, low.y + low.h / 2);
        assert_eq!(hit_control(&layout, cx, low.y + low.h + 8), expected);
        assert_eq!(hit_control(&layout, low.x - 8, cy), expected);
    }

    #[test]
    fn the_nearest_button_wins_and_the_inside_always_does() {
        let layout = layout();
        let top = rect_of(&layout, PadControl::R1);
        let low = rect_of(&layout, PadControl::Fuse);
        let x = top.x + top.w / 2;
        let above = Some(PadHit::Control(PadControl::R1));
        let below = Some(PadHit::Control(PadControl::Fuse));
        assert_eq!(hit_control(&layout, x, top.y + top.h + 2), above);
        assert_eq!(hit_control(&layout, x, low.y - 2), below);
        assert_eq!(hit_control(&layout, x, low.y + 1), below);
        assert_eq!(hit_control(&layout, x, top.y + top.h - 1), above);
    }

    #[test]
    fn far_from_every_button_is_the_field() {
        let layout = layout();
        let l1 = rect_of(&layout, PadControl::L1);
        let y = l1.y + l1.h / 2;
        assert_eq!(hit_control(&layout, l1.x + l1.w + 20, y), None);
        assert_eq!(hit_control(&layout, SCREEN.0 / 2, SCREEN.1 / 2), None);
    }

    #[test]
    fn the_margin_of_a_button_stops_at_an_open_menu() {
        let layout = layout();
        let l1 = rect_of(&layout, PadControl::L1);
        let menu = Rect {
            x: l1.x + l1.w + 1,
            y: l1.y,
            w: 100,
            h: 100,
        };
        let point = ((menu.x + 4) as f32, (l1.y + l1.h / 2) as f32);
        assert_eq!(layout.hit(point, Some(&menu), false), None);
    }

    fn tap_at(layout: &PadLayout, id: i32, control: PadControl) -> TouchPoint {
        let point = at(layout, control);
        touch(id, point.0, point.1)
    }

    fn armed() -> PadLayout {
        PadLayout {
            fine: true,
            ..layout()
        }
    }

    fn triangle(id: i32, layout: &PadLayout) -> TouchPoint {
        tap_at(layout, id, PadControl::Triangle)
    }

    fn precise(frame: &TouchFrame) -> bool {
        frame.actions_down.contains(&Action::Precise)
    }

    fn weapons(frame: &TouchFrame) -> bool {
        frame.actions_pressed.contains(&Action::WeaponMenu)
    }

    fn hold_for(
        tracker: &mut TouchTracker,
        layout: &PadLayout,
        points: &[TouchPoint],
        frames: usize,
    ) -> Vec<TouchFrame> {
        (0..frames).map(|_| run(tracker, layout, points)).collect()
    }

    fn long_press(tracker: &mut TouchTracker, layout: &PadLayout) -> Vec<TouchFrame> {
        let mut frames = hold_for(tracker, layout, &[triangle(1, layout)], 40);
        frames.push(run(tracker, layout, &[]));
        frames
    }

    #[test]
    fn a_short_press_on_triangle_acts_once_on_release() {
        let layout = armed();
        let mut tracker = TouchTracker::default();
        for frame in hold_for(&mut tracker, &layout, &[triangle(1, &layout)], 10) {
            assert!(frame.actions_down.is_empty());
            assert_eq!(frame.held_controls, [PadControl::Triangle]);
        }
        let released = run(&mut tracker, &layout, &[]);
        assert_eq!(released.actions_pressed, [Action::WeaponMenu]);
        assert!(!precise(&released) && !released.sights_hint);
        let after = run(&mut tracker, &layout, &[]);
        assert!(after.actions_down.is_empty() && after.actions_pressed.is_empty());
    }

    #[test]
    fn a_tap_on_triangle_briefer_than_a_frame_still_counts() {
        let layout = armed();
        let mut tracker = TouchTracker::default();
        let tap = quick_tap(&layout, PadControl::Triangle);
        assert!(!weapons(&run(&mut tracker, &layout, &tap)));
        assert!(weapons(&run(&mut tracker, &layout, &[])));
    }

    #[test]
    fn holding_triangle_toggles_fine_aim_once_and_releases_silently() {
        let layout = armed();
        let mut tracker = TouchTracker::default();
        let frames = long_press(&mut tracker, &layout);
        assert!(frames.iter().all(|frame| !weapons(frame)));
        let lit: Vec<bool> = frames.iter().map(precise).collect();
        let turned = lit.iter().position(|lit| *lit).expect("fine aim");
        assert_eq!(turned, 30);
        assert!(lit[turned..].iter().all(|lit| *lit));
        let after = run(&mut tracker, &layout, &[]);
        assert!(precise(&after));
        assert_eq!(after.held_controls, [PadControl::Triangle]);
        assert_eq!(after.arm_ring, Some(1.0));
        let again = long_press(&mut tracker, &layout);
        assert!(again.iter().all(|frame| !weapons(frame)));
        assert!(!precise(again.last().expect("frames")));
        assert_eq!(run(&mut tracker, &layout, &[]).arm_ring, None);
    }

    #[test]
    fn the_weapon_disc_stays_dark_while_the_circle_moves() {
        let layout = armed();
        let mut tracker = TouchTracker::default();
        let on = long_press(&mut tracker, &layout);
        assert!(on[0].arm_dark && on[29].arm_dark);
        assert!(!on.last().expect("frames").arm_dark);
        run(&mut tracker, &layout, &[]);
        let off = long_press(&mut tracker, &layout);
        assert!(off[..40].iter().all(|frame| frame.arm_dark));
    }

    #[test]
    fn the_hold_takes_the_same_time_at_any_frame_rate() {
        let layout = armed();
        for rate in [30.0_f32, 120.0] {
            let context = PadContext {
                seconds: 1.0 / rate,
                ..context(&layout)
            };
            let mut tracker = TouchTracker::default();
            let point = [triangle(1, &layout)];
            let frames = (0..200)
                .take_while(|_| !precise(&tracker.update(&point, Some(&context))))
                .count();
            assert_eq!(frames as f32 / rate, ARM_HOLD_SECONDS, "{rate}");
        }
    }

    #[test]
    fn the_ring_appears_late_fills_then_empties() {
        let layout = armed();
        let mut tracker = TouchTracker::default();
        let point = [triangle(1, &layout)];
        let frames = hold_for(&mut tracker, &layout, &point, 31);
        let seconds = |index: usize| index as f32 / 60.0;
        for (index, frame) in frames.iter().enumerate().take(30) {
            match frame.arm_ring {
                None => assert!(seconds(index) < ARM_RING_SHOWN_SECONDS + 0.01, "{index}"),
                Some(filled) => {
                    assert!(seconds(index) > ARM_RING_SHOWN_SECONDS - 0.01, "{index}");
                    assert!((filled - seconds(index) / ARM_HOLD_SECONDS).abs() < 0.01);
                }
            }
        }
        assert_eq!(frames[30].arm_ring, Some(1.0));
        run(&mut tracker, &layout, &[]);
        let emptying = hold_for(&mut tracker, &layout, &point, 16);
        assert_eq!(emptying[0].arm_ring, Some(1.0));
        let half = emptying[15].arm_ring.expect("ring");
        assert!((half - 0.5).abs() < 0.01, "{half}");
        let released = run(&mut tracker, &layout, &[]);
        assert_eq!(released.arm_ring, Some(1.0));
        assert!(precise(&released) && weapons(&released));
    }

    #[test]
    fn the_dpad_held_by_another_finger_does_not_stop_the_hold() {
        let layout = armed();
        let up = off_center(&layout, 0.0, -0.4);
        let points = [triangle(1, &layout), touch(2, up.0, up.1)];
        let mut tracker = TouchTracker::default();
        let frames = hold_for(&mut tracker, &layout, &points, 40);
        let last = frames.last().expect("frames");
        assert_eq!(last.actions_down, [Action::AimUp, Action::Precise]);
        assert!(precise(&run(&mut tracker, &layout, &points[1..])));
    }

    #[test]
    fn a_finger_that_leaves_triangle_does_nothing() {
        let layout = armed();
        let mut tracker = TouchTracker::default();
        hold_for(&mut tracker, &layout, &[triangle(1, &layout)], 10);
        let away = touch(1, SCREEN.0 as f32 / 2.0, SCREEN.1 as f32 / 2.0);
        for frame in hold_for(&mut tracker, &layout, &[away], 40) {
            assert!(frame.actions_down.is_empty() && frame.arm_ring.is_none());
        }
        assert!(run(&mut tracker, &layout, &[]).actions_down.is_empty());
    }

    #[test]
    fn triangle_acts_at_once_when_fine_aim_is_not_possible() {
        let layout = layout();
        let mut tracker = TouchTracker::default();
        let frames = long_press(&mut tracker, &layout);
        assert!(weapons(&frames[0]));
        assert!(frames.iter().all(|frame| !precise(frame)));
        assert!(frames.iter().all(|frame| frame.arm_ring.is_none()));
        assert!(!weapons(frames.last().expect("frames")));
    }

    #[test]
    fn a_short_press_on_a_sights_only_triangle_asks_to_hold() {
        let layout = PadLayout {
            sights_only: true,
            ..armed()
        };
        let mut tracker = TouchTracker::default();
        run(&mut tracker, &layout, &[triangle(1, &layout)]);
        let released = run(&mut tracker, &layout, &[]);
        assert!(released.sights_hint && released.actions_down.is_empty());
        let held = long_press(&mut tracker, &layout);
        assert!(held.iter().all(|frame| !frame.sights_hint));
    }

    #[test]
    fn the_lock_falls_with_the_button_or_the_pad() {
        let layout = armed();
        let mut hidden = layout.clone();
        hidden.shown = parts_of(&[PadPart::Dpad]);
        let locked = || {
            let mut tracker = TouchTracker::default();
            long_press(&mut tracker, &layout);
            assert!(precise(&run(&mut tracker, &layout, &[])));
            tracker
        };
        let mut tracker = locked();
        assert!(!precise(&run(&mut tracker, &hidden, &[])));
        assert!(!precise(&run(&mut tracker, &layout, &[])));
        let mut tracker = locked();
        assert!(!precise(&tracker.update(&[], None)));
        assert!(!precise(&run(&mut tracker, &layout, &[])));
        let mut tracker = TouchTracker::default();
        hold_for(&mut tracker, &layout, &[triangle(1, &layout)], 10);
        let gone = run(&mut tracker, &hidden, &[triangle(1, &layout)]);
        assert!(gone.actions_down.is_empty() && gone.arm_ring.is_none());
        assert!(run(&mut tracker, &layout, &[]).actions_down.is_empty());
    }

    struct Battle {
        layout: PadLayout,
        tracker: TouchTracker,
        controls: BattleControls,
        game: Game,
    }

    impl Battle {
        fn new() -> Battle {
            Battle::on(game_in_action())
        }

        fn on(game: Game) -> Battle {
            let mut controls = BattleControls::new();
            controls.input(&FrameInput::default(), None, &game);
            Battle {
                layout: layout(),
                tracker: TouchTracker::default(),
                controls,
                game,
            }
        }

        fn frame(&mut self, points: &[TouchPoint]) -> FrameInput {
            let mut frame = FrameInput::default();
            run(&mut self.tracker, &self.layout, points).apply(&mut frame);
            let input = self.controls.input(&frame, None, &self.game);
            self.game.step(&input);
            frame
        }

        fn dressed_frame(&mut self, points: &[TouchPoint]) -> FrameInput {
            let moment = PadMoment {
                local_turn: true,
                menu_open: self.controls.menu_open(),
                chat_available: true,
                zoom: 3,
                zoom_range: (1, 6),
                choosing: false,
            };
            let show = pad_show(&PadNeeds::of(&self.game, moment));
            show.dress(&mut self.layout);
            self.frame(points)
        }

        fn hold_until_action(&mut self, points: &[TouchPoint]) {
            assert_eq!(self.game.phase(), Phase::TurnIntro);
            for _ in 0..600 {
                if self.game.phase() == Phase::Action {
                    return;
                }
                self.dressed_frame(points);
            }
            panic!("never reached the action");
        }

        fn takes_off(&mut self, points: &[TouchPoint]) -> bool {
            (0..30).any(|_| {
                self.dressed_frame(points);
                self.unit().motion == Motion::Airborne
            })
        }

        fn unit(&self) -> &Unit {
            &self.game.units()[usize::from(self.game.active_unit().unwrap())]
        }

        fn aim_gained(&mut self, ticks: u32) -> i32 {
            let up = off_center(&self.layout, 0.0, -0.4);
            let before = self.unit().aim_degrees;
            for _ in 0..ticks {
                self.frame(&[touch(7, up.0, up.1)]);
            }
            self.unit().aim_degrees - before
        }
    }

    #[test]
    fn a_held_triangle_slows_the_aim_in_the_game() {
        let ticks = 5 * PRECISE_AIM_TICKS;
        let coarse = Battle::new().aim_gained(ticks);
        let mut battle = Battle::new();
        let arm = triangle(1, &battle.layout);
        for _ in 0..40 {
            battle.dressed_frame(&[arm]);
        }
        battle.dressed_frame(&[]);
        let fine = battle.aim_gained(ticks);
        assert_eq!(coarse, ticks as i32);
        assert_eq!(fine * PRECISE_AIM_TICKS as i32, coarse);
    }

    fn right_of_the_pad(layout: &PadLayout) -> TouchPoint {
        let point = off_center(layout, 0.4, 0.0);
        touch(1, point.0, point.1)
    }

    #[test]
    fn a_pad_held_from_the_announcement_walks_once_the_turn_starts() {
        let mut battle = Battle::on(game_in_turn_intro());
        let right = right_of_the_pad(&battle.layout);
        battle.hold_until_action(&[right]);
        let start = battle.unit().pos;
        for _ in 0..30 {
            let frame = battle.dressed_frame(&[right]);
            assert_eq!(frame.actions_down, [Action::Right]);
        }
        assert!(battle.unit().pos.x > start.x);
    }

    #[test]
    fn jump_touched_in_action_leaves_the_ground() {
        let mut battle = Battle::on(game_in_turn_intro());
        battle.hold_until_action(&[]);
        battle.dressed_frame(&[]);
        assert_ne!(battle.unit().motion, Motion::Airborne);
        let jump = tap_at(&battle.layout, 2, PadControl::Circle);
        assert!(battle.takes_off(&[jump]));
    }

    #[test]
    fn a_second_finger_jumps_while_the_pad_is_already_held() {
        let mut battle = Battle::on(game_in_turn_intro());
        let right = right_of_the_pad(&battle.layout);
        battle.hold_until_action(&[right]);
        battle.dressed_frame(&[right]);
        assert_ne!(battle.unit().motion, Motion::Airborne);
        let jump = tap_at(&battle.layout, 2, PadControl::Circle);
        assert!(battle.takes_off(&[right, jump]));
    }

    #[test]
    fn fire_held_from_the_announcement_behaves_like_the_space_bar() {
        let mut touched = Battle::on(game_in_turn_intro());
        let cross = tap_at(&touched.layout, 1, PadControl::Cross);
        touched.hold_until_action(&[cross]);
        for _ in 0..30 {
            touched.dressed_frame(&[cross]);
        }
        let mut typed = Battle::on(game_in_turn_intro());
        let space = FrameInput {
            down: vec![crate::input::Key::Space],
            ..FrameInput::default()
        };
        for _ in 0..600 {
            let input = typed.controls.input(&space, None, &typed.game);
            typed.game.step(&input);
        }
        assert_eq!(typed.game.phase(), Phase::Action);
        assert!(!typed.game.charging() && !touched.game.charging());
        touched.dressed_frame(&[]);
        touched.dressed_frame(&[cross]);
        assert!(touched.game.charging());
    }

    #[test]
    fn a_resting_button_keeps_the_finger_and_the_precise_lock() {
        let mut battle = Battle::new();
        let arm = triangle(1, &battle.layout);
        for _ in 0..40 {
            battle.dressed_frame(&[arm]);
        }
        battle.dressed_frame(&[]);
        let part = PadPart::Button(PadControl::Triangle);
        battle.layout.idle.insert(part);
        battle.layout.fine = false;
        assert_eq!(battle.frame(&[]).actions_down, [Action::Precise]);
        assert_eq!(
            battle.layout.hit(arm.position, None, false),
            Some(PadHit::Control(PadControl::Triangle))
        );
        assert!(battle.frame(&[arm]).actions_down.contains(&Action::Precise));
    }

    fn quick_tap(layout: &PadLayout, control: PadControl) -> Vec<TouchPoint> {
        with_missed_taps(Vec::new(), vec![tap_at(layout, 1, control)])
    }

    #[test]
    fn a_quick_tap_on_jump_throws_the_unit_in_the_air() {
        let mut battle = Battle::new();
        assert_ne!(battle.unit().motion, Motion::Airborne);
        let tap = quick_tap(&battle.layout, PadControl::Circle);
        assert_eq!(battle.frame(&tap).actions_pressed, [Action::Jump]);
        let next = battle.frame(&[]);
        assert!(next.actions_pressed.is_empty() && next.actions_down.is_empty());
        let airborne = (0..30).any(|_| {
            battle.frame(&[]);
            battle.unit().motion == Motion::Airborne
        });
        assert!(airborne);
    }

    #[test]
    fn quick_taps_on_plus_and_minus_step_the_zoom_once() {
        for (control, steps) in [(PadControl::R1, 1), (PadControl::L1, -1)] {
            let mut battle = Battle::new();
            let tap = quick_tap(&battle.layout, control);
            let pressed = battle.frame(&tap);
            assert_eq!(battle.controls.zoom_steps(&pressed), steps);
            let next = battle.frame(&[]);
            assert_eq!(battle.controls.zoom_steps(&next), 0);
            assert!(next.actions_down.is_empty());
        }
    }

    #[test]
    fn a_quick_tap_on_the_field_clicks_for_one_frame() {
        let mut battle = Battle::new();
        let centre = touch(3, 422.0, 195.0);
        let tap = with_missed_taps(Vec::new(), vec![centre]);
        let frame = battle.frame(&tap);
        assert!(frame.left_pressed && frame.left_down);
        let next = battle.frame(&[]);
        assert!(!next.left_pressed && !next.left_down);
    }

    #[test]
    fn missed_taps_are_added_once_and_the_last_one_wins() {
        let held = touch(1, 10.0, 10.0);
        let downs = vec![
            touch(1, 50.0, 50.0),
            touch(2, 20.0, 20.0),
            touch(2, 30.0, 30.0),
        ];
        assert_eq!(
            with_missed_taps(vec![held], downs),
            [held, touch(2, 30.0, 30.0)]
        );
    }

    #[test]
    fn only_the_latest_taps_are_remembered() {
        let mut downs = Vec::new();
        for id in 0..12 {
            remember_tap(&mut downs, touch(id, 0.0, 0.0));
        }
        let ids: Vec<i32> = downs.iter().map(|down| down.id).collect();
        assert_eq!(ids, (4..12).collect::<Vec<_>>());
    }
}
