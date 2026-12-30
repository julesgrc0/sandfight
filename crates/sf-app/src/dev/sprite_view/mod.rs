mod aids;
mod assembly;
mod canvas;
mod interact;
mod layout;
mod playback;
mod preview;
mod strip;
mod timeline;
mod toolbar;
mod tools;

pub use crate::dev::sprite_editor::line_pixels;
pub use canvas::{Canvas, MAX_ZOOM, MIN_ZOOM};
pub use layout::{DialogLayout, SpriteLayout, dialog_layout, fitted, sprite_layout};
pub(crate) use layout::{bounds, split_row, stepper};

use crate::dev::shortcuts::command_held;
use crate::dev::sprite_editor::SpriteEditor;
use crate::dialog::{ChoiceLayout, draw_choice_dialog};
use crate::gfx::color;
use crate::input::{FrameInput, Key};
use crate::layout::Rect;
use crate::list_scroll::{DragInput, ListDrag, scrolled};
use crate::theme::theme;
use crate::ui::UiResources;
use crate::widget_style::Emphasis;
use playback::{DEFAULT_SPEED, Mode};
use raylib::prelude::*;
use sf_assets::{Catalog, Icon, SpriteFile, Team};
use toolbar::TOOLS;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewEvent {
    Save,
    Back,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LeaveChoice {
    Save,
    Discard,
    Cancel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entry {
    Header(usize),
    Sprite(usize, usize),
}

pub fn entries(files: &[SpriteFile]) -> Vec<Entry> {
    let mut entries = Vec::new();
    for (file, content) in files.iter().enumerate() {
        entries.push(Entry::Header(file));
        entries.extend((0..content.sprites.len()).map(|sprite| Entry::Sprite(file, sprite)));
    }
    entries
}

fn file_label(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

pub struct SpriteView {
    first_row: usize,
    drag: ListDrag,
    list_press: Option<Entry>,
    camera: Option<(i32, (i32, i32))>,
    framed: (usize, usize),
    grab: Option<(i32, i32)>,
    gesture: Option<interact::Gesture>,
    hovered: Option<(i32, i32)>,
    grid: bool,
    last_pixel: Option<(i32, i32)>,
    space_tap: bool,
    playing: bool,
    speed: usize,
    clock: f32,
    mode: Mode,
    range: Option<(usize, usize)>,
    timeline: timeline::Timeline,
    team: usize,
    look: Option<usize>,
    help: bool,
    help_closing: bool,
    cache: Option<(u64, Catalog)>,
}

impl Default for SpriteView {
    fn default() -> Self {
        SpriteView {
            first_row: 0,
            drag: ListDrag::default(),
            list_press: None,
            camera: None,
            framed: (0, 0),
            grab: None,
            gesture: None,
            hovered: None,
            grid: true,
            last_pixel: None,
            space_tap: false,
            playing: true,
            speed: DEFAULT_SPEED,
            clock: 0.0,
            mode: Mode::default(),
            range: None,
            timeline: timeline::Timeline::default(),
            team: 0,
            look: None,
            help: false,
            help_closing: false,
            cache: None,
        }
    }
}

pub struct FrameContext<'a> {
    pub input: &'a FrameInput,
    pub screen: (i32, i32),
    pub scale: i32,
    pub seconds: f32,
    pub status: &'a str,
    pub locked: bool,
}

impl SpriteView {
    fn team(&self) -> Team {
        Team::ALL[self.team]
    }

    fn clipped(ui: &UiResources, text: &str, width: i32, scale: i32) -> String {
        let mut shown = text.to_string();
        while ui.text_width(&shown, scale) > width && shown.pop().is_some() {}
        shown
    }

    pub fn frame(
        &mut self,
        d: &mut (impl RaylibDraw + RaylibScissorModeExt),
        ui: &mut UiResources,
        editor: &mut SpriteEditor,
        context: &FrameContext,
    ) -> Vec<ViewEvent> {
        let idle = FrameInput::default();
        let helping = self.help;
        let locked = context.locked || helping;
        let input = if locked { &idle } else { context.input };
        let scale = context.scale;
        ui.update_text_size(d, scale);
        let layout = sprite_layout(context.screen, scale, ui.text_size(scale));
        let mut events = Vec::new();
        d.clear_background(color(theme().background));
        if locked {
            d.gui_lock();
            self.space_tap = false;
        }
        self.handle_keys(editor, input, &mut events);
        self.draw_list(d, ui, editor, input, &layout, scale);
        let hint = self.draw_toolbar(d, ui, editor, input, &layout);
        let aid_hint = self.draw_aids(d, ui, editor, input, &layout);
        self.draw_canvas(d, ui, editor, input, &layout, scale);
        let timeline_hint = self.draw_timeline(d, ui, editor, input, &layout, scale);
        self.draw_tools(d, ui, editor, input, &layout, scale);
        self.draw_preview(d, ui, editor, &layout, context);
        self.draw_history(d, ui, editor, &layout, &mut events);
        if ui.icon_button(d, &layout.back, Icon::ArrowLeft, false, scale) {
            events.push(ViewEvent::Back);
        }
        let status = Self::clipped(
            ui,
            &self.status_line(editor, context.status),
            layout.status.w,
            scale,
        );
        ui.draw_text(
            d,
            &status,
            (
                layout.status.x,
                layout.status.y + (layout.status.h - ui.text_size(scale)) / 2,
            ),
            scale,
            theme().text_dim,
        );
        if let Some(hint) = hint.or(aid_hint).or(timeline_hint) {
            Self::draw_hint(d, ui, hint, context.screen, scale);
        }
        d.gui_unlock();
        if helping && self.help {
            Self::draw_help(d, ui, context.screen, scale);
            self.dismiss_help(context.input);
        }
        events
    }

    fn dismiss_help(&mut self, input: &FrameInput) {
        self.help_closing |= input.left_pressed;
        let released = self.help_closing && !input.left_down;
        if released || input.pressed.contains(&Key::F1) {
            self.help = false;
            self.help_closing = false;
        }
    }

    fn status_line(&self, editor: &SpriteEditor, message: &str) -> String {
        let sprite = editor.sprite();
        let mut line = format!(
            "{}  {}x{}  image {}/{}  {}",
            sprite.name,
            sprite.width,
            sprite.height,
            editor.frame() + 1,
            editor.frame_count(),
            file_label(editor.file_path()),
        );
        if self.mode == Mode::PingPong {
            line.push_str("  aller-retour : aperçu seul, non enregistré");
        }
        if !message.is_empty() {
            line.push_str("  ");
            line.push_str(message);
        }
        line
    }

    fn arrow(editor: &mut SpriteEditor, step: (i32, i32), alt: bool) {
        if editor.selection().is_some() || alt {
            editor.nudge(step.0, step.1);
        } else if step.0 < 0 {
            editor.set_frame(editor.frame().saturating_sub(1));
        } else if step.0 > 0 {
            editor.set_frame(editor.frame() + 1);
        }
    }

    fn handle_shortcut(
        &mut self,
        editor: &mut SpriteEditor,
        key: Key,
        input: &FrameInput,
        events: &mut Vec<ViewEvent>,
    ) {
        match key {
            Key::Z if interact::shift_held(input) => {
                editor.redo();
            }
            Key::Z => {
                editor.undo();
            }
            Key::Y => {
                editor.redo();
            }
            Key::S => events.push(ViewEvent::Save),
            Key::C => {
                editor.copy();
            }
            Key::X => {
                editor.cut();
            }
            Key::V => {
                if let Some(at) = self.paste_target(editor) {
                    editor.paste(at);
                }
            }
            _ => {}
        }
    }

    fn handle_keys(
        &mut self,
        editor: &mut SpriteEditor,
        input: &FrameInput,
        events: &mut Vec<ViewEvent>,
    ) {
        let control = command_held(&input.down);
        let alt = input.down.contains(&Key::LeftAlt) || input.down.contains(&Key::RightAlt);
        for &key in &input.pressed {
            match key {
                Key::Left => Self::arrow(editor, (-1, 0), alt),
                Key::Right => Self::arrow(editor, (1, 0), alt),
                Key::Up => Self::arrow(editor, (0, -1), alt),
                Key::Down => Self::arrow(editor, (0, 1), alt),
                Key::Space => self.space_tap = true,
                _ if control => self.handle_shortcut(editor, key, input, events),
                Key::Num0 => self.camera = None,
                Key::H => self.grid = !self.grid,
                Key::N => Self::toggle_onion(editor),
                Key::F1 => self.help = true,
                Key::Delete | Key::Backspace => {
                    editor.erase();
                }
                _ => {
                    if let Some(&(tool, ..)) =
                        TOOLS.iter().find(|(_, shortcut, ..)| *shortcut == key)
                    {
                        editor.set_tool(tool);
                    }
                }
            }
        }
        if self.space_tap && !input.down.contains(&Key::Space) {
            self.space_tap = false;
            self.toggle_playback(editor);
        }
    }

    fn draw_list(
        &mut self,
        d: &mut impl RaylibDraw,
        ui: &UiResources,
        editor: &mut SpriteEditor,
        input: &FrameInput,
        layout: &SpriteLayout,
        scale: i32,
    ) {
        let listed = entries(editor.files());
        let total = listed.len();
        let visible = layout.visible_rows;
        let over = layout.list.contains(input.mouse);
        let mut first = if over {
            scrolled(self.first_row, input.wheel, total, visible)
        } else {
            self.first_row.min(total.saturating_sub(visible))
        };
        let step = self.drag.step(&DragInput {
            pointer: input.mouse,
            pressed: input.left_pressed,
            down: input.left_down,
            in_list: over,
            pitch: layout.row,
            first,
            total,
            visible,
        });
        first = step.first_row;
        self.first_row = first;
        ui.draw_card(d, &layout.list);
        let hovered = over.then(|| ((input.mouse.1 as i32 - layout.list.y) / layout.row) as usize);
        if input.left_pressed {
            self.list_press = hovered
                .and_then(|row| listed.get(first + row).copied())
                .filter(|entry| matches!(entry, Entry::Sprite(..)));
        }
        let (selected_file, selected_sprite) = editor.selected();
        for slot in 0..visible {
            let Some(entry) = listed.get(first + slot).copied() else {
                break;
            };
            let rect = Rect {
                x: layout.list.x,
                y: layout.list.y + slot as i32 * layout.row,
                w: layout.list.w,
                h: layout.row,
            };
            match entry {
                Entry::Header(file) => {
                    let label = file_label(editor.files()[file].path);
                    let inner = Rect {
                        x: rect.x + 2 * scale,
                        ..rect
                    };
                    let shown = Self::clipped(ui, label, rect.w - 4 * scale, scale);
                    ui.draw_text(
                        d,
                        &shown,
                        (inner.x, inner.y + (inner.h - ui.text_size(scale)) / 2),
                        scale,
                        theme().accent,
                    );
                }
                Entry::Sprite(file, sprite) => {
                    let name = &editor.files()[file].sprites[sprite].name;
                    let mark = if editor.is_sprite_dirty(file, sprite) {
                        " *"
                    } else {
                        ""
                    };
                    let button = Rect {
                        x: rect.x + 2 * scale,
                        y: rect.y,
                        w: rect.w - 4 * scale,
                        h: rect.h,
                    };
                    let shown =
                        Self::clipped(ui, &format!("{name}{mark}"), button.w - 4 * scale, scale);
                    let emphasis = if (file, sprite) == (selected_file, selected_sprite) {
                        Emphasis::Selected
                    } else {
                        Emphasis::Normal
                    };
                    ui.press(d, bounds(&button), (&shown, None), emphasis, true);
                }
            }
        }
        if !input.left_down {
            if let Some(Entry::Sprite(file, sprite)) = self.list_press.take()
                && !step.dragged
            {
                editor.open(file, sprite);
                self.clock = 0.0;
            }
            self.list_press = None;
        }
    }

    fn draw_history(
        &self,
        d: &mut impl RaylibDraw,
        ui: &UiResources,
        editor: &mut SpriteEditor,
        layout: &SpriteLayout,
        events: &mut Vec<ViewEvent>,
    ) {
        if ui.press(
            d,
            bounds(&layout.undo),
            ("", Some(Icon::Undo)),
            Emphasis::Normal,
            editor.can_undo(),
        ) {
            editor.undo();
        }
        if ui.press(
            d,
            bounds(&layout.redo),
            ("", Some(Icon::Redo)),
            Emphasis::Normal,
            editor.can_redo(),
        ) {
            editor.redo();
        }
        if ui.press(
            d,
            bounds(&layout.save),
            ("", Some(Icon::Save)),
            Emphasis::Primary,
            editor.is_dirty(),
        ) {
            events.push(ViewEvent::Save);
        }
    }
}

pub fn draw_leave_dialog(
    d: &mut impl RaylibDraw,
    ui: &mut UiResources,
    screen: (i32, i32),
    scale: i32,
) -> Option<LeaveChoice> {
    ui.update_text_size(d, scale);
    let layout = dialog_layout(screen, scale, ui.text_size(scale));
    let layout = ChoiceLayout {
        card: layout.card,
        title: layout.title,
        buttons: layout.buttons.to_vec(),
    };
    let choices = [
        ("Enregistrer", LeaveChoice::Save, Emphasis::Primary),
        ("Abandonner", LeaveChoice::Discard, Emphasis::Normal),
        ("Annuler", LeaveChoice::Cancel, Emphasis::Normal),
    ];
    draw_choice_dialog(
        d,
        ui,
        screen,
        scale,
        &layout,
        "Modifications non enregistrées",
        &choices,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dev::sprite_editor::Tool;

    fn pressed(down: &[Key], key: Key) -> FrameInput {
        FrameInput {
            down: down.to_vec(),
            pressed: vec![key],
            ..FrameInput::default()
        }
    }

    #[test]
    fn shortcuts_pick_tools_save_and_step_through_frames() {
        let mut view = SpriteView::default();
        let mut editor = SpriteEditor::new(sf_assets::sprite_files());
        let mut events = Vec::new();
        for (tool, key, ..) in TOOLS {
            view.handle_keys(&mut editor, &pressed(&[], key), &mut events);
            assert_eq!(editor.tool(), tool);
        }
        assert!(events.is_empty());
        view.handle_keys(
            &mut editor,
            &pressed(&[Key::LeftControl], Key::S),
            &mut events,
        );
        assert_eq!(events, [ViewEvent::Save]);
        assert_eq!(editor.tool(), Tool::Picker);
        editor.add_frame();
        view.handle_keys(&mut editor, &pressed(&[], Key::Left), &mut events);
        assert_eq!(editor.frame(), 0);
        view.handle_keys(
            &mut editor,
            &pressed(&[Key::LeftControl], Key::Z),
            &mut events,
        );
        assert!(editor.can_redo());
        view.handle_keys(
            &mut editor,
            &pressed(&[Key::LeftControl], Key::Y),
            &mut events,
        );
        assert!(!editor.can_redo());
    }

    #[test]
    fn n_toggles_the_onion_skin_and_f1_opens_the_help_until_dismissed() {
        let mut view = SpriteView::default();
        let mut editor = SpriteEditor::new(sf_assets::sprite_files());
        let mut events = Vec::new();
        view.handle_keys(&mut editor, &pressed(&[], Key::N), &mut events);
        assert!(editor.aids().onion.on);
        view.handle_keys(&mut editor, &pressed(&[], Key::F1), &mut events);
        assert!(view.help);
        view.dismiss_help(&pressed(&[], Key::F1));
        assert!(!view.help);
        view.help = true;
        view.dismiss_help(&FrameInput {
            left_pressed: true,
            left_down: true,
            ..FrameInput::default()
        });
        assert!(view.help);
        view.dismiss_help(&FrameInput::default());
        assert!(!view.help);
        view.help = true;
        assert!(view.close_help());
        assert!(!view.close_help());
    }

    #[test]
    fn entries_list_a_header_before_the_sprites_of_each_file() {
        let files = sf_assets::sprite_files();
        let listed = entries(&files);
        let sprites: usize = files.iter().map(|file| file.sprites.len()).sum();
        assert_eq!(listed.len(), sprites + files.len());
        assert_eq!(listed[0], Entry::Header(0));
        assert_eq!(listed[1], Entry::Sprite(0, 0));
    }
}
