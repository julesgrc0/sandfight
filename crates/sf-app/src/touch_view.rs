use crate::anim::{BounceSpring, clamp01, lerp};
use crate::fast_forward::RATES;
use crate::gfx::{color, draw_segment, faded, mixed};
use crate::hardware::Hardware;
use crate::hints::Hatch;
use crate::input::FrameInput;
use crate::layout::Rect as ViewRect;
use crate::spectator::BarHit;
use crate::theme::theme;
use crate::touch::{
    DpadState, FACE_CONTROLS, Face, MouseButtonState, MouseFinger, PadContext, PadControl,
    PadLayout, PadMemory, PadPart, PadParts, PadVisibility, TouchFrame, TouchPoint, TouchTracker,
    real_input_used, with_missed_taps,
};
use crate::touch_settings::{PadOpacity, TouchControls};
use crate::ui::UiResources;
use crate::widget_style::{SHADOW, border, button_shadow};
use crate::zoom_sensitivity::ZoomSensitivity;
use raylib::prelude::*;
use sf_assets::{Icon, Rgba};
use sf_lang::tr;

const PRESS_STIFFNESS: f32 = 900.0;
const PRESS_DAMPING: f32 = 28.0;
const PRESS_KICK: f32 = 12.0;
const PRESS_SQUASH: f32 = 0.08;
const RIPPLE_SECONDS: f32 = 0.28;
const RIPPLE_GROWTH: f32 = 0.3;
const RIPPLE_ALPHA: f32 = 0.6;
const PIXEL_UNIT: i32 = 2;
const TILT_UNIT: i32 = 2;
const ICON_SIZE: i32 = 16;
const SYMBOL_REACH: f32 = 0.32;
const LONE_SYMBOL_REACH: f32 = 0.45;
const SYMBOL_LIFT: f32 = 0.25;
const WORD_MARGIN: i32 = 2;
const FACE_BODY: f32 = 0.9;
const BODY_LIFT: f32 = 0.15;
const FILLED_REST_LIFT: f32 = 0.4;
const FILLED_HELD_LIFT: f32 = 0.3;
const RIPPLE_LIFT: f32 = 0.2;
const BEACON_PERIOD: f32 = 1.2;
const BEACON_REACH: i32 = 5;
const CONTROL_SLOTS: usize = PadControl::Fuse as usize + 1;
const ARM_SIDES: [DpadSide; 4] = [
    DpadSide::Left,
    DpadSide::Right,
    DpadSide::Up,
    DpadSide::Down,
];
const SLOTS: usize = CONTROL_SLOTS + ARM_SIDES.len();

fn control_slot(control: PadControl) -> usize {
    control as usize
}

fn arm_slot(side: DpadSide) -> usize {
    CONTROL_SLOTS + side as usize
}

#[derive(Clone, Copy, Default)]
struct PadSlot {
    spring: BounceSpring,
    held: bool,
    ripple_age: Option<f32>,
}

impl PadSlot {
    fn update(&mut self, held: bool, dt: f32) {
        self.ripple_age = self
            .ripple_age
            .map(|age| age + dt)
            .filter(|age| *age < RIPPLE_SECONDS);
        if held && !self.held {
            self.spring.velocity += PRESS_KICK;
            self.ripple_age = (dt < RIPPLE_SECONDS).then_some(0.0);
        }
        self.held = held;
        let target = if held { 1.0 } else { 0.0 };
        self.spring.step(target, PRESS_STIFFNESS, PRESS_DAMPING, dt);
    }
}

#[derive(Clone, Copy, Default)]
pub struct PadAnim {
    slots: [PadSlot; SLOTS],
    arm_ring: Option<f32>,
    arm_dark: bool,
}

impl PadAnim {
    pub fn beacons(&self, parts: PadParts) -> PadParts {
        if self.arm_dark || self.arm_ring.is_some() {
            parts.without(PadPart::Button(PadControl::Triangle))
        } else {
            parts
        }
    }

    fn update(&mut self, frame: &TouchFrame, dt: f32) {
        let mut held = [false; SLOTS];
        for control in &frame.held_controls {
            held[control_slot(*control)] = true;
        }
        for side in ARM_SIDES {
            held[arm_slot(side)] = side_held(frame.dpad, side);
        }
        for (slot, held) in self.slots.iter_mut().zip(held) {
            slot.update(held, dt);
        }
        self.arm_ring = frame.arm_ring;
        let weapon_held = frame.held_controls.contains(&PadControl::Triangle);
        self.arm_dark = frame.arm_dark || (self.arm_dark && !weapon_held);
    }

    fn press(&self, slot: usize) -> f32 {
        self.slots[slot].spring.value
    }

    fn ripple(&self, slot: usize) -> Option<f32> {
        self.slots[slot]
            .ripple_age
            .map(|age| clamp01(age / RIPPLE_SECONDS))
    }

    fn tilt(&self, scale: i32) -> (i32, i32) {
        let reach = (TILT_UNIT * scale) as f32;
        let lean = |toward: DpadSide, away: DpadSide| {
            ((self.press(arm_slot(toward)) - self.press(arm_slot(away))) * reach).round() as i32
        };
        (
            lean(DpadSide::Right, DpadSide::Left),
            lean(DpadSide::Down, DpadSide::Up),
        )
    }
}

const BAR_SLOTS: usize = 3 + RATES.len();

fn bar_slot(hit: BarHit) -> usize {
    match hit {
        BarHit::Previous => 0,
        BarHit::Next => 1,
        BarHit::Auto => 2,
        BarHit::Speed(rate) => (2 + rate as usize).min(BAR_SLOTS - 1),
    }
}

#[derive(Clone, Copy, Default)]
pub struct BarPresses {
    slots: [PadSlot; BAR_SLOTS],
    pointer: Option<BarHit>,
}

impl BarPresses {
    pub fn update(&mut self, clicked: Option<BarHit>, down: bool, keys: &[BarHit], dt: f32) {
        self.pointer = clicked.or(self.pointer).filter(|_| down);
        let mut held = [false; BAR_SLOTS];
        for hit in keys.iter().copied().chain(self.pointer) {
            held[bar_slot(hit)] = true;
        }
        for (slot, held) in self.slots.iter_mut().zip(held) {
            slot.update(held, dt);
        }
    }

    pub fn press(&self, hit: BarHit) -> (f32, Option<f32>) {
        let slot = &self.slots[bar_slot(hit)];
        let ripple = slot.ripple_age.map(|age| clamp01(age / RIPPLE_SECONDS));
        (slot.spring.value, ripple)
    }
}

#[cfg(any(target_os = "emscripten", target_os = "android", target_os = "ios"))]
pub(crate) fn read_points(rl: &RaylibHandle) -> Vec<TouchPoint> {
    (0..rl.get_touch_point_count())
        .map(|index| {
            let position = rl.get_touch_position(index);
            TouchPoint {
                id: rl.get_touch_point_id(index),
                position: (position.x, position.y),
            }
        })
        .collect()
}

#[cfg(not(any(target_os = "emscripten", target_os = "android", target_os = "ios")))]
pub(crate) fn read_points(_rl: &RaylibHandle) -> Vec<TouchPoint> {
    Vec::new()
}

pub struct PadSpec<'a> {
    pub layout: &'a PadLayout,
    pub blocked: Option<ViewRect>,
    pub fuse_seconds: u8,
    pub digging: bool,
}

#[derive(Default)]
pub struct TouchRuntime {
    tracker: TouchTracker,
    visibility: PadVisibility,
    hardware: Hardware,
    mouse: MouseFinger,
    shown: bool,
    frame: TouchFrame,
    anim: PadAnim,
    memory: PadMemory,
    taps: Vec<TouchPoint>,
}

impl TouchRuntime {
    pub fn new(coarse: bool) -> TouchRuntime {
        let mut runtime = TouchRuntime::default();
        runtime.visibility.set_coarse(coarse);
        runtime
    }

    pub fn gather_taps(&mut self, taps: Vec<TouchPoint>) {
        self.taps = taps;
    }

    pub fn set_hardware(&mut self, hardware: Hardware) {
        self.hardware = hardware;
    }

    pub fn read(
        &mut self,
        rl: &RaylibHandle,
        input: &mut FrameInput,
        controls: TouchControls,
        pad: Option<PadSpec>,
    ) -> &TouchFrame {
        if pad.is_none() {
            self.anim = PadAnim::default();
            self.memory = PadMemory::default();
        }
        let mut points = with_missed_taps(read_points(rl), std::mem::take(&mut self.taps));
        match pad.as_ref().filter(|_| points.is_empty()) {
            Some(spec) => {
                let button = MouseButtonState {
                    position: input.mouse,
                    down: input.left_down,
                    pressed: input.left_pressed,
                };
                let on_pad = spec
                    .layout
                    .hit(input.mouse, spec.blocked.as_ref(), spec.digging)
                    .is_some();
                points.extend(self.mouse.update(controls, button, on_pad));
            }
            None => self.mouse.release(),
        }
        let touching = !points.is_empty();
        let real_input = !touching && real_input_used(input);
        self.shown =
            self.visibility
                .update(controls, touching, real_input, self.hardware, rl.get_time());
        let context = pad.filter(|_| self.shown).map(|spec| PadContext {
            layout: spec.layout,
            blocked: spec.blocked,
            fuse_seconds: spec.fuse_seconds,
            digging: spec.digging,
            seconds: rl.get_frame_time(),
        });
        self.frame = self.tracker.update(&points, context.as_ref());
        self.frame.apply(input);
        &self.frame
    }

    pub fn absorbing(&mut self, now: f64, shown: PadParts) -> PadParts {
        self.memory.absorbing(now, shown)
    }

    pub fn settle(&mut self, controls: TouchControls, now: f64) {
        self.shown = self
            .visibility
            .update(controls, false, false, self.hardware, now);
    }

    pub fn shown(&self) -> bool {
        self.shown
    }

    pub fn set_zoom_sensitivity(&mut self, sensitivity: ZoomSensitivity) {
        self.tracker.set_zoom_sensitivity(sensitivity);
    }

    pub fn frame(&self) -> &TouchFrame {
        &self.frame
    }

    pub fn animate(&mut self, dt: f32) {
        self.anim.update(&self.frame, dt);
    }

    pub fn anim(&self) -> &PadAnim {
        &self.anim
    }
}

struct Skin {
    body: Rgba,
    edge: Rgba,
    glyph: Rgba,
    shadow: Rgba,
    ripple: Rgba,
}

const IDLE_ALPHA: f32 = 0.45;
const SOLID_ALPHA: f32 = 0.92;
const SOLID_SHADOW: f32 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Presence {
    Live,
    Idle,
    Veiled(f32),
}

impl Presence {
    fn apply(self, tint: Rgba) -> Rgba {
        let share = match self {
            Presence::Live => return tint,
            Presence::Idle => IDLE_ALPHA,
            Presence::Veiled(touched) => lerp(IDLE_ALPHA, 1.0, clamp01(touched)),
        };
        Rgba {
            a: (f32::from(tint.a) * share).round() as u8,
            ..tint
        }
    }
}

fn skin(opacity: PadOpacity, filled: bool, press: f32, presence: Presence) -> Skin {
    let colors = theme();
    let amount = clamp01(press);
    let (rest_lift, held_lift) = if filled {
        (FILLED_REST_LIFT, FILLED_HELD_LIFT)
    } else {
        (BODY_LIFT, 0.0)
    };
    let rest = (opacity.resting_alpha() + rest_lift).min(1.0);
    let held = (opacity.pressed_alpha() + held_lift).min(1.0);
    let alpha = lerp(rest, held, amount);
    let base = if filled { colors.accent } else { colors.button };
    let glyph = if filled {
        colors.background
    } else {
        mixed(colors.text, colors.background, amount)
    };
    let ripple = faded(
        colors.accent,
        (opacity.pressed_alpha() + RIPPLE_LIFT).min(1.0),
    );
    Skin {
        body: presence.apply(faded(mixed(base, colors.accent, amount), alpha)),
        edge: presence.apply(faded(colors.background, (alpha + 0.2).min(1.0))),
        glyph: presence.apply(glyph),
        shadow: presence.apply(faded(SHADOW, opacity.resting_alpha())),
        ripple: presence.apply(ripple),
    }
}

fn solid_skin(filled: bool, press: f32, idle: bool) -> Skin {
    let colors = theme();
    let amount = if idle { 0.0 } else { clamp01(press) };
    let lit = filled && !idle;
    let base = if lit { colors.accent } else { colors.button };
    let glyph = match (idle, lit) {
        (true, _) => colors.text_dim,
        (false, true) => colors.background,
        (false, false) => mixed(colors.text, colors.background, amount),
    };
    Skin {
        body: faded(mixed(base, colors.accent, amount), SOLID_ALPHA),
        edge: colors.background,
        glyph,
        shadow: faded(SHADOW, SOLID_SHADOW),
        ripple: faded(colors.accent, SOLID_ALPHA),
    }
}

fn worn_skin(
    opacity: PadOpacity,
    filled: bool,
    press: f32,
    (presence, solid): (Presence, bool),
) -> Skin {
    match presence {
        Presence::Live if solid => solid_skin(filled, press, false),
        Presence::Idle if solid => solid_skin(filled, press, true),
        _ => skin(opacity, filled, press, presence),
    }
}

fn ripple_tint(skin: &Skin, progress: f32) -> Rgba {
    faded(skin.ripple, RIPPLE_ALPHA * (1.0 - progress))
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Sunk {
    body: ViewRect,
    shadow: i32,
}

fn sink_offset(press: f32, shadow: i32) -> i32 {
    (shadow as f32 * clamp01(press)).round() as i32
}

fn scaled_rect(rect: ViewRect, factor: f32) -> ViewRect {
    let w = (rect.w as f32 * factor).round() as i32;
    let h = (rect.h as f32 * factor).round() as i32;
    ViewRect {
        x: rect.x + (rect.w - w) / 2,
        y: rect.y + (rect.h - h) / 2,
        w,
        h,
    }
}

fn sink(rest: ViewRect, press: f32, shadow: i32) -> Sunk {
    let offset = sink_offset(press, shadow);
    let body = scaled_rect(rest, 1.0 - PRESS_SQUASH * press);
    Sunk {
        body: ViewRect {
            y: body.y + offset,
            ..body
        },
        shadow: shadow - offset,
    }
}

fn half_height(radius: f32, x: i32, pixel: i32) -> i32 {
    let left = x as f32;
    let right = (x + pixel) as f32;
    if left.abs() > radius || right.abs() > radius {
        return 0;
    }
    let middle = (left + right) / 2.0;
    let square = radius * radius - middle * middle;
    (square.max(0.0).sqrt() / pixel as f32).floor() as i32 * pixel
}

fn disc_columns(radius: f32, pixel: i32) -> impl Iterator<Item = (i32, i32)> {
    let per_side = (radius / pixel as f32).floor() as i32;
    (-per_side..per_side)
        .map(move |column| {
            let x = column * pixel;
            (x, half_height(radius, x, pixel))
        })
        .filter(|(_, half)| *half > 0)
}

fn fill(d: &mut impl RaylibDraw, x: i32, y: i32, w: i32, h: i32, tint: Rgba) {
    if w > 0 && h > 0 {
        d.draw_rectangle(x, y, w, h, color(tint));
    }
}

fn outline(d: &mut impl RaylibDraw, rect: &ViewRect, thickness: i32, tint: Rgba) {
    let side = rect.h - 2 * thickness;
    fill(d, rect.x, rect.y, rect.w, thickness, tint);
    fill(
        d,
        rect.x,
        rect.y + rect.h - thickness,
        rect.w,
        thickness,
        tint,
    );
    fill(d, rect.x, rect.y + thickness, thickness, side, tint);
    fill(
        d,
        rect.x + rect.w - thickness,
        rect.y + thickness,
        thickness,
        side,
        tint,
    );
}

fn inner_half(radius: f32, x: i32, pixel: i32, thickness: i32) -> i32 {
    half_height(radius - thickness as f32, x, pixel)
        .min(half_height(radius, x, pixel) - thickness)
        .max(0)
}

struct Disc {
    center: (i32, i32),
    radius: f32,
    pixel: i32,
}

impl Disc {
    fn columns(&self, thickness: i32) -> impl Iterator<Item = (i32, i32, i32)> {
        let (radius, pixel, left) = (self.radius, self.pixel, self.center.0);
        disc_columns(radius, pixel)
            .map(move |(x, outer)| (left + x, outer, inner_half(radius, x, pixel, thickness)))
    }

    fn ring(&self, d: &mut impl RaylibDraw, thickness: i32, tint: Rgba) {
        let cy = self.center.1;
        for (x, outer, inner) in self.columns(thickness) {
            if inner > 0 {
                fill(d, x, cy - outer, self.pixel, outer - inner, tint);
                fill(d, x, cy + inner, self.pixel, outer - inner, tint);
            } else {
                fill(d, x, cy - outer, self.pixel, 2 * outer, tint);
            }
        }
    }

    fn body(&self, d: &mut impl RaylibDraw, thickness: i32, tint: Rgba) {
        let cy = self.center.1;
        for (x, _, inner) in self.columns(thickness) {
            fill(d, x, cy - inner, self.pixel, 2 * inner, tint);
        }
    }

    fn shadow(&self, d: &mut impl RaylibDraw, drop: i32, tint: Rgba) {
        let cy = self.center.1;
        for (x, outer) in disc_columns(self.radius, self.pixel) {
            let top = (cy + outer).max(cy - outer + drop);
            let height = cy + outer + drop - top;
            fill(d, self.center.0 + x, top, self.pixel, height, tint);
        }
    }
}

const RING_TRACK_ALPHA: f32 = 0.85;
const RING_LEAD: i32 = 1;
const RING_CLEARANCE: i32 = 1;
const RING_LEAST: i32 = 2;

fn arm_ring_span(face: &Face, scale: i32) -> (f32, i32) {
    let body = body_radius(face.radius);
    let gap = (face.offset * std::f32::consts::SQRT_2 - 2.0 * body).floor() as i32;
    let thickness = border(scale)
        .min(gap - RING_LEAD - RING_CLEARANCE)
        .max(RING_LEAST);
    (body + (RING_LEAD + thickness) as f32, thickness)
}

fn ring_cells(
    disc: &Disc,
    thickness: i32,
    progress: f32,
) -> impl Iterator<Item = (ViewRect, bool)> {
    let (cx, cy) = disc.center;
    let pixel = disc.pixel;
    disc.columns(thickness)
        .flat_map(move |(x, outer, inner)| {
            let spans = if inner > 0 {
                [(-outer, -inner), (inner, outer)]
            } else {
                [(-outer, 0), (0, outer)]
            };
            spans.into_iter().flat_map(move |(from, to)| {
                (from..to).step_by(pixel as usize).map(move |y| (x, y, to))
            })
        })
        .map(move |(x, y, to)| {
            let h = pixel.min(to - y);
            let dx = (x - cx) as f32 + pixel as f32 / 2.0;
            let dy = y as f32 + h as f32 / 2.0;
            let turn = dx.atan2(-dy).rem_euclid(std::f32::consts::TAU) / std::f32::consts::TAU;
            let cell = ViewRect {
                x,
                y: cy + y,
                w: pixel,
                h,
            };
            (cell, turn < progress)
        })
}

fn draw_arm_ring(
    d: &mut impl RaylibDraw,
    face: &Face,
    center: (i32, i32),
    scale: i32,
    progress: f32,
) {
    let (radius, thickness) = arm_ring_span(face, scale);
    let disc = Disc {
        center,
        radius,
        pixel: PIXEL_UNIT,
    };
    let track = faded(theme().background, RING_TRACK_ALPHA);
    for (cell, lit) in ring_cells(&disc, thickness, progress) {
        let tint = if lit { theme().accent } else { track };
        fill(d, cell.x, cell.y, cell.w, cell.h, tint);
    }
}

fn dpad_arms(center: (f32, f32), size: f32) -> [(ViewRect, DpadSide); 4] {
    let thickness = (size / 3.0).round() as i32;
    let reach = ((size - thickness as f32) / 2.0).round() as i32;
    let left = center.0.round() as i32 - thickness / 2;
    let top = center.1.round() as i32 - thickness / 2;
    let arm = |x: i32, y: i32, w: i32, h: i32| ViewRect { x, y, w, h };
    [
        (arm(left - reach, top, reach, thickness), DpadSide::Left),
        (
            arm(left + thickness, top, reach, thickness),
            DpadSide::Right,
        ),
        (arm(left, top - reach, thickness, reach), DpadSide::Up),
        (arm(left, top + thickness, thickness, reach), DpadSide::Down),
    ]
}

#[derive(Clone, Copy)]
enum DpadSide {
    Left,
    Right,
    Up,
    Down,
}

fn side_held(state: DpadState, side: DpadSide) -> bool {
    match side {
        DpadSide::Left => state.left,
        DpadSide::Right => state.right,
        DpadSide::Up => state.up,
        DpadSide::Down => state.down,
    }
}

fn chevron(side: DpadSide, rect: &ViewRect) -> [Vector2; 3] {
    let cx = rect.x as f32 + rect.w as f32 / 2.0;
    let cy = rect.y as f32 + rect.h as f32 / 2.0;
    let r = rect.w.min(rect.h) as f32 * 0.25;
    let points = match side {
        DpadSide::Left => [(-r, 0.0), (r, r), (r, -r)],
        DpadSide::Right => [(r, 0.0), (-r, -r), (-r, r)],
        DpadSide::Up => [(0.0, -r), (-r, r), (r, r)],
        DpadSide::Down => [(0.0, r), (r, -r), (-r, -r)],
    };
    points.map(|(x, y)| Vector2::new(cx + x, cy + y))
}

fn moved(rect: ViewRect, offset: (i32, i32)) -> ViewRect {
    ViewRect {
        x: rect.x + offset.0,
        y: rect.y + offset.1,
        ..rect
    }
}

fn arm_outline(
    d: &mut impl RaylibDraw,
    rect: &ViewRect,
    side: DpadSide,
    thickness: i32,
    tint: Rgba,
) {
    let t = thickness;
    let ViewRect { x, y, w, h } = *rect;
    match side {
        DpadSide::Left => {
            fill(d, x, y, w, t, tint);
            fill(d, x, y + h - t, w, t, tint);
            fill(d, x, y + t, t, h - 2 * t, tint);
        }
        DpadSide::Right => {
            fill(d, x, y, w, t, tint);
            fill(d, x, y + h - t, w, t, tint);
            fill(d, x + w - t, y + t, t, h - 2 * t, tint);
        }
        DpadSide::Up => {
            fill(d, x, y, t, h, tint);
            fill(d, x + w - t, y, t, h, tint);
            fill(d, x + t, y, w - 2 * t, t, tint);
        }
        DpadSide::Down => {
            fill(d, x, y, t, h, tint);
            fill(d, x + w - t, y, t, h, tint);
            fill(d, x + t, y + h - t, w - 2 * t, t, tint);
        }
    }
}

fn arm_body(rect: &ViewRect, side: DpadSide, thickness: i32) -> ViewRect {
    let t = thickness;
    let ViewRect { x, y, w, h } = *rect;
    let (x, y, w, h) = match side {
        DpadSide::Left => (x + t, y + t, w - t, h - 2 * t),
        DpadSide::Right => (x, y + t, w - t, h - 2 * t),
        DpadSide::Up => (x + t, y + t, w - 2 * t, h - t),
        DpadSide::Down => (x + t, y, w - 2 * t, h - t),
    };
    ViewRect { x, y, w, h }
}

fn draw_hub(d: &mut impl RaylibDraw, hub: ViewRect, thickness: i32, skin: &Skin) {
    let t = thickness;
    let ViewRect { x, y, w, h } = hub;
    fill(d, x + t, y, w - 2 * t, h, skin.body);
    fill(d, x, y + t, t, h - 2 * t, skin.body);
    fill(d, x + w - t, y + t, t, h - 2 * t, skin.body);
    for corner_x in [x, x + w - t] {
        for corner_y in [y, y + h - t] {
            fill(d, corner_x, corner_y, t, t, skin.edge);
        }
    }
}

fn draw_dpad(d: &mut impl RaylibDraw, view: &PadView) {
    let tilt = view.tilt();
    let presence = view.presence(PadPart::Dpad);
    let thickness = border(view.scale);
    let arms = dpad_arms(view.layout.dpad.center, view.layout.dpad.size)
        .map(|(rect, side)| (moved(rect, tilt), side));
    let [(left, _), (right, _), (up, _), (down, _)] = arms;
    let hub = ViewRect {
        x: up.x,
        y: left.y,
        w: up.w,
        h: left.h,
    };
    let resting = view.look(false, 0.0, presence);
    let drop = (button_shadow(view.scale) - tilt.1.max(0)).max(0);
    for rect in [left, right, down] {
        fill(d, rect.x, rect.y + rect.h, rect.w, drop, resting.shadow);
    }
    draw_hub(d, hub, thickness, &resting);
    for (rect, side) in arms {
        let press = view.press(PadPart::Dpad, arm_slot(side));
        let arm = view.look(false, press, presence);
        let body = arm_body(&rect, side, thickness);
        fill(d, body.x, body.y, body.w, body.h, arm.body);
        arm_outline(d, &rect, side, thickness, arm.edge);
        let [tip, a, b] = chevron(side, &rect);
        d.draw_triangle(tip, a, b, color(arm.glyph));
    }
    for (rect, side) in arms {
        if let Some(progress) = view.ripple(PadPart::Dpad, arm_slot(side)) {
            let grown = scaled_rect(rect, 1.0 + RIPPLE_GROWTH * progress);
            let tint = ripple_tint(&resting, progress);
            outline(d, &grown, PIXEL_UNIT * view.scale, tint);
        }
    }
}

fn glyph_stroke(radius: f32) -> f32 {
    (radius * 0.12).max(PIXEL_UNIT as f32)
}

pub(crate) fn draw_symbol(
    d: &mut impl RaylibDraw,
    control: PadControl,
    center: Vector2,
    reach: f32,
    stroke: f32,
    tint: Rgba,
) {
    let tint = color(tint);
    match control {
        PadControl::Cross => {
            draw_segment(
                d,
                Vector2::new(center.x - reach, center.y - reach),
                Vector2::new(center.x + reach, center.y + reach),
                stroke,
                tint,
            );
            draw_segment(
                d,
                Vector2::new(center.x - reach, center.y + reach),
                Vector2::new(center.x + reach, center.y - reach),
                stroke,
                tint,
            );
        }
        PadControl::Circle => {
            d.draw_ring(
                center,
                reach - stroke / 2.0,
                reach + stroke / 2.0,
                0.0,
                360.0,
                24,
                tint,
            );
        }
        PadControl::Square => {
            d.draw_rectangle_lines_ex(
                Rectangle::new(center.x - reach, center.y - reach, reach * 2.0, reach * 2.0),
                stroke,
                tint,
            );
        }
        PadControl::Triangle => {
            let top = Vector2::new(center.x, center.y - reach);
            let right = Vector2::new(center.x + reach, center.y + reach * 0.8);
            let left = Vector2::new(center.x - reach, center.y + reach * 0.8);
            draw_segment(d, top, right, stroke, tint);
            draw_segment(d, right, left, stroke, tint);
            draw_segment(d, left, top, stroke, tint);
        }
        _ => {}
    }
}

fn face_legend(control: PadControl, hatch: Option<Hatch>) -> Option<&'static str> {
    match control {
        PadControl::Square if hatch.is_some_and(|hatch| hatch != Hatch::Detonate) => {
            hatch.map(|found| tr(found.label()))
        }
        PadControl::Cross if hatch == Some(Hatch::Detonate) => Some(tr("Boum")),
        PadControl::Cross => Some(tr("Tir")),
        PadControl::Circle => Some(tr("Saut")),
        PadControl::Square => Some(tr("Salto")),
        PadControl::Triangle => Some(tr("Arme")),
        _ => None,
    }
}

fn worn_legend(
    control: PadControl,
    hatch: Option<Hatch>,
    sights_only: bool,
) -> Option<&'static str> {
    if control == PadControl::Triangle && sights_only {
        return Some(tr("Viser"));
    }
    face_legend(control, hatch)
}

fn face_words() -> [&'static str; 8] {
    [
        tr("Saut"),
        tr("Salto"),
        tr("Tir"),
        tr("Arme"),
        tr("Viser"),
        tr("Entrer"),
        tr("Sortir"),
        tr("Boum"),
    ]
}

fn body_radius(radius: f32) -> f32 {
    radius * FACE_BODY
}

fn ink_width(text: &str, size: i32, width_of: &impl Fn(&str, i32) -> i32) -> i32 {
    width_of(text, size) - size
}

fn words_top(
    radius: f32,
    scale: i32,
    line: i32,
    width_of: &impl Fn(&str, i32) -> i32,
) -> Option<i32> {
    let disc = Disc {
        center: (0, 0),
        radius,
        pixel: PIXEL_UNIT * scale,
    };
    let inner = radius - border(scale) as f32;
    let reach = radius * SYMBOL_REACH;
    let height = line * scale;
    let mut shared = i32::MAX;
    for word in face_words() {
        let width = ink_width(word, scale, width_of);
        if (width + 1) as f32 / 2.0 + WORD_MARGIN as f32 > inner {
            return None;
        }
        shared = shared.min(legend_top(
            &disc,
            border(scale),
            WORD_MARGIN,
            (width, height),
        ));
    }
    let lifted = (-radius * SYMBOL_LIFT).min(shared as f32 - reach - scale as f32);
    (lifted - reach >= WORD_MARGIN as f32 - inner).then_some(shared)
}

pub(crate) fn face_words_fit(
    radius: f32,
    scale: i32,
    line: i32,
    width_of: impl Fn(&str, i32) -> i32,
) -> bool {
    words_top(body_radius(radius), scale, line, &width_of).is_some()
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Legend {
    pub text: &'static str,
    pub size: i32,
    pub width: i32,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct FacePlan {
    pub radius: f32,
    pub symbol_drop: f32,
    pub reach: f32,
    pub baseline: i32,
    pub legend: Option<Legend>,
}

pub(crate) fn face_plan(
    radius: f32,
    scale: i32,
    control: PadControl,
    (hatch, sights_only): (Option<Hatch>, bool),
    line: i32,
    width_of: impl Fn(&str, i32) -> i32,
) -> FacePlan {
    let radius = body_radius(radius);
    let Some(top) = words_top(radius, scale, line, &width_of) else {
        return FacePlan {
            radius,
            symbol_drop: 0.0,
            reach: radius * LONE_SYMBOL_REACH,
            baseline: 0,
            legend: None,
        };
    };
    let reach = radius * SYMBOL_REACH;
    let legend = worn_legend(control, hatch, sights_only).map(|text| Legend {
        text,
        size: scale,
        width: ink_width(text, scale, &width_of),
    });
    FacePlan {
        radius,
        symbol_drop: (-radius * SYMBOL_LIFT).min(top as f32 - reach - scale as f32),
        reach,
        baseline: top + line * scale,
        legend,
    }
}

fn legend_top(disc: &Disc, thickness: i32, margin: i32, text: (i32, i32)) -> i32 {
    let (width, height) = text;
    let half = (width + 1) / 2;
    let column = (half - 1).max(0) / disc.pixel * disc.pixel;
    let edge = inner_half(disc.radius, column, disc.pixel, thickness);
    let preferred = (disc.radius * 0.2).round() as i32;
    preferred.min(edge - margin - height)
}

fn draw_face_button(
    d: &mut impl RaylibDraw,
    ui: &UiResources,
    view: &PadView,
    control: PadControl,
) {
    let plan = face_plan(
        view.layout.face.radius,
        view.scale,
        control,
        (view.hatch, view.layout.sights_only),
        ui.text_size(1),
        |text, size| ui.text_width(text, size),
    );
    let rest_radius = plan.radius;
    let Some(center) = view.layout.face.button_center(control) else {
        return;
    };
    let slot = control_slot(control);
    let part = PadPart::Button(control);
    let press = view.press(part, slot);
    let filled = control == PadControl::Cross
        || (control == PadControl::Square && view.hatch == Some(Hatch::Waiting));
    let dark = control == PadControl::Triangle && view.anim.arm_dark;
    let tone = if dark { 0.0 } else { press };
    let look = view.look(filled, tone, view.presence(part));
    let shadow = button_shadow(view.scale);
    let offset = sink_offset(press, shadow);
    let radius = rest_radius * (1.0 - PRESS_SQUASH * press);
    let (cx, cy) = (center.0.round() as i32, center.1.round() as i32 + offset);
    let disc = Disc {
        center: (cx, cy),
        radius,
        pixel: PIXEL_UNIT * view.scale,
    };
    disc.shadow(d, shadow - offset, look.shadow);
    disc.ring(d, border(view.scale), look.edge);
    disc.body(d, border(view.scale), look.body);
    if control == PadControl::Triangle
        && let Some(progress) = view.anim.arm_ring
    {
        let rest = (cx, center.1.round() as i32);
        draw_arm_ring(d, &view.layout.face, rest, view.scale, progress);
    }
    draw_symbol(
        d,
        control,
        Vector2::new(cx as f32, cy as f32 + plan.symbol_drop),
        plan.reach,
        glyph_stroke(radius),
        look.glyph,
    );
    if let Some(legend) = plan.legend {
        let top = plan.baseline - ui.text_size(legend.size);
        let at = (cx - legend.width / 2, cy + top);
        ui.draw_text(d, legend.text, at, legend.size, look.glyph);
    }
    if let Some(progress) = view.ripple(part, slot) {
        let ring = Disc {
            radius: rest_radius * (1.0 + RIPPLE_GROWTH * progress),
            ..disc
        };
        ring.ring(d, ring.pixel, ripple_tint(&look, progress));
    }
}

fn fuse_digit(seconds: u8) -> &'static str {
    match seconds {
        1 => "1",
        2 => "2",
        3 => "3",
        4 => "4",
        _ => "5",
    }
}

fn draw_content(
    d: &mut impl RaylibDraw,
    ui: &UiResources,
    view: &PadView,
    control: PadControl,
    body: &ViewRect,
    (tint, icon_scale): (Rgba, i32),
) {
    let icon = |d: &mut _, rect: &ViewRect, icon| ui.draw_glyph(d, rect, icon, tint, icon_scale);
    match control {
        PadControl::L1 => icon(d, body, Icon::Minus),
        PadControl::R1 => icon(d, body, Icon::Plus),
        PadControl::Options => icon(d, body, Icon::Pause),
        PadControl::Chat => icon(d, body, Icon::MessageCircle),
        PadControl::Fuse => {
            let digit = fuse_digit(view.fuse_seconds);
            let side = ICON_SIZE * icon_scale;
            let gap = PIXEL_UNIT * view.scale;
            let width = side + gap + ui.text_width(digit, view.scale);
            let start = body.x + (body.w - width) / 2;
            let slot = ViewRect {
                x: start,
                w: side,
                ..*body
            };
            icon(d, &slot, Icon::Timer);
            let y = body.y + (body.h - ui.text_size(view.scale)) / 2;
            ui.draw_text(d, digit, (start + side + gap, y), view.scale, tint);
        }
        PadControl::Cross | PadControl::Circle | PadControl::Square | PadControl::Triangle => {}
    }
}

#[derive(Clone, Copy)]
pub struct ButtonStyle {
    pub opacity: PadOpacity,
    pub scale: i32,
    pub presence: Presence,
    pub solid: bool,
}

fn draw_body(d: &mut impl RaylibDraw, body: &ViewRect, scale: i32, look: &Skin) {
    let thickness = border(scale);
    outline(d, body, thickness, look.edge);
    fill(
        d,
        body.x + thickness,
        body.y + thickness,
        body.w - 2 * thickness,
        body.h - 2 * thickness,
        look.body,
    );
}

pub fn draw_plate(d: &mut impl RaylibDraw, rect: &ViewRect, style: ButtonStyle) {
    draw_body(
        d,
        rect,
        style.scale,
        &skin(style.opacity, false, 0.0, style.presence),
    );
}

pub fn draw_raised<D: RaylibDraw>(
    d: &mut D,
    rect: ViewRect,
    (press, ripple): (f32, Option<f32>),
    filled: bool,
    style: ButtonStyle,
    content: impl FnOnce(&mut D, &ViewRect, Rgba),
) {
    let look = worn_skin(style.opacity, filled, press, (style.presence, style.solid));
    let sunk = sink(rect, press, button_shadow(style.scale));
    let body = sunk.body;
    fill(d, body.x, body.y + body.h, body.w, sunk.shadow, look.shadow);
    draw_body(d, &body, style.scale, &look);
    content(d, &body, look.glyph);
    if let Some(progress) = ripple {
        let grown = scaled_rect(rect, 1.0 + RIPPLE_GROWTH * progress);
        let tint = ripple_tint(&look, progress);
        outline(d, &grown, PIXEL_UNIT * style.scale, tint);
    }
}

fn draw_button(
    d: &mut impl RaylibDraw,
    ui: &UiResources,
    view: &PadView,
    control: PadControl,
    rect: ViewRect,
) {
    let slot = control_slot(control);
    let part = PadPart::Button(control);
    let press = (view.press(part, slot), view.ripple(part, slot));
    let style = ButtonStyle {
        opacity: view.opacity,
        scale: view.scale,
        presence: view.presence(part),
        solid: view.solid,
    };
    let icon_scale = (rect.h / ICON_SIZE).clamp(1, view.scale);
    draw_raised(d, rect, press, false, style, |d, body, glyph| {
        draw_content(d, ui, view, control, body, (glyph, icon_scale));
    });
}

pub struct PadView<'a> {
    pub layout: &'a PadLayout,
    pub anim: &'a PadAnim,
    pub blocked: Option<ViewRect>,
    pub opacity: PadOpacity,
    pub fuse_seconds: u8,
    pub hatch: Option<Hatch>,
    pub scale: i32,
    pub veiled: PadParts,
    pub solid: bool,
}

impl PadView<'_> {
    fn look(&self, filled: bool, press: f32, presence: Presence) -> Skin {
        worn_skin(self.opacity, filled, press, (presence, self.solid))
    }

    fn presence(&self, part: PadPart) -> Presence {
        if self.layout.idle.contains(part) {
            Presence::Idle
        } else if self.veiled.contains(part) {
            Presence::Veiled(clamp01(self.touched(part)))
        } else {
            Presence::Live
        }
    }

    fn touched(&self, part: PadPart) -> f32 {
        match part {
            PadPart::Dpad => ARM_SIDES
                .into_iter()
                .map(|side| self.anim.press(arm_slot(side)))
                .fold(0.0, f32::max),
            PadPart::Button(control) => self.anim.press(control_slot(control)),
        }
    }

    fn press(&self, part: PadPart, slot: usize) -> f32 {
        match self.presence(part) {
            Presence::Idle => 0.0,
            Presence::Live | Presence::Veiled(_) => self.anim.press(slot),
        }
    }

    fn ripple(&self, part: PadPart, slot: usize) -> Option<f32> {
        match self.presence(part) {
            Presence::Idle => None,
            Presence::Live | Presence::Veiled(_) => self.anim.ripple(slot),
        }
    }

    fn tilt(&self) -> (i32, i32) {
        match self.presence(PadPart::Dpad) {
            Presence::Idle => (0, 0),
            Presence::Live | Presence::Veiled(_) => self.anim.tilt(self.scale),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Outline {
    Round { center: (i32, i32), radius: f32 },
    Frame(ViewRect),
}

impl Outline {
    pub fn grown(self, by: i32) -> Outline {
        match self {
            Outline::Round { center, radius } => Outline::Round {
                center,
                radius: radius + by as f32,
            },
            Outline::Frame(rect) => Outline::Frame(ViewRect {
                x: rect.x - by,
                y: rect.y - by,
                w: rect.w + 2 * by,
                h: rect.h + 2 * by,
            }),
        }
    }

    pub fn distance(&self, other: &Outline) -> f32 {
        let beyond = |point: f32, start: i32, length: i32| {
            (start as f32 - point)
                .max(point - (start + length) as f32)
                .max(0.0)
        };
        let from_rect = |(x, y): (i32, i32), rect: &ViewRect| {
            beyond(x as f32, rect.x, rect.w).hypot(beyond(y as f32, rect.y, rect.h))
        };
        match (self, other) {
            (
                Outline::Round { center, radius },
                Outline::Round {
                    center: at,
                    radius: far,
                },
            ) => ((center.0 - at.0) as f32).hypot((center.1 - at.1) as f32) - radius - far,
            (Outline::Round { center, radius }, Outline::Frame(rect))
            | (Outline::Frame(rect), Outline::Round { center, radius }) => {
                from_rect(*center, rect) - radius
            }
            (Outline::Frame(one), Outline::Frame(two)) => {
                let gap = |a: i32, al: i32, b: i32, bl: i32| (b - a - al).max(a - b - bl);
                gap(one.x, one.w, two.x, two.w).max(gap(one.y, one.h, two.y, two.h)) as f32
            }
        }
    }
}

pub fn outline_of(layout: &PadLayout, part: PadPart, rect: ViewRect) -> Outline {
    let face = match part {
        PadPart::Button(control) => layout.face.button_center(control),
        PadPart::Dpad => None,
    };
    face.map_or(Outline::Frame(rect), |center| Outline::Round {
        center: (center.0.round() as i32, center.1.round() as i32),
        radius: body_radius(layout.face.radius),
    })
}

pub fn beacon_reach(layout: &PadLayout, part: PadPart, rect: ViewRect, scale: i32) -> i32 {
    let worn = outline_of(layout, part, rect);
    layout
        .parts()
        .into_iter()
        .filter(|(other, _)| *other != part)
        .map(|(other, at)| worn.distance(&outline_of(layout, other, at)).floor() as i32)
        .fold(BEACON_REACH * scale, i32::min)
        .max(0)
}

pub fn beacon_parts(
    layout: &PadLayout,
    blocked: Option<&ViewRect>,
    parts: PadParts,
) -> Vec<(PadPart, ViewRect)> {
    layout
        .enabled_parts(blocked)
        .into_iter()
        .filter(|(part, _)| parts.contains(*part) && !layout.idle.contains(*part))
        .collect()
}

fn draw_outline(
    d: &mut impl RaylibDraw,
    worn: Outline,
    (thickness, pixel): (i32, i32),
    tint: Rgba,
) {
    match worn {
        Outline::Frame(rect) => outline(d, &rect, thickness, tint),
        Outline::Round { center, radius } => Disc {
            center,
            radius,
            pixel,
        }
        .ring(d, thickness, tint),
    }
}

pub fn draw_beacons(
    d: &mut impl RaylibDraw,
    (layout, blocked): (&PadLayout, Option<&ViewRect>),
    parts: PadParts,
    clock: f32,
    animated: bool,
    scale: i32,
) {
    let accent = theme().accent;
    let pen = (border(scale), PIXEL_UNIT * scale);
    for (part, rect) in beacon_parts(layout, blocked, parts) {
        let worn = outline_of(layout, part, rect);
        draw_outline(d, worn, pen, accent);
        if !animated {
            continue;
        }
        let phase = clock.rem_euclid(BEACON_PERIOD) / BEACON_PERIOD;
        let reach = beacon_reach(layout, part, rect, scale);
        let grow = (reach as f32 * phase).round() as i32;
        draw_outline(d, worn.grown(grow), pen, faded(accent, 1.0 - phase));
    }
}

pub fn draw_pad(d: &mut impl RaylibDraw, ui: &UiResources, view: &PadView) {
    let enabled = view.layout.enabled_parts(view.blocked.as_ref());
    for (part, rect) in enabled {
        match part {
            PadPart::Dpad => draw_dpad(d, view),
            PadPart::Button(control) if FACE_CONTROLS.contains(&control) => {
                draw_face_button(d, ui, view, control)
            }
            PadPart::Button(control) => draw_button(d, ui, view, control, rect),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::anim::motion_dt;
    use crate::touch::pad_layout;

    const FRAME: f32 = 1.0 / 60.0;

    fn holding(control: PadControl) -> TouchFrame {
        TouchFrame {
            held_controls: vec![control],
            ..TouchFrame::default()
        }
    }

    #[test]
    fn a_resting_skin_keeps_its_colors_at_a_fraction_of_their_alpha() {
        for opacity in [PadOpacity::Low, PadOpacity::Medium, PadOpacity::High] {
            for filled in [false, true] {
                let live = skin(opacity, filled, 0.0, Presence::Live);
                let idle = skin(opacity, filled, 0.0, Presence::Idle);
                let pairs = [
                    (live.body, idle.body),
                    (live.edge, idle.edge),
                    (live.glyph, idle.glyph),
                    (live.shadow, idle.shadow),
                    (live.ripple, idle.ripple),
                ];
                for (live, idle) in pairs {
                    assert_eq!((idle.r, idle.g, idle.b), (live.r, live.g, live.b));
                    let expected = (f32::from(live.a) * IDLE_ALPHA).round() as u8;
                    assert_eq!(idle.a, expected, "{opacity:?} {filled}");
                }
            }
        }
    }

    #[test]
    fn a_veiled_skin_rests_faded_and_fills_up_under_the_finger() {
        for filled in [false, true] {
            let live = skin(PadOpacity::Medium, filled, 0.0, Presence::Live);
            let idle = skin(PadOpacity::Medium, filled, 0.0, Presence::Idle);
            let resting = skin(PadOpacity::Medium, filled, 0.0, Presence::Veiled(0.0));
            assert_eq!((resting.body, resting.edge), (idle.body, idle.edge));
            assert_eq!((resting.glyph, resting.shadow), (idle.glyph, idle.shadow));
            assert!(resting.body.a < live.body.a);
            let held = skin(PadOpacity::Medium, filled, 1.0, Presence::Veiled(1.0));
            let full = skin(PadOpacity::Medium, filled, 1.0, Presence::Live);
            assert_eq!((held.body, held.edge), (full.body, full.edge));
        }
    }

    #[test]
    fn a_veiled_part_stays_live_to_the_finger() {
        let part = PadPart::Button(PadControl::R1);
        let mut layout = pad_layout((844, 390), 22, 0);
        layout.shown = PadParts::ALL;
        let mut veiled = PadParts::default();
        veiled.insert(part);
        let mut anim = PadAnim::default();
        let slot = control_slot(PadControl::R1);
        let seen = |anim: &PadAnim| {
            let view = PadView {
                layout: &layout,
                anim,
                blocked: None,
                opacity: PadOpacity::Medium,
                fuse_seconds: 3,
                hatch: None,
                scale: 2,
                veiled,
                solid: false,
            };
            (view.presence(part), view.press(part, slot))
        };
        assert_eq!(seen(&anim), (Presence::Veiled(0.0), 0.0));
        let frame = holding(PadControl::R1);
        for _ in 0..120 {
            anim.update(&frame, motion_dt(FRAME, false));
        }
        assert_eq!(seen(&anim), (Presence::Veiled(1.0), 1.0));
    }

    #[test]
    fn a_resting_part_neither_sinks_nor_ripples() {
        let part = PadPart::Button(PadControl::Cross);
        let mut anim = PadAnim::default();
        let frame = TouchFrame {
            dpad: DpadState {
                right: true,
                ..DpadState::default()
            },
            ..holding(PadControl::Cross)
        };
        anim.update(&frame, FRAME);
        let mut layout = pad_layout((844, 390), 22, 36);
        let slot = control_slot(PadControl::Cross);
        let view = |layout: &PadLayout| {
            let view = PadView {
                layout,
                anim: &anim,
                blocked: None,
                opacity: PadOpacity::Medium,
                fuse_seconds: 3,
                hatch: None,
                scale: 2,
                veiled: PadParts::default(),
                solid: false,
            };
            (
                view.presence(part),
                view.press(part, slot),
                view.ripple(part, slot),
                view.tilt(),
            )
        };
        let (presence, press, ripple, tilt) = view(&layout);
        assert_eq!(presence, Presence::Live);
        assert!(press > 0.0 && ripple.is_some() && tilt != (0, 0));
        layout.idle.insert(part);
        layout.idle.insert(PadPart::Dpad);
        assert_eq!(view(&layout), (Presence::Idle, 0.0, None, (0, 0)));
    }

    #[test]
    fn disc_columns_are_symmetric_and_stay_inside_the_radius() {
        for radius in [9.0_f32, 29.6, 45.6] {
            for pixel in [2, 4] {
                let columns: Vec<(i32, i32)> = disc_columns(radius, pixel).collect();
                assert!(!columns.is_empty());
                for (x, half) in &columns {
                    assert!(columns.contains(&(-x - pixel, *half)));
                    assert!(*half > 0 && *half as f32 <= radius);
                    assert!(x.abs() as f32 <= radius);
                    assert!((x + pixel).abs() as f32 <= radius);
                }
            }
        }
    }

    fn legend_width(text: &str, size: i32) -> i32 {
        let width = match text {
            "Tir" => 12,
            "Salto" => 25,
            _ => 22,
        };
        width * size
    }

    #[test]
    fn the_backflip_button_says_what_the_hatch_does() {
        assert_eq!(face_legend(PadControl::Square, None), Some("Salto"));
        assert_eq!(
            face_legend(PadControl::Square, Some(Hatch::Land)),
            Some("Sortir")
        );
        assert_eq!(
            face_legend(PadControl::Circle, Some(Hatch::Land)),
            Some("Saut")
        );
    }

    #[test]
    fn the_cross_says_it_blows_the_sheep_up() {
        let hatch = Some(Hatch::Detonate);
        assert_eq!(face_legend(PadControl::Cross, hatch), Some("Boum"));
        assert_eq!(face_legend(PadControl::Square, hatch), Some("Salto"));
    }

    #[test]
    fn face_buttons_write_every_word_at_the_interface_size_or_none() {
        for (radius, scale, written) in [(27.4, 2, false), (82.0, 2, true), (10.0, 2, false)] {
            assert_eq!(
                face_words_fit(radius, scale, 10, legend_width),
                written,
                "{radius} {scale}"
            );
            for control in FACE_CONTROLS {
                let plan = face_plan(radius, scale, control, (None, false), 10, legend_width);
                assert_eq!(
                    plan.legend.map(|legend| legend.size),
                    written.then_some(scale)
                );
            }
        }
    }

    #[test]
    fn one_wide_word_silences_every_face_button() {
        let wide = |text: &str, size: i32| {
            let width = if text == "Entrer" { 200 } else { 10 };
            width * size
        };
        assert!(!face_words_fit(82.0, 2, 10, wide));
        let plan = face_plan(82.0, 2, PadControl::Circle, (None, false), 10, wide);
        assert!(plan.legend.is_none());
        assert_eq!(plan.symbol_drop, 0.0);
        assert!(plan.reach > plan.radius * SYMBOL_REACH);
    }

    #[test]
    fn face_bodies_and_their_shadows_never_touch() {
        for screen in [(640, 360), (844, 390), (932, 430), (1280, 720)] {
            let face = pad_layout(screen, 22, 36).face;
            let spacing = face.offset * std::f32::consts::SQRT_2;
            for scale in [1, 2] {
                let span = 2.0 * body_radius(face.radius) + button_shadow(scale) as f32;
                assert!(span < spacing, "{screen:?} {scale} {span} {spacing}");
            }
        }
    }

    #[test]
    fn face_words_stay_off_the_bottom_edge() {
        for height in [360, 375, 390, 430, 600, 768, 1024, 1440] {
            for scale in [1, 2] {
                let radius = body_radius(pad_layout((height * 2, height), 22, 36).face.radius);
                let Some(top) = words_top(radius, scale, 10, &legend_width) else {
                    continue;
                };
                let disc = Disc {
                    center: (0, 0),
                    radius,
                    pixel: PIXEL_UNIT * scale,
                };
                for text in face_words() {
                    let width = legend_width(text, scale) - scale;
                    let text_height = 10 * scale;
                    for (x, _, inner) in disc.columns(border(scale)) {
                        if x < (width + 1) / 2 && x + disc.pixel > -(width / 2) {
                            assert!(
                                top + text_height + WORD_MARGIN <= inner,
                                "{height} {scale} {text} {top} {inner}"
                            );
                        }
                    }
                }
            }
        }
    }

    fn luminance(tint: Rgba) -> f32 {
        let linear = |channel: u8| {
            let value = f32::from(channel) / 255.0;
            if value <= 0.04045 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(tint.r) + 0.7152 * linear(tint.g) + 0.0722 * linear(tint.b)
    }

    fn over(top: Rgba, under: Rgba) -> Rgba {
        let solid = Rgba { a: 255, ..top };
        mixed(under, solid, f32::from(top.a) / 255.0)
    }

    #[test]
    fn mission_buttons_read_over_the_palest_sky_and_clouds() {
        let mut skies = vec![Rgba::hex(0xffffff)];
        for look in sf_assets::look::Look::ALL {
            skies.extend(crate::look::sky_bands(look));
        }
        let mut faint = Vec::new();
        let mut edges = std::collections::BTreeSet::new();
        for filled in [false, true] {
            for (idle, least) in [(false, 4.5), (true, 3.0)] {
                for press in [0.0, 1.0] {
                    if idle && press > 0.0 {
                        continue;
                    }
                    let look = solid_skin(filled, press, idle);
                    edges.insert((look.edge.r, look.edge.g, look.edge.b, look.edge.a));
                    for &sky in &skies {
                        let body = over(look.body, sky);
                        let glyph = over(look.glyph, body);
                        let (a, b) = (luminance(body) + 0.05, luminance(glyph) + 0.05);
                        let ratio = a.max(b) / a.min(b);
                        if ratio < least {
                            faint.push((filled, idle, press, sky, ratio));
                        }
                    }
                }
            }
        }
        assert!(
            faint.is_empty(),
            "{}: {:?}",
            faint.len(),
            &faint[..faint.len().min(5)]
        );
        assert_eq!(edges.len(), 1, "{edges:?}");
    }

    #[test]
    fn the_hold_ring_clears_every_neighbour_and_edge() {
        for (screen, coarse) in crate::setup_layout::TEST_SCREENS {
            if !coarse {
                continue;
            }
            let scale = crate::layout::mission_scale(screen, coarse);
            let layout = pad_layout(screen, 60, 0);
            let face = layout.face;
            let triangle = face.button_center(PadControl::Triangle).expect("face");
            let center = (triangle.0.round() as i32, triangle.1.round() as i32);
            let (radius, thickness) = arm_ring_span(&face, scale);
            assert!(thickness >= 2, "{screen:?}");
            let disc = Disc {
                center,
                radius,
                pixel: PIXEL_UNIT,
            };
            let ring = Outline::Round { center, radius };
            for (part, rect) in layout.parts() {
                if part == PadPart::Button(PadControl::Triangle) {
                    continue;
                }
                let apart = ring.distance(&outline_of(&layout, part, rect));
                assert!(apart >= 0.0, "{screen:?} {part:?} {apart}");
            }
            let body = body_radius(face.radius);
            for (cell, _) in ring_cells(&disc, thickness, 1.0) {
                assert!(cell.x >= 0 && cell.x + cell.w <= screen.0, "{screen:?}");
                assert!(cell.y >= 0 && cell.y + cell.h <= screen.1, "{screen:?}");
                let x = (cell.x - center.0) as f32 + cell.w as f32 / 2.0;
                let y = (cell.y - center.1) as f32 + cell.h as f32 / 2.0;
                assert!(x.hypot(y) > body - PIXEL_UNIT as f32, "{screen:?}");
            }
        }
    }

    #[test]
    fn the_hold_ring_fills_clockwise_from_the_top() {
        let disc = Disc {
            center: (100, 100),
            radius: 30.0,
            pixel: PIXEL_UNIT,
        };
        let lit = |progress| -> Vec<ViewRect> {
            ring_cells(&disc, 4, progress)
                .filter(|(_, lit)| *lit)
                .map(|(cell, _)| cell)
                .collect()
        };
        assert!(lit(0.0).is_empty());
        let quarter = lit(0.25);
        assert!(!quarter.is_empty());
        assert!(quarter.iter().all(|cell| cell.x >= 100 && cell.y < 100));
        assert!(lit(0.5).iter().all(|cell| cell.x >= 100));
        assert_eq!(lit(1.0).len(), ring_cells(&disc, 4, 1.0).count());
    }

    #[test]
    fn the_weapon_button_says_what_is_left_of_it() {
        let arm = PadControl::Triangle;
        assert_eq!(worn_legend(arm, None, false), Some("Arme"));
        assert_eq!(worn_legend(arm, None, true), Some("Viser"));
        assert_eq!(worn_legend(PadControl::Circle, None, true), Some("Saut"));
    }

    #[test]
    fn the_hold_ring_stays_without_animations() {
        let mut anim = PadAnim::default();
        let frame = TouchFrame {
            arm_ring: Some(0.5),
            ..TouchFrame::default()
        };
        anim.update(&frame, motion_dt(FRAME, false));
        assert_eq!(anim.arm_ring, Some(0.5));
    }

    #[test]
    fn the_beacon_leaves_the_weapon_button_while_the_circle_moves() {
        let mut parts = PadParts::default();
        parts.insert(PadPart::Button(PadControl::Triangle));
        parts.insert(PadPart::Dpad);
        let mut anim = PadAnim::default();
        assert_eq!(anim.beacons(parts), parts);
        let holding = TouchFrame {
            arm_dark: true,
            ..TouchFrame::default()
        };
        anim.update(&holding, motion_dt(FRAME, true));
        let quiet = parts.without(PadPart::Button(PadControl::Triangle));
        assert_eq!(anim.beacons(parts), quiet);
        let lit = TouchFrame {
            arm_ring: Some(1.0),
            held_controls: vec![PadControl::Triangle],
            ..TouchFrame::default()
        };
        anim.update(&lit, motion_dt(FRAME, true));
        assert_eq!(anim.beacons(parts), quiet);
    }

    #[test]
    fn the_press_that_turned_fine_aim_off_never_colours_the_disc() {
        let mut anim = PadAnim::default();
        let held = |dark| TouchFrame {
            held_controls: vec![PadControl::Triangle],
            arm_dark: dark,
            ..TouchFrame::default()
        };
        anim.update(&held(true), motion_dt(FRAME, true));
        anim.update(&TouchFrame::default(), motion_dt(FRAME, true));
        assert!(anim.arm_dark);
        anim.update(&held(false), motion_dt(FRAME, true));
        assert!(!anim.arm_dark);
    }

    #[test]
    fn a_beacon_never_reaches_a_neighbouring_button() {
        for (screen, coarse) in crate::setup_layout::TEST_SCREENS {
            if !coarse {
                continue;
            }
            let scale = crate::layout::mission_scale(screen, coarse);
            let mut layout = pad_layout(screen, 60, 0);
            crate::mission_framing::mission_layout(&mut layout, true);
            let parts = layout.parts();
            for &(part, rect) in &parts {
                let reach = beacon_reach(&layout, part, rect, scale);
                assert!(reach >= 1, "{screen:?} {part:?} {reach}");
                let worn = outline_of(&layout, part, rect);
                let round = matches!(worn, Outline::Round { .. });
                let face = matches!(part, PadPart::Button(c) if FACE_CONTROLS.contains(&c));
                assert_eq!(round, face, "{part:?}");
                for &(other, at) in parts.iter().filter(|(other, _)| *other != part) {
                    let neighbour = outline_of(&layout, other, at);
                    assert!(
                        worn.grown(reach).distance(&neighbour) >= 0.0,
                        "{screen:?} {part:?} {other:?} {reach}"
                    );
                }
            }
        }
    }

    #[test]
    fn the_fire_symbol_contrasts_with_its_body_on_any_sky() {
        let skies = [theme().background, Rgba::hex(0xb8c8e0)];
        for opacity in [PadOpacity::Low, PadOpacity::Medium, PadOpacity::High] {
            for press in [0.0, 1.0] {
                let look = skin(opacity, true, press, Presence::Live);
                for sky in skies {
                    let body = over(look.body, sky);
                    let glyph = over(look.glyph, body);
                    let (a, b) = (luminance(body) + 0.05, luminance(glyph) + 0.05);
                    let ratio = a.max(b) / a.min(b);
                    assert!(ratio >= 3.0, "{opacity:?} {press} {sky:?} {ratio}");
                }
            }
        }
    }

    #[test]
    fn a_sunk_button_stays_within_its_resting_place_and_shadow() {
        let rest = ViewRect {
            x: 27,
            y: 30,
            w: 78,
            h: 35,
        };
        for scale in [1, 2] {
            let shadow = button_shadow(scale);
            for step in 0..=15 {
                let sunk = sink(rest, step as f32 / 10.0, shadow);
                assert!(sunk.body.x >= rest.x && sunk.body.y >= rest.y);
                assert!(sunk.body.x + sunk.body.w <= rest.x + rest.w);
                assert!(sunk.body.y + sunk.body.h + sunk.shadow <= rest.y + rest.h + shadow);
            }
        }
        let up = sink(rest, 0.0, 4);
        assert_eq!((up.body, up.shadow), (rest, 4));
        assert_eq!(sink(rest, 1.0, 4).shadow, 0);
    }

    #[test]
    fn a_brief_press_stays_visible_then_settles() {
        let mut anim = PadAnim::default();
        let slot = control_slot(PadControl::Circle);
        anim.update(&holding(PadControl::Circle), FRAME);
        assert_eq!(anim.ripple(slot), Some(0.0));
        let mut peak = 0.0_f32;
        for _ in 0..6 {
            anim.update(&TouchFrame::default(), FRAME);
            peak = peak.max(anim.press(slot));
        }
        assert!(peak > 0.2, "{peak}");
        for _ in 0..120 {
            anim.update(&TouchFrame::default(), FRAME);
        }
        assert_eq!(anim.press(slot), 0.0);
        assert_eq!(anim.ripple(slot), None);
    }

    #[test]
    fn without_animations_a_press_is_instant_and_has_no_ripple() {
        let mut anim = PadAnim::default();
        let slot = control_slot(PadControl::Cross);
        let instant = motion_dt(FRAME, false);
        anim.update(&holding(PadControl::Cross), instant);
        assert_eq!((anim.press(slot), anim.ripple(slot)), (1.0, None));
        anim.update(&TouchFrame::default(), instant);
        assert_eq!(anim.press(slot), 0.0);
    }

    #[test]
    fn a_bar_button_sinks_for_a_click_or_a_key_and_settles() {
        let instant = motion_dt(FRAME, false);
        let mut presses = BarPresses::default();
        presses.update(Some(BarHit::Next), true, &[], instant);
        assert_eq!(presses.press(BarHit::Next).0, 1.0);
        assert_eq!(presses.press(BarHit::Previous).0, 0.0);
        presses.update(None, true, &[], instant);
        assert_eq!(presses.press(BarHit::Next).0, 1.0);
        presses.update(None, false, &[], instant);
        assert_eq!(presses.press(BarHit::Next).0, 0.0);
        presses.update(None, true, &[], instant);
        assert_eq!(presses.press(BarHit::Next).0, 0.0);
        presses.update(None, false, &[BarHit::Speed(3), BarHit::Previous], instant);
        assert_eq!(presses.press(BarHit::Speed(3)).0, 1.0);
        assert_eq!(presses.press(BarHit::Previous).0, 1.0);
        assert_eq!(presses.press(BarHit::Speed(4)).0, 0.0);
        presses.update(None, false, &[], instant);
        presses.update(Some(BarHit::Speed(4)), true, &[], FRAME);
        assert_eq!(presses.press(BarHit::Speed(4)).1, Some(0.0));
        for _ in 0..120 {
            presses.update(None, false, &[], FRAME);
        }
        assert_eq!(presses.press(BarHit::Speed(4)), (0.0, None));
    }

    #[test]
    fn the_dpad_tilts_toward_the_held_arms() {
        let mut anim = PadAnim::default();
        let frame = TouchFrame {
            dpad: DpadState {
                left: true,
                down: true,
                ..DpadState::default()
            },
            ..TouchFrame::default()
        };
        anim.update(&frame, motion_dt(FRAME, false));
        assert_eq!(anim.tilt(2), (-4, 4));
    }
}
