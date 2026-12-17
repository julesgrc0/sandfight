use crate::battle_view::{BattleView, BubbleFace};
use crate::chat_table::ChatPool;
use crate::dev::chat_editor::ChatEditor;
use crate::dev::sprite_view::{FrameContext, bounds, split_row};
use crate::gfx::color;
use crate::input::FrameInput;
use crate::layout::Rect;
use crate::reactions::Emote;
use crate::settings_screen::scrolled;
use crate::theme::theme;
use crate::ui::UiResources;
use crate::widget_style::Emphasis;
use raylib::prelude::*;
use sf_assets::Icon;

const PREVIEW_ROWS: i32 = 4;
const PREVIEW_ZOOM: i32 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChatEvent {
    Save,
    Back,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
enum Focus {
    #[default]
    Quick,
    Line,
}

pub struct ChatLayout {
    pub back: Rect,
    pub title: Rect,
    pub quick_list: Rect,
    pub quick_rows: usize,
    pub row: i32,
    pub pool_previous: Rect,
    pub pool_label: Rect,
    pub pool_next: Rect,
    pub line_list: Rect,
    pub line_rows: usize,
    pub preview: Rect,
    pub text_box: Rect,
    pub actions: [Rect; 5],
    pub tuning: [Rect; 5],
    pub status: Rect,
}

impl ChatLayout {
    pub fn rects(&self) -> Vec<Rect> {
        let mut rects = vec![
            self.back,
            self.title,
            self.quick_list,
            self.pool_previous,
            self.pool_label,
            self.pool_next,
            self.line_list,
            self.preview,
            self.text_box,
            self.status,
        ];
        rects.extend(self.actions);
        rects.extend(self.tuning);
        rects
    }
}

pub fn chat_layout(screen: (i32, i32), scale: i32, text: i32) -> ChatLayout {
    let margin = 4 * scale;
    let gap = 2 * scale;
    let row = text + 8 * scale;
    let width = screen.0 - 2 * margin;
    let line = |index: i32| Rect {
        x: margin,
        y: screen.1 - margin - (index + 1) * row - index * gap,
        w: width,
        h: row,
    };
    let status = line(0);
    let tuning_row = line(1);
    let actions_row = line(2);
    let text_box = line(3);
    let top = margin + row + gap;
    let bottom = text_box.y - gap;
    let column = (width - gap) / 2;
    let left = Rect {
        x: margin,
        y: top,
        w: column,
        h: bottom - top,
    };
    let right_x = margin + column + gap;
    let right = Rect {
        x: right_x,
        y: top,
        w: screen.0 - margin - right_x,
        h: bottom - top,
    };
    let pool_bar = Rect {
        x: right.x,
        y: top,
        w: right.w,
        h: row,
    };
    let previous = Rect {
        x: pool_bar.x,
        y: pool_bar.y,
        w: row,
        h: row,
    };
    let next = Rect {
        x: pool_bar.x + pool_bar.w - row,
        y: pool_bar.y,
        w: row,
        h: row,
    };
    let label = Rect {
        x: previous.x + row + gap,
        y: pool_bar.y,
        w: pool_bar.w - 2 * row - 2 * gap,
        h: row,
    };
    let preview_h = PREVIEW_ROWS * row;
    let preview = Rect {
        x: right.x,
        y: bottom - preview_h,
        w: right.w,
        h: preview_h,
    };
    let line_top = pool_bar.y + row + gap;
    let line_list = Rect {
        x: right.x,
        y: line_top,
        w: right.w,
        h: (preview.y - gap - line_top).max(row),
    };
    let rows_in = |list: &Rect| ((list.h - gap) / row).max(1) as usize;
    let actions: [Rect; 5] = split_row(actions_row, 5, gap)
        .try_into()
        .unwrap_or_default();
    let tuning: [Rect; 5] = split_row(tuning_row, 5, gap).try_into().unwrap_or_default();
    ChatLayout {
        back: Rect {
            x: margin,
            y: margin,
            w: row,
            h: row,
        },
        title: Rect {
            x: margin + row + gap,
            y: margin,
            w: width - row - gap,
            h: row,
        },
        quick_list: left,
        quick_rows: rows_in(&left),
        row,
        pool_previous: previous,
        pool_label: label,
        pool_next: next,
        line_list,
        line_rows: rows_in(&line_list),
        preview,
        text_box,
        actions,
        tuning,
        status,
    }
}

fn clipped(ui: &UiResources, text: &str, width: i32, scale: i32) -> String {
    let mut shown = text.to_string();
    while ui.text_width(&shown, scale) > width && shown.pop().is_some() {}
    shown
}

#[derive(Default)]
pub struct ChatView {
    focus: Focus,
    quick: usize,
    pool: usize,
    line: usize,
    first_quick: usize,
    first_line: usize,
    buffer: String,
    editing: bool,
    loaded: Option<(Focus, usize, usize)>,
    notice: String,
    events: Vec<ChatEvent>,
}

impl ChatView {
    fn key(&self) -> (Focus, usize, usize) {
        match self.focus {
            Focus::Quick => (Focus::Quick, 0, self.quick),
            Focus::Line => (Focus::Line, self.pool, self.line),
        }
    }

    fn current_text(&self, editor: &ChatEditor) -> String {
        match self.focus {
            Focus::Quick => editor
                .quick(self.quick)
                .map(|entry| entry.text.clone())
                .unwrap_or_default(),
            Focus::Line => editor
                .line(self.pool, self.line)
                .map(|line| line.text.clone())
                .unwrap_or_default(),
        }
    }

    fn sync_buffer(&mut self, editor: &ChatEditor) {
        if self.loaded != Some(self.key()) {
            self.buffer = self.current_text(editor);
            self.loaded = Some(self.key());
            self.notice.clear();
        }
    }

    fn apply_buffer(&mut self, editor: &mut ChatEditor) {
        if self.buffer == self.current_text(editor) {
            return;
        }
        let result = match self.focus {
            Focus::Quick => editor.rename_quick(self.quick, &self.buffer),
            Focus::Line => editor.edit_line(self.pool, self.line, &self.buffer),
        };
        self.notice = match result {
            Ok(()) => String::new(),
            Err(error) => error.message().to_string(),
        };
    }

    fn report(&mut self, result: Result<(), crate::dev::chat_editor::EditorError>) {
        self.notice = match result {
            Ok(()) => String::new(),
            Err(error) => error.message().to_string(),
        };
    }

    fn clamp(&mut self, editor: &ChatEditor) {
        self.quick = self.quick.min(editor.quick_len().saturating_sub(1));
        self.pool = self.pool.min(editor.pool_count().saturating_sub(1));
        self.line = self.line.min(editor.pool_len(self.pool).saturating_sub(1));
    }

    pub fn frame(
        &mut self,
        d: &mut impl RaylibDraw,
        ui: &mut UiResources,
        battle: &BattleView,
        editor: &mut ChatEditor,
        context: &FrameContext,
    ) -> Vec<ChatEvent> {
        let idle = FrameInput::default();
        let input = if context.locked { &idle } else { context.input };
        let scale = context.scale;
        ui.update_text_size(d, scale);
        let text = ui.text_size(scale);
        let layout = chat_layout(context.screen, scale, text);
        d.clear_background(color(theme().background));
        if context.locked {
            d.gui_lock();
        }
        self.clamp(editor);
        self.sync_buffer(editor);
        self.draw_quick_list(d, ui, editor, input, &layout, scale);
        self.draw_pools(d, ui, editor, input, &layout, scale);
        self.draw_editing(d, editor, &layout);
        self.draw_actions(d, ui, editor, &layout, scale);
        self.draw_preview(d, ui, battle, editor, &layout, scale);
        if ui.icon_button(d, &layout.back, Icon::ArrowLeft, false, scale) {
            self.events.push(ChatEvent::Back);
        }
        let mark = if editor.is_dirty() { "  *" } else { "" };
        let title = format!("Chat et réactions{mark}");
        let title = clipped(ui, &title, layout.title.w, scale);
        Self::draw_line(d, ui, &title, &layout.title, scale);
        let status = if self.notice.is_empty() {
            context.status
        } else {
            self.notice.as_str()
        };
        let status = clipped(ui, status, layout.status.w, scale);
        Self::draw_line(d, ui, &status, &layout.status, scale);
        d.gui_unlock();
        std::mem::take(&mut self.events)
    }

    fn draw_line(d: &mut impl RaylibDraw, ui: &UiResources, text: &str, rect: &Rect, scale: i32) {
        ui.draw_text(
            d,
            text,
            (rect.x, rect.y + (rect.h - ui.text_size(scale)) / 2),
            scale,
            theme().text_dim,
        );
    }

    fn draw_quick_list(
        &mut self,
        d: &mut impl RaylibDraw,
        ui: &UiResources,
        editor: &ChatEditor,
        input: &FrameInput,
        layout: &ChatLayout,
        scale: i32,
    ) {
        let total = editor.quick_len();
        let visible = layout.quick_rows;
        let over = layout.quick_list.contains(input.mouse);
        self.first_quick = if over {
            scrolled(self.first_quick, input.wheel, total, visible)
        } else {
            self.first_quick.min(total.saturating_sub(visible))
        };
        ui.draw_card(d, &layout.quick_list);
        for slot in 0..visible {
            let index = self.first_quick + slot;
            let Some(entry) = editor.quick(index) else {
                break;
            };
            let button = Rect {
                x: layout.quick_list.x + 2 * scale,
                y: layout.quick_list.y + 2 * scale + slot as i32 * layout.row,
                w: layout.quick_list.w - 4 * scale,
                h: layout.row,
            };
            let label = format!("{} {}  [{}]", index + 1, entry.text, entry.emote);
            let shown = clipped(ui, &label, button.w - 6 * scale, scale);
            let selected = self.focus == Focus::Quick && index == self.quick;
            let emphasis = if selected {
                Emphasis::Selected
            } else {
                Emphasis::Normal
            };
            if ui.press(d, bounds(&button), (&shown, None), emphasis, true) {
                self.focus = Focus::Quick;
                self.quick = index;
                self.editing = false;
            }
        }
    }

    fn draw_pools(
        &mut self,
        d: &mut impl RaylibDraw,
        ui: &UiResources,
        editor: &ChatEditor,
        input: &FrameInput,
        layout: &ChatLayout,
        scale: i32,
    ) {
        let count = editor.pool_count().max(1);
        if ui.icon_button(d, &layout.pool_previous, Icon::ChevronLeft, false, scale) {
            self.pool = (self.pool + count - 1) % count;
            self.line = 0;
            self.first_line = 0;
            self.focus = Focus::Line;
        }
        if ui.icon_button(d, &layout.pool_next, Icon::ChevronRight, false, scale) {
            self.pool = (self.pool + 1) % count;
            self.line = 0;
            self.first_line = 0;
            self.focus = Focus::Line;
        }
        let name = editor.pool_name(self.pool);
        let label = ChatPool::ALL
            .iter()
            .find(|pool| pool.name() == name)
            .map_or(name, |pool| pool.label());
        ui.draw_centered(d, label, &layout.pool_label, scale, theme().text);
        let total = editor.pool_len(self.pool);
        let visible = layout.line_rows;
        let over = layout.line_list.contains(input.mouse);
        self.first_line = if over {
            scrolled(self.first_line, input.wheel, total, visible)
        } else {
            self.first_line.min(total.saturating_sub(visible))
        };
        ui.draw_card(d, &layout.line_list);
        for slot in 0..visible {
            let index = self.first_line + slot;
            let Some(line) = editor.line(self.pool, index) else {
                break;
            };
            let button = Rect {
                x: layout.line_list.x + 2 * scale,
                y: layout.line_list.y + 2 * scale + slot as i32 * layout.row,
                w: layout.line_list.w - 4 * scale,
                h: layout.row,
            };
            let label = format!("{}  p{} d{}", line.text, line.weight, line.cooldown);
            let shown = clipped(ui, &label, button.w - 6 * scale, scale);
            let selected = self.focus == Focus::Line && index == self.line;
            let emphasis = if selected {
                Emphasis::Selected
            } else {
                Emphasis::Normal
            };
            if ui.press(d, bounds(&button), (&shown, None), emphasis, true) {
                self.focus = Focus::Line;
                self.line = index;
                self.editing = false;
            }
        }
    }

    fn draw_editing(
        &mut self,
        d: &mut impl RaylibDraw,
        editor: &mut ChatEditor,
        layout: &ChatLayout,
    ) {
        if d.gui_text_box(bounds(&layout.text_box), &mut self.buffer, self.editing) {
            self.editing = !self.editing;
        }
        self.apply_buffer(editor);
    }

    fn draw_actions(
        &mut self,
        d: &mut impl RaylibDraw,
        ui: &UiResources,
        editor: &mut ChatEditor,
        layout: &ChatLayout,
        scale: i32,
    ) {
        let quick = self.focus == Focus::Quick;
        let normal = Emphasis::Normal;
        let actions = [
            ("Ajouter", true),
            ("Supprimer", true),
            ("Monter", quick),
            ("Descendre", quick),
            ("Émoticône", quick),
        ];
        for (index, (label, enabled)) in actions.into_iter().enumerate() {
            let shown = clipped(ui, label, layout.actions[index].w - 4 * scale, scale);
            if ui.press(
                d,
                bounds(&layout.actions[index]),
                (&shown, None),
                normal,
                enabled,
            ) {
                self.run_action(editor, index);
            }
        }
        let line = !quick;
        let tuning = [
            ("Poids -", line),
            ("Poids +", line),
            ("Délai -", line),
            ("Délai +", line),
            ("Enregistrer", true),
        ];
        for (index, (label, enabled)) in tuning.into_iter().enumerate() {
            let emphasis = if index == 4 {
                Emphasis::Primary
            } else {
                normal
            };
            let shown = clipped(ui, label, layout.tuning[index].w - 4 * scale, scale);
            if ui.press(
                d,
                bounds(&layout.tuning[index]),
                (&shown, None),
                emphasis,
                enabled,
            ) {
                self.run_tuning(editor, index);
            }
        }
    }

    fn run_action(&mut self, editor: &mut ChatEditor, index: usize) {
        self.editing = false;
        let result = match (index, self.focus) {
            (0, Focus::Quick) => editor.add_quick().map(|added| self.quick = added),
            (0, Focus::Line) => editor.add_line(self.pool).map(|added| self.line = added),
            (1, Focus::Quick) => editor.delete_quick(self.quick),
            (1, Focus::Line) => editor.delete_line(self.pool, self.line),
            (2, Focus::Quick) => editor.move_quick(self.quick, -1).map(|to| self.quick = to),
            (3, Focus::Quick) => editor.move_quick(self.quick, 1).map(|to| self.quick = to),
            (4, Focus::Quick) => editor.cycle_emote(self.quick, 1),
            _ => Ok(()),
        };
        self.report(result);
        self.loaded = None;
    }

    fn run_tuning(&mut self, editor: &mut ChatEditor, index: usize) {
        let result = match index {
            0 => editor.adjust_weight(self.pool, self.line, -1),
            1 => editor.adjust_weight(self.pool, self.line, 1),
            2 => editor.adjust_cooldown(self.pool, self.line, -1),
            3 => editor.adjust_cooldown(self.pool, self.line, 1),
            _ => {
                self.events.push(ChatEvent::Save);
                Ok(())
            }
        };
        self.report(result);
    }

    fn draw_preview(
        &self,
        d: &mut impl RaylibDraw,
        ui: &UiResources,
        battle: &BattleView,
        editor: &ChatEditor,
        layout: &ChatLayout,
        scale: i32,
    ) {
        ui.draw_card(d, &layout.preview);
        let (emote, text) = match self.focus {
            Focus::Quick => editor.quick(self.quick).map(|entry| {
                (
                    Emote::from_name(&entry.emote).unwrap_or(Emote::Heart),
                    entry.text.clone(),
                )
            }),
            Focus::Line => editor.line(self.pool, self.line).map(|line| {
                let name = editor.pool_name(self.pool);
                let emote = ChatPool::ALL
                    .iter()
                    .find(|pool| pool.name() == name)
                    .map_or(Emote::Alert, |pool| pool.emote());
                (emote, line.text.clone())
            }),
        }
        .unzip();
        let (Some(emote), Some(text)) = (emote, text) else {
            return;
        };
        let zoom = (PREVIEW_ZOOM * scale) as f32;
        let size = (9.0 * zoom) as i32;
        let origin = (
            layout.preview.x + (layout.preview.w - size) / 2,
            layout.preview.y + layout.preview.h - size - scale * 2,
        );
        battle.draw_bubble(
            d,
            ui,
            &BubbleFace {
                emote,
                line: Some(&text),
                alpha: 1.0,
            },
            origin,
            (zoom, scale),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREENS: [((i32, i32), i32); 3] = [((800, 600), 1), ((1280, 720), 2), ((640, 360), 1)];
    const FONT_HEIGHT: i32 = 11;

    #[test]
    fn chat_editor_layout_fits_without_overlap() {
        for (screen, scale) in SCREENS {
            let layout = chat_layout(screen, scale, FONT_HEIGHT * scale);
            let rects = layout.rects();
            for (index, rect) in rects.iter().enumerate() {
                assert!(
                    rect.w > 0
                        && rect.h > 0
                        && rect.x >= 0
                        && rect.y >= 0
                        && rect.x + rect.w <= screen.0
                        && rect.y + rect.h <= screen.1,
                    "{screen:?} {index} {rect:?}"
                );
                for other in &rects[index + 1..] {
                    assert!(!rect.intersects(other), "{screen:?} {rect:?} {other:?}");
                }
            }
            assert!(layout.quick_rows >= 1 && layout.line_rows >= 1);
        }
    }
}
