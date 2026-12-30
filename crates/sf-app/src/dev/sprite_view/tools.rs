use super::SpriteView;
use super::canvas::{draw_checker, pixel_color};
use super::layout::{SpriteLayout, bounds};
use crate::dev::sprite_editor::{Ink, SpriteEditor, Tool};
use crate::gfx::color;
use crate::input::FrameInput;
use crate::theme::theme;
use crate::ui::UiResources;
use raylib::prelude::*;
use sf_assets::look::Look;
use sf_assets::{Icon, PALETTE, Team};

fn swatch_ink(index: usize) -> Ink {
    match index {
        0 => Ink::Clear,
        1 => Ink::TeamLight,
        2 => Ink::TeamBase,
        3 => Ink::TeamDark,
        _ => Ink::Key(PALETTE[index - 4].0),
    }
}

fn swatch_label(ink: Ink) -> Option<&'static str> {
    match ink {
        Ink::TeamLight => Some("1"),
        Ink::TeamBase => Some("2"),
        Ink::TeamDark => Some("3"),
        Ink::Clear | Ink::Key(_) => None,
    }
}

fn name_of_look(look: Option<usize>) -> &'static str {
    look.map_or("Aucun", |index| Look::ALL[index].name())
}

fn cycled(current: Option<usize>, step: i32) -> Option<usize> {
    let slots = Look::ALL.len() as i32 + 1;
    let position = current.map_or(0, |index| index as i32 + 1);
    let next = (position + step).rem_euclid(slots);
    (next > 0).then(|| next as usize - 1)
}

impl SpriteView {
    pub(super) fn draw_tools(
        &mut self,
        d: &mut impl RaylibDraw,
        ui: &UiResources,
        editor: &mut SpriteEditor,
        input: &FrameInput,
        layout: &SpriteLayout,
        scale: i32,
    ) {
        let team = self.team();
        for (index, rect) in layout.swatches.iter().enumerate() {
            let ink = swatch_ink(index);
            match ink.pixel().and_then(|pixel| pixel_color(pixel, team)) {
                Some(rgba) => d.draw_rectangle(rect.x, rect.y, rect.w, rect.h, color(rgba)),
                None => draw_checker(d, rect, (rect.w / 3).max(1)),
            }
            if let Some(label) = swatch_label(ink) {
                let dark = PALETTE[0].1;
                ui.draw_centered(d, label, rect, scale, dark);
            }
            let chosen = editor.ink() == ink;
            let outline = if chosen { theme().accent } else { PALETTE[0].1 };
            let thickness = if chosen { 2.0 * scale as f32 } else { 1.0 };
            d.draw_rectangle_lines_ex(bounds(rect), thickness, color(outline));
            if input.left_pressed && rect.contains(input.mouse) {
                editor.set_ink(ink);
                editor.set_tool(Tool::Brush);
            }
        }
        let tools = [
            (Icon::Paintbrush, Tool::Brush),
            (Icon::Eraser, Tool::Eraser),
        ];
        for (rect, (icon, tool)) in layout.tools.iter().zip(tools) {
            if ui.icon_button(d, rect, icon, editor.tool() == tool, scale) {
                editor.set_tool(tool);
            }
        }
        let [previous, label, next] = layout.team;
        if ui.icon_button(d, &previous, Icon::ChevronLeft, false, scale) {
            self.team = (self.team + Team::ALL.len() - 1) % Team::ALL.len();
        }
        ui.draw_centered(d, self.team().name(), &label, scale, theme().text);
        if ui.icon_button(d, &next, Icon::ChevronRight, false, scale) {
            self.team = (self.team + 1) % Team::ALL.len();
        }
        let [previous, label, next] = layout.look;
        if ui.icon_button(d, &previous, Icon::ChevronLeft, false, scale) {
            self.look = cycled(self.look, -1);
        }
        let name = Self::clipped(ui, name_of_look(self.look), label.w, scale);
        ui.draw_centered(d, &name, &label, scale, theme().text);
        if ui.icon_button(d, &next, Icon::ChevronRight, false, scale) {
            self.look = cycled(self.look, 1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn looks_cycle_through_none_and_every_look() {
        let mut current = None;
        let mut seen = 0;
        loop {
            current = cycled(current, 1);
            seen += 1;
            if current.is_none() {
                break;
            }
        }
        assert_eq!(seen, Look::ALL.len() + 1);
        assert_eq!(cycled(None, -1), Some(Look::ALL.len() - 1));
    }
}
