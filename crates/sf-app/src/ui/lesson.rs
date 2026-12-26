use super::*;
use crate::brush::{BrushSize, Tool};
use crate::layout::fitted_material_label;
use crate::lesson_layout::{LessonBar, SAMPLE};
use sf_sim::Material;

const NAME_PAD: i32 = 5;
const NAME_GAP: i32 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarAction {
    Select(Material),
    Erase,
    Blast,
    Size,
    Restart,
}

pub struct BarView {
    pub palette: &'static [Material],
    pub erase: bool,
    pub blast: bool,
    pub tool: Tool,
    pub size: BrushSize,
}

fn actions(view: &BarView) -> Vec<BarAction> {
    let mut actions: Vec<BarAction> = view
        .palette
        .iter()
        .map(|&element| BarAction::Select(element))
        .collect();
    actions.extend(view.erase.then_some(BarAction::Erase));
    actions.extend(view.blast.then_some(BarAction::Blast));
    actions.extend([BarAction::Size, BarAction::Restart]);
    actions
}

impl UiResources {
    pub fn draw_lesson_bar(
        &self,
        d: &mut impl RaylibDraw,
        bar: &LessonBar,
        view: &BarView,
        scale: i32,
    ) -> Option<BarAction> {
        self.draw_card(d, &bar.frame);
        let mut chosen = None;
        for (rect, action) in bar.buttons.iter().zip(actions(view)) {
            let clicked = match action {
                BarAction::Select(element) => {
                    let held = view.tool == Tool::Paint(element);
                    self.element_button(d, rect, element, held, bar.named, scale)
                }
                BarAction::Erase => {
                    self.icon_button(d, rect, Icon::Eraser, view.tool == Tool::Erase, scale)
                }
                BarAction::Blast => {
                    self.icon_button(d, rect, Icon::Bomb, view.tool == Tool::Explode, scale)
                }
                BarAction::Size => self.size_button(d, rect, view.size, scale),
                BarAction::Restart => self.icon_button(d, rect, Icon::Refresh, false, scale),
            };
            if clicked {
                chosen = Some(action);
            }
        }
        chosen
    }

    fn element_button(
        &self,
        d: &mut impl RaylibDraw,
        rect: &ViewRect,
        element: Material,
        held: bool,
        named: bool,
        scale: i32,
    ) -> bool {
        let emphasis = if held {
            Emphasis::Selected
        } else {
            Emphasis::Normal
        };
        let (clicked, body, tint) = self.pressed_box(d, bounds(rect), emphasis, true);
        let side = SAMPLE * scale;
        let left = if named {
            body.x + NAME_PAD * scale
        } else {
            body.x + (body.w - side) / 2
        };
        let sample = ViewRect {
            x: left,
            y: body.y + (body.h - side) / 2,
            w: side,
            h: side,
        };
        self.draw_sample(d, element, &sample, self.alpha.get());
        if named {
            let x = sample.x + side + NAME_GAP * scale;
            let room = body.x + body.w - x;
            let name = fitted_material_label(element, room, |text| self.text_width(text, scale));
            let y = body.y + (body.h - self.text_size(scale)) / 2;
            self.draw_text(d, name, (x, y), scale, tint);
        }
        clicked
    }

    fn size_button(
        &self,
        d: &mut impl RaylibDraw,
        rect: &ViewRect,
        size: BrushSize,
        scale: i32,
    ) -> bool {
        let (clicked, body, tint) = self.pressed_box(d, bounds(rect), Emphasis::Normal, true);
        let center = Vector2::new(
            body.x as f32 + body.w as f32 / 2.0,
            body.y as f32 + body.h as f32 / 2.0,
        );
        d.draw_circle_v(center, (size.dot() * scale) as f32 / 2.0, self.tint(tint));
        clicked
    }
}
