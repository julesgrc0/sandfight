use crate::gfx::{color, faded};
use crate::input::FrameInput;
use crate::layout::Rect as ViewRect;
use crate::theme::theme;
use crate::touch::{
    DpadState, FACE_CONTROLS, MouseButtonState, MouseFinger, PadContext, PadControl, PadLayout,
    PadPart, PadVisibility, TouchFrame, TouchPoint, TouchTracker, real_input_used,
};
use crate::touch_settings::{PadOpacity, TouchControls};
use crate::ui::UiResources;
use raylib::prelude::*;
use sf_assets::{Icon, Rgba};

const BORDER: f32 = 2.0;
const CHAT_ICON_SIZE: i32 = 16;

#[cfg(target_os = "emscripten")]
fn read_points(rl: &RaylibHandle) -> Vec<TouchPoint> {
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

#[cfg(not(target_os = "emscripten"))]
fn read_points(_rl: &RaylibHandle) -> Vec<TouchPoint> {
    Vec::new()
}

pub struct PadSpec<'a> {
    pub layout: &'a PadLayout,
    pub blocked: Option<ViewRect>,
    pub fuse_seconds: u8,
}

#[derive(Default)]
pub struct TouchRuntime {
    tracker: TouchTracker,
    visibility: PadVisibility,
    mouse: MouseFinger,
    shown: bool,
    frame: TouchFrame,
}

impl TouchRuntime {
    pub fn read(
        &mut self,
        rl: &RaylibHandle,
        input: &mut FrameInput,
        controls: TouchControls,
        pad: Option<PadSpec>,
    ) -> &TouchFrame {
        let mut points = read_points(rl);
        match pad.as_ref().filter(|_| points.is_empty()) {
            Some(spec) => {
                let button = MouseButtonState {
                    position: input.mouse,
                    down: input.left_down,
                    pressed: input.left_pressed,
                };
                let on_pad = spec
                    .layout
                    .hit(input.mouse, spec.blocked.as_ref())
                    .is_some();
                points.extend(self.mouse.update(controls, button, on_pad));
            }
            None => self.mouse.release(),
        }
        let touching = !points.is_empty();
        let real_input = !touching && real_input_used(input);
        self.shown = self
            .visibility
            .update(controls, touching, real_input, rl.get_time());
        let context = pad.filter(|_| self.shown).map(|spec| PadContext {
            layout: spec.layout,
            blocked: spec.blocked,
            fuse_seconds: spec.fuse_seconds,
        });
        self.frame = self.tracker.update(&points, context.as_ref());
        self.frame.apply(input);
        &self.frame
    }

    pub fn shown(&self) -> bool {
        self.shown
    }

    pub fn frame(&self) -> &TouchFrame {
        &self.frame
    }
}

struct Palette {
    body: Rgba,
    pressed: Rgba,
    edge: Rgba,
    edge_pressed: Rgba,
    glyph: Rgba,
}

fn palette(opacity: PadOpacity) -> Palette {
    let colors = theme();
    let rest = opacity.resting_alpha();
    let held = opacity.pressed_alpha();
    Palette {
        body: faded(colors.text_dim, rest),
        pressed: faded(colors.text_dim, held),
        edge: faded(colors.text_dim, (rest + 0.2).min(1.0)),
        edge_pressed: faded(colors.text_dim, (held + 0.2).min(1.0)),
        glyph: faded(colors.text, (held + 0.1).min(1.0)),
    }
}

fn rectangle(rect: &ViewRect) -> Rectangle {
    Rectangle::new(rect.x as f32, rect.y as f32, rect.w as f32, rect.h as f32)
}

fn box_button(d: &mut impl RaylibDraw, rect: &ViewRect, held: bool, palette: &Palette) {
    let (body, edge) = if held {
        (palette.pressed, palette.edge_pressed)
    } else {
        (palette.body, palette.edge)
    };
    d.draw_rectangle(rect.x, rect.y, rect.w, rect.h, color(body));
    d.draw_rectangle_lines_ex(rectangle(rect), BORDER, color(edge));
}

fn label_button(
    d: &mut impl RaylibDraw,
    ui: &UiResources,
    scale: i32,
    rect: &ViewRect,
    text: &str,
    held: bool,
    palette: &Palette,
) {
    box_button(d, rect, held, palette);
    ui.draw_centered(d, text, rect, scale, palette.glyph);
}

fn dpad_arms(center: (f32, f32), size: f32) -> [(ViewRect, DpadSide); 4] {
    let thickness = size / 3.0;
    let half = thickness / 2.0;
    let reach = (size - thickness) / 2.0;
    let arm = |x: f32, y: f32, w: f32, h: f32| ViewRect {
        x: x.round() as i32,
        y: y.round() as i32,
        w: w.round() as i32,
        h: h.round() as i32,
    };
    [
        (
            arm(center.0 - size / 2.0, center.1 - half, reach, thickness),
            DpadSide::Left,
        ),
        (
            arm(center.0 + half, center.1 - half, reach, thickness),
            DpadSide::Right,
        ),
        (
            arm(center.0 - half, center.1 - size / 2.0, thickness, reach),
            DpadSide::Up,
        ),
        (
            arm(center.0 - half, center.1 + half, thickness, reach),
            DpadSide::Down,
        ),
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
    let r = rect.w.min(rect.h) as f32 * 0.22;
    let (tip, a, b) = match side {
        DpadSide::Left => ((-r, 0.0), (r, -r), (r, r)),
        DpadSide::Right => ((r, 0.0), (-r, r), (-r, -r)),
        DpadSide::Up => ((0.0, -r), (-r, r), (r, r)),
        DpadSide::Down => ((0.0, r), (r, -r), (-r, -r)),
    };
    [
        Vector2::new(cx + tip.0, cy + tip.1),
        Vector2::new(cx + a.0, cy + a.1),
        Vector2::new(cx + b.0, cy + b.1),
    ]
}

fn draw_dpad(d: &mut impl RaylibDraw, layout: &PadLayout, state: DpadState, palette: &Palette) {
    let center = layout.dpad.center;
    let size = layout.dpad.size;
    let thickness = (size / 3.0).round() as i32;
    let hub = ViewRect {
        x: (center.0 - size / 6.0).round() as i32,
        y: (center.1 - size / 6.0).round() as i32,
        w: thickness,
        h: thickness,
    };
    box_button(d, &hub, false, palette);
    for (rect, side) in dpad_arms(center, size) {
        box_button(d, &rect, side_held(state, side), palette);
        let [tip, a, b] = chevron(side, &rect);
        d.draw_triangle_lines(tip, a, b, color(palette.glyph));
    }
}

fn glyph_stroke(radius: f32) -> f32 {
    (radius * 0.12).max(BORDER)
}

fn draw_glyph(
    d: &mut impl RaylibDraw,
    control: PadControl,
    center: Vector2,
    radius: f32,
    tint: Rgba,
) {
    let reach = radius * 0.45;
    let stroke = glyph_stroke(radius);
    let tint = color(tint);
    match control {
        PadControl::Cross => {
            d.draw_line_ex(
                Vector2::new(center.x - reach, center.y - reach),
                Vector2::new(center.x + reach, center.y + reach),
                stroke,
                tint,
            );
            d.draw_line_ex(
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
            d.draw_line_ex(top, right, stroke, tint);
            d.draw_line_ex(right, left, stroke, tint);
            d.draw_line_ex(left, top, stroke, tint);
        }
        _ => {}
    }
}

fn draw_face(d: &mut impl RaylibDraw, layout: &PadLayout, held: &[PadControl], palette: &Palette) {
    for control in FACE_CONTROLS {
        let Some(center) = layout.face.button_center(control) else {
            continue;
        };
        let center = Vector2::new(center.0, center.1);
        let radius = layout.face.radius;
        let (body, edge) = if held.contains(&control) {
            (palette.pressed, palette.edge_pressed)
        } else {
            (palette.body, palette.edge)
        };
        d.draw_circle_v(center, radius, color(body));
        d.draw_ring(center, radius - BORDER, radius, 0.0, 360.0, 32, color(edge));
        draw_glyph(d, control, center, radius, palette.glyph);
    }
}

pub struct PadView<'a> {
    pub layout: &'a PadLayout,
    pub frame: &'a TouchFrame,
    pub blocked: Option<ViewRect>,
    pub opacity: PadOpacity,
    pub fuse_seconds: u8,
    pub scale: i32,
}

pub fn draw_pad(d: &mut impl RaylibDraw, ui: &UiResources, view: &PadView) {
    let palette = palette(view.opacity);
    let enabled = view.layout.enabled_parts(view.blocked.as_ref());
    for (part, rect) in enabled {
        match part {
            PadPart::Dpad => draw_dpad(d, view.layout, view.frame.dpad, &palette),
            PadPart::Face => draw_face(d, view.layout, &view.frame.held_controls, &palette),
            PadPart::Button(control) => {
                let held = view.frame.held_controls.contains(&control);
                if control == PadControl::Chat {
                    box_button(d, &rect, held, &palette);
                    let icon_scale = (rect.h / CHAT_ICON_SIZE).clamp(1, view.scale);
                    ui.draw_glyph(d, &rect, Icon::MessageCircle, palette.glyph, icon_scale);
                    continue;
                }
                let text = button_text(control, view.fuse_seconds);
                let fitted = if ui.text_width(&text, view.scale) < rect.w {
                    text
                } else {
                    short_text(control, view.fuse_seconds)
                };
                label_button(d, ui, view.scale, &rect, &fitted, held, &palette);
            }
        }
    }
}

fn button_text(control: PadControl, fuse_seconds: u8) -> String {
    match control {
        PadControl::L1 => "L1".to_string(),
        PadControl::R1 => "R1".to_string(),
        PadControl::L2 => "L2".to_string(),
        PadControl::Options => "Options".to_string(),
        PadControl::Fuse => format!("Mèche {fuse_seconds}"),
        _ => String::new(),
    }
}

fn short_text(control: PadControl, fuse_seconds: u8) -> String {
    match control {
        PadControl::Options => "II".to_string(),
        PadControl::Fuse => fuse_seconds.to_string(),
        other => button_text(other, fuse_seconds),
    }
}
