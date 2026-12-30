use super::SpriteView;
use super::canvas::Canvas;
use crate::dev::sprite_editor::{Ink, SpriteEditor, Tool, line_pixels};
use crate::input::{FrameInput, Key};
use sf_core::IRect;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Gesture {
    target: ((usize, usize), usize),
    tool: Tool,
    pub(super) from: (i32, i32),
    pub(super) to: (i32, i32),
    moving: bool,
}

pub(super) fn shift_held(input: &FrameInput) -> bool {
    input.down.contains(&Key::LeftShift) || input.down.contains(&Key::RightShift)
}

fn spanned(from: (i32, i32), to: (i32, i32)) -> IRect {
    IRect::new(
        from.0.min(to.0),
        from.1.min(to.1),
        from.0.max(to.0),
        from.1.max(to.1),
    )
}

impl SpriteView {
    pub(super) fn shape_in_progress(&self, tool: Tool) -> Option<((i32, i32), (i32, i32))> {
        self.gesture
            .filter(|gesture| {
                gesture.tool == tool && matches!(tool, Tool::Line | Tool::Rectangle | Tool::Ellipse)
            })
            .map(|gesture| (gesture.from, gesture.to))
    }

    fn drop_stale_gesture(&mut self, editor: &mut SpriteEditor) {
        let target = (editor.selected(), editor.frame());
        if self
            .gesture
            .is_some_and(|gesture| gesture.target != target || gesture.tool != editor.tool())
        {
            editor.end_stroke();
            self.gesture = None;
            self.last_pixel = None;
        }
    }

    fn press_on_canvas(&mut self, editor: &mut SpriteEditor, canvas: &Canvas, input: &FrameInput) {
        let cell = canvas.cell_at(input.mouse);
        let free = canvas.cell_around(input.mouse);
        let mut gesture = Gesture {
            target: (editor.selected(), editor.frame()),
            tool: editor.tool(),
            from: free,
            to: free,
            moving: false,
        };
        match editor.tool() {
            Tool::Brush | Tool::Eraser => {
                editor.begin_stroke();
                self.last_pixel = None;
            }
            Tool::Line | Tool::Rectangle | Tool::Ellipse => {}
            Tool::Select => {
                gesture.moving = editor
                    .selection()
                    .is_some_and(|area| area.contains(free.0, free.1));
                if gesture.moving {
                    editor.begin_stroke();
                } else {
                    editor.deselect();
                }
            }
            Tool::Fill => {
                if let Some((x, y)) = cell {
                    match editor.pixel_at(x, y).and_then(Ink::of_pixel) {
                        Some(under) if shift_held(input) => {
                            editor.replace_ink(under, editor.ink());
                        }
                        _ => {
                            editor.fill(x, y);
                        }
                    }
                }
                return;
            }
            Tool::Picker => {
                if let Some((x, y)) = cell {
                    editor.pick(x, y);
                }
                return;
            }
        }
        self.gesture = Some(gesture);
    }

    pub(super) fn interact(
        &mut self,
        editor: &mut SpriteEditor,
        canvas: &Canvas,
        input: &FrameInput,
    ) {
        self.drop_stale_gesture(editor);
        let hovered = canvas.cell_at(input.mouse);
        self.hovered = hovered;
        if input.left_pressed && canvas.covers(input.mouse) && self.grab.is_none() {
            self.press_on_canvas(editor, canvas, input);
        }
        if let Some(mut gesture) = self.gesture {
            if input.left_down {
                gesture.to = canvas.cell_around(input.mouse);
                match gesture.tool {
                    Tool::Brush | Tool::Eraser => self.drag_brush(editor, hovered),
                    Tool::Select if gesture.moving => editor.drag_selection(
                        gesture.to.0 - gesture.from.0,
                        gesture.to.1 - gesture.from.1,
                    ),
                    Tool::Select if gesture.to != gesture.from || editor.selection().is_some() => {
                        editor.select(spanned(gesture.from, gesture.to));
                    }
                    _ => {}
                }
                self.gesture = Some(gesture);
            } else {
                if matches!(gesture.tool, Tool::Line | Tool::Rectangle | Tool::Ellipse) {
                    editor.draw_shape(gesture.from, gesture.to, shift_held(input));
                }
                editor.end_stroke();
                self.gesture = None;
                self.last_pixel = None;
            }
        }
        if input.right_pressed
            && let Some((x, y)) = hovered
        {
            editor.pick(x, y);
        }
    }

    fn drag_brush(&mut self, editor: &mut SpriteEditor, hovered: Option<(i32, i32)>) {
        if let Some(cell) = hovered {
            let from = self.last_pixel.unwrap_or(cell);
            for (x, y) in line_pixels(from, cell) {
                editor.paint(x, y);
            }
        }
        self.last_pixel = hovered;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::Rect;
    use sf_assets::{Pixel, SpriteFile, parse_sprites};

    const AREA: Rect = Rect {
        x: 0,
        y: 0,
        w: 80,
        h: 80,
    };

    fn editor(tool: Tool) -> SpriteEditor {
        let sprites = parse_sprites(
            "sprite dot 8 8 2\n1.......\n........\n........\n........\n........\n........\n........\n........\n........\n........\n........\n........\n........\n........\n........\n........\n",
        )
        .unwrap();
        let mut editor = SpriteEditor::new(vec![SpriteFile {
            path: "data/sprites/test.sfs",
            sprites,
        }]);
        editor.set_ink(Ink::Key('w'));
        editor.set_tool(tool);
        editor
    }

    fn at(cell: (i32, i32), pressed: bool, down: bool) -> FrameInput {
        FrameInput {
            mouse: (cell.0 as f32 * 10.0 + 5.0, cell.1 as f32 * 10.0 + 5.0),
            left_pressed: pressed,
            left_down: down,
            ..FrameInput::default()
        }
    }

    fn drag(view: &mut SpriteView, editor: &mut SpriteEditor, from: (i32, i32), to: (i32, i32)) {
        let canvas = Canvas::fit(AREA, (8, 8));
        view.interact(editor, &canvas, &at(from, true, true));
        view.interact(editor, &canvas, &at(to, false, true));
        view.interact(editor, &canvas, &at(to, false, false));
    }

    fn painted(editor: &SpriteEditor) -> usize {
        editor.sprite().frames[editor.frame()]
            .iter()
            .filter(|pixel| **pixel != Pixel::Clear)
            .count()
    }

    #[test]
    fn a_shape_is_drawn_on_release_only() {
        let (mut view, mut editor) = (SpriteView::default(), editor(Tool::Line));
        let canvas = Canvas::fit(AREA, (8, 8));
        view.interact(&mut editor, &canvas, &at((0, 3), true, true));
        view.interact(&mut editor, &canvas, &at((5, 3), false, true));
        assert_eq!(painted(&editor), 1);
        assert_eq!(view.shape_in_progress(Tool::Line), Some(((0, 3), (5, 3))));
        view.interact(&mut editor, &canvas, &at((5, 3), false, false));
        assert_eq!(painted(&editor), 7);
        assert_eq!(editor.history_len(), 1);
    }

    #[test]
    fn a_gesture_never_writes_into_another_frame() {
        for tool in [Tool::Brush, Tool::Rectangle, Tool::Select] {
            let (mut view, mut editor) = (SpriteView::default(), editor(tool));
            let canvas = Canvas::fit(AREA, (8, 8));
            view.interact(&mut editor, &canvas, &at((2, 2), true, true));
            editor.set_frame(1);
            view.interact(&mut editor, &canvas, &at((6, 6), false, true));
            view.interact(&mut editor, &canvas, &at((6, 6), false, false));
            assert_eq!(painted(&editor), 0, "{tool:?}");
        }
    }

    #[test]
    fn dragging_selects_then_moves_the_selection_in_one_step() {
        let (mut view, mut editor) = (SpriteView::default(), editor(Tool::Select));
        drag(&mut view, &mut editor, (0, 0), (1, 1));
        assert_eq!(editor.selection(), Some(IRect::new(0, 0, 1, 1)));
        drag(&mut view, &mut editor, (1, 1), (4, 3));
        assert_eq!(editor.selection(), Some(IRect::new(3, 2, 4, 3)));
        assert_eq!(editor.pixel_at(3, 2), Some(Pixel::TeamLight));
        assert_eq!(editor.pixel_at(0, 0), Some(Pixel::Clear));
        assert_eq!(editor.history_len(), 1);
        drag(&mut view, &mut editor, (7, 7), (7, 7));
        assert_eq!(editor.selection(), None);
    }

    #[test]
    fn a_selection_can_shrink_back_to_its_first_pixel() {
        let (mut view, mut editor) = (SpriteView::default(), editor(Tool::Select));
        let canvas = Canvas::fit(AREA, (8, 8));
        view.interact(&mut editor, &canvas, &at((2, 2), true, true));
        view.interact(&mut editor, &canvas, &at((5, 5), false, true));
        view.interact(&mut editor, &canvas, &at((2, 2), false, true));
        view.interact(&mut editor, &canvas, &at((2, 2), false, false));
        assert_eq!(editor.selection(), Some(IRect::new(2, 2, 2, 2)));
    }
}
