use super::SpriteView;
use super::canvas::{draw_checker, draw_pixels};
use super::layout::{SpriteLayout, bounds, fitted};
use crate::dev::sprite_editor::SpriteEditor;
use crate::gfx::color;
use crate::input::FrameInput;
use crate::theme::theme;
use crate::ui::UiResources;
use crate::widget_style::Emphasis;
use raylib::prelude::*;
use sf_assets::Icon;

impl SpriteView {
    pub(super) fn draw_frames(
        &mut self,
        d: &mut (impl RaylibDraw + RaylibScissorModeExt),
        ui: &UiResources,
        editor: &mut SpriteEditor,
        input: &FrameInput,
        layout: &SpriteLayout,
    ) {
        let count = editor.frame_count();
        for index in 0..count {
            let rect = layout.thumb(index);
            let sprite = editor.sprite();
            let size = (sprite.width as i32, sprite.height as i32);
            let (shown, zoom) = fitted(rect, size, rect.w);
            {
                let mut clip = d.begin_scissor_mode(rect.x, rect.y, rect.w, rect.h);
                draw_checker(&mut clip, &rect, (rect.w / 4).max(1));
                draw_pixels(
                    &mut clip,
                    &sprite.frames[index],
                    sprite.width,
                    self.team(),
                    (shown.x, shown.y),
                    zoom,
                );
            }
            let current = index == editor.frame();
            let shade = if current {
                theme().accent
            } else {
                theme().button
            };
            d.draw_rectangle_lines_ex(bounds(&rect), 2.0, color(shade));
            if input.left_pressed && rect.contains(input.mouse) {
                editor.set_frame(index);
            }
        }
        let buttons = [
            (Icon::Plus, editor.can_add_frame()),
            (Icon::Copy, editor.can_add_frame()),
            (Icon::Trash, editor.can_delete_frame()),
            (Icon::ChevronLeft, editor.frame() > 0),
            (Icon::ChevronRight, editor.frame() + 1 < count),
        ];
        for (index, (icon, enabled)) in buttons.into_iter().enumerate() {
            let rect = bounds(&layout.frame_buttons[index]);
            if !ui.press(d, rect, ("", Some(icon)), Emphasis::Normal, enabled) {
                continue;
            }
            match index {
                0 => {
                    editor.add_frame();
                }
                1 => {
                    editor.duplicate_frame();
                }
                2 => {
                    editor.delete_frame();
                }
                3 => {
                    editor.move_frame(-1);
                }
                _ => {
                    editor.move_frame(1);
                }
            }
        }
    }
}
