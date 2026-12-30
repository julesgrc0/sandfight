use super::SpriteView;
use super::layout::{OPTION_COUNT, SpriteLayout, TOOL_COUNT, bounds};
use crate::dev::sprite_editor::{Axis, Brush, MAX_BRUSH, SpriteEditor, Symmetry, Tool};
use crate::gfx::color;
use crate::input::{FrameInput, Key};
use crate::layout::Rect;
use crate::theme::theme;
use crate::ui::UiResources;
use crate::widget_style::Emphasis;
use raylib::prelude::*;
use sf_assets::Icon;

pub(super) const TOOLS: [(Tool, Key, Icon, &str); TOOL_COUNT] = [
    (Tool::Brush, Key::B, Icon::Paintbrush, "Pinceau (B)"),
    (Tool::Eraser, Key::E, Icon::Eraser, "Gomme (E)"),
    (
        Tool::Fill,
        Key::G,
        Icon::PaintBucket,
        "Remplissage (G, Maj : toute la couleur)",
    ),
    (
        Tool::Line,
        Key::L,
        Icon::Slash,
        "Ligne (L, Maj : 45 degrés)",
    ),
    (
        Tool::Rectangle,
        Key::R,
        Icon::Square,
        "Rectangle (R, Maj : carré)",
    ),
    (
        Tool::Ellipse,
        Key::O,
        Icon::Circle,
        "Ellipse (O, Maj : cercle)",
    ),
    (Tool::Select, Key::S, Icon::SquareDashed, "Sélection (S)"),
    (Tool::Picker, Key::I, Icon::Pipette, "Pipette (I)"),
];

const HINTS: [&str; OPTION_COUNT] = [
    "Taille du pinceau",
    "Symétrie",
    "Formes : contour ou plein",
    "Toutes les images",
    "Grille et repère central (H)",
    "Retourner de gauche à droite",
    "Retourner de haut en bas",
    "Copier (Ctrl+C)",
    "Couper (Ctrl+X)",
    "Coller (Ctrl+V)",
];

fn symmetry_label(symmetry: Symmetry) -> &'static str {
    match symmetry {
        Symmetry::None => "Sym 0",
        Symmetry::Vertical => "Sym V",
        Symmetry::Horizontal => "Sym H",
        Symmetry::Both => "Sym +",
    }
}

fn emphasis(active: bool) -> Emphasis {
    if active {
        Emphasis::Selected
    } else {
        Emphasis::Normal
    }
}

impl SpriteView {
    pub(super) fn paste_target(&self, editor: &SpriteEditor) -> Option<(i32, i32)> {
        self.hovered.or_else(|| editor.clipboard_origin())
    }

    fn apply_option(&mut self, editor: &mut SpriteEditor, option: usize) {
        let brush = editor.brush();
        match option {
            0 => editor.set_brush(Brush {
                size: brush.size % MAX_BRUSH + 1,
                ..brush
            }),
            1 => editor.set_brush(Brush {
                symmetry: brush.symmetry.next(),
                ..brush
            }),
            2 => editor.set_brush(Brush {
                outline_only: !brush.outline_only,
                ..brush
            }),
            3 => editor.set_all_frames(!editor.all_frames()),
            4 => self.grid = !self.grid,
            5 => {
                editor.flip(Axis::Horizontal);
            }
            6 => {
                editor.flip(Axis::Vertical);
            }
            7 => {
                editor.copy();
            }
            8 => {
                editor.cut();
            }
            _ => {
                if let Some(at) = self.paste_target(editor) {
                    editor.paste(at);
                }
            }
        }
    }

    pub(super) fn draw_toolbar(
        &mut self,
        d: &mut impl RaylibDraw,
        ui: &UiResources,
        editor: &mut SpriteEditor,
        input: &FrameInput,
        layout: &SpriteLayout,
    ) -> Option<(Rect, &'static str)> {
        let mut hint = None;
        for (rect, (tool, _, icon, name)) in layout.tools.iter().zip(TOOLS) {
            let active = emphasis(editor.tool() == tool);
            if ui.press(d, bounds(rect), ("", Some(icon)), active, true) {
                editor.set_tool(tool);
            }
            if rect.contains(input.mouse) {
                hint = Some((*rect, name));
            }
        }
        let brush = editor.brush();
        let size = format!("{} px", brush.size);
        let selected = editor.selection().is_some();
        let faces: [(&str, Option<Icon>, bool, bool); OPTION_COUNT] = [
            (&size, None, false, true),
            (
                symmetry_label(brush.symmetry),
                None,
                brush.symmetry != Symmetry::None,
                true,
            ),
            (
                if brush.outline_only {
                    "Contour"
                } else {
                    "Plein"
                },
                None,
                false,
                true,
            ),
            ("", Some(Icon::Layers), editor.all_frames(), true),
            ("", Some(Icon::Grid), self.grid, true),
            ("", Some(Icon::FlipHorizontal), false, true),
            ("", Some(Icon::FlipVertical), false, true),
            ("", Some(Icon::Copy), false, selected),
            ("", Some(Icon::Scissors), false, selected),
            (
                "",
                Some(Icon::ClipboardPaste),
                false,
                editor.clipboard_origin().is_some(),
            ),
        ];
        for (index, (rect, (label, icon, active, enabled))) in
            layout.options.iter().zip(faces).enumerate()
        {
            if ui.press(d, bounds(rect), (label, icon), emphasis(active), enabled) {
                self.apply_option(editor, index);
            }
            if rect.contains(input.mouse) {
                hint = Some((*rect, HINTS[index]));
            }
        }
        hint
    }

    pub(super) fn draw_hint(
        d: &mut impl RaylibDraw,
        ui: &UiResources,
        hint: (Rect, &str),
        screen: (i32, i32),
        scale: i32,
    ) {
        let (anchor, text) = hint;
        let padding = 3 * scale;
        let width = ui.text_width(text, scale) + 2 * padding;
        let height = ui.text_size(scale) + 2 * padding;
        let below = anchor.y + anchor.h + scale;
        let card = Rect {
            x: anchor.x.min(screen.0 - width).max(0),
            y: if anchor.y > screen.1 / 2 {
                anchor.y - height - scale
            } else {
                below
            },
            w: width,
            h: height,
        };
        d.draw_rectangle_rec(bounds(&card), color(theme().panel));
        d.draw_rectangle_lines_ex(bounds(&card), scale as f32, color(theme().accent));
        ui.draw_text(
            d,
            text,
            (card.x + padding, card.y + padding),
            scale,
            theme().text,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tool_has_its_own_shortcut_and_name() {
        let letters: Vec<&str> = TOOLS.iter().map(|(_, key, ..)| key.name()).collect();
        assert_eq!(letters, ["B", "E", "G", "L", "R", "O", "S", "I"]);
        for (_, key, _, name) in TOOLS {
            assert!(name.contains(&format!("({}", key.name())), "{name}");
        }
    }
}
